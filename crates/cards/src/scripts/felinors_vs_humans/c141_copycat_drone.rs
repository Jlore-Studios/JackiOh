//! SPEC §8.14 FvH #141 Plagiarized: Copycat Drone (R2195003, R4577000, R4592000, R4592007, R5235001,
//! R5237013).
//! A copy of IA #173 as of the set's founding (FV4), not a re-export; no change.
//! R9023000: in hand, the Unit it would copy, on the face it was played with.

use jackioh_engine::effects::{TransformArgs, TransformTarget, transform};
use jackioh_engine::recursion_log::last_unit_played;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-141";

fn copycat(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let opp = opponent_of(ctx.controller);
            let Some(last) = last_unit_played(ctx.state, opp) else {
                return vec![];
            };
            vec![transform(TransformArgs {
                target: TransformTarget {
                    target: Some(TargetSpec::SelfCard),
                    instance_id: None,
                },
                def_id: last.def_id.clone(),
                radiant: if radiant {
                    Some(true)
                } else {
                    Some(last.radiant)
                },
                cost_override: None,
                chinese: last.chinese,
                upgrade: None,
            })]
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let last = last_unit_played(ctx.state, opponent_of(ctx.controller));
        let named = last.as_ref().map(|last| (last.def_id.as_str(), last.radiant));
        vec![card_preview(ctx.state, "the last Unit your opponent played", named)]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: copycat(false),
        radiant: copycat(true),
    }
}

// FvH #141 — SPEC §8.14 row 141; IA #173's tests (SPEC §8.13 row 173), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TARGET_UNIT: &str = "core-019";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
            "p2": { "hand": [TARGET_UNIT], "mana": 10 },
            "active": "p2",
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592007_transforms_into_copy_of_last_unit_opponent_played() {
            let mut s = board(false);
            s.play(TARGET_UNIT, json!({ "zone": 1 }));
            s.end_turn();
            s.play(ID, json!({ "zone": 1 }));
            let transformed = s.unit_at(P1, 1);
            assert_eq!(transformed.def_id, TARGET_UNIT);
            assert!(!transformed.radiant);
        }

        #[test]
        fn with_no_unit_played_by_opponent_does_not_transform() {
            let mut s = board(false);
            s.end_turn();
            s.play(ID, json!({ "zone": 1 }));
            let drone = s.unit_at(P1, 1);
            assert_eq!(drone.def_id, ID);
            s.expect_stats(&drone, json!({ "attack": 2, "health": 3 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592007_transforms_into_radiant_copy() {
            let mut s = board(true);
            s.play(TARGET_UNIT, json!({ "zone": 1 }));
            s.end_turn();
            s.play(ID, json!({ "zone": 1 }));
            let transformed = s.unit_at(P1, 1);
            assert_eq!(transformed.def_id, TARGET_UNIT);
            assert!(transformed.radiant);
        }
    }

    #[test]
    fn r9023000_in_hand_it_names_the_unit_it_then_becomes() {
        let label = "the last Unit your opponent played";
        for radiant in [false, true] {
            for face in [false, true] {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
                    "p2": { "hand": [card_spec(TARGET_UNIT, face), FILLER], "mana": 10 },
                }));
                assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{—}}"));
                s.play(TARGET_UNIT, json!({ "zone": 1 }));
                s.end_turn();
                let printed = if face { "Radiant " } else { "" };
                let named = format!("{label} {{{printed}{}}}", card_def(TARGET_UNIT).name);
                assert_eq!(braced_in_hand(&s, P1, ID), named);
                s.play(ID, json!({ "zone": 1 }));
                let copy = s.unit_at(P1, 1);
                assert_eq!((copy.def_id.as_str(), copy.radiant), (TARGET_UNIT, radiant || face));
            }
            let mut s = board(radiant);
            s.end_turn();
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(braced(&s, P1, ID), "", "its Cry has run");
        }
    }
}
