//! SPEC §8.14 FvH #180 Plagiarized: Rollback Point, a frozen copy of IA #224 Rollback Point (R2195003, FV4),
//! a card of the held Felinors vs Humans set, built by #5235.
//!
//! The code is a copy of the IA card's as it stood when the set was founded, not a re-export, so a later IA
//! patch does not move it (R2195003). Its `ID` is its own, so every read of it names this card; it is named
//! `Plagiarized: Rollback Point`, tagged Plagiarized only, and a token it makes stays the IA token. Its
//! change from IA #224: none. The IA file's notes, as they stood:
//!
//! IA #224 Rollback Point (SPEC §8.13 row 224), a card of the held Infinite Assault set
//! (R4577000).
//!   Base:    "Summon copies of the three most expensive friendly Units that died this game."
//!   Radiant: "Summon copies of the three most expensive friendly Units that died this game. They
//!            have Rush."
//!
//! The deaths are the recursion log's (`deaths_this_game`, R4589000): one record per death under its controller
//! (R172), tokens in; a discard is no death. The three most expensive are read by printed cost
//! (`query_cost`), the list stable-sorted highest first; a tie at the cut is drawn from the match
//! rng, and with no tie no number is drawn (R129). Each is a fresh copy on its printed face, most
//! expensive first, with Rush on the Radiant face. With nothing to summon, nothing is drawn and
//! the cursor stands. Issue #5431: this copy was taken before IA #224's fix (issue #5158), so its Radiant
//! face summoned Radiant copies (`script_before_printed_face`, R767000); it now matches IA #224's live script.
//!
//! Engine: `recursion_log::deaths_this_game`, `summon` (R4594005). Built by C10 (#4594).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-180";

/// How many of the dead come back.
const COPIES: i32 = 3;

/// `copies_radiant`: whether each copy is summoned on the Radiant face, which only the script kept for the
/// games before issue #5431 does.
fn rollback(radiant: bool, copies_radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // The controller's dead, highest printed cost first (a stable sort keeps the oldest of
            // equals first); defs the catalog has lost are passed by.
            let mut scored: Vec<(i32, String)> = deaths_this_game(&*ctx.state, ctx.controller)
                .iter()
                .filter_map(|death| {
                    find_def(Some(&*ctx.state), &death.def_id)
                        .map(|def| (query_cost(def), death.def_id.clone()))
                })
                .collect();
            scored.sort_by_key(|scored| std::cmp::Reverse(scored.0));
            if scored.is_empty() {
                return vec![];
            }
            let take = COPIES.min(scored.len() as i32) as usize;
            // A tie at the cut is drawn; without one the first three stand, oldest first.
            let mut chosen: Vec<String> = scored.iter().take(take).map(|(_, id)| id.clone()).collect();
            if take < scored.len() && scored[take - 1].0 == scored[take].0 {
                let cutoff = scored[take - 1].0;
                let above: Vec<String> = scored
                    .iter()
                    .filter(|(cost, _)| *cost > cutoff)
                    .map(|(_, id)| id.clone())
                    .collect();
                let tied: Vec<String> =
                    scored.iter().filter(|(cost, _)| *cost == cutoff).map(|(_, id)| id.clone()).collect();
                let drawn: Vec<String> = ctx.rng.shuffle(&tied);
                chosen = above.into_iter().chain(drawn).take(take).collect();
            }
            chosen
                .into_iter()
                .map(|def_id| {
                    let mut args = json!({ "defId": def_id });
                    if copies_radiant {
                        args["radiant"] = json!(true);
                    }
                    if radiant {
                        args["keywords"] = json!([{ "kind": "Rush" }]);
                    }
                    summon(json_as(args))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: rollback(false, false), radiant: rollback(true, false) }
}

/// R767000: what it ran before issue #5431, the Radiant face summoning Radiant copies (doubled stats and
/// their Radiant text); `KEPT_SCRIPTS` folds the games before it under this.
pub fn script_before_printed_face() -> CardScripts {
    CardScripts { base: rollback(false, false), radiant: rollback(true, true) }
}

// FvH #180 Plagiarized: Rollback Point — SPEC §8.14 row 180; IA #224's tests (SPEC §8.13 row 224, R4594005),
// on this card.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const WASTES: &str = "classicplus-012-6"; // Frozen Wastes: destroy all Units.
    const HINDER: &str = "core-021"; // Hinder: cast on draw, discard a random card.
    const STOCKPILE: &str = "core-005"; // Stockpile: Draw 2. Heal your hero 2.

    const DEAR: &str = "stand-in (4) 6/6";
    const MID: &str = "stand-in (3) 5/5";
    const CHEAP: &str = "stand-in (2) 3/3";
    const ENEMY: &str = "stand-in (1) 2/2";

    fn field_ids(s: &Scenario) -> Vec<String> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .map(|card| card.def_id.clone())
            .collect()
    }

    /// Lanes 1 and 2 as `(radiant, attack, max health, has Rush)`.
    fn copies(s: &Scenario) -> Vec<(bool, i32, i32, bool)> {
        [1, 2]
            .into_iter()
            .map(|lane| {
                let unit = s.unit_at(P1, lane);
                let view = unit_view(s.state(), &unit);
                let rush = view.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush);
                (unit.radiant, view.attack, view.max_health, rush)
            })
            .collect()
    }

    fn wipe_and_point(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "active": "p1",
            "p1": {
                "field": [DEAR, MID],
                "hand": [{ "def": ID, "radiant": radiant }, { "def": ID, "radiant": radiant }, CHEAP],
                "library": [HINDER, STOCKPILE, STOCKPILE, STOCKPILE],
            },
            "p2": { "field": [ENEMY], "hand": [WASTES, STOCKPILE], "library": crate::filler(4) },
        }));
        s.end_turn();
        // Frozen Wastes kills every Unit: two of p1's, one of p2's.
        s.play(WASTES, json!({}));
        s.end_turn();
        // The turn draw casts Hinder, discarding one of the hand at random; a Rollback survives it
        // either way, and the discarded card never died.
        s.play(ID, json!({}));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r4594005_the_two_most_expensive_come_back_most_expensive_first() {
            let s = wipe_and_point(false, "rollback-base");
            // The discarded hand card and the enemy's dead Unit are ignored.
            assert_eq!(field_ids(&s), vec![DEAR.to_string(), MID.to_string()]);
            for lane in [1, 2] {
                let view = unit_view(s.state(), &s.unit_at(P1, lane));
                assert!(!view.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush));
            }
        }

        /// R4594005: each copy is a fresh one on its printed face, with no Rush.
        #[test]
        fn r4594005_the_copies_are_on_their_printed_face_without_rush() {
            let s = wipe_and_point(false, "rollback-base");
            assert_eq!(copies(&s), vec![(false, 6, 6, false), (false, 5, 5, false)]);
        }

        #[test]
        fn r4594005_nothing_died_nothing_drawn() {
            let mut s = scenario(json!({
                "seed": "rollback-empty",
                "p1": { "hand": [ID, STOCKPILE], "library": crate::filler(4) },
                "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
            }));
            let before = s.state().rng_cursor;
            s.play(ID, json!({}));
            assert!(field_ids(&s).is_empty(), "nowhere to summon from");
            assert_eq!(s.state().rng_cursor, before, "no number drawn");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4594005_the_copies_have_rush() {
            let s = wipe_and_point(true, "rollback-radiant");
            assert_eq!(field_ids(&s), vec![DEAR.to_string(), MID.to_string()]);
            for lane in [1, 2] {
                let view = unit_view(s.state(), &s.unit_at(P1, lane));
                assert!(view.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush));
            }
        }

        /// R4594005, issue #5431: the Radiant face adds only Rush; each copy is on its printed face, not
        /// Radiant, with its printed stats.
        #[test]
        fn r4594005_the_copies_are_on_their_printed_face_with_rush() {
            let s = wipe_and_point(true, "rollback-radiant");
            assert_eq!(copies(&s), vec![(false, 6, 6, true), (false, 5, 5, true)]);
        }
    }

    mod before_printed_face {
        use super::super::script_before_printed_face;
        use super::*;

        /// R767000, R4594005: the script kept for the games before issue #5431 summoned Radiant copies
        /// on the Radiant face, with doubled stats (a stand-in's Radiant fallback).
        #[test]
        fn r767000_r4594005_a_game_before_issue_5431_summons_radiant_copies_on_the_radiant_face() {
            let kept = crate::under_kept(ID, script_before_printed_face(), || {
                copies(&wipe_and_point(true, "rollback-radiant"))
            });
            assert_eq!(kept, vec![(true, 12, 12, true), (true, 10, 10, true)]);
        }
    }
}
