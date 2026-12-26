//! SPEC §8.14 FvH #150 Plagiarized: Merge Conflict (R2195003, R4577000, R703, R656, R77, R4588003, R5235001, R9157001).
//! A copy of IA #85 as of the set's founding (FV4), not a re-export; no change. Two declared friendly Units
//! (R703: the play needs both), aimed to help (R656). They are fused together in the first's zone
//! (R77, R4588003, R9157001): the second ceases to exist with no Death, and its Cry never runs. Radiant then grants Rush
//! and Divine Shield. `script_before_9157` fused the second into the first (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-150";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Help),
        required: Some(true),
        ..TargetDecl::target(2, 2, json!({ "side": "ally", "of": ["unit"] }))
    }]
}

fn merge_conflict(radiant: bool, together: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(first) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            let Some(second) = instance_of(ctx, &TargetSpec::Chosen { index: Some(1) }) else {
                return vec![];
            };
            let mut fusion = json!({ "instanceIds": [second.id], "targetInstanceId": first.id });
            if together {
                fusion["together"] = json!(true);
            }
            let mut effects = vec![fuse_cards(json_as(fusion))];
            if radiant {
                for keyword in [Keyword::Rush, Keyword::DivineShield] {
                    effects.push(grant_keyword(json_as(json!({
                        "target": { "of": "chosen", "index": 0 },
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
        base: merge_conflict(false, true),
        radiant: merge_conflict(true, true),
    }
}

/// R767000: before issue #9157 the second was fused into the first (R9157001); `KEPT_SCRIPTS` keeps it.
pub fn script_before_9157() -> CardScripts {
    CardScripts {
        base: merge_conflict(false, false),
        radiant: merge_conflict(true, false),
    }
}

// FvH #150 — SPEC §8.14 row 150; IA #85's tests (SPEC §8.13 row 85, R4588003), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BIG: &str = "stand-in (2) 5/5";
    const SMALL: &str = "stand-in (1) 2/2";

    fn board(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant)], "field": field },
            "p2": { "library": crate::filler(2) },
        }))
    }

    fn fuse(s: &mut Scenario) {
        let (first, second) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
        s.play(
            ID,
            pick::targets(json!([
                { "pick": "instance", "instanceId": first.id },
                { "pick": "instance", "instanceId": second.id },
            ])),
        );
    }

    fn keywords_of(s: &Scenario, unit: &CardInstance) -> Vec<Keyword> {
        s.stats(unit).keywords
    }

    mod base {
        use super::*;

        #[test]
        fn r4588003_the_first_unit_keeps_the_sum() {
            let mut s = board(false, json!([BIG, SMALL]));
            fuse(&mut s);
            let units: Vec<CardInstance> = active_units_of(s.state(), P1).into_iter().cloned().collect();
            assert_eq!(units.len(), 1, "the second is fused into the first");
            s.expect_stats(&units[0], json!({ "attack": 7, "health": 7 }));
            assert_eq!(s.count("destroyed"), 0, "a fused-in card does not die");
        }

        #[test]
        fn r9157001_the_two_become_one_fused_token() {
            let mut s = board(false, json!([BIG, SMALL]));
            fuse(&mut s);
            let def = def_of(Some(s.state()), &s.unit_at(P1, 1).def_id);
            assert!(def.name.starts_with("Fused ") && def.is_token(), "{}", def.name);
        }

        #[test]
        fn r4588003_one_friendly_unit_cannot_play_it() {
            let s = board(false, json!([BIG]));
            assert!(!s.can_play(ID));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_result_has_rush_and_divine_shield() {
            let mut s = board(true, json!([BIG, SMALL]));
            fuse(&mut s);
            let units: Vec<CardInstance> = active_units_of(s.state(), P1).into_iter().cloned().collect();
            assert_eq!(units.len(), 1);
            s.expect_stats(&units[0], json!({ "attack": 7, "health": 7 }));
            assert!(has_keyword(&keywords_of(&s, &units[0]), KeywordKind::Rush));
            assert!(has_keyword(&keywords_of(&s, &units[0]), KeywordKind::DivineShield));
        }
    }
}
