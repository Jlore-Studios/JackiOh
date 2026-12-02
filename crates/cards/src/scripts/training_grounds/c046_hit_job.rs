//! SPEC §8.11 Training Grounds #46 Legacy: Hit Job (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #16's code (SPEC §8.1, §8.3), not a re-export. Destroy only marks the card (§6.3); §4.5 step 1
//! collects it at the next state check, where R46's Indestructible ignores it; both destroys share one
//! effect list, so target and neighbours die together (R59). The target arrives in `ctx.targets` (R81);
//! adjacency is N-1 and N+1 on the same side and row (§3.1, §8 Conventions); a missing target or neighbour fizzles.

use jackioh_engine::effects::{destroy, destroy_adjacent_to};
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-046";

/// R81: "target" with no narrowing is any unit on either side, picked with the `play`. `min: 1` on an
/// empty board is R90: the play stays legal and the spell fizzles (§8).
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))]
}

pub fn script() -> CardScripts {
    let base = Script {
        targets: targets(),
        cry: Some(hook(|_ctx| vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))])),
        ..Script::default()
    };
    let radiant = Script {
        targets: targets(),
        cry: Some(hook(|_ctx| {
            vec![
                destroy(json_as(json!({ "target": { "of": "chosen" } }))),
                destroy_adjacent_to(json_as(json!({ "target": { "of": "chosen" } }))),
            ]
        })),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// Sets the radiant flag on the hand instance, as §5.2's `set_radiant` leaves it (R60).
    fn make_radiant<'a>(s: &'a mut Scenario, card: &str) -> &'a mut Scenario {
        let id = s.card(card).id.clone();
        match find_instance_mut(s.state_mut(), &id) {
            Some(instance) => instance.radiant = true,
            None => panic!("no instance {id}"),
        }
        s
    }

    mod n16_hit_job_base {
        use super::*;

        #[test]
        fn destroys_the_target_unit() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046", "core-010"], "mana": 4 },
                "p2": { "field": ["core-019"] }
            }));
            let victim = s.unit_at(PlayerId::P2, 1);

            s.play("traininggrounds-046", json!({ "targets": pick::instance(&victim) }));

            s.expect_in_zone(&victim, "graveyard");
            assert!(s.unit(PlayerId::P2, 1).is_none());
            s.expect_events(json!(["cardPlayed", "destroyed", "enteredGraveyard"]));
        }

        #[test]
        fn r46_an_indestructible_unit_ignores_the_destroy_mark_and_survives() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046", "core-010"], "mana": 4 },
                "p2": { "field": ["core-066"] }
            }));
            let survivor = s.unit_at(PlayerId::P2, 1);

            s.play("traininggrounds-046", json!({ "targets": pick::instance(&survivor) }));

            s.expect_in_zone(&survivor, "field");
            s.expect_stats(&survivor, json!({ "attack": 10, "health": 10, "maxHealth": 10 }));
        }

        #[test]
        fn destroys_an_ally_as_readily_as_an_enemy_target_unit_is_narrowed_to_neither_side() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046", "core-010"], "field": ["core-012"], "mana": 4 },
                "p2": { "field": ["core-019"] }
            }));
            let mine = s.unit_at(PlayerId::P1, 1);

            s.play("traininggrounds-046", json!({ "targets": pick::instance(&mine) }));

            s.expect_in_zone(&mine, "graveyard");
            s.expect_in_zone("core-019", "field");
        }

        #[test]
        fn fizzles_with_no_unit_on_the_board_and_the_spell_still_counts_as_played_s8_conventions() {
            let mut s = scenario(json!({ "p1": { "hand": ["traininggrounds-046", "core-010"], "mana": 4 }, "p2": {} }));

            s.play("traininggrounds-046", json!({}));

            s.expect_in_zone("traininggrounds-046", "graveyard");
            s.expect_mana(PlayerId::P1, 1);
            s.expect_events(json!(["cardPlayed"]));
        }
    }

    mod n16_hit_job_radiant {
        use super::*;

        #[test]
        fn s3_1_also_destroys_the_units_adjacent_to_the_target_on_its_own_side() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046"], "field": ["core-011", "core-025", "core-012"], "mana": 4 },
                "p2": { "field": ["core-002", "core-019", "core-020", "core-008"] }
            }));
            make_radiant(&mut s, "traininggrounds-046");
            let left = s.unit_at(PlayerId::P2, 1);
            let target = s.unit_at(PlayerId::P2, 2);
            let right = s.unit_at(PlayerId::P2, 3);
            let far = s.unit_at(PlayerId::P2, 4);

            s.play("traininggrounds-046", json!({ "targets": pick::instance(&target) }));

            s.expect_in_zone(&target, "graveyard");
            s.expect_in_zone(&left, "graveyard");
            s.expect_in_zone(&right, "graveyard");
            s.expect_in_zone(&far, "field");
            // R59: one effect, one state check, so all three deaths land together.
            s.expect_events(json!(["destroyed", "destroyed", "destroyed"]));
        }

        #[test]
        fn s3_1_never_reaches_across_the_center_line() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046"], "field": ["core-011", "core-025", "core-012"], "mana": 4 },
                "p2": { "field": ["core-002", "core-019", "core-020"] }
            }));
            make_radiant(&mut s, "traininggrounds-046");
            let across_left = s.unit_at(PlayerId::P1, 1);
            let across_target = s.unit_at(PlayerId::P1, 2);
            let across_right = s.unit_at(PlayerId::P1, 3);

            let target = s.unit_at(PlayerId::P2, 2);
            s.play("traininggrounds-046", json!({ "targets": pick::instance(&target) }));

                // Target's lane and its neighbours across the line: untouched.
            s.expect_in_zone(&across_left, "field");
            s.expect_in_zone(&across_target, "field");
            s.expect_in_zone(&across_right, "field");
        }

        #[test]
        fn r46_spares_an_indestructible_neighbour_and_kills_the_rest() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046"], "mana": 4 },
                "p2": { "field": [{ "def": "core-025", "radiant": true }, "core-019", "core-012"] }
            }));
            make_radiant(&mut s, "traininggrounds-046");
            let indestructible = s.unit_at(PlayerId::P2, 1);
            let target = s.unit_at(PlayerId::P2, 2);
            let neighbour = s.unit_at(PlayerId::P2, 3);

            s.play("traininggrounds-046", json!({ "targets": pick::instance(&target) }));

            s.expect_in_zone(&indestructible, "field");
            s.expect_in_zone(&target, "graveyard");
            s.expect_in_zone(&neighbour, "graveyard");
        }

        #[test]
        fn s3_1_on_its_side_cuts_both_ways_an_ally_target_takes_your_own_neighbours_with_it() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046"], "field": ["core-011", "core-025", "core-012"], "mana": 4 },
                "p2": { "field": ["core-002", "core-019", "core-020"] }
            }));
            make_radiant(&mut s, "traininggrounds-046");
            let my_left = s.unit_at(PlayerId::P1, 1);
            let my_target = s.unit_at(PlayerId::P1, 2);
            let my_right = s.unit_at(PlayerId::P1, 3);
            let theirs = s.unit_at(PlayerId::P2, 2);

            s.play("traininggrounds-046", json!({ "targets": pick::instance(&my_target) }));

            s.expect_in_zone(&my_target, "graveyard");
            s.expect_in_zone(&my_left, "graveyard");
            s.expect_in_zone(&my_right, "graveyard");
            s.expect_in_zone(&theirs, "field");
        }

        #[test]
        fn kills_the_target_alone_when_its_neighbouring_lanes_are_empty() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-046", "core-010"], "mana": 4 },
                "p2": { "field": [{ "def": "core-019", "lane": 3 }] }
            }));
            make_radiant(&mut s, "traininggrounds-046");
            let target = s.unit_at(PlayerId::P2, 3);

            s.play("traininggrounds-046", json!({ "targets": pick::instance(&target) }));

            s.expect_in_zone(&target, "graveyard");
        }
    }

    /// R2195003: plays exactly as core-016 on both faces; the Radiant face also destroys the neighbours.
    #[test]
    fn r2195003_plays_exactly_as_core_016() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-016",
                super::ID,
                |id| json!({ "p1": { "hand": [{ "def": id, "radiant": radiant }] }, "p2": { "field": ["core-025", "core-008", "core-020"] } }),
                |s, id| {
                    let t = s.unit(PlayerId::P2, 2).expect("setup: p2's middle Unit").id.clone();
                    s.play(id, json!({ "targets": [{ "pick": "instance", "instanceId": t }] }));
                },
            );
        }
    }
}
