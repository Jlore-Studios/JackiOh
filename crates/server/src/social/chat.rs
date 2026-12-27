//! Chat between friends (SPEC S7, B53).
//!
//! - `GET /api/chat/:friendId?before=<cursor>`: `200 {messages, nextCursor}` (R1384000).
//! - `POST /api/chat/:friendId` `{body, id?}`: `201 {message}`, its words masked by the username filter
//!   (R1433's `is_blocked` itself, so look-alikes and digits read as in a name). R9566000: `id` is the
//!   message's own, so the same one sent again answers the stored message and tells nobody twice.
//! - `POST /api/chat/messages/:id/report` `{reason}`: its recipient reports a message, 204.
//! - The purge deletes messages older than `CHAT_RETENTION_DAYS`.
//!
//! R3214000: a send nudges both accounts' `/ws/social` sockets (no body) and pushes the friend's unread
//! counts; a read that marked a message pushes the reader's. No log line carries a message's body or
//! a reason.

use std::sync::Arc;

use serde::Serialize;
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::api::collection::caller_profile;
use crate::api::cursor::{join_parts, split_parts, time_part, uuid_part};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, account_key, bad_request, log_info, now_ms, ok, rate_limited,
    str, to_json,
};
use crate::api::queue::new_uuid;
use crate::app::App;
use crate::config::{CHAT_CURSOR_FUTURE_MAX_MS, CHAT_MAX_CHARS, CHAT_PAGE, CHAT_RETENTION_DAYS, MS_PER_DAY};
use crate::db::store::{ChatCursor, ChatMessageRow, ChatReportRow, StoreError, Tx};
use crate::social::friends::are_friends;
use crate::social::live::{nudge_chat, push_social};
use crate::social::{created, iso, no_content, not_found, param, refused};
use crate::username::{is_blocked, is_mark};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub from: String,
    pub to: String,
    pub body: String,
    pub created_at: String,
    pub read: bool,
}

impl ChatMessage {
    pub fn of(row: &ChatMessageRow) -> ChatMessage {
        ChatMessage {
            id: row.id.clone(),
            from: row.from_profile.clone(),
            to: row.to_profile.clone(),
            body: row.body.clone(),
            created_at: iso(row.created_at),
            read: row.read_at.is_some(),
        }
    }
}

/// The answer for a conversation the caller may not reach: not friends, or blocked either way.
fn not_a_friend() -> ApiError {
    not_found("that player isn't your friend")
}

pub(crate) fn cursor_text(cursor: &ChatCursor) -> String {
    join_parts(&[&cursor.created_at, &cursor.id])
}

/// R1384000: a cursor exactly as `cursor_text` writes one (a time in `0..=now +
/// CHAT_CURSOR_FUTURE_MAX_MS`, a lowercase hyphenated uuid), or `None`.
pub(crate) fn parse_cursor(text: &str, now: i64) -> Option<ChatCursor> {
    let [time, id] = split_parts(text)?;
    let cursor = ChatCursor {
        created_at: time_part(time, now, CHAT_CURSOR_FUTURE_MAX_MS)?,
        id: uuid_part(id)?,
    };
    (cursor_text(&cursor) == text).then_some(cursor)
}

/// `GET /api/chat/:friendId?before=<cursor>` (B53, B58, R1384000), newest last.
pub async fn get_messages(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let friend_id = param(&req, "friendId");
    let now = now_ms();
    let before = match req.query.get("before").map(|text| text.trim()) {
        None | Some("") => None,
        Some(text) => Some(
            parse_cursor(text, now)
                .ok_or_else(|| bad_request("\"before\" must be the nextCursor a page answered"))?,
        ),
    };

    let mut tx = app.db.begin(Some(&me)).await?;
    if !are_friends(&mut tx, &me, &friend_id).await? {
        return Err(not_a_friend());
    }
    let mut page = tx.chat_page(&me, &friend_id, before.as_ref(), CHAT_PAGE).await?;
    let unread: Vec<String> = page
        .iter()
        .filter(|row| row.to_profile == me && row.read_at.is_none())
        .map(|row| row.id.clone())
        .collect();
    if !unread.is_empty() {
        tx.chat_mark_read(&me, &unread, now).await?;
        for row in page.iter_mut().filter(|row| unread.contains(&row.id)) {
            row.read_at = Some(now);
        }
    }
    tx.commit().await?;
    if !unread.is_empty() {
        // R3214000: the reader's other tabs are shown the count gone; the sender is told nothing.
        push_social(app, &[&me]);
    }
    let full = i64::try_from(page.len()).is_ok_and(|held| held >= CHAT_PAGE);
    let next_cursor = page
        .first()
        .filter(|_| full)
        .map(|row| cursor_text(&ChatCursor::of(row)));
    let messages: Vec<ChatMessage> = page.iter().map(ChatMessage::of).collect();
    Ok(ok(
        json!({ "messages": to_json(&messages)?, "nextCursor": next_cursor }),
    ))
}

/// R9566000: the message's id as its sender minted it, in the form the store keeps, or a new one.
fn message_id(body: &Value) -> Result<String, ApiError> {
    let sent = match body.get("id") {
        None | Some(Value::Null) => return Ok(new_uuid()),
        Some(sent) => sent.as_str(),
    };
    sent.and_then(|text| uuid::Uuid::parse_str(text.trim()).ok())
        .map(|id| id.hyphenated().to_string())
        .ok_or_else(|| bad_request("\"id\" must be a UUID"))
}

pub async fn send(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let friend_id = param(&req, "friendId");
    let typed = match req.body.get("body") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(_) => return Err(bad_request("\"body\" must be a string")),
    };
    let id = message_id(&req.body)?;

    let body = typed.trim();
    if body.is_empty() {
        return refused(422, "empty", "Write a message first.");
    }
    if body.chars().count() > CHAT_MAX_CHARS {
        return refused(
            422,
            "too_long",
            &format!("A message holds at most {CHAT_MAX_CHARS} characters."),
        );
    }
    let now = now_ms();
    let key = account_key(&me);
    if !app.social.chat.allow(&key, now) {
        return Err(rate_limited(
            "too many messages; slow down",
            app.social.chat.retry_after_ms(&key, now),
        ));
    }
    let mut tx = app.db.begin(Some(&me)).await?;
    if !are_friends(&mut tx, &me, &friend_id).await? {
        return Err(not_a_friend());
    }
    // A message sent in the same millisecond as the newest is stamped a millisecond after it, since the
    // id that breaks a tie is random: a conversation reads in the order written.
    let newest = tx.chat_page(&me, &friend_id, None, 1).await?;
    let created_at = newest.first().map_or(now, |row| now.max(row.created_at + 1));
    let row = ChatMessageRow {
        id,
        from_profile: me.clone(),
        to_profile: friend_id.clone(),
        body: mask_blocked_words(body),
        created_at,
        read_at: None,
    };
    if !tx.chat_insert(&row).await? {
        // R9566000: sent before. Told to both accounts then, so not again.
        let stored = tx.chat_get(&row.id).await?;
        tx.commit().await?;
        return match stored.filter(|held| held.from_profile == me && held.to_profile == friend_id) {
            Some(held) => Ok(created(json!({ "message": to_json(&ChatMessage::of(&held))? }))),
            None => Err(ApiError::new(
                ApiErrorCode::Conflict,
                "That message couldn't be sent. Write it again.",
            )),
        };
    }
    tx.commit().await?;
    nudge_chat(app, &me, &friend_id);
    push_social(app, &[&friend_id]);
    Ok(created(json!({ "message": to_json(&ChatMessage::of(&row))? })))
}

/// `GET /api/social`'s unread counts (B53, R3210000): unread messages by sender, for each sender still a
/// friend.
pub(crate) async fn unread_counts(
    tx: &mut Tx<'_>,
    me: &str,
) -> Result<serde_json::Map<String, Value>, StoreError> {
    let counts = tx.chat_unread(me).await?;
    if counts.is_empty() {
        return Ok(serde_json::Map::new());
    }
    let friends: Vec<String> = tx
        .friends_of(me)
        .await?
        .iter()
        .map(|row| row.other(me).to_string())
        .collect();
    Ok(counts
        .into_iter()
        .filter(|(sender, count)| *count > 0 && friends.contains(sender))
        .map(|(sender, count)| (sender, json!(count)))
        .collect())
}

/// `POST /api/chat/messages/:id/report` `{reason}` (B53): 204. `reason`: non-empty, at most
/// `CHAT_MAX_CHARS` characters (400 otherwise); only the message's recipient may report it.
pub async fn report(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let message_id = param(&req, "id");
    let reason = str(&req.body, "reason")?;
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > CHAT_MAX_CHARS {
        return Err(bad_request(format!(
            "\"reason\" must be 1 to {CHAT_MAX_CHARS} characters"
        )));
    }
    let mut tx = app.db.begin(None).await?;
    let message = match tx.chat_get(&message_id).await? {
        Some(message) if message.to_profile == me => message,
        _ => return Err(not_found("no such message")),
    };
    let stored = tx
        .chat_report(&ChatReportRow {
            id: new_uuid(),
            message_id: message.id.clone(),
            reporter: me.clone(),
            reason: reason.to_string(),
            created_at: now_ms(),
        })
        .await?;
    tx.commit().await?;
    if stored {
        log_info(
            "chat.reported",
            json!({ "messageId": message.id, "reporterProfileId": me, "senderProfileId": message.from_profile }),
        );
    }
    Ok(no_content())
}

pub async fn purge(app: &App) -> Result<i64, StoreError> {
    let before = now_ms() - CHAT_RETENTION_DAYS * MS_PER_DAY;
    let mut tx = app.db.begin(None).await?;
    let purged = tx.chat_purge(before).await?;
    tx.commit().await?;
    Ok(purged)
}

// The word filter (B53): the usernames' filter (R1433), read over a message's words

/// Whether the filter refuses this word: the usernames' filter (R1433) over its NFKC form, look-alike
/// letters and digits read back both ways. A word with no letter never matches (`455` is not `ass`).
fn is_blocked_word(word: &str) -> bool {
    word.chars().any(char::is_alphabetic) && is_blocked(&word.nfkc().collect::<String>())
}

pub fn mask_blocked_words(text: &str) -> String {
    fn flush(word: &mut String, out: &mut String) {
        if is_blocked_word(word) {
            out.extend(word.chars().map(|_| '*'));
        } else {
            out.push_str(word);
        }
        word.clear();
    }
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() || is_mark(ch) || ch == '_' {
            word.push(ch);
        } else {
            flush(&mut word, &mut out);
            out.push(ch);
        }
    }
    flush(&mut word, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::username::normalize_username;

    fn first_word(list: &'static str) -> &'static str {
        list.lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'))
            .expect("the list holds a word")
    }

    fn a_token_word() -> &'static str {
        first_word(include_str!("../username/blocklist_token.txt"))
    }

    fn an_anywhere_word() -> &'static str {
        first_word(include_str!("../username/blocklist_anywhere.txt"))
    }

    fn small_capitals(word: &str) -> String {
        const PLAIN: &str = "abcdefghijklmnopqrstuvwxyz";
        const SMALL: &str = "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘꞯʀꜱᴛᴜᴠᴡxʏᴢ";
        word.chars()
            .map(|ch| PLAIN.find(ch).and_then(|at| SMALL.chars().nth(at)).unwrap_or(ch))
            .collect()
    }

    fn stars(word: &str) -> String {
        word.chars().map(|_| '*').collect()
    }

    #[test]
    fn b53_masks_a_listed_word_a_star_per_character_and_keeps_the_rest() {
        let word = a_token_word();
        let text = format!("well, {word}! good game");
        assert_eq!(
            mask_blocked_words(&text),
            format!("well, {}! good game", stars(word))
        );
        let upper = word.to_uppercase();
        assert_eq!(mask_blocked_words(&upper), stars(&upper));
    }

    #[test]
    fn b53_masks_an_anywhere_word_inside_a_longer_word() {
        let word = an_anywhere_word();
        let longer = format!("x{word}y");
        assert_eq!(mask_blocked_words(&longer), stars(&longer));
    }

    #[test]
    fn b53_leaves_clean_text_and_bare_numbers_alone() {
        assert_eq!(
            mask_blocked_words("good game, well played"),
            "good game, well played"
        );
        assert_eq!(mask_blocked_words("gg 455 0 1 3"), "gg 455 0 1 3");
        assert_eq!(mask_blocked_words(""), "");
    }

    #[test]
    fn r1384000_a_cursor_reads_back_only_as_it_is_written() {
        let id = "0f1e2d3c-4b5a-4968-8776-655443322110";
        let cursor = ChatCursor {
            created_at: 1_760_445_296_789,
            id: id.into(),
        };
        let text = "1760445296789_0f1e2d3c-4b5a-4968-8776-655443322110";
        assert_eq!(cursor_text(&cursor), text);
        assert_eq!(parse_cursor(text, cursor.created_at), Some(cursor.clone()));
        for refused in [
            "",
            "garbage",
            "2026-10-14T09:00:00.000Z",
            "1760445296789",
            "1760445296789_not-a-uuid",
            "_0f1e2d3c-4b5a-4968-8776-655443322110",
            "-1_0f1e2d3c-4b5a-4968-8776-655443322110",
            "+1_0f1e2d3c-4b5a-4968-8776-655443322110",
            "01_0f1e2d3c-4b5a-4968-8776-655443322110",
            "1_0F1E2D3C-4B5A-4968-8776-655443322110",
            "1_{0f1e2d3c-4b5a-4968-8776-655443322110}",
            "9223372036854775807_0f1e2d3c-4b5a-4968-8776-655443322110",
        ] {
            assert_eq!(parse_cursor(refused, cursor.created_at), None, "{refused:?}");
        }
    }

    #[test]
    fn b53_masks_a_listed_word_in_small_capitals_as_a_username_refuses_it() {
        for word in [a_token_word(), an_anywhere_word()] {
            let fancy = small_capitals(word);
            assert_ne!(fancy, word, "premise: the word is written in look-alikes");
            assert!(
                normalize_username(&fancy).is_err(),
                "premise: the name is refused"
            );
            assert_eq!(
                mask_blocked_words(&format!("gg {fancy}")),
                format!("gg {}", stars(&fancy))
            );
        }
    }

    #[test]
    fn b53_masks_a_listed_word_with_a_number_beside_it_as_a_username_refuses_it() {
        let word = a_token_word();
        for joined in [format!("{word}1"), format!("1{word}")] {
            assert!(
                normalize_username(&joined).is_err(),
                "premise: {joined} is refused as a name"
            );
            assert_eq!(mask_blocked_words(&joined), stars(&joined));
        }
    }

    #[test]
    fn b53_masks_a_word_exactly_when_the_username_filter_refuses_it() {
        for word in [
            "Scunthorpe",
            "Cassandra",
            "Assassin",
            "Tit4n",
            "Bob455",
            "Bob_455",
        ] {
            let masked = mask_blocked_words(word) != word;
            assert_eq!(masked, normalize_username(word).is_err(), "{word}");
        }
    }
}
