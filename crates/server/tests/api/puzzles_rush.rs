//! §17.11: Puzzle Rush (`src/puzzles/rush.rs`, migration 0126; issue #8358): the aims, the pick and the recorded
//! sequence (R8358000), the clock, the strikes and who may call it (R8358001), and the settling, the counts and
//! the sweep (R8358002), on a paused clock.

use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use jackioh_engine::wire::Action;
use jackioh_run::puzzle::{Puzzle, Tier};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    PUZZLE_MIN_MS_PER_ACTION, PUZZLE_VERIFY_CONCURRENCY, RUSH_BATTLE_PUZZLES, RUSH_DURATION_MS,
    RUSH_GRACE_MS, RUSH_RAMP_STEP, RUSH_STARTS_PER_HOUR, RUSH_STRIKES, RUSH_SUBMITS_PER_HOUR,
    RUSH_SWEEP_AFTER_MS,
};
use jackioh_server::puzzles::rush::{RushCandidate, RushKind, RushRun, choose, sweep};
use jackioh_server::puzzles::{AttemptMode, PuzzleProfile, RushBests, TierCounts};
use serde_json::{Value, json};
use tokio::sync::SemaphorePermit;

use crate::support::common::{bot_call, code_is, mint_bot};
use crate::support::deps::{call, empty_test_app, json_request, send};
use crate::support::puzzles::{line_of, seed, seed_puzzle, solved_puzzle};
use crate::support::store::{Account, account, advance, fake_lock, q};
use crate::support::test_app::{TestAppOptions, test_app_with};

const RUSH: &str = "/api/puzzles/rush";
const ATTEMPTS: &str = "/api/puzzles/attempts";
/// Long enough that no answer is too fast, and short enough that many fit in a run.
const THINKING_MS: i64 = 5_000;
/// The most real time `run_while_held` waits.
const HELD_LIMIT: Duration = Duration::from_secs(60);

/// A paused clock, a player, and `count` Easy puzzles from the band's floor up, `RUSH_RAMP_STEP` apart.
async fn solver(count: usize) -> (Arc<App>, Account) {
    tokio::time::pause();
    let app = empty_test_app().await;
    let who = account(&app, 1, "Solver").await;
    for k in 0..count {
        seed(&app, &format!("puzzle-{k:02}"), Tier::Easy, f64::from(RushKind::Easy.aim(k))).await;
    }
    (app, who)
}

async fn try_start(app: &Arc<App>, token: Option<&str>, rush: &str) -> (u16, Value) {
    let (status, _, body) = call(app, "POST", RUSH, token, json!({ "rush": rush })).await;
    (status, body)
}

async fn start(app: &Arc<App>, who: &Account, rush: &str) -> Value {
    let (status, body) = try_start(app, Some(&who.token), rush).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn try_read(app: &Arc<App>, token: Option<&str>, id: &str) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", &format!("{RUSH}/{id}"), token, Value::Null).await;
    (status, body)
}

async fn read(app: &Arc<App>, who: &Account, id: &str) -> Value {
    let (status, body) = try_read(app, Some(&who.token), id).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn try_submit(app: &Arc<App>, token: Option<&str>, id: &str, k: usize, log: &[Action]) -> (u16, Value) {
    let body = json!({ "k": k, "log": log });
    let (status, _, answer) = call(app, "POST", &format!("{RUSH}/{id}/submit"), token, body).await;
    (status, answer)
}

/// `state`'s waiting puzzle answered after long enough thought: solved, or an empty turn.
async fn answer(app: &Arc<App>, who: &Account, state: &Value, solve: bool) -> Value {
    advance(THINKING_MS).await;
    let log = if solve { line(app, state).await } else { Vec::new() };
    let k = usize::try_from(state["k"].as_u64().expect("k")).expect("k");
    let (status, body) = try_submit(app, Some(&who.token), id_of(state), k, &log).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["verdict"]["solved"], json!(solve), "{body}");
    body
}

/// The stored line of the puzzle `state` waits on.
async fn line(app: &App, state: &Value) -> Vec<Action> {
    line_of(&q!(app, puzzles_get(puzzle_of(state))).expect("the puzzle is stored").puzzle)
}

fn id_of(state: &Value) -> &str {
    state["id"].as_str().expect("a run id")
}

fn puzzle_of(state: &Value) -> &str {
    state["puzzle"]["id"].as_str().unwrap_or_else(|| panic!("no puzzle in {state}"))
}

async fn stored(app: &App, id: &str) -> RushRun {
    q!(app, rush_get(id, false)).expect("the run is stored")
}

async fn profile(app: &App, who: &Account) -> PuzzleProfile {
    q!(app, puzzle_profiles_get(&who.id)).expect("the player's row")
}

async fn move_to(at: i64) {
    advance(at - now_ms()).await;
}

fn easy(count: i64) -> TierCounts {
    TierCounts { easy: count, ..TierCounts::default() }
}

fn candidate(id: &str, rating: f64, attempted: bool) -> RushCandidate {
    RushCandidate { id: id.to_string(), tier: Tier::Easy, rating, attempted }
}

fn chosen(candidates: &[RushCandidate], dealt: &[&str], aim: i32, seed: &str) -> Option<String> {
    let dealt: Vec<String> = dealt.iter().map(|id| (*id).to_string()).collect();
    choose(candidates, &dealt, aim, seed).map(|chosen| chosen.id.clone())
}

#[test]
fn r8358000_each_rush_aims_from_its_floor_and_mixed_climbs_through_hard() {
    let aims = |kind: RushKind| [0, 1, 2, 45, 60].map(|k| kind.aim(k));
    assert_eq!(RUSH_RAMP_STEP, 40);
    assert_eq!(aims(RushKind::Easy), [400, 440, 480, 2200, 2800]);
    assert_eq!(aims(RushKind::Medium), [1000, 1040, 1080, 2800, 3400]);
    assert_eq!(aims(RushKind::Hard), [1600, 1640, 1680, 3400, 4000]);
    // Mixed starts at Easy's floor and reaches Hard's top, 2200, at puzzle 45.
    assert_eq!(aims(RushKind::Mixed), aims(RushKind::Easy));
}

#[test]
fn r8358000_the_bucket_nearest_the_aim_then_an_unattempted_puzzle() {
    let pool = [
        candidate("a", 410.0, true),
        candidate("b", 420.0, false),
        candidate("c", 610.0, false),
        candidate("d", 1210.0, false),
    ];
    let pick = |dealt: &[&str], aim: i32| chosen(&pool, dealt, aim, "s");
    assert_eq!(pick(&[], 400).as_deref(), Some("b"), "the unattempted one of the bucket");
    assert_eq!(pick(&["b"], 400).as_deref(), Some("a"), "an attempted one before another bucket");
    assert_eq!(pick(&["a", "b"], 400).as_deref(), Some("c"));
    // 550 is 50 above the 400s and 50 below the 600s: the lower of two as near.
    assert_eq!(pick(&[], 550).as_deref(), Some("b"));
    assert_eq!(pick(&[], 551).as_deref(), Some("c"));
    // Tiers are no bound: past every band the highest bucket is the nearest.
    assert_eq!(pick(&[], 5000).as_deref(), Some("d"));
    assert_eq!(pick(&["a", "b", "c", "d"], 400), None);
    // One seed draws one puzzle, and seeds differ.
    let many: Vec<RushCandidate> = (0..20).map(|n| candidate(&format!("m{n:02}"), 450.0, false)).collect();
    assert_eq!(chosen(&many, &[], 400, "one"), chosen(&many, &[], 400, "one"));
    let drawn: std::collections::BTreeSet<_> =
        (0..20).map(|n| chosen(&many, &[], 400, &format!("seed-{n}"))).collect();
    assert!(drawn.len() > 5, "{drawn:?}");
}

/// With every bucket stocked, a pick stays in the bucket that holds its aim, an aim on its lowest rating too.
#[test]
fn r8358000_a_stocked_bucket_that_holds_the_aim_is_the_nearest() {
    let mut pool: Vec<RushCandidate> =
        (40..220).map(|tens| candidate(&format!("p{tens}"), f64::from(tens * 10), false)).collect();
    let drawn = |pool: &[RushCandidate], aim: i32| -> std::collections::BTreeSet<i32> {
        (0..40)
            .map(|n| chosen(pool, &[], aim, &format!("seed-{n}")).expect("the pool is stocked"))
            .map(|id| id[1..].parse::<i32>().expect("a rating in tens") / 10 * 100)
            .collect()
    };
    for (aim, low) in [(400, 400), (440, 400), (599, 500), (600, 600), (800, 800), (1000, 1000), (1600, 1600)]
    {
        assert_eq!(drawn(&pool, aim), [low].into(), "aim {aim}");
    }
    // Without its own bucket, an aim of 1000 is nearest the 900s, which end there.
    pool.retain(|candidate| !(1000.0..1100.0).contains(&candidate.rating));
    assert_eq!(drawn(&pool, 1000), [900].into());
    assert_eq!(drawn(&pool, 1060), [1100].into());
}

#[tokio::test]
async fn r8358000_a_medium_rush_falls_to_the_nearest_stocked_bucket() {
    let (app, who) = solver(0).await;
    let (status, body) = try_start(&app, Some(&who.token), "medium").await;
    assert_eq!(status, 503, "{body}");
    assert!(code_is(&body, "unavailable"), "{body}");
    assert!(fake_lock(&app).await.tables.puzzles.rushes.is_empty());
    seed(&app, "puzzle-low", Tier::Easy, 450.0).await;
    seed(&app, "puzzle-top", Tier::Easy, 950.0).await;
    assert_eq!(puzzle_of(&start(&app, &who, "medium").await), "puzzle-top");
    seed(&app, "puzzle-hard", Tier::Hard, 1650.0).await;
    assert_eq!(puzzle_of(&start(&app, &who, "hard").await), "puzzle-hard");
    let (status, _) = try_start(&app, Some(&who.token), "hallOfFame").await;
    assert_eq!(status, 400);
}

#[tokio::test]
async fn r8358000_unattempted_first_and_never_a_repeat_or_a_seen_solution() {
    let (app, who) = solver(0).await;
    for id in ["puzzle-a", "puzzle-b", "puzzle-seen"] {
        seed(&app, id, Tier::Easy, 410.0).await;
    }
    // One missed in Infinite, and one whose solution was then read.
    for id in ["puzzle-a", "puzzle-seen"] {
        let body = json!({ "puzzleId": id, "mode": "infinite", "log": [], "clientMs": 60_000 });
        assert_eq!(call(&app, "POST", ATTEMPTS, Some(&who.token), body).await.0, 200);
    }
    let path = "/api/puzzles/puzzle-seen/solution";
    assert_eq!(call(&app, "GET", path, Some(&who.token), Value::Null).await.0, 200);
    let first = start(&app, &who, "easy").await;
    assert_eq!(puzzle_of(&first), "puzzle-b");
    let second = answer(&app, &who, &first, true).await;
    assert_eq!(puzzle_of(&second), "puzzle-a");
    let third = answer(&app, &who, &second, true).await;
    assert_eq!((third["puzzle"].clone(), third["finishedAt"].clone()), (Value::Null, Value::Null));
    assert_eq!(try_submit(&app, Some(&who.token), id_of(&first), 2, &[]).await.0, 409);
    seed(&app, "puzzle-new", Tier::Easy, 900.0).await;
    assert_eq!(puzzle_of(&read(&app, &who, id_of(&first)).await), "puzzle-new");
}

#[tokio::test]
async fn r8358000_the_sequence_is_recorded_and_a_reload_answers_the_same_puzzle() {
    let (app, who) = solver(8).await;
    let mut state = start(&app, &who, "mixed").await;
    let mut served = vec![puzzle_of(&state).to_string()];
    let text = state.to_string();
    for never in ["solution", "finalHash", "\"log\""] {
        assert!(!text.contains(never), "{never} in {text}");
    }
    for solve in [true, false, true, true] {
        let again = read(&app, &who, id_of(&state)).await;
        assert_eq!(again["puzzle"], state["puzzle"]);
        assert_eq!(
            (again["k"].clone(), again["deadline"].clone()),
            (state["k"].clone(), state["deadline"].clone())
        );
        state = answer(&app, &who, &state, solve).await;
        served.push(puzzle_of(&state).to_string());
    }
    assert_eq!(
        (state["k"].clone(), state["score"].clone(), state["strikes"].clone()),
        (json!(4), json!(3), json!(1))
    );
    let run = stored(&app, id_of(&state)).await;
    assert_eq!(run.puzzles, served);
    let mut distinct = served.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), served.len(), "{served:?}");
    let candidates: Vec<RushCandidate> = (0..8)
        .map(|k| candidate(&format!("puzzle-{k:02}"), f64::from(RushKind::Easy.aim(k)), false))
        .collect();
    for (k, id) in served.iter().enumerate() {
        let draw = jackioh_run::puzzle::puzzle_rush_seed(&run.seed, u32::try_from(k).expect("k"));
        let replayed = choose(&candidates, &served[..k], RushKind::Mixed.aim(k), &draw);
        assert_eq!(replayed.map(|found| &found.id), Some(id), "puzzle {k}");
    }
}

#[tokio::test]
async fn r8358000_the_serve_check_passes_over_a_tampered_puzzle() {
    let (app, who) = solver(0).await;
    let mut tampered: Puzzle = solved_puzzle("puzzle-tampered", Tier::Easy);
    if let Some(solution) = tampered.solution.as_mut() {
        solution.log.clear();
    }
    seed_puzzle(&app, tampered, 410.0).await;
    seed(&app, "puzzle-good", Tier::Easy, 900.0).await;
    assert_eq!(puzzle_of(&start(&app, &who, "easy").await), "puzzle-good");
    let retired = q!(app, puzzles_get("puzzle-tampered")).expect("stored");
    assert_eq!(retired.retired_reason.as_deref(), Some("rules_changed"));
}

#[tokio::test]
async fn r8358000_a_puzzle_retired_mid_run_is_replaced_without_a_strike() {
    let (app, who) = solver(4).await;
    let state = start(&app, &who, "easy").await;
    let held = puzzle_of(&state).to_string();
    let log = line(&app, &state).await;
    q!(app, puzzles_retire(&held, now_ms(), "rules_changed"));
    advance(THINKING_MS).await;
    let (status, body) = try_submit(&app, Some(&who.token), id_of(&state), 0, &log).await;
    assert_eq!(status, 409, "{body}");
    let after = read(&app, &who, id_of(&state)).await;
    assert_ne!(puzzle_of(&after), held);
    assert_eq!((after["k"].clone(), after["strikes"].clone()), (json!(0), json!(0)));
    let held = puzzle_of(&after).to_string();
    q!(app, puzzles_retire(&held, now_ms(), "rules_changed"));
    let after = read(&app, &who, id_of(&state)).await;
    assert_ne!(puzzle_of(&after), held);
    assert_eq!(stored(&app, id_of(&state)).await.puzzles, [puzzle_of(&after)]);
    assert!(q!(app, puzzle_attempts_of(&who.id)).is_empty());
    let id = puzzle_of(&after).to_string();
    fake_lock(&app)
        .await
        .tables
        .puzzles
        .puzzles
        .iter_mut()
        .find(|row| row.puzzle.id == id)
        .expect("stored")
        .puzzle
        .catalog_version = "v0.0.0-gone".to_string();
    assert_eq!(try_submit(&app, Some(&who.token), id_of(&state), 0, &[]).await.0, 409);
    let gone = q!(app, puzzles_get(&id)).expect("stored");
    assert_eq!(gone.retired_reason.as_deref(), Some("earlier_patch"));
    assert_eq!(stored(&app, id_of(&state)).await.puzzles, Vec::<String>::new());
}

#[tokio::test]
async fn r8358001_the_deadline_the_grace_and_a_late_submit_refused() {
    let (app, who) = solver(6).await;
    let state = start(&app, &who, "easy").await;
    let started = state["startedAt"].as_i64().expect("a start");
    assert_eq!(started, now_ms());
    assert_eq!(state["deadline"], json!(started + RUSH_DURATION_MS));
    assert_eq!(RUSH_DURATION_MS, 300_000);
    let end = started + RUSH_DURATION_MS + RUSH_GRACE_MS;
    let log = line(&app, &state).await;
    move_to(end).await;
    // On the grace's last millisecond it counts, and no puzzle is dealt past the deadline.
    let (status, body) = try_submit(&app, Some(&who.token), id_of(&state), 0, &log).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!((body["score"].clone(), body["puzzle"].clone()), (json!(1), Value::Null));
    assert_eq!(body["finishedAt"], Value::Null);

    let late = start(&app, &who, "easy").await;
    let log = line(&app, &late).await;
    let deadline = late["deadline"].as_i64().expect("a deadline");
    move_to(deadline + RUSH_GRACE_MS + 1).await;
    let (status, body) = try_submit(&app, Some(&who.token), id_of(&late), 0, &log).await;
    assert_eq!(status, 409, "{body}");
    let run = stored(&app, id_of(&late)).await;
    assert_eq!((run.finished_at, run.score), (Some(deadline), 0));
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);

    let read_late = start(&app, &who, "easy").await;
    let deadline = read_late["deadline"].as_i64().expect("a deadline");
    move_to(deadline + RUSH_GRACE_MS).await;
    assert_eq!(read(&app, &who, id_of(&read_late)).await["finishedAt"], Value::Null);
    advance(1).await;
    let over = read(&app, &who, id_of(&read_late)).await;
    assert_eq!((over["finishedAt"].clone(), over["puzzle"].clone()), (json!(deadline), Value::Null));
}

#[tokio::test]
async fn r8361000_a_run_carries_the_servers_clock() {
    let (app, who) = solver(4).await;
    let state = start(&app, &who, "easy").await;
    assert_eq!(state["now"], state["startedAt"]);
    let at = now_ms() + 1_500;
    move_to(at).await;
    let read = read(&app, &who, id_of(&state)).await;
    assert_eq!((&read["now"], &read["startedAt"]), (&json!(at), &state["startedAt"]));
}

#[tokio::test]
async fn r8358001_three_strikes_end_the_run() {
    let (app, who) = solver(8).await;
    assert_eq!(RUSH_STRIKES, 3);
    let mut state = start(&app, &who, "easy").await;
    let first = puzzle_of(&state).to_string();
    for solve in [false, true, false] {
        state = answer(&app, &who, &state, solve).await;
        assert_eq!(state["finishedAt"], Value::Null, "{state}");
        assert_ne!(puzzle_of(&state), first);
    }
    let over = answer(&app, &who, &state, false).await;
    assert_eq!((over["score"].clone(), over["strikes"].clone()), (json!(1), json!(3)));
    assert_eq!((over["finishedAt"].clone(), over["puzzle"].clone()), (json!(now_ms()), Value::Null));
    assert_eq!(try_submit(&app, Some(&who.token), id_of(&over), 4, &[]).await.0, 409);
    let kept = q!(app, puzzle_attempts_of(&who.id));
    assert_eq!(kept.len(), 4);
    assert!(
        kept.iter().all(|row| row.mode == AttemptMode::Rush && row.rush_run.as_deref() == Some(id_of(&over)))
    );
}

#[tokio::test]
async fn r8358001_a_too_fast_solve_is_a_strike() {
    let (app, who) = solver(4).await;
    let state = start(&app, &who, "easy").await;
    let log = line(&app, &state).await;
    let floor = i64::try_from(log.len()).expect("a length") * PUZZLE_MIN_MS_PER_ACTION;
    advance(floor - 1).await;
    let (status, body) = try_submit(&app, Some(&who.token), id_of(&state), 0, &log).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!((body["verdict"]["solved"].clone(), body["tooFast"].clone()), (json!(true), json!(true)));
    assert_eq!((body["score"].clone(), body["strikes"].clone()), (json!(0), json!(1)));
    // The next is timed from its own deal, and the floor itself is slow enough.
    let log = line(&app, &body).await;
    advance(floor).await;
    let (_, body) = try_submit(&app, Some(&who.token), id_of(&state), 1, &log).await;
    assert_eq!((body["tooFast"].clone(), body["score"].clone()), (json!(false), json!(1)), "{body}");
    let counted: Vec<bool> = q!(app, puzzle_attempts_of(&who.id)).iter().map(|row| row.counted).collect();
    assert_eq!(counted, [false, true]);
}

#[tokio::test]
async fn r8358001_a_wrong_k_and_two_racing_submits_store_one_attempt() {
    let (app, who) = solver(6).await;
    let state = start(&app, &who, "easy").await;
    let id = id_of(&state);
    let token = Some(who.token.as_str());
    advance(THINKING_MS).await;
    assert_eq!(try_submit(&app, token, id, 1, &[]).await.0, 409);
    assert!(q!(app, puzzle_attempts_of(&who.id)).is_empty());
    let log = line(&app, &state).await;
    let (a, b) = tokio::join!(try_submit(&app, token, id, 0, &log), try_submit(&app, token, id, 0, &log));
    let mut statuses = [a.0, b.0];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409], "{a:?} {b:?}");
    assert_eq!(q!(app, puzzle_attempts_of(&who.id)).len(), 1);
    assert_eq!(try_submit(&app, token, id, 0, &log).await.0, 409);
    let run = stored(&app, id).await;
    assert_eq!((run.score, run.strikes, run.puzzles.len()), (1, 0, 2));
}

#[tokio::test]
async fn r8358001_a_held_puzzles_solution_is_refused() {
    let (app, who) = solver(4).await;
    let state = start(&app, &who, "easy").await;
    let held = puzzle_of(&state).to_string();
    let body = json!({ "puzzleId": held, "mode": "infinite", "log": [], "clientMs": 60_000 });
    assert_eq!(call(&app, "POST", ATTEMPTS, Some(&who.token), body).await.0, 200);
    let path = format!("/api/puzzles/{held}/solution");
    let (status, _, body) = call(&app, "GET", &path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 409, "{body}");
    assert!(!body.to_string().contains("finalHash"), "{body}");
    assert!(!q!(app, puzzle_attempts_prior(&who.id, &held)).solution_seen);
    answer(&app, &who, &state, false).await;
    assert_eq!(call(&app, "GET", &path, Some(&who.token), Value::Null).await.0, 200);
}

#[tokio::test]
async fn r8358001_guests_bots_and_other_accounts_are_refused_and_closed_is_404() {
    let (app, who) = solver(4).await;
    let other = account(&app, 2, "Other").await;
    let state = start(&app, &who, "easy").await;
    let id = id_of(&state);
    let bot = mint_bot(&app, &who, &["account:read"]).await;
    let submit = format!("{RUSH}/{id}/submit");
    for (method, path) in [("POST", RUSH), ("GET", &format!("{RUSH}/{id}")), ("POST", &submit)] {
        let body = if method == "GET" { Value::Null } else { json!({ "rush": "easy", "k": 0, "log": [] }) };
        assert_eq!(call(&app, method, path, None, body.clone()).await.0, 401, "{method} {path}");
        let (status, _, refused) = bot_call(&app, method, path, &bot, body, None).await;
        assert_eq!(status, 403, "{method} {path}: {refused}");
        assert!(code_is(&refused, "bot_forbidden"), "{refused}");
    }
    assert_eq!(try_read(&app, Some(&other.token), id).await.0, 404);
    assert_eq!(try_submit(&app, Some(&other.token), id, 0, &[]).await.0, 404);
    assert_eq!(try_read(&app, Some(&who.token), "not-a-run").await.0, 404);
    app.puzzles.set_open(false);
    assert_eq!(try_start(&app, Some(&who.token), "easy").await.0, 404);
    assert_eq!(try_read(&app, Some(&who.token), id).await.0, 404);
    assert_eq!(try_submit(&app, Some(&who.token), id, 0, &[]).await.0, 404);
    assert_eq!(stored(&app, id).await.strikes, 0);
}

#[tokio::test]
async fn r8358001_starts_and_answers_are_limited_by_the_hour() {
    let (app, who) = solver(2).await;
    let mut state = Value::Null;
    for _ in 0..RUSH_STARTS_PER_HOUR {
        state = start(&app, &who, "easy").await;
    }
    let (status, body) = try_start(&app, Some(&who.token), "easy").await;
    assert_eq!(status, 429, "{body}");
    assert!(body.to_string().contains("too many Puzzle Rushes"), "{body}");
    // A wrong `k` is never judged, but spends the limit. Spaced out, so the API's own limit (R109) stays clear,
    // and still inside the hour.
    for _ in 0..RUSH_SUBMITS_PER_HOUR {
        advance(4_000).await;
        assert_eq!(try_submit(&app, Some(&who.token), id_of(&state), 9, &[]).await.0, 409);
    }
    let (status, body) = try_submit(&app, Some(&who.token), id_of(&state), 0, &[]).await;
    assert_eq!(status, 429, "{body}");
    assert!(body.to_string().contains("too many Puzzle Rush answers"), "{body}");
}

#[tokio::test]
async fn r8358001_a_new_start_settles_the_open_run() {
    let (app, who) = solver(6).await;
    let first = start(&app, &who, "easy").await;
    let moved = answer(&app, &who, &first, true).await;
    let second = start(&app, &who, "mixed").await;
    let old = stored(&app, id_of(&first)).await;
    assert_eq!((old.finished_at, old.score), (Some(now_ms()), 1));
    assert_eq!(profile(&app, &who).await.rush_best, RushBests { easy: 1, ..RushBests::default() });
    assert_eq!(try_submit(&app, Some(&who.token), id_of(&first), 1, &[]).await.0, 409);
    assert_eq!(moved["k"], json!(1));
    assert_eq!(stored(&app, id_of(&second)).await.finished_at, None);
}

#[tokio::test]
async fn r8358002_bests_are_kept_per_rush_and_never_fall() {
    let (app, who) = solver(12).await;
    for (rush, solves) in [("easy", 2), ("mixed", 1), ("easy", 1), ("hard", 0), ("medium", 3)] {
        let mut state = start(&app, &who, rush).await;
        for _ in 0..solves {
            state = answer(&app, &who, &state, true).await;
        }
        for _ in 0..RUSH_STRIKES {
            state = answer(&app, &who, &state, false).await;
        }
        assert_ne!(state["finishedAt"], Value::Null);
    }
    let bests = profile(&app, &who).await.rush_best;
    assert_eq!(bests, RushBests { easy: 2, medium: 3, hard: 0, mixed: 1 });
}

#[tokio::test]
async fn r8358002_solves_count_once_by_tier_when_the_run_settles() {
    let (app, who) = solver(0).await;
    seed(&app, "puzzle-easy", Tier::Easy, 950.0).await;
    // Drifted under its band: it still counts as the Medium puzzle its generator rated it.
    seed(&app, "puzzle-medium", Tier::Medium, 990.0).await;
    seed(&app, "puzzle-hard", Tier::Hard, 1700.0).await;
    let all = TierCounts { easy: 1, medium: 1, hard: 1 };
    let mut state = start(&app, &who, "medium").await;
    for _ in 0..3 {
        state = answer(&app, &who, &state, true).await;
    }
    assert_eq!(state["score"], json!(3));
    assert_eq!(profile(&app, &who).await.solved, TierCounts::default(), "nothing before the run settles");
    let mut again = start(&app, &who, "medium").await;
    assert_eq!(profile(&app, &who).await.solved, all);
    for _ in 0..3 {
        again = answer(&app, &who, &again, true).await;
    }
    assert_eq!(again["score"], json!(3));
    start(&app, &who, "easy").await;
    let player = profile(&app, &who).await;
    assert_eq!((player.solved, player.rush_best.medium), (all, 3));
}

#[tokio::test]
async fn r8358002_rush_moves_no_rating() {
    let (app, who) = solver(6).await;
    let mut state = start(&app, &who, "easy").await;
    let first = puzzle_of(&state).to_string();
    let before = q!(app, puzzles_get(&first)).expect("stored");
    for solve in [true, false, false, false] {
        state = answer(&app, &who, &state, solve).await;
    }
    let player = profile(&app, &who).await;
    let fresh = PuzzleProfile::start(&who.id, player.updated_at);
    assert_eq!((player.puzzle, player.puzzle_rated), (fresh.puzzle, 0));
    let after = q!(app, puzzles_get(&first)).expect("stored");
    assert_eq!((after.glicko, after.attempts, after.solves), (before.glicko, 1, 1));
    assert!(q!(app, puzzle_attempts_of(&who.id)).iter().all(|row| !row.rated));
    let body = json!({ "puzzleId": first, "mode": "infinite", "log": [], "clientMs": 60_000 });
    let (status, _, answer) = call(&app, "POST", ATTEMPTS, Some(&who.token), body).await;
    assert_eq!((status, answer["rated"].clone()), (200, json!(false)), "{answer}");
}

#[tokio::test]
async fn r8358002_the_sweep_settles_an_abandoned_run_once() {
    let (app, who) = solver(6).await;
    let state = start(&app, &who, "easy").await;
    let state = answer(&app, &who, &state, true).await;
    let deadline = state["deadline"].as_i64().expect("a deadline");
    // An answer sent in time may still be with the judge.
    move_to(deadline + RUSH_GRACE_MS + RUSH_SWEEP_AFTER_MS).await;
    assert_eq!(sweep(&app).await.expect("a sweep"), 0);
    assert_eq!(stored(&app, id_of(&state)).await.finished_at, None);
    advance(1).await;
    assert_eq!(sweep(&app).await.expect("a sweep"), 1);
    assert_eq!(stored(&app, id_of(&state)).await.finished_at, Some(deadline));
    let player = profile(&app, &who).await;
    assert_eq!((player.solved, player.rush_best.easy), (easy(1), 1));
    assert_eq!(sweep(&app).await.expect("a sweep"), 0);
    assert_eq!(read(&app, &who, id_of(&state)).await["score"], json!(1));
    assert_eq!(profile(&app, &who).await.solved, easy(1));
}

// #8870, state 41 (PR7), unspecified: R8358002 settles a run "on the first read … past its deadline and grace",
// and has the sweep wait so "an answer that arrived in time is judged first". A solo run's read does not wait.
#[tokio::test]
async fn a_read_past_the_grace_ends_a_solo_run_whose_answer_is_with_the_judge() {
    let (app, who) = solver(4).await;
    let state = start(&app, &who, "easy").await;
    let log = line(&app, &state).await;
    move_to(state["deadline"].as_i64().expect("a deadline")).await;
    let judges = u32::try_from(PUZZLE_VERIFY_CONCURRENCY).expect("few");
    let busy = app.puzzles.verifications.acquire_many(judges).await.expect("the judges");
    let mut late = Box::pin(try_submit(&app, Some(&who.token), id_of(&state), 0, &log));
    for _ in 0..50 {
        assert!(tokio::time::timeout(std::time::Duration::ZERO, late.as_mut()).await.is_err());
        tokio::task::yield_now().await;
    }
    advance(RUSH_GRACE_MS + 1).await;
    let over = read(&app, &who, id_of(&state)).await;
    assert_eq!((&over["finishedAt"], &over["score"]), (&state["deadline"], &json!(0)), "{over}");
    drop(busy);
    let (status, body) = late.await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(stored(&app, id_of(&state)).await.score, 0);
}

/// Every judge's permit: an answer waits for its verdict until this is dropped.
async fn hold_judges(app: &App) -> SemaphorePermit<'_> {
    let judges = u32::try_from(PUZZLE_VERIFY_CONCURRENCY).expect("few");
    app.puzzles.verifications.acquire_many(judges).await.expect("the judges")
}

/// Runs `request` with the judges held until `reached`, or `HELD_LIMIT` of real time.
async fn run_while_held<T>(
    mut request: Pin<&mut impl Future<Output = T>>,
    mut reached: impl AsyncFnMut() -> bool,
) {
    let from = std::time::Instant::now();
    loop {
        assert!(
            tokio::time::timeout(Duration::ZERO, request.as_mut()).await.is_err(),
            "answered with the judges held"
        );
        if reached().await {
            return;
        }
        assert!(from.elapsed() < HELD_LIMIT, "not reached while the answer waited for the judge");
        tokio::task::yield_now().await;
    }
}

/// Set once one puzzle is read, which an answer does just before the judge.
async fn watch_for_its_puzzle_read(app: &App) -> Arc<AtomicBool> {
    let read = Arc::new(AtomicBool::new(false));
    let noted = Arc::clone(&read);
    fake_lock(app).await.on_call = Some(Arc::new(move |called: &str| {
        if called == "puzzles.get" {
            noted.store(true, Ordering::SeqCst);
        }
        Ok(())
    }));
    read
}

#[tokio::test]
async fn r8358000_the_next_puzzle_is_picked_while_the_answer_is_judged() {
    let (app, who) = solver(0).await;
    seed(&app, "puzzle-first", Tier::Easy, 400.0).await;
    // Nearest puzzle 1's aim of 440, so it is checked first.
    let mut tampered: Puzzle = solved_puzzle("puzzle-tampered", Tier::Easy);
    if let Some(solution) = tampered.solution.as_mut() {
        solution.log.clear();
    }
    seed_puzzle(&app, tampered, 510.0).await;
    seed(&app, "puzzle-good", Tier::Easy, 900.0).await;
    let state = start(&app, &who, "easy").await;
    assert_eq!(puzzle_of(&state), "puzzle-first");
    let log = line(&app, &state).await;
    advance(THINKING_MS).await;

    let busy = hold_judges(&app).await;
    let mut held = pin!(try_submit(&app, Some(&who.token), id_of(&state), 0, &log));
    run_while_held(held.as_mut(), async || {
        q!(app, puzzles_get("puzzle-tampered")).expect("stored").retired_at.is_some()
    })
    .await;
    // The next floor runs from the record, not the pick.
    advance(THINKING_MS).await;
    let released = now_ms();
    drop(busy);
    let (status, body) = held.await;
    assert_eq!(status, 200, "{body}");
    assert_eq!((puzzle_of(&body), &body["score"]), ("puzzle-good", &json!(1)));
    let run = stored(&app, id_of(&state)).await;
    assert_eq!(run.puzzles, ["puzzle-first", "puzzle-good"]);
    assert_eq!(run.served_at, released);
}

#[tokio::test]
async fn r8358000_a_solution_read_while_the_answer_is_judged_is_never_dealt() {
    let (app, who) = solver(0).await;
    seed(&app, "puzzle-first", Tier::Easy, 400.0).await;
    // The pick beside the judge: missed in Infinite, so its solution may be read.
    seed(&app, "puzzle-known", Tier::Easy, 510.0).await;
    seed(&app, "puzzle-good", Tier::Easy, 900.0).await;
    let body = json!({ "puzzleId": "puzzle-known", "mode": "infinite", "log": [], "clientMs": 60_000 });
    assert_eq!(call(&app, "POST", ATTEMPTS, Some(&who.token), body).await.0, 200);
    let state = start(&app, &who, "easy").await;
    assert_eq!(puzzle_of(&state), "puzzle-first");
    let log = line(&app, &state).await;
    advance(THINKING_MS).await;

    // The answer reads its own puzzle, then the one it picks.
    let reads = Arc::new(AtomicUsize::new(0));
    let noted = Arc::clone(&reads);
    fake_lock(&app).await.on_call = Some(Arc::new(move |called: &str| {
        if called == "puzzles.get" {
            noted.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }));
    let busy = hold_judges(&app).await;
    let mut held = pin!(try_submit(&app, Some(&who.token), id_of(&state), 0, &log));
    run_while_held(held.as_mut(), async || reads.load(Ordering::SeqCst) >= 2).await;
    let path = "/api/puzzles/puzzle-known/solution";
    assert_eq!(call(&app, "GET", path, Some(&who.token), Value::Null).await.0, 200);
    drop(busy);
    let (status, body) = held.await;
    assert_eq!(status, 200, "{body}");
    assert_eq!((puzzle_of(&body), &body["score"]), ("puzzle-good", &json!(1)));
    assert_eq!(stored(&app, id_of(&state)).await.puzzles, ["puzzle-first", "puzzle-good"]);
}

#[tokio::test]
async fn r8358001_the_third_strike_records_no_further_puzzle() {
    let (app, who) = solver(8).await;
    let mut state = start(&app, &who, "easy").await;
    for _ in 0..RUSH_STRIKES {
        state = answer(&app, &who, &state, false).await;
    }
    assert_ne!(state["finishedAt"], Value::Null, "{state}");
    let run = stored(&app, id_of(&state)).await;
    assert_eq!(run.puzzles.len(), run.answered(), "{:?}", run.puzzles);
}

#[tokio::test]
async fn r8358001_a_refused_answer_records_no_next_puzzle() {
    let (app, who) = solver(6).await;
    let state = start(&app, &who, "easy").await;
    let log = line(&app, &state).await;
    advance(THINKING_MS).await;
    let dealt = stored(&app, id_of(&state)).await.puzzles;

    let busy = hold_judges(&app).await;
    let read = watch_for_its_puzzle_read(&app).await;
    let mut held = pin!(try_submit(&app, Some(&who.token), id_of(&state), 0, &log));
    run_while_held(held.as_mut(), async || read.load(Ordering::SeqCst)).await;
    start(&app, &who, "easy").await;
    drop(busy);
    let (status, body) = held.await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(stored(&app, id_of(&state)).await.puzzles, dealt);
}

/// #9854: one solo Rush start deals from a single narrowed read. `rush.candidatesNear` runs once
/// and the full-pool `rush.candidates` never: 8 calls in 4 transactions (the caller lookup, the
/// router's presence touch with its consent read, the pick's narrowed read and puzzle fetch, the
/// start's profile lock, open-run check and insert). Reading the whole pool instead moves the
/// narrowed call to `rush.candidates` and fails the pins below, as would a second serve-check retry; a
/// change that needs a genuinely new read here updates the numbers with a line saying why.
const SOLO_RUSH_START_CALLS: usize = 8;
const SOLO_RUSH_START_BEGINS: usize = 4;

#[tokio::test]
async fn pins_a_solo_rush_pick_to_one_narrowed_read() {
    let (app, who) = solver(4).await;
    fake_lock(&app).await.take_counts();
    let state = start(&app, &who, "easy").await;
    assert!(state["puzzle"]["id"].is_string(), "{state}");
    let (calls, begins) = fake_lock(&app).await.take_counts();
    assert_eq!(
        calls.values().sum::<usize>(),
        SOLO_RUSH_START_CALLS,
        "store calls of one solo Rush start: {calls:?}"
    );
    assert_eq!(begins, SOLO_RUSH_START_BEGINS, "transactions of one solo Rush start");
    assert_eq!(
        calls.get("rush.candidatesNear").copied().unwrap_or(0),
        1,
        "the pick reads the narrowed pool once: {calls:?}"
    );
    assert_eq!(
        calls.get("rush.candidates").copied().unwrap_or(0),
        0,
        "the pick never reads the full pool: {calls:?}"
    );
}

#[tokio::test]
async fn r8358001_an_answer_judged_past_the_deadline_records_no_next_puzzle() {
    let (app, who) = solver(6).await;
    let state = start(&app, &who, "easy").await;
    let log = line(&app, &state).await;
    let deadline = state["deadline"].as_i64().expect("a deadline");
    move_to(deadline).await;
    let dealt = stored(&app, id_of(&state)).await.puzzles;

    let busy = hold_judges(&app).await;
    let read = watch_for_its_puzzle_read(&app).await;
    let mut held = pin!(try_submit(&app, Some(&who.token), id_of(&state), 0, &log));
    run_while_held(held.as_mut(), async || read.load(Ordering::SeqCst)).await;
    advance(RUSH_GRACE_MS).await;
    drop(busy);
    let (status, body) = held.await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        (&body["score"], &body["puzzle"], &body["finishedAt"]),
        (&json!(1), &Value::Null, &Value::Null)
    );
    assert_eq!(stored(&app, id_of(&state)).await.puzzles, dealt);
}

/// `count` Easy puzzles as `solver` has them, with guest play on or off.
async fn guest_app(guest_play: bool, count: usize) -> Arc<App> {
    let switch = if guest_play { "on" } else { "off" };
    let app = test_app_with(TestAppOptions {
        env: vec![("GUEST_PLAY".to_string(), switch.to_string())],
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    for k in 0..count {
        seed(&app, &format!("puzzle-{k:02}"), Tier::Easy, f64::from(RushKind::Easy.aim(k)) + 1.0).await;
    }
    app
}

async fn deal(app: &Arc<App>, token: Option<&str>, query: &str) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", &format!("/api/puzzles/next?{query}"), token, Value::Null).await;
    (status, body)
}

#[tokio::test(start_paused = true)]
async fn r10637004_a_guest_is_dealt_a_climbing_rush_and_nothing_is_stored() {
    let app = guest_app(true, 12).await;
    let mut dealt: Vec<String> = Vec::new();
    for k in 0..12 {
        let (status, body) = deal(&app, None, &format!("rush=easy&dealt={}", dealt.join(","))).await;
        assert_eq!((status, &body["rating"]), (200, &Value::Null), "{body}");
        let id = puzzle_of(&body).to_string();
        assert!(!dealt.contains(&id), "{id} was dealt twice");
        let row = q!(app, puzzles_get(&id)).expect("a stored puzzle");
        let mut shown = row.puzzle.clone();
        shown.solution = None;
        shown.rating = row.glicko.rating.round() as i32;
        assert_eq!(body["puzzle"], serde_json::to_value(shown).expect("the shown puzzle"));
        let off = (row.glicko.rating - f64::from(RushKind::Easy.aim(k))).abs();
        assert!(off <= 200.0, "puzzle {k} is rated {}", row.glicko.rating);
        dealt.push(id);
    }
    let (status, body) = deal(&app, None, &format!("rush=easy&dealt={}", dealt.join(","))).await;
    assert!(status == 503 && code_is(&body, "unavailable"), "{status} {body}");
    let data = fake_lock(&app).await;
    let kept = &data.tables.puzzles;
    assert!(kept.attempts.is_empty() && kept.rushes.is_empty() && kept.profiles.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r10637004_a_guests_rush_has_its_own_limit_and_bounds() {
    let app = guest_app(true, 2).await;
    let most = vec!["gone"; RUSH_BATTLE_PUZZLES].join(",");
    assert_eq!(deal(&app, None, &format!("rush=easy&dealt={most}")).await.0, 200);
    for query in [
        format!("rush=easy&dealt={most},gone"),
        "rush=easy&dealt=a,,b".to_string(),
        "rush=nobody".to_string(),
    ] {
        let (status, body) = deal(&app, None, &query).await;
        assert!(status == 400 && code_is(&body, "bad_request"), "{query}: {status} {body}");
    }
    // Spaced out as an answer's limit is, and still inside the hour.
    for _ in 1..RUSH_SUBMITS_PER_HOUR {
        advance(4_000).await;
        assert_eq!(deal(&app, None, "rush=easy").await.0, 200);
    }
    let (status, body) = deal(&app, None, "rush=easy").await;
    assert!(status == 429 && code_is(&body, "rate_limited"), "{status} {body}");
    let elsewhere =
        json_request("GET", "/api/puzzles/next?rush=easy", &Value::Null, None, Some("198.51.100.9"));
    assert_eq!(send(&app, elsewhere).await.0, 200);
    assert_eq!(deal(&app, None, "tier=easy").await.0, 200, "a single puzzle's limit is its own");
}

#[tokio::test(start_paused = true)]
async fn r10637004_guest_play_off_or_a_signed_in_caller_gets_the_answer_without_a_rush() {
    let off = guest_app(false, 2).await;
    let on = guest_app(true, 2).await;
    let who = account(&on, 1, "Solver").await;
    for (app, token) in [(&off, None), (&on, Some(who.token.as_str()))] {
        let (status, body) = deal(app, token, "rush=easy").await;
        assert!(status == 400 && body.to_string().contains("tier"), "{status} {body}");
    }
    // A Rush that is kept stays an account's, whatever the switch says.
    assert_eq!(try_start(&on, None, "easy").await.0, 401);
}
