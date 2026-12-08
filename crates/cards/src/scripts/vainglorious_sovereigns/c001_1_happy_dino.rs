//! SPEC §8.16 VS #1.1 Happy Dino (R6063100).
//! A vanilla token (§7), Big Happy Dino's (encounter #1, VS7).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-001-1";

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
        fn is_a_vanilla_1_1() {
            assert_eq!(stands(false), (vec![], 1, 1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_a_vanilla_2_2() {
            assert_eq!(stands(true), (vec![], 2, 2));
        }
    }
}
