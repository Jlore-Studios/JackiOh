//! Jelly Bean Crumb (S++ #25): make a declared hand card of `costLimit` or less Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-025";

const WITHIN_LIMIT: &str = "withinCostLimit";

fn within_limit(args: TargetCheckArgs<'_>) -> bool {
    args.candidate
        .is_some_and(|card| effective_cost(args.state, card, Default::default()) <= param(&args, "costLimit"))
}

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Help),
            required: Some(true),
            ..TargetDecl::hand(1, 1, json!({ "of": ["hand"], "check": WITHIN_LIMIT }))
        }],
        target_checks: IndexMap::from([(WITHIN_LIMIT, target_check(within_limit))]),
        cry: Some(hook(|_ctx| vec![set_radiant(json_as(json!({ "target": { "of": "chosen" } })))])),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}
