//! Auth front door rulings (SPEC §11, §9.4): R159 (verified email), R160 (no account enumeration),
//! R194 (revoked sessions), R665 (MFA aal2), and R1443 (username sign-in).
//! Surface contract: SURFACE §11.3.

use std::io;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use indexmap::{IndexMap, IndexSet};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use serde_json::{Value, json};
use tower::ServiceExt;

use jackioh_server::app::{App, now_ms};
use jackioh_server::auth::{Auth, AuthError, SupabaseAuth, SupabaseAuthInput};
use jackioh_server::config::{
    AUTH_PROVIDER_TIMEOUT_SECONDS, AUTH_SESSION_CHECK_TIMEOUT_SECONDS, AUTH_SESSION_LIVE_CACHE_SECONDS,
    AUTH_SESSION_OUTAGE_CACHE_SECONDS, EMAIL_CONFIRMED_CACHE_TTL_MS,
};
use jackioh_server::db::store::{Db, Profile};
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason};

use crate::support::common::api_expect;
use crate::support::deps::{call, json_request, send, test_app};
use crate::support::store::q;

pub(crate) const JWT_SECRET: &str = "hs256-secret-used-only-by-this-test";

/// GoTrue user ids are UUIDs; the admin client refuses anything else.
const ALICE: &str = "a11ce000-0000-4000-8000-000000000001";
const BOB: &str = "b0b00000-0000-4000-8000-000000000002";

pub(crate) const FAR_FUTURE: i64 = 4_102_444_800;

/// `EMAIL_CONFIRMED_CACHE_TTL_MS`. R159 says only "briefly": tests check a window exists and ends.
const CACHE_TTL_MS: i64 = 30_000;

const LIVE_TTL_MS: i64 = AUTH_SESSION_LIVE_CACHE_SECONDS * 1000;

const OUTAGE_TTL_MS: i64 = AUTH_SESSION_OUTAGE_CACHE_SECONDS * 1000;

pub(crate) fn confirmed_user(user_id: &str) -> Value {
    json!({
        "id": user_id,
        "email": format!("{user_id}@example.test"),
        "email_confirmed_at": "2026-01-01T00:00:00.000Z",
        "app_metadata": { "provider": "email" },
    })
}

fn unconfirmed_user(user_id: &str) -> Value {
    let mut user = confirmed_user(user_id);
    user["email_confirmed_at"] = Value::Null;
    user
}

/// GoTrue's user with these `(status, factor_type)` factors.
fn user_with_factors(user_id: &str, factors: &[(&str, &str)]) -> Value {
    let mut user = confirmed_user(user_id);
    user["factors"] = factors
        .iter()
        .enumerate()
        .map(|(index, (status, factor_type))| {
            json!({ "id": format!("factor-{index}"), "factor_type": factor_type, "status": status })
        })
        .collect();
    user
}

fn enrolled_user(user_id: &str) -> Value {
    user_with_factors(user_id, &[("verified", "totp")])
}

fn counts(entries: &[(&str, u32)]) -> IndexMap<String, u32> {
    entries.iter().map(|(user, count)| ((*user).to_string(), *count)).collect()
}

#[derive(Clone)]
pub(crate) struct Clock(Arc<AtomicI64>);

impl Clock {
    pub(crate) fn new() -> Clock {
        Clock(Arc::new(AtomicI64::new(1_700_000_000_000)))
    }

    pub(crate) fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    pub(crate) async fn charge(&self, ms: i64) {
        self.0.fetch_add(ms.max(0), Ordering::SeqCst);
    }
}

pub(crate) enum AdminReply {
    Ok(Value),
    Missing,
    Unavailable,
}

pub(crate) enum UserReply {
    Live(Value),
    Ended,
    Unreachable,
    Hang,
}

#[derive(Clone, Copy)]
pub(crate) enum DeletionReply {
    Deleted,
    Missing,
    Unavailable,
}

#[derive(Clone)]
pub(crate) enum GrantReply {
    Tokens(Value),
    Refused,
    RateLimited,
    Unavailable,
}

type AdminScript = Arc<dyn Fn(&str) -> AdminReply + Send + Sync>;
type UserScript = Arc<dyn Fn(&str) -> UserReply + Send + Sync>;

#[derive(Clone)]
pub(crate) enum JwksReply {
    Serve(Value),
    Fail,
    Hang,
}

struct GoTrueState {
    admin: AdminScript,
    user: UserScript,
    jwks: JwksReply,
    deletion: DeletionReply,
    lookups: IndexMap<String, u32>,
    user_calls: u32,
    jwks_calls: u32,
    deleted: Vec<String>,
    /// Deleted users: later admin lookups answer 404, as GoTrue does.
    gone: IndexSet<String>,
    grant: GrantReply,
    grants: Vec<(Option<String>, Value)>,
    grant_networks: Vec<Option<String>>,
    /// While set, a grant is answered only once this many are waiting.
    hold: Option<Arc<tokio::sync::Barrier>>,
}

#[derive(Clone)]
pub(crate) struct GoTrue {
    pub(crate) url: String,
    state: Arc<Mutex<GoTrueState>>,
}

async fn jwks(State(state): State<Arc<Mutex<GoTrueState>>>) -> Response {
    let reply = {
        let mut state = state.lock().expect("GoTrue state");
        state.jwks_calls += 1;
        state.jwks.clone()
    };
    match reply {
        // No keys by default: every token fails tier 1 here and reaches the shared secret.
        JwksReply::Serve(keys) => (StatusCode::OK, Json(keys)).into_response(),
        JwksReply::Fail => {
            (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "msg": "upstream unavailable" })))
                .into_response()
        }
        JwksReply::Hang => std::future::pending::<Response>().await,
    }
}

async fn admin_user(State(state): State<Arc<Mutex<GoTrueState>>>, Path(id): Path<String>) -> Response {
    let reply = {
        let mut state = state.lock().expect("GoTrue state");
        *state.lookups.entry(id.clone()).or_insert(0) += 1;
        if state.gone.contains(&id) { AdminReply::Missing } else { (state.admin.clone())(&id) }
    };
    match reply {
        AdminReply::Ok(user) => (StatusCode::OK, Json(user)).into_response(),
        AdminReply::Missing => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": 404, "error_code": "user_not_found", "msg": "User not found" })),
        )
            .into_response(),
        AdminReply::Unavailable => {
            (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "code": 500, "msg": "Internal Server Error" })))
                .into_response()
        }
    }
}

async fn admin_delete(State(state): State<Arc<Mutex<GoTrueState>>>, Path(id): Path<String>) -> Response {
    let reply = {
        let mut state = state.lock().expect("GoTrue state");
        state.deleted.push(id.clone());
        let reply = state.deletion;
        if matches!(reply, DeletionReply::Deleted) {
            state.gone.insert(id);
        }
        reply
    };
    match reply {
        DeletionReply::Deleted => (StatusCode::OK, Json(json!({}))).into_response(),
        DeletionReply::Missing => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": 404, "error_code": "user_not_found", "msg": "User not found" })),
        )
            .into_response(),
        DeletionReply::Unavailable => {
            (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "code": 500, "msg": "Internal Server Error" })))
                .into_response()
        }
    }
}

async fn user_by_token(State(state): State<Arc<Mutex<GoTrueState>>>, headers: HeaderMap) -> Response {
    let bearer = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .trim_start_matches("Bearer ")
        .to_string();
    let reply = {
        let mut state = state.lock().expect("GoTrue state");
        state.user_calls += 1;
        (state.user.clone())(&bearer)
    };
    match reply {
        UserReply::Live(user) => (StatusCode::OK, Json(user)).into_response(),
        UserReply::Ended => (
            StatusCode::FORBIDDEN,
            Json(json!({
                "code": 403,
                "error_code": "session_not_found",
                "msg": "Session from session_id claim in JWT does not exist",
            })),
        )
            .into_response(),
        UserReply::Unreachable => {
            (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "msg": "upstream unavailable" }))).into_response()
        }
        UserReply::Hang => std::future::pending::<Response>().await,
    }
}

async fn token(
    State(state): State<Arc<Mutex<GoTrueState>>>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let (reply, hold) = {
        let mut state = state.lock().expect("GoTrue state");
        state.grants.push((query, body));
        let network = headers
            .get("sb-forwarded-for")
            .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
        state.grant_networks.push(network);
        (state.grant.clone(), state.hold.clone())
    };
    if let Some(hold) = hold {
        hold.wait().await;
    }
    match reply {
        GrantReply::Tokens(body) => (StatusCode::OK, Json(body)).into_response(),
        GrantReply::Refused => (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": 400,
                "error_code": "invalid_credentials",
                "msg": "Invalid login credentials",
            })),
        )
            .into_response(),
        GrantReply::RateLimited => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "code": 429,
                "error_code": "over_request_rate_limit",
                "msg": "Request rate limit reached",
            })),
        )
            .into_response(),
        GrantReply::Unavailable => {
            (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "code": 500, "msg": "Internal Server Error" })))
                .into_response()
        }
    }
}

impl GoTrue {
    /// Starts one: a confirmed user, deletes succeed, `/auth/v1/user` unreachable, passwords refused.
    pub(crate) async fn start() -> GoTrue {
        let state = Arc::new(Mutex::new(GoTrueState {
            admin: Arc::new(|user_id: &str| AdminReply::Ok(confirmed_user(user_id))),
            user: Arc::new(|_: &str| UserReply::Unreachable),
            jwks: JwksReply::Serve(json!({ "keys": [] })),
            deletion: DeletionReply::Deleted,
            lookups: IndexMap::new(),
            user_calls: 0,
            jwks_calls: 0,
            deleted: Vec::new(),
            gone: IndexSet::new(),
            grant: GrantReply::Refused,
            grants: Vec::new(),
            grant_networks: Vec::new(),
            hold: None,
        }));
        let routes = axum::Router::new()
            .route("/auth/v1/.well-known/jwks.json", get(jwks))
            .route("/auth/v1/user", get(user_by_token))
            .route("/auth/v1/admin/users/{id}", get(admin_user).delete(admin_delete))
            .route("/auth/v1/token", post(token))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free local port");
        let url = format!("http://{}", listener.local_addr().expect("the bound address"));
        tokio::spawn(async move {
            axum::serve(listener, routes).await.expect("the scripted GoTrue serves");
        });
        GoTrue { url, state }
    }

    pub(crate) fn issuer(&self) -> String {
        format!("{}/auth/v1", self.url)
    }

    pub(crate) fn answer_admin(&self, reply: impl Fn(&str) -> AdminReply + Send + Sync + 'static) {
        self.state.lock().expect("GoTrue state").admin = Arc::new(reply);
    }

    fn answer_user(&self, reply: impl Fn(&str) -> UserReply + Send + Sync + 'static) {
        self.state.lock().expect("GoTrue state").user = Arc::new(reply);
    }

    pub(crate) fn answer_jwks(&self, reply: JwksReply) {
        self.state.lock().expect("GoTrue state").jwks = reply;
    }

    pub(crate) fn answer_deletion(&self, reply: DeletionReply) {
        self.state.lock().expect("GoTrue state").deletion = reply;
    }

    fn lookups(&self) -> IndexMap<String, u32> {
        self.state.lock().expect("GoTrue state").lookups.clone()
    }

    fn total(&self) -> u32 {
        self.lookups().values().sum()
    }

    fn user_calls(&self) -> u32 {
        self.state.lock().expect("GoTrue state").user_calls
    }

    fn jwks_calls(&self) -> u32 {
        self.state.lock().expect("GoTrue state").jwks_calls
    }

    pub(crate) fn deleted(&self) -> Vec<String> {
        self.state.lock().expect("GoTrue state").deleted.clone()
    }

    fn answer_grant(&self, reply: GrantReply) {
        self.state.lock().expect("GoTrue state").grant = reply;
    }

    fn grants(&self) -> Vec<(Option<String>, Value)> {
        self.state.lock().expect("GoTrue state").grants.clone()
    }

    fn grant_networks(&self) -> Vec<Option<String>> {
        self.state.lock().expect("GoTrue state").grant_networks.clone()
    }

    fn hold_grants_until(&self, waiting: usize) {
        self.state.lock().expect("GoTrue state").hold = Some(Arc::new(tokio::sync::Barrier::new(waiting)));
    }
}

pub(crate) fn supabase_auth(gotrue: &GoTrue, clock: &Clock) -> Auth {
    let clock = clock.clone();
    Auth::Supabase(SupabaseAuth::new(SupabaseAuthInput {
        url: gotrue.url.clone(),
        secret_key: "secret-key".to_string(),
        jwt_secret: Some(JWT_SECRET.to_string()),
        now: Some(Arc::new(move || clock.now())),
        ..SupabaseAuthInput::default()
    }))
}

/// The Supabase provider with no shared secret: tier 1 is the only local tier (R1144000).
pub(crate) fn supabase_auth_no_secret(gotrue: &GoTrue, clock: &Clock) -> Auth {
    let clock = clock.clone();
    Auth::Supabase(SupabaseAuth::new(SupabaseAuthInput {
        url: gotrue.url.clone(),
        secret_key: "secret-key".to_string(),
        jwt_secret: None,
        now: Some(Arc::new(move || clock.now())),
        ..SupabaseAuthInput::default()
    }))
}

/// An HS256 token over `claims`, with §9.2's audience and an expiry far ahead.
pub(crate) fn sign(gotrue: &GoTrue, user_id: &str, claims: Value) -> String {
    sign_at(gotrue, user_id, claims, FAR_FUTURE)
}

pub(crate) fn sign_at(gotrue: &GoTrue, user_id: &str, mut claims: Value, exp: i64) -> String {
    claims["sub"] = json!(user_id);
    claims["iss"] = json!(gotrue.issuer());
    claims["aud"] = json!("authenticated");
    claims["exp"] = json!(exp);
    jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(JWT_SECRET.as_bytes()).expect("a secret that is not empty"),
    )
    .expect("an HS256 token")
}

pub(crate) struct Harness {
    pub(crate) gotrue: GoTrue,
    pub(crate) clock: Clock,
    pub(crate) auth: Auth,
}

impl Harness {
    pub(crate) async fn new() -> Harness {
        let gotrue = GoTrue::start().await;
        let clock = Clock::new();
        let auth = supabase_auth(&gotrue, &clock);
        Harness { gotrue, clock, auth }
    }

    /// A tier-2 token: signed with the legacy shared secret, with §9.2's issuer and audience.
    pub(crate) fn token_for(&self, user_id: &str) -> String {
        sign(
            &self.gotrue,
            user_id,
            json!({ "email": format!("{user_id}@example.test"), "app_metadata": { "provider": "email" } }),
        )
    }

    /// A tier-2 token naming its provider session, as every Supabase access token does.
    fn session_token_for(&self, user_id: &str, session_id: &str) -> String {
        sign(
            &self.gotrue,
            user_id,
            json!({
                "email": format!("{user_id}@example.test"),
                "session_id": session_id,
                "app_metadata": { "provider": "email" },
            }),
        )
    }

    fn token_at(&self, user_id: &str, aal: &str, session_id: Option<&str>) -> String {
        let mut claims = json!({
            "email": format!("{user_id}@example.test"),
            "aal": aal,
            "app_metadata": { "provider": "email" },
        });
        if let Some(session_id) = session_id {
            claims["session_id"] = json!(session_id);
        }
        sign(&self.gotrue, user_id, claims)
    }

    pub(crate) async fn app(&self) -> Arc<App> {
        app_with(supabase_auth(&self.gotrue, &self.clock)).await
    }
}

/// `support::deps::test_app()` with `auth` in place of the fixture auth.
pub(crate) async fn app_with(auth: Auth) -> Arc<App> {
    let Ok(mut app) = Arc::try_unwrap(test_app().await) else {
        panic!("support::deps::test_app() keeps a second handle on its App");
    };
    app.auth = auth;
    Arc::new(app)
}

/// One request through the router: status and exact body bytes (R145, R160 compare bytes).
pub(crate) async fn raw(
    app: &Arc<App>,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, String) {
    raw_from(app, "203.0.113.7", method, path, token, body).await
}

/// `raw` from client `address` (the last `X-Forwarded-For` entry, R190).
pub(crate) async fn raw_from(
    app: &Arc<App>,
    address: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, String) {
    let mut request = axum::http::Request::builder()
        .method(method)
        .uri(format!("https://server.test{path}"))
        .header("content-type", "application/json")
        .header("x-forwarded-for", address)
        .extension(axum::extract::ConnectInfo(std::net::SocketAddr::from(([127, 0, 0, 1], 40_000))));
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let body = body.map_or_else(axum::body::Body::empty, |body| axum::body::Body::from(body.to_string()));
    let response = jackioh_server::app::router(app.clone())
        .oneshot(request.body(body).expect("a request"))
        .await
        .expect("the router answers");
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.expect("the body");
    (status, String::from_utf8(bytes.to_vec()).expect("a UTF-8 body"))
}

pub(crate) fn row<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).expect("a store row")
}

pub(crate) fn fake_of(app: &App) -> &Arc<tokio::sync::Mutex<jackioh_server::db::fake::FakeData>> {
    let Db::Fake(data) = &app.db else {
        panic!("support::deps::test_app() runs on the fake store");
    };
    data
}

async fn profile_of(app: &Arc<App>, user_id: &str) -> Profile {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let profile = tx.profiles_get_by_user_id(user_id).await.expect("a read").expect("the fixture profile");
    tx.commit().await.expect("a commit");
    profile
}

#[derive(Clone, Default)]
pub(crate) struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("captured log").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Captured {
    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("captured log")).into_owned()
    }

    /// Routes this thread's `tracing` output here until the guard drops.
    pub(crate) fn install(&self) -> tracing::subscriber::DefaultGuard {
        let writer = self.clone();
        let subscriber = tracing_subscriber::fmt().json().with_writer(move || writer.clone()).finish();
        crate::support::deps::set_log_default(subscriber)
    }
}

/// R159 — how long a verified email stays verified (§9.2, §9.4).
mod r159_how_long_a_verified_email_stays_verified {
    use super::*;

    #[tokio::test]
    async fn r159_remembers_a_confirmed_email_briefly_and_per_user_id_and_asks_again_once_it_lapses() {
        let h = Harness::new().await;
        let alice = h.token_for(ALICE);
        let bob = h.token_for(BOB);

        // PREMISE: the yes came from the auth server, not from the token.
        let first = h.auth.verify(&alice).await.expect("alice verifies");
        assert_eq!(first.user_id, ALICE);
        assert!(first.email_verified);
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 1)]));

        h.clock.charge(1).await;
        assert!(h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 1)]));

        // Per user id: Alice's yes says nothing about Bob.
        assert!(h.auth.verify(&bob).await.expect("bob verifies").email_verified);
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 1), (BOB, 1)]));

        h.clock.charge(CACHE_TTL_MS * 10).await;
        assert!(h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 2), (BOB, 1)]));
    }

    #[tokio::test]
    async fn r159_each_remembered_email_forgets_those_past_the_window() {
        let h = Harness::new().await;
        let Auth::Supabase(provider) = &h.auth else { panic!("the harness builds the Supabase provider") };
        let carol = "ca201000-0000-4000-8000-000000000003";

        h.auth.verify(&h.token_for(ALICE)).await.expect("alice verifies");
        h.clock.charge(EMAIL_CONFIRMED_CACHE_TTL_MS - 1).await;
        h.auth.verify(&h.token_for(BOB)).await.expect("bob verifies");
        assert_eq!(provider.confirmed_count(), 2);

        h.clock.charge(1).await;
        h.auth.verify(&h.token_for(carol)).await.expect("carol verifies");
        assert_eq!(provider.confirmed_count(), 2);
    }

    /// R159: a remembered yes lasts up to, not at, a full window.
    #[tokio::test]
    async fn r159_a_remembered_email_answers_up_to_its_window_and_is_asked_again_at_it() {
        let h = Harness::new().await;
        let alice = h.token_for(ALICE);
        assert!(h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 1)]));

        h.clock.charge(EMAIL_CONFIRMED_CACHE_TTL_MS - 1).await;
        assert!(h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 1)]));

        h.clock.charge(1).await;
        assert!(h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 2)]));
    }

    #[tokio::test]
    async fn r159_never_caches_the_no_so_an_account_that_has_just_clicked_its_link_is_unlocked_at_once() {
        let h = Harness::new().await;
        h.gotrue.answer_admin(|user_id| AdminReply::Ok(unconfirmed_user(user_id)));
        let alice = h.token_for(ALICE);

        let before = h.auth.verify(&alice).await.expect("alice verifies");
        assert_eq!(before.user_id, ALICE);
        assert!(!before.email_verified);
        assert_eq!(h.gotrue.total(), 1);

        // A negative is never remembered, so the provider is asked afresh.
        assert!(!h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.total(), 2);

        // The link is clicked, clock unmoved: R159 unlocks now, not after a window.
        h.gotrue.answer_admin(|user_id| AdminReply::Ok(confirmed_user(user_id)));
        assert!(h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.total(), 3);
    }

    #[tokio::test]
    async fn r159_fails_closed_when_the_provider_cannot_be_reached_the_identity_stands_the_email_does_not() {
        let h = Harness::new().await;
        h.gotrue.answer_admin(|_| AdminReply::Unavailable);
        let alice = h.token_for(ALICE);

        let outage = h.auth.verify(&alice).await.expect("the identity stands");
        // The signature proved who this is, so the identity survives…
        assert_eq!(outage.user_id, ALICE);
        assert_eq!(outage.email.as_deref(), Some(format!("{ALICE}@example.test").as_str()));
        assert_eq!(serde_json::to_value(&outage.app_metadata).expect("JSON"), json!({ "provider": "email" }));
        // …but nothing proved the email, so §9.4 step 1 must not pass.
        assert!(!outage.email_verified);
        assert_eq!(h.gotrue.total(), 1);

        // An outage caches nothing: the recovered provider is believed at once.
        h.gotrue.answer_admin(|user_id| AdminReply::Ok(confirmed_user(user_id)));
        assert!(h.auth.verify(&alice).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.total(), 2);
    }

    #[tokio::test]
    async fn r159_caches_only_what_the_provider_gave_a_deleted_user_is_refused_never_remembered() {
        let h = Harness::new().await;
        h.gotrue.answer_admin(|_| AdminReply::Missing);
        let alice = h.token_for(ALICE);

        // A `missing` is not a yes: nothing cached, token refused.
        assert!(h.auth.verify(&alice).await.is_err());
        assert!(h.auth.verify(&alice).await.is_err());
        assert_eq!(h.gotrue.total(), 2);
    }
}

async fn with_sessions(user: impl Fn(&str) -> UserReply + Send + Sync + 'static) -> Harness {
    let h = Harness::new().await;
    h.gotrue.answer_user(user);
    h
}

/// R194 — an ended session's access token is refused here too (§9.2, §9.4).
mod r194_an_ended_sessions_access_token_is_refused_here_too {
    use super::*;

    #[tokio::test]
    async fn r194_refuses_a_well_signed_unexpired_token_whose_session_the_provider_has_ended() {
        let h = with_sessions(|_| UserReply::Ended).await;
        let token = h.session_token_for(ALICE, "session-revoked");

        // Only the provider knows the session is gone.
        assert!(h.auth.verify(&token).await.is_err());
        assert_eq!(h.gotrue.user_calls(), 1);

        let app = h.app().await;
        let (status, _, _) = call(&app, "GET", "/api/auth/me", Some(&token), Value::Null).await;
        assert_eq!(status, 401);
    }

    #[tokio::test]
    async fn r194_remembers_a_live_session_only_briefly_so_an_ending_takes_effect_within_the_window() {
        let h = with_sessions(|_| UserReply::Live(confirmed_user(ALICE))).await;
        let token = h.session_token_for(ALICE, "session-a");

        let first = h.auth.verify(&token).await.expect("a live session");
        assert_eq!(first.user_id, ALICE);
        assert!(first.email_verified);
        assert_eq!(h.gotrue.user_calls(), 1);
        assert_eq!(h.gotrue.total(), 0);

        // Signed out elsewhere. Inside the window the live answer still stands…
        h.gotrue.answer_user(|_| UserReply::Ended);
        h.clock.charge(1).await;
        assert_eq!(h.auth.verify(&token).await.expect("still remembered").user_id, ALICE);
        assert_eq!(h.gotrue.user_calls(), 1);

        // …and once it lapses the provider is asked again, and the token is refused.
        h.clock.charge(LIVE_TTL_MS).await;
        assert!(h.auth.verify(&token).await.is_err());
        assert_eq!(h.gotrue.user_calls(), 2);
    }

    #[tokio::test]
    async fn r194_remembers_each_session_on_its_own_one_sessions_answer_says_nothing_about_anothers() {
        let h = with_sessions(|_| UserReply::Live(confirmed_user(ALICE))).await;
        let kept = h.session_token_for(ALICE, "session-kept");
        let other = h.session_token_for(ALICE, "session-other");

        assert_eq!(h.auth.verify(&kept).await.expect("a live session").user_id, ALICE);
        let ended = other.clone();
        h.gotrue.answer_user(move |token| {
            if token == ended { UserReply::Ended } else { UserReply::Live(confirmed_user(ALICE)) }
        });
        // The same user, another session: asked on its own, and refused.
        assert!(h.auth.verify(&other).await.is_err());
        assert_eq!(h.auth.verify(&kept).await.expect("still live").user_id, ALICE);
        assert_eq!(h.gotrue.user_calls(), 2);
    }

    #[tokio::test]
    async fn r194_a_provider_that_cannot_be_reached_signs_nobody_out_and_proves_no_email() {
        let h = with_sessions(|_| UserReply::Unreachable).await;
        let token = h.session_token_for(ALICE, "session-a");

        let outage = h.auth.verify(&token).await.expect("the identity stands");
        assert_eq!(outage.user_id, ALICE);
        // The admin lookup still decides the email, as before the session check existed (R159).
        assert_eq!(h.gotrue.total(), 1);
        // The silence is remembered for the outage window only (R3209000).
        h.clock.charge(OUTAGE_TTL_MS).await;
        h.gotrue.answer_user(|_| UserReply::Ended);
        assert!(h.auth.verify(&token).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn r194_the_session_check_cannot_hang_a_request_it_goes_out_with_a_timeout() {
        // `/auth/v1/user` never answers; the request returns on the check's timeout (R3209000).
        let h = with_sessions(|_| UserReply::Hang).await;
        let token = h.session_token_for(ALICE, "session-a");
        let bound = Duration::from_secs(u64::try_from(AUTH_PROVIDER_TIMEOUT_SECONDS * 2).expect("seconds"));
        let verified = tokio::time::timeout(bound, h.auth.verify(&token))
            .await
            .expect("the session check gave up on its own timeout");
        // Nobody answered, so the identity stands (R159's outage rule).
        assert_eq!(verified.expect("the identity stands").user_id, ALICE);
        assert_eq!(h.gotrue.user_calls(), 1);
    }

    #[tokio::test]
    async fn r194_never_honors_a_token_on_another_users_answer() {
        let h = with_sessions(|_| UserReply::Live(confirmed_user(BOB))).await;
        let token = h.session_token_for(ALICE, "session-a");
        assert!(h.auth.verify(&token).await.is_err());
    }

    #[tokio::test]
    async fn r194_a_token_that_names_no_session_is_verified_as_before_the_admin_lookup_no_session_check() {
        // A token with no `session_id` must not call `/auth/v1/user`.
        let h = with_sessions(|_| UserReply::Ended).await;
        let token = h.token_for(ALICE);
        assert!(h.auth.verify(&token).await.expect("alice verifies").email_verified);
        assert_eq!(h.gotrue.user_calls(), 0);
        assert_eq!(h.gotrue.total(), 1);
    }
}

/// R160: identical sign-up and sign-in error (§9.2, §9.4, §9.8, R145, SURFACE §11.3, R1443).
mod r160_r145_the_identical_sign_up_and_sign_in_error {
    use super::*;

    async fn sign_in(app: &Arc<App>, email: &str, password: &str) -> (u16, String) {
        raw(app, "POST", "/api/auth/signin", None, Some(json!({ "email": email, "password": password })))
            .await
    }

    #[tokio::test]
    async fn r160_answers_no_such_account_and_wrong_password_byte_identically_at_sign_in() {
        let app = test_app().await;
        let responses = [
            sign_in(&app, "ghost@example.test", "hunter2").await, // no such account
            sign_in(&app, "e2e-p1@jackioh.test", "hunter2").await, // wrong password
            sign_in(&app, "e2e-pending@jackioh.test", "hunter2").await, // a pending account's, also wrong
        ];

        assert!(responses.iter().all(|(status, _)| *status == 401));
        let bodies: IndexSet<&str> = responses.iter().map(|(_, body)| body.as_str()).collect();
        assert_eq!(bodies.len(), 1);
        for (_, body) in &responses {
            assert!(!body.to_lowercase().contains("invalid login credentials"));
            assert!(!body.contains("ghost@example.test"));
        }
    }

    #[tokio::test]
    async fn r160_brokers_no_sign_up_so_an_address_that_has_an_account_looks_exactly_like_a_new_one() {
        // Sign-up is the browser's (§9.2): every address gets the router's 404.
        let app = test_app().await;
        let body = |email: &str| json!({ "email": email, "password": "hunter2" });
        let taken = raw(&app, "POST", "/api/auth/signup", None, Some(body("e2e-p1@jackioh.test"))).await;
        let fresh = raw(&app, "POST", "/api/auth/signup", None, Some(body("fresh@example.test"))).await;
        assert_eq!(taken.0, 404);
        assert_eq!(taken, fresh);
        assert!(!taken.1.contains("already registered"));
    }

    #[tokio::test]
    async fn r160s_control_the_same_endpoint_still_tells_four_other_outcomes_apart() {
        // Control: the endpoint does tell requests apart.
        let app = test_app().await;

        let refused = sign_in(&app, "x@y.test", "p").await;
        assert_eq!(refused.0, 401);

        let accepted = sign_in(&app, "e2e-p1@jackioh.test", "e2e-p1-password").await;
        assert_eq!(accepted.0, 200);
        assert!(accepted.1.contains("accessToken"));
        assert_ne!(accepted.1, refused.1);

        let malformed =
            raw(&app, "POST", "/api/auth/signin", None, Some(json!({ "email": "x@y.test" }))).await;
        assert_eq!(malformed.0, 400);
        assert_ne!(malformed.1, refused.1);

        // A provider brokering no password: 503 naming where sign-in happens (§9.2).
        let h = Harness::new().await;
        let disabled = sign_in(&h.app().await, "x@y.test", "p").await;
        assert_eq!(disabled.0, 503);
        assert_ne!(disabled.1, refused.1);

        let distinct: IndexSet<&str> =
            [&refused.1, &accepted.1, &malformed.1, &disabled.1].into_iter().map(String::as_str).collect();
        assert_eq!(distinct.len(), 4);
    }

    #[tokio::test]
    async fn r160_flattens_a_provider_refusal_too_not_only_one_that_names_the_account() {
        // Neither the provider's words nor the address reach the client.
        let app = test_app().await;
        let (status, body) = sign_in(&app, "e2e-p2@jackioh.test", "not-the-password").await;
        assert_eq!(status, 401);
        assert!(!body.to_lowercase().contains("invalid login credentials"));
        assert!(!body.contains("e2e-p2@jackioh.test"));
    }

    #[tokio::test]
    async fn r160_keeps_the_503_for_an_unconfigured_password_path_an_unavailable_not_a_flattened_401() {
        // The one rejection that is not about an account: passed through unchanged.
        let h = Harness::new().await;
        let refused = h.auth.sign_in("a@b.test", "p").await;
        assert!(matches!(refused, Err(AuthError::Unavailable { .. })));
    }
}

// R1443

/// R1443 — signing in with a username (§9.4, R160, R190, R192, R665).
///
/// The fixtures hold the usernames R144's reseed gives them, bare: `e2e_p1`, `e2e_p2`.
mod r1443_username_sign_in {
    use super::*;
    use jackioh_server::config::{USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW, USERNAME_SIGN_IN_WINDOW_MS};

    const ADDRESS: &str = "203.0.113.7";

    async fn sign_in_from(app: &Arc<App>, address: &str, username: &str, password: &str) -> (u16, String) {
        raw_from(
            app,
            address,
            "POST",
            "/api/auth/username-signin",
            None,
            Some(json!({ "username": username, "password": password })),
        )
        .await
    }

    async fn sign_in(app: &Arc<App>, username: &str, password: &str) -> (u16, String) {
        sign_in_from(app, ADDRESS, username, password).await
    }

    fn body_of(text: &str) -> Value {
        serde_json::from_str(text).expect("a JSON body")
    }

    async fn claim(app: &Arc<App>, token: &str, username: &str) {
        let (status, _, body) =
            call(app, "PUT", "/api/username", Some(token), json!({ "username": username })).await;
        assert_eq!(status, 200, "claim {username}: {body}");
    }

    #[tokio::test]
    async fn r1443_signs_in_by_username_in_any_case_and_with_a_tag() {
        let app = test_app().await;
        let (status, text) = sign_in(&app, "E2E_P1", "e2e-p1-password").await;
        assert_eq!(status, 200, "{text}");
        let body = body_of(&text);
        assert_eq!(body["session"]["accessToken"], json!("e2e-token-p1"));
        assert_eq!(body["emailVerified"], json!(true));
        assert_eq!(body["secondFactor"], Value::Null);

        // `Max` is p2's, bare; `Max#1` is p1's.
        claim(&app, "e2e-token-p2", "Max").await;
        claim(&app, "e2e-token-p1", "Max#1").await;
        let (status, text) = sign_in(&app, "max", "e2e-p2-password").await;
        assert_eq!(status, 200, "{text}");
        assert_eq!(body_of(&text)["session"]["accessToken"], json!("e2e-token-p2"));
        let (status, text) = sign_in(&app, " MAX#1 ", "e2e-p1-password").await;
        assert_eq!(status, 200, "{text}");
        assert_eq!(body_of(&text)["session"]["accessToken"], json!("e2e-token-p1"));
        // The tag names the account: `Max#1` with p2's password is not p2.
        assert_eq!(sign_in(&app, "Max#1", "e2e-p2-password").await.0, 401);
        // The name p1 gave up names nobody now.
        assert_eq!(sign_in(&app, "e2e_p1", "e2e-p1-password").await.0, 401);
    }

    #[tokio::test]
    async fn r1443_no_such_name_a_wrong_password_and_a_malformed_name_read_byte_identically() {
        let app = test_app().await;
        let responses = [
            sign_in(&app, "ghost", "hunter2").await,            // no such name
            sign_in(&app, "e2e_p1", "hunter2").await,           // wrong password
            sign_in(&app, "e2e_p1#x", "hunter2").await,         // no name at all
            sign_in(&app, "e2e_p1#1", "e2e-p1-password").await, // a tag the account does not carry
        ];
        assert!(responses.iter().all(|(status, _)| *status == 401), "{responses:?}");
        let bodies: IndexSet<&str> = responses.iter().map(|(_, body)| body.as_str()).collect();
        assert_eq!(bodies.len(), 1);
        let body = responses[0].1.as_str();
        assert!(!body.contains('@'), "{body}");
        assert!(!body.to_lowercase().contains("invalid login credentials"));
        assert_ne!(body, sign_in_email_refusal(&app).await, "its own sentence, not the email door's");

        let missing =
            raw(&app, "POST", "/api/auth/username-signin", None, Some(json!({ "username": "e2e_p1" }))).await;
        assert_eq!(missing.0, 400);
        let missing = raw(
            &app,
            "POST",
            "/api/auth/username-signin",
            None,
            Some(json!({ "password": "e2e-p1-password" })),
        )
        .await;
        assert_eq!(missing.0, 400);
    }

    async fn sign_in_email_refusal(app: &Arc<App>) -> String {
        raw(
            app,
            "POST",
            "/api/auth/signin",
            None,
            Some(json!({ "email": "ghost@example.test", "password": "hunter2" })),
        )
        .await
        .1
    }

    #[tokio::test(start_paused = true)]
    async fn r1443_limits_attempts_per_address_and_per_name() {
        let app = test_app().await;
        for _ in 0..USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW {
            assert_eq!(sign_in_from(&app, "198.51.100.1", "e2e_p1", "wrong").await.0, 401);
        }
        // The address is spent, whichever name it tries next and with the right password…
        let (status, text) = sign_in_from(&app, "198.51.100.1", "e2e_p2", "e2e-p2-password").await;
        assert_eq!(status, 429, "{text}");
        let wait = body_of(&text)["error"]["details"]["retryAfterMs"].as_i64().expect("R192's wait");
        assert!(wait > 0 && wait <= USERNAME_SIGN_IN_WINDOW_MS, "{wait}");
        // …and so is the name, from any other address.
        let (status, _) = sign_in_from(&app, "198.51.100.2", "E2E_P1", "e2e-p1-password").await;
        assert_eq!(status, 429);
        // Another name from another address is untouched.
        let (status, _) = sign_in_from(&app, "198.51.100.2", "e2e_p2", "e2e-p2-password").await;
        assert_eq!(status, 200);

        // The wait it named is the wait.
        tokio::time::advance(Duration::from_millis(u64::try_from(wait).expect("a wait"))).await;
        let (status, _) = sign_in_from(&app, "198.51.100.1", "e2e_p1", "e2e-p1-password").await;
        assert_eq!(status, 200);
    }

    async fn pupils(app: &Arc<App>, count: usize) -> Vec<String> {
        let mut data = fake_of(app).lock().await;
        (0..count)
            .map(|n| {
                let name = format!("pupil_{n}");
                data.seed_profile(json!({
                    "id": format!("profile-{name}"),
                    "username": name,
                    "email": format!("{name}@example.test"),
                }));
                name
            })
            .collect()
    }

    fn granted() -> GrantReply {
        GrantReply::Tokens(json!({ "access_token": "access-1", "user": { "id": "pupil" } }))
    }

    async fn all_at_once(app: &Arc<App>, names: &[String]) -> Vec<(u16, String)> {
        let sent = names.iter().map(|name| sign_in(app, name, "pw")).collect();
        super::r1144000_a_failed_key_set_refresh_keeps_the_last_good_keys::join_all(sent).await
    }

    #[tokio::test]
    async fn r1443_thirty_good_sign_ins_from_one_address_all_work() {
        let h = Harness::new().await;
        h.gotrue.answer_grant(granted());
        let app = h.app().await;
        for name in pupils(&app, 3 * USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW).await {
            let (status, text) = sign_in(&app, &name, "pw").await;
            assert_eq!(status, 200, "{name}: {text}");
        }
    }

    #[tokio::test]
    async fn r1443_thirty_good_sign_ins_at_the_same_moment_all_work() {
        let h = Harness::new().await;
        h.gotrue.answer_grant(granted());
        // Holding a whole allowance at the provider makes the rest wait for a slot.
        h.gotrue.hold_grants_until(USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW);
        let app = h.app().await;
        let names = pupils(&app, 3 * USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW).await;
        let answers = all_at_once(&app, &names).await;
        assert!(answers.iter().all(|(status, _)| *status == 200), "{answers:?}");
        assert_eq!(h.gotrue.grants().len(), names.len());
    }

    #[tokio::test]
    async fn r1443_eleven_bad_sign_ins_from_one_address_are_limited() {
        let h = Harness::new().await;
        let app = h.app().await;
        let names = pupils(&app, USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW + 1).await;
        let (last, first) = names.split_last().expect("eleven names");
        for name in first {
            assert_eq!(sign_in(&app, name, "wrong").await.0, 401, "{name}");
        }
        let (status, text) = sign_in(&app, last, "wrong").await;
        assert_eq!(status, 429, "{text}");
        let wait = body_of(&text)["error"]["details"]["retryAfterMs"].as_i64().expect("R192's wait");
        assert!(wait > 0 && wait <= USERNAME_SIGN_IN_WINDOW_MS, "{wait}");
        assert_eq!(h.gotrue.grants().len(), USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW);

        let h = Harness::new().await;
        let app = h.app().await;
        let names = pupils(&app, 2 * USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW).await;
        let answers = all_at_once(&app, &names).await;
        let answered = |wanted: u16| answers.iter().filter(|(status, _)| *status == wanted).count();
        assert_eq!(answered(401), USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW, "{answers:?}");
        assert_eq!(answered(429), USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW, "{answers:?}");
        assert_eq!(h.gotrue.grants().len(), USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW);
    }

    #[tokio::test]
    async fn r1443_only_a_refusal_counts_against_the_address() {
        let h = Harness::new().await;
        let app = h.app().await;
        let more = USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW + 1;
        let names = pupils(&app, 2 * more + 2).await;

        h.gotrue.answer_grant(GrantReply::RateLimited);
        for name in &names[..more] {
            assert_eq!(sign_in(&app, name, "pw").await.0, 429, "{name}");
        }
        h.gotrue.answer_grant(GrantReply::Unavailable);
        for name in &names[more..2 * more] {
            assert_eq!(sign_in(&app, name, "pw").await.0, 503, "{name}");
        }
        // A name's own limit refuses without judging a password, so those cost the address nothing.
        h.gotrue.answer_grant(granted());
        let spent = &names[2 * more];
        for _ in 0..USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW {
            assert_eq!(sign_in(&app, spent, "pw").await.0, 200);
        }
        for _ in 0..more {
            assert_eq!(sign_in(&app, spent, "pw").await.0, 429);
        }
        let (status, text) = sign_in(&app, &names[2 * more + 1], "pw").await;
        assert_eq!(status, 200, "{text}");
    }

    #[tokio::test]
    async fn r1443_the_grant_carries_the_callers_network() {
        let h = Harness::new().await;
        let app = h.app().await;
        for (forwarded, network) in [
            ("198.51.100.9", "198.51.100.9"),
            // An IPv6 caller is its /56 (R190), sent as a bare address.
            ("2001:db8:1:1ff:abcd::1", "2001:db8:1:100::"),
            ("6.6.6.6, 198.51.100.10", "198.51.100.10"),
        ] {
            let body = json!({ "username": "e2e_p1", "password": "pw" });
            let mut request = json_request("POST", "/api/auth/username-signin", &body, None, Some(forwarded));
            request.headers_mut().insert("sb-forwarded-for", "6.6.6.6".parse().expect("a header"));
            let (status, _, reply) = send(&app, request).await;
            assert_eq!(status, 401, "{reply}");
            assert_eq!(h.gotrue.grant_networks().last(), Some(&Some(network.to_string())), "{forwarded}");
        }
        assert_eq!(sign_in_from(&app, "somewhere", "e2e_p1", "pw").await.0, 401);
        assert_eq!(h.gotrue.grant_networks().last(), Some(&None));
    }

    #[tokio::test]
    async fn r1443_no_log_line_names_the_address_or_the_username() {
        const CALLER: &str = "198.51.100.77";
        let h = Harness::new().await;
        let app = h.app().await;
        let name = pupils(&app, 1).await.remove(0);
        let log = Captured::default();
        let _guard = log.install();

        h.gotrue.answer_grant(granted());
        assert_eq!(sign_in_from(&app, CALLER, &name, "pw").await.0, 200);
        h.gotrue.answer_grant(GrantReply::Unavailable);
        assert_eq!(sign_in_from(&app, CALLER, &name, "pw").await.0, 503);
        h.gotrue.answer_grant(GrantReply::Refused);
        for _ in 0..USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW - 2 {
            assert_eq!(sign_in_from(&app, CALLER, &name, "pw").await.0, 401);
        }
        assert_eq!(sign_in_from(&app, CALLER, &name, "pw").await.0, 429);
        for _ in 0..2 {
            assert_eq!(sign_in_from(&app, CALLER, "ghost", "pw").await.0, 401);
        }
        assert_eq!(sign_in_from(&app, CALLER, "ghost", "pw").await.0, 429);

        let logged = log.text();
        assert!(logged.contains("auth.username_signin_rejected"), "{logged}");
        for secret in [CALLER, "pupil_0", "pupil_0@example.test", "ghost"] {
            assert!(!logged.contains(secret), "the log names {secret}: {logged}");
        }
    }

    #[tokio::test]
    async fn r1443_asks_the_provider_with_the_accounts_address_and_never_sends_it_back() {
        let h = Harness::new().await;
        h.gotrue.answer_grant(GrantReply::Tokens(json!({
            "access_token": "access-1",
            "refresh_token": "refresh-1",
            "expires_in": 3600,
            "user": {
                "id": "e2e-p1",
                "email": "e2e-p1@jackioh.test",
                "email_confirmed_at": "2026-10-01T00:00:00Z",
                "factors": [{ "id": "factor-1", "factor_type": "totp", "status": "verified" }],
            },
        })));
        let app = h.app().await;

        let (status, text) = sign_in(&app, "E2E_P1", "pw").await;
        assert_eq!(status, 200, "{text}");
        assert_eq!(
            body_of(&text),
            json!({
                "session": { "accessToken": "access-1", "refreshToken": "refresh-1", "expiresIn": 3600 },
                "emailVerified": true,
                "secondFactor": "factor-1",
            })
        );
        assert!(!text.contains("e2e-p1@jackioh.test"));
        assert_eq!(
            h.gotrue.grants(),
            vec![(
                Some("grant_type=password".to_string()),
                json!({ "email": "e2e-p1@jackioh.test", "password": "pw" }),
            )]
        );
    }

    #[tokio::test]
    async fn r1443_a_zero_second_lifetime_from_the_provider_answers_no_lifetime() {
        let h = Harness::new().await;
        h.gotrue.answer_grant(GrantReply::Tokens(json!({
            "access_token": "access-1",
            "expires_in": 0,
            "user": { "id": "e2e-p1", "email_confirmed_at": "2026-10-01T00:00:00Z" },
        })));
        let app = h.app().await;

        let (status, text) = sign_in(&app, "e2e_p1", "pw").await;
        assert_eq!(status, 200, "{text}");
        assert_eq!(
            body_of(&text)["session"],
            json!({ "accessToken": "access-1", "refreshToken": null, "expiresIn": null })
        );
    }

    /// R665: the code needed is the first verified `totp` factor.
    #[tokio::test]
    async fn r665_the_second_factor_is_the_first_verified_authenticator_app() {
        let h = Harness::new().await;
        h.gotrue.answer_grant(GrantReply::Tokens(json!({
            "access_token": "access-1",
            "user": {
                "id": "e2e-p1",
                "email_confirmed_at": "2026-10-01T00:00:00Z",
                "factors": [
                    { "id": "phone-1", "factor_type": "phone", "status": "verified" },
                    { "id": "app-unverified", "factor_type": "totp", "status": "unverified" },
                    { "id": "app-verified", "factor_type": "totp", "status": "verified" },
                ],
            },
        })));
        let app = h.app().await;

        let (status, text) = sign_in(&app, "e2e_p1", "pw").await;
        assert_eq!(status, 200, "{text}");
        assert_eq!(body_of(&text)["secondFactor"], json!("app-verified"));
    }

    #[tokio::test]
    async fn r1443_turns_the_providers_refusal_limit_and_outage_into_ours() {
        let h = Harness::new().await;
        let app = h.app().await;
        let log = Captured::default();
        let _guard = log.install();

        // A refusal reads as no such name; no such name never reaches the provider.
        let refused = sign_in(&app, "e2e_p1", "pw-never-logged").await;
        let ghost = sign_in(&app, "ghost", "pw-never-logged").await;
        assert_eq!(refused.0, 401);
        assert_eq!(refused, ghost);
        assert_eq!(h.gotrue.grants().len(), 1);
        let logged = log.text();
        assert!(logged.contains("auth.username_signin_rejected"), "{logged}");
        for secret in ["e2e-p1@jackioh.test", "e2e_p1", "pw-never-logged"] {
            assert!(!logged.contains(secret), "the log names {secret}: {logged}");
        }

        h.gotrue.answer_grant(GrantReply::RateLimited);
        let (status, text) = sign_in(&app, "e2e_p1", "pw").await;
        assert_eq!(status, 429);
        assert_eq!(body_of(&text)["error"]["details"]["retryAfterMs"], json!(USERNAME_SIGN_IN_WINDOW_MS));
        assert_ne!(text, refused.1);

        h.gotrue.answer_grant(GrantReply::Unavailable);
        assert_eq!(sign_in(&app, "e2e_p1", "pw").await.0, 503);

        // No token, or an app with no id (R665), is no session.
        for answer in [
            json!({ "refresh_token": "refresh-1" }),
            json!({
                "access_token": "access-1",
                "user": { "factors": [{ "factor_type": "totp", "status": "verified" }] },
            }),
        ] {
            h.gotrue.answer_grant(GrantReply::Tokens(answer));
            assert_eq!(sign_in(&app, "e2e_p1", "pw").await.0, 503);
        }
    }

    #[tokio::test]
    async fn r5715000_a_failed_password_grant_leaves_no_part_of_the_password_in_the_log_or_the_body() {
        const PASSWORD: &str = "Zq7vXk9wJm#4Lp2";
        const PART: usize = 4;
        let h = Harness::new().await;
        let app = h.app().await;
        let log = Captured::default();
        let _guard = log.install();

        let refused = sign_in(&app, "e2e_p1", PASSWORD).await;
        assert_eq!(refused.0, 401);
        assert_eq!(h.gotrue.grants().len(), 1, "the provider saw the grant");
        h.gotrue.answer_grant(GrantReply::RateLimited);
        let limited = sign_in(&app, "e2e_p1", PASSWORD).await;
        assert_eq!(limited.0, 429);
        h.gotrue.answer_grant(GrantReply::Unavailable);
        let down = sign_in(&app, "e2e_p1", PASSWORD).await;
        assert_eq!(down.0, 503);

        let logged = log.text();
        assert!(logged.contains("auth.username_signin_rejected"), "{logged}");
        let parts = PASSWORD.as_bytes().windows(PART).map(|part| std::str::from_utf8(part).expect("ASCII"));
        for part in parts.chain([PASSWORD]) {
            for text in [&logged, &refused.1, &limited.1, &down.1] {
                assert!(!text.contains(part), "{part:?} is in {text}");
            }
        }
        let account = format!("{:?}", jackioh_server::api::e2e::E2E_ACCOUNTS[0]);
        assert!(account.contains(jackioh_server::env::REDACTED), "{account}");
        assert!(!account.contains(jackioh_server::api::e2e::E2E_ACCOUNTS[0].password), "{account}");
    }
}

/// Match reachability via `currentMatchId` on `/api/auth/me` (§9.5).
mod api_auth_me_reports_the_callers_own_current_match {
    use super::*;

    const TOKEN: &str = "e2e-token-p1";

    #[tokio::test]
    async fn is_null_for_an_account_that_is_not_in_a_match() {
        let app = test_app().await;
        let profile = profile_of(&app, "e2e-p1").await;
        assert_eq!(profile.in_match_id, None, "premise: not in a match");

        let (status, _, body) = call(&app, "GET", "/api/auth/me", Some(TOKEN), Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(body["currentMatchId"], Value::Null);
    }

    #[tokio::test]
    async fn names_the_match_once_the_player_is_in_one_which_is_what_the_waiting_player_reads() {
        let app = test_app().await;
        let profile = profile_of(&app, "e2e-p1").await;
        let mut tx = app.db.begin(Some(profile.id.as_str())).await.expect("a transaction");
        tx.profiles_set_in_match(&profile.id, Some("match-42")).await.expect("a write");
        tx.commit().await.expect("a commit");

        let (status, _, body) = call(&app, "GET", "/api/auth/me", Some(TOKEN), Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(body["currentMatchId"], json!("match-42"), "the id /play navigates to");
    }

    #[tokio::test]
    async fn names_the_callers_own_series_while_it_is_not_over_and_only_then_r259_r264() {
        let app = test_app().await;
        let profile = profile_of(&app, "e2e-p1").await;
        let read = || async { call(&app, "GET", "/api/auth/me", Some(TOKEN), Value::Null).await.2 };

        assert_eq!(read().await["currentSeriesId"], Value::Null, "premise: in no series");

        // Between a series' games nobody is in a match.
        let trio = json!({
            "name": "t",
            "decks": [{ "name": "a", "cards": [] }, { "name": "b", "cards": [] }, { "name": "c", "cards": [] }],
        });
        let series = json!({
            "id": "series-7",
            "sides": [
                { "profileId": profile.id, "trio": trio, "wins": 0, "pick": null },
                { "profileId": "rival", "trio": trio, "wins": 0, "pick": null },
            ],
            "catalogVersion": jackioh_cards::catalog_version(),
            "ranked": false,
            "seedBase": "s",
            "status": "picking",
            "games": [],
            "nextMatchId": "reserved",
            "pickDeadline": null,
            "winner": null,
            "endReason": null,
            "ratingBefore": null,
            "ratingAfter": null,
            "createdAt": 0,
            "updatedAt": 0,
            "endedAt": null,
            "version": 1,
        });
        q!(app, series_create(&row(series.clone())));

        let during = read().await;
        assert_eq!(during["currentSeriesId"], json!("series-7"));
        assert_eq!(during["currentMatchId"], Value::Null);

        let mut over = series;
        over["status"] = json!("over");
        over["version"] = json!(2);
        let mut tx = app.db.begin(None).await.expect("a transaction");
        assert!(tx.series_update(&row(over)).await.expect("a write"), "the compare-and-set lands");
        tx.commit().await.expect("a commit");
        assert_eq!(read().await["currentSeriesId"], Value::Null);
    }
}

/// `/api/profile` reports identity and the ladder record. The caller is the active fixture `e2e-p1`.
mod api_profile_reports_identity_and_the_ladder_record {
    use super::*;

    const TOKEN: &str = "e2e-token-p1";

    #[tokio::test]
    async fn reports_the_address_the_account_is_tied_to_so_a_player_can_see_who_they_are() {
        let app = test_app().await;
        let (status, _, body) = call(&app, "GET", "/api/profile", Some(TOKEN), Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(body["email"], json!("e2e-p1@jackioh.test"));
        assert_eq!(body["status"], json!("active"));
    }

    #[tokio::test]
    async fn is_a_null_win_rate_not_zero_before_any_match_is_finished() {
        let app = test_app().await;
        let (_, _, body) = call(&app, "GET", "/api/profile", Some(TOKEN), Value::Null).await;
        assert_eq!(body["record"], json!({ "wins": 0, "losses": 0, "draws": 0 }));
        assert_eq!(body["winRate"], Value::Null);
    }

    /// R3733000: the account screen's "Member since" reads when the profile was made.
    #[tokio::test]
    async fn r3733000_the_profile_carries_when_it_was_made() {
        let app = test_app().await;
        let (_, _, body) = call(&app, "GET", "/api/profile", Some(TOKEN), Value::Null).await;
        let made = body["createdAt"].as_i64();
        assert!(matches!(made, Some(n) if n > 0), "createdAt was {made:?}");
    }

    /// A winnerless row is a draw (§9.5): played, but neither win nor loss, so 1-1-1 is a third.
    #[tokio::test]
    async fn counts_wins_losses_and_draws_from_results_and_rates_on_all_three() {
        let app = test_app().await;
        let profile = profile_of(&app, "e2e-p1").await;
        let other = profile_of(&app, "e2e-p2").await;

        let result = |match_id: &str, winner: Option<&str>| {
            json!({
                "matchId": match_id,
                "players": [profile.id, other.id],
                "winnerProfileId": winner,
                "reason": if winner.is_none() { "match-ceiling" } else { "concede" },
                "turns": 3,
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
                "endedAt": 10,
            })
        };
        let mut tx = app.db.begin(None).await.expect("a transaction");
        tx.results_insert(&row(result("m1", Some(profile.id.as_str())))).await.expect("a write");
        tx.results_insert(&row(result("m2", Some(other.id.as_str())))).await.expect("a write");
        tx.results_insert(&row(result("m3", None))).await.expect("a write");
        tx.commit().await.expect("a commit");

        let (_, _, body) = call(&app, "GET", "/api/profile", Some(TOKEN), Value::Null).await;
        assert_eq!(body["record"], json!({ "wins": 1, "losses": 1, "draws": 1 }));
        let win_rate = body["winRate"].as_f64().expect("a win rate");
        assert!((win_rate - 1.0 / 3.0).abs() < 1e-5);
    }

    async fn face_of(app: &Arc<App>) -> Value {
        let (status, _, body) = call(app, "GET", "/api/profile", Some(TOKEN), Value::Null).await;
        assert_eq!(status, 200, "{body}");
        body["face"].clone()
    }

    async fn pick(app: &Arc<App>, body: Value) -> (u16, Value) {
        let (status, _, answer) = call(app, "PUT", "/api/profile/face", Some(TOKEN), body).await;
        (status, answer)
    }

    async fn own(app: &App, profile_id: &str, cosmetic_id: &str) {
        let grant = CosmeticGrant {
            profile_id: profile_id.to_owned(),
            card_id: None,
            cosmetic_id: cosmetic_id.to_owned(),
            delta: 1,
            reason: EconomyReason::PackOpen,
            reference: None,
            dev: false,
            at: now_ms(),
        };
        assert!(q!(app, economy_cosmetics_grant(&grant)));
    }

    /// Issue #10039: a pick is the account's, so any device's read of the profile answers it.
    #[tokio::test]
    async fn r10039001_a_picked_picture_and_frame_are_saved_and_read_back() {
        let app = test_app().await;
        let profile = profile_of(&app, "e2e-p1").await;
        assert_eq!(face_of(&app).await, json!({ "picture": null, "frame": null }), "never picked");

        let (status, body) = pick(&app, json!({ "picture": "picture-lotus" })).await;
        assert_eq!((status, &body["face"]), (200, &json!({ "picture": "picture-lotus", "frame": null })));
        // A key left out keeps its pick.
        let (status, body) = pick(&app, json!({ "frame": "frame-carved-wood" })).await;
        let both = json!({ "picture": "picture-lotus", "frame": "frame-carved-wood" });
        assert_eq!((status, &body["face"]), (200, &both));
        assert_eq!(face_of(&app).await, both);

        // An earned picture, a frame and a hero portrait, once each is owned.
        for id in ["picture-void", "frame-prism", "portrait-timmy"] {
            own(&app, &profile.id, id).await;
        }
        for face in [
            json!({ "picture": "picture-void", "frame": "frame-prism" }),
            json!({ "picture": "portrait-timmy", "frame": "frame-prism" }),
            json!({ "picture": "portrait-vanilla", "frame": "frame-plain" }),
            json!({ "picture": "picture-standard", "frame": "frame-plain" }),
        ] {
            let (status, body) = pick(&app, face.clone()).await;
            assert_eq!((status, &body["face"]), (200, &face));
            assert_eq!(face_of(&app).await, face);
        }
        let other = profile_of(&app, "e2e-p2").await;
        assert_eq!((other.picture, other.frame), (None, None), "nobody else's");
    }

    #[tokio::test]
    async fn r10039001_an_unowned_or_wrong_kind_pick_is_refused_and_writes_nothing() {
        let app = test_app().await;
        let (status, _) =
            pick(&app, json!({ "picture": "picture-lotus", "frame": "frame-carved-wood" })).await;
        assert_eq!(status, 200);
        let before = face_of(&app).await;
        for body in [
            json!({ "picture": "picture-void" }),
            json!({ "picture": "portrait-timmy" }),
            json!({ "frame": "frame-prism" }),
            // One refused half refuses the whole pick.
            json!({ "picture": "picture-temple", "frame": "frame-prism" }),
            json!({ "picture": "frame-plain" }),
            json!({ "frame": "picture-standard" }),
            json!({ "picture": "picture-nobody-made" }),
            json!({ "picture": "" }),
            json!({ "picture": null }),
            json!({ "picture": 7 }),
            json!({}),
        ] {
            let (status, answer) = pick(&app, body.clone()).await;
            assert_eq!(status, 400, "{body}: {answer}");
            assert_eq!(answer["error"]["code"], json!("bad_request"), "{body}");
            assert_eq!(face_of(&app).await, before, "{body}");
        }
        let (status, _, _) =
            call(&app, "PUT", "/api/profile/face", None, json!({ "picture": "picture-lotus" })).await;
        assert_eq!(status, 401);
    }

    #[tokio::test]
    async fn r612_sends_no_rating_here_or_in_api_auth_me() {
        let app = test_app().await;
        for path in ["/api/profile", "/api/auth/me"] {
            let (_, _, body) = call(&app, "GET", path, Some(TOKEN), Value::Null).await;
            let text = body.to_string().to_lowercase();
            for word in ["rating", "deviation", "volatility"] {
                assert!(!text.contains(word), "{path} names {word}");
            }
        }
    }
}

/// R665 — two-step sign-in: an account with an authenticator app needs an aal2 token.
mod r665_two_step_sign_in_an_account_with_an_authenticator_app_needs_an_aal2_token {
    use super::*;

    #[tokio::test]
    async fn r665_refuses_an_aal1_token_for_an_account_with_a_verified_factor_and_takes_its_aal2_token() {
        let h = Harness::new().await;
        h.gotrue.answer_admin(|user_id| AdminReply::Ok(enrolled_user(user_id)));

        // A password alone (aal1) is not enough once the account has an authenticator app…
        assert!(h.auth.verify(&h.token_at(ALICE, "aal1", None)).await.is_err());
        // …the code's level is, and the identity and the verified email come through as ever.
        let ok = h.auth.verify(&h.token_at(ALICE, "aal2", None)).await.expect("aal2 verifies");
        assert_eq!(ok.user_id, ALICE);
        assert!(ok.email_verified);

        // The aal1 token cannot read `/api/auth/me` either.
        let app = h.app().await;
        let aal1 = h.token_at(ALICE, "aal1", None);
        let (status, _, _) = call(&app, "GET", "/api/auth/me", Some(&aal1), Value::Null).await;
        assert_eq!(status, 401);
    }

    #[tokio::test]
    async fn r665_an_account_without_a_factor_is_unchanged_aal1_or_no_aal_claim_at_all_is_honored() {
        let h = Harness::new().await;
        assert_eq!(
            h.auth.verify(&h.token_at(ALICE, "aal1", None)).await.expect("aal1 verifies").user_id,
            ALICE
        );
        assert_eq!(h.auth.verify(&h.token_for(BOB)).await.expect("no aal verifies").user_id, BOB);
    }

    /// R3074000: only `aal2` proves the second factor for a strict server's admin routes.
    #[tokio::test]
    async fn r665_only_an_aal2_token_says_its_session_proved_the_second_factor() {
        let looked_up = Harness::new().await;
        let checked = with_sessions(|_| UserReply::Live(confirmed_user(ALICE))).await;
        let cases = [
            (&looked_up, looked_up.token_at(ALICE, "aal2", None), true),
            (&looked_up, looked_up.token_at(ALICE, "aal1", None), false),
            (&looked_up, looked_up.token_for(ALICE), false),
            (&checked, checked.token_at(ALICE, "aal2", Some("s-1")), true),
            (&checked, checked.token_at(ALICE, "aal1", Some("s-2")), false),
            (&checked, checked.session_token_for(ALICE, "s-3"), false),
        ];
        for (h, token, proved) in cases {
            let user = h.auth.verify(&token).await.expect("verifies");
            assert_eq!(user.second_factor, proved, "{token}");
        }
        assert_eq!(checked.gotrue.user_calls(), 3);
    }

    #[tokio::test]
    async fn r665_reads_the_factor_from_the_providers_user_only_a_verified_totp_factor_counts() {
        let unfinished =
            with_sessions(|_| UserReply::Live(user_with_factors(ALICE, &[("unverified", "totp")]))).await;
        let token = unfinished.token_at(ALICE, "aal1", Some("s-1"));
        assert_eq!(unfinished.auth.verify(&token).await.expect("aal1 verifies").user_id, ALICE);

        let other_kind =
            with_sessions(|_| UserReply::Live(user_with_factors(ALICE, &[("verified", "phone")]))).await;
        let token = other_kind.token_at(ALICE, "aal1", Some("s-2"));
        assert_eq!(other_kind.auth.verify(&token).await.expect("aal1 verifies").user_id, ALICE);

        let enrolled = with_sessions(|_| {
            UserReply::Live(user_with_factors(ALICE, &[("unverified", "totp"), ("verified", "totp")]))
        })
        .await;
        assert!(enrolled.auth.verify(&enrolled.token_at(ALICE, "aal1", Some("s-3"))).await.is_err());
        let token = enrolled.token_at(ALICE, "aal2", Some("s-4"));
        assert_eq!(enrolled.auth.verify(&token).await.expect("aal2 verifies").user_id, ALICE);
    }

    #[tokio::test]
    async fn r665_an_outage_cannot_lower_the_bar_the_last_answer_that_the_account_has_a_factor_stands() {
        let h = Harness::new().await;
        h.gotrue.answer_admin(|user_id| AdminReply::Ok(enrolled_user(user_id)));
        assert!(h.auth.verify(&h.token_at(ALICE, "aal1", None)).await.is_err());

        // Provider gone after the cache lapsed: aal1 still refused, aal2 kept (R159's outage rule).
        h.clock.charge(CACHE_TTL_MS * 10).await;
        h.gotrue.answer_admin(|_| AdminReply::Unavailable);
        assert!(h.auth.verify(&h.token_at(ALICE, "aal1", None)).await.is_err());
        assert_eq!(
            h.auth.verify(&h.token_at(ALICE, "aal2", None)).await.expect("aal2 verifies").user_id,
            ALICE
        );
    }

    #[tokio::test]
    async fn r665_removing_the_factor_lowers_the_bar_again_once_the_provider_says_so() {
        let h = Harness::new().await;
        h.gotrue.answer_admin(|user_id| AdminReply::Ok(enrolled_user(user_id)));
        assert!(h.auth.verify(&h.token_at(ALICE, "aal1", None)).await.is_err());

        h.clock.charge(CACHE_TTL_MS * 10).await;
        h.gotrue.answer_admin(|user_id| AdminReply::Ok(confirmed_user(user_id)));
        assert_eq!(
            h.auth.verify(&h.token_at(ALICE, "aal1", None)).await.expect("aal1 verifies").user_id,
            ALICE
        );
    }
}

// R1144000: a failed refresh of the sign-in key set keeps the last good keys

/// R1144000: a failed key set refresh keeps the last good keys (§9.2, §9.4, R159).
mod r1144000_a_failed_key_set_refresh_keeps_the_last_good_keys {
    use super::*;
    use crate::api::es256_test_only as es256;
    use jackioh_server::config::{
        JWKS_CACHE_MAX_AGE_MS, JWKS_COOLDOWN_MS, JWKS_FETCH_TIMEOUT_MS, JWKS_STALE_MAX_MS,
    };
    use std::future::{Future, poll_fn};
    use std::pin::Pin;
    use std::task::Poll;

    async fn no_secret() -> (GoTrue, Clock, Auth) {
        let gotrue = GoTrue::start().await;
        let clock = Clock::new();
        let auth = supabase_auth_no_secret(&gotrue, &clock);
        (gotrue, clock, auth)
    }

    fn token_for_as(gotrue: &GoTrue, user_id: &str, kid: &str) -> String {
        es256::sign_with_kid(
            kid,
            &gotrue.issuer(),
            user_id,
            json!({
                "email": format!("{user_id}@example.test"),
                "app_metadata": { "provider": "email" },
            }),
        )
    }

    /// A tier-1 token: ES256, signed by the test-only key.
    fn token_for(gotrue: &GoTrue, user_id: &str) -> String {
        es256::sign(
            &gotrue.issuer(),
            user_id,
            json!({
                "email": format!("{user_id}@example.test"),
                "app_metadata": { "provider": "email" },
            }),
        )
    }

    pub(super) async fn join_all<F: Future>(futures: Vec<F>) -> Vec<F::Output> {
        let mut futures: Vec<Pin<Box<F>>> = futures.into_iter().map(Box::pin).collect();
        let mut outputs: Vec<Option<F::Output>> = futures.iter().map(|_| None).collect();
        poll_fn(|cx| {
            let mut pending = false;
            for (future, output) in futures.iter_mut().zip(outputs.iter_mut()) {
                if output.is_none() {
                    match future.as_mut().poll(cx) {
                        Poll::Ready(value) => *output = Some(value),
                        Poll::Pending => pending = true,
                    }
                }
            }
            if pending { Poll::Pending } else { Poll::Ready(()) }
        })
        .await;
        outputs.into_iter().map(|output| output.expect("every future finished")).collect()
    }

    #[tokio::test]
    async fn r1144000_verifies_an_es256_token_through_the_published_set() {
        let (gotrue, _clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));

        let verified = auth.verify(&token_for(&gotrue, ALICE)).await.expect("tier 1 verifies");
        assert_eq!(verified.user_id, ALICE);
        assert!(verified.email_verified);
        assert_eq!(gotrue.jwks_calls(), 1);
    }

    #[tokio::test]
    async fn r1144000_a_failed_refetch_serves_the_stale_set_and_retries_at_most_once_per_cooldown() {
        let (gotrue, clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let token = token_for(&gotrue, ALICE);
        assert_eq!(auth.verify(&token).await.expect("fresh verifies").user_id, ALICE);
        assert_eq!(gotrue.jwks_calls(), 1);

        clock.charge(JWKS_CACHE_MAX_AGE_MS + 1).await;
        gotrue.answer_jwks(JwksReply::Fail);
        assert_eq!(auth.verify(&token).await.expect("stale verifies").user_id, ALICE);
        assert_eq!(gotrue.jwks_calls(), 2);

        // Inside the cooldown no request fetches again: the stale set answers them all.
        assert!(auth.verify(&token).await.is_ok());
        assert!(auth.verify(&token).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 2);

        // Past the cooldown the next request retries the endpoint once.
        clock.charge(JWKS_COOLDOWN_MS).await;
        assert!(auth.verify(&token).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 3);
    }

    #[tokio::test]
    async fn r1144000_a_stale_set_past_its_cap_is_refused() {
        let (gotrue, clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let token = token_for(&gotrue, ALICE);
        assert!(auth.verify(&token).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 1);

        clock.charge(JWKS_CACHE_MAX_AGE_MS + 1).await;
        gotrue.answer_jwks(JwksReply::Fail);
        assert!(auth.verify(&token).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 2);

        // Past the stale cap the last good set is no longer trusted.
        clock.charge(JWKS_STALE_MAX_MS).await;
        let before = gotrue.jwks_calls();
        assert!(auth.verify(&token).await.is_err());
        assert_eq!(gotrue.jwks_calls(), before + 1);
    }

    /// R1144000: in a failed refetch's cooldown the stale set answers up to, not at, its cap.
    #[tokio::test]
    async fn r1144000_inside_the_cooldown_the_stale_set_ends_at_its_cap() {
        let (gotrue, clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let token = token_for(&gotrue, ALICE);
        assert!(auth.verify(&token).await.is_ok());

        // A refetch fails a moment before the cap: the stale set still answers.
        clock.charge(JWKS_CACHE_MAX_AGE_MS + JWKS_STALE_MAX_MS - 1).await;
        gotrue.answer_jwks(JwksReply::Fail);
        assert!(auth.verify(&token).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 2);

        // On the cap, inside the cooldown, it is refused, and nothing is fetched.
        clock.charge(1).await;
        assert!(auth.verify(&token).await.is_err());
        assert_eq!(gotrue.jwks_calls(), 2);
    }

    /// R1144000: a refetch failing on the cap refuses the stale set.
    #[tokio::test]
    async fn r1144000_a_refetch_failing_on_the_cap_refuses_the_stale_set() {
        let (gotrue, clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let token = token_for(&gotrue, ALICE);
        assert!(auth.verify(&token).await.is_ok());

        clock.charge(JWKS_CACHE_MAX_AGE_MS + JWKS_STALE_MAX_MS).await;
        gotrue.answer_jwks(JwksReply::Fail);
        assert!(auth.verify(&token).await.is_err());
        assert_eq!(gotrue.jwks_calls(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn r1144000_ten_concurrent_verifications_make_one_fetch_while_the_route_hangs() {
        let (gotrue, _clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Hang);
        let token = token_for(&gotrue, ALICE);

        // One fetch in flight, not ten serialized ones.
        let bound = Duration::from_millis((JWKS_FETCH_TIMEOUT_MS * 3) as u64);
        let results = tokio::time::timeout(bound, join_all((0..10).map(|_| auth.verify(&token)).collect()))
            .await
            .expect("ten verifications finish together");
        assert_eq!(results.len(), 10);
        // Nothing cached and no second tier: every one is refused…
        assert!(results.iter().all(|result| result.is_err()));
        // …after exactly one fetch.
        assert_eq!(gotrue.jwks_calls(), 1);
    }

    #[tokio::test]
    async fn r1144000_a_dropped_fetching_request_does_not_wedge_the_waiters() {
        let (gotrue, _clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Hang);
        let token = token_for(&gotrue, ALICE);

        // The fetching request hangs up while a second waits on it; the endpoint recovers.
        let fetching = tokio::time::timeout(Duration::from_millis(300), auth.verify(&token));
        let waiting = async {
            // The hanging fetch has reached the route before it recovers.
            while gotrue.jwks_calls() < 1 {
                tokio::task::yield_now().await;
            }
            gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
            tokio::time::timeout(Duration::from_millis(JWKS_FETCH_TIMEOUT_MS as u64), auth.verify(&token))
                .await
        };
        let (fetching, waiting) = tokio::join!(fetching, waiting);
        assert!(fetching.is_err(), "the fetching request was dropped");
        assert_eq!(waiting.expect("the waiter is not wedged").expect("verifies").user_id, ALICE);
        assert_eq!(gotrue.jwks_calls(), 2);

        assert!(auth.verify(&token).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 2);
    }

    #[tokio::test]
    async fn r1144000_a_key_a_successful_refetch_dropped_is_refused() {
        let (gotrue, clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let token_a = token_for(&gotrue, ALICE);
        assert!(auth.verify(&token_a).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 1);

        // The endpoint rotates to a set without the old key: the refetch replaces the set whole.
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body_b()));
        clock.charge(JWKS_CACHE_MAX_AGE_MS + 1).await;
        assert!(auth.verify(&token_a).await.is_err());
        assert_eq!(gotrue.jwks_calls(), 2);

        // …and the replacement key verifies, without another fetch.
        let token_b = token_for_as(&gotrue, ALICE, es256::TEST_ONLY_ES256_KID_B);
        assert_eq!(auth.verify(&token_b).await.expect("the new key verifies").user_id, ALICE);
        assert_eq!(gotrue.jwks_calls(), 2);
    }

    #[tokio::test]
    async fn r1144000_a_failed_refetch_is_logged() {
        let log = Captured::default();
        let _guard = log.install();
        let (gotrue, clock, auth) = no_secret().await;
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let token = token_for(&gotrue, ALICE);
        assert!(auth.verify(&token).await.is_ok());

        clock.charge(JWKS_CACHE_MAX_AGE_MS + 1).await;
        gotrue.answer_jwks(JwksReply::Fail);
        assert!(auth.verify(&token).await.is_ok());
        let logged = log.text();
        assert!(logged.contains("auth.jwks.fetch_failed"), "{logged}");
    }
}

// R3209000: requests that arrive together share one provider check

/// R3209000: concurrent requests share one provider check; a silence is remembered briefly (§9.2,
/// §9.4, R159, R194, R1144000).
mod r3209000_requests_that_arrive_together_share_one_provider_check {
    use super::r1144000_a_failed_key_set_refresh_keeps_the_last_good_keys::join_all;
    use super::*;
    use crate::api::es256_test_only as es256;
    use jackioh_server::config::JWKS_COOLDOWN_MS;

    #[tokio::test]
    async fn r3209000_ten_concurrent_requests_for_one_session_make_one_session_check() {
        let h = with_sessions(|_| UserReply::Live(confirmed_user(ALICE))).await;
        let token = h.session_token_for(ALICE, "session-a");

        let results = join_all((0..10).map(|_| h.auth.verify(&token)).collect()).await;
        for result in results {
            let user = result.expect("a live session");
            assert_eq!(user.user_id, ALICE);
            assert!(user.email_verified);
        }
        // One provider question, no admin lookup.
        assert_eq!(h.gotrue.user_calls(), 1);
        assert_eq!(h.gotrue.total(), 0);
    }

    #[tokio::test]
    async fn r3209000_an_ended_session_is_refused_by_every_request_at_the_first_check_after_its_live_memo() {
        let h = with_sessions(|_| UserReply::Live(confirmed_user(ALICE))).await;
        let token = h.session_token_for(ALICE, "session-a");
        assert_eq!(h.auth.verify(&token).await.expect("a live session").user_id, ALICE);

        // Signed out elsewhere: the live answer stands to the last moment of its window…
        h.gotrue.answer_user(|_| UserReply::Ended);
        h.clock.charge(LIVE_TTL_MS - 1).await;
        assert!(h.auth.verify(&token).await.is_ok());
        assert_eq!(h.gotrue.user_calls(), 1);

        // …and past it every concurrent request is refused, on one call.
        h.clock.charge(1).await;
        let results = join_all((0..10).map(|_| h.auth.verify(&token)).collect()).await;
        assert!(results.iter().all(Result::is_err));
        assert_eq!(h.gotrue.user_calls(), 2);

        // An ended answer is never kept.
        assert!(h.auth.verify(&token).await.is_err());
        assert_eq!(h.gotrue.user_calls(), 3);
    }

    #[tokio::test]
    async fn r3209000_an_outage_is_one_call_per_window_and_every_request_inside_it_answers_at_once() {
        let h = with_sessions(|_| UserReply::Unreachable).await;
        let token = h.session_token_for(ALICE, "session-a");

        let results = join_all((0..10).map(|_| h.auth.verify(&token)).collect()).await;
        for result in results {
            assert_eq!(result.expect("the identity stands").user_id, ALICE);
        }
        // One session check, and the email decided by one admin lookup the ten shared (R159).
        assert_eq!(h.gotrue.user_calls(), 1);
        assert_eq!(h.gotrue.total(), 1);

        // Inside the window nobody waits: a provider that would hang is not asked at all.
        h.gotrue.answer_user(|_| UserReply::Hang);
        h.clock.charge(OUTAGE_TTL_MS - 1).await;
        for _ in 0..5 {
            let user = tokio::time::timeout(Duration::from_secs(1), h.auth.verify(&token))
                .await
                .expect("answered from the memo")
                .expect("the identity stands");
            assert_eq!(user.user_id, ALICE);
        }
        assert_eq!(h.gotrue.user_calls(), 1);

        // Past the window the provider is asked again, and an ending it now reports is believed.
        h.gotrue.answer_user(|_| UserReply::Ended);
        h.clock.charge(1).await;
        assert!(h.auth.verify(&token).await.is_err());
        assert_eq!(h.gotrue.user_calls(), 2);
    }

    #[tokio::test]
    async fn r3209000_the_outage_memo_never_outlives_the_live_window() {
        const { assert!(OUTAGE_TTL_MS <= LIVE_TTL_MS) };
        let h = with_sessions(|_| UserReply::Unreachable).await;
        let token = h.session_token_for(ALICE, "session-a");
        assert!(h.auth.verify(&token).await.is_ok());

        // The session ends during the outage: a live window on, it is refused, as R194 promises.
        h.gotrue.answer_user(|_| UserReply::Ended);
        h.clock.charge(LIVE_TTL_MS).await;
        assert!(h.auth.verify(&token).await.is_err());
        assert_eq!(h.gotrue.user_calls(), 2);
    }

    #[tokio::test]
    async fn r3209000_the_session_check_gives_up_after_its_own_timeout_not_the_providers() {
        const { assert!(AUTH_SESSION_CHECK_TIMEOUT_SECONDS < AUTH_PROVIDER_TIMEOUT_SECONDS) };
        // A live answer caches Alice's email, so below only the session check is waited on.
        let h = with_sessions(|_| UserReply::Live(confirmed_user(ALICE))).await;
        let warm = h.session_token_for(ALICE, "session-warm");
        h.auth.verify(&warm).await.expect("a live session");

        // Another session the provider never answers about; the paused clock jumps to its timeout.
        h.gotrue.answer_user(|_| UserReply::Hang);
        tokio::time::pause();
        let started = tokio::time::Instant::now();
        let verified = h.auth.verify(&h.session_token_for(ALICE, "session-hung")).await;
        let waited = started.elapsed();
        assert_eq!(verified.expect("the identity stands").user_id, ALICE);
        let seconds = |seconds: i64| Duration::from_secs(u64::try_from(seconds).expect("seconds"));
        assert!(waited >= seconds(AUTH_SESSION_CHECK_TIMEOUT_SECONDS), "{waited:?}");
        assert!(waited < seconds(AUTH_PROVIDER_TIMEOUT_SECONDS), "{waited:?}");
    }

    #[tokio::test]
    async fn r3209000_a_dropped_checking_request_hands_the_check_to_one_still_waiting() {
        let h = with_sessions(|_| UserReply::Hang).await;
        let token = h.session_token_for(ALICE, "session-a");
        let hang_up = Duration::from_millis(300);

        // The checking request hangs up while a second waits on it; the provider recovers.
        let checking = tokio::time::timeout(hang_up, h.auth.verify(&token));
        let waiting = async {
            // The hanging check has reached the provider before the second request joins it.
            while h.gotrue.user_calls() < 1 {
                tokio::task::yield_now().await;
            }
            h.gotrue.answer_user(|_| UserReply::Live(confirmed_user(ALICE)));
            let joined = tokio::time::Instant::now();
            let answer = tokio::time::timeout(
                Duration::from_secs(u64::try_from(AUTH_SESSION_CHECK_TIMEOUT_SECONDS).expect("seconds")),
                h.auth.verify(&token),
            )
            .await;
            (answer, joined.elapsed())
        };
        let (checking, (waiting, waited)) = tokio::join!(checking, waiting);
        assert!(checking.is_err(), "the checking request was dropped");
        assert!(waiting.expect("the waiter is not wedged").expect("a live session").email_verified);
        assert!(waited >= hang_up / 2, "the waiter joined the check in flight: {waited:?}");
        assert_eq!(h.gotrue.user_calls(), 2);

        assert!(h.auth.verify(&token).await.is_ok());
        assert_eq!(h.gotrue.user_calls(), 2);
    }

    #[tokio::test]
    async fn r3209000_concurrent_misses_for_one_user_share_one_admin_lookup_and_two_users_never_share() {
        let h = Harness::new().await;
        let ids: Vec<&str> = [ALICE; 5].into_iter().chain([BOB; 5]).collect();
        let tokens: Vec<String> = ids.iter().map(|id| h.token_for(id)).collect();

        let results = join_all(tokens.iter().map(|token| h.auth.verify(token)).collect()).await;
        for (result, id) in results.into_iter().zip(ids) {
            let user = result.expect("verifies");
            assert_eq!(user.user_id, id);
            // The lookup's own answer, so one user's answer never reached the other's request.
            assert_eq!(user.email.as_deref(), Some(format!("{id}@example.test").as_str()));
            assert!(user.email_verified);
        }
        assert_eq!(h.gotrue.lookups(), counts(&[(ALICE, 1), (BOB, 1)]));
    }

    #[tokio::test]
    async fn r3209000_one_session_id_under_two_users_is_checked_for_each_on_its_own() {
        let h = Harness::new().await;
        let alice = h.session_token_for(ALICE, "session-same");
        let bob = h.session_token_for(BOB, "session-same");
        let alices = alice.clone();
        h.gotrue.answer_user(move |token| {
            UserReply::Live(confirmed_user(if token == alices { ALICE } else { BOB }))
        });

        let results = join_all([&alice, &bob, &alice, &bob].map(|token| h.auth.verify(token)).into()).await;
        for (result, id) in results.into_iter().zip([ALICE, BOB, ALICE, BOB]) {
            let user = result.expect("a live session");
            assert_eq!(user.user_id, id);
            assert_eq!(user.email.as_deref(), Some(format!("{id}@example.test").as_str()));
        }
        assert_eq!(h.gotrue.user_calls(), 2);

        // Alice's session ends, Bob's stays: Bob's live answer says nothing about Alice.
        let alices = alice.clone();
        h.gotrue.answer_user(move |token| {
            if token == alices { UserReply::Ended } else { UserReply::Live(confirmed_user(BOB)) }
        });
        h.clock.charge(LIVE_TTL_MS).await;
        assert_eq!(h.auth.verify(&bob).await.expect("still live").user_id, BOB);
        assert!(h.auth.verify(&alice).await.is_err());
        assert_eq!(h.gotrue.user_calls(), 4);
    }

    #[tokio::test]
    async fn r3209000_a_rotated_key_verifies_after_its_refetch_and_its_decoded_key_is_kept() {
        let gotrue = GoTrue::start().await;
        let clock = Clock::new();
        let auth = supabase_auth_no_secret(&gotrue, &clock);
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let claims = || {
            json!({
                "email": format!("{ALICE}@example.test"),
                "app_metadata": { "provider": "email" },
            })
        };
        let token_a = es256::sign(&gotrue.issuer(), ALICE, claims());
        let token_b = es256::sign_with_kid(es256::TEST_ONLY_ES256_KID_B, &gotrue.issuer(), ALICE, claims());

        assert_eq!(auth.verify(&token_a).await.expect("the published key verifies").user_id, ALICE);
        assert_eq!(gotrue.jwks_calls(), 1);

        // A new kid inside the cooldown: refused from the held set, no fetch (R1144000).
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body_b()));
        assert!(auth.verify(&token_b).await.is_err());
        assert_eq!(gotrue.jwks_calls(), 1);

        // Past the cooldown its miss refetches once, and the new key verifies…
        clock.charge(JWKS_COOLDOWN_MS).await;
        assert_eq!(auth.verify(&token_b).await.expect("the rotated key verifies").user_id, ALICE);
        assert_eq!(gotrue.jwks_calls(), 2);
        // …and again on the key decoded with its set, with no fetch.
        assert!(auth.verify(&token_b).await.is_ok());
        assert_eq!(gotrue.jwks_calls(), 2);
        // The set was replaced whole: the old kid is refused.
        assert!(auth.verify(&token_a).await.is_err());
        assert_eq!(gotrue.jwks_calls(), 2);
    }
}

/// §9.2's `exp` and `nbf` have no tolerance on either tier: an expired token never reaches the provider.
mod an_expired_token_is_refused {
    use super::*;
    use crate::api::es256_test_only as es256;

    const LONG_PAST: i64 = 1_000_000_000;

    fn claims(user_id: &str) -> Value {
        json!({ "email": format!("{user_id}@example.test"), "app_metadata": { "provider": "email" } })
    }

    #[tokio::test]
    async fn an_hs256_token_past_its_exp_is_refused_with_no_call_upstream() {
        let h = Harness::new().await;
        let expired = sign_at(&h.gotrue, ALICE, claims(ALICE), LONG_PAST);

        assert!(h.auth.verify(&expired).await.is_err());
        assert_eq!((h.gotrue.total(), h.gotrue.user_calls(), h.gotrue.jwks_calls()), (0, 0, 0));
        let body = api_expect(401, h.app().await, "GET", "/api/auth/me", &expired, Value::Null).await;
        assert_eq!(body["error"]["code"], "unauthorized");

        // PREMISE: the same claims, unexpired, verify.
        let live = sign_at(&h.gotrue, ALICE, claims(ALICE), FAR_FUTURE);
        assert_eq!(h.auth.verify(&live).await.expect("a live token").user_id, ALICE);
    }

    #[tokio::test]
    async fn an_hs256_token_before_its_nbf_is_refused() {
        let h = Harness::new().await;
        let mut early = claims(ALICE);
        early["nbf"] = json!(FAR_FUTURE);

        assert!(h.auth.verify(&sign(&h.gotrue, ALICE, early)).await.is_err());
        assert_eq!((h.gotrue.total(), h.gotrue.user_calls(), h.gotrue.jwks_calls()), (0, 0, 0));
    }

    #[tokio::test]
    async fn an_es256_token_past_its_exp_is_refused_by_the_published_set() {
        let gotrue = GoTrue::start().await;
        let auth = supabase_auth_no_secret(&gotrue, &Clock::new());
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let expired = es256::sign_with_kid_at(
            es256::TEST_ONLY_ES256_KID,
            &gotrue.issuer(),
            ALICE,
            claims(ALICE),
            LONG_PAST,
        );

        assert!(auth.verify(&expired).await.is_err());
        assert_eq!((gotrue.total(), gotrue.user_calls()), (0, 0));

        // PREMISE: the same claims, unexpired, verify through the same set.
        let live = es256::sign_with_kid(es256::TEST_ONLY_ES256_KID, &gotrue.issuer(), ALICE, claims(ALICE));
        assert_eq!(auth.verify(&live).await.expect("a live token").user_id, ALICE);
    }

    #[tokio::test]
    async fn an_expired_token_naming_its_session_is_refused_before_the_session_is_checked() {
        let h = Harness::new().await;
        let mut session = claims(ALICE);
        session["session_id"] = json!("session-1");

        // R194's session check asks the provider; an expired token never gets that far.
        assert!(h.auth.verify(&sign_at(&h.gotrue, ALICE, session, LONG_PAST)).await.is_err());
        assert_eq!(h.gotrue.user_calls(), 0);
    }
}

// Forged tokens: `/api/auth/me` answers 401, the socket 4401. Socket cases seed Alice's profile
// first, so a 4401 means the token was refused.
mod jwt_forgeries_are_refused_over_rest_and_the_socket {
    use super::*;
    use crate::api::es256_test_only as es256;
    use crate::support::socket::{create_fake_socket, settle};
    use jackioh_server::actor::ws_server::{MatchCredential, WS_CLOSE, handle_match_socket};

    async fn rest_status(app: &Arc<App>, token: &str) -> u16 {
        let (status, _, _) = call(app, "GET", "/api/auth/me", Some(token), Value::Null).await;
        status
    }

    async fn socket_close(app: &Arc<App>, token: &str) -> Option<u16> {
        let fake = create_fake_socket();
        let half = fake.socket();
        let uri: axum::http::Uri = "/ws/match".parse().expect("a uri");
        handle_match_socket(app, &half, &uri, MatchCredential::Bearer(Some(token.to_string()))).await;
        settle().await;
        fake.close_code()
    }

    /// The profile the socket's account lookup finds for Alice, so only the token can fail.
    async fn seed_alice(app: &Arc<App>) {
        fake_of(app)
            .lock()
            .await
            .seed_profile(json!({"id": "profile-alice", "userId": ALICE, "status": "active"}));
    }

    async fn refused_everywhere(app: &Arc<App>, token: &str) {
        assert_eq!(rest_status(app, token).await, 401, "REST refuses {token}");
        assert_eq!(socket_close(app, token).await, Some(WS_CLOSE.unauthorized), "the socket refuses {token}");
    }

    fn b64url(bytes: &[u8]) -> String {
        use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
        URL_SAFE_NO_PAD.encode(bytes)
    }

    /// An HS256 token over `claims` with `secret`, setting only `sub` and `exp`.
    fn hs256_with_secret(user_id: &str, claims: Value, secret: &[u8]) -> String {
        let mut claims = claims;
        claims["sub"] = json!(user_id);
        claims["exp"] = json!(FAR_FUTURE);
        let key = EncodingKey::from_secret(secret).expect("a secret that is not empty");
        jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &key).expect("an HS256 token")
    }

    fn sign_claims(gotrue: &GoTrue, user_id: &str, claims: Value) -> String {
        let _ = gotrue;
        hs256_with_secret(user_id, claims, JWT_SECRET.as_bytes())
    }

    fn honest_claims(gotrue: &GoTrue) -> Value {
        json!({"iss": gotrue.issuer(), "aud": "authenticated"})
    }

    #[tokio::test]
    async fn refuses_hs256_keyed_with_the_jwks_public_key() {
        let h = Harness::new().await;
        h.gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        // Classic confusion: an HS256 token HMAC-keyed with the published key's own bytes.
        let confusing =
            hs256_with_secret(ALICE, honest_claims(&h.gotrue), es256::TEST_ONLY_ES256_JWK_X.as_bytes());
        let app = h.app().await;
        seed_alice(&app).await;
        refused_everywhere(&app, &confusing).await;
        assert_eq!(
            (h.gotrue.total(), h.gotrue.user_calls(), h.gotrue.jwks_calls()),
            (0, 0, 0),
            "no provider call"
        );
    }

    #[tokio::test]
    async fn refuses_alg_none() {
        let h = Harness::new().await;
        let header = b64url(br#"{"alg":"none","typ":"JWT"}"#);
        let payload = b64url(
            serde_json::to_vec(&json!({
                "sub": ALICE,
                "iss": h.gotrue.issuer(),
                "aud": "authenticated",
                "exp": FAR_FUTURE,
            }))
            .expect("a payload")
            .as_slice(),
        );
        let none_token = format!("{header}.{payload}.");
        let app = h.app().await;
        seed_alice(&app).await;
        refused_everywhere(&app, &none_token).await;
        assert_eq!(
            (h.gotrue.total(), h.gotrue.user_calls(), h.gotrue.jwks_calls()),
            (0, 0, 0),
            "no provider call"
        );
    }

    #[tokio::test]
    async fn refuses_a_token_signed_with_a_published_oct_key() {
        let h = Harness::new().await;
        let secret = b"attacker-oct-secret-1";
        assert_ne!(secret, JWT_SECRET.as_bytes(), "premise: not the shared secret");
        h.gotrue.answer_jwks(JwksReply::Serve(json!({"keys": [{
            "kty": "oct",
            "k": b64url(secret),
            "kid": "attacker-oct",
            "alg": "HS256",
            "use": "sig",
        }]})));
        let oct_token = hs256_with_secret(ALICE, honest_claims(&h.gotrue), secret);
        let app = h.app().await;
        seed_alice(&app).await;
        refused_everywhere(&app, &oct_token).await;
        assert_eq!((h.gotrue.total(), h.gotrue.user_calls()), (0, 0), "no provider call");
    }

    #[tokio::test]
    async fn refuses_an_es256_token_with_a_swapped_alg_header() {
        let h = Harness::new().await;
        h.gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let honest =
            es256::sign(&h.gotrue.issuer(), ALICE, json!({ "email": format!("{ALICE}@example.test") }));
        let parts: Vec<&str> = honest.split('.').collect();
        assert_eq!(parts.len(), 3, "premise: a three-part token");
        let swapped = |alg: &str| {
            let header = b64url(
                serde_json::to_vec(&json!({
                    "alg": alg,
                    "typ": "JWT",
                    "kid": es256::TEST_ONLY_ES256_KID,
                }))
                .expect("a header")
                .as_slice(),
            );
            format!("{header}.{}.{}", parts[1], parts[2])
        };
        let app = h.app().await;
        seed_alice(&app).await;
        // The signature is the ES256 one: neither an RS256 nor an HS256 reading verifies it.
        refused_everywhere(&app, &swapped("RS256")).await;
        refused_everywhere(&app, &swapped("HS256")).await;
        assert_eq!((h.gotrue.total(), h.gotrue.user_calls()), (0, 0), "no provider call");
    }

    #[tokio::test]
    async fn refuses_wrong_or_missing_iss_or_aud() {
        let h = Harness::new().await;
        let issuer = h.gotrue.issuer();
        let cases = [
            json!({"iss": "https://evil.test/auth/v1", "aud": "authenticated"}),
            json!({"iss": issuer, "aud": "evil"}),
            json!({"aud": "authenticated"}),
            json!({"iss": issuer}),
        ];
        let app = h.app().await;
        seed_alice(&app).await;
        for claims in cases {
            refused_everywhere(&app, &sign_claims(&h.gotrue, ALICE, claims)).await;
        }
        assert_eq!(
            (h.gotrue.total(), h.gotrue.user_calls(), h.gotrue.jwks_calls()),
            (0, 0, 0),
            "no provider call"
        );
    }

    #[tokio::test]
    async fn refuses_an_unknown_kid() {
        let gotrue = GoTrue::start().await;
        let clock = Clock::new();
        let auth = supabase_auth_no_secret(&gotrue, &clock);
        gotrue.answer_jwks(JwksReply::Serve(es256::jwks_body()));
        let app = app_with(auth).await;
        // PREMISE: the published key verifies through the same set.
        let known = es256::sign(&gotrue.issuer(), ALICE, json!({ "email": format!("{ALICE}@example.test") }));
        assert_eq!(app.auth.verify(&known).await.expect("the known key verifies").user_id, ALICE);
        assert_eq!(gotrue.jwks_calls(), 1);
        seed_alice(&app).await;
        let unknown = es256::sign_with_kid(
            "unknown-kid",
            &gotrue.issuer(),
            ALICE,
            json!({ "email": format!("{ALICE}@example.test") }),
        );
        refused_everywhere(&app, &unknown).await;
        assert_eq!(gotrue.jwks_calls(), 1, "one fetch; the miss reads the fresh set");
        assert_eq!((gotrue.total(), gotrue.user_calls()), (1, 0), "no call past the premise's admin lookup");
    }

    #[tokio::test]
    async fn refuses_a_forged_hs256_with_no_secret_configured() {
        let gotrue = GoTrue::start().await;
        let clock = Clock::new();
        let auth = supabase_auth_no_secret(&gotrue, &clock);
        gotrue.answer_user(|_| UserReply::Ended);
        let app = app_with(auth).await;
        seed_alice(&app).await;
        let forged = hs256_with_secret(ALICE, honest_claims(&gotrue), b"some-unknown-secret");
        assert_eq!(rest_status(&app, &forged).await, 401);
        assert_eq!(gotrue.user_calls(), 1, "the legacy path asked the provider once");
        assert_eq!(socket_close(&app, &forged).await, Some(WS_CLOSE.unauthorized));
        assert_eq!(gotrue.user_calls(), 2, "once per door; a miss is never remembered");
        assert_eq!(gotrue.total(), 0, "no admin lookup");
    }

    #[tokio::test]
    async fn honest_tokens_still_pass_both_doors() {
        let h = Harness::new().await;
        let token = h.token_for(ALICE);
        assert_eq!(h.auth.verify(&token).await.expect("an honest token verifies").user_id, ALICE);
        let app = h.app().await;
        // Seed first: REST would create a pending profile.
        seed_alice(&app).await;
        assert_eq!(rest_status(&app, &token).await, 200);
        // 4404, not 4401: the token verified and only the match lookup failed.
        assert_eq!(socket_close(&app, &token).await, Some(WS_CLOSE.not_found));
    }
}
