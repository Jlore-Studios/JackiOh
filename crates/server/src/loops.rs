//! The background loops' supervisor. `app::serve` spawns each loop through `spawn_supervised`: SPEC §9.5's
//! matchmaker sweep, series sweeper and reaper, the retention purge, the bot pool (R1454) and the store's
//! heartbeat. A panic out of a loop is logged as `loop.crashed`, and a return (every loop runs until
//! aborted) as `loop.returned`, both alerts; either way the loop restarts `LOOP_RESTART_DELAY_SECONDS`
//! later. The sweeps feed each step's result to a `FailingStreak`, which raises one alert for a step that
//! fails on every pass. `api::http::RouteHealth` shares `FailureRun`, its counting core.
//!
//! The panic is caught on each poll of the loop's future (`catch_unwind`), as `actor/registry.rs` does, so
//! aborting the returned handle stops the loop and the supervisor: an abort during the restart wait starts
//! no replacement.

use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::task::Poll;
use std::time::Duration;

use tokio::task::JoinHandle;

use crate::actor::registry::panic_text;
use crate::app::now_ms;
use crate::config::{LOOP_FAILING_ALERT_MS, LOOP_FAILING_ALERT_PASSES, LOOP_RESTART_DELAY_SECONDS};

/// Spawns `run(context.clone())`, restarted with a fresh clone each time it panics or returns.
pub fn spawn_supervised<T, F, Fut>(name: &'static str, context: T, run: F) -> JoinHandle<()>
where
    T: Clone + Send + 'static,
    F: Fn(T) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        loop {
            let mut running = Box::pin(run(context.clone()));
            // `AssertUnwindSafe`: a loop that panicked is dropped, never polled again.
            let crashed = std::future::poll_fn(|cx| {
                match catch_unwind(AssertUnwindSafe(|| running.as_mut().poll(cx))) {
                    Ok(Poll::Pending) => Poll::Pending,
                    Ok(Poll::Ready(())) => Poll::Ready(None),
                    Err(payload) => Poll::Ready(Some(payload)),
                }
            })
            .await;
            drop(running);
            match crashed {
                Some(payload) => {
                    tracing::error!(event = "loop.crashed", alert = true, "loop" = name, message = %panic_text(payload));
                }
                None => tracing::error!(event = "loop.returned", alert = true, "loop" = name),
            }
            tokio::time::sleep(Duration::from_secs(
                u64::try_from(LOOP_RESTART_DELAY_SECONDS).unwrap_or(0),
            ))
            .await;
            tracing::warn!(event = "loop.restarted", "loop" = name);
        }
    })
}

/// A run of failures with no success between, and whether it has alerted: the core of `FailingStreak` and
/// `api::http::RouteHealth`.
#[derive(Default)]
pub(crate) struct FailureRun {
    count: u32,
    since: i64,
    alerted: bool,
}

impl FailureRun {
    /// One failure at `now`. Answers the run's count and span once, when it completes a run of at least
    /// `min_count` over at least `min_span_ms`.
    pub(crate) fn failed(&mut self, now: i64, min_count: u32, min_span_ms: i64) -> Option<(u32, i64)> {
        if self.count == 0 {
            self.since = now;
        }
        self.count = self.count.saturating_add(1);
        if self.alerted || self.count < min_count || now - self.since < min_span_ms {
            return None;
        }
        self.alerted = true;
        Some((self.count, now - self.since))
    }

    pub(crate) fn ok(&mut self, now: i64) -> Option<(u32, i64)> {
        let ended = self.alerted.then(|| (self.count, now - self.since));
        *self = Self::default();
        ended
    }
}

/// One sweep step's run of failed passes. Once the step has failed on at least `LOOP_FAILING_ALERT_PASSES`
/// passes in a row over at least `LOOP_FAILING_ALERT_MS`, it raises one alert, `<step>.failing`; the next
/// success logs `<step>.recovered` at info, only for a streak that alerted, and a later streak alerts again.
///
/// The count lives in the loop's future, so a restart starts it afresh, as `ALERT_WINDOW_MS`'s is per
/// process.
pub struct FailingStreak {
    step: &'static str,
    failing_event: String,
    recovered_event: String,
    run: FailureRun,
}

impl FailingStreak {
    pub fn new(step: &'static str) -> Self {
        Self {
            step,
            failing_event: format!("{step}.failing"),
            recovered_event: format!("{step}.recovered"),
            run: FailureRun::default(),
        }
    }

    pub fn track<T, E: std::fmt::Display>(&mut self, result: Result<T, E>) -> Result<T, E> {
        match &result {
            Ok(_) => self.ok(),
            Err(error) => self.failed(&error.to_string()),
        }
        result
    }

    pub fn failed(&mut self, message: &str) {
        if let Some((passes, failing_for)) =
            self.run
                .failed(now_ms(), LOOP_FAILING_ALERT_PASSES, LOOP_FAILING_ALERT_MS)
        {
            tracing::error!(
                event = self.failing_event.as_str(),
                alert = true,
                step = self.step,
                passes = passes,
                failingForMs = failing_for,
                message = %message
            );
        }
    }

    pub fn ok(&mut self) {
        if let Some((passes, failed_for)) = self.run.ok(now_ms()) {
            tracing::info!(
                event = self.recovered_event.as_str(),
                step = self.step,
                passes = passes,
                failedForMs = failed_for
            );
        }
    }
}
