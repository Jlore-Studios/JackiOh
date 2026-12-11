//! Stinkyscape #54 Beam mk4 (SPEC §8.10 row 54, R4285001, R1086, R1751000, R1852001, R1852000, R78,
//! R4334000, R6510009).
//! R1862000: the target is a declared enemy Unit (R81), never a hero (#2521). Cleave hits each Unit
//! beside the target, read before the first hit. Once a turn (R384),
//! extra turn cooldown (R1841000); the number is the declared `damage` (R386), read through `param`.
//! R6510009: since issue #6510 it has no Pierce, so Armor takes its share of each hit; `script_before_6510`
//! keeps the Pierce, `ignoreArmor` (R346, R767000).
//! `script_v0_5_11` keeps the hero as a target (R767000, R1841001).

use jackioh_engine::effects::{
    BoardScope, DamageEffectArgs, DamageFlagArgs, TargetSpec, adjacent_to_aimed, damage,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-054";

/// R6510009: `pierce` ignores Armor (R346), as before #6510.
fn shot(ctx: &EffectContext<'_>, pierce: bool) -> Vec<Effect> {
    let amount = param(ctx, "damage");
    let hit = |to: TargetSpec| {
        damage(DamageEffectArgs {
            to,
            amount,
            flags: DamageFlagArgs {
                ignore_armor: pierce.then_some(true),
                ..DamageFlagArgs::default()
            },
        })
    };
    let chosen = TargetSpec::Chosen { index: None };
    let beside = adjacent_to_aimed(ctx, &chosen, &BoardScope::default(), TargetAim::Harm);
    let mut hits = vec![hit(chosen)];
    hits.extend(
        beside
            .into_iter()
            .map(|unit| hit(TargetSpec::Instance { instance_id: unit.id })),
    );
    hits
}

fn beam(pierce: bool) -> ActivationDecl {
    let label = if pierce {
        "with Cleave and Pierce"
    } else {
        "with Cleave"
    };
    ActivationDecl {
        id: "beam".into(),
        label: format!("Deal damage to an enemy Unit, {label}"),
        uses: ActivationUses::Count(1),
        cost: Some(ActivationCost {
            extra_turn_cooldown: Some(true),
            ..ActivationCost::default()
        }),
        // Enemy Units only, never a hero.
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"] }),
        )],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |ctx| shot(ctx, pierce)),
    }
}

fn beam_script(pierce: bool) -> CardScripts {
    let base = Script {
        activations: vec![beam(pierce)],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    beam_script(false)
}

/// R767000, R6510009: before #6510 its hits had Pierce.
pub fn script_before_6510() -> CardScripts {
    beam_script(true)
}

/// R767000: as v0.5.11 ran it: the enemy hero a target too, hit halved, rounded down (R1841001).
fn shot_v0_5_11(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let amount = param(ctx, "damage");
    let hit = |to: TargetSpec| {
        damage(DamageEffectArgs {
            to,
            amount,
            flags: DamageFlagArgs {
                ignore_armor: Some(true),
                half_to_heroes: Some(true),
                ..DamageFlagArgs::default()
            },
        })
    };
    let chosen = TargetSpec::Chosen { index: None };
    let beside = adjacent_to_aimed(ctx, &chosen, &BoardScope::default(), TargetAim::Harm);
    let mut hits = vec![hit(chosen)];
    hits.extend(
        beside
            .into_iter()
            .map(|unit| hit(TargetSpec::Instance { instance_id: unit.id })),
    );
    hits
}

fn beam_v0_5_11() -> ActivationDecl {
    ActivationDecl {
        id: "beam".into(),
        label: "Deal damage to an enemy, with Cleave and Pierce".into(),
        uses: ActivationUses::Count(1),
        cost: Some(ActivationCost {
            extra_turn_cooldown: Some(true),
            ..ActivationCost::default()
        }),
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

/// R767000: through v0.5.11 the Activate could aim at the hero, for half; `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![beam_v0_5_11()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    const DAMAGE: i32 = 4;
    const RADIANT_DAMAGE: i32 = 8;
    mod base {
        use super::*;

        #[test]
        fn r767000_r6510009_the_script_kept_before_6510_pierces_armor() {
            fam::beam_kept_pierces(ID, "s054", false, DAMAGE, script_before_6510);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_halves_its_hit_on_the_enemy_hero() {
            fam::beam_kept_halves_hero(ID, "s054", DAMAGE, script_v0_5_11);
        }

        #[test]
        fn r1862000_r6510009_hits_the_chosen_unit_and_each_unit_beside_it_armor_taking_its_share() {
            fam::beam_cleaves(ID, "s054", false, DAMAGE);
        }

        #[test]
        fn r1862000_its_target_is_an_enemy_never_a_unit_of_yours() {
            fam::beam_own_unit_refused(ID, "s054");
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::beam_never_hero(ID, "s054", false);
        }

        #[test]
        fn r1841000_once_a_turn_then_cooling_down_then_back() {
            fam::beam_cooldown_cycle(ID, "s054", DAMAGE);
        }

        #[test]
        fn r1841000_r78_a_bounce_clears_the_cooldown() {
            fam::beam_bounce_clears(ID, "s054", DAMAGE);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::beam_equip_takes_activate(ID, "s054", DAMAGE);
        }

        #[test]
        fn damage_reads_through_param() {
            fam::beam_param_reads(ID, "s054");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r767000_r6510009_radiant_the_script_kept_before_6510_pierces_armor() {
            fam::beam_kept_pierces(ID, "s054", true, RADIANT_DAMAGE, script_before_6510);
        }

        #[test]
        fn r1862000_r6510009_hits_the_chosen_unit_and_each_unit_beside_it_twice_as_hard() {
            fam::beam_cleaves(ID, "s054", true, RADIANT_DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::beam_never_hero(ID, "s054", true);
        }

        /// R4334000: a launched Starship hits for its fused copy's face: Radiant or base `damage`.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            fam::beam_ship_cleaves(ID, "s054", true, RADIANT_DAMAGE);
            fam::beam_ship_cleaves(ID, "s054", false, DAMAGE);
        }
    }
}
