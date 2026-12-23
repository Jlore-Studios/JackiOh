//! `cargo jackioh bot-play --server <url> --mode qualify|arena|solo` (SPEC §9.14, The v1 surface; #7864,
//! R7864001): the Bot API's reference bot. It reads its token from `JACKIOH_BOT_TOKEN`, reaches the server
//! only through `/api/bot/v1` and the match socket, and chooses every action from the socket's `legal` frame
//! and its seat's `view` (`jackioh_shared::bot_play::choose`). It backs off on a 429 by its `retryAfterMs` and
//! on any standing that admits no game. A match socket that drops is connected again, and a read that fails is
//! sent again, until `DISCONNECT_GRACE_SECONDS` pass; a close that refuses or ends the seat stops it, and a
//! request that starts something is never sent twice. `qualify` plays the qualifier until the token is good, in
//! at most `QUALIFY_MOST_GAMES` games; `arena` queues for and plays `--games` arena games; `solo` needs no
//! server or token: it plays the same choices for both seats of one game on this machine's engine, to try them.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use clap::{Parser, ValueEnum};
use futures_util::{SinkExt as _, StreamExt as _};
use jackioh_engine::{
    Action, CreateGameOptions, PLAYER_IDS, begin_game, create_game, legal_actions, reduce, view_for,
};
use jackioh_shared::bot_play::{
    ReferenceBot, StandingMove, choose, game_over, retry_after_ms, standing_move, standing_wait_ms, turn_of,
};
use jackioh_shared::config::{
    BOT_PLAY_ACTION_GAP_MS, BOT_PLAY_FINAL_CLOSES, BOT_PLAY_POLL_MS, BOT_PLAY_RECONNECT_DELAYS_MS,
    BOT_QUALIFY_GAMES, DISCONNECT_GRACE_SECONDS,
};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

/// The environment variable that holds the token: never a flag, so it stays out of shell history and `ps`.
pub const TOKEN_ENV: &str = "JACKIOH_BOT_TOKEN";
/// What the bot offers the match socket before its token (R7859004).
const WS_SUBPROTOCOL: &str = "jackioh.v1";
const WS_BOT_PROTOCOL_PREFIX: &str = "jackioh.bot.v1.";
/// The most qualifier games one `qualify` run plays.
const QUALIFY_MOST_GAMES: usize = BOT_QUALIFY_GAMES * 2;
/// How many steps a `solo` game may take before it is called stuck (the engine's turn cap ends one first).
const SOLO_MOST_STEPS: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    /// Play the qualifier until the token is good.
    Qualify,
    /// Queue for and play `--games` Bot Arena games.
    Arena,
    /// One game on this machine's engine, both seats the reference bot; no server, no token.
    Solo,
}

#[derive(Parser)]
pub struct Args {
    /// The server's address, e.g. `http://localhost:8787`.
    #[arg(long, default_value = "http://localhost:8787")]
    server: String,
    #[arg(long, value_enum)]
    mode: Mode,
    /// The deck to play: its id among the account's decks; the first deck when left out.
    #[arg(long)]
    deck: Option<String>,
    /// How many arena games to play.
    #[arg(long, default_value_t = 1)]
    games: u32,
    /// `solo`'s seed.
    #[arg(long, default_value = "bot-play")]
    seed: String,
}

/// The facade, with the token on every request.
struct Api {
    http: reqwest::Client,
    server: String,
    token: String,
    /// What this bot's nonces start with: its token's id, so the other seat's never match.
    nonce_prefix: String,
    /// How long after a first failure it goes on trying (R7864001).
    limit: Duration,
}

fn millis(ms: i64) -> Duration {
    Duration::from_millis(u64::try_from(ms.max(0)).unwrap_or_default())
}

async fn wait_ms(ms: i64) {
    tokio::time::sleep(millis(ms)).await;
}

/// R7864001: one run of failures, of a match socket or a read. It starts at the first and ends `limit` later,
/// unless the server answers first.
struct Outage {
    limit: Duration,
    ends: Option<Instant>,
    tries: usize,
}

impl Outage {
    fn new(limit: Duration) -> Self {
        Self {
            limit,
            ends: None,
            tries: 0,
        }
    }

    fn start(&mut self) -> Instant {
        *self.ends.get_or_insert_with(|| Instant::now() + self.limit)
    }

    /// The server answered: the next failure has the whole limit and the first delay again.
    fn over(&mut self) {
        (self.ends, self.tries) = (None, 0);
    }

    /// `future`'s output; `None` when the outage's limit passes first.
    async fn within<F: Future>(&self, future: F) -> Option<F::Output> {
        match self.ends {
            Some(ends) => tokio::time::timeout_at(ends, future).await.ok(),
            None => Some(future.await),
        }
    }

    /// Waits before another attempt; `false` once the limit has passed.
    async fn again(&mut self) -> bool {
        let ends = self.start();
        let delay = BOT_PLAY_RECONNECT_DELAYS_MS[self.tries.min(BOT_PLAY_RECONNECT_DELAYS_MS.len() - 1)];
        self.tries += 1;
        tokio::time::sleep_until(ends.min(Instant::now() + millis(delay))).await;
        Instant::now() < ends
    }
}

/// What one match socket came to, when it was not a close that stops the bot.
enum Seat {
    /// The game is over.
    Over,
    /// The socket went before the game ended, and why.
    Dropped(String),
}

type MatchSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Sends `frame`. A failure starts the outage and no more: the reader goes on to the stream's end, so a close
/// already on its way is still heard.
async fn send(socket: &mut MatchSocket, frame: &Value, outage: &mut Outage) {
    let sent = outage.within(socket.send(Message::text(frame.to_string()))).await;
    if !matches!(sent, Some(Ok(()))) {
        outage.start();
    }
}

impl Api {
    fn new(server: &str, token: String) -> Self {
        // Both of rustls's providers are in the build; the bot names the one it uses.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        Self {
            http: reqwest::Client::new(),
            server: server.trim_end_matches('/').to_string(),
            token,
            nonce_prefix: String::new(),
            limit: Duration::from_secs(u64::try_from(DISCONNECT_GRACE_SECONDS).unwrap_or_default()),
        }
    }

    /// One call; a 429 is waited out by its `retryAfterMs` and asked again. A read (`GET`) that gets no
    /// whole answer, or a 502, 503 or 504, is sent again until the limit passes; anything else is sent once,
    /// as it may have started something (R7864001).
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        let read = method == Method::GET;
        let mut outage = Outage::new(self.limit);
        loop {
            let mut request = self
                .http
                .request(method.clone(), format!("{}{path}", self.server))
                .header("authorization", format!("Bot {}", self.token));
            if let Some(body) = &body {
                request = request.json(body);
            }
            let exchange = async {
                let response = request.send().await?;
                let status = response.status();
                Ok::<_, reqwest::Error>((status, response.text().await))
            };
            let Some(exchanged) = outage.within(exchange).await else {
                bail!("{method} {path}: no answer");
            };
            let failed = match exchanged {
                Ok((status, text)) => {
                    let answer: Option<Value> = text
                        .as_ref()
                        .ok()
                        .map(|text| serde_json::from_str(text).unwrap_or(Value::Null));
                    if status == StatusCode::TOO_MANY_REQUESTS {
                        let wait = retry_after_ms(&answer.unwrap_or_default());
                        eprintln!("{method} {path}: 429, waiting {wait} ms");
                        outage.over();
                        wait_ms(wait).await;
                        continue;
                    }
                    match text {
                        Ok(_) if status.is_success() => return Ok(answer.unwrap_or_default()),
                        Ok(text) => {
                            let passing = matches!(
                                status,
                                StatusCode::BAD_GATEWAY
                                    | StatusCode::SERVICE_UNAVAILABLE
                                    | StatusCode::GATEWAY_TIMEOUT
                            );
                            let failed = anyhow::anyhow!("{method} {path}: {status} {text}");
                            if !passing {
                                return Err(failed);
                            }
                            failed
                        }
                        Err(error) => anyhow::Error::new(error).context(format!("{method} {path}: {status}")),
                    }
                }
                // A request that could not be built fails the same way every time.
                Err(error) if error.is_builder() => return Err(error.into()),
                Err(error) => anyhow::Error::new(error).context(format!("{method} {path}")),
            };
            if !read {
                return Err(failed);
            }
            eprintln!("{failed:#}");
            if !outage.again().await {
                return Err(failed);
            }
        }
    }

    async fn get(&self, path: &str) -> Result<Value> {
        self.call(Method::GET, path, None).await
    }

    /// The token's standing, waited on while it admits no game; `Ok(None)` when the bot must stop.
    async fn playable(&self) -> Result<Option<StandingMove>> {
        loop {
            let standing = self.get("/api/bot/v1/standing").await?;
            let name = standing["standing"].as_str().unwrap_or_default();
            match standing_move(name) {
                StandingMove::Wait => {
                    let now = i64::try_from(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis(),
                    )
                    .unwrap_or_default();
                    let wait = standing_wait_ms(&standing, now);
                    eprintln!("standing {name}: waiting {wait} ms ({})", standing["reasons"]);
                    wait_ms(wait).await;
                }
                StandingMove::Stop => {
                    eprintln!("standing {name}: stopping");
                    return Ok(None);
                }
                other => return Ok(Some(other)),
            }
        }
    }

    async fn deck(&self, wanted: Option<&str>) -> Result<String> {
        if let Some(id) = wanted {
            return Ok(id.to_string());
        }
        let decks = self.get("/api/bot/v1/decks").await?;
        decks["decks"]
            .as_array()
            .and_then(|decks| decks.first())
            .and_then(|deck| deck["id"].as_str())
            .map(str::to_string)
            .context("the account has no saved deck: save one, or pass --deck")
    }

    /// Plays `match_id` on the match socket to its end, from `legal` frames alone. A socket that drops is
    /// connected again for the same match, with the same bot, so no nonce is used twice (R7864001).
    async fn play(&self, match_id: &str) -> Result<()> {
        let mut bot = ReferenceBot::new(&self.nonce_prefix);
        // The first connection has as long to reach the match as a later one.
        let mut outage = Outage::new(self.limit);
        outage.start();
        while let Seat::Dropped(why) = self.seat(match_id, &mut bot, &mut outage).await? {
            eprintln!("{match_id}: {why}");
            if !outage.again().await {
                bail!("{match_id}: the socket closed before the game ended: {why}");
            }
            bot.reconnected();
        }
        Ok(())
    }

    /// One match socket, from its upgrade until the game is over or the socket is gone. Only a `view` ends
    /// an outage: the server takes an upgrade before it refuses it (R4250000).
    async fn seat(&self, match_id: &str, bot: &mut ReferenceBot, outage: &mut Outage) -> Result<Seat> {
        let base = self.server.replacen("http", "ws", 1);
        let mut request = format!("{base}/ws/match?matchId={match_id}").into_client_request()?;
        let offered = format!(
            "{WS_SUBPROTOCOL}, {WS_BOT_PROTOCOL_PREFIX}{}",
            URL_SAFE_NO_PAD.encode(&self.token)
        );
        request
            .headers_mut()
            .insert("sec-websocket-protocol", HeaderValue::from_str(&offered)?);
        let mut socket = match outage.within(tokio_tungstenite::connect_async(request)).await {
            None => return Ok(Seat::Dropped("the match socket did not answer".to_string())),
            Some(Ok((socket, _))) => socket,
            // The cap on sockets per address (429) and a server's fault pass; any other answer stops.
            Some(Err(tungstenite::Error::Http(response)))
                if response.status().as_u16() != StatusCode::TOO_MANY_REQUESTS.as_u16()
                    && !response.status().is_server_error() =>
            {
                bail!("{match_id}: the match socket answered {}", response.status());
            }
            Some(Err(error)) => return Ok(Seat::Dropped(format!("the match socket: {error}"))),
        };
        send(&mut socket, &json!({ "type": "hello" }), outage).await;
        loop {
            let Some(next) = outage.within(socket.next()).await else {
                return Ok(Seat::Dropped("the match socket sent no view".to_string()));
            };
            let text = match next {
                Some(Ok(Message::Text(text))) => text,
                Some(Ok(Message::Close(close))) => {
                    // 1005: a close frame that names no code (RFC 6455).
                    let (code, reason) = close.map_or((1005, String::new()), |close| {
                        (u16::from(close.code), close.reason.to_string())
                    });
                    let why = format!("the socket closed with {code} {reason:?}");
                    if BOT_PLAY_FINAL_CLOSES.contains(&code) {
                        bail!("{match_id}: {why}");
                    }
                    return Ok(Seat::Dropped(why));
                }
                Some(Ok(_)) => continue,
                Some(Err(error)) => return Ok(Seat::Dropped(format!("the match socket: {error}"))),
                None => return Ok(Seat::Dropped("the socket ended with no close".to_string())),
            };
            let frame: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if frame["type"] == json!("error") {
                eprintln!("{match_id}: {frame}");
            }
            if frame["type"] == json!("view") {
                outage.over();
            }
            bot.hear(&frame);
            if game_over(bot.view()) {
                println!("{match_id}: {}", bot.view()["result"]);
                // The server records the result after it sends this view: what is read next waits.
                wait_ms(BOT_PLAY_POLL_MS).await;
                return Ok(Seat::Over);
            }
            let Some(action) = bot.next_action() else {
                continue;
            };
            wait_ms(BOT_PLAY_ACTION_GAP_MS).await;
            send(
                &mut socket,
                &json!({ "type": "action", "action": action }),
                outage,
            )
            .await;
        }
    }

    async fn qualify(&self, deck: &str) -> Result<()> {
        until_qualified(
            async || self.playable().await,
            async || {
                let started = self
                    .call(
                        Method::POST,
                        "/api/bot/v1/qualify",
                        Some(json!({ "deckId": deck })),
                    )
                    .await?;
                let match_id = started["matchId"].as_str().context("the qualifier's match id")?;
                self.play(match_id).await?;
                println!("qualifier: {}", self.get("/api/bot/v1/qualify").await?);
                Ok(())
            },
            async || {
                let standing = self.get("/api/bot/v1/standing").await?;
                Ok(standing_move(standing["standing"].as_str().unwrap_or_default()))
            },
        )
        .await?;
        println!("qualified: {}", self.get("/api/bot/v1/qualify").await?);
        Ok(())
    }

    async fn arena(&self, deck: &str, games: u32) -> Result<()> {
        for game in 0..games {
            match self.playable().await? {
                Some(StandingMove::Play) => {}
                Some(_) => bail!("the token is on probation: run --mode qualify first"),
                None => bail!("the token cannot play"),
            }
            let mut ticket = self
                .call(
                    Method::POST,
                    "/api/bot/v1/arena/queue",
                    Some(json!({ "deckId": deck })),
                )
                .await?;
            while ticket["status"] == json!("open") {
                wait_ms(BOT_PLAY_POLL_MS).await;
                ticket = self.get("/api/bot/v1/arena/queue").await?;
            }
            let match_id = ticket["matchId"]
                .as_str()
                .with_context(|| format!("the arena ticket's match: {ticket}"))?
                .to_string();
            self.play(&match_id).await?;
            println!(
                "arena game {}: {}",
                game + 1,
                self.get("/api/bot/v1/arena/rating").await?
            );
        }
        Ok(())
    }
}

/// Plays qualifier games until the standing lets the token play, `QUALIFY_MOST_GAMES` at most: `playable`
/// waits for a standing that admits a game before each, `game` plays one, and `standing` reads what the last
/// one left, without waiting.
async fn until_qualified(
    mut playable: impl AsyncFnMut() -> Result<Option<StandingMove>>,
    mut game: impl AsyncFnMut() -> Result<()>,
    standing: impl AsyncFnOnce() -> Result<StandingMove>,
) -> Result<()> {
    for _ in 0..QUALIFY_MOST_GAMES {
        match playable().await? {
            None => bail!("the token cannot play"),
            Some(StandingMove::Play) => return Ok(()),
            Some(_) => game().await?,
        }
    }
    if standing().await? == StandingMove::Play {
        return Ok(());
    }
    bail!("not qualified after {QUALIFY_MOST_GAMES} qualifier games")
}

/// `solo`: one game on the engine, both seats choosing as the reference bot does.
fn solo(seed: &str) -> Result<()> {
    jackioh_cards::register_all();
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE)?;
    let pool: Vec<String> = jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token && jackioh_engine::set_ships(def.set))
        .map(|def| def.id.clone())
        .collect();
    let decks = (pool[..size].to_vec(), pool[size..2 * size].to_vec());
    let options: CreateGameOptions =
        serde_json::from_value(json!({ "seed": seed, "decks": [decks.0, decks.1] }))?;
    let mut state = begin_game(&create_game(&options)).state;
    let mut acted = [(0_i64, 0_u32); 2];
    for step in 0..SOLO_MOST_STEPS {
        if let Some(result) = &state.result {
            println!(
                "solo {seed}: {} after {step} actions",
                serde_json::to_value(result)?
            );
            return Ok(());
        }
        let mut moved = false;
        for (at, seat) in PLAYER_IDS.iter().enumerate() {
            let legal: Vec<Value> = legal_actions(&state, *seat)
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()?;
            let view = serde_json::to_value(view_for(&state, *seat))?;
            if turn_of(&view) != acted[at].0 {
                acted[at] = (turn_of(&view), 0);
            }
            let Some(action) = choose(&legal, &view, acted[at].1) else {
                continue;
            };
            acted[at].1 += 1;
            let body = serde_json::from_value(action)?;
            let next = reduce(&state, &Action::new(body, *seat, format!("solo-{step}")));
            if let Some(error) = next.error {
                bail!("step {step}: the engine refused the bot's choice: {error}");
            }
            state = next.state;
            moved = true;
            break;
        }
        if !moved {
            bail!("step {step}: neither seat had anything the bot sends");
        }
    }
    bail!("solo {seed}: no result in {SOLO_MOST_STEPS} actions")
}

pub fn run(args: Args) -> Result<()> {
    if args.mode == Mode::Solo {
        return solo(&args.seed);
    }
    let token = std::env::var(TOKEN_ENV).with_context(|| format!("set {TOKEN_ENV} to the bot token"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut api = Api::new(&args.server, token);
        let me = api.get("/api/bot/v1/me").await?;
        let token_id = me["tokenId"].as_str().context("the token's id")?;
        api.nonce_prefix = format!("bot-play-{token_id}");
        println!(
            "{} ({}) for {}, scopes {}",
            me["tokenName"], me["standing"], me["username"], me["scopes"]
        );
        let deck = api.deck(args.deck.as_deref()).await?;
        match args.mode {
            Mode::Qualify => api.qualify(&deck).await,
            Mode::Arena => api.arena(&deck, args.games).await,
            Mode::Solo => Ok(()),
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_hdr_async;
    use tokio_tungstenite::tungstenite::handshake::server::{Callback, ErrorResponse, Request, Response};
    use tokio_tungstenite::tungstenite::protocol::CloseFrame;

    use super::*;

    #[test]
    fn r7864001_solo_plays_a_whole_game_choosing_only_from_legal() {
        solo("bot-play-test").expect("a whole game, every choice one the engine takes");
    }

    /// `until_qualified` over a standing that turns good after `good_after` games: its answer and the games.
    async fn qualify_in(good_after: usize) -> (Result<()>, usize) {
        let games = std::cell::Cell::new(0);
        let read = || {
            standing_move(if games.get() >= good_after {
                "good"
            } else {
                "probation"
            })
        };
        let answer = until_qualified(
            async || Ok(Some(read())),
            async || {
                games.set(games.get() + 1);
                Ok(())
            },
            async || Ok(read()),
        )
        .await;
        (answer, games.get())
    }

    #[tokio::test]
    async fn r7864001_a_token_the_last_qualifier_game_makes_good_is_qualified() {
        let (answer, games) = qualify_in(QUALIFY_MOST_GAMES).await;
        answer.expect("qualified by the last game");
        assert_eq!(games, QUALIFY_MOST_GAMES);
    }

    #[tokio::test]
    async fn r7864001_a_token_still_on_probation_after_the_cap_is_not_qualified() {
        let (answer, games) = qualify_in(QUALIFY_MOST_GAMES + 1).await;
        let error = answer.expect_err("still on probation").to_string();
        assert!(error.starts_with("not qualified"), "{error}");
        assert_eq!(games, QUALIFY_MOST_GAMES);
    }

    /// The server's side of one match socket.
    type Served = WebSocketStream<TcpStream>;

    /// A test's limit on a whole exchange, so a bot that stops sending fails it rather than hanging it.
    const HUNG: Duration = Duration::from_secs(60);
    /// The outage limit the tests run under.
    const SHORT: Duration = Duration::from_millis(700);
    /// How long a test listens for a connection or a frame that must not come.
    const QUIET: Duration = Duration::from_millis(400);

    async fn listen() -> (TcpListener, String) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("its address");
        (listener, format!("http://{address}"))
    }

    fn api(server: &str, limit: Duration) -> Api {
        Api {
            limit,
            nonce_prefix: "t".to_string(),
            ..Api::new(server, "token".to_string())
        }
    }

    /// Answers an upgrade with the subprotocol the bot offers, which its client requires.
    struct Chosen;

    impl Callback for Chosen {
        fn on_request(self, _: &Request, mut response: Response) -> Result<Response, ErrorResponse> {
            let chosen = HeaderValue::from_static(WS_SUBPROTOCOL);
            response.headers_mut().insert("sec-websocket-protocol", chosen);
            Ok(response)
        }
    }

    /// The next connection, upgraded, once it has said `hello`.
    async fn upgraded(listener: &TcpListener) -> Served {
        let (stream, _) = listener.accept().await.expect("a connection");
        let mut socket = accept_hdr_async(stream, Chosen).await.expect("an upgrade");
        assert_eq!(heard(&mut socket).await["type"], json!("hello"));
        socket
    }

    async fn heard(socket: &mut Served) -> Value {
        let message = socket.next().await.expect("a frame").expect("a sound frame");
        serde_json::from_str(message.to_text().expect("text")).expect("json")
    }

    async fn say(socket: &mut Served, frame: Value) {
        socket.send(Message::text(frame.to_string())).await.expect("sent");
    }

    async fn say_view(socket: &mut Served, result: Value) {
        let view = json!({ "viewer": "p1", "turn": 1, "result": result });
        say(socket, json!({ "type": "view", "view": view })).await;
    }

    async fn say_legal(socket: &mut Served) {
        say(
            socket,
            json!({ "type": "legal", "actions": [{ "type": "endTurn" }] }),
        )
        .await;
    }

    async fn close(socket: &mut Served, code: u16, reason: &'static str) {
        let frame = CloseFrame {
            code: code.into(),
            reason: reason.into(),
        };
        socket.close(Some(frame)).await.expect("closed");
    }

    /// Greets the bot, takes its action and ends the game; answers the action's nonce.
    async fn finish(socket: &mut Served) -> String {
        say_view(socket, Value::Null).await;
        // R7864001: nothing is sent from what an earlier socket listed.
        assert!(
            tokio::time::timeout(QUIET, socket.next()).await.is_err(),
            "nothing is sent before this socket's list"
        );
        say_legal(socket).await;
        let nonce = heard(socket).await["action"]["nonce"].to_string();
        say_view(socket, json!({ "winner": "p1" })).await;
        nonce
    }

    /// Whether no further connection is waiting.
    async fn quiet(listener: &TcpListener) -> bool {
        tokio::time::timeout(QUIET, listener.accept()).await.is_err()
    }

    #[tokio::test]
    async fn r7864001_a_socket_that_closes_once_is_rejoined_and_the_game_finished() {
        let (listener, server) = listen().await;
        let bot = api(&server, HUNG);
        let served = async {
            let mut nonces = Vec::new();
            // The first socket goes with no close frame, the second as a restart closes it, each with an
            // action unanswered.
            for restart in [false, true] {
                let mut socket = upgraded(&listener).await;
                say_view(&mut socket, Value::Null).await;
                say_legal(&mut socket).await;
                nonces.push(heard(&mut socket).await["action"]["nonce"].to_string());
                if restart {
                    close(&mut socket, 1001, "the actor is going away").await;
                }
            }
            nonces.push(finish(&mut upgraded(&listener).await).await);
            nonces
        };
        let (played, nonces) = tokio::time::timeout(HUNG, async { tokio::join!(bot.play("m1"), served) })
            .await
            .expect("the bot went on");
        played.expect("the game was finished");
        assert_eq!(nonces, ["\"t-1\"", "\"t-2\"", "\"t-3\""]);
    }

    #[tokio::test]
    async fn r7864001_a_final_close_stops_at_once_with_its_code_and_reason() {
        for &code in BOT_PLAY_FINAL_CLOSES {
            let (listener, server) = listen().await;
            let bot = api(&server, HUNG);
            let served = async {
                close(&mut upgraded(&listener).await, code, "not for this bot").await;
            };
            let (played, ()) = tokio::time::timeout(HUNG, async { tokio::join!(bot.play("m1"), served) })
                .await
                .expect("the bot stopped");
            let error = played.expect_err("a final close").to_string();
            assert!(
                error.contains(&code.to_string()) && error.contains("not for this bot"),
                "{error}"
            );
            assert!(quiet(&listener).await, "{code}: it did not connect again");
        }
    }

    #[tokio::test]
    async fn r7864001_a_spent_budget_is_waited_out() {
        let (listener, server) = listen().await;
        let bot = api(&server, HUNG);
        let served = async {
            close(&mut upgraded(&listener).await, 4429, "too many requests").await;
            finish(&mut upgraded(&listener).await).await;
        };
        let (played, ()) = tokio::time::timeout(HUNG, async { tokio::join!(bot.play("m1"), served) })
            .await
            .expect("the bot went on");
        played.expect("the game was finished");
    }

    /// `play` against a server that never gives a view: its error, after the whole limit.
    async fn gives_up(server: &str) -> String {
        let began = Instant::now();
        let played = tokio::time::timeout(HUNG, api(server, SHORT).play("m1"))
            .await
            .expect("the bot stopped");
        assert!(began.elapsed() >= SHORT, "not before the limit");
        played.expect_err("no game").to_string()
    }

    #[tokio::test]
    async fn r7864001_a_server_that_never_comes_back_ends_the_run() {
        let grace = u64::try_from(DISCONNECT_GRACE_SECONDS).expect("seconds");
        assert_eq!(api_limit(), Duration::from_secs(grace));
        let ended = "m1: the socket closed before the game ended";

        // Nothing listens.
        let (listener, server) = listen().await;
        drop(listener);
        let error = gives_up(&server).await;
        assert!(error.starts_with(ended), "{error}");

        // The connection is taken and never answered.
        let (_listener, server) = listen().await;
        let error = gives_up(&server).await;
        assert!(error.starts_with(ended), "{error}");

        // Every upgrade is taken, then closed: an open socket does not start the limit over.
        let (listener, server) = listen().await;
        let refusing = tokio::spawn(async move {
            loop {
                close(&mut upgraded(&listener).await, 4429, "too many requests").await;
            }
        });
        let error = gives_up(&server).await;
        assert!(error.starts_with(ended) && error.contains("4429"), "{error}");
        refusing.abort();

        // Every upgrade is taken and nothing is said.
        let (listener, server) = listen().await;
        let silent = tokio::spawn(async move {
            let _socket = upgraded(&listener).await;
            std::future::pending::<()>().await;
        });
        let error = gives_up(&server).await;
        assert!(error.starts_with(ended), "{error}");
        silent.abort();
    }

    fn api_limit() -> Duration {
        Api::new("http://localhost", String::new()).limit
    }

    /// One HTTP request, answered with `status`, or cut with none; answers its request line.
    async fn answered(listener: &TcpListener, status: Option<&str>) -> String {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        // The head, and for a POST its JSON body, which ends the request.
        while !(request.windows(4).any(|end| end == b"\r\n\r\n")
            && (request.starts_with(b"GET") || request.ends_with(b"}")))
        {
            let read = stream.read(&mut chunk).await.expect("the request");
            assert!(read > 0, "a whole request");
            request.extend_from_slice(&chunk[..read]);
        }
        if let Some(status) = status {
            let response = format!(
                "HTTP/1.1 {status}\r\ncontent-length: 11\r\nconnection: close\r\n\r\n{{\"ok\":true}}"
            );
            stream.write_all(response.as_bytes()).await.expect("answered");
        }
        let request = String::from_utf8_lossy(&request);
        request.lines().next().unwrap_or_default().to_string()
    }

    #[tokio::test]
    async fn r7864001_a_read_is_retried_and_a_start_is_sent_once() {
        let (listener, server) = listen().await;
        let bot = api(&server, HUNG);
        let served = async {
            for status in [
                None,
                Some("502 Bad Gateway"),
                Some("503 Service Unavailable"),
                Some("504 Gateway Timeout"),
                Some("200 OK"),
            ] {
                answered(&listener, status).await;
            }
        };
        let (read, ()) = tokio::time::timeout(HUNG, async { tokio::join!(bot.get("/x"), served) })
            .await
            .expect("the read went on");
        assert_eq!(read.expect("the answer"), json!({ "ok": true }));

        // Any other status fails a read at once.
        let served = answered(&listener, Some("500 Internal Server Error"));
        let (read, _) = tokio::join!(bot.get("/x"), served);
        assert!(read.expect_err("a 500").to_string().contains("500"));
        assert!(quiet(&listener).await, "not asked again");

        for status in [None, Some("503 Service Unavailable")] {
            let served = answered(&listener, status);
            let start = bot.call(Method::POST, "/x", Some(json!({ "deckId": "d" })));
            let (started, line) = tokio::join!(start, served);
            assert!(line.starts_with("POST"), "{line}");
            started.expect_err("a start that failed");
            assert!(quiet(&listener).await, "{status:?}: a start is sent once");
        }
    }
}
