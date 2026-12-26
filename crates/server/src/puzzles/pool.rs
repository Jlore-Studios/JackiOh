//! R8356003: the pool loop, which first makes the day's puzzles (R9092000). Each pass, a tier of `POOL_TIERS`
//! with a rating bucket under `PUZZLE_POOL_LOW_WATER`, and fewer than `PUZZLE_POOL_TIER_MAX` puzzles in all,
//! generates `PUZZLE_GENERATE_PER_PASS` seeds off the runtime, `PUZZLE_GENERATE_CONCURRENCY` at once, under
//! the server's catalog, and stores what they make; then the loop sleeps `PUZZLE_POOL_PASS_MS`. Closed, or in
//! end-to-end mode, where the specs share its cores and stock their own (`e2e`), it generates nothing.
//!
//! R9411000: a tier marked since its last turn, an account having few of its puzzles left, generates its seeds
//! however many it holds.

use std::sync::Arc;
use std::time::Duration;

use jackioh_run::puzzle::{Generated, GoalFamily, Refused, Tier, band};
use serde_json::json;

use super::{PuzzleRow, daily};
use crate::actor::engine;
use crate::api::http::log_info;
use crate::app::{App, now_ms};
use crate::config::{
    PUZZLE_GENERATE_CONCURRENCY, PUZZLE_GENERATE_PER_PASS, PUZZLE_POOL_BUCKET_WIDTH, PUZZLE_POOL_LOW_WATER,
    PUZZLE_POOL_PASS_MS, PUZZLE_POOL_TIER_MAX,
};
use crate::db::store::StoreResult;
use crate::loops::FailingStreak;

/// `jackioh_run::puzzle::generate`'s shape, so a test can stand a cheap one in.
pub type Generator = fn(&str, Tier, GoalFamily, &str) -> Result<Generated, Refused>;

/// The tiers the pool stocks, each in every pass. The Hall of Fame's are chosen, not generated.
pub const POOL_TIERS: [Tier; 3] = [Tier::Easy, Tier::Medium, Tier::Hard];

/// The supervised loop (`puzzles.pool`), on the app's own generator (`PuzzleState::new`).
pub async fn run_pool(app: Arc<App>) {
    let generator = app.puzzles.pool_generator;
    run_pool_with(app, generator).await;
}

pub async fn run_pool_with(app: Arc<App>, generator: Generator) {
    let mut passes = FailingStreak::new("puzzles.pool");
    loop {
        if app.puzzles.is_open() && !app.env.e2e {
            // R9092000: waited for, never run alongside the pass.
            daily::make_today(&app).await;
            let _ = passes.track(pass(&app, generator).await);
        }
        tokio::time::sleep(Duration::from_millis(PUZZLE_POOL_PASS_MS)).await;
    }
}

/// What one pass did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassReport {
    pub made: usize,
    pub refused: usize,
}

/// The goal families a tier generates (§17.5): Hard's are a chain deal's alone (R9269000).
pub(super) fn families(tier: Tier) -> Vec<GoalFamily> {
    match tier {
        Tier::Easy | Tier::Medium => GoalFamily::ALL.to_vec(),
        Tier::Hard | Tier::HallOfFame => GoalFamily::CHAIN.to_vec(),
    }
}

/// One pass over the tiers.
pub async fn pass(app: &Arc<App>, generator: Generator) -> StoreResult<PassReport> {
    let mut report = PassReport::default();
    for tier in POOL_TIERS {
        let (low, high) = band(tier);
        let mut tx = app.db.begin(None).await?;
        let counts = tx
            .puzzles_bucket_counts(tier, low, high, PUZZLE_POOL_BUCKET_WIDTH)
            .await?;
        tx.commit().await?;
        let room = usize::try_from(PUZZLE_POOL_TIER_MAX - counts.iter().sum::<i64>()).unwrap_or(0);
        let short = room > 0 && counts.iter().any(|count| *count < PUZZLE_POOL_LOW_WATER);
        // R9411000: taken once the tier's read has succeeded and before its seeds run, so a failed read
        // keeps the mark and one set while they run is the next pass's. Taken of a short tier too, so it
        // starts no second pass.
        let wanted = app.puzzles.take_wanted(tier);
        if !short && !wanted {
            continue;
        }
        let run = if wanted {
            PUZZLE_GENERATE_PER_PASS
        } else {
            PUZZLE_GENERATE_PER_PASS.min(room)
        };
        let kinds = families(tier);
        let first = usize::try_from(super::random_below(kinds.len() as i64)).unwrap_or(0);
        let seeds: Vec<(String, GoalFamily)> = (0..run)
            .map(|k| (uuid::Uuid::new_v4().to_string(), kinds[(first + k) % kinds.len()]))
            .collect();
        for batch in seeds.chunks(PUZZLE_GENERATE_CONCURRENCY.max(1)) {
            let jobs = batch.iter().cloned().map(|(seed, family)| {
                let version = app.catalog.version.clone();
                async move {
                    let made = engine::off_runtime(app.engine_thread, {
                        let seed = seed.clone();
                        move || generator(&seed, tier, family, &version)
                    })
                    .await;
                    (seed, family, made)
                }
            });
            for (seed, family, made) in futures_util::future::join_all(jobs).await {
                match made {
                    Ok(Ok(generated)) => {
                        let row = PuzzleRow::generated(generated.puzzle, &seed, now_ms());
                        let mut tx = app.db.begin(None).await?;
                        tx.puzzles_insert(&row).await?;
                        tx.commit().await?;
                        report.made += 1;
                    }
                    Ok(Err(refused)) => {
                        log_info(
                            "puzzles.pool.refused",
                            json!({ "seed": seed, "family": family.name(), "reason": refused.reason }),
                        );
                        report.refused += 1;
                    }
                    Err(panic) => {
                        log_info(
                            "puzzles.pool.panicked",
                            json!({ "seed": seed, "family": family.name(), "panic": panic }),
                        );
                        report.refused += 1;
                    }
                }
            }
        }
    }
    Ok(report)
}
