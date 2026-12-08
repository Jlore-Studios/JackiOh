//! SPEC §8.12 S+ #9 Drone Assembler mk4 (R1420, R3535000).
//! Starship Piece is a catalog keyword; Equip was one through v0.6.7k (R4285001). Equipped onto a Unit
//! it fuses into it, which takes the Activate and is a piece only if it was one (R1852001). Once a turn
//! (R1857003) with no cooldown since #5691 (through it, a use was followed by one of its user's turns it
//! sat out, R3996001). R3537000: the target is a declared enemy Unit, never a hero (R1862000). R3537001: the
//! Interceptor is summoned by R64's zone order and makes one forced attack on that Unit, so it has no
//! summoning sickness, and the Unit obeys Taunt (R5888001, `script_before_5888` kept); offered while it
//! has a zone to enter and an enemy Unit stands. R5347002: the
//! second Activate, the same summon with no cooldown, is its own ability (`assemble-again`) with its own
//! use a turn; `script_kept_5347` keeps the one Activate for the replays before it, `script_v0_6_5b`
//! "Activate 2", twice a turn with no cooldown (R767000). One Activate since #5691 (R5691000).

use jackioh_engine::effects::{forced_attacks, summon};
use jackioh_engine::prelude::*;

use super::c008_drone_assembler_v3::obeying_taunt;

pub const ID: &str = "stinkyscapeplus-009";

const USES: i32 = 1;
/// Through v0.6.5b: 2 uses a turn.
const USES_V0_6_5B: i32 = 2;

/// The first Activate's id, and R5347002's second's.
const ASSEMBLE: &str = "assemble";
const ASSEMBLE_AGAIN: &str = "assemble-again";

/// The Drone Interceptor token (S §8.10 T-drone-interceptor).
const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";

/// R3537000, R3537001: the ability `id`, `uses` a turn, with an extra turn cooldown (R1841000, R3996001)
/// when `cooldown`.
fn activation(id: &str, radiant: bool, uses: i32, cooldown: bool) -> ActivationDecl {
    let drone = if radiant {
        "Summon a Radiant Drone Interceptor to attack an enemy Unit"
    } else {
        "Summon a Drone Interceptor to attack an enemy Unit"
    };
    let label = if cooldown {
        format!("{drone} (extra turn cooldown)")
    } else {
        drone.to_string()
    };
    ActivationDecl {
        id: id.to_string(),
        label,
        uses: ActivationUses::Count(uses),
        cost: cooldown.then(|| ActivationCost {
            extra_turn_cooldown: Some(true),
            ..ActivationCost::default()
        }),
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: Some(condition_hook(move |c| {
            // R430, R5966000: "summon … to attack it" needs the drone's whole fit and an enemy Unit to name.
            summon_lands_for(c.state, c.controller, INTERCEPTOR, radiant)
                && !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(move |ctx| {
            // A declaration with no legal pick is passed (R81): no Unit chosen, no drone.
            if ctx.targets.is_empty() {
                return Vec::new();
            }
            vec![
                summon(json_as(json!({ "defId": INTERCEPTOR, "radiant": radiant }))),
                // R53: only the drone this list summoned, at the chosen Unit.
                forced_attacks(json_as(json!({
                    "attackers": { "side": "self", "defId": INTERCEPTOR, "summonedThisScript": true },
                    "target": { "spec": { "of": "chosen" } },
                }))),
            ]
        }),
    }
}

/// The face's Activates: the first with its cooldown when `cooldown`; with `again`, R5347002's second.
fn assemble(radiant: bool, uses: i32, cooldown: bool, again: bool) -> Script {
    let mut activations = vec![activation(ASSEMBLE, radiant, uses, cooldown)];
    if again {
        activations.push(activation(ASSEMBLE_AGAIN, radiant, USES, false));
    }
    Script {
        activations,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: obeying_taunt(assemble(false, USES, false, false)),
        radiant: obeying_taunt(assemble(true, USES, false, false)),
    }
}

/// R767000: before #5888 the Activate named any enemy Unit, Taunt or not (R5888001).
pub fn script_before_5888() -> CardScripts {
    CardScripts {
        base: assemble(false, USES, false, false),
        radiant: assemble(true, USES, false, false),
    }
}

/// R767000: before #5691.
pub fn script_before_5691() -> CardScripts {
    CardScripts {
        base: assemble(false, USES, true, true),
        radiant: assemble(true, USES, true, true),
    }
}

/// R767000: before issue #5347, the one Activate with its cooldown; `KEPT_SCRIPTS` folds them.
pub fn script_kept_5347() -> CardScripts {
    CardScripts {
        base: assemble(false, USES, true, false),
        radiant: assemble(true, USES, true, false),
    }
}

/// R767000: through v0.6.5b, twice a turn with no cooldown; `KEPT_SCRIPTS` folds them.
pub fn script_v0_6_5b() -> CardScripts {
    CardScripts {
        base: assemble(false, USES_V0_6_5B, false, false),
        radiant: assemble(true, USES_V0_6_5B, false, false),
    }
}

// S+ #9 Drone Assembler mk4 — SPEC §8.12 row 9 (R3537000, R3537001, R3996001; R53, R64, R81, R384, R1086, R1751000, R1841000, R2248000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{hits, next_turn_of, weapon_board};
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const TOUGH: &str = "stand-in (1) 2/30";
    const TAUNT: &str = "stand-in (1) 2/30 Taunt";
    const FIELD_SPELL: &str = "core-006"; // Mana Well

    const DRONE_ATTACK: i32 = 2;
    const RADIANT_DRONE_ATTACK: i32 = 4;
    const DRONE_HEALTH: i32 = 2;

    fn at(target: &str) -> Value {
        json!({ "ability": ASSEMBLE, "targets": pick::id(target) })
    }

    fn again_at(target: &str) -> Value {
        json!({ "ability": ASSEMBLE_AGAIN, "targets": pick::id(target) })
    }

    fn assembler(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s009",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            p2,
        )
    }

    fn summoned(events: &[GameEvent]) -> Vec<(String, i32)> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    instance_id,
                    def_id,
                    lane,
                    ..
                } if def_id == INTERCEPTOR => Some((instance_id.clone(), *lane)),
                _ => None,
            })
            .collect()
    }

    fn offers_of(s: &Scenario, id: &str) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID))
            .iter()
            .filter(|action| action.ability.as_deref() == Some(id))
            .count()
    }

    fn activations(s: &Scenario) -> usize {
        offers_of(s, ASSEMBLE)
    }

    fn drones_on_field(s: &Scenario) -> usize {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|c| c.def_id == INTERCEPTOR)
            .count()
    }

    /// R5888001: with an enemy Taunt Unit up, only a Taunt Unit may be named, on both faces; the kept script
    /// names any.
    #[test]
    fn r5888001_the_drone_obeys_taunt() {
        for radiant in [false, true] {
            let mut s = assembler(radiant, json!({ "field": [TOUGH, TAUNT] }));
            let tough = s.unit_at(P2, 1).id;
            let taunt = s.unit_at(P2, 2).id;
            assert_eq!(activations(&s), 1, "only the Taunt Unit, Radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, at(&tough)));
            s.activate(ID, at(&taunt));
            let struck = hits(s.last_events());
            assert_eq!(struck.first().map(|(id, _)| id.clone()), Some(taunt), "{struck:?}");
        }
        crate::under_kept(ID, script_before_5888(), || {
            let s = assembler(false, json!({ "field": [TOUGH, TAUNT] }));
            assert_eq!(activations(&s), 2, "the kept script names either");
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r3537001_the_drone_lands_in_the_leftmost_open_zone_and_attacks_the_chosen_unit() {
            let mut s = assembler(false, json!({ "field": [TOUGH, TOUGH] }));
            let target = s.unit_at(P2, 2).id;
            let other = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 2);
            s.activate(ID, at(&target));
            let drones = summoned(s.last_events());
            let [(drone, lane)] = drones.as_slice() else {
                panic!("one Drone Interceptor: {drones:?}");
            };
            assert_eq!(*lane, 2);
            assert!(!s.card(drone.as_str()).radiant);
            let struck = hits(s.last_events());
            assert_eq!(struck.first(), Some(&(target.clone(), DRONE_ATTACK)), "{struck:?}");
            assert!(struck.iter().all(|(id, _)| *id != other), "{struck:?}");
            s.expect_stats(target.as_str(), json!({ "health": 30 - DRONE_ATTACK }));
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn r3537000_no_hero_may_be_chosen() {
            let at_hero = json!({ "ability": "assemble", "targets": [{ "pick": "hero", "player": "p2" }] });
            let mut s = assembler(false, json!({ "field": [TOUGH] }));
            assert_eq!(activations(&s), 1);
            s.expect_refused(|s| s.activate(ID, at_hero.clone()));
            s.expect_refused(|s| s.activate(ID, json!({ "ability": "assemble", "targets": [] })));
            assert!(summoned(s.events()).is_empty());
            let mut s = assembler(false, json!({}));
            assert_eq!(activations(&s), 0);
            s.expect_refused(|s| s.activate(ID, at_hero.clone()));
            assert!(summoned(s.events()).is_empty());
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn r3537001_a_full_unit_row_puts_the_drone_in_the_backrow() {
            // The Assembler and four Units fill the row (R2248000: the drone flies).
            let mut s = weapon_board(
                "s009-backrow",
                json!({ "field": [ID, TOUGH, TOUGH, TOUGH, TOUGH] }),
                json!({ "field": [TOUGH] }),
            );
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 1);
            s.activate(ID, at(&target));
            let drones = summoned(s.last_events());
            let [(drone, _)] = drones.as_slice() else {
                panic!("one Drone Interceptor: {drones:?}");
            };
            let backrow: Vec<String> = (1..=UNIT_ZONES)
                .filter_map(|lane| s.backrow(P1, lane).map(|card| card.id))
                .collect();
            assert_eq!(backrow, vec![drone.clone()]);
            assert_eq!(hits(s.last_events()).first(), Some(&(target, DRONE_ATTACK)));
        }

        #[test]
        fn r3537001_with_no_zone_in_either_row_it_is_not_offered_and_summons_nothing() {
            let mut s = weapon_board(
                "s009-full",
                json!({
                    "field": [ID, TOUGH, TOUGH, TOUGH, TOUGH],
                    "backrow": [FIELD_SPELL, FIELD_SPELL, FIELD_SPELL, FIELD_SPELL, FIELD_SPELL],
                }),
                json!({ "field": [TOUGH] }),
            );
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&target)));
            assert!(summoned(s.events()).is_empty());
            s.expect_stats(target.as_str(), json!({ "health": 30 }));
        }

        #[test]
        fn r5691000_once_a_turn_with_no_cooldown_and_no_second_activate() {
            for radiant in [false, true] {
                let mut s = assembler(radiant, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                assert_eq!(activations(&s), 1);
                assert_eq!(offers_of(&s, ASSEMBLE_AGAIN), 0, "radiant {radiant}");
                s.activate(ID, at(&target));
                assert_eq!(activate_actions_for(s.state(), P1, s.card(ID)).len(), 0);
                s.expect_refused_with(|s| s.activate(ID, at(&target)), "already been used");
                s.expect_refused(|s| s.activate(ID, again_at(&target)));
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 1, "radiant {radiant}: back the next turn");
                s.activate(ID, at(&target));
                assert_eq!(drones_on_field(&s), 2, "radiant {radiant}");
            }
        }

        #[test]
        fn r3996001_r767000_the_kept_first_activate_sits_out_the_next_turn_and_is_back_the_turn_after() {
            crate::under_kept(ID, script_before_5691(), || {
                let mut s = assembler(false, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                assert_eq!(activations(&s), 1);
                s.activate(ID, at(&target));
                assert_eq!(activations(&s), 0);
                s.expect_refused_with(|s| s.activate(ID, at(&target)), "already been used");
                assert_eq!(drones_on_field(&s), 1);
                // R1841000: its user's next turn is the one it sits out...
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 0);
                s.expect_refused_with(|s| s.activate(ID, at(&target)), "cooling down");
                // ...and the turn after it is back.
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 1);
                s.activate(ID, at(&target));
                assert_eq!(drones_on_field(&s), 2);
            });
        }

        #[test]
        fn r1086_r1751000_an_equipped_host_takes_the_activate() {
            let mut s = weapon_board(
                "s009-equip",
                json!({ "hand": [ID], "field": ["stand-in (1) 4/4 R12/12"], "mana": 10 }),
                json!({ "field": [TOUGH] }),
            );
            let host = s.unit_at(P1, 1).id;
            let target = s.unit_at(P2, 1).id;
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            s.activate(host.as_str(), at(&target));
            let drones = summoned(s.last_events());
            assert_eq!(drones.len(), 1);
            assert_eq!(hits(s.last_events()).first(), Some(&(target, DRONE_ATTACK)));
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_5b_is_used_twice_a_turn_with_no_cooldown() {
            crate::under_kept(ID, script_v0_6_5b(), || {
                let mut s = assembler(false, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                for _ in 0..USES_V0_6_5B {
                    assert_eq!(activations(&s), 1);
                    s.activate(ID, at(&target));
                }
                assert_eq!(activations(&s), 0);
                s.expect_refused_with(|s| s.activate(ID, at(&target)), "used 2 times");
                assert_eq!(drones_on_field(&s), USES_V0_6_5B as usize);
                // No cooldown: its user's next turn has its uses back.
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 1);
            });
        }
    }

    /// R767000: R5347002's second Activate, before issue #5691, under `script_before_5691`.
    mod again {
        use super::*;

        #[test]
        fn r5347002_r767000_kept_a_second_activate_summons_another_drone_the_same_turn() {
            crate::under_kept(ID, script_before_5691(), || {
                for radiant in [false, true] {
                    let mut s = assembler(radiant, json!({ "field": [TOUGH] }));
                    let target = s.unit_at(P2, 1).id;
                    assert_eq!(offers_of(&s, ASSEMBLE_AGAIN), 1, "radiant {radiant}");
                    s.activate(ID, at(&target));
                    s.activate(ID, again_at(&target));
                    let drones = summoned(s.last_events());
                    let [(drone, _)] = drones.as_slice() else {
                        panic!("one Drone Interceptor: {drones:?}");
                    };
                    assert_eq!(s.card(drone.as_str()).radiant, radiant);
                    let attack = if radiant { RADIANT_DRONE_ATTACK } else { DRONE_ATTACK };
                    assert_eq!(hits(s.last_events()).first(), Some(&(target.clone(), attack)));
                    assert_eq!(drones_on_field(&s), 2, "radiant {radiant}");
                    assert_eq!(activate_actions_for(s.state(), P1, s.card(ID)).len(), 0);
                    s.expect_refused_with(|s| s.activate(ID, again_at(&target)), "already been used");
                }
            });
        }

        #[test]
        fn r5347002_r767000_kept_it_has_no_cooldown_so_the_turn_the_first_sits_out_it_is_used() {
            crate::under_kept(ID, script_before_5691(), || {
                let mut s = assembler(false, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                s.activate(ID, at(&target));
                s.activate(ID, again_at(&target));
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 0, "the first sits out its cooldown");
                assert_eq!(offers_of(&s, ASSEMBLE_AGAIN), 1, "the second has none");
                s.activate(ID, again_at(&target));
                assert_eq!(drones_on_field(&s), 3);
            });
        }

        #[test]
        fn r1086_r5347002_r767000_kept_an_equipped_host_takes_both_activates() {
            crate::under_kept(ID, script_before_5691(), || {
                let mut s = weapon_board(
                    "s009-equip-again",
                    json!({ "hand": [ID], "field": ["stand-in (1) 4/4 R12/12"], "mana": 10 }),
                    json!({ "field": [TOUGH] }),
                );
                let host = s.unit_at(P1, 1).id;
                let target = s.unit_at(P2, 1).id;
                crate::give_equip(&mut s, ID);
                s.play(ID, json!({ "zone": 1, "equip": true }));
                s.activate(host.as_str(), at(&target));
                s.activate(host.as_str(), again_at(&target));
                assert_eq!(summoned(s.events()).len(), 2);
            });
        }

        /// R3537001, issue #5347: both Activates summon the Drone Interceptor, never the Corvette.
        #[test]
        fn r3537001_r767000_kept_both_activates_summon_interceptors_never_corvettes() {
            crate::under_kept(ID, script_before_5691(), || {
                for radiant in [false, true] {
                    let mut s = assembler(radiant, json!({ "field": [TOUGH] }));
                    let target = s.unit_at(P2, 1).id;
                    s.activate(ID, at(&target));
                    s.activate(ID, again_at(&target));
                    let made: Vec<String> = s
                        .events()
                        .iter()
                        .filter_map(|event| match event {
                            GameEvent::Summoned { def_id, .. } => Some(def_id.clone()),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(made, vec![INTERCEPTOR.to_string(); 2], "radiant {radiant}");
                }
            });
        }

        #[test]
        fn r767000_the_script_kept_for_before_issue_5347_has_the_one_activate() {
            crate::under_kept(ID, script_kept_5347(), || {
                let mut s = assembler(false, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                assert_eq!(offers_of(&s, ASSEMBLE_AGAIN), 0);
                s.activate(ID, at(&target));
                assert_eq!(activate_actions_for(s.state(), P1, s.card(ID)).len(), 0);
                s.expect_refused(|s| s.activate(ID, again_at(&target)));
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3537001_the_drone_is_a_radiant_one_with_its_doubled_stats() {
            let mut s = assembler(true, json!({ "field": [TOUGH, TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            let drones = summoned(s.last_events());
            let [(drone, _)] = drones.as_slice() else {
                panic!("one Radiant Drone Interceptor: {drones:?}");
            };
            assert!(s.card(drone.as_str()).radiant);
            assert_eq!(s.stats(drone.as_str()).attack, RADIANT_DRONE_ATTACK);
            assert_eq!(s.stats(drone.as_str()).health, 2 * DRONE_HEALTH);
            assert_eq!(hits(s.last_events()).first(), Some(&(target.clone(), RADIANT_DRONE_ATTACK)));
        }

        #[test]
        fn r3996001_r767000_the_kept_first_activate_cools_down_here_too() {
            crate::under_kept(ID, script_before_5691(), || {
                let mut s = assembler(true, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                s.activate(ID, at(&target));
                assert_eq!(activations(&s), 0);
                next_turn_of(&mut s, P1);
                s.expect_refused_with(|s| s.activate(ID, at(&target)), "cooling down");
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 1);
            });
        }

        #[test]
        fn r3537000_a_hero_is_refused_here_too() {
            let mut s = assembler(true, json!({ "field": [TOUGH] }));
            s.expect_refused(|s| {
                s.activate(
                    ID,
                    json!({ "ability": "assemble", "targets": [{ "pick": "hero", "player": "p2" }] }),
                )
            });
            assert!(summoned(s.events()).is_empty());
        }

        #[test]
        fn its_health_is_doubled() {
            let s = assembler(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (0, 6));
        }
    }

    const R5966000_BODY: &str = "stand-in (1) 1/1";

    /// p1's assembler and `bodies` more Units in lanes 1 to `bodies + 1`, a TOUGH facing them.
    fn crowded(seed: &str, radiant: bool, bodies: usize) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant })];
        field.extend((0..bodies).map(|_| json!(R5966000_BODY)));
        let mut s = weapon_board(seed, json!({ "field": field }), json!({ "field": [TOUGH] }));
        crate::hold_lasting_giga(&mut s, P1);
        s
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let mut s = crowded("s009-r5966000-no-fit", radiant, 3);
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 0, "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, at(&target)));
            assert_eq!(s.count("summoned"), 0, "radiant {radiant}");

            let mut s = crowded("s009-r5966000-fit", radiant, 2);
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 1, "radiant {radiant}");
            s.activate(ID, at(&target));
            let drones = summoned(s.last_events());
            let [(drone, lane)] = drones.as_slice() else {
                panic!("radiant {radiant}: one drone: {drones:?}");
            };
            assert_eq!(*lane, 4, "radiant {radiant}");
            assert_eq!(s.card(drone.as_str()).giga, Some(true), "radiant {radiant}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        crate::under_kept(ID, crate::history::drone_assembler_v4_before_5966(), || {
            for radiant in [false, true] {
                let s = crowded("s009-r5966000-kept", radiant, 3);
                assert_eq!(activations(&s), 1, "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5888_keeps_its_one_zone_gate() {
        crate::under_kept(ID, crate::history::drone_assembler_v4_before_5888(), || {
            for radiant in [false, true] {
                let s = crowded("r5966000-kept-5888", radiant, 3);
                assert_eq!(activations(&s), 1, "radiant {radiant}");
            }
        });
    }
}
