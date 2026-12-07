//! B35–B42 (#936, `.fullsend/SPEC.md` S6) through `GET /ws/duos`: views, clocks, replay (§13.9).
//! Router served over in-memory pipes; bearer subprotocol (R1379000).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt, DuplexStream, ReadHalf, WriteHalf};
use tokio::sync::mpsc;
use tokio::time::Instant;

use jackioh_engine::config::{
    DECK_SIZE, DUOS_OWN_HEALTH, DUOS_PASS_COST, DUOS_POOL_HEALTH, Difficulty, UNIT_ZONES, duos_ai_team,
};
use jackioh_engine::wire::{DuosSeat, newest_shipped_set};
use jackioh_server::actor::guard::FLOOD_WINDOW_MS;
use jackioh_server::actor::protocol::SERVER_NONCE_PREFIX;
use jackioh_server::actor::ws_server::{Socket, SocketFrame, WS_CLOSE, WS_SUBPROTOCOL, bearer_protocol};
use jackioh_server::app::{App, now_ms, router};
use jackioh_server::config::{
    DISCONNECT_GRACE_MS, DUOS_AI_STEP_DELAY_MS, DUOS_MULLIGAN_CLOCK_MS, DUOS_ROUND_CLOCK_MS, JLORE_COOP_LOSS,
    JLORE_GAMES_DAILY_CAP, MALFORMED_FRAMES_PER_WINDOW, MATCH_ACTIONS_PER_SECOND, MATCH_CEILING_MS,
    MATCH_SERVER_ACTION_RETRY_MS, MAX_SAVED_DECKS, PING_RATE_LIMIT, PING_RATE_WINDOW_MS,
    REJECTION_ALERT_THRESHOLD, REJECTION_ALERT_WINDOW_MS, REMATCH_OFFER_TTL_MS, WATCH_HELLO_INTERVAL_MS,
};
use jackioh_server::db::store::CollectionEntry;
use jackioh_server::duos::registry;
use jackioh_server::duos::store::DuosActionRow;
use jackioh_server::economy::rewards::{GameMode, game_xp};
use jackioh_server::economy::store::{JloreGrant, JloreReason};

use super::ws_server::encode_query;
use crate::support::deps::{add_user, call, empty_test_app, record_logs};
use crate::support::engine::{PANIC_TEXT, install_panicking_plays};
use crate::support::store::{Account, account, fake, record_calls, uuid};

/// S6's socket.
const DUOS_PATH: &str = "/ws/duos";

/// The pipe's buffer each way. A reader task drains it continuously; the size only spares a burst
/// of views a wait.
const PIPE_BYTES: usize = 1 << 20;
/// How many times `settle` yields: enough for a frame to cross the pipe, the pump, the actor and back.
const SETTLE_YIELDS: usize = 256;
/// How far `wait_for` moves the paused clock between two looks.
const WAIT_STEP: Duration = Duration::from_millis(50);
/// How long a test waits for a frame the server answers at once (no timer stands between). Found
/// at the first look when all is well, so the clock does not move.
pub(super) const PROMPTLY: Duration = Duration::from_secs(1);

const TEXT: u8 = 0x1;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xA;
/// The close code a transport reports when the stream ends without a close frame.
const ABNORMAL_CLOSE: u16 = 1006;
/// R148's close for a match the socket may not have.
const CLOSE_NOT_FOUND: u16 = 4404;
/// The epoch-ms stamp a saved deck carries; nothing reads it back.
const SAVED_AT: i64 = 1_700_000_000_000;
/// A close frame that carried no code.
const NO_STATUS: u16 = 1005;
/// RFC 6455's policy violation: what a socket past its malformed budget is closed with (R835002).
const CLOSE_POLICY_VIOLATED: u16 = 1008;

// Time and numbers

/// Lets every task woken at this instant run.
pub(super) async fn settle() {
    for _ in 0..SETTLE_YIELDS {
        tokio::task::yield_now().await;
    }
}

/// A config duration, whichever integer type `config.rs` gives it.
pub(super) fn ms<T>(value: T) -> Duration
where
    u64: TryFrom<T>,
    <u64 as TryFrom<T>>::Error: std::fmt::Debug,
{
    Duration::from_millis(u64::try_from(value).expect("a duration fits a u64"))
}

/// A config number as an `i64`, whichever integer type `config.rs` gives it.
fn int<T>(value: T) -> i64
where
    i64: TryFrom<T>,
    <i64 as TryFrom<T>>::Error: std::fmt::Debug,
{
    i64::try_from(value).expect("a number fits an i64")
}

fn count<T>(value: T) -> usize
where
    usize: TryFrom<T>,
    <usize as TryFrom<T>>::Error: std::fmt::Debug,
{
    usize::try_from(value).expect("a count fits a usize")
}

/// The server's clock (`app::now_ms`, epoch ms) at a past instant of the paused clock.
fn epoch_at(at: Instant) -> i64 {
    let since = Instant::now().saturating_duration_since(at);
    now_ms() - i64::try_from(since.as_millis()).expect("a short span")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// The app served over in-memory pipes

/// The listener `axum::serve` accepts from: each pipe a test sends is a connection.
struct MemoryListener(mpsc::UnboundedReceiver<DuplexStream>);

impl axum::serve::Listener for MemoryListener {
    type Io = DuplexStream;
    type Addr = ();

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.0.recv().await {
            Some(stream) => (stream, ()),
            None => std::future::pending::<(DuplexStream, ())>().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(())
    }
}

/// The whole app (`app::router`) served over `MemoryListener`.
pub(super) struct Served {
    streams: mpsc::UnboundedSender<DuplexStream>,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for Served {
    fn drop(&mut self) {
        self.server.abort();
    }
}

pub(super) fn serve(app: &Arc<App>) -> Served {
    let (streams, incoming) = mpsc::unbounded_channel();
    let service = router(Arc::clone(app));
    let server = tokio::spawn(async move {
        axum::serve(MemoryListener(incoming), service)
            .await
            .expect("the listener serves");
    });
    Served { streams, server }
}

impl Served {
    /// The upgrade of `path` over a new pipe, `token` offered as a subprotocol beside `jackioh.v1`
    /// (R1379000); panics unless the server answers 101.
    pub(super) async fn connect(&self, path: &str, token: &str) -> WsClient {
        self.connect_offering(path, &[WS_SUBPROTOCOL, &bearer_protocol(token)])
            .await
            .0
    }

    /// Upgrades path_and_query over new pipe, asserting 101 response.
    pub(super) async fn connect_offering(
        &self,
        path_and_query: &str,
        protocols: &[&str],
    ) -> (WsClient, Option<String>) {
        let (stream, head) = self.handshake(path_and_query, protocols).await;
        assert!(
            head.starts_with("HTTP/1.1 101"),
            "the upgrade of {path_and_query} was not accepted: {head}"
        );
        let protocol = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("sec-websocket-protocol")
                .then(|| value.trim().to_string())
        });
        (WsClient::start(stream), protocol)
    }

    /// The status the server answers the upgrade of `path_and_query` with; the pipe is dropped after.
    pub(super) async fn upgrade_status(&self, path_and_query: &str, protocols: &[&str]) -> u16 {
        let (_stream, head) = self.handshake(path_and_query, protocols).await;
        head.split_whitespace()
            .nth(1)
            .and_then(|status| status.parse().ok())
            .unwrap_or_else(|| panic!("no status in {head}"))
    }

    /// Writes the upgrade of `path_and_query` over a new pipe and reads the head of the answer.
    async fn handshake(&self, path_and_query: &str, protocols: &[&str]) -> (DuplexStream, String) {
        let (mut stream, server_end) = tokio::io::duplex(PIPE_BYTES);
        self.streams.send(server_end).expect("the listener is serving");
        let mut request = format!(
            "GET {path_and_query} HTTP/1.1\r\nHost: test\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n"
        );
        if !protocols.is_empty() {
            request.push_str(&format!("Sec-WebSocket-Protocol: {}\r\n", protocols.join(", ")));
        }
        request.push_str("\r\n");
        stream
            .write_all(request.as_bytes())
            .await
            .expect("the handshake is written");
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            let read = stream
                .read(&mut byte)
                .await
                .expect("the server answers the handshake");
            assert_ne!(read, 0, "the server ended the connection during the handshake");
            head.push(byte[0]);
        }
        (stream, String::from_utf8_lossy(&head).into_owned())
    }
}

// A WebSocket client

#[derive(Default)]
struct Inbox {
    /// Every text frame, parsed, with the paused clock's instant it arrived at.
    frames: Vec<(Instant, Value)>,
    /// The server's close code, or 1006 once the stream ended without one.
    close: Option<u16>,
}

type Writer = Arc<tokio::sync::Mutex<Option<WriteHalf<DuplexStream>>>>;

/// One client connection. Its reader task records every frame and answers every ping.
pub(super) struct WsClient {
    writer: Writer,
    inbox: Arc<Mutex<Inbox>>,
    reader: tokio::task::JoinHandle<()>,
}

impl Drop for WsClient {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

/// One masked frame, as a client must send them. False when the pipe is gone.
async fn write_frame(write: &mut WriteHalf<DuplexStream>, opcode: u8, payload: &[u8]) -> bool {
    let mask = [0x12u8, 0x34, 0x56, 0x78];
    let mut frame = vec![0x80 | opcode];
    match payload.len() {
        n if n < 126 => frame.push(0x80 | u8::try_from(n).expect("a short length")),
        n if n <= 0xFFFF => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&u16::try_from(n).expect("a 16-bit length").to_be_bytes());
        }
        n => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&u64::try_from(n).expect("a 64-bit length").to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(i, byte)| byte ^ mask[i % 4]));
    write.write_all(&frame).await.is_ok()
}

/// The next frame as it stands on the wire (server frames are unmasked), or `None` at the end.
async fn read_frame<R: AsyncRead + Unpin>(read: &mut R) -> Option<(u8, Vec<u8>)> {
    let mut head = [0u8; 2];
    read.read_exact(&mut head).await.ok()?;
    let opcode = head[0] & 0x0F;
    let mut length = u64::from(head[1] & 0x7F);
    if length == 126 {
        let mut extended = [0u8; 2];
        read.read_exact(&mut extended).await.ok()?;
        length = u64::from(u16::from_be_bytes(extended));
    } else if length == 127 {
        let mut extended = [0u8; 8];
        read.read_exact(&mut extended).await.ok()?;
        length = u64::from_be_bytes(extended);
    }
    let mut payload = vec![0u8; usize::try_from(length).ok()?];
    read.read_exact(&mut payload).await.ok()?;
    Some((opcode, payload))
}

async fn pump(mut read: ReadHalf<DuplexStream>, writer: Writer, inbox: Arc<Mutex<Inbox>>) {
    loop {
        let Some((opcode, payload)) = read_frame(&mut read).await else {
            lock(&inbox).close.get_or_insert(ABNORMAL_CLOSE);
            return;
        };
        match opcode {
            TEXT => {
                let frame = serde_json::from_slice(&payload)
                    .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&payload).into_owned()));
                lock(&inbox).frames.push((Instant::now(), frame));
            }
            CLOSE => {
                let code = if payload.len() >= 2 {
                    u16::from_be_bytes([payload[0], payload[1]])
                } else {
                    NO_STATUS
                };
                lock(&inbox).close.get_or_insert(code);
                return;
            }
            PING => {
                let mut guard = writer.lock().await;
                if let Some(write) = guard.as_mut() {
                    write_frame(write, PONG, &payload).await;
                }
            }
            _ => {}
        }
    }
}

impl WsClient {
    fn start(stream: DuplexStream) -> WsClient {
        let (read, write) = tokio::io::split(stream);
        let writer: Writer = Arc::new(tokio::sync::Mutex::new(Some(write)));
        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let reader = tokio::spawn(pump(read, Arc::clone(&writer), Arc::clone(&inbox)));
        WsClient {
            writer,
            inbox,
            reader,
        }
    }

    pub(super) async fn send_text(&self, text: &str) {
        let mut guard = self.writer.lock().await;
        if let Some(write) = guard.as_mut() {
            write_frame(write, TEXT, text.as_bytes()).await;
        }
    }

    pub(super) async fn send_json(&self, value: Value) {
        self.send_text(&value.to_string()).await;
    }

    /// How many text frames have arrived: an index to read on from.
    pub(super) fn received(&self) -> usize {
        lock(&self.inbox).frames.len()
    }

    pub(super) fn frames(&self) -> Vec<Value> {
        lock(&self.inbox)
            .frames
            .iter()
            .map(|(_, frame)| frame.clone())
            .collect()
    }

    pub(super) fn timed(&self) -> Vec<(Instant, Value)> {
        lock(&self.inbox).frames.clone()
    }

    /// The frames of one `type` from index `from` on.
    pub(super) fn of_type_since(&self, from: usize, kind: &str) -> Vec<Value> {
        self.frames()
            .into_iter()
            .skip(from)
            .filter(|frame| frame["type"] == kind)
            .collect()
    }

    pub(super) fn of_type(&self, kind: &str) -> Vec<Value> {
        self.of_type_since(0, kind)
    }

    /// The server's close code, `Some(1006)` once the stream ended without one, `None` while open.
    pub(super) fn close_code(&self) -> Option<u16> {
        lock(&self.inbox).close
    }

    /// The first frame from index `from` on that `pred` takes, waiting up to `within` on the paused
    /// clock: `(index, instant it arrived, frame)`.
    pub(super) async fn wait_for(
        &self,
        from: usize,
        within: Duration,
        pred: impl Fn(&Value) -> bool,
    ) -> Option<(usize, Instant, Value)> {
        let deadline = Instant::now() + within;
        loop {
            settle().await;
            let found = lock(&self.inbox)
                .frames
                .iter()
                .enumerate()
                .skip(from)
                .find(|(_, (_, frame))| pred(frame))
                .map(|(index, (at, frame))| (index, *at, frame.clone()));
            if found.is_some() {
                return found;
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            tokio::time::sleep(WAIT_STEP.min(deadline - now)).await;
        }
    }

    /// Waits up to `within` for the connection to end.
    pub(super) async fn wait_closed(&self, within: Duration) -> Option<u16> {
        let deadline = Instant::now() + within;
        loop {
            settle().await;
            if let Some(code) = self.close_code() {
                return Some(code);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            tokio::time::sleep(WAIT_STEP.min(deadline - now)).await;
        }
    }

    /// The transport drops: no close frame, the server reads the end of the stream.
    pub(super) async fn hang_up(&self) {
        self.reader.abort();
        *self.writer.lock().await = None;
        settle().await;
    }
}

// Accounts and requests

pub(super) async fn api(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body).await;
    (status, body)
}

// A Duos match and its frames

fn hello(match_id: &str) -> Value {
    json!({ "type": "hello", "matchId": match_id })
}

/// R1379000: offers that carry no usable credential: none at all, the name alone, one that does not
/// decode, an empty one, and one the auth refuses.
pub(super) fn offers_without_a_credential() -> Vec<Vec<String>> {
    vec![
        vec![],
        vec![WS_SUBPROTOCOL.to_string()],
        vec![WS_SUBPROTOCOL.to_string(), "jackioh.bearer.!!!".to_string()],
        vec![WS_SUBPROTOCOL.to_string(), "jackioh.bearer.".to_string()],
        vec![WS_SUBPROTOCOL.to_string(), bearer_protocol("token-expired")],
    ]
}

/// R1379000, R148: what a socket with no usable credential gets: the one `forbidden` frame, "sign
/// in first", then 4401, no view, and `token` in no frame.
pub(super) async fn assert_refused_for_its_sign_in(client: &WsClient, token: &str) {
    let (_, _, refusal) = client
        .wait_for(0, PROMPTLY, |frame| {
            frame["type"] == "error" && frame["code"] == "forbidden"
        })
        .await
        .unwrap_or_else(|| panic!("no forbidden: {:?}", client.frames()));
    assert_eq!(refusal["message"], "sign in first", "{refusal}");
    assert_eq!(client.wait_closed(PROMPTLY).await, Some(WS_CLOSE.unauthorized));
    assert!(client.of_type("view").is_empty(), "{:?}", client.frames());
    let offered = bearer_protocol(token);
    for frame in client.frames() {
        let text = frame.to_string();
        assert!(!text.contains(token) && !text.contains(&offered), "{text}");
    }
}

fn action(nonce: &str, body: Value) -> Value {
    json!({ "type": "action", "nonce": nonce, "body": body })
}

fn ping(kind: &str, target: Value) -> Value {
    json!({ "type": "ping", "ping": kind, "target": target })
}

fn relayed(from: &str, kind: &str, target: &Value) -> Value {
    json!({ "type": "ping", "from": from, "ping": kind, "target": target })
}

fn concede() -> Value {
    json!({ "kind": "concede" })
}

fn duel(body: Value) -> Value {
    json!({ "kind": "duel", "body": body })
}

/// Whether a legal entry is the duel action of `ty`.
fn is_duel(entry: &Value, ty: &str) -> bool {
    entry["kind"] == "duel" && entry["body"]["type"] == ty
}

fn legal(frame: &Value) -> Vec<Value> {
    frame["legal"].as_array().cloned().unwrap_or_default()
}

/// A view frame's round, or -1 for any other frame.
fn round_of(frame: &Value) -> i64 {
    if frame["type"] == "view" {
        frame["view"]["round"].as_i64().unwrap_or(-1)
    } else {
        -1
    }
}

/// The cards in a `PlayerView`'s own hand.
fn hand_len(player_view: &Value) -> usize {
    player_view["you"]["hand"].as_array().map_or(0, Vec::len)
}

/// The instance ids of a `PlayerView`'s own hand.
fn hand_ids(player_view: &Value) -> Vec<String> {
    player_view["you"]["hand"]
        .as_array()
        .map(|cards| {
            cards
                .iter()
                .filter_map(|card| card["instanceId"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The first `DECK_SIZE` playable catalog cards `wanted` takes, in `catalog.json` order: a legal deck.
fn deck_where(wanted: impl Fn(&Value) -> bool) -> Vec<String> {
    jackioh_cards::register_all();
    let size = count(DECK_SIZE);
    let cards: Vec<String> = jackioh_cards::CATALOG
        .values()
        .map(|def| serde_json::to_value(def).expect("a card serializes"))
        .filter(|def| {
            def["token"] != json!(true)
                && !def["tags"]
                    .as_array()
                    .is_some_and(|tags| tags.contains(&json!("Token")))
        })
        .filter(|def| wanted(def))
        .filter_map(|def| def["id"].as_str().map(str::to_string))
        .take(size)
        .collect();
    assert_eq!(cards.len(), size, "the catalog holds a deck of them");
    cards
}

/// `owner` owns every card of `cards` and keeps them as their saved deck `deck_id`.
async fn save_deck(app: &Arc<App>, owner: &Account, deck_id: &str, cards: &[String]) {
    let rows: Vec<Value> = cards
        .iter()
        .map(|id| json!({ "cardId": id, "quantity": 1 }))
        .collect();
    let entries: Vec<CollectionEntry> = serde_json::from_value(Value::Array(rows)).expect("entries");
    let deck = serde_json::from_value(json!({
        "id": deck_id,
        "profileId": owner.id,
        "name": "co-op deck",
        "cards": cards,
        "portrait": null,
        "catalogVersion": jackioh_cards::catalog_version(),
        "createdAt": SAVED_AT,
        "updatedAt": SAVED_AT,
    }))
    .expect("a saved deck");
    let mut t = app.db.begin(None).await.expect("a transaction");
    t.collection_upsert_quantities(&owner.id, &entries)
        .await
        .expect("collection.upsertQuantities");
    t.decks_upsert(&deck, MAX_SAVED_DECKS as _)
        .await
        .expect("decks.upsert");
    t.commit().await.expect("the commit");
}

/// The text frames a test socket was sent since it was last drained, parsed.
fn drain(frames: &mut mpsc::Receiver<SocketFrame>) -> Vec<Value> {
    let mut out = Vec::new();
    while let Ok(frame) = frames.try_recv() {
        if let SocketFrame::Text(text) = frame {
            out.push(serde_json::from_str(&text).unwrap_or(Value::String(text)));
        }
    }
    out
}

fn views_in(frames: &[Value]) -> usize {
    frames.iter().filter(|frame| frame["type"] == "view").count()
}

/// The mulligan entry of `legal` that keeps the most cards.
fn keep_whole_hand(frame: &Value) -> Option<Value> {
    legal(frame)
        .into_iter()
        .filter(|entry| is_duel(entry, "mulligan"))
        .max_by_key(|entry| entry["body"]["keep"].as_array().map_or(0, Vec::len))
}

/// Whether a duel's `PlayerView` shows its viewer's mulligan answered: still in the mulligan with
/// `youReady`, or past it. B1: each duel is a normal 1v1 setup, so a duel whose two players have
/// answered leaves its mulligan at once; B2 holds back only main-phase actions until all four have.
fn mulligan_answered(player_view: &Value) -> bool {
    player_view["mulligan"]["youReady"] == json!(true)
        || (player_view["phase"].is_string() && player_view["phase"] != "mulligan")
}

fn last_view(client: &WsClient) -> Value {
    client
        .of_type("view")
        .last()
        .cloned()
        .expect("a view frame has arrived")
}

fn first_view(client: &WsClient) -> Value {
    client
        .of_type("view")
        .first()
        .cloned()
        .expect("a view frame has arrived")
}

/// Sends an action and answers the frame that settled it: its `ack` or its `error`.
async fn act(client: &WsClient, nonce: &str, body: Value) -> Value {
    let from = client.received();
    client.send_json(action(nonce, body)).await;
    client
        .wait_for(from, PROMPTLY, |frame| {
            (frame["type"] == "ack" || frame["type"] == "error") && frame["nonce"] == nonce
        })
        .await
        .map(|(_, _, frame)| frame)
        .unwrap_or_else(|| panic!("nothing answered {nonce}: {:?}", client.frames()))
}

/// A Duos match made by its humans over HTTP; nobody connected yet.
struct Duos {
    app: Arc<App>,
    served: Served,
    host: Account,
    guest: Account,
    outsider: Account,
    match_id: String,
}

async fn duos(difficulty: &str) -> Duos {
    duos_with(difficulty, None, None, None).await
}

/// A Duos match whose host brings `host_deck` and whose guest brings `guest_deck` as saved decks
/// (each dealt at random when `None`), dealt from `seed` when one is given (R143: the test app is in
/// end-to-end mode, which takes a room's seed), else from a fresh one.
async fn duos_with(
    difficulty: &str,
    host_deck: Option<Vec<String>>,
    guest_deck: Option<Vec<String>>,
    seed: Option<&str>,
) -> Duos {
    jackioh_cards::register_all();
    let app = empty_test_app().await;
    let host = account(&app, 1, "Hana").await;
    let guest = account(&app, 2, "Gus").await;
    let outsider = account(&app, 3, "Otto").await;
    let mut room = match &host_deck {
        Some(cards) => {
            let deck_id = uuid(800);
            save_deck(&app, &host, &deck_id, cards).await;
            json!({ "difficulty": difficulty, "deckId": deck_id })
        }
        None => json!({ "difficulty": difficulty, "random": true }),
    };
    if let Some(seed) = seed {
        room["seed"] = json!(seed);
    }
    let guest_choice = match &guest_deck {
        Some(cards) => {
            let deck_id = uuid(801);
            save_deck(&app, &guest, &deck_id, cards).await;
            json!({ "deckId": deck_id })
        }
        None => json!({ "random": true }),
    };
    let (status, created) = api(&app, "POST", "/api/duos/rooms", &host.token, room).await;
    assert_eq!(status, 201, "{created}");
    let code = created["code"].as_str().expect("a room code").to_string();
    let (status, joined) = api(
        &app,
        "POST",
        &format!("/api/duos/rooms/{code}/join"),
        &guest.token,
        guest_choice,
    )
    .await;
    assert_eq!(status, 200, "{joined}");
    let match_id = joined["matchId"].as_str().expect("a match id").to_string();
    let served = serve(&app);
    Duos {
        app,
        served,
        host,
        guest,
        outsider,
        match_id,
    }
}

impl Duos {
    /// `who`'s socket, said hello, with its first view in.
    async fn seat(&self, who: &Account) -> WsClient {
        let client = self.served.connect(DUOS_PATH, &who.token).await;
        client.send_json(hello(&self.match_id)).await;
        client
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
            .await
            .unwrap_or_else(|| panic!("hello pushed no view: {:?}", client.frames()));
        client
    }

    /// Waits for the quiet window: both AI seats have answered their mulligans, before the
    /// mulligan clock could have answered them. Answers the instant the human saw it.
    async fn ai_mulligans_answered(&self, human: &WsClient) -> Instant {
        let within = ms(DUOS_MULLIGAN_CLOCK_MS) - Duration::from_millis(1);
        let (_, at, _) = human
            .wait_for(0, within, |frame| {
                frame["type"] == "view"
                    && frame["view"]["own"]["mulligan"]["opponentReady"] == true
                    && frame["view"]["teammate"]["mulligan"]["opponentReady"] == true
            })
            .await
            .unwrap_or_else(|| {
                panic!(
                    "the AI seats never answered their mulligans: {:?}",
                    human.frames()
                )
            });
        settle().await;
        at
    }

    /// The human keeps their whole opening hand.
    async fn keep(&self, human: &WsClient, nonce: &str) {
        let keep = keep_whole_hand(&last_view(human)).expect("the human owes a mulligan");
        let answer = act(human, nonce, keep).await;
        assert_eq!(answer["type"], "ack", "{answer}");
    }

    /// The match's log as the store holds it.
    async fn logged(&self) -> Vec<DuosActionRow> {
        let mut t = self.app.db.begin(None).await.expect("a transaction");
        let log = t.duos_actions(&self.match_id).await.expect("the log");
        t.commit().await.expect("the commit");
        log
    }

    /// Both people concede (B11), which ends the game: its replay opens (§13.9).
    async fn concede_both(&self, a1: &WsClient, a2: &WsClient) {
        for (client, nonce) in [(a1, "a1-concede"), (a2, "a2-concede")] {
            let answer = act(client, nonce, concede()).await;
            assert_eq!(answer["type"], "ack", "{answer}");
        }
        settle().await;
    }

    async fn replay(&self, who: &Account) -> Value {
        let (status, body) = api(
            &self.app,
            "GET",
            &format!("/api/duos/matches/{}/replay", self.match_id),
            &who.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        body
    }

    async fn steps(&self, who: &Account) -> Vec<Value> {
        self.replay(who).await["steps"]
            .as_array()
            .cloned()
            .expect("a replay's steps")
    }

    async fn live(&self, who: &Account) -> Value {
        let (status, body) = api(&self.app, "GET", "/api/duos/live", &who.token, Value::Null).await;
        assert_eq!(status, 200, "{body}");
        body["matchId"].clone()
    }
}

// B35 — hello, applied and refused actions

mod b35_the_socket {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b35_hello_pushes_each_humans_seat_view_and_legal_actions_before_anything_is_played() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;

        for (client, seat) in [(&a1, "a1"), (&a2, "a2")] {
            let frame = first_view(client);
            let view = &frame["view"];
            assert_eq!(view["seat"], seat, "{view}");
            assert_eq!(view["team"]["team"], "a", "{view}");
            assert_eq!(view["enemy"]["team"], "b", "{view}");
            // Team A is P1 in both duels; the teammate's own view is from the teammate's seat.
            assert_eq!(view["own"]["viewer"], "p1", "{view}");
            assert_eq!(view["teammate"]["viewer"], "p1", "{view}");
            // B2: no round until all four mulligans are in.
            assert_eq!(view["round"], json!(0), "{view}");
            assert!(view["result"].is_null(), "{view}");
            // B12: the humans' team plays DUOS_HUMAN_TEAM's rules.
            assert_eq!(view["team"]["pool"], json!(DUOS_POOL_HEALTH), "{view}");
            assert_eq!(view["team"]["poolCap"], json!(DUOS_POOL_HEALTH), "{view}");
            assert_eq!(view["team"]["passCost"], json!(DUOS_PASS_COST), "{view}");
            assert_eq!(
                view["team"]["sides"],
                json!([
                    { "own": DUOS_OWN_HEALTH, "spent": false },
                    { "own": DUOS_OWN_HEALTH, "spent": false },
                ]),
                "{view}"
            );
            let offered = legal(&frame);
            assert!(offered.contains(&concede()), "{frame}");
            assert!(offered.iter().any(|entry| is_duel(entry, "mulligan")), "{frame}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b33_the_ai_team_plays_by_duos_ai_team_of_the_rooms_difficulty() {
        for (difficulty, tier) in [
            ("easy", Difficulty::Easy),
            ("medium", Difficulty::Medium),
            ("hard", Difficulty::Hard),
        ] {
            let h = duos(difficulty).await;
            let a1 = h.seat(&h.host).await;
            let rules = duos_ai_team(tier);

            let view = first_view(&a1)["view"].clone();

            let enemy = &view["enemy"];
            assert_eq!(enemy["pool"], json!(rules.pool_health), "{difficulty}: {enemy}");
            assert_eq!(
                enemy["poolCap"],
                json!(rules.pool_health),
                "{difficulty}: {enemy}"
            );
            assert_eq!(enemy["passCost"], json!(rules.pass_cost), "{difficulty}: {enemy}");
            for side in enemy["sides"].as_array().expect("the enemy's sides") {
                assert_eq!(side["own"], json!(rules.own_health), "{difficulty}: {enemy}");
                assert_eq!(side["spent"], json!(false), "{difficulty}: {enemy}");
            }
            // B23: what the enemy team has ended and passed is not shown.
            assert_eq!(enemy["ended"], json!([false, false]), "{difficulty}: {enemy}");
            assert_eq!(enemy["passesLeft"], json!([0, 0]), "{difficulty}: {enemy}");
            // The humans' rules do not move with the difficulty.
            assert_eq!(view["team"]["pool"], json!(DUOS_POOL_HEALTH), "{difficulty}");
            assert_eq!(view["team"]["passCost"], json!(DUOS_PASS_COST), "{difficulty}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b35_an_applied_action_is_acked_to_its_sender_and_pushes_fresh_views_to_both_humans() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let (a1_from, a2_from) = (a1.received(), a2.received());
        let keep = keep_whole_hand(&last_view(&a1)).expect("A1 owes its mulligan");

        let answer = act(&a1, "a1-keep", keep).await;

        assert_eq!(answer["type"], "ack", "{answer}");
        assert_eq!(answer["nonce"], "a1-keep");
        assert!(answer["seq"].is_number(), "{answer}");
        settle().await;
        let mine = a1.of_type_since(a1_from, "view");
        let theirs = a2.of_type_since(a2_from, "view");
        let mine = mine.last().expect("A1 got a fresh view");
        let theirs = theirs.last().expect("A2 got a fresh view");
        assert!(mulligan_answered(&mine["view"]["own"]), "{mine}");
        assert!(
            !legal(mine).iter().any(|entry| is_duel(entry, "mulligan")),
            "{mine}"
        );
        // A2 sees its teammate's duel from the teammate's seat: A1 has answered.
        assert!(mulligan_answered(&theirs["view"]["teammate"]), "{theirs}");
        assert!(
            legal(theirs).iter().any(|entry| is_duel(entry, "mulligan")),
            "A2 still owes its own: {theirs}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn b35_an_illegal_action_answers_illegal_action_with_its_nonce_and_changes_nothing() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let logged = h.logged().await.len();
        let (a1_from, a2_from) = (a1.received(), a2.received());

        for (nonce, body) in [
            // B2: no main-phase action before the round opens.
            ("early-end", duel(json!({ "type": "endTurn" }))),
            // B19: a pass names a card in the passer's hand.
            (
                "ghost-pass",
                json!({ "kind": "pass", "instanceId": "no-such-card" }),
            ),
        ] {
            let answer = act(&a1, nonce, body).await;
            assert_eq!(answer["type"], "error", "{nonce}: {answer}");
            assert_eq!(answer["code"], "illegal_action", "{nonce}: {answer}");
            assert_eq!(answer["nonce"], nonce, "{answer}");
        }

        settle().await;
        assert!(a1.of_type_since(a1_from, "ack").is_empty());
        assert!(
            a2.of_type_since(a2_from, "view").is_empty(),
            "nothing changed for the teammate"
        );
        assert!(
            legal(&last_view(&a1))
                .iter()
                .any(|entry| is_duel(entry, "mulligan")),
            "A1 still owes its mulligan"
        );
        assert_eq!(h.logged().await.len(), logged, "nothing was logged");
    }

    #[tokio::test(start_paused = true)]
    async fn b35_b10_a_duel_concede_or_a_draw_offer_is_refused_as_illegal() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let a2_from = a2.received();

        for (nonce, body) in [
            ("duel-concede", duel(json!({ "type": "concede" }))),
            ("draw-offer", duel(json!({ "type": "offerDraw" }))),
            (
                "draw-answer",
                duel(json!({ "type": "answerDraw", "accept": true })),
            ),
        ] {
            let answer = act(&a1, nonce, body).await;
            assert_eq!(answer["type"], "error", "{nonce}: {answer}");
            assert_eq!(answer["code"], "illegal_action", "{nonce}: {answer}");
        }

        settle().await;
        assert!(a2.of_type_since(a2_from, "view").is_empty());
        let view = last_view(&a1);
        assert!(view["view"]["result"].is_null(), "{view}");
        assert!(view["view"]["concedeOfferedBy"].is_null(), "{view}");
    }

    #[tokio::test(start_paused = true)]
    async fn b35_a_frame_that_is_no_message_answers_malformed_and_changes_nothing() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let (a1_from, a2_from) = (a1.received(), a2.received());

        a1.send_text("this is not json").await;
        a1.send_json(json!({ "type": "action", "nonce": "no-body" }))
            .await;
        a1.send_json(json!({ "type": "teleport" })).await;
        settle().await;

        let errors = a1.of_type_since(a1_from, "error");
        assert_eq!(errors.len(), 3, "{errors:?}");
        for error in &errors {
            assert_eq!(error["code"], "malformed", "{error}");
        }
        assert!(a1.of_type_since(a1_from, "ack").is_empty());
        assert!(a2.of_type_since(a2_from, "view").is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn b35_a_hello_for_a_match_the_caller_holds_no_seat_in_gets_no_view() {
        let h = duos("easy").await;
        let outsider = h.served.connect(DUOS_PATH, &h.outsider.token).await;
        outsider.send_json(hello(&h.match_id)).await;
        let host = h.served.connect(DUOS_PATH, &h.host.token).await;
        host.send_json(hello(&uuid(999))).await;

        for client in [&outsider, &host] {
            let view = client
                .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
                .await;
            assert!(view.is_none(), "{:?}", client.frames());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b35_an_uppercase_hello_match_id_attaches_to_the_running_actor() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let upper = h.match_id.to_ascii_uppercase();
        assert_ne!(upper, h.match_id, "no hex letters to uppercase");
        let from = a1.received();
        let guest = h.served.connect(DUOS_PATH, &h.guest.token).await;
        guest.send_json(hello(&upper)).await;
        let (_, _, view) = guest
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
            .await
            .expect("the guest's view on the running actor");
        assert_eq!(view["view"]["seat"], "a2", "{view}");
        a1.wait_for(from, PROMPTLY, |frame| {
            frame["type"] == "teammate" && frame["connected"] == true && frame["aiPlaying"] == false
        })
        .await
        .unwrap_or_else(|| {
            panic!(
                "the host was never told its teammate connected: {:?}",
                a1.frames()
            )
        });
    }

    #[tokio::test(start_paused = true)]
    async fn b35_an_uppercase_match_id_query_param_attaches_to_the_running_actor() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let upper = h.match_id.to_ascii_uppercase();
        assert_ne!(upper, h.match_id, "no hex letters to uppercase");
        let from = a1.received();
        let (guest, _) = h
            .served
            .connect_offering(
                &format!("{DUOS_PATH}?matchId={}", encode_query(&upper)),
                &[WS_SUBPROTOCOL, &bearer_protocol(&h.guest.token)],
            )
            .await;
        guest.send_json(json!({ "type": "hello" })).await;
        let (_, _, view) = guest
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
            .await
            .expect("the guest's view on the running actor");
        assert_eq!(view["view"]["seat"], "a2", "{view}");
        a1.wait_for(from, PROMPTLY, |frame| {
            frame["type"] == "teammate" && frame["connected"] == true && frame["aiPlaying"] == false
        })
        .await
        .unwrap_or_else(|| {
            panic!(
                "the host was never told its teammate connected: {:?}",
                a1.frames()
            )
        });
    }
}

// B36 — the AI seats act

mod b36_the_ai_seats {
    use super::*;

    /// The deal the AI team's round is played on: one fixed game, so a run can be played again.
    const B36_SEED: &str = "seed-b36";

    #[tokio::test(start_paused = true)]
    async fn b36_the_ai_seats_answer_their_own_mulligans_before_the_mulligan_clock_and_leave_the_humans_theirs()
     {
        let h = duos("easy").await;
        let started = Instant::now();
        let a1 = h.seat(&h.host).await;

        let at = h.ai_mulligans_answered(&a1).await;

        assert!(at < started + ms(DUOS_MULLIGAN_CLOCK_MS));
        let frame = last_view(&a1);
        assert_eq!(frame["view"]["round"], json!(0), "{frame}");
        assert!(
            legal(&frame).iter().any(|entry| is_duel(entry, "mulligan")),
            "{frame}"
        );
    }

    /// First view of round reached by a1 (DUOS_PROMPT_CLOCK_MS, §13.3, R456).
    async fn round_reached(
        a1: &WsClient,
        a2: &WsClient,
        from: usize,
        round: i64,
        within: Duration,
        acted: &mut BTreeMap<Instant, usize>,
    ) -> Option<(usize, Instant)> {
        let deadline = Instant::now() + within;
        loop {
            settle().await;
            let reached = a1
                .timed()
                .iter()
                .enumerate()
                .skip(from)
                .find(|(_, (_, frame))| round_of(frame) >= round)
                .map(|(index, (at, _))| (index, *at));
            if reached.is_some() {
                return reached;
            }
            let mut moved = false;
            for (client, seat) in [(a1, "a1"), (a2, "a2")] {
                let offered = legal(&last_view(client));
                let Some(body) = offered
                    .iter()
                    .find(|entry| is_duel(entry, "answer"))
                    .or_else(|| offered.iter().find(|entry| is_duel(entry, "endTurn")))
                    .cloned()
                else {
                    continue;
                };
                let taken: usize = acted.values().sum();
                *acted.entry(Instant::now()).or_default() += 1;
                let answer = act(client, &format!("{seat}-{taken}"), body).await;
                assert_eq!(answer["type"], "ack", "{answer}");
                moved = true;
            }
            if moved {
                continue;
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            tokio::time::sleep(WAIT_STEP.min(deadline - now)).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b36_the_ai_team_plays_its_round_a_step_at_a_time_and_hands_it_back_before_the_round_clock() {
        let h = duos_with("easy", None, None, Some(B36_SEED)).await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        h.keep(&a1, "a1-keep").await;
        h.keep(&a2, "a2-keep").await;
        a1.wait_for(0, PROMPTLY, |frame| round_of(frame) >= 1)
            .await
            .expect("round 1 opens once all four mulligans are in");
        let round_clock = ms(DUOS_ROUND_CLOCK_MS);
        let mut acted: BTreeMap<Instant, usize> = BTreeMap::new();

        let (r2_index, r2_at) = round_reached(&a1, &a2, 0, 2, round_clock + PROMPTLY, &mut acted)
            .await
            .unwrap_or_else(|| panic!("round 2, the AI team's, never opened: {}", last_view(&a1)));
        let (r3_index, r3_at) = round_reached(&a1, &a2, r2_index, 3, round_clock, &mut acted)
            .await
            .unwrap_or_else(|| {
                panic!(
                    "the AI team did not end its round before the round clock would: {}",
                    last_view(&a1)
                )
            });

        assert!(r3_at < r2_at + round_clock);
        // One action per DUOS_AI_STEP_DELAY_MS: never more than one per AI seat at one instant, the
        // views the people's own actions caused aside.
        let mut per_instant: BTreeMap<Instant, usize> = BTreeMap::new();
        for (at, frame) in &a1.timed()[r2_index + 1..r3_index.max(r2_index + 1)] {
            if round_of(frame) == 2 {
                *per_instant.entry(*at).or_default() += 1;
            }
        }
        for (at, views) in &mut per_instant {
            *views = views.saturating_sub(acted.get(at).copied().unwrap_or(0));
        }
        assert!(
            per_instant.values().all(|views| *views <= 2),
            "the AI acted in bursts: {per_instant:?}"
        );
    }
}

// B37 — a human gone past the grace

mod b37_the_disconnect_takeover {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b37_a_human_gone_past_the_grace_is_played_by_the_ai_shown_to_the_teammate_and_handed_back_on_reconnect()
     {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        settle().await;
        let from = a2.received();
        let dropped = Instant::now();
        a1.hang_up().await;
        let grace = ms(DISCONNECT_GRACE_MS);

        let (taken_index, taken_at, taken) = a2
            .wait_for(from, grace + PROMPTLY, |frame| {
                frame["type"] == "teammate" && frame["aiPlaying"] == true
            })
            .await
            .unwrap_or_else(|| panic!("A2 was never told the AI took A1 over: {:?}", a2.frames()));

        assert!(taken_at >= dropped + grace, "not before the grace has run");
        assert_eq!(taken["connected"], json!(false), "{taken}");
        for frame in a2.frames()[from..taken_index]
            .iter()
            .filter(|frame| frame["type"] == "teammate")
        {
            assert_eq!(
                frame["aiPlaying"],
                json!(false),
                "the AI took over early: {frame}"
            );
        }
        // The team never loses to a disconnect.
        assert!(last_view(&a2)["view"]["result"].is_null());

        let back = h.served.connect(DUOS_PATH, &h.host.token).await;
        let from = a2.received();
        back.send_json(hello(&h.match_id)).await;
        let (_, _, view) = back
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
            .await
            .expect("A1's view on its return");
        assert_eq!(view["view"]["seat"], "a1");
        a2.wait_for(from, PROMPTLY, |frame| {
            frame["type"] == "teammate" && frame["connected"] == true && frame["aiPlaying"] == false
        })
        .await
        .unwrap_or_else(|| panic!("A2 was never told A1 is back: {:?}", a2.frames()));
        assert!(last_view(&a2)["view"]["result"].is_null());
    }

    #[tokio::test(start_paused = true)]
    async fn b37_the_teammate_is_shown_the_grace_deadline_of_the_seat_that_dropped() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        settle().await;
        let from = a2.received();
        let dropped_ms = now_ms();

        a1.hang_up().await;

        let (_, _, clock) = a2
            .wait_for(from, PROMPTLY, |frame| {
                frame["type"] == "clock" && !frame["graceDeadlines"]["a1"].is_null()
            })
            .await
            .unwrap_or_else(|| panic!("no clock frame named A1's grace: {:?}", a2.frames()));
        assert_eq!(
            clock["graceDeadlines"]["a1"],
            json!(dropped_ms + int(DISCONNECT_GRACE_MS)),
            "{clock}"
        );
        assert!(clock["graceDeadlines"]["a2"].is_null(), "{clock}");
    }
}

// B38 — the round clock

mod b38_the_round_clock {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b38_a_round_its_seats_leave_open_is_closed_by_the_round_clock() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        h.keep(&a1, "a1-keep").await;
        h.keep(&a2, "a2-keep").await;
        let (r1_index, r1_at, r1) = a1
            .wait_for(0, PROMPTLY, |frame| round_of(frame) >= 1)
            .await
            .expect("round 1 opens once all four mulligans are in");
        let both_open = r1["view"]["team"]["ended"] == json!([false, false]);
        let clock = ms(DUOS_ROUND_CLOCK_MS);
        let slack = ms(DUOS_AI_STEP_DELAY_MS) * 4;

        // Neither human does anything more.
        let (_, r2_at, _) = a1
            .wait_for(r1_index, clock + slack, |frame| round_of(frame) >= 2)
            .await
            .expect("the round clock closes round 1");

        assert!(r2_at <= r1_at + clock + slack);
        if both_open {
            assert!(
                r2_at >= r1_at + clock,
                "the round closed before its clock ran out"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b38_the_clock_frame_names_the_round_deadline() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let from = a1.received();
        h.keep(&a1, "a1-keep").await;
        h.keep(&a2, "a2-keep").await;
        let (_, opened_at, _) = a1
            .wait_for(from, PROMPTLY, |frame| round_of(frame) >= 1)
            .await
            .expect("round 1 opens once all four mulligans are in");
        let deadline = epoch_at(opened_at) + int(DUOS_ROUND_CLOCK_MS);

        let clock = a1
            .wait_for(from, PROMPTLY, |frame| {
                frame["type"] == "clock" && frame["roundDeadline"] == json!(deadline)
            })
            .await;

        assert!(
            clock.is_some(),
            "no clock frame named {deadline}: {:?}",
            a1.of_type_since(from, "clock")
        );
    }
}

// B39 — pings

mod b39_pings {
    use super::*;

    fn at_hero(duel: i64, side: &str) -> Value {
        json!({ "duel": duel, "at": "hero", "side": side })
    }

    #[tokio::test(start_paused = true)]
    async fn b39_a_ping_is_relayed_to_the_teammate_alone_stamped_with_the_senders_seat() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let (a1_from, a2_from) = (a1.received(), a2.received());
        let target = at_hero(0, "p2");

        a1.send_json(ping("thumbsUp", target.clone())).await;
        settle().await;

        assert_eq!(
            a2.of_type_since(a2_from, "ping"),
            vec![relayed("a1", "thumbsUp", &target)]
        );
        assert!(
            a1.of_type_since(a1_from, "ping").is_empty(),
            "the sender gets no echo"
        );
        assert!(a1.of_type_since(a1_from, "error").is_empty());

        // And the other way, A2's own hand named in its own duel.
        let back = json!({ "duel": 1, "at": "hand", "side": "p1", "index": 0 });
        let a1_from = a1.received();
        a2.send_json(ping("careful", back.clone())).await;
        settle().await;
        assert_eq!(
            a1.of_type_since(a1_from, "ping"),
            vec![relayed("a2", "careful", &back)]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn b39_every_ping_kind_and_target_shape_is_relayed() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let own_hand = hand_len(&last_view(&a1)["view"]["own"]);
        assert!(own_hand > 0, "A1 holds an opening hand");
        let last_lane = int(UNIT_ZONES) - 1;
        let pings = [
            ("thumbsUp", at_hero(0, "p1")),
            (
                "thumbsDown",
                json!({ "duel": 1, "at": "unit", "side": "p2", "lane": 0 }),
            ),
            (
                "portal",
                json!({ "duel": 0, "at": "backrow", "side": "p1", "lane": last_lane }),
            ),
            (
                "careful",
                json!({ "duel": 0, "at": "hand", "side": "p1", "index": own_hand - 1 }),
            ),
            (
                "killThis",
                json!({ "duel": 1, "at": "unit", "side": "p2", "lane": last_lane }),
            ),
        ];
        assert!(pings.len() <= count(PING_RATE_LIMIT));
        let a2_from = a2.received();

        for (kind, target) in &pings {
            a1.send_json(ping(kind, target.clone())).await;
        }
        settle().await;

        let expected: Vec<Value> = pings
            .iter()
            .map(|(kind, target)| relayed("a1", kind, target))
            .collect();
        assert_eq!(a2.of_type_since(a2_from, "ping"), expected);
    }

    #[tokio::test(start_paused = true)]
    async fn b39_a_ping_of_the_wrong_shape_is_dropped() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let (a1_from, a2_from) = (a1.received(), a2.received());
        let zones = int(UNIT_ZONES);

        for bad in [
            ping("wave", at_hero(0, "p1")),
            json!({ "type": "ping", "ping": "thumbsUp" }),
            ping("thumbsUp", at_hero(2, "p1")),
            ping("thumbsUp", at_hero(0, "p3")),
            ping("thumbsUp", json!({ "duel": 0, "at": "graveyard", "side": "p1" })),
            ping("thumbsUp", json!({ "duel": 0, "at": "unit", "side": "p1" })),
            ping(
                "thumbsUp",
                json!({ "duel": 0, "at": "unit", "side": "p1", "lane": zones }),
            ),
            ping(
                "thumbsUp",
                json!({ "duel": 0, "at": "backrow", "side": "p2", "lane": -1 }),
            ),
        ] {
            a1.send_json(bad).await;
        }
        settle().await;

        assert!(
            a2.of_type_since(a2_from, "ping").is_empty(),
            "{:?}",
            a2.of_type_since(a2_from, "ping")
        );
        assert!(a1.of_type_since(a1_from, "ping").is_empty());
        assert!(a2.of_type_since(a2_from, "view").is_empty());

        // The socket still relays a good one, once any window the bad ones filled has passed.
        tokio::time::sleep(ms(PING_RATE_WINDOW_MS) + Duration::from_millis(1)).await;
        a1.send_json(ping("thumbsUp", at_hero(0, "p1"))).await;
        settle().await;
        assert_eq!(a2.of_type_since(a2_from, "ping").len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn b39_pings_past_the_rate_limit_are_dropped_silently_until_the_window_passes() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let (a1_from, a2_from) = (a1.received(), a2.received());
        let limit = count(PING_RATE_LIMIT);

        for _ in 0..limit + 2 {
            a1.send_json(ping("careful", at_hero(0, "p2"))).await;
        }
        settle().await;

        assert_eq!(a2.of_type_since(a2_from, "ping").len(), limit);
        assert!(a1.of_type_since(a1_from, "error").is_empty(), "dropped silently");

        tokio::time::sleep(ms(PING_RATE_WINDOW_MS) + Duration::from_millis(1)).await;
        a1.send_json(ping("careful", at_hero(0, "p2"))).await;
        settle().await;
        assert_eq!(a2.of_type_since(a2_from, "ping").len(), limit + 1);
        assert!(a1.of_type_since(a1_from, "error").is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn b39_a_hand_target_on_the_enemy_side_or_past_the_hand_is_dropped() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let frame = last_view(&a1);
        let own_hand = hand_len(&frame["view"]["own"]);
        let mate_hand = hand_len(&frame["view"]["teammate"]);
        assert!(own_hand > 0 && mate_hand > 0, "both humans hold opening hands");
        let a2_from = a2.received();

        for target in [
            json!({ "duel": 0, "at": "hand", "side": "p2", "index": 0 }),
            json!({ "duel": 1, "at": "hand", "side": "p2", "index": 0 }),
            json!({ "duel": 0, "at": "hand", "side": "p1", "index": own_hand }),
            json!({ "duel": 1, "at": "hand", "side": "p1", "index": mate_hand }),
        ] {
            a1.send_json(ping("killThis", target)).await;
        }
        settle().await;
        assert!(
            a2.of_type_since(a2_from, "ping").is_empty(),
            "{:?}",
            a2.of_type_since(a2_from, "ping")
        );

        tokio::time::sleep(ms(PING_RATE_WINDOW_MS) + Duration::from_millis(1)).await;
        let kept = [
            json!({ "duel": 0, "at": "hand", "side": "p1", "index": own_hand - 1 }),
            json!({ "duel": 1, "at": "hand", "side": "p1", "index": mate_hand - 1 }),
        ];
        for target in &kept {
            a1.send_json(ping("portal", target.clone())).await;
        }
        settle().await;
        let expected: Vec<Value> = kept
            .iter()
            .map(|target| relayed("a1", "portal", target))
            .collect();
        assert_eq!(a2.of_type_since(a2_from, "ping"), expected);
    }

    #[tokio::test(start_paused = true)]
    async fn b39_pings_never_enter_a_view_the_action_log_or_the_replay() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let logged = h.logged().await.len();
        let (a1_from, a2_from) = (a1.received(), a2.received());

        for _ in 0..2 {
            a1.send_json(ping("killThis", at_hero(0, "p2"))).await;
            a2.send_json(ping("killThis", at_hero(1, "p2"))).await;
        }
        settle().await;

        assert_eq!(
            a2.of_type_since(a2_from, "ping").len(),
            2,
            "the pings were relayed"
        );
        assert_eq!(
            a1.of_type_since(a1_from, "ping").len(),
            2,
            "the pings were relayed"
        );
        assert!(
            a1.of_type_since(a1_from, "view").is_empty(),
            "a ping pushes no view"
        );
        assert!(
            a2.of_type_since(a2_from, "view").is_empty(),
            "a ping pushes no view"
        );
        assert!(a1.of_type_since(a1_from, "ack").is_empty(), "a ping is no action");
        let log = h.logged().await;
        assert_eq!(log.len(), logged, "a ping is never logged");
        for row in &log {
            assert!(!row.action.to_string().contains("killThis"), "{:?}", row.action);
        }
        assert!(!last_view(&a1).to_string().contains("killThis"));
        assert!(!last_view(&a2).to_string().contains("killThis"));

        // Nor is one in the finished game's replay: a step per logged action, the two concedes.
        h.concede_both(&a1, &a2).await;
        for who in [&h.host, &h.guest] {
            let steps = h.steps(who).await;
            assert_eq!(steps.len(), logged + 3);
            for step in &steps {
                assert!(!step.to_string().contains("killThis"), "{step}");
            }
        }
    }
}

// B40, B41, B42, B11 — the log and the replay, the end of a game and the live route

mod b40_b42_the_log_the_replay_and_the_end {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b40_b41_each_applied_action_adds_one_replay_step_seen_from_the_callers_own_seat() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let before = h.logged().await.len();
        let keep = keep_whole_hand(&last_view(&a1)).expect("A1 owes its mulligan");

        let answer = act(&a1, "a1-keep", keep).await;

        assert_eq!(answer["type"], "ack", "{answer}");
        let at = usize::try_from(answer["seq"].as_u64().expect("a seq")).expect("a step");
        settle().await;
        let pushed = last_view(&a1);
        assert_eq!(h.logged().await.len(), before + 1, "one row for one action");

        // §13.9: the replay is the finished game's.
        h.concede_both(&a1, &a2).await;
        let logged = h.logged().await.len();
        let host = h.replay(&h.host).await;
        let guest = h.replay(&h.guest).await;
        assert_eq!(host["seat"], "a1", "{host}");
        assert_eq!(guest["seat"], "a2", "{guest}");
        let host_steps = host["steps"].as_array().cloned().expect("steps");
        let guest_steps = guest["steps"].as_array().cloned().expect("steps");
        assert_eq!(
            host_steps.len(),
            logged + 1,
            "the game as it began, then a step per action"
        );
        assert_eq!(guest_steps.len(), logged + 1);
        assert!(host_steps.iter().all(|step| step["seat"] == "a1"));
        assert!(guest_steps.iter().all(|step| step["seat"] == "a2"));
        // Step `at` is the state right after A1's keep, as A1's own view showed it then.
        let mine = &host_steps[at];
        assert_eq!(
            mine["own"]["you"]["hand"], pushed["view"]["own"]["you"]["hand"],
            "{mine}"
        );
        assert!(mulligan_answered(&mine["own"]), "{mine}");
        assert_eq!(mine["round"], pushed["view"]["round"]);
        // A2's step shows its own duel, not A1's, and A1's answered mulligan as its teammate's.
        let theirs = &guest_steps[at];
        assert!(mulligan_answered(&theirs["teammate"]), "{theirs}");
    }

    #[tokio::test(start_paused = true)]
    async fn b35_b42_b11_two_concedes_end_the_game_after_which_an_action_is_match_over_and_live_is_null() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        assert_eq!(h.live(&h.host).await, json!(h.match_id));
        assert_eq!(h.live(&h.guest).await, json!(h.match_id));
        let a2_from = a2.received();

        let offer = act(&a1, "a1-concede", concede()).await;

        assert_eq!(offer["type"], "ack", "{offer}");
        let (_, _, offered) = a2
            .wait_for(a2_from, PROMPTLY, |frame| {
                frame["type"] == "view" && frame["view"]["concedeOfferedBy"] == "a1"
            })
            .await
            .unwrap_or_else(|| panic!("A2 never saw A1's offer: {:?}", a2.frames()));
        assert!(
            offered["view"]["result"].is_null(),
            "an offer alone ends nothing: {offered}"
        );

        let a1_from = a1.received();
        let agreed = act(&a2, "a2-concede", concede()).await;
        assert_eq!(agreed["type"], "ack", "{agreed}");
        let (_, _, ended) = a1
            .wait_for(a1_from, PROMPTLY, |frame| {
                frame["type"] == "view" && !frame["view"]["result"].is_null()
            })
            .await
            .unwrap_or_else(|| panic!("the game never ended: {:?}", a1.frames()));
        assert_eq!(
            ended["view"]["result"],
            json!({ "outcome": "win", "winner": "b", "reason": "concede" })
        );

        let late = act(&a1, "a1-late", concede()).await;
        assert_eq!(late["type"], "error", "{late}");
        assert_eq!(late["code"], "match_over", "{late}");
        assert_eq!(late["nonce"], "a1-late", "{late}");

        assert!(h.live(&h.host).await.is_null());
        assert!(h.live(&h.guest).await.is_null());
        let steps = h.steps(&h.host).await;
        let last = steps.last().expect("the replay holds the end");
        assert_eq!(last["result"]["reason"], "concede", "{last}");
        assert_eq!(last["seat"], "a1");
    }

    #[tokio::test(start_paused = true)]
    async fn r1502000_a_finished_coop_game_pays_both_people() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.concede_both(&a1, &a2).await;

        for who in [&h.host, &h.guest] {
            let mut t = h.app.db.begin(None).await.expect("a transaction");
            let ledger = t.economy_ledger_get(&who.id).await.expect("the ledger");
            let tracks = t.economy_tracks_get(&who.id).await.expect("the tracks");
            t.commit().await.expect("the commit");
            let paid: Vec<i64> = ledger
                .jlore
                .iter()
                .filter(|grant| grant.reason == JloreReason::Game)
                .map(|grant| grant.delta)
                .collect();
            assert_eq!(paid, vec![i64::from(JLORE_COOP_LOSS)], "{}", who.name);
            // The concede is each person's one move.
            let newest = tracks
                .iter()
                .find(|track| track.set_id == newest_shipped_set().as_str())
                .unwrap_or_else(|| panic!("{} has no newest track: {tracks:?}", who.name));
            assert_eq!(newest.xp, game_xp(GameMode::Coop, 1, false), "{}", who.name);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b41_the_replay_is_404_to_an_account_that_holds_no_seat() {
        let h = duos("easy").await;

        let (status, body) = api(
            &h.app,
            "GET",
            &format!("/api/duos/matches/{}/replay", h.match_id),
            &h.outsider.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 404, "{body}");
        assert!(body["steps"].is_null(), "{body}");
        assert!(h.live(&h.outsider).await.is_null());
    }
}

// R1483000 — a capped co-op seat is told on its own view

mod r1483000_a_capped_coop_seat_is_told_on_its_own_view {
    use super::*;

    /// The `jloreCapped` of each `view` frame a client was sent, in order (`None`: no such key).
    fn flags(client: &WsClient) -> Vec<Option<bool>> {
        client
            .of_type("view")
            .iter()
            .map(|frame| {
                frame
                    .get("jloreCapped")
                    .map(|flag| flag.as_bool().expect("a boolean"))
            })
            .collect()
    }

    #[tokio::test(start_paused = true)]
    async fn r1483000_a_capped_coop_seat_sees_it_on_its_own_view_and_after_a_rebuild() {
        let h = duos("easy").await;
        // Today's games have already paid the host the cap; the guest has played none.
        let earlier = JloreGrant {
            profile_id: h.host.id.clone(),
            delta: JLORE_GAMES_DAILY_CAP,
            reason: JloreReason::Game,
            reference: Some("earlier-game".to_string()),
            dev: false,
            at: now_ms(),
        };
        {
            let mut tx = h.app.db.begin(None).await.expect("a store transaction");
            tx.economy_jlore_grant(&earlier)
                .await
                .expect("the earlier game's Jlore");
            tx.commit().await.expect("commit");
        }

        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        for (client, name) in [(&a1, "host"), (&a2, "guest")] {
            let before = flags(client);
            assert!(!before.is_empty(), "{name} was sent no view");
            assert!(
                before.iter().all(Option::is_none),
                "{name} was told of the cap before the game ended: {before:?}"
            );
        }
        let (a1_from, a2_from) = (a1.received(), a2.received());

        h.concede_both(&a1, &a2).await;
        let (_, _, capped) = a1
            .wait_for(a1_from, PROMPTLY, |frame| {
                frame.get("jloreCapped").and_then(Value::as_bool) == Some(true)
            })
            .await
            .unwrap_or_else(|| {
                panic!(
                    "the host was never told the cap held its pay back: {:?}",
                    a1.frames()
                )
            });
        assert!(!capped["view"]["result"].is_null(), "{capped}");

        // The seat held back is told, in a view of the finished game; the teammate is told nothing.
        let host = flags(&a1);
        assert_eq!(host.last(), Some(&Some(true)), "{host:?}");
        assert!(
            host[..host.len() - 1].iter().all(Option::is_none),
            "the views before the result carry nothing: {host:?}"
        );
        assert!(
            flags(&a2).iter().all(Option::is_none),
            "the teammate is never told: {:?}",
            flags(&a2)
        );
        assert!(
            a2.of_type_since(a2_from, "view")
                .iter()
                .any(|frame| !frame["view"]["result"].is_null())
        );

        // A reconnect gets it again in its full view, the teammate's still nothing.
        let (back1, back2) = (h.seat(&h.host).await, h.seat(&h.guest).await);
        for (client, expected, name) in [(&back1, Some(true), "host"), (&back2, None, "guest")] {
            let again = flags(client);
            assert!(!again.is_empty(), "{name} was sent no view on reconnect");
            assert!(
                again.iter().all(|flag| *flag == expected),
                "{name} answered {again:?} on reconnect: {:?}",
                client.frames()
            );
        }

        // So does one on an actor rebuilt from the store: dropping the actor folds the log again,
        // and the arm reads the ledger.
        registry(&h.app).stop(&h.match_id).await;
        assert!(!registry(&h.app).has(&h.match_id));
        let (rebuilt1, rebuilt2) = (h.seat(&h.host).await, h.seat(&h.guest).await);
        for (client, expected, name) in [(&rebuilt1, Some(true), "host"), (&rebuilt2, None, "guest")] {
            let again = flags(client);
            assert!(!again.is_empty(), "{name} was sent no view after the rebuild");
            assert!(
                again.iter().all(|flag| *flag == expected),
                "{name} answered {again:?} after the rebuild: {:?}",
                client.frames()
            );
        }
    }
}

// #4982 — a fresh co-op result's caps come off its own payout, with no second read of the ledger

mod a_fresh_coop_results_caps_come_off_its_payout {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_end_reads_each_persons_day_totals_once_and_never_the_match_row_again() {
        let h = duos("easy").await;
        // Today's games have already paid the host the cap; the guest has played none.
        let earlier = JloreGrant {
            profile_id: h.host.id.clone(),
            delta: JLORE_GAMES_DAILY_CAP,
            reason: JloreReason::Game,
            reference: Some("earlier-game".to_string()),
            dev: false,
            at: now_ms(),
        };
        {
            let mut tx = h.app.db.begin(None).await.expect("a store transaction");
            tx.economy_jlore_grant(&earlier)
                .await
                .expect("the earlier game's Jlore");
            tx.commit().await.expect("commit");
        }

        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        let (a1_from, a2_from) = (a1.received(), a2.received());
        // From here on, so neither the grant nor the seating is counted.
        let calls = record_calls(&h.app).await;

        h.concede_both(&a1, &a2).await;
        a1.wait_for(a1_from, PROMPTLY, |frame| {
            frame.get("jloreCapped").and_then(Value::as_bool) == Some(true)
        })
        .await
        .unwrap_or_else(|| {
            panic!(
                "the host was never told the cap held its pay back: {:?}",
                a1.frames()
            )
        });
        a2.wait_for(a2_from, PROMPTLY, |frame| {
            frame["type"] == "view" && frame.get("economy").is_some()
        })
        .await
        .unwrap_or_else(|| panic!("the guest was never sent its pay: {:?}", a2.frames()));

        let calls = calls.lock().expect("the call log").clone();
        let count = |method: &str| calls.iter().filter(|call| *call == method).count();
        assert_eq!(count("duos.matches.finish"), 1, "{calls:?}");
        // Once per person, in the write's own payout (R1483000's cap); before #4982 the actor read
        // them again in a second transaction, with the match row.
        assert_eq!(count("economy.wallets.gameTotals"), 2, "{calls:?}");
        assert_eq!(count("duos.matches.get"), 0, "{calls:?}");

        // The views are the same as when the ledger was read: the capped seat is told, its teammate not.
        let (host, guest) = (last_view(&a1), last_view(&a2));
        assert_eq!(host.get("jloreCapped"), Some(&json!(true)), "{host}");
        assert!(guest.get("jloreCapped").is_none(), "{guest}");
        assert!(host.get("economy").is_some(), "{host}");
        assert!(guest.get("economy").is_some(), "{guest}");
    }
}

// #1657 — a co-op seat's view carries what the result paid its own person

mod a_coop_seat_is_sent_its_own_pay {
    use super::*;

    /// The `economy` of each `view` frame a client was sent, in order (`None`: no such key).
    fn economies(client: &WsClient) -> Vec<Option<Value>> {
        client
            .of_type("view")
            .iter()
            .map(|frame| frame.get("economy").cloned())
            .collect()
    }

    #[tokio::test(start_paused = true)]
    async fn each_coop_seat_is_sent_its_own_pay_and_a_rebuilt_actor_none() {
        let h = duos("easy").await;
        // Today's games have already paid the host the cap, so the two are paid apart: the host no
        // game Jlore, the guest the co-op rate.
        let earlier = JloreGrant {
            profile_id: h.host.id.clone(),
            delta: JLORE_GAMES_DAILY_CAP,
            reason: JloreReason::Game,
            reference: Some("earlier-game".to_string()),
            dev: false,
            at: now_ms(),
        };
        {
            let mut tx = h.app.db.begin(None).await.expect("a store transaction");
            tx.economy_jlore_grant(&earlier)
                .await
                .expect("the earlier game's Jlore");
            tx.commit().await.expect("commit");
        }
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        let (a1_from, a2_from) = (a1.received(), a2.received());

        h.concede_both(&a1, &a2).await;
        for (client, from) in [(&a1, a1_from), (&a2, a2_from)] {
            client
                .wait_for(from, PROMPTLY, |frame| {
                    frame["type"] == "view" && frame.get("economy").is_some()
                })
                .await
                .unwrap_or_else(|| panic!("a seat was never sent its pay: {:?}", client.frames()));
        }

        for (client, who, jlore, capped) in [
            (&a1, &h.host, 0, true),
            (&a2, &h.guest, i64::from(JLORE_COOP_LOSS), false),
        ] {
            let sent = economies(client);
            let economy = sent
                .last()
                .cloned()
                .flatten()
                .unwrap_or_else(|| panic!("{}'s last view carries no economy: {sent:?}", who.name));
            assert!(
                sent[..sent.len() - 1].iter().all(Option::is_none),
                "the views before the result carry nothing: {sent:?}"
            );
            let mut t = h.app.db.begin(None).await.expect("a transaction");
            let tracks = t.economy_tracks_get(&who.id).await.expect("the tracks");
            t.commit().await.expect("the commit");
            let newest = tracks
                .iter()
                .find(|track| track.set_id == newest_shipped_set().as_str())
                .unwrap_or_else(|| panic!("{} has no newest track: {tracks:?}", who.name));
            // The concede is each person's one move.
            let xp = game_xp(GameMode::Coop, 1, false);
            assert_eq!(newest.xp, xp, "{}", who.name);
            assert_eq!(
                (&economy["jlore"], &economy["xp"], &economy["jloreCapped"]),
                (&json!(jlore), &json!(xp), &json!(capped)),
                "{}: {economy}",
                who.name
            );
            let gains = economy["tracks"].as_array().expect("the tracks");
            assert_eq!(gains.len(), 1, "one gain, the newest track's: {economy}");
            assert_eq!(gains[0]["setId"], json!(newest_shipped_set().as_str()));
            assert_eq!(
                (
                    &economy["tracks"][0]["after"]["xp"],
                    &economy["tracks"][0]["after"]["level"]
                ),
                (&json!(newest.xp), &json!(newest.level)),
                "{}: {economy}",
                who.name
            );
            // One view of the finished game tells a capped seat both.
            assert_eq!(
                client
                    .of_type("view")
                    .last()
                    .and_then(|frame| frame.get("jloreCapped").cloned()),
                capped.then_some(json!(true)),
                "{}",
                who.name
            );
        }

        // An actor rebuilt on the finished match paid nothing, so it sends no pay.
        registry(&h.app).stop(&h.match_id).await;
        assert!(!registry(&h.app).has(&h.match_id));
        let (rebuilt1, rebuilt2) = (h.seat(&h.host).await, h.seat(&h.guest).await);
        for (client, name) in [(&rebuilt1, "host"), (&rebuilt2, "guest")] {
            let sent = economies(client);
            assert!(!sent.is_empty(), "{name} was sent no view after the rebuild");
            assert!(sent.iter().all(Option::is_none), "{name}: {sent:?}");
        }
    }
}

// §13.2, R268 — the mulligan clock keeps a person's hand

mod r268_the_mulligan_clock {
    use super::*;

    /// The deal the clock runs out on: one fixed game, so a run can be played again.
    const R268_SEED: &str = "seed-r268";

    #[tokio::test(start_paused = true)]
    async fn r268_the_mulligan_clock_keeps_each_owing_persons_whole_hand_never_the_ais_mulligan() {
        // Every card costs 4 or more: the AI's own mulligan, which keeps the cheap ones, would send
        // nearly all of the host's opening hand back.
        let costly = deck_where(|def| def["cost"].as_i64().is_some_and(|cost| cost >= 4));
        let h = duos_with("easy", Some(costly), None, Some(R268_SEED)).await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        let dealt_a1 = hand_ids(&first_view(&a1)["view"]["own"]);
        let dealt_a2 = hand_ids(&first_view(&a2)["view"]["own"]);
        assert!(
            !dealt_a1.is_empty() && !dealt_a2.is_empty(),
            "both were dealt a hand"
        );

        // Neither person answers: the clock runs out, and round 1 opens once it has answered both.
        let within = ms(DUOS_MULLIGAN_CLOCK_MS) + ms(DUOS_AI_STEP_DELAY_MS) * 4 + PROMPTLY;
        a1.wait_for(0, within, |frame| round_of(frame) >= 1)
            .await
            .unwrap_or_else(|| panic!("round 1 never opened: {:?}", a1.frames()));

        // Each person's answer is the one mulligan that keeps every card dealt: nothing goes back, as the
        // AI's own mulligan would send back nearly all of the host's. The hand is not read once round 1
        // is open: the last answer opens it, and turn 1's draws and what they set off may already have
        // moved a kept card on (#3564: a Cognitive Offloading drawn there played A2's turn, summoning the
        // EU Striker A2 kept).
        let log = h.logged().await;
        for (seat, dealt) in [("a1", &dealt_a1), ("a2", &dealt_a2)] {
            let answer = log
                .iter()
                .find(|row| row.action["seat"] == seat && row.action["body"]["body"]["type"] == "mulligan")
                .unwrap_or_else(|| panic!("{seat}'s mulligan was answered: {log:?}"));
            let mut kept: Vec<String> = answer.action["body"]["body"]["keep"]
                .as_array()
                .map(|ids| {
                    ids.iter()
                        .filter_map(|id| id.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let mut whole = dealt.clone();
            kept.sort();
            whole.sort();
            assert_eq!(
                kept, whole,
                "{seat}: dealt {dealt:?}, answered {:?}",
                answer.action
            );
        }
    }
}

// B37, B38 — a move the AI decided under one hold is not played under another

mod b37_b38_the_ais_hold {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b37_b38_a_move_the_ai_decided_for_a_seat_past_its_grace_is_dropped_once_its_person_is_back() {
        // Units of cost 1 or less: playing A1's round 1 outright, the AI always has a card to play.
        let cheap =
            deck_where(|def| def["type"] == "Unit" && def["cost"].as_i64().is_some_and(|cost| cost <= 1));
        let h = duos_with("easy", Some(cheap), None, None).await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        h.keep(&a1, "a1-keep").await;
        h.keep(&a2, "a2-keep").await;
        let (_, opened_at, _) = a1
            .wait_for(0, PROMPTLY, |frame| round_of(frame) >= 1)
            .await
            .expect("round 1 opens once all four mulligans are in");
        let (grace, round_clock, step) = (
            ms(DISCONNECT_GRACE_MS),
            ms(DUOS_ROUND_CLOCK_MS),
            ms(DUOS_AI_STEP_DELAY_MS),
        );

        // A1 drops: grace expires before round clock and AI takes over.
        let dropped = opened_at + round_clock - grace - step / 2;
        tokio::time::sleep_until(dropped).await;
        a1.hang_up().await;
        let decided_at = dropped + grace + step;
        tokio::time::sleep_until(decided_at - Duration::from_millis(1)).await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        assert!(actor.ai_playing(DuosSeat::A1), "the AI plays A1 outright");
        let logged = actor.next_seq();
        // The decision starts (off the runtime), and before it lands A1's person is back.
        tokio::time::advance(Duration::from_millis(1)).await;
        let (back, _frames) = Socket::channel();
        actor.attach(DuosSeat::A1, back);
        assert_eq!(
            actor.next_seq(),
            logged,
            "the AI's move for A1 is still being decided"
        );

        // The round clock ran out for A1 meanwhile: the AI only ends A1's turn now.
        a2.wait_for(0, step * 4 + PROMPTLY, |frame| round_of(frame) >= 2)
            .await
            .unwrap_or_else(|| panic!("round 1 never closed: {:?}", a2.frames()));
        let moves: Vec<Value> = h
            .logged()
            .await
            .into_iter()
            .filter(|row| row.seq >= logged && row.action["seat"] == "a1")
            .map(|row| row.action["body"].clone())
            .collect();
        assert!(!moves.is_empty(), "A1's turn was ended for it");
        for body in &moves {
            assert_eq!(
                *body,
                json!({ "kind": "duel", "body": { "type": "endTurn" } }),
                "nothing but the end of A1's turn is played for its person: {moves:?}"
            );
        }
    }
}

// §9.1 — repeated hellos coalesce (R835001's rule)

mod hello_coalescing {
    use super::*;

    const HELLO: &str = r#"{"type":"hello"}"#;

    #[tokio::test(start_paused = true)]
    async fn hellos_repeated_while_one_is_queued_coalesce_and_a_newer_socket_always_gets_its_own() {
        let h = duos("easy").await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let (socket, mut frames) = Socket::channel();
        actor.attach(DuosSeat::A1, socket.clone());
        actor.idle().await;
        drain(&mut frames);

        // A burst with nothing awaited between the frames: every hello but the first is absorbed.
        for _ in 0..10 {
            socket.receive(HELLO.to_string());
        }
        actor.idle().await;
        assert_eq!(views_in(&drain(&mut frames)), 1);

        // A flood stays far below one view push per frame.
        for _ in 0..200 {
            socket.receive(HELLO.to_string());
        }
        actor.idle().await;
        assert!(views_in(&drain(&mut frames)) <= 10);

        // A hello on a newer socket is never absorbed by the older one's queued Hello.
        let (older, _older_frames) = Socket::channel();
        actor.attach(DuosSeat::A1, older.clone());
        actor.idle().await;
        older.receive(HELLO.to_string());
        let (revived, mut revived_frames) = Socket::channel();
        actor.attach(DuosSeat::A1, revived.clone());
        revived.receive(HELLO.to_string());
        actor.idle().await;
        // The attach's own view, the older socket's queued Hello, and the newer socket's.
        assert_eq!(views_in(&drain(&mut revived_frames)), 3);
    }
}

// R2686000 — a person's later hellos are answered once per interval, as a watcher's are

mod r2686000_player_hello_limit {
    use super::*;

    /// A script's burst of hellos on one socket, each sent after the previous reply had arrived.
    const HELLO_BURST: usize = 10;

    #[tokio::test(start_paused = true)]
    async fn r2686000_duos_hellos_are_answered_once_per_interval_actions_continue_and_a_new_generation_answers_at_once()
     {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        h.ai_mulligans_answered(&a1).await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let interval = ms(WATCH_HELLO_INTERVAL_MS);
        let from = a1.received();

        // Ten hellos on one socket, each sent after the last had been run and answered, so each would
        // cost its own view were only R835001's coalescing of queued hellos holding them: one is
        // answered, and the socket stays open.
        let started = Instant::now();
        for _ in 0..HELLO_BURST {
            a1.send_json(hello(&h.match_id)).await;
            settle().await;
            actor.idle().await;
            settle().await;
        }
        assert_eq!(a1.of_type_since(from, "view").len(), 1, "{:?}", a1.frames());
        assert_eq!(a1.close_code(), None);
        assert_eq!(Instant::now(), started, "the clock stood still for the burst");

        // The hello that comes a moment short of the interval is dropped, the one at it answered.
        tokio::time::advance(interval - Duration::from_millis(1)).await;
        a1.send_json(hello(&h.match_id)).await;
        settle().await;
        actor.idle().await;
        settle().await;
        assert_eq!(a1.of_type_since(from, "view").len(), 1);
        tokio::time::advance(Duration::from_millis(1)).await;
        a1.send_json(hello(&h.match_id)).await;
        settle().await;
        actor.idle().await;
        settle().await;
        assert_eq!(a1.of_type_since(from, "view").len(), 2);
        assert_eq!(a1.close_code(), None);

        // The gate is closed again, and an action is neither delayed nor refused by it.
        a1.send_json(hello(&h.match_id)).await;
        settle().await;
        let before = Instant::now();
        h.keep(&a1, "keep-r2686000").await;
        assert_eq!(Instant::now(), before, "the ack came without the clock moving");

        // A reattach is a new socket generation: its first later hello is answered at once, however
        // recent the old socket's last answer, and its second, so soon after, is not.
        let revived = h.seat(&h.host).await;
        settle().await;
        let seen = revived.received();
        revived.send_json(hello(&h.match_id)).await;
        settle().await;
        actor.idle().await;
        settle().await;
        assert_eq!(
            revived.of_type_since(seen, "view").len(),
            1,
            "{:?}",
            revived.frames()
        );
        revived.send_json(hello(&h.match_id)).await;
        settle().await;
        actor.idle().await;
        settle().await;
        assert_eq!(revived.of_type_since(seen, "view").len(), 1);
        assert_eq!(revived.close_code(), None);
    }
}

// B40, §9.1 — a rebuild, and none for a socket that holds no seat

mod b40_the_rebuild {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b40_a_hello_from_an_account_with_no_seat_folds_nothing_and_a_seats_hello_rebuilds_the_match() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        h.ai_mulligans_answered(&a1).await;
        h.keep(&a1, "a1-keep").await;
        let held = registry(&h.app);
        let live = held.get(&h.match_id).expect("the live actor");
        let (hash, next_seq) = (live.hash(), live.next_seq());
        held.stop(&h.match_id).await;
        assert!(!held.has(&h.match_id));

        let outsider = h.served.connect(DUOS_PATH, &h.outsider.token).await;
        outsider.send_json(hello(&h.match_id)).await;
        assert_eq!(outsider.wait_closed(PROMPTLY).await, Some(CLOSE_NOT_FOUND));
        assert!(outsider.of_type("view").is_empty(), "{:?}", outsider.frames());
        assert!(
            !held.has(&h.match_id),
            "nothing was folded for a socket that holds no seat"
        );

        // The host's own hello folds the match back, to the state it was stopped in.
        let back = h.seat(&h.host).await;
        let rebuilt = held.get(&h.match_id).expect("the rebuilt actor");
        assert_eq!(rebuilt.hash(), hash);
        assert_eq!(rebuilt.next_seq(), next_seq);
        assert_eq!(first_view(&back)["view"]["seat"], "a1");
    }
}

// R1398000 — a finished co-op match's socket reopens only inside the rematch window

/// With no actor in memory, a seat's hello reopens a finished match only within
/// `REMATCH_OFFER_TTL_MS` of its `ended_at` (R1285000's window): past it the seat is not found
/// and nothing is folded, so no report is filed for an old log; inside it the match folds back.
mod r1398000_the_end_screen_window {
    use super::*;

    /// A game both people conceded, its actor dropped as a restart drops it.
    async fn finished() -> Duos {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.concede_both(&a1, &a2).await;
        let held = registry(&h.app);
        held.stop(&h.match_id).await;
        assert!(!held.has(&h.match_id));
        h
    }

    /// Moves the row's `ended_at` to `ago_ms` before now.
    async fn ended_ago(h: &Duos, ago_ms: i64) {
        let store = fake(&h.app);
        let mut data = store.lock().await;
        let row = data
            .tables
            .duos
            .matches
            .iter_mut()
            .find(|row| row.id == h.match_id)
            .expect("the match's row");
        assert!(row.ended_at.is_some(), "the concedes ended the game: {row:?}");
        row.ended_at = Some(now_ms() - ago_ms);
    }

    /// Logs an action after the end, which the engine refuses ("the game is over"): the log no
    /// longer folds.
    async fn log_after_the_end(h: &Duos) {
        let last = h
            .logged()
            .await
            .last()
            .cloned()
            .expect("the log holds the concedes");
        let nonce = "a1-after-the-end";
        let row = DuosActionRow {
            match_id: h.match_id.clone(),
            seq: last.seq + 1,
            nonce: nonce.to_string(),
            action: json!({ "seat": "a1", "nonce": nonce, "body": concede() }),
            at: last.at,
        };
        let mut t = h.app.db.begin(None).await.expect("a transaction");
        t.duos_actions_append(&row).await.expect("the row is logged");
        t.commit().await.expect("the commit");
    }

    /// The host's hello is closed not found with no view, and nothing is folded.
    async fn refused(h: &Duos) {
        let late = h.served.connect(DUOS_PATH, &h.host.token).await;
        late.send_json(hello(&h.match_id)).await;
        assert_eq!(late.wait_closed(PROMPTLY).await, Some(CLOSE_NOT_FOUND));
        assert!(late.of_type("view").is_empty(), "{:?}", late.frames());
        assert!(
            !registry(&h.app).has(&h.match_id),
            "nothing was folded past the window"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1398000_past_the_window_a_seats_hello_is_not_found_folds_nothing_and_the_replay_still_opens() {
        let h = finished().await;
        ended_ago(&h, REMATCH_OFFER_TTL_MS + 1).await;

        refused(&h).await;

        assert!(h.app.bug_reports.recorded().is_empty());
        let steps = h.steps(&h.host).await;
        let last = steps.last().expect("the replay holds the end");
        assert_eq!(last["result"]["reason"], "concede", "{last}");
    }

    #[tokio::test(start_paused = true)]
    async fn r1398000_past_the_window_a_log_that_no_longer_folds_files_no_report() {
        let h = finished().await;
        log_after_the_end(&h).await;
        ended_ago(&h, REMATCH_OFFER_TTL_MS + 1).await;

        refused(&h).await;

        assert!(h.app.bug_reports.recorded().is_empty());

        // Inside the window the same log is folded back, and its refusal filed.
        ended_ago(&h, 0).await;
        h.seat(&h.host).await;
        assert!(registry(&h.app).has(&h.match_id));
        assert_eq!(h.app.bug_reports.recorded().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r1398000_inside_the_window_a_seats_hello_folds_the_finished_match_back_to_its_end() {
        let h = finished().await;
        // Not the exact boundary: the paused clock can move while the fold runs.
        ended_ago(&h, 0).await;

        let back = h.seat(&h.host).await;

        assert!(registry(&h.app).has(&h.match_id));
        let seen = first_view(&back);
        assert_eq!(seen["view"]["seat"], "a1");
        assert_eq!(seen["view"]["result"]["reason"], "concede", "{seen}");
        assert!(h.app.bug_reports.recorded().is_empty());
    }
}

// R3694000 — a finished co-op match's sockets close once its window ends

/// Past `REMATCH_OFFER_TTL_MS` from its end a finished co-op game's sockets still open are closed
/// with `MATCH_OVER_CLOSE_CODE`, and its actor leaves memory with them.
mod r3694000_a_finished_coop_match_lets_its_sockets_go_with_its_window {
    use super::*;
    use jackioh_server::config::MATCH_OVER_CLOSE_CODE;

    #[tokio::test(start_paused = true)]
    async fn r3694000_a_finished_coop_match_closes_its_sockets_and_leaves_memory_once_its_window_ends() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.concede_both(&a1, &a2).await;
        let held = registry(&h.app);
        let ended = held
            .get(&h.match_id)
            .and_then(|actor| actor.finished_at())
            .expect("the concedes finished the game");

        // Inside the window, both people's sockets and the actor stay.
        assert!(held.reap_finished(ended + REMATCH_OFFER_TTL_MS).await.is_empty());
        assert!(held.has(&h.match_id));
        settle().await;
        assert_eq!((a1.close_code(), a2.close_code()), (None, None));

        // Past it, both are closed for good and the actor goes with them.
        assert_eq!(
            held.reap_finished(ended + REMATCH_OFFER_TTL_MS + 1).await,
            vec![h.match_id.clone()]
        );
        for client in [&a1, &a2] {
            assert_eq!(client.wait_closed(PROMPTLY).await, Some(MATCH_OVER_CLOSE_CODE));
        }
        assert!(!held.has(&h.match_id));
    }
}

// R1047000 — the hard ceiling (§9.5)

mod r1047000_the_ceiling {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r1047000_a_co_op_match_reaching_the_ceiling_ends_as_a_ceiling_draw_and_writes_its_result() {
        let h = duos("easy").await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        // A held channel, not a WebSocket: a WebSocket the clock jumps over would be dropped as idle
        // (R1441).
        let (socket, mut frames) = Socket::channel();
        actor.attach(DuosSeat::A1, socket);
        actor.idle().await;

        tokio::time::advance(ms(MATCH_CEILING_MS)).await;
        settle().await;
        let deadline = Instant::now() + PROMPTLY;
        while !actor.is_finished() && Instant::now() < deadline {
            tokio::time::sleep(WAIT_STEP).await;
            actor.idle().await;
        }

        let draw = json!({ "outcome": "draw", "winner": null, "reason": "ceiling" });
        assert!(actor.is_finished(), "the ceiling ended the match");
        let mut t = h.app.db.begin(None).await.expect("a transaction");
        let row = t
            .duos_matches_get(&h.match_id)
            .await
            .expect("the row")
            .expect("the match's row");
        t.commit().await.expect("the commit");
        assert_eq!(row.result, Some(draw.clone()));
        assert!(row.ended_at.is_some(), "{row:?}");
        let log = h.logged().await;
        let last = log.last().expect("the log holds the ceiling");
        assert_eq!(last.action["seat"], "a1", "{:?}", last.action);
        assert_eq!(
            last.action["body"],
            duel(json!({ "type": "ceilingReached" })),
            "{:?}",
            last.action
        );
        assert_eq!(last.nonce, format!("srv-ceiling-{}", last.seq));
        let pushed = drain(&mut frames);
        let view = pushed
            .iter()
            .rev()
            .find(|frame| frame["type"] == "view")
            .expect("a view after the ceiling");
        assert_eq!(view["view"]["result"], draw, "{view}");
        assert_eq!(h.live(&h.host).await, Value::Null);
        assert_eq!(h.live(&h.guest).await, Value::Null);
    }
}

// R1253000 — a live action the engine panics on

/// R1253000: live co-op action panic handling (R1047001).
mod r1253000_a_live_coop_action_the_engine_panics_on {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Round 1 open with both people seated, and first play by A1 panicking (M+ #18, R1183002).
    async fn opened() -> (Duos, WsClient, WsClient, Arc<AtomicUsize>, Value) {
        let cheap =
            deck_where(|def| def["type"] == "Unit" && def["cost"].as_i64().is_some_and(|cost| cost <= 1));
        let runs = Arc::new(AtomicUsize::new(0));
        install_panicking_plays(&cheap, Arc::clone(&runs));
        let h = duos_with("easy", Some(cheap.clone()), Some(cheap), None).await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        h.keep(&a1, "a1-keep").await;
        h.keep(&a2, "a2-keep").await;
        a1.wait_for(0, PROMPTLY, |frame| round_of(frame) >= 1)
            .await
            .expect("round 1 opens once all four mulligans are in");
        let play = legal(&last_view(&a1))
            .into_iter()
            .find(|entry| is_duel(entry, "play"))
            .expect("A1 may play a card");
        (h, a1, a2, runs, play)
    }

    #[tokio::test(start_paused = true)]
    async fn r1253000_a_persons_action_whose_reduce_panics_is_answered_once_changes_nothing_and_is_filed() {
        let (h, a1, a2, runs, play) = opened().await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let (seq, hash, rows) = (actor.next_seq(), actor.hash(), h.logged().await.len());

        let answer = act(&a1, "a1-boom", play.clone()).await;
        assert_eq!(answer["type"], "error", "{answer}");
        assert_eq!(answer["code"], "internal", "{answer}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(
            (actor.next_seq(), actor.hash(), h.logged().await.len()),
            (seq, hash, rows)
        );

        // `reduce` is pure, so a resend gets the same answer without a second run.
        let again = act(&a1, "a1-boom", play).await;
        assert_eq!(again, answer);
        assert_eq!(runs.load(Ordering::SeqCst), 1);

        let reports = h.app.bug_reports.recorded();
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(
            reports[0].title.starts_with(&format!(
                "Patch v0.3.Y: match {} (co-op) panicked on a live action (DuosLive/",
                h.match_id
            )) && reports[0].title.ends_with("/play)"),
            "{}",
            reports[0].title
        );
        assert!(
            reports[0].body.contains(&format!("| {seq} | a1 | `play` |")),
            "{}",
            reports[0].body
        );
        assert!(!reports[0].body.contains(PANIC_TEXT), "{}", reports[0].body);

        // Nothing was half-applied: both people play on, and the log's seqs have no gap.
        let first = act(&a1, "a1-end", duel(json!({ "type": "endTurn" }))).await;
        assert_eq!(first["type"], "ack", "{first}");
        assert_eq!(first["seq"], json!(seq));
        let second = act(&a2, "a2-end", duel(json!({ "type": "endTurn" }))).await;
        assert_eq!(second["type"], "ack", "{second}");
        assert!(second["seq"].as_i64() > first["seq"].as_i64(), "{second}");
        let seqs: Vec<i64> = h.logged().await.iter().map(|row| row.seq).collect();
        assert_eq!(seqs, (1..=count(seqs.len())).map(int).collect::<Vec<i64>>());
    }

    #[tokio::test(start_paused = true)]
    async fn r1253000_r1047001_a_server_action_whose_reduce_panics_ends_the_match_at_once_as_the_ceiling_draw()
     {
        let logs = record_logs();
        let (h, _a1, _a2, runs, play) = opened().await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let (seq, rows) = (actor.next_seq(), h.logged().await.len());

        // The AI's move as `on_ai_move` makes it: a server nonce, shared by every AI seat at a seq.
        let answer = actor
            .submit(
                DuosSeat::A1,
                format!("{SERVER_NONCE_PREFIX}ai-{seq}"),
                serde_json::from_value(play).expect("a legal action is an action"),
            )
            .await;
        let answer = serde_json::to_value(&answer).expect("an answer serializes");
        assert_eq!(answer["type"], "error", "{answer}");
        assert_eq!(answer["code"], "internal", "{answer}");

        assert!(actor.is_finished(), "the match ended at once");
        let mut t = h.app.db.begin(None).await.expect("a transaction");
        let row = t
            .duos_matches_get(&h.match_id)
            .await
            .expect("the row")
            .expect("the match's row");
        t.commit().await.expect("the commit");
        assert_eq!(
            row.result,
            Some(json!({ "outcome": "draw", "winner": null, "reason": "ceiling" }))
        );
        assert!(row.ended_at.is_some(), "{row:?}");
        assert_eq!(h.logged().await.len(), rows);
        assert!(!registry(&h.app).has(&h.match_id));

        // Not tried again: the same action on the same state would panic again.
        tokio::time::sleep(ms(MATCH_SERVER_ACTION_RETRY_MS) * 3).await;
        settle().await;
        assert!(logs.named("duos.ceiling.retrying").is_empty());
        assert_eq!(logs.named("duos.panicked.drawn").len(), 1);
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(h.app.bug_reports.recorded().len(), 1);
    }

    /// R1523000: the ceiling's draw is a co-op result like any other, so both people leave the
    /// match's seats once it lands, not a reaper tick later.
    #[tokio::test(start_paused = true)]
    async fn r1523000_a_ceiling_draw_from_a_panicked_server_action_releases_both_seats() {
        let (h, _a1, _a2, _runs, play) = opened().await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let seat = jackioh_server::seats::Seat::Duos(h.match_id.clone());
        for person in [&h.host, &h.guest] {
            assert_eq!(
                h.app.seats.of(&person.id),
                Some(seat.clone()),
                "the join seated {}",
                person.id
            );
        }

        let seq = actor.next_seq();
        actor
            .submit(
                DuosSeat::A1,
                format!("{SERVER_NONCE_PREFIX}ai-{seq}"),
                serde_json::from_value(play).expect("a legal action is an action"),
            )
            .await;

        assert!(actor.is_finished(), "the match ended at once");
        for person in [&h.host, &h.guest] {
            assert_eq!(
                h.app.seats.of(&person.id),
                None,
                "{} still holds the match",
                person.id
            );
        }
    }
}

// R835000, R835002 — the 1v1 socket's abuse guards, on the co-op socket

mod r835000_r835002_the_abuse_guards {
    use super::*;

    /// §9.8's alert, one name for both modes.
    const UNUSUAL: &str = "match.rejections.unusual";

    /// Sends the one action a co-op seat is always refused (B10: a duel concede) and answers the
    /// code it was refused with: the reducer's `illegal_action`, or `rate_limited` past the flood
    /// limit.
    async fn refuse(client: &WsClient, nonce: &str) -> String {
        let answer = act(client, nonce, duel(json!({ "type": "concede" }))).await;
        assert_eq!(answer["type"], "error", "{nonce}: {answer}");
        let code = answer["code"].as_str().expect("an error code").to_string();
        assert!(
            code == "illegal_action" || code == "rate_limited",
            "{nonce}: {answer}"
        );
        code
    }

    /// `refusals` refusals that never trip the flood limit: the clock moves a flood window on
    /// before every `MATCH_ACTIONS_PER_SECOND`th. Every one is the reducer's.
    async fn refuse_unflooded(client: &WsClient, prefix: &str, refusals: usize) {
        for i in 0..refusals {
            if i > 0 && i % MATCH_ACTIONS_PER_SECOND == 0 {
                tokio::time::sleep(ms(FLOOD_WINDOW_MS)).await;
            }
            let code = refuse(client, &format!("{prefix}-{i}")).await;
            assert_eq!(code, "illegal_action", "{prefix}-{i}");
        }
    }

    /// A match with both people seated and the AI's mulligans answered.
    async fn seated() -> (Duos, WsClient, WsClient) {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        (h, a1, a2)
    }

    #[tokio::test(start_paused = true)]
    async fn r835000_the_refusal_past_the_threshold_alerts_once_and_the_threshold_stays_silent() {
        let logs = record_logs();
        let (h, a1, _a2) = seated().await;

        // The threshold itself is not past it.
        refuse_unflooded(&a1, "under", REJECTION_ALERT_THRESHOLD).await;
        assert!(logs.named(UNUSUAL).is_empty(), "{:?}", logs.entries());

        // One more is.
        tokio::time::sleep(ms(FLOOD_WINDOW_MS)).await;
        assert_eq!(refuse(&a1, "over").await, "illegal_action");
        let alerts = logs.named(UNUSUAL);
        assert_eq!(alerts.len(), 1, "{:?}", logs.entries());
        assert_eq!(alerts[0].level, "alert");
        assert_eq!(
            alerts[0].data["data"],
            json!({
                "profileId": h.host.id,
                "matchId": h.match_id,
                "rejected": REJECTION_ALERT_THRESHOLD + 1,
                "windowMs": REJECTION_ALERT_WINDOW_MS,
            })
        );

        // Once per match per seat: more refusals raise no second one.
        tokio::time::sleep(ms(FLOOD_WINDOW_MS)).await;
        for i in 0..MATCH_ACTIONS_PER_SECOND {
            refuse(&a1, &format!("again-{i}")).await;
        }
        assert_eq!(logs.named(UNUSUAL).len(), 1, "{:?}", logs.entries());
    }

    #[tokio::test(start_paused = true)]
    async fn r835000_r137_a_flooding_co_op_seat_is_rate_limited_and_its_flood_refusals_count() {
        let logs = record_logs();
        let (h, a1, a2) = seated().await;

        // All at one instant: the first window's worth reaches the reducer, the rest are refused by
        // the flood limit, and the alert counts both kinds.
        let refusals = REJECTION_ALERT_THRESHOLD + 1;
        let mut codes = Vec::new();
        for i in 0..refusals {
            codes.push(refuse(&a1, &format!("flood-{i}")).await);
        }
        for (i, code) in codes.iter().enumerate() {
            let expected = if i < MATCH_ACTIONS_PER_SECOND {
                "illegal_action"
            } else {
                "rate_limited"
            };
            assert_eq!(code, expected, "refusal {i}: {codes:?}");
        }
        let alerts = logs.named(UNUSUAL);
        assert_eq!(alerts.len(), 1, "{:?}", logs.entries());
        assert_eq!(alerts[0].data["data"]["profileId"], json!(h.host.id));
        assert_eq!(alerts[0].data["data"]["rejected"], json!(refusals));
        assert!(
            a1.close_code().is_none(),
            "§9.8: the flood does not drop the socket"
        );

        // R137: the seat's window is its own: the teammate's refusal is the reducer's.
        assert_eq!(refuse(&a2, "teammate").await, "illegal_action");
        assert_eq!(logs.named(UNUSUAL).len(), 1, "{:?}", logs.entries());
    }

    #[tokio::test(start_paused = true)]
    async fn r835000_refusals_spread_past_the_window_never_alert() {
        let logs = record_logs();
        let (_h, a1, _a2) = seated().await;

        refuse_unflooded(&a1, "early", REJECTION_ALERT_THRESHOLD).await;
        tokio::time::sleep(ms(REJECTION_ALERT_WINDOW_MS + FLOOD_WINDOW_MS)).await;
        refuse_unflooded(&a1, "late", REJECTION_ALERT_THRESHOLD).await;

        assert!(logs.named(UNUSUAL).is_empty(), "{:?}", logs.entries());
    }

    #[tokio::test(start_paused = true)]
    async fn r835002_malformed_frames_past_the_budget_close_a_co_op_socket_before_its_hello() {
        let h = duos("easy").await;

        // The budget itself is answered and no more: the hello after it is still heard.
        let guest = h.served.connect(DUOS_PATH, &h.guest.token).await;
        for _ in 0..MALFORMED_FRAMES_PER_WINDOW {
            guest.send_text("not json").await;
        }
        guest.send_json(hello(&h.match_id)).await;
        let view = guest.wait_for(0, PROMPTLY, |frame| frame["type"] == "view").await;
        assert!(view.is_some(), "{:?}", guest.frames());
        assert_eq!(guest.of_type("error").len(), MALFORMED_FRAMES_PER_WINDOW);

        // One more frame than the budget closes the socket, each answered first.
        let host = h.served.connect(DUOS_PATH, &h.host.token).await;
        for _ in 0..=MALFORMED_FRAMES_PER_WINDOW {
            host.send_text("not json").await;
        }
        assert_eq!(host.wait_closed(PROMPTLY).await, Some(CLOSE_POLICY_VIOLATED));
        let errors = host.of_type("error");
        assert_eq!(errors.len(), MALFORMED_FRAMES_PER_WINDOW + 1, "{errors:?}");
        assert!(
            errors.iter().all(|error| error["code"] == "malformed"),
            "{errors:?}"
        );
        assert!(host.of_type("view").is_empty(), "{:?}", host.frames());
    }

    #[tokio::test(start_paused = true)]
    async fn r835002_malformed_frames_past_the_budget_close_a_co_op_socket_after_its_hello() {
        let (_h, a1, a2) = seated().await;
        let from = a1.received();

        for _ in 0..=MALFORMED_FRAMES_PER_WINDOW {
            a1.send_text("not json").await;
        }
        assert_eq!(a1.wait_closed(PROMPTLY).await, Some(CLOSE_POLICY_VIOLATED));
        let errors = a1.of_type_since(from, "error");
        assert_eq!(errors.len(), MALFORMED_FRAMES_PER_WINDOW + 1, "{errors:?}");
        assert!(
            errors.iter().all(|error| error["code"] == "malformed"),
            "{errors:?}"
        );

        // The teammate's seat is untouched.
        settle().await;
        assert!(a2.close_code().is_none());
    }
}

// R1379000 — the credential on the handshake

mod r1379000_the_credential_on_the_handshake {
    //! R1379000: co-op seat offers token as `jackioh.bearer.` subprotocol; answered `jackioh.v1`.
    //! Missing credential is R148 4401; renewed token seats (R1115000); `?token=` fallback kept.
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r1379000_a_seat_offering_its_token_is_answered_jackioh_v1_and_seated() {
        let h = duos("easy").await;
        let offered = bearer_protocol(&h.host.token);
        let (client, protocol) = h
            .served
            .connect_offering(DUOS_PATH, &[WS_SUBPROTOCOL, &offered])
            .await;
        assert_eq!(protocol.as_deref(), Some(WS_SUBPROTOCOL));
        client.send_json(hello(&h.match_id)).await;
        let view = client
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
            .await;
        assert!(view.is_some(), "{:?}", client.frames());
    }

    #[tokio::test(start_paused = true)]
    async fn r1379000_a_missing_malformed_or_refused_credential_is_refused_with_4401() {
        let h = duos("easy").await;
        for offered in offers_without_a_credential() {
            let offer: Vec<&str> = offered.iter().map(String::as_str).collect();
            let (client, protocol) = h.served.connect_offering(DUOS_PATH, &offer).await;
            let echoed = (!offer.is_empty()).then_some(WS_SUBPROTOCOL);
            assert_eq!(protocol.as_deref(), echoed, "{offer:?}");
            client.send_json(hello(&h.match_id)).await;
            assert_refused_for_its_sign_in(&client, &h.host.token).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r1379000_a_renewed_token_seats_the_socket_its_refused_one_could_not() {
        let h = duos("easy").await;
        let refused = h.served.connect(DUOS_PATH, "token-expired").await;
        refused.send_json(hello(&h.match_id)).await;
        assert_refused_for_its_sign_in(&refused, "token-expired").await;

        // `seat` offers the host's own token and waits for its view.
        h.seat(&h.host).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r1379000_the_previous_clients_query_token_still_seats_a_socket_that_offers_no_credential() {
        let h = duos("easy").await;
        let address = format!("{DUOS_PATH}?token={}", encode_query(&h.host.token));
        let (client, protocol) = h.served.connect_offering(&address, &[]).await;
        assert_eq!(protocol, None);
        client.send_json(hello(&h.match_id)).await;
        let view = client
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
            .await;
        assert!(view.is_some(), "{:?}", client.frames());
    }
}

mod r2478000_co_op_and_watch_upgrades_count_against_the_accounts_budget {
    //! R2478000: a co-op or watch upgrade is one request against its account's R109 budget, and one
    //! past it is answered `forbidden` and closed with 4429, as `/ws/match`'s is.
    use jackioh_server::actor::ws_server::WATCH_PATH;
    use jackioh_server::api::http::account_key;
    use jackioh_server::config::API_REQUESTS_PER_MINUTE;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r2478000_a_co_op_or_watch_upgrade_past_the_accounts_budget_is_closed_with_4429() {
        let app = empty_test_app().await;
        let ana = account(&app, 1, "ana").await;
        for _ in 0..API_REQUESTS_PER_MINUTE {
            assert!(app.limiter.allow(&account_key(&ana.id), now_ms()));
        }
        let served = serve(&app);

        for path in [DUOS_PATH, WATCH_PATH] {
            let client = served.connect(path, &ana.token).await;
            let (_, _, refusal) = client
                .wait_for(0, PROMPTLY, |frame| {
                    frame["type"] == "error" && frame["code"] == "forbidden"
                })
                .await
                .unwrap_or_else(|| panic!("{path}: no forbidden: {:?}", client.frames()));
            assert_eq!(refusal["message"], "too many requests; slow down", "{path}");
            assert_eq!(
                client.wait_closed(PROMPTLY).await,
                Some(WS_CLOSE.rate_limited),
                "{path}"
            );
            assert!(client.of_type("view").is_empty(), "{path}: {:?}", client.frames());
        }
    }
}

mod an_account_that_is_not_active_is_refused_the_co_op_and_watch_sockets {
    //! §9.4's gate on `/ws/duos` and `/ws/watch`, as on `/ws/match` (`ws_server.rs`): a pending or
    //! banned account's upgrade is answered `forbidden` with the gate's own words and closed with
    //! R148's 4403, before any hello is read.
    use jackioh_server::actor::ws_server::WATCH_PATH;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_pending_or_banned_accounts_co_op_or_watch_upgrade_is_closed_with_4403() {
        let app = empty_test_app().await;
        let served = serve(&app);
        for (n, status, message) in [
            (1u32, "pending", "redeem an invite code to activate this account"),
            (2, "banned", "this account is banned"),
        ] {
            let user_id = format!("user-{n}");
            fake(&app).lock().await.seed_profile(json!({
                "id": uuid(n),
                "userId": user_id,
                "status": status,
            }));
            let token = add_user(&app, &user_id, &format!("{user_id}@example.test"), true);
            for path in [DUOS_PATH, WATCH_PATH] {
                let client = served.connect(path, &token).await;
                let (_, _, refusal) = client
                    .wait_for(0, PROMPTLY, |frame| {
                        frame["type"] == "error" && frame["code"] == "forbidden"
                    })
                    .await
                    .unwrap_or_else(|| panic!("{status} {path}: no forbidden: {:?}", client.frames()));
                assert_eq!(refusal["message"], message, "{status} {path}");
                assert_eq!(
                    client.wait_closed(PROMPTLY).await,
                    Some(WS_CLOSE.forbidden),
                    "{status} {path}"
                );
                assert!(
                    client.of_type("view").is_empty(),
                    "{status} {path}: {:?}",
                    client.frames()
                );
            }
        }
    }
}

// R2881000 — a friend watches a live co-op game as a 1v1 game is watched

mod r2881000_watching_a_coop_game {
    //! `/ws/watch` for a co-op game (R2881000, §9.5): a friend of either person watches that person's
    //! seat, `SPECTATE_DELAY_MS` behind and offered nothing; whom a 1v1 watch refuses, and the friend's
    //! own teammate, are refused; both seats hear the count; the watch ends after the result's view.
    use jackioh_server::actor::ws_server::WATCH_PATH;
    use jackioh_server::config::{SPECTATE_DELAY_MS, SPECTATOR_EMOTE_HAND_SIZE, SPECTATORS_PER_MATCH};

    use super::*;
    use crate::support::store::befriend;

    /// How late past `SPECTATE_DELAY_MS` a delayed view may still arrive.
    const DELAY_SLACK: Duration = Duration::from_secs(1);

    /// `who` says hello to watch `friend` in the co-op game.
    async fn watch(h: &Duos, who: &Account, friend: &Account) -> WsClient {
        let client = h.served.connect(WATCH_PATH, &who.token).await;
        client
            .send_json(json!({ "type": "hello", "matchId": h.match_id, "friendId": friend.id }))
            .await;
        settle().await;
        client
    }

    /// Let in: no refusal, the socket open.
    fn assert_admitted(client: &WsClient) {
        assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
        assert!(client.close_code().is_none(), "the watcher is let in");
    }

    async fn block(app: &Arc<App>, who: &Account, whom: &Account) {
        let (status, body) = api(
            app,
            "POST",
            "/api/blocks",
            &who.token,
            json!({ "profileId": whom.id }),
        )
        .await;
        assert_eq!(status, 204, "{body}");
    }

    /// `forbidden`, then the socket closes, and no view ever arrived: what a 1v1 watch's refusal is.
    async fn assert_forbidden(client: &WsClient) {
        let refusal = client
            .wait_for(0, PROMPTLY, |frame| {
                frame["type"] == "error" && frame["code"] == "forbidden"
            })
            .await;
        assert!(refusal.is_some(), "no forbidden: {:?}", client.frames());
        assert_eq!(
            client.wait_closed(PROMPTLY).await,
            Some(WS_CLOSE.forbidden),
            "{:?}",
            client.frames()
        );
        assert!(client.of_type("view").is_empty(), "{:?}", client.frames());
    }

    /// `forbidden`, as a refused hello gets, then the socket closes with R148's 4403.
    async fn assert_let_go(client: &WsClient) {
        let refusal = client
            .wait_for(0, PROMPTLY, |frame| {
                frame["type"] == "error" && frame["code"] == "forbidden"
            })
            .await;
        assert!(refusal.is_some(), "no forbidden: {:?}", client.frames());
        assert_eq!(
            client.wait_closed(PROMPTLY).await,
            Some(WS_CLOSE.forbidden),
            "{:?}",
            client.frames()
        );
    }

    /// The counts a seat's socket was told, in order.
    fn counts(client: &WsClient) -> Vec<Value> {
        client
            .of_type("watchers")
            .iter()
            .map(|frame| frame["count"].clone())
            .collect()
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_a_friend_watches_the_friends_coop_seat_spectate_delay_ms_late_with_no_legal_actions() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let fan = account(&h.app, 4, "Fay").await;
        befriend(&h.app, &fan, &h.host).await;
        let watcher = watch(&h, &fan, &h.host).await;
        assert_admitted(&watcher);
        let delay = ms(SPECTATE_DELAY_MS);

        let acted = Instant::now();
        h.keep(&a1, "a1-keep").await;
        let (_, at, frame) = watcher
            .wait_for(0, delay + DELAY_SLACK, |frame| {
                frame["type"] == "view" && mulligan_answered(&frame["view"]["own"])
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the keep: {:?}", watcher.frames()));

        assert!(
            at >= acted + delay,
            "shown {:?} after the state, before the delay",
            at - acted
        );
        assert_eq!(frame["legal"], json!([]), "{frame}");
        assert_eq!(frame["view"]["seat"], "a1", "the friend's seat: {frame}");
        assert!(frame.get("jloreCapped").is_none(), "{frame}");
        assert!(frame.get("economy").is_none(), "{frame}");
        for view in watcher.of_type("view") {
            assert_eq!(view["legal"], json!([]), "{view}");
            assert_eq!(view["view"]["seat"], "a1", "{view}");
        }
        // Both people hear the one watcher, after the greeting's zero.
        for seat in [&a1, &a2] {
            assert_eq!(counts(seat), vec![json!(0), json!(1)], "{:?}", seat.frames());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_a_person_who_comes_back_after_the_last_watcher_left_is_told_the_count_is_zero() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let _a2 = h.seat(&h.guest).await;
        let fan = account(&h.app, 4, "Fay").await;
        befriend(&h.app, &fan, &h.host).await;
        let watcher = watch(&h, &fan, &h.host).await;
        assert_admitted(&watcher);
        assert_eq!(counts(&a1).last(), Some(&json!(1)), "{:?}", a1.frames());
        a1.hang_up().await;
        watcher.hang_up().await;
        settle().await;
        assert_eq!(registry(&h.app).watcher_count(&h.match_id), 0);
        let back = h.seat(&h.host).await;
        assert_eq!(counts(&back), vec![json!(0)], "{:?}", back.frames());
    }

    #[tokio::test(start_paused = true)]
    async fn a_coop_game_nobody_watches_encodes_no_watcher_frame_and_a_newcomer_is_sent_the_newest_due_view()
    {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let _a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        h.keep(&a1, "a1-keep").await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + DELAY_SLACK).await;
        settle().await;
        let actor = jackioh_server::duos::registry(&h.app)
            .get(&h.match_id)
            .expect("the live co-op match");
        assert_eq!(actor.spectate_frames_encoded(), 0);

        let fan = account(&h.app, 4, "Fay").await;
        befriend(&h.app, &fan, &h.host).await;
        let watcher = watch(&h, &fan, &h.host).await;
        assert_admitted(&watcher);

        let views = watcher.of_type("view");
        assert_eq!(views.len(), 1, "{:?}", watcher.frames());
        assert_eq!(views[0]["legal"], json!([]), "{}", views[0]);
        assert!(
            mulligan_answered(&views[0]["view"]["own"]),
            "the newest due view: {}",
            views[0]
        );
        assert_eq!(actor.spectate_frames_encoded(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r3477000_a_duos_seats_view_frames_carry_a_forecast_and_its_watchers_none() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let _a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let fan = account(&h.app, 4, "Fay").await;
        befriend(&h.app, &fan, &h.host).await;
        let watcher = watch(&h, &fan, &h.host).await;
        assert_admitted(&watcher);

        h.keep(&a1, "a1-keep").await;
        watcher
            .wait_for(0, ms(SPECTATE_DELAY_MS) + DELAY_SLACK, |frame| {
                frame["type"] == "view" && mulligan_answered(&frame["view"]["own"])
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the keep: {:?}", watcher.frames()));

        let seats = a1.of_type("view");
        assert!(!seats.is_empty());
        for frame in seats {
            assert!(
                frame["forecast"]["attacks"].is_array(),
                "R3477000: the seat's forecast: {frame}"
            );
        }
        let shown = watcher.of_type("view");
        assert!(!shown.is_empty());
        for frame in shown {
            assert!(
                frame.get("forecast").is_none(),
                "R3477000: a watcher's forecast: {frame}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_a_watcher_is_held_to_the_friends_duos_view_for_and_never_sent_a_ping_or_the_ai_teams_hand()
     {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let fan = account(&h.app, 4, "Fay").await;
        befriend(&h.app, &fan, &h.host).await;
        let watcher = watch(&h, &fan, &h.host).await;
        assert_admitted(&watcher);

        // B39: A2's ping reaches A1, and the watcher of A1's seat is not sent it.
        let target = json!({ "duel": 0, "at": "hero", "side": "p2" });
        let a1_from = a1.received();
        a2.send_json(ping("thumbsUp", target.clone())).await;
        settle().await;
        assert_eq!(
            a1.of_type_since(a1_from, "ping"),
            vec![relayed("a2", "thumbsUp", &target)]
        );
        // Nothing is played while the people owe their mulligans: the watcher catches up.
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + DELAY_SLACK).await;
        settle().await;

        let seen = last_view(&watcher);
        assert_eq!(
            seen["view"],
            last_view(&a1)["view"],
            "the friend's seat's own view"
        );
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let mut unclocked = seen["view"].clone();
        unclocked["own"]["clockMs"] = Value::Null;
        assert_eq!(
            unclocked,
            serde_json::to_value(actor.view_for(DuosSeat::A1)).expect("a view serializes"),
            "the friend's `duos_view_for`, and only its clock beside it"
        );
        // The AI team's hands are counts in both duels.
        for duel in ["own", "teammate"] {
            let hand = &seen["view"][duel]["opponent"]["hand"];
            assert!(hand["count"].is_number(), "{duel}: {hand}");
            assert!(!hand.is_array(), "{duel}: {hand}");
        }
        // R2990001: its own emote hand first, then views only.
        let frames = watcher.frames();
        let (hand, views) = frames.split_first().expect("the watcher was sent frames");
        assert_eq!(hand["type"], "spectatorHand", "{hand}");
        for frame in views {
            assert_eq!(frame["type"], "view", "a watcher is sent views only: {frame}");
        }

        // R1103000: a later hello is answered with the view last sent.
        let from = watcher.received();
        watcher
            .send_json(json!({ "type": "hello", "matchId": h.match_id, "friendId": h.host.id }))
            .await;
        let (_, _, again) = watcher
            .wait_for(from, PROMPTLY, |frame| frame["type"] == "view")
            .await
            .unwrap_or_else(|| panic!("the hello went unanswered: {:?}", watcher.frames()));
        assert_eq!(again, seen);
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_a_stranger_a_blocked_pair_and_the_friends_own_teammate_are_forbidden() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let blocked = account(&h.app, 4, "Bo").await;
        befriend(&h.app, &blocked, &h.host).await;
        block(&h.app, &h.host, &blocked).await;
        // The guest is the host's friend, and their teammate in this game.
        befriend(&h.app, &h.guest, &h.host).await;

        for who in [&h.outsider, &blocked, &h.guest] {
            let client = watch(&h, who, &h.host).await;
            assert_forbidden(&client).await;
        }

        assert_eq!(registry(&h.app).watcher_count(&h.match_id), 0);
        assert_eq!(counts(&a1), vec![json!(0)], "{:?}", a1.frames());
    }

    /// A watcher of one seat is shown its teammate's duel (§13.6), so a block between the watcher and
    /// the friend's teammate, either way, refuses the hello and ends a watch already running (§9.4);
    /// the teammate ending a friendship with the watcher does not, as no friendship with them was asked.
    #[tokio::test(start_paused = true)]
    async fn r2881000_a_block_with_the_friends_teammate_forbids_the_watch_and_ends_one_running() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        let shunned = account(&h.app, 4, "Sid").await;
        let shunner = account(&h.app, 5, "Sal").await;
        let fan = account(&h.app, 6, "Fay").await;
        let mutual = account(&h.app, 7, "Mo").await;
        for who in [&shunned, &shunner, &fan, &mutual] {
            befriend(&h.app, who, &h.host).await;
        }
        befriend(&h.app, &mutual, &h.guest).await;
        // The teammate blocks one of the host's friends; another blocks the teammate.
        block(&h.app, &h.guest, &shunned).await;
        block(&h.app, &shunner, &h.guest).await;

        for who in [&shunned, &shunner] {
            let client = watch(&h, who, &h.host).await;
            assert_forbidden(&client).await;
        }
        assert_eq!(registry(&h.app).watcher_count(&h.match_id), 0);

        let first = watch(&h, &fan, &h.host).await;
        let second = watch(&h, &mutual, &h.host).await;
        assert_admitted(&first);
        assert_admitted(&second);

        // The teammate unfriends a watcher of the host's seat: still the host's friend, it watches on.
        let (status, body) = api(
            &h.app,
            "DELETE",
            &format!("/api/friends/{}", mutual.id),
            &h.guest.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        settle().await;
        assert!(
            second.close_code().is_none(),
            "an unfriend of the teammate ends no watch"
        );
        assert_eq!(registry(&h.app).watcher_count(&h.match_id), 2);

        // The teammate blocks a watcher mid-watch: it goes.
        block(&h.app, &h.guest, &fan).await;
        settle().await;
        assert_let_go(&first).await;
        assert!(second.close_code().is_none(), "the other still watches");
        for seat in [&a1, &a2] {
            assert_eq!(counts(seat).last(), Some(&json!(1)), "{:?}", seat.frames());
        }

        // A watcher blocks the teammate mid-watch: it goes too.
        block(&h.app, &mutual, &h.guest).await;
        settle().await;
        assert_let_go(&second).await;
        for seat in [&a1, &a2] {
            assert_eq!(counts(seat).last(), Some(&json!(0)), "{:?}", seat.frames());
        }
        assert_eq!(registry(&h.app).watcher_count(&h.match_id), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_a_full_coop_game_is_forbidden_to_one_watcher_more() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let mut watching = Vec::new();
        for n in 0..SPECTATORS_PER_MATCH {
            let number = 4 + u32::try_from(n).expect("a small number");
            let fan = account(&h.app, number, &format!("Fan{n}")).await;
            befriend(&h.app, &fan, &h.host).await;
            let client = watch(&h, &fan, &h.host).await;
            assert_admitted(&client);
            watching.push(client);
        }
        let number = 4 + u32::try_from(SPECTATORS_PER_MATCH).expect("a small number");
        let late = account(&h.app, number, "Late").await;
        befriend(&h.app, &late, &h.host).await;

        let refused = watch(&h, &late, &h.host).await;

        assert_forbidden(&refused).await;
        for client in &watching {
            assert!(client.close_code().is_none(), "those in still watch");
        }
        assert_eq!(counts(&a1).last(), Some(&json!(SPECTATORS_PER_MATCH)));
        assert_eq!(registry(&h.app).watcher_count(&h.match_id), SPECTATORS_PER_MATCH);
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_an_unfriend_a_block_or_a_deleted_account_lets_the_watcher_go_and_both_seats_hear_the_count()
     {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        let hosts_friend = account(&h.app, 4, "Hal").await;
        let guests_friend = account(&h.app, 5, "Gil").await;
        befriend(&h.app, &hosts_friend, &h.host).await;
        befriend(&h.app, &guests_friend, &h.guest).await;
        let first = watch(&h, &hosts_friend, &h.host).await;
        let second = watch(&h, &guests_friend, &h.guest).await;
        settle().await;
        assert_admitted(&first);
        assert_admitted(&second);
        // One cap for the game: both seats' watchers are counted together.
        for seat in [&a1, &a2] {
            assert_eq!(counts(seat).last(), Some(&json!(2)), "{:?}", seat.frames());
        }
        // A seat that comes back is told the count again.
        let a2 = h.seat(&h.guest).await;
        settle().await;
        assert_eq!(counts(&a2), vec![json!(2)], "{:?}", a2.frames());

        // The host removes their friend: that watcher goes, the other stays.
        let (status, body) = api(
            &h.app,
            "DELETE",
            &format!("/api/friends/{}", hosts_friend.id),
            &h.host.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        settle().await;
        assert_let_go(&first).await;
        assert!(second.close_code().is_none(), "the guest's friend still watches");
        for seat in [&a1, &a2] {
            assert_eq!(counts(seat).last(), Some(&json!(1)), "{:?}", seat.frames());
        }

        // The guest's friend blocks the guest.
        block(&h.app, &guests_friend, &h.guest).await;
        settle().await;
        assert_let_go(&second).await;
        for seat in [&a1, &a2] {
            assert_eq!(counts(seat).last(), Some(&json!(0)), "{:?}", seat.frames());
        }

        // A third watcher deletes their account.
        let leaver = account(&h.app, 6, "Ida").await;
        befriend(&h.app, &leaver, &h.host).await;
        let third = watch(&h, &leaver, &h.host).await;
        assert_admitted(&third);
        assert_eq!(counts(&a1).last(), Some(&json!(1)));
        let (status, body) = api(&h.app, "DELETE", "/api/account", &leaver.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
        settle().await;
        assert_let_go(&third).await;
        for seat in [&a1, &a2] {
            assert_eq!(counts(seat).last(), Some(&json!(0)), "{:?}", seat.frames());
        }
        assert_eq!(registry(&h.app).watcher_count(&h.match_id), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_a_watchers_frames_never_reach_the_coop_game() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let fan = account(&h.app, 4, "Fay").await;
        befriend(&h.app, &fan, &h.host).await;
        let watcher = watch(&h, &fan, &h.host).await;
        assert_admitted(&watcher);
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let (logged, hash, next_seq) = (h.logged().await.len(), actor.hash(), actor.next_seq());
        let (a1_from, a2_from) = (a1.received(), a2.received());

        watcher.send_json(action("w-concede", concede())).await;
        watcher
            .send_json(ping("thumbsUp", json!({ "duel": 0, "at": "hero", "side": "p2" })))
            .await;
        // A seat's hello takes no seat.
        watcher.send_json(hello(&h.match_id)).await;
        watcher.send_text("not json").await;
        settle().await;

        assert_eq!(h.logged().await.len(), logged, "nothing logged");
        assert_eq!(actor.hash(), hash, "the state is untouched");
        assert_eq!(actor.next_seq(), next_seq);
        for kind in ["ack", "error", "ping"] {
            assert!(watcher.of_type(kind).is_empty(), "{kind}: {:?}", watcher.frames());
        }
        for (seat, from) in [(&a1, a1_from), (&a2, a2_from)] {
            assert!(seat.of_type_since(from, "ping").is_empty(), "{:?}", seat.frames());
        }
        assert!(watcher.close_code().is_none(), "within its malformed budget");
    }

    /// R2990000: a co-op watcher's emote, from its own hand (R2990001), goes live to both people's
    /// sockets and the other watcher, of either seat, and never back to its sender or into the game.
    #[tokio::test(start_paused = true)]
    async fn r2990000_a_coop_watchers_emote_reaches_both_people_and_the_other_watcher_and_never_the_game() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.ai_mulligans_answered(&a1).await;
        let fan = account(&h.app, 4, "Fay").await;
        let pal = account(&h.app, 5, "Pal").await;
        befriend(&h.app, &fan, &h.host).await;
        befriend(&h.app, &pal, &h.guest).await;
        let watcher = watch(&h, &fan, &h.host).await;
        let other = watch(&h, &pal, &h.guest).await;
        assert_admitted(&watcher);
        assert_admitted(&other);
        let hands: Vec<Vec<Value>> = [&watcher, &other]
            .into_iter()
            .map(|client| {
                client
                    .of_type("spectatorHand")
                    .first()
                    .and_then(|frame| frame["emotes"].as_array().cloned())
                    .unwrap_or_else(|| panic!("no spectatorHand frame: {:?}", client.frames()))
            })
            .collect();
        for hand in &hands {
            assert_eq!(hand.len(), SPECTATOR_EMOTE_HAND_SIZE, "{hand:?}");
        }
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let (logged, hash, next_seq) = (h.logged().await.len(), actor.hash(), actor.next_seq());
        let (a1_from, a2_from) = (a1.received(), a2.received());
        let (watcher_from, other_from) = (watcher.received(), other.received());

        watcher
            .send_json(json!({ "type": "emote", "emote": hands[0][0] }))
            .await;
        settle().await;

        let expected = json!({ "type": "spectatorEmote", "watcher": fan.name, "emote": hands[0][0] });
        for (seat, from) in [(&a1, a1_from), (&a2, a2_from)] {
            assert_eq!(
                seat.of_type_since(from, "spectatorEmote"),
                vec![expected.clone()],
                "{:?}",
                seat.frames()
            );
        }
        let (_, _, frame) = other
            .wait_for(other_from, PROMPTLY, |frame| frame["type"] == "spectatorEmote")
            .await
            .unwrap_or_else(|| panic!("the other watcher never heard it: {:?}", other.frames()));
        assert_eq!(frame, expected);
        assert!(
            watcher.of_type_since(watcher_from, "spectatorEmote").is_empty(),
            "no echo"
        );
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
        assert_eq!(h.logged().await.len(), logged, "nothing logged");
        assert_eq!(actor.hash(), hash, "the state is untouched");
        assert_eq!(actor.next_seq(), next_seq);

        // R2990001: a voice line, or an emoji outside the hand, is dropped silently; R2990000: an id
        // outside the pool is answered `malformed`.
        let outside = jackioh_engine::EMOJI_EMOTE_IDS
            .iter()
            .map(|id| json!(id.as_str()))
            .find(|id| !hands[1].contains(id))
            .expect("an emoji outside the hand");
        for id in [json!("greetings"), outside, json!("sobbing")] {
            other.send_json(json!({ "type": "emote", "emote": id })).await;
        }
        settle().await;
        for seat in [&a1, &a2] {
            assert_eq!(seat.of_type("spectatorEmote").len(), 1, "{:?}", seat.frames());
        }
        let answers = other.of_type("error");
        assert_eq!(answers.len(), 1, "{:?}", other.frames());
        assert_eq!(answers[0]["code"], "malformed", "{}", answers[0]);
        assert!(other.close_code().is_none(), "within its malformed budget");
    }

    #[tokio::test(start_paused = true)]
    async fn r2881000_a_coop_watch_ends_after_the_result_view_even_once_both_seats_have_left() {
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        let fan = account(&h.app, 4, "Fay").await;
        befriend(&h.app, &fan, &h.host).await;
        let watcher = watch(&h, &fan, &h.host).await;
        assert_admitted(&watcher);

        h.concede_both(&a1, &a2).await;
        a1.hang_up().await;
        a2.hang_up().await;
        let held = registry(&h.app);
        let actor = held.get(&h.match_id).expect("the finished actor");
        assert!(actor.is_finished());
        assert!(!actor.has_open_socket(), "both people have left");
        jackioh_server::duos::sweep(&h.app).await.expect("the sweep");
        assert!(held.has(&h.match_id), "a watcher is still owed the result");

        let (_, _, last) = watcher
            .wait_for(0, ms(SPECTATE_DELAY_MS) + DELAY_SLACK, |frame| {
                frame["type"] == "view" && !frame["view"]["result"].is_null()
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the result: {:?}", watcher.frames()));
        assert_eq!(last["legal"], json!([]), "{last}");
        assert_eq!(watcher.wait_closed(PROMPTLY).await, Some(1000));
        assert_eq!(actor.watcher_count(), 0);

        jackioh_server::duos::sweep(&h.app).await.expect("the sweep");
        assert!(!held.has(&h.match_id), "reaped once its watcher had the result");
    }
}

// #3678 (`docs/implicit-states.md`, state 1): a person's seat, its queued Hello and its socket
// generation, each combination reached through `attach`, a frame, a dropped transport or `stop`

mod seat_states_3678 {
    use super::*;
    use crate::support::socket::{FakeSocket, create_fake_socket};
    use jackioh_server::actor::ws_server::{CLOSE_GOING_AWAY, CLOSE_NORMAL};
    use jackioh_server::config::{SEAT_TAKEN_CLOSE_CODE, SEAT_TAKEN_CLOSE_REASON};

    const HELLO: &str = r#"{"type":"hello"}"#;

    /// Lets a fake socket's frames cross to the actor and the actor's queue drain.
    async fn quiet(actor: &jackioh_server::duos::actor::DuosActor) {
        settle().await;
        actor.idle().await;
        settle().await;
    }

    fn views(socket: &FakeSocket) -> usize {
        socket.of_type("view").len()
    }

    /// S9, S10: a stopped actor closes the sockets it held with 1001, and one handed to it later the same.
    #[tokio::test(start_paused = true)]
    async fn a_socket_handed_to_a_stopped_duos_actor_is_closed_going_away() {
        let h = duos("easy").await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let held = create_fake_socket();
        actor.attach(DuosSeat::A1, held.socket());
        quiet(&actor).await;
        actor.stop().await;
        assert_eq!(held.close_code(), Some(CLOSE_GOING_AWAY));

        let late = create_fake_socket();
        actor.attach(DuosSeat::A1, late.socket());
        quiet(&actor).await;
        assert_eq!(late.close_code(), Some(CLOSE_GOING_AWAY));
        assert_eq!(views(&late), 0);
    }

    /// S10, R3694000: once the reaper let a finished co-op game go past its window, a socket handed to
    /// its actor through a held handle hears `MATCH_OVER_CLOSE_CODE`, as the sockets it held did, and no
    /// view: a 1001 would send its client back into R1285000's refusal.
    #[tokio::test(start_paused = true)]
    async fn r3694000_a_socket_handed_to_a_coop_actor_the_reaper_let_go_hears_the_match_is_over() {
        use jackioh_server::config::MATCH_OVER_CLOSE_CODE;
        let h = duos("easy").await;
        let a1 = h.seat(&h.host).await;
        let a2 = h.seat(&h.guest).await;
        h.concede_both(&a1, &a2).await;
        let held = registry(&h.app);
        let actor = held.get(&h.match_id).expect("the live actor");
        let ended = actor.finished_at().expect("the concedes finished the game");
        assert_eq!(
            held.reap_finished(ended + REMATCH_OFFER_TTL_MS + 1).await,
            vec![h.match_id.clone()]
        );
        assert_eq!(a1.wait_closed(PROMPTLY).await, Some(MATCH_OVER_CLOSE_CODE));

        let late = create_fake_socket();
        actor.attach(DuosSeat::A1, late.socket());
        quiet(&actor).await;
        assert_eq!(late.close_code(), Some(MATCH_OVER_CLOSE_CODE));
        assert_eq!(views(&late), 0);
    }

    /// S12, R3767000: a second socket for one seat takes it; the first is closed with
    /// `SEAT_TAKEN_CLOSE_CODE`, which its client does not reconnect on, and no grace starts: the seat was
    /// never empty (R744).
    #[tokio::test(start_paused = true)]
    async fn r3767000_a_second_socket_for_one_duos_seat_replaces_the_first_with_seat_taken() {
        let h = duos("easy").await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let first = create_fake_socket();
        actor.attach(DuosSeat::A1, first.socket());
        quiet(&actor).await;
        let second = create_fake_socket();
        actor.attach(DuosSeat::A1, second.socket());
        quiet(&actor).await;

        assert_eq!(first.close_code(), Some(SEAT_TAKEN_CLOSE_CODE));
        assert_eq!(first.close_reason().as_deref(), Some(SEAT_TAKEN_CLOSE_REASON));
        assert_eq!(second.close_code(), None);
        assert!(second.is_open());
        assert_eq!(views(&second), 1);
        assert_eq!(actor.presence(), [true, false]);
        for clock in second.of_type("clock") {
            assert!(
                clock["graceDeadlines"]["a1"].is_null(),
                "no grace starts: {clock}"
            );
        }
    }

    /// S7: a Hello queued as its socket drops runs on an empty seat and greets no one; the next
    /// socket's Hello is a new generation (R835001), answered beside the attach's own view.
    #[tokio::test(start_paused = true)]
    async fn a_hello_queued_as_its_duos_socket_drops_answers_no_one_and_the_next_socket_is_greeted() {
        let h = duos("easy").await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let first = create_fake_socket();
        actor.attach(DuosSeat::A1, first.socket());
        quiet(&actor).await;
        first.receive(HELLO);
        first.drop();
        quiet(&actor).await;
        assert_eq!(actor.presence(), [false, false]);

        let revived = create_fake_socket();
        actor.attach(DuosSeat::A1, revived.socket());
        revived.receive(HELLO);
        quiet(&actor).await;
        assert_eq!(views(&revived), 2);
        assert_eq!(actor.presence(), [true, false]);
    }

    /// S13: an AI seat holds no socket. The routes never name one (`DuosActor::seat_of` answers a1 or
    /// a2), and a socket handed to one is closed with 1000 and never greeted.
    #[tokio::test(start_paused = true)]
    async fn a_socket_handed_to_an_ai_seat_is_closed_and_never_greeted() {
        let h = duos("easy").await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        assert_eq!(actor.seat_of(&h.outsider.id), None);
        let stray = create_fake_socket();
        actor.attach(DuosSeat::B1, stray.socket());
        quiet(&actor).await;
        assert_eq!(stray.close_code(), Some(CLOSE_NORMAL));
        assert_eq!(views(&stray), 0);
        assert_eq!(actor.presence(), [false, false]);
    }

    /// A dropped socket takes no co-op seat: the running grace is left alone, so the AI takes the
    /// seat over once it ends, and no held socket is pushed out (R744, R3767000, B37).
    #[tokio::test(start_paused = true)]
    async fn a_dropped_socket_takes_no_coop_seat_so_the_grace_runs_and_the_ai_takes_over() {
        let h = duos("easy").await;
        let actor = registry(&h.app).get(&h.match_id).expect("the live actor");
        let first = create_fake_socket();
        actor.attach(DuosSeat::A1, first.socket());
        quiet(&actor).await;
        let second = create_fake_socket();
        actor.attach(DuosSeat::A2, second.socket());
        quiet(&actor).await;

        first.drop();
        quiet(&actor).await;
        assert_eq!(actor.presence(), [false, true]);

        let doomed = create_fake_socket();
        doomed.drop();
        settle().await;
        actor.attach(DuosSeat::A1, doomed.socket());
        quiet(&actor).await;

        assert!(doomed.of_type("view").is_empty());
        assert_eq!(first.close_code(), Some(ABNORMAL_CLOSE));
        assert_eq!(actor.presence(), [false, true]);
        let latest = second
            .of_type("clock")
            .last()
            .cloned()
            .expect("a clock frame reached A2");
        assert!(!latest["graceDeadlines"]["a1"].is_null(), "{latest}");

        tokio::time::sleep(ms(DISCONNECT_GRACE_MS) + PROMPTLY).await;
        quiet(&actor).await;
        assert!(actor.ai_playing(DuosSeat::A1));
    }
}

// R3731002, R3731003: a 2v2 between people, made in a private lobby (R3731000), team B two more
// sockets.

mod two_v_two {
    use super::*;
    use jackioh_server::config::JLORE_COOP_WIN;

    const SEATS: [&str; 4] = ["a1", "a2", "b1", "b2"];
    /// The seed every 2v2 here starts from (R143: the test app is in end-to-end mode, which takes a
    /// lobby's seed). A random pick freezes only its lean, so a fresh seed dealt fresh decks, and about
    /// one in a hundred drew a Cognitive Offloading in round 1 or 2, whose autopilot ended that seat's
    /// turn before the test could (#3564's flake, in `versus`).
    const VERSUS_SEED: &str = "seed-r3731002";

    /// A 2v2 started from a four-account lobby over HTTP; nobody connected yet.
    struct Versus {
        app: Arc<App>,
        served: Served,
        /// The lobby's four accounts, host first.
        lobby: Vec<Account>,
        /// Which of them sits at a1, a2, b1 and b2, as the seed's coin seated them (R3731001).
        at: [usize; 4],
        outsider: Account,
        match_id: String,
    }

    async fn versus() -> Versus {
        jackioh_cards::register_all();
        let app = empty_test_app().await;
        let mut lobby = Vec::new();
        for (n, name) in [(1, "Hana"), (2, "Gus"), (3, "Ivy"), (4, "Jo")] {
            lobby.push(account(&app, n, name).await);
        }
        let outsider = account(&app, 5, "Otto").await;
        let (status, created) = api(
            &app,
            "POST",
            "/api/lobbies",
            &lobby[0].token,
            json!({ "format": "2v2" }),
        )
        .await;
        assert_eq!(status, 201, "{created}");
        let code = created["code"].as_str().expect("a lobby code").to_string();
        for (n, who) in lobby.iter().enumerate() {
            let enter = (n > 0).then(|| ("enter", json!({})));
            let verbs = enter.into_iter().chain([
                ("pick", json!({ "random": true })),
                ("ready", json!({ "ready": true })),
            ]);
            for (verb, body) in verbs {
                let path = format!("/api/lobbies/{code}/{verb}");
                let (status, answer) = api(&app, "POST", &path, &who.token, body).await;
                assert!(status == 200 || status == 204, "{verb}: {status} {answer}");
            }
        }
        let path = format!("/api/lobbies/{code}/start");
        let (status, started) = api(
            &app,
            "POST",
            &path,
            &lobby[0].token,
            json!({ "seed": VERSUS_SEED }),
        )
        .await;
        assert_eq!(status, 200, "{started}");
        let match_id = started["matchId"].as_str().expect("a match id").to_string();
        let mut t = app.db.begin(None).await.expect("a transaction");
        let row = t
            .duos_matches_get(&match_id)
            .await
            .expect("the match")
            .expect("the 2v2's row");
        t.commit().await.expect("the commit");
        let at = [row.a1.as_str(), row.a2.as_str(), row.b1.as_str(), row.b2.as_str()].map(|id| {
            lobby
                .iter()
                .position(|who| who.id == id)
                .expect("a lobby member at each seat")
        });
        let served = serve(&app);
        Versus {
            app,
            served,
            lobby,
            at,
            outsider,
            match_id,
        }
    }

    impl Versus {
        /// The person at `slot` (a1, a2, b1, b2).
        fn person(&self, slot: usize) -> &Account {
            &self.lobby[self.at[slot]]
        }

        /// Every seat's socket, said hello, each with its first view in, by slot.
        async fn seat_all(&self) -> Vec<WsClient> {
            let mut clients = Vec::new();
            for (slot, seat) in SEATS.into_iter().enumerate() {
                let client = self.served.connect(DUOS_PATH, &self.person(slot).token).await;
                client.send_json(hello(&self.match_id)).await;
                client
                    .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
                    .await
                    .unwrap_or_else(|| panic!("hello pushed {seat} no view: {:?}", client.frames()));
                clients.push(client);
            }
            settle().await;
            clients
        }

        /// Team B's two people concede, which ends the game for team A.
        async fn team_b_concedes(&self, clients: &[WsClient]) {
            for (client, nonce) in [(&clients[2], "b1-concede"), (&clients[3], "b2-concede")] {
                let answer = act(client, nonce, concede()).await;
                assert_eq!(answer["type"], "ack", "{answer}");
            }
            settle().await;
        }

        async fn logged(&self) -> Vec<DuosActionRow> {
            let mut t = self.app.db.begin(None).await.expect("a transaction");
            let log = t.duos_actions(&self.match_id).await.expect("the log");
            t.commit().await.expect("the commit");
            log
        }
    }

    fn won_by_a(client: &WsClient) -> bool {
        last_view(client)["view"]["result"] == json!({ "outcome": "win", "winner": "a", "reason": "concede" })
    }

    #[tokio::test(start_paused = true)]
    async fn r3731002_four_sockets_play_a_two_v_two_to_its_end() {
        let v = versus().await;
        let clients = v.seat_all().await;
        for (client, seat) in clients.iter().zip(SEATS) {
            assert_eq!(last_view(client)["view"]["seat"], seat);
        }
        // Each person keeps their own hand, team B's as team A's.
        for (n, client) in clients.iter().enumerate() {
            let keep = keep_whole_hand(&last_view(client)).expect("a mulligan is owed");
            let answer = act(client, &format!("m-{n}"), keep).await;
            assert_eq!(answer["type"], "ack", "{} {answer}", SEATS[n]);
        }
        settle().await;
        assert!(clients.iter().all(|client| round_of(&last_view(client)) == 1));
        // Team A plays round 1 and hands the round to team B's people.
        for (n, client) in clients[..2].iter().enumerate() {
            let answer = act(client, &format!("a-end-{n}"), duel(json!({ "type": "endTurn" }))).await;
            assert_eq!(answer["type"], "ack", "{answer}");
        }
        settle().await;
        for (n, client) in clients[2..].iter().enumerate() {
            let frame = last_view(client);
            assert_eq!(round_of(&frame), 2, "{frame}");
            assert!(
                legal(&frame).iter().any(|entry| is_duel(entry, "endTurn")),
                "{frame}"
            );
            let answer = act(client, &format!("b-end-{n}"), duel(json!({ "type": "endTurn" }))).await;
            assert_eq!(answer["type"], "ack", "{answer}");
        }
        settle().await;
        assert!(clients.iter().all(|client| round_of(&last_view(client)) == 3));
        // Nothing of team B's was the AI's: every row of theirs is a person's own.
        for row in v.logged().await {
            let seat = row.action["seat"].as_str().unwrap_or_default();
            if seat.starts_with('b') {
                assert!(!row.nonce.starts_with(SERVER_NONCE_PREFIX), "{row:?}");
            }
        }
        // Team B concedes: all four see team A's win, and every seat of the ledger is free.
        v.team_b_concedes(&clients).await;
        assert!(
            clients.iter().all(won_by_a),
            "{:?}",
            clients.iter().map(last_view).collect::<Vec<_>>()
        );
        for (slot, seat) in SEATS.into_iter().enumerate() {
            assert_eq!(v.app.seats.of(&v.person(slot).id), None, "{seat}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3731002_a_team_b_disconnect_hands_the_seat_to_the_ai_and_its_return_takes_it_back() {
        let v = versus().await;
        let clients = v.seat_all().await;
        let (a1, b1, b2) = (&clients[0], &clients[2], &clients[3]);
        let (a1_from, from) = (a1.received(), b2.received());
        let dropped = Instant::now();
        let dropped_ms = now_ms();
        b1.hang_up().await;
        // b1's teammate is shown its grace, and then that the AI plays it.
        let (_, _, clock) = b2
            .wait_for(from, PROMPTLY, |frame| {
                frame["type"] == "clock" && !frame["graceDeadlines"]["b1"].is_null()
            })
            .await
            .unwrap_or_else(|| panic!("no clock frame named b1's grace: {:?}", b2.frames()));
        assert_eq!(
            clock["graceDeadlines"]["b1"],
            json!(dropped_ms + int(DISCONNECT_GRACE_MS)),
            "{clock}"
        );
        let (_, taken_at, taken) = b2
            .wait_for(from, ms(DISCONNECT_GRACE_MS) + PROMPTLY, |frame| {
                frame["type"] == "teammate" && frame["aiPlaying"] == true
            })
            .await
            .unwrap_or_else(|| panic!("b2 was never told the AI took b1 over: {:?}", b2.frames()));
        assert!(
            taken_at >= dropped + ms(DISCONNECT_GRACE_MS),
            "not before the grace has run"
        );
        assert_eq!(taken["connected"], json!(false), "{taken}");
        // Team A hears nothing of the other team's people.
        assert!(
            a1.of_type_since(a1_from, "teammate").is_empty(),
            "{:?}",
            a1.frames()
        );
        // No loss by disconnect.
        assert!(last_view(b2)["view"]["result"].is_null());
        // b1 is back: their seat is theirs again, and b2 is told.
        let back = v.served.connect(DUOS_PATH, &v.person(2).token).await;
        let from = b2.received();
        back.send_json(hello(&v.match_id)).await;
        let (_, _, view) = back
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "view")
            .await
            .expect("b1's view on its return");
        assert_eq!(view["view"]["seat"], "b1");
        b2.wait_for(from, PROMPTLY, |frame| {
            frame["type"] == "teammate" && frame["connected"] == true && frame["aiPlaying"] == false
        })
        .await
        .unwrap_or_else(|| panic!("b2 was never told b1 is back: {:?}", b2.frames()));
    }

    #[tokio::test(start_paused = true)]
    async fn r3731002_each_seats_view_hides_the_other_teams_hands() {
        let v = versus().await;
        let clients = v.seat_all().await;
        for (client, seat) in clients.iter().zip(SEATS) {
            let view = &last_view(client)["view"];
            assert_eq!(view["seat"], seat);
            for duel in ["own", "teammate"] {
                // The team's own hands are shown, card by card; the other team's by their count alone.
                assert!(view[duel]["you"]["hand"].is_array(), "{seat} {duel}: {view}");
                assert!(
                    view[duel]["opponent"]["hand"]["count"].is_number(),
                    "{seat} {duel}: {view}"
                );
                assert!(
                    !view[duel]["opponent"]["hand"].is_array(),
                    "{seat} {duel}: {view}"
                );
            }
            assert!(hand_len(&view["own"]) > 0, "{seat}");
        }
        // A team B person's teammate duel is the teammate's own seat's view.
        let b1 = &last_view(&clients[2])["view"];
        let b2 = &last_view(&clients[3])["view"];
        assert_eq!(hand_ids(&b1["teammate"]), hand_ids(&b2["own"]));
        assert_eq!(hand_ids(&b2["teammate"]), hand_ids(&b1["own"]));
    }

    #[tokio::test(start_paused = true)]
    async fn r3731002_a_ping_never_reaches_the_other_team() {
        let v = versus().await;
        let clients = v.seat_all().await;
        let since = |clients: &[WsClient]| clients.iter().map(WsClient::received).collect::<Vec<_>>();
        // b1 names its own hand (duel 0's Player 2): b2 alone hears it.
        let own_hand = json!({ "duel": 0, "at": "hand", "side": "p2", "index": 0 });
        let from = since(&clients);
        clients[2].send_json(ping("thumbsUp", own_hand.clone())).await;
        settle().await;
        assert_eq!(
            clients[3].of_type_since(from[3], "ping"),
            vec![relayed("b1", "thumbsUp", &own_hand)]
        );
        for n in [0, 1, 2] {
            assert!(
                clients[n].of_type_since(from[n], "ping").is_empty(),
                "{}",
                SEATS[n]
            );
        }
        // a1's ping reaches a2 and never team B.
        let hero = json!({ "duel": 0, "at": "hero", "side": "p2" });
        let from = since(&clients);
        clients[0].send_json(ping("killThis", hero.clone())).await;
        settle().await;
        assert_eq!(
            clients[1].of_type_since(from[1], "ping"),
            vec![relayed("a1", "killThis", &hero)]
        );
        for n in [0, 2, 3] {
            assert!(
                clients[n].of_type_since(from[n], "ping").is_empty(),
                "{}",
                SEATS[n]
            );
        }
        // A team B ping naming team A's hand is dropped (R643).
        let their_hand = json!({ "duel": 0, "at": "hand", "side": "p1", "index": 0 });
        let from = since(&clients);
        clients[2].send_json(ping("careful", their_hand)).await;
        settle().await;
        for n in 0..SEATS.len() {
            assert!(
                clients[n].of_type_since(from[n], "ping").is_empty(),
                "{}",
                SEATS[n]
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3731002_a_teams_concede_needs_both_its_players() {
        let v = versus().await;
        let clients = v.seat_all().await;
        // b1 offers its team's concede: b2 sees the offer, team A sees none of it, and nothing ends.
        let answer = act(&clients[2], "b1-concede", concede()).await;
        assert_eq!(answer["type"], "ack", "{answer}");
        settle().await;
        assert_eq!(last_view(&clients[3])["view"]["concedeOfferedBy"], "b1");
        assert!(last_view(&clients[0])["view"]["concedeOfferedBy"].is_null());
        // a1's offer is team A's own, and neither takes nor clears team B's.
        let answer = act(&clients[0], "a1-concede", concede()).await;
        assert_eq!(answer["type"], "ack", "{answer}");
        settle().await;
        assert_eq!(last_view(&clients[1])["view"]["concedeOfferedBy"], "a1");
        assert_eq!(last_view(&clients[3])["view"]["concedeOfferedBy"], "b1");
        assert!(
            clients
                .iter()
                .all(|client| last_view(client)["view"]["result"].is_null())
        );
        // b2 confirms: team B has conceded, and team A wins.
        let answer = act(&clients[3], "b2-concede", concede()).await;
        assert_eq!(answer["type"], "ack", "{answer}");
        settle().await;
        assert!(clients.iter().all(won_by_a));
    }

    #[tokio::test(start_paused = true)]
    async fn r3731002_a_friend_watches_a_team_b_persons_seat() {
        use jackioh_server::actor::ws_server::WATCH_PATH;
        use jackioh_server::config::SPECTATE_DELAY_MS;

        let v = versus().await;
        let clients = v.seat_all().await;
        let b1 = v.person(2);
        crate::support::store::befriend(&v.app, &v.outsider, b1).await;
        let watcher = v.served.connect(WATCH_PATH, &v.outsider.token).await;
        watcher
            .send_json(json!({ "type": "hello", "matchId": v.match_id, "friendId": b1.id }))
            .await;
        settle().await;
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
        assert!(watcher.close_code().is_none(), "the watcher is let in");
        // b1 keeps their hand: the watcher sees it from b1's seat, SPECTATE_DELAY_MS late, offered nothing.
        let keep = keep_whole_hand(&last_view(&clients[2])).expect("a mulligan is owed");
        assert_eq!(act(&clients[2], "b1-keep", keep).await["type"], "ack");
        let (_, _, frame) = watcher
            .wait_for(0, ms(SPECTATE_DELAY_MS) + PROMPTLY, |frame| {
                frame["type"] == "view" && mulligan_answered(&frame["view"]["own"])
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw b1's keep: {:?}", watcher.frames()));
        assert_eq!(frame["view"]["seat"], "b1", "{frame}");
        assert_eq!(frame["legal"], json!([]), "{frame}");
        // Every person hears the one watcher, team A's too.
        for client in &clients {
            assert!(
                client.of_type("watchers").iter().any(|frame| frame["count"] == 1),
                "{:?}",
                client.frames()
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3731003_each_of_the_four_opens_its_own_seats_replay_and_is_paid() {
        let v = versus().await;
        let clients = v.seat_all().await;
        v.team_b_concedes(&clients).await;
        assert!(clients.iter().all(won_by_a));
        let path = format!("/api/duos/matches/{}/replay", v.match_id);
        for (slot, seat) in SEATS.into_iter().enumerate() {
            let who = v.person(slot);
            let (status, replay) = api(&v.app, "GET", &path, &who.token, Value::Null).await;
            assert_eq!(status, 200, "{seat}: {replay}");
            assert_eq!(replay["seat"], seat);
            let steps = replay["steps"].as_array().expect("a replay's steps");
            assert!(
                !steps.is_empty() && steps.iter().all(|step| step["seat"] == seat),
                "{seat}"
            );
            let mut t = v.app.db.begin(None).await.expect("a transaction");
            let ledger = t.economy_ledger_get(&who.id).await.expect("the ledger");
            t.commit().await.expect("the commit");
            let paid: Vec<i64> = ledger
                .jlore
                .iter()
                .filter(|grant| grant.reason == JloreReason::Game)
                .map(|grant| grant.delta)
                .collect();
            let rate = if slot < 2 { JLORE_COOP_WIN } else { JLORE_COOP_LOSS };
            assert_eq!(paid, vec![i64::from(rate)], "{seat}");
        }
        let (status, _) = api(&v.app, "GET", &path, &v.outsider.token, Value::Null).await;
        assert_eq!(status, 404);
    }
}

// #4114 (`docs/implicit-states.md`, state 8, A10 and A10b): a co-op rebuild that lands after the
// restart drain, in flight across it or begun after it

mod registry_states_4114 {
    use super::*;
    use crate::support::socket::create_fake_socket;
    use crate::support::store::fake_ref;
    use jackioh_server::actor::ws_server::CLOSE_GOING_AWAY;

    /// A10: the drain stops every co-op actor in memory (#936). A rebuild already reading the store
    /// when it runs lands after it, and is stopped too, never left live to write its log after the
    /// store closes; a socket handed to it hears 1001 and no view.
    #[tokio::test(start_paused = true)]
    async fn a_coop_rebuild_in_flight_across_the_restart_drain_is_stopped_too() {
        let h = duos("easy").await;
        let held = registry(&h.app);
        held.stop(&h.match_id).await;

        let guard = fake_ref(&h.app).lock().await;
        let (app, match_id) = (Arc::clone(&h.app), h.match_id.clone());
        let rebuilding = tokio::spawn(async move { registry(&app).actor_for(&app, &match_id).await });
        for _ in 0..4 {
            tokio::task::yield_now().await;
        }
        assert_eq!(held.drain().await, 0);
        drop(guard);

        let actor = rebuilding
            .await
            .expect("the rebuild ran")
            .expect("the rebuild folded the match");
        assert!(!held.has(&h.match_id), "left live after the drain");
        let late = create_fake_socket();
        actor.attach(DuosSeat::A1, late.socket());
        settle().await;
        actor.idle().await;
        assert_eq!(late.close_code(), Some(CLOSE_GOING_AWAY));
        assert!(late.of_type("view").is_empty());
    }

    /// A10b: a socket upgraded before the drain whose sign-in is still being read when it runs says
    /// hello after it, so its rebuild begins after the drain. It is stopped too: the socket hears 1001
    /// and no view, and nothing is left live.
    #[tokio::test(start_paused = true)]
    async fn a_coop_rebuild_begun_after_the_restart_drain_is_stopped_too() {
        let h = duos("easy").await;
        let held = registry(&h.app);
        held.stop(&h.match_id).await;
        assert_eq!(held.drain().await, 0);

        let late = h.served.connect(DUOS_PATH, &h.host.token).await;
        late.send_json(hello(&h.match_id)).await;
        assert_eq!(late.wait_closed(PROMPTLY).await, Some(CLOSE_GOING_AWAY));
        assert!(late.of_type("view").is_empty(), "{:?}", late.frames());
        assert!(!held.has(&h.match_id), "left live after the drain");
    }

    /// A10c: a co-op match a join starts once the drain has begun has its row written and its actor
    /// stopped at once, never kept live; its people's sockets hear 1001 and reconnect to the next
    /// process. Every co-op `start` is a request's, which the drain waits for, so this guards the order
    /// rather than a path found in production.
    #[tokio::test(start_paused = true)]
    async fn a_coop_match_started_after_the_restart_drain_is_stopped_too() {
        let h = duos("easy").await;
        let held = registry(&h.app);
        let late_guest = account(&h.app, 4, "Dee").await;
        let (status, created) = api(
            &h.app,
            "POST",
            "/api/duos/rooms",
            &h.outsider.token,
            json!({ "difficulty": "easy", "random": true }),
        )
        .await;
        assert_eq!(status, 201, "{created}");
        let code = created["code"].as_str().expect("a room code");
        assert_eq!(held.drain().await, 1);

        let (status, joined) = api(
            &h.app,
            "POST",
            &format!("/api/duos/rooms/{code}/join"),
            &late_guest.token,
            json!({ "random": true }),
        )
        .await;
        assert_eq!(status, 200, "{joined}");
        let late_id = joined["matchId"].as_str().expect("a match id").to_string();
        assert!(!held.has(&late_id), "left live after the drain");

        let late = h.served.connect(DUOS_PATH, &h.outsider.token).await;
        late.send_json(hello(&late_id)).await;
        assert_eq!(late.wait_closed(PROMPTLY).await, Some(CLOSE_GOING_AWAY));
        assert!(late.of_type("view").is_empty(), "{:?}", late.frames());
        assert!(!held.has(&late_id), "left live after the drain");
    }
}
