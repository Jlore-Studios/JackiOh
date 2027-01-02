//! Which finished games the card statistics count (SPEC §9.11, #10638): the limits on a pair of players and on a
//! visitor, one network, and a game that ended early.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::{
    Action, ActionBody, CreateGameOptions, GameOverReason, Pilot, PlayerId, Winner, begin_game, create_game,
    reduce, seat_to_act,
};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::api::game_records::refile_live_game;
use jackioh_server::api::results::record_result_with_economy;
use jackioh_server::api::retention::refile_unfiled;
use jackioh_server::app::{App, now_ms};
use jackioh_server::bot_api::arena_store::{ArenaMatchRow, ArenaSeat};
use jackioh_server::config::{
    GAME_RECORD_REFILE_GRACE_SECONDS, MS_PER_DAY, MS_PER_SECOND, STATS_COUNT_FROM_TURN,
    STATS_GAMES_PER_PAIR_PER_DAY, STATS_GAMES_PER_VISITOR_PER_DAY,
};
use jackioh_server::db::store::{MatchActionRow, MatchRow, MatchSeat, StartMatchInput};
use jackioh_shared::bot_arena::ArenaKind;

use crate::actor::duos::serve;
use crate::api::casual::{app_on, concedes, guest, sees_the_game};
use crate::support::common::{api_expect, real_decks};
use crate::support::deps::{json_request, send};
use crate::support::store::{account, fake_lock, from, q, uuid};

const SEED: &str = "seed-counted";
/// Any day: its first millisecond.
const DAY: i64 = 20_000 * MS_PER_DAY;
const NOON: i64 = DAY + MS_PER_DAY / 2;

/// A game's log: both keep their hands and end their turns until `turn`, when p1 concedes.
fn log_until(turn: i64) -> Vec<Action> {
    let options =
        CreateGameOptions { seed: SEED.to_string(), decks: real_decks(), ..CreateGameOptions::default() };
    let mut state = begin_game(&create_game(&options)).state;
    let mut log = Vec::new();
    while state.result.is_none() {
        let (player, body) = if state.mulligan.is_none() && i64::from(state.turn) >= turn {
            (PlayerId::P1, ActionBody::Concede)
        } else {
            let player = seat_to_act(&state).expect("a seat to act");
            let hand = state.players[player].hand.iter().map(|card| card.id.clone()).collect();
            let keeps = state.mulligan.is_some();
            (player, if keeps { ActionBody::Mulligan { keep: hand } } else { ActionBody::EndTurn })
        };
        let action = Action::new(body, player, format!("log-{}", log.len()));
        let next = reduce(&state, &action);
        assert!(next.error.is_none(), "{:?}", next.error);
        log.push(action);
        state = next.state;
    }
    assert_eq!(i64::from(state.turn), turn);
    log
}

fn seat(profile_id: &str, player: PlayerId, deck: Vec<String>) -> MatchSeat {
    MatchSeat { profile_id: profile_id.to_string(), player, deck, portrait: None, deck_slots: None }
}

/// A server, and the log its next games are played by.
struct Games {
    app: Arc<App>,
    log: Vec<Action>,
    played: u32,
    /// Whether a bot token drives both seats of the next games (R7859002).
    tokens: bool,
}

impl Games {
    async fn new(guest_play: bool) -> Games {
        let app = app_on(guest_play, false).await;
        Games { app, log: log_until(STATS_COUNT_FROM_TURN), played: 0, tokens: false }
    }

    /// Plays a match between `players` whose result is written at `at`: its id.
    async fn play(&mut self, players: (&str, &str), ranked: bool, at: i64) -> String {
        self.played += 1;
        let id = uuid(50_000 + self.played);
        let (first, second) = real_decks();
        let loadout = json!({
            "seat": {
                "table": "table-felt", "field": "field-none", "cardBack": "card-back-standard",
                "foil": "foil-none", "finish": "finish-plain", "border": "border-standard",
            },
            "cards": [],
            "automated": true,
        });
        let row: MatchRow = from(json!({
            "loadouts": self.tokens.then_some([&loadout, &loadout]),
            "id": id,
            "seed": SEED,
            "players": [players.0, players.1],
            "decks": [first, second],
            "catalogVersion": self.app.catalog.version,
            "ranked": ranked,
            "mode": "bo1",
            "status": "live",
            "createdAt": at - 1,
            "finishedAt": null,
            "clocks": serde_json::to_value(initial_clocks(at - 1)).expect("clocks"),
        }));
        q!(self.app, matches_create(&row));
        let log: Vec<MatchActionRow> = (1..)
            .zip(&self.log)
            .map(|(seq, action)| MatchActionRow { match_id: id.clone(), seq, action: action.clone(), at })
            .collect();
        q!(self.app, matches_append_actions(&log));
        let input = RecordResultInput {
            match_id: id.clone(),
            seats: (seat(players.0, PlayerId::P1, first), seat(players.1, PlayerId::P2, second)),
            outcome: TerminalOutcome { winner: Winner::P2, reason: GameOverReason::Concede },
            turns: 0,
            at,
            last_boards: None,
            final_hash: Some("final-hash".to_string()),
            conduct: Vec::new(),
        };
        let recorded = record_result_with_economy(&self.app, input).await.expect("the result");
        assert_eq!(recorded.row.winner_profile_id.as_deref(), Some(players.1), "played as usual");
        id
    }

    /// An unranked game at `at`, and why it was left out: `None` when it counts.
    async fn unranked(&mut self, players: (&str, &str), at: i64) -> Option<String> {
        let id = self.play(players, false, at).await;
        self.left_out(&id).await
    }

    async fn left_out(&self, id: &str) -> Option<String> {
        let data = fake_lock(&self.app).await;
        let why = data.tables.uncounted_games.get(id).cloned();
        let filed = data.tables.game_records.iter().any(|record| record.id == id);
        assert_eq!(filed, why.is_none(), "{id}: {why:?}");
        why
    }
}

fn why(reason: &str) -> Option<String> {
    Some(reason.to_string())
}

#[tokio::test]
async fn r10638000_a_pairs_last_counted_game_and_the_first_that_does_not() {
    let mut games = Games::new(false).await;
    let ada = account(&games.app, 1, "Ada").await.id;
    let bo = account(&games.app, 2, "Bo").await.id;
    let cy = account(&games.app, 3, "Cy").await.id;

    // A game left out takes none of the pair's places.
    let whole = std::mem::replace(&mut games.log, log_until(1));
    assert_eq!(games.unranked((&ada, &bo), NOON).await, why("early"));
    games.log = whole;
    for n in 0..STATS_GAMES_PER_PAIR_PER_DAY {
        let players = if n == 0 { (&bo, &ada) } else { (&ada, &bo) };
        assert_eq!(games.unranked((players.0, players.1), NOON + n).await, None, "game {n}");
    }
    assert_eq!(games.unranked((&ada, &bo), NOON + 10).await, why("pair"));
    assert_eq!(games.unranked((&bo, &ada), NOON + 11).await, why("pair"));
    assert_eq!(games.unranked((&ada, &cy), NOON + 12).await, None, "another pair");
}

/// The same games on two servers, every one counted or left out: a result pays the same.
#[tokio::test]
async fn r10638000_a_game_left_out_pays_as_one_that_counts() {
    let mut paid = Vec::new();
    for one_network in [false, true] {
        let mut games = Games::new(false).await;
        let ada = account(&games.app, 1, "Ada").await.id;
        let bo = account(&games.app, 2, "Bo").await.id;
        for who in [&ada, &bo] {
            let network = if one_network { "home" } else { who };
            games.app.networks.hear(who, "203.0.113.7", network, now_ms());
        }
        let mut wallets = Vec::new();
        for n in 0..STATS_GAMES_PER_PAIR_PER_DAY {
            let left_out = games.unranked((&ada, &bo), NOON + n).await;
            assert_eq!(left_out.is_some(), one_network);
            wallets.push((jlore_of(&games.app, &ada).await, jlore_of(&games.app, &bo).await));
        }
        assert!(wallets[0].1 > 0, "{wallets:?}");
        paid.push(wallets);
    }
    assert_eq!(paid[0], paid[1]);
}

async fn jlore_of(app: &App, profile_id: &str) -> i64 {
    q!(app, economy_jlore_get(profile_id))
}

#[tokio::test]
async fn r10638000_a_visitors_last_counted_game_and_the_first_that_does_not() {
    let mut games = Games::new(true).await;
    let device = guest(&games.app, 1).await.id;
    let pending = uuid(8_000);
    fake_lock(&games.app).await.seed_profile(json!({ "id": pending, "status": "pending" }));
    let active = account(&games.app, 1, "Ada").await.id;
    let mut met = 1;
    for (who, held) in [(&device, true), (&pending, true), (&active, false)] {
        for n in 0..=STATS_GAMES_PER_VISITOR_PER_DAY {
            // Somebody new each time, so no pair is at its limit.
            met += 1;
            let other = account(&games.app, met, "Other").await.id;
            let players = if n % 2 == 0 { (who, &other) } else { (&other, who) };
            let last = held && n == STATS_GAMES_PER_VISITOR_PER_DAY;
            let expected = if last { why("visitor") } else { None };
            assert_eq!(games.unranked((players.0, players.1), NOON + n).await, expected, "{who}, game {n}");
        }
    }
}

#[tokio::test]
async fn r10638000_a_game_that_ended_before_the_turn_is_left_out() {
    let mut games = Games::new(false).await;
    let ada = account(&games.app, 1, "Ada").await.id;
    let bo = account(&games.app, 2, "Bo").await.id;
    assert_eq!(games.unranked((&ada, &bo), NOON).await, None, "on the turn");
    games.log = log_until(STATS_COUNT_FROM_TURN - 1);
    assert_eq!(games.unranked((&ada, &bo), NOON).await, why("early"), "a turn before it");
}

#[tokio::test]
async fn r10638000_a_ranked_game_always_counts() {
    let mut games = Games::new(false).await;
    let ada = account(&games.app, 1, "Ada").await.id;
    let bo = account(&games.app, 2, "Bo").await.id;
    for n in 0..STATS_GAMES_PER_PAIR_PER_DAY {
        // A ranked game takes none of the pair's places either.
        let ranked = games.play((&ada, &bo), true, NOON).await;
        assert_eq!(games.left_out(&ranked).await, None);
        assert_eq!(games.unranked((&ada, &bo), NOON + n).await, None, "game {n}");
    }
    for who in [&ada, &bo] {
        games.app.networks.hear(who, "203.0.113.7", "home", now_ms());
    }
    games.log = log_until(1);
    let ranked = games.play((&ada, &bo), true, NOON).await;
    assert_eq!(games.left_out(&ranked).await, None, "short, on one network, past the pair's games");
}

#[tokio::test]
async fn r10638000_a_game_between_bots_always_counts() {
    let mut games = Games::new(false).await;
    let bots = (uuid(8_001), uuid(8_002));
    for bot in [&bots.0, &bots.1] {
        fake_lock(&games.app).await.seed_profile(json!({ "id": bot, "kind": "bot" }));
    }
    for n in 0..=STATS_GAMES_PER_PAIR_PER_DAY {
        assert_eq!(games.unranked((&bots.0, &bots.1), NOON + n).await, None, "game {n}");
    }
}

/// Two accounts' tokens, as Casual pairs them (R7862003): ordinary accounts, both seats automated.
#[tokio::test]
async fn r10638000_a_game_between_two_players_bot_tokens_is_held_to_the_limits() {
    let mut games = Games::new(false).await;
    games.tokens = true;
    let ada = account(&games.app, 1, "Ada").await.id;
    let bo = account(&games.app, 2, "Bo").await.id;
    for n in 0..STATS_GAMES_PER_PAIR_PER_DAY {
        assert_eq!(games.unranked((&ada, &bo), NOON + n).await, None, "game {n}");
    }
    let pilots = fake_lock(&games.app).await.tables.game_records[0].pilots.clone();
    assert_eq!((pilots.p1, pilots.p2), (Pilot::Ai, Pilot::Ai));
    assert_eq!(games.unranked((&ada, &bo), NOON + 10).await, why("pair"));
    let whole = std::mem::replace(&mut games.log, log_until(STATS_COUNT_FROM_TURN - 1));
    assert_eq!(games.unranked((&ada, &bo), NOON + MS_PER_DAY).await, why("early"));
    games.log = whole;
    for who in [&ada, &bo] {
        games.app.networks.hear(who, "203.0.113.7", "home", now_ms());
    }
    assert_eq!(games.unranked((&ada, &bo), NOON + MS_PER_DAY).await, why("network"));
}

#[tokio::test]
async fn r10638000_a_bot_arena_game_always_counts_and_takes_no_place() {
    let mut games = Games::new(false).await;
    let ada = account(&games.app, 1, "Ada").await.id;
    let bo = account(&games.app, 2, "Bo").await.id;
    games.tokens = true;
    for n in 0..=STATS_GAMES_PER_PAIR_PER_DAY {
        let seat = |owner: &str| ArenaSeat { token_id: uuid(9_000), owner_id: owner.to_string() };
        let arena = ArenaMatchRow {
            match_id: uuid(50_000 + games.played + 1),
            kind: ArenaKind::Arena,
            seats: (Some(seat(&ada)), Some(seat(&bo))),
            house_bot_id: None,
            created_at: NOON,
            finished_at: None,
        };
        fake_lock(&games.app).await.tables.bot_arena_matches.push(arena);
        assert_eq!(games.unranked((&ada, &bo), NOON + n).await, None, "game {n}");
    }
    games.tokens = false;
    assert_eq!(games.unranked((&ada, &bo), NOON + 10).await, None, "the pair's first of its own");
}

#[tokio::test]
async fn r10638000_the_next_utc_day_starts_over() {
    let mut games = Games::new(false).await;
    let ada = account(&games.app, 1, "Ada").await.id;
    let bo = account(&games.app, 2, "Bo").await.id;
    let midnight = DAY + MS_PER_DAY;
    for n in 0..STATS_GAMES_PER_PAIR_PER_DAY {
        assert_eq!(games.unranked((&ada, &bo), DAY + n).await, None, "game {n}");
    }
    assert_eq!(games.unranked((&ada, &bo), midnight - 1).await, why("pair"));
    let next = games.play((&ada, &bo), false, midnight).await;
    assert_eq!(games.left_out(&next).await, None);

    // Filed long after, a game is held to the day it ended on.
    for (ended_at, counts) in [(midnight - 1, false), (midnight + 1, true)] {
        let late = games.play((&ada, &bo), true, ended_at).await;
        let mut data = fake_lock(&games.app).await;
        data.tables.game_records.retain(|record| record.id != late);
        data.tables.game_record_ledger.shift_remove(&late);
        let row = data.tables.matches.iter_mut().find(|row| row.id == late).expect("the match");
        row.ranked = Some(false);
        drop(data);
        assert_eq!(refile_live_game(&games.app, &late).await.is_some(), counts, "{ended_at}");
    }
}

#[tokio::test]
async fn r10638000_the_refile_leaves_a_left_out_game_alone() {
    let mut games = Games::new(true).await;
    let ada = account(&games.app, 1, "Ada").await.id;
    let bo = account(&games.app, 2, "Bo").await.id;
    let visitor = guest(&games.app, 1).await.id;
    let at = now_ms() - 2 * GAME_RECORD_REFILE_GRACE_SECONDS * MS_PER_SECOND;
    for _ in 0..STATS_GAMES_PER_PAIR_PER_DAY {
        assert_eq!(games.unranked((&ada, &bo), at).await, None);
    }
    for n in 0..STATS_GAMES_PER_VISITOR_PER_DAY {
        let other = account(&games.app, 10 + u32::try_from(n).expect("a count"), "Other").await.id;
        assert_eq!(games.unranked((&visitor, &other), at).await, None);
    }
    assert_eq!(games.unranked((&ada, &bo), at).await, why("pair"));
    assert_eq!(games.unranked((&ada, &visitor), at).await, why("visitor"));
    let cy = account(&games.app, 3, "Cy").await.id;
    for who in [&ada, &cy] {
        games.app.networks.hear(who, "203.0.113.7", "home", at);
    }
    assert_eq!(games.unranked((&ada, &cy), at).await, why("network"));
    games.app.networks.forget_idle(now_ms(), |_| false);
    games.log = log_until(1);
    assert_eq!(games.unranked((&bo, &cy), at).await, why("early"));

    let filed = fake_lock(&games.app).await.tables.game_records.len();
    assert_eq!(refile_unfiled(&games.app).await.expect("the refile"), 0);
    let left: Vec<String> = fake_lock(&games.app).await.tables.uncounted_games.keys().cloned().collect();
    assert_eq!(left.len(), 4);
    for id in left {
        // A result written twice comes this way too.
        assert!(refile_live_game(&games.app, &id).await.is_none());
    }
    assert_eq!(fake_lock(&games.app).await.tables.game_records.len(), filed);
}

#[tokio::test]
async fn r10638001_two_players_on_one_network_are_left_out() {
    let mut games = Games::new(false).await;
    let app = Arc::clone(&games.app);
    let ada = account(&app, 1, "Ada").await;
    let bo = account(&app, 2, "Bo").await;
    let asks_from = |token: String, ip: &'static str| {
        let app = Arc::clone(&app);
        async move {
            let request = json_request("GET", "/api/auth/me", &Value::Null, Some(&token), Some(ip));
            assert_eq!(send(&app, request).await.0, 200);
        }
    };
    api_expect(200, &app, "GET", "/api/auth/me", &ada.token, Value::Null).await;
    assert_eq!(games.unranked((&ada.id, &bo.id), NOON).await, None, "one of them not heard from");
    api_expect(200, &app, "GET", "/api/auth/me", &bo.token, Value::Null).await;
    assert_eq!(games.unranked((&ada.id, &bo.id), NOON).await, why("network"));
    asks_from(bo.token.clone(), "198.51.100.9").await;
    assert_eq!(games.unranked((&ada.id, &bo.id), NOON).await, None, "two networks");
}

/// Heard over the match's own socket, with no request before it.
#[tokio::test(start_paused = true)]
async fn r10638001_a_match_socket_says_which_network_its_player_is_on() {
    let app = app_on(false, false).await;
    let ada = account(&app, 1, "Ada").await;
    let bo = account(&app, 2, "Bo").await;
    let id = uuid(50_000);
    let (first, second) = real_decks();
    let input = StartMatchInput {
        match_id: id.clone(),
        seed: SEED.to_string(),
        catalog_version: app.catalog.version.clone(),
        ranked: false,
        seats: (seat(&ada.id, PlayerId::P1, first), seat(&bo.id, PlayerId::P2, second)),
        mode: Some(jackioh_server::db::store::QueueMode::Bo1),
        stake: None,
        win_rates: None,
        format: None,
        jlards_complexity: None,
        automated: (false, false),
    };
    app.matches.start(&app, input).await.expect("the match starts");
    for profile in &mut fake_lock(&app).await.tables.profiles {
        profile.in_match_id = Some(id.clone());
    }
    let served = serve(&app);
    let path = format!("/ws/match?matchId={id}");
    let one = served.connect_from("203.0.113.7", &path, &ada.token).await;
    sees_the_game(&one).await;
    assert!(!app.networks.shared(&ada.id, &bo.id));
    let other = served.connect(&path, &bo.token).await;
    sees_the_game(&other).await;
    assert!(!app.networks.shared(&ada.id, &bo.id), "an unknown address");
    let other = served.connect_from("203.0.113.7", &path, &bo.token).await;
    sees_the_game(&other).await;
    assert!(app.networks.shared(&ada.id, &bo.id));
    concedes(&app, &one).await;
    for _ in 0..200 {
        if !fake_lock(&app).await.tables.uncounted_games.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    assert_eq!(fake_lock(&app).await.tables.uncounted_games.get(&id), Some(&"network".to_string()));
}

#[tokio::test]
async fn r10638001_an_unknown_address_is_no_network() {
    let mut games = Games::new(false).await;
    let app = Arc::clone(&games.app);
    let ada = account(&app, 1, "Ada").await;
    let bo = account(&app, 2, "Bo").await;
    for who in [&ada, &bo] {
        let mut request = json_request("GET", "/api/auth/me", &Value::Null, Some(&who.token), None);
        request.headers_mut().remove("x-forwarded-for");
        assert_eq!(send(&app, request).await.0, 200);
    }
    assert_eq!(games.unranked((&ada.id, &bo.id), NOON).await, None);
}
