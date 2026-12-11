//! SPEC §8.15 S++ #6 Spacemine Launcher (R1852000, R384, R1751000, R64, R5682000, R688, R53, R5966000, R767000, R6510004).
//! A Spacemine attacks an enemy Unit. R6510004: since issue #6510 it is S++ #6.1 Tiny Spacemine, once a turn on
//! either face; `script_before_6510` summoned S #49 Spacemine, twice a turn on the Radiant face.

use jackioh_engine::effects::{forced_attacks, summon};
use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape::c049_spacemine::ID as SPACEMINE;
use crate::scripts::stinkyscape_plus_plus::c006_1_tiny_spacemine::ID as TINY_SPACEMINE;

pub const ID: &str = "stinkyscapeplusplus-006";

const USES: i32 = 1;
/// Before issue #6510 (R6510004).
const RADIANT_USES_BEFORE_6510: i32 = 2;

/// `mine`, the Unit it summons, Radiant on the Radiant face, `uses` times a turn.
fn launch(radiant: bool, uses: i32, mine: &'static str) -> Script {
    let shown = if radiant { "Radiant " } else { "" };
    let label = format!(
        "Summon a {shown}{} to attack an enemy Unit",
        crate::card_def(mine).name
    );
    let activation = ActivationDecl {
        id: "launchSpacemine".to_string(),
        label,
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"] }),
        )],
        modes: Vec::new(),
        can_activate: Some(condition_hook(move |c| {
            // R430, R5966000: the Spacemine's whole fit (a GIGA's four zones) and an enemy Unit to name.
            summon_lands_for(c.state, c.controller, mine, radiant)
                && !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(move |ctx| {
            if ctx.targets.is_empty() {
                return Vec::new();
            }
            vec![
                summon(json_as(json!({ "defId": mine, "radiant": radiant }))),
                forced_attacks(json_as(json!({
                    "attackers": { "side": "self", "defId": mine, "summonedThisScript": true },
                    "target": { "spec": { "of": "chosen" } },
                }))),
            ]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: launch(false, USES, TINY_SPACEMINE),
        radiant: launch(true, USES, TINY_SPACEMINE),
    }
}

/// R767000, R6510004: before issue #6510 it summoned a Spacemine, the Radiant face twice a turn.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: launch(false, USES, SPACEMINE),
        radiant: launch(true, RADIANT_USES_BEFORE_6510, SPACEMINE),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_6510};

    /// R6510004: S++ #6.1 Tiny Spacemine, 3/1 (Radiant 6/2).
    const SPACEMINE: &str = "stinkyscapeplusplus-006-1";
    const SPACEMINE_ATTACK: i32 = 3;
    const RADIANT_SPACEMINE_ATTACK: i32 = 6;
    /// Before issue #6510: S #49 Spacemine, 5/1 (Radiant 10/2).
    const OLD_SPACEMINE: &str = "stinkyscape-049";
    const OLD_RADIANT_SPACEMINE_ATTACK: i32 = 10;
    /// Strikes back for 0, so the Spacemine outlives its attack.
    const TOUGH: &str = "stand-in (1) 0/30";
    const TOUGH_HEALTH: i32 = 30;
    const BODY: &str = "stand-in (2) 2/2";
    const RADIANT_USES_BEFORE_6510: i32 = 2;

    fn launcher(radiant: bool) -> Value {
        json!({ "def": ID, "radiant": radiant })
    }

    fn board(seed: &str, p1_field: Value, p2_field: Value) -> Scenario {
        crate::weapon_board(seed, json!({ "field": p1_field }), json!({ "field": p2_field }))
    }

    fn summoned(s: &Scenario) -> Vec<(String, String, i32)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    player,
                    instance_id,
                    def_id,
                    row,
                    lane,
                    ..
                } if *player == P1 && *row == Row::Units => {
                    Some((instance_id.clone(), def_id.clone(), *lane))
                }
                _ => None,
            })
            .collect()
    }

    /// The last step's attacks: (attacker, target, forced).
    fn attacks(s: &Scenario) -> Vec<(String, String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id,
                    forced,
                    ..
                } => Some((attacker_id.clone(), target_id.clone(), *forced)),
                _ => None,
            })
            .collect()
    }

    /// The one Tiny Spacemine the last step summoned: its id and lane.
    fn the_spacemine(s: &Scenario) -> (String, i32) {
        the_mine(s, SPACEMINE)
    }

    /// The one `def` the last step summoned: its id and lane.
    fn the_mine(s: &Scenario, def: &str) -> (String, i32) {
        let made = summoned(s);
        let [(mine, def_id, lane)] = made.as_slice() else {
            panic!("one {def} summoned, got {made:?}");
        };
        assert_eq!(def_id, def);
        (mine.clone(), *lane)
    }

    mod base {
        use super::*;

        #[test]
        fn r53_it_summons_a_spacemine_that_attacks_the_declared_enemy_unit_at_once() {
            let mut s = board("spp-006-summon", json!([launcher(false)]), json!([TOUGH, TOUGH]));
            let other = s.unit_at(P2, 1);
            let target = s.unit_at(P2, 2);
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (mine, lane) = the_spacemine(&s);
            assert_eq!(lane, 2, "the leftmost open unit zone");
            assert_eq!(s.unit_at(P1, 2).id, mine);
            assert!(!s.card(mine.as_str()).radiant);
            assert_eq!(attacks(&s), vec![(mine.clone(), target.id.clone(), true)]);
            s.expect_stats(&target, json!({ "health": TOUGH_HEALTH - SPACEMINE_ATTACK }));
            s.expect_stats(&other, json!({ "health": TOUGH_HEALTH }));
        }

        #[test]
        fn r384_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-006-once", json!([launcher(false)]), json!([TOUGH]));
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            s.expect_refused_with(
                |s| s.activate(ID, pick::targets(pick::instance(&target))),
                "already been used",
            );
            assert_eq!(s.count("summoned"), 1);
            s.expect_stats(&target, json!({ "health": TOUGH_HEALTH - SPACEMINE_ATTACK }));
        }

        #[test]
        fn r5682000_a_hero_or_a_friendly_unit_is_refused() {
            let mut s = board("spp-006-wrong", json!([launcher(false), BODY]), json!([TOUGH]));
            let own = s.unit_at(P1, 2);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P1))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&own))));
            assert_eq!(s.count("summoned"), 0);
        }

        #[test]
        fn r5682000_with_no_enemy_unit_it_cannot_activate() {
            let mut s = board("spp-006-no-enemy", json!([launcher(false)]), json!([]));
            assert!(s.activations_of(ID).is_empty());
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            assert_eq!(s.count("summoned"), 0);
        }

        #[test]
        fn r5682000_with_only_a_locked_zone_empty_the_spacemine_lands_there() {
            let mut s = board(
                "spp-006-locked",
                json!([launcher(false), BODY, BODY, BODY]),
                json!([TOUGH]),
            );
            let locked = ZoneSlot {
                player: P1,
                row: Row::Units,
                lane: 5,
            };
            lock_zone(s.state_mut(), locked);
            assert!(!s.activations_of(ID).is_empty());
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (mine, lane) = the_spacemine(&s);
            assert_eq!(lane, 5);
            assert_eq!(s.unit_at(P1, 5).id, mine);
            assert!(is_locked(s.state(), locked), "the Lock outlasts the summon");
        }

        #[test]
        fn r5682000_with_no_open_unit_zone_it_cannot_activate() {
            let mut s = board(
                "spp-006-full",
                json!([launcher(false), BODY, BODY, BODY, BODY]),
                json!([TOUGH]),
            );
            let target = s.unit_at(P2, 1);
            assert!(s.activations_of(ID).is_empty());
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&target))));
            assert_eq!(s.count("summoned"), 0);
            s.expect_stats(&target, json!({ "health": TOUGH_HEALTH }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r53_it_summons_a_radiant_spacemine_that_attacks_at_once() {
            let mut s = board("spp-006-radiant", json!([launcher(true)]), json!([TOUGH]));
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (mine, lane) = the_spacemine(&s);
            assert_eq!(lane, 2);
            assert!(s.card(mine.as_str()).radiant);
            assert_eq!(attacks(&s), vec![(mine.clone(), target.id.clone(), true)]);
            s.expect_stats(
                &target,
                json!({ "health": TOUGH_HEALTH - RADIANT_SPACEMINE_ATTACK }),
            );
        }

        #[test]
        fn r6510004_radiant_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-006-radiant-twice", json!([launcher(true)]), json!([TOUGH]));
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            s.expect_refused_with(
                |s| s.activate(ID, pick::targets(pick::instance(&target))),
                "already been used",
            );
            assert_eq!(s.count("summoned"), 1);
            s.expect_stats(
                &target,
                json!({ "health": TOUGH_HEALTH - RADIANT_SPACEMINE_ATTACK }),
            );
        }

        #[test]
        fn r1751000_r6510004_the_kept_script_summons_radiant_spacemines_twice_a_turn() {
            crate::under_kept(ID, script_before_6510(), || {
                let mut s = board("spp-006-radiant-kept", json!([launcher(true)]), json!([TOUGH]));
                let target = s.unit_at(P2, 1);
                for use_ in 0..RADIANT_USES_BEFORE_6510 {
                    s.activate(ID, pick::targets(pick::instance(&target)));
                    let (mine, lane) = the_mine(&s, OLD_SPACEMINE);
                    assert_eq!(lane, 2 + use_, "use {use_}");
                    assert!(s.card(mine.as_str()).radiant);
                }
                s.expect_refused_with(
                    |s| s.activate(ID, pick::targets(pick::instance(&target))),
                    "used 2 times this turn",
                );
                s.expect_stats(
                    &target,
                    json!({ "health": TOUGH_HEALTH - RADIANT_USES_BEFORE_6510 * OLD_RADIANT_SPACEMINE_ATTACK }),
                );
            });
        }

        #[test]
        fn r5682000_radiant_a_hero_or_a_friendly_unit_is_refused() {
            let mut s = board(
                "spp-006-radiant-wrong",
                json!([launcher(true), BODY]),
                json!([TOUGH]),
            );
            let own = s.unit_at(P1, 2);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&own))));
            assert_eq!(s.count("summoned"), 0);
        }

        #[test]
        fn r5682000_radiant_with_no_open_zone_or_no_enemy_unit_it_cannot_activate() {
            let full = board(
                "spp-006-radiant-full",
                json!([launcher(true), BODY, BODY, BODY, BODY]),
                json!([TOUGH]),
            );
            assert!(full.activations_of(ID).is_empty());
            let mut empty = board("spp-006-radiant-no-enemy", json!([launcher(true)]), json!([]));
            assert!(empty.activations_of(ID).is_empty());
            empty.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            assert_eq!(empty.count("summoned"), 0);
        }
    }

    #[test]
    fn r5682000_a_taunt_binds_no_pick_and_only_the_spacemine_attacks() {
        let taunt = "stand-in (1) 0/30 Taunt";
        let mut s = board(
            "spp-006-r5682000",
            json!([launcher(false), BODY]),
            json!([taunt, TOUGH]),
        );
        let target = s.unit_at(P2, 2);
        s.activate(ID, pick::targets(pick::instance(&target)));
        let (mine, _) = the_spacemine(&s);
        assert_eq!(attacks(&s), vec![(mine, target.id.clone(), true)]);
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let mut s = board(
                "spp-006-r5966000-no-fit",
                json!([launcher(radiant), BODY, BODY, BODY]),
                json!([TOUGH]),
            );
            crate::hold_lasting_giga(&mut s, P1);
            let target = s.unit_at(P2, 1);
            assert!(s.activations_of(ID).is_empty(), "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&target))));
            assert_eq!(s.count("summoned"), 0, "radiant {radiant}");

            let mut s = board(
                "spp-006-r5966000-fit",
                json!([launcher(radiant), BODY, BODY]),
                json!([TOUGH]),
            );
            crate::hold_lasting_giga(&mut s, P1);
            let target = s.unit_at(P2, 1);
            assert!(!s.activations_of(ID).is_empty(), "radiant {radiant}");
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (mine, lane) = the_spacemine(&s);
            assert_eq!(lane, 4, "radiant {radiant}");
            assert_eq!(s.unit_at(P1, 4).id, mine, "radiant {radiant}");
            assert_eq!(s.card(mine.as_str()).giga, Some(true), "radiant {radiant}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        crate::under_kept(ID, crate::history::spacemine_launcher_before_5966(), || {
            for radiant in [false, true] {
                let mut s = board(
                    "spp-006-r5966000-kept",
                    json!([launcher(radiant), BODY, BODY, BODY]),
                    json!([TOUGH]),
                );
                crate::hold_lasting_giga(&mut s, P1);
                assert!(!s.activations_of(ID).is_empty(), "radiant {radiant}");
            }
        });
    }
}
