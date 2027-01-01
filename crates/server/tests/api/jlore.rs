//! #10222: players of the Jlore Studios login, against a stand-in for the login and one for Amplify.

use std::sync::{Arc, Mutex};

use axum::Json;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit as _, Mac as _};
use serde_json::{Value, json};
use sha2::Sha256;
use tower::ServiceExt as _;

use jackioh_server::app::{App, now_ms, router};
use jackioh_server::auth::amplify::{Backend, Unsure};
use jackioh_server::auth::{Auth, AuthError};
use jackioh_server::config::{
    AUTH_SESSION_LIVE_CACHE_SECONDS, AUTH_SESSION_OUTAGE_GRACE_SECONDS, BAN_KEPT_DAYS, MS_PER_DAY,
};
use jackioh_server::db::store::ProfileStatus;
use jackioh_server::jlore::Login;
use jackioh_server::jlore::moving::only_way_in;
use jackioh_server::seal::EngineKeys;

use super::amplify_auth::{ALICE, Amplify, TOKEN, live};
use super::auth::{Clock, app_with, raw};

const ID: &str = "abcdefghijklmnopqrstuvwx27";
const DOMAIN: &str = "id.example.test";
const KEY: [u8; 32] = [9; 32];
const LIVE_MS: i64 = AUTH_SESSION_LIVE_CACHE_SECONDS * 1000;
/// When the session under test began, as Amplify writes it, and in epoch ms.
const BEGAN: &str = "2027-01-15T08:00:00.500Z";
const BEGAN_MS: i64 = 1_800_000_000_500;
const NOTICE: &str = "/api/jlore/notice";

fn signature(id: &str, time: &str, body: &str) -> String {
    let mut mac = <Hmac<Sha256>>::new_from_slice(&KEY).expect("a key");
    mac.update(format!("{id}.{time}.{body}").as_bytes());
    format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
}

#[derive(Default)]
struct Held {
    /// What `person.get` answers; `None` is a login that is down.
    person: Option<Value>,
    address: Option<&'static str>,
    asked: Vec<String>,
}

/// The login's own server: it answers only what is signed with the shared key.
#[derive(Clone)]
struct JloreLogin {
    url: String,
    held: Arc<Mutex<Held>>,
}

async fn answer(State(held): State<Arc<Mutex<Held>>>, request: Request) -> Response {
    let (path, id, time, signed) = {
        let text = |name: &str| {
            let value = request.headers().get(name).and_then(|value| value.to_str().ok());
            value.unwrap_or_default().to_string()
        };
        let path = request.uri().path().to_string();
        (path, text("webhook-id"), text("webhook-timestamp"), text("webhook-signature"))
    };
    let body = axum::body::to_bytes(request.into_body(), usize::MAX).await.expect("the body");
    let body = String::from_utf8(body.to_vec()).expect("UTF-8");
    assert_eq!(path, "/api/site/jackioh");
    assert!(id.starts_with("req_"), "{id}");
    assert_eq!(signed, signature(&id, &time, &body));
    let asked: Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(asked["sub"], ID);
    let action = asked["action"].as_str().expect("an action").to_string();
    let mut held = held.lock().expect("the state");
    held.asked.push(action.clone());
    let Some(person) = held.person.clone() else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    Json(match action.as_str() {
        "person.get" => json!({ "person": person }),
        "person.mail" => json!({ "address": held.address }),
        _ => json!({ "done": true }),
    })
    .into_response()
}

fn person(status: &str, version: i64) -> Value {
    json!({
        "sub": ID, "address": format!("{ID}@{DOMAIN}"), "status": status, "handle": "alice",
        "display_name": "Alice", "premium": false, "signed_out_at": 0, "version": version,
    })
}

impl JloreLogin {
    async fn start() -> JloreLogin {
        let held = Arc::new(Mutex::new(Held {
            person: Some(person("active", 1)),
            address: Some("alice@example.test"),
            asked: Vec::new(),
        }));
        let routes = axum::Router::new().fallback(answer).with_state(held.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free local port");
        let url = format!("http://{}", listener.local_addr().expect("the bound address"));
        tokio::spawn(async move { axum::serve(listener, routes).await });
        JloreLogin { url, held }
    }

    fn says(&self, person: Option<Value>) {
        self.held.lock().expect("the state").person = person;
    }

    fn address(&self, address: Option<&'static str>) {
        self.held.lock().expect("the state").address = address;
    }

    /// What was asked since the last look.
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.held.lock().expect("the state").asked)
    }
}

struct Site {
    amplify: Amplify,
    login: JloreLogin,
    clock: Clock,
    app: Arc<App>,
}

impl Site {
    async fn start() -> Site {
        let (amplify, login, clock) = (Amplify::start().await, JloreLogin::start().await, Clock::new());
        amplify.session(session(true));
        let ours = Login::new(&login.url, DOMAIN, KEY.to_vec());
        let app = app_with(amplify.auth_with_login(&clock, ours)).await;
        Site { amplify, login, clock, app }
    }

    async fn me(&self) -> (u16, Value) {
        let (status, body) = raw(&self.app, "GET", "/api/auth/me", Some(TOKEN), None).await;
        (status, serde_json::from_str(&body).unwrap_or(Value::Null))
    }

    /// The same, once what the server remembers of the session is old.
    async fn me_later(&self) -> u16 {
        self.clock.charge(LIVE_MS).await;
        self.me().await.0
    }

    async fn notice(&self, person: &Value) -> u16 {
        let body = json!({ "type": "changed", "person": person }).to_string();
        let time = (now_ms() / 1000).to_string();
        let signature = signature("msg_1", &time, &body);
        self.post(&time, &signature, body).await
    }

    async fn post(&self, time: &str, signature: &str, body: String) -> u16 {
        let request = Request::post(NOTICE)
            .header("content-type", "application/json")
            .header("webhook-id", "msg_1")
            .header("webhook-timestamp", time)
            .header("webhook-signature", signature)
            .body(Body::from(body))
            .expect("a request");
        router(self.app.clone()).oneshot(request).await.expect("an answer").status().as_u16()
    }
}

/// Amplify's answer for Alice once she signs in through the login.
fn session(verified: bool) -> Value {
    let mut body = live(json!({ "email": format!("{ID}@{DOMAIN}"), "emailVerified": verified }));
    body["session"]["createdAt"] = json!(BEGAN);
    body
}

#[tokio::test]
async fn r10222001_a_player_of_the_login_is_ours_and_their_stand_in_address_is_shown_to_nobody() {
    let site = Site::start().await;
    let (status, me) = site.me().await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(site.app.auth.verify(TOKEN).await.expect("signed in").user_id, ALICE);
    assert_eq!((&me["email"], &me["emailVerified"]), (&Value::Null, &json!(true)));
    assert_eq!(site.login.asked(), ["person.get", "person.mail"]);
}

#[tokio::test]
async fn r10222001_the_login_is_asked_once_so_a_player_plays_on_while_it_is_down() {
    let site = Site::start().await;
    site.login.says(None);
    assert_eq!(site.me().await.0, 503, "a first sign-in waits for the login, and is not signed out");
    site.login.says(Some(person("active", 1)));
    site.clock.charge(AUTH_SESSION_OUTAGE_GRACE_SECONDS * 1000).await;
    assert_eq!(site.me().await.0, 200);
    site.login.asked();

    site.login.says(None);
    site.clock.charge(AUTH_SESSION_OUTAGE_GRACE_SECONDS * 1000).await;
    assert_eq!(site.me().await.0, 200);
    assert!(site.login.asked().is_empty());
}

#[tokio::test]
async fn r10222001_a_stand_in_address_nobody_confirmed_opens_nothing() {
    let site = Site::start().await;
    site.amplify.session(session(false));
    assert_eq!(site.app.auth.verify(TOKEN).await, Err(AuthError::Invalid));
    site.amplify.session(live(json!({ "email": format!("max@{DOMAIN}"), "emailVerified": true })));
    assert_eq!(site.app.auth.verify(TOKEN).await, Err(AuthError::Invalid));
    assert!(site.login.asked().is_empty());
}

#[tokio::test]
async fn r10222008_a_player_of_the_login_who_takes_an_address_of_their_own_is_let_in_nowhere() {
    let site = Site::start().await;
    let own = || live(json!({ "email": "alice@example.test", "emailVerified": true }));
    let mut signed_up = own();
    signed_up["user"]["id"] = json!("Zb3uKq9vYtR2mXwL7cJhN5dPfS8aGeT1");
    signed_up["session"]["userId"] = signed_up["user"]["id"].clone();
    site.amplify.session(signed_up);
    assert_eq!(site.me_later().await, 401, "signed up before the login, and never let in here");
    site.amplify.session(own());
    assert_eq!(site.me_later().await, 200, "let in before the login, which does not know them");
    site.amplify.session(session(true));
    assert_eq!(site.me_later().await, 200);
    site.amplify.session(own());
    assert_eq!(site.me_later().await, 401);
    site.amplify.session(session(true));
    assert_eq!(site.me_later().await, 200, "with the stand-in back");
}

#[tokio::test]
async fn r10222002_an_account_the_login_shuts_is_refused_at_once_and_welcome_when_it_opens() {
    let site = Site::start().await;
    assert_eq!(site.me().await.0, 200);
    let mut version = 1;
    for shut in ["closed", "locked", "banned"] {
        version += 1;
        site.login.says(Some(person(shut, version)));
        assert_eq!(site.notice(&person(shut, version)).await, 204);
        assert_eq!(site.me().await.0, 401, "{shut}, without a wait");
        assert_eq!(site.me().await.0, 401, "{shut}");
        // Open again, and here before the notice of it is.
        version += 1;
        site.login.says(Some(person("active", version)));
        assert_eq!(site.me().await.0, 200, "{shut} no more");
    }
    site.login.says(Some(person("closed", version + 1)));
    assert_eq!(site.notice(&person("closed", version + 1)).await, 204);
    site.login.says(None);
    assert_eq!(site.me().await.0, 503, "shut, and nobody to say whether it still is");
}

#[tokio::test]
async fn r10222002_signing_out_everywhere_ends_the_sessions_that_began_before() {
    let site = Site::start().await;
    assert_eq!(site.me().await.0, 200);
    let mut out = person("active", 2);
    out["signed_out_at"] = json!(BEGAN_MS);
    assert_eq!(site.notice(&out).await, 204);
    assert_eq!(site.me().await.0, 200, "a session that began at that moment is the new one");
    out["signed_out_at"] = json!(BEGAN_MS + 1);
    out["version"] = json!(3);
    assert_eq!(site.notice(&out).await, 204);
    assert_eq!(site.me().await.0, 401);
}

#[tokio::test]
async fn r10222002_an_old_or_repeated_notice_changes_nothing() {
    let site = Site::start().await;
    site.login.says(Some(person("active", 5)));
    assert_eq!(site.me().await.0, 200);
    for old in [4, 5] {
        assert_eq!(site.notice(&person("banned", old)).await, 204);
        assert_eq!(site.me_later().await, 200, "version {old}");
    }
}

#[tokio::test]
async fn r10222002_a_notice_needs_the_logins_signature_and_a_whole_person() {
    let site = Site::start().await;
    assert_eq!(site.me().await.0, 200);
    let body = json!({ "type": "changed", "person": person("banned", 9) }).to_string();
    let time = (now_ms() / 1000).to_string();
    let right = signature("msg_1", &time, &body);
    assert_eq!(site.post(&time, "v1,AAAA", body.clone()).await, 401);
    assert_eq!(site.post(&time, &right, format!("{body} ")).await, 401, "not the text that was signed");
    let (status, _) =
        raw(&site.app, "POST", NOTICE, None, Some(json!({ "person": person("banned", 9) }))).await;
    assert_eq!(status, 401);
    assert_eq!(site.me_later().await, 200);
    assert_eq!(site.notice(&json!({ "sub": ID, "status": "banned" })).await, 400);

    let without = app_with(site.amplify.auth_without_login(&site.clock)).await;
    let (status, _) = raw(&without, "POST", NOTICE, None, Some(json!({}))).await;
    assert_eq!(status, 404, "R10222000: a site without the login takes no notices");
}

async fn has_profile(app: &App) -> bool {
    let mut tx = app.db.begin(Some(ALICE)).await.expect("a transaction");
    tx.profiles_get_by_user_id(ALICE).await.expect("a read").is_some()
}

#[tokio::test]
async fn r10222002_a_person_erased_at_the_login_is_erased_here() {
    let site = Site::start().await;
    let gone = json!({ "sub": ID, "status": "deleted", "version": 9_007_199_254_740_991_i64 });
    assert_eq!(site.notice(&gone).await, 204, "nobody we know");
    assert_eq!(site.me().await.0, 200);
    assert!(has_profile(&site.app).await);

    site.amplify.reply("/auth/admin/remove-user", 503, Value::Null, &[]);
    assert_eq!(site.notice(&gone).await, 503, "not done, so the login says it again");
    site.amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    assert_eq!(site.notice(&gone).await, 204);
    let removed = site.amplify.asked().iter().filter(|(path, ..)| path == "/auth/admin/remove-user").count();
    assert_eq!(removed, 2);
    assert!(!has_profile(&site.app).await);
    assert!(!site.login.asked().contains(&"site.left".to_string()), "the login knows");
}

#[tokio::test]
async fn r10222003_an_address_given_at_the_login_later_counts_when_the_player_says_so() {
    let site = Site::start().await;
    site.login.address(None);
    let look = || raw(&site.app, "POST", "/api/jlore/address", Some(TOKEN), None);
    let (_, me) = site.me().await;
    assert_eq!(me["emailVerified"], false, "a Roblox player who skipped it");
    assert_eq!(look().await, (200, json!({ "emailVerified": false }).to_string()));

    site.login.address(Some("alice@example.test"));
    assert_eq!(look().await, (200, json!({ "emailVerified": true }).to_string()));
    assert_eq!(site.me().await.1["emailVerified"], true);
}

#[tokio::test]
async fn r10222003_a_mail_goes_where_the_login_says_now() {
    let site = Site::start().await;
    let stand_in = format!("{ID}@{DOMAIN}");
    assert_eq!(site.app.auth.mail_to(&stand_in).await.as_deref(), Some("alice@example.test"));
    assert_eq!(site.app.auth.mail_to("max@example.test").await.as_deref(), Some("max@example.test"));
    site.login.address(None);
    assert_eq!(site.app.auth.mail_to(&stand_in).await, None);
    site.login.says(None);
    assert_eq!(site.app.auth.mail_to(&stand_in).await, None, "never to the stand-in");
    let without = app_with(site.amplify.auth_without_login(&site.clock)).await;
    assert_eq!(without.auth.mail_to(&stand_in).await, None, "nor from a site put back to before the login");
}

#[tokio::test]
async fn r10222004_deleting_the_jackioh_account_leaves_the_login_and_tells_it() {
    let site = Site::start().await;
    site.amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    let delete = || raw(&site.app, "DELETE", "/api/account", Some(TOKEN), None);
    assert_eq!(site.me().await.0, 200);
    site.login.asked();
    assert_eq!(delete().await.0, 204);
    assert_eq!(site.login.asked(), ["site.left"]);
}

#[tokio::test]
async fn r10222004_a_login_that_is_down_stops_no_deletion() {
    let site = Site::start().await;
    site.amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    assert_eq!(site.me().await.0, 200);
    site.login.says(None);
    assert_eq!(raw(&site.app, "DELETE", "/api/account", Some(TOKEN), None).await.0, 204);
}

impl Site {
    async fn becomes(&self, status: ProfileStatus) {
        let mut tx = self.app.db.begin(Some(ALICE)).await.expect("a transaction");
        let profile = tx.profiles_get_by_user_id(ALICE).await.expect("the read").expect("a profile");
        tx.profiles_set_status(&profile.id, status).await.expect("the write");
        tx.commit().await.expect("the commit");
    }

    /// Whether a kept ban would find the player with this Jlore ID or this address, `days` from now.
    async fn is_known(&self, kind: &str, value: &str, days: i64) -> bool {
        let Auth::Amplify(auth) = &self.app.auth else { panic!("on Amplify") };
        let marks = EngineKeys::new(Some([7; 32]), Vec::new()).expect("one key").marks(kind, value);
        let now = self.clock.now() + days * MS_PER_DAY;
        auth.accounts.recall_ban(ALICE, &marks, now).await.expect("the read")
    }
}

#[tokio::test]
async fn r10222009_a_banned_player_who_deletes_their_account_is_known_by_id_and_address() {
    let site = Site::start().await;
    site.amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    site.login.address(Some("Alice@Example.test"));
    assert_eq!(site.me().await.0, 200);
    site.becomes(ProfileStatus::Banned).await;
    assert_eq!(raw(&site.app, "DELETE", "/api/account", Some(TOKEN), None).await.0, 204);
    for (kind, value) in [("jlore id", ID), ("address", "alice@example.test")] {
        assert!(site.is_known(kind, value, BAN_KEPT_DAYS - 1).await, "{kind}");
        assert!(!site.is_known(kind, value, BAN_KEPT_DAYS).await, "{kind}, after its time");
    }
    assert!(!site.is_known("address", "max@example.test", 0).await);
}

#[tokio::test]
async fn r10222009_a_login_that_is_down_leaves_the_id_alone_known() {
    let site = Site::start().await;
    site.amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    assert_eq!(site.me().await.0, 200);
    site.becomes(ProfileStatus::Banned).await;
    site.login.says(None);
    assert_eq!(raw(&site.app, "DELETE", "/api/account", Some(TOKEN), None).await.0, 204);
    assert!(site.is_known("jlore id", ID, 0).await);
    assert!(!site.is_known("address", "alice@example.test", 0).await);
}

#[tokio::test]
async fn r10222009_a_banned_player_erased_at_the_login_is_known_since_they_asked_for_it() {
    let site = Site::start().await;
    site.amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    assert_eq!(site.me().await.0, 200);
    site.becomes(ProfileStatus::Banned).await;
    assert_eq!(site.notice(&person("closed", 2)).await, 204);
    assert!(site.is_known("address", "alice@example.test", 0).await);
    site.login.says(None);
    let gone = json!({ "sub": ID, "status": "deleted", "version": 9_007_199_254_740_991_i64 });
    assert_eq!(site.notice(&gone).await, 204);
    assert!(!has_profile(&site.app).await);
    assert!(
        site.is_known("jlore id", ID, 0).await && site.is_known("address", "alice@example.test", 0).await
    );
}

#[tokio::test]
async fn r10222009_a_login_that_does_not_say_the_address_is_asked_for_it_again() {
    let site = Site::start().await;
    assert_eq!(site.me().await.0, 200);
    site.becomes(ProfileStatus::Banned).await;
    site.login.says(None);
    assert_eq!(site.notice(&person("closed", 2)).await, 503);
    assert_eq!(site.me().await.0, 503, "shut all the same");
    site.login.says(Some(person("closed", 2)));
    assert_eq!(site.notice(&person("closed", 2)).await, 204);
    assert!(site.is_known("address", "alice@example.test", 0).await);
}

#[tokio::test]
async fn r10222009_a_notice_lets_nobody_in_before_their_kept_ban_is_looked_for() {
    let site = Site::start().await;
    site.login.says(None);
    assert_eq!(site.me().await.0, 503, "signed in, and the login has not said who they are");
    assert_eq!(site.notice(&person("active", 1)).await, 503, "nor what their address is");
    site.login.says(Some(person("active", 1)));
    site.login.asked();
    assert_eq!(site.notice(&person("active", 1)).await, 204);
    assert_eq!(site.login.asked(), ["person.mail"]);
    assert_eq!(site.notice(&person("active", 2)).await, 204);
    assert!(site.login.asked().is_empty(), "once they are in");
}

#[tokio::test]
async fn r10222009_only_a_ban_is_kept_and_a_deletion_forgets_none() {
    let site = Site::start().await;
    site.amplify.reply("/auth/admin/remove-user", 200, json!({ "success": true }), &[]);
    assert_eq!(site.me().await.0, 200);
    assert_eq!(site.notice(&person("closed", 2)).await, 204);
    assert!(!site.is_known("jlore id", ID, 0).await);
    site.login.says(Some(person("active", 3)));
    assert_eq!(site.me_later().await, 200);
    site.app.auth.keep_ban(ALICE).await.expect("kept");
    assert_eq!(raw(&site.app, "DELETE", "/api/account", Some(TOKEN), None).await.0, 204, "not banned yet");
    assert!(
        site.is_known("jlore id", ID, 0).await && site.is_known("address", "alice@example.test", 0).await
    );
}

/// Amplify's sign-in with only these ways on. It answers as the real one did on 2026-12-31.
async fn amplify_with(on: &'static [&'static str]) -> Backend {
    busy_amplify(on, 0).await
}

/// The same, once it has answered `busy` questions with a 429.
async fn busy_amplify(on: &'static [&'static str], busy: usize) -> Backend {
    let asked = Arc::new(Mutex::new(0));
    let answer = async move |request: Request| {
        assert_eq!(request.headers()["apikey"], "public");
        let before = {
            let mut asked = asked.lock().expect("the count");
            *asked += 1;
            *asked - 1
        };
        if before < busy {
            return (StatusCode::TOO_MANY_REQUESTS, [("x-retry-after", "0")], "{}").into_response();
        }
        let path = request.uri().path().to_string();
        let body = axum::body::to_bytes(request.into_body(), 4096).await.expect("a body");
        let body: Value = serde_json::from_slice(&body).expect("JSON");
        let way = match path.as_str() {
            "/auth/sign-in/social" => body["provider"].as_str().expect("a provider"),
            "/auth/sign-in/email" => "password",
            "/auth/sign-in/email-otp" => "emailed code",
            other => panic!("{other}"),
        };
        let (status, code) = match (way, on.contains(&way)) {
            _ if on.contains(&"trouble") => (500, "INTERNAL"),
            ("password", _) if on.contains(&"locked") => (403, "ACCOUNT_TEMPORARILY_LOCKED"),
            ("password", true) => (401, "INVALID_EMAIL_OR_PASSWORD"),
            ("password", false) => (400, "EMAIL_PASSWORD_DISABLED"),
            ("emailed code", true) => (400, "INVALID_OTP"),
            ("emailed code", false) => return StatusCode::NOT_FOUND.into_response(),
            (_, true) => {
                return Json(json!({ "url": "https://provider.test", "redirect": false })).into_response();
            }
            (_, false) => (404, "PROVIDER_NOT_FOUND"),
        };
        (StatusCode::from_u16(status).expect("a status"), Json(json!({ "code": code }))).into_response()
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("http://{}", listener.local_addr().expect("the address"));
    tokio::spawn(async move { axum::serve(listener, axum::Router::new().fallback(answer)).await });
    Backend { url, publishable_key: "public".to_string() }
}

#[tokio::test]
async fn r10222008_no_start_goes_on_while_amplify_has_another_way_in() {
    let only = amplify_with(&["jlore"]).await;
    assert_eq!(only.other_ways_in().await, Ok(vec![]));
    for moving in [true, false] {
        only_way_in(&only, moving).await.expect("nothing else is open");
    }
    for (on, way) in [
        (&["jlore", "google"] as &[_], "google"),
        (&["jlore", "roblox"], "roblox"),
        (&["jlore", "password"], "password"),
        (&["jlore", "locked"], "password"),
        (&["jlore", "emailed code"], "emailed code"),
        // The settings of before the login.
        (&["google", "roblox", "password", "emailed code"], "google, roblox, password, emailed code"),
    ] {
        let backend = amplify_with(on).await;
        for moving in [true, false] {
            let stopped = only_way_in(&backend, moving).await.expect_err(way).to_string();
            assert!(stopped.contains(&format!("signs in by {way}:")), "{stopped}");
        }
    }
    let silent = Backend { url: "http://127.0.0.1:1".to_string(), publishable_key: "public".to_string() };
    for unclear in [silent, amplify_with(&["trouble"]).await, amplify_with(&[]).await] {
        only_way_in(&unclear, true).await.expect_err("nobody is moved on a guess");
        only_way_in(&unclear, false).await.expect("those signed in play on");
    }

    // A start that was refused leaves Amplify's limit used up for the next one.
    let first = busy_amplify(&["jlore", "google"], 5).await;
    assert_eq!(first.other_ways_in().await, Ok(vec!["google"]), "asked again");
    assert_eq!(busy_amplify(&["jlore"], 5).await.other_ways_in().await, Ok(vec![]));
    for moving in [true, false] {
        let busy = busy_amplify(&["jlore", "google"], usize::MAX).await;
        assert_eq!(busy.other_ways_in().await, Err(Unsure::TooMany));
        only_way_in(&busy, moving).await.expect_err("it is up, so no start goes on unasked");
    }
}
