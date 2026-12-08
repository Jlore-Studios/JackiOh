//! SPEC §8.16 VS #8.2 Big Rat (R6063100).
//! A vanilla Unit, A Giant Rat's (encounter #8).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-008-2";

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

    fn stands(radiant: bool) -> (Vec<Keyword>, i32, i32) {
        let s = scenario(json!({ "p1": { "field": [{ "def": ID, "radiant": radiant }] } }));
        let stats = s.stats(&s.unit_at(P1, 1));
        (stats.keywords, stats.attack, stats.health)
    }

    mod base {
        use super::*;

        #[test]
        fn is_a_vanilla_3_10() {
            assert_eq!(stands(false), (vec![], 3, 10));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_a_vanilla_6_20() {
            assert_eq!(stands(true), (vec![], 6, 20));
        }
    }
}
