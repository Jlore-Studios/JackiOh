//! Coercive Compute Build Out (S++ #41): Cast on draw, a GIGA Crater Datacenter; base Overloads.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-041";

const DATACENTER: &str = "classicplus-078";

fn build_out(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut effects = vec![summon(SummonArgs {
                def_id: Some(DATACENTER.to_string()),
                radiant: Some(radiant),
                giga: Some(true),
                arrives_with: Some(vec![Keyword::Crater]),
                ..SummonArgs::default()
            })];
            if !radiant {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: build_out(false),
        radiant: build_out(true),
    }
}
