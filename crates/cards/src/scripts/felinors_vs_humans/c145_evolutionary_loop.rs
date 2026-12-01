//! SPEC §8.14 FvH #145 Plagiarized: Evolutionary Loop (R2195003, R4577000, R4423000).
//! A copy of IA #112 as of the set's founding (FV4), not a re-export; no change. S+ #93 Recessive Replicators'
//! trigger without its `remember`: on a friendly Unit's death other than this (`is_unit_death`, R4423000), while
//! not yet evolved, evolve it; the Evolve hook buffs it and grants Reborn (`grant_keyword`).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-145";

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

// FvH #145 — SPEC §8.14 row 145; IA #112's tests (SPEC §8.13 row 112), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const HIT_JOB: &str = "core-016"; // Hit Job
    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

    fn evolved(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB],
                "field": [{ "def": ID, "radiant": radiant }, FODDER],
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
        fn a_friendly_death_evolves_it_2_2_with_reborn() {
            let mut s = evolved(false);
            let evolved = s.unit_at(P1, 1);
            assert_eq!(evolved.evolved, Some(true));
            s.expect_stats(&evolved, json!({ "attack": 4, "health": 5 }));
            assert!(has_keyword(&s.stats(&evolved).keywords, KeywordKind::Reborn));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn a_friendly_death_evolves_it_4_4_with_reborn() {
            let mut s = evolved(true);
            let evolved = s.unit_at(P1, 1);
            assert_eq!(evolved.evolved, Some(true));
            s.expect_stats(&evolved, json!({ "attack": 8, "health": 10 }));
            assert!(has_keyword(&s.stats(&evolved).keywords, KeywordKind::Reborn));
        }
    }
}
