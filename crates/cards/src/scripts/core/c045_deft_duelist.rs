//! #45 Deft Duelist (SPEC §8.2; §8 Conventions: radiant gives the COMPLETE keyword list).
//! Charge, Armor 1 and Deft are printed keywords read by §10.4 layer 1: Charge attacks the hero on the
//! summon turn (§6.1, §4.1); Armor 1 is §4.4 step 2 (R346); Deft is 2 exertions (§4.1, R49). Empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "core-045";

pub fn script() -> CardScripts {
    let base = Script::default();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

// #45 Deft Duelist (SPEC §8.2, §4.1, §4.2, §4.4; R6, R49, R63).
// R6: "switch then attack" works only for a unit that starts in Defense; the engine's rule tests own the
// rest (`crates/engine/tests/rules/combat_positions.rs`).
#[cfg(test)]
mod tests {
    use super::{ID, script};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn def() -> CardDef {
        crate::register_all();
        crate::card_def(ID)
    }

    /// Deft Duelist in hand, an enemy hero to hit; #21 Hinder keeps the turn alive (R82).
    fn from_hand(radiant_duelist: bool) -> Scenario {
        scenario(json!({
            "seed": "deft-duelist",
            "p1": { "hand": [{ "def": "core-045", "radiant": radiant_duelist }, "core-021"] },
            "p2": { "health": 30 },
        }))
    }

    fn in_defense(def: &str, radiant_unit: bool) -> Scenario {
        scenario(json!({
            "seed": "deft-duelist",
            "p1": {
                "hand": ["core-021"],
                "field": [{ "def": def, "radiant": radiant_unit, "position": "DEF", "lane": 1 }],
            },
            "p2": { "health": 30 },
        }))
    }

    fn position_at(s: &Scenario, player: PlayerId, lane: i32) -> Option<Position> {
        s.unit(player, lane).and_then(|card| card.position)
    }

    /// The legacy `deftDuelist` flag is read nowhere (SURFACE §7.2) and is absent from a face's flags.
    fn has_deft_duelist_flag(face: &Script) -> bool {
        serde_json::to_value(face.flags()).unwrap().get("deftDuelist").is_some()
    }

    mod base {
        use super::*;

        #[test]
        fn r49_the_two_exertions_are_the_deft_keyword_on_both_faces_which_combat_reads() {
            let scripts = script();
            assert!(!has_deft_duelist_flag(&scripts.base));
            assert!(!has_deft_duelist_flag(&scripts.radiant));
            let def = def();
            assert_eq!(
                serde_json::to_value(&def.base.keywords).unwrap(),
                json!([{ "kind": "Charge" }, { "kind": "Deft" }]),
            );
            assert_eq!(
                serde_json::to_value(&def.radiant.keywords).unwrap(),
                json!([{ "kind": "Charge" }, { "kind": "Armor", "n": 1 }, { "kind": "Deft" }]),
            );
        }

        #[test]
        fn s6_1_charge_lets_it_attack_the_enemy_hero_on_its_summon_turn() {
            let mut s = from_hand(false);
            s.play("core-045", json!({ "zone": 1 }));
            s.attack("core-045", "hero");

            s.expect_health(PlayerId::P2, 26);
        }

        #[test]
        fn r49_attacks_and_then_switches_position_in_the_same_turn() {
            let mut s = from_hand(false);
            s.play("core-045", json!({ "zone": 1 }));
            s.attack("core-045", "hero");
            s.switch_position("core-045");

            s.expect_health(PlayerId::P2, 26);
            assert_eq!(position_at(&s, PlayerId::P1, 1), Some(Position::Def));
            s.expect_events(json!(["cardPlayed", "attackDeclared", "positionSwitched"]));
        }

        #[test]
        fn r49_r6_switches_position_and_then_attacks_in_the_same_turn_which_r6_forbids_every_other_unit() {
            let mut s = in_defense("core-045", false);
            s.switch_position("core-045");
            s.attack("core-045", "hero");

            assert_eq!(position_at(&s, PlayerId::P1, 1), Some(Position::Atk));
            s.expect_health(PlayerId::P2, 26);
            s.expect_events(json!(["positionSwitched", "attackDeclared"]));
        }

        #[test]
        fn s8_2_the_base_stats_are_4_3() {
            let mut s = from_hand(false);
            s.play("core-045", json!({ "zone": 1 }));

            s.expect_stats("core-045", json!({ "attack": 4, "health": 3, "maxHealth": 3 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn s8_2_the_radiant_stats_are_8_6_and_charge_still_lets_it_hit_the_hero_on_its_summon_turn() {
            let mut s = from_hand(true);
            s.play("core-045", json!({ "zone": 1 }));
            s.attack("core-045", "hero");

            s.expect_stats("core-045", json!({ "attack": 8, "health": 6, "maxHealth": 6 }));
            s.expect_health(PlayerId::P2, 22);
        }

        #[test]
        fn r49_same_the_radiant_face_also_attacks_and_then_switches_in_one_turn() {
            let mut s = from_hand(true);
            s.play("core-045", json!({ "zone": 1 }));
            s.attack("core-045", "hero");
            s.switch_position("core-045");

            assert_eq!(position_at(&s, PlayerId::P1, 1), Some(Position::Def));
            s.expect_health(PlayerId::P2, 22);
        }

        #[test]
        fn r49_same_and_switches_and_then_attacks_in_one_turn() {
            let mut s = in_defense("core-045", true);
            s.switch_position("core-045");
            s.attack("core-045", "hero");

            assert_eq!(position_at(&s, PlayerId::P1, 1), Some(Position::Atk));
            s.expect_health(PlayerId::P2, 22);
        }

        #[test]
        fn r63_armor_1_reduces_an_incoming_1_damage_hit_to_nothing_so_no_damage_lands() {
            let mut s = scenario(json!({
                "seed": "deft-duelist",
                "p1": {
                    "hand": ["core-021"],
                    "field": [{ "def": "core-045", "radiant": true, "lane": 1 }],
                    "health": 30,
                },
                "p2": {
                    "hand": ["core-021"],
                    "field": [{ "def": "core-t-felinor", "lane": 1 }],
                    "health": 30,
                },
            }));
            s.end_turn();
            s.attack("core-t-felinor", "core-045");

            // 1 − Armor 1 = 0, and R63 makes a hit that is 0 after Armor a non-event.
            s.expect_stats("core-045", json!({ "attack": 8, "health": 6, "maxHealth": 6 }));
            // The 8 it strikes back with kills the 1/1 token, which ceases to exist (R11).
            assert!(s.unit(PlayerId::P2, 1).is_none());
        }
    }
}
