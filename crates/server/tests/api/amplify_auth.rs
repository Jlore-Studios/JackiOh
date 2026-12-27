//! #9324: sign-in on Amplify (`auth::amplify`), against a stand-in that answers as staging's backend did.

use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use indexmap::IndexMap;
use serde_json::{Value, json};

use jackioh_server::actor::ws_server::{MatchCredential, WS_CLOSE, handle_match_socket};
use jackioh_server::app::App;
use jackioh_server::auth::amplify::{AmplifyAuth, AmplifyAuthInput, Backend};
use jackioh_server::auth::{Auth, AuthError, PasswordGrant, PasswordGrantOutcome};
use jackioh_server::aws::{AwsKey, Signer};
use jackioh_server::config::{
    AUTH_SESSION_LIVE_CACHE_SECONDS, AUTH_SESSION_OUTAGE_CACHE_SECONDS, AUTH_SESSION_OUTAGE_GRACE_SECONDS,
};
use jackioh_server::db::amplify::Accounts;
use jackioh_server::env::load_env;

use super::auth::{Clock, app_with, raw};
use crate::support::deps::env_with;
use crate::support::socket::{create_fake_socket, settle};

const ALICE: &str = "a11ce000-0000-4000-8000-000000000001";
/// Amplify's own id for her, which is no uuid.
const ALICE_IN_AMPLIFY: &str = "q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu";
const TOKEN: &str = "mP0aL9sK8dJ7fH6g.c2lnbmF0dXJl%2Bx%2F0%3D";
const KEY: &str = "publishable";
const COOKIE: &str = "amplifygen3.session_token";

const LIVE_MS: i64 = AUTH_SESSION_LIVE_CACHE_SECONDS * 1000;
const OUTAGE_MS: i64 = AUTH_SESSION_OUTAGE_CACHE_SECONDS * 1000;
const GRACE_MS: i64 = AUTH_SESSION_OUTAGE_GRACE_SECONDS * 1000;

type Reply = (u16, Value, Vec<String>);

#[derive(Default)]
struct Backed {
    replies: IndexMap<&'static str, Reply>,
    /// Each request's path, `x-amplifygen3-session` or `authorization` header, and body.
    asked: Vec<(String, String, String)>,
}

/// Amplify's auth service: 401 without the key or a signature, else what the test set for the path.
#[derive(Clone)]
struct Amplify {
    url: String,
    state: Arc<Mutex<Backed>>,
}

async fn answer(State(state): State<Arc<Mutex<Backed>>>, request: Request) -> Response {
    let path = request.uri().path().to_string();
    let (known, shown) = {
        let text = |name: &str| {
            let value = request.headers().get(name).and_then(|value| value.to_str().ok());
            value.unwrap_or_default().to_string()
        };
        let authorization = text("authorization");
        if path == "/auth/admin/remove-user" {
            (authorization.contains("/us-east-2/amplifygen3/aws4_request"), authorization)
        } else {
            (text("apikey") == KEY, text("x-amplifygen3-session"))
        }
    };
    let body = axum::body::to_bytes(request.into_body(), usize::MAX).await.expect("the body");
    let mut state = state.lock().expect("the state");
    state.asked.push((path.clone(), shown, String::from_utf8(body.to_vec()).expect("UTF-8")));
    if !known {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "code": "invalid_credential" }))).into_response();
    }
    let (status, body, cookies) = state.replies.get(path.as_str()).cloned().expect("a reply for the path");
    let mut response = (StatusCode::from_u16(status).expect("a status"), Json(body)).into_response();
    for cookie in cookies {
        response.headers_mut().append("set-cookie", cookie.parse().expect("a header"));
    }
    response
}

impl Amplify {
    async fn start() -> Amplify {
        let state = Arc::new(Mutex::new(Backed::default()));
        let routes = axum::Router::new().fallback(answer).with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free local port");
        let url = format!("http://{}", listener.local_addr().expect("the bound address"));
        tokio::spawn(async move { axum::serve(listener, routes).await });
        let amplify = Amplify { url, state };
        amplify.session(live(json!({})));
        amplify
    }

    fn reply(&self, path: &'static str, status: u16, body: Value, cookies: &[&str]) {
        let cookies = cookies.iter().map(|cookie| cookie.to_string()).collect();
        self.state.lock().expect("the state").replies.insert(path, (status, body, cookies));
    }

    fn session(&self, body: Value) {
        self.reply("/auth/get-session", 200, body, &[]);
    }

    fn silent(&self) {
        self.reply("/auth/get-session", 503, Value::Null, &[]);
    }

    fn asked(&self) -> Vec<(String, String, String)> {
        self.state.lock().expect("the state").asked.clone()
    }

    fn auth(&self, clock: &Clock) -> Auth {
        self.auth_with_key(clock, KEY)
    }

    fn auth_with_key(&self, clock: &Clock, key: &str) -> Auth {
        let clock = clock.clone();
        let held = IndexMap::from([(ALICE_IN_AMPLIFY.to_string(), ALICE.to_string())]);
        Auth::Amplify(AmplifyAuth::new(AmplifyAuthInput {
            backend: Backend { url: self.url.clone(), publishable_key: key.to_string() },
            signer: Signer::new(
                "us-east-2",
                AwsKey {
                    id: "AKIDEXAMPLE".to_string(),
                    secret: "the-secret-half".to_string(),
                    session: None,
                },
            ),
            accounts: Accounts::Held(Mutex::new(held)),
            now: Some(Arc::new(move || clock.now())),
        }))
    }
}

/// `GET /auth/get-session`'s answer for Alice, with `user`'s fields over hers.
fn live(user: Value) -> Value {
    let mut body = json!({
        "session": { "id": "s1", "userId": ALICE_IN_AMPLIFY },
        "user": { "id": ALICE_IN_AMPLIFY, "email": "alice@example.test", "emailVerified": true },
    });
    for (name, value) in user.as_object().expect("fields") {
        body["user"][name] = value.clone();
    }
    body
}

fn silence<T>(answer: &Result<T, AuthError>) -> bool {
    matches!(answer, Err(AuthError::Unavailable(_)))
}

async fn socket_close(app: &Arc<App>) -> Option<u16> {
    let fake = create_fake_socket();
    let uri: axum::http::Uri = "/ws/match".parse().expect("a uri");
    let bearer = MatchCredential::Bearer(Some(TOKEN.to_string()));
    handle_match_socket(app, &fake.socket(), &uri, bearer).await;
    settle().await;
    fake.close_code()
}

#[tokio::test]
async fn r9324000_a_live_session_is_our_player_by_our_id_and_the_answer_is_remembered_briefly() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    let user = auth.verify(TOKEN).await.expect("a live session");
    assert_eq!(
        (user.user_id.as_str(), user.email.as_deref(), user.email_verified, user.second_factor),
        (ALICE, Some("alice@example.test"), true, false)
    );
    clock.charge(LIVE_MS - 1).await;
    auth.verify(TOKEN).await.expect("remembered");
    let asked = amplify.asked();
    assert_eq!(asked.len(), 1, "one question for the window");
    assert_eq!(asked[0].1, format!("{COOKIE}={TOKEN}"));

    amplify.session(Value::Null);
    clock.charge(1).await;
    assert_eq!(
        auth.verify(TOKEN).await,
        Err(AuthError::Invalid),
        "ended, so refused once the window is over"
    );
}

#[tokio::test]
async fn r9324000_requests_that_arrive_together_ask_once() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    let answers = futures_util::future::join_all((0..8).map(|_| auth.verify(TOKEN))).await;
    assert!(answers.iter().all(Result::is_ok), "{answers:?}");
    assert_eq!(amplify.asked().len(), 1);
}

#[tokio::test]
async fn r9324000_a_token_amplify_has_no_session_for_is_refused_and_a_malformed_one_is_not_asked_about() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    amplify.session(Value::Null);
    assert_eq!(auth.verify(TOKEN).await, Err(AuthError::Invalid));
    assert_eq!(auth.verify("a; other=b").await, Err(AuthError::Invalid));
    assert_eq!(amplify.asked().len(), 1);

    amplify.session(live(json!({ "id": "deletedInAmplify" })));
    assert!(silence(&auth.verify(TOKEN).await), "a session of another user is no answer");
}

#[tokio::test]
async fn r9324000_in_an_outage_a_player_seen_lately_stays_and_an_unknown_session_waits() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    auth.verify(TOKEN).await.expect("a live session");
    amplify.silent();
    clock.charge(LIVE_MS).await;
    let user = auth.verify(TOKEN).await.expect("known a moment ago");
    assert_eq!((user.user_id.as_str(), user.email_verified), (ALICE, false), "R159: unverified in an outage");
    let before = amplify.asked().len();
    clock.charge(OUTAGE_MS - 1).await;
    auth.verify(TOKEN).await.expect("still known");
    assert_eq!(amplify.asked().len(), before, "R3209000: the silence is remembered");

    clock.charge(GRACE_MS).await;
    assert!(silence(&auth.verify(TOKEN).await), "not for longer than the grace");
    assert!(silence(&auth.verify("anotherToken.signature").await));

    amplify.session(live(json!({})));
    clock.charge(OUTAGE_MS).await;
    assert!(auth.verify(TOKEN).await.expect("back").email_verified);
}

#[tokio::test]
async fn r9324000_a_refused_publishable_key_is_our_fault_and_signs_nobody_out() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth_with_key(&clock, "wrong");
    assert!(silence(&auth.verify(TOKEN).await));
    assert_eq!(auth.password_grant("alice@example.test", "x").await, PasswordGrantOutcome::Unavailable);
}

#[tokio::test]
async fn r9324000_the_api_and_the_socket_say_try_again_in_an_outage_and_sign_in_first_otherwise() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let app = app_with(amplify.auth(&clock)).await;
    amplify.silent();
    let (status, body) = raw(&app, "GET", "/api/auth/me", Some(TOKEN), None).await;
    assert_eq!(status, 503, "{body}");
    assert_eq!(socket_close(&app).await, Some(WS_CLOSE.internal));

    amplify.session(Value::Null);
    clock.charge(OUTAGE_MS).await;
    let (status, body) = raw(&app, "GET", "/api/auth/me", Some(TOKEN), None).await;
    assert_eq!(status, 401, "{body}");
    assert_eq!(socket_close(&app).await, Some(WS_CLOSE.unauthorized));

    amplify.session(live(json!({})));
    let (status, body) = raw(&app, "GET", "/api/auth/me", Some(TOKEN), None).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn r9324001_a_session_of_an_account_with_an_authenticator_app_is_refused() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    for on in [json!(true), json!("true"), json!(1)] {
        amplify.session(live(json!({ "twoFactorEnabled": on })));
        assert_eq!(auth.verify(TOKEN).await, Err(AuthError::Invalid), "{on}");
    }
    for off in [json!(false), Value::Null] {
        amplify.session(live(json!({ "twoFactorEnabled": off })));
        assert!(auth.verify(TOKEN).await.is_ok(), "{off}");
        clock.charge(LIVE_MS).await;
    }
    // Turned on while a session was open: refused at that session's next question.
    amplify.session(live(json!({ "twoFactorEnabled": true })));
    assert_eq!(auth.verify(TOKEN).await, Err(AuthError::Invalid));
}

#[tokio::test]
async fn r1443_a_password_sign_in_hands_back_the_session_cookie_and_tells_refusals_from_faults() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    let path = "/auth/sign-in/email";
    let grant = async || auth.password_grant("alice@example.test", "a password").await;
    let cookie = format!("{COOKIE}={TOKEN}; Max-Age=604800; Path=/; HttpOnly; Secure; SameSite=Lax");
    amplify.reply(path, 200, json!({ "user": { "emailVerified": true } }), &["other=1; Path=/", &cookie]);
    assert_eq!(
        grant().await,
        PasswordGrantOutcome::Granted(PasswordGrant {
            access_token: TOKEN.to_string(),
            refresh_token: None,
            expires_in: Some(604_800),
            email_verified: true,
            second_factor: None,
        })
    );
    auth.verify(TOKEN).await.expect("the token it handed back is the session's");

    // R9324001: the account's code is still to be asked, so there is no session yet.
    amplify.reply(path, 200, json!({ "twoFactorRedirect": true }), &["amplifygen3.two_factor=abc; Path=/"]);
    assert_eq!(grant().await, PasswordGrantOutcome::Unavailable);
    for (status, code, outcome) in [
        (401, "INVALID_EMAIL_OR_PASSWORD", PasswordGrantOutcome::Refused),
        (403, "EMAIL_NOT_VERIFIED", PasswordGrantOutcome::Refused),
        (403, "BANNED_USER", PasswordGrantOutcome::Refused),
        (429, "", PasswordGrantOutcome::RateLimited),
        (403, "ACCOUNT_TEMPORARILY_LOCKED", PasswordGrantOutcome::RateLimited),
        (403, "INVALID_ORIGIN", PasswordGrantOutcome::Unavailable),
        (500, "", PasswordGrantOutcome::Unavailable),
    ] {
        amplify.reply(path, status, json!({ "code": code }), &[]);
        assert_eq!(grant().await, outcome, "{status} {code}");
    }
}

#[tokio::test]
async fn r9324000_deleting_an_account_signs_the_call_with_amplifys_id_and_drops_its_sessions() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    let path = "/auth/admin/remove-user";
    auth.verify(TOKEN).await.expect("a live session");

    amplify.reply(path, 500, Value::Null, &[]);
    assert!(silence(&auth.delete_user(ALICE).await), "not deleted, so the player is told to try again");
    amplify.reply(path, 200, json!({ "success": true }), &[]);
    auth.delete_user(ALICE).await.expect("deleted");
    let (_, signature, body) = amplify.asked().pop().expect("a call");
    assert_eq!(body, json!({ "userId": ALICE_IN_AMPLIFY }).to_string());
    assert!(signature.starts_with("AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/"), "{signature}");
    assert!(!signature.contains("the-secret-half"));

    let before = amplify.asked().len();
    assert_eq!(auth.verify(TOKEN).await, Err(AuthError::Invalid), "asked again, and the account is gone");
    assert_eq!(amplify.asked().len(), before + 1);
    auth.delete_user(ALICE).await.expect("one already gone counts as deleted");
    assert_eq!(amplify.asked().len(), before + 1, "with nothing to ask");
}

#[tokio::test]
async fn r9324000_an_account_amplify_no_longer_holds_counts_as_deleted() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    amplify.reply("/auth/admin/remove-user", 404, json!({ "code": "USER_NOT_FOUND" }), &[]);
    amplify.auth(&clock).delete_user(ALICE).await.expect("gone already");
}

#[test]
fn r9324000_amplify_boots_only_with_its_address_its_public_key_and_an_aws_key() {
    let database = ("AMPLIFY_DATABASE_URL", "postgres://amplify_admin@x.db.amplify.app:5432/amplify");
    let whole = [
        ("DATABASE_KIND", "amplify"),
        database,
        ("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
        ("AWS_SECRET_ACCESS_KEY", "the-secret-half"),
        ("AWS_REGION", "us-east-2"),
        ("AMPLIFY_BACKEND_URL", "https://x.backend.amplify.app"),
        ("AMPLIFY_BACKEND_PUBLISHABLE_KEY", KEY),
    ];
    load_env(&env_with(&whole)).expect("every setting");
    let problems = load_env(&env_with(&whole[..2])).expect_err("none of them").to_string();
    for (name, _) in &whole[2..] {
        assert!(problems.contains(name), "{name}: {problems}");
    }
    load_env(&env_with(&[])).expect("Supabase needs none of them");
}
