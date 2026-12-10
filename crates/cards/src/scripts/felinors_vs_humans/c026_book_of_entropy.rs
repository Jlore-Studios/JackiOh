//! SPEC §8.14 FvH #26 Book of Entropy.
//! R5253002: S #124's add of `cards` (R386) from the Call to Chaos editions (R3869001): any card tagged Call
//! to Chaos from the sets that ship (R380), so FvH #100 joins as its set ships (R1420). One cast's draws
//! differ while `UNIQUE_RANDOM_DRAWS` holds (R3563000), hidden from the opponent as every add (R440). A
//! full hand burns the rest (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-026";

fn entropy(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(crate::query::call_to_chaos_editions()),
                count: Some(param(&*ctx, "cards")),
                radiant: radiant.then_some(true),
                ..AddRandomFromCatalogArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: entropy(false),
        radiant: entropy(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// FvH #100, the set's own Call to Chaos.
    const FVH_CHAOS: &str = "felinorsvshumans-100";

    fn holding(radiant: bool, seed: &str, fillers: usize) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend((0..fillers).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    /// Added to p1's hand by the last step: `(def id, radiant)`.
    fn added(s: &Scenario) -> Vec<(String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => {
                    let card = s.card(instance_id);
                    Some((card.def_id.clone(), card.radiant))
                }
                _ => None,
            })
            .collect()
    }

    fn is_call_to_chaos(def_id: &str) -> bool {
        crate::card_def(def_id).tags.contains(&Tag::CallToChaos)
    }

    fn pool() -> Vec<String> {
        crate::query::query(&crate::query::call_to_chaos_editions())
            .into_iter()
            .map(|def| def.id.clone())
            .collect()
    }

    /// The set ships (R5222000), so its own edition is among the shipped ones.
    #[test]
    fn r5253002_the_pool_is_every_shipped_edition_and_the_sets_own_once_it_ships() {
        crate::register_all();
        assert!(set_ships(SetName::FelinorsVsHumans));
        let shipped = pool();
        assert!(shipped.len() > 2, "{shipped:?}");
        assert!(shipped.iter().all(|def_id| is_call_to_chaos(def_id)), "{shipped:?}");
        assert!(shipped.contains(&FVH_CHAOS.to_string()), "{shipped:?}");
        assert!(shipped.iter().any(|def_id| def_id != FVH_CHAOS), "{shipped:?}");
    }

    #[test]
    fn r440_the_cards_added_are_hidden_from_the_opponent_on_both_faces() {
        for radiant in [false, true] {
            let mut s = holding(radiant, "entropy-hidden", 1);
            s.play(ID, json!({}));
            let theirs = js(&s.view(P2)).to_string();
            let mine = js(&s.view(P1)).to_string();
            for (def_id, _) in nonempty(added(&s), "the cards added") {
                assert!(!theirs.contains(&def_id), "radiant {radiant}: p2 sees {def_id}");
                assert!(mine.contains(&def_id), "radiant {radiant}: p1 sees {def_id}");
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5253002_r3563000_adds_two_different_random_call_to_chaos_cards() {
            let mut seen: IndexSet<String> = IndexSet::new();
            for n in 0..10 {
                let mut s = holding(false, &format!("entropy-{n}"), 1);
                s.play(ID, json!({}));
                let added = added(&s);
                assert_eq!(added.len(), 2, "{added:?}");
                assert_ne!(added[0].0, added[1].0, "{added:?}");
                for (def_id, radiant) in nonempty(added, "the cards added") {
                    assert!(is_call_to_chaos(&def_id), "{def_id} is a Call to Chaos");
                    assert!(!radiant, "{def_id}");
                    seen.insert(def_id);
                }
            }
            assert!(seen.len() > 2, "{seen:?}");
        }

        #[test]
        fn r386_cards_reads_through_param() {
            let mut s = holding(false, "entropy-param", 1);
            step_param(s.card_mut(ID), "cards", 1);
            s.play(ID, json!({}));
            assert_eq!(added(&s).len(), 3);
        }

        #[test]
        fn s2_4_a_full_hand_burns_what_does_not_fit() {
            let mut s = holding(false, "entropy-full", 9);
            s.play(ID, json!({}));
            assert_eq!(added(&s).len(), 1);
            let burned = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Burned { def_id, .. } if is_call_to_chaos(def_id)))
                .count();
            assert_eq!(burned, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn adds_two_radiant_call_to_chaos_cards() {
            let mut s = holding(true, "entropy-radiant", 1);
            s.play(ID, json!({}));
            let added = added(&s);
            assert_eq!(added.len(), 2, "{added:?}");
            assert!(added.iter().all(|(def_id, radiant)| *radiant && is_call_to_chaos(def_id)), "{added:?}");
        }
    }
}
