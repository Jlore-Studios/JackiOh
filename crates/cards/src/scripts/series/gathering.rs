//! The Miners that gather several Resources in one use a turn (R10343012): S #65 and #66, mk4 and mk5 (`miner`), and
//! S++ #14, Precision Miner mk5 (`precision_miner`), each the `resources` it declares (SPEC §8.10, §8.15; R1840002).
//! The Miners of one Resource a use are `miner.rs` and `precision_miner.rs`, whose scripts these had before (R767000).
//! No mod tests: proven by c065_miner_v4.rs, c066_miner_v5.rs and c014_precision_miner_mk5.rs.

use jackioh_engine::effects::{
    DiscoverResourceArgs, GainResourcesArgs, discover_resource, discovered_card, gain_lucky_resources,
    gain_resources,
};
use jackioh_engine::prelude::*;

pub use super::miner::{script as miner_before_10343, script_before_5382 as miner_before_5382};
pub use super::precision_miner::script as precision_miner_before_10343;

/// What a pick gains.
const GAINED: i32 = 1;

const PICKED: &str = "picked";
/// How many Discovers are still to come after the one asked.
const LEFT: &str = "left";

/// One use a turn (R384) of `run`.
fn once_a_turn(id: &str, label: &str, run: Hook) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run,
    }
}

/// Each Resource is rolled on its own, as each use's was, and as often more as the Miner is Lucky (R5382003).
pub fn miner() -> CardScripts {
    let [base, radiant] = [false, true].map(|radiant| {
        let label = if radiant {
            "Gain random Radiant Stinkyscape Resources"
        } else {
            "Gain random Stinkyscape Resources"
        };
        let mine = hook(move |ctx| {
            vec![gain_lucky_resources(GainResourcesArgs {
                count: param(&*ctx, "resources"),
                radiant: radiant.then_some(true),
                repeats: Some(true),
                ..GainResourcesArgs::default()
            })]
        });
        Script {
            activations: vec![once_a_turn("mine", label, mine)],
            ..Script::default()
        }
    });
    CardScripts { base, radiant }
}

/// One Discover after another, each pick gained before the next is offered.
pub fn precision_miner() -> CardScripts {
    let [base, radiant] = [false, true].map(|radiant| {
        let prompt = if radiant {
            "Discover a Radiant Stinkyscape Resource"
        } else {
            "Discover a Stinkyscape Resource"
        };
        let ask = move |left: i32| {
            discover_resource(DiscoverResourceArgs {
                step: PICKED.to_string(),
                prompt: Some(prompt.to_string()),
                radiant: Some(radiant),
                data: Some(IndexMap::from([(LEFT.to_string(), json!(left))])),
                ..DiscoverResourceArgs::default()
            })
        };
        let discover = hook(move |ctx| {
            let wanted = param(&*ctx, "resources");
            (wanted > 0).then(|| ask(wanted - 1)).into_iter().collect()
        });
        let gain = hook(move |ctx| {
            let Some(picked) = discovered_card(ctx) else {
                return vec![];
            };
            let left = ctx.data.get(LEFT).and_then(Value::as_i64).unwrap_or(0) as i32;
            let mut effects = vec![gain_resources(GainResourcesArgs {
                count: GAINED,
                radiant: radiant.then_some(true),
                pool: Some(vec![picked]),
                ..GainResourcesArgs::default()
            })];
            effects.extend((left > 0).then(|| ask(left - 1)));
            effects
        });
        Script {
            activations: vec![once_a_turn("discover", prompt, discover)],
            resume: IndexMap::from([(PICKED, gain)]),
            ..Script::default()
        }
    });
    CardScripts { base, radiant }
}
