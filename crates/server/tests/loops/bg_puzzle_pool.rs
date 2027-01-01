//! §18.15 (#9973): the pool of Battlegrounds puzzles (`src/battlegrounds/puzzles/pool.rs`), a step of `puzzles.pool`'s
//! loop (R9973000), on a paused clock and the fake store with a stub generator.

use std::sync::Arc;
use std::time::Duration;

use jackioh_run::puzzle::{Generated, GoalFamily, Refused, Tier};
use jackioh_server::app::App;
use jackioh_server::battlegrounds::puzzles::pool::pass;
use jackioh_server::config::{
    LOOP_FAILING_ALERT_PASSES, PUZZLE_BG_GENERATE_PER_PASS, PUZZLE_BG_POOL_TIER, PUZZLE_GENERATE_PER_PASS,
    PUZZLE_POOL_PASS_MS,
};
use jackioh_server::puzzles::pool::{POOL_TIERS, run_pool_with};
use serde_json::Value;

use crate::support::bg_puzzles::{BgAsked, bg_row, bg_stored, bg_stub};
use crate::support::deps::{TestAppOptions, call, record_logs, test_app_with};
use crate::support::puzzles::stub_generated;
use crate::support::store::{account, fail_on, fake_lock, stop_failing};

/// A server out of end-to-end mode with the mode's switch as `battlegrounds` says, its generator a stub.
async fn live(battlegrounds: &str) -> (Arc<App>, BgAsked) {
    let env = vec![("BATTLEGROUNDS".to_string(), battlegrounds.to_string())];
    let app =
        test_app_with(TestAppOptions { env, e2e: false, skip_fixtures: true, ..TestAppOptions::default() })
            .await;
    let (generator, asked) = bg_stub(|_, _| true);
    app.bg_puzzles.set_generator(generator);
    (app, asked)
}

async fn stock(app: &App, tier: Tier, count: i64) {
    let row = bg_row(tier, f64::from(jackioh_run::puzzle::band(tier).0));
    let mut fake = fake_lock(app).await;
    let puzzles = &mut fake.tables.battlegrounds.puzzles.puzzles;
    for _ in 0..count {
        let mut row = row.clone();
        row.id = uuid::Uuid::new_v4().to_string();
        puzzles.push(row);
    }
}

async fn pooled(app: &App, tier: Tier) -> i64 {
    let rows = bg_stored(app).await;
    rows.iter().filter(|row| row.tier == tier && row.day.is_none() && row.retired_at.is_none()).count() as i64
}

async fn turns(count: u64) {
    tokio::time::sleep(Duration::from_millis(PUZZLE_POOL_PASS_MS * count + 1)).await;
}

fn cards(seed: &str, tier: Tier, _: GoalFamily, _: &str) -> Result<Generated, Refused> {
    stub_generated(seed, tier)
}

#[tokio::test(start_paused = true)]
async fn r9973000_each_tier_is_stocked_and_no_further() {
    let (app, asked) = live("on").await;
    let report = pass(&app).await.expect("a pass");
    assert_eq!(report.made, PUZZLE_BG_GENERATE_PER_PASS * POOL_TIERS.len());
    for tier in POOL_TIERS {
        assert_eq!(pooled(&app, tier).await, PUZZLE_BG_GENERATE_PER_PASS as i64);
    }
    stock(&app, Tier::Easy, PUZZLE_BG_POOL_TIER - 1 - pooled(&app, Tier::Easy).await).await;
    for tier in [Tier::Medium, Tier::Hard] {
        stock(&app, tier, PUZZLE_BG_POOL_TIER - pooled(&app, tier).await).await;
    }
    assert_eq!(pass(&app).await.expect("a pass").made, 1, "the room that is left");
    let before = asked.lock().expect("asked").len();
    assert_eq!(pass(&app).await.expect("a pass").made, 0);
    assert_eq!(asked.lock().expect("asked").len(), before);

    // One retired, or drifted out of its band where nobody is served it, makes room for another.
    {
        let mut fake = fake_lock(&app).await;
        let mut easy =
            fake.tables.battlegrounds.puzzles.puzzles.iter_mut().filter(|row| row.tier == Tier::Easy);
        easy.next().expect("a puzzle").retired_at = Some(5);
        easy.next().expect("a puzzle").glicko.rating = 2_000.0;
    }
    assert_eq!(pass(&app).await.expect("a pass").made, 2);
}

#[tokio::test(start_paused = true)]
async fn r9973000_a_marked_tier_grows_past_its_stock() {
    let (app, _) = live("on").await;
    for tier in POOL_TIERS {
        stock(&app, tier, PUZZLE_BG_POOL_TIER).await;
    }
    let who = account(&app, 1, "Keen").await;
    let easy: Vec<String> =
        bg_stored(&app).await.into_iter().filter(|row| row.tier == Tier::Easy).map(|row| row.id).collect();
    let next = async || {
        let path = "/api/battlegrounds/puzzles/next?tier=easy";
        call(&app, "GET", path, Some(&who.token), Value::Null).await.0
    };
    assert_eq!(next().await, 200);
    assert_eq!(pass(&app).await.expect("a pass").made, 0, "plenty is left to them");
    {
        let mut fake = fake_lock(&app).await;
        let tried = easy.iter().map(|id| jackioh_server::battlegrounds::puzzles::BgAttemptRow {
            id: uuid::Uuid::new_v4().to_string(),
            profile_id: who.id.clone(),
            puzzle_id: id.clone(),
            rated: false,
            solved: false,
            counted: false,
            solution_seen: false,
            log: Vec::new(),
            client_ms: 0,
            at: 1,
        });
        fake.tables.battlegrounds.puzzles.attempts.extend(tried);
    }
    assert_eq!(next().await, 503);
    assert_eq!(pass(&app).await.expect("a pass").made, PUZZLE_BG_GENERATE_PER_PASS);
    assert_eq!(pooled(&app, Tier::Easy).await, PUZZLE_BG_POOL_TIER + PUZZLE_BG_GENERATE_PER_PASS as i64);
    assert_eq!(pass(&app).await.expect("a pass").made, 0, "a mark is good for one pass");
    assert_eq!(next().await, 200);
}

#[tokio::test(start_paused = true)]
async fn r9973001_a_pass_checks_stale_puzzles_before_it_makes_more() {
    let (app, _) = live("on").await;
    for tier in POOL_TIERS {
        stock(&app, tier, PUZZLE_BG_POOL_TIER).await;
    }
    {
        let mut fake = fake_lock(&app).await;
        let puzzles = &mut fake.tables.battlegrounds.puzzles.puzzles;
        for row in puzzles.iter_mut().take(3) {
            row.puzzle.version.content = "other".to_string();
        }
        // Its answer no longer solves it.
        puzzles[0].solution.clear();
    }
    assert_eq!(pass(&app).await.expect("a pass").made, 1, "the one the pass itself retired");
    let rows = bg_stored(&app).await;
    assert!(rows[0].retired_at.is_some());
    assert!(rows[1..3].iter().all(|row| row.retired_at.is_none()));
    assert!(rows[1..].iter().all(|row| row.puzzle.version == rows[3].puzzle.version));
}

#[tokio::test(start_paused = true)]
async fn r9973003_a_closed_mode_generates_nothing() {
    let (app, asked) = live("off").await;
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), cards));
    turns(2).await;
    looping.abort();
    assert!(!fake_lock(&app).await.tables.puzzles.puzzles.is_empty(), "the card game's pool goes on");
    assert!(asked.lock().expect("asked").is_empty());

    let (app, asked) = live("on").await;
    app.puzzles.set_open(false);
    let looping = tokio::spawn(run_pool_with(Arc::clone(&app), cards));
    turns(2).await;
    assert!(asked.lock().expect("asked").is_empty());
    app.puzzles.set_open(true);
    turns(1).await;
    looping.abort();
    let rows = bg_stored(&app).await;
    assert_eq!(rows.iter().filter(|row| row.day.is_some()).count(), 3, "the day's three");
    assert!(pooled(&app, Tier::Easy).await > 0);
}

#[tokio::test(start_paused = true)]
async fn r9973000_one_failing_pool_neither_stops_nor_hides_the_other() {
    for (failing, method) in [("cards", "puzzles.bucketCounts"), ("battlegrounds", "bgPuzzles.pickCount")] {
        let logs = record_logs();
        let (app, _) = live("on").await;
        fail_on(&app, method, "down").await;
        let looping = tokio::spawn(run_pool_with(Arc::clone(&app), cards));
        turns(LOOP_FAILING_ALERT_PASSES as u64 + 30).await;
        let made = match failing {
            "cards" => pooled(&app, Tier::Easy).await as usize,
            _ => fake_lock(&app).await.tables.puzzles.puzzles.len(),
        };
        assert!(made > PUZZLE_GENERATE_PER_PASS, "{failing}: the other made {made}");
        assert_eq!(logs.named("puzzles.pool.failing").len(), 1, "{failing}");
        stop_failing(&app).await;
        turns(2).await;
        assert_eq!(logs.named("puzzles.pool.recovered").len(), 1, "{failing}");
        looping.abort();
    }
}
