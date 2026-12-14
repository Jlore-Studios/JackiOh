//! SPEC §8.12 S+ #8 Drone Assembler mk3 (R1420, R3535000, R1086, R1751000, R1852000, R384, R1857003, R81,
//! R688, R2248000, R53, R5966000, R430). Starship Piece is a catalog keyword; Equip was one through v0.6.7k
//! (R4285001). Equipped onto a Unit it fuses into it, which takes the Activate and is a piece only if it was
//! one (R1852001). R3537000: the target is a declared enemy Unit, never a hero (R1862000). R3537001: the
//! Interceptor is summoned by R64's zone order and makes one forced attack on that Unit, so it has no
//! summoning sickness; the Activate is offered while it has a zone to enter and an enemy Unit stands. Its
//! extra turn cooldown: R3996001, R5691000. R5888001: the Unit obeys Taunt (`obeying_taunt`, which mk4 and
//! mk5 share), and an Evasive Taunt binds nobody (R3551003, R3543002); `script_before_5888` keeps the
//! Activate that named any enemy Unit (R767000).

use jackioh_engine::effects::{forced_attacks, summon};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-008";

/// R1857003: 1 use a turn.
const USES: i32 = 1;

/// The Drone Interceptor token (S §8.10 T-drone-interceptor).
const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";

/// The Activate, with an extra turn cooldown (R1841000, R3996001) when `cooldown`.
pub(crate) fn assemble(radiant: bool, cooldown: bool) -> Script {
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
    let activation = ActivationDecl {
        id: "assemble".to_string(),
        label,
        uses: ActivationUses::Count(USES),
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
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

/// R5888001: the name of the check every Drone Assembler's target obeys.
const OBEYS_TAUNT: &str = "obeysTaunt";

/// R5888001: `script` with each Activate's declared enemy Unit one the drone may attack under Taunt
/// (`combat::obeys_taunt_wall`): one of the enemy's Taunt Units while any stands, one no attack may name
/// (Evasive, Can't be attacked) aside (R3551003, R3543002).
pub(crate) fn obeying_taunt(mut script: Script) -> Script {
    for activation in &mut script.activations {
        for target in &mut activation.targets {
            if let Some(filter) = target.filter.as_mut() {
                filter.check = Some(OBEYS_TAUNT.to_string());
            }
        }
    }
    script.target_checks.insert(
        OBEYS_TAUNT,
        target_check(|args| {
            args.candidate
                .is_some_and(|unit| obeys_taunt_wall(args.state, opponent_of(args.player), unit))
        }),
    );
    script
}

pub fn script() -> CardScripts {
    CardScripts {
        base: obeying_taunt(assemble(false, true)),
        radiant: obeying_taunt(assemble(true, true)),
    }
}

/// R767000: before #5888 the Activate named any enemy Unit, Taunt or not.
pub fn script_before_5888() -> CardScripts {
    CardScripts {
        base: assemble(false, true),
        radiant: assemble(true, true),
    }
}

// S+ #8 Drone Assembler mk3 — SPEC §8.12 row 8 (R3537000, R3537001; R53, R64, R81, R384, R1086, R1751000, R2248000).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;
    use super::INTERCEPTOR;


    const TOUGH: &str = "stand-in (1) 2/30";
    const TAUNT: &str = "stand-in (1) 2/30 Taunt";
    const EVASIVE_TAUNT: &str = "stand-in (1) 2/30 Taunt, Evasive";
    const FIELD_SPELL: &str = "core-006"; // Mana Well

    const DRONE_ATTACK: i32 = 2;
    const RADIANT_DRONE_ATTACK: i32 = 4;
    const DRONE_HEALTH: i32 = 2;

    fn at(target: &str) -> Value {
        json!({ "ability": "assemble", "targets": pick::id(target) })
    }

    fn assembler(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s008",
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

    fn activations(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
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

    /// R5888001, R3551003: an Evasive Taunt binds nobody, so beside it a plain Unit may be named, on both faces.
    #[test]
    fn r5888001_r3551003_an_evasive_taunt_beside_a_plain_unit_walls_nothing() {
        for radiant in [false, true] {
            let mut s = assembler(radiant, json!({ "field": [TOUGH, EVASIVE_TAUNT] }));
            let tough = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 2, "either Unit, Radiant {radiant}");
            s.activate(ID, at(&tough));
            let struck = hits(s.last_events());
            assert_eq!(struck.first().map(|(id, _)| id.clone()), Some(tough), "{struck:?}");
        }
    }

    /// R5888001, R3551003: with only an Evasive Taunt the wall is empty, so any enemy Unit may be named.
    #[test]
    fn r5888001_r3551003_with_only_an_evasive_taunt_any_enemy_unit_may_be_named() {
        for radiant in [false, true] {
            let s = assembler(radiant, json!({ "field": [TOUGH, EVASIVE_TAUNT, TOUGH] }));
            assert_eq!(activations(&s), 3, "every enemy Unit, Radiant {radiant}");
        }
    }

    /// R5888001, R3551003: the Evasive Taunt drops out of the wall, but a plain Taunt beside it still walls.
    #[test]
    fn r5888001_r3551003_a_plain_taunt_still_walls_beside_an_evasive_one() {
        for radiant in [false, true] {
            let mut s = assembler(radiant, json!({ "field": [TOUGH, EVASIVE_TAUNT, TAUNT] }));
            let tough = s.unit_at(P2, 1).id;
            let evasive = s.unit_at(P2, 2).id;
            let taunt = s.unit_at(P2, 3).id;
            assert_eq!(activations(&s), 1, "only the plain Taunt, Radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, at(&tough)));
            s.expect_refused(|s| s.activate(ID, at(&evasive)));
            s.activate(ID, at(&taunt));
            let struck = hits(s.last_events());
            assert_eq!(struck.first().map(|(id, _)| id.clone()), Some(taunt), "{struck:?}");
        }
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
                "s008-backrow",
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
                "s008-full",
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

        fn drones_on_field(s: &Scenario) -> usize {
            (1..=UNIT_ZONES).filter_map(|lane| s.unit(P1, lane)).filter(|c| c.def_id == INTERCEPTOR).count()
        }

        #[test]
        fn r5691000_once_a_turn_then_it_sits_out_the_next_and_is_back_the_turn_after() {
            for radiant in [false, true] {
                let mut s = assembler(radiant, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                assert_eq!(activations(&s), 1);
                s.activate(ID, at(&target));
                assert_eq!(activations(&s), 0);
                s.expect_refused_with(|s| s.activate(ID, at(&target)), "already been used");
                assert_eq!(drones_on_field(&s), 1);
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 0, "radiant {radiant}: it sits out its cooldown");
                s.expect_refused_with(|s| s.activate(ID, at(&target)), "cooling down");
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 1, "radiant {radiant}: back the turn after");
                s.activate(ID, at(&target));
                assert_eq!(drones_on_field(&s), 2);
            }
        }

        #[test]
        fn r384_r767000_the_kept_activate_is_spent_a_turn_and_comes_back_the_next() {
            crate::under_kept(ID, crate::history::drone_assembler_v3_before_5691(), || {
                let mut s = assembler(false, json!({ "field": [TOUGH] }));
                let target = s.unit_at(P2, 1).id;
                for _ in 0..USES {
                    assert_eq!(activations(&s), 1);
                    s.activate(ID, at(&target));
                }
                assert_eq!(activations(&s), 0);
                s.expect_refused(|s| s.activate(ID, at(&target)));
                assert_eq!(drones_on_field(&s), USES as usize);
                next_turn_of(&mut s, P1);
                assert_eq!(activations(&s), 1);
            });
        }

        #[test]
        fn r1086_r1751000_an_equipped_host_takes_the_activate() {
            let mut s = weapon_board(
                "s008-equip",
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
    }

    /// R3537001, issue #5347: the Activate summons the Drone Interceptor, never the Corvette.
    #[test]
    fn r3537001_it_summons_an_interceptor_never_a_corvette() {
        for radiant in [false, true] {
            let mut s = assembler(radiant, json!({ "field": [TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            let made: Vec<String> = collect_events!(s.events(), GameEvent::Summoned { def_id, .. } => def_id.clone());
            assert_eq!(made, vec![INTERCEPTOR.to_string()], "radiant {radiant}");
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
            assert_eq!((view.attack, view.health), (0, 4));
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
            let mut s = crowded("s008-r5966000-no-fit", radiant, 3);
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 0, "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, at(&target)));
            assert_eq!(s.count("summoned"), 0, "radiant {radiant}");

            let mut s = crowded("s008-r5966000-fit", radiant, 2);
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
        crate::under_kept(ID, crate::history::drone_assembler_v3_before_5966(), || {
            for radiant in [false, true] {
                let s = crowded("s008-r5966000-kept", radiant, 3);
                assert_eq!(activations(&s), 1, "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5888_keeps_its_one_zone_gate() {
        crate::under_kept(ID, crate::history::drone_assembler_v3_before_5888(), || {
            for radiant in [false, true] {
                let s = crowded("r5966000-kept-5888", radiant, 3);
                assert_eq!(activations(&s), 1, "radiant {radiant}");
            }
        });
    }
}
