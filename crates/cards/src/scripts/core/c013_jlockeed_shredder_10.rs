//! #13 Jlockeed Shredder-10 (SPEC §8.1).
//! The Radiant face changes only the number (§8). R51: one damage instance per target, each meeting its
//! Armor, Divine Shield and Anti-oneshot cap (§4.4). R59: `damage_all` is one effect with no state check
//! between hits, so a unit the first hit kills stays while the rest land. `end_turn` scans only the
//! ending player's hooks, so no check here.

use jackioh_engine::effects::damage_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-013";

/// R51: one instance each, in one effect (R59).
fn shred(amount: i32) -> Effect {
    damage_all(json_as(json!({ "side": "enemy", "amount": amount, "heroes": true })))
}

/// The amount is the declared `damage` (R386).
pub fn script() -> CardScripts {
    let base = Script {
        end_of_turn: Some(hook(|ctx| vec![shred(param(&*ctx, "damage"))])),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// Each side holds a hand card (no auto-end) and a library card (no fatigue, §2.4, §2.5).
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// The last step's `damage` events as `(targetId, amount)`.
    fn hits(s: &Scenario) -> Vec<(String, i32)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Damage { target_id, amount, .. } => Some((target_id.clone(), *amount)),
                _ => None,
            })
            .collect()
    }

    fn shredder_board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": "core-013", "radiant": radiant }],
                "hand": ["core-005"],
                "library": ["core-005"]
            },
            "p2": {
                "field": ["core-020", "core-008"],
                "hand": ["core-005"],
                "library": ["core-005"]
            }
        }))
    }

    mod n13_jlockeed_shredder_10 {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r51_deals_2_to_every_enemy_unit_and_the_enemy_hero_at_its_controller_s_end_of_turn() {
                crate::register_all();
                let mut s = shredder_board(false);
                let pointmaster = s.card("core-020").clone();

                s.end_turn();

                s.expect_in_zone(&pointmaster, "graveyard"); // 6/1 took 2
                s.expect_stats("core-008", json!({ "health": 2, "maxHealth": 4 })); // took 2
                s.expect_health(PlayerId::P2, 28);
                s.expect_health(PlayerId::P1, 30); // nothing of its own
            }

            #[test]
            fn r51_lands_one_separate_damage_instance_per_target_the_hero_last() {
                crate::register_all();
                let mut s = shredder_board(false);

                s.end_turn();

                // Three instances: two units in lane order, then the hero.
                assert_eq!(hits(&s).iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![2, 2, 2]);
                assert_eq!(hits(&s).get(2).map(|hit| hit.0.as_str()), Some("hero-p2"));
            }

            #[test]
            fn r59_kills_land_before_anything_dies_the_state_check_runs_after_the_whole_hook() {
                crate::register_all();
                let mut s = shredder_board(false);

                s.end_turn();

                s.expect_events(json!(["damage", "damage", "damage", "destroyed"]));
                let types: Vec<GameEventType> = s.last_events().iter().map(|event| event.event_type()).collect();
                let first_destroyed = types.iter().position(|kind| *kind == GameEventType::Destroyed);
                let last_damage = types.iter().rposition(|kind| *kind == GameEventType::Damage);
                assert!(first_destroyed.is_some());
                assert!(last_damage.is_some());
                assert!(first_destroyed > last_damage);
            }

            #[test]
            fn does_nothing_on_the_opponent_s_end_of_turn_s6_2_its_controller_s_turn_alone() {
                let mut s = scenario(json!({
                    "p1": { "field": ["core-008"], "hand": ["core-005"], "library": ["core-005"] },
                    // The Shredder's controller is NOT ending a turn here.
                    "p2": { "field": ["core-013"], "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.end_turn();

                s.expect_health(PlayerId::P1, 30);
                s.expect_stats("core-008", json!({ "health": 4, "maxHealth": 4 }));
                assert_eq!(
                    s.events()
                        .iter()
                        .filter(|event| event.event_type() == GameEventType::Damage)
                        .count(),
                    0
                );
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r51_deals_4_to_every_enemy_unit_and_the_enemy_hero() {
                crate::register_all();
                let mut s = shredder_board(true);
                let pointmaster = s.card("core-020").clone();
                let vanilla = s.card("core-008").clone();

                s.end_turn();

                s.expect_in_zone(&pointmaster, "graveyard"); // 6/1
                s.expect_in_zone(&vanilla, "graveyard"); // 4/4, which 2 would have survived
                s.expect_health(PlayerId::P2, 26);
                assert_eq!(hits(&s).iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![4, 4, 4]);
            }
        }

        #[test]
        fn issue_3996_enters_as_a_4_6_and_radiant_an_8_12() {
            for (radiant, attack, health, amount) in [(false, 4, 6, 2), (true, 8, 12, 4)] {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [{ "def": "core-013", "radiant": radiant }, "core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.play("core-013", json!({}));
                s.expect_stats("core-013", json!({ "attack": attack, "health": health, "maxHealth": health }));

                s.end_turn();
                s.expect_health(PlayerId::P2, 30 - amount);
                assert_eq!(hits(&s).iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![amount]);
            }
        }

        #[test]
        fn r386_an_upgrade_deals_3_and_a_degrade_1() {
            for (upgrade, amount) in [(true, 3), (false, 1)] {
                crate::register_all();
                let mut s = shredder_board(false);
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "core-013", "damage")
                } else {
                    crate::degrade_number(&mut s, "core-013", "damage")
                };
                assert_eq!(moved, amount);
                s.end_turn();
                s.expect_health(PlayerId::P2, 30 - amount);
            }
        }
    }
}
