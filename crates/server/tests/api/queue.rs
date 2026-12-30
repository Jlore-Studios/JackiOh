//! SPEC §11: queue rules and modes under §9.5. R165 (loadouts), R166 (sweep order), R167 (cancel), R253 (deck
//! validation), R257 (modes, R259 series), R258 (random deal), R264 (series block), R1372/R924000 (set lean),
//! R1450 (reaping), R640001 (gap limit), R640002/R1996000 (readout cache). SURFACE §11.3; catalog grant R111;
//! auth gate §9.4.
//!
//! All on tokio's paused clock through `test_app()`, so every pairing starts a real game. R166's fixture
//! writes tickets straight into the store.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::{
    DEFAULT_PORTRAIT, EARLIER_DECK_SIZE, PortraitId, newest_shipped_set, pick_portrait_from_seed,
};
use jackioh_server::actor::engine::deal_random_deck;
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::http::{AuthLevel, account_key};
use jackioh_server::api::queue::{
    e2e_seat_count, e2e_seed_count, expected_wait_seconds, seat_coin_p1_first, try_pair,
};
use jackioh_server::api::results::reap_open_matches;
use jackioh_server::app::{App, ROUTES, now_ms};
use jackioh_server::bot_api::people_store::{PeopleSeatKind, PeopleSeatRow};
use jackioh_server::bot_api::store::BotToken;
use jackioh_server::config::{
    API_REQUEST_TIMEOUT_SECONDS, BOT_FALLBACK_MAX_SECONDS, BOT_RECENT_OPPONENTS, MAX_FAIR_GAP,
    MAX_SAVED_DECKS, MAX_SAVED_TRIOS, MS_PER_SECOND, OPEN_MATCH_REAP_GRACE_SECONDS,
    QUEUE_READOUT_CACHE_TTL_SECONDS, QUEUE_READOUT_WINDOW_SECONDS, QUEUE_TICKET_STALE_MS,
    RATING_WINDOW_FULL_AFTER_SECONDS, RATING_WINDOW_START, RATING_WINDOW_WIDEN_BY,
    RATING_WINDOW_WIDEN_EVERY_SECONDS, SERIES_POLL_SECONDS, STARTER_CARDS, rating_window,
};
use jackioh_server::db::fake::{
    CallOutcome, E2eStoreOptions, FakeCatalog, FakeData, FakeTables, create_e2e_store,
};
use jackioh_server::db::store::{BotDeck, NewBot, ProfileStatus, SavedDeck, StoreError};
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason};
use jackioh_shared::bot_api::BotScope;

use crate::support::common::{default_seat_loadout, own_portraits};
use crate::support::deps::{TestAppOptions, add_user, call, test_app, test_app_with};
use crate::support::store::{
    LoadSample, MATCH_WIN_RATES_READ, advance, fake_lock, from, q, sample_at_first_load, sleep_settled,
    slow_store, stop_sampling, to_json, uuid,
};

/// R143's seeds sit in a process-wide map: a test that sends or counts a seed takes this lock, `api::bots`'
/// too (R1989000).
pub(crate) static SEED_MAP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn request(app: &Arc<App>, method: &str, path: &str, token: &str, body: Option<Value>) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body.unwrap_or(Value::Null)).await;
    (status, body)
}

async fn enqueue_with(app: &Arc<App>, token: &str, body: Value) -> (u16, Value) {
    request(app, "POST", "/api/queue", token, Some(body)).await
}

async fn enqueue(app: &Arc<App>, token: &str, deck_id: &str) -> (u16, Value) {
    enqueue_with(app, token, json!({ "mode": "bo1", "deckId": deck_id })).await
}

async fn cancel(app: &Arc<App>, token: &str) -> (u16, Value) {
    request(app, "DELETE", "/api/queue", token, None).await
}

fn deck_size() -> usize {
    usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size")
}

fn pool() -> Vec<String> {
    jackioh_cards::register_all();
    jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token && jackioh_engine::set_ships(def.set))
        .map(|def| def.id.clone())
        .collect()
}

fn decks_from() -> [Vec<String>; 3] {
    let pool = pool();
    let size = deck_size();
    [pool[..size].to_vec(), pool[size..size * 2].to_vec(), pool[size * 2..size * 3].to_vec()]
}

async fn active_profile(app: &App, id: &str, rating: f64) -> String {
    let user_id = format!("user-{id}");
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": id, "userId": user_id, "status": "active", "rating": rating }));
    grant_entire_catalog(app, id, None).await.expect("the launch grant");
    add_user(app, &user_id, &format!("{id}@example.test"), true)
}

async fn pending_profile(app: &App, id: &str) -> String {
    let user_id = format!("user-{id}");
    fake_lock(app).await.seed_profile(json!({ "id": id, "userId": user_id, "status": "pending" }));
    grant_entire_catalog(app, id, None).await.expect("the launch grant");
    add_user(app, &user_id, &format!("{id}@example.test"), true)
}

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

/// A client-minted deck or trio id (R256).
fn next_uuid() -> String {
    uuid(NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1)
}

/// Saves a deck straight into the store with no portrait, R641's default.
async fn save_deck_as(app: &App, id: &str, profile_id: &str, cards: &[String], name: &str) {
    let now = now_ms();
    let outcome = q!(
        app,
        decks_upsert(
            &from(json!({
                "id": id,
                "profileId": profile_id,
                "name": name,
                "cards": cards,
                "portrait": null,
                "catalogVersion": app.catalog.version,
                "createdAt": now,
                "updatedAt": now,
            })),
            MAX_SAVED_DECKS as i64,
        )
    );
    assert_eq!(to_json(&outcome), json!("created"));
}

async fn save_deck_for(app: &App, profile_id: &str, cards: &[String], name: &str) -> String {
    let id = next_uuid();
    save_deck_as(app, &id, profile_id, cards, name).await;
    id
}

async fn save_trio_for(
    app: &App,
    profile_id: &str,
    deck_ids: Option<[Option<String>; 3]>,
    name: &str,
) -> String {
    let slots = match deck_ids {
        Some(slots) => slots,
        None => {
            let [one, two, three] = decks_from();
            [
                Some(save_deck_for(app, profile_id, &one, &format!("{profile_id} one")).await),
                Some(save_deck_for(app, profile_id, &two, &format!("{profile_id} two")).await),
                Some(save_deck_for(app, profile_id, &three, &format!("{profile_id} three")).await),
            ]
        }
    };
    let id = next_uuid();
    let now = now_ms();
    let outcome = q!(
        app,
        trios_upsert(
            &from(json!({
                "id": id,
                "profileId": profile_id,
                "name": name,
                "deckIds": slots,
                "createdAt": now,
                "updatedAt": now,
            })),
            MAX_SAVED_TRIOS as i64,
        )
    );
    assert_eq!(to_json(&outcome), json!("created"));
    id
}

async fn open_count(app: &App) -> i64 {
    let count = q!(app, tickets_count_open());
    to_json(&count).as_i64().expect("a count")
}

async fn ticket(app: &App, id: &str) -> Value {
    q!(app, tickets_get(id)).map(|row| to_json(&row)).unwrap_or(Value::Null)
}

async fn tickets_table(app: &App) -> Vec<Value> {
    to_json(&fake_lock(app).await.tables.tickets).as_array().cloned().unwrap_or_default()
}

async fn matches_table(app: &App) -> Vec<Value> {
    to_json(&fake_lock(app).await.tables.matches).as_array().cloned().unwrap_or_default()
}

async fn series_table(app: &App) -> Vec<Value> {
    to_json(&fake_lock(app).await.tables.series).as_array().cloned().unwrap_or_default()
}

async fn in_match_of(app: &App, profile_id: &str) -> Value {
    q!(app, profiles_get_by_id(profile_id))
        .map(|profile| to_json(&profile)["inMatchId"].clone())
        .unwrap_or(Value::Null)
}

fn nullable(row: &Value, key: &str) -> Value {
    row.get(key).cloned().unwrap_or(Value::Null)
}

async fn seat_deck(app: &App, match_id: &str, profile_id: &str) -> Value {
    let row = q!(app, matches_get(match_id)).map(|row| to_json(&row)).unwrap_or(Value::Null);
    let seat = row["players"].as_array().and_then(|players| players.iter().position(|id| id == profile_id));
    match seat {
        Some(seat) => row["decks"][seat].clone(),
        None => Value::Null,
    }
}

/// A ticket written straight into the store; `enqueuedAt` is an offset from now.
struct SeedTicket<'a> {
    id: &'a str,
    profile_id: &'a str,
    rating: i64,
    waited_ms: i64,
    mode: &'a str,
}

/// Its owner is heard from now, as a queued client's polls keep it (R897000).
async fn seed_ticket(app: &App, input: SeedTicket<'_>) -> Value {
    app.queue_presence.touch(input.profile_id, now_ms());
    seed_unheard_ticket(app, input).await
}

/// The same, its owner never heard from by this server: judged by `enqueued_at` alone.
async fn seed_unheard_ticket(app: &App, input: SeedTicket<'_>) -> Value {
    seed_ticket_stamped(app, input, &app.catalog.version).await
}

async fn seed_ticket_stamped(app: &App, input: SeedTicket<'_>, catalog_version: &str) -> Value {
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": input.profile_id, "status": "active", "rating": input.rating }));
    let [deck, ..] = decks_from();
    let deck = if input.mode == "bo1" { json!(deck) } else { json!([]) };
    let trio = if input.mode == "bo3" { trio_named(input.profile_id) } else { Value::Null };
    let ticket = json!({
        "id": input.id,
        "profileId": input.profile_id,
        "rating": input.rating,
        "mode": input.mode,
        "deck": deck,
        "trio": trio,
        "catalogVersion": catalog_version,
        "enqueuedAt": now_ms() - input.waited_ms,
        "status": "open",
        "matchId": null,
    });
    q!(app, tickets_insert(&from(ticket.clone())));
    ticket
}

/// R5159000: a catalog version no running server holds, as a ticket enqueued before a patch.
pub(crate) const OLDER_CATALOG: &str = "v-before-the-patch";

pub(crate) async fn restamp_older(app: &App, ticket_id: &str) {
    let mut data = fake_lock(app).await;
    let row = data.tables.tickets.iter_mut().find(|row| row.id == ticket_id).expect("the ticket");
    row.catalog_version = OLDER_CATALOG.to_string();
}

fn trio_named(owner: &str) -> Value {
    let decks = decks_from();
    let deck = |n: usize| json!({ "name": format!("{owner} {n}"), "cards": decks[n - 1] });
    json!({ "name": format!("{owner}'s trio"), "decks": [deck(1), deck(2), deck(3)] })
}

/// Each match's two profile ids, sorted: R1989000's coin decides seat order.
async fn paired_profiles(app: &App) -> Vec<Value> {
    matches_table(app)
        .await
        .iter()
        .map(|row| {
            let mut players: Vec<Value> = row["players"].as_array().cloned().unwrap_or_default();
            players.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            Value::Array(players)
        })
        .collect()
}

/// §9.5: the gap sits inside *both* windows, so a "left waiting" test is about R166's choice.
fn expect_qualifies(a: (i64, i64), b: (i64, i64)) {
    let gap = (a.0 - b.0).abs() as f64;
    assert!(gap <= rating_window(a.1 as f64 / 1000.0));
    assert!(gap <= rating_window(b.1 as f64 / 1000.0));
}

fn series_with(app: &App, p1: &str, p2: &str, status: &str) -> Value {
    json!({
        "id": format!("series-of-{p1}"),
        "sides": [
            { "profileId": p1, "trio": trio_named(p1), "wins": 0, "pick": null },
            { "profileId": p2, "trio": trio_named(p2), "wins": 0, "pick": null },
        ],
        "catalogVersion": app.catalog.version,
        "ranked": true,
        "seedBase": "seed-base",
        "status": status,
        "games": [],
        "nextMatchId": format!("reserved-{p1}"),
        "pickDeadline": null,
        "winner": null,
        "endReason": null,
        "ratingBefore": null,
        "ratingAfter": null,
        "createdAt": 0,
        "updatedAt": 0,
        "endedAt": null,
        "version": 1,
    })
}

async fn save(app: &Arc<App>, token: &str, deck_id: &str, cards: &[String], portrait: Option<&str>) -> u16 {
    let mut body = json!({ "name": "The deck", "cards": cards, "catalogVersion": app.catalog.version });
    if let Some(portrait) = portrait {
        body["portrait"] = json!(portrait);
    }
    request(app, "PUT", &format!("/api/decks/{deck_id}"), token, Some(body)).await.0
}

fn record_calls(
    app_data: &mut FakeData,
    fail: impl Fn(&[String], &str) -> bool + Send + Sync + 'static,
) -> Arc<StdMutex<Vec<String>>> {
    let calls: Arc<StdMutex<Vec<String>>> = Arc::default();
    let seen = Arc::clone(&calls);
    app_data.on_call = Some(Arc::new(move |method: &str| {
        let mut seen = seen.lock().expect("calls");
        let refuse = fail(&seen, method);
        seen.push(method.to_string());
        if refuse {
            return Err(StoreError::Other(format!("{method} refused by the test")));
        }
        Ok(())
    }));
    calls
}

// R165

mod r165_queueing_with_no_saved_deck_at_all {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r165_reports_a_loadout_failure_never_a_404_for_a_profile_that_has_never_saved_one() {
        let app = test_app().await;
        let token = active_profile(&app, "never-built", 1000.0).await;

        let (status, body) = enqueue(&app, &token, &next_uuid()).await;

        assert_eq!(body["error"]["code"], "loadout_invalid");
        assert_eq!(status, 422);
        assert_ne!(status, 404);
        assert_ne!(body["error"]["code"], "not_found");
        assert_ne!(body["error"]["code"], "stale_catalog");
        let message = body["error"]["message"].as_str().unwrap_or("").to_lowercase();
        assert!(message.contains("deck"), "message: {message}");

        assert_eq!(open_count(&app).await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r165s_control_the_same_profile_and_the_same_route_queue_fine_once_a_deck_is_saved() {
        let app = test_app().await;
        let token = active_profile(&app, "builder", 1000.0).await;
        let deck_id = next_uuid();

        assert_eq!(enqueue(&app, &token, &deck_id).await.0, 422);

        let [deck, ..] = decks_from();
        save_deck_as(&app, &deck_id, "builder", &deck, "builder's deck").await;
        let (status, body) = enqueue(&app, &token, &deck_id).await;

        assert_eq!(status, 200);
        assert_eq!(body["status"], "open");
        assert_eq!(open_count(&app).await, 1);
    }
}

// R166

mod r166_r108_which_qualifying_opponent_a_sweep_pairs {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r166_pairs_the_oldest_ticket_against_the_oldest_opponent_its_window_admits_not_the_closest() {
        let app = test_app().await;
        let oldest = (1000, 30_000);
        let mid = (1080, 20_000);
        let near = (1005, 1_000);

        expect_qualifies(oldest, mid);
        expect_qualifies(oldest, near);
        assert!((oldest.0 - near.0).abs() < (oldest.0 - mid.0).abs());

        let t = |id, profile_id, (rating, waited_ms): (i64, i64)| SeedTicket {
            id,
            profile_id,
            rating,
            waited_ms,
            mode: "bo1",
        };
        seed_ticket(&app, t("t-oldest", "oldest", oldest)).await;
        seed_ticket(&app, t("t-mid", "mid", mid)).await;
        seed_ticket(&app, t("t-near", "near", near)).await;

        let made = try_pair(&app).await.expect("a sweep").made;

        assert_eq!(made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["mid", "oldest"])]);

        let still_waiting = ticket(&app, "t-near").await;
        assert_eq!(still_waiting["status"], "open");
        assert_eq!(still_waiting["matchId"], Value::Null);
        assert_eq!(ticket(&app, "t-mid").await["status"], "matched");
    }

    #[tokio::test(start_paused = true)]
    async fn r166_pairs_the_oldest_ticket_first_when_two_pairs_are_available_in_one_sweep() {
        let app = test_app().await;
        for (id, profile_id, rating, waited_ms) in [
            ("t-1", "first", 1000, 40_000),
            ("t-2", "second", 1010, 30_000),
            ("t-3", "third", 1020, 20_000),
            ("t-4", "fourth", 1030, 10_000),
        ] {
            seed_ticket(&app, SeedTicket { id, profile_id, rating, waited_ms, mode: "bo1" }).await;
        }

        let made = try_pair(&app).await.expect("a sweep").made;

        assert_eq!(made, 2);
        assert_eq!(paired_profiles(&app).await, vec![json!(["first", "second"]), json!(["fourth", "third"])]);
        assert_eq!(open_count(&app).await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r166_breaks_a_tie_on_ticket_id_so_the_same_open_set_always_pairs_the_same_way() {
        // Inserted before `t-alpha` at the same instant: the id tie-break pairs `oldest` with `t-alpha`.
        let app = test_app().await;
        let oldest = (1000, 30_000);
        let zebra = (1010, 5_000);
        let alpha = (1020, 5_000);

        expect_qualifies(oldest, zebra);
        expect_qualifies(oldest, alpha);

        let t = |id, profile_id, (rating, waited_ms): (i64, i64)| SeedTicket {
            id,
            profile_id,
            rating,
            waited_ms,
            mode: "bo1",
        };
        seed_ticket(&app, t("t-oldest", "oldest", oldest)).await;
        seed_ticket(&app, t("t-zebra", "zebra", zebra)).await;
        seed_ticket(&app, t("t-alpha", "alpha", alpha)).await;

        let open: Vec<Value> = to_json(&q!(app, tickets_list_open()))
            .as_array()
            .map(|rows| rows.iter().map(|row| row["id"].clone()).collect())
            .unwrap_or_default();
        assert_eq!(open, vec![json!("t-oldest"), json!("t-zebra"), json!("t-alpha")]);

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["alpha", "oldest"])]);
        assert_eq!(ticket(&app, "t-zebra").await["status"], "open");
    }

    #[tokio::test(start_paused = true)]
    async fn r166_stays_inside_95s_window_an_opponent_both_windows_refuse_is_not_paired_at_all() {
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-low", profile_id: "low", rating: 1000, waited_ms: 1_000, mode: "bo1" },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-high", profile_id: "high", rating: 1300, waited_ms: 500, mode: "bo1" },
        )
        .await;

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert!(matches_table(&app).await.is_empty());
        assert_eq!(open_count(&app).await, 2);

        // Once both windows widen past the gap, the two pair (§9.5; R640001 caps at MAX_FAIR_GAP, still past
        // it).
        tokio::time::advance(Duration::from_millis(120_000)).await;
        // SPEC §11 R897000: the wait outlasts a presence window, so both are heard from before the sweep.
        app.queue_presence.touch("low", now_ms());
        app.queue_presence.touch("high", now_ms());
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["high", "low"])]);
    }
}

// SPEC §11 R897000 — an abandoned ticket expires before it seats anyone

mod r897000_an_abandoned_ticket_expires_before_it_seats_anyone {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r897000_stale_tickets_are_canceled_by_the_sweep_and_pair_nobody() {
        let app = test_app().await;
        for (id, profile_id) in [("t-gone-1", "gone-1"), ("t-gone-2", "gone-2")] {
            seed_unheard_ticket(&app, SeedTicket { id, profile_id, rating: 1000, waited_ms: 0, mode: "bo1" })
                .await;
        }
        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert!(matches_table(&app).await.is_empty());
        for id in ["t-gone-1", "t-gone-2"] {
            assert_eq!(ticket(&app, id).await["status"], "cancelled");
        }
        assert_eq!(open_count(&app).await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_an_expired_ticket_drops_its_seed_and_seat_holds() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let token = active_profile(&app, "pin-gone", 1000.0).await;
        let [one, ..] = decks_from();
        let deck_id = save_deck_for(&app, "pin-gone", &one, "pin-gone's deck").await;
        let (status, queued) = enqueue_with(
            &app,
            &token,
            json!({ "mode": "bo1", "deckId": deck_id, "seed": "gone-seed", "seat": "p1" }),
        )
        .await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!((e2e_seed_count(), e2e_seat_count()), (1, 1));
        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;

        try_pair(&app).await.expect("a sweep");

        assert_eq!(open_count(&app).await, 0);
        assert_eq!((e2e_seed_count(), e2e_seat_count()), (0, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_a_ticket_that_keeps_being_touched_never_expires() {
        let app = test_app().await;
        for (id, profile_id) in [("t-kept-1", "kept-1"), ("t-kept-2", "kept-2")] {
            seed_ticket(&app, SeedTicket { id, profile_id, rating: 1000, waited_ms: 0, mode: "bo1" }).await;
        }
        for _ in 0..3 {
            tokio::time::advance(Duration::from_millis(6_000)).await;
            app.queue_presence.touch("kept-1", now_ms());
            app.queue_presence.touch("kept-2", now_ms());
        }

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["kept-1", "kept-2"])]);
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_any_signed_in_request_refreshes_the_ticket() {
        let app = test_app().await;
        let token = active_profile(&app, "polling", 1000.0).await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-polling", profile_id: "polling", rating: 1000, waited_ms: 0, mode: "bo1" },
        )
        .await;
        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS - 1_000) as u64)).await;
        let (status, _) = request(&app, "GET", "/api/auth/me", &token, None).await;
        assert_eq!(status, 200);
        tokio::time::advance(Duration::from_millis(6_000)).await;

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert_eq!(ticket(&app, "t-polling").await["status"], "open");
    }

    #[tokio::test(start_paused = true)]
    async fn r6313000_a_stale_ticket_on_the_old_epoch_stays_open_past_the_listening_window() {
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-fresh", profile_id: "fresh", rating: 1000, waited_ms: 0, mode: "bo1" },
        )
        .await;
        let heard = now_ms();
        app.queue_presence.touch("fresh", heard);
        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;
        // A newer server has booted: the players' requests reach it, so this one hears nothing.
        fake_lock(&app).await.tables.seat_epoch += 1;

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert!(report.failed.is_empty());
        assert_eq!(ticket(&app, "t-fresh").await["status"], "open");
        assert_eq!(app.queue_presence.last_heard("fresh"), Some(heard));
    }

    /// Sweeps each `SERIES_POLL_SECONDS`, touching `heard` as a client would; yields the seconds waited when
    /// the two paired.
    async fn sweep_every_poll(app: &Arc<App>, heard: &[&str]) -> Option<i64> {
        let mut waited = 0;
        while waited < RATING_WINDOW_FULL_AFTER_SECONDS {
            tokio::time::advance(Duration::from_secs(SERIES_POLL_SECONDS as u64)).await;
            waited += SERIES_POLL_SECONDS;
            for profile_id in heard {
                app.queue_presence.touch(profile_id, now_ms());
            }
            if try_pair(app).await.expect("a sweep").made == 1 {
                return Some(waited);
            }
        }
        None
    }

    const WINDOW_GAP: i64 = RATING_WINDOW_START + 3 * RATING_WINDOW_WIDEN_BY;
    const WINDOW_REACHES_GAP_AFTER_SECONDS: i64 =
        (WINDOW_GAP - RATING_WINDOW_START) / RATING_WINDOW_WIDEN_BY * RATING_WINDOW_WIDEN_EVERY_SECONDS;

    const _: () = assert!(WINDOW_REACHES_GAP_AFTER_SECONDS * 1_000 > QUEUE_TICKET_STALE_MS);

    async fn seed_far_apart(app: &App, ids: [(&str, &str, i64); 2]) {
        for (id, profile_id, rating) in ids {
            seed_ticket(app, SeedTicket { id, profile_id, rating, waited_ms: 0, mode: "bo1" }).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_two_heard_tickets_wait_out_the_rating_window_past_the_ttl() {
        let app = test_app().await;
        seed_far_apart(&app, [("t-near", "near", 1000), ("t-far", "far", 1000 + WINDOW_GAP)]).await;

        let paired_after = sweep_every_poll(&app, &["near", "far"]).await;

        assert_eq!(paired_after, Some(WINDOW_REACHES_GAP_AFTER_SECONDS));
        assert_eq!(paired_profiles(&app).await.len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_a_silent_ticket_does_not_outwait_the_rating_window() {
        let app = test_app().await;
        seed_far_apart(&app, [("t-near", "near", 1000), ("t-far", "far", 1000 + WINDOW_GAP)]).await;

        let paired_after = sweep_every_poll(&app, &["near"]).await;

        assert_eq!(paired_after, None);
        assert_eq!(ticket(&app, "t-far").await["status"], "cancelled");
        assert_eq!(ticket(&app, "t-near").await["status"], "open");
        assert!(matches_table(&app).await.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_the_sweep_forgets_a_profile_with_no_ticket_unheard_for_a_window() {
        let app = test_app().await;
        app.queue_presence.touch("browsed", now_ms());
        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;
        app.queue_presence.touch("fresh", now_ms());

        try_pair(&app).await.expect("a sweep");

        assert_eq!(app.queue_presence.last_heard("browsed"), None);
        assert!(app.queue_presence.last_heard("fresh").is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_the_sweep_judges_a_ticket_on_its_owners_entry_before_forgetting_it() {
        let app = test_app().await;
        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-unheard", profile_id: "unheard", rating: 1000, waited_ms: 0, mode: "bo1" },
        )
        .await;
        app.queue_presence.touch("unheard", now_ms() - QUEUE_TICKET_STALE_MS - 1);

        try_pair(&app).await.expect("a sweep");

        assert_eq!(ticket(&app, "t-unheard").await["status"], "cancelled");
        assert_eq!(app.queue_presence.last_heard("unheard"), None);
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_get_me_answers_queued_while_a_ticket_is_open() {
        let app = test_app().await;
        let token = active_profile(&app, "queuer", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "queuer", &deck, "queuer's deck").await;

        let (_, before) = request(&app, "GET", "/api/auth/me", &token, None).await;
        assert_eq!(before["queued"], false);

        let (status, queued) = enqueue(&app, &token, &deck_id).await;
        assert_eq!(status, 200);
        assert_eq!(queued["status"], "open");
        let (_, during) = request(&app, "GET", "/api/auth/me", &token, None).await;
        assert_eq!(during["queued"], true);

        let (status, _) = cancel(&app, &token).await;
        assert_eq!(status, 200);
        let (_, after) = request(&app, "GET", "/api/auth/me", &token, None).await;
        assert_eq!(after["queued"], false);
    }

    /// A restarted server cancels nothing until it has listened one window: an old ticket never heard from
    /// stays open through it, and the first sweep after cancels it.
    #[tokio::test(start_paused = true)]
    async fn r897000_a_restarted_server_cancels_no_ticket_before_it_has_listened_one_window() {
        let app = test_app().await;
        seed_unheard_ticket(
            &app,
            SeedTicket {
                id: "t-before",
                profile_id: "before",
                rating: 1000,
                waited_ms: 3 * QUEUE_TICKET_STALE_MS,
                mode: "bo1",
            },
        )
        .await;
        assert!(!app.queue_presence.expiry_due(now_ms()));
        assert_eq!(app.queue_presence.last_heard("before"), None);

        try_pair(&app).await.expect("a sweep");
        assert_eq!(ticket(&app, "t-before").await["status"], "open");

        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS + 1) as u64)).await;
        try_pair(&app).await.expect("a sweep");
        assert_eq!(ticket(&app, "t-before").await["status"], "cancelled");
        assert_eq!(open_count(&app).await, 0);
    }
}

// SPEC §11 R9574000 — a request the server is still answering keeps its ticket

mod r9574000_a_request_in_flight_keeps_its_ticket {
    use super::*;

    const PAST_THE_WINDOW_MS: i64 = QUEUE_TICKET_STALE_MS + 1;
    const REQUEST_TIMEOUT_MS: i64 = API_REQUEST_TIMEOUT_SECONDS * MS_PER_SECOND;

    fn waiting(id: &'static str, profile_id: &'static str) -> SeedTicket<'static> {
        SeedTicket { id, profile_id, rating: 1000, waited_ms: 0, mode: "bo1" }
    }

    /// An account this server has already answered once, heard from now, with an open ticket.
    async fn queued_account(app: &Arc<App>, ticket_id: &'static str, profile_id: &'static str) -> String {
        let token = active_profile(app, profile_id, 1000.0).await;
        assert_eq!(request(app, "GET", "/api/auth/me", &token, None).await.0, 200);
        seed_ticket(app, waiting(ticket_id, profile_id)).await;
        token
    }

    fn spawn_request(
        app: &Arc<App>,
        method: &'static str,
        path: &'static str,
        token: &str,
        body: Option<Value>,
    ) -> tokio::task::JoinHandle<(u16, Value)> {
        let (app, token) = (Arc::clone(app), token.to_string());
        tokio::spawn(async move { request(&app, method, path, &token, body).await })
    }

    fn spawn_sweep(app: &Arc<App>) -> tokio::task::JoinHandle<usize> {
        let app = Arc::clone(app);
        tokio::spawn(async move { try_pair(&app).await.expect("a sweep").made })
    }

    /// Lets every spawned task run as far as the store's lock.
    async fn settle() {
        sleep_settled(0).await;
    }

    async fn status_after_a_sweep(app: &Arc<App>, ticket_id: &str) -> Value {
        assert_eq!(try_pair(app).await.expect("a sweep").made, 0);
        ticket(app, ticket_id).await["status"].clone()
    }

    /// A join whose store goes quiet for longer than a window once the join was heard, before its ticket is in;
    /// the join's own sweep then judges the ticket. Its answer.
    async fn slow_join(app: &Arc<App>) -> Value {
        let token = active_profile(app, "joiner", 1000.0).await;
        assert_eq!(request(app, "GET", "/api/auth/me", &token, None).await.0, 200);
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(app, "joiner", &deck, "joiner's deck").await;
        advance(1).await;
        let began = now_ms();
        let store = fake_lock(app).await;
        let join = spawn_request(
            app,
            "POST",
            "/api/queue",
            &token,
            Some(json!({ "mode": "bo1", "deckId": deck_id })),
        );
        settle().await;
        let heard = move |app: &App| app.queue_presence.last_heard("joiner") == Some(began);
        let slow = tokio::spawn(slow_store(Arc::clone(app), heard, PAST_THE_WINDOW_MS));
        settle().await;
        drop(store);

        let (status, answer) = join.await.expect("the join");
        slow.await.expect("the slow store");
        assert_eq!(status, 200, "{answer}");
        assert!(now_ms() - began > QUEUE_TICKET_STALE_MS, "the join outlasted a window");
        assert!(app.queue_presence.expiry_due(now_ms()), "the server has listened one window");
        answer
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_a_ticket_whose_join_is_still_being_answered_is_not_canceled() {
        let app = test_app().await;
        let answer = slow_join(&app).await;

        assert_eq!(answer["status"], "open");
        assert_eq!(open_count(&app).await, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_a_player_gone_after_the_answer_is_canceled_a_window_later() {
        let app = test_app().await;
        let answer = slow_join(&app).await;
        let id = answer["ticketId"].as_str().expect("the ticket's id");
        assert_eq!(app.queue_presence.last_heard("joiner"), Some(now_ms()), "heard as the answer left");

        advance(QUEUE_TICKET_STALE_MS).await;
        assert_eq!(status_after_a_sweep(&app, id).await, "open");
        advance(1).await;
        assert_eq!(status_after_a_sweep(&app, id).await, "cancelled");
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_an_account_whose_read_waits_for_the_store_is_not_canceled() {
        let app = test_app().await;
        let token = queued_account(&app, "t-reading", "reading").await;
        let store = fake_lock(&app).await;
        advance(PAST_THE_WINDOW_MS).await;
        assert!(app.queue_presence.expiry_due(now_ms()));
        // The sweep first: the store's lock is fair, so a read served before it would be heard in time.
        let sweep = spawn_sweep(&app);
        settle().await;
        let read = spawn_request(&app, "GET", "/api/auth/me", &token, None);
        settle().await;
        drop(store);

        assert_eq!(sweep.await.expect("the sweep"), 0);
        assert_eq!(ticket(&app, "t-reading").await["status"], "open");
        let (status, me) = read.await.expect("the read");
        assert_eq!((status, &me["queued"]), (200, &json!(true)), "{me}");
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_a_cut_off_request_counts_as_heard_when_it_ends() {
        let app = test_app().await;
        let token = queued_account(&app, "t-cut-off", "cut-off").await;
        let store = fake_lock(&app).await;
        let read = spawn_request(&app, "GET", "/api/auth/me", &token, None);
        settle().await;
        advance(PAST_THE_WINDOW_MS).await;
        read.abort();
        assert!(read.await.expect_err("it was cut off").is_cancelled());
        drop(store);

        assert_eq!(app.queue_presence.last_heard("cut-off"), Some(now_ms()));
        assert_eq!(status_after_a_sweep(&app, "t-cut-off").await, "open");
        advance(PAST_THE_WINDOW_MS).await;
        assert_eq!(status_after_a_sweep(&app, "t-cut-off").await, "cancelled", "its hold went with it");
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_one_of_two_requests_ending_leaves_the_other_holding() {
        let app = test_app().await;
        seed_ticket(&app, waiting("t-two", "two-requests")).await;
        let first = app.queue_presence.hold("two-requests");
        let second = app.queue_presence.hold("two-requests");
        drop(first);
        advance(PAST_THE_WINDOW_MS).await;
        assert_eq!(status_after_a_sweep(&app, "t-two").await, "open");

        drop(second);
        advance(PAST_THE_WINDOW_MS).await;
        assert_eq!(status_after_a_sweep(&app, "t-two").await, "cancelled");
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_a_refused_request_keeps_no_ticket() {
        let app = test_app().await;
        let token = queued_account(&app, "t-banned", "banned").await;
        let heard = app.queue_presence.last_heard("banned");
        assert_eq!(heard, Some(now_ms()));
        q!(app, profiles_set_status("banned", ProfileStatus::Banned));
        advance(PAST_THE_WINDOW_MS).await;

        let (status, body) = request(&app, "DELETE", "/api/queue", &token, None).await;

        assert_eq!((status, &body["error"]["code"]), (403, &json!("account_banned")), "{body}");
        assert_eq!(app.queue_presence.last_heard("banned"), heard);
        assert_eq!(status_after_a_sweep(&app, "t-banned").await, "cancelled");

        // Past the account's budget, on a server that has not resolved the account yet (R2478000).
        let token = active_profile(&app, "flooding", 1000.0).await;
        while app.limiter.allow(&account_key("flooding"), now_ms()) {}
        assert_eq!(request(&app, "GET", "/api/auth/me", &token, None).await.0, 429);
        for key in ["flooding", "user-flooding"] {
            assert_eq!(app.queue_presence.last_heard(key), None, "{key}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_a_hold_ends_at_the_clients_own_timeout() {
        let app = test_app().await;
        seed_ticket(&app, waiting("t-dead", "dead-socket")).await;
        let first = app.queue_presence.hold("dead-socket");
        advance(1_000).await;
        // The newest request's own timeout counts.
        let newest = app.queue_presence.hold("dead-socket");
        advance(REQUEST_TIMEOUT_MS).await;
        assert_eq!(status_after_a_sweep(&app, "t-dead").await, "open");

        advance(1).await;
        assert_eq!(status_after_a_sweep(&app, "t-dead").await, "cancelled");
        drop((first, newest));
    }

    #[tokio::test(start_paused = true)]
    async fn r9574000_a_ticket_heard_while_the_sweep_cancels_others_stays_open() {
        let app = test_app().await;
        seed_ticket(&app, SeedTicket { waited_ms: 1_000, ..waiting("t-gone", "gone") }).await;
        seed_ticket(&app, waiting("t-back", "back")).await;
        advance(PAST_THE_WINDOW_MS).await;
        let weak = Arc::downgrade(&app);
        fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
            if method == "tickets.cancel" {
                weak.upgrade().expect("the app").queue_presence.touch("back", now_ms());
            }
            Ok(())
        }));

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);

        assert_eq!(ticket(&app, "t-gone").await["status"], "cancelled");
        assert_eq!(ticket(&app, "t-back").await["status"], "open");
        assert_eq!(app.queue_presence.last_heard("back"), Some(now_ms()));
    }
}

// SPEC §11 R8775000 — a restarted server seats nobody it has not heard from

mod r8775000_a_new_server_seats_nobody_it_has_not_heard_from {
    use super::*;

    fn assert_inside_the_listening_window(app: &App) {
        assert!(!app.queue_presence.expiry_due(now_ms()));
    }

    fn old(
        id: &'static str,
        profile_id: &'static str,
        waited_ms: i64,
        mode: &'static str,
    ) -> SeedTicket<'static> {
        SeedTicket { id, profile_id, rating: 1000, waited_ms, mode }
    }

    #[tokio::test(start_paused = true)]
    async fn r8775000_a_new_server_pairs_no_unheard_ticket_with_a_waiting_person() {
        for mode in ["bo1", "bo3"] {
            let app = test_app().await;
            let token = active_profile(&app, "silent", 1000.0).await;
            seed_unheard_ticket(&app, old("t-silent", "silent", 3 * QUEUE_TICKET_STALE_MS, mode)).await;
            seed_ticket(&app, old("t-waiting", "waiting", QUEUE_TICKET_STALE_MS, mode)).await;
            assert_inside_the_listening_window(&app);

            assert_eq!(try_pair(&app).await.expect("a sweep").made, 0, "{mode}");
            assert_eq!(open_count(&app).await, 2, "{mode}");
            assert!(matches_table(&app).await.is_empty(), "{mode}");
            assert!(fake_lock(&app).await.tables.series.is_empty(), "{mode}");

            let (status, _) = request(&app, "GET", "/api/auth/me", &token, None).await;
            assert_eq!(status, 200);
            assert_inside_the_listening_window(&app);
            assert_eq!(try_pair(&app).await.expect("a sweep").made, 1, "{mode}");
            assert_eq!(open_count(&app).await, 0, "{mode}");
            let series = fake_lock(&app).await.tables.series.len();
            assert_eq!(series, usize::from(mode == "bo3"), "{mode}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r8775000_an_unheard_ticket_does_not_hold_up_the_others() {
        let app = test_app().await;
        seed_unheard_ticket(&app, old("t-silent", "silent", 4 * QUEUE_TICKET_STALE_MS, "bo1")).await;
        seed_ticket(&app, old("t-one", "one", 2 * QUEUE_TICKET_STALE_MS, "bo1")).await;
        seed_ticket(&app, old("t-two", "two", QUEUE_TICKET_STALE_MS, "bo1")).await;
        assert_inside_the_listening_window(&app);

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);

        assert_eq!(paired_profiles(&app).await, vec![json!(["one", "two"])]);
        assert_eq!(ticket(&app, "t-silent").await["status"], "open");
    }

    #[tokio::test(start_paused = true)]
    async fn r8775000_a_ticket_enqueued_on_the_new_server_pairs_at_once() {
        let app = test_app().await;
        for profile_id in ["new-one", "new-two"] {
            let token = active_profile(&app, profile_id, 1000.0).await;
            let [deck, ..] = decks_from();
            let deck_id = save_deck_for(&app, profile_id, &deck, "a deck").await;
            let (status, queued) = enqueue(&app, &token, &deck_id).await;
            assert_eq!(status, 200, "{queued}");
        }
        assert_inside_the_listening_window(&app);
        assert_eq!(paired_profiles(&app).await, vec![json!(["new-one", "new-two"])]);

        // A ticket not heard from is stale only once strictly older than the window.
        let app = test_app().await;
        seed_unheard_ticket(&app, old("t-edge", "edge", QUEUE_TICKET_STALE_MS, "bo1")).await;
        seed_unheard_ticket(&app, old("t-young", "young", 0, "bo1")).await;
        assert_inside_the_listening_window(&app);
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["edge", "young"])]);
    }
}

// SPEC §11 R5159000 — a ticket opened before a card patch ends at the next sweep

mod r5159000_a_ticket_from_before_a_patch_ends_at_the_next_sweep {
    use super::*;

    /// PREMISE: this server has not listened one window, so R897000's expiry cancels nothing; only the stamp
    /// does.
    fn assert_inside_the_listening_window(app: &App) {
        assert!(!app.queue_presence.expiry_due(now_ms()));
    }

    /// One ticket stamped `OLDER_CATALOG` and one current, of `mode` and one rating, which would pair but for
    /// the stamp; the sweep cancels the older and leaves the current open.
    async fn older_and_current_ticket_of(mode: &str) {
        let app = test_app().await;
        assert_inside_the_listening_window(&app);
        let seed = |id, profile_id| SeedTicket { id, profile_id, rating: 1000, waited_ms: 0, mode };
        seed_ticket_stamped(&app, seed("t-older", "older"), OLDER_CATALOG).await;
        seed_ticket(&app, seed("t-current", "current")).await;

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 0, "{mode}");
        assert!(report.failed.is_empty(), "{mode}");
        assert!(matches_table(&app).await.is_empty(), "{mode}");
        assert!(series_table(&app).await.is_empty(), "{mode}");
        assert_eq!(ticket(&app, "t-older").await["status"], "cancelled", "{mode}");
        assert_eq!(ticket(&app, "t-current").await["status"], "open", "{mode}");
        assert_eq!(open_count(&app).await, 1, "{mode}");
    }

    #[tokio::test(start_paused = true)]
    async fn r5159000_an_open_ticket_stamped_before_a_patch_is_canceled_and_the_player_reads_queued_false() {
        let app = test_app().await;
        let token = active_profile(&app, "queuer", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "queuer", &deck, "queuer's deck").await;
        let (status, queued) = enqueue(&app, &token, &deck_id).await;
        assert_eq!(status, 200);
        let ticket_id = queued["ticketId"].as_str().expect("the ticket's id").to_string();
        let (_, during) = request(&app, "GET", "/api/auth/me", &token, None).await;
        assert_eq!(during["queued"], true);
        restamp_older(&app, &ticket_id).await;
        assert_inside_the_listening_window(&app);

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert_eq!(ticket(&app, &ticket_id).await["status"], "cancelled");
        assert_eq!(open_count(&app).await, 0);
        assert!(matches_table(&app).await.is_empty());
        assert_eq!(in_match_of(&app, "queuer").await, Value::Null);
        let (_, after) = request(&app, "GET", "/api/auth/me", &token, None).await;
        assert_eq!(after["queued"], false);
    }

    #[tokio::test(start_paused = true)]
    async fn r5159000_a_ticket_stamped_before_a_patch_drops_its_seed_and_seat_holds() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let token = active_profile(&app, "pin-old", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "pin-old", &deck, "pin-old's deck").await;
        let (status, queued) = enqueue_with(
            &app,
            &token,
            json!({ "mode": "bo1", "deckId": deck_id, "seed": "old-seed", "seat": "p2" }),
        )
        .await;
        assert_eq!(status, 200, "{queued}");
        let ticket_id = queued["ticketId"].as_str().expect("the ticket's id").to_string();
        assert_eq!((e2e_seed_count(), e2e_seat_count()), (1, 1));
        restamp_older(&app, &ticket_id).await;
        assert_inside_the_listening_window(&app);

        try_pair(&app).await.expect("a sweep");

        assert_eq!(ticket(&app, &ticket_id).await["status"], "cancelled");
        assert_eq!((e2e_seed_count(), e2e_seat_count()), (0, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn r5159000_of_two_best_of_1_tickets_that_would_pair_the_older_is_canceled_and_the_current_stays_open()
     {
        older_and_current_ticket_of("bo1").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r5159000_of_two_conquest_tickets_that_would_pair_the_older_is_canceled_and_no_series_is_made() {
        older_and_current_ticket_of("bo3").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r5159000_of_two_all_random_tickets_that_would_pair_the_older_is_canceled_and_the_current_stays_open()
     {
        older_and_current_ticket_of("random").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r5159000_the_sweep_goes_on_to_pair_the_current_tickets_after_a_cancel() {
        let app = test_app().await;
        assert_inside_the_listening_window(&app);
        let seed = |id, profile_id| SeedTicket { id, profile_id, rating: 1000, waited_ms: 0, mode: "bo1" };
        seed_ticket_stamped(&app, seed("t-older", "older"), OLDER_CATALOG).await;
        seed_ticket(&app, seed("t-c1", "c1")).await;
        seed_ticket(&app, seed("t-c2", "c2")).await;

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["c1", "c2"])]);
        assert_eq!(ticket(&app, "t-older").await["status"], "cancelled");
        assert_eq!(in_match_of(&app, "older").await, Value::Null);
    }

    #[tokio::test(start_paused = true)]
    async fn r5159000_a_sweep_on_the_old_epoch_cancels_no_ticket() {
        let app = test_app().await;
        seed_ticket_stamped(
            &app,
            SeedTicket { id: "t-older", profile_id: "older", rating: 1000, waited_ms: 0, mode: "bo1" },
            OLDER_CATALOG,
        )
        .await;
        // A newer server has booted: the queue is its, whose version this one may not share.
        fake_lock(&app).await.tables.seat_epoch += 1;

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert!(report.failed.is_empty());
        assert_eq!(ticket(&app, "t-older").await["status"], "open");
    }
}

// R167

mod r167_r108_r143_how_a_player_leaves_the_queue {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r167_cancels_an_open_ticket_and_says_so() {
        let app = test_app().await;
        let token = active_profile(&app, "leaver", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "leaver", &deck, "leaver's deck").await;

        let (status, queued) = enqueue(&app, &token, &deck_id).await;
        let ticket_id = queued["ticketId"].as_str().unwrap_or("").to_string();
        assert_eq!(status, 200);
        assert!(!ticket_id.is_empty());
        assert_eq!(open_count(&app).await, 1);

        let (status, body) = cancel(&app, &token).await;

        assert_eq!(status, 200);
        assert_eq!(body, json!({ "cancelled": true, "ticketId": ticket_id }));
        assert_eq!(ticket(&app, &ticket_id).await["status"], "cancelled");
        assert_eq!(open_count(&app).await, 0);

        // §9.5's enqueue condition holds again, which is why R167 exists.
        let (status, again) = enqueue(&app, &token, &deck_id).await;
        assert_eq!(status, 200);
        assert_ne!(again["ticketId"], json!(ticket_id));
    }

    #[tokio::test(start_paused = true)]
    async fn r167_is_idempotent_a_second_cancel_is_told_nothing_was_canceled_not_given_an_error() {
        let app = test_app().await;
        let token = active_profile(&app, "twice", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "twice", &deck, "twice's deck").await;

        let ticket_id =
            enqueue(&app, &token, &deck_id).await.1["ticketId"].as_str().unwrap_or("").to_string();
        assert_eq!(cancel(&app, &token).await.1["cancelled"], true);

        let (status, second) = cancel(&app, &token).await;

        assert_eq!(status, 200);
        assert_eq!(second, json!({ "cancelled": false }));
        assert_eq!(ticket(&app, &ticket_id).await["status"], "cancelled");
        assert_eq!(tickets_table(&app).await.len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r167_never_unmakes_a_pairing_a_ticket_paired_a_moment_earlier_reports_nothing_canceled() {
        let app = test_app().await;
        let one = active_profile(&app, "p-one", 1000.0).await;
        let two = active_profile(&app, "p-two", 1000.0).await;
        let [first_deck, second_deck, _] = decks_from();
        let deck_one = save_deck_for(&app, "p-one", &first_deck, "p-one's deck").await;
        let deck_two = save_deck_for(&app, "p-two", &second_deck, "p-two's deck").await;

        let first_ticket =
            enqueue(&app, &one, &deck_one).await.1["ticketId"].as_str().unwrap_or("").to_string();
        let (_, paired) = enqueue(&app, &two, &deck_two).await;

        // PREMISE: R167's race happened: the sweeper on enqueue paired them.
        assert_eq!(paired["status"], "matched");
        assert_ne!(paired["matchId"], Value::Null);
        assert_eq!(ticket(&app, &first_ticket).await["status"], "matched");

        let (status, late) = cancel(&app, &one).await;

        assert_eq!(status, 200);
        assert_eq!(late, json!({ "cancelled": false }));
        let stands = ticket(&app, &first_ticket).await;
        assert_eq!(stands["status"], "matched");
        assert_eq!(stands["matchId"], paired["matchId"]);
        assert_eq!(matches_table(&app).await.len(), 1);
        assert_eq!(in_match_of(&app, "p-one").await, paired["matchId"]);
    }

    #[tokio::test(start_paused = true)]
    async fn r9565000_a_ticket_claimed_between_the_read_and_the_cancel_is_answered_not_canceled() {
        let app = test_app().await;
        let token = active_profile(&app, "raced", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "raced", &deck, "raced's deck").await;
        let ticket_id =
            enqueue(&app, &token, &deck_id).await.1["ticketId"].as_str().unwrap_or("").to_string();
        fake_lock(&app).await.before_call = Some(Arc::new(|method: &str, tables: &mut FakeTables| {
            if method == "tickets.cancel" {
                for ticket in &mut tables.tickets {
                    ticket.status = jackioh_server::db::store::TicketStatus::Matched;
                    ticket.match_id = Some("m-raced".to_string());
                }
            }
            CallOutcome::Proceed
        }));

        let (status, body) = cancel(&app, &token).await;
        fake_lock(&app).await.before_call = None;

        assert_eq!(status, 200);
        assert_eq!(body, json!({ "cancelled": false }));
        let stands = ticket(&app, &ticket_id).await;
        assert_eq!(stands["status"], "matched");
        assert_eq!(stands["matchId"], "m-raced");
        assert!(app.queue_presence.last_heard("raced").is_some(), "the presence entry stays");
    }

    #[tokio::test(start_paused = true)]
    async fn r167_answers_a_player_who_was_never_queued_the_same_way_with_no_error_to_act_on() {
        let app = test_app().await;
        let token = active_profile(&app, "never-queued", 1000.0).await;

        let (status, body) = cancel(&app, &token).await;

        assert_eq!(status, 200);
        assert_eq!(body, json!({ "cancelled": false }));
        assert!(tickets_table(&app).await.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn r167s_cancel_is_94_gated_like_the_rest_of_the_queue_a_pending_account_gets_403() {
        let app = test_app().await;
        let token = pending_profile(&app, "pending").await;

        let (status, body) = cancel(&app, &token).await;

        assert_eq!(status, 403);
        assert_eq!(body["error"]["code"], "account_pending");
    }
}

/// BUILD M6-T1, §9.4: pending accounts get 403 on the queue; R167 governs leaving.
mod section_94s_gate_on_the_queue {
    use super::*;

    #[test]
    fn declares_both_queue_mutations_active_so_the_gate_is_on_the_route_and_not_in_a_handler() {
        let declared: Vec<(String, bool)> = ROUTES
            .iter()
            .filter(|route| route.1 == "/api/queue")
            .map(|route| (route.0.to_string(), matches!(route.2, AuthLevel::Active)))
            .collect();
        // The 403 is §9.4's gate, which holds only while these say `Active`.
        assert_eq!(declared, vec![("POST".to_string(), true), ("DELETE".to_string(), true)]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_pending_account_gets_403_from_post_api_queue_and_nothing_is_queued_on_the_way_out() {
        let app = test_app().await;
        let token = pending_profile(&app, "pending").await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "pending", &deck, "pending's deck").await;

        let (status, body) = enqueue(&app, &token, &deck_id).await;

        assert_eq!(status, 403);
        assert_eq!(body["error"]["code"], "account_pending");
        assert!(tickets_table(&app).await.is_empty());
        assert_eq!(open_count(&app).await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn the_control_the_same_profile_and_the_same_request_queue_fine_once_the_account_is_active() {
        let app = test_app().await;
        let token = pending_profile(&app, "activating").await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "activating", &deck, "activating's deck").await;

        assert_eq!(enqueue(&app, &token, &deck_id).await.0, 403);

        q!(app, profiles_set_status("activating", from(json!("active"))));
        let (status, body) = enqueue(&app, &token, &deck_id).await;

        assert_eq!(status, 200);
        assert_eq!(body["status"], "open");
    }
}

/// §9.8, §9.4: a deck saved after enqueue does not reach the ticket; the control saves before, so deck B
/// plays.
mod section_98_decks_are_frozen_into_the_queue_ticket {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_deck_saved_after_enqueue_does_not_change_the_match_that_ticket_becomes() {
        let app = test_app().await;
        let swapper = active_profile(&app, "swapper", 1000.0).await;
        let rival = active_profile(&app, "rival", 1000.0).await;
        let [frozen, rival_cards, substitute] = decks_from();
        let deck_id = next_uuid();
        assert_eq!(save(&app, &swapper, &deck_id, &frozen, None).await, 200);
        let rival_deck = save_deck_for(&app, "rival", &rival_cards, "rival's deck").await;

        assert!(!frozen.is_empty());
        assert!(frozen.iter().all(|card_id| !substitute.contains(card_id)));

        let (_, queued) = enqueue_with(&app, &swapper, json!({ "mode": "bo1", "deckId": deck_id })).await;
        let ticket_id = queued["ticketId"].as_str().unwrap_or("").to_string();
        assert_eq!(queued["status"], "open");
        assert_eq!(ticket(&app, &ticket_id).await["deck"], json!(frozen));

        assert_eq!(save(&app, &swapper, &deck_id, &substitute, None).await, 200);
        let saved = q!(app, decks_get(&deck_id)).map(|deck| to_json(&deck)).unwrap_or(Value::Null);
        assert_eq!(saved["cards"], json!(substitute));
        assert_eq!(ticket(&app, &ticket_id).await["deck"], json!(frozen));

        let (_, paired) = enqueue_with(&app, &rival, json!({ "mode": "bo1", "deckId": rival_deck })).await;
        assert_eq!(paired["status"], "matched");
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();

        assert_eq!(seat_deck(&app, &match_id, "swapper").await, json!(frozen));
        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).unwrap_or(Value::Null);
        assert!(!row["decks"].to_string().contains(&format!("\"{}\"", substitute[0])));
    }

    #[tokio::test(start_paused = true)]
    async fn the_control_the_same_swap_made_before_the_enqueue_is_the_deck_the_match_uses() {
        // Control: the save moves before enqueue, so the match uses deck B.
        let app = test_app().await;
        let swapper = active_profile(&app, "early", 1000.0).await;
        let rival = active_profile(&app, "late", 1000.0).await;
        let [first, rival_cards, substitute] = decks_from();
        let deck_id = next_uuid();
        assert_eq!(save(&app, &swapper, &deck_id, &first, None).await, 200);
        let rival_deck = save_deck_for(&app, "late", &rival_cards, "late's deck").await;

        assert_eq!(save(&app, &swapper, &deck_id, &substitute, None).await, 200);

        let (_, queued) = enqueue_with(&app, &swapper, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(ticket(&app, queued["ticketId"].as_str().unwrap_or("")).await["deck"], json!(substitute));

        let (_, paired) = enqueue_with(&app, &rival, json!({ "mode": "bo1", "deckId": rival_deck })).await;
        assert_eq!(paired["status"], "matched");
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();
        assert_eq!(seat_deck(&app, &match_id, "early").await, json!(substitute));
    }
}

// R257 — queue modes

mod r257_queue_modes {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r257_queues_best_of_1_by_deck_id_and_refuses_the_legacy_body_with_no_mode() {
        let app = test_app().await;
        let modern = active_profile(&app, "modern", 1000.0).await;
        let legacy = active_profile(&app, "legacy", 1000.0).await;
        let [one, two, _] = decks_from();
        let deck_id = save_deck_for(&app, "modern", &one, "modern's deck").await;
        save_deck_for(&app, "legacy", &one, "older").await;
        tokio::time::advance(Duration::from_millis(1_000)).await;
        let younger = save_deck_for(&app, "legacy", &two, "younger").await;

        let (status, _) = enqueue_with(&app, &legacy, json!({ "deckIndex": 1 })).await;
        assert_eq!(status, 400);
        assert!(tickets_table(&app).await.is_empty());

        let (_, first) = enqueue_with(&app, &modern, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(first["status"], "open");
        assert_eq!(first["matchId"], Value::Null);
        assert_eq!(first["seriesId"], Value::Null);
        assert_eq!(first["mode"], "bo1");

        let (_, second) = enqueue(&app, &legacy, &younger).await;
        assert_eq!(second["status"], "matched");
        assert_eq!(second["mode"], "bo1");
        assert_eq!(second["seriesId"], Value::Null);
        let match_id = second["matchId"].as_str().expect("a match id").to_string();
        assert_eq!(matches_table(&app).await.first().map(|row| row["id"].clone()), Some(json!(match_id)));
        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).unwrap_or(Value::Null);
        // R604: a match the queue paired is ranked; R376: its mode is read off the tickets.
        assert_eq!(row["ranked"], true);
        assert_eq!(to_json(&q!(app, matches_mode_of(&match_id))), json!("bo1"));

        assert_eq!(seat_deck(&app, &match_id, "modern").await, json!(one));
        assert_eq!(seat_deck(&app, &match_id, "legacy").await, json!(two));
        for id in ["modern", "legacy"] {
            assert_eq!(in_match_of(&app, id).await, json!(match_id));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r257_never_pairs_tickets_of_different_modes_however_long_they_have_waited() {
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-bo1", profile_id: "one", rating: 1000, waited_ms: 90_000, mode: "bo1" },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-bo3", profile_id: "three", rating: 1000, waited_ms: 80_000, mode: "bo3" },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-rnd", profile_id: "random", rating: 1000, waited_ms: 70_000, mode: "random" },
        )
        .await;

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert!(matches_table(&app).await.is_empty());
        assert!(series_table(&app).await.is_empty());
        assert_eq!(open_count(&app).await, 3);

        // Control: a second All Random ticket pairs with the first, though older Bo1 and Bo3 tickets wait.
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-rnd-2",
                profile_id: "random-2",
                rating: 1000,
                waited_ms: 10_000,
                mode: "random",
            },
        )
        .await;
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["random", "random-2"])]);
        assert_eq!(ticket(&app, "t-bo1").await["status"], "open");
        assert_eq!(ticket(&app, "t-bo3").await["status"], "open");
    }

    #[tokio::test(start_paused = true)]
    async fn r257_makes_a_best_of_3_pair_a_series_r259_the_older_ticket_is_series_p1_and_no_match_starts() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let older = active_profile(&app, "older", 1000.0).await;
        let younger = active_profile(&app, "younger", 1000.0).await;
        let older_trio = save_trio_for(&app, "older", None, "older's trio").await;
        let younger_trio = save_trio_for(&app, "younger", None, "younger's trio").await;

        let (_, first) =
            enqueue_with(&app, &older, json!({ "mode": "bo3", "trioId": older_trio, "seed": "series-seed" }))
                .await;
        assert_eq!(first["status"], "open");
        assert_eq!(first["mode"], "bo3");
        assert_eq!(first["seriesId"], Value::Null);
        let first_ticket = first["ticketId"].as_str().unwrap_or("").to_string();
        let frozen = ticket(&app, &first_ticket).await;
        assert_eq!(frozen["deck"], json!([]));
        let names: Vec<Value> = frozen["trio"]["decks"]
            .as_array()
            .map(|decks| decks.iter().map(|deck| deck["name"].clone()).collect())
            .unwrap_or_default();
        assert_eq!(names, vec![json!("older one"), json!("older two"), json!("older three")]);

        tokio::time::advance(Duration::from_millis(1_000)).await;
        let (_, second) =
            enqueue_with(&app, &younger, json!({ "mode": "bo3", "trioId": younger_trio })).await;

        let series = series_table(&app).await;
        let series = series.first().cloned().expect("a series");
        assert_eq!(second["status"], "matched");
        assert_eq!(second["mode"], "bo3");
        assert_eq!(second["matchId"], Value::Null);
        assert_eq!(second["seriesId"], series["id"]);
        assert_eq!(series["ranked"], true);
        let sides: Vec<Value> = series["sides"]
            .as_array()
            .map(|sides| sides.iter().map(|side| side["profileId"].clone()).collect())
            .unwrap_or_default();
        // R263: game 1's match id is the claim's. R1989000: sides index 0 is the coin winner, not the older
        // ticket.
        let older_is_p1 = seat_coin_p1_first("series-seed");
        let (first, second) = if older_is_p1 { ("older", "younger") } else { ("younger", "older") };
        assert_eq!(sides, vec![json!(first), json!(second)]);
        if older_is_p1 {
            assert_eq!(series["sides"][0]["trio"], frozen["trio"]);
            assert_eq!(series["sides"][1]["trio"]["name"], "younger's trio");
        } else {
            assert_eq!(series["sides"][0]["trio"]["name"], "younger's trio");
            assert_eq!(series["sides"][1]["trio"], frozen["trio"]);
        }
        assert_eq!(series["nextMatchId"], ticket(&app, &first_ticket).await["matchId"]);
        assert_eq!(series["seedBase"], "series-seed");
        assert_eq!(e2e_seed_count(), 0);
        assert!(to_json(&q!(app, matches_live())).as_array().is_some_and(Vec::is_empty));
        let profiles = to_json(&fake_lock(&app).await.tables.profiles);
        assert!(
            profiles
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| nullable(row, "inMatchId").is_null()))
        );
    }
}

// R640001 — the window stops at MAX_FAIR_GAP

mod r640001_the_window_stops_at_max_fair_gap {
    use super::*;

    #[test]
    fn r640001_the_window_widens_as_before_and_stops_at_max_fair_gap() {
        let step = RATING_WINDOW_WIDEN_EVERY_SECONDS as f64;
        let full = RATING_WINDOW_FULL_AFTER_SECONDS as f64;
        assert_eq!(rating_window(0.0), RATING_WINDOW_START as f64);
        assert_eq!(rating_window(step), (RATING_WINDOW_START + RATING_WINDOW_WIDEN_BY) as f64);
        assert!(rating_window(full - step) < MAX_FAIR_GAP as f64);
        assert_eq!(rating_window(full), MAX_FAIR_GAP as f64);
        assert_eq!(rating_window(86_400.0), MAX_FAIR_GAP as f64);
    }

    #[tokio::test(start_paused = true)]
    async fn r640001_never_pairs_two_people_further_apart_than_max_fair_gap_however_long_they_wait() {
        const HOUR_MS: i64 = 3_600_000;
        let app = test_app().await;
        let t =
            |id, profile_id, rating, waited_ms| SeedTicket { id, profile_id, rating, waited_ms, mode: "bo1" };
        seed_ticket(&app, t("t-low", "low", 1000, HOUR_MS + 1_000)).await;
        seed_ticket(&app, t("t-far", "far", 1000 + MAX_FAIR_GAP + 1, HOUR_MS)).await;
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert!(matches_table(&app).await.is_empty());

        seed_ticket(&app, t("t-edge", "edge", 1000 + MAX_FAIR_GAP, RATING_WINDOW_FULL_AFTER_SECONDS * 1000))
            .await;
        expect_qualifies(
            (1000, HOUR_MS + 1_000),
            (1000 + MAX_FAIR_GAP, RATING_WINDOW_FULL_AFTER_SECONDS * 1000),
        );
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["edge", "low"])]);
        assert_eq!(ticket(&app, "t-far").await["status"], "open");
    }
}

// R640002 — the queue readout

mod r640002_the_queue_readout {
    use super::*;

    async fn claimed_pair(app: &App, ids: [&str; 2], mode: &str, waits_ms: [i64; 2]) {
        for (id, waited_ms) in ids.into_iter().zip(waits_ms) {
            seed_ticket(app, SeedTicket { id, profile_id: id, rating: 1000, waited_ms, mode }).await;
        }
        let match_id = format!("match-{}", ids[0]);
        assert!(q!(app, tickets_claim_pair(ids[0], ids[1], &match_id, now_ms())));
    }

    async fn ended(app: &App, match_id: &str, players: [&str; 2]) {
        q!(
            app,
            results_insert(&from(json!({
                "matchId": match_id,
                "players": players,
                "winnerProfileId": players[0],
                "reason": "concede",
                "turns": 3,
                "endedAt": now_ms(),
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
            })))
        );
    }

    #[test]
    fn r640002_the_expected_wait_is_the_upper_quartile_rounded_up_to_the_next_step() {
        assert_eq!(expected_wait_seconds(&[]), None);
        assert_eq!(expected_wait_seconds(&[1_000; 4]), None, "too few to say");
        assert_eq!(expected_wait_seconds(&[0; 5]), Some(10));
        assert_eq!(expected_wait_seconds(&[29_999; 5]), Some(30));
        assert_eq!(expected_wait_seconds(&[30_000; 5]), Some(40));
        assert_eq!(
            expected_wait_seconds(&[1_000, 2_000, 3_000, 4_000, 5_000, 6_000, 7_000, 300_000]),
            Some(10)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r640002_reports_each_mode_s_expected_wait_and_the_last_hour_s_games_and_nothing_else() {
        let app = test_app().await;
        let token = active_profile(&app, "watcher", 1000.0).await;
        // Just over the window ago: counted, All Random would have six waits and four games.
        claimed_pair(&app, ["t-old-1", "t-old-2"], "random", [1_000, 2_000]).await;
        ended(&app, "m-old", ["t-old-1", "t-old-2"]).await;
        tokio::time::advance(Duration::from_secs(QUEUE_READOUT_WINDOW_SECONDS as u64 + 1)).await;

        claimed_pair(&app, ["t-1", "t-2"], "bo1", [4_000, 8_000]).await;
        claimed_pair(&app, ["t-3", "t-4"], "bo1", [12_000, 16_000]).await;
        claimed_pair(&app, ["t-5", "t-6"], "bo1", [21_000, 26_000]).await;
        claimed_pair(&app, ["t-r1", "t-r2"], "random", [5_000, 5_000]).await;
        claimed_pair(&app, ["t-r3", "t-r4"], "random", [5_000, 5_000]).await;
        for id in ["t-open", "t-gone"] {
            seed_ticket(
                &app,
                SeedTicket { id, profile_id: id, rating: 1000, waited_ms: 5_000, mode: "random" },
            )
            .await;
        }
        q!(app, tickets_cancel("t-gone", now_ms()));
        fake_lock(&app).await.seed_profile(json!({ "id": "a-bot", "kind": "bot" }));
        ended(&app, "m-1", ["t-1", "t-2"]).await;
        ended(&app, "m-2", ["t-3", "t-4"]).await;
        ended(&app, "m-3", ["t-5", "a-bot"]).await;

        let (status, body) = request(&app, "GET", "/api/queue/population", &token, None).await;

        assert_eq!(status, 200);
        // Best of 1's upper quartile is the 21 s wait; All Random's four waits are too few.
        assert_eq!(
            body,
            json!({
                "gamesLastHour": 3,
                "expectedWaitSeconds": { "bo1": 30, "bo3": null, "random": null, "jlards": null },
            })
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1996000_readouts_inside_the_ttl_share_one_count_and_the_next_one_counts_again() {
        let app = test_app().await;
        let token = active_profile(&app, "watcher", 1000.0).await;
        let calls = record_calls(&mut *fake_lock(&app).await, |_, _| false);
        let reads = || {
            let seen = calls.lock().expect("calls");
            seen.iter().filter(|method| *method == "queue.readoutCounts").count()
        };
        let empty = json!({
            "gamesLastHour": 0,
            "expectedWaitSeconds": { "bo1": null, "bo3": null, "random": null, "jlards": null },
        });

        let (status, first) = request(&app, "GET", "/api/queue/population", &token, None).await;
        assert_eq!(status, 200);
        assert_eq!(first, empty);
        assert_eq!(reads(), 1);

        // A game ends, but the next readout inside the TTL answers what was kept.
        claimed_pair(&app, ["t-1", "t-2"], "bo1", [4_000, 8_000]).await;
        ended(&app, "m-1", ["t-1", "t-2"]).await;
        tokio::time::advance(
            Duration::from_secs(QUEUE_READOUT_CACHE_TTL_SECONDS as u64) - Duration::from_millis(1),
        )
        .await;
        let (status, kept) = request(&app, "GET", "/api/queue/population", &token, None).await;
        assert_eq!(status, 200);
        assert_eq!(kept, empty);
        assert_eq!(reads(), 1);

        tokio::time::advance(Duration::from_millis(1)).await;
        let (status, recounted) = request(&app, "GET", "/api/queue/population", &token, None).await;
        assert_eq!(status, 200);
        assert_eq!(
            recounted,
            json!({
                "gamesLastHour": 1,
                "expectedWaitSeconds": { "bo1": null, "bo3": null, "random": null, "jlards": null },
            })
        );
        assert_eq!(reads(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn r640002_reports_a_game_count_with_null_waits_when_no_ticket_is_in_the_window() {
        let app = test_app().await;
        let token = active_profile(&app, "watcher", 1000.0).await;
        // A claimed pair from before the window, and one game that ended in it.
        claimed_pair(&app, ["t-old-1", "t-old-2"], "bo1", [4_000, 8_000]).await;
        tokio::time::advance(Duration::from_secs(QUEUE_READOUT_WINDOW_SECONDS as u64 + 1)).await;
        ended(&app, "m-1", ["t-old-1", "t-old-2"]).await;

        let (status, body) = request(&app, "GET", "/api/queue/population", &token, None).await;
        assert_eq!(status, 200);
        assert_eq!(
            body,
            json!({
                "gamesLastHour": 1,
                "expectedWaitSeconds": { "bo1": null, "bo3": null, "random": null, "jlards": null },
            })
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r640002_enqueue_answers_its_ticket_and_no_queue_count() {
        let app = test_app().await;
        let token = active_profile(&app, "lone", 1000.0).await;
        let [one, ..] = decks_from();
        let deck_id = save_deck_for(&app, "lone", &one, "lone's deck").await;
        let (status, body) = enqueue(&app, &token, &deck_id).await;
        assert_eq!(status, 200, "{body}");
        let mut keys: Vec<&str> = body.as_object().expect("an object").keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["matchId", "mode", "seriesId", "status", "ticketId"]);
    }
}

// R258 — All Random

mod r258_all_random {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r258_deals_both_players_a_deck_from_the_match_seed_and_the_seat_with_no_saved_deck_needed() {
        let app = test_app().await;
        let one = active_profile(&app, "rng-one", 1000.0).await;
        let two = active_profile(&app, "rng-two", 1000.0).await;
        for id in ["rng-one", "rng-two"] {
            assert!(to_json(&q!(app, decks_list(id))).as_array().is_some_and(Vec::is_empty));
        }

        let (_, first) = enqueue_with(&app, &one, json!({ "mode": "random" })).await;
        assert_eq!(first["status"], "open");
        assert_eq!(first["mode"], "random");
        assert_eq!(ticket(&app, first["ticketId"].as_str().unwrap_or("")).await["deck"], json!([]));
        // R1989000's coin seats the older ticket (R166), so the first enqueue is aged 1 ms.
        tokio::time::advance(Duration::from_millis(1)).await;

        let (_, second) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(second["status"], "matched");
        assert_eq!(second["mode"], "random");
        assert_eq!(second["seriesId"], Value::Null);

        let match_id = second["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).expect("the match row");
        assert_eq!(row["ranked"], true);
        assert_eq!(to_json(&q!(app, matches_mode_of(&match_id))), json!("random"));
        let seed = row["seed"].as_str().expect("a seed").to_string();
        let p1_deck = json!(deal_random_deck(&format!("{seed}:p1-deck"), None));
        let p2_deck = json!(deal_random_deck(&format!("{seed}:p2-deck"), None));
        // R1989000: the coin seats the pair; each seat's deal leans on its own ticket's pick.
        let one_is_p1 = seat_coin_p1_first(&seed);
        let (one_deck, two_deck) =
            if one_is_p1 { (p1_deck.clone(), p2_deck.clone()) } else { (p2_deck.clone(), p1_deck.clone()) };
        assert_eq!(seat_deck(&app, &match_id, "rng-one").await, one_deck);
        assert_eq!(seat_deck(&app, &match_id, "rng-two").await, two_deck);
        assert_ne!(p1_deck, p2_deck);
        assert_eq!(row["decks"], json!([p1_deck, p2_deck]));
    }

    #[tokio::test(start_paused = true)]
    async fn r258_deals_from_the_seed_an_end_to_end_enqueue_supplied_r143_so_a_spec_can_pin_the_decks() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let one = active_profile(&app, "pin-one", 1000.0).await;
        let two = active_profile(&app, "pin-two", 1000.0).await;

        enqueue_with(&app, &one, json!({ "mode": "random", "seed": "spec-seed" })).await;
        // R1989000's coin seats the older ticket (R166), so the first enqueue is aged 1 ms.
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();

        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).expect("the match row");
        assert_eq!(row["seed"], "spec-seed");
        let one_is_p1 = seat_coin_p1_first("spec-seed");
        let (one_stream, two_stream) = if one_is_p1 {
            ("spec-seed:p1-deck", "spec-seed:p2-deck")
        } else {
            ("spec-seed:p2-deck", "spec-seed:p1-deck")
        };
        assert_eq!(seat_deck(&app, &match_id, "pin-one").await, json!(deal_random_deck(one_stream, None)));
        assert_eq!(seat_deck(&app, &match_id, "pin-two").await, json!(deal_random_deck(two_stream, None)));
    }
}

// R1372 — All Random's "More cards from the newest set", per seat

mod r1372_more_cards_from_the_newest_set {
    use super::*;

    fn newest_in(deck: &Value) -> usize {
        let newest = newest_shipped_set();
        deck.as_array()
            .map(|ids| {
                ids.iter()
                    .filter(|id| {
                        id.as_str()
                            .and_then(|id| jackioh_cards::CATALOG.get(id))
                            .is_some_and(|def| def.set == newest)
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    #[tokio::test(start_paused = true)]
    async fn r1372_leans_the_deck_of_exactly_the_seat_whose_ticket_asked_and_pairs_it_with_one_that_did_not()
    {
        let app = test_app().await;
        let one = active_profile(&app, "lean-one", 1000.0).await;
        let two = active_profile(&app, "lean-two", 1000.0).await;

        let (status, first) = enqueue_with(&app, &one, json!({ "mode": "random", "leanNewest": true })).await;
        assert_eq!(status, 200, "{first}");
        // The ask waits in the ticket (migration 0036, R924000: an older client's `leanNewest: true` is
        // "newest").
        assert_eq!(ticket(&app, first["ticketId"].as_str().unwrap_or("")).await["leanSet"], "newest");
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, second) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(second["status"], "matched", "a ticket that leans pairs with one that does not");

        let match_id = second["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).expect("the match row");
        let seed = row["seed"].as_str().expect("a seed").to_string();
        // R1989000: the coin seats the pair; each deal leans on its own ticket's pick.
        let one_is_p1 = seat_coin_p1_first(&seed);
        let (one_stream, two_stream) =
            if one_is_p1 { ("p1-deck", "p2-deck") } else { ("p2-deck", "p1-deck") };
        let leaned = json!(deal_random_deck(&format!("{seed}:{one_stream}"), Some(newest_shipped_set())));
        let plain = json!(deal_random_deck(&format!("{seed}:{two_stream}"), None));
        assert_eq!(seat_deck(&app, &match_id, "lean-one").await, leaned);
        assert_eq!(seat_deck(&app, &match_id, "lean-two").await, plain);
        let (p1_deck, p2_deck) =
            if one_is_p1 { (leaned.clone(), plain.clone()) } else { (plain.clone(), leaned.clone()) };
        assert_eq!(row["decks"], json!([p1_deck, p2_deck]));
        // R1370: at least half of the asking seat's deck is of the newest set (R1371).
        let floor =
            (f64::from(jackioh_engine::config::DECK_SIZE) * jackioh_ai::AI_DECK.lean_min_share).ceil();
        assert!(newest_in(&leaned) as f64 >= floor, "{leaned}");
        assert_ne!(leaned, json!(deal_random_deck(&format!("{seed}:{one_stream}"), None)));
    }

    #[tokio::test(start_paused = true)]
    async fn r1372_an_enqueue_without_the_field_does_not_lean_and_one_that_is_not_a_boolean_is_refused() {
        let app = test_app().await;
        let one = active_profile(&app, "lean-absent", 1000.0).await;
        let (status, refused) = enqueue_with(&app, &one, json!({ "mode": "random", "leanNewest": 1 })).await;
        assert_eq!(status, 400, "{refused}");
        assert!(tickets_table(&app).await.is_empty());

        let (status, queued) = enqueue_with(&app, &one, json!({ "mode": "random" })).await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(ticket(&app, queued["ticketId"].as_str().unwrap_or("")).await["leanSet"], Value::Null);
    }

    fn of_set(deck: &Value, set: jackioh_engine::SetName) -> usize {
        deck.as_array()
            .map(|ids| {
                ids.iter()
                    .filter(|id| {
                        id.as_str()
                            .and_then(|id| jackioh_cards::CATALOG.get(id))
                            .is_some_and(|def| def.set == set)
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    #[tokio::test(start_paused = true)]
    async fn r924000_a_ticket_leans_on_the_set_it_picked_and_its_partner_on_its_own() {
        use jackioh_engine::SetName;
        let app = test_app().await;
        let one = active_profile(&app, "pick-one", 1000.0).await;
        let two = active_profile(&app, "pick-two", 1000.0).await;

        let (status, first) =
            enqueue_with(&app, &one, json!({ "mode": "random", "leanSet": "Classic" })).await;
        assert_eq!(status, 200, "{first}");
        assert_eq!(ticket(&app, first["ticketId"].as_str().unwrap_or("")).await["leanSet"], "Classic");
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, second) = enqueue_with(&app, &two, json!({ "mode": "random", "leanSet": "newest" })).await;
        assert_eq!(second["status"], "matched", "{second}");

        let match_id = second["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).expect("the match row");
        let seed = row["seed"].as_str().expect("a seed").to_string();
        let one_is_p1 = seat_coin_p1_first(&seed);
        let (one_stream, two_stream) =
            if one_is_p1 { ("p1-deck", "p2-deck") } else { ("p2-deck", "p1-deck") };
        let classic = json!(deal_random_deck(&format!("{seed}:{one_stream}"), Some(SetName::Classic)));
        let newest = json!(deal_random_deck(&format!("{seed}:{two_stream}"), Some(newest_shipped_set())));
        assert_eq!(seat_deck(&app, &match_id, "pick-one").await, classic);
        assert_eq!(seat_deck(&app, &match_id, "pick-two").await, newest);
        let floor =
            (f64::from(jackioh_engine::config::DECK_SIZE) * jackioh_ai::AI_DECK.lean_min_share).ceil();
        assert!(of_set(&classic, SetName::Classic) as f64 >= floor, "{classic}");
        assert!(of_set(&newest, newest_shipped_set()) as f64 >= floor, "{newest}");
    }

    #[tokio::test(start_paused = true)]
    async fn r924000_a_lean_on_a_set_that_does_not_ship_or_on_nothing_known_is_refused() {
        let app = test_app().await;
        let one = active_profile(&app, "pick-bad", 1000.0).await;
        for lean in [json!("Boss"), json!("Classic+ "), json!("classic"), json!(true), json!(3)] {
            let (status, refused) =
                enqueue_with(&app, &one, json!({ "mode": "random", "leanSet": lean })).await;
            assert_eq!(status, 400, "{lean}: {refused}");
        }
        assert!(tickets_table(&app).await.is_empty());
        let (status, queued) =
            enqueue_with(&app, &one, json!({ "mode": "random", "leanSet": "Core", "leanNewest": true }))
                .await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(ticket(&app, queued["ticketId"].as_str().unwrap_or("")).await["leanSet"], "Core");
    }
}

// A start that fails

mod a_paired_match_whose_start_fails {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn frees_both_players_instead_of_locking_them_on_the_claims_skeleton() {
        let app = test_app().await;
        let one = active_profile(&app, "starter-a", 1000.0).await;
        let two = active_profile(&app, "starter-b", 1000.0).await;
        let [first, second, _] = decks_from();
        let deck_a = save_deck_for(&app, "starter-a", &first, "starter-a's deck").await;
        let deck_b = save_deck_for(&app, "starter-b", &second, "starter-b's deck").await;

        enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a })).await;
        // The match row is written once the game has begun; refusing it fails the start after the claim.
        let calls = record_calls(&mut *fake_lock(&app).await, |_, method| method == "matches.create");

        // Claim won, in-match flags committed, start failed: the players must not be lost.
        assert_eq!(enqueue_with(&app, &two, json!({ "mode": "bo1", "deckId": deck_b })).await.0, 500);
        assert!(calls.lock().expect("calls").iter().any(|method| method == "matches.discardOpen"));
        for id in ["starter-a", "starter-b"] {
            assert_eq!(in_match_of(&app, id).await, Value::Null);
        }

        fake_lock(&app).await.on_call = None;
        let (_, again) = enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a })).await;
        assert_eq!(again["status"], "open");
    }

    #[tokio::test(start_paused = true)]
    async fn r1450_a_start_whose_cleanup_fails_too_is_released_by_the_reaper_once_the_grace_has_run() {
        let app = test_app().await;
        let one = active_profile(&app, "stranded-a", 1000.0).await;
        let two = active_profile(&app, "stranded-b", 1000.0).await;
        let [first, second, _] = decks_from();
        let deck_a = save_deck_for(&app, "stranded-a", &first, "stranded-a's deck").await;
        let deck_b = save_deck_for(&app, "stranded-b", &second, "stranded-b's deck").await;

        enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a })).await;
        // The start fails, and the cleanup's conditional clears (R890000) fail too.
        record_calls(&mut *fake_lock(&app).await, |seen, method| {
            method == "matches.create"
                || ((method == "profiles.setInMatch" || method == "profiles.clearInMatch")
                    && seen.iter().any(|previous| previous == "matches.create"))
        });

        assert_eq!(enqueue_with(&app, &two, json!({ "mode": "bo1", "deckId": deck_b })).await.0, 500);
        fake_lock(&app).await.on_call = None;

        let stranded_a = in_match_of(&app, "stranded-a").await;
        let stranded_b = in_match_of(&app, "stranded-b").await;
        assert!(stranded_a.is_string());
        assert_eq!(stranded_a, stranded_b);

        assert_eq!(enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a })).await.0, 409);

        tokio::time::advance(Duration::from_secs((OPEN_MATCH_REAP_GRACE_SECONDS - 10) as u64)).await;
        assert_eq!(reap_open_matches(&app).await.unwrap(), 0);
        assert_eq!(in_match_of(&app, "stranded-a").await, stranded_a);
        assert_eq!(in_match_of(&app, "stranded-b").await, stranded_b);

        tokio::time::advance(Duration::from_secs(20)).await;
        assert_eq!(reap_open_matches(&app).await.unwrap(), 1);
        assert_eq!(in_match_of(&app, "stranded-a").await, Value::Null);
        assert_eq!(in_match_of(&app, "stranded-b").await, Value::Null);

        let (_, again) = enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a })).await;
        assert_eq!(again["status"], "open");
    }

    #[tokio::test(start_paused = true)]
    async fn frees_a_conquest_pair_the_same_way_rolling_the_half_made_series_row_back_with_it() {
        let app = test_app().await;
        let one = active_profile(&app, "series-a", 1000.0).await;
        let two = active_profile(&app, "series-b", 1000.0).await;
        let trio_a = save_trio_for(&app, "series-a", None, "series-a's trio").await;
        let trio_b = save_trio_for(&app, "series-b", None, "series-b's trio").await;

        enqueue_with(&app, &one, json!({ "mode": "bo3", "trioId": trio_a })).await;
        // Claim won, `series.create` landed, start failed: without the rollback the 'picking' row would hold
        // both out of the queue (R264) until the pick deadline (R333).
        let calls = record_calls(&mut *fake_lock(&app).await, |seen, _method| {
            seen.last().is_some_and(|previous| previous == "series.create")
        });

        assert_eq!(enqueue_with(&app, &two, json!({ "mode": "bo3", "trioId": trio_b })).await.0, 500);
        let seen = calls.lock().expect("calls").clone();
        assert!(seen.iter().any(|method| method == "series.create"), "calls: {seen:?}");
        assert!(seen.iter().any(|method| method == "matches.discardOpen"), "calls: {seen:?}");
        fake_lock(&app).await.on_call = None;
        assert!(series_table(&app).await.is_empty());
        for id in ["series-a", "series-b"] {
            assert_eq!(in_match_of(&app, id).await, Value::Null);
        }

        let (_, again) = enqueue_with(&app, &one, json!({ "mode": "bo3", "trioId": trio_a })).await;
        assert_eq!(again["status"], "open");
    }
}

// R5418000 — an enqueue's sweep outlives its request

mod r5418000_an_enqueue_sweep_outlives_its_request {
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::sync::mpsc;

    use jackioh_server::actor::ws_server::Socket;
    use jackioh_server::app::all_started;
    use jackioh_server::seats::Seat;

    use super::*;

    const STUCK: Duration = Duration::from_secs(20);

    /// Enqueues `token` with the request cut off while its sweep's first store call after both in-match flags
    /// commit is held; that call fails when `fail`.
    async fn cut_off_enqueue(app: &Arc<App>, token: &str, body: Value, fail: bool) {
        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = StdMutex::new(release_rx);
        let flags = AtomicUsize::new(0);
        let held = AtomicBool::new(false);
        fake_lock(app).await.on_call = Some(Arc::new(move |called: &str| -> Result<(), StoreError> {
            if called == "profiles.setInMatch" {
                flags.fetch_add(1, Ordering::SeqCst);
            } else if flags.load(Ordering::SeqCst) >= 2 && !held.swap(true, Ordering::SeqCst) {
                entered_tx.send(()).ok();
                release_rx.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).recv_timeout(STUCK).ok();
                if fail {
                    return Err(StoreError::Other("the database hiccuped".to_string()));
                }
            }
            Ok(())
        }));

        let (task_app, token) = (Arc::clone(app), token.to_string());
        let request =
            tokio::spawn(async move { request(&task_app, "POST", "/api/queue", &token, Some(body)).await });
        entered.recv_timeout(STUCK).expect("the sweep reached its start");
        // Cut off, as a client's timeout or a closing proxy does.
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the sweep waits on the test");
        tokio::time::timeout(STUCK, all_started(app)).await.expect("the sweep ran to its end");
        fake_lock(app).await.on_call = None;
    }

    async fn starters(app: &Arc<App>) -> ([String; 2], [String; 2]) {
        let one = active_profile(app, "starter-a", 1000.0).await;
        let two = active_profile(app, "starter-b", 1000.0).await;
        let [first, second, _] = decks_from();
        let deck_a = save_deck_for(app, "starter-a", &first, "starter-a's deck").await;
        let deck_b = save_deck_for(app, "starter-b", &second, "starter-b's deck").await;
        ([one, two], [deck_a, deck_b])
    }

    async fn current_match(app: &Arc<App>, token: &str) -> Value {
        let (status, body) = request(app, "GET", "/api/auth/me", token, None).await;
        assert_eq!(status, 200, "{body}");
        body["currentMatchId"].clone()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5418000_a_cut_off_enqueue_still_starts_the_game_its_sweep_paired() {
        let app = test_app().await;
        let ([one, two], [deck_a, deck_b]) = starters(&app).await;
        enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a })).await;
        cut_off_enqueue(&app, &two, json!({ "mode": "bo1", "deckId": deck_b }), false).await;

        let Some(Seat::Match(id)) = app.seats.of("starter-a") else {
            panic!("the first player holds no match seat");
        };
        assert_eq!(app.seats.of("starter-b"), Some(Seat::Match(id.clone())));
        for (token, profile) in [(&one, "starter-a"), (&two, "starter-b")] {
            assert_eq!(current_match(&app, token).await, json!(id));
            assert_eq!(in_match_of(&app, profile).await, json!(id));
            let (socket, _frames) = Socket::channel();
            assert!(app.matches.attach(&app, &id, profile, socket).await.is_ok());
        }
        assert_eq!(matches_table(&app).await.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5418000_a_cut_off_enqueue_whose_start_fails_frees_both_players_at_once() {
        let app = test_app().await;
        let ([one, two], [deck_a, deck_b]) = starters(&app).await;
        enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a })).await;
        cut_off_enqueue(&app, &two, json!({ "mode": "bo1", "deckId": deck_b }), true).await;

        for (token, profile) in [(&one, "starter-a"), (&two, "starter-b")] {
            assert_eq!(in_match_of(&app, profile).await, Value::Null);
            assert_eq!(app.seats.of(profile), None);
            assert_eq!(current_match(&app, token).await, Value::Null);
        }
        assert!(matches_table(&app).await.is_empty(), "the open skeleton is gone");
        for (token, deck) in [(&one, &deck_a), (&two, &deck_b)] {
            let (status, again) = enqueue_with(&app, token, json!({ "mode": "bo1", "deckId": deck })).await;
            assert_eq!(status, 200, "{again}");
            assert_eq!(again["status"], "open");
            let (status, _) = cancel(&app, token).await;
            assert_eq!(status, 200);
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5418000_a_cut_off_enqueue_whose_sweep_pairs_two_other_players_still_starts_their_game() {
        let app = test_app().await;
        let caller = active_profile(&app, "caller", 3000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "caller", &deck, "caller's deck").await;
        for (id, profile) in [("t-x", "other-x"), ("t-y", "other-y")] {
            seed_ticket(
                &app,
                SeedTicket { id, profile_id: profile, rating: 1000, waited_ms: 5_000, mode: "bo1" },
            )
            .await;
        }
        cut_off_enqueue(&app, &caller, json!({ "mode": "bo1", "deckId": deck_id }), false).await;

        let Some(Seat::Match(id)) = app.seats.of("other-x") else {
            panic!("the first stranger holds no match seat");
        };
        assert_eq!(app.seats.of("other-y"), Some(Seat::Match(id.clone())));
        for profile in ["other-x", "other-y"] {
            assert_eq!(in_match_of(&app, profile).await, json!(id));
        }
        assert_eq!(matches_table(&app).await.len(), 1);
        let own = tickets_table(&app)
            .await
            .into_iter()
            .find(|row| row["profileId"] == "caller")
            .expect("the caller's ticket");
        assert_eq!(own["status"], "open");
    }
}

// R9573000 — one shared sweep at a time, and a join's wait for it is bounded

mod r9573000_joins_share_one_sweep {
    use jackioh_server::app::all_started;
    use jackioh_server::config::QUEUE_JOIN_WAIT_MS;
    use std::pin::Pin;
    use tokio::sync::OwnedMutexGuard;
    use tokio::task::JoinHandle;

    use super::*;
    use crate::support::common::JsonLogs;
    use crate::support::store::fake;

    const CROWD: usize = 50;

    type Joining = JoinHandle<(u16, Value)>;

    /// A place in the queue for the fake store's lock.
    type Turn = Pin<Box<dyn Future<Output = OwnedMutexGuard<FakeData>> + Send>>;

    async fn tokens(app: &App, count: usize) -> Vec<String> {
        let mut tokens = Vec::new();
        for n in 0..count {
            tokens.push(active_profile(app, &format!("crowd-{n}"), 1000.0).await);
        }
        tokens
    }

    /// An All Random join on its own task.
    fn join(app: &Arc<App>, token: &str) -> Joining {
        let (app, token) = (Arc::clone(app), token.to_string());
        tokio::spawn(async move { enqueue_with(&app, &token, json!({ "mode": "random" })).await })
    }

    async fn answers(joining: Vec<Joining>) {
        for joined in joining {
            let (status, body) = joined.await.expect("a join");
            assert_eq!(status, 200, "{body}");
        }
    }

    fn count(calls: &StdMutex<Vec<String>>, method: &str) -> usize {
        calls.lock().expect("calls").iter().filter(|call| *call == method).count()
    }

    fn waiting(id: &'static str, profile_id: &'static str) -> SeedTicket<'static> {
        SeedTicket { id, profile_id, rating: 1000, waited_ms: 1_000, mode: "random" }
    }

    async fn assert_all_paired(app: &App, pairs: usize) {
        assert_eq!(open_count(app).await, 0, "nobody is left waiting");
        let matches = matches_table(app).await;
        assert_eq!(matches.len(), pairs);
        assert!(matches.iter().all(|row| row["status"] == "live"), "{matches:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn r9573000_fifty_joins_at_once_pair_everyone_with_one_claim_a_pair() {
        let app = test_app().await;
        let tokens = tokens(&app, CROWD).await;
        let calls = record_calls(&mut *fake_lock(&app).await, |_, _| false);

        // Every join waits for the store before any goes on, so they alternate a transaction at a time; an
        // uncontended lock would let each run to its end alone.
        let held = fake_lock(&app).await;
        let joining: Vec<Joining> = tokens.iter().map(|token| join(&app, token)).collect();
        for _ in 0..CROWD {
            tokio::task::yield_now().await;
        }
        drop(held);
        answers(joining).await;
        all_started(&app).await;

        let (claims, sweeps) = (count(&calls, "tickets.claimPair"), count(&calls, "tickets.listOpen"));
        assert_all_paired(&app, CROWD / 2).await;
        assert_eq!(claims, CROWD / 2, "no claim is lost to another sweep of this server");
        // At most one while the joins insert and one for those it missed, whatever the crowd.
        assert!(sweeps <= 3, "{sweeps} sweeps for {CROWD} joins");
    }

    /// The seeded pairs keep the first sweep at work for longer than the joins take to insert: the fake's lock
    /// is fair, so the two alternate a transaction at a time.
    #[tokio::test(start_paused = true)]
    async fn r9573000_joins_that_arrive_during_a_sweep_share_the_next_one() {
        let app = test_app().await;
        let tokens = tokens(&app, 6).await;
        let seeded = [
            ("s-0", "seed-0"),
            ("s-1", "seed-1"),
            ("s-2", "seed-2"),
            ("s-3", "seed-3"),
            ("s-4", "seed-4"),
            ("s-5", "seed-5"),
            ("s-6", "seed-6"),
            ("s-7", "seed-7"),
        ];
        for (id, profile) in seeded {
            seed_ticket(&app, waiting(id, profile)).await;
        }
        let calls = record_calls(&mut *fake_lock(&app).await, |_, _| false);
        let first = join(&app, &tokens[0]);
        while count(&calls, "tickets.listOpen") == 0 {
            tokio::task::yield_now().await;
        }
        let mut joining: Vec<Joining> = tokens[1..].iter().map(|token| join(&app, token)).collect();
        joining.push(first);
        answers(joining).await;
        all_started(&app).await;

        assert_eq!(count(&calls, "tickets.listOpen"), 2, "the five later joins share one sweep");
        assert_eq!(count(&calls, "tickets.claimPair"), (seeded.len() + tokens.len()) / 2);
        assert_all_paired(&app, (seeded.len() + tokens.len()) / 2).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9573000_a_join_waits_no_longer_than_its_cap_and_its_sweep_goes_on() {
        const { assert!(QUEUE_JOIN_WAIT_MS + SERIES_POLL_SECONDS * 1_000 < QUEUE_TICKET_STALE_MS) };
        let app = test_app().await;
        let tokens = tokens(&app, 1).await;
        seed_ticket(&app, waiting("t-other", "other")).await;
        // At the claim, the test joins the queue for the store's fair lock. So the pair is claimed and its game
        // not live when the sweep's next transaction waits, as would a join that read its ticket to answer.
        let store = Arc::downgrade(&fake(&app));
        let queued: Arc<StdMutex<Option<Turn>>> = Arc::default();
        let turn = Arc::clone(&queued);
        fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
            if method == "tickets.claimPair" {
                let store = store.upgrade().expect("the store");
                let mut next: Turn = Box::pin(store.lock_owned());
                let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
                assert!(next.as_mut().poll(&mut cx).is_pending(), "the claim's transaction holds the lock");
                *turn.lock().expect("the turn") = Some(next);
            }
            Ok(())
        }));
        let since = tokio::time::Instant::now();
        let (status, body) = enqueue_with(&app, &tokens[0], json!({ "mode": "random" })).await;
        assert!(since.elapsed() <= Duration::from_millis(QUEUE_JOIN_WAIT_MS as u64 + 1));
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open");
        assert_eq!((&body["matchId"], &body["seriesId"]), (&Value::Null, &Value::Null));
        let next = queued.lock().expect("the turn").take().expect("the claim was made");
        let held = next.await;
        assert_eq!(held.tables.reserved.len(), 1, "the pair is claimed");
        assert!(held.tables.matches.is_empty(), "the game is not live yet");
        drop(held);

        all_started(&app).await;
        assert_all_paired(&app, 1).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9573000_a_deadlocked_or_lost_claim_answers_the_join_open() {
        let (logs, _guard) = JsonLogs::record();
        // Deadlocked: neither ticket was claimed.
        let app = test_app().await;
        let caller = tokens(&app, 1).await;
        seed_ticket(&app, waiting("t-other", "other")).await;
        let claims = AtomicU32::new(0);
        fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
            if method == "tickets.claimPair" && claims.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(StoreError::Deadlock);
            }
            Ok(())
        }));
        let (status, body) = enqueue_with(&app, &caller[0], json!({ "mode": "random" })).await;
        assert_eq!((status, &body["status"]), (200, &json!("open")), "{body}");
        assert_eq!(open_count(&app).await, 2);
        assert!(logs.has("queue.claim_deadlocked"));
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
        assert_all_paired(&app, 1).await;

        // Lost: another server claimed the other ticket first.
        let app = test_app().await;
        let caller = tokens(&app, 1).await;
        seed_ticket(&app, waiting("t-other", "other")).await;
        fake_lock(&app).await.before_call = Some(Arc::new(|method: &str, tables: &mut FakeTables| {
            if method == "tickets.claimPair" {
                for ticket in tables.tickets.iter_mut().filter(|ticket| ticket.id == "t-other") {
                    ticket.status = jackioh_server::db::store::TicketStatus::Matched;
                }
            }
            CallOutcome::Proceed
        }));
        let (status, body) = enqueue_with(&app, &caller[0], json!({ "mode": "random" })).await;
        assert_eq!((status, &body["status"]), (200, &json!("open")), "{body}");
        assert_eq!(open_count(&app).await, 1);
        assert!(!logs.has("queue.start_failed"), "neither is a failed start");
    }

    #[tokio::test(start_paused = true)]
    async fn r9573000_a_failed_or_panicking_sweep_leaves_the_queue_working() {
        for panics in [false, true] {
            let app = test_app().await;
            let tokens = tokens(&app, 2).await;
            let reads = AtomicU32::new(0);
            fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
                if method == "tickets.listOpen" && reads.fetch_add(1, Ordering::SeqCst) == 0 {
                    assert!(!panics, "the sweep panics, as the test asks");
                    return Err(StoreError::Other("the queue cannot be read".to_string()));
                }
                Ok(())
            }));
            let (status, body) = enqueue_with(&app, &tokens[0], json!({ "mode": "random" })).await;
            assert_eq!((status, &body["status"]), (200, &json!("open")), "panics {panics}: {body}");
            let (status, body) = enqueue_with(&app, &tokens[1], json!({ "mode": "random" })).await;
            assert_eq!((status, &body["status"]), (200, &json!("matched")), "panics {panics}: {body}");
            assert_all_paired(&app, 1).await;
        }
    }

    /// A pair whose start fails takes one claim: neither ticket is offered to the ones behind it.
    #[tokio::test(start_paused = true)]
    async fn r9573000_a_failed_start_costs_no_further_claim() {
        let app = test_app().await;
        for (id, profile) in [("t-a", "a"), ("t-b", "b"), ("t-c", "c")] {
            seed_ticket(&app, waiting(id, profile)).await;
        }
        let calls = record_calls(&mut *fake_lock(&app).await, |_, method| method == "matches.create");
        let report = try_pair(&app).await.expect("a sweep");
        assert_eq!((report.made, report.failed.len()), (0, 1));
        assert_eq!(count(&calls, "tickets.claimPair"), 1);
    }
}

// One pair's failed start does not end the sweep or fail another player's enqueue

mod a_failed_start_does_not_end_the_sweep {
    use super::*;

    const MS_PER_SECOND: i64 = 1000;

    fn past_any_fallback() -> i64 {
        (BOT_FALLBACK_MAX_SECONDS + 1) * MS_PER_SECOND
    }

    #[tokio::test(start_paused = true)]
    async fn older_bo1_pair_fails_younger_random_pair_still_starts() {
        let app = test_app().await;
        let t =
            |id, profile_id, rating, waited_ms, mode| SeedTicket { id, profile_id, rating, waited_ms, mode };
        seed_ticket(&app, t("t-bo1-a", "bo1-a", 1000, 3_000, "bo1")).await;
        seed_ticket(&app, t("t-bo1-b", "bo1-b", 1000, 2_000, "bo1")).await;
        seed_ticket(&app, t("t-rnd-c", "rnd-c", 1000, 1_000, "random")).await;
        seed_ticket(&app, t("t-rnd-d", "rnd-d", 1000, 0, "random")).await;

        // Refusing the match row write once fails the start for the first pair only.
        let _calls = record_calls(&mut *fake_lock(&app).await, |seen, method| {
            method == "matches.create" && !seen.iter().any(|previous| previous == "matches.create")
        });

        let report = try_pair(&app).await.expect("a sweep carries on");
        assert_eq!(report.made, 1);
        assert_eq!(report.failed.len(), 1);
        let mut failed = report.failed[0].ticket_ids.clone();
        failed.sort();
        assert_eq!(failed, vec!["t-bo1-a".to_string(), "t-bo1-b".to_string()]);

        assert_eq!(paired_profiles(&app).await, vec![json!(["rnd-c", "rnd-d"])]);
        for id in ["t-rnd-c", "t-rnd-d"] {
            assert_eq!(ticket(&app, id).await["status"], "matched");
        }
        for id in ["bo1-a", "bo1-b"] {
            assert_eq!(in_match_of(&app, id).await, Value::Null);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn third_player_enqueues_unrelated_to_a_failed_pair_gets_200() {
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-a", profile_id: "pair-a", rating: 1000, waited_ms: 1_000, mode: "bo1" },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-b", profile_id: "pair-b", rating: 1000, waited_ms: 900, mode: "bo1" },
        )
        .await;
        // Every `matches.create` fails, during the third player's sweep.
        let _calls = record_calls(&mut *fake_lock(&app).await, |_, method| method == "matches.create");

        let third = active_profile(&app, "third", 1600.0).await;
        let [_, _, lone] = decks_from();
        let deck_id = save_deck_for(&app, "third", &lone, "third's deck").await;
        let (status, body) = enqueue_with(&app, &third, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open");
        assert!(body["ticketId"].is_string());

        for id in ["pair-a", "pair-b"] {
            assert_eq!(in_match_of(&app, id).await, Value::Null);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn failed_person_pair_does_not_skip_the_bot_fallback() {
        let app = test_app_with(TestAppOptions {
            env: vec![("LADDER_BOTS".to_string(), "on".to_string())],
            skip_fixtures: true,
            ..TestAppOptions::default()
        })
        .await;
        let bot: NewBot = from(json!({
            "profileId": "bot-fallback",
            "strength": 2,
            "speed": 1.0,
            "persona": "balanced",
            "activeFromHour": 0,
            "activeHours": 24,
            "decks": [],
            "decksCatalogVersion": null,
            "createdAt": now_ms() - 30 * 86_400_000_i64,
            "seedRating": 1000.0,
        }));
        q!(app, bots_create(&bot));
        let [lone, ..] = decks_from();
        q!(
            app,
            bots_set_decks(
                "bot-fallback",
                &[BotDeck {
                    cards: lone,
                    portrait: pick_portrait_from_seed("bot-deck").to_string(),
                    slots: None,
                }],
                &app.catalog.version
            )
        );

        // A pair that pairs (and fails) first, plus one lone ticket past its fallback.
        let past = past_any_fallback();
        let t =
            |id, profile_id, waited_ms| SeedTicket { id, profile_id, rating: 1000, waited_ms, mode: "bo1" };
        seed_ticket(&app, t("t-p1", "pair-one", past + 60_000)).await;
        seed_ticket(&app, t("t-p2", "pair-two", past + 50_000)).await;
        seed_ticket(&app, t("t-lone", "lone", past)).await;

        let _calls = record_calls(&mut *fake_lock(&app).await, |seen, method| {
            method == "matches.create" && !seen.iter().any(|previous| previous == "matches.create")
        });

        let report = try_pair(&app).await.expect("a sweep carries on");
        assert_eq!(report.made, 1);
        assert_eq!(report.failed.len(), 1);

        let rows = paired_profiles(&app).await;
        assert_eq!(rows.len(), 1);
        let players = rows[0].as_array().cloned().unwrap_or_default();
        assert!(players.contains(&json!("lone")), "{players:?}");
        assert!(players.contains(&json!("bot-fallback")), "{players:?}");
        for id in ["pair-one", "pair-two"] {
            assert_eq!(in_match_of(&app, id).await, Value::Null);
        }
    }

    async fn seed_bot(app: &App, id: &str, rating: f64) {
        let bot: NewBot = from(json!({
            "profileId": id,
            "strength": 2,
            "speed": 1.0,
            "persona": "balanced",
            "activeFromHour": 0,
            "activeHours": 24,
            "decks": [],
            "decksCatalogVersion": null,
            "createdAt": now_ms() - 30 * 86_400_000_i64,
            "seedRating": rating,
        }));
        q!(app, bots_create(&bot));
        let [cards, ..] = decks_from();
        let portrait = pick_portrait_from_seed("bot-deck").to_string();
        let deck = BotDeck { cards, portrait, slots: None };
        q!(app, bots_set_decks(id, &[deck], &app.catalog.version));
    }

    #[tokio::test(start_paused = true)]
    async fn bot_fallback_batches_recent_opponents_into_one_read() {
        let app = test_app_with(TestAppOptions {
            env: vec![("LADDER_BOTS".to_string(), "on".to_string())],
            skip_fixtures: true,
            ..TestAppOptions::default()
        })
        .await;
        // Three bots, each the closest free bot for one waiting ticket. Ratings sit
        // further than the fair gap apart so no two waiting tickets pair with each other
        // and every ticket reaches the bot fallback.
        for (n, rating) in [1000.0, 2000.0, 3000.0].iter().enumerate() {
            seed_bot(&app, &format!("bot-batch-{n}"), *rating).await;
        }

        let past = past_any_fallback();
        let t =
            |id, profile_id, rating, waited_ms| SeedTicket { id, profile_id, rating, waited_ms, mode: "bo1" };
        seed_ticket(&app, t("t-batch-1", "lone-batch-1", 1000, past)).await;
        seed_ticket(&app, t("t-batch-2", "lone-batch-2", 2000, past)).await;
        seed_ticket(&app, t("t-batch-3", "lone-batch-3", 3000, past)).await;

        let calls = record_calls(&mut *fake_lock(&app).await, |_, _| false);
        let report = try_pair(&app).await.expect("a sweep pairs every waiting ticket");
        let seen = calls.lock().expect("calls").clone();
        fake_lock(&app).await.on_call = None;

        assert_eq!(report.made, 3, "{seen:?}");
        assert!(report.failed.is_empty(), "{} failed", report.failed.len());
        for id in ["lone-batch-1", "lone-batch-2", "lone-batch-3"] {
            assert_ne!(in_match_of(&app, id).await, Value::Null, "{id} met its bot");
        }
        assert_eq!(seen.iter().filter(|call| *call == "results.recentOpponents").count(), 0, "{seen:?}");
        assert_eq!(seen.iter().filter(|call| *call == "results.recentOpponentsMany").count(), 1, "{seen:?}");
    }

    async fn met(app: &App, match_id: &str, players: [&str; 2], ago_ms: i64) {
        q!(
            app,
            results_insert(&from(json!({
                "matchId": match_id,
                "players": players,
                "winnerProfileId": players[0],
                "reason": "concede",
                "turns": 3,
                "endedAt": now_ms() - ago_ms,
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
            })))
        );
    }

    /// Each ticket has a bot at its rating and one a little above, so its own recent opponents decide which.
    #[tokio::test(start_paused = true)]
    async fn r8984000_a_batched_sweep_avoids_each_ticket_s_own_recent_opponents() {
        let app = test_app_with(TestAppOptions {
            env: vec![("LADDER_BOTS".to_string(), "on".to_string())],
            skip_fixtures: true,
            ..TestAppOptions::default()
        })
        .await;
        let past = past_any_fallback();
        for (n, rating) in [(1, 1000), (2, 2000), (3, 3000)] {
            seed_bot(&app, &format!("near-{n}"), f64::from(rating)).await;
            seed_bot(&app, &format!("next-{n}"), f64::from(rating + 100)).await;
            let (id, profile_id) = (format!("t-{n}"), format!("person-{n}"));
            let ticket = SeedTicket {
                id: &id,
                profile_id: &profile_id,
                rating: rating.into(),
                waited_ms: past,
                mode: "bo1",
            };
            seed_ticket(&app, ticket).await;
        }
        // person-1 last met near-1, person-2 nobody, and person-3 near-3 before its token played a full list.
        met(&app, "m-1", ["person-1", "near-1"], 1_000).await;
        met(&app, "m-3", ["near-3", "person-3"], 60_000).await;
        for n in 0..BOT_RECENT_OPPONENTS {
            let match_id = format!("m-driven-{n}");
            met(&app, &match_id, ["person-3", "rival"], 1_000).await;
            q!(
                app,
                bot_people_seats_insert(&PeopleSeatRow {
                    match_id: Some(match_id),
                    series_id: None,
                    profile_id: "person-3".to_string(),
                    token_id: "token-3".to_string(),
                    kind: PeopleSeatKind::Ranked,
                    created_at: 0,
                })
            );
        }

        let report = try_pair(&app).await.expect("a sweep pairs every waiting ticket");
        assert_eq!(report.made, 3);
        let mut pairs = paired_profiles(&app).await;
        pairs.sort_by_key(|pair| pair[1].to_string());
        let expected =
            [json!(["next-1", "person-1"]), json!(["near-2", "person-2"]), json!(["next-3", "person-3"])];
        assert_eq!(pairs, expected);
    }
}

/// R642, queue half: a Bo1 ticket freezes its deck's portrait (§9.4, §9.8), All Random deals from the seed
/// (R258), the row keeps them seat-ordered.
mod r642_the_portrait_the_ticket_freezes_and_the_seed_deals {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r642_freezes_the_decks_portrait_into_the_ticket_and_the_edit_after_cannot_reach_it() {
        let app = test_app().await;
        let swapper = active_profile(&app, "swapper", 1000.0).await;
        let rival = active_profile(&app, "rival", 1000.0).await;
        let deck_id = next_uuid();
        let rival_deck_id = next_uuid();
        let [mine, theirs, _] = decks_from();
        own_portraits(&app, "swapper", &[PortraitId::Gary, PortraitId::Timmy]).await;
        own_portraits(&app, "rival", &[PortraitId::Shredder]).await;
        assert_eq!(save(&app, &swapper, &deck_id, &mine, Some("gary")).await, 200);
        assert_eq!(save(&app, &rival, &rival_deck_id, &theirs, Some("shredder")).await, 200);

        let (_, queued) = enqueue_with(&app, &swapper, json!({ "mode": "bo1", "deckId": deck_id })).await;
        let ticket_id = queued["ticketId"].as_str().unwrap_or("").to_string();
        assert_eq!(queued["status"], "open");
        assert_eq!(ticket(&app, &ticket_id).await["portrait"], "gary");

        assert_eq!(save(&app, &swapper, &deck_id, &mine, Some("timmy")).await, 200);
        let deck = q!(app, decks_get(&deck_id)).map(|deck| to_json(&deck)).unwrap_or(Value::Null);
        assert_eq!(deck["portrait"], "timmy");
        assert_eq!(ticket(&app, &ticket_id).await["portrait"], "gary");
        // The first enqueue is older by a millisecond, so pairs first (R166). Seats are R1989000's coin.
        tokio::time::advance(Duration::from_millis(1)).await;

        let (_, paired) = enqueue_with(&app, &rival, json!({ "mode": "bo1", "deckId": rival_deck_id })).await;
        assert_eq!(paired["status"], "matched");

        let row = matches_table(&app).await.last().cloned().expect("the match row");
        let seed = row["seed"].as_str().unwrap_or_default().to_string();
        let swapper_is_p1 = seat_coin_p1_first(&seed);
        let (first, second, first_portrait, second_portrait) = if swapper_is_p1 {
            ("swapper", "rival", "gary", "shredder")
        } else {
            ("rival", "swapper", "shredder", "gary")
        };
        assert_eq!(row["players"], json!([first, second]));
        assert_eq!(row["portraits"], json!([first_portrait, second_portrait]));
    }

    #[tokio::test(start_paused = true)]
    async fn r642_reads_a_best_of_1_ticket_with_no_portrait_as_vanilla_on_the_seat_and_the_row() {
        let app = test_app().await;
        let one = active_profile(&app, "plain-one", 1000.0).await;
        let two = active_profile(&app, "plain-two", 1000.0).await;
        let [first, second, _] = decks_from();
        let a = save_deck_for(&app, "plain-one", &first, "plain-one's deck").await;
        let b = save_deck_for(&app, "plain-two", &second, "plain-two's deck").await;

        enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": a })).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "bo1", "deckId": b })).await;
        assert_eq!(paired["status"], "matched");

        let portraits: Vec<Value> =
            tickets_table(&app).await.iter().map(|row| nullable(row, "portrait")).collect();
        assert_eq!(portraits, vec![Value::Null, Value::Null]);
        let row = matches_table(&app).await.last().cloned().expect("the match row");
        assert_eq!(row["portraits"], json!([DEFAULT_PORTRAIT, DEFAULT_PORTRAIT]));
    }

    #[tokio::test(start_paused = true)]
    async fn r642_deals_an_all_random_matchs_portraits_from_the_seed_seat_by_seat_like_the_decks() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let one = active_profile(&app, "rng-p1", 1000.0).await;
        let two = active_profile(&app, "rng-p2", 1000.0).await;

        enqueue_with(&app, &one, json!({ "mode": "random", "seed": "portrait-seed" })).await;
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(paired["status"], "matched");

        let portraits: Vec<Value> =
            tickets_table(&app).await.iter().map(|row| nullable(row, "portrait")).collect();
        assert_eq!(portraits, vec![Value::Null, Value::Null]);

        let row = matches_table(&app).await.last().cloned().expect("the match row");
        // PREMISE: the seed is the enqueue's (R143); R1989000's coin on it seats the older.
        assert_eq!(row["seed"], "portrait-seed");
        let one_is_p1 = seat_coin_p1_first("portrait-seed");
        let (first, second) = if one_is_p1 { ("rng-p1", "rng-p2") } else { ("rng-p2", "rng-p1") };
        assert_eq!(row["players"], json!([first, second]));
        let expected = json!([
            pick_portrait_from_seed("portrait-seed:portrait:p1"),
            pick_portrait_from_seed("portrait-seed:portrait:p2"),
        ]);
        assert_eq!(row["portraits"], expected);
    }
}

/// R10040000: writes `profile`'s favorite hero through the settings route, owned first.
async fn pick_favorite(app: &Arc<App>, profile: &str, token: &str, hero: PortraitId) {
    own_portraits(app, profile, &[hero]).await;
    let write = json!({ "groups": { "cosmetics": {
        "at": 1, "values": { "portrait": jackioh_server::cosmetics::portrait_cosmetic_id(hero) },
    } } });
    let (status, body) = request(app, "PUT", "/api/settings", token, Some(write)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["settings"]["groups"]["cosmetics"]["values"]["portrait"],
        json!(format!("portrait-{hero}"))
    );
}

/// R10040000: which hero a match uses, the account's favorite where a deck has none and in All Random.
mod r10040000_the_hero_a_match_uses {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r10040000_a_match_uses_the_favorite_without_a_decks_own_and_the_decks_with_one() {
        let app = test_app().await;
        let bare = active_profile(&app, "bare", 1000.0).await;
        let dressed = active_profile(&app, "dressed", 1000.0).await;
        let [first, second, _] = decks_from();
        pick_favorite(&app, "bare", &bare, PortraitId::Ky).await;
        pick_favorite(&app, "dressed", &dressed, PortraitId::Zephrys).await;
        own_portraits(&app, "dressed", &[PortraitId::Gary]).await;
        let bare_deck = save_deck_for(&app, "bare", &first, "bare's deck").await;
        let dressed_deck = next_uuid();
        assert_eq!(save(&app, &dressed, &dressed_deck, &second, Some("gary")).await, 200);

        enqueue_with(&app, &bare, json!({ "mode": "bo1", "deckId": bare_deck })).await;
        let (_, paired) =
            enqueue_with(&app, &dressed, json!({ "mode": "bo1", "deckId": dressed_deck })).await;
        assert_eq!(paired["status"], "matched");
        let row = matches_table(&app).await.last().cloned().expect("the match row");
        let expected =
            if row["players"][0] == "bare" { json!(["ky", "gary"]) } else { json!(["gary", "ky"]) };
        assert_eq!(row["portraits"], expected);
    }

    #[tokio::test(start_paused = true)]
    async fn r10040000_all_random_brings_the_favorite_and_deals_the_other_seat() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let one = active_profile(&app, "fav", 1000.0).await;
        let two = active_profile(&app, "none", 1000.0).await;
        pick_favorite(&app, "fav", &one, PortraitId::Yile).await;

        enqueue_with(&app, &one, json!({ "mode": "random", "seed": "favorite-seed" })).await;
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(paired["status"], "matched");
        let row = matches_table(&app).await.last().cloned().expect("the match row");
        assert_eq!(row["seed"], "favorite-seed");
        let dealt = |seat: &str| json!(pick_portrait_from_seed(&format!("favorite-seed:portrait:{seat}")));
        let expected = if row["players"][0] == "fav" {
            json!(["yile", dealt("p2")])
        } else {
            json!([dealt("p1"), "yile"])
        };
        assert_eq!(row["portraits"], expected);
    }
}

/// R10043000: marks `ids` as `kind`'s favorites.
async fn mark_favorites(app: &Arc<App>, token: &str, kind: &str, ids: &[&str]) {
    let marked = json!({ "kind": kind, "ids": ids });
    let (status, body) = request(app, "PUT", "/api/cosmetics/favorites", token, Some(marked)).await;
    assert_eq!(status, 200, "{body}");
}

mod r10043000_a_random_favorite_each_match {
    use super::*;
    use jackioh_server::cosmetics::OwnedCosmetics;
    use jackioh_server::loadout::{AccountPicks, SeatPicks};

    const HEROES: [&str; 3] = ["portrait-ky", "portrait-gary", "portrait-yile"];
    const BACKS: [&str; 2] = ["card-back-lacquer", "card-back-starfield"];

    /// An account with `HEROES` and `BACKS` marked, picked and owned.
    async fn collector(app: &Arc<App>, name: &str) -> String {
        let token = active_profile(app, name, 1000.0).await;
        own_portraits(app, name, &[PortraitId::Ky, PortraitId::Gary, PortraitId::Yile]).await;
        let picks = json!({ "groups": { "cosmetics": {
            "at": 1, "values": { "portrait": HEROES[0], "cardBack": BACKS[0] },
        } } });
        assert_eq!(request(app, "PUT", "/api/settings", &token, Some(picks)).await.0, 200);
        mark_favorites(app, &token, "portrait", &HEROES).await;
        mark_favorites(app, &token, "cardBack", &BACKS).await;
        token
    }

    /// What `draw` gives a collector in `seat` of the match `row`.
    fn drawn(row: &Value, seat: usize) -> SeatPicks {
        let list = |ids: &[&str]| ids.iter().map(|id| (*id).to_string()).collect::<Vec<_>>();
        SeatPicks {
            owned: OwnedCosmetics { cards: Vec::new(), account: list(&HEROES) },
            account: AccountPicks {
                picks: [("portrait", HEROES[0]), ("cardBack", BACKS[0])]
                    .map(|(kind, id)| (kind.to_string(), id.to_string()))
                    .into(),
                favorites: [("portrait", list(&HEROES)), ("cardBack", list(&BACKS))]
                    .map(|(kind, ids)| (kind.to_string(), ids))
                    .into(),
                ..AccountPicks::default()
            },
            ..SeatPicks::default()
        }
        .draw(row["seed"].as_str().expect("a seed"), ["p1", "p2"][seat])
    }

    #[tokio::test(start_paused = true)]
    async fn r10043000_the_draw_is_frozen_with_the_match() {
        let app = test_app().await;
        let names = ["one", "two"];
        let mut tokens = Vec::new();
        for (name, deck) in names.into_iter().zip(decks_from()) {
            let token = collector(&app, name).await;
            let deck_id = save_deck_for(&app, name, &deck, &format!("{name}'s deck")).await;
            tokens.push((token, deck_id));
        }
        for (token, deck_id) in &tokens {
            enqueue_with(&app, token, json!({ "mode": "bo1", "deckId": deck_id })).await;
        }
        let row = matches_table(&app).await.last().cloned().expect("the match row");
        for seat in 0..2 {
            let expected = drawn(&row, seat);
            assert_eq!(row["portraits"][seat], json!(expected.hero(None, false)));
            assert_eq!(row["loadouts"][seat]["seat"], json!(expected.freeze(None, &[]).seat));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r10043000_a_decks_own_pick_wins() {
        let app = test_app().await;
        let mine = collector(&app, "picky").await;
        let theirs = active_profile(&app, "rival", 1000.0).await;
        let [first, second, _] = decks_from();
        let deck_id = next_uuid();
        let deck = json!({
            "name": "Dressed", "cards": first, "catalogVersion": app.catalog.version,
            "portrait": "vanilla", "cardBackCosmetic": "card-back-standard",
        });
        let (status, body) = request(&app, "PUT", &format!("/api/decks/{deck_id}"), &mine, Some(deck)).await;
        assert_eq!(status, 200, "{body}");
        let rival_deck = save_deck_for(&app, "rival", &second, "rival's deck").await;
        enqueue_with(&app, &mine, json!({ "mode": "bo1", "deckId": deck_id })).await;
        enqueue_with(&app, &theirs, json!({ "mode": "bo1", "deckId": rival_deck })).await;
        // The deck's picks are among no favorites, so no draw could have brought them.
        let row = matches_table(&app).await.last().cloned().expect("the match row");
        let seat = usize::from(row["players"][0] != "picky");
        assert_eq!(row["portraits"][seat], "vanilla");
        assert_eq!(row["loadouts"][seat]["seat"]["cardBack"], "card-back-standard");
    }
}

/// R1834002, queue half: a Bo1 ticket freezes its deck's slots (as R642 its portrait), and the match row
/// keeps each seat's loadout: the deck's pick, else the account's, else the default, plus card picks of the
/// dealt cards. All Random wears the account's.
mod r1834002_the_loadout_the_ticket_freezes {
    use super::*;
    use jackioh_server::cosmetics::{full_art_of, registry};
    use jackioh_server::economy::store::CardPicks;

    async fn wear(app: &Arc<App>, token: &str, values: Value) {
        let (status, body) = request(
            app,
            "PUT",
            "/api/settings",
            token,
            Some(json!({ "groups": { "cosmetics": { "at": 1, "values": values } } })),
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }

    async fn save_with_slots(app: &Arc<App>, token: &str, deck_id: &str, cards: &[String], slots: Value) {
        let mut body = json!({ "name": "The deck", "cards": cards, "catalogVersion": app.catalog.version });
        if let (Some(body), Some(slots)) = (body.as_object_mut(), slots.as_object()) {
            body.extend(slots.clone());
        }
        let (status, answer) = request(app, "PUT", &format!("/api/decks/{deck_id}"), token, Some(body)).await;
        assert_eq!(status, 200, "{answer}");
    }

    async fn pick(app: &Arc<App>, token: &str, body: Value) {
        let (status, answer) = request(app, "PUT", "/api/card-picks", token, Some(body)).await;
        assert_eq!(status, 200, "{answer}");
    }

    #[tokio::test(start_paused = true)]
    async fn r1834002_best_of_1_freezes_the_loadout() {
        let app = test_app().await;
        let swapper = active_profile(&app, "dresser", 1000.0).await;
        let rival = active_profile(&app, "plain", 1000.0).await;
        let [mine, theirs, _] = decks_from();
        let full_art_card = mine
            .iter()
            .find(|card| full_art_of(registry(), card).is_some())
            .cloned()
            .expect("a deck card with a full art");
        let full_art = full_art_of(registry(), &full_art_card).map(|c| c.id.clone()).unwrap_or_default();
        let plain_card = mine
            .iter()
            .find(|card| full_art_of(registry(), card).is_none())
            .cloned()
            .expect("a deck card with no full art");
        let deck_id = next_uuid();
        let rival_deck_id = next_uuid();

        save_with_slots(
            &app,
            &swapper,
            &deck_id,
            &mine,
            json!({ "tableCosmetic": "table-felt", "cardBackCosmetic": "card-back-lacquer" }),
        )
        .await;
        wear(&app, &swapper, json!({ "table": "table-wood", "field": "field-rain", "foil": "foil-rainbow" }))
            .await;
        // A deck card picks a border (one outside it never freezes); the owned full art prints by the
        // account's Full-art switch, on by default.
        pick(&app, &swapper, json!({ "cardId": plain_card, "border": "border-bone" })).await;
        pick(&app, &swapper, json!({ "cardId": theirs[0], "border": "border-bone" })).await;
        let mut tx = app.db.begin(None).await.expect("begin");
        tx.economy_cosmetics_grant(&CosmeticGrant {
            profile_id: "dresser".to_string(),
            card_id: Some(full_art_card.clone()),
            cosmetic_id: full_art.clone(),
            delta: 1,
            reason: EconomyReason::Dev,
            reference: None,
            dev: true,
            at: now_ms(),
        })
        .await
        .expect("economy.cosmetics.grant");
        // The rival's store holds what no write check would take now: a newer client's id and an unowned full
        // art. Both freeze as nothing.
        tx.economy_card_picks_put(
            "plain",
            &CardPicks {
                card_id: theirs[1].clone(),
                foil: Some("foil-from-a-newer-client".to_string()),
                full_art: Some(true.into()),
                ..CardPicks::default()
            },
            now_ms(),
        )
        .await
        .expect("economy.cardPicks.put");
        tx.commit().await.expect("commit");
        assert_eq!(save(&app, &rival, &rival_deck_id, &theirs, None).await, 200);

        let (_, queued) = enqueue_with(&app, &swapper, json!({ "mode": "bo1", "deckId": deck_id })).await;
        let ticket_id = queued["ticketId"].as_str().unwrap_or("").to_string();
        assert_eq!(
            ticket(&app, &ticket_id).await["deckSlots"],
            json!({ "table": "table-felt", "cardBack": "card-back-lacquer" })
        );
        save_with_slots(&app, &swapper, &deck_id, &mine, json!({ "tableCosmetic": "table-neon-grid" })).await;
        assert_eq!(
            ticket(&app, &ticket_id).await["deckSlots"],
            json!({ "table": "table-felt", "cardBack": "card-back-lacquer" })
        );
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &rival, json!({ "mode": "bo1", "deckId": rival_deck_id })).await;
        assert_eq!(paired["status"], "matched");

        let row = matches_table(&app).await.last().cloned().expect("the match row");
        // R1989000: the coin seats the pair; each loadout travels with its profile.
        let seed = row["seed"].as_str().unwrap_or_default().to_string();
        let dresser_is_p1 = seat_coin_p1_first(&seed);
        let (first, second) = if dresser_is_p1 { ("dresser", "plain") } else { ("plain", "dresser") };
        assert_eq!(row["players"], json!([first, second]));
        // R3015005: the setting's full art frozen as the level it prints. Deck and account slots override;
        // unpicked cards wear default (R1953001).
        let mut cards = vec![
            json!({ "cardId": full_art_card, "fullArt": "version-full-art" }),
            json!({ "cardId": plain_card, "border": "border-bone" }),
        ];
        cards.sort_by(|a, b| a["cardId"].as_str().cmp(&b["cardId"].as_str()));
        let dresser_loadout = json!({
            "seat": {
                "table": "table-felt",
                "field": "field-rain",
                "cardBack": "card-back-lacquer",
                "foil": "foil-none",
                "finish": "finish-plain",
                "border": "border-standard",
                "starshipHull": "starship-hull-standard",
                "starshipLivery": "starship-livery-standard",
                "starshipTrail": "starship-trail-standard",
                "starshipPieceSkin": "starship-piece-skin-standard",
            },
            "cards": cards,
        });
        let plain_loadout = json!({ "seat": default_seat_loadout(), "cards": [] });
        let (first_loadout, second_loadout) =
            if dresser_is_p1 { (dresser_loadout, plain_loadout) } else { (plain_loadout, dresser_loadout) };
        assert_eq!(row["loadouts"], json!([first_loadout, second_loadout]));
    }

    #[tokio::test(start_paused = true)]
    async fn r1834002_all_random_wears_the_accounts_picks() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let one = active_profile(&app, "random-dresser", 1000.0).await;
        let two = active_profile(&app, "random-plain", 1000.0).await;
        wear(&app, &one, json!({ "table": "table-wood", "cardBack": "card-back-starfield" })).await;
        let picks: Vec<Value> =
            pool().iter().map(|card| json!({ "cardId": card, "border": "border-wood" })).collect();
        let (status, body) =
            request(&app, "POST", "/api/card-picks/upload", &one, Some(json!({ "cards": picks }))).await;
        assert_eq!(status, 200, "{body}");

        enqueue_with(&app, &one, json!({ "mode": "random", "seed": "loadout-seed" })).await;
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(paired["status"], "matched");
        for row in tickets_table(&app).await {
            assert_eq!(nullable(&row, "deckSlots"), Value::Null);
        }

        let row = matches_table(&app).await.last().cloned().expect("the match row");
        // R1989000: the coin on the pinned seed seats the pair; the dresser's loadout rides their seat.
        assert_eq!(row["seed"], "loadout-seed");
        let dresser_is_p1 = seat_coin_p1_first("loadout-seed");
        let dresser_seat = usize::from(!dresser_is_p1);
        let (first, second) = if dresser_is_p1 {
            ("random-dresser", "random-plain")
        } else {
            ("random-plain", "random-dresser")
        };
        assert_eq!(row["players"], json!([first, second]));
        let mut seat = default_seat_loadout();
        seat["table"] = json!("table-wood");
        seat["cardBack"] = json!("card-back-starfield");
        assert_eq!(row["loadouts"][dresser_seat]["seat"], seat);
        let mut dealt: Vec<String> = row["decks"][dresser_seat]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|card| card.as_str().map(str::to_string))
            .collect();
        dealt.sort();
        dealt.dedup();
        let frozen: Vec<Value> =
            dealt.iter().map(|card| json!({ "cardId": card, "border": "border-wood" })).collect();
        assert!(!frozen.is_empty());
        assert_eq!(row["loadouts"][dresser_seat]["cards"], Value::Array(frozen));
        assert_eq!(row["loadouts"][1 - dresser_seat], json!({ "seat": default_seat_loadout(), "cards": [] }));
    }
}

// R264 — a profile in a series

mod r264_a_series_that_is_not_over_holds_its_players_out_of_the_queue {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r264_refuses_to_queue_a_profile_whose_series_is_not_over_naming_the_series() {
        let app = test_app().await;
        let token = active_profile(&app, "mid-series", 1000.0).await;
        active_profile(&app, "opponent", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "mid-series", &deck, "mid-series's deck").await;
        q!(app, series_create(&from(series_with(&app, "mid-series", "opponent", "picking"))));
        // R1523000: the seat written straight into the store, read as a restart would.
        jackioh_server::seats::hydrate(&app).await.expect("the ledger reads the store");

        let (status, body) = enqueue(&app, &token, &deck_id).await;

        assert_eq!(status, 409);
        assert_eq!(body["error"]["code"], "already_in_match");
        assert_eq!(body["error"]["message"], "Finish your Conquest series first.");
        assert_eq!(body["error"]["details"], json!({ "seriesId": "series-of-mid-series" }));
        assert!(tickets_table(&app).await.is_empty());

        let mut over = series_with(&app, "mid-series", "opponent", "over");
        over["version"] = json!(2);
        assert!(q!(app, series_update(&from(over))));
        jackioh_server::seats::hydrate(&app).await.expect("the ledger reads the store");
        assert_eq!(enqueue(&app, &token, &deck_id).await.0, 200);
    }

    #[tokio::test(start_paused = true)]
    async fn r264_never_pairs_a_ticket_whose_owner_entered_a_series_after_queueing() {
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-left", profile_id: "left", rating: 1000, waited_ms: 5_000, mode: "bo1" },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket { id: "t-right", profile_id: "right", rating: 1000, waited_ms: 4_000, mode: "bo1" },
        )
        .await;
        active_profile(&app, "room-rival", 1000.0).await;
        q!(app, series_create(&from(series_with(&app, "left", "room-rival", "picking"))));

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert_eq!(ticket(&app, "t-right").await["status"], "open");
    }
}

// #8585: the sweep reads only the owners it judges (R7862003 token ticket included).
mod sweep_busy_set_identical_with_outside_series_seeded {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn sweep_busy_set_identical_with_outside_series_seeded() {
        let app = test_app().await;
        for (id, profile_id, waited_ms) in [
            ("t-free-1", "free-1", 30_000),
            ("t-free-2", "free-2", 25_000),
            ("t-held-match", "held-match", 30_000),
            ("t-held-series", "held-series", 30_000),
            ("t-token", "token-owner", 30_000),
        ] {
            seed_ticket(&app, SeedTicket { id, profile_id, rating: 1000, waited_ms, mode: "bo1" }).await;
        }
        q!(
            app,
            queue_terms_insert(&from(json!({
                "ticketId": "t-token", "ranked": false, "tokenId": "token-1", "ipHash": null,
            })))
        );
        // R8774000: the ticket's token is live and may play a person, so the sweep keeps its ticket.
        q!(
            app,
            bot_tokens_insert(&BotToken {
                id: "token-1".to_string(),
                profile_id: "token-owner".to_string(),
                name: "runner".to_string(),
                token_hash: "token-1-hash".to_string(),
                scopes: vec![BotScope::PlayCasual],
                created_at: now_ms(),
                expires_at: now_ms() + 60_000,
                revoked_at: None,
                last_used_at: None,
                last_ip_hash: None,
                standing: "good".to_string(),
            })
        );
        fake_lock(&app)
            .await
            .tables
            .profiles
            .iter_mut()
            .find(|profile| profile.id == "held-match")
            .expect("the held profile")
            .in_match_id = Some("match-held".to_string());
        q!(app, series_create(&from(series_with(&app, "held-series", "series-rival", "picking"))));
        for n in 1..=5 {
            let (a, b) = (format!("out-{n}-a"), format!("out-{n}-b"));
            q!(app, series_create(&from(series_with(&app, &a, &b, "picking"))));
        }

        let calls = record_calls(&mut *fake_lock(&app).await, |_, _| false);
        let report = try_pair(&app).await.expect("a sweep");
        let seen = calls.lock().expect("calls").clone();
        fake_lock(&app).await.on_call = None;

        assert_eq!(report.made, 1);
        assert_eq!(paired_profiles(&app).await, vec![json!(["free-1", "free-2"])]);
        assert_eq!(ticket(&app, "t-held-match").await["status"], "open");
        assert_eq!(ticket(&app, "t-held-series").await["status"], "open");
        assert_eq!(ticket(&app, "t-token").await["status"], "open");

        let claim = seen.iter().position(|method| method == "tickets.claimPair").expect("the claim");
        let (busy, _) = seen.split_at(claim);
        for name in ["profiles.inMatch", "presence.inSeries", "presence.inDuos"] {
            assert!(busy.iter().any(|method| method == name), "calls: {seen:?}");
        }
        assert!(
            busy.iter().all(|method| method != "series.active" && method != "profiles.getMany"),
            "calls: {seen:?}"
        );
        let scoped = busy
            .iter()
            .filter(|method| {
                ["profiles.inMatch", "presence.inSeries", "presence.inDuos"]
                    .iter()
                    .any(|name| name == *method)
            })
            .count();
        assert_eq!(scoped, 3, "calls: {seen:?}");
    }
}

/// Production wiring (real §8 catalog, validator, R111's grant): only that what the shared module refuses is
/// refused at enqueue with its issues and no ticket.
mod r253_what_may_be_queued_through_the_real_validator {
    use super::*;

    struct Real {
        app: Arc<App>,
        token: String,
        pool: Vec<String>,
        size: usize,
    }

    /// One active profile owning every card; deck size is the engine's (BUILD §2).
    async fn real_wiring() -> Real {
        let app = test_app().await;
        let token = active_profile(&app, "real", 1000.0).await;
        Real { app, token, pool: pool(), size: deck_size() }
    }

    async fn expect_refused(w: &Real, body: Value, rule: &str) -> Value {
        let (status, refused) = enqueue_with(&w.app, &w.token, body).await;
        assert_eq!(status, 422, "{refused}");
        assert_eq!(refused["error"]["code"], "loadout_invalid");
        let details = refused["error"]["details"].as_array().cloned().unwrap_or_default();
        assert_eq!(details.first().map(|issue| issue["rule"].clone()), Some(json!(rule)), "{refused}");
        assert_eq!(Some(&refused["error"]["message"]), details.first().map(|issue| &issue["message"]));
        assert!(tickets_table(&w.app).await.is_empty());
        refused
    }

    #[tokio::test(start_paused = true)]
    async fn r253_queues_a_legal_best_of_1_deck_of_real_cards_the_premise() {
        let w = real_wiring().await;
        let deck = w.pool[..w.size].to_vec();
        let deck_id = save_deck_for(&w.app, "real", &deck, "Midrange").await;
        let (status, _) = enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(status, 200);
        assert_eq!(tickets_table(&w.app).await.first().map(|row| row["deck"].clone()), Some(json!(deck)));
    }

    /// A store carrying R111's activation grant over the real catalog, as `app::build` makes it.
    async fn granting_app() -> Arc<App> {
        let app = Arc::try_unwrap(test_app().await)
            .unwrap_or_else(|_| panic!("test_app() hands back its only reference"));
        let (tokens, bans) = (app.catalog.clone(), app.catalog.clone());
        let db = create_e2e_store(E2eStoreOptions {
            catalog: FakeCatalog {
                card_ids: app.catalog.card_ids.clone(),
                is_token: Arc::new(move |card_id: &str| tokens.is_token(card_id)),
                is_banned: Arc::new(move |card_id: &str| bans.is_banned(card_id)),
            },
            now: Arc::new(now_ms),
            redemption: None,
        });
        Arc::new(App { db, ..app })
    }

    #[tokio::test(start_paused = true)]
    async fn r1310000_a_new_account_queues_its_starter_cards_and_is_refused_another() {
        let app = granting_app().await;
        // A new account, activated through R111's trigger, which grants the starter cards.
        fake_lock(&app)
            .await
            .seed_profile(json!({ "id": "starter", "userId": "user-starter", "status": "pending" }));
        q!(app, profiles_set_status("starter", ProfileStatus::Active));
        let token = add_user(&app, "user-starter", "starter@example.test", true);
        let w = Real { app, token, pool: pool(), size: deck_size() };
        let starters: Vec<String> = STARTER_CARDS[..w.size].iter().map(ToString::to_string).collect();
        let unowned = w
            .pool
            .iter()
            .find(|id| !STARTER_CARDS.contains(&id.as_str()))
            .cloned()
            .expect("a card past the starter cards");

        let mut over = starters[1..].to_vec();
        over.push(unowned.clone());
        let over_id = save_deck_for(&w.app, "starter", &over, "Reach").await;
        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": over_id }), "L5").await;
        assert_eq!(refused["error"]["details"][0]["cardId"], json!(unowned), "{refused}");

        let deck_id = save_deck_for(&w.app, "starter", &starters, "Starter").await;
        let (status, body) =
            enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(tickets_table(&w.app).await.first().map(|row| row["deck"].clone()), Some(json!(starters)));
    }

    #[tokio::test(start_paused = true)]
    async fn r253_refuses_a_best_of_1_deck_one_card_short_l2_naming_the_deck_as_the_player_named_it() {
        let w = real_wiring().await;
        let short = w.pool[..w.size - 1].to_vec();
        // A short draft is saved without complaint (R250); the queue judges it.
        let deck_id = save_deck_for(&w.app, "real", &short, "Midrange").await;

        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": deck_id }), "L2").await;
        assert!(refused["error"]["message"].as_str().unwrap_or("").contains("Midrange"));
    }

    /// R1705001: a deck saved at `EARLIER_DECK_SIZE` is a draft: saved (D2 is "at most"), refused at the
    /// queue under L2 until filled; then it queues.
    #[tokio::test(start_paused = true)]
    async fn r1705001_a_saved_twenty_card_deck_saves_and_is_refused_at_queue_naming_it() {
        let w = real_wiring().await;
        let earlier = usize::try_from(EARLIER_DECK_SIZE).expect("a deck size");
        let resave = |cards: &[String]| {
            let now = now_ms();
            from::<SavedDeck>(json!({
                "id": "a1705001-0000-4000-8000-000000000001",
                "profileId": "real",
                "name": "Old Faithful",
                "cards": cards,
                "portrait": null,
                "catalogVersion": w.app.catalog.version,
                "createdAt": now,
                "updatedAt": now,
            }))
        };
        let deck_id = "a1705001-0000-4000-8000-000000000001";
        save_deck_as(&w.app, deck_id, "real", &w.pool[..earlier], "Old Faithful").await;
        let again = q!(w.app, decks_upsert(&resave(&w.pool[..earlier]), MAX_SAVED_DECKS as i64));
        assert_eq!(to_json(&again), json!("updated"));

        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": deck_id }), "L2").await;
        let message = refused["error"]["message"].as_str().unwrap_or("");
        assert!(message.contains("Old Faithful"), "{message}");
        assert!(message.contains(&w.size.to_string()), "{message}");

        let full = q!(w.app, decks_upsert(&resave(&w.pool[..w.size]), MAX_SAVED_DECKS as i64));
        assert_eq!(to_json(&full), json!("updated"));
        let (status, body) =
            enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            tickets_table(&w.app).await.first().map(|row| row["deck"].clone()),
            Some(json!(w.pool[..w.size]))
        );
    }

    /// R2195000, R2511001: a deck holding a Core card and its Legacy card queues, each its own card.
    #[tokio::test(start_paused = true)]
    async fn r2195000_r2511001_queues_a_best_of_1_deck_holding_a_core_card_and_its_legacy_card() {
        let w = real_wiring().await;
        let (core, legacy) = ("core-002", "traininggrounds-041");
        assert!(w.pool.iter().any(|id| id == legacy), "the Legacy card ships");
        assert!(w.pool.iter().any(|id| id == core), "the Core card ships");
        let rest: Vec<String> =
            w.pool.iter().filter(|id| *id != core && *id != legacy).take(w.size - 2).cloned().collect();
        let both: Vec<String> =
            [core, legacy].iter().map(|id| (*id).to_string()).chain(rest.iter().cloned()).collect();
        let both_deck = save_deck_for(&w.app, "real", &both, "Twins").await;
        let (status, body) =
            enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": both_deck })).await;
        assert_eq!(status, 200, "{body}");
    }

    /// R1420, R3535000: Stinkyscape+ cards queue since the set shipped (#3573).
    #[tokio::test(start_paused = true)]
    async fn r1420_a_stinkyscape_plus_deck_queues_since_it_shipped() {
        let w = real_wiring().await;
        let set_cards: Vec<String> =
            w.pool.iter().filter(|id| id.starts_with("stinkyscapeplus-")).take(3).cloned().collect();
        assert_eq!(set_cards.len(), 3, "the set ships: {:?}", w.pool.len());
        let rest: Vec<String> =
            w.pool.iter().filter(|id| !set_cards.contains(id)).take(w.size - 3).cloned().collect();
        let deck: Vec<String> = set_cards.iter().cloned().chain(rest).collect();
        let deck_id = save_deck_for(&w.app, "real", &deck, "Plus").await;
        let (status, body) =
            enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(status, 200, "{body}");
    }

    #[tokio::test(start_paused = true)]
    async fn r253_refuses_a_best_of_1_deck_holding_a_token_l3_and_one_the_collection_no_longer_covers_l5() {
        let w = real_wiring().await;
        let token = jackioh_cards::CATALOG
            .values()
            .find(|def| def.token)
            .map(|def| def.id.clone())
            .unwrap_or_default();
        assert!(!token.is_empty());
        let mut with_token = vec![token];
        with_token.extend(w.pool[1..w.size].iter().cloned());
        let token_deck = save_deck_for(&w.app, "real", &with_token, "Sheepish").await;
        expect_refused(&w, json!({ "mode": "bo1", "deckId": token_deck }), "L3").await;

        // L5: the collection is server-owned and can move after a save.
        let legal = save_deck_for(&w.app, "real", &w.pool[..w.size], "Legal").await;
        fake_lock(&w.app).await.tables.collection.clear();
        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": legal }), "L5").await;
        assert!(refused["error"]["message"].as_str().unwrap_or("").contains("Legal"));
    }

    #[tokio::test(start_paused = true)]
    async fn r253_refuses_a_best_of_3_trio_whose_decks_share_a_card_l4_naming_both_decks() {
        let w = real_wiring().await;
        let size = w.size;
        let one = w.pool[..size].to_vec();
        let shared = one[0].clone();
        let mut two = vec![shared.clone()];
        two.extend(w.pool[size + 1..size * 2].iter().cloned());
        let three = w.pool[size * 2..size * 3].to_vec();
        let ids = [
            Some(save_deck_for(&w.app, "real", &one, "Aggro").await),
            Some(save_deck_for(&w.app, "real", &two, "Control").await),
            Some(save_deck_for(&w.app, "real", &three, "Tempo").await),
        ];
        // A loose trio is saved (R252) and judged here.
        let trio_id = save_trio_for(&w.app, "real", Some(ids), "Main").await;

        let refused = expect_refused(&w, json!({ "mode": "bo3", "trioId": trio_id }), "L4").await;
        let message = refused["error"]["message"].as_str().unwrap_or("").to_string();
        assert!(message.contains("Aggro"), "{message}");
        assert!(message.contains("Control"), "{message}");
        assert_eq!(refused["error"]["details"][0]["cardId"], json!(shared));
    }

    #[tokio::test(start_paused = true)]
    async fn r253_refuses_a_best_of_3_trio_with_an_empty_slot_as_l1() {
        let w = real_wiring().await;
        let size = w.size;
        let one = w.pool[..size].to_vec();
        let two = w.pool[size..size * 2].to_vec();
        let ids = [
            Some(save_deck_for(&w.app, "real", &one, "Aggro").await),
            None,
            Some(save_deck_for(&w.app, "real", &two, "Control").await),
        ];
        let trio_id = save_trio_for(&w.app, "real", Some(ids), "Gappy").await;

        expect_refused(&w, json!({ "mode": "bo3", "trioId": trio_id }), "L1").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r253_queues_a_legal_trio_of_real_cards_freezing_its_three_decks_with_their_names() {
        let w = real_wiring().await;
        let size = w.size;
        let decks: Vec<Vec<String>> = (0..3).map(|n| w.pool[size * n..size * (n + 1)].to_vec()).collect();
        let ids = [
            Some(save_deck_for(&w.app, "real", &decks[0], "Aggro").await),
            Some(save_deck_for(&w.app, "real", &decks[1], "Control").await),
            Some(save_deck_for(&w.app, "real", &decks[2], "Tempo").await),
        ];
        let trio_id = save_trio_for(&w.app, "real", Some(ids), "Main").await;

        let (status, _) = enqueue_with(&w.app, &w.token, json!({ "mode": "bo3", "trioId": trio_id })).await;

        assert_eq!(status, 200);
        let trio = tickets_table(&w.app).await.first().map(|row| row["trio"].clone()).unwrap_or(Value::Null);
        assert_eq!(trio["name"], "Main");
        for (n, name) in ["Aggro", "Control", "Tempo"].iter().enumerate() {
            let deck = &trio["decks"][n];
            assert_eq!(deck["name"], *name);
            assert_eq!(deck["cards"], json!(decks[n]));
            assert_eq!(nullable(deck, "portrait"), Value::Null);
        }
    }
}

// R890000: the seat compare-and-set between the sweep's read and the claim

mod r890000_a_room_join_between_the_sweep_read_and_the_claim {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r890000_room_join_between_sweep_read_and_claim_leaves_one_match() {
        let app = test_app().await;
        let t = |id, profile_id| SeedTicket { id, profile_id, rating: 1000, waited_ms: 1_000, mode: "bo1" };
        seed_ticket(&app, t("t-r89-a", "r89-a")).await;
        seed_ticket(&app, t("t-r89-b", "r89-b")).await;

        // Room join seats `r89-a` in rival match between sweep busy-set read and claim.
        fake_lock(&app).await.before_call = Some(Arc::new(|method: &str, tables: &mut FakeTables| {
            if method == "tickets.claimPair"
                && let Some(row) = tables.profiles.iter_mut().find(|row| row.id == "r89-a")
                && row.in_match_id.is_none()
            {
                row.in_match_id = Some("r89-room-match".to_string());
            }
            CallOutcome::Proceed
        }));

        let report = try_pair(&app).await.expect("a sweep");
        fake_lock(&app).await.before_call = None;

        // Never started: no match row, one failed start, `r89-a` still in its room match; both tickets stay
        // claimed.
        assert_eq!(report.made, 0);
        assert_eq!(report.failed.len(), 1);
        assert!(matches_table(&app).await.is_empty());
        assert_eq!(in_match_of(&app, "r89-a").await, json!("r89-room-match"));
        assert_eq!(in_match_of(&app, "r89-b").await, Value::Null);
        assert_eq!(ticket(&app, "t-r89-a").await["status"], "matched");
        assert_eq!(ticket(&app, "t-r89-b").await["status"], "matched");
    }
}

// R1989000 — the match seed's coin seats every 1v1 door

/// R1989000, queue half: the seed set seats both orders, a seed seats the same way twice, and a `seat` pin
/// skips the coin, the older ticket winning a conflict.
mod r1989000_the_seed_coin_seats_the_pair {
    use super::*;

    /// Fixed seeds; the coin test asserts they deal both seat orders.
    const SEEDS: [&str; 8] = [
        "coin-alpha",
        "coin-bravo",
        "coin-charlie",
        "coin-delta",
        "coin-echo",
        "coin-foxtrot",
        "coin-golf",
        "coin-hotel",
    ];

    /// Two profiles paired on Best of 1, the first carrying `seed` (and maybe `seat`).
    async fn paired_on(app: &Arc<App>, first: &str, second: &str, seed: &str, seat: Option<&str>) -> Value {
        let [one, ..] = decks_from();
        let two = decks_from()[1].clone();
        let deck_one = save_deck_for(app, first, &one, &format!("{first}'s deck")).await;
        let deck_two = save_deck_for(app, second, &two, &format!("{second}'s deck")).await;
        let mut first_body = json!({ "mode": "bo1", "deckId": deck_one, "seed": seed });
        if let Some(seat) = seat {
            first_body["seat"] = json!(seat);
        }
        let token_one = active_profile(app, first, 1000.0).await;
        let token_two = active_profile(app, second, 1000.0).await;
        let (_, queued) = enqueue_with(app, &token_one, first_body).await;
        assert_eq!(queued["status"], "open");
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(app, &token_two, json!({ "mode": "bo1", "deckId": deck_two })).await;
        assert_eq!(paired["status"], "matched", "{paired}");
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();
        q!(app, matches_get(&match_id)).map(|row| to_json(&row)).expect("the match row")
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_fixed_seed_set_seats_both_orders_and_the_same_seed_seats_the_same_way() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let mut seen_p1_first = false;
        let mut seen_p2_first = false;
        for (index, seed) in SEEDS.into_iter().enumerate() {
            let row =
                paired_on(&app, &format!("coin-a-{index}"), &format!("coin-b-{index}"), seed, None).await;
            assert_eq!(row["seed"], seed);
            let older_is_p1 = seat_coin_p1_first(seed);
            let (first, second) = if older_is_p1 {
                (format!("coin-a-{index}"), format!("coin-b-{index}"))
            } else {
                (format!("coin-b-{index}"), format!("coin-a-{index}"))
            };
            assert_eq!(row["players"], json!([first, second]), "seed {seed}");
            seen_p1_first |= older_is_p1;
            seen_p2_first |= !older_is_p1;
            let again =
                paired_on(&app, &format!("coin-c-{index}"), &format!("coin-d-{index}"), seed, None).await;
            let (first, second) = if older_is_p1 {
                (format!("coin-c-{index}"), format!("coin-d-{index}"))
            } else {
                (format!("coin-d-{index}"), format!("coin-c-{index}"))
            };
            assert_eq!(again["players"], json!([first, second]), "seed {seed} again");
        }
        assert!(seen_p1_first && seen_p2_first, "the fixed set must deal both seat orders");
        assert_eq!(e2e_seed_count(), 0);
        assert_eq!(e2e_seat_count(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_seat_pin_skips_the_coin_with_the_older_ticket_winning_a_conflict() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        // A pin against the coin: the older takes the pinned seat either way.
        for seed in SEEDS {
            let older_pin = if seat_coin_p1_first(seed) { "p2" } else { "p1" };
            let row =
                paired_on(&app, &format!("pin-a-{seed}"), &format!("pin-b-{seed}"), seed, Some(older_pin))
                    .await;
            let (first, second) = if older_pin == "p1" {
                (format!("pin-a-{seed}"), format!("pin-b-{seed}"))
            } else {
                (format!("pin-b-{seed}"), format!("pin-a-{seed}"))
            };
            assert_eq!(row["players"], json!([first, second]), "seed {seed}");
        }
        assert_eq!(e2e_seat_count(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_younger_only_pin_seats_the_younger_and_the_older_takes_the_free_seat() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let [one, ..] = decks_from();
        let [two, ..] = [decks_from()[1].clone()];
        let deck_one = save_deck_for(&app, "young-old", &one, "old's deck").await;
        let deck_two = save_deck_for(&app, "young-new", &two, "young's deck").await;
        let token_old = active_profile(&app, "young-old", 1000.0).await;
        let token_new = active_profile(&app, "young-new", 1000.0).await;
        let (_, queued) = enqueue_with(&app, &token_old, json!({ "mode": "bo1", "deckId": deck_one })).await;
        assert_eq!(queued["status"], "open");
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) =
            enqueue_with(&app, &token_new, json!({ "mode": "bo1", "deckId": deck_two, "seat": "p1" })).await;
        assert_eq!(paired["status"], "matched", "{paired}");
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).expect("the match row");
        assert_eq!(row["players"], json!(["young-new", "young-old"]));
        assert_eq!(e2e_seat_count(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_seat_pin_is_forgotten_with_its_ticket_on_cancel() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let token = active_profile(&app, "pin-cancel", 1000.0).await;
        let [one, ..] = decks_from();
        let deck_id = save_deck_for(&app, "pin-cancel", &one, "pin-cancel's deck").await;
        let (status, queued) =
            enqueue_with(&app, &token, json!({ "mode": "bo1", "deckId": deck_id, "seat": "p1" })).await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(e2e_seat_count(), 1);
        let (status, body) = cancel(&app, &token).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(e2e_seat_count(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_seat_is_refused_outside_end_to_end_mode() {
        let _seeds = SEED_MAP.lock().await;
        let app =
            test_app_with(TestAppOptions { e2e: false, skip_fixtures: true, ..TestAppOptions::default() })
                .await;
        let token = active_profile(&app, "prod-seat", 1000.0).await;
        let [one, ..] = decks_from();
        let deck_id = save_deck_for(&app, "prod-seat", &one, "prod-seat's deck").await;
        let (status, refused) =
            enqueue_with(&app, &token, json!({ "mode": "bo1", "deckId": deck_id, "seat": "p1" })).await;
        assert_eq!(status, 400, "{refused}");
        assert!(refused["error"]["message"].as_str().unwrap_or_default().contains("seat"), "{refused}");
        assert!(tickets_table(&app).await.is_empty());
        assert_eq!(e2e_seat_count(), 0);
    }
}

/// #3490's duplicate request (#3516): §9.5 holds one open ticket a player; a second enqueue is told which is
/// open.
mod a_second_enqueue_is_refused {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_second_enqueue_is_409_already_queued_naming_the_open_ticket() {
        let app = test_app().await;
        let token = active_profile(&app, "again", 1000.0).await;
        let [deck, ..] = decks_from();
        let deck_id = save_deck_for(&app, "again", &deck, "again's deck").await;

        let (status, queued) = enqueue(&app, &token, &deck_id).await;
        assert_eq!(status, 200, "{queued}");
        let ticket_id = queued["ticketId"].as_str().unwrap_or("").to_string();
        assert!(!ticket_id.is_empty());

        let (status, refused) = enqueue(&app, &token, &deck_id).await;
        assert_eq!(status, 409, "{refused}");
        assert_eq!(refused["error"]["code"], "already_queued");
        assert_eq!(refused["error"]["details"]["ticketId"], json!(ticket_id));
        assert_eq!(open_count(&app).await, 1);
        assert_eq!(tickets_table(&app).await.len(), 1);
    }
}

/// R5351000: the sweep takes the win-rate snapshot (R3049000) before it claims, so a held pair leaves both
/// tickets open (`queued: true`), no flag set, no seat held, until the game exists.
mod r5351000_a_pair_waits_for_the_statistics_before_it_claims {
    use super::*;

    fn bo1(id: &'static str, profile_id: &'static str) -> SeedTicket<'static> {
        SeedTicket { id, profile_id, rating: 1000, waited_ms: 1_000, mode: "bo1" }
    }

    #[tokio::test(start_paused = true)]
    async fn r5351000_two_queued_players_are_neither_flagged_nor_seated_while_the_statistics_load() {
        let app = test_app().await;
        seed_ticket(&app, bo1("t-a", "player-a")).await;
        seed_ticket(&app, bo1("t-b", "player-b")).await;
        let sample = sample_at_first_load(&app, &["player-a", "player-b"]).await;

        let made = try_pair(&app).await.expect("a sweep").made;
        stop_sampling(&app).await;

        assert_eq!(
            sample.lock().expect("the sample").clone(),
            Some(LoadSample { open_tickets: 2, flagged: 0, seated: 0, claimed_rooms: 0 }),
            "at the load's first read both tickets are open, nobody is flagged or seated",
        );
        assert_eq!(made, 1);
        let match_id = in_match_of(&app, "player-a").await;
        assert_ne!(match_id, Value::Null);
        assert_eq!(in_match_of(&app, "player-b").await, match_id);
        let id = match_id.as_str().expect("a match id");
        assert!(app.matches.has(id), "the match is running");
        let rows = matches_table(&app).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["status"], "live");
    }

    #[tokio::test(start_paused = true)]
    async fn r5351000_a_ticket_canceled_while_the_statistics_load_stays_canceled() {
        let app = test_app().await;
        seed_ticket(&app, bo1("t-a", "player-a")).await;
        seed_ticket(&app, bo1("t-b", "player-b")).await;
        let reached = Arc::new(AtomicU32::new(0));
        let seen = Arc::clone(&reached);
        fake_lock(&app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == MATCH_WIN_RATES_READ && seen.fetch_add(1, Ordering::SeqCst) == 0 {
                for ticket in tables.tickets.iter_mut().filter(|ticket| ticket.id == "t-b") {
                    ticket.status = jackioh_server::db::store::TicketStatus::Canceled;
                }
            }
            CallOutcome::Proceed
        }));

        let made = try_pair(&app).await.expect("a sweep").made;
        stop_sampling(&app).await;

        assert_eq!(reached.load(Ordering::SeqCst), 1, "the statistics were read once");
        assert_eq!(made, 0);
        assert!(matches_table(&app).await.is_empty());
        assert_eq!(in_match_of(&app, "player-a").await, Value::Null);
        assert_eq!(in_match_of(&app, "player-b").await, Value::Null);
        assert_eq!(ticket(&app, "t-a").await["status"], "open");
        assert_eq!(ticket(&app, "t-b").await["status"], "cancelled");
    }
}

// R6370000 — All Random pairs and deals by format

mod r6370000_all_random_by_format {
    use super::*;
    use jackioh_engine::{Format, FormatPick, LeanPick};
    use jackioh_server::actor::engine::deal_random_deck_in;
    use jackioh_shared::formats::resolve_format;

    /// Two players enqueue `first` then `second`; the second's answer.
    async fn enqueue_pair(app: &Arc<App>, names: [&str; 2], first: Value, second: Value) -> Value {
        let one = active_profile(app, names[0], 1000.0).await;
        let two = active_profile(app, names[1], 1000.0).await;
        let (status, queued) = enqueue_with(app, &one, first).await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(queued["status"], "open", "{queued}");
        tokio::time::advance(Duration::from_millis(1)).await;
        let (status, answered) = enqueue_with(app, &two, second).await;
        assert_eq!(status, 200, "{answered}");
        answered
    }

    /// The paired match's row, its format pick read back (`"all"` when absent).
    async fn paired_row(app: &App, answered: &Value) -> (String, Value, FormatPick) {
        assert_eq!(answered["status"], "matched", "{answered}");
        let match_id = answered["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id)).map(|row| to_json(&row)).expect("the match row");
        let played: FormatPick = row.get("format").cloned().map_or(FormatPick::All, from);
        (match_id, row, played)
    }

    /// Each seat's deck is what `deal_random_deck_in` deals its stream with its player's lean, in `format`.
    async fn assert_dealt(
        app: &App,
        match_id: &str,
        row: &Value,
        seats: [(&str, Option<LeanPick>); 2],
        format: Option<Format>,
    ) {
        let seed = row["seed"].as_str().expect("a seed");
        for (profile, lean) in seats {
            let at =
                row["players"].as_array().and_then(|players| players.iter().position(|id| id == profile));
            let stream = if at == Some(0) { "p1-deck" } else { "p2-deck" };
            let dealt = deal_random_deck_in(&format!("{seed}:{stream}"), lean, format);
            assert_eq!(seat_deck(app, match_id, profile).await, json!(dealt), "{profile}");
            if let Some(format) = format {
                for id in &dealt {
                    let set = jackioh_cards::CATALOG.get(id).expect("a catalog card").set;
                    assert!(format.holds(set), "{profile}: {id} is of {set}, outside {format}");
                }
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_two_all_tickets_pair_and_deal_as_before() {
        let app = test_app().await;
        let answered = enqueue_pair(
            &app,
            ["fa-one", "fa-two"],
            json!({ "mode": "random", "format": "all" }),
            json!({ "mode": "random" }),
        )
        .await;
        let (match_id, row, played) = paired_row(&app, &answered).await;
        assert_eq!(played, FormatPick::All);
        assert_eq!(row.get("format"), None, "an all game's row stores no format");
        let seed = row["seed"].as_str().expect("a seed").to_string();
        for profile in ["fa-one", "fa-two"] {
            let at =
                row["players"].as_array().and_then(|players| players.iter().position(|id| id == profile));
            let stream = if at == Some(0) { "p1-deck" } else { "p2-deck" };
            assert_eq!(
                seat_deck(&app, &match_id, profile).await,
                json!(deal_random_deck(&format!("{seed}:{stream}"), None)),
                "the deal before R6370000"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_two_tickets_of_one_format_pair_and_play_it() {
        let app = test_app().await;
        let answered = enqueue_pair(
            &app,
            ["fx-one", "fx-two"],
            json!({ "mode": "random", "format": "core" }),
            json!({ "mode": "random", "format": "core" }),
        )
        .await;
        let (match_id, row, played) = paired_row(&app, &answered).await;
        assert_eq!(played, FormatPick::Format(Format::Core));
        // A format game is ranked as All Random is, on its ladder (R604, R2778000).
        assert_eq!(row["ranked"], true);
        assert_eq!(to_json(&q!(app, matches_mode_of(&match_id))), json!("random"));
        assert_dealt(&app, &match_id, &row, [("fx-one", None), ("fx-two", None)], Some(Format::Core)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_tickets_of_two_formats_never_pair() {
        let app = test_app().await;
        let answered = enqueue_pair(
            &app,
            ["fy-one", "fy-two"],
            json!({ "mode": "random", "format": "core" }),
            json!({ "mode": "random", "format": "classic" }),
        )
        .await;
        assert_eq!(answered["status"], "open", "{answered}");
        try_pair(&app).await.expect("a sweep");
        assert_eq!(open_count(&app).await, 2);
        assert!(matches_table(&app).await.is_empty());
        let formats: Vec<Value> = tickets_table(&app).await.iter().map(|row| row["format"].clone()).collect();
        assert_eq!(formats, vec![json!("core"), json!("classic")], "each ticket keeps its pick");
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_a_format_and_a_random_ticket_play_the_format() {
        for (first, second) in [("stinkyscape", "random"), ("random", "stinkyscape")] {
            let app = test_app().await;
            let answered = enqueue_pair(
                &app,
                ["fr-one", "fr-two"],
                json!({ "mode": "random", "format": first }),
                json!({ "mode": "random", "format": second }),
            )
            .await;
            let (match_id, row, played) = paired_row(&app, &answered).await;
            assert_eq!(played, FormatPick::Format(Format::Stinkyscape), "{first} with {second}");
            assert_dealt(
                &app,
                &match_id,
                &row,
                [("fr-one", None), ("fr-two", None)],
                Some(Format::Stinkyscape),
            )
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_two_random_tickets_play_the_format_the_seed_draws() {
        let app = test_app().await;
        let answered = enqueue_pair(
            &app,
            ["frr-one", "frr-two"],
            json!({ "mode": "random", "format": "random" }),
            json!({ "mode": "random", "format": "random", "leanSet": "newest" }),
        )
        .await;
        let (match_id, row, played) = paired_row(&app, &answered).await;
        let seed = row["seed"].as_str().expect("a seed");
        let drawn = resolve_format(FormatPick::Random, FormatPick::Random, seed).expect("two randoms pair");
        assert_eq!(played, drawn);
        let FormatPick::Format(format) = drawn else { panic!("two randoms play a format, not {drawn:?}") };
        assert_dealt(
            &app,
            &match_id,
            &row,
            [("frr-one", None), ("frr-two", Some(LeanPick::Newest))],
            Some(format),
        )
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_an_all_and_a_random_ticket_never_pair() {
        let app = test_app().await;
        let answered = enqueue_pair(
            &app,
            ["far-one", "far-two"],
            json!({ "mode": "random" }),
            json!({ "mode": "random", "format": "random" }),
        )
        .await;
        assert_eq!(answered["status"], "open", "{answered}");
        try_pair(&app).await.expect("a sweep");
        assert_eq!(open_count(&app).await, 2);
        assert!(matches_table(&app).await.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_a_malformed_format_or_one_on_best_of_1_or_conquest_is_refused() {
        let app = test_app().await;
        let one = active_profile(&app, "fbad", 1000.0).await;
        for format in [json!("junk"), json!("Core"), json!("core "), json!(true), json!(3), json!(["core"])] {
            let (status, refused) =
                enqueue_with(&app, &one, json!({ "mode": "random", "format": format })).await;
            assert_eq!(status, 400, "{format}: {refused}");
        }
        let deck = save_deck_for(&app, "fbad", &decks_from()[0], "fbad's deck").await;
        for format in [json!("all"), json!("core"), json!("random")] {
            let (status, refused) =
                enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck, "format": format })).await;
            assert_eq!(status, 400, "Best of 1 with {format}: {refused}");
            let (status, refused) =
                enqueue_with(&app, &one, json!({ "mode": "bo3", "trioId": "any", "format": format })).await;
            assert_eq!(status, 400, "Conquest with {format}: {refused}");
        }
        assert!(tickets_table(&app).await.is_empty());
        // `null` is "all", as an absent format is.
        let (status, queued) = enqueue_with(&app, &one, json!({ "mode": "random", "format": null })).await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(ticket(&app, queued["ticketId"].as_str().unwrap_or("")).await.get("format"), None);
    }

    #[tokio::test(start_paused = true)]
    async fn r6370000_a_lean_outside_the_format_deals_no_lean() {
        let app = test_app().await;
        // Meditative is outside the Core format: that seat is dealt as if it leaned on nothing.
        let answered = enqueue_pair(
            &app,
            ["fl-one", "fl-two"],
            json!({ "mode": "random", "format": "core", "leanSet": "Meditative" }),
            json!({ "mode": "random", "format": "core" }),
        )
        .await;
        let (match_id, row, played) = paired_row(&app, &answered).await;
        assert_eq!(played, FormatPick::Format(Format::Core));
        assert_eq!(LeanPick::Set(jackioh_engine::SetName::Meditative).resolve_in(Some(Format::Core)), None);
        assert_dealt(&app, &match_id, &row, [("fl-one", None), ("fl-two", None)], Some(Format::Core)).await;
    }
}
