//! SPEC §8.11 Training Grounds #45 Legacy: Jlockeed's Weapons (R1420, R2194000, R2195003, R2511000, R2511001, R767000).
//! Its own card, not Core #14's re-export (§8.1, §8). An aura is §10.4 layer 5 (`aura_mods`, engine/src/layers.rs),
//! recomputed on every read; `applies` reads instance data only, never `unit_view`, or the layers would recurse.
//! "Your units" are the controller's units in the `units` row or the backrow (R1081000), compared by
//! `controller` (R78 resets it). Rush from this aura, through v0.6.5b, is R83's "board-granted Rush".

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-045";

/// +`attack` (the declared number, R386) and `keywords` to the controller's units (§10.4 layer 5).
fn weapons_aura(keywords: Vec<Keyword>) -> AuraHook {
    aura_hook(move |args: HookArgs<'_>| {
        let attack = param(&args, "attack");
        let controller = args.self_.controller;
        let state = args.state;
        vec![AuraEntry {
            // R1081000: a Unit standing in the backrow is one of "your units".
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == controller && in_units_row_or_standing(state, unit)
            }),
            mod_: StatMod {
                attack: Some(attack),
                keywords: (!keywords.is_empty()).then(|| keywords.clone()),
                ..StatMod::default()
            },
        }]
    })
}

fn weapons(keywords: Vec<Keyword>) -> CardScripts {
    let base = Script {
        aura: Some(weapons_aura(keywords)),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    weapons(vec![])
}

/// R767000: through v0.6.5b the aura granted Rush; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_5b() -> CardScripts {
    weapons(vec![Keyword::Rush])
}

/// R767000: through v0.5.11r the aura granted +3 (Radiant +6), Rush and First Strike; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_11o() -> CardScripts {
    weapons(vec![Keyword::Rush, Keyword::FirstStrike])
}

// TG #45 (§8.11, §4.1, §4.3, R1, #36, §8): removed via #36 Magic Jammed.
#[cfg(test)]
mod tests {
    use super::{script_v0_5_11o, script_v0_6_5b};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const ENEMY: &str = "stand-in (2) 4/1 R8/2";

    fn lane(s: &Scenario, player: PlayerId, at: i32) -> CardInstance {
        match s.unit(player, at) {
            Some(unit) => unit,
            None => panic!("no unit in {player} lane {at}"),
        }
    }

    fn kinds(s: &Scenario) -> Vec<KeywordKind> {
        s.stats("core-008").keywords.iter().map(|keyword| keyword.kind()).collect()
    }

    mod n14_jlockeed_s_weapons {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn gives_allied_units_4_attack_while_it_is_on_the_field() {
                let mut s = scenario(json!({
                    "p1": { "backrow": ["traininggrounds-045"], "field": ["core-008"], "hand": ["core-005"], "library": ["core-005"] },
                    "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.expect_stats("core-008", json!({ "attack": 8, "health": 4, "maxHealth": 4 }));
                // The enemy 4/1 is no "your unit": untouched.
                s.expect_stats(ENEMY, json!({ "attack": 4, "health": 1, "maxHealth": 1 }));
            }

            /// No keyword is left, so the exchange is simultaneous (§4.3): the enemy's 4 kills the ally.
            #[test]
            fn grants_no_rush_and_no_first_strike_so_a_4_health_ally_trades_with_a_4_1_s4_3() {
                let mut s = scenario(json!({
                    "p1": { "backrow": ["traininggrounds-045"], "field": ["core-008"], "hand": ["core-005"], "library": ["core-005"] },
                    "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
                }));
                assert!(!kinds(&s).contains(&KeywordKind::Rush));
                assert!(!kinds(&s).contains(&KeywordKind::FirstStrike));
                let enemy = s.card(ENEMY).clone();
                let ally = s.card("core-008").clone();

                s.attack("core-008", ENEMY);

                s.expect_in_zone(&enemy, "graveyard");
                s.expect_in_zone(&ally, "graveyard");
            }

            #[test]
            fn covers_a_unit_summoned_after_it_and_grants_it_no_rush_s10_4_layer_5() {
                let mut s = scenario(json!({
                    "p1": { "backrow": ["traininggrounds-045"], "hand": ["core-015", "core-005"], "library": ["core-005"] },
                    "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
                }));

                // #15's Cry summons a 3/3 Rush Token: both land after the Field Spell, both covered.
                s.play("core-015", json!({}));
                let first = lane(&s, PlayerId::P1, 1);
                let second = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&first, json!({ "attack": 5, "health": 1 }));
                s.expect_stats(&second, json!({ "attack": 7, "health": 3 }));

                // Summoning sick, no Rush from the aura: cannot attack.
                s.expect_refused(|s| s.attack("core-015", ENEMY));
                // The Rush Token prints its own Rush: it kills the 4/1 and dies to its 4.
                let enemy = s.card(ENEMY).clone();
                s.attack(&second, ENEMY);
                s.expect_in_zone(&enemy, "graveyard");
                s.expect_in_zone(&second, "gone");
            }

            #[test]
            fn takes_the_whole_aura_away_when_it_is_destroyed() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": ["traininggrounds-045"],
                        "field": ["core-008"],
                        "hand": ["core-036", "core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
                }));
                let weapons = s.card("traininggrounds-045").clone();
                s.expect_stats("core-008", json!({ "attack": 8 }));

                s.play("core-036", json!({ "targets": [{ "pick": "instance", "instanceId": weapons.id }] }));

                s.expect_in_zone(&weapons, "graveyard");
                s.expect_stats("core-008", json!({ "attack": 4, "health": 4, "maxHealth": 4 }));
                // No First Strike: the enemy's 4 kills the ally in the simultaneous step.
                let ally = s.card("core-008").clone();
                s.attack("core-008", ENEMY);
                s.expect_in_zone(&ally, "graveyard");
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn gives_8_attack_and_no_keyword_s8_conventions_only_the_number_changes() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [{ "def": "traininggrounds-045", "radiant": true }],
                        "field": ["core-008"],
                        "hand": ["core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.expect_stats("core-008", json!({ "attack": 12, "health": 4, "maxHealth": 4 }));
                assert!(!kinds(&s).contains(&KeywordKind::Rush));
                assert!(!kinds(&s).contains(&KeywordKind::FirstStrike));

                let enemy = s.card(ENEMY).clone();
                let ally = s.card("core-008").clone();
                s.attack("core-008", ENEMY);

                s.expect_in_zone(&enemy, "graveyard");
                s.expect_in_zone(&ally, "graveyard"); // no First Strike: the exchange is simultaneous
            }

            #[test]
            fn covers_a_unit_summoned_after_it_at_8_and_grants_no_rush() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [{ "def": "traininggrounds-045", "radiant": true }],
                        "hand": ["core-015", "core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.play("core-015", json!({}));

                let first = lane(&s, PlayerId::P1, 1);
                let second = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&first, json!({ "attack": 9, "health": 1 }));
                s.expect_stats(&second, json!({ "attack": 11, "health": 3 }));
                s.expect_refused(|s| s.attack("core-015", ENEMY));
                let enemy = s.card(ENEMY).clone();
                s.attack(&second, ENEMY);
                s.expect_in_zone(&enemy, "graveyard");
                assert!(s.unit(PlayerId::P2, 1).is_none());
            }
        }

        #[test]
        fn r386_an_upgrade_gives_5_attack_and_a_degrade_3() {
            for (upgrade, attack) in [(true, 5), (false, 3)] {
                let mut s = scenario(json!({ "p1": { "backrow": ["traininggrounds-045"], "field": ["core-008"] } }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "traininggrounds-045", "attack")
                } else {
                    crate::degrade_number(&mut s, "traininggrounds-045", "attack")
                };
                assert_eq!(moved, attack);
                s.expect_stats("core-008", json!({ "attack": 4 + attack, "health": 4 }));
            }
        }
    }

    /// R1081000: a backrow Unit is one of "your units": +4 attack, no Rush.
    #[test]
    fn r1081000_a_unit_standing_in_the_backrow_is_one_of_your_units() {
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": "traininggrounds-045", "lane": 1 }], "field": ["core-008"], "hand": ["core-005"] },
            "p2": { "hand": ["core-005"] }
        }));
        let vanilla = s.card("core-008").id.clone();
        crate::stand_in_backrow(&mut s, &vanilla, 2);
        s.expect_stats(vanilla.as_str(), json!({ "attack": 8, "health": 4 }));
        assert!(!s.stats(vanilla.as_str()).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush));
    }

    /// R2195003: frozen against Core #14's later patches: adds 4 (Radiant 8) and no keyword, where Core #14 adds Rush and First Strike.
    #[test]
    fn r2195003_the_legacy_card_is_its_own_copy_and_no_longer_plays_as_core_014() {
        crate::register_all();
        let aura = |id: &str, radiant: bool| -> Vec<KeywordKind> {
            let s = scenario(json!({
                "p1": { "backrow": [{ "def": id, "radiant": radiant }], "field": ["core-008"], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] }
            }));
            s.stats("core-008").keywords.iter().map(|keyword| keyword.kind()).collect()
        };
        for radiant in [false, true] {
            let legacy = aura("traininggrounds-045", radiant);
            let core = aura("core-014", radiant);
            assert!(!legacy.contains(&KeywordKind::Rush), "radiant {radiant}");
            assert!(!legacy.contains(&KeywordKind::FirstStrike), "radiant {radiant}");
            assert!(core.contains(&KeywordKind::Rush), "radiant {radiant}");
            assert!(core.contains(&KeywordKind::FirstStrike), "radiant {radiant}");
        }
    }

    /// R767000: through v0.6.5b the aura gave Rush too.
    #[test]
    fn r767000_the_script_kept_for_v0_6_5b_grants_rush_and_no_first_strike() {
        crate::under_kept("traininggrounds-045", script_v0_6_5b(), || {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [{ "def": "traininggrounds-045", "radiant": radiant }],
                        "hand": ["core-015", "core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
                }));
                s.play("core-015", json!({}));
                let first = lane(&s, PlayerId::P1, 1);
                let kinds: Vec<KeywordKind> = s.stats(&first).keywords.iter().map(|keyword| keyword.kind()).collect();
                assert!(kinds.contains(&KeywordKind::Rush), "radiant {radiant}");
                assert!(!kinds.contains(&KeywordKind::FirstStrike), "radiant {radiant}");
                let enemy = s.card(ENEMY).clone();
                s.attack(&first, ENEMY);
                s.expect_in_zone(&enemy, "graveyard");
            }
        });
    }

    /// R767000: through v0.5.11r the aura gave +3 (Radiant +6), Rush and First Strike.
    #[test]
    fn r767000_the_script_kept_for_v0_5_11o_grants_rush_and_first_strike_as_before() {
        crate::under_kept("traininggrounds-045", script_v0_5_11o(), || {
            let mut s = scenario(json!({
                "p1": { "backrow": ["traininggrounds-045"], "field": ["core-008"], "hand": ["core-005"], "library": ["core-005"] },
                "p2": { "field": [ENEMY], "hand": ["core-005"], "library": ["core-005"] }
            }));
            let kinds: Vec<KeywordKind> =
                s.stats("core-008").keywords.iter().map(|keyword| keyword.kind()).collect();
            assert!(kinds.contains(&KeywordKind::Rush));
            assert!(kinds.contains(&KeywordKind::FirstStrike));
            let enemy = s.card(ENEMY).clone();
            s.attack("core-008", ENEMY);
            s.expect_in_zone(&enemy, "graveyard");
            s.expect_stats("core-008", json!({ "health": 4 }));
        });
    }
}
