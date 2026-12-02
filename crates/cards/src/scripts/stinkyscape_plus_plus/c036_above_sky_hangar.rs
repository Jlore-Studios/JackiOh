//! Above Sky Hangar (S++ #36): Overload on a play only; Activate summons a Radi and triggers its Cry.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-036";

const RADI: &str = "stinkyscapeplus-060";

const USES: i32 = 1;

fn radi_cry() -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| {
            summoned_so_far(ctx)
                .into_iter()
                .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| card.def_id == RADI))
                .collect()
        }),
        each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
    })
}

fn summon_radi(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: "summonRadi".to_string(),
        label: if radiant {
            "Summon a Radiant Radi".to_string()
        } else {
            "Summon a Radi".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: Some(condition_hook(|c| first_entry_zone(c.state, c.controller, Row::Units).is_some())),
        has: None,
        run: hook(move |_ctx| vec![summon(json_as(json!({ "defId": RADI, "radiant": radiant }))), radi_cry()]),
    }
}

fn hangar(radiant: bool) -> Script {
    Script {
        activations: vec![summon_radi(radiant)],
        // A triggered Cry (a launch's) is no play: no Overload.
        cry: Some(hook(|ctx| {
            if ctx.mana_before_play.is_none() {
                return vec![];
            }
            vec![next_turn_mana(json_as(json!({ "amount": -param(ctx, "mana") })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hangar(false),
        radiant: hangar(true),
    }
}
