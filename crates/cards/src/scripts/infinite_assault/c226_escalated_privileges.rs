//! IA #226 Escalated Privileges (SPEC §8.13 row 226, R4577000, R7239000).
//! `give_from_hand`: `count` distinct random cards (R60) become the stealer's (R12), hidden per
//! zone (R97), the hand cap burning the overflow into the stealer's graveyard (§2.4); a short hand
//! takes what there is and draws no number for the rest (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-226";

const COUNT: i32 = 2;
/// R767000: the Radiant number before the catalog declared it (R7239000); a declared one is read instead.
const RADIANT_COUNT: i32 = 3;

fn privileges(count: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![give_from_hand(json_as(json!({
                "from": "enemy",
                "cards": "random",
                "count": param_or(&*ctx, "cards", count),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: privileges(COUNT), radiant: privileges(RADIANT_COUNT) }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn played(radiant: bool, seed: &str, p1_rest: Value, p2_hand: Value) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend(p1_rest.as_array().cloned().unwrap_or_default());
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": json!(hand), "library": crate::filler(10) },
            "p2": { "hand": p2_hand, "library": crate::filler(10) },
        }));
        s.play(ID, json!({}));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn two_random_cards_change_hands() {
            let s = played(
                false,
                "privileges-base",
                json!([STOCKPILE]),
                json!([STOCKPILE, STOCKPILE, STOCKPILE, STOCKPILE]),
            );
            assert_eq!(s.hand(P1).len(), 1 + 2, "played one, stole two");
            assert_eq!(s.hand(P2).len(), 4 - 2);
            assert!(s.hand(P1).iter().all(|card| card.controller == P1));
        }

        #[test]
        fn a_short_hand_gives_what_there_is() {
            let s = played(false, "privileges-short", json!([]), json!([STOCKPILE]));
            assert_eq!(s.hand(P1).len(), 1);
            assert!(s.hand(P2).is_empty());
        }

        #[test]
        fn a_full_hand_burns_the_overflow() {
            let mut hand = vec![];
            hand.extend((0..HAND_CAP - 1).map(|_| json!(STOCKPILE)));
            let s = played(
                false,
                "privileges-burn",
                json!(hand),
                json!([STOCKPILE, STOCKPILE, STOCKPILE]),
            );
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            // The cast Privileges rests there too: only the burned Stockpile counts.
            let burned = s.pile(P1, "graveyard").into_iter().filter(|card| card.def_id == STOCKPILE).count();
            assert_eq!(burned, 1, "the burned card");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn four_random_cards_change_hands() {
            let s = played(
                true,
                "privileges-radiant",
                json!([STOCKPILE]),
                json!([STOCKPILE, STOCKPILE, STOCKPILE, STOCKPILE, STOCKPILE]),
            );
            assert_eq!(s.hand(P1).len(), 1 + 4);
            assert_eq!(s.hand(P2).len(), 5 - 4);
        }
    }

    #[test]
    fn r7239000_a_buffed_steal_takes_three() {
        let mut s = scenario(json!({
            "seed": "privileges-buffed",
            "p1": { "hand": [{ "def": ID }], "library": crate::filler(10) },
            "p2": { "hand": [STOCKPILE, STOCKPILE, STOCKPILE, STOCKPILE], "library": crate::filler(10) },
        }));
        step_param(s.card_mut(ID), "cards", 1);
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 3);
        assert_eq!(s.hand(P2).len(), 1);
    }
}
