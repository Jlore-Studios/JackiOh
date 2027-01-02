//! R9256000 to R9256005: live lobbies through `GET /ws/battlegrounds`, whole games of scripted people and bots
//! on the paused clock.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::time::Duration;

use jackioh_run::battlegrounds::{
    BgAction, BgBackrowKind, BgFightView, BgPace, BgPhase, BgStatKind, BgState, bg_bot_action,
    bg_shop_seconds, bg_view, bg_watched,
};
use jackioh_run::config::{BG_AUGMENT_ROUNDS, BG_HERO_SECONDS, BG_SEATS_MAX, BG_SHOP_SECONDS_MAX};
use jackioh_server::actor::guard::FLOOD_WINDOW_MS;
use jackioh_server::api::http::ApiError;
use jackioh_server::app::{App, now_ms};
use jackioh_server::battlegrounds::actor::BgActor;
use jackioh_server::battlegrounds::queue;
use jackioh_server::battlegrounds::ranked_store::{BgRatingRow, BgTicketRow};
use jackioh_server::battlegrounds::registry::registry;
use jackioh_server::battlegrounds::store::{BgGameRow, BgTables};
use jackioh_server::battlegrounds::{Player, content, start_game, sweep};
use jackioh_server::config::{
    BG_ACTIONS_PER_SECOND, BG_RESUME_AFTER_MS, BG_TAKEOVER_STRENGTH, BOT_FALLBACK_MAX_SECONDS,
    DISCONNECT_GRACE_MS, LEADERBOARD_CACHE_TTL_SECONDS, MATCH_OVER_CLOSE_CODE, MS_PER_SECOND,
    PLAYER_SETTINGS_BYTES_MAX, PLAYER_SETTINGS_GROUPS_MAX, RATING_START, REMATCH_OFFER_TTL_MS,
    SEAT_TAKEN_CLOSE_CODE, WATCH_HELLO_INTERVAL_MS,
};
use jackioh_server::db::store::{PlayerSettingsLimits, PlayerSettingsMergeInput, ProfileStatus};
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason, EconomyTables, JloreGrant, JloreReason};
use jackioh_server::seats::Seat;
use jackioh_shared::battlegrounds_loadout::{cards_to_freeze, look_of};
use jackioh_shared::bots::cosmetics::BotCosmetics;
use jackioh_shared::config::{XP_GAME_CAP, XP_PER_BATTLEGROUNDS_ROUND};
use jackioh_shared::host::battlegrounds::BgServerMessage;
use jackioh_shared::loadout::{CardPicks, Loadout};
use jackioh_shared::ranked::battlegrounds_stats::{BgTally, stats_patch};

use jackioh_server::actor::ws_server::{SOCIAL_PATH, WS_CLOSE, WS_SUBPROTOCOL, bearer_protocol};
use jackioh_server::db::fake::FakeTables;

use super::duos::{PROMPTLY, Served, WsClient, ms, serve, settle};
use crate::api::battlegrounds_lobbies::{act as in_lobby, filled, ok_act, started, view};
use crate::api::casual::{Guest, agrees, device_offer, guest, guest_connects};
use crate::support::common::seeded;
use crate::support::deps::{TestAppOptions, call, empty_test_app, record_logs, test_app_with};
use crate::support::store::{Account, account, fail_on, fake_lock, from, q, stop_failing, uuid};

const PATH: &str = "/ws/battlegrounds";
const BOARD: &str = "/api/battlegrounds/leaderboard";
/// Under `BG_ACTIONS_PER_SECOND`.
pub(super) const PERSON_PACE: Duration = Duration::from_millis(250);
/// How long a person watches what they cannot hurry.
const PERSON_WAITS: Duration = Duration::from_millis(500);
const GOING_AWAY: u16 = 1001;

pub(super) struct Lobby {
    pub(super) app: Arc<App>,
    pub(super) served: Served,
    pub(super) people: Vec<Account>,
    pub(super) id: String,
}

fn seats_of(people: &[Account]) -> Vec<Player> {
    let mut seats: Vec<Player> = people
        .iter()
        .map(|who| Player::Person { profile_id: who.id.clone(), name: who.name.clone() })
        .collect();
    while seats.len() < BG_SEATS_MAX {
        let name = format!("Rival {}", seats.len());
        seats.push(Player::Bot { profile_id: None, name, strength: BG_TAKEOVER_STRENGTH });
    }
    seats
}

fn busy(taken: jackioh_server::seats::Taken) -> ApiError {
    ApiError::internal(format!("busy: {taken:?}"))
}

/// `count` people in the first seats and bots in the rest.
pub(super) async fn lobby(count: u32) -> Lobby {
    let app = empty_test_app().await;
    let mut people = Vec::new();
    for n in 1..=count {
        people.push(account(&app, n, "Player").await);
    }
    let id = start_game(&app, seats_of(&people), busy).await.expect("a game");
    Lobby { served: serve(&app), app, people, id }
}

impl Lobby {
    pub(super) fn actor(&self) -> BgActor {
        registry(&self.app).get(&self.id).expect("the game's actor")
    }

    pub(super) fn state(&self) -> Arc<BgState> {
        self.actor().state()
    }

    pub(super) async fn seat(&self, who: usize) -> WsClient {
        let client = self.served.connect(PATH, &self.people[who].token).await;
        client.send_json(json!({ "type": "hello", "gameId": self.id })).await;
        client
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "clock")
            .await
            .unwrap_or_else(|| panic!("hello got no clock: {:?}", client.frames()));
        client
    }

    async fn row(&self) -> BgGameRow {
        q!(self.app, battlegrounds_get(&self.id)).expect("the game's row")
    }

    /// The seat plays, as a bot of the same strength would, until `done` or its place.
    pub(super) async fn play(&self, client: &WsClient, seat: usize, done: impl Fn(&BgState) -> bool) {
        self.play_at(client, seat, true, done).await;
    }

    /// `hurried` or never Ready.
    async fn play_at(&self, client: &WsClient, seat: usize, hurried: bool, done: impl Fn(&BgState) -> bool) {
        loop {
            let actor = self.actor();
            actor.idle().await;
            let state = actor.state();
            if done(&state) || state.phase == BgPhase::Over || state.seats[seat].place.is_some() {
                return;
            }
            let action = bg_bot_action(&state, content(), seat, BG_TAKEOVER_STRENGTH)
                .filter(|action| hurried || !matches!(action, BgAction::Ready { .. }));
            let wait = match action {
                Some(action) => {
                    client.send_json(act("", action)).await;
                    PERSON_PACE
                }
                None => PERSON_WAITS,
            };
            tokio::time::sleep(wait).await;
        }
    }

    pub(super) async fn wait_until(&self, done: impl Fn(&BgState) -> bool) {
        while !done(&self.state()) {
            tokio::time::sleep(PERSON_WAITS).await;
            self.actor().idle().await;
        }
    }
}

pub(super) fn act(nonce: &str, action: BgAction) -> Value {
    let nonce = if nonce.is_empty() { format!("n{}-{:?}", now_ms(), action) } else { nonce.to_string() };
    json!({ "type": "action", "nonce": nonce, "action": action })
}

fn ready(state: &BgState) -> BgAction {
    BgAction::Ready { round: state.round, phase: state.phase }
}

pub(super) async fn answer_to(client: &WsClient, sent: Value) -> Value {
    let from = client.received();
    client.send_json(sent.clone()).await;
    client
        .wait_for(from, PROMPTLY, |frame| frame["nonce"] == sent["nonce"])
        .await
        .unwrap_or_else(|| panic!("no answer to {sent}: {:?}", client.frames()))
        .2
}

pub(super) fn over(state: &BgState) -> bool {
    state.phase == BgPhase::Over
}

pub(super) fn in_phase(round: i32, phase: BgPhase) -> impl Fn(&BgState) -> bool {
    move |state| (state.round, state.phase) == (round, phase)
}

/// Every place once, the first the winner's, and the row the same.
fn assert_placed(state: &BgState, row: &BgGameRow) {
    assert_placed_of(BG_SEATS_MAX, state, row);
}

fn assert_placed_of(seats: usize, state: &BgState, row: &BgGameRow) {
    let places: BTreeSet<i32> = state.seats.iter().filter_map(|seat| seat.place).collect();
    let wanted: BTreeSet<i32> = (1..).take(seats).collect();
    assert_eq!((places, state.seats.len()), (wanted, seats));
    let kept: Vec<Option<i32>> = row.seats.iter().map(|seat| seat.place).collect();
    assert_eq!(kept, state.seats.iter().map(|seat| seat.place).collect::<Vec<_>>());
    assert!(row.ended_at.is_some() && row.state.is_none() && !row.voided, "{row:?}");
    assert!(row.seats.iter().all(|seat| seat.over && seat.hero.is_some()), "{row:?}");
}

#[tokio::test(start_paused = true)]
async fn r9256000_a_person_and_seven_bots_play_from_the_heroes_to_the_places() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(h.id.clone())));
    h.play(&me, 0, over).await;
    h.wait_until(over).await;
    settle().await;

    let row = h.row().await;
    assert_placed(&h.state(), &row);
    assert_eq!(h.app.seats.of(&h.people[0].id), None);
    let last = me.of_type("view").pop().expect("a view");
    assert_eq!(last["view"]["phase"], "over", "{last}");
    assert_eq!(me.of_type("clock").pop().expect("a clock")["deadline"], Value::Null);
    assert!(me.of_type("error").is_empty(), "{:?}", me.of_type("error"));
    assert!(!me.of_type("fight").is_empty());

    tokio::time::sleep(ms(REMATCH_OFFER_TTL_MS)).await;
    sweep(&h.app).await.expect("a sweep");
    assert!(registry(&h.app).get(&h.id).is_none());
    assert_eq!(me.wait_closed(PROMPTLY).await, Some(MATCH_OVER_CLOSE_CODE));
}

#[tokio::test(start_paused = true)]
async fn r9256000_a_lobby_nobody_hurries_runs_to_its_clocks() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play_at(&me, 0, false, over).await;
    h.actor().idle().await;
    let state = h.state();
    let last = i32::try_from(state.seats[0].results.len()).expect("the rounds it fought");
    h.wait_until(over).await;
    settle().await;
    let row = h.row().await;
    assert_placed(&h.state(), &row);
    let clocks =
        BG_HERO_SECONDS + (1..=last).map(|round| bg_shop_seconds(round, BgPace::Normal)).sum::<i32>();
    let took = row.ended_at.expect("its end") - row.created_at;
    assert!(took >= i64::from(clocks) * 1_000, "{took} ms, {last} rounds of {clocks} s");
}

#[tokio::test(start_paused = true)]
async fn ten_lobbies_at_once_all_reach_their_places() {
    let app = empty_test_app().await;
    let mut games = tokio::task::JoinSet::new();
    for n in 1..=10 {
        let people = vec![account(&app, n, "Player").await];
        let id = start_game(&app, seats_of(&people), busy).await.expect("a game");
        let h = Lobby { served: serve(&app), app: Arc::clone(&app), people, id };
        games.spawn(async move {
            let me = h.seat(0).await;
            h.play(&me, 0, over).await;
            h.wait_until(over).await;
            settle().await;
            assert_placed(&h.state(), &h.row().await);
        });
    }
    assert_eq!(games.join_all().await.len(), 10);
}

#[tokio::test(start_paused = true)]
async fn r9256001_two_people_and_a_leaver_finish_with_the_leavers_own_place() {
    let h = lobby(2).await;
    let (me, leaver) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&leaver, 1, &shop));
    leaver.hang_up().await;
    h.play(&me, 0, |state| state.seats[1].bot.is_some()).await;
    let state = h.state();
    assert_eq!(state.seats[1].bot, Some(BG_TAKEOVER_STRENGTH));
    assert_eq!(state.phase, BgPhase::Shop, "a bot takes a seat as a shop starts");

    // Back, the seat is theirs at once, and gone again a bot's.
    let back = h.seat(1).await;
    h.actor().idle().await;
    assert_eq!(h.state().seats[1].bot, None);
    back.hang_up().await;
    h.play(&me, 0, |state| state.seats[1].bot.is_some()).await;
    h.play(&me, 0, over).await;
    h.wait_until(over).await;
    settle().await;
    let row = h.row().await;
    assert_placed(&h.state(), &row);
    assert_eq!(row.seats[1].profile_id.as_deref(), Some(h.people[1].id.as_str()));
    assert!(!row.seats[1].bot, "dealt to a person");
}

#[tokio::test(start_paused = true)]
async fn r9256001_a_lobby_everyone_left_plays_on_to_its_places() {
    let h = lobby(1).await;
    h.wait_until(|state| state.seats[0].bot.is_some()).await;
    h.wait_until(over).await;
    settle().await;
    assert_placed(&h.state(), &h.row().await);
}

#[tokio::test(start_paused = true)]
async fn r9256004_a_reconnect_in_each_phase_gets_the_view_the_clock_and_the_fight() {
    let h = lobby(1).await;
    let mut me = h.seat(0).await;
    for (round, phase) in [(0, BgPhase::Hero), (1, BgPhase::Shop), (1, BgPhase::Combat), (2, BgPhase::Shop)] {
        h.play(&me, 0, in_phase(round, phase)).await;
        let (before, view) = (me, h.state());
        me = h.seat(0).await;
        assert_eq!(before.wait_closed(PROMPTLY).await, Some(SEAT_TAKEN_CLOSE_CODE));
        let kinds: Vec<Value> = me.frames().iter().map(|frame| frame["type"].clone()).collect();
        let expected = if phase == BgPhase::Combat {
            vec!["loadouts", "view", "fight", "clock"]
        } else {
            vec!["loadouts", "view", "clock"]
        };
        assert_eq!(kinds, expected, "{phase:?}");
        assert_eq!(me.frames()[1]["view"], json!(bg_view(&view, content(), 0)), "{phase:?}");
        if phase == BgPhase::Combat {
            assert_eq!(me.frames()[2]["fight"], json!(BgFightView::of(&view, 0)));
        }
        let clock = me.of_type("clock").remove(0);
        let left = clock["deadline"].as_i64().expect("a deadline") - clock["now"].as_i64().expect("a time");
        assert!(left > 0 && left <= i64::from(BG_SHOP_SECONDS_MAX) * 1_000, "{clock}");
        assert_eq!(h.state().seats[0].bot, None);
    }
}

#[tokio::test(start_paused = true)]
async fn r9256002_a_restart_in_the_shop_and_in_combat_resumes_the_same_state() {
    for phase in [BgPhase::Shop, BgPhase::Combat] {
        let mut h = lobby(1).await;
        let me = h.seat(0).await;
        h.play(&me, 0, in_phase(1, phase)).await;
        if phase == BgPhase::Shop {
            // Mid-shop: only the drain has what was done since the hero pick.
            h.play(&me, 0, |state| state.seats[0].counts.actions > 1).await;
        }
        let before = h.state();
        assert_eq!(before.phase, phase);
        registry(&h.app).drain().await;
        assert_eq!(me.wait_closed(PROMPTLY).await, Some(GOING_AWAY));

        let app = test_app_with(TestAppOptions { db: Some(h.app.db.clone()), ..TestAppOptions::default() });
        let app = app.await;
        jackioh_server::seats::boot(&app).await.expect("the seat ledger boots");
        assert_eq!(app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(h.id.clone())));
        signed_in_again(&app, &h.people[0]);
        h = Lobby { served: serve(&app), app, ..h };
        let me = h.seat(0).await;
        assert_eq!(*h.state(), *before, "{phase:?}");
        h.play(&me, 0, over).await;
        h.wait_until(over).await;
        settle().await;
        assert_placed(&h.state(), &h.row().await);
    }
}

/// `count` people the ranked queue seats with the ladder's bots, wherever it seats them, over an open app.
async fn ranked_lobby(count: u32) -> Lobby {
    ranked_lobby_of(count, None).await
}

/// Eight ladder bots on duty all day, each in `wardrobe`.
async fn ladder_bots(app: &App, wardrobe: Option<&BotCosmetics>) {
    for n in 0..8 {
        let new = from(json!({
            "profileId": uuid(1_000 + n), "strength": n % 5, "speed": 1.0, "persona": "balanced",
            "activeFromHour": 0, "activeHours": 24, "decks": [], "decksCatalogVersion": null,
            "createdAt": now_ms(), "seedRating": 1000.0,
        }));
        q!(app, bots_create(&new));
        if let Some(wardrobe) = wardrobe {
            q!(app, bots_set_cosmetics(&uuid(1_000 + n), wardrobe));
        }
    }
}

/// A ticket in one of the two queues whose owner was heard from just now, due the ladder's bots.
async fn waits_past_the_fallback(app: &App, id: &str, ranked: bool) {
    app.queue_presence.touch(id, now_ms());
    let ticket = BgTicketRow {
        id: format!("ticket-{id}"),
        profile_id: id.to_string(),
        rating: 1000.0,
        enqueued_at: now_ms() - BOT_FALLBACK_MAX_SECONDS * 1_000,
        ranked,
    };
    assert!(q!(app, battlegrounds_ticket_insert(&ticket)));
}

/// The same, everyone in it dressed: each bot in `wardrobe`, the people by `dress`.
async fn ranked_lobby_of(count: u32, wardrobe: Option<&BotCosmetics>) -> Lobby {
    let env = ["BATTLEGROUNDS", "LADDER_BOTS"].map(|name| (name.to_string(), "on".to_string())).to_vec();
    let app = test_app_with(TestAppOptions { env, skip_fixtures: true, ..TestAppOptions::default() }).await;
    let mut people = Vec::new();
    for n in 1..=count {
        people.push(account(&app, n, "Player").await);
    }
    ladder_bots(&app, wardrobe).await;
    if wardrobe.is_some() {
        dress(&app, &people).await;
    }
    for who in &people {
        waits_past_the_fallback(&app, &who.id, true).await;
    }
    queue::sweep(&app).await.expect("a sweep");
    let id = fake_lock(&app).await.tables.battlegrounds.games.first().expect("a game").id.clone();
    Lobby { served: serve(&app), app, people, id }
}

/// Every rating there is, by account.
async fn ratings(app: &App) -> Vec<BgRatingRow> {
    fake_lock(app).await.tables.battlegrounds.ratings.clone()
}

/// The row's seats rated once, each owner by the seat's place.
async fn assert_rated(h: &Lobby) {
    let row = h.row().await;
    assert_placed(&h.state(), &row);
    let ratings = ratings(&h.app).await;
    assert_eq!(ratings.len(), BG_SEATS_MAX);
    let mut moves: Vec<(i32, f64)> = Vec::new();
    for seat in &row.seats {
        let (before, after) = seat.rated.expect("a rated seat");
        let own = ratings.iter().find(|own| Some(own.profile_id.as_str()) == seat.owner()).expect("a rating");
        let place = seat.place.expect("a place");
        assert_eq!((before, after), (RATING_START, own.glicko.rating));
        assert_eq!((own.games, own.top_places, own.last_game_at), (1, i32::from(place <= 4), row.ended_at));
        moves.push((place, after - before));
    }
    moves.sort_by_key(|(place, _)| *place);
    assert!(moves.windows(2).all(|pair| pair[0].1 > pair[1].1), "{moves:?}");
    assert!(moves[3].1 > 0.0 && moves[4].1 < 0.0, "{moves:?}");
}

#[tokio::test(start_paused = true)]
async fn r9257001_a_ranked_game_rates_every_seat_once() {
    let mut h = ranked_lobby(1).await;
    let seat = h.row().await.seat_of(&h.people[0].id).expect("their seat");
    let me = h.seat(0).await;
    h.play(&me, seat, in_phase(1, BgPhase::Combat)).await;
    let bots: Vec<String> =
        h.row().await.seats.iter().filter_map(|seat| seat.bot_profile_id.clone()).collect();
    assert_eq!(bots.len(), 7);

    registry(&h.app).drain().await;
    let app = test_app_with(TestAppOptions { db: Some(h.app.db.clone()), ..TestAppOptions::default() }).await;
    jackioh_server::seats::boot(&app).await.expect("the seat ledger boots");
    for bot in &bots {
        assert_eq!(app.seats.of(bot), Some(Seat::Battlegrounds(h.id.clone())), "a bot's seat is held");
    }
    signed_in_again(&app, &h.people[0]);
    h = Lobby { served: serve(&app), app, ..h };
    let me = h.seat(0).await;
    assert!(ratings(&h.app).await.is_empty(), "nothing before its end");
    // The store is away as the game ends, for less than the first wait; the write is tried again whole.
    let logs = record_logs();
    fail_on(&h.app, "battlegrounds.seatsRated", "the store is away").await;
    let to_the_end = async {
        h.play(&me, seat, over).await;
        h.wait_until(over).await;
    };
    let back = async {
        while !over(&h.state()) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(h.row().await.ended_at.is_none() && ratings(&h.app).await.is_empty(), "neither half landed");
        stop_failing(&h.app).await;
    };
    tokio::join!(to_the_end, back);
    h.actor().idle().await;
    assert_eq!(logs.named("battlegrounds.save.failed").len(), 1);
    assert_rated(&h).await;
    assert!(bots.iter().all(|bot| h.app.seats.of(bot).is_none()), "and the bots are free");
    for frame in me.frames() {
        let mut names = BTreeSet::new();
        keys(&frame, &mut names);
        for mark in ["bot", "bots", "strength", "ranked", "botProfileId", "profileId"] {
            assert!(!names.contains(mark), "{mark}: {frame}");
        }
        assert!(bots.iter().all(|bot| !frame.to_string().contains(bot.as_str())), "a bot's id: {frame}");
    }
}

#[tokio::test(start_paused = true)]
async fn r9257001_an_unranked_game_rates_nobody() {
    let h = lobby(2).await;
    h.wait_until(over).await;
    settle().await;
    assert_placed(&h.state(), &h.row().await);
    assert!(ratings(&h.app).await.is_empty());
    assert!(h.row().await.seats.iter().all(|seat| seat.rated.is_none()));
}

#[tokio::test(start_paused = true)]
async fn r9257001_a_voided_game_rates_nobody() {
    let h = ranked_lobby(1).await;
    h.wait_until(in_phase(1, BgPhase::Shop)).await;
    registry(&h.app).stop_all().await;
    fake_lock(&h.app).await.tables.battlegrounds.games[0].state = Some("not a lobby".to_string());
    assert!(registry(&h.app).actor_for(&h.app, &h.id).await.is_err());
    let row = h.row().await;
    assert!(row.voided && row.ranked && row.ended_at.is_some(), "{row:?}");
    assert!(ratings(&h.app).await.is_empty() && row.seats.iter().all(|seat| seat.rated.is_none()));
    for seat in &row.seats {
        assert_eq!(h.app.seats.of(seat.owner().expect("an owner")), None, "everyone is free");
    }
}

#[tokio::test(start_paused = true)]
async fn r9257001_a_leavers_place_is_rated_as_theirs() {
    let h = ranked_lobby(2).await;
    let row = h.row().await;
    let seats: Vec<usize> = h.people.iter().map(|who| row.seat_of(&who.id).expect("a seat")).collect();
    let me = h.seat(0).await;
    // The other never comes: a bot has their seat from the first shop, and one concedes.
    h.play(&me, seats[0], |state| state.seats[seats[1]].bot.is_some()).await;
    assert_eq!(answer_to(&me, act("leave", BgAction::Concede)).await["type"], "ack");
    h.wait_until(over).await;
    settle().await;
    assert_rated(&h).await;
    let ratings = ratings(&h.app).await;
    for who in &h.people {
        assert!(ratings.iter().any(|own| own.profile_id == who.id), "rated as their own");
    }
}

#[tokio::test(start_paused = true)]
async fn r10801000_a_ranked_games_end_shows_on_the_next_read() {
    let h = ranked_lobby(1).await;
    let who = &h.people[0];
    let games = || async {
        let (status, _, body) = call(&h.app, "GET", BOARD, Some(&who.token), Value::Null).await;
        assert_eq!(status, 200, "{body}");
        body["you"]["games"].clone()
    };
    let seat = h.row().await.seat_of(&who.id).expect("their seat");
    let me = h.seat(0).await;
    h.play(&me, seat, in_phase(1, BgPhase::Shop)).await;

    // The door reads the board, and the game is over before that read's window is.
    let read_at = now_ms();
    assert_eq!(games().await, json!(0));
    assert_eq!(answer_to(&me, act("leave", BgAction::Concede)).await["type"], "ack");
    h.wait_until(over).await;
    h.actor().idle().await;
    assert!(now_ms() - read_at < LEADERBOARD_CACHE_TTL_SECONDS * MS_PER_SECOND, "inside the window");
    assert_eq!(games().await, json!(1));
}

#[tokio::test(start_paused = true)]
async fn r9257001_a_deleted_accounts_seat_is_left_out() {
    let h = ranked_lobby(2).await;
    let row = h.row().await;
    let gone = row.seat_of(&h.people[1].id).expect("a seat");
    let leaver = h.seat(1).await;
    h.play(&leaver, gone, in_phase(1, BgPhase::Shop)).await;
    assert_eq!(answer_to(&leaver, act("leave", BgAction::Concede)).await["type"], "ack");
    h.actor().idle().await;
    assert!(q!(h.app, profiles_remove(&h.people[1].id)));
    h.wait_until(over).await;
    settle().await;
    let row = h.row().await;
    assert_eq!((row.seats[gone].profile_id.as_deref(), row.seats[gone].rated), (None, None));
    assert_eq!(row.seats.iter().filter(|seat| seat.rated.is_some()).count(), BG_SEATS_MAX - 1);
    assert_eq!(ratings(&h.app).await.len(), BG_SEATS_MAX - 1);
}

// Its statistics and its pay (R9259000 to R9259002)

/// What a game's end leaves its people beside their ratings.
async fn left_behind(app: &App) -> (BgTables, EconomyTables) {
    let tables = fake_lock(app).await.tables.clone();
    let (games, lobbies, ratings, tickets) = Default::default();
    (BgTables { games, lobbies, ratings, tickets, ..tables.battlegrounds }, tables.economy)
}

#[tokio::test(start_paused = true)]
async fn r9259000_a_ranked_game_counts_and_pays_its_people_in_the_write_that_ends_it() {
    let h = ranked_lobby(2).await;
    let row = h.row().await;
    let [mine, theirs] = [0, 1].map(|who| row.seat_of(&h.people[who].id).expect("a seat"));
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    // One stays to the end. The other fights a round and is gone for good.
    let first = in_phase(1, BgPhase::Combat);
    tokio::join!(h.play(&me, mine, &first), h.play(&other, theirs, &first));
    other.hang_up().await;
    let before = left_behind(&h.app).await;
    let logs = record_logs();
    fail_on(&h.app, "battlegrounds.gameCounted", "the store is away").await;
    let to_the_end = async {
        h.play(&me, mine, over).await;
        h.wait_until(over).await;
    };
    let back = async {
        while !over(&h.state()) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(left_behind(&h.app).await, before, "nothing of a write that failed");
        assert!(ratings(&h.app).await.is_empty() && h.row().await.ended_at.is_none());
        stop_failing(&h.app).await;
    };
    tokio::join!(to_the_end, back);
    h.actor().idle().await;
    assert_eq!(logs.named("battlegrounds.save.failed").len(), 1);

    let (state, row) = (h.state(), h.row().await);
    let (bg, economy) = left_behind(&h.app).await;
    assert_eq!((bg.histories.len(), bg.heroes.len()), (2, 2), "nobody but the people");
    assert!(state.seats[theirs].bot.is_some() && state.seats[mine].bot.is_none());
    assert_eq!(state.seats[mine].rounds, state.seats[mine].results.len() as i32, "every round they fought");
    assert!((1..state.seats[theirs].results.len() as i32).contains(&state.seats[theirs].rounds));
    for (who, seat) in h.people.iter().zip([mine, theirs]) {
        let kept = bg.histories.iter().find(|kept| kept.profile_id == who.id).expect("their game");
        let own = &state.seats[seat];
        assert_eq!((Some(kept.place), &kept.hero, kept.rated), (own.place, &own.hero, row.seats[seat].rated));
        assert_eq!((&kept.game_id, Some(kept.ended_at)), (&h.id, row.ended_at));
        let shown = bg_view(&state, content(), seat).seats[seat].finish.clone().expect("how they finished");
        assert_eq!(kept.finish, shown, "the board their own screen ends on");
        let mine = |grant: &&JloreGrant| grant.profile_id == who.id && grant.reason == JloreReason::Game;
        let paid: i64 = economy.jlore_grants.iter().filter(mine).map(|grant| grant.delta).sum();
        assert_eq!(paid, if kept.place <= 4 { 20 } else { 10 }, "place {}", kept.place);
        let xp: i64 = economy
            .track_grants
            .iter()
            .filter(|grant| grant.profile_id == who.id)
            .map(|grant| grant.xp)
            .sum();
        assert_eq!(
            xp,
            (i64::from(XP_PER_BATTLEGROUNDS_ROUND) * i64::from(own.rounds)).min(XP_GAME_CAP.into())
        );
    }
    assert_eq!(economy.held_quests, before.1.held_quests);
    assert_eq!(economy.quest_grants, before.1.quest_grants, "no quest arrives or moves");
    let paid: BTreeSet<&str> = economy
        .jlore_grants
        .iter()
        .skip(before.1.jlore_grants.len())
        .map(|grant| grant.profile_id.as_str())
        .collect();
    assert_eq!(paid, h.people.iter().map(|who| who.id.as_str()).collect(), "no bot is paid");

    // The totals, against a count by hand of the one seat its person finished.
    let own = &state.seats[mine];
    let tally = BgTally::of(own.place.expect("a place"));
    assert!(bg.totals.values().all(|total| [BgTally::default(), tally].contains(&total.tally)));
    let total = |kind: BgStatKind, id: &str| {
        let found = bg.totals.iter().find(|((_, held, name), _)| (*held, name.as_str()) == (kind, id));
        found.map(|(_, total)| total.clone()).unwrap_or_else(|| panic!("no {kind:?} {id}"))
    };
    for id in &own.hero_offer {
        let picked = own.hero.as_ref() == Some(id);
        let hero = total(BgStatKind::Hero, id);
        assert_eq!((hero.offers, hero.picks, hero.tally.games), (1, i64::from(picked), i64::from(picked)));
    }
    let units: BTreeSet<&str> = own
        .fielded
        .iter()
        .flat_map(|fielded| &fielded.warband.units)
        .filter_map(|unit| content().unit_of_def(&unit.card))
        .filter(|unit| !unit.token)
        .map(|unit| unit.id.as_str())
        .collect();
    let counted: BTreeSet<&str> = bg
        .totals
        .iter()
        .filter(|((_, kind, _), total)| *kind == BgStatKind::Unit && total.tally.games > 0)
        .map(|((_, _, id), _)| id.as_str())
        .collect();
    assert_eq!(counted, units, "the Units of the final warband, each once");
    // A token traded into the shop and bought back is in `seen`, and in no total (R9259001).
    let token = |id: &String| content().units.get(id).is_some_and(|unit| unit.token);
    let taken: i64 =
        own.seen.iter().filter(|(id, _)| !token(id)).map(|(_, seen)| i64::from(seen.picks)).sum();
    assert_eq!(bg.totals.values().map(|total| total.picks).sum::<i64>(), taken);
    let augments: i64 =
        bg.totals.values().filter(|total| total.kind == BgStatKind::Augment).map(|total| total.picks).sum();
    assert_eq!(augments, own.augments.len() as i64);
    let patch = stats_patch(&h.app.catalog.version);
    assert!(bg.totals.keys().all(|(held, ..)| held == patch));
}

/// One statement a call on Postgres, whose round trips `tests/store/round_trips.rs` counts.
#[tokio::test(start_paused = true)]
async fn r10009000_the_places_of_a_ranked_game_wait_for_these_calls_alone() {
    let h = ranked_lobby(2).await;
    let calls: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&calls);
    fake_lock(&h.app).await.on_call = Some(Arc::new(move |method: &str| {
        sink.lock().expect("the calls").push(method.to_string());
        Ok(())
    }));
    let me = h.seat(0).await;
    h.play(&me, h.row().await.seat_of(&h.people[0].id).expect("their seat"), over).await;
    h.wait_until(over).await;
    h.actor().idle().await;
    let calls = calls.lock().expect("the calls").clone();
    let end = calls.iter().position(|call| call == "battlegrounds.accountsHold").expect("the end");
    assert_eq!(
        calls[end..],
        [
            "battlegrounds.accountsHold",
            "battlegrounds.save",
            "battlegrounds.ratingsLock",
            "battlegrounds.ratingsPut",
            "battlegrounds.seatsRated",
            "battlegrounds.historiesAdd",
            "economy.lockMany",
            "economy.payouts.reads",
            "economy.payouts.write",
            "battlegrounds.gameCounted",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn r9259000_an_unranked_or_voided_game_counts_for_nothing_and_pays_nothing() {
    let h = lobby(2).await;
    let before = left_behind(&h.app).await;
    h.wait_until(over).await;
    settle().await;
    assert_placed(&h.state(), &h.row().await);
    assert_eq!(left_behind(&h.app).await, before);

    let h = ranked_lobby(1).await;
    let before = left_behind(&h.app).await;
    h.wait_until(in_phase(1, BgPhase::Shop)).await;
    registry(&h.app).stop_all().await;
    fake_lock(&h.app).await.tables.battlegrounds.games[0].state = Some("not a lobby".to_string());
    assert!(registry(&h.app).actor_for(&h.app, &h.id).await.is_err());
    assert!(h.row().await.voided);
    assert_eq!(left_behind(&h.app).await, before);
}

#[tokio::test(start_paused = true)]
async fn r9259002_who_queues_and_never_plays_is_paid_nothing() {
    let h = ranked_lobby(3).await;
    let row = h.row().await;
    let seats = [0, 1, 2].map(|who| row.seat_of(&h.people[who].id).expect("a seat"));
    let (me, closes) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, seats[0], &shop), h.play(&closes, seats[1], &shop));
    closes.hang_up().await;
    let before = left_behind(&h.app).await.1;
    h.play(&me, seats[0], over).await;
    h.wait_until(over).await;
    settle().await;
    let state = h.state();
    assert_eq!(seats.map(|seat| state.seats[seat].rounds > 0), [true, false, false]);
    let (bg, economy) = left_behind(&h.app).await;
    assert_eq!(bg.histories.len(), 3, "it is in their history all the same");
    let paid: BTreeSet<&str> = economy
        .jlore_grants
        .iter()
        .skip(before.jlore_grants.len())
        .map(|grant| grant.profile_id.as_str())
        .chain(
            economy
                .track_grants
                .iter()
                .skip(before.track_grants.len())
                .map(|grant| grant.profile_id.as_str()),
        )
        .collect();
    assert_eq!(paid, BTreeSet::from([h.people[0].id.as_str()]));
    let heroes = bg.totals.values().filter(|total| total.kind == BgStatKind::Hero);
    assert_eq!(heroes.map(|total| total.tally.games).sum::<i64>(), 1);
}

#[tokio::test(start_paused = true)]
async fn r9259001_a_deleted_account_leaves_no_history_and_the_totals_stay() {
    let h = ranked_lobby(2).await;
    let row = h.row().await;
    let seats = [0, 1].map(|who| row.seat_of(&h.people[who].id).expect("a seat"));
    let (me, gone) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(2, BgPhase::Shop);
    tokio::join!(h.play(&me, seats[0], &shop), h.play(&gone, seats[1], &shop));
    assert_eq!(answer_to(&gone, act("leave", BgAction::Concede)).await["type"], "ack");
    h.actor().idle().await;
    assert!(q!(h.app, profiles_remove(&h.people[1].id)));
    h.play(&me, seats[0], over).await;
    h.wait_until(over).await;
    settle().await;
    let (bg, _) = left_behind(&h.app).await;
    assert_eq!(bg.histories.iter().map(|kept| &kept.profile_id).collect::<Vec<_>>(), [&h.people[0].id]);
    let heroes: i64 =
        bg.totals.values().filter(|total| total.kind == BgStatKind::Hero).map(|t| t.tally.games).sum();
    assert_eq!(heroes, 1);

    assert!(q!(h.app, profiles_remove(&h.people[0].id)));
    let (after, _) = left_behind(&h.app).await;
    assert!(after.histories.is_empty() && after.heroes.is_empty());
    assert_eq!(after.totals, bg.totals);
}

/// The account's sign-in on another app over the same store.
fn signed_in_again(app: &App, who: &Account) {
    let user = who.token.strip_prefix("token-").unwrap_or(&who.token).to_string();
    crate::support::deps::add_user(app, &user, &format!("{user}@example.test"), true);
}

#[tokio::test(start_paused = true)]
async fn r9256002_a_game_no_server_plays_is_resumed_by_the_sweep_and_its_old_actor_lets_go() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    let app = test_app_with(TestAppOptions { db: Some(h.app.db.clone()), ..TestAppOptions::default() }).await;
    sweep(&app).await.expect("a sweep");
    assert!(registry(&app).get(&h.id).is_none(), "saved a moment ago: another server has it");

    let logs = record_logs();
    let row = h.row().await;
    assert!(q!(h.app, battlegrounds_claim(&h.id, row.version, now_ms())), "another server took it");
    let kept = h.row().await;
    // Ready ends the shop, and with it comes a save, which finds the row another's.
    client_ready(&h, &me).await;
    assert_eq!(me.wait_closed(PROMPTLY).await, Some(GOING_AWAY));
    assert_eq!(logs.named("battlegrounds.row.lost").len(), 1);
    assert_eq!(h.row().await, kept, "nothing was written");
    assert!(registry(&h.app).get(&h.id).is_none());

    tokio::time::sleep(ms(BG_RESUME_AFTER_MS + 1)).await;
    assert_eq!(sweep(&app).await.expect("a sweep"), Vec::<String>::new());
    assert!(registry(&app).get(&h.id).is_some(), "nobody plays it: the sweep does");
}

async fn client_ready(h: &Lobby, client: &WsClient) {
    client.send_json(act("", ready(&h.state()))).await;
}

#[tokio::test(start_paused = true)]
async fn r9256002_a_lobby_plays_on_through_a_failed_save() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    let kept = h.row().await;
    fail_on(&h.app, "battlegrounds.save", "the store is away").await;
    h.play(&me, 0, in_phase(1, BgPhase::Combat)).await;
    assert_eq!(h.row().await, kept);
    stop_failing(&h.app).await;
    h.play(&me, 0, in_phase(2, BgPhase::Shop)).await;
    let row = h.row().await;
    let saved: BgState = serde_json::from_str(row.state.as_deref().expect("a state")).expect("the lobby");
    assert_eq!((saved.round, saved.phase, row.version), (2, BgPhase::Shop, kept.version + 1));
}

#[tokio::test(start_paused = true)]
async fn r9256003_a_lobby_this_build_cannot_play_is_voided_without_places() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    registry(&h.app).stop_all().await;
    {
        let mut data = fake_lock(&h.app).await;
        let row = &mut data.tables.battlegrounds.games[0];
        let mut state: BgState =
            serde_json::from_str(row.state.as_deref().expect("a state")).expect("the lobby");
        state.seats[1].hero = Some("a-hero-no-build-has".to_string());
        row.state = Some(serde_json::to_string(&state).expect("its JSON"));
    }
    let back = h.served.connect(PATH, &h.people[0].token).await;
    back.send_json(json!({ "type": "hello" })).await;
    assert_eq!(back.wait_closed(PROMPTLY).await, Some(4404));
    let row = h.row().await;
    assert!(row.voided && row.ended_at.is_some() && row.state.is_none(), "{row:?}");
    assert!(row.seats.iter().all(|seat| seat.place.is_none() && seat.over), "{row:?}");
    assert_eq!(h.app.seats.of(&h.people[0].id), None);
}

#[tokio::test(start_paused = true)]
async fn a_refused_action_changes_nothing() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    let before = h.state();
    let views = me.of_type("view").len();
    for (nonce, action) in [
        ("card", BgAction::Buy { uid: 9_999 }),
        ("round", BgAction::Refresh { round: 7 }),
        ("late", BgAction::Ready { round: 0, phase: BgPhase::Hero }),
    ] {
        let answer = answer_to(&me, act(nonce, action)).await;
        assert_eq!(
            (&answer["type"], &answer["code"]),
            (&json!("error"), &json!("illegal_action")),
            "{answer}"
        );
    }
    let from = me.received();
    me.send_json(json!({ "type": "action", "nonce": "x", "action": { "type": "cheat" } })).await;
    let refused = me.wait_for(from, PROMPTLY, |frame| frame["code"] == "malformed").await;
    assert!(refused.is_some(), "{:?}", me.frames());
    assert_eq!(*h.state(), *before);
    assert_eq!(me.of_type("view").len(), views, "no view for nothing");

    tokio::time::sleep(PROMPTLY).await;
    let buy = BgAction::Buy { uid: before.seats[0].shop.units[0].uid };
    let sent = act("buy", buy);
    let answer = answer_to(&me, sent.clone()).await;
    assert_eq!(answer["type"], "ack", "{answer}");
    let bought = h.state();
    assert_eq!(bought.seats[0].hand.len(), before.seats[0].hand.len() + 1);
    assert_eq!(answer_to(&me, sent).await["type"], "ack");
    assert_eq!(*h.state(), *bought);
}

#[tokio::test(start_paused = true)]
async fn r9265002_a_seat_has_its_own_ten_actions_a_second() {
    let h = lobby(2).await;
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    let press = |n: usize| act(&format!("press-{n}"), BgAction::Refresh { round: 7 });
    let code = |answer: Value| answer["code"].as_str().unwrap_or_default().to_string();
    for n in 1..=BG_ACTIONS_PER_SECOND {
        assert_eq!(
            code(answer_to(&me, press(n)).await),
            "illegal_action",
            "press {n} is the rules' to refuse"
        );
    }
    assert_eq!(BG_ACTIONS_PER_SECOND, 10);
    assert_eq!(code(answer_to(&me, press(11)).await), "rate_limited");
    assert_eq!(
        code(answer_to(&other, press(1)).await),
        "illegal_action",
        "the other seat's second is its own"
    );

    tokio::time::sleep(ms(FLOOD_WINDOW_MS)).await;
    assert_eq!(code(answer_to(&me, press(12)).await), "illegal_action", "a second later it may again");
}

/// Every key anywhere in a frame.
fn keys(value: &Value, into: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (key, inner) in fields {
                into.insert(key.clone());
                keys(inner, into);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys(item, into)),
        _ => {}
    }
}

#[tokio::test(start_paused = true)]
async fn r9256004_no_message_of_a_full_game_holds_what_its_seat_may_not_see() {
    let h = lobby(2).await;
    let clients = [h.seat(0).await, h.seat(1).await];
    let seed = h.state().seed.clone();
    let mut compared = 0;
    let mut last = [0, 0];
    while !over(&h.state()) {
        for (seat, client) in clients.iter().enumerate() {
            let acted = std::cell::Cell::new(false);
            h.play(client, seat, |_| acted.replace(true)).await;
        }
        settle().await;
        h.actor().idle().await;
        settle().await;
        for (seat, client) in clients.iter().enumerate() {
            let views = client.of_type_since(last[seat], "view");
            if let Some(view) = views.last() {
                last[seat] = client.received();
                assert_eq!(view["view"], json!(bg_view(&h.state(), content(), seat)), "seat {seat}");
                compared += 1;
            }
        }
        if h.state().seats[..2].iter().all(|seat| seat.place.is_some()) {
            h.wait_until(over).await;
        }
    }
    settle().await;
    assert!(compared > 20, "{compared} views compared");

    for (seat, client) in clients.iter().enumerate() {
        let mut fights = 0;
        for frame in client.frames() {
            let text = frame.to_string();
            assert!(!text.contains(&seed), "the lobby's seed: {text}");
            let mut names = BTreeSet::new();
            keys(&frame, &mut names);
            for secret in ["bot", "bots", "strength", "salt", "steps", "pool", "refused", "profileId"] {
                assert!(!names.contains(secret), "{secret}: {text}");
            }
            let read: BgServerMessage =
                serde_json::from_value(frame.clone()).expect("a frame of the protocol");
            assert_eq!(json!(read), frame, "nothing outside the protocol's types");
            match read {
                BgServerMessage::View { view } => assert_eq!(view.seat, seat),
                BgServerMessage::Fight { fight } => {
                    fights += 1;
                    assert_ne!(fight.foe.seat, seat);
                    assert_eq!(
                        names.iter().filter(|name| *name == "seed").count(),
                        1,
                        "the combat's: {text}"
                    );
                }
                BgServerMessage::Watch { view } => assert_ne!(view.seat, seat, "another's, once out"),
                BgServerMessage::WatchFight { .. } => {
                    assert_eq!(
                        names.iter().filter(|name| *name == "seed").count(),
                        1,
                        "the combat's: {text}"
                    );
                }
                _ => assert!(!names.contains("seed"), "{text}"),
            }
        }
        assert!(fights > 0);
    }
}

#[tokio::test(start_paused = true)]
async fn r9256005_a_placed_player_may_start_another_game_while_the_lobby_plays_on() {
    let h = lobby(2).await;
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&other, 1, &shop));
    let mine = vec![Player::Person { profile_id: h.people[0].id.clone(), name: "Player".to_string() }];
    let twice = [mine, seats_of(&[]).split_off(1)].concat();
    assert!(start_game(&h.app, twice.clone(), busy).await.is_err(), "one game at a time");

    let answer = answer_to(&me, act("leave", BgAction::Concede)).await;
    assert_eq!(answer["type"], "ack", "{answer}");
    h.actor().idle().await;
    let row = h.row().await;
    assert!(row.seats[0].over && row.seats[0].place.is_some() && row.ended_at.is_none(), "{row:?}");
    assert_eq!(h.app.seats.of(&h.people[0].id), None);
    let next = start_game(&h.app, twice, busy).await.expect("another game");
    assert_ne!(next, h.id);
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(next.clone())));

    // The first game's end does not free the second's seat.
    h.play(&other, 1, over).await;
    h.wait_until(over).await;
    settle().await;
    assert_placed(&h.state(), &h.row().await);
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(next)));
}

#[tokio::test(start_paused = true)]
async fn r9256004_a_reconnect_after_a_concession_ended_the_game_closes_nobody() {
    let app = empty_test_app().await;
    let people = vec![account(&app, 1, "Player").await, account(&app, 2, "Player").await];
    let seats = seats_of(&people)[..2].to_vec();
    let id = start_game(&app, seats, busy).await.expect("a game of two");
    let h = Lobby { served: serve(&app), app, people, id };
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&other, 1, &shop));
    assert_eq!(answer_to(&other, act("leave", BgAction::Concede)).await["type"], "ack");
    h.actor().idle().await;
    assert!(over(&h.state()));
    let kept = h.row().await;
    assert_eq!(kept.seats.iter().map(|seat| seat.place).collect::<Vec<_>>(), [Some(1), Some(2)]);

    let logs = record_logs();
    me.hang_up().await;
    let back = h.seat(0).await;
    h.actor().idle().await;
    settle().await;
    assert_eq!((back.close_code(), other.close_code()), (None, None));
    assert_eq!(back.of_type("view").pop().expect("a view")["view"]["phase"], "over");
    assert_eq!(back.of_type("clock").pop().expect("a clock")["deadline"], Value::Null);
    for event in ["battlegrounds.phase.failed", "battlegrounds.row.lost", "battlegrounds.step.refused"] {
        assert!(logs.named(event).is_empty(), "{event}");
    }
    assert_eq!(h.row().await, kept);
}

#[tokio::test(start_paused = true)]
async fn r9256001_a_dropped_socket_keeps_the_seat_for_the_grace() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    me.hang_up().await;
    tokio::time::sleep(ms(DISCONNECT_GRACE_MS) - PROMPTLY).await;
    assert_eq!(h.state().seats[0].bot, None);
    let back = h.seat(0).await;
    tokio::time::sleep(ms(DISCONNECT_GRACE_MS)).await;
    assert_eq!(h.state().seats[0].bot, None, "back in time");
    assert_eq!(back.close_code(), None);
}

#[tokio::test(start_paused = true)]
async fn r9256001_a_socket_replaced_during_the_grace_keeps_the_seat() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    me.hang_up().await;
    tokio::time::sleep(ms(DISCONNECT_GRACE_MS) / 2).await;
    let back = h.seat(0).await;
    // The first tab's close comes after the second tab has the seat: no absence, so no new grace.
    let second = h.seat(0).await;
    assert_eq!(back.wait_closed(PROMPTLY).await, Some(SEAT_TAKEN_CLOSE_CODE));
    h.play(&second, 0, in_phase(1, BgPhase::Shop)).await;
    tokio::time::sleep(ms(DISCONNECT_GRACE_MS) * 2).await;
    h.actor().idle().await;
    // A bot takes a seat as a shop starts: this one starts after any grace would have run out.
    let round = h.state().round;
    h.wait_until(|state| state.round > round && state.phase == BgPhase::Shop).await;
    assert_eq!((h.state().seats[0].bot, second.close_code()), (None, None));
}

#[tokio::test(start_paused = true)]
async fn hellos_repeated_on_one_socket_are_answered_once_an_interval() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    let greeted = async || {
        h.actor().idle().await;
        settle().await;
        me.of_type("view").len()
    };
    assert_eq!(greeted().await, 1);
    for _ in 0..3 {
        me.send_json(json!({ "type": "hello" })).await;
    }
    assert_eq!(greeted().await, 2, "the first alone");
    tokio::time::sleep(ms(WATCH_HELLO_INTERVAL_MS)).await;
    me.send_json(json!({ "type": "hello" })).await;
    assert_eq!(greeted().await, 3);
}

#[tokio::test(start_paused = true)]
async fn r9256002_an_end_the_store_refuses_is_resumed_and_ended_by_the_sweep() {
    let app = empty_test_app().await;
    let people = vec![account(&app, 1, "Player").await, account(&app, 2, "Player").await];
    let seats = seats_of(&people)[..2].to_vec();
    let id = start_game(&app, seats, busy).await.expect("a game of two");
    let h = Lobby { served: serve(&app), app, people, id };
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&other, 1, &shop));
    let kept = h.row().await;
    fail_on(&h.app, "battlegrounds.save", "the store is away").await;
    let logs = record_logs();
    assert_eq!(answer_to(&other, act("leave", BgAction::Concede)).await["type"], "ack");
    assert_eq!(me.wait_closed(ms(BG_RESUME_AFTER_MS)).await, Some(GOING_AWAY), "one that comes back at once");
    assert_eq!(logs.named("battlegrounds.end.unrecorded").len(), 1);
    // Nobody was shown an end that is not written, and the game is live as it was last saved.
    assert!(me.of_type("view").iter().all(|frame| frame["view"]["phase"] != "over"));
    assert_eq!(h.row().await, kept);
    assert!(registry(&h.app).get(&h.id).is_none());
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(h.id.clone())));

    stop_failing(&h.app).await;
    tokio::time::sleep(ms(BG_RESUME_AFTER_MS + 1)).await;
    assert_eq!(sweep(&h.app).await.expect("a sweep"), Vec::<String>::new());
    assert!(shop(&h.state()), "the phase it was saved in");
    // The concession fell with its phase (R9256002), so it is made again.
    let (_me, other) = (h.seat(0).await, h.seat(1).await);
    assert_eq!(answer_to(&other, act("again", BgAction::Concede)).await["type"], "ack");
    h.actor().idle().await;
    let row = h.row().await;
    assert_eq!(row.seats.iter().map(|seat| seat.place).collect::<Vec<_>>(), [Some(1), Some(2)]);
    assert!(row.ended_at.is_some() && !row.voided, "{row:?}");
    assert_eq!(h.app.seats.of(&h.people[0].id), None);
}

#[tokio::test(start_paused = true)]
async fn a_finished_game_nobody_watches_goes_at_the_next_sweep() {
    let app = empty_test_app().await;
    let people = vec![account(&app, 1, "Player").await, account(&app, 2, "Player").await];
    let seats = seats_of(&people)[..2].to_vec();
    let id = start_game(&app, seats, busy).await.expect("a game of two");
    let h = Lobby { served: serve(&app), app, people, id };
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&other, 1, &shop));
    assert_eq!(answer_to(&other, act("leave", BgAction::Concede)).await["type"], "ack");
    h.actor().idle().await;
    other.hang_up().await;
    settle().await;
    sweep(&h.app).await.expect("a sweep");
    assert!(registry(&h.app).get(&h.id).is_some(), "one of them still looks at it");
    me.hang_up().await;
    settle().await;
    sweep(&h.app).await.expect("a sweep");
    assert!(registry(&h.app).get(&h.id).is_none());
}

#[tokio::test(start_paused = true)]
async fn a_game_started_or_joined_once_the_drain_began_is_saved_and_let_go() {
    let app = empty_test_app().await;
    let people = vec![account(&app, 1, "Player").await];
    registry(&app).drain().await;
    let id = start_game(&app, seats_of(&people), busy).await.expect("a game");
    let h = Lobby { served: serve(&app), app, people, id };
    let row = h.row().await;
    assert!(row.ended_at.is_none() && row.state.is_some(), "live for the next server: {row:?}");
    assert!(registry(&h.app).get(&h.id).is_none());
    // One who comes back now resumes it into an actor that has stopped already.
    let client = h.served.connect(PATH, &h.people[0].token).await;
    client.send_json(json!({ "type": "hello", "gameId": h.id })).await;
    assert_eq!(client.wait_closed(PROMPTLY).await, Some(GOING_AWAY));
    assert!(registry(&h.app).get(&h.id).is_none());
    assert!(h.row().await.ended_at.is_none());
}

// Cosmetics (R9962000, R9962001)

/// Every card a seat may hold wears a border its account may wear and a foil it does not own; the account picks a
/// playmat and an earned hull it owns, and a back it does not.
async fn dress(app: &App, people: &[Account]) {
    let limits = PlayerSettingsLimits {
        max_groups: i64::try_from(PLAYER_SETTINGS_GROUPS_MAX).expect("a cap"),
        max_bytes: i64::try_from(PLAYER_SETTINGS_BYTES_MAX).expect("a cap"),
    };
    let picks: Vec<CardPicks> = from(worn_cards("border-bone", Some("foil-galaxy")));
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    for who in people {
        let grant: CosmeticGrant = CosmeticGrant {
            profile_id: who.id.clone(),
            card_id: None,
            cosmetic_id: HULL.to_string(),
            delta: 1,
            reason: EconomyReason::PackOpen,
            reference: None,
            dev: false,
            at: now_ms(),
        };
        assert!(tx.economy_cosmetics_grant(&grant).await.expect("a grant"));
        let values = json!({ "table": "table-felt", "cardBack": UNOWNED_BACK, "starshipHull": HULL });
        let input: PlayerSettingsMergeInput = from(json!({
            "profileId": who.id, "groups": { "cosmetics": { "at": 1, "values": values } }, "at": 1,
        }));
        tx.player_settings_merge(&input, &limits).await.expect("the settings");
        tx.economy_card_picks_upload(&who.id, &picks, 1).await.expect("the cards' picks");
    }
    tx.commit().await.expect("commit");
}

const HULL: &str = "starship-hull-scout";
const UNOWNED_BACK: &str = "card-back-nebula";

fn worn_cards(border: &str, foil: Option<&str>) -> Value {
    let cards = cards_to_freeze(content());
    let worn = cards.into_iter().map(|card| match foil {
        Some(foil) => json!({ "cardId": card, "border": border, "foil": foil }),
        None => json!({ "cardId": card, "border": border }),
    });
    worn.collect::<Vec<Value>>().into()
}

/// What the seats wear, as the socket is told: a game that just restarted may tell it the clock first.
async fn told_worn(client: &WsClient) -> Value {
    client.wait_for(0, PROMPTLY, |frame| frame["type"] == "loadouts").await.expect("the seats' loadouts").2
}

/// As `lobby`, its people dressed before it starts.
pub(super) async fn dressed_lobby(count: u32) -> Lobby {
    let app = empty_test_app().await;
    let mut people = Vec::new();
    for n in 1..=count {
        people.push(account(&app, n, "Player").await);
    }
    dress(&app, &people).await;
    let id = start_game(&app, seats_of(&people), busy).await.expect("a game");
    Lobby { served: serve(&app), app, people, id }
}

#[tokio::test(start_paused = true)]
async fn r9962000_a_seat_wears_what_it_owned_as_the_game_started_through_a_reconnect_and_a_restart() {
    let mut h = dressed_lobby(2).await;
    let me = h.seat(0).await;
    let worn = me.frames()[0].clone();
    assert_eq!(worn["type"], "loadouts", "{worn}");
    let seats = worn["seats"].as_array().expect("the seats").clone();
    assert_eq!(seats.len(), BG_SEATS_MAX);
    let plain = json!(Loadout::defaults().seat);
    for seat in &seats[..2] {
        assert_eq!((&seat["table"], &seat["starshipHull"]), (&json!("table-felt"), &json!(HULL)));
        assert_eq!(seat["cardBack"], plain["cardBack"], "a back it does not own");
    }
    assert!(seats[2..].iter().all(|seat| *seat == plain), "a bot with no wardrobe: {worn}");

    // It changes its mind mid-game, and the game goes on as it was.
    h.play(&me, 0, in_phase(1, BgPhase::Combat)).await;
    let dressed = me.of_type("cardLoadouts");
    assert!(!dressed.is_empty());
    let changed: Vec<CardPicks> = from(worn_cards("border-circuit", None));
    for picks in &changed {
        q!(h.app, economy_card_picks_put(&h.people[0].id, picks, 2));
    }
    let again = h.seat(0).await;
    assert_eq!(told_worn(&again).await, worn);
    assert_eq!(again.of_type("cardLoadouts")[0]["cards"][0]["border"], "border-bone");

    registry(&h.app).drain().await;
    let app = test_app_with(TestAppOptions { db: Some(h.app.db.clone()), ..TestAppOptions::default() }).await;
    jackioh_server::seats::boot(&app).await.expect("the seat ledger boots");
    signed_in_again(&app, &h.people[0]);
    h = Lobby { served: serve(&app), app, ..h };
    let me = h.seat(0).await;
    assert_eq!(told_worn(&me).await, worn);
    h.play(&me, 0, over).await;
    h.wait_until(over).await;
    settle().await;
    assert!(h.row().await.seats.iter().all(|seat| seat.loadout.is_none()), "kept only while it runs");
    // Its last warbands still wear it.
    let last = h.seat(0).await;
    assert_eq!(told_worn(&last).await, worn);
    for frame in [me.of_type("cardLoadouts"), last.of_type("cardLoadouts")].concat() {
        for card in frame["cards"].as_array().expect("cards") {
            assert_eq!((&card["border"], &card["foil"]), (&json!("border-bone"), &Value::Null), "{frame}");
        }
    }
}

/// R10043000: a lobby's seats wear one of their favorites too, each its own draw of the game's seed.
#[tokio::test(start_paused = true)]
async fn r10043000_a_battlegrounds_seat_wears_one_of_its_favorites_all_game() {
    use jackioh_server::loadout::{AccountPicks, SeatPicks};
    let app = empty_test_app().await;
    let who = account(&app, 1, "Player").await;
    dress(&app, std::slice::from_ref(&who)).await;
    let marked: Vec<String> = ["table-felt", "table-wood", "table-tavern"].map(str::to_string).into();
    q!(app, player_settings_set_favorites(&who.id, "table", &marked, now_ms()));
    let id = start_game(&app, seats_of(std::slice::from_ref(&who)), busy).await.expect("a game");
    let h = Lobby { served: serve(&app), app, people: vec![who], id };
    let row = h.row().await;
    let seed = serde_json::from_str::<Value>(row.state.as_deref().expect("a live game")).expect("its state")
        ["seed"]
        .as_str()
        .expect("a seed")
        .to_string();
    let picks = SeatPicks {
        account: AccountPicks {
            picks: [("table".to_string(), "table-felt".to_string())].into(),
            favorites: [("table".to_string(), marked)].into(),
            ..AccountPicks::default()
        },
        ..SeatPicks::default()
    };
    let drawn = picks.draw(&seed, &h.people[0].id).freeze(None, &[]).seat.table;
    let me = h.seat(0).await;
    assert_eq!(told_worn(&me).await["seats"][0]["table"], json!(drawn));
}

/// Holds `client`, whose own seat is `viewer`, to R9962001: a card's picks follow the frame that showed it, once a
/// socket. Answers whose cards it was told the picks of. The bots of a `dressed_lobby` wear nothing.
pub(super) fn assert_told_as_shown(client: &WsClient, viewer: Option<usize>) -> BTreeSet<usize> {
    let (mut shown, mut told) = (BTreeSet::new(), BTreeSet::new());
    let mut watched = None;
    let as_seat =
        |frame: &Value| frame["seat"].as_u64().and_then(|seat| usize::try_from(seat).ok()).expect("a seat");
    for frame in client.frames() {
        if frame["type"] == "cardLoadouts" {
            for card in frame["cards"].as_array().expect("cards") {
                let card = (as_seat(&frame), card["cardId"].as_str().expect("a card").to_string());
                assert!(shown.contains(&card), "{card:?} was not shown to {viewer:?}");
                assert!(told.insert(card), "told twice: {frame}");
            }
            continue;
        }
        assert!(!frame.to_string().contains("border-bone"), "picks outside their frame: {frame}");
        let dressed = shown.iter().filter(|(seat, _): &&(usize, String)| *seat < 2);
        assert_eq!(dressed.cloned().collect::<BTreeSet<_>>(), told, "shown and not told");
        if frame["type"] == "watch" {
            watched = Some(as_seat(&frame["view"]));
        }
        let whose = if frame["type"] == "watch" || frame["type"] == "watchFight" { watched } else { viewer };
        if let Some(whose) = whose {
            shown.extend(shows(&frame, whose));
        }
    }
    told.into_iter().map(|(seat, _)| seat).collect()
}

/// The cards `frame` shows of `seat`, by the card their picks are held under, read off its JSON.
fn shows(frame: &Value, viewer: usize) -> BTreeSet<(usize, String)> {
    let look = |def: &str| look_of(def).to_string();
    let def_of = |id: &str| {
        let content = content();
        let unit = content.units.get(id).map(|entry| entry.def.clone());
        unit.or_else(|| content.spells.get(id).map(|entry| entry.def.clone()))
            .or_else(|| content.backrow.get(id).map(|entry| entry.def.clone()))
            .expect("an entry of the content")
    };
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let mut shown = BTreeSet::new();
    match frame["type"].as_str() {
        Some("view" | "watch") => {
            let view = &frame["view"];
            for place in ["hand", "board", "backrow"] {
                for card in list(&view["own"][place]) {
                    if let Some(id) = card["id"].as_str() {
                        shown.insert((viewer, look(&def_of(id))));
                    }
                }
            }
            for (seat, rival) in list(&view["seats"]).iter().enumerate() {
                for place in ["units", "backrow"] {
                    for card in list(&rival["finish"][place]) {
                        shown.insert((seat, look(&def_of(card["id"].as_str().expect("an id")))));
                    }
                }
            }
        }
        Some("fight" | "watchFight") => {
            let fight = &frame["fight"];
            let foe = usize::try_from(fight["foe"]["seat"].as_u64().expect("a seat")).expect("a seat");
            for side in ["p1", "p2"] {
                let owner = if fight["side"] == side { viewer } else { foe };
                for place in ["units", "opening", "backrow"] {
                    for card in list(&fight["input"][side][place]) {
                        let def = card["card"].as_str().expect("a card");
                        let hidden = place == "backrow"
                            && content().backrow.values().any(|entry| {
                                entry.def == def && !matches!(entry.kind, BgBackrowKind::FieldSpell)
                            });
                        if !hidden {
                            shown.insert((owner, look(def)));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    shown
}

#[tokio::test(start_paused = true)]
async fn r9962001_no_frame_names_picks_of_a_card_its_receiver_was_not_shown() {
    let h = dressed_lobby(2).await;
    let clients = [h.seat(0).await, h.seat(1).await];
    tokio::join!(h.play(&clients[0], 0, over), h.play(&clients[1], 1, over));
    h.wait_until(over).await;
    settle().await;
    let mut met = false;
    for (viewer, client) in clients.iter().enumerate() {
        met |= assert_told_as_shown(client, Some(viewer)).contains(&(1 - viewer));
    }
    assert!(met, "the two never met");
}

#[tokio::test(start_paused = true)]
async fn r9962001_a_player_who_is_out_is_told_the_picks_of_what_they_watch() {
    let (h, clients) = first_out(dressed_lobby(2).await).await;
    let back = h.seat(0).await;
    h.play(&clients[1], 1, |state| state.phase == BgPhase::Combat).await;
    shown(&h).await;
    assert_eq!(watched(&h, &back), 1);
    assert!(!back.of_type("watchFight").is_empty());
    assert!(assert_told_as_shown(&back, Some(0)).contains(&1), "{:?}", back.of_type("cardLoadouts"));
}

#[tokio::test(start_paused = true)]
async fn r9962000_a_ladder_bots_seat_wears_its_wardrobe_in_a_persons_form() {
    let wardrobe: BotCosmetics = from(json!({
        "wardrobe": { "cards": [], "account": [HULL] },
        "account": { "picks": { "table": "table-felt", "starshipHull": HULL }, "fullArt": true },
        "cards": worn_cards("border-bone", None),
        "drawnAt": now_ms(),
    }));
    let h = ranked_lobby_of(1, Some(&wardrobe)).await;
    let seat = h.row().await.seat_of(&h.people[0].id).expect("their seat");
    let me = h.seat(0).await;
    let seats = me.frames()[0]["seats"].as_array().expect("the seats").clone();
    assert_eq!(seats.len(), BG_SEATS_MAX);
    assert_eq!(seats[0]["table"], "table-felt");
    assert!(seats.iter().all(|own| *own == seats[seat]), "a bot's seat reads as a person's: {seats:?}");
    // And so do its cards, by the first fight that shows one: a warband may be empty in round 1.
    let told = |bot: bool| {
        let frames = me.of_type("cardLoadouts").into_iter();
        let whose = frames.filter(|frame| (frame["seat"] != json!(seat)) == bot);
        whose
            .map(|frame| frame["cards"][0].as_object().expect("a card").keys().cloned().collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let both = || !told(false).is_empty() && !told(true).is_empty();
    h.play(&me, seat, |state| state.round >= 2 && both()).await;
    let (mine, bots) = (told(false), told(true));
    assert!(both(), "mine {mine:?}, a bot's {bots:?}");
    assert!(mine.iter().chain(&bots).all(|keys| *keys == mine[0]), "mine {mine:?}, a bot's {bots:?}");
}

// Custom lobbies (R9258000 to R9258004)

/// The first game of a custom lobby, started over HTTP, and the lobby's code.
async fn custom(count: u32, seats: usize, pace: &str) -> (Lobby, String) {
    let app = empty_test_app().await;
    let mut people = Vec::new();
    for n in 1..=count {
        people.push(account(&app, n, "Player").await);
    }
    let code = filled(&app, &people, seats, pace).await;
    let id = started(&app, &people, &code).await;
    (Lobby { served: serve(&app), app, people, id }, code)
}

/// The game played to its end by everyone in it.
async fn played_out(h: Lobby) -> (Lobby, Vec<WsClient>) {
    let h = Arc::new(h);
    let mut playing = tokio::task::JoinSet::new();
    for seat in 0..h.people.len() {
        let h = Arc::clone(&h);
        playing.spawn(async move {
            let client = h.seat(seat).await;
            h.play(&client, seat, over).await;
            (seat, client)
        });
    }
    let mut clients = playing.join_all().await;
    clients.sort_by_key(|(seat, _)| *seat);
    h.wait_until(over).await;
    settle().await;
    let h = Arc::try_unwrap(h).unwrap_or_else(|_| panic!("the only reference"));
    (h, clients.into_iter().map(|(_, client)| client).collect())
}

/// Open again, nobody Ready.
async fn assert_returned(h: &Lobby, code: &str) {
    for (at, who) in h.people.iter().enumerate() {
        let shown = view(&h.app, who, code).await;
        assert_eq!((&shown["started"], &shown["gameId"]), (&json!(false), &Value::Null), "{shown}");
        assert_eq!(shown["you"], json!(at), "in the seat it had");
        let seats = shown["seats"].as_array().expect("the seats");
        assert!(seats.iter().all(|seat| seat["ready"] == false), "{shown}");
        assert_eq!(h.app.seats.of(&who.id), None);
    }
}

#[tokio::test(start_paused = true)]
async fn r9258003_one_person_and_seven_bots_play_and_return_to_the_lobby() {
    let (h, code) = custom(1, 8, "fast").await;
    let social = h.served.connect(SOCIAL_PATH, &h.people[0].token).await;
    let nudge = json!({ "type": "battlegroundsLobby", "code": code });
    assert_eq!(h.state().pace, BgPace::Fast);
    let (h, _) = played_out(h).await;
    assert_placed_of(8, &h.state(), &h.row().await);
    assert!(social.wait_for(0, PROMPTLY, |frame| *frame == nudge).await.is_some(), "told it is open again");
    assert_returned(&h, &code).await;
    let next = started(&h.app, &h.people, &code).await;
    assert_ne!(next, h.id);
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(next)));
}

#[tokio::test(start_paused = true)]
async fn r9258003_eight_people_play_to_their_places() {
    let (h, code) = custom(8, 8, "normal").await;
    let (h, _) = played_out(h).await;
    let row = h.row().await;
    assert_placed_of(8, &h.state(), &row);
    assert!(row.seats.iter().all(|seat| !seat.bot && seat.profile_id.is_some()), "{row:?}");
    assert_returned(&h, &code).await;
}

#[tokio::test(start_paused = true)]
async fn r9258003_three_people_and_no_bots_meet_ghosts() {
    let (h, code) = custom(3, 3, "normal").await;
    let (h, clients) = played_out(h).await;
    assert_placed_of(3, &h.state(), &h.row().await);
    let fights: Vec<Value> = clients.iter().flat_map(|client| client.of_type("fight")).collect();
    assert!(fights.iter().any(|frame| frame["fight"]["foe"]["ghost"] == true), "{} fights", fights.len());
    assert!(fights.iter().any(|frame| frame["fight"]["foe"]["ghost"] == false));
    assert_returned(&h, &code).await;
}

/// Changes the saved lobby of `h`'s game, which no server plays.
async fn tamper(h: &Lobby, change: impl Fn(&mut BgState)) {
    let mut data = fake_lock(&h.app).await;
    let row = &mut data.tables.battlegrounds.games[0];
    let mut state: BgState = serde_json::from_str(row.state.as_deref().expect("a state")).expect("the lobby");
    change(&mut state);
    row.state = Some(serde_json::to_string(&state).expect("its JSON"));
}

#[tokio::test(start_paused = true)]
async fn r9258003_the_last_person_leaving_during_the_game_closes_the_lobby_and_the_game_plays_on() {
    let (h, code) = custom(1, 8, "fast").await;
    ok_act(&h.app, &h.people[0], &code, "leave", Value::Null).await;
    let gone = async || in_lobby(&h.app, &h.people[0], &code, "ready", json!({ "ready": true })).await.0;
    assert_eq!(gone().await, 404);
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(h.id.clone())), "they play on");
    let me = h.seat(0).await;
    h.play(&me, 0, over).await;
    h.wait_until(over).await;
    settle().await;
    assert_placed_of(8, &h.state(), &h.row().await);
    assert_eq!(gone().await, 404, "the end opens nothing again");
    assert!(fake_lock(&h.app).await.tables.battlegrounds.lobbies.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r9258003_a_voided_game_reopens_its_lobby() {
    let (h, code) = custom(1, 2, "normal").await;
    registry(&h.app).stop_all().await;
    tamper(&h, |state| state.seats[1].bot = Some(99)).await;
    tokio::time::sleep(ms(BG_RESUME_AFTER_MS + 1)).await;
    let social = h.served.connect(SOCIAL_PATH, &h.people[0].token).await;
    sweep(&h.app).await.expect("a sweep");
    assert!(h.row().await.voided);
    let nudge = json!({ "type": "battlegroundsLobby", "code": code });
    assert!(social.wait_for(0, PROMPTLY, |frame| *frame == nudge).await.is_some());
    assert_returned(&h, &code).await;
    started(&h.app, &h.people, &code).await;
}

#[tokio::test(start_paused = true)]
async fn r9258001_a_slow_game_keeps_its_pace_over_a_restart_and_is_not_swept_mid_shop() {
    let (h, _) = custom(1, 2, "slow").await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    let left = |clock: &Value| {
        clock["deadline"].as_i64().expect("a deadline") - clock["now"].as_i64().expect("a time")
    };
    let first = i64::from(bg_shop_seconds(1, BgPace::Slow)) * 1_000;
    assert_eq!(left(&me.of_type("clock").pop().expect("a clock")), first);

    // The longest shop there is: the last augment round's.
    let last = BG_AUGMENT_ROUNDS[BG_AUGMENT_ROUNDS.len() - 1];
    registry(&h.app).stop_all().await;
    tamper(&h, |state| state.round = last).await;
    let me = h.seat(0).await;
    let whole = i64::from(bg_shop_seconds(last, BgPace::Slow)) * 1_000;
    let clock = me.of_type("clock").pop().expect("a clock");
    assert!(whole - left(&clock) < 1_000, "{clock}");
    assert!(whole > i64::from(bg_shop_seconds(last, BgPace::Normal)) * 1_000);

    let other =
        test_app_with(TestAppOptions { db: Some(h.app.db.clone()), ..TestAppOptions::default() }).await;
    let version = h.row().await.version;
    tokio::time::sleep(ms(whole - 2_000)).await;
    sweep(&other).await.expect("a sweep");
    assert!(registry(&other).get(&h.id).is_none(), "its own server still plays it");
    assert_eq!((h.state().phase, h.row().await.version), (BgPhase::Shop, version));
}

#[tokio::test(start_paused = true)]
async fn r9258002_a_custom_bot_says_so_and_a_taken_over_seat_does_not() {
    let (h, _) = custom(2, 3, "fast").await;
    let (me, leaver) = (h.seat(0).await, h.seat(1).await);
    leaver.hang_up().await;
    h.play(&me, 0, |state| state.seats[1].bot.is_some()).await;
    settle().await;
    let shown = me.of_type("view").pop().expect("a view");
    let marks: Vec<&Value> =
        shown["view"]["seats"].as_array().expect("the seats").iter().map(|seat| &seat["bot"]).collect();
    assert_eq!(marks, [&Value::Null, &Value::Null, &json!(true)]);
}

/// Every table of the store before a custom game's Start and after its end, its own game and lobby and the presence any
/// request marks emptied.
async fn tables_around_a_custom_game() -> (FakeTables, FakeTables) {
    let app = empty_test_app().await;
    let people = vec![account(&app, 1, "Player").await, account(&app, 2, "Player").await];
    let code = filled(&app, &people, 3, "fast").await;
    let tables = async || {
        let mut tables = fake_lock(&app).await.tables.clone();
        let (games, lobbies) = Default::default();
        tables.battlegrounds = BgTables { games, lobbies, ..tables.battlegrounds };
        tables.social.presence = Default::default();
        tables
    };
    let before = tables().await;
    let id = started(&app, &people, &code).await;
    let (h, _) = played_out(Lobby { served: serve(&app), app: Arc::clone(&app), people, id }).await;
    assert_placed_of(3, &h.state(), &h.row().await);
    assert_returned(&h, &code).await;
    (before, tables().await)
}

#[tokio::test(start_paused = true)]
async fn r9258004_a_custom_game_moves_no_rating() {
    let (before, after) = tables_around_a_custom_game().await;
    assert_eq!(after.profiles, before.profiles);
    assert_eq!(after.season_ranks, before.season_ranks);
    assert_eq!(after.rated_games, before.rated_games);
}

#[tokio::test(start_paused = true)]
async fn r9258004_a_custom_game_pays_nothing() {
    let (before, after) = tables_around_a_custom_game().await;
    assert_eq!(after.economy, before.economy);
}

#[tokio::test(start_paused = true)]
async fn r9258004_a_custom_game_is_in_no_public_statistics() {
    let (before, after) = tables_around_a_custom_game().await;
    assert_eq!(after, before);
}

// With no account (R10421002, R10421003)

async fn says_hello(client: &WsClient, id: Option<&str>) {
    client.send_json(json!({ "type": "hello", "gameId": id })).await;
    let clock = client.wait_for(0, PROMPTLY, |frame| frame["type"] == "clock").await;
    assert!(clock.is_some(), "hello got no clock: {:?}", client.frames());
}

/// An unranked game of these guests, a pending account, one with an account and the ladder's bots.
async fn unranked_lobby(guests: u32) -> (Lobby, Vec<Guest>) {
    let env = ["BATTLEGROUNDS", "LADDER_BOTS", "GUEST_PLAY"];
    let env = env.map(|name| (name.to_string(), "on".to_string())).to_vec();
    let app = test_app_with(TestAppOptions { env, skip_fixtures: true, ..TestAppOptions::default() }).await;
    let people = vec![account(&app, 1, "Player").await, seeded(&app, 2, "Pat", "pending").await];
    agrees(&app, &people[1].id).await;
    let mut visitors = Vec::new();
    for n in 1..=guests {
        visitors.push(guest(&app, n).await);
    }
    ladder_bots(&app, None).await;
    let owners = people.iter().map(|who| &who.id).chain(visitors.iter().map(|guest| &guest.id));
    for id in owners {
        waits_past_the_fallback(&app, id, false).await;
    }
    (Lobby { served: serve(&app), app, people, id: String::new() }, visitors)
}

/// What a game may not touch: every table but the game's own, its tickets, the places its visitors hold and who
/// is about.
async fn untouched(app: &App) -> FakeTables {
    let mut tables = fake_lock(app).await.tables.clone();
    let (games, tickets) = Default::default();
    tables.battlegrounds = BgTables { games, tickets, ..tables.battlegrounds };
    tables.guest_places = Default::default();
    tables.social.presence = Default::default();
    tables
}

#[tokio::test(start_paused = true)]
async fn r10421002_device_accounts_people_and_bots_play_to_their_places_and_nothing_moves() {
    let (mut h, guests) = unranked_lobby(2).await;
    let before = untouched(&h.app).await;
    queue::sweep(&h.app).await.expect("a sweep");
    h.id = fake_lock(&h.app).await.tables.battlegrounds.games.first().expect("a game").id.clone();
    let row = h.row().await;
    assert_eq!(row.seats.iter().filter(|seat| seat.bot_profile_id.is_some()).count(), BG_SEATS_MAX - 4);

    let mut clients = Vec::new();
    for (at, who) in h.people.iter().enumerate() {
        clients.push((row.seat_of(&who.id).expect("a seat"), h.seat(at).await));
    }
    for guest in &guests {
        let client = guest_connects(&h.served, PATH, &guest.key).await;
        says_hello(&client, Some(&h.id)).await;
        clients.push((row.seat_of(&guest.id).expect("a seat"), client));
    }
    let [a, b, c, d] = [0, 1, 2, 3].map(|at| h.play(&clients[at].1, clients[at].0, over));
    tokio::join!(a, b, c, d);
    h.wait_until(over).await;
    settle().await;

    let row = h.row().await;
    assert_placed(&h.state(), &row);
    assert!(!row.ranked && row.seats.iter().all(|seat| seat.rated.is_none()));
    assert_eq!(
        untouched(&h.app).await,
        before,
        "no rating, rank, history, total or wallet, a bot's included"
    );
    let mut names = BTreeSet::new();
    clients[2].1.frames().iter().for_each(|frame| keys(frame, &mut names));
    assert!(!names.contains("bot") && !names.contains("ranked"), "a guest is told of no bot: {names:?}");
    for guest in &guests {
        assert_eq!(h.app.seats.of(&guest.id), None, "and is free");
    }
}

#[tokio::test(start_paused = true)]
async fn r10421003_the_battlegrounds_socket_takes_a_device_key() {
    let (mut h, guests) = unranked_lobby(2).await;
    queue::sweep(&h.app).await.expect("a sweep");
    h.id = fake_lock(&h.app).await.tables.battlegrounds.games.first().expect("a game").id.clone();
    says_hello(&guest_connects(&h.served, PATH, &guests[0].key).await, None).await;
    // A pending person plays by the session they have.
    says_hello(&h.served.connect(PATH, &h.people[1].token).await, Some(&h.id)).await;

    let refused = async |served: &Served, key: &str, code: u16| {
        let client = guest_connects(served, PATH, key).await;
        client.send_json(json!({ "type": "hello" })).await;
        assert_eq!(client.wait_closed(PROMPTLY).await, Some(code), "{key}: {:?}", client.frames());
    };
    let idle = guest(&h.app, 3).await;
    refused(&h.served, &idle.key, WS_CLOSE.not_found).await;
    refused(&h.served, "jkd_nobody", WS_CLOSE.unauthorized).await;
    // A good session beside a bad key seats nobody.
    let beside = [WS_SUBPROTOCOL, &bearer_protocol(&h.people[0].token), &device_offer("jkd_nobody")];
    let (client, _) = h.served.connect_offering(PATH, &beside).await;
    assert_eq!(client.wait_closed(PROMPTLY).await, Some(WS_CLOSE.unauthorized));
    q!(h.app, profiles_set_status(&guests[1].id, ProfileStatus::Banned));
    refused(&h.served, &guests[1].key, WS_CLOSE.forbidden).await;

    let off = empty_test_app().await;
    assert!(!off.env.guest_play);
    let shut = guest(&off, 1).await;
    refused(&serve(&off), &shut.key, WS_CLOSE.unauthorized).await;
}

// Watching once out (R9939000)

/// Health enough to outlast a test, and the most a fight takes.
const STURDY: i32 = 99;

/// A game of `count` people and bots in round 2 or later whose first seat has just died in a fight, having sent nothing
/// since round 1's shop; the others play on, their Health enough for the whole test.
pub(super) async fn first_dies(count: u32) -> (Lobby, Vec<WsClient>) {
    first_out(lobby(count).await).await
}

async fn first_out(h: Lobby) -> (Lobby, Vec<WsClient>) {
    let shop = in_phase(1, BgPhase::Shop);
    let people = 0..h.people.len();
    for seat in people.clone() {
        let client = h.seat(seat).await;
        h.play(&client, seat, |state| shop(state) || state.seats[seat].hero.is_some()).await;
    }
    h.wait_until(&shop).await;
    registry(&h.app).stop_all().await;
    tamper(&h, |state| {
        for own in &mut state.seats {
            own.health = STURDY;
        }
        (state.seats[0].health, state.seats[0].armor) = (1, 0);
    })
    .await;
    let mut clients = Vec::new();
    for seat in people {
        clients.push(h.seat(seat).await);
    }
    while h.state().seats[0].place.is_none() {
        others_play(&h, &clients, 500).await;
    }
    shown(&h).await;
    let state = h.state();
    assert!(!over(&state), "round {}", state.round);
    (h, clients)
}

/// `first_dies` in a shop its bots are done with, which only the living people hold open, on a whole clock: bots left
/// to finish by themselves can use up more of it than a test has, and the lobby then moves on by itself. The restart
/// starts the clock again (R9256002).
pub(super) async fn held_shop(count: u32) -> (Lobby, Vec<WsClient>) {
    let (h, _) = first_dies(count).await;
    h.wait_until(|state| state.phase == BgPhase::Shop).await;
    registry(&h.app).stop_all().await;
    tamper(&h, |state| {
        assert_eq!(state.phase, BgPhase::Shop);
        for own in state.seats.iter_mut().filter(|own| own.bot.is_some() && own.alive()) {
            own.ready = true;
        }
    })
    .await;
    let mut clients = Vec::new();
    for seat in 0..count as usize {
        clients.push(h.seat(seat).await);
    }
    shown(&h).await;
    let state = h.state();
    let whole = ms(bg_shop_seconds(state.round, state.pace) * 1_000);
    let left = ms(shop_ends(&clients[1]) - now_ms());
    // On the paused clock, whatever the machine's speed: `seat` waits PROMPTLY at most.
    assert!(left + PROMPTLY * count >= whole, "{left:?} of {whole:?} left");
    (h, clients)
}

/// When the phase ends by its clock, as the client was last told.
fn shop_ends(client: &WsClient) -> i64 {
    client.of_type("clock").pop().expect("a clock")["deadline"].as_i64().expect("a deadline")
}

/// Everyone but the first seat plays for `ms`.
async fn others_play(h: &Lobby, clients: &[WsClient], ms: i64) {
    let until = now_ms() + ms;
    for (seat, client) in clients.iter().enumerate().skip(1) {
        h.play(client, seat, |_| now_ms() >= until).await;
    }
    tokio::time::sleep(PERSON_WAITS).await;
}

/// Everything the lobby has to say has reached its sockets.
pub(super) async fn shown(h: &Lobby) {
    settle().await;
    h.actor().idle().await;
    settle().await;
}

/// The living seat the last `watch` frame shows, held to that seat's own view.
fn watched(h: &Lobby, client: &WsClient) -> usize {
    let last = client.of_type("watch").pop().expect("a watched view");
    let seat = usize::try_from(last["view"]["seat"].as_u64().expect("a seat")).expect("a small one");
    let state = h.state();
    assert!(state.seats[seat].alive(), "seat {seat} is out");
    assert_eq!(last["view"], json!(bg_view(&state, content(), seat)));
    seat
}

pub(super) fn turn(way: &str) -> Value {
    json!({ "type": "watch", "turn": way })
}

#[tokio::test(start_paused = true)]
async fn r9939000_a_placed_player_watches_a_living_one_unasked() {
    let (h, clients) = first_dies(2).await;
    let me = &clients[0];
    assert_eq!(watched(&h, me), 1, "the next seat");
    let sent: Vec<Value> = me.frames();
    let first = sent.iter().position(|frame| frame["type"] == "watch").expect("a watched view");
    assert!(sent[..first].iter().any(|frame| !frame["view"]["seats"][0]["place"].is_null()), "out before it");

    // Each later move of theirs, and their fight. From a new shop: in this one they may have only Ready left.
    let next = h.state().round + 1;
    h.play(&clients[1], 1, in_phase(next, BgPhase::Shop)).await;
    shown(&h).await;
    let from = me.received();
    h.play(&clients[1], 1, |state| state.phase == BgPhase::Combat).await;
    shown(&h).await;
    assert_eq!(watched(&h, me), 1);
    assert!(me.of_type_since(from, "watch").len() > 2, "{:?}", me.of_type_since(from, "watch").len());
    let fights = me.of_type_since(from, "watchFight");
    assert_eq!(fights.len(), 1, "once");
    assert_eq!(fights[0]["fight"], json!(BgFightView::of(&h.state(), 1)));

    me.send_json(turn("next")).await;
    shown(&h).await;
    assert_eq!(watched(&h, me), 2);
    assert_eq!(
        me.of_type("watchFight").pop().expect("a fight")["fight"],
        json!(BgFightView::of(&h.state(), 2))
    );
}

#[tokio::test(start_paused = true)]
async fn r9939000_a_spectator_goes_round_every_living_player() {
    let (h, clients) = first_dies(3).await;
    let me = &clients[0];
    assert_eq!(answer_to(&clients[2], act("leave", BgAction::Concede)).await["type"], "ack");
    let mut last = watched(&h, me);
    for way in ["next", "previous"] {
        let before = h.state();
        let living: BTreeSet<usize> = (0..BG_SEATS_MAX).filter(|seat| before.seats[*seat].alive()).collect();
        let start = last;
        let mut seen = BTreeSet::new();
        for _ in 0..living.len() {
            me.send_json(turn(way)).await;
            shown(&h).await;
            last = watched(&h, me);
            assert!(seen.insert(last), "seat {last} twice");
        }
        assert_eq!((seen, last), (living, start), "{way}");
        tokio::time::sleep(ms(FLOOD_WINDOW_MS)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn r9939000_the_view_moves_on_when_the_watched_player_dies() {
    let (h, clients) = first_dies(3).await;
    let me = &clients[0];
    assert_eq!(watched(&h, me), 1);
    assert_eq!(answer_to(&clients[1], act("leave", BgAction::Concede)).await["type"], "ack");
    shown(&h).await;
    assert_eq!(watched(&h, me), 2);

    // The last person out ends the game, whose places are the spectator's own view.
    assert_eq!(answer_to(&clients[2], act("leave", BgAction::Concede)).await["type"], "ack");
    h.wait_until(over).await;
    shown(&h).await;
    let frames = me.frames();
    let end = frames.iter().rposition(|frame| frame["view"]["phase"] == "over").expect("the end");
    assert_eq!((&frames[end]["type"], &frames[end]["view"]["seat"]), (&json!("view"), &json!(0)));
    assert!(frames[end..].iter().all(|frame| frame["type"] != "watch"));
    assert!(frames.iter().all(|frame| frame["type"] != "watch" || frame["view"]["phase"] != "over"));
}

#[tokio::test(start_paused = true)]
async fn r9939000_a_spectator_can_do_nothing_to_the_game() {
    let (h, clients) = held_shop(2).await;
    let me = &clients[0];
    let before = h.state();
    let uid = before.seats[1].shop.units[0].uid;
    let (round, id) = (before.round, "bg-hero-gary".to_string());
    let actions = [
        BgAction::PickHero { id: id.clone() },
        BgAction::Buy { uid },
        BgAction::Play { uid, lane: Some(1), target: None },
        BgAction::Sell { uid },
        BgAction::Move { uid, lane: 1 },
        BgAction::Refresh { round },
        BgAction::Freeze { on: true },
        BgAction::TierUp { tier: 2 },
        BgAction::HeroPower { round, target: None },
        BgAction::PickAugment { id: id.clone() },
        BgAction::SwapAugment { id },
        BgAction::PickFind { uid },
        ready(&before),
        BgAction::Concede,
    ];
    for action in actions {
        let answer = answer_to(me, act("", action.clone())).await;
        assert_eq!(
            (&answer["type"], &answer["code"]),
            (&json!("error"), &json!("illegal_action")),
            "{answer}"
        );
        assert_eq!(*h.state(), *before, "{action:?}");
        tokio::time::sleep(PERSON_PACE).await;
    }

    // Nor does watching step it, or a living player get to.
    me.send_json(turn("next")).await;
    let from = clients[1].received();
    clients[1].send_json(turn("next")).await;
    let refused = clients[1].wait_for(from, PROMPTLY, |frame| frame["code"] == "illegal_action").await;
    assert!(refused.is_some(), "{:?}", clients[1].frames());
    assert_eq!(*h.state(), *before);
    assert!(now_ms() < shop_ends(&clients[1]), "the shop outlasts every message");
}

#[tokio::test(start_paused = true)]
async fn r9939000_a_spectator_is_sent_the_watched_seats_view_and_no_more() {
    let (h, clients) = first_dies(2).await;
    let me = &clients[0];
    let seed = h.state().seed.clone();
    let mut compared = 0;
    loop {
        others_play(&h, &clients, 2_000).await;
        shown(&h).await;
        if over(&h.state()) || compared == 40 {
            break;
        }
        compared += 1;
        // Held to `bg_view` there; its own view is still its own.
        let seat = watched(&h, me);
        assert_eq!(bg_watched(&h.state(), 0, Some(seat), None), Some(seat));
        let own = me.of_type("view").pop().expect("a view");
        assert_eq!(own["view"], json!(bg_view(&h.state(), content(), 0)));
        me.send_json(turn("next")).await;
        shown(&h).await;
    }
    assert!(compared > 5, "{compared} views compared");
    for frame in me.frames() {
        let mut names = BTreeSet::new();
        keys(&frame, &mut names);
        for secret in ["bot", "bots", "strength", "salt", "steps", "pool", "refused", "profileId"] {
            assert!(!names.contains(secret), "{secret}: {frame}");
        }
        assert!(!frame.to_string().contains(&seed));
    }
    let new = |client: &WsClient| client.of_type("watch").len() + client.of_type("watchFight").len();
    assert!(new(me) > compared);
    // A living player gets what they always did: nothing new before a view with their own place.
    for (seat, client) in clients.iter().enumerate() {
        let frames = client.frames();
        let out = frames
            .iter()
            .position(|frame| frame["type"] == "view" && !frame["view"]["seats"][seat]["place"].is_null());
        let living = &frames[..out.unwrap_or(frames.len())];
        assert!(living.iter().all(|frame| !frame["type"].as_str().unwrap_or_default().starts_with("watch")));
    }
}

#[tokio::test(start_paused = true)]
async fn r9939000_a_spectator_who_leaves_disturbs_nothing() {
    let (h, clients) = first_dies(2).await;
    let (state, deadline) = (h.state(), clients[1].of_type("clock").pop());
    clients[0].hang_up().await;
    h.actor().idle().await;
    assert_eq!(h.state().steps, state.steps);
    assert_eq!(clients[1].of_type("clock").pop(), deadline);
    assert_eq!(h.app.seats.of(&h.people[0].id), None);

    let mine = vec![Player::Person { profile_id: h.people[0].id.clone(), name: "Player".to_string() }];
    let next = start_game(&h.app, [mine, seats_of(&[]).split_off(1)].concat(), busy).await;
    assert_ne!(next.expect("another game"), h.id);
    assert_eq!(answer_to(&clients[1], act("leave", BgAction::Concede)).await["type"], "ack");
    h.wait_until(over).await;
    settle().await;
    assert_placed(&h.state(), &h.row().await);
}

#[tokio::test(start_paused = true)]
async fn r9939000_a_reconnect_gets_the_watched_seat_again() {
    let (h, clients) = first_dies(2).await;
    clients[0].send_json(turn("previous")).await;
    shown(&h).await;
    let seat = watched(&h, &clients[0]);
    assert_eq!(seat, BG_SEATS_MAX - 1);
    h.play(&clients[1], 1, |state| state.phase == BgPhase::Combat).await;
    let back = h.seat(0).await;
    let kinds: Vec<Value> = back.frames().iter().map(|frame| frame["type"].clone()).collect();
    assert_eq!(kinds, ["loadouts", "view", "watch", "watchFight", "clock"]);
    assert_eq!(watched(&h, &back), seat);
}
