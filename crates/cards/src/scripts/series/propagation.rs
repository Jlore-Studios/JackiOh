//! The Propagation's Wasp's and Hornet's one script: S #91 and #92 (SPEC §8.10; R8784000).
//! No mod tests: proven by c091_the_propagations_wasp.rs and c092_the_propagations_hornet.rs.

use jackioh_engine::prelude::*;

pub fn script() -> CardScripts {
    let base = Script {
        after_attack: Some(hook(|_ctx| {
            vec![
                summon_copy(json_as(json!({ "of": { "of": "self" } }))),
                grant_keyword(json_as(
                    json!({ "target": { "of": "self" }, "keyword": { "kind": "Flying" } }),
                )),
            ]
        })),
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    pub fn script() -> CardScripts {
        let base = Script {
            after_attack: Some(hook(|_ctx| {
                vec![
                    summon_copy(json_as(json!({ "of": { "of": "self" } }))),
                    evolve(json_as(json!({ "target": { "of": "self" } }))),
                ]
            })),
            evolve: Some(hook(|_ctx| {
                vec![grant_keyword(json_as(
                    json!({ "target": { "of": "self" }, "keyword": { "kind": "Flying" } }),
                ))]
            })),
            ..Script::default()
        };
        CardScripts {
            radiant: base.clone(),
            base,
        }
    }
}
