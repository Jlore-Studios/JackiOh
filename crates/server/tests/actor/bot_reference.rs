//! The Bot API end to end (SPEC §9.14, The v1 surface; #7864, R7864001): bots that act only through the public
//! facade and the match socket, hearing each frame and choosing every action as `cargo jackioh bot-play` does
//! (`jackioh_shared::bot_play::ReferenceBot`), with each answer and frame held to the v1 snapshot
//! (`api::bot_api_v1`). Per pull request two good tokens of two accounts queue, meet and play a whole arena
//! game and stay good, their arena ratings moved; in another, sockets drop mid-game and the same bots take
//! new ones and play it out; daily, a token on probation plays the qualifier against the house bots until it
//! qualifies, its window of `BOT_QUALIFY_GAMES` sliding on.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_server::actor::ws_server::{MatchCredential, WS_CLOSE, handle_match_socket};
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::app::{App, now_ms};
use jackioh_server::bot_api::arena::sweep;
use jackioh_server::bot_api::store::BotStandingUpdate;
use jackioh_server::config::{
    BOT_ARENA_GAMES_PER_DAY, BOT_QUALIFY_GAMES, BOT_STRENGTHS, MATCH_ACTIONS_PER_SECOND,
    MATCH_OVER_CLOSE_CODE, MATCH_VOIDED_CLOSE_CODE, MAX_SAVED_DECKS, SEAT_TAKEN_CLOSE_CODE,
    WS_CLOSE_FORBIDDEN, WS_CLOSE_NOT_FOUND, WS_CLOSE_UNAUTHORIZED,
};
use jackioh_server::db::store::{BotDeck, NewBot};
use jackioh_shared::bot_arena::ARENA_START;
use jackioh_shared::bot_conduct::{BotStanding, GameEnding};
use jackioh_shared::bot_play::{ReferenceBot, game_over};
use jackioh_shared::config::BOT_PLAY_FINAL_CLOSES;

use crate::api::bot_api_v1::{fits, snapshot};
use crate::support::common::{bot_app, bot_call, mint_bot};
use crate::support::socket::{FakeSocket, create_fake_socket, settle};
use crate::support::store::{Account, account, fake_lock, from, q, uuid};

const ARENA: &[&str] = &["play:arena", "account:read"];
/// How many socket steps one game may take before the test calls it stuck (R389's turn cap ends one long before).
const MOST_STEPS: usize = 8_000;
/// The pause between two actions: the per-match rate limit's spacing.
const ACTION_STEP_MS: u64 = 1_000 / MATCH_ACTIONS_PER_SECOND as u64;

/// An account with a saved deck and one arena token, and the address its requests come from.
struct Bot {
    account: Account,
    token: String,
    token_id: String,
    deck_id: String,
}

fn deck(slot: usize) -> Vec<String> {
    jackioh_cards::register_all();
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    let pool: Vec<String> = jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token && jackioh_engine::set_ships(def.set))
        .map(|def| def.id.clone())
        .collect();
    pool[slot * size..(slot + 1) * size].to_vec()
}

async fn arena_bot(app: &Arc<App>, account: Account, n: u32) -> Bot {
    grant_entire_catalog(app, &account.id, None).await.expect("the launch grant");
    let deck_id = uuid(7_864_000 + n);
    let now = now_ms();
    q!(
        app,
        decks_upsert(
            &from(json!({
                "id": deck_id,
                "profileId": account.id,
                "name": "Reference",
                "cards": deck(0),
                "portrait": null,
                "catalogVersion": app.catalog.version,
                "createdAt": now,
                "updatedAt": now,
            })),
            MAX_SAVED_DECKS as i64,
        )
    );
    let token = mint_bot(app, &account, ARENA).await;
    let token_id = q!(app, bot_tokens_list(&account.id)).into_iter().next().expect("the minted token").id;
    Bot { account, token, token_id, deck_id }
}

/// One facade call, its 200 answer held to the route's schema in the v1 snapshot.
async fn call(app: &Arc<App>, method: &str, path: &str, bot: &Bot, body: Value) -> Value {
    let (status, _, answer) = bot_call(app, method, path, &bot.token, body, None).await;
    assert_eq!(status, 200, "{method} {path}: {answer}");
    let snap = snapshot();
    let route = snap["routes"]
        .as_array()
        .and_then(|routes| routes.iter().find(|route| route["method"] == method && route["path"] == path))
        .unwrap_or_else(|| panic!("{method} {path} is in the v1 snapshot"));
    fits(&snap, &route["response"], &answer)
        .unwrap_or_else(|error| panic!("{method} {path}'s answer: {error}"));
    answer
}

/// Holds every frame on `socket` to the v1 snapshot's server frames.
fn hold_frames(snap: &Value, socket: &FakeSocket) {
    for frame in socket.messages() {
        let kind = frame["type"].as_str().unwrap_or_default();
        let schema = snap["frames"]["server"]
            .get(kind)
            .unwrap_or_else(|| panic!("a {kind:?} frame is in the v1 snapshot: {frame}"));
        fits(snap, schema, &frame).unwrap_or_else(|error| panic!("the {kind} frame: {error}"));
    }
}

async fn connect(app: &Arc<App>, match_id: &str, bot: &Bot) -> FakeSocket {
    let socket = create_fake_socket();
    let uri: axum::http::Uri = format!("/ws/match?matchId={match_id}").parse().expect("a uri");
    let credential = MatchCredential::Bot { token: bot.token.clone(), address: "127.0.0.1".to_string() };
    handle_match_socket(app, &socket.socket(), &uri, credential).await;
    idle(app, match_id).await;
    socket
}

async fn idle(app: &Arc<App>, match_id: &str) {
    settle().await;
    if let Some(actor) = app.matches.get(match_id) {
        actor.idle().await;
    }
    settle().await;
}

/// How a seat's socket is lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loss {
    /// With no action unanswered.
    Idle,
    /// The server takes the action, and its answer is never heard.
    AnswerLost,
    /// The action is chosen and never arrives.
    ActionLost,
}

/// Drops `socket` and takes a new one, as the reference bot does (R7864001).
async fn rejoin(app: &Arc<App>, match_id: &str, seat: &Bot, socket: &mut FakeSocket, bot: &mut ReferenceBot) {
    socket.drop();
    idle(app, match_id).await;
    *socket = connect(app, match_id, seat).await;
    bot.reconnected();
}

/// Plays `match_id` to its end from the sockets alone, each seat as the reference bot, losing a socket as each
/// of `losses` says once that many actions were chosen; answers how many actions were chosen.
async fn play(
    app: &Arc<App>,
    match_id: &str,
    seats: &[&Bot],
    sockets: &mut [FakeSocket],
    mut losses: &[(usize, Loss)],
) -> usize {
    let snap = snapshot();
    let mut bots: Vec<ReferenceBot> =
        (0..sockets.len()).map(|seat| ReferenceBot::new(&format!("ref-{seat}"))).collect();
    let mut nonces = BTreeSet::new();
    let mut sent = 0;
    for step in 0..MOST_STEPS {
        for (bot, socket) in bots.iter_mut().zip(sockets.iter()) {
            hold_frames(&snap, socket);
            for frame in socket.messages() {
                bot.hear(&frame);
            }
            socket.clear();
        }
        if bots.iter().any(|bot| game_over(bot.view())) {
            assert!(losses.is_empty(), "the game ended before these losses: {losses:?}");
            return sent;
        }
        if let Some((&(at, Loss::Idle), later)) = losses.split_first()
            && at <= sent
        {
            losses = later;
            rejoin(app, match_id, seats[0], &mut sockets[0], &mut bots[0]).await;
            continue;
        }
        let chosen =
            bots.iter_mut().enumerate().find_map(|(at, bot)| bot.next_action().map(|action| (at, action)));
        let Some((at, action)) = chosen else {
            // Neither seat has anything to do yet: let the clocks run.
            tokio::time::advance(Duration::from_millis(ACTION_STEP_MS)).await;
            idle(app, match_id).await;
            continue;
        };
        let nonce = action["nonce"].clone();
        assert!(nonces.insert(nonce.to_string()), "step {step}: {nonce} is chosen twice");
        sent += 1;
        let loss = losses.first().filter(|(after, _)| *after <= sent).map(|(_, loss)| *loss);
        if loss == Some(Loss::ActionLost) {
            losses = &losses[1..];
            rejoin(app, match_id, seats[at], &mut sockets[at], &mut bots[at]).await;
            continue;
        }
        let frame = json!({ "type": "action", "action": action });
        fits(&snap, &snap["frames"]["client"]["action"], &frame)
            .unwrap_or_else(|error| panic!("the action frame: {error}"));
        tokio::time::advance(Duration::from_millis(ACTION_STEP_MS)).await;
        sockets[at].receive_json(frame);
        idle(app, match_id).await;
        let answer = sockets[at].messages().into_iter().find(|message| {
            (message["type"] == "ack" || message["type"] == "error") && message["nonce"] == nonce
        });
        assert_eq!(
            answer.as_ref().map(|answer| answer["type"].clone()),
            Some(json!("ack")),
            "step {step}: {answer:?}"
        );
        if loss == Some(Loss::AnswerLost) {
            losses = &losses[1..];
            rejoin(app, match_id, seats[at], &mut sockets[at], &mut bots[at]).await;
        }
    }
    let tail: Vec<Vec<String>> = sockets
        .iter()
        .map(|socket| {
            socket
                .messages()
                .iter()
                .map(|m| format!("{} {}", m["type"], m.to_string().chars().take(300).collect::<String>()))
                .collect()
        })
        .collect();
    panic!("the game did not end in {MOST_STEPS} steps; sent {sent}; {tail:#?}");
}

async fn set_standing(app: &App, token_id: &str, standing: BotStanding) {
    let update = BotStandingUpdate {
        standing,
        strikes: 0,
        suspended_until: None,
        standing_since: 0,
        reasons: Vec::new(),
    };
    q!(app, bot_standing_set(token_id, &update));
}

/// Two good tokens of two accounts, queued and met in an arena game, each seat on its socket.
async fn arena_game() -> (Arc<App>, Bot, Bot, String, Vec<FakeSocket>) {
    let (app, first) = bot_app().await;
    let a = arena_bot(&app, first, 1).await;
    let b = arena_bot(&app, account(&app, 2, "Second").await, 2).await;
    for bot in [&a, &b] {
        set_standing(&app, &bot.token_id, BotStanding::Good).await;
        let me = call(&app, "GET", "/api/bot/v1/me", bot, Value::Null).await;
        assert_eq!(me["tokenId"], json!(bot.token_id));
        let ticket =
            call(&app, "POST", "/api/bot/v1/arena/queue", bot, json!({ "deckId": bot.deck_id })).await;
        assert_eq!(ticket["status"], json!("open"), "{ticket}");
    }
    // Two accounts whose requests come from one address are a linked cluster (R7861004): give B its own.
    {
        let mut data = fake_lock(&app).await;
        for token in data.tables.bot_tokens.iter_mut().filter(|token| token.profile_id == b.account.id) {
            token.last_ip_hash = Some("ip-b".to_string());
        }
        for ticket in
            data.tables.bot_arena_tickets.iter_mut().filter(|ticket| ticket.profile_id == b.account.id)
        {
            ticket.ip_hash = Some("ip-b".to_string());
        }
    }
    let started = sweep(&app, now_ms()).await.expect("a sweep").started;
    assert_eq!(started.len(), 1, "the two meet: {started:?}");
    let match_id = started[0].clone();
    // R7861010: the game holds no seat of either account, so a person's own session is not in it; the token
    // finds its seat in the match's arena row.
    let person = create_fake_socket();
    let uri: axum::http::Uri = format!("/ws/match?matchId={match_id}").parse().expect("a uri");
    handle_match_socket(&app, &person.socket(), &uri, MatchCredential::Bearer(Some(a.account.token.clone())))
        .await;
    assert_eq!(person.of_type("error").first().map(|frame| frame["code"].clone()), Some(json!("forbidden")));
    let mut sockets = Vec::new();
    for bot in [&a, &b] {
        let ticket = call(&app, "GET", "/api/bot/v1/arena/queue", bot, Value::Null).await;
        assert_eq!(
            (ticket["status"].clone(), ticket["matchId"].clone()),
            (json!("matched"), json!(match_id))
        );
        sockets.push(connect(&app, &match_id, bot).await);
    }
    (app, a, b, match_id, sockets)
}

#[tokio::test(start_paused = true)]
async fn r7864001_two_good_tokens_meet_in_the_arena_play_it_out_from_legal_and_stay_good() {
    let (app, a, b, match_id, mut sockets) = arena_game().await;
    let sent = play(&app, &match_id, &[&a, &b], &mut sockets, &[]).await;
    assert!(sent > 0);
    idle(&app, &match_id).await;

    for bot in [&a, &b] {
        let standing = call(&app, "GET", "/api/bot/v1/standing", bot, Value::Null).await;
        assert_eq!(standing["standing"], json!("good"), "{standing}");
        let rating = call(&app, "GET", "/api/bot/v1/arena/rating", bot, Value::Null).await;
        assert_eq!(rating["games"], json!(1), "{rating}");
        assert!(
            rating["rating"] != json!(ARENA_START.rating)
                || rating["deviation"] != json!(ARENA_START.deviation),
            "the arena rating moved: {rating}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn r7864001_a_bot_dropped_mid_game_rejoins_and_plays_it_out() {
    let (app, a, b, match_id, mut sockets) = arena_game().await;
    let losses = [(3, Loss::Idle), (5, Loss::AnswerLost), (8, Loss::ActionLost)];
    let sent = play(&app, &match_id, &[&a, &b], &mut sockets, &losses).await;
    assert!(sent > 8);
    idle(&app, &match_id).await;

    for bot in [&a, &b] {
        let rows = q!(app, bot_conduct_for_token(&bot.token_id));
        let [row] = rows.as_slice() else {
            panic!("one game's row: {rows:?}");
        };
        assert_eq!((row.refused, row.too_fast, row.malformed), (0, 0, 0), "{row:?}");
        assert!(row.ending.is_some_and(|ending| ending != GameEnding::Abandon), "{row:?}");
    }
}

/// `jackioh-tools` does not depend on the server, so the reference bot's final closes are held to the
/// server's codes here.
#[test]
fn r7864001_the_bots_final_closes_are_the_servers() {
    assert_eq!(
        BOT_PLAY_FINAL_CLOSES,
        [
            WS_CLOSE_UNAUTHORIZED,
            WS_CLOSE_FORBIDDEN,
            WS_CLOSE_NOT_FOUND,
            MATCH_VOIDED_CLOSE_CODE,
            MATCH_OVER_CLOSE_CODE,
            SEAT_TAKEN_CLOSE_CODE,
        ]
    );
    for passing in [WS_CLOSE.rate_limited, WS_CLOSE.internal] {
        assert!(!BOT_PLAY_FINAL_CLOSES.contains(&passing), "{passing}");
    }
}

/// A house bot of the pool at `strength`, dealt a deck for this catalog, as the qualifier meets.
async fn house(app: &App, n: u32, strength: usize) {
    let id = uuid(7_864_100 + n);
    let new: NewBot = from(json!({
        "profileId": id,
        "strength": strength,
        "speed": 1.0,
        "persona": "balanced",
        "activeFromHour": 0,
        "activeHours": 24,
        "decks": [],
        "decksCatalogVersion": null,
        "createdAt": now_ms() - 30 * 86_400_000_i64,
        "seedRating": BOT_STRENGTHS[strength].seed_rating,
    }));
    q!(app, bots_create(&new));
    let decks = vec![BotDeck {
        cards: deck(1),
        portrait: jackioh_engine::pick_portrait_from_seed("bot-deck").to_string(),
        slots: None,
    }];
    q!(app, bots_set_decks(&id, &decks, &app.catalog.version));
}

#[tokio::test(start_paused = true)]
#[ignore = "daily: plays whole qualifier games against the house AI until the token qualifies, up to \
            BOT_ARENA_GAMES_PER_DAY of them; r7864001_two_good_tokens_meet_in_the_arena_play_it_out_from_legal_and_stay_good \
            keeps the rule per pull request"]
async fn r7864001_a_token_on_probation_qualifies_through_the_facade_alone() {
    let (app, first) = bot_app().await;
    let bot = arena_bot(&app, first, 3).await;
    house(&app, 1, jackioh_server::config::BOT_QUALIFY_STRENGTH).await;
    // The qualifier counts the newest BOT_QUALIFY_GAMES games, so a token that falls short plays on (R7861002);
    // the reference bot wins about a game in four against the weakest house bot, and a day's cap bounds it.
    for game in 0..BOT_ARENA_GAMES_PER_DAY {
        let standing = call(&app, "GET", "/api/bot/v1/standing", &bot, Value::Null).await;
        if standing["standing"] == json!("good") {
            let progress = call(&app, "GET", "/api/bot/v1/qualify", &bot, Value::Null).await;
            assert_eq!(progress["progress"]["qualified"], json!(true), "{progress}");
            return;
        }
        assert_eq!(standing["standing"], json!("probation"), "game {game}: {standing}");
        let started = call(&app, "POST", "/api/bot/v1/qualify", &bot, json!({ "deckId": bot.deck_id })).await;
        let match_id = started["matchId"].as_str().expect("a match id").to_string();
        let mut sockets = [connect(&app, &match_id, &bot).await];
        play(&app, &match_id, &[&bot], &mut sockets, &[]).await;
        idle(&app, &match_id).await;
    }
    let standing = call(&app, "GET", "/api/bot/v1/standing", &bot, Value::Null).await;
    let progress = call(&app, "GET", "/api/bot/v1/qualify", &bot, Value::Null).await;
    assert_eq!(standing["standing"], json!("good"), "qualified within {BOT_QUALIFY_GAMES} games: {progress}");
}
