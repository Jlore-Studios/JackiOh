//! SPEC §8.15 S++ #11 Snomflake (R5236010): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-011";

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

    const FILLER: &str = "core-005";
    const ECLIPSE: &str = "core-035"; // Lunar Eclipse: Deal 3 damage.
    const ONE_ONE: &str = "stand-in (1) 1/1";

    fn facing(radiant: bool) -> (Scenario, String) {
        let s = scenario(json!({
            "seed": "snomflake",
            "p1": {
                "hand": [ECLIPSE, ECLIPSE, FILLER],
                "field": [ONE_ONE],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
        }));
        let snom = s.unit_at(P2, 1).id;
        (s, snom)
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    fn eclipse(s: &mut Scenario, id: &str) {
        s.play(ECLIPSE, pick::targets(pick::id(id)));
    }

    fn charge(s: &mut Scenario, snom: &str) {
        let one_one = s.unit_at(P1, 1).id;
        s.attack(one_one.as_str(), snom);
    }

    #[test]
    fn its_faces_are_6_6_fragile_and_12_12_fragile_divine_shield() {
        let (mut s, snom) = facing(false);
        s.expect_stats(snom.as_str(), json!({ "attack": 6, "health": 6 }));
        assert_eq!(keyword_names(&s, &snom), ["Fragile"]);
        let (mut s, snom) = facing(true);
        s.expect_stats(snom.as_str(), json!({ "attack": 12, "health": 12 }));
        assert_eq!(keyword_names(&s, &snom), ["Divine Shield", "Fragile"]);
    }

    mod base {
        use super::*;

        #[test]
        fn r5236010_fragile_a_3_damage_hit_destroys_the_6_6() {
            let (mut s, snom) = facing(false);
            eclipse(&mut s, &snom);
            s.expect_in_zone(snom.as_str(), "graveyard");
        }

        #[test]
        fn r5236010_fragile_the_1_damage_strike_of_a_1_1_destroys_it() {
            let (mut s, snom) = facing(false);
            charge(&mut s, &snom);
            s.expect_in_zone(snom.as_str(), "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5236010_divine_shield_takes_the_first_hit_so_fragile_does_not_destroy_it() {
            let (mut s, snom) = facing(true);
            eclipse(&mut s, &snom);
            s.expect_in_zone(snom.as_str(), "field");
            s.expect_stats(snom.as_str(), json!({ "health": 12 }));
            assert_eq!(
                keyword_names(&s, &snom),
                ["Fragile"],
                "the shield is spent, Fragile stays"
            );
        }

        #[test]
        fn a_1_1_attacking_it_only_breaks_its_shield() {
            let (mut s, snom) = facing(true);
            charge(&mut s, &snom);
            s.expect_in_zone(snom.as_str(), "field");
            s.expect_stats(snom.as_str(), json!({ "health": 12 }));
            assert!(!has_keyword(
                &s.stats(snom.as_str()).keywords,
                KeywordKind::DivineShield
            ));
        }

        #[test]
        fn r5236010_once_its_shield_is_spent_the_next_hit_destroys_it() {
            let (mut s, snom) = facing(true);
            eclipse(&mut s, &snom);
            eclipse(&mut s, &snom);
            s.expect_in_zone(snom.as_str(), "graveyard");
        }
    }
}
