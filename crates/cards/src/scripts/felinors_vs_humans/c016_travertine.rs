//! SPEC §8.14 FvH #16 Travertine (R5235000, R1748000, R767000).
//! Embiggen is the play's `embiggen`, read as `ctx.embiggened` (the label R1175000, the price R5109000).
//! `add_to_hand` of #16.1 with `temporary_count` (R5238000); Embiggened, the k-th of `stacks` with Temporary
//! k, so one is discarded, and pays out, at each of the caster's next ends of turn (R2179001, R5256002). A
//! full hand burns the rest, and a burned Stack is no discard (R317). The Temporary counts and the (+3) are
//! printed (R1748003).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-016";

/// FvH #16.1 Travertine Stack.
const STACK: &str = "felinorsvshumans-016-1";
const NORMAL_TEMPORARY: i32 = 2;

fn add_stack(radiant: bool, count: i32) -> Effect {
    add_to_hand(json_as(json!({ "defId": STACK, "radiant": radiant, "temporaryCount": count })))
}

fn travertine(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            if ctx.embiggened {
                let stacks = param(&*ctx, "stacks");
                (1..=stacks).map(|count| add_stack(radiant, count)).collect()
            } else {
                vec![add_stack(radiant, param_or(&*ctx, "temporary", NORMAL_TEMPORARY))]
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: travertine(false),
        radiant: travertine(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, STACK};
    use crate::testing::*;

    /// FvH #16.2 Living Travertine.
    const GOLEM: &str = "felinorsvshumans-016-2";

    fn holding(seed: &str, radiant: bool) -> Scenario {
        weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant), FILLER] }),
            json!({ "hand": [FILLER] }),
        )
    }

    /// p1's Stacks, in hand order.
    fn stacks(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == STACK).collect()
    }

    /// Their Temporary counts, each on `radiant`.
    fn counts(s: &Scenario, radiant: bool) -> Vec<i32> {
        let held = stacks(s);
        for card in nonempty(held.clone(), "the Stacks added") {
            assert_eq!(card.radiant, radiant);
        }
        held.iter().map(|card| card.temporary.unwrap_or(0)).collect()
    }

    fn golems(s: &Scenario) -> usize {
        units_on_field_of(s.state(), P1).iter().filter(|unit| unit.def_id == GOLEM).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r5256002_r5238000_adds_one_stack_with_temporary_2() {
            let mut s = holding("fvh016-normal", false);
            s.play(ID, json!({}));
            assert_eq!(counts(&s, false), vec![2]);
        }

        #[test]
        fn r5256002_r5238000_embiggened_adds_6_stacks_with_temporary_1_to_6() {
            let mut s = holding("fvh016-embiggened", false);
            s.play(ID, json!({ "embiggen": true }));
            // Of p1's 4, Embiggened costs all (4) (issue #9131).
            s.expect_mana(P1, 1);
            assert_eq!(counts(&s, false), vec![1, 2, 3, 4, 5, 6]);
        }

        #[test]
        fn r5256002_r2179001_one_stack_is_discarded_and_pays_out_at_each_of_your_next_ends_of_turn() {
            let mut s = holding("fvh016-payout", false);
            s.play(ID, json!({ "embiggen": true }));
            s.end_turn();
            assert_eq!((stacks(&s).len(), golems(&s)), (5, 1));
            assert_eq!(s.state().players[P1].market_credits, Some(20));
            next_turn_of(&mut s, P1);
            s.end_turn();
            assert_eq!((stacks(&s).len(), golems(&s)), (4, 2));
            assert_eq!(s.state().players[P1].market_credits, Some(40));
        }

        #[test]
        fn r1748000_the_embiggened_count_moves_with_a_buff() {
            let mut s = holding("fvh016-buff", false);
            assert_eq!(crate::upgrade_number(&mut s, ID, "stacks"), 8);
            s.play(ID, json!({ "embiggen": true }));
            assert_eq!(counts(&s, false), vec![1, 2, 3, 4, 5, 6, 7, 8]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5238000_adds_one_radiant_stack_with_temporary_2() {
            let mut s = holding("fvh016-radiant", true);
            s.play(ID, json!({}));
            assert_eq!(counts(&s, true), vec![2]);
        }

        #[test]
        fn r2179001_one_radiant_stack_is_discarded_and_pays_out_at_each_of_your_next_ends_of_turn() {
            let mut s = holding("fvh016-radiant-payout", true);
            s.play(ID, json!({ "embiggen": true }));
            s.end_turn();
            assert_eq!((stacks(&s).len(), golems(&s)), (5, 1));
            assert_eq!(s.state().players[P1].market_credits, Some(40));
            let golem = must(
                units_on_field_of(s.state(), P1)
                    .into_iter()
                    .find(|unit| unit.def_id == GOLEM)
                    .cloned(),
                "the Living Travertine",
            );
            assert!(golem.radiant, "a Radiant Stack's Living Travertine");
            next_turn_of(&mut s, P1);
            s.end_turn();
            assert_eq!((stacks(&s).len(), golems(&s)), (4, 2));
            assert_eq!(s.state().players[P1].market_credits, Some(80));
        }

        #[test]
        fn r5238000_embiggened_adds_6_radiant_stacks_with_temporary_1_to_6() {
            let mut s = holding("fvh016-radiant-embiggened", true);
            s.play(ID, json!({ "embiggen": true }));
            assert_eq!(counts(&s, true), vec![1, 2, 3, 4, 5, 6]);
        }
    }
}
