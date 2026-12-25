//! #8356: hand-built puzzles for the puzzle routes' and the pool's tests, as `jackioh-run`'s serve tests build
//! theirs: Mr. Vanilla ready on the field and the enemy hero at 4, so one attack is the line. #8357's Daily
//! tests stand them in for the generator, whose Medium and Hard runs take minutes.

use std::sync::{Arc, Mutex};

use jackioh_engine::wire::Action;
use jackioh_run::config::SOLVER_NODES_EASY;
use jackioh_run::puzzle::{Generated, GoalFamily, Puzzle, RatingFeatures, Refused, Tier, band, solve_puzzle};
use jackioh_server::app::App;
use jackioh_server::puzzles::PuzzleRow;
use jackioh_server::puzzles::daily::DailyGenerator;
use serde_json::json;

use crate::support::solved_puzzle::solved_from;
pub use crate::support::solved_puzzle::solved_puzzle;
use crate::support::store::q;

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

/// Every candidate a daily stub was asked for: its seed, tier and goal family.
pub type Asked = Arc<Mutex<Vec<(String, Tier, GoalFamily)>>>;

/// The puzzle a daily stub makes of `seed`: its id names the seed, as the generator's does.
pub fn stub_generated(seed: &str, tier: Tier) -> Result<Generated, Refused> {
    let mut puzzle = solved_puzzle(&format!("puzzle-{seed}"), tier);
    puzzle.rating = band(tier).0;
    let report = solve_puzzle(&puzzle, SOLVER_NODES_EASY).expect("the position builds");
    Ok(Generated { puzzle, report, features: RatingFeatures::default(), candidates: 1, nodes: 1 })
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
