//! SPEC §8.16 VG #87 Big Grab Bag (R380, R1420, R3563000).
//! `items` random non-token Items (R380, R1420, R3563000), then a #87.1 Reforger; Radiant on the Radiant face.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-087";

const REFORGER: &str = "vainglorious-087-1";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![
                add_random_from_catalog(json_as(json!({
                    "query": { "tags": ["Item"] },
                    "count": param(&*ctx, "items"),
                    "radiant": radiant,
                }))),
                add_to_hand(json_as(json!({ "defId": REFORGER, "radiant": radiant }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";

    fn bag(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, SPELL], "library": filler(6) },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn check(radiant: bool) {
        let s = bag(radiant);
        let hand = s.hand(P1);
        let added: Vec<&CardInstance> = hand.iter().filter(|card| card.def_id != SPELL).collect();
        assert_eq!(added.len(), 4, "three Items and a Reforger: {added:?}");
        let items = &added[..3];
        for item in items {
            let def = crate::card_def(&item.def_id);
            assert!(def.tags.contains(&Tag::Item), "{} is an Item", item.def_id);
            assert!(!def.token);
            assert_eq!(item.radiant, radiant);
        }
        assert_eq!(added[3].def_id, REFORGER, "the Reforger comes last");
        assert_eq!(added[3].radiant, radiant);
    }

    #[test]
    fn declares_items_3() {
        let def = crate::card_def(ID);
        let items = def.params.as_ref().and_then(|params| params.iter().find(|p| p.key == "items")).expect("items");
        assert_eq!((items.base, items.radiant), (3, 3));
    }

    #[test]
    fn r380_base_adds_three_random_items_then_a_reforger() {
        check(false);
    }

    #[test]
    fn r380_radiant_adds_three_radiant_items_then_a_radiant_reforger() {
        check(true);
    }

    /// R1420: a held set's Items are out of reach; every Item is Vainglorious', so this reached none until the
    /// set shipped (R8144000). Now, with no preview, its three Items come, then the Reforger.
    #[test]
    fn r1420_once_the_set_ships_its_items_are_reached_without_a_preview_and_the_reforger_still_comes() {
        assert!(jackioh_engine::set_ships(SetName::Vainglorious), "Vainglorious ships");
        let s = bag(false);
        let added: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id != SPELL).collect();
        let items: Vec<&CardInstance> = added.iter().filter(|card| card.def_id != REFORGER).collect();
        assert_eq!(items.len(), 3, "three Items: {added:?}");
        for card in items {
            let def = crate::card_def(&card.def_id);
            assert!(def.tags.contains(&Tag::Item), "{} is an Item", card.def_id);
            assert_eq!(def.set, SetName::Vainglorious, "{}: a shipped set's Item", card.def_id);
        }
        assert_eq!(added.iter().filter(|card| card.def_id == REFORGER).count(), 1);
    }

    #[test]
    fn r3563000_its_three_items_are_three_different_cards() {
        for seed in ["grab-a", "grab-b", "grab-c", "grab-d"] {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [ID, SPELL], "library": filler(6) },
                "p2": { "hand": [SPELL], "library": filler(6) },
            }));
            s.play(ID, json!({}));
            let items: Vec<String> = s
                .hand(P1)
                .into_iter()
                .filter(|card| card.def_id != SPELL && card.def_id != REFORGER)
                .map(|card| card.def_id)
                .collect();
            assert_eq!(items.len(), 3, "{seed}: {items:?}");
            let distinct: std::collections::BTreeSet<&String> = items.iter().collect();
            assert_eq!(distinct.len(), 3, "{seed}: unique until the pool runs out: {items:?}");
        }
    }
}
