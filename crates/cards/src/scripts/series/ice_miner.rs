//! The Ice Miners' one script: S++ #17 and #18, mk4 and mk5 (SPEC §8.15; R8784000).
//! R6510005: once a turn since issue #6510; `script_before_6510` twice (R767000).
//! R7203030: since issue #7203 each use cools down through its owner's next turn (R1841000);
//! `script_before_7203` has no cooldown (R767000).
//! No mod tests: proven by c017_ice_miner_mk4.rs and c018_ice_miner_mk5.rs.

use jackioh_engine::effects::{GainResourcesArgs, gain_resources};
use jackioh_engine::prelude::*;

const USES: i32 = 1;
/// Before issue #6510 (R6510005).
const USES_BEFORE_6510: i32 = 2;

const GAINED: i32 = 1;

fn miner(radiant: bool, uses: i32, cools: bool) -> Script {
    let label = if radiant {
        "Gain a Radiant Water or a Radiant Heavy Water"
    } else {
        "Gain a Water or a Heavy Water"
    };
    let ice = ActivationDecl {
        id: "ice".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: cools.then(|| ActivationCost {
            extra_turn_cooldown: Some(true),
            ..ActivationCost::default()
        }),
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
        base: miner(false, USES, true),
        radiant: miner(true, USES, true),
    }
}

/// R767000, R7203030: before issue #7203 it had no cooldown.
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: miner(false, USES, false),
        radiant: miner(true, USES, false),
    }
}

/// R767000, R6510005: before issue #6510 it activated twice a turn.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: miner(false, USES_BEFORE_6510, false),
        radiant: miner(true, USES_BEFORE_6510, false),
    }
}
