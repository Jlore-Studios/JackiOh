//! M #4 Juicy Kumquat Melon (SPEC §8.8 row 4, §2.4, R801, R65, R58, R457, R749).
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

/// The topmost library card of `cost`, Meditative (R65, R801), or None.
fn topmost_of_cost(state: &GameState, controller: PlayerId, cost: i32) -> Option<String> {
    zone_cards(state, controller, OffFieldZone::Library)
        .iter()
        .find(|card| {
            def_of(Some(state), &card.def_id).set == SetName::Meditative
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

fn cry(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let state: &GameState = ctx.state;
    let choices: Vec<Value> =
        COSTS.iter().filter_map(|cost| topmost_of_cost(state, ctx.controller, *cost)).map(Value::from).collect();
    vec![
        remember(json_as(json!({ "key": PICKED_KEY, "value": choices }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(|now: &mut EffectContext<'_>| picked(now)),
            each: Arc::new(draw_picked),
        }),
    ]
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(cry)),
        ..Script::default()
    };

    let radiant = Script {
        cry: Some(hook(|ctx| {
            // The declared `discount` (R386) on each picked card in the hand (R4).
            let discount = param(&*ctx, "discount");
            let mut effects = cry(ctx);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::def_ids;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const MELON: &str = "meditative-004";
    const GIFT: &str = "meditative-006"; // Me no Likey
    const CUTS: &str = "meditative-005"; // Death by 1000 cuts
    const DISRUPTOR: &str = "meditative-001"; // Disruptive Disruptor
    const INTROSPECTION: &str = "meditative-007"; // Introspection
    const FISHING: &str = "meditative-021"; // API Key Fishing
    const FILLER: &str = "core-005"; // Stockpile
    const CHEAP: &str = "core-010"; // Rapid Replenish
    const MENACE: &str = "core-019"; // Midrange Menace
    const BIG: &str = "classic-060"; // Pile On
    const DIVIDEND: &str = "core-024"; // Efficiency Dividend

    fn drawn_defs(s: &Scenario) -> Vec<String> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Drawn { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect()
    }

    mod meditative_004 {
        use super::*;

        #[test]
        fn r801_draws_the_topmost_meditative_card_of_each_cost_0_to_5_in_cost_order() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [MELON, FILLER],
                    "mana": 9,
                    "library": [GIFT, CUTS, DISRUPTOR, MENACE, INTROSPECTION, BIG],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.play(MELON, json!({}));

            assert_eq!(drawn_defs(&s), vec![GIFT, CUTS, DISRUPTOR, INTROSPECTION]);
            assert_eq!(s.hand(P1).len(), 5);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![MENACE, BIG]);
            s.expect_health(P1, HERO_HEALTH);
            assert_eq!(s.state().players.p1.fatigue_count, 0);
        }

        #[test]
        fn r801_a_non_meditative_card_of_that_cost_is_passed_over() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [MELON, FILLER],
                    "mana": 9,
                    // A (0) and a (1) that are not Meditative sit above the Meditative matches.
                    "library": [CHEAP, FILLER, GIFT, CUTS],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.play(MELON, json!({}));

            assert_eq!(drawn_defs(&s), vec![GIFT, CUTS]);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![CHEAP, FILLER]);
        }

        #[test]
        fn r801_a_cost_with_no_match_draws_nothing_and_no_fatigue() {
            let mut s = scenario(json!({
                "p1": { "hand": [MELON, FILLER], "mana": 9, "library": [CHEAP, FILLER] },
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
            // No X-cost Meditative card exists yet: the X card counts 0 (R65) but is passed over.
            let mut s = scenario(json!({
                "p1": {
                    "hand": [MELON, FILLER],
                    "mana": 9,
                    "library": [DIVIDEND, FISHING, CUTS],
                },
                "p2": { "hand": [FILLER] },
            }));
            let dividend = s.card(DIVIDEND).clone();
            assert_eq!(effective_cost(s.state(), &dividend, Default::default()), 0);

            s.play(MELON, json!({}));

            // Read at its base price (0), not its paid price (1).
            assert_eq!(drawn_defs(&s), vec![FISHING, CUTS]);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![DIVIDEND]);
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

            assert_eq!(drawn_defs(&s).len(), 4);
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
                        "hand": [{ "def": MELON, "radiant": true }, FILLER],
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
                // No cast-on-draw Meditative card exists yet: a card burned by a full hand never
                // reaches the hand, so the discount's filter passes it over.
                let mut hand: Vec<Value> = vec![json!({ "def": MELON, "radiant": true })];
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
