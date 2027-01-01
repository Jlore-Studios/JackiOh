//! `GET /api/battlegrounds/puzzles?tier=` (SPEC §18.15): one generated puzzle of the tier, practice that stores
//! nothing. The answer carries the `BgPuzzle` alone: its solution, in `BgGenerated`, never leaves here.
//!
//! R10668000: a seed takes seconds to a minute of a core, so no request generates one. The `puzzles.pool` loop
//! calls [`stock`], and a tier with no puzzle yet is a 503.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use serde::Serialize;
use serde_json::json;

use jackioh_run::battlegrounds::{
    BgContent, BgGenerated, BgPuzzle, BgPuzzleRefused, bg_content_version, bg_puzzle_generate,
};
use jackioh_run::puzzle::{Tier, tier_name};

use crate::actor::engine;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, RateLimiter, Req, bad_request, create_rate_limiter, log_info, ok_of,
};
use crate::app::App;
use crate::battlegrounds::{content, ensure_open, is_open};
use crate::config::{BG_PUZZLE_SEED_TRIES, MS_PER_HOUR, PUZZLE_GUEST_PER_HOUR};
use crate::puzzles::guest_allowed;
use crate::puzzles::pool::{POOL_TIERS, busy, rest};

/// `bg_puzzle_generate`'s shape, so a test can stand a cheap one in.
pub type Generator = fn(&str, Tier, &BgContent) -> Result<BgGenerated, BgPuzzleRefused>;

/// One tier's puzzle, once a seed made one, and how many seeds have been tried.
#[derive(Default)]
struct Shelf {
    puzzle: OnceLock<BgPuzzle>,
    tried: AtomicU32,
}

/// R10668000: this process's puzzle of each tier, in `POOL_TIERS`' order.
pub struct BgPuzzles {
    generator: Generator,
    shelves: [Shelf; POOL_TIERS.len()],
    guest_serves: RateLimiter,
}

impl Default for BgPuzzles {
    fn default() -> BgPuzzles {
        BgPuzzles::new(bg_puzzle_generate)
    }
}

impl BgPuzzles {
    pub fn new(generator: Generator) -> BgPuzzles {
        BgPuzzles {
            generator,
            shelves: Default::default(),
            guest_serves: create_rate_limiter(PUZZLE_GUEST_PER_HOUR, MS_PER_HOUR),
        }
    }

    fn shelf(&self, tier: Tier) -> Option<&Shelf> {
        let at = POOL_TIERS.iter().position(|pooled| *pooled == tier)?;
        self.shelves.get(at)
    }
}

/// R10668000: generates the puzzle of each tier that has none, one seed at a time, and ends once the server is busy
/// (R9576000); the loop's next turn goes on from the seed it stopped at. A tier out of seeds is left without.
pub async fn stock(app: &Arc<App>) {
    if !is_open(app) {
        return;
    }
    let held = &app.battlegrounds_puzzles;
    let version = bg_content_version(content());
    for (tier, shelf) in POOL_TIERS.into_iter().zip(&held.shelves) {
        while shelf.puzzle.get().is_none() && shelf.tried.load(Ordering::Relaxed) < BG_PUZZLE_SEED_TRIES {
            if busy(app) {
                return;
            }
            let name = tier_name(tier).unwrap_or_default();
            let seed = format!("bg-{name}-{version}-{}", shelf.tried.load(Ordering::Relaxed) + 1);
            let generator = held.generator;
            let started = tokio::time::Instant::now();
            let made = engine::off_runtime(app.engine_thread, {
                let seed = seed.clone();
                move || generator(&seed, tier, content())
            })
            .await;
            // Counted once it has ended: one cut off by a restart of the loop is tried again.
            shelf.tried.fetch_add(1, Ordering::Relaxed);
            let refusal = match made {
                Ok(Ok(generated)) => {
                    let _ = shelf.puzzle.set(generated.puzzle);
                    None
                }
                Ok(Err(refused)) => Some(refused.reason),
                Err(panic) => Some(panic),
            };
            if let Some(reason) = refusal {
                log_info(
                    "battlegrounds.puzzle_refused",
                    json!({ "seed": seed, "reason": reason }),
                );
            }
            rest(started.elapsed()).await;
        }
    }
}

fn read_tier(query: &indexmap::IndexMap<String, String>) -> Result<Tier, ApiError> {
    let asked = query.get("tier").map(String::as_str);
    POOL_TIERS
        .into_iter()
        .find(|tier| asked.is_some() && asked == tier_name(*tier))
        .ok_or_else(|| bad_request("\"tier\" must be \"easy\", \"medium\" or \"hard\""))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PuzzleAnswer<'p> {
    puzzle: &'p BgPuzzle,
}

/// `GET /api/battlegrounds/puzzles?tier=easy|medium|hard` (`active or guest`): `{ puzzle }`, the puzzle alone.
pub async fn get_puzzle(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let tier = read_tier(&req.query)?;
    let held = &app.battlegrounds_puzzles;
    if req.caller.is_none() {
        guest_allowed(&held.guest_serves, &req)?;
    }
    let puzzle = held
        .shelf(tier)
        .and_then(|shelf| shelf.puzzle.get())
        .ok_or_else(|| {
            ApiError::new(
                ApiErrorCode::Unavailable,
                "no puzzle is ready in that tier; try again soon",
            )
        })?;
    ok_of(&PuzzleAnswer { puzzle })
}
