//! The Conquest series through the server (`src/api/series.rs`, `src/api/results.rs`, SPEC §9.5,
//! R330–R336, R259–R262, R333). Surface contract: SURFACE §11.2, §11.3.

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};

use jackioh_engine::config::DECK_SIZE;
use jackioh_engine::{GameOverReason, Tag, Winner};
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::queue::{e2e_seat_count, e2e_seed_count};
use jackioh_server::api::results::record_result;
use jackioh_server::api::series::{run_sweeper, start_series, sweep_series};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    MAX_SAVED_DECKS, RATING_DEVIATION_START, RATING_VOLATILITY_START, SERIES_MAX_GAMES, SERIES_PICK_SECONDS,
    SERIES_START_GRACE_SECONDS, SERIES_SWEEP_INTERVAL_SECONDS,
};
use jackioh_server::db::fake::{CallOutcome, FakeTables};
use jackioh_server::db::store::{MatchSeat, StoreError};
use jackioh_server::ranked::glicko2::{Glicko, rate_game_scored};
use jackioh_shared::series::NewSeriesInput;
use serde_json::{Value, json};

use crate::support::common::{default_seat_loadout, seat_loadout};
use crate::support::deps::{call, test_app};
use crate::support::socket::{FakeSocket, create_fake_socket};
use crate::support::store::{
    advance, assert_match, fake_read, fake_ref, from, record_calls, store, to_json, uuid,
};

const ALICE: &str = "profile-alice";
const BOB: &str = "profile-bob";
const STRANGER: &str = "profile-stranger";
const SERIES_ID: &str = "series-1";
const FIRST_MATCH: &str = "match-1";
const PICK_MS: i64 = SERIES_PICK_SECONDS * 1000;
const SWEEP_MS: i64 = SERIES_SWEEP_INTERVAL_SECONDS * 1000;
const GRACE_MS: i64 = SERIES_START_GRACE_SECONDS * 1000;

/// The E2E fixture accounts (a contract with `e2e/support/config.ts`): the user id a profile is seeded
/// under, and the token that signs in as it.
const ALICE_ACCOUNT: (&str, &str) = ("e2e-p1", "e2e-token-p1");
const BOB_ACCOUNT: (&str, &str) = ("e2e-p2", "e2e-token-p2");
const STRANGER_ACCOUNT: (&str, &str) = ("e2e-pending", "e2e-token-pending");

// ---- small reads (private copies, CLAUDE.md's fullsend rule 5) ----

fn map(array: &Value, f: impl Fn(&Value) -> Value) -> Value {
    Value::Array(array.as_array().map(|items| items.iter().map(&f).collect()).unwrap_or_default())
}

async fn profile(app: &App, id: &str) -> Value {
    to_json(&store!(app, |t| t.profiles_get_by_id(id)))
}

async fn match_row(app: &App, id: &str) -> Value {
    to_json(&store!(app, |t| t.matches_get(id)))
}

fn catalog_version() -> &'static str {
    jackioh_cards::catalog_version()
}

fn pool() -> &'static [String] {
    static POOL: OnceLock<Vec<String>> = OnceLock::new();
    POOL.get_or_init(|| {
        jackioh_cards::register_all();
        let mut ids: Vec<String> = jackioh_cards::CATALOG
            .iter()
            .filter(|(_, def)| !def.token && !def.tags.contains(&Tag::Token))
            .map(|(id, _)| id.clone())
            .collect();
        ids.sort();
        ids
    })
}

fn cards(owner: &str, slot: usize) -> Vec<String> {
    let first = match owner {
        "alice" => 0,
        "bob" => 3,
        other => panic!("no trio is built for {other}"),
    };
    let size = DECK_SIZE as usize;
    let at = (first + slot) * size;
    pool()[at..at + size].to_vec()
}

/// R336: nothing of alice's trio is in `view`.
fn assert_hides_alice(view: &Value) {
    let text = view.to_string();
    assert!(!text.contains("alice"), "{text}");
    for slot in 0..3 {
        for card in cards("alice", slot) {
            assert!(!text.contains(&format!("\"{card}\"")), "alice's {card} is in {text}");
        }
    }
}

/// A recording logger: every `tracing` line this thread writes (SURFACE §11.3), kept for the test to read.
#[derive(Clone, Default)]
struct Logs(Arc<StdMutex<Vec<u8>>>);

impl std::io::Write for Logs {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the log buffer").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Logs {
    fn capture() -> (Logs, tracing::subscriber::DefaultGuard) {
        let logs = Logs::default();
        let writer = logs.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || writer.clone())
            .finish();
        (logs, crate::support::deps::set_log_default(subscriber))
    }

    fn has(&self, event: &str) -> bool {
        let bytes = self.0.lock().expect("the log buffer").clone();
        let quoted = format!("\"{event}\"");
        String::from_utf8_lossy(&bytes).lines().any(|line| line.contains(&quoted))
    }
}

type Fault = Box<dyn Fn(&str) -> Result<(), StoreError> + Send>;

// The file's own helpers

struct Tokens {
    alice: &'static str,
    bob: &'static str,
    stranger: &'static str,
}

struct Harness {
    app: Arc<App>,
    tokens: Tokens,
    /// How many times `matches.discardOpen` was asked.
    discarded: Arc<StdMutex<usize>>,
    fault: Arc<StdMutex<Option<Fault>>>,
    logs: Logs,
    _logging: tracing::subscriber::DefaultGuard,
}

impl Harness {
    fn set_fault(&self, fault: impl Fn(&str) -> Result<(), StoreError> + Send + 'static) {
        *self.fault.lock().expect("the fault slot") = Some(Box::new(fault));
    }

    fn heal(&self) {
        *self.fault.lock().expect("the fault slot") = None;
    }

    fn discarded(&self) -> usize {
        *self.discarded.lock().expect("the discard count")
    }
}

fn trio(owner: &str) -> Value {
    let deck = |slot: usize| json!({ "name": format!("{owner} deck {slot}"), "cards": cards(owner, slot) });
    json!({ "name": format!("{owner}'s trio"), "decks": [deck(0), deck(1), deck(2)] })
}

/// R603: the move one rated game makes between two players new to rating (a series is one, R262).
fn rating_move(rating_a: f64, rating_b: f64, score_a: f64) -> (f64, f64) {
    let fresh = |rating: f64| Glicko {
        rating,
        deviation: RATING_DEVIATION_START,
        volatility: RATING_VOLATILITY_START,
    };
    let next = rate_game_scored(&fresh(rating_a), &fresh(rating_b), score_a, 1.0 - score_a);
    (next.a.rating, next.b.rating)
}

async fn active_profile(
    app: &App,
    id: &str,
    account: (&'static str, &'static str),
    rating: f64,
) -> &'static str {
    let (user_id, token) = account;
    let _ = fake_ref(app).lock().await.seed_profile(json!({
        "id": id,
        "userId": user_id,
        "email": format!("{id}@example.test"),
        "status": "active",
        "rating": rating,
    }));
    token
}

async fn harness(ratings: (f64, f64)) -> Harness {
    let (logs, logging) = Logs::capture();
    let app = test_app().await;
    // `test_app()` holds the E2E fixtures (R144); the series' players replace them.
    fake_ref(&app).lock().await.reset();
    // `matches.discardOpen` is a no-op in memory, so record what it is asked.
    let discarded = Arc::new(StdMutex::new(0));
    let fault: Arc<StdMutex<Option<Fault>>> = Arc::new(StdMutex::new(None));
    {
        let discarded = discarded.clone();
        let fault = fault.clone();
        fake_ref(&app).lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
            if method == "matches.discardOpen" {
                *discarded.lock().expect("the discard count") += 1;
            }
            match fault.lock().expect("the fault slot").as_ref() {
                Some(fault) => fault(method),
                None => Ok(()),
            }
        }));
    }
    let tokens = Tokens {
        alice: active_profile(&app, ALICE, ALICE_ACCOUNT, ratings.0).await,
        bob: active_profile(&app, BOB, BOB_ACCOUNT, ratings.1).await,
        stranger: active_profile(&app, STRANGER, STRANGER_ACCOUNT, 1000.0).await,
    };
    let input: NewSeriesInput = serde_json::from_value(json!({
        "seriesId": SERIES_ID,
        "firstMatchId": FIRST_MATCH,
        "sides": [
            { "profileId": ALICE, "trio": trio("alice") },
            { "profileId": BOB, "trio": trio("bob") },
        ],
        "seedBase": "seed-base",
        "catalogVersion": catalog_version(),
        "ranked": true,
    }))
    .expect("a NewSeriesInput");
    let mut tx = app.db.begin(None).await.expect("store.tx");
    start_series(&app, input, &mut tx).await.expect("the series starts");
    tx.commit().await.expect("the series commits");
    Harness { app, tokens, discarded, fault, logs, _logging: logging }
}

async fn harness_at_1000() -> Harness {
    harness((1000.0, 1000.0)).await
}

async fn request(h: &Harness, method: &str, path: &str, token: &str, body: Option<Value>) -> (u16, Value) {
    let (status, _headers, body) = call(&h.app, method, path, Some(token), body.unwrap_or(Value::Null)).await;
    (status, body)
}

async fn get_series(h: &Harness, token: &str) -> (u16, Value) {
    get_series_at(h, token, SERIES_ID).await
}

async fn get_series_at(h: &Harness, token: &str, id: &str) -> (u16, Value) {
    request(h, "GET", &format!("/api/series/{id}"), token, None).await
}

async fn pick(h: &Harness, token: &str, slot: Value) -> (u16, Value) {
    request(h, "POST", &format!("/api/series/{SERIES_ID}/pick"), token, Some(json!({ "slot": slot }))).await
}

async fn forfeit(h: &Harness, token: &str) -> (u16, Value) {
    request(h, "POST", &format!("/api/series/{SERIES_ID}/forfeit"), token, None).await
}

async fn pick_both(h: &Harness, slots: [i64; 2]) -> Value {
    assert_eq!(pick(h, h.tokens.alice, json!(slots[0])).await.0, 200);
    let (status, answer) = pick(h, h.tokens.bob, json!(slots[1])).await;
    assert_eq!(status, 200);
    answer
}

async fn row(h: &Harness) -> Value {
    let series = store!(h.app, |t| t.series_get(SERIES_ID));
    if series.is_none() {
        panic!("the series is gone");
    }
    to_json(&series)
}

async fn started(h: &Harness) -> Vec<Value> {
    let rows = fake_read(&h.app, |data| to_json(&data.tables.matches)).await;
    rows.as_array().map(|rows| rows.iter().map(start_input_of).collect()).unwrap_or_default()
}

fn start_input_of(row: &Value) -> Value {
    json!({
        "matchId": row["id"],
        "seed": row["seed"],
        "catalogVersion": row["catalogVersion"],
        "ranked": row["ranked"].as_bool().unwrap_or(false),
        "seats": [
            { "profileId": row["players"][0], "player": "p1", "deck": row["decks"][0] },
            { "profileId": row["players"][1], "player": "p2", "deck": row["decks"][1] },
        ],
    })
}

async fn seats_of(h: &Harness, match_id: &str) -> (MatchSeat, MatchSeat) {
    let Some(started) = started(h).await.into_iter().find(|input| input["matchId"] == match_id) else {
        panic!("{match_id} was never started");
    };
    let seat = |at: usize| -> MatchSeat {
        serde_json::from_value(started["seats"][at].clone()).expect("a MatchSeat")
    };
    (seat(0), seat(1))
}

/// Ends the game as the actor does, via `record_result` with the match seats; `reason` defaults to
/// `draw-accepted` or `hero-death`.
async fn finish_game(h: &Harness, winner: &str, reason: Option<GameOverReason>) {
    let reason = reason.unwrap_or(if winner == "draw" {
        GameOverReason::DrawAccepted
    } else {
        GameOverReason::HeroDeath
    });
    let series = row(h).await;
    assert_eq!(series["status"], "playing");
    let match_id = series["nextMatchId"].as_str().unwrap_or_default().to_owned();
    let seats = seats_of(h, &match_id).await;
    let winner = if winner == "draw" {
        Winner::Draw
    } else {
        let player = [to_json(&seats.0), to_json(&seats.1)]
            .into_iter()
            .find(|seat| seat["profileId"] == winner)
            .map(|seat| seat["player"].clone())
            .unwrap_or(json!("p1"));
        serde_json::from_value(player).expect("a seat")
    };
    record_result(
        &h.app,
        RecordResultInput {
            match_id,
            seats,
            outcome: TerminalOutcome { winner, reason },
            turns: 9,
            at: now_ms(),
            last_boards: None,
            final_hash: None,
        },
    )
    .await
    .expect("the result is written");
}

async fn ratings(h: &Harness) -> Value {
    json!([profile(&h.app, ALICE).await["rating"], profile(&h.app, BOB).await["rating"]])
}

async fn in_match(h: &Harness) -> Value {
    json!([profile(&h.app, ALICE).await["inMatchId"], profile(&h.app, BOB).await["inMatchId"]])
}

async fn flush() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

async fn advance_sweeping(ms: i64) {
    let mut elapsed = 0;
    while elapsed < ms {
        advance(SWEEP_MS.min(ms - elapsed)).await;
        flush().await;
        elapsed += SWEEP_MS;
    }
}

async fn sweep(h: &Harness) -> Value {
    let swept = sweep_series(&h.app).await.expect("the sweep runs");
    json!({ "timedOut": swept.timed_out, "started": swept.started, "abandoned": swept.abandoned })
}

mod r259_the_series_through_the_api {
    use super::*;

    #[tokio::test]
    async fn r259_get_api_series_id_answers_each_players_own_view_and_404_to_a_stranger_or_an_unknown_id() {
        let h = harness_at_1000().await;

        let (_, alice) = get_series(&h, h.tokens.alice).await;
        assert_match(
            &alice,
            &json!({ "id": SERIES_ID, "status": "picking", "gameNo": 1, "currentMatchId": null }),
        );
        assert_match(&alice["you"], &json!({ "seat": "p1", "trioName": "alice's trio", "pick": null }));
        let (_, bob) = get_series(&h, h.tokens.bob).await;
        assert_eq!(bob["you"]["seat"], "p2");
        assert_hides_alice(&bob);

        let (status, stranger) = get_series(&h, h.tokens.stranger).await;
        assert_eq!(status, 404);
        assert_eq!(stranger["error"]["code"], "not_found");
        let (status, unknown) = get_series_at(&h, h.tokens.alice, "no-such-series").await;
        assert_eq!(status, 404);
        assert_eq!(unknown, get_series(&h, h.tokens.stranger).await.1);

        assert_eq!(pick(&h, h.tokens.stranger, json!(0)).await.0, 404);
        assert_eq!(forfeit(&h, h.tokens.stranger).await.0, 404);
    }

    #[tokio::test]
    async fn r259_a_pick_stays_hidden_until_both_are_in_then_game_1_starts_with_the_right_seats_decks_and_seed()
     {
        let h = harness_at_1000().await;

        let (_, after_alice) = pick(&h, h.tokens.alice, json!(1)).await;
        assert_match(&after_alice, &json!({ "status": "picking", "you": { "pick": 1 } }));
        assert!(started(&h).await.is_empty());

        let (_, bob_sees) = get_series(&h, h.tokens.bob).await;
        assert_eq!(
            bob_sees["opponent"],
            json!({
                "wins": 0,
                "decks": [
                    { "slot": 0, "won": false },
                    { "slot": 1, "won": false },
                    { "slot": 2, "won": false },
                ],
                "picked": true,
            }),
        );

        let (_, after_bob) = pick(&h, h.tokens.bob, json!(2)).await;
        assert_match(&after_bob, &json!({ "status": "playing", "currentMatchId": FIRST_MATCH, "gameNo": 1 }));
        assert_eq!(
            started(&h).await,
            vec![json!({
                "matchId": FIRST_MATCH,
                "seed": "seed-base:1",
                "catalogVersion": catalog_version(),
                "ranked": true,
                "seats": [
                    { "profileId": ALICE, "player": "p1", "deck": cards("alice", 1) },
                    { "profileId": BOB, "player": "p2", "deck": cards("bob", 2) },
                ],
            })],
        );
        assert_eq!(in_match(&h).await, json!([FIRST_MATCH, FIRST_MATCH]));
        assert_eq!(match_row(&h.app, FIRST_MATCH).await["status"], "live");
    }

    #[tokio::test]
    async fn r330_a_pick_is_refused_400_for_a_slot_out_of_range_or_a_deck_that_has_won_409_while_a_game_is_played()
     {
        let h = harness_at_1000().await;

        for slot in [json!("0"), json!(3), json!(-1), json!(0.5), Value::Null] {
            let (status, refused) = pick(&h, h.tokens.alice, slot).await;
            assert_eq!(status, 400);
            assert_eq!(refused["error"]["code"], "bad_request");
        }

        pick_both(&h, [0, 0]).await;
        let (status, during) = pick(&h, h.tokens.alice, json!(1)).await;
        assert_eq!(status, 409);
        assert_eq!(during["error"]["code"], "conflict");

        finish_game(&h, ALICE, None).await;
        let (status, locked) = pick(&h, h.tokens.alice, json!(0)).await;
        assert_eq!(status, 400);
        let message = locked["error"]["message"].as_str().unwrap_or_default();
        let won = message.find("already won ");
        assert!(won.is_some_and(|at| message[at..].contains(" locked")), "{message}");
        assert_eq!(pick(&h, h.tokens.bob, json!(0)).await.0, 200);
        assert_eq!(pick(&h, h.tokens.alice, json!(1)).await.0, 200);
    }

    #[tokio::test]
    async fn r331_a_pick_is_sealed_another_slot_is_refused_with_409_and_the_same_slot_again_answers_as_the_success_it_was()
     {
        let h = harness_at_1000().await;
        assert_eq!(pick(&h, h.tokens.alice, json!(1)).await.0, 200);

        let (status, other) = pick(&h, h.tokens.alice, json!(2)).await;
        assert_eq!(status, 409);
        assert!(other["error"]["message"].as_str().unwrap_or_default().contains("final"), "{other}");
        assert_eq!(row(&h).await["sides"][0]["pick"], json!(1));

        let version = row(&h).await["version"].clone();
        let (status, retry) = pick(&h, h.tokens.alice, json!(1)).await;
        assert_eq!(status, 200);
        assert_eq!(retry["you"]["pick"], json!(1));
        assert_eq!(row(&h).await["version"], version);

        pick(&h, h.tokens.bob, json!(0)).await;
        let (status, late) = pick(&h, h.tokens.bob, json!(0)).await;
        assert_eq!(status, 200);
        assert_match(&late, &json!({ "status": "playing", "currentMatchId": FIRST_MATCH }));
        assert_eq!(pick(&h, h.tokens.bob, json!(2)).await.0, 409);
    }

    #[tokio::test]
    async fn r331_a_late_duplicate_of_game_1s_pick_answers_as_game_1s_and_never_becomes_game_2s() {
        let h = harness_at_1000().await;
        let path = format!("/api/series/{SERIES_ID}/pick");
        let pick_for = |token: &'static str, slot: i64, game_no: i64| {
            let path = path.clone();
            let h = &h;
            async move { request(h, "POST", &path, token, Some(json!({ "slot": slot, "gameNo": game_no }))).await }
        };
        assert_eq!(pick_for(h.tokens.alice, 0, 1).await.0, 200);
        assert_eq!(pick_for(h.tokens.bob, 1, 1).await.0, 200);
        finish_game(&h, BOB, None).await;
        assert_eq!(row(&h).await["status"], "picking");

        let (status, _) = pick_for(h.tokens.alice, 0, 1).await;
        assert_eq!(status, 200);
        assert!(row(&h).await["sides"][0]["pick"].is_null(), "game 2's pick is still Alice's to make");
        assert_eq!(pick_for(h.tokens.alice, 2, 1).await.0, 409);
        assert_eq!(pick_for(h.tokens.alice, 2, 2).await.0, 200);
        for game_no in [json!(0), json!("2"), json!(1.5)] {
            let (status, _) =
                request(&h, "POST", &path, h.tokens.bob, Some(json!({ "slot": 1, "gameNo": game_no }))).await;
            assert_eq!(status, 400);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r331_the_same_pick_sent_again_after_the_deadline_answers_as_the_success_it_was() {
        let h = harness_at_1000().await;
        assert_eq!(pick(&h, h.tokens.alice, json!(1)).await.0, 200);
        advance(PICK_MS).await;
        assert_eq!(pick(&h, h.tokens.alice, json!(1)).await.0, 200);
        assert_eq!(pick(&h, h.tokens.alice, json!(2)).await.0, 409);
    }

    #[tokio::test]
    async fn r331_a_pick_is_in_the_database_before_it_is_acknowledged_and_the_opponent_learns_only_that_it_is_in()
     {
        let h = harness_at_1000().await;
        h.set_fault(|method| {
            if method == "series.update" {
                Err(StoreError::Other("the database went away".to_owned()))
            } else {
                Ok(())
            }
        });
        assert_eq!(pick(&h, h.tokens.alice, json!(2)).await.0, 500);
        h.heal();
        assert!(row(&h).await["sides"][0]["pick"].is_null());
        assert_eq!(get_series(&h, h.tokens.bob).await.1["opponent"]["picked"], json!(false));

        assert_eq!(pick(&h, h.tokens.alice, json!(2)).await.0, 200);
        assert_eq!(row(&h).await["sides"][0]["pick"], json!(2));
        let (_, bob) = get_series(&h, h.tokens.bob).await;
        assert!(bob.to_string().contains("\"picked\":true"), "{bob}");
        assert_hides_alice(&bob);
    }

    #[tokio::test]
    async fn r335_game_2_puts_series_p2_first_with_its_own_seed_and_the_decks_picked_for_it() {
        let h = harness_at_1000().await;
        pick_both(&h, [0, 1]).await;
        finish_game(&h, ALICE, None).await;

        let game2 = pick_both(&h, [2, 0]).await;
        let game2_id = game2["currentMatchId"].as_str().unwrap_or_default().to_owned();
        assert_ne!(game2_id, FIRST_MATCH);
        // R376: a game of the series is filed as Conquest's, whatever made the series.
        assert_eq!(to_json(&store!(h.app, |t| t.matches_mode_of(&game2_id))), json!("bo3"));
        assert_eq!(to_json(&store!(h.app, |t| t.matches_mode_of(FIRST_MATCH))), json!("bo3"));
        assert_eq!(
            started(&h).await.get(1).cloned().unwrap_or(Value::Null),
            json!({
                "matchId": game2_id,
                "seed": "seed-base:2",
                "catalogVersion": catalog_version(),
                "ranked": true,
                "seats": [
                    { "profileId": BOB, "player": "p1", "deck": cards("bob", 0) },
                    { "profileId": ALICE, "player": "p2", "deck": cards("alice", 2) },
                ],
            }),
        );
        finish_game(&h, BOB, None).await;
        let (_, view) = get_series(&h, h.tokens.bob).await;
        assert_match(&view, &json!({ "status": "picking", "gameNo": 3, "currentMatchId": null }));
        assert_eq!(
            map(&view["games"], |game| json!([
                game["yourSlot"],
                game["opponentSlot"],
                game["youWentFirst"],
                game["result"]
            ])),
            json!([[1, 0, false, "loss"], [0, 2, true, "win"]]),
        );
    }

    #[tokio::test]
    async fn r332_a_players_last_deck_is_picked_for_them_and_when_both_are_down_to_one_the_game_starts_by_itself()
     {
        let h = harness_at_1000().await;
        pick_both(&h, [0, 0]).await;
        finish_game(&h, ALICE, None).await;
        pick_both(&h, [1, 0]).await;
        finish_game(&h, ALICE, None).await;

        let (_, alice) = get_series(&h, h.tokens.alice).await;
        assert_match(&alice["you"], &json!({ "pick": 2, "autoPick": true }));
        assert_eq!(get_series(&h, h.tokens.bob).await.1["opponent"]["picked"], json!(true));
        assert_eq!(pick(&h, h.tokens.bob, json!(0)).await.0, 200);
        finish_game(&h, BOB, None).await;
        pick_both(&h, [2, 1]).await;
        finish_game(&h, BOB, None).await;

        let series = row(&h).await;
        assert_eq!(map(&series["sides"], |side| side["wins"].clone()), json!([2, 2]));
        assert_eq!(series["status"], "playing");
        assert_match(&series["games"][4], &json!({ "gameNo": 5, "slots": [2, 2], "first": "p1" }));
        assert_eq!(
            started(&h).await.get(4).cloned().unwrap_or(Value::Null),
            json!({
                "matchId": series["nextMatchId"],
                "seed": "seed-base:5",
                "catalogVersion": catalog_version(),
                "ranked": true,
                "seats": [
                    { "profileId": ALICE, "player": "p1", "deck": cards("alice", 2) },
                    { "profileId": BOB, "player": "p2", "deck": cards("bob", 2) },
                ],
            }),
        );
        assert_eq!(in_match(&h).await, json!([series["nextMatchId"], series["nextMatchId"]]));
    }

    #[tokio::test]
    async fn r259_get_api_matches_match_id_series_names_the_series_a_game_belongs_to_for_its_players_only() {
        let h = harness_at_1000().await;
        async fn read(h: &Harness, token: &str, match_id: &str) -> Value {
            let (status, answer) =
                request(h, "GET", &format!("/api/matches/{match_id}/series"), token, None).await;
            assert_eq!(status, 200);
            answer
        }

        assert!(read(&h, h.tokens.alice, FIRST_MATCH).await["series"].is_null());

        pick_both(&h, [0, 0]).await;
        finish_game(&h, BOB, None).await;
        let after_game1 = read(&h, h.tokens.alice, FIRST_MATCH).await;
        assert_match(&after_game1["series"], &json!({ "id": SERIES_ID, "status": "picking", "gameNo": 2 }));
        assert_match(
            &after_game1["series"]["games"][0],
            &json!({ "matchId": FIRST_MATCH, "result": "loss" }),
        );

        assert!(read(&h, h.tokens.stranger, FIRST_MATCH).await["series"].is_null());
        assert!(read(&h, h.tokens.alice, "some-other-match").await["series"].is_null());
        assert!(read(&h, h.tokens.alice, "%E0%A4%A").await["series"].is_null());
        assert_eq!(get_series_at(&h, h.tokens.alice, "%ZZ").await.0, 404);
        assert_eq!(
            request(&h, "POST", "/api/series/%/pick", h.tokens.alice, Some(json!({ "slot": 0 }))).await.0,
            404
        );
    }
}

mod r334_endings_inside_a_series {
    use super::*;

    #[tokio::test]
    async fn r334_a_concede_or_a_disconnect_loses_the_game_not_the_series_r261() {
        let h = harness_at_1000().await;
        pick_both(&h, [0, 0]).await;
        finish_game(&h, ALICE, Some(GameOverReason::Concede)).await;
        assert_eq!(row(&h).await["status"], "picking");
        pick_both(&h, [1, 1]).await;
        finish_game(&h, BOB, Some(GameOverReason::Disconnect)).await;
        let series = row(&h).await;
        assert_eq!(series["status"], "picking");
        assert_eq!(map(&series["sides"], |side| side["wins"].clone()), json!([1, 1]));
        assert_eq!(map(&series["games"], |game| game["reason"].clone()), json!(["concede", "disconnect"]));
    }

    #[tokio::test]
    async fn r334_a_drawn_game_counts_for_neither_side_at_the_game_cap_equal_wins_is_a_series_draw_rated_once()
     {
        let h = harness((1200.0, 1000.0)).await;
        pick_both(&h, [0, 0]).await;
        finish_game(&h, "draw", None).await;
        assert_eq!(map(&row(&h).await["sides"], |side| side["wins"].clone()), json!([0, 0]));
        for _game in 2..=SERIES_MAX_GAMES as i64 - 2 {
            pick_both(&h, [0, 0]).await;
            finish_game(&h, "draw", None).await;
        }
        pick_both(&h, [1, 1]).await;
        finish_game(&h, ALICE, None).await;
        pick_both(&h, [2, 1]).await;
        finish_game(&h, BOB, None).await;
        assert_eq!(row(&h).await["games"].as_array().map(Vec::len), Some(SERIES_MAX_GAMES as usize));

        let series = row(&h).await;
        assert_match(&series, &json!({ "status": "over", "winner": "draw", "endReason": "exhausted" }));
        let expected = rating_move(1200.0, 1000.0, 0.5);
        assert_eq!(ratings(&h).await, json!([expected.0, expected.1]));
        assert_eq!(series["ratingBefore"], json!([1200.0, 1000.0]));
        assert_eq!(series["ratingAfter"], json!([expected.0, expected.1]));
        let (_, view) = get_series(&h, h.tokens.bob).await;
        assert_eq!(view["result"], json!({ "outcome": "draw", "endReason": "exhausted", "ranked": true }));
        assert_eq!(in_match(&h).await, json!([null, null]));
    }

    #[tokio::test]
    async fn r334_between_games_a_player_may_forfeit_the_other_side_wins_and_the_series_is_rated_once_r261_r262()
     {
        let h = harness_at_1000().await;
        pick_both(&h, [0, 0]).await;
        finish_game(&h, BOB, None).await;
        let (status, view) = forfeit(&h, h.tokens.bob).await;
        assert_eq!(status, 200);
        let expected = rating_move(1000.0, 1000.0, 1.0);
        assert_match(&view, &json!({ "status": "over", "currentMatchId": null, "pickDeadline": null }));
        assert_eq!(view["result"], json!({ "outcome": "loss", "endReason": "forfeit", "ranked": true }));
        assert_eq!(ratings(&h).await, json!([expected.0, expected.1]));
        assert_eq!(h.discarded(), 0);
        assert_eq!(forfeit(&h, h.tokens.alice).await.0, 409);
        assert_eq!(pick(&h, h.tokens.alice, json!(1)).await.0, 409);
    }

    #[tokio::test]
    async fn r334_a_forfeit_before_game_1_releases_the_match_id_the_pairing_reserved_r261_r263() {
        let h = harness_at_1000().await;
        assert_eq!(forfeit(&h, h.tokens.alice).await.0, 200);
        assert_eq!(h.discarded(), 1);
        assert!(started(&h).await.is_empty());
        assert_match(
            &row(&h).await,
            &json!({ "status": "over", "winner": "p2", "endReason": "forfeit", "games": [] }),
        );
    }

    #[tokio::test]
    async fn r334_a_forfeit_is_refused_with_409_while_a_game_is_being_played_concede_the_game_instead_r261() {
        let h = harness_at_1000().await;
        pick_both(&h, [0, 0]).await;
        let (status, body) = forfeit(&h, h.tokens.alice).await;
        assert_eq!(status, 409);
        assert_eq!(body["error"]["code"], "conflict");
        assert!(body["error"]["message"].as_str().unwrap_or_default().contains("concede"), "{body}");
        assert_eq!(row(&h).await["status"], "playing");
    }
}

mod r262_how_a_series_is_rated {
    use super::*;

    #[tokio::test]
    async fn r262_a_series_decided_at_three_wins_moves_the_rating_once_from_the_ratings_before_game_1_its_games_are_unrated()
     {
        let h = harness((1200.0, 1000.0)).await;
        pick_both(&h, [0, 0]).await;
        finish_game(&h, BOB, None).await;
        let results = fake_read(&h.app, |data| to_json(&data.tables.results)).await;
        assert_eq!(results.as_array().map(Vec::len), Some(1));
        assert_match(
            &results[0],
            &json!({
                "matchId": FIRST_MATCH,
                "winnerProfileId": BOB,
                "ratingBefore": [1200.0, 1000.0],
                "ratingAfter": [1200.0, 1000.0],
            }),
        );
        assert_eq!(ratings(&h).await, json!([1200.0, 1000.0]));
        assert_eq!(in_match(&h).await, json!([null, null]));

        pick_both(&h, [1, 1]).await;
        finish_game(&h, BOB, None).await;
        let results = fake_read(&h.app, |data| to_json(&data.tables.results)).await;
        assert_eq!(results.as_array().map(Vec::len), Some(2));
        assert_match(
            &results[1],
            &json!({
                "winnerProfileId": BOB,
                "players": [BOB, ALICE],
                "ratingBefore": [1000.0, 1200.0],
                "ratingAfter": [1000.0, 1200.0],
            }),
        );
        assert_eq!(ratings(&h).await, json!([1200.0, 1000.0]));

        // Game 3: Bob's last deck is picked for him (R332); Alice's pick starts it, and Bob wins.
        assert_eq!(pick(&h, h.tokens.alice, json!(2)).await.0, 200);
        finish_game(&h, BOB, None).await;
        assert_eq!(fake_read(&h.app, |data| json!(data.tables.results.len())).await, json!(3));

        let expected = rating_move(1200.0, 1000.0, 0.0);
        assert_eq!(ratings(&h).await, json!([expected.0, expected.1]));
        let series = row(&h).await;
        assert_match(
            &series,
            &json!({
                "status": "over",
                "winner": "p2",
                "endReason": "decided",
                "ratingBefore": [1200.0, 1000.0],
                "ratingAfter": [expected.0, expected.1],
            }),
        );
        assert_eq!(started(&h).await.len(), 3);

        let (_, alice) = get_series(&h, h.tokens.alice).await;
        assert_eq!(alice["result"], json!({ "outcome": "loss", "endReason": "decided", "ranked": true }));
        assert_eq!(alice["gameNo"], json!(3));

        let deciding = series["games"][2]["matchId"].as_str().unwrap_or_default().to_owned();
        let seats = seats_of(&h, &deciding).await;
        record_result(
            &h.app,
            RecordResultInput {
                match_id: deciding,
                seats,
                outcome: TerminalOutcome { winner: Winner::P2, reason: GameOverReason::Concede },
                turns: 1,
                at: now_ms(),
                last_boards: None,
                final_hash: None,
            },
        )
        .await
        .expect("the result is written");
        assert_eq!(ratings(&h).await, json!([expected.0, expected.1]));
        assert_eq!(row(&h).await["version"], series["version"]);
    }
}

mod r333_the_pick_clock {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r333_at_the_deadline_the_sweeper_gives_a_player_who_has_not_picked_their_first_deck_that_has_not_won_and_the_game_starts()
     {
        let h = harness_at_1000().await;
        assert_eq!(pick(&h, h.tokens.alice, json!(2)).await.0, 200);

        advance(PICK_MS - 1).await;
        assert_eq!(sweep(&h).await, json!({ "timedOut": [], "started": [], "abandoned": [] }));
        assert!(started(&h).await.is_empty());

        advance(1).await;
        assert_eq!(sweep(&h).await, json!({ "timedOut": [SERIES_ID], "started": [], "abandoned": [] }));
        assert_eq!(
            started(&h).await.first().map(|input| input["seats"].clone()).unwrap_or(Value::Null),
            json!([
                { "profileId": ALICE, "player": "p1", "deck": cards("alice", 2) },
                { "profileId": BOB, "player": "p2", "deck": cards("bob", 0) },
            ]),
        );
        assert_eq!(in_match(&h).await, json!([FIRST_MATCH, FIRST_MATCH]));
    }

    #[tokio::test(start_paused = true)]
    async fn r333_a_pick_that_arrives_after_the_deadline_is_refused_with_409() {
        let h = harness_at_1000().await;
        advance(PICK_MS).await;
        let (status, late) = pick(&h, h.tokens.bob, json!(0)).await;
        assert_eq!(status, 409);
        assert_eq!(late["error"]["code"], "conflict");
    }

    #[tokio::test(start_paused = true)]
    async fn r333_with_no_pick_at_all_by_the_deadline_the_series_is_abandoned_no_winner_unrated_game_1s_id_released_r260()
     {
        let h = harness((1200.0, 1000.0)).await;
        advance(PICK_MS).await;
        sweep(&h).await;

        assert_match(
            &row(&h).await,
            &json!({
                "status": "over",
                "winner": null,
                "endReason": "abandoned",
                "ratingBefore": null,
                "ratingAfter": null,
            }),
        );
        assert_eq!(ratings(&h).await, json!([1200.0, 1000.0]));
        assert_eq!(h.discarded(), 1);
        assert!(started(&h).await.is_empty());
        let (_, view) = get_series(&h, h.tokens.alice).await;
        assert_eq!(
            view["result"],
            json!({ "outcome": "abandoned", "endReason": "abandoned", "ranked": false })
        );
        assert_eq!(to_json(&store!(h.app, |t| t.series_active())), json!([]));
    }

    #[tokio::test(start_paused = true)]
    async fn r333_the_sweeper_runs_every_series_sweep_interval_seconds_on_its_own_and_a_failed_sweep_does_not_stop_it()
     {
        let h = harness_at_1000().await;
        let sweeper = tokio::spawn(run_sweeper(h.app.clone()));
        flush().await;

        let failures = Arc::new(AtomicI32::new(1));
        h.set_fault(move |method| {
            if method == "series.active" && failures.load(Ordering::SeqCst) > 0 {
                failures.fetch_sub(1, Ordering::SeqCst);
                return Err(StoreError::Other("the database went away".to_owned()));
            }
            Ok(())
        });
        advance_sweeping(SWEEP_MS).await;
        assert!(h.logs.has("series.sweeper_failed"));

        assert_eq!(pick(&h, h.tokens.bob, json!(1)).await.0, 200);
        advance_sweeping(PICK_MS).await;
        assert_eq!(row(&h).await["status"], "playing");
        assert_eq!(
            started(&h)
                .await
                .first()
                .map(|input| map(&input["seats"], |seat| seat["deck"][0].clone()))
                .unwrap_or(Value::Null),
            json!([cards("alice", 0)[0], cards("bob", 1)[0]]),
        );

        sweeper.abort();
        flush().await;
        assert!(sweeper.is_finished());
        advance(10 * SWEEP_MS).await;
        flush().await;
        assert!(sweeper.await.is_err_and(|stopped| stopped.is_cancelled()));
    }
}

/// R890000, the series half: a game whose seat is taken mid-start is voided and reported as not started,
/// so the next transition retries with the same game id.
mod r890000_a_seat_taken_mid_start {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r890000_seat_taken_voids_the_game_and_reports_not_started() {
        let h = harness_at_1000().await;
        fake_ref(&h.app).lock().await.before_call =
            Some(Arc::new(|method: &str, tables: &mut FakeTables| {
                if method == "profiles.setInMatch"
                    && let Some(row) = tables.profiles.iter_mut().find(|row| row.id == ALICE)
                    && row.in_match_id.is_none()
                {
                    row.in_match_id = Some("r89-elsewhere".to_string());
                }
                CallOutcome::Proceed
            }));

        pick_both(&h, [0, 0]).await;
        fake_ref(&h.app).lock().await.before_call = None;

        // A game that never started: no match row, the series still names it, alice keeps the game she found.
        assert_eq!(match_row(&h.app, FIRST_MATCH).await, Value::Null);
        assert!(started(&h).await.is_empty());
        let series = row(&h).await;
        assert_eq!(series["status"], "playing");
        assert_eq!(series["nextMatchId"], FIRST_MATCH);
        assert_eq!(profile(&h.app, ALICE).await["inMatchId"], json!("r89-elsewhere"));
        assert_eq!(profile(&h.app, BOB).await["inMatchId"], Value::Null);
        assert!(h.logs.has("series.seat_taken"));
    }
}

/// R1834002, R642: Conquest game freezes loadout of picked deck into trio.
mod r1834002_a_conquest_game_wears_the_picked_deck {
    use super::*;
    use jackioh_server::loadout::DeckSlots;

    #[tokio::test]
    async fn r1834002_conquest_wears_the_picked_decks_slots() {
        let h = harness_at_1000().await;
        {
            let mut data = fake_ref(&h.app).lock().await;
            let series =
                data.tables.series.iter_mut().find(|row| row.id == SERIES_ID).expect("the series row");
            let decks = &mut series.sides.0.trio.decks;
            decks.0.slots = Some(DeckSlots { table: Some("table-wood".to_string()), ..DeckSlots::default() });
            decks.1.slots = Some(DeckSlots {
                table: Some("table-felt".to_string()),
                field: None,
                card_back: Some("card-back-blueprint".to_string()),
            });
        }
        let (status, body) = request(
            &h,
            "PUT",
            "/api/settings",
            h.tokens.alice,
            Some(json!({ "groups": { "cosmetics": { "at": 1, "values": {
                "table": "table-neon-grid",
                "field": "field-rain",
                "border": "border-bone",
            } } } })),
        )
        .await;
        assert_eq!(status, 200, "{body}");

        // Alice plays her second deck, so its slots alone; her account border dresses no card, each wearing
        // its picks or kind defaults (R1953001).
        pick_both(&h, [1, 2]).await;
        let row = match_row(&h.app, FIRST_MATCH).await;
        let alice = row["players"]
            .as_array()
            .and_then(|players| players.iter().position(|id| id == ALICE))
            .expect("alice has a seat");
        assert_eq!(
            row["loadouts"][alice]["seat"],
            seat_loadout("table-felt", "field-rain", "card-back-blueprint", "foil-none")
        );
        assert_eq!(row["loadouts"][1 - alice]["seat"], default_seat_loadout());
    }
}

/// A seat-flag write that fails undoes the game as a taken seat does, so the sweeper can start the same
/// game once the grace has passed.
mod a_failed_seat_flag_write {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_failed_seat_flag_write_voids_the_game_and_the_sweeper_starts_it() {
        let h = harness_at_1000().await;
        h.set_fault(|method| {
            if method == "profiles.setInMatch" {
                return Err(StoreError::Other("the database hiccuped".to_owned()));
            }
            Ok(())
        });
        pick_both(&h, [0, 0]).await;
        h.heal();

        assert_eq!(match_row(&h.app, FIRST_MATCH).await, Value::Null);
        assert!(started(&h).await.is_empty());
        assert!(!h.app.matches.has(FIRST_MATCH));
        assert_eq!(in_match(&h).await, json!([null, null]));
        let series = row(&h).await;
        assert_eq!(series["status"], "playing");
        assert_eq!(series["nextMatchId"], FIRST_MATCH);
        assert!(h.logs.has("series.start_failed"));

        advance(GRACE_MS).await;
        assert_eq!(sweep(&h).await, json!({ "timedOut": [], "started": [SERIES_ID], "abandoned": [] }));
        assert!(h.app.matches.has(FIRST_MATCH));
        assert_eq!(started(&h).await.len(), 1);
        assert_eq!(in_match(&h).await, json!([FIRST_MATCH, FIRST_MATCH]));
    }
}

// R3213000 — a series game's open sockets are told the series as it moves on
mod r3213000_series_frames {
    use jackioh_server::api::series::ensure_series_game;

    use super::*;
    use crate::support::store::{fail_on, stop_failing};

    async fn game_one_held(h: &Harness) -> (FakeSocket, FakeSocket) {
        pick_both(h, [0, 0]).await;
        let (alice, bob) = (create_fake_socket(), create_fake_socket());
        h.app.matches.attach(&h.app, FIRST_MATCH, ALICE, alice.socket()).await.expect("Alice attaches");
        h.app.matches.attach(&h.app, FIRST_MATCH, BOB, bob.socket()).await.expect("Bob attaches");
        flush().await;
        for socket in [&alice, &bob] {
            let greeted = socket.of_type("series");
            assert_eq!(greeted.len(), 1, "{greeted:?}");
            assert_match(
                &greeted[0],
                &json!({ "v": 1, "series": { "id": SERIES_ID, "status": "playing", "gameNo": 1 } }),
            );
            socket.clear();
        }
        (alice, bob)
    }

    async fn read_without_now(h: &Harness, token: &str) -> Value {
        let (status, mut answer) =
            request(h, "GET", &format!("/api/matches/{FIRST_MATCH}/series"), token, None).await;
        assert_eq!(status, 200);
        answer["series"].as_object_mut().expect("a series").remove("now");
        answer["series"].clone()
    }

    fn without_now(frame: &Value) -> Value {
        let mut series = frame["series"].clone();
        series.as_object_mut().expect("a series").remove("now");
        series
    }

    #[tokio::test]
    async fn r3213000_a_games_result_pushes_each_seat_its_view_of_the_next_pick() {
        let h = harness_at_1000().await;
        let (alice, bob) = game_one_held(&h).await;

        finish_game(&h, BOB, None).await;
        flush().await;
        let (to_alice, to_bob) = (alice.of_type("series"), bob.of_type("series"));
        assert_eq!((to_alice.len(), to_bob.len()), (1, 1), "{to_alice:?} {to_bob:?}");
        assert_match(
            &to_alice[0],
            &json!({ "v": 1, "series": { "id": SERIES_ID, "status": "picking", "gameNo": 2 } }),
        );
        assert_eq!(without_now(&to_alice[0]), read_without_now(&h, h.tokens.alice).await);
        assert_eq!(without_now(&to_bob[0]), read_without_now(&h, h.tokens.bob).await);
        assert_hides_alice(&to_bob[0]);
        assert!(alice.of_type("rematch").is_empty());
        assert!(bob.of_type("rematch").is_empty());
    }

    #[tokio::test]
    async fn r3213000_a_pick_pushes_one_frame_to_each_seat_and_hides_it_from_the_other() {
        let h = harness_at_1000().await;
        let (alice, bob) = game_one_held(&h).await;
        finish_game(&h, BOB, None).await;
        flush().await;
        alice.clear();
        bob.clear();

        assert_eq!(pick(&h, h.tokens.alice, json!(1)).await.0, 200);
        flush().await;
        let (to_alice, to_bob) = (alice.of_type("series"), bob.of_type("series"));
        assert_eq!((to_alice.len(), to_bob.len()), (1, 1), "{to_alice:?} {to_bob:?}");
        assert_eq!(to_alice[0]["series"]["you"]["pick"], json!(1));
        assert_eq!(to_bob[0]["series"]["opponent"]["picked"], json!(true));
        assert_eq!(to_bob[0]["series"]["you"]["pick"], json!(null));
        assert_hides_alice(&to_bob[0]);
        assert!(!to_bob[0].to_string().contains("\"pick\":1"), "{}", to_bob[0]);
    }

    #[tokio::test]
    async fn r5417000_the_frame_pushed_to_an_earlier_game_names_the_next_one_only_once_it_can_be_joined() {
        let h = harness_at_1000().await;
        let (alice, bob) = game_one_held(&h).await;
        finish_game(&h, BOB, None).await;
        flush().await;
        alice.clear();
        bob.clear();

        fail_on(&h.app, "matches.create", "boom").await;
        assert_eq!(pick(&h, h.tokens.alice, json!(1)).await.0, 200);
        flush().await;
        alice.clear();
        bob.clear();
        assert_eq!(pick(&h, h.tokens.bob, json!(1)).await.0, 200);
        flush().await;
        for socket in [&alice, &bob] {
            let frames = socket.of_type("series");
            assert!(!frames.is_empty());
            for frame in frames {
                assert_eq!(frame["series"]["status"], "playing", "{frame}");
                assert!(frame["series"]["currentMatchId"].is_null(), "{frame}");
            }
            socket.clear();
        }

        stop_failing(&h.app).await;
        let series = store!(h.app, |t| t.series_get(SERIES_ID)).expect("the series");
        let next = series.next_match_id.clone();
        ensure_series_game(&h.app, &series).await.expect("the game starts");
        flush().await;
        assert_eq!(in_match(&h).await, json!([next, next]));
        for socket in [&alice, &bob] {
            let frames = socket.of_type("series");
            assert!(
                frames.iter().any(|frame| frame["series"]["currentMatchId"] == json!(next)),
                "{frames:?}"
            );
        }
    }
}

// R5417000 — a Conquest game's id reaches its players once both can join it

mod r5417000_a_conquest_games_id_reaches_its_players_once_both_can_join_it {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;
    use std::time::Duration;

    use jackioh_server::api::series::ensure_series_game;
    use jackioh_server::app::all_started;

    use super::*;
    use crate::support::store::{LoadSample, fail_on, sample_at_first_load, stop_failing, stop_sampling};

    const STUCK: Duration = Duration::from_secs(20);

    async fn me(h: &Harness, token: &str) -> Value {
        request(h, "GET", "/api/auth/me", token, None).await.1
    }

    async fn reads(h: &Harness) -> [Value; 2] {
        let (alice, bob) = (get_series(h, h.tokens.alice).await, get_series(h, h.tokens.bob).await);
        assert_eq!((alice.0, bob.0), (200, 200));
        [alice.1, bob.1]
    }

    async fn attaches(h: &Harness) {
        for who in [ALICE, BOB] {
            h.app
                .matches
                .attach(&h.app, FIRST_MATCH, who, create_fake_socket().socket())
                .await
                .unwrap_or_else(|error| panic!("{who} attaches: {error:?}"));
        }
    }

    #[tokio::test]
    async fn r5417000_a_game_that_failed_to_start_is_named_to_nobody_until_it_starts() {
        let h = harness_at_1000().await;
        fail_on(&h.app, "matches.create", "boom").await;
        let answer = pick_both(&h, [0, 0]).await;
        assert_eq!(answer["status"], "playing");
        assert!(answer["currentMatchId"].is_null(), "{answer}");
        for read in reads(&h).await {
            assert_eq!(read["status"], "playing");
            assert!(read["currentMatchId"].is_null(), "{read}");
        }

        stop_failing(&h.app).await;
        let series = store!(h.app, |t| t.series_get(SERIES_ID)).expect("the series");
        ensure_series_game(&h.app, &series).await.expect("the game starts");
        for read in reads(&h).await {
            assert_eq!(read["currentMatchId"], FIRST_MATCH);
        }
        assert_eq!(in_match(&h).await, json!([FIRST_MATCH, FIRST_MATCH]));
        attaches(&h).await;
    }

    #[tokio::test]
    async fn r5417000_a_start_on_a_server_whose_statistics_are_loading_holds_no_seat_and_names_no_game() {
        let h = harness_at_1000().await;
        let sample = sample_at_first_load(&h.app, &[ALICE, BOB]).await;
        let answer = pick_both(&h, [0, 0]).await;
        stop_sampling(&h.app).await;
        assert_eq!(
            *sample.lock().expect("the sample"),
            Some(LoadSample { open_tickets: 0, flagged: 0, seated: 0, claimed_rooms: 0 })
        );
        assert_eq!(answer["currentMatchId"], FIRST_MATCH);
        assert_eq!(in_match(&h).await, json!([FIRST_MATCH, FIRST_MATCH]));
    }

    /// Alice's pick is in and Bob's is cut off while its start is held at the first `seats.fence`, which
    /// fails when `fail` once the hold lets go.
    async fn cut_off_after_the_match_started(h: &Harness, fail: bool) {
        assert_eq!(pick(h, h.tokens.alice, json!(0)).await.0, 200);
        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = StdMutex::new(release_rx);
        let held = AtomicBool::new(false);
        fake_ref(&h.app).lock().await.on_call =
            Some(Arc::new(move |called: &str| -> Result<(), StoreError> {
                if called == "seats.fence" && !held.swap(true, Ordering::SeqCst) {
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
        let (app, token) = (Arc::clone(&h.app), h.tokens.bob);
        let request = tokio::spawn(async move {
            call(&app, "POST", &format!("/api/series/{SERIES_ID}/pick"), Some(token), json!({ "slot": 0 }))
                .await
        });
        entered.recv_timeout(STUCK).expect("the start reached the flags");
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the start waits on the test");
        tokio::time::timeout(STUCK, all_started(&h.app)).await.expect("the start ran to its end");
        fake_ref(&h.app).lock().await.on_call = None;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5417000_a_second_pick_cut_off_after_the_match_started_still_flags_both_seats() {
        let h = harness_at_1000().await;
        cut_off_after_the_match_started(&h, false).await;
        assert_eq!(in_match(&h).await, json!([FIRST_MATCH, FIRST_MATCH]));
        assert!(h.app.matches.has(FIRST_MATCH));
        for read in reads(&h).await {
            assert_eq!(read["currentMatchId"], FIRST_MATCH);
        }
        for token in [h.tokens.alice, h.tokens.bob] {
            assert_eq!(me(&h, token).await["currentMatchId"], FIRST_MATCH);
        }
        attaches(&h).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5417000_a_second_pick_cut_off_whose_flags_then_fail_leaves_the_game_for_the_sweeper() {
        let h = harness_at_1000().await;
        cut_off_after_the_match_started(&h, true).await;
        assert!(!h.app.matches.has(FIRST_MATCH));
        assert_eq!(match_row(&h.app, FIRST_MATCH).await, Value::Null);
        assert_eq!(in_match(&h).await, json!([null, null]));
        assert_eq!(row(&h).await["status"], "playing");
        let alice = get_series(&h, h.tokens.alice).await.1;
        assert!(alice["currentMatchId"].is_null(), "{alice}");

        let series = store!(h.app, |t| t.series_get(SERIES_ID)).expect("the series");
        ensure_series_game(&h.app, &series).await.expect("the game starts");
        assert!(h.app.matches.has(FIRST_MATCH));
        assert_eq!(in_match(&h).await, json!([FIRST_MATCH, FIRST_MATCH]));
        for read in reads(&h).await {
            assert_eq!(read["currentMatchId"], FIRST_MATCH);
        }
    }
}

mod e2e_holds_cancelled_by_a_series_start {
    use super::*;
    use crate::api::queue::SEED_MAP;

    /// A real catalog deck saved for `profile_id`, so the queue will take a ticket for it.
    async fn save_open_deck(app: &App, id: &str, profile_id: &str) {
        let now = now_ms();
        let outcome = store!(&app, |t| t.decks_upsert(
            &from(json!({
                "id": id,
                "profileId": profile_id,
                "name": "hold deck",
                "cards": cards("alice", 0),
                "portrait": null,
                "catalogVersion": catalog_version(),
                "createdAt": now,
                "updatedAt": now,
            })),
            MAX_SAVED_DECKS as _,
        ));
        assert_eq!(to_json(&outcome), json!("created"));
    }

    #[tokio::test]
    async fn e2e_holds_are_forgotten_when_a_conquest_join_cancels_the_ticket() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        // `test_app()` holds the E2E fixtures (R144); the series' players replace them.
        fake_ref(&app).lock().await.reset();
        let alice = active_profile(&app, ALICE, ALICE_ACCOUNT, 1000.0).await;
        active_profile(&app, BOB, BOB_ACCOUNT, 1000.0).await;
        grant_entire_catalog(&app, ALICE, None).await.expect("the launch grant");
        let deck_id = uuid(903);
        save_open_deck(&app, &deck_id, ALICE).await;
        let seeds_before = e2e_seed_count();
        let seats_before = e2e_seat_count();
        let (status, _headers, queued) = call(
            &app,
            "POST",
            "/api/queue",
            Some(alice),
            json!({
                "mode": "bo1", "deckId": deck_id, "seed": "conquest-hold", "seat": "p1",
            }),
        )
        .await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(queued["status"], "open", "{queued}");
        assert_eq!(e2e_seed_count(), seeds_before + 1);
        assert_eq!(e2e_seat_count(), seats_before + 1);

        // What a Conquest room's join (`actor/rooms.rs`) runs once the room fills.
        let input: NewSeriesInput = serde_json::from_value(json!({
            "seriesId": "series-holds",
            "firstMatchId": "match-holds",
            "sides": [
                { "profileId": ALICE, "trio": trio("alice") },
                { "profileId": BOB, "trio": trio("bob") },
            ],
            "seedBase": "seed-base",
            "catalogVersion": catalog_version(),
            "ranked": true,
        }))
        .expect("a NewSeriesInput");
        let mut tx = app.db.begin(None).await.expect("store.tx");
        start_series(&app, input, &mut tx).await.expect("the series starts");
        tx.commit().await.expect("the series commits");

        assert!(store!(&app, |t| t.tickets_open_for_profile(ALICE)).is_none());
        assert_eq!(e2e_seed_count(), seeds_before);
        assert_eq!(e2e_seat_count(), seats_before);
    }

    /// R333: a series' start cancels the open ticket of each side that holds one, reading both sides in
    /// one statement; a side with none, and a stranger's ticket, are left as they were.
    #[tokio::test]
    async fn r333_start_series_cancels_both_sides_stale_tickets() {
        let _seeds = SEED_MAP.lock().await;
        let app = test_app().await;
        fake_ref(&app).lock().await.reset();
        for (id, account) in [(ALICE, ALICE_ACCOUNT), (BOB, BOB_ACCOUNT), (STRANGER, STRANGER_ACCOUNT)] {
            active_profile(&app, id, account, 1000.0).await;
        }
        let ticket = |ticket_id: &str, profile_id: &str| -> Value {
            json!({
                "id": ticket_id, "profileId": profile_id, "rating": 1000, "mode": "bo1",
                "deck": cards("alice", 0), "portrait": null, "trio": null,
                "catalogVersion": catalog_version(), "enqueuedAt": now_ms(), "status": "open",
                "matchId": null,
            })
        };
        let new_series = |series_id: &str, match_id: &str| -> NewSeriesInput {
            serde_json::from_value(json!({
                "seriesId": series_id,
                "firstMatchId": match_id,
                "sides": [
                    { "profileId": ALICE, "trio": trio("alice") },
                    { "profileId": BOB, "trio": trio("bob") },
                ],
                "seedBase": "seed-base",
                "catalogVersion": catalog_version(),
                "ranked": true,
            }))
            .expect("a NewSeriesInput")
        };
        for (ticket_id, profile_id) in
            [("ticket-alice", ALICE), ("ticket-bob", BOB), ("ticket-stranger", STRANGER)]
        {
            let row = from(ticket(ticket_id, profile_id));
            store!(&app, |t| t.tickets_insert(&row));
        }
        let calls = record_calls(&app).await;

        let mut tx = app.db.begin(None).await.expect("store.tx");
        start_series(&app, new_series("series-stale", "match-stale"), &mut tx)
            .await
            .expect("the series starts");
        tx.commit().await.expect("the series commits");

        let calls = calls.lock().expect("the call log").clone();
        let count = |method: &str| calls.iter().filter(|call| *call == method).count();
        assert_eq!(count("tickets.openForMany"), 1, "{calls:?}");
        assert_eq!(count("tickets.openForProfile"), 0, "{calls:?}");
        assert_eq!(count("tickets.cancel"), 2, "{calls:?}");
        assert!(store!(&app, |t| t.tickets_open_for_profile(ALICE)).is_none());
        assert!(store!(&app, |t| t.tickets_open_for_profile(BOB)).is_none());
        assert!(store!(&app, |t| t.tickets_open_for_profile(STRANGER)).is_some());

        // One side queued, the other not: only that ticket goes, as the per-side loop did.
        let row = from(ticket("ticket-alice-2", ALICE));
        store!(&app, |t| t.tickets_insert(&row));
        let mut tx = app.db.begin(None).await.expect("store.tx");
        start_series(&app, new_series("series-stale-2", "match-stale-2"), &mut tx)
            .await
            .expect("the series starts");
        tx.commit().await.expect("the series commits");
        assert!(store!(&app, |t| t.tickets_open_for_profile(ALICE)).is_none());
        assert!(store!(&app, |t| t.tickets_open_for_profile(STRANGER)).is_some());
    }
}
