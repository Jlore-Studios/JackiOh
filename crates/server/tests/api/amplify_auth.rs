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
use jackioh_server::auth::second_factor::code_for;
use jackioh_server::auth::{Auth, AuthError, PasswordGrant, PasswordGrantOutcome};
use jackioh_server::aws::{AwsKey, Signer};
use jackioh_server::config::{
    AUTH_SESSION_LIVE_CACHE_SECONDS, AUTH_SESSION_OUTAGE_CACHE_SECONDS, AUTH_SESSION_OUTAGE_GRACE_SECONDS,
    SECOND_FACTOR_CODE_SECONDS, SECOND_FACTOR_PROOF_SECONDS, SECOND_FACTOR_TRIES_PER_WINDOW,
    SECOND_FACTOR_WINDOW_MS,
};
use jackioh_server::db::amplify::Accounts;
use jackioh_server::env::load_env;
use jackioh_server::jlore::Login;
use jackioh_server::seal::EngineKeys;

use super::auth::{Clock, app_with, raw};
use crate::support::deps::env_with;
use crate::support::socket::{create_fake_socket, settle};

pub(super) const ALICE: &str = "a11ce000-0000-4000-8000-000000000001";
/// Amplify's own id for her, which is no uuid.
const ALICE_IN_AMPLIFY: &str = "q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu";
pub(super) const TOKEN: &str = "mP0aL9sK8dJ7fH6g.c2lnbmF0dXJl%2Bx%2F0%3D";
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

/// Amplify's auth service: 403 from its front without a `User-Agent` (R9324010), 401 without the key or a
/// signature, else what the test set for the path.
#[derive(Clone)]
pub(super) struct Amplify {
    url: String,
    state: Arc<Mutex<Backed>>,
}

async fn answer(State(state): State<Arc<Mutex<Backed>>>, request: Request) -> Response {
    if !request.headers().contains_key("user-agent") {
        return (StatusCode::FORBIDDEN, "Request blocked because it has no User-Agent header.")
            .into_response();
    }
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
    pub(super) async fn start() -> Amplify {
        let state = Arc::new(Mutex::new(Backed::default()));
        let routes = axum::Router::new().fallback(answer).with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free local port");
        let url = format!("http://{}", listener.local_addr().expect("the bound address"));
        tokio::spawn(async move { axum::serve(listener, routes).await });
        let amplify = Amplify { url, state };
        amplify.session(live(json!({})));
        amplify
    }

    pub(super) fn reply(&self, path: &'static str, status: u16, body: Value, cookies: &[&str]) {
        let cookies = cookies.iter().map(|cookie| cookie.to_string()).collect();
        self.state.lock().expect("the state").replies.insert(path, (status, body, cookies));
    }

    pub(super) fn session(&self, body: Value) {
        self.reply("/auth/get-session", 200, body, &[]);
    }

    pub(super) fn silent(&self) {
        self.reply("/auth/get-session", 503, Value::Null, &[]);
    }

    pub(super) fn asked(&self) -> Vec<(String, String, String)> {
        self.state.lock().expect("the state").asked.clone()
    }

    fn auth(&self, clock: &Clock) -> Auth {
        self.auth_with_key(clock, KEY)
    }

    fn auth_with_key(&self, clock: &Clock, key: &str) -> Auth {
        self.auth_with(clock, key, None)
    }

    pub(super) fn auth_without_login(&self, clock: &Clock) -> Auth {
        self.auth(clock)
    }

    /// Signed in through the Jlore Studios login (`jlore.rs`).
    pub(super) fn auth_with_login(&self, clock: &Clock, login: Login) -> Auth {
        self.auth_with(clock, KEY, Some(login))
    }

    fn auth_with(&self, clock: &Clock, key: &str, login: Option<Login>) -> Auth {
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
            accounts: Accounts::held(held),
            keys: EngineKeys::new(Some([7; 32]), Vec::new()).expect("one key"),
            login,
            login_domain: "id.example.test".to_string(),
            now: Some(Arc::new(move || clock.now())),
        }))
    }
}

/// `GET /auth/get-session`'s answer for Alice, with `user`'s fields over hers.
pub(super) fn live(user: Value) -> Value {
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

/// The front of a real backend answers 403 to a request that names no client, as reqwest's own do.
#[tokio::test]
async fn r9324010_the_server_names_itself_so_amplifys_front_lets_it_through() {
    let amplify = Amplify::start().await;
    let nameless = reqwest::Client::new().get(format!("{}/auth/get-session", amplify.url)).send().await;
    assert_eq!(nameless.expect("an answer").status(), 403);
    assert!(amplify.asked().is_empty(), "the front refused it");
    let auth = amplify.auth(&Clock::new());
    assert_eq!(auth.verify(TOKEN).await.expect("a live session").user_id, ALICE);
    amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    auth.delete_user(ALICE).await.expect("the signed call gets through too");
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
    assert_eq!(auth.password_grant("alice@example.test", "x", None).await, PasswordGrantOutcome::Unavailable);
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

const FACTOR: &str = "/api/auth/second-factor";
const PROVE: &str = "/api/auth/second-factor/prove";
/// Another sign-in to Alice's account, by Google or anything else.
const OTHER: &str = "zZ9yY8xX7wW6vV5u.c2lnbmF0dXJl";
const STEP_MS: i64 = SECOND_FACTOR_CODE_SECONDS * 1000;

/// `raw`, with the answer read as JSON (null for an empty one).
async fn send(app: &Arc<App>, method: &str, path: &str, token: &str, body: Option<Value>) -> (u16, Value) {
    let (status, text) = raw(app, method, path, Some(token), body).await;
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn state_of(app: &Arc<App>, token: &str) -> (bool, bool) {
    let (status, body) = send(app, "GET", FACTOR, token, None).await;
    assert_eq!(status, 200, "{body}");
    (body["on"] == true, body["proved"] == true)
}

async fn prove(app: &Arc<App>, token: &str, code: &str) -> u16 {
    raw(app, "POST", PROVE, Some(token), Some(json!({ "code": code }))).await.0
}

async fn me(app: &Arc<App>, token: &str) -> u16 {
    raw(app, "GET", "/api/auth/me", Some(token), None).await.0
}

/// Turns an app on from `TOKEN`'s session, and answers its secret.
async fn with_app_on(app: &Arc<App>, clock: &Clock) -> String {
    let (status, made) = send(app, "POST", FACTOR, TOKEN, None).await;
    assert_eq!(status, 201, "{made}");
    let secret = made["secret"].as_str().expect("a secret").to_string();
    assert_eq!(prove(app, TOKEN, &code_for(&secret, clock.now())).await, 204);
    secret
}

#[tokio::test]
async fn r9324001_every_sign_in_owes_the_code_however_it_was_made() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let app = app_with(amplify.auth(&clock)).await;
    assert_eq!(me(&app, OTHER).await, 200, "no app, so no code");
    let secret = with_app_on(&app, &clock).await;

    assert_eq!(me(&app, TOKEN).await, 200, "the session that turned it on proved it");
    assert_eq!(me(&app, OTHER).await, 401, "one open since before is refused at once");
    assert_eq!(state_of(&app, OTHER).await, (true, false), "and can learn why");
    clock.charge(STEP_MS).await;
    assert_eq!(prove(&app, OTHER, &code_for(&secret, clock.now())).await, 204);
    assert_eq!((me(&app, OTHER).await, state_of(&app, OTHER).await), (200, (true, true)));
    assert!(app.auth.verify(OTHER).await.expect("proved").second_factor, "R3074000");

    clock.charge(SECOND_FACTOR_PROOF_SECONDS * 1000).await;
    assert_eq!(me(&app, OTHER).await, 401, "a proof does not last for ever");
}

#[tokio::test]
async fn r9324002_an_app_counts_only_once_its_code_is_proved() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let app = app_with(amplify.auth(&clock)).await;
    assert_eq!(prove(&app, TOKEN, "000000").await, 404, "no app to prove");
    let (_, first) = send(&app, "POST", FACTOR, TOKEN, None).await;
    let (_, second) = send(&app, "POST", FACTOR, TOKEN, None).await;
    assert_ne!(first["secret"], second["secret"], "started again, so a new secret");
    assert_eq!((state_of(&app, TOKEN).await, me(&app, OTHER).await), ((false, false), 200));

    let old = code_for(first["secret"].as_str().expect("a secret"), clock.now());
    let new = code_for(second["secret"].as_str().expect("a secret"), clock.now());
    assert_ne!(old, new);
    assert_eq!(prove(&app, TOKEN, &old).await, 400);
    assert_eq!(prove(&app, TOKEN, &new).await, 204);
    assert_eq!(raw(&app, "POST", FACTOR, Some(TOKEN), None).await.0, 409, "one app at a time");
}

#[tokio::test]
async fn r9324002_a_code_works_once() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let app = app_with(amplify.auth(&clock)).await;
    let secret = with_app_on(&app, &clock).await;
    let used = code_for(&secret, clock.now());
    assert_eq!(prove(&app, OTHER, &used).await, 400, "R665: seen over a shoulder, it is spent");
    clock.charge(STEP_MS).await;
    assert_eq!(prove(&app, OTHER, &used).await, 400);
    assert_eq!(prove(&app, OTHER, &code_for(&secret, clock.now())).await, 204);
}

#[tokio::test]
async fn r9324002_only_a_session_that_proved_the_code_turns_the_app_off() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let app = app_with(amplify.auth(&clock)).await;
    assert_eq!(raw(&app, "DELETE", FACTOR, Some(TOKEN), None).await.0, 404);
    with_app_on(&app, &clock).await;
    assert_eq!(raw(&app, "DELETE", FACTOR, Some(OTHER), None).await.0, 401);
    assert_eq!(raw(&app, "DELETE", FACTOR, Some(TOKEN), None).await.0, 204);
    assert_eq!((state_of(&app, OTHER).await, me(&app, OTHER).await), ((false, false), 200));
}

#[tokio::test]
async fn r9324003_an_account_gets_a_few_codes_a_window_whichever_session_asks() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let app = app_with(amplify.auth(&clock)).await;
    let secret = with_app_on(&app, &clock).await;
    for spent in 1..SECOND_FACTOR_TRIES_PER_WINDOW {
        let token = if spent % 2 == 0 { TOKEN } else { OTHER };
        assert_eq!(prove(&app, token, "no code").await, 400, "{spent}");
    }
    clock.charge(STEP_MS).await;
    let right = code_for(&secret, clock.now());
    let (status, body) = send(&app, "POST", PROVE, OTHER, Some(json!({ "code": right }))).await;
    assert_eq!(status, 429, "{body}");
    assert!(body["error"]["details"]["retryAfterMs"].as_i64().expect("a wait") > 0);
    assert_eq!(me(&app, TOKEN).await, 200, "a session already proved plays on");
    clock.charge(SECOND_FACTOR_WINDOW_MS).await;
    assert_eq!(prove(&app, OTHER, &code_for(&secret, clock.now())).await, 204);
}

#[tokio::test]
async fn r9324002_the_routes_want_a_live_session_and_a_site_on_amplify() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let app = app_with(amplify.auth(&clock)).await;
    for (method, path) in [("GET", FACTOR), ("POST", FACTOR), ("POST", PROVE), ("DELETE", FACTOR)] {
        let body = (path == PROVE).then(|| json!({ "code": "000000" }));
        assert_eq!(raw(&app, method, path, None, body.clone()).await.0, 401, "{method} {path}");
        amplify.session(Value::Null);
        assert_eq!(raw(&app, method, path, Some(TOKEN), body.clone()).await.0, 401, "{method} {path}");
        amplify.silent();
        assert_eq!(raw(&app, method, path, Some(TOKEN), body).await.0, 503, "R9324000: {method} {path}");
        amplify.session(live(json!({})));
    }
    assert_eq!(raw(&app, "POST", PROVE, Some(TOKEN), Some(json!({ "code": ["1", "2"] }))).await.0, 400);
}

#[tokio::test]
async fn r1443_a_password_sign_in_hands_back_the_session_cookie_and_tells_refusals_from_faults() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    let path = "/auth/sign-in/email";
    let grant = async || auth.password_grant("alice@example.test", "a password", None).await;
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

    // Amplify's own second step, which our settings leave off: no session came, so nobody is signed in.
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

#[tokio::test]
async fn r9324004_a_roblox_players_made_up_address_is_no_address() {
    let (amplify, clock) = (Amplify::start().await, Clock::new());
    let auth = amplify.auth(&clock);
    for made_up in ["1.ab@roblox.jackioh.invalid", "1.AB@ROBLOX.JackiOh.invalid"] {
        amplify.session(live(json!({ "email": made_up, "emailVerified": true })));
        clock.charge(AUTH_SESSION_OUTAGE_GRACE_SECONDS * 1000).await;
        let user = auth.verify(TOKEN).await.expect("signed in");
        assert_eq!((user.email, user.email_verified), (None, false), "{made_up}");
    }
    amplify.session(live(json!({ "email": "a@notroblox.jackioh.invalid", "emailVerified": true })));
    clock.charge(AUTH_SESSION_OUTAGE_GRACE_SECONDS * 1000).await;
    assert!(auth.verify(TOKEN).await.expect("signed in").email.is_some());
}
