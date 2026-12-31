//! R9972000: the Battlegrounds solver.

use std::collections::BTreeMap;

use serde_json::json;

use super::super::content::BgContent;
use super::super::puzzle_tests::{
    COIN, GARGANTUAR, KRUL, OGRE, WHELP, card, content, position, puzzle_on, shop, side,
};
use super::solve::Walk;
use super::{
    BgPuzzleFind, BgPuzzleGoal, BgPuzzlePosition, BgPuzzleSide, BgSolveBudget, BgSolveEnd, BgSolveReport,
    Turn, bg_puzzle_judge, bg_puzzle_solve,
};

/// Round 6, a Tier 5 tavern: `own` against `theirs`, with `gold` to spend on what `shown` offers.
pub(super) fn at(gold: i32, own: &[&str], theirs: &[&str], shown: &[&str]) -> BgPuzzlePosition {
    BgPuzzlePosition {
        gold,
        solver: side(5, own),
        enemy: side(5, theirs),
        shop: shop(shown),
        ..position()
    }
}

fn solved(content: &BgContent, position: &BgPuzzlePosition, goal: BgPuzzleGoal) -> BgSolveReport {
    let puzzle = puzzle_on(content, position.clone(), goal);
    let report = bg_puzzle_solve(&puzzle, content, BgSolveBudget::default()).expect("a report");
    for answer in &report.answers {
        assert_eq!(Some(answer.log.len()), report.moves);
        let verdict = bg_puzzle_judge(&puzzle, &answer.log, content).expect("a verdict");
        assert!(verdict.solved, "{:?}: {}", answer.log, verdict.reason);
    }
    report
}

#[test]
fn r9972000_the_solver_finds_the_shortest_answer() {
    let content = content();
    let win = BgPuzzleGoal::Win;
    let refreshed = BgPuzzlePosition {
        refreshes: vec![shop(&[KRUL])],
        ..at(3, &[WHELP], &[OGRE], &[])
    };
    let cases = [
        // Nothing to do.
        (at(0, &[KRUL], &[WHELP], &[]), win, 0),
        // Buy and play.
        (at(3, &[], &[OGRE], &[KRUL]), win, 2),
        // A gold short: a sale first.
        (at(2, &[WHELP], &[OGRE], &[KRUL]), win, 3),
        // The same behind a refresh.
        (refreshed, win, 4),
        // Both of them, to have two left.
        (
            at(6, &[], &[WHELP], &[KRUL, GARGANTUAR]),
            BgPuzzleGoal::WinWith { units: 2 },
            4,
        ),
        // A hero that lives through the loss has nothing to do either.
        (at(0, &[WHELP], &[KRUL], &[]), BgPuzzleGoal::Survive, 0),
    ];
    for (position, goal, moves) in cases {
        let report = solved(&content, &position, goal);
        assert_eq!(report.end, BgSolveEnd::Solved, "{moves}: {report:?}");
        assert_eq!((report.moves, report.walked), (Some(moves), moves), "{report:?}");
        assert!(!report.answers.is_empty());
    }
}

#[test]
fn r9972000_what_the_goal_forbids_is_no_answer() {
    let content = content();
    let position = BgPuzzlePosition {
        refreshes: vec![shop(&[KRUL])],
        ..at(4, &[], &[OGRE], &[])
    };
    assert_eq!(solved(&content, &position, BgPuzzleGoal::Win).moves, Some(3));
    let without = BgPuzzleGoal::WinWithout {
        tier_up: false,
        refresh: true,
    };
    let report = solved(&content, &position, without);
    assert_eq!(
        (report.end, report.moves),
        (BgSolveEnd::NoAnswer, None),
        "{report:?}"
    );
}

#[test]
fn r9972000_moves_that_lead_to_the_same_warband_count_once() {
    let content = content();
    // Two buys and two plays in any order, on any two of five lanes.
    let position = at(6, &[], &[WHELP], &[KRUL, GARGANTUAR]);
    let report = solved(&content, &position, BgPuzzleGoal::WinWith { units: 2 });
    assert_eq!((report.moves, report.warbands), (Some(4), 1), "{report:?}");
    assert_eq!(report.answers[0].arrangements, 5 * 4);
}

/// By warband, the moves of the first layer it ends.
fn reached(mut walk: Walk<'_>, moves: usize) -> BTreeMap<String, usize> {
    let mut reached = BTreeMap::new();
    for depth in 0..=moves {
        for ending in walk.deepen(u64::MAX) {
            reached.entry(json!(ending.warband).to_string()).or_insert(depth);
        }
    }
    reached
}

#[test]
fn r9972000_the_key_loses_no_answer() {
    let content = content();
    // A set to complete with its find, a Coin, and a hand whose first Unit fights too.
    let triple = BgPuzzlePosition {
        hand: vec![card(WHELP), card(COIN)],
        finds: vec![BgPuzzleFind {
            tier: 6,
            options: vec!["bg-siva-2".into()],
        }],
        ..at(3, &[WHELP], &[OGRE], &[WHELP])
    };
    let bunk = BgPuzzlePosition {
        solver: BgPuzzleSide {
            augments: vec!["bg-aug-bunk-bed".into()],
            ..side(5, &[WHELP])
        },
        hand: vec![card(OGRE)],
        ..at(6, &[], &[OGRE], &[KRUL, GARGANTUAR])
    };
    for (position, moves) in [
        (triple, 3),
        (bunk, 3),
        (at(4, &[WHELP, OGRE], &[KRUL], &[WHELP]), 3),
    ] {
        let puzzle = puzzle_on(&content, position, BgPuzzleGoal::Win);
        let turn = Turn::open(&puzzle, &content).expect("it opens");
        let merged = reached(Walk::new(&turn, BgPuzzleGoal::Win), moves);
        let all = reached(Walk::unmerged(&turn, BgPuzzleGoal::Win), moves);
        assert!(all.len() > 10, "{}", all.len());
        assert_eq!(merged, all);
    }
}

#[test]
fn r9972000_no_answer_is_told_from_none_within_the_budget() {
    let content = content();
    // One Whelp to move about, and nothing to buy.
    let puzzle = puzzle_on(&content, at(0, &[WHELP], &[KRUL], &[]), BgPuzzleGoal::Win);
    let whole = BgSolveBudget::default();
    let within = |budget| {
        let report = bg_puzzle_solve(&puzzle, &content, budget).expect("a report");
        assert_eq!((report.moves, report.warbands), (None, 0), "{report:?}");
        report
    };
    let report = within(whole);
    assert_eq!(report.end, BgSolveEnd::NoAnswer, "{report:?}");
    // As many moves as the turn has layers walk it whole, and one fewer do not.
    let deep = report.walked;
    assert_eq!(within(BgSolveBudget { moves: deep, ..whole }), report);
    let short = BgSolveBudget {
        moves: deep - 1,
        ..whole
    };
    assert_eq!(within(short).end, BgSolveEnd::Moves);
    let report = within(BgSolveBudget { moves: 1, ..whole });
    assert_eq!((report.end, report.walked), (BgSolveEnd::Moves, 1), "{report:?}");
    let report = within(BgSolveBudget { steps: 3, ..whole });
    assert_eq!((report.end, report.walked), (BgSolveEnd::Steps, 0), "{report:?}");
    assert_eq!(report.steps, 3);
    let report = within(BgSolveBudget { fights: 1, ..whole });
    assert_eq!((report.end, report.walked), (BgSolveEnd::Fights, 0), "{report:?}");
    assert_eq!(report.fights, 1);
}
