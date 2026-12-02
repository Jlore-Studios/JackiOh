//! Splicing Matrix (S++ #37): its launch summons more.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-037";

fn matrix(radiant: bool) -> Script {
    Script {
        triggers: vec![when_launched("splicing-matrix", move |ctx, _event| {
            (0..param(ctx, "matrices"))
                .map(|_| summon(json_as(json!({ "defId": ID, "radiant": radiant }))))
                .collect()
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: matrix(false),
        radiant: matrix(true),
    }
}
