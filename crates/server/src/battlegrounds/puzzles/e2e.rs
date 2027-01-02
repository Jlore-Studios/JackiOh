//! The Battlegrounds half of `POST /api/e2e/puzzles` (#9974, end-to-end mode only), for
//! `e2e/cypress/e2e/73-battlegrounds-puzzles.cy.ts`: one Easy puzzle built by hand, since a generated one takes up to a
//! minute, and the line that solves it. An Ogre in the shop, one Whelp to beat and an empty board.

use std::sync::{Arc, LazyLock, Mutex};

use indexmap::IndexMap;
use jackioh_run::battlegrounds::{
    BgAction, BgPuzzle, BgPuzzleCard, BgPuzzleGoal, BgPuzzleOffer, BgPuzzlePosition, BgPuzzleShop,
    BgPuzzleSide, bg_position_seeds, bg_puzzle_turn,
};
use jackioh_run::config::BG_LANES;
use jackioh_run::puzzle::{Tier, band};
use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO};
use serde::Serialize;

use super::{BgPuzzleRow, content, current_version, hall};
use crate::api::http::{ApiError, ApiResult, lock, ok_of};
use crate::app::{App, now_ms};
use crate::config::PUZZLE_START_DEVIATION;

const HERO: &str = "bg-hero-mr-vanilla";
const OGRE: &str = "bg-boulder-fist-ogre";
const WHELP: &str = "bg-a-wee-whelp";

#[derive(Serialize)]
struct Stocked {
    /// The winning line of the puzzle and of each of the Hall of Fame's, by its id.
    lines: IndexMap<String, Vec<BgAction>>,
}

fn side(unit: Option<&str>) -> BgPuzzleSide {
    let mut board = vec![None; BG_LANES];
    board[0] = unit.map(|id| BgPuzzleCard {
        id: id.into(),
        ..BgPuzzleCard::default()
    });
    BgPuzzleSide {
        tier: 2,
        health: 20,
        hero: HERO.into(),
        board,
        backrow: vec![None; BG_LANES],
        ..BgPuzzleSide::default()
    }
}

fn shop(ids: &[&str]) -> BgPuzzleShop {
    let offer = |id: &&str| BgPuzzleOffer {
        id: (*id).into(),
        ..BgPuzzleOffer::default()
    };
    BgPuzzleShop {
        units: ids.iter().map(offer).collect(),
        ..BgPuzzleShop::default()
    }
}

/// The puzzle, and its two moves: the Ogre bought, then played onto lane 1.
fn solved() -> Result<(BgPuzzle, Vec<BgAction>), String> {
    let position = BgPuzzlePosition {
        round: 6,
        gold: 9,
        solver: side(None),
        enemy: side(Some(WHELP)),
        shop: shop(&[OGRE]),
        refreshes: vec![shop(&[WHELP, WHELP])],
        ..BgPuzzlePosition::default()
    };
    let puzzle = BgPuzzle {
        version: current_version(),
        seeds: bg_position_seeds(&position),
        position,
        goal: BgPuzzleGoal::Win,
    };
    let none = || "the hand-built puzzle has no Ogre".to_string();
    let start = bg_puzzle_turn(&puzzle, &[], content())?;
    let uid = start.seats[0].shop.units.first().ok_or_else(none)?.uid;
    let mut log = vec![BgAction::Buy { uid }];
    let bought = bg_puzzle_turn(&puzzle, &log, content())?;
    let uid = bought.seats[0].hand.first().ok_or_else(none)?.uid;
    log.push(BgAction::Play {
        uid,
        lane: Some(1),
        target: None,
    });
    Ok((puzzle, log))
}

/// What the last ask stocked.
static STOCKED: LazyLock<Mutex<Option<String>>> = LazyLock::new(Mutex::default);

/// Stocks the puzzle under a new id, which no player has tried, and retires the one stocked before it.
pub async fn post_stock(app: &Arc<App>) -> ApiResult {
    let (puzzle, solution) = solved().map_err(ApiError::internal)?;
    let (low, high) = band(Tier::Easy);
    let id = uuid::Uuid::new_v4().to_string();
    let row = BgPuzzleRow {
        id: id.clone(),
        seed: format!("e2e-{id}"),
        tier: Tier::Easy,
        puzzle,
        solution: solution.clone(),
        lessons: Vec::new(),
        why: String::new(),
        glicko: Glicko {
            rating: f64::from((low + high) / 2),
            deviation: PUZZLE_START_DEVIATION,
            volatility: START_GLICKO.volatility,
        },
        attempts: 0,
        solves: 0,
        created_at: now_ms(),
        retired_at: None,
        day: None,
    };
    let before = lock(&STOCKED).replace(id.clone());
    let mut tx = app.db.begin(None).await?;
    if let Some(before) = before {
        tx.bg_puzzles_retire(&before, now_ms()).await?;
    }
    tx.bg_puzzles_insert(&row).await?;
    tx.commit().await?;
    ok_of(&Stocked {
        lines: std::iter::once((id, solution)).chain(hall::lines()).collect(),
    })
}
