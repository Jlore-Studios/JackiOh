//! SPEC §8.13 IA #71 Thermal Throttler (R4577000).
//! Core #6's shape with a count: at its controller's start of turn (§2.2, §6.2, R68) `mana` per `health`
//! its hero is missing from its starting health (R290, a handicap's `heroHealth`, R4587004; a Duos seat's
//! own HP at setup, R4831000), floored at 0. The gain is this turn's mana (`gain_mana`, §2.3).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-071";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            // R4587004: the starting health, not R72's fixed 30.
            let missing =
                (starting_health_of(ctx.state, ctx.controller) - hero_of(ctx.state, ctx.controller).health)
                    .max(0);
            let ticks = missing / param(&*ctx, "health");
            if ticks <= 0 {
                return vec![];
            }
            vec![gain_mana(json_as(json!({ "amount": param(&*ctx, "mana") * ticks })))]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's 5 is its declared `health`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::config::DUOS_POOL_HEALTH;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn turn_starts(radiant: bool, health: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }],
                "health": health,
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        s.start_turn();
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r4587004_one_mana_for_each_10_missing() {
            // 21 missing: two ticks of 1.
            let mut s = turn_starts(false, 9);
            s.expect_mana(P1, 6);
        }

        #[test]
        fn r4587004_above_the_start_it_gives_nothing() {
            let mut s = turn_starts(false, 35);
            s.expect_mana(P1, 4);
        }

        #[test]
        fn r4587004_a_handicap_hero_counts_from_its_starting_health() {
            let mut s = scenario(json!({
                "p1": { "field": [ID], "health": 30, "library": crate::filler(2) },
                "p2": { "library": crate::filler(2) },
            }));
            s.state_mut().players[P1].handicap = Some(Handicap {
                hero_health: Some(40),
                ..HUMAN_HANDICAP
            });
            s.start_turn();
            // 10 missing from the handicap's 40: one tick of 1.
            s.expect_health(P1, 30);
            s.expect_mana(P1, 5);
        }

        #[test]
        fn r4831000_a_duos_hero_counts_from_the_own_hp_it_started_on() {
            let mut s = scenario(json!({
                "p1": { "field": [ID], "health": 9, "library": crate::filler(2) },
                "p2": { "library": crate::filler(2) },
            }));
            s.state_mut().players[P1].duos = Some(DuosLife {
                pool: DUOS_POOL_HEALTH,
                pool_cap: DUOS_POOL_HEALTH,
                spent: false,
                own_start: None,
            });
            s.start_turn();
            // 11 missing from its own 20, not 21 from 30: one tick of 1.
            s.expect_health(P1, 9);
            s.expect_mana(P1, 5);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4587004_one_mana_for_each_5_missing() {
            // 11 missing: two ticks of 1.
            let mut s = turn_starts(true, 19);
            s.expect_mana(P1, 6);
        }
    }
}
