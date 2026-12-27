//! SPEC §8.13 IA #190 Total Recall (R4577000, R4592000, R4592002).
//! R9023000: in hand, the plays it would copy, in order.

use jackioh_engine::effects::{AddPlayCopiesArgs, add_play_copies};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-190";

const LAST: i32 = 5;

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let last = usize::try_from(param_or(&ctx, "cards", LAST)).unwrap_or(0);
        let plays = last_plays(ctx.state, opponent_of(ctx.controller), last);
        vec![plays_preview(ctx.state, "your opponent played", &plays)]
    })
}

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
                last: Some(param_or(&*ctx, "cards", LAST).max(0)),
                last_turn: None,
                copies: None,
                cost_mod,
            })]
        })),
        preview: Some(preview()),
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
    use crate::testing::*;

    const SPELL: &str = "core-016";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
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

    #[test]
    fn r9023000_in_hand_it_names_in_order_the_plays_it_then_copies() {
        const PLAYS: [&str; 3] = [NETHER, MENACE, HINDER];
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(3) },
                "p2": { "hand": [NETHER, MENACE, HINDER, FILLER], "library": filler(3), "mana": 20 },
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), "your opponent played {—}");
            for play in PLAYS {
                s.play(play, json!({}));
            }
            s.end_turn();
            s.state_mut().players[P1].mana.current = 10;
            let taken = &PLAYS[PLAYS.len() - 3..];
            let names: Vec<String> = taken.iter().map(|id| card_def(id).name.clone()).collect();
            assert_eq!(braced_in_hand(&s, P1, ID), format!("your opponent played {{{}}}", names.join(", ")));
            s.play(ID, json!({}));
            let hand = def_ids(&s.hand(P1));
            assert_eq!(&hand[hand.len() - taken.len()..], taken, "radiant {radiant}");
        }
    }

    #[test]
    fn r9023000_a_tuned_number_moves_the_names_with_the_copies() {
        for radiant in [false, true] {
            let mut s = board(radiant);
            for _ in 0..4 {
                crate::tune_number(&mut s, ID, "cards", jackioh_engine::effects::TuneDirection::Degrade);
            }
            s.play(SPELL, json!({}));
            s.play(SPELL, json!({}));
            s.end_turn();
            let name = &card_def(SPELL).name;
            assert_eq!(braced_in_hand(&s, P1, ID), format!("your opponent played {{{name}}}"));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.hand(P1).iter().filter(|card| card.def_id == SPELL).count(), 1, "radiant {radiant}");
        }
    }
}
