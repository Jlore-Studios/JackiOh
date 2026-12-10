//! Heal (§6.3): a unit up to its max health, a hero uncapped (§3); any unit or hero (R19). `healed` is
//! damage.rs's.

use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, resolve_target};
use crate::damage::{
    DamageTarget, heal_hero, heal_hero_up_to, heal_to_full, heal_unit, heal_unit_up_to_amount,
};
use crate::layers::unit_view;
use crate::script::Effect;

/// `heal`'s arguments: TS's three shapes, told apart by key in this order (untagged).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum HealArgs {
    /// "Heal X": up to X off a unit, X onto a hero (#5, #47, R19).
    Amount { target: TargetSpec, amount: i32 },
    /// "Heal to full" (#19): TS `toFull: true`.
    ToFull { target: TargetSpec, to_full: bool },
    /// "Heal up to N", within a unit's max health (§6.3).
    UpTo { target: TargetSpec, up_to: i32 },
}

impl HealArgs {
    fn target(&self) -> &TargetSpec {
        match self {
            HealArgs::Amount { target, .. }
            | HealArgs::ToFull { target, .. }
            | HealArgs::UpTo { target, .. } => target,
        }
    }
}

pub fn heal(args: HealArgs) -> Effect {
    Effect::new("heal", move |ctx| {
        let Some(target) = resolve_target(ctx, args.target()) else {
            return;
        };

        match &args {
            HealArgs::Amount { amount, .. } => match target {
                DamageTarget::Hero { player } => {
                    heal_hero(ctx, player, *amount);
                }
                DamageTarget::Unit { instance } => {
                    heal_unit(ctx, &instance, *amount);
                }
            },
            HealArgs::ToFull { .. } => {
                // §3: a hero has no max, so no "full"; use `upTo` (§6.3's "Heal up to 30").
                if let DamageTarget::Unit { instance } = target {
                    heal_to_full(ctx, &instance);
                }
            }
            HealArgs::UpTo { up_to, .. } => match target {
                DamageTarget::Hero { player } => {
                    heal_hero_up_to(ctx, player, *up_to);
                }
                DamageTarget::Unit { instance } => {
                    // Max health never rises. B5 E8: the heal is what it restores (R462).
                    // R1180003: a floor, so no healing multiplier reaches it.
                    let missing = *up_to - unit_view(ctx.state, &instance).health;
                    heal_unit_up_to_amount(ctx, &instance, instance.damage.min(missing));
                }
            },
        }
    })
}
