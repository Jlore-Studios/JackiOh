//! SPEC §8.15 S++ #5 Mineral Launcher (R384, R380, R946, R656): casts a random Mineral at an ally Unit.

use jackioh_engine::effects::cast_random_at;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-005";

const USES: i32 = 1;

fn launch(radiant: bool) -> Script {
    let label = if radiant {
        "Cast a random Radiant Mineral on a friendly Unit"
    } else {
        "Cast a random Mineral on a friendly Unit"
    };
    let activation = ActivationDecl {
        id: "launchMineral".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Help),
            ..TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))
        }],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(aim) = ctx.targets.first().map(option_key) else {
                return Vec::new();
            };
            vec![cast_random_at(
                json_as(json!({
                    "query": { "tags": [Tag::Mineral] },
                    "radiant": radiant,
                    "targetEnemies": true,
                })),
                aim,
            )]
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
