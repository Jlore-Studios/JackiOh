//! Psy Op (S++ #12): Brittle to every Unit, or enemy ones.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-012";

fn psy_op() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let side = if ctx.embiggened { "enemy" } else { "any" };
            vec![give_brittle(json_as(json!({
                "scope": { "side": side, "zones": ["field"], "types": ["Unit"] },
                "n": param(&*ctx, "brittle"),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: psy_op(),
        radiant: psy_op(),
    }
}
