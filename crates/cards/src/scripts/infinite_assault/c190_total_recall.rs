//! SPEC §8.13 IA #190 Total Recall (R4577000, R4592000, R4592002).

use jackioh_engine::effects::{AddPlayCopiesArgs, add_play_copies};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-190";

fn total_recall(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let cost_mod = if radiant {
                Some(-param(&*ctx, "discount"))
            } else {
                None
            };
            vec![add_play_copies(AddPlayCopiesArgs {
                of: PlayerSpec::Enemy,
                last: Some(5),
                last_turn: None,
                copies: None,
                cost_mod,
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: total_recall(false),
        radiant: total_recall(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const FILLER: &str = "core-005";
    const SPELL: &str = "core-016";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 },
            "p2": { "hand": [SPELL, SPELL], "mana": 10 },
            "active": "p2",
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592000_adds_copies_of_last_plays() {
            let mut s = board(false);
            s.play(SPELL, json!({}));
            s.play(SPELL, json!({}));
            s.end_turn();
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 6, "health": 8 }));
            let hand = s.hand(P1);
            assert_eq!(hand.iter().filter(|c| c.def_id == SPELL).count(), 2);
            for copy in hand.iter().filter(|c| c.def_id == SPELL) {
                assert_eq!(copy.cost_mod, 0, "the discount is the Radiant face's alone");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592000_is_12_16_and_copies_carry_discount() {
            let mut s = board(true);
            s.play(SPELL, json!({}));
            s.end_turn();
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 12, "health": 16 }));
            let copy = s.hand(P1).into_iter().find(|c| c.def_id == SPELL).unwrap();
            assert_eq!(copy.cost_mod, -1);
        }
    }
}
