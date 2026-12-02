//! SPEC §8.15 S++ #21 Hydrax (R62, R65, §2.4): start of turn, `spices` Spices (S #89) at (0).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-021";

const SPICE: &str = "stinkyscape-089";
const SPICE_COST: i32 = 0;

fn spice(radiant: bool) -> Effect {
    add_to_hand(json_as(json!({ "defId": SPICE, "costOverride": SPICE_COST, "radiant": radiant })))
}

fn hydrax(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let spices = param(&*ctx, "spices");
            (0..spices).map(|_| spice(radiant)).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hydrax(false),
        radiant: hydrax(true),
    }
}
