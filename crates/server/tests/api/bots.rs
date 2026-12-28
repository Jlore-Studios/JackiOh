//! Ladder bots in queue (SPEC §9.5, §9.11, §9.12, §11): R1453 (fallback), R1555000 (grinders), R641000
//! (Conquest trios), R1451 (telemetry vs card stats, R654), R1452 (indistinguishable), R640000 (season row),
//! R640001 (MAX_FAIR_GAP), R639000 (rematches). All through `try_pair` on the paused clock and fake store.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use indexmap::IndexMap;
use serde_json::{Value, json};

use jackioh_engine::{PlayerId, pick_portrait_from_seed};
use jackioh_server::actor::ws_server::MatchCredential;
use jackioh_server::api::queue::{fallback_due, fallback_seconds};
use jackioh_server::api::queue::{kick_off_bot_match, seat_coin_p1_first, try_pair};
use jackioh_server::api::ranked::rate_ranked_game;
use jackioh_server::api::rematch::STAKE_NORMAL;
use jackioh_server::api::series::sweep_series;
use jackioh_server::app::{App, load_server_env, now_ms};
use jackioh_server::bots::calibrate::reference_observations;
use jackioh_server::config::{
    BOT_FALLBACK_MAX_SECONDS, BOT_FALLBACK_MIN_SECONDS, BOT_GRIND_STEP_GAMES, BOT_RECENT_OPPONENTS,
    BOT_REMATCH_DELAY_MAX_MS, BOT_REMATCH_FIT, BOT_REMATCH_LINGER_MAX_MS, BOT_SEED_RATINGS, BOT_STRENGTHS,
    BOT_VS_BOT_MIN_GAP_SECONDS, JLORIOUS_SIZE, MAX_FAIR_GAP, MAX_SAVED_DECKS, QUEUE_TICKET_STALE_MS,
    RANK_PLACEMENT_GAMES, RATING_WINDOW_FULL_AFTER_SECONDS,
};
use jackioh_server::db::store::{
    BotDeck, BotRow, FrozenTrio, NewBot, QueueMode, RatedGameRow, SeriesStatus, StoreError, Ticket,
};
use jackioh_server::env::SERVER_ONLY_ENV_VARS;
use jackioh_server::ranked::ladder::{GrapeTier, Ladder, fresh_rank, tier_bottom};
use jackioh_server::ranked::season::season_id_of;
use jackioh_server::seats::Seat;
use jackioh_shared::bots::fallback::{fallback_seconds_keyed, hour_of};
use jackioh_shared::bots::pick::{pick_due_at, pick_slot};
use jackioh_shared::bots::signals::{RematchPlan, rematch_plan};

use crate::actor::match_starts::assert_waits_for_the_start;
use crate::api::queue::restamp_older;
use crate::support::common::api_expect;
use crate::support::deps::{TestAppOptions, add_user, call, test_app_with};
use crate::support::engine::playable;
use crate::support::store::{
    LoadSample, fake_lock, from, hold_after, q, record_calls, sample_at_first_load, stop_sampling,
};

async fn app_with_bots(on: bool) -> Arc<App> {
    let env = if on { vec![("LADDER_BOTS".to_string(), "on".to_string())] } else { Vec::new() };
    test_app_with(TestAppOptions { env, skip_fixtures: true, ..TestAppOptions::default() }).await
}

const MS_PER_SECOND: i64 = 1000;

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

fn next_id(prefix: &str) -> String {
    format!("{prefix}-{}", NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1)
}

fn deck(slot: usize) -> Vec<String> {
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    playable()[slot * size..(slot + 1) * size].to_vec()
}

async fn even_pair() -> (Arc<App>, String, String, String) {
    let app = app_with_bots(true).await;
    let (person, token) = new_person(&app, 1000.0).await;
    let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
    (app, person, token, bot)
}

async fn new_person(app: &App, rating: f64) -> (String, String) {
    let id = next_id("person");
    let user_id = format!("user-{id}");
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": id, "userId": user_id, "status": "active", "rating": rating }));
    let token = add_user(app, &user_id, &format!("{id}@example.test"), true);
    (id, token)
}

struct BotSpec {
    rating: f64,
    schedule: Option<(i32, i32)>,
    decks: bool,
}

impl BotSpec {
    fn rated(rating: f64) -> BotSpec {
        BotSpec { rating, schedule: None, decks: true }
    }
}

async fn new_bot(app: &App, spec: BotSpec) -> String {
    let id = next_id("bot");
    let (from_hour, hours) = spec.schedule.unwrap_or((0, 24));
    let new: NewBot = from(json!({
        "profileId": id,
        "strength": 2,
        "speed": 1.0,
        "persona": "balanced",
        "activeFromHour": from_hour,
        "activeHours": hours,
        "decks": [],
        "decksCatalogVersion": null,
        "createdAt": now_ms() - 30 * 86_400_000_i64,
        "seedRating": spec.rating,
    }));
    q!(app, bots_create(&new));
    if spec.decks {
        let decks = vec![BotDeck {
            cards: deck(1),
            portrait: pick_portrait_from_seed("bot-deck").to_string(),
            slots: None,
        }];
        q!(app, bots_set_decks(&id, &decks, &app.catalog.version));
    }
    id
}

/// Its owner is heard from now, as a queued client's polls keep it (R897000).
async fn ticket(app: &App, profile_id: &str, rating: f64, waited_ms: i64, mode: &str) -> Ticket {
    app.queue_presence.touch(profile_id, now_ms());
    unheard_ticket(app, profile_id, rating, waited_ms, mode).await
}

/// The same, its owner never heard from by this server: judged by `enqueued_at` alone.
async fn unheard_ticket(app: &App, profile_id: &str, rating: f64, waited_ms: i64, mode: &str) -> Ticket {
    let row: Ticket = from(json!({
        "id": next_id("ticket"),
        "profileId": profile_id,
        "rating": rating,
        "mode": mode,
        "deck": if mode == "bo1" { json!(deck(0)) } else { json!([]) },
        "portrait": null,
        "trio": null,
        "catalogVersion": app.catalog.version,
        "enqueuedAt": now_ms() - waited_ms,
        "status": "open",
        "matchId": null,
    }));
    q!(app, tickets_insert(&row));
    row
}

async fn give_trio(app: &App, bot: &str) -> FrozenTrio {
    let trio: FrozenTrio = from(json!({
        "name": "Conquest",
        "decks": [
            { "name": "Deck 1", "cards": deck(2), "portrait": "vanilla" },
            { "name": "Deck 2", "cards": deck(3), "portrait": "vanilla" },
            { "name": "Deck 3", "cards": deck(4), "portrait": "vanilla" },
        ],
    }));
    q!(app, bots_set_trio(bot, &trio, &app.catalog.version));
    trio
}

/// Its owner is heard from now, as a queued client's polls keep it (R897000).
async fn conquest_ticket(app: &App, profile_id: &str, rating: f64, waited_ms: i64) -> Ticket {
    app.queue_presence.touch(profile_id, now_ms());
    unheard_conquest_ticket(app, profile_id, rating, waited_ms).await
}

/// The same, its owner never heard from by this server: judged by `enqueued_at` alone.
async fn unheard_conquest_ticket(app: &App, profile_id: &str, rating: f64, waited_ms: i64) -> Ticket {
    let row: Ticket = from(json!({
        "id": next_id("ticket"),
        "profileId": profile_id,
        "rating": rating,
        "mode": "bo3",
        "deck": [],
        "portrait": null,
        "trio": {
            "name": "Mine",
            "decks": [
                { "name": "Aggro", "cards": deck(5) },
                { "name": "Control", "cards": deck(6) },
                { "name": "Tempo", "cards": deck(7) },
            ],
        },
        "catalogVersion": app.catalog.version,
        "enqueuedAt": now_ms() - waited_ms,
        "status": "open",
        "matchId": null,
    }));
    q!(app, tickets_insert(&row));
    row
}

async fn series_post(app: &Arc<App>, series_id: &str, action: &str, token: &str, body: Value) -> Value {
    let (status, _, view) =
        call(app, "POST", &format!("/api/series/{series_id}/{action}"), Some(token), body).await;
    assert_eq!(status, 200, "{action}: {view}");
    view
}

/// R641000: a person and a bot in a Conquest series, game 1 begun. Answers `(person, token, bot, series id)`.
async fn series_in_game_1(app: &Arc<App>) -> (String, String, String, String) {
    let (person, token) = new_person(app, 1000.0).await;
    let bot = new_bot(app, BotSpec::rated(1000.0)).await;
    give_trio(app, &bot).await;
    conquest_ticket(app, &person, 1000.0, past_any_fallback()).await;
    assert_eq!(try_pair(app).await.expect("a sweep").made, 1);
    let opened = fake_lock(app).await.tables.series[0].clone();
    series_post(app, &opened.id, "pick", &token, json!({ "slot": 0, "gameNo": 1 })).await;
    let bot_player = if opened.sides.0.profile_id == bot { PlayerId::P1 } else { PlayerId::P2 };
    let due = pick_due_at(&opened, bot_player).expect("a pick phase");
    tokio::time::advance(Duration::from_millis(u64::try_from(due - now_ms()).expect("a wait"))).await;
    let swept = sweep_series(app).await.expect("a sweep");
    assert_eq!(swept.bot_picked, vec![opened.id.clone()]);
    (person, token, bot, opened.id)
}

fn past_any_fallback() -> i64 {
    (BOT_FALLBACK_MAX_SECONDS + 1) * MS_PER_SECOND
}

async fn matches(app: &App) -> Vec<(String, String)> {
    fake_lock(app).await.tables.matches.iter().map(|row| row.players.clone()).collect()
}

async fn seated(app: &App, bots: &[&str]) -> Vec<String> {
    matches(app)
        .await
        .into_iter()
        .flat_map(|(a, b)| [a, b])
        .filter(|id| bots.contains(&id.as_str()))
        .collect()
}

/// A finished bot match the person conceded. Answers `(match id, the person's seat)`.
async fn concede_bot_match(app: &Arc<App>, person_id: &str) -> (String, PlayerId) {
    let row = fake_lock(app).await.tables.matches.last().cloned().expect("a bot match was started");
    let seat = if row.players.0 == person_id { PlayerId::P1 } else { PlayerId::P2 };
    let actor = app.matches.actor_for(app, &row.id).await.expect("the match's actor");
    let reply = actor.submit(seat, "concede-1".to_string(), from(json!({ "type": "concede" }))).await;
    assert_eq!(serde_json::to_value(&reply).expect("a reply")["type"], "ack", "the concession was refused");
    for _ in 0..10 {
        actor.idle().await;
        tokio::task::yield_now().await;
    }
    (row.id, seat)
}

async fn pass(ms: i64) {
    tokio::time::sleep(Duration::from_millis(u64::try_from(ms.max(0)).unwrap_or(0))).await;
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

/// #9854: the bot-fallback sweep keeps its one-query shape. Three waiting tickets past their
/// fallback, a free bot at each rating and no two tickets pairable with each other, so every ticket
/// reaches the fallback: one `results.recentOpponentsMany` serves all three and the per-ticket
/// `results.recentOpponents` never runs. Today's 59 calls in 17 transactions are the sweep's listing
/// (`tickets.listOpen` 1), the roster (`bots.list` 1, `presence.inSeries` 2, `battlegrounds.playing` 2,
/// `presence.inDuos` 1, `botPeople.termsOf` 1), the one batched opponent read, then three bot-match
/// starts (`matches.create`, `matches.modeOf`, `bots.getMany`, `botArena.matchesGet`,
/// `economy.cardPicks.get`, `economy.cardProficiency.get`, `economy.cosmetics.get`,
/// `lastBoards.sampleOthers`, `playerSettings.get`, `profiles.getMany`, `profiles.setInMatch`,
/// `tickets.claimForBot` 3 each, `lastBoards.get` and `seats.fence` 6 each, `profiles.inMatch` and the
/// kept `statsAnswers.get` once). A per-ticket opponent lookup adds three calls and fails the totals;
/// a change that needs a genuinely new read here updates the numbers with a line saying why.
const BOT_FALLBACK_SWEEP_CALLS: usize = 59;
const BOT_FALLBACK_SWEEP_BEGINS: usize = 17;

#[tokio::test(start_paused = true)]
async fn pins_the_bot_fallback_sweep_to_one_opponent_read() {
    let app = app_with_bots(true).await;
    // Ratings sit further than the fair gap apart, so no two waiting tickets pair with each other
    // and every ticket reaches the bot fallback.
    for rating in [1000.0, 2000.0, 3000.0] {
        new_bot(&app, BotSpec::rated(rating)).await;
        let (person, _) = new_person(&app, rating).await;
        ticket(&app, &person, rating, past_any_fallback(), "bo1").await;
    }
    fake_lock(&app).await.take_counts();
    let report = try_pair(&app).await.expect("a sweep pairs every waiting ticket");
    let (calls, begins) = fake_lock(&app).await.take_counts();
    assert_eq!(report.made, 3, "every waiting ticket met its bot");
    assert!(report.failed.is_empty(), "no start failed");
    assert_eq!(
        calls.values().sum::<usize>(),
        BOT_FALLBACK_SWEEP_CALLS,
        "store calls of a three-ticket bot-fallback sweep: {calls:?}"
    );
    assert_eq!(begins, BOT_FALLBACK_SWEEP_BEGINS, "transactions of a three-ticket bot-fallback sweep");
    assert_eq!(
        calls.get("results.recentOpponentsMany").copied().unwrap_or(0),
        1,
        "one batched opponent read serves the whole sweep: {calls:?}"
    );
    assert_eq!(
        calls.get("results.recentOpponents").copied().unwrap_or(0),
        0,
        "no per-ticket opponent read: {calls:?}"
    );
}

/// R639000: a seed whose bot, in p2, draws a rematch plan `wanted` holds.
fn seed_where(wanted: impl Fn(&RematchPlan) -> bool) -> String {
    (0..10_000)
        .map(|k| format!("seed-rematch-{k}"))
        .find(|seed| wanted(&rematch_plan(seed, PlayerId::P2, &BOT_REMATCH_FIT)))
        .expect("a seed whose bot plans so")
}

/// R639000: a ranked Bo1, `person` (p1) vs `bot` (p2) on `seed`, started as the fallback does.
async fn bot_match_on(app: &Arc<App>, person: &str, bot: &str, seed: &str) -> String {
    let match_id = next_id("match");
    app.matches
        .start(
            app,
            from(json!({
                "matchId": match_id,
                "seed": seed,
                "catalogVersion": app.catalog.version,
                "ranked": true,
                "seats": [
                    { "profileId": person, "player": "p1", "deck": deck(0) },
                    { "profileId": bot, "player": "p2", "deck": deck(1) },
                ],
            })),
        )
        .await
        .expect("the registry starts the match");
    match_id
}

async fn rematch_status(app: &Arc<App>, match_id: &str, token: &str) -> Value {
    let (status, _, body) =
        call(app, "GET", &format!("/api/matches/{match_id}/rematch"), Some(token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn offer_rematch(app: &Arc<App>, match_id: &str, token: &str) -> Value {
    let (status, _, body) = call(
        app,
        "POST",
        &format!("/api/matches/{match_id}/rematch"),
        Some(token),
        json!({ "stakes": STAKE_NORMAL }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body
}

#[test]
fn r1453_fallback_time_is_15_to_40_s_and_stable() {
    let mut seen_min = false;
    let mut seen_max = false;
    for k in 0..2_000 {
        let id = format!("00000000-0000-4000-8000-{k:012}");
        let seconds = fallback_seconds(&id);
        assert!(
            (BOT_FALLBACK_MIN_SECONDS..=BOT_FALLBACK_MAX_SECONDS).contains(&seconds),
            "{id}: {seconds} s"
        );
        assert_eq!(fallback_seconds(&id), seconds, "the same ticket, the same time");
        seen_min |= seconds == BOT_FALLBACK_MIN_SECONDS;
        seen_max |= seconds == BOT_FALLBACK_MAX_SECONDS;
    }
    assert!(seen_min && seen_max, "both ends of the range are drawn");
}

#[test]
fn r1453_no_client_can_work_out_the_fallback_time() {
    let span = i32::try_from(BOT_FALLBACK_MAX_SECONDS - BOT_FALLBACK_MIN_SECONDS + 1).expect("a small range");
    let from_the_id_alone = |id: &str| {
        BOT_FALLBACK_MIN_SECONDS
            + i64::from(jackioh_engine::Rng::new(&format!("{id}:bot-fallback"), 0).int(span))
    };
    let ids: Vec<String> = (0..2_000).map(|k| format!("00000000-0000-4000-8000-{k:012}")).collect();
    let guessed = ids.iter().filter(|id| fallback_seconds(id) == from_the_id_alone(id)).count();
    // A guess agrees one time in 26 by chance; near every time is a leak.
    assert!(guessed < ids.len() / 4, "{guessed} of {} guessed from the id alone", ids.len());
    // The server's key is what the time turns on.
    let differs = ids
        .iter()
        .filter(|id| fallback_seconds_keyed("key-a", id) != fallback_seconds_keyed("key-b", id))
        .count();
    assert!(differs > ids.len() / 2, "only {differs} times moved with the key");
}

#[tokio::test(start_paused = true)]
async fn r1453_no_bot_before_the_fallback_time() {
    let (app, person, _, bot) = even_pair().await;
    let id = next_id("ticket");
    let wait = fallback_seconds(&id) * MS_PER_SECOND;
    let early: Ticket = from(json!({
        "id": id,
        "profileId": person,
        "rating": 1000,
        "mode": "bo1",
        "deck": deck(0),
        "portrait": null,
        "trio": null,
        "catalogVersion": app.catalog.version,
        "enqueuedAt": now_ms() - (wait - MS_PER_SECOND),
        "status": "open",
        "matchId": null,
    }));
    q!(app, tickets_insert(&early));
    app.queue_presence.touch(&person, now_ms());
    assert!(!fallback_due(&early, now_ms()));

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert!(matches(&app).await.is_empty());

    tokio::time::advance(std::time::Duration::from_millis(1_000)).await;
    assert!(fallback_due(&early, now_ms()));
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&bot]).await, vec![bot.clone()]);
}

#[tokio::test(start_paused = true)]
async fn r897000_a_stale_ticket_seats_no_ladder_bot() {
    let (app, person, _, bot) = even_pair().await;
    let waiting = unheard_ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    // PREMISE: past its fallback time, so without presence the bot would seat it.
    assert!(fallback_due(&waiting, now_ms()));
    // Unheard from for a full window: the sweep cancels it before the fallback runs.
    tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    let held = q!(app, tickets_get(&waiting.id)).expect("the ticket");
    assert_eq!(serde_json::to_value(&held).expect("a ticket")["status"], "cancelled");
    assert!(matches(&app).await.is_empty());
    assert!(seated(&app, &[&bot]).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r9573000_no_recent_opponents_are_read_when_no_bot_is_free() {
    let (app, person, _, bot) = even_pair().await;
    unheard_ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    app.queue_presence.touch(&person, now_ms());
    let hold = async |game: Option<&str>| {
        let mut data = fake_lock(&app).await;
        let row = data.tables.profiles.iter_mut().find(|row| row.id == bot).expect("the bot");
        row.in_match_id = game.map(str::to_string);
    };
    let calls = record_calls(&app).await;
    let reads = |method: &str| {
        let calls = calls.lock().expect("the call log");
        calls.iter().filter(|call| *call == method).count()
    };

    hold(Some("another-game")).await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert_eq!(reads("results.recentOpponents"), 0);
    assert_eq!(reads("results.recentOpponentsMany"), 0);

    hold(None).await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(reads("results.recentOpponents"), 0);
    assert_eq!(reads("results.recentOpponentsMany"), 1);
    assert_eq!(seated(&app, &[&bot]).await, vec![bot.clone()]);
}

async fn held_ticket(app: &App, id: &str) -> Value {
    serde_json::to_value(q!(app, tickets_get(id)).expect("the ticket")).expect("a ticket")
}

// R8775000: a new server has heard nobody yet, so it sits a stale ticket out until its owner is heard.

/// An owner's ordinary signed-in request, which is what presence is read from.
async fn heard_from(app: &Arc<App>, token: &str) {
    let (status, _, me) = call(app, "GET", "/api/auth/me", Some(token), Value::Null).await;
    assert_eq!(status, 200, "{me}");
}

#[tokio::test(start_paused = true)]
async fn r8775000_a_new_server_seats_no_ladder_bot_for_an_unheard_ticket() {
    let (app, person, token, bot) = even_pair().await;
    let waiting = unheard_ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    // PREMISE: past its fallback time, on a server that has not listened one window.
    assert!(fallback_due(&waiting, now_ms()));
    assert!(!app.queue_presence.expiry_due(now_ms()));

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);

    assert_eq!(held_ticket(&app, &waiting.id).await["status"], "open");
    assert!(matches(&app).await.is_empty());
    assert!(seated(&app, &[&bot]).await.is_empty());

    heard_from(&app, &token).await;
    assert!(!app.queue_presence.expiry_due(now_ms()));
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&bot]).await, vec![bot.clone()]);
}

#[tokio::test(start_paused = true)]
async fn r8775000_a_new_server_starts_no_conquest_series_for_an_unheard_ticket() {
    let (app, person, token, bot) = even_pair().await;
    give_trio(&app, &bot).await;
    let waiting = unheard_conquest_ticket(&app, &person, 1000.0, past_any_fallback()).await;
    // PREMISE: past its fallback time, and the bot holds a trio, so only silence stops the series.
    assert!(fallback_due(&waiting, now_ms()));
    assert!(!app.queue_presence.expiry_due(now_ms()));

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);

    assert_eq!(held_ticket(&app, &waiting.id).await["status"], "open");
    assert!(fake_lock(&app).await.tables.series.is_empty());

    heard_from(&app, &token).await;
    assert!(!app.queue_presence.expiry_due(now_ms()));
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(fake_lock(&app).await.tables.series.len(), 1);
    assert_eq!(held_ticket(&app, &waiting.id).await["status"], "matched");
}

#[tokio::test(start_paused = true)]
async fn r8775000_an_owner_silent_through_the_window_is_canceled_and_meets_no_bot() {
    let (app, person, _, bot) = even_pair().await;
    let waiting = unheard_ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert!(!app.queue_presence.expiry_due(now_ms()));
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert_eq!(held_ticket(&app, &waiting.id).await["status"], "open");

    tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;
    assert!(app.queue_presence.expiry_due(now_ms()));
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);

    assert_eq!(held_ticket(&app, &waiting.id).await["status"], "cancelled");
    assert!(matches(&app).await.is_empty());
    assert!(seated(&app, &[&bot]).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r5159000_an_older_ticket_past_its_fallback_seats_no_ladder_bot() {
    let (app, person, token, bot) = even_pair().await;
    let waiting = ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    // The wait began before the patch (R5159000).
    restamp_older(&app, &waiting.id).await;
    // PREMISE: past its fallback time, so only the stamp keeps the bot from seating it.
    assert!(fallback_due(&waiting, now_ms()));
    assert!(!app.queue_presence.expiry_due(now_ms()));

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);

    assert_eq!(held_ticket(&app, &waiting.id).await["status"], "cancelled");
    assert!(matches(&app).await.is_empty());
    assert!(seated(&app, &[&bot]).await.is_empty());
    let held = q!(app, profiles_get_by_id(&person)).expect("the profile");
    assert_eq!(held.in_match_id, None);
    let (status, _, me) = call(&app, "GET", "/api/auth/me", Some(&token), Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(me["queued"], false);
}

#[tokio::test(start_paused = true)]
async fn r5159000_an_older_conquest_ticket_past_its_fallback_starts_no_series() {
    let (app, person, _, bot) = even_pair().await;
    give_trio(&app, &bot).await;
    let waiting = conquest_ticket(&app, &person, 1000.0, past_any_fallback()).await;
    restamp_older(&app, &waiting.id).await;
    assert!(fallback_due(&waiting, now_ms()));

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);

    assert_eq!(held_ticket(&app, &waiting.id).await["status"], "cancelled");
    assert!(fake_lock(&app).await.tables.series.is_empty());
    assert!(matches(&app).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r5159000_a_current_ticket_still_meets_its_bot_beside_an_older_one() {
    let app = app_with_bots(true).await;
    let (older_person, _) = new_person(&app, 1000.0).await;
    let (current_person, _) = new_person(&app, 1000.0).await;
    let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
    let older = ticket(&app, &older_person, 1000.0, past_any_fallback(), "bo1").await;
    let current = ticket(&app, &current_person, 1000.0, past_any_fallback(), "bo1").await;
    restamp_older(&app, &older.id).await;
    assert!(fallback_due(&older, now_ms()) && fallback_due(&current, now_ms()));

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);

    assert_eq!(held_ticket(&app, &older.id).await["status"], "cancelled");
    assert_eq!(held_ticket(&app, &current.id).await["status"], "matched");
    assert_eq!(seated(&app, &[&bot]).await, vec![bot.clone()]);
    let seated_people: Vec<String> = matches(&app)
        .await
        .into_iter()
        .flat_map(|(a, b)| [a, b])
        .filter(|id| id == &older_person || id == &current_person)
        .collect();
    assert_eq!(seated_people, vec![current_person.clone()]);
}

#[tokio::test(start_paused = true)]
async fn r897000_a_touched_ticket_still_meets_its_bot_past_the_fallback() {
    let (app, person, _, bot) = even_pair().await;
    let waiting = ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert!(fallback_due(&waiting, now_ms()));
    // Heard from now: live, though fallback-due and older than one window.
    tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;
    app.queue_presence.touch(&person, now_ms());

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&bot]).await, vec![bot.clone()]);
}

#[tokio::test(start_paused = true)]
async fn r1453_the_closest_free_scheduled_bot_pairs() {
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1000.0).await;
    let far_below = new_bot(&app, BotSpec::rated(900.0)).await;
    let closest = new_bot(&app, BotSpec::rated(1050.0)).await;
    let far_above = new_bot(&app, BotSpec::rated(1300.0)).await;
    let waiting = ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&far_below, &closest, &far_above]).await, vec![closest.clone()]);

    let row = fake_lock(&app).await.tables.matches[0].clone();
    let held = q!(app, tickets_get(&waiting.id)).expect("the ticket");
    assert_eq!(serde_json::to_value(&held).expect("a ticket")["status"], "matched");
    assert_eq!(held.match_id.as_deref(), Some(row.id.as_str()));
    assert_eq!(row.ranked, Some(true));
    for id in [&person, &closest] {
        let profile = q!(app, profiles_get_by_id(id)).expect("the profile");
        assert_eq!(profile.in_match_id.as_deref(), Some(row.id.as_str()));
    }
    let (person_deck, bot_deck) =
        if row.players.0 == person { (&row.decks.0, &row.decks.1) } else { (&row.decks.1, &row.decks.0) };
    assert_eq!(person_deck, &deck(0));
    assert_eq!(bot_deck, &deck(1));
}

#[tokio::test(start_paused = true)]
async fn r2778000_an_all_random_ticket_meets_the_bot_closest_on_the_all_random_ladder() {
    // Two bots, each near the player on one ladder and far on the other: All Random pairs with the one near
    // on All Random, Bo1 with the one near on Constructed.
    let app = app_with_bots(true).await;
    let close_on_random = new_bot(&app, BotSpec::rated(1400.0)).await;
    let close_on_constructed = new_bot(&app, BotSpec::rated(1050.0)).await;
    for (bot, rating) in [(&close_on_random, 1050.0), (&close_on_constructed, 1400.0)] {
        let mut row = q!(app, ranked_bot(bot, Ladder::Random)).expect("the bot's All Random rating");
        row.glicko.rating = rating;
        q!(app, ranked_put_bot(&row));
    }
    let (person, _) = new_person(&app, 1000.0).await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "random").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&close_on_random, &close_on_constructed]).await, vec![close_on_random.clone()]);

    let app = app_with_bots(true).await;
    let close_on_random = new_bot(&app, BotSpec::rated(1400.0)).await;
    let close_on_constructed = new_bot(&app, BotSpec::rated(1050.0)).await;
    for (bot, rating) in [(&close_on_random, 1050.0), (&close_on_constructed, 1400.0)] {
        let mut row = q!(app, ranked_bot(bot, Ladder::Random)).expect("the bot's All Random rating");
        row.glicko.rating = rating;
        q!(app, ranked_put_bot(&row));
    }
    let (person, _) = new_person(&app, 1000.0).await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(
        seated(&app, &[&close_on_random, &close_on_constructed]).await,
        vec![close_on_constructed.clone()]
    );
}

#[tokio::test(start_paused = true)]
async fn r2778000_a_new_bot_starts_both_ladders_at_its_seed_rating() {
    let app = app_with_bots(true).await;
    let bot = new_bot(&app, BotSpec::rated(1234.0)).await;
    for ladder in Ladder::ALL {
        let row = q!(app, ranked_bot(&bot, ladder)).expect("a rating on each ladder");
        assert_eq!(row.glicko.rating, 1234.0, "{}", ladder.as_str());
    }
    let listed = q!(app, bots_list());
    let row = listed.iter().find(|row| row.profile_id == bot).expect("the bot");
    assert_eq!((row.rating, row.random_rating), (1234.0, 1234.0));
}

#[tokio::test(start_paused = true)]
async fn r1989000_the_seed_coin_seats_the_person_and_the_bot() {
    // A bot pairing's seats are the seed's coin, in either order, each side playing its own deck.
    let app = app_with_bots(true).await;
    for round in 0..8 {
        let (person, _) = new_person(&app, 1000.0).await;
        let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
        let mode = if round % 2 == 0 { "bo1" } else { "random" };
        ticket(&app, &person, 1000.0, past_any_fallback(), mode).await;
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1, "round {round}");
        let row = fake_lock(&app).await.tables.matches.last().cloned().expect("a match");
        let person_is_p1 = seat_coin_p1_first(&row.seed);
        let expected =
            if person_is_p1 { (person.clone(), bot.clone()) } else { (bot.clone(), person.clone()) };
        assert_eq!(row.players, expected, "round {round} ({mode})");
        // A Bo1 seat plays its own deck, whichever seat it got (All Random's dealt decks: R258's tests).
        if mode == "bo1" {
            let person_deck = if person_is_p1 { &row.decks.0 } else { &row.decks.1 };
            let bot_deck = if person_is_p1 { &row.decks.1 } else { &row.decks.0 };
            assert_eq!(person_deck, &deck(0), "round {round} ({mode})");
            assert_eq!(bot_deck, &deck(1), "round {round} ({mode})");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn r1453_a_human_inside_the_window_pairs_first() {
    let app = app_with_bots(true).await;
    let (a, _) = new_person(&app, 1000.0).await;
    let (b, _) = new_person(&app, 1010.0).await;
    let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
    ticket(&app, &a, 1000.0, past_any_fallback(), "bo1").await;
    ticket(&app, &b, 1010.0, past_any_fallback(), "bo1").await;

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let pairs = matches(&app).await;
    assert_eq!(pairs.len(), 1);
    let (p1, p2) = &pairs[0];
    let mut players = vec![p1.clone(), p2.clone()];
    players.sort();
    let mut people = vec![a.clone(), b.clone()];
    people.sort();
    assert_eq!(players, people, "the two people pair with each other");
    assert!(seated(&app, &[&bot]).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r641000_a_conquest_ticket_pairs_with_a_bot_holding_a_trio() {
    let (app, person, _, bot) = even_pair().await;
    let conquest = conquest_ticket(&app, &person, 1000.0, past_any_fallback()).await;
    assert!(fallback_due(&conquest, now_ms()), "a Conquest ticket falls back too");
    // A bot with no trio dealt for this catalog plays no Conquest.
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert!(fake_lock(&app).await.tables.series.is_empty());

    let trio = give_trio(&app, &bot).await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let made = fake_lock(&app).await.tables.series.clone();
    assert_eq!(made.len(), 1);
    let series = &made[0];
    // R1989000: sides index 0 is the coin winner; each side carries its own trio. Ranked (R604), on game 1's
    // pick.
    let person_is_p1 = seat_coin_p1_first(&series.seed_base);
    let (p1, p2) = if person_is_p1 { (person.clone(), bot.clone()) } else { (bot.clone(), person.clone()) };
    assert_eq!(series.sides.0.profile_id, p1);
    assert_eq!(series.sides.1.profile_id, p2);
    let (p1_trio, p2_trio) = if person_is_p1 {
        (conquest.trio.as_ref(), Some(&trio))
    } else {
        (Some(&trio), conquest.trio.as_ref())
    };
    assert_eq!(Some(&series.sides.0.trio), p1_trio);
    assert_eq!(Some(&series.sides.1.trio), p2_trio);
    assert_eq!(series.ranked, Some(true));
    assert_eq!(series.status, SeriesStatus::Picking);
    assert!(series.games.is_empty());
    assert!(matches(&app).await.is_empty(), "no game starts before both have picked");
    let held = q!(app, tickets_get(&conquest.id)).expect("the ticket");
    assert_eq!(serde_json::to_value(&held).expect("a ticket")["status"], "matched");
    assert_eq!(held.match_id.as_deref(), Some(series.next_match_id.as_str()));
    for id in [&person, &bot] {
        let profile = q!(app, profiles_get_by_id(id)).expect("the profile");
        assert_eq!(profile.in_match_id, None, "{id} is in no match");
    }

    let free = new_bot(&app, BotSpec::rated(1000.0)).await;
    let (other, _) = new_person(&app, 1000.0).await;
    ticket(&app, &other, 1000.0, past_any_fallback(), "random").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&bot, &free]).await, vec![free.clone()]);
}

#[tokio::test(start_paused = true)]
async fn r641000_a_bot_in_a_series_is_seated_nowhere_else_until_it_ends() {
    let (app, person, token, bot) = even_pair().await;
    give_trio(&app, &bot).await;
    conquest_ticket(&app, &person, 1000.0, past_any_fallback()).await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let series_id = fake_lock(&app).await.tables.series[0].id.clone();

    // Between games the series holds the bot: a Bo1 ticket past its fallback, that bot the only one, waits
    // on.
    let (other, _) = new_person(&app, 1000.0).await;
    ticket(&app, &other, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert!(matches(&app).await.is_empty());

    series_post(&app, &series_id, "forfeit", &token, json!({})).await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let row = fake_lock(&app).await.tables.matches.last().cloned().expect("a match");
    let other_is_p1 = seat_coin_p1_first(&row.seed);
    let expected = if other_is_p1 { (other.clone(), bot.clone()) } else { (bot.clone(), other.clone()) };
    assert_eq!(matches(&app).await, vec![expected]);
}

#[tokio::test(start_paused = true)]
async fn r641000_the_sweeper_makes_the_bot_s_pick_after_its_delay() {
    let (app, person, token, bot) = even_pair().await;
    let trio = give_trio(&app, &bot).await;
    conquest_ticket(&app, &person, 1000.0, past_any_fallback()).await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let opened = fake_lock(&app).await.tables.series[0].clone();

    // The person picks; the bot's pick is not in yet. R1989000: the bot's delay, pick and slot read its own
    // seat.
    let bot_player = if opened.sides.0.profile_id == bot { PlayerId::P1 } else { PlayerId::P2 };
    let view = series_post(&app, &opened.id, "pick", &token, json!({ "slot": 0, "gameNo": 1 })).await;
    assert_eq!(view["opponent"]["picked"], json!(false), "{view}");
    let due = pick_due_at(&opened, bot_player).expect("a pick phase");
    let wanted = pick_slot(&opened, bot_player, &app.catalog.defs).expect("a pick");

    tokio::time::advance(Duration::from_millis(u64::try_from(due - 1 - now_ms()).expect("a wait"))).await;
    let swept = sweep_series(&app).await.expect("a sweep");
    assert!(swept.bot_picked.is_empty(), "{swept:?}");
    let waiting = q!(app, series_get(&opened.id)).expect("the series");
    assert_eq!(waiting.status, SeriesStatus::Picking);
    let bot_pick = if bot_player == PlayerId::P1 { waiting.sides.0.pick } else { waiting.sides.1.pick };
    assert_eq!(bot_pick, None);

    tokio::time::advance(Duration::from_millis(1)).await;
    let swept = sweep_series(&app).await.expect("a sweep");
    assert_eq!(swept.bot_picked, vec![opened.id.clone()]);
    let begun = q!(app, series_get(&opened.id)).expect("the series");
    assert_eq!(begun.status, SeriesStatus::Playing);
    let wanted_slot = i64::try_from(wanted).expect("a slot");
    let expected_slots = if begun.sides.0.profile_id == person { (0, wanted_slot) } else { (wanted_slot, 0) };
    assert_eq!(begun.games[0].slots, expected_slots);
    // R335's alternation puts series p1 first, whoever the coin seated there.
    let row = fake_lock(&app).await.tables.matches.last().cloned().expect("game 1 started");
    assert_eq!(row.id, begun.next_match_id);
    assert_eq!(row.players, (begun.sides.0.profile_id.clone(), begun.sides.1.profile_id.clone()));
    let decks = [&trio.decks.0, &trio.decks.1, &trio.decks.2];
    let bot_deck = if bot_player == PlayerId::P1 { &row.decks.0 } else { &row.decks.1 };
    assert_eq!(bot_deck, &decks[wanted].cards);
    assert_eq!(row.ranked, Some(true));
}

#[tokio::test(start_paused = true)]
async fn r641000_a_ranked_series_against_a_bot_is_rated_once_when_it_ends() {
    let app = app_with_bots(true).await;
    let (person, token, bot, series_id) = series_in_game_1(&app).await;
    let person_before = q!(app, profiles_get_by_id(&person)).expect("the person").rating;
    let bot_before = q!(app, ranked_bot(&bot, Ladder::Constructed)).expect("the bot's rating");

    // The person concedes game 1: recorded, rates nothing (R262).
    let (game_1, _) = concede_bot_match(&app, &person).await;
    assert!(fake_lock(&app).await.tables.rated_games.is_empty(), "a series game is not rated");
    let result = q!(app, results_get_by_match(&game_1)).expect("game 1's result");
    assert_eq!(result.rating_before, result.rating_after);
    assert_eq!(q!(app, profiles_get_by_id(&person)).expect("the person").rating, person_before);
    assert_eq!(q!(app, ranked_bot(&bot, Ladder::Constructed)), Some(bot_before.clone()));
    let between = q!(app, series_get(&series_id)).expect("the series");
    assert_eq!(between.status, SeriesStatus::Picking, "game 2's pick phase");
    let bot_wins =
        if between.sides.0.profile_id == bot { between.sides.0.wins } else { between.sides.1.wins };
    assert_eq!(bot_wins, 1);

    // A forfeit between games rates the series once (R262, R604), the bot's side as a bot (R610, R611).
    series_post(&app, &series_id, "forfeit", &token, json!({})).await;
    let rated = fake_lock(&app).await.tables.rated_games.clone();
    assert_eq!(rated.len(), 1, "one rated game for the series");
    let game = serde_json::to_value(&rated[0]).expect("a rated game");
    assert_eq!(game["kind"], "series", "{game}");
    assert_eq!(game["id"], series_id.as_str(), "{game}");
    // R1989000: rated sides follow the series seats.
    let ended = q!(app, series_get(&series_id)).expect("the ended series");
    let bot_side = usize::from(ended.sides.0.profile_id != bot);
    let person_side = 1 - bot_side;
    assert_eq!(game["sides"][person_side]["profileId"], person.as_str(), "{game}");
    assert_eq!(game["sides"][person_side]["pilot"], "human", "{game}");
    assert_eq!(game["sides"][bot_side]["botId"], bot.as_str(), "{game}");
    assert_eq!(game["sides"][bot_side]["pilot"], "ai", "{game}");
    let bot_after = q!(app, ranked_bot(&bot, Ladder::Constructed)).expect("the bot's rating");
    assert_eq!(bot_after.games, bot_before.games + 1);
    assert!(bot_after.glicko.rating > bot_before.glicko.rating, "the bot took the series");
    assert!(
        q!(app, profiles_get_by_id(&person)).expect("the person").rating < person_before,
        "the person lost it"
    );
    let season = season_id_of(jackioh_cards::catalog_version());
    for id in [&person, &bot] {
        let rank = q!(app, ranked_rank(&season, id, Ladder::Constructed)).expect("a season row");
        assert_eq!(rank.games, 1, "{id}");
    }
}

#[tokio::test(start_paused = true)]
async fn r641000_a_series_game_s_bot_draws_no_rematch_plan() {
    let app = app_with_bots(true).await;
    let (person, _, bot, _) = series_in_game_1(&app).await;
    let game_1 = fake_lock(&app).await.tables.matches.last().cloned().expect("game 1 started");
    let bot_player = if game_1.players.0 == bot { PlayerId::P1 } else { PlayerId::P2 };
    let actor = app.matches.actor_for(&app, &game_1.id).await.expect("game 1's actor");
    assert!(actor.presence()[bot_player], "the bot is on its game while it goes on");

    // A series game offers no rematch (R672): the next pick phase comes next.
    concede_bot_match(&app, &person).await;
    assert!(!actor.presence()[bot_player], "the bot lingers on a series game");
}

#[tokio::test(start_paused = true)]
async fn r1453_recent_retired_off_schedule_and_busy_bots_are_skipped() {
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1000.0).await;
    let now = now_ms();
    let hour = hour_of(now);

    let recent = new_bot(&app, BotSpec::rated(1000.0)).await;
    let retired = new_bot(&app, BotSpec::rated(1001.0)).await;
    let off_schedule = new_bot(
        &app,
        BotSpec { rating: 1002.0, schedule: Some(((hour + 2).rem_euclid(24), 20)), decks: true },
    )
    .await;
    let busy = new_bot(&app, BotSpec::rated(1003.0)).await;
    let deckless = new_bot(&app, BotSpec { rating: 1004.0, schedule: None, decks: false }).await;
    // R1454: decks dealt for a stale catalog seat it in no Bo1.
    let stale_decks = new_bot(&app, BotSpec::rated(1005.0)).await;
    let older: Vec<BotDeck> = vec![from(json!({ "cards": deck(1), "portrait": "vanilla" }))];
    q!(app, bots_set_decks(&stale_decks, &older, "an-older-catalog"));
    let far = new_bot(&app, BotSpec::rated(1150.0)).await;

    let played = next_id("played");
    {
        let mut data = fake_lock(&app).await;
        data.tables.results.push(from(json!({
            "matchId": played,
            "players": [person, recent],
            "winnerProfileId": person,
            "reason": "concede",
            "turns": 3,
            "endedAt": now - 60_000,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        })));
    }
    const { assert!(BOT_RECENT_OPPONENTS >= 1) };
    q!(app, bots_set_retired(&retired, Some(now)));
    q!(app, profiles_set_in_match(&busy, Some("another-match")));

    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(
        seated(&app, &[&recent, &retired, &off_schedule, &busy, &deckless, &stale_decks, &far]).await,
        vec![far.clone()]
    );
}

/// The nearest bot sits in a Battlegrounds lobby: a duel takes the next, rather than ask for that one every sweep.
#[tokio::test(start_paused = true)]
async fn r9257000_a_duel_passes_over_a_bot_in_a_lobby() {
    use jackioh_server::battlegrounds::{Player, start_game};
    let app = app_with_bots(true).await;
    let (near, next) = (grinder(&app, 1000.0).await, new_bot(&app, BotSpec::rated(1100.0)).await);
    let (lobbied, _) = new_person(&app, 1000.0).await;
    let seats = vec![
        Player::Person { profile_id: lobbied, name: "A".to_string() },
        Player::Bot { profile_id: Some(near.clone()), name: "B".to_string(), strength: 1 },
    ];
    start_game(&app, seats, |taken| panic!("free: {taken:?}")).await.expect("a lobby");
    // No match between two bots seats it either.
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None);

    let (person, _) = new_person(&app, 1000.0).await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&near, &next]).await, [next]);
}

#[tokio::test(start_paused = true)]
async fn r1453_a_start_that_fails_lets_the_bot_go() {
    let (app, person, _, bot) = even_pair().await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    // The claim put the bot in the match; the player's in-match write fails.
    let refused = Arc::new(AtomicBool::new(false));
    let once = Arc::clone(&refused);
    fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
        if method == "profiles.setInMatch" && !once.swap(true, Ordering::SeqCst) {
            return Err(StoreError::Other(format!("{method} refused by the test")));
        }
        Ok(())
    }));
    let report = try_pair(&app).await.expect("a sweep carries on");
    assert_eq!(report.made, 0);
    assert_eq!(report.failed.len(), 1);
    assert!(refused.load(Ordering::SeqCst), "the write after the claim was refused");
    fake_lock(&app).await.on_call = None;

    let bots = q!(app, bots_list());
    assert_eq!(bots.len(), 1);
    assert_eq!(bots[0].profile_id, bot);
    assert_eq!(bots[0].in_match_id, None, "the bot is free again");
    let profile = q!(app, profiles_get_by_id(&person)).expect("the person");
    assert_eq!(profile.in_match_id, None);
    assert!(matches(&app).await.is_empty(), "no match started");
}

#[tokio::test(start_paused = true)]
async fn r5351000_a_queued_player_paired_with_a_ladder_bot_is_not_flagged_while_the_statistics_load() {
    let (app, person, _, bot) = even_pair().await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    let sample = sample_at_first_load(&app, &[person.as_str(), bot.as_str()]).await;

    let report = try_pair(&app).await.expect("a sweep");
    stop_sampling(&app).await;

    assert_eq!(
        sample.lock().expect("the sample").clone(),
        Some(LoadSample { open_tickets: 1, flagged: 0, seated: 0, claimed_rooms: 0 }),
        "at the load's first read the ticket is open and neither seat is flagged or held",
    );
    assert_eq!(report.made, 1);
    let person_row = q!(app, profiles_get_by_id(&person)).expect("the person");
    let game = person_row.in_match_id.expect("the person is in a game");
    let bots = q!(app, bots_list());
    assert_eq!(bots[0].in_match_id.as_deref(), Some(game.as_str()));
    assert!(app.matches.has(&game), "the match is running");
    assert_eq!(matches(&app).await.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn r9575000_a_player_paired_with_a_ladder_bot_joins_while_the_match_starts() {
    let (app, person, token, _) = even_pair().await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    let held = hold_after(&app, "profiles.setInMatch", 1).await;
    let sweeper = Arc::clone(&app);
    let sweep = tokio::spawn(async move { try_pair(&sweeper).await.map(|report| report.made) });
    held.reached.notified().await;
    let game = q!(app, profiles_get_by_id(&person)).and_then(|row| row.in_match_id).expect("the flag");
    assert_waits_for_the_start(&app, &held, &game, MatchCredential::Bearer(Some(token))).await;
    assert_eq!(sweep.await.expect("the sweep ends").expect("a sweep"), 1);
}

#[tokio::test(start_paused = true)]
async fn r1453_above_the_strongest_bot_gets_none() {
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1500.0).await;
    new_bot(&app, BotSpec::rated(1100.0)).await;
    new_bot(&app, BotSpec::rated(1200.0)).await;
    ticket(&app, &person, 1500.0, 10 * past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert!(matches(&app).await.is_empty());

    // A retired bot rated above the player does not count as the strongest.
    let strong = new_bot(&app, BotSpec::rated(1600.0)).await;
    q!(app, bots_set_retired(&strong, Some(now_ms())));
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
}

/// R748000: one fresh bot at each seed rating, as the pool seeds it; answers the ids.
async fn seeded_pool(app: &App) -> Vec<String> {
    let mut ids = Vec::new();
    for seed in BOT_SEED_RATINGS {
        ids.push(new_bot(app, BotSpec::rated(seed)).await);
    }
    ids
}

/// R748000, R1453: the ceiling gate. A person rated above the strongest of `BOT_SEED_RATINGS` is never given
/// a bot; one rated at it is.
#[tokio::test(start_paused = true)]
async fn r748000_the_strongest_seed_is_the_ceiling() {
    let top = BOT_SEED_RATINGS.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let strongest = BOT_SEED_RATINGS.iter().position(|seed| *seed == top).expect("a highest seed");

    let app = app_with_bots(true).await;
    seeded_pool(&app).await;
    let (above, _) = new_person(&app, top + 1.0).await;
    ticket(&app, &above, top + 1.0, 10 * past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert!(matches(&app).await.is_empty(), "no match started");

    let app = app_with_bots(true).await;
    let pool = seeded_pool(&app).await;
    let (level, _) = new_person(&app, top).await;
    ticket(&app, &level, top, 10 * past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let ids: Vec<&str> = pool.iter().map(String::as_str).collect();
    assert_eq!(seated(&app, &ids).await, vec![pool[strongest].clone()]);
}

#[test]
fn r1453_ladder_bots_takes_on_or_off() {
    let env_of = |value: Option<&str>| {
        let mut source: IndexMap<String, String> = IndexMap::new();
        source.insert("E2E".to_string(), "1".to_string());
        source.insert("NODE_ENV".to_string(), "test".to_string());
        if let Some(value) = value {
            source.insert("LADDER_BOTS".to_string(), value.to_string());
        }
        load_server_env(&source)
    };
    let on = |value: Option<&str>| env_of(value).expect("a valid environment").ladder_bots;
    assert!(!on(None), "off unless it is set");
    assert!(!on(Some("")));
    assert!(!on(Some("off")));
    assert!(on(Some("on")));
    let refused = format!("{:#}", env_of(Some("yes")).expect_err("only on or off"));
    assert!(
        refused.contains("LADDER_BOTS") && refused.contains("'on'") && refused.contains("'off'"),
        "{refused}"
    );
    assert!(SERVER_ONLY_ENV_VARS.contains(&"LADDER_BOTS"));
}

#[tokio::test(start_paused = true)]
async fn r1453_ladder_bots_off_seats_none() {
    let app = app_with_bots(false).await;
    assert!(!app.env.ladder_bots);
    let (person, _) = new_person(&app, 1000.0).await;
    new_bot(&app, BotSpec::rated(1000.0)).await;
    ticket(&app, &person, 1000.0, 10 * past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert!(matches(&app).await.is_empty());
}

/// The reads of bots while `match_id` is started by `bot_match_on`, then while it is rebuilt: each as
/// `(bots.list, bots.getMany)`.
async fn bot_reads(app: &Arc<App>, p1: &str, p2: &str) -> [(usize, usize); 2] {
    let calls = record_calls(app).await;
    let taken = || {
        let mut log = calls.lock().expect("the log");
        let count = |name: &str| log.iter().filter(|call| *call == name).count();
        let reads = (count("bots.list"), count("bots.getMany"));
        log.clear();
        reads
    };
    let match_id = bot_match_on(app, p1, p2, "seed-bot-reads").await;
    let started = taken();
    app.matches.stop(&match_id).await;
    taken();
    app.matches.actor_for(app, &match_id).await.expect("the match is rebuilt");
    [started, taken()]
}

#[tokio::test(start_paused = true)]
async fn a_game_against_a_ladder_bot_reads_that_bot_and_not_the_pool() {
    let (app, person, _, bot) = even_pair().await;
    seeded_pool(&app).await;
    assert_eq!(bot_reads(&app, &person, &bot).await, [(0, 1), (0, 1)], "a start, then a rebuild");

    // Two bots are one read between them.
    let first = new_bot(&app, BotSpec::rated(1000.0)).await;
    let second = new_bot(&app, BotSpec::rated(1100.0)).await;
    assert_eq!(bot_reads(&app, &first, &second).await, [(0, 1), (0, 1)], "a start, then a rebuild");
}

#[tokio::test(start_paused = true)]
async fn a_game_between_two_people_reads_no_bot() {
    let app = app_with_bots(true).await;
    seeded_pool(&app).await;
    let (first, _) = new_person(&app, 1000.0).await;
    let (second, _) = new_person(&app, 1000.0).await;
    assert_eq!(bot_reads(&app, &first, &second).await, [(0, 0), (0, 0)], "a start, then a rebuild");
}

#[tokio::test(start_paused = true)]
async fn r1451_the_bot_side_is_ai_and_the_human_side_counts() {
    let (app, person, _, bot) = even_pair().await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let (match_id, seat) = concede_bot_match(&app, &person).await;

    let record = fake_lock(&app)
        .await
        .tables
        .game_records
        .iter()
        .find(|record| record.id == match_id)
        .cloned()
        .expect("the bot game was recorded");
    let record = serde_json::to_value(&record).expect("a record");
    assert_eq!(record["source"], "live");
    assert_eq!(record["pilots"][seat.as_str()], "human");
    assert_eq!(record["pilots"][seat.opponent().as_str()], "ai");

    let rated = fake_lock(&app).await.tables.rated_games.clone();
    let rated = serde_json::to_value(&rated).expect("rated games");
    let text = rated.to_string();
    assert!(text.contains(&person) && text.contains(&bot), "{text}");
}

#[tokio::test]
async fn r807000_public_stats_split_human_bot_and_merged_and_display_merged() {
    let app = app_with_bots(true).await;
    let patch = jackioh_cards::catalog_version().to_string();
    let seat = |deck: &[&str]| json!({ "deck": deck, "opening": [], "drawn": deck, "played": deck, "playedTurns": [1, 2] });
    let record: jackioh_engine::GameRecord = from(json!({
        "id": "bot-game-1",
        "source": "live",
        "mode": "bo1",
        "patch": patch,
        "pilots": { "p1": "human", "p2": "ai" },
        "game": {
            "first": "p1",
            "winner": "p2",
            "reason": "hero-death",
            "turns": 7,
            "seats": {
                "p1": seat(&["core-001", "core-002"]),
                "p2": seat(&["core-003", "core-004"]),
            }
        }
    }));
    q!(app, game_records_insert(&record));

    let games_of = |data: &Value, id: &str| {
        data["cards"]
            .as_array()
            .and_then(|cards| cards.iter().find(|card| card["id"] == id))
            .map_or(json!(0), |card| card["games"].clone())
    };
    let (status, _, data) = call(&app, "GET", "/api/stats/cards", None, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(data["gate"]["liveGames"], json!(1));
    assert_eq!(data["pilot"], json!("merged"));
    assert_eq!(games_of(&data, "core-001"), json!(1));
    assert_eq!(games_of(&data, "core-003"), json!(1));

    let (status, _, data) = call(&app, "GET", "/api/stats/cards?pilot=human", None, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(data["pilot"], json!("human"));
    assert_eq!(games_of(&data, "core-001"), json!(1));
    assert_eq!(games_of(&data, "core-003"), json!(0));

    let (status, _, data) = call(&app, "GET", "/api/stats/cards?pilot=ai", None, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(data["pilot"], json!("ai"));
    assert_eq!(games_of(&data, "core-001"), json!(0));
    assert_eq!(games_of(&data, "core-003"), json!(1));

    let (status, _, card) = call(&app, "GET", "/api/stats/cards/core-003", None, Value::Null).await;
    assert_eq!(status, 200);
    assert!(card.to_string().contains("\"games\":1"), "{card}");
    let (status, _, card) =
        call(&app, "GET", "/api/stats/cards/core-003?pilot=human", None, Value::Null).await;
    assert_eq!(status, 200);
    assert!(!card.to_string().contains("\"games\":1"), "the bot's card drew a human-side game: {card}");
}

#[tokio::test(start_paused = true)]
async fn r1452_no_read_tells_a_bot_seat() {
    let (app, person, token, bot) = even_pair().await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let row = fake_lock(&app).await.tables.matches[0].clone();

    let ranks =
        api_expect(200, &app, "GET", &format!("/api/matches/{}/ranks", row.id), &token, Value::Null).await;
    let (bot_seat, person_seat) = if row.players.0 == bot { ("p1", "p2") } else { ("p2", "p1") };
    let shown = &ranks["seats"][bot_seat];
    assert_eq!(shown["profileId"], bot.as_str());
    assert!(shown["username"].is_string(), "the bot has a username like anyone: {shown}");
    assert_eq!(shown["rank"], ranks["seats"][person_seat]["rank"], "{ranks}");

    // R672: while the game goes on the bot is on the match, with no socket.
    let rematch_path = format!("/api/matches/{}/rematch", row.id);
    let rematch = api_expect(200, &app, "GET", &rematch_path, &token, Value::Null).await;
    assert_eq!(rematch["opponentHere"], json!(true), "{rematch}");

    let mut bodies = vec![ranks, rematch];
    for path in ["/api/ranked", "/api/leaderboard", "/api/stats/cards", "/api/auth/me"] {
        let (status, _, body) = call(&app, "GET", path, Some(&token), Value::Null).await;
        assert_eq!(status, 200, "{path}: {body}");
        bodies.push(body);
    }
    for body in bodies {
        let text = body.to_string();
        // R807000: the stats reads name their merged split, the same for any seat; a split value would be the
        // tell.
        for tell in ["\"kind\"", "\"pilot\":\"ai\"", "\"pilot\":\"human\"", "srv-bot", "\"bot\"", "ladderBot"]
        {
            assert!(!text.contains(tell), "{tell} in {text}");
        }
    }

    // R639000: after the end the bot stays a while, as a person on the death screen, then reads as gone.
    concede_bot_match(&app, &person).await;
    let rematch = api_expect(200, &app, "GET", &rematch_path, &token, Value::Null).await;
    assert_eq!(rematch["opponentHere"], json!(true), "{rematch}");
    pass(BOT_REMATCH_LINGER_MAX_MS + 1).await;
    let rematch = api_expect(200, &app, "GET", &rematch_path, &token, Value::Null).await;
    assert_eq!(rematch["opponentHere"], json!(false), "{rematch}");
}

#[tokio::test(start_paused = true)]
async fn r640000_a_bot_in_mythic_shows_mythic_grape_while_jlorious_has_room() {
    // Jlorious is people's (R640000): a bot rated above them all is Mythic Grape, and Jlorious lists the
    // people alone.
    const PEOPLE_IN_MYTHIC: usize = 3;
    const { assert!(PEOPLE_IN_MYTHIC < JLORIOUS_SIZE) };
    let app = app_with_bots(true).await;
    let season = season_id_of(jackioh_cards::catalog_version());
    let mythic = GrapeTier::Mythic as i32;
    let mythic_row = |id: &str| {
        let mut rank = fresh_rank(&season, id, 0);
        rank.games = RANK_PLACEMENT_GAMES;
        rank.ladder = Some(tier_bottom(mythic));
        rank.floor = mythic;
        rank.peak_ladder = rank.ladder;
        rank
    };
    let mut people = Vec::new();
    for _ in 0..PEOPLE_IN_MYTHIC {
        let id = next_id("mythic");
        fake_lock(&app).await.seed_profile(json!({ "id": id, "status": "active", "rating": 1000 }));
        q!(app, ranked_put_rank(&mythic_row(&id)));
        people.push(id);
    }
    // Ties list by profile id as text (`ladder.rs`): `mythic-100` before `mythic-98`.
    people.sort();
    let (person, token) = new_person(&app, 1000.0).await;
    let bot = new_bot(&app, BotSpec::rated(3000.0)).await;
    q!(app, ranked_put_rank(&mythic_row(&bot)));
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let row = fake_lock(&app).await.tables.matches[0].clone();
    let ranks =
        api_expect(200, &app, "GET", &format!("/api/matches/{}/ranks", row.id), &token, Value::Null).await;
    let bot_seat = if row.players.0 == bot { "p1" } else { "p2" };
    assert_eq!(ranks["seats"][bot_seat]["rank"]["tier"], "mythic", "{ranks}");

    let listed = api_expect(200, &app, "GET", "/api/leaderboard", &token, Value::Null).await;
    let jlorious: Vec<Value> = listed["jlorious"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|place| place["profileId"].clone())
        .collect();
    assert_eq!(jlorious, people.iter().map(|id| json!(id)).collect::<Vec<_>>(), "{listed}");
}

#[tokio::test(start_paused = true)]
async fn r640001_past_the_gap_a_far_person_is_not_paired_and_the_near_one_gets_a_bot() {
    // Two people 500 apart, both waited 120 s: the window stops at MAX_FAIR_GAP, so the one near a bot gets
    // it and the other (above every bot, R1453) waits.
    const WAITED_MS: i64 = 120 * MS_PER_SECOND;
    const {
        assert!(1500 - 1000 > MAX_FAIR_GAP);
        assert!(WAITED_MS > RATING_WINDOW_FULL_AFTER_SECONDS * MS_PER_SECOND);
        assert!(WAITED_MS > (BOT_FALLBACK_MAX_SECONDS + 1) * MS_PER_SECOND);
    };
    let app = app_with_bots(true).await;
    let (near, _) = new_person(&app, 1000.0).await;
    let (far, _) = new_person(&app, 1500.0).await;
    let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
    ticket(&app, &near, 1000.0, WAITED_MS, "bo1").await;
    let waiting = ticket(&app, &far, 1500.0, WAITED_MS, "bo1").await;

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let row = fake_lock(&app).await.tables.matches.last().cloned().expect("a match");
    let near_is_p1 = seat_coin_p1_first(&row.seed);
    let expected = if near_is_p1 { (near.clone(), bot.clone()) } else { (bot.clone(), near.clone()) };
    assert_eq!(matches(&app).await, vec![expected]);
    let held = q!(app, tickets_get(&waiting.id)).expect("the ticket");
    assert_eq!(serde_json::to_value(&held).expect("a ticket")["status"], "open");
}

#[tokio::test(start_paused = true)]
async fn r639000_a_bot_accepts_a_rematch_when_its_plan_says_and_plays_it() {
    let (app, person, token, bot) = even_pair().await;
    let seed = seed_where(|plan| plan.accepts && !plan.offers);
    let plan = rematch_plan(&seed, PlayerId::P2, &BOT_REMATCH_FIT);
    let finished = bot_match_on(&app, &person, &bot, &seed).await;
    concede_bot_match(&app, &person).await;

    let offered = offer_rematch(&app, &finished, &token).await;
    assert!(offered["matchId"].is_null(), "{offered}");
    pass(plan.reply_ms - 1).await;
    let waiting = rematch_status(&app, &finished, &token).await;
    assert!(waiting["matchId"].is_null(), "{waiting}");
    assert!(waiting["opponentOffer"].is_null(), "{waiting}");
    pass(1).await;
    let made = rematch_status(&app, &finished, &token).await;
    let rematch = made["matchId"].as_str().expect("the rematch was made").to_string();
    assert_eq!(made["opponentOffer"], json!(STAKE_NORMAL), "{made}");

    // R1989000: the rematch swaps the seats, ranked as the first; the bot is claimed for it.
    let row = fake_lock(&app)
        .await
        .tables
        .matches
        .iter()
        .find(|row| row.id == rematch)
        .cloned()
        .expect("the rematch's row");
    assert_eq!(row.players, (bot.clone(), person.clone()));
    assert_eq!(row.ranked, Some(true));
    let bots = q!(app, bots_list());
    assert_eq!(bots[0].in_match_id.as_deref(), Some(rematch.as_str()));
    let actor = app.matches.actor_for(&app, &rematch).await.expect("the rematch's actor");
    let mut mulliganed = false;
    for _ in 0..200 {
        actor.idle().await;
        let log = q!(app, matches_actions(&rematch));
        if log.iter().any(|row| {
            row.action.player_id == PlayerId::P1
                && row.action.nonce.starts_with("srv-bot-")
                && serde_json::to_value(&row.action).is_ok_and(|action| action["type"] == "mulligan")
        }) {
            mulliganed = true;
            break;
        }
        pass(250).await;
    }
    assert!(mulliganed, "the bot never moved in its rematch");
}

#[tokio::test(start_paused = true)]
async fn r639000_a_bot_that_declines_lets_the_offer_lapse() {
    let (app, person, token, bot) = even_pair().await;
    let seed = seed_where(|plan| !plan.accepts && !plan.offers);
    let finished = bot_match_on(&app, &person, &bot, &seed).await;
    concede_bot_match(&app, &person).await;

    offer_rematch(&app, &finished, &token).await;
    pass(BOT_REMATCH_DELAY_MAX_MS + 1).await;
    let status = rematch_status(&app, &finished, &token).await;
    assert_eq!(status["youOffered"], json!(STAKE_NORMAL), "{status}");
    assert!(status["opponentOffer"].is_null(), "{status}");
    assert!(status["matchId"].is_null(), "{status}");
    pass(BOT_REMATCH_LINGER_MAX_MS).await;
    let status = rematch_status(&app, &finished, &token).await;
    assert_eq!(status["opponentHere"], json!(false), "{status}");
    assert!(status["matchId"].is_null(), "{status}");
    assert_eq!(fake_lock(&app).await.tables.matches.len(), 1, "no rematch was made");

    let (late, late_token) = new_person(&app, 1000.0).await;
    let seed = seed_where(|plan| plan.accepts && !plan.offers);
    let finished = bot_match_on(&app, &late, &bot, &seed).await;
    concede_bot_match(&app, &late).await;
    pass(BOT_REMATCH_LINGER_MAX_MS + 1).await;
    offer_rematch(&app, &finished, &late_token).await;
    pass(BOT_REMATCH_DELAY_MAX_MS + 1).await;
    let status = rematch_status(&app, &finished, &late_token).await;
    assert!(status["opponentOffer"].is_null(), "{status}");
    assert!(status["matchId"].is_null(), "{status}");
    assert_eq!(fake_lock(&app).await.tables.matches.len(), 2, "no rematch was made");
}

#[tokio::test(start_paused = true)]
async fn r639000_a_bot_offers_a_rematch_when_its_plan_says() {
    let (app, person, token, bot) = even_pair().await;
    let seed = seed_where(|plan| plan.offers);
    let plan = rematch_plan(&seed, PlayerId::P2, &BOT_REMATCH_FIT);
    let finished = bot_match_on(&app, &person, &bot, &seed).await;
    concede_bot_match(&app, &person).await;

    // Its offer comes a person's beat after the end, recorded as a person's (R1442).
    pass(plan.offer_after_ms - 1).await;
    let before = rematch_status(&app, &finished, &token).await;
    assert!(before["opponentOffer"].is_null(), "{before}");
    pass(1).await;
    let offered = rematch_status(&app, &finished, &token).await;
    assert_eq!(offered["opponentOffer"], json!(STAKE_NORMAL), "{offered}");
    assert_eq!(offered["opponentHere"], json!(true), "{offered}");
    let signals = serde_json::to_value(&fake_lock(&app).await.tables.match_signals).expect("the signals");
    let bot_row = signals
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["matchId"] == finished.as_str() && row["seat"] == "p2"))
        .cloned()
        .expect("the bot's signals row");
    assert_eq!(bot_row["rematchOffered"], json!(true), "{bot_row}");

    let made = offer_rematch(&app, &finished, &token).await;
    assert!(made["matchId"].is_string(), "{made}");
}

#[tokio::test(start_paused = true)]
async fn r639000_a_bot_stays_on_the_match_while_its_result_is_written() {
    // A person's socket stays open past the end, so a bot gone mid-write would flicker.
    let (app, person, token, bot) = even_pair().await;
    let finished = bot_match_on(&app, &person, &bot, "seed-present").await;
    let actor = app.matches.actor_for(&app, &finished).await.expect("the match's actor");
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let (actor, seen) = (actor.clone(), Arc::clone(&seen));
        fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
            if method == "results.insert" {
                seen.lock().expect("the presence seen").push(actor.presence()[PlayerId::P2]);
            }
            Ok(())
        }));
    }
    concede_bot_match(&app, &person).await;
    fake_lock(&app).await.on_call = None;

    assert_eq!(
        *seen.lock().expect("the presence seen"),
        vec![true],
        "the bot is on the match as its result is written"
    );
    let status = rematch_status(&app, &finished, &token).await;
    assert_eq!(status["opponentHere"], json!(true), "{status}");
}

#[tokio::test(start_paused = true)]
async fn r639000_a_bot_that_means_to_answer_stays_until_its_answer_lands() {
    // A bot meeting a late offer stays on the match until its answer lands, as a person would.
    let (app, person, token, bot) = even_pair().await;
    let seed = seed_where(|plan| plan.accepts && !plan.offers);
    let plan = rematch_plan(&seed, PlayerId::P2, &BOT_REMATCH_FIT);
    let finished = bot_match_on(&app, &person, &bot, &seed).await;
    concede_bot_match(&app, &person).await;

    let early = 100;
    pass(plan.linger_ms - early).await;
    let offered = offer_rematch(&app, &finished, &token).await;
    assert!(offered["matchId"].is_null(), "{offered}");
    pass(plan.reply_ms - early / 2).await;
    let waiting = rematch_status(&app, &finished, &token).await;
    assert!(waiting["matchId"].is_null(), "{waiting}");
    assert_eq!(waiting["opponentHere"], json!(true), "{waiting}");
    pass(early / 2).await;
    let made = rematch_status(&app, &finished, &token).await;
    assert!(made["matchId"].is_string(), "{made}");
}

// R1555000 — the top bots' grind

async fn grinder(app: &App, rating: f64) -> String {
    let id = new_bot(app, BotSpec::rated(rating)).await;
    q!(app, bots_set_grinding(&id, true));
    id
}

async fn bot_row(app: &App, id: &str) -> BotRow {
    q!(app, bots_list()).into_iter().find(|bot| bot.profile_id == id).expect("the bot")
}

async fn end_bot_match(app: &Arc<App>, match_id: &str, seat: PlayerId) {
    let actor = app.matches.actor_for(app, match_id).await.expect("the match's actor");
    let reply = actor.submit(seat, "concede-1".to_string(), from(json!({ "type": "concede" }))).await;
    assert_eq!(serde_json::to_value(&reply).expect("a reply")["type"], "ack", "the concession was refused");
    for _ in 0..10 {
        actor.idle().await;
        tokio::task::yield_now().await;
    }
}

async fn match_row(app: &App, match_id: &str) -> jackioh_server::db::store::MatchRow {
    fake_lock(app)
        .await
        .tables
        .matches
        .iter()
        .find(|row| row.id == match_id)
        .cloned()
        .expect("the match's row")
}

#[tokio::test(start_paused = true)]
async fn r1555000_above_every_bot_the_closest_free_grinder_in_the_gap_pairs() {
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1500.0).await;
    let not_grinding = new_bot(&app, BotSpec::rated(1200.0)).await;
    let busy = grinder(&app, 1190.0).await;
    q!(app, profiles_set_in_match(&busy, Some("another-match")));
    let at_the_gap = grinder(&app, 1500.0 - MAX_FAIR_GAP as f64).await;
    let past_the_gap = grinder(&app, 1500.0 - MAX_FAIR_GAP as f64 - 1.0).await;
    ticket(&app, &person, 1500.0, 10 * past_any_fallback(), "bo1").await;

    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(
        seated(&app, &[&not_grinding, &busy, &at_the_gap, &past_the_gap]).await,
        vec![at_the_gap.clone()]
    );
    let row = fake_lock(&app).await.tables.matches.last().cloned().expect("a match");
    let person_is_p1 = seat_coin_p1_first(&row.seed);
    let expected = if person_is_p1 {
        (person.clone(), at_the_gap.clone())
    } else {
        (at_the_gap.clone(), person.clone())
    };
    assert_eq!(matches(&app).await, vec![expected]);
}

#[tokio::test(start_paused = true)]
async fn r1555000_above_every_bot_no_grinder_in_reach_seats_no_bot() {
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1500.0).await;
    new_bot(&app, BotSpec::rated(1450.0)).await;
    grinder(&app, 1500.0 - MAX_FAIR_GAP as f64 - 1.0).await;
    ticket(&app, &person, 1500.0, 10 * past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    assert!(matches(&app).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r1555000_under_some_bot_the_closest_bot_pairs_as_before() {
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1000.0).await;
    let far_grinder = grinder(&app, 1300.0).await;
    let closest = new_bot(&app, BotSpec::rated(1050.0)).await;
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&far_grinder, &closest]).await, vec![closest]);
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_grinder_is_seated_in_its_widened_hours() {
    // Both on for 8 hours from 10 ago: the closer's schedule has ended, the grinder's widened one has not.
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1000.0).await;
    let schedule = Some(((hour_of(now_ms()) - 10).rem_euclid(24), 8));
    let off = new_bot(&app, BotSpec { rating: 1000.0, schedule, decks: true }).await;
    let widened = new_bot(&app, BotSpec { rating: 1100.0, schedule, decks: true }).await;
    q!(app, bots_set_grinding(&widened, true));
    ticket(&app, &person, 1000.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    assert_eq!(seated(&app, &[&off, &widened]).await, vec![widened]);
}

/// R611: rates one ranked game, `person` side 0, `bot` side 1, won by `winner`.
async fn rate_against_bot(
    app: &App,
    id: &str,
    person: &str,
    bot: &str,
    winner: Option<usize>,
) -> RatedGameRow {
    let mut tx = app.db.begin(None).await.expect("begin");
    let rated = rate_ranked_game(
        &mut tx,
        app,
        &from(json!({
            "id": id,
            "kind": "match",
            "catalogVersion": app.catalog.version,
            "sides": [{ "kind": "player", "profileId": person }, { "kind": "bot", "botId": bot }],
            "winnerSide": winner,
            "reason": "concede",
            "at": now_ms(),
        })),
    )
    .await
    .expect("rates");
    tx.commit().await.expect("commit");
    rated
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_grinder_steps_up_every_step_games_wins_and_never_past_the_strongest() {
    const { assert!(BOT_GRIND_STEP_GAMES >= 2) };
    let app = app_with_bots(true).await;
    let (person, _) = new_person(&app, 1000.0).await;
    let bot = grinder(&app, 1000.0).await;
    let start = bot_row(&app, &bot).await.strength;
    let strongest = BOT_STRENGTHS.len() - 1;
    assert!(start < strongest, "PREMISE: room to step up");
    let mut games = 0;
    let mut rate = async |winner: Option<usize>| {
        games += 1;
        let rated = rate_against_bot(&app, &next_id("grind-game"), &person, &bot, winner).await;
        let row = bot_row(&app, &bot).await;
        assert_eq!(row.rating, rated.sides.1.after.rating, "game {games}");
        row
    };

    for _ in 1..BOT_GRIND_STEP_GAMES {
        rate(Some(1)).await;
    }
    let short = rate(None).await;
    assert_eq!(
        (short.strength, short.grind_wins),
        (start, BOT_GRIND_STEP_GAMES - 1),
        "a draw counts nothing"
    );
    let short = rate(Some(0)).await;
    assert_eq!(
        (short.strength, short.grind_wins),
        (start, BOT_GRIND_STEP_GAMES - 1),
        "a loss counts nothing"
    );
    let stepped = rate(Some(1)).await;
    assert_eq!((stepped.strength, stepped.grind_wins), (start + 1, 0));

    for _ in 0..(strongest - start) {
        for _ in 0..BOT_GRIND_STEP_GAMES {
            rate(Some(1)).await;
        }
    }
    let top = bot_row(&app, &bot).await;
    assert_eq!((top.strength, top.grind_wins), (strongest, 0));

    let idle = new_bot(&app, BotSpec::rated(1000.0)).await;
    for _ in 0..BOT_GRIND_STEP_GAMES {
        rate_against_bot(&app, &next_id("idle-game"), &person, &idle, Some(1)).await;
    }
    let idle = bot_row(&app, &idle).await;
    assert_eq!((idle.strength, idle.grind_wins), (start, 0));
}

#[tokio::test(start_paused = true)]
async fn r1555000_an_empty_queue_starts_one_bot_match_for_the_lowest_grinder() {
    let app = app_with_bots(true).await;
    let low = grinder(&app, 1200.0).await;
    let high = grinder(&app, 1260.0).await;
    let closest = new_bot(&app, BotSpec::rated(1180.0)).await;

    let started =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    let row = match_row(&app, &started).await;
    let low_is_p1 = seat_coin_p1_first(&row.seed);
    let expected = if low_is_p1 { (low.clone(), closest.clone()) } else { (closest.clone(), low.clone()) };
    assert_eq!(row.players, expected);
    assert_eq!(row.ranked, Some(true));
    assert_eq!(row.mode, Some(QueueMode::Bo1));
    assert_eq!(row.decks, (deck(1), deck(1)), "each plays its own deck");
    for id in [&low, &closest] {
        assert_eq!(bot_row(&app, id).await.in_match_id.as_deref(), Some(started.as_str()));
    }
    assert_eq!(bot_row(&app, &high).await.in_match_id, None);

    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None);
    assert_eq!(fake_lock(&app).await.tables.matches.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn r1555000_kick_off_reads_all_grinders_recents_at_once() {
    let app = app_with_bots(true).await;
    let low = grinder(&app, 1200.0).await;
    let mid = grinder(&app, 1230.0).await;
    let high = grinder(&app, 1260.0).await;
    let closest = new_bot(&app, BotSpec::rated(1180.0)).await;

    let calls = record_calls(&app).await;
    let started =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    let calls = calls.lock().expect("the call log").clone();
    let count = |method: &str| calls.iter().filter(|call| *call == method).count();
    assert_eq!(count("results.recentOpponentsMany"), 1, "{calls:?}");
    assert_eq!(count("results.recentOpponents"), 0, "{calls:?}");

    let row = match_row(&app, &started).await;
    let low_is_p1 = seat_coin_p1_first(&row.seed);
    let expected = if low_is_p1 { (low, closest) } else { (closest, low) };
    assert_eq!(row.players, expected);
    for id in [&mid, &high] {
        assert_eq!(bot_row(&app, id).await.in_match_id, None);
    }
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_bot_match_whose_start_fails_lets_both_bots_go() {
    let app = app_with_bots(true).await;
    let one = grinder(&app, 1200.0).await;
    let other = new_bot(&app, BotSpec::rated(1190.0)).await;
    // The claim put both bots in the match; writing the match itself then fails.
    fake_lock(&app).await.on_call = Some(Arc::new(|method: &str| {
        if method == "matches.create" {
            return Err(StoreError::Other(format!("{method} refused by the test")));
        }
        Ok(())
    }));
    assert!(kick_off_bot_match(&app, now_ms()).await.is_err());
    fake_lock(&app).await.on_call = None;
    for id in [&one, &other] {
        assert_eq!(bot_row(&app, id).await.in_match_id, None, "{id} is free again");
    }
    assert!(matches(&app).await.is_empty(), "no match started");
    assert!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").is_some());
}

#[tokio::test(start_paused = true)]
async fn r1555000_no_bot_match_with_a_ticket_queued_or_grinding_off() {
    let app = app_with_bots(true).await;
    let one = new_bot(&app, BotSpec::rated(1200.0)).await;
    new_bot(&app, BotSpec::rated(1190.0)).await;
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None, "no bot grinds");

    q!(app, bots_set_grinding(&one, true));
    let (person, _) = new_person(&app, 1000.0).await;
    let waiting = ticket(&app, &person, 1000.0, 0, "bo1").await;
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None, "someone is queued");
    assert!(matches(&app).await.is_empty());

    q!(app, tickets_cancel(&waiting.id, now_ms()));
    assert!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").is_some());
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_bot_match_plays_with_no_person_and_rates_both_bots() {
    let app = app_with_bots(true).await;
    let season = season_id_of(jackioh_cards::catalog_version());
    let winner = grinder(&app, 1200.0).await;
    let loser = new_bot(&app, BotSpec::rated(1190.0)).await;
    // A placed person first in Jlorious: no bot-vs-bot game moves their row.
    let (bystander, _) = new_person(&app, 1100.0).await;
    let mut placed = fresh_rank(&season, &bystander, 0);
    placed.games = RANK_PLACEMENT_GAMES;
    placed.ladder = Some(tier_bottom(GrapeTier::Mythic as i32));
    placed.floor = GrapeTier::Mythic as i32;
    placed.peak_jlorious = Some(1);
    q!(app, ranked_put_rank(&placed));
    let bystander_before = q!(app, ranked_ranks_of(&bystander));
    let before = |id: &str| {
        let app = Arc::clone(&app);
        let id = id.to_string();
        async move { q!(app, ranked_bot(&id, Ladder::Constructed)).expect("an R610 row") }
    };
    let (winner_before, loser_before) = (before(&winner).await, before(&loser).await);

    let started =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    let row = match_row(&app, &started).await;
    let winner_is_p1 = row.players.0 == winner;
    assert_eq!(
        row.players,
        if winner_is_p1 { (winner.clone(), loser.clone()) } else { (loser.clone(), winner.clone()) }
    );
    let actor = app.matches.actor_for(&app, &started).await.expect("its actor");
    let mut mulliganed = [false, false];
    for _ in 0..200 {
        actor.idle().await;
        let log = q!(app, matches_actions(&started));
        for (index, seat) in [PlayerId::P1, PlayerId::P2].into_iter().enumerate() {
            mulliganed[index] |= log.iter().any(|row| {
                row.action.player_id == seat
                    && row.action.nonce.starts_with("srv-bot-")
                    && serde_json::to_value(&row.action).is_ok_and(|action| action["type"] == "mulligan")
            });
        }
        if mulliganed == [true, true] {
            break;
        }
        pass(250).await;
    }
    assert_eq!(mulliganed, [true, true], "a bot never moved");
    // The loser concedes, so the grinder wins from either seat.
    let loser_seat = if winner_is_p1 { PlayerId::P2 } else { PlayerId::P1 };
    end_bot_match(&app, &started, loser_seat).await;

    let (winner_after, loser_after) = (before(&winner).await, before(&loser).await);
    assert!(winner_after.glicko.rating > winner_before.glicko.rating);
    assert!(loser_after.glicko.rating < loser_before.glicko.rating);
    assert_eq!(winner_after.games, winner_before.games + 1);
    assert_eq!(loser_after.games, loser_before.games + 1);
    let rated = q!(app, ranked_game(&started)).expect("the rated game");
    let sides = serde_json::to_value(&rated.sides).expect("the sides");
    assert_eq!(sides[0]["pilot"], "ai", "{sides}");
    assert_eq!(sides[1]["pilot"], "ai", "{sides}");
    // Rated sides follow the seats.
    let winner_side = usize::from(!winner_is_p1);
    assert_eq!(sides[winner_side]["botId"], json!(winner), "{sides}");
    assert_eq!(sides[1 - winner_side]["botId"], json!(loser), "{sides}");
    assert_eq!(
        (rated.sides.0.bot_id.as_deref(), rated.sides.1.bot_id.as_deref()),
        if winner_is_p1 {
            (Some(winner.as_str()), Some(loser.as_str()))
        } else {
            (Some(loser.as_str()), Some(winner.as_str()))
        }
    );
    assert_eq!(rated.winner_side, Some(winner_side));
    for id in [&winner, &loser] {
        assert_eq!(
            q!(app, ranked_rank(&season, id, Ladder::Constructed)).expect("a season row").games,
            1,
            "{id}"
        );
    }
    assert_eq!(bot_row(&app, &winner).await.grind_wins, 1);
    for id in [&winner, &loser] {
        assert_eq!(bot_row(&app, id).await.in_match_id, None, "{id}");
    }

    // No person played: no active person, no person's row, no calibration.
    assert_eq!(q!(app, results_count_active_humans(0)), 0);
    assert_eq!(q!(app, ranked_ranks_of(&bystander)), bystander_before);
    let games = q!(app, ranked_bot_games_since(0));
    assert_eq!(games.len(), 1);
    let bots = q!(app, bots_list());
    for strength in 0..BOT_STRENGTHS.len() {
        assert!(reference_observations(&games, &bots, strength).is_empty(), "strength {strength}");
    }
    let (_, token) = new_person(&app, 1000.0).await;
    let listed = api_expect(200, &app, "GET", "/api/leaderboard", &token, Value::Null).await;
    let jlorious: Vec<Value> = listed["jlorious"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|place| place["profileId"].clone())
        .collect();
    assert_eq!(jlorious, vec![json!(bystander)], "{listed}");

    pass(BOT_REMATCH_LINGER_MAX_MS + BOT_REMATCH_DELAY_MAX_MS).await;
    assert_eq!(fake_lock(&app).await.tables.matches.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_bot_match_waits_out_the_gap_and_the_grinder_s_recent_opponents() {
    let app = app_with_bots(true).await;
    let climbing = grinder(&app, 1200.0).await;
    let near = new_bot(&app, BotSpec::rated(1190.0)).await;
    let far = new_bot(&app, BotSpec::rated(1000.0)).await;
    let first =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    let first_row = match_row(&app, &first).await;
    let climbing_is_p1 = seat_coin_p1_first(&first_row.seed);
    assert_eq!(
        first_row.players,
        if climbing_is_p1 { (climbing.clone(), near.clone()) } else { (near.clone(), climbing.clone()) }
    );
    end_bot_match(&app, &first, PlayerId::P2).await;
    let ended = q!(app, ranked_game(&first)).expect("the rated game").ended_at;

    let gap = BOT_VS_BOT_MIN_GAP_SECONDS * MS_PER_SECOND;
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None);
    assert_eq!(kick_off_bot_match(&app, ended + gap - 1).await.expect("a kickoff"), None);
    let second = kick_off_bot_match(&app, ended + gap).await.expect("a kickoff").expect("a second match");
    // The bot just played is a recent opponent: the next closest plays, seated by the coin.
    let second_row = match_row(&app, &second).await;
    let climbing_is_p1 = seat_coin_p1_first(&second_row.seed);
    assert_eq!(second_row.players, if climbing_is_p1 { (climbing, far) } else { (far, climbing) });
}

/// R639000, R1555000: a seed where both bots plan to offer and accept a rematch.
fn seed_both_rematch() -> String {
    (0..10_000)
        .map(|k| format!("seed-rematch-both-{k}"))
        .find(|seed| {
            [PlayerId::P1, PlayerId::P2].into_iter().all(|home| {
                let plan = rematch_plan(seed, home, &BOT_REMATCH_FIT);
                plan.offers && plan.accepts
            })
        })
        .expect("a seed whose bots both plan so")
}

#[tokio::test(start_paused = true)]
async fn r1555000_two_bots_offer_each_other_no_rematch() {
    let app = app_with_bots(true).await;
    let one = grinder(&app, 1200.0).await;
    let other = new_bot(&app, BotSpec::rated(1190.0)).await;
    let match_id = next_id("match");
    app.matches
        .start(
            &app,
            from(json!({
                "matchId": match_id,
                "seed": seed_both_rematch(),
                "catalogVersion": app.catalog.version,
                "ranked": true,
                "seats": [
                    { "profileId": one, "player": "p1", "deck": deck(1) },
                    { "profileId": other, "player": "p2", "deck": deck(1) },
                ],
                "mode": "bo1",
            })),
        )
        .await
        .expect("the registry starts the match");
    end_bot_match(&app, &match_id, PlayerId::P1).await;

    pass(BOT_REMATCH_LINGER_MAX_MS + BOT_REMATCH_DELAY_MAX_MS).await;
    assert_eq!(fake_lock(&app).await.tables.matches.len(), 1, "no rematch was made");
    let signals = serde_json::to_value(&fake_lock(&app).await.tables.match_signals).expect("the signals");
    assert!(
        signals.as_array().is_none_or(|rows| rows.iter().all(|row| row["rematchOffered"] != json!(true))),
        "{signals}"
    );
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_person_queued_during_a_bot_match_meets_a_bot_outside_it() {
    let app = app_with_bots(true).await;
    let playing = grinder(&app, 1200.0).await;
    let opponent = new_bot(&app, BotSpec::rated(1190.0)).await;
    let outside = new_bot(&app, BotSpec::rated(1000.0)).await;
    kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");

    // The match plays on once someone queues, meeting the free bot. Table order is creation order.
    let (person, _) = new_person(&app, 1195.0).await;
    ticket(&app, &person, 1195.0, past_any_fallback(), "bo1").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let rows = fake_lock(&app).await.tables.matches.clone();
    assert_eq!(rows.len(), 2);
    // R1989000: each match seats its pair by its own seed's coin.
    let kickoff_first = if seat_coin_p1_first(&rows[0].seed) { &playing } else { &opponent };
    assert_eq!(
        (&rows[0].players.0, &rows[0].players.1),
        (kickoff_first, if kickoff_first == &playing { &opponent } else { &playing })
    );
    let fallback_first = if seat_coin_p1_first(&rows[1].seed) { &person } else { &outside };
    assert_eq!(
        (&rows[1].players.0, &rows[1].players.1),
        (fallback_first, if fallback_first == &person { &outside } else { &person })
    );
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_bot_match_cut_off_by_a_restart_is_resumed() {
    let app = app_with_bots(true).await;
    grinder(&app, 1200.0).await;
    new_bot(&app, BotSpec::rated(1190.0)).await;
    let started =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    app.matches.stop(&started).await;
    assert!(!app.matches.has(&started), "PREMISE: the actor is gone");

    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None);
    assert!(app.matches.has(&started), "the match was folded back");
    assert_eq!(fake_lock(&app).await.tables.matches.len(), 1);
}

fn bot_list_reads(calls: &std::sync::Mutex<Vec<String>>) -> usize {
    let calls = calls.lock().expect("call log");
    calls.iter().filter(|called| called.as_str() == "bots.list").count()
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_sweep_that_stops_early_loads_no_bots() {
    // The sweep nearly always stops: it loads bot decks only once about to choose a pair.
    let app = app_with_bots(true).await;
    let one = new_bot(&app, BotSpec::rated(1200.0)).await;
    new_bot(&app, BotSpec::rated(1190.0)).await;
    new_bot(&app, BotSpec::rated(1000.0)).await;

    let calls = record_calls(&app).await;
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None, "no bot grinds");
    assert_eq!(bot_list_reads(&calls), 0, "no bot grinds");

    q!(app, bots_set_grinding(&one, true));
    let (person, _) = new_person(&app, 1000.0).await;
    let waiting = ticket(&app, &person, 1000.0, 0, "bo1").await;
    let calls = record_calls(&app).await;
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None, "someone is queued");
    assert_eq!(bot_list_reads(&calls), 0, "someone is queued");
    q!(app, tickets_cancel(&waiting.id, now_ms()));

    let calls = record_calls(&app).await;
    let started =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    assert!(bot_list_reads(&calls) > 0, "PREMISE: a sweep that starts a match loads the bots");

    let calls = record_calls(&app).await;
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None, "a bot match is live");
    assert_eq!(bot_list_reads(&calls), 0, "a bot match is live");

    end_bot_match(&app, &started, PlayerId::P2).await;
    let ended = q!(app, ranked_game(&started)).expect("the rated game").ended_at;
    let gap = BOT_VS_BOT_MIN_GAP_SECONDS * MS_PER_SECOND;
    let calls = record_calls(&app).await;
    assert_eq!(
        kick_off_bot_match(&app, ended + gap - 1).await.expect("a kickoff"),
        None,
        "the gap has not passed"
    );
    assert_eq!(bot_list_reads(&calls), 0, "the gap has not passed");

    let calls = record_calls(&app).await;
    kick_off_bot_match(&app, ended + gap)
        .await
        .expect("a kickoff")
        .expect("a second match once the gap has passed");
    assert!(bot_list_reads(&calls) > 0, "the gap has passed");
}

#[tokio::test(start_paused = true)]
async fn r1555000_a_cut_off_bot_match_is_resumed_with_a_ticket_open() {
    let app = app_with_bots(true).await;
    grinder(&app, 1200.0).await;
    new_bot(&app, BotSpec::rated(1190.0)).await;
    let started =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    app.matches.stop(&started).await;
    assert!(!app.matches.has(&started), "PREMISE: the actor is gone");

    let (person, _) = new_person(&app, 1000.0).await;
    ticket(&app, &person, 1000.0, 0, "bo1").await;
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None);
    assert!(app.matches.has(&started), "the match was folded back");
    assert_eq!(fake_lock(&app).await.tables.matches.len(), 1);
}

// R1523000 — a match between two bots holds its seats in the ledger

async fn assert_no_bot_match(app: &App, bots: &[&str], why: &str) {
    assert!(matches(app).await.is_empty(), "{why}: no match");
    assert!(fake_lock(app).await.tables.reserved.is_empty(), "{why}: no skeleton");
    for id in bots {
        assert_eq!(bot_row(app, id).await.in_match_id, None, "{why}: {id} has no flag");
        assert_eq!(app.seats.of(id), None, "{why}: {id} holds no seat");
    }
}

#[tokio::test(start_paused = true)]
async fn r1523000_a_match_between_two_bots_holds_both_bots_seats_until_it_ends() {
    let app = app_with_bots(true).await;
    let one = grinder(&app, 1200.0).await;
    let other = new_bot(&app, BotSpec::rated(1190.0)).await;
    let started =
        kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").expect("a match between two bots");
    for id in [&one, &other] {
        assert_eq!(app.seats.of(id), Some(Seat::Match(started.clone())), "{id}");
    }

    end_bot_match(&app, &started, PlayerId::P2).await;
    for id in [&one, &other] {
        assert_eq!(bot_row(&app, id).await.in_match_id, None, "PREMISE: {id} was let go");
        assert_eq!(app.seats.of(id), None, "{id} leaves the ledger as its flag clears");
    }
}

#[tokio::test(start_paused = true)]
async fn r1523000_a_bot_another_door_holds_or_an_old_epoch_starts_no_bot_match() {
    let app = app_with_bots(true).await;
    let one = grinder(&app, 1200.0).await;
    let other = new_bot(&app, BotSpec::rated(1190.0)).await;

    // Another door holds the bot's seat mid-claim: the kickoff's claim loses.
    let rival =
        app.seats.reserve(&[&other], Seat::Match("rival-match".to_string())).expect("the rival's seat");
    assert_eq!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff"), None);
    assert_eq!(app.seats.of(&one), None, "the grinder holds no seat");
    drop(rival);
    assert_no_bot_match(&app, &[&one, &other], "a held seat").await;

    // A newer server booted: this claim is fenced, answers 503, writes nothing.
    fake_lock(&app).await.tables.seat_epoch += 1;
    let fenced = kick_off_bot_match(&app, now_ms()).await.expect_err("a fenced claim");
    assert_eq!(fenced.code.as_str(), "unavailable", "{}", fenced.message);
    assert_no_bot_match(&app, &[&one, &other], "an old epoch").await;

    let epoch = fake_lock(&app).await.tables.seat_epoch;
    app.seats.set_epoch(epoch);
    assert!(kick_off_bot_match(&app, now_ms()).await.expect("a kickoff").is_some());
}

// R1989000 — the match seed's coin seats the person and the bot

/// R1989000, bot half: the seed set seats both orders, a seed the same way twice, a `seat` pin skips the
/// coin; holds the queue's `SEED_MAP`.
mod r1989000_the_seed_coin_seats_the_bot {
    use super::*;
    use crate::api::queue::SEED_MAP;
    use crate::support::store::uuid;
    use jackioh_server::api::collection::grant_entire_catalog;
    use jackioh_server::db::store::SavedDeck;

    /// Fixed seeds; the coin test asserts they deal both seat orders.
    const SEEDS: [&str; 8] = [
        "bot-coin-alpha",
        "bot-coin-bravo",
        "bot-coin-charlie",
        "bot-coin-delta",
        "bot-coin-echo",
        "bot-coin-foxtrot",
        "bot-coin-golf",
        "bot-coin-hotel",
    ];

    /// A person with a Bo1 deck, queued with `seed` (and maybe `seat`) against the fallback.
    async fn bot_pair_on(
        app: &Arc<App>,
        name: &str,
        seed: &str,
        seat: Option<&str>,
    ) -> (jackioh_server::db::store::MatchRow, String) {
        let (person, token) = new_person(app, 1000.0).await;
        grant_entire_catalog(app, &person, None).await.expect("a launch grant");
        // R256: a saved deck's id is a UUID the client mints.
        let deck_id = uuid(NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1);
        let now = now_ms();
        q!(
            app,
            decks_upsert(
                &from::<SavedDeck>(json!({
                    "id": deck_id,
                    "profileId": person,
                    "name": format!("{name}'s deck"),
                    "cards": deck(0),
                    "portrait": null,
                    "catalogVersion": app.catalog.version,
                    "createdAt": now,
                    "updatedAt": now,
                })),
                MAX_SAVED_DECKS as i64,
            )
        );
        let mut body = json!({ "mode": "bo1", "deckId": deck_id, "seed": seed });
        if let Some(seat) = seat {
            body["seat"] = json!(seat);
        }
        let (status, _, queued) = call(app, "POST", "/api/queue", Some(&token), body).await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(queued["status"], "open", "{queued}");
        // Past every fallback, then a request refreshes presence, else R897000 cancels the ticket.
        tokio::time::advance(Duration::from_secs((BOT_FALLBACK_MAX_SECONDS + 1) as u64)).await;
        let (status, _, _) = call(app, "GET", "/api/queue/population", Some(&token), json!({})).await;
        assert_eq!(status, 200);
        assert_eq!(try_pair(app).await.expect("a sweep").made, 1);
        let row = fake_lock(app).await.tables.matches.last().cloned().expect("a match");
        (row, person)
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_fixed_seed_set_seats_both_orders_and_the_same_seed_seats_the_same_way() {
        let _seeds = SEED_MAP.lock().await;
        let app = app_with_bots(true).await;
        // One free bot per round, and a seated bot stays seated.
        let mut seen_person_first = false;
        let mut seen_bot_first = false;
        for (index, seed) in SEEDS.into_iter().enumerate() {
            let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
            let (row, person) = bot_pair_on(&app, &format!("coin-{index}"), seed, None).await;
            assert_eq!(row.seed, seed);
            let person_is_p1 = seat_coin_p1_first(seed);
            let expected =
                if person_is_p1 { (person.clone(), bot.clone()) } else { (bot.clone(), person.clone()) };
            assert_eq!(row.players, expected, "seed {seed}");
            seen_person_first |= person_is_p1;
            seen_bot_first |= !person_is_p1;
            let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
            let (again, person) = bot_pair_on(&app, &format!("again-{index}"), seed, None).await;
            let expected =
                if person_is_p1 { (person.clone(), bot.clone()) } else { (bot.clone(), person.clone()) };
            assert_eq!(again.players, expected, "seed {seed} again");
        }
        assert!(seen_person_first && seen_bot_first, "the fixed set must deal both seat orders");
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_seat_pin_skips_the_coin_at_the_bot_door() {
        let _seeds = SEED_MAP.lock().await;
        let app = app_with_bots(true).await;
        // A pin against the coin: the person takes the pinned seat either way.
        for seed in SEEDS {
            let bot = new_bot(&app, BotSpec::rated(1000.0)).await;
            let person_pin = if seat_coin_p1_first(seed) { "p2" } else { "p1" };
            let (row, person) = bot_pair_on(&app, &format!("pin-{seed}"), seed, Some(person_pin)).await;
            let expected = if person_pin == "p1" {
                (person.clone(), bot.clone())
            } else {
                (bot.clone(), person.clone())
            };
            assert_eq!(row.players, expected, "seed {seed}");
        }
    }
}

/// R1452, R6370000: a ladder bot paired with a format ticket is dealt in the ticket's format, as its player
/// is; a `random` ticket draws its format on the seed alone, and both seats play the format drawn.
#[tokio::test(start_paused = true)]
async fn r6370000_a_ladder_bot_paired_with_a_format_ticket_is_dealt_in_its_format() {
    use jackioh_engine::{Format, FormatPick};
    use jackioh_shared::formats::resolve_format;
    for pick in ["meditative", "random"] {
        let (app, person, _, bot) = even_pair().await;
        let mut row = ticket(&app, &person, 1000.0, past_any_fallback(), "random").await;
        // The ticket as an enqueue with this pick writes it.
        row.format = from(json!(pick));
        fake_lock(&app).await.tables.tickets.iter_mut().for_each(|held| {
            if held.id == row.id {
                held.format = row.format;
            }
        });
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1, "{pick}");
        assert_eq!(seated(&app, &[&bot]).await, vec![bot.clone()], "{pick}");
        let played = fake_lock(&app).await.tables.matches[0].clone();
        let expected = match resolve_format(row.format, row.format, &played.seed) {
            Some(FormatPick::Format(format)) => format,
            other => panic!("{pick}: a format ticket plays a format, not {other:?}"),
        };
        if pick == "meditative" {
            assert_eq!(expected, Format::Meditative);
        }
        assert_eq!(played.format, Some(expected), "{pick}: the match keeps the format it was dealt in");
        for (seat, deck) in [(&played.players.0, &played.decks.0), (&played.players.1, &played.decks.1)] {
            assert_eq!(deck.len(), jackioh_engine::DECK_SIZE as usize);
            for id in deck {
                let set = jackioh_cards::CATALOG.get(id).expect("a catalog card").set;
                assert!(expected.holds(set), "{pick}: {seat}'s {id} is of {set}, outside {expected}");
            }
        }
    }
}
