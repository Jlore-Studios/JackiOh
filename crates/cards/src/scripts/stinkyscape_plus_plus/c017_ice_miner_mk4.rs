//! SPEC §8.15 S++ #17 Ice Miner mk4 (R5680002, R987): Activate 2, gain a Water or a Heavy Water.

use jackioh_engine::effects::{GainResourcesArgs, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-017";

const USES: i32 = 2;

const GAINED: i32 = 1;

fn miner(radiant: bool) -> Script {
    let label = if radiant {
        "Gain a Radiant Water or a Radiant Heavy Water"
    } else {
        "Gain a Water or a Heavy Water"
    };
    let ice = ActivationDecl {
        id: "ice".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
                + luck_of(&*ctx.state, ctx.controller);
            let water = jackioh_engine::resources::roll_ice_miner(&mut *ctx.rng, lucky);
            vec![gain_resources(GainResourcesArgs {
                count: GAINED,
                radiant: radiant.then_some(true),
                pool: Some(vec![water]),
                ..GainResourcesArgs::default()
            })]
        }),
    };
    Script {
        activations: vec![ice],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: miner(false),
        radiant: miner(true),
    }
}
