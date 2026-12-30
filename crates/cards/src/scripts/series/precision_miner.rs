//! The Precision Miners' one script: S++ #13 and #14, mk4 and mk5, by their uses a turn (SPEC §8.15;
//! R8784000). R10343012: mk5 is used once a turn and Discovers its declared `resources` one after another
//! (`gathering`).
//! No mod tests: proven by c013_precision_miner_mk4.rs and c014_precision_miner_mk5.rs.

use jackioh_engine::effects::{
    DiscoverResourceArgs, GainResourcesArgs, discover_resource, discovered_card, gain_resources,
};
use jackioh_engine::prelude::*;

const GAINED: i32 = 1;

const PICKED: &str = "picked";

/// How many Discovers are still to come after the one asked (R10343012).
const LEFT: &str = "left";

/// `several`: the declared `resources` Discovers in one use (R10343012).
fn miner(radiant: bool, uses: i32, several: bool) -> Script {
    let prompt = if radiant {
        "Discover a Radiant Stinkyscape Resource"
    } else {
        "Discover a Stinkyscape Resource"
    };
    let ask = move |left: Option<i32>| {
        discover_resource(DiscoverResourceArgs {
            step: PICKED.to_string(),
            prompt: Some(prompt.to_string()),
            radiant: Some(radiant),
            data: left.map(|left| IndexMap::from([(LEFT.to_string(), json!(left))])),
            ..DiscoverResourceArgs::default()
        })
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
        run: hook(move |ctx| {
            if !several {
                return vec![ask(None)];
            }
            let wanted = param(&*ctx, "resources");
            (wanted > 0).then(|| ask(Some(wanted - 1))).into_iter().collect()
        }),
    };
    let gain = hook(move |ctx| {
        let Some(picked) = discovered_card(ctx) else {
            return vec![];
        };
        let left = ctx.data.get(LEFT).and_then(Value::as_i64).and_then(|left| i32::try_from(left).ok());
        let mut effects = vec![gain_resources(GainResourcesArgs {
            count: GAINED,
            radiant: radiant.then_some(true),
            pool: Some(vec![picked]),
            ..GainResourcesArgs::default()
        })];
        effects.extend(left.filter(|left| *left > 0).map(|left| ask(Some(left - 1))));
        effects
    });
    Script {
        activations: vec![discover],
        resume: IndexMap::from([(PICKED, gain)]),
        ..Script::default()
    }
}

pub fn script(uses: i32) -> CardScripts {
    CardScripts {
        base: miner(false, uses, false),
        radiant: miner(true, uses, false),
    }
}

/// R10343012: one use a turn, Discovering the declared `resources`.
pub fn gathering() -> CardScripts {
    CardScripts {
        base: miner(false, 1, true),
        radiant: miner(true, 1, true),
    }
}
