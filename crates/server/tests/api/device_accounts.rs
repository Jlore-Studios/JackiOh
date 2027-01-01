//! Device accounts (`src/device_accounts/`, #10417): making one, the routes its key reaches, the check with
//! Cloudflare (a stand-in here) and the hourly limit. Deletion is in `retention.rs`, the games' cap in `src/seats.rs`.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::response::IntoResponse;
use serde_json::{Value, json};

use jackioh_server::actor::ws_server::WS_CLOSE;
use jackioh_server::api::consent::utc_year_month;
use jackioh_server::api::http::AuthLevel;
use jackioh_server::app::{self, App, ROUTES, SOCKET_PATHS, now_ms};
use jackioh_server::bot_api::token_hash;
use jackioh_server::config::{
    DEVICE_ACCOUNT_TOUCH_EVERY_MS, DEVICE_ACCOUNTS_PER_ADDRESS_PER_HOUR, MIN_ACCOUNT_AGE_YEARS, MS_PER_HOUR,
    TERMS_VERSION, TURNSTILE_TOKEN_MAX_BYTES,
};
use jackioh_server::db::store::{ProfileKind, ProfileStatus, TermsSource};
use jackioh_server::env::load_env;

use crate::actor::duos::{PROMPTLY, serve};
use crate::support::common::code_is;
use crate::support::deps::{call, env_with, json_request, record_logs, send};
use crate::support::store::{account, fake_lock, q, uuid};
use crate::support::test_app::{TestAppOptions, test_app_with, test_env};

const DEVICES: &str = "/api/device-accounts";
const SITE_KEY: &str = "0x-a-site-key";
const SECRET: &str = "0x-a-secret";
const OUR_HOST: &str = "play.jackioh.test";

/// Every signed-in route a device account may reach, written out here so that opening one changes this test, and
/// what the walk below is answered there: it names no lobby or match that exists and sends an empty body. One is not
/// here: `POST /api/battlegrounds/queue` answers an empty body as the ranked queue (R10421000).
const OPEN_TO_DEVICES: [(&str, &str, u16); 28] = [
    ("GET", "/api/auth/me", 200),
    ("POST", "/api/queue", 200),
    ("DELETE", "/api/queue", 200),
    ("POST", "/api/lobbies", 400),
    ("GET", "/api/lobbies", 200),
    ("GET", "/api/lobbies/:code", 404),
    ("POST", "/api/lobbies/:code/enter", 404),
    ("POST", "/api/lobbies/:code/leave", 404),
    ("POST", "/api/lobbies/:code/remove", 400),
    ("POST", "/api/lobbies/:code/settings", 404),
    ("POST", "/api/lobbies/:code/pick", 404),
    ("POST", "/api/lobbies/:code/ready", 400),
    ("POST", "/api/lobbies/:code/start", 404),
    ("POST", "/api/matches/:matchId/rematch", 400),
    ("GET", "/api/matches/:matchId/rematch", 404),
    ("DELETE", "/api/battlegrounds/queue", 200),
    ("GET", "/api/battlegrounds/games/:id", 404),
    ("POST", "/api/battlegrounds/lobbies", 201),
    ("GET", "/api/battlegrounds/lobbies", 200),
    ("GET", "/api/battlegrounds/lobbies/:code", 404),
    ("POST", "/api/battlegrounds/lobbies/:code/join", 404),
    ("POST", "/api/battlegrounds/lobbies/:code/leave", 404),
    ("POST", "/api/battlegrounds/lobbies/:code/remove", 404),
    ("POST", "/api/battlegrounds/lobbies/:code/move", 404),
    ("POST", "/api/battlegrounds/lobbies/:code/settings", 404),
    ("POST", "/api/battlegrounds/lobbies/:code/bot", 404),
    ("POST", "/api/battlegrounds/lobbies/:code/ready", 400),
    ("POST", "/api/battlegrounds/lobbies/:code/start", 404),
];

/// What the stand-in for `siteverify` was asked, and whether it is up.
#[derive(Default)]
struct Cloudflare {
    asked: Mutex<Vec<Value>>,
    spent: Mutex<BTreeSet<String>>,
    down: AtomicBool,
}

impl Cloudflare {
    fn asked(&self) -> usize {
        self.asked.lock().expect("the requests").len()
    }
}

/// Answers by the token's name: `good-…` once, `elsewhere-…` for another site, `hang` never, any other refused.
async fn siteverify(State(cloudflare): State<Arc<Cloudflare>>, body: String) -> axum::response::Response {
    let asked: Value = serde_json::from_str(&body).expect("a JSON body");
    let token = asked["response"].as_str().expect("a token").to_string();
    let secret = asked["secret"].clone();
    cloudflare.asked.lock().expect("the requests").push(asked);
    if token == "hang" {
        std::future::pending::<()>().await;
    }
    if cloudflare.down.load(Ordering::SeqCst) {
        return (axum::http::StatusCode::BAD_GATEWAY, "<html>bad gateway</html>").into_response();
    }
    let refused = |code: &str| json!({ "success": false, "error-codes": [code] });
    let passed = |hostname: &str| json!({ "success": true, "hostname": hostname, "error-codes": [] });
    let answer = if secret != json!(SECRET) {
        refused("invalid-input-secret")
    } else if !cloudflare.spent.lock().expect("the tokens").insert(token.clone()) {
        refused("timeout-or-duplicate")
    } else if token.starts_with("good-") {
        passed(OUR_HOST)
    } else if token.starts_with("elsewhere-") {
        passed("elsewhere.example")
    } else {
        refused("invalid-input-response")
    };
    axum::Json(answer).into_response()
}

async fn cloudflare() -> (Arc<Cloudflare>, String) {
    let state = Arc::new(Cloudflare::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
    let url = format!("http://{}/siteverify", listener.local_addr().expect("its address"));
    let router = axum::Router::new().fallback(siteverify).with_state(Arc::clone(&state));
    tokio::spawn(async move { axum::serve(listener, router).await });
    (state, url)
}

async fn app_at(url: String, extra: &[(&str, &str)]) -> Arc<App> {
    let ours = format!("https://{OUR_HOST}");
    let base = [
        ("GUEST_PLAY", "on"),
        ("TURNSTILE_SITE_KEY", SITE_KEY),
        ("TURNSTILE_SECRET_KEY", SECRET),
        ("PUBLIC_ORIGINS", ours.as_str()),
    ];
    test_app_with(TestAppOptions {
        env: base
            .iter()
            .chain(extra)
            .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
            .collect(),
        turnstile_url: Some(url),
        ..TestAppOptions::default()
    })
    .await
}

/// An app with the switch on and both keys, and the Cloudflare it asks.
async fn open_app() -> (Arc<App>, Arc<Cloudflare>) {
    let (state, url) = cloudflare().await;
    (app_at(url, &[]).await, state)
}

/// A whole answer of a visitor born `years` before this year.
fn visitor(token: &str, years: i32) -> Value {
    let (year, _) = utc_year_month(now_ms());
    json!({
        "termsVersion": TERMS_VERSION, "birthYear": year - years, "birthMonth": 1, "turnstileToken": token,
    })
}

fn grown(token: &str) -> Value {
    visitor(token, MIN_ACCOUNT_AGE_YEARS + 1)
}

async fn post(app: &Arc<App>, body: Value) -> (u16, Value) {
    let (status, _, body) = call(app, "POST", DEVICES, None, body).await;
    (status, body)
}

async fn made(app: &Arc<App>, token: &str) -> String {
    let (status, body) = post(app, grown(token)).await;
    assert_eq!(status, 201, "{body}");
    body["key"].as_str().expect("a key").to_string()
}

async fn device_call(app: &Arc<App>, method: &str, path: &str, key: &str) -> (u16, Value) {
    // The queue is open to a device account for Casual alone (R10418000).
    let body = if path == "/api/queue" { json!({ "mode": "random", "ranked": false }) } else { json!({}) };
    let mut request = json_request(method, path, &body, None, None);
    request.headers_mut().insert("authorization", format!("Device {key}").parse().expect("a header"));
    let (status, _, body) = send(app, request).await;
    (status, body)
}

async fn devices(app: &App) -> usize {
    let data = fake_lock(app).await;
    let profiles = data.tables.profiles.iter().filter(|row| row.kind == ProfileKind::Device).count();
    assert_eq!(profiles, data.tables.device_accounts.len(), "a device account is a profile and its row");
    profiles
}

#[tokio::test]
async fn r10417000_a_good_token_makes_a_guest_whose_key_is_stored_only_as_a_hash() {
    let logs = record_logs();
    let (app, cloudflare) = open_app().await;
    let (status, _, shown) = call(&app, "GET", DEVICES, None, Value::Null).await;
    assert_eq!((status, shown), (200, json!({ "open": true, "siteKey": SITE_KEY })));

    let (status, body) = post(&app, grown("good-1")).await;
    assert_eq!((status, &body["username"]), (201, &json!("Guest#1")), "{body}");
    let key = body["key"].as_str().expect("a key").to_string();
    assert!(key.starts_with("jkd_"), "a prefix a secret scanner can find");
    assert_eq!(
        *cloudflare.asked.lock().expect("the requests"),
        [json!({ "secret": SECRET, "response": "good-1" })],
        "asked once, and never told the visitor's address"
    );

    let row = fake_lock(&app).await.tables.device_accounts[0].clone();
    assert_eq!(row.key_hash, token_hash(&key));
    let profile = q!(app, profiles_get_by_id(&row.profile_id)).expect("its profile");
    assert_eq!((profile.kind, profile.status), (ProfileKind::Device, ProfileStatus::Pending));

    // R757000, R757001: that the check passed and what was agreed to, and never the birth date.
    let consent = q!(app, consent_get(&row.profile_id));
    assert_eq!(consent.age_min, Some(MIN_ACCOUNT_AGE_YEARS));
    assert_eq!(consent.terms.len(), 1);
    assert_eq!(
        (consent.terms[0].version.as_str(), consent.terms[0].source),
        (TERMS_VERSION, TermsSource::Signup)
    );

    let (status, me) = device_call(&app, "GET", "/api/auth/me", &key).await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(me["deviceAccount"], json!(true), "{me}");
    assert_eq!(me["needsInviteCode"], json!(false), "{me}");
    assert_eq!((&me["ageCheckOwed"], &me["termsOwed"]), (&json!(false), &json!(false)), "{me}");

    for entry in logs.entries() {
        let line = format!("{entry:?}");
        assert!(!line.contains(&key) && !line.contains("good-1") && !line.contains(SECRET), "{line}");
    }
    assert_eq!(made(&app, "good-2").await.len(), key.len());
    let names: Vec<String> = fake_lock(&app)
        .await
        .tables
        .profiles
        .iter()
        .filter(|row| row.kind == ProfileKind::Device)
        .map(|row| row.username())
        .collect();
    assert_eq!(names, ["Guest#1", "Guest#2"]);
}

#[tokio::test]
async fn r10417000_an_under_age_answer_makes_nothing_and_never_asks_cloudflare() {
    let (app, cloudflare) = open_app().await;
    let (status, body) = post(&app, visitor("good-1", MIN_ACCOUNT_AGE_YEARS - 1)).await;
    assert_eq!(status, 403, "{body}");
    assert!(code_is(&body, "under_age"), "{body}");
    let mut unborn = grown("good-1");
    unborn.as_object_mut().expect("an object").remove("birthYear");
    let mut unchecked = grown("good-1");
    unchecked.as_object_mut().expect("an object").remove("turnstileToken");
    for bad in [unborn, unchecked, grown(&"x".repeat(TURNSTILE_TOKEN_MAX_BYTES + 1))] {
        let (status, body) = post(&app, bad).await;
        assert_eq!(status, 400, "{body}");
    }
    assert_eq!((devices(&app).await, cloudflare.asked()), (0, 0));
}

#[tokio::test]
async fn r10417000_old_terms_are_update_required() {
    let (app, cloudflare) = open_app().await;
    let mut old = grown("good-1");
    old["termsVersion"] = json!("2000-01-01/2000-01-01");
    let (status, body) = post(&app, old).await;
    assert_eq!(status, 409, "{body}");
    assert!(code_is(&body, "update_required"), "{body}");
    assert_eq!((devices(&app).await, cloudflare.asked()), (0, 0));
}

#[tokio::test]
async fn r10417000_switched_off_every_route_answers_as_unknown() {
    let (cloudflare, url) = cloudflare().await;
    let app = app_at(url, &[("GUEST_PLAY", "off")]).await;
    let (_, _, unknown) = call(&app, "GET", "/api/nothing", None, Value::Null).await;
    for method in ["GET", "POST"] {
        let (status, _, body) = call(&app, method, DEVICES, None, grown("good-1")).await;
        assert_eq!((status, &body), (404, &unknown), "{method}");
    }
    assert_eq!((devices(&app).await, cloudflare.asked()), (0, 0));
    // A key is no credential either: the answer is the one an unknown scheme gets.
    let (status, body) = device_call(&app, "GET", "/api/auth/me", "jkd_any").await;
    let (nobody, _, none) = call(&app, "GET", "/api/auth/me", None, Value::Null).await;
    assert_eq!((status, body), (nobody, none));
}

#[test]
fn r10417000_guest_play_is_off_until_it_is_said_to_be_on() {
    for (value, on) in [("on", true), ("off", false), (" ", false)] {
        assert_eq!(test_env(&[("GUEST_PLAY", value)]).guest_play, on, "{value:?}");
    }
    assert!(!test_env(&[]).guest_play);
    let problem = load_env(&env_with(&[("GUEST_PLAY", "yes")])).expect_err("neither on nor off").to_string();
    assert!(problem.contains("GUEST_PLAY"), "{problem}");
}

fn filled(path: &str) -> String {
    path.split('/')
        .map(|segment| if segment.starts_with(':') { uuid(77) } else { segment.to_string() })
        .collect::<Vec<_>>()
        .join("/")
}

#[tokio::test]
async fn r10417001_a_device_account_reaches_only_the_listed_routes() {
    let (_, url) = cloudflare().await;
    let app = app_at(url, &[("BATTLEGROUNDS", "on")]).await;
    let key = made(&app, "good-1").await;
    let signed_in: Vec<(&str, &str)> = ROUTES
        .iter()
        .filter(|route| !matches!(route.2, AuthLevel::None))
        .map(|route| (route.0, route.1))
        .collect();
    let mut reached = Vec::new();
    for &(method, path) in &signed_in {
        let (status, body) = device_call(&app, method, &filled(path), &key).await;
        if status == 403 && code_is(&body, "device_forbidden") {
            continue;
        }
        reached.push((method, path, status));
    }
    reached.sort_unstable();
    let mut open = OPEN_TO_DEVICES;
    open.sort_unstable();
    assert_eq!(reached, open);
    assert!(signed_in.len() > 130, "the walk tried {} routes", signed_in.len());

    // Refused before any lookup, so a key that names nobody is told the same.
    let (status, body) = device_call(&app, "GET", "/api/decks", "jkd_nobody").await;
    assert!(status == 403 && code_is(&body, "device_forbidden"), "{status} {body}");
    let (status, body) = device_call(&app, "GET", "/api/auth/me", "jkd_nobody").await;
    assert_eq!(status, 401, "{body}");
}

#[tokio::test]
async fn r10417001_a_banned_device_account_is_still_told_only_who_it_is() {
    let (app, _) = open_app().await;
    let key = made(&app, "good-1").await;
    let id = fake_lock(&app).await.tables.device_accounts[0].profile_id.clone();
    q!(app, profiles_set_status(&id, ProfileStatus::Banned));
    let (status, me) = device_call(&app, "GET", "/api/auth/me", &key).await;
    assert_eq!((status, &me["profile"]["status"]), (200, &json!("banned")), "{me}");
}

#[tokio::test]
async fn r10417001_no_socket_takes_a_device_key() {
    let (_, url) = cloudflare().await;
    let app = app_at(url, &[("BATTLEGROUNDS", "on")]).await;
    let key = made(&app, "good-1").await;
    let person = account(&app, 1, "Player").await;
    let served = serve(&app);
    for path in SOCKET_PATHS {
        // The watch socket names a match first; the credential is refused before it is looked for.
        let path = format!("{path}?matchId=match-1");
        for credential in [key.clone(), format!("Device {key}")] {
            let client = served.connect(&path, &credential).await;
            assert_eq!(client.wait_closed(PROMPTLY).await, Some(WS_CLOSE.unauthorized), "{path}");
            assert!(client.of_type("view").is_empty(), "{path}: {:?}", client.frames());
        }
        let client = served.connect(&path, &person.token).await;
        let closed = client.wait_closed(Duration::from_millis(50)).await;
        assert_ne!(closed, Some(WS_CLOSE.unauthorized), "{path}: a person's session is one");
    }
}

#[tokio::test]
async fn r10417002_a_refused_a_reused_and_another_hosts_token_make_nothing() {
    let logs = record_logs();
    let (app, _) = open_app().await;
    made(&app, "good-1").await;
    for token in ["bad", "good-1", "elsewhere-1"] {
        let (status, body) = post(&app, grown(token)).await;
        assert_eq!(status, 403, "{token}: {body}");
        assert!(code_is(&body, "check_failed"), "{token}: {body}");
    }
    assert_eq!(devices(&app).await, 1);
    let other = logs.named("device_accounts.other_host");
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].data["hostname"], json!("elsewhere.example"));
}

#[tokio::test]
async fn r10417002_cloudflare_not_answering_makes_nothing_and_existing_keys_still_work() {
    let logs = record_logs();
    let (app, cloudflare) = open_app().await;
    let key = made(&app, "good-1").await;
    let person = account(&app, 1, "Player").await;

    let refused = async |token: &str| {
        let (status, body) = post(&app, grown(token)).await;
        assert_eq!(status, 503, "{token}: {body}");
        assert!(code_is(&body, "unavailable"), "{token}: {body}");
    };
    cloudflare.down.store(true, Ordering::SeqCst);
    refused("good-2").await;
    cloudflare.down.store(false, Ordering::SeqCst);
    // A paused clock moves on once every task waits, so the limit on the wait passes at once.
    tokio::time::pause();
    refused("hang").await;
    tokio::time::resume();

    assert_eq!(devices(&app).await, 1);
    assert_eq!(logs.named("device_accounts.check_unanswered").len(), 2);
    assert_eq!(device_call(&app, "GET", "/api/auth/me", &key).await.0, 200);
    assert_eq!(call(&app, "GET", "/api/auth/me", Some(&person.token), Value::Null).await.0, 200);

    // Nobody at the address at all.
    let alone = app_at("http://127.0.0.1:1".to_string(), &[]).await;
    assert_eq!(post(&alone, grown("good-3")).await.0, 503);
}

#[tokio::test]
async fn r10417002_a_wrong_secret_is_ours_to_fix_and_never_the_visitors() {
    let logs = record_logs();
    let (_, url) = cloudflare().await;
    let app = app_at(url, &[("TURNSTILE_SECRET_KEY", "0x-an-old-secret")]).await;
    let (status, body) = post(&app, grown("good-1")).await;
    assert!(status == 503 && code_is(&body, "unavailable"), "{status} {body}");
    let said = logs.named("device_accounts.check_unanswered");
    assert_eq!(said.len(), 1);
    assert!(said[0].data["reason"].to_string().contains("invalid-input-secret"), "{:?}", said[0]);
}

#[tokio::test]
async fn r10417002_a_missing_secret_boots_closed_and_logs_why() {
    for (site, secret, missing) in [
        (SITE_KEY, "", "TURNSTILE_SECRET_KEY"),
        ("", SECRET, "TURNSTILE_SITE_KEY"),
        ("", " ", "TURNSTILE_SITE_KEY, TURNSTILE_SECRET_KEY"),
    ] {
        let logs = record_logs();
        let env =
            test_env(&[("GUEST_PLAY", "on"), ("TURNSTILE_SITE_KEY", site), ("TURNSTILE_SECRET_KEY", secret)]);
        let app = app::build(env).await.expect("the server starts");
        let said = logs.named("device_accounts.closed");
        assert_eq!(said.len(), 1, "{missing}");
        assert_eq!((said[0].level, &said[0].data["missing"]), ("warn", &json!(missing)));

        let (status, _, body) = call(&app, "GET", DEVICES, None, Value::Null).await;
        assert_eq!((status, body), (200, json!({ "open": false, "siteKey": null })));
        let (status, body) = post(&app, grown("good-1")).await;
        assert!(status == 503 && code_is(&body, "unavailable"), "{status} {body}");
    }
    let logs = record_logs();
    app::build(test_env(&[])).await.expect("the server starts");
    assert!(logs.named("device_accounts.closed").is_empty(), "switched off, there is nothing to say");
}

#[tokio::test]
async fn r10417003_an_address_past_its_hour_is_rate_limited_and_a_refusal_costs_nothing() {
    let (app, cloudflare) = open_app().await;
    let limit = DEVICE_ACCOUNTS_PER_ADDRESS_PER_HOUR;
    let ask = async |token: &str, ip: String| {
        let (status, headers, body) =
            send(&app, json_request("POST", DEVICES, &grown(token), None, Some(&ip))).await;
        (status, headers.contains_key("retry-after"), body)
    };
    let class = || "203.0.113.9".to_string();
    assert_eq!(ask("bad", class()).await.0, 403);
    for n in 1..limit {
        assert_eq!(ask(&format!("good-{n}"), class()).await.0, 201, "{n}");
    }
    assert_eq!(ask("bad-again", class()).await.0, 403, "the last place is still free");
    assert_eq!(ask("good-last", class()).await.0, 201);
    let before = cloudflare.asked();
    let (status, waits, body) = ask("good-late", class()).await;
    assert!(status == 429 && waits && code_is(&body, "rate_limited"), "{status} {body}");
    assert_eq!(cloudflare.asked(), before, "a full address spends no token");
    assert_eq!(ask("good-elsewhere", "203.0.113.10".to_string()).await.0, 201, "another address is its own");
    assert_eq!(devices(&app).await, limit + 1);

    // The hour rolls: a place comes back when the account that took it is an hour old.
    let hourly = &app.device_accounts.made;
    for _ in 0..limit {
        assert!(hourly.allow("another", 0));
    }
    assert!(!hourly.allow("another", MS_PER_HOUR - 1) && hourly.allow("another", MS_PER_HOUR + 1));
}

#[tokio::test]
async fn r10417004_a_key_in_use_says_so_once_an_hour_and_one_deleted_is_no_key() {
    let (app, _) = open_app().await;
    let key = made(&app, "good-1").await;
    let last_used = async || fake_lock(&app).await.tables.device_accounts[0].last_used_at;
    let at_first = last_used().await;
    assert_eq!(device_call(&app, "GET", "/api/auth/me", &key).await.0, 200);
    assert_eq!(last_used().await, at_first, "one write an hour at most");

    let long_ago = now_ms() - DEVICE_ACCOUNT_TOUCH_EVERY_MS;
    fake_lock(&app).await.tables.device_accounts[0].last_used_at = long_ago;
    assert_eq!(device_call(&app, "GET", "/api/auth/me", &key).await.0, 200);
    assert!(last_used().await >= at_first);

    let id = fake_lock(&app).await.tables.device_accounts[0].profile_id.clone();
    assert!(q!(app, profiles_remove(&id)));
    assert_eq!(devices(&app).await, 0);
    assert_eq!(device_call(&app, "GET", "/api/auth/me", &key).await.0, 401);
}
