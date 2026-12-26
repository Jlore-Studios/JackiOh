//! R8356003: the puzzle pool loop (`src/puzzles/pool.rs`) on a paused clock and the fake store, with a cheap
//! generator standing in for `jackioh_run::puzzle::generate`, whose runs take seconds (R9092000 too).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use jackioh_run::config::SOLVER_NODES_EASY;
use jackioh_run::puzzle::{Generated, GoalFamily, RatingFeatures, Refused, Tier, band, solve_puzzle};
use jackioh_server::app::{App, run_to_end, serve_until};
use jackioh_server::config::{
    PUZZLE_DAILY_TRIES, PUZZLE_GENERATE_PER_PASS, PUZZLE_POOL_BUCKET_WIDTH, PUZZLE_POOL_LOW_WATER,
    PUZZLE_POOL_PASS_MS, PUZZLE_POOL_TIER_MAX,
};
use jackioh_server::db::store::StoreError;
use jackioh_server::puzzles::PuzzleKind;
use jackioh_server::puzzles::pool::{POOL_TIERS, pass, run_pool_with};
use serde_json::Value;

use crate::support::deps::{TEST_PUZZLE_REFUSAL, call, empty_test_app, live_app, record_logs};
use crate::support::puzzles::{bucket_middles, daily_stub, ids_of, solved_puzzle, stock, tried};
use crate::support::store::{Account, account, fail_on, fake_lock, q, stop_failing};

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
    let app = live_app().await;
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
    let app = live_app().await;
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

/// `stub` for Easy; a Medium or Hard seed takes a while and is refused.
fn slow_past_easy(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    if tier == Tier::Easy {
        return stub(seed, tier, family, version);
    }
    std::thread::sleep(Duration::from_millis(5));
    Err(Refused { reason: "slow".to_string(), candidates: 0, nodes: 0, dropped: Vec::new() })
}

#[tokio::test]
async fn r8356003_a_slow_tier_never_holds_back_easy() {
    tokio::time::pause();
    let app = live_app().await;
    // Each pass gives Easy its seeds in full, whatever the other tiers' come to.
    for _ in 0..3 {
        let report = pass(&app, slow_past_easy).await.expect("a pass");
        assert_eq!(report.made, PUZZLE_GENERATE_PER_PASS, "{report:?}");
        assert_eq!(report.refused, PUZZLE_GENERATE_PER_PASS * (POOL_TIERS.len() - 1), "{report:?}");
    }
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), slow_past_easy));
    for _ in 0..MAX_PASSES {
        if buckets(&app, Tier::Easy).await.iter().all(|count| *count >= PUZZLE_POOL_LOW_WATER) {
            break;
        }
        one_pass_later().await;
    }
    let counts = buckets(&app, Tier::Easy).await;
    assert!(counts.iter().all(|count| *count >= PUZZLE_POOL_LOW_WATER), "{counts:?}");
    looping.abort();
}

#[tokio::test]
async fn r8356003_the_pool_runs_nothing_while_closed() {
    tokio::time::pause();
    let app = live_app().await;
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

#[tokio::test(start_paused = true)]
async fn end_to_end_mode_fills_no_pool() {
    let app = empty_test_app().await;
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), stub));
    for _ in 0..3 {
        one_pass_later().await;
    }
    looping.abort();
    assert_eq!(stored(&app).await, 0);
}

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
        let app = live_app().await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let stocking = tokio::spawn(run_pool_with(live_app().await, held));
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

/// How long the test app's generator has to refuse one pass's seeds.
const REFUSED_WITHIN: Duration = Duration::from_secs(10);

/// A test's runtime joins its blocking jobs as it drops, so a test app that ran the real generator would hold
/// any test that starts the server's loops, or asks for the Daily puzzle, for as long as its seed takes.
#[test]
fn r8356003_a_test_app_never_runs_the_real_generator() {
    let logs = record_logs();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    let daily_status = runtime.block_on(async {
        let app = live_app().await;
        let (status, _, _) = call(&app, "GET", "/api/puzzles/daily", None, Value::Null).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let refused = async {
            let deadline = tokio::time::Instant::now() + REFUSED_WITHIN;
            while logs.named("puzzles.pool.refused").len() < PUZZLE_GENERATE_PER_PASS
                && tokio::time::Instant::now() < deadline
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let (stop, stopping) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(serve_until(
            app,
            listener,
            async move {
                let _ = stopping.await;
            },
            REFUSED_WITHIN,
        ));
        refused.await;
        let _ = stop.send(());
        let _ = server.await;
        status
    });
    // Before any assert, so a real generation fails this test and never holds it.
    runtime.shutdown_background();
    assert_eq!(daily_status, 200);
    for event in ["puzzles.pool.refused", "puzzles.daily.refused"] {
        let reasons: Vec<Value> =
            logs.named(event).iter().map(|entry| entry.data["data"]["reason"].clone()).collect();
        assert!(reasons.len() >= PUZZLE_GENERATE_PER_PASS, "{event}: {reasons:?}");
        assert!(reasons.iter().all(|reason| reason == TEST_PUZZLE_REFUSAL), "{event}: {reasons:?}");
    }
}

async fn dailies_and_pooled(app: &App) -> (usize, usize) {
    let fake = fake_lock(app).await;
    let puzzles = &fake.tables.puzzles.puzzles;
    let dailies = puzzles.iter().filter(|row| row.kind == PuzzleKind::Daily).count();
    (dailies, puzzles.len() - dailies)
}

async fn after_turn() {
    tokio::time::sleep(Duration::from_millis(PUZZLE_POOL_PASS_MS + 1)).await;
}

#[tokio::test]
async fn r9092000_a_refused_or_failed_day_never_stops_the_pool_pass() {
    tokio::time::pause();
    let seeds = PUZZLE_GENERATE_PER_PASS * POOL_TIERS.len();

    // Every Daily candidate refused.
    let app = live_app().await;
    let (generator, asked) = daily_stub(|_, _| false);
    app.puzzles.daily.set_generator(generator);
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), stub));
    tokio::time::sleep(Duration::from_millis(1)).await;
    assert_eq!(dailies_and_pooled(&app).await, (0, seeds));
    after_turn().await;
    assert_eq!(dailies_and_pooled(&app).await, (0, 2 * seeds));
    let easy: Vec<String> = asked
        .lock()
        .expect("asked")
        .iter()
        .filter(|(_, tier, _)| *tier == Tier::Easy)
        .filter_map(|(seed, _, _)| seed.rsplit('-').next().map(str::to_string))
        .collect();
    let walked: Vec<String> = (0..2 * PUZZLE_DAILY_TRIES).map(|k| k.to_string()).collect();
    assert_eq!(easy, walked);
    looping.abort();

    // The loop's read of the day fails.
    let app = live_app().await;
    let (generator, asked) = daily_stub(|_, _| true);
    app.puzzles.daily.set_generator(generator);
    fail_on(&app, "puzzles.ofDay", "down").await;
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), stub));
    tokio::time::sleep(Duration::from_millis(1)).await;
    assert_eq!(dailies_and_pooled(&app).await, (0, seeds));
    // Each walk's read fails, the loop's does not.
    let reads = AtomicUsize::new(0);
    fake_lock(&app).await.on_call = Some(Arc::new(move |called: &str| {
        if called == "puzzles.ofDay" && reads.fetch_add(1, Ordering::SeqCst) > 0 {
            Err(StoreError::Other("down".to_string()))
        } else {
            Ok(())
        }
    }));
    let logs = record_logs();
    after_turn().await;
    assert_eq!(dailies_and_pooled(&app).await, (0, 2 * seeds));
    assert!(asked.lock().expect("asked").is_empty());
    assert_eq!(logs.named("puzzles.daily.failed").len(), 3, "a failed walk a tier");
    stop_failing(&app).await;
    after_turn().await;
    assert_eq!(dailies_and_pooled(&app).await.0, 3);
    looping.abort();
}

#[tokio::test]
async fn r9092000_the_loop_makes_no_daily_while_closed() {
    tokio::time::pause();
    let app = live_app().await;
    let (generator, asked) = daily_stub(|_, _| true);
    app.puzzles.daily.set_generator(generator);
    app.puzzles.set_open(false);
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), stub));
    for _ in 0..3 {
        after_turn().await;
    }
    assert!(asked.lock().expect("asked").is_empty());
    assert_eq!(dailies_and_pooled(&app).await, (0, 0));
    app.puzzles.set_open(true);
    after_turn().await;
    assert_eq!(dailies_and_pooled(&app).await.0, 3);
    looping.abort();
}

async fn next_of(app: &Arc<App>, tier: &str, who: &Account) -> (u16, Value) {
    let path = format!("/api/puzzles/next?tier={tier}");
    let (status, _, body) = call(app, "GET", &path, Some(&who.token), Value::Null).await;
    (status, body)
}

/// `tier` stocked to its ceiling, every bucket full, so only a mark has a pass generate for it.
async fn at_the_ceiling(app: &App, tier: Tier) -> Vec<String> {
    stock(app, tier, PUZZLE_POOL_TIER_MAX, &bucket_middles(tier)).await
}

async fn made_by_a_pass(app: &Arc<App>) -> usize {
    pass(app, stub).await.expect("a pass").made
}

#[tokio::test]
async fn r9411000_a_player_who_tried_a_whole_tier_is_served_after_the_next_pass() {
    let app = live_app().await;
    let who = account(&app, 1, "Keen").await;
    let easy = at_the_ceiling(&app, Tier::Easy).await;
    at_the_ceiling(&app, Tier::Medium).await;
    at_the_ceiling(&app, Tier::Hard).await;
    tried(&app, &who.id, &easy).await;
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 503, "{body}");

    assert_eq!(made_by_a_pass(&app).await, PUZZLE_GENERATE_PER_PASS);
    let held = ids_of(&app, Tier::Easy).await;
    assert_eq!(held.len(), easy.len() + PUZZLE_GENERATE_PER_PASS);
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 200, "{body}");
    let served = body["puzzle"]["id"].as_str().expect("a puzzle id").to_string();
    assert!(held.contains(&served) && !easy.contains(&served), "{served}");
}

#[tokio::test]
async fn r9411000_a_mark_is_good_for_one_pass() {
    let app = live_app().await;
    let who = account(&app, 1, "Keen").await;
    // Marked while the pool first fills: the pass that makes its seeds anyway spends the mark.
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 503, "{body}");
    assert_eq!(made_by_a_pass(&app).await, PUZZLE_GENERATE_PER_PASS * POOL_TIERS.len());
    for tier in POOL_TIERS {
        at_the_ceiling(&app, tier).await;
    }
    assert_eq!(made_by_a_pass(&app).await, 0);

    // At the ceiling, one mark starts one pass.
    let easy = ids_of(&app, Tier::Easy).await;
    tried(&app, &who.id, &easy).await;
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 503, "{body}");
    assert_eq!(made_by_a_pass(&app).await, PUZZLE_GENERATE_PER_PASS);
    assert_eq!(made_by_a_pass(&app).await, 0);
}

#[tokio::test]
async fn r9411000_a_wanted_tier_runs_its_seeds_though_stocked_or_nearly_full() {
    let app = live_app().await;
    let who = account(&app, 1, "Keen").await;
    // Easy: every bucket at its low water, under the ceiling.
    let middles = bucket_middles(Tier::Easy);
    let stocked_easy = PUZZLE_POOL_LOW_WATER * i64::try_from(middles.len()).expect("a count");
    assert!(stocked_easy < PUZZLE_POOL_TIER_MAX);
    let easy = stock(&app, Tier::Easy, stocked_easy, &middles).await;
    // Medium: a bucket short and room for one under the ceiling.
    let medium =
        stock(&app, Tier::Medium, PUZZLE_POOL_TIER_MAX - 1, &bucket_middles(Tier::Medium)[1..]).await;
    at_the_ceiling(&app, Tier::Hard).await;
    tried(&app, &who.id, &easy[1..]).await;
    tried(&app, &who.id, &medium).await;
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = next_of(&app, "medium", &who).await;
    assert_eq!(status, 503, "{body}");

    assert_eq!(made_by_a_pass(&app).await, 2 * PUZZLE_GENERATE_PER_PASS);
    assert_eq!(ids_of(&app, Tier::Easy).await.len(), easy.len() + PUZZLE_GENERATE_PER_PASS);
    assert_eq!(ids_of(&app, Tier::Medium).await.len(), medium.len() + PUZZLE_GENERATE_PER_PASS);
}

static MID_PASS: AtomicBool = AtomicBool::new(false);
static RESUMED: AtomicBool = AtomicBool::new(false);

/// `stub`, held until the test resumes it, as a slow batch is.
fn paused_stub(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    MID_PASS.store(true, Ordering::SeqCst);
    let started = std::time::Instant::now();
    while !RESUMED.load(Ordering::SeqCst) && started.elapsed() < HELD_FOR {
        std::thread::sleep(Duration::from_millis(5));
    }
    stub(seed, tier, family, version)
}

#[tokio::test]
async fn r9411000_a_mark_outlives_a_failed_read_and_one_set_mid_pass_waits_for_the_next() {
    let app = live_app().await;
    let who = account(&app, 1, "Keen").await;
    let easy = at_the_ceiling(&app, Tier::Easy).await;
    at_the_ceiling(&app, Tier::Medium).await;
    at_the_ceiling(&app, Tier::Hard).await;
    tried(&app, &who.id, &easy).await;
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 503, "{body}");

    fail_on(&app, "puzzles.bucketCounts", "down").await;
    assert!(pass(&app, stub).await.is_err());
    stop_failing(&app).await;

    let running = tokio::spawn({
        let app = Arc::clone(&app);
        async move { pass(&app, paused_stub).await }
    });
    while !MID_PASS.load(Ordering::SeqCst) && !running.is_finished() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(MID_PASS.load(Ordering::SeqCst), "the pass ran no seed");
    // Nothing of the pass is stored yet, so the player has still tried all there is.
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 503, "{body}");
    RESUMED.store(true, Ordering::SeqCst);
    let report = running.await.expect("the pass").expect("a pass");
    assert_eq!(report.made, PUZZLE_GENERATE_PER_PASS, "{report:?}");
    assert_eq!(made_by_a_pass(&app).await, PUZZLE_GENERATE_PER_PASS);
    assert_eq!(made_by_a_pass(&app).await, 0);
}
