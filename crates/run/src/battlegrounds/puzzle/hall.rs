//! §18.15, R9975000: Battlegrounds' own Puzzle Hall of Fame, twenty puzzles chosen by hand.

use serde::{Deserialize, Serialize};

use super::{BgPuzzle, BgPuzzleGoal, BgPuzzlePosition, bg_puzzle_seeds, bg_puzzle_version};
use crate::battlegrounds::{BgAction, BgContent};
use crate::puzzle::Tier;

/// The one thing a puzzle of the Hall turns on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BgHallIdea {
    /// Who attacks first.
    Order,
    /// Taunt on the right Unit, in the right lane.
    Taunt,
    /// A third copy left alone.
    TripleHeld,
    /// A Unit sold to afford the third copy.
    SaleForFusion,
    Trap,
    SmallBeatsBig,
    HeroPower,
}

/// An entry as `hall_of_fame.json` has it. It names no version: a content version moves with any wording, and the
/// tests judge every answer again on each build (R9975000).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    id: String,
    title: String,
    hint: String,
    idea: String,
    turns_on: BgHallIdea,
    tier: Tier,
    rating: i32,
    goal: BgPuzzleGoal,
    position: BgPuzzlePosition,
    solution: Vec<BgAction>,
    tempting: Vec<BgAction>,
}

/// One of its puzzles. A client is sent `id`, `title`, `hint`, `tier`, `rating` and `puzzle`, and no more: the rest
/// gives the answer away.
#[derive(Clone, Debug)]
pub struct BgHallPuzzle {
    pub id: String,
    pub title: String,
    pub hint: String,
    /// What it teaches, in a sentence.
    pub idea: String,
    pub turns_on: BgHallIdea,
    pub tier: Tier,
    /// Set by hand (R9975000).
    pub rating: i32,
    pub puzzle: BgPuzzle,
    pub solution: Vec<BgAction>,
    /// The line a player tries first, which misses for want of the idea.
    pub tempting: Vec<BgAction>,
}

/// The puzzles in the order of their ramp, under the version of `content`.
pub fn bg_hall_of_fame(content: &BgContent) -> Vec<BgHallPuzzle> {
    let version = bg_puzzle_version(content);
    let written: Vec<Written> =
        serde_json::from_str(include_str!("hall_of_fame.json")).expect("hall_of_fame.json");
    let puzzles = written.into_iter().map(|entry| BgHallPuzzle {
        puzzle: BgPuzzle {
            version: version.clone(),
            position: entry.position,
            goal: entry.goal,
            seeds: bg_puzzle_seeds(&entry.id),
        },
        id: entry.id,
        title: entry.title,
        hint: entry.hint,
        idea: entry.idea,
        turns_on: entry.turns_on,
        tier: entry.tier,
        rating: entry.rating,
        solution: entry.solution,
        tempting: entry.tempting,
    });
    puzzles.collect()
}
