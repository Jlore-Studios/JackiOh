//! FvH #36 Heartrock (SPEC §8.14 row 36).
//! End of its controller's turn (R62): while `unspent_mana_of` is 0 as the step runs (no Float, R1563000; a
//! turn with no mana to spend counts), `summon_random` from the Asteroid Units by id (never the Spell S #97)
//! into the leftmost open unit zone (R64), so no Cry; no open zone, nothing (R129). R5382014: the pool grows
//! by one Asteroid per trigger, in size order; the trigger count is its own memory, which leaving the field
//! resets (R78), and a trigger with no open zone still counts. `script_before_5382` keeps all four from the
//! first trigger for replays (R767000).
//! R8686001 (R2476000): the largest Asteroid its next trigger may summon shows after "incrementally better".

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-036";

/// In size order (R5382014).
const ASTEROIDS: [&str; 4] = [
    "stinkyscape-169",
    "stinkyscape-170",
    "stinkyscape-171",
    "stinkyscape-172",
];
const NONE_LEFT: i32 = 0;
const TRIGGERS: &str = "heartrockTriggers";

/// The next trigger's pool: the first one more than the triggers so far.
fn pool(ctx: &EffectContext<'_>) -> (usize, &'static [&'static str]) {
    let done = recalled(ctx, TRIGGERS)
        .and_then(|value| value.as_u64())
        .and_then(|done| usize::try_from(done).ok())
        .unwrap_or(0);
    (done, &ASTEROIDS[..(done + 1).min(ASTEROIDS.len())])
}

/// R8686001, R2476000: on the field, the largest Asteroid its next trigger may summon, after "incrementally
/// better", Radiant on the Radiant face: the next pool's last (R78 forgets the triggers off the field). Each
/// trigger summoned in public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let done = ctx.self_.memory.get(TRIGGERS).and_then(Value::as_u64).and_then(|done| usize::try_from(done).ok());
        let top = ASTEROIDS[done.unwrap_or(0).min(ASTEROIDS.len() - 1)];
        vec![card_preview(ctx.state, "incrementally better", Some((top, ctx.radiant)))]
    })
}

/// `grows`: the grown pool, else all four.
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
        preview: grows.then(preview),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: every trigger drawing from all four, for the replays `KEPT_SCRIPTS` folds under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// Playable while it has mana, so no turn ends by itself (§2.5).
    const SPELL: &str = "stand-in (1) Spell";
    const BODY: &str = "stand-in (1) 1/1";
    /// Seeds the random Asteroid is drawn under.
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

    /// The Asteroids the last step summoned: side, def id and face.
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

    /// The first is always a Tiny, and none is bigger than the triggers so far allow.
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

    /// R78: one trigger counted, then Heartrock bounced and played again: its count starts over.
    fn forgets_when_it_leaves(radiant: bool) {
        let mut s = heartrock("fvh-036-reset", radiant, 0, json!([]));
        s.end_turn();
        assert_eq!(
            s.card(ID).memory.get(TRIGGERS),
            Some(&json!(1)),
            "radiant {radiant}"
        );
        next_turn_of(&mut s, P1);
        let rock = s.card(ID).id.clone();
        run_as(
            &mut s,
            jackioh_engine::effects::bounce(json_as(
                json!({ "target": { "of": "instance", "instanceId": rock } }),
            )),
            P1,
        );
        s.expect_in_zone(rock.as_str(), "hand");
        assert_eq!(
            s.card(ID).memory.get(TRIGGERS),
            None,
            "radiant {radiant}: off the field, forgotten"
        );
        s.play(ID, json!({}));
        s.state_mut().players[P1].mana.current = 0;
        s.end_turn();
        assert_eq!(asteroids(&s).len(), 1, "radiant {radiant}");
        assert_eq!(
            s.card(ID).memory.get(TRIGGERS),
            Some(&json!(1)),
            "radiant {radiant}: counted from 0 again"
        );
    }

    #[test]
    fn r78_leaving_the_field_resets_its_count_on_both_faces() {
        for radiant in [false, true] {
            forgets_when_it_leaves(radiant);
        }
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

        #[test]
        fn r5382014_a_trigger_with_no_open_zone_still_counts() {
            let mut s = heartrock("fvh-036-full-counts", false, 0, json!([BODY, BODY, BODY, BODY, BODY]));
            assert_eq!(s.card(ID).memory.get(TRIGGERS), None);
            s.end_turn();
            assert!(asteroids(&s).is_empty());
            assert_eq!(s.card(ID).memory.get(TRIGGERS), Some(&json!(1)), "the summonless trigger grew the pool");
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

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        fn named(s: &Scenario, def_id: &str) -> Vec<(String, i32, Option<String>)> {
            let name = jackioh_engine::catalog::def_of(Some(s.state()), def_id).name.clone();
            vec![("incrementally better".to_string(), 1, Some(name))]
        }

        #[test]
        fn r8686001_it_shows_the_largest_asteroid_its_next_trigger_may_summon() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), named(&s, super::super::ASTEROIDS[0]));
            crate::remembering(&mut s, &id, super::super::TRIGGERS, json!(2));
            assert_eq!(crate::preview_seen(&s, P2, &id), named(&s, super::super::ASTEROIDS[2]));
            crate::remembering(&mut s, &id, super::super::TRIGGERS, json!(9));
            assert_eq!(crate::preview_seen(&s, P1, &id), named(&s, super::super::ASTEROIDS[3]));
        }
    }
}
