//! SPEC §8.11 Training Grounds #43 Legacy: Mr. Vanilla (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #8's code (SPEC §8.1), not a re-export, so a later Core patch does not move it. No text,
//! so both Scripts are empty; Transform, Vanilla and Fuse-onto reach it like any unit, and going Radiant
//! on the field swaps its stat layer in place, keeping damage (§5.2, §10.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-043";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = Script::default();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn keyword_kinds(s: &Scenario, card: &CardInstance) -> Vec<String> {
        s.stats(card)
            .keywords
            .iter()
            .map(|keyword| keyword.kind().as_str().to_string())
            .collect()
    }

    const FILLER: &str = "core-016"; // Hit Job: an inert hand and library card, so no turn auto-ends
    const MENACE: &str = "core-019"; // Midrange Menace: Taunt
    const GIGA: &str = "core-029"; // GIGA Glowy Jelly Bean

    mod n8_mr_vanilla_base {
        use super::*;

        #[test]
        fn enters_as_a_4_4_with_no_keywords_and_no_text_of_its_own() {
            let mut s = scenario(json!({
                "seed": "core-008-base",
                "p1": { "hand": ["traininggrounds-043"], "mana": 4 },
                "p2": { "field": ["core-020"] }
            }));

            s.play("traininggrounds-043", json!({}));

            s.expect_stats("traininggrounds-043", json!({ "attack": 4, "health": 4, "maxHealth": 4 }));
            let vanilla = s.card("traininggrounds-043").clone();
            assert_eq!(keyword_kinds(&s, &vanilla), Vec::<String>::new());
            // No text: the play emits itself and nothing else (announce is part of it, §10.5, R448).
            let types: Vec<&str> = s.last_events().iter().map(|event| event.event_type().as_str()).collect();
            assert_eq!(
                types,
                vec!["manaChanged", "cardAnnounced", "cardPlayed", "summoned", "cardResolved"]
            );
        }

        #[test]
        fn patch_v0_1_1_no_longer_immutable_so_sheepish_transforms_it_into_a_sheep_token() {
            let mut s = scenario(json!({
                "seed": "core-008-sheepish",
                "p1": { "hand": ["traininggrounds-043"], "mana": 4 },
                // #41 Sheepish (§8.2).
                "p2": { "backrow": ["core-041"], "field": ["core-020"] }
            }));
            let vanilla = s.card("traininggrounds-043").clone();

            s.play(&vanilla, json!({}));

            s.expect_in_zone(&vanilla, "gone");
            assert_eq!(
                s.unit(PlayerId::P1, 1).map(|unit| unit.def_id),
                Some("core-t-sheep".to_string())
            );
            s.expect_in_zone("core-041", "graveyard");
        }
    }

    mod n8_mr_vanilla_radiant {
        use super::*;

        #[test]
        fn r275_the_radiant_face_is_a_12_12_with_no_keywords_its_stats_are_its_whole_upgrade() {
            let mut s = scenario(json!({
                "seed": "core-008-radiant",
                "p1": { "hand": ["core-026", "traininggrounds-043"], "mana": 8 },
                "p2": { "field": ["core-020"] }
            }));
            let vanilla = s.card("traininggrounds-043").clone();

            s.play("core-026", json!({ "targets": [{ "pick": "instance", "instanceId": vanilla.id }] }));
            s.play(&vanilla, json!({}));

            s.expect_stats(&vanilla, json!({ "attack": 12, "health": 12, "maxHealth": 12 }));
            assert_eq!(keyword_kinds(&s, &vanilla), Vec::<String>::new());
        }

        #[test]
        fn s5_2_made_radiant_on_the_field_it_takes_the_12_12_face_at_once_and_keeps_its_damage() {
            let mut s = scenario(json!({
                "seed": "core-008-radiant-flip",
                // Radiant #29 costs 7: mana seeded above the refresh (§2.3).
                "p1": {
                    "hand": [{ "def": GIGA, "radiant": true }, FILLER],
                    "field": [{ "def": "traininggrounds-043", "damage": 3 }],
                    "mana": 7,
                    "library": [FILLER]
                },
                "p2": { "hand": [FILLER], "field": [MENACE], "library": [FILLER] }
            }));
            let vanilla = s.card("traininggrounds-043").clone();
            s.expect_stats(&vanilla, json!({ "attack": 4, "health": 1, "maxHealth": 4 }));

            s.play(GIGA, json!({}));

            assert!(s.card(&vanilla).radiant);
            s.expect_stats(&vanilla, json!({ "attack": 12, "health": 9, "maxHealth": 12 }));

            // The damage came along (R22): at 9 health it trades with #19's 9.
            s.end_turn();
            s.attack(MENACE, &vanilla);
            s.expect_in_zone(&vanilla, "graveyard");
            s.expect_in_zone(MENACE, "graveyard");
        }
    }

    /// R2195003: plays exactly as core-008 on both faces.
    #[test]
    fn r2195003_plays_exactly_as_core_008() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-008",
                super::ID,
                |id| json!({ "p1": { "hand": [{ "def": id, "radiant": radiant }] }, "p2": { "field": ["core-025"] } }),
                |s, id| {
                    s.play(id, json!({}));
                    s.end_turn();
                    s.end_turn();
                },
            );
        }
    }
}
