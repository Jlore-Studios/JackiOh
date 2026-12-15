//! SPEC §8.14 FvH #11 Ban Hammer (R5235000).
//! Keywords only: catalog data (§6.1). Equip (R1086) fuses it into the host (R102); in a zone of its own it
//! is a Poisonous Unit.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-011";

pub fn script() -> CardScripts {
    let base = Script::default();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const HOST: &str = "stand-in (1) 3/3";
    const RADIANT_HOST: &str = "stand-in (1) 3/3 R6/6";

    fn holding(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": field,
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn has(s: &Scenario, lane: i32, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(s.unit_at(P1, lane)).keywords, kind)
    }

    #[test]
    fn declares_no_tuned_numbers() {
        crate::register_all();
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r1086_equipped_onto_a_unit_it_fuses_its_line_and_poisonous_into_the_host() {
            let mut s = holding(false, json!([HOST]));
            let host = s.unit_at(P1, 1);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            let fused = s.unit_at(P1, 1);
            assert_eq!(fused.id, host.id, "the host keeps its zone");
            s.expect_stats(&fused, json!({ "attack": 4, "health": 4 }));
            assert!(has(&s, 1, KeywordKind::Poisonous));
            assert!(!has(&s, 1, KeywordKind::Rush), "the base face gives no Rush");
        }

        #[test]
        fn played_into_its_own_zone_it_is_a_poisonous_unit() {
            let mut s = holding(false, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.unit_at(P1, 1).def_id, ID);
            assert!(has(&s, 1, KeywordKind::Poisonous));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1086_equipped_onto_a_base_unit_it_fuses_by_the_hosts_face() {
            // R1086: a Radiant Hammer on a base host fuses its base face, so no Rush.
            let mut s = holding(true, json!([HOST]));
            let host = s.unit_at(P1, 1);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            let fused = s.unit_at(P1, 1);
            assert_eq!(fused.id, host.id, "the host keeps its zone");
            s.expect_stats(&fused, json!({ "attack": 4, "health": 4 }));
            assert!(has(&s, 1, KeywordKind::Poisonous));
            assert!(!has(&s, 1, KeywordKind::Rush));
        }

        #[test]
        fn r1086_equipped_onto_a_radiant_unit_it_fuses_its_radiant_line_rush_and_poisonous() {
            let mut s = holding(true, json!([{ "def": RADIANT_HOST, "radiant": true }]));
            let host = s.unit_at(P1, 1);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            let fused = s.unit_at(P1, 1);
            assert_eq!(fused.id, host.id, "the host keeps its zone");
            s.expect_stats(&fused, json!({ "attack": 6 + 2, "health": 6 + 2 }));
            assert!(has(&s, 1, KeywordKind::Poisonous));
            assert!(has(&s, 1, KeywordKind::Rush), "the Radiant face's Rush");
        }

        #[test]
        fn played_into_its_own_zone_it_is_a_rush_poisonous_unit() {
            let mut s = holding(true, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            assert!(has(&s, 1, KeywordKind::Poisonous));
            assert!(has(&s, 1, KeywordKind::Rush));
        }
    }
}
