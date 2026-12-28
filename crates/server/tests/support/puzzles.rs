//! #8356: hand-built puzzles for the puzzle routes' and the pool's tests, as `jackioh-run`'s serve tests build
//! theirs: Mr. Vanilla ready on the field and the enemy hero at 4, so one attack is the line. #8357's Daily
//! tests stand them in for the generator, whose Medium and Hard runs take minutes.

use std::sync::{Arc, Mutex};

use jackioh_engine::wire::Action;
use jackioh_run::config::SOLVER_NODES_EASY;
use jackioh_run::puzzle::{
    Generated, GoalFamily, Proof, Puzzle, RatingFeatures, Refused, Tier, band, solve_puzzle,
};
use jackioh_server::app::App;
use jackioh_server::config::PUZZLE_POOL_BUCKET_WIDTH;
use jackioh_server::puzzles::daily::DailyGenerator;
use jackioh_server::puzzles::{AttemptMode, AttemptRow, PuzzleRow};
use serde_json::json;

use crate::support::solved_puzzle::solved_from;
pub use crate::support::solved_puzzle::solved_puzzle;
use crate::support::store::{fake_lock, q};

/// Core #44, True Strike: a 1-cost Spell dealing 4 damage.
pub const SPELL: &str = "core-044";

/// A Lethal puzzle `id` whose winning line plays `SPELL` from the hand.
pub fn spell_puzzle(id: &str, tier: Tier) -> Puzzle {
    solved_from(
        id,
        tier,
        json!({
            "seed": "r8356000-spell", "turn": 9, "active": "p1",
            "p1": { "hand": [SPELL], "mana": 1 },
            "p2": { "health": 4 },
        }),
    )
}

/// The stored winning line of `puzzle`.
pub fn line_of(puzzle: &Puzzle) -> Vec<Action> {
    puzzle.solution.as_ref().expect("a solution").log.clone()
}

/// `puzzle` stored as a generated puzzle rated `rating`.
pub async fn seed_puzzle(app: &App, puzzle: Puzzle, rating: f64) -> PuzzleRow {
    let mut row = PuzzleRow::generated(puzzle, "test-seed", 1);
    row.glicko.rating = rating;
    assert!(q!(app, puzzles_insert(&row)), "{} was stored before", row.puzzle.id);
    row
}

/// A solved Lethal puzzle `id` of `tier` stored at `rating`.
pub async fn seed(app: &App, id: &str, tier: Tier, rating: f64) -> PuzzleRow {
    seed_puzzle(app, solved_puzzle(id, tier), rating).await
}

/// The middle of each of `tier`'s rating buckets (R8356003).
pub fn bucket_middles(tier: Tier) -> Vec<f64> {
    let (low, high) = band(tier);
    (0..(high - low) / PUZZLE_POOL_BUCKET_WIDTH)
        .map(|bucket| f64::from(low + bucket * PUZZLE_POOL_BUCKET_WIDTH + PUZZLE_POOL_BUCKET_WIDTH / 2))
        .collect()
}

/// `count` generated puzzles of `tier` pushed straight into the fake's table, rated going round `ratings`;
/// their ids.
pub async fn stock(app: &App, tier: Tier, count: i64, ratings: &[f64]) -> Vec<String> {
    let puzzle = solved_puzzle("stocked", tier);
    let mut fake = fake_lock(app).await;
    let puzzles = &mut fake.tables.puzzles.puzzles;
    (0..usize::try_from(count).expect("a count"))
        .map(|k| {
            let mut row = PuzzleRow::generated(puzzle.clone(), "test-seed", 1);
            row.puzzle.id = format!("stocked-{}", puzzles.len());
            row.glicko.rating = ratings[k % ratings.len()];
            let id = row.puzzle.id.clone();
            puzzles.push(row);
            id
        })
        .collect()
}

/// An attempt of `profile`'s on each of `puzzles`, pushed straight into the fake's table.
pub async fn tried(app: &App, profile: &str, puzzles: &[String]) {
    let mut fake = fake_lock(app).await;
    let attempts = &mut fake.tables.puzzles.attempts;
    attempts.extend(puzzles.iter().map(|puzzle| AttemptRow {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id: profile.to_string(),
        puzzle_id: puzzle.clone(),
        mode: AttemptMode::Infinite,
        rated: false,
        solved: false,
        counted: false,
        solution_seen: false,
        log: Vec::new(),
        client_ms: 0,
        at: 1,
        rush_run: None,
    }));
}

/// The ids of the puzzles of `tier` the fake holds.
pub async fn ids_of(app: &App, tier: Tier) -> Vec<String> {
    let fake = fake_lock(app).await;
    let puzzles = fake.tables.puzzles.puzzles.iter();
    puzzles.filter(|row| row.puzzle.tier == tier).map(|row| row.puzzle.id.clone()).collect()
}

/// Every candidate a daily stub was asked for: its seed, tier and goal family.
pub type Asked = Arc<Mutex<Vec<(String, Tier, GoalFamily)>>>;

/// The puzzle a daily stub makes of `seed`: its id names the seed, as the generator's does.
pub fn stub_generated(seed: &str, tier: Tier) -> Result<Generated, Refused> {
    let mut puzzle = solved_puzzle(&format!("puzzle-{seed}"), tier);
    puzzle.rating = band(tier).0;
    let report = Box::new(solve_puzzle(&puzzle, SOLVER_NODES_EASY).expect("the position builds"));
    let proof = Proof::Solver { report, features: RatingFeatures::default() };
    Ok(Generated { puzzle, proof, candidates: 1, nodes: 1 })
}

/// A daily generator that makes a puzzle of every seed `keep` takes and refuses the rest, noting each.
pub fn daily_stub(keep: impl Fn(&str, Tier) -> bool + Send + Sync + 'static) -> (DailyGenerator, Asked) {
    let asked: Asked = Arc::default();
    let noted = Arc::clone(&asked);
    let generator: DailyGenerator = Arc::new(move |seed: &str, tier, family, _version: &str| {
        noted.lock().expect("the candidates").push((seed.to_string(), tier, family));
        if keep(seed, tier) {
            stub_generated(seed, tier)
        } else {
            Err(Refused { reason: "no".to_string(), candidates: 1, nodes: 1, dropped: Vec::new() })
        }
    });
    (generator, asked)
}
