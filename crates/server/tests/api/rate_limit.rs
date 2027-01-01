//! API per-account rate limit (SPEC §9.8, §9.4, R109, R1717000, SURFACE §11.2, §11.3).
//! Router-wide rate limiting across all auth levels.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use indexmap::IndexMap;
use serde_json::{Value, json};
use sha2::Sha256;
use tower::ServiceExt;
use tracing_subscriber::layer::SubscriberExt;

use jackioh_server::api::http::{
    KnownProfiles, account_key, address_key, create_rate_limiter, error_response, rate_limited,
};
use jackioh_server::app::{self, App};
use jackioh_server::auth::{Auth, SupabaseAuth, SupabaseAuthInput};
use jackioh_server::config::{
    API_MAX_BODY_BYTES, API_REJECTION_ALERT_THRESHOLD, API_REJECTION_ALERT_WINDOW_MS,
    API_REQUESTS_PER_MINUTE, MS_PER_HOUR, MS_PER_SECOND,
};

use super::auth::{Harness, sign};
use crate::support::deps::{add_user, record_logs, test_app};
use crate::support::store::{advance, fake_lock, record_calls, to_json};

const LIMIT: usize = API_REQUESTS_PER_MINUTE;
const MINUTE_MS: u64 = 60_000;

/// The default `x-forwarded-for`, the entry one proxy hop writes (the Worker's).
const DEFAULT_IP: &str = "203.0.113.7";

const OPEN: &str = "/api/stats/players";
const MINE: &str = "/api/auth/me";
const GATED: &str = "/api/tutorial";

// Harness (a private copy per file, SURFACE rule 5)

struct Reply {
    status: u16,
    headers: HeaderMap,
    text: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or(Value::Null)
    }

    fn retry_after(&self) -> Option<&str> {
        self.headers.get("retry-after").map(|value| value.to_str().expect("an ASCII header"))
    }
}

/// R192: the `Retry-After` a wait of `ms` is sent with, in whole seconds rounded up.
fn retry_after_header_for(ms: i64) -> String {
    ((ms + MS_PER_SECOND - 1) / MS_PER_SECOND).to_string()
}

async fn read_response(response: axum::response::Response) -> Reply {
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.expect("body");
    Reply { status, headers, text: String::from_utf8_lossy(&bytes).into_owned() }
}

/// One request through the real router, with the `x-forwarded-for` entry the deployed proxy writes.
async fn send(app: &Arc<App>, method: &str, path: &str, token: Option<&str>, ip: Option<&str>) -> Reply {
    send_body(app, method, path, token, ip.unwrap_or(DEFAULT_IP), None).await
}

async fn send_body(
    app: &Arc<App>,
    method: &str,
    path: &str,
    token: Option<&str>,
    ip: &str,
    body: Option<String>,
) -> Reply {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .header("x-forwarded-for", ip);
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = app::router(app.clone())
        .oneshot(request.body(body.map_or_else(Body::empty, Body::from)).expect("request"))
        .await
        .expect("the router answers");
    read_response(response).await
}

async fn app_with_auth(auth: Auth) -> Arc<App> {
    let app = Arc::try_unwrap(test_app().await)
        .unwrap_or_else(|_| panic!("test_app() hands back its only reference"));
    Arc::new(App { auth, ..app })
}

/// Every log line the server writes while the guard lives, read off `tracing` (SURFACE §11.3).
#[derive(Clone, Default)]
struct Logged(Arc<std::sync::Mutex<Vec<IndexMap<String, String>>>>);

impl Logged {
    fn install(&self) -> tracing::subscriber::DefaultGuard {
        crate::support::deps::set_log_default(tracing_subscriber::registry().with(self.clone()))
    }

    fn events(&self, name: &str) -> Vec<IndexMap<String, String>> {
        let lines = self.0.lock().expect("log lock");
        lines
            .iter()
            .filter(|line| {
                line.get("event").or_else(|| line.get("message")).map(|event| event.trim_matches('"'))
                    == Some(name)
            })
            .cloned()
            .collect()
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Logged {
    fn on_event(&self, event: &tracing::Event<'_>, _context: tracing_subscriber::layer::Context<'_, S>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let mut line = fields.0;
        if let Some(Ok(Value::Object(data))) =
            line.get("data").map(|text| serde_json::from_str::<Value>(text))
        {
            line.shift_remove("data");
            for (key, value) in data {
                line.insert(key, value.to_string());
            }
        }
        self.0.lock().expect("log lock").push(line);
    }
}

#[derive(Default)]
struct Fields(IndexMap<String, String>);

impl tracing::field::Visit for Fields {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.0.insert(field.name().to_string(), value.to_string());
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.insert(field.name().to_string(), format!("{value:?}"));
    }
}

async fn sign_in(app: &App, id: &str) -> String {
    let user_id = format!("user-{id}");
    let token = add_user(app, &user_id, &format!("{id}@example.test"), true);
    fake_lock(app).await.seed_profile(json!({ "id": id, "userId": user_id, "status": "active" }));
    token
}

async fn burst(app: &Arc<App>, n: usize, path: &str, token: Option<&str>, ip: Option<&str>) -> Vec<u16> {
    let mut statuses = Vec::with_capacity(n);
    for _ in 0..n {
        statuses.push(send(app, "GET", path, token, ip).await.status);
    }
    statuses
}

fn count(statuses: &[u16], status: u16) -> usize {
    statuses.iter().filter(|&&candidate| candidate == status).count()
}

fn profile_reads(calls: &std::sync::Mutex<Vec<String>>) -> usize {
    let calls = calls.lock().expect("call log");
    calls.iter().filter(|called| called.as_str() == "profiles.getByUserId").count()
}

mod the_per_account_api_rate_limit_r109 {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r109_lets_an_account_through_300_requests_in_a_minute_and_refuses_the_301st_with_429() {
        let logged = Logged::default();
        let _guard = logged.install();
        let app = test_app().await;
        let token = sign_in(&app, "regular").await;

        let inside = burst(&app, LIMIT, MINE, Some(&token), None).await;
        assert_eq!(count(&inside, 200), LIMIT, "every request inside the allowance is served");

        let overflow = send(&app, "GET", MINE, Some(&token), None).await;
        assert_eq!(overflow.status, 429);
        assert_eq!(overflow.json()["error"]["code"], json!("rate_limited"));

        // §9.8: "Every rejected action is logged with its reason."
        let lines = logged.events("api.rate_limited");
        assert_eq!(lines.len(), 1);
        let key = lines[0].get("key").map(|key| key.trim_matches('"'));
        assert_eq!(key, Some(account_key("regular").as_str()));
    }

    #[tokio::test(start_paused = true)]
    async fn r137_s_reasoning_at_the_api_too_one_account_s_flood_never_spends_another_s_budget() {
        let app = test_app().await;
        let flooder = sign_in(&app, "flooder").await;
        let bystander = sign_in(&app, "bystander").await;

        let statuses = burst(&app, LIMIT + 5, MINE, Some(&flooder), None).await;
        assert_eq!(count(&statuses, 429), 5);

        // The key is the account, so the bystander is not refused for another's flood.
        let theirs = send(&app, "GET", MINE, Some(&bystander), None).await;
        assert_eq!(theirs.status, 200);
    }

    #[tokio::test(start_paused = true)]
    async fn r157_keys_a_request_that_names_no_account_on_its_address_and_keeps_those_apart_too() {
        let app = test_app().await;

        let noisy = burst(&app, LIMIT + 1, OPEN, None, Some("203.0.113.9")).await;
        assert_eq!(noisy.last(), Some(&429));

        let quiet = send(&app, "GET", OPEN, None, Some("198.51.100.4")).await;
        assert_eq!(quiet.status, 200);
    }

    #[tokio::test(start_paused = true)]
    async fn counts_a_request_whose_token_did_not_verify_so_a_flood_of_bad_tokens_is_bounded() {
        let app = test_app().await;

        let statuses = burst(&app, LIMIT + 1, MINE, Some("not-a-token"), Some("203.0.113.11")).await;
        // Every one of them is refused for being unauthenticated, until the address runs out of budget.
        assert_eq!(count(&statuses, 401), LIMIT);
        assert_eq!(statuses.last(), Some(&429));
    }

    #[tokio::test(start_paused = true)]
    async fn refuses_the_overflow_before_9_4_s_gate_so_a_pending_account_cannot_flood_for_free() {
        let app = test_app().await;
        let user_id = "user-pending";
        let token = add_user(&app, user_id, "pending@example.test", true);
        fake_lock(&app)
            .await
            .seed_profile(json!({ "id": "pending", "userId": user_id, "status": "pending" }));

        let statuses = burst(&app, LIMIT + 1, GATED, Some(&token), None).await;
        // 403 while the gate is what refuses them (§9.4), then 429 once the budget is gone.
        assert_eq!(count(&statuses, 403), LIMIT);
        assert_eq!(statuses.last(), Some(&429));
    }

    #[tokio::test(start_paused = true)]
    async fn rolls_the_window_a_minute_later_the_account_is_served_again() {
        let app = test_app().await;
        let token = sign_in(&app, "patient").await;

        burst(&app, LIMIT, MINE, Some(&token), None).await;
        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 429);

        tokio::time::advance(Duration::from_millis(MINUTE_MS)).await;
        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 200);
    }

    #[tokio::test(start_paused = true)]
    async fn is_per_app_not_module_state_a_second_app_starts_with_an_empty_window() {
        // The limiter is `App::limiter`, so a second App starts with an empty window.
        let app = test_app().await;
        let token = sign_in(&app, "twice").await;
        burst(&app, LIMIT, MINE, Some(&token), None).await;
        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 429);

        let fresh = test_app().await;
        let again = sign_in(&fresh, "twice").await;
        assert_eq!(send(&fresh, "GET", MINE, Some(&again), None).await.status, 200);
    }
}

// R2478000: an account whose budget is spent is refused before the store is read

mod a_spent_account_is_refused_before_the_store_r2478000 {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r2478000_a_flood_on_one_token_reads_the_profile_only_for_the_requests_the_budget_admits() {
        let app = test_app().await;
        let token = sign_in(&app, "looping").await;
        let calls = record_calls(&app).await;

        let inside = burst(&app, LIMIT, MINE, Some(&token), None).await;
        assert_eq!(count(&inside, 200), LIMIT);
        let reads = profile_reads(&calls);
        assert!(reads <= LIMIT + 1, "{reads} profile reads for {LIMIT} admitted requests");

        let refused = burst(&app, 50, MINE, Some(&token), None).await;
        assert_eq!(count(&refused, 429), 50);
        assert_eq!(profile_reads(&calls), reads, "a refusal reads no profile");
    }

    #[tokio::test(start_paused = true)]
    async fn r2478000_a_user_the_map_does_not_know_reads_the_store_so_a_new_account_is_still_created() {
        let app = test_app().await;
        let token = add_user(&app, "user-brand-new", "brand-new@example.test", true);
        let calls = record_calls(&app).await;

        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 200);
        assert_eq!(profile_reads(&calls), 1);
        let seen = calls.lock().expect("call log").clone();
        assert!(seen.iter().any(|called| called == "profiles.create"), "{seen:?}");
        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 200);
    }

    #[tokio::test(start_paused = true)]
    async fn r2478000_an_account_the_map_does_not_know_reads_its_profile_once_before_its_429() {
        let app = test_app().await;
        let token = sign_in(&app, "restarted").await;
        // The budget is spent by other means (another server's, or before this one's map was
        // filled), so this server has never resolved the account.
        for _ in 0..LIMIT {
            assert!(app.limiter.allow(&account_key("restarted"), app::now_ms()));
        }
        let calls = record_calls(&app).await;

        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 429);
        assert_eq!(profile_reads(&calls), 1, "the first refusal learns the account");
        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 429);
        assert_eq!(profile_reads(&calls), 1, "the next one is refused before the store");
    }

    #[tokio::test]
    async fn r2478000_r157_two_tokens_of_one_account_share_its_budget_and_the_second_is_refused_before_the_store()
     {
        let h = Harness::new().await;
        let app = h.app().await;
        fake_lock(&app)
            .await
            .seed_profile(json!({ "id": "two-tabs", "userId": "user-two-tabs", "status": "active" }));
        let first = h.token_for("user-two-tabs");
        let second = sign(
            &h.gotrue,
            "user-two-tabs",
            json!({
                "email": "user-two-tabs@example.test",
                "app_metadata": { "provider": "email" },
                "jti": "second-tab",
            }),
        );
        assert_ne!(first, second);

        let inside = burst(&app, LIMIT, MINE, Some(&first), None).await;
        assert_eq!(count(&inside, 200), LIMIT);
        let calls = record_calls(&app).await;

        assert_eq!(send(&app, "GET", MINE, Some(&second), None).await.status, 429);
        assert_eq!(profile_reads(&calls), 0);
    }

    #[test]
    fn r2478000_known_profiles_holds_at_most_its_bound_and_drops_the_user_remembered_longest_ago() {
        let known = KnownProfiles::new(2);
        known.remember("user-a", "a");
        known.remember("user-b", "b");
        known.remember("user-a", "a");
        assert_eq!(known.size(), 2);

        known.remember("user-c", "c");
        assert_eq!(known.size(), 2);
        assert_eq!(known.get("user-a"), None);
        assert_eq!(known.get("user-b").as_deref(), Some("b"));
        assert_eq!(known.get("user-c").as_deref(), Some("c"));
    }
}

// The sliding window itself

mod the_sliding_window_itself {
    use super::*;

    #[test]
    fn refuses_the_request_over_the_limit_without_recording_it_so_the_window_drains() {
        let limiter = create_rate_limiter(2, 1000);
        assert!(limiter.allow("k", 0));
        assert!(limiter.allow("k", 100));
        // Over the limit: refused, and not counted — otherwise retrying would keep it pinned open.
        assert!(!limiter.allow("k", 200));
        assert!(!limiter.allow("k", 300));

        // The two that *were* counted age out, and nothing the refusals did extends the window.
        assert!(limiter.allow("k", 1100));
    }

    #[test]
    fn drops_a_key_that_has_gone_quiet_for_a_whole_window_so_the_map_does_not_grow_for_ever() {
        let limiter = create_rate_limiter(5, 1000);
        for i in 0..50 {
            limiter.allow(&address_key(&format!("ip-{i}")), 0);
        }
        assert_eq!(limiter.size(), 50);

        limiter.allow(&account_key("still-here"), 2000);
        assert_eq!(limiter.size(), 1);
    }
}

// §9.8: "accounts with an unusual rejection rate raise an alert", at the API (R1717000)

mod the_unusual_rejections_alert_r1717000 {
    use super::*;

    const THRESHOLD: usize = API_REJECTION_ALERT_THRESHOLD;
    const WINDOW: i64 = API_REJECTION_ALERT_WINDOW_MS;
    const UNUSUAL: &str = "api.rejections.unusual";

    /// Long enough to drain both the limit's window and the alert's.
    fn next_window() -> Duration {
        Duration::from_millis(MINUTE_MS.max(WINDOW as u64))
    }

    #[tokio::test(start_paused = true)]
    async fn r1717000_an_account_refused_past_the_threshold_raises_one_alert_per_window() {
        let logs = record_logs();
        let app = test_app().await;
        let token = sign_in(&app, "hammer").await;

        // The allowance, then exactly the threshold's worth of refusals: not past it.
        let statuses = burst(&app, LIMIT + THRESHOLD, MINE, Some(&token), None).await;
        assert_eq!(count(&statuses, 429), THRESHOLD);
        assert!(logs.named(UNUSUAL).is_empty(), "{:?}", logs.entries());

        assert_eq!(send(&app, "GET", MINE, Some(&token), None).await.status, 429);
        let alerts = logs.named(UNUSUAL);
        assert_eq!(alerts.len(), 1, "{:?}", logs.entries());
        assert_eq!(alerts[0].level, "alert");
        assert_eq!(
            alerts[0].data["data"],
            json!({ "key": account_key("hammer"), "rejected": THRESHOLD + 1, "windowMs": WINDOW })
        );

        burst(&app, THRESHOLD * 2, MINE, Some(&token), None).await;
        assert_eq!(logs.named(UNUSUAL).len(), 1);

        tokio::time::advance(next_window()).await;
        burst(&app, LIMIT + THRESHOLD + 1, MINE, Some(&token), None).await;
        assert_eq!(logs.named(UNUSUAL).len(), 2, "{:?}", logs.entries());
    }

    #[tokio::test(start_paused = true)]
    async fn r1717000_under_the_threshold_or_spread_past_the_window_nothing_alerts() {
        let logs = record_logs();
        let app = test_app().await;
        let token = sign_in(&app, "trickle").await;

        let first = burst(&app, LIMIT + THRESHOLD, MINE, Some(&token), None).await;
        assert_eq!(count(&first, 429), THRESHOLD);

        // The same number of refusals a window later: each lot is at the threshold, never past it.
        tokio::time::advance(next_window()).await;
        let second = burst(&app, LIMIT + THRESHOLD, MINE, Some(&token), None).await;
        assert_eq!(count(&second, 429), THRESHOLD);

        assert!(logs.named(UNUSUAL).is_empty(), "{:?}", logs.entries());
    }

    #[tokio::test(start_paused = true)]
    async fn r1717000_counts_the_address_budget_s_refusals_before_any_token_is_resolved() {
        let logs = record_logs();
        let app = test_app().await;

        let statuses =
            burst(&app, LIMIT + THRESHOLD + 1, MINE, Some("not-a-token"), Some("203.0.113.12")).await;
        assert_eq!(count(&statuses, 401), LIMIT);
        assert_eq!(count(&statuses, 429), THRESHOLD + 1);

        let alerts = logs.named(UNUSUAL);
        assert_eq!(alerts.len(), 1, "{:?}", logs.entries());
        assert!(
            alerts[0].data["data"]["key"].as_str().is_some_and(|key| key.starts_with("address:")),
            "{:?}",
            alerts[0]
        );
        assert_eq!(alerts[0].data["data"]["rejected"], json!(THRESHOLD + 1));
    }

    #[test]
    fn r1717000_note_rejection_alerts_once_a_window_and_keeps_at_most_threshold_plus_one_refusals() {
        let limiter = create_rate_limiter(1, 1000);
        let key = account_key("flooder");

        for _ in 0..THRESHOLD {
            assert_eq!(limiter.note_rejection(&key, 0), None);
        }
        assert_eq!(limiter.note_rejection(&key, 0), Some(THRESHOLD + 1));

        // A flood inside the window is silent, and holds no more than the cap.
        for _ in 0..1000 {
            assert_eq!(limiter.note_rejection(&key, WINDOW / 2), None);
        }

        // A whole window since the alert: the flood alerts again. Uncapped, the count would be 1001.
        assert_eq!(limiter.note_rejection(&key, WINDOW), Some(THRESHOLD + 1));
    }

    #[test]
    fn r1717000_drops_a_key_whose_refusals_have_all_left_the_window() {
        let limiter = create_rate_limiter(1, 1000);
        for i in 0..50 {
            limiter.note_rejection(&address_key(&format!("ip-{i}")), 0);
        }
        assert_eq!(limiter.rejected_keys(), 50);

        limiter.note_rejection(&account_key("still-here"), WINDOW);
        assert_eq!(limiter.rejected_keys(), 1);
    }
}

// A flood of bad tokens costs the auth provider nothing past the address budget

mod a_flood_of_bad_tokens_costs_the_auth_provider_nothing_past_the_address_budget {
    use super::*;

    const FLOOD: usize = LIMIT + 100;

    /// A stand-in for the Supabase project: `GET /auth/v1/user` answers 401 and counts itself, and the
    /// JWKS is never published.
    async fn upstream() -> (String, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        let project = axum::Router::new()
            .route(
                "/auth/v1/user",
                axum::routing::get(move || {
                    let counted = counted.clone();
                    async move {
                        counted.fetch_add(1, Ordering::SeqCst);
                        (StatusCode::UNAUTHORIZED, axum::Json(json!({ "msg": "invalid JWT" })))
                    }
                }),
            )
            .fallback(|| async { StatusCode::NOT_FOUND });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let url = format!("http://{}", listener.local_addr().expect("bound"));
        tokio::spawn(async move {
            axum::serve(listener, project).await.expect("the stand-in project serves");
        });
        (url, calls)
    }

    /// The real provider with the network replaced by a counter. Tier 1 fails (no JWKS) and there is no
    /// shared secret, so a token reaches `GET /auth/v1/user` only by tier 3.
    async fn flood_harness() -> (Arc<App>, Arc<AtomicUsize>) {
        let (url, calls) = upstream().await;
        let auth = SupabaseAuth::new(SupabaseAuthInput {
            url,
            secret_key: "secret-key".to_string(),
            ..SupabaseAuthInput::default()
        });
        (app_with_auth(Auth::Supabase(auth)).await, calls)
    }

    fn hs256_token(sub: &str, secret: &[u8]) -> String {
        let header = URL_SAFE_NO_PAD.encode(json!({ "alg": "HS256" }).to_string());
        let claims = URL_SAFE_NO_PAD.encode(json!({ "sub": sub }).to_string());
        let signing_input = format!("{header}.{claims}");
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret).expect("any key length");
        mac.update(signing_input.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        format!("{signing_input}.{signature}")
    }

    // Real clock: these talk to a socket, and a paused clock would fire the provider's timeouts.

    #[tokio::test]
    async fn never_asks_the_provider_about_a_token_that_is_not_even_a_jwt() {
        let (app, upstream_calls) = flood_harness().await;
        let statuses = burst(&app, FLOOD, MINE, Some("x"), Some("203.0.113.21")).await;
        assert_eq!(count(&statuses, 401), LIMIT);
        assert_eq!(count(&statuses, 429), FLOOD - LIMIT);
        assert_eq!(upstream_calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn asks_about_a_legacy_hs256_token_only_until_the_address_budget_is_spent() {
        let (app, upstream_calls) = flood_harness().await;
        let token = hs256_token("user-someone", b"a-secret-this-server-was-never-given");
        let statuses = burst(&app, FLOOD, MINE, Some(&token), Some("203.0.113.22")).await;
        assert_eq!(count(&statuses, 429), FLOOD - LIMIT);
        let calls = upstream_calls.load(Ordering::SeqCst);
        assert!(calls <= LIMIT, "{calls} upstream calls");
        assert!(calls > 0, "tier 3 was never asked");
    }

    #[tokio::test(start_paused = true)]
    async fn still_serves_an_account_from_another_address_while_one_address_is_flooding() {
        let app = test_app().await;
        let token = sign_in(&app, "neighbour").await;
        burst(&app, LIMIT + 1, MINE, Some("not-a-token"), Some("203.0.113.23")).await;
        let theirs = send(&app, "GET", MINE, Some(&token), Some("198.51.100.23")).await;
        assert_eq!(theirs.status, 200);
    }
}

// R192: the wait a 429 names

mod r192_b8_rate_limited_and_error_response {
    use super::*;

    #[tokio::test]
    async fn r192_b8_turns_the_wait_into_a_429_with_details_retry_after_ms_and_whole_second_retry_after() {
        let response = read_response(error_response(&rate_limited("slow down", 1_500))).await;

        assert_eq!(response.status, 429);
        assert_eq!(response.retry_after(), Some("2"));
        assert_eq!(
            response.json(),
            json!({ "error": { "code": "rate_limited", "message": "slow down", "details": { "retryAfterMs": 1_500 } } })
        );
    }

    #[test]
    fn r192_b8_rounds_the_header_up_to_whole_seconds() {
        let cases: [(i64, String); 6] = [
            (0, "0".to_string()),
            (1, "1".to_string()),
            (999, "1".to_string()),
            (MS_PER_SECOND, "1".to_string()),
            (MS_PER_SECOND + 1, "2".to_string()),
            (MS_PER_HOUR, retry_after_header_for(MS_PER_HOUR)),
        ];
        for (ms, header) in cases {
            let response = error_response(&rate_limited("wait", ms));
            let found = response.headers().get("retry-after").map(|value| value.to_str().expect("ASCII"));
            assert_eq!(found, Some(header.as_str()), "{ms}");
        }
    }

    #[test]
    fn r192_b8_adds_no_retry_after_for_a_negative_or_non_finite_wait() {
        // The wait is an `i64` (`ApiError::retry_after_ms`), so a negative one is the only wait without a
        // header that the type can hold.
        {
            let ms = -1_i64;
            let response = error_response(&rate_limited("wait", ms));
            assert_eq!(response.status().as_u16(), 429, "{ms}");
            assert!(response.headers().get("retry-after").is_none(), "{ms}");
        }
    }
}

// B9: the API-wide limiter says how long to wait

mod r192_b9_the_limiter_s_wait {
    use super::*;

    #[test]
    fn r192_b9_is_0_while_a_key_has_room_and_for_a_key_it_has_never_seen() {
        let limiter = create_rate_limiter(2, 1_000);
        assert_eq!(limiter.retry_after_ms("never-seen", 0), 0);
        assert!(limiter.allow("k", 0));
        assert_eq!(limiter.retry_after_ms("k", 50), 0);
    }

    #[test]
    fn r192_b9_is_the_time_until_the_oldest_counted_hit_leaves_the_window() {
        let limiter = create_rate_limiter(2, 1_000);
        assert!(limiter.allow("k", 0));
        assert!(limiter.allow("k", 100));

        assert_eq!(limiter.retry_after_ms("k", 200), 800);
        assert_eq!(limiter.retry_after_ms("k", 999), 1);
    }

    #[test]
    fn r192_b9_is_not_moved_by_refused_hits_which_are_never_counted() {
        let limiter = create_rate_limiter(2, 1_000);
        limiter.allow("k", 0);
        limiter.allow("k", 100);
        assert!(!limiter.allow("k", 200));
        assert!(!limiter.allow("k", 300));

        assert_eq!(limiter.retry_after_ms("k", 400), 600);
    }

    #[test]
    fn r192_b9_moves_on_to_the_next_oldest_hit_once_the_oldest_has_left() {
        let limiter = create_rate_limiter(2, 1_000);
        limiter.allow("k", 0);
        limiter.allow("k", 100);
        assert!(limiter.allow("k", 1_000));

        assert_eq!(limiter.retry_after_ms("k", 1_050), 50);
    }
}

mod r192_b9_the_api_limiter_s_429_r109 {
    use super::*;

    async fn sign_in(app: &App, id: &str) -> String {
        let user_id = format!("user-{id}");
        let token = add_user(app, &user_id, &format!("{id}@example.test"), true);
        fake_lock(app).await.seed_profile(json!({ "id": id, "userId": user_id, "status": "active" }));
        token
    }

    fn wait_of(reply: &Reply) -> i64 {
        reply.json()["error"]["details"]["retryAfterMs"]
            .as_i64()
            .expect("the 429 carries details.retryAfterMs")
    }

    #[tokio::test(start_paused = true)]
    async fn r192_b9_carries_details_retry_after_ms_exact_to_the_millisecond_and_a_matching_retry_after() {
        let app = test_app().await;
        let token = sign_in(&app, "b9-account").await;
        let mine = async || send_body(&app, "GET", MINE, Some(&token), DEFAULT_IP, None).await;
        const GAP_MS: i64 = 1_000;

        assert_eq!(mine().await.status, 200);
        advance(GAP_MS).await;
        for _ in 1..LIMIT {
            assert_eq!(mine().await.status, 200);
        }
        advance(GAP_MS).await;

        let refused = mine().await;
        assert_eq!(refused.status, 429);
        assert_eq!(refused.json()["error"]["code"], json!("rate_limited"));
        let wait = wait_of(&refused);
        assert!(wait > 0);
        assert_eq!(refused.retry_after(), Some(retry_after_header_for(wait).as_str()));

        advance(wait - 1).await;
        let early = mine().await;
        assert_eq!(early.status, 429);
        assert_eq!(wait_of(&early), 1);

        advance(1).await;
        assert_eq!(mine().await.status, 200);

        let next = mine().await;
        assert_eq!(next.status, 429);
        assert_eq!(wait_of(&next), GAP_MS);
        assert_eq!(next.retry_after(), Some(retry_after_header_for(GAP_MS).as_str()));
    }

    #[tokio::test(start_paused = true)]
    async fn r192_b9_carries_the_wait_on_an_anonymous_flood_s_429_too_r157() {
        let app = test_app().await;
        let open = async || send_body(&app, "GET", OPEN, None, "203.0.113.90", None).await;

        for _ in 0..LIMIT {
            assert_eq!(open().await.status, 200);
        }
        let refused = open().await;

        assert_eq!(refused.status, 429);
        assert_eq!(refused.json()["error"]["code"], json!("rate_limited"));
        let wait = wait_of(&refused);
        assert!(wait > 0);
        assert_eq!(refused.retry_after(), Some(retry_after_header_for(wait).as_str()));
    }
}

// B13: the body cap

mod b13_a_request_body_larger_than_api_max_body_bytes {
    use super::*;

    const PATH: &str = "/api/account/activate";

    /// A pending account's activation carrying `body`, and that no refusal of its size activated it.
    async fn posted(id: &str, body: String) -> Reply {
        let app = test_app().await;
        let user_id = format!("user-{id}");
        let token = add_user(&app, &user_id, &format!("{id}@example.test"), true);
        fake_lock(&app).await.seed_profile(json!({ "id": id, "userId": user_id, "status": "pending" }));
        let reply = send_body(&app, "POST", PATH, Some(&token), DEFAULT_IP, Some(body)).await;
        let data = fake_lock(&app).await;
        let row = data.tables.profiles.iter().find(|row| row.id == id).expect("the caller's row");
        assert_eq!(to_json(&row.status), json!("pending"));
        reply
    }

    fn body_of_bytes(bytes: usize) -> String {
        let shell = json!({ "turnstileToken": "" }).to_string();
        let body = json!({ "turnstileToken": "A".repeat(bytes - shell.len()) }).to_string();
        assert_eq!(body.len(), bytes);
        body
    }

    fn assert_too_large(reply: &Reply) {
        assert_eq!(reply.status, 400);
        let body = reply.json();
        assert_eq!(body["error"]["code"], json!("bad_request"));
        assert_eq!(body["error"]["message"], json!("the request body is too large"));
    }

    #[tokio::test(start_paused = true)]
    async fn b13_is_refused_with_400_bad_request_and_never_reaches_the_route() {
        assert_too_large(&posted("big-body", body_of_bytes(API_MAX_BODY_BYTES + 1)).await);
    }

    #[tokio::test(start_paused = true)]
    async fn b13_is_refused_for_its_size_before_json_parsing_even_when_it_is_not_json() {
        assert_too_large(&posted("big-garbage", format!("{{{}", "x".repeat(API_MAX_BODY_BYTES))).await);
    }

    #[tokio::test(start_paused = true)]
    async fn b13_counts_bytes_not_characters() {
        let body = json!({ "turnstileToken": "é".repeat(API_MAX_BODY_BYTES.div_ceil(2)) }).to_string();
        assert!(body.encode_utf16().count() < API_MAX_BODY_BYTES);
        assert!(body.len() > API_MAX_BODY_BYTES);
        assert_too_large(&posted("wide-body", body).await);
    }

    #[tokio::test(start_paused = true)]
    async fn b13_reads_a_body_of_exactly_api_max_body_bytes() {
        // Read and handled: the token is past its own cap, so the route's refusal names it, not the body.
        let reply = posted("full-body", body_of_bytes(API_MAX_BODY_BYTES)).await;
        assert_eq!(reply.status, 400);
        assert_eq!(reply.json()["error"]["message"], json!("\"turnstileToken\" is too long"));
    }
}
