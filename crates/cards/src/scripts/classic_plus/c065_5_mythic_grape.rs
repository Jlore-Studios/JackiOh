//! C+ #65.5 Mythic Grape (SPEC §8.7 row 65.5, R11, R380, R60, R387, R129, R97, R3563000, R8846003, R74, §5).
//! The Grape is resolving, so "each other card" is the whole hand. `replaceHandWithRandom` MOVES each card to
//! the graveyard (a unit-token card ceases to exist, R11), not a discard, so nothing that answers a discard
//! sees it; then adds as many random non-token Mythics of every set (R380, #76 Field of Dreams' reading),
//! no repeat until the pool runs out (R3563000). A token's rarity never feeds a pool (§5), this Grape included (R387). An empty hand
//! moves nothing and draws nothing from the rng (R129). Since #8846 they keep their printed Costs (R8846003);
//! `script_before_8846` keeps the declared `setCost` (R386, R767000). Its script stays short enough for the
//! Fruit pools narrowed to their simplest level (R5560000).

use jackioh_engine::effects::replace_hand_with_random;
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-065-5";

/// Both faces; `priced`: each Mythic costs the declared `setCost` (R386), as before #8846.
fn faces(priced: bool) -> CardScripts {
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

pub fn script() -> CardScripts {
    faces(false)
}

/// R767000: until issue #8846 the Mythics cost (0) (R8846003).
pub fn script_before_8846() -> CardScripts {
    faces(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const MYTHIC_GRAPE: &str = "classicplus-065-5";
    const TIMMY: &str = "core-011";
    const RUSH: &str = "core-t-rush"; // Rush Token: a unit-token card

    fn has_event(events: &[GameEvent], kind: &str) -> bool {
        events.iter().any(|event| event.event_type().as_str() == kind)
    }

    /// R767000, R386: the script kept for before #8846 prices them at its `setCost`, which a Nerf raises.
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

    /// R5560000: a pool narrowed to its simplest level still holds it: its kept script must not grow it out.
    #[test]
    fn r5560000_it_stays_a_simple_fruit() {
        let lines = jackioh_engine::catalog::code_lines_of(MYTHIC_GRAPE).expect("a listed script");
        assert!(lines <= jackioh_engine::config::SIMPLE_LEVEL_CODE_LINES, "{lines} lines");
    }

    mod base {
        use super::*;

        #[test]
        fn s6_3_each_other_hand_card_goes_to_your_graveyard_and_is_replaced_one_for_one_by_a_mythic_at_its_own_cost() {
            let mut s = scenario(json!({ "p1": { "hand": [MYTHIC_GRAPE, FILLER, TIMMY, FILLER] }, "p2": { "hand": [FILLER] } }));
            let old: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id != MYTHIC_GRAPE).collect();
            s.play(MYTHIC_GRAPE, json!({}));

            assert!(old.iter().all(|card| s.card(&card.id).zone.z() == ZoneName::Graveyard));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 3);
            for card in &hand {
                let mythic = def_of(Some(s.state()), &card.def_id);
                assert_eq!(mythic.rarity, Rarity::Mythic);
                assert!(!mythic.token);
                assert_eq!((card.cost_override, card.cost_mod), (None, 0), "R8846003");
                assert!(!card.radiant);
            }
        }

        #[test]
        fn build_it_is_not_a_discard_no_discarded_event_each_card_reported_by_enteredgraveyard() {
            let mut s = scenario(json!({ "p1": { "hand": [MYTHIC_GRAPE, FILLER, TIMMY] }, "p2": { "hand": [FILLER] } }));
            let old: Vec<String> = s
                .hand(P1)
                .into_iter()
                .filter(|card| card.def_id != MYTHIC_GRAPE)
                .map(|card| card.id)
                .collect();
            s.play(MYTHIC_GRAPE, json!({}));
            assert!(!has_event(s.last_events(), "discarded"));
            let landed: Vec<String> = collect_events!(s.last_events(), GameEvent::EnteredGraveyard { instance_id, .. } => instance_id.clone());
            assert!(old.iter().all(|id| landed.contains(id)));
        }

        #[test]
        fn r380_r387_over_many_seeds_the_new_cards_are_non_token_mythics_of_every_set_never_a_grape() {
            crate::register_all();
            let mut seen: IndexSet<String> = IndexSet::new();
            for i in 0..40 {
                let mut s = scenario(json!({
                    "seed": format!("mythic-{i}"),
                    "p1": { "hand": [MYTHIC_GRAPE, FILLER, FILLER, FILLER] },
                    "p2": { "hand": [FILLER] }
                }));
                s.play(MYTHIC_GRAPE, json!({}));
                for card in s.hand(P1) {
                    seen.insert(card.def_id);
                }
            }
            assert!(!seen.iter().any(|id| id.starts_with("classicplus-065")));
            let sets: IndexSet<&str> = seen.iter().map(|id| id.split('-').next().unwrap_or("")).collect();
            assert!(sets.len() > 1);
        }

        #[test]
        fn r11_a_unit_token_card_in_the_hand_ceases_to_exist_and_is_still_replaced() {
            let mut s = scenario(json!({ "p1": { "hand": [MYTHIC_GRAPE, RUSH, FILLER] }, "p2": { "hand": [FILLER] } }));
            let token = s.card(RUSH).id.clone();
            s.play(MYTHIC_GRAPE, json!({}));
            assert!(!s.pile(P1, "graveyard").iter().any(|card| card.id == token));
            assert_eq!(s.hand(P1).len(), 2);
        }

        #[test]
        fn r129_an_empty_hand_does_nothing_and_draws_nothing_from_the_rng() {
            let mut s = scenario(json!({ "p1": { "hand": [MYTHIC_GRAPE] }, "p2": { "hand": [FILLER] } }));
            let cursor = s.state().rng_cursor;
            s.play(MYTHIC_GRAPE, json!({}));
            assert!(s.hand(P1).is_empty());
            assert_eq!(s.state().rng_cursor, cursor);
            assert!(!has_event(s.last_events(), "addedToHand"));
        }

        #[test]
        fn r97_the_old_cards_are_public_in_the_graveyard_the_new_ones_reach_the_opponent_under_the_sentinel() {
            let mut s = scenario(json!({ "p1": { "hand": [MYTHIC_GRAPE, TIMMY] }, "p2": { "hand": [FILLER] } }));
            let old = s.card(TIMMY).id.clone();
            s.play(MYTHIC_GRAPE, json!({}));
            let theirs = s.view(P2);
            let graveyard = js(&theirs.opponent.graveyard);
            assert!(
                graveyard
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|card| card["instanceId"] == json!(old) && card["defId"] == json!(TIMMY))
            );
            let added: Vec<&GameEvent> = theirs
                .events
                .iter()
                .filter(|event| event.event_type().as_str() == "addedToHand")
                .collect();
            assert_eq!(added.len(), 1);
            assert!(
                added
                    .iter()
                    .all(|event| matches!(event, GameEvent::AddedToHand { def_id, .. } if def_id == "hidden"))
            );
            let mythic = s.hand(P1).first().map(|card| card.id.clone()).unwrap_or_else(|| "?".to_string());
            assert!(!serde_json::to_string(&theirs).unwrap().contains(&mythic));
        }

        #[test]
        fn r3563000_one_cast_hands_out_distinct_mythics() {
            for i in 0..20 {
                let mut s = scenario(json!({
                    "seed": format!("distinct-{i}"),
                    "p1": { "hand": [MYTHIC_GRAPE, FILLER, FILLER, FILLER, FILLER, FILLER] },
                    "p2": { "hand": [FILLER] }
                }));
                s.play(MYTHIC_GRAPE, json!({}));
                let ids: IndexSet<String> = s.hand(P1).into_iter().map(|card| card.def_id).collect();
                assert_eq!(ids.len(), 5, "seed distinct-{i}: a Mythic repeats");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r74_r8846003_the_mythics_are_radiant_and_keep_their_cost() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": MYTHIC_GRAPE, "radiant": true }, FILLER, TIMMY] },
                "p2": { "hand": [FILLER] }
            }));
            s.play(MYTHIC_GRAPE, json!({}));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 2);
            assert!(hand.iter().all(|card| card.radiant && card.cost_override.is_none()));
            assert!(hand.iter().all(|card| def_of(Some(s.state()), &card.def_id).rarity == Rarity::Mythic));
        }

        #[test]
        fn r3563000_one_cast_hands_out_distinct_radiant_mythics() {
            for i in 0..20 {
                let mut s = scenario(json!({
                    "seed": format!("distinct-r-{i}"),
                    "p1": { "hand": [{ "def": MYTHIC_GRAPE, "radiant": true }, FILLER, FILLER, FILLER, FILLER, FILLER] },
                    "p2": { "hand": [FILLER] }
                }));
                s.play(MYTHIC_GRAPE, json!({}));
                let ids: IndexSet<String> = s.hand(P1).into_iter().map(|card| card.def_id).collect();
                assert_eq!(ids.len(), 5, "seed distinct-r-{i}: a Mythic repeats");
            }
        }

        #[test]
        fn r129_an_empty_hand_does_nothing_on_the_radiant_face_either() {
            let mut s = scenario(json!({ "p1": { "hand": [{ "def": MYTHIC_GRAPE, "radiant": true }] }, "p2": { "hand": [FILLER] } }));
            let cursor = s.state().rng_cursor;
            s.play(MYTHIC_GRAPE, json!({}));
            assert!(s.hand(P1).is_empty());
            assert_eq!(s.state().rng_cursor, cursor);
        }
    }
}
