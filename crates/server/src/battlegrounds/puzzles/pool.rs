//! R9973000: the pool of Battlegrounds puzzles, a pass of which `puzzles.pool`'s loop runs after the card game's. It
//! first checks the puzzles stored under another version (R9973001), then has each tier under `PUZZLE_BG_POOL_TIER`,
//! or marked (R9411000), make `PUZZLE_BG_GENERATE_PER_PASS`, one at a time. Live play comes first (R9576000).

use std::sync::Arc;

use jackioh_run::battlegrounds::BgGenerated;
use jackioh_run::puzzle::Tier;
use serde_json::json;

use super::{BgPuzzleRow, band_of, check_stored, current_version};
use crate::actor::engine;
use crate::api::http::{lock, log_info};
use crate::app::{App, now_ms};
use crate::battlegrounds::content;
use crate::config::{PUZZLE_BG_GENERATE_PER_PASS, PUZZLE_BG_POOL_TIER};
use crate::db::store::StoreResult;
use crate::puzzles::daily::panicked;
use crate::puzzles::pool::{POOL_TIERS, PassReport, busy, rest};

/// The app's generator on one seed, off the runtime; an error is why it made nothing.
pub(super) async fn generate(app: &Arc<App>, seed: &str, tier: Tier) -> Result<BgGenerated, String> {
    let generator = Arc::clone(&lock(&app.bg_puzzles.generator));
    let seed = seed.to_string();
    match engine::off_runtime(app.engine_thread, move || generator(&seed, tier, content())).await {
        Ok(made) => made.map_err(|refused| refused.reason),
        Err(panic) => Err(panicked(&panic)),
    }
}

/// R9973001: the serve check on every pooled puzzle of another version, or a tier would count as stocked what it can
/// no longer serve. False when it was cut short, the server being busy.
async fn sweep(app: &Arc<App>) -> StoreResult<bool> {
    let mut tx = app.db.begin(None).await?;
    let stale = tx.bg_puzzles_stale(&current_version()).await?;
    tx.commit().await?;
    for id in stale {
        if busy(app) {
            return Ok(false);
        }
        let started = tokio::time::Instant::now();
        let mut tx = app.db.begin(None).await?;
        let row = tx.bg_puzzles_get(&id).await?;
        tx.commit().await?;
        if let Some(row) = row.filter(|row| row.retired_at.is_none()) {
            check_stored(app, row).await?;
        }
        rest(started.elapsed()).await;
    }
    Ok(true)
}

/// One pass over the tiers, cut short while the server is busy.
pub async fn pass(app: &Arc<App>) -> StoreResult<PassReport> {
    let mut report = PassReport::default();
    if !sweep(app).await? {
        return Ok(report);
    }
    for tier in POOL_TIERS {
        let mut tx = app.db.begin(None).await?;
        let held = tx.bg_puzzles_pick_count(&band_of(tier)).await?;
        tx.commit().await?;
        let room = usize::try_from(PUZZLE_BG_POOL_TIER - held).unwrap_or(0);
        let wanted = app.bg_puzzles.wanted.take(tier);
        let run = if wanted {
            PUZZLE_BG_GENERATE_PER_PASS
        } else {
            PUZZLE_BG_GENERATE_PER_PASS.min(room)
        };
        for _ in 0..run {
            if busy(app) {
                if wanted {
                    app.bg_puzzles.wanted.mark(tier);
                }
                return Ok(report);
            }
            let started = tokio::time::Instant::now();
            let seed = uuid::Uuid::new_v4().to_string();
            let made = generate(app, &seed, tier).await;
            let took = started.elapsed();
            match made {
                Ok(made) => {
                    let mut tx = app.db.begin(None).await?;
                    tx.bg_puzzles_insert(&BgPuzzleRow::generated(made, &seed, now_ms()))
                        .await?;
                    tx.commit().await?;
                    report.made += 1;
                }
                Err(reason) => {
                    log_info(
                        "battlegrounds.puzzles.pool.refused",
                        json!({ "seed": seed, "tier": tier, "reason": reason }),
                    );
                    report.refused += 1;
                }
            }
            rest(took).await;
        }
    }
    Ok(report)
}
