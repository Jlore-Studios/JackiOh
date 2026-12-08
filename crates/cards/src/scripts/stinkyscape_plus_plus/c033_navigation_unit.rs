//! SPEC §8.15 S++ #33 Navigation Unit (R49, R346, R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-033";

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
    const FOE: &str = "stand-in (1) 1/1";
    const ARMORED: &str = "stand-in (1) 1/40 Armor 5";

    fn fielded(radiant: bool, foe: &str) -> Scenario {
        scenario(json!({
            "seed": "navigation-unit",
            "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [foe], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    fn sides(s: &Scenario) -> (String, String) {
        (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id)
    }

    #[test]
    fn b45_its_faces_are_9_5_and_18_10_the_radiant_one_with_pierce() {
        let mut s = fielded(false, FOE);
        let (nav, _) = sides(&s);
        s.expect_stats(nav.as_str(), json!({ "attack": 9, "health": 5 }));
        assert_eq!(keyword_names(&s, &nav), ["Deft", "Rush", "Starship Piece"]);
        let mut s = fielded(true, FOE);
        let (nav, _) = sides(&s);
        s.expect_stats(nav.as_str(), json!({ "attack": 18, "health": 10 }));
        assert_eq!(
            keyword_names(&s, &nav),
            ["Deft", "Pierce", "Rush", "Starship Piece"]
        );
    }

    #[test]
    fn b45_rush_played_it_may_attack_a_unit_but_not_the_hero() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "navigation-unit-rush",
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                    "library": filler(4),
                    "mana": 10,
                },
                "p2": { "field": [FOE], "hand": [FILLER], "library": filler(4) },
            }));
            s.play(ID, json!({ "zone": 1 }));
            let (nav, foe) = sides(&s);
            s.expect_refused(|s| s.attack(nav.as_str(), "hero"));
            s.attack(nav.as_str(), foe.as_str());
            s.expect_in_zone(foe.as_str(), "graveyard");
        }
    }

    #[test]
    fn b45_deft_it_attacks_then_switches_position_in_one_turn() {
        let mut s = fielded(false, FOE);
        let (nav, foe) = sides(&s);
        s.attack(nav.as_str(), foe.as_str());
        s.switch_position(nav.as_str());
        assert_eq!(s.stats(nav.as_str()).position, Position::Def);
    }

    #[test]
    fn b45_deft_gives_one_attack_and_one_switch_not_a_second_switch() {
        let mut s = fielded(false, FOE);
        let (nav, foe) = sides(&s);
        s.attack(nav.as_str(), foe.as_str());
        s.switch_position(nav.as_str());
        s.expect_refused(|s| s.switch_position(nav.as_str()));
        assert_eq!(s.stats(nav.as_str()).position, Position::Def);
    }

    #[test]
    fn b45_base_without_pierce_armor_takes_5_off_its_hit() {
        let mut s = fielded(false, ARMORED);
        let (nav, foe) = sides(&s);
        s.attack(nav.as_str(), foe.as_str());
        s.expect_stats(foe.as_str(), json!({ "health": 40 - (9 - 5) }));
    }

    #[test]
    fn b45_radiant_pierce_its_hit_ignores_armor() {
        let mut s = fielded(true, ARMORED);
        let (nav, foe) = sides(&s);
        s.attack(nav.as_str(), foe.as_str());
        s.expect_stats(foe.as_str(), json!({ "health": 40 - 18 }));
    }
}
