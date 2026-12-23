//! R8356003: the puzzle pool loop (`src/puzzles/pool.rs`) on a paused clock and the fake store, with a cheap
//! generator standing in for `jackioh_run::puzzle::generate`, whose Medium and Hard runs take minutes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jackioh_run::config::SOLVER_NODES_EASY;
use jackioh_run::puzzle::{Generated, GoalFamily, RatingFeatures, Refused, Tier, band, solve_puzzle};
use jackioh_server::app::{App, run_to_end, serve_until};
use jackioh_server::config::{
    PUZZLE_GENERATE_PER_PASS, PUZZLE_POOL_BUCKET_WIDTH, PUZZLE_POOL_LOW_WATER, PUZZLE_POOL_PASS_MS,
    PUZZLE_POOL_TIER_MAX,
};
use jackioh_server::puzzles::pool::{POOL_TIERS, pass, run_pool_with};

use crate::support::deps::{empty_test_app, record_logs};
use crate::support::puzzles::solved_puzzle;
use crate::support::store::{fake_lock, q};
use crate::support::test_app::TEST_POOL_REFUSAL;

/// More passes than filling every bucket takes, so a pool that never fills fails rather than hangs.
const MAX_PASSES: usize = 400;

/// A puzzle of `tier` rated where its seed's hash lands in the band, as the generator's rating lands where
/// the deal does.
fn stub(seed: &str, tier: Tier, _family: GoalFamily, _version: &str) -> Result<Generated, Refused> {
    let (low, high) = band(tier);
    let hash = seed
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
    let span = u64::try_from(high - low + 1).unwrap_or(1);
    let mut puzzle = solved_puzzle(&format!("puzzle-{seed}"), tier);
    puzzle.rating = low + i32::try_from(hash % span).unwrap_or(0);
    let report = solve_puzzle(&puzzle, SOLVER_NODES_EASY).expect("the position builds");
    Ok(Generated { puzzle, report, features: RatingFeatures::default(), candidates: 1, nodes: 1 })
}

async fn buckets(app: &App, tier: Tier) -> Vec<i64> {
    let (low, high) = band(tier);
    q!(app, puzzles_bucket_counts(tier, low, high, PUZZLE_POOL_BUCKET_WIDTH))
}

async fn stocked(app: &App) -> bool {
    for tier in POOL_TIERS {
        if buckets(app, tier).await.iter().any(|count| *count < PUZZLE_POOL_LOW_WATER) {
            return false;
        }
    }
    true
}

async fn stored(app: &App) -> usize {
    fake_lock(app).await.tables.puzzles.puzzles.len()
}

async fn one_pass_later() {
    tokio::time::sleep(Duration::from_millis(PUZZLE_POOL_PASS_MS)).await;
}

async fn wait_until_stocked(app: &Arc<App>) {
    for _ in 0..MAX_PASSES {
        if stocked(app).await {
            return;
        }
        one_pass_later().await;
    }
    panic!("the pool never stocked every bucket");
}

#[tokio::test]
async fn r8356003_the_pool_keeps_a_bucket_at_its_low_water() {
    tokio::time::pause();
    let app = empty_test_app().await;
    // One pass makes at most its seeds' worth for each short tier.
    let first = pass(&app, stub).await.expect("a pass");
    assert_eq!(first.made, PUZZLE_GENERATE_PER_PASS * POOL_TIERS.len(), "{first:?}");
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), stub));
    wait_until_stocked(&app).await;
    // A stocked pool makes nothing more.
    one_pass_later().await;
    let full = stored(&app).await;
    for _ in 0..3 {
        one_pass_later().await;
    }
    assert_eq!(stored(&app).await, full);
    assert_eq!(pass(&app, stub).await.expect("a pass").made, 0);
    // A bucket emptied (each of its puzzles retired) is stocked again.
    let (low, _) = band(Tier::Easy);
    let lowest: Vec<String> = fake_lock(&app)
        .await
        .tables
        .puzzles
        .puzzles
        .iter()
        .filter(|row| {
            row.puzzle.tier == Tier::Easy && row.glicko.rating < f64::from(low + PUZZLE_POOL_BUCKET_WIDTH)
        })
        .map(|row| row.puzzle.id.clone())
        .collect();
    assert!(lowest.len() as i64 >= PUZZLE_POOL_LOW_WATER, "{}", lowest.len());
    for id in &lowest {
        q!(app, puzzles_retire(id, 1, "rules_changed"));
    }
    assert_eq!(buckets(&app, Tier::Easy).await[0], 0);
    wait_until_stocked(&app).await;
    assert!(buckets(&app, Tier::Easy).await[0] >= PUZZLE_POOL_LOW_WATER);
    looping.abort();
}

/// `stub`, but never in the band's lowest bucket, as the generator's checks keep some buckets out of reach.
fn never_lowest(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    let mut made = stub(seed, tier, family, version)?;
    let (low, _) = band(tier);
    made.puzzle.rating = made.puzzle.rating.max(low + PUZZLE_POOL_BUCKET_WIDTH);
    Ok(made)
}

async fn wait_until_stored(app: &App, count: usize) {
    for _ in 0..MAX_PASSES {
        if stored(app).await >= count {
            break;
        }
        one_pass_later().await;
    }
    // Passes past the ceiling make nothing.
    for _ in 0..3 {
        one_pass_later().await;
    }
    assert_eq!(stored(app).await, count);
}

#[tokio::test]
async fn r8356003_a_bucket_never_reached_stops_at_the_tier_ceiling() {
    tokio::time::pause();
    let app = empty_test_app().await;
    let ceiling = usize::try_from(PUZZLE_POOL_TIER_MAX).expect("a count") * POOL_TIERS.len();
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), never_lowest));
    wait_until_stored(&app, ceiling).await;
    for tier in POOL_TIERS {
        let counts = buckets(&app, tier).await;
        assert_eq!((counts[0], counts.iter().sum::<i64>()), (0, PUZZLE_POOL_TIER_MAX), "{counts:?}");
        // The ceiling leaves every bucket the room to be stocked.
        assert!(PUZZLE_POOL_TIER_MAX >= PUZZLE_POOL_LOW_WATER * counts.len() as i64);
    }
    // Retired puzzles make room for as many, not a whole pass's worth.
    let retired = PUZZLE_GENERATE_PER_PASS + 1;
    let ids: Vec<String> = fake_lock(&app)
        .await
        .tables
        .puzzles
        .puzzles
        .iter()
        .take(retired)
        .map(|row| row.puzzle.id.clone())
        .collect();
    for id in &ids {
        q!(app, puzzles_retire(id, 1, "rules_changed"));
    }
    wait_until_stored(&app, ceiling + retired).await;
    looping.abort();
}

static SLOW_TIER_ASKED: AtomicBool = AtomicBool::new(false);

/// `stub` for Easy; a Medium or Hard seed is noted, takes a while and is refused, as the real ones are.
fn slow_past_easy(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    if tier == Tier::Easy {
        return stub(seed, tier, family, version);
    }
    SLOW_TIER_ASKED.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(5));
    Err(Refused { reason: "slow".to_string(), candidates: 0, nodes: 0, dropped: Vec::new() })
}

#[tokio::test]
async fn r8356003_a_slow_tier_never_holds_back_easy() {
    tokio::time::pause();
    let app = empty_test_app().await;
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), slow_past_easy));
    for _ in 0..MAX_PASSES {
        if buckets(&app, Tier::Easy).await.iter().all(|count| *count >= PUZZLE_POOL_LOW_WATER) {
            break;
        }
        one_pass_later().await;
    }
    let counts = buckets(&app, Tier::Easy).await;
    assert!(counts.iter().all(|count| *count >= PUZZLE_POOL_LOW_WATER), "{counts:?}");
    assert!(!SLOW_TIER_ASKED.load(Ordering::SeqCst), "a Medium or Hard seed ran");
    looping.abort();
}

#[tokio::test]
async fn r8356003_the_pool_runs_nothing_while_closed() {
    tokio::time::pause();
    let app = empty_test_app().await;
    app.puzzles.set_open(false);
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), stub));
    for _ in 0..3 {
        one_pass_later().await;
    }
    assert_eq!(stored(&app).await, 0);
    // Opened, the next pass stocks it.
    app.puzzles.set_open(true);
    one_pass_later().await;
    one_pass_later().await;
    assert!(stored(&app).await > 0);
    looping.abort();
}

static HELD: AtomicBool = AtomicBool::new(false);
static RELEASED: AtomicBool = AtomicBool::new(false);
static ENDED: AtomicBool = AtomicBool::new(false);
/// How long a held generation lasts unreleased, so a server that waits for it fails rather than hangs.
const HELD_FOR: Duration = Duration::from_secs(20);

/// A generation that runs past the shutdown, as a real Medium or Hard one does.
fn held(_seed: &str, _tier: Tier, _family: GoalFamily, _version: &str) -> Result<Generated, Refused> {
    HELD.store(true, Ordering::SeqCst);
    let started = std::time::Instant::now();
    while !RELEASED.load(Ordering::SeqCst) && started.elapsed() < HELD_FOR {
        std::thread::sleep(Duration::from_millis(5));
    }
    ENDED.store(true, Ordering::SeqCst);
    Err(Refused { reason: "held".to_string(), candidates: 0, nodes: 0, dropped: Vec::new() })
}

/// `run_to_end` is what `main` runs the server on: a drained server ends with a generation still running.
#[test]
fn r8356003_a_generation_still_running_never_holds_the_exit() {
    run_to_end(async {
        let app = empty_test_app().await;
        // The server's own pool stays shut; the held one runs beside it.
        app.puzzles.set_open(false);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let stocking = tokio::spawn(run_pool_with(empty_test_app().await, held));
        let stop = async {
            while !HELD.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        serve_until(app, listener, stop, HELD_FOR).await.expect("the server drains");
        stocking.abort();
    })
    .expect("the runtime starts");
    assert!(HELD.load(Ordering::SeqCst), "no generation ran");
    assert!(!ENDED.load(Ordering::SeqCst), "the exit waited for the generation");
    RELEASED.store(true, Ordering::SeqCst);
}

/// How long the booted server below is given to run its pool's first pass, so a pool that never runs fails
/// rather than hangs.
const BOOTED_PASS_WITHIN: Duration = Duration::from_secs(60);

/// #8838: a test app's server, booted by `serve_until` as R6004000's and R2422000's tests boot it, opens its
/// pool and runs it on `refuse_every_seed`, so every seed it tries is refused at once and none of the real
/// generator's is left running for the test's runtime to wait on when it drops.
#[tokio::test]
async fn a_test_apps_booted_pool_refuses_every_seed_at_once() {
    let app = empty_test_app().await;
    assert!(app.puzzles.is_open(), "PREMISE: a test app's pool is open (E2E=1, R8356004)");
    let logs = record_logs();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
    let (stop, stopping) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serve_until(
        Arc::clone(&app),
        listener,
        async move {
            let _ = stopping.await;
        },
        Duration::from_secs(5),
    ));
    let deadline = tokio::time::Instant::now() + BOOTED_PASS_WITHIN;
    while logs.named("puzzles.pool.refused").len() < PUZZLE_GENERATE_PER_PASS {
        assert!(tokio::time::Instant::now() < deadline, "the booted pool ran no whole pass");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let _ = stop.send(());
    tokio::time::timeout(Duration::from_secs(10), server)
        .await
        .expect("serve_until ends inside the drain")
        .expect("serve_until's task ends")
        .expect("serve_until answers Ok");
    let refused = logs.named("puzzles.pool.refused");
    assert!(
        refused.iter().all(|entry| entry.data["data"]["reason"] == serde_json::json!(TEST_POOL_REFUSAL)),
        "a seed went to another generator: {:?}",
        refused.iter().map(|entry| &entry.data).collect::<Vec<_>>()
    );
    assert!(logs.named("puzzles.pool.panicked").is_empty());
    assert_eq!(stored(&app).await, 0, "the test app's pool stored a puzzle");
}
