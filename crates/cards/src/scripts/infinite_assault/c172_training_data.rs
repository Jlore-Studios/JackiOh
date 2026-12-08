//! SPEC §8.13 IA #172 Training Data (R4577000, R4592000).

use jackioh_engine::effects::{AddPlayCopiesArgs, add_play_copies};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-172";

fn training_data(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_play_copies(AddPlayCopiesArgs {
                of: PlayerSpec::Enemy,
                last: Some(if radiant { 3 } else { 2 }),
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
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const FILLER: &str = "core-005";
    const SPELL1: &str = "core-016"; // Hit Job
    const SPELL2: &str = "core-088"; // Twisting Nether
    const SPELL3: &str = "core-014"; // Jlockeed's Weapons: Shield Slam

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 },
            // The Stockpile keeps p2's turn from ending between its plays.
            "p2": { "hand": [SPELL1, SPELL2, SPELL3, FILLER], "mana": 20, "library": crate::filler(3) },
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
        fn r4592000_adds_copies_of_last_three_cards_opponent_played() {
            let mut s = board(true);
            s.play(SPELL1, json!({}));
            s.play(SPELL2, json!({}));
            s.play(SPELL3, json!({}));
            s.end_turn();
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert!(hand.iter().any(|c| c.def_id == SPELL1));
            assert!(hand.iter().any(|c| c.def_id == SPELL2));
            assert!(hand.iter().any(|c| c.def_id == SPELL3));
        }
    }
}
