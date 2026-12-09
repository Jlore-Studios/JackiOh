//! SPEC §8.15 S++ #26 Infiltrator (R383).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-026";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const UNIT: &str = "stand-in (1) 2/2";
    const LANE: i32 = 2;

    fn played(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "library": filler(4) },
            "p2": { "field": [UNIT], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(ID, json!({ "zone": LANE }));
        s
    }

    fn standing(s: &Scenario) -> CardInstance {
        let unit = must(s.unit(P1, LANE), "the Infiltrator in its lane's unit zone");
        assert_eq!(unit.def_id, ID);
        unit
    }

    fn has(s: &Scenario, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(ID).keywords, kind)
    }

    #[test]
    fn it_is_a_field_spell_with_stats() {
        let def = crate::card_def(ID);
        assert_eq!(def.type_, CardType::FieldSpell);
        assert_eq!((def.base.attack, def.base.health), (Some(5), Some(1)));
    }

    mod base {
        use super::*;

        #[test]
        fn r383_played_on_your_turn_it_is_a_5_1_unit() {
            let mut s = played(false);
            let unit = standing(&s);
            assert!(in_units_row_or_standing(s.state(), &unit));
            s.expect_stats(&unit, json!({ "attack": 5, "health": 1 }));
            assert!(has(&s, KeywordKind::AnimatedOnYourTurn));
        }

        #[test]
        fn r383_on_the_opponents_turn_it_is_back_in_its_backrow_zone_and_no_unit() {
            let mut s = played(false);
            s.end_turn();
            assert!(s.unit(P1, LANE).is_none());
            let home = must(s.backrow(P1, LANE), "the Infiltrator in its backrow zone");
            assert_eq!(home.def_id, ID);
            assert!(!in_units_row_or_standing(s.state(), &home));
            s.expect_refused(|s| s.attack(UNIT, ID));
        }

        #[test]
        fn r383_at_your_next_turn_it_is_a_unit_again() {
            let mut s = played(false);
            crate::next_turn_of(&mut s, P1);
            let unit = standing(&s);
            assert!(in_units_row_or_standing(s.state(), &unit));
        }

        #[test]
        fn the_base_face_has_no_divine_shield() {
            let s = played(false);
            assert!(!has(&s, KeywordKind::DivineShield));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn played_it_is_a_10_2_unit_with_divine_shield() {
            let mut s = played(true);
            let unit = standing(&s);
            s.expect_stats(&unit, json!({ "attack": 10, "health": 2 }));
            assert!(has(&s, KeywordKind::DivineShield));
            assert!(has(&s, KeywordKind::AnimatedOnYourTurn));
        }
    }
}
