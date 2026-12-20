//! SPEC §9.14: bot tokens: how one resolves, how minting is limited and refused, a ban, the rate limit
//! and what the list and the store show (R7858000, R7858001, R7858003, R7858004, R7858005).

use std::sync::Arc;
use std::time::Duration;

use jackioh_server::app::App;
use jackioh_server::bot_api::store::BotToken;
use jackioh_server::bot_api::{mint_token, token_hash};
use jackioh_server::config::{
    API_REQUESTS_PER_MINUTE, BOT_AUTH_RESPONSE_FLOOR_MS, BOT_DAY_MS, BOT_REQUESTS_PER_MINUTE, BOT_TOKENS_MAX,
};
use jackioh_shared::bot_api::BotScope;
use serde_json::{Value, json};

use crate::support::common::{api, api_expect, bot_app, bot_call, code_is, dark_app, mint_bot, now_ms};
use crate::support::deps::{add_user, empty_test_app};
use crate::support::store::{account, fake, uuid};
use crate::support::test_app::API_RATE_WINDOW_MS;

const ME: &str = "/api/bot/v1/me";

fn mint_body(days: i64) -> Value {
    json!({ "name": "runner", "scopes": ["account:read"], "expiresInDays": days })
}

/// A timed `GET /api/bot/v1/me`: its status, body and how long it took on tokio's clock.
async fn timed_me(app: &Arc<App>, authorization: Option<&str>) -> (u16, Value, Duration) {
    let started = tokio::time::Instant::now();
    let mut request = crate::support::deps::json_request("GET", ME, &Value::Null, None, None);
    if let Some(value) = authorization {
        request.headers_mut().insert("authorization", value.parse().expect("a header"));
    }
    let (status, _, body) = crate::support::deps::send(app, request).await;
    (status, body, started.elapsed())
}

#[tokio::test]
async fn r7858000_a_token_resolves_to_its_account_with_its_scopes() {
    let (app, owner) = bot_app().await;
    let token = mint_bot(&app, &owner, &["decks:write", "account:read"]).await;
    let (status, _, me) = bot_call(&app, "GET", ME, &token, Value::Null, None).await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(me["profileId"], json!(owner.id));
    assert_eq!(me["username"], json!(owner.name));
    assert_eq!(me["scopes"], json!(["account:read", "decks:write"]));
    assert_eq!(me["standing"], json!("probation"));
    assert_eq!(me["tokenName"], json!("runner"));
}

#[tokio::test(start_paused = true)]
async fn r7858001_revoked_expired_unknown_and_not_live_tokens_get_one_401() {
    let (app, owner) = bot_app().await;
    let expired = {
        let minted = api_expect(201, &app, "POST", "/api/account/bots", &owner.token, mint_body(1)).await;
        minted["token"].as_str().expect("a token").to_string()
    };
    tokio::time::advance(Duration::from_millis(BOT_DAY_MS as u64 + 1)).await;
    let revoked = {
        let minted = api_expect(201, &app, "POST", "/api/account/bots", &owner.token, mint_body(5)).await;
        let id = minted["bot"]["id"].as_str().expect("an id").to_string();
        api_expect(200, &app, "DELETE", &format!("/api/account/bots/{id}"), &owner.token, json!({})).await;
        minted["token"].as_str().expect("a token").to_string()
    };

    // The same live-looking row in an app whose switch is off.
    let dark = dark_app().await;
    let dark_owner = account(&dark, 1, "Dark").await;
    let not_live = mint_token();
    let mut tx = dark.db.begin(Some(&dark_owner.id)).await.expect("a transaction");
    tx.bot_tokens_insert(&BotToken {
        id: uuid(900),
        profile_id: dark_owner.id.clone(),
        name: "dark".to_string(),
        token_hash: token_hash(&not_live),
        scopes: vec![BotScope::AccountRead],
        created_at: 0,
        expires_at: now_ms() + BOT_DAY_MS,
        revoked_at: None,
        last_used_at: None,
        last_ip_hash: None,
        standing: "probation".to_string(),
    })
    .await
    .expect("the row");
    tx.commit().await.expect("the commit");

    let floor = Duration::from_millis(BOT_AUTH_RESPONSE_FLOOR_MS as u64);
    let mut answers = Vec::new();
    for (case, app, header) in [
        ("revoked", &app, Some(format!("Bot {revoked}"))),
        ("expired", &app, Some(format!("Bot {expired}"))),
        ("unknown", &app, Some(format!("Bot {}", mint_token()))),
        ("not live", &dark, Some(format!("Bot {not_live}"))),
        ("no token", &app, None),
        ("a person's session", &app, Some(format!("Bearer {}", owner.token))),
    ] {
        let (status, body, took) = timed_me(app, header.as_deref()).await;
        assert_eq!(took, floor, "{case}");
        answers.push((case, status, body));
    }
    for (case, status, body) in &answers {
        assert_eq!((*status, body), (401, &answers[0].2), "{case}");
    }
    assert!(code_is(&answers[0].2, "unauthorized"), "{}", answers[0].2);
}

#[tokio::test]
async fn r7858003_minting_refuses_past_each_limit() {
    let (app, owner) = bot_app().await;
    for _ in 0..BOT_TOKENS_MAX {
        mint_bot(&app, &owner, &["account:read"]).await;
    }
    let (status, body) = api(&app, "POST", "/api/account/bots", &owner.token, mint_body(30)).await;
    assert_eq!(status, 409, "{body}");
    assert!(code_is(&body, "conflict"), "{body}");

    let (app, owner) = bot_app().await;
    for days in [0, jackioh_server::config::BOT_TOKEN_MAX_DAYS + 1] {
        let (status, body) = api(&app, "POST", "/api/account/bots", &owner.token, mint_body(days)).await;
        assert_eq!(status, 400, "{days}: {body}");
    }
    for scopes in [json!([]), json!(["admin"]), json!("account:read")] {
        let body = json!({ "name": "runner", "scopes": scopes, "expiresInDays": 30 });
        let (status, answer) = api(&app, "POST", "/api/account/bots", &owner.token, body).await;
        assert_eq!(status, 400, "{answer}");
    }

    fake(&app).lock().await.seed_profile(json!({
        "id": uuid(2), "userId": "user-2", "status": "active", "username": "Young", "usernameTag": 2,
        "usernamePrompted": true, "createdAt": now_ms(),
    }));
    let young = add_user(&app, "user-2", "user-2@example.test", true);
    let (status, body) = api(&app, "POST", "/api/account/bots", &young, mint_body(30)).await;
    assert_eq!(status, 403, "{body}");
    assert!(code_is(&body, "forbidden"), "{body}");
}

#[tokio::test]
async fn r7858003_minting_refuses_a_token_and_while_not_live() {
    let (app, owner) = bot_app().await;
    let token = mint_bot(&app, &owner, &["account:read", "decks:write", "economy:write"]).await;
    for (method, path) in [("POST", "/api/account/bots"), ("GET", "/api/account/bots")] {
        let (status, _, body) = bot_call(&app, method, path, &token, mint_body(30), None).await;
        assert_eq!(status, 403, "{body}");
        assert!(code_is(&body, "bot_forbidden"), "{body}");
    }

    let dark = dark_app().await;
    let dark_owner = account(&dark, 1, "Dark").await;
    let (status, body) = api(&dark, "POST", "/api/account/bots", &dark_owner.token, mint_body(30)).await;
    assert_eq!(status, 409, "{body}");
    assert!(code_is(&body, "conflict"), "{body}");
}

/// #7865: the Bot API is live. An app built from the configuration as it ships, with no switch turned in
/// the test, mints a token, lists it, and takes it on the facade.
#[tokio::test]
async fn r7858001_r7858003_the_bot_api_is_live_as_shipped_minting_answers_and_the_facade_takes_the_token() {
    assert!(jackioh_server::config::BOT_API_LIVE, "part 8 (#7865) turns the Bot API on");
    let app = empty_test_app().await;
    let owner = account(&app, 1, "Live").await;
    let minted = api_expect(201, &app, "POST", "/api/account/bots", &owner.token, mint_body(30)).await;
    let token = minted["token"].as_str().expect("a token, shown once").to_string();
    let listed = api_expect(200, &app, "GET", "/api/account/bots", &owner.token, Value::Null).await;
    assert_eq!(listed["bots"][0]["id"], minted["bot"]["id"], "{listed}");
    let (status, _, me) = bot_call(&app, "GET", ME, &token, Value::Null, None).await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(me["profileId"], json!(owner.id));
}

#[tokio::test]
async fn r7858003_minting_needs_an_active_account_with_a_verified_email() {
    let (app, _owner) = bot_app().await;
    fake(&app).lock().await.seed_profile(json!({
        "id": uuid(2), "userId": "user-2", "status": "active", "username": "Unverified", "usernameTag": 2,
        "usernamePrompted": true,
    }));
    let unverified = add_user(&app, "user-2", "user-2@example.test", false);
    let (status, body) = api(&app, "POST", "/api/account/bots", &unverified, mint_body(30)).await;
    assert_eq!(status, 403, "{body}");
    assert!(code_is(&body, "email_unverified"), "{body}");

    fake(&app).lock().await.seed_profile(json!({
        "id": uuid(3), "userId": "user-3", "status": "pending", "username": "Pending", "usernameTag": 3,
        "usernamePrompted": true,
    }));
    let pending = add_user(&app, "user-3", "user-3@example.test", true);
    let (status, body) = api(&app, "POST", "/api/account/bots", &pending, mint_body(30)).await;
    assert_eq!(status, 403, "{body}");
    assert!(code_is(&body, "account_pending"), "{body}");
}

#[tokio::test]
async fn r7858004_a_ban_revokes_every_token() {
    let (app, owner) = bot_app().await;
    let tokens =
        [mint_bot(&app, &owner, &["account:read"]).await, mint_bot(&app, &owner, &["decks:write"]).await];
    let (status, _, _) = bot_call(&app, "GET", ME, &tokens[0], Value::Null, None).await;
    assert_eq!(status, 200);
    jackioh_server::cli::moderate::ban_profile(&app.db, &owner.id).await.expect("the ban");
    for token in &tokens {
        let (status, _, body) = bot_call(&app, "GET", ME, token, Value::Null, None).await;
        assert_eq!(status, 401, "{body}");
    }
    let rows = fake(&app).lock().await.tables.bot_tokens.clone();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.revoked_at.is_some()), "{rows:?}");
}

#[tokio::test(start_paused = true)]
async fn r7858005_a_token_is_limited_per_token_and_counted_with_its_account() {
    let half = Duration::from_millis(API_RATE_WINDOW_MS as u64 / 2);
    let (app, owner) = bot_app().await;
    let token = mint_bot(&app, &owner, &["account:read"]).await;
    let second = mint_bot(&app, &owner, &["account:read"]).await;
    let third = mint_bot(&app, &owner, &["account:read"]).await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        let (status, _, body) = bot_call(&app, "GET", ME, &token, Value::Null, None).await;
        assert_eq!(status, 200, "{body}");
    }
    let (status, _, body) = bot_call(&app, "GET", ME, &token, Value::Null, None).await;
    assert_eq!(status, 429, "{body}");
    assert!(body["error"]["details"]["retryAfterMs"].as_i64().is_some_and(|wait| wait > 0), "{body}");
    // Per token: the first token's spent allowance is not the second's.
    let (status, _, body) = bot_call(&app, "GET", ME, &second, Value::Null, None).await;
    assert_eq!(status, 200, "the second token has its own allowance: {body}");

    // Half a window on, the person spends what is left of the account's budget.
    tokio::time::advance(half).await;
    let mut filled = None;
    for _ in 0..=API_REQUESTS_PER_MINUTE {
        let (status, body) = api(&app, "GET", "/api/account/bots", &owner.token, Value::Null).await;
        if status == 429 {
            filled = Some(body);
            break;
        }
        assert_eq!(status, 200, "{body}");
    }
    let filled = filled.expect("the account's budget runs out");
    assert!(filled["error"]["details"]["retryAfterMs"].as_i64().is_some(), "{filled}");
    // Counted with its account: a token with room is refused, and the refusal spends its own allowance
    // not at all.
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        let (status, _, body) = bot_call(&app, "GET", ME, &third, Value::Null, None).await;
        assert_eq!(status, 429, "the account's budget is spent: {body}");
        assert!(body["error"]["details"]["retryAfterMs"].as_i64().is_some_and(|wait| wait > 0), "{body}");
    }
    // The first half's requests leave the account's window; the person's stay in it, and so would the
    // third token's refusals had they been counted against it.
    tokio::time::advance(half + Duration::from_millis(1)).await;
    let (status, _, body) = bot_call(&app, "GET", ME, &third, Value::Null, None).await;
    assert_eq!(status, 200, "the refusals spent none of the third token's allowance: {body}");
}

#[tokio::test]
async fn list_never_returns_a_hash_or_the_token() {
    let (app, owner) = bot_app().await;
    let token = mint_bot(&app, &owner, &["account:read"]).await;
    bot_call(&app, "GET", ME, &token, Value::Null, None).await;
    let list = api_expect(200, &app, "GET", "/api/account/bots", &owner.token, Value::Null).await;
    let text = list.to_string();
    let row = fake(&app).lock().await.tables.bot_tokens[0].clone();
    assert_eq!(row.token_hash, token_hash(&token));
    assert!(row.last_ip_hash.is_some(), "the use was recorded");
    assert!(!text.contains(&token) && !text.contains(&row.token_hash), "{text}");
    let shown = list["bots"][0].as_object().expect("one token");
    let mut keys: Vec<&str> = shown.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["createdAt", "expiresAt", "id", "lastUsedAt", "name", "revokedAt", "scopes", "standing"]
    );
}

#[tokio::test]
async fn a_revoke_is_harmless_twice_and_404_for_another_accounts_token() {
    let (app, owner) = bot_app().await;
    let other = account(&app, 2, "Other").await;
    let minted = api_expect(201, &app, "POST", "/api/account/bots", &owner.token, mint_body(30)).await;
    let path = format!("/api/account/bots/{}", minted["bot"]["id"].as_str().expect("an id"));
    api_expect(404, &app, "DELETE", &path, &other.token, json!({})).await;
    api_expect(404, &app, "DELETE", "/api/account/bots/not-a-uuid", &owner.token, json!({})).await;
    api_expect(200, &app, "DELETE", &path, &owner.token, json!({})).await;
    api_expect(200, &app, "DELETE", &path, &owner.token, json!({})).await;
    let list = api_expect(200, &app, "GET", "/api/account/bots", &owner.token, Value::Null).await;
    assert!(list["bots"][0]["revokedAt"].is_i64(), "{list}");
}

// R7863000: a person reads one of their own tokens' health through their session: its standing as the
// token's own `GET /api/bot/v1/standing` answers it, its qualifier progress and its arena rating. Another
// account's token, and a token itself, are refused.
#[tokio::test]
async fn r7863000_a_person_reads_their_tokens_standing_qualifier_and_arena_rating() {
    let (app, owner) = bot_app().await;
    let other = account(&app, 2, "Other").await;
    let token = mint_bot(&app, &owner, &["account:read"]).await;
    let id = q_token_id(&app, &owner.id).await;
    let path = format!("/api/account/bots/{id}/standing");

    let health = api_expect(200, &app, "GET", &path, &owner.token, Value::Null).await;
    let (status, _, own) = bot_call(&app, "GET", "/api/bot/v1/standing", &token, Value::Null, None).await;
    assert_eq!(status, 200, "{own}");
    assert_eq!(health["standing"], own, "the person reads what the token reads");
    assert_eq!(health["standing"]["standing"], json!("probation"));
    assert_eq!(health["qualifier"]["games"], json!(0));
    assert_eq!(health["qualifier"]["qualified"], json!(false));
    assert_eq!(health["arena"]["tokenId"], json!(id));
    assert_eq!(health["arena"]["games"], json!(0));

    api_expect(404, &app, "GET", &path, &other.token, Value::Null).await;
    api_expect(404, &app, "GET", "/api/account/bots/not-a-token/standing", &owner.token, Value::Null).await;
    let (status, _, refused) = bot_call(&app, "GET", &path, &token, Value::Null, None).await;
    assert_eq!(status, 403, "a token never reads a person's route: {refused}");
}

async fn q_token_id(app: &Arc<App>, profile_id: &str) -> String {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("a transaction");
    let tokens = tx.bot_tokens_list(profile_id).await.expect("the tokens");
    tx.commit().await.expect("the commit");
    tokens.into_iter().next().expect("one token").id
}
