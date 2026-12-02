//! SPEC §8.11 Training Grounds #47 Legacy: Midrange Menace (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #19's code (SPEC §8.1, §8 Conventions, §4), not a re-export. Taunt and Immutable are PRINTED
//! in the catalog and applied by §10.4's layers, so a re-grant would double them. "End of turn" is the
//! controller's own (§6.2); "heal to full" is §6.3's Heal with `toFull` (R78, §10.8).

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-047";

/// A fresh Script per face so neither can be mutated into the other.
fn menace() -> Script {
    Script {
        end_of_turn: Some(hook(|_ctx| {
            vec![heal(json_as(json!({ "target": { "of": "self" }, "toFull": true })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: menace(),
        radiant: menace(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    fn keywords_of(s: &Scenario, player: PlayerId, lane: usize) -> Vec<String> {
        let view = s.view(player);
        let side = if view.you.player == player { &view.you } else { &view.opponent };
        let unit = match side.units.get(lane - 1) {
            Some(Some(unit)) => unit,
            _ => panic!("no unit in {player} unit lane {lane}"),
        };
        unit.keywords
            .iter()
            .map(|keyword| keyword.kind().as_str().to_string())
            .collect()
    }

    mod n19_midrange_menace_base {
        use super::*;

        #[test]
        fn is_a_printed_9_9_with_taunt_and_without_immutable() {
            let mut s = scenario(json!({ "p1": { "field": ["traininggrounds-047"] }, "p2": { "field": ["core-012"] } }));

            s.expect_stats("traininggrounds-047", json!({ "attack": 9, "health": 9, "maxHealth": 9 }));
            assert!(keywords_of(&s, P1, 1).contains(&"Taunt".to_string()));
            assert!(!keywords_of(&s, P1, 1).contains(&"Immutable".to_string()));
        }

        #[test]
        fn s4_2_step_3_taunt_is_enforced_the_enemy_hero_cannot_be_attacked_while_it_stands() {
            let mut s = scenario(json!({ "p1": { "field": ["core-011"] }, "p2": { "field": ["traininggrounds-047"] } }));

            s.expect_refused_with(|s| s.attack("core-011", "hero"), "Taunt");
            s.expect_health(P2, 30);

            // The refusal left the state untouched (§9.3): the attacker may still take the Taunt unit.
            s.attack("core-011", "traininggrounds-047");
            s.expect_stats("traininggrounds-047", json!({ "health": 6 }));
        }

        #[test]
        fn heals_to_full_at_its_own_end_of_turn_removing_all_damage() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": "traininggrounds-047", "damage": 5 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));
            s.expect_stats("traininggrounds-047", json!({ "health": 4, "maxHealth": 9 }));

            s.end_turn();

            s.expect_stats("traininggrounds-047", json!({ "health": 9, "maxHealth": 9 }));
            s.expect_events(json!(["healed"]));
        }

        #[test]
        fn s6_2_does_not_heal_at_the_opponent_s_end_of_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "traininggrounds-047", "damage": 5 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));

            s.end_turn(); // p2's end of turn: an end-of-turn hook fires for its own controller only

            s.expect_stats("traininggrounds-047", json!({ "health": 4 }));
        }

        #[test]
        fn heals_nothing_when_it_is_undamaged_and_never_raises_max_health() {
            let mut s = scenario(json!({
                "p1": { "field": ["traininggrounds-047"], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));

            s.end_turn();

            s.expect_stats("traininggrounds-047", json!({ "health": 9, "maxHealth": 9 }));
        }
    }

    mod n19_midrange_menace_radiant {
        use super::*;

        #[test]
        fn r23_is_a_printed_18_18_with_taunt_and_immutable_the_keyword_that_refuses_sheepish() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": "traininggrounds-047", "radiant": true }] },
                "p2": { "field": ["core-012"] },
            }));

            s.expect_stats("traininggrounds-047", json!({ "attack": 18, "health": 18, "maxHealth": 18 }));
            let keywords = keywords_of(&s, P1, 1);
            for wanted in ["Taunt", "Immutable"] {
                assert!(keywords.contains(&wanted.to_string()), "{wanted} missing from {keywords:?}");
            }
        }

        /// Core #41 Sheepish fires on the Radiant snapshot, is consumed, and transforms nothing (R17, R23); the base face is turned into a Sheep.
        #[test]
        fn r23_sheepish_fires_on_the_radiant_face_and_transforms_nothing() {
            crate::register_all();
            for radiant in [true, false] {
                let mut s = scenario(json!({
                    "seed": "sheepish",
                    "p1": { "hand": [{ "def": "traininggrounds-047", "radiant": radiant }, "core-016"], "mana": 10 },
                    "p2": { "backrow": [{ "def": "core-041", "lane": 1 }] },
                }));
                s.play("traininggrounds-047", json!({ "zone": 1 }));

                assert!(s.events().iter().any(|event| matches!(event, GameEvent::TrapFired { .. })));
                s.expect_in_zone("core-041", "graveyard");
                let transformed = s.events().iter().any(|event| matches!(event, GameEvent::Transformed { .. }));
                let lane_1 = s.unit(P1, 1).map(|unit| unit.def_id);
                if radiant {
                    assert!(!transformed);
                    assert_eq!(lane_1.as_deref(), Some("traininggrounds-047"));
                } else {
                    assert!(transformed);
                    assert_eq!(lane_1.as_deref(), Some("core-t-sheep"));
                }
            }
        }

        #[test]
        fn s4_2_step_3_the_radiant_face_still_walls_the_hero_off() {
            let mut s = scenario(json!({
                "p1": { "field": ["core-011"] },
                "p2": { "field": [{ "def": "traininggrounds-047", "radiant": true }] },
            }));

            s.expect_refused_with(|s| s.attack("core-011", "hero"), "Taunt");
            s.expect_health(P2, 30);
        }

        #[test]
        fn same_the_radiant_face_heals_to_full_at_its_own_end_of_turn_too() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": "traininggrounds-047", "radiant": true, "damage": 10 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));
            s.expect_stats("traininggrounds-047", json!({ "health": 8, "maxHealth": 18 }));

            s.end_turn();

            s.expect_stats("traininggrounds-047", json!({ "health": 18, "maxHealth": 18 }));
        }

        #[test]
        fn s6_2_the_radiant_face_does_not_heal_at_the_opponent_s_end_of_turn_either() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "traininggrounds-047", "radiant": true, "damage": 10 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));

            s.end_turn();

            s.expect_stats("traininggrounds-047", json!({ "health": 8 }));
        }
    }

    // R4353001: the Radiant face's Immutable bars no targeting: Spells, Activates, Cries, all-Unit and random effects reach it.
    mod n19_midrange_menace_radiant_immutable {
        use super::*;

        const HIT_JOB: &str = "core-016"; // Hit Job: Destroy a Unit.
        const POSTDOC: &str = "core-061"; // Prejudiced Postdoc: Radiant Cry: summon a Vanilla copy of any unit.
        const WHIRLWIND: &str = "classicplus-021"; // Whirlwind: Pierce, deal 1 damage to all Units
        const SOUL_SHOT: &str = "classicplus-025"; // Soul Shot: Destroy a random enemy Unit.
        const PUNISH: &str = "classic-020"; // The Power to Punish: Activate, choose one, one mode destroys a Unit
        const DOOM: &str = "destroy a Unit at the start of your next turn";
        const FILLER: &str = "core-010";

        fn menace_board(p1: Value) -> Scenario {
            let mut p1 = p1;
            p1["library"] = json!([FILLER, FILLER]);
            p1["mana"] = json!(10);
            scenario(json!({
                "p1": p1,
                "p2": { "field": [{ "def": "traininggrounds-047", "radiant": true }, "core-012"], "library": [FILLER, FILLER] },
            }))
        }

        #[test]
        fn r4353001_a_units_cry_and_a_spell_may_both_target_it_and_the_spells_destroy_lands() {
            crate::register_all();
            let mut s = menace_board(json!({ "hand": [HIT_JOB, { "def": POSTDOC, "radiant": true }, FILLER] }));
            let menace = s.card("traininggrounds-047").id.clone();

            s.play(POSTDOC, json!({ "targets": pick::id(&menace) }));

            let copies = (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .filter(|unit| unit.def_id == "traininggrounds-047")
                .count();
            assert_eq!(copies, 1, "the Postdoc's Cry named it and copied it");
            s.expect_in_zone(&menace, "field");

            s.play(HIT_JOB, json!({ "targets": pick::id(&menace) }));
            s.expect_in_zone(&menace, "graveyard");
        }

        #[test]
        fn r4353001_its_own_controllers_spell_may_target_it_too() {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB, FILLER], "field": [{ "def": "traininggrounds-047", "radiant": true }], "library": [FILLER], "mana": 10 },
                "p2": { "library": [FILLER] },
            }));
            let menace = s.card("traininggrounds-047").id.clone();
            s.play(HIT_JOB, json!({ "targets": pick::id(&menace) }));
            s.expect_in_zone(&menace, "graveyard");
        }

        #[test]
        fn r4353001_an_effect_on_every_unit_reaches_it() {
            crate::register_all();
            let mut s = menace_board(json!({ "hand": [WHIRLWIND, FILLER] }));

            s.play(WHIRLWIND, json!({}));

            s.expect_stats("traininggrounds-047", json!({ "health": 17, "maxHealth": 18 }));
        }

        #[test]
        fn r4353001_a_random_pick_reaches_it() {
            let mut s = scenario(json!({
                "p1": { "hand": [SOUL_SHOT, FILLER], "library": [FILLER, FILLER], "mana": 10 },
                "p2": { "field": [{ "def": "traininggrounds-047", "radiant": true }], "library": [FILLER, FILLER] },
            }));
            let menace = s.card("traininggrounds-047").id.clone();

            s.play(SOUL_SHOT, json!({}));

            s.expect_in_zone(&menace, "graveyard");
        }

        #[test]
        fn r4353001_a_field_spells_activate_may_target_it_and_marks_it_for_its_destroy() {
            crate::register_all();
            let mut s = menace_board(json!({ "hand": [FILLER, FILLER], "backrow": [PUNISH] }));
            let menace = s.card("traininggrounds-047").id.clone();

            s.activate(PUNISH, json!({ "modes": [DOOM], "targets": pick::id(&menace) }));
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::Marked { instance_id, mark, .. } if *instance_id == menace && mark == "destroy"
            )));
        }
    }

    /// R2195003: plays exactly as core-019 on both faces.
    #[test]
    fn r2195003_plays_exactly_as_core_019() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-019",
                super::ID,
                |id| json!({ "p1": { "hand": [{ "def": id, "radiant": radiant }, "core-016"] }, "p2": { "field": ["core-025"] } }),
                |s, id| {
                    s.play(id, json!({}));
                    s.end_turn();
                    s.end_turn();
                },
            );
        }
    }
}
