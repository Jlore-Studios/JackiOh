//! `POST /api/e2e/puzzles` (#8367, end-to-end mode only): a fixed set of puzzles for `e2e/cypress/e2e/65-puzzles.cy.ts`
//! to play, their solutions, and the shortcuts a spec needs past waits of minutes and boards of many games.

use std::sync::Arc;

use futures_util::stream::{self, StreamExt};
use indexmap::IndexMap;
use jackioh_engine::wire::Action;
use jackioh_run::puzzle::{GoalFamily, Tier};
use serde::Serialize;

use super::{PuzzleKind, PuzzleProfile, PuzzleRow, daily};
use crate::actor::engine;
use crate::admin::daily::day_of;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, ok_of};
use crate::app::{App, now_ms};
use crate::config::{PUZZLE_BOARD_MIN_RATED, RUSH_BOARD_MIN_BATTLES, RUSH_DURATION_MS};

pub const E2E_PUZZLES_PATH: &str = "/api/e2e/puzzles";

/// The Easy puzzles stocked: one for Infinite, and a Rush's solve and strikes twice over.
pub const E2E_PUZZLES: usize = 8;
/// The seeds tried for them, `e2e-puzzle-0` on, before the hook gives up.
const E2E_PUZZLE_SEEDS: usize = 200;
/// The seeds tried at once.
const E2E_PUZZLE_JOBS: usize = 4;
/// Their goals. A Survive seed takes the generator over a minute, some ten times any other's.
const E2E_PUZZLE_FAMILIES: [GoalFamily; 5] = [
    GoalFamily::Lethal,
    GoalFamily::Mirror,
    GoalFamily::ClearBoard,
    GoalFamily::ReachHealth,
    GoalFamily::Win,
];
/// Why the hook retires a puzzle it did not stock.
const E2E_RETIRED: &str = "e2e";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stocked {
    /// The winning line of each puzzle the player can be served.
    lines: IndexMap<String, Vec<Action>>,
    rush_ms: i64,
}

/// The fixed puzzles, made once a process: by a task of its own, so a client that hangs up loses none of the work.
async fn fixed(app: &Arc<App>) -> Result<Vec<PuzzleRow>, ApiError> {
    let app = Arc::clone(app);
    tokio::spawn(async move {
        app.puzzles
            .e2e_stock
            .get_or_try_init(|| make(&app))
            .await
            .cloned()
    })
    .await
    .map_err(|error| ApiError::internal(error.to_string()))?
}

/// The first puzzles to come of the seeds, `E2E_PUZZLE_JOBS` at once: a slow seed holds up no other.
async fn make(app: &Arc<App>) -> Result<Vec<PuzzleRow>, ApiError> {
    let jobs = (0..E2E_PUZZLE_SEEDS).map(|k| {
        let seed = format!("e2e-puzzle-{k}");
        let family = E2E_PUZZLE_FAMILIES[k % E2E_PUZZLE_FAMILIES.len()];
        let version = app.catalog.version.clone();
        let generator = app.puzzles.daily.generator();
        async move {
            engine::off_runtime(app.engine_thread, move || {
                let made = generator(&seed, Tier::Easy, family, &version).ok()?;
                Some(PuzzleRow::generated(made.puzzle, &seed, now_ms()))
            })
            .await
        }
    });
    let mut finished = stream::iter(jobs).buffer_unordered(E2E_PUZZLE_JOBS);
    let mut rows = Vec::new();
    // One more, for the day's.
    while rows.len() <= E2E_PUZZLES {
        match finished.next().await {
            Some(made) => rows.extend(made.map_err(ApiError::internal)?),
            None => {
                let made = rows.len();
                return Err(ApiError::internal(format!("only {made} fixed puzzles were made")));
            }
        }
    }
    Ok(rows)
}

/// `POST /api/e2e/puzzles` `{profileId, rushMs?}` (`AuthLevel::None`): the pool, which end-to-end mode never fills,
/// holds the fixed puzzles alone; today's Easy Daily is a fixed one unless the day has one; the player is one rated attempt and
/// one battle short of the rating boards; the boards' kept pages are dropped; and a Rush or battle started from
/// here lasts `rushMs`, the real time when it is left out. Asked again, it puts back only what is missing. Outside
/// end-to-end mode it answers as a path nobody serves.
pub async fn post_puzzles(app: &Arc<App>, req: Req) -> ApiResult {
    if !app.env.e2e {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"));
    }
    let asked = req
        .body
        .get("profileId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let profile_id = app
        .db
        .begin(None)
        .await?
        .profiles_find(asked)
        .await?
        .ok_or_else(|| bad_request("\"profileId\" must be a profile's id"))?
        .id;
    let rush_ms = match req.body.get("rushMs") {
        None => RUSH_DURATION_MS,
        Some(ms) => ms
            .as_i64()
            .filter(|ms| (1..=RUSH_DURATION_MS).contains(ms))
            .ok_or_else(|| bad_request("\"rushMs\" must be a whole number up to a Rush's length"))?,
    };
    app.puzzles.set_rush_ms(rush_ms);
    app.puzzles.boards.clear();
    app.puzzles.hall.forget_stored().await;
    super::hall::ensure_stored(app).await?;

    let mut stock = fixed(app).await?;
    let day = day_of(now_ms());
    let of_day = stock.pop().map(|row| PuzzleRow {
        kind: PuzzleKind::Daily,
        day: Some(day.clone()),
        daily_tier: Some(Tier::Easy),
        ..row
    });
    let mut lines = IndexMap::new();
    let mut keep = |row: &PuzzleRow| {
        if let Some(solution) = &row.puzzle.solution {
            lines.insert(row.puzzle.id.clone(), solution.log.clone());
        }
    };
    let mut tx = app.db.begin(None).await?;
    for held in tx.rush_candidates(&profile_id).await? {
        if !stock.iter().any(|row| row.puzzle.id == held.id) {
            tx.puzzles_retire(&held.id, now_ms(), E2E_RETIRED).await?;
        }
    }
    for row in &stock {
        tx.puzzles_insert(row).await?;
        keep(row);
    }
    let easy_made = daily::live_of(&tx.puzzles_of_day(&day).await?, Tier::Easy).is_some();
    if let (Some(row), false) = (&of_day, easy_made) {
        tx.puzzles_insert(row).await?;
    }
    tx.puzzles_of_day(&day).await?.iter().for_each(&mut keep);
    for held in app.puzzles.hall.puzzles().iter() {
        if let Some(row) = tx.puzzles_get(&held.puzzle.id).await? {
            keep(&row);
        }
    }
    let mut player = tx
        .puzzle_profiles_lock(&PuzzleProfile::start(&profile_id, now_ms()))
        .await?;
    player.puzzle_rated = player.puzzle_rated.max(PUZZLE_BOARD_MIN_RATED - 1);
    player.battle_games = player.battle_games.max(RUSH_BOARD_MIN_BATTLES - 1);
    tx.puzzle_profiles_put(&player).await?;
    tx.commit().await?;
    ok_of(&Stocked { lines, rush_ms })
}
