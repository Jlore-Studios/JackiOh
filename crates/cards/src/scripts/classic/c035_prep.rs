//! C #35 Prep (SPEC §8.6 row 35; R1175000, R386).
//! Core #35 Lunar Eclipse's player modifier: `onlyType: "Spell"` (a Unit, Field Spell or Trap play
//! neither pays less nor spends it), `oncePerTurn` (§10.5 step 2 removes it on the first Spell it
//! priced), `{ until: "thisTurn" }` (§2.2's cleanup takes it unused); R65 floors the price at (0). A
//! cast pays nothing and leaves the discount for the next Spell played (R70). The Embiggened version
//! (§6.3 Embiggen, R81: `instance.embiggened`) then draws a Spell (not a Field Spell) by §6.3's
//! `drawFromLibrary`, so it is a draw (R55's counter, the hand cap, cast on draw): the base face one
//! uniform match-rng pick (R60) until issue #8341 (Stinkyscape++ Balance Changes VI), since it the highest
//! current cost one as the Radiant face's, as #30 Archivist does (R24). `script_before_balance_vi`,
//! `script_v0_5_9f` and `script_v0_5_2` keep the old faces for replays (R767000).

use jackioh_engine::effects::{add_player_modifier, draw_from_library};
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-035";

fn discount(ctx: &EffectContext<'_>) -> Effect {
    add_player_modifier(json_as(json!({
        "player": "self",
        "mod": {
            "kind": "costDiscount",
            "amount": param(ctx, "discount"),
            "onlyType": "Spell",
            "oncePerTurn": true,
            "expiry": { "until": "thisTurn", "turn": ctx.state.turn },
        },
    })))
}

/// R24: highest current cost (R65), ties to the card nearest the top.
fn highest_spell(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let mut best: Option<CardInstance> = None;
    let mut best_cost = 0;
    for card in zone_cards(ctx.state, ctx.controller, OffFieldZone::Library) {
        if card_type_of(ctx.state, &card) != CardType::Spell {
            continue;
        }
        let cost = effective_cost(ctx.state, &card, Default::default());
        // Strict and top down: a tie keeps the card nearer the top.
        if best.is_none() || cost > best_cost {
            best = Some(card.clone());
            best_cost = cost;
        }
    }
    best
}

/// R60: one uniform match-rng pick; a lone Spell takes no draw (R129).
fn random_spell(ctx: &mut EffectContext<'_>) -> Option<CardInstance> {
    let spells: Vec<CardInstance> = zone_cards(ctx.state, ctx.controller, OffFieldZone::Library)
        .into_iter()
        .filter(|card| card_type_of(ctx.state, card) == CardType::Spell)
        .collect();
    if spells.len() <= 1 {
        return spells.into_iter().next();
    }
    ctx.rng.pick(&spells).cloned()
}

#[derive(Clone, Copy)]
enum Draws {
    Nothing,
    Highest,
    Random,
}

fn prep(draws: Draws) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![discount(ctx)];
            if !ctx.embiggened {
                return effects;
            }
            let card = match draws {
                Draws::Nothing => None,
                Draws::Highest => highest_spell(ctx),
                Draws::Random => random_spell(ctx),
            };
            if let Some(card) = card {
                effects.push(draw_from_library(json_as(json!({ "instanceId": card.id }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The Radiant face's 4 is its declared `discount`, read by `param` (R386).
    CardScripts {
        base: prep(Draws::Highest),
        radiant: prep(Draws::Highest),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, the base face drawing a random Spell.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: prep(Draws::Random),
        radiant: prep(Draws::Highest),
    }
}

/// R767000: v0.5.9f's replays, both faces drawing the highest cost Spell.
pub fn script_v0_5_9f() -> CardScripts {
    let base = prep(Draws::Highest);
    CardScripts { radiant: base.clone(), base }
}

/// R767000: v0.5.2's replays: one price, no draw.
pub fn script_v0_5_2() -> CardScripts {
    let base = prep(Draws::Nothing);
    CardScripts { radiant: base.clone(), base }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const PREP: &str = "classic-035";
    const ARMOR: &str = "core-073";
    const VIRUS: &str = "core-090-1";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a free play that keeps a turn open

    fn spells_paid(s: &Scenario) -> Vec<Value> {
        s.events()
            .iter()
            .map(js)
            .filter(|event| event["type"] == "cardPlayed")
            .map(|event| json!({ "defId": event["defId"], "costPaid": event["costPaid"] }))
            .collect()
    }

    fn paid_for(s: &Scenario, def_id: &str) -> Vec<i64> {
        spells_paid(s)
            .iter()
            .filter(|play| play["defId"] == def_id)
            .map(|play| play["costPaid"].as_i64().expect("a cardPlayed event's costPaid"))
            .collect()
    }

    mod c_35_prep {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r65_the_next_spell_costs_2_less_floored_at_0_a_1_spell_is_free_and_gives_no_mana_back() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, STOCKPILE, ANCHOR], "library": [MENACE, MENACE] },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(PREP, json!({}));
                s.play(STOCKPILE, json!({}));

                assert_eq!(paid_for(&s, STOCKPILE), vec![0]);
                s.expect_mana(PlayerId::P1, 4);
            }

            #[test]
            fn the_next_spell_is_the_next_one_whatever_it_costs_a_0_spell_played_next_consumes_it_and_the_spell_after_pays_in_full() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, ANCHOR, STOCKPILE, FLOOD], "library": [MENACE, MENACE] },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(PREP, json!({}));
                s.play(ANCHOR, json!({}));
                s.play(STOCKPILE, json!({}));

                assert_eq!(paid_for(&s, ANCHOR), vec![0]);
                assert_eq!(paid_for(&s, STOCKPILE), vec![1]);
                s.expect_mana(PlayerId::P1, 3);
            }

            #[test]
            fn only_the_next_spell_the_first_spell_consumes_it_and_the_second_pays_in_full() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, STOCKPILE, STOCKPILE, ANCHOR], "library": [MENACE, MENACE, MENACE, MENACE] },
                    "p2": { "hand": [ANCHOR] },
                }));
                let (first, second) = {
                    let hand = s.hand(PlayerId::P1);
                    match (hand.get(1), hand.get(2)) {
                        (Some(first), Some(second)) => (first.id.clone(), second.id.clone()),
                        _ => panic!("two Stockpiles in hand"),
                    }
                };

                s.play(PREP, json!({}));
                s.play(&first, json!({}));
                s.play(&second, json!({}));

                assert_eq!(paid_for(&s, STOCKPILE), vec![0, 1]);
                s.expect_mana(PlayerId::P1, 3);
            }

            #[test]
            fn a_unit_play_pays_in_full_and_does_not_consume_it() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, VANILLA, STOCKPILE, ANCHOR], "library": [MENACE, MENACE] },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(PREP, json!({}));
                s.play(VANILLA, json!({}));
                s.play(STOCKPILE, json!({}));

                assert_eq!(paid_for(&s, VANILLA), vec![1]);
                assert_eq!(paid_for(&s, STOCKPILE), vec![0]);
                s.expect_mana(PlayerId::P1, 3);
            }

            #[test]
            fn a_trap_play_pays_in_full_and_does_not_consume_it() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, SHEEPISH, STOCKPILE, ANCHOR], "library": [MENACE, MENACE] },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(PREP, json!({}));
                s.play(SHEEPISH, json!({}));
                s.play(STOCKPILE, json!({}));

                assert_eq!(paid_for(&s, SHEEPISH), vec![1]);
                assert_eq!(paid_for(&s, STOCKPILE), vec![0]);
            }

            #[test]
            fn r70_a_field_spell_play_does_not_consume_it_nor_does_the_spell_its_draw_casts_the_next_spell_played_is_still_cheaper() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, ARMOR, STOCKPILE, ANCHOR], "library": [VIRUS, MENACE, MENACE, MENACE] },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(PREP, json!({}));
                s.play(ARMOR, json!({}));

                assert_eq!(paid_for(&s, ARMOR), vec![2]);
                // The Armor's Cry drew the Super-Virus, cast for free (R70).
                assert_eq!(paid_for(&s, VIRUS), vec![0]);
                s.expect_health(PlayerId::P1, 29);

                s.play(STOCKPILE, json!({}));

                assert_eq!(paid_for(&s, STOCKPILE), vec![0]);
                s.expect_mana(PlayerId::P1, 2);
            }

            #[test]
            fn s2_2_it_expires_at_cleanup_a_spell_on_your_next_turn_pays_in_full() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, STOCKPILE, ANCHOR], "library": [MENACE, MENACE, MENACE] },
                    "p2": { "hand": [ANCHOR], "library": [MENACE, MENACE] },
                }));

                s.play(PREP, json!({}));
                s.end_turn();
                s.end_turn();
                assert_eq!(s.state().active, PlayerId::P1);
                s.play(STOCKPILE, json!({}));

                assert_eq!(paid_for(&s, STOCKPILE), vec![1]);
            }

            #[test]
            fn r386_an_upgrade_makes_it_3_less_a_degrade_1_less_a_4_flood_costs_1_then_3() {
                let mut up = scenario(json!({ "p1": { "hand": [PREP, FLOOD, ANCHOR] }, "p2": { "hand": [ANCHOR] } }));
                step_param(up.card_mut(PREP), "discount", 1);
                up.play(PREP, json!({}));
                up.play(FLOOD, json!({}));
                assert_eq!(paid_for(&up, FLOOD), vec![1]);

                let mut down = scenario(json!({ "p1": { "hand": [PREP, FLOOD, ANCHOR] }, "p2": { "hand": [ANCHOR] } }));
                step_param(down.card_mut(PREP), "discount", -1);
                down.play(PREP, json!({}));
                down.play(FLOOD, json!({}));
                assert_eq!(paid_for(&down, FLOOD), vec![3]);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn the_next_spell_costs_4_less_a_4_flood_is_free() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(PREP, true), FLOOD, ANCHOR] },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(PREP, json!({}));
                s.play(FLOOD, json!({}));

                assert_eq!(paid_for(&s, FLOOD), vec![0]);
                s.expect_mana(PlayerId::P1, 4);
            }

            #[test]
            fn still_only_the_next_spell_and_still_not_a_unit() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [card_spec(PREP, true), VANILLA, FLOOD, STOCKPILE, ANCHOR],
                        "library": [MENACE, MENACE],
                        "mana": 10,
                    },
                    "p2": { "hand": [ANCHOR] },
                }));

                s.play(PREP, json!({}));
                s.play(VANILLA, json!({}));
                s.play(FLOOD, json!({}));
                s.play(STOCKPILE, json!({}));

                assert_eq!(paid_for(&s, VANILLA), vec![1]);
                assert_eq!(paid_for(&s, FLOOD), vec![0]);
                assert_eq!(paid_for(&s, STOCKPILE), vec![1]);
            }

            #[test]
            fn r386_a_degrade_on_the_radiant_face_steps_4_to_3_a_4_flood_costs_1() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(PREP, true), FLOOD, ANCHOR] },
                    "p2": { "hand": [ANCHOR] },
                }));
                step_param(s.card_mut(PREP), "discount", -1);

                s.play(PREP, json!({}));
                s.play(FLOOD, json!({}));

                assert_eq!(paid_for(&s, FLOOD), vec![1]);
            }
        }
    }

    /// The Embiggened version (R24).
    mod c_35_prep_embiggened {
        use super::*;

        fn drawn(s: &Scenario) -> Vec<String> {
            collect_events!(s.events(), GameEvent::Drawn { player: PlayerId::P1, instance_id, .. } => instance_id.clone())
        }

        #[test]
        fn r81_r24_embiggened_the_base_face_draws_the_highest_cost_spell_and_the_discount_still_applies() {
            let mut s = scenario(json!({
                "p1": { "hand": [PREP, ANCHOR], "library": [VANILLA, STOCKPILE, MENACE, FLOOD, ARMOR], "mana": 6 },
                "p2": { "hand": [ANCHOR] },
            }));
            let flood = s.card(FLOOD).id.clone();
            s.play(PREP, json!({ "embiggen": true }));
            assert_eq!(drawn(&s), vec![flood.clone()]);
            // The (4) Flood is the next Spell: (2) less.
            s.play(flood.as_str(), json!({}));
            assert_eq!(paid_for(&s, FLOOD), vec![2]);
        }

        #[test]
        fn r767000_r60_kept_before_balance_vi_the_base_face_draws_a_random_spell() {
            crate::register_all();
            crate::under_kept(PREP, crate::scripts::classic::c035_prep::script_before_balance_vi(), || {
            let mut seen: Vec<String> = Vec::new();
            for n in 0..24 {
                let mut s = scenario(json!({
                    "seed": format!("c035-random-{n}"),
                    "p1": { "hand": [PREP, ANCHOR], "library": [VANILLA, STOCKPILE, MENACE, FLOOD, ARMOR], "mana": 6 },
                    "p2": { "hand": [ANCHOR] },
                }));
                let spells = [s.card(STOCKPILE).id.clone(), s.card(FLOOD).id.clone()];
                s.play(PREP, json!({ "embiggen": true }));
                let got = drawn(&s);
                assert_eq!(got.len(), 1, "{n}");
                assert!(spells.contains(&got[0]), "{n}: a Spell, never a Unit or a Field Spell");
                let def = s.card(got[0].as_str()).def_id.clone();
                if def == FLOOD {
                    // The (4) Flood is the next Spell: (2) less.
                    s.play(got[0].as_str(), json!({}));
                    assert_eq!(paid_for(&s, FLOOD), vec![2]);
                }
                seen.push(def);
            }
            assert!(seen.iter().any(|def| def == FLOOD) && seen.iter().any(|def| def == STOCKPILE));
            });
        }

        #[test]
        fn r81_r24_embiggened_the_radiant_face_draws_the_highest_cost_spell() {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(PREP, true), ANCHOR], "library": [VANILLA, STOCKPILE, MENACE, FLOOD, ARMOR], "mana": 6 },
                "p2": { "hand": [ANCHOR] },
            }));
            let flood = s.card(FLOOD).id.clone();
            s.play(PREP, json!({ "embiggen": true }));
            assert_eq!(drawn(&s), vec![flood]);
        }

        #[test]
        fn r24_a_tie_goes_to_the_spell_nearest_the_top() {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(PREP, true), ANCHOR], "library": [STOCKPILE, FLOOD, FLOOD], "mana": 6 },
                "p2": { "hand": [ANCHOR] },
            }));
            let top = s.pile(PlayerId::P1, "library")[1].id.clone();
            s.play(PREP, json!({ "embiggen": true }));
            assert_eq!(drawn(&s), vec![top]);
        }

        #[test]
        fn a_deck_with_no_spell_draws_nothing_and_the_plain_version_never_draws() {
            let mut s = scenario(json!({
                "p1": { "hand": [PREP, ANCHOR], "library": [VANILLA, MENACE, ARMOR], "mana": 6 },
                "p2": { "hand": [ANCHOR] },
            }));
            s.play(PREP, json!({ "embiggen": true }));
            assert!(drawn(&s).is_empty());

            let mut plain = scenario(json!({
                "p1": { "hand": [PREP, ANCHOR], "library": [FLOOD, STOCKPILE], "mana": 6 },
                "p2": { "hand": [ANCHOR] },
            }));
            plain.play(PREP, json!({}));
            assert!(drawn(&plain).is_empty());
        }

        #[test]
        fn r81_radiant_embiggened_it_draws_the_spell_which_costs_4_less() {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(PREP, true), ANCHOR], "library": [STOCKPILE, FLOOD], "mana": 6 },
                "p2": { "hand": [ANCHOR] },
            }));
            let flood = s.card(FLOOD).id.clone();
            s.play(PREP, json!({ "embiggen": true }));
            assert_eq!(drawn(&s), vec![flood.clone()]);
            s.play(flood.as_str(), json!({}));
            assert_eq!(paid_for(&s, FLOOD), vec![0]);
        }

        /// R767000.
        #[test]
        fn r767000_a_game_on_v0_5_9f_draws_the_highest_cost_spell_on_the_base_face() {
            crate::under_kept(PREP, crate::scripts::classic::c035_prep::script_v0_5_9f(), || {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, ANCHOR], "library": [VANILLA, STOCKPILE, MENACE, FLOOD, ARMOR], "mana": 6 },
                    "p2": { "hand": [ANCHOR] },
                }));
                let flood = s.card(FLOOD).id.clone();
                s.play(PREP, json!({ "embiggen": true }));
                assert_eq!(drawn(&s), vec![flood]);
            });
        }

        /// R767000.
        #[test]
        fn r767000_a_game_on_v0_5_2_draws_nothing() {
            crate::under_kept(PREP, crate::scripts::classic::c035_prep::script_v0_5_2(), || {
                let mut s = scenario(json!({
                    "p1": { "hand": [PREP, ANCHOR], "library": [STOCKPILE, FLOOD], "mana": 6 },
                    "p2": { "hand": [ANCHOR] },
                }));
                s.play(PREP, json!({ "embiggen": true }));
                assert!(drawn(&s).is_empty());
            });
        }
    }
}
