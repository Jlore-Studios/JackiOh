//! SPEC §8.12 S+ #43 Segment (R3550005; R121, R1420).
//! The E6 counter (R3550005): a declared Ranged attack is cancelled before §4.2 step 4's trap window
//! and an `activate` does nothing, its use and costs staying spent; one budget a turn shared by both,
//! and a forced attack is never countered (R121). Base counters the first, Radiant every one.

use jackioh_engine::prelude::*;

use crate::live_counts::{of_goal, on_field};

pub const ID: &str = "stinkyscapeplus-043";

const COUNTERED_PER_TURN: i32 = 1;

fn segment(radiant: bool) -> Script {
    Script {
        static_flags: Some(if radiant {
            StaticFlags {
                counters_ranged_all: Some(true),
                ..StaticFlags::default()
            }
        } else {
            StaticFlags {
                counters_ranged: Some(COUNTERED_PER_TURN),
                ..StaticFlags::default()
            }
        }),
        preview: (!radiant).then(|| {
            on_field(|ctx| {
                let spent = countered_this_turn(ctx.state, ctx.self_);
                [of_goal("per turn", spent as i32, param_or(ctx, "perTurn", COUNTERED_PER_TURN))]
            })
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: segment(false),
        radiant: segment(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const STRATOS: &str = "stinkyscape-068";
    const ZAPPER: &str = "stinkyscapeplus-143";

    fn segmented(radiant: bool, seed: &str, p1_field: Value, p2_field: Value) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [card_spec(ID, radiant)],
                "field": p1_field,
                "library": filler(6),
            }),
            json!({
                "field": p2_field,
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn trap_fired_then_cancelled(s: &Scenario) -> bool {
        let mut kinds = s.last_events().iter().filter_map(|event| match event {
            GameEvent::TrapFired { .. } => Some(0),
            GameEvent::AttackCancelled { .. } => Some(1),
            _ => None,
        });
        matches!((kinds.next(), kinds.next()), (Some(0), Some(1)))
    }

    fn activate_zapper(s: &mut Scenario, zapper: &str, body: &str) {
        s.activate(zapper, json!({ "ability": "burn", "targets": pick::id(body) }));
    }

    mod base {
        use super::*;

        #[test]
        fn r3550005_base_counters_the_first_enemy_ranged_attack_a_turn_only() {
            let mut s = segmented(false, "s43-ranged", json!([STRATOS]), json!([STRATOS, STRATOS]));
            // p2's Ranged attacks at p1's hero are the enemy's to the Segment.
            s.end_turn();
            let first = s.unit(P2, 1).expect("a stratos there").id;
            let second = s.unit(P2, 2).expect("a stratos there").id;
            s.attack(first.as_str(), "hero");
            assert!(trap_fired_then_cancelled(&s), "trapFired, then attackCancelled");
            s.expect_health(P1, HERO_HEALTH);
            // The budget spent, the second attack lands.
            s.attack(second.as_str(), "hero");
            s.expect_health(P1, HERO_HEALTH - 3);
        }

        #[test]
        fn r3550005_it_counters_an_enemy_activate() {
            const BODY: &str = "stand-in (1) 4/4 R12/12";
            let mut s = segmented(false, "s43-activate", json!([BODY]), json!([ZAPPER]));
            s.end_turn();
            let zapper = s.unit(P2, 1).expect("a zapper there").id;
            let body = s.unit(P1, 1).expect("a body there").id;
            activate_zapper(&mut s, zapper.as_str(), body.as_str());
            // The Activate did nothing: the body never Burns.
            assert_eq!(jackioh_engine::query::burn_on(s.card(body.as_str())), 0);
            assert!(
                s.last_events().iter().any(|event| matches!(event, GameEvent::TrapFired { .. })),
                "the counter announces itself"
            );
        }

        #[test]
        fn r3550005_never_its_controllers_own() {
            let mut s = segmented(false, "s43-own", json!([STRATOS, STRATOS]), json!([]));
            let first = s.unit(P1, 1).expect("a stratos there").id;
            s.attack(first.as_str(), "hero");
            assert!(
                !s.last_events().iter().any(|event| matches!(event, GameEvent::TrapFired { .. })),
                "its controller's own Ranged attack is never countered"
            );
            s.expect_health(P2, HERO_HEALTH - 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3550005_radiant_counters_every_one() {
            let mut s = segmented(true, "s43-all", json!([]), json!([STRATOS, STRATOS]));
            s.end_turn();
            for lane in 1..=2 {
                let stratos = s.unit(P2, lane).expect("a stratos there").id;
                s.attack(stratos.as_str(), "hero");
                assert!(trap_fired_then_cancelled(&s), "attack {lane} countered");
            }
            s.expect_health(P1, HERO_HEALTH);
        }

        #[test]
        fn r3550005_radiant_never_its_controllers_own() {
            crate::register_all();
            let mut s = segmented(true, "s43-own-radiant", json!([STRATOS, STRATOS]), json!([]));
            for lane in 1..=2 {
                let stratos = s.unit(P1, lane).expect("a stratos there").id;
                s.attack(stratos.as_str(), "hero");
                assert!(
                    !s.last_events().iter().any(|event| matches!(event, GameEvent::TrapFired { .. })),
                    "its controller's own Ranged attack {lane} is never countered"
                );
            }
            s.expect_health(P2, HERO_HEALTH - 6);
        }
    }
}
