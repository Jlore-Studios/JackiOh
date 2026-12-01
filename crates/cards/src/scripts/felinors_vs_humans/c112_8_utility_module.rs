//! FvH #112.8 Utility Module (SPEC §8.14 row 112.8; §6.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-8";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{card_def, scenario};

    fn keywords(radiant: bool) -> Vec<Keyword> {
        let s = scenario(json!({ "p1": { "hand": ["core-005"], "field": [{ "def": ID, "radiant": radiant }] } }));
        s.stats(ID).keywords
    }

    #[test]
    fn its_card_declares_no_numbers() {
        crate::register_all();
        assert!(card_def(ID).params.is_none());
    }

    #[test]
    fn s6_1_the_base_face_has_pierce_and_cleave() {
        let kinds = keywords(false);
        assert!(has_keyword(&kinds, KeywordKind::Pierce) && has_keyword(&kinds, KeywordKind::Cleave));
        assert!(!has_keyword(&kinds, KeywordKind::Deft));
    }

    #[test]
    fn s6_1_the_radiant_face_adds_deft() {
        let kinds = keywords(true);
        assert!(has_keyword(&kinds, KeywordKind::Pierce) && has_keyword(&kinds, KeywordKind::Cleave));
        assert!(has_keyword(&kinds, KeywordKind::Deft));
    }
}
