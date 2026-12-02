//! SPEC §8.14 FvH #18 Villa-D Moneybags (R5235000).
//! Cry (R1): `raise_mana_cap` of `cap` (R5237003), so max mana keeps growing a crystal a turn past 4, no mana
//! now; two Moneybags stack, and a handicapped seat's cap rises from its own. Then `add_random_from_catalog`
//! of `cards` non-token cards printed (5) or more, Radiant on the Radiant face; a full hand burns the rest
//! (R317). Both numbers are read at the Cry (R1748000). Since issue #5691 the Cry also costs its controller
//! the declared `mana` at their next refresh, Overload (3) on both faces (`next_turn_mana`, R4353021's shape,
//! R5691004); `script_before_5691` keeps the Cry without it (R767000).

use jackioh_engine::effects::{add_random_from_catalog, next_turn_mana, raise_mana_cap};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-018";

/// The pool's printed price floor (R1748003).
const MIN_COST: i32 = 5;

/// One face; `overload`: whether the Cry carries the Overload (R5691004).
fn face(radiant: bool, overload: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![
                raise_mana_cap(json_as(json!({ "amount": param(&*ctx, "cap") }))),
                add_random_from_catalog(json_as(json!({
                    "query": { "costRange": { "min": MIN_COST } },
                    "count": param(&*ctx, "cards"),
                    "radiant": radiant,
                }))),
            ];
            if overload {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: before issue #5691, the Cry without the Overload; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5691() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, MIN_COST, script_before_5691};
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::{next_turn_of, weapon_board};

    const FILLER: &str = "core-005"; // Stockpile: each side's spare card (§2.5).
    /// The Moneybags' own price (R5691005; (4) since R5482008 until issue #5691).
    const COST: i32 = 3;
    /// Its Overload, the declared `mana` (R5691004).
    const OVERLOAD: i32 = 3;

    /// p1 holds only the Moneybags, with `mana` current mana.
    fn moneybags(seed: &str, radiant: bool, mana: i32) -> Scenario {
        weapon_board(
            seed,
            json!({ "hand": [{ "def": ID, "radiant": radiant }], "mana": mana }),
            json!({ "hand": [FILLER] }),
        )
    }

    /// p1's max mana at the start of each of their next `turns` turns.
    fn maxes(s: &mut Scenario, turns: usize) -> Vec<i32> {
        (0..turns)
            .map(|_| {
                next_turn_of(s, P1);
                max_mana_of(s.state(), P1)
            })
            .collect()
    }

    /// p1's whole hand, each a non-token printed (5) or more, on `radiant`.
    fn expect_added(s: &Scenario, count: usize, radiant: bool) {
        let added = s.hand(P1);
        assert_eq!(added.len(), count);
        for card in nonempty(added, "the added cards") {
            let def = crate::card_def(&card.def_id);
            assert!(query_cost(&def) >= MIN_COST, "{} costs {}", def.id, query_cost(&def));
            assert!(!def.token, "{}", def.id);
            assert_eq!(card.radiant, radiant, "{}", def.id);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5237003_your_mana_cap_rises_by_2_for_the_rest_of_the_game_and_no_mana_now() {
            let mut s = moneybags("fvh018-cap", false, MAX_MANA);
            s.play(ID, json!({}));
            s.expect_mana(P1, MAX_MANA - COST);
            assert_eq!(s.state().players[P1].mana_cap_bonus, Some(2));
            assert_eq!(maxes(&mut s, 3), vec![MAX_MANA + 2; 3]);
            assert_eq!(max_mana_of(s.state(), P2), MAX_MANA, "the opponent's cap stays");
        }

        #[test]
        fn adds_2_random_non_token_cards_of_5_or_more() {
            let mut s = moneybags("fvh018-cards", false, MAX_MANA);
            s.play(ID, json!({}));
            expect_added(&s, 2, false);
        }

        #[test]
        fn r5237003_two_moneybags_stack() {
            let mut s = weapon_board(
                "fvh018-two",
                json!({ "hand": [ID, ID], "mana": 10 }),
                json!({ "hand": [FILLER] }),
            );
            s.play(ID, json!({}));
            s.play(ID, json!({}));
            assert_eq!(s.state().players[P1].mana_cap_bonus, Some(4));
        }

        #[test]
        fn r1748000_both_numbers_move_with_a_buff() {
            let mut s = moneybags("fvh018-buff", false, MAX_MANA);
            assert_eq!(crate::upgrade_number(&mut s, ID, "cap"), 3);
            assert_eq!(crate::upgrade_number(&mut s, ID, "cards"), 3);
            s.play(ID, json!({}));
            assert_eq!(s.state().players[P1].mana_cap_bonus, Some(3));
            expect_added(&s, 3, false);
        }
    }

    /// R5691004: both faces' Cry costs their controller 3 of next turn's mana, and the turn after is whole.
    #[test]
    fn r5691004_both_faces_cry_overloads_3() {
        for radiant in [false, true] {
            let mut s = moneybags("fvh018-overload", radiant, MAX_MANA);
            s.play(ID, json!({}));
            next_turn_of(&mut s, P1);
            let max = max_mana_of(s.state(), P1);
            s.expect_mana(P1, max - OVERLOAD);
            next_turn_of(&mut s, P1);
            let max = max_mana_of(s.state(), P1);
            s.expect_mana(P1, max);
        }
    }

    /// R767000, R5691004: the script kept before issue #5691 has no Overload.
    #[test]
    fn r5691004_the_script_kept_before_issue_5691_has_no_overload() {
        crate::under_kept(ID, script_before_5691(), || {
            let mut s = moneybags("fvh018-overload-kept", false, MAX_MANA);
            s.play(ID, json!({}));
            next_turn_of(&mut s, P1);
            let max = max_mana_of(s.state(), P1);
            s.expect_mana(P1, max);
        });
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5237003_the_cap_rises_by_4() {
            let mut s = moneybags("fvh018-radiant-cap", true, MAX_MANA);
            s.play(ID, json!({}));
            s.expect_mana(P1, MAX_MANA - COST);
            assert_eq!(s.state().players[P1].mana_cap_bonus, Some(4));
            // One crystal a turn past 4, up to 8.
            assert_eq!(maxes(&mut s, 4), vec![6, 7, 8, 8]);
        }

        #[test]
        fn adds_2_random_radiant_cards_of_5_or_more() {
            let mut s = moneybags("fvh018-radiant-cards", true, MAX_MANA);
            s.play(ID, json!({}));
            expect_added(&s, 2, true);
        }
    }
}
