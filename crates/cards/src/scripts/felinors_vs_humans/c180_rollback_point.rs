//! SPEC §8.14 FvH #180 Plagiarized: Rollback Point, a frozen copy of IA #224 (R2195003, R4577000, FV4; §8.13,
//! R5235001, R5237013, R7239000).
//! A copy, not a re-export, so later IA patches do not move it.
//! `deaths_this_game` (R4589000): one record per death under its controller (R172), tokens in; a discard is
//! no death. The three most expensive by printed cost (`query_cost`), stable-sorted highest first; a tie at
//! the cut is drawn from the match rng, no tie draws no number (R129). Each is a fresh copy on its printed
//! face, most expensive first, Rush on the Radiant face (`summon`, R4594005). `script_before_printed_face`
//! replays the games from before the Radiant face stopped summoning Radiant copies (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-180";

const COPIES: i32 = 3;

/// `copies_radiant`: whether each copy is on the Radiant face (only the replay script does).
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
            let take = param_or(&*ctx, "units", COPIES).min(scored.len() as i32).max(0) as usize;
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

/// R767000: the Radiant face summoning Radiant copies; `KEPT_SCRIPTS` folds earlier games under this.
pub fn script_before_printed_face() -> CardScripts {
    CardScripts { base: rollback(false, false), radiant: rollback(true, true) }
}

// IA #224's tests (R4594005), on this card.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const WASTES: &str = "classicplus-012-6"; // Frozen Wastes: destroy all Units.

    const DEAR: &str = "stand-in (4) 6/6";
    const MID: &str = "stand-in (3) 5/5";
    const CHEAP: &str = "stand-in (2) 3/3";
    const CHEAPEST: &str = "stand-in (1) 1/1";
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

    /// Four of p1's Units died; the cheapest of them is left out.
    fn four_died(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "rollback-four",
            "active": "p2",
            "p1": {
                "field": [CHEAP, DEAR, CHEAPEST, MID],
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "library": [STOCKPILE, STOCKPILE, STOCKPILE],
            },
            "p2": { "hand": [WASTES, STOCKPILE], "library": crate::filler(4) },
        }));
        s.play(WASTES, json!({}));
        s.end_turn();
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn only_the_three_most_expensive_of_four_come_back_on_either_face() {
        for radiant in [false, true] {
            let s = four_died(radiant);
            assert_eq!(field_ids(&s), vec![DEAR.to_string(), MID.to_string(), CHEAP.to_string()], "radiant {radiant}");
        }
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

        /// R4594005: the Radiant face adds only Rush; copies keep their printed faces and stats.
        #[test]
        fn r4594005_the_copies_are_on_their_printed_face_with_rush() {
            let s = wipe_and_point(true, "rollback-radiant");
            assert_eq!(copies(&s), vec![(false, 6, 6, true), (false, 5, 5, true)]);
        }
    }

    mod before_printed_face {
        use super::super::script_before_printed_face;
        use super::*;

        /// R767000, R4594005: the replay script summoned Radiant copies, with doubled stats.
        #[test]
        fn r767000_r4594005_a_game_before_issue_5431_summons_radiant_copies_on_the_radiant_face() {
            let kept = crate::under_kept(ID, script_before_printed_face(), || {
                copies(&wipe_and_point(true, "rollback-radiant"))
            });
            assert_eq!(kept, vec![(true, 12, 12, true), (true, 10, 10, true)]);
        }
    }

    #[test]
    fn r7239000_a_buffed_rollback_brings_back_all_four() {
        let mut s = scenario(json!({
            "seed": "rollback-four",
            "active": "p2",
            "p1": {
                "field": [CHEAP, DEAR, CHEAPEST, MID],
                "hand": [{ "def": ID }, STOCKPILE],
                "library": [STOCKPILE, STOCKPILE, STOCKPILE],
            },
            "p2": { "hand": [WASTES, STOCKPILE], "library": crate::filler(4) },
        }));
        step_param(s.card_mut(ID), "units", 1);
        s.play(WASTES, json!({}));
        s.end_turn();
        s.play(ID, json!({}));
        assert_eq!(field_ids(&s).len(), 4);
    }
}
