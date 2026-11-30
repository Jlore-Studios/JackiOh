//! SPEC §11: queue rules and modes under §9.5. R165 (loadouts), R166 (sweep order), R167 (cancel),
//! R253 (deck validation), R257 (modes, R259 series), R258 (random deal), R264 (series block),
//! R1372/R924000 (set lean), R1450 (reaping), R640001 (gap limit), R640002/R1996000 (readout cache).
//! Surface contract: docs/v0.3.0/SURFACE.md §11.3; catalog grant R111; auth gate §9.4.
//!
//! Everything runs on tokio's paused clock through `test_app()`, the production wiring on the fake store,
//! so every pairing starts a real game. R166's fixture writes tickets straight into the store.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::{
    DEFAULT_PORTRAIT, EARLIER_DECK_SIZE, PortraitId, newest_shipped_set, pick_portrait_from_seed,
};
use jackioh_server::actor::engine::deal_random_deck;
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::http::AuthLevel;
use jackioh_server::api::queue::{
    e2e_seat_count, e2e_seed_count, expected_wait_seconds, seat_coin_p1_first, try_pair,
};
use jackioh_server::api::results::reap_open_matches;
use jackioh_server::app::{App, ROUTES, now_ms};
use jackioh_server::config::{
    BOT_FALLBACK_MAX_SECONDS, MAX_FAIR_GAP, MAX_SAVED_DECKS, MAX_SAVED_TRIOS, OPEN_MATCH_REAP_GRACE_SECONDS,
    QUEUE_READOUT_CACHE_TTL_SECONDS, QUEUE_READOUT_WINDOW_SECONDS, QUEUE_TICKET_STALE_MS,
    RATING_WINDOW_FULL_AFTER_SECONDS, RATING_WINDOW_START, RATING_WINDOW_WIDEN_BY,
    RATING_WINDOW_WIDEN_EVERY_SECONDS, SERIES_POLL_SECONDS, STARTER_CARDS, rating_window,
};
use jackioh_server::cosmetics::portrait_cosmetic_id;
use jackioh_server::db::fake::{
    CallOutcome, E2eStoreOptions, FakeCatalog, FakeData, FakeTables, create_e2e_store,
};
use jackioh_server::db::store::{BotDeck, NewBot, ProfileStatus, SavedDeck, StoreError};
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason};

use crate::support::deps::{TestAppOptions, add_user, call, test_app, test_app_with};
use crate::support::store::{
    LoadSample, fake_lock, from, q, sample_at_first_load, stop_sampling, to_json, uuid,
};

/// R143's seeds sit in a process-wide map shared by this binary: a test that sends a seed or counts it
/// takes this lock, `api::bots`' bot-door tests too (R1989000).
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

/// Catalog playable ids: no tokens, nor sets not shipped (R1420).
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
    [
        pool[..size].to_vec(),
        pool[size..size * 2].to_vec(),
        pool[size * 2..size * 3].to_vec(),
    ]
}

/// An active profile with a token and every card (R111).
async fn active_profile(app: &App, id: &str, rating: f64) -> String {
    let user_id = format!("user-{id}");
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": id, "userId": user_id, "status": "active", "rating": rating }));
    grant_entire_catalog(app, id, None)
        .await
        .expect("the launch grant");
    add_user(app, &user_id, &format!("{id}@example.test"), true)
}

async fn pending_profile(app: &App, id: &str) -> String {
    let user_id = format!("user-{id}");
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": id, "userId": user_id, "status": "pending" }));
    grant_entire_catalog(app, id, None)
        .await
        .expect("the launch grant");
    add_user(app, &user_id, &format!("{id}@example.test"), true)
}

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

/// A client-minted deck or trio id (R256): a UUID, unique within the file.
fn next_uuid() -> String {
    uuid(NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1)
}

/// Saves one deck for the profile under `id`, straight into the store.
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

/// Saves one deck for the profile, straight into the store, and returns its id.
async fn save_deck_for(app: &App, profile_id: &str, cards: &[String], name: &str) -> String {
    let id = next_uuid();
    save_deck_as(app, &id, profile_id, cards, name).await;
    id
}

/// Saves a trio for the profile over the given decks (or three fresh ones) and returns its id.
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
    q!(app, tickets_get(id))
        .map(|row| to_json(&row))
        .unwrap_or(Value::Null)
}

async fn tickets_table(app: &App) -> Vec<Value> {
    to_json(&fake_lock(app).await.tables.tickets)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

async fn matches_table(app: &App) -> Vec<Value> {
    to_json(&fake_lock(app).await.tables.matches)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

async fn series_table(app: &App) -> Vec<Value> {
    to_json(&fake_lock(app).await.tables.series)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

async fn in_match_of(app: &App, profile_id: &str) -> Value {
    q!(app, profiles_get_by_id(profile_id))
        .map(|profile| to_json(&profile)["inMatchId"].clone())
        .unwrap_or(Value::Null)
}

/// A field a Rust row may leave absent or `null`: either reads as `null`.
fn nullable(row: &Value, key: &str) -> Value {
    row.get(key).cloned().unwrap_or(Value::Null)
}

/// The deck the started match gave this profile's seat.
async fn seat_deck(app: &App, match_id: &str, profile_id: &str) -> Value {
    let row = q!(app, matches_get(match_id))
        .map(|row| to_json(&row))
        .unwrap_or(Value::Null);
    let seat = row["players"]
        .as_array()
        .and_then(|players| players.iter().position(|id| id == profile_id));
    match seat {
        Some(seat) => row["decks"][seat].clone(),
        None => Value::Null,
    }
}

/// A ticket written straight into the store; `enqueuedAt` is an offset from the clock's now, so the
/// widening window sees the wait the test intends.
struct SeedTicket<'a> {
    id: &'a str,
    profile_id: &'a str,
    rating: i64,
    waited_ms: i64,
    mode: &'a str,
}

async fn seed_ticket(app: &App, input: SeedTicket<'_>) -> Value {
    seed_ticket_stamped(app, input, &app.catalog.version).await
}

/// `seed_ticket` for a ticket enqueued under `catalog_version`, as a wait that began before a patch is.
async fn seed_ticket_stamped(app: &App, input: SeedTicket<'_>, catalog_version: &str) -> Value {
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": input.profile_id, "status": "active", "rating": input.rating }));
    let [deck, ..] = decks_from();
    let deck = if input.mode == "bo1" {
        json!(deck)
    } else {
        json!([])
    };
    let trio = if input.mode == "bo3" {
        trio_named(input.profile_id)
    } else {
        Value::Null
    };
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

/// R5159000: a catalog version no running server holds, the stamp of a ticket enqueued before a patch.
pub(crate) const OLDER_CATALOG: &str = "v-before-the-patch";

/// R5159000: the ticket as enqueued before a deploy, restamped with `OLDER_CATALOG`.
pub(crate) async fn restamp_older(app: &App, ticket_id: &str) {
    let mut data = fake_lock(app).await;
    let row = data
        .tables
        .tickets
        .iter_mut()
        .find(|row| row.id == ticket_id)
        .expect("the ticket");
    row.catalog_version = OLDER_CATALOG.to_string();
}

/// A frozen trio whose every name says whose it is, over three legal decks.
fn trio_named(owner: &str) -> Value {
    let decks = decks_from();
    let deck = |n: usize| json!({ "name": format!("{owner} {n}"), "cards": decks[n - 1] });
    json!({ "name": format!("{owner}'s trio"), "decks": [deck(1), deck(2), deck(3)] })
}

/// The two profile ids of every match the sweeps created, each pair sorted: R166's tests pair by
/// age and window, and R1989000's coin seats the pair, so seat order is the coin's to decide.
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

/// §9.5: the gap sits inside *both* windows. Each "was left waiting" assertion needs it first, so the
/// test is about R166's *choice*.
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

/// Saves a deck through `PUT /api/decks/:id`, the endpoint a player would use.
async fn save(app: &Arc<App>, token: &str, deck_id: &str, cards: &[String], portrait: Option<&str>) -> u16 {
    let mut body = json!({ "name": "The deck", "cards": cards, "catalogVersion": app.catalog.version });
    if let Some(portrait) = portrait {
        body["portrait"] = json!(portrait);
    }
    request(app, "PUT", &format!("/api/decks/{deck_id}"), token, Some(body))
        .await
        .0
}

/// R1827000: `profile_id` owns `portraits` on its account, as a pack's drop leaves them, so a deck's
/// save may name them.
async fn own_portraits(app: &App, profile_id: &str, portraits: &[PortraitId]) {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("a transaction");
    for portrait in portraits {
        let granted = tx
            .economy_cosmetics_grant(&CosmeticGrant {
                profile_id: profile_id.to_string(),
                card_id: None,
                cosmetic_id: portrait_cosmetic_id(*portrait),
                delta: 1,
                reason: EconomyReason::PackOpen,
                reference: None,
                dev: false,
                at: now_ms(),
            })
            .await
            .expect("the grant");
        assert!(granted, "{portrait} was already owned");
    }
    tx.commit().await.expect("the commit");
}

/// The store's call log and a fault to raise in it.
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

        // A queue-time refusal the player fixes in the deckbuilder is a loadout failure: 422, like L1–L6.
        assert_eq!(body["error"]["code"], "loadout_invalid");
        assert_eq!(status, 422);
        // A 404 would send a client after a route that works.
        assert_ne!(status, 404);
        assert_ne!(body["error"]["code"], "not_found");
        assert_ne!(body["error"]["code"], "stale_catalog");
        let message = body["error"]["message"].as_str().unwrap_or("").to_lowercase();
        assert!(message.contains("deck"), "message: {message}");

        assert_eq!(open_count(&app).await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r165s_control_the_same_profile_and_the_same_route_queue_fine_once_a_deck_is_saved() {
        // Control: only the saved deck changes between the two calls.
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
        // R166 pairs `oldest` with `mid`, the oldest that qualifies, not with `near`, the closest in rating.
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

        // The closer-rated newcomer still waits: a closest-rating matcher would have left `mid`.
        let still_waiting = ticket(&app, "t-near").await;
        assert_eq!(still_waiting["status"], "open");
        assert_eq!(still_waiting["matchId"], Value::Null);
        assert_eq!(ticket(&app, "t-mid").await["status"], "matched");
    }

    #[tokio::test(start_paused = true)]
    async fn r166_pairs_the_oldest_ticket_first_when_two_pairs_are_available_in_one_sweep() {
        // Four tickets, all mutually in window, so the only question is the order the sweep works in.
        let app = test_app().await;
        for (id, profile_id, rating, waited_ms) in [
            ("t-1", "first", 1000, 40_000),
            ("t-2", "second", 1010, 30_000),
            ("t-3", "third", 1020, 20_000),
            ("t-4", "fourth", 1030, 10_000),
        ] {
            seed_ticket(
                &app,
                SeedTicket {
                    id,
                    profile_id,
                    rating,
                    waited_ms,
                    mode: "bo1",
                },
            )
            .await;
        }

        let made = try_pair(&app).await.expect("a sweep").made;

        assert_eq!(made, 2);
        assert_eq!(
            paired_profiles(&app).await,
            vec![json!(["first", "second"]), json!(["fourth", "third"])]
        );
        assert_eq!(open_count(&app).await, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r166_breaks_a_tie_on_ticket_id_so_the_same_open_set_always_pairs_the_same_way() {
        // `t-zebra` is inserted before `t-alpha` at the same instant: the id tie-break pairs `oldest` with
        // `t-alpha`.
        let app = test_app().await;
        let oldest = (1000, 30_000);
        let zebra = (1010, 5_000);
        let alpha = (1020, 5_000);

        // PREMISE: both tied candidates qualify, so the loser loses on its id alone.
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

        // PREMISE: the store hands them over in insertion order, so the assertion is about `try_pair`'s sort.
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
        // Control: oldest-first never drags in someone the window excludes (both windows ±100, gap 300).
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-low",
                profile_id: "low",
                rating: 1000,
                waited_ms: 1_000,
                mode: "bo1",
            },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-high",
                profile_id: "high",
                rating: 1300,
                waited_ms: 500,
                mode: "bo1",
            },
        )
        .await;

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert!(matches_table(&app).await.is_empty());
        assert_eq!(open_count(&app).await, 2);

        // …and once both windows have widened past the gap, the same two pair (§9.5; R640001 stops them
        // at MAX_FAIR_GAP, still past it).
        tokio::time::advance(Duration::from_millis(120_000)).await;
        // SPEC §11 R897000: the wait outlasts a presence window, and live clients poll through it,
        // so both are heard from before the sweep judges them.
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
        // PREMISE: the two would pair at once — same rating, same instant — so what follows is
        // the expiry, not the window.
        for (id, profile_id) in [("t-gone-1", "gone-1"), ("t-gone-2", "gone-2")] {
            seed_ticket(
                &app,
                SeedTicket {
                    id,
                    profile_id,
                    rating: 1000,
                    waited_ms: 0,
                    mode: "bo1",
                },
            )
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
    async fn r897000_a_ticket_that_keeps_being_touched_never_expires() {
        let app = test_app().await;
        for (id, profile_id) in [("t-kept-1", "kept-1"), ("t-kept-2", "kept-2")] {
            seed_ticket(
                &app,
                SeedTicket {
                    id,
                    profile_id,
                    rating: 1000,
                    waited_ms: 0,
                    mode: "bo1",
                },
            )
            .await;
        }
        // Three waits of half a window, heard from after each: never silent a full window.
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
            SeedTicket {
                id: "t-polling",
                profile_id: "polling",
                rating: 1000,
                waited_ms: 0,
                mode: "bo1",
            },
        )
        .await;
        tokio::time::advance(Duration::from_millis((QUEUE_TICKET_STALE_MS - 1_000) as u64)).await;
        // The queued client's own poll: a signed-in read with no queue body at all.
        let (status, _) = request(&app, "GET", "/api/auth/me", &token, None).await;
        assert_eq!(status, 200);
        // Silent ever since, but heard from a window ago: still open, and still alone.
        tokio::time::advance(Duration::from_millis(6_000)).await;

        let report = try_pair(&app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert_eq!(ticket(&app, "t-polling").await["status"], "open");
    }

    /// Sweeps after each `SERIES_POLL_SECONDS`, touching `heard` as a polling client would; yields the
    /// seconds waited when it paired the two tickets, within `RATING_WINDOW_FULL_AFTER_SECONDS`.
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

    /// The gap, and the seconds the widening window takes to reach it (R640001).
    const WINDOW_GAP: i64 = RATING_WINDOW_START + 3 * RATING_WINDOW_WIDEN_BY;
    const WINDOW_REACHES_GAP_AFTER_SECONDS: i64 =
        (WINDOW_GAP - RATING_WINDOW_START) / RATING_WINDOW_WIDEN_BY * RATING_WINDOW_WIDEN_EVERY_SECONDS;

    /// PREMISE of the test that waits it out: the wait is longer than the TTL.
    const _: () = assert!(WINDOW_REACHES_GAP_AFTER_SECONDS * 1_000 > QUEUE_TICKET_STALE_MS);

    async fn seed_far_apart(app: &App, ids: [(&str, &str, i64); 2]) {
        for (id, profile_id, rating) in ids {
            seed_ticket(
                app,
                SeedTicket {
                    id,
                    profile_id,
                    rating,
                    waited_ms: 0,
                    mode: "bo1",
                },
            )
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_two_heard_tickets_wait_out_the_rating_window_past_the_ttl() {
        let app = test_app().await;
        seed_far_apart(
            &app,
            [("t-near", "near", 1000), ("t-far", "far", 1000 + WINDOW_GAP)],
        )
        .await;

        let paired_after = sweep_every_poll(&app, &["near", "far"]).await;

        // The wait runs past `QUEUE_TICKET_STALE_MS` (below), and both are still there at its end.
        assert_eq!(paired_after, Some(WINDOW_REACHES_GAP_AFTER_SECONDS));
        assert_eq!(paired_profiles(&app).await.len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_a_silent_ticket_does_not_outwait_the_rating_window() {
        let app = test_app().await;
        seed_far_apart(
            &app,
            [("t-near", "near", 1000), ("t-far", "far", 1000 + WINDOW_GAP)],
        )
        .await;

        // `far` is an API-only client that enqueued and never asked for anything again.
        let paired_after = sweep_every_poll(&app, &["near"]).await;

        assert_eq!(paired_after, None);
        assert_eq!(ticket(&app, "t-far").await["status"], "cancelled");
        assert_eq!(ticket(&app, "t-near").await["status"], "open");
        assert!(matches_table(&app).await.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn r897000_the_sweep_forgets_a_profile_with_no_ticket_unheard_for_a_window() {
        let app = test_app().await;
        // No ticket at all: the sweep still tidies before its empty-queue return.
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
        // PREMISE: `enqueued_at` is now, so only the owner's entry, heard a window ago, makes it stale.
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-unheard",
                profile_id: "unheard",
                rating: 1000,
                waited_ms: 0,
                mode: "bo1",
            },
        )
        .await;
        app.queue_presence
            .touch("unheard", now_ms() - QUEUE_TICKET_STALE_MS - 1);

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

    /// A restarted server judges nothing until it has listened one window: a ticket enqueued long before it
    /// started, that it has never heard from, stays open through its first window, and the first sweep after
    /// the window cancels it.
    #[tokio::test(start_paused = true)]
    async fn r897000_a_restarted_server_cancels_no_ticket_before_it_has_listened_one_window() {
        let app = test_app().await;
        seed_ticket(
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

// SPEC §11 R5159000 — a ticket opened before a card patch ends at the next sweep

mod r5159000_a_ticket_from_before_a_patch_ends_at_the_next_sweep {
    use super::*;

    /// PREMISE of every test here: this server has not listened one window, so R897000's expiry judges
    /// nothing, and only the stamp can cancel.
    fn assert_inside_the_listening_window(app: &App) {
        assert!(!app.queue_presence.expiry_due(now_ms()));
    }

    /// One ticket stamped `OLDER_CATALOG` and one on the running catalog, the two of `mode` and one
    /// rating at the same instant, so each would pair with the other were it not for the stamp; the
    /// sweep that follows cancels the older, makes nothing and leaves the current open.
    async fn older_and_current_ticket_of(mode: &str) {
        let app = test_app().await;
        assert_inside_the_listening_window(&app);
        let seed = |id, profile_id| SeedTicket {
            id,
            profile_id,
            rating: 1000,
            waited_ms: 0,
            mode,
        };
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
        // The wait began before the deploy: its stamp is the earlier build's.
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
        let seed = |id, profile_id| SeedTicket {
            id,
            profile_id,
            rating: 1000,
            waited_ms: 0,
            mode: "bo1",
        };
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
            SeedTicket {
                id: "t-older",
                profile_id: "older",
                rating: 1000,
                waited_ms: 0,
                mode: "bo1",
            },
            OLDER_CATALOG,
        )
        .await;
        // A newer server has booted: this one's sweep runs until it is stopped, but the queue is the
        // newer one's, whose version it may not share.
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

        // §9.5's enqueue condition (active, not in a match) holds again, which is why R167 exists.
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

        // PREMISE: cancel the real thing first, so "cancelled: false" means "already gone".
        let ticket_id = enqueue(&app, &token, &deck_id).await.1["ticketId"]
            .as_str()
            .unwrap_or("")
            .to_string();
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

        let first_ticket = enqueue(&app, &one, &deck_one).await.1["ticketId"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let (_, paired) = enqueue(&app, &two, &deck_two).await;

        // PREMISE: the race R167 is about happened: the sweeper on enqueue paired them.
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
        // Control: `DELETE /api/queue` answers `cancelled: false` only for a ticket that is not there.
        let app = test_app().await;
        let token = pending_profile(&app, "pending").await;

        let (status, body) = cancel(&app, &token).await;

        assert_eq!(status, 403);
        assert_eq!(body["error"]["code"], "account_pending");
    }
}

// §9.4's gate on the queue (BUILD M6-T1)

/// BUILD M6-T1, §9.4: pending accounts cannot call queue endpoints (403); R167 governs leaving.
mod section_94s_gate_on_the_queue {
    use super::*;

    #[test]
    fn declares_both_queue_mutations_active_so_the_gate_is_on_the_route_and_not_in_a_handler() {
        let declared: Vec<(String, bool)> = ROUTES
            .iter()
            .filter(|route| route.1 == "/api/queue")
            .map(|route| (route.0.to_string(), matches!(route.2, AuthLevel::Active)))
            .collect();
        // `src/api/queue.rs` leaves the 403 to §9.4's gate, which holds only while these say `Active`.
        assert_eq!(
            declared,
            vec![("POST".to_string(), true), ("DELETE".to_string(), true)]
        );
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
        // Control: the deck is saved first in both calls, so only `status` differs.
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

// §9.4 / §9.5 / §9.8 — the deck is frozen into the ticket

/// §9.8, §9.4: a deck saved after enqueue does not reach the ticket. Each case has its control: the save
/// moved before enqueue, so deck B plays.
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

        // PREMISE: the two decks share no card, so a match on the new deck could not look the same.
        assert!(!frozen.is_empty());
        assert!(frozen.iter().all(|card_id| !substitute.contains(card_id)));

        let (_, queued) = enqueue_with(&app, &swapper, json!({ "mode": "bo1", "deckId": deck_id })).await;
        let ticket_id = queued["ticketId"].as_str().unwrap_or("").to_string();
        assert_eq!(queued["status"], "open");
        assert_eq!(ticket(&app, &ticket_id).await["deck"], json!(frozen));

        assert_eq!(save(&app, &swapper, &deck_id, &substitute, None).await, 200);
        // PREMISE: the save landed; a rejected save would make every assertion below pass vacuously.
        let saved = q!(app, decks_get(&deck_id))
            .map(|deck| to_json(&deck))
            .unwrap_or(Value::Null);
        assert_eq!(saved["cards"], json!(substitute));
        assert_eq!(ticket(&app, &ticket_id).await["deck"], json!(frozen));

        let (_, paired) = enqueue_with(&app, &rival, json!({ "mode": "bo1", "deckId": rival_deck })).await;
        assert_eq!(paired["status"], "matched");
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();

        // §9.4, §9.5: the match runs the deck the ticket froze, not the one the player is holding now.
        assert_eq!(seat_deck(&app, &match_id, "swapper").await, json!(frozen));
        let row = q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .unwrap_or(Value::Null);
        assert!(
            !row["decks"]
                .to_string()
                .contains(&format!("\"{}\"", substitute[0]))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_control_the_same_swap_made_before_the_enqueue_is_the_deck_the_match_uses() {
        // Control: the save moves before enqueue, so the match uses deck B; else the test above could pass
        // on a queue that ignored saved decks.
        let app = test_app().await;
        let swapper = active_profile(&app, "early", 1000.0).await;
        let rival = active_profile(&app, "late", 1000.0).await;
        let [first, rival_cards, substitute] = decks_from();
        let deck_id = next_uuid();
        assert_eq!(save(&app, &swapper, &deck_id, &first, None).await, 200);
        let rival_deck = save_deck_for(&app, "late", &rival_cards, "late's deck").await;

        assert_eq!(save(&app, &swapper, &deck_id, &substitute, None).await, 200);

        let (_, queued) = enqueue_with(&app, &swapper, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(
            ticket(&app, queued["ticketId"].as_str().unwrap_or("")).await["deck"],
            json!(substitute)
        );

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

        // The legacy `{ deckIndex }` body, with no mode, is gone; it queues nothing (SURFACE §11.3).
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
        assert_eq!(
            matches_table(&app).await.first().map(|row| row["id"].clone()),
            Some(json!(match_id))
        );
        // R604: a match the queue paired is ranked.
        let row = q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .unwrap_or(Value::Null);
        assert_eq!(row["ranked"], true);
        // R376: the mode its game record is filed under is read off the tickets it was paired from.
        assert_eq!(to_json(&q!(app, matches_mode_of(&match_id))), json!("bo1"));

        assert_eq!(seat_deck(&app, &match_id, "modern").await, json!(one));
        assert_eq!(seat_deck(&app, &match_id, "legacy").await, json!(two));
        for id in ["modern", "legacy"] {
            assert_eq!(in_match_of(&app, id).await, json!(match_id));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r257_never_pairs_tickets_of_different_modes_however_long_they_have_waited() {
        // Same rating, long waits: every window admits every ticket, so only the mode can stop a pairing.
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-bo1",
                profile_id: "one",
                rating: 1000,
                waited_ms: 90_000,
                mode: "bo1",
            },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-bo3",
                profile_id: "three",
                rating: 1000,
                waited_ms: 80_000,
                mode: "bo3",
            },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-rnd",
                profile_id: "random",
                rating: 1000,
                waited_ms: 70_000,
                mode: "random",
            },
        )
        .await;

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert!(matches_table(&app).await.is_empty());
        assert!(series_table(&app).await.is_empty());
        assert_eq!(open_count(&app).await, 3);

        // Control: a second All Random ticket pairs with the first, though the Best-of-1 and Best-of-3
        // tickets are older.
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

        let (_, first) = enqueue_with(
            &app,
            &older,
            json!({ "mode": "bo3", "trioId": older_trio, "seed": "series-seed" }),
        )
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
        assert_eq!(
            names,
            vec![json!("older one"), json!("older two"), json!("older three")]
        );

        tokio::time::advance(Duration::from_millis(1_000)).await;
        let (_, second) =
            enqueue_with(&app, &younger, json!({ "mode": "bo3", "trioId": younger_trio })).await;

        let series = series_table(&app).await;
        let series = series.first().cloned().expect("a series");
        assert_eq!(second["status"], "matched");
        assert_eq!(second["mode"], "bo3");
        assert_eq!(second["matchId"], Value::Null);
        assert_eq!(second["seriesId"], series["id"]);
        // R604: a series the queue paired is ranked.
        assert_eq!(series["ranked"], true);
        let sides: Vec<Value> = series["sides"]
            .as_array()
            .map(|sides| sides.iter().map(|side| side["profileId"].clone()).collect())
            .unwrap_or_default();
        // R1989000: sides index 0 is the coin winner on the seed base, not the older ticket;
        // each side carries its own profile's trio.
        let older_is_p1 = seat_coin_p1_first("series-seed");
        let (first, second) = if older_is_p1 {
            ("older", "younger")
        } else {
            ("younger", "older")
        };
        assert_eq!(sides, vec![json!(first), json!(second)]);
        if older_is_p1 {
            assert_eq!(series["sides"][0]["trio"], frozen["trio"]);
            assert_eq!(series["sides"][1]["trio"]["name"], "younger's trio");
        } else {
            assert_eq!(series["sides"][0]["trio"]["name"], "younger's trio");
            assert_eq!(series["sides"][1]["trio"], frozen["trio"]);
        }
        // R263: game 1's match id is the one the claim reserved on both tickets.
        assert_eq!(
            series["nextMatchId"],
            ticket(&app, &first_ticket).await["matchId"]
        );
        // R143: the seed the older ticket brought is the series' seed base.
        assert_eq!(series["seedBase"], "series-seed");
        assert_eq!(e2e_seed_count(), 0);
        assert!(
            to_json(&q!(app, matches_live()))
                .as_array()
                .is_some_and(Vec::is_empty)
        );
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
        assert_eq!(
            rating_window(step),
            (RATING_WINDOW_START + RATING_WINDOW_WIDEN_BY) as f64
        );
        assert!(rating_window(full - step) < MAX_FAIR_GAP as f64);
        assert_eq!(rating_window(full), MAX_FAIR_GAP as f64);
        assert_eq!(rating_window(86_400.0), MAX_FAIR_GAP as f64);
    }

    #[tokio::test(start_paused = true)]
    async fn r640001_never_pairs_two_people_further_apart_than_max_fair_gap_however_long_they_wait() {
        const HOUR_MS: i64 = 3_600_000;
        let app = test_app().await;
        let t = |id, profile_id, rating, waited_ms| SeedTicket {
            id,
            profile_id,
            rating,
            waited_ms,
            mode: "bo1",
        };
        seed_ticket(&app, t("t-low", "low", 1000, HOUR_MS + 1_000)).await;
        seed_ticket(&app, t("t-far", "far", 1000 + MAX_FAIR_GAP + 1, HOUR_MS)).await;
        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert!(matches_table(&app).await.is_empty());

        // Control: one exactly MAX_FAIR_GAP away whose window has reached it pairs with the oldest.
        seed_ticket(
            &app,
            t(
                "t-edge",
                "edge",
                1000 + MAX_FAIR_GAP,
                RATING_WINDOW_FULL_AFTER_SECONDS * 1000,
            ),
        )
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

    /// Two tickets of `mode` that waited `waits_ms`, claimed together now, as a sweep claims a pair.
    async fn claimed_pair(app: &App, ids: [&str; 2], mode: &str, waits_ms: [i64; 2]) {
        for (id, waited_ms) in ids.into_iter().zip(waits_ms) {
            seed_ticket(
                app,
                SeedTicket {
                    id,
                    profile_id: id,
                    rating: 1000,
                    waited_ms,
                    mode,
                },
            )
            .await;
        }
        let match_id = format!("match-{}", ids[0]);
        assert!(q!(app, tickets_claim_pair(ids[0], ids[1], &match_id, now_ms())));
    }

    /// A game between `players` that ended now.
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
        // The upper quartile, not the longest: three waits in four are under it.
        assert_eq!(
            expected_wait_seconds(&[1_000, 2_000, 3_000, 4_000, 5_000, 6_000, 7_000, 300_000]),
            Some(10)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r640002_reports_each_mode_s_expected_wait_and_the_last_hour_s_games_and_nothing_else() {
        let app = test_app().await;
        let token = active_profile(&app, "watcher", 1000.0).await;
        // Just over the window ago: an All Random pair claimed and a game ended. Counted, the pair would
        // give All Random six waits, enough for an expected wait, and the games would be four.
        claimed_pair(&app, ["t-old-1", "t-old-2"], "random", [1_000, 2_000]).await;
        ended(&app, "m-old", ["t-old-1", "t-old-2"]).await;
        tokio::time::advance(Duration::from_secs(QUEUE_READOUT_WINDOW_SECONDS as u64 + 1)).await;

        // In the window: six Best-of-1 waits claimed in pairs, and two All Random pairs.
        claimed_pair(&app, ["t-1", "t-2"], "bo1", [4_000, 8_000]).await;
        claimed_pair(&app, ["t-3", "t-4"], "bo1", [12_000, 16_000]).await;
        claimed_pair(&app, ["t-5", "t-6"], "bo1", [21_000, 26_000]).await;
        claimed_pair(&app, ["t-r1", "t-r2"], "random", [5_000, 5_000]).await;
        claimed_pair(&app, ["t-r3", "t-r4"], "random", [5_000, 5_000]).await;
        // A ticket still open and one canceled have waited for nothing.
        for id in ["t-open", "t-gone"] {
            seed_ticket(
                &app,
                SeedTicket {
                    id,
                    profile_id: id,
                    rating: 1000,
                    waited_ms: 5_000,
                    mode: "random",
                },
            )
            .await;
        }
        q!(app, tickets_cancel("t-gone", now_ms()));
        // Three games, one of them against a ladder bot.
        fake_lock(&app)
            .await
            .seed_profile(json!({ "id": "a-bot", "kind": "bot" }));
        ended(&app, "m-1", ["t-1", "t-2"]).await;
        ended(&app, "m-2", ["t-3", "t-4"]).await;
        ended(&app, "m-3", ["t-5", "a-bot"]).await;

        let (status, body) = request(&app, "GET", "/api/queue/population", &token, None).await;

        assert_eq!(status, 200);
        // Best of 1's upper quartile is the 21 s wait, so under 30 s; All Random's four waits are too
        // few; Conquest has none.
        assert_eq!(
            body,
            json!({
                "gamesLastHour": 3,
                "expectedWaitSeconds": { "bo1": 30, "bo3": null, "random": null },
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
            let n = |name: &str| seen.iter().filter(|method| *method == name).count();
            (n("tickets.recentWaits"), n("results.countSince"))
        };
        let empty = json!({
            "gamesLastHour": 0,
            "expectedWaitSeconds": { "bo1": null, "bo3": null, "random": null },
        });

        let (status, first) = request(&app, "GET", "/api/queue/population", &token, None).await;
        assert_eq!(status, 200);
        assert_eq!(first, empty);
        assert_eq!(reads(), (1, 1));

        // A game ends, but the next readout inside the TTL answers what was kept, reading nothing.
        claimed_pair(&app, ["t-1", "t-2"], "bo1", [4_000, 8_000]).await;
        ended(&app, "m-1", ["t-1", "t-2"]).await;
        tokio::time::advance(
            Duration::from_secs(QUEUE_READOUT_CACHE_TTL_SECONDS as u64) - Duration::from_millis(1),
        )
        .await;
        let (status, kept) = request(&app, "GET", "/api/queue/population", &token, None).await;
        assert_eq!(status, 200);
        assert_eq!(kept, empty);
        assert_eq!(reads(), (1, 1));

        // Once the TTL has run, the next readout counts again and sees the game.
        tokio::time::advance(Duration::from_millis(1)).await;
        let (status, recounted) = request(&app, "GET", "/api/queue/population", &token, None).await;
        assert_eq!(status, 200);
        assert_eq!(
            recounted,
            json!({
                "gamesLastHour": 1,
                "expectedWaitSeconds": { "bo1": null, "bo3": null, "random": null },
            })
        );
        assert_eq!(reads(), (2, 2));
    }

    #[tokio::test(start_paused = true)]
    async fn r640002_enqueue_answers_its_ticket_and_no_queue_count() {
        let app = test_app().await;
        let token = active_profile(&app, "lone", 1000.0).await;
        let [one, ..] = decks_from();
        let deck_id = save_deck_for(&app, "lone", &one, "lone's deck").await;
        let (status, body) = enqueue(&app, &token, &deck_id).await;
        assert_eq!(status, 200, "{body}");
        let mut keys: Vec<&str> = body
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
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
        // PREMISE: neither player has saved anything; a Best-of-1 enqueue would be refused (R165).
        for id in ["rng-one", "rng-two"] {
            assert!(
                to_json(&q!(app, decks_list(id)))
                    .as_array()
                    .is_some_and(Vec::is_empty)
            );
        }

        let (_, first) = enqueue_with(&app, &one, json!({ "mode": "random" })).await;
        assert_eq!(first["status"], "open");
        assert_eq!(first["mode"], "random");
        assert_eq!(
            ticket(&app, first["ticketId"].as_str().unwrap_or("")).await["deck"],
            json!([])
        );
        // R1989000's coin seats the older ticket (R166), so the first enqueue is aged 1 ms (ids are random).
        tokio::time::advance(Duration::from_millis(1)).await;

        let (_, second) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(second["status"], "matched");
        assert_eq!(second["mode"], "random");
        assert_eq!(second["seriesId"], Value::Null);

        let match_id = second["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .expect("the match row");
        // R604: a match the queue paired is ranked — All Random included.
        assert_eq!(row["ranked"], true);
        assert_eq!(to_json(&q!(app, matches_mode_of(&match_id))), json!("random"));
        let seed = row["seed"].as_str().expect("a seed").to_string();
        let p1_deck = json!(deal_random_deck(&format!("{seed}:p1-deck"), None));
        let p2_deck = json!(deal_random_deck(&format!("{seed}:p2-deck"), None));
        // R1989000: the coin on the match seed seats the older ticket; each seat's deal leans on
        // its own ticket's pick.
        let one_is_p1 = seat_coin_p1_first(&seed);
        let (one_deck, two_deck) = if one_is_p1 {
            (p1_deck.clone(), p2_deck.clone())
        } else {
            (p2_deck.clone(), p1_deck.clone())
        };
        assert_eq!(seat_deck(&app, &match_id, "rng-one").await, one_deck);
        assert_eq!(seat_deck(&app, &match_id, "rng-two").await, two_deck);
        assert_ne!(p1_deck, p2_deck);
        // Frozen into the match row, so `(seed, decks, log)` replays it.
        assert_eq!(row["decks"], json!([p1_deck, p2_deck]));
    }

    #[tokio::test(start_paused = true)]
    async fn r258_deals_from_the_seed_an_end_to_end_enqueue_supplied_r143_so_a_spec_can_pin_the_decks() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let one = active_profile(&app, "pin-one", 1000.0).await;
        let two = active_profile(&app, "pin-two", 1000.0).await;

        enqueue_with(&app, &one, json!({ "mode": "random", "seed": "spec-seed" })).await;
        // R1989000's coin seats the older ticket (R166), so the first enqueue is aged 1 ms (ids are random).
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();

        let row = q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .expect("the match row");
        assert_eq!(row["seed"], "spec-seed");
        // R1989000: the older ticket's seat is the coin's on the pinned seed.
        let one_is_p1 = seat_coin_p1_first("spec-seed");
        let (one_stream, two_stream) = if one_is_p1 {
            ("spec-seed:p1-deck", "spec-seed:p2-deck")
        } else {
            ("spec-seed:p2-deck", "spec-seed:p1-deck")
        };
        assert_eq!(
            seat_deck(&app, &match_id, "pin-one").await,
            json!(deal_random_deck(one_stream, None))
        );
        assert_eq!(
            seat_deck(&app, &match_id, "pin-two").await,
            json!(deal_random_deck(two_stream, None))
        );
    }
}

// R1372 — All Random's "More cards from the newest set", per seat

mod r1372_more_cards_from_the_newest_set {
    use super::*;

    /// How many of a dealt deck's cards are of the newest set that ships (R1371).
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
        // The ask waits in the ticket, as a Best-of-1 deck would (migration 0036's column, R924000:
        // an older client's `leanNewest: true` is the pick "newest").
        assert_eq!(
            ticket(&app, first["ticketId"].as_str().unwrap_or("")).await["leanSet"],
            "newest"
        );
        // R1989000's coin seats the older ticket (R166), as in R258's test above.
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, second) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(
            second["status"], "matched",
            "a ticket that leans pairs with one that does not"
        );

        let match_id = second["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .expect("the match row");
        let seed = row["seed"].as_str().expect("a seed").to_string();
        // R1989000: the coin seats the older ticket; each seat's deal leans on its own ticket's
        // pick, the asking seat on the newest set and the other on nothing.
        let one_is_p1 = seat_coin_p1_first(&seed);
        let (one_stream, two_stream) = if one_is_p1 {
            ("p1-deck", "p2-deck")
        } else {
            ("p2-deck", "p1-deck")
        };
        let leaned = json!(deal_random_deck(
            &format!("{seed}:{one_stream}"),
            Some(newest_shipped_set())
        ));
        let plain = json!(deal_random_deck(&format!("{seed}:{two_stream}"), None));
        assert_eq!(seat_deck(&app, &match_id, "lean-one").await, leaned);
        assert_eq!(seat_deck(&app, &match_id, "lean-two").await, plain);
        // Frozen into the match row like any dealt deck, so `(seed, decks, log)` replays it (R258).
        let (p1_deck, p2_deck) = if one_is_p1 {
            (leaned.clone(), plain.clone())
        } else {
            (plain.clone(), leaned.clone())
        };
        assert_eq!(row["decks"], json!([p1_deck, p2_deck]));
        // R1370: at least half of the asking seat's deck is of the newest set.
        let floor =
            (f64::from(jackioh_engine::config::DECK_SIZE) * jackioh_ai::AI_DECK.lean_min_share).ceil();
        assert!(newest_in(&leaned) as f64 >= floor, "{leaned}");
        assert_ne!(
            leaned,
            json!(deal_random_deck(&format!("{seed}:{one_stream}"), None))
        );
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
        assert_eq!(
            ticket(&app, queued["ticketId"].as_str().unwrap_or("")).await["leanSet"],
            Value::Null
        );
    }

    /// How many of a dealt deck's cards are of `set`.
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
        assert_eq!(
            ticket(&app, first["ticketId"].as_str().unwrap_or("")).await["leanSet"],
            "Classic"
        );
        tokio::time::advance(Duration::from_millis(1)).await;
        // A ticket that leans on another set pairs with it all the same.
        let (_, second) = enqueue_with(&app, &two, json!({ "mode": "random", "leanSet": "newest" })).await;
        assert_eq!(second["status"], "matched", "{second}");

        let match_id = second["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .expect("the match row");
        let seed = row["seed"].as_str().expect("a seed").to_string();
        // R1989000: the coin seats the older ticket; each seat's deal leans on its own ticket's set.
        let one_is_p1 = seat_coin_p1_first(&seed);
        let (one_stream, two_stream) = if one_is_p1 {
            ("p1-deck", "p2-deck")
        } else {
            ("p2-deck", "p1-deck")
        };
        let classic = json!(deal_random_deck(
            &format!("{seed}:{one_stream}"),
            Some(SetName::Classic)
        ));
        let newest = json!(deal_random_deck(
            &format!("{seed}:{two_stream}"),
            Some(newest_shipped_set())
        ));
        assert_eq!(seat_deck(&app, &match_id, "pick-one").await, classic);
        assert_eq!(seat_deck(&app, &match_id, "pick-two").await, newest);
        // R1370's floor holds for any set the player picks, not only the newest.
        let floor =
            (f64::from(jackioh_engine::config::DECK_SIZE) * jackioh_ai::AI_DECK.lean_min_share).ceil();
        assert!(of_set(&classic, SetName::Classic) as f64 >= floor, "{classic}");
        assert!(of_set(&newest, newest_shipped_set()) as f64 >= floor, "{newest}");
    }

    #[tokio::test(start_paused = true)]
    async fn r924000_a_lean_on_a_set_that_does_not_ship_or_on_nothing_known_is_refused() {
        let app = test_app().await;
        let one = active_profile(&app, "pick-bad", 1000.0).await;
        for lean in [
            json!("Boss"),
            json!("Classic+ "),
            json!("classic"),
            json!(true),
            json!(3),
        ] {
            let (status, refused) =
                enqueue_with(&app, &one, json!({ "mode": "random", "leanSet": lean })).await;
            assert_eq!(status, 400, "{lean}: {refused}");
        }
        assert!(tickets_table(&app).await.is_empty());
        // `leanSet` is read before an older client's `leanNewest`, so a body with both leans on the pick.
        let (status, queued) = enqueue_with(
            &app,
            &one,
            json!({ "mode": "random", "leanSet": "Core", "leanNewest": true }),
        )
        .await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(
            ticket(&app, queued["ticketId"].as_str().unwrap_or("")).await["leanSet"],
            "Core"
        );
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
        // The registry writes the match row only once the game has begun; refusing that write is a
        // start that fails after the claim.
        let calls = record_calls(&mut *fake_lock(&app).await, |_, method| {
            method == "matches.create"
        });

        // The claim won, the in-match transaction committed, and then the start failed — the pair
        // is lost either way; what must NOT be lost is the players.
        assert_eq!(
            enqueue_with(&app, &two, json!({ "mode": "bo1", "deckId": deck_b }))
                .await
                .0,
            500
        );
        assert!(
            calls
                .lock()
                .expect("calls")
                .iter()
                .any(|method| method == "matches.discardOpen")
        );
        for id in ["starter-a", "starter-b"] {
            assert_eq!(in_match_of(&app, id).await, Value::Null);
        }

        // Free means free: the claimed ticket is never open, so a fresh enqueue is not blocked.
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
        // The start fails at `matches.create`, and the cleanup's conditional clears (R890000) fail too:
        // both `profiles.setInMatch` and `profiles.clearInMatch` are refused.
        record_calls(&mut *fake_lock(&app).await, |seen, method| {
            method == "matches.create"
                || ((method == "profiles.setInMatch" || method == "profiles.clearInMatch")
                    && seen.iter().any(|previous| previous == "matches.create"))
        });

        assert_eq!(
            enqueue_with(&app, &two, json!({ "mode": "bo1", "deckId": deck_b }))
                .await
                .0,
            500
        );
        fake_lock(&app).await.on_call = None;

        let stranded_a = in_match_of(&app, "stranded-a").await;
        let stranded_b = in_match_of(&app, "stranded-b").await;
        assert!(stranded_a.is_string());
        assert_eq!(stranded_a, stranded_b);

        assert_eq!(
            enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": deck_a }))
                .await
                .0,
            409
        );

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
        // The claim won, `series.create` landed, then the start failed: without the rollback the 'picking'
        // row would hold both players out of the queue (R264) until the pick deadline (R333).
        let calls = record_calls(&mut *fake_lock(&app).await, |seen, _method| {
            seen.last().is_some_and(|previous| previous == "series.create")
        });

        assert_eq!(
            enqueue_with(&app, &two, json!({ "mode": "bo3", "trioId": trio_b }))
                .await
                .0,
            500
        );
        let seen = calls.lock().expect("calls").clone();
        assert!(
            seen.iter().any(|method| method == "series.create"),
            "calls: {seen:?}"
        );
        assert!(
            seen.iter().any(|method| method == "matches.discardOpen"),
            "calls: {seen:?}"
        );
        // The transaction's half: nothing of the series remains, and no in-match flag was ever set.
        fake_lock(&app).await.on_call = None;
        assert!(series_table(&app).await.is_empty());
        for id in ["series-a", "series-b"] {
            assert_eq!(in_match_of(&app, id).await, Value::Null);
        }

        // Free means free: the same player can queue straight back up.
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

    /// How long a test waits on a step that comes at once when the code is right.
    const STUCK: Duration = Duration::from_secs(20);

    /// An enqueue of `token` whose request is cut off while its sweep's first store call after both
    /// in-match flags have committed is held, which fails when `fail` once the hold lets go. Answers once
    /// the sweep has ended on its own.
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
                release_rx
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .recv_timeout(STUCK)
                    .ok();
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
        // The request is cut off, as a client's timeout or a proxy closing the connection does.
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the sweep waits on the test");
        tokio::time::timeout(STUCK, all_started(app))
            .await
            .expect("the sweep ran to its end");
        fake_lock(app).await.on_call = None;
    }

    /// Two active profiles with a saved deck each: `(tokens, deck ids)`.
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

        // No reaper and no clock: the sweep's own cleanup put everything back.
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
            // Their own tickets pair with each other, so cancel before the next enqueue pairs them.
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
                SeedTicket {
                    id,
                    profile_id: profile,
                    rating: 1000,
                    waited_ms: 5_000,
                    mode: "bo1",
                },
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

// One pair's failed start does not end the sweep or fail another player's enqueue

mod a_failed_start_does_not_end_the_sweep {
    use super::*;

    /// Unit conversion, not configuration: the fallback time speaks seconds.
    const MS_PER_SECOND: i64 = 1000;

    /// Past the longest fallback time any ticket draws, so a lone ticket is always due its bot.
    fn past_any_fallback() -> i64 {
        (BOT_FALLBACK_MAX_SECONDS + 1) * MS_PER_SECOND
    }

    #[tokio::test(start_paused = true)]
    async fn older_bo1_pair_fails_younger_random_pair_still_starts() {
        let app = test_app().await;
        let t = |id, profile_id, rating, waited_ms, mode| SeedTicket {
            id,
            profile_id,
            rating,
            waited_ms,
            mode,
        };
        seed_ticket(&app, t("t-bo1-a", "bo1-a", 1000, 3_000, "bo1")).await;
        seed_ticket(&app, t("t-bo1-b", "bo1-b", 1000, 2_000, "bo1")).await;
        seed_ticket(&app, t("t-rnd-c", "rnd-c", 1000, 1_000, "random")).await;
        seed_ticket(&app, t("t-rnd-d", "rnd-d", 1000, 0, "random")).await;

        // The registry writes the match row only once the game has begun; refusing that write
        // once is a start that fails for the first pair only.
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
            SeedTicket {
                id: "t-a",
                profile_id: "pair-a",
                rating: 1000,
                waited_ms: 1_000,
                mode: "bo1",
            },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-b",
                profile_id: "pair-b",
                rating: 1000,
                waited_ms: 900,
                mode: "bo1",
            },
        )
        .await;
        // Every `matches.create` fails: the seeded pair's start fails during the third player's
        // own enqueue sweep.
        let _calls = record_calls(&mut *fake_lock(&app).await, |_, method| {
            method == "matches.create"
        });

        // Rated far from the failing pair, so no window of this sweep admits it as an opponent.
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
        // One ladder bot, rated with the people, on all day, dealt for this catalog.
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

        // Two people who pair (and fail) first, plus one lone ticket past its fallback time that
        // no person can pair with once the pair is taken.
        let past = past_any_fallback();
        let t = |id, profile_id, waited_ms| SeedTicket {
            id,
            profile_id,
            rating: 1000,
            waited_ms,
            mode: "bo1",
        };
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
}

// R642 — the portrait on the ticket and the seat

/// R642, the queue half: a Best-of-1 ticket freezes its deck's portrait (§9.4, §9.8), All Random deals
/// each seat's from the match seed (R258), and the match row keeps them seat-ordered.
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
        // R1827000: a deck's save names only a portrait its account owns.
        own_portraits(&app, "swapper", &[PortraitId::Gary, PortraitId::Timmy]).await;
        own_portraits(&app, "rival", &[PortraitId::Shredder]).await;
        assert_eq!(save(&app, &swapper, &deck_id, &mine, Some("gary")).await, 200);
        assert_eq!(
            save(&app, &rival, &rival_deck_id, &theirs, Some("shredder")).await,
            200
        );

        // Queue with the deck: its portrait freezes into the ticket here.
        let (_, queued) = enqueue_with(&app, &swapper, json!({ "mode": "bo1", "deckId": deck_id })).await;
        let ticket_id = queued["ticketId"].as_str().unwrap_or("").to_string();
        assert_eq!(queued["status"], "open");
        assert_eq!(ticket(&app, &ticket_id).await["portrait"], "gary");

        // The re-save, while the ticket is still open, lands; the ticket does not move.
        assert_eq!(save(&app, &swapper, &deck_id, &mine, Some("timmy")).await, 200);
        // PREMISE: the new portrait is what the deck holds now, so there is something to leak.
        let deck = q!(app, decks_get(&deck_id))
            .map(|deck| to_json(&deck))
            .unwrap_or(Value::Null);
        assert_eq!(deck["portrait"], "timmy");
        assert_eq!(ticket(&app, &ticket_id).await["portrait"], "gary");
        // The first enqueue pairs first (R166: oldest first, ties on the ticket id; the server's ids
        // are random, so a millisecond of the paused clock makes it older). The seats are R1989000's
        // coin on the match seed.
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
        // `save_deck_for` writes `portrait: null`: R641's default.
        let [first, second, _] = decks_from();
        let a = save_deck_for(&app, "plain-one", &first, "plain-one's deck").await;
        let b = save_deck_for(&app, "plain-two", &second, "plain-two's deck").await;

        enqueue_with(&app, &one, json!({ "mode": "bo1", "deckId": a })).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "bo1", "deckId": b })).await;
        assert_eq!(paired["status"], "matched");

        let portraits: Vec<Value> = tickets_table(&app)
            .await
            .iter()
            .map(|row| nullable(row, "portrait"))
            .collect();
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
        // R1989000's coin seats the older ticket (R166), so the first enqueue is aged 1 ms (ids are random).
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(paired["status"], "matched");

        // An All Random ticket freezes no deck and no portrait: both are the match's to deal.
        let portraits: Vec<Value> = tickets_table(&app)
            .await
            .iter()
            .map(|row| nullable(row, "portrait"))
            .collect();
        assert_eq!(portraits, vec![Value::Null, Value::Null]);

        let row = matches_table(&app).await.last().cloned().expect("the match row");
        // PREMISE: the seed really is the one the enqueue supplied (R143); R1989000's coin on it
        // seats the older ticket.
        assert_eq!(row["seed"], "portrait-seed");
        let one_is_p1 = seat_coin_p1_first("portrait-seed");
        let (first, second) = if one_is_p1 {
            ("rng-p1", "rng-p2")
        } else {
            ("rng-p2", "rng-p1")
        };
        assert_eq!(row["players"], json!([first, second]));
        // Each seat's pick is `pick_portrait_from_seed` on its seat-keyed suffix, as the decks are dealt.
        let expected = json!([
            pick_portrait_from_seed("portrait-seed:portrait:p1"),
            pick_portrait_from_seed("portrait-seed:portrait:p2"),
        ]);
        assert_eq!(row["portraits"], expected);
    }
}

// R1834002 — the loadout the ticket freezes and the match keeps

/// R1834002, the queue half: a Best-of-1 ticket freezes its deck's slots with the deck (as R642 does its
/// portrait), and the match row keeps each seat's loadout resolved as the match begins: the deck's pick,
/// else the account's, else the default, plus the card picks of the cards its deck dealt. An All Random
/// seat has no deck slots, so it wears the account's.
mod r1834002_the_loadout_the_ticket_freezes {
    use super::*;
    use jackioh_server::cosmetics::{full_art_of, registry};
    use jackioh_server::economy::store::CardPicks;

    /// Writes the `cosmetics` settings group through `PUT /api/settings`.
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

    /// Saves a deck with its slots through `PUT /api/decks/:id`.
    async fn save_with_slots(app: &Arc<App>, token: &str, deck_id: &str, cards: &[String], slots: Value) {
        let mut body = json!({ "name": "The deck", "cards": cards, "catalogVersion": app.catalog.version });
        if let (Some(body), Some(slots)) = (body.as_object_mut(), slots.as_object()) {
            body.extend(slots.clone());
        }
        let (status, answer) = request(app, "PUT", &format!("/api/decks/{deck_id}"), token, Some(body)).await;
        assert_eq!(status, 200, "{answer}");
    }

    /// Picks for one card through `PUT /api/card-picks`.
    async fn pick(app: &Arc<App>, token: &str, body: Value) {
        let (status, answer) = request(app, "PUT", "/api/card-picks", token, Some(body)).await;
        assert_eq!(status, 200, "{answer}");
    }

    /// Every kind's default, as a seat that froze nothing wears.
    fn defaults() -> Value {
        json!({
            "table": "table-tavern",
            "field": "field-none",
            "cardBack": "card-back-standard",
            "foil": "foil-none",
            "finish": "finish-plain",
            "border": "border-standard",
            // R3335000: the four Starship kinds, each its default.
            "starshipHull": "starship-hull-standard",
            "starshipLivery": "starship-livery-standard",
            "starshipTrail": "starship-trail-standard",
            "starshipPieceSkin": "starship-piece-skin-standard",
        })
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
        let full_art = full_art_of(registry(), &full_art_card)
            .map(|c| c.id.clone())
            .unwrap_or_default();
        let plain_card = mine
            .iter()
            .find(|card| full_art_of(registry(), card).is_none())
            .cloned()
            .expect("a deck card with no full art");
        let deck_id = next_uuid();
        let rival_deck_id = next_uuid();

        // Deck and account cosmetic slot overrides; unpicked cards wear default (R1953001).
        save_with_slots(
            &app,
            &swapper,
            &deck_id,
            &mine,
            json!({ "tableCosmetic": "table-felt", "cardBackCosmetic": "card-back-lacquer" }),
        )
        .await;
        wear(
            &app,
            &swapper,
            json!({ "table": "table-wood", "field": "field-rain", "foil": "foil-rainbow" }),
        )
        .await;
        // A card of the deck picks a border (one outside it too, which never freezes); the full art the
        // account owns prints by the account's Full-art switch, on by default.
        pick(
            &app,
            &swapper,
            json!({ "cardId": plain_card, "border": "border-bone" }),
        )
        .await;
        pick(
            &app,
            &swapper,
            json!({ "cardId": theirs[0], "border": "border-bone" }),
        )
        .await;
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
        // The rival's store holds what no write check would take now: an id from a newer client and
        // a full art it does not own. Both freeze as nothing of its own.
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
        save_with_slots(
            &app,
            &swapper,
            &deck_id,
            &mine,
            json!({ "tableCosmetic": "table-neon-grid" }),
        )
        .await;
        assert_eq!(
            ticket(&app, &ticket_id).await["deckSlots"],
            json!({ "table": "table-felt", "cardBack": "card-back-lacquer" })
        );
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &rival, json!({ "mode": "bo1", "deckId": rival_deck_id })).await;
        assert_eq!(paired["status"], "matched");

        let row = matches_table(&app).await.last().cloned().expect("the match row");
        // R1989000: the coin on the match seed seats the pair; each seat's loadout travels with its
        // profile.
        let seed = row["seed"].as_str().unwrap_or_default().to_string();
        let dresser_is_p1 = seat_coin_p1_first(&seed);
        let (first, second) = if dresser_is_p1 {
            ("dresser", "plain")
        } else {
            ("plain", "dresser")
        };
        assert_eq!(row["players"], json!([first, second]));
        // R3015005: the setting's full art frozen as the level it prints, Full art's first.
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
                // R3335000: the four Starship kinds, each its default.
                "starshipHull": "starship-hull-standard",
                "starshipLivery": "starship-livery-standard",
                "starshipTrail": "starship-trail-standard",
                "starshipPieceSkin": "starship-piece-skin-standard",
            },
            "cards": cards,
        });
        let plain_loadout = json!({ "seat": defaults(), "cards": [] });
        let (first_loadout, second_loadout) = if dresser_is_p1 {
            (dresser_loadout, plain_loadout)
        } else {
            (plain_loadout, dresser_loadout)
        };
        assert_eq!(row["loadouts"], json!([first_loadout, second_loadout]));
    }

    #[tokio::test(start_paused = true)]
    async fn r1834002_all_random_wears_the_accounts_picks() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let one = active_profile(&app, "random-dresser", 1000.0).await;
        let two = active_profile(&app, "random-plain", 1000.0).await;
        wear(
            &app,
            &one,
            json!({ "table": "table-wood", "cardBack": "card-back-starfield" }),
        )
        .await;
        // A border on every playable card: only the cards dealt to the seat freeze.
        let picks: Vec<Value> = pool()
            .iter()
            .map(|card| json!({ "cardId": card, "border": "border-wood" }))
            .collect();
        let (status, body) = request(
            &app,
            "POST",
            "/api/card-picks/upload",
            &one,
            Some(json!({ "cards": picks })),
        )
        .await;
        assert_eq!(status, 200, "{body}");

        enqueue_with(&app, &one, json!({ "mode": "random", "seed": "loadout-seed" })).await;
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, paired) = enqueue_with(&app, &two, json!({ "mode": "random" })).await;
        assert_eq!(paired["status"], "matched");
        // An All Random ticket freezes no slots: there is no deck to carry them.
        for row in tickets_table(&app).await {
            assert_eq!(nullable(&row, "deckSlots"), Value::Null);
        }

        let row = matches_table(&app).await.last().cloned().expect("the match row");
        // R1989000: the coin on the pinned seed seats the older ticket; the dresser's loadout rides
        // whichever seat the coin gave them.
        assert_eq!(row["seed"], "loadout-seed");
        let dresser_is_p1 = seat_coin_p1_first("loadout-seed");
        let dresser_seat = usize::from(!dresser_is_p1);
        let (first, second) = if dresser_is_p1 {
            ("random-dresser", "random-plain")
        } else {
            ("random-plain", "random-dresser")
        };
        assert_eq!(row["players"], json!([first, second]));
        let mut seat = defaults();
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
        let frozen: Vec<Value> = dealt
            .iter()
            .map(|card| json!({ "cardId": card, "border": "border-wood" }))
            .collect();
        assert!(!frozen.is_empty());
        assert_eq!(row["loadouts"][dresser_seat]["cards"], Value::Array(frozen));
        assert_eq!(
            row["loadouts"][1 - dresser_seat],
            json!({ "seat": defaults(), "cards": [] })
        );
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
        q!(
            app,
            series_create(&from(series_with(&app, "mid-series", "opponent", "picking")))
        );
        // R1523000: the seat written straight into the store, read as a restart would read it.
        jackioh_server::seats::hydrate(&app)
            .await
            .expect("the ledger reads the store");

        let (status, body) = enqueue(&app, &token, &deck_id).await;

        assert_eq!(status, 409);
        assert_eq!(body["error"]["code"], "already_in_match");
        assert_eq!(body["error"]["message"], "Finish your Conquest series first.");
        assert_eq!(
            body["error"]["details"],
            json!({ "seriesId": "series-of-mid-series" })
        );
        assert!(tickets_table(&app).await.is_empty());

        // The control: once the series is over the same request queues.
        let mut over = series_with(&app, "mid-series", "opponent", "over");
        over["version"] = json!(2);
        assert!(q!(app, series_update(&from(over))));
        jackioh_server::seats::hydrate(&app)
            .await
            .expect("the ledger reads the store");
        assert_eq!(enqueue(&app, &token, &deck_id).await.0, 200);
    }

    #[tokio::test(start_paused = true)]
    async fn r264_never_pairs_a_ticket_whose_owner_entered_a_series_after_queueing() {
        let app = test_app().await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-left",
                profile_id: "left",
                rating: 1000,
                waited_ms: 5_000,
                mode: "bo1",
            },
        )
        .await;
        seed_ticket(
            &app,
            SeedTicket {
                id: "t-right",
                profile_id: "right",
                rating: 1000,
                waited_ms: 4_000,
                mode: "bo1",
            },
        )
        .await;
        active_profile(&app, "room-rival", 1000.0).await;
        // `left` joined a Best-of-3 room while the ticket sat open.
        q!(
            app,
            series_create(&from(series_with(&app, "left", "room-rival", "picking")))
        );

        assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
        assert_eq!(ticket(&app, "t-right").await["status"], "open");
    }
}

// R253 — the real validator at enqueue

/// The production wiring (real §8 catalog, validator, R111's launch grant, `POST /api/queue`): no re-test
/// of L1–L6, only that what the shared module refuses is refused at enqueue with its issues and no ticket.
mod r253_what_may_be_queued_through_the_real_validator {
    use super::*;

    struct Real {
        app: Arc<App>,
        token: String,
        pool: Vec<String>,
        size: usize,
    }

    /// The production wiring for one active profile that owns every card; the deck size is the engine
    /// config's (BUILD §2).
    async fn real_wiring() -> Real {
        let app = test_app().await;
        let token = active_profile(&app, "real", 1000.0).await;
        Real {
            app,
            token,
            pool: pool(),
            size: deck_size(),
        }
    }

    /// PREMISE: the shared module really refuses this, and first for the rule named.
    async fn expect_refused(w: &Real, body: Value, rule: &str) -> Value {
        let (status, refused) = enqueue_with(&w.app, &w.token, body).await;
        assert_eq!(status, 422, "{refused}");
        assert_eq!(refused["error"]["code"], "loadout_invalid");
        let details = refused["error"]["details"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            details.first().map(|issue| issue["rule"].clone()),
            Some(json!(rule)),
            "{refused}"
        );
        assert_eq!(
            Some(&refused["error"]["message"]),
            details.first().map(|issue| &issue["message"])
        );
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
        assert_eq!(
            tickets_table(&w.app).await.first().map(|row| row["deck"].clone()),
            Some(json!(deck))
        );
    }

    /// The test app over a store that carries R111's activation grant over the real catalog, as the
    /// end-to-end server builds its store (`app::build`).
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
        // A new account: pending, then active through the store's R111 trigger, which grants the
        // starter cards and nothing else.
        fake_lock(&app)
            .await
            .seed_profile(json!({ "id": "starter", "userId": "user-starter", "status": "pending" }));
        q!(app, profiles_set_status("starter", ProfileStatus::Active));
        let token = add_user(&app, "user-starter", "starter@example.test", true);
        let w = Real {
            app,
            token,
            pool: pool(),
            size: deck_size(),
        };
        let starters: Vec<String> = STARTER_CARDS[..w.size].iter().map(ToString::to_string).collect();
        let unowned = w
            .pool
            .iter()
            .find(|id| !STARTER_CARDS.contains(&id.as_str()))
            .cloned()
            .expect("a card past the starter cards");

        // One card past the starter cards, which a save keeps as a draft (R250) and the queue refuses.
        let mut over = starters[1..].to_vec();
        over.push(unowned.clone());
        let over_id = save_deck_for(&w.app, "starter", &over, "Reach").await;
        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": over_id }), "L5").await;
        assert_eq!(
            refused["error"]["details"][0]["cardId"],
            json!(unowned),
            "{refused}"
        );

        let deck_id = save_deck_for(&w.app, "starter", &starters, "Starter").await;
        let (status, body) =
            enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            tickets_table(&w.app).await.first().map(|row| row["deck"].clone()),
            Some(json!(starters))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r253_refuses_a_best_of_1_deck_one_card_short_l2_naming_the_deck_as_the_player_named_it() {
        let w = real_wiring().await;
        let short = w.pool[..w.size - 1].to_vec();
        // A draft this short is saved without complaint (R250); the queue is where it is judged.
        let deck_id = save_deck_for(&w.app, "real", &short, "Midrange").await;

        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": deck_id }), "L2").await;
        assert!(
            refused["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("Midrange")
        );
    }

    /// R1705001: a deck saved at `EARLIER_DECK_SIZE` cards is a draft: saving keeps it (D2 is "at most"),
    /// the queue refuses it under L2, naming it, until its player adds the cards; then it queues.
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
        let again = q!(
            w.app,
            decks_upsert(&resave(&w.pool[..earlier]), MAX_SAVED_DECKS as i64)
        );
        assert_eq!(to_json(&again), json!("updated"));

        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": deck_id }), "L2").await;
        let message = refused["error"]["message"].as_str().unwrap_or("");
        assert!(message.contains("Old Faithful"), "{message}");
        assert!(message.contains(&w.size.to_string()), "{message}");

        let full = q!(
            w.app,
            decks_upsert(&resave(&w.pool[..w.size]), MAX_SAVED_DECKS as i64)
        );
        assert_eq!(to_json(&full), json!("updated"));
        let (status, body) =
            enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": deck_id })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            tickets_table(&w.app).await.first().map(|row| row["deck"].clone()),
            Some(json!(w.pool[..w.size]))
        );
    }

    /// R2195000, R2511001: the server's validator queues a deck holding a Core card and its Legacy
    /// card, each its own card, as it queues either alone.
    #[tokio::test(start_paused = true)]
    async fn r2195000_r2511001_queues_a_best_of_1_deck_holding_a_core_card_and_its_legacy_card() {
        let w = real_wiring().await;
        let (core, legacy) = ("core-002", "traininggrounds-041");
        assert!(w.pool.iter().any(|id| id == legacy), "the Legacy card ships");
        assert!(w.pool.iter().any(|id| id == core), "the Core card ships");
        let rest: Vec<String> = w
            .pool
            .iter()
            .filter(|id| *id != core && *id != legacy)
            .take(w.size - 2)
            .cloned()
            .collect();
        let both: Vec<String> = [core, legacy]
            .iter()
            .map(|id| (*id).to_string())
            .chain(rest.iter().cloned())
            .collect();
        let both_deck = save_deck_for(&w.app, "real", &both, "Twins").await;
        let (status, body) =
            enqueue_with(&w.app, &w.token, json!({ "mode": "bo1", "deckId": both_deck })).await;
        assert_eq!(status, 200, "{body}");
    }

    /// R1420, R3535000: a deck holding Stinkyscape+ cards queues since the set shipped (#3573): the
    /// server's catalog and validator hold the set, which they refused while it was held.
    #[tokio::test(start_paused = true)]
    async fn r1420_a_stinkyscape_plus_deck_queues_since_it_shipped() {
        let w = real_wiring().await;
        let set_cards: Vec<String> = w
            .pool
            .iter()
            .filter(|id| id.starts_with("stinkyscapeplus-"))
            .take(3)
            .cloned()
            .collect();
        assert_eq!(set_cards.len(), 3, "the set ships: {:?}", w.pool.len());
        let rest: Vec<String> = w
            .pool
            .iter()
            .filter(|id| !set_cards.contains(id))
            .take(w.size - 3)
            .cloned()
            .collect();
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

        // L5: the collection is server-owned and can move after a save (§9.8).
        let legal = save_deck_for(&w.app, "real", &w.pool[..w.size], "Legal").await;
        fake_lock(&w.app).await.tables.collection.clear();
        let refused = expect_refused(&w, json!({ "mode": "bo1", "deckId": legal }), "L5").await;
        assert!(
            refused["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("Legal")
        );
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
        let decks: Vec<Vec<String>> = (0..3)
            .map(|n| w.pool[size * n..size * (n + 1)].to_vec())
            .collect();
        let ids = [
            Some(save_deck_for(&w.app, "real", &decks[0], "Aggro").await),
            Some(save_deck_for(&w.app, "real", &decks[1], "Control").await),
            Some(save_deck_for(&w.app, "real", &decks[2], "Tempo").await),
        ];
        let trio_id = save_trio_for(&w.app, "real", Some(ids), "Main").await;

        let (status, _) = enqueue_with(&w.app, &w.token, json!({ "mode": "bo3", "trioId": trio_id })).await;

        assert_eq!(status, 200);
        let trio = tickets_table(&w.app)
            .await
            .first()
            .map(|row| row["trio"].clone())
            .unwrap_or(Value::Null);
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
        let t = |id, profile_id| SeedTicket {
            id,
            profile_id,
            rating: 1000,
            waited_ms: 1_000,
            mode: "bo1",
        };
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

        // The pair never started: no match row, one failed start, `r89-a` still in the rival's room match;
        // both tickets stay claimed.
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

/// R1989000, the queue half: a fixed seed set seats both orders, the same seed seats the same way
/// twice, and an end-to-end `seat` pin skips the coin with the older ticket winning a conflict.
mod r1989000_the_seed_coin_seats_the_pair {
    use super::*;

    /// A fixed set of seeds. The coin test below asserts it deals both seat orders, so the set is
    /// pinned without pinning the answer: it fails if the stream ever stops varying.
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

    /// Two profiles queued on Best of 1, the first carrying `seed` (and maybe `seat`): the match
    /// they pair into, oldest first.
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
        q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .expect("the match row")
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_fixed_seed_set_seats_both_orders_and_the_same_seed_seats_the_same_way() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        let mut seen_p1_first = false;
        let mut seen_p2_first = false;
        for (index, seed) in SEEDS.into_iter().enumerate() {
            // The older ticket carries the seed, so it is the match seed.
            let row = paired_on(
                &app,
                &format!("coin-a-{index}"),
                &format!("coin-b-{index}"),
                seed,
                None,
            )
            .await;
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
            let again = paired_on(
                &app,
                &format!("coin-c-{index}"),
                &format!("coin-d-{index}"),
                seed,
                None,
            )
            .await;
            let (first, second) = if older_is_p1 {
                (format!("coin-c-{index}"), format!("coin-d-{index}"))
            } else {
                (format!("coin-d-{index}"), format!("coin-c-{index}"))
            };
            assert_eq!(again["players"], json!([first, second]), "seed {seed} again");
        }
        assert!(
            seen_p1_first && seen_p2_first,
            "the fixed set must deal both seat orders"
        );
        assert_eq!(e2e_seed_count(), 0);
        assert_eq!(e2e_seat_count(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_seat_pin_skips_the_coin_with_the_older_ticket_winning_a_conflict() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        // A pin against the coin proves the pin skipped it: the older takes the pinned seat either
        // way the coin would have seated them.
        for seed in SEEDS {
            let older_pin = if seat_coin_p1_first(seed) { "p2" } else { "p1" };
            let row = paired_on(
                &app,
                &format!("pin-a-{seed}"),
                &format!("pin-b-{seed}"),
                seed,
                Some(older_pin),
            )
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
        // Only the younger asks, for p1: they take it, and the older takes p2.
        let (_, paired) = enqueue_with(
            &app,
            &token_new,
            json!({ "mode": "bo1", "deckId": deck_two, "seat": "p1" }),
        )
        .await;
        assert_eq!(paired["status"], "matched", "{paired}");
        let match_id = paired["matchId"].as_str().expect("a match id").to_string();
        let row = q!(app, matches_get(&match_id))
            .map(|row| to_json(&row))
            .expect("the match row");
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
        let (status, queued) = enqueue_with(
            &app,
            &token,
            json!({ "mode": "bo1", "deckId": deck_id, "seat": "p1" }),
        )
        .await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(e2e_seat_count(), 1);
        let (status, body) = cancel(&app, &token).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(e2e_seat_count(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_seat_is_refused_outside_end_to_end_mode() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app_with(TestAppOptions {
            e2e: false,
            skip_fixtures: true,
            ..TestAppOptions::default()
        })
        .await;
        let token = active_profile(&app, "prod-seat", 1000.0).await;
        let [one, ..] = decks_from();
        let deck_id = save_deck_for(&app, "prod-seat", &one, "prod-seat's deck").await;
        let (status, refused) = enqueue_with(
            &app,
            &token,
            json!({ "mode": "bo1", "deckId": deck_id, "seat": "p1" }),
        )
        .await;
        assert_eq!(status, 400, "{refused}");
        assert!(
            refused["error"]["message"]
                .as_str()
                .unwrap_or_default()
                .contains("seat"),
            "{refused}"
        );
        assert!(tickets_table(&app).await.is_empty());
        assert_eq!(e2e_seat_count(), 0);
    }
}

/// #3490's duplicate request (#3516): §9.5's enqueue holds one open ticket a player, and a second
/// is told which ticket is already open rather than queued twice.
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

/// R5351000: the sweep takes the win-rate snapshot (R3049000) before it claims a ticket, so a pair
/// the statistics hold up leaves both tickets open (`/api/auth/me` answers `queued: true`), and
/// sets no flag and holds no seat, until the game exists.
mod r5351000_a_pair_waits_for_the_statistics_before_it_claims {
    use super::*;

    fn bo1(id: &'static str, profile_id: &'static str) -> SeedTicket<'static> {
        SeedTicket {
            id,
            profile_id,
            rating: 1000,
            waited_ms: 1_000,
            mode: "bo1",
        }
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
            Some(LoadSample {
                open_tickets: 2,
                flagged: 0,
                seated: 0,
                claimed_rooms: 0,
            }),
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
            if method == "statsTotals.loadRecords" && seen.fetch_add(1, Ordering::SeqCst) == 0 {
                for ticket in tables.tickets.iter_mut().filter(|ticket| ticket.id == "t-b") {
                    ticket.status = jackioh_server::db::store::TicketStatus::Canceled;
                }
            }
            CallOutcome::Proceed
        }));

        let made = try_pair(&app).await.expect("a sweep").made;
        stop_sampling(&app).await;

        assert_eq!(
            reached.load(Ordering::SeqCst),
            1,
            "the statistics were loaded once"
        );
        assert_eq!(made, 0);
        assert!(matches_table(&app).await.is_empty());
        assert_eq!(in_match_of(&app, "player-a").await, Value::Null);
        assert_eq!(in_match_of(&app, "player-b").await, Value::Null);
        assert_eq!(ticket(&app, "t-a").await["status"], "open");
        assert_eq!(ticket(&app, "t-b").await["status"], "cancelled");
    }
}
