//! The Miners' one script: S #64 to #66, Miner mk3 to mk5, by their uses a turn (SPEC §8.10; R8784000).
//! R1872000: the Activate gains one Resource rolled over every Resource the catalog holds (R1840002) into the
//! hand of the Unit's controller, a full hand burning it (R2250000). Lucky is catalog data: the Resource is
//! rolled that many times more, the rarest kept (`gain_lucky_resources`, R5382003). `script_before_5382`
//! rolls once, for replays through v0.7.0 (R767000).
//! No mod tests: proven by c064_miner_v3.rs, c065_miner_v4.rs and c066_miner_v5.rs.

use jackioh_engine::effects::{GainResourcesArgs, gain_lucky_resources, gain_resources};
use jackioh_engine::prelude::*;

/// R1872000: gain a random [Radiant] Resource, `uses` a turn; `lucky` keeps the rarest of the Miner's
/// Lucky rolls (R5382003).
fn mine(radiant: bool, uses: i32, lucky: bool) -> Script {
    let label = if radiant {
        "Gain a random Radiant Stinkyscape Resource"
    } else {
        "Gain a random Stinkyscape Resource"
    };
    let dig = ActivationDecl {
        id: "mine".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            let args = GainResourcesArgs {
                count: 1,
                radiant: radiant.then_some(true),
                ..GainResourcesArgs::default()
            };
            vec![if lucky { gain_lucky_resources(args) } else { gain_resources(args) }]
        }),
    };
    Script {
        activations: vec![dig],
        ..Script::default()
    }
}

pub fn script(uses: i32) -> CardScripts {
    CardScripts {
        base: mine(false, uses, true),
        radiant: mine(true, uses, true),
    }
}

/// R767000: the scripts through v0.7.0, more uses a turn and one roll.
pub fn script_before_5382(uses: i32) -> CardScripts {
    CardScripts {
        base: mine(false, uses, false),
        radiant: mine(true, uses, false),
    }
}
