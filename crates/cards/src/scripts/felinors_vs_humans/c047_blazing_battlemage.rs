//! SPEC §8.14 FvH #47 Blazing Battlemage (R5235000).
//! The Cry (R1) is `set_radiant` of itself (R22): the base face turns Radiant on the field, damage kept
//! (§5.2). The designer left the Radiant face blank; it prints the same Cry (R276, R5263001), which finds it
//! Radiant already and does nothing (§6.3 Make Radiant).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-047";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| {
            vec![set_radiant(json_as(json!({ "target": { "of": "self" } })))]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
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
        fn r22_its_cry_makes_it_radiant_a_3_3() {
            let (mut s, unit) = played(false);
            assert!(unit.radiant, "its Cry turned it Radiant");
            assert_eq!(s.count("radiantSet"), 1);
            s.expect_stats(&unit, json!({ "attack": 3, "health": 3, "maxHealth": 3 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5263001_played_radiant_its_cry_finds_it_radiant_already_and_it_is_a_3_3() {
            let (mut s, unit) = played(true);
            assert!(unit.radiant);
            assert_eq!(s.count("radiantSet"), 0, "its Cry changes nothing");
            s.expect_stats(&unit, json!({ "attack": 3, "health": 3, "maxHealth": 3 }));
        }
    }
}
