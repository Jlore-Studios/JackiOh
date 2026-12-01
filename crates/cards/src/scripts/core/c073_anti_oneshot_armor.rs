//! #73 Anti-oneshot Armor (SPEC §8.3, R275, §8): the Radiant face's cap is tightened, its hero armoured AND
//! its Cry draws twice as many. `script_v0_5_9f` is kept for the replays before that (R767000).
//! The cap is step 3 of the §4.4 damage pipeline, so the card only contributes a static flag:
//! `damage.rs hero_damage_cap` reads `static_flags.anti_oneshot`, takes `ANTI_ONESHOT_CAP.radiant` for a
//! radiant instance (else `.base`) and clamps with the smallest. Per damage instance, hero-only; no
//! radiant-specific code here.
//! The Radiant face's Armor is #84 Going Long's layer (`heroArmor`, §4.4 step 2, R124), its number the
//! declared `armor` (R749), read by `damage::hero_armor_of`.
//! R18: "lose health" is not damage and never calls `hero_damage_cap`, so #27's "you lose 7 health" goes
//! through in full. §5.1 and §3.2: a played Field Spell is public, so nothing here touches `face_up`. The
//! Cry fires only when played from hand or cast (R1).

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-073";

/// The cap is the declared `cap` (R386), the Cry's draw the declared `draw`: both faces run this one script.
/// `hero_armor`: the Radiant face's "Your hero has Armor {armor}".
fn anti_oneshot_armor(hero_armor: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            anti_oneshot: Some(true),
            hero_armor: hero_armor.then_some(FlagOrCount::Flag(true)),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| vec![draw(json_as(json!({ "count": param(&*ctx, "draw") })))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: anti_oneshot_armor(false),
        radiant: anti_oneshot_armor(true),
    }
}

/// R767000: through v0.5.9f its Radiant face gave its hero no Armor; `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_v0_5_9f() -> CardScripts {
    let base = anti_oneshot_armor(false);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// #73 — R275. The 12-damage hit is a radiant core-002 set to 12/2 (`statsOverride`): a `field` setup
// fires no Cry (R1), so the attack is a bare 12-damage instance. R18 (lose health bypasses the cap) is
// the engine's rule, tested in `crates/engine/tests/rules/damage.rs`.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::def_ids;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    fn setup(opts: Value) -> Scenario {
        scenario(opts)
    }

    use crate::js;

    fn damage_to(s: &Scenario, target_id: &str) -> Vec<i64> {
        s.events()
            .iter()
            .map(js)
            .filter(|event| event["type"] == "damage")
            .filter(|event| event["targetId"] == target_id)
            .filter_map(|event| event["amount"].as_i64())
            .collect()
    }

    fn drawn_count(s: &Scenario) -> usize {
        s.events().iter().map(js).filter(|event| event["type"] == "drawn").count()
    }

    mod anti_oneshot_armor_base {
        use super::*;

        #[test]
        fn s4_4_step_3_a_12_damage_hit_on_the_protected_hero_becomes_4() {
            let mut s = setup(json!({
                "seed": "core-073-cap-12",
                "active": "p2",
                "p1": { "backrow": ["core-073"], "hand": ["core-005"] },
                "p2": { "field": [{ "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } }], "hand": ["core-005"] },
            }));
            let speciesist = s.unit(P2, 1).expect("setup: a radiant Speciesist in p2's lane 1");
            s.expect_stats(&speciesist, json!({ "attack": 12 }));

            s.attack(&speciesist, "hero");

            s.expect_health(P1, 26);
            assert_eq!(damage_to(&s, "hero-p1"), [4]);
        }

        #[test]
        fn the_cap_is_per_damage_instance_so_two_12_hits_cost_4_each() {
            let mut s = setup(json!({
                "seed": "core-073-per-instance",
                "active": "p2",
                "p1": { "backrow": ["core-073"], "hand": ["core-005"] },
                "p2": {
                    "field": [
                        { "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } },
                        { "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } },
                    ],
                    "hand": ["core-005"],
                },
            }));
            let first = s.unit(P2, 1).expect("setup: a radiant Speciesist in p2's lane 1");
            let second = s.unit(P2, 2).expect("setup: a radiant Speciesist in p2's lane 2");

            s.attack(&first, "hero").attack(&second, "hero");

            s.expect_health(P1, 22);
            assert_eq!(damage_to(&s, "hero-p1"), [4, 4]);
        }

        #[test]
        fn hero_only_a_unit_on_the_protected_side_takes_the_whole_12() {
            let mut s = setup(json!({
                "seed": "core-073-hero-only",
                "active": "p2",
                // core-019 Midrange Menace is 9/9 with Taunt, so it is the only legal target anyway.
                "p1": { "field": ["core-019"], "backrow": ["core-073"], "hand": ["core-005"] },
                "p2": { "field": [{ "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } }], "hand": ["core-005"] },
            }));
            let menace = s.unit(P1, 1).expect("setup: Midrange Menace in p1's lane 1");
            let speciesist = s.unit(P2, 1).expect("setup: a radiant Speciesist in p2's lane 1");

            s.attack(&speciesist, &menace);

            // A capped 4 would have left a 9-health unit alive; the full 12 kills it.
            assert_eq!(damage_to(&s, &menace.id), [12]);
            s.expect_in_zone(&menace, "graveyard").expect_health(P1, 30);
        }

        #[test]
        fn s4_4_puts_armor_step_2_before_the_cap_step_3_so_a_hit_already_under_the_cap_keeps_its_reduction() {
            let mut s = setup(json!({
                "seed": "core-073-armor-order",
                "active": "p2",
                "p1": { "backrow": ["core-073"], "hand": ["core-005"], "armor": 10 },
                "p2": { "field": [{ "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } }], "hand": ["core-005"] },
            }));
            let speciesist = s.unit(P2, 1).expect("setup: a radiant Speciesist in p2's lane 1");

            s.attack(&speciesist, "hero");

            // 12 − 10 armor = 2, and min(2, 4) is 2 — not the cap's 4.
            s.expect_health(P1, 28);
            assert_eq!(damage_to(&s, "hero-p1"), [2]);
        }

        #[test]
        fn cry_draw_1() {
            let mut s = setup(json!({
                "seed": "core-073-cry",
                "p1": { "hand": ["core-073", "core-005"], "library": ["core-035", "core-036"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.play("core-073", json!({}));

            assert_eq!(s.hand(P1).len(), 2);
            assert!(s.hand(P1).iter().any(|card| card.def_id == "core-035"));
            assert_eq!(s.pile(P1, "library").len(), 1);
            s.expect_events(json!(["cardPlayed", "summoned", "drawn", "addedToHand"]));
            // §5.1: it went to the backrow and stayed there.
            assert_eq!(s.backrow(P1, 1).map(|card| card.def_id), Some("core-073".to_string()));
        }
    }

    mod anti_oneshot_armor_radiant {
        use super::*;

        #[test]
        fn r124_its_hero_has_armor_1_while_it_stands_the_base_face_none() {
            let radiant = setup(json!({
                "p1": { "backrow": [{ "def": "core-073", "radiant": true }], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            assert_eq!(jackioh_engine::damage::hero_armor_of(radiant.state(), P1), 1);
            let base = setup(json!({
                "p1": { "backrow": ["core-073"], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            assert_eq!(jackioh_engine::damage::hero_armor_of(base.state(), P1), 0);
            crate::under_kept("core-073", super::super::script_v0_5_9f(), || {
                let kept = setup(json!({
                    "p1": { "backrow": [{ "def": "core-073", "radiant": true }], "hand": ["core-005"] },
                    "p2": { "hand": ["core-005"] },
                }));
                assert_eq!(
                    jackioh_engine::damage::hero_armor_of(kept.state(), P1),
                    0,
                    "v0.5.9f's Radiant face gave none"
                );
            });
        }

        #[test]
        fn radiant_caps_at_3_the_same_12_damage_hit_becomes_3() {
            let mut s = setup(json!({
                "seed": "core-073-radiant-cap",
                "active": "p2",
                "p1": { "backrow": [{ "def": "core-073", "radiant": true }], "hand": ["core-005"] },
                "p2": { "field": [{ "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } }], "hand": ["core-005"] },
            }));
            let speciesist = s.unit(P2, 1).expect("setup: a radiant Speciesist in p2's lane 1");
            assert_eq!(s.backrow(P1, 1).map(|card| card.radiant), Some(true));

            s.attack(&speciesist, "hero");

            s.expect_health(P1, 27);
            assert_eq!(damage_to(&s, "hero-p1"), [3]);
        }

        #[test]
        fn radiant_is_still_hero_only_and_still_per_instance() {
            let mut s = setup(json!({
                "seed": "core-073-radiant-scope",
                "active": "p2",
                "p1": { "field": ["core-019"], "backrow": [{ "def": "core-073", "radiant": true }], "hand": ["core-005"] },
                "p2": {
                    "field": [
                        { "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } },
                        { "def": "core-002", "radiant": true, "statsOverride": { "attack": 12, "health": 2 } },
                    ],
                    "hand": ["core-005"],
                },
            }));
            let menace = s.unit(P1, 1).expect("setup: Midrange Menace in p1's lane 1");
            let first = s.unit(P2, 1).expect("setup: a radiant Speciesist in p2's lane 1");
            let second = s.unit(P2, 2).expect("setup: a radiant Speciesist in p2's lane 2");

            s.attack(&first, &menace);
            assert_eq!(damage_to(&s, &menace.id), [12]);

            // The Taunt unit is gone, so the hero is reachable; two instances would be 3 + 3.
            s.attack(&second, "hero");
            s.expect_health(P1, 27);
            assert_eq!(damage_to(&s, "hero-p1"), [3]);
        }

        #[test]
        fn radiant_cry_draw_2_r275_the_cap_tightens_and_the_cry_doubles() {
            let mut s = setup(json!({
                "seed": "core-073-radiant-cry",
                "p1": {
                    "hand": [{ "def": "core-073", "radiant": true }, "core-005"],
                    "library": ["core-035", "core-036", "core-037"],
                },
                "p2": { "hand": ["core-005"] },
            }));

            s.play("core-073", json!({}));

            // Two in hand, one played, two drawn — the top two, the third left in the library.
            assert_eq!(s.hand(P1).len(), 3);
            let hand = def_ids(&s.hand(P1));
            assert!(["core-035", "core-036"].iter().all(|id| hand.iter().any(|held| held == id)));
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, ["core-037"]);
            assert_eq!(drawn_count(&s), 2);
            s.expect_events(json!(["cardPlayed", "summoned", "drawn", "drawn"]));
            assert_eq!(s.backrow(P1, 1).map(|card| card.radiant), Some(true));
        }

        #[test]
        fn r386_an_upgrade_draws_2_and_a_radiant_degrade_1() {
            for (radiant, upgrade, draws) in [(false, true, 2), (true, false, 1)] {
                let mut s = setup(json!({
                    "seed": "core-073-tuned-draw",
                    "p1": { "hand": [{ "def": "core-073", "radiant": radiant }, "core-005"], "library": ["core-035", "core-036", "core-037"] },
                    "p2": { "hand": ["core-005"] },
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "core-073", "draw")
                } else {
                    crate::degrade_number(&mut s, "core-073", "draw")
                };
                assert_eq!(moved, draws);
                s.play("core-073", json!({}));
                assert_eq!(drawn_count(&s), draws as usize);
            }
        }

        #[test]
        fn r386_an_upgrade_lowers_the_cap_to_3_and_a_degrade_raises_it_to_5() {
            for (upgrade, cap) in [(true, 3), (false, 5)] {
                let mut s = setup(json!({
                    "seed": "core-073-tuned-cap",
                    "active": "p2",
                    "p1": { "backrow": ["core-073"], "hand": ["core-005"], "library": ["core-035"] },
                    "p2": { "hand": ["core-016", "core-005"], "field": ["core-019"] },
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "core-073", "cap")
                } else {
                    crate::degrade_number(&mut s, "core-073", "cap")
                };
                assert_eq!(moved, cap);
                s.attack("core-019", "hero");
                s.expect_health(P1, 30 - cap);
            }
        }
    }
}
