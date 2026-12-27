//! R1443: the two limits of a sign-in by username, each `USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW` tries in
//! `USERNAME_SIGN_IN_WINDOW_SECONDS`.
//!
//! The name's counts every try, since it is what stops guessing. The address's counts only the tries
//! refused: a school is one address, and its good sign-ins must not spend each other's. A try still
//! takes its slot in the address's window before anything is read (R4008000: the check and the count
//! are one step, so tries sent at once cannot all pass), and gives it back unless it was refused.
//! While the window is full only because some of its tries are still running, the next one waits for
//! one of them to end. Kept in memory, per `App`, like the other per-address limits of §9.8.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use indexmap::IndexMap;
use tokio::sync::Notify;
use tokio::time::{Instant, timeout_at};

use crate::api::http::{RateLimiter, create_rate_limiter, lock};
use crate::app::now_ms;
use crate::config::{
    AUTH_PROVIDER_TIMEOUT_SECONDS, USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW, USERNAME_SIGN_IN_WINDOW_MS,
};

/// One address's tries that have not ended.
#[derive(Default)]
struct Running {
    tries: usize,
    /// Told each time one of them ends.
    ended: Arc<Notify>,
}

/// The limits of the username sign-in, one per `App`.
pub struct SignInLimits {
    per_address: RateLimiter,
    per_name: RateLimiter,
    /// Only the addresses with a try running, so it never grows past them.
    running: Mutex<IndexMap<String, Running>>,
}

impl Default for SignInLimits {
    fn default() -> Self {
        SignInLimits {
            per_address: create_rate_limiter(
                USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW,
                USERNAME_SIGN_IN_WINDOW_MS,
            ),
            per_name: create_rate_limiter(USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW, USERNAME_SIGN_IN_WINDOW_MS),
            running: Mutex::new(IndexMap::new()),
        }
    }
}

/// Why a try may not go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInRefusal {
    /// The limit is spent, for this long (R192).
    Spent { retry_after_ms: i64 },
    /// The tries ahead of it did not end within `AUTH_PROVIDER_TIMEOUT_SECONDS`.
    Busy,
}

impl SignInLimits {
    /// One try's slot in `key`'s address window. It waits while the window is full and a try in it is
    /// still running, and is refused once every slot is a counted one.
    pub async fn address_slot(&self, key: &str) -> Result<AddressSlot<'_>, SignInRefusal> {
        let deadline = Instant::now() + Duration::from_secs(AUTH_PROVIDER_TIMEOUT_SECONDS as u64);
        loop {
            let ended;
            let notified;
            {
                let mut running = lock(&self.running);
                let now = now_ms();
                if self.per_address.allow(key, now) {
                    running.entry(key.to_string()).or_default().tries += 1;
                    return Ok(AddressSlot {
                        limits: self,
                        key: key.to_string(),
                        at: now,
                    });
                }
                let Some(ahead) = running.get(key) else {
                    return Err(SignInRefusal::Spent {
                        retry_after_ms: self.per_address.retry_after_ms(key, now),
                    });
                };
                ended = Arc::clone(&ahead.ended);
                // Made under the lock every ending try takes, so no `notify_waiters` is missed.
                notified = ended.notified();
            }
            if timeout_at(deadline, notified).await.is_err() {
                return Err(SignInRefusal::Busy);
            }
        }
    }

    /// Counts one try at a name, right or wrong, or refuses it once the name's window is full.
    pub fn name_try(&self, key: &str) -> Result<(), SignInRefusal> {
        let now = now_ms();
        if self.per_name.allow(key, now) {
            return Ok(());
        }
        Err(SignInRefusal::Spent {
            retry_after_ms: self.per_name.retry_after_ms(key, now),
        })
    }
}

/// One running try's slot. Dropped, it stays counted: that is a refusal, or a caller who left before
/// the answer. `give_back` uncounts it.
pub struct AddressSlot<'a> {
    limits: &'a SignInLimits,
    key: String,
    at: i64,
}

impl AddressSlot<'_> {
    /// The try was not refused, so the address is not charged for it.
    pub fn give_back(self) {
        self.limits.per_address.give_back(&self.key, self.at);
    }
}

impl Drop for AddressSlot<'_> {
    fn drop(&mut self) {
        let mut running = lock(&self.limits.running);
        if let Some(entry) = running.get_mut(&self.key) {
            entry.tries -= 1;
            entry.ended.notify_waiters();
            if entry.tries == 0 {
                running.swap_remove(&self.key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "address:test";

    /// A full window of running tries.
    async fn full(limits: &SignInLimits) -> Vec<AddressSlot<'_>> {
        let mut slots = Vec::new();
        for _ in 0..USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW {
            slots.push(limits.address_slot(KEY).await.expect("a slot"));
        }
        slots
    }

    /// The next try, running apart: `None` once it has a slot, else why not. It is waiting on return.
    async fn waiter(limits: &Arc<SignInLimits>) -> tokio::task::JoinHandle<Option<SignInRefusal>> {
        let limits = Arc::clone(limits);
        let handle = tokio::spawn(async move { limits.address_slot(KEY).await.err() });
        tokio::task::yield_now().await;
        assert!(
            !handle.is_finished(),
            "a full window with tries running makes the next wait"
        );
        handle
    }

    #[tokio::test(start_paused = true)]
    async fn r1443_a_try_given_back_frees_a_slot_for_a_waiter() {
        let limits = Arc::new(SignInLimits::default());
        let mut slots = full(&limits).await;
        let next = waiter(&limits).await;
        slots.pop().expect("a slot").give_back();
        assert_eq!(next.await.expect("the waiter ends"), None);
    }

    #[tokio::test(start_paused = true)]
    async fn r1443_a_dropped_try_keeps_its_slot_and_wakes_the_waiters() {
        let limits = Arc::new(SignInLimits::default());
        let mut slots = full(&limits).await;
        let next = waiter(&limits).await;
        let last = slots.pop();
        drop(slots);
        tokio::task::yield_now().await;
        assert!(!next.is_finished(), "one is still running");
        drop(last);
        let refusal = next.await.expect("the waiter ends");
        assert!(
            matches!(refusal, Some(SignInRefusal::Spent { retry_after_ms }) if retry_after_ms > 0),
            "{refusal:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1443_a_wait_ends_at_the_provider_timeout() {
        let limits = SignInLimits::default();
        let _slots = full(&limits).await;
        let started = Instant::now();
        assert_eq!(limits.address_slot(KEY).await.err(), Some(SignInRefusal::Busy));
        assert_eq!(
            started.elapsed(),
            Duration::from_secs(AUTH_PROVIDER_TIMEOUT_SECONDS as u64)
        );
    }

    #[tokio::test]
    async fn r1443_an_idle_address_is_forgotten() {
        let limits = SignInLimits::default();
        let first = limits.address_slot(KEY).await.expect("a slot");
        let second = limits.address_slot(KEY).await.expect("a slot");
        first.give_back();
        assert_eq!(lock(&limits.running).len(), 1, "one still runs");
        second.give_back();
        assert!(lock(&limits.running).is_empty());
        assert_eq!(limits.per_address.size(), 0, "nothing counted, nothing kept");
        // A refused try stays counted, with nothing running.
        drop(limits.address_slot(KEY).await.expect("a slot"));
        assert!(lock(&limits.running).is_empty());
        assert_eq!(limits.per_address.size(), 1);
    }
}
