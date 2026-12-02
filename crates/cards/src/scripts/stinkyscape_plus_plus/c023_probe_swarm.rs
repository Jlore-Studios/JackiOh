//! Probe Swarm (S++ #23): a Scanning Probe mk1, Echo X-1.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-023";

const PROBE: &str = "stinkyscape-166";

const ECHO_LESS_THAN_X: i32 = 1;

fn swarm(radiant: bool) -> Script {
    Script {
        echo_x: Some(read_hook(|args| (x_of(args.self_) - ECHO_LESS_THAN_X).max(0))),
        cry: Some(hook(move |ctx| {
            if ctx.x <= 0 {
                return Vec::new();
            }
            vec![cast_new(json_as(json!({ "def": PROBE, "radiant": radiant })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: swarm(false),
        radiant: swarm(true),
    }
}
