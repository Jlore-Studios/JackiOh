//! SPEC §8.1 #3 Right-house defender.
//! Its keywords are printed and applied by the layers (§10.4), Can't Defend (R2657000) keeping its Taunt
//! in Attack Position, and since #5888 Can't attack: a wall that never swings. The Radiant Death (§8) fires on both deaths of a Reborn unit (§4.5, R8), the
//! reborn body staying Radiant (R78); each summon is a base face, so the chain ends. Its zone is held for
//! the Reborn return, so R64's leftmost free zone is beside it.

use jackioh_engine::effects::summon;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-003";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = Script {
        death: Some(hook(|_ctx| vec![summon(json_as(json!({ "defId": "core-003", "player": "self" })))])),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

// Four #8 give four hits in one turn; the shield absorbs a whole hit (§4.4 step 1), so each death costs
// two. §4.5 step 4's reset instance brings the shield back, though R78's list does not name it.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// As an id, which survives every later step.
    fn foe(s: &Scenario, lane: i32) -> String {
        match s.unit(PlayerId::P2, lane) {
            Some(unit) => unit.id.clone(),
            None => panic!("the test needs a p2 unit in lane {lane}"),
        }
    }

    const FOUR_VANILLAS: [&str; 4] = ["core-008", "core-008", "core-008", "core-008"];

    mod n3_right_house_defender {
        use super::*;

        #[test]
        fn s6_1_taunt_is_printed_on_both_faces_so_the_enemy_must_come_through_it() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "core-003", "lane": 1 }, { "def": "core-008", "lane": 2 }] },
                "p2": { "field": ["core-008"] }
            }));

            assert!(keywords_of(s.state(), s.card("core-003")).contains(&Keyword::Taunt));

            // The ally behind it cannot be reached while the Taunt stands (§4.2).
            let ally = s.unit(PlayerId::P1, 2);
            assert!(ally.is_some());
            let attacker = foe(&s, 1);
            match ally {
                Some(ally) => s.expect_refused_with(|s| s.attack(attacker.as_str(), ally), "Taunt"),
                None => s.expect_refused_with(|s| s.attack(attacker.as_str(), "core-008"), "Taunt"),
            };
        }

        /// #5888: both faces print Can't attack, so no attack is declared with it.
        #[test]
        fn s6_1_both_faces_can_t_attack() {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "turn": 3,
                    "p1": { "field": [{ "def": "core-003", "radiant": radiant }] },
                    "p2": { "field": ["core-008"] }
                }));
                let defender = s.unit(PlayerId::P1, 1).expect("the defender");
                assert!(keywords_of(s.state(), &defender).contains(&Keyword::CantAttack));
                s.expect_refused(|s| s.attack(&defender, "hero"));
                let target = foe(&s, 1);
                s.expect_refused(|s| s.attack(&defender, target.as_str()));
            }
        }

        #[test]
        fn s6_1_the_radiant_face_keeps_taunt_too() {
            let s = scenario(json!({ "p1": { "field": [{ "def": "core-003", "radiant": true }] } }));

            assert_eq!(s.unit(PlayerId::P1, 1).map(|unit| unit.radiant), Some(true));
            assert!(keywords_of(s.state(), s.card("core-003")).contains(&Keyword::Taunt));
        }

        #[test]
        fn r2657000_both_faces_have_can_t_defend_so_it_never_enters_defense_position() {
            for radiant in [false, true] {
                let mut s = scenario(json!({ "p1": { "field": [{ "def": "core-003", "radiant": radiant }] } }));
                let defender = s.unit(PlayerId::P1, 1).expect("the defender");

                let kinds = keywords_of(s.state(), &defender);
                assert!(kinds.contains(&Keyword::CantDefend));
                assert!(kinds.contains(&Keyword::Taunt));
                s.expect_refused_with(|s| s.switch_position(&defender), "Defense Position");
                assert_ne!(s.card(&defender).position, Some(Position::Def));
            }
        }

        #[test]
        fn the_divine_shield_eats_the_first_hit() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": ["core-003"] },
                "p2": { "field": ["core-008"] }
            }));
            let attacker = foe(&s, 1);
            s.attack(attacker.as_str(), "core-003");
            s.expect_in_zone("core-003", "field")
                .expect_stats("core-003", json!({ "health": 1, "maxHealth": 1 }));
        }

        #[test]
        fn r64_r83_dies_returns_at_1_health_in_its_own_reserved_zone() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "core-003", "lane": 3 }] },
                "p2": { "field": FOUR_VANILLAS }
            }));
            let rhd = s.card("core-003").id.clone();

            let first = foe(&s, 1);
            s.attack(first.as_str(), rhd.as_str()); // burns the shield
            let second = foe(&s, 2);
            s.attack(second.as_str(), rhd.as_str()); // kills it; Reborn brings it back

            s.expect_in_zone(rhd.as_str(), "field")
                .expect_stats(rhd.as_str(), json!({ "health": 1, "maxHealth": 1 }));
            assert_eq!(s.unit(PlayerId::P1, 3).map(|unit| unit.id), Some(rhd.clone()));
            assert!(s.unit(PlayerId::P1, 1).is_none());
        }

        #[test]
        fn r78_the_reborn_body_has_no_reborn_so_its_next_death_is_final() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "core-003", "lane": 3 }] },
                "p2": { "field": FOUR_VANILLAS }
            }));
            let rhd = s.card("core-003").id.clone();

            let first = foe(&s, 1);
            s.attack(first.as_str(), rhd.as_str());
            let second = foe(&s, 2);
            s.attack(second.as_str(), rhd.as_str()); // first death
            let third = foe(&s, 3);
            s.attack(third.as_str(), rhd.as_str()); // the returned body's shield
            let fourth = foe(&s, 4);
            s.attack(fourth.as_str(), rhd.as_str()); // second death

            s.expect_in_zone(rhd.as_str(), "graveyard");
            assert!(s.unit(PlayerId::P1, 3).is_none());
        }

        #[test]
        fn r8_r64_radiant_death_summons_a_base_right_house_defender_beside_the_reserved_zone() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "core-003", "radiant": true, "lane": 1 }] },
                "p2": { "field": FOUR_VANILLAS }
            }));
            let rhd = s.card("core-003").id.clone();

            let first = foe(&s, 1);
            s.attack(first.as_str(), rhd.as_str()); // burns the shield
            let second = foe(&s, 2);
            s.attack(second.as_str(), rhd.as_str()); // first death: Death fires

            // Lane 1 is reserved for the Reborn return (R64), so the summon takes lane 2.
            let reborn = s.unit(PlayerId::P1, 1);
            let summoned = match s.unit(PlayerId::P1, 2) {
                Some(unit) => unit,
                None => panic!("the radiant Death trigger summoned nothing in lane 2"),
            };
            assert_eq!(reborn.as_ref().map(|unit| unit.id.clone()), Some(rhd.clone()));
            // R78: still Radiant
            assert_eq!(reborn.as_ref().map(|unit| unit.radiant), Some(true));
            s.expect_stats(rhd.as_str(), json!({ "health": 1, "maxHealth": 2 }));
            assert_eq!(summoned.def_id, "core-003");
            assert!(!summoned.radiant);
            s.expect_stats(&summoned, json!({ "attack": 1, "maxHealth": 1 }));
        }

        #[test]
        fn r8_radiant_death_fires_on_the_second_death_too_for_two_base_bodies_in_all() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "core-003", "radiant": true, "lane": 1 }] },
                "p2": { "field": FOUR_VANILLAS }
            }));
            let rhd = s.card("core-003").id.clone();

            let first = foe(&s, 1);
            s.attack(first.as_str(), rhd.as_str());
            let second = foe(&s, 2);
            s.attack(second.as_str(), rhd.as_str()); // first death: base body #1 in lane 2
            let third = foe(&s, 3);
            s.attack(third.as_str(), rhd.as_str()); // the returned body's shield
            let fourth = foe(&s, 4);
            s.attack(fourth.as_str(), rhd.as_str()); // second death: base body #2, lane 1 free again

            s.expect_in_zone(rhd.as_str(), "graveyard");
            let bodies: Vec<CardInstance> = (1..=5).filter_map(|lane| s.unit(PlayerId::P1, lane)).collect();
            assert_eq!(
                bodies.iter().map(|unit| unit.def_id.as_str()).collect::<Vec<_>>(),
                vec!["core-003", "core-003"]
            );
            // Base bodies: the chain ends (§8 Engine cell).
            assert_eq!(bodies.iter().map(|unit| unit.radiant).collect::<Vec<_>>(), vec![false, false]);
            assert!(!bodies.iter().any(|unit| unit.id == rhd));
        }
    }
}
