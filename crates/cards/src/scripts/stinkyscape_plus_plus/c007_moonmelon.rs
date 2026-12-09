//! SPEC §8.15 S++ #7 Moonmelon (R380, R4, R65).
//! Adds random Other-Origins cards.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-007";

fn moonmelon(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut args = json!({
                "query": { "tags": ["Other-Origins"], "token": true },
                "count": param(&*ctx, "cards"),
            });
            if radiant {
                args["radiant"] = json!(true);
                args["costMod"] = json!(-param(&*ctx, "discount"));
            }
            vec![add_random_from_catalog(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: moonmelon(false),
        radiant: moonmelon(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const FILLER: &str = "core-005";
    const CARDS: usize = 3;
    const DISCOUNT: i32 = 1;
    const SEEDS: usize = 20;

    fn moonmelon(seed: &str, radiant: bool, fillers: usize) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(vec![json!(FILLER); fillers]);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn cast(seed: &str, radiant: bool) -> Scenario {
        let mut s = moonmelon(seed, radiant, 1);
        s.play(ID, json!({}));
        s
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id != FILLER)
            .collect()
    }

    fn printed(card: &CardInstance) -> i32 {
        query_cost(&crate::card_def(&card.def_id))
    }

    fn priced(s: &Scenario, card: &CardInstance) -> i32 {
        effective_cost(s.state(), card, Default::default())
    }

    fn other_origins(card: &CardInstance) -> bool {
        crate::card_def(&card.def_id).tags.contains(&Tag::OtherOrigins)
    }

    mod base {
        use super::*;

        #[test]
        fn r380_adds_three_random_other_origins_cards_to_the_hand() {
            for n in 0..SEEDS {
                let s = cast(&format!("spp-007-base-{n}"), false);
                let cards = added(&s);
                assert_eq!(cards.len(), CARDS, "seed {n}");
                for card in &cards {
                    let def_id = &card.def_id;
                    assert!(other_origins(card), "seed {n}: {def_id} is no Other-Origins card");
                }
            }
        }

        #[test]
        fn the_base_face_adds_no_radiant_card_and_no_discount() {
            for n in 0..SEEDS {
                let s = cast(&format!("spp-007-plain-{n}"), false);
                for card in nonempty(added(&s), "the added cards") {
                    let def_id = &card.def_id;
                    assert!(!card.radiant, "seed {n}: {def_id} is not Radiant");
                    assert_eq!(
                        priced(&s, &card),
                        printed(&card),
                        "seed {n}: {def_id} keeps its cost"
                    );
                }
            }
        }

        #[test]
        fn the_cards_go_to_the_casters_hand_never_the_opponents() {
            let s = cast("spp-007-theirs", false);
            let theirs = crate::def_ids(&s.hand(P2));
            assert_eq!(theirs, [FILLER], "the opponent's hand is untouched");
        }

        #[test]
        fn r4_a_full_hand_burns_the_overflow_and_never_passes_the_cap() {
            let cap = HAND_CAP as usize;
            let mut s = moonmelon("spp-007-full", false, cap - 1);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), cap);
            assert_eq!(added(&s).len(), 1, "one card fits");
            let burned = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Burned { .. }))
                .count();
            assert_eq!(burned, CARDS - 1, "the other two burn");
        }

        #[test]
        fn reads_its_cards_param() {
            let mut s = moonmelon("spp-007-param", false, 1);
            set_param(s.card_mut(ID), "cards", 4);
            s.play(ID, json!({}));
            let cards = added(&s);
            assert_eq!(cards.len(), 4);
            assert!(cards.iter().all(other_origins));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r65_adds_three_radiant_other_origins_cards_each_costing_1_less() {
            for n in 0..SEEDS {
                let s = cast(&format!("spp-007-radiant-{n}"), true);
                let cards = added(&s);
                assert_eq!(cards.len(), CARDS, "seed {n}");
                for card in &cards {
                    let def_id = &card.def_id;
                    assert!(other_origins(card), "seed {n}: {def_id}");
                    assert!(card.radiant, "seed {n}: {def_id} is Radiant");
                    let cheaper = (printed(card) - DISCOUNT).max(0);
                    assert_eq!(priced(&s, card), cheaper, "seed {n}: {def_id} costs 1 less");
                }
            }
        }

        #[test]
        fn r65_a_0_cost_card_never_drops_below_0() {
            let mut zeros = 0;
            for n in 0..SEEDS {
                let s = cast(&format!("spp-007-zero-{n}"), true);
                for card in added(&s).iter().filter(|card| printed(card) == 0) {
                    let def_id = &card.def_id;
                    assert_eq!(priced(&s, card), 0, "seed {n}: {def_id} stays at (0)");
                    zeros += 1;
                }
            }
            assert!(zeros > 0, "a (0) Other-Origins card comes up over the seeds");
        }

        #[test]
        fn reads_its_discount_param() {
            let mut s = moonmelon("spp-007-discount", true, 1);
            set_param(s.card_mut(ID), "discount", 2);
            s.play(ID, json!({}));
            for card in nonempty(added(&s), "the added cards") {
                assert_eq!(priced(&s, &card), (printed(&card) - 2).max(0));
            }
        }
    }
}
