//! `/ws/match` over a real listener and a hand-rolled RFC 6455 client: what one client can cost before its
//! token is checked (§9.8), and how it hands over its token. A frame over `MAX_FRAME_BYTES` is refused with
//! 1009, never buffered whole. The real router and registry serve it, so the first `view` names the seat.
//! Surface contract: docs/v0.3.0/SURFACE.md §2, §11.2, §11.3.
//!
//! `the_graceful_shutdown` serves through `app::serve_until`: SIGTERM (and Ctrl-C) drains instead of
//! cutting (#861).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use jackioh_server::actor::protocol::MAX_FRAME_BYTES;
use jackioh_server::actor::ws_server::{
    AttachOptions, SocketLimits, WATCH_PATH, WS_CLOSE, WS_PATH, WS_SUBPROTOCOL, bearer_protocol, handle_with,
};
use jackioh_server::app::{App, router};
use jackioh_server::config::{
    API_REQUESTS_PER_MINUTE, WATCH_HELLO_INTERVAL_MS, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ACCOUNT_FULL_REASON,
    WS_CLOSE_ADDRESS_FULL, WS_CLOSE_ADDRESS_FULL_REASON, WS_MAX_CONNECTIONS_PER_ACCOUNT,
    WS_MAX_HANDSHAKES_PER_ADDRESS,
};

use crate::support::deps::{add_user, call, fake_auth, test_app};
use crate::support::engine::playable;
use crate::support::socket::read_frame_now;
use crate::support::store::{fake, from, record_calls};

/// How long a read waits before the test calls the socket silent. Real time: the listener does real
/// I/O, so tokio's clock is not paused.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// The per-address count may be process-wide, so this file's tests run one at a time: each opens up
/// to a cap from 127.0.0.1.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn deck_size() -> usize {
    usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size")
}

pub(super) fn encode_query(raw: &str) -> String {
    raw.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

pub(super) struct Listening {
    pub(super) port: u16,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.server.abort();
    }
}

pub(super) async fn seed_matches(matches: usize) -> (Arc<App>, Vec<String>) {
    let app = test_app().await;
    let pool = playable();
    let size = deck_size();
    let mut tokens = Vec::new();
    for m in 1..=matches {
        let match_id = format!("match-{m}");
        let mut seats = Vec::new();
        for (seat, k) in [("p1", 2 * m - 1), ("p2", 2 * m)] {
            let profile_id = format!("profile-{k}");
            let user_id = format!("user-{k}");
            tokens.push(add_user(&app, &user_id, &format!("{user_id}@example.test"), true));
            fake(&app).lock().await.seed_profile(json!({
                "id": profile_id,
                "userId": user_id,
                "status": "active",
                "inMatchId": match_id,
            }));
            let deck: Vec<String> =
                if seat == "p1" { pool[..size].to_vec() } else { pool[size..size * 2].to_vec() };
            seats.push(json!({ "profileId": profile_id, "player": seat, "deck": deck }));
        }
        app.matches
            .start(
                &app,
                from(json!({
                    "matchId": match_id,
                    "seed": format!("seed-ws-{m}"),
                    "catalogVersion": jackioh_cards::catalog_version(),
                    "ranked": false,
                    "seats": seats,
                })),
            )
            .await
            .expect("the registry starts the match");
    }
    (app, tokens)
}

async fn listen_on(app: &Arc<App>) -> Listening {
    serve(router(Arc::clone(app))).await
}

/// `/ws/match` alone, held to `limits` in place of the server's own.
pub(super) async fn listen_held_to(app: &Arc<App>, limits: SocketLimits) -> Listening {
    let app = Arc::clone(app);
    let options = AttachOptions { limits, ..AttachOptions::default() };
    let upgrade = axum::routing::get(move |request: axum::extract::Request| {
        let (app, options) = (Arc::clone(&app), options.clone());
        async move { handle_with(app, request, &options).await }
    });
    serve(axum::Router::new().route(WS_PATH, upgrade)).await
}

async fn serve(service: axum::Router) -> Listening {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
    let port = listener.local_addr().expect("a bound address").port();
    let service = service.into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = tokio::spawn(async move {
        axum::serve(listener, service).await.expect("the listener serves");
    });
    Listening { port, server }
}

async fn listen_with(matches: usize) -> (Listening, Vec<String>) {
    let (app, tokens) = seed_matches(matches).await;
    (listen_on(&app).await, tokens)
}

async fn listen() -> (Listening, String) {
    let (listening, tokens) = listen_with(1).await;
    let token = tokens.into_iter().next().expect("profile-1's token");
    (listening, token)
}

pub(super) enum Opened {
    Open(Client),
    Refused(u16),
}

impl Opened {
    pub(super) fn open(self) -> Client {
        match self {
            Opened::Open(client) => client,
            Opened::Refused(status) => panic!("the upgrade was refused with {status}"),
        }
    }

    fn refused_status(self) -> u16 {
        match self {
            Opened::Open(_) => panic!("the upgrade was accepted"),
            Opened::Refused(status) => status,
        }
    }
}

pub(super) struct Client {
    stream: TcpStream,
    protocol: Option<String>,
}

pub(super) async fn open(port: u16, query: &str, protocols: &[&str]) -> Opened {
    open_at(port, &format!("{WS_PATH}?{query}"), protocols).await
}

async fn open_at(port: u16, path_and_query: &str, protocols: &[&str]) -> Opened {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.expect("the listener accepts");
    let mut request = format!(
        "GET {path_and_query} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n"
    );
    if !protocols.is_empty() {
        request.push_str(&format!("Sec-WebSocket-Protocol: {}\r\n", protocols.join(", ")));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).await.expect("the handshake is written");

    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        let read = tokio::time::timeout(READ_TIMEOUT, stream.read(&mut byte))
            .await
            .expect("the server answers the handshake")
            .unwrap_or(0);
        if read == 0 {
            break;
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head).to_string();
    let status: u16 = text.split_whitespace().nth(1).and_then(|code| code.parse().ok()).unwrap_or(0);
    if status != 101 {
        return Opened::Refused(status);
    }
    let protocol = text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("sec-websocket-protocol").then(|| value.trim().to_string())
    });
    Opened::Open(Client { stream, protocol })
}

fn query(match_id: &str) -> String {
    format!("matchId={}", encode_query(match_id))
}

/// R1379000: a client's upgrade, the token offered beside the name.
async fn open_as(port: u16, match_id: &str, token: &str) -> Opened {
    open(port, &query(match_id), &[WS_SUBPROTOCOL, &bearer_protocol(token)]).await
}

impl Client {
    /// One masked frame. A frame the server refuses may meet a socket it already closed, so a failed
    /// write is not the test's failure; the server's answer is.
    async fn send_frame(&mut self, opcode: u8, payload: &[u8]) {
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
        let _ = self.stream.write_all(&frame).await;
    }

    async fn send_text(&mut self, text: &str) {
        self.send_frame(0x1, text.as_bytes()).await;
    }

    async fn close(&mut self) -> u16 {
        self.send_frame(0x8, &1000u16.to_be_bytes()).await;
        self.close_code().await
    }

    async fn read_frame(&mut self, wait: Duration) -> Read {
        match tokio::time::timeout(wait, read_frame_now(&mut self.stream)).await {
            Err(_) => Read::Silent,
            Ok(Some((opcode, payload))) => Read::Frame(opcode, payload),
            Ok(None) => Read::Ended,
        }
    }

    /// Reads to the server's close frame and answers its code; 1006 when the stream just ends.
    pub(super) async fn close_code(&mut self) -> u16 {
        loop {
            match self.read_frame(READ_TIMEOUT).await {
                Read::Frame(0x8, payload) => {
                    return if payload.len() >= 2 {
                        u16::from_be_bytes([payload[0], payload[1]])
                    } else {
                        1005
                    };
                }
                Read::Frame(..) => continue,
                Read::Ended => return 1006,
                Read::Silent => panic!("the socket never closed"),
            }
        }
    }

    async fn next_message(&mut self, wait: Duration) -> Option<Value> {
        loop {
            match self.read_frame(wait).await {
                Read::Frame(0x1, payload) => return serde_json::from_slice(&payload).ok(),
                Read::Frame(0x8, _) | Read::Ended | Read::Silent => return None,
                Read::Frame(..) => continue,
            }
        }
    }

    pub(super) async fn first_view(&mut self) -> Value {
        loop {
            let message = self.next_message(READ_TIMEOUT).await.expect("a view frame after the attach");
            if message["type"] == "view" {
                return message["view"].clone();
            }
        }
    }

    /// The next message of `kind`, the others skipped: a hello's reply is several frames.
    async fn next_of_type(&mut self, kind: &str) -> Value {
        loop {
            let message =
                self.next_message(READ_TIMEOUT).await.unwrap_or_else(|| panic!("no `{kind}` frame arrived"));
            if message["type"] == kind {
                return message;
            }
        }
    }

    /// Every message until the socket has been silent for `quiet`, so a whole reply is read and none
    /// is mistaken for the next one's. The socket closing meanwhile is the test's failure.
    async fn messages_until_silent(&mut self, quiet: Duration) -> Vec<Value> {
        let mut seen = Vec::new();
        loop {
            match self.read_frame(quiet).await {
                Read::Frame(0x1, payload) => seen.extend(serde_json::from_slice(&payload).ok()),
                Read::Frame(0x8, _) | Read::Ended => panic!("the socket closed after {seen:?}"),
                Read::Frame(..) => continue,
                Read::Silent => return seen,
            }
        }
    }

    /// Whether the socket is still open after `wait`: every frame meanwhile is read (the `malformed`
    /// answer among them) and none may be a close or the end of the stream.
    async fn still_open_after(&mut self, wait: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() {
                return true;
            }
            match self.read_frame(left).await {
                Read::Frame(0x8, _) | Read::Ended => return false,
                Read::Frame(..) => continue,
                Read::Silent => return true,
            }
        }
    }
}

enum Read {
    Frame(u8, Vec<u8>),
    Silent,
    Ended,
}

/// A slot is freed when the server has seen its socket close, which may land a moment after the
/// client saw it.
async fn open_when_free(port: u16, query: &str, protocols: &[&str]) -> Client {
    for _ in 0..50 {
        match open(port, query, protocols).await {
            Opened::Open(client) => return client,
            Opened::Refused(429) => tokio::time::sleep(Duration::from_millis(20)).await,
            Opened::Refused(status) => panic!("the upgrade was refused with {status}"),
        }
    }
    panic!("the slot was never freed");
}

mod a_frame_is_capped_before_it_is_buffered {
    use super::*;

    #[tokio::test]
    async fn closes_with_1009_on_a_65_kib_text_frame() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let mut client = open_as(listening.port, "match-1", &token).await.open();
        assert_eq!(client.first_view().await["viewer"], "p1");

        let frame = "x".repeat(65 * 1024);
        const { assert!(65 * 1024 > MAX_FRAME_BYTES) };
        client.send_text(&frame).await;
        assert_eq!(client.close_code().await, 1009);
    }

    #[tokio::test]
    async fn still_takes_a_frame_at_the_cap() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let mut client = open_as(listening.port, "match-1", &token).await.open();
        assert_eq!(client.first_view().await["viewer"], "p1");

        client.send_text(&"x".repeat(MAX_FRAME_BYTES)).await;
        assert!(client.still_open_after(Duration::from_millis(50)).await);
    }
}

mod r9577000_sockets_per_address_and_account {
    use super::*;

    /// What the issue asks of one school or mobile network, and more than the ten it could hold before.
    const CLASS: usize = 50;

    fn seat(k: usize) -> String {
        format!("match-{}", k / 2 + 1)
    }

    /// Holds `count` handshakes of this address: each token is refused, and the peer never answers the
    /// close, so the server still counts it.
    async fn hold_handshakes(port: u16, count: usize) -> Vec<Client> {
        let mut held = Vec::new();
        for _ in 0..count {
            let mut client = open_as(port, "match-1", "not-a-token").await.open();
            assert_eq!(client.close_code().await, WS_CLOSE.unauthorized);
            held.push(client);
        }
        held
    }

    /// The one refusal a socket past a limit gets: a `forbidden` frame that says why, and a close whose code
    /// and reason a browser can read.
    async fn assert_full(client: &mut Client, code: u16, reason: &str) {
        let refusal = client.next_message(READ_TIMEOUT).await.expect("an error frame before the close");
        assert_eq!((&refusal["type"], &refusal["code"]), (&json!("error"), &json!("forbidden")));
        assert_eq!(refusal["message"], reason);
        match client.read_frame(READ_TIMEOUT).await {
            Read::Frame(0x8, payload) => {
                assert_eq!(payload[..2], code.to_be_bytes());
                assert_eq!(payload[2..], *reason.as_bytes());
            }
            _ => panic!("no close frame"),
        }
    }

    #[tokio::test]
    async fn r9577000_fifty_accounts_on_one_address_each_get_their_first_view() {
        let _serial = SERIAL.lock().await;
        let (listening, tokens) = listen_with(CLASS / 2).await;
        // All at once, as a class that sits down together: no upgrade is refused on the way.
        let opened = tokens.iter().enumerate().map(|(k, token)| async move {
            let mut client = open_as(listening.port, &seat(k), token).await.open();
            let view = client.first_view().await;
            assert_eq!(view["viewer"], if k % 2 == 0 { "p1" } else { "p2" }, "account {k}");
            client
        });
        let mut held = futures_util::future::join_all(opened).await;
        assert_eq!(held.len(), CLASS);
        for client in &mut held {
            assert!(client.still_open_after(Duration::from_millis(1)).await);
        }
    }

    #[tokio::test]
    async fn r9577000_refuses_an_addresss_handshakes_past_the_cap_with_429_and_frees_one_as_it_closes() {
        let _serial = SERIAL.lock().await;
        let (listening, tokens) = listen_with(1).await;
        // A signed-in socket is no handshake: with one held, the address still has every handshake.
        let mut playing = open_as(listening.port, "match-1", &tokens[0]).await.open();
        playing.first_view().await;
        let mut held = hold_handshakes(listening.port, WS_MAX_HANDSHAKES_PER_ADDRESS).await;

        // The refusal comes before the token is read, so a good one is refused as well.
        assert_eq!(open_as(listening.port, "match-1", "not-a-token").await.refused_status(), 429);
        assert_eq!(open_as(listening.port, "match-1", &tokens[1]).await.refused_status(), 429);
        assert!(playing.still_open_after(Duration::from_millis(50)).await, "a flood ends no game");

        held.pop();
        let credential = bearer_protocol(&tokens[1]);
        let mut second =
            open_when_free(listening.port, &query("match-1"), &[WS_SUBPROTOCOL, &credential]).await;
        assert_eq!(second.first_view().await["viewer"], "p2");
        // It signed in, so its handshake is the address's again, and only that one.
        held.extend(hold_handshakes(listening.port, 1).await);
        assert_eq!(open_as(listening.port, "match-1", "not-a-token").await.refused_status(), 429);
    }

    #[tokio::test]
    async fn r9577000_counts_a_socket_refused_for_a_bad_token_only_until_it_closes() {
        let _serial = SERIAL.lock().await;
        let (listening, _token) = listen().await;
        // More refused sockets than the cap in turn: each holds its handshake only until it closes.
        for _ in 0..=WS_MAX_HANDSHAKES_PER_ADDRESS {
            let mut refused = open_when_free(
                listening.port,
                &query("match-1"),
                &[WS_SUBPROTOCOL, &bearer_protocol("not-a-token")],
            )
            .await;
            assert_eq!(refused.close_code().await, 4401);
        }
    }

    #[tokio::test]
    async fn r9577000_a_handshake_that_never_upgrades_is_not_counted_on() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        for _ in 0..=WS_MAX_HANDSHAKES_PER_ADDRESS {
            // No `Sec-WebSocket-Key`: refused after it is counted.
            let mut stream = TcpStream::connect(("127.0.0.1", listening.port)).await.expect("a connection");
            let request = format!(
                "GET {WS_PATH} HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade, close\r\n\
                 Sec-WebSocket-Version: 13\r\n\r\n"
            );
            stream.write_all(request.as_bytes()).await.expect("the request is written");
            let mut answer = [0u8; 12];
            stream.read_exact(&mut answer).await.expect("a status line");
            assert_eq!(&answer, b"HTTP/1.1 400");
        }
        let mut client = open_as(listening.port, "match-1", &token).await.open();
        assert_eq!(client.first_view().await["viewer"], "p1");
    }

    #[tokio::test]
    async fn r9577000_r9577001_an_account_past_its_own_limit_is_told_so_and_its_neighbor_plays_on() {
        let _serial = SERIAL.lock().await;
        let (listening, tokens) = listen_with(1).await;
        let credential = bearer_protocol(&tokens[0]);
        // A watcher's socket waits for its hello, so nothing replaces these.
        const PAST: usize = 3;
        let mut watching = Vec::new();
        for _ in 0..WS_MAX_CONNECTIONS_PER_ACCOUNT + PAST {
            let opened = open_at(listening.port, WATCH_PATH, &[WS_SUBPROTOCOL, &credential]).await;
            watching.push(opened.open());
        }
        let mut held = Vec::new();
        for mut client in watching {
            let answered = tokio::time::timeout(Duration::from_millis(500), client.stream.peek(&mut [0u8]))
                .await
                .is_ok();
            if answered {
                assert_full(&mut client, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ACCOUNT_FULL_REASON).await;
            } else {
                held.push(client);
            }
        }
        assert_eq!(held.len(), WS_MAX_CONNECTIONS_PER_ACCOUNT);

        let mut refused = open_as(listening.port, "match-1", &tokens[0]).await.open();
        assert_full(&mut refused, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ACCOUNT_FULL_REASON).await;
        let mut neighbor = open_as(listening.port, "match-1", &tokens[1]).await.open();
        assert_eq!(neighbor.first_view().await["viewer"], "p2");

        // One tab closed, and the game opens on one of the client's retries.
        drop(held.pop());
        for _ in 0..50 {
            let mut retry = open_as(listening.port, "match-1", &tokens[0]).await.open();
            let answer = retry.next_message(READ_TIMEOUT).await.expect("a frame");
            if answer["type"] != "error" {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the closed tab still counts");
    }

    #[tokio::test]
    async fn r9577000_a_seat_reconnected_over_and_over_is_never_refused_and_holds_no_more_than_the_limit() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        // Each socket replaces the last, and no peer answers its close, as a phone that changed networks:
        // the server would hold every one of them for its closing handshake.
        let mut opened = Vec::new();
        for _ in 0..WS_MAX_CONNECTIONS_PER_ACCOUNT * 3 {
            let mut client = open_as(listening.port, "match-1", &token).await.open();
            assert_eq!(client.first_view().await["viewer"], "p1");
            opened.push(client);
        }
        let mut ended = Vec::new();
        for client in &mut opened {
            ended.push(loop {
                match client.read_frame(Duration::from_millis(50)).await {
                    Read::Frame(..) => continue,
                    Read::Ended => break true,
                    Read::Silent => break false,
                }
            });
        }
        // The oldest are cut, the newest is the game's.
        let cut = opened.len() - WS_MAX_CONNECTIONS_PER_ACCOUNT;
        assert_eq!(ended.iter().position(|ended| !ended), Some(cut), "{ended:?}");
        assert!(!ended[cut..].contains(&true), "{ended:?}");
    }

    #[tokio::test]
    async fn r9577000_r9577001_a_full_address_says_so_and_still_takes_its_own_player_back() {
        let _serial = SERIAL.lock().await;
        let (app, tokens) = seed_matches(2).await;
        let limits = SocketLimits { connections_per_address: 3, ..SocketLimits::default() };
        let listening = listen_held_to(&app, limits).await;
        let mut held = Vec::new();
        // The first account's second socket replaces its first, whose close nobody answers: three counted.
        for k in [0, 1, 0] {
            let mut client = open_as(listening.port, "match-1", &tokens[k]).await.open();
            client.first_view().await;
            held.push(client);
        }

        let mut refused = open_as(listening.port, "match-2", &tokens[2]).await.open();
        assert_full(&mut refused, WS_CLOSE_ADDRESS_FULL, WS_CLOSE_ADDRESS_FULL_REASON).await;
        // Its closed socket makes the room its next one takes.
        let mut back = open_as(listening.port, "match-1", &tokens[0]).await.open();
        assert_eq!(back.first_view().await["viewer"], "p1");

        drop(held);
        drop(back);
        for _ in 0..50 {
            let mut retry = open_as(listening.port, "match-2", &tokens[2]).await.open();
            if retry.next_message(READ_TIMEOUT).await.expect("a frame")["type"] != "error" {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the closed sockets still count");
    }
}

mod r1379000_the_credential_on_the_handshake {
    use super::*;

    /// The refusal a socket with no usable credential gets: one `forbidden` frame, "sign in first",
    /// the token nowhere in it, then 4401.
    // R1379000, R148, R1115000: sign-in refusals and the renewed token.
    async fn assert_refused_for_its_sign_in(client: &mut Client, token: &str) {
        let refusal = client.next_message(READ_TIMEOUT).await.expect("an error frame before the close");
        assert_eq!(refusal["type"], "error");
        assert_eq!(refusal["code"], "forbidden");
        assert_eq!(refusal["message"], "sign in first");
        let text = refusal.to_string();
        assert!(!text.contains(token), "{text}");
        assert!(!text.contains(&bearer_protocol(token)), "{text}");
        assert_eq!(client.close_code().await, 4401);
    }

    #[test]
    fn r1379000_a_credential_is_the_tokens_utf_8_in_base64url_without_padding() {
        // SURFACE §11.3: the web pins the same vectors (`socketProtocols.test.ts`).
        assert_eq!(bearer_protocol("tök?>"), "jackioh.bearer.dMO2az8-");
        assert_eq!(bearer_protocol("tök?"), "jackioh.bearer.dMO2az8");
    }

    #[tokio::test]
    async fn r1379000_authenticates_the_offered_credential_and_echoes_only_the_protocol_name() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let mut client = open_as(listening.port, "match-1", &token).await.open();
        assert_eq!(client.protocol.as_deref(), Some(WS_SUBPROTOCOL));
        assert_eq!(client.first_view().await["viewer"], "p1");
    }

    #[tokio::test]
    async fn r1379000_a_missing_malformed_or_refused_credential_is_refused_with_4401_and_never_reflected() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let expired = bearer_protocol("token-expired");
        let offers: [&[&str]; 6] = [
            &[],
            &[WS_SUBPROTOCOL],
            &[WS_SUBPROTOCOL, "jackioh.bearer.!!!"],
            &[WS_SUBPROTOCOL, "jackioh.bearer."],
            &[WS_SUBPROTOCOL, &expired],
            &[WS_SUBPROTOCOL, &token],
        ];
        for offered in offers {
            let mut client = open(listening.port, &query("match-1"), offered).await.open();
            let echoed = (!offered.is_empty()).then_some(WS_SUBPROTOCOL);
            assert_eq!(client.protocol.as_deref(), echoed, "{offered:?}");
            assert_refused_for_its_sign_in(&mut client, &token).await;
        }
    }

    #[tokio::test]
    async fn r1379000_a_malformed_credential_never_falls_back_to_the_query() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let address = format!("{}&token={}", query("match-1"), encode_query(&token));
        let mut client = open(listening.port, &address, &[WS_SUBPROTOCOL, "jackioh.bearer.!!!"]).await.open();
        assert_refused_for_its_sign_in(&mut client, &token).await;
    }

    #[tokio::test]
    async fn r1379000_a_renewed_token_opens_the_socket_its_refused_one_could_not() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let mut refused = open_as(listening.port, "match-1", "token-expired").await.open();
        assert_refused_for_its_sign_in(&mut refused, "token-expired").await;

        let mut renewed = open_as(listening.port, "match-1", &token).await.open();
        assert_eq!(renewed.protocol.as_deref(), Some(WS_SUBPROTOCOL));
        assert_eq!(renewed.first_view().await["viewer"], "p1");
    }

    /// #7257: the address is never read, so a valid `?token=` on a socket that offers no credential, or
    /// only `jackioh.v1`, is the missing credential's refusal.
    #[tokio::test]
    async fn r1379000_a_query_token_without_an_offered_credential_is_refused_with_4401() {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let address = format!("{}&token={}", query("match-1"), encode_query(&token));
        let offers: [&[&str]; 2] = [&[], &[WS_SUBPROTOCOL]];
        for offered in offers {
            let mut client = open(listening.port, &address, offered).await.open();
            let echoed = (!offered.is_empty()).then_some(WS_SUBPROTOCOL);
            assert_eq!(client.protocol.as_deref(), echoed, "{offered:?}");
            assert_refused_for_its_sign_in(&mut client, &token).await;
        }
    }

    /// #3490's expired session (#3516): a token that no longer verifies cannot open the seat again,
    /// though its first socket is still attached.
    #[tokio::test]
    async fn an_ended_session_cannot_reopen_the_seat_it_held() {
        let _serial = SERIAL.lock().await;
        let (app, tokens) = seed_matches(1).await;
        let listening = listen_on(&app).await;
        let token = &tokens[0];
        let mut first = open_as(listening.port, "match-1", token).await.open();
        assert_eq!(first.first_view().await["viewer"], "p1");

        // The provider ended the session (R194), as R3214000's does.
        fake_auth(&app).revoke_token(token);
        let mut again = open_as(listening.port, "match-1", token).await.open();
        assert_refused_for_its_sign_in(&mut again, token).await;
    }
}

mod a_finished_matchs_seats_may_reopen_its_socket {
    //! §9.5: the rematch window lets finished match seats return; outsiders are refused (§9.1), until
    //! the retention purge (`REMATCH_OFFER_TTL_MS`, R1285000).
    use super::*;

    use jackioh_server::app::now_ms;
    use jackioh_server::config::REMATCH_OFFER_TTL_MS;
    use jackioh_server::db::store::{MatchActionRow, MatchRow};

    fn clocks(now: i64) -> Value {
        json!({
            "turnDeadline": null,
            "promptDeadline": null,
            "graceDeadline": { "p1": null, "p2": null },
            "ceilingAt": now + 3_600_000,
        })
    }

    /// Two profiles with tokens and the finished match between them, as a recorded result leaves it:
    /// ended `ended_ago_ms` ago on p1's concession. Returns the app and both tokens.
    async fn seed_finished_seats(ended_ago_ms: i64) -> (Arc<App>, String, String) {
        let app = test_app().await;
        let pool = playable();
        let size = deck_size();
        let mut tokens = Vec::new();
        for k in [1, 2] {
            let profile_id = format!("reopen-profile-{k}");
            let user_id = format!("reopen-user-{k}");
            tokens.push(add_user(&app, &user_id, &format!("{user_id}@example.test"), true));
            fake(&app).lock().await.seed_profile(json!({
                "id": profile_id,
                "userId": user_id,
                "status": "active",
            }));
        }
        let now = now_ms();
        let ended = now - ended_ago_ms;
        let row: MatchRow = from(json!({
            "id": "match-reopened",
            "seed": "seed-reopened",
            "players": ["reopen-profile-1", "reopen-profile-2"],
            "decks": [pool[..size].to_vec(), pool[size..size * 2].to_vec()],
            "catalogVersion": jackioh_cards::catalog_version(),
            "ranked": false,
            "status": "finished",
            "createdAt": ended,
            "finishedAt": ended,
            "clocks": clocks(now),
            "portraits": ["vanilla", "vanilla"],
        }));
        let conceded: MatchActionRow = from(json!({
            "matchId": "match-reopened",
            "seq": 1,
            "action": { "type": "concede", "playerId": "p1", "nonce": "reopen-concede" },
            "at": ended,
        }));
        let mut tx = app.db.begin(None).await.expect("begin");
        tx.matches_create(&row).await.expect("matches_create");
        tx.matches_append_actions(&[conceded]).await.expect("matches_append_actions");
        tx.commit().await.expect("commit");
        let mut tokens = tokens.into_iter();
        (app, tokens.next().expect("seat one's token"), tokens.next().expect("seat two's token"))
    }

    async fn serve_finished(app: Arc<App>) -> Listening {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let port = listener.local_addr().expect("a bound address").port();
        let service = router(app).into_make_service_with_connect_info::<std::net::SocketAddr>();
        let server = tokio::spawn(async move {
            axum::serve(listener, service).await.expect("the listener serves");
        });
        Listening { port, server }
    }

    #[tokio::test]
    async fn a_seat_reopens_its_socket_on_its_finished_match() {
        let _serial = SERIAL.lock().await;
        let (app, _p1, p2) = seed_finished_seats(0).await;
        let listening = serve_finished(app).await;
        let mut client = open_as(listening.port, "match-reopened", &p2).await.open();
        assert_eq!(client.first_view().await["viewer"], "p2");
    }

    #[tokio::test]
    async fn another_profiles_finished_match_is_still_refused() {
        let _serial = SERIAL.lock().await;
        let (app, _p1, _p2) = seed_finished_seats(0).await;
        let user_id = "reopen-user-3";
        let token = add_user(&app, user_id, &format!("{user_id}@example.test"), true);
        fake(&app).lock().await.seed_profile(json!({
            "id": "reopen-profile-3",
            "userId": user_id,
            "status": "active",
        }));
        let listening = serve_finished(app).await;
        let mut client = open_as(listening.port, "match-reopened", &token).await.open();
        let refusal = client.next_message(READ_TIMEOUT).await.expect("an error frame before the close");
        assert_eq!(refusal["type"], "error");
        assert_eq!(client.close_code().await, 4403);
    }

    #[tokio::test]
    async fn r1285000_a_seat_is_refused_its_finished_matchs_socket_once_the_rematch_window_has_passed() {
        let _serial = SERIAL.lock().await;
        let (app, _p1, p2) = seed_finished_seats(REMATCH_OFFER_TTL_MS + 1).await;
        let listening = serve_finished(Arc::clone(&app)).await;
        let mut client = open_as(listening.port, "match-reopened", &p2).await.open();
        let refusal = client.next_message(READ_TIMEOUT).await.expect("an error frame before the close");
        assert_eq!(refusal["type"], "error");
        assert_eq!(refusal["message"], "you're not in that match");
        assert_eq!(client.close_code().await, 4403);
        assert!(!app.matches.has("match-reopened"));
        assert!(app.bug_reports.recorded().is_empty());
    }

    #[tokio::test]
    async fn r1285000_a_finished_match_whose_log_was_purged_is_not_found_inside_its_window() {
        let _serial = SERIAL.lock().await;
        let (app, _p1, p2) = seed_finished_seats(0).await;
        fake(&app).lock().await.tables.match_actions.clear();
        let listening = serve_finished(Arc::clone(&app)).await;
        let mut client = open_as(listening.port, "match-reopened", &p2).await.open();
        let refusal = client.next_message(READ_TIMEOUT).await.expect("an error frame before the close");
        assert_eq!(refusal["type"], "error");
        assert_eq!(client.close_code().await, 4404);
        assert!(!app.matches.has("match-reopened"));
        assert!(app.bug_reports.recorded().is_empty());
    }
}

mod banned_profiles_are_refused_the_match_socket {
    //! §9.4's gate on `/ws/match` (#887): a banned account's socket is refused, unbanning opens it.
    use super::*;
    use crate::support::deps::empty_test_app;
    use jackioh_server::db::store::ProfileStatus;

    /// R144: a live match without fixtures, avoiding the profile-1 id collision.
    async fn listen_bannable() -> (Arc<App>, Listening, String) {
        let app = empty_test_app().await;
        let pool = playable();
        let size = deck_size();
        let token = add_user(&app, "user-1", "user-1@example.test", true);
        add_user(&app, "user-2", "user-2@example.test", true);
        fake(&app).lock().await.seed_profile(json!({
            "id": "profile-1",
            "userId": "user-1",
            "status": "active",
            "inMatchId": "match-1",
        }));
        fake(&app).lock().await.seed_profile(json!({
            "id": "profile-2",
            "userId": "user-2",
            "status": "active",
            "inMatchId": "match-1",
        }));
        app.matches
            .start(
                &app,
                from(json!({
                    "matchId": "match-1",
                    "seed": "seed-ws-ban",
                    "catalogVersion": jackioh_cards::catalog_version(),
                    "ranked": false,
                    "seats": [
                        { "profileId": "profile-1", "player": "p1", "deck": pool[..size].to_vec() },
                        { "profileId": "profile-2", "player": "p2", "deck": pool[size..size * 2].to_vec() },
                    ],
                })),
            )
            .await
            .expect("the registry starts the match");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let port = listener.local_addr().expect("a bound address").port();
        let service = router(Arc::clone(&app)).into_make_service_with_connect_info::<std::net::SocketAddr>();
        let server = tokio::spawn(async move {
            axum::serve(listener, service).await.expect("the listener serves");
        });
        (app, Listening { port, server }, token)
    }

    async fn set_status(app: &Arc<App>, profile_id: &str, status: ProfileStatus) {
        let mut tx = app.db.begin(Some(profile_id)).await.expect("a transaction opens");
        tx.profiles_set_status(profile_id, status).await.expect("the status is set");
        tx.commit().await.expect("the transaction commits");
    }

    #[tokio::test]
    async fn banned_profile_is_refused_the_socket_and_unbanned_is_opened() {
        let _serial = SERIAL.lock().await;
        let (app, listening, token) = listen_bannable().await;

        set_status(&app, "profile-1", ProfileStatus::Banned).await;
        let mut refused = open_as(listening.port, "match-1", &token).await.open();
        let refusal = refused.next_message(READ_TIMEOUT).await.expect("an error frame before the close");
        assert_eq!(refusal["type"], "error");
        assert_eq!(refused.close_code().await, 4403);

        set_status(&app, "profile-1", ProfileStatus::Active).await;
        let mut client = open_as(listening.port, "match-1", &token).await.open();
        assert_eq!(client.first_view().await["viewer"], "p1");
    }
}

mod r2478000_upgrades_count_against_the_accounts_budget {
    use super::*;

    #[tokio::test]
    async fn r2478000_a_burst_of_upgrades_past_the_accounts_budget_is_refused_before_any_store_call() {
        let _serial = SERIAL.lock().await;
        let (app, tokens) = seed_matches(1).await;
        let listening = listen_on(&app).await;

        // R2478000, R109: the API spends profile-1's whole budget, teaching the server whose it is.
        for _ in 0..API_REQUESTS_PER_MINUTE {
            let (status, ..) = call(&app, "GET", "/api/auth/me", Some(&tokens[0]), Value::Null).await;
            assert_eq!(status, 200);
        }
        let calls = record_calls(&app).await;

        for _ in 0..5 {
            let mut client = open_as(listening.port, "match-1", &tokens[0]).await.open();
            let refusal = client.next_message(READ_TIMEOUT).await.expect("an error frame before the close");
            assert_eq!(refusal["type"], "error");
            assert_eq!(refusal["code"], "forbidden");
            assert_eq!(refusal["message"], "too many requests; slow down");
            assert_eq!(client.close_code().await, WS_CLOSE.rate_limited);
        }
        assert_eq!(*calls.lock().expect("call log"), Vec::<String>::new());

        // R157: the other seat's account has its own budget.
        let mut other = open_as(listening.port, "match-1", &tokens[1]).await.open();
        assert_eq!(other.first_view().await["viewer"], "p2");
    }
}

mod a_socket_paths_plain_request_is_the_apis {
    //! SURFACE §11.2: only a WebSocket handshake (`Upgrade: websocket`) on a socket's path reaches the
    //! socket; anything else there is an ordinary API request, which serves no route there.
    use super::*;
    use jackioh_server::actor::ws_server::{SOCIAL_PATH, WATCH_PATH, WS_DUOS_PATH};

    #[tokio::test]
    async fn a_get_with_no_upgrade_on_each_socket_path_answers_as_a_path_nobody_serves() {
        let app = test_app().await;
        let (_, _, unknown) = call(&app, "GET", "/api/no-such-route", None, Value::Null).await;
        assert_eq!(unknown["error"]["code"], json!("not_found"));
        for path in [WS_PATH, WATCH_PATH, SOCIAL_PATH, WS_DUOS_PATH] {
            let (status, _, body) = call(&app, "GET", path, None, Value::Null).await;
            assert_eq!((status, &body), (404, &unknown), "{path}");
        }
    }
}

mod the_graceful_shutdown {
    use super::*;

    use jackioh_server::app::{serve_until, shutdown_signal, spawn_start};
    use jackioh_server::config::SHUTDOWN_DRAIN_SECONDS;

    use crate::support::deps::record_logs;

    async fn request(port: u16, path: &str) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.expect("the listener accepts");
        stream
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .expect("the request is written");
        stream
    }

    async fn status_of(mut stream: TcpStream) -> u16 {
        let mut raw = Vec::new();
        tokio::time::timeout(READ_TIMEOUT, stream.read_to_end(&mut raw))
            .await
            .expect("the server answers the request")
            .expect("the request's bytes read");
        String::from_utf8_lossy(&raw)
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0)
    }

    #[tokio::test]
    async fn a_sigterm_lets_the_request_in_flight_finish_closes_every_socket_with_1001_stops_the_loops_and_returns()
     {
        let _serial = SERIAL.lock().await;
        let logs = record_logs();
        let shutdown = shutdown_signal().expect("the shutdown signal installs");
        let drain = Duration::from_secs(u64::try_from(SHUTDOWN_DRAIN_SECONDS).unwrap_or(0));
        let (app, tokens) = seed_matches(1).await;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let port = listener.local_addr().expect("a bound address").port();
        let server = tokio::spawn(serve_until(Arc::clone(&app), listener, shutdown, drain));
        let mut client = open_as(port, "match-1", &tokens[0]).await.open();
        assert_eq!(client.first_view().await["viewer"], "p1");

        // Hold the fake store's lock so the readiness probe's `ping` cannot answer: the request is in
        // flight when SIGTERM arrives.
        let tables = fake(&app);
        let guard = tables.lock().await;
        let inflight = request(port, "/readyz").await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        let started = std::time::Instant::now();
        tokio::process::Command::new("sh")
            .arg("-c")
            .arg(format!("kill -TERM {}", std::process::id()))
            .status()
            .await
            .expect("the kill runs");
        let deadline = tokio::time::Instant::now() + READ_TIMEOUT;
        while logs.named("server.draining").is_empty() {
            assert!(tokio::time::Instant::now() < deadline, "the drain starts");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        drop(guard);
        assert_eq!(status_of(inflight).await, 200);
        assert_eq!(client.close_code().await, 1001);
        client.send_frame(0x8, &1000u16.to_be_bytes()).await;
        tokio::time::timeout(drain, server)
            .await
            .expect("serve_until ends inside the drain")
            .expect("serve_until's task ends")
            .expect("serve_until answers Ok");
        assert!(started.elapsed() < drain, "the drain ends inside its bound");
        let stopped: Vec<String> = logs
            .named("loop.stopped")
            .iter()
            .map(|entry| entry.data["loop"].as_str().unwrap_or("").to_string())
            .collect();
        assert_eq!(
            stopped,
            vec![
                "matchmaker".to_string(),
                "series.sweeper".to_string(),
                "matches.reaper".to_string(),
                "retention.purge".to_string(),
                "challenges.sweeper".to_string(),
                "duos.sweeper".to_string(),
                "battlegrounds.sweeper".to_string(),
                "daily.sweeper".to_string(),
                "admin.daily".to_string(),
                "puzzles.pool".to_string(),
                "puzzles.rush".to_string(),
            ]
        );
        let halted = logs.named("server.stopped");
        assert_eq!(halted.len(), 1);
        assert_eq!(halted[0].data["matches"], json!(1));
        assert!(logs.named("server.drain_timed_out").is_empty());
    }

    #[tokio::test]
    async fn stops_waiting_at_the_drain_bound_for_a_socket_that_never_answers_the_close() {
        let _serial = SERIAL.lock().await;
        let logs = record_logs();
        let (stop, waiting) = tokio::sync::oneshot::channel::<()>();
        let drain = Duration::from_millis(500);
        let (app, tokens) = seed_matches(1).await;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let port = listener.local_addr().expect("a bound address").port();
        let server = tokio::spawn(serve_until(
            Arc::clone(&app),
            listener,
            async move {
                let _ = waiting.await;
            },
            drain,
        ));
        let mut client = open_as(port, "match-1", &tokens[0]).await.open();
        assert_eq!(client.first_view().await["viewer"], "p1");

        let started = std::time::Instant::now();
        stop.send(()).expect("serve_until waits for the shutdown");
        tokio::time::timeout(READ_TIMEOUT, server)
            .await
            .expect("serve_until ends")
            .expect("serve_until's task ends")
            .expect("serve_until answers Ok");
        assert!(started.elapsed() >= drain, "the drain waits out its bound");
        assert_eq!(client.close_code().await, 1001);
        assert_eq!(logs.named("server.drain_timed_out").len(), 1);
        assert!(logs.named("server.stopped").is_empty());
    }

    /// R5296000: a rematch's create or a lobby's Start on its own task holds the drain open until it
    /// ends, so it never runs on against a closed store.
    #[tokio::test]
    async fn r5296000_the_drain_waits_for_a_start_on_its_own_task() {
        let _serial = SERIAL.lock().await;
        let logs = record_logs();
        let (stop, waiting) = tokio::sync::oneshot::channel::<()>();
        let (go, held) = tokio::sync::oneshot::channel::<()>();
        let (app, _tokens) = seed_matches(1).await;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let mut server = tokio::spawn(serve_until(
            Arc::clone(&app),
            listener,
            async move {
                let _ = waiting.await;
            },
            READ_TIMEOUT,
        ));
        let start = spawn_start(&app, async move {
            let _ = held.await;
            "made"
        });

        stop.send(()).expect("serve_until waits for the shutdown");
        assert!(
            tokio::time::timeout(Duration::from_millis(500), &mut server).await.is_err(),
            "the drain ended while a start ran"
        );
        assert!(logs.named("server.stopped").is_empty());
        go.send(()).expect("the start waits");
        assert_eq!(start.await.expect("the start ends"), "made");
        tokio::time::timeout(READ_TIMEOUT, server)
            .await
            .expect("serve_until ends")
            .expect("serve_until's task ends")
            .expect("serve_until answers Ok");
        assert_eq!(logs.named("server.stopped").len(), 1);
        assert!(logs.named("server.drain_timed_out").is_empty());
    }
}

mod r2686000_player_hello_limit {
    //! R2686000: later hellos on one socket are answered at most once per `WATCH_HELLO_INTERVAL_MS`, a new
    //! socket's first at once; actions are never held (a watcher's are R2609000's).
    use super::*;

    const HELLO_BURST: usize = 10;
    /// The silence that ends a reply: longer than a hello's task, so each of the burst would get a
    /// view were only R835001's coalescing holding it, and short enough to keep the burst in one interval.
    const HELLO_SETTLE: Duration = Duration::from_millis(25);

    fn hello() -> String {
        json!({ "type": "hello", "matchId": "match-1" }).to_string()
    }

    fn views(messages: &[Value]) -> usize {
        messages.iter().filter(|message| message["type"] == "view").count()
    }

    #[tokio::test]
    async fn r2686000_match_hellos_are_answered_once_per_interval_actions_continue_and_a_new_generation_answers_at_once()
     {
        let _serial = SERIAL.lock().await;
        let (listening, token) = listen().await;
        let mut client = open_as(listening.port, "match-1", &token).await.open();
        let attach = client.first_view().await;
        let hand: Vec<Value> = attach["you"]["hand"]
            .as_array()
            .expect("a hand")
            .iter()
            .map(|card| card["instanceId"].clone())
            .collect();
        client.messages_until_silent(HELLO_SETTLE).await;

        let interval = Duration::from_millis(u64::try_from(WATCH_HELLO_INTERVAL_MS).expect("a duration"));
        let started = tokio::time::Instant::now();
        client.send_text(&hello()).await;
        client.next_of_type("view").await;
        let mut answered = 1;
        client.messages_until_silent(HELLO_SETTLE).await;
        for _ in 1..HELLO_BURST {
            client.send_text(&hello()).await;
            answered += views(&client.messages_until_silent(HELLO_SETTLE).await);
        }
        assert!(started.elapsed() < interval, "the burst outlasted one interval");
        assert_eq!(answered, 1, "ten hellos inside one interval cost one view");

        // An action is neither delayed nor refused by the hello limit while the gate is closed.
        client
            .send_text(
                &json!({
                    "type": "action",
                    "action": { "type": "mulligan", "keep": hand, "nonce": "keep-r2686000" },
                })
                .to_string(),
            )
            .await;
        assert_eq!(client.next_of_type("ack").await["nonce"], "keep-r2686000");
        client.messages_until_silent(HELLO_SETTLE).await;

        // An interval after the answered hello, another is answered.
        tokio::time::sleep(interval).await;
        client.send_text(&hello()).await;
        client.next_of_type("view").await;
        assert_eq!(views(&client.messages_until_silent(HELLO_SETTLE).await), 0, "one view answers one hello");

        // A reattach is a new socket generation: its first hello is answered at once, however recent
        // the old socket's last answer; the old socket is not closed by the limit.
        let mut revived =
            open_when_free(listening.port, &query("match-1"), &[WS_SUBPROTOCOL, &bearer_protocol(&token)])
                .await;
        revived.first_view().await;
        revived.messages_until_silent(HELLO_SETTLE).await;
        revived.send_text(&hello()).await;
        revived.next_of_type("view").await;
        revived.messages_until_silent(HELLO_SETTLE).await;
        revived.send_text(&hello()).await;
        assert_eq!(views(&revived.messages_until_silent(HELLO_SETTLE).await), 0);
    }
}

mod an_uppercase_match_id_in_the_query {
    //! An uppercase-hex `?matchId=` attaches to the live 1v1 match instead of refusing with 4403: the
    //! socket lowercases the query before the seat check and actor lookup.
    use super::*;

    #[tokio::test]
    async fn attaches_to_the_live_match_instead_of_refusing_with_4403() {
        let _serial = SERIAL.lock().await;
        let (listening, tokens) = listen_with(1).await;
        let mut client = open_as(listening.port, "MATCH-1", &tokens[0]).await.open();
        assert_eq!(client.first_view().await["viewer"], "p1");
    }
}

mod upgrade_scopes_are_per_app_and_released {
    use super::*;

    use jackioh_server::actor::ws_server::live_upgrade_scopes;

    async fn scope_released(scope: u64) {
        for _ in 0..500 {
            if !live_upgrade_scopes().contains(&scope) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("scope {scope} lingered after its sockets closed");
    }

    #[tokio::test]
    async fn upgrades_release_their_entry_when_the_last_slot_and_client_go_away() {
        let _serial = SERIAL.lock().await;
        let mut scopes = Vec::new();
        for _ in 0..3 {
            let app = test_app().await;
            scopes.push(app.upgrade_scope);
            let listening = listen_on(&app).await;
            let mut refused =
                open(listening.port, &query("match-1"), &[WS_SUBPROTOCOL, &bearer_protocol("not-a-token")])
                    .await
                    .open();
            assert_eq!(refused.close_code().await, 4401);
            drop(refused);
            scope_released(app.upgrade_scope).await;
            drop(listening);
            drop(app);
        }
        let live = live_upgrade_scopes();
        for scope in scopes {
            assert!(!live.contains(&scope), "scope {scope} left an entry behind");
        }
    }

    #[tokio::test]
    async fn sequential_apps_never_share_counts() {
        let _serial = SERIAL.lock().await;
        /// A signed-in socket of each seat, then every handshake the address has, then one past it.
        async fn fill(port: u16, tokens: &[String]) -> Vec<Client> {
            let mut held = Vec::new();
            for token in tokens {
                let mut client = open_as(port, "match-1", token).await.open();
                client.first_view().await;
                held.push(client);
            }
            for _ in 0..WS_MAX_HANDSHAKES_PER_ADDRESS {
                let mut client = open_as(port, "match-1", "not-a-token").await.open();
                assert_eq!(client.close_code().await, WS_CLOSE.unauthorized);
                held.push(client);
            }
            assert_eq!(open_as(port, "match-1", &tokens[0]).await.refused_status(), 429);
            held
        }
        let (first, tokens) = seed_matches(1).await;
        let first_scope = first.upgrade_scope;
        let listening = listen_on(&first).await;
        drop(fill(listening.port, &tokens).await);
        scope_released(first_scope).await;
        drop(listening);
        drop(first);

        let (second, tokens) = seed_matches(1).await;
        assert_ne!(second.upgrade_scope, first_scope, "scopes are never recycled");
        assert!(!live_upgrade_scopes().contains(&second.upgrade_scope));
        let listening = listen_on(&second).await;
        drop(fill(listening.port, &tokens).await);
        scope_released(second.upgrade_scope).await;
    }
}
