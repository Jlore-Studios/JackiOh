//! S #102 Book of No-No Words (SPEC §8.10 row S 102; §2.4, R65, R766, R1748003, R1848003, R7867002, R767000).
//! The declared `cards` (R2657006), one `add_to_hand` of S #99 each in order, each with its `fixedX`, rolled
//! uniformly from `LEAST_X` to the declared `most` by the match rng as the Cry resolves, one roll a copy, repeats allowed
//! (R7867002): played for that X at exactly that price, which no modifier reaches (R65); a full hand burns the
//! rest; a Bounce keeps the X, a graveyard drops it. Kept for replays: `script_before_balance_v`, four copies
//! set at 1, 2, 3 and 4.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-102";

/// S #99 No-No Words.
const NO_NO_WORDS: &str = "stinkyscape-099";

/// R1748003: through Stinkyscape++ Balance Changes V, the four set Xs, in the order the copies are added.
const SET_XS: [i32; 4] = [1, 2, 3, 4];

/// R7867002: the copies added before #9280 (R2657006), and the least and most X each may roll.
const COPIES: i32 = 3;
const LEAST_X: i32 = 1;
const MOST_X: i32 = 4;

/// One `add_to_hand` of S #99 set at `x`.
fn copy_at(x: i32, radiant: bool) -> Effect {
    add_to_hand(json_as(json!({
        "defId": NO_NO_WORDS,
        "fixedX": x,
        "radiant": radiant,
    })))
}

fn book(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let most = param_or(&*ctx, "most", MOST_X);
            (0..param_or(&*ctx, "cards", COPIES))
                .flat_map(|_| {
                    let x = LEAST_X + ctx.sink.rng.int(most - LEAST_X + 1);
                    let told = ChanceRoll::range(x, 0, LEAST_X, most, |x| format!("X is {x}"));
                    [report_chance(told), copy_at(x, radiant)]
                })
                .collect()
        })),
        ..Script::default()
    }
}

fn book_before_balance_v(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| SET_XS.iter().map(|x| copy_at(*x, radiant)).collect())),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: book(false),
        radiant: book(true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: book_before_balance_v(false),
        radiant: book_before_balance_v(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BOOK: &str = "stinkyscape-102";
    const NONO: &str = "stinkyscape-099";
    const CORE_SYSTEM: &str = "stinkyscape-117"; // Core System: Bounce all permanents.
    /// A Unit every copy may destroy, whatever its X (less than 4X Attack).
    const SMALL: &str = "stand-in (1) 1/1";

    fn nonos(cards: &[CardInstance]) -> Vec<CardInstance> {
        cards.iter().filter(|card| card.def_id == NONO).cloned().collect()
    }

    fn set_xs(cards: &[CardInstance]) -> Vec<Option<i32>> {
        cards.iter().map(|card| card.fixed_x).collect()
    }

    fn book_board(radiant: bool, hand: Value) -> Scenario {
        crate::register_all();
        let mut held = vec![json!(card_spec(BOOK, radiant))];
        held.extend(hand.as_array().cloned().unwrap_or_default());
        scenario(json!({
            "p1": { "hand": held, "mana": 10 },
            "p2": { "hand": [FILLER], "field": [SMALL] },
        }))
    }

    /// R7867002: each X rolled lies in 1 to 4.
    fn rolled(cards: &[CardInstance]) -> Vec<i32> {
        let xs: Vec<i32> = set_xs(cards).into_iter().map(|x| x.expect("a set X")).collect();
        assert!(xs.iter().all(|x| (1..=4).contains(x)), "{xs:?}");
        xs
    }

    mod base {
        use super::*;

        #[test]
        fn r7867002_two_copies_each_set_at_random_from_1_to_4() {
            let mut s = book_board(false, json!([FILLER]));

            s.play(BOOK, json!({}));

            let made = nonos(&s.hand(P1));
            assert_eq!(rolled(&made).len(), 2);
            assert!(made.iter().all(|card| !card.radiant));
        }

        #[test]
        fn r7867002_every_x_comes_up_and_repeats_are_allowed() {
            let (mut seen, mut repeated) = (Vec::new(), false);
            for n in 0..24 {
                let mut s = scenario(json!({
                    "seed": format!("nono-{n}"),
                    "p1": { "hand": [BOOK, FILLER], "mana": 10 },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(BOOK, json!({}));
                let mut xs = rolled(&nonos(&s.hand(P1)));
                for x in &xs {
                    if !seen.contains(x) {
                        seen.push(*x);
                    }
                }
                let copies = xs.len();
                xs.sort();
                xs.dedup();
                repeated |= xs.len() < copies;
            }
            seen.sort();
            assert_eq!(seen, vec![1, 2, 3, 4]);
            assert!(repeated, "some Cry rolls one X twice");
        }

        #[test]
        fn r1848003_each_costs_its_x_and_a_discount_does_not_lower_it() {
            let mut s = book_board(false, json!([FILLER]));
            s.play(BOOK, json!({}));
            let turn = s.state().turn;
            s.state_mut().players[P1].mods.push(json_as(json!({
                "id": "m-s102",
                "expiry": { "until": "thisTurn", "turn": turn },
                "kind": "costDiscount",
                "amount": 2,
            })));

            for card in nonos(&s.hand(P1)) {
                assert_eq!(Some(cost_now(s.state(), &card)), card.fixed_x, "R65: no modifier reaches it");
            }
            let copy = nonos(&s.hand(P1))[0].clone();
            let x = copy.fixed_x.expect("a set X");
            let target = s.unit_at(P2, 1);
            let before = s.state().players[P1].mana.current;
            s.play(&copy, json!({ "targets": pick::instance(&target) }));
            assert_eq!(s.state().players[P1].mana.current, before - x);
        }

        #[test]
        fn a_hand_with_room_for_one_keeps_one() {
            let mut s = book_board(false, filler(HAND_CAP as usize - 1));

            s.play(BOOK, json!({}));

            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert_eq!(rolled(&nonos(&s.hand(P1))).len(), 1);
            // The second burned, and the graveyard takes its set X off (R766).
            let burned = nonos(&s.state().players[P1].graveyard);
            assert_eq!(set_xs(&burned), vec![None]);
        }

        #[test]
        fn r1848003_a_bounced_copy_keeps_its_x() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [BOOK, CORE_SYSTEM, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER] },
            }));
            s.play(BOOK, json!({}));
            let mut before = rolled(&nonos(&s.hand(P1)));
            before.sort();
            let copy = nonos(&s.hand(P1))[1].clone();
            let x = copy.fixed_x;
            // A Buff's Cloaked (R2727000) sets it with no Paranoia out, so it resolves as set and
            // needs a Unit to aim at (R3806000).
            s.card_mut(copy.id.as_str()).tuning = Some(Tuning {
                add_keywords: Some(vec![Keyword::Cloaked]),
                ..Tuning::default()
            });
            s.play(&copy, json!({ "zone": 2, "row": "backrow", "faceDown": "cloaked" }));
            // A set card takes a fresh id (R227).
            let set = s.backrow(P1, 2).expect("the set No-No Words");
            assert_eq!(set.fixed_x, x);

            s.play(CORE_SYSTEM, json!({}));

            let mut held = rolled(&nonos(&s.hand(P1)));
            held.sort();
            assert_eq!(held, before);
        }

        #[test]
        fn r767000_kept_before_balance_v_four_copies_set_at_1_2_3_4_in_order() {
            crate::under_kept(BOOK, super::super::script_before_balance_v(), || {
                let mut s = book_board(false, json!([FILLER]));
                s.play(BOOK, json!({}));
                assert_eq!(set_xs(&nonos(&s.hand(P1))), vec![Some(1), Some(2), Some(3), Some(4)]);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7867002_the_two_are_radiant_each_set_at_random_from_1_to_4() {
            let mut s = book_board(true, json!([FILLER]));

            s.play(BOOK, json!({}));

            let made = nonos(&s.hand(P1));
            assert_eq!(rolled(&made).len(), 2);
            assert!(made.iter().all(|card| card.radiant));
        }
    }
}
