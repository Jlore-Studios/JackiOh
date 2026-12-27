//! SPEC §8.13 IA #131 Privilege Escalation (R4577000, R9456000).
//! A declared enemy Unit under the cost cap (#49 Snom Bunny's shape, §6.3 Steal, R15, R65), stolen as
//! picked. The caps are fixed prices (`tests/cross/params.rs`, R1748003); the text is reworded to
//! "(N) Cost or less" (R432, IA11 rule 7).

use jackioh_engine::effects::steal;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-131";

/// By the Unit's cost as it stands (R9456000: R396's, never the price paid).
pub(crate) const CAP: i32 = 2;
pub(crate) const RADIANT_CAP: i32 = 3;

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Harm),
        ..TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"], "check": "cost" }))
    }]
}

pub(crate) fn escalation(cap: i32, cost: CostReader) -> Script {
    Script {
        targets: targets(),
        target_checks: IndexMap::from([(
            "cost",
            target_check(move |a| a.candidate.is_some_and(|unit| cost(a.state, unit) <= param_or(&a, "stealCost", cap))),
        )]),
        cry: Some(hook(|_ctx| vec![steal(json_as(json!({ "target": { "of": "chosen" } })))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: escalation(CAP, cost_now),
        radiant: escalation(RADIANT_CAP, cost_now),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CHEAP: &str = "stand-in (2) 3/3 R6/6";
    const PRICEY: &str = "stand-in (3) 6/6 R12/12";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "privilege-escalation",
            "p1": { "hand": [card_spec(ID, radiant)], "mana": 10 },
            "p2": { "field": [CHEAP, PRICEY] },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r432_a_3_cost_unit_is_no_legal_pick_a_2_cost_unit_is_stolen() {
            let mut s = board(false);
            let cheap = s.unit_at(P2, 1).id.clone();
            let pricey = s.unit_at(P2, 2).id.clone();
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert_eq!(offered, vec![cheap.clone()]);
            s.play(ID, pick::targets(pick::id(&offered[0])));
            assert_eq!(s.card(cheap.as_str()).controller, P1, "stolen");
            assert_eq!(s.card(pricey.as_str()).controller, P2, "left alone");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r432_a_3_cost_unit_is_stolen() {
            let mut s = board(true);
            let pricey = s.unit_at(P2, 2).id.clone();
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert!(offered.contains(&pricey), "offered on Radiant: {offered:?}");
            s.play(ID, pick::targets(pick::id(&pricey)));
            assert_eq!(s.card(pricey.as_str()).controller, P1, "stolen");
        }
    }

    #[test]
    fn r9456000_an_embiggened_thorium_wall_is_a_legal_pick_and_is_stolen() {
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
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert_eq!(offered, vec![wall.id.clone()], "radiant {radiant}: no Billy played for 4");
            s.play(ID, pick::targets(pick::instance(&wall)));
            assert_eq!(s.card(&wall).controller, P1, "radiant {radiant}");
            s.expect_in_zone(&wall, "field");
        }
    }
}
