//! §17.14, R8365002: the Hall of Fame.

use serde::{Deserialize, Serialize};

use super::Puzzle;

/// One of its puzzles, with its solution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HallPuzzle {
    pub title: String,
    pub puzzle: Puzzle,
}

/// The puzzles in the order of their ramp.
pub fn hall_of_fame() -> Vec<HallPuzzle> {
    serde_json::from_str(include_str!("hall_of_fame.json")).expect("hall_of_fame.json")
}
