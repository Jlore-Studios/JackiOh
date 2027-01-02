//! Ranked Battlegrounds (SPEC §18.13, #9257): the queue (R9257000), the ladder bots' own games (R9257002), the
//! leaderboard (R9257003) and the season's reset (R9257004), on the paused clock and the fake store. What a
//! game's end rates is `tests/actor/battlegrounds.rs`'s.

use std::collections::BTreeSet;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::OwnedMutexGuard;
use tokio::task::JoinHandle;

use jackioh_run::battlegrounds::{BgFinish, BgStatKind};
use jackioh_run::config::BG_SEATS_MAX;
use jackioh_server::api::e2e::seed_e2e_fixtures;
use jackioh_server::api::queue::{fallback_seconds, run_matchmaker, try_pair};
use jackioh_server::api::ranked::{SeasonDeps, open_season_in_tx};
use jackioh_server::app::{App, all_started, now_ms};
use jackioh_server::battlegrounds::queue::sweep;
use jackioh_server::battlegrounds::ranked_store::{BgRatingRow, BgTicketRow};
use jackioh_server::battlegrounds::registry::registry;
use jackioh_server::battlegrounds::stats_store::BgHistoryRow;
use jackioh_server::battlegrounds::store::BgGameRow;
use jackioh_server::battlegrounds::{Player, careers, start_game};
use jackioh_server::config::{
    BG_BOARD_PAGE, BG_LIVE_GAMES_MAX, BOT_FALLBACK_MAX_SECONDS, BOT_VS_BOT_MIN_GAP_SECONDS,
    LEADERBOARD_CACHE_TTL_SECONDS, MATCHMAKER_SWEEP_INTERVAL_SECONDS, MS_PER_SECOND, QUEUE_JOIN_WAIT_MS,
    QUEUE_TICKET_STALE_MS, RANK_PLACEMENT_GAMES, RATING_DEVIATION_START, RATING_START, SEASON_RESET_STRENGTH,
};
use jackioh_server::db::fake::{CallOutcome, FakeData, FakeTables};
use jackioh_server::db::store::{NewBot, ProfileStatus, StoreError};
use jackioh_server::seats::Seat;
use jackioh_shared::config::BG_BOT_REST_SECONDS;
use jackioh_shared::ranked::battlegrounds_stats::{BgCardTotal, BgTally};
use jackioh_shared::ranked::glicko2::START_GLICKO;

use super::battlegrounds_lobbies::{all_ready, filled, live_game, started};
use crate::support::deps::{TestAppOptions, call, test_app_with};
use crate::support::store::{
    Account, account, advance, fail_on, fake, fake_lock, from, hold_after, q, record_calls, sleep_settled,
    slow_store, stop_failing, uuid,
};

const QUEUE: &str = "/api/battlegrounds/queue";
const BOARD: &str = "/api/battlegrounds/leaderboard";
const GAMES: &str = "/api/battlegrounds/games";
const ME: &str = "/api/auth/me";
/// The bots' ids are apart from the accounts'.
const FIRST_BOT: u32 = 1_000;

pub(super) async fn app_with(env: &[(&str, &str)]) -> Arc<App> {
    let env = env.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
    test_app_with(TestAppOptions { env, skip_fixtures: true, e2e: false, ..TestAppOptions::default() }).await
}

async fn open_app() -> Arc<App> {
    app_with(&[("BATTLEGROUNDS", "on"), ("LADDER_BOTS", "on")]).await
}

pub(super) async fn people(app: &Arc<App>, count: u32) -> Vec<Account> {
    people_from(app, 1, count).await
}

async fn people_from(app: &Arc<App>, first: u32, count: u32) -> Vec<Account> {
    let mut people = Vec::new();
    for n in first..first + count {
        people.push(account(app, n, "Player").await);
    }
    people
}

/// A ladder bot on duty all day, a player's name on its account.
async fn bot(app: &App, n: u32, strength: usize) -> String {
    let id = uuid(FIRST_BOT + n);
    let new: NewBot = from(json!({
        "profileId": id, "strength": strength, "speed": 1.0, "persona": "balanced", "activeFromHour": 0,
        "activeHours": 24, "decks": [], "decksCatalogVersion": null, "createdAt": now_ms(), "seedRating": 1000.0,
    }));
    q!(app, bots_create(&new));
    let mut data = fake_lock(app).await;
    let profile = data.tables.profiles.iter_mut().find(|profile| profile.id == id).expect("its profile");
    (profile.username_base, profile.username_tag) = (format!("Name{n}"), None);
    id
}

pub(super) async fn bots(app: &App, count: u32) -> Vec<String> {
    let mut ids = Vec::new();
    for n in 1..=count {
        ids.push(bot(app, n, usize::try_from(n).expect("a count") % 5).await);
    }
    ids
}

pub(super) async fn rate(app: &App, id: &str, rating: f64, games: i32) {
    let row = BgRatingRow {
        glicko: jackioh_shared::ranked::glicko2::Glicko { rating, ..START_GLICKO },
        games,
        ..BgRatingRow::start(id)
    };
    let mut data = fake_lock(app).await;
    let ratings = &mut data.tables.battlegrounds.ratings;
    ratings.retain(|held| held.profile_id != id);
    ratings.push(row);
}

async fn rating_of(app: &App, id: &str) -> BgRatingRow {
    q!(app, battlegrounds_ratings_of(&[id.to_string()])).pop().expect("a rating")
}

/// A ticket whose owner was heard from just now.
async fn ticket(app: &App, id: &str, rating: f64, waited_ms: i64) -> BgTicketRow {
    app.queue_presence.touch(id, now_ms());
    let row = BgTicketRow {
        id: format!("ticket-{id}"),
        profile_id: id.to_string(),
        rating,
        enqueued_at: now_ms() - waited_ms,
        ranked: true,
    };
    assert!(q!(app, battlegrounds_ticket_insert(&row)));
    row
}

pub(super) async fn waiting(app: &App) -> Vec<String> {
    q!(app, battlegrounds_tickets()).into_iter().map(|ticket| ticket.profile_id).collect()
}

pub(super) async fn games(app: &App) -> Vec<BgGameRow> {
    fake_lock(app).await.tables.battlegrounds.games.clone()
}

async fn ask(app: &Arc<App>, method: &str, path: &str, who: &Account) -> (u16, Value) {
    let (status, _, body) = call(app, method, path, Some(&who.token), json!({})).await;
    (status, body)
}

async fn me(app: &Arc<App>, who: &Account) -> Value {
    call(app, "GET", ME, Some(&who.token), Value::Null).await.2
}

pub(super) const PAST_FALLBACK: i64 = (BOT_FALLBACK_MAX_SECONDS + 1) * 1_000;

#[tokio::test(start_paused = true)]
async fn r9257000_eight_people_start_one_lobby() {
    let app = open_app().await;
    let people = people(&app, 9).await;
    for who in &people[..7] {
        assert_eq!(ask(&app, "POST", QUEUE, who).await, (200, json!({ "matched": false, "gameId": null })));
        assert_eq!(me(&app, who).await["battlegroundsQueued"], json!(true));
    }
    let (status, again) = ask(&app, "POST", QUEUE, &people[0]).await;
    assert_eq!((status, &again["error"]["code"]), (409, &json!("already_queued")), "{again}");

    let (status, body) = ask(&app, "POST", QUEUE, &people[7]).await;
    assert_eq!((status, &body["matched"]), (200, &json!(true)), "{body}");
    let games = games(&app).await;
    assert_eq!(games.len(), 1);
    assert_eq!(body["gameId"], json!(games[0].id));
    assert!(games[0].ranked && games[0].seats.iter().all(|seat| !seat.bot), "{:?}", games[0]);
    for who in &people[..8] {
        let me = me(&app, who).await;
        assert_eq!(me["currentBattlegroundsGameId"], json!(games[0].id));
        assert_eq!(me["battlegroundsQueued"], json!(false));
        assert_eq!(app.seats.of(&who.id), Some(Seat::Battlegrounds(games[0].id.clone())));
    }
    assert!(waiting(&app).await.is_empty());

    let (status, body) = ask(&app, "POST", QUEUE, &people[0]).await;
    assert_eq!((status, &body["error"]["code"]), (409, &json!("already_in_match")), "{body}");
    assert_eq!(ask(&app, "POST", QUEUE, &people[8]).await.0, 200);
    assert_eq!(ask(&app, "DELETE", QUEUE, &people[8]).await, (200, json!({ "cancelled": true })));
    assert_eq!(ask(&app, "DELETE", QUEUE, &people[8]).await, (200, json!({ "cancelled": false })));
}

#[tokio::test(start_paused = true)]
async fn r9257000_the_window_widens_with_the_wait() {
    let app = open_app().await;
    let people = people(&app, 8).await;
    for who in &people[..7] {
        ticket(&app, &who.id, 1000.0, 10_000).await;
    }
    ticket(&app, &people[7].id, 1200.0, 0).await;
    sweep(&app).await.expect("a sweep");
    assert!(games(&app).await.is_empty(), "200 apart, and the newest reaches 100");
    // Its own window has to reach them too.
    {
        let mut data = fake_lock(&app).await;
        data.tables.battlegrounds.tickets.iter_mut().for_each(|ticket| ticket.enqueued_at -= 20_000);
    }
    sweep(&app).await.expect("a sweep");
    assert_eq!(games(&app).await.len(), 1, "no bot is needed, nor is there one");
}

#[tokio::test(start_paused = true)]
async fn r9257000_one_person_starts_with_seven_bots_after_the_fallback_time() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let bots = bots(&app, 12).await;
    let held = ticket(&app, &who.id, 1000.0, 0).await;
    let wait = fallback_seconds(&held.id) * 1_000;
    let set_waited = async |ms: i64| {
        fake_lock(&app).await.tables.battlegrounds.tickets[0].enqueued_at = now_ms() - ms;
    };
    set_waited(wait - 1).await;
    sweep(&app).await.expect("a sweep");
    assert!(games(&app).await.is_empty(), "not yet");

    set_waited(wait).await;
    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a game");
    let seated: BTreeSet<&str> =
        game.seats.iter().filter_map(|seat| seat.bot_profile_id.as_deref()).collect();
    assert_eq!(seated.len(), 7, "seven of the ladder's bots: {:?}", game.seats);
    assert!(game.ranked && seated.iter().all(|id| bots.iter().any(|bot| bot == id)));
    assert_eq!(game.seats.iter().filter(|seat| seat.profile_id.as_deref() == Some(&who.id)).count(), 1);
    let state = registry(&app).get(&game.id).expect("its actor").state();
    for (seat, row) in state.seats.iter().zip(&game.seats) {
        let Some(id) = &row.bot_profile_id else { continue };
        let n = bots.iter().position(|bot| bot == id).expect("a ladder bot") + 1;
        assert_eq!((seat.name.as_str(), seat.bot), (format!("Name{n}").as_str(), Some(n % 5 + 1)));
        assert_eq!(app.seats.of(id), Some(Seat::Battlegrounds(game.id.clone())), "a bot holds its seat too");
    }

    // The ledger's reconcile finds the bots' seats recorded, and a restart does.
    jackioh_server::seats::reconcile(&app).await;
    assert_eq!(app.seats.of(seated.first().expect("a bot")), Some(Seat::Battlegrounds(game.id.clone())));
}

/// One sweep's lobbies share one read of its bots' names, a ranked lobby's and an unranked one's alike.
#[tokio::test(start_paused = true)]
async fn r9257000_a_sweep_reads_its_bots_names_once() {
    let app = app_with(&[("BATTLEGROUNDS", "on"), ("LADDER_BOTS", "on"), ("GUEST_PLAY", "on")]).await;
    let people = people(&app, 3).await;
    let bots = bots(&app, 21).await;
    // Too far apart to share a lobby, so each is filled by its own.
    ticket(&app, &people[0].id, 1000.0, PAST_FALLBACK).await;
    ticket(&app, &people[1].id, 3000.0, PAST_FALLBACK).await;
    app.queue_presence.touch(&people[2].id, now_ms());
    let unranked = BgTicketRow {
        id: "ticket-unranked".to_string(),
        profile_id: people[2].id.clone(),
        rating: 1000.0,
        enqueued_at: now_ms() - PAST_FALLBACK,
        ranked: false,
    };
    assert!(q!(app, battlegrounds_ticket_insert(&unranked)));

    fake_lock(&app).await.profile_reads.clear();
    sweep(&app).await.expect("a sweep");
    let reads = std::mem::take(&mut fake_lock(&app).await.profile_reads);

    let games = games(&app).await;
    assert_eq!(games.len(), 3);
    let mut seated = BTreeSet::new();
    for game in &games {
        let state = registry(&app).get(&game.id).expect("its actor").state();
        assert_eq!(game.seats.iter().filter(|seat| seat.bot).count(), 7, "{:?}", game.seats);
        for (seat, row) in state.seats.iter().zip(&game.seats) {
            let Some(id) = &row.bot_profile_id else { continue };
            let n = bots.iter().position(|bot| bot == id).expect("a ladder bot") + 1;
            assert_eq!(seat.name, format!("Name{n}"));
            assert!(seated.insert(id.clone()), "{id} sits in two games");
        }
    }
    let of_bots: Vec<&Vec<String>> =
        reads.iter().filter(|read| read.iter().any(|id| bots.contains(id))).collect();
    assert_eq!(of_bots.len(), 1, "{reads:?}");
    assert!(seated.iter().all(|id| of_bots[0].contains(id)), "{reads:?}");
}

#[tokio::test(start_paused = true)]
async fn r9257000_a_fill_reads_its_bots_names_in_the_idle_bots_transaction() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let bots = bots(&app, 7).await;
    ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;

    fake_lock(&app).await.take_counts();
    sweep(&app).await.expect("a sweep");
    let (calls, begins) = fake_lock(&app).await.take_counts();
    // The queue's read, the idle bots' with their names, and the start's two.
    assert_eq!(begins, 4, "{calls:?}");
    assert_eq!(calls.get("profiles.getMany"), Some(&2), "the queue's people, then the bots: {calls:?}");

    let game = games(&app).await.pop().expect("a game");
    let state = registry(&app).get(&game.id).expect("its actor").state();
    let mut named = 0;
    for (seat, row) in state.seats.iter().zip(&game.seats) {
        let Some(id) = &row.bot_profile_id else { continue };
        let n = bots.iter().position(|bot| bot == id).expect("a ladder bot") + 1;
        assert_eq!(seat.name, format!("Name{n}"));
        named += 1;
    }
    assert_eq!(named, 7);
}

#[tokio::test(start_paused = true)]
async fn r9257000_a_sweep_that_seats_no_bots_reads_no_names() {
    // Too few bots for a due ticket, and a ticket not yet due.
    for (waited, count, transactions) in [(PAST_FALLBACK, 6, 2), (0, 7, 1)] {
        let app = open_app().await;
        let who = &people(&app, 1).await[0];
        bots(&app, count).await;
        ticket(&app, &who.id, 1000.0, waited).await;

        fake_lock(&app).await.take_counts();
        sweep(&app).await.expect("a sweep");
        let (calls, begins) = fake_lock(&app).await.take_counts();
        assert_eq!(begins, transactions, "{calls:?}");
        assert_eq!(calls.get("profiles.getMany"), Some(&1), "the queue's people alone: {calls:?}");
        assert!(games(&app).await.is_empty());
    }

    // A career game reads the idle bots and shows no name.
    let app = open_app().await;
    bots(&app, 8).await;
    fake_lock(&app).await.take_counts();
    assert!(careers::play(&app, now_ms()).await.expect("a game"));
    let (calls, _) = fake_lock(&app).await.take_counts();
    assert_eq!(calls.get("profiles.getMany"), None, "{calls:?}");
}

/// The first lobby asks for more bots than are idle, so the names are read for a later one.
#[tokio::test(start_paused = true)]
async fn r9257000_a_later_lobby_of_the_pass_still_names_its_bots() {
    let app = open_app().await;
    let people = people(&app, 5).await;
    let bots = bots(&app, 4).await;
    ticket(&app, &people[0].id, 1000.0, PAST_FALLBACK + 1_000).await;
    for who in &people[1..] {
        ticket(&app, &who.id, 3000.0, PAST_FALLBACK).await;
    }
    sweep(&app).await.expect("a sweep");

    let games = games(&app).await;
    assert_eq!(games.len(), 1);
    let state = registry(&app).get(&games[0].id).expect("its actor").state();
    let mut named = 0;
    for (seat, row) in state.seats.iter().zip(&games[0].seats) {
        let Some(id) = &row.bot_profile_id else { continue };
        let n = bots.iter().position(|bot| bot == id).expect("a ladder bot") + 1;
        assert_eq!(seat.name, format!("Name{n}"));
        named += 1;
    }
    assert_eq!(named, 4);
    assert_eq!(waiting(&app).await, std::slice::from_ref(&people[0].id));
}

#[tokio::test(start_paused = true)]
async fn r9257000_a_bot_whose_profile_is_gone_is_seated_with_an_empty_name() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let bots = bots(&app, 7).await;
    ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;
    // Gone between the read of the idle bots, whose last call this is, and the read of their names.
    let gone = bots[0].clone();
    fake_lock(&app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
        if method == "battlegrounds.ratingsOf" {
            tables.profiles.retain(|profile| profile.id != gone);
        }
        CallOutcome::Proceed
    }));
    sweep(&app).await.expect("a sweep");
    fake_lock(&app).await.before_call = None;

    let game = games(&app).await.pop().expect("a game");
    let state = registry(&app).get(&game.id).expect("its actor").state();
    let names: BTreeSet<(&str, String)> = state
        .seats
        .iter()
        .zip(&game.seats)
        .filter_map(|(seat, row)| Some((row.bot_profile_id.as_deref()?, seat.name.clone())))
        .collect();
    let expected: BTreeSet<(&str, String)> = bots
        .iter()
        .zip(1..)
        .map(|(id, n)| (id.as_str(), if n == 1 { String::new() } else { format!("Name{n}") }))
        .collect();
    assert_eq!(names, expected);
}

#[tokio::test(start_paused = true)]
async fn r9257000_no_bot_fills_a_lobby_while_ladder_bots_is_off_or_too_few_are_free() {
    let off = app_with(&[("BATTLEGROUNDS", "on")]).await;
    let few = open_app().await;
    for (app, count) in [(&off, 12), (&few, 6)] {
        let who = &people(app, 1).await[0];
        bots(app, count).await;
        ticket(app, &who.id, 1000.0, PAST_FALLBACK).await;
        sweep(app).await.expect("a sweep");
        assert!(games(app).await.is_empty());
        assert_eq!(waiting(app).await, std::slice::from_ref(&who.id), "it waits on");
    }
    let other = account(&few, 2, "Player").await;
    ticket(&few, &other.id, 1050.0, 0).await;
    sweep(&few).await.expect("a sweep");
    let game = games(&few).await.pop().expect("a game");
    assert_eq!(game.seats.iter().filter(|seat| seat.bot).count(), 6);
}

#[tokio::test(start_paused = true)]
async fn r9257000_bots_come_from_near_the_people() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let ids = bots(&app, 40).await;
    for (id, n) in ids.iter().zip(0..) {
        rate(&app, id, 600.0 + 20.0 * f64::from(n), 9).await;
    }
    ticket(&app, &who.id, 1400.0, PAST_FALLBACK).await;
    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a game");
    for id in game.seats.iter().filter_map(|seat| seat.bot_profile_id.as_ref()) {
        assert!(rating_of(&app, id).await.glicko.rating >= 1100.0, "one of the fourteen nearest");
    }
}

/// A view lists the seats in order: people first would mark every bot.
#[tokio::test(start_paused = true)]
async fn r9257000_people_are_not_always_seated_first() {
    let app = open_app().await;
    let people = people(&app, 12).await;
    bots(&app, 12 * 7).await;
    let mut seats = BTreeSet::new();
    for who in &people {
        ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;
        sweep(&app).await.expect("a sweep");
        let game = games(&app).await.pop().expect("a game");
        seats.insert(game.seat_of(&who.id).expect("their seat"));
    }
    assert_eq!(games(&app).await.len(), people.len());
    assert!(seats.len() > 2, "twelve games seated them at {seats:?}");
}

#[tokio::test(start_paused = true)]
async fn r9257000_one_ticket_across_both_queues() {
    let app = open_app().await;
    let people = people(&app, 2).await;
    let duel = json!({ "mode": "random" });
    let join_duel = async |who: &Account| {
        let (status, _, body) = call(&app, "POST", "/api/queue", Some(&who.token), duel.clone()).await;
        (status, body)
    };
    assert_eq!(join_duel(&people[0]).await.0, 200);
    let (status, body) = ask(&app, "POST", QUEUE, &people[0]).await;
    assert_eq!((status, &body["error"]["code"]), (409, &json!("already_queued")), "{body}");
    assert_eq!(ask(&app, "POST", QUEUE, &people[1]).await.0, 200);
    let (status, body) = join_duel(&people[1]).await;
    assert_eq!((status, &body["error"]["code"]), (409, &json!("already_queued")), "{body}");

    // A game started through another door ends both waits; the dev route's is one.
    let seats = vec![
        Player::Person { profile_id: people[0].id.clone(), name: "A".to_string() },
        Player::Person { profile_id: people[1].id.clone(), name: "B".to_string() },
    ];
    start_game(&app, seats, |taken| panic!("free: {taken:?}")).await.expect("a game");
    assert!(waiting(&app).await.is_empty());
    assert!(q!(app, tickets_list_open()).is_empty());
}

#[tokio::test(start_paused = true)]
async fn r9257000_a_join_of_each_queue_at_once_leaves_one_ticket() {
    let app = open_app().await;
    let who = people(&app, 1).await.remove(0);
    // The card join has read both queues and found neither ticket; its own is not written yet.
    let held = hold_after(&app, "battlegrounds.ticketOf", 1).await;
    let duel = {
        let (app, token) = (Arc::clone(&app), who.token.clone());
        let body = json!({ "mode": "random" });
        tokio::spawn(async move { call(&app, "POST", "/api/queue", Some(&token), body).await })
    };
    held.reached.notified().await;
    assert_eq!(ask(&app, "POST", QUEUE, &who).await.0, 200);
    held.go.notify_one();
    let (status, _, body) = duel.await.expect("the card join");
    let ticket = q!(app, battlegrounds_ticket_of(&who.id)).expect("the ticket that was first");
    assert_eq!(
        (status, &body["error"]["code"], &body["error"]["details"]["ticketId"]),
        (409, &json!("already_queued"), &json!(ticket.id)),
        "{body}"
    );
    assert!(q!(app, tickets_list_open()).is_empty());
    let standing = me(&app, &who).await;
    assert_eq!(
        (&standing["queued"], &standing["battlegroundsQueued"]),
        (&json!(false), &json!(true)),
        "{standing}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_card_ticket_whose_owner_is_seated_in_battlegrounds_since_is_never_paired() {
    let app = open_app().await;
    let people = people(&app, 2).await;
    // Seated first, so the start's own clear is past: the tickets are ones whose join read before it.
    let seats = people
        .iter()
        .map(|who| Player::Person { profile_id: who.id.clone(), name: "A".to_string() })
        .collect();
    let id = start_game(&app, seats, |taken| panic!("free: {taken:?}")).await.expect("a game");
    for who in &people {
        app.queue_presence.touch(&who.id, now_ms());
        let row = from(json!({
            "id": format!("card-{}", who.id), "profileId": who.id, "rating": 1000.0, "mode": "random", "deck": [],
            "trio": null, "catalogVersion": app.catalog.version, "enqueuedAt": now_ms(), "status": "open",
            "matchId": null,
        }));
        q!(app, tickets_insert(&row));
    }
    let report = try_pair(&app).await.expect("a sweep");
    assert_eq!(report.made, 0);
    assert_eq!(q!(app, tickets_list_open()).len(), 2);
    assert_eq!(app.seats.of(&people[0].id), Some(Seat::Battlegrounds(id)));
}

#[tokio::test(start_paused = true)]
async fn r9257000_a_custom_lobbys_start_takes_its_peoples_tickets() {
    let app = open_app().await;
    let people = people(&app, 3).await;
    for who in &people {
        assert_eq!(ask(&app, "POST", QUEUE, who).await.0, 200);
    }
    let code = filled(&app, &people[..2], 3, "slow").await;
    all_ready(&app, &people[..2], &code).await;
    let id = started(&app, &people[..2], &code).await;
    assert_eq!(waiting(&app).await, std::slice::from_ref(&people[2].id), "the one outside it waits on");
    let game = games(&app).await.pop().expect("its game");
    assert_eq!((&game.id, game.ranked), (&id, false), "it rates nobody");
}

/// R9258005's cap holds ranked starts too, and theirs wait it out.
#[tokio::test(start_paused = true)]
async fn r9257000_at_the_cap_on_live_games_tickets_wait_for_the_next_sweep() {
    let app = open_app().await;
    let people = people(&app, 9).await;
    let bots = bots(&app, 12).await;
    fake_lock(&app).await.tables.battlegrounds.games = (0..BG_LIVE_GAMES_MAX).map(live_game).collect();
    let live = usize::try_from(BG_LIVE_GAMES_MAX).expect("a count");
    // Eight who could start at once, and one far from them whose fallback time is past.
    let far = ticket(&app, &people[8].id, 3000.0, PAST_FALLBACK).await;
    for who in &people[..8] {
        assert_eq!(ask(&app, "POST", QUEUE, who).await, (200, json!({ "matched": false, "gameId": null })));
    }
    let queued = q!(app, battlegrounds_tickets());
    assert_eq!(queued.len(), 9, "nobody lost a ticket");
    assert_eq!(queued[0], far, "nor their wait");
    assert_eq!(games(&app).await.len(), live);
    for who in &people {
        assert_eq!(me(&app, who).await["battlegroundsQueued"], json!(true));
        assert!(app.seats.of(&who.id).is_none(), "a refused start holds no seat");
    }
    assert!(bots.iter().all(|id| app.seats.of(id).is_none()));

    for left in [vec![far.profile_id.clone()], Vec::new()] {
        fake_lock(&app).await.tables.battlegrounds.games.remove(0);
        sweep(&app).await.expect("a sweep");
        assert_eq!(waiting(&app).await, left);
        assert_eq!(games(&app).await.len(), live);
        sweep(&app).await.expect("a sweep");
    }
    let last = games(&app).await.pop().expect("a game");
    assert!(last.ranked && last.seat_of(&far.profile_id).is_some());
    assert_eq!(last.seats.iter().filter(|seat| seat.bot).count(), 7);
}

#[tokio::test(start_paused = true)]
async fn r9257000_two_sweeps_start_a_ticket_once() {
    let app = open_app().await;
    let people = people(&app, 8).await;
    for who in &people {
        ticket(&app, &who.id, 1000.0, 0).await;
    }
    let (one, two) = tokio::join!(sweep(&app), sweep(&app));
    one.and(two).expect("both sweeps");
    assert_eq!(games(&app).await.len(), 1);

    // R1523000: a server a newer one has fenced starts nothing and leaves every ticket to it, a silent one too.
    let late = people_from(&app, 20, 9).await;
    for who in &late {
        ticket(&app, &who.id, 1000.0, 0).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(QUEUE_TICKET_STALE_MS as u64)).await;
    late[..8].iter().for_each(|who| app.queue_presence.touch(&who.id, now_ms()));
    app.queue_presence.touch(&late[8].id, now_ms() - QUEUE_TICKET_STALE_MS - 1);
    fake_lock(&app).await.tables.seat_epoch += 1;
    sweep(&app).await.expect("a sweep");
    assert_eq!((games(&app).await.len(), waiting(&app).await.len()), (1, 9));
}

/// The tickets were read before one of their owners left, so the start finds it gone.
#[tokio::test(start_paused = true)]
async fn r9257000_a_leave_during_a_start_keeps_the_others_tickets() {
    let app = open_app().await;
    let people = people(&app, 8).await;
    for who in &people {
        ticket(&app, &who.id, 1000.0, 0).await;
    }
    let held = hold_after(&app, "battlegrounds.tickets", 1).await;
    let sweeping = tokio::spawn({
        let app = Arc::clone(&app);
        async move { sweep(&app).await }
    });
    held.reached.notified().await;
    let left = ask(&app, "DELETE", QUEUE, &people[3]).await;
    assert_eq!(left, (200, json!({ "cancelled": true })));
    held.go.notify_one();
    sweeping.await.expect("the sweep").expect("a sweep");

    assert!(games(&app).await.is_empty());
    let still: BTreeSet<String> = waiting(&app).await.into_iter().collect();
    let others = people.iter().filter(|who| who.id != people[3].id);
    assert_eq!(still, others.map(|who| who.id.clone()).collect());
    assert!(people.iter().all(|who| app.seats.of(&who.id).is_none()), "no seat outlives it");
}

#[tokio::test(start_paused = true)]
async fn r9257000_a_silent_busy_or_banned_players_ticket_starts_nothing() {
    let app = open_app().await;
    let people = people(&app, 3).await;
    bots(&app, 12).await;
    for who in &people {
        ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;
    }
    // The first has gone quiet. A server that has just begun drops nobody for it, and seats them nowhere.
    app.queue_presence.touch(&people[0].id, now_ms() - QUEUE_TICKET_STALE_MS - 1);
    {
        let mut data = fake_lock(&app).await;
        let of =
            |id: &str| data.tables.profiles.iter().position(|profile| profile.id == id).expect("a profile");
        let (busy, banned) = (of(&people[1].id), of(&people[2].id));
        data.tables.profiles[busy].in_match_id = Some("a-duel".to_string());
        data.tables.profiles[banned].status = jackioh_server::db::store::ProfileStatus::Banned;
    }
    sweep(&app).await.expect("a sweep");
    assert!(games(&app).await.is_empty());
    assert_eq!(waiting(&app).await, [people[0].id.clone()]);
    tokio::time::sleep(std::time::Duration::from_millis(QUEUE_TICKET_STALE_MS as u64)).await;
    sweep(&app).await.expect("a sweep");
    assert!(waiting(&app).await.is_empty() && games(&app).await.is_empty());
}

const PAST_THE_WINDOW_MS: i64 = QUEUE_TICKET_STALE_MS + 1;

type Asked = JoinHandle<(u16, Value)>;

fn spawn_ask(app: &Arc<App>, method: &'static str, path: &'static str, who: &Account) -> Asked {
    let (app, who) = (Arc::clone(app), who.clone());
    tokio::spawn(async move { ask(&app, method, path, &who).await })
}

#[tokio::test(start_paused = true)]
async fn r9574000_a_slow_join_keeps_its_battlegrounds_ticket() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    me(&app, who).await;
    advance(1).await;
    let began = now_ms();
    // The store goes quiet for longer than a window once the join was heard, before its ticket is in.
    let store = fake_lock(&app).await;
    let join = spawn_ask(&app, "POST", QUEUE, who);
    sleep_settled(0).await;
    let id = who.id.clone();
    let heard = move |app: &App| app.queue_presence.last_heard(&id) == Some(began);
    let slow = tokio::spawn(slow_store(Arc::clone(&app), heard, PAST_THE_WINDOW_MS));
    sleep_settled(0).await;
    drop(store);
    let (status, body) = join.await.expect("the join");
    slow.await.expect("the slow store");
    assert_eq!(status, 200, "{body}");
    assert!(now_ms() - began > QUEUE_TICKET_STALE_MS && app.queue_presence.expiry_due(now_ms()));
    assert_eq!(waiting(&app).await, std::slice::from_ref(&who.id), "its own sweep keeps it");
    assert_eq!(app.queue_presence.last_heard(&who.id), Some(now_ms()), "heard as the answer left");

    advance(QUEUE_TICKET_STALE_MS).await;
    sweep(&app).await.expect("a sweep");
    assert_eq!(waiting(&app).await.len(), 1);
    advance(1).await;
    sweep(&app).await.expect("a sweep");
    assert!(waiting(&app).await.is_empty(), "gone a window after the answer");
}

#[tokio::test(start_paused = true)]
async fn r9574000_a_poll_waiting_for_the_store_keeps_its_battlegrounds_ticket() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    bots(&app, 12).await;
    ticket(&app, &who.id, 1000.0, 0).await;
    me(&app, who).await;
    let store = fake_lock(&app).await;
    advance(PAST_THE_WINDOW_MS).await;
    // The sweep first: the store's lock is fair, so a poll served before it would be heard in time.
    let sweeping = tokio::spawn({
        let app = Arc::clone(&app);
        async move { sweep(&app).await }
    });
    sleep_settled(0).await;
    let poll = spawn_ask(&app, "GET", ME, who);
    sleep_settled(0).await;
    drop(store);
    sweeping.await.expect("the sweep").expect("a sweep");
    let (status, own) = poll.await.expect("the poll");
    assert_eq!((status, &own["battlegroundsQueued"]), (200, &json!(true)), "{own}");
    assert_eq!(waiting(&app).await.len(), 1, "and the ticket is there after both");
}

#[tokio::test(start_paused = true)]
async fn r9574000_a_battlegrounds_ticket_heard_just_before_the_drop_stays() {
    let app = open_app().await;
    let people = people(&app, 2).await;
    for who in &people {
        ticket(&app, &who.id, 1000.0, 0).await;
    }
    advance(PAST_THE_WINDOW_MS).await;
    let (weak, back) = (Arc::downgrade(&app), people[1].id.clone());
    let fences = Arc::new(AtomicUsize::new(0));
    let fenced = Arc::clone(&fences);
    fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
        // Both were judged silent by the time the drop begins with its fence.
        if method == "seats.fence" {
            fenced.fetch_add(1, Ordering::SeqCst);
            weak.upgrade().expect("the app").queue_presence.touch(&back, now_ms());
        }
        Ok(())
    }));
    sweep(&app).await.expect("a sweep");
    assert_eq!(fences.load(Ordering::SeqCst), 1);
    assert_eq!(waiting(&app).await, std::slice::from_ref(&people[1].id));
    assert_eq!(app.queue_presence.last_heard(&people[1].id), Some(now_ms()));
}

/// Counts the reads of the queue, each a sweep's.
async fn count_sweeps(app: &App) -> Arc<AtomicUsize> {
    let sweeps = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&sweeps);
    fake_lock(app).await.on_call = Some(Arc::new(move |method: &str| {
        if method == "battlegrounds.tickets" {
            counted.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }));
    sweeps
}

#[tokio::test(start_paused = true)]
async fn r9573000_battlegrounds_joins_share_one_sweep() {
    let app = open_app().await;
    let people = people(&app, 24).await;
    let sweeps = count_sweeps(&app).await;
    // Every join waits for the store before any goes on, so they alternate a transaction at a time.
    let store = fake_lock(&app).await;
    let joins: Vec<Asked> = people.iter().map(|who| spawn_ask(&app, "POST", QUEUE, who)).collect();
    sleep_settled(0).await;
    drop(store);
    for join in joins {
        let (status, body) = join.await.expect("a join");
        assert_eq!(status, 200, "{body}");
    }
    all_started(&app).await;
    let sweeps = sweeps.load(Ordering::SeqCst);
    assert!(sweeps <= 3, "{sweeps} sweeps for {} joins", people.len());
    assert_eq!((games(&app).await.len(), waiting(&app).await.len()), (3, 0));
}

/// A place in the queue for the fake store's lock.
type Turn = Pin<Box<dyn Future<Output = OwnedMutexGuard<FakeData>> + Send>>;

#[tokio::test(start_paused = true)]
async fn r9573000_a_battlegrounds_join_waits_no_longer_than_its_cap_and_its_sweep_goes_on() {
    let app = open_app().await;
    let people = people(&app, 8).await;
    for who in &people[1..] {
        ticket(&app, &who.id, 1000.0, 0).await;
    }
    // As the sweep reads the queue the test gets in line for the store's fair lock, and then keeps the store
    // from the sweep's next transaction.
    let store = Arc::downgrade(&fake(&app));
    let turn: Arc<Mutex<Option<Turn>>> = Arc::default();
    let queued = Arc::clone(&turn);
    fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
        let mut turn = queued.lock().expect("the turn");
        if method == "battlegrounds.tickets" && turn.is_none() {
            let mut next: Turn = Box::pin(store.upgrade().expect("the store").lock_owned());
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            assert!(next.as_mut().poll(&mut cx).is_pending(), "the sweep's transaction holds the lock");
            *turn = Some(next);
        }
        Ok(())
    }));
    let since = tokio::time::Instant::now();
    let answer = ask(&app, "POST", QUEUE, &people[0]).await;
    assert!(since.elapsed() <= std::time::Duration::from_millis(QUEUE_JOIN_WAIT_MS as u64 + 1));
    assert_eq!(answer, (200, json!({ "matched": false, "gameId": null })));
    let next = turn.lock().expect("the turn").take().expect("a sweep");
    let held = next.await;
    assert!(held.tables.battlegrounds.games.is_empty());
    drop(held);
    fake_lock(&app).await.on_call = None;
    all_started(&app).await;
    assert_eq!((games(&app).await.len(), waiting(&app).await.len()), (1, 0));
}

#[tokio::test(start_paused = true)]
async fn r9573000_a_failed_or_panicking_battlegrounds_sweep_fails_no_join() {
    for panics in [false, true] {
        let app = open_app().await;
        let people = people(&app, 8).await;
        for who in &people[2..] {
            ticket(&app, &who.id, 1000.0, 0).await;
        }
        let reads = AtomicUsize::new(0);
        fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
            if method == "battlegrounds.tickets" && reads.fetch_add(1, Ordering::SeqCst) == 0 {
                assert!(!panics, "the sweep panics, as the test asks");
                return Err(StoreError::Other("the queue cannot be read".to_string()));
            }
            Ok(())
        }));
        let first = ask(&app, "POST", QUEUE, &people[0]).await;
        assert_eq!(first, (200, json!({ "matched": false, "gameId": null })), "panics {panics}");
        let (status, body) = ask(&app, "POST", QUEUE, &people[1]).await;
        assert_eq!((status, &body["matched"]), (200, &json!(true)), "panics {panics}: {body}");
    }
}

/// The switch is read at boot, so the server that closes the mode finds the tickets the last one took.
#[tokio::test(start_paused = true)]
async fn r9257000_a_ticket_goes_when_the_mode_closes() {
    let app = app_with(&[]).await;
    let who = &people(&app, 1).await[0];
    ticket(&app, &who.id, 1000.0, 0).await;
    assert_eq!(me(&app, who).await["battlegroundsQueued"], json!(false), "their screen shows no wait");
    assert_eq!(ask(&app, "DELETE", QUEUE, who).await.0, 404, "nor can they end it");

    // R1523000: a server a newer one has fenced leaves it, for the mode may be open there.
    fake_lock(&app).await.tables.seat_epoch += 1;
    sweep(&app).await.expect("a sweep");
    assert_eq!(waiting(&app).await, std::slice::from_ref(&who.id));
    fake_lock(&app).await.tables.seat_epoch -= 1;

    let beat = tokio::spawn(run_matchmaker(Arc::clone(&app)));
    tokio::time::sleep(std::time::Duration::from_secs(MATCHMAKER_SWEEP_INTERVAL_SECONDS as u64 + 1)).await;
    beat.abort();
    assert!(waiting(&app).await.is_empty(), "nothing is left to seat them when it opens again");
    let (status, _, body) =
        call(&app, "POST", "/api/queue", Some(&who.token), json!({ "mode": "random" })).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test(start_paused = true)]
async fn r9257002_a_bots_only_lobby_rates_its_eight() {
    let app = open_app().await;
    let ids = bots(&app, 20).await;
    assert!(careers::play(&app, now_ms()).await.expect("a game"));
    let rated = q!(app, battlegrounds_ratings_of(&ids));
    assert_eq!(rated.len(), BG_SEATS_MAX);
    assert!(rated.iter().all(|row| row.games == 1 && row.last_game_at.is_some()));
    assert_eq!(rated.iter().map(|row| row.top_places).sum::<i32>(), 4);
    let ratings: BTreeSet<i64> = rated.iter().map(|row| row.glicko.rating.round() as i64).collect();
    assert_eq!(ratings.len(), BG_SEATS_MAX, "a place each: {ratings:?}");
    assert!(games(&app).await.is_empty(), "nothing else is kept");
    assert!(ids.iter().all(|id| app.seats.of(id).is_none()));

    // Not again before the gap, then with rested bots alone, and with too few of them not at all.
    assert!(!careers::play(&app, now_ms()).await.expect("no game"));
    let gap = BOT_VS_BOT_MIN_GAP_SECONDS * 1_000;
    assert!(careers::play(&app, now_ms() + gap).await.expect("a game"));
    let rated = q!(app, battlegrounds_ratings_of(&ids));
    assert!(rated.len() == 2 * BG_SEATS_MAX && rated.iter().all(|row| row.games == 1), "the rested play");
    assert!(!careers::play(&app, now_ms() + 2 * gap).await.expect("no game"), "four are rested");
    let rested = now_ms() + BG_BOT_REST_SECONDS * 1_000 + gap;
    assert!(careers::play(&app, rested).await.expect("a game"));
}

#[tokio::test(start_paused = true)]
async fn r9259001_the_bots_own_games_count_for_nothing_and_pay_nothing() {
    let app = open_app().await;
    bots(&app, 8).await;
    let before = fake_lock(&app).await.tables.economy.clone();
    assert!(careers::play(&app, now_ms()).await.expect("a game"));
    let tables = fake_lock(&app).await.tables.clone();
    let bg = &tables.battlegrounds;
    assert!(bg.totals.is_empty() && bg.histories.is_empty() && bg.heroes.is_empty());
    assert_eq!(tables.economy, before);
}

#[tokio::test(start_paused = true)]
async fn r9257002_no_career_game_while_closed_or_a_person_waits() {
    for env in [&[("LADDER_BOTS", "on")][..], &[("BATTLEGROUNDS", "on")][..]] {
        let app = app_with(env).await;
        bots(&app, 8).await;
        assert!(!careers::play(&app, now_ms()).await.expect("no game"), "{env:?}");
    }
    let app = open_app().await;
    let ids = bots(&app, 8).await;
    let who = &people(&app, 1).await[0];
    ticket(&app, &who.id, 1000.0, 0).await;
    assert!(!careers::play(&app, now_ms()).await.expect("no game"));
    assert_eq!(ask(&app, "DELETE", QUEUE, who).await.0, 200);
    q!(app, bots_set_retired(&ids[0], Some(now_ms())));
    assert!(!careers::play(&app, now_ms()).await.expect("no game"), "seven are left");
}

#[tokio::test(start_paused = true)]
async fn r9257002_a_sweep_pass_does_not_draft_bots_in_a_career_game() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let ids = bots(&app, 8).await;
    ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;

    // One bot is mid career game: the sweep seats the other seven around the ticket.
    let career = careers::mark_career_bots(&app, &ids[..1]);
    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a game");
    let seated: BTreeSet<&str> =
        game.seats.iter().filter_map(|seat| seat.bot_profile_id.as_deref()).collect();
    assert_eq!(seated.len(), 7, "seven of the ladder's bots: {:?}", game.seats);
    assert!(!seated.contains(ids[0].as_str()), "the marked bot sits out");
    assert!(waiting(&app).await.is_empty());
    drop(career);

    // All eight are mid career game: the next ticket waits the game out.
    let other = &people_from(&app, 2, 1).await[0];
    ticket(&app, &other.id, 1000.0, PAST_FALLBACK).await;
    let _career = careers::mark_career_bots(&app, &ids);
    sweep(&app).await.expect("a sweep");
    assert_eq!(games(&app).await.len(), 1, "no new game starts");
    assert_eq!(waiting(&app).await, std::slice::from_ref(&other.id));
}

#[tokio::test(start_paused = true)]
async fn r9257002_career_bots_are_free_again_after_the_game_ends() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let ids = bots(&app, 8).await;
    ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;

    let career = careers::mark_career_bots(&app, &ids);
    sweep(&app).await.expect("a sweep");
    assert!(games(&app).await.is_empty(), "every bot is mid career game");
    assert_eq!(waiting(&app).await, std::slice::from_ref(&who.id));
    drop(career);

    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a game");
    assert_eq!(game.seats.iter().filter(|seat| seat.bot).count(), 7);
    assert!(waiting(&app).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r9257002_a_sweep_during_a_career_game_drafts_none_of_its_bots() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    bots(&app, 8).await;

    // The last read of the idle bots: the next transaction is the one that rates the game, after it is played.
    let held = hold_after(&app, "battlegrounds.ratingsOf", 1).await;
    let playing = tokio::spawn({
        let app = Arc::clone(&app);
        async move { careers::play(&app, now_ms()).await }
    });
    held.reached.notified().await;

    // Only now: a ticket already waiting would keep the career game from starting.
    ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;
    sweep(&app).await.expect("a sweep");
    assert!(games(&app).await.is_empty(), "every bot is mid career game");
    assert_eq!(waiting(&app).await, std::slice::from_ref(&who.id));

    held.go.notify_one();
    assert!(playing.await.expect("the career game's task").expect("a game"));
    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a game");
    assert_eq!(game.seats.iter().filter(|seat| seat.bot).count(), 7);
    assert!(waiting(&app).await.is_empty());
}

async fn board(app: &Arc<App>, who: &Account, after: Option<&str>) -> Value {
    let path = after.map_or(BOARD.to_string(), |after| format!("{BOARD}?after={after}"));
    let (status, _, body) = call(app, "GET", &path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

#[tokio::test(start_paused = true)]
async fn r9257003_the_leaderboard_pages_with_your_own_row() {
    let app = open_app().await;
    let count = u32::try_from(BG_BOARD_PAGE).expect("a page") + 6;
    let people = people(&app, count).await;
    // Ties by three, and a third of a point between the rest, so ratings shown alike cross the pages' edge.
    for (who, n) in people.iter().zip(0_u32..) {
        rate(&app, &who.id, 1000.0 + f64::from(n / 3) / 3.0, RANK_PLACEMENT_GAMES + 1).await;
    }
    rate(&app, &people[0].id, 3000.0, RANK_PLACEMENT_GAMES - 1).await;
    {
        let mut data = fake_lock(&app).await;
        let banned = data.tables.profiles.iter_mut().find(|profile| profile.id == people[1].id);
        banned.expect("a profile").status = jackioh_server::db::store::ProfileStatus::Banned;
    }
    let who = &people[2];
    let first = board(&app, who, None).await;
    assert_eq!(first["rows"].as_array().map(Vec::len), Some(BG_BOARD_PAGE));
    let after = first["nextAfter"].as_str().expect("another page");
    let second = board(&app, who, Some(after)).await;
    assert_eq!(second["nextAfter"], Value::Null);
    let rows: Vec<Value> =
        [&first, &second].iter().flat_map(|page| page["rows"].as_array().expect("rows").clone()).collect();
    let listed = usize::try_from(count).expect("a count") - 2;
    assert_eq!(
        rows.iter().map(|row| row["rank"].as_i64()).collect::<Vec<_>>(),
        (1..=listed as i64).map(Some).collect::<Vec<_>>()
    );
    let ids: BTreeSet<&str> = rows.iter().filter_map(|row| row["profileId"].as_str()).collect();
    assert_eq!(ids.len(), listed, "each once");
    let shown: Vec<i64> = rows.iter().filter_map(|row| row["rating"].as_i64()).collect();
    assert!(shown.len() == listed && shown.is_sorted_by(|a, b| a >= b), "{shown:?}");

    let own = rows.iter().find(|row| row["profileId"] == json!(who.id)).expect("the caller");
    assert_eq!((&own["you"], &own["username"]), (&json!(true), &json!(who.name)));
    assert_eq!(rows.iter().filter(|row| row["you"] == json!(true)).count(), 1);
    for page in [&first, &second] {
        assert_eq!(
            page["you"],
            json!({ "rank": own["rank"], "username": who.name, "rating": own["rating"], "games": own["games"],
                    "top4Rate": 0.0, "needed": 0 })
        );
    }
    let unlisted = board(&app, &people[0], None).await["you"].clone();
    assert_eq!(
        (&unlisted["rank"], &unlisted["needed"], &unlisted["rating"]),
        (&Value::Null, &json!(1), &json!(3000))
    );
    let newcomer = account(&app, 900, "New").await;
    let new = board(&app, &newcomer, None).await["you"].clone();
    assert_eq!(
        (&new["rating"], &new["top4Rate"], &new["needed"]),
        (&json!(1000), &Value::Null, &json!(RANK_PLACEMENT_GAMES))
    );

    let (status, _, body) =
        call(&app, "GET", &format!("{BOARD}?after=7"), Some(&who.token), Value::Null).await;
    assert_eq!((status, &body["error"]["code"]), (400, &json!("bad_request")), "{body}");
}

const BOARD_WINDOW_MS: i64 = LEADERBOARD_CACHE_TTL_SECONDS * MS_PER_SECOND;
const BOARD_READ: &str = "battlegrounds.boardRead";

/// The calls the board's routes made of the mode's own tables.
fn mode_calls(calls: &std::sync::Mutex<Vec<String>>) -> Vec<String> {
    let calls = calls.lock().expect("call log");
    calls.iter().filter(|call| call.starts_with("battlegrounds.")).cloned().collect()
}

/// `count` listed people, best first: 2000, 1999 and down.
async fn ladder_of(app: &Arc<App>, count: usize) -> Vec<Account> {
    let people = people(app, u32::try_from(count).expect("a count")).await;
    for (who, n) in people.iter().zip(0_u32..) {
        rate(app, &who.id, 2000.0 - f64::from(n), RANK_PLACEMENT_GAMES).await;
    }
    people
}

fn ranks(page: &Value) -> Vec<i64> {
    page["rows"].as_array().expect("rows").iter().map(|row| row["rank"].as_i64().expect("a rank")).collect()
}

fn own_row(page: &Value) -> Value {
    let rows = page["rows"].as_array().expect("rows");
    rows.iter().find(|row| row["you"] == json!(true)).expect("the caller's row").clone()
}

#[tokio::test(start_paused = true)]
async fn r10801000_readers_inside_the_window_share_one_read_and_each_sees_their_own_row() {
    let app = open_app().await;
    let people = ladder_of(&app, BG_BOARD_PAGE + 2).await;
    let unlisted = account(&app, 900, "Few").await;
    rate(&app, &unlisted.id, 3000.0, RANK_PLACEMENT_GAMES - 1).await;
    let newcomer = account(&app, 901, "New").await;
    let calls = record_calls(&app).await;

    let (top, bottom) = (&people[0], &people[BG_BOARD_PAGE + 1]);
    let first = board(&app, top, None).await;
    let after = first["nextAfter"].as_str().expect("another page").to_string();
    advance(BOARD_WINDOW_MS - 1).await;
    let second = board(&app, bottom, Some(&after)).await;
    let few = board(&app, &unlisted, None).await;
    let new = board(&app, &newcomer, Some(&after)).await;
    assert_eq!(mode_calls(&calls), [BOARD_READ]);

    assert_eq!((own_row(&first)["rank"].as_i64(), first["you"]["rank"].as_i64()), (Some(1), Some(1)));
    let last = i64::try_from(BG_BOARD_PAGE + 2).expect("a rank");
    assert_eq!((own_row(&second)["rank"].as_i64(), second["you"]["rank"].as_i64()), (Some(last), Some(last)));
    assert_eq!(ranks(&second), [last - 1, last]);
    for (page, who) in [(&few, &unlisted), (&new, &newcomer)] {
        assert_eq!((&page["you"]["rank"], &page["you"]["username"]), (&Value::Null, &json!(who.name)));
        let rows = page["rows"].as_array().expect("rows");
        assert!(rows.iter().all(|row| row["you"] == json!(false)), "{page}");
    }
    assert_eq!((&few["you"]["rating"], &few["you"]["needed"]), (&json!(3000), &json!(1)));
    assert_eq!((&new["you"]["rating"], &new["you"]["needed"]), (&json!(1000), &json!(RANK_PLACEMENT_GAMES)));

    advance(1).await;
    board(&app, top, None).await;
    assert_eq!(mode_calls(&calls), [BOARD_READ, BOARD_READ]);
}

#[tokio::test(start_paused = true)]
async fn r10801000_reads_that_arrive_together_share_one_read() {
    let app = open_app().await;
    let people = ladder_of(&app, 2).await;
    let calls = record_calls(&app).await;

    // The store is held, so both requests are under way before either can read the board.
    let held = fake_lock(&app).await;
    let reads = [0, 1].map(|at| {
        let (app, token) = (Arc::clone(&app), people[at].token.clone());
        tokio::spawn(async move { call(&app, "GET", BOARD, Some(&token), Value::Null).await })
    });
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert!(reads.iter().all(|read| !read.is_finished()));
    drop(held);

    for (read, rank) in reads.into_iter().zip(1..) {
        let (status, _, body) = read.await.expect("a read");
        assert_eq!((status, body["you"]["rank"].as_i64()), (200, Some(rank)), "{body}");
    }
    assert_eq!(mode_calls(&calls), [BOARD_READ]);
}

#[tokio::test(start_paused = true)]
async fn r10801000_a_read_in_flight_as_a_game_ends_is_neither_joined_nor_kept() {
    let app = open_app().await;
    let who = &ladder_of(&app, 1).await[0];
    // The caller's lookup is remembered from here, so the next transaction after it is the board's.
    board(&app, who, None).await;
    let reads = || async { fake_lock(&app).await.call_counts[BOARD_READ] };
    let read = || {
        let (app, token) = (Arc::clone(&app), who.token.clone());
        async move { call(&app, "GET", BOARD, Some(&token), Value::Null).await.0 }
    };

    // A game ends while one read waits at the store: the next request makes its own.
    app.battlegrounds_boards.forget();
    let held = hold_after(&app, "profiles.getByUserId", 1).await;
    let before = tokio::spawn(read());
    held.reached.notified().await;
    app.battlegrounds_boards.forget();
    let after = tokio::time::timeout(Duration::from_secs(1), read()).await;
    assert_eq!(after.expect("a read of its own"), 200);
    held.go.notify_one();
    assert_eq!(before.await.expect("the held read"), 200);
    assert_eq!(reads().await, 3);

    // One that set out before an end is answered, but not kept for the next.
    app.battlegrounds_boards.forget();
    let held = hold_after(&app, "profiles.getByUserId", 1).await;
    let before = tokio::spawn(read());
    held.reached.notified().await;
    app.battlegrounds_boards.forget();
    held.go.notify_one();
    assert_eq!(before.await.expect("the held read"), 200);
    assert_eq!(read().await, 200);
    assert_eq!(reads().await, 5);
}

#[tokio::test(start_paused = true)]
async fn r10801000_a_reseed_drops_the_kept_board() {
    let app = open_app().await;
    let who = &ladder_of(&app, 1).await[0];
    assert_eq!(ranks(&board(&app, who, None).await), [1]);
    seed_e2e_fixtures(&app).await.expect("a reseed");
    let newcomer = account(&app, 900, "New").await;
    assert_eq!(ranks(&board(&app, &newcomer, None).await), Vec::<i64>::new());
}

#[tokio::test(start_paused = true)]
async fn r10801000_ranks_and_own_rank_are_of_one_instant() {
    let app = open_app().await;
    let people = ladder_of(&app, BG_BOARD_PAGE + 3).await;
    let who = &people[BG_BOARD_PAGE + 1];
    let first = board(&app, who, None).await;
    let after = first["nextAfter"].as_str().expect("another page").to_string();

    // Games land between the two pages: the reader and one above the edge change places.
    rate(&app, &who.id, 5000.0, RANK_PLACEMENT_GAMES + 1).await;
    rate(&app, &people[0].id, 10.0, RANK_PLACEMENT_GAMES + 1).await;
    let second = board(&app, who, Some(&after)).await;
    let all: Vec<i64> = [ranks(&first), ranks(&second)].concat();
    assert_eq!(all, (1..=all.len() as i64).collect::<Vec<_>>());
    assert_eq!(second["you"]["rank"], own_row(&second)["rank"]);
    assert_eq!(second["you"]["rating"], own_row(&second)["rating"]);
    assert_eq!(second["you"]["rank"], json!(BG_BOARD_PAGE + 2));

    advance(BOARD_WINDOW_MS).await;
    let later = board(&app, who, None).await;
    assert_eq!((later["you"]["rank"].as_i64(), later["you"]["rating"].as_i64()), (Some(1), Some(5000)));
    assert_eq!(own_row(&later)["rank"], json!(1));
}

#[tokio::test(start_paused = true)]
async fn r10801000_a_cursor_whose_row_is_gone_still_pages() {
    let app = open_app().await;
    let people = ladder_of(&app, BG_BOARD_PAGE + 2).await;
    let who = &people[0];
    let first = board(&app, who, None).await;
    let after = first["nextAfter"].as_str().expect("another page").to_string();
    {
        let mut data = fake_lock(&app).await;
        let edge = &people[BG_BOARD_PAGE - 1].id;
        let banned = data.tables.profiles.iter_mut().find(|profile| profile.id == *edge);
        banned.expect("a profile").status = ProfileStatus::Banned;
    }
    advance(BOARD_WINDOW_MS).await;
    let second = board(&app, who, Some(&after)).await;
    let ids: Vec<&str> =
        second["rows"].as_array().expect("rows").iter().filter_map(|row| row["profileId"].as_str()).collect();
    assert_eq!(ids, [people[BG_BOARD_PAGE].id.as_str(), people[BG_BOARD_PAGE + 1].id.as_str()]);
    // One fewer is ahead of them now.
    let edge = i64::try_from(BG_BOARD_PAGE).expect("a rank");
    assert_eq!(ranks(&second), [edge, edge + 1]);
}

#[tokio::test(start_paused = true)]
async fn r10801000_a_failed_read_is_not_kept() {
    let app = open_app().await;
    let who = &ladder_of(&app, 1).await[0];
    fail_on(&app, BOARD_READ, "the board read failed").await;
    assert_eq!(ask(&app, "GET", BOARD, who).await.0, 500);
    stop_failing(&app).await;
    assert_eq!(board(&app, who, None).await["you"]["rank"], json!(1));
}

/// Every key anywhere in an answer, and every text.
fn read(value: &Value, keys: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => fields.iter().for_each(|(key, inner)| {
            keys.insert(key.to_lowercase());
            read(inner, keys);
        }),
        Value::Array(items) => items.iter().for_each(|item| read(item, keys)),
        _ => {}
    }
}

/// The socket's frames are `r9256004_no_message_of_a_full_game_holds_what_its_seat_may_not_see`'s and
/// `r9257001_a_ranked_game_rates_every_seat_once`'s.
/// A person's own statistics and the public ones, with a game in each.
async fn statistics(app: &Arc<App>, who: &Account) -> (Value, Value) {
    let hero = "bg-hero-gary".to_string();
    let game = BgHistoryRow {
        profile_id: who.id.clone(),
        game_id: uuid(9),
        ended_at: now_ms(),
        patch: "v0.0.2".to_string(),
        place: 3,
        hero: Some(hero.clone()),
        finish: BgFinish::default(),
        rated: Some((1050.0, 1060.0)),
    };
    q!(app, battlegrounds_histories_add(&[game]));
    let row = BgCardTotal { kind: BgStatKind::Hero, id: hero, tally: BgTally::of(3), offers: 1, picks: 1 };
    q!(app, battlegrounds_game_counted("v0.0.2", &[]));
    q!(app, battlegrounds_publish("v0.0.2", &[row]));
    let mine = ask(app, "GET", "/api/battlegrounds/me/stats", who).await.1;
    let stats = ask(app, "GET", "/api/battlegrounds/stats", who).await.1;
    assert_eq!(
        (mine["history"].as_array().map(Vec::len), stats["rows"].as_array().map(Vec::len)),
        (Some(1), Some(1))
    );
    (mine, stats)
}

#[tokio::test(start_paused = true)]
async fn r9257003_no_answer_marks_a_bot() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let ids = bots(&app, 9).await;
    for id in &ids {
        rate(&app, id, 1100.0, RANK_PLACEMENT_GAMES).await;
    }
    rate(&app, &who.id, 1050.0, RANK_PLACEMENT_GAMES).await;
    let shown = board(&app, who, None).await;
    let rows = shown["rows"].as_array().expect("rows").clone();
    assert_eq!(rows.len(), ids.len() + 1, "bots are listed as people are");
    let fields = |row: &Value| row.as_object().expect("a row").keys().cloned().collect::<Vec<_>>();
    assert!(rows.iter().all(|row| fields(row) == fields(&rows[0])), "{rows:?}");

    // The answer to a lobby that bots fill is the one eight people get.
    {
        let mut data = fake_lock(&app).await;
        data.tables.battlegrounds.tickets.clear();
    }
    ticket(&app, &who.id, 1050.0, PAST_FALLBACK).await;
    sweep(&app).await.expect("a sweep");
    assert_eq!(games(&app).await.len(), 1);
    let queued = ask(&app, "POST", QUEUE, who).await.1;
    let own = me(&app, who).await;
    assert!(own["currentBattlegroundsGameId"].is_string());
    let id = own["currentBattlegroundsGameId"].as_str().expect("a game");
    let game = ask(&app, "GET", &format!("{GAMES}/{id}"), who).await.1;
    let (mine, mut stats) = statistics(&app, who).await;
    for row in stats["rows"].as_array_mut().expect("rows") {
        // What its id names, and no account's.
        assert_eq!(row.as_object_mut().expect("a row").remove("kind"), Some(json!("hero")));
    }
    for answer in [&shown, &queued, &own, &game, &mine, &stats] {
        let mut keys = BTreeSet::new();
        read(answer, &mut keys);
        for mark in ["bot", "bots", "automated", "strength", "kind", "persona", "botgame"] {
            assert!(!keys.contains(mark), "{mark}: {answer}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn r9262001_a_game_tells_a_player_their_own_place_and_rating() {
    let app = open_app().await;
    let people = people(&app, 2).await;
    bots(&app, 9).await;
    let who = &people[0];
    ticket(&app, &who.id, 1000.0, PAST_FALLBACK).await;
    sweep(&app).await.expect("a sweep");
    let id = games(&app).await.pop().expect("a game").id;
    let own = async || ask(&app, "GET", &format!("{GAMES}/{id}"), who).await;
    let live = json!({ "ranked": true, "over": false, "place": null, "seats": BG_SEATS_MAX, "rating": null });
    assert_eq!(own().await, (200, live));

    {
        let mut data = fake_lock(&app).await;
        let game = data.tables.battlegrounds.games.iter_mut().find(|game| game.id == id).expect("the game");
        let seat = game.seat_of(&who.id).expect("a seat");
        (game.state, game.ended_at) = (None, Some(now_ms()));
        (game.seats[seat].place, game.seats[seat].rated) = (Some(3), Some((1000.4, 1012.6)));
    }
    let over = json!({
        "ranked": true, "over": true, "place": 3, "seats": BG_SEATS_MAX, "rating": { "before": 1000, "after": 1013 },
    });
    assert_eq!(own().await, (200, over));

    assert_eq!(ask(&app, "GET", &format!("{GAMES}/{id}"), &people[1]).await.0, 404, "another's game");
    for other in [uuid(77).as_str(), "nonsense"] {
        assert_eq!(ask(&app, "GET", &format!("{GAMES}/{other}"), who).await.0, 404, "{other}");
    }
    let closed = app_with(&[]).await;
    let who = &self::people(&closed, 1).await[0];
    assert_eq!(ask(&closed, "GET", &format!("{GAMES}/{id}"), who).await.0, 404, "while closed");
}

#[tokio::test(start_paused = true)]
async fn r9257003_a_strict_server_lists_no_hand_set_rating() {
    for (strict, listed) in [("on", 1), ("off", 2)] {
        let app = app_with(&[("BATTLEGROUNDS", "on"), ("DEV_STRICT", strict)]).await;
        let people = people(&app, 2).await;
        for who in &people {
            rate(&app, &who.id, 1200.0, RANK_PLACEMENT_GAMES).await;
        }
        fake_lock(&app).await.tables.battlegrounds.ratings[0].hand_set = true;
        let shown = board(&app, &people[0], None).await;
        assert_eq!(shown["rows"].as_array().map(Vec::len), Some(listed), "DEV_STRICT={strict}: {shown}");
        assert_eq!(shown["you"]["rank"].is_null(), strict == "on");
    }
}

#[tokio::test(start_paused = true)]
async fn r9257004_a_new_season_resets_people_and_bots_alike() {
    let app = open_app().await;
    let who = &people(&app, 1).await[0];
    let bot = &bots(&app, 1).await[0];
    let open = async |patch: &str| {
        let deps = SeasonDeps { patch_version: patch.to_string() };
        let mut tx = app.db.begin(None).await.expect("begin");
        let opened = open_season_in_tx(&mut tx, &deps).await.expect("a season");
        tx.commit().await.expect("commit");
        opened
    };
    let card_rating = async || q!(app, profiles_get_by_id(&who.id)).expect("a profile").rating;
    open("v90.1.0").await;
    rate(&app, &who.id, 1400.0, 9).await;
    rate(&app, bot, 800.0, 9).await;
    for row in &mut fake_lock(&app).await.tables.battlegrounds.ratings {
        (row.top_places, row.last_game_at, row.glicko.deviation) = (5, Some(7), 45.0);
    }
    open("v90.1.4").await;
    assert_eq!(rating_of(&app, &who.id).await.glicko.rating, 1400.0);

    let before = card_rating().await;
    assert!(open("v90.2.0").await.opened);
    let mean = f64::midpoint(1400.0, 800.0);
    for (id, was) in [(&who.id, 1400.0), (bot, 800.0)] {
        let row = rating_of(&app, id).await;
        assert_eq!(row.glicko.rating, mean + (was - mean) * (1.0 - SEASON_RESET_STRENGTH));
        assert!(row.glicko.deviation > 45.0 && row.glicko.deviation < RATING_DEVIATION_START);
        assert_eq!((row.games, row.top_places, row.last_game_at), (0, 0, Some(7)));
    }
    assert_eq!(before, RATING_START);
    assert_eq!(card_rating().await, before, "the card game's is untouched");
}
