//! §17.6, R8354003: the serve check over hand-built puzzles, one of them on a carried catalog version.

use super::*;
use crate::config::SOLVER_NODES_EASY;
use jackioh_engine::catalog::{catalog_version, registered_catalog};
use jackioh_engine::wire::{ActionBody, CardDef, CardType, ReplayRefusal};
use serde_json::json;

/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";

fn puzzle_on(version: &str, attacker: &str, health: i32) -> Puzzle {
    jackioh_cards::register_all();
    Puzzle {
        id: format!("serve-{attacker}"),
        catalog_version: version.to_string(),
        generator_version: crate::config::PUZZLE_GENERATOR_VERSION,
        policy_version: PuzzlePolicy::V1,
        tier: Tier::Easy,
        goal: Goal::Lethal,
        position: serde_json::from_value(json!({
            "seed": "r8354003-serve", "turn": 9, "active": "p1",
            "p1": { "field": [attacker] },
            "p2": { "health": health },
        }))
        .expect("a position"),
        rating: 500,
        solution: None,
    }
}

/// The puzzle with the solver's first winning line stored as its solution.
fn solved(mut puzzle: Puzzle) -> Puzzle {
    let report = solve_puzzle(&puzzle, SOLVER_NODES_EASY).expect("the position builds");
    let line = report.goal.and_then(|goal| goal.line).expect("a winning line");
    let verdict = judge(&puzzle, &line);
    assert!(verdict.solved, "{verdict:?}");
    puzzle.solution = Some(PuzzleSolution {
        log: line,
        final_hash: verdict.final_hash.expect("a hash"),
    });
    puzzle
}

fn release_order() -> Vec<&'static str> {
    jackioh_cards::shipped_versions()
}

fn own() -> Puzzle {
    jackioh_cards::register_all();
    solved(puzzle_on(catalog_version(), VANILLA, 4))
}

fn stored_hash(puzzle: &Puzzle) -> String {
    puzzle.solution.as_ref().expect("a solution").final_hash.clone()
}

#[test]
fn r8354003_the_stored_solution_is_ok_with_its_hash() {
    let puzzle = own();
    let order = release_order();
    assert_eq!(
        revalidate(&puzzle, catalog_version(), &order),
        ServeCheck::Ok {
            final_hash: stored_hash(&puzzle)
        }
    );
}

#[test]
fn r8354003_a_tampered_solution_is_retired() {
    let mut puzzle = own();
    let order = release_order();
    // The attack dropped: End Turn alone submits a turn that leaves the enemy hero standing.
    if let Some(solution) = puzzle.solution.as_mut() {
        solution
            .log
            .retain(|action| matches!(action.body, ActionBody::EndTurn));
    }
    match revalidate(&puzzle, catalog_version(), &order) {
        ServeCheck::Retired { reason, .. } => assert_eq!(reason, ReplayRefusal::RulesChanged),
        other => panic!("{other:?}"),
    }
    puzzle.solution = None;
    match revalidate(&puzzle, catalog_version(), &order) {
        ServeCheck::Retired { reason, .. } => assert_eq!(reason, ReplayRefusal::RulesChanged),
        other => panic!("{other:?}"),
    }
}

#[test]
fn r8354003_a_changed_hash_with_the_goal_met_is_ok_with_the_new_hash() {
    let mut puzzle = own();
    let order = release_order();
    let now = stored_hash(&puzzle);
    // As if a rule change since moved the hash its solution reaches while still solving it.
    if let Some(solution) = puzzle.solution.as_mut() {
        solution.final_hash = "a hash from an older build".to_string();
    }
    match revalidate(&puzzle, catalog_version(), &order) {
        ServeCheck::Ok { final_hash } => {
            assert_eq!(final_hash, now);
            assert_ne!(final_hash, stored_hash(&puzzle), "the new hash is to store");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn r8354003_a_version_not_carried_is_retired() {
    let order = release_order();
    let mut unknown = own();
    unknown.catalog_version = "v0.0.0-never-shipped".to_string();
    match revalidate(&unknown, catalog_version(), &order) {
        ServeCheck::Retired { reason, .. } => assert_eq!(reason, ReplayRefusal::EarlierPatch),
        other => panic!("{other:?}"),
    }
    // A carried version older than the oldest the browser's module carries.
    let carried = jackioh_cards::carried_versions();
    let (older, newer) = (carried[0], carried[carried.len() - 1]);
    let mut old = own();
    old.catalog_version = older.to_string();
    match revalidate(&old, newer, &order) {
        ServeCheck::Retired { reason, .. } => assert_eq!(reason, ReplayRefusal::EarlierPatch),
        other => panic!("{other:?}"),
    }
}

/// Units whose Attack a later version patched, each with the newest carried version holding it at another
/// Attack than the build's: that version, the card then and the card now.
fn patched_units() -> Vec<(&'static str, CardDef, CardDef)> {
    let attacks = |def: &CardDef| def.type_ == CardType::Unit && def.base.attack.unwrap_or(0) > 0;
    let carried = jackioh_cards::carried_versions();
    let mut found = Vec::new();
    for now in registered_catalog()
        .values()
        .filter(|def| !def.token && attacks(def))
    {
        for (_, last) in jackioh_cards::card_eras(&now.id).into_iter().rev() {
            let Some(shipped) = jackioh_cards::shipped_catalog(last) else {
                continue;
            };
            if let Some(then) = shipped.defs().get(&now.id)
                && attacks(then)
                && then.base.attack != now.base.attack
                && carried.contains(&last)
            {
                found.push((last, then.clone(), now.clone()));
                break;
            }
        }
    }
    found
}

#[test]
fn r8354003_a_patched_card_still_folds_under_its_carried_version() {
    jackioh_cards::register_all();
    let order = release_order();
    let mut proven = None;
    for (version, then, now) in patched_units() {
        let attack = then.base.attack.unwrap_or(0);
        let puzzle = puzzle_on(version, &then.id, attack);
        // A Unit that cannot win alone by its attack (text that stops it, or Charge-less rules) is passed over.
        let Some(line) = solve_puzzle(&puzzle, SOLVER_NODES_EASY)
            .ok()
            .and_then(|report| report.goal)
            .and_then(|goal| goal.line)
        else {
            continue;
        };
        let verdict = judge(&puzzle, &line);
        let Some(hash) = verdict.final_hash.filter(|_| verdict.solved) else {
            continue;
        };
        let mut today = puzzle.clone();
        today.catalog_version = catalog_version().to_string();
        if judge(&today, &line).final_hash.as_deref() == Some(hash.as_str()) {
            continue;
        }
        let mut stored = puzzle;
        stored.solution = Some(PuzzleSolution {
            log: line,
            final_hash: hash.clone(),
        });
        assert_eq!(
            revalidate(&stored, version, &order),
            ServeCheck::Ok { final_hash: hash },
            "{} on {version} (Attack {attack}, {:?} now) folds under its own version",
            then.id,
            now.base.attack
        );
        proven = Some(then.id);
        break;
    }
    assert!(
        proven.is_some(),
        "no patched Unit's puzzle folds differently under its carried version"
    );
}
