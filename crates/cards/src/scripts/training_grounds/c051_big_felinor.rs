//! SPEC §8.11 Training Grounds #51 Legacy: Big Felinor (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #43's code (SPEC §8.2, §8, R3139003), not a re-export. One effect (R59): `destroy` only
//! marks (§4.5 step 1, §6.3, R11) and the state check runs after the Cry's whole list (§10.3). `destroy_all`
//! marks every active unit its `BoardScope` matches (`side` relative to `ctx.controller`, `tags`/`notTags` read
//! §5 tags), so a card dormant under a Stack is not hit (R13). Indestructible is §4.5's business (R46, R69);
//! `notTags: ["Felinor"]` spares Big Felinor itself.

use jackioh_engine::effects::destroy_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-051";

fn big_felinor(side: &'static str) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![destroy_all(json_as(
                json!({ "side": side, "notTags": ["Felinor"] }),
            ))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: big_felinor("any"),
        radiant: big_felinor("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// #21 Hinder keeps the turn from auto-ending (R82); `radiant_felinor` flags the hand card Radiant.
    fn board(indestructible_enemy: bool, radiant_felinor: bool) -> Scenario {
        scenario(json!({
            "seed": "big-felinor",
            "p1": {
                "hand": [{ "def": "traininggrounds-051", "radiant": radiant_felinor }, "core-021"],
                "field": [
                    { "def": "core-020", "lane": 2 },
                    { "def": "core-t-felinor", "lane": 4 },
                ],
            },
            "p2": {
                "field": [
                    { "def": "core-012", "lane": 1 },
                    { "def": if indestructible_enemy { "core-066" } else { "core-025" }, "lane": 2 },
                ],
            },
        }))
    }

    fn def_at(s: &Scenario, player: PlayerId, lane: i32) -> Option<String> {
        s.unit(player, lane).map(|card| card.def_id)
    }

    mod base {
        use super::*;

        #[test]
        fn r59_destroys_every_non_felinor_unit_on_both_sides_in_one_state_check() {
            let mut s = board(false, false);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_in_zone("core-020", "graveyard");
            s.expect_in_zone("core-025", "graveyard");
            s.expect_events(json!(["cardPlayed", "destroyed", "destroyed"]));
            assert!(s.unit(PlayerId::P1, 2).is_none());
            assert!(s.unit(PlayerId::P2, 2).is_none());
        }

        #[test]
        fn spares_felinor_units_on_both_sides() {
            let mut s = board(false, false);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_in_zone("core-012", "field");
            s.expect_in_zone("core-t-felinor", "field");
            assert_eq!(def_at(&s, PlayerId::P2, 1).as_deref(), Some("core-012"));
            assert_eq!(def_at(&s, PlayerId::P1, 4).as_deref(), Some("core-t-felinor"));
        }

        #[test]
        fn issue_3136_spares_itself_because_big_felinor_is_felinor_tagged_and_it_stays_a_1_10() {
            let mut s = board(false, false);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_in_zone("traininggrounds-051", "field");
            s.expect_stats(
                "traininggrounds-051",
                json!({ "attack": 1, "health": 10, "maxHealth": 10 }),
            );
            assert_eq!(
                def_at(&s, PlayerId::P1, 3).as_deref(),
                Some("traininggrounds-051")
            );
        }

        #[test]
        fn r46_an_indestructible_non_felinor_ignores_the_destroy_mark_and_switches_to_attack_position() {
            // §4.5 step 1 leaves the Indestructible Rock on the field.
            let mut s = board(true, false);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_in_zone("core-066", "field");
            assert_eq!(
                s.unit(PlayerId::P2, 2).and_then(|card| card.position),
                Some(Position::Atk)
            );
            s.expect_in_zone("core-020", "graveyard");
        }

        #[test]
        fn s8_conventions_an_empty_target_set_fizzles_and_the_unit_still_enters_the_field() {
            let mut s = scenario(
                json!({ "seed": "big-felinor", "p1": { "hand": ["traininggrounds-051", "core-021"] } }),
            );
            s.play("traininggrounds-051", json!({ "zone": 1 }));

            s.expect_in_zone("traininggrounds-051", "field");
            s.expect_events(json!(["cardPlayed", "summoned"]));
            assert!(
                !s.events()
                    .iter()
                    .any(|event| event.event_type() == GameEventType::Destroyed)
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn s8_conventions_the_restated_clause_replaces_the_base_one_so_only_enemy_non_felinors_die() {
            let mut s = board(false, true);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_in_zone("core-025", "graveyard");
            s.expect_in_zone("core-020", "field");
            assert_eq!(def_at(&s, PlayerId::P1, 2).as_deref(), Some("core-020"));
        }

        #[test]
        fn issue_3136_still_spares_felinors_on_both_sides_and_itself_a_2_20() {
            let mut s = board(false, true);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_in_zone("core-012", "field");
            s.expect_in_zone("core-t-felinor", "field");
            s.expect_in_zone("traininggrounds-051", "field");
            s.expect_stats(
                "traininggrounds-051",
                json!({ "attack": 2, "health": 20, "maxHealth": 20 }),
            );
        }

        #[test]
        fn r59_the_one_enemy_death_is_still_the_single_state_check_after_the_whole_cry() {
            let mut s = board(false, true);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_events(json!(["cardPlayed", "destroyed"]));
            assert_eq!(
                s.events()
                    .iter()
                    .filter(|event| event.event_type() == GameEventType::Destroyed)
                    .count(),
                1,
            );
        }

        #[test]
        fn r46_an_indestructible_enemy_non_felinor_survives_the_radiant_face_too() {
            let mut s = board(true, true);
            s.play("traininggrounds-051", json!({ "zone": 3 }));

            s.expect_in_zone("core-066", "field");
            assert!(
                !s.events()
                    .iter()
                    .any(|event| event.event_type() == GameEventType::Destroyed)
            );
        }
    }

    /// R2195003, R3139003: its own copy: core-043 destroys 3 random non-Felinors since #3139, this card every one.
    #[test]
    fn r2195003_the_legacy_card_is_its_own_copy_and_no_longer_plays_as_core_043() {
        crate::register_all();
        let destroyed = |id: &str| {
            let mut s = scenario(json!({
                "p1": { "hand": [id] },
                "p2": { "field": ["core-008", "core-025", "core-019", "core-002"] }
            }));
            s.play(id, json!({ "zone": 3 }));
            s.events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Destroyed { .. }))
                .count()
        };
        assert_eq!(
            destroyed(super::ID),
            4,
            "the Legacy card destroys every non-Felinor Unit"
        );
        assert_eq!(destroyed("core-043"), 3, "core-043 destroys 3 of them");
    }
}
