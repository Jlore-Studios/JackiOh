//! Burn and Toxic as verbs (SPEC §6.3, Stinkyscape+ E2; R3540000), adding N through `afflictions::afflict`.
//! No damage, so no Armor, Divine Shield or Spell Damage meets it.

use serde::{Deserialize, Serialize};

use crate::afflictions::{Affliction, afflict, tick_toxic};
use crate::damage::DamageTarget;
use crate::effects::targets::{
    BoardScope, PlayerSpec, TargetSpec, cards_in_scope_aimed, player_of, resolve_target, sides_of,
};
use crate::script::Effect;
use crate::wire::TargetAim;

/// `burn`'s and `toxic`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AfflictArgs {
    pub to: TargetSpec,
    pub amount: i32,
}

/// `burnAll`'s and `toxicAll`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AfflictAllArgs {
    pub amount: i32,
    /// Also each scoped side's hero, after every Unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heroes: Option<bool>,
    #[serde(flatten)]
    pub scope: BoardScope,
}

fn afflict_one(args: AfflictArgs, kind: Affliction, name: &'static str) -> Effect {
    Effect::new(name, move |ctx| {
        let Some(target) = resolve_target(ctx, &args.to) else {
            return;
        };
        afflict(ctx, &target, kind, args.amount);
    })
}

fn afflict_all(args: AfflictAllArgs, kind: Affliction, name: &'static str) -> Effect {
    Effect::new(name, move |ctx| {
        // MD-B1, R940: harmful; targets read before the first is afflicted.
        let units = cards_in_scope_aimed(ctx, &args.scope, TargetAim::Harm);
        for instance in units {
            afflict(ctx, &DamageTarget::Unit { instance }, kind, args.amount);
        }
        if args.heroes != Some(true) {
            return;
        }
        for player in sides_of(ctx, args.scope.side) {
            afflict(ctx, &DamageTarget::Hero { player }, kind, args.amount);
        }
    })
}

/// Add `amount` Burn to a Unit or hero (R3540000).
pub fn burn(args: AfflictArgs) -> Effect {
    afflict_one(args, Affliction::Burn, "burn")
}

/// Add `amount` Toxic to a Unit or hero (R3540000).
pub fn toxic(args: AfflictArgs) -> Effect {
    afflict_one(args, Affliction::Toxic, "toxic")
}

/// Burn each Unit in a scope, and with `heroes` each side's hero (R3540000).
pub fn burn_all(args: AfflictAllArgs) -> Effect {
    afflict_all(args, Affliction::Burn, "burnAll")
}

/// Toxic each Unit in a scope, and with `heroes` each side's hero (R3540000).
pub fn toxic_all(args: AfflictAllArgs) -> Effect {
    afflict_all(args, Affliction::Toxic, "toxicAll")
}

/// `triggerToxic`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TriggerToxicArgs {
    pub player: PlayerSpec,
    pub times: i32,
}

/// R9663051 (VG+ #11): "Trigger your opponent's Toxic N times": the start-of-turn tick (R3540001) on `player`'s
/// side, now, `times` times; the Toxic stays, and the dead are collected after the last tick (R59).
pub fn trigger_toxic(args: TriggerToxicArgs) -> Effect {
    Effect::new("triggerToxic", move |ctx| {
        let player = player_of(ctx, args.player);
        for _ in 0..args.times {
            tick_toxic(ctx, player);
        }
    })
}
