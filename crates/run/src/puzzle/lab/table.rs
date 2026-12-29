//! R9689000: the lab's moves against the engine's: each found among the actions the engine lists.

use jackioh_engine::reduce::legal_actions;
use jackioh_engine::state::{GameState, find_instance};
use jackioh_engine::wire::{ActionBody, PLAYER_IDS, PlayerId, Row, Selection, Zone};

use super::board::{Aim, ENEMY, LANES, Move, OWN};
use super::kit::Kit;

fn aim_of(state: &GameState, solver: PlayerId, target: &Selection) -> Option<Aim> {
    let side = |player: PlayerId| if player == solver { OWN as u8 } else { ENEMY as u8 };
    match target {
        Selection::Hero { player } => Some(Aim::Hero(side(*player))),
        Selection::Instance { instance_id } => aim_at(state, solver, instance_id),
        _ => None,
    }
}

fn aim_at(state: &GameState, solver: PlayerId, id: &str) -> Option<Aim> {
    let side = |player: PlayerId| if player == solver { OWN as u8 } else { ENEMY as u8 };
    if let Some(player) = PLAYER_IDS
        .into_iter()
        .find(|player| id == format!("hero-{player}"))
    {
        return Some(Aim::Hero(side(player)));
    }
    match find_instance(state, id)?.zone {
        Zone::Field {
            player,
            row: Row::Units,
            lane,
        } => Some(Aim::Unit(side(player), lane as u8 - 1)),
        Zone::Field {
            player,
            row: Row::Backrow,
            lane,
        } => Some(Aim::Field(side(player), lane as u8 - 1)),
        _ => None,
    }
}

/// `body` as the lab's move, or `None` for one the lab does not make.
pub(super) fn move_of(kit: &Kit, state: &GameState, solver: PlayerId, body: &ActionBody) -> Option<Move> {
    let lane_of = |id: &str| match aim_at(state, solver, id)? {
        Aim::Unit(_, lane) | Aim::Field(_, lane) => Some(lane),
        _ => None,
    };
    match body {
        ActionBody::Attack {
            attacker_id,
            target_id,
        } => Some(Move::Attack {
            lane: lane_of(attacker_id)?,
            at: aim_at(state, solver, target_id)?,
        }),
        ActionBody::SwitchPosition { instance_id } => Some(Move::Switch {
            lane: lane_of(instance_id)?,
        }),
        ActionBody::Activate { instance_id, .. }
            if matches!(aim_at(state, solver, instance_id)?, Aim::Unit(..)) =>
        {
            Some(Move::Tribute {
                lane: lane_of(instance_id)?,
            })
        }
        ActionBody::Activate {
            instance_id, targets, ..
        } => Some(Move::Activate {
            lane: lane_of(instance_id)?,
            at: match targets.as_ref().and_then(|targets| targets.first()) {
                Some(target) => aim_of(state, solver, target)?,
                None => Aim::Nothing,
            },
        }),
        ActionBody::Play {
            instance_id,
            zone,
            targets,
            ..
        } => {
            let at = match (zone, targets.as_ref().and_then(|targets| targets.first())) {
                (Some(zone), _) => Aim::Zone(zone.lane as u8 - 1),
                (None, Some(target)) => aim_of(state, solver, target)?,
                (None, None) => Aim::Nothing,
            };
            Some(Move::Play {
                piece: kit.find(&find_instance(state, instance_id)?.def_id)?,
                at,
            })
        }
        _ => None,
    }
}

/// The engine's own action for `wanted` in `state`.
pub(in crate::puzzle) fn body_of(
    kit: &Kit,
    state: &GameState,
    solver: PlayerId,
    wanted: Move,
) -> Option<ActionBody> {
    legal_actions(state, solver)
        .into_iter()
        .find(|body| move_of(kit, state, solver, body) == Some(wanted))
}

const _: () = assert!(LANES < u8::MAX as usize);
