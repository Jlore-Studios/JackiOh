//! SPEC §8.13 IA #112 Evolutionary Loop (R4577000, R7619000).
//! S+ #93 Recessive Replicators' trigger without its `remember`: on the death of another friendly
//! Unit (`is_unit_death`, R4423000), the first time, once a stay (`first_time`, R7619000): it buffs itself
//! and gains Reborn. `script_before_7619` keeps the Evolve (R767000).

use jackioh_engine::prelude::*;

use crate::first_time::{answered, first_time, first_time_preview};

pub const ID: &str = "infiniteassault-112";

fn evolutionary() -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "evolutionary-mourn",
            &[GameEventType::Destroyed],
            move |ctx, event| {
                let view: &EffectContext = ctx;
                let GameEvent::Destroyed {
                    instance_id,
                    controller,
                    ..
                } = event
                else {
                    return vec![];
                };
                let Some(this) = view.live_self() else {
                    return vec![];
                };
                if *controller != view.controller || *instance_id == this.id || !is_unit_death(&*view.state, event) {
                    return vec![];
                }
                let gain = param(view, "buff");
                first_time(
                    view,
                    vec![
                        buff(json_as(json!({
                            "target": { "of": "self" },
                            "attack": gain,
                            "health": gain,
                        }))),
                        grant_keyword(json_as(json!({
                            "target": { "of": "self" },
                            "keyword": { "kind": "Reborn" },
                        }))),
                    ],
                )
            },
        )
        .with_when(|ctx, event| {
            let GameEvent::Destroyed {
                instance_id,
                controller,
                ..
            } = event
            else {
                return false;
            };
            ctx.live_self().is_some_and(|me| {
                *controller == ctx.controller
                    && *instance_id != me.id
                    && is_unit_death(ctx.state, event)
            }) && !answered(ctx)
        })],
        preview: Some(first_time_preview("The first time a friendly Unit dies")),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: evolutionary(),
        radiant: evolutionary(),
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    fn evolutionary() -> Script {
        Script {
            triggers: vec![TriggerDef::new(
                "evolutionary-mourn",
                &[GameEventType::Destroyed],
                move |ctx, event| {
                    let view: &EffectContext = ctx;
                    let GameEvent::Destroyed {
                        instance_id,
                        controller,
                        ..
                    } = event
                    else {
                        return vec![];
                    };
                    let Some(this) = view.live_self() else {
                        return vec![];
                    };
                    if *controller != view.controller
                        || *instance_id == this.id
                        || this.evolved == Some(true)
                        || !is_unit_death(&*view.state, event)
                    {
                        return vec![];
                    }
                    vec![evolve(json_as(json!({ "target": { "of": "self" }})))]
                },
            )
            .with_when(|ctx, event| {
                let GameEvent::Destroyed {
                    instance_id,
                    controller,
                    ..
                } = event
                else {
                    return false;
                };
                ctx.live_self().is_some_and(|me| {
                    *controller == ctx.controller
                        && *instance_id != me.id
                        && me.evolved != Some(true)
                        && is_unit_death(ctx.state, event)
                })
            })],
            evolve: Some(hook(|ctx| {
                let view: &EffectContext = ctx;
                let gain = param(view, "buff");
                vec![
                    buff(json_as(json!({
                        "target": { "of": "self" },
                        "attack": gain,
                        "health": gain,
                    }))),
                    grant_keyword(json_as(json!({
                        "target": { "of": "self" },
                        "keyword": { "kind": "Reborn" },
                    }))),
                ]
            })),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: evolutionary(),
            radiant: evolutionary(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1's Loop and Fodder stand; p1 kills the Fodder.
    fn mourned(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB],
                "field": [card_spec(ID, radiant), FODDER],
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let fodder = s.unit_at(P1, 2);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn a_second_friendly_death_does_nothing_more() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [HIT_JOB, HIT_JOB],
                    "field": [card_spec(ID, false), FODDER, FODDER],
                    "library": crate::filler(3),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            for lane in [2, 3] {
                let fodder = s.unit_at(P1, lane);
                s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
            }
            let looped = s.unit_at(P1, 1);
            s.expect_stats(&looped, json!({ "attack": 4, "health": 5 }));
        }

        #[test]
        fn a_friendly_death_makes_it_2_2_with_reborn() {
            let mut s = mourned(false);
            let looped = s.unit_at(P1, 1);
            assert!(first_time_spent(&s, &looped));
            s.expect_stats(&looped, json!({ "attack": 4, "health": 5 }));
            assert!(has_keyword(&s.stats(&looped).keywords, KeywordKind::Reborn));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn a_friendly_death_makes_it_4_4_with_reborn() {
            let mut s = mourned(true);
            let looped = s.unit_at(P1, 1);
            assert!(first_time_spent(&s, &looped));
            s.expect_stats(&looped, json!({ "attack": 8, "health": 10 }));
            assert!(has_keyword(&s.stats(&looped).keywords, KeywordKind::Reborn));
        }
    }
}
