//! SPEC §8.11 Training Grounds #44 Legacy: Duplicating Felinors (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #12's code (SPEC §8.1), not a re-export, so a later Core patch does not move it.
//! The Cry is the engine's `summon_copy` (R57, R64, R78, R275, §8, §6.2, §4.1, R1): the copy keeps the
//! Radiant flag and buffs, not damage, takes the leftmost free zone, fires no Cry, and fizzles on a full row.
//! A card file may not rebuild instance state (CLAUDE.md rule 5), hence a verb.

use jackioh_engine::effects::summon_copy;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-044";

/// `{ of: "self" }` names the Cry's own instance as the source; both faces run this.
fn cry() -> Hook {
    hook(|_ctx| vec![summon_copy(json_as(json!({ "of": { "of": "self" }, "player": "self" })))])
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(cry()),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(cry()),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn row(s: &Scenario, player: PlayerId) -> Vec<Option<String>> {
        (1..=5).map(|lane| s.unit(player, lane).map(|unit| unit.def_id)).collect()
    }

    fn lane(s: &Scenario, player: PlayerId, at: i32) -> CardInstance {
        match s.unit(player, at) {
            Some(unit) => unit,
            None => panic!("no unit in {player} lane {at}"),
        }
    }

    fn row_ids(row: &[Option<&str>]) -> Vec<Option<String>> {
        row.iter().map(|id| id.map(str::to_string)).collect()
    }

    /// Seeds layer-4 buffs and damage on the hand instance (harness gap).
    fn seed_history(s: &mut Scenario, id: &str, attack: i32, health: i32, damage: i32) {
        match find_instance_mut(s.state_mut(), id) {
            Some(felinors) => {
                felinors.buffs.attack = attack;
                felinors.buffs.health = health;
                felinors.damage = damage;
            }
            None => panic!("no instance {id}"),
        }
    }

    mod n12_duplicating_felinors {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r64_puts_the_copy_in_the_leftmost_free_unit_zone_not_the_lane_next_to_it() {
                let mut s = scenario(json!({
                    // Lanes 1 and 3 taken: the Felinors takes 2 and its copy 4, "leftmost free" (§3.1).
                    "p1": {
                        "field": [
                            { "def": "core-008", "lane": 1 },
                            { "def": "core-020", "lane": 3 }
                        ],
                        "hand": ["traininggrounds-044", "core-005"],
                        "library": ["core-005"]
                    }
                }));

                s.play("traininggrounds-044", json!({}));

                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("core-008"), Some("traininggrounds-044"), Some("core-020"), Some("traininggrounds-044"), None])
                );
            }

            #[test]
            fn r1_the_copy_s_cry_does_not_fire_so_exactly_one_copy_is_made() {
                let mut s = scenario(json!({ "p1": { "hand": ["traininggrounds-044", "core-005"], "library": ["core-005"] } }));

                s.play("traininggrounds-044", json!({}));

                // A summon fires no Cry (§6.2): two bodies, not a full board.
                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("traininggrounds-044"), Some("traininggrounds-044"), None, None, None])
                );
            }

            #[test]
            fn r57_copies_buffs_and_does_not_copy_damage_exertion_or_counters() {
                let mut s = scenario(json!({ "p1": { "hand": ["traininggrounds-044", "core-005"], "library": ["core-005"] } }));
                let felinors = s.card("traininggrounds-044").id.clone();
                seed_history(&mut s, &felinors, 2, 2, 3);

                s.play("traininggrounds-044", json!({}));

                let original = lane(&s, PlayerId::P1, 1);
                s.expect_stats(&original, json!({ "attack": 5, "health": 3, "maxHealth": 6 }));
                let copy = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&copy, json!({ "attack": 5, "health": 6, "maxHealth": 6 }));
                assert_eq!(copy.damage, 0);
                assert_eq!(copy.exertion, Exertion::default());
                assert_ne!(copy.id, felinors);
            }

            #[test]
            fn r64_makes_no_copy_when_the_board_is_full() {
                let mut s = scenario(json!({
                    "p1": {
                        "field": ["core-008", "core-008", "core-008", "core-008"],
                        "hand": ["traininggrounds-044", "core-005"],
                        "library": ["core-005"]
                    }
                }));

                s.play("traininggrounds-044", json!({}));

                // The Felinors took the last zone, so the copy fizzled silently.
                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("core-008"), Some("core-008"), Some("core-008"), Some("core-008"), Some("traininggrounds-044")])
                );
            }
        }

        mod radiant {
            use super::*;

            fn radiant_hand() -> Value {
                json!([{ "def": "traininggrounds-044", "radiant": true }, "core-005"])
            }

            #[test]
            fn r275_r57_the_radiant_body_is_a_6_8_and_so_is_its_copy_which_keeps_the_radiant_flag() {
                let mut s = scenario(json!({ "p1": { "hand": radiant_hand(), "library": ["core-005"] } }));

                s.play("traininggrounds-044", json!({}));

                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("traininggrounds-044"), Some("traininggrounds-044"), None, None, None])
                );
                let first = lane(&s, PlayerId::P1, 1);
                let second = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&first, json!({ "attack": 6, "health": 8, "maxHealth": 8 }));
                s.expect_stats(&second, json!({ "attack": 6, "health": 8, "maxHealth": 8 }));
                assert!(first.radiant);
                assert!(second.radiant);
                assert_ne!(second.id, first.id);
            }

            #[test]
            fn r1_the_radiant_copy_s_cry_does_not_fire_either() {
                let mut s = scenario(json!({ "p1": { "hand": radiant_hand(), "library": ["core-005"] } }));

                s.play("traininggrounds-044", json!({}));

                assert_eq!(
                    row(&s, PlayerId::P1)
                        .iter()
                        .filter(|def_id| def_id.as_deref() == Some("traininggrounds-044"))
                        .count(),
                    2
                );
            }

            #[test]
            fn r57_the_radiant_copy_keeps_buffs_and_not_damage_on_the_6_8_face() {
                let mut s = scenario(json!({ "p1": { "hand": radiant_hand(), "library": ["core-005"] } }));
                let felinors = s.card("traininggrounds-044").id.clone();
                seed_history(&mut s, &felinors, 1, 1, 4);

                s.play("traininggrounds-044", json!({}));

                let original = lane(&s, PlayerId::P1, 1);
                let copy = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&original, json!({ "attack": 7, "health": 5, "maxHealth": 9 }));
                s.expect_stats(&copy, json!({ "attack": 7, "health": 9, "maxHealth": 9 }));
            }

            #[test]
            fn r64_the_radiant_face_makes_no_copy_on_a_full_board_either() {
                let mut s = scenario(json!({
                    "p1": {
                        "field": ["core-008", "core-008", "core-008", "core-008"],
                        "hand": radiant_hand(),
                        "library": ["core-005"]
                    }
                }));

                s.play("traininggrounds-044", json!({}));

                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("core-008"), Some("core-008"), Some("core-008"), Some("core-008"), Some("traininggrounds-044")])
                );
            }
        }
    }

    /// R2195003: plays exactly as core-012 on both faces.
    #[test]
    fn r2195003_plays_exactly_as_core_012() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-012",
                super::ID,
                |id| json!({ "p1": { "hand": [{ "def": id, "radiant": radiant }] } }),
                |s, id| {
                    s.play(id, json!({}));
                },
            );
        }
    }
}
