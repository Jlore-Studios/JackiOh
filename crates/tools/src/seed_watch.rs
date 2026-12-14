//! The fuzz waves' watch (#3158): seeds run under rayon and the summary prints only at the end, so
//! the `fuzz` job's log named no seed. `watched` prints the done count and the longest-running seeds
//! to stderr each heartbeat; past the stall bound it names the seed with its replay command and hands
//! the stalled seeds back, so waves record them as failures (#7192) and other callers exit 1.
//! Only the wall clock is read, never by a game.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use rayon::prelude::*;

pub const HEARTBEAT_SECS: u64 = 60;

/// Seconds one seed may run before the wave stops as stalled (#3158); a healthy seed takes under 20 s, and a
/// stall stops within one heartbeat of passing it, inside the job's 90 minutes.
pub const SEED_STALL_BOUND_SECS: u64 = 600;

/// `JACKIOH_SEED_STALL_BOUND_SECS` overrides the bound in seconds; the stall test alone sets it.
pub const STALL_BOUND_ENV: &str = "JACKIOH_SEED_STALL_BOUND_SECS";

/// `JACKIOH_SEED_HEARTBEAT_SECS` overrides the heartbeat in seconds; the stall test alone sets it.
pub const HEARTBEAT_ENV: &str = "JACKIOH_SEED_HEARTBEAT_SECS";

pub const IN_FLIGHT_SHOWN: usize = 3;

/// What `watched` hands back: each seed's result in seed order, plus the stalled seeds.
pub struct WatchOutcome<T> {
    /// One entry per seed in seed order; `None` where the wave stopped early.
    pub results: Vec<Option<T>>,
    /// Seeds with no result, longest-stalled first; empty when the wave finished.
    pub stalled: Vec<u32>,
}

impl<T> WatchOutcome<T> {
    /// Completed results in seed order; on a stall exit 1 with no failure object (#7192).
    pub fn into_complete_or_exit(self) -> Vec<T> {
        if !self.stalled.is_empty() {
            std::process::exit(1);
        }
        self.results
            .into_iter()
            .map(|result| result.expect("a finished wave leaves no seed without a result"))
            .collect()
    }
}

/// The stall bound, from the env or `SEED_STALL_BOUND_SECS`.
pub(crate) fn stall_bound() -> Duration {
    read_secs(STALL_BOUND_ENV).unwrap_or_else(|| Duration::from_secs(SEED_STALL_BOUND_SECS))
}

/// The heartbeat, from the env or `HEARTBEAT_SECS`.
fn heartbeat_interval() -> Duration {
    read_secs(HEARTBEAT_ENV).unwrap_or_else(|| Duration::from_secs(HEARTBEAT_SECS))
}

fn read_secs(name: &str) -> Option<Duration> {
    let secs: f64 = std::env::var(name).ok()?.parse().ok()?;
    (secs.is_finite() && secs >= 0.0).then(|| Duration::from_secs_f64(secs))
}

#[derive(Default)]
struct Watch {
    running: Mutex<IndexMap<u32, Instant>>,
    done: AtomicU32,
    slowest: Mutex<Option<(u32, Duration)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn watched<T: Send + 'static>(
    label: &str,
    from: u32,
    ran: u32,
    reproduce: impl Fn(u32) -> String + Sync,
    run: impl Fn(u32) -> T + Sync + Send + 'static,
) -> WatchOutcome<T> {
    watched_with(
        label,
        from,
        ran,
        reproduce,
        run,
        stall_bound(),
        heartbeat_interval(),
    )
}

/// `watched` with an explicit bound and heartbeat, for tests that stall a wave fast.
fn watched_with<T: Send + 'static>(
    label: &str,
    from: u32,
    ran: u32,
    reproduce: impl Fn(u32) -> String + Sync,
    run: impl Fn(u32) -> T + Sync + Send + 'static,
    bound: Duration,
    heartbeat: Duration,
) -> WatchOutcome<T> {
    // Seeds run on a detached worker thread, one result a slot, so the watch can stop at the bound
    // while one hangs; the worker is left running and the process exit ends it.
    let watch = Arc::new(Watch::default());
    let slots: Arc<Vec<Mutex<Option<T>>>> = Arc::new((0..ran).map(|_| Mutex::new(None)).collect());
    let (done, finished) = mpsc::channel::<()>();
    let reproduce = &reproduce;
    let started = Instant::now();
    let mut worker = Some(std::thread::spawn({
        let watch = Arc::clone(&watch);
        let slots = Arc::clone(&slots);
        move || {
            (from..from + ran).into_par_iter().for_each(|seed| {
                let began = Instant::now();
                lock(&watch.running).insert(seed, began);
                let result = run(seed);
                lock(&watch.running).swap_remove(&seed);
                watch.done.fetch_add(1, Ordering::Relaxed);
                keep_slowest(&mut lock(&watch.slowest), seed, began.elapsed());
                *lock(&slots[(seed - from) as usize]) = Some(result);
            });
            let _ = done.send(());
        }
    }));
    let stalled = loop {
        match finished.recv_timeout(heartbeat) {
            Ok(()) => {
                // A finished wave reads as before; a seed panic still panics here.
                if let Some(Err(payload)) = worker.take().map(|handle| handle.join()) {
                    std::panic::resume_unwind(payload);
                }
                eprintln!(
                    "{}",
                    finished_line(label, ran, started.elapsed(), *lock(&watch.slowest))
                );
                break Vec::new();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                let ages: Vec<(u32, Duration)> = lock(&watch.running)
                    .iter()
                    .map(|(seed, began)| (*seed, now.duration_since(*began)))
                    .collect();
                if let Some(line) = stall_line(label, &ages, bound, reproduce) {
                    eprintln!("{line}");
                    // The worker is left running; dropping its handle detaches it.
                    break longest_first(&ages)
                        .into_iter()
                        .filter(|(_, age)| *age > bound)
                        .map(|(seed, _)| seed)
                        .collect();
                }
                let done = watch.done.load(Ordering::Relaxed);
                eprintln!("{}", heartbeat_line(label, done, ran, started.elapsed(), &ages));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // The worker died unfinished: a seed panic outside any `catch_unwind`.
                if let Some(Err(payload)) = worker.take().map(|handle| handle.join()) {
                    std::panic::resume_unwind(payload);
                }
                break Vec::new();
            }
        }
    };
    let mut results = Vec::with_capacity(ran as usize);
    for slot in slots.iter() {
        results.push(lock(slot).take());
    }
    WatchOutcome { results, stalled }
}

fn longest_first(ages: &[(u32, Duration)]) -> Vec<(u32, Duration)> {
    let mut sorted = ages.to_vec();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    sorted
}

fn stall_line(
    label: &str,
    ages: &[(u32, Duration)],
    bound: Duration,
    reproduce: &dyn Fn(u32) -> String,
) -> Option<String> {
    let (seed, age) = *longest_first(ages).first()?;
    (age > bound).then(|| {
        format!(
            "[{label}] seed {seed} has run {}s, past SEED_STALL_BOUND_SECS ({}s): it stalled, so the wave stops here, failing\n  reproduce: {}",
            age.as_secs(),
            bound.as_secs(),
            reproduce(seed)
        )
    })
}

fn heartbeat_line(label: &str, done: u32, ran: u32, elapsed: Duration, ages: &[(u32, Duration)]) -> String {
    let longest: Vec<String> = longest_first(ages)
        .into_iter()
        .take(IN_FLIGHT_SHOWN)
        .map(|(seed, age)| format!("seed {seed} ({}s)", age.as_secs()))
        .collect();
    let list = if longest.is_empty() {
        "none".to_string()
    } else {
        longest.join(", ")
    };
    format!(
        "[{label}] {done} of {ran} seeds done in {}s; running longest: {list}",
        elapsed.as_secs()
    )
}

fn keep_slowest(slowest: &mut Option<(u32, Duration)>, seed: u32, took: Duration) {
    let replaces = match *slowest {
        None => true,
        Some((kept, kept_took)) => took > kept_took || (took == kept_took && seed < kept),
    };
    if replaces {
        *slowest = Some((seed, took));
    }
}

fn finished_line(label: &str, ran: u32, elapsed: Duration, slowest: Option<(u32, Duration)>) -> String {
    let slowest = slowest.map_or_else(
        || "none".to_string(),
        |(seed, took)| format!("seed {seed}, {}ms", took.as_millis()),
    );
    format!(
        "[{label}] {ran} seeds in {}s; slowest: {slowest}",
        elapsed.as_secs()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn fuzz_command(seed: u32) -> String {
        format!("cargo jackioh fuzz --from {seed} --seeds 1")
    }

    #[test]
    fn a_watched_wave_returns_every_result_in_seed_order() {
        let expected: Vec<u32> = (5..45).map(|s| s * 3).collect();
        let outcome = watched("test", 5, 40, |s| format!("again {s}"), |s| s * 3);
        assert!(outcome.stalled.is_empty());
        assert_eq!(
            outcome.results,
            expected.iter().copied().map(Some).collect::<Vec<_>>()
        );
        let one_thread = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let alone = one_thread.install(|| watched("test", 5, 40, |s| format!("again {s}"), |s| s * 3));
        assert!(alone.stalled.is_empty());
        assert_eq!(
            alone.results,
            expected.iter().copied().map(Some).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_stall_hands_back_the_longest_stalled_seed_with_completed_results() {
        let outcome = watched_with(
            "test",
            5,
            4,
            |s| format!("again {s}"),
            |seed| {
                if seed == 7 {
                    loop {
                        std::thread::park();
                    }
                }
                seed * 3
            },
            Duration::from_millis(100),
            Duration::from_millis(10),
        );
        assert_eq!(outcome.stalled, vec![7]);
        assert_eq!(outcome.results, vec![Some(15), Some(18), None, Some(24)]);
    }

    #[test]
    fn a_seed_past_the_bound_is_named_with_its_command() {
        let ages = [(3, secs(5)), (812, secs(601)), (9, secs(700))];
        let line = stall_line("w", &ages, secs(600), &fuzz_command).expect("seed 9 is past the bound");
        assert!(line.contains("seed 9 has run 700s"), "{line}");
        assert!(line.contains("SEED_STALL_BOUND_SECS (600s)"), "{line}");
        assert!(
            line.contains("reproduce: cargo jackioh fuzz --from 9 --seeds 1"),
            "{line}"
        );
    }

    #[test]
    fn no_seed_at_or_under_the_bound_is_a_stall() {
        assert_eq!(stall_line("w", &[(1, secs(600))], secs(600), &fuzz_command), None);
        assert_eq!(stall_line("w", &[], secs(600), &fuzz_command), None);
    }

    #[test]
    fn a_heartbeat_counts_the_done_seeds_and_names_the_longest_running() {
        let ages = [(1, secs(1)), (2, secs(9)), (3, secs(4)), (4, secs(9))];
        assert_eq!(
            heartbeat_line("w", 1200, 2500, secs(300), &ages),
            "[w] 1200 of 2500 seeds done in 300s; running longest: seed 2 (9s), seed 4 (9s), seed 3 (4s)"
        );
        assert!(
            heartbeat_line("w", 2500, 2500, secs(520), &[]).ends_with("running longest: none"),
            "{}",
            heartbeat_line("w", 2500, 2500, secs(520), &[])
        );
    }

    #[test]
    fn the_slowest_seed_is_kept_and_a_tie_keeps_the_lower_seed() {
        let mut slowest = None;
        keep_slowest(&mut slowest, 9, Duration::from_millis(1500));
        keep_slowest(&mut slowest, 4, Duration::from_millis(900));
        assert_eq!(slowest, Some((9, Duration::from_millis(1500))));
        keep_slowest(&mut slowest, 7, Duration::from_millis(1500));
        assert_eq!(slowest, Some((7, Duration::from_millis(1500))));
        keep_slowest(&mut slowest, 8, Duration::from_millis(1500));
        assert_eq!(slowest, Some((7, Duration::from_millis(1500))));
        assert_eq!(
            finished_line("w", 40, secs(12), slowest),
            "[w] 40 seeds in 12s; slowest: seed 7, 1500ms"
        );
        assert_eq!(
            finished_line("w", 40, secs(12), None),
            "[w] 40 seeds in 12s; slowest: none"
        );
    }
}
