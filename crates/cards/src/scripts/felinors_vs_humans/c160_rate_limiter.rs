//! SPEC §8.14 FvH #160 Plagiarized: Rate Limiter, a frozen copy of IA #152 (R2195003, R4577000, FV4; §8.13,
//! R5235001).
//! A copy, not a re-export, so later IA patches do not move it.
//! A static flag capping the Units the opponent attacks with this turn (R4591002): a Unit already counted
//! may attack again (Windfury), Units that attacked then left still count, the lowest of several limits
//! holds. The engine's limit serves both copies, so a forced attacker counts but is never refused (R7167001).
//! Since issue #8566 the limits are two (Radiant one), from three (two), and it is 1/5 (Radiant 2/10);
//! `script_before_balance_vg_ii` keeps the old limits (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-160";

/// Base face's limit.
const BASE_LIMIT: i32 = 2;
/// Radiant face's limit.
const RADIANT_LIMIT: i32 = 1;
/// Through issue #8566, the base face's limit.
const BASE_LIMIT_BEFORE_BALANCE_VG_II: i32 = 3;
/// Through issue #8566, the Radiant face's limit.
const RADIANT_LIMIT_BEFORE_BALANCE_VG_II: i32 = 2;

fn limiter(limit: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            opponent_attack_limit: Some(limit),
            ..Default::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: limiter(BASE_LIMIT),
        radiant: limiter(RADIANT_LIMIT),
    }
}

/// R767000: through issue #8566, three Units (Radiant two).
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: limiter(BASE_LIMIT_BEFORE_BALANCE_VG_II),
        radiant: limiter(RADIANT_LIMIT_BEFORE_BALANCE_VG_II),
    }
}

// IA #152's tests (R4591002), on this card.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const LIMITER: &str = "felinorsvshumans-160";
    const WEAK: &str = "stand-in (1) 1/1";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1 holds the limiter; p2 holds four 1-attack Units (the limiter survives their attacks).
    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "rate-limiter",
            "active": "p2",
            "p1": {
                "field": [card_spec(LIMITER, radiant)],
                "hand": [FILLER],
                "library": filler(6),
            },
            "p2": {
                "field": [WEAK, WEAK, WEAK, WEAK],
                "hand": [FILLER],
                "library": filler(6),
            },
        }))
    }

    fn attacks(s: &Scenario, player: PlayerId) -> Vec<ActionBody> {
        legal_actions(s.state(), player)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Attack { .. }))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4591002_a_third_unit_cannot_attack() {
            let mut s = board(false);
            assert_eq!(attacks(&s, P2).len(), 4);
            for lane in 1..=2 {
                let attacker = s.unit_at(P2, lane);
                let target = s.unit_at(P1, 1);
                s.attack(&attacker, &target);
            }
            assert_eq!(attacks(&s, P2).len(), 0, "the third unit is refused");
            let third = s.unit_at(P2, 3);
            let target = s.unit_at(P1, 1);
            s.expect_refused(|s| s.attack(&third, &target));
        }

        #[test]
        fn r767000_kept_before_balance_vg_ii_a_fourth_unit_cannot_attack() {
            crate::under_kept(LIMITER, super::super::script_before_balance_vg_ii(), || {
                let mut s = board(false);
                for lane in 1..=3 {
                    let attacker = s.unit_at(P2, lane);
                    let target = s.unit_at(P1, 1);
                    s.attack(&attacker, &target);
                }
                assert_eq!(attacks(&s, P2).len(), 0, "the fourth unit is refused");
            });
        }

        #[test]
        fn r4591002_a_unit_that_attacked_and_died_still_counts() {
            let mut s = scenario(json!({
                "seed": "rate-limiter-dies",
                "active": "p2",
                "p1": {
                    "field": [LIMITER],
                    "hand": [FILLER],
                    "library": filler(6),
                },
                "p2": {
                    "field": [WEAK, WEAK, WEAK, WEAK],
                    "hand": [FILLER],
                    "library": filler(6),
                },
            }));
            // Two attacks into the limiter's strike-back; each 1/1 dies.
            for lane in 1..=2 {
                let attacker = s.unit_at(P2, lane);
                s.attack(&attacker, s.unit_at(P1, 1));
            }
            assert!(s.unit(P2, 2).is_none(), "the second attacker died");
            assert_eq!(attacks(&s, P2).len(), 0, "the dead attacker still counts");
            let third = s.unit_at(P2, 3);
            let target = s.unit_at(P1, 1);
            s.expect_refused(|s| s.attack(&third, &target));
        }

        #[test]
        fn r4591002_a_windfury_unit_may_attack_twice() {
            let mut s = scenario(json!({
                "seed": "rate-limiter-windfury",
                "active": "p2",
                "p1": {
                    "field": [LIMITER],
                    "hand": [FILLER],
                    "library": filler(6),
                },
                "p2": {
                    "field": ["stand-in (1) 1/7 Windfury", WEAK, WEAK, WEAK],
                    "hand": [FILLER],
                    "library": filler(6),
                },
            }));
            // The Windfury unit survives the limiter's strike-back twice (7 - 1 - 1).
            let windy = s.unit_at(P2, 1);
            let target = s.unit_at(P1, 1);
            s.attack(&windy, &target);
            s.attack(&windy, &target);
            // R4591002: the limit counts Units, so the Windfury unit's second attack spends nothing
            // and one more Unit may still attack.
            let second = s.unit_at(P2, 2);
            s.attack(&second, &target);
            assert_eq!(attacks(&s, P2).len(), 0, "two Units fill the count");
            let third = s.unit_at(P2, 3);
            s.expect_refused(|s| s.attack(&third, &target));
        }
    }

    mod radiant {
        use super::*;

        const MUTATE: &str = "classic-078";
        /// C #78's counter-removing Activate, beside the placing one #8566 gave it.
        const MUTATE_ABILITY: &str = crate::scripts::classic::c078_mutate_spell::REMOVE_ABILITY;

        /// p2's turn: lane 1 carries the Plague Counter C #78 Mutate Spell's Activate takes, forcing it to
        /// attack a random enemy, the hero or the limiter.
        fn mutate_board(seed: &str) -> Scenario {
            scenario(json!({
                "seed": seed,
                "active": "p2",
                "p1": {
                    "field": [card_spec(LIMITER, true)],
                    "hand": [FILLER],
                    "library": filler(6),
                },
                "p2": {
                    "field": [{ "def": WEAK, "counters": { "plague": 1 } }, WEAK, WEAK],
                    "backrow": [MUTATE],
                    "hand": [FILLER],
                    "library": filler(6),
                },
            }))
        }

        fn forced_attackers(events: &[GameEvent]) -> Vec<String> {
            events
                .iter()
                .filter_map(|event| match event {
                    GameEvent::AttackDeclared {
                        attacker_id,
                        forced: true,
                        ..
                    } => Some(attacker_id.clone()),
                    _ => None,
                })
                .collect()
        }

        #[test]
        fn r7167001_r4591002_a_forced_attacker_counts_toward_the_limit_and_is_never_refused() {
            // Forced first: it counts, so it alone fills the limit of one.
            let mut s = mutate_board("rate-limiter-forced-first");
            let forced = s.unit_at(P2, 1);
            s.activate(MUTATE, json!({ "ability": MUTATE_ABILITY, "targets": pick::instance(&forced) }));
            assert_eq!(forced_attackers(s.last_events()), vec![forced.id.clone()]);
            let target = s.unit_at(P1, 1);
            assert_eq!(attacks(&s, P2).len(), 0, "the forced attacker fills the count");
            let second = s.unit_at(P2, 2);
            s.expect_refused_with(
                |s| s.attack(&second, &target),
                jackioh_engine::effects::firewall::ATTACK_LIMIT_REFUSAL,
            );

            // Forced last: the limit already filled refuses nothing forced.
            let mut s = mutate_board("rate-limiter-forced-last");
            let target = s.unit_at(P1, 1);
            let attacker = s.unit_at(P2, 2);
            s.attack(&attacker, &target);
            let forced = s.unit_at(P2, 1);
            s.expect_refused_with(
                |s| s.attack(&forced, &target),
                jackioh_engine::effects::firewall::ATTACK_LIMIT_REFUSAL,
            );
            s.activate(MUTATE, json!({ "ability": MUTATE_ABILITY, "targets": pick::instance(&forced) }));
            assert_eq!(forced_attackers(s.last_events()), vec![forced.id.clone()]);
        }

        #[test]
        fn r4591002_one_unit() {
            let mut s = board(true);
            let attacker = s.unit_at(P2, 1);
            let target = s.unit_at(P1, 1);
            s.attack(&attacker, &target);
            assert_eq!(attacks(&s, P2).len(), 0, "the second unit is refused");
            let second = s.unit_at(P2, 2);
            let target = s.unit_at(P1, 1);
            s.expect_refused(|s| s.attack(&second, &target));
        }
    }
}
