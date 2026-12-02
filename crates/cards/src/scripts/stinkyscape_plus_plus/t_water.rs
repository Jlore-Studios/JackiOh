//! SPEC §8.15 S++ T-water Water (R5680002, R692): bounce a declared Unit; Radiant, the Units beside it too.

use jackioh_engine::effects::{BoardScope, BounceArgs, TargetSpec, adjacent_to_aimed, bounce};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-t-water";

fn back(target: TargetSpec) -> Effect {
    bounce(BounceArgs {
        target,
        cost_mod: None,
        cost_mod_up_to: None,
    })
}

fn face(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(move |ctx| {
            let chosen = TargetSpec::Chosen { index: None };
            let scope = BoardScope::default();
            let beside = if radiant {
                adjacent_to_aimed(&*ctx, &chosen, &scope, TargetAim::Harm)
            } else {
                Vec::new()
            };
            let mut effects = vec![back(chosen)];
            for unit in beside {
                effects.push(back(TargetSpec::Instance { instance_id: unit.id }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}
