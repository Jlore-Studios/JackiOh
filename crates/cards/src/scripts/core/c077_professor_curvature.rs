//! #77 Professor Curvature (SPEC §8.3, R48, R65, R363, R8566007, §2.2, §10.1, §8, R386, R169).
//! Its Cry leaves a price rule on its controller (E15, R455): the next (4)+ Cost card they play costs
//! ({discount}) less, the rule spent with that play whenever it comes (`lasts: used`, R8566007). The
//! threshold reads the flat price, after the other discounts (R363). Before #8566 it was a delayed player
//! modifier on every (4)+ card through its controller's next turn (R48), kept for replays.

use jackioh_engine::effects::{add_cost_rule, add_player_modifier};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-077";

/// R363: the least current cost the discount reaches, checked after every other modifier (R65).
const TARGET_COST: i32 = 4;

/// The faces differ only in the declared `discount` (R386): 1 and 2 on the Radiant face.
fn professor_curvature() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![add_cost_rule(json_as(json!({
                "rule": { "minCost": TARGET_COST, "amount": -param(&*ctx, "discount") },
                "lasts": "used",
            })))]
        })),
        ..Script::default()
    }
}

/// Before Vainglorious Balance Changes II (#8566): every (4)+ card through the controller's next turn (R48).
fn curvature_before_balance_vg_ii() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![add_player_modifier(json_as(json!({
                "player": "self",
                "mod": {
                    "kind": "costDiscount",
                    "amount": param(&*ctx, "discount"),
                    "minCurrentCost": TARGET_COST,
                    // R48: covers the controller's NEXT turn, so it survives the turn it was created on.
                    "expiry": { "until": "nextTurnOf", "player": ctx.controller, "fromTurn": ctx.state.turn },
                },
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = professor_curvature();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// Before Vainglorious Balance Changes II (#8566), kept for replays.
pub fn script_before_balance_vg_ii() -> CardScripts {
    let base = curvature_before_balance_vg_ii();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// #77: clauses read off `mana::effective_cost` (§10.8, R65), the number the play validator charges.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const CURVATURE: &str = "core-077";

    const COST_3: &str = "stand-in (3) Spell";
    const COST_4: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn"; // a Unit, so it has a lane to enter
    /// #17 Flood, a (4) Spell raised to (6) by a `costMod` of 2: no Core card prints (5) or (6), and GIGA
    /// Glowy Jelly Bean's Float discount would move under a cross-turn test.
    const COST_6: &str = "core-017";

    /// No printed cost-5 card in Core, so "Cost (4)+" above 4 is read at 6 (§8.3, R363).
    const PROBES: [&str; 3] = [COST_3, COST_4, COST_6];

    /// Both sides keep a card and a unit, so no turn auto-ends (R82).
    const LIBRARY: [&str; 4] = ["core-008", "core-008", "core-008", "core-008"];

    fn hand_cost(s: &Scenario, def_id: &str) -> i32 {
        let view = s.view(P1);
        let HandView::Cards(hand) = &view.you.hand else {
            panic!("§10.8: the viewer's own hand is a list of cards");
        };
        let Some(card) = hand.iter().find(|entry| entry.def_id == def_id) else {
            panic!("{def_id} is not in p1's hand");
        };
        card.cost
    }

    /// No `mods()` accessor: read off the state.
    fn discounts(s: &Scenario) -> Vec<PlayerModifier> {
        s.state()
            .players
            .p1
            .mods
            .iter()
            .filter(|modifier| matches!(modifier.kind, ModifierKind::CostDiscount { .. }))
            .cloned()
            .collect()
    }

    fn first_mod(s: &Scenario) -> Value {
        js(&s.state().players.p1.mods.first())
    }

    /// The script before #8566 (R48's next-turn discount), which the tests below this module's `current` hold.
    fn kept(run: impl FnOnce()) {
        crate::under_kept(super::ID, super::script_before_balance_vg_ii(), run);
    }

    fn board(radiant: bool) -> Scenario {
        crate::register_all();
        let hand: Vec<Value> = std::iter::once(json!({ "def": CURVATURE, "radiant": radiant }))
            .chain(PROBES.iter().map(|probe| match *probe {
                COST_6 => json!({ "def": COST_6, "costMod": 2 }),
                probe => json!(probe),
            }))
            .collect();
        scenario(json!({
            "p1": {
                "hand": hand,
                "library": LIBRARY,
            },
            "p2": { "hand": ["core-005"], "field": ["core-019"], "library": LIBRARY },
        }))
    }

    /// Two `end_turn()`s: the opponent takes a turn between, so this is p1's NEXT turn.
    fn to_my_next_turn(s: &mut Scenario) -> &mut Scenario {
        s.end_turn().end_turn()
    }

    fn labels(view: &PlayerView, mine: bool) -> Vec<String> {
        let side = if mine { &view.you } else { &view.opponent };
        side.modifiers.iter().map(|modifier| modifier.label.clone()).collect()
    }

    /// R8566007: the next (4)+ Cost card its controller plays costs (1) less (Radiant 2), this turn or later.
    mod current {
        use super::*;

        /// The mana p1 paid to play `card`.
        fn spent(s: &mut Scenario, card: &str) -> i32 {
            let before = s.state().players.p1.mana.current;
            s.play(card, json!({}));
            before - s.state().players.p1.mana.current
        }

        #[test]
        fn r8566007_its_cry_lowers_every_4_plus_card_in_hand_at_once_and_leaves_a_3_cost_card_alone() {
            for (radiant, discount) in [(false, 1), (true, 2)] {
                let mut s = board(radiant);
                s.play(CURVATURE, json!({}));
                assert_eq!(hand_cost(&s, COST_4), 4 - discount);
                assert_eq!(hand_cost(&s, COST_6), 6 - discount);
                assert_eq!(hand_cost(&s, COST_3), 3);
                assert!(discounts(&s).is_empty(), "R8566007: a price rule, not R48's next-turn discount");
            }
        }

        #[test]
        fn r8566007_the_first_4_plus_card_played_spends_it() {
            let mut s = board(false);
            s.state_mut().players.p1.mana.current = 10;
            s.play(CURVATURE, json!({}));
            assert_eq!(spent(&mut s, COST_4), 3);
            assert_eq!(hand_cost(&s, COST_6), 6, "spent: the next (4)+ card pays full price");
            assert!(s.view(P1).you.modifiers.is_empty());
        }

        #[test]
        fn r8566007_a_3_cost_play_does_not_spend_it() {
            let mut s = board(false);
            s.state_mut().players.p1.mana.current = 10;
            s.play(CURVATURE, json!({}));
            assert_eq!(spent(&mut s, COST_3), 3);
            assert_eq!(hand_cost(&s, COST_4), 3);
        }

        #[test]
        fn r8566007_it_waits_across_turns_until_a_4_plus_card_is_played() {
            let mut s = board(true);
            s.play(CURVATURE, json!({}));
            to_my_next_turn(&mut s);
            to_my_next_turn(&mut s);
            assert_eq!(hand_cost(&s, COST_4), 2);
        }

        #[test]
        fn r386_an_upgrade_makes_the_discount_2_and_a_radiant_degrade_1() {
            for (radiant, upgrade, discount) in [(false, true, 2), (true, false, 1)] {
                let mut s = board(radiant);
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, CURVATURE, "discount")
                } else {
                    crate::degrade_number(&mut s, CURVATURE, "discount")
                };
                assert_eq!(moved, discount);
                s.play(CURVATURE, json!({}));
                assert_eq!(hand_cost(&s, COST_4), 4 - discount);
            }
        }

        #[test]
        fn the_bodies_are_the_printed_4_5_and_8_10() {
            for (radiant, attack, health) in [(false, 4, 5), (true, 8, 10)] {
                let mut s = board(radiant);
                s.play(CURVATURE, json!({}));
                s.expect_stats(CURVATURE, json!({ "attack": attack, "maxHealth": health, "health": health }));
            }
        }
    }

    #[test]
    fn r386_an_upgrade_makes_the_discount_2_and_a_radiant_degrade_1_before_balance_vg_ii() {
        kept(|| {
            for (radiant, upgrade, discount) in [(false, true, 2), (true, false, 1)] {
                let mut s = board(radiant);
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, CURVATURE, "discount")
                } else {
                    crate::degrade_number(&mut s, CURVATURE, "discount")
                };
                assert_eq!(moved, discount);
                s.play(CURVATURE, json!({}));
                to_my_next_turn(&mut s);
                assert_eq!(hand_cost(&s, COST_4), 4 - discount);
            }
        });
    }

    mod professor_curvature_base {
        use super::*;

        #[test]
        fn r48_the_discount_does_nothing_on_the_turn_professor_curvature_was_played() {
            kept(|| {
                let mut s = board(false);

                s.play(CURVATURE, json!({}));

                assert_eq!(hand_cost(&s, COST_4), 4);
                assert_eq!(hand_cost(&s, COST_3), 3);
                assert_eq!(hand_cost(&s, COST_6), 6);
                // Installed all the same: R48 is `modifier_is_live`'s "not on `from_turn`".
                assert_eq!(discounts(&s).len(), 1);
                assert!(matches_object(
                    &first_mod(&s),
                    &json!({
                        "kind": "costDiscount",
                        "amount": 1,
                        "minCurrentCost": 4,
                        "expiry": { "until": "nextTurnOf", "player": "p1", "fromTurn": 9 },
                    })
                ));
            });
        }

        #[test]
        fn r363_r65_on_the_controllers_next_turn_a_cost_4_card_costs_3_a_cost_6_card_5_and_a_cost_3_card_is_untouched() {
            kept(|| {
                let mut s = board(false);
                s.play(CURVATURE, json!({}));

                to_my_next_turn(&mut s);

                assert_eq!(hand_cost(&s, COST_4), 3);
                assert_eq!(hand_cost(&s, COST_3), 3);
                assert_eq!(hand_cost(&s, COST_6), 5);
            });
        }

        #[test]
        fn r48_the_discount_is_really_charged_the_cost_4_card_is_paid_at_3() {
            kept(|| {
                let mut s = board(false);
                s.play(CURVATURE, json!({}));
                to_my_next_turn(&mut s);

                // Mana refreshed to MAX_MANA at turn start (§2.3).
                s.expect_mana(P1, 4);
                s.play(COST_4, json!({}));
                s.expect_mana(P1, 1);
            });
        }

        #[test]
        fn r48_the_discount_expires_at_that_turns_cleanup() {
            kept(|| {
                let mut s = board(false);
                s.play(CURVATURE, json!({}));
                to_my_next_turn(&mut s);
                assert_eq!(hand_cost(&s, COST_4), 3);

                s.end_turn();

                assert!(discounts(&s).is_empty());
                assert_eq!(hand_cost(&s, COST_4), 4);
            });
        }

        #[test]
        fn the_cry_fires_on_play_from_hand_and_the_body_is_the_printed_4_5_s8_3() {
            kept(|| {
                let mut s = board(false);

                s.play(CURVATURE, json!({}));

                s.expect_events(json!(["cardPlayed", "modifierChanged"]))
                    .expect_stats(CURVATURE, json!({ "attack": 4, "maxHealth": 5, "health": 5 }));
            });
        }
    }

    // R169, BUILD M5-T4: the player must see the discount, even on the turn it was played (R48 makes it
    // change no cost). The proof is the view, not the state.
    mod professor_curvature_visible_to_the_player_while_active_r169_s10_8 {
        use super::*;

        #[test]
        fn shows_a_badge_on_the_controllers_seat_the_moment_it_resolves_saying_it_waits_for_next_turn() {
            kept(|| {
                let mut s = board(false);

                s.play(CURVATURE, json!({}));

                let badges = s.view(P1).you.modifiers;
                assert_eq!(badges.len(), 1, "the discount is on the board and so is its badge");
                assert_eq!(
                    badges.first().map(|badge| badge.label.as_str()),
                    Some("(4)+ Cost cards cost (1) less (next turn)")
                );
                // §10.3: the badge is named by id, so the animation lands on it.
                assert_eq!(
                    badges.first().map(|badge| badge.id.clone()),
                    s.state().players.p1.mods.first().map(|modifier| modifier.id.clone())
                );
            });
        }

        #[test]
        fn the_badge_drops_its_hedge_on_the_turn_the_discount_bites_and_goes_at_that_turns_cleanup() {
            kept(|| {
                let mut s = board(false);
                s.play(CURVATURE, json!({}));

                to_my_next_turn(&mut s);

                assert_eq!(labels(&s.view(P1), true), ["(4)+ Cost cards cost (1) less"]);
                // R48: the cleanup that ends the discount ends the badge.
                s.end_turn();
                assert!(s.view(P1).you.modifiers.is_empty());
            });
        }

        #[test]
        fn the_opponent_sees_it_too_a_cry_resolved_face_up_is_public_s10_5_step_4() {
            kept(|| {
                let mut s = board(true);

                s.play(CURVATURE, json!({}));

                assert_eq!(labels(&s.view(P2), false), ["(4)+ Cost cards cost (2) less (next turn)"]);
            });
        }
    }

    mod professor_curvature_radiant {
        use super::*;

        #[test]
        fn r48_radiant_does_nothing_on_the_turn_it_was_played_either() {
            kept(|| {
                let mut s = board(true);

                s.play(CURVATURE, json!({}));

                assert_eq!(hand_cost(&s, COST_4), 4);
                assert!(matches_object(
                    &first_mod(&s),
                    &json!({ "kind": "costDiscount", "amount": 2, "minCurrentCost": 4 })
                ));
            });
        }

        #[test]
        fn r363_r65_radiant_takes_a_cost_4_card_to_2_and_a_cost_6_card_to_4_next_turn_cost_3_untouched() {
            kept(|| {
                let mut s = board(true);
                s.play(CURVATURE, json!({}));

                to_my_next_turn(&mut s);

                assert_eq!(hand_cost(&s, COST_4), 2);
                assert_eq!(hand_cost(&s, COST_3), 3);
                assert_eq!(hand_cost(&s, COST_6), 4);
                s.play(COST_4, json!({}));
                s.expect_mana(P1, 2);
            });
        }

        #[test]
        fn r48_radiant_expires_at_that_turns_cleanup_too() {
            kept(|| {
                let mut s = board(true);
                s.play(CURVATURE, json!({}));
                to_my_next_turn(&mut s);

                s.end_turn();

                assert!(discounts(&s).is_empty());
            });
        }

        #[test]
        fn the_radiant_body_is_the_printed_8_10_s8_3() {
            kept(|| {
                let mut s = board(true);

                s.play(CURVATURE, json!({}));

                s.expect_stats(CURVATURE, json!({ "attack": 8, "maxHealth": 10, "health": 10 }));
            });
        }
    }
}
