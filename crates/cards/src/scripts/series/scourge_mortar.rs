//! The Scourge Mortars' one script: S+ #146 to #148, mk3 to mk5, by each face's uses a turn (SPEC §8.12;
//! R8784000).
//! Equip fuses a piece into a Unit (R1086), which then takes the Activate (R1751000), a piece only if it was
//! one (R1852001). The target is a declared enemy Unit, never a hero (R81, R1862000); the verb adds Toxic, no
//! damage (R3540000, R3544000). The number is the declared `toxic` (R386).
//! No mod tests: proven by c146_scourge_mortar_v3.rs, c147_scourge_mortar_v4.rs and c148_scourge_mortar_v5.rs.

use jackioh_engine::effects::{AfflictArgs, TargetSpec, toxic};
use jackioh_engine::prelude::*;

fn mortar(uses: i32) -> Script {
    let activation = ActivationDecl {
        id: "toxic".into(),
        label: "Toxic an enemy Unit".into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: vec![],
        can_activate: Some(condition_hook(|c| {
            // R430: needs an enemy Unit to name.
            !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(|ctx| {
            vec![toxic(AfflictArgs {
                to: TargetSpec::Chosen { index: None },
                amount: param(ctx, "toxic"),
            })]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script(uses: i32, radiant_uses: i32) -> CardScripts {
    CardScripts {
        base: mortar(uses),
        radiant: mortar(radiant_uses),
    }
}
