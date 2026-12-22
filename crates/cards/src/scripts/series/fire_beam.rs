//! The Fire Beams' one script: S+ #143 and #144, Fire Beam mk3 and mk4 (SPEC §8.12; R8784000). Mk5 has its
//! own.
//! Equip fuses a piece into a Unit (R1086), which then takes the Activate (R1751000), a piece only if it was
//! one (R1852001). The target is a declared enemy Unit, never a hero (R81, R1862000); the verb adds Burn, no
//! damage (R3540000, R3544000). R3544001: Cleave puts the same Burn on each Unit beside the chosen one. The
//! number is the declared `burn` (R386).
//! No mod tests: proven by c143_fire_beam_v3.rs and c144_fire_beam_v4.rs.

use jackioh_engine::effects::{AfflictArgs, BoardScope, TargetSpec, adjacent_to_aimed, burn};
use jackioh_engine::prelude::*;

/// R3544001: the chosen Unit's Burn, then each neighbour's, read before the first.
fn shot(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let amount = param(ctx, "burn");
    let one = |to: TargetSpec| burn(AfflictArgs { to, amount });
    let chosen = TargetSpec::Chosen { index: None };
    let beside = adjacent_to_aimed(ctx, &chosen, &BoardScope::default(), TargetAim::Harm);
    let mut out = vec![one(chosen)];
    out.extend(
        beside
            .into_iter()
            .map(|unit| one(TargetSpec::Instance { instance_id: unit.id })),
    );
    out
}

fn beam(uses: i32) -> ActivationDecl {
    ActivationDecl {
        id: "burn".into(),
        label: "Burn an enemy Unit, and each Unit beside it".into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: vec![],
        can_activate: Some(condition_hook(|c| {
            // R430: needs an enemy Unit to name.
            !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(|ctx| shot(ctx)),
    }
}

pub fn script(uses: i32) -> CardScripts {
    let base = Script {
        activations: vec![beam(uses)],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}
