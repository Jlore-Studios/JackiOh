//! SPEC §8.11 Training Grounds #58 Legacy: True Strike (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #44's code (SPEC §8.2, §8 Conventions, §4.4, R63, R65), not a re-export. PIERCE ON A SPELL
//! (R346): §4.4 step 2 reads Pierce off the source (`damage.pierces`) and the effect states it too
//! (`ignoreArmor`, as R85's `lifesteal`), so every run pierces, an Echo repeat included, whose source R98 may
//! have left empty once "exile this" took the card from `resolving`. It skips step 2 only: Divine Shield,
//! Anti-oneshot Armor and Indestructible still apply. The target is DECLARED (R81, R90): `ctx.targets[0]`,
//! never a prompt. "Exile this" (§5.1, §6.3): the spell is in `resolving` while the script runs (§10.1, §10.5
//! step 4), so `exile` moves it and step 7 must not send it to the graveyard; it bumps the exile counter
//! (R55). Damage then exile in one list: the state check runs after both (R59).

use jackioh_engine::effects::{damage, exile};
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-058";

/// The declared `damage` (R386): 4, 8 Radiant.
fn true_strike() -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))],
        // A Spell's script hangs off `cry`: that is its on-resolve hook (§10.9). R346: the hit pierces.
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "damage");
            vec![
                damage(json_as(json!({ "to": { "of": "chosen" }, "amount": amount, "ignoreArmor": true }))),
                exile(json_as(json!({ "target": { "of": "self" } }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = true_strike();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, script};
    use jackioh_engine::damage::{DamageArgs, DamageTarget, deal_damage};
    use jackioh_engine::layers::unit_view;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn def() -> CardDef {
        crate::register_all();
        crate::card_def(ID)
    }

    /// The declared pick (R81): the enemy unit in lane `lane`.
    fn at_unit(s: &Scenario, lane: i32) -> Value {
        let Some(target) = s.unit(PlayerId::P2, lane) else {
            panic!("no p2 unit in lane {lane}");
        };
        pick::targets(pick::instance(&target))
    }

    /// #21 Hinder keeps the turn from auto-ending (R82); `enemy` is the entry put in p2's lane 1.
    fn spell(enemy: Value, radiant_spell: bool) -> Scenario {
        let mut entry = enemy;
        entry["lane"] = json!(1);
        scenario(json!({
            "seed": "true-strike",
            "p1": { "hand": [{ "def": "traininggrounds-058", "radiant": radiant_spell }, "core-021"] },
            "p2": { "field": [entry], "health": 30 },
        }))
    }

    fn graveyard_holds_true_strike(s: &Scenario) -> bool {
        s.pile(PlayerId::P1, "graveyard").iter().any(|card| card.def_id == "traininggrounds-058")
    }

    mod card_data_r346 {
        use super::*;

        #[test]
        fn r346_prints_pierce_on_both_faces_with_the_patchs_text() {
            let def = def();
            assert_eq!(serde_json::to_value(&def.base.keywords).unwrap(), json!([{ "kind": "Pierce" }]));
            assert_eq!(serde_json::to_value(&def.radiant.keywords).unwrap(), json!([{ "kind": "Pierce" }]));
            // The printed face with its declared `damage` (R386, R482).
            assert_eq!(fill_params(&def, FaceKind::Base, None), "Pierce\nDeal 4 damage. Exile this.");
            assert_eq!(fill_params(&def, FaceKind::Radiant, None), "Pierce\nDeal 8 damage. Exile this.");
        }

        #[test]
        fn r346_the_printed_keyword_is_a_pierce_of_its_own_the_card_as_a_source_skips_step_2_without_the_flag() {
            // Pierce is read off the source (§10.4), so a True Strike hit without `ignoreArmor` still goes through whole.
            let s = scenario(json!({
                "seed": "true-strike",
                "p1": { "hand": ["traininggrounds-058"] },
                "p2": { "field": ["core-025"] },
            }));
            let strike = s.card("traininggrounds-058").clone();
            let keywords = serde_json::to_value(&unit_view(s.state(), &strike).keywords).unwrap();
            assert!(keywords.as_array().unwrap().contains(&json!({ "kind": "Pierce" })));
            let Some(wall) = s.unit(PlayerId::P2, 1) else {
                panic!("no wall");
            };
            let mut state = s.state().clone();
            let mut events = Vec::new();
            let mut rng = Rng::new(&state.seed, state.rng_cursor);
            let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
            let dealt = deal_damage(
                &mut sink,
                DamageArgs {
                    source: Some(strike),
                    target: DamageTarget::Unit { instance: wall },
                    amount: 4,
                    flags: Default::default(),
                },
            );
            assert_eq!(dealt, 4);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn deals_4_damage_through_armor_7_skipping_step_2_and_only_step_2() {
            let mut s = spell(json!({ "def": "core-025" }), false);
            let pick = at_unit(&s, 1);
            s.play("traininggrounds-058", pick);

            // 7 - 4 = 3; with Armor the hit would be 0.
            s.expect_stats("core-025", json!({ "attack": 7, "health": 3, "maxHealth": 7 }));
            s.expect_events(json!(["cardPlayed", "damage"]));
        }

        #[test]
        fn r63_divine_shield_still_blocks_the_whole_hit_and_is_spent() {
            let mut s = spell(json!({ "def": "core-056" }), false);
            let pick = at_unit(&s, 1);
            s.play("traininggrounds-058", pick);

            s.expect_stats("core-056", json!({ "attack": 3, "health": 2, "maxHealth": 2 }));
            s.expect_in_zone("core-056", "field");
            assert_eq!(s.unit(PlayerId::P2, 1).and_then(|card| card.divine_shield_spent), Some(true));
            s.expect_events(json!(["cardPlayed", "divineShieldLost"]));
            assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::Damage));
        }

        #[test]
        fn s5_1_and_s6_3_exile_this_sends_the_spell_to_exile_not_to_the_graveyard() {
            let mut s = spell(json!({ "def": "core-025" }), false);
            let pick = at_unit(&s, 1);
            s.play("traininggrounds-058", pick);

            s.expect_in_zone("traininggrounds-058", "exile");
            s.expect_events(json!(["exiled"]));
            assert!(!graveyard_holds_true_strike(&s));
        }

        #[test]
        fn s8_conventions_a_target_includes_a_hero_on_either_side() {
            let mut s = spell(json!({ "def": "core-025" }), false);
            s.play("traininggrounds-058", json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));

            s.expect_health(PlayerId::P2, 26);
        }

        #[test]
        fn r346_ignores_a_heros_armor_too() {
            let mut s = scenario(json!({
                "seed": "true-strike",
                "p1": { "hand": ["traininggrounds-058", "core-021"] },
                "p2": { "health": 30, "armor": 5 },
            }));
            s.play("traininggrounds-058", json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));

            // With Armor, 4 - 5 would floor at 0.
            s.expect_health(PlayerId::P2, 26);
        }

        #[test]
        fn r81_declares_exactly_one_target_any_side_unit_or_hero_as_a_play_time_choice() {
            let base = script().base;
            assert_eq!(
                serde_json::to_value(&base.targets).unwrap(),
                json!([{ "kind": "target", "min": 1, "max": 1, "filter": { "side": "any", "of": ["unit", "hero"] } }]),
            );
            assert!(base.modes.is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r346_deals_8_damage_with_pierce_only_the_number_changed() {
            // Radiant Big Felinor is 6/20 with no Armor.
            let mut s = spell(json!({ "def": "core-043", "radiant": true }), true);
            let pick = at_unit(&s, 1);
            s.play("traininggrounds-058", pick);

            s.expect_stats("core-043", json!({ "attack": 6, "health": 12, "maxHealth": 20 }));
        }

        #[test]
        fn eight_through_armor_7_kills_the_4_mana_7_7_outright() {
            let mut s = spell(json!({ "def": "core-025" }), true);
            let pick = at_unit(&s, 1);
            s.play("traininggrounds-058", pick);

            s.expect_in_zone("core-025", "graveyard");
            s.expect_events(json!(["cardPlayed", "damage", "destroyed"]));
        }

        #[test]
        fn r63_divine_shield_still_blocks_all_8() {
            let mut s = spell(json!({ "def": "core-056" }), true);
            let pick = at_unit(&s, 1);
            s.play("traininggrounds-058", pick);

            s.expect_stats("core-056", json!({ "attack": 3, "health": 2, "maxHealth": 2 }));
            s.expect_in_zone("core-056", "field");
            assert_eq!(s.unit(PlayerId::P2, 1).and_then(|card| card.divine_shield_spent), Some(true));
        }

        #[test]
        fn still_exiles_itself_the_unrestated_clause_is_kept() {
            let mut s = spell(json!({ "def": "core-025" }), true);
            let pick = at_unit(&s, 1);
            s.play("traininggrounds-058", pick);

            s.expect_in_zone("traininggrounds-058", "exile");
            assert!(!graveyard_holds_true_strike(&s));
        }

        #[test]
        fn eight_to_a_hero_ignoring_its_armor() {
            let mut s = scenario(json!({
                "seed": "true-strike",
                "p1": { "hand": [{ "def": "traininggrounds-058", "radiant": true }, "core-021"] },
                "p2": { "health": 30, "armor": 5 },
            }));
            s.play("traininggrounds-058", json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));

            s.expect_health(PlayerId::P2, 22);
        }

        #[test]
        fn r81_the_radiant_face_declares_the_same_single_target() {
            let scripts = script();
            assert_eq!(scripts.radiant.targets, scripts.base.targets);
        }
    }

    #[test]
    fn r386_an_upgrade_deals_5_and_a_degrade_3() {
        for (upgrade, amount) in [(true, 5), (false, 3)] {
            let mut s = scenario(json!({
                "seed": "true-strike",
                "p1": { "hand": ["traininggrounds-058", "core-021"] },
                "p2": { "health": 30, "armor": 5 },
            }));
            let moved = if upgrade {
                crate::upgrade_number(&mut s, "traininggrounds-058", "damage")
            } else {
                crate::degrade_number(&mut s, "traininggrounds-058", "damage")
            };
            assert_eq!(moved, amount);
            s.play("traininggrounds-058", json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            s.expect_health(PlayerId::P2, 30 - amount);
        }
    }

    /// R2195003: plays exactly as core-044 on both faces.
    #[test]
    fn r2195003_plays_exactly_as_core_044() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-044",
                super::ID,
                |id| json!({ "p1": { "hand": [{ "def": id, "radiant": radiant }] }, "p2": { "field": ["core-025"] } }),
                |s, id| {
                    let t = s.card("core-025").id.clone();
                    s.play(id, json!({ "targets": [{ "pick": "instance", "instanceId": t }] }));
                },
            );
        }
    }
}
