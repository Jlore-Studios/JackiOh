//! R8352004: the judge. It builds the puzzle's game under its catalog version (R767000: the build's own
//! catalog for its own version, a carried one for an older, `earlier_patch` for any other), folds the log,
//! and reads the goal on the state it reaches. A log it did not write is untrusted, so it holds it strict:
//! only the solver's own moves, each accepted, none after the game ended and at most `PUZZLE_LOG_MAX_ACTIONS`.

use jackioh_engine::layers::unit_view;
use jackioh_engine::puzzle::build_puzzle_game;
use jackioh_engine::reduce::reduce;
use jackioh_engine::replay::hash_state;
use jackioh_engine::state::{CardInstance, GameState};
use jackioh_engine::wire::{
    Action, ActionBody, GameOverReason, PLAYER_IDS, PlayerId, Position, Row, Winner, opponent_of,
};
use jackioh_engine::zones::{BOTH_ROWS, card_at, slots_of};

use super::{Goal, Puzzle, Verdict, under_version};
use crate::config::PUZZLE_LOG_MAX_ACTIONS;

fn unsolved(reason: impl Into<String>, state: Option<&GameState>) -> Verdict {
    Verdict {
        solved: false,
        reason: reason.into(),
        final_hash: state.map(hash_state),
    }
}

/// R8352004: whether `log` solves `puzzle`, why, and the final `hash_state`.
pub fn judge(puzzle: &Puzzle, log: &[Action]) -> Verdict {
    if log.len() > PUZZLE_LOG_MAX_ACTIONS {
        return unsolved(
            format!(
                "the log holds {} actions, more than the {PUZZLE_LOG_MAX_ACTIONS} a puzzle's turn may take",
                log.len()
            ),
            None,
        );
    }
    under_version(&puzzle.catalog_version, || judge_under_catalog(puzzle, log)).unwrap_or_else(|refusal| {
        unsolved(
            format!(
                "this build cannot judge catalog version {} ({refusal})",
                puzzle.catalog_version
            ),
            None,
        )
    })
}

/// R8352004: a move the solver may make in a puzzle; a system action (a timeout, a disconnect, the
/// ceiling), a setting, a sandbox tool, a mulligan, a draw offer or an emote is none.
pub(super) fn is_solver_move(body: &ActionBody) -> bool {
    matches!(
        body,
        ActionBody::Play { .. }
            | ActionBody::Attack { .. }
            | ActionBody::SwitchPosition { .. }
            | ActionBody::Activate { .. }
            | ActionBody::ActivatePower { .. }
            | ActionBody::Answer { .. }
            | ActionBody::EndTurn
            | ActionBody::Trade { .. }
            | ActionBody::Disenchant { .. }
            | ActionBody::MarketBuy { .. }
            | ActionBody::Concede
    )
}

fn judge_under_catalog(puzzle: &Puzzle, log: &[Action]) -> Verdict {
    let mut state = match build_puzzle_game(&puzzle.position, puzzle.stop()) {
        Ok(state) => state,
        Err(why) => return unsolved(format!("the puzzle's position is refused: {why}"), None),
    };
    let solver = puzzle.position.active;
    for (at, action) in log.iter().enumerate() {
        if state.result.is_some() {
            return unsolved(format!("action {at} comes after the game ended"), Some(&state));
        }
        if action.player_id != solver {
            return unsolved(
                format!("action {at} is not the solver's ({})", solver.as_str()),
                Some(&state),
            );
        }
        if !is_solver_move(&action.body) {
            return unsolved(
                format!("action {at} ({}) is no move a puzzle takes", action.action_type()),
                Some(&state),
            );
        }
        // R9991001: a browser's log says nothing of what the judge decided; this build asks its own.
        let action = Action {
            judged: Vec::new(),
            ..action.clone()
        };
        let result = reduce(&state, &action);
        if let Some(error) = result.error {
            return unsolved(format!("action {at} was refused: {error}"), Some(&state));
        }
        state = result.state;
    }
    let (solved, reason) = read_goal(&state, solver, puzzle.goal);
    Verdict {
        solved,
        reason,
        final_hash: Some(hash_state(&state)),
    }
}

/// R8352004: the goal read on the final state. Losing the solver's own hero fails every goal.
pub(super) fn read_goal(state: &GameState, solver: PlayerId, goal: Goal) -> (bool, String) {
    let enemy = opponent_of(solver);
    let fail = |why: &str| (false, why.to_string());
    let won = state
        .result
        .is_some_and(|result| result.winner == Winner::from(solver));
    let lost = state
        .result
        .is_some_and(|result| result.winner == Winner::from(enemy))
        || state.players[solver].hero.health <= 0;
    if lost {
        return fail("the solver's hero was lost");
    }
    let submitted = state
        .result
        .is_some_and(|result| result.reason == GameOverReason::PuzzleSubmitted);
    match goal {
        Goal::Lethal => {
            if won
                && state
                    .result
                    .is_some_and(|result| result.reason == GameOverReason::HeroDeath)
            {
                (true, "the enemy hero fell on the solver's turn".to_string())
            } else {
                fail("the enemy hero did not fall on the solver's turn")
            }
        }
        Goal::Win => {
            if won {
                (true, "the solver won".to_string())
            } else {
                fail("the solver did not win")
            }
        }
        Goal::Survive => {
            if won {
                (true, "the solver won before the enemy's turn ended".to_string())
            } else if submitted {
                (
                    true,
                    "the solver's hero lived through the enemy's turn".to_string(),
                )
            } else {
                fail("the enemy's turn did not end")
            }
        }
        Goal::ClearBoard | Goal::ClearAll | Goal::ReachHealth { .. } | Goal::Mirror if !submitted => {
            fail("the turn was not submitted")
        }
        Goal::ClearBoard => {
            if unit_row(state, enemy).iter().all(Option::is_none) {
                (true, "the enemy's unit row is empty".to_string())
            } else {
                fail("a unit still stands in the enemy's unit row")
            }
        }
        Goal::ClearAll => match permanents(state) {
            0 => (true, "no permanent is left on the field".to_string()),
            1 => fail("a permanent still stands"),
            left => fail(&format!("{left} permanents still stand")),
        },
        Goal::ReachHealth { n } => {
            let health = state.players[solver].hero.health;
            if health >= n {
                (
                    true,
                    format!("the solver's hero has {health} health, at least {n}"),
                )
            } else {
                fail(&format!("the solver's hero has {health} health, below {n}"))
            }
        }
        Goal::Mirror => mirror(state, solver, enemy),
    }
}

/// A side's unit row, lane 1 to 5: each zone's top.
pub(super) fn unit_row(state: &GameState, player: PlayerId) -> Vec<Option<&CardInstance>> {
    slots_of(player, Row::Units)
        .into_iter()
        .map(|slot| card_at(state, slot))
        .collect()
}

/// R9689001: the Units and backrow cards on the field, both sides', face-down ones included; a Stack is one.
pub(super) fn permanents(state: &GameState) -> i32 {
    PLAYER_IDS
        .into_iter()
        .flat_map(|player| BOTH_ROWS.map(|row| slots_of(player, row)))
        .flatten()
        .filter(|slot| card_at(state, *slot).is_some())
        .count() as i32
}

/// R8352005: what Mirror compares of a unit: def id, Radiant, attack, health, max health, damage, position
/// and keywords (as the layers show them, order aside).
#[derive(PartialEq, Eq, Debug)]
pub(super) struct MirrorFace {
    def_id: String,
    radiant: bool,
    attack: i32,
    health: i32,
    max_health: i32,
    damage: i32,
    position: Position,
    keywords: Vec<String>,
}

pub(super) fn mirror_face(state: &GameState, card: &CardInstance) -> MirrorFace {
    let view = unit_view(state, card);
    let mut keywords: Vec<String> = view
        .keywords
        .iter()
        .map(|keyword| serde_json::to_string(keyword).unwrap_or_default())
        .collect();
    keywords.sort();
    MirrorFace {
        def_id: card.def_id.clone(),
        radiant: card.radiant,
        attack: view.attack,
        health: view.health,
        max_health: view.max_health,
        damage: card.damage,
        position: view.position,
        keywords,
    }
}

/// R8352005: the two unit rows match lane by lane, at least one unit standing.
fn mirror(state: &GameState, solver: PlayerId, enemy: PlayerId) -> (bool, String) {
    let ours = unit_row(state, solver);
    let theirs = unit_row(state, enemy);
    if ours.iter().chain(theirs.iter()).all(Option::is_none) {
        return (false, "no unit stands on either side".to_string());
    }
    for (at, (mine, other)) in ours.iter().zip(theirs.iter()).enumerate() {
        let lane = at + 1;
        let same = match (mine, other) {
            (None, None) => true,
            (Some(mine), Some(other)) => mirror_face(state, mine) == mirror_face(state, other),
            _ => false,
        };
        if !same {
            return (false, format!("lane {lane} does not mirror the enemy's"));
        }
    }
    (true, "the solver's unit row mirrors the enemy's".to_string())
}
