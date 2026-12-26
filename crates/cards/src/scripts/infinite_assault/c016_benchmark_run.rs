//! SPEC §8.13 IA #16 Benchmark Run (R4577000).
//! TG #34's `setStats` on a friendly target, read off the enemy Units as it resolves: the highest Attack
//! and, apart, the highest current Health (R4577007). No enemy Unit: no stat changes, though Radiant still
//! gives Rush; Immutable refuses the set (R23).

use jackioh_engine::effects::grant_keyword;
use jackioh_engine::prelude::*;

use crate::live_counts::{highest, in_hand};

pub const ID: &str = "infiniteassault-016";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Help),
        ..TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))
    }]
}

fn benchmark(ctx: &EffectContext<'_>) -> Option<(i32, i32)> {
    let views: Vec<UnitView> = active_units_of(ctx.state, opponent_of(ctx.controller))
        .into_iter()
        .map(|unit| unit_view(ctx.state, unit))
        .collect();
    let attack = views.iter().map(|view| view.attack).max()?;
    let health = views.iter().map(|view| view.health).max()?;
    Some((attack, health))
}

fn benchmark_run(rush: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let mut effects = Vec::new();
            if let Some((attack, health)) = benchmark(ctx) {
                effects.push(set_stats(json_as(
                    json!({ "target": { "of": "chosen" }, "attack": attack, "health": health }),
                )));
            }
            if rush {
                effects.push(grant_keyword(json_as(
                    json!({ "target": { "of": "chosen" }, "keyword": { "kind": "Rush" } }),
                )));
            }
            effects
        })),
        preview: Some(in_hand(|ctx| highest(ctx, &[ctx.controller.opponent()], false))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: benchmark_run(false),
        radiant: benchmark_run(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const MINE: &str = "stand-in (1) 1/1";

    fn benchmarked(radiant: bool, enemies: Value) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant)], "field": [MINE] },
            "p2": { "field": enemies },
        }));
        let mine = s.unit_at(P1, 1);
        s.play(ID, pick::targets(pick::instance(&mine)));
        (s, mine)
    }

    fn rushes(s: &Scenario, unit: &CardInstance) -> bool {
        has_keyword(&s.stats(unit).keywords, KeywordKind::Rush)
    }

    mod base {
        use super::*;

        #[test]
        fn takes_the_highest_attack_and_apart_the_highest_health() {
            let (mut s, mine) = benchmarked(false, json!(["stand-in (1) 5/2", "stand-in (1) 2/7"]));
            s.expect_stats(&mine, json!({ "attack": 5, "health": 7 }));
            assert!(!rushes(&s, &mine));
        }

        #[test]
        fn r4577007_the_health_read_is_current_health() {
            let (mut s, mine) = benchmarked(false, json!([{ "def": "stand-in (1) 3/8", "damage": 5 }]));
            s.expect_stats(&mine, json!({ "attack": 3, "health": 3 }));
        }

        #[test]
        fn r23_an_immutable_unit_refuses_the_set() {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, false)], "field": ["stand-in (1) 1/1 Immutable"] },
                "p2": { "field": ["stand-in (1) 5/7"] },
            }));
            let mine = s.unit_at(P1, 1);
            s.play(ID, pick::targets(pick::instance(&mine)));
            s.expect_stats(&mine, json!({ "attack": 1, "health": 1 }));
        }

        #[test]
        fn r4577007_with_no_enemy_unit_no_stat_changes() {
            let (mut s, mine) = benchmarked(false, json!([]));
            s.expect_stats(&mine, json!({ "attack": 1, "health": 1 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn takes_the_highest_stats_and_gives_rush() {
            let (mut s, mine) = benchmarked(true, json!(["stand-in (1) 5/2", "stand-in (1) 2/7"]));
            s.expect_stats(&mine, json!({ "attack": 5, "health": 7 }));
            assert!(rushes(&s, &mine));
        }

        #[test]
        fn r4577007_with_no_enemy_unit_it_still_gives_rush() {
            let (mut s, mine) = benchmarked(true, json!([]));
            s.expect_stats(&mine, json!({ "attack": 1, "health": 1 }));
            assert!(rushes(&s, &mine));
        }
    }
}
