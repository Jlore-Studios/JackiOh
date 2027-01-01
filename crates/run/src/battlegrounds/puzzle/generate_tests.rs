//! R9972001 to R9972003: the Battlegrounds generator, what makes a puzzle good, and its tiers.

use std::sync::LazyLock;

use super::super::content::BgContent;
use super::super::puzzle_tests::{GARGANTUAR, KRUL, OGRE, WHELP, card, content, play, puzzle_on, row};
use super::super::{BgAction, bg_puzzle_judge, bg_puzzle_solve};
use super::generate::{BgPuzzleProof, deal_of, rating};
use super::lessons::{BgLessonKind, BgPuzzleLesson, Trial, bots_turn};
use super::solve::{Bout, Walk};
use super::solve_tests::at;
use super::{
    BgGenerated, BgPuzzleCard, BgPuzzleGoal, BgPuzzlePosition, BgPuzzleShop, BgSolveBudget, BgSolveEnd, Turn,
    bg_position_seeds, bg_puzzle_generate, bg_puzzle_told,
};
use crate::config::BG_PUZZLE_ANSWERS_MOST;
use crate::puzzle::{Tier, band};

/// Seeds that find a puzzle soon, by tier.
const SEEDS: [(Tier, &str); 5] = [
    (Tier::Easy, "s-3"),
    (Tier::Easy, "s-6"),
    (Tier::Medium, "s-4"),
    (Tier::Medium, "s-8"),
    (Tier::Hard, "h-2"),
];

/// Each made once for all the tests that read them.
static MADE: LazyLock<Vec<BgGenerated>> = LazyLock::new(|| {
    let content = content();
    let made = SEEDS.iter().map(|(tier, seed)| {
        let made = bg_puzzle_generate(seed, *tier, &content);
        made.unwrap_or_else(|refused| panic!("{tier:?} {seed}: {refused:?}"))
    });
    made.collect()
});

#[test]
fn r9972001_every_generated_puzzle_is_solved_by_its_answer() {
    let content = content();
    for made in MADE.iter() {
        let verdict = bg_puzzle_judge(&made.puzzle, &made.solution, &content).expect("a verdict");
        assert!(verdict.solved, "{}: {}", made.seed, verdict.reason);
        let told = bg_puzzle_told(&made.puzzle, &made.solution, &content).expect("a log it takes");
        assert_eq!(told, made.told);
        assert!(told.iter().all(|words| !words.is_empty()), "{told:?}");
    }
}

#[test]
fn r9972001_a_seed_makes_the_same_puzzle_every_time() {
    let content = content();
    for tier in [Tier::Easy, Tier::Medium, Tier::Hard] {
        let first = MADE.iter().find(|made| made.tier == tier).expect("one of each");
        let again = bg_puzzle_generate(&first.seed, tier, &content).expect("it made one before");
        assert_eq!(*first, again);
    }
    let refused = bg_puzzle_generate("s", Tier::HallOfFame, &content).expect_err("people choose those");
    assert_eq!(refused.lobbies, 0);
}

/// What a client is sent is the same whatever seed made it, so it cannot tell the seed.
#[test]
fn r9973002_a_generated_puzzle_never_names_its_seed() {
    for made in MADE.iter() {
        assert_eq!(made.puzzle.seeds, bg_position_seeds(&made.puzzle.position));
        let sent = serde_json::to_string(&made.puzzle).expect("json");
        assert!(!sent.contains(&made.seed), "{}: {sent}", made.seed);
    }
}

#[test]
fn r9972001_only_cards_of_the_mode_are_dealt() {
    let content = content();
    for made in MADE.iter() {
        let BgPuzzlePosition {
            solver,
            enemy,
            hand,
            shop,
            refreshes,
            finds,
            ..
        } = &made.puzzle.position;
        for side in [solver, enemy] {
            assert!(content.heroes.contains_key(&side.hero), "{}", side.hero);
            let mut held = side.augments.iter();
            assert!(held.all(|id| content.augments.contains_key(id)));
            let cards = side.board.iter().chain(&side.backrow).flatten();
            for card in cards.chain(hand) {
                let known = content.units.contains_key(&card.id)
                    || content.backrow.contains_key(&card.id)
                    || content.spells.contains_key(&card.id);
                assert!(known, "{}", card.id);
            }
        }
        for BgPuzzleShop {
            units,
            spell,
            backrow,
        } in std::iter::once(shop).chain(refreshes)
        {
            for shown in units {
                let unit = &content.units[&shown.id];
                assert!(!unit.token && unit.tier <= solver.tier + 1, "{}", shown.id);
            }
            if let Some(id) = spell {
                assert!(!content.spells[id].token && content.spells[id].tier <= solver.tier);
            }
            if let Some(id) = backrow {
                assert!(content.backrow[id].tier <= solver.tier);
            }
        }
        for find in finds {
            for id in &find.options {
                let unit = &content.units[id];
                assert!(!unit.token && unit.tier == find.tier, "{id}");
            }
        }
    }
}

/// Runs `run` on the turn of `position`, to be won with `least` Units left.
fn tried<T>(
    content: &BgContent,
    position: BgPuzzlePosition,
    least: usize,
    run: impl FnOnce(&mut Trial<'_, '_>) -> T,
) -> T {
    let puzzle = puzzle_on(content, position, BgPuzzleGoal::WinWith { units: least });
    let start = Turn::open(&puzzle, content).expect("it opens");
    let mut bout = Bout::new(content, start.fielded().p2, &puzzle.seeds);
    run(&mut Trial {
        content,
        start: &start,
        bout: &mut bout,
        least,
    })
}

#[test]
fn r9972002_the_obvious_plays_fail() {
    let content = content();
    for made in MADE.iter() {
        let start = Turn::open(&made.puzzle, &content).expect("it opens");
        let mut bout = Bout::new(&content, start.fielded().p2, &made.puzzle.seeds);
        let least = match made.puzzle.goal {
            BgPuzzleGoal::WinWith { units } => units,
            _ => 1,
        };
        let bot = made.tier != Tier::Easy;
        let mut trial = Trial {
            content: &content,
            start: &start,
            bout: &mut bout,
            least,
        };
        assert!(!trial.is_obvious(bot), "{}", made.seed);
        let logs = [Vec::new(), bots_turn(&start)];
        for log in &logs[..=usize::from(bot)] {
            let verdict = bg_puzzle_judge(&made.puzzle, log, &content).expect("a verdict");
            assert!(!verdict.solved, "{}: {log:?}", made.seed);
        }
        assert!(made.proof.warbands <= BG_PUZZLE_ANSWERS_MOST);
        assert!(!made.lessons.is_empty() && made.why.contains(&made.lessons[0].why));
    }
    // One that is solved by no move at all, by the strongest Unit, by the bot alone, and by none of them.
    let cases = [
        (at(0, &[KRUL], &[WHELP], &[]), 1, true, true),
        (at(3, &[], &[OGRE], &[KRUL, WHELP]), 1, true, true),
        (at(6, &[], &[WHELP], &[KRUL, GARGANTUAR]), 2, false, true),
        (at(2, &[WHELP], &[OGRE], &[KRUL]), 2, false, false),
    ];
    for (position, least, plain, bot) in cases {
        let found =
            [false, true].map(|bot| tried(&content, position.clone(), least, |trial| trial.is_obvious(bot)));
        assert_eq!(found, [plain, bot], "{position:?}");
    }
}

#[test]
fn r9972002_the_strongest_unit_takes_the_weakest_ones_lane() {
    let content = content();
    let small = "bg-ultralight-chassis";
    // Two gold and a sale buy Krul, the strongest; every lane is taken.
    let full = at(
        2,
        &[WHELP, small, "bg-more-padding", OGRE, GARGANTUAR],
        &[KRUL],
        &[WHELP, KRUL],
    );
    let (sold, krul) = (uid(&content, &full, small), uid(&content, &full, KRUL));
    let log = vec![
        BgAction::Sell { uid: sold },
        BgAction::Buy { uid: krul },
        play(krul, 2),
    ];
    let logs = tried(&content, full, 1, |trial| trial.strongest_bought());
    assert!(logs.contains(&log), "{logs:?}");
}

fn kinds(lessons: &[BgPuzzleLesson]) -> Vec<BgLessonKind> {
    lessons.iter().map(|lesson| lesson.kind).collect()
}

/// The uid `card` has in the solver's shop, hand or board.
fn uid(content: &BgContent, position: &BgPuzzlePosition, id: &str) -> u32 {
    let puzzle = puzzle_on(content, position.clone(), BgPuzzleGoal::Win);
    let start = Turn::open(&puzzle, content).expect("it opens");
    let mut cards = start.state.seats[0].cards();
    cards.find(|card| card.id == id).expect("it is there").uid
}

fn aimed(uid: u32, target: u32) -> BgAction {
    BgAction::Play {
        uid,
        lane: None,
        target: Some(target),
    }
}

#[test]
fn r9972002_a_card_with_a_twin_on_the_table_is_told_by_its_place() {
    let content = content();
    let position = at(0, &[WHELP, WHELP], &[OGRE], &[]);
    let puzzle = puzzle_on(&content, position.clone(), BgPuzzleGoal::Win);
    let first = uid(&content, &position, WHELP);
    let sell = |uid| BgAction::Sell { uid };
    let log = [
        BgAction::Move { uid: first, lane: 3 },
        sell(first),
        sell(first + 1),
    ];
    let told = bg_puzzle_told(&puzzle, &log, &content).expect("a log it takes");
    let words = [
        "Move A Wee Whelp in lane 1 to lane 3",
        "Sell A Wee Whelp in lane 3",
        "Sell A Wee Whelp",
    ];
    assert_eq!(told, words);
}

#[test]
fn r9972002_a_lesson_is_what_the_answer_cannot_do_without() {
    const HELPER: &str = "bg-right-hand-felinor";
    const FORTIFY: &str = "bg-fortify";
    const BOMB: &str = "bg-explosive-trap";
    const SMALL: &str = "bg-more-padding";
    let content = content();
    let strong = |id: &str, attack, health| BgPuzzleCard {
        attack,
        health,
        ..card(id)
    };
    let of = |position: &BgPuzzlePosition, id: &str| uid(&content, position, id);
    let taught = |position: &BgPuzzlePosition, least, log: Vec<BgAction>, sold| {
        tried(&content, position.clone(), least, |trial| {
            trial.lessons(&[log], sold)
        })
    };

    // The Helper gives the Unit to its left +2/+2, so that one has to be there already.
    let order = BgPuzzlePosition {
        hand: vec![card(WHELP), card(HELPER)],
        ..at(0, &[], &[OGRE], &[])
    };
    let log = vec![play(of(&order, WHELP), 1), play(of(&order, HELPER), 2)];
    let lessons = taught(&order, 1, log, false);
    assert!(kinds(&lessons).contains(&BgLessonKind::Order), "{lessons:?}");

    // The strong one has to attack first, or the small one is lost.
    let mut lanes = BgPuzzlePosition {
        hand: vec![strong(KRUL, 4, 0)],
        ..at(0, &[], &[GARGANTUAR], &[])
    };
    lanes.solver.board[1] = Some(card(WHELP));
    let lessons = taught(&lanes, 2, vec![play(of(&lanes, KRUL), 1)], false);
    assert_eq!(kinds(&lessons), [BgLessonKind::Lanes], "{lessons:?}");

    // Three Whelps are one.
    let triple = at(3, &[WHELP, WHELP], &[WHELP], &[WHELP]);
    let puzzle = puzzle_on(&content, triple.clone(), BgPuzzleGoal::Win);
    let start = Turn::open(&puzzle, &content).expect("it opens");
    let bought = start.state.seats[0].shop.units[0].uid;
    let fused = start.state.seats[0].next_uid + 1;
    let log = vec![BgAction::Buy { uid: bought }, play(fused, 1)];
    let lessons = taught(&triple, 1, log, false);
    assert_eq!(kinds(&lessons), [BgLessonKind::Triple], "{lessons:?}");

    // A gold short of Krul: every shortest line sells the Whelp.
    let sale = at(2, &[WHELP], &[OGRE], &[KRUL]);
    let puzzle = puzzle_on(&content, sale.clone(), BgPuzzleGoal::Win);
    let report = bg_puzzle_solve(&puzzle, &content, BgSolveBudget::default()).expect("a report");
    let log = report.answers[0].log.clone();
    let mut walk = Walk::new(&Turn::open(&puzzle, &content).expect("it opens"), puzzle.goal);
    let last = (0..=log.len())
        .map(|_| walk.deepen(u64::MAX))
        .last()
        .expect("a layer");
    let same = last
        .iter()
        .find(|ending| walk.log_of(ending) == log)
        .expect("its ending");
    assert!(!same.unsold);
    assert_eq!(kinds(&taught(&sale, 1, log.clone(), true)), [BgLessonKind::Sale]);
    // One that also has an answer without a sale teaches none.
    assert_eq!(kinds(&taught(&sale, 1, log, false)), []);

    // The small one lives only while the enemy has to attack the other.
    let mut taunt = BgPuzzlePosition {
        hand: vec![card(FORTIFY)],
        ..at(0, &[], &[GARGANTUAR], &[])
    };
    taunt.solver.board = row(&[KRUL, SMALL]);
    taunt.solver.board[0] = Some(strong(KRUL, 0, 20));
    let log = vec![aimed(of(&taunt, FORTIFY), of(&taunt, KRUL))];
    let lessons = taught(&taunt, 2, log, false);
    assert!(kinds(&lessons).contains(&BgLessonKind::Taunt), "{lessons:?}");

    // 2/3 against 2/4: two blows each, unless the bomb deals one of them.
    let backrow = BgPuzzlePosition {
        hand: vec![card(BOMB)],
        ..at(0, &[SMALL], &[WHELP], &[])
    };
    let log = vec![play(of(&backrow, BOMB), 1)];
    let lessons = taught(&backrow, 1, log, false);
    assert_eq!(kinds(&lessons), [BgLessonKind::Backrow], "{lessons:?}");

    // Buy the strongest, play it: nothing to learn.
    let none = at(3, &[], &[WHELP], &[KRUL]);
    let krul = of(&none, KRUL);
    let log = vec![BgAction::Buy { uid: krul }, play(krul, 1)];
    assert_eq!(taught(&none, 1, log, false), []);
}

#[test]
fn r9972002_a_swap_keeps_what_the_turn_set_for_the_next_combat() {
    const WOLF: &str = "bg-direwolf";
    const FREEZE: &str = "bg-freeze-ray";
    let content = content();
    let position = BgPuzzlePosition {
        hand: vec![card(FREEZE)],
        ..at(0, &[OGRE, WOLF], &[WOLF, WOLF], &[])
    };
    let cast = BgAction::Play {
        uid: uid(&content, &position, FREEZE),
        lane: None,
        target: None,
    };
    let swap = BgAction::Move {
        uid: uid(&content, &position, OGRE),
        lane: 2,
    };
    let puzzle = puzzle_on(&content, position.clone(), BgPuzzleGoal::Win);
    let solves = |log: &[BgAction]| bg_puzzle_judge(&puzzle, log, &content).expect("a verdict").solved;
    // The spell is what wins, in either order.
    assert!(!solves(&[]) && !solves(std::slice::from_ref(&swap)));
    assert!(solves(std::slice::from_ref(&cast)) && solves(&[cast.clone(), swap]));
    let lessons = tried(&content, position, 1, |trial| trial.lessons(&[vec![cast]], false));
    assert_eq!(kinds(&lessons), []);
}

#[test]
fn r9972003_each_tier_keeps_its_moves_and_its_band() {
    let content = content();
    for made in MADE.iter() {
        let deal = deal_of(made.tier).expect("a tier it makes");
        let moves = made.proof.moves;
        assert_eq!(made.solution.len(), moves);
        assert!(
            (deal.moves.0..=deal.moves.1).contains(&moves),
            "{}: {moves}",
            made.seed
        );
        let (low, high) = band(made.tier);
        assert!((low..=high).contains(&made.rating), "{}", made.rating);
        assert_eq!(made.rating, rating(&made.proof, made.tier));
        if made.tier == Tier::Hard {
            continue;
        }
        // The solver by itself says the same.
        let report = bg_puzzle_solve(&made.puzzle, &content, BgSolveBudget::default()).expect("a report");
        assert_eq!(report.end, BgSolveEnd::Solved);
        assert_eq!(
            (report.moves, report.warbands),
            (Some(moves), made.proof.warbands)
        );
    }
    let proof = BgPuzzleProof {
        moves: 4,
        warbands: 2,
        states: 1000,
    };
    let rated = |proof| rating(&proof, Tier::Medium);
    assert!(rated(BgPuzzleProof { moves: 5, ..proof }) > rated(proof));
    assert!(
        rated(BgPuzzleProof {
            states: 2000,
            ..proof
        }) > rated(proof)
    );
    assert!(rated(BgPuzzleProof { warbands: 3, ..proof }) < rated(proof));
    let far = BgPuzzleProof { moves: 90, ..proof };
    assert_eq!(rated(far), band(Tier::Medium).1);
}

/// Holds the share of `seeds` seeds that make a puzzle of `tier` to `percent`.
fn sweep(tier: Tier, seeds: usize, percent: usize) {
    let content = content();
    let made = (0..seeds).filter(|at| bg_puzzle_generate(&format!("daily-{at}"), tier, &content).is_ok());
    let made = made.count();
    assert!(made * 100 >= seeds * percent, "{tier:?}: {made} of {seeds}");
}

#[test]
#[ignore = "daily: twenty seeds; r9972001_every_generated_puzzle_is_solved_by_its_answer keeps the rule per pull request"]
fn daily_bg_puzzle_easy_seeds_make_a_puzzle() {
    sweep(Tier::Easy, 20, 70);
}

#[test]
#[ignore = "daily: twelve seeds; r9972001_every_generated_puzzle_is_solved_by_its_answer keeps the rule per pull request"]
fn daily_bg_puzzle_medium_seeds_make_a_puzzle() {
    sweep(Tier::Medium, 12, 70);
}

#[test]
#[ignore = "daily: eight long searches; r9972001_every_generated_puzzle_is_solved_by_its_answer keeps the rule per pull request"]
fn daily_bg_puzzle_hard_seeds_make_a_puzzle() {
    sweep(Tier::Hard, 8, 70);
}
