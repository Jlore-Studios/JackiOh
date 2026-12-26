//! C #43 Plague Nuke (SPEC §8.6 row 43; §4.5, R1, R11, R13, R46, R59, R64, R68, R78, R83, R174, R280, R386,
//! R398, R463, R4207000, R7370002).
//! Tokens are counted on every unit first, then all are destroyed in one §4.5 check, then the temporary
//! mana (§2.3). "Them" is each unit pile's top on both sides (R13). The check runs where
//! `afterStateCheck` sits in the list (R59), so an Indestructible survivor's tokens still count.
//! Radiant summons (§6.3) each non-token unit card that had a token and is now in a graveyard to your
//! side (control yours, owner unchanged, §3.2; no Cry, R1) into your leftmost open zones (R64) in R68's
//! order, skipping one a replacement exiled as it died (R4207000) and a Reborn one already back; tokens
//! are gone (R11). It runs on a stay that begins after the check (R174). R280: the preview is the mana
//! it would give now, off public counters (§10.8).

use jackioh_engine::prelude::*;
use jackioh_engine::effects::{after_state_check, destroy_all, gain_mana, summon};

pub const ID: &str = "classic-043";

/// R280: the words of the text the preview's value follows, on both faces.
const MANA_LABEL: &str = "for each Plague Counter that was on them";

/// Every Unit on the field, R68's order from `first`'s side: the tops of the unit piles (R13).
fn units_on_field(state: &GameState, first: PlayerId) -> Vec<CardInstance> {
    let mut units: Vec<CardInstance> = active_units_of(state, first).into_iter().cloned().collect();
    units.extend(active_units_of(state, opponent_of(first)).into_iter().cloned());
    units
}

fn tokens_on_units(state: &GameState, first: PlayerId) -> i32 {
    units_on_field(state, first).iter().fold(0, |sum, unit| sum + plague_on(unit))
}

fn plague_nuke(resummons: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let first = ctx.state.active;
            let mana = tokens_on_units(ctx.state, first) * param(ctx, "mana");
            let plagued: Vec<String> = units_on_field(ctx.state, first)
                .into_iter()
                .filter(|unit| plague_on(unit) > 0 && !def_of(Some(&*ctx.state), &unit.def_id).token)
                .map(|unit| unit.id)
                .collect();
            vec![
                destroy_all(json_as(json!({ "side": "any" }))),
                after_state_check(move |after| {
                    let mut effects = vec![gain_mana(json_as(json!({ "amount": mana })))];
                    if resummons {
                        effects.extend(
                            plagued
                                .iter()
                                .filter(|id| {
                                    find_instance(after.state, id.as_str())
                                        .is_some_and(|card| card.zone.z() == ZoneName::Graveyard)
                                })
                                .map(|instance_id| {
                                    summon(json_as(json!({
                                        "instance": { "of": "instance", "instanceId": instance_id },
                                        "player": "self",
                                    })))
                                }),
                        );
                    }
                    effects
                }),
            ]
        })),
        preview: Some(condition_hook(|c: ConditionContext| -> Vec<PreviewValue> {
            vec![PreviewValue {
                label: MANA_LABEL.into(),
                value: tokens_on_units(c.state, c.controller) * param(&c, "mana"),
                display: None,
                ids: None,
            }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = plague_nuke(false);

    let radiant = plague_nuke(true);

    CardScripts { base, radiant }
}

// §4.5, R11, R386. Preview proofs (R280): `tests/cross/preview.rs`. The C #50 cases use Voidwalker's
// real script, which exiles what would go to a graveyard; a Voidwalker the Nuke kills exiles none (R398, R463).
#[cfg(test)]
mod tests {
    use super::{script, ID};
    use crate::testing::*;

    const NUKE: &str = "classic-043";
    const STATE: &str = "classic-041";
    const VOIDWALKER: &str = "classic-050";
    const BIG_FELINOR: &str = "core-043"; // Big Felinor: under the Stack pile below.
    const ANCHOR: &str = "core-010";

    fn plagued_with(def_id: &str, n: i32, extra: Value) -> Value {
        let mut entry = json!({ "def": def_id, "counters": { "plague": n } });
        if let (Some(into), Some(from)) = (entry.as_object_mut(), extra.as_object()) {
            for (key, value) in from {
                into.insert(key.clone(), value.clone());
            }
        }
        entry
    }

    fn plagued(def_id: &str, n: i32) -> Value {
        plagued_with(def_id, n, json!({}))
    }

    fn mana_gained(s: &Scenario) -> i32 {
        // The cast paid (4) from `MAX_MANA`; anything above the rest is the Spell's gain (p1's view, §10.8).
        s.view(PlayerId::P1).you.mana.current - (MAX_MANA - 4)
    }

    fn unit_defs(s: &Scenario, player: PlayerId) -> Value {
        Value::Array(
            [1, 2, 3, 4, 5]
                .into_iter()
                .map(|lane| s.unit(player, lane).map_or(Value::Null, |unit| json!(unit.def_id)))
                .collect(),
        )
    }

    mod c_43_plague_nuke {
        use super::*;

        #[test]
        fn has_a_script_per_face_each_with_a_preview() {
            crate::register_all();
            assert_eq!(crate::card_def(ID).id, NUKE);
            let scripts = script();
            assert!(scripts.base.preview.is_some());
            assert!(scripts.radiant.preview.is_some());
        }

        mod base {
            use super::*;

            #[test]
            fn destroys_all_units_on_both_sides_then_gains_1_mana_per_plague_counter_that_was_on_them() {
                let mut s = scenario(json!({
                    "p1": { "hand": [NUKE, ANCHOR], "field": [plagued(VANILLA, 2)] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(MENACE, 3), VANILLA] },
                }));

                s.play(NUKE, json!({}));

                assert_eq!(unit_defs(&s, PlayerId::P1), json!([null, null, null, null, null]));
                assert_eq!(unit_defs(&s, PlayerId::P2), json!([null, null, null, null, null]));
                assert_eq!(mana_gained(&s), 5);
            }

            #[test]
            fn s4_5_one_state_check_every_death_comes_first_and_the_mana_after_them() {
                let mut s = scenario(json!({
                    "p1": { "hand": [NUKE, ANCHOR], "field": [plagued(VANILLA, 1)] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(MENACE, 1), VANILLA] },
                }));

                s.play(NUKE, json!({}));

                let kinds: Vec<String> =
                    s.last_events().iter().map(|event| js(event)["type"].as_str().unwrap_or("").to_string()).collect();
                let destroyed: Vec<usize> =
                    kinds.iter().enumerate().filter_map(|(at, kind)| if kind == "destroyed" { Some(at) } else { None }).collect();
                assert_eq!(destroyed.len(), 3);
                let gain = kinds.iter().rposition(|kind| kind == "manaChanged");
                for at in destroyed {
                    assert!(gain.is_some_and(|gain| at < gain));
                }
            }

            #[test]
            fn no_tokens_on_the_board_it_destroys_all_and_gives_nothing() {
                let mut s = scenario(json!({ "p1": { "hand": [NUKE, ANCHOR], "field": [VANILLA] }, "p2": { "hand": [ANCHOR], "field": [MENACE] } }));

                s.play(NUKE, json!({}));

                assert_eq!(mana_gained(&s), 0);
                s.expect_in_zone(VANILLA, "graveyard");
                s.expect_in_zone(MENACE, "graveyard");
            }

            #[test]
            fn r46_an_indestructible_unit_survives_and_its_tokens_count_all_the_same() {
                let mut s = scenario(json!({
                    "p1": { "hand": [NUKE, ANCHOR] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(STATE, 2), plagued(VANILLA, 1)] },
                }));

                s.play(NUKE, json!({}));

                s.expect_in_zone(STATE, "field");
                s.expect_in_zone(VANILLA, "graveyard");
                assert_eq!(mana_gained(&s), 3);
            }

            #[test]
            fn r13_a_card_dormant_under_a_stack_pile_is_not_a_unit_on_the_field_its_tokens_dont_count_and_it_resumes_and_survives() {
                let mut s = scenario(json!({
                    "p1": { "hand": [NUKE, ANCHOR] },
                    "p2": {
                        "hand": [ANCHOR],
                        "field": [plagued(BIG_FELINOR, 2), { "def": FIENDER, "stack": true, "counters": { "plague": 1 } }],
                    },
                }));

                s.play(NUKE, json!({}));

                s.expect_in_zone(FIENDER, "graveyard");
                assert_eq!(s.unit(PlayerId::P2, 1).map(|unit| unit.def_id.clone()), Some(BIG_FELINOR.to_string()));
                assert_eq!(mana_gained(&s), 1);
            }

            #[test]
            fn the_base_face_summons_nothing_back() {
                let mut s = scenario(json!({ "p1": { "hand": [NUKE, ANCHOR] }, "p2": { "hand": [ANCHOR], "field": [plagued(VANILLA, 1)] } }));

                s.play(NUKE, json!({}));

                s.expect_in_zone(VANILLA, "graveyard");
                assert_eq!(unit_defs(&s, PlayerId::P1), json!([null, null, null, null, null]));
            }

            #[test]
            fn r386_an_upgrade_gives_2_mana_per_token() {
                let mut s = scenario(json!({ "p1": { "hand": [NUKE, ANCHOR] }, "p2": { "hand": [ANCHOR], "field": [plagued(VANILLA, 2)] } }));
                step_param(s.card_mut(NUKE), "mana", 1);

                s.play(NUKE, json!({}));

                assert_eq!(mana_gained(&s), 4);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn summons_each_unit_that_had_a_token_from_its_owners_graveyard_under_your_control_owner_unchanged_in_lane_order() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR], "field": [plagued(VANILLA, 1)] },
                    "p2": { "hand": [ANCHOR], "field": [MENACE, plagued(MENACE, 2)] },
                }));
                let mine = s.card(VANILLA).id.clone();
                let theirs = s.unit(PlayerId::P2, 2).expect("a plagued Menace in lane 2").id.clone();

                s.play(NUKE, json!({}));

                assert_eq!(mana_gained(&s), 3);
                assert_eq!(unit_defs(&s, PlayerId::P1), json!([VANILLA, MENACE, null, null, null]));
                assert_eq!(s.unit(PlayerId::P1, 1).map(|unit| unit.id.clone()), Some(mine.clone()));
                assert_eq!(s.unit(PlayerId::P1, 2).map(|unit| unit.id.clone()), Some(theirs.clone()));
                assert_eq!(s.card(&theirs).owner, PlayerId::P2);
                assert_eq!(s.card(&theirs).controller, PlayerId::P1);
                assert_eq!(
                    def_ids(&s.pile(PlayerId::P2, "graveyard")),
                    vec![MENACE],
                );
            }

            #[test]
            fn r1_r78_a_summoned_unit_returns_reset_and_fires_no_cry_a_duplicating_felinors_makes_no_copy_and_its_tokens_are_gone() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(FELINORS, 1)] },
                }));

                s.play(NUKE, json!({}));

                assert_eq!(unit_defs(&s, PlayerId::P1), json!([FELINORS, null, null, null, null]));
                assert_eq!(s.unit(PlayerId::P1, 1).and_then(|unit| unit.counters.plague).unwrap_or(0), 0);
            }

            #[test]
            fn r64_r83_a_reborn_unit_the_check_already_put_back_is_not_summoned_again() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(DEFENDER, 1)] },
                }));
                let defender = s.card(DEFENDER).id.clone();

                s.play(NUKE, json!({}));

                assert_eq!(s.card(&defender).controller, PlayerId::P2);
                assert_eq!(s.unit(PlayerId::P2, 1).map(|unit| unit.id.clone()), Some(defender.clone()));
                assert_eq!(unit_defs(&s, PlayerId::P1), json!([null, null, null, null, null]));
            }

            #[test]
            fn r11_a_token_that_had_a_token_is_gone_not_summoned() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(RUSH_TOKEN, 2)] },
                }));
                let token = s.unit(PlayerId::P2, 1).expect("a token").id.clone();

                s.play(NUKE, json!({}));

                s.expect_in_zone(&token, "gone");
                assert_eq!(unit_defs(&s, PlayerId::P1), json!([null, null, null, null, null]));
                assert_eq!(mana_gained(&s), 2);
            }

            #[test]
            fn an_indestructible_survivor_with_tokens_stays_where_it_is_with_its_controller() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(STATE, 1)] },
                }));

                s.play(NUKE, json!({}));

                assert_eq!(s.card(STATE).controller, PlayerId::P2);
                assert_eq!(unit_defs(&s, PlayerId::P1), json!([null, null, null, null, null]));
            }

            #[test]
            fn r13_only_the_piles_top_was_hit_the_stack_top_that_had_a_token_is_summoned_and_the_card_beneath_stays_with_its_owner() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR] },
                    "p2": {
                        "hand": [ANCHOR],
                        "field": [plagued(BIG_FELINOR, 2), { "def": FIENDER, "stack": true, "counters": { "plague": 1 } }],
                    },
                }));

                s.play(NUKE, json!({}));

                assert_eq!(unit_defs(&s, PlayerId::P1), json!([FIENDER, null, null, null, null]));
                assert_eq!(s.card(FIENDER).owner, PlayerId::P2);
                assert_eq!(unit_defs(&s, PlayerId::P2), json!([BIG_FELINOR, null, null, null, null]));
            }

            #[test]
            fn r7370002_with_too_few_open_zones_your_units_are_summoned_before_the_enemys() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [{ "def": NUKE, "radiant": true }, ANCHOR],
                        "field": [STATE, STATE, STATE, plagued(VANILLA, 1), plagued(VANILLA, 1)],
                    },
                    "p2": { "hand": [ANCHOR], "field": [plagued(MENACE, 1)] },
                }));

                s.play(NUKE, json!({}));

                assert_eq!(unit_defs(&s, PlayerId::P1), json!([STATE, STATE, STATE, VANILLA, VANILLA]));
                assert_eq!(def_ids(&s.pile(PlayerId::P2, "graveyard")), vec![MENACE]);
            }

            #[test]
            fn a_full_board_leaves_the_rest_in_the_graveyard() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR], "field": [STATE, STATE, STATE, STATE] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(VANILLA, 1), plagued(MENACE, 1)] },
                }));

                s.play(NUKE, json!({}));

                assert_eq!(unit_defs(&s, PlayerId::P1), json!([STATE, STATE, STATE, STATE, VANILLA]));
                assert_eq!(
                    def_ids(&s.pile(PlayerId::P2, "graveyard")),
                    vec![MENACE],
                );
            }

            #[test]
            fn c_50_a_unit_exiled_instead_of_dying_into_a_graveyard_is_not_summoned() {
                crate::register_all();
                // Voidwalker's Aura exiles what would go to a graveyard; an Indestructible one survives
                // (R46), so the plagued Vanilla beside it is exiled (R4207000).
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(VANILLA, 1), VOIDWALKER] },
                }));
                let voidwalker = s.card(VOIDWALKER).id.clone();
                find_instance_mut(s.state_mut(), &voidwalker)
                    .expect("the Voidwalker is on the field")
                    .granted_keywords
                    .push(json_as(json!({ "kind": "Indestructible" })));

                s.play(NUKE, json!({}));

                assert!(s.pile(PlayerId::P2, "exile").iter().any(|card| card.def_id == VANILLA));
                assert!(s.pile(PlayerId::P2, "graveyard").is_empty());
                assert_eq!(unit_defs(&s, PlayerId::P1), json!([null, null, null, null, null]));
                assert_eq!(unit_defs(&s, PlayerId::P2), json!([null, VOIDWALKER, null, null, null]));
            }

            #[test]
            fn r398_r463_a_voidwalker_the_nuke_kills_leaves_with_the_others_and_exiles_none_the_unit_is_summoned() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": NUKE, "radiant": true }, ANCHOR] },
                    "p2": { "hand": [ANCHOR], "field": [plagued(VANILLA, 1), VOIDWALKER] },
                }));

                s.play(NUKE, json!({}));

                assert!(s.pile(PlayerId::P2, "exile").is_empty());
                assert_eq!(
                    def_ids(&s.pile(PlayerId::P2, "graveyard")),
                    vec![VOIDWALKER],
                );
                assert_eq!(unit_defs(&s, PlayerId::P1), json!([VANILLA, null, null, null, null]));
                assert_eq!(s.card(VANILLA).owner, PlayerId::P2);
            }
        }
    }
}
