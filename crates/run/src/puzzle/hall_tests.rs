//! §17.14, R8365002: every Hall of Fame puzzle folded, and the ramp they make.

use std::collections::BTreeSet;

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::puzzle::build_puzzle_game;
use jackioh_engine::state::find_instance;
use jackioh_engine::wire::{ActionBody, CardDef, SetName};
use serde_json::Value;

use super::generate::submit_alone;
use super::lab::answer_of;
use super::*;
use crate::config::{EXTREME_LAB, SOLVER_NODES_EXTREME};

/// §17.14: the puzzles, and the last of the first ones.
const PUZZLES: usize = 20;
const OPENERS: usize = 5;
/// §17.14: the goals no entry has, as each tells the solver what to do.
const FORCED_GOALS: [GoalFamily; 2] = [GoalFamily::Mirror, GoalFamily::ReachHealth];
/// §17.14: the ratings of the first ones, and of the rest.
const OPENING_RATINGS: (i32, i32) = (1200, 1600);
const CLIMBING_RATINGS: (i32, i32) = (1700, 3000);
const EACH_GOAL: usize = 1;
const LEAN_ON_THE_BOX: usize = 5;
const SET_OFF_A_DEATH: usize = 10;
const FROM_THE_LAB: usize = 15;
/// R9689000: the first version whose puzzles for the lab's goals are the lab's.
const FIRST_LAB_VERSION: u32 = 8;

fn puzzle(id: &str) -> Puzzle {
    jackioh_cards::register_all();
    let mut found: Vec<Puzzle> = hall_of_fame()
        .into_iter()
        .map(|entry| entry.puzzle)
        .filter(|puzzle| puzzle.id == id)
        .collect();
    assert_eq!(found.len(), 1, "{id}");
    found.remove(0)
}

/// The stored line still solves `id` on its own catalog version. A rule or script change that breaks one
/// authors it again in the same pull request.
fn folds(id: &str) {
    let puzzle = puzzle(id);
    let stored = puzzle.solution.as_ref().expect("a stored solution");
    let verdict = judge(&puzzle, &stored.log);
    assert!(verdict.solved, "{id}: {verdict:?}");
    assert_eq!(
        verdict.final_hash.as_deref(),
        Some(stored.final_hash.as_str()),
        "{id}"
    );
}

macro_rules! each_puzzle_folds {
    ($($name:ident $id:literal;)*) => {
        $(#[test]
        fn $name() {
            folds($id);
        })*

        #[test]
        fn r8365002_every_puzzle_has_a_fold_test_in_order() {
            let ids: Vec<String> = hall_of_fame().into_iter().map(|entry| entry.puzzle.id).collect();
            assert_eq!(ids, [$($id),*]);
            assert_eq!(ids.len(), PUZZLES);
        }
    };
}

each_puzzle_folds! {
    r8365002_hof_01_folds "hof-01";
    r8365002_hof_02_folds "hof-02";
    r8365002_hof_03_folds "hof-03";
    r8365002_hof_04_folds "hof-04";
    r8365002_hof_05_folds "hof-05";
    r8365002_hof_06_folds "hof-06";
    r8365002_hof_07_folds "hof-07";
    r8365002_hof_08_folds "hof-08";
    r8365002_hof_09_folds "hof-09";
    r8365002_hof_10_folds "hof-10";
    r8365002_hof_11_folds "hof-11";
    r8365002_hof_12_folds "hof-12";
    r8365002_hof_13_folds "hof-13";
    r8365002_hof_14_folds "hof-14";
    r8365002_hof_15_folds "hof-15";
    r8365002_hof_16_folds "hof-16";
    r8365002_hof_17_folds "hof-17";
    r8365002_hof_18_folds "hof-18";
    r8365002_hof_19_folds "hof-19";
    r8365002_hof_20_folds "hof-20";
}

/// The cards the stored line plays, attacks with, activates or targets, as they stood at its start.
fn cards_used(puzzle: &Puzzle) -> Vec<&'static CardDef> {
    fn ids(value: &Value, into: &mut BTreeSet<String>) {
        match value {
            Value::String(text) => {
                into.insert(text.clone());
            }
            Value::Array(items) => items.iter().for_each(|item| ids(item, into)),
            Value::Object(map) => map.values().for_each(|item| ids(item, into)),
            _ => {}
        }
    }
    let start = build_puzzle_game(&puzzle.position, puzzle.goal.stop(puzzle.policy_version)).expect("builds");
    let log = &puzzle.solution.as_ref().expect("a stored solution").log;
    let mut named = BTreeSet::new();
    ids(&serde_json::to_value(log).expect("serializes"), &mut named);
    named
        .iter()
        .filter_map(|id| find_instance(&start, id))
        .filter_map(|card| registered_catalog().get(card.def_id.as_str()))
        .collect()
}

#[test]
fn r8365002_the_ramp_the_goals_and_the_cards_are_as_the_spec_says() {
    jackioh_cards::register_all();
    let hall = hall_of_fame();
    let ratings: Vec<i32> = hall.iter().map(|entry| entry.puzzle.rating).collect();
    assert!(ratings.is_sorted(), "{ratings:?}");
    for (at, rating) in ratings.iter().enumerate() {
        let (low, high) = if at < OPENERS {
            OPENING_RATINGS
        } else {
            CLIMBING_RATINGS
        };
        assert!(
            (low..=high).contains(rating),
            "#{} is rated {rating}, outside {low} to {high}",
            at + 1
        );
    }
    let titles: BTreeSet<&str> = hall.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles.len(), PUZZLES, "every title is its own");
    for family in GoalFamily::ALL {
        let of = hall
            .iter()
            .filter(|entry| GoalFamily::of(entry.puzzle.goal) == family)
            .count();
        if FORCED_GOALS.contains(&family) {
            assert_eq!(of, 0, "{} is the goal of {of}", family.name());
        } else {
            assert!(of >= EACH_GOAL, "{} is the goal of {of}", family.name());
        }
    }
    let holding = |wanted: fn(&CardDef) -> bool| {
        hall.iter()
            .filter(|entry| cards_used(&entry.puzzle).into_iter().any(wanted))
            .count()
    };
    let boxed = holding(|def| def.set == SetName::PuzzleBox);
    assert!(boxed >= LEAN_ON_THE_BOX, "{boxed} use a Puzzle Box card");
    let deadly = holding(|def| def.base.text.contains("Death:"));
    assert!(deadly >= SET_OFF_A_DEATH, "{deadly} use a card with a Death");
    for entry in &hall {
        assert_eq!(entry.puzzle.tier, Tier::HallOfFame);
        assert_eq!(entry.puzzle.policy_version, PuzzlePolicy::V1);
    }
}

#[test]
fn r8367002_no_puzzle_is_solved_by_submit_alone() {
    jackioh_cards::register_all();
    for entry in hall_of_fame() {
        let puzzle = &entry.puzzle;
        assert_eq!(
            submit_alone(&puzzle.position, puzzle.goal),
            Ok(false),
            "{}",
            puzzle.id
        );
    }
}

/// R9689000: a lab puzzle's stored line is as short as any answer to it, by a finished walk of its turn.
#[test]
fn r8365002_r9689000_no_answer_to_a_lab_puzzle_is_shorter_than_the_stored_one() {
    jackioh_cards::register_all();
    let hall = hall_of_fame();
    let labs = hall
        .iter()
        .map(|entry| &entry.puzzle)
        .filter(|puzzle| puzzle.generator_version >= FIRST_LAB_VERSION);
    let mut seen = 0;
    for puzzle in labs {
        let walked = under_version(&puzzle.catalog_version, || {
            answer_of(&puzzle.position, puzzle.goal, EXTREME_LAB.size.proof)
        });
        let answer = walked
            .unwrap_or_else(|refused| panic!("{}: {refused}", puzzle.id))
            .expect("a finished walk");
        let log = &puzzle.solution.as_ref().expect("a stored solution").log;
        let made = log
            .iter()
            .filter(|action| action.body != ActionBody::EndTurn)
            .count();
        assert_eq!(answer.moves as usize, made, "{}", puzzle.id);
        seen += 1;
    }
    assert!(seen >= FROM_THE_LAB, "{seen} are the lab's");
}

#[test]
#[ignore = "daily: finished searches, two minutes together; the twenty folds that r8365002_every_puzzle_has_a_fold_test_in_order counts hold every stored line per pull request"]
fn r8365002_every_solver_puzzle_has_one_answer() {
    jackioh_cards::register_all();
    for entry in hall_of_fame() {
        let id = &entry.puzzle.id;
        let puzzle = &entry.puzzle;
        if puzzle.generator_version >= FIRST_LAB_VERSION {
            continue;
        }
        // R767000: under the catalog it was made on.
        let report = under_version(&puzzle.catalog_version, || {
            solve_bounded(
                &puzzle.position,
                puzzle.goal,
                puzzle.policy_version,
                2,
                SOLVER_NODES_EXTREME,
            )
        })
        .unwrap_or_else(|refused| panic!("{id}: {refused}"))
        .expect("the position builds");
        assert!(report.finished, "{id}: {report:?}");
        let goal = report.goal.expect("a goal report");
        assert!(
            goal.solutions.len() == 1 && !goal.more && !goal.drew_rng,
            "{id}: {goal:?}"
        );
    }
}
