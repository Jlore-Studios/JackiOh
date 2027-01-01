//! R8356003: the pool loop, which first makes the day's puzzles (R9092000). Each pass, a tier of `POOL_TIERS`
//! with a rating bucket under `PUZZLE_POOL_LOW_WATER`, and fewer than `PUZZLE_POOL_TIER_MAX` puzzles in all,
//! generates `PUZZLE_GENERATE_PER_PASS` seeds off the runtime, `PUZZLE_GENERATE_CONCURRENCY` at once, under
//! the server's catalog, and stores what they make; then the loop sleeps `PUZZLE_POOL_PASS_MS`. Closed, or in
//! end-to-end mode, where the specs share its cores and stock their own (`e2e`), it generates nothing.
//!
//! R9411000: a tier marked since its last turn, an account having few of its puzzles left, generates its seeds
//! however many it holds.
//!
//! R9576000: live play comes first. The pass ends, before its next seed, while a match is being played or more
//! than a few requests have just arrived, and it rests after each seed for a multiple of the time it took.
//!
//! R9973000: while Battlegrounds is open too, a turn of the loop also makes its Daily puzzles and stocks its pool
//! (`battlegrounds::puzzles::pool`).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jackioh_run::puzzle::{Generated, GoalFamily, Refused, Tier, band};
use serde_json::json;

use super::PuzzleRow;
use super::daily::{self, CardDaily};
use crate::actor::engine;
use crate::admin::peaks::games_in_memory;
use crate::api::http::{lock, log_info};
use crate::app::{App, now_ms};
use crate::battlegrounds;
use crate::battlegrounds::puzzles::daily::BgDaily;
use crate::config::{
    PUZZLE_GENERATE_CONCURRENCY, PUZZLE_GENERATE_PER_PASS, PUZZLE_GENERATE_REST_TIMES,
    PUZZLE_POOL_BUCKET_WIDTH, PUZZLE_POOL_LOW_WATER, PUZZLE_POOL_PASS_MS, PUZZLE_POOL_QUIET_MS,
    PUZZLE_POOL_QUIET_REQUESTS_MAX, PUZZLE_POOL_TIER_MAX,
};
use crate::db::store::StoreResult;
use crate::loops::FailingStreak;

/// `jackioh_run::puzzle::generate`'s shape, so a test can stand a cheap one in.
pub type Generator = fn(&str, Tier, GoalFamily, &str) -> Result<Generated, Refused>;

/// The tiers the pool stocks, each in every pass. The Hall of Fame's are chosen, not generated.
pub const POOL_TIERS: [Tier; 3] = [Tier::Easy, Tier::Medium, Tier::Hard];

/// R9411000: the tiers marked for a pool's next pass, in `POOL_TIERS`' order.
#[derive(Default)]
pub(crate) struct Wanted([AtomicBool; POOL_TIERS.len()]);

impl Wanted {
    fn of(&self, tier: Tier) -> Option<&AtomicBool> {
        let at = POOL_TIERS.iter().position(|pooled| *pooled == tier)?;
        self.0.get(at)
    }

    /// Marks `tier`, an account having few of its puzzles left.
    pub(crate) fn mark(&self, tier: Tier) {
        if let Some(mark) = self.of(tier) {
            mark.store(true, Ordering::Relaxed);
        }
    }

    /// Whether `tier` was marked, the mark cleared.
    pub(crate) fn take(&self, tier: Tier) -> bool {
        self.of(tier)
            .is_some_and(|mark| mark.swap(false, Ordering::Relaxed))
    }
}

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
            daily::make_today::<CardDaily>(&app).await;
            let battlegrounds = battlegrounds::is_open(&app);
            if battlegrounds {
                daily::make_today::<BgDaily>(&app).await;
            }
            let mut passed = pass(&app, generator).await.map(|_| ());
            if battlegrounds {
                // R9973000: run whatever the pass before it came to; the turn is failing when either is.
                passed = passed.and(battlegrounds::puzzles::pool::pass(&app).await.map(|_| ()));
            }
            let _ = passes.track(passed);
        }
        tokio::time::sleep(Duration::from_millis(PUZZLE_POOL_PASS_MS)).await;
    }
}

/// R9576000: when the newest API requests arrived, one more of them kept than a quiet server answers in
/// `PUZZLE_POOL_QUIET_MS`, so the oldest one kept tells.
#[derive(Default)]
pub(crate) struct RecentRequests(Mutex<VecDeque<i64>>);

impl RecentRequests {
    pub(crate) fn note(&self, at: i64) {
        let mut times = lock(&self.0);
        times.push_back(at);
        if times.len() > PUZZLE_POOL_QUIET_REQUESTS_MAX + 1 {
            times.pop_front();
        }
    }

    fn too_many(&self, now: i64) -> bool {
        let times = lock(&self.0);
        times.len() > PUZZLE_POOL_QUIET_REQUESTS_MAX
            && times.front().is_some_and(|at| now - at < PUZZLE_POOL_QUIET_MS)
    }
}

/// R9576000: whether live play wants the machine. A finished game stays in memory until it is reaped.
pub(crate) fn busy(app: &Arc<App>) -> bool {
    app.puzzles.requests.too_many(now_ms())
        || games_in_memory(app).iter().any(|game| !game.finished)
        || battlegrounds::registry::registry(app).any_live()
}

/// What one pass did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassReport {
    pub made: usize,
    pub refused: usize,
}

/// The goal families a tier generates (§17.5): Hard's are the lab's alone (R9689000).
pub(super) fn families(tier: Tier) -> Vec<GoalFamily> {
    GoalFamily::of_tier(tier).to_vec()
}

/// One pass over the tiers, cut short while the server is busy (R9576000).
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
        let wanted = app.puzzles.wanted.take(tier);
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
            // R9576000: asked before every batch, the last one's rest over. A marked tier cut short keeps
            // its mark (R9411000).
            if busy(app) {
                if wanted {
                    app.puzzles.wanted.mark(tier);
                }
                return Ok(report);
            }
            let started = tokio::time::Instant::now();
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
            let done = futures_util::future::join_all(jobs).await;
            let took = started.elapsed();
            for (seed, family, made) in done {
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
            rest(took).await;
        }
    }
    Ok(report)
}

/// R9576000: the pause that follows a batch of seeds which took `took` to generate.
pub(crate) async fn rest(took: Duration) {
    let rest = took * PUZZLE_GENERATE_REST_TIMES;
    // A sleep of no time still waits out the clock's tick.
    if !rest.is_zero() {
        tokio::time::sleep(rest).await;
    }
}
