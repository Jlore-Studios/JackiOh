//! SPEC §8.16 VG #95 Craft an Item (R5865100, R7768004, R882).
//! Engine D's crafting (`craft_item_script`): a kind, a Cost, then one of five Items of them, added Radiant on the
//! Radiant face (R7768004).

use jackioh_engine::effects::craft_item_script;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-095";

pub fn script() -> CardScripts {
    CardScripts {
        base: craft_item_script(false),
        radiant: craft_item_script(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn crafting(radiant_face: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "craft-an-item",
            "p1": { "hand": [{ "def": ID, "radiant": radiant_face }, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn r7768004_a_kind_then_a_cost_then_one_of_five_items_added_on_its_face() {
        for radiant_face in [false, true] {
            let mut s = crafting(radiant_face);
            let kinds = s.prompt_modes();
            assert_eq!(kinds.len(), CRAFT_ITEM_ROWS.len());
            s.answer(pick::mode(&kinds[0]));
            let costs = s.prompt_modes();
            assert_eq!(costs.len(), CRAFT_ITEM_COSTS.len());
            s.answer(pick::mode(&costs[1]));
            let items = s.prompt_modes();
            assert_eq!(items.len(), CRAFT_ITEM_OFFERS);
            let before = s.hand(P1).len();
            s.answer(pick::mode(&items[0]));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), before + 1);
            let added = hand.last().expect("the crafted Item");
            assert_eq!(added.radiant, radiant_face);
            let def = def_of(Some(s.state()), &added.def_id);
            assert!(def.tags.contains(&Tag::Item), "{:?}", def.tags);
        }
    }
}
