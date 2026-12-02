//! Moonmelon (S++ #7): adds random Other-Origins cards.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-007";

fn moonmelon(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut args = json!({
                "query": { "tags": ["Other-Origins"], "token": true },
                "count": param(&*ctx, "cards"),
            });
            if radiant {
                args["radiant"] = json!(true);
                args["costMod"] = json!(-param(&*ctx, "discount"));
            }
            vec![add_random_from_catalog(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: moonmelon(false),
        radiant: moonmelon(true),
    }
}
