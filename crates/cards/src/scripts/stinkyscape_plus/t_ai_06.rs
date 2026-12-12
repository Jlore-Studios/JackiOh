//! SPEC §8.12 S+ #T-AI-6 Abacus Optimizer (R65, R78, R482, R1420, R1563001, R3535000, R3571002, R3571001,
//! R1421). R3571002: the first and last cards of its caster's hand as the Spell resolves (out of the hand by
//! then, R1563001) each take a `costMod`; a one-card hand's card takes it once (R78, R65: never below (0),
//! X-cost unaffected). Declares no numbers (R482).

use jackioh_engine::effects::set_cost_mod;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-ai-06";

const DISCOUNT: i32 = 1;

const RADIANT_DISCOUNT: i32 = 2;

fn ends_of_hand(ctx: &EffectContext<'_>) -> Vec<String> {
    let hand = zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand);
    let mut ends: Vec<String> = hand
        .first()
        .into_iter()
        .chain(hand.last())
        .map(|card| card.id.clone())
        .collect();
    ends.dedup();
    ends
}

fn face(discount: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            ends_of_hand(ctx)
                .into_iter()
                .map(|instance_id| {
                    set_cost_mod(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                        "amount": -discount,
                        "inHandOnly": true,
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(DISCOUNT),
        radiant: face(RADIANT_DISCOUNT),
    }
}

#[cfg(test)]
mod tests {
    use super::{DISCOUNT, ID, RADIANT_DISCOUNT};
    use jackioh_engine::mana::effective_cost;
    use crate::testing::*;

    const SMALL: &str = "stand-in (3) 1/1";
    const MIDDLE: &str = "stand-in (3) 2/2";
    const LARGE: &str = "stand-in (3) 3/3";

    fn discount(radiant: bool) -> i32 {
        if radiant { RADIANT_DISCOUNT } else { DISCOUNT }
    }

    fn cast(radiant: bool, rest: &[&str]) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(rest.iter().map(|id| json!(id)));
        let mut s = weapon_board("s-t-ai-06", json!({ "hand": hand, "mana": 10 }), json!({}));
        s.play(ID, json!({}));
        s
    }

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        effective_cost(s.state(), card, Default::default())
    }

    #[test]
    fn r3571002_the_leftmost_and_rightmost_cards_cost_less() {
        for radiant in [false, true] {
            let d = discount(radiant);
            let s = cast(radiant, &[SMALL, MIDDLE, LARGE]);
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 3, "radiant {radiant}");
            for (at, mod_) in [(0, -d), (1, 0), (2, -d)] {
                assert_eq!(hand[at].cost_mod, mod_, "radiant {radiant}: card {at}");
                assert_eq!(cost_of(&s, &hand[at]), 3 + mod_, "radiant {radiant}: card {at}");
            }
        }
    }

    /// R3571002: "your hand" is its caster's; p2's ends keep their cost, on both faces.
    #[test]
    fn r3571002_p2_s_hand_is_untouched() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s-t-ai-06-p2",
                json!({ "hand": [{ "def": ID, "radiant": radiant }, SMALL, MIDDLE, LARGE], "mana": 10 }),
                json!({ "hand": [SMALL, MIDDLE, LARGE] }),
            );
            let theirs: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
            s.play(ID, json!({}));
            let hand = s.hand(P2);
            let now: Vec<String> = hand.iter().map(|card| card.id.clone()).collect();
            assert_eq!(now, theirs, "radiant {radiant}");
            for (at, card) in hand.iter().enumerate() {
                assert_eq!(card.cost_mod, 0, "radiant {radiant}: p2's card {at}");
                assert_eq!(cost_of(&s, card), 3, "radiant {radiant}: p2's card {at}");
            }
            let mine = s.hand(P1);
            assert_eq!(mine[0].cost_mod, -discount(radiant), "radiant {radiant}: p1's leftmost takes it");
        }
    }

    #[test]
    fn r3571002_a_one_card_hand_takes_it_once() {
        for radiant in [false, true] {
            let s = cast(radiant, &[LARGE]);
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1, "radiant {radiant}");
            assert_eq!(
                hand[0].cost_mod,
                -discount(radiant),
                "radiant {radiant}: once, not twice"
            );
        }
    }

    #[test]
    fn r3571002_an_empty_hand_takes_nothing() {
        for radiant in [false, true] {
            let s = cast(radiant, &[]);
            assert!(s.hand(P1).is_empty(), "radiant {radiant}");
            assert!(
                !s.last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::CostChanged { .. })),
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn r3571002_never_below_zero() {
        for radiant in [false, true] {
            let s = cast(radiant, &["stand-in (0) Spell", MIDDLE]);
            let hand = s.hand(P1);
            assert_eq!(hand[0].cost_mod, -discount(radiant), "radiant {radiant}");
            assert_eq!(
                cost_of(&s, &hand[0]),
                0,
                "radiant {radiant}: a (0) card stays (0)"
            );
        }
    }
}
