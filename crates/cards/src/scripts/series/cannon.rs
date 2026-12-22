//! The Cannons' one script: S #52, #56 and #60, Cannon mk3 to mk5 (SPEC §8.10; R8784000).
//! R1862000: the target is a declared enemy Unit (R81), never a hero (#2521). Once a turn (R384); the number
//! is the declared `damage` (R386), read through `param`. `script_v0_5_11` keeps the hero as a target, hit
//! halved (R1841001, R767000).
//! No mod tests: proven by c052_cannon_v3.rs, c056_cannon_v4.rs and c060_cannon_v5.rs.

use jackioh_engine::effects::{DamageEffectArgs, DamageFlagArgs, TargetSpec, damage};
use jackioh_engine::prelude::*;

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

/// R767000: through v0.5.11 it could aim at the hero, for half.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![cannon_v0_5_11()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}
