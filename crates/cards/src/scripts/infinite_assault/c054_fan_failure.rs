//! SPEC §8.13 IA #54 Fan Failure (R4577000).
//! Keywords only: catalog data (`Script::default`).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-054";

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

    fn brittle_of(s: &Scenario, card: &CardInstance) -> Option<i32> {
        s.stats(card).keywords.iter().find_map(|keyword| match keyword {
            Keyword::Brittle { n } => Some(*n),
            _ => None,
        })
    }

    mod base {
        use super::*;

        #[test]
        fn it_has_brittle_2_and_no_rush() {
            let mut s = scenario(json!({ "p1": { "field": [ID] } }));
            let unit = s.unit_at(P1, 1);
            s.expect_stats(&unit, json!({ "attack": 6, "health": 4 }));
            assert_eq!(brittle_of(&s, &unit), Some(2));
            assert!(!has_keyword(&s.stats(&unit).keywords, KeywordKind::Rush));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_has_brittle_2_and_rush() {
            let mut s = scenario(json!({ "p1": { "field": [{ "def": ID, "radiant": true }] } }));
            let unit = s.unit_at(P1, 1);
            s.expect_stats(&unit, json!({ "attack": 12, "health": 8 }));
            assert_eq!(brittle_of(&s, &unit), Some(2));
            assert!(has_keyword(&s.stats(&unit).keywords, KeywordKind::Rush));
        }
    }
}
