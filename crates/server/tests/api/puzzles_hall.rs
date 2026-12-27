//! §17.15: the Puzzle Hall of Fame's progress (`src/puzzles/hall.rs`; issue #8366): its puzzles stored and
//! shown (R8366000), what a solve counts for (R8366001), when a solution is shown (R8366002) and the card
//! backs 10 and 20 solves earn (R8366003), with stand-ins for the puzzles part 14 authors.

use std::sync::Arc;

use jackioh_run::puzzle::{HallPuzzle, Puzzle, Tier};
use jackioh_server::app::App;
use jackioh_server::config::HALL_OF_FAME_REWARD_SOLVES;
use jackioh_server::economy::store::EconomyReason;
use jackioh_server::puzzles::{PuzzleKind, PuzzleProfile, PuzzleRow};
use serde_json::{Value, json};

use crate::support::deps::{call, call_with_key, empty_test_app};
use crate::support::puzzles::{line_of, solved_puzzle, spell_puzzle};
use crate::support::store::{Account, account, advance, fake_lock, q};

const HALL: &str = "/api/puzzles/hall";
const ATTEMPTS: &str = "/api/puzzles/attempts";
const THINKING_MS: i64 = 60_000;
const PROOF: &str = "card-back-proof-by-construction";
const QED: &str = "card-back-qed";
/// The stand-ins' ratings climb from Medium's band into Hard's at the sixth.
const FIRST_RATING: i32 = 1200;
const RATING_STEP: i32 = 80;

fn id_of(number: usize) -> String {
    format!("hof-{number:02}")
}

fn stand_ins(of: impl Fn(&str, Tier) -> Puzzle) -> Vec<HallPuzzle> {
    let puzzle = of("hof", Tier::HallOfFame);
    let twenty = *HALL_OF_FAME_REWARD_SOLVES.last().expect("a last reward") as usize;
    (1..=twenty)
        .zip(0..)
        .map(|(number, step)| HallPuzzle {
            title: format!("Stand-in {number}"),
            puzzle: Puzzle { id: id_of(number), rating: FIRST_RATING + RATING_STEP * step, ..puzzle.clone() },
        })
        .collect()
}

async fn solver() -> (Arc<App>, Account) {
    tokio::time::pause();
    let app = empty_test_app().await;
    app.puzzles.hall.set_puzzles(stand_ins(solved_puzzle)).await;
    let who = account(&app, 1, "Solver").await;
    (app, who)
}

async fn hall(app: &Arc<App>, token: Option<&str>) -> Value {
    let (status, _, body) = call(app, "GET", HALL, token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn try_at(app: &Arc<App>, token: Option<&str>, number: usize, solve: bool, client_ms: i64) -> Value {
    let log = if solve { line_of(&stored(app, number).await.puzzle) } else { Vec::new() };
    let body = json!({ "puzzleId": id_of(number), "mode": "hall", "log": log, "clientMs": client_ms });
    let (status, _, answer) = call(app, "POST", ATTEMPTS, token, body).await;
    assert_eq!(status, 200, "{answer}");
    answer
}

async fn solve(app: &Arc<App>, who: &Account, number: usize) -> Value {
    let answer = try_at(app, Some(&who.token), number, true, THINKING_MS).await;
    assert_eq!(answer["verdict"]["solved"], json!(true), "{answer}");
    answer
}

async fn stored(app: &App, number: usize) -> PuzzleRow {
    q!(app, puzzles_get(&id_of(number))).expect("the puzzle is stored")
}

async fn profile(app: &App, who: &Account) -> PuzzleProfile {
    q!(app, puzzle_profiles_get(&who.id)).expect("a puzzle profile")
}

/// The card backs `who`'s ledger says the Hall of Fame paid, each also owned.
async fn backs(app: &App, who: &Account) -> Vec<String> {
    let ledger = q!(app, economy_ledger_get(&who.id));
    let owned = q!(app, economy_cosmetics_get(&who.id));
    let paid: Vec<String> = ledger
        .cosmetics
        .into_iter()
        .filter(|row| [PROOF, QED].contains(&row.cosmetic_id.as_str()))
        .map(|row| {
            assert_eq!((row.reason, row.delta, row.dev), (EconomyReason::Track, 1, false));
            row.cosmetic_id
        })
        .collect();
    for back in [PROOF, QED] {
        assert_eq!(owned.account.iter().any(|id| id == back), paid.iter().any(|id| id == back), "{back}");
    }
    paid
}

fn solved_ids(body: &Value) -> Vec<&str> {
    let puzzles = body["puzzles"].as_array().expect("puzzles");
    puzzles
        .iter()
        .filter(|entry| entry["solved"] == json!(true))
        .map(|entry| entry["puzzle"]["id"].as_str().expect("an id"))
        .collect()
}

#[tokio::test]
async fn r8366000_the_puzzles_are_stored_once_and_shown_in_order_without_a_solution() {
    let (app, who) = solver().await;
    for token in [Some(who.token.as_str()), None, Some(who.token.as_str())] {
        let body = hall(&app, token).await;
        let puzzles = body["puzzles"].as_array().expect("puzzles");
        assert_eq!(puzzles.len(), 20);
        assert_eq!(puzzles[0]["title"], json!("Stand-in 1"));
        assert_eq!(puzzles[0]["puzzle"]["rating"], json!(FIRST_RATING));
        assert_eq!(puzzles[19]["puzzle"]["id"], json!("hof-20"));
        assert!(puzzles.iter().all(|entry| entry["puzzle"]["position"].is_object()));
        assert_eq!(solved_ids(&body), Vec::<&str>::new());
        assert_eq!(body["solved"], json!(0));
        assert_eq!(
            body["rewards"],
            json!([{ "cosmeticId": PROOF, "at": 10 }, { "cosmeticId": QED, "at": 20 }])
        );
        let text = body.to_string();
        for never in ["solution", "finalHash", "\"log\""] {
            assert!(!text.contains(never), "{never}");
        }
    }
    let held = fake_lock(&app).await.tables.puzzles.puzzles.clone();
    assert_eq!(held.len(), 20);
    assert!(held.iter().all(|row| row.kind == PuzzleKind::Hall && row.puzzle.solution.is_some()));
}

#[tokio::test]
async fn r8366000_an_attempt_stores_the_puzzles_too_and_a_changed_one_keeps_its_solvers() {
    let (app, who) = solver().await;
    let line = line_of(&solved_puzzle("hof", Tier::HallOfFame));
    let body = json!({ "puzzleId": id_of(1), "mode": "hall", "log": line, "clientMs": THINKING_MS });
    let (status, _, answer) = call(&app, "POST", ATTEMPTS, Some(&who.token), body).await;
    assert_eq!((status, &answer["counted"]), (200, &json!(true)), "{answer}");
    q!(app, puzzles_retire(&id_of(1), 5, "rules_changed"));

    // A later build carries it re-authored.
    let changed = stand_ins(spell_puzzle);
    app.puzzles.hall.set_puzzles(changed.clone()).await;
    let body = hall(&app, Some(&who.token)).await;
    assert_eq!(solved_ids(&body), ["hof-01"]);
    let row = stored(&app, 1).await;
    assert_eq!(row.puzzle, changed[0].puzzle);
    assert_eq!((row.retired_at, row.attempts, row.solves), (None, 1, 1));
    assert_eq!(fake_lock(&app).await.tables.puzzles.puzzles.len(), 20);
}

#[tokio::test]
async fn r8366001_a_solve_moves_no_rating_and_counts_once_in_its_ratings_band() {
    let (app, who) = solver().await;
    hall(&app, Some(&who.token)).await;
    let failed = try_at(&app, Some(&who.token), 1, false, THINKING_MS).await;
    assert_eq!((&failed["rated"], &failed["counted"]), (&json!(false), &json!(false)), "{failed}");
    advance(THINKING_MS).await;
    for number in [1, 1, 6] {
        let answer = solve(&app, &who, number).await;
        assert_eq!((&answer["rated"], &answer["rating"]), (&json!(false), &Value::Null), "{answer}");
    }
    let row = profile(&app, &who).await;
    assert_eq!((row.solved.easy, row.solved.medium, row.solved.hard, row.hall_solved), (0, 1, 1, 2));
    assert_eq!((row.puzzle_rated, row.puzzle), (0, PuzzleProfile::start(&who.id, 0).puzzle));
    assert_eq!(stored(&app, 1).await.glicko.rating, f64::from(FIRST_RATING));
    let body = hall(&app, Some(&who.token)).await;
    assert_eq!(solved_ids(&body), ["hof-01", "hof-06"]);
    assert_eq!(body["solved"], json!(2));
}

#[tokio::test]
async fn r8366001_a_guests_solve_is_judged_and_kept_nowhere() {
    let (app, _) = solver().await;
    hall(&app, None).await;
    let answer = try_at(&app, None, 3, true, THINKING_MS).await;
    assert_eq!((&answer["verdict"]["solved"], &answer["counted"]), (&json!(true), &json!(false)));
    assert_eq!(answer["granted"], json!([]));
    assert!(fake_lock(&app).await.tables.puzzles.attempts.is_empty());
}

#[tokio::test]
async fn r8366002_a_solution_is_shown_only_once_the_puzzle_is_solved() {
    let (app, who) = solver().await;
    hall(&app, Some(&who.token)).await;
    let path = format!("/api/puzzles/{}/solution", id_of(2));
    // Failed, then solved too fast to count: neither opens it, so the solve can still be made.
    try_at(&app, Some(&who.token), 2, false, THINKING_MS).await;
    let fast = try_at(&app, Some(&who.token), 2, true, 0).await;
    assert_eq!((&fast["tooFast"], &fast["counted"]), (&json!(true), &json!(false)), "{fast}");
    let (status, _, body) = call(&app, "GET", &path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 409, "{body}");
    advance(THINKING_MS).await;
    assert_eq!(solve(&app, &who, 2).await["counted"], json!(true));
    let (status, _, body) = call(&app, "GET", &path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["log"], json!(line_of(&stored(&app, 2).await.puzzle)));
}

#[tokio::test]
async fn r8366003_the_tenth_and_the_twentieth_solve_each_grant_their_card_back_once() {
    let (app, who) = solver().await;
    hall(&app, Some(&who.token)).await;
    advance(THINKING_MS).await;
    // In any order: the last first.
    for (done, number) in (1..=20usize).zip((1..=20).rev()) {
        let answer = solve(&app, &who, number).await;
        let expected = match done {
            10 => json!([PROOF]),
            20 => json!([QED]),
            _ => json!([]),
        };
        assert_eq!(answer["granted"], expected, "solve {done}");
        // Solved again it counts no more, so it grants nothing.
        assert_eq!(solve(&app, &who, number).await["granted"], json!([]), "solve {done} again");
        let owned: &[&str] = match done {
            0..=9 => &[],
            10..=19 => &[PROOF],
            _ => &[PROOF, QED],
        };
        assert_eq!(backs(&app, &who).await, owned, "after {done}");
    }
    assert_eq!(hall(&app, Some(&who.token)).await["granted"], json!([]));
    assert_eq!(backs(&app, &who).await, [PROOF, QED]);
}

#[tokio::test]
async fn r9529000_a_resent_solve_names_the_card_back_it_earned() {
    let (app, who) = solver().await;
    hall(&app, Some(&who.token)).await;
    advance(THINKING_MS).await;
    for number in 1..10 {
        solve(&app, &who, number).await;
    }
    let log = line_of(&stored(&app, 10).await.puzzle);
    let body = json!({ "puzzleId": id_of(10), "mode": "hall", "log": log, "clientMs": THINKING_MS });
    let key = "00000000-0000-4000-8000-000000009529";
    let mut answers = Vec::new();
    for _ in 0..2 {
        let (status, _, answer) =
            call_with_key(&app, "POST", ATTEMPTS, Some(&who.token), body.clone(), key).await;
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["granted"], json!([PROOF]), "{answer}");
        answers.push(answer);
    }
    assert_eq!(answers[0], answers[1]);
    assert_eq!(backs(&app, &who).await, [PROOF]);
    assert_eq!(profile(&app, &who).await.hall_solved, 10);
}

#[tokio::test]
async fn r8366003_a_player_already_past_a_count_gets_its_card_back_on_the_next_read() {
    let (app, who) = solver().await;
    for (solved, granted) in [(9, json!([])), (12, json!([PROOF])), (12, json!([])), (20, json!([QED]))] {
        let mut row = q!(app, puzzle_profiles_lock(&PuzzleProfile::start(&who.id, 0)));
        row.hall_solved = solved;
        q!(app, puzzle_profiles_put(&row));
        assert_eq!(hall(&app, Some(&who.token)).await["granted"], granted, "{solved} solved");
    }
    assert_eq!(backs(&app, &who).await, [PROOF, QED]);
}

#[tokio::test]
async fn r8366003_the_economy_off_grants_nothing_and_the_read_after_it_is_on_does() {
    let mut app = empty_test_app().await;
    Arc::get_mut(&mut app).expect("the test app has no second handle yet").economy_live = false;
    app.puzzles.hall.set_puzzles(stand_ins(solved_puzzle)).await;
    let who = account(&app, 1, "Solver").await;
    q!(app, puzzle_profiles_put(&PuzzleProfile { hall_solved: 10, ..PuzzleProfile::start(&who.id, 0) }));
    assert_eq!(hall(&app, Some(&who.token)).await["granted"], json!([]));
    assert_eq!(backs(&app, &who).await, Vec::<String>::new());
}
