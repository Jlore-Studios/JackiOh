//! Wave watch (#3158): heartbeat to stderr; past the bound hand back stalled seeds (#7192).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use rayon::prelude::*;

pub const HEARTBEAT_SECS: u64 = 60;

/// Stall bound (#3158).
pub const SEED_STALL_BOUND_SECS: u64 = 600;

pub const STALL_BOUND_ENV: &str = "JACKIOH_SEED_STALL_BOUND_SECS";

pub const HEARTBEAT_ENV: &str = "JACKIOH_SEED_HEARTBEAT_SECS";

pub const IN_FLIGHT_SHOWN: usize = 3;

pub struct WatchOutcome<T> {
    pub results: Vec<Option<T>>,
    pub stalled: Vec<u32>,
}

impl<T> WatchOutcome<T> {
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

pub(crate) fn stall_bound() -> Duration {
    read_secs(STALL_BOUND_ENV).unwrap_or_else(|| Duration::from_secs(SEED_STALL_BOUND_SECS))
}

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

fn watched_with<T: Send + 'static>(
    label: &str,
    from: u32,
    ran: u32,
    reproduce: impl Fn(u32) -> String + Sync,
    run: impl Fn(u32) -> T + Sync + Send + 'static,
    bound: Duration,
    heartbeat: Duration,
) -> WatchOutcome<T> {
    // Seeds run on a pool of their own the caller's size, so a stalled one holds no shared thread.
    let threads = rayon::current_num_threads();
    let watch = Arc::new(Watch::default());
    let slots: Arc<Vec<Mutex<Option<T>>>> = Arc::new((0..ran).map(|_| Mutex::new(None)).collect());
    let (done, finished) = mpsc::channel::<()>();
    let reproduce = &reproduce;
    let started = Instant::now();
    let mut worker = Some(std::thread::spawn({
        let watch = Arc::clone(&watch);
        let slots = Arc::clone(&slots);
        move || {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("the wave's thread pool starts");
            pool.install(|| {
                (from..from + ran).into_par_iter().for_each(|seed| {
                    let began = Instant::now();
                    lock(&watch.running).insert(seed, began);
                    let result = run(seed);
                    lock(&watch.running).swap_remove(&seed);
                    watch.done.fetch_add(1, Ordering::Relaxed);
                    keep_slowest(&mut lock(&watch.slowest), seed, began.elapsed());
                    *lock(&slots[(seed - from) as usize]) = Some(result);
                });
            });
            let _ = done.send(());
        }
    }));
    let stalled = loop {
        match finished.recv_timeout(heartbeat) {
            Ok(()) => {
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
    fn a_wave_runs_on_a_pool_of_its_own_the_callers_size() {
        for threads in [1, 4] {
            let caller = Arc::new(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .unwrap(),
            );
            let probe = Arc::clone(&caller);
            let outcome = caller.install(|| {
                watched(
                    "test",
                    1,
                    8,
                    |s| format!("again {s}"),
                    move |_| (rayon::current_num_threads(), probe.current_thread_index()),
                )
            });
            assert!(outcome.stalled.is_empty());
            assert_eq!(
                outcome.results,
                vec![Some((threads, None)); 8],
                "{threads} threads"
            );
        }
    }

    #[test]
    fn a_stall_hands_back_the_longest_stalled_seed_with_completed_results() {
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let outcome = four.install(|| {
            watched_with(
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
                Duration::from_secs(1),
                Duration::from_millis(10),
            )
        });
        assert_eq!(outcome.stalled, vec![7]);
        assert_eq!(outcome.results, vec![Some(15), Some(18), None, Some(24)]);
        assert_eq!(four.install(|| (0..64u32).into_par_iter().sum::<u32>()), 2016);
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
