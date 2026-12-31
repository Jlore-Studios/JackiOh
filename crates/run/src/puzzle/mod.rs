//! Puzzles (§17): a one-turn puzzle game (the engine's `puzzle`, R8352001) built from a position
//! (`jackioh_engine::position`, R8352000), a goal to reach in it, and the judge that folds a log and reads the
//! goal on the state it reaches (R8352004), the solver that searches a position's turn in full (§17.4,
//! R8353000–R8353003), the generator and its ratings (§17.5, R8354000–R8354002, R8354004) and the serve check
//! (§17.6, R8354003). No card and no game rule knows about a puzzle.
//!
//! The server never sends a puzzle's solution to a client: `Puzzle.solution` serializes only when set, and
//! the generated TypeScript leaves it out.

mod balance;
mod bound;
mod generate;
mod hall;
mod hits;
mod judge;
mod lab;
mod plain;
mod rate;
mod seed;
mod serve;
mod solve;
mod tight;

#[cfg(test)]
mod bound_tests;
#[cfg(test)]
mod generate_tests;
#[cfg(test)]
mod hall_tests;
#[cfg(test)]
mod plain_tests;
#[cfg(test)]
mod rate_tests;
#[cfg(test)]
mod serve_tests;
#[cfg(test)]
mod solve_tests;
#[cfg(test)]
mod tests;

pub use generate::{Generated, GoalFamily, Proof, Refused, generate, puzzle_pool};
pub use hall::{HallPuzzle, hall_of_fame};
pub use judge::judge;
pub use lab::LabAnswer;
pub use rate::{RatingFeatures, band, rate};
pub use seed::{puzzle_day_seed, puzzle_rush_seed, tier_name};
pub use serve::{ServeCheck, revalidate};
pub use solve::{
    FamilyValues, GoalReport, OrderShare, Solution, SolveReport, TreeSize, budget_for, end_state_key, solve,
    solve_bounded, solve_puzzle, transposition_key,
};

use jackioh_engine::catalog::{catalog_version, with_shipped};
use jackioh_engine::position::GamePosition;
use jackioh_engine::puzzle::{PuzzlePolicy, PuzzleStop};
use jackioh_engine::replay::catalog_for;
use jackioh_engine::wire::{Action, ReplayRefusal};
use serde::{Deserialize, Serialize};

/// R767000: under `version`.
pub(crate) fn under_version<T>(version: &str, run: impl FnOnce() -> T) -> Result<T, ReplayRefusal> {
    if version == catalog_version() {
        return Ok(run());
    }
    catalog_for(version, catalog_version()).map(|shipped| with_shipped(shipped, run))
}

/// R8352004: what a puzzle asks of its solver (§17.2), read on the state its log reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(
        export,
        export_to = "../../../apps/web/src/wire/generated/",
        rename = "PuzzleGoal"
    )
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Goal {
    /// The enemy hero dies on the solver's turn.
    Lethal,
    /// After Submit, the solver's unit row matches the enemy's lane by lane (R8352005).
    Mirror,
    /// After Submit, the enemy's unit row is empty.
    ClearBoard,
    /// R9689001: after Submit, neither side has a Unit or a backrow card on the field.
    ClearAll,
    /// The solver's hero lives through the enemy's turn, played by the puzzle's policy (§17.3).
    Survive,
    /// After Submit, the solver's hero has at least `n` health.
    ReachHealth { n: i32 },
    /// The solver wins the game, by any means.
    Win,
}

impl Goal {
    /// R8352001: where a puzzle with this goal stops: Survive after the enemy's turn, the rest at Submit.
    pub fn stop(self, policy: PuzzlePolicy) -> PuzzleStop {
        match self {
            Goal::Survive => PuzzleStop::AfterEnemyTurn { policy },
            _ => PuzzleStop::AfterSubmit,
        }
    }
}

/// §17.1: a puzzle's difficulty band.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(
        export,
        export_to = "../../../apps/web/src/wire/generated/",
        rename = "PuzzleTier"
    )
)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    Easy,
    Medium,
    Hard,
    HallOfFame,
}

/// §17.1: a solution: the solver's log and the `hash_state` it reaches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PuzzleSolution {
    pub log: Vec<Action>,
    pub final_hash: String,
}

/// §17.1: one puzzle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Puzzle {
    pub id: String,
    /// The catalog version it is built and judged under (R767000).
    pub catalog_version: String,
    /// The generator version that made it.
    pub generator_version: u32,
    /// The enemy's policy in a Survive puzzle's turn (R8352002); every puzzle names one.
    pub policy_version: PuzzlePolicy,
    pub tier: Tier,
    pub goal: Goal,
    pub position: GamePosition,
    pub rating: i32,
    /// The known solution, kept on the server: never sent to a client.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub solution: Option<PuzzleSolution>,
}

impl Puzzle {
    /// R8352001: where this puzzle's game stops.
    pub fn stop(&self) -> PuzzleStop {
        self.goal.stop(self.policy_version)
    }
}

/// R8352004: the judge's answer: whether the log solves the puzzle, why, and the `hash_state` it reached
/// (absent when no game was built).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(
        export,
        export_to = "../../../apps/web/src/wire/generated/",
        rename = "PuzzleVerdict"
    )
)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub solved: bool,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub final_hash: Option<String>,
}
