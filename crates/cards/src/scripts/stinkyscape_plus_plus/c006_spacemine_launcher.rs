//! SPEC §8.15 S++ #6 Spacemine Launcher (R384, R1751000, R64, R53): a Spacemine attacks an enemy Unit.

use jackioh_engine::effects::{forced_attacks, summon};
use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape::c049_spacemine::ID as SPACEMINE;

pub const ID: &str = "stinkyscapeplusplus-006";

const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 2;

fn launch(radiant: bool, uses: i32) -> Script {
    let label = if radiant {
        "Summon a Radiant Spacemine to attack an enemy Unit"
    } else {
        "Summon a Spacemine to attack an enemy Unit"
    };
    let activation = ActivationDecl {
        id: "launchSpacemine".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: Some(condition_hook(|c| {
            first_entry_zone(c.state, c.controller, Row::Units).is_some()
                && !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(move |ctx| {
            if ctx.targets.is_empty() {
                return Vec::new();
            }
            vec![
                summon(json_as(json!({ "defId": SPACEMINE, "radiant": radiant }))),
                forced_attacks(json_as(json!({
                    "attackers": { "side": "self", "defId": SPACEMINE, "summonedThisScript": true },
                    "target": { "spec": { "of": "chosen" } },
                }))),
            ]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: launch(false, BASE_USES),
        radiant: launch(true, RADIANT_USES),
    }
}
