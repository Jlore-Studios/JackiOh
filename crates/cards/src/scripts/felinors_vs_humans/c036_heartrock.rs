//! FvH #36 Heartrock (SPEC §8.14 row 36): (2) Field Spell, Rare.
//!   Base:    "End of turn: If you spent all your mana this turn, summon a random incrementally better
//!            Asteroid."
//!   Radiant: "End of turn: If you spent all your mana this turn, summon a random incrementally better Radiant
//!            Asteroid."
//!
//! Engine: End of turn of its controller (R62): while `unspent_mana_of` is 0 as the step runs (the turn
//! will not Float, R1563000; a turn with no mana to spend counts), `summon_random` from the Asteroid Units,
//! named by id (never the Spell S #97 Asteroid Field), into its controller's leftmost open unit zone (R64),
//! summoned so no Cry; with no open zone nothing (R129). Radiant: a Radiant one. Declares no numbers. Since
//! issue #5382 (R5382014) the pool grows by one Asteroid after each trigger, in size order: the first draws
//! only S #169 Tiny Asteroid, the second Tiny or S #170 Medium, the third adds S #171 Large and the fourth and
//! every later one S #172 Huge too; the count of its triggers is its own memory, which leaving the field
//! resets (R78), and a trigger that finds no open zone still counts. Through v0.7.0 every trigger drew from all
//! four (`script_before_5382`, R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-036";

/// "A random Asteroid": the four Asteroid Units of the Stinkyscape set, in size order (R5382014).
const ASTEROIDS: [&str; 4] = [
    "stinkyscape-169",
    "stinkyscape-170",
    "stinkyscape-171",
    "stinkyscape-172",
];
/// "Spent all your mana": no mana left unspent.
const NONE_LEFT: i32 = 0;
/// R5382014: the memory key its triggers are counted under.
const TRIGGERS: &str = "heartrockTriggers";

/// R5382014: the Asteroids the next trigger draws from, the first one more than its triggers so far.
fn pool(ctx: &EffectContext<'_>) -> (usize, &'static [&'static str]) {
    let done = recalled(ctx, TRIGGERS)
        .and_then(|value| value.as_u64())
        .and_then(|done| usize::try_from(done).ok())
        .unwrap_or(0);
    (done, &ASTEROIDS[..(done + 1).min(ASTEROIDS.len())])
}

/// One face; `grows` draws from the pool its triggers have grown (R5382014), else from all four.
fn face(radiant: bool, grows: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            if unspent_mana_of(&*ctx.state, ctx.controller) > NONE_LEFT {
                return vec![];
            }
            if !grows {
                return vec![summon_random(json_as(json!({
                    "query": { "defId": ASTEROIDS },
                    "radiant": radiant,
                })))];
            }
            let (done, from) = pool(ctx);
            vec![
                summon_random(json_as(json!({ "query": { "defId": from }, "radiant": radiant }))),
                remember(json_as(json!({ "key": TRIGGERS, "value": done + 1 }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: the scripts through v0.7.0, every trigger drawing from all four Asteroids (issue #5382).
/// `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

// FvH #36 Heartrock — SPEC §8.14 row 36 (R62, R1563000, R64, R129).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    /// A textless Spell each seat can always play while it has mana, so no turn ends by itself (§2.5).
    const SPELL: &str = "stand-in (1) Spell";
    const BODY: &str = "stand-in (1) 1/1";
    /// How many seeds the random Asteroid is drawn under.
    const SEEDS: usize = 6;

    fn heartrock(seed: &str, radiant: bool, mana: i32, field: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [SPELL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "field": field,
                "mana": mana,
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    /// The Asteroids the last step summoned, by def id and face, with whose side they landed on.
    fn asteroids(s: &Scenario) -> Vec<(PlayerId, String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { player, instance_id, def_id, .. } if ASTEROIDS.contains(&def_id.as_str()) => {
                    Some((*player, def_id.clone(), s.card(instance_id.as_str()).radiant))
                }
                _ => None,
            })
            .collect()
    }

    /// R5382014: the k-th trigger draws from the first k Asteroids by size: the first is always a Tiny
    /// Asteroid, and none is ever bigger than the triggers so far allow.
    #[test]
    fn r5382014_each_trigger_draws_from_one_more_asteroid() {
        let mut biggest_seen = 0;
        for n in 0..SEEDS {
            let seed = format!("fvh-036-grow-{n}");
            let mut s = heartrock(&seed, false, 0, json!([]));
            for trigger in 0..ASTEROIDS.len() {
                s.state_mut().players[P1].mana.current = 0;
                s.end_turn();
                let summoned = asteroids(&s);
                assert_eq!(summoned.len(), 1, "{seed} trigger {trigger}: {summoned:?}");
                let at = ASTEROIDS.iter().position(|id| *id == summoned[0].1).expect("an Asteroid");
                assert!(at <= trigger, "{seed}: trigger {trigger} drew {}", summoned[0].1);
                biggest_seen = biggest_seen.max(at);
                s.end_turn();
            }
        }
        assert!(biggest_seen > 0, "the pool grows past the Tiny Asteroid");
    }

    /// R767000: the script kept for v0.7.0 and before draws its first trigger from all four Asteroids.
    #[test]
    fn r767000_the_kept_script_draws_from_all_four() {
        crate::under_kept(ID, script_before_5382(), || {
            let mut seen: Vec<String> = Vec::new();
            for n in 0..SEEDS * 4 {
                let mut s = heartrock(&format!("fvh-036-kept-{n}"), false, 0, json!([]));
                s.end_turn();
                seen.extend(asteroids(&s).into_iter().map(|(_, id, _)| id));
            }
            assert!(seen.iter().any(|id| id != ASTEROIDS[0]), "{seen:?}");
        });
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r62_r64_r5382014_with_all_its_mana_spent_its_controllers_first_end_of_turn_summons_a_tiny_asteroid() {
            for n in 0..SEEDS {
                let seed = format!("fvh-036-base-{n}");
                let mut s = heartrock(&seed, false, 0, json!([]));
                s.end_turn();
                let summoned = asteroids(&s);
                assert_eq!(summoned.len(), 1, "{seed}: {summoned:?}");
                let (player, def_id, radiant) = &summoned[0];
                assert_eq!(*player, P1, "{seed}");
                assert!(!radiant, "{seed}");
                assert_eq!(def_id, ASTEROIDS[0], "{seed}: the first trigger draws only the Tiny Asteroid");
                assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(def_id.clone()), "{seed}");
            }
        }

        #[test]
        fn r1563000_a_turn_that_ends_with_mana_unspent_summons_nothing() {
            let mut s = heartrock("fvh-036-float", false, 1, json!([]));
            s.end_turn();
            assert!(asteroids(&s).is_empty());
            assert!(s.unit(P1, 1).is_none());
        }

        #[test]
        fn r62_the_opponents_end_of_turn_summons_nothing_however_they_spent() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": {
                    "hand": [SPELL],
                    "backrow": [{ "def": ID, "faceUp": true }],
                    "library": filler(6),
                },
                "p2": { "hand": [SPELL], "mana": 0, "library": filler(6) },
            }));
            s.end_turn();
            assert!(asteroids(&s).is_empty());
            assert!(s.unit(P1, 1).is_none() && s.unit(P2, 1).is_none());
        }

        #[test]
        fn r129_with_no_open_unit_zone_nothing_is_summoned() {
            let mut s = heartrock("fvh-036-full", false, 0, json!([BODY, BODY, BODY, BODY, BODY]));
            s.end_turn();
            assert!(asteroids(&s).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_with_all_its_mana_spent_it_summons_a_random_radiant_asteroid() {
            for n in 0..SEEDS {
                let seed = format!("fvh-036-radiant-{n}");
                let mut s = heartrock(&seed, true, 0, json!([]));
                s.end_turn();
                let summoned = asteroids(&s);
                assert_eq!(summoned.len(), 1, "{seed}: {summoned:?}");
                assert!(summoned[0].2, "{seed}: a Radiant Asteroid");
                assert_eq!(summoned[0].0, P1, "{seed}");
            }
        }
    }
}
