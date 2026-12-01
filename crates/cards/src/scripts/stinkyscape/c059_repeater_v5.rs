//! Stinkyscape #59 Repeater mk5 (SPEC §8.10 row 59, R4285001, R1086, R1751000, R1852001, R1852000).
//! R1862000: the target is a declared enemy Unit (R81), never a hero (#2521). Pierce is `ignoreArmor`
//! (R346). Activate 3 is three uses a turn (R384, R1857003, R5482007), each hit its own state check.
//! The older use counts replay under `script_before_5482` (four, v0.6.8e through #5482),
//! `script_v0_6_8b` (three, v0.6.6i through v0.6.8d) and `script_v0_6_6h` (four, v0.6.6h and before)
//! (R767000). The number is the declared `damage` (R386), read through `param`.

use jackioh_engine::effects::{DamageEffectArgs, DamageFlagArgs, TargetSpec, damage};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-059";

const USES: i32 = 3;

/// R767000: Activate 4 (R1857003), as from v0.6.8e through #5482.
const USES_BEFORE_5482: i32 = 4;

/// R767000: Activate 3 (R1857003), as after v0.6.6h through v0.6.8d.
const USES_V0_6_8B: i32 = 3;

/// R767000: Activate 4 (R1857003), as through v0.6.6h.
const USES_V0_6_6H: i32 = 4;

/// R767000: Activate 6 (R1857003), as through v0.5.11.
const USES_V0_5_11: i32 = 6;

fn shot(ctx: &EffectContext<'_>) -> Vec<Effect> {
    vec![damage(DamageEffectArgs {
        to: TargetSpec::Chosen { index: None },
        amount: param(ctx, "damage"),
        flags: DamageFlagArgs {
            ignore_armor: Some(true),
            ..DamageFlagArgs::default()
        },
    })]
}

fn repeater(uses: i32) -> ActivationDecl {
    ActivationDecl {
        id: "repeater".into(),
        label: "Deal damage to an enemy Unit, with Pierce".into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        // Enemy Units only, never a hero.
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| shot(ctx)),
    }
}

fn scripts(uses: i32) -> CardScripts {
    let base = Script {
        activations: vec![repeater(uses)],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    scripts(USES)
}

/// R767000: from v0.6.8e through #5482 it had `USES_BEFORE_5482` uses; `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_before_5482() -> CardScripts {
    scripts(USES_BEFORE_5482)
}

/// R767000: after v0.6.6h through v0.6.8d it had `USES_V0_6_8B` uses; `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_v0_6_8b() -> CardScripts {
    scripts(USES_V0_6_8B)
}

/// R767000: through v0.6.6h it had `USES_V0_6_6H` uses; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_6h() -> CardScripts {
    scripts(USES_V0_6_6H)
}

/// R767000: as v0.5.11 ran it: the enemy hero a target too, hit halved, rounded down (R1841001).
fn shot_v0_5_11(ctx: &EffectContext<'_>) -> Vec<Effect> {
    vec![damage(DamageEffectArgs {
        to: TargetSpec::Chosen { index: None },
        amount: param(ctx, "damage"),
        flags: DamageFlagArgs {
            ignore_armor: Some(true),
            half_to_heroes: Some(true),
            ..DamageFlagArgs::default()
        },
    })]
}

fn repeater_v0_5_11() -> ActivationDecl {
    ActivationDecl {
        id: "repeater".into(),
        label: "Deal damage to an enemy, with Pierce".into(),
        uses: ActivationUses::Count(USES_V0_5_11),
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

/// R767000: through v0.5.11 it could aim at the hero, for half, `USES_V0_5_11` times a turn;
/// `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![repeater_v0_5_11()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    const DAMAGE: i32 = 2;
    const RADIANT_DAMAGE: i32 = 4;

    mod base {
        use super::*;

        #[test]
        fn r1862000_hits_the_chosen_enemy_unit_through_armor() {
            fam::rep_pierces(ID, "s059", false, DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::rep_never_hero(ID, "s059", false);
        }

        #[test]
        fn r1857003_n_uses_a_turn_the_last_lands_and_the_next_is_refused() {
            fam::rep_uses_a_turn(ID, "s059", false, USES, DAMAGE);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::rep_equip_takes_activate(ID, "s059", DAMAGE);
        }

        #[test]
        fn damage_reads_through_param() {
            fam::rep_param_reads(ID, "s059");
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_6h_has_four_uses_a_turn() {
            crate::under_kept(ID, script_v0_6_6h(), || {
                fam::rep_uses_a_turn(ID, "s059-v0-6-6e", false, USES_V0_6_6H, DAMAGE);
            });
        }

        /// R5482007: Activate 3, three uses a turn.
        #[test]
        fn r5482007_activate_3_is_three_uses_a_turn() {
            fam::rep_uses_a_turn(ID, "s059-r5482007", false, 3, DAMAGE);
        }

        /// R767000: from v0.6.8e through #5482 it had four uses a turn.
        #[test]
        fn r767000_r5482007_the_script_kept_from_before_issue_5482_has_four_uses_a_turn() {
            crate::under_kept(ID, script_before_5482(), || {
                fam::rep_uses_a_turn(ID, "s059-before-5482", false, USES_BEFORE_5482, DAMAGE);
            });
        }

        /// R767000: after v0.6.6h through v0.6.8d it had three uses a turn.
        #[test]
        fn r767000_the_script_kept_for_v0_6_8b_has_three_uses_a_turn() {
            crate::under_kept(ID, script_v0_6_8b(), || {
                fam::rep_uses_a_turn(ID, "s059-v0-6-8b", false, USES_V0_6_8B, DAMAGE);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_hits_the_enemy_hero_for_half_its_old_uses_a_turn() {
            fam::rep_kept_halves_hero(ID, "s059", RADIANT_DAMAGE, USES_V0_5_11, script_v0_5_11);
        }

        #[test]
        fn r1862000_hits_the_chosen_enemy_unit_through_armor_twice_as_hard() {
            fam::rep_pierces(ID, "s059", true, RADIANT_DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::rep_never_hero(ID, "s059", true);
        }

        #[test]
        fn r1857003_n_uses_a_turn_the_last_lands_and_the_next_is_refused() {
            fam::rep_uses_a_turn(ID, "s059", true, USES, RADIANT_DAMAGE);
        }

        /// R4334000: a launched Starship hits for its fused copy's face: Radiant or base `damage`.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            fam::shot_ship_hits(ID, "s059", "repeater", true, RADIANT_DAMAGE);
            fam::shot_ship_hits(ID, "s059", "repeater", false, DAMAGE);
        }
    }
}
