//! R8352001: the puzzle game (§17.1), built from a position (R8352000); `GameState.puzzle` names its solver
//! and its stop. Its rules are every other game's; without `puzzle` a game hashes as before.

use serde::{Deserialize, Serialize};

use crate::position::{GamePosition, build_position};
use crate::state::GameState;
use crate::wire::{PLAYER_IDS, PlayerId, opponent_of};

/// R8352002: the enemy's frozen policy in a Survive puzzle.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum PuzzlePolicy {
    V1,
}

/// R8352001: where a puzzle game ends.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PuzzleStop {
    AfterSubmit,
    AfterEnemyTurn { policy: PuzzlePolicy },
}

/// R8352001: `GameState.puzzle`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PuzzleGame {
    pub solver: PlayerId,
    pub stop: PuzzleStop,
}

/// R8352001: whether `state` is a puzzle game.
pub fn is_puzzle(state: &GameState) -> bool {
    state.puzzle.is_some()
}

/// R8352001: `position` as a puzzle game, the active player its solver, R82 off for both seats.
pub fn build_puzzle_game(position: &GamePosition, stop: PuzzleStop) -> Result<GameState, String> {
    let mut state = build_position(position)?;
    state.puzzle = Some(PuzzleGame {
        solver: position.active,
        stop,
    });
    for player in PLAYER_IDS {
        state.players[player].auto_end_turn = Some(false);
    }
    Ok(state)
}

/// R8352001: the game ends now that `ended`'s turn has run its end-of-turn steps.
pub fn stops_after_turn_of(state: &GameState, ended: PlayerId) -> bool {
    match state.puzzle {
        None => false,
        Some(PuzzleGame {
            solver,
            stop: PuzzleStop::AfterSubmit,
        }) => ended == solver,
        Some(PuzzleGame {
            solver,
            stop: PuzzleStop::AfterEnemyTurn { .. },
        }) => ended == opponent_of(solver),
    }
}

/// R8352002: the policy playing the enemy's turn, while it is the enemy's.
pub fn enemy_policy(state: &GameState) -> Option<PuzzlePolicy> {
    let PuzzleGame {
        solver,
        stop: PuzzleStop::AfterEnemyTurn { policy },
    } = state.puzzle?
    else {
        return None;
    };
    (state.active == opponent_of(solver)).then_some(policy)
}
