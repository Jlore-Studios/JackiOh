//! Switch position, spending no exertion (R20).

use serde::{Deserialize, Serialize};

use crate::combat::{SwitchPositionOptions, switch_position};
use crate::damage::DamageTarget;
use crate::script::Effect;
use crate::state::CardInstance;
use crate::wire::Position;
use crate::zones::active_units_of;

use super::targets::{PlayerSpec, TargetSpec, player_of, resolve_target};

/// `switchPositionOf`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SwitchPositionOfArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Position>,
    pub target: TargetSpec,
}

pub fn switch_position_of(args: SwitchPositionOfArgs) -> Effect {
    Effect::new("switchPosition", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        let _ = switch_position(
            ctx,
            &instance,
            SwitchPositionOptions {
                spend_exertion: Some(false),
                to: args.to,
            },
        );
    })
}

/// `switchAllPositions`' `side`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SwitchAllPositionsSide {
    #[serde(rename = "self")]
    SelfSide,
    #[serde(rename = "enemy")]
    Enemy,
    #[serde(rename = "both")]
    Both,
}

/// `switchAllPositions`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SwitchAllPositionsArgs {
    pub side: SwitchAllPositionsSide,
}

impl Default for SwitchAllPositionsArgs {
    fn default() -> Self {
        SwitchAllPositionsArgs {
            side: SwitchAllPositionsSide::Both,
        }
    }
}

/// #48: switch every unit, or one side's (R20); a Spell's passes Spell-immune Units (R4453000).
pub fn switch_all_positions(args: SwitchAllPositionsArgs) -> Effect {
    Effect::new("switchAllPositions", move |ctx| {
        let players = match args.side {
            SwitchAllPositionsSide::Both => vec![
                player_of(ctx, PlayerSpec::SelfSide),
                player_of(ctx, PlayerSpec::Enemy),
            ],
            SwitchAllPositionsSide::SelfSide => vec![player_of(ctx, PlayerSpec::SelfSide)],
            SwitchAllPositionsSide::Enemy => vec![player_of(ctx, PlayerSpec::Enemy)],
        };
        for player in players {
            // The list before the first switch.
            let units: Vec<CardInstance> = active_units_of(ctx.state, player).into_iter().cloned().collect();
            for unit in units {
                // R4453000 (§6.1).
                if crate::restrictions::unaffected_by(ctx, &unit) {
                    continue;
                }
                let _ = switch_position(
                    ctx,
                    &unit,
                    SwitchPositionOptions {
                        spend_exertion: Some(false),
                        ..SwitchPositionOptions::default()
                    },
                );
            }
        }
    })
}

/// `moveToLane`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MoveToLaneArgs {
    pub target: TargetSpec,
    pub lane: i32,
}

/// R5865990 (VG #69 Wolf's Maw): a top Unit's pile steps whole to `lane` of its own row if that zone takes a
/// move; a GIGA, wide, carried or Dormant Unit stays.
pub fn move_to_lane(args: MoveToLaneArgs) -> Effect {
    Effect::new("moveToLane", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        let Some(from) = crate::zones::slot_of(ctx.state, &instance) else {
            return;
        };
        let to = crate::zones::ZoneSlot {
            lane: args.lane,
            ..from
        };
        let on_top = crate::zones::card_at(ctx.state, from).is_some_and(|top| top.id == instance.id);
        let stays = from.lane == args.lane
            || !(1..=crate::config::UNIT_ZONES).contains(&args.lane)
            || !on_top
            || crate::giga::is_giga(&instance)
            || crate::giga::is_wide(&instance)
            || crate::zones::is_carried(ctx.state, &instance)
            || crate::slumber::is_slumbering(&instance)
            || !crate::zones::takes_move(ctx.state, to)
            || crate::geometry::is_void(ctx.state, to)
            || crate::giga::covering(ctx.state, to).is_some();
        if stays || !crate::geometry::move_pile(ctx.state, from, &to) {
            return;
        }
        ctx.events.push(crate::wire::GameEvent::UnitMoved {
            instance_id: instance.id.clone(),
            player: from.player,
            row: from.row,
            from_lane: from.lane,
            to_lane: args.lane,
        });
    })
}
