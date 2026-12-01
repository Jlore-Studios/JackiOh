//! #19 Midrange Menace (SPEC §8.1).
//! Its keywords are printed, the Radiant's Immutable among them (§10.4, R23, R4353001, §8). The end of
//! turn (§6.2) heal removes all damage (§6.3, §4, R17, R78).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-019";

/// A fresh Script per face, so neither can be mutated into the other.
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

    /// §10.8: the view's keywords, which §10.4's layers computed.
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
            let mut s = scenario(json!({ "p1": { "field": ["core-019"] }, "p2": { "field": ["core-012"] } }));

            s.expect_stats("core-019", json!({ "attack": 9, "health": 9, "maxHealth": 9 }));
            assert!(keywords_of(&s, P1, 1).contains(&"Taunt".to_string()));
            assert!(!keywords_of(&s, P1, 1).contains(&"Immutable".to_string()));
        }

        #[test]
        fn s4_2_step_3_taunt_is_enforced_the_enemy_hero_cannot_be_attacked_while_it_stands() {
            let mut s = scenario(json!({ "p1": { "field": ["core-011"] }, "p2": { "field": ["core-019"] } }));

            s.expect_refused_with(|s| s.attack("core-011", "hero"), "Taunt");
            s.expect_health(P2, 30);

            // The refusal left the state untouched (§9.3), so the attacker may still take the Taunt unit.
            s.attack("core-011", "core-019");
            s.expect_stats("core-019", json!({ "health": 6 }));
        }

        #[test]
        fn heals_to_full_at_its_own_end_of_turn_removing_all_damage() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": "core-019", "damage": 5 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));
            s.expect_stats("core-019", json!({ "health": 4, "maxHealth": 9 }));

            s.end_turn();

            s.expect_stats("core-019", json!({ "health": 9, "maxHealth": 9 }));
            s.expect_events(json!(["healed"]));
        }

        #[test]
        fn s6_2_does_not_heal_at_the_opponent_s_end_of_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "core-019", "damage": 5 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));

            s.end_turn(); // p2's: an end-of-turn hook fires for its own controller only

            s.expect_stats("core-019", json!({ "health": 4 }));
        }
    }

    mod n19_midrange_menace_radiant {
        use super::*;

        #[test]
        fn r23_is_a_printed_18_18_with_taunt_and_immutable_the_keyword_that_refuses_sheepish() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": "core-019", "radiant": true }] },
                "p2": { "field": ["core-012"] },
            }));

            s.expect_stats("core-019", json!({ "attack": 18, "health": 18, "maxHealth": 18 }));
            let keywords = keywords_of(&s, P1, 1);
            for wanted in ["Taunt", "Immutable"] {
                assert!(keywords.contains(&wanted.to_string()), "{wanted} missing from {keywords:?}");
            }
        }

        #[test]
        fn s4_2_step_3_the_radiant_face_still_walls_the_hero_off() {
            let mut s = scenario(json!({
                "p1": { "field": ["core-011"] },
                "p2": { "field": [{ "def": "core-019", "radiant": true }] },
            }));

            s.expect_refused_with(|s| s.attack("core-011", "hero"), "Taunt");
            s.expect_health(P2, 30);
        }

        #[test]
        fn same_the_radiant_face_heals_to_full_at_its_own_end_of_turn_too() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": "core-019", "radiant": true, "damage": 10 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));
            s.expect_stats("core-019", json!({ "health": 8, "maxHealth": 18 }));

            s.end_turn();

            s.expect_stats("core-019", json!({ "health": 18, "maxHealth": 18 }));
        }

        #[test]
        fn s6_2_the_radiant_face_does_not_heal_at_the_opponent_s_end_of_turn_either() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": "core-019", "radiant": true, "damage": 10 }], "library": ["core-010"] },
                "p2": { "field": ["core-012"], "library": ["core-010"] },
            }));

            s.end_turn();

            s.expect_stats("core-019", json!({ "health": 8 }));
        }
    }

    // R4353001: Immutable bars no targeting: a Spell (its controller's own included), an Activate and a Cry
    // may all target it, and an every-Unit effect or a random pick reaches it.
    mod n19_midrange_menace_radiant_immutable {
        use super::*;

        const HIT_JOB: &str = "core-016"; // Hit Job
        const POSTDOC: &str = "core-061"; // Prejudiced Postdoc: its Radiant Cry copies any unit
        const WHIRLWIND: &str = "classicplus-021"; // Whirlwind: 1 to all Units
        const SOUL_SHOT: &str = "classicplus-025"; // Soul Shot: a random enemy Unit
        const PUNISH: &str = "classic-020"; // The Power to Punish: one mode destroys a Unit
        const DOOM: &str = "destroy a Unit at the start of your next turn";
        const FILLER: &str = "core-010";

        fn menace_board(p1: Value) -> Scenario {
            let mut p1 = p1;
            p1["library"] = json!([FILLER, FILLER]);
            p1["mana"] = json!(10);
            scenario(json!({
                "p1": p1,
                "p2": { "field": [{ "def": "core-019", "radiant": true }, "core-012"], "library": [FILLER, FILLER] },
            }))
        }

        #[test]
        fn r4353001_a_units_cry_and_a_spell_may_both_target_it_and_the_spells_destroy_lands() {
            crate::register_all();
            let mut s = menace_board(json!({ "hand": [HIT_JOB, { "def": POSTDOC, "radiant": true }, FILLER] }));
            let menace = s.card("core-019").id.clone();

            s.play(POSTDOC, json!({ "targets": pick::id(&menace) }));

            let copies = (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .filter(|unit| unit.def_id == "core-019")
                .count();
            assert_eq!(copies, 1, "the Postdoc's Cry named it and copied it");
            s.expect_in_zone(&menace, "field");

            // Immutable stops no destroy: Hit Job destroys it as any Unit.
            s.play(HIT_JOB, json!({ "targets": pick::id(&menace) }));
            s.expect_in_zone(&menace, "graveyard");
        }

        #[test]
        fn r4353001_an_effect_on_every_unit_reaches_it() {
            crate::register_all();
            let mut s = menace_board(json!({ "hand": [WHIRLWIND, FILLER] }));

            s.play(WHIRLWIND, json!({}));

            s.expect_stats("core-019", json!({ "health": 17, "maxHealth": 18 }));
        }

        #[test]
        fn r4353001_a_random_pick_reaches_it() {
            let mut s = scenario(json!({
                "p1": { "hand": [SOUL_SHOT, FILLER], "library": [FILLER, FILLER], "mana": 10 },
                "p2": { "field": [{ "def": "core-019", "radiant": true }], "library": [FILLER, FILLER] },
            }));
            let menace = s.card("core-019").id.clone();

            s.play(SOUL_SHOT, json!({}));

            s.expect_in_zone(&menace, "graveyard");
        }

        #[test]
        fn r4353001_a_field_spells_activate_may_target_it_and_marks_it_for_its_destroy() {
            crate::register_all();
            let mut s = menace_board(json!({ "hand": [FILLER, FILLER], "backrow": [PUNISH] }));
            let menace = s.card("core-019").id.clone();

            s.activate(PUNISH, json!({ "modes": [DOOM], "targets": pick::id(&menace) }));
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::Marked { instance_id, mark, .. } if *instance_id == menace && mark == "destroy"
            )));
        }
    }
}
