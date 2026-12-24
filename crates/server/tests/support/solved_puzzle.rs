//! #8356: the hand-built Lethal puzzle the puzzle tests store, apart from `puzzles` so the store tests
//! (`server_store`) can build one too.

use jackioh_engine::catalog::catalog_version;
use jackioh_engine::puzzle::PuzzlePolicy;
use jackioh_run::config::{PUZZLE_GENERATOR_VERSION, SOLVER_NODES_EASY};
use jackioh_run::puzzle::{Goal, Puzzle, PuzzleSolution, Tier, judge, solve_puzzle};
use serde_json::json;

/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";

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

/// The Lethal puzzle `id` of `position`, solved.
pub fn solved_from(id: &str, tier: Tier, position: serde_json::Value) -> Puzzle {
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
