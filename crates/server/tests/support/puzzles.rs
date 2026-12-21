//! #8356: hand-built puzzles for the puzzle routes' and the pool's tests, as `jackioh-run`'s serve tests build
//! theirs: Mr. Vanilla ready on the field and the enemy hero at 4, so one attack is the line.

use jackioh_engine::catalog::catalog_version;
use jackioh_engine::puzzle::PuzzlePolicy;
use jackioh_engine::wire::Action;
use jackioh_run::config::{PUZZLE_GENERATOR_VERSION, SOLVER_NODES_EASY};
use jackioh_run::puzzle::{Goal, Puzzle, PuzzleSolution, Tier, judge, solve_puzzle};
use jackioh_server::app::App;
use jackioh_server::puzzles::PuzzleRow;
use serde_json::json;

use crate::support::store::q;

/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";
/// Core #44, True Strike: a 1-cost Spell dealing 4 damage.
pub const SPELL: &str = "core-044";

/// The Lethal puzzle `id` of `tier`, its winning line stored as its solution.
pub fn solved_puzzle(id: &str, tier: Tier) -> Puzzle {
    solved_from(
        id,
        tier,
        json!({
            "seed": "r8356000-puzzle", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "health": 4 },
        }),
    )
}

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

fn solved_from(id: &str, tier: Tier, position: serde_json::Value) -> Puzzle {
    jackioh_cards::register_all();
    let mut puzzle = Puzzle {
        id: id.to_string(),
        catalog_version: catalog_version().to_string(),
        generator_version: PUZZLE_GENERATOR_VERSION,
        policy_version: PuzzlePolicy::V1,
        tier,
        goal: Goal::Lethal,
        position: serde_json::from_value(position).expect("a position"),
        rating: 0,
        solution: None,
    };
    let report = solve_puzzle(&puzzle, SOLVER_NODES_EASY).expect("the position builds");
    let line = report.goal.and_then(|goal| goal.line).expect("a winning line");
    let verdict = judge(&puzzle, &line);
    assert!(verdict.solved, "{verdict:?}");
    puzzle.solution = Some(PuzzleSolution { log: line, final_hash: verdict.final_hash.expect("a hash") });
    puzzle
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
