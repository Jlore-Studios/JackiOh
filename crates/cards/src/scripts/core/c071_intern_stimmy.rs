//! #71 Intern Stimmy (SPEC §8.3, §8).
//! The engine owns WHEN it fires (R62's end-of-turn trap window on BOTH turns; the trigger watches the
//! plain `turnEnded`, which `traps.rs` withholds from immediate dispatch), "never consumed" (Field Trap,
//! §5, §5.1, §3.2; face-up once fired, R33) and WHOSE library ("your" is the trap's controller, R62, R52).
//! R61: the condition is a `when` predicate, since `run` returning `[]` would flip the trap face-up (R33)
//! on every turn end it does not answer. R195: `library_is_larger` is what `when` and `run` read (§9.1).

use jackioh_engine::effects::recruit;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-071";

/// Strictly greater; the sizes come through the read-only `zone_count` (§10.9).
fn library_is_larger(state: &GameState, controller: PlayerId) -> bool {
    let mine = zone_count(state, controller, OffFieldZone::Library);
    let theirs = zone_count(state, opponent_of(controller), OffFieldZone::Library);
    mine > theirs
}

/// R386: the declared `costLimit`, read off the face that is up.
fn intern_stimmy() -> Script {
    let at_end_of_any_turn = TriggerDef::new("intern-stimmy-window", &[GameEventType::TurnEnded], |ctx, _event| {
        if library_is_larger(ctx.state, ctx.controller) {
            // R65: `recruit`'s filter reads an X-cost card as 0 and an embiggen card as its base price.
            let max_cost = param(&*ctx, "costLimit");
            vec![recruit(json_as(json!({ "filter": { "type": "Unit", "costRange": { "max": max_cost } } })))]
        } else {
            vec![]
        }
    })
    .with_when(|ctx, _event| library_is_larger(ctx.state, ctx.controller));

    Script {
        triggers: vec![at_end_of_any_turn],
        // R195: hand and field alike — the condition is the board's, not the play's.
        condition_met: Some(condition_hook(|ctx| library_is_larger(ctx.state, ctx.controller))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = intern_stimmy();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// Library fillers are Spells (core-005, core-035; Recruit never takes them, §6.3) and Units without
// turn triggers; Recruit fires no Cry (R1). Both sides keep a playable card, since §2.5/R82 auto-ends a
// turn with none.
#[cfg(test)]
mod tests {
    use crate::js;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    fn setup(opts: Value) -> Scenario {
        scenario(opts)
    }

    fn trap_firings(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| js(event)["type"] == "trapFired")
            .count()
    }

    #[test]
    fn r386_an_upgrade_recruits_a_2_cost_unit_and_a_radiant_degrade_skips_it() {
        for (radiant, upgrade, recruited) in [(false, true, "core-001"), (true, false, "core-003")] {
            let mut s = setup(json!({
                "seed": "core-071-tuned",
                "p1": {
                    "backrow": [{ "def": "core-071", "radiant": radiant }],
                    "library": ["core-001", "core-003", "core-005"],
                    "hand": ["core-005"],
                },
                "p2": { "library": ["core-005"], "hand": ["core-005"] },
            }));
            let moved = if upgrade {
                crate::upgrade_number(&mut s, "core-071", "costLimit")
            } else {
                crate::degrade_number(&mut s, "core-071", "costLimit")
            };
            assert_eq!(moved, if upgrade { 2 } else { 1 });
            s.end_turn();
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some(recruited.to_string()));
        }
    }

    mod intern_stimmy_base {
        use super::*;

        #[test]
        fn r62_fires_in_the_end_of_turn_trap_window_of_its_controllers_own_turn_and_recruits_a_unit_costing_1_or_less() {
            let mut s = setup(json!({
                "seed": "core-071-own-turn",
                "p1": {
                    "backrow": ["core-071"],
                    "library": ["core-001", "core-003", "core-005"],
                    "hand": ["core-005"],
                },
                "p2": { "library": ["core-005"], "hand": ["core-005"] },
            }));
            let trap = s.backrow(P1, 1);
            let library = s.pile(P1, "library");
            let big_dfender = library[0].clone();
            let righthouse = library[1].clone();
            assert_eq!(trap.map(|card| card.def_id), Some("core-071".to_string()));

            s.end_turn();

            s.expect_events(json!(["turnEnded"]));
            s.expect_events(json!(["trapFired", "summoned"]));
            assert_eq!(trap_firings(&s), 1);
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some("core-003".to_string()));
            s.expect_in_zone(&righthouse, "field");

            // "Costing 1 or less": the 2-cost Unit sitting above it in the library is skipped, not taken.
            s.expect_in_zone(&big_dfender, "library");
        }

        #[test]
        fn r62_fires_on_the_opponents_turn_end_and_r52s_reading_of_your_makes_it_the_traps_controller_who_recruits() {
            let mut s = setup(json!({
                "seed": "core-071-enemy-turn",
                "active": "p2",
                "p1": {
                    "backrow": ["core-071"],
                    "library": ["core-001", "core-003", "core-005"],
                    "hand": ["core-005"],
                },
                "p2": { "library": ["core-005", "core-023"], "hand": ["core-005"] },
            }));

            // p1's library (3) still beats p2's (2).
            s.end_turn();

            assert_eq!(trap_firings(&s), 1);
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some("core-003".to_string()));
            assert!(s.unit(P2, 1).is_none());
        }

        #[test]
        fn fires_again_on_the_next_qualifying_turn_end_because_a_field_trap_is_never_consumed_s5_1_r33() {
            let mut s = setup(json!({
                "seed": "core-071-again",
                "p1": {
                    "backrow": ["core-071"],
                    "library": ["core-001", "core-003", "core-004", "core-005", "core-035"],
                    "hand": ["core-005"],
                },
                "p2": { "library": ["core-005"], "hand": ["core-005"] },
            }));
            let trap = s.backrow(P1, 1).expect("setup: Intern Stimmy is in p1's backrow lane 1");

            s.end_turn();
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some("core-003".to_string()));

            // p1 still leads (4 cards to 0 after p2's draw): it fires again.
            s.end_turn();
            assert_eq!(s.unit(P1, 2).map(|card| card.def_id), Some("core-004".to_string()));

            assert_eq!(trap_firings(&s), 2);
            // Never consumed; R33 makes a fired Field Trap public.
            s.expect_in_zone(&trap, "field");
            assert_eq!(s.backrow(P1, 1).map(|card| card.id), Some(trap.id.clone()));
            assert_eq!(s.backrow(P1, 1).and_then(|card| card.face_up), Some(true));
        }

        #[test]
        fn does_nothing_when_the_library_is_not_strictly_larger_and_the_trap_stays_armed_and_face_down() {
            let mut s = setup(json!({
                "seed": "core-071-equal",
                "p1": { "backrow": ["core-071"], "library": ["core-001", "core-003"], "hand": ["core-005"] },
                "p2": { "library": ["core-005", "core-023"], "hand": ["core-005"] },
            }));
            let trap = s.backrow(P1, 1).expect("setup: Intern Stimmy is in p1's backrow lane 1");
            let righthouse = s.pile(P1, "library")[1].clone();

            s.end_turn();

            assert_eq!(trap_firings(&s), 0);
            assert!(s.unit(P1, 1).is_none());
            s.expect_in_zone(&righthouse, "library");
            // Unanswered: still armed and hidden (R33's contrapositive).
            s.expect_in_zone(&trap, "field");
            assert_ne!(s.backrow(P1, 1).and_then(|card| card.face_up), Some(true));
        }

        #[test]
        fn does_nothing_when_the_library_is_smaller() {
            let mut s = setup(json!({
                "seed": "core-071-behind",
                "p1": { "backrow": ["core-071"], "library": ["core-003"], "hand": ["core-005"] },
                "p2": { "library": ["core-005", "core-023", "core-035"], "hand": ["core-005"] },
            }));

            s.end_turn();

            assert_eq!(trap_firings(&s), 0);
            assert!(s.unit(P1, 1).is_none());
        }
    }

    mod intern_stimmy_radiant {
        use super::*;

        #[test]
        fn radiant_raises_the_ceiling_to_2_or_less_so_the_2_cost_unit_above_it_in_the_library_is_taken() {
            let mut s = setup(json!({
                "seed": "core-071-radiant",
                "p1": {
                    "backrow": [{ "def": "core-071", "radiant": true }],
                    "library": ["core-001", "core-003", "core-005"],
                    "hand": ["core-005"],
                },
                "p2": { "library": ["core-005"], "hand": ["core-005"] },
            }));
            let righthouse = s.pile(P1, "library")[1].clone();

            s.end_turn();

            assert_eq!(trap_firings(&s), 1);
            // Base takes core-003 out of this very library (see the first test); radiant reaches core-001.
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some("core-001".to_string()));
            s.expect_in_zone(&righthouse, "library");
        }

        #[test]
        fn radiant_keeps_the_condition_the_trap_window_and_the_never_consumed_of_the_base_face() {
            let mut s = setup(json!({
                "seed": "core-071-radiant-equal",
                "active": "p2",
                "p1": {
                    "backrow": [{ "def": "core-071", "radiant": true }],
                    "library": ["core-001", "core-003"],
                    "hand": ["core-005"],
                },
                "p2": { "library": ["core-005", "core-023"], "hand": ["core-005"] },
            }));
            let trap = s.backrow(P1, 1).expect("setup: Intern Stimmy is in p1's backrow lane 1");

            s.end_turn();
            assert_eq!(trap_firings(&s), 0);
            assert!(s.unit(P1, 1).is_none());
            s.expect_in_zone(&trap, "field");
        }
    }
}
