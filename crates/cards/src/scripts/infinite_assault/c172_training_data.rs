//! SPEC §8.13 IA #172 Training Data (R4577000, R4592000, R7239000).

use jackioh_engine::effects::{AddPlayCopiesArgs, add_play_copies};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-172";

const LAST: i32 = 2;
/// R767000: the Radiant number before the catalog declared it (R7239000); a declared one is read instead.
const RADIANT_LAST: i32 = 3;

fn training_data(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![add_play_copies(AddPlayCopiesArgs {
                of: PlayerSpec::Enemy,
                last: Some(param_or(&*ctx, "last", if radiant { RADIANT_LAST } else { LAST })),
                last_turn: None,
                copies: None,
                cost_mod: None,
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: training_data(false),
        radiant: training_data(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL1: &str = "core-016";
    const SPELL2: &str = "core-088";
    const SPELL3: &str = "core-014"; // Jlockeed's Weapons: Shield Slam
    const FOURTH: &str = "stand-in (0) Spell";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
            // The Stockpile keeps p2's turn from ending between its plays.
            "p2": { "hand": [SPELL1, SPELL2, SPELL3, FOURTH, FILLER], "mana": 20, "library": crate::filler(3) },
            "active": "p2",
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592000_adds_copies_of_last_two_cards_opponent_played() {
            let mut s = board(false);
            s.play(SPELL1, json!({}));
            s.play(SPELL2, json!({}));
            s.end_turn();
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert!(hand.iter().any(|c| c.def_id == SPELL1));
            assert!(hand.iter().any(|c| c.def_id == SPELL2));
        }

        #[test]
        fn r4592000_of_three_plays_the_base_face_copies_only_the_last_two() {
            let mut s = board(false);
            s.play(SPELL1, json!({}));
            s.play(SPELL2, json!({}));
            s.play(SPELL3, json!({}));
            s.end_turn();
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert!(hand.iter().all(|c| c.def_id != SPELL1), "the third-last play is not copied");
            assert!(hand.iter().any(|c| c.def_id == SPELL2));
            assert!(hand.iter().any(|c| c.def_id == SPELL3));
        }

        #[test]
        fn with_fewer_plays_adds_available() {
            let mut s = board(false);
            s.play(SPELL1, json!({}));
            s.end_turn();
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(hand.iter().filter(|c| c.def_id == SPELL1).count(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592000_adds_copies_of_last_four_cards_opponent_played() {
            let mut s = board(true);
            s.play(FOURTH, json!({}));
            s.play(SPELL1, json!({}));
            s.play(SPELL2, json!({}));
            s.play(SPELL3, json!({}));
            s.end_turn();
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert!(hand.iter().any(|c| c.def_id == SPELL1));
            assert!(hand.iter().any(|c| c.def_id == SPELL2));
            assert!(hand.iter().any(|c| c.def_id == SPELL3));
            assert!(hand.iter().any(|c| c.def_id == FOURTH));
        }
    }

    #[test]
    fn r7239000_a_buffed_training_data_copies_the_last_three() {
        let mut s = board(false);
        step_param(s.card_mut(ID), "last", 1);
        s.play(SPELL1, json!({}));
        s.play(SPELL2, json!({}));
        s.play(SPELL3, json!({}));
        s.end_turn();
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        for spell in [SPELL1, SPELL2, SPELL3] {
            assert!(hand.iter().any(|c| c.def_id == spell), "{spell}");
        }
    }
}
