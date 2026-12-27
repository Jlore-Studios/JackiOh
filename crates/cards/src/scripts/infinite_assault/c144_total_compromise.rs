//! SPEC §8.13 IA #144 Total Compromise (R4577000, R9456000).
//! Every enemy Unit under the cost cap, read as it resolves (R65), stolen in R68 order, one with no
//! room destroyed (R15, R4205000); then #123 Cost Injection's price rule (R4590004). The caps are
//! fixed prices (`tests/cross/params.rs`, R1748003); text reworded to "(N) Cost or less" (R432, IA11
//! rule 7).
//! R48, R4590005: the price rule it gives the opponent for their next turn, as #123's, reads costs as the Spell resolves.

use jackioh_engine::effects::{add_cost_rule, steal};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-144";

/// By each Unit's cost as this resolves (R9456000: R396's, never the price paid).
pub(crate) const CAP: i32 = 2;
pub(crate) const RADIANT_CAP: i32 = 3;

const HIKE: i32 = 1;

pub(crate) fn compromise(cap: i32, cost: CostReader) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let cap = param_or(&*ctx, "costLimit", cap);
            let scope: BoardScope = json_as(json!({ "side": "enemy" }));
            // R4590005: costs read as this resolves (R65), stealing in the scope's walk (R68).
            let victims: Vec<CardInstance> =
                cards_in_scope_aimed(&*ctx, &scope, TargetAim::Harm)
                    .into_iter()
                    .filter(|card| cost(&*ctx.state, card) <= cap)
                    .collect();
            let mut effects: Vec<Effect> = victims
                .into_iter()
                .map(|victim| {
                    steal(json_as(json!({
                        "instanceId": victim.id,
                    })))
                })
                .collect();
            effects.push(add_cost_rule(json_as(json!({
                "player": "enemy",
                "rule": { "amount": param_or(&*ctx, "surcharge", HIKE) },
                "lasts": "theirNextTurn",
            }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: compromise(CAP, cost_now),
        radiant: compromise(RADIANT_CAP, cost_now),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CHEAP: &str = "stand-in (2) 3/3 R6/6";
    const PRICEY: &str = "stand-in (3) 6/6 R12/12";

    fn board(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10, "library": crate::filler(3) },
            "p2": { "hand": [FILLER], "field": [CHEAP, PRICEY], "library": crate::filler(3) },
        }))
    }

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        jackioh_engine::mana::effective_cost(s.state(), card, Default::default())
    }

    mod base {
        use super::*;

        #[test]
        fn r4590004_r4590005_steals_every_2_cost_or_less_enemy_unit_and_hikes_next_turn() {
            let mut s = board(false, "total-compromise");
            s.play(ID, json!({}));
            let cheap = s.unit_at(P1, 1);
            assert_eq!(cheap.def_id, CHEAP, "stolen into its lane");
            assert_eq!(cheap.controller, P1);
            let pricey = s.unit_at(P2, 2);
            assert_eq!(pricey.def_id, PRICEY, "too dear to steal");
            s.end_turn();
            let filler = s.card(FILLER).clone();
            assert_eq!(cost_of(&s, &filler), 2 + 1, "the hike holds on their turn");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4590004_r4590005_steals_every_3_cost_or_less_enemy_unit_and_hikes_next_turn() {
            let mut s = board(true, "total-compromise-radiant");
            s.play(ID, json!({}));
            let units = jackioh_engine::zones::units_on_field_of(s.state(), P1);
            assert_eq!(units.len(), 2, "both Units stolen");
            assert!(units.iter().all(|unit| unit.controller == P1));
            s.end_turn();
            let filler = s.card(FILLER).clone();
            assert_eq!(cost_of(&s, &filler), 2 + 1, "the hike holds on their turn");
        }
    }

    #[test]
    fn r9456000_it_steals_an_embiggened_thorium_wall() {
        for radiant in [false, true] {
            let mut s = against_played(
                json!({ "hand": [card_spec(ID, radiant)] }),
                &[
                    (THORIUM_WALL, json!({ "embiggen": true, "zone": 1 })),
                    (BUFF_BILLY, json!({ "x": 4, "zone": 4 })),
                    (BUFF_BILLY, json!({ "x": 4, "zone": 5, "free": true })),
                ],
            );
            let wall = s.unit_at(P2, 1);
            assert_eq!(wall.embiggened, Some(true));
            s.play(ID, json!({}));
            assert_eq!(s.card(&wall).controller, P1, "radiant {radiant}");
            s.expect_in_zone(&wall, "field");
            for lane in [4, 5] {
                assert_eq!(s.unit_at(P2, lane).def_id, BUFF_BILLY, "radiant {radiant}: an X of 4 stays");
            }
        }
    }
}
