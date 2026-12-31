//! #9973: a hand-built Battlegrounds puzzle for the routes' and the pool's tests, as `export_bg_puzzle.rs` builds its
//! own: an Ogre in the shop, one Whelp to beat and an empty board, so buying and playing the Ogre is the answer.

use std::sync::{Arc, LazyLock, Mutex};

use jackioh_run::battlegrounds::{
    BgAction, BgGenerated, BgLessonKind, BgPuzzle, BgPuzzleCard, BgPuzzleGoal, BgPuzzleLesson, BgPuzzleOffer,
    BgPuzzlePosition, BgPuzzleProof, BgPuzzleRefused, BgPuzzleShop, BgPuzzleSide, bg_puzzle_seeds,
    bg_puzzle_told, bg_puzzle_turn, bg_puzzle_version,
};
use jackioh_run::config::BG_LANES;
use jackioh_run::puzzle::{Tier, band};
use jackioh_server::app::App;
use jackioh_server::battlegrounds::content;
use jackioh_server::battlegrounds::puzzles::{BgPuzzleGenerator, BgPuzzleRow};

use crate::support::store::{fake_lock, q};

/// Words no answer may hold before the puzzle is solved or given up.
pub const WHY: &str = "Only the Ogre outlasts the Whelp.";
/// Few of the hundred a real puzzle has: a debug build fights slowly.
const FIGHTS: usize = 2;

fn side(units: &[&str]) -> BgPuzzleSide {
    let card = |id: &&str| Some(BgPuzzleCard { id: (*id).into(), ..BgPuzzleCard::default() });
    let mut board: Vec<Option<BgPuzzleCard>> = units.iter().map(card).collect();
    board.resize(BG_LANES, None);
    BgPuzzleSide {
        tier: 2,
        health: 20,
        hero: "bg-hero-mr-vanilla".into(),
        board,
        backrow: vec![None; BG_LANES],
        ..BgPuzzleSide::default()
    }
}

/// The puzzle and its answer, played once for the process.
static SOLVED: LazyLock<(BgPuzzle, Vec<BgAction>)> = LazyLock::new(|| {
    let offer = BgPuzzleOffer { id: "bg-boulder-fist-ogre".into(), ..BgPuzzleOffer::default() };
    let puzzle = BgPuzzle {
        version: bg_puzzle_version(content()),
        position: BgPuzzlePosition {
            round: 6,
            gold: 9,
            solver: side(&[]),
            enemy: side(&["bg-a-wee-whelp"]),
            shop: BgPuzzleShop { units: vec![offer], ..BgPuzzleShop::default() },
            ..BgPuzzlePosition::default()
        },
        goal: BgPuzzleGoal::Win,
        seeds: bg_puzzle_seeds("tests")[..FIGHTS].to_vec(),
    };
    let after = |log: &[BgAction]| bg_puzzle_turn(&puzzle, log, content()).expect("a legal turn");
    let mut log = vec![BgAction::Buy { uid: after(&[]).seats[0].shop.units[0].uid }];
    let bought = after(&log).seats[0].hand[0].uid;
    log.push(BgAction::Play { uid: bought, lane: Some(1), target: None });
    (puzzle, log)
});

/// What a generator makes of `seed`, rated at the middle of `tier`'s band.
pub fn bg_generated(seed: &str, tier: Tier) -> BgGenerated {
    let (puzzle, solution) = SOLVED.clone();
    let (low, high) = band(tier);
    BgGenerated {
        seed: format!("bg-{seed}"),
        tier,
        rating: (low + high) / 2,
        told: bg_puzzle_told(&puzzle, &solution, content()).expect("a legal answer"),
        puzzle,
        solution,
        lessons: vec![BgPuzzleLesson { kind: BgLessonKind::Order, why: WHY.to_string() }],
        why: WHY.to_string(),
        proof: BgPuzzleProof { moves: 2, warbands: 1, states: 4 },
    }
}

/// A pooled puzzle of `tier` rated `rating`, not stored yet.
pub fn bg_row(tier: Tier, rating: f64) -> BgPuzzleRow {
    let mut row = BgPuzzleRow::generated(bg_generated("test-seed", tier), "test-seed", 1);
    row.glicko.rating = rating;
    row
}

pub async fn bg_seed_row(app: &App, row: BgPuzzleRow) -> BgPuzzleRow {
    assert!(q!(app, bg_puzzles_insert(&row)), "{} was stored before", row.id);
    row
}

pub async fn bg_seed(app: &App, tier: Tier, rating: f64) -> BgPuzzleRow {
    bg_seed_row(app, bg_row(tier, rating)).await
}

pub async fn bg_stored(app: &App) -> Vec<BgPuzzleRow> {
    fake_lock(app).await.tables.battlegrounds.puzzles.puzzles.clone()
}

/// Every seed and tier a stub was asked for.
pub type BgAsked = Arc<Mutex<Vec<(String, Tier)>>>;

/// A generator that makes the puzzle of every seed `keep` takes and refuses the rest, noting each.
pub fn bg_stub(keep: impl Fn(&str, Tier) -> bool + Send + Sync + 'static) -> (BgPuzzleGenerator, BgAsked) {
    let asked: BgAsked = Arc::default();
    let noted = Arc::clone(&asked);
    let generator: BgPuzzleGenerator = Arc::new(move |seed, tier, _content| {
        noted.lock().expect("asked").push((seed.to_string(), tier));
        if keep(seed, tier) {
            Ok(bg_generated(seed, tier))
        } else {
            Err(BgPuzzleRefused { reason: "no".to_string(), lobbies: 1, steps: 1, fights: 1 })
        }
    });
    (generator, asked)
}
