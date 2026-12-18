//! SPEC §8.16 VG #192.2 Glory Golem (R5865704).
//! Each time it attacks, as the attack is declared, one random non-token backrow Item is summoned into its
//! controller's leftmost open backrow zone, a Trap face-down (VG #90's `summon_item`, R5865704), Radiant on
//! the Radiant face; with none open it fizzles.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c090_armed_and_dangerous::summon_item;

pub const ID: &str = "vainglorious-192-2";

fn golem(radiant: bool) -> Script {
    Script {
        when_attacks: Some(hook(move |_ctx| vec![summon_item(None, radiant)])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: golem(false),
        radiant: golem(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 0/30";

    fn golem(radiant: bool, backrow: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "glory-golem",
            "p1": { "field": [{ "def": ID, "radiant": radiant }], "backrow": backrow, "library": filler(4) },
            "p2": { "field": [WALL], "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn items_of(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .backrow
            .iter()
            .flatten()
            .filter(|card| card_def(&card.def_id).tags.contains(&Tag::Item))
            .cloned()
            .collect()
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r5865704_each_attack_summons_a_random_backrow_item_and_windfury_makes_two() {
        let _open = preview_sets(&[SetName::Vainglorious]);
        let mut s = golem(false, json!([]));
        let wall = s.unit_at(P2, 1);
        s.attack(ID, &wall);
        let items = nonempty(items_of(&s), "an Item");
        assert_eq!(items.len(), 1);
        assert!(items.iter().all(|item| !item.radiant), "a base Item");
        s.attack(ID, &wall);
        assert_eq!(items_of(&s).len(), 2, "Windfury: a second attack, a second Item");
    }

    #[test]
    fn r5865704_the_radiant_face_summons_radiant_items() {
        let _open = preview_sets(&[SetName::Vainglorious]);
        let mut s = golem(true, json!([]));
        let wall = s.unit_at(P2, 1);
        s.attack(ID, &wall);
        let items = nonempty(items_of(&s), "an Item");
        assert!(items.iter().all(|item| item.radiant), "a Radiant Item");
    }
}
