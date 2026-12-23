//! SPEC §8.13 IA #177 Predictive Text (R4577000, R4592000, R7239000).

use jackioh_engine::effects::{ForEachCardArgs, draw, for_each_card};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-177";

const DRAW: i32 = 2;
/// R767000: the Radiant number before the catalog declared it (R7239000); a declared one is read instead.
const RADIANT_DRAW: i32 = 3;

fn predictive_text(radiant: bool) -> Script {
    let printed = if radiant { RADIANT_DRAW } else { DRAW };
    Script {
        cry: Some(hook(move |ctx| {
            vec![
                draw(json_as(json!({ "count": param_or(&*ctx, "draw", printed) }))),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|each: &mut EffectContext<'_>| {
                        let opp = opponent_of(each.controller);
                        let opp_hand = zone_count(each.state, opp, OffFieldZone::Hand);
                        let my_hand = zone_count(each.state, each.controller, OffFieldZone::Hand);
                        if opp_hand > my_hand {
                            vec!["one-more".to_string()]
                        } else {
                            vec![]
                        }
                    }),
                    each: Arc::new(|_id: &str| draw(json_as(json!({ "count": 1 })))),
                }),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: predictive_text(false),
        radiant: predictive_text(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool, opp_hand_count: usize) -> Scenario {
        let opp_hand: Vec<&str> = (0..opp_hand_count).map(|_| FILLER).collect();
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant)], "library": crate::filler(5), "mana": 10 },
            "p2": { "hand": opp_hand },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn draws_two_normally() {
            // Opponent holds 2; p1 draws 2 and has 2, not more: no extra draw.
            let mut s = board(false, 2);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 2);
        }

        #[test]
        fn draws_one_more_if_opponent_has_more_cards() {
            // Opponent holds 4; p1 draws 2 and has 2, fewer: one more, 3 in all.
            let mut s = board(false, 4);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn draws_three_normally() {
            let mut s = board(true, 3);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 3);
        }

        #[test]
        fn draws_one_more_if_opponent_has_more() {
            let mut s = board(true, 5);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 4);
        }
    }

    #[test]
    fn r7239000_a_buffed_predictive_text_draws_three() {
        let mut s = board(false, 3);
        step_param(s.card_mut(ID), "draw", 1);
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 3);
    }
}
