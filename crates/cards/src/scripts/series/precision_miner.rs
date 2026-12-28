//! The Precision Miners' one script: S++ #13 and #14, mk4 and mk5, by their uses a turn (SPEC §8.15;
//! R8784000).
//! No mod tests: proven by c013_precision_miner_mk4.rs and c014_precision_miner_mk5.rs.

use jackioh_engine::effects::{
    DiscoverResourceArgs, GainResourcesArgs, discover_resource, discovered_card, gain_resources,
};
use jackioh_engine::prelude::*;

const GAINED: i32 = 1;

const PICKED: &str = "picked";

fn miner(radiant: bool, uses: i32) -> Script {
    let prompt = if radiant {
        "Discover a Radiant Stinkyscape Resource"
    } else {
        "Discover a Stinkyscape Resource"
    };
    let discover = ActivationDecl {
        id: "discover".to_string(),
        label: prompt.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![discover_resource(DiscoverResourceArgs {
                step: PICKED.to_string(),
                prompt: Some(prompt.to_string()),
                radiant: Some(radiant),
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

pub fn script(uses: i32) -> CardScripts {
    CardScripts {
        base: miner(false, uses),
        radiant: miner(true, uses),
    }
}
