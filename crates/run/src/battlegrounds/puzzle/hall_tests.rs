//! §18.15, R9975000: every puzzle of Battlegrounds' Hall of Fame holds on the cards as they are, and the set covers
//! what it is for. A change to a card that breaks one repairs it in the same pull request.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_engine::wire::Keyword;

use super::super::content::{BG_TRIBES, BgContent, BgTribe};
use super::super::puzzle_tests::content;
use super::super::{BgAction, BgSeat};
use super::{
    BgHallIdea, BgHallPuzzle, BgPuzzle, BgSolveBudget, BgSolveEnd, SOLVER, bg_hall_of_fame, bg_puzzle_judge,
    bg_puzzle_solve, bg_puzzle_turn,
};
use crate::config::{
    BG_LANES, BG_PUZZLE_ANSWERS_MOST, BG_PUZZLE_DEAL_EASY, BG_PUZZLE_DEAL_HARD, BG_PUZZLE_DEAL_MEDIUM,
};
use crate::puzzle::{Tier, band};

const PUZZLES: usize = 20;
const EACH_IDEA: usize = 2;
const HEROES: usize = 6;
const NEW_CARDS: usize = 10;
const WITH_A_NEW_CARD: usize = 8;

/// The cards issues #9965 and #9966 added to the mode.
const SECOND_PASS: [&str; 27] = [
    "bg-prem-panther",
    "bg-lane-eater",
    "bg-grumpjaw",
    "bg-the-kraken",
    "bg-hired-shrimp",
    "bg-old-timer-catboy",
    "bg-make-a-wish-felinor",
    "bg-big-felinor",
    "bg-bad-luck-felinor",
    "bg-anchor",
    "bg-normalization-module",
    "bg-medina-outfitter",
    "bg-life-mage",
    "bg-tutorial-master",
    "bg-commander-of-the-guard",
    "bg-wrong-house-attacker",
    "bg-plagiarized-ouroboros-engine",
    "bg-plagiarized-social-engineer",
    "bg-anime-armor",
    "bg-paul-allens-ghost",
    "bg-jlockeeds-spacerace-propaganda",
    "bg-sacked",
    "bg-wormhole",
    "bg-kethspiracy",
    "bg-release-a-beast",
    "bg-one-trick",
    "bg-soul-mirror",
];

/// What to do about a puzzle that no longer holds.
const REPAIR: &str = "a change to the cards broke this puzzle: see it with `cargo jackioh puzzle bg-hall`, and write \
                      it again under its id in hall_of_fame.json (crates/run/README.md)";

fn solves(puzzle: &BgPuzzle, log: &[BgAction], content: &BgContent) -> bool {
    bg_puzzle_judge(puzzle, log, content)
        .unwrap_or_else(|refused| panic!("{REPAIR}: {refused}"))
        .solved
}

/// The stored answer solves, none is shorter and few are as short; no move at all and the tempting line miss.
fn holds(id: &str) {
    let content = content();
    let hall = bg_hall_of_fame(&content);
    let held = hall.iter().find(|held| held.id == id).expect("the puzzle");
    let puzzle = &held.puzzle;
    assert!(
        solves(puzzle, &held.solution, &content),
        "{id}: its answer misses. {REPAIR}"
    );
    assert!(
        !solves(puzzle, &[], &content),
        "{id}: no move at all solves it. {REPAIR}"
    );
    assert!(
        !solves(puzzle, &held.tempting, &content),
        "{id}: the tempting line solves it. {REPAIR}"
    );
    let report = bg_puzzle_solve(puzzle, &content, BgSolveBudget::default()).expect("a report");
    assert_eq!(report.end, BgSolveEnd::Solved, "{id}. {REPAIR}");
    assert_eq!(
        report.moves,
        Some(held.solution.len()),
        "{id}: an answer is shorter. {REPAIR}"
    );
    assert!(
        report.warbands <= BG_PUZZLE_ANSWERS_MOST,
        "{id}: {} warbands answer it. {REPAIR}",
        report.warbands
    );
}

macro_rules! each_puzzle_holds {
    ($($name:ident $id:literal;)*) => {
        $(#[test]
        fn $name() {
            holds($id);
        })*

        #[test]
        fn r9975000_every_puzzle_has_a_test_in_order() {
            let ids: Vec<String> = bg_hall_of_fame(&content()).into_iter().map(|held| held.id).collect();
            assert_eq!(ids, [$($id),*]);
            assert_eq!(ids.len(), PUZZLES);
        }
    };
}

each_puzzle_holds! {
    r9975000_bg_hof_01_holds "bg-hof-01";
    r9975000_bg_hof_02_holds "bg-hof-02";
    r9975000_bg_hof_03_holds "bg-hof-03";
    r9975000_bg_hof_04_holds "bg-hof-04";
    r9975000_bg_hof_05_holds "bg-hof-05";
    r9975000_bg_hof_06_holds "bg-hof-06";
    r9975000_bg_hof_07_holds "bg-hof-07";
    r9975000_bg_hof_08_holds "bg-hof-08";
    r9975000_bg_hof_09_holds "bg-hof-09";
    r9975000_bg_hof_10_holds "bg-hof-10";
    r9975000_bg_hof_11_holds "bg-hof-11";
    r9975000_bg_hof_12_holds "bg-hof-12";
    r9975000_bg_hof_13_holds "bg-hof-13";
    r9975000_bg_hof_14_holds "bg-hof-14";
    r9975000_bg_hof_15_holds "bg-hof-15";
    r9975000_bg_hof_16_holds "bg-hof-16";
    r9975000_bg_hof_17_holds "bg-hof-17";
    r9975000_bg_hof_18_holds "bg-hof-18";
    r9975000_bg_hof_19_holds "bg-hof-19";
    r9975000_bg_hof_20_holds "bg-hof-20";
}

/// The solver's side once `held`'s answer is played.
fn answered(held: &BgHallPuzzle, content: &BgContent) -> BgSeat {
    let mut state = bg_puzzle_turn(&held.puzzle, &held.solution, content).expect("a legal answer");
    state.seats.swap_remove(SOLVER)
}

/// Every card `held` shows or deals, by id.
fn cards(held: &BgHallPuzzle) -> BTreeSet<&str> {
    let position = &held.puzzle.position;
    let sides = [&position.solver, &position.enemy];
    let fielded = sides
        .into_iter()
        .flat_map(|side| side.board.iter().chain(&side.backrow).flatten());
    let shops = || std::iter::once(&position.shop).chain(&position.refreshes);
    let others = shops().flat_map(|shop| shop.spell.iter().chain(&shop.backrow));
    fielded
        .chain(&position.hand)
        .map(|card| &card.id)
        .chain(shops().flat_map(|shop| shop.units.iter().map(|unit| &unit.id)))
        .chain(others)
        .map(String::as_str)
        .collect()
}

#[test]
fn r9975000_the_set_covers_its_ideas_tribes_heroes_and_new_cards() {
    let content = content();
    let hall = bg_hall_of_fame(&content);
    let mut ideas: BTreeMap<BgHallIdea, usize> = BTreeMap::new();
    let mut tribes: Vec<BgTribe> = Vec::new();
    for held in &hall {
        *ideas.entry(held.turns_on).or_default() += 1;
        let own = answered(held, &content);
        for card in own.board.iter().chain(&own.backrow).flatten() {
            tribes.extend(
                content
                    .units
                    .get(&card.id)
                    .into_iter()
                    .flat_map(|unit| &unit.tribes),
            );
        }
    }
    for idea in [
        BgHallIdea::Order,
        BgHallIdea::Taunt,
        BgHallIdea::TripleHeld,
        BgHallIdea::SaleForFusion,
        BgHallIdea::Trap,
        BgHallIdea::SmallBeatsBig,
        BgHallIdea::HeroPower,
    ] {
        let of = ideas.get(&idea).copied().unwrap_or(0);
        assert!(of >= EACH_IDEA, "{idea:?} is the idea of {of}");
    }
    for tribe in BG_TRIBES {
        assert!(tribes.contains(&tribe), "no answer fields a {tribe:?}");
    }
    let heroes: BTreeSet<&str> = hall
        .iter()
        .map(|held| held.puzzle.position.solver.hero.as_str())
        .collect();
    assert!(heroes.len() >= HEROES, "{heroes:?}");
    for id in SECOND_PASS {
        let known = content.units.contains_key(id)
            || content.backrow.contains_key(id)
            || content.spells.contains_key(id);
        assert!(known, "{id}");
    }
    let new = |held| -> BTreeSet<&str> {
        cards(held)
            .into_iter()
            .filter(|id| SECOND_PASS.contains(id))
            .collect()
    };
    let seen: BTreeSet<&str> = hall.iter().flat_map(new).collect();
    assert!(seen.len() >= NEW_CARDS, "{seen:?}");
    let with = hall.iter().filter(|held| !new(held).is_empty()).count();
    assert!(with >= WITH_A_NEW_CARD, "{with}");
}

/// Each answer does what its puzzle is said to turn on.
#[test]
fn r9975000_each_answer_uses_its_idea() {
    let content = content();
    for held in bg_hall_of_fame(&content) {
        let id = &held.id;
        let own = answered(&held, &content);
        let started = bg_puzzle_turn(&held.puzzle, &[], &content)
            .expect("a position")
            .seats
            .swap_remove(SOLVER);
        let fused = |own: &BgSeat| {
            let fielded = own.board.iter().chain(&own.backrow).flatten();
            fielded.filter(|card| card.radiant).count()
        };
        let sells = held
            .solution
            .iter()
            .any(|action| matches!(action, BgAction::Sell { .. }));
        let uses = match held.turns_on {
            BgHallIdea::Order => {
                let moved =
                    |action: &BgAction| matches!(action, BgAction::Move { .. } | BgAction::Play { .. });
                held.solution.iter().all(moved)
            }
            BgHallIdea::Taunt => own.board.iter().flatten().any(|card| {
                let unit = &content.units[&card.id];
                let mut keywords = unit.keywords.iter().chain(&card.keywords);
                keywords.any(|keyword| *keyword == Keyword::Taunt)
            }),
            // A third copy is for sale, and the answer leaves it.
            BgHallIdea::TripleHeld => {
                let mut tempted =
                    bg_puzzle_turn(&held.puzzle, &held.tempting, &content).expect("a legal line");
                fused(&own) == fused(&started) && fused(&tempted.seats.swap_remove(SOLVER)) > fused(&started)
            }
            BgHallIdea::SaleForFusion => sells && fused(&own) > fused(&started),
            BgHallIdea::Trap => (0..BG_LANES).any(|at| {
                let set = own.backrow[at].as_ref();
                set.is_some_and(|card| {
                    content.backrow.contains_key(&card.id) && started.backrow[at].is_none()
                })
            }),
            // The Unit the answer plays is the smaller one.
            BgHallIdea::SmallBeatsBig => {
                let bought = |log: &[BgAction]| -> i32 {
                    let uids: Vec<u32> = log
                        .iter()
                        .filter_map(|action| match action {
                            BgAction::Buy { uid } => Some(*uid),
                            _ => None,
                        })
                        .collect();
                    let units = started.shop.units.iter().filter(|card| uids.contains(&card.uid));
                    units
                        .map(|card| {
                            let (attack, health) = content.units[&card.id].stats(card.radiant);
                            attack + health
                        })
                        .sum()
                };
                bought(&held.solution) < bought(&held.tempting)
            }
            BgHallIdea::HeroPower => held
                .solution
                .iter()
                .any(|action| matches!(action, BgAction::HeroPower { .. })),
        };
        assert!(uses, "{id} does not turn on {:?}", held.turns_on);
    }
}

#[test]
fn r9975000_tiers_and_ratings_climb() {
    let hall = bg_hall_of_fame(&content());
    let ratings: Vec<i32> = hall.iter().map(|held| held.rating).collect();
    assert!(ratings.is_sorted_by(|a, b| a < b), "{ratings:?}");
    for held in &hall {
        let (fewest, most) = match held.tier {
            Tier::Easy => BG_PUZZLE_DEAL_EASY.moves,
            Tier::Medium => BG_PUZZLE_DEAL_MEDIUM.moves,
            Tier::Hard => BG_PUZZLE_DEAL_HARD.moves,
            Tier::HallOfFame => panic!("{} has a tier of the card game's", held.id),
        };
        assert!((fewest..=most).contains(&held.solution.len()), "{}", held.id);
        let (low, high) = band(held.tier);
        assert!((low..high).contains(&held.rating), "{}", held.id);
    }
    let own = |of: fn(&BgHallPuzzle) -> &str| hall.iter().map(of).collect::<BTreeSet<&str>>().len();
    assert_eq!(own(|held| &held.title), PUZZLES);
    assert_eq!(own(|held| &held.hint), PUZZLES);
}

/// A hint that named a card or a number would have to be written again in every language with the puzzle.
#[test]
fn r9975000_a_title_and_a_hint_name_no_card_and_no_number() {
    let content = content();
    let units = content.units.values().map(|unit| &unit.name);
    let spells = content.spells.values().map(|spell| &spell.name);
    let names: Vec<&String> = units
        .chain(spells)
        .chain(content.backrow.values().map(|card| &card.name))
        .collect();
    for held in bg_hall_of_fame(&content) {
        for words in [&held.title, &held.hint] {
            assert!(
                !words.contains(|letter: char| letter.is_ascii_digit()),
                "{}: {words}",
                held.id
            );
            let named = names.iter().find(|name| words.contains(name.as_str()));
            assert_eq!(named, None, "{}: {words}", held.id);
        }
    }
}
