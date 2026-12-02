//! Catalyst Conference (S++ #8): summons random Catalyst Units one at a time, each triggering its Cry.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-008";

fn is_catalyst(state: &GameState, id: &str) -> bool {
    find_instance(state, id).is_some_and(|card| tags_of(state, card).contains(&Tag::Catalyst))
}

fn nth_catalyst(ctx: &EffectContext<'_>, n: usize) -> Vec<String> {
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| is_catalyst(&*ctx.state, id))
        .nth(n)
        .into_iter()
        .collect()
}

fn summon_and_cry(n: usize, radiant: bool) -> [Effect; 2] {
    [
        summon_random(json_as(json!({
            "query": { "type": "Unit", "tags": ["Catalyst"] },
            "radiant": radiant,
        }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(move |ctx: &mut EffectContext<'_>| nth_catalyst(ctx, n)),
            each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
        }),
    ]
}

fn conference(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let units = usize::try_from(param(&*ctx, "units")).unwrap_or_default();
            (0..units).flat_map(|n| summon_and_cry(n, radiant)).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: conference(false),
        radiant: conference(true),
    }
}
