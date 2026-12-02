//! SPEC §8.15 S++ #13 Precision Miner mk4 (R5681001, R5680002): Discover a Resource, gained into the hand.

use jackioh_engine::effects::{
    DiscoverResourceArgs, GainResourcesArgs, discover_resource, discovered_card, gain_resources,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-013";

const USES: i32 = 1;

const GAINED: i32 = 1;

const PICKED: &str = "picked";

fn miner(radiant: bool) -> Script {
    let text = if radiant {
        "Discover a Radiant Stinkyscape Resource"
    } else {
        "Discover a Stinkyscape Resource"
    };
    let discover = ActivationDecl {
        id: "discover".to_string(),
        label: text.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![discover_resource(DiscoverResourceArgs {
                step: PICKED.to_string(),
                prompt: Some(text.to_string()),
                ..DiscoverResourceArgs::default()
            })]
        }),
    };
    let gain = hook(move |ctx| {
        let Some(picked) = discovered_card(ctx) else {
            return vec![];
        };
        vec![gain_resources(GainResourcesArgs {
            count: GAINED,
            radiant: radiant.then_some(true),
            pool: Some(vec![picked]),
            ..GainResourcesArgs::default()
        })]
    });
    Script {
        activations: vec![discover],
        resume: IndexMap::from([(PICKED, gain)]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: miner(false),
        radiant: miner(true),
    }
}
