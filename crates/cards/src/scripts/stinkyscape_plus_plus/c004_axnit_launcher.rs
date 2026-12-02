//! SPEC §8.15 S++ #4 Axnit Launcher (R384, R946, R2250001): casts an Axnit at a declared enemy, no Credits.

use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape::t_axnit::ID as AXNIT;

pub const ID: &str = "stinkyscapeplusplus-004";

const USES: i32 = 1;

fn launch(radiant: bool) -> Script {
    let label = if radiant {
        "Cast a Radiant Axnit at an enemy"
    } else {
        "Cast an Axnit at an enemy"
    };
    let activation = ActivationDecl {
        id: "launchAxnit".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit", "hero"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(aim) = ctx.targets.first().map(option_key) else {
                return Vec::new();
            };
            vec![cast_new(json_as(json!({
                "def": AXNIT,
                "radiant": radiant,
                "aimAt": aim,
                "aimOnly": true,
            })))]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: launch(false),
        radiant: launch(true),
    }
}
