//! §6.3's Discover of a catalog card that arrives at a declared price: C+ #65.5 Mythic Grape's face (R10343014).

use indexmap::IndexMap;
use jackioh_engine::effects::{add_to_hand, discover_from_catalog, discovered_card};
use jackioh_engine::prelude::{Script, Value, hook, json, json_as, param};

/// §6.3 Discover one card of the catalog query `query` and add it to hand at the declared `setCost`, a full hand
/// burning it (R4). The price is read as the Cry begins: by the pick a Spell is in its graveyard, its tuning gone (R78).
pub(crate) fn discover_at_set_cost(query: Value, prompt: &'static str, radiant: bool) -> Script {
    const PICKED: &str = "picked";
    const PRICE: &str = "price";
    Script {
        cry: Some(hook(move |ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "query": query,
                "prompt": prompt,
                "radiant": radiant,
                "data": { PRICE: param(&*ctx, "setCost") },
            })))]
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(card) = discovered_card(ctx) else {
                    return vec![];
                };
                let price = ctx.data.get(PRICE).cloned();
                vec![add_to_hand(json_as(
                    json!({ "defId": card, "radiant": radiant, "costOverride": price }),
                ))]
            }),
        )]),
        ..Script::default()
    }
}
