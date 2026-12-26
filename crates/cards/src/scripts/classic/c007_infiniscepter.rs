//! C #7 InfiniScepter (SPEC §8.6 row 7, R386, R453, R57, R102, R2476000).
//! The Cry (a Field Spell's, as #73 Anti-oneshot Armor's) declares a hand pick (R81): a Spell whose cost
//! now (R65; an X Spell 0) is within `costLimit`, a `targetChecks` rule (§10.6) since Degrade and Upgrade
//! move it. It exiles the card and remembers its definition, Radiant flag and printed numbers (R8973000; `memory.scepter`); with
//! none the play is legal (R90) and it never activates. Activate (R384), once a turn, casts a free fresh
//! copy (§6.3 Cast, `castNew`), a play where the activation is not (R70), Radiant flag kept,
//! targets prompted as the cast begins (R81), into your graveyard (R87). Leaving clears the memory
//! (R78). R520: an X-cost copy takes the X its caster picks, 1 to their mana (R348), paying nothing.

use jackioh_engine::effects::{cast_copy, exile, instance_of, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-007";

const SCEPTER: &str = "scepter";
const WITHIN_LIMIT: &str = "spellWithinLimit";

/// Read as `query::recalled` reads it (a fused card's running ingredient's own key, R102); the memory
/// is JSON, so it is narrowed, never cast.
fn held_spell(self_: Option<&CardInstance>, data: &IndexMap<String, Value>) -> Option<CopiedCard> {
    let held = self_?
        .memory
        .get(&jackioh_engine::work::part_memory_key(data, SCEPTER))?;
    let held = held.as_object()?;
    let def_id = held.get("defId")?.as_str()?;
    Some(CopiedCard {
        def_id: def_id.to_string(),
        radiant: held.get("radiant") == Some(&Value::Bool(true)),
        stamped: held.get("stamped").map(|numbers| json_as(numbers.clone())),
    })
}

/// At the cost it would be played for now (R65).
fn within_limit(args: TargetCheckArgs<'_>) -> bool {
    let Some(candidate) = args.candidate else {
        return false;
    };
    let limit = HookArgs {
        state: args.state,
        self_: args.self_,
        radiant: args.radiant,
    };
    matches!(candidate.zone, Zone::Hand { .. })
        && def_of(Some(args.state), &candidate.def_id).type_ == CardType::Spell
        && effective_cost(args.state, candidate, Default::default()) <= param(&limit, "costLimit")
}

/// R2476000: the held Spell by name ("Radiant " before a Radiant one), or the dash when the Cry found
/// none (R90); on the field only (R78 clears it). Picked from a hidden hand, it lies in the public exile.
/// A fused Scepter's ingredient reads its own memory (R102).
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let held = held_spell(Some(ctx.self_), &IndexMap::new());
        vec![card_preview(
            ctx.state,
            "that Spell",
            held.as_ref().map(|held| (held.def_id.as_str(), held.radiant)),
        )]
    })
}

fn cry(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let Some(picked) = instance_of(ctx, &json_as(json!({ "of": "chosen" }))) else {
        return vec![];
    };
    vec![
        remember(json_as(json!({ "key": SCEPTER, "value": CopiedCard::of(&picked) }))),
        exile(json_as(json!({ "target": { "of": "chosen" } }))),
    ]
}

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl::hand(
            1,
            1,
            json!({ "of": ["hand"], "type": "Spell", "check": WITHIN_LIMIT }),
        )],
        target_checks: IndexMap::from([(WITHIN_LIMIT, target_check(within_limit))]),
        cry: Some(hook(|ctx| cry(ctx))),
        preview: Some(preview()),
        activations: vec![ActivationDecl {
            id: "cast-copy".to_string(),
            label: "Cast a copy of that Spell".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: Some(condition_hook(|c| held_spell(Some(c.self_), &IndexMap::new()).is_some())),
            has: None,
            run: hook(|_ctx| {
                vec![cast_copy(CastHow::default(), |ctx| held_spell(ctx.live_self(), &ctx.data))]
            }),
        }],
        ..Script::default()
    };

    let radiant = base.clone();

    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SCEPTER: &str = "classic-007";
    const CALL: &str = "core-069";
    const FLAME: &str = "classic-016"; // Book of Flame: targeted
    const DIVIDEND: &str = "core-024"; // Efficiency Dividend: an X Spell with modes
    const JAMMED: &str = "core-036"; // Magic Jammed: a backrow target
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const VANILLA: &str = "core-008";
    const FILLER: &str = "core-010"; // Rapid Replenish: a Spell
    const TUTOR: &str = "core-051"; // KY's Private Tutor: opens a type prompt as it resolves
    const EXPERIMENT: &str = "core-085"; // Unlicensed Experimentation: fuses

    fn setup(p1: Value, radiant_face: bool, p2: Value) -> Scenario {
        scenario(json!({
            "p1": merged(
                json!({
                    "hand": [{ "def": SCEPTER, "radiant": radiant_face }, FILLER],
                    "library": [VANILLA, VANILLA, VANILLA, VANILLA],
                    "health": 20,
                }),
                p1,
            ),
            "p2": merged(json!({ "hand": [FILLER], "library": [VANILLA, VANILLA] }), p2),
        }))
    }

    /// Stockpile made (1): it draws 2 and heals 5.
    fn cheap_stockpile() -> Value {
        json!({ "def": STOCKPILE, "costMod": -1 })
    }

    fn activations(s: &Scenario, player: PlayerId) -> Vec<Value> {
        let card = s.card(SCEPTER).id.clone();
        legal_actions(s.state(), player)
            .iter()
            .map(js)
            .filter(|action| action["type"] == "activate" && action["instanceId"] == card.as_str())
            .collect()
    }

    fn remembered(s: &Scenario, card: &str) -> Option<Value> {
        s.card(card).memory.get("scepter").cloned()
    }

    mod c_n7_infiniscepter {
        use super::*;

        mod base_the_cry {
            use super::*;

            #[test]
            fn r81_exiles_the_1_cost_or_less_spell_picked_in_the_play_action_and_remembers_it() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, SPELL, FILLER] }), false, json!({}));
                let spell = s.card(SPELL).clone();

                s.play(SCEPTER, json!({ "zone": 1, "targets": pick::instance(&spell) }));

                s.expect_in_zone(&spell, "exile");
                assert_eq!(remembered(&s, SCEPTER), Some(json!({ "defId": SPELL, "radiant": false })));
            }

            /// R2476000: to both seats; nothing in hand.
            #[test]
            fn r2476000_it_names_the_spell_it_holds_after_that_spell() {
                crate::register_all();
                for radiant in [false, true] {
                    let mut s = setup(
                        json!({ "hand": [card_spec(SCEPTER, radiant), card_spec(SPELL, true), FILLER] }),
                        false,
                        json!({}),
                    );
                    let scepter = s.card(SCEPTER).id.clone();
                    assert!(crate::preview_seen(&s, P1, &scepter).is_empty(), "radiant {radiant}");
                    let targets = pick::instance(s.card(SPELL));
                    s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                    let named = vec![("that Spell".to_string(), 1, Some(format!("Radiant {SPELL}")))];
                    assert_eq!(crate::preview_seen(&s, P1, &scepter), named, "radiant {radiant}");
                    assert_eq!(crate::preview_seen(&s, P2, &scepter), named, "radiant {radiant}");
                }
            }

            #[test]
            fn r57_remembers_the_spell_s_radiant_flag() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, card_spec(SPELL, true), FILLER] }), false, json!({}));

                let targets = pick::instance(s.card(SPELL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));

                assert_eq!(remembered(&s, SCEPTER), Some(json!({ "defId": SPELL, "radiant": true })));
            }

            #[test]
            fn s10_6_a_2_cost_spell_a_unit_or_a_spell_elsewhere_is_no_pick_for_it() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, CALL, TIMMY, FILLER] }), false, json!({}));
                let card = s.card(SCEPTER).id.clone();
                let offered: Vec<String> = legal_actions(s.state(), P1)
                    .iter()
                    .map(js)
                    .filter(|action| action["type"] == "play" && action["instanceId"] == card.as_str())
                    .flat_map(|action| action["targets"].as_array().cloned().unwrap_or_default())
                    .filter(|selection| selection["pick"] == "instance")
                    .filter_map(|selection| selection["instanceId"].as_str().map(str::to_string))
                    .collect();

                assert!(!offered.contains(&s.card(CALL).id));
                assert!(!offered.contains(&s.card(TIMMY).id));
                assert!(offered.contains(&s.card(FILLER).id));
                s.expect_refused(|s| {
                    let targets = pick::instance(s.card(CALL));
                    s.play(SCEPTER, json!({ "zone": 1, "targets": targets }))
                });
            }

            #[test]
            fn r90_with_no_such_spell_the_play_is_legal_the_cry_does_nothing_and_it_can_never_activate() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, CALL, TIMMY] }), false, json!({}));

                s.play(SCEPTER, json!({ "zone": 1 }));

                s.expect_in_zone(SCEPTER, "field");
                assert!(remembered(&s, SCEPTER).is_none());
                assert_eq!(activations(&s, P1).len(), 0);
                s.expect_refused(|s| s.activate(SCEPTER, json!({})));
            }

            #[test]
            fn the_exiled_card_stays_in_exile_after_the_copies_are_cast() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, SPELL, FILLER] }), false, json!({}));
                let spell = s.card(SPELL).clone();

                s.play(SCEPTER, json!({ "zone": 1, "targets": pick::instance(&spell) })).activate(SCEPTER, json!({}));

                s.expect_in_zone(&spell, "exile");
            }

            #[test]
            fn r386_an_upgrade_of_its_cost_limit_admits_a_2_cost_spell() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, CALL, FILLER] }), false, json!({}));
                step_param(s.card_mut(SCEPTER), "costLimit", 1);

                let targets = pick::instance(s.card(CALL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));

                s.expect_in_zone(CALL, "exile");
            }
        }

        mod base_the_activate {
            use super::*;

            #[test]
            fn r70_casts_a_fresh_copy_free_and_counted_as_a_play_the_copy_lands_in_your_graveyard_r87() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, cheap_stockpile(), FILLER] }), false, json!({}));
                let spell = s.card(STOCKPILE).clone();
                s.play(SCEPTER, json!({ "zone": 1, "targets": pick::instance(&spell) }));
                let played = s.state().players.p1.turn_log.cards_played;

                s.activate(SCEPTER, json!({}));

                assert_eq!(s.last_count("drawn"), 2);
                s.expect_health(P1, 25);
                s.expect_mana(P1, 4);
                assert_eq!(s.state().players.p1.turn_log.cards_played, played + 1);
                let copies: Vec<CardInstance> =
                    s.pile(P1, "graveyard").into_iter().filter(|card| card.def_id == STOCKPILE).collect();
                assert_eq!(copies.len(), 1);
                assert_ne!(copies.first().map(|card| card.id.clone()), Some(spell.id.clone()));
            }

            #[test]
            fn r81_the_copy_s_targets_are_chosen_in_a_prompt_as_the_cast_begins_the_action_carries_none() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, FLAME, FILLER] }), false, json!({}));
                let targets = pick::instance(s.card(FLAME));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));

                s.activate(SCEPTER, json!({}));
                assert_eq!(s.state().pending.as_ref().map(|pending| pending.player_id), Some(P1));
                s.answer(json!([{ "pick": "hero", "player": "p2" }]));

                s.expect_health(P2, 26);
            }

            #[test]
            fn r57_a_radiant_spell_s_copy_is_cast_on_its_radiant_face() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, card_spec(FLAME, true), FILLER] }), false, json!({}));
                let targets = pick::instance(s.card(FLAME));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));

                s.activate(SCEPTER, json!({})).answer(json!([{ "pick": "hero", "player": "p2" }]));

                s.expect_health(P2, 22);
            }

            #[test]
            fn r384_usable_the_turn_it_is_played_once_per_turn_a_second_is_refused_and_not_listed_back_next_turn() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, SPELL, FILLER] }), false, json!({}));
                let targets = pick::instance(s.card(SPELL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));

                s.activate(SCEPTER, json!({}));
                assert_eq!(activations(&s, P1).len(), 0);
                s.expect_refused(|s| s.activate(SCEPTER, json!({})));

                s.end_turn().end_turn();
                assert_eq!(s.state().active, P1);
                assert!(!activations(&s, P1).is_empty());
            }

            #[test]
            fn r384_only_in_its_controller_s_own_turn() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, SPELL, FILLER] }), false, json!({ "hand": [FILLER, VANILLA] }));
                let targets = pick::instance(s.card(SPELL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                assert!(!activations(&s, P1).is_empty());

                s.end_turn();

                assert_eq!(s.state().active, P2);
                assert_eq!(activations(&s, P1).len(), 0);
                s.expect_refused(|s| s.activate(SCEPTER, json!({})));
            }

            #[test]
            fn r384_not_while_a_prompt_is_open() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, SPELL, TUTOR, FILLER] }), false, json!({}));
                let targets = pick::instance(s.card(SPELL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                assert!(!activations(&s, P1).is_empty());

                s.play(TUTOR, json!({}));

                assert_eq!(s.state().pending.as_ref().map(|pending| pending.player_id), Some(P1));
                assert_eq!(activations(&s, P1).len(), 0);
                s.expect_refused(|s| s.activate(SCEPTER, json!({})));
            }

            #[test]
            fn r384_the_activation_is_no_play_it_adds_nothing_to_the_turn_s_plays_beyond_the_cast() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, SPELL, FILLER] }), false, json!({}));
                let targets = pick::instance(s.card(SPELL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                let before = s.state().players.p1.turn_log.cards_played;

                s.activate(SCEPTER, json!({}));

                let plays: Vec<Value> =
                    s.last_events().iter().map(js).filter(|event| event["type"] == "cardPlayed").collect();
                assert_eq!(plays.len(), 1);
                assert!(matches_object(&plays[0], &json!({ "defId": SPELL })));
                assert_eq!(s.state().players.p1.turn_log.cards_played, before + 1);
            }

            #[test]
            fn r78_leaving_the_field_clears_what_it_remembered() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, SPELL, FILLER] }), false, json!({ "hand": [JAMMED, FILLER] }));
                let targets = pick::instance(s.card(SPELL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                let scepter = s.card(SCEPTER).clone();

                s.end_turn();
                s.play(JAMMED, json!({ "targets": pick::instance(&scepter) }));

                s.expect_in_zone(&scepter, "graveyard");
                assert!(s.card(&scepter).memory.get("scepter").is_none());
            }

            #[test]
            fn r520_an_x_cost_spell_it_holds_is_cast_with_the_x_its_caster_picks_from_1_to_their_current_mana() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [SCEPTER, DIVIDEND, FILLER] }), false, json!({}));
                // In hand an X Spell costs 0 (R65), so it is within the limit.
                let targets = pick::instance(s.card(DIVIDEND));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                s.expect_mana(P1, 4);

                s.activate(SCEPTER, json!({}));
                let asked = s.state().pending.clone();
                assert_eq!(asked.as_ref().map(|pending| pending.player_id), Some(P1));
                let selections: Option<Vec<Value>> =
                    asked.map(|pending| pending.options.iter().map(|option| js(&option.selection)).collect());
                let expected: Vec<Value> =
                    [1, 2, 3, 4].iter().map(|n| json!({ "pick": "mode", "option": n.to_string() })).collect();
                assert_eq!(selections, Some(expected));
                s.answer(json!("3"));
                // The mana mode names no target (R5691009).
                s.answer(json!("mana"));

                assert_eq!(s.state().players.p1.mana.next_turn_mod, 3);
                s.expect_mana(P1, 4);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r386_its_limit_is_2_a_2_cost_spell_may_be_exiled_and_cast() {
                crate::register_all();
                let mut s = setup(
                    json!({ "hand": [card_spec(SCEPTER, true), CALL, FILLER], "library": [TIMMY, TIMMY, VANILLA] }),
                    true,
                    json!({}),
                );

                let targets = pick::instance(s.card(CALL));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                s.expect_in_zone(CALL, "exile");
                s.activate(SCEPTER, json!({}));

                assert!(s.last_count("summoned") > 0);
            }

            #[test]
            fn a_3_cost_spell_is_still_no_pick_for_it() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [card_spec(SCEPTER, true), HIT_JOB, FILLER] }), true, json!({}));

                s.expect_refused(|s| {
                    let targets = pick::instance(s.card(HIT_JOB));
                    s.play(SCEPTER, json!({ "zone": 1, "targets": targets }))
                });
            }

            #[test]
            fn r386_a_degrade_of_the_radiant_limit_to_1_refuses_a_2_cost_spell() {
                crate::register_all();
                let mut s = setup(json!({ "hand": [card_spec(SCEPTER, true), CALL, FILLER] }), true, json!({}));
                step_param(s.card_mut(SCEPTER), "costLimit", -1);

                s.expect_refused(|s| {
                    let targets = pick::instance(s.card(CALL));
                    s.play(SCEPTER, json!({ "zone": 1, "targets": targets }))
                });
                let targets = pick::instance(s.card(FILLER));
                s.play(SCEPTER, json!({ "zone": 1, "targets": targets }));
                s.expect_in_zone(FILLER, "exile");
            }

            #[test]
            fn the_radiant_face_still_picks_from_your_hand_only() {
                crate::register_all();
                let mut s = setup(
                    json!({ "hand": [card_spec(SCEPTER, true), FILLER], "graveyard": [SPELL] }),
                    true,
                    json!({}),
                );
                let Some(grave) = s.pile(P1, "graveyard").into_iter().next() else {
                    panic!("fixture");
                };

                s.expect_refused(|s| s.play(SCEPTER, json!({ "zone": 1, "targets": pick::instance(&grave) })));
            }
        }

        mod r102_fused {
            use super::*;

            #[test]
            fn r102_a_fuse_that_keeps_it_still_lets_it_cast_the_spell_its_own_cry_remembered() {
                crate::register_all();
                let mut s = setup(
                    json!({ "hand": [SCEPTER, cheap_stockpile(), FILLER], "backrow": [{ "def": EXPERIMENT, "faceUp": false, "lane": 1 }] }),
                    false,
                    json!({ "hand": [MANA_WELL, FILLER] }),
                );
                let scepter = s.card(SCEPTER).id.clone();
                let targets = pick::instance(s.card(STOCKPILE));
                s.play(SCEPTER, json!({ "zone": 2, "targets": targets }));
                s.end_turn();
                // Experimentation fuses their Mana Well onto your one Field Spell:
                s.play(MANA_WELL, json!({ "zone": 3 }));
                s.end_turn();
                let fused = s.card(&scepter).clone();
                assert_eq!(js(&fused_id_parts(Some(s.state()), &fused.def_id)), json!([MANA_WELL, SCEPTER]));
                // R77: what its Cry remembered moved with its text, to the place that text now runs at.
                assert!(fused.memory.get("scepter").is_none());
                assert_eq!(
                    fused.memory.get("scepter@1").cloned(),
                    Some(json!({ "defId": STOCKPILE, "radiant": false }))
                );
                let listed: Vec<Value> = legal_actions(s.state(), P1)
                    .iter()
                    .map(js)
                    .filter(|action| action["type"] == "activate" && action["instanceId"] == scepter.as_str())
                    .collect();
                assert_eq!(listed, vec![json!({ "type": "activate", "instanceId": scepter, "ability": "cast-copy" })]);

                s.activate(&scepter, json!({}));

                assert_eq!(s.last_count("drawn"), 2);
                s.expect_health(P1, 25);
                assert_eq!(
                    s.pile(P1, "graveyard").iter().filter(|card| card.def_id == STOCKPILE).count(),
                    1
                );
            }
        }
    }

    #[test]
    fn r8973000_it_remembers_the_numbers_and_each_copy_it_casts_has_them() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = setup(json!({ "hand": [card_spec(SCEPTER, radiant), crate::JOLT, FILLER] }), false, json!({}));
            let jolt = s.card(crate::JOLT).id.clone();
            let numbers = IndexMap::from([("cost".to_string(), 1), ("damage".to_string(), 7)]);
            s.card_mut(&jolt).stamped = Some(numbers);
            s.card_mut(&jolt).fixed_x = Some(1);
            s.play(SCEPTER, json!({ "zone": 1, "targets": pick::id(&jolt) }));
            assert_eq!(
                remembered(&s, SCEPTER),
                Some(json!({ "defId": crate::JOLT, "radiant": false, "stamped": { "cost": 1, "damage": 7 } }))
            );
            let before = s.state().players[P2].hero.health;
            s.activate(SCEPTER, json!({}));
            assert_eq!(s.state().pending.as_ref().map(|asked| asked.kind), Some(PromptKind::Target), "no X asked");
            s.answer(pick::hero(P2));
            assert_eq!(s.state().players[P2].hero.health, before - 7);
        }
    }
}
