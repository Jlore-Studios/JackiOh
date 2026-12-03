//! SPEC §8.15 S++ #35 Broadside-Ready (R2657000, R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-035";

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
    const PREY: &str = "stand-in (1) 5/3";
    const PREY_HEALTH: i32 = 3;

    fn fielded(radiant: bool, foe: &str) -> Scenario {
        scenario(json!({
            "seed": "broadside-ready",
            "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [foe], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn holding(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "broadside-ready-played",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "field": [FOE], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    #[test]
    fn b47_its_faces_are_8_2_and_16_4_the_radiant_one_with_rush() {
        let mut s = fielded(false, FOE);
        let broadside = s.unit_at(P1, 1).id;
        s.expect_stats(broadside.as_str(), json!({ "attack": 8, "health": 2 }));
        assert_eq!(
            keyword_names(&s, &broadside),
            ["Can't Defend", "First Strike", "Starship Piece", "Trample"]
        );
        let mut s = fielded(true, FOE);
        let broadside = s.unit_at(P1, 1).id;
        s.expect_stats(broadside.as_str(), json!({ "attack": 16, "health": 4 }));
        assert_eq!(
            keyword_names(&s, &broadside),
            [
                "Can't Defend",
                "First Strike",
                "Rush",
                "Starship Piece",
                "Trample"
            ]
        );
    }

    #[test]
    fn b47_cant_defend_it_is_never_switched_to_defense() {
        for radiant in [false, true] {
            let mut s = fielded(radiant, FOE);
            let broadside = s.unit_at(P1, 1).id;
            s.expect_refused(|s| s.switch_position(broadside.as_str()));
            assert_eq!(
                s.stats(broadside.as_str()).position,
                Position::Atk,
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn b47_first_strike_it_kills_a_5_3_untouched_and_trample_sends_the_excess_to_the_hero() {
        for (radiant, attack, health) in [(false, 8, 2), (true, 16, 4)] {
            let mut s = fielded(radiant, PREY);
            let broadside = s.unit_at(P1, 1).id;
            let prey = s.unit_at(P2, 1).id;
            let hero = s.state().players[P2].hero.health;
            s.attack(broadside.as_str(), prey.as_str());
            s.expect_in_zone(prey.as_str(), "graveyard");
            s.expect_stats(broadside.as_str(), json!({ "health": health }));
            s.expect_health(P2, hero - (attack - PREY_HEALTH));
        }
    }

    #[test]
    fn b47_base_played_it_cannot_attack_that_turn() {
        let mut s = holding(false);
        s.play(ID, json!({ "zone": 1 }));
        let broadside = s.unit_at(P1, 1).id;
        let foe = s.unit_at(P2, 1).id;
        s.expect_refused(|s| s.attack(broadside.as_str(), foe.as_str()));
        s.expect_refused(|s| s.attack(broadside.as_str(), "hero"));
    }

    #[test]
    fn b47_radiant_rush_played_it_may_attack_a_unit_but_not_the_hero() {
        let mut s = holding(true);
        s.play(ID, json!({ "zone": 1 }));
        let broadside = s.unit_at(P1, 1).id;
        let foe = s.unit_at(P2, 1).id;
        s.expect_refused(|s| s.attack(broadside.as_str(), "hero"));
        s.attack(broadside.as_str(), foe.as_str());
        s.expect_in_zone(foe.as_str(), "graveyard");
    }
}
