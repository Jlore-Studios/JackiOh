//! The opaque page cursors (`before` / `nextBefore`) of the replay lists, the dashboard's player-matches
//! list, the player-statistics players list and a chat's pages share one shape: parts joined by `_`, each
//! part checked, the whole read back only as the text its parsed value writes. The codecs stay with their
//! lists (`replays::parse_cursor`, `stats::parse_players_cursor`, `chat::parse_cursor`) as thin validators
//! over these helpers, so a fix lands once. The audit and notification cursors are plain numeric ids and do not use this.

use std::fmt::Display;

use crate::api::http::{ApiError, Req, bad_request};

/// The one character between a cursor's parts. A uuid holds none, so an extra `_` lands in the last part
/// and is refused there or by the round trip.
pub const CURSOR_SEPARATOR: char = '_';

/// What every page cursor's refusal says.
const BAD_BEFORE: &str = "\"before\" must be the nextBefore a page answered";

/// The 400 for a `before` that is not a cursor a page answered.
pub fn bad_before() -> ApiError {
    bad_request(BAD_BEFORE)
}

/// A leaderboard's or a history's `after`, read by its list's own `parse`; absent is the first page.
pub fn read_after<T>(req: &Req, parse: impl FnOnce(&str) -> Option<T>) -> Result<Option<T>, ApiError> {
    let Some(text) = req.query.get("after") else {
        return Ok(None);
    };
    match parse(text) {
        Some(cursor) => Ok(Some(cursor)),
        None => Err(bad_request("\"after\" must be the nextAfter a page answered")),
    }
}

/// `text` as exactly `N` parts, the rest of the text (any further separator) in the last, or `None` when
/// it holds fewer.
pub fn split_parts<const N: usize>(text: &str) -> Option<[&str; N]> {
    let mut parts = text.splitn(N, CURSOR_SEPARATOR);
    let mut out = [""; N];
    for slot in &mut out {
        *slot = parts.next()?;
    }
    Some(out)
}

/// The parts written in order, joined by the separator.
pub fn join_parts(parts: &[&dyn Display]) -> String {
    let mut out = String::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            out.push(CURSOR_SEPARATOR);
        }
        out.push_str(&part.to_string());
    }
    out
}

/// A whole number of at least 0 (the round trip refuses a sign or a leading zero).
pub fn count_part(text: &str) -> Option<i64> {
    text.parse::<i64>().ok().filter(|value| *value >= 0)
}

/// A time in `0..=now + future_max_ms`: a later one would make Postgres's `to_timestamp` error where the
/// memory store answers.
pub fn time_part(text: &str, now: i64, future_max_ms: i64) -> Option<i64> {
    count_part(text).filter(|value| *value <= now.saturating_add(future_max_ms))
}

/// A uuid, as the lowercase hyphenated text a store writes (the round trip refuses any other form).
pub fn uuid_part(text: &str) -> Option<String> {
    Some(uuid::Uuid::parse_str(text).ok()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::http::ApiErrorCode;
    use crate::api::replays::{cursor_text, parse_cursor};
    use crate::api::stats::{parse_players_cursor, players_cursor_text};
    use crate::config::CHAT_CURSOR_FUTURE_MAX_MS;
    use crate::db::store::{ChatCursor, PlayerStatsCursor, ReplayCursor};
    use crate::social::chat::{cursor_text as chat_cursor_text, parse_cursor as parse_chat_cursor};

    const ID: &str = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
    const NOW: i64 = 1_700_000_000_000;

    /// R768, R6388000, R1384000: all three page cursors write and read the text they always have.
    #[test]
    fn page_cursors_keep_their_wire_text() {
        let replay = ReplayCursor {
            ended_at: NOW,
            id: ID.to_string(),
        };
        assert_eq!(
            cursor_text(&replay),
            "1700000000000_0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10"
        );
        assert_eq!(
            parse_cursor("1700000000000_0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10", NOW),
            Some(replay)
        );

        let players = PlayerStatsCursor {
            games: 12,
            updated_at: NOW,
            profile_id: ID.to_string(),
        };
        assert_eq!(
            players_cursor_text(&players),
            "12_1700000000000_0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10"
        );
        assert_eq!(
            parse_players_cursor("12_1700000000000_0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10", NOW),
            Some(players)
        );

        let chat = ChatCursor {
            created_at: NOW,
            id: ID.to_string(),
        };
        assert_eq!(
            chat_cursor_text(&chat),
            "1700000000000_0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10"
        );
        assert_eq!(
            parse_chat_cursor("1700000000000_0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10", NOW),
            Some(chat)
        );

        let upper = ID.to_uppercase();
        for bad in [
            format!("1700000000000_{upper}"),
            format!("+5_{ID}"),
            format!("05_{ID}"),
            format!("5_{ID}_x"),
            "5".to_string(),
        ] {
            assert_eq!(parse_cursor(&bad, NOW), None, "{bad:?}");
        }
        for bad in [
            format!("12_5_{upper}"),
            format!("+12_5_{ID}"),
            format!("12_05_{ID}"),
            format!("12_5_{ID}_x"),
            format!("12_{ID}"),
        ] {
            assert_eq!(parse_players_cursor(&bad, NOW), None, "{bad:?}");
        }
        let over_future = NOW + CHAT_CURSOR_FUTURE_MAX_MS + 1;
        for bad in [
            format!("1700000000000_{upper}"),
            format!("+1700000000000_{ID}"),
            format!("01700000000000_{ID}"),
            format!("1700000000000_{ID}_x"),
            format!("{over_future}_{ID}"),
        ] {
            assert_eq!(parse_chat_cursor(&bad, NOW), None, "{bad:?}");
        }
    }

    #[test]
    fn the_bad_before_refusal_says_the_same_sentence_everywhere() {
        let error = bad_before();
        assert_eq!(error.code, ApiErrorCode::BadRequest);
        assert_eq!(error.message, "\"before\" must be the nextBefore a page answered");
    }
}
