//! C+ #65.5 Mythic Grape (SPEC §8.7 row 65.5, R10343014, R380, R60, R387, R4, R247, R767000).
//! Discover (§6.3) one of the non-token Mythics of every set (R380), added to hand at the declared `setCost`, a full
//! hand burning it (R4). A token's rarity never feeds a pool (§5), this Grape included (R387). Until #10343 it
//! replaced the hand with random Mythics (R3563000), at their own prices since #8846 (R8846003).

use jackioh_engine::effects::{discovered_card, replace_hand_with_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-065-5";

const PICKED: &str = "picked";
/// The declared price, read as the Cry begins: by the pick the Grape is in its graveyard, its tuning gone (R78).
const PRICE: &str = "price";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "query": { "rarity": "Mythic" },
                "prompt": "Discover a Mythic card",
                "radiant": radiant,
                "data": { PRICE: param(&*ctx, "setCost") },
            })))]
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(card) = discovered_card(ctx) else {
                    return vec![];
                };
                let price = ctx.data.get(PRICE).cloned();
                vec![add_to_hand(json_as(json!({ "defId": card, "radiant": radiant, "costOverride": price })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// A new hand of random Mythics, until #10343. `priced`: at the declared `setCost` (R386).
fn new_hand(priced: bool) -> CardScripts {
    let [base, radiant] = [false, true].map(|radiant| Script {
        cry: Some(hook(move |ctx| {
            let cost = priced.then(|| param(&*ctx, "setCost"));
            let args = json!({ "query": { "rarity": "Mythic" }, "costOverride": cost, "radiant": radiant });
            vec![replace_hand_with_random(json_as(args))]
        })),
        ..Script::default()
    });
    CardScripts { base, radiant }
}

/// R767000: before #10343.
pub fn script_before_10343() -> CardScripts {
    new_hand(false)
}

/// R767000: before #8846.
pub fn script_before_8846() -> CardScripts {
    new_hand(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const MYTHIC_GRAPE: &str = "classicplus-065-5";
    const TIMMY: &str = "core-011";

    #[test]
    fn r8846003_r767000_the_script_kept_for_before_8846_makes_the_mythics_cost_0() {
        for radiant in [false, true] {
            for (nerfed, cost) in [(false, 0), (true, 1)] {
                crate::under_kept_as(
                    MYTHIC_GRAPE,
                    script_before_8846(),
                    |def| {
                        def.params = json_as(json!([
                            { "key": "setCost", "base": 0, "radiant": 0, "better": "down", "step": 1, "min": 0 }
                        ]));
                    },
                    || {
                        let mut s = scenario(json!({
                            "p1": { "hand": [{ "def": MYTHIC_GRAPE, "radiant": radiant }, FILLER, TIMMY] },
                            "p2": { "hand": [FILLER] },
                        }));
                        if nerfed {
                            assert_eq!(crate::degrade_number(&mut s, MYTHIC_GRAPE, "setCost"), 1);
                        }
                        s.play(MYTHIC_GRAPE, json!({}));
                        let hand = s.hand(P1);
                        assert_eq!(hand.len(), 2);
                        assert!(hand.iter().all(|card| card.cost_override == Some(cost)));
                    },
                );
            }
        }
    }

    #[test]
    fn r5560000_it_stays_a_simple_fruit() {
        let lines = jackioh_engine::catalog::code_lines_of(MYTHIC_GRAPE).expect("a listed script");
        assert!(lines <= jackioh_engine::config::SIMPLE_LEVEL_CODE_LINES, "{lines} lines");
    }

    fn hand_of(radiant: bool, seed: &str, held: usize) -> Scenario {
        let mut hand = vec![card_spec(MYTHIC_GRAPE, radiant)];
        hand.extend(vec![json!(FILLER); held]);
        scenario(json!({ "seed": seed, "p1": { "hand": hand }, "p2": { "hand": [FILLER] } }))
    }

    /// Plays the Grape and takes the first of its offer: the offer.
    fn discover(s: &mut Scenario) -> Vec<String> {
        s.play(MYTHIC_GRAPE, json!({}));
        let pending = must(s.state().pending.clone(), "the Discover");
        assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
        let offer = s.prompt_modes();
        s.answer(pick::mode(&offer[0]));
        assert_no_prompt(s);
        offer
    }

    fn adds_the_pick_for_0(radiant: bool) {
        let mut sets: IndexSet<SetName> = IndexSet::new();
        for n in 0..20 {
            let mut s = hand_of(radiant, &format!("mythic-{n}"), 2);
            let offer = discover(&mut s);
            let different: IndexSet<&String> = offer.iter().collect();
            assert_eq!((offer.len(), different.len()), (3, 3), "seed {n}: {offer:?}");
            for id in &offer {
                let def = def_of(Some(s.state()), id);
                assert!(def.rarity == Rarity::Mythic && !def.token, "R380, R387: {id}");
                sets.insert(def.set);
            }
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 3, "the hand is kept");
            let added = &hand[2];
            assert_eq!((added.def_id.as_str(), added.radiant), (offer[0].as_str(), radiant));
            assert_eq!(cost_now(s.state(), added), 0);
        }
        assert!(sets.len() > 1, "of every set: {sets:?}");
    }

    #[test]
    fn r10343014_base_it_discovers_a_mythic_of_any_set_which_costs_0() {
        adds_the_pick_for_0(false);
    }

    #[test]
    fn r10343014_radiant_the_mythic_is_radiant() {
        adds_the_pick_for_0(true);
    }

    #[test]
    fn r4_r10343014_into_a_full_hand_the_pick_burns() {
        let mut s = hand_of(false, "mythic-full", HAND_CAP as usize - 1);
        s.state_mut().players[P1].hand_cap = Some(HAND_CAP - 1);
        let offer = discover(&mut s);
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize - 1);
        s.expect_in_zone(offer[0].as_str(), "graveyard");
    }

    #[test]
    fn r386_r10343014_its_price_is_tuned() {
        let mut s = hand_of(false, "mythic-nerfed", 1);
        assert_eq!(crate::degrade_number(&mut s, MYTHIC_GRAPE, "setCost"), 1);
        discover(&mut s);
        assert_eq!(cost_now(s.state(), &s.hand(P1)[1]), 1);
    }

    #[test]
    fn r767000_r3563000_the_script_kept_before_10343_replaces_the_hand_with_distinct_mythics_at_their_own_cost() {
        for radiant in [false, true] {
            crate::under_kept(MYTHIC_GRAPE, script_before_10343(), || {
                let mut s = hand_of(radiant, "mythic-kept", 5);
                let old: Vec<String> = s.hand(P1)[1..].iter().map(|card| card.id.clone()).collect();
                s.play(MYTHIC_GRAPE, json!({}));
                assert_no_prompt(&s);
                assert!(!s.last_events().iter().any(|event| event.event_type() == GameEventType::Discarded));
                assert!(old.iter().all(|id| s.card(id).zone.z() == ZoneName::Graveyard));
                let hand = s.hand(P1);
                let ids: IndexSet<&String> = hand.iter().map(|card| &card.def_id).collect();
                assert_eq!((hand.len(), ids.len()), (5, 5), "one for one, no repeat");
                for card in &hand {
                    let def = def_of(Some(s.state()), &card.def_id);
                    assert!(def.rarity == Rarity::Mythic && !def.token);
                    assert_eq!((card.radiant, card.cost_override, card.cost_mod), (radiant, None, 0), "R8846003");
                }
            });
        }
    }

    #[test]
    fn r129_r767000_the_kept_script_draws_nothing_for_an_empty_hand() {
        crate::under_kept(MYTHIC_GRAPE, script_before_10343(), || {
            let mut s = hand_of(false, "mythic-empty", 0);
            let cursor = s.state().rng_cursor;
            s.play(MYTHIC_GRAPE, json!({}));
            assert!(s.hand(P1).is_empty());
            assert_eq!(s.state().rng_cursor, cursor);
        });
    }
}
