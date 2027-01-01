//! BUILD M7-T2: integration tests for §2.5's game endings and §9.5's results writer.
//! Surface contract: docs/v0.3.0/SURFACE.md §11.2, §11.3.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use jackioh_engine::config::TURN_CAP_PLAYER_TURNS;
use jackioh_engine::{Action, GameOverReason, PlayerId, Winner};
use jackioh_server::actor::clock::{initial_clocks, match_ceiling_at};
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::queue::{e2e_seat_count, e2e_seed_count};
use jackioh_server::api::results::{reap_stuck_matches, record_result};
use jackioh_server::api::series::{ensure_series_game, start_series};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    MATCH_CEILING_MINUTES, MAX_SAVED_DECKS, RATING_DEVIATION_START, RATING_VOLATILITY_START,
};
use jackioh_server::db::fake::{CallOutcome, FakeTables};
use jackioh_server::db::store::{
    MatchActionRow, MatchClocks, MatchRow, MatchSeat, ProfileKind, ResultRow, SeriesRow, StartMatchInput,
    StoreError, Ticket,
};
use jackioh_server::loadout::Loadout;
use jackioh_server::ranked::glicko2::{Glicko, rate_game_scored};
use jackioh_server::ranked::season::season_id_of;
use jackioh_shared::series::{NewSeriesInput, pick_deck};
use serde_json::{Value, json};

use crate::support::common::seat_of;
use crate::support::deps::{TestAppOptions, add_user, call, test_app, test_app_with};
use crate::support::engine::{
    FOLD_GATE_WAIT, FoldGate, TEST_FLEE, TEST_FOLD_GATE, TEST_GLITCH_SWAP, TEST_GLITCH_VOID, begun_game,
    fake_deck, hand_card, hand_ids, install_gated_test_cards, install_test_cards,
};
use crate::support::store::{assert_match, fake_read, fake_ref, from, store, to_json, try_store, uuid};

const MINUTE: i64 = 60 * 1000;
/// A minute past the ceiling (R79, R389).
const PAST_CEILING_MS: i64 = (MATCH_CEILING_MINUTES + 1) * MINUTE;
const MATCH_ID: &str = "match-1";
const A: &str = "profile-a";
const B: &str = "profile-b";

// The harness's small reads (private copies, CLAUDE.md's fullsend rule 5)

fn map(array: &Value, f: impl Fn(&Value) -> Value) -> Value {
    Value::Array(array.as_array().map(|items| items.iter().map(&f).collect()).unwrap_or_default())
}

fn int<T: TryFrom<i64>>(n: i64) -> T
where
    T::Error: std::fmt::Debug,
{
    T::try_from(n).expect("a slot the rules' signature can hold")
}

/// `test_app()` holds the E2E fixtures (R144), so they go first.
async fn fresh_store(app: &App) {
    fake_ref(app).lock().await.reset();
}

async fn seed_profile(app: &App, input: Value) {
    let _ = fake_ref(app).lock().await.seed_profile(input);
}

async fn profile(app: &App, id: &str) -> Value {
    to_json(&store!(app, |t| t.profiles_get_by_id(id)))
}

async fn match_row(app: &App, id: &str) -> Value {
    to_json(&store!(app, |t| t.matches_get(id)))
}

async fn reap(app: &Arc<App>) -> Vec<String> {
    reap_stuck_matches(app).await.expect("the reaper sweeps")
}

fn catalog_version() -> &'static str {
    jackioh_cards::catalog_version()
}

/// Starts a match through the registry (R79, R417).
async fn start(app: &Arc<App>, input: Value) {
    let input: StartMatchInput = serde_json::from_value(input).expect("a StartMatchInput");
    app.matches.start(app, input).await.expect("the match starts");
}

async fn started_seats(app: &App, match_id: &str) -> (MatchSeat, MatchSeat) {
    let row = match_row(app, match_id).await;
    if row.is_null() {
        panic!("{match_id} was never started");
    }
    (
        seat_of(row["players"][0].clone(), "p1", row["decks"][0].clone()),
        seat_of(row["players"][1].clone(), "p2", row["decks"][1].clone()),
    )
}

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

    fn lines(&self) -> Vec<String> {
        let bytes = self.0.lock().expect("the log buffer").clone();
        String::from_utf8_lossy(&bytes).lines().map(str::to_owned).collect()
    }

    fn find(&self, event: &str) -> Option<String> {
        let quoted = format!("\"{event}\"");
        self.lines().into_iter().find(|line| line.contains(&quoted))
    }
}

fn seats() -> (MatchSeat, MatchSeat) {
    // Slot 0 is `test-lethal` (one hero dies), slot 1 `test-mutual-lethal` (both), so both §2.5 endings come
    // from one fixture.
    (
        seat_of(json!(A), "p1", json!(fake_deck(&["test-lethal", "test-mutual-lethal"]))),
        seat_of(json!(B), "p2", json!(fake_deck(&[]))),
    )
}

/// Runs the engine with scripted cards to terminal state (R345).
fn play(inputs: &[Value]) -> (TerminalOutcome, i32) {
    play_from(1, inputs)
}

fn play_from(turn: i32, inputs: &[Value]) -> (TerminalOutcome, i32) {
    let s = jackioh_engine::testkit::scenario(json!({
        "seed": "seed-1",
        "turn": turn,
        "p1": { "hand": ["test-lethal", "test-mutual-lethal", TEST_FLEE], "mana": 10 },
        "p2": {},
    }));
    let mut state = s.state().clone();
    let mut actions = vec![
        json!({ "type": "setAutoEndTurn", "enabled": false, "playerId": "p1" }),
        json!({ "type": "setAutoEndTurn", "enabled": false, "playerId": "p2" }),
    ];
    actions.extend(inputs.iter().cloned());
    for (n, mut input) in actions.into_iter().enumerate() {
        if let Some(card) = input.get("card").and_then(Value::as_str).map(str::to_owned) {
            let instance_id = s.card(&card).id.clone();
            if let Some(fields) = input.as_object_mut() {
                fields.remove("card");
                fields.insert("instanceId".to_owned(), json!(instance_id));
            }
        }
        input["nonce"] = json!(format!("nonce-{}", n + 1));
        let kind = input["type"].clone();
        let action: Action = serde_json::from_value(input).expect("an Action");
        let result = jackioh_engine::reduce(&state, &action);
        if let Some(error) = result.error {
            panic!("{kind}: {error}");
        }
        state = result.state;
    }
    let Some(result) = state.result else {
        panic!("the scripted game did not end");
    };
    (TerminalOutcome { winner: result.winner, reason: result.reason }, state.turn)
}

/// R603: the Glicko-2 move one ranked game makes between two players new to it, `score_a` being the first
/// one's score.
fn rating_move(rating_a: f64, rating_b: f64, score_a: f64) -> (f64, f64) {
    let fresh = |rating: f64| Glicko {
        rating,
        deviation: RATING_DEVIATION_START,
        volatility: RATING_VOLATILITY_START,
    };
    let next = rate_game_scored(&fresh(rating_a), &fresh(rating_b), score_a, 1.0 - score_a);
    (next.a.rating, next.b.rating)
}

/// The last two player-turns before the cap end in a draw (§2.5). Play starts the turn before (`play_from`),
/// as real turns would hit fatigue first.
fn to_the_turn_cap() -> Vec<Value> {
    (0..2)
        .map(|i| {
            let player = if i % 2 == 0 { "p1" } else { "p2" };
            json!({ "type": "endTurn", "playerId": player })
        })
        .collect()
}

#[derive(Default)]
struct ScenarioOptions {
    ratings: Option<(f64, f64)>,
    started_offset_ms: Option<i64>,
    ranked: Option<bool>,
    /// The deploy's commit (`DEPLOYED_COMMIT`), none by default.
    commit: Option<&'static str>,
}

/// A ranked match `MATCH_ID` between A and B, unless `ranked: false` makes it a room's (R604).
async fn scenario(options: ScenarioOptions) -> Arc<App> {
    let ranked = options.ranked.unwrap_or(true);
    let env = options.commit.map(|commit| ("DEPLOYED_COMMIT".to_string(), commit.to_string()));
    let app = test_app_with(TestAppOptions { env: env.into_iter().collect(), ..Default::default() }).await;
    fresh_store(&app).await;
    let (rating_a, rating_b) = options.ratings.unwrap_or((1000.0, 1000.0));
    seed_profile(&app, json!({ "id": A, "rating": rating_a, "inMatchId": MATCH_ID })).await;
    seed_profile(&app, json!({ "id": B, "rating": rating_b, "inMatchId": MATCH_ID })).await;
    let (first, second) = seats();
    match options.started_offset_ms {
        Some(offset) => {
            let started_at = now_ms() - offset;
            let row: MatchRow = serde_json::from_value(json!({
                "id": MATCH_ID,
                "seed": "seed-1",
                "players": [A, B],
                "decks": [to_json(&first)["deck"], to_json(&second)["deck"]],
                "catalogVersion": catalog_version(),
                "ranked": ranked,
                "status": "live",
                "createdAt": started_at,
                "finishedAt": null,
                "clocks": to_json(&initial_clocks(started_at)),
            }))
            .expect("a MatchRow");
            store!(&app, |t| t.matches_create(&row));
        }
        None => {
            start(
                &app,
                json!({
                    "matchId": MATCH_ID,
                    "seed": "seed-1",
                    "catalogVersion": catalog_version(),
                    "ranked": ranked,
                    "seats": [to_json(&first), to_json(&second)],
                }),
            )
            .await;
        }
    }
    app
}

async fn record(app: &Arc<App>, inputs: &[Value]) -> ResultRow {
    let (outcome, turns) = play(inputs);
    record_result(
        app,
        RecordResultInput {
            match_id: MATCH_ID.to_owned(),
            seats: seats(),
            outcome,
            turns,
            at: now_ms(),
            last_boards: None,
            final_hash: None,
            conduct: Vec::new(),
        },
    )
    .await
    .expect("the result is written")
}

/// The two queue tickets a match in `mode` was paired from (§9.5): what tells its game record the mode.
async fn paired_tickets(app: &App, mode: &str) {
    for profile_id in [A, B] {
        let ticket: Ticket = serde_json::from_value(json!({
            "id": format!("ticket-{profile_id}"),
            "profileId": profile_id,
            "rating": 1000.0,
            "mode": mode,
            "deck": [],
            "trio": null,
            "catalogVersion": catalog_version(),
            "enqueuedAt": 0,
            "status": "matched",
            "matchId": MATCH_ID,
        }))
        .expect("a Ticket");
        store!(app, |t| t.tickets_insert(&ticket));
    }
}

async fn append_log(app: &App, inputs: &[Value]) {
    append_log_for(app, MATCH_ID, inputs).await;
}

async fn append_log_for(app: &App, match_id: &str, inputs: &[Value]) {
    let rows: Vec<MatchActionRow> = inputs
        .iter()
        .enumerate()
        .map(|(n, input)| {
            let seq = i64::try_from(n).expect("a count") + 1;
            let mut input = input.clone();
            input["nonce"] = json!(format!("log-{seq}"));
            MatchActionRow {
                match_id: match_id.to_owned(),
                seq,
                action: serde_json::from_value(input).expect("an Action"),
                at: now_ms(),
            }
        })
        .collect();
    store!(app, |t| t.matches_append_actions(&rows));
}

fn p1_plays_log(decks: &(Vec<String>, Vec<String>), card: &str) -> Vec<Value> {
    let opening = begun_game("seed-1", decks.clone());
    let played = hand_card(&opening, PlayerId::P1, card).expect("the card is dealt to p1");
    vec![
        json!({ "type": "mulligan", "keep": hand_ids(&opening, PlayerId::P1), "playerId": "p1" }),
        json!({ "type": "mulligan", "keep": hand_ids(&opening, PlayerId::P2), "playerId": "p2" }),
        json!({ "type": "play", "instanceId": played, "playerId": "p1" }),
    ]
}

async fn deal_p1(app: &App, card: &str) -> (Vec<String>, Vec<String>) {
    let mut data = fake_ref(app).lock().await;
    let row = &mut data.tables.matches[0];
    row.decks.0 = fake_deck(&[card]);
    row.decks.clone()
}

struct Ending {
    winner: Option<&'static str>,
    reason: &'static str,
    rating_after: (f64, f64),
}

async fn expect_one_ending(app: &App, expected: Ending) {
    let results = fake_read(app, |data| to_json(&data.tables.results)).await;
    assert_eq!(results.as_array().map(Vec::len), Some(1));
    let row = &results[0];
    assert_eq!(row["matchId"], MATCH_ID);
    assert_eq!(row["players"], json!([A, B]));
    assert_eq!(row["winnerProfileId"], json!(expected.winner));
    assert_eq!(row["reason"], expected.reason);
    assert_eq!(row["ratingAfter"], json!([expected.rating_after.0, expected.rating_after.1]));

    let (profile_a, profile_b) = (profile(app, A).await, profile(app, B).await);
    assert_eq!(
        json!([profile_a["rating"], profile_b["rating"]]),
        json!([expected.rating_after.0, expected.rating_after.1]),
    );
    assert!(profile_a["inMatchId"].is_null());
    assert!(profile_b["inMatchId"].is_null());

    assert_eq!(match_row(app, MATCH_ID).await["status"], "finished");
}

mod results_m7_t2 {
    use super::*;
    use crate::api::queue::SEED_MAP;

    fn win_loss() -> (f64, f64) {
        rating_move(1000.0, 1000.0, 1.0)
    }

    #[tokio::test]
    async fn hero_death_the_winner_is_rated_up_and_the_loser_down() {
        install_test_cards();
        let (win, loss) = win_loss();
        let app = scenario(ScenarioOptions::default()).await;
        let row = to_json(
            &record(&app, &[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]).await,
        );
        assert_eq!(row["reason"], "hero-death");
        assert_eq!(row["turns"], json!(1));
        assert_eq!(row["ratingBefore"], json!([1000.0, 1000.0]));
        expect_one_ending(&app, Ending { winner: Some(A), reason: "hero-death", rating_after: (win, loss) })
            .await;
    }

    #[tokio::test]
    async fn both_heroes_dead_both_heroes_dying_in_the_same_check_is_a_draw_and_rates_as_one_2_5() {
        install_test_cards();
        let app = scenario(ScenarioOptions { ratings: Some((1200.0, 1000.0)), ..Default::default() }).await;
        let row = to_json(
            &record(&app, &[json!({ "type": "play", "card": "test-mutual-lethal", "playerId": "p1" })]).await,
        );

        // PREMISE: the scripted engine really produced this reason, so the assertions below test the writer.
        assert_eq!(row["reason"], "both-heroes-dead");
        assert_eq!(row["turns"], json!(1));
        assert_eq!(row["ratingBefore"], json!([1200.0, 1000.0]));

        let expected = rating_move(1200.0, 1000.0, 0.5);
        assert!(expected.0 < 1200.0);
        assert!(expected.1 > 1000.0);
        expect_one_ending(&app, Ending { winner: None, reason: "both-heroes-dead", rating_after: expected })
            .await;
    }

    #[tokio::test]
    async fn concede_the_conceding_player_loses_2_5() {
        install_test_cards();
        let (win, loss) = win_loss();
        let app = scenario(ScenarioOptions::default()).await;
        record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
        expect_one_ending(&app, Ending { winner: Some(A), reason: "concede", rating_after: (win, loss) })
            .await;
    }

    #[tokio::test]
    async fn draw_accepted_a_draw_moves_both_ratings_toward_each_other() {
        install_test_cards();
        let app = scenario(ScenarioOptions { ratings: Some((1200.0, 1000.0)), ..Default::default() }).await;
        let row = to_json(
            &record(
                &app,
                &[
                    json!({ "type": "offerDraw", "playerId": "p1" }),
                    json!({ "type": "answerDraw", "accept": true, "playerId": "p2" }),
                ],
            )
            .await,
        );
        let expected = rating_move(1200.0, 1000.0, 0.5);
        assert_eq!(row["ratingBefore"], json!([1200.0, 1000.0]));
        assert!(expected.0 < 1200.0);
        assert!(expected.1 > 1000.0);
        expect_one_ending(&app, Ending { winner: None, reason: "draw-accepted", rating_after: expected })
            .await;
    }

    #[tokio::test]
    async fn turn_cap_the_last_player_turn_is_a_draw() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        let (outcome, turns) = play_from(TURN_CAP_PLAYER_TURNS - 1, &to_the_turn_cap());
        let row = to_json(
            &record_result(
                &app,
                RecordResultInput {
                    match_id: MATCH_ID.to_owned(),
                    seats: seats(),
                    outcome,
                    turns,
                    at: now_ms(),
                    last_boards: None,
                    final_hash: None,
                    conduct: Vec::new(),
                },
            )
            .await
            .expect("the result is written"),
        );
        assert!(row["turns"].as_i64().unwrap_or(0) >= i64::from(TURN_CAP_PLAYER_TURNS));
        expect_one_ending(&app, Ending { winner: None, reason: "turn-cap", rating_after: (1000.0, 1000.0) })
            .await;
    }

    #[tokio::test]
    async fn disconnect_the_disconnected_player_loses_9_5() {
        install_test_cards();
        let (win, loss) = win_loss();
        let app = scenario(ScenarioOptions::default()).await;
        record(&app, &[json!({ "type": "disconnectExpired", "player": "p1", "playerId": "p1" })]).await;
        expect_one_ending(&app, Ending { winner: Some(B), reason: "disconnect", rating_after: (loss, win) })
            .await;
    }

    #[tokio::test]
    async fn match_ceiling_an_actor_resolved_ceiling_is_a_draw_with_the_ordinary_rating_move_r112() {
        install_test_cards();
        let app = scenario(ScenarioOptions { ratings: Some((1200.0, 1000.0)), ..Default::default() }).await;
        let row = to_json(&record(&app, &[json!({ "type": "ceilingReached", "playerId": "p1" })]).await);
        let expected = rating_move(1200.0, 1000.0, 0.5);
        assert_eq!(row["turns"], json!(1));
        expect_one_ending(&app, Ending { winner: None, reason: "match-ceiling", rating_after: expected })
            .await;
    }

    /// R1843004: a ranked game ended by a flee rates the fleer's win and the other player's draw.
    #[tokio::test]
    async fn r1843004_a_fled_game_rates_the_fleers_win_and_the_others_draw() {
        install_test_cards();
        let app = scenario(ScenarioOptions { ratings: Some((1000.0, 1200.0)), ..Default::default() }).await;
        let row =
            to_json(&record(&app, &[json!({ "type": "play", "card": TEST_FLEE, "playerId": "p1" })]).await);
        assert_eq!(row["reason"], "fled");
        let fresh = |rating: f64| Glicko {
            rating,
            deviation: RATING_DEVIATION_START,
            volatility: RATING_VOLATILITY_START,
        };
        let rated = rate_game_scored(&fresh(1000.0), &fresh(1200.0), 1.0, 0.5);
        expect_one_ending(
            &app,
            Ending { winner: Some(A), reason: "fled", rating_after: (rated.a.rating, rated.b.rating) },
        )
        .await;
        let (won, lost) = rating_move(1000.0, 1200.0, 1.0);
        assert_eq!(rated.a.rating, won);
        assert!(rated.b.rating > lost, "a draw costs less than a loss");
        assert_eq!(rated.b.rating, rating_move(1000.0, 1200.0, 0.5).1);
        let ranks = fake_read(&app, |data| to_json(&data.tables.season_ranks)).await;
        assert_eq!(
            map(&ranks, |rank| json!([rank["profileId"], rank["wins"], rank["losses"], rank["draws"]])),
            json!([[A, 1, 0, 0], [B, 0, 0, 1]]),
        );
        let games = fake_read(&app, |data| to_json(&data.tables.rated_games)).await;
        assert_match(&games[0], &json!({ "winnerSide": 0, "reason": "fled" }));
        assert_eq!(
            to_json(&store!(&app, |t| t.results_record_for(B))),
            json!({ "wins": 0, "losses": 0, "draws": 1 })
        );
        assert_eq!(
            to_json(&store!(&app, |t| t.results_record_for(A))),
            json!({ "wins": 1, "losses": 0, "draws": 0 })
        );
    }

    #[tokio::test]
    async fn writes_one_row_and_rates_once_when_it_is_called_twice_for_the_same_match_9_5() {
        install_test_cards();
        let (win, loss) = win_loss();
        let app = scenario(ScenarioOptions::default()).await;
        let first = record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
        let again = record_result(
            &app,
            RecordResultInput {
                match_id: MATCH_ID.to_owned(),
                seats: seats(),
                outcome: TerminalOutcome { winner: Winner::P2, reason: GameOverReason::HeroDeath },
                turns: 99,
                at: now_ms() + 1,
                last_boards: None,
                final_hash: None,
                conduct: Vec::new(),
            },
        )
        .await
        .expect("the result is written");
        assert_eq!(to_json(&again), to_json(&first));
        expect_one_ending(&app, Ending { winner: Some(A), reason: "concede", rating_after: (win, loss) })
            .await;
    }

    fn hashed(final_hash: &str, at: i64) -> RecordResultInput {
        RecordResultInput {
            match_id: MATCH_ID.to_owned(),
            seats: seats(),
            outcome: TerminalOutcome { winner: Winner::P1, reason: GameOverReason::Concede },
            turns: 3,
            at,
            last_boards: None,
            final_hash: Some(final_hash.to_owned()),
            conduct: Vec::new(),
        }
    }

    /// R7860001: one bot seat's conduct, as the actor hands it to the results writer.
    fn conduct(refused: i32) -> jackioh_server::bot_api::store::BotConductRow {
        jackioh_server::bot_api::store::BotConductRow {
            match_id: MATCH_ID.to_owned(),
            seat: PlayerId::P1,
            token_id: "b0000000-0000-4000-8000-000007860001".to_owned(),
            refused,
            too_fast: 0,
            expired: 0,
            malformed: 0,
            recorded_at: 1_000,
            actions_sent: 30,
            turns: 4,
            clock_turns: 1,
            idle_turns: 0,
            ending: Some(jackioh_shared::bot_conduct::GameEnding::Win),
            ended_turn: Some(3),
            vs_person: true,
            objected: false,
        }
    }

    /// R7860001: the conduct lands in the result's transaction: with it, never twice, and never without it.
    #[tokio::test]
    async fn r7860001_the_conduct_row_lands_in_the_results_transaction_and_a_repeat_writes_none() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        let rows = |app: Arc<App>| async move {
            fake_read(&app, |data| {
                json!(data.tables.bot_conduct.iter().map(|row| row.refused).collect::<Vec<_>>())
            })
            .await
        };
        let mut first = hashed("hash-1", now_ms());
        first.conduct = vec![conduct(2)];
        record_result(&app, first).await.expect("the result is written");
        assert_eq!(rows(app.clone()).await, json!([2]));
        let mut again = hashed("hash-2", now_ms() + 1);
        again.conduct = vec![conduct(5)];
        record_result(&app, again).await.expect("a repeat answers the first row");
        assert_eq!(rows(app.clone()).await, json!([2]), "a repeat writes no conduct");

        let app = scenario(ScenarioOptions::default()).await;
        fake_ref(&app).lock().await.on_call = Some(Arc::new(|method: &str| -> Result<(), StoreError> {
            if method == "botConduct.record" {
                Err(StoreError::from("the conduct write fails".to_owned()))
            } else {
                Ok(())
            }
        }));
        let mut failing = hashed("hash-1", now_ms());
        failing.conduct = vec![conduct(2)];
        assert!(record_result(&app, failing).await.is_err());
        fake_ref(&app).lock().await.on_call = None;
        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(0));
        assert_eq!(rows(app.clone()).await, json!([]));
    }

    /// R768: the final state's hash is written with the result, and a second write of the same match
    /// writes no other.
    #[tokio::test]
    async fn r768_records_the_final_hash_with_the_result_once() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        assert!(match_row(&app, MATCH_ID).await.get("finalHash").is_none());

        record_result(&app, hashed("hash-1", now_ms())).await.expect("the result is written");
        assert_eq!(match_row(&app, MATCH_ID).await["finalHash"], "hash-1");
        record_result(&app, hashed("hash-2", now_ms() + 1))
            .await
            .expect("the second write answers the first row");
        assert_eq!(match_row(&app, MATCH_ID).await["finalHash"], "hash-1");
        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(1));
    }

    #[tokio::test]
    async fn r768_a_failed_final_hash_write_rolls_the_whole_result_back() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        fake_ref(&app).lock().await.on_call = Some(Arc::new(|method: &str| -> Result<(), StoreError> {
            if method == "matches.recordFinalHash" {
                Err(StoreError::from("the hash write fails".to_owned()))
            } else {
                Ok(())
            }
        }));
        assert!(record_result(&app, hashed("hash-1", now_ms())).await.is_err());
        fake_ref(&app).lock().await.on_call = None;

        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(0));
        let row = match_row(&app, MATCH_ID).await;
        assert_eq!(row["status"], "live");
        assert!(row.get("finalHash").is_none());
        assert_eq!(profile(&app, A).await["inMatchId"], MATCH_ID);
        assert_eq!(profile(&app, A).await["rating"].as_f64(), Some(1000.0));
    }

    #[tokio::test]
    async fn returns_the_racing_first_writers_row_when_two_writes_collide_on_the_result_key_9_5() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        let winner_row: ResultRow = serde_json::from_value(json!({
            "matchId": MATCH_ID,
            "players": [A, B],
            "winnerProfileId": null,
            "reason": "match-ceiling",
            "turns": 0,
            "endedAt": now_ms(),
            "ratingBefore": [1000.0, 1000.0],
            "ratingAfter": [1000.0, 1000.0],
        }))
        .expect("a ResultRow");
        let collided = Arc::new(AtomicBool::new(false));
        {
            let mut store = fake_ref(&app).lock().await;
            let first_insert = collided.clone();
            store.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                if method != "results.insert" || first_insert.swap(true, Ordering::SeqCst) {
                    return Ok(());
                }
                Err(StoreError::Duplicate(MATCH_ID.to_owned()))
            }));
            let collided = collided.clone();
            let winner_row = winner_row.clone();
            store.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
                if method == "results.getByMatch"
                    && collided.load(Ordering::SeqCst)
                    && !tables.results.iter().any(|row| row.match_id == MATCH_ID)
                {
                    tables.results.push(winner_row.clone());
                }
                CallOutcome::Proceed
            }));
        }

        let row = record_result(
            &app,
            RecordResultInput {
                match_id: MATCH_ID.to_owned(),
                seats: seats(),
                outcome: TerminalOutcome { winner: Winner::P1, reason: GameOverReason::HeroDeath },
                turns: 12,
                at: now_ms(),
                last_boards: None,
                final_hash: None,
                conduct: Vec::new(),
            },
        )
        .await
        .expect("the result is written");
        assert!(collided.load(Ordering::SeqCst), "the first insert collided");
        assert_eq!(to_json(&row), to_json(&winner_row));
        // One effective write: the winner's row; the loser added no row and no rating move.
        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(1));
        assert_eq!(profile(&app, A).await["rating"].as_f64(), Some(1000.0));
        assert_eq!(profile(&app, B).await["rating"].as_f64(), Some(1000.0));
        assert_eq!(fake_read(&app, |data| to_json(&data.tables.season_ranks)).await, json!([]));
        assert_eq!(fake_read(&app, |data| to_json(&data.tables.rated_games)).await, json!([]));
    }

    #[tokio::test]
    async fn clears_a_stray_open_queue_ticket_so_both_players_can_queue_again_9_5() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        let ticket: Ticket = serde_json::from_value(json!({
            "id": "ticket-a",
            "profileId": A,
            "rating": 1000.0,
            "mode": "bo1",
            "deck": to_json(&seats().0)["deck"],
            "trio": null,
            "catalogVersion": catalog_version(),
            "enqueuedAt": now_ms(),
            "status": "open",
            "matchId": null,
        }))
        .expect("a Ticket");
        store!(&app, |t| t.tickets_insert(&ticket));
        record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
        assert!(store!(&app, |t| t.tickets_open_for_profile(A)).is_none());
    }

    /// A real catalog deck saved for `profile_id`, so the queue will take a ticket for it.
    async fn save_open_deck(app: &App, id: &str, profile_id: &str) {
        jackioh_cards::register_all();
        let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
        let cards: Vec<String> = jackioh_cards::CATALOG
            .values()
            .filter(|def| !def.token && jackioh_engine::set_ships(def.set))
            .map(|def| def.id.clone())
            .take(size)
            .collect();
        assert_eq!(cards.len(), size, "the catalog deals a deck");
        let now = now_ms();
        let outcome = store!(&app, |t| t.decks_upsert(
            &from(json!({
                "id": id,
                "profileId": profile_id,
                "name": "hold deck",
                "cards": cards,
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
    async fn e2e_holds_are_forgotten_when_a_match_end_cancels_the_ticket() {
        let _seeds = SEED_MAP.lock().await;
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        // Queued mid-game: the queue holds no seat, so the free-to-play gate passes while the
        // match is live; the ending clears the ticket.
        let token = add_user(&app, "user-profile-a", "profile-a@example.test", true);
        grant_entire_catalog(&app, A, None).await.expect("the launch grant");
        let deck_id = uuid(901);
        save_open_deck(&app, &deck_id, A).await;
        let seeds_before = e2e_seed_count();
        let seats_before = e2e_seat_count();
        let (status, _headers, queued) = call(
            &app,
            "POST",
            "/api/queue",
            Some(token.as_str()),
            json!({ "mode": "bo1", "deckId": deck_id, "seed": "match-end-hold", "seat": "p1" }),
        )
        .await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(queued["status"], "open", "{queued}");
        assert_eq!(e2e_seed_count(), seeds_before + 1);
        assert_eq!(e2e_seat_count(), seats_before + 1);

        record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;

        assert!(store!(&app, |t| t.tickets_open_for_profile(A)).is_none());
        assert_eq!(e2e_seed_count(), seeds_before);
        assert_eq!(e2e_seat_count(), seats_before);
    }

    /// R1523000 fences the queue sweeper's cancels, not this one: the match's own process is the only one that
    /// records its result, so a fenced cancel would leave the ticket open on a draining server (M7-T1's
    /// re-queue promise). The cancel runs after the seat epoch moved and still lands.
    #[tokio::test]
    async fn clears_a_stray_open_queue_ticket_even_after_the_seat_epoch_moved_9_5() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        let ticket: Ticket = serde_json::from_value(json!({
            "id": "ticket-a",
            "profileId": A,
            "rating": 1000.0,
            "mode": "bo1",
            "deck": to_json(&seats().0)["deck"],
            "trio": null,
            "catalogVersion": catalog_version(),
            "enqueuedAt": now_ms(),
            "status": "open",
            "matchId": null,
        }))
        .expect("a Ticket");
        store!(&app, |t| t.tickets_insert(&ticket));
        store!(&app, |t| t.seats_bump_epoch());
        // The bump bites: a fence on this process's epoch is now refused, so a fenced cancel would not run.
        assert!(matches!(try_store!(app.db, seats_fence(app.seats.epoch())), Err(StoreError::Fenced)));
        record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(1));
        assert_eq!(match_row(&app, MATCH_ID).await["status"], "finished");
        assert!(store!(&app, |t| t.tickets_open_for_profile(A)).is_none());
    }

    /// R1896000: a result clears a seat's in-match flag only while it names the result's match, so a late
    /// result never takes a player out of the match they are in now.
    #[tokio::test]
    async fn r1896000_a_result_clears_only_the_in_match_flag_that_names_its_match() {
        install_test_cards();
        let app = scenario(ScenarioOptions::default()).await;
        store!(&app, |t| t.profiles_clear_in_match(B, MATCH_ID));
        assert!(store!(&app, |t| t.profiles_set_in_match(B, Some("match-2"))));
        record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
        assert!(profile(&app, A).await["inMatchId"].is_null());
        assert_eq!(profile(&app, B).await["inMatchId"], "match-2");
        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(1));
        assert_eq!(match_row(&app, MATCH_ID).await["status"], "finished");
    }

    mod ranked_and_unranked_r604_r611 {
        use super::*;

        #[tokio::test]
        async fn r604_a_room_challenge_moves_neither_rating_nor_rank_and_records_both_ratings_unchanged() {
            install_test_cards();
            let app = scenario(ScenarioOptions {
                ratings: Some((1200.0, 1000.0)),
                ranked: Some(false),
                ..Default::default()
            })
            .await;
            let row = to_json(&record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await);
            assert_match(
                &row,
                &json!({ "winnerProfileId": A, "ratingBefore": [1200.0, 1000.0], "ratingAfter": [1200.0, 1000.0] }),
            );
            expect_one_ending(
                &app,
                Ending { winner: Some(A), reason: "concede", rating_after: (1200.0, 1000.0) },
            )
            .await;
            assert_eq!(fake_read(&app, |data| to_json(&data.tables.season_ranks)).await, json!([]));
            assert_eq!(fake_read(&app, |data| to_json(&data.tables.rated_games)).await, json!([]));
            assert_eq!(profile(&app, A).await["ratingDeviation"].as_f64(), Some(RATING_DEVIATION_START));
        }

        #[tokio::test]
        async fn r604_a_ranked_match_moves_both_hidden_ratings_their_deviations_and_both_players_seasons() {
            install_test_cards();
            let app = scenario(ScenarioOptions::default()).await;
            record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
            let profile_a = profile(&app, A).await;
            assert!(profile_a["ratingDeviation"].as_f64().unwrap_or(f64::INFINITY) < RATING_DEVIATION_START);
            let ranks = fake_read(&app, |data| to_json(&data.tables.season_ranks)).await;
            assert_eq!(
                map(&ranks, |rank| json!([rank["profileId"], rank["games"], rank["wins"], rank["losses"]])),
                json!([[A, 1, 1, 0], [B, 1, 0, 1]]),
            );
        }

        #[tokio::test]
        async fn r611_records_the_rated_game_version_pilots_result_and_both_ratings_and_ranks_before_and_after()
         {
            install_test_cards();
            let app =
                scenario(ScenarioOptions { ratings: Some((1200.0, 1000.0)), ..Default::default() }).await;
            record(&app, &[json!({ "type": "disconnectExpired", "player": "p1", "playerId": "p1" })]).await;
            let expected = rating_move(1200.0, 1000.0, 0.0);
            let games = fake_read(&app, |data| to_json(&data.tables.rated_games)).await;
            assert_eq!(games.as_array().map(Vec::len), Some(1));
            let game = &games[0];
            let patch = catalog_version();
            assert_match(
                game,
                &json!({
                    "id": MATCH_ID,
                    "kind": "match",
                    "seasonId": season_id_of(patch),
                    "patchVersion": patch,
                    "catalogVersion": catalog_version(),
                    "winnerSide": 1,
                    "reason": "disconnect",
                }),
            );
            assert_eq!(
                map(&game["sides"], |side| json!([side["profileId"], side["botId"], side["pilot"]])),
                json!([[A, null, "human"], [B, null, "human"]]),
            );
            assert_eq!(
                map(&game["sides"], |side| json!([side["before"]["rating"], side["after"]["rating"]])),
                json!([[1200.0, expected.0], [1000.0, expected.1]]),
            );
            assert_eq!(
                map(&game["sides"], |side| side["rankAfter"]["tier"].clone()),
                json!(["raisin", "raisin"])
            );
        }
    }

    mod the_reaper_9_5_r112 {
        use super::*;

        #[tokio::test]
        async fn resolves_a_match_past_its_ceiling_as_a_draw_and_leaves_both_ratings_unchanged_r112() {
            install_test_cards();
            let app = scenario(ScenarioOptions {
                ratings: Some((1200.0, 1000.0)),
                started_offset_ms: Some(PAST_CEILING_MS),
                ..Default::default()
            })
            .await;
            let started_at = now_ms() - PAST_CEILING_MS;
            assert!(match_ceiling_at(started_at) < now_ms());

            assert_eq!(reap(&app).await, vec![MATCH_ID.to_owned()]);

            let results = fake_read(&app, |data| to_json(&data.tables.results)).await;
            let row = &results[0];
            // R112: "records `turns = 0` and leaves both ratings unchanged".
            assert_eq!(row["turns"], json!(0));
            assert_eq!(row["ratingBefore"], json!([1200.0, 1000.0]));
            expect_one_ending(
                &app,
                Ending { winner: None, reason: "match-ceiling", rating_after: (1200.0, 1000.0) },
            )
            .await;
            assert!(!app.matches.has(MATCH_ID));
        }

        /// R768: the reaper reads no state, so it has no final hash to write.
        #[tokio::test]
        async fn r768_the_reaper_records_no_final_hash() {
            install_test_cards();
            let app =
                scenario(ScenarioOptions { started_offset_ms: Some(PAST_CEILING_MS), ..Default::default() })
                    .await;
            assert_eq!(reap(&app).await, vec![MATCH_ID.to_owned()]);
            let row = match_row(&app, MATCH_ID).await;
            assert_eq!(row["status"], "finished");
            assert!(row.get("finalHash").is_none());
        }

        /// R833000: if the result write never landed (R1437), the reaper folds the log and records it.
        #[tokio::test]
        async fn r833000_reaped_terminal_log_records_the_real_win() {
            install_test_cards();
            let app = scenario(ScenarioOptions {
                ratings: Some((1200.0, 1000.0)),
                started_offset_ms: Some(PAST_CEILING_MS),
                ..Default::default()
            })
            .await;
            paired_tickets(&app, "bo1").await;
            let (first, second) = seats();
            append_log(&app, &p1_plays_log(&(first.deck, second.deck), "test-lethal")).await;
            let (_, turns) = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);

            assert_eq!(reap(&app).await, vec![MATCH_ID.to_owned()]);

            let (win, loss) = rating_move(1200.0, 1000.0, 1.0);
            expect_one_ending(
                &app,
                Ending { winner: Some(A), reason: "hero-death", rating_after: (win, loss) },
            )
            .await;
            let results = fake_read(&app, |data| to_json(&data.tables.results)).await;
            assert_eq!(results[0]["turns"], json!(turns));
            assert_eq!(results[0]["ratingBefore"], json!([1200.0, 1000.0]));
            assert!(match_row(&app, MATCH_ID).await["finalHash"].is_string());
            let records = fake_read(&app, |data| to_json(&data.tables.game_records)).await;
            assert_eq!(records.as_array().map(Vec::len), Some(1));
            assert_eq!(records[0]["id"], MATCH_ID);
            assert!(!app.matches.has(MATCH_ID));
        }

        /// R833000: a log that does not end is R112's stalled match: the ceiling draw, `turns = 0`, no hash
        /// and no game record.
        #[tokio::test]
        async fn r833000_reaped_unfinished_log_still_draws_the_ceiling() {
            install_test_cards();
            let app = scenario(ScenarioOptions {
                ratings: Some((1200.0, 1000.0)),
                started_offset_ms: Some(PAST_CEILING_MS),
                ..Default::default()
            })
            .await;
            paired_tickets(&app, "bo1").await;
            append_log(
                &app,
                &[
                    json!({ "type": "setAutoEndTurn", "enabled": false, "playerId": "p1" }),
                    json!({ "type": "setAutoEndTurn", "enabled": false, "playerId": "p2" }),
                ],
            )
            .await;

            assert_eq!(reap(&app).await, vec![MATCH_ID.to_owned()]);

            expect_one_ending(
                &app,
                Ending { winner: None, reason: "match-ceiling", rating_after: (1200.0, 1000.0) },
            )
            .await;
            let results = fake_read(&app, |data| to_json(&data.tables.results)).await;
            assert_eq!(results[0]["turns"], json!(0));
            assert!(match_row(&app, MATCH_ID).await.get("finalHash").is_none());
            assert_eq!(fake_read(&app, |data| to_json(&data.tables.game_records)).await, json!([]));
        }

        /// R833000, R677: credited by who plays each seat as the log ends: a Glitch's swap left A in p2, so
        /// p1's concede is A's win.
        #[tokio::test]
        async fn r833000_reaped_log_after_a_seat_swap_credits_the_account_now_in_the_seat() {
            install_test_cards();
            let app = scenario(ScenarioOptions {
                ratings: Some((1200.0, 1000.0)),
                started_offset_ms: Some(PAST_CEILING_MS),
                ..Default::default()
            })
            .await;
            let decks = deal_p1(&app, TEST_GLITCH_SWAP).await;
            let mut log = p1_plays_log(&decks, TEST_GLITCH_SWAP);
            log.push(json!({ "type": "concede", "playerId": "p1" }));
            append_log(&app, &log).await;

            assert_eq!(reap(&app).await, vec![MATCH_ID.to_owned()]);

            let results = fake_read(&app, |data| to_json(&data.tables.results)).await;
            assert_eq!(results.as_array().map(Vec::len), Some(1));
            assert_eq!(results[0]["reason"], "concede");
            assert_eq!(results[0]["winnerProfileId"], A);
            assert_eq!(results[0]["players"], json!([B, A]));
            let (win, loss) = rating_move(1200.0, 1000.0, 1.0);
            assert_eq!(profile(&app, A).await["rating"], json!(win));
            assert_eq!(profile(&app, B).await["rating"], json!(loss));
        }

        /// R833000, R679: a Glitch's void records nothing, so the reaper leaves it to R112's draw.
        #[tokio::test]
        async fn r833000_reaped_voided_log_still_draws_the_ceiling() {
            install_test_cards();
            let app =
                scenario(ScenarioOptions { started_offset_ms: Some(PAST_CEILING_MS), ..Default::default() })
                    .await;
            let decks = deal_p1(&app, TEST_GLITCH_VOID).await;
            append_log(&app, &p1_plays_log(&decks, TEST_GLITCH_VOID)).await;

            assert_eq!(reap(&app).await, vec![MATCH_ID.to_owned()]);

            expect_one_ending(
                &app,
                Ending { winner: None, reason: "match-ceiling", rating_after: (1000.0, 1000.0) },
            )
            .await;
        }

        /// R833000: a log whose fold refuses an action it holds does not reconstruct the game (§9.3), so no
        /// permanent result is written from it.
        #[tokio::test]
        async fn r833000_reaped_log_the_engine_refuses_still_draws_the_ceiling() {
            install_test_cards();
            let app =
                scenario(ScenarioOptions { started_offset_ms: Some(PAST_CEILING_MS), ..Default::default() })
                    .await;
            let (first, second) = seats();
            let mut log = p1_plays_log(&(first.deck, second.deck), "test-lethal");
            log.insert(2, json!({ "type": "endTurn", "playerId": "p2" }));
            append_log(&app, &log).await;

            assert_eq!(reap(&app).await, vec![MATCH_ID.to_owned()]);

            expect_one_ending(
                &app,
                Ending { winner: None, reason: "match-ceiling", rating_after: (1000.0, 1000.0) },
            )
            .await;
        }

        #[tokio::test]
        async fn leaves_a_match_that_has_not_reached_its_ceiling_alone() {
            install_test_cards();
            let app = scenario(ScenarioOptions::default()).await;
            assert_eq!(reap(&app).await, Vec::<String>::new());
            assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(0));
            assert!(app.matches.has(MATCH_ID));
        }

        #[tokio::test]
        async fn is_a_no_op_once_the_actor_has_already_recorded_the_ending() {
            install_test_cards();
            let (win, loss) = win_loss();
            let app =
                scenario(ScenarioOptions { started_offset_ms: Some(PAST_CEILING_MS), ..Default::default() })
                    .await;
            record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
            assert_eq!(reap(&app).await, Vec::<String>::new());
            expect_one_ending(&app, Ending { winner: Some(A), reason: "concede", rating_after: (win, loss) })
                .await;
        }

        #[tokio::test]
        async fn keeps_its_own_row_when_an_actor_reports_the_same_match_afterwards() {
            install_test_cards();
            let app = scenario(ScenarioOptions {
                ratings: Some((1200.0, 1000.0)),
                started_offset_ms: Some(PAST_CEILING_MS),
                ..Default::default()
            })
            .await;
            reap(&app).await;
            let late = to_json(&record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await);
            assert_eq!(late["reason"], "match-ceiling");
            expect_one_ending(
                &app,
                Ending { winner: None, reason: "match-ceiling", rating_after: (1200.0, 1000.0) },
            )
            .await;
        }
    }

    mod a_game_of_a_conquest_series_r262_r263 {
        use super::*;

        const SERIES_ID: &str = "series-1";

        /// A trio whose decks are named after their owner and slot, from the scripted filler deck.
        fn trio(owner: &str) -> Value {
            let deck = |slot: i64| json!({ "name": format!("{owner} {slot}"), "cards": fake_deck(&[]) });
            json!({ "name": owner, "decks": [deck(0), deck(1), deck(2)] })
        }

        async fn series_row(app: &App) -> SeriesRow {
            match store!(app, |t| t.series_get(SERIES_ID)) {
                Some(series) => series,
                None => panic!("the series is gone"),
            }
        }

        /// The picks a side still owes, then the game started as the pick route starts it. A side whose
        /// last deck was picked for it (R332) is not asked.
        async fn play_next(app: &Arc<App>, slots: [i64; 2]) -> SeriesRow {
            let now = now_ms();
            let mut row = series_row(app).await;
            for (index, seat) in [PlayerId::P1, PlayerId::P2].into_iter().enumerate() {
                let view = to_json(&row);
                if view["status"] != "picking" || !view["sides"][index]["pick"].is_null() {
                    continue;
                }
                let next = pick_deck(&row, seat, int(slots[index]), now, None).expect("the pick applies");
                let _ = store!(app, |t| t.series_update(&next));
                row = next;
            }
            ensure_series_game(app, &row).await.expect("the game starts");
            row
        }

        async fn finish(app: &Arc<App>, winner: &str) {
            let series = series_row(app).await;
            let match_id = to_json(&series)["nextMatchId"].as_str().unwrap_or_default().to_owned();
            let started = started_seats(app, &match_id).await;
            let outcome = if winner == "draw" {
                TerminalOutcome { winner: Winner::Draw, reason: GameOverReason::DrawAccepted }
            } else {
                let player = [&started.0, &started.1]
                    .into_iter()
                    .map(to_json)
                    .find(|seat| seat["profileId"] == winner)
                    .map(|seat| seat["player"].clone())
                    .unwrap_or(json!("p1"));
                let winner: Winner = serde_json::from_value(player).expect("a seat");
                TerminalOutcome { winner, reason: GameOverReason::HeroDeath }
            };
            record_result(
                app,
                RecordResultInput {
                    match_id,
                    seats: started,
                    outcome,
                    turns: 3,
                    at: now_ms(),
                    last_boards: None,
                    final_hash: None,
                    conduct: Vec::new(),
                },
            )
            .await
            .expect("the result is written");
        }

        async fn series_scenario() -> Arc<App> {
            let app = test_app().await;
            fresh_store(&app).await;
            seed_profile(&app, json!({ "id": A, "rating": 1200.0 })).await;
            seed_profile(&app, json!({ "id": B, "rating": 1000.0 })).await;
            let input: NewSeriesInput = serde_json::from_value(json!({
                "seriesId": SERIES_ID,
                "firstMatchId": MATCH_ID,
                "sides": [
                    { "profileId": A, "trio": trio("a") },
                    { "profileId": B, "trio": trio("b") },
                ],
                "seedBase": "seed",
                "catalogVersion": catalog_version(),
                "ranked": true,
            }))
            .expect("a NewSeriesInput");
            let mut tx = app.db.begin(None).await.expect("store.tx");
            start_series(&app, input, &mut tx).await.expect("the series starts");
            tx.commit().await.expect("the series commits");
            play_next(&app, [0, 0]).await;
            app
        }

        async fn ratings(app: &App) -> Value {
            json!([profile(app, A).await["rating"], profile(app, B).await["rating"]])
        }

        #[tokio::test]
        async fn r262_a_series_games_row_leaves_both_ratings_unchanged_and_the_series_records_the_game_in_the_same_write()
         {
            install_test_cards();
            let (logs, _logging) = Logs::capture();
            let app = series_scenario().await;
            let row = to_json(&record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await);

            assert_match(
                &row,
                &json!({
                    "winnerProfileId": A,
                    "reason": "concede",
                    "ratingBefore": [1200.0, 1000.0],
                    "ratingAfter": [1200.0, 1000.0],
                }),
            );
            assert_eq!(ratings(&app).await, json!([1200.0, 1000.0]));
            let series = to_json(&series_row(&app).await);
            assert_eq!(series["status"], "picking");
            assert_match(
                &series["games"][0],
                &json!({ "matchId": MATCH_ID, "winner": "p1", "reason": "concede" }),
            );
            assert_eq!(map(&series["sides"], |side| side["wins"].clone()), json!([1, 0]));
            assert!(profile(&app, A).await["inMatchId"].is_null());
            assert_eq!(match_row(&app, MATCH_ID).await["status"], "finished");
            let ended = logs.find("match.ended").expect("the result logs match.ended");
            assert!(ended.contains("unchanged"), "{ended}");
            assert!(ended.contains(SERIES_ID), "{ended}");
        }

        #[tokio::test]
        async fn r263_the_reapers_ceiling_draw_counts_for_neither_side_and_a_next_game_both_sides_last_decks_begin_is_started_r332()
         {
            install_test_cards();
            let app = series_scenario().await;
            finish(&app, A).await;
            play_next(&app, [1, 0]).await;
            finish(&app, B).await;
            play_next(&app, [1, 1]).await;
            finish(&app, A).await;
            play_next(&app, [2, 1]).await;
            finish(&app, B).await;
            let game5 = to_json(&series_row(&app).await);
            assert_eq!(game5["status"], "playing");
            let game5_id = game5["nextMatchId"].as_str().unwrap_or_default().to_owned();
            assert_match(&game5["games"][4], &json!({ "gameNo": 5, "slots": [2, 2] }));

            // The row has the real ceiling (R79), so game 5's actor is stopped, as a crashed one would be,
            // and its ceiling moved to 0: the reaper is for a match nobody answers for.
            app.matches.stop(&game5_id).await;
            let clocks = {
                let mut clocks = match_row(&app, &game5_id).await["clocks"].clone();
                clocks["ceilingAt"] = json!(0);
                serde_json::from_value::<MatchClocks>(clocks).expect("MatchClocks")
            };
            store!(&app, |t| t.matches_set_clocks(&game5_id, &clocks));
            assert_eq!(reap(&app).await, vec![game5_id.clone()]);
            let results = fake_read(&app, |data| to_json(&data.tables.results)).await;
            let reaped = results
                .as_array()
                .and_then(|rows| rows.iter().find(|result| result["matchId"] == game5_id.as_str()))
                .cloned()
                .unwrap_or(Value::Null);
            assert_match(
                &reaped,
                &json!({
                    "reason": "match-ceiling",
                    "turns": 0,
                    "ratingBefore": [1200.0, 1000.0],
                    "ratingAfter": [1200.0, 1000.0],
                }),
            );

            let series = to_json(&series_row(&app).await);
            assert_eq!(map(&series["sides"], |side| side["wins"].clone()), json!([2, 2]));
            assert_match(&series["games"][4], &json!({ "winner": "draw", "reason": "match-ceiling" }));
            assert_eq!(series["status"], "playing");
            assert_match(&series["games"][5], &json!({ "gameNo": 6, "slots": [2, 2], "first": "p2" }));
            let game6_id = series["nextMatchId"].as_str().unwrap_or_default().to_owned();
            let game6 = match_row(&app, &game6_id).await;
            assert_match(&game6, &json!({ "seed": "seed:6" }));
            assert_eq!(game6["players"], json!([B, A]));
            assert_eq!(profile(&app, B).await["inMatchId"], json!(game6_id));
            assert_eq!(ratings(&app).await, json!([1200.0, 1000.0]));
        }

        #[tokio::test]
        async fn r262_the_game_that_ends_the_series_moves_both_ratings_once_from_the_ratings_at_the_time_it_ends()
         {
            install_test_cards();
            let app = series_scenario().await;
            record(&app, &[json!({ "type": "concede", "playerId": "p2" })]).await;
            play_next(&app, [1, 1]).await;
            finish(&app, A).await;
            // Game 3: A's last deck is picked for A (R332); B picks, and A wins with every deck.
            let game3 = to_json(&play_next(&app, [2, 2]).await);
            assert_eq!(game3["games"][2]["slots"], json!([2, 2]));
            finish(&app, A).await;
            let expected = rating_move(1200.0, 1000.0, 1.0);
            assert_eq!(ratings(&app).await, json!([expected.0, expected.1]));
            assert_match(
                &to_json(&series_row(&app).await),
                &json!({
                    "status": "over",
                    "winner": "p1",
                    "endReason": "decided",
                    "ratingBefore": [1200.0, 1000.0],
                    "ratingAfter": [expected.0, expected.1],
                }),
            );
            let results = fake_read(&app, |data| to_json(&data.tables.results)).await;
            assert_eq!(results.as_array().map(Vec::len), Some(3));
            for result in results.as_array().into_iter().flatten() {
                assert_eq!(result["ratingAfter"], result["ratingBefore"]);
            }
        }
    }
}

/// Finished match log folded once before the transaction; quests and game record share it.
mod one_fold_per_result {
    use super::*;

    const SEED_SEARCH: usize = 5_000;
    const COMMIT: &str = "0123abcdef";

    /// A match `MATCH_ID` between A and B, never started by an actor, whose log has both mulligans keep the
    /// whole hand, p1 play each of `cards` and `conceder` concede.
    async fn gated_match(ranked: bool, cards: &[&str], conceder: &str) -> Arc<App> {
        let app = scenario(ScenarioOptions {
            started_offset_ms: Some(0),
            ranked: Some(ranked),
            commit: Some(COMMIT),
            ..Default::default()
        })
        .await;
        paired_tickets(&app, "bo1").await;
        let decks = (fake_deck(cards), fake_deck(&[]));
        let seed = (0..SEED_SEARCH)
            .map(|k| format!("one-fold-{k}"))
            .find(|seed| {
                let opening = begun_game(seed, decks.clone());
                cards.iter().all(|card| hand_card(&opening, PlayerId::P1, card).is_some())
            })
            .expect("a seed that deals every card to p1");
        {
            let mut data = fake_ref(&app).lock().await;
            let row = &mut data.tables.matches[0];
            row.seed = seed.clone();
            row.decks.0 = decks.0.clone();
        }
        append_log(&app, &concede_log(&seed, &decks, cards, conceder)).await;
        app
    }

    fn concede_log(
        seed: &str,
        decks: &(Vec<String>, Vec<String>),
        cards: &[&str],
        conceder: &str,
    ) -> Vec<Value> {
        let opening = begun_game(seed, decks.clone());
        let mut log = vec![
            json!({ "type": "mulligan", "keep": hand_ids(&opening, PlayerId::P1), "playerId": "p1" }),
            json!({ "type": "mulligan", "keep": hand_ids(&opening, PlayerId::P2), "playerId": "p2" }),
        ];
        for card in cards {
            let played = hand_card(&opening, PlayerId::P1, card).expect("the card is dealt to p1");
            log.push(json!({ "type": "play", "instanceId": played, "playerId": "p1" }));
        }
        log.push(json!({ "type": "concede", "playerId": conceder }));
        log
    }

    fn conceded(match_id: &str, seats: (MatchSeat, MatchSeat), winner: Winner) -> RecordResultInput {
        RecordResultInput {
            match_id: match_id.to_owned(),
            seats,
            outcome: TerminalOutcome { winner, reason: GameOverReason::Concede },
            turns: 1,
            at: now_ms(),
            last_boards: None,
            final_hash: None,
            conduct: Vec::new(),
        }
    }

    async fn folds_of(gate: &FoldGate, app: &Arc<App>, input: RecordResultInput) -> usize {
        let before = gate.passes();
        record_result(app, input).await.expect("the result is written");
        gate.passes() - before
    }

    /// Makes profile `id` a ladder bot (R1451).
    async fn make_bot(app: &App, id: &str) {
        let mut data = fake_ref(app).lock().await;
        for profile in data.tables.profiles.iter_mut().filter(|profile| profile.id == id) {
            profile.kind = ProfileKind::Bot;
        }
    }

    #[tokio::test]
    async fn a_finished_match_is_folded_once_whatever_its_kind() {
        let (logs, _guard) = Logs::capture();
        let (gate, _release, _parked) = FoldGate::new();
        install_gated_test_cards(Arc::clone(&gate));
        for (kind, ranked, bot) in [
            ("between people", true, false),
            ("unranked", false, false),
            ("against a ladder bot", true, true),
        ] {
            let app = gated_match(ranked, &[TEST_FOLD_GATE], "p2").await;
            if bot {
                make_bot(&app, B).await;
            }
            let seats = started_seats(&app, MATCH_ID).await;
            let folds = folds_of(&gate, &app, conceded(MATCH_ID, seats, Winner::P1)).await;
            assert_eq!(folds, 1, "a match {kind} was folded {folds} times");

            let records = fake_read(&app, |data| to_json(&data.tables.game_records)).await;
            let records = records.as_array().expect("a list");
            if !ranked {
                // R10638000: conceded too early to count.
                assert!(records.is_empty(), "a match {kind} files nothing");
                let left_out = fake_read(&app, |data| to_json(&data.tables.uncounted_games)).await;
                assert_eq!(left_out, json!({ MATCH_ID: "early" }));
                continue;
            }
            assert_eq!(records.len(), 1, "a match {kind} files its game");
            assert_eq!(records[0]["game"]["reason"], "concede");
            let pilots = if bot {
                json!({ "p1": "human", "p2": "ai" })
            } else {
                json!({ "p1": "human", "p2": "human" })
            };
            assert_eq!(records[0]["pilots"], pilots, "a match {kind}");
        }
        assert!(logs.find("quests.game.unread").is_none());
    }

    #[tokio::test]
    async fn a_bot_game_after_a_glitch_swap_files_the_bot_on_the_seat_it_ended_in_from_the_one_fold() {
        let (gate, _release, _parked) = FoldGate::new();
        install_gated_test_cards(Arc::clone(&gate));
        let app = gated_match(true, &[TEST_FOLD_GATE, TEST_GLITCH_SWAP], "p1").await;
        make_bot(&app, B).await;
        // The swap moved B to engine seat p1 and A to p2, as the actor credits them (R677); p1 conceded, so
        // the account now in p2 won.
        let mut seats = started_seats(&app, MATCH_ID).await;
        std::mem::swap(&mut seats.0.profile_id, &mut seats.1.profile_id);

        let folds = folds_of(&gate, &app, conceded(MATCH_ID, seats, Winner::P2)).await;
        assert_eq!(folds, 1, "the match was folded {folds} times");

        let records = fake_read(&app, |data| to_json(&data.tables.game_records)).await;
        let records = records.as_array().expect("a list");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["pilots"], json!({ "p1": "ai", "p2": "human" }));
    }

    /// Freezes the match's loadouts with a bot token on the seats `automated` names (R7859002).
    async fn freeze_automated(app: &App, automated: (bool, bool)) {
        let loadout = |automated: bool| -> Loadout {
            from(json!({
                "seat": {
                    "table": "table-felt", "field": "field-none", "cardBack": "card-back-standard",
                    "foil": "foil-none", "finish": "finish-plain", "border": "border-standard",
                },
                "cards": [],
                "automated": automated,
            }))
        };
        let mut data = fake_ref(app).lock().await;
        data.tables.matches[0].loadouts = Some((loadout(automated.0), loadout(automated.1)));
    }

    /// The one record a conceded match leaves: p1 concedes, credited to `seats`.
    async fn filed(app: &Arc<App>, seats: (MatchSeat, MatchSeat)) -> Value {
        record_result(app, conceded(MATCH_ID, seats, Winner::P2)).await.expect("the result is written");
        let records = fake_read(app, |data| to_json(&data.tables.game_records)).await;
        let records = records.as_array().expect("a list");
        assert_eq!(records.len(), 1, "one game filed");
        records[0].clone()
    }

    #[tokio::test]
    async fn r8803000_a_token_seat_after_a_swap_is_ai_where_it_ended() {
        install_test_cards();
        let app = gated_match(true, &[TEST_GLITCH_SWAP], "p1").await;
        freeze_automated(&app, (false, true)).await;
        // R677: the swap credits B's account to p1, whichever way round the pair is given.
        let mut seats = started_seats(&app, MATCH_ID).await;
        std::mem::swap(&mut seats.0.profile_id, &mut seats.1.profile_id);
        let record = filed(&app, (seats.1, seats.0)).await;
        assert_eq!(record["pilots"], json!({ "p1": "ai", "p2": "human" }));
    }

    #[tokio::test]
    async fn r8803000_an_account_deleted_mid_match_is_not_read_as_a_swap() {
        install_test_cards();
        let app = gated_match(true, &[], "p1").await;
        freeze_automated(&app, (true, false)).await;
        let seats = started_seats(&app, MATCH_ID).await;
        // What a deletion leaves of the seat in the row (`on delete set null`).
        fake_ref(&app).lock().await.tables.matches[0].players.0.clear();
        let record = filed(&app, seats).await;
        assert_eq!(record["pilots"], json!({ "p1": "ai", "p2": "human" }));
    }

    #[tokio::test]
    async fn r8803000_only_a_ladder_bot_files_an_ai_generation() {
        install_test_cards();
        let generation = jackioh_ai::ai_generation().expect("this build's AI generation");
        for (against, ladder_bot, pilots, build) in [
            ("a person", false, json!({ "p1": "ai", "p2": "human" }), json!({ "commit": COMMIT })),
            (
                "a ladder bot",
                true,
                json!({ "p1": "ai", "p2": "ai" }),
                json!({ "commit": COMMIT, "aiGeneration": generation }),
            ),
        ] {
            let app = gated_match(true, &[], "p1").await;
            freeze_automated(&app, (true, false)).await;
            if ladder_bot {
                make_bot(&app, B).await;
            }
            let seats = started_seats(&app, MATCH_ID).await;
            let record = filed(&app, seats).await;
            assert_eq!(record["pilots"], pilots, "a token against {against}");
            assert_eq!(record["build"], build, "a token against {against}");
        }
    }

    #[tokio::test]
    async fn a_write_retried_on_a_duplicate_folds_the_log_once() {
        let (gate, _release, _parked) = FoldGate::new();
        install_gated_test_cards(Arc::clone(&gate));
        let app = gated_match(true, &[TEST_FOLD_GATE], "p2").await;
        let collided = Arc::new(AtomicBool::new(false));
        {
            let first_insert = collided.clone();
            fake_ref(&app).lock().await.on_call =
                Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    if method != "results.insert" || first_insert.swap(true, Ordering::SeqCst) {
                        return Ok(());
                    }
                    Err(StoreError::Duplicate(MATCH_ID.to_owned()))
                }));
        }
        let seats = started_seats(&app, MATCH_ID).await;

        let folds = folds_of(&gate, &app, conceded(MATCH_ID, seats, Winner::P1)).await;
        assert!(collided.load(Ordering::SeqCst), "the first insert collided");
        assert_eq!(folds, 1, "the retry folded the log again: {folds} folds");
        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(1));
    }

    #[tokio::test]
    async fn a_log_that_reaches_no_result_still_writes_the_result_and_logs_what_it_did() {
        let (logs, _guard) = Logs::capture();
        install_test_cards();
        let app = gated_match(true, &[], "p2").await;
        fake_ref(&app).lock().await.tables.match_actions.pop();
        let seats = started_seats(&app, MATCH_ID).await;

        record_result(&app, conceded(MATCH_ID, seats, Winner::P1))
            .await
            .expect("the result is written all the same");

        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(1));
        assert_eq!(fake_read(&app, |data| to_json(&data.tables.game_records)).await, json!([]));
        assert!(logs.find("quests.game.unread").is_some(), "the quests count the attacks alone");
        assert!(logs.find("game.record.unfinished").is_some(), "the game record logs it as it did");
        assert!(logs.find("game.recorded").is_none());
    }

    /// A plain `#[tokio::test]` runtime, as `tests/actor/long_fold.rs`: the fold parks on the blocking pool.
    #[tokio::test]
    async fn a_parked_fold_holds_back_no_other_rated_result() {
        let (gate, release, parked) = FoldGate::new();
        install_gated_test_cards(Arc::clone(&gate));
        let app = gated_match(true, &[TEST_FOLD_GATE], "p2").await;
        let (c, d) = ("profile-c", "profile-d");
        for id in [c, d] {
            seed_profile(&app, json!({ "id": id, "rating": 1000.0, "inMatchId": "match-2" })).await;
        }
        let started_at = now_ms();
        let decks = (fake_deck(&[]), fake_deck(&[]));
        let second: MatchRow = serde_json::from_value(json!({
            "id": "match-2",
            "seed": "seed-2",
            "players": [c, d],
            "decks": [decks.0, decks.1],
            "catalogVersion": catalog_version(),
            "ranked": true,
            "status": "live",
            "createdAt": started_at,
            "finishedAt": null,
            "clocks": to_json(&initial_clocks(started_at)),
        }))
        .expect("a MatchRow");
        store!(&app, |t| t.matches_create(&second));
        append_log_for(&app, "match-2", &concede_log("seed-2", &decks, &[], "p2")).await;
        let first_seats = started_seats(&app, MATCH_ID).await;
        let second_seats = started_seats(&app, "match-2").await;
        gate.arm();

        let first = record_result(&app, conceded(MATCH_ID, first_seats, Winner::P1));
        let probe = async {
            tokio::time::timeout(FOLD_GATE_WAIT, parked)
                .await
                .expect("the fold parks in time")
                .expect("the fold reports it parked");
            let result = record_result(&app, conceded("match-2", second_seats, Winner::P1)).await;
            gate.note("result");
            release.send(()).expect("the fold still waits");
            result
        };
        let (first, second) = tokio::join!(first, probe);

        assert_eq!(gate.order(), vec!["result", "fold"], "the second result waited for the first one's fold");
        first.expect("the first result is written");
        second.expect("the second result is written");
        assert_eq!(fake_read(&app, |data| json!(data.tables.results.len())).await, json!(2));
    }
}
