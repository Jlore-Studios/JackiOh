//! C #73 Nurse Cleaver (SPEC §8.6 row 73; §4.1, §4.4, §3.1; R63).
//! Nothing to script: the stats and both faces' keywords are the catalog's, and the engine reads them. Rush: §4.1. Cleave: §4.4 step 10, each hit also hits the defender's neighbours (§3.1) as separate damage instances, combat only, part of the attack (R63). Lifesteal: §4.4 step 8, the Cleave hits included.

use jackioh_engine::prelude::*;

pub const ID: &str = "classic-073";

pub fn script() -> CardScripts {
    let base = Script::default();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}


/// `describe("C #73 Nurse Cleaver")`.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const CLEAVER: &str = "classic-073";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    /// Smaller than a Radiant Cleaver's hit, so the hit is more than the target's health.
    const SMALL: &str = "stand-in (1) 2/2";
    const STOCKPILE: &str = "core-005";

    use crate::scenario;

    use crate::merged;

    fn spare() -> Value {
        json!({ "hand": [STOCKPILE], "library": [VANILLA, VANILLA] })
    }

    fn row() -> Value {
        merged(json!({ "field": [VANILLA, VANILLA, VANILLA] }), spare())
    }

    fn cleaver_hits(s: &Scenario) -> Vec<(String, i32)> {
        let cleaver = s.card(CLEAVER).id.clone();
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Damage {
                    source_id: Some(source),
                    target_id,
                    amount,
                    ..
                } if *source == cleaver => Some((target_id.clone(), *amount)),
                _ => None,
            })
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn issue_3837_s4_1_a_2_4_with_rush_it_attacks_a_unit_the_turn_it_enters_never_the_hero() {
            let mut s = scenario(json!({ "p1": { "hand": [CLEAVER, STOCKPILE], "library": spare()["library"] }, "p2": row() }));
            s.play(CLEAVER, json!({}));
            s.expect_stats(CLEAVER, json!({ "attack": 2, "health": 4 }));
            s.expect_refused(|s| s.attack(CLEAVER, "hero"));
            let middle = s.unit(P2, 2).expect("p2's middle unit");
            s.attack(CLEAVER, &middle);
            let middle = s.unit(P2, 2).expect("p2's middle unit");
            assert_eq!(s.card(&middle).damage, 2);
        }

        #[test]
        fn s4_4_step_10_cleave_the_defenders_neighbours_are_hit_too_each_as_a_separate_instance() {
            let mut s = scenario(json!({ "p1": merged(json!({ "field": [CLEAVER] }), spare()), "p2": row() }));
            let left = s.unit(P2, 1).expect("p2's lane-1 unit");
            let middle = s.unit(P2, 2).expect("p2's lane-2 unit");
            let right = s.unit(P2, 3).expect("p2's lane-3 unit");
            s.attack(CLEAVER, &middle);
            let mut hits: Vec<String> = cleaver_hits(&s).into_iter().map(|(target, _)| target).collect();
            hits.sort();
            let mut expected = vec![left.id.clone(), middle.id.clone(), right.id.clone()];
            expected.sort();
            assert_eq!(hits, expected);
            let damage: Vec<i32> = [&left, &middle, &right].iter().map(|unit| s.card(*unit).damage).collect();
            assert_eq!(damage, vec![2, 2, 2]);
        }

        #[test]
        fn s4_4_step_8_lifesteal_your_hero_heals_for_each_hit_it_deals_the_cleave_hits_included() {
            let mut s = scenario(json!({ "p1": merged(json!({ "field": [CLEAVER], "health": 10 }), spare()), "p2": row() }));
            let middle = s.unit(P2, 2).expect("p2's middle unit");
            s.attack(CLEAVER, &middle);
            s.expect_health(P1, 16);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn issue_3837_s4_1_4_8_charge_cleave_lifesteal_it_may_attack_the_hero_the_turn_it_enters() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": CLEAVER, "radiant": true }, STOCKPILE], "health": 10, "library": spare()["library"] },
                "p2": spare(),
            }));
            s.play(CLEAVER, json!({}));
            s.expect_stats(CLEAVER, json!({ "attack": 4, "health": 8 }));
            s.attack(CLEAVER, "hero");
            s.expect_health(P2, 26).expect_health(P1, 14);
        }

        #[test]
        fn s4_4_its_cleave_and_lifesteal_three_hits_of_4_heal_12() {
            let mut s = scenario(json!({
                "p1": merged(json!({ "field": [{ "def": CLEAVER, "radiant": true }], "health": 10 }), spare()),
                "p2": merged(json!({ "field": [SMALL, SMALL, SMALL] }), spare()),
            }));
            let middle = s.unit(P2, 2).expect("p2's middle unit");
            s.attack(CLEAVER, &middle);
            // Three hits of 4 on 2/2s (no Trample, so each deals its whole 4, R63), and each heals.
            let dealt: Vec<i32> = cleaver_hits(&s).into_iter().map(|(_, amount)| amount).collect();
            assert_eq!(dealt, vec![4, 4, 4]);
            s.expect_health(P1, 22);
        }
    }
}
