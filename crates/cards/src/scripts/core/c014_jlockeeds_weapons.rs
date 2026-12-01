//! #14 Jlockeed's Weapons (SPEC §8.1).
//! Only the number changes on the Radiant face (§8). An aura is §10.4 layer 5, recomputed on every read
//! (`aura_mods`), so it covers units summoned later and vanishes with its source. `applies` reads
//! instance data only, never `unit_view`, or the layers would recurse. "Your units" are the controller's
//! in the `units` row or standing in the backrow (R1081000); a stolen unit stops matching as `controller`
//! is compared (R78 resets it on the way out). R83's "a Reborn body the board has granted Rush" is this.

use jackioh_engine::prelude::*;

pub const ID: &str = "core-014";

/// `attack` is declared (R386), read off the face up.
fn weapons_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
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
                keywords: Some(vec![Keyword::Rush, Keyword::FirstStrike]),
                ..StatMod::default()
            },
        }]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(weapons_aura()),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// #15's Cry (R1) summons under the aura; #36 removes it. Rush is §4.1's, First Strike §4.3 step 1's.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const SPECIESIST: &str = "stand-in (2) 4/1 R8/2";

    fn lane(s: &Scenario, player: PlayerId, at: i32) -> CardInstance {
        match s.unit(player, at) {
            Some(unit) => unit,
            None => panic!("no unit in {player} lane {at}"),
        }
    }

    mod n14_jlockeed_s_weapons {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn gives_allied_units_1_attack_while_it_is_on_the_field() {
                let mut s = scenario(json!({
                    "p1": { "backrow": ["core-014"], "field": ["core-008"], "hand": ["core-005"], "library": ["core-005"] },
                    "p2": { "field": [SPECIESIST], "hand": ["core-005"], "library": ["core-005"] }
                }));

                // Mr. Vanilla is printed 4/4.
                s.expect_stats("core-008", json!({ "attack": 5, "health": 4, "maxHealth": 4 }));
                // "Your units": the enemy's is untouched.
                s.expect_stats(SPECIESIST, json!({ "attack": 4, "health": 1, "maxHealth": 1 }));
            }

            #[test]
            fn grants_first_strike_so_a_4_health_ally_kills_speciesist_and_takes_nothing_back_s4_3() {
                let mut s = scenario(json!({
                    "p1": { "backrow": ["core-014"], "field": ["core-008"], "hand": ["core-005"], "library": ["core-005"] },
                    "p2": { "field": [SPECIESIST], "hand": ["core-005"], "library": ["core-005"] }
                }));
                let speciesist = s.card(SPECIESIST).clone();

                s.attack("core-008", SPECIESIST);

                s.expect_in_zone(&speciesist, "graveyard");
                // Without First Strike the exchange is simultaneous and Speciesist's 4 kills the ally.
                s.expect_stats("core-008", json!({ "health": 4 }));
            }

            #[test]
            fn covers_a_unit_summoned_after_it_rush_included_s10_4_layer_5_r83() {
                let mut s = scenario(json!({
                    "p1": { "backrow": ["core-014"], "hand": ["core-015", "core-005"], "library": ["core-005"] },
                    "p2": { "field": [SPECIESIST], "hand": ["core-005"], "library": ["core-005"] }
                }));

                // #15 and its Cry's Rush Token both land after the aura.
                s.play("core-015", json!({}));
                let first = lane(&s, PlayerId::P1, 1);
                let second = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&first, json!({ "attack": 2, "health": 1 }));
                s.expect_stats(&second, json!({ "attack": 4, "health": 3 }));

                // Summoning sick, and it attacks a unit anyway: the granted Rush.
                let speciesist = s.card(SPECIESIST).clone();
                s.attack("core-015", SPECIESIST);

                s.expect_in_zone(&speciesist, "graveyard");
                s.expect_stats("core-015", json!({ "health": 1 })); // the granted First Strike kept it alive
            }

            #[test]
            fn takes_the_whole_aura_away_when_it_is_destroyed() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": ["core-014"],
                        "field": ["core-008"],
                        "hand": ["core-036", "core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "field": [SPECIESIST], "hand": ["core-005"], "library": ["core-005"] }
                }));
                let weapons = s.card("core-014").clone();
                s.expect_stats("core-008", json!({ "attack": 5 }));

                // #36, aimed at the ally Field Spell.
                s.play("core-036", json!({ "targets": [{ "pick": "instance", "instanceId": weapons.id }] }));

                s.expect_in_zone(&weapons, "graveyard");
                s.expect_stats("core-008", json!({ "attack": 4, "health": 4, "maxHealth": 4 }));
                // With no First Strike, Speciesist's 4 now kills the ally.
                let ally = s.card("core-008").clone();
                s.attack("core-008", SPECIESIST);
                s.expect_in_zone(&ally, "graveyard");
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn gives_3_attack_and_keeps_both_keywords_s8_conventions_only_the_number_changes() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [{ "def": "core-014", "radiant": true }],
                        "field": ["core-008"],
                        "hand": ["core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "field": [SPECIESIST], "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.expect_stats("core-008", json!({ "attack": 7, "health": 4, "maxHealth": 4 }));

                let speciesist = s.card(SPECIESIST).clone();
                s.attack("core-008", SPECIESIST);

                s.expect_in_zone(&speciesist, "graveyard");
                s.expect_stats("core-008", json!({ "health": 4 })); // First Strike still granted
            }

            #[test]
            fn covers_a_unit_summoned_after_it_at_3_rush_included() {
                let mut s = scenario(json!({
                    "p1": {
                        "backrow": [{ "def": "core-014", "radiant": true }],
                        "hand": ["core-015", "core-005"],
                        "library": ["core-005"]
                    },
                    "p2": { "field": [SPECIESIST], "hand": ["core-005"], "library": ["core-005"] }
                }));

                s.play("core-015", json!({}));

                let first = lane(&s, PlayerId::P1, 1);
                let second = lane(&s, PlayerId::P1, 2);
                s.expect_stats(&first, json!({ "attack": 4, "health": 1 }));
                s.expect_stats(&second, json!({ "attack": 6, "health": 3 }));
                let speciesist = s.card(SPECIESIST).clone();
                s.attack("core-015", SPECIESIST);
                s.expect_in_zone(&speciesist, "graveyard");
                assert!(s.unit(PlayerId::P2, 1).is_none());
            }
        }

        /// +1 is its `min`: an Upgrade gives 2, no Degrade is offered.
        #[test]
        fn r386_an_upgrade_gives_2_attack_and_no_degrade_goes_below_1() {
            let mut s = scenario(json!({ "p1": { "backrow": ["core-014"], "field": ["core-008"] } }));
            assert!(!crate::can_degrade_number(&s, "core-014", "attack"));
            assert_eq!(crate::upgrade_number(&mut s, "core-014", "attack"), 2);
            s.expect_stats("core-008", json!({ "attack": 6, "health": 4 }));
            assert_eq!(crate::degrade_number(&mut s, "core-014", "attack"), 1);
            s.expect_stats("core-008", json!({ "attack": 5, "health": 4 }));
        }
    }

    #[test]
    fn r1081000_a_unit_standing_in_the_backrow_is_one_of_your_units() {
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": "core-014", "lane": 1 }], "field": ["core-008"], "hand": ["core-005"] },
            "p2": { "hand": ["core-005"] }
        }));
        let vanilla = s.card("core-008").id.clone();
        crate::stand_in_backrow(&mut s, &vanilla, 2);
        s.expect_stats(vanilla.as_str(), json!({ "attack": 5, "health": 4 }));
        assert!(s.stats(vanilla.as_str()).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush));
    }
}
