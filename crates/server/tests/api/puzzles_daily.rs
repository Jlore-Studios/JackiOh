//! §17.10: the Daily puzzle (`src/puzzles/daily.rs`, migration 0125; issue #8357): the day's stream
//! (R8357000), its own day, the grace and the streak (R8357001), the archive (R8357002) and the pool loop's
//! making (R9092000), on a paused clock with a stub generator.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use jackioh_run::puzzle::{GoalFamily, Tier};
use jackioh_server::admin::daily::{day_of, parse_day};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    DAILY_PUZZLE_GRACE_MS, MS_PER_DAY, MS_PER_HOUR, PUZZLE_DAILY_TRIES, PUZZLE_DAILY_WAIT_MS,
    PUZZLE_GUEST_PER_HOUR, PUZZLE_POOL_PASS_MS,
};
use jackioh_server::puzzles::pool::run_pool;
use jackioh_server::puzzles::{PuzzleKind, PuzzleProfile, PuzzleRow, TierCounts};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use crate::support::deps::{call, call_with_key, empty_test_app, live_app};
use crate::support::engine::install_panicking_plays;
use crate::support::puzzles::{Asked, SPELL, daily_stub, line_of, spell_puzzle, stub_generated};
use crate::support::store::{Account, account, advance, fake_lock, q};

const DAILY: &str = "/api/puzzles/daily";
const ATTEMPTS: &str = "/api/puzzles/attempts";
const THINKING_MS: i64 = 60_000;
const TIERS: [&str; 3] = ["easy", "medium", "hard"];

/// A paused clock at noon of a day, so nothing crosses midnight by accident, and a stubbed generator.
async fn solver_with(
    keep: impl Fn(&str, Tier) -> bool + Send + Sync + 'static,
) -> (Arc<App>, Account, Asked) {
    tokio::time::pause();
    let app = live_app().await;
    let who = account(&app, 1, "Solver").await;
    let (generator, asked) = daily_stub(keep);
    app.puzzles.daily.set_generator(generator);
    move_to(tomorrow_start() + 12 * MS_PER_HOUR).await;
    (app, who, asked)
}

async fn solver() -> (Arc<App>, Account, Asked) {
    solver_with(|_, _| true).await
}

fn today() -> String {
    day_of(now_ms())
}

fn start_of(day: &str) -> i64 {
    parse_day(day).expect("a day")
}

fn tomorrow_start() -> i64 {
    start_of(&today()) + MS_PER_DAY
}

async fn move_to(at: i64) {
    advance(at - now_ms()).await;
}

async fn next_day() {
    move_to(tomorrow_start() + 12 * MS_PER_HOUR).await;
}

async fn daily(app: &Arc<App>, token: Option<&str>, day: Option<&str>) -> (u16, Value) {
    let path = day.map_or(DAILY.to_string(), |day| format!("{DAILY}?day={day}"));
    let (status, _, body) = call(app, "GET", &path, token, Value::Null).await;
    (status, body)
}

async fn served(app: &Arc<App>, who: &Account, day: Option<&str>) -> Value {
    let (status, body) = daily(app, Some(&who.token), day).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// The id served for `tier`, or None while it has none.
fn id_of(body: &Value, tier: usize) -> Option<String> {
    assert_eq!(body["puzzles"][tier]["tier"], json!(TIERS[tier]), "{body}");
    body["puzzles"][tier]["puzzle"]["id"].as_str().map(str::to_string)
}

fn ids(body: &Value) -> [Option<String>; 3] {
    [id_of(body, 0), id_of(body, 1), id_of(body, 2)]
}

fn states(body: &Value) -> [String; 3] {
    [0, 1, 2].map(|tier| body["puzzles"][tier]["state"].as_str().expect("a state").to_string())
}

async fn row(app: &App, id: &str) -> PuzzleRow {
    q!(app, puzzles_get(id)).expect("the puzzle is stored")
}

async fn stored(app: &App) -> Vec<PuzzleRow> {
    fake_lock(app).await.tables.puzzles.puzzles.clone()
}

async fn profile(app: &App, who: &Account) -> PuzzleProfile {
    q!(app, puzzle_profiles_get(&who.id)).expect("the player's row")
}

/// A Daily attempt on `id`, after long enough thought, its solve or an empty turn.
async fn attempt(app: &Arc<App>, token: Option<&str>, id: &str, solve: bool) -> (u16, Value) {
    let log = if solve { line_of(&row(app, id).await.puzzle) } else { Vec::new() };
    let body = json!({ "puzzleId": id, "mode": "daily", "log": log, "clientMs": THINKING_MS });
    let (status, _, answer) = call(app, "POST", ATTEMPTS, token, body).await;
    (status, answer)
}

async fn solve(app: &Arc<App>, who: &Account, id: &str) -> Value {
    let (status, answer) = attempt(app, Some(&who.token), id, true).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["verdict"]["solved"], json!(true), "{answer}");
    answer
}

/// The day's puzzles served to `who`, then long enough thought that no attempt is too fast.
async fn open(app: &Arc<App>, who: &Account) -> [String; 3] {
    let body = served(app, who, None).await;
    advance(THINKING_MS).await;
    ids(&body).map(|id| id.expect("a puzzle"))
}

fn counts(easy: i64, medium: i64, hard: i64) -> TierCounts {
    TierCounts { easy, medium, hard }
}

#[tokio::test]
async fn r8357000_every_account_gets_the_same_three_and_days_differ() {
    let (app, who, asked) = solver().await;
    let other = account(&app, 2, "Other").await;
    let day = today();
    let first = served(&app, &who, None).await;
    assert_eq!(first["day"], json!(day));
    assert_eq!(first["puzzles"].as_array().map(Vec::len), Some(3), "{first}");
    assert_eq!(states(&first), ["unattempted", "unattempted", "unattempted"]);
    let text = first.to_string();
    for never in ["solution", "finalHash", "\"log\""] {
        assert!(!text.contains(never), "{never} in {text}");
    }
    assert_eq!(ids(&served(&app, &other, None).await), ids(&first));
    assert_eq!(ids(&served(&app, &who, Some(&day)).await), ids(&first));
    // Each tier's row is its day's, seeded from the day seed, and made once.
    for (tier, id) in [Tier::Easy, Tier::Medium, Tier::Hard].into_iter().zip(ids(&first)) {
        let row = row(&app, &id.expect("a puzzle")).await;
        assert_eq!(
            (row.kind, row.daily_tier, row.day.as_deref()),
            (PuzzleKind::Daily, Some(tier), Some(day.as_str()))
        );
        assert!(row.seed.starts_with(&format!("puzzle-{day}-")) && row.seed.ends_with("-0"), "{}", row.seed);
    }
    assert_eq!(asked.lock().expect("asked").len(), 3);
    next_day().await;
    let second = served(&app, &who, None).await;
    for (before, after) in ids(&first).into_iter().zip(ids(&second)) {
        assert_ne!(before, after);
    }
    // Yesterday's stay as they were.
    assert_eq!(ids(&served(&app, &who, Some(&day)).await), ids(&first));
}

#[tokio::test]
async fn r8357000_racing_first_requests_store_one_puzzle_per_tier() {
    let (app, who, asked) = solver().await;
    let other = account(&app, 2, "Other").await;
    let (a, b, c) =
        tokio::join!(served(&app, &who, None), served(&app, &other, None), daily(&app, None, None),);
    assert_eq!(ids(&a), ids(&b));
    assert_eq!(ids(&a), ids(&c.1));
    assert!(ids(&a).iter().all(Option::is_some), "{a}");
    assert_eq!(stored(&app).await.len(), 3);
    let tiers: Vec<Tier> = asked.lock().expect("asked").iter().map(|(_, tier, _)| *tier).collect();
    assert_eq!(tiers, [Tier::Easy, Tier::Medium, Tier::Hard]);
}

#[tokio::test]
async fn r8357000_a_tier_still_generating_is_null_then_served() {
    let (app, who, _) = solver().await;
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let started = Arc::new(Mutex::new(false));
    let noted = Arc::clone(&started);
    app.puzzles.daily.set_generator(Arc::new(move |seed: &str, tier, _family, _version: &str| {
        if tier == Tier::Hard {
            *noted.lock().expect("started") = true;
            // Released by the test, or by its sender dropping.
            let _ = gate.lock().expect("the gate").recv();
        }
        stub_generated(seed, tier)
    }));
    let request = tokio::spawn({
        let app = Arc::clone(&app);
        let token = who.token.clone();
        async move { daily(&app, Some(&token), None).await }
    });
    // Hard is in the generator, and Easy's and Medium's checks and inserts have ended behind it.
    while !*started.lock().expect("started") || stored(&app).await.len() < 2 {
        tokio::task::yield_now().await;
    }
    // One past the wait: a paused timer fires on the millisecond after its deadline, and the clock cannot move
    // itself while the generator holds a blocking thread.
    advance(PUZZLE_DAILY_WAIT_MS + 1).await;
    let (status, body) = request.await.expect("the request");
    assert_eq!(status, 200, "{body}");
    assert!(id_of(&body, 0).is_some() && id_of(&body, 1).is_some(), "{body}");
    assert_eq!(body["puzzles"][2]["puzzle"], Value::Null);
    assert_eq!(body["puzzles"][2]["state"], json!("unattempted"));
    release.send(()).expect("the walk waits");
    let body = served(&app, &who, None).await;
    assert!(id_of(&body, 2).is_some(), "{body}");
    assert_eq!(stored(&app).await.len(), 3);
}

#[tokio::test]
async fn r8357000_a_refused_candidate_is_followed_by_the_next() {
    // Hard refuses one candidate past a walk's tries; Easy its first alone.
    let beyond = PUZZLE_DAILY_TRIES + 1;
    let (app, who, asked) = solver_with(move |seed, tier| {
        let k: u32 = seed.rsplit('-').next().and_then(|k| k.parse().ok()).expect("a candidate");
        match tier {
            Tier::Easy => k >= 1,
            Tier::Hard => k >= beyond,
            _ => true,
        }
    })
    .await;
    let day = today();
    let body = served(&app, &who, None).await;
    assert_eq!(id_of(&body, 2), None, "{body}");
    let easy = row(&app, &id_of(&body, 0).expect("easy")).await;
    assert_eq!(easy.seed, format!("puzzle-{day}-easy-1"));
    // The next request goes on from where the walk gave up.
    let body = served(&app, &who, None).await;
    let hard = row(&app, &id_of(&body, 2).expect("hard")).await;
    assert_eq!(hard.seed, format!("puzzle-{day}-hard-{beyond}"));
    let asked = asked.lock().expect("asked").clone();
    let hard: Vec<(String, GoalFamily)> = asked
        .iter()
        .filter(|(_, tier, _)| *tier == Tier::Hard)
        .map(|(seed, _, family)| (seed.clone(), *family))
        .collect();
    assert_eq!(hard.len(), beyond as usize + 1, "each candidate once: {hard:?}");
    // R9689000: the lab's families in turn, and no other.
    let families: Vec<GoalFamily> = hard.iter().map(|(_, family)| *family).collect();
    let turn = GoalFamily::LAB.len();
    for (k, family) in families.iter().enumerate() {
        assert_eq!(*family, families[k % turn], "{families:?}");
    }
    let mut first = families[..turn].to_vec();
    first.sort();
    let mut lab = GoalFamily::LAB.to_vec();
    lab.sort();
    assert_eq!(first, lab, "{families:?}");
}

#[tokio::test]
async fn r8357000_a_retired_daily_is_replaced_and_its_solves_stand() {
    let (app, who, _) = solver().await;
    let day = today();
    let [easy, medium, hard] = open(&app, &who).await;
    solve(&app, &who, &easy).await;
    assert_eq!(attempt(&app, Some(&who.token), &medium, false).await.0, 200);
    assert_eq!(states(&served(&app, &who, None).await), ["solved", "failed", "unattempted"]);
    // Easy is retired by its own serve check: its stored line no longer meets the goal.
    for held in &mut fake_lock(&app).await.tables.puzzles.puzzles {
        if held.puzzle.id == easy
            && let Some(solution) = held.puzzle.solution.as_mut()
        {
            solution.log.clear();
        }
    }
    q!(app, puzzles_retire(&medium, now_ms(), "rules_changed"));
    let body = served(&app, &who, None).await;
    let fresh_easy = id_of(&body, 0).expect("easy");
    assert_ne!(fresh_easy, easy);
    assert_ne!(id_of(&body, 1), Some(medium.clone()));
    assert_eq!(id_of(&body, 2), Some(hard));
    // The solve stands; a failure on the retired puzzle is not one on its replacement.
    assert_eq!(states(&body), ["solved", "unattempted", "unattempted"]);
    assert_eq!(row(&app, &easy).await.retired_reason.as_deref(), Some("rules_changed"));
    assert_eq!(row(&app, &fresh_easy).await.seed, format!("puzzle-{day}-easy-1"));
    assert_eq!(attempt(&app, Some(&who.token), &easy, true).await.0, 409);
    advance(THINKING_MS).await;
    let answer = solve(&app, &who, &fresh_easy).await;
    assert_eq!((answer["counted"].clone(), answer["solved"]["easy"].clone()), (json!(true), json!(2)));
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak), (counts(1, 0, 0), 1), "{player:?}");
}

#[tokio::test]
async fn r8357001_dailies_and_the_streak_across_days_and_a_missed_day() {
    let (app, who, _) = solver().await;
    let first = today();
    let [easy, medium, _] = open(&app, &who).await;
    let answer = solve(&app, &who, &easy).await;
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(true), json!(true)));
    solve(&app, &who, &medium).await;
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak), (counts(1, 1, 0), 1), "{player:?}");
    assert_eq!(player.streak_day.as_deref(), Some(first.as_str()));
    next_day().await;
    let [_, _, hard] = open(&app, &who).await;
    solve(&app, &who, &hard).await;
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak), (counts(1, 1, 1), 2), "{player:?}");
    // A day with only a failure, then one missed entirely: the streak starts again.
    next_day().await;
    let [easy, _, _] = open(&app, &who).await;
    assert_eq!(attempt(&app, Some(&who.token), &easy, false).await.0, 200);
    assert_eq!(profile(&app, &who).await.streak, 2);
    next_day().await;
    let [easy, _, _] = open(&app, &who).await;
    solve(&app, &who, &easy).await;
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak), (counts(2, 1, 1), 1), "{player:?}");
    assert_eq!(player.streak_day, Some(today()));
}

/// The caller's own numbers.
async fn me(app: &Arc<App>, who: &Account) -> Value {
    let (status, _, body) = call(app, "GET", "/api/puzzles/me", Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

#[tokio::test]
async fn r8360000_the_own_numbers_start_fresh_and_follow_a_daily_and_its_lapse() {
    let (app, who, _) = solver().await;
    let zero = json!({ "easy": 0, "medium": 0, "hard": 0 });
    let fresh = me(&app, &who).await;
    assert_eq!(
        fresh,
        json!({
            "rating": 1000, "rated": 0, "battleRating": 1000, "battleGames": 0, "solved": zero, "dailies": zero,
            "rushBest": { "easy": 0, "medium": 0, "hard": 0, "mixed": 0 }, "streak": 0, "hallSolved": 0,
        })
    );
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let row = tx.puzzle_profiles_get(&who.id).await.expect("the read");
    tx.commit().await.expect("the commit");
    assert!(row.is_none(), "reading stores nothing");
    let [easy, _, _] = open(&app, &who).await;
    let answer = solve(&app, &who, &easy).await;
    let after = me(&app, &who).await;
    assert_eq!(after["rating"], answer["rating"]["after"]);
    assert_eq!((after["rated"].clone(), after["streak"].clone()), (json!(1), json!(1)));
    assert_eq!(after["dailies"], json!({ "easy": 1, "medium": 0, "hard": 0 }));
    // Still standing through the next day, gone once that day passed with nothing solved.
    next_day().await;
    assert_eq!(me(&app, &who).await["streak"], json!(1));
    next_day().await;
    assert_eq!(me(&app, &who).await["streak"], json!(0));
    assert_eq!(profile(&app, &who).await.streak, 1, "a lapsed streak stays stored");
    // A guest has none, and a closed mode answers nothing.
    assert_eq!(call(&app, "GET", "/api/puzzles/me", None, Value::Null).await.0, 401);
    app.puzzles.set_open(false);
    assert_eq!(call(&app, "GET", "/api/puzzles/me", Some(&who.token), Value::Null).await.0, 404);
}

#[tokio::test]
async fn r8357001_a_solve_in_the_grace_counts_for_its_own_day() {
    let (app, who, _) = solver().await;
    let late = account(&app, 2, "Late").await;
    let first = today();
    let [easy, medium, _] = open(&app, &who).await;
    open(&app, &late).await;
    let midnight = tomorrow_start();
    // Today's first, then yesterday's in its grace: the daily counts, the streak stays.
    move_to(midnight).await;
    let [fresh, _, _] = open_without_thought(&app, &who).await;
    move_to(midnight + DAILY_PUZZLE_GRACE_MS - 1).await;
    let answer = solve(&app, &who, &easy).await;
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(true), json!(true)));
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak), (counts(1, 0, 0), 1), "{player:?}");
    assert_eq!(player.streak_day.as_deref(), Some(first.as_str()));
    // The first millisecond out: a solve, counted as any solve, unrated and no daily.
    move_to(midnight + DAILY_PUZZLE_GRACE_MS).await;
    let answer = solve(&app, &who, &medium).await;
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(false), json!(true)));
    assert_eq!(answer["rating"], Value::Null);
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.solved), (counts(1, 0, 0), counts(1, 1, 0)), "{player:?}");
    // Today's after yesterday's extends the run.
    advance(THINKING_MS).await;
    solve(&app, &who, &fresh).await;
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak), (counts(2, 0, 0), 2), "{player:?}");
}

/// The day's puzzles served to `who`, the clock left where it is.
async fn open_without_thought(app: &Arc<App>, who: &Account) -> [String; 3] {
    ids(&served(app, who, None).await).map(|id| id.expect("a puzzle"))
}

#[tokio::test]
async fn r8357001_a_fast_or_seen_solve_moves_no_daily() {
    let (app, who, _) = solver().await;
    let [easy, medium, _] = ids(&served(&app, &who, None).await).map(|id| id.expect("a puzzle"));
    // Submitted the moment it was served.
    let answer = solve(&app, &who, &easy).await;
    assert_eq!((answer["tooFast"].clone(), answer["counted"].clone()), (json!(true), json!(false)));
    advance(THINKING_MS).await;
    assert_eq!(attempt(&app, Some(&who.token), &medium, false).await.0, 200);
    let path = format!("/api/puzzles/{medium}/solution");
    let (status, _, shown) = call(&app, "GET", &path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{shown}");
    let answer = solve(&app, &who, &medium).await;
    assert_eq!(answer["counted"], json!(false));
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak, player.streak_day), (counts(0, 0, 0), 0, None));
    // Solved all the same, as the day's page shows it.
    assert_eq!(states(&served(&app, &who, None).await), ["solved", "solved", "unattempted"]);
}

#[tokio::test]
async fn r8357002_the_archive_is_unrated_and_adds_no_daily() {
    let (app, who, _) = solver().await;
    let day = today();
    let kept = open(&app, &who).await;
    next_day().await;
    let body = served(&app, &who, Some(&day)).await;
    assert_eq!(body["day"], json!(day));
    assert_eq!(ids(&body).map(|id| id.expect("a puzzle")), kept);
    advance(THINKING_MS).await;
    let answer = solve(&app, &who, &kept[0]).await;
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(false), json!(true)));
    assert_eq!(answer["solved"], json!({ "easy": 1, "medium": 0, "hard": 0 }));
    let player = profile(&app, &who).await;
    assert_eq!((player.dailies, player.streak, player.puzzle_rated), (counts(0, 0, 0), 0, 0), "{player:?}");
    assert_eq!(states(&served(&app, &who, Some(&day)).await), ["solved", "unattempted", "unattempted"]);
}

#[tokio::test]
async fn r8357002_a_future_bad_or_unopened_day_is_refused() {
    let (app, who, asked) = solver_with(|_, tier| tier != Tier::Hard).await;
    let tomorrow = day_of(tomorrow_start());
    let yesterday = day_of(now_ms() - MS_PER_DAY);
    for bad in [tomorrow.as_str(), "2026-02-30", "20260101", "yesterday", ""] {
        let (status, body) = daily(&app, Some(&who.token), Some(bad)).await;
        assert_eq!(status, 400, "{bad}: {body}");
    }
    let (status, body) = daily(&app, Some(&who.token), Some(&yesterday)).await;
    assert_eq!(status, 404, "{body}");
    assert!(asked.lock().expect("asked").is_empty());
    assert!(stored(&app).await.is_empty());
    // A past day with rows replaces a retired puzzle, and is never given a tier it never had.
    let day = today();
    let first = served(&app, &who, None).await;
    let easy = id_of(&first, 0).expect("easy");
    assert_eq!(id_of(&first, 2), None);
    next_day().await;
    asked.lock().expect("asked").clear();
    q!(app, puzzles_retire(&easy, now_ms(), "earlier_patch"));
    let body = served(&app, &who, Some(&day)).await;
    assert_eq!(row(&app, &id_of(&body, 0).expect("easy")).await.seed, format!("puzzle-{day}-easy-1"));
    assert_eq!(id_of(&body, 1), id_of(&first, 1));
    assert_eq!(id_of(&body, 2), None);
    let tiers: Vec<Tier> = asked.lock().expect("asked").iter().map(|(_, tier, _)| *tier).collect();
    assert_eq!(tiers, [Tier::Easy]);
}

#[tokio::test]
async fn r8357002_a_guest_is_answered_and_nothing_is_stored() {
    let (app, _, _) = solver().await;
    let (status, body) = daily(&app, None, None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(states(&body), ["unattempted", "unattempted", "unattempted"]);
    let easy = id_of(&body, 0).expect("easy");
    let (status, answer) = attempt(&app, None, &easy, true).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["verdict"]["solved"], json!(true));
    assert_eq!((answer["rated"].clone(), answer["counted"].clone()), (json!(false), json!(false)));
    {
        let data = fake_lock(&app).await;
        assert!(data.tables.puzzles.attempts.is_empty(), "{:?}", data.tables.puzzles.attempts);
        assert!(data.tables.puzzles.profiles.is_empty(), "{:?}", data.tables.puzzles.profiles);
    }
    for _ in 1..PUZZLE_GUEST_PER_HOUR {
        assert_eq!(daily(&app, None, None).await.0, 200);
    }
    assert_eq!(daily(&app, None, None).await.0, 429);
}

/// The pool loop after its first turn: the paused clock stands while a turn works.
async fn looping(app: &Arc<App>) -> JoinHandle<()> {
    let looping = tokio::spawn(run_pool(Arc::clone(app)));
    tokio::time::sleep(Duration::from_millis(1)).await;
    looping
}

async fn next_turn() {
    tokio::time::sleep(Duration::from_millis(PUZZLE_POOL_PASS_MS + 1)).await;
}

/// The stored rows by day and tier: the walks race to insert, so the store's order is not the tiers'.
async fn by_slot(app: &App) -> Vec<PuzzleRow> {
    let mut rows = stored(app).await;
    rows.sort_by_key(|row| (row.day.clone(), row.daily_tier.map(|tier| tier as u8)));
    rows
}

async fn slots(app: &App) -> Vec<(Option<String>, Option<Tier>, String, String)> {
    by_slot(app).await.into_iter().map(|row| (row.day, row.daily_tier, row.puzzle.id, row.seed)).collect()
}

fn days_and_tiers(rows: &[PuzzleRow]) -> Vec<(PuzzleKind, Option<String>, Option<Tier>)> {
    rows.iter().map(|row| (row.kind, row.day.clone(), row.daily_tier)).collect()
}

fn three_of(day: &str) -> Vec<(PuzzleKind, Option<String>, Option<Tier>)> {
    [Tier::Easy, Tier::Medium, Tier::Hard]
        .map(|tier| (PuzzleKind::Daily, Some(day.to_string()), Some(tier)))
        .to_vec()
}

/// Holds the generator at `held` until the sender is used or dropped; the flag says it was reached.
fn hold_at(app: &App, held: Tier) -> (mpsc::Sender<()>, Arc<AtomicBool>) {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let reached = Arc::new(AtomicBool::new(false));
    let noted = Arc::clone(&reached);
    app.puzzles.daily.set_generator(Arc::new(move |seed: &str, tier, _family, _version: &str| {
        if tier == held {
            noted.store(true, Ordering::SeqCst);
            let _ = gate.lock().expect("the gate").recv();
        }
        stub_generated(seed, tier)
    }));
    (release, reached)
}

/// A request for today's three, answered while `held`'s walk is still in the generator past midnight.
async fn walk_across_midnight(
    app: &Arc<App>,
    who: &Account,
    held: Tier,
    before: usize,
) -> (mpsc::Sender<()>, Value) {
    let (release, reached) = hold_at(app, held);
    let request = tokio::spawn({
        let (app, token) = (Arc::clone(app), who.token.clone());
        async move { daily(&app, Some(&token), None).await }
    });
    while !reached.load(Ordering::SeqCst) || stored(app).await.len() < before {
        tokio::task::yield_now().await;
    }
    move_to(tomorrow_start() + 1).await;
    let (status, body) = request.await.expect("the request");
    assert_eq!(status, 200, "{body}");
    (release, body)
}

/// Waits for the walks out to store up to `count` puzzles.
async fn stored_up_to(app: &App, count: usize) {
    while stored(app).await.len() < count {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn r8357000_a_walk_that_crosses_midnight_fills_its_own_day() {
    let (app, who, _) = solver().await;
    let first = today();
    let (release, body) = walk_across_midnight(&app, &who, Tier::Hard, 2).await;
    assert_ne!(today(), first);
    assert_eq!((body["day"].clone(), id_of(&body, 2)), (json!(first), None));
    release.send(()).expect("the walk waits");
    stored_up_to(&app, 3).await;
    assert_eq!(days_and_tiers(&by_slot(&app).await), three_of(&first));
    let hard = by_slot(&app).await.pop().expect("hard");
    assert_eq!(hard.seed, format!("puzzle-{first}-hard-0"));
    // The new day's three are its own, and the day before reads whole.
    release.send(()).expect("the new day's walk waits");
    let second = served(&app, &who, None).await;
    assert_eq!(second["day"], json!(today()));
    let held = served(&app, &who, Some(&first)).await;
    assert_eq!(id_of(&held, 2), Some(hard.puzzle.id));
    assert!(ids(&held).iter().zip(ids(&second)).all(|(old, new)| new.is_some() && *old != new));
}

#[tokio::test]
async fn a_past_day_read_while_its_only_walk_is_out_is_not_found() {
    let (app, who, _) = solver().await;
    let first = today();
    let (release, body) = walk_across_midnight(&app, &who, Tier::Easy, 0).await;
    assert_eq!(ids(&body), [None, None, None]);
    // Nothing is stored for the day yet, so it reads as one that never had a puzzle.
    let (status, body) = daily(&app, Some(&who.token), Some(&first)).await;
    assert_eq!(status, 404, "{body}");
    release.send(()).expect("the walk waits");
    stored_up_to(&app, 3).await;
    let held = served(&app, &who, Some(&first)).await;
    assert!(ids(&held).iter().all(Option::is_some), "{held}");
}

#[tokio::test]
async fn an_attempt_on_a_daily_retired_in_its_day_is_refused_and_moves_nothing() {
    let (app, who, _) = solver().await;
    let [easy, _, _] = open(&app, &who).await;
    q!(app, puzzles_retire(&easy, now_ms(), "earlier_patch"));
    let (status, answer) = attempt(&app, Some(&who.token), &easy, true).await;
    assert_eq!(status, 409, "{answer}");
    let player = q!(app, puzzle_profiles_get(&who.id));
    assert!(player.is_none_or(|player| player.dailies == counts(0, 0, 0)
        && player.solved == counts(0, 0, 0)
        && (player.streak, player.streak_day) == (0, None)));
    let body = served(&app, &who, None).await;
    assert_ne!(id_of(&body, 0), Some(easy));
    assert_eq!(states(&body), ["unattempted", "unattempted", "unattempted"]);
}

/// R9529000: the resend of a stored daily answers as the first send did, its puzzle retired or its grace past.
#[tokio::test]
async fn a_daily_sent_again_with_its_key_moves_nothing() {
    let (app, who, _) = solver().await;
    let [easy, medium, _] = open(&app, &who).await;
    let send = async |id: &str, key: &str| {
        let log = line_of(&row(&app, id).await.puzzle);
        let body = json!({ "puzzleId": id, "mode": "daily", "log": log, "clientMs": THINKING_MS });
        let (status, _, answer) = call_with_key(&app, "POST", ATTEMPTS, Some(&who.token), body, key).await;
        assert_eq!(status, 200, "{answer}");
        answer
    };
    let (one, two) = ("00000000-0000-4000-8000-000000010131", "00000000-0000-4000-8000-000000010132");
    let firsts = (send(&easy, one).await, send(&medium, two).await);
    let before = profile(&app, &who).await;
    assert_eq!((before.dailies, before.streak), (counts(1, 1, 0), 1), "{before:?}");
    q!(app, puzzles_retire(&easy, now_ms(), "earlier_patch"));
    next_day().await;
    assert_eq!((send(&easy, one).await, send(&medium, two).await), firsts);
    assert_eq!(profile(&app, &who).await, before);
}

#[tokio::test]
async fn r9092000_one_turn_stores_the_days_three_before_any_request() {
    let (app, who, asked) = solver().await;
    let day = today();
    let started = now_ms();
    let looping = looping(&app).await;
    assert!(now_ms() - started < PUZZLE_POOL_PASS_MS as i64, "more than one turn");
    let rows = by_slot(&app).await;
    assert_eq!(days_and_tiers(&rows), three_of(&day));
    assert_eq!(asked.lock().expect("asked").len(), 3);
    let body = served(&app, &who, None).await;
    let held: Vec<Option<String>> = rows.into_iter().map(|row| Some(row.puzzle.id)).collect();
    assert_eq!(ids(&body).to_vec(), held);
    next_turn().await;
    assert_eq!(asked.lock().expect("asked").len(), 3);
    assert_eq!(stored(&app).await.len(), 3);
    looping.abort();
}

#[tokio::test]
async fn r9092000_the_loop_makes_what_a_first_request_would() {
    let keep = |seed: &str, tier: Tier| !(tier == Tier::Medium && seed.ends_with("-0"));
    let (by_loop, _, _) = solver_with(keep).await;
    let by_request = empty_test_app().await;
    let who = account(&by_request, 1, "Solver").await;
    let (generator, _) = daily_stub(keep);
    by_request.puzzles.daily.set_generator(generator);
    let looping = looping(&by_loop).await;
    served(&by_request, &who, None).await;
    let made = slots(&by_loop).await;
    assert_eq!(made.len(), 3, "{made:?}");
    assert_eq!(made, slots(&by_request).await);
    assert!(
        made.iter().any(|(_, tier, _, seed)| *tier == Some(Tier::Medium) && seed.ends_with("-medium-1")),
        "{made:?}"
    );
    looping.abort();
}

#[tokio::test]
async fn r9092000_a_new_day_gets_its_three_and_no_later_day_any() {
    let (app, _, _) = solver().await;
    let first = today();
    let looping = looping(&app).await;
    let before = slots(&app).await;
    move_to(tomorrow_start() - 2 * PUZZLE_POOL_PASS_MS as i64).await;
    next_turn().await;
    assert_eq!(today(), first);
    assert_eq!(slots(&app).await, before);
    move_to(tomorrow_start()).await;
    next_turn().await;
    let second = today();
    assert_ne!(second, first);
    let rows = by_slot(&app).await;
    assert_eq!(days_and_tiers(&rows), [three_of(&first), three_of(&second)].concat());
    assert_eq!(slots(&app).await[..3], before[..]);
    looping.abort();
}

#[tokio::test]
async fn r9092000_a_request_during_the_loops_walk_joins_it() {
    let (app, who, _) = solver().await;
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let asked: Asked = Arc::default();
    let noted = Arc::clone(&asked);
    app.puzzles.daily.set_generator(Arc::new(move |seed: &str, tier, family, _version: &str| {
        noted.lock().expect("asked").push((seed.to_string(), tier, family));
        if tier == Tier::Easy {
            // Released by the test, or by its sender dropping.
            let _ = gate.lock().expect("the gate").recv();
        }
        stub_generated(seed, tier)
    }));
    let looping = tokio::spawn(run_pool(Arc::clone(&app)));
    while asked.lock().expect("asked").is_empty() {
        tokio::task::yield_now().await;
    }
    let request = tokio::spawn({
        let app = Arc::clone(&app);
        let token = who.token.clone();
        async move { daily(&app, Some(&token), None).await }
    });
    // Lets the request reach its wait.
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert!(!request.is_finished() && stored(&app).await.is_empty());
    release.send(()).expect("the walk waits");
    let (status, body) = request.await.expect("the request");
    assert_eq!(status, 200, "{body}");
    assert!(ids(&body).iter().all(Option::is_some), "{body}");
    assert_eq!(days_and_tiers(&by_slot(&app).await), three_of(&today()));
    let tiers: Vec<Tier> = asked.lock().expect("asked").iter().map(|(_, tier, _)| *tier).collect();
    assert_eq!(tiers, [Tier::Easy, Tier::Medium, Tier::Hard]);
    looping.abort();
}

#[tokio::test]
async fn r9315000_a_second_daily_read_folds_nothing() {
    let (app, who, asked) = solver().await;
    let day = today();
    for (name, tier) in TIERS.into_iter().zip([Tier::Easy, Tier::Medium, Tier::Hard]) {
        let mut stored = PuzzleRow::generated(spell_puzzle(&format!("puzzle-{name}"), tier), "test-seed", 1);
        stored.kind = PuzzleKind::Daily;
        stored.day = Some(day.clone());
        stored.daily_tier = Some(tier);
        assert!(q!(app, puzzles_insert(&stored)), "{name}");
    }
    let first = ids(&served(&app, &who, None).await);
    assert_eq!(first, TIERS.map(|name| Some(format!("puzzle-{name}"))));
    // From here on, a fold of any of the three panics, is counted and retires it.
    let runs = Arc::new(AtomicUsize::new(0));
    install_panicking_plays(&[SPELL.to_string()], Arc::clone(&runs));
    assert_eq!(ids(&served(&app, &who, None).await), first);
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert!(asked.lock().expect("the candidates").is_empty());
}
