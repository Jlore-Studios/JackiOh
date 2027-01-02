//! The HTTP layer: an axum `Request` in and an axum `Response` out.
//!
//! Handlers are plain async functions, unit-testable without a listener; `app.rs` mounts `dispatch` as
//! its `Router`'s one fallback (SURFACE §11.2). Each route declares its auth requirement, so SPEC §9.4's
//! "a pending account can see the sign-up screen and nothing else" is enforced in one place.
//!
//! Routes are tried in registration order (SURFACE §11.3); a wrong method on a known path answers
//! **404** `not_found` "method not allowed for this path".

use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::api::auth::ME_PATH;
use crate::api::queue::PresenceHold;
use crate::app::{App, Handler, Route};
use crate::auth::{AuthError, AuthUser};
use crate::bot_api::{Via, bot_forbidden};
use crate::config::{
    API_MAX_BODY_BYTES, API_REJECTION_ALERT_THRESHOLD, API_REJECTION_ALERT_WINDOW_MS,
    IPV6_RATE_LIMIT_PREFIX_BITS, KNOWN_PROFILES_MAX, MAX_TRUSTED_PROXY_HOPS, RATING_START,
    ROUTE_FAILING_ALERT_COUNT, ROUTE_FAILING_ALERT_MS,
};
use crate::db::store::{MeReads, Profile, ProfileCreateInput, ProfileStatus, StoreError};
use crate::device_accounts::{
    device_forbidden, device_key_of, is_listed, is_visitor, passes_pending, resolve_device,
};
use crate::loops::FailureRun;
use jackioh_shared::bot_api::BotScope;

// Errors

/// Every error code the API answers with, as snake_case literals.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ApiErrorCode {
    BadRequest,
    Unauthorized,
    EmailUnverified,
    AccountPending,
    AccountBanned,
    /// R757000: the age screen's answer is under `MIN_ACCOUNT_AGE_YEARS`; the account is deleted.
    UnderAge,
    /// R757000, R757001: the account owes the age check or agreement to the terms in force.
    ConsentOwed,
    NotFound,
    Conflict,
    /// R768: what was asked for is gone for good (a replay whose log the retention purge took).
    Gone,
    AlreadyInMatch,
    AlreadyQueued,
    InvalidCode,
    UpdateRequired,
    LoadoutInvalid,
    MatchNotFinished,
    SeriesGame,
    /// R8804000: a rematch of a match a bot token drove a seat of.
    AutomatedSeat,
    DoubleRequiresRanked,
    /// R768: a replay that cannot be shown; `details.reason` is the engine's `ReplayRefusal`.
    ReplayUnavailable,
    RateLimited,
    Unavailable,
    Internal,
    /// R1300000: a dev route asked by an account `DEV_PROFILE_IDS` does not list.
    Forbidden,
    /// R2124000: a spend's `Idempotency-Key` came before with another route or body.
    IdempotencyKeyReused,
    /// R4677000: a `/stats` patch older than anyone but a dev account may read.
    PatchDevOnly,
    /// R7858002: a bot token on a person's route, or without the route's scope.
    BotForbidden,
    /// §9.13 (#3727): a rematch of a daily game.
    Daily,
    /// R10417001: a device account on a route that is not on `DEVICE_ROUTES`.
    DeviceForbidden,
    /// R10417002: Cloudflare refused the visitor's Turnstile token, or it was made on another site.
    CheckFailed,
    /// R10423003: the operator pauses new accounts; a code of its own, so the client tells it from an outage.
    SignUpsPaused,
}

impl ApiErrorCode {
    pub fn status(self) -> u16 {
        match self {
            ApiErrorCode::BadRequest => 400,
            ApiErrorCode::Unauthorized => 401,
            ApiErrorCode::EmailUnverified => 403,
            ApiErrorCode::AccountPending => 403,
            ApiErrorCode::AccountBanned => 403,
            ApiErrorCode::UnderAge => 403,
            ApiErrorCode::ConsentOwed => 403,
            ApiErrorCode::NotFound => 404,
            ApiErrorCode::Conflict => 409,
            ApiErrorCode::Gone => 410,
            ApiErrorCode::AlreadyInMatch => 409,
            ApiErrorCode::AlreadyQueued => 409,
            ApiErrorCode::InvalidCode => 400,
            ApiErrorCode::UpdateRequired => 409,
            ApiErrorCode::LoadoutInvalid => 422,
            ApiErrorCode::MatchNotFinished => 422,
            ApiErrorCode::SeriesGame => 422,
            ApiErrorCode::AutomatedSeat => 409,
            ApiErrorCode::DoubleRequiresRanked => 422,
            ApiErrorCode::ReplayUnavailable => 422,
            ApiErrorCode::RateLimited => 429,
            ApiErrorCode::Unavailable => 503,
            ApiErrorCode::Internal => 500,
            ApiErrorCode::Forbidden => 403,
            ApiErrorCode::IdempotencyKeyReused => 422,
            ApiErrorCode::PatchDevOnly => 403,
            ApiErrorCode::BotForbidden => 403,
            ApiErrorCode::Daily => 409,
            ApiErrorCode::DeviceForbidden => 403,
            ApiErrorCode::CheckFailed => 403,
            ApiErrorCode::SignUpsPaused => 503,
        }
    }

    /// The code as the client reads it (`"bad_request"`, …).
    pub fn as_str(self) -> &'static str {
        match self {
            ApiErrorCode::BadRequest => "bad_request",
            ApiErrorCode::Unauthorized => "unauthorized",
            ApiErrorCode::EmailUnverified => "email_unverified",
            ApiErrorCode::AccountPending => "account_pending",
            ApiErrorCode::AccountBanned => "account_banned",
            ApiErrorCode::UnderAge => "under_age",
            ApiErrorCode::ConsentOwed => "consent_owed",
            ApiErrorCode::NotFound => "not_found",
            ApiErrorCode::Conflict => "conflict",
            ApiErrorCode::Gone => "gone",
            ApiErrorCode::AlreadyInMatch => "already_in_match",
            ApiErrorCode::AlreadyQueued => "already_queued",
            ApiErrorCode::InvalidCode => "invalid_code",
            ApiErrorCode::UpdateRequired => "update_required",
            ApiErrorCode::LoadoutInvalid => "loadout_invalid",
            ApiErrorCode::MatchNotFinished => "match_not_finished",
            ApiErrorCode::SeriesGame => "series_game",
            ApiErrorCode::AutomatedSeat => "automated_seat",
            ApiErrorCode::DoubleRequiresRanked => "double_requires_ranked",
            ApiErrorCode::ReplayUnavailable => "replay_unavailable",
            ApiErrorCode::RateLimited => "rate_limited",
            ApiErrorCode::Unavailable => "unavailable",
            ApiErrorCode::Internal => "internal",
            ApiErrorCode::Forbidden => "forbidden",
            ApiErrorCode::IdempotencyKeyReused => "idempotency_key_reused",
            ApiErrorCode::PatchDevOnly => "patch_dev_only",
            ApiErrorCode::BotForbidden => "bot_forbidden",
            ApiErrorCode::Daily => "daily",
            ApiErrorCode::DeviceForbidden => "device_forbidden",
            ApiErrorCode::CheckFailed => "check_failed",
            ApiErrorCode::SignUpsPaused => "sign_ups_paused",
        }
    }
}

impl std::fmt::Display for ApiErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The one error shape the client ever sees: `{ "error": { code, message, details? } }`.
/// `retry_after_ms` is a `rate_limited` refusal's wait (R192), which the body shows as
/// `details.retryAfterMs`.
#[derive(Clone, Debug)]
pub struct ApiError {
    pub code: ApiErrorCode,
    pub message: String,
    pub details: Option<Value>,
    pub retry_after_ms: Option<i64>,
}

impl ApiError {
    pub fn new(code: ApiErrorCode, message: impl Into<String>) -> ApiError {
        ApiError {
            code,
            message: message.into(),
            details: None,
            retry_after_ms: None,
        }
    }

    pub fn with_details(code: ApiErrorCode, message: impl Into<String>, details: Value) -> ApiError {
        ApiError {
            code,
            message: message.into(),
            details: Some(details),
            retry_after_ms: None,
        }
    }

    /// A 500 error whose body says only "something went wrong", logging `message` as `handler.threw`.
    pub fn internal(message: impl Into<String>) -> ApiError {
        ApiError::new(ApiErrorCode::Internal, message)
    }

    pub fn status(&self) -> u16 {
        self.code.status()
    }

    pub fn body(&self) -> Value {
        let mut error = Map::new();
        error.insert("code".to_string(), Value::String(self.code.as_str().to_string()));
        error.insert("message".to_string(), Value::String(self.message.clone()));
        if let Some(details) = &self.details {
            error.insert("details".to_string(), details.clone());
        }
        json!({ "error": Value::Object(error) })
    }

    /// The body as the client receives it.
    fn body_text(&self) -> String {
        #[derive(Serialize)]
        struct Fields<'a> {
            code: &'a str,
            message: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            details: Option<&'a Value>,
        }
        #[derive(Serialize)]
        struct Envelope<'a> {
            error: Fields<'a>,
        }
        let envelope = Envelope {
            error: Fields {
                code: self.code.as_str(),
                message: &self.message,
                details: self.details.as_ref(),
            },
        };
        serde_json::to_string(&envelope).unwrap_or_else(|_| self.body().to_string())
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

/// A store failure is a 500, but a fenced claim, which a person can act on, is a 503 (R1523000).
impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> ApiError {
        match error {
            // R1523000: a claim fenced by a newer server's epoch wrote nothing; the retry reaches the
            // server that holds the seats now.
            StoreError::Fenced => ApiError::new(
                ApiErrorCode::Unavailable,
                "a new server is taking over; try again",
            ),
            error => ApiError::internal(error.to_string()),
        }
    }
}

/// The provider could not be asked.
impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> ApiError {
        ApiError::new(ApiErrorCode::Unavailable, error.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> ApiError {
        ApiError::internal(error.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        error_response(&self)
    }
}

pub fn bad_request(message: impl Into<String>) -> ApiError {
    ApiError::new(ApiErrorCode::BadRequest, message)
}

/// SPEC §11 R192: a refusal for going too fast says how long to wait, as `details.retryAfterMs` and,
/// through `error_response`, `Retry-After`.
pub fn rate_limited(message: impl Into<String>, retry_after_ms: i64) -> ApiError {
    ApiError {
        code: ApiErrorCode::RateLimited,
        message: message.into(),
        details: Some(json!({ "retryAfterMs": retry_after_ms })),
        retry_after_ms: Some(retry_after_ms),
    }
}

/// A `rate_limited` error's wait when finite and >= 0: the field, else `details.retryAfterMs` (set by
/// hand).
fn retry_after_ms_of(error: &ApiError) -> Option<f64> {
    if error.code != ApiErrorCode::RateLimited {
        return None;
    }
    if let Some(wait) = error.retry_after_ms
        && wait >= 0
    {
        return Some(wait as f64);
    }
    let wait = error
        .details
        .as_ref()?
        .as_object()?
        .get("retryAfterMs")?
        .as_f64()?;
    if !wait.is_finite() || wait < 0.0 {
        return None;
    }
    Some(wait)
}

const JSON_CONTENT_TYPE: &str = "application/json; charset=utf-8";
const NO_STORE: &str = "no-store";

fn json_response(status: u16, text: String, cache_control: &str, retry_after: Option<String>) -> Response {
    let mut response = Response::new(Body::from(text));
    *response.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE));
    if let Ok(value) = HeaderValue::from_str(cache_control) {
        headers.insert(header::CACHE_CONTROL, value);
    }
    if let Some(wait) = retry_after
        && let Ok(value) = HeaderValue::from_str(&wait)
    {
        headers.insert(header::RETRY_AFTER, value);
    }
    response
}

/// `content-type: application/json; charset=utf-8` and `cache-control: no-store`.
pub fn json(status: u16, body: Value) -> Response {
    json_response(status, body.to_string(), NO_STORE, None)
}

pub fn ok(body: Value) -> Response {
    json(200, body)
}

/// `ok` for anything serializable, the body its JSON.
pub fn ok_of<T: Serialize>(body: &T) -> ApiResult {
    Ok(ok(to_json(body)?))
}

/// A value as JSON; a failure (a map keyed by a non-string) is a 500.
pub fn to_json<T: Serialize>(value: &T) -> Result<Value, ApiError> {
    Ok(serde_json::to_value(value)?)
}

/// The one error response. A `rate_limited` error with a finite wait >= 0 also carries `Retry-After` in
/// whole seconds, rounded up (R192). No other error gains a header: R145's `invalid_code` stays byte for
/// byte and header for header what it was.
pub fn error_response(error: &ApiError) -> Response {
    let text = error.body_text();
    match retry_after_ms_of(error) {
        None => json_response(error.status(), text, NO_STORE, None),
        Some(wait) => {
            let seconds = (wait / 1000.0).ceil();
            json_response(
                error.status(),
                text,
                NO_STORE,
                Some(format!("{}", seconds as i64)),
            )
        }
    }
}

// Request

/// What every handler is handed (SURFACE §11.2).
///
/// - `caller`: set when the route declares `AuthLevel::User` or `Active`, or `ActiveOrGuest` with a session.
/// - `params`: the route path's `:name` segments.
/// - `query`: the first value of each search parameter.
/// - `body`: the parsed JSON body, `{}` for none; anything but an object is refused before a handler.
/// - `address`: the client's, hashed (§9.4, §9.8).
/// - `network`: the client's R190 network, for the sign-in provider alone (R1443).
pub struct Req {
    pub caller: Option<Caller>,
    pub params: IndexMap<String, String>,
    pub query: IndexMap<String, String>,
    pub body: Value,
    /// The body as it arrived, only for a request that says it is signed (R10222002).
    pub raw: String,
    pub address: String,
    pub network: ClientNetwork,
    pub headers: HeaderMap,
}

/// R1443: the caller's R190 network as a bare IP, for the sign-in provider. Never printed.
#[derive(Clone, Copy, Default)]
pub struct ClientNetwork(Option<IpAddr>);

impl ClientNetwork {
    pub fn of(address: &str) -> ClientNetwork {
        let network = rate_limit_address(address);
        let bare = network
            .strip_suffix(&format!("/{IPV6_RATE_LIMIT_PREFIX_BITS}"))
            .unwrap_or(&network);
        ClientNetwork(bare.parse().ok())
    }

    pub fn ip(self) -> Option<IpAddr> {
        self.0
    }
}

impl std::fmt::Debug for ClientNetwork {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::env::REDACTED)
    }
}

/// The signed-in caller of a `user` or `active` route (a device account's too, R10417001), or a bot token's (`via`) of a `Bot` route.
pub struct Caller {
    pub profile: Profile,
    pub user: AuthUser,
    pub via: Via,
    /// #9580: `GET /api/auth/me`'s reads, made in the caller lookup's own transaction, so a waiting
    /// player's poll is one. `None` on every other route. Boxed: by value it grows every handler's future.
    pub me: Option<Box<MeReads>>,
}

impl Caller {
    /// R7858005: a bot token's own rate-limit bucket.
    fn bot_key(&self) -> Option<String> {
        match &self.via {
            Via::Person | Via::Device => None,
            Via::Bot { token_id, .. } => Some(format!("bot:{token_id}")),
        }
    }
}

/// The caller of a `User` or `Active` route, which the router resolved; `Req` types it optional, so
/// this guard answers 401 "sign in first", as the router does.
pub fn caller_of(req: &Req) -> Result<&Caller, ApiError> {
    req.caller
        .as_ref()
        .ok_or_else(|| ApiError::new(ApiErrorCode::Unauthorized, "sign in first"))
}

/// The connection's facts the request does not carry, filled by `dispatch` from axum's `ConnectInfo`
/// (by hand in a test).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestContext {
    pub peer_address: Option<String>,
}

/// The address a request is keyed on when neither the forwarded chain nor the socket names one.
pub const UNKNOWN_CLIENT_ADDRESS: &str = "unknown";

/// A header's value as text, a repeated one's values joined as the Fetch API's `Headers.get` joins them.
fn header_text(headers: &HeaderMap, name: &str) -> Option<String> {
    let values: Vec<String> = headers
        .get_all(name)
        .iter()
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
        .collect();
    if values.is_empty() {
        None
    } else {
        Some(values.join(", "))
    }
}

/// Every `X-Forwarded-For` entry, split on commas and trimmed, empty ones dropped.
fn forwarded_entries(headers: &HeaderMap) -> Vec<String> {
    let Some(raw) = header_text(headers, "x-forwarded-for") else {
        return Vec::new();
    };
    raw.split(',')
        .map(|entry| entry.trim().to_string())
        .filter(|entry| !entry.is_empty())
        .collect()
}

/// SPEC §11 R190: the address a per-IP limit counts (§9.4 step 3, R157).
///
/// Behind a proxy it is `X-Forwarded-For`'s `entries[length - hops]`, the entry the deployment's own
/// proxies wrote: the caller wrote everything left of it, and reading that would let it pick a fresh
/// bucket per request. `CF-Connecting-IP` and `X-Real-IP` are never read: nothing here writes them, so
/// a caller can. With fewer entries than hops, or hops 0, it is the socket's peer address.
pub fn client_address(headers: &HeaderMap, peer_address: Option<&str>, trusted_proxy_hops: usize) -> String {
    let entries = forwarded_entries(headers);
    if trusted_proxy_hops >= 1
        && entries.len() >= trusted_proxy_hops
        && let Some(entry) = entries.get(entries.len() - trusted_proxy_hops)
    {
        return entry.clone();
    }
    let peer = peer_address.map(str::trim).unwrap_or("");
    if peer.is_empty() {
        UNKNOWN_CLIENT_ADDRESS.to_string()
    } else {
        peer.to_string()
    }
}

/// An IPv6 address as its eight 16-bit groups, or none. A trailing dotted IPv4 (`::ffff:192.0.2.1`) is
/// the last two groups.
fn ipv6_groups(address: &str) -> Option<[u16; 8]> {
    address.parse::<Ipv6Addr>().ok().map(|parsed| parsed.segments())
}

/// A dotted quad, each octet 0–255 without a leading zero.
fn is_ipv4(address: &str) -> bool {
    address.parse::<Ipv4Addr>().is_ok()
}

/// 1 or more ASCII digits.
fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Four dot-separated runs of digits, each at most three long (an octet).
fn is_dotted_quad_shape(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 4 && parts.iter().all(|part| part.len() <= 3 && is_digits(part))
}

fn bracketed_host(address: &str) -> Option<&str> {
    let rest = address.strip_prefix('[')?;
    let close = rest.find(']')?;
    let host = &rest[..close];
    if host.is_empty() {
        return None;
    }
    let after = &rest[close + 1..];
    if after.is_empty() {
        return Some(host);
    }
    let port = after.strip_prefix(':')?;
    if is_digits(port) { Some(host) } else { None }
}

/// The IPv4 address without its port, when it has one.
fn ipv4_without_port(address: &str) -> Option<&str> {
    let (host, port) = address.split_once(':')?;
    if is_dotted_quad_shape(host) && is_digits(port) {
        Some(host)
    } else {
        None
    }
}

/// SPEC §11 R190: the key a per-IP limit counts an address under, before it is hashed, with the
/// IPv6 prefix at `IPV6_RATE_LIMIT_PREFIX_BITS`.
pub fn rate_limit_address(raw: &str) -> String {
    rate_limit_address_with_prefix(raw, IPV6_RATE_LIMIT_PREFIX_BITS as i64)
}

/// SPEC §11 R190: the key a per-IP limit counts an address under, before it is hashed.
///
/// An IPv6 address is its first `prefix_bits` bits: a host holds at least a /64 and often a /56, so a
/// finer key would give one host many fresh buckets (§9.4 step 3, R157). An IPv4-mapped IPv6 address is
/// the IPv4 address. Brackets, a zone and an IPv4 port are dropped first; anything else is keyed as
/// written, lower-cased.
pub fn rate_limit_address_with_prefix(raw: &str, prefix_bits: i64) -> String {
    let lowered = raw.trim().to_lowercase();
    let mut address: &str = &lowered;
    if let Some(host) = bracketed_host(address) {
        address = host;
    }
    if let Some(host) = ipv4_without_port(address) {
        address = host;
    }
    let address = match address.find('%') {
        Some(at) => &address[..at],
        None => address,
    };
    if is_ipv4(address) {
        return address.to_string();
    }

    let Some(groups) = ipv6_groups(address) else {
        return raw.trim().to_lowercase();
    };
    let mapped = groups[..5].iter().all(|group| *group == 0) && groups[5] == 0xffff;
    if mapped {
        let high = groups[6];
        let low = groups[7];
        return format!("{}.{}.{}.{}", high >> 8, high & 0xff, low >> 8, low & 0xff);
    }
    let bits = prefix_bits.clamp(0, 128);
    let masked: Vec<String> = groups
        .iter()
        .enumerate()
        .map(|(index, group)| {
            let keep = (bits - index as i64 * 16).clamp(0, 16);
            let value = if keep == 0 {
                0
            } else {
                u32::from(*group) & ((0xffff_u32 << (16 - keep)) & 0xffff)
            };
            format!("{value:x}")
        })
        .collect();
    format!("{}/{}", masked.join(":"), bits)
}

/// The token of an `Authorization: Bearer <token>` header (the scheme in any case).
pub fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let raw = header_text(headers, "authorization")?;
    let trimmed = raw.trim();
    let scheme = trimmed.get(..6)?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let rest = &trimmed[6..];
    let token = rest.trim_start();
    if token.len() == rest.len() || token.is_empty() {
        return None;
    }
    Some(token.to_string())
}

/// A body past `API_MAX_BODY_BYTES`, refused before any JSON parsing.
fn body_too_large() -> ApiError {
    bad_request("the request body is too large")
}

/// How big a parsed body is, the one measure the routes' own caps use (`PLAYER_STATS_BYTES_MAX` for the
/// account's statistics, `CLIENT_ERROR_BODY_MAX_BYTES` for a client report): the bytes of its compact
/// JSON text, UTF-8, as re-serialized from the `Value`. Not the bytes that arrived (whitespace in the
/// source never counts; `API_MAX_BODY_BYTES` already bounds those) and not UTF-16 units: a character
/// outside ASCII costs two to four.
pub(crate) fn parsed_body_bytes(body: &Value) -> usize {
    body.to_string().len()
}

/// The body as text, refused past `API_MAX_BODY_BYTES`: a declared `content-length` over the cap
/// without reading, else the moment the read passes the cap, so a huge body is never buffered whole.
async fn read_body_text(headers: &HeaderMap, body: Body) -> Result<String, ApiError> {
    let cap = API_MAX_BODY_BYTES;
    if let Some(declared) = header_text(headers, "content-length")
        && let Ok(length) = declared.trim().parse::<f64>()
        && length > cap as f64
    {
        return Err(body_too_large());
    }
    let bytes = axum::body::to_bytes(body, cap)
        .await
        .map_err(|_| body_too_large())?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    })
}

/// RFC 8058's one-click unsubscribe, posted by a mail client to the email's `List-Unsubscribe` address
/// (`POST /api/daily/unsubscribe`), form-encoded or, as §3.1 asks, `multipart/form-data` with one part
/// `List-Unsubscribe` holding `One-Click`: read as an empty body, its token riding the query. Any other
/// form body is still refused as not JSON.
fn is_one_click_unsubscribe(headers: &HeaderMap, text: &str) -> bool {
    let content_type = headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if content_type.starts_with("application/x-www-form-urlencoded") {
        return text.trim() == "List-Unsubscribe=One-Click";
    }
    content_type.starts_with("multipart/form-data")
        && text.contains("name=\"List-Unsubscribe\"")
        && text.lines().any(|line| line.trim() == "One-Click")
}

fn contains_nul(value: &Value) -> bool {
    match value {
        Value::String(s) => s.contains('\0'),
        Value::Array(items) => items.iter().any(contains_nul),
        Value::Object(map) => map.iter().any(|(k, v)| k.contains('\0') || contains_nul(v)),
        _ => false,
    }
}

/// The body, and its text when the request is signed.
async fn read_body(method: &Method, headers: &HeaderMap, body: Body) -> Result<(Value, String), ApiError> {
    let empty = || Ok((Value::Object(Map::new()), String::new()));
    if *method == Method::GET || *method == Method::HEAD {
        return empty();
    }
    let text = read_body_text(headers, body).await?;
    if text.trim().is_empty() || is_one_click_unsubscribe(headers, &text) {
        return empty();
    }
    let parsed: Value =
        serde_json::from_str(&text).map_err(|_| bad_request("the request body must be JSON"))?;
    if !parsed.is_object() {
        return Err(bad_request("the request body must be a JSON object"));
    }
    if contains_nul(&parsed) {
        return Err(bad_request("a request value may not contain a NUL character"));
    }
    let raw = if headers.contains_key("webhook-signature") {
        text
    } else {
        String::new()
    };
    Ok((parsed, raw))
}

// Small typed readers, so no handler repeats a `match` on the value's type.

/// A query parameter, trimmed, when present and not empty after trimming.
pub(crate) fn query_trimmed(req: &Req, name: &str) -> Option<String> {
    req.query
        .get(name)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// A query parameter holding a whole number: absent answers `Ok(None)`; a present value (even an
/// empty one) is trimmed, then parsed (`parse_msg` on failure) and range-checked (`range_msg`
/// outside). The messages are the caller's own, kept byte-identical, and the caller applies its
/// own default to the `None`.
pub(crate) fn query_number<T: FromStr + PartialOrd>(
    req: &Req,
    name: &str,
    min: T,
    max: T,
    parse_msg: &str,
    range_msg: &str,
) -> Result<Option<T>, ApiError> {
    let Some(text) = req.query.get(name) else {
        return Ok(None);
    };
    let value: T = text.trim().parse().map_err(|_| bad_request(parse_msg))?;
    if value < min || value > max {
        return Err(bad_request(range_msg));
    }
    Ok(Some(value))
}

/// Like [`query_number`], but a blank value is no value: absent, empty and whitespace-only all answer
/// `Ok(None)`, so a form's empty box means no bound. Anything else is trimmed, parsed (`parse_msg`) and
/// range-checked (`range_msg`) as `query_number` does. A caller that wants a blank value refused with a
/// 400 uses `query_number`.
pub(crate) fn query_number_or_empty<T: FromStr + PartialOrd>(
    req: &Req,
    name: &str,
    min: T,
    max: T,
    parse_msg: &str,
    range_msg: &str,
) -> Result<Option<T>, ApiError> {
    match req.query.get(name) {
        Some(text) if text.trim().is_empty() => Ok(None),
        _ => query_number(req, name, min, max, parse_msg, range_msg),
    }
}

pub fn str(body: &Value, key: &str) -> Result<String, ApiError> {
    match body.get(key) {
        Some(Value::String(value)) if !value.is_empty() => Ok(value.clone()),
        _ => Err(bad_request(format!("\"{key}\" must be a string"))),
    }
}

pub fn optional_str(body: &Value, key: &str) -> Result<Option<String>, ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(bad_request(format!("\"{key}\" must be a string"))),
    }
}

pub fn bool(body: &Value, key: &str) -> Result<bool, ApiError> {
    match body.get(key) {
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(bad_request(format!("\"{key}\" must be a boolean"))),
    }
}

/// A JSON number that is a whole, non-negative safe integer (at most 2^53 − 1).
pub(crate) fn whole_number(value: &Value) -> Option<u64> {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
    let number = value.as_f64()?;
    if number.fract() != 0.0 || !(0.0..=MAX_SAFE_INTEGER).contains(&number) {
        return None;
    }
    Some(number as u64)
}

fn strings_of(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|entry| entry.as_str().map(str::to_string))
        .collect()
}

pub fn string_list(body: &Value, key: &str) -> Result<Vec<String>, ApiError> {
    body.get(key)
        .and_then(strings_of)
        .ok_or_else(|| bad_request(format!("\"{key}\" must be an array of strings")))
}

// Routes

/// What a handler returns: its response, or the error `dispatch` answers with. Each handler is
/// `pub async fn <name>(app: &Arc<App>, req: Req) -> ApiResult`, boxed by `app.rs`'s `h!` into `ROUTES`
/// as `(method, path, AuthLevel, handler)`.
pub type ApiResult = Result<Response, ApiError>;

/// What a route requires of its caller.
///
/// - `None`: open (the catalog, the public statistics).
/// - `User`: a valid access token and a profile, whatever its status: the sign-up screen (§9.4).
/// - `Active`: also `profiles.status == active`, which gives a pending account a 403 from
///   collection, decks and queue (§9.4, BUILD M6-T1).
/// - `ActiveOrGuest`: `Active` for a request with a session, and a guest (no caller) for one with no
///   credential at all (R8356004).
/// - `Bot(scope)`: a live bot token holding `scope`, of an active account (§9.14, R7858002). Only these
///   take a token; the others answer one 403 `bot_forbidden`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AuthLevel {
    None,
    User,
    Active,
    ActiveOrGuest,
    Bot(BotScope),
}

/// Percent-decodes a URI component; None for a `%` without two hex digits after it, or for non-UTF-8.
fn decode_uri_component(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let high = (*bytes.get(at + 1)? as char).to_digit(16)?;
            let low = (*bytes.get(at + 2)? as char).to_digit(16)?;
            out.push((high * 16 + low) as u8);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A path segment decoded, or as it came when it is not valid percent-encoding (`%E0`, `%ZZ`, a lone
/// `%`): then it names nothing, and each handler refuses it in its own words (a deck id that is not a
/// UUID is a 400, an unknown series a 404).
fn decode_segment(raw: &str) -> String {
    decode_uri_component(raw).unwrap_or_else(|| raw.to_string())
}

/// The pattern's parameters taken from `path`, or None when it is not this route. SPEC §11 R5160000: a
/// parameter whose decoded text holds a NUL (U+0000) names nothing, so the pattern does not match and
/// the request ends in the router's 404, never in a store that refuses the NUL as a 500.
fn match_path(pattern: &str, path: &str) -> Option<IndexMap<String, String>> {
    let want: Vec<&str> = pattern.split('/').collect();
    let got: Vec<&str> = path.split('/').collect();
    if want.len() != got.len() {
        return None;
    }
    let mut params = IndexMap::new();
    for (segment, actual) in want.iter().zip(got.iter()) {
        if let Some(name) = segment.strip_prefix(':') {
            if actual.is_empty() {
                return None;
            }
            let decoded = decode_segment(actual);
            if decoded.contains('\0') {
                return None;
            }
            params.insert(name.to_string(), decoded);
            continue;
        }
        if segment != actual {
            return None;
        }
    }
    Some(params)
}

/// `application/x-www-form-urlencoded` decoding of one name or value: `+` is a space, `%XX` a byte (a
/// `%` without two hex digits after it stays), then UTF-8 with replacement.
fn decode_form_component(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'+' {
            out.push(b' ');
            at += 1;
            continue;
        }
        if byte == b'%' {
            let high = bytes.get(at + 1).and_then(|b| (*b as char).to_digit(16));
            let low = bytes.get(at + 2).and_then(|b| (*b as char).to_digit(16));
            if let (Some(high), Some(low)) = (high, low) {
                out.push((high * 16 + low) as u8);
                at += 3;
                continue;
            }
        }
        out.push(byte);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// URL search parameters, the first value of each name. A NUL (U+0000) in any name or value is a 400.
fn parse_query(query: &str) -> Result<IndexMap<String, String>, ApiError> {
    let mut out = IndexMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let name = decode_form_component(name);
        let value = decode_form_component(value);
        if name.contains('\0') || value.contains('\0') {
            return Err(bad_request("a query parameter may not contain a NUL character"));
        }
        if !out.contains_key(&name) {
            out.insert(name, value);
        }
    }
    Ok(out)
}

/// Resolves the caller. A token that does not verify is 401; a verified user with no profile row gets
/// one created lazily as `pending` (§9.4: the account exists the moment auth says so). SPEC §11
/// R2478000: a user `known_profiles` knows whose budget is spent is refused with R192's 429 before the
/// store is read (`path` names it in the log line); every profile resolved is remembered. #9580: for
/// `GET /api/auth/me`'s `path` it also reads what that route answers with (`Caller::me`). R9574000: the
/// caller comes with its hold on its queue ticket, opened before the store is read, for `run_route` to
/// keep until the request is answered.
pub async fn resolve_caller<'a>(
    app: &'a App,
    headers: &HeaderMap,
    path: &str,
) -> Result<(Caller, PresenceHold<'a>), ApiError> {
    let Some(token) = bearer_token(headers) else {
        return Err(ApiError::new(ApiErrorCode::Unauthorized, "sign in first"));
    };
    let user = match app.auth.verify(&token).await {
        Ok(user) => user,
        // R9324000: a 401 would sign the player out.
        Err(AuthError::Unavailable(message)) => {
            return Err(ApiError::new(ApiErrorCode::Unavailable, message));
        }
        Err(_) => return Err(ApiError::new(ApiErrorCode::Unauthorized, "sign in first")),
    };

    let now = now_ms();
    if let Some((key, wait)) = spent_account(app, &user.user_id, now) {
        return Err(refuse_rate_limited(app, path, &key, now, wait));
    }

    // R9574000: under the profile id, which is the user id until the store has answered otherwise.
    let known = app.known_profiles.get(&user.user_id);
    let hold = app.queue_presence.hold(known.as_deref().unwrap_or(&user.user_id));

    // The user id is the profile id (`pg::profiles_get_by_user_id`), so the lookup is stamped once.
    let mut tx = app.db.begin(Some(&user.user_id)).await?;
    let profile = match tx.profiles_get_by_user_id(&user.user_id).await? {
        Some(existing) => existing,
        None => {
            tx.profiles_create(&ProfileCreateInput {
                user_id: user.user_id.clone(),
                email: user.email.clone().unwrap_or_default(),
                rating: RATING_START,
                at: now_ms(),
            })
            .await?
        }
    };
    let me = if path == ME_PATH {
        Some(Box::new(tx.me_reads(&profile.id).await?))
    } else {
        None
    };
    tx.commit().await?;
    app.known_profiles.remember(&user.user_id, &profile.id);
    let caller = Caller {
        profile,
        user,
        via: Via::Person,
        me,
    };
    Ok((caller, hold))
}

/// SPEC §11 R4677000: the profile of an open route's signed-in caller, for a route whose answer depends
/// on who asks (`/stats`' patches, which a dev account reads further back). `None` with no token, a
/// token that does not verify or no profile yet: the route serves them as anyone, stays open and creates
/// nothing. A profile found counts as presence, as every signed-in request's does (R897000, R3210000).
pub async fn open_route_profile(app: &App, headers: &HeaderMap) -> Result<Option<Profile>, ApiError> {
    let Some(token) = bearer_token(headers) else {
        return Ok(None);
    };
    let Ok(user) = app.auth.verify(&token).await else {
        return Ok(None);
    };
    let mut tx = app.db.begin(Some(&user.user_id)).await?;
    let profile = tx.profiles_get_by_user_id(&user.user_id).await?;
    tx.commit().await?;
    if let Some(profile) = &profile {
        app.queue_presence.touch(&profile.id, now_ms());
        crate::social::presence::touch_on_request(app, profile).await;
    }
    Ok(profile)
}

/// §9.4: the gate. Public so a non-HTTP caller (the WebSocket upgrade) uses the same rule.
pub fn assert_active(profile: &Profile) -> Result<(), ApiError> {
    if matches!(profile.status, ProfileStatus::Banned) {
        return Err(ApiError::new(
            ApiErrorCode::AccountBanned,
            "this account is banned",
        ));
    }
    if matches!(profile.status, ProfileStatus::Pending) {
        return Err(ApiError::new(
            ApiErrorCode::AccountPending,
            "finish signing up to activate this account",
        ));
    }
    Ok(())
}

// §9.8's per-account rate limit

/// §9.8, R109: the bucket a request is counted in. Never one shared counter — see `dispatch`.
pub fn account_key(profile_id: &str) -> String {
    format!("account:{profile_id}")
}

/// The bucket of a request naming no account (an `AuthLevel::None` route, or a token that did not
/// verify), prefixed apart from `account_key` so an IP hash can never land in a profile's bucket.
pub fn address_key(ip_hash: &str) -> String {
    format!("address:{ip_hash}")
}

/// SPEC §11 R2478000: the profile id each verified auth user last resolved to, so a request from an
/// account whose R109 budget is spent is refused before the store is read. It only refuses early: every
/// request it lets by still reads its profile. One per `App`, for the limiter's reason.
pub struct KnownProfiles {
    max: usize,
    ids: Mutex<IndexMap<String, String>>,
}

impl KnownProfiles {
    /// At most `max` users, and at least one.
    pub fn new(max: usize) -> KnownProfiles {
        KnownProfiles {
            max: max.max(1),
            ids: Mutex::new(IndexMap::new()),
        }
    }

    /// The profile id `user_id` last resolved to, while held.
    pub fn get(&self, user_id: &str) -> Option<String> {
        lock(&self.ids).get(user_id).cloned()
    }

    /// A new user past the bound drops the one remembered longest ago.
    pub fn remember(&self, user_id: &str, profile_id: &str) {
        let mut ids = lock(&self.ids);
        if let Some(held) = ids.get_mut(user_id) {
            if held.as_str() != profile_id {
                *held = profile_id.to_string();
            }
            return;
        }
        while ids.len() >= self.max {
            ids.shift_remove_index(0);
        }
        ids.insert(user_id.to_string(), profile_id.to_string());
    }

    /// How many users are held, for a test of the bound.
    pub fn size(&self) -> usize {
        lock(&self.ids).len()
    }
}

impl Default for KnownProfiles {
    fn default() -> KnownProfiles {
        KnownProfiles::new(KNOWN_PROFILES_MAX)
    }
}

/// The method column of a socket upgrade's run in `RouteHealth`: none of the four is an HTTP method.
pub const SOCKET_METHOD: &str = "WS";

/// Each route's run of internal errors, so a route answering "something went wrong" to every request
/// (opening packs after a bad migration, say) does more than log `handler.threw`: after at least
/// `ROUTE_FAILING_ALERT_COUNT` in a row over at least `ROUTE_FAILING_ALERT_MS`, this raises one alert,
/// `api.route.failing`. Any other answer, a 4xx included, ends the run, logging `api.route.recovered`
/// after an alert. The four socket upgrades report here too, under `SOCKET_METHOD`.
///
/// Keyed on `(method, pattern)`, never the path, so ids cannot grow the map and a healthy `GET` cannot
/// hide a failing `PUT`; a run's end drops its entry, so the map holds the routes failing now, at most
/// `ROUTES` and the sockets. The alert's data holds no id and no address: it reaches only the email, and
/// the issue it opens is public (`log_alert`). One per `App`, for the limiter's reason.
#[derive(Default)]
pub struct RouteHealth {
    runs: Mutex<IndexMap<(&'static str, &'static str), FailureRun>>,
}

impl RouteHealth {
    /// One internal error from `pattern`, answered or refused to a socket; `message` is what the alert
    /// says when this one completes the run.
    pub fn threw(&self, method: &'static str, pattern: &'static str, message: &str) {
        let completed = lock(&self.runs).entry((method, pattern)).or_default().failed(
            now_ms(),
            ROUTE_FAILING_ALERT_COUNT,
            ROUTE_FAILING_ALERT_MS,
        );
        if let Some((failures, failing_for_ms)) = completed {
            log_alert(
                "api.route.failing",
                json!({
                    "method": method,
                    "pattern": pattern,
                    "failures": failures,
                    "failingForMs": failing_for_ms,
                    "message": message,
                }),
            );
        }
    }

    /// One answer from `pattern` that is not an internal error: it ends the run, and logs the recovery
    /// if the run had alerted.
    pub fn answered(&self, method: &'static str, pattern: &'static str) {
        let ended = lock(&self.runs).swap_remove(&(method, pattern));
        if let Some((failures, failed_for_ms)) = ended.and_then(|mut run| run.ok(now_ms())) {
            log_info(
                "api.route.recovered",
                json!({
                    "method": method,
                    "pattern": pattern,
                    "failures": failures,
                    "failedForMs": failed_for_ms,
                }),
            );
        }
    }

    /// How many routes are in a run of internal errors now, for a test of the bound.
    pub fn failing_routes(&self) -> usize {
        lock(&self.runs).len()
    }
}

/// SPEC §11 R2478000: the R109 key of the account `user_id` was last resolved to, and its R192
/// wait, when `known_profiles` knows it and its budget is spent; `None` otherwise. Only looked at,
/// never counted: what the map lets by is counted against the profile the store answers (R157).
pub(crate) fn spent_account(app: &App, user_id: &str, now: i64) -> Option<(String, i64)> {
    let key = account_key(&app.known_profiles.get(user_id)?);
    let wait = app.limiter.retry_after_ms(&key, now);
    (wait > 0).then_some((key, wait))
}

/// SPEC §11 R2478000: the profile behind a socket upgrade whose token verified, the upgrade counted as
/// one request against its account's R109 budget, as `run_route` counts. A known account whose budget
/// is spent is refused before the store is read; a socket never creates a profile (`Ok(None)`). A
/// refusal is R192's `rate_limited`, logged and counted as the router's are (R1717000).
pub async fn upgrade_profile(app: &App, user: &AuthUser, path: &str) -> Result<Option<Profile>, ApiError> {
    let now = now_ms();
    if let Some((key, wait)) = spent_account(app, &user.user_id, now) {
        return Err(refuse_rate_limited(app, path, &key, now, wait));
    }
    // The lookup is stamped once, as in `resolve_caller`.
    let mut tx = app.db.begin(Some(&user.user_id)).await?;
    let profile = tx.profiles_get_by_user_id(&user.user_id).await?;
    tx.commit().await?;
    let Some(profile) = profile else {
        return Ok(None);
    };
    app.known_profiles.remember(&user.user_id, &profile.id);
    count_upgrade(app, &profile.id, path)?;
    Ok(Some(profile))
}

/// R2478000: one socket upgrade against `profile_id`'s R109 budget.
pub(crate) fn count_upgrade(app: &App, profile_id: &str, path: &str) -> Result<(), ApiError> {
    let key = account_key(profile_id);
    let now = now_ms();
    if app.limiter.allow(&key, now) {
        return Ok(());
    }
    let wait = app.limiter.retry_after_ms(&key, now);
    Err(refuse_rate_limited(app, path, &key, now, wait))
}

/// R1717000: one key's refused requests inside `API_REJECTION_ALERT_WINDOW_MS`, at most
/// `API_REJECTION_ALERT_THRESHOLD + 1` of them, and when it last raised `api.rejections.unusual`.
#[derive(Default)]
struct Refusals {
    times: VecDeque<i64>,
    alerted_at: Option<i64>,
}

#[derive(Default)]
struct RateLimiterState {
    hits: IndexMap<String, VecDeque<i64>>,
    swept_at: i64,
    refusals: IndexMap<String, Refusals>,
    refusals_swept_at: i64,
}

/// §9.8: "per-account rate limit at the API", R109: 300 requests per minute per account. One sliding
/// window per key, shaped as the actor's per-seat `flood_exceeded` (`actor/match_actor.rs`), so §9.8's
/// two halves are one mechanism. A request over the limit is not recorded, so a caller who keeps
/// hammering cannot pin its counter open; refusals are counted apart (R1717000). It also holds the
/// router's R190 signal. One per `App`, so one test's flood cannot leak into the next.
pub struct RateLimiter {
    limit: usize,
    window_ms: i64,
    state: Mutex<RateLimiterState>,
    fewest_forwarded: Mutex<Option<usize>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl RateLimiter {
    pub fn new(limit: usize, window_ms: i64) -> RateLimiter {
        RateLimiter {
            limit,
            window_ms,
            state: Mutex::new(RateLimiterState::default()),
            fewest_forwarded: Mutex::new(None),
        }
    }

    /// True while this key is inside its allowance.
    pub fn allow(&self, key: &str, now: i64) -> bool {
        let window = self.window_ms;
        let mut state = lock(&self.state);
        if now - state.swept_at >= window {
            state.swept_at = now;
            state
                .hits
                .retain(|_, times| times.back().copied().unwrap_or(0) > now - window);
        }

        let times = state.hits.entry(key.to_string()).or_default();
        while times.front().is_some_and(|at| *at <= now - window) {
            times.pop_front();
        }
        if times.len() >= self.limit {
            return false;
        }
        times.push_back(now);
        true
    }

    /// Takes back the hit `allow` counted for `key` at `at`, if the window still holds it (R1443).
    pub fn give_back(&self, key: &str, at: i64) {
        let mut state = lock(&self.state);
        let Some(times) = state.hits.get_mut(key) else {
            return;
        };
        if let Some(index) = times.iter().rposition(|hit| *hit == at) {
            times.remove(index);
        }
        if times.is_empty() {
            state.hits.swap_remove(key);
        }
    }

    /// R192: how long until this key has room again: 0 while it has room, else until the oldest
    /// counted hit leaves the window (`oldest_counted_hit + window_ms - now`).
    pub fn retry_after_ms(&self, key: &str, now: i64) -> i64 {
        let window = self.window_ms;
        let state = lock(&self.state);
        let counted: Vec<i64> = state
            .hits
            .get(key)
            .map(|times| times.iter().copied().filter(|at| *at > now - window).collect())
            .unwrap_or_default();
        if counted.len() < self.limit {
            return 0;
        }
        let oldest = counted.first().copied().unwrap_or(now);
        (oldest + window - now).max(0)
    }

    /// How many keys are tracked, for a test of idle ones dropped.
    pub fn size(&self) -> usize {
        lock(&self.state).hits.len()
    }

    /// R7887000: forgets every key's hits and refusals, answering how many keys held either.
    pub fn clear(&self) -> usize {
        let mut state = lock(&self.state);
        let mut keys: Vec<&String> = state.hits.keys().chain(state.refusals.keys()).collect();
        keys.sort_unstable();
        keys.dedup();
        let cleared = keys.len();
        state.hits.clear();
        state.refusals.clear();
        cleared
    }

    /// R1717000: counts one refused request against `key`, answering the count when it raises
    /// `api.rejections.unusual`: once the window holds more than `API_REJECTION_ALERT_THRESHOLD`
    /// refusals, then not until a whole `API_REJECTION_ALERT_WINDOW_MS` after its last alert. Each key's
    /// record is capped and swept once a window, so a flood holds bounded state.
    pub fn note_rejection(&self, key: &str, now: i64) -> Option<usize> {
        let window = API_REJECTION_ALERT_WINDOW_MS;
        let mut state = lock(&self.state);
        if now - state.refusals_swept_at >= window {
            state.refusals_swept_at = now;
            state
                .refusals
                .retain(|_, refusals| refusals.times.back().is_some_and(|at| *at > now - window));
        }

        let refusals = state.refusals.entry(key.to_string()).or_default();
        while refusals.times.front().is_some_and(|at| *at <= now - window) {
            refusals.times.pop_front();
        }
        refusals.times.push_back(now);
        if refusals.times.len() > API_REJECTION_ALERT_THRESHOLD + 1 {
            refusals.times.pop_front();
        }
        let quiet = refusals.alerted_at.is_none_or(|at| at <= now - window);
        if refusals.times.len() > API_REJECTION_ALERT_THRESHOLD && quiet {
            refusals.alerted_at = Some(now);
            Some(refusals.times.len())
        } else {
            None
        }
    }

    /// How many keys hold refusals, for a test of quiet ones dropped.
    pub fn rejected_keys(&self) -> usize {
        lock(&self.state).refusals.len()
    }

    /// R190: records a request's (capped) forwarded-entry count; true when it is fewer than any before,
    /// which is when the operator's line is logged.
    fn note_forwarded(&self, capped: usize) -> bool {
        let mut fewest = lock(&self.fewest_forwarded);
        match *fewest {
            Some(seen) if capped >= seen => false,
            _ => {
                *fewest = Some(capped);
                true
            }
        }
    }
}

pub fn create_rate_limiter(limit: usize, window_ms: i64) -> RateLimiter {
    RateLimiter::new(limit, window_ms)
}

/// The router: `routes` (`app.rs`'s `ROUTES`) tried in order, behind the CORS layer, which answers
/// preflights first.
///
/// §9.8's per-account limit is `app.limiter`, keyed (SPEC §11 R157) on `profiles.id` (§9.4), not the
/// auth user or token a caller can hold several of, since one shared counter lets one caller spend
/// everybody's budget (R137); a request naming no account (R109) counts against its IP hash.
///
/// R190's operator signal: a line each time a request carries fewer `X-Forwarded-For` entries than any
/// before. A caller can add entries but never remove the proxies', so the fewest is the hops they add,
/// and `TRUSTED_PROXY_HOPS` must not be more (docs/architecture.md §10). No address is logged.
pub async fn dispatch(app: &Arc<App>, routes: &[Route], request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let path = parts.uri.path().to_string();
    let context = parts
        .extensions
        .get::<RequestContext>()
        .cloned()
        .or_else(|| {
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|info| RequestContext {
                    peer_address: Some(info.0.ip().to_string()),
                })
        })
        .unwrap_or_default();
    let trusted_proxy_hops = app.env.trusted_proxy_hops;
    // R9576000: a server answering requests is no time to generate puzzles.
    app.puzzles.requests.note(now_ms());

    if parts.headers.contains_key("x-forwarded-for") {
        let entries = forwarded_entries(&parts.headers).len();
        let capped = entries.min(MAX_TRUSTED_PROXY_HOPS + 1);
        if app.limiter.note_forwarded(capped) {
            log_info(
                "api.forwarded_for",
                json!({ "fewestEntries": entries, "trustedProxyHops": trusted_proxy_hops }),
            );
        }
    }

    let mut path_matched = false;
    let mut body = Some(body);
    for (method, pattern, auth, handler) in routes {
        let Some(params) = match_path(pattern, &path) else {
            continue;
        };
        path_matched = true;
        if *method != parts.method.as_str() {
            continue;
        }
        let body = body.take().unwrap_or_else(Body::empty);
        let outcome = run_route(
            app,
            *auth,
            *handler,
            pattern,
            params,
            &parts,
            body,
            &context,
            trusted_proxy_hops,
            &path,
        )
        .await;
        return match outcome {
            Ok(response) => {
                app.route_health.answered(method, pattern);
                response
            }
            Err(error) if error.code == ApiErrorCode::Internal => {
                log_warn("handler.threw", json!({ "path": path, "message": error.message }));
                app.route_health.threw(method, pattern, &error.message);
                error_response(&ApiError::internal("something went wrong"))
            }
            Err(error) => {
                app.route_health.answered(method, pattern);
                error_response(&error)
            }
        };
    }

    if path_matched {
        return error_response(&ApiError::new(
            ApiErrorCode::NotFound,
            "method not allowed for this path",
        ));
    }
    error_response(&ApiError::new(ApiErrorCode::NotFound, "no such endpoint"))
}

/// One matched route, from the address hash to the handler.
#[expect(
    clippy::too_many_arguments,
    reason = "the request's parts as the router splits them"
)]
async fn run_route(
    app: &Arc<App>,
    auth: AuthLevel,
    handler: Handler,
    pattern: &str,
    params: IndexMap<String, String>,
    parts: &axum::http::request::Parts,
    body: Body,
    context: &RequestContext,
    trusted_proxy_hops: usize,
    path: &str,
) -> ApiResult {
    // §9.4, §9.8: the client address is kept hashed, read once as R190 says (R1443 sends its network).
    let hashes = crate::api::crypto::hashes_for_pepper(&app.env.code_pepper);
    let client = client_address(
        &parts.headers,
        context.peer_address.as_deref(),
        trusted_proxy_hops,
    );
    let network = rate_limit_address(&client);
    let address = hashes.ip(&network);

    // An address whose own budget is spent is refused BEFORE its token is resolved: resolving a bad
    // token can cost a round trip to the auth provider, and a flood of bad tokens fills this bucket.
    // Only looked at, not counted: a request naming an account counts against it (R157).
    if auth != AuthLevel::None {
        let key = address_key(&address);
        let now = now_ms();
        let wait = app.limiter.retry_after_ms(&key, now);
        if wait > 0 {
            return Err(refuse_rate_limited(app, path, &key, now, wait));
        }
    }

    // Resolved before the account's limit because only auth knows a request's account, R109's key. A
    // refusal is held, not returned, so a flood of bad tokens is still counted, against its address.
    let mut caller: Option<Caller> = None;
    let mut auth_error: Option<ApiError> = None;
    // R9574000: a person's request keeps their queue ticket until this function has their answer.
    let mut hold: Option<PresenceHold> = None;
    // R8356004: a guest sends no `Authorization` at all; a bot token is refused below, any other is resolved.
    let guest = auth == AuthLevel::ActiveOrGuest && !parts.headers.contains_key("authorization");
    let listed = is_listed(parts.method.as_str(), pattern);
    if auth != AuthLevel::None && !guest {
        let resolved = match (device_key_of(app, &parts.headers), auth) {
            // R10417001: refused before any lookup, as R7858002 refuses a bot token.
            (Some(_), _) if !listed => Err(device_forbidden()),
            (Some(key), _) => resolve_device(app, &key, path).await.map(|(caller, held)| {
                hold = Some(held);
                caller
            }),
            (None, AuthLevel::Bot(_)) => crate::bot_api::resolve_bot(app, &parts.headers, &address).await,
            // R7858002: refused before any lookup, so a person's route tells nothing about a token.
            _ if crate::bot_api::bot_token_of(&parts.headers).is_some() => Err(bot_forbidden(
                "this route takes a person's session, not a bot token",
            )),
            _ => resolve_caller(app, &parts.headers, path)
                .await
                .map(|(caller, held)| {
                    hold = Some(held);
                    caller
                }),
        };
        match resolved {
            Ok(resolved) => caller = Some(resolved),
            Err(error) if error.code == ApiErrorCode::Internal => return Err(error),
            // R2478000: a known account whose budget is spent, refused before its profile was read;
            // already logged and counted.
            Err(error) if error.code == ApiErrorCode::RateLimited => return Err(error),
            Err(error) => auth_error = Some(error),
        }
    }

    // §9.8 (R109): checked before the body is read and before §9.4's gate, so a flood costs the least
    // work this router can manage.
    let key = match &caller {
        None => address_key(&address),
        Some(resolved) => account_key(&resolved.profile.id),
    };
    let now = now_ms();
    // R7858005: a token's own allowance, counted with its account's.
    if let Some(resolved) = &caller
        && let Some(bot_key) = resolved.bot_key()
    {
        count_bot_budgets(app, path, resolved, &bot_key, &key, now)?;
    }
    if !app.limiter.allow(&key, now) {
        // R192: the refusal says how long until the oldest counted request leaves the window.
        let wait = app.limiter.retry_after_ms(&key, now);
        end_unheard(hold);
        return Err(refuse_rate_limited(app, path, &key, now, wait));
    }

    if let Some(error) = auth_error {
        return Err(error);
    }
    if matches!(
        auth,
        AuthLevel::Active | AuthLevel::ActiveOrGuest | AuthLevel::Bot(_)
    ) && let Some(resolved) = &caller
        && !passes_pending(app.env.guest_play, listed, resolved.profile.status)
        && let Err(refused) = assert_active(&resolved.profile)
    {
        end_unheard(hold);
        return Err(refused);
    }
    if let (
        AuthLevel::Bot(scope),
        Some(Caller {
            via: Via::Bot { scopes, .. },
            ..
        }),
    ) = (auth, &caller)
        && !scopes.contains(&scope)
    {
        note_bot_refusal(app, caller.as_ref(), now);
        return Err(bot_forbidden(format!(
            "this token lacks the {} scope",
            scope.as_str()
        )));
    }

    // SPEC §11 R897000: every signed-in request passing auth and the gate refreshes its caller's queue
    // presence (a queued client already polls `GET /api/auth/me`); R3210000: for an active account,
    // also its friends' presence (B47), at most once a `PRESENCE_TOUCH_EVERY_MS`. Never for a request
    // refused above.
    // §9.14: a bot's polling never shows its owner online.
    if let Some(resolved) = caller
        .as_ref()
        .filter(|resolved| !matches!(resolved.via, Via::Bot { .. }))
    {
        app.queue_presence.touch(&resolved.profile.id, now_ms());
        // R10639000: the network a visitor's place in a game counts against. An active account is forgotten here, for
        // a request answered as it was activated may have named it a visitor again.
        if app.env.guest_play {
            if is_visitor(&resolved.profile) {
                app.seats.hear_visitor(&resolved.profile.id, &address, now_ms());
            } else {
                app.seats.forget_visitor(&resolved.profile.id);
            }
        }
        crate::social::presence::touch_on_request(app, &resolved.profile).await;
    }

    // R10638001: a bot token's too, whose games count as any player's.
    if let Some(resolved) = &caller {
        app.networks
            .hear(&resolved.profile.id, &network, &address, now_ms());
    }

    let (body, raw) = read_body(&parts.method, &parts.headers, body).await?;
    let req = Req {
        caller,
        params,
        query: parse_query(parts.uri.query().unwrap_or(""))?,
        body,
        raw,
        address,
        network: ClientNetwork::of(&client),
        headers: parts.headers.clone(),
    };
    match req.caller.as_ref().map(|caller| caller.via.clone()) {
        Some(Via::Bot { token_id, .. }) => crate::bot_api::acting_as(token_id, handler(app, req)).await,
        _ => handler(app, req).await,
    }
}

/// R897000, R9574000: a refused request keeps no queue ticket, so its hold ends without a touch.
fn end_unheard(hold: Option<PresenceHold>) {
    if let Some(hold) = hold {
        hold.end_unheard();
    }
}

/// R7858005: a token's request or upgrade against its own budget, then its account's (`account`). The
/// first spent refuses it with that one's wait, and a refusal spends neither. Otherwise the token's own is
/// spent here and the account's by the caller. R9757000: the token's asks are recorded, refused ones too. A
/// refusal by its own budget counts in its hour; one by its account's only when it asked past its own
/// allowance.
fn count_bot_budgets(
    app: &App,
    path: &str,
    caller: &Caller,
    bot_key: &str,
    account: &str,
    now: i64,
) -> Result<(), ApiError> {
    let past_allowance = !app.bot_asked.allow(bot_key, now);
    for (limiter, key, own) in [(&app.bot_limiter, bot_key, true), (&app.limiter, account, false)] {
        let wait = limiter.retry_after_ms(key, now);
        if wait > 0 {
            if own || past_allowance {
                note_bot_refusal(app, Some(caller), now);
            }
            return Err(refuse_rate_limited(app, path, key, now, wait));
        }
    }
    app.bot_limiter.allow(bot_key, now);
    Ok(())
}

/// R7860010, R9757000: counts in a token's hour a refusal that is its own (a rate limit or a scope).
fn note_bot_refusal(app: &App, caller: Option<&Caller>, now: i64) {
    if let Some(Caller {
        via: Via::Bot { token_id, .. },
        ..
    }) = caller
    {
        app.bot_tally.note_refusal(token_id, now);
    }
}

/// R7859004, R7858005: a bot's socket upgrade counted as `run_route` counts a token's request.
pub(crate) fn count_bot_upgrade(app: &App, path: &str, caller: &Caller) -> Result<(), ApiError> {
    let Some(bot_key) = caller.bot_key() else {
        return Err(crate::bot_api::token_refused());
    };
    let key = account_key(&caller.profile.id);
    let now = now_ms();
    count_bot_budgets(app, path, caller, &bot_key, &key, now)?;
    app.limiter.allow(&key, now);
    Ok(())
}

/// §9.8's API rate limit refusing one request: "every rejected action is logged with its reason", and
/// R1717000 counts it, so a key refused past `API_REJECTION_ALERT_THRESHOLD` in the window raises
/// `api.rejections.unusual`.
pub(crate) fn refuse_rate_limited(app: &App, path: &str, key: &str, now: i64, wait: i64) -> ApiError {
    log_warn("api.rate_limited", json!({ "path": path, "key": key }));
    if let Some(rejected) = app.limiter.note_rejection(key, now) {
        alert_unusual_api_rejections(key, rejected);
    }
    rate_limited("too many requests; slow down", wait)
}

/// R1717000: raises `api.rejections.unusual` (§9.8) for `key`'s `rejected` refusals in the last
/// `API_REJECTION_ALERT_WINDOW_MS`, the API's half of `match.rejections.unusual` (R835000,
/// `actor/guard.rs`).
fn alert_unusual_api_rejections(key: &str, rejected: usize) {
    log_alert(
        "api.rejections.unusual",
        json!({ "key": key, "rejected": rejected, "windowMs": API_REJECTION_ALERT_WINDOW_MS }),
    );
}

// Timing

/// Epoch milliseconds, the server's one clock: the wall clock anchored once and advanced by tokio's,
/// so a test's `tokio::time::pause()` and `advance()` move it (SURFACE §11.3). Every API module reads
/// it from here.
pub use crate::app::now_ms;

// Logging (SURFACE §11.3: `tracing` JSON lines with the same event names)

/// One line at `info`.
pub fn log_info(event: &str, data: Value) {
    tracing::info!(event = event, data = %data);
}

/// One line at `warn`.
pub fn log_warn(event: &str, data: Value) {
    tracing::warn!(event = event, data = %data);
}

/// §9.8: unusual rejection rates raise an alert. At `error`, marked `alert`, which `alerts::AlertLayer`
/// hands to people as a GitHub issue and an email; `data` reaches only the email, the issue is public.
pub fn log_alert(event: &str, data: Value) {
    tracing::error!(event = event, alert = true, data = %data);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsed_body_bytes_counts_the_compact_json_in_bytes() {
        let ascii = json!({"a": "xx"});
        assert_eq!(parsed_body_bytes(&ascii), r#"{"a":"xx"}"#.len());
        let multibyte = json!({"a": "é😀"});
        // `{"a":"` and `"}` are 8 bytes; `é` is 2 and `😀` is 4.
        assert_eq!(parsed_body_bytes(&multibyte), 8 + 2 + 4);
        assert!(parsed_body_bytes(&multibyte) > multibyte.to_string().encode_utf16().count());
        let spaced: Value = serde_json::from_str("{ \"a\" :   \"xx\" }").expect("it parses");
        assert_eq!(parsed_body_bytes(&spaced), parsed_body_bytes(&ascii));
    }

    #[test]
    fn r5160000_a_path_parameter_holding_a_nul_matches_no_route() {
        for path in ["/api/rooms/%00", "/api/rooms/AB%00CD", "/api/rooms/%00%00"] {
            assert_eq!(match_path("/api/rooms/:code", path), None, "{path}");
        }
        let params = match_path("/api/rooms/:code", "/api/rooms/A%20B%C3%A9").expect("it matches");
        assert_eq!(params.get("code").map(String::as_str), Some("A Bé"));
        let params = match_path("/api/rooms/:code", "/api/rooms/%ZZ").expect("it matches");
        assert_eq!(params.get("code").map(String::as_str), Some("%ZZ"));
    }

    fn req_with(query: &[(&str, &str)]) -> Req {
        Req {
            caller: None,
            params: IndexMap::new(),
            query: query
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            body: json!({}),
            raw: String::new(),
            address: String::new(),
            network: ClientNetwork::default(),
            headers: HeaderMap::new(),
        }
    }

    #[test]
    fn query_number_trims_then_parses() {
        let req = req_with(&[("n", " 5 "), ("m", "5 ")]);
        assert_eq!(
            query_number::<i64>(&req, "n", 0, 10, "parse", "range").expect("it parses"),
            Some(5)
        );
        assert_eq!(
            query_number::<i64>(&req, "m", 0, 10, "parse", "range").expect("it parses"),
            Some(5)
        );
        assert_eq!(
            query_number::<i64>(&req, "missing", 0, 10, "parse", "range").expect("absent is none"),
            None
        );
        for raw in ["", "   "] {
            let req = req_with(&[("n", raw)]);
            let refused =
                query_number::<i64>(&req, "n", 0, 10, "parse", "range").expect_err("empty stays a 400");
            assert_eq!(refused.message, "parse");
            assert_eq!(refused.code, ApiErrorCode::BadRequest);
        }
        let req = req_with(&[("n", "abc")]);
        let refused =
            query_number::<i64>(&req, "n", 0, 10, "parse", "range").expect_err("unparseable is a 400");
        assert_eq!(refused.message, "parse");
        let req = req_with(&[("n", " 11 ")]);
        let refused =
            query_number::<i64>(&req, "n", 0, 10, "parse", "range").expect_err("out of range is a 400");
        assert_eq!(refused.message, "range");
    }

    #[test]
    fn query_number_keeps_each_caller_message() {
        // Replays' `?from=`: no range, so parse and range texts coincide.
        let req = req_with(&[("from", "x")]);
        let refused = query_number::<usize>(
            &req,
            "from",
            0,
            usize::MAX,
            "from must be a whole number",
            "from must be a whole number",
        )
        .expect_err("`?from=x` is refused");
        assert_eq!(refused.message, "from must be a whole number");
        // Replays' `?count=`: one text for parsing, another for the range.
        let req = req_with(&[("count", "abc")]);
        let refused = query_number::<usize>(
            &req,
            "count",
            1,
            usize::MAX,
            "count must be a whole number",
            "count must be at least 1",
        )
        .expect_err("`?count=abc` is refused");
        assert_eq!(refused.message, "count must be a whole number");
        let req = req_with(&[("count", "0")]);
        let refused = query_number::<usize>(
            &req,
            "count",
            1,
            usize::MAX,
            "count must be a whole number",
            "count must be at least 1",
        )
        .expect_err("`?count=0` is refused");
        assert_eq!(refused.message, "count must be at least 1");
        // Notifications' `?before=`: names a notification's id for parse and range failures alike.
        for raw in ["abc", "0"] {
            let req = req_with(&[("before", raw)]);
            let refused = query_number::<i64>(
                &req,
                "before",
                1,
                i64::MAX,
                "\"before\" must be a notification's id",
                "\"before\" must be a notification's id",
            )
            .expect_err("a bad value is refused");
            assert_eq!(
                refused.message, "\"before\" must be a notification's id",
                "for `?before={raw}`"
            );
        }
        // Notifications' `?limit=`: the name is quoted, and one text covers both.
        let message = format!("\"limit\" must be a whole number from 1 to {}", i64::MAX);
        for raw in ["abc", "0"] {
            let req = req_with(&[("limit", raw)]);
            let refused = query_number::<i64>(&req, "limit", 1, i64::MAX, &message, &message)
                .expect_err("a bad value is refused");
            assert_eq!(refused.message, message, "for `?limit={raw}`");
        }
        let req = req_with(&[("before_id", "x")]);
        let refused = query_number::<i64>(
            &req,
            "before_id",
            i64::MIN,
            i64::MAX,
            "before_id must be a whole number",
            "before_id must be a whole number",
        )
        .expect_err("`?before_id=x` is refused");
        assert_eq!(refused.message, "before_id must be a whole number");
        // The daily's `?days=`: one text for parsing and the range.
        let message = format!(
            "days must be a whole number from 1 to {}",
            crate::config::ADMIN_DAILY_DAYS_MAX
        );
        for raw in ["x", "0"] {
            let req = req_with(&[("days", raw)]);
            let refused = query_number::<i64>(
                &req,
                "days",
                1,
                crate::config::ADMIN_DAILY_DAYS_MAX,
                &message,
                &message,
            )
            .expect_err("a bad value is refused");
            assert_eq!(refused.message, message, "for `?days={raw}`");
        }
    }

    #[test]
    fn query_number_or_empty_absent_and_blank_are_none() {
        for raw in ["", "   ", " \t "] {
            let req = req_with(&[("n", raw)]);
            assert_eq!(
                query_number_or_empty::<i64>(&req, "n", 0, 10, "parse", "range").expect("blank is no bound"),
                None,
                "for {raw:?}"
            );
        }
        let req = req_with(&[]);
        assert_eq!(
            query_number_or_empty::<i64>(&req, "n", 0, 10, "parse", "range").expect("absent is none"),
            None
        );
    }

    #[test]
    fn query_number_or_empty_trims_then_parses() {
        let req = req_with(&[("n", " 5 "), ("m", "5 "), ("neg", "-3")]);
        for name in ["n", "m"] {
            assert_eq!(
                query_number_or_empty::<i64>(&req, name, 0, 10, "parse", "range").expect("it parses"),
                Some(5)
            );
        }
        assert_eq!(
            query_number_or_empty::<i64>(&req, "neg", i64::MIN, i64::MAX, "parse", "range")
                .expect("a negative parses"),
            Some(-3)
        );
    }

    #[test]
    fn query_number_or_empty_refuses_malformed_and_out_of_range() {
        let req = req_with(&[("n", "abc")]);
        let refused = query_number_or_empty::<i64>(&req, "n", 0, 10, "parse", "range")
            .expect_err("unparseable is a 400");
        assert_eq!(refused.message, "parse");
        assert_eq!(refused.code, ApiErrorCode::BadRequest);
        let req = req_with(&[("n", " 11 ")]);
        let refused = query_number_or_empty::<i64>(&req, "n", 0, 10, "parse", "range")
            .expect_err("out of range is a 400");
        assert_eq!(refused.message, "range");
        assert_eq!(refused.code, ApiErrorCode::BadRequest);
    }

    /// The guard the account, consent, code and room routes share: a request that reached a handler
    /// with no caller is the router's own 401.
    #[test]
    fn a_request_with_no_caller_is_401_sign_in_first() {
        let req = Req {
            caller: None,
            params: IndexMap::new(),
            query: IndexMap::new(),
            body: json!({}),
            raw: String::new(),
            address: String::new(),
            network: ClientNetwork::default(),
            headers: HeaderMap::new(),
        };
        let Err(refused) = caller_of(&req) else {
            panic!("no caller is no caller");
        };
        assert_eq!(refused.code, ApiErrorCode::Unauthorized);
        assert_eq!(refused.message, "sign in first");
        assert_eq!(refused.status(), 401);
    }
}
