//! SPEC §8.12 S+ #105 Spacersi (R1420, R3535000, R691).
//! Cry (R1): every other Unit of its controller's, backrow zones included (R1081000), is replaced in place
//! by one costing `STEP` more (`transform_cost_step`, R3557004); `excludeSelf` spares Spacersi.

use jackioh_engine::effects::transform_cost_step;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-105";

const BASE_STEP: i32 = 1;
const RADIANT_STEP: i32 = 2;

fn spacersi(step: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![transform_cost_step(json_as(json!({
                "scope": { "side": "self", "zones": ["field"], "types": ["Unit"], "excludeSelf": true },
                "step": param_or(&*ctx, "step", step),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: spacersi(BASE_STEP),
        radiant: spacersi(RADIANT_STEP),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// A card's printed price, the one a cost-step Transform's pool reads (R3557004).
    fn printed(def_id: &str) -> i32 {
        jackioh_engine::catalog::query_cost(catalog::def_of(None, def_id))
    }

    fn played(radiant: bool) -> (Scenario, Vec<(String, i32)>, String) {
        let mut s = scenario(json!({
            "seed": "spacersi",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": ["core-008", "core-019"], "library": filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "field": ["core-008"], "library": filler(4) },
        }));
        let before = [1, 2]
            .map(|lane| s.unit_at(P1, lane).id)
            .into_iter()
            .map(|id| {
                let cost = printed(&s.card(&id).def_id);
                (id, cost)
            })
            .collect();
        let enemy = s.unit_at(P2, 1).id;
        s.play(ID, json!({ "zone": 3 }));
        (s, before, enemy)
    }

    #[test]
    fn r3557004_each_other_unit_of_yours_becomes_one_that_costs_one_more_and_it_spares_itself() {
        crate::register_all();
        let (s, before, enemy) = played(false);
        for (lane, (old, cost)) in [1, 2].into_iter().zip(before) {
            let new = s.unit(P1, lane).expect("a Unit stands there");
            assert_ne!(new.id, old);
            assert_eq!(printed(&new.def_id), cost + 1);
        }
        assert_eq!(s.unit(P1, 3).map(|card| card.def_id), Some(ID.to_string()), "Spacersi itself stays");
        assert_eq!(s.unit_at(P2, 1).id, enemy);
    }

    #[test]
    fn r3557004_radiant_costs_two_more() {
        crate::register_all();
        let (s, before, _) = played(true);
        for (lane, (_, cost)) in [1, 2].into_iter().zip(before) {
            let new = s.unit(P1, lane).expect("a Unit stands there");
            assert_eq!(printed(&new.def_id), cost + 2);
        }
    }

    #[test]
    fn r1081000_a_unit_standing_in_the_backrow_is_transformed_and_a_field_spell_is_not() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "spacersi-backrow",
                "p1": {
                    "hand": [card_spec(ID, radiant), FILLER],
                    "field": ["core-008"],
                    "backrow": [MANA_WELL],
                    "library": filler(3),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "field": ["core-008"], "library": filler(4) },
            }));
            let standing = s.unit_at(P1, 1).id;
            let cost = printed(&s.card(&standing).def_id);
            crate::stand_in_backrow(&mut s, &standing, 2);
            let well = s.backrow(P1, 1).expect("setup: p1's Mana Well").id;
            s.play(ID, json!({ "zone": 3 }));
            let step = if radiant { 2 } else { 1 };
            let new = s.backrow(P1, 2).expect("a Unit stands in the backrow");
            assert_ne!(new.id, standing, "radiant {radiant}: replaced in place");
            assert_eq!(printed(&new.def_id), cost + step, "radiant {radiant}");
            assert_eq!(card_type_of(s.state(), &new), CardType::Unit);
            // "Your other Units" holds no Field Spell: the Mana Well beside it is the same card.
            assert_eq!(
                s.backrow(P1, 1).map(|card| card.id),
                Some(well),
                "radiant {radiant}: the Field Spell stays"
            );
        }
    }
}
