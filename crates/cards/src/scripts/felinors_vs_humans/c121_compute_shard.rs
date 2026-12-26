//! SPEC §8.14 FvH #121 Plagiarized: Compute Shard (R2195003, R4577000, R68, R4593002, R5235001, R62).
//! A copy of IA #194 Compute Shard (§8.13) as of the set's founding (FV4), not a re-export. Its Start of
//! turn was an End of turn until #9280 (`script_before_9280`, R767000). The dearest hand card by `cost_now` takes a
//! lasting `costMod` of the declared `discount`; ties are drawn through the match rng, one candidate draws none.

use jackioh_engine::effects::set_cost_mod;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-121";

fn cuts_the_dearest() -> Hook {
    hook(|ctx| {
    let hand = zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand);
    let dearest = hand
        .iter()
        .map(|card| cost_now(ctx.state, card))
        .max()
        .unwrap_or(0);
    if dearest <= 0 {
        return vec![];
    }
    let tied: Vec<CardInstance> = hand
        .into_iter()
        .filter(|card| cost_now(ctx.state, card) == dearest)
        .collect();
    let picked = if tied.len() == 1 {
        tied[0].id.clone()
    } else {
        let Some(picked) = ctx.rng.pick(&tied).cloned() else {
            return vec![];
        };
        picked.id
    };
    let discount = param(&*ctx, "discount");
    vec![set_cost_mod(json_as(json!({
        "target": { "of": "instance", "instanceId": picked },
        "amount": -discount,
    })))]
    })
}

fn shard() -> Script {
    Script {
        start_of_turn: Some(cuts_the_dearest()),
        ..Script::default()
    }
}

fn shard_before_9280() -> Script {
    Script {
        // FV4: IA #194's Start of turn was this card's End of turn (R68).
        end_of_turn: Some(cuts_the_dearest()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's (2) is its declared `discount`.
    let radiant = shard();
    CardScripts {
        base: shard(),
        radiant,
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: shard_before_9280(),
        radiant: shard_before_9280(),
    }
}

// FvH #121 — SPEC §8.14 row 121; IA #194's tests (§8.13 row 194, R4593002), on this card.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const CHEAP: &str = "stand-in (2) 2/2";
    const DEAR: &str = "stand-in (4) 4/4";
    const DEAR_TWIN: &str = "stand-in (4) 4/5";
    const FREE: &str = "stand-in (0) 1/1";

    fn ended(radiant: bool, hand: Vec<Value>, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }],
                "hand": hand,
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": idle(),
        }));
        s.end_turn();
        s
    }

    /// `ended`, then p2's turn, so p1's next turn has started.
    fn started(radiant: bool, hand: Vec<Value>, seed: &str) -> Scenario {
        let mut s = ended(radiant, hand, seed);
        s.end_turn();
        assert_eq!(s.state().active, P1, "p1's turn has started");
        s
    }

    fn cost_of(s: &Scenario, def_id: &str) -> i32 {
        let card = s
            .hand(P1)
            .into_iter()
            .find(|held| held.def_id == def_id)
            .unwrap_or_else(|| panic!("no {def_id} in hand"));
        effective_cost(s.state(), &card, Default::default())
    }

    mod base {
        use super::*;

        #[test]
        fn r4593002_the_dearest_hand_card_costs_1_less_at_the_start_of_its_controllers_turn() {
            let s = started(false, vec![json!(CHEAP), json!(DEAR)], "shard-base");
            assert_eq!(cost_of(&s, DEAR), 3);
            assert_eq!(cost_of(&s, CHEAP), 2);
        }

        #[test]
        fn issue_9280_nothing_happens_at_the_end_of_its_controllers_turn() {
            let s = ended(false, vec![json!(CHEAP), json!(DEAR)], "shard-end");
            assert_eq!(cost_of(&s, DEAR), 4);
            assert_eq!(cost_of(&s, CHEAP), 2);
        }

        /// R767000: before issue #9280 it was the end of the turn, and nothing at its start.
        #[test]
        fn r767000_the_script_kept_from_before_9280_cuts_at_the_end_of_the_turn_alone() {
            crate::under_kept(ID, super::super::script_before_9280(), || {
                let mut s = ended(false, vec![json!(CHEAP), json!(DEAR)], "shard-start");
                assert_eq!(cost_of(&s, DEAR), 3);
                s.end_turn();
                assert_eq!(s.state().active, P1, "p1's turn has started");
                assert_eq!(cost_of(&s, DEAR), 3, "once, at the end of p1's turn");
                assert_eq!(cost_of(&s, CHEAP), 2);
            });
        }

        #[test]
        fn r4593002_a_tie_on_a_fixed_seed_discounts_exactly_one() {
            let s = started(false, vec![json!(DEAR), json!(DEAR_TWIN)], "shard-tie");
            let discounted = [cost_of(&s, DEAR), cost_of(&s, DEAR_TWIN)]
                .into_iter()
                .filter(|cost| *cost == 3)
                .count();
            assert_eq!(discounted, 1);
        }

        #[test]
        fn r4593002_at_0_nothing_happens() {
            let before = scenario(json!({
                "seed": "shard-free",
                "p1": {
                    "field": [{ "def": ID, "lane": 1 }],
                    "hand": [FREE],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": idle(),
            }));
            let cursor = before.state().rng_cursor;
            let mut s = before;
            s.end_turn();
            s.end_turn();
            assert_eq!(cost_of(&s, FREE), 0);
            assert_eq!(s.state().rng_cursor, cursor, "no draw was made");
            let mut empty = scenario(json!({
                "seed": "shard-empty",
                "p1": {
                    "field": [{ "def": ID, "lane": 1 }],
                    "hand": [],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": idle(),
            }));
            let cursor = empty.state().rng_cursor;
            empty.end_turn();
            empty.end_turn();
            assert_eq!(empty.state().rng_cursor, cursor, "no draw was made");
            // Only the turn's own draw arrived, undiscounted.
            assert_eq!(empty.hand(P1).len(), 1);
            assert!(
                empty.hand(P1).iter().all(|card| card.cost_mod == 0),
                "nothing is discounted"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593002_the_dearest_hand_card_costs_2_less_at_the_start_of_its_controllers_turn() {
            let s = started(true, vec![json!(CHEAP), json!(DEAR)], "shard-radiant");
            assert_eq!(cost_of(&s, DEAR), 2);
            assert_eq!(cost_of(&s, CHEAP), 2);
        }
    }
}
