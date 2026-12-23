//! C #32 Felinor Feelings (SPEC §8.6 row 32; R1837000, R4353002, R8975000).
//! A lane (§3.1) counts when the top of your unit pile there (not a card dormant under a Stack, R13)
//! costs exactly (1) by R396's `costNow` (R65; an X Unit its X). The enemy Unit is the top of their
//! pile there or one standing in their backrow zone (R1081000); an option carries only its id (R177).
//! A GIGA or wide Unit, yours or theirs, is in every lane it fills (R8975000).
//! Base: a declared target (R81) filtered by `targetChecks` (§10.6); with none the play stays legal
//! and fizzles (§8, R90). The steal is §6.3's (R15; no free zone destroys it, R4205000), summoning
//! sick (R171). Radiant: the Felinor Token first (R64), then the steal is a prompt, so the token's lane
//! counts. `script_v0_4_0f` keeps the old any-permanent steal (face-down too, R33) for replays (R767000).

use crate::history::anchor_lane;
use indexmap::IndexSet;
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-032";

/// §7's shared Felinor Token, a (1) Cost Unit.
const FELINOR_TOKEN: &str = "core-t-felinor";
const LANE_RULE: &str = "felinorLane";
const STEAL: &str = "feelings-steal";

type Lanes = fn(&CardInstance) -> Vec<i32>;

/// Lanes where `player`'s Unit costs exactly (1) (R396).
fn feeling_lanes(state: &GameState, player: PlayerId, lanes: Lanes) -> IndexSet<i32> {
    active_units_of(state, player)
        .into_iter()
        .filter(|unit| cost_now(state, unit) == 1)
        .flat_map(lanes)
        .collect()
}

fn in_feeling_lane(state: &GameState, player: PlayerId, card: Option<&CardInstance>, lanes: Lanes) -> bool {
    let Some(card) = card else { return false };
    if card.controller != opponent_of(player) {
        return false;
    }
    let yours = feeling_lanes(state, player, lanes);
    lanes(card).iter().any(|lane| yours.contains(lane))
}

fn lane_rule(lanes: Lanes) -> TargetCheck {
    target_check(move |args| in_feeling_lane(args.state, args.player, args.candidate, lanes))
}

fn steal_chosen() -> Effect {
    steal(json_as(json!({ "target": { "of": "chosen" } })))
}

/// R81; a Unit standing in the backrow counts (R1081000).
const UNITS: &[&str] = &["unit"];
/// R767000: the old face's targets.
const PERMANENTS: &[&str] = &["unit", "backrow"];

fn feelings(of: &'static [&'static str], lanes: Lanes) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": of, "check": LANE_RULE }),
        )],
        target_checks: IndexMap::from([(LANE_RULE, lane_rule(lanes))]),
        cry: Some(hook(|_ctx| vec![steal_chosen()])),
        ..Script::default()
    }
}

fn feelings_radiant(of: &'static [&'static str], prompt: &'static str, lanes: Lanes) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut choose: ChooseTargetWhereArgs = json_as(json!({
                "step": STEAL,
                "scope": { "side": "enemy", "of": of },
                "prompt": prompt,
            }));
            choose.where_ = Some(Arc::new(move |ctx, card| {
                in_feeling_lane(&*ctx.state, ctx.controller, card, lanes)
            }));
            vec![summon(json_as(json!({ "defId": FELINOR_TOKEN }))), choose_target_where(choose)]
        })),
        resume: IndexMap::from([(STEAL, hook(|_ctx| vec![steal_chosen()]))]),
        ..Script::default()
    }
}

/// `history.rs` builds the script kept for replays from before #8975 over its own reader (R767000).
pub(crate) fn units_only(lanes: Lanes) -> CardScripts {
    CardScripts {
        base: feelings(UNITS, lanes),
        radiant: feelings_radiant(
            UNITS,
            "Steal an enemy Unit in a lane where you control a (1) Cost Unit",
            lanes,
        ),
    }
}

pub fn script() -> CardScripts {
    units_only(lanes_of)
}

/// R767000: replays of v0.4.0f and before.
pub fn script_v0_4_0f() -> CardScripts {
    CardScripts {
        base: feelings(PERMANENTS, anchor_lane),
        radiant: feelings_radiant(
            PERMANENTS,
            "Steal an enemy permanent in a lane where you control a (1) Cost Unit",
            anchor_lane,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const FEELINGS: &str = "classic-032";
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const POINTMASTER: &str = "stand-in (2) 6/1 Rush, First Strike R12/2 Rush, First Strike, Divine Shield";
    const BEAR: &str = "core-060";
    const FIELD: &str = "core-006";
    const BILLY: &str = "classicplus-069";
    const TOKEN: &str = "core-t-felinor";
    const FILLER: &str = "core-010";
    const GIGA_BODY: &str = "stand-in (1) 4/4 GIGA R12/12";
    const MR_WIDE: &str = "vainglorious-071";

    fn setup(p1: Value, p2: Value, radiant_face: bool) -> Scenario {
        scenario(json!({
            "p1": merged(json!({ "hand": [{ "def": FEELINGS, "radiant": radiant_face }, FILLER] }), p1),
            "p2": merged(json!({ "hand": [FILLER] }), p2),
        }))
    }

    fn at_selection(card: &CardInstance) -> Vec<Selection> {
        vec![Selection::Instance {
            instance_id: card.id.clone(),
        }]
    }

    fn must_unit(s: &Scenario, player: PlayerId, lane: i32) -> CardInstance {
        match s.unit(player, lane) {
            Some(unit) => unit,
            None => panic!("no unit in {player} lane {lane}"),
        }
    }

    /// Play targets' instance ids, in offer order.
    fn offered(s: &Scenario) -> Vec<String> {
        pick::instance_ids(&s.play_targets(FEELINGS))
    }

    fn pending_selections(s: &Scenario) -> Option<Vec<Selection>> {
        s.state()
            .pending
            .as_ref()
            .map(|pending| pending.options.iter().map(|option| option.selection.clone()).collect())
    }

    mod c_n32_felinor_feelings {
        use super::*;

        #[test]
        fn declares_no_tuned_numbers() {
            crate::register_all();
            assert!(crate::card_def(FEELINGS).params.is_none());
        }

        mod base {
            use super::*;

            #[test]
            fn r81_steals_the_declared_enemy_unit_in_a_lane_where_you_control_a_1_cost_unit() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }] }),
                    json!({ "field": [{ "def": VANILLA, "lane": 2 }] }),
                    false,
                );
                let vanilla = must_unit(&s, P2, 2);

                s.play(FEELINGS, json!({ "targets": pick::instance(&vanilla) }));

                assert_eq!(s.card(&vanilla).controller, P1);
                assert!(s.unit(P2, 2).is_none());
            }

            #[test]
            fn r15_the_stolen_unit_takes_its_own_lane_when_free_else_your_first_free_zone() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }] }),
                    json!({ "field": [{ "def": VANILLA, "lane": 2 }] }),
                    false,
                );
                let vanilla = must_unit(&s, P2, 2);

                s.play(FEELINGS, json!({ "targets": pick::instance(&vanilla) }));

                assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(vanilla.id.clone()));
            }

            #[test]
            fn s10_6_only_permanents_in_such_lanes_are_offered_another_lane_s_is_refused() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }, { "def": POINTMASTER, "lane": 3 }] }),
                    json!({ "field": [{ "def": VANILLA, "lane": 2 }, { "def": MENACE, "lane": 3 }] }),
                    false,
                );
                let vanilla = must_unit(&s, P2, 2);
                let menace = must_unit(&s, P2, 3);

                assert!(offered(&s).contains(&vanilla.id));
                assert!(!offered(&s).contains(&menace.id));
                s.expect_refused(|s| s.play(FEELINGS, json!({ "targets": pick::instance(&menace) })));
            }

            #[test]
            fn r65_a_unit_s_cost_changes_count_a_2_cost_unit_made_1_opens_its_lane() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": POINTMASTER, "lane": 3, "costMod": -1 }] }),
                    json!({ "field": [{ "def": MENACE, "lane": 3 }] }),
                    false,
                );
                let menace = must_unit(&s, P2, 3);

                s.play(FEELINGS, json!({ "targets": pick::instance(&menace) }));

                assert_eq!(s.card(&menace).controller, P1);
            }

            #[test]
            fn r396_an_x_unit_costs_the_x_it_was_played_for_and_0_with_none_chosen() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": BILLY, "lane": 1, "statsOverride": { "attack": 3, "health": 3 } }] }),
                    json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
                    false,
                );
                let billy = must_unit(&s, P1, 1);
                let menace = must_unit(&s, P2, 1);

                find_instance_mut(s.state_mut(), &billy.id).expect("Billy is on the field").x = None;
                assert!(!offered(&s).contains(&menace.id));
                find_instance_mut(s.state_mut(), &billy.id).expect("Billy is on the field").x = Some(1);
                assert!(offered(&s).contains(&menace.id));
            }

            #[test]
            fn costs_3_refused_with_2_mana() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }] }),
                    json!({ "field": [{ "def": VANILLA, "lane": 2 }] }),
                    false,
                );
                let vanilla = must_unit(&s, P2, 2);
                crate::expect_costs(&mut s, FEELINGS, 3, json!({ "targets": pick::instance(&vanilla) }));
            }

            #[test]
            fn r81_a_backrow_card_is_neither_offered_nor_accepted() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 3 }, { "def": TIMMY, "lane": 4 }] }),
                    json!({ "backrow": [{ "def": FIELD, "lane": 3 }, { "def": BEAR, "faceUp": false, "lane": 4 }] }),
                    false,
                );
                let bear = s.card(BEAR).clone();

                assert!(offered(&s).is_empty());
                s.expect_refused(|s| s.play(FEELINGS, json!({ "targets": pick::instance(&bear) })));
                assert_eq!(s.backrow(P2, 4).map(|card| card.id), Some(bear.id.clone()));
            }

            #[test]
            fn r1081000_a_unit_standing_in_the_backrow_may_be_stolen() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 3 }] }),
                    json!({ "field": [{ "def": VANILLA, "lane": 3 }] }),
                    false,
                );
                let vanilla = must_unit(&s, P2, 3);
                crate::stand_in_backrow(&mut s, &vanilla.id, 3);

                assert_eq!(offered(&s), vec![vanilla.id.clone()]);
                s.play(FEELINGS, json!({ "targets": pick::instance(&vanilla) }));

                assert_eq!(s.card(&vanilla).controller, P1);
            }

            #[test]
            fn r13_a_1_cost_unit_of_yours_dormant_under_a_stack_pile_opens_no_lane() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }, { "def": POINTMASTER, "stack": true }] }),
                    json!({ "field": [{ "def": MENACE, "lane": 2 }] }),
                    false,
                );

                assert!(offered(&s).is_empty());
                let menace = must_unit(&s, P2, 2);
                s.expect_refused(|s| s.play(FEELINGS, json!({ "targets": pick::instance(&menace) })));
            }

            #[test]
            fn r13_an_enemy_stack_pile_offers_its_top_never_the_card_dormant_beneath_it() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }] }),
                    json!({ "field": [{ "def": VANILLA, "lane": 2 }, { "def": MENACE, "stack": true }] }),
                    false,
                );
                let dormant = s.card(VANILLA).clone();
                let top = must_unit(&s, P2, 2);

                assert_eq!(offered(&s), vec![top.id.clone()]);
                s.expect_refused(|s| s.play(FEELINGS, json!({ "targets": pick::instance(&dormant) })));
            }

            #[test]
            fn r90_with_no_such_target_the_play_is_still_legal_and_the_steal_fizzles() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": POINTMASTER, "lane": 1 }] }),
                    json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
                    false,
                );

                s.play(FEELINGS, json!({}));

                assert_eq!(must_unit(&s, P2, 1).controller, P2);
                s.expect_in_zone(FEELINGS, "graveyard");
            }

            #[test]
            fn r15_r4205000_with_no_free_zone_on_your_side_the_stolen_unit_is_destroyed() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [TIMMY, VANILLA, VANILLA, VANILLA, VANILLA] }),
                    json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
                    false,
                );
                let menace = must_unit(&s, P2, 1);

                s.play(FEELINGS, json!({ "targets": pick::instance(&menace) }));

                assert_eq!(s.unit(P2, 1), None);
                s.expect_in_zone(&menace, "graveyard");
                assert!(s.pile(P2, "graveyard").iter().any(|card| card.id == menace.id));
                assert!(!s.events().iter().any(|event| matches!(event, GameEvent::ControlChanged { .. })));
            }

            #[test]
            fn r171_the_steal_is_an_entry_the_stolen_unit_is_summoning_sick() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }] }),
                    json!({ "field": [{ "def": POINTMASTER, "lane": 2 }] }),
                    false,
                );
                let point = must_unit(&s, P2, 2);

                s.play(FEELINGS, json!({ "targets": pick::instance(&point) }));

                s.expect_refused(|s| s.attack(&point, "hero"));
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn summons_a_felinor_token_first_then_asks_so_the_token_s_lane_counts() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [{ "def": MENACE, "lane": 1 }] }), true);
                let menace = must_unit(&s, P2, 1);

                s.play(FEELINGS, json!({}));

                assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(TOKEN.to_string()));
                assert_eq!(s.state().pending.as_ref().map(|pending| pending.player_id), Some(P1));
                assert_eq!(pending_selections(&s), Some(at_selection(&menace)));
                s.answer(pick::instance(&menace));

                assert_eq!(s.card(&menace).controller, P1);
                assert_eq!(s.unit(P1, 2).map(|unit| unit.id), Some(menace.id.clone()));
            }

            #[test]
            fn s9_3_the_open_steal_prompt_survives_a_json_round_trip_and_resumes_through_reduce() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [{ "def": MENACE, "lane": 1 }] }), true);
                let menace = must_unit(&s, P2, 1);
                s.play(FEELINGS, json!({}));
                let paused = s.state().clone();
                let revived: GameState = serde_json::from_value(js(&paused)).expect("the state parses back");
                assert_eq!(revived, paused);

                let choice_id = revived.pending.as_ref().map(|pending| pending.id.clone()).unwrap_or_default();
                let result = reduce(
                    &revived,
                    &Action::new(
                        ActionBody::Answer {
                            choice_id,
                            selection: at_selection(&menace),
                        },
                        P1,
                        "feelings-round-trip",
                    ),
                );

                assert!(result.error.is_none());
                assert!(result.state.pending.is_none());
                assert!(result.state.work.is_empty());
                assert_eq!(find_instance(&result.state, &menace.id).map(|card| card.controller), Some(P1));
            }

            #[test]
            fn offers_only_permanents_in_such_lanes() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [{ "def": POINTMASTER, "lane": 1 }] }),
                    json!({ "field": [{ "def": MENACE, "lane": 2 }, { "def": VANILLA, "lane": 3 }] }),
                    true,
                );

                s.play(FEELINGS, json!({}));

                assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(TOKEN.to_string()));
                assert_eq!(pending_selections(&s), Some(at_selection(&must_unit(&s, P2, 2))));
            }

            #[test]
            fn a_full_board_summons_no_token_and_the_prompt_reads_the_lanes_as_they_are() {
                crate::register_all();
                let mut s = setup(
                    json!({ "field": [POINTMASTER, POINTMASTER, { "def": TIMMY, "lane": 3 }, POINTMASTER, POINTMASTER] }),
                    json!({ "field": [{ "def": MENACE, "lane": 3 }] }),
                    true,
                );

                s.play(FEELINGS, json!({}));

                assert!(!s.events().iter().any(|event| matches!(event, GameEvent::Summoned { .. })));
                assert_eq!(pending_selections(&s), Some(at_selection(&must_unit(&s, P2, 3))));
                let menace = must_unit(&s, P2, 3);
                s.answer(pick::instance(&menace));
                // No free zone: destroyed where it stands (R15, R4205000).
                assert_eq!(s.unit(P2, 3), None);
                s.expect_in_zone(&menace, "graveyard");
            }

            #[test]
            fn with_no_such_permanent_it_asks_nothing() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [{ "def": MENACE, "lane": 4 }] }), true);

                s.play(FEELINGS, json!({}));

                assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(TOKEN.to_string()));
                assert_no_prompt(&s);
                assert_eq!(must_unit(&s, P2, 4).controller, P2);
            }

            #[test]
            fn costs_3_refused_with_2_mana() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "field": [{ "def": MENACE, "lane": 1 }] }), true);
                crate::expect_costs(&mut s, FEELINGS, 3, json!({}));
            }

            #[test]
            fn r1081000_a_backrow_card_is_not_offered_so_with_only_one_no_prompt_opens() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "backrow": [{ "def": BEAR, "faceUp": false, "lane": 1 }] }), true);

                s.play(FEELINGS, json!({}));

                assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(TOKEN.to_string()));
                assert_no_prompt(&s);
                assert_eq!(s.card(BEAR).controller, P2);
            }

            #[test]
            fn r4353002_radiant_felinor_feelings_random_cast_never_steals_evasive_enemy() {
                use jackioh_engine::effects::cast_random;
                use jackioh_engine::resolve::{apply_effects, make_context, HookOptions};

                crate::register_all();
                let mut s = setup(
                    json!({}),
                    json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
                    true,
                );
                let menace = must_unit(&s, P2, 1);
                s.card_mut(&menace).granted_keywords.push(Keyword::Evasive);

                let mut events = Vec::new();
                let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
                {
                    let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                    let mut ctx = make_context(
                        &mut sink,
                        None,
                        HookOptions {
                            controller: Some(P1),
                            ..HookOptions::default()
                        },
                    );
                    apply_effects(
                        &[cast_random(json_as(json!({
                            "query": { "defId": FEELINGS },
                            "count": 1,
                            "radiant": true,
                        })))],
                        &mut ctx,
                    );
                    settle(&mut ctx.sink, SettleOptions::default());
                }
                s.state_mut().rng_cursor = rng.cursor();

                // The evasive Menace is no legal steal: no prompt opens.
                assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(TOKEN.to_string()));
                assert_no_prompt(&s);
                assert_eq!(must_unit(&s, P2, 1).controller, P2);

                // A random cast steals the non-evasive enemy in lane 2, never the evasive one in lane 1.
                let mut s2 = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 2 }] }),
                    json!({ "field": [{ "def": MENACE, "lane": 1 }, { "def": VANILLA, "lane": 2 }] }),
                    true,
                );
                let evasive_menace = must_unit(&s2, P2, 1);
                s2.card_mut(&evasive_menace).granted_keywords.push(Keyword::Evasive);
                let vanilla = must_unit(&s2, P2, 2);

                let mut events = Vec::new();
                let mut rng = Rng::new(&s2.state().seed, s2.state().rng_cursor);
                {
                    let mut sink = EngineSink::new(s2.state_mut(), &mut events, &mut rng);
                    let mut ctx = make_context(
                        &mut sink,
                        None,
                        HookOptions {
                            controller: Some(P1),
                            ..HookOptions::default()
                        },
                    );
                    apply_effects(
                        &[cast_random(json_as(json!({
                            "query": { "defId": FEELINGS },
                            "count": 1,
                            "radiant": true,
                        })))],
                        &mut ctx,
                    );
                    settle(&mut ctx.sink, SettleOptions::default());
                }
                s2.state_mut().rng_cursor = rng.cursor();

                assert_eq!(s2.unit(P1, 1).map(|unit| unit.def_id), Some(TOKEN.to_string()));
                assert!(s2.state().pending.is_none());
                assert_eq!(must_unit(&s2, P2, 1).controller, P2);
                assert_eq!(s2.card(&vanilla).controller, P1);
            }
        }

        mod giga_and_wide {
            use super::*;

            #[test]
            fn r8975000_a_giga_is_stolen_from_either_of_its_lanes() {
                crate::register_all();
                for mine in [1, 2] {
                    let mut s = setup(
                        json!({ "field": [{ "def": TIMMY, "lane": mine }] }),
                        json!({ "field": [{ "def": GIGA_BODY, "lane": 1 }] }),
                        false,
                    );
                    let giga = must_unit(&s, P2, 1);
                    assert_eq!(offered(&s), vec![giga.id.clone()], "lane {mine}");
                    s.play(FEELINGS, json!({ "targets": pick::instance(&giga) }));
                    assert_eq!(s.card(&giga).controller, P1, "lane {mine}");
                }
                let s = setup(
                    json!({ "field": [{ "def": TIMMY, "lane": 3 }] }),
                    json!({ "field": [{ "def": GIGA_BODY, "lane": 1 }] }),
                    false,
                );
                assert!(offered(&s).is_empty(), "a lane it does not fill");

                // Radiant: the token takes lane 2, the GIGA's second.
                let mut s = setup(
                    json!({ "field": [{ "def": POINTMASTER, "lane": 1 }] }),
                    json!({ "field": [{ "def": GIGA_BODY, "lane": 1 }] }),
                    true,
                );
                let giga = must_unit(&s, P2, 1);
                s.play(FEELINGS, json!({}));
                assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(TOKEN.to_string()));
                assert_eq!(pending_selections(&s), Some(at_selection(&giga)));
                s.answer(pick::instance(&giga));
                assert_eq!(s.card(&giga).controller, P1);
            }

            #[test]
            fn r8975000_a_giga_1_cost_unit_opens_both_its_lanes() {
                crate::register_all();
                for radiant in [false, true] {
                    let mut s = setup(
                        json!({ "field": [{ "def": GIGA_BODY, "lane": 1 }] }),
                        json!({ "field": [
                            { "def": VANILLA, "lane": 1 },
                            { "def": MENACE, "lane": 2 },
                            { "def": VANILLA, "lane": 4 },
                        ] }),
                        radiant,
                    );
                    let (first, second) = (must_unit(&s, P2, 1), must_unit(&s, P2, 2));
                    let both = vec![first.id.clone(), second.id.clone()];
                    if radiant {
                        s.play(FEELINGS, json!({}));
                        let prompt = pending_selections(&s).expect("the steal prompt");
                        assert_eq!(pick::instance_ids(&prompt), both);
                        s.answer(pick::instance(&second));
                    } else {
                        assert_eq!(offered(&s), both);
                        s.play(FEELINGS, json!({ "targets": pick::instance(&second) }));
                    }
                    assert_eq!(s.card(&second).controller, P1, "radiant {radiant}");
                }
            }

            #[test]
            fn r8975000_a_three_lane_unit_is_read_in_every_lane_on_either_side() {
                crate::register_all();
                // Theirs, in lanes 2 to 4.
                for mine in 1..=5 {
                    let mut s = setup(
                        json!({ "field": [{ "def": TIMMY, "lane": mine }] }),
                        json!({ "field": [{ "def": MR_WIDE, "lane": 2 }] }),
                        false,
                    );
                    let wide = must_unit(&s, P2, 2);
                    crate::stamp_wide(&mut s, &wide.id);
                    assert_eq!(offered(&s).contains(&wide.id), (2..=4).contains(&mine), "lane {mine}");
                    if mine == 4 {
                        s.play(FEELINGS, json!({ "targets": pick::instance(&wide) }));
                        assert_eq!(s.card(&wide).controller, P1);
                    }
                }
                // Yours, made (1), in lanes 2 to 4.
                let mut s = setup(
                    json!({ "field": [{ "def": MR_WIDE, "lane": 2, "costMod": -1 }] }),
                    json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }),
                    false,
                );
                let mine = must_unit(&s, P1, 2);
                crate::stamp_wide(&mut s, &mine.id);
                let theirs: Vec<String> = (2..=4).map(|lane| must_unit(&s, P2, lane).id).collect();
                assert_eq!(offered(&s), theirs);
            }

            #[test]
            fn r8975000_r767000_the_v0_4_0f_script_reads_the_anchor_lane() {
                crate::register_all();
                for scripts in [
                    super::super::super::script_v0_4_0f(),
                    crate::history::felinor_feelings_before_8975(),
                ] {
                    crate::under_kept(FEELINGS, scripts, || {
                        for (mine, stolen) in [(1, true), (2, false)] {
                            let s = setup(
                                json!({ "field": [{ "def": TIMMY, "lane": mine }] }),
                                json!({ "field": [{ "def": GIGA_BODY, "lane": 1 }] }),
                                false,
                            );
                            let giga = must_unit(&s, P2, 1);
                            assert_eq!(offered(&s).contains(&giga.id), stolen, "lane {mine}");
                        }
                    });
                }
            }
        }

        /// R767000: the v0.4.0f replays' scripts.
        mod v0_4_0f {
            use super::*;

            fn kept(run: impl FnOnce()) {
                crate::under_kept(FEELINGS, super::super::super::script_v0_4_0f(), run);
            }

            #[test]
            fn r767000_a_backrow_card_in_that_lane_may_be_taken_face_down_included_and_lands_in_your_backrow() {
                kept(|| {
                    let mut s = setup(
                        json!({ "field": [{ "def": TIMMY, "lane": 4 }] }),
                        json!({ "backrow": [{ "def": BEAR, "faceUp": false, "lane": 4 }] }),
                        false,
                    );
                    let bear = s.card(BEAR).clone();
                    assert_eq!(offered(&s), vec![bear.id.clone()]);

                    s.play(FEELINGS, json!({ "targets": pick::instance(&bear) }));

                    assert_eq!(s.backrow(P1, 4).map(|card| card.id), Some(bear.id.clone()));
                    assert_eq!(s.card(&bear).controller, P1);
                });
            }

            #[test]
            fn r33_a_stolen_face_down_trap_is_read_by_you_from_then_on_and_no_longer_by_its_owner() {
                kept(|| {
                    let mut s = setup(
                        json!({ "field": [{ "def": TIMMY, "lane": 4 }] }),
                        json!({ "backrow": [{ "def": BEAR, "faceUp": false, "lane": 4 }] }),
                        false,
                    );
                    let bear = s.card(BEAR).clone();
                    let before = serde_json::to_string(&s.view(P1).opponent.backrow).expect("views serialize");
                    assert!(!before.contains(BEAR));

                    s.play(FEELINGS, json!({ "targets": pick::instance(&bear) }));

                    let mine = serde_json::to_string(&s.view(P1).you.backrow).expect("views serialize");
                    assert!(mine.contains(BEAR));
                    let theirs = serde_json::to_string(&s.view(P2).opponent.backrow).expect("views serialize");
                    assert!(!theirs.contains(BEAR));
                });
            }

            #[test]
            fn r177_radiant_a_face_down_option_in_the_prompt_names_no_card_in_your_view() {
                kept(|| {
                    let mut s = setup(json!({}), json!({ "backrow": [{ "def": BEAR, "faceUp": false, "lane": 1 }] }), true);

                    s.play(FEELINGS, json!({}));

                    assert!(s.state().pending.is_some());
                    let pending = serde_json::to_string(&s.view(P1).pending).expect("views serialize");
                    assert!(pending.contains(&format!("\"{}\"", s.card(BEAR).id)));
                    assert!(!serde_json::to_string(&s.view(P1)).expect("views serialize").contains(BEAR));
                    let bear = s.card(BEAR).clone();
                    s.answer(pick::instance(&bear));
                    assert_eq!(s.backrow(P1, 1).map(|card| card.def_id), Some(BEAR.to_string()));
                });
            }
        }
    }
}
