//! §17.5, R9689000: the lab: the puzzle cards' own small rules engine, which plays a turn a thousand times faster
//! than `reduce` does. A Hard deal is searched here to the end, move by move, and only the line it settles on is
//! played on the engine, which judges it as it does a player's. `lab/tests.rs` holds the two to each other.

mod board;
mod deal;
mod kit;
mod moves;
#[cfg(test)]
mod read;
mod search;
mod step;
mod table;
mod theme;

pub(super) use deal::Dealer;
pub use deal::LabAnswer;
pub(super) use kit::Kit;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod theme_tests;

/// The lab's proof of a puzzle's position, or `None` for a board that is not the lab's or a turn past `most` positions.
#[cfg(test)]
pub(super) fn answer_of(
    position: &jackioh_engine::position::GamePosition,
    goal: super::Goal,
    most: usize,
) -> Option<LabAnswer> {
    use jackioh_engine::puzzle::{PuzzlePolicy, build_puzzle_game};
    let kit = Kit::new().ok()?;
    let state = build_puzzle_game(position, goal.stop(PuzzlePolicy::V1)).ok()?;
    deal::answer(&kit, read::read(&kit, &state, position.active)?, goal, most)
}
