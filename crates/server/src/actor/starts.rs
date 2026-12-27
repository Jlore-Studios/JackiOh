//! The 1v1 starts in flight (SPEC §9.5; R9575000): a door that names a match before its actor stands holds a
//! `Starting` from before its claim to its end, made or undone, and whoever asks for that match meanwhile
//! waits for it. A waiter holds no lock and no database connection.

use std::sync::Mutex;
use std::time::Duration;

use indexmap::IndexMap;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::api::http::lock;
use crate::config::{MATCH_START_RECHECK_MS, MATCH_START_WAIT_SECONDS};

const WAIT: Duration = Duration::from_secs(MATCH_START_WAIT_SECONDS as u64);
const RECHECK: Duration = Duration::from_millis(MATCH_START_RECHECK_MS as u64);

#[derive(Default)]
pub struct Starts {
    running: Mutex<IndexMap<String, Running>>,
}

struct Running {
    profiles: Vec<String>,
    /// Never sent on: dropping it with the entry wakes every waiter.
    over: watch::Sender<()>,
}

/// How a wait for a start ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waited {
    /// No start of the match runs: it stands, was undone, or was never one.
    Over,
    /// The asker went away first.
    Unwanted,
    /// The start still runs after `MATCH_START_WAIT_SECONDS`.
    TooLong,
}

/// One start in flight; dropping it, by a return, a panic or a cut-off task, ends every wait for it.
#[must_use = "a start is waited for only while this is held"]
pub struct Starting<'a> {
    starts: &'a Starts,
    match_id: String,
}

impl Drop for Starting<'_> {
    fn drop(&mut self) {
        lock(&self.starts.running).swap_remove(&self.match_id);
    }
}

impl Starts {
    /// `match_id` is freshly minted, so no two starts share one.
    pub fn begin(&self, match_id: &str, profiles: &[&str]) -> Starting<'_> {
        let running = Running {
            profiles: profiles.iter().map(|id| (*id).to_string()).collect(),
            over: watch::channel(()).0,
        };
        lock(&self.running).insert(match_id.to_string(), running);
        Starting {
            starts: self,
            match_id: match_id.to_string(),
        }
    }

    /// Whether a start of `match_id` that seats `profile_id` is in flight.
    pub fn seats(&self, match_id: &str, profile_id: &str) -> bool {
        lock(&self.running)
            .get(match_id)
            .is_some_and(|running| running.profiles.iter().any(|id| id == profile_id))
    }

    /// Waits while a start of `match_id` runs, for as long as `wanted` answers yes (read every
    /// `MATCH_START_RECHECK_MS`) and at most `MATCH_START_WAIT_SECONDS`.
    pub async fn over(&self, match_id: &str, wanted: impl Fn() -> bool) -> Waited {
        let until = Instant::now() + WAIT;
        loop {
            let Some(mut over) = lock(&self.running)
                .get(match_id)
                .map(|running| running.over.subscribe())
            else {
                return Waited::Over;
            };
            if !wanted() {
                return Waited::Unwanted;
            }
            let now = Instant::now();
            if now >= until {
                return Waited::TooLong;
            }
            // An elapsed recheck and an ended start both go round: the entry decides.
            let _ = tokio::time::timeout_at(until.min(now + RECHECK), over.changed()).await;
        }
    }
}
