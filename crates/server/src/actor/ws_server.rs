//! The WebSocket adapter: the only file in `src/actor` that knows a WebSocket library exists.
//!
//! The protocol is proven against the in-memory socket (`tests/support/socket.rs`), the same `Socket` the
//! actor talks to. This file adds `socket_from_ws` (an axum WebSocket as a `Socket`; text frames only, a
//! binary frame is answered with `error` and dropped) and `handle_match_socket`, the upgrade's checks. The
//! frame cap and the per-address count of unsigned sockets bound what an unauthenticated client costs; a
//! signed-in socket is held to a count per account and a far larger one per address (R9577000, §9.8). The
//! pump's pings, idle timeout and bounded outgoing queue (SPEC §9.5, §9.8, R1441) let a dead or unread peer
//! start its seat's grace without growing the server's memory.
//!
//! Surface contract: docs/v0.3.0/SURFACE.md §4.1, §4.2, §11.2, §11.3. The token comes only from the
//! offered `jackioh.bearer.` subprotocol (R1379000), never from the address: a `?token=` is not read
//! (#7257); only `jackioh.v1` is echoed. No log line holds a socket's query (#4017).

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, FromRequestParts, Query, Request};
use axum::http::header::SEC_WEBSOCKET_PROTOCOL;
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use indexmap::IndexMap;
use tokio::sync::mpsc;

use crate::actor::contracts::SocketHandlers;
use crate::actor::protocol::{MAX_FRAME_BYTES, SocketErrorCode, encode, error_message};
use crate::actor::registry::AttachError;
use crate::api::cors::same_origin;
use crate::api::http::{
    ApiError, ApiErrorCode, SOCKET_METHOD, assert_active, client_address, lock, rate_limit_address,
    upgrade_profile,
};
use crate::api::rematch::in_rematch_window;
use crate::app::{App, browser_origins, now_ms};
use crate::bot_api::seat::SeatDriver;
use crate::config::{
    DEFAULT_TRUSTED_PROXY_HOPS, SHUTDOWN_SOCKETS_POLL_MS, WS_CLOSE_FORBIDDEN,
    WS_CLOSE_HANDSHAKE_TIMEOUT_SECONDS, WS_CLOSE_NOT_FOUND, WS_CLOSE_RATE_LIMITED, WS_CLOSE_UNAUTHORIZED,
    WS_IDLE_TIMEOUT_SECONDS, WS_MAX_CONNECTIONS_PER_ACCOUNT, WS_MAX_CONNECTIONS_PER_ADDRESS,
    WS_OUTBOX_MAX_FRAMES, WS_PING_INTERVAL_SECONDS, WS_UNSIGNED_CONNECTIONS_PER_ADDRESS,
};
use crate::db::store::{MatchStatus, Profile};

/// SPEC §9.2: one WebSocket per player, upgraded on the API's listener.
pub const WS_PATH: &str = "/ws/match";

/// The subprotocol a client may name on the handshake. Only this name is echoed back, never
/// anything offered beside it.
pub const WS_SUBPROTOCOL: &str = "jackioh.v1";

/// R1379000: the offered subprotocol that carries a socket's bearer token, base64url without padding after
/// this prefix. It is read, never echoed.
pub const WS_BEARER_PROTOCOL_PREFIX: &str = "jackioh.bearer.";

/// R1379000: what a client offers for `token` (the web's `socketProtocols`).
pub fn bearer_protocol(token: &str) -> String {
    format!("{WS_BEARER_PROTOCOL_PREFIX}{}", URL_SAFE_NO_PAD.encode(token))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WsClose {
    pub unauthorized: u16,
    pub forbidden: u16,
    pub not_found: u16,
    pub rate_limited: u16,
    pub internal: u16,
}

/// SPEC §11 R148: the three refusals' codes (`WS_CLOSE_UNAUTHORIZED`, `WS_CLOSE_FORBIDDEN`, `WS_CLOSE_NOT_FOUND`
/// in `config.rs`, which the client reads) mirror the HTTP statuses of the same refusals, 1011 an internal
/// fault. Every refusal answers with the same error code and only the close code varies, so a socket never
/// learns which check said so (§9.1). `WS_CLOSE_RATE_LIMITED` mirrors 429, for an upgrade past its
/// account's R109 budget (R2478000) or past a connection cap (R9577000).
pub const WS_CLOSE: WsClose = WsClose {
    unauthorized: WS_CLOSE_UNAUTHORIZED,
    forbidden: WS_CLOSE_FORBIDDEN,
    not_found: WS_CLOSE_NOT_FOUND,
    rate_limited: WS_CLOSE_RATE_LIMITED,
    internal: 1011,
};

const CLOSE_MESSAGE_TOO_BIG: u16 = 1009;

pub const CLOSE_NORMAL: u16 = 1000;

pub const CLOSE_GOING_AWAY: u16 = 1001;

/// How long a server-closed socket waits for the peer's half (`WS_CLOSE_HANDSHAKE_TIMEOUT_SECONDS`).
const CLOSE_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(WS_CLOSE_HANDSHAKE_TIMEOUT_SECONDS as u64);

/// R1441: how often the pump pings its peer.
const PING_INTERVAL: Duration = Duration::from_secs(WS_PING_INTERVAL_SECONDS as u64);

/// R1441: how long the pump waits for any frame from its peer, and for the peer to take a frame, before it
/// drops the connection.
const IDLE_TIMEOUT: Duration = Duration::from_secs(WS_IDLE_TIMEOUT_SECONDS as u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocketFrame {
    Text(String),
    Close { code: u16, reason: String },
}

struct SocketInner {
    /// Transport queue bounded by `WS_OUTBOX_MAX_FRAMES` (R1441).
    out: Mutex<Option<mpsc::Sender<SocketFrame>>>,
    open: AtomicBool,
    /// The close handler runs once, whichever side closed.
    gone: AtomicBool,
    handlers: Mutex<Option<Arc<SocketHandlers>>>,
}

#[derive(Clone)]
pub struct Socket {
    inner: Arc<SocketInner>,
}

impl Socket {
    pub fn new(out: mpsc::Sender<SocketFrame>, incoming: mpsc::UnboundedReceiver<String>) -> Socket {
        let socket = Socket::detached(out);
        let reader = socket.clone();
        tokio::spawn(async move {
            let mut incoming = incoming;
            while let Some(text) = incoming.recv().await {
                reader.receive(text);
            }
            reader.transport_closed();
        });
        socket
    }

    pub fn detached(out: mpsc::Sender<SocketFrame>) -> Socket {
        Socket {
            inner: Arc::new(SocketInner {
                out: Mutex::new(Some(out)),
                open: AtomicBool::new(true),
                gone: AtomicBool::new(false),
                handlers: Mutex::new(None),
            }),
        }
    }

    pub fn channel() -> (Socket, mpsc::Receiver<SocketFrame>) {
        let (out, frames) = mpsc::channel(WS_OUTBOX_MAX_FRAMES);
        (Socket::detached(out), frames)
    }

    pub fn is_open(&self) -> bool {
        self.inner.open.load(Ordering::SeqCst)
    }

    /// Sends text frame; closes socket on outbox overflow (§9.8, R1441).
    pub fn send(&self, text: impl Into<String>) {
        if !self.is_open() {
            return;
        }
        if !self.queue(SocketFrame::Text(text.into())) {
            tracing::warn!(event = "ws.socket.overflow", limit = WS_OUTBOX_MAX_FRAMES);
            // Not `notify_gone`: the actor sends while it holds its own lock, and the close handler takes
            // that lock. The transport drains the queue, finds it ended and reports the close.
            self.inner.open.store(false, Ordering::SeqCst);
        }
    }

    /// Queues frame; returns false when outbox is full (§9.8, R1441).
    fn queue(&self, frame: SocketFrame) -> bool {
        let mut out = lock(&self.inner.out);
        let full = matches!(
            out.as_ref().map(|sender| sender.try_send(frame)),
            Some(Err(mpsc::error::TrySendError::Full(_)))
        );
        if full {
            *out = None;
        }
        !full
    }

    /// Starts the closing handshake; the close handler runs once, now.
    pub fn close(&self, code: Option<u16>, reason: Option<&str>) {
        if !self.inner.open.swap(false, Ordering::SeqCst) {
            return;
        }
        // A full outbox has no room for the close frame; the transport ends when it drains.
        self.queue(SocketFrame::Close {
            code: code.unwrap_or(CLOSE_NORMAL),
            reason: reason.unwrap_or("").to_string(),
        });
        self.notify_gone();
    }

    /// Installed once, by the actor, when the socket is attached to a seat.
    pub fn attach(&self, handlers: SocketHandlers) {
        *lock(&self.inner.handlers) = Some(Arc::new(handlers));
    }

    /// The client sent a text frame. Dropped before `attach`.
    pub fn receive(&self, text: String) {
        if !self.is_open() {
            return;
        }
        let handlers = lock(&self.inner.handlers).clone();
        if let Some(handlers) = handlers {
            (handlers.message)(text);
        }
    }

    /// Transport ended; begins the grace period (§9.5).
    pub fn transport_closed(&self) {
        self.inner.open.store(false, Ordering::SeqCst);
        self.notify_gone();
    }

    fn notify_gone(&self) {
        if self.inner.gone.swap(true, Ordering::SeqCst) {
            return;
        }
        let handlers = lock(&self.inner.handlers).clone();
        if let Some(handlers) = handlers {
            (handlers.close)();
        }
    }
}

impl PartialEq for Socket {
    fn eq(&self, other: &Socket) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for Socket {}

impl std::fmt::Debug for Socket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Socket")
            .field("open", &self.is_open())
            .finish_non_exhaustive()
    }
}

fn error_frame(code: SocketErrorCode, message: &str) -> String {
    encode(&error_message(code, message, None))
}

fn too_large(error: &axum::Error) -> bool {
    let text = error.to_string();
    text.contains("Message too long") || text.contains("Space limit exceeded")
}

pub fn socket_from_ws(ws: WebSocket) -> (Socket, tokio::task::JoinHandle<()>) {
    let (socket, frames) = Socket::channel();
    let pump = tokio::spawn(pump(ws, socket.clone(), frames));
    (socket, pump)
}

async fn send_by(ws: &mut WebSocket, message: Message, by: tokio::time::Instant) -> bool {
    matches!(tokio::time::timeout_at(by, ws.send(message)).await, Ok(Ok(())))
}

async fn pump(mut ws: WebSocket, socket: Socket, mut frames: mpsc::Receiver<SocketFrame>) {
    let mut closing: Option<tokio::time::Instant> = None;
    let mut heard = tokio::time::Instant::now();
    let mut ping_at = heard + PING_INTERVAL;
    loop {
        let deadline = closing.map(|since| since + CLOSE_HANDSHAKE_TIMEOUT);
        let idle_at = heard + IDLE_TIMEOUT;
        // A socket being closed is not pinged: the closing handshake has its own deadline.
        let wake_at = if closing.is_some() {
            idle_at
        } else {
            ping_at.min(idle_at)
        };
        tokio::select! {
            incoming = ws.recv() => {
                if matches!(incoming, Some(Ok(_))) {
                    heard = tokio::time::Instant::now();
                }
                match incoming {
                    Some(Ok(Message::Text(text))) => socket.receive(text.as_str().to_owned()),
                    Some(Ok(Message::Binary(_))) => {
                        let text = "text frames only: every message is JSON";
                        let frame = error_frame(SocketErrorCode::Malformed, text);
                        if !send_by(&mut ws, Message::Text(frame.into()), idle_at).await {
                            break;
                        }
                    }
                    // R1441: pongs reset the idle timer.
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_))) => {}
                    Some(Err(error)) => {
                        // §9.8: frame exceeding MAX_FRAME_BYTES closed with 1009.
                        if too_large(&error) {
                            let code = CLOSE_MESSAGE_TOO_BIG;
                            let close = Message::Close(Some(CloseFrame { code, reason: "".into() }));
                            let _ = send_by(&mut ws, close, idle_at).await;
                        }
                        break;
                    }
                    None => break,
                }
            },
            outgoing = frames.recv() => match outgoing {
                Some(SocketFrame::Text(text)) => {
                    if !send_by(&mut ws, Message::Text(text.into()), idle_at).await {
                        break;
                    }
                }
                Some(SocketFrame::Close { code, reason }) => {
                    let close = Message::Close(Some(CloseFrame { code, reason: reason.into() }));
                    let _ = send_by(&mut ws, close, idle_at).await;
                    closing.get_or_insert_with(tokio::time::Instant::now);
                }
                None => break,
            },
            () = tokio::time::sleep_until(wake_at) => {
                if tokio::time::Instant::now() >= idle_at {
                    // §9.5, R1441: idle timeout; drop the connection and begin grace.
                    tracing::info!(event = "ws.socket.idle");
                    break;
                }
                ping_at = tokio::time::Instant::now() + PING_INTERVAL;
                if !send_by(&mut ws, Message::Ping(Bytes::new()), idle_at).await {
                    break;
                }
            },
            () = async {
                match deadline {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending::<()>().await,
                }
            } => break,
        }
    }
    socket.transport_closed();
}

/// What refused a socket after its upgrade: a refusal with its close code and message, or a fault.
/// `/ws/duos`, `/ws/watch` and `/ws/social` use it too (`duos::ws`, `social::watch`, `social::live`).
pub(crate) enum UpgradeFailure {
    Refused { code: u16, message: String },
    Threw(String),
}

impl UpgradeFailure {
    pub(crate) fn refused(code: u16, message: &str) -> UpgradeFailure {
        UpgradeFailure::Refused {
            code,
            message: message.to_string(),
        }
    }

    pub(crate) fn api(error: &ApiError) -> UpgradeFailure {
        let code = if error.code == ApiErrorCode::NotFound {
            WS_CLOSE.not_found
        } else {
            WS_CLOSE.forbidden
        };
        UpgradeFailure::Refused {
            code,
            message: error.message.clone(),
        }
    }
}

impl From<crate::db::store::StoreError> for UpgradeFailure {
    fn from(error: crate::db::store::StoreError) -> UpgradeFailure {
        UpgradeFailure::Threw(error.to_string())
    }
}

fn query_param(query: &[(String, String)], name: &str) -> Option<String> {
    query
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
}

fn query_pairs(uri: &Uri) -> Vec<(String, String)> {
    match Query::<Vec<(String, String)>>::try_from_uri(uri) {
        Ok(Query(pairs)) => pairs,
        Err(_) => Vec::new(),
    }
}

/// R1379000, §7: bearer token from the offered subprotocol alone; the address is never read (#7257).
fn upgrade_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(SEC_WEBSOCKET_PROTOCOL)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .find_map(|protocol| protocol.trim().strip_prefix(WS_BEARER_PROTOCOL_PREFIX))
        .and_then(|encoded| URL_SAFE_NO_PAD.decode(encoded).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .filter(|token| !token.is_empty())
}

/// A `/ws/match` upgrade's credential: a bearer (R1379000) or a bot token and its address (R7859004).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchCredential {
    Bearer(Option<String>),
    Bot { token: String, address: String },
}

/// R7859004: a bot credential offered at all makes the upgrade a bot's, and the bearer beside it is never
/// read, so a token that fails never becomes a person's seat.
fn match_credential(headers: &HeaderMap, address: &str) -> MatchCredential {
    match crate::bot_api::seat::offered_bot_token(headers) {
        Some(token) => MatchCredential::Bot {
            token,
            address: address.to_string(),
        },
        None => MatchCredential::Bearer(upgrade_token(headers)),
    }
}

/// Checks if profile holds seat in finished match with open rematch window (§9.5, R1285000, §9.1).
async fn seats_finished_match(
    app: &Arc<App>,
    match_id: &str,
    profile_id: &str,
) -> Result<bool, UpgradeFailure> {
    let mut tx = app.db.begin(None).await?;
    let found = tx.matches_get(match_id).await?;
    tx.commit().await?;
    let Some(match_row) = found else {
        return Ok(false);
    };
    if match_row.status != MatchStatus::Finished {
        return Ok(false);
    }
    let in_window = in_rematch_window(match_row.finished_at, now_ms());
    Ok(in_window && (match_row.players.0 == profile_id || match_row.players.1 == profile_id))
}

/// R7861010: whether `profile_id` holds a seat of the unfinished qualifier or arena match `match_id`.
async fn holds_arena_seat(app: &Arc<App>, match_id: &str, profile_id: &str) -> Result<bool, UpgradeFailure> {
    let mut tx = app.db.begin(None).await?;
    let found = tx.bot_arena_matches_get(match_id).await?;
    tx.commit().await?;
    Ok(found.is_some_and(|row| row.finished_at.is_none() && row.holds(profile_id)))
}

/// The account behind an upgrade's token (R1379000): no token, one the auth refuses or no profile is 4401
/// "sign in first", past the account's R109 budget 4429 (R2478000), §9.4's gate 4403 with its own words,
/// past a connection cap 4429 (R9577000). `path` names the socket in the budget's and the caps' log lines;
/// `/ws/duos`, `/ws/watch` and `/ws/social` use it too. `slot` is the socket's count, which moves to the
/// account's here; `None` is a socket no listener counts.
pub(crate) async fn authenticate_upgrade(
    app: &Arc<App>,
    token: Option<String>,
    path: &str,
    slot: Option<&mut AddressSlot>,
) -> Result<Profile, UpgradeFailure> {
    let Some(token) = token else {
        return Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first"));
    };

    let Ok(user) = app.auth.verify(&token).await else {
        return Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first"));
    };

    // SPEC §11 R2478000: the upgrade is one request against the account's R109 budget.
    let profile = match upgrade_profile(app, &user, path).await {
        Ok(Some(profile)) => profile,
        Ok(None) => return Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first")),
        Err(error) if error.code == ApiErrorCode::RateLimited => {
            return Err(UpgradeFailure::refused(WS_CLOSE.rate_limited, &error.message));
        }
        Err(error) => return Err(UpgradeFailure::Threw(error.message)),
    };

    // §9.4's gate, from the same function the HTTP router uses.
    assert_active(&profile).map_err(|error| UpgradeFailure::api(&error))?;
    // R9577000: before any attach, so a refused socket never takes a seat from the one playing.
    count_signed_in(slot, &profile.id, path)?;
    Ok(profile)
}

/// R9577000: moves a signed-in socket's count from its address's unsigned ones to `account`'s, or refuses
/// it past a cap. The log line names the cap, never the address.
pub(crate) fn count_signed_in(
    slot: Option<&mut AddressSlot>,
    account: &str,
    path: &str,
) -> Result<(), UpgradeFailure> {
    let Some(slot) = slot else {
        return Ok(());
    };
    slot.sign_in(account).map_err(|full| {
        let (cap, limit, message) = match full {
            Full::Account(limit) => ("account", limit, TOO_MANY_FOR_ACCOUNT),
            Full::Address(limit) => ("address", limit, TOO_MANY_FOR_ADDRESS),
        };
        tracing::warn!(event = "ws.upgrade.too_many", path, cap, limit);
        UpgradeFailure::refused(WS_CLOSE.rate_limited, message)
    })
}

/// R9577000: what an account past `WS_MAX_CONNECTIONS_PER_ACCOUNT` is told.
const TOO_MANY_FOR_ACCOUNT: &str = "your account has too many games open; close one to connect this one";
/// R9577000: what a socket past its address's `WS_MAX_CONNECTIONS_PER_ADDRESS` is told.
const TOO_MANY_FOR_ADDRESS: &str = "too many players on your network are connected; waiting for a free place";

async fn upgrade_socket(
    app: &Arc<App>,
    socket: &Socket,
    query: &[(String, String)],
    credential: MatchCredential,
    slot: Option<&mut AddressSlot>,
) -> Result<(), UpgradeFailure> {
    let (profile, driver) = match credential {
        MatchCredential::Bearer(token) => (
            authenticate_upgrade(app, token, WS_PATH, slot).await?,
            SeatDriver::Person,
        ),
        MatchCredential::Bot { token, address } => {
            crate::bot_api::seat::authenticate_bot_upgrade(app, &token, &address, WS_PATH, slot).await?
        }
    };

    let asked = query_param(query, "matchId").map(|id| id.to_ascii_lowercase());
    let Some(match_id) = asked.or_else(|| profile.in_match_id.clone()) else {
        return Err(UpgradeFailure::refused(
            WS_CLOSE.not_found,
            "you're not in a match",
        ));
    };
    // §9.1, §9.5, R1285000: match membership or rematch eligibility.
    // R7861010: a qualifier or arena match sets no in-match flag; its token finds its seat in the match's
    // arena row, and `attach_as` takes only the token the row names.
    if profile.in_match_id.as_deref() != Some(match_id.as_str())
        && !(driver.token_id().is_some() && holds_arena_seat(app, &match_id, &profile.id).await?)
        && !seats_finished_match(app, &match_id, &profile.id).await?
    {
        return Err(UpgradeFailure::refused(
            WS_CLOSE.forbidden,
            "you're not in that match",
        ));
    }

    match app
        .matches
        .attach_as(app, &match_id, &profile.id, socket.clone(), driver)
        .await
    {
        Ok(()) => Ok(()),
        Err(AttachError::Api(error)) => Err(UpgradeFailure::api(&error)),
        Err(other) => Err(UpgradeFailure::Threw(other.to_string())),
    }
}

/// Authenticates upgraded socket and attaches to registry (R1379000, R7859004), for a socket no listener
/// counts.
pub async fn handle_match_socket(app: &Arc<App>, socket: &Socket, uri: &Uri, credential: MatchCredential) {
    serve_match_socket(app, socket, uri, credential, None).await;
}

async fn serve_match_socket(
    app: &Arc<App>,
    socket: &Socket,
    uri: &Uri,
    credential: MatchCredential,
    slot: Option<&mut AddressSlot>,
) {
    let refuse = |code: u16, message: &str| {
        socket.send(error_frame(SocketErrorCode::Forbidden, message));
        socket.close(Some(code), Some(message));
    };

    let query = query_pairs(uri);
    match upgrade_socket(app, socket, &query, credential, slot).await {
        Ok(()) => app.route_health.answered(SOCKET_METHOD, WS_PATH),
        Err(UpgradeFailure::Refused { code, message }) => {
            app.route_health.answered(SOCKET_METHOD, WS_PATH);
            refuse(code, &message);
        }
        Err(UpgradeFailure::Threw(message)) => {
            tracing::error!(event = "ws.upgrade.threw", message = %message);
            app.route_health.threw(SOCKET_METHOD, WS_PATH, &message);
            refuse(WS_CLOSE.internal, "something went wrong");
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttachOptions {
    /// §9.8: allowed origins for CSRF protection.
    pub allowed_origins: Option<Vec<String>>,
    /// R190: trusted proxy hops for client address rate limiting.
    pub trusted_proxy_hops: Option<usize>,
    /// R9577000: signed-in sockets per address, `WS_MAX_CONNECTIONS_PER_ADDRESS` when `None`.
    pub max_connections_per_address: Option<usize>,
}

impl AttachOptions {
    pub fn for_app(app: &App) -> AttachOptions {
        AttachOptions {
            allowed_origins: Some(browser_origins(&app.env)),
            // R190: sockets per address are counted on the same address the API's per-IP limits read.
            trusted_proxy_hops: Some(app.env.trusted_proxy_hops),
            max_connections_per_address: None,
        }
    }
}

fn forwarded_headers(headers: &HeaderMap) -> HeaderMap {
    let joined: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    let mut forwarded = HeaderMap::new();
    if !joined.is_empty()
        && let Ok(value) = HeaderValue::from_str(&joined.join(","))
    {
        forwarded.insert("x-forwarded-for", value);
    }
    forwarded
}

/// R162: the WebSocket door compares origins with the REST CORS layer's comparison
/// (`crate::api::cors::same_origin`), so the two doors cannot diverge.
fn origin_allowed(allowed: &[String], headers: &HeaderMap) -> bool {
    if allowed.is_empty() {
        return true;
    }
    // No Origin header at all is a non-browser client, which the CSRF concern does not reach.
    let Some(origin) = headers
        .get("origin")
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
    else {
        return true;
    };
    if origin.is_empty() {
        return true;
    }
    allowed.iter().any(|entry| same_origin(entry, &origin))
}

/// R9577000: open sockets per client address (`rate_limit_address` form), unsigned and signed in, per
/// account, and every live socket, per running `App`. Never logged.
#[derive(Default)]
struct Upgrades {
    unsigned: IndexMap<String, usize>,
    signed_in: IndexMap<String, usize>,
    per_account: IndexMap<String, usize>,
    clients: Vec<Socket>,
}

static UPGRADES: LazyLock<Mutex<IndexMap<u64, Upgrades>>> = LazyLock::new(|| Mutex::new(IndexMap::new()));

fn release_scope_if_empty(upgrades: &mut IndexMap<u64, Upgrades>, scope: u64) {
    let drained = upgrades.get(&scope).is_some_and(|entry| {
        entry.unsigned.is_empty()
            && entry.signed_in.is_empty()
            && entry.per_account.is_empty()
            && entry.clients.is_empty()
    });
    if drained {
        upgrades.shift_remove(&scope);
    }
}

#[doc(hidden)]
pub fn live_upgrade_scopes() -> Vec<u64> {
    lock(&UPGRADES).keys().copied().collect()
}

fn held(counts: &IndexMap<String, usize>, key: &str) -> usize {
    counts.get(key).copied().unwrap_or(0)
}

fn count_one(counts: &mut IndexMap<String, usize>, key: &str) {
    *counts.entry(key.to_string()).or_insert(0) += 1;
}

fn release_one(counts: &mut IndexMap<String, usize>, key: &str) {
    if let Some(count) = counts.get_mut(key) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            counts.shift_remove(key);
        }
    }
}

/// The caps one socket is counted against (R9577000).
#[derive(Clone, Copy, Debug)]
struct Caps {
    unsigned: usize,
    address: usize,
    /// `None` for `/ws/social`, whose own `SOCIAL_SOCKETS_PER_ACCOUNT` holds its account (R3214000).
    account: Option<usize>,
}

/// The cap a sign-in met, with its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Full {
    Account(usize),
    Address(usize),
}

/// One counted socket of an address: unsigned until `sign_in`, signed in after it (R9577000). Dropping it
/// releases the counts, for a finished socket and for a handshake that never completed (axum drops the
/// upgrade callback then). It counts until the connection ends, not while the `Socket` is open: a closed
/// socket whose peer never answers still costs a connection.
pub(crate) struct AddressSlot {
    scope: u64,
    address: String,
    caps: Caps,
    signed_in: bool,
    /// The account counted, once signed in on a door that counts accounts.
    account: Option<String>,
}

impl AddressSlot {
    fn claim(scope: u64, address: String, caps: Caps) -> Option<AddressSlot> {
        let mut upgrades = lock(&UPGRADES);
        let entry = upgrades.entry(scope).or_default();
        if held(&entry.unsigned, &address) >= caps.unsigned {
            return None;
        }
        count_one(&mut entry.unsigned, &address);
        Some(AddressSlot {
            scope,
            address,
            caps,
            signed_in: false,
            account: None,
        })
    }

    /// Moves the socket from its address's unsigned count to its signed-in one and `account`'s, under one
    /// lock. Refused, it stays counted as unsigned.
    fn sign_in(&mut self, account: &str) -> Result<(), Full> {
        if self.signed_in {
            return Ok(());
        }
        let mut upgrades = lock(&UPGRADES);
        let entry = upgrades.entry(self.scope).or_default();
        if let Some(max) = self.caps.account
            && held(&entry.per_account, account) >= max
        {
            return Err(Full::Account(max));
        }
        if held(&entry.signed_in, &self.address) >= self.caps.address {
            return Err(Full::Address(self.caps.address));
        }
        release_one(&mut entry.unsigned, &self.address);
        count_one(&mut entry.signed_in, &self.address);
        if self.caps.account.is_some() {
            count_one(&mut entry.per_account, account);
            self.account = Some(account.to_string());
        }
        self.signed_in = true;
        Ok(())
    }
}

impl Drop for AddressSlot {
    fn drop(&mut self) {
        let mut upgrades = lock(&UPGRADES);
        if let Some(entry) = upgrades.get_mut(&self.scope) {
            let counts = if self.signed_in {
                &mut entry.signed_in
            } else {
                &mut entry.unsigned
            };
            release_one(counts, &self.address);
            if let Some(account) = &self.account {
                release_one(&mut entry.per_account, account);
            }
        }
        release_scope_if_empty(&mut upgrades, self.scope);
    }
}

fn register_client(scope: u64, socket: &Socket) {
    lock(&UPGRADES)
        .entry(scope)
        .or_default()
        .clients
        .push(socket.clone());
}

fn unregister_client(scope: u64, socket: &Socket) {
    let mut upgrades = lock(&UPGRADES);
    if let Some(entry) = upgrades.get_mut(&scope) {
        entry.clients.retain(|client| client != socket);
    }
    release_scope_if_empty(&mut upgrades, scope);
}

pub fn close_all(app: &App) {
    let clients: Vec<Socket> = lock(&UPGRADES)
        .get(&app.upgrade_scope)
        .map(|entry| entry.clients.clone())
        .unwrap_or_default();
    for socket in clients {
        socket.close(Some(CLOSE_GOING_AWAY), Some("the server is shutting down"));
    }
}

fn holds_sockets(scope: u64) -> bool {
    lock(&UPGRADES)
        .get(&scope)
        .is_some_and(|entry| !entry.clients.is_empty())
}

/// Waits for the shutdown drain (#861).
pub async fn all_closed(app: &App) {
    let poll = Duration::from_millis(u64::try_from(SHUTDOWN_SOCKETS_POLL_MS).unwrap_or(1));
    while holds_sockets(app.upgrade_scope) {
        tokio::time::sleep(poll).await;
    }
}

/// The address an upgrade is counted against: the peer, or R190's forwarded entry.
fn upgrade_address(headers: &HeaderMap, peer: Option<&str>, trusted_proxy_hops: usize) -> String {
    rate_limit_address(&client_address(
        &forwarded_headers(headers),
        peer,
        trusted_proxy_hops,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    Match,
    Watch,
    Duos,
    Battlegrounds,
    Social,
}

impl Door {
    /// The line a refused origin is logged as: the match and watch sockets name the origin, the co-op and
    /// social sockets their path.
    fn log_origin_refused(self, headers: &HeaderMap) {
        match self {
            Door::Match | Door::Watch => {
                let origin = headers
                    .get("origin")
                    .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
                tracing::warn!(event = "ws.upgrade.origin_refused", origin = %origin.unwrap_or_else(|| "undefined".to_string()));
            }
            Door::Duos => tracing::warn!(event = "ws.upgrade.origin_refused", path = WS_DUOS_PATH),
            Door::Battlegrounds => {
                tracing::warn!(event = "ws.upgrade.origin_refused", path = WS_BATTLEGROUNDS_PATH)
            }
            Door::Social => tracing::warn!(event = "ws.upgrade.origin_refused", path = SOCIAL_PATH),
        }
    }

    /// R9577000: the account cap holds the game sockets; `/ws/social` has its own (R3214000).
    fn account_cap(self) -> Option<usize> {
        match self {
            Door::Social => None,
            Door::Match | Door::Watch | Door::Duos | Door::Battlegrounds => {
                Some(WS_MAX_CONNECTIONS_PER_ACCOUNT)
            }
        }
    }

    fn counted_as(self, address: String) -> String {
        match self {
            // Counted apart from the others, under a key of its own, so a person's idle tabs never take the
            // room a game's socket needs.
            Door::Social => format!("{SOCIAL_PATH} {address}"),
            Door::Match | Door::Watch | Door::Duos | Door::Battlegrounds => address,
        }
    }

    /// The line an upgrade past its address's unsigned cap is logged as.
    fn log_too_many(self, limit: usize) {
        match self {
            Door::Social => {
                tracing::warn!(
                    event = "ws.upgrade.too_many",
                    path = SOCIAL_PATH,
                    cap = "unsigned",
                    limit
                )
            }
            Door::Match | Door::Watch | Door::Duos | Door::Battlegrounds => {
                tracing::warn!(event = "ws.upgrade.too_many", cap = "unsigned", limit)
            }
        }
    }
}

struct Admitted {
    upgrade: WebSocketUpgrade,
    /// Held until the connection ends: the address, then the account, keeps this socket counted.
    slot: AddressSlot,
    key: u64,
    uri: Uri,
    token: Option<String>,
    /// R7859004: `/ws/match` alone reads it.
    credential: MatchCredential,
}

/// §9.8: the checks every socket's upgrade makes, in order: origin (R162), the address's count of unsigned
/// sockets (R190, R9577000), the upgrade, then the token. A refused one answers the response to send.
async fn admit(app: &App, req: Request, options: &AttachOptions, door: Door) -> Result<Admitted, Response> {
    let allowed = options.allowed_origins.clone().unwrap_or_default();
    let trusted_proxy_hops = options.trusted_proxy_hops.unwrap_or(DEFAULT_TRUSTED_PROXY_HOPS);
    let caps = Caps {
        unsigned: WS_UNSIGNED_CONNECTIONS_PER_ADDRESS,
        address: options
            .max_connections_per_address
            .unwrap_or(WS_MAX_CONNECTIONS_PER_ADDRESS),
        account: door.account_cap(),
    };

    let (mut parts, _body) = req.into_parts();

    if !origin_allowed(&allowed, &parts.headers) {
        door.log_origin_refused(&parts.headers);
        return Err(StatusCode::FORBIDDEN.into_response());
    }

    let peer = parts
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip().to_string());
    let address = upgrade_address(&parts.headers, peer.as_deref(), trusted_proxy_hops);
    let key = app.upgrade_scope;
    let Some(slot) = AddressSlot::claim(key, door.counted_as(address.clone()), caps) else {
        door.log_too_many(caps.unsigned);
        // No address in the log line: the count is the signal.
        return Err(StatusCode::TOO_MANY_REQUESTS.into_response());
    };

    let upgrade = match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
        Ok(upgrade) => upgrade,
        Err(rejection) => return Err(rejection.into_response()),
    };
    let token = upgrade_token(&parts.headers);
    let credential = match_credential(&parts.headers, &address);

    Ok(Admitted {
        upgrade: upgrade
            // §9.8: cap message and frame sizes to prevent unbounded buffering.
            .max_message_size(MAX_FRAME_BYTES)
            .max_frame_size(MAX_FRAME_BYTES)
            // Echo only the fixed name, never anything offered beside it.
            .protocols([WS_SUBPROTOCOL]),
        slot,
        key,
        uri: parts.uri,
        token,
        credential,
    })
}

pub async fn handle(app: Arc<App>, req: Request) -> Response {
    let options = AttachOptions::for_app(&app);
    handle_with(app, req, &options).await
}

pub async fn handle_with(app: Arc<App>, req: Request, options: &AttachOptions) -> Response {
    let Admitted {
        upgrade,
        slot,
        key,
        uri,
        credential,
        ..
    } = match admit(&app, req, options, Door::Match).await {
        Ok(admitted) => admitted,
        Err(refused) => return refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        // Held until the connection ends: the socket stays counted.
        let mut slot = slot;
        let (socket, pump) = socket_from_ws(ws);
        register_client(key, &socket);
        serve_match_socket(&app, &socket, &uri, credential, Some(&mut slot)).await;
        let _ = pump.await;
        unregister_client(key, &socket);
    })
}

pub const WATCH_PATH: &str = "/ws/watch";

pub async fn handle_watch(app: Arc<App>, req: Request) -> Response {
    let options = AttachOptions::for_app(&app);
    let Admitted {
        upgrade,
        slot,
        key,
        uri: _,
        token,
        ..
    } = match admit(&app, req, &options, Door::Watch).await {
        Ok(admitted) => admitted,
        Err(refused) => return refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        let mut slot = slot;
        let (socket, frames) = Socket::channel();
        let listener = crate::social::watch::listen(&socket);
        let pumping = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(key, &socket);
        crate::social::watch::serve(&app, &socket, token, listener, Some(&mut slot)).await;
        let _ = pumping.await;
        unregister_client(key, &socket);
    })
}

pub const SOCIAL_PATH: &str = "/ws/social";

/// R3214000: upgrades `/ws/social` with the origin check, the frame cap and a per-address count, as
/// `/ws/watch` is upgraded.
pub async fn handle_social(app: Arc<App>, req: Request) -> Response {
    let options = AttachOptions::for_app(&app);
    let Admitted {
        upgrade,
        slot,
        key,
        uri: _,
        token,
        ..
    } = match admit(&app, req, &options, Door::Social).await {
        Ok(admitted) => admitted,
        Err(refused) => return refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        let mut slot = slot;
        let (socket, frames) = Socket::channel();
        let pumping = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(key, &socket);
        // Held until the connection ends; dropping it takes the socket off its account's list.
        let admitted = crate::social::live::serve_counted(&app, &socket, token, Some(&mut slot)).await;
        let _ = pumping.await;
        drop(admitted);
        unregister_client(key, &socket);
    })
}

pub const WS_DUOS_PATH: &str = "/ws/duos";

/// B35: upgrades `/ws/duos` with rate limiting and frame limits (R1441).
pub async fn handle_duos(app: Arc<App>, req: Request) -> Response {
    let options = AttachOptions::for_app(&app);
    let Admitted {
        upgrade,
        slot,
        key,
        uri,
        token,
        ..
    } = match admit(&app, req, &options, Door::Duos).await {
        Ok(admitted) => admitted,
        Err(refused) => return refused,
    };
    let match_id = query_param(&query_pairs(&uri), "matchId");

    upgrade.on_upgrade(move |ws| async move {
        let mut slot = slot;
        let (socket, frames) = Socket::channel();
        let gate = crate::duos::ws::HelloGate::install(&socket);
        let pump = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(key, &socket);
        crate::duos::ws::handle_duos_socket(&app, &socket, gate, token, match_id, Some(&mut slot)).await;
        let _ = pump.await;
        unregister_client(key, &socket);
    })
}

pub const WS_BATTLEGROUNDS_PATH: &str = "/ws/battlegrounds";

/// R9256004: as `/ws/duos` is upgraded; the hello alone names the game.
pub async fn handle_battlegrounds(app: Arc<App>, req: Request) -> Response {
    let options = AttachOptions::for_app(&app);
    let Admitted {
        upgrade,
        slot,
        key,
        token,
        ..
    } = match admit(&app, req, &options, Door::Battlegrounds).await {
        Ok(admitted) => admitted,
        Err(refused) => return refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        let mut slot = slot;
        let (socket, frames) = Socket::channel();
        let gate = crate::battlegrounds::ws::install(&socket);
        let pump = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(key, &socket);
        crate::battlegrounds::ws::serve(&app, &socket, gate, token, Some(&mut slot)).await;
        let _ = pump.await;
        unregister_client(key, &socket);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("sink").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn logged(run: impl FnOnce()) -> String {
        let sink = Captured::default();
        let writer = sink.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .flatten_event(true)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, run);
        let bytes = sink.0.lock().expect("sink").clone();
        String::from_utf8(bytes).expect("utf8 log")
    }

    fn offered(protocol: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            SEC_WEBSOCKET_PROTOCOL,
            HeaderValue::from_str(protocol).expect("header value"),
        );
        headers
    }

    #[test]
    fn a_subprotocol_credential_is_read_and_logs_nothing() {
        let headers = offered(&format!("jackioh.v1, {}", bearer_protocol("SECRET-TOKEN")));
        let mut read = None;
        let log = logged(|| read = upgrade_token(&headers));
        assert_eq!(read, Some("SECRET-TOKEN".to_string()));
        assert!(log.is_empty(), "{log}");
    }

    #[test]
    fn an_undecodable_or_empty_credential_reads_as_none() {
        for protocol in [
            "jackioh.v1, jackioh.bearer.!!!",
            "jackioh.v1, jackioh.bearer.",
            "jackioh.v1",
        ] {
            assert_eq!(upgrade_token(&offered(protocol)), None, "{protocol}");
        }
    }

    #[test]
    fn a_request_with_no_credential_logs_nothing() {
        let mut read = Some(String::new());
        let log = logged(|| read = upgrade_token(&HeaderMap::new()));
        assert_eq!(read, None);
        assert!(log.is_empty(), "{log}");
    }

    /// R7859004: an offered bot credential makes the upgrade a bot's, decodable or not, and the bearer
    /// beside it is never read; with none offered the bearer is read as before.
    #[test]
    fn r7859004_a_bot_credential_never_falls_back_to_the_bearer() {
        let bearer = bearer_protocol("PERSON-TOKEN");
        let bot = crate::bot_api::seat::bot_protocol("jkb_1");
        let read = match_credential(&offered(&format!("jackioh.v1, {bearer}, {bot}")), "addr");
        assert_eq!(
            read,
            MatchCredential::Bot {
                token: "jkb_1".to_string(),
                address: "addr".to_string()
            }
        );
        let read = match_credential(
            &offered(&format!("jackioh.v1, {bearer}, jackioh.bot.v1.!!!")),
            "addr",
        );
        assert_eq!(
            read,
            MatchCredential::Bot {
                token: String::new(),
                address: "addr".to_string()
            }
        );
        let read = match_credential(&offered(&format!("jackioh.v1, {bearer}")), "addr");
        assert_eq!(read, MatchCredential::Bearer(Some("PERSON-TOKEN".to_string())));
    }

    /// §9.8: a refused origin is logged as each socket's upgrade logged it before they shared `admit`.
    #[test]
    fn each_door_logs_a_refused_origin_as_before() {
        let mut headers = HeaderMap::new();
        headers.insert("origin", HeaderValue::from_static("https://elsewhere.example"));
        for door in [Door::Match, Door::Watch] {
            let log = logged(|| door.log_origin_refused(&headers));
            assert!(log.contains(r#""event":"ws.upgrade.origin_refused""#), "{log}");
            assert!(log.contains(r#""origin":"https://elsewhere.example""#), "{log}");
            assert!(!log.contains(r#""path""#), "{log}");
            let log = logged(|| door.log_origin_refused(&HeaderMap::new()));
            assert!(log.contains(r#""origin":"undefined""#), "{log}");
        }
        for (door, path) in [
            (Door::Duos, "/ws/duos"),
            (Door::Battlegrounds, "/ws/battlegrounds"),
            (Door::Social, "/ws/social"),
        ] {
            let log = logged(|| door.log_origin_refused(&headers));
            assert!(log.contains(r#""event":"ws.upgrade.origin_refused""#), "{log}");
            assert!(log.contains(&format!(r#""path":"{path}""#)), "{log}");
            assert!(!log.contains(r#""origin":"#), "{log}");
        }
    }

    /// R3214000: only the social socket is counted under a key of its own, and only its line names its
    /// path when past the count; the match, watch and co-op sockets share one count.
    #[test]
    fn only_the_social_door_counts_apart_and_names_its_path_when_full() {
        for door in [Door::Match, Door::Watch, Door::Duos, Door::Battlegrounds] {
            assert_eq!(door.counted_as("hash".to_string()), "hash");
            let log = logged(|| door.log_too_many(3));
            assert!(log.contains(r#""event":"ws.upgrade.too_many""#), "{log}");
            assert!(log.contains(r#""limit":3"#), "{log}");
            assert!(!log.contains(r#""path""#), "{log}");
        }
        assert_eq!(Door::Social.counted_as("hash".to_string()), "/ws/social hash");
        let log = logged(|| Door::Social.log_too_many(3));
        assert!(log.contains(r#""event":"ws.upgrade.too_many""#), "{log}");
        assert!(log.contains(r#""limit":3"#), "{log}");
        assert!(log.contains(r#""path":"/ws/social""#), "{log}");
    }

    /// R9577000: a socket is counted unsigned until it signs in, then against its account and its
    /// address; a refused sign-in leaves it unsigned, social sockets count apart and against no account,
    /// and the last release drops the scope.
    #[test]
    fn r9577000_a_slot_moves_from_unsigned_to_signed_in_and_releases_every_count() {
        // A scope no `App` is given, so no other test's sockets are counted in it.
        let scope = u64::MAX - 9577;
        let caps = Caps {
            unsigned: 2,
            address: 2,
            account: Some(1),
        };
        let claim = |key: &str, caps: Caps| AddressSlot::claim(scope, key.to_string(), caps);

        let mut first = claim("addr", caps).expect("one unsigned");
        let mut second = claim("addr", caps).expect("two unsigned");
        assert!(claim("addr", caps).is_none(), "past the unsigned cap");
        assert_eq!(first.sign_in("ana"), Ok(()));
        assert_eq!(first.sign_in("ana"), Ok(()), "a second sign-in counts nothing");

        // Signing in freed an unsigned place.
        let mut third = claim("addr", caps).expect("a place freed by the sign-in");
        assert_eq!(second.sign_in("ana"), Err(Full::Account(1)));
        assert_eq!(second.sign_in("bob"), Ok(()));
        assert_eq!(third.sign_in("cy"), Err(Full::Address(2)));
        // Refused, `third` is still unsigned.
        let fourth = claim("addr", caps).expect("one more unsigned");
        assert!(claim("addr", caps).is_none(), "the refused socket still counts");

        let social = Caps {
            account: None,
            ..caps
        };
        let key = Door::Social.counted_as("addr".to_string());
        let mut tab = claim(&key, social).expect("social sockets count apart");
        let mut other_tab = claim(&key, social).expect("social sockets count apart");
        assert_eq!(tab.sign_in("ana"), Ok(()), "no account cap for social");
        assert_eq!(other_tab.sign_in("ana"), Ok(()));

        drop(first);
        assert_eq!(
            third.sign_in("ana"),
            Ok(()),
            "the address and the account are free"
        );
        drop((second, third, fourth, tab));
        assert!(
            live_upgrade_scopes().contains(&scope),
            "one socket is still counted"
        );
        drop(other_tab);
        assert!(!live_upgrade_scopes().contains(&scope));
    }

    /// R162: the CORS layer and the WebSocket upgrade compare an origin alike.
    #[test]
    fn r162_both_doors_compare_an_origin_alike() {
        fn ws_allows(allowed: &[String], origin: &str) -> bool {
            let mut headers = HeaderMap::new();
            headers.insert("origin", HeaderValue::from_str(origin).expect("header value"));
            origin_allowed(allowed, &headers)
        }
        let table: &[(&str, &str, bool)] = &[
            ("https://app.example.com", "https://app.example.com", true),
            ("https://app.example.com/", "https://app.example.com", true),
            ("https://App.Example.com", "https://app.example.com", true),
            ("https://App.Example.com/", "https://app.example.com", true),
            ("https://app.example.com", "https://evil.example", false),
        ];
        for (entry, origin, expected) in table {
            let allowed = vec![entry.to_string()];
            let cors = crate::api::cors::is_origin_allowed(&allowed, Some(origin));
            assert_eq!(
                cors,
                ws_allows(&allowed, origin),
                "entry {entry:?}, origin {origin:?}"
            );
            assert_eq!(cors, *expected, "entry {entry:?}, origin {origin:?}");
        }
    }
}
