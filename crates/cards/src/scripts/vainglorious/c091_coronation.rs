//! SPEC §8.16 VG #91 Coronation (R5865100, R5865453, R7758000, R7782000, R9652002; §6.3, §10.7, R60, R380,
//! R767000).
//! Cry: one card drawn from the Heroic cards of the pool's sets (`heroic_cards`, R380) by the game's rng, then
//! a new one of it and of its Disciple (`DISCIPLE_OF`) to hand (`add_new`), Radiant on the Radiant face.

use crate::disciples::add_new;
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
            let mut effects = vec![add_new(&heroic, radiant)];
            effects.extend(disciple_of(&heroic).map(|disciple| add_new(disciple, radiant)));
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

    const HEROES: [&str; 7] = [
        "vainglorious-038", // Miho
        "vainglorious-044", // Catherine
        "vainglorious-054", // Viola
        "vainglorious-069", // Yates
        "vainglorious-106", // Lyra
        "vainglorious-177", // Malene
        "vaingloriousplus-011", // Jafka
    ];

    fn crowned(radiant: bool, seed: &str, library: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": library },
            "p2": { "hand": filler(1), "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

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

        #[test]
        fn r7782000_adds_a_random_heroic_card_and_its_disciple() {
            let drawn = pairs(false);
            let mut kinds = drawn.clone();
            kinds.sort();
            kinds.dedup();
            assert!(kinds.len() > 1, "the pick varies by seed: {drawn:?}");
        }

        #[test]
        fn r5865453_every_heroic_card_of_the_pool_has_a_disciple() {
            // The pool as it is, not as the pool probe (#3117) rotates it.
            let pool: Vec<String> =
                jackioh_engine::testkit::with_pool_shift(0, || crate::query::query(&crate::query::heroic_cards()))
                    .iter()
                    .map(|def| def.id.clone())
                    .collect();
            assert_eq!(pool, HEROES.map(str::to_string).to_vec());
            for (heroic, disciple) in DISCIPLE_OF {
                assert!(card_def(heroic).tags.contains(&Tag::Heroic), "{heroic}");
                assert!(card_def(disciple).tags.contains(&Tag::Disciple), "{disciple}");
            }
        }

        #[test]
        fn r9652002_both_are_new_and_the_deck_keeps_its_own() {
            let library: Vec<Value> = HEROES.iter().map(|def| json!({ "def": def })).collect();
            for radiant in [false, true] {
                let s = crowned(radiant, "coronation-deck", json!(library));
                assert_eq!(s.pile(P1, "library").len(), HEROES.len());
                let hand = s.hand(P1);
                assert_eq!(hand.len(), 2);
                assert!(hand.iter().all(|card| card.radiant == radiant && card.created == Some(true)));
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782000_adds_both_radiant() {
            pairs(true);
        }
    }
}
