//! R8352002: policy v1, the enemy's frozen turn in a Survive puzzle (§17.3); `reduce`'s `run_puzzle_policy`
//! applies its choices. A change is a new `PuzzlePolicy` variant beside `V1`.

use crate::combat::hero_seat_of;
use crate::layers::unit_has;
use crate::puzzle::{PuzzlePolicy, enemy_policy};
use crate::state::{GameState, find_instance};
use crate::wire::{ActionBody, KeywordKind, Phase, PlayerId, Position, Row, Zone, opponent_of};

/// R8352002: the enemy owes an action: its own prompt open, or nothing open in its main phase.
pub fn due(state: &GameState) -> Option<PuzzlePolicy> {
    let policy = enemy_policy(state)?;
    if state.result.is_some() || state.mulligan.is_some() {
        return None;
    }
    let owed = match &state.pending {
        Some(pending) => pending.player_id == state.active,
        None => state.phase == Phase::Main,
    };
    owed.then_some(policy)
}

/// R8352002: the policy's next attack for `enemy`, `None` once none is left (the turn then ends).
pub fn choose(state: &GameState, enemy: PlayerId, policy: PuzzlePolicy) -> Option<ActionBody> {
    match policy {
        PuzzlePolicy::V1 => choose_v1(state, enemy),
    }
}

fn lane_key(state: &GameState, instance_id: &str) -> Option<(i32, u8)> {
    match find_instance(state, instance_id)?.zone {
        Zone::Field { row, lane, .. } => Some((lane, u8::from(row != Row::Units))),
        _ => None,
    }
}

fn choose_v1(state: &GameState, enemy: PlayerId) -> Option<ActionBody> {
    let solver = opponent_of(enemy);
    let mut attacks: Vec<(String, String)> = crate::reduce::legal_actions(state, enemy)
        .into_iter()
        .filter_map(|body| match body {
            ActionBody::Attack {
                attacker_id,
                target_id,
            } => Some((attacker_id, target_id)),
            _ => None,
        })
        .collect();
    attacks.retain(|(attacker_id, _)| {
        find_instance(state, attacker_id).is_some_and(|unit| unit.position == Some(Position::Atk))
    });
    let mut attackers: Vec<String> = Vec::new();
    for (attacker_id, _) in &attacks {
        if !attackers.contains(attacker_id) {
            attackers.push(attacker_id.clone());
        }
    }
    attackers.sort_by_key(|id| lane_key(state, id).unwrap_or((i32::MAX, u8::MAX)));

    for attacker_id in attackers {
        let targets: Vec<&String> = attacks
            .iter()
            .filter(|(id, _)| *id == attacker_id)
            .map(|(_, target)| target)
            .collect();
        if let Some(hero) = targets.iter().find(|target| hero_seat_of(target) == Some(solver)) {
            return Some(ActionBody::Attack {
                attacker_id,
                target_id: (*hero).clone(),
            });
        }
        let taunt = targets
            .iter()
            .filter(|target| {
                find_instance(state, target).is_some_and(|unit| unit_has(state, unit, KeywordKind::Taunt))
            })
            .min_by_key(|target| lane_key(state, target).unwrap_or((i32::MAX, u8::MAX)));
        if let Some(taunt) = taunt {
            return Some(ActionBody::Attack {
                attacker_id,
                target_id: (*taunt).clone(),
            });
        }
    }
    None
}
