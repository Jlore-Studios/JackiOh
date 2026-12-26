//! C #36 Burn (SPEC §8.6 row 36).
//! "Deal N damage" with no target named is targeted (§8's Conventions, as #68's): any unit or hero,
//! chosen with the play (R81); one §4.4 hit, then the draw if the condition holds. The base face reads
//! the mana left as it resolves (after paying, §2.3's temporary mana included), the Radiant face §2.3's
//! max mana; `drawCondition` holds both, so the Cry and the glow agree. R195: in hand it glows when
//! playing it now would draw, after paying its price now (R65's `effectiveCost`), so a surcharge (C #77)
//! moves it (`tests/cross/condition_active.rs`). Numbers via `param` (R386). Its name is a rules word,
//! read as this card only when `refs` lists it (R381).

use jackioh_engine::prelude::*;
use jackioh_engine::effects::{damage, draw};

pub const ID: &str = "classic-036";

/// §8's Conventions.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))]
}

fn draw_condition(state: &GameState, controller: PlayerId, threshold: i32, radiant: bool, left_now: i32) -> bool {
    let mana = if radiant { max_mana_of(state, controller) } else { left_now };
    mana >= threshold
}

fn burn(radiant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let mut effects = vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": param(ctx, "damage") })))];
            let threshold = param(ctx, "threshold");
            let left = unspent_mana_of(ctx.state, ctx.controller);
            if draw_condition(ctx.state, ctx.controller, threshold, radiant, left) {
                effects.push(draw(json_as(json!({ "count": param(ctx, "draw") }))));
            }
            effects
        })),
        // R195.
        condition_met: Some(condition_hook(move |c: ConditionContext| -> bool {
            c.zone == ConditionZone::Hand
                && draw_condition(
                    c.state,
                    c.controller,
                    param(&c, "threshold"),
                    radiant,
                    unspent_mana_of(c.state, c.controller) - effective_cost(c.state, c.self_, Default::default()),
                )
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = burn(false);

    let radiant = burn(true);

    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BURN: &str = "classic-036";
    const ANCHOR: &str = "core-010";
    const A: &str = "core-020";
    const B: &str = "core-001";

    mod c_36_burn {
        use super::*;

        #[test]
        fn r381_its_name_is_a_rules_word_it_is_the_one_card_named_burn_and_no_entrys_refs_name_it() {
            crate::register_all();
            let named: Vec<Value> = registered_catalog()
                .values()
                .map(js)
                .filter(|card| card["name"] == "Burn")
                .map(|card| card["id"].clone())
                .collect();
            assert_eq!(named, vec![json!(BURN)]);
            let referring: Vec<Value> = registered_catalog()
                .values()
                .map(js)
                .filter(|card| card["refs"].as_array().is_some_and(|refs| refs.iter().any(|id| id == BURN)))
                .collect();
            assert!(referring.is_empty());
        }

        mod base {
            use super::*;

            #[test]
            fn deals_2_to_a_unit_then_with_4_mana_left_draws_1() {
                let mut s = scenario(json!({
                    "p1": { "hand": [BURN, ANCHOR], "library": [A, B], "mana": 4 },
                    "p2": { "hand": [ANCHOR], "field": [MENACE] },
                }));
                let menace = s.card(MENACE).id.clone();

                s.play(BURN, json!({ "targets": [{ "pick": "instance", "instanceId": menace }] }));

                s.expect_stats(&menace, json!({ "health": 7 }));
                assert_eq!(def_ids(&s.hand(PlayerId::P1)), vec![ANCHOR, A]);
                s.expect_events(json!(["damage", "drawn"]));
            }

            #[test]
            fn deals_2_to_a_hero_either_side() {
                let mut s = scenario(json!({
                    "p1": { "hand": [BURN, BURN, ANCHOR], "library": [A, B] },
                    "p2": { "hand": [ANCHOR] },
                }));
                let (first, second) = {
                    let hand = s.hand(PlayerId::P1);
                    match (hand.first(), hand.get(1)) {
                        (Some(first), Some(second)) => (first.id.clone(), second.id.clone()),
                        _ => panic!("two Burns"),
                    }
                };

                s.play(&first, json!({ "targets": pick::hero("p2") }));
                s.play(&second, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));

                s.expect_health(PlayerId::P2, 28);
                s.expect_health(PlayerId::P1, 28);
            }

            #[test]
            fn with_3_mana_left_it_draws_nothing() {
                let mut s = scenario(json!({
                    "p1": { "hand": [BURN, ANCHOR], "library": [A], "mana": 3 },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(BURN, json!({ "targets": pick::hero("p2") }));

                s.expect_health(PlayerId::P2, 28);
                assert_eq!(def_ids(&s.hand(PlayerId::P1)), vec![ANCHOR]);
            }

            #[test]
            fn mana_left_is_after_paying_a_burn_made_to_cost_1_leaves_3_of_4_and_draws_nothing() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": BURN, "costMod": 1 }, ANCHOR], "library": [A], "mana": 4 },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(BURN, json!({ "targets": pick::hero("p2") }));

                s.expect_mana(PlayerId::P1, 3);
                assert_eq!(def_ids(&s.hand(PlayerId::P1)), vec![ANCHOR]);
            }

            #[test]
            fn s2_3_temporary_mana_above_max_counts_as_mana_left() {
                let mut s = scenario(json!({
                    "turn": 3,
                    "p1": { "hand": [BURN, ANCHOR], "library": [A], "mana": 5 },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(BURN, json!({ "targets": pick::hero("p2") }));

                assert_eq!(def_ids(&s.hand(PlayerId::P1)), vec![ANCHOR, A]);
            }

            #[test]
            fn r386_an_upgrade_deals_3_a_degrade_of_the_threshold_to_5_stops_4_mana_drawing_an_upgrade_of_draw_draws_2() {
                let mut dmg = scenario(json!({ "p1": { "hand": [BURN, ANCHOR], "library": [A, B] }, "p2": { "hand": [ANCHOR] } }));
                step_param(dmg.card_mut(BURN), "damage", 1);
                dmg.play(BURN, json!({ "targets": pick::hero("p2") }));
                dmg.expect_health(PlayerId::P2, 27);

                let mut harder = scenario(json!({
                    "p1": { "hand": [BURN, ANCHOR], "library": [A, B], "mana": 4 },
                    "p2": { "hand": [ANCHOR] },
                }));
                step_param(harder.card_mut(BURN), "threshold", 1);
                harder.play(BURN, json!({ "targets": pick::hero("p2") }));
                assert_eq!(def_ids(&harder.hand(PlayerId::P1)), vec![ANCHOR]);

                let mut more = scenario(json!({ "p1": { "hand": [BURN, ANCHOR], "library": [A, B] }, "p2": { "hand": [ANCHOR] } }));
                step_param(more.card_mut(BURN), "draw", 1);
                more.play(BURN, json!({ "targets": pick::hero("p2") }));
                assert_eq!(def_ids(&more.hand(PlayerId::P1)), vec![ANCHOR, A, B]);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn deals_4_and_with_max_mana_4_draws_1_even_with_no_mana_left() {
                let mut s = scenario(json!({
                    "turn": 7,
                    "p1": { "hand": [card_spec(BURN, true), ANCHOR], "library": [A], "mana": 0 },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(BURN, json!({ "targets": pick::hero("p2") }));

                s.expect_health(PlayerId::P2, 26);
                assert_eq!(def_ids(&s.hand(PlayerId::P1)), vec![ANCHOR, A]);
            }

            #[test]
            fn s2_3_with_max_mana_3_it_draws_nothing_however_much_mana_is_left() {
                let mut s = scenario(json!({
                    "turn": 5,
                    "p1": { "hand": [card_spec(BURN, true), ANCHOR], "library": [A], "mana": 9 },
                    "p2": { "hand": [ANCHOR] },
                }));
                assert_eq!(s.view(PlayerId::P1).you.mana.max, 3);

                s.play(BURN, json!({ "targets": pick::hero("p2") }));

                s.expect_health(PlayerId::P2, 26);
                assert_eq!(def_ids(&s.hand(PlayerId::P1)), vec![ANCHOR]);
            }

            #[test]
            fn r386_a_degrade_of_the_threshold_to_5_stops_max_mana_4_drawing() {
                let mut s = scenario(json!({
                    "turn": 7,
                    "p1": { "hand": [card_spec(BURN, true), ANCHOR], "library": [A] },
                    "p2": { "hand": [ANCHOR] },
                }));
                assert_eq!(s.view(PlayerId::P1).you.mana.max, 4);
                step_param(s.card_mut(BURN), "threshold", 1);

                s.play(BURN, json!({ "targets": pick::hero("p2") }));

                assert_eq!(def_ids(&s.hand(PlayerId::P1)), vec![ANCHOR]);
            }
        }
    }
}
