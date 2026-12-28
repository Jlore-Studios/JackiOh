//! R9983013, R9983014: what a lab puzzle is about, the shelf it draws from, and the coin it is never won by.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_engine::config::PERCENT;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::CardType;

use super::super::Goal;
use super::board::{Aim, Board, ENEMY, Move, OWN};
use super::deal::{Dealer, position};
use super::kit::Kit;
use super::search::{Stopped, Walk};
use super::theme::{Shelf, Theme};
use crate::config::{EASY_LAB, LabProfile, PUZZLE_LAB_LOCKS, PUZZLE_LAB_SHARE_MAX};

const DOUBLE_OR_NOTHING: &str = "puzzlebox-028";
const WEIGHTED_COIN: &str = "puzzlebox-027";
const MR_VANILLA: &str = "core-008";
/// The shelves counted, and the most of a hundred of them one card may be on.
const SHELVES: usize = 700;
const SHELF_SHARE_MAX: usize = 60;
/// The seeds each goal has in the quick sweep.
const QUICK_SEEDS: usize = 50;
/// The climbs a theme gets to make its Easy puzzle.
const CLIMBS: usize = 20_000;

fn kit() -> Kit {
    jackioh_cards::register_all();
    Kit::new().expect("the kit reads the catalog")
}

#[test]
fn r9983013_every_card_of_the_kit_is_on_some_shelves_and_none_is_on_nearly_all() {
    let kit = kit();
    for goal in [Goal::Lethal, Goal::ClearBoard, Goal::ClearAll] {
        let mut rng = Rng::new("r9983013-shelves", 0);
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for _ in 0..SHELVES {
            let theme = Theme::drawn(&mut rng, goal);
            for piece in Shelf::new(&kit, goal, theme, &mut rng).cards() {
                *seen.entry(kit.piece(piece).id).or_default() += 1;
            }
        }
        for (_, piece) in kit.all() {
            // The Rush Token is Corpse Recycler's, and Coda Aeterna is Win's (R9983015).
            if piece.kind == CardType::Unit && (piece.token || Theme::Terminus.owns(piece)) {
                continue;
            }
            let on = seen.get(piece.id).copied().unwrap_or(0) * 100 / SHELVES;
            assert!(
                (1..=SHELF_SHARE_MAX).contains(&on),
                "{goal:?}: {} is on {on}%",
                piece.id
            );
        }
    }
}

/// The puzzles made by seeds that give up soon, of every goal, as many of each. The daily
/// `r9983013_no_card_is_in_more_than_a_third_of_the_puzzles` sweeps the tiers' own.
#[test]
fn r9983013_no_card_is_in_more_than_a_third_of_a_quick_sweep() {
    const QUICK: LabProfile = LabProfile {
        positions: 400_000,
        ..EASY_LAB
    };
    let kit = kit();
    let (mut puzzles, mut held) = (0, BTreeMap::new());
    for goal in [Goal::Lethal, Goal::ClearBoard, Goal::ClearAll] {
        for seed in 0..QUICK_SEEDS {
            let mut rng = Rng::new(&format!("r9983013-{goal:?}-{seed}"), 0);
            let mut dealer = Dealer::new(&kit, goal, &QUICK);
            while dealer.deals_on() {
                if let Ok(found) = dealer.candidate(&mut rng) {
                    puzzles += 1;
                    for piece in found.board.pieces().collect::<BTreeSet<u8>>() {
                        *held.entry(kit.piece(piece).id).or_insert(0) += 1;
                    }
                    break;
                }
            }
        }
    }
    assert!(puzzles >= QUICK_SEEDS, "{puzzles}");
    let most = held.iter().max_by_key(|(_, count)| **count).expect("a card");
    assert!(
        most.1 * PERCENT as usize <= PUZZLE_LAB_SHARE_MAX * puzzles,
        "{most:?} of {puzzles}"
    );
}

/// An Easy Lethal about each theme: it is on the board, and the answer turns on it.
#[test]
fn r9983013_a_puzzle_is_about_its_theme_and_the_answer_turns_on_it() {
    let kit = kit();
    for theme in Theme::ALL {
        let mut rng = Rng::new(&format!("r9983013-{theme:?}"), 0);
        let mut dealer = Dealer::new(&kit, Goal::Lethal, &EASY_LAB);
        let found = (0..CLIMBS)
            .find_map(|_| {
                let shelf = Shelf::new(&kit, Goal::Lethal, theme, &mut rng);
                let found = dealer.climb(theme, &shelf, &mut rng)?;
                (found.meets(&EASY_LAB.target) && dealer.holds(theme, &found)).then_some(found)
            })
            .unwrap_or_else(|| panic!("no Easy puzzle about {theme:?}"));
        assert!(theme.stands(&kit, &found.board), "{theme:?}");
        let Some(bare) = theme.stripped(&kit, &found.board) else {
            assert_eq!(theme, Theme::Deaths);
            continue;
        };
        assert!(!theme.stands(&kit, &bare), "{theme:?}");
        let answer = Walk::proof(&kit, Goal::Lethal, EASY_LAB.size.proof).look(&bare);
        assert!(
            answer.is_ok_and(|bare| !bare.wins() || bare.moves != found.entry.moves),
            "{theme:?}: {answer:?}"
        );
        let locked = position(&kit, &found.board, "r9983013");
        let locks: usize = [&locked.p1, &locked.p2]
            .into_iter()
            .flat_map(|side| [&side.locked_units, &side.locked_backrow])
            .flatten()
            .map(Vec::len)
            .sum();
        assert_eq!(locks, found.board.locks());
        if theme == Theme::Locks {
            assert!(
                (PUZZLE_LAB_LOCKS.0..=PUZZLE_LAB_LOCKS.1).contains(&locks),
                "{locks}"
            );
        }
    }
}

/// A 4/4 that may attack, a Double or Nothing to play on it, and an enemy hero with `health`.
fn coin_board(kit: &Kit, health: i32) -> Board {
    let piece = |id: &str| kit.find(id).expect("a card of the kit");
    let mut board = Board::empty(kit.piece(piece(DOUBLE_OR_NOTHING)).cost, [1, health]);
    assert!(board.place(OWN, 0, true, kit.standing(piece(MR_VANILLA), false)));
    board.hold(piece(DOUBLE_OR_NOTHING));
    board
}

#[test]
fn r9983014_a_board_a_coin_could_win_is_dropped_and_a_weighted_one_is_played() {
    let kit = kit();
    let look = |board: &Board| Walk::proof(&kit, Goal::Lethal, EASY_LAB.size.proof).look(board);
    // Heads makes it an 8/8, which takes 8; nothing takes 9.
    assert_eq!(look(&coin_board(&kit, 8)), Err(Stopped::Gamble));
    assert!(look(&coin_board(&kit, 9)).is_ok_and(|entry| !entry.wins()));
    // A Weighted Coin lands its first coin heads, on either side of the table.
    for side in [OWN, ENEMY] {
        let mut board = coin_board(&kit, 8);
        let coin = kit.find(WEIGHTED_COIN).expect("a card of the kit");
        assert!(board.place(side, 0, false, kit.standing(coin, false)));
        assert!(look(&board).is_ok_and(|entry| entry.wins() && entry.moves == 2));
        let line = Walk::proof(&kit, Goal::Lethal, EASY_LAB.size.proof).line(&board);
        assert!(
            matches!(
                line[0],
                Move::Play {
                    at: Aim::Unit(0, 0),
                    ..
                }
            ),
            "{line:?}"
        );
    }
}
