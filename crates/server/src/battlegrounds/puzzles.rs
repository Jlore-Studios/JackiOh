//! `GET /api/battlegrounds/puzzles?tier=` (SPEC §18.15): one generated puzzle of the tier, practice that stores
//! nothing. The answer carries the `BgPuzzle` alone, never its solution: the solution stays beside the puzzle in
//! `BgGenerated`, which this route never serializes.

use std::sync::Arc;

use serde::Serialize;
use tokio::sync::OnceCell;

use jackioh_run::battlegrounds::{BgPuzzle, bg_content_version, bg_puzzle_generate};
use jackioh_run::puzzle::Tier;

use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, ok_of};
use crate::app::App;
use crate::battlegrounds::{content, ensure_open};

/// How many suffixed seeds one tier tries before it answers 503: generation walks lobbies, so each try costs.
const SEED_TRIES: u32 = 20;

static EASY: OnceCell<BgPuzzle> = OnceCell::const_new();
static MEDIUM: OnceCell<BgPuzzle> = OnceCell::const_new();
static HARD: OnceCell<BgPuzzle> = OnceCell::const_new();

fn cell_of(tier: Tier) -> &'static OnceCell<BgPuzzle> {
    match tier {
        Tier::Easy => &EASY,
        Tier::Medium => &MEDIUM,
        Tier::Hard => &HARD,
        Tier::HallOfFame => unreachable!("the tier parse refuses it"),
    }
}

fn tier_text(tier: Tier) -> &'static str {
    match tier {
        Tier::Easy => "easy",
        Tier::Medium => "medium",
        Tier::Hard => "hard",
        Tier::HallOfFame => "hallOfFame",
    }
}

fn read_tier(query: &indexmap::IndexMap<String, String>) -> Result<Tier, ApiError> {
    match query.get("tier").map(String::as_str) {
        Some("easy") => Ok(Tier::Easy),
        Some("medium") => Ok(Tier::Medium),
        Some("hard") => Ok(Tier::Hard),
        _ => Err(bad_request("\"tier\" must be \"easy\", \"medium\" or \"hard\"")),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PuzzleAnswer {
    puzzle: BgPuzzle,
}

/// One puzzle of `tier`, the first its suffixed seeds generate, kept for the process. The seed pins the content
/// version, so a new deploy re-seeds deterministically; a process never sees its content change.
async fn puzzle_of(tier: Tier) -> Result<BgPuzzle, ApiError> {
    let cell = cell_of(tier);
    cell.get_or_try_init(|| async move {
        let content = content();
        let version = bg_content_version(content);
        let base = format!("bg-{}-{version}", tier_text(tier));
        for n in 1..=SEED_TRIES {
            let seed = format!("{base}-{n}");
            let made = tokio::task::spawn_blocking(move || bg_puzzle_generate(&seed, tier, content))
                .await
                .map_err(|error| {
                    ApiError::internal(format!("the Battlegrounds puzzle task stopped: {error}"))
                })?;
            if let Ok(generated) = made {
                return Ok(generated.puzzle);
            }
        }
        Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "no puzzle is ready in that tier; try again soon",
        ))
    })
    .await
    .cloned()
}

/// `GET /api/battlegrounds/puzzles?tier=easy|medium|hard` (`active or guest`): `{ puzzle }`, the puzzle alone.
pub async fn get_puzzle(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let tier = read_tier(&req.query)?;
    let puzzle = puzzle_of(tier).await?;
    ok_of(&PuzzleAnswer { puzzle })
}
