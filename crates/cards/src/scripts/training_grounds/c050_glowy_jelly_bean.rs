//! SPEC §8.11 Training Grounds #50 Legacy: Glowy Jelly Bean (R1420, R2194000, R2195003, R2511000, R2511001, R4665006, R767000,
//! R386, R6510010).
//! A copy of Core #26 (SPEC §8.2, §8) at the foundation's commit, patched alone. R6510010: since issue #6510 the base
//! face makes one card in hand Radiant and the Radiant face two, with no surcharge; `script_before_6510` keeps
//! R4665006's patch, one pick on each face and the base face's pick then taking `setCostMod` of the declared
//! `surcharge` (R386), as #72 Reminisce prices a chosen hand card. The pick is a DECLARED `hand` choice in the play's `targets`
//! (R81). R90: it offers only the chooser's own hand (§9.1), never the bean or a card twice. R74: the radiant
//! flag is the whole model, so the swap happens in hand (§5.2); an already Radiant card is untouched (§6.3).
//! `script_v0_6_12c` keeps the earlier copy, the same picks as now: with one other card in hand the Radiant
//! face's second pick fizzles and the spell still counts as played.

use jackioh_engine::effects::set_cost_mod;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-050";

/// `picks` hand cards made Radiant; with `surcharges`, each then costs the declared `surcharge` more.
fn glowy_jelly_bean(picks: i32, surcharges: bool) -> Script {
    Script {
        targets: vec![TargetDecl::hand(picks, picks, json!({ "of": ["hand"] }))],
        cry: Some(hook(move |ctx| {
            let surcharge = if surcharges { param(&*ctx, "surcharge") } else { 0 };
            let mut effects = Vec::new();
            for index in 0..picks {
                let chosen = json!({ "of": "chosen", "index": index });
                effects.push(set_radiant(json_as(json!({ "target": chosen }))));
                if surcharge != 0 {
                    // R4: only a card still in a hand is priced; a Backdoor steal into a full hand burns it (R766).
                    let price = json!({ "target": chosen, "amount": surcharge, "inHandOnly": true });
                    effects.push(set_cost_mod(json_as(price)));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: glowy_jelly_bean(1, false),
        radiant: glowy_jelly_bean(2, false),
    }
}

/// R767000, R4665006: from v0.6.13 to issue #6510, one pick on each face, the base face's surcharged.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: glowy_jelly_bean(1, true),
        radiant: glowy_jelly_bean(1, false),
    }
}

/// R767000, R4665006: through v0.6.12c, one pick on the base face, two on Radiant, no surcharge; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_12c() -> CardScripts {
    CardScripts {
        base: glowy_jelly_bean(1, false),
        radiant: glowy_jelly_bean(2, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const TWO_FACED: &str = "stand-in (3) 6/8 R12/16";

    fn radiant_hand(state: &GameState) -> Vec<String> {
        state
            .players
            .p1
            .hand
            .iter()
            .filter(|card| card.radiant)
            .map(|card| card.id.clone())
            .collect()
    }

    fn hand_id_of(state: &GameState, def_id: &str) -> String {
        match state.players.p1.hand.iter().find(|held| held.def_id == def_id) {
            Some(card) => card.id.clone(),
            None => panic!("no {def_id} in p1's hand"),
        }
    }

    /// R74 leaves a cost alone on going Radiant (§5.2); a surcharge (before #6510) is the chosen card's `costMod`.
    fn glowy(hand: Value) -> Scenario {
        scenario(json!({ "p1": { "hand": hand, "mana": 3 } }))
    }

    /// R6510010: the definition before #6510 declared the base face's `surcharge`.
    fn surcharged(def: &mut CardDef) {
        def.params = Some(jackioh_engine::prelude::json_as(json!([
            { "key": "surcharge", "base": 1, "radiant": 1, "better": "down", "step": 1, "min": 1, "tunedOn": "base" },
        ])));
    }

    fn under_before_6510(run: impl FnOnce()) {
        crate::under_kept_as(super::ID, super::script_before_6510(), surcharged, run);
    }

    fn play_picking(s: &mut Scenario, picks: &[&str]) {
        let targets: Vec<Value> = picks
            .iter()
            .map(|id| json!({ "pick": "instance", "instanceId": id }))
            .collect();
        s.play(super::ID, json!({ "targets": targets }));
    }

    fn sorted(mut ids: Vec<String>) -> Vec<String> {
        ids.sort();
        ids
    }

    mod n26_glowy_jelly_bean_base {
        use super::*;
        /// R4, R766: a card Backdoor steals into a full hand before the Cry burns, unpriced (`inHandOnly`); fuzz seed 13173.
        #[test]
        fn a_pick_stolen_into_a_full_hand_before_the_cry_is_not_priced() {
            under_before_6510(stolen_pick_unpriced);
        }

        fn stolen_pick_unpriced() {
            // p2's hand is full, so the stolen card burns.
            let full = vec!["core-005"; usize::try_from(jackioh_engine::config::HAND_CAP).unwrap_or(10)];
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-050", TWO_FACED], "mana": 3 },
                "p2": {
                    "hand": full,
                    "backrow": [{ "def": "infiniteassault-133", "faceUp": false, "lane": 2 }],
                },
            }));
            let chosen = hand_id_of(s.state(), TWO_FACED);
            s.play(
                "traininggrounds-050",
                json!({ "targets": [{ "pick": "instance", "instanceId": chosen }] }),
            );
            let order: Vec<String> = s
                .last_events()
                .iter()
                .map(|event| event.event_type().as_str().to_string())
                .collect();
            let pick = find_instance(s.state(), &chosen).expect("the pick");
            assert_eq!(pick.zone.z(), ZoneName::Graveyard, "{order:?}");
            assert_eq!(pick.cost_mod, 0, "{order:?}");
            for event in s.last_events() {
                if let GameEvent::CostChanged { instance_id, .. } = event {
                    assert_ne!(*instance_id, chosen, "the Cry priced the burned pick: {order:?}");
                }
            }
        }

        #[test]
        fn r81_flags_the_hand_card_the_play_chose_with_no_prompt_opened() {
            crate::register_all();
            let mut s = glowy(json!(["traininggrounds-050", "core-005", "core-016"]));
            let chosen = hand_id_of(s.state(), "core-005");
            let other = hand_id_of(s.state(), "core-016");

            s.play(
                "traininggrounds-050",
                json!({ "targets": [{ "pick": "instance", "instanceId": chosen }] }),
            );

            assert!(s.state().pending.is_none());
            assert_eq!(radiant_hand(s.state()), vec![chosen.clone()]);
            assert!(!s.card(&other).radiant);
            s.expect_in_zone("traininggrounds-050", "graveyard")
                .expect_events(json!(["cardPlayed", "radiantSet"]));
        }

        #[test]
        fn r74_the_flag_is_the_whole_model_so_the_card_s_stats_swap_while_it_sits_in_hand_s5_2() {
            crate::register_all();
            let mut s = glowy(json!(["traininggrounds-050", TWO_FACED]));
            let chosen = hand_id_of(s.state(), TWO_FACED);

            s.play(
                "traininggrounds-050",
                json!({ "targets": [{ "pick": "instance", "instanceId": chosen }] }),
            );

            s.expect_stats(&chosen, json!({ "attack": 12, "maxHealth": 16 }));
            assert_eq!(s.card(&chosen).def_id, TWO_FACED);
            assert_eq!(s.card(&chosen).zone.z(), ZoneName::Hand);
        }

        #[test]
        fn s6_3_leaves_a_card_that_is_already_radiant_alone_nothing_in_core_un_sets_the_flag() {
            crate::register_all();
            let mut s = glowy(json!(["traininggrounds-050", { "def": "core-005", "radiant": true }]));
            let chosen = hand_id_of(s.state(), "core-005");

            s.play(
                "traininggrounds-050",
                json!({ "targets": [{ "pick": "instance", "instanceId": chosen }] }),
            );

            assert_eq!(radiant_hand(s.state()), vec![chosen.clone()]);
            // Already Radiant: the flag is unchanged, but the cue still goes out, or its absence would tell the opponent the face (R177, R97).
            assert_eq!(
                s.last_events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::RadiantSet { .. }))
                    .count(),
                1
            );
        }

        /// R90: no legal play of the Bean names the Bean.
        #[test]
        fn r90_the_bean_is_never_its_own_pick() {
            crate::register_all();
            let mut s = glowy(json!(["traininggrounds-050", "core-005"]));
            let bean = hand_id_of(s.state(), "traininggrounds-050");
            let other = hand_id_of(s.state(), "core-005");

            let plays: Vec<Value> = legal_actions(s.state(), PlayerId::P1)
                .iter()
                .map(crate::js)
                .filter(|action| action["type"] == json!("play") && action["instanceId"] == json!(bean))
                .collect();
            assert!(!plays.is_empty());
            let picks: Vec<Value> = plays
                .iter()
                .flat_map(|play| play["targets"].as_array().cloned().unwrap_or_default())
                .map(|target| target["instanceId"].clone())
                .collect();
            assert!(picks.contains(&json!(other)), "{picks:?}");
            assert!(!picks.contains(&json!(bean)), "{picks:?}");

            s.expect_refused(|s| {
                s.play(
                    "traininggrounds-050",
                    json!({ "targets": [{ "pick": "instance", "instanceId": bean }] }),
                )
            });
            assert!(radiant_hand(s.state()).is_empty());
        }

        #[test]
        fn s8_conventions_an_empty_hand_fizzles_the_pick_and_the_spell_still_counts_as_played() {
            crate::register_all();
            let mut s = glowy(json!(["traininggrounds-050"]));

            s.play("traininggrounds-050", json!({}));

            assert!(s.state().pending.is_none());
            assert!(radiant_hand(s.state()).is_empty());
            // Counts as played: the `cardPlayed` event and game counter (an empty hand's auto-end has cleared `turnLog`).
            assert_eq!(
                s.events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::CardPlayed { .. }))
                    .count(),
                1
            );
            assert_eq!(s.state().counters.played, 1);
            s.expect_in_zone("traininggrounds-050", "graveyard");
        }
    }

    mod surcharge_r6510010 {
        use super::*;

        #[test]
        fn r6510010_the_card_it_makes_radiant_costs_nothing_more() {
            crate::register_all();
            let mut s = glowy(json!(["traininggrounds-050", "core-005", "core-016"]));
            let chosen = hand_id_of(s.state(), "core-005");
            play_picking(&mut s, &[&chosen]);
            assert_eq!(radiant_hand(s.state()), vec![chosen.clone()]);
            assert_eq!(s.card(&chosen).cost_mod, 0);
            assert!(
                crate::card_def(super::super::ID).params.is_none(),
                "no surcharge declared"
            );
        }

        #[test]
        fn r767000_r4665006_the_script_kept_before_6510_makes_its_pick_cost_1_more() {
            under_before_6510(|| {
                let mut s = glowy(json!(["traininggrounds-050", "core-005", "core-016"]));
                let chosen = hand_id_of(s.state(), "core-005");
                let other = hand_id_of(s.state(), "core-016");
                play_picking(&mut s, &[&chosen]);
                assert_eq!(radiant_hand(s.state()), vec![chosen.clone()]);
                assert_eq!(s.card(&chosen).cost_mod, 1);
                assert_eq!(s.card(&other).cost_mod, 0);
            });
        }

        #[test]
        fn r386_r4665006_the_kept_surcharge_is_declared() {
            under_before_6510(|| {
                let mut s = glowy(json!(["traininggrounds-050", "core-005"]));
                let chosen = hand_id_of(s.state(), "core-005");
                set_param(s.card_mut("traininggrounds-050"), "surcharge", 2);
                play_picking(&mut s, &[&chosen]);
                assert_eq!(s.card(&chosen).cost_mod, 2);
            });
        }
    }

    mod n26_glowy_jelly_bean_radiant {
        use super::*;

        /// R6510010: the Radiant face picks two cards, no surcharge.
        #[test]
        fn r81_r6510010_chooses_2_and_adds_no_surcharge() {
            crate::register_all();
            let hand = json!([{ "def": "traininggrounds-050", "radiant": true }, "core-005", "core-016", "core-010"]);
            let mut s = glowy(hand);
            let first = hand_id_of(s.state(), "core-005");
            let second = hand_id_of(s.state(), "core-016");
            let other = hand_id_of(s.state(), "core-010");
            play_picking(&mut s, &[&first, &second]);
            assert!(s.state().pending.is_none());
            assert_eq!(
                sorted(radiant_hand(s.state())),
                sorted(vec![first.clone(), second.clone()])
            );
            assert!(!s.card(&other).radiant);
            assert_eq!(s.card(&first).cost_mod, 0);
            assert_eq!(s.card(&second).cost_mod, 0);
        }

        /// R4665006: the script kept before #6510 has the Radiant face pick one.
        #[test]
        fn r767000_r4665006_the_kept_radiant_face_chooses_1() {
            under_before_6510(|| {
                let mut s =
                    glowy(json!([{ "def": "traininggrounds-050", "radiant": true }, "core-005", "core-016"]));
                let chosen = hand_id_of(s.state(), "core-005");
                let other = hand_id_of(s.state(), "core-016");
                play_picking(&mut s, &[&chosen]);
                assert_eq!(radiant_hand(s.state()), vec![chosen.clone()]);
                assert!(!s.card(&other).radiant);
                assert_eq!(s.card(&chosen).cost_mod, 0);
            });
        }
    }

    /// R767000, R4665006: the kept scripts.
    mod kept_v0_6_12c {
        use super::*;

        #[test]
        fn r767000_r4665006_the_kept_radiant_face_chooses_2_and_neither_face_adds_a_surcharge() {
            crate::under_kept(super::super::ID, super::super::script_v0_6_12c(), || {
                let mut s =
                    glowy(json!([{ "def": "traininggrounds-050", "radiant": true }, "core-005", "core-016"]));
                let first = hand_id_of(s.state(), "core-005");
                let second = hand_id_of(s.state(), "core-016");
                s.play(
                    "traininggrounds-050",
                    json!({
                        "targets": [
                            { "pick": "instance", "instanceId": first },
                            { "pick": "instance", "instanceId": second },
                        ],
                    }),
                );
                let mut flagged = radiant_hand(s.state());
                flagged.sort();
                let mut wanted = vec![first.clone(), second.clone()];
                wanted.sort();
                assert_eq!(flagged, wanted);
                assert_eq!(s.card(&first).cost_mod, 0);

                let mut s = glowy(json!(["traininggrounds-050", "core-005"]));
                let chosen = hand_id_of(s.state(), "core-005");
                s.play(
                    "traininggrounds-050",
                    json!({ "targets": [{ "pick": "instance", "instanceId": chosen }] }),
                );
                assert_eq!(s.card(&chosen).cost_mod, 0);
            });
        }
    }

    /// R2195003: a Core patch does not move the snapshot (R6510011 gave Core #26 its Buff; R6510010 patched this
    /// card alone, and neither has Tradable or Flashback).
    #[test]
    fn r2195003_r6510010_core_26_s_buff_is_not_the_legacy_card_s() {
        let core = crate::card_def("core-026");
        let legacy = crate::card_def(super::ID);
        for (core_face, legacy_face) in [(&core.base, &legacy.base), (&core.radiant, &legacy.radiant)] {
            assert!(core_face.text.contains("Buff"), "{}", core_face.text);
            assert!(!legacy_face.text.contains("Buff"), "{}", legacy_face.text);
            for kind in [KeywordKind::Tradable, KeywordKind::Flashback] {
                assert!(
                    !core_face.keywords.iter().any(|keyword| keyword.kind() == kind),
                    "{kind:?}"
                );
                assert!(
                    !legacy_face.keywords.iter().any(|keyword| keyword.kind() == kind),
                    "{kind:?}"
                );
            }
        }
        assert_eq!(
            (core.cost, legacy.cost),
            (
                jackioh_engine::CardCost::Fixed(3),
                jackioh_engine::CardCost::Fixed(2)
            )
        );
    }
}
