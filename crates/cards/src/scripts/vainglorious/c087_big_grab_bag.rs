//! SPEC §8.16 VG #87 Big Grab Bag (R380, R1420, R3563000, R767000).
//! `items` random non-token Items (R380, R1420, R3563000), then `reforgers` #87.1 Reforgers; Radiant on the Radiant face.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-087";

const REFORGER: &str = "vainglorious-087-1";

/// The Reforgers added before #9280 declared `reforgers` (R2657006).
const REFORGERS: i32 = 1;

/// The declared `reforgers`, or `undeclared` on a version without it: this card's and VG #88's.
pub(crate) fn reforgers(ctx: &EffectContext<'_>, radiant: bool, undeclared: i32) -> Vec<Effect> {
    (0..param_or(ctx, "reforgers", undeclared))
        .map(|_| add_to_hand(json_as(json!({ "defId": REFORGER, "radiant": radiant }))))
        .collect()
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Item"] },
                "count": param(&*ctx, "items"),
                "radiant": radiant,
            })))];
            effects.extend(reforgers(ctx, radiant, REFORGERS));
            effects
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
        assert_eq!(added.len(), 5, "three Items and two Reforgers: {added:?}");
        let items = &added[..3];
        for item in items {
            let def = crate::card_def(&item.def_id);
            assert!(def.tags.contains(&Tag::Item), "{} is an Item", item.def_id);
            assert!(!def.token);
            assert_eq!(item.radiant, radiant);
        }
        for reforger in &added[3..] {
            assert_eq!(reforger.def_id, REFORGER, "the Reforgers come last");
            assert_eq!(reforger.radiant, radiant);
        }
    }

    #[test]
    fn declares_items_3_and_reforgers_2() {
        let def = crate::card_def(ID);
        for (key, count) in [("items", 3), ("reforgers", 2)] {
            let param = def.params.as_ref().and_then(|params| params.iter().find(|p| p.key == key)).expect(key);
            assert_eq!((param.base, param.radiant), (count, count), "{key}");
        }
    }

    #[test]
    fn r380_base_adds_three_random_items_then_two_reforgers() {
        check(false);
    }

    #[test]
    fn r380_radiant_adds_three_radiant_items_then_two_radiant_reforgers() {
        check(true);
    }

    /// R1420: with the set shipped, its three Items come with no preview, then the Reforgers.
    #[test]
    fn r1420_once_the_set_ships_its_items_are_reached_without_a_preview_and_the_reforgers_still_come() {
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
        assert_eq!(added.iter().filter(|card| card.def_id == REFORGER).count(), 2);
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
