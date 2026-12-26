//! SPEC §8.15 S++ #36 Starport (R1852000, R4751000, R4353021, R384, R64, R5687000, R5966000, R767000,
//! R7203003). Until #9280 it Overloaded (2) on a play only; Activate summons a Radi and triggers its Cry.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-036";

const RADI: &str = "stinkyscapeplus-060";

const USES: i32 = 1;

fn radi_cry() -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| {
            summoned_so_far(ctx)
                .into_iter()
                .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| identity_of(&card.def_id) == RADI))
                .collect()
        }),
        each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
    })
}

fn summon_radi(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: "summonRadi".to_string(),
        label: if radiant {
            "Summon a Radiant Radi".to_string()
        } else {
            "Summon a Radi".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: Some(condition_hook(move |c| {
            // R430, R5966000: the Radi's whole fit (a GIGA's four zones).
            summon_lands_for(c.state, c.controller, RADI, radiant)
        })),
        has: None,
        run: hook(move |_ctx| {
            vec![
                summon(json_as(json!({ "defId": RADI, "radiant": radiant }))),
                radi_cry(),
            ]
        }),
    }
}

fn hangar(radiant: bool, overload: bool) -> Script {
    Script {
        activations: vec![summon_radi(radiant)],
        // A triggered Cry (a launch's) is no play: no Overload.
        cry: overload.then(|| {
            hook(|ctx| {
                if ctx.mana_before_play.is_none() {
                    return vec![];
                }
                vec![next_turn_mana(json_as(json!({ "amount": -param(ctx, "mana") })))]
            })
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hangar(false, false),
        radiant: hangar(true, false),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: hangar(false, true),
        radiant: hangar(true, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;
    use crate::{
        built_starship, filler, launch_starship, merged, next_turn_of, run_as, scenario, upgrade_number,
    };

    const RADI: &str = "stinkyscapeplus-060";
    const OVERLOAD: i32 = 2;

    fn side(p1: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "above-sky-hangar",
            "p1": merged(json!({ "hand": [FILLER], "library": filler(4), "mana": 10 }), p1),
            "p2": idle(),
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn in_hand(radiant: bool) -> Scenario {
        side(json!({ "hand": [card_spec(ID, radiant), FILLER] }))
    }

    fn on_field(radiant: bool) -> Scenario {
        side(json!({ "field": [card_spec(ID, radiant)] }))
    }

    /// R767000: `run` under the script kept before #9280, whose definition declared its Overload as `mana`.
    fn before_9280<T>(run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(
            ID,
            super::script_before_9280(),
            |def| {
                def.params = json_as(json!([
                    { "key": "mana", "base": OVERLOAD, "radiant": OVERLOAD, "better": "down", "step": 1, "min": 1 }
                ]));
            },
            run,
        )
    }

    fn overload_of(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player].mana.next_turn_mod
    }

    fn radis(s: &Scenario) -> Vec<CardInstance> {
        units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == RADI)
            .cloned()
            .collect()
    }

    fn radis_summoned(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == RADI))
            .count()
    }

    /// The Radi's Cry asks p1 its Discover; this answers it with the first option.
    fn answer_radis_cry(s: &mut Scenario) {
        let pending = must(s.state().pending.clone(), "the Radi's Cry asks its Discover");
        assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
        let first = nonempty(s.prompt_modes(), "the Discover's options").remove(0);
        s.answer(json!(first));
        assert!(s.state().pending.is_none(), "one Discover, answered");
    }

    mod base {
        use super::*;

        #[test]
        fn r4751000_played_it_is_1_6_and_overloads_nothing() {
            let mut s = in_hand(false);
            s.play(ID, json!({ "zone": 1 }));
            let hangar = s.unit_at(P1, 1).id;
            s.expect_stats(hangar.as_str(), json!({ "attack": 1, "health": 6 }));
            assert_eq!(overload_of(&s, P1), 0);
        }

        #[test]
        fn r4751000_r7203003_played_before_issue_9280_it_overloaded_2() {
            before_9280(|| {
                let mut s = in_hand(false);
                s.play(ID, json!({ "zone": 1 }));
                assert_eq!(overload_of(&s, P1), -OVERLOAD);
                assert_eq!(overload_of(&s, P2), 0, "its own side");
            });
        }

        #[test]
        fn r4751000_r7203003_before_issue_9280_the_turn_after_its_play_had_2_less_mana() {
            before_9280(|| {
                let mut s = in_hand(false);
                s.play(ID, json!({ "zone": 1 }));
                next_turn_of(&mut s, P1);
                let mana = s.state().players[P1].mana;
                assert_eq!(mana.current, (mana.max - OVERLOAD).max(0));
                assert_eq!(mana.next_turn_mod, 0, "paid once");
            });
        }

        #[test]
        fn before_issue_9280_the_overload_was_its_declared_mana() {
            before_9280(|| {
                let mut s = in_hand(false);
                let mana = upgrade_number(&mut s, ID, "mana");
                assert_eq!(mana, OVERLOAD - 1);
                s.play(ID, json!({ "zone": 1 }));
                assert_eq!(overload_of(&s, P1), -mana);
            });
        }

        #[test]
        fn r5687000_before_issue_9280_summoned_it_overloaded_nothing() {
            before_9280(|| {
                let mut s = side(json!({}));
                run_as(
                    &mut s,
                    jackioh_engine::effects::summon(json_as(json!({ "defId": ID }))),
                    P1,
                );
                assert_eq!(s.unit_at(P1, 1).def_id, ID, "the summon landed");
                assert_eq!(overload_of(&s, P1), 0);
            });
        }

        #[test]
        fn r5687000_before_issue_9280_a_starship_holding_it_launched_with_no_overload() {
            before_9280(|| {
                let pieces = json!([{ "def": ID, "lane": 1 }]);
                let (mut s, ship) = built_starship("above-sky-hangar-launch", pieces, json!({}), json!({}));
                launch_starship(&mut s, &ship);
                assert_eq!(
                    launched_starship_of(s.state(), P1).map(|launched| launched.id.clone()),
                    Some(ship)
                );
                assert_eq!(overload_of(&s, P1), 0);
            });
        }

        #[test]
        fn r5687000_before_issue_9280_its_activate_paid_no_overload() {
            before_9280(|| {
                let mut s = on_field(false);
                s.activate(ID, json!({}));
                answer_radis_cry(&mut s);
                assert_eq!(overload_of(&s, P1), 0);
            });
        }

        #[test]
        fn activate_summons_a_base_radi_and_triggers_its_cry() {
            let mut s = on_field(false);
            s.activate(ID, json!({}));
            let summoned = radis(&s);
            assert_eq!(summoned.len(), 1, "one Radi");
            assert!(!summoned[0].radiant, "the base face summons a base Radi");
            answer_radis_cry(&mut s);
        }

        #[test]
        fn r384_it_activates_once_a_turn() {
            let mut s = on_field(false);
            s.activate(ID, json!({}));
            answer_radis_cry(&mut s);
            s.expect_refused(|s| s.activate(ID, json!({})));
            assert_eq!(radis_summoned(&s), 1);
        }

        #[test]
        fn r384_on_your_next_turn_it_activates_again() {
            let mut s = on_field(false);
            s.activate(ID, json!({}));
            answer_radis_cry(&mut s);
            next_turn_of(&mut s, P1);
            s.activate(ID, json!({}));
            answer_radis_cry(&mut s);
            assert_eq!(radis_summoned(&s), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4751000_played_it_is_2_12_and_overloads_nothing() {
            let mut s = in_hand(true);
            s.play(ID, json!({ "zone": 1 }));
            let hangar = s.unit_at(P1, 1).id;
            s.expect_stats(hangar.as_str(), json!({ "attack": 2, "health": 12 }));
            assert_eq!(overload_of(&s, P1), 0);
        }

        #[test]
        fn r4751000_r7203003_played_before_issue_9280_it_overloaded_2() {
            before_9280(|| {
                let mut s = in_hand(true);
                s.play(ID, json!({ "zone": 1 }));
                assert_eq!(overload_of(&s, P1), -OVERLOAD);
            });
        }

        #[test]
        fn activate_summons_a_radiant_radi_and_triggers_its_cry() {
            let mut s = on_field(true);
            s.activate(ID, json!({}));
            let summoned = radis(&s);
            assert_eq!(summoned.len(), 1, "one Radi");
            assert!(summoned[0].radiant, "the Radiant face summons a Radiant Radi");
            answer_radis_cry(&mut s);
        }
    }

    #[test]
    fn r5687000_before_issue_9280_a_triggered_cry_paid_no_overload() {
        before_9280(|| {
            let mut s = on_field(false);
            let hangar = s.unit_at(P1, 1).id;
            let cry = jackioh_engine::effects::trigger_cry(json_as(json!({ "instanceId": hangar })));
            run_as(&mut s, cry, P1);
            assert_eq!(overload_of(&s, P1), 0);
        });
    }

    #[test]
    fn r5687000_a_full_row_offers_no_activate() {
        let body = "stand-in (1) 1/1";
        let full = side(json!({ "field": [ID, body, body, body, body] }));
        assert!(full.activations_of(ID).is_empty());
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        let body = "stand-in (1) 1/1";
        for radiant in [false, true] {
            let hangar = json!(card_spec(ID, radiant));
            let mut s = side(json!({ "field": [hangar, body, body, body] }));
            crate::hold_lasting_giga(&mut s, P1);
            assert!(s.activations_of(ID).is_empty(), "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, json!({})));
            assert_eq!(radis_summoned(&s), 0, "radiant {radiant}");

            let mut s = side(json!({ "field": [hangar, body, body] }));
            crate::hold_lasting_giga(&mut s, P1);
            assert!(!s.activations_of(ID).is_empty(), "radiant {radiant}");
            s.activate(ID, json!({}));
            let radi = s.unit_at(P1, 4);
            assert_eq!(radi.def_id, RADI, "radiant {radiant}");
            assert_eq!(radi.giga, Some(true), "radiant {radiant}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        crate::under_kept(ID, crate::history::above_sky_hangar_before_5966(), || {
            let body = "stand-in (1) 1/1";
            for radiant in [false, true] {
                let mut s = side(json!({ "field": [card_spec(ID, radiant), body, body, body] }));
                crate::hold_lasting_giga(&mut s, P1);
                assert!(!s.activations_of(ID).is_empty(), "radiant {radiant}");
            }
        });
    }
}
