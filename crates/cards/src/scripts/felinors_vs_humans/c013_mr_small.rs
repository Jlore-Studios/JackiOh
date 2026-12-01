//! SPEC §8.14 FvH #13 Mr. Small (R5235000).
//! Vanilla: both Scripts are empty.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-013";

pub fn script() -> CardScripts {
    let base = Script::default();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const FILLER: &str = "core-005"; // Stockpile: always playable, so no turn ends by itself.

    /// The Unit p1 plays into lane 1.
    fn played(radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        let unit = s.unit_at(P1, 1);
        (s, unit)
    }

    #[test]
    fn declares_no_tuned_numbers() {
        crate::register_all();
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn played_it_enters_as_a_plain_unit_with_no_keywords() {
            let (mut s, unit) = played(false);
            assert_eq!(unit.def_id, ID);
            s.expect_stats(&unit, json!({ "attack": 20, "health": 20 }));
            assert!(s.stats(&unit).keywords.is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn played_radiant_it_enters_as_a_plain_unit_with_no_keywords() {
            let (mut s, unit) = played(true);
            assert!(unit.radiant);
            s.expect_stats(&unit, json!({ "attack": 60, "health": 60 }));
            assert!(s.stats(&unit).keywords.is_empty());
        }
    }
}
