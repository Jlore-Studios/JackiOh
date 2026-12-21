//! SPEC §8.14 FvH #3 KY's Pocket Galaxy (R5235000, R1748003).
//! `for_each_card` over the caster's hand and deck as it resolves, a `set_cost_override` on each, so a later
//! price change still moves it (R65) and an Embiggened price follows the normal one (R5109000); a card that
//! arrives later keeps its own. Radiant: then §6.3 Replenish (R364). Since issue #8566 it costs (2) and pays
//! Overload (`overload`, 1) as `next_turn_mana` (R5382004's shape); `script_before_balance_vg_ii` keeps it
//! without (R767000).

use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::effects::{ForEachCardArgs, for_each_card, refresh_mana, set_cost_override};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-003";

/// Half of `i32::MAX`: Replenish adds it to current mana before capping (R364), so the sum must not overflow.
const ALL_MANA: i32 = i32::MAX / 2;

/// As the Spell resolves, so the Spell itself is in neither.
fn hand_and_deck(ctx: &mut EffectContext<'_>) -> Vec<String> {
    [OffFieldZone::Hand, OffFieldZone::Library]
        .into_iter()
        .flat_map(|zone| zone_cards(&*ctx.state, ctx.controller, zone))
        .map(|card| card.id)
        .collect()
}

fn face(replenish: bool, overload: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let cost = param(&*ctx, "setCost");
            let mut effects = Vec::new();
            if overload && !ctx.self_.as_ref().is_some_and(overload_waived_on) {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") }))));
            }
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(hand_and_deck),
                each: Arc::new(move |instance_id: &str| {
                    set_cost_override(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                        "cost": cost,
                    })))
                }),
            }));
            if replenish {
                effects.push(refresh_mana(json_as(json!({ "amount": ALL_MANA }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: through issue #8566 it paid no Overload.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_balance_vg_ii};
    use crate::testing::*;

    const DEAR: &str = "stand-in (5) 5/5";
    const CHEAP: &str = "stand-in (0) Spell";
    const STACK: &str = "felinorsvshumans-016-1"; // Travertine Stack: played only at a lowered price
    const TRAVERTINE: &str = "felinorsvshumans-016"; // Travertine: an embiggen card
    const WHIMSY_AND_JOY: &str = "felinorsvshumans-009"; // Whimsy and Joy!: adds two cards later

    fn price(s: &Scenario, card: &CardInstance) -> i32 {
        effective_cost(s.state(), s.card(card), CostOptions::default())
    }

    /// p1: the Galaxy, DEAR and CHEAP in hand, DEAR and CHEAP in deck; p2: a DEAR in hand.
    fn galaxy(seed: &str, radiant: bool) -> Scenario {
        weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant), DEAR, CHEAP], "library": [DEAR, CHEAP] }),
            json!({ "hand": [DEAR] }),
        )
    }

    fn mine(s: &Scenario) -> Vec<CardInstance> {
        let mut cards = s.hand(P1);
        cards.extend(s.pile(P1, "library"));
        cards
    }

    /// R5109000: Travertine's Embiggened price follows its normal one, (2) plus the (+2).
    fn an_embiggened_price_follows(radiant: bool) {
        let mut s = weapon_board(
            "fvh003-embiggen",
            json!({ "hand": [card_spec(ID, radiant), TRAVERTINE], "mana": 10 }),
            json!({ "hand": [DEAR] }),
        );
        s.play(ID, json!({}));
        let travertine = s.card(TRAVERTINE).clone();
        assert_eq!(price(&s, &travertine), 2, "radiant {radiant}: the normal price");
        s.card_mut(&travertine).embiggened = Some(true);
        assert_eq!(
            price(&s, &travertine),
            2 + 2,
            "radiant {radiant}: the Embiggened price"
        );
    }

    /// Whimsy and Joy!, played after it, adds a Whimsy! and a Joy! that keep their printed (1).
    fn later_arrivals_keep_their_price(radiant: bool) {
        let mut s = weapon_board(
            "fvh003-later",
            json!({ "hand": [card_spec(ID, radiant), WHIMSY_AND_JOY], "mana": 10 }),
            json!({ "hand": [DEAR] }),
        );
        s.play(ID, json!({}));
        s.play(WHIMSY_AND_JOY, json!({}));
        let arrived: Vec<CardInstance> = s
            .hand(P1)
            .into_iter()
            .filter(|card| card.def_id != WHIMSY_AND_JOY)
            .collect();
        assert_eq!(arrived.len(), 2, "radiant {radiant}");
        for card in nonempty(arrived, "the cards added after the cast") {
            assert_eq!(card.cost_override, None, "radiant {radiant}: {}", card.def_id);
            assert_eq!(price(&s, &card), 1, "radiant {radiant}: {}", card.def_id);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5109000_an_embiggened_price_is_the_new_price_plus_the_premium() {
            an_embiggened_price_follows(false);
        }

        #[test]
        fn a_card_that_reaches_the_hand_later_keeps_its_price() {
            later_arrivals_keep_their_price(false);
        }

        #[test]
        fn every_card_in_your_hand_and_deck_now_costs_2() {
            let mut s = galaxy("fvh003-base", false);
            s.play(ID, json!({}));
            assert_eq!(mine(&s).len(), 4);
            for card in nonempty(mine(&s), "p1's hand and deck") {
                assert_eq!(card.cost_override, Some(2), "{}", card.def_id);
                assert_eq!(price(&s, &card), 2, "{}", card.def_id);
            }
            // No Replenish on the base face: 4 less the (2).
            s.expect_mana(P1, 2);
        }

        #[test]
        fn overload_1_on_both_faces() {
            for radiant in [false, true] {
                let mut s = galaxy("fvh003-overload", radiant);
                s.play(ID, json!({}));
                crate::next_turn_of(&mut s, P1);
                let p1 = &s.state().players.p1;
                assert_eq!(p1.mana.current, p1.mana.max - 1, "radiant {radiant}");
            }
        }

        #[test]
        fn r767000_kept_before_balance_vg_ii_it_paid_no_overload() {
            crate::under_kept(ID, script_before_balance_vg_ii(), || {
                let mut s = galaxy("fvh003-kept", false);
                s.play(ID, json!({}));
                crate::next_turn_of(&mut s, P1);
                let p1 = &s.state().players.p1;
                assert_eq!(p1.mana.current, p1.mana.max);
            });
        }

        #[test]
        fn the_opponents_cards_keep_their_prices() {
            let mut s = galaxy("fvh003-theirs", false);
            s.play(ID, json!({}));
            for card in nonempty(s.hand(P2), "p2's hand") {
                assert_eq!(card.cost_override, None);
                assert_eq!(price(&s, &card), 5);
            }
        }

        #[test]
        fn r65_a_cost_mod_still_moves_the_new_price() {
            let mut s = weapon_board(
                "fvh003-mod",
                json!({ "hand": [ID, { "def": DEAR, "costMod": -1 }] }),
                json!({ "hand": [DEAR] }),
            );
            s.play(ID, json!({}));
            let held = s.card(DEAR).clone();
            assert_eq!(held.cost_override, Some(2));
            assert_eq!(price(&s, &held), 1);
        }

        #[test]
        fn it_is_how_a_travertine_stack_is_played() {
            let mut s = weapon_board(
                "fvh003-stack",
                json!({ "hand": [ID, STACK], "mana": 10 }),
                json!({ "hand": [DEAR] }),
            );
            assert!(!s.can_play(STACK));
            s.play(ID, json!({}));
            let stack = s.card(STACK).clone();
            assert_eq!(price(&s, &stack), 2);
            assert!(s.can_play(STACK));
        }

        #[test]
        fn r1748003_set_cost_moves_with_a_buff_or_a_nerf() {
            let mut nerfed = galaxy("fvh003-nerf", false);
            assert_eq!(crate::degrade_number(&mut nerfed, ID, "setCost"), 3);
            nerfed.play(ID, json!({}));
            assert_eq!(nerfed.card(DEAR).cost_override, Some(3));

            let mut buffed = galaxy("fvh003-buff", false);
            assert_eq!(crate::upgrade_number(&mut buffed, ID, "setCost"), 1);
            buffed.play(ID, json!({}));
            assert_eq!(buffed.card(DEAR).cost_override, Some(1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5109000_an_embiggened_price_is_the_new_price_plus_the_premium() {
            an_embiggened_price_follows(true);
        }

        #[test]
        fn a_card_that_reaches_the_hand_later_keeps_its_price() {
            later_arrivals_keep_their_price(true);
        }

        #[test]
        fn r364_every_card_costs_2_and_your_mana_is_replenished() {
            let mut s = galaxy("fvh003-radiant", true);
            s.play(ID, json!({}));
            for card in nonempty(mine(&s), "p1's hand and deck") {
                assert_eq!(price(&s, &card), 2, "{}", card.def_id);
            }
            // The (2) paid, then Replenished.
            s.expect_mana(P1, MAX_MANA);
        }
    }
}
