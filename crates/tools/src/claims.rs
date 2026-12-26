//! `cargo jackioh classify --claims` (#1370, R1370000): a pull request's pending fragments claim what it
//! does to the cards, no more and no less. The classifier (R1365000) names the families that play
//! differently; the head's fragments claim them through `cards` and `plays`, and a rule every game meets
//! through `rule` (R1366000). It fails, naming the family or the fragment, when a family plays differently
//! and no fragment claims it; when a `plays` claim this change adds names a family stage 2 shows playing as
//! before; when a rule every game meets (`RULE_MIN_GAMES`, R2455000) goes unclaimed, or a new rule claim has
//! none behind it; when a fragment this change adds keeps a card's script and that card's play goes claimed by
//! no fragment it adds; and, R2529000, when a change to the cards' look and a `visual` claim do not match.
//! R8341012: a fragment's `restarts` claim no play, so stage 2 refutes none.
//!
//! The catalog claims are `patches check`'s (R646). CI runs this on every pull request
//! (`.github/workflows/ci.yml`, `rust (classify)`), with stage 2 against main's build of the base whenever
//! stage 1 left something unchecked.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};

use crate::classify::{Classification, family};
use crate::patches::git;
use crate::patches::patches_io::{NamedFragment, PendingFragment, fragment_stem, keyed_by_kept_scripts};

pub(crate) const PENDING_DIR: &str = "crates/cards/patches/pending";

pub(crate) fn fragments_at(root: &Path, rev: &str) -> Result<Vec<NamedFragment>> {
    let listing = git(
        root,
        &["ls-tree", "--name-only", &format!("{rev}:{PENDING_DIR}")],
        &[],
    )
    .unwrap_or_default();
    let mut out = Vec::new();
    for name in listing.lines().filter(|name| name.ends_with(".json")) {
        let text = git(
            root,
            &["cat-file", "-p", &format!("{rev}:{PENDING_DIR}/{name}")],
            &[],
        )
        .with_context(|| format!("{rev}'s pending/{name}"))?;
        if let Ok(fragment) = serde_json::from_str::<PendingFragment>(&text) {
            out.push(NamedFragment {
                name: name.to_string(),
                fragment,
            });
        }
    }
    Ok(out)
}

/// R9280001: whether a fragment the branch adds or changes claims a release the owner names a major.
pub(crate) fn names_a_major(ours: &[NamedFragment], theirs: &[NamedFragment]) -> bool {
    ours.iter()
        .filter(|now| {
            !theirs
                .iter()
                .any(|was| was.name == now.name && was.fragment == now.fragment)
        })
        .any(|now| now.fragment.major.is_some_and(crate::classify::major_named))
}

fn families<'a>(ids: impl IntoIterator<Item = &'a String>) -> BTreeSet<String> {
    ids.into_iter().map(|id| family(id)).collect()
}

pub(crate) fn problems(
    classification: &Classification,
    head: &[NamedFragment],
    base: &[NamedFragment],
) -> Vec<String> {
    let ran = classification.stage2 == "ran";
    let mut claimed = BTreeSet::new();
    for NamedFragment { fragment, .. } in head {
        claimed.extend(families(&fragment.cards));
        claimed.extend(families(&fragment.plays));
    }
    let mut problems = Vec::new();
    for card in &classification.cards {
        if !claimed.contains(card) {
            problems.push(format!(
                "\"{card}\" plays differently, but no pending fragment claims it: add it to the fragment's --plays (`cargo jackioh patches \"<title>\" --plays {card}`), or its catalog change to --cards (R1370000)"
            ));
        }
    }
    let held = |name: &str| {
        base.iter()
            .find(|named| named.name == name)
            .map(|named| &named.fragment)
    };
    let replayed = !classification.unchecked.iter().any(|item| item == "play-code");
    for NamedFragment { name, fragment } in head {
        let before = held(name);
        if ran && replayed {
            let old = before
                .map(|fragment| families(&fragment.plays))
                .unwrap_or_default();
            for id in &fragment.plays {
                let card = family(id);
                if !old.contains(&card) && !classification.cards.contains(&card) {
                    problems.push(format!(
                        "pending/{name} claims \"{id}\" plays differently, but its games against the base build play as before (R1370000)"
                    ));
                }
            }
        }
        if fragment.visual && !before.is_some_and(|fragment| fragment.visual) && !classification.visual {
            problems.push(format!(
                "pending/{name} claims a change to how cards look, but nothing under apps/web/src/cards/ changed (R2529000)"
            ));
        }
        let newly_rule = fragment.rule && !before.is_some_and(|fragment| fragment.rule);
        if ran && replayed && newly_rule && !classification.rule {
            problems.push(format!(
                "pending/{name} claims a rule every game meets, but too few games against the base build diverge without a card (R1370000, R2455000)"
            ));
        }
    }
    if classification.visual && !head.iter().any(|named| named.fragment.visual) {
        problems.push(
            "how cards look changed (apps/web/src/cards/), a micro, but no pending fragment claims it: add --visual to the fragment (R2529000)"
                .to_string(),
        );
    }
    if classification.rule && !head.iter().any(|named| named.fragment.rule) {
        problems.push(
            "divergences against the base build touch no card in enough games to be a rule every game meets, but no pending fragment claims it: add --rule to the fragment (R1370000, R2455000)"
                .to_string(),
        );
    }
    problems
}

/// R1370000: `problems` lets any pending fragment claim a card, one an earlier pull request left for another
/// reason too. A card whose kept script (`rows`, `(ID, key)`) is keyed by a fragment this change adds is this
/// change's own, so when it plays differently a fragment this change adds must claim it.
pub(crate) fn kept_script_problems<'a>(
    classification: &Classification,
    head: &[NamedFragment],
    base: &[NamedFragment],
    rows: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<String> {
    let added: Vec<&NamedFragment> = head
        .iter()
        .filter(|named| !base.iter().any(|old| old.name == named.name))
        .collect();
    let mut claimed = BTreeSet::new();
    for NamedFragment { fragment, .. } in &added {
        claimed.extend(families(&fragment.cards));
        claimed.extend(families(&fragment.plays));
    }
    let mut problems = Vec::new();
    for (id, key) in rows {
        let card = family(id);
        if claimed.contains(&card) || !classification.cards.contains(&card) {
            continue;
        }
        for NamedFragment { name, .. } in &added {
            if keyed_by_kept_scripts(fragment_stem(name), std::iter::once(key)) {
                problems.push(format!(
                    "\"{card}\" plays differently and pending/{name} keeps its old script, but no fragment this change adds claims it: add it to that fragment's `plays` (R1370000, R1366000)"
                ));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::{Kind, Tier};

    fn classified(cards: &[&str], rule: bool, stage2: &'static str) -> Classification {
        Classification {
            kind: if cards.is_empty() && !rule {
                Kind::App
            } else {
                Kind::Cards
            },
            tier: (!cards.is_empty() || rule).then_some(Tier::Micro),
            sets: Vec::new(),
            cards: cards.iter().map(|card| (*card).to_string()).collect(),
            reprinted: Vec::new(),
            wording: Vec::new(),
            rule,
            visual: false,
            stage2,
            unchecked: Vec::new(),
        }
    }

    fn named(name: &str, cards: &[&str], plays: &[&str], rule: bool) -> NamedFragment {
        let strings = |ids: &[&str]| ids.iter().map(|id| (*id).to_string()).collect();
        NamedFragment {
            name: name.to_string(),
            fragment: PendingFragment {
                title: name.to_string(),
                cards: strings(cards),
                plays: strings(plays),
                rule,
                ..PendingFragment::default()
            },
        }
    }

    // R1370000, R1365000: a check that stopped once the tier was a patch played no games for what it
    // skipped: a skipped script counts as playing differently.
    #[test]
    fn r1370000_claims_the_check_stopped_short_of_stand() {
        let mut stopped = classified(&["core-002"], false, "ran");
        stopped.unchecked = vec!["script:core-002".to_string(), "play-code".to_string()];
        let fragment = named("pass.json", &[], &["core-002", "core-007"], true);
        assert_eq!(
            problems(&stopped, std::slice::from_ref(&fragment), &[]),
            Vec::<String>::new()
        );
        stopped.unchecked.pop();
        assert_eq!(
            problems(&stopped, &[fragment], &[]),
            vec![
                "pending/pass.json claims \"core-007\" plays differently, but its games against the base build play as before (R1370000)"
                    .to_string(),
                "pending/pass.json claims a rule every game meets, but too few games against the base build diverge without a card (R1370000, R2455000)"
                    .to_string(),
            ]
        );
    }

    #[test]
    fn r1370000_a_card_script_that_plays_differently_with_no_fragment_fails() {
        let change = classified(&["core-002"], false, "ran");
        assert_eq!(
            problems(&change, &[], &[]),
            vec![
                "\"core-002\" plays differently, but no pending fragment claims it: add it to the fragment's --plays (`cargo jackioh patches \"<title>\" --plays core-002`), or its catalog change to --cards (R1370000)"
                    .to_string()
            ]
        );
        let fragment = named("speciesist.json", &[], &["core-002"], false);
        assert!(problems(&change, std::slice::from_ref(&fragment), &[]).is_empty());
        let token = named("speciesist.json", &["core-002-1"], &[], false);
        assert!(problems(&change, &[token], &[]).is_empty());
    }

    #[test]
    fn r1370000_a_claim_the_base_build_plays_as_before_fails_once_stage_2_ran() {
        let refactor = classified(&[], false, "ran");
        let fragment = named("refactor.json", &[], &["core-002"], false);
        assert_eq!(
            problems(&refactor, std::slice::from_ref(&fragment), &[]),
            vec![
                "pending/refactor.json claims \"core-002\" plays differently, but its games against the base build play as before (R1370000)"
                    .to_string()
            ]
        );
        assert!(
            problems(
                &classified(&[], false, "skipped"),
                std::slice::from_ref(&fragment),
                &[]
            )
            .is_empty()
        );
        assert!(
            problems(
                &refactor,
                std::slice::from_ref(&fragment),
                std::slice::from_ref(&fragment)
            )
            .is_empty()
        );
    }

    #[test]
    fn r1370000_a_rule_every_game_meets_is_claimed_exactly_when_stage_2_finds_one() {
        let rule = classified(&[], true, "ran");
        assert_eq!(problems(&rule, &[], &[]).len(), 1);
        assert!(problems(&rule, &[named("rule.json", &[], &[], true)], &[]).is_empty());
        let none = classified(&[], false, "ran");
        assert_eq!(
            problems(&none, &[named("rule.json", &[], &[], true)], &[]).len(),
            1
        );
    }

    #[test]
    fn r2529000_a_change_to_how_cards_look_is_claimed_exactly_when_one_happened() {
        let visual = |name: &str| NamedFragment {
            name: name.to_string(),
            fragment: PendingFragment {
                title: name.to_string(),
                visual: true,
                ..PendingFragment::default()
            },
        };
        let looks = Classification {
            kind: Kind::Cards,
            tier: Some(Tier::Micro),
            visual: true,
            ..classified(&[], false, "skipped")
        };
        assert_eq!(problems(&looks, &[], &[]).len(), 1);
        assert!(problems(&looks, &[visual("faces.json")], &[]).is_empty());
        let none = classified(&[], false, "skipped");
        assert_eq!(problems(&none, &[visual("faces.json")], &[]).len(), 1);
        assert!(problems(&none, &[visual("faces.json")], &[visual("faces.json")]).is_empty());
    }

    #[test]
    fn r8341012_a_restart_claims_no_play_and_no_game_refutes_it() {
        let restart = NamedFragment {
            name: "restart.json".to_string(),
            fragment: PendingFragment {
                title: "restart".to_string(),
                restarts: vec!["core-013".to_string()],
                ..PendingFragment::default()
            },
        };
        let unchanged = classified(&[], false, "ran");
        assert!(problems(&unchanged, std::slice::from_ref(&restart), &[]).is_empty());
        let changed = classified(&["core-013"], false, "ran");
        assert_eq!(
            problems(&changed, std::slice::from_ref(&restart), &[]),
            vec![
                "\"core-013\" plays differently, but no pending fragment claims it: add it to the fragment's --plays (`cargo jackioh patches \"<title>\" --plays core-013`), or its catalog change to --cards (R1370000)"
                    .to_string()
            ]
        );
    }

    #[test]
    fn r1370000_a_client_change_and_a_two_card_catalog_change_with_their_fragment_pass() {
        assert!(problems(&classified(&[], false, "skipped"), &[], &[]).is_empty());
        let two = classified(&["core-001", "core-002"], false, "skipped");
        let fragment = named("two.json", &["core-001", "core-002"], &[], false);
        assert!(problems(&two, &[fragment], &[]).is_empty());
    }

    /// #9187: an older fragment that rewords a card's token claims the card's family, not this change.
    #[test]
    fn r1370000_a_kept_script_s_card_is_claimed_by_a_fragment_the_change_adds() {
        let change = classified(&["core-002"], false, "ran");
        let older = named("wording.json", &["core-002-1"], &[], false);
        let base = std::slice::from_ref(&older);
        let rows = [("core-002", "fragment:mine"), ("core-007", "fragment:mine")];
        let found =
            |classification: &Classification, mine: NamedFragment, rows: &[(&'static str, &'static str)]| {
                let head = [mine, older.clone()];
                assert_eq!(problems(classification, &head, base), Vec::<String>::new());
                kept_script_problems(classification, &head, base, rows.iter().copied())
            };
        let silent = || named("mine.json", &[], &[], false);
        assert_eq!(
            found(&change, silent(), &rows),
            vec![
                "\"core-002\" plays differently and pending/mine.json keeps its old script, but no fragment this change adds claims it: add it to that fragment's `plays` (R1370000, R1366000)"
                    .to_string()
            ]
        );
        let none = Vec::<String>::new();
        assert_eq!(
            found(&change, named("mine.json", &[], &["core-002"], false), &rows),
            none
        );
        assert_eq!(
            found(&change, named("mine.json", &["core-002"], &[], false), &rows),
            none
        );
        // R4844000: a script no game of stage 2 reaches claims no play.
        assert_eq!(found(&classified(&[], false, "ran"), silent(), &rows), none);
        assert_eq!(
            found(&change, silent(), &[("core-002", "fragment:wording")]),
            none
        );
    }
}
