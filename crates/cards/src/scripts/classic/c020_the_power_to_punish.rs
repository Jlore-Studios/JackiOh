//! C #20 The Power to Punish (SPEC §8.6 row 20; R386, R458, R177, R8148000, R4353021, R10343001).
//! The damage meets Armor since #9686; `script_before_9686` keeps the Pierce (R346: Armor is skipped at §4.4
//! step 2) and the Cry's Overload (`next_turn_mana`, waived on a card added with no Overload, R5382004),
//! `script_before_9131` the Pierce alone, `script_v0_5_2` neither (R767000). Activate (R384): once per turn,
//! not a play; the mode and its targets travel in the `activate` action (R81), each target bound to its mode
//! (`forModes`, R90). The discard is random (R682), so no prompt opens. The delayed destroy (§10.1) is keyed
//! to the Unit's stay: it fizzles if the Unit left, even if it came back (R174); the Radiant face dooms each
//! enemy Unit on the field when it is activated, and spares one that arrives later (R8148000;
//! `script_before_8148`, R767000). Either resolves with the start-of-turn effects (R62, R68) even if this
//! card left (as R76), and spares an Indestructible Unit (R46). Units wear the red mark while it waits (R437,
//! R750).

use jackioh_engine::effects::{BoardScope, cards_in_scope_aimed, damage, destroy_at_next_turn_start, discard_random};
use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-020";

const DAMAGE_MODE: &str = "deal damage";
const DISCARD_MODE: &str = "opponent discards";
const DOOM_MODE: &str = "destroy a Unit at the start of your next turn";
const DOOM_ALL_MODE: &str = "destroy all enemy Units at the start of your next turn";

fn damage_target() -> TargetDecl {
    json_as(json!({
        "kind": "target",
        "min": 1,
        "max": 1,
        "filter": { "of": ["unit", "hero"] },
        "forModes": [DAMAGE_MODE],
    }))
}

fn doom_target() -> TargetDecl {
    json_as(json!({ "kind": "target", "min": 1, "max": 1, "filter": { "of": ["unit"] }, "forModes": [DOOM_MODE] }))
}

/// R8148000: which Units the Radiant doom takes, those there at activation or (R767000) those standing then.
#[derive(Clone, Copy, PartialEq)]
enum Doom {
    ThoseThere,
    ThoseStanding,
}

fn doom_mark() -> Value {
    json!({ "mark": "destroy", "color": "red" })
}

fn punish(ctx: &EffectContext<'_>, radiant: bool, pierce: bool, doom: Doom) -> Vec<Effect> {
    match ctx.modes.first().map(String::as_str) {
        Some(DAMAGE_MODE) => {
            let mut hit = json!({ "to": { "of": "chosen" }, "amount": param(ctx, "damage") });
            if pierce {
                hit["ignoreArmor"] = json!(true);
            }
            vec![damage(json_as(hit))]
        }
        Some(DISCARD_MODE) => vec![discard_random(json_as(
            json!({ "count": param(ctx, "discards"), "player": "enemy" }),
        ))],
        Some(DOOM_MODE) => {
            // R437: the marked unit wears #50's aura, in red.
            if radiant {
                vec![]
            } else {
                vec![destroy_at_next_turn_start(json_as(json!({
                    "target": { "of": "chosen" },
                    "mark": doom_mark(),
                })))]
            }
        }
        Some(DOOM_ALL_MODE) => {
            if !radiant {
                vec![]
            } else if doom == Doom::ThoseStanding {
                vec![destroy_at_next_turn_start(json_as(json!({
                    "scope": { "side": "enemy" },
                    "mark": doom_mark(),
                })))]
            } else {
                let scope = BoardScope {
                    side: Some(ScopeSide::Enemy),
                    ..BoardScope::default()
                };
                cards_in_scope_aimed(ctx, &scope, TargetAim::Harm)
                    .into_iter()
                    .map(|unit| {
                        destroy_at_next_turn_start(json_as(json!({
                            "target": { "of": "instance", "instanceId": unit.id },
                            "mark": doom_mark(),
                        })))
                    })
                    .collect()
            }
        }
        _ => vec![],
    }
}

fn overload_cry() -> Hook {
    hook(|ctx| {
        if ctx.self_.as_ref().is_some_and(overload_waived_on) {
            return vec![];
        }
        vec![next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") })))]
    })
}

fn face(radiant: bool, pierce: bool, doom: Doom) -> Script {
    let ability = ActivationDecl {
        id: "punish".to_string(),
        label: "Choose one".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: if radiant {
            vec![damage_target()]
        } else {
            vec![damage_target(), doom_target()]
        },
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![
                DAMAGE_MODE.to_string(),
                DISCARD_MODE.to_string(),
                (if radiant { DOOM_ALL_MODE } else { DOOM_MODE }).to_string(),
            ],
        }],
        can_activate: None,
        has: None,
        run: hook(move |ctx| punish(ctx, radiant, pierce, doom)),
    };
    Script {
        activations: vec![ability],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, false, Doom::ThoseThere),
        radiant: face(true, false, Doom::ThoseThere),
    }
}

/// R767000.
pub fn script_before_9686() -> CardScripts {
    let CardScripts { base, radiant } = script_before_9131();
    CardScripts {
        base: Script { cry: Some(overload_cry()), ..base },
        radiant: Script { cry: Some(overload_cry()), ..radiant },
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, true, Doom::ThoseThere),
        radiant: face(true, true, Doom::ThoseThere),
    }
}

/// R767000: before #8148.
pub fn script_before_8148() -> CardScripts {
    CardScripts {
        base: face(false, true, Doom::ThoseStanding),
        radiant: face(true, true, Doom::ThoseStanding),
    }
}

/// R767000: v0.5.2's replays, whose damage did not pierce.
pub fn script_v0_5_2() -> CardScripts {
    CardScripts {
        base: face(false, false, Doom::ThoseStanding),
        radiant: face(true, false, Doom::ThoseStanding),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const PUNISH: &str = "classic-020";
    const DAMAGE: &str = "deal damage";
    const DISCARD: &str = "opponent discards";
    const DOOM: &str = "destroy a Unit at the start of your next turn";
    const DOOM_ALL: &str = "destroy all enemy Units at the start of your next turn";

    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const POINTMASTER: &str = "stand-in (2) 6/1 Rush, First Strike R12/2 Rush, First Strike, Divine Shield";
    const BIG: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const CUBE: &str = "core-022";
    const MIND_CONTROL: &str = "core-049";

    fn setup(p1: Value, p2: Value, radiant_face: bool) -> Scenario {
        scenario(json!({
            "p1": merged(
                json!({
                    "hand": [FILLER, FILLER],
                    "library": [FILLER, FILLER, FILLER],
                    "backrow": [{ "def": PUNISH, "radiant": radiant_face }],
                }),
                p1,
            ),
            "p2": merged(json!({ "hand": [FILLER, FILLER], "library": [FILLER, FILLER, FILLER] }), p2),
        }))
    }

    fn activate_punish<'a>(s: &'a mut Scenario, mode: &str, targets: Option<Value>) -> &'a mut Scenario {
        let mut options = json!({ "modes": [mode] });
        if let Some(targets) = targets {
            options["targets"] = targets;
        }
        s.activate(PUNISH, options)
    }

    fn to_next_turn(s: &mut Scenario) -> &mut Scenario {
        s.end_turn();
        assert_eq!(s.state().active, P2);
        s.end_turn();
        assert_eq!(s.state().active, P1);
        s
    }

    fn activations(s: &Scenario, player: PlayerId) -> Vec<ActionBody> {
        let card = s.card(PUNISH).id.clone();
        legal_actions(s.state(), player)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == card))
            .collect()
    }

    fn marks_in(s: &Scenario, seat: PlayerId, id: &str) -> Value {
        let view = s.view(seat);
        let card = view
            .you
            .units
            .iter()
            .chain(view.opponent.units.iter())
            .flatten()
            .find(|unit| unit.instance_id == id);
        serde_json::to_value(card.and_then(|unit| unit.marks.clone()).unwrap_or_default()).unwrap()
    }

    fn marked(events: &[GameEvent], was_added: bool) -> Vec<String> {
        collect_events!(events, GameEvent::Marked { instance_id, added, .. } if *added == was_added => instance_id.clone())
    }

    mod c_n20_the_power_to_punish {
        use super::*;

        #[test]
        fn r384_declares_one_activate_once_per_turn_with_three_modes_on_each_face() {
            crate::register_all();
            let scripts = script();
            assert_eq!(crate::card_def(ID).id, PUNISH);
            assert_eq!(scripts.base.activations[0].uses, ActivationUses::Count(1));
            assert_eq!(scripts.base.activations[0].modes[0].options, vec![DAMAGE, DISCARD, DOOM]);
            assert_eq!(scripts.radiant.activations[0].uses, ActivationUses::Count(1));
            assert_eq!(scripts.radiant.activations[0].modes[0].options, vec![DAMAGE, DISCARD, DOOM_ALL]);
        }

        mod base {
            use super::*;

            #[test]
            fn r81_deal_damage_the_mode_and_its_target_travel_in_the_action_2_damage_to_a_hero() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);

                activate_punish(&mut s, DAMAGE, Some(pick::hero("p2")));

                s.expect_health(P2, 28);
                s.expect_events(json!(["activated", "damage"]));
            }

            #[test]
            fn deal_damage_reaches_a_unit_on_either_side_from_this_card() {
                crate::register_all();
                let mut s = setup(json!({ "field": [VANILLA] }), json!({ "field": [POINTMASTER] }), false);
                let point = s.card(POINTMASTER).clone();

                activate_punish(&mut s, DAMAGE, Some(pick::instance(&point)));

                s.expect_in_zone(&point, "graveyard");
                let punish_id = s.card(PUNISH).id.clone();
                let hit = s.events().iter().find(|event| event.event_type() == GameEventType::Damage).cloned();
                match hit {
                    Some(GameEvent::Damage { source_id, amount, .. }) => {
                        assert_eq!(source_id, Some(punish_id));
                        assert_eq!(amount, 2);
                    }
                    other => panic!("no damage event: {other:?}"),
                }
            }

            #[test]
            fn armor_takes_the_damage_which_lost_its_pierce() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [BIG] }), false);
                let big = s.card(BIG).clone();

                activate_punish(&mut s, DAMAGE, Some(pick::instance(&big)));

                s.expect_stats(&big, json!({ "health": 7, "maxHealth": 7 }));
            }

            #[test]
            fn r346_r767000_a_game_before_9686_pierces_armor() {
                crate::under_kept(PUNISH, script_before_9686(), || {
                    for (radiant, health) in [(false, 5), (true, 3)] {
                        let mut s = setup(json!({}), json!({ "field": [BIG] }), radiant);
                        let big = s.card(BIG).clone();
                        activate_punish(&mut s, DAMAGE, Some(pick::instance(&big)));
                        s.expect_stats(&big, json!({ "health": health }));
                    }
                });
            }

            #[test]
            fn it_has_no_overload() {
                crate::register_all();
                let scripts = script();
                assert!(scripts.base.cry.is_none() && scripts.radiant.cry.is_none());
                assert_eq!(query_cost(&crate::card_def(PUNISH)), 4);
            }

            #[test]
            fn r767000_a_game_on_v0_5_2_deals_damage_armor_takes() {
                crate::under_kept(PUNISH, script_v0_5_2(), || {
                    let mut s = setup(json!({}), json!({ "field": [BIG] }), false);
                    let big = s.card(BIG).clone();
                    activate_punish(&mut s, DAMAGE, Some(pick::instance(&big)));
                    s.expect_stats(&big, json!({ "health": 7 }));
                });
            }

            #[test]
            fn r90_the_damage_mode_refuses_an_activation_with_no_target() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                s.expect_refused(|s| activate_punish(s, DAMAGE, None));
                s.expect_health(P2, 30);
            }

            #[test]
            fn r682_the_opponent_discards_a_card_at_random_no_prompt_opens() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [VANILLA, TIMMY, MENACE] }), false);

                activate_punish(&mut s, DISCARD, None);

                assert_no_prompt(&s);
                assert_eq!(s.hand(P2).len(), 2);
                let grave = def_ids(&s.pile(P2, "graveyard"));
                assert_eq!(grave.len(), 1);
                assert!([VANILLA, TIMMY, MENACE].contains(&grave[0].as_str()));
                s.expect_events(json!(["activated", "discarded"]));
            }

            #[test]
            fn r177_your_view_names_none_of_the_opponent_s_remaining_hand() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [VANILLA, TIMMY, MENACE] }), false);

                activate_punish(&mut s, DISCARD, None);

                let seen = serde_json::to_string(&s.view(P1)).unwrap();
                for card in s.hand(P2) {
                    assert!(!seen.contains(&card.id));
                }
                for card in s.pile(P2, "graveyard") {
                    assert!(seen.contains(&card.id));
                }
            }

            #[test]
            fn r682_the_random_discard_comes_from_the_match_rng_the_same_game_discards_the_same_card() {
                crate::register_all();
                let mut first = setup(json!({}), json!({ "hand": [VANILLA, TIMMY, MENACE] }), false);
                activate_punish(&mut first, DISCARD, None);
                let mut second = setup(json!({}), json!({ "hand": [VANILLA, TIMMY, MENACE] }), false);
                activate_punish(&mut second, DISCARD, None);
                let ids = |s: &Scenario| -> Vec<String> {
                    collect_events!(s.events(), GameEvent::Discarded { instance_id, .. } => instance_id.clone())
                };
                assert_eq!(ids(&first), ids(&second));
            }

            #[test]
            fn r682_an_opponent_with_an_empty_hand_discards_nothing_and_is_asked_nothing() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [], "field": [VANILLA] }), false);

                activate_punish(&mut s, DISCARD, None);

                assert_no_prompt(&s);
                assert_eq!(s.pile(P2, "graveyard").len(), 0);
            }

            #[test]
            fn r62_the_chosen_enemy_unit_is_destroyed_at_the_start_of_your_next_turn_and_not_before() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [VANILLA] }), false);
                let vanilla = s.card(VANILLA).clone();

                activate_punish(&mut s, DOOM, Some(pick::instance(&vanilla)));
                s.end_turn();
                s.expect_in_zone(&vanilla, "field");
                s.end_turn();

                s.expect_in_zone(&vanilla, "graveyard");
                s.expect_events(json!(["turnStarted", "destroyed"]));
                // R62: start-of-turn delayed effects come before the turn's draw.
                let types: Vec<GameEventType> = s.last_events().iter().map(|event| event.event_type()).collect();
                let drawn = s
                    .last_events()
                    .iter()
                    .position(|event| matches!(event, GameEvent::Drawn { player, .. } if *player == P1))
                    .map_or(-1, |index| index as i64);
                let destroyed = types
                    .iter()
                    .position(|kind| *kind == GameEventType::Destroyed)
                    .map_or(-1, |index| index as i64);
                assert!(drawn > destroyed);
            }

            #[test]
            fn the_delayed_destroy_may_name_one_of_your_own_units() {
                crate::register_all();
                let mut s = setup(json!({ "field": [VANILLA] }), json!({}), false);
                let vanilla = s.card(VANILLA).clone();

                activate_punish(&mut s, DOOM, Some(pick::instance(&vanilla)));
                to_next_turn(&mut s);

                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r437_the_unit_marked_for_death_wears_n50_s_aura_in_red_in_both_seats_views_until_it_dies() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [VANILLA] }), false);
                let vanilla = s.card(VANILLA).clone();

                activate_punish(&mut s, DOOM, Some(pick::instance(&vanilla)));

                assert!(s.events().iter().any(|event| matches!(
                    event,
                    GameEvent::Marked { mark, color, .. } if mark == "destroy" && color == "red"
                )));
                let red = json!([{ "mark": "destroy", "color": "red" }]);
                let from_p1 = s
                    .view(P1)
                    .opponent
                    .units
                    .into_iter()
                    .flatten()
                    .find(|card| card.instance_id == vanilla.id);
                assert_eq!(serde_json::to_value(from_p1.and_then(|card| card.marks)).unwrap(), red);
                let from_p2 = s
                    .view(P2)
                    .you
                    .units
                    .into_iter()
                    .flatten()
                    .find(|card| card.instance_id == vanilla.id);
                assert_eq!(serde_json::to_value(from_p2.and_then(|card| card.marks)).unwrap(), red);
                to_next_turn(&mut s);
                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r46_an_indestructible_unit_survives_it() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [ROCK] }), false);
                let rock = s.card(ROCK).clone();

                activate_punish(&mut s, DOOM, Some(pick::instance(&rock)));
                to_next_turn(&mut s);

                s.expect_in_zone(&rock, "field");
            }

            #[test]
            fn r174_it_fizzles_when_the_unit_has_left_the_field_even_though_it_came_back_reborn() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [CUBE, FILLER], "field": [card_spec(BIG, true)] }), json!({}), false);
                let big = s.card(BIG).clone();

                activate_punish(&mut s, DOOM, Some(pick::instance(&big)));
                // The Cube's Cry tributes the 7/7, whose Reborn brings it back: a new stay (R83).
                s.play(CUBE, json!({ "targets": pick::instance(&big) }));
                s.expect_in_zone(&big, "field");
                to_next_turn(&mut s);

                s.expect_in_zone(&big, "field");
                s.expect_stats(&big, json!({ "health": 1 }));
            }

            #[test]
            fn r76_it_still_fires_after_the_power_to_punish_has_left_the_field() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [VANILLA], "hand": [COLLATERAL, FILLER] }), false);
                let vanilla = s.card(VANILLA).clone();
                let card = s.card(PUNISH).clone();

                activate_punish(&mut s, DOOM, Some(pick::instance(&vanilla)));
                s.end_turn();
                s.play(COLLATERAL, json!({ "targets": pick::instance(&card) }));
                s.expect_in_zone(&card, "exile");
                s.end_turn();

                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r384_once_per_turn_a_second_activation_is_refused_and_not_listed_it_is_back_next_turn() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);

                activate_punish(&mut s, DAMAGE, Some(pick::hero("p2")));
                assert_eq!(activations(&s, P1).len(), 0);
                s.expect_refused(|s| activate_punish(s, DAMAGE, Some(pick::hero("p2"))));
                s.expect_health(P2, 28);

                to_next_turn(&mut s);
                assert!(!activations(&s, P1).is_empty());
                activate_punish(&mut s, DAMAGE, Some(pick::hero("p2")));
                s.expect_health(P2, 26);
            }

            #[test]
            fn r384_only_its_controller_in_their_own_turn_on_the_opponent_s_turn_it_is_not_listed() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [FILLER], "backrow": [PUNISH] },
                    "p2": { "hand": [FILLER] },
                }));
                assert_eq!(activations(&s, P1).len(), 0);
                s.expect_refused(|s| activate_punish(s, DAMAGE, Some(pick::hero("p2"))));
            }

            #[test]
            fn r384_activating_is_not_a_play() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                let played = s.state().players[P1].turn_log.cards_played;

                activate_punish(&mut s, DAMAGE, Some(pick::hero("p2")));

                assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::CardPlayed));
                assert_eq!(s.state().players[P1].turn_log.cards_played, played);
            }

            #[test]
            fn r386_an_upgrade_of_its_damage_deals_3_an_upgrade_of_its_discards_takes_2_cards() {
                crate::register_all();
                let mut hit = setup(json!({}), json!({}), false);
                step_param(hit.card_mut(PUNISH), "damage", 1);
                activate_punish(&mut hit, DAMAGE, Some(pick::hero("p2")));
                hit.expect_health(P2, 27);

                let mut two = setup(json!({}), json!({ "hand": [VANILLA, TIMMY, MENACE] }), false);
                step_param(two.card_mut(PUNISH), "discards", 1);
                activate_punish(&mut two, DISCARD, None);
                assert!(two.state().pending.is_none());
                assert_eq!(two.hand(P2).len(), 1);
                assert_eq!(two.pile(P2, "graveyard").len(), 2);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn deals_4() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), true);

                activate_punish(&mut s, DAMAGE, Some(pick::hero("p2")));

                s.expect_health(P2, 26);
            }

            #[test]
            fn radiant_armor_takes_the_4_too() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [BIG] }), true);
                let big = s.card(BIG).clone();

                activate_punish(&mut s, DAMAGE, Some(pick::instance(&big)));

                s.expect_stats(&big, json!({ "health": 7, "maxHealth": 7 }));
            }

            #[test]
            fn r682_the_opponent_discards_2_cards_at_random() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [VANILLA, TIMMY, MENACE] }), true);

                activate_punish(&mut s, DISCARD, None);
                assert_no_prompt(&s);
                assert_eq!(s.hand(P2).len(), 1);
                assert_eq!(s.pile(P2, "graveyard").len(), 2);
            }

            #[test]
            fn r682_with_one_card_in_hand_the_opponent_discards_that_one() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [TIMMY], "field": [VANILLA] }), true);

                activate_punish(&mut s, DISCARD, None);
                assert_no_prompt(&s);
                assert_eq!(s.hand(P2).len(), 0);
                assert_eq!(def_ids(&s.pile(P2, "graveyard")), vec![TIMMY]);
            }

            #[test]
            fn the_third_mode_takes_no_target() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [VANILLA] }), true);
                let vanilla = s.card(VANILLA).clone();
                s.expect_refused(|s| activate_punish(s, DOOM_ALL, Some(pick::instance(&vanilla))));
            }

            #[test]
            fn r8148000_destroys_the_enemy_units_there_at_activation_and_spares_one_played_later() {
                crate::register_all();
                let mut s = setup(json!({ "field": [MENACE] }), json!({ "field": [VANILLA], "hand": [TIMMY, FILLER] }), true);
                let vanilla = s.card(VANILLA).clone();
                let menace = s.card(MENACE).clone();

                activate_punish(&mut s, DOOM_ALL, None);
                s.end_turn();
                s.play(TIMMY, json!({ "zone": 2 }));
                let timmy = s.card(TIMMY).clone();
                s.expect_in_zone(&vanilla, "field");
                s.end_turn();

                s.expect_in_zone(&vanilla, "graveyard");
                s.expect_in_zone(&timmy, "field");
                s.expect_in_zone(&menace, "field");
            }

            #[test]
            fn r750_every_enemy_unit_there_at_activation_wears_the_red_destroy_mark_and_one_played_later_never_does() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [MENACE], "hand": [COLLATERAL, FILLER], "mana": 10 }),
                    json!({ "field": [VANILLA, POINTMASTER], "hand": [TIMMY, FILLER] }),
                    true,
                );
                let vanilla = s.card(VANILLA).clone();
                let pointmaster = s.card(POINTMASTER).clone();
                let menace = s.card(MENACE).clone();
                let red = json!([{ "mark": "destroy", "color": "red" }]);

                activate_punish(&mut s, DOOM_ALL, None);
                assert_eq!(marked(s.last_events(), true), vec![vanilla.id.clone(), pointmaster.id.clone()]);
                for seat in [P1, P2] {
                    assert_eq!(marks_in(&s, seat, &vanilla.id), red);
                    assert_eq!(marks_in(&s, seat, &pointmaster.id), red);
                    assert_eq!(marks_in(&s, seat, &menace.id), json!([]));
                }
                s.play(COLLATERAL, json!({ "targets": pick::instance(&pointmaster) }));
                s.expect_in_zone(&pointmaster, "exile");
                assert_eq!(marked(s.last_events(), false), vec![pointmaster.id.clone()]);
                assert_eq!(marked(s.last_events(), true), Vec::<String>::new());

                s.end_turn();
                s.play(TIMMY, json!({ "zone": 3 }));
                let timmy = s.card(TIMMY).clone();
                assert_eq!(marked(s.last_events(), true), Vec::<String>::new());
                for seat in [P1, P2] {
                    assert_eq!(marks_in(&s, seat, &timmy.id), json!([]));
                    assert_eq!(marks_in(&s, seat, &vanilla.id), red);
                }
                s.end_turn();

                s.expect_in_zone(&vanilla, "graveyard");
                s.expect_in_zone(&timmy, "field");
                s.expect_in_zone(&menace, "field");
                assert_eq!(marked(s.last_events(), false), vec![vanilla.id.clone()]);
                assert_eq!(marks_in(&s, P1, &timmy.id), json!([]));
                assert!(s.state().marks.is_none());
            }

            #[test]
            fn r8148000_a_doomed_unit_that_left_the_field_is_not_destroyed_even_if_it_came_back() {
                crate::register_all();
                let mut s = setup(
                    json!({}),
                    json!({ "hand": [CUBE, FILLER], "field": [card_spec(BIG, true), VANILLA], "mana": 10 }),
                    true,
                );
                let big = s.card(BIG).clone();
                let vanilla = s.card(VANILLA).clone();

                activate_punish(&mut s, DOOM_ALL, None);
                s.end_turn();
                // The Cube's Cry tributes the 7/7, whose Reborn brings it back: a new stay (R83).
                s.play(CUBE, json!({ "targets": pick::instance(&big) }));
                s.expect_in_zone(&big, "field");
                assert_eq!(marks_in(&s, P1, &big.id), json!([]));
                s.end_turn();

                s.expect_in_zone(&big, "field");
                s.expect_stats(&big, json!({ "health": 1 }));
                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r8148000_a_doomed_unit_that_changes_sides_is_still_destroyed() {
                crate::register_all();
                let mut s = setup(
                    json!({ "hand": [MIND_CONTROL, FILLER], "mana": 10 }),
                    json!({ "field": [VANILLA] }),
                    true,
                );
                let vanilla = s.card(VANILLA).clone();

                activate_punish(&mut s, DOOM_ALL, None);
                s.play(MIND_CONTROL, json!({ "targets": pick::instance(&vanilla) }));
                s.expect_in_zone(&vanilla, "field");
                assert_eq!(s.card(VANILLA).controller, P1);
                s.end_turn();
                s.end_turn();

                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r8148000_no_enemy_unit_at_activation_schedules_nothing() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [TIMMY, FILLER] }), true);

                activate_punish(&mut s, DOOM_ALL, None);
                assert!(s.state().delayed.is_empty());
                s.end_turn();
                s.play(TIMMY, json!({ "zone": 1 }));
                let timmy = s.card(TIMMY).clone();
                s.end_turn();

                s.expect_in_zone(&timmy, "field");
            }

            #[test]
            fn r76_the_radiant_doom_still_fires_after_the_power_to_punish_has_left_the_field() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [VANILLA], "hand": [COLLATERAL, FILLER] }), true);
                let vanilla = s.card(VANILLA).clone();
                let card = s.card(PUNISH).clone();

                activate_punish(&mut s, DOOM_ALL, None);
                s.end_turn();
                s.play(COLLATERAL, json!({ "targets": pick::instance(&card) }));
                s.expect_in_zone(&card, "exile");
                s.end_turn();

                s.expect_in_zone(&vanilla, "graveyard");
            }

            /// R767000: the version before #8148 read the Units standing when the destroy resolved.
            #[test]
            fn r767000_a_game_on_the_version_before_8148_still_destroys_the_units_standing_then() {
                crate::under_kept(PUNISH, script_before_8148(), || {
                    let mut s = setup(json!({}), json!({ "field": [VANILLA], "hand": [TIMMY, FILLER] }), true);
                    let vanilla = s.card(VANILLA).clone();

                    activate_punish(&mut s, DOOM_ALL, None);
                    s.end_turn();
                    s.play(TIMMY, json!({ "zone": 3 }));
                    let timmy = s.card(TIMMY).clone();
                    assert_eq!(marks_in(&s, P1, &timmy.id), json!([{ "mark": "destroy", "color": "red" }]));
                    s.end_turn();

                    s.expect_in_zone(&vanilla, "graveyard");
                    s.expect_in_zone(&timmy, "graveyard");
                });
            }

            #[test]
            fn r46_an_indestructible_enemy_unit_survives_it() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [ROCK, VANILLA] }), true);

                activate_punish(&mut s, DOOM_ALL, None);
                to_next_turn(&mut s);

                s.expect_in_zone(ROCK, "field");
                s.expect_in_zone(VANILLA, "graveyard");
            }

            #[test]
            fn r386_an_upgrade_of_its_damage_deals_5() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), true);
                step_param(s.card_mut(PUNISH), "damage", 1);

                activate_punish(&mut s, DAMAGE, Some(pick::hero("p2")));

                s.expect_health(P2, 25);
            }
        }
    }
}
