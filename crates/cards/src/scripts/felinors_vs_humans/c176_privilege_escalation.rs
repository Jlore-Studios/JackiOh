//! SPEC §8.14 FvH #176 Plagiarized: Privilege Escalation, a frozen copy of IA #131 (R2195003, R4577000, FV4; §8.13).
//! A copy, not a re-export, so later IA patches do not move it.
//! A declared enemy Unit under the face's cost cap (#49 Snom Bunny's shape, §6.3, R15, R65), stolen as
//! picked. The caps are fixed prices (`tests/cross/params.rs`, R1748003); text reworded to "(N) Cost or
//! less" (R432, IA11 rule 7).

use jackioh_engine::effects::steal;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-176";

/// The cap, by R65's cost where the Unit stands.
const CAP: i32 = 2;
const RADIANT_CAP: i32 = 3;

fn targets(cap: i32) -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Harm),
        ..TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"], "costRange": { "max": cap } }))
    }]
}

fn escalation(cap: i32) -> Script {
    Script {
        targets: targets(cap),
        cry: Some(hook(|_ctx| vec![steal(json_as(json!({ "target": { "of": "chosen" } })))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: escalation(CAP),
        radiant: escalation(RADIANT_CAP),
    }
}

// IA #131's tests (R432), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const CHEAP: &str = "stand-in (2) 3/3 R6/6";
    const PRICEY: &str = "stand-in (3) 6/6 R12/12";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "privilege-escalation",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10 },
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
}
