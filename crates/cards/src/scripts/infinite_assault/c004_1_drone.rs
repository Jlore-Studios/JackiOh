//! SPEC §8.13 IA #4.1 Drone (R4577000).
//! A vanilla token (§7); the only "Drone" IA #15 counts (R4577004).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-004-1";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({ "p1": { "field": [{ "def": ID, "radiant": radiant }] } }))
    }

    mod base {
        use super::*;

        #[test]
        fn is_a_vanilla_1_1() {
            let s = board(false);
            let drone = s.unit_at(P1, 1);
            assert!(s.stats(&drone).keywords.is_empty());
            assert_eq!((s.stats(&drone).attack, s.stats(&drone).health), (1, 1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_a_vanilla_2_2() {
            let s = board(true);
            let drone = s.unit_at(P1, 1);
            assert!(s.stats(&drone).keywords.is_empty());
            assert_eq!((s.stats(&drone).attack, s.stats(&drone).health), (2, 2));
        }
    }
}
