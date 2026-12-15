//! SPEC §8.14 FvH #164 Plagiarized: Shadow Library, a frozen copy of IA #183 (R2195003, R4577000, FV4; §8.13,
//! R5235001, R5237013, R7239000).
//! A copy, not a re-export, so later IA patches do not move it. Rulings R4592000, R4592002.

use jackioh_engine::effects::{AddPlayCopiesArgs, add_play_copies};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-164";

const COPIES: i32 = 1;
const RADIANT_COPIES: i32 = 2;

fn shadow_library(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            vec![add_play_copies(AddPlayCopiesArgs {
                of: PlayerSpec::Enemy,
                last: None,
                last_turn: Some(true),
                copies: Some(param_or(&*ctx, "copies", if radiant { RADIANT_COPIES } else { COPIES })),
                cost_mod: None,
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: shadow_library(false),
        radiant: shadow_library(true),
    }
}

// IA #183's tests, on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL: &str = "core-016";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "mana": 10,
            },
            "p2": { "hand": [SPELL], "mana": 10 },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592000_adds_one_copy_of_card_played_last_turn_at_start_of_turn() {
            let mut s = board(false);
            s.play(SPELL, json!({}));
            s.end_turn(); // p1's turn starts -> trigger fires
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1);
            assert_eq!(hand[0].def_id, SPELL);
        }

        #[test]
        fn with_no_plays_last_turn_adds_nothing() {
            let mut s = board(false);
            s.end_turn();
            assert_eq!(s.hand(P1).len(), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592000_adds_two_copies_at_start_of_turn() {
            let mut s = board(true);
            s.play(SPELL, json!({}));
            s.end_turn();
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 2);
            assert_eq!(hand[0].def_id, SPELL);
            assert_eq!(hand[1].def_id, SPELL);
        }
    }

    #[test]
    fn r7239000_a_buffed_radiant_library_adds_three_copies() {
        let mut s = board(true);
        step_param(s.card_mut(ID), "copies", 1);
        s.play(SPELL, json!({}));
        s.end_turn();
        assert_eq!(s.hand(P1).len(), 3);
    }
}
