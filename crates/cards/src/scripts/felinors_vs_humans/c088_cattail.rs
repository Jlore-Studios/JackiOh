//! SPEC §8.14 FvH #88 Cattail ((2) Unit, Felinor, Common, 5/3 → 10/6), a card of the Felinors vs Humans set
//! (R5235000).
//!   Base:    "Flexible, Ranged, Pierce\nImmune to tribal tag based hate."
//!   Radiant: "Flexible, Ranged, Pierce, Cleave\nImmune to tribal tag based hate."
//!
//! Its keywords are catalog data, and it prints the Felinor tag, so every helpful read sees it (auras, counts,
//! conditions, recursion, random Felinor pools). Since issue #5382 (R5382008) it holds M #25's ability, the
//! static flag `immune_to_tribal_hate` (R940): while it acts on the field, a harmful effect whose card filter
//! names a tribal tag in `tags` or `not_tags` can neither pick it nor reach it, so "a Felinor" harm and "a
//! non-Human" harm alike pass it by, and harm that names no tribe still reaches it. Through v0.7.0 it was "a
//! Felinor only when beneficial", `harm_ignores_tags` [Felinor] (R5237009), which passed by only a harmful
//! filter whose `tags` named Felinor, in every zone (`script_before_5382`, R767000). Declares no numbers.
//! Built by S07 (#5257).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-088";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            immune_to_tribal_hate: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    // The same script: the Radiant face's Cleave and stats are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000, R5237009: the scripts through v0.7.0, "a Felinor only when beneficial" (issue #5382).
/// `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5382() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            harm_ignores_tags: Some(vec![Tag::Felinor]),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #88 Cattail — SPEC §8.14 row 88.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const FLAGBEARER: &str = "classicplus-046"; // Felinor Flagbearer: Aura: your other Felinors have +aura/+aura
    const BIG_FELINOR: &str = "core-043"; // Big Felinor: Cry: destroy a random non-Felinor Unit
    const VANILLA: &str = "core-008"; // Mr. Vanilla: a Human, no Felinor
    const SPECIESIST: &str = "core-002"; // Speciesist: Cry: destroy an enemy non-Human Unit
    const FILLER: &str = "core-005"; // Stockpile: a card to hold

    fn cattail(s: &Scenario, player: PlayerId) -> CardInstance {
        must(
            active_units_of(s.state(), player)
                .into_iter()
                .find(|unit| unit.def_id == ID)
                .cloned(),
            "the Cattail on the field",
        )
    }

    fn has(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> bool {
        s.stats(card).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    /// R5382008: on the field, harm whose filter names any tribal tag, Felinor or another, in `tags` or in
    /// `not_tags`, passes it by; a true Felinor beside it is reached, and harm that names no tribe reaches it.
    fn tribal_hate_passes_it_by(radiant: bool) {
        let s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant }, "core-t-felinor"], "hand": [FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        let me = cattail(&s, P1);
        for (tags, not_tags) in [
            (Some(&[Tag::Felinor][..]), None),
            (Some(&[Tag::Human][..]), None),
            (None, Some(&[Tag::Human][..])),
        ] {
            assert!(tribal_hate_cannot_reach(s.state(), &me, tags, not_tags), "{tags:?} {not_tags:?}");
        }
        let token = s.unit_at(P1, 2);
        assert!(
            !tribal_hate_cannot_reach(s.state(), &token, Some(&[Tag::Felinor][..]), None),
            "a true Felinor beside it is reached"
        );
        assert!(!tribal_hate_cannot_reach(s.state(), &me, None, None), "harm naming no tribe reaches it");
    }

    /// R5382008: the ability protects it only while it acts on the field (R940), so in a hand a filter naming
    /// Felinor reaches it.
    #[test]
    fn r5382008_in_a_hand_tribal_harm_reaches_it() {
        let s = scenario(json!({ "p1": { "hand": [ID, FILLER] }, "p2": { "hand": [FILLER] } }));
        let me = s.card(ID).clone();
        assert!(!tribal_hate_cannot_reach(s.state(), &me, Some(&[Tag::Felinor][..]), None));
    }

    /// R767000, R5237009: the script kept for v0.7.0 and before passed by only harm naming Felinor, in every
    /// zone.
    #[test]
    fn r767000_the_kept_script_passes_by_only_harm_naming_felinor() {
        crate::under_kept(ID, super::script_before_5382(), || {
            let s = scenario(json!({ "p1": { "field": [ID], "hand": [ID, FILLER] }, "p2": { "hand": [FILLER] } }));
            let me = cattail(&s, P1);
            assert!(tribal_hate_cannot_reach(s.state(), &me, Some(&[Tag::Felinor][..]), None));
            assert!(!tribal_hate_cannot_reach(s.state(), &me, Some(&[Tag::Human][..]), None));
            assert!(!tribal_hate_cannot_reach(s.state(), &me, None, Some(&[Tag::Human][..])));
        });
    }

    mod base {
        use super::*;

        #[test]
        fn flexible_ranged_and_pierce_reach_play() {
            let s = scenario(json!({ "p1": { "field": [ID], "hand": [FILLER] }, "p2": { "hand": [FILLER] } }));
            let me = cattail(&s, P1);
            for kind in [KeywordKind::Flexible, KeywordKind::Ranged, KeywordKind::Pierce] {
                assert!(has(&s, &me, kind), "{kind:?}");
            }
            assert!(!has(&s, &me, KeywordKind::Cleave), "Cleave is the Radiant face's");
        }

        #[test]
        fn r5382008_tribal_hate_passes_it_by() {
            tribal_hate_passes_it_by(false);
        }

        #[test]
        fn r5382008_a_helpful_felinor_aura_reaches_it() {
            let mut s = scenario(json!({
                "p1": { "field": [ID, FLAGBEARER], "hand": [FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            let me = cattail(&s, P1);
            s.expect_stats(&me, json!({ "attack": 5 + 1, "health": 3 + 1 }));
        }

        /// R5382008: Speciesist's "an enemy non-Human Unit" names a tribe, so it may not pick it, though it is
        /// no Human; the Human beside it is no target either, so the Cry finds none.
        #[test]
        fn r5382008_speciesist_may_not_pick_it() {
            let s = scenario(json!({
                "p1": { "hand": [SPECIESIST, FILLER], "mana": 10 },
                "p2": { "hand": [FILLER], "field": [ID, VANILLA] },
            }));
            let me = cattail(&s, P2);
            assert!(!s.play_targets(SPECIESIST).contains(&Selection::Instance { instance_id: me.id }));
        }

        /// R5382008: "a random non-Felinor Unit" names a tribe, and it is a Felinor besides.
        #[test]
        fn r5382008_non_felinor_harm_passes_it_by() {
            let mut s = scenario(json!({
                "p1": { "hand": [BIG_FELINOR, FILLER], "field": [ID], "mana": 10 },
                "p2": { "hand": [FILLER], "field": [VANILLA] },
            }));
            let me = cattail(&s, P1);
            let vanilla = s.unit_at(P2, 1);
            s.play(BIG_FELINOR, json!({}));
            s.expect_in_zone(&me, "field");
            s.expect_in_zone(&vanilla, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn flexible_ranged_pierce_and_cleave_reach_play() {
            let s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": true }], "hand": [FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            let me = cattail(&s, P1);
            for kind in [KeywordKind::Flexible, KeywordKind::Ranged, KeywordKind::Pierce, KeywordKind::Cleave] {
                assert!(has(&s, &me, kind), "{kind:?}");
            }
        }

        #[test]
        fn r5382008_tribal_hate_passes_it_by() {
            tribal_hate_passes_it_by(true);
        }

        #[test]
        fn r5382008_a_helpful_felinor_aura_reaches_it() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": true }, FLAGBEARER], "hand": [FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            let me = cattail(&s, P1);
            s.expect_stats(&me, json!({ "attack": 10 + 1, "health": 6 + 1 }));
        }
    }
}
