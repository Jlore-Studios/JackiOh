//! Stinkyscape #60 Cannon mk5 (SPEC §8.10 row 60, R4285001, R1086, R1751000, R1852001, R1852000).
//! R1862000: the target is a declared enemy Unit (R81), never a hero (#2521). Once a turn (R384); the
//! number is the declared `damage` (R386), read through `param`. `script_v0_5_11` keeps the hero as a
//! target, hit halved (R1841001, R767000); the damage change is catalog data (R767000).

use jackioh_engine::effects::{DamageEffectArgs, DamageFlagArgs, TargetSpec, damage};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-060";

fn shot(ctx: &EffectContext<'_>) -> Vec<Effect> {
    vec![damage(DamageEffectArgs {
        to: TargetSpec::Chosen { index: None },
        amount: param(ctx, "damage"),
        flags: DamageFlagArgs::default(),
    })]
}

fn cannon() -> ActivationDecl {
    ActivationDecl {
        id: "cannon".into(),
        label: "Deal damage to an enemy Unit".into(),
        uses: ActivationUses::Count(1),
        cost: None,
        // Enemy Units only, never a hero.
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| shot(ctx)),
    }
}

pub fn script() -> CardScripts {
    let base = Script {
        activations: vec![cannon()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: as v0.5.11 ran it: the enemy hero a target too, hit halved, rounded down (R1841001).
fn shot_v0_5_11(ctx: &EffectContext<'_>) -> Vec<Effect> {
    vec![damage(DamageEffectArgs {
        to: TargetSpec::Chosen { index: None },
        amount: param(ctx, "damage"),
        flags: DamageFlagArgs {
            half_to_heroes: Some(true),
            ..DamageFlagArgs::default()
        },
    })]
}

fn cannon_v0_5_11() -> ActivationDecl {
    ActivationDecl {
        id: "cannon".into(),
        label: "Deal damage to an enemy".into(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit", "hero"] }),
        )],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| shot_v0_5_11(ctx)),
    }
}

/// R767000: through v0.5.11 it could aim at the hero, for half; `KEPT_SCRIPTS` folds those replays
/// under it.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![cannon_v0_5_11()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    const DAMAGE: i32 = 8;
    const RADIANT_DAMAGE: i32 = 16;

    mod base {
        use super::*;

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_halves_its_hit_on_the_enemy_hero() {
            fam::can_kept_halves_hero(ID, "s060", DAMAGE, script_v0_5_11);
        }

        #[test]
        fn r1862000_hits_the_chosen_enemy_unit() {
            fam::can_hits(ID, "s060", false, DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::can_never_hero(ID, "s060", false);
        }

        #[test]
        fn r384_once_a_turn_a_second_use_refused() {
            fam::can_once_a_turn(ID, "s060", DAMAGE);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::can_equip_takes_activate(ID, "s060", DAMAGE);
        }

        #[test]
        fn damage_reads_through_param() {
            fam::can_param_reads(ID, "s060");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862000_hits_the_chosen_enemy_unit_twice_as_hard() {
            fam::can_hits(ID, "s060", true, RADIANT_DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::can_never_hero(ID, "s060", true);
        }

        /// R4334000: a launched Starship hits for its fused copy's face: Radiant or base `damage`.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            fam::shot_ship_hits(ID, "s060", "cannon", true, RADIANT_DAMAGE);
            fam::shot_ship_hits(ID, "s060", "cannon", false, DAMAGE);
        }
    }
}
