//! SPEC §8.13 IA #57 Speed Demon (R4577000).
//! Keywords only: catalog data (`Script::default`).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-057";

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

    mod base {
        use super::*;

        #[test]
        fn it_has_charge_and_no_windfury() {
            let mut s = scenario(json!({ "p1": { "field": [ID] } }));
            let unit = s.unit_at(P1, 1);
            s.expect_stats(&unit, json!({ "attack": 6, "health": 5 }));
            assert!(has_keyword(&s.stats(&unit).keywords, KeywordKind::Charge));
            assert!(!has_keyword(&s.stats(&unit).keywords, KeywordKind::Windfury));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_has_charge_and_windfury() {
            let mut s = scenario(json!({ "p1": { "field": [{ "def": ID, "radiant": true }] } }));
            let unit = s.unit_at(P1, 1);
            s.expect_stats(&unit, json!({ "attack": 12, "health": 10 }));
            assert!(has_keyword(&s.stats(&unit).keywords, KeywordKind::Charge));
            assert!(has_keyword(&s.stats(&unit).keywords, KeywordKind::Windfury));
        }
    }
}
