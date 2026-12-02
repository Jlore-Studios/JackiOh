//! SPEC §8.14 FvH #123 Plagiarized: Doppelganger Protocol (R2195003, R4577000, R4453000, R800, R129, R57, R4586009).
//! A copy of IA #28 (§8.13) as of the set's founding (FV4), not a re-export; no change. The pick is among the
//! enemy Units a Spell may reach (R4453000); one candidate draws no rng, none summons nothing (R800, R129). The
//! copy lands for its controller (R57), given Brittle once it stands (R4586009).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-123";

/// Brittle N on the copy; the counts are the cross test's `FIXED` rows (`tests/cross/params.rs`, R1748003).
const BASE_BRITTLE: i32 = 1;
const RADIANT_BRITTLE: i32 = 3;

fn reachable(c: &mut EffectContext<'_>) -> Vec<String> {
    let enemy = opponent_of(c.controller);
    let source = c.self_.clone();
    active_units_of(&*c.state, enemy)
        .into_iter()
        .filter(|card| !spell_cannot_reach(&*c.state, source.as_ref(), card))
        .map(|card| card.id.clone())
        .collect()
}

fn pick(c: &mut EffectContext<'_>) -> Vec<String> {
    let pool = reachable(c);
    if pool.len() <= 1 {
        return pool;
    }
    c.sink.rng.pick(&pool).cloned().into_iter().collect()
}

fn protocol(brittle: i32) -> Script {
    Script {
        cry: Some(hook(move |_| {
            vec![
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|c: &mut EffectContext<'_>| pick(c)),
                    each: Arc::new(|instance_id: &str| {
                        summon_copy(json_as(json!({
                            "of": { "of": "instance", "instanceId": instance_id },
                            "player": "self",
                        })))
                    }),
                }),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|ctx: &mut EffectContext<'_>| summoned_so_far(ctx)),
                    each: Arc::new(move |instance_id: &str| {
                        give_brittle(json_as(json!({ "instanceId": instance_id, "n": brittle })))
                    }),
                }),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: protocol(BASE_BRITTLE),
        radiant: protocol(RADIANT_BRITTLE),
    }
}

// FvH #123 — SPEC §8.14 row 123; IA #28's tests (§8.13 row 28, R4586009), on this card.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const LEFT: &str = "core-001"; // Big D-fender
    const RIGHT: &str = "core-008"; // Mr. Vanilla

    fn cast(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "library": crate::filler(4),
            },
            "p2": { "field": [LEFT, RIGHT], "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| [LEFT, RIGHT].contains(&card.def_id.as_str()))
            .cloned()
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4586009_a_random_enemy_unit_is_copied_with_brittle_1() {
            let mut seen = [false, false];
            for seed in 0..16 {
                let s = cast(false, &format!("protocol-{seed}"));
                let landed = copies(&s);
                assert_eq!(landed.len(), 1, "one copy");
                let copy = &landed[0];
                assert_eq!(copy.brittle.map(|brittle| brittle.count), Some(1));
                match copy.def_id.as_str() {
                    LEFT => seen[0] = true,
                    RIGHT => seen[1] = true,
                    other => panic!("a copy of {other}"),
                }
            }
            assert!(seen[0] && seen[1], "both Units are drawn");
        }

        #[test]
        fn r4586009_with_no_enemy_unit_nothing_happens() {
            let mut s = scenario(json!({
                "seed": "protocol-empty",
                "p1": { "hand": [ID, STOCKPILE], "library": crate::filler(4) },
                "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
            }));
            s.play(ID, json!({}));
            assert!(copies(&s).is_empty());
            assert_eq!(s.state().players[P1].units.iter().flatten().flatten().count(), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4586009_the_copy_has_brittle_3() {
            let s = cast(true, "protocol-radiant");
            let landed = copies(&s);
            assert_eq!(landed.len(), 1);
            assert_eq!(landed[0].brittle.map(|brittle| brittle.count), Some(3));
        }
    }
}
