//! SPEC §8.16 VG #91 Coronation (R5865100, R5865453, R7758000, R7760011, R7782000; §6.3, §10.7, R60, R380).
//! Cry: one card drawn from the Heroic cards of the pool's sets (`heroic_cards`, R380) by the game's rng, then
//! that card and its Disciple (`DISCIPLE_OF`) each added through `addWherever`: taken from the deck, else the
//! graveyard, else made; the Radiant face's turned or made Radiant.

use crate::query::{disciple_of, heroic_cards, query};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let pool = query(&heroic_cards());
            let Some(heroic) = ctx.rng.pick(&pool).map(|def| def.id.clone()) else {
                return vec![];
            };
            let radiant = radiant.then_some(true);
            let mut effects = vec![add_wherever(AddWhereverArgs { def_id: heroic.clone(), radiant })];
            if let Some(disciple) = disciple_of(&heroic) {
                effects.push(add_wherever(AddWhereverArgs { def_id: disciple.to_string(), radiant }));
            }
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
    use crate::query::{DISCIPLE_OF, disciple_of};
    use crate::testing::*;

    use super::ID;

    const HEROES: [&str; 6] = [
        "vainglorious-038", // Miho
        "vainglorious-044", // Catherine
        "vainglorious-054", // Viola
        "vainglorious-069", // Yates
        "vainglorious-106", // Lyra
        "vainglorious-177", // Malene
    ];

    fn crowned(radiant: bool, seed: &str, library: Value) -> Scenario {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": library },
            "p2": { "hand": filler(1), "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    /// The Heroic card and its Disciple of each seed's hand, checked against the table and the face.
    fn pairs(radiant: bool) -> Vec<String> {
        (0..16)
            .map(|n| {
                let s = crowned(radiant, &format!("coronation-{radiant}-{n}"), filler(4));
                let hand = s.hand(P1);
                assert_eq!(hand.len(), 2, "seed {n}: the Heroic card and its Disciple");
                let (heroic, disciple) = (&hand[0], &hand[1]);
                let def = card_def(&heroic.def_id);
                assert!(def.tags.contains(&Tag::Heroic) && !def.token, "{}", heroic.def_id);
                assert_eq!(disciple_of(&heroic.def_id), Some(disciple.def_id.as_str()), "seed {n}");
                assert!(card_def(&disciple.def_id).tags.contains(&Tag::Disciple));
                assert!(heroic.radiant == radiant && disciple.radiant == radiant, "seed {n}");
                heroic.def_id.clone()
            })
            .collect()
    }

    mod base {
        use super::*;

        /// R7782000: a random Heroic card, then its Disciple.
        #[test]
        fn r7782000_adds_a_random_heroic_card_and_its_disciple() {
            let drawn = pairs(false);
            let mut kinds = drawn.clone();
            kinds.sort();
            kinds.dedup();
            assert!(kinds.len() > 1, "the pick varies by seed: {drawn:?}");
        }

        /// R5865453 (amended by R7782000): the Heroic pool is every non-token Heroic card, and each has its Disciple.
        #[test]
        fn r5865453_every_heroic_card_of_the_pool_has_a_disciple() {
            let _preview = preview_sets(&[SetName::Vainglorious]);
            let pool: Vec<String> =
                crate::query::query(&crate::query::heroic_cards()).iter().map(|def| def.id.clone()).collect();
            assert_eq!(pool, HEROES.map(str::to_string).to_vec());
            for (heroic, disciple) in DISCIPLE_OF {
                assert!(card_def(heroic).tags.contains(&Tag::Heroic), "{heroic}");
                assert!(card_def(disciple).tags.contains(&Tag::Disciple), "{disciple}");
            }
        }

        /// R7760011, R7782000: the Heroic card is taken from the deck when it is there, not made.
        #[test]
        fn r7782000_takes_the_heroic_card_from_the_deck() {
            let library: Vec<Value> = HEROES.iter().map(|def| json!({ "def": def })).collect();
            let s = crowned(false, "coronation-deck", json!(library));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 2);
            assert_eq!(s.pile(P1, "library").len(), HEROES.len() - 1, "one Heroic card left the deck");
            assert!(s.pile(P1, "library").iter().all(|card| card.def_id != hand[0].def_id));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782000_adds_both_radiant() {
            pairs(true);
        }

        /// R7760011: a Heroic card taken from the deck turns Radiant.
        #[test]
        fn r7782000_a_heroic_card_taken_from_the_deck_turns_radiant() {
            let library: Vec<Value> = HEROES.iter().map(|def| json!({ "def": def })).collect();
            let s = crowned(true, "coronation-deck", json!(library));
            assert_eq!(s.pile(P1, "library").len(), HEROES.len() - 1);
            assert!(s.hand(P1).iter().all(|card| card.radiant));
        }
    }
}
