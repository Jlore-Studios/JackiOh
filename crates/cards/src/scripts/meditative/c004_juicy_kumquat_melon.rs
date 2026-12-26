//! M #4 Juicy Kumquat Melon (SPEC §8.8 row 4, §2.4, R801, R65, R58, R457, R749, R767000).
//! Six draws in cost order. A cost is read as `matches_library_filter` reads it (R65). The six picks
//! are made as the effect begins and noted on the resolving card (`remember`), so a cast-on-draw pause
//! cannot lose them; each is then a real `draw_from_library` (R58, hand cap, R457). A cost with no
//! match draws nothing and causes no fatigue. The Radiant discount is read through `param`; the base
//! face prints none (R749).

use jackioh_engine::effects::{ForEachCardArgs, draw_from_library, for_each_card, remember, set_cost_mod};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-004";

const COSTS: [i32; 6] = [0, 1, 2, 3, 4, 5];

const PICKED_KEY: &str = "kumquatPicked";

/// The topmost library card of `cost`, of `set` when one is named (R65, R801), or None.
fn topmost_of_cost(state: &GameState, controller: PlayerId, cost: i32, set: Option<SetName>) -> Option<String> {
    zone_cards(state, controller, OffFieldZone::Library)
        .iter()
        .find(|card| {
            set.is_none_or(|set| def_of(Some(state), &card.def_id).set == set)
                && effective_cost(state, card, Default::default()) == cost
        })
        .map(|card| card.id.clone())
}

fn picked(ctx: &EffectContext<'_>) -> Vec<String> {
    recalled(ctx, PICKED_KEY)
        .as_ref()
        .and_then(|value| value.as_array())
        .map(|ids| ids.iter().filter_map(|id| id.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

/// "They": the picked cards that reached the hand (R58: a cast-on-draw card does not).
fn picked_in_hand(ctx: &EffectContext<'_>) -> Vec<CardInstance> {
    let picked: std::collections::BTreeSet<String> = picked(ctx).into_iter().collect();
    zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Hand)
        .iter()
        .filter(|card| picked.contains(&card.id))
        .map(CardInstance::clone)
        .collect()
}

fn draw_picked(instance_id: &str) -> Effect {
    draw_from_library(json_as(json!({ "instanceId": instance_id })))
}

fn cry(ctx: &mut EffectContext<'_>, set: Option<SetName>) -> Vec<Effect> {
    let state: &GameState = ctx.state;
    let choices: Vec<Value> =
        COSTS.iter().filter_map(|cost| topmost_of_cost(state, ctx.controller, *cost, set)).map(Value::from).collect();
    vec![
        remember(json_as(json!({ "key": PICKED_KEY, "value": choices }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(|now: &mut EffectContext<'_>| picked(now)),
            each: Arc::new(draw_picked),
        }),
    ]
}

fn melon(set: Option<SetName>) -> CardScripts {
    let base = Script {
        cry: Some(hook(move |ctx| cry(ctx, set))),
        ..Script::default()
    };

    let radiant = Script {
        cry: Some(hook(move |ctx| {
            // The declared `discount` (R386) on each picked card in the hand (R4).
            let discount = param(&*ctx, "discount");
            let mut effects = cry(ctx, set);
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(|now: &mut EffectContext<'_>| {
                    picked_in_hand(now).into_iter().map(|card| card.id).collect()
                }),
                each: Arc::new(move |instance_id: &str| {
                    set_cost_mod(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                        "amount": -discount,
                        "inHandOnly": true,
                    })))
                }),
            }));
            effects
        })),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    melon(None)
}

/// R767000: before #9280, Meditative cards only (R801).
pub fn script_before_9280() -> CardScripts {
    melon(Some(SetName::Meditative))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const MELON: &str = "meditative-004";
    const GIFT: &str = "meditative-006";
    const CUTS: &str = "meditative-005";
    const DISRUPTOR: &str = "meditative-001";
    const INTROSPECTION: &str = "meditative-007";
    const FISHING: &str = "meditative-021";
    const CHEAP: &str = "core-010";
    const BIG: &str = "classic-060";
    const DIVIDEND: &str = "core-024";

    fn drawn_defs(s: &Scenario) -> Vec<String> {
        collect_events!(s.events(), GameEvent::Drawn { def_id, .. } => def_id.clone())
    }

    mod meditative_004 {
        use super::*;

        #[test]
        fn r801_draws_the_topmost_card_of_each_cost_0_to_5_in_cost_order() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [MELON, FILLER],
                    "mana": 9,
                    "library": [GIFT, CUTS, DISRUPTOR, MENACE, INTROSPECTION, BIG],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.play(MELON, json!({}));

            assert_eq!(drawn_defs(&s), vec![GIFT, CUTS, DISRUPTOR, MENACE, INTROSPECTION]);
            assert_eq!(s.hand(P1).len(), 6);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![BIG]);
            s.expect_health(P1, HERO_HEALTH);
            assert_eq!(s.state().players.p1.fatigue_count, 0);
        }

        /// Since issue #9280 a card of any set counts; the script kept from before it passed one over (R767000).
        #[test]
        fn r801_a_non_meditative_card_of_that_cost_is_drawn_and_the_kept_script_passed_it_over() {
            let played = || {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [MELON, FILLER],
                        "mana": 9,
                        // A (0) and a (1) that are not Meditative sit above the Meditative matches.
                        "library": [CHEAP, SPELL, GIFT, CUTS],
                    },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(MELON, json!({}));
                (drawn_defs(&s), def_ids(&s.pile(P1, "library")))
            };

            let (drawn, library) = played();
            assert_eq!(drawn, vec![CHEAP, SPELL]);
            assert_eq!(library, vec![GIFT, CUTS]);

            let (drawn, library) = under_kept(MELON, script_before_9280(), played);
            assert_eq!(drawn, vec![GIFT, CUTS]);
            assert_eq!(library, vec![CHEAP, SPELL]);
        }

        #[test]
        fn r801_a_cost_with_no_match_draws_nothing_and_no_fatigue() {
            let mut s = scenario(json!({
                "p1": { "hand": [MELON, FILLER], "mana": 9, "library": [BIG, BIG] },
                "p2": { "hand": [FILLER] },
            }));

            s.play(MELON, json!({}));

            assert!(drawn_defs(&s).is_empty());
            assert_eq!(s.hand(P1).len(), 1);
            assert_eq!(s.pile(P1, "library").len(), 2);
            s.expect_health(P1, HERO_HEALTH);
            assert_eq!(s.state().players.p1.fatigue_count, 0);
        }

        #[test]
        fn r65_an_x_card_counts_0_and_an_embiggen_card_its_base() {
            crate::register_all();
            let game = |library: Value| {
                scenario(json!({
                    "p1": { "hand": [MELON, FILLER], "mana": 9, "library": library },
                    "p2": { "hand": [FILLER] },
                }))
            };
            // The X card counts 0 (R65), so it is the topmost (0) and the one under it stays.
            let mut s = game(json!([DIVIDEND, FISHING, CUTS]));
            let dividend = s.card(DIVIDEND).clone();
            assert_eq!(effective_cost(s.state(), &dividend, Default::default()), 0);

            s.play(MELON, json!({}));

            assert_eq!(drawn_defs(&s), vec![DIVIDEND, CUTS]);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![FISHING]);

            // Read at its base price (0), not its paid price (1).
            let mut s = game(json!([FISHING, CUTS]));
            s.play(MELON, json!({}));
            assert_eq!(drawn_defs(&s), vec![FISHING, CUTS]);
            assert!(s.pile(P1, "library").is_empty());
        }

        #[test]
        fn draws_no_random_number() {
            let mut s = scenario(json!({
                "seed": "meditative-004-no-rng",
                "p1": {
                    "hand": [MELON, FILLER],
                    "mana": 9,
                    "library": [GIFT, CUTS, DISRUPTOR, MENACE, INTROSPECTION, BIG],
                },
                "p2": { "hand": [FILLER] },
            }));
            let cursor = s.state().rng_cursor;

            s.play(MELON, json!({}));

            assert_eq!(drawn_defs(&s).len(), 5);
            assert_eq!(s.state().rng_cursor, cursor);
        }

        #[test]
        fn a_full_hand_burns_the_draw() {
            crate::register_all();
            let mut hand: Vec<Value> = vec![json!(MELON)];
            hand.extend(vec![json!(FILLER); 9]);
            let mut s = scenario(json!({
                "p1": {
                    "hand": hand,
                    "mana": 9,
                    "library": [GIFT, CUTS, DISRUPTOR, INTROSPECTION],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.play(MELON, json!({}));

            assert_eq!(s.hand(P1).len(), 10);
            assert_eq!(s.card(GIFT).zone.z(), ZoneName::Hand);
            for def in [CUTS, DISRUPTOR, INTROSPECTION] {
                assert_eq!(s.card(def).zone.z(), ZoneName::Graveyard, "{def} burns");
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn radiant_each_card_that_reaches_the_hand_costs_2_less() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [card_spec(MELON, true), FILLER],
                        "mana": 9,
                        "library": [GIFT, CUTS, DISRUPTOR, INTROSPECTION],
                    },
                    "p2": { "hand": [FILLER] },
                }));

                s.play(MELON, json!({}));

                assert_eq!(drawn_defs(&s), vec![GIFT, CUTS, DISRUPTOR, INTROSPECTION]);
                for def in [GIFT, CUTS, DISRUPTOR, INTROSPECTION] {
                    assert_eq!(s.card(def).cost_mod, -2, "{def} costs 2 less");
                }
                assert_eq!(s.card(FILLER).cost_mod, 0);
            }

            #[test]
            fn radiant_a_picked_card_that_never_reaches_the_hand_takes_no_discount() {
                crate::register_all();
                // A card burned by a full hand never reaches the hand, so the discount's filter passes it over.
                let mut hand: Vec<Value> = vec![json!(card_spec(MELON, true))];
                hand.extend(vec![json!(FILLER); 9]);
                let mut s = scenario(json!({
                    "p1": {
                        "hand": hand,
                        "mana": 9,
                        "library": [GIFT, CUTS],
                    },
                    "p2": { "hand": [FILLER] },
                }));

                s.play(MELON, json!({}));

                assert_eq!(s.card(GIFT).cost_mod, -2);
                assert_eq!(s.card(GIFT).zone.z(), ZoneName::Hand);
                assert_eq!(s.card(CUTS).zone.z(), ZoneName::Graveyard);
                assert_eq!(s.card(CUTS).cost_mod, 0);
            }
        }
    }
}
