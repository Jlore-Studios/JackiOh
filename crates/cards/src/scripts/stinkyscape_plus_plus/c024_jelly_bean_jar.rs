//! Jelly Bean Jar (S++ #24): casts a Jelly Bean each turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-024";

const JELLY_BEAN: &str = "Jelly Bean";

fn jar(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            vec![cast_random(json_as(json!({
                "query": { "tags": [JELLY_BEAN] },
                "radiant": radiant,
                "targetEnemies": true,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: jar(false),
        radiant: jar(true),
    }
}
