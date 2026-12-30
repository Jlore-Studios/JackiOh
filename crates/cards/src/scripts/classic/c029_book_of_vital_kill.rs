//! C #29 Book of Vital Kill (SPEC §8.6 row 29, §6.3 Set health; R18, R81, R317, R456, R97, R767000).
//! Set health hits either hero, a declared target (R81): no pipeline, not damage or heal, like R18's
//! lose health. `setHealth` emits `healthSet` and runs no §4.4 step, so Armor, hit caps, Lifesteal and
//! every "takes damage" or "is healed" trigger never see it. The base face then ends the turn (§2.2).
//! No `params`: a Degrade has nothing to move, as 17 is good or bad by
//! whose hero it is.

use jackioh_engine::prelude::*;

pub const ID: &str = "classic-029";

const VITAL_HEALTH: i32 = 17;

/// R767000: before #10343.
const EARLIER_VITAL_HEALTH: i32 = 13;

fn set_vital_health(to: i32) -> Effect {
    set_health(json_as(json!({ "to": { "of": "chosen" }, "value": to })))
}

pub fn script() -> CardScripts {
    vital_kill(VITAL_HEALTH)
}

/// R767000: before #10343, set to 13.
pub fn script_before_10343() -> CardScripts {
    vital_kill(EARLIER_VITAL_HEALTH)
}

fn vital_kill(to: i32) -> CardScripts {
    let targets = vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["hero"] }))];

    let base = Script {
        targets: targets.clone(),
        cry: Some(hook(move |_ctx| vec![set_vital_health(to), end_turn(json_as(json!({})))])),
        ..Script::default()
    };

    let radiant = Script {
        targets,
        cry: Some(hook(move |_ctx| vec![set_vital_health(to)])),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

// Either hero set to 13 from above or below, Armor unchanged: not damage or heal, so hit caps, C #75,
// Lifesteal, C #52's lethal window and Fed Fauci never see it; `healthSet` is public.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const VITAL: &str = "classic-029";
    const GAMBIT: &str = "classic-052";
    const FAUCI: &str = "core-091";
    const ANTI_ONESHOT: &str = "core-073";

    fn play_at(s: &mut Scenario, player: PlayerId) -> &mut Scenario {
        s.play(VITAL, json!({ "targets": [{ "pick": "hero", "player": player }] }))
    }

    mod c_n29_book_of_vital_kill {
        use super::*;

        #[test]
        fn declares_no_tuned_numbers() {
            crate::register_all();
            assert!(crate::card_def(VITAL).params.is_none());
        }

        mod base {
            use super::*;

            #[test]
            fn r81_legalactions_offers_the_play_at_each_hero_and_at_no_unit() {
                let mut s = scenario(json!({
                    "p1": { "hand": [VITAL, FILLER], "field": [VANILLA] },
                    "p2": { "hand": [FILLER], "library": [FILLER], "field": [VANILLA] },
                }));
                let targets: Vec<Option<Vec<Selection>>> = s
                    .plays_of(VITAL)
                    .into_iter()
                    .filter_map(|action| match action {
                        ActionBody::Play { targets, .. } => Some(targets),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    targets,
                    vec![
                        Some(vec![Selection::Hero { player: P1 }]),
                        Some(vec![Selection::Hero { player: P2 }]),
                    ]
                );
                let unit = s.unit(P2, 1).expect("p2's Vanilla should be on the board");
                s.expect_refused(|s| {
                    s.play(VITAL, json!({ "targets": [{ "pick": "instance", "instanceId": unit.id }] }))
                });
            }

            #[test]
            fn sets_the_enemy_hero_s_health_down_to_17_from_above() {
                let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER] }, "p2": { "hand": [FILLER], "library": [FILLER], "health": 30 } }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
                s.expect_health(P1, 30);
                s.expect_in_zone(VITAL, "graveyard");
            }

            #[test]
            fn sets_your_own_hero_s_health_up_to_17_from_below_not_a_heal() {
                let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER], "health": 4 }, "p2": { "hand": [FILLER], "library": [FILLER] } }));
                play_at(&mut s, P1);
                s.expect_health(P1, 17);
                assert!(s.events_of(GameEventType::Healed).is_empty());
            }

            #[test]
            fn a_hero_above_its_starting_health_comes_down_to_17_too() {
                let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER] }, "p2": { "hand": [FILLER], "library": [FILLER], "health": 45 } }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
            }

            #[test]
            fn a_hero_at_17_stays_at_17() {
                let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER] }, "p2": { "hand": [FILLER], "library": [FILLER], "health": 17 } }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
                assert_eq!(s.events_of(GameEventType::HealthSet).len(), 1);
            }

            #[test]
            fn e7_not_damage_its_armor_is_left_as_it_was_and_no_damage_event_is_made() {
                let mut s = scenario(json!({
                    "p1": { "hand": [VITAL, FILLER] },
                    "p2": { "hand": [FILLER], "library": [FILLER], "health": 30, "armor": 5 },
                }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
                assert_eq!(hero_of(s.state(), P2).armor, 5);
                assert!(s.events_of(GameEventType::Damage).is_empty());
                assert!(s.events_of(GameEventType::Healed).is_empty());
                assert!(s.events_of(GameEventType::Redirected).is_empty());
            }

            #[test]
            fn e7_nothing_that_answers_a_hit_or_a_heal_sees_it_a_set_final_gambit_stays_set_fed_fauci_gets_no_token() {
                let mut s = scenario(json!({
                    "p1": { "hand": [VITAL, FILLER] },
                    "p2": { "hand": [FILLER], "library": [FILLER], "field": [FAUCI], "backrow": [{ "def": GAMBIT, "faceUp": false }], "health": 30 },
                }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
                let gambit = s.backrow(P2, 1);
                assert_eq!(gambit.as_ref().map(|card| card.def_id.clone()), Some(GAMBIT.to_string()));
                assert_eq!(gambit.as_ref().and_then(|card| card.face_up), Some(false));
                assert!(s.events_of(GameEventType::TrapFired).is_empty());
                let fauci = s.unit(P2, 1);
                assert_eq!(fauci.and_then(|card| card.counters.plague).unwrap_or(0), 0);
            }

            #[test]
            fn e7_a_hit_cap_never_sees_it_anti_oneshot_armor_s_5_does_not_stop_30_17() {
                let mut s = scenario(json!({
                    "p1": { "hand": [VITAL, FILLER] },
                    "p2": { "hand": [FILLER], "library": [FILLER], "backrow": [ANTI_ONESHOT], "health": 30 },
                }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
                assert!(s.events_of(GameEventType::Damage).is_empty());
            }

            #[test]
            fn r97_healthset_is_public_both_players_read_it_naming_the_book_as_its_source() {
                let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER] }, "p2": { "hand": [FILLER], "library": [FILLER] } }));
                let book = s.card(VITAL).clone();
                play_at(&mut s, P2);
                let expected = json!([{ "type": "healthSet", "player": "p2", "health": 17, "sourceId": book.id }]);
                for viewer in [P1, P2] {
                    let view = s.view(viewer);
                    let seen: Vec<&GameEvent> = view
                        .events
                        .iter()
                        .filter(|event| event.event_type() == GameEventType::HealthSet)
                        .collect();
                    assert_eq!(js(&seen), expected);
                }
            }

            #[test]
            fn the_base_face_adds_nothing_to_the_hand() {
                let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER] }, "p2": { "hand": [FILLER], "library": [FILLER] } }));
                play_at(&mut s, P2);
                assert_eq!(def_ids(&s.hand(P1)), vec![FILLER]);
            }

            #[test]
            fn r767000_a_game_from_before_issue_10343_sets_13() {
                crate::under_kept(VITAL, script_before_10343(), || {
                    let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER] }, "p2": { "hand": [FILLER], "library": [FILLER], "health": 30 } }));
                    play_at(&mut s, P2);
                    s.expect_health(P2, 13);
                });
            }

            #[test]
            fn then_ends_the_turn_so_the_opponent_is_up() {
                let mut s = scenario(json!({ "p1": { "hand": [VITAL, FILLER] }, "p2": { "hand": [FILLER], "library": [FILLER], "health": 30 } }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
                assert_eq!(s.events_of(GameEventType::TurnEnded).len(), 1);
                assert_eq!(s.state().active, P2);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn sets_the_chosen_hero_s_health_to_17_adds_nothing_and_leaves_the_turn_going() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(VITAL, true), FILLER] },
                    "p2": { "hand": [FILLER] },
                }));
                play_at(&mut s, P2);
                s.expect_health(P2, 17);
                assert_eq!(def_ids(&s.hand(P1)), vec![FILLER]);
                assert!(s.events_of(GameEventType::TurnEnded).is_empty());
                assert_eq!(s.state().active, P1);
            }

            #[test]
            fn sets_your_own_hero_too() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(VITAL, true), FILLER], "health": 2 },
                    "p2": { "hand": [FILLER] },
                }));
                play_at(&mut s, P1);
                s.expect_health(P1, 17);
                assert_eq!(s.state().active, P1);
            }
        }
    }
}
