//! #58 Rush Token Farm (SPEC §8.3, §8 Conventions, R62, §6.2, R64, §3.2, §10.4, §7, R386, R9157000).
//! Radiant ADDS the aura and KEEPS the summon (R62, §6.2). The aura is §10.4 layer 5, keyed on the card T-rush.

use jackioh_engine::effects::summon;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-058";

/// §7's shared Rush Token; the aura and summon name the same def.
const RUSH_TOKEN: &str = "core-t-rush";

fn start_of_turn() -> Hook {
    hook(|_ctx| vec![summon(json_as(json!({ "defId": RUSH_TOKEN })))])
}

/// §10.4 layer 5. `applies` reads instance data only (`controller`, `def_id`), never `unit_view`, or the
/// layers recurse. `ctx.self_.controller`, not the owner: control is what "your" means (R12).
fn rush_token_aura() -> AuraHook {
    aura_hook(|ctx| {
        // `buff` is declared (R386).
        let buff = param(&ctx, "buff");
        let controller = ctx.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller && identity_of(&unit.def_id) == RUSH_TOKEN),
            mod_: StatMod {
                attack: Some(buff),
                max_health: Some(buff),
                ..StatMod::default()
            },
        }]
    })
}

pub fn script() -> CardScripts {
    let start_of_turn = start_of_turn();
    CardScripts {
        base: Script {
            start_of_turn: Some(start_of_turn.clone()),
            ..Script::default()
        },
        radiant: Script {
            start_of_turn: Some(start_of_turn),
            aura: Some(rush_token_aura()),
            ..Script::default()
        },
    }
}

// R62/§6.2: start of turn fires on the controller's turn only, after the mana refresh, before the draw; R64:
// leftmost empty unlocked zone, a full row summons nothing. §8 Conventions: the face summons AND pumps.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn units_of(g: &Scenario, player: PlayerId) -> Vec<String> {
        (1..=5)
            .filter_map(|lane| g.unit(player, lane).map(|unit| unit.def_id))
            .collect()
    }

    /// Both sides need something to do, or R82's auto-end cascades.
    fn busy() -> Value {
        json!({ "hand": ["core-005"], "library": ["core-008", "core-011"] })
    }

    fn present(unit: Option<CardInstance>) -> CardInstance {
        match unit {
            Some(unit) => unit,
            None => panic!("expected a unit, found an empty zone"),
        }
    }

    mod base {
        use super::*;

        #[test]
        fn s6_2_summons_a_rush_token_at_its_controller_s_start_of_turn() {
            let mut g = scenario(json!({
                "p1": merged(busy(), json!({ "backrow": [{ "def": "core-058", "lane": 1 }] })),
                "p2": busy(),
            }));

            g.start_turn();

            assert_eq!(units_of(&g, P1), ["core-t-rush"]);
            g.expect_stats("core-t-rush", json!({ "attack": 3, "maxHealth": 3, "health": 3 }))
                .expect_events(json!(["turnStarted", "summoned"]));
        }

        #[test]
        fn r62_and_s6_2_it_fires_on_the_controller_s_turns_only_never_on_the_opponent_s() {
            let mut g = scenario(json!({
                "p1": merged(busy(), json!({ "backrow": [{ "def": "core-058", "lane": 1 }] })),
                "p2": busy(),
            }));

            g.start_turn();
            assert_eq!(units_of(&g, P1).len(), 1);

            g.end_turn();
            assert_eq!(units_of(&g, P1).len(), 1);
            assert_eq!(units_of(&g, P2).len(), 0);

            g.end_turn();
            assert_eq!(units_of(&g, P1), ["core-t-rush", "core-t-rush"]);
        }

        #[test]
        fn r64_takes_the_leftmost_empty_unit_zone() {
            let mut g = scenario(json!({
                "p1": merged(busy(), json!({
                    "backrow": [{ "def": "core-058", "lane": 1 }],
                    "field": [{ "def": "core-008", "lane": 1 }],
                })),
                "p2": busy(),
            }));

            g.start_turn();

            assert_eq!(g.unit(P1, 1).map(|unit| unit.def_id).as_deref(), Some("core-008"));
            assert_eq!(g.unit(P1, 2).map(|unit| unit.def_id).as_deref(), Some("core-t-rush"));
        }

        #[test]
        fn s3_2_a_full_row_summons_nothing_and_the_trigger_still_resolves() {
            let mut g = scenario(json!({
                "p1": merged(busy(), json!({
                    "backrow": [{ "def": "core-058", "lane": 1 }],
                    "field": [
                        { "def": "core-008", "lane": 1 },
                        { "def": "core-008", "lane": 2 },
                        { "def": "core-008", "lane": 3 },
                        { "def": "core-008", "lane": 4 },
                        { "def": "core-008", "lane": 5 },
                    ],
                })),
                "p2": busy(),
            }));

            g.start_turn();

            assert_eq!(units_of(&g, P1), vec!["core-008"; 5]);
            g.expect_in_zone("core-058", "field");
        }

        #[test]
        fn the_base_face_has_no_aura_a_rush_token_beside_it_is_a_plain_3_3() {
            let mut g = scenario(json!({
                "p1": { "backrow": [{ "def": "core-058", "lane": 1 }], "field": [{ "def": "core-t-rush", "lane": 1 }] },
            }));

            g.expect_stats("core-t-rush", json!({ "attack": 3, "maxHealth": 3, "health": 3 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn s10_4_layer_5_gives_your_rush_tokens_3_3() {
            let mut g = scenario(json!({
                "p1": {
                    "backrow": [{ "def": "core-058", "radiant": true, "lane": 1 }],
                    "field": [{ "def": "core-t-rush", "lane": 1 }],
                },
            }));

            g.expect_stats("core-t-rush", json!({ "attack": 6, "maxHealth": 6, "health": 6 }));
        }

        #[test]
        fn the_engine_cell_s_def_key_only_rush_tokens_and_only_the_ones_you_control() {
            let mut g = scenario(json!({
                "p1": {
                    "backrow": [{ "def": "core-058", "radiant": true, "lane": 1 }],
                    "field": [
                        { "def": "core-t-rush", "lane": 1 },
                        // Tempo Timmy is also a 3/3 Rush: stats and keywords are not a def match.
                        { "def": "core-011", "lane": 2 },
                    ],
                },
                "p2": { "field": [{ "def": "core-t-rush", "lane": 1 }] },
            }));

            let mine = present(g.unit(P1, 1));
            let theirs = present(g.unit(P2, 1));

            g.expect_stats(&mine, json!({ "attack": 6, "maxHealth": 6 }));
            g.expect_stats("core-011", json!({ "attack": 3, "maxHealth": 3 }));
            g.expect_stats(&theirs, json!({ "attack": 3, "maxHealth": 3 }));
        }

        #[test]
        fn r9157000_a_rush_token_with_a_card_fused_into_it_is_a_rush_token_still() {
            let mut g = scenario(json!({
                "p1": {
                    "backrow": [{ "def": "core-058", "radiant": true, "lane": 1 }],
                    "field": [{ "def": "core-t-rush", "lane": 1 }, { "def": "core-011", "lane": 2 }],
                },
            }));
            let (token, food) = (present(g.unit(P1, 1)), present(g.unit(P1, 2)));
            let mut events: Vec<GameEvent> = Vec::new();
            let mut rng = Rng::new(&g.state().seed, g.state().rng_cursor);
            let mut sink = EngineSink::new(g.state_mut(), &mut events, &mut rng);
            let fused = present(subsystems::fuse(
                &mut sink,
                json_as(json!({ "ingredients": [food], "target": token })),
            ));

            assert_ne!(fused.def_id, "core-t-rush");
            // The token's 3/3, Tempo Timmy's 3/3 and the aura's +3/+3.
            g.expect_stats(&fused, json!({ "attack": 9, "maxHealth": 9 }));
        }

        #[test]
        fn s10_4_layer_5_and_not_layer_4_the_aura_changes_no_buffs_on_the_instance() {
            let mut g = scenario(json!({
                "p1": {
                    "backrow": [{ "def": "core-058", "radiant": true, "lane": 1 }],
                    "field": [{ "def": "core-t-rush", "lane": 1 }],
                },
            }));

            let token = present(g.unit(P1, 1));
            assert_eq!(js(&token.buffs), json!({ "attack": 0, "health": 0 }));
            g.expect_stats("core-t-rush", json!({ "attack": 6, "maxHealth": 6 }));
        }

        #[test]
        fn s8_conventions_same_the_radiant_face_still_summons_a_token_and_pumps_that_one_too() {
            let mut g = scenario(json!({
                "p1": merged(busy(), json!({ "backrow": [{ "def": "core-058", "radiant": true, "lane": 1 }] })),
                "p2": busy(),
            }));

            g.start_turn();

            assert_eq!(units_of(&g, P1), ["core-t-rush"]);
            g.expect_stats("core-t-rush", json!({ "attack": 6, "maxHealth": 6, "health": 6 }));
        }

        #[test]
        fn the_3_3_is_real_in_combat_a_pumped_token_trades_with_a_6_attack_unit() {
            let mut g = scenario(json!({
                "p1": {
                    "backrow": [{ "def": "core-058", "radiant": true, "lane": 1 }],
                    "field": [{ "def": "core-t-rush", "lane": 1 }],
                },
                "p2": { "field": [{ "def": "core-019", "lane": 1 }] },
            }));

            // 9 back kills the 6-health token: R11, a unit token leaving the field ceases to exist.
            let token = present(g.unit(P1, 1));

            g.attack(&token, "core-019");

            g.expect_stats("core-019", json!({ "health": 3, "maxHealth": 9 }))
                .expect_in_zone(&token, "gone");
        }

        #[test]
        fn r386_an_upgrade_makes_the_aura_4_4_and_a_degrade_2_2() {
            for (upgrade, buff) in [(true, 4), (false, 2)] {
                let mut g = scenario(json!({
                    "p1": {
                        "backrow": [{ "def": "core-058", "radiant": true, "lane": 1 }],
                        "field": [{ "def": "core-t-rush", "lane": 1 }],
                    },
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut g, "core-058", "buff")
                } else {
                    crate::degrade_number(&mut g, "core-058", "buff")
                };
                assert_eq!(moved, buff);
                g.expect_stats("core-t-rush", json!({ "attack": 3 + buff, "maxHealth": 3 + buff }));
            }
        }
    }
}
