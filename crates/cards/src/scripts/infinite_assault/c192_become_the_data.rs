//! SPEC §8.13 IA #192 Become the Data (R4577000, R4592000, R4592002, R7239000).

use jackioh_engine::effects::{draw, swap_library};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-192";

const DRAW: i32 = 2;
/// R767000: the Radiant number before the catalog declared it (R7239000); a declared one is read instead.
const RADIANT_DRAW: i32 = 3;

fn become_the_data(radiant: bool) -> Script {
    let printed = if radiant { RADIANT_DRAW } else { DRAW };
    Script {
        cry: Some(hook(move |ctx| {
            vec![
                swap_library(),
                draw(json_as(json!({ "count": param_or(&*ctx, "draw", printed) }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: become_the_data(false),
        radiant: become_the_data(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CARD_P1: &str = "core-001";
    const CARD_P2: &str = "core-016";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant)],
                "library": [CARD_P1, CARD_P1, CARD_P1, CARD_P1],
                "mana": 10,
            },
            "p2": {
                "library": [CARD_P2, CARD_P2, CARD_P2, CARD_P2],
            },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592002_swaps_decks_and_draws_two_from_new_deck() {
            let mut s = board(false);
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 2);
            assert_eq!(hand[0].def_id, CARD_P2);
            assert_eq!(hand[1].def_id, CARD_P2);

            assert!(jackioh_engine::origin::started_in_opponents_deck(&hand[0]));

            assert_eq!(s.state().players[P2].library[0].def_id, CARD_P1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn swaps_decks_and_draws_three() {
            let mut s = board(true);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 3);
            assert_eq!(s.hand(P1)[0].def_id, CARD_P2);
        }
    }

    #[test]
    fn r7239000_a_buffed_become_the_data_draws_three() {
        let mut s = board(false);
        step_param(s.card_mut(ID), "draw", 1);
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 3);
    }
}
