//! T-sheep Sheep Token (SPEC §7). §7's row names the cards that make it.
//! Static flag tributeValue (§6.3, R101, R360; CLAUDE.md rule 9, R102, #55, #66, #85). Printed stats (§10.4 layer 1; R115); Token tag keeps out of random pools (§5.1, R11).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-t-sheep";

/// The Radiant worth through #8853, for the versions whose Sheep declares no `worth`.
const RADIANT_WORTH_BEFORE_8853: i32 = 3;

fn sheep(worth: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute_worth: Some(worth),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sheep(SHEEP_TRIBUTE_VALUE),
        radiant: sheep(RADIANT_SHEEP_TRIBUTE_VALUE),
    }
}

/// R767000: the Radiant worth before the Radiant pass (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: sheep(SHEEP_TRIBUTE_VALUE),
        radiant: sheep(RADIANT_WORTH_BEFORE_8853),
    }
}

// T-sheep (SPEC §7; §3.2, §6.3, R11, R41, R74). A tribute a card's script writes is an ordinary
// Sacrifice where the 2 never applies (R41): the engine's (`crates/engine/tests/rules/tribute.rs`).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SEED: &str = "t-sheep";

    fn is_only_tribute_worth(script: &Script, worth: i32) -> bool {
        script.static_flags
            == Some(StaticFlags {
                tribute_worth: Some(worth),
                ..StaticFlags::default()
            })
            && script.cost.is_none()
            && script.cry.is_none()
            && script.death.is_none()
            && script.start_of_game.is_none()
            && script.resume.is_empty()
            && script.delayed.is_none()
            && script.set_stat.is_none()
            && script.start_of_turn.is_none()
            && script.end_of_turn.is_none()
            && script.aura.is_none()
            && script.triggers.is_empty()
            && script.on_play_hook.is_none()
            && script.hand_triggers.is_empty()
            && script.targets.is_empty()
            && script.modes.is_empty()
            && script.condition_met.is_none()
            && script.preview.is_none()
            && script.activations.is_empty()
            && script.target_checks.is_empty()
            && script.cost_aura.is_none()
            && script.graveyard_play.is_none()
            && script.targeting_discards.is_none()
            && script.records_play_as.is_none()
            && script.draw_limit.is_none()
            && script.replacements.is_empty()
            && script.hero_guard.is_none()
            && script.conditional_keywords.is_none()
            && script.after_attack.is_none()
            && script.plague_multiplier.is_none()
            && script.deck_triggers.is_empty()
            && script.graveyard_triggers.is_empty()
            && script.quests.is_none()
            && script.tribute_when.is_none()
            && script.would_counter.is_none()
            && script.start_of_opponent_turn.is_none()
    }

    fn query_ids(args: Value) -> Vec<String> {
        jackioh_engine::catalog::query(&json_as(args))
            .iter()
            .map(|entry| entry.id.clone())
            .collect()
    }

    mod t_sheep_sheep_token_spec_s7 {
        use super::*;

        mod card_data_s7 {
            use super::*;

            #[test]
            fn s7_each_face_s_script_is_its_worth_toward_a_tribute_and_nothing_else_s3_2_r102() {
                crate::register_all();
                let scripts = script();
                assert!(is_only_tribute_worth(&scripts.base, SHEEP_TRIBUTE_VALUE));
                assert!(is_only_tribute_worth(&scripts.radiant, RADIANT_SHEEP_TRIBUTE_VALUE));
            }
        }

        #[test]
        fn r767000_the_kept_script_is_worth_3_on_its_radiant_face() {
            let kept = script_before_8853();
            assert!(is_only_tribute_worth(&kept.base, SHEEP_TRIBUTE_VALUE));
            assert!(is_only_tribute_worth(&kept.radiant, RADIANT_WORTH_BEFORE_8853));
        }

        mod base {
            use super::*;

            #[test]
            fn s3_2_and_s6_3_a_sheep_token_on_the_field_is_worth_2_tributes_every_other_unit_1() {
                let s = scenario(json!({
                    "seed": SEED,
                    "p1": { "field": ["core-t-sheep", "core-t-felinor", "core-025"] },
                }));

                let lane = |n: i32| s.unit(P1, n).expect("a unit in that lane");
                assert_eq!(tribute_value_of(s.state(), &lane(1)), 2);
                assert_eq!(tribute_value_of(s.state(), &lane(2)), 1);
                assert_eq!(tribute_value_of(s.state(), &lane(3)), 1);
            }

            #[test]
            fn r386_an_upgrade_makes_it_worth_3_tributes_and_a_degrade_1() {
                for (upgrade, worth) in [(true, 3), (false, 1)] {
                    let mut s = scenario(json!({ "seed": SEED, "p1": { "field": ["core-t-sheep"] } }));
                    let sheep = s.unit(P1, 1).expect("the Sheep Token").id;
                    let moved = if upgrade {
                        crate::upgrade_number(&mut s, &sheep, "worth")
                    } else {
                        crate::degrade_number(&mut s, &sheep, "worth")
                    };
                    assert_eq!(moved, worth);
                    assert_eq!(tribute_value_of(s.state(), s.card(sheep.as_str())), worth);
                }
            }

            #[test]
            fn s3_2_while_on_the_field_a_sheep_token_card_in_hand_is_no_tribute_candidate_at_all() {
                let s = scenario(json!({
                    "seed": SEED,
                    "p1": { "hand": ["core-022", "core-t-sheep"], "field": ["core-t-sheep"] },
                }));
                let cube = s.hand(P1).into_iter().next().expect("the Cube in hand");
                let on_field = s.unit(P1, 1).expect("a Sheep Token in p1's lane 1");

                let candidates: Vec<String> = legal_tribute_units(s.state(), P1, &cube)
                    .iter()
                    .map(|unit| unit.id.clone())
                    .collect();
                assert_eq!(candidates, vec![on_field.id.clone()]);
            }

            #[test]
            fn s6_3_one_sheep_token_alone_pays_n66_the_rock_s_tribute_1() {
                let mut s = scenario(json!({ "seed": SEED, "p1": { "hand": ["core-066"], "field": ["core-t-sheep"] } }));
                let sheep = s.unit(P1, 1).expect("a Sheep Token in p1's lane 1");

                s.play("core-066", json!({ "tributes": [sheep.id] }));

                s.expect_in_zone("core-066", "field");
                s.expect_in_zone(&sheep, "gone");
                assert!(s.pile(P1, "graveyard").is_empty());
            }

            #[test]
            fn r11_a_sheep_token_that_dies_in_combat_ceases_to_exist_and_never_reaches_a_graveyard() {
                let mut s = scenario(json!({ "seed": SEED, "p1": { "field": ["core-t-sheep"] }, "p2": { "field": ["core-025"] } }));
                let sheep = s.unit(P1, 1).expect("a Sheep Token in p1's lane 1");
                assert!(is_unit_token(s.state(), &sheep));

                let defender = s.unit(P2, 1).expect("p2's unit in lane 1");
                s.attack(&sheep, &defender);

                s.expect_events(json!(["destroyed"]));
                s.expect_in_zone(&sheep, "gone");
                // R11: the engine's lookup no longer finds it (the held instance is a stale snapshot).
                assert!(find_instance(s.state(), &sheep.id).is_none());
                assert!(s.pile(P1, "graveyard").is_empty());
                assert!(s.pile(P1, "exile").is_empty());
            }

            #[test]
            fn r11_a_unit_token_never_enters_a_graveyard_or_exile_so_a_fixture_may_not_put_one_there() {
                crate::register_all();
                expect_throw_with(
                    || {
                        scenario(json!({ "seed": SEED, "p1": { "graveyard": ["core-t-sheep"] } }));
                    },
                    "unit token",
                );
                expect_throw_with(
                    || {
                        scenario(json!({ "seed": SEED, "p1": { "exile": ["core-t-sheep"] } }));
                    },
                    "unit token",
                );
            }

            #[test]
            fn s5_1_and_s7_query_never_offers_the_sheep_token_unless_the_pool_names_tokens() {
                crate::register_all();
                let id = ID.to_string();

                assert!(!query_ids(json!({ "type": "Unit" })).contains(&id));
                assert!(!query_ids(json!({ "cost": 1 })).contains(&id));
                assert!(query_ids(json!({ "token": true })).contains(&id));
                assert_eq!(query_ids(json!({ "defId": "core-t-sheep" })), vec![id]);
            }
        }

        // §7's radiant face: R74 sets the flag, which selects the 2/2 face and its Script (worth 4).
        mod radiant_s7_2_2_worth_4_tributes {
            use super::*;

            #[test]
            fn r74_a_radiant_sheep_token_is_a_2_2_with_no_keywords() {
                let mut s = scenario(json!({ "seed": SEED, "p1": { "field": [{ "def": "core-t-sheep", "radiant": true }] } }));
                let sheep = s.unit(P1, 1).expect("a radiant Sheep Token in p1's lane 1");

                assert!(sheep.radiant);
                s.expect_stats(&sheep, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
                assert!(keywords_of(s.state(), &sheep).is_empty());
            }

            #[test]
            fn s3_2_s7_a_radiant_sheep_token_is_worth_4_tributes_where_the_base_one_is_worth_2() {
                let s = scenario(json!({
                    "seed": SEED,
                    "p1": { "field": [{ "def": "core-t-sheep", "radiant": true }, { "def": "core-t-felinor", "radiant": true }] },
                }));

                let first = s.unit(P1, 1).expect("a radiant Sheep Token in p1's lane 1");
                let second = s.unit(P1, 2).expect("a radiant Felinor Token in p1's lane 2");
                assert_eq!(tribute_value_of(s.state(), &first), 4);
                assert_eq!(tribute_value_of(s.state(), &second), 1);

                let base = scenario(json!({ "seed": SEED, "p1": { "field": [{ "def": "core-t-sheep" }] } }));
                let plain = base.unit(P1, 1).expect("a Sheep Token in p1's lane 1");
                assert_eq!(tribute_value_of(base.state(), &plain), 2);
            }

            #[test]
            fn r11_a_radiant_sheep_token_that_leaves_the_field_ceases_to_exist_just_as_the_base_face_does() {
                let mut s = scenario(json!({ "seed": SEED, "p1": { "field": [{ "def": "core-t-sheep", "radiant": true }] } }));
                let mut sheep = s.unit(P1, 1).expect("a radiant Sheep Token in p1's lane 1");

                assert_eq!(
                    move_to_zone(s.state_mut(), &mut sheep, OffFieldZone::Graveyard, Default::default()),
                    MoveResult::Vanished
                );

                s.expect_in_zone(&sheep, "gone");
                assert_eq!(sheep.zone.z(), ZoneName::Gone);
                assert!(s.pile(P1, "graveyard").is_empty());
            }
        }
    }
}
