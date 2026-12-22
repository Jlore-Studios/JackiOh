//! `cargo jackioh bot-play --server <url> --mode qualify|arena|solo` (SPEC §9.14, The v1 surface; #7864,
//! R7864001): the Bot API's reference bot. It reads its token from `JACKIOH_BOT_TOKEN`, reaches the server
//! only through `/api/bot/v1` and the match socket, and chooses every action from the socket's `legal` frame
//! and its seat's `view` (`jackioh_shared::bot_play::choose`). It backs off on a 429 by its `retryAfterMs` and
//! on any standing that admits no game. `qualify` plays the qualifier until the token is good, in at most
//! `QUALIFY_MOST_GAMES` games; `arena` queues
//! for and plays `--games` arena games; `solo` needs no server or token: it plays the same choices for both
//! seats of one game on this machine's engine, to try them.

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
use jackioh_shared::config::{BOT_PLAY_ACTION_GAP_MS, BOT_PLAY_POLL_MS, BOT_QUALIFY_GAMES};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::HeaderValue;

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
}

async fn wait_ms(ms: i64) {
    tokio::time::sleep(Duration::from_millis(
        u64::try_from(ms.max(0)).unwrap_or_default(),
    ))
    .await;
}

impl Api {
    /// One call; a 429 is waited out by its `retryAfterMs` and asked again.
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        loop {
            let mut request = self
                .http
                .request(method.clone(), format!("{}{path}", self.server))
                .header("authorization", format!("Bot {}", self.token));
            if let Some(body) = &body {
                request = request.json(body);
            }
            let response = request.send().await.with_context(|| format!("{method} {path}"))?;
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            let answer: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if status == StatusCode::TOO_MANY_REQUESTS {
                let wait = retry_after_ms(&answer);
                eprintln!("{method} {path}: 429, waiting {wait} ms");
                wait_ms(wait).await;
                continue;
            }
            if !status.is_success() {
                bail!("{method} {path}: {status} {text}");
            }
            return Ok(answer);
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

    /// Plays `match_id` on the match socket to its end, from `legal` frames alone.
    async fn play(&self, match_id: &str) -> Result<()> {
        let base = self.server.replacen("http", "ws", 1);
        let mut request = format!("{base}/ws/match?matchId={match_id}").into_client_request()?;
        let offered = format!(
            "{WS_SUBPROTOCOL}, {WS_BOT_PROTOCOL_PREFIX}{}",
            URL_SAFE_NO_PAD.encode(&self.token)
        );
        request
            .headers_mut()
            .insert("sec-websocket-protocol", HeaderValue::from_str(&offered)?);
        let (mut socket, _) = tokio_tungstenite::connect_async(request)
            .await
            .context("the match socket")?;
        socket
            .send(Message::text(json!({ "type": "hello" }).to_string()))
            .await?;
        let mut bot = ReferenceBot::new(&self.nonce_prefix);
        while let Some(message) = socket.next().await {
            let Message::Text(text) = message? else { continue };
            let frame: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if frame["type"] == json!("error") {
                eprintln!("{match_id}: {frame}");
            }
            bot.hear(&frame);
            if game_over(bot.view()) {
                println!("{match_id}: {}", bot.view()["result"]);
                // The server records the result after it sends this view: what is read next waits.
                wait_ms(BOT_PLAY_POLL_MS).await;
                return Ok(());
            }
            let Some(action) = bot.next_action() else {
                continue;
            };
            wait_ms(BOT_PLAY_ACTION_GAP_MS).await;
            socket
                .send(Message::text(
                    json!({ "type": "action", "action": action }).to_string(),
                ))
                .await?;
        }
        bail!("{match_id}: the socket closed before the game ended")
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
    // Both of rustls's providers are in the build; the bot names the one it uses.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut api = Api {
            http: reqwest::Client::new(),
            server: args.server.trim_end_matches('/').to_string(),
            token,
            nonce_prefix: String::new(),
        };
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
}
