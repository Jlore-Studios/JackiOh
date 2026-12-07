//! #46 Suppressive Aura (SPEC §8.2; §8 Conventions: the radiant cell replaces the base one). No keywords.
//! Ongoing aura (§10.4 layer 5, R83; #14, #45, R1081000; not permanent R78; CLAUDE.md rule 5). Embiggen
//! reads the play action (R1178000). Negative mods floor health/attack at 0 on read (§10.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-046";

/// The penalty at the price played for (R65): `debuff` at base, `paidDebuff` at the embiggen price (R386).
fn penalty(args: &HookArgs<'_>) -> i32 {
    if args.self_.embiggened == Some(true) {
        param(args, "paidDebuff")
    } else {
        param(args, "debuff")
    }
}

/// `-penalty` on both stats.
fn suppression(penalty: i32) -> StatMod {
    StatMod {
        attack: Some(-penalty),
        max_health: Some(-penalty),
        ..StatMod::default()
    }
}

/// "All units": both sides, the controller's own included. Negative on both stats: §10.4 floors attack at
/// 0 on read, max health is not floored (R69).
fn all_units(args: HookArgs<'_>) -> Vec<AuraEntry<'_>> {
    vec![AuraEntry {
        applies: Box::new(|_unit: &CardInstance| true),
        mod_: suppression(penalty(&args)),
    }]
}

/// "Enemy units": enemy by control, not ownership (R12), so a stolen or rotated aura suppresses from its
/// new side.
fn enemy_units(args: HookArgs<'_>) -> Vec<AuraEntry<'_>> {
    let controller = args.self_.controller;
    vec![AuraEntry {
        applies: Box::new(move |unit: &CardInstance| unit.controller != controller),
        mod_: suppression(penalty(&args)),
    }]
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            aura: Some(aura_hook(all_units)),
            ..Script::default()
        },
        radiant: Script {
            aura: Some(aura_hook(enemy_units)),
            ..Script::default()
        },
    }
}

// #46 Suppressive Aura (R81, R69).
// A scenario cannot place an `embiggened` card (R81), so paid-3 cases play from hand with
// `{ embiggen: true }` (R65).
#[cfg(test)]
mod tests {
    use super::{ID, script};
    // The harness has no verb for a permanent leaving the field, so that one step uses the engine's mover.
    use jackioh_engine::testkit::*;
    use jackioh_engine::zones::{OffFieldZone, move_to_zone};

    use crate::scenario;

    fn def() -> CardDef {
        crate::register_all();
        crate::card_def(ID)
    }

    const AURA: &str = "core-046";
    fn radiant_aura() -> Value {
        json!({ "def": AURA, "radiant": true })
    }
    const SEVEN_SEVEN: &str = "core-025";
    const POINTMASTER: &str = "core-020";
    const DUELIST: &str = "core-045";
    const JILLIAX: &str = "core-056";
    const ROCK: &str = "core-066";

    fn unit_id(s: &Scenario, player: PlayerId, lane: i32, setup: &str) -> String {
        match s.unit(player, lane) {
            Some(card) => card.id,
            None => panic!("{setup}"),
        }
    }

    mod suppressive_aura {
        use super::*;

        #[test]
        fn base_every_unit_on_both_sides_is_minus_1_minus_1_while_it_is_in_play() {
            let mut g = scenario(json!({
                "p1": { "hand": [AURA], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
            }));
            let mine = g.unit(PlayerId::P1, 1);
            let theirs = g.unit(PlayerId::P2, 1);
            assert!(mine.is_some());
            assert!(theirs.is_some());
            let (Some(mine), Some(theirs)) = (mine, theirs) else {
                return;
            };

            g.expect_stats(&mine, json!({ "attack": 7, "maxHealth": 7, "health": 7 }));
            g.expect_stats(&theirs, json!({ "attack": 7, "maxHealth": 7, "health": 7 }));

            g.play(AURA, json!({}));

            g.expect_stats(&mine, json!({ "attack": 6, "maxHealth": 6, "health": 6 }));
            g.expect_stats(&theirs, json!({ "attack": 6, "maxHealth": 6, "health": 6 }));
            g.expect_mana(PlayerId::P1, 3);
        }

        #[test]
        fn base_a_1_health_unit_dies_at_the_state_check_with_no_destroy_effect_involved() {
            let mut g = scenario(json!({
                "p1": { "hand": [AURA] },
                "p2": { "field": [{ "def": POINTMASTER, "lane": 2 }, { "def": SEVEN_SEVEN, "lane": 3 }] },
            }));
            let doomed = unit_id(&g, PlayerId::P2, 2, "setup: p2 should hold both units");
            let survivor = unit_id(&g, PlayerId::P2, 3, "setup: p2 should hold both units");

            g.play(AURA, json!({}));

            // §10.4: max health can fall to 0, and §4.5 step 1 collects the unit at the next state check.
            g.expect_in_zone(&doomed, "graveyard");
            g.expect_events(json!(["cardPlayed", "destroyed", "enteredGraveyard"]));
            g.expect_stats(&survivor, json!({ "attack": 6, "maxHealth": 6 }));
        }

        #[test]
        fn base_leaving_the_field_restores_the_survivors() {
            let mut g = scenario(json!({
                "p1": { "hand": [AURA], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": DUELIST, "lane": 1 }] },
            }));
            g.play(AURA, json!({}));
            let mine = unit_id(&g, PlayerId::P1, 1, "setup: both units should still be there");
            let theirs = unit_id(&g, PlayerId::P2, 1, "setup: both units should still be there");
            g.expect_stats(&mine, json!({ "attack": 6, "maxHealth": 6 }));
            g.expect_stats(&theirs, json!({ "attack": 3, "maxHealth": 2 }));

            let Some(mut aura) = g.backrow(PlayerId::P1, 1) else {
                panic!("the Field Spell should be in p1's backrow");
            };
            let _ = move_to_zone(g.state_mut(), &mut aura, OffFieldZone::Graveyard, Default::default());

            g.expect_stats(&mine, json!({ "attack": 7, "maxHealth": 7, "health": 7 }));
            g.expect_stats(&theirs, json!({ "attack": 4, "maxHealth": 3, "health": 3 }));
        }

        #[test]
        fn r81_r65_r5700001_base_paid_3_the_price_chosen_with_the_play_makes_it_minus_3_minus_3() {
            let mut g = scenario(json!({
                "p1": { "hand": [AURA], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": JILLIAX, "lane": 1 }, { "def": SEVEN_SEVEN, "lane": 2 }] },
            }));
            let mine = unit_id(&g, PlayerId::P1, 1, "setup: the units should be there");
            let doomed = unit_id(&g, PlayerId::P2, 1, "setup: the units should be there");
            let survivor = unit_id(&g, PlayerId::P2, 2, "setup: the units should be there");

            // The price travels in the play action, never as a prompt (§10.6: no Core card asks).
            g.play(AURA, json!({ "embiggen": true }));

            g.expect_mana(PlayerId::P1, 1);
            g.expect_stats(&mine, json!({ "attack": 4, "maxHealth": 4 }));
            g.expect_in_zone(&doomed, "graveyard");
            g.expect_stats(&survivor, json!({ "attack": 4, "maxHealth": 4 }));
            assert!(g.state().pending.is_none());
        }

        #[test]
        fn r65_base_playing_it_for_1_leaves_the_instance_unembiggened() {
            let mut g = scenario(json!({ "p1": { "hand": [AURA] } }));
            g.play(AURA, json!({}));
            assert_eq!(g.backrow(PlayerId::P1, 1).and_then(|card| card.embiggened), Some(false));
        }

        #[test]
        fn radiant_enemy_units_are_minus_2_minus_2_and_the_controllers_own_are_untouched() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_aura()], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
            }));
            let mine = unit_id(&g, PlayerId::P1, 1, "setup: both units should be there");
            let theirs = unit_id(&g, PlayerId::P2, 1, "setup: both units should be there");

            g.play(AURA, json!({}));

            g.expect_stats(&mine, json!({ "attack": 7, "maxHealth": 7, "health": 7 }));
            g.expect_stats(&theirs, json!({ "attack": 5, "maxHealth": 5, "health": 5 }));
        }

        #[test]
        fn r81_r5700001_radiant_paid_3_enemy_units_are_minus_6_minus_6() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_aura()], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
            }));
            let theirs = unit_id(&g, PlayerId::P2, 1, "setup: the enemy unit should be there");

            g.play(AURA, json!({ "embiggen": true }));

            g.expect_mana(PlayerId::P1, 1);
            g.expect_stats(&theirs, json!({ "attack": 1, "maxHealth": 1, "health": 1 }));
            g.expect_stats(SEVEN_SEVEN, json!({ "attack": 7, "maxHealth": 7 }));
        }

        /// R5113000: radiant paid 3 on top of three more radiant auras, and an enemy The Rock, Indestructible
        /// and so Immutable (R4353000), takes none of them and stands.
        #[test]
        fn r5113000_radiant_paid_3_on_top_of_three_more_radiant_auras_an_enemy_the_rock_takes_none() {
            let mut g = scenario(json!({
                "p1": {
                    "hand": [radiant_aura()],
                    "field": [{ "def": ROCK, "lane": 1 }],
                    // Three placed radiant auras at their base price: −6/−6 on the enemy between them.
                    "backrow": [radiant_aura(), radiant_aura(), radiant_aura()],
                },
                "p2": { "field": [{ "def": ROCK, "lane": 1 }] },
            }));
            let mine = unit_id(&g, PlayerId::P1, 1, "setup: both Rocks should be there");
            let doomed = unit_id(&g, PlayerId::P2, 1, "setup: both Rocks should be there");
            g.expect_stats(&doomed, json!({ "attack": 10, "maxHealth": 10 }));

            g.play(AURA, json!({ "embiggen": true }));

            g.expect_in_zone(&doomed, "field");
            g.expect_stats(&doomed, json!({ "attack": 10, "maxHealth": 10, "health": 10 }));
            assert!(
                !g.last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == doomed)),
                "nothing is destroyed"
            );
            g.expect_stats(&mine, json!({ "attack": 10, "maxHealth": 10, "health": 10 }));
        }

        #[test]
        fn radiant_an_ally_at_0_max_health_would_die_too_but_the_radiant_aura_never_touches_allies() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_aura()], "field": [{ "def": POINTMASTER, "lane": 1 }] },
                "p2": { "field": [{ "def": POINTMASTER, "lane": 1 }] },
            }));
            let mine = unit_id(&g, PlayerId::P1, 1, "setup: both units should be there");
            let doomed = unit_id(&g, PlayerId::P2, 1, "setup: both units should be there");

            g.play(AURA, json!({}));

            g.expect_in_zone(&doomed, "graveyard");
            g.expect_in_zone(&mine, "field");
            g.expect_stats(&mine, json!({ "attack": 6, "maxHealth": 1 }));
        }

        #[test]
        fn r81_both_faces_are_a_layer_5_aura_and_ask_for_nothing_at_play_time() {
            let def = def();
            assert_eq!(def.id, AURA);
            assert_eq!(serde_json::to_value(def.type_).unwrap(), json!("Field Spell"));
            assert_eq!(serde_json::to_value(def.cost).unwrap(), json!({ "base": 1, "embiggen": 3 }));
            let scripts = script();
            for face in [&scripts.base, &scripts.radiant] {
                assert!(face.aura.is_some());
                // The price is not a declared choice and not a prompt: it rides in the play action (R81).
                assert!(face.targets.is_empty());
                assert!(face.modes.is_empty());
                assert!(face.cry.is_none());
            }
        }

        #[test]
        fn r386_an_upgrade_makes_the_base_price_2_2_and_a_radiant_degrade_1_1() {
            for (radiant, upgrade, debuff) in [(false, true, 2), (true, false, 1)] {
                let mut g = scenario(json!({
                    "p1": { "hand": [{ "def": AURA, "radiant": radiant }] },
                    "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut g, AURA, "debuff")
                } else {
                    crate::degrade_number(&mut g, AURA, "debuff")
                };
                assert_eq!(moved, debuff);
                g.play(AURA, json!({}));
                let theirs = unit_id(&g, PlayerId::P2, 1, "p2's 7/7");
                g.expect_stats(theirs.as_str(), json!({ "attack": 7 - debuff, "maxHealth": 7 - debuff }));
            }
        }

        #[test]
        fn r386_an_upgrade_makes_the_paid_price_4_4_and_a_degrade_2_2() {
            for (upgrade, debuff) in [(true, 4), (false, 2)] {
                let mut g = scenario(json!({
                    "p1": { "hand": [AURA] },
                    "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut g, AURA, "paidDebuff")
                } else {
                    crate::degrade_number(&mut g, AURA, "paidDebuff")
                };
                assert_eq!(moved, debuff);
                g.play(AURA, json!({ "embiggen": true }));
                let theirs = unit_id(&g, PlayerId::P2, 1, "p2's 7/7");
                g.expect_stats(theirs.as_str(), json!({ "attack": 7 - debuff, "maxHealth": 7 - debuff }));
            }
        }
    }
}
