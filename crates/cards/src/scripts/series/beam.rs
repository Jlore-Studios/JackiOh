//! The Beams' one script: S #50, #54 and #58, Beam mk3 to mk5 (SPEC §8.10; R8784000).
//! R1862000: the target is a declared enemy Unit (R81), never a hero (#2521). Cleave hits each Unit beside
//! the target, read before the first hit. Once a turn (R384), extra turn cooldown (R1841000); the number is
//! the declared `damage` (R386), read through `param`. R6510009: since issue #6510 it has no Pierce, so Armor
//! takes its share of each hit; `script_before_6510` keeps the Pierce, `ignoreArmor` (R346, R767000).
//! `script_v0_5_11` keeps the hero as a target, hit halved (R1841001, R767000).
//! No mod tests: proven by c050_beam_v3.rs, c054_beam_v4.rs and c058_beam_v5.rs.

use jackioh_engine::effects::{
    BoardScope, DamageEffectArgs, DamageFlagArgs, TargetSpec, adjacent_to_aimed, damage,
};
use jackioh_engine::prelude::*;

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

/// R767000: through v0.5.11 the Activate could aim at the hero, for half.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![beam_v0_5_11()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}
