//! #12 Duplicating Felinors (SPEC §8.1, R78).
//! The Radiant face runs the same text (§8), so its copy is Radiant too (R275). R57: the copy keeps the
//! radiant flag, buffs, granted keywords, Vanilla state and `statsOverride`, resets damage, exertion and
//! counters, and takes this turn as `summonedTurn` (§4.1); R64 places it or it fizzles silently. Copies
//! fire no Cry (R1, §6.2), so the chain ends.

use jackioh_engine::effects::summon_copy;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-012";

/// `{ of: "self" }` names the source without touching state.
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

    /// Lanes 1 to 5 as def ids, `None` for an empty zone.
    fn row(s: &Scenario, player: PlayerId) -> Vec<Option<String>> {
        (1..=5).map(|lane| s.unit(player, lane).map(|unit| unit.def_id)).collect()
    }

    fn lane(s: &Scenario, player: PlayerId, at: i32) -> CardInstance {
        match s.unit(player, at) {
            Some(unit) => unit,
            None => panic!("no unit in {player} lane {at}"),
        }
    }

    /// `["core-008", null, …]` as the row's Rust shape.
    fn row_ids(row: &[Option<&str>]) -> Vec<Option<String>> {
        row.iter().map(|id| id.map(str::to_string)).collect()
    }

    /// HARNESS GAP: layer-4 buffs and damage, seeded on the hand instance.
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
                    // Lanes 1 and 3 taken: the copy takes 4, "leftmost free", never "adjacent" (§3.1).
                    "p1": {
                        "field": [
                            { "def": "core-008", "lane": 1 },
                            { "def": "core-020", "lane": 3 }
                        ],
                        "hand": ["core-012", "core-005"],
                        "library": ["core-005"]
                    }
                }));

                s.play("core-012", json!({}));

                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("core-008"), Some("core-012"), Some("core-020"), Some("core-012"), None])
                );
            }

            #[test]
            fn r1_the_copy_s_cry_does_not_fire_so_exactly_one_copy_is_made() {
                let mut s = scenario(json!({ "p1": { "hand": ["core-012", "core-005"], "library": ["core-005"] } }));

                s.play("core-012", json!({}));

                // Two bodies: the copy is a summon, which fires no Cry (§6.2).
                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("core-012"), Some("core-012"), None, None, None])
                );
            }

            #[test]
            fn r57_copies_buffs_and_does_not_copy_damage_exertion_or_counters() {
                let mut s = scenario(json!({ "p1": { "hand": ["core-012", "core-005"], "library": ["core-005"] } }));
                let felinors = s.card("core-012").id.clone();
                seed_history(&mut s, &felinors, 2, 2, 3);

                s.play("core-012", json!({}));

                // Printed 3/4 plus +2/+2, three damage still on it.
                let original = lane(&s, PlayerId::P1, 1);
                s.expect_stats(&original, json!({ "attack": 5, "health": 3, "maxHealth": 6 }));
                // The same buff, no damage.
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
                        "hand": ["core-012", "core-005"],
                        "library": ["core-005"]
                    }
                }));

                s.play("core-012", json!({}));

                // The Felinors took the last zone, so the copy fizzled silently.
                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("core-008"), Some("core-008"), Some("core-008"), Some("core-008"), Some("core-012")])
                );
            }
        }

        mod radiant {
            use super::*;

            fn radiant_hand() -> Value {
                json!([{ "def": "core-012", "radiant": true }, "core-005"])
            }

            #[test]
            fn r275_r57_the_radiant_body_is_a_6_8_and_so_is_its_copy_which_keeps_the_radiant_flag() {
                let mut s = scenario(json!({ "p1": { "hand": radiant_hand(), "library": ["core-005"] } }));

                s.play("core-012", json!({}));

                assert_eq!(
                    row(&s, PlayerId::P1),
                    row_ids(&[Some("core-012"), Some("core-012"), None, None, None])
                );
                let first = lane(&s, PlayerId::P1, 1);
                let second = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&first, json!({ "attack": 6, "health": 8, "maxHealth": 8 }));
                s.expect_stats(&second, json!({ "attack": 6, "health": 8, "maxHealth": 8 }));
                assert!(first.radiant);
                assert!(second.radiant);
                assert_ne!(second.id, first.id);
            }
        }
    }
}
