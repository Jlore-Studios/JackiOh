//! B53 (#936, .fullsend/SPEC.md S7, R1384000): chat between friends.
//! Tests friendship restriction, length limits, word filtering, rate limits, and pagination.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::api::retention::run_purge;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{CHAT_MAX_CHARS, CHAT_MESSAGES_PER_MINUTE, CHAT_PAGE, CHAT_RETENTION_DAYS};
use jackioh_server::db::store::{ChatMessageRow, StoreError};

use crate::support::common::{api, api_expect, app_with_accounts, code_is, count};
use crate::support::deps::empty_test_app;
use crate::support::store::{Account, account, advance, befriend, fake};

const MINUTE_MS: u64 = 60_000;
const DAY_MS: u64 = 86_400_000;
const BETWEEN_MESSAGES_MS: u64 = 10;
const PAST_THE_PAGE: usize = 5;

const SETTLE_YIELDS: usize = 256;

async fn settle() {
    for _ in 0..SETTLE_YIELDS {
        tokio::task::yield_now().await;
    }
}

fn encode_query(raw: &str) -> String {
    raw.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

async fn send(app: &Arc<App>, from: &Account, to: &Account, body: &str) -> (u16, Value) {
    api(app, "POST", &format!("/api/chat/{}", to.id), &from.token, json!({ "body": body })).await
}

async fn sent(app: &Arc<App>, from: &Account, to: &Account, body: &str) -> Value {
    let (status, answer) = send(app, from, to, body).await;
    assert_eq!(status, 201, "{answer}");
    answer["message"].clone()
}

async fn read(app: &Arc<App>, who: &Account, friend: &Account, before: Option<&str>) -> Value {
    let path = match before {
        Some(cursor) => format!("/api/chat/{}?before={}", friend.id, encode_query(cursor)),
        None => format!("/api/chat/{}", friend.id),
    };

    api_expect(200, app, "GET", &path, &who.token, Value::Null).await
}

async fn page(app: &Arc<App>, who: &Account, friend: &Account, before: Option<&str>) -> Vec<Value> {
    read(app, who, friend, before).await["messages"].as_array().expect("messages").clone()
}

fn ids_in(answer: &Value) -> Vec<String> {
    answer["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .map(|message| message["id"].as_str().expect("an id").to_string())
        .collect()
}

fn bodies(messages: &[Value]) -> Vec<String> {
    messages.iter().map(|message| message["body"].as_str().unwrap_or_default().to_string()).collect()
}

async fn unread_from(app: &Arc<App>, who: &Account, friend: &Account) -> i64 {
    let body = api_expect(200, app, "GET", "/api/social", &who.token, Value::Null).await;
    assert!(body["unread"].is_object(), "{body}");
    body["unread"][friend.id.as_str()].as_i64().unwrap_or(0)
}

async fn friends() -> (Arc<App>, Account, Account) {
    let (app, [ada, bea]) = app_with_accounts(["Ada", "Bea"]).await;
    befriend(&app, &ada, &bea).await;
    (app, ada, bea)
}

// B53

mod b53_sending {
    use super::*;

    #[tokio::test]
    async fn b53_a_message_to_a_friend_answers_201_with_the_message_unread() {
        let (app, ada, bea) = friends().await;

        let (status, body) = send(&app, &ada, &bea, "good game").await;

        assert_eq!(status, 201, "{body}");
        let message = &body["message"];
        assert!(message["id"].is_string(), "{message}");
        assert_eq!(message["from"], json!(ada.id));
        assert_eq!(message["to"], json!(bea.id));
        assert_eq!(message["body"], "good game");
        assert!(message["createdAt"].is_string(), "{message}");
        assert_eq!(message["read"], json!(false));
    }

    #[tokio::test]
    async fn b53_a_message_to_a_player_who_is_not_a_friend_is_404_and_stored_nowhere() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let stan = account(&app, 3, "Stan").await;

        let (status, body) = send(&app, &ada, &stan, "hello").await;

        assert_eq!(status, 404, "{body}");
        assert_eq!(unread_from(&app, &stan, &ada).await, 0);
    }

    #[tokio::test]
    async fn b53_b46_a_block_stops_chat_in_both_directions() {
        let (app, ada, bea) = friends().await;
        api_expect(204, &app, "POST", "/api/blocks", &bea.token, json!({ "profileId": ada.id })).await;

        assert_eq!(send(&app, &ada, &bea, "hello").await.0, 404);
        assert_eq!(send(&app, &bea, &ada, "hello").await.0, 404);
        assert_eq!(unread_from(&app, &bea, &ada).await, 0);
        assert_eq!(unread_from(&app, &ada, &bea).await, 0);
    }

    #[tokio::test]
    async fn b53_an_empty_or_blank_body_is_422_empty() {
        let (app, ada, bea) = friends().await;

        for blank in ["", "   ", " \n\t "] {
            let (status, body) = send(&app, &ada, &bea, blank).await;
            assert_eq!(status, 422, "{blank:?}: {body}");
            assert!(code_is(&body, "empty"), "{blank:?}: {body}");
        }
        assert_eq!(unread_from(&app, &bea, &ada).await, 0);
    }

    #[tokio::test]
    async fn b53_a_body_past_chat_max_chars_after_trimming_is_422_too_long_and_one_at_the_limit_is_taken() {
        let (app, ada, bea) = friends().await;
        let max = count(CHAT_MAX_CHARS);

        let (status, body) = send(&app, &ada, &bea, &"a".repeat(max + 1)).await;
        assert_eq!(status, 422, "{body}");
        assert!(code_is(&body, "too_long"), "{body}");
        assert_eq!(unread_from(&app, &bea, &ada).await, 0);

        let (status, body) = send(&app, &ada, &bea, &"a".repeat(max)).await;
        assert_eq!(status, 201, "{body}");
        // The limit counts the trimmed body: whitespace around it does not push it over.
        let padded = format!("  {}  ", "b".repeat(max));
        let (status, body) = send(&app, &ada, &bea, &padded).await;
        assert_eq!(status, 201, "{body}");
        assert_eq!(unread_from(&app, &bea, &ada).await, 2);
    }

    #[tokio::test]
    async fn b53_a_blocked_word_is_masked_with_asterisks_and_a_clean_body_is_kept_as_written() {
        let (app, ada, bea) = friends().await;

        let masked = sent(&app, &ada, &bea, "you are a bitch").await;
        let clean = sent(&app, &ada, &bea, "well played").await;

        let text = masked["body"].as_str().expect("a body");
        assert!(!text.to_lowercase().contains("bitch"), "{text}");
        assert!(text.contains('*'), "{text}");
        assert!(text.starts_with("you are a "), "only the blocked word is masked: {text}");
        assert_eq!(clean["body"], "well played");
        let read = page(&app, &bea, &ada, None).await;
        assert_eq!(bodies(&read), vec![text.to_string(), "well played".to_string()]);
    }

    #[tokio::test(start_paused = true)]
    async fn b53_sends_past_chat_messages_per_minute_to_a_non_friend_answer_429_and_store_nothing() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let stan = account(&app, 3, "Stan").await;
        let limit = count(CHAT_MESSAGES_PER_MINUTE);
        for n in 0..limit {
            let (status, body) = send(&app, &ada, &stan, &format!("m{n}")).await;
            assert_eq!(status, 404, "message {n}: {body}");
        }
        assert_eq!(unread_from(&app, &stan, &ada).await, 0);

        let (status, body) = send(&app, &ada, &stan, "one too many").await;
        assert_eq!(status, 429, "{body}");
        assert_eq!(unread_from(&app, &stan, &ada).await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn b53_past_chat_messages_per_minute_a_message_answers_429_until_the_minute_has_passed() {
        let (app, ada, bea) = friends().await;
        let limit = count(CHAT_MESSAGES_PER_MINUTE);
        for n in 0..limit {
            let (status, body) = send(&app, &ada, &bea, &format!("m{n}")).await;
            assert_eq!(status, 201, "message {n}: {body}");
        }

        let (status, body) = send(&app, &ada, &bea, "one too many").await;
        assert_eq!(status, 429, "{body}");
        assert_eq!(unread_from(&app, &bea, &ada).await, i64::try_from(limit).expect("a count"));
        // The allowance is the sender's: Bea may still answer.
        assert_eq!(send(&app, &bea, &ada, "slow down").await.0, 201);

        advance(MINUTE_MS + 1).await;
        let (status, body) = send(&app, &ada, &bea, "sorry").await;
        assert_eq!(status, 201, "{body}");
    }
}

mod b53_reading {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b53_a_page_is_the_conversation_newest_last_and_reading_it_marks_it_read() {
        let (app, ada, bea) = friends().await;
        sent(&app, &ada, &bea, "one").await;
        advance(BETWEEN_MESSAGES_MS).await;
        sent(&app, &bea, &ada, "two").await;
        advance(BETWEEN_MESSAGES_MS).await;
        sent(&app, &ada, &bea, "three").await;
        assert_eq!(unread_from(&app, &bea, &ada).await, 2);

        let read = page(&app, &bea, &ada, None).await;

        assert_eq!(bodies(&read), vec!["one", "two", "three"]);
        assert_eq!(read[0]["from"], json!(ada.id));
        assert_eq!(read[1]["from"], json!(bea.id));
        assert_eq!(unread_from(&app, &bea, &ada).await, 0);
        let theirs = page(&app, &ada, &bea, None).await;
        for message in theirs.iter().filter(|message| message["from"] == ada.id.as_str()) {
            assert_eq!(message["read"], json!(true), "{message}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b53_a_page_holds_at_most_chat_page_messages_and_before_pages_back_to_older_ones() {
        let (app, ada, bea) = friends().await;
        let page_size = count(CHAT_PAGE);
        let per_minute = count(CHAT_MESSAGES_PER_MINUTE);
        let total = page_size + PAST_THE_PAGE;
        for n in 0..total {
            if n > 0 && n % per_minute == 0 {
                advance(MINUTE_MS + 1).await;
            }
            sent(&app, &ada, &bea, &format!("m{n}")).await;
            advance(BETWEEN_MESSAGES_MS).await;
        }
        let all: Vec<String> = (0..total).map(|n| format!("m{n}")).collect();

        let newest = read(&app, &bea, &ada, None).await;
        assert_eq!(bodies(newest["messages"].as_array().expect("messages")), all[PAST_THE_PAGE..].to_vec());

        let cursor = newest["nextCursor"].as_str().expect("a full page answers a nextCursor");
        let older = read(&app, &bea, &ada, Some(cursor)).await;
        assert_eq!(bodies(older["messages"].as_array().expect("messages")), all[..PAST_THE_PAGE].to_vec());
        assert_eq!(older["nextCursor"], Value::Null);
    }

    #[tokio::test]
    async fn b53_unread_counts_each_friends_messages_apart() {
        let (app, [ada, bea, cy]) = app_with_accounts(["Ada", "Bea", "Cy"]).await;
        befriend(&app, &ada, &bea).await;
        befriend(&app, &cy, &bea).await;
        sent(&app, &ada, &bea, "from ada").await;
        sent(&app, &cy, &bea, "from cy 1").await;
        sent(&app, &cy, &bea, "from cy 2").await;

        assert_eq!(unread_from(&app, &bea, &ada).await, 1);
        assert_eq!(unread_from(&app, &bea, &cy).await, 2);

        page(&app, &bea, &cy, None).await;
        assert_eq!(unread_from(&app, &bea, &cy).await, 0);
        assert_eq!(unread_from(&app, &bea, &ada).await, 1);
    }
}

mod r1384000_paging {
    use super::*;

    #[tokio::test]
    async fn r1384000_more_than_a_page_sent_at_one_instant_reads_every_message_once_in_order() {
        let (app, ada, bea) = friends().await;
        let at = now_ms();
        let mut tx = app.db.begin(None).await.expect("a transaction");
        let mut expected = Vec::new();
        for n in 0..count(CHAT_PAGE) + PAST_THE_PAGE {
            let (from, to) = if n % 2 == 0 { (&ada, &bea) } else { (&bea, &ada) };
            let row = ChatMessageRow {
                id: uuid::Uuid::new_v4().to_string(),
                from_profile: from.id.clone(),
                to_profile: to.id.clone(),
                body: format!("m{n}"),
                created_at: at,
                read_at: None,
            };
            tx.chat_insert(&row).await.expect("a message");
            expected.push(row.id);
        }
        tx.commit().await.expect("a commit");
        expected.sort();

        let newest = read(&app, &bea, &ada, None).await;
        let cursor = newest["nextCursor"].as_str().expect("a full page answers a nextCursor");
        let older = read(&app, &bea, &ada, Some(cursor)).await;

        assert_eq!(older["nextCursor"], Value::Null);
        let mut read_back = ids_in(&older);
        read_back.extend(ids_in(&newest));
        assert_eq!(read_back, expected);
    }

    #[tokio::test]
    async fn r1384000_a_malformed_cursor_is_400_and_reads_no_message() {
        let (app, ada, bea) = friends().await;
        sent(&app, &ada, &bea, "hello").await;
        let methods = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let seen = Arc::clone(&methods);
        fake(&app).lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
            seen.lock().expect("the call log").push(method.to_string());
            Ok(())
        }));

        for malformed in [
            "2026-10-14T09:00:00.000Z",
            "garbage",
            "1760445296789",
            "_0f1e2d3c-4b5a-4968-8776-655443322110",
            "1760445296789_0F1E2D3C-4B5A-4968-8776-655443322110",
            "9223372036854775807_67e55044-10b1-426f-9247-bb680e5fe0c8",
        ] {
            let path = format!("/api/chat/{}?before={}", ada.id, encode_query(malformed));
            let (status, body) = api(&app, "GET", &path, &bea.token, Value::Null).await;
            assert_eq!(status, 400, "{malformed}: {body}");
            assert_eq!(body["error"]["message"], "\"before\" must be the nextCursor a page answered");
        }

        let calls = methods.lock().expect("the call log").clone();
        assert!(calls.iter().all(|method| !method.starts_with("chat.")), "{calls:?}");
        fake(&app).lock().await.on_call = None;
        assert_eq!(unread_from(&app, &bea, &ada).await, 1);
    }

    #[tokio::test]
    async fn chat_post_refuses_nul_body_with_bad_request() {
        let (app, ada, bea) = friends().await;
        let (status, body) =
            api(&app, "POST", &format!("/api/chat/{}", bea.id), &ada.token, json!({ "body": "a\u{0000}" }))
                .await;
        assert_eq!(status, 400);
        assert_eq!(body["error"]["message"], "a request value may not contain a NUL character");
    }
}

mod b53_retention_and_reports {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b53_the_retention_loop_purges_messages_older_than_chat_retention_days_and_keeps_the_rest() {
        let (app, ada, bea) = friends().await;
        let retention_ms = u64::try_from(CHAT_RETENTION_DAYS).expect("days") * DAY_MS;
        sent(&app, &ada, &bea, "old").await;
        advance(retention_ms - DAY_MS).await;
        sent(&app, &ada, &bea, "new").await;
        advance(2 * DAY_MS).await;

        let purge = tokio::spawn(run_purge(Arc::clone(&app)));
        settle().await;
        purge.abort();

        assert_eq!(bodies(&page(&app, &bea, &ada, None).await), vec!["new"]);
    }

    #[tokio::test]
    async fn b53_a_report_is_taken_once_and_a_second_from_the_same_reporter_is_no_fault() {
        let (app, ada, bea) = friends().await;
        let message = sent(&app, &ada, &bea, "you are a bitch").await;
        let id = message["id"].as_str().expect("a message id").to_string();
        let path = format!("/api/chat/messages/{id}/report");

        api_expect(204, &app, "POST", &path, &bea.token, json!({ "reason": "abuse" })).await;

        // Stored once per reporter: the second is not a new row, and not a server fault.
        let (status, body) = api(&app, "POST", &path, &bea.token, json!({ "reason": "abuse" })).await;
        assert!(status < 500, "{status}: {body}");
    }
}

/// R9566000: a message names itself, so one sent again after a lost answer is the same message.
mod resend {
    use super::*;

    const ID: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

    async fn send_as(
        app: &Arc<App>,
        from: &Account,
        to: &Account,
        id: impl Into<Value>,
        body: &str,
    ) -> (u16, Value) {
        let body = json!({ "body": body, "id": id.into() });
        api(app, "POST", &format!("/api/chat/{}", to.id), &from.token, body).await
    }

    #[tokio::test]
    async fn r9566000_a_message_sent_again_with_its_id_is_stored_once_and_answered_the_same() {
        let (app, ana, bob) = friends().await;
        let (status, first) = send_as(&app, &ana, &bob, ID, "gg").await;
        assert_eq!(status, 201, "{first}");
        assert_eq!(first["message"]["id"], json!(ID));
        // The id in another spelling is the same id, and the stored words stand.
        for (id, body) in [(ID.to_string(), "gg"), (ID.to_uppercase(), "other words")] {
            assert_eq!(send_as(&app, &ana, &bob, id, body).await, (201, first.clone()));
        }
        assert_eq!(page(&app, &bob, &ana, None).await.len(), 1);
    }

    #[tokio::test]
    async fn r9566000_two_sends_at_once_with_one_id_store_one_message() {
        let (app, ana, bob) = friends().await;
        let (one, two) =
            tokio::join!(send_as(&app, &ana, &bob, ID, "gg"), send_as(&app, &ana, &bob, ID, "gg"));
        assert_eq!(one.0, 201, "{}", one.1);
        assert_eq!(one, two);
        assert_eq!(page(&app, &ana, &bob, None).await.len(), 1);
    }

    #[tokio::test]
    async fn r9566000_an_id_another_sender_or_friend_holds_is_409_and_one_that_is_no_uuid_is_400() {
        let (app, [ana, bob, cy]) = app_with_accounts(["Ana", "Bob", "Cy"]).await;
        befriend(&app, &ana, &bob).await;
        befriend(&app, &ana, &cy).await;
        assert_eq!(send_as(&app, &ana, &bob, ID, "for Bob alone").await.0, 201);
        for (from, to) in [(&bob, &ana), (&ana, &cy), (&cy, &ana)] {
            let (status, answer) = send_as(&app, from, to, ID, "hi").await;
            assert_eq!(status, 409, "{answer}");
            assert!(!answer.to_string().contains("for Bob alone"), "{answer}");
        }
        for id in [json!("m-1"), json!(""), json!(7)] {
            let (status, answer) = send_as(&app, &ana, &bob, id, "hi").await;
            assert_eq!(status, 400, "{answer}");
        }
        assert_eq!(page(&app, &bob, &ana, None).await.len(), 1);
        assert_eq!(page(&app, &cy, &ana, None).await.len(), 0);
    }

    #[tokio::test]
    async fn r9566000_a_message_with_no_id_is_a_new_one_each_time() {
        let (app, ana, bob) = friends().await;
        let first = sent(&app, &ana, &bob, "gg").await;
        let second = sent(&app, &ana, &bob, "gg").await;
        assert_ne!(first["id"], second["id"]);
        assert_eq!(send_as(&app, &ana, &bob, Value::Null, "gg").await.0, 201);
        assert_eq!(page(&app, &bob, &ana, None).await.len(), 3);
    }
}
