//! SPEC §8.15 S++ #20 Zubron (R62, R65, §2.4): start of turn, a Spice (S #89) at (0).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-020";

const SPICE: &str = "stinkyscape-089";
const SPICE_COST: i32 = 0;

fn spice(radiant: bool) -> Effect {
    add_to_hand(json_as(json!({ "defId": SPICE, "costOverride": SPICE_COST, "radiant": radiant })))
}

fn zubron(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| vec![spice(radiant)])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: zubron(false),
        radiant: zubron(true),
    }
}
