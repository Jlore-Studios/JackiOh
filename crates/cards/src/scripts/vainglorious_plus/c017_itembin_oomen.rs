//! SPEC §8.19 VG+ #17 Itembin Oomen (R5865704, R380, R386, R1420).
//! Cry: one random non-token backrow Item printed at (`cost`), as VG #90's Items (R5865704), into its
//! controller's leftmost open backrow zone, a Trap face-down, Radiant from the Radiant face. With no zone open or no
//! Item at that Cost it fizzles.

use crate::query::BACKROW_TYPES;
use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-017";

fn itembin_oomen(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![summon_random(json_as(json!({
                "query": { "type": BACKROW_TYPES, "tags": [Tag::Item], "cost": param(&*ctx, "cost") },
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: itembin_oomen(false),
        radiant: itembin_oomen(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::query::BACKROW_TYPES;
    use crate::testing::*;

    fn board(radiant: bool, backrow: Value) -> Scenario {
        weapon_board(
            "vgp-017",
            json!({ "hand": [card_spec(ID, radiant), FILLER], "mana": 10, "backrow": backrow }),
            json!({}),
        )
    }

    #[test]
    fn its_cry_summons_a_one_cost_item_of_its_face() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            let item = s.backrow(P1, 1).expect("an Item");
            let def = find_def(Some(s.state()), &item.def_id).expect("a card");
            assert!(def.tags.contains(&Tag::Item) && !def.token && BACKROW_TYPES.contains(&def.type_));
            assert_eq!(js(def)["cost"], json!(1), "{}", def.id);
            assert_eq!(item.radiant, radiant);
        }
    }

    #[test]
    fn with_a_full_backrow_it_summons_none() {
        let full: Vec<Value> = (1..=BACKROW_ZONES).map(|lane| json!({ "def": MANA_WELL, "lane": lane })).collect();
        let mut s = board(false, json!(full));
        s.play(ID, json!({ "zone": 1 }));
        assert!((1..=BACKROW_ZONES).all(|lane| s.backrow(P1, lane).is_some_and(|card| card.def_id == MANA_WELL)));
    }
}
