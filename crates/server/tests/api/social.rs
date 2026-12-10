//! R3210000: `GET /api/social`, the social poll's one read of the challenges and the unread counts, and
//! presence on every signed-in request that passes auth, the rate limit and the gate.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::api::http::account_key;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    API_REQUESTS_PER_MINUTE, PRESENCE_TOUCH_EVERY_MS, PRESENCE_TTL_MS, TERMS_VERSION,
};

use crate::support::common::{api, api_expect, app_with_accounts, millis, seeded};
use crate::support::deps::{call, empty_test_app};
use crate::support::store::{Account, advance, befriend, fake, record_calls, stop_failing};

async fn read(app: &Arc<App>, who: &Account, path: &str) -> Value {
    let (status, body) = api(app, "GET", path, &who.token, Value::Null).await;
    assert_eq!(status, 200, "{path}: {body}");
    body
}

/// What the social read answers beside the challenges and the counts: `dailyWaiting`, none of these accounts
/// having a daily game, and (R4039000) `notificationsUnread`, the count `GET /api/notifications` answers,
/// since making friends writes the feed.
async fn the_rest(app: &Arc<App>, who: &Account, social: &Value) {
    let feed = read(app, who, "/api/notifications").await;
    assert_eq!(social["dailyWaiting"], json!(0), "{social}");
    assert_eq!(social["notificationsUnread"], feed["unread"], "{social}");
}

async fn status_of(app: &Arc<App>, viewer: &Account, friend: &Account) -> String {
    let listed = read(app, viewer, "/api/friends").await;
    listed["friends"]
        .as_array()
        .and_then(|friends| friends.iter().find(|row| row["profileId"] == json!(friend.id)))
        .and_then(|row| row["status"].as_str())
        .unwrap_or_else(|| panic!("{} is not in the list: {listed}", friend.id))
        .to_string()
}

async fn challenge(app: &Arc<App>, from: &Account, to: &Account) {
    let (status, body) =
        api(app, "POST", "/api/challenges", &from.token, json!({ "mode": "random", "friendId": to.id }))
            .await;
    assert_eq!(status, 201, "{body}");
}

async fn chat(app: &Arc<App>, from: &Account, to: &Account) {
    api_expect(201, app, "POST", &format!("/api/chat/{}", to.id), &from.token, json!({ "body": "hi" })).await;
}

fn len(list: &Value) -> usize {
    list.as_array().map_or(0, Vec::len)
}

fn calls_to(calls: &std::sync::Mutex<Vec<String>>, method: &str) -> usize {
    calls.lock().expect("the call log").iter().filter(|called| *called == method).count()
}

mod r3210000_the_social_read {
    use super::*;

    #[tokio::test]
    async fn r3210000_the_social_read_answers_the_challenges_and_the_counts_for_the_caller_alone() {
        jackioh_cards::register_all();
        let (app, [ada, bea, cyd]) = app_with_accounts(["Ada", "Bea", "Cyd"]).await;
        befriend(&app, &ada, &bea).await;
        befriend(&app, &ada, &cyd).await;
        befriend(&app, &bea, &cyd).await;
        challenge(&app, &bea, &ada).await;
        challenge(&app, &ada, &cyd).await;
        chat(&app, &bea, &ada).await;
        chat(&app, &bea, &ada).await;
        chat(&app, &cyd, &ada).await;
        chat(&app, &bea, &cyd).await;

        let adas = read(&app, &ada, "/api/social").await;
        the_rest(&app, &ada, &adas).await;
        assert_eq!(len(&adas["incoming"]), 1, "{adas}");
        assert_eq!(adas["incoming"][0]["from"]["profileId"], json!(bea.id));
        assert_eq!(len(&adas["outgoing"]), 1, "{adas}");
        assert_eq!(adas["outgoing"][0]["to"]["profileId"], json!(cyd.id));
        assert_eq!(adas["unread"], json!({ bea.id.clone(): 2, cyd.id.clone(): 1 }));

        let beas = read(&app, &bea, "/api/social").await;
        the_rest(&app, &bea, &beas).await;
        assert_eq!(len(&beas["incoming"]), 0, "{beas}");
        assert_eq!(len(&beas["outgoing"]), 1, "{beas}");
        assert_eq!(beas["unread"], json!({}));

        let cyds = read(&app, &cyd, "/api/social").await;
        the_rest(&app, &cyd, &cyds).await;
        assert_eq!(len(&cyds["incoming"]), 1, "{cyds}");
        assert_eq!(cyds["incoming"][0]["from"]["profileId"], json!(ada.id));
        assert_eq!(len(&cyds["outgoing"]), 0, "{cyds}");
        assert_eq!(cyds["unread"], json!({ bea.id.clone(): 1 }));
    }

    #[tokio::test]
    async fn r3210000_a_blocked_pair_reads_no_challenge_and_no_unread_count_between_them() {
        jackioh_cards::register_all();
        let (app, [ada, bea]) = app_with_accounts(["Ada", "Bea"]).await;
        befriend(&app, &ada, &bea).await;
        challenge(&app, &bea, &ada).await;
        chat(&app, &bea, &ada).await;
        api_expect(204, &app, "POST", "/api/blocks", &ada.token, json!({ "profileId": bea.id })).await;

        for who in [&ada, &bea] {
            let social = read(&app, who, "/api/social").await;
            assert_eq!(len(&social["incoming"]), 0, "{}: {social}", who.name);
            assert_eq!(len(&social["outgoing"]), 0, "{}: {social}", who.name);
            assert_eq!(social["unread"], json!({}), "{}: {social}", who.name);
        }
    }

    #[tokio::test]
    async fn r3210000_a_pending_or_banned_account_is_refused_and_no_token_is_unauthorized() {
        let app = empty_test_app().await;
        let pending = seeded(&app, 1, "Pen", "pending").await;
        let banned = seeded(&app, 2, "Ban", "banned").await;

        for who in [&pending, &banned] {
            let social = api(&app, "GET", "/api/social", &who.token, Value::Null).await;
            assert_eq!(social.0, 403, "{}: {}", who.name, social.1);
        }
        let (status, _, body) = call(&app, "GET", "/api/social", None, Value::Null).await;
        assert_eq!(status, 401, "{body}");
    }
}

mod r3210000_presence_on_every_request {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r3210000_any_signed_in_request_shows_the_caller_online_until_presence_ttl() {
        let (app, [ada, bea]) = app_with_accounts(["Ada", "Bea"]).await;
        befriend(&app, &ada, &bea).await;
        advance(millis(PRESENCE_TTL_MS) + 1).await;
        assert_eq!(status_of(&app, &ada, &bea).await, "offline");

        read(&app, &bea, "/api/auth/me").await;
        assert_eq!(status_of(&app, &ada, &bea).await, "online");

        advance(millis(PRESENCE_TTL_MS) + 1).await;
        assert_eq!(status_of(&app, &ada, &bea).await, "offline");

        read(&app, &bea, "/api/social").await;
        assert_eq!(status_of(&app, &ada, &bea).await, "online");
    }

    #[tokio::test(start_paused = true)]
    async fn r3210000_presence_is_written_at_most_once_a_presence_touch_every_ms() {
        let (app, [ada]) = app_with_accounts(["Ada"]).await;
        read(&app, &ada, "/api/social").await;
        let calls = record_calls(&app).await;

        for _ in 0..3 {
            read(&app, &ada, "/api/social").await;
        }
        advance(millis(PRESENCE_TOUCH_EVERY_MS) - 1).await;
        read(&app, &ada, "/api/social").await;
        assert_eq!(calls_to(&calls, "presence.touch"), 0);
        assert_eq!(calls_to(&calls, "consent.get"), 0);

        advance(1).await;
        read(&app, &ada, "/api/social").await;
        assert_eq!(calls_to(&calls, "presence.touch"), 1);
        assert_eq!(calls_to(&calls, "consent.get"), 1);
        stop_failing(&app).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r3210000_a_refused_request_refreshes_no_presence() {
        let (app, [ada, bea]) = app_with_accounts(["Ada", "Bea"]).await;
        befriend(&app, &ada, &bea).await;
        advance(millis(PRESENCE_TTL_MS) + 1).await;

        // §9.8: Bea's minute is spent, so her next request is refused before anything is read.
        for _ in 0..API_REQUESTS_PER_MINUTE {
            assert!(app.limiter.allow(&account_key(&bea.id), now_ms()));
        }
        api_expect(429, &app, "GET", "/api/social", &bea.token, Value::Null).await;
        assert_eq!(status_of(&app, &ada, &bea).await, "offline");

        let (status, _, body) = call(&app, "GET", "/api/social", Some("not-a-token"), Value::Null).await;
        assert_eq!(status, 401, "{body}");
        assert_eq!(status_of(&app, &ada, &bea).await, "offline");
    }

    #[tokio::test]
    async fn r3210000_a_pending_or_banned_account_is_never_shown_online() {
        let app = empty_test_app().await;
        let pending = seeded(&app, 1, "Pen", "pending").await;
        let banned = seeded(&app, 2, "Ban", "banned").await;

        for who in [&pending, &banned] {
            api(&app, "GET", "/api/auth/me", &who.token, Value::Null).await;
            api_expect(403, &app, "GET", "/api/social", &who.token, Value::Null).await;
        }
        let presence = fake(&app).lock().await.tables.social.presence.clone();
        assert!(!presence.contains_key(&pending.id), "{presence:?}");
        assert!(!presence.contains_key(&banned.id), "{presence:?}");
    }

    #[tokio::test]
    async fn r3210000_no_request_counts_while_the_terms_are_owed_and_the_next_after_agreeing_does() {
        let (app, [ada, bea]) = app_with_accounts(["Ada", "Bea"]).await;
        // The terms changed since Bea agreed: she holds no agreement to the version in force.
        fake(&app).lock().await.tables.terms_acceptances.retain(|row| row.profile_id != bea.id);
        befriend(&app, &ada, &bea).await;

        read(&app, &bea, "/api/social").await;
        assert_eq!(status_of(&app, &ada, &bea).await, "offline");
        assert!(!fake(&app).lock().await.tables.social.presence.contains_key(&bea.id));

        let (status, body) =
            api(&app, "POST", "/api/account/consent", &bea.token, json!({ "termsVersion": TERMS_VERSION }))
                .await;
        assert_eq!(status, 200, "{body}");
        read(&app, &bea, "/api/social").await;
        assert_eq!(status_of(&app, &ada, &bea).await, "online");
    }
}
