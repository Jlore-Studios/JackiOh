//! R8356003: the puzzle pool loop (`src/puzzles/pool.rs`) on a paused clock and the fake store, with a cheap
//! generator standing in for `jackioh_run::puzzle::generate`, whose runs take seconds (R9092000 too).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jackioh_engine::PlayerId;
use jackioh_engine::wire::{ActionBody, DuosActionBody, DuosSeat};
use jackioh_run::battlegrounds::{BgContent, BgGenerated, BgPuzzleRefused};
use jackioh_run::config::{BG_SEATS_MAX, SOLVER_NODES_EASY};
use jackioh_run::puzzle::{Generated, GoalFamily, Proof, RatingFeatures, Refused, Tier, band, solve_puzzle};
use jackioh_server::api::http::ApiError;
use jackioh_server::app::{App, run_to_end, serve_until};
use jackioh_server::battlegrounds::puzzles::BgPuzzles;
use jackioh_server::battlegrounds::{self, Player, start_game};
use jackioh_server::config::{
    BG_PUZZLE_SEED_TRIES, BG_TAKEOVER_STRENGTH, PUZZLE_DAILY_TRIES, PUZZLE_GENERATE_PER_PASS,
    PUZZLE_GENERATE_REST_TIMES, PUZZLE_POOL_BUCKET_WIDTH, PUZZLE_POOL_LOW_WATER, PUZZLE_POOL_PASS_MS,
    PUZZLE_POOL_QUIET_MS, PUZZLE_POOL_QUIET_REQUESTS_MAX, PUZZLE_POOL_TIER_MAX,
};
use jackioh_server::db::store::StoreError;
use jackioh_server::puzzles::PuzzleKind;
use jackioh_server::puzzles::pool::{POOL_TIERS, pass, run_pool_with};
use serde_json::Value;

use crate::support::common::{duos_match, start_live_match};
use crate::support::deps::{TEST_PUZZLE_REFUSAL, call, empty_test_app, live_app, record_logs};
use crate::support::puzzles::{bucket_middles, daily_stub, ids_of, solved_puzzle, stock, tried};
use crate::support::socket::settle;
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
    let report = Box::new(solve_puzzle(&puzzle, SOLVER_NODES_EASY).expect("the position builds"));
    let proof = Proof::Solver { report, features: RatingFeatures::default() };
    Ok(Generated { puzzle, proof, candidates: 1, nodes: 1 })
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
    one_pass_later().await;
    let full = stored(&app).await;
    for _ in 0..3 {
        one_pass_later().await;
    }
    assert_eq!(stored(&app).await, full);
    assert_eq!(pass(&app, stub).await.expect("a pass").made, 0);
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

/// The seeds of a pass no game or burst of requests cuts short, on a pool short in every tier.
const WHOLE_PASS: usize = PUZZLE_GENERATE_PER_PASS * POOL_TIERS.len();

/// Both seats of a 1v1 start, and `p1` concedes it: its actor stays in the registry until it is reaped.
async fn conceded_match(app: &Arc<App>, match_id: &str) {
    let actor = app.matches.get(match_id).expect("the live actor");
    actor.submit(PlayerId::P1, "concede".to_string(), ActionBody::Concede).await;
    settle().await;
    let held = app.matches.summaries();
    assert!(held.iter().any(|game| game.match_id == match_id && game.finished), "{held:?}");
}

/// `stub`, the first seed held until the test has started a match.
fn held_first(
    seeds: &AtomicUsize,
    started: &AtomicBool,
    seed: &str,
    tier: Tier,
    family: GoalFamily,
    version: &str,
) -> Result<Generated, Refused> {
    if seeds.fetch_add(1, Ordering::SeqCst) == 0 {
        let waiting = std::time::Instant::now();
        while !started.load(Ordering::SeqCst) && waiting.elapsed() < HELD_FOR {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    stub(seed, tier, family, version)
}

/// Runs a pass of `generator` and starts the match `match_id` while its first seed runs.
async fn pass_cut_by_a_match(
    app: &Arc<App>,
    generator: jackioh_server::puzzles::pool::Generator,
    seeds: &AtomicUsize,
    started: &AtomicBool,
    match_id: &str,
) -> usize {
    let running = tokio::spawn({
        let app = Arc::clone(app);
        async move { pass(&app, generator).await }
    });
    while seeds.load(Ordering::SeqCst) == 0 && !running.is_finished() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let p1 = account(app, 11, "One").await;
    let p2 = account(app, 12, "Two").await;
    start_live_match(app, match_id, &p1, &p2, false).await;
    started.store(true, Ordering::SeqCst);
    running.await.expect("the pass").expect("a pass").made
}

static CUT_SEEDS: AtomicUsize = AtomicUsize::new(0);
static CUT_STARTED: AtomicBool = AtomicBool::new(false);

fn cut_stub(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    held_first(&CUT_SEEDS, &CUT_STARTED, seed, tier, family, version)
}

#[tokio::test]
async fn r9576000_a_live_match_stops_the_pass_after_the_seed_running() {
    let app = live_app().await;
    let made = pass_cut_by_a_match(&app, cut_stub, &CUT_SEEDS, &CUT_STARTED, "m-9576").await;
    // The seed already running finishes and is stored, and no other runs.
    assert_eq!((made, CUT_SEEDS.load(Ordering::SeqCst), stored(&app).await), (1, 1, 1));
    assert_eq!(made_by_a_pass(&app).await, 0);
    conceded_match(&app, "m-9576").await;
    assert_eq!(made_by_a_pass(&app).await, WHOLE_PASS);
}

fn busy_lobby(taken: jackioh_server::seats::Taken) -> ApiError {
    ApiError::internal(format!("busy: {taken:?}"))
}

#[tokio::test(start_paused = true)]
async fn r9576000_a_live_co_op_or_battlegrounds_game_stops_the_pass() {
    let app = live_app().await;
    let host = account(&app, 1, "Ada").await;
    let guest = account(&app, 2, "Bea").await;
    let match_id = duos_match(&app, &host, &guest).await;
    assert!(app.matches.summaries().is_empty());
    assert_eq!(made_by_a_pass(&app).await, 0);
    let duos = jackioh_server::duos::registry::registry(&app);
    let actor = duos.get(&match_id).expect("the live actor");
    for (seat, nonce) in [(DuosSeat::A1, "a1-concede"), (DuosSeat::A2, "a2-concede")] {
        actor.submit(seat, nonce.to_string(), DuosActionBody::Concede).await;
    }
    settle().await;
    assert!(actor.is_finished() && duos.get(&match_id).is_some(), "a finished actor still held");
    assert_eq!(made_by_a_pass(&app).await, WHOLE_PASS);

    // Battlegrounds, alone: a person and the rest bots.
    let app = live_app().await;
    let who = account(&app, 1, "Cam").await;
    let mut seats = vec![Player::Person { profile_id: who.id.clone(), name: who.name.clone() }];
    while seats.len() < BG_SEATS_MAX {
        let name = format!("Rival {}", seats.len());
        seats.push(Player::Bot { profile_id: None, name, strength: BG_TAKEOVER_STRENGTH });
    }
    let id = start_game(&app, seats, busy_lobby).await.expect("a game");
    assert_eq!(made_by_a_pass(&app).await, 0);
    let games = jackioh_server::battlegrounds::registry::registry(&app);
    let actor = games.get(&id).expect("the game's actor");
    for _ in 0..MAX_PASSES {
        if actor.finished_at().is_some() {
            break;
        }
        one_pass_later().await;
        actor.idle().await;
    }
    assert!(actor.finished_at().is_some() && games.get(&id).is_some(), "a finished game still held");
    assert_eq!(made_by_a_pass(&app).await, WHOLE_PASS);
}

async fn requests(app: &Arc<App>, count: usize) {
    for _ in 0..count {
        let (status, _, body) = call(app, "GET", "/api/catalog", None, Value::Null).await;
        assert_eq!(status, 200, "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn r9576000_a_burst_of_requests_stops_the_pass_until_the_window_ends() {
    let app = live_app().await;
    requests(&app, PUZZLE_POOL_QUIET_REQUESTS_MAX).await;
    assert_eq!(made_by_a_pass(&app).await, WHOLE_PASS);
    requests(&app, 1).await;
    assert_eq!(made_by_a_pass(&app).await, 0);
    let window = Duration::from_millis(u64::try_from(PUZZLE_POOL_QUIET_MS).expect("a window"));
    tokio::time::advance(window - Duration::from_millis(1)).await;
    assert_eq!(made_by_a_pass(&app).await, 0);
    tokio::time::advance(Duration::from_millis(1)).await;
    assert_eq!(made_by_a_pass(&app).await, WHOLE_PASS);
}

const SEED_TAKES: Duration = Duration::from_secs(5);
static SEED_STARTS: Mutex<Vec<(Tier, tokio::time::Instant)>> = Mutex::new(Vec::new());

/// `stub`, taking `SEED_TAKES` of the paused clock, each start and its tier noted.
fn timed(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    SEED_STARTS.lock().expect("the starts").push((tier, tokio::time::Instant::now()));
    tokio::runtime::Handle::current().block_on(tokio::time::advance(SEED_TAKES));
    stub(seed, tier, family, version)
}

#[tokio::test(start_paused = true)]
async fn r9576000_the_loop_rests_its_share_between_seeds() {
    let app = live_app().await;
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), timed));
    for _ in 0..MAX_PASSES {
        if SEED_STARTS.lock().expect("the starts").len() > WHOLE_PASS {
            break;
        }
        tokio::time::sleep(SEED_TAKES).await;
    }
    looping.abort();
    let starts = SEED_STARTS.lock().expect("the starts").clone();
    assert!(starts.len() > WHOLE_PASS, "{}", starts.len());
    // A seed's time and its rest, within a tier, across a change of tier and into the next pass.
    let share = SEED_TAKES * (1 + PUZZLE_GENERATE_REST_TIMES);
    for pair in starts.windows(2) {
        assert!(pair[1].1 - pair[0].1 >= share, "{pair:?}");
    }
    assert!(starts.windows(2).any(|pair| pair[0].0 != pair[1].0));
    // The pass's last seed is rested after too, before the loop's own sleep.
    let pass_apart = share + Duration::from_millis(PUZZLE_POOL_PASS_MS);
    assert!(starts[WHOLE_PASS].1 - starts[WHOLE_PASS - 1].1 >= pass_apart, "{:?}", &starts[WHOLE_PASS - 1..]);
}

static MARK_SEEDS: AtomicUsize = AtomicUsize::new(0);
static MARK_STARTED: AtomicBool = AtomicBool::new(false);

fn mark_stub(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    held_first(&MARK_SEEDS, &MARK_STARTED, seed, tier, family, version)
}

#[tokio::test]
async fn r9576000_a_mark_outlives_a_pass_cut_short() {
    let app = live_app().await;
    let who = account(&app, 1, "Keen").await;
    let easy = at_the_ceiling(&app, Tier::Easy).await;
    at_the_ceiling(&app, Tier::Medium).await;
    at_the_ceiling(&app, Tier::Hard).await;
    tried(&app, &who.id, &easy).await;
    let (status, body) = next_of(&app, "easy", &who).await;
    assert_eq!(status, 503, "{body}");

    let made = pass_cut_by_a_match(&app, mark_stub, &MARK_SEEDS, &MARK_STARTED, "m-mark").await;
    assert_eq!(made, 1);
    conceded_match(&app, "m-mark").await;
    assert_eq!(made_by_a_pass(&app).await, PUZZLE_GENERATE_PER_PASS);
    assert_eq!(made_by_a_pass(&app).await, 0);
}

static BG_SEEDS: Mutex<Vec<(String, tokio::time::Instant)>> = Mutex::new(Vec::new());

/// Notes each seed and its start, takes `SEED_TAKES` of the paused clock and makes nothing.
fn bg_refused(seed: &str, _tier: Tier, _content: &BgContent) -> Result<BgGenerated, BgPuzzleRefused> {
    BG_SEEDS.lock().expect("the seeds").push((seed.to_string(), tokio::time::Instant::now()));
    tokio::runtime::Handle::current().block_on(tokio::time::advance(SEED_TAKES));
    Err(BgPuzzleRefused { reason: "no puzzle".to_string(), lobbies: 1, steps: 0, fights: 0 })
}

/// The loop makes none while the server is busy, rests after each seed, and never tries one twice.
#[tokio::test(start_paused = true)]
async fn r10668000_the_pool_loop_tries_each_seed_once_on_a_quiet_server() {
    let mut app = Arc::try_unwrap(live_app().await).unwrap_or_else(|_| panic!("the only reference"));
    app.env.battlegrounds = true;
    app.battlegrounds_puzzles = BgPuzzles::new(bg_refused);
    let app = Arc::new(app);
    let seeds = || BG_SEEDS.lock().expect("the seeds").clone();

    requests(&app, PUZZLE_POOL_QUIET_REQUESTS_MAX + 1).await;
    battlegrounds::puzzles::stock(&app).await;
    assert_eq!(seeds(), [], "a busy server");

    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), stub));
    let whole = POOL_TIERS.len() * BG_PUZZLE_SEED_TRIES as usize;
    for _ in 0..MAX_PASSES {
        if seeds().len() >= whole {
            break;
        }
        one_pass_later().await;
    }
    for _ in 0..3 {
        one_pass_later().await;
    }
    looping.abort();
    let tried = seeds();
    assert_eq!(tried.len(), whole, "a tier out of seeds is left alone");
    let mut apart: Vec<&String> = tried.iter().map(|(seed, _)| seed).collect();
    apart.sort();
    apart.dedup();
    assert_eq!(apart.len(), whole, "{tried:?}");
    for pair in tried.windows(2) {
        assert!(pair[1].1 - pair[0].1 >= SEED_TAKES * (1 + PUZZLE_GENERATE_REST_TIMES), "{pair:?}");
    }
}
