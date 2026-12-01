//! SPEC §8.14 FvH #190 Plagiarized: Gestalt, a frozen copy of IA #93 (R2195003, R4577000, FV4; §8.13).
//! A copy, not a re-export, so later IA patches do not move it.
//! Every other friendly Unit in lane order is fused into itself (R77, R4588003): the fused-in cards cease to
//! exist with no Death, and a fused-in Cry never runs. The Radiant face then grants itself Rush and Divine
//! Shield, fused anything or not.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-190";

fn gestalt(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let Some(me) = ctx.self_.as_ref() else {
                return vec![];
            };
            let others: Vec<String> = active_units_of(ctx.state, ctx.controller)
                .iter()
                .filter(|unit| unit.id != me.id)
                .map(|unit| unit.id.clone())
                .collect();
            let mut effects = Vec::new();
            if !others.is_empty() {
                effects.push(fuse_cards(json_as(json!({
                    "instanceIds": others,
                    "targetInstanceId": me.id,
                }))));
            }
            if radiant {
                for keyword in [Keyword::Rush, Keyword::DivineShield] {
                    effects.push(grant_keyword(json_as(json!({
                        "target": { "of": "self" },
                        "keyword": keyword,
                    }))));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: gestalt(false),
        radiant: gestalt(true),
    }
}

// IA #93's tests (R4588003), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const SMALL: &str = "stand-in (1) 2/2";

    fn after_play(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": field, "mana": 10 },
            "p2": { "library": crate::filler(2) },
        }));
        s.play(ID, json!({}));
        s
    }

    /// The fused survivor: Gestalt keeps itself and takes the others (R4588003), so one Unit stands.
    fn survivor(s: &Scenario) -> CardInstance {
        let units: Vec<CardInstance> = active_units_of(s.state(), P1).into_iter().cloned().collect();
        assert_eq!(units.len(), 1, "the others are gone");
        units.into_iter().next().expect("Gestalt keeps itself")
    }

    mod base {
        use super::*;

        #[test]
        fn r4588003_gestalt_keeps_the_sum() {
            let mut s = after_play(false, json!([SMALL, SMALL]));
            let kept = survivor(&s);
            s.expect_stats(&kept, json!({ "attack": 6, "health": 6 }));
            assert_eq!(s.count("destroyed"), 0, "a fused-in card does not die");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4588003_gestalt_keeps_the_sum() {
            let s = after_play(true, json!([SMALL, SMALL]));
            let kept = survivor(&s);
            assert!(has_keyword(&s.stats(&kept).keywords, KeywordKind::Rush));
            assert!(has_keyword(&s.stats(&kept).keywords, KeywordKind::DivineShield));
        }

        #[test]
        fn alone_it_still_gains_the_keywords() {
            let mut s = after_play(true, json!([]));
            let kept = survivor(&s);
            s.expect_stats(&kept, json!({ "attack": 4, "health": 4 }));
            assert!(has_keyword(&s.stats(&kept).keywords, KeywordKind::Rush));
            assert!(has_keyword(&s.stats(&kept).keywords, KeywordKind::DivineShield));
        }
    }
}
