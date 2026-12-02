//! SPEC §8.11 Training Grounds #48 Legacy: Jlockeed Shredder-10 (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #13's code (SPEC §8.1, §8 Conventions, §2.4, §2.5), not a re-export. R51: every enemy unit
//! and the hero, one damage instance each, through §4.4's pipeline. R59: `damage_all` is one effect and
//! `end_turn` runs `state_check` after each end-of-turn hook, so a unit the first hit kills stays while the rest land.

use jackioh_engine::effects::damage_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-048";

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

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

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
                "field": [{ "def": "traininggrounds-048", "radiant": radiant }],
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
                s.expect_stats("core-008", json!({ "health": 2, "maxHealth": 4 })); // Mr. Vanilla took 2
                s.expect_health(PlayerId::P2, 28);
                s.expect_health(PlayerId::P1, 30); // "each ENEMY unit and the enemy hero": nothing of its own
            }

            #[test]
            fn r51_lands_one_separate_damage_instance_per_target_the_hero_last() {
                crate::register_all();
                let mut s = shredder_board(false);

                s.end_turn();

                // Three instances, not one area effect.
                assert_eq!(hits(&s).iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![2, 2, 2]);
                assert_eq!(hits(&s).get(2).map(|hit| hit.0.as_str()), Some("hero-p2"));
            }

            #[test]
            fn r59_kills_land_before_anything_dies_the_state_check_runs_after_the_whole_hook() {
                crate::register_all();
                let mut s = shredder_board(false);

                s.end_turn();

                // Lane 1 died on the first hit, yet the rest still landed: no state check between them (R59).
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
                    "p2": { "field": ["traininggrounds-048"], "hand": ["core-005"], "library": ["core-005"] }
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
        fn issue_5347_costs_4_and_enters_as_a_6_8_and_radiant_a_12_16() {
            for (radiant, attack, health, amount) in [(false, 6, 8, 2), (true, 12, 16, 4)] {
                let mut s = scenario(json!({
                    "p1": {
                        "mana": 4,
                        "hand": [{ "def": "traininggrounds-048", "radiant": radiant }, "core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.play("traininggrounds-048", json!({}));
                s.expect_mana(PlayerId::P1, 0);
                s.expect_stats("traininggrounds-048", json!({ "attack": attack, "health": health, "maxHealth": health }));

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
                    crate::upgrade_number(&mut s, "traininggrounds-048", "damage")
                } else {
                    crate::degrade_number(&mut s, "traininggrounds-048", "damage")
                };
                assert_eq!(moved, amount);
                s.end_turn();
                s.expect_health(PlayerId::P2, 30 - amount);
            }
        }
    }

    /// R2195003: plays exactly as core-013 on both faces.
    #[test]
    fn r2195003_plays_exactly_as_core_013() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-013",
                super::ID,
                |id| json!({ "p1": { "field": [{ "def": id, "radiant": radiant }] }, "p2": { "field": ["core-025", "core-008"] } }),
                |s, _id| {
                    s.end_turn();
                    s.end_turn();
                },
            );
        }
    }
}
