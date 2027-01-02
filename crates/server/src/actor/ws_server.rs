//! The WebSocket adapter: the only file in `src/actor` that knows a WebSocket library exists.
//!
//! The protocol is proven against the in-memory socket (`tests/support/socket.rs`), the same `Socket` the
//! actor talks to. This file adds `socket_from_ws` (an axum WebSocket as a `Socket`; text frames only, a
//! binary frame is answered with `error` and dropped) and `handle_match_socket`, the upgrade's checks. The
//! frame cap and the per-address handshake count bound what an unauthenticated client costs; the pump's pings,
//! idle timeout and bounded outgoing queue (SPEC §9.5, §9.8, R1441) let a dead or unread peer start its
//! seat's grace without growing the server's memory.
//!
//! Surface contract: docs/v0.3.0/SURFACE.md §4.1, §4.2, §11.2, §11.3. The token comes only from the
//! offered `jackioh.bearer.` subprotocol (R1379000), never from the address: a `?token=` is not read
//! (#7257); only `jackioh.v1` is echoed. No log line holds a socket's query (#4017).

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, Weak};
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
use tokio::sync::{Notify, mpsc};

use crate::actor::contracts::SocketHandlers;
use crate::actor::protocol::{MAX_FRAME_BYTES, SocketErrorCode, encode, error_message};
use crate::actor::registry::AttachError;
use crate::api::cors::same_origin;
use crate::api::crypto::hashes_for_pepper;
use crate::api::http::{
    ApiError, ApiErrorCode, SOCKET_METHOD, assert_active, client_address, lock, rate_limit_address,
    upgrade_profile,
};
use crate::api::rematch::in_rematch_window;
use crate::app::{App, browser_origins, now_ms};
use crate::auth::AuthError;
use crate::bot_api::seat::SeatDriver;
use crate::config::{
    DEFAULT_TRUSTED_PROXY_HOPS, SHUTDOWN_SOCKETS_POLL_MS, WS_CLOSE_ACCOUNT_FULL,
    WS_CLOSE_ACCOUNT_FULL_REASON, WS_CLOSE_ADDRESS_FULL, WS_CLOSE_ADDRESS_FULL_REASON, WS_CLOSE_FORBIDDEN,
    WS_CLOSE_HANDSHAKE_TIMEOUT_SECONDS, WS_CLOSE_NOT_FOUND, WS_CLOSE_UNAUTHORIZED, WS_IDLE_TIMEOUT_SECONDS,
    WS_MAX_CONNECTIONS_PER_ACCOUNT, WS_MAX_CONNECTIONS_PER_ADDRESS, WS_MAX_HANDSHAKES_PER_ADDRESS,
    WS_OUTBOX_MAX_FRAMES, WS_PING_INTERVAL_SECONDS, WS_READ_BUFFER_BYTES,
};
use crate::db::store::{MatchStatus, Profile};
use crate::device_accounts::{assert_plays, authenticate_device_upgrade, offered_device_key};
use crate::seats::Seat;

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
/// learns which check said so (§9.1). R2478000's 4429 mirrors 429 for an upgrade past its account's R109
/// budget.
pub const WS_CLOSE: WsClose = WsClose {
    unauthorized: WS_CLOSE_UNAUTHORIZED,
    forbidden: WS_CLOSE_FORBIDDEN,
    not_found: WS_CLOSE_NOT_FOUND,
    rate_limited: 4429,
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
    /// R9577000: what this socket is counted as; unset for one no upgrade made.
    slot: OnceLock<Weak<ConnectionSlot>>,
    /// R9577000: drops the connection now, without the closing handshake.
    cut: Notify,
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
                slot: OnceLock::new(),
                cut: Notify::new(),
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

    /// R9577000: counts this socket as `account`'s from here on, no longer as its address's handshake, or
    /// refuses it when either is full.
    pub(crate) fn sign_in(&self, account: &str, path: &str) -> Result<(), UpgradeFailure> {
        let Some(slot) = self.inner.slot.get().and_then(Weak::upgrade) else {
            return Ok(());
        };
        slot.sign_in(account, self).map_err(|full| {
            // No address in the log line: the count is the signal.
            tracing::warn!(event = "ws.sign_in.too_many", path, full = ?full);
            let (code, reason) = match full {
                SocketsFull::Account => (WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ACCOUNT_FULL_REASON),
                SocketsFull::Address => (WS_CLOSE_ADDRESS_FULL, WS_CLOSE_ADDRESS_FULL_REASON),
            };
            UpgradeFailure::refused(code, reason)
        })
    }

    /// R10638001: `account` was heard from this socket's address.
    fn hear_network(&self, app: &App, account: &str) {
        if let Some(slot) = self.inner.slot.get().and_then(Weak::upgrade) {
            let network = hashes_for_pepper(&app.env.code_pepper).ip(&slot.address);
            app.networks.hear(account, &slot.address, &network, now_ms());
        }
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

async fn pump(ws: WebSocket, socket: Socket, frames: mpsc::Receiver<SocketFrame>) {
    tokio::select! {
        () = relay(ws, &socket, frames) => {}
        () = socket.inner.cut.notified() => {}
    }
    socket.transport_closed();
}

/// Carries both ways until the connection ends.
async fn relay(mut ws: WebSocket, socket: &Socket, mut frames: mpsc::Receiver<SocketFrame>) {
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

/// The credential offered after `prefix` in base64url; empty when it does not decode, `None` when none is offered.
pub(crate) fn offered_credential(headers: &HeaderMap, prefix: &str) -> Option<String> {
    let encoded = headers
        .get_all(SEC_WEBSOCKET_PROTOCOL)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .find_map(|protocol| protocol.trim().strip_prefix(prefix))?;
    Some(
        URL_SAFE_NO_PAD
            .decode(encoded)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_default(),
    )
}

/// R1379000, §7: bearer token from the offered subprotocol alone; the address is never read (#7257).
fn upgrade_token(headers: &HeaderMap) -> Option<String> {
    offered_credential(headers, WS_BEARER_PROTOCOL_PREFIX).filter(|token| !token.is_empty())
}

/// A `/ws/match` upgrade's credential: a bearer (R1379000), a bot token and its address (R7859004) or a device
/// key (R10418003).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchCredential {
    Bearer(Option<String>),
    Bot { token: String, address: String },
    Device { key: String },
}

/// R7859004: a bot credential offered at all makes the upgrade a bot's, and the bearer beside it is never
/// read, so a token that fails never becomes a person's seat. R10418003: so does a device key a device's.
fn match_credential(headers: &HeaderMap, address: &str) -> MatchCredential {
    match crate::bot_api::seat::offered_bot_token(headers) {
        Some(token) => MatchCredential::Bot {
            token,
            address: address.to_string(),
        },
        None => match offered_device_key(headers) {
            Some(key) => MatchCredential::Device { key },
            None => MatchCredential::Bearer(upgrade_token(headers)),
        },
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

/// R9575000: whether the server has given `profile_id` a seat of `match_id` that the profile read may be too old
/// to show: its start is in flight, or its flags landed after the read.
fn given_seat(app: &App, match_id: &str, profile_id: &str) -> bool {
    app.matches.is_starting_for(match_id, profile_id)
        || matches!(app.seats.of(profile_id), Some(Seat::Match(held)) if held == match_id)
}

/// R7861010: whether `profile_id` holds a seat of the unfinished qualifier or arena match `match_id`.
async fn holds_arena_seat(app: &Arc<App>, match_id: &str, profile_id: &str) -> Result<bool, UpgradeFailure> {
    let mut tx = app.db.begin(None).await?;
    let found = tx.bot_arena_matches_get(match_id).await?;
    tx.commit().await?;
    Ok(found.is_some_and(|row| row.finished_at.is_none() && row.holds(profile_id)))
}

/// The account behind an upgrade's token, past §9.4's gate (4403 with its own words) and counted as the
/// account's (R9577000). `path` names the socket in the log lines; `/ws/duos`, `/ws/watch` and `/ws/social` use
/// it too.
pub(crate) async fn authenticate_upgrade(
    app: &Arc<App>,
    socket: &Socket,
    token: Option<String>,
    path: &str,
) -> Result<Profile, UpgradeFailure> {
    let profile = upgrade_account(app, token, path).await?;
    // §9.4's gate, from the same function the HTTP router uses.
    assert_active(&profile).map_err(|error| UpgradeFailure::api(&error))?;
    socket.sign_in(&profile.id, path)?;
    Ok(profile)
}

/// The account behind an upgrade's token (R1379000), whatever its status: no token, one the auth refuses or no
/// profile is 4401 "sign in first", past the account's R109 budget 4429 (R2478000).
async fn upgrade_account(
    app: &Arc<App>,
    token: Option<String>,
    path: &str,
) -> Result<Profile, UpgradeFailure> {
    let Some(token) = token else {
        return Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first"));
    };

    let user = match app.auth.verify(&token).await {
        Ok(user) => user,
        // R9324000: the client dials again after this code, and signs out on the next.
        Err(AuthError::Unavailable(message)) => {
            return Err(UpgradeFailure::refused(WS_CLOSE.internal, &message));
        }
        Err(_) => return Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first")),
    };

    // SPEC §11 R2478000: the upgrade is one request against the account's R109 budget.
    match upgrade_profile(app, &user, path).await {
        Ok(Some(profile)) => Ok(profile),
        Ok(None) => Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first")),
        Err(error) if error.code == ApiErrorCode::RateLimited => {
            Err(UpgradeFailure::refused(WS_CLOSE.rate_limited, &error.message))
        }
        Err(error) => Err(UpgradeFailure::Threw(error.message)),
    }
}

/// R10421003: the account behind a `/ws/battlegrounds` upgrade: a device key's, else the token's, as `/ws/match`
/// takes them (R10418003), a visitor's among them.
pub(crate) async fn authenticate_player(
    app: &Arc<App>,
    socket: &Socket,
    device_key: Option<String>,
    token: Option<String>,
    path: &str,
) -> Result<Profile, UpgradeFailure> {
    let profile = match device_key {
        Some(key) => authenticate_device_upgrade(app, &key, path).await?,
        None => {
            let profile = upgrade_account(app, token, path).await?;
            assert_plays(app, &profile).map_err(|error| UpgradeFailure::api(&error))?;
            profile
        }
    };
    socket.sign_in(&profile.id, path)?;
    Ok(profile)
}

async fn upgrade_socket(
    app: &Arc<App>,
    socket: &Socket,
    query: &[(String, String)],
    credential: MatchCredential,
) -> Result<(), UpgradeFailure> {
    let (profile, driver) = match credential {
        MatchCredential::Bearer(token) => {
            let profile = authenticate_player(app, socket, None, token, WS_PATH).await?;
            (profile, SeatDriver::Person)
        }
        MatchCredential::Device { key } => {
            let profile = authenticate_player(app, socket, Some(key), None, WS_PATH).await?;
            (profile, SeatDriver::Person)
        }
        MatchCredential::Bot { token, address } => {
            let bot = crate::bot_api::seat::authenticate_bot_upgrade(app, &token, &address, WS_PATH).await?;
            socket.sign_in(&bot.0.id, WS_PATH)?;
            bot
        }
    };
    socket.hear_network(app, &profile.id);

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
        && !given_seat(app, &match_id, &profile.id)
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

/// Authenticates upgraded socket and attaches to registry (R1379000, R7859004).
pub async fn handle_match_socket(app: &Arc<App>, socket: &Socket, uri: &Uri, credential: MatchCredential) {
    let refuse = |code: u16, message: &str| {
        socket.send(error_frame(SocketErrorCode::Forbidden, message));
        socket.close(Some(code), Some(message));
    };

    let query = query_pairs(uri);
    match upgrade_socket(app, socket, &query, credential).await {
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
    pub limits: SocketLimits,
}

/// R9577000: how many sockets one address and one account may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocketLimits {
    pub handshakes_per_address: usize,
    pub connections_per_address: usize,
    pub connections_per_account: usize,
}

impl Default for SocketLimits {
    fn default() -> SocketLimits {
        SocketLimits {
            handshakes_per_address: WS_MAX_HANDSHAKES_PER_ADDRESS,
            connections_per_address: WS_MAX_CONNECTIONS_PER_ADDRESS,
            connections_per_account: WS_MAX_CONNECTIONS_PER_ACCOUNT,
        }
    }
}

impl AttachOptions {
    pub fn for_app(app: &App) -> AttachOptions {
        AttachOptions {
            allowed_origins: Some(browser_origins(&app.env)),
            // R190: sockets per address are counted on the same address the API's per-IP limits read.
            trusted_proxy_hops: Some(app.env.trusted_proxy_hops),
            limits: SocketLimits::default(),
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

/// The sockets of a running `App`, by what they are counted as (R9577000), and every live one. An address is
/// in its `rate_limit_address` form, and an address or account is keyed as its `Door` counts it. Never logged.
#[derive(Default)]
struct Upgrades {
    /// Per address: the sockets whose account is not known yet, or that were refused before it was.
    handshakes: IndexMap<String, usize>,
    /// Per address: the sockets in `signed_in`.
    connections: IndexMap<String, usize>,
    /// Per account: its sockets, oldest first, each until its connection ends or is cut.
    signed_in: IndexMap<String, Vec<SignedIn>>,
    clients: Vec<Socket>,
}

struct SignedIn {
    socket: Socket,
    address: String,
}

impl Upgrades {
    fn is_empty(&self) -> bool {
        self.handshakes.is_empty()
            && self.connections.is_empty()
            && self.signed_in.is_empty()
            && self.clients.is_empty()
    }

    /// Stops counting the first of `account`'s sockets that `which` picks, if any.
    fn release(&mut self, account: &str, which: impl Fn(&SignedIn) -> bool) -> Option<Socket> {
        let held = self.signed_in.get_mut(account)?;
        let released = held.remove(held.iter().position(which)?);
        if held.is_empty() {
            self.signed_in.shift_remove(account);
        }
        count_down(&mut self.connections, &released.address);
        Some(released.socket)
    }

    /// Cuts the oldest of `account`'s sockets that `which` picks among those already closed, whose peer has
    /// yet to answer the close: a seat a reconnect replaced leaves one. Whether there was any.
    fn cut_closed(&mut self, account: &str, which: impl Fn(&SignedIn) -> bool) -> bool {
        let cut = self.release(account, |held| !held.socket.is_open() && which(held));
        if let Some(socket) = &cut {
            socket.inner.cut.notify_one();
        }
        cut.is_some()
    }
}

fn count_up(counts: &mut IndexMap<String, usize>, key: &str) {
    *counts.entry(key.to_string()).or_default() += 1;
}

fn count_down(counts: &mut IndexMap<String, usize>, key: &str) {
    if let Some(count) = counts.get_mut(key) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            counts.shift_remove(key);
        }
    }
}

static UPGRADES: LazyLock<Mutex<IndexMap<u64, Upgrades>>> = LazyLock::new(|| Mutex::new(IndexMap::new()));

fn release_scope_if_empty(upgrades: &mut IndexMap<u64, Upgrades>, scope: u64) {
    if upgrades.get(&scope).is_some_and(Upgrades::is_empty) {
        upgrades.shift_remove(&scope);
    }
}

#[doc(hidden)]
pub fn live_upgrade_scopes() -> Vec<u64> {
    lock(&UPGRADES).keys().copied().collect()
}

/// R9577000: which count refused a signed-in socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SocketsFull {
    Account,
    Address,
}

/// R9577000: one counted socket: a handshake of its address until it signs in, then its account's. Dropping
/// it releases the count, for a finished socket and for a handshake that never completed (axum drops the
/// upgrade callback then).
struct ConnectionSlot {
    scope: u64,
    address: String,
    /// Goes before an account's id in its key: `/ws/social`'s sockets are counted apart.
    door: Door,
    limits: SocketLimits,
    /// The account's key and the socket, once signed in.
    signed_in: Mutex<Option<(String, Socket)>>,
}

impl ConnectionSlot {
    /// A new handshake from `address`, or none when it holds as many as it may.
    fn claim(scope: u64, address: String, door: Door, limits: SocketLimits) -> Option<Arc<ConnectionSlot>> {
        let address = door.counted_as(address);
        let mut upgrades = lock(&UPGRADES);
        let entry = upgrades.entry(scope).or_default();
        if entry.handshakes.get(&address).copied().unwrap_or(0) >= limits.handshakes_per_address {
            release_scope_if_empty(&mut upgrades, scope);
            return None;
        }
        count_up(&mut entry.handshakes, &address);
        Some(Arc::new(ConnectionSlot {
            scope,
            address,
            door,
            limits,
            signed_in: Mutex::new(None),
        }))
    }

    /// Moves this socket from its address's handshakes to `account`'s sockets. A full count first gives up
    /// one of the account's own closed sockets, so a player who keeps reconnecting is never refused for the
    /// connections that dropped.
    fn sign_in(&self, account: &str, socket: &Socket) -> Result<(), SocketsFull> {
        let mut signed_in = lock(&self.signed_in);
        if signed_in.is_some() {
            return Ok(());
        }
        let account = self.door.counted_as(account.to_string());
        let mut upgrades = lock(&UPGRADES);
        let entry = upgrades.entry(self.scope).or_default();
        let held = entry.signed_in.get(&account).map_or(0, Vec::len);
        if held >= self.limits.connections_per_account && !entry.cut_closed(&account, |_| true) {
            return Err(SocketsFull::Account);
        }
        let at_address = entry.connections.get(&self.address).copied().unwrap_or(0);
        if at_address >= self.limits.connections_per_address
            && !entry.cut_closed(&account, |held| held.address == self.address)
        {
            return Err(SocketsFull::Address);
        }
        count_down(&mut entry.handshakes, &self.address);
        count_up(&mut entry.connections, &self.address);
        entry
            .signed_in
            .entry(account.clone())
            .or_default()
            .push(SignedIn {
                socket: socket.clone(),
                address: self.address.clone(),
            });
        *signed_in = Some((account, socket.clone()));
        Ok(())
    }
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        let signed_in = lock(&self.signed_in).take();
        let mut upgrades = lock(&UPGRADES);
        if let Some(entry) = upgrades.get_mut(&self.scope) {
            match &signed_in {
                // One already cut was released then.
                Some((account, socket)) => drop(entry.release(account, |held| held.socket == *socket)),
                None => count_down(&mut entry.handshakes, &self.address),
            }
        }
        release_scope_if_empty(&mut upgrades, self.scope);
    }
}

/// Lists `socket` for the shutdown drain, and ties it to the slot it signs in by.
fn register_client(slot: &Arc<ConnectionSlot>, socket: &Socket) {
    let _ = socket.inner.slot.set(Arc::downgrade(slot));
    lock(&UPGRADES)
        .entry(slot.scope)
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

    /// The key an address or an account is counted under.
    fn counted_as(self, key: String) -> String {
        match self {
            // Counted apart from the others, under a key of its own, so a person's idle tabs never take the
            // room a game's socket needs.
            Door::Social => format!("{SOCIAL_PATH} {key}"),
            Door::Match | Door::Watch | Door::Duos | Door::Battlegrounds => key,
        }
    }

    fn log_too_many(self, limit: usize) {
        match self {
            Door::Social => tracing::warn!(event = "ws.upgrade.too_many", path = SOCIAL_PATH, limit = limit),
            Door::Match | Door::Watch | Door::Duos | Door::Battlegrounds => {
                tracing::warn!(event = "ws.upgrade.too_many", limit = limit)
            }
        }
    }
}

struct Admitted {
    upgrade: WebSocketUpgrade,
    /// Held until the connection ends, which keeps this socket counted.
    slot: Arc<ConnectionSlot>,
    key: u64,
    uri: Uri,
    token: Option<String>,
    /// R10421003, R10637002: `/ws/battlegrounds` and `/ws/duos` alone read it.
    device_key: Option<String>,
    /// R7859004: `/ws/match` alone reads it.
    credential: MatchCredential,
}

/// §9.8: the checks every socket's upgrade makes, in order: origin (R162), the address's handshakes (R190,
/// R9577000), the upgrade, then the token. A refused one answers the response to send,
/// boxed for clippy's `result_large_err`.
async fn admit(
    app: &App,
    req: Request,
    options: &AttachOptions,
    door: Door,
) -> Result<Admitted, Box<Response>> {
    let allowed = options.allowed_origins.clone().unwrap_or_default();
    let trusted_proxy_hops = options.trusted_proxy_hops.unwrap_or(DEFAULT_TRUSTED_PROXY_HOPS);

    let (mut parts, _body) = req.into_parts();

    if !origin_allowed(&allowed, &parts.headers) {
        door.log_origin_refused(&parts.headers);
        return Err(Box::new(StatusCode::FORBIDDEN.into_response()));
    }

    let peer = parts
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip().to_string());
    let address = upgrade_address(&parts.headers, peer.as_deref(), trusted_proxy_hops);
    let key = app.upgrade_scope;
    let Some(slot) = ConnectionSlot::claim(key, address.clone(), door, options.limits) else {
        door.log_too_many(options.limits.handshakes_per_address);
        // No address in the log line: the count is the signal.
        return Err(Box::new(StatusCode::TOO_MANY_REQUESTS.into_response()));
    };

    let upgrade = match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
        Ok(upgrade) => upgrade,
        Err(rejection) => return Err(Box::new(rejection.into_response())),
    };
    let token = upgrade_token(&parts.headers);
    let device_key = offered_device_key(&parts.headers);
    let credential = match_credential(&parts.headers, &address);

    Ok(Admitted {
        upgrade: upgrade
            // §9.8: cap message and frame sizes to prevent unbounded buffering.
            .max_message_size(MAX_FRAME_BYTES)
            .max_frame_size(MAX_FRAME_BYTES)
            .read_buffer_size(WS_READ_BUFFER_BYTES)
            // Echo only the fixed name, never anything offered beside it.
            .protocols([WS_SUBPROTOCOL]),
        slot,
        key,
        uri: parts.uri,
        token,
        device_key,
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
        Err(refused) => return *refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        let (socket, pump) = socket_from_ws(ws);
        register_client(&slot, &socket);
        handle_match_socket(&app, &socket, &uri, credential).await;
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
        Err(refused) => return *refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        let (socket, frames) = Socket::channel();
        let listener = crate::social::watch::listen(&socket);
        let pumping = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(&slot, &socket);
        crate::social::watch::serve(&app, &socket, token, listener).await;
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
        Err(refused) => return *refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        let (socket, frames) = Socket::channel();
        let pumping = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(&slot, &socket);
        // Held until the connection ends; dropping it takes the socket off its account's list.
        let admitted = crate::social::live::serve(&app, &socket, token).await;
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
        device_key,
        token,
        ..
    } = match admit(&app, req, &options, Door::Duos).await {
        Ok(admitted) => admitted,
        Err(refused) => return *refused,
    };
    let match_id = query_param(&query_pairs(&uri), "matchId");

    upgrade.on_upgrade(move |ws| async move {
        let (socket, frames) = Socket::channel();
        let gate = crate::duos::ws::HelloGate::install(&socket);
        let pump = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(&slot, &socket);
        crate::duos::ws::handle_duos_socket(&app, &socket, gate, device_key, token, match_id).await;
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
        device_key,
        ..
    } = match admit(&app, req, &options, Door::Battlegrounds).await {
        Ok(admitted) => admitted,
        Err(refused) => return *refused,
    };

    upgrade.on_upgrade(move |ws| async move {
        let (socket, frames) = Socket::channel();
        let gate = crate::battlegrounds::ws::install(&socket);
        let pump = tokio::spawn(pump(ws, socket.clone(), frames));
        register_client(&slot, &socket);
        crate::battlegrounds::ws::serve(&app, &socket, gate, device_key, token).await;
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

    /// `scope`'s handshakes, signed-in sockets by address and signed-in sockets by account, all summed.
    fn counted(scope: u64) -> (usize, usize, usize) {
        let upgrades = lock(&UPGRADES);
        upgrades.get(&scope).map_or((0, 0, 0), |entry| {
            (
                entry.handshakes.values().sum(),
                entry.connections.values().sum(),
                entry.signed_in.values().map(Vec::len).sum(),
            )
        })
    }

    /// R9577000: a socket is counted once at every step, and nothing of it is left behind: signed in twice,
    /// dropped before it signs in, refused, or cut while its slot is still held.
    #[test]
    fn r9577000_a_socket_is_counted_once_from_its_handshake_to_its_end() {
        // No running `App`'s: those are counted up from the first.
        let scope = u64::MAX;
        let limits = SocketLimits {
            handshakes_per_address: 2,
            connections_per_address: 2,
            connections_per_account: 2,
        };
        let claim = |door| ConnectionSlot::claim(scope, "addr".to_string(), door, limits);
        let connect = |account: &str| {
            let slot = claim(Door::Match).expect("a handshake");
            let (socket, frames) = Socket::channel();
            let signed_in = slot.sign_in(account, &socket);
            (slot, socket, frames, signed_in)
        };

        let handshake = claim(Door::Match).expect("the first handshake");
        let dropped = claim(Door::Match).expect("the second handshake");
        assert!(claim(Door::Match).is_none(), "a third handshake");
        let social = claim(Door::Social).expect("a social one is counted apart");
        assert_eq!(counted(scope), (3, 0, 0));
        drop((dropped, social));
        assert_eq!(counted(scope), (1, 0, 0));

        let (first, first_socket, _frames, signed_in) = connect("ana");
        assert_eq!(signed_in, Ok(()));
        assert_eq!(
            first.sign_in("ana", &first_socket),
            Ok(()),
            "signing in again changes nothing"
        );
        assert_eq!(counted(scope), (1, 1, 1));
        let (second, _second_socket, _frames, signed_in) = connect("ana");
        assert_eq!(signed_in, Ok(()));
        assert_eq!(counted(scope), (1, 2, 2));

        // Full both ways: the account is told of its own limit, another of the address's, and both stay
        // handshakes until they are gone.
        let (refused, _, _, signed_in) = connect("ana");
        assert_eq!(signed_in, Err(SocketsFull::Account));
        assert_eq!(counted(scope), (2, 2, 2));
        drop(refused);
        let (refused, _, _, signed_in) = connect("bob");
        assert_eq!(signed_in, Err(SocketsFull::Address));
        drop(refused);
        assert_eq!(counted(scope), (1, 2, 2));

        // A closed socket gives its place to the account's next, not to another account's.
        first_socket.transport_closed();
        let (refused, _, _, signed_in) = connect("bob");
        assert_eq!(signed_in, Err(SocketsFull::Address));
        drop(refused);
        let (third, _, _, signed_in) = connect("ana");
        assert_eq!(signed_in, Ok(()));
        assert_eq!(counted(scope), (1, 2, 2));
        drop(first);
        assert_eq!(
            counted(scope),
            (1, 2, 2),
            "the cut socket was released once already"
        );
        drop(third);
        assert_eq!(counted(scope), (1, 1, 1));

        drop((handshake, second));
        assert_eq!(counted(scope), (0, 0, 0));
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
