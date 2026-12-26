//! M #36 CN Peptides (SPEC §8.8 row 36, §6.1; R70, R81, R129, R703, R1438; MD-B17, R902, R386, R46).
//! - Play-time pick: a Unit on either side (R81), `required` (R703): no Unit refuses the play; a cast fizzles (R70).
//! - Roll: the target resolves first; none means no draw (R129). Then one `ctx.rng.coin()`, plus X more for Lucky X
//!   (`rng.lucky`, R1438). The comparator keeps the outcome better for the caster: Buffs on its own Unit, the
//!   destroy on an enemy (MD-B17, R902).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-036";

/// Lucky X as `effects/fruit.rs`'s `lucky_of` reads it (R1438), plus its controller's Luck (R987).
fn lucky_of(ctx: &EffectContext<'_>) -> i32 {
    ctx.self_.as_ref().map_or(0, |own| lucky_on(ctx.sink.state, own)) + luck_of(ctx.sink.state, ctx.controller)
}

fn peptides() -> Script {
    Script {
        targets: vec![TargetDecl {
            // R703: no Unit to target means no play. `aim: harm` stays: the destroy is the harmful branch.
            required: Some(true),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))
        }],
        cry: Some(hook(|ctx| {
            let Some(target) = instance_of(&*ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            let (id, friendly) = (target.id.clone(), target.controller == ctx.controller);
            let lucky = lucky_of(ctx);
            let heads = ctx.rng.lucky(
                lucky,
                |rng| rng.coin(),
                move |a, b| {
                    if friendly { a || b } else { a && b }
                },
            );
            // Worst first for whichever side's Unit it is.
            let sides = if friendly { ["Destroyed", "Buffed"] } else { ["Buffed", "Destroyed"] };
            let landed = if heads { "Buffed" } else { "Destroyed" };
            let sides = sides.map(|side| (side.to_string(), side.to_string(), 1.0));
            let told = ChanceRoll::new(landed, lucky, sides.to_vec());
            let target = json!({ "of": "instance", "instanceId": id });
            vec![
                report_chance(told),
                if heads {
                    upgrade(json_as(json!({ "target": target, "times": param(&*ctx, "times") })))
                } else {
                    destroy(json_as(json!({ "target": target })))
                },
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = peptides();
    let radiant = peptides();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const PEPTIDES: &str = "meditative-036";
    const WALL: &str = "core-066"; // The Rock: Indestructible, which tails cannot kill

    fn aiming(seed: &str, radiant_face: bool, side: PlayerId, lane: i32, victim: &str) -> Scenario {
        crate::register_all();
        let (p1_field, p2_field) = if side == P1 {
            (json!([{ "def": victim, "lane": lane }]), json!([]))
        } else {
            (json!([]), json!([{ "def": victim, "lane": lane }]))
        };
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": PEPTIDES, "radiant": radiant_face }, FILLER],
                "field": p1_field,
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": p2_field, "library": filler(4) },
        }))
    }

    /// The coins the match rng would flip for this scenario.
    fn coins(s: &Scenario, radiant_face: bool) -> Vec<bool> {
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        let count = if radiant_face { 2 } else { 1 };
        (0..count).map(|_| rng.coin()).collect()
    }

    fn upgraded(events: &[GameEvent]) -> Vec<Value> {
        events
            .iter()
            .filter(|event| matches!(event, GameEvent::Upgraded { .. }))
            .map(crate::js)
            .collect()
    }

    fn destroyed(events: &[GameEvent]) -> Vec<Value> {
        events
            .iter()
            .filter(|event| matches!(event, GameEvent::Destroyed { .. }))
            .map(crate::js)
            .collect()
    }

    mod m36_cn_peptides {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r902_base_one_coin_heads_buffs_7_times_tails_destroys() {
                let mut saw_heads = false;
                let mut saw_tails = false;
                for n in 0..32 {
                    let seed = format!("peptides-{n}");
                    let mut s = aiming(&seed, false, P1, 1, VANILLA);
                    let victim = s.unit(P1, 1).expect("the victim");
                    let heads = coins(&s, false)[0];
                    s.play(PEPTIDES, pick::targets(pick::id(&victim.id)));
                    if heads {
                        saw_heads = true;
                        // Seven separate Buffs (R386), and the victim stands.
                        assert_eq!(upgraded(s.events()).len(), 7, "{seed}");
                        assert!(destroyed(s.events()).is_empty(), "{seed}");
                        assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(victim.id));
                    } else {
                        saw_tails = true;
                        assert_eq!(destroyed(s.events()).len(), 1, "{seed}");
                        s.expect_in_zone(&victim, "graveyard");
                    }
                }
                assert!(saw_heads && saw_tails, "both outcomes occur over 32 seeds");
            }

            #[test]
            fn r46_an_indestructible_unit_survives_tails() {
                let mut s = None;
                for n in 0..32 {
                    let seed = format!("peptides-wall-{n}");
                    let candidate = aiming(&seed, false, P1, 1, WALL);
                    if !coins(&candidate, false)[0] {
                        s = Some(candidate);
                        break;
                    }
                }
                let mut s = s.expect("a tails seed over 32 tries");
                let wall = s.unit(P1, 1).expect("the wall");
                s.play(PEPTIDES, pick::targets(pick::id(&wall.id)));
                // Tails destroys, and the Indestructible wall ignores the mark (R46).
                assert!(upgraded(s.events()).is_empty());
                assert!(destroyed(s.events()).is_empty());
                let wall_id = wall.id.clone();
                assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(wall_id));
                s.expect_stats(&wall, json!({ "attack": 10, "health": 10 }));
            }

            #[test]
            fn cannot_be_played_with_no_unit() {
                let mut s = scenario(json!({
                    "seed": "peptides-no-unit",
                    "p1": { "hand": [PEPTIDES, FILLER], "library": filler(4) },
                    "p2": idle(),
                }));
                s.expect_refused(|s| s.play(PEPTIDES, json!({})));
            }

            #[test]
            fn times_reads_through_param() {
                let mut heads = None;
                for n in 0..32 {
                    let candidate = aiming(&format!("peptides-param-{n}"), false, P1, 1, VANILLA);
                    if coins(&candidate, false)[0] {
                        heads = Some(candidate);
                        break;
                    }
                }
                let mut s = heads.expect("a heads seed over 32 tries");
                set_param(s.card_mut(PEPTIDES), "times", 3);
                let victim = s.unit(P1, 1).expect("the victim");
                s.play(PEPTIDES, pick::targets(pick::id(&victim.id)));
                assert_eq!(upgraded(s.events()).len(), 3);
            }
        }

        /// R1438: with Lucky 1 the base face flips twice, keeping the better for the caster.
        #[test]
        fn r1438_given_lucky_1_the_base_face_rolls_twice_and_keeps_the_better() {
            let mut pairs = std::collections::BTreeSet::new();
            for n in 0..32 {
                let seed = format!("peptides-given-lucky-{n}");
                let mut s = aiming(&seed, false, P1, 1, VANILLA);
                crate::give_lucky(&mut s, PEPTIDES, 1);
                let victim = s.unit(P1, 1).expect("the victim");
                let pair = coins(&s, true);
                pairs.insert((pair[0], pair[1]));
                s.play(PEPTIDES, pick::targets(pick::id(&victim.id)));
                if pair[0] || pair[1] {
                    assert_eq!(upgraded(s.events()).len(), 7, "{seed}");
                    assert!(destroyed(s.events()).is_empty(), "{seed}");
                } else {
                    assert_eq!(destroyed(s.events()).len(), 1, "{seed}");
                }
            }
            assert_eq!(pairs.len(), 4, "all four coin pairs occur over 32 seeds");
        }

        mod radiant {
            use super::*;

            #[test]
            fn r902_lucky_keeps_the_buffs_on_your_own_unit() {
                let mut pairs = std::collections::BTreeSet::new();
                for n in 0..32 {
                    let seed = format!("peptides-lucky-own-{n}");
                    let mut s = aiming(&seed, true, P1, 1, VANILLA);
                    let victim = s.unit(P1, 1).expect("the victim");
                    let pair = coins(&s, true);
                    pairs.insert((pair[0], pair[1]));
                    let heads = pair[0] || pair[1];
                    s.play(PEPTIDES, pick::targets(pick::id(&victim.id)));
                    if heads {
                        assert_eq!(upgraded(s.events()).len(), 10, "{seed}");
                        assert!(destroyed(s.events()).is_empty(), "{seed}");
                    } else {
                        assert_eq!(destroyed(s.events()).len(), 1, "{seed}");
                    }
                }
                assert_eq!(pairs.len(), 4, "all four coin pairs occur over 32 seeds");
            }

            #[test]
            fn r902_lucky_keeps_the_destroy_on_an_enemy_unit() {
                // Heads only when both coins land heads: the destroy is kept 75% of the time.
                let mut pairs = std::collections::BTreeSet::new();
                for n in 0..32 {
                    let seed = format!("peptides-lucky-foe-{n}");
                    let mut s = aiming(&seed, true, P2, 1, VANILLA);
                    let victim = s.unit(P2, 1).expect("the victim");
                    let pair = coins(&s, true);
                    pairs.insert((pair[0], pair[1]));
                    let heads = pair[0] && pair[1];
                    s.play(PEPTIDES, pick::targets(pick::id(&victim.id)));
                    if heads {
                        assert_eq!(upgraded(s.events()).len(), 10, "{seed}");
                        assert!(destroyed(s.events()).is_empty(), "{seed}");
                    } else {
                        assert_eq!(destroyed(s.events()).len(), 1, "{seed}");
                        s.expect_in_zone(&victim, "graveyard");
                    }
                }
                assert_eq!(pairs.len(), 4, "all four coin pairs occur over 32 seeds");
            }
        }
    }
}
