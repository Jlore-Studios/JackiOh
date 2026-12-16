//! Lanes and stacks, Vainglorious wave 1's engine F (issue #7770): "Attack down this lane" (R7770000,
//! R7770001).
//!
//! The verbs here read §3.1's lanes: the zones of one column, a side's unit zone, then its backrow zone,
//! then its hero behind them.

use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, instance_of};
use crate::damage::DamageTarget;
use crate::script::Effect;
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Row, ZoneName, opponent_of};
use crate::zones::ZoneSlot;

/// What "Attack down this lane" meets first (R7770000), read before it attacks.
#[derive(Clone, Debug, PartialEq)]
pub enum LaneTarget {
    /// The enemy Unit across, or a Unit standing in the enemy backrow zone of the lane: a forced attack.
    Unit(CardInstance),
    /// The enemy backrow card of the lane that is no Unit: the hit destroys it.
    Backrow(CardInstance),
    /// Nothing in the lane it may hit: the enemy hero.
    Hero(PlayerId),
}

/// R7770000: the lane `attacker` attacks down, its zone's lane (a GIGA's anchor lane), or `None` off the field.
pub fn attack_lane_of(state: &GameState, attacker: &CardInstance) -> Option<i32> {
    crate::zones::slot_of(state, attacker).map(|slot| slot.lane)
}

/// R7770000: what `attacker` would hit attacking down its lane now: the enemy Unit across that it may attack,
/// else the enemy backrow card in the lane (a Unit standing there is attacked as a Unit), else the enemy hero.
/// A card it may not attack (§4.2 step 2's restrictions, a Dormant card) or may not destroy (a warded
/// face-down card, R4586004) is passed over; Taunt binds nothing, as for every forced attack (R53).
pub fn lane_target(state: &GameState, attacker: &CardInstance) -> Option<LaneTarget> {
    let lane = attack_lane_of(state, attacker)?;
    let enemy = opponent_of(attacker.controller);
    let may_attack = |unit: &CardInstance| {
        crate::combat::is_active_on_field(state, unit)
            && crate::restrictions::attack_restriction(
                state,
                attacker,
                &DamageTarget::Unit {
                    instance: unit.clone(),
                },
            )
            .is_ok()
    };
    let units = ZoneSlot {
        player: enemy,
        row: Row::Units,
        lane,
    };
    if let Some(across) = crate::giga::occupant_at(state, units)
        && crate::zones::in_units_row_or_standing(state, across)
        && may_attack(across)
    {
        return Some(LaneTarget::Unit(across.clone()));
    }
    let backrow = ZoneSlot {
        player: enemy,
        row: Row::Backrow,
        lane,
    };
    if let Some(card) = crate::giga::occupant_at(state, backrow) {
        if crate::zones::is_standing_unit(state, card) {
            if may_attack(card) {
                return Some(LaneTarget::Unit(card.clone()));
            }
        } else if crate::zones::acts_on_field(state, card)
            && !crate::face_down::face_down_warded(state, card, attacker.controller)
        {
            return Some(LaneTarget::Backrow(card.clone()));
        }
    }
    Some(LaneTarget::Hero(enemy))
}

/// `attack_down_lane`'s argument: the Unit that attacks.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AttackDownLaneArgs {
    pub attacker: TargetSpec,
}

/// R7770000 (VG #149 The Kraken, #189 Blackclaw): "Attack down this lane": one forced attack (R53) on
/// `lane_target`'s Unit or hero, Can't attack, Taunt and position passed by; on a backrow card that is no Unit,
/// one hit that destroys it (§4.5, Indestructible holding, R46), no combat. Nothing off the field.
pub fn attack_down_lane(args: AttackDownLaneArgs) -> Effect {
    Effect::new("attackDownLane", move |ctx| {
        let Some(attacker) = instance_of(ctx, &args.attacker) else {
            return;
        };
        if attacker.zone.z() != ZoneName::Field || !crate::combat::is_active_on_field(ctx.state, &attacker) {
            return;
        }
        match lane_target(ctx.state, &attacker) {
            None => {}
            Some(LaneTarget::Unit(unit)) => {
                crate::combat::force_attack(&mut ctx.sink, &attacker, &DamageTarget::Unit { instance: unit });
            }
            Some(LaneTarget::Backrow(card)) => super::destroy::mark_destroyed_by(ctx, &card),
            Some(LaneTarget::Hero(player)) => {
                crate::combat::force_attack(&mut ctx.sink, &attacker, &DamageTarget::Hero { player });
            }
        }
    })
}
