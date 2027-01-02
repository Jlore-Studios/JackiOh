//! SPEC §18.15 (#9975), R9975001: Battlegrounds' own Puzzle Hall of Fame. Its puzzles are this build's and judged from
//! it, so none is a row of `battlegrounds_puzzles`; all that is stored is which an account has solved.
//!
//! ```text
//!   GET  /api/battlegrounds/puzzles/hall -> { puzzles: [{ title, hint, solved, puzzle }], solved }     (active or guest)
//!   POST /api/battlegrounds/puzzles/hall/attempts <- { puzzleId, version, log, clientMs }
//!        -> what `/attempts` answers, unrated                                                         (active or guest)
//!   GET  /api/battlegrounds/puzzles/hall/:id/solution -> { puzzleId, log, told, why }, once solved              (active)
//! ```

use std::sync::{Arc, LazyLock};

use jackioh_run::battlegrounds::{BgHallPuzzle, bg_hall_of_fame};
use serde::Serialize;

use super::{
    AttemptAnswer, AttemptRequest, BgPuzzleShown, content, ensure_open, read_attempt, rules_changed, told,
    verify,
};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, caller_of, ok_of};
use crate::app::{App, now_ms};
use crate::puzzles::{attempt_allowed, guest_allowed};

/// This build's puzzles, one reading for the process.
static HALL: LazyLock<Vec<BgHallPuzzle>> = LazyLock::new(|| bg_hall_of_fame(content()));

fn held(id: &str) -> Result<&'static BgHallPuzzle, ApiError> {
    HALL.iter()
        .find(|held| held.id == id)
        .ok_or_else(|| ApiError::new(ApiErrorCode::NotFound, "no such puzzle"))
}

#[derive(Serialize)]
struct HallEntry {
    title: &'static str,
    hint: &'static str,
    solved: bool,
    puzzle: BgPuzzleShown,
}

#[derive(Serialize)]
struct HallAnswer {
    puzzles: Vec<HallEntry>,
    solved: usize,
}

/// `GET /api/battlegrounds/puzzles/hall`.
pub async fn get_hall(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let solves = if let Some(caller) = &req.caller {
        let mut tx = app.db.begin(None).await?;
        let solves = tx.bg_puzzle_hall_solves(&caller.profile.id).await?;
        tx.commit().await?;
        solves
    } else {
        guest_allowed(&app.puzzles.guest_serves, &req)?;
        Vec::new()
    };
    let puzzles = HALL.iter().map(|held| HallEntry {
        title: &held.title,
        hint: &held.hint,
        solved: solves.contains(&held.id),
        puzzle: BgPuzzleShown {
            id: held.id.clone(),
            tier: held.tier,
            rating: held.rating,
            puzzle: held.puzzle.clone(),
        },
    });
    ok_of(&HallAnswer {
        puzzles: puzzles.collect(),
        solved: solves.len(),
    })
}

/// `POST /api/battlegrounds/puzzles/hall/attempts`: a solve is kept once, and nothing else is.
pub async fn post_attempt(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    attempt_allowed(app, &req)?;
    let request: AttemptRequest<String> = read_attempt(&req)?;
    let held = held(&request.puzzle_id)?;
    if held.puzzle.version != request.version {
        return Err(rules_changed());
    }
    let verdict = verify(app, &held.id, &held.puzzle, &request.log).await?;
    let mut answer = AttemptAnswer::unrated(verdict);
    if answer.verdict.solved
        && let Some(caller) = &req.caller
    {
        let mut tx = app.db.begin(None).await?;
        answer.counted = tx
            .bg_puzzle_hall_solved(&caller.profile.id, &held.id, now_ms())
            .await?;
        tx.commit().await?;
    }
    ok_of(&answer)
}

/// `GET /api/battlegrounds/puzzles/hall/:id/solution`: 409 until the caller has solved it.
pub async fn get_solution(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_of(&req)?;
    let held = held(req.params.get("id").map_or("", String::as_str))?;
    let mut tx = app.db.begin(None).await?;
    let solves = tx.bg_puzzle_hall_solves(&caller.profile.id).await?;
    tx.commit().await?;
    if !solves.contains(&held.id) {
        return Err(ApiError::new(ApiErrorCode::Conflict, "solve that puzzle first"));
    }
    told(
        app,
        held.id.clone(),
        held.puzzle.clone(),
        held.solution.clone(),
        held.idea.clone(),
    )
    .await
}

/// Every puzzle's answer by its id, for the end-to-end stock.
pub(super) fn lines() -> impl Iterator<Item = (String, Vec<jackioh_run::battlegrounds::BgAction>)> {
    HALL.iter().map(|held| (held.id.clone(), held.solution.clone()))
}
