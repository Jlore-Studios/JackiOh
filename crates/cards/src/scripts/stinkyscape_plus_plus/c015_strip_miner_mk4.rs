//! SPEC §8.15 S++ #15 Strip Miner mk4 (R5382003, R5236020): gain `resources` Resources at its net luck.

use jackioh_engine::effects::{GainResourcesArgs, gain_lucky_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-015";

const USES: i32 = 1;

fn miner(radiant: bool) -> Script {
    let label = if radiant {
        "Gain random Radiant Stinkyscape Resources"
    } else {
        "Gain random Stinkyscape Resources"
    };
    let mine = ActivationDecl {
        id: "mine".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            vec![gain_lucky_resources(GainResourcesArgs {
                count: param(&*ctx, "resources"),
                radiant: radiant.then_some(true),
                ..GainResourcesArgs::default()
            })]
        }),
    };
    Script {
        activations: vec![mine],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: miner(false),
        radiant: miner(true),
    }
}
