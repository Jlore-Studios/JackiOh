//! SPEC §8.16 VS #8.5 The Sewers (R6063100, R62, R64).
//! End of its controller's turn (R62): one `summon` of a Rat (VS #8.1) where a Unit goes (R64); a full board,
//! none. The Radiant face's Rat is Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-008-5";

const RAT: &str = "vainglorioussovereigns-008-1";

fn sewers(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |_ctx| {
            vec![summon(json_as(json!({ "defId": RAT, "radiant": radiant })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sewers(false),
        radiant: sewers(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::{ID, RAT};
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const BODY: &str = "stand-in (1) 2/2";

    fn sewers(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "field": field,
                "hand": [STOCKPILE],
                "library": crate::filler(4),
            },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
        }))
    }

    fn rats(s: &Scenario) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id == RAT)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r62_at_the_end_of_your_turn_it_summons_a_rat() {
            let mut s = sewers(false, json!([]));
            assert!(rats(&s).is_empty());
            s.end_turn();
            let landed = rats(&s);
            assert_eq!(landed.len(), 1);
            assert!(!landed[0].radiant);
            assert_eq!(s.state().active, P2);
        }

        #[test]
        fn r62_not_at_the_end_of_the_opponents_turn() {
            let mut s = sewers(false, json!([]));
            s.end_turn();
            s.end_turn();
            assert_eq!(rats(&s).len(), 1, "one Rat, from p1's own turn");
        }

        #[test]
        fn r64_a_full_board_summons_none() {
            let mut s = sewers(false, json!([BODY, BODY, BODY, BODY, BODY]));
            s.end_turn();
            assert!(rats(&s).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_its_rat_is_radiant() {
            let mut s = sewers(true, json!([]));
            s.end_turn();
            let landed = rats(&s);
            assert_eq!(landed.len(), 1);
            assert!(landed[0].radiant);
        }
    }
}
