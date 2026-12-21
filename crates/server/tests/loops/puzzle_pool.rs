//! R8356003: the puzzle pool loop (`src/puzzles/pool.rs`) on a paused clock and the fake store, with a cheap
//! generator standing in for `jackioh_run::puzzle::generate`, whose Medium and Hard runs take minutes.

use std::sync::Arc;
use std::time::Duration;

use jackioh_run::config::SOLVER_NODES_EASY;
use jackioh_run::puzzle::{Generated, GoalFamily, RatingFeatures, Refused, Tier, band, solve_puzzle};
use jackioh_server::app::App;
use jackioh_server::config::{
    PUZZLE_GENERATE_PER_PASS, PUZZLE_POOL_BUCKET_WIDTH, PUZZLE_POOL_LOW_WATER, PUZZLE_POOL_PASS_MS,
};
use jackioh_server::puzzles::pool::{POOL_TIERS, pass, run_pool_with};

use crate::support::deps::empty_test_app;
use crate::support::puzzles::solved_puzzle;
use crate::support::store::{fake_lock, q};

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
