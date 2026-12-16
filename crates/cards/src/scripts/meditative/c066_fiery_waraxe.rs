//! M #66 Fiery Waraxe (SPEC §8.8 row 66, R383, R1062).
//! Animated on your turn as C+ #12.8 Frostspatula; keywords only.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-066";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const WARAXE: &str = "meditative-066";
    const VANILLA: &str = "core-008";

    fn played(radiant: bool, lane: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(WARAXE, radiant), FILLER, FILLER] },
            "p2": { "hand": [FILLER], "field": [VANILLA] },
        }));
        s.play(WARAXE, json!({ "zone": lane }));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r383_animates_sick_rush_attacks_a_unit_not_the_hero() {
            crate::register_all();
            let mut s = played(false, 1);
            assert_eq!(s.unit(PlayerId::P1, 1).map(|unit| unit.def_id), Some(WARAXE.to_string()));
            s.expect_refused(|s| s.attack(WARAXE, "hero"));
            s.attack(WARAXE, VANILLA);
            // 3, first, into the 4/4 leaves it at 1.
            s.expect_stats(VANILLA, json!({ "health": 1 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r383_animates_sick_rush_attacks_a_unit_not_the_hero() {
            crate::register_all();
            let mut s = played(true, 1);
            s.expect_refused(|s| s.attack(WARAXE, "hero"));
            s.attack(WARAXE, VANILLA);
            s.expect_in_zone(VANILLA, "graveyard");
        }
    }

    /// First Strike on both faces (patch v0.3.10, #831): a 4/3 stand-in that would kill either face's Waraxe
    /// (3/2, 6/4) back dies first and strikes nothing.
    #[test]
    fn first_strike_on_both_faces_the_defender_dies_before_it_strikes() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(WARAXE, radiant), FILLER, FILLER] },
                "p2": { "hand": [FILLER], "field": ["stand-in (2) 4/3"] },
            }));
            s.play(WARAXE, json!({ "zone": 1 }));
            let defender = s.unit(PlayerId::P2, 1).unwrap().id;
            s.attack(WARAXE, &defender);
            s.expect_in_zone(&defender, "graveyard");
            // A Waraxe struck back would die (and its damage reset), so it must still stand, unhurt.
            s.expect_in_zone(WARAXE, "field");
            assert_eq!(s.card(WARAXE).damage, 0, "radiant {radiant}");
        }
    }

    #[test]
    fn r1062_at_your_next_start_of_turn_it_attacks_the_hero() {
        crate::register_all();
        // Libraries, so neither turn's draw costs a fatigue hit.
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": WARAXE }, FILLER], "library": [FILLER, FILLER], "health": 27 },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER], "health": 27 },
        }));
        s.play(WARAXE, json!({ "zone": 1 }));
        s.end_turn().end_turn();
        s.attack(WARAXE, "hero");
        s.expect_health(PlayerId::P2, 27 - 3);
    }

    #[test]
    fn r383_it_returns_at_cleanup_and_p2_cannot_attack_it() {
        crate::register_all();
        let mut s = played(false, 2);
        s.end_turn();
        assert!(s.unit(PlayerId::P1, 2).is_none());
        assert!(s.backrow(PlayerId::P1, 2).is_some());
        s.expect_refused(|s| s.attack(VANILLA, WARAXE));
    }

    #[test]
    fn radiant_6_4_pierce_ignores_hero_armor() {
        crate::register_all();
        // It attacks from its next start of turn (R1062, R1420).
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(WARAXE, true), FILLER], "library": [FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER], "armor": 3 },
        }));
        s.play(WARAXE, json!({ "zone": 1 }));
        s.expect_stats(WARAXE, json!({ "attack": 6, "health": 4 }));
        s.end_turn().end_turn();
        s.attack(WARAXE, "hero");
        s.expect_health(PlayerId::P2, 30 - 6);
    }
}
