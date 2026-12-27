//! §17.8, §17.9: the puzzle routes (`src/puzzles/`, migration 0124; issue #8356): the pick and its serve check
//! (R8356000), verified attempts (R8356001), shown ratings (R8356002) and who may call them (R8356004).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use jackioh_engine::wire::{Action, ActionBody, PlayerId};
use jackioh_run::config::PUZZLE_LOG_MAX_ACTIONS;
use jackioh_run::puzzle::{Generated, GoalFamily, Refused, Tier};
use jackioh_server::app::App;
use jackioh_server::config::{
    PUZZLE_GENERATE_PER_PASS, PUZZLE_GUEST_PER_HOUR, PUZZLE_LOG_MAX_BYTES, PUZZLE_MIN_MS_PER_ACTION,
    PUZZLE_PLAYER_START_RATING, PUZZLE_POOL_ACCOUNT_LOW_WATER, PUZZLE_POOL_TIER_MAX,
};
use jackioh_server::puzzles::PuzzleRow;
use jackioh_server::puzzles::pool::pass;
use serde_json::{Value, json};

use crate::support::common::{bot_call, code_is, mint_bot};
use crate::support::deps::{
    TestAppOptions, call, call_with_key, empty_test_app, json_request, record_logs, send, test_app_with,
};
use crate::support::engine::install_panicking_plays;
use crate::support::puzzles::{
    SPELL, bucket_middles, ids_of, line_of, seed, seed_puzzle, solved_puzzle, spell_puzzle, stock,
    stub_generated, tried,
};
use crate::support::store::{Account, account, advance, fail_on, fake_lock, q, stop_failing};

const NEXT_EASY: &str = "/api/puzzles/next?tier=easy";
const ATTEMPTS: &str = "/api/puzzles/attempts";
/// Long enough that no attempt in these tests is too fast, by the client's clock or the server's.
const THINKING_MS: i64 = 60_000;

async fn solver() -> (Arc<App>, Account) {
    let app = empty_test_app().await;
    let who = account(&app, 1, "Solver").await;
    (app, who)
}

async fn next(app: &Arc<App>, token: Option<&str>) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", NEXT_EASY, token, Value::Null).await;
    (status, body)
}

async fn next_id(app: &Arc<App>, who: &Account) -> String {
    let (status, body) = next(app, Some(&who.token)).await;
    assert_eq!(status, 200, "{body}");
    body["puzzle"]["id"].as_str().expect("a puzzle id").to_string()
}

fn attempt_body(row: &PuzzleRow, solve: bool, client_ms: i64) -> Value {
    let log = if solve { line_of(&row.puzzle) } else { Vec::new() };
    json!({ "puzzleId": row.puzzle.id, "mode": "infinite", "log": log, "clientMs": client_ms })
}

async fn attempt(app: &Arc<App>, token: Option<&str>, body: Value) -> (u16, Value) {
    let (status, _, answer) = call(app, "POST", ATTEMPTS, token, body).await;
    (status, answer)
}

async fn stored(app: &App, id: &str) -> PuzzleRow {
    q!(app, puzzles_get(id)).expect("the puzzle is stored")
}

#[tokio::test]
async fn r8356000_a_served_puzzle_never_carries_its_solution() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-hidden", Tier::Easy, 950.0).await;
    for token in [Some(who.token.as_str()), None] {
        let (status, body) = next(&app, token).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["puzzle"]["id"], json!(row.puzzle.id));
        assert!(body["puzzle"]["position"].is_object(), "{body}");
        let text = body.to_string();
        for never in ["solution", "finalHash", "\"log\""] {
            assert!(!text.contains(never), "{never} in {text}");
        }
    }
}

#[tokio::test]
async fn r8356000_next_never_repeats_an_attempted_puzzle_and_keeps_to_the_band() {
    tokio::time::pause();
    let (app, who) = solver().await;
    // A new player's 1000 is Easy's top (400 to 1000).
    let near = seed(&app, "puzzle-near", Tier::Easy, 950.0).await;
    let far = seed(&app, "puzzle-far", Tier::Easy, 900.0).await;
    seed(&app, "puzzle-under-the-band", Tier::Easy, 399.0).await;
    seed(&app, "puzzle-medium", Tier::Medium, 1000.0).await;
    assert_eq!(next_id(&app, &who).await, near.puzzle.id);
    // Asked again before an attempt, the same puzzle: a reload skips nothing.
    assert_eq!(next_id(&app, &who).await, near.puzzle.id);
    advance(THINKING_MS).await;
    // Solved, so the player's rating rises past the band's top and stays clamped to it.
    let (status, _) = attempt(&app, Some(&who.token), attempt_body(&near, true, THINKING_MS)).await;
    assert_eq!(status, 200);
    assert_eq!(next_id(&app, &who).await, far.puzzle.id);
    advance(THINKING_MS).await;
    let (status, _) = attempt(&app, Some(&who.token), attempt_body(&far, true, THINKING_MS)).await;
    assert_eq!(status, 200);
    let (status, body) = next(&app, Some(&who.token)).await;
    assert_eq!(status, 503, "{body}");
    assert!(code_is(&body, "unavailable"), "{body}");
    let (status, _, body) =
        call(&app, "GET", "/api/puzzles/next?tier=hallOfFame", Some(&who.token), Value::Null).await;
    assert_eq!(status, 400, "{body}");
}

#[tokio::test]
async fn r8367001_next_picks_the_nearest_however_far_off_it_is_rated() {
    let (app, who) = solver().await;
    seed(&app, "puzzle-b", Tier::Easy, 900.0).await;
    seed(&app, "puzzle-a", Tier::Easy, 900.0).await;
    seed(&app, "puzzle-low", Tier::Easy, 849.0).await;
    // Ties go by id.
    assert_eq!(next_id(&app, &who).await, "puzzle-a");
    // Easy's puzzles are mostly rated near its floor, far under a new player's 1000.
    let stocked = empty_test_app().await;
    let lone = account(&stocked, 2, "Lone").await;
    seed(&stocked, "puzzle-floor", Tier::Easy, 410.0).await;
    seed(&stocked, "puzzle-low", Tier::Easy, 508.0).await;
    assert_eq!(next_id(&stocked, &lone).await, "puzzle-low");
}

#[tokio::test]
async fn r8367001_a_guest_is_served_near_the_start_first_and_else_anywhere_in_the_band() {
    let app = empty_test_app().await;
    seed(&app, "puzzle-low", Tier::Easy, 508.0).await;
    let (status, body) = next(&app, None).await;
    assert_eq!((status, &body["puzzle"]["id"]), (200, &json!("puzzle-low")), "{body}");
    seed(&app, "puzzle-near", Tier::Easy, 950.0).await;
    for _ in 0..8 {
        let (status, body) = next(&app, None).await;
        assert_eq!((status, &body["puzzle"]["id"]), (200, &json!("puzzle-near")), "{body}");
    }
}

/// The pool's generator for a pass these tests run: a puzzle of every seed.
fn every_seed(seed: &str, tier: Tier, _family: GoalFamily, _version: &str) -> Result<Generated, Refused> {
    stub_generated(seed, tier)
}

/// Every pooled tier at its ceiling, so a pass generates only for a marked one; Easy's ids.
async fn full_pool(app: &App) -> Vec<String> {
    for tier in [Tier::Medium, Tier::Hard] {
        stock(app, tier, PUZZLE_POOL_TIER_MAX, &bucket_middles(tier)).await;
    }
    stock(app, Tier::Easy, PUZZLE_POOL_TIER_MAX, &bucket_middles(Tier::Easy)).await
}

#[tokio::test]
async fn r9411000_a_player_with_few_left_marks_the_tier_while_still_served() {
    let (app, who) = solver().await;
    let easy = full_pool(&app).await;
    let low_water = usize::try_from(PUZZLE_POOL_ACCOUNT_LOW_WATER).expect("a count");
    let (done, left) = easy.split_at(easy.len() - low_water);
    tried(&app, &who.id, done).await;
    next_id(&app, &who).await;
    assert_eq!(pass(&app, every_seed).await.expect("a pass").made, 0);

    // One fewer than the constant, and still served.
    tried(&app, &who.id, &left[..1]).await;
    next_id(&app, &who).await;
    assert_eq!(pass(&app, every_seed).await.expect("a pass").made, PUZZLE_GENERATE_PER_PASS);
    assert_eq!(ids_of(&app, Tier::Easy).await.len(), easy.len() + PUZZLE_GENERATE_PER_PASS);
}

#[tokio::test]
async fn r9411000_a_guest_never_marks_a_tier() {
    let app = empty_test_app().await;
    // No Medium puzzle at all: a guest's 503.
    let (status, _, body) = call(&app, "GET", "/api/puzzles/next?tier=medium", None, Value::Null).await;
    assert_eq!(status, 503, "{body}");
    // Easy full, one of its puzzles near the start: a guest draws from that one alone, and is served.
    stock(&app, Tier::Easy, PUZZLE_POOL_TIER_MAX - 1, &[405.0]).await;
    stock(&app, Tier::Easy, 1, &[950.0]).await;
    let (status, body) = next(&app, None).await;
    assert_eq!(status, 200, "{body}");
    for tier in [Tier::Medium, Tier::Hard] {
        stock(&app, tier, PUZZLE_POOL_TIER_MAX, &bucket_middles(tier)).await;
    }
    assert_eq!(pass(&app, every_seed).await.expect("a pass").made, 0);
}

#[tokio::test]
async fn r8356000_the_serve_check_retires_a_tampered_puzzle_and_serves_the_next() {
    let (app, who) = solver().await;
    let mut tampered = solved_puzzle("puzzle-tampered", Tier::Easy);
    if let Some(solution) = tampered.solution.as_mut() {
        solution.log.clear();
    }
    seed_puzzle(&app, tampered, 990.0).await;
    let good = seed(&app, "puzzle-good", Tier::Easy, 950.0).await;
    assert_eq!(next_id(&app, &who).await, good.puzzle.id);
    let retired = stored(&app, "puzzle-tampered").await;
    assert!(retired.retired_at.is_some(), "{retired:?}");
    assert_eq!(retired.retired_reason.as_deref(), Some("rules_changed"));
    // A guest's pick never meets it either.
    let (status, body) = next(&app, None).await;
    assert_eq!((status, body["puzzle"]["id"].clone()), (200, json!(good.puzzle.id)));
}

#[tokio::test]
async fn r8356000_a_puzzle_whose_serve_check_panics_is_retired_and_the_next_served() {
    let logs = record_logs();
    let (app, who) = solver().await;
    seed_puzzle(&app, spell_puzzle("puzzle-panics", Tier::Easy), 990.0).await;
    let good = seed(&app, "puzzle-good", Tier::Easy, 950.0).await;
    // The engine changed under the stored line: folding its Spell panics now.
    let runs = Arc::new(AtomicUsize::new(0));
    install_panicking_plays(&[SPELL.to_string()], Arc::clone(&runs));
    assert_eq!(next_id(&app, &who).await, good.puzzle.id);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let retired = stored(&app, "puzzle-panics").await;
    assert!(retired.retired_at.is_some(), "{retired:?}");
    assert_eq!(retired.retired_reason.as_deref(), Some("rules_changed"));
    let warned = logs.named("puzzles.check.panicked");
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0].data["data"]["puzzle"], json!("puzzle-panics"));
    // Asked again, it is met no more.
    assert_eq!(next_id(&app, &who).await, good.puzzle.id);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn r8356000_a_changed_hash_is_stored() {
    let (app, who) = solver().await;
    let mut puzzle = solved_puzzle("puzzle-rehashed", Tier::Easy);
    let real = puzzle.solution.as_ref().expect("a solution").final_hash.clone();
    if let Some(solution) = puzzle.solution.as_mut() {
        solution.final_hash = "a-hash-from-an-older-build".to_string();
    }
    seed_puzzle(&app, puzzle, 950.0).await;
    assert_eq!(next_id(&app, &who).await, "puzzle-rehashed");
    let row = stored(&app, "puzzle-rehashed").await;
    assert!(row.retired_at.is_none(), "{row:?}");
    assert_eq!(row.puzzle.solution.map(|solution| solution.final_hash), Some(real));
}

/// From here on, a fold of `spell_puzzle`'s line panics and is counted.
fn count_folds() -> Arc<AtomicUsize> {
    let runs = Arc::new(AtomicUsize::new(0));
    install_panicking_plays(&[SPELL.to_string()], Arc::clone(&runs));
    runs
}

#[tokio::test]
async fn r9315000_a_second_serve_of_an_unchanged_puzzle_folds_nothing() {
    let (app, who) = solver().await;
    seed_puzzle(&app, spell_puzzle("puzzle-once", Tier::Easy), 950.0).await;
    assert_eq!(next_id(&app, &who).await, "puzzle-once");
    let runs = count_folds();
    assert_eq!(next_id(&app, &who).await, "puzzle-once");
    let (status, body) = next(&app, None).await;
    assert_eq!((status, &body["puzzle"]["id"]), (200, &json!("puzzle-once")), "{body}");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert!(stored(&app, "puzzle-once").await.retired_at.is_none());
}

#[tokio::test]
async fn r9315000_a_moved_rating_or_hash_is_no_new_puzzle() {
    let (app, who) = solver().await;
    let puzzle = spell_puzzle("puzzle-moved", Tier::Easy);
    let real = puzzle.solution.as_ref().expect("a solution").final_hash.clone();
    seed_puzzle(&app, puzzle, 950.0).await;
    assert_eq!(next_id(&app, &who).await, "puzzle-moved");
    let runs = count_folds();
    for held in &mut fake_lock(&app).await.tables.puzzles.puzzles {
        // As the Postgres store reads it, where the puzzle's rating is its live one.
        held.puzzle.rating += 1;
        if let Some(solution) = held.puzzle.solution.as_mut() {
            solution.final_hash = "a-hash-from-elsewhere".to_string();
        }
    }
    assert_eq!(next_id(&app, &who).await, "puzzle-moved");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    let row = stored(&app, "puzzle-moved").await;
    assert_eq!(row.puzzle.solution.map(|solution| solution.final_hash), Some(real));
}

#[tokio::test]
async fn r9315000_changed_contents_are_checked_again() {
    let (app, who) = solver().await;
    seed(&app, "puzzle-edited", Tier::Easy, 990.0).await;
    let good = seed(&app, "puzzle-good", Tier::Easy, 950.0).await;
    assert_eq!(next_id(&app, &who).await, "puzzle-edited");
    for held in &mut fake_lock(&app).await.tables.puzzles.puzzles {
        if held.puzzle.id == "puzzle-edited"
            && let Some(solution) = held.puzzle.solution.as_mut()
        {
            solution.log.clear();
        }
    }
    assert_eq!(next_id(&app, &who).await, good.puzzle.id);
    let retired = stored(&app, "puzzle-edited").await;
    assert_eq!(retired.retired_reason.as_deref(), Some("rules_changed"), "{retired:?}");
}

#[tokio::test]
async fn r9315000_a_new_app_checks_every_puzzle_again() {
    let (app, who) = solver().await;
    seed_puzzle(&app, spell_puzzle("puzzle-again", Tier::Easy), 950.0).await;
    assert_eq!(next_id(&app, &who).await, "puzzle-again");
    let runs = count_folds();
    // The next build's process: the same store, nothing remembered.
    let restarted = test_app_with(TestAppOptions {
        db: Some(app.db.clone()),
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    let (status, body) = next(&restarted, None).await;
    assert_eq!(status, 503, "{body}");
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert!(stored(&app, "puzzle-again").await.retired_at.is_some());
}

#[tokio::test]
async fn r9315000_a_retired_puzzle_is_never_served_from_the_memory() {
    let (app, who) = solver().await;
    seed(&app, "puzzle-gone", Tier::Easy, 990.0).await;
    let good = seed(&app, "puzzle-good", Tier::Easy, 950.0).await;
    assert_eq!(next_id(&app, &who).await, "puzzle-gone");
    q!(app, puzzles_retire("puzzle-gone", 5, "rules_changed"));
    assert_eq!(next_id(&app, &who).await, good.puzzle.id);
}

#[tokio::test]
async fn r8356004_guests_are_limited_per_address_and_nothing_of_theirs_is_stored() {
    let (app, _who) = solver().await;
    let row = seed(&app, "puzzle-guest", Tier::Easy, 950.0).await;
    for _ in 0..PUZZLE_GUEST_PER_HOUR {
        let (status, body) = next(&app, None).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["rating"], Value::Null);
    }
    let (status, body) = next(&app, None).await;
    assert_eq!(status, 429, "{body}");
    assert!(code_is(&body, "rate_limited"), "{body}");
    // Another address has its own hour.
    let (status, _, body) =
        send(&app, json_request("GET", NEXT_EASY, &Value::Null, None, Some("198.51.100.9"))).await;
    assert_eq!(status, 200, "{body}");
    // A guest's attempt is judged and stored nowhere.
    let (status, answer) = attempt(&app, None, attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["verdict"]["solved"], json!(true));
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(false), json!(false)));
    assert_eq!(answer["solved"], Value::Null);
    let data = fake_lock(&app).await;
    assert!(data.tables.puzzles.attempts.is_empty(), "{:?}", data.tables.puzzles.attempts);
    assert!(data.tables.puzzles.profiles.is_empty(), "{:?}", data.tables.puzzles.profiles);
    let puzzle = data.tables.puzzles.puzzles.iter().find(|held| held.puzzle.id == row.puzzle.id);
    assert_eq!(puzzle.map(|held| (held.attempts, held.glicko)), Some((0, row.glicko)));
}

#[tokio::test]
async fn r8356001_an_attempt_under_the_speed_floor_is_judged_not_counted_or_rated() {
    tokio::time::pause();
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-fast", Tier::Easy, 950.0).await;
    assert_eq!(next_id(&app, &who).await, row.puzzle.id);
    let actions = line_of(&row.puzzle).len() as i64;
    // The client claims a minute, but the server served it a moment ago: its own clock is the one read.
    advance(actions * PUZZLE_MIN_MS_PER_ACTION - 1).await;
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["verdict"]["solved"], json!(true));
    assert_eq!(answer["tooFast"], json!(true));
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(false), json!(false)));
    assert_eq!(answer["solved"]["easy"], json!(0));
    assert_eq!(answer["rating"], Value::Null);
    // The fast one took the rated slot; a slow solve after it counts, unrated.
    advance(THINKING_MS).await;
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(false), json!(true)));
    assert_eq!(answer["solved"]["easy"], json!(1));
    // A client's own clock under the floor is too fast too, with no serve remembered.
    let other = seed(&app, "puzzle-fast-client", Tier::Easy, 400.0).await;
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&other, true, 0)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!((answer["tooFast"].clone(), answer["rated"].clone()), (json!(true), json!(false)));
    assert_eq!(stored(&app, &row.puzzle.id).await.glicko, row.glicko);
}

#[tokio::test]
async fn r8356001_asking_again_never_restarts_the_speed_clock() {
    tokio::time::pause();
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-reloaded", Tier::Easy, 950.0).await;
    assert_eq!(next_id(&app, &who).await, row.puzzle.id);
    advance(THINKING_MS).await;
    // A reload just before the Submit answers the same puzzle, thought over for a minute already.
    assert_eq!(next_id(&app, &who).await, row.puzzle.id);
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["tooFast"], json!(false), "{answer}");
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(true), json!(true)));
}

#[tokio::test]
async fn r8356001_a_seen_solution_stops_a_solve_counting() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-seen", Tier::Easy, 950.0).await;
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, false, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!((answer["verdict"]["solved"].clone(), answer["rated"].clone()), (json!(false), json!(true)));
    let path = format!("/api/puzzles/{}/solution", row.puzzle.id);
    let (status, _, shown) = call(&app, "GET", &path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{shown}");
    assert_eq!(shown["log"], serde_json::to_value(line_of(&row.puzzle)).expect("a log"));
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["verdict"]["solved"], json!(true));
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(false), json!(false)));
    assert_eq!(answer["solved"]["easy"], json!(0));
    let attempts = q!(app, puzzle_attempts_of(&who.id));
    assert!(attempts.iter().all(|held| held.solution_seen), "{attempts:?}");
}

#[tokio::test]
async fn r8356001_the_solution_waits_for_an_attempt() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-unseen", Tier::Easy, 950.0).await;
    let path = format!("/api/puzzles/{}/solution", row.puzzle.id);
    let (status, _, body) = call(&app, "GET", &path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 404, "{body}");
    assert!(!body.to_string().contains("\"log\""), "{body}");
    let (status, _, body) = call(&app, "GET", &path, None, Value::Null).await;
    assert_eq!(status, 401, "{body}");
    let (status, _, body) =
        call(&app, "GET", "/api/puzzles/puzzle-none/solution", Some(&who.token), Value::Null).await;
    assert_eq!(status, 404, "{body}");
}

#[tokio::test]
async fn r8356001_the_first_attempt_is_rated_and_moves_both_ratings() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-rated", Tier::Easy, 950.0).await;
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(true), json!(true)));
    let before = PUZZLE_PLAYER_START_RATING.round() as i64;
    assert_eq!(answer["rating"]["before"], json!(before));
    assert!(answer["rating"]["after"].as_i64().is_some_and(|after| after > before), "{answer}");
    assert_eq!(answer["puzzleRating"]["before"], json!(950));
    assert!(answer["puzzleRating"]["after"].as_i64().is_some_and(|after| after < 950), "{answer}");
    assert_eq!(answer["solved"], json!({ "easy": 1, "medium": 0, "hard": 0 }));
    let player = q!(app, puzzle_profiles_get(&who.id)).expect("the player's row");
    assert!(player.puzzle.rating > PUZZLE_PLAYER_START_RATING, "{player:?}");
    assert!(player.puzzle.deviation < row.glicko.deviation, "{player:?}");
    assert_eq!((player.puzzle_rated, player.solved.easy), (1, 1));
    let puzzle = stored(&app, &row.puzzle.id).await;
    assert!(puzzle.glicko.rating < row.glicko.rating, "{puzzle:?}");
    assert_eq!((puzzle.attempts, puzzle.solves), (1, 1));
    // Attempted, it is served to this player no more.
    let (status, body) = next(&app, Some(&who.token)).await;
    assert_eq!(status, 503, "{body}");
}

#[tokio::test]
async fn r8356001_later_attempts_are_unrated() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-again", Tier::Easy, 950.0).await;
    let (status, first) = attempt(&app, Some(&who.token), attempt_body(&row, false, THINKING_MS)).await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["rated"], json!(true));
    let player = q!(app, puzzle_profiles_get(&who.id)).expect("the player's row");
    let puzzle = stored(&app, &row.puzzle.id).await;
    for solve in [true, true, false] {
        let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, solve, THINKING_MS)).await;
        assert_eq!(status, 200, "{answer}");
        assert_eq!((answer["rated"].clone(), answer["rating"].clone()), (json!(false), Value::Null));
    }
    let after = q!(app, puzzle_profiles_get(&who.id)).expect("the player's row");
    assert_eq!((after.puzzle, after.puzzle_rated, after.solved.easy), (player.puzzle, 1, 1));
    let again = stored(&app, &row.puzzle.id).await;
    assert_eq!((again.glicko, again.attempts, again.solves), (puzzle.glicko, 4, 2));
}

/// An `Idempotency-Key` a client mints.
const KEY: &str = "00000000-0000-4000-8000-000000009529";
const OTHER_KEY: &str = "00000000-0000-4000-8000-000000009530";

async fn keyed(app: &Arc<App>, token: &str, body: Value, key: &str) -> (u16, Value) {
    let (status, _, answer) = call_with_key(app, "POST", ATTEMPTS, Some(token), body, key).await;
    (status, answer)
}

async fn keys_held(app: &App) -> usize {
    fake_lock(app).await.tables.economy.idempotency_keys.len()
}

/// Nothing of the try is stored: no attempt, no key, and the puzzle as it was seeded.
async fn assert_nothing_stored(app: &App, who: &Account, row: &PuzzleRow) {
    assert!(q!(app, puzzle_attempts_of(&who.id)).is_empty());
    assert_eq!(keys_held(app).await, 0);
    let held = stored(app, &row.puzzle.id).await;
    assert_eq!((held.attempts, held.solves, held.glicko), (0, 0, row.glicko));
}

#[tokio::test]
async fn r9529000_a_try_sent_twice_with_one_key_answers_the_same_and_counts_once() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-resent", Tier::Easy, 950.0).await;
    let body = attempt_body(&row, true, THINKING_MS);
    let (status, first) = keyed(&app, &who.token, body.clone(), KEY).await;
    assert_eq!(status, 200, "{first}");
    assert_eq!((&first["rated"], &first["counted"]), (&json!(true), &json!(true)), "{first}");
    let player = q!(app, puzzle_profiles_get(&who.id)).expect("the player's row");
    let puzzle = stored(&app, &row.puzzle.id).await;

    let (status, again) = keyed(&app, &who.token, body, KEY).await;
    assert_eq!((status, again), (200, first));
    assert_eq!(q!(app, puzzle_profiles_get(&who.id)).expect("the player's row"), player);
    assert_eq!(player.puzzle_rated, 1);
    let held = stored(&app, &row.puzzle.id).await;
    assert_eq!((held.attempts, held.solves, held.glicko), (1, 1, puzzle.glicko));
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);
}

#[tokio::test]
async fn r9529000_a_resend_answers_the_kept_result_after_the_puzzle_was_retired() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-gone", Tier::Easy, 950.0).await;
    let body = attempt_body(&row, true, THINKING_MS);
    let (status, first) = keyed(&app, &who.token, body.clone(), KEY).await;
    assert_eq!(status, 200, "{first}");
    q!(app, puzzles_retire(&row.puzzle.id, 5, "rules_changed"));
    let (status, again) = keyed(&app, &who.token, body.clone(), KEY).await;
    assert_eq!((status, again), (200, first));
    // Another try of it is refused, and its refusal keeps nothing.
    let (status, refused) = keyed(&app, &who.token, body, OTHER_KEY).await;
    assert_eq!(status, 409, "{refused}");
    assert_eq!(keys_held(&app).await, 1);
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);
}

#[tokio::test]
async fn r9529000_two_sends_of_one_key_at_once_store_one_try() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-twice", Tier::Easy, 950.0).await;
    let body = attempt_body(&row, true, THINKING_MS);
    let (one, two) =
        tokio::join!(keyed(&app, &who.token, body.clone(), KEY), keyed(&app, &who.token, body.clone(), KEY),);
    assert_eq!((one.0, two.0), (200, 200), "{} {}", one.1, two.1);
    assert_eq!(one.1, two.1);
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);
    let held = stored(&app, &row.puzzle.id).await;
    assert_eq!((held.attempts, held.solves), (1, 1));
}

#[tokio::test]
async fn r9529000_a_try_that_fails_to_store_keeps_no_answer() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-fault", Tier::Easy, 950.0).await;
    let body = attempt_body(&row, true, THINKING_MS);
    fail_on(&app, "economy.idempotencyKeys.put", "injected fault").await;
    let (status, failed) = keyed(&app, &who.token, body.clone(), KEY).await;
    stop_failing(&app).await;
    assert_eq!(status, 500, "{failed}");
    assert_nothing_stored(&app, &who, &row).await;
    assert_eq!(q!(app, puzzle_profiles_get(&who.id)), None);
    let (status, retried) = keyed(&app, &who.token, body, KEY).await;
    assert_eq!((status, &retried["rated"]), (200, &json!(true)), "{retried}");
}

#[tokio::test]
async fn r9529000_a_new_key_or_none_is_a_later_try() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-new-key", Tier::Easy, 950.0).await;
    let body = attempt_body(&row, true, THINKING_MS);
    let (status, first) = keyed(&app, &who.token, body.clone(), KEY).await;
    assert_eq!((status, &first["rated"]), (200, &json!(true)), "{first}");
    let later =
        [keyed(&app, &who.token, body.clone(), OTHER_KEY).await, attempt(&app, Some(&who.token), body).await];
    for (status, answer) in later {
        assert_eq!(status, 200, "{answer}");
        assert_eq!((&answer["rated"], &answer["counted"]), (&json!(false), &json!(false)), "{answer}");
    }
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 3);
}

#[tokio::test]
async fn r9529000_the_key_with_another_try_is_422_and_a_bad_key_400() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-bad-key", Tier::Easy, 950.0).await;
    let body = attempt_body(&row, true, THINKING_MS);
    let (status, answer) = keyed(&app, &who.token, body.clone(), "not-a-uuid").await;
    assert_eq!(status, 400, "{answer}");
    assert_nothing_stored(&app, &who, &row).await;

    assert_eq!(keyed(&app, &who.token, body, KEY).await.0, 200);
    let (status, answer) = keyed(&app, &who.token, attempt_body(&row, false, THINKING_MS), KEY).await;
    assert_eq!(status, 422, "{answer}");
    assert!(code_is(&answer, "idempotency_key_reused"), "{answer}");
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);
}

#[tokio::test]
async fn r8356001_a_mode_that_does_not_match_the_kind_is_refused() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-kind", Tier::Easy, 950.0).await;
    for mode in ["daily", "hall", "rush", "practice"] {
        let mut body = attempt_body(&row, true, THINKING_MS);
        body["mode"] = json!(mode);
        let (status, answer) = attempt(&app, Some(&who.token), body).await;
        assert_eq!(status, 400, "{mode}: {answer}");
    }
    let mut unknown = attempt_body(&row, true, THINKING_MS);
    unknown["puzzleId"] = json!("puzzle-none");
    assert_eq!(attempt(&app, Some(&who.token), unknown).await.0, 404);
    let mut negative = attempt_body(&row, true, THINKING_MS);
    negative["clientMs"] = json!(-1);
    assert_eq!(attempt(&app, Some(&who.token), negative).await.0, 400);
    q!(app, puzzles_retire(&row.puzzle.id, 5, "rules_changed"));
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 409, "{answer}");
    assert!(q!(app, puzzle_attempts_of(&who.id)).is_empty());
}

fn with_log(row: &PuzzleRow, log: &[Action]) -> Value {
    let mut body = attempt_body(row, false, THINKING_MS);
    body["log"] = serde_json::to_value(log).expect("a log");
    body
}

/// `log` is refused to an account and to a guest, and leaves no trace: the account's next attempt is rated.
async fn assert_log_refused(app: &Arc<App>, who: &Account, row: &PuzzleRow, log: &[Action]) {
    for token in [Some(who.token.as_str()), None] {
        let (status, answer) = attempt(app, token, with_log(row, log)).await;
        assert_eq!(status, 400, "{answer}");
        assert!(code_is(&answer, "bad_request"), "{answer}");
    }
    assert!(q!(app, puzzle_attempts_of(&who.id)).is_empty());
    let held = stored(app, &row.puzzle.id).await;
    assert_eq!((held.attempts, held.glicko), (0, row.glicko));
}

#[tokio::test]
async fn r8356001_a_log_over_the_action_limit_is_refused_and_not_stored() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-long", Tier::Easy, 950.0).await;
    let mut log = vec![Action::new(ActionBody::EndTurn, PlayerId::P1, "h1"); PUZZLE_LOG_MAX_ACTIONS + 1];
    assert_log_refused(&app, &who, &row, &log).await;
    log.pop();
    let mut body = with_log(&row, &log);
    // Slow enough for its length, so the first stored attempt takes the rated slot.
    body["clientMs"] = json!(PUZZLE_LOG_MAX_ACTIONS as i64 * PUZZLE_MIN_MS_PER_ACTION);
    let (status, answer) = attempt(&app, Some(&who.token), body).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["rated"], json!(true), "{answer}");
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);
}

#[tokio::test]
async fn r8356001_a_log_over_the_byte_limit_is_refused_and_not_stored() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-wide", Tier::Easy, 950.0).await;
    let log_of = |nonce: usize| vec![Action::new(ActionBody::EndTurn, PlayerId::P1, "n".repeat(nonce))];
    let empty = serde_json::to_vec(&log_of(0)).expect("a log").len();
    assert_log_refused(&app, &who, &row, &log_of(PUZZLE_LOG_MAX_BYTES - empty + 1)).await;
    let (status, answer) =
        attempt(&app, Some(&who.token), with_log(&row, &log_of(PUZZLE_LOG_MAX_BYTES - empty))).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["rated"], json!(true), "{answer}");
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);
}

#[tokio::test]
async fn r8356002_ratings_are_answered_as_whole_numbers() {
    tokio::time::pause();
    let (app, who) = solver().await;
    seed(&app, "puzzle-whole", Tier::Easy, 950.4).await;
    let (status, body) = next(&app, Some(&who.token)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["puzzle"]["rating"], json!(950));
    assert_eq!(body["rating"], json!(PUZZLE_PLAYER_START_RATING.round() as i64));
    let row = stored(&app, "puzzle-whole").await;
    advance(THINKING_MS).await;
    let (status, answer) = attempt(&app, Some(&who.token), attempt_body(&row, true, THINKING_MS)).await;
    assert_eq!(status, 200, "{answer}");
    for at in ["/rating/before", "/rating/after", "/puzzleRating/before", "/puzzleRating/after"] {
        assert!(answer.pointer(at).is_some_and(Value::is_i64), "{at}: {answer}");
    }
}

fn puzzle_routes(id: &str) -> [(&'static str, String, Value); 6] {
    [
        ("GET", "/api/puzzles/hall".to_string(), Value::Null),
        ("GET", "/api/puzzles/leaderboards?board=daily".to_string(), Value::Null),
        ("GET", NEXT_EASY.to_string(), Value::Null),
        ("GET", "/api/puzzles/daily".to_string(), Value::Null),
        (
            "POST",
            ATTEMPTS.to_string(),
            json!({ "puzzleId": id, "mode": "infinite", "log": [], "clientMs": THINKING_MS }),
        ),
        ("GET", format!("/api/puzzles/{id}/solution"), Value::Null),
    ]
}

#[tokio::test]
async fn r8356004_bot_tokens_are_refused_on_every_puzzle_route() {
    let (app, owner) = crate::support::common::bot_app().await;
    let row = seed(&app, "puzzle-bots", Tier::Easy, 950.0).await;
    let token = mint_bot(&app, &owner, &["account:read", "play:casual"]).await;
    for (method, path, body) in puzzle_routes(&row.puzzle.id) {
        let (status, _, answer) = bot_call(&app, method, &path, &token, body, None).await;
        assert_eq!(status, 403, "{method} {path}: {answer}");
        assert!(code_is(&answer, "bot_forbidden"), "{method} {path}: {answer}");
    }
    assert!(fake_lock(&app).await.tables.puzzles.attempts.is_empty());
}

#[tokio::test]
async fn r8356004_the_routes_404_while_closed() {
    let (app, who) = solver().await;
    let row = seed(&app, "puzzle-closed", Tier::Easy, 950.0).await;
    app.puzzles.set_open(false);
    for token in [Some(who.token.as_str()), None] {
        for (method, path, body) in puzzle_routes(&row.puzzle.id) {
            let (status, _, answer) = call(&app, method, &path, token, body).await;
            let expected = if token.is_none() && path.ends_with("/solution") { 401 } else { 404 };
            assert_eq!(status, expected, "{method} {path}: {answer}");
        }
    }
    assert!(fake_lock(&app).await.tables.puzzles.attempts.is_empty());
}
