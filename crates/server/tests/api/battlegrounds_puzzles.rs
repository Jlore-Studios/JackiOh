//! §18.15 (#9973): the routes of Battlegrounds puzzles (`src/battlegrounds/puzzles/`, migration 0154): the pick and
//! the Daily (R9973000), the version (R9973001), attempts and the solution (R9973002), and who may play (R9973003).

use std::sync::Arc;

use jackioh_run::battlegrounds::{BgAction, bg_puzzle_told, bg_puzzle_version};
use jackioh_run::config::BG_ACTIONS_MAX;
use jackioh_run::puzzle::Tier;
use jackioh_server::admin::daily::{day_of, parse_day};
use jackioh_server::app::{App, now_ms};
use jackioh_server::battlegrounds::content;
use jackioh_server::battlegrounds::puzzles::{BgPuzzleProfile, BgPuzzleRow};
use jackioh_server::config::{
    DAILY_PUZZLE_GRACE_MS, MS_PER_DAY, MS_PER_HOUR, PUZZLE_GUEST_PER_HOUR, PUZZLE_PLAYER_START_RATING,
};
use serde_json::{Value, json};

use crate::support::bg_puzzles::{WHY, bg_row, bg_seed, bg_seed_row, bg_stored, bg_stub};
use crate::support::common::{bot_call, code_is, mint_bot};
use crate::support::deps::{TestAppOptions, call, call_with_key, empty_test_app, test_app_with};
use crate::support::puzzles::{line_of, seed};
use crate::support::store::{Account, account, advance, fake_lock, q};

const BASE: &str = "/api/battlegrounds/puzzles";
/// Long enough that no attempt here is too fast, by the client's clock or the server's.
const THINKING_MS: i64 = 60_000;
const KEY: &str = "00000000-0000-4000-8000-000000009973";

async fn solver() -> (Arc<App>, Account) {
    let app = empty_test_app().await;
    let who = account(&app, 1, "Solver").await;
    (app, who)
}

async fn get(app: &Arc<App>, token: Option<&str>, path: &str) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", &format!("{BASE}/{path}"), token, Value::Null).await;
    (status, body)
}

async fn next_id(app: &Arc<App>, who: &Account) -> String {
    let (status, body) = get(app, Some(&who.token), "next?tier=easy").await;
    assert_eq!(status, 200, "{body}");
    body["puzzle"]["id"].as_str().expect("a puzzle id").to_string()
}

fn body_of(row: &BgPuzzleRow, log: &[BgAction]) -> Value {
    json!({
        "puzzleId": row.id, "version": bg_puzzle_version(content()), "log": log, "clientMs": THINKING_MS,
    })
}

async fn post(app: &Arc<App>, token: Option<&str>, body: Value) -> (u16, Value) {
    let (status, _, answer) = call(app, "POST", &format!("{BASE}/attempts"), token, body).await;
    (status, answer)
}

/// A judged attempt of `who`'s: the answer, or nothing played.
async fn attempt(app: &Arc<App>, who: &Account, row: &BgPuzzleRow, solve: bool) -> Value {
    let log = if solve { row.solution.as_slice() } else { &[] };
    let (status, answer) = post(app, Some(&who.token), body_of(row, log)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["verdict"]["solved"], json!(solve), "{answer}");
    answer
}

async fn solution(app: &Arc<App>, token: Option<&str>, row: &BgPuzzleRow) -> (u16, Value) {
    get(app, token, &format!("{}/solution", row.id)).await
}

async fn stored(app: &App, id: &str) -> BgPuzzleRow {
    q!(app, bg_puzzles_get(id)).expect("the puzzle is stored")
}

async fn player(app: &App, who: &Account) -> BgPuzzleProfile {
    q!(app, bg_puzzle_profiles_get(&who.id)).expect("the player's row")
}

async fn attempts_held(app: &App) -> usize {
    fake_lock(app).await.tables.battlegrounds.puzzles.attempts.len()
}

fn flags(answer: &Value) -> (bool, bool) {
    (answer["rated"].as_bool().expect("rated"), answer["counted"].as_bool().expect("counted"))
}

/// What of `row`'s answer is in `body`: its log, a line of it in words, or why it is a puzzle.
fn leaks(row: &BgPuzzleRow, body: &Value) -> Vec<String> {
    let told = bg_puzzle_told(&row.puzzle, &row.solution, content()).expect("a legal answer");
    assert!(told.len() > 1 && !row.solution.is_empty());
    let text = body.to_string();
    let log = json!(row.solution).to_string();
    let mut needles = vec![log, WHY.to_string()];
    needles.extend(told);
    needles.retain(|needle| text.contains(needle.as_str()));
    needles
}

#[tokio::test]
async fn r9973002_no_answer_carries_the_solution_early() {
    let (app, who) = solver().await;
    let (generator, _) = bg_stub(|_, _| true);
    app.bg_puzzles.set_generator(generator);
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    let token = Some(who.token.as_str());
    let mut seen = Vec::new();
    for caller in [token, None] {
        for path in ["next?tier=easy", "next?tier=medium", "daily", "me"] {
            seen.push(get(&app, caller, path).await);
        }
        seen.push(solution(&app, caller, &row).await);
    }
    let keys =
        |value: &Value| -> Vec<String> { value.as_object().expect("an object").keys().cloned().collect() };
    let shown = &seen[0].1["puzzle"];
    assert_eq!(keys(shown), ["id", "puzzle", "rating", "tier"]);
    assert_eq!(keys(&shown["puzzle"]), ["goal", "position", "seeds", "version"]);
    assert_eq!(keys(&seen[2].1["puzzles"][0]["puzzle"]), ["id", "puzzle", "rating", "tier"]);

    let mut stale = body_of(&row, &[]);
    stale["version"]["content"] = json!("other");
    let refused = [
        stale,
        body_of(&row, &[BgAction::Buy { uid: 999 }]),
        body_of(&row, &vec![BgAction::Buy { uid: 1 }; BG_ACTIONS_MAX as usize + 1]),
        json!({ "puzzleId": row.id }),
        body_of(&bg_row(Tier::Easy, 950.0), &[]),
    ];
    for caller in [token, None] {
        for (body, expected) in refused.iter().zip([409, 400, 400, 400, 404]) {
            let (status, answer) = post(&app, caller, body.clone()).await;
            assert_eq!(status, expected, "{answer}");
            seen.push((status, answer));
        }
        seen.push(post(&app, caller, body_of(&row, &[])).await);
    }
    let missed = body_of(&row, &[]);
    let path = format!("{BASE}/attempts");
    let (_, _, first) = call_with_key(&app, "POST", &path, token, missed.clone(), KEY).await;
    let (_, _, again) = call_with_key(&app, "POST", &path, token, missed, KEY).await;
    assert_eq!(first, again);
    seen.extend([(200, first), (200, again), get(&app, token, "me").await]);
    // Each was made from a seed, the Daily's three as well, and the generator makes the answer again from it.
    let seeds: Vec<String> = bg_stored(&app).await.into_iter().map(|row| row.seed).collect();
    assert!(seeds.len() > 3, "{seeds:?}");
    for (status, body) in &seen {
        assert_eq!(leaks(&row, body), Vec::<String>::new(), "{status} {body}");
        let text = body.to_string();
        assert!(!seeds.iter().any(|seed| text.contains(seed.as_str())), "{status} {text}");
    }

    // The same search finds every part of it once it is given up.
    let (status, body) = solution(&app, token, &row).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(leaks(&row, &body).len(), 2 + row.solution.len(), "{body}");
    assert_eq!(keys(&body), ["log", "puzzleId", "told", "why"]);
}

#[tokio::test]
async fn r9973002_a_solve_is_rated_and_counted_once() {
    let (app, who) = solver().await;
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    let answer = attempt(&app, &who, &row, true).await;
    assert_eq!(flags(&answer), (true, true));
    let start = PUZZLE_PLAYER_START_RATING.round() as i64;
    assert_eq!(answer["rating"]["before"], json!(start));
    assert!(answer["rating"]["after"].as_i64() > Some(start), "{answer}");
    assert_eq!(answer["puzzleRating"]["before"], json!(950));
    assert!(answer["puzzleRating"]["after"].as_i64() < Some(950), "{answer}");
    let once = player(&app, &who).await;
    assert_eq!((once.rated, once.solved.easy), (1, 1));

    let again = attempt(&app, &who, &row, true).await;
    assert_eq!((flags(&again), &again["rating"]), ((false, false), &Value::Null));
    let twice = player(&app, &who).await;
    assert_eq!((twice.glicko, twice.rated, twice.solved), (once.glicko, 1, once.solved));
    let held = stored(&app, &row.id).await;
    assert_eq!((held.attempts, held.solves), (2, 2));

    let (status, own) = get(&app, Some(&who.token), "me").await;
    assert_eq!(status, 200, "{own}");
    assert_eq!((&own["rated"], &own["solved"]["easy"]), (&json!(1), &json!(1)), "{own}");
    assert_eq!(own["rating"], answer["rating"]["after"]);

    // Judged and stored, but faster than anyone plays it: neither, and the rated slot is spent.
    let quick = bg_seed(&app, Tier::Easy, 900.0).await;
    let mut body = body_of(&quick, &quick.solution);
    body["clientMs"] = json!(1);
    let (status, answer) = post(&app, Some(&who.token), body).await;
    assert_eq!((status, &answer["tooFast"]), (200, &json!(true)), "{answer}");
    assert_eq!(flags(&answer), (false, false));
    assert_eq!(flags(&attempt(&app, &who, &quick, true).await), (false, true));
}

#[tokio::test]
async fn r9973002_a_miss_is_rated_and_a_later_solve_counts_unrated() {
    let (app, who) = solver().await;
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    let miss = attempt(&app, &who, &row, false).await;
    assert_eq!(flags(&miss), (true, false));
    assert!(miss["rating"]["after"].as_i64() < miss["rating"]["before"].as_i64(), "{miss}");
    let after = player(&app, &who).await;
    assert_eq!(flags(&attempt(&app, &who, &row, true).await), (false, true));
    let solved = player(&app, &who).await;
    assert_eq!((solved.glicko, solved.rated, solved.solved.easy), (after.glicko, 1, 1));
}

#[tokio::test]
async fn r9973002_a_solve_after_the_solution_was_seen_counts_nothing() {
    let (app, who) = solver().await;
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    let token = Some(who.token.as_str());
    assert_eq!(solution(&app, token, &row).await.0, 404, "before any attempt");
    assert_eq!(get(&app, token, "no-uuid/solution").await.0, 404);
    attempt(&app, &who, &row, false).await;
    let other = account(&app, 2, "Other").await;
    assert_eq!(solution(&app, Some(&other.token), &row).await.0, 404, "another's attempt opens nothing");
    let (status, shown) = solution(&app, token, &row).await;
    assert_eq!((status, &shown["log"]), (200, &json!(row.solution)), "{shown}");
    assert_eq!(flags(&attempt(&app, &who, &row, true).await), (false, false));
    assert_eq!(player(&app, &who).await.solved.easy, 0);

    // One that was solved first stays counted.
    let solved = bg_seed(&app, Tier::Easy, 900.0).await;
    attempt(&app, &who, &solved, true).await;
    assert_eq!(solution(&app, token, &solved).await.0, 200);
    assert_eq!(player(&app, &who).await.solved.easy, 1);
}

#[tokio::test]
async fn r9973002_a_try_sent_twice_is_stored_once() {
    let (app, who) = solver().await;
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    let path = format!("{BASE}/attempts");
    let send =
        async |body: Value, key: &str| call_with_key(&app, "POST", &path, Some(&who.token), body, key).await;
    let solve = body_of(&row, &row.solution);
    let (one, two) = tokio::join!(send(solve.clone(), KEY), send(solve.clone(), KEY));
    assert_eq!((one.0, &one.2), (200, &two.2));
    assert_eq!(flags(&one.2), (true, true));
    q!(app, bg_puzzles_retire(&row.id, 5));
    let later = send(solve, KEY).await;
    assert_eq!((later.0, later.2), (200, one.2), "answered though the puzzle was retired since");
    assert_eq!(attempts_held(&app).await, 1);
    let held = stored(&app, &row.id).await;
    assert_eq!((held.attempts, held.solves, player(&app, &who).await.rated), (1, 1, 1));

    let (status, _, body) = send(body_of(&row, &[]), KEY).await;
    assert_eq!(status, 422, "{body}");
    let (status, _, body) = send(body_of(&row, &[]), "00000000-0000-4000-8000-000000009974").await;
    assert_eq!(status, 409, "a new try at a retired puzzle: {body}");
}

#[tokio::test]
async fn r9973002_a_refused_log_is_400_and_leaves_the_rated_slot() {
    let (app, who) = solver().await;
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    let long = vec![BgAction::Refresh { round: 6 }; BG_ACTIONS_MAX as usize + 1];
    for log in [vec![BgAction::Buy { uid: 999 }], vec![BgAction::Concede], long] {
        let (status, answer) = post(&app, Some(&who.token), body_of(&row, &log)).await;
        assert_eq!(status, 400, "{answer}");
    }
    assert_eq!((attempts_held(&app).await, stored(&app, &row.id).await.attempts), (0, 0));
    assert_eq!(flags(&attempt(&app, &who, &row, true).await), (true, true));
}

#[tokio::test]
async fn r9973002_the_card_games_rating_never_moves() {
    let (app, who) = solver().await;
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    attempt(&app, &who, &row, true).await;
    assert_eq!(q!(app, puzzle_profiles_get(&who.id)), None);
    let own = player(&app, &who).await;

    let card = seed(&app, "puzzle-card", Tier::Easy, 950.0).await;
    let body = json!({
        "puzzleId": card.puzzle.id, "mode": "infinite", "log": line_of(&card.puzzle), "clientMs": THINKING_MS,
    });
    let (status, _, answer) = call(&app, "POST", "/api/puzzles/attempts", Some(&who.token), body).await;
    assert_eq!((status, flags(&answer)), (200, (true, true)), "{answer}");
    assert_eq!(player(&app, &who).await, own);
}

#[tokio::test]
async fn r9973000_next_serves_the_nearest_untried() {
    let (app, who) = solver().await;
    // A new player's 1000 is Easy's top.
    let near = bg_seed(&app, Tier::Easy, 950.0).await;
    let far = bg_seed(&app, Tier::Easy, 420.0).await;
    bg_seed(&app, Tier::Easy, 399.0).await;
    bg_seed(&app, Tier::Medium, 1000.0).await;
    seed(&app, "puzzle-card", Tier::Easy, 1000.0).await;
    assert_eq!(next_id(&app, &who).await, near.id);
    assert_eq!(next_id(&app, &who).await, near.id, "a reload skips nothing");
    let (status, body) = get(&app, None, "next?tier=easy").await;
    assert_eq!((status, &body["puzzle"]["id"], &body["rating"]), (200, &json!(near.id), &Value::Null));
    attempt(&app, &who, &near, false).await;
    assert_eq!(next_id(&app, &who).await, far.id);
    attempt(&app, &who, &far, false).await;
    let (status, body) = get(&app, Some(&who.token), "next?tier=easy").await;
    assert!(status == 503 && code_is(&body, "unavailable"), "{status} {body}");
    assert_eq!(get(&app, Some(&who.token), "next?tier=hallOfFame").await.0, 400);
}

/// Noon of a day to come, so that nothing here crosses midnight by accident.
async fn to_noon_after(day: &str) {
    advance(parse_day(day).expect("a day") + MS_PER_DAY + 12 * MS_PER_HOUR - now_ms()).await;
}

async fn daily_ids(app: &Arc<App>, who: &Account, path: &str) -> Vec<String> {
    let (status, body) = get(app, Some(&who.token), path).await;
    assert_eq!(status, 200, "{body}");
    let entries = body["puzzles"].as_array().expect("three entries").iter();
    entries.map(|entry| entry["puzzle"]["id"].as_str().expect("a puzzle").to_string()).collect()
}

#[tokio::test]
async fn r9973000_the_daily_is_the_same_for_everyone_and_keeps_its_own_streak() {
    tokio::time::pause();
    let (app, who) = solver().await;
    let (generator, asked) = bg_stub(|_, _| true);
    app.bg_puzzles.set_generator(generator);
    let other = account(&app, 2, "Other").await;
    to_noon_after(&day_of(now_ms())).await;
    let first_day = day_of(now_ms());
    let ids = daily_ids(&app, &who, "daily").await;
    assert_eq!(ids.len(), 3);
    assert_eq!(daily_ids(&app, &other, "daily").await, ids);
    let seeds: Vec<(String, Tier)> = asked.lock().expect("asked").clone();
    let expected = [("easy", Tier::Easy), ("medium", Tier::Medium), ("hard", Tier::Hard)];
    assert_eq!(seeds.len(), 3, "{seeds:?}");
    for ((seed, tier), (name, asked)) in seeds.iter().zip(expected) {
        assert_eq!((seed.as_str(), *tier), (format!("puzzle-{first_day}-{name}-0").as_str(), asked));
    }
    assert_eq!(get(&app, Some(&who.token), "next?tier=easy").await.0, 503, "a day's puzzle is not pooled");

    advance(THINKING_MS).await;
    for id in &ids[..2] {
        let answer = attempt(&app, &who, &stored(&app, id).await, true).await;
        assert_eq!(flags(&answer), (true, true));
    }
    let state = |body: &Value, at: usize| body["puzzles"][at]["state"].clone();
    let (_, body) = get(&app, Some(&who.token), "daily").await;
    assert_eq!((state(&body, 0), state(&body, 2)), (json!("solved"), json!("unattempted")), "{body}");
    let own = player(&app, &who).await;
    assert_eq!((own.dailies.easy, own.dailies.medium, own.streak), (1, 1, 1));

    // The next day extends it; a past one, out of its time, moves neither it nor the rating.
    to_noon_after(&first_day).await;
    let second_day = day_of(now_ms());
    let next = daily_ids(&app, &who, "daily").await;
    assert_ne!(next, ids);
    advance(THINKING_MS).await;
    attempt(&app, &who, &stored(&app, &next[0]).await, true).await;
    assert_eq!(player(&app, &who).await.streak, 2);
    assert_eq!(daily_ids(&app, &who, &format!("daily?day={first_day}")).await, ids);
    let late = attempt(&app, &who, &stored(&app, &ids[2]).await, true).await;
    assert_eq!(flags(&late), (false, true));
    let own = player(&app, &who).await;
    assert_eq!((own.dailies.hard, own.streak, own.solved.hard), (0, 2, 1));
    assert_eq!(q!(app, puzzle_profiles_get(&who.id)), None, "the card game's streak is its own");

    // In the grace after its day it still counts.
    advance(parse_day(&second_day).expect("a day") + MS_PER_DAY + DAILY_PUZZLE_GRACE_MS - 1 - now_ms()).await;
    assert_eq!(flags(&attempt(&app, &who, &stored(&app, &next[1]).await, true).await), (true, true));
    assert_eq!(player(&app, &who).await.dailies.medium, 2);

    for (day, expected) in [("2020-01-01", 404), ("2999-01-01", 400), ("today", 400)] {
        assert_eq!(get(&app, Some(&who.token), &format!("daily?day={day}")).await.0, expected, "{day}");
    }
}

#[tokio::test]
async fn r9973000_a_retired_daily_is_replaced() {
    tokio::time::pause();
    let (app, who) = solver().await;
    // A refused candidate is passed over, too.
    let (generator, _) = bg_stub(|seed, _| !seed.ends_with("-0"));
    app.bg_puzzles.set_generator(generator);
    to_noon_after(&day_of(now_ms())).await;
    let ids = daily_ids(&app, &who, "daily").await;
    assert!(stored(&app, &ids[0]).await.seed.ends_with("-1"));
    q!(app, bg_puzzles_retire(&ids[0], 5));
    let replaced = daily_ids(&app, &who, "daily").await;
    assert_ne!(replaced[0], ids[0]);
    assert_eq!(replaced[1..], ids[1..]);
    assert!(stored(&app, &replaced[0]).await.seed.ends_with("-2"));
}

/// A puzzle stored by a build of other content.
fn from_elsewhere(rating: f64) -> BgPuzzleRow {
    let mut row = bg_row(Tier::Easy, rating);
    row.puzzle.version.content = "other".to_string();
    row
}

#[tokio::test]
async fn r9973001_a_puzzle_of_other_rules_is_stamped_anew_or_retired() {
    let (app, who) = solver().await;
    let mut broken = from_elsewhere(990.0);
    broken.solution.pop();
    let mut illegal = from_elsewhere(980.0);
    illegal.solution = vec![BgAction::Buy { uid: 999 }];
    let broken = bg_seed_row(&app, broken).await;
    let illegal = bg_seed_row(&app, illegal).await;
    let sound = bg_seed_row(&app, from_elsewhere(950.0)).await;
    let (status, body) = get(&app, Some(&who.token), "next?tier=easy").await;
    assert_eq!((status, &body["puzzle"]["id"]), (200, &json!(sound.id)), "{body}");
    let current = bg_puzzle_version(content());
    assert_eq!(body["puzzle"]["puzzle"]["version"], json!(current));
    assert_eq!(stored(&app, &sound.id).await.puzzle.version, current);
    for gone in [broken, illegal] {
        assert!(stored(&app, &gone.id).await.retired_at.is_some());
        let (status, answer) = post(&app, Some(&who.token), body_of(&gone, &[])).await;
        assert_eq!(status, 409, "{answer}");
    }
    assert_eq!(attempts_held(&app).await, 0);
}

#[tokio::test]
async fn r9973001_an_attempt_on_another_version_is_409_and_stores_nothing() {
    tokio::time::pause();
    let (app, who) = solver().await;
    // Shown by the build before this one, then stamped by this one as the attempt arrives.
    let row = bg_seed_row(&app, from_elsewhere(950.0)).await;
    let mut body = body_of(&row, &row.solution);
    body["version"] = json!(row.puzzle.version);
    let (status, answer) = post(&app, Some(&who.token), body).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!((attempts_held(&app).await, stored(&app, &row.id).await.attempts), (0, 0));
    assert_eq!(next_id(&app, &who).await, row.id, "asked for again, it is the same puzzle");
    advance(THINKING_MS).await;
    assert_eq!(flags(&attempt(&app, &who, &row, true).await), (true, true));
}

#[tokio::test]
async fn r9973003_a_guest_plays_unrated_within_the_shared_limit() {
    let app = empty_test_app().await;
    let row = bg_seed(&app, Tier::Easy, 950.0).await;
    seed(&app, "puzzle-card", Tier::Easy, 950.0).await;
    let (status, answer) = post(&app, None, body_of(&row, &row.solution)).await;
    assert_eq!((status, &answer["verdict"]["solved"]), (200, &json!(true)), "{answer}");
    assert_eq!(flags(&answer), (false, false));
    assert_eq!((&answer["rating"], &answer["solved"]), (&Value::Null, &Value::Null));
    assert_eq!((attempts_held(&app).await, stored(&app, &row.id).await.attempts), (0, 0));
    assert_eq!(get(&app, None, "me").await.0, 401);
    assert_eq!(solution(&app, None, &row).await.0, 401);

    // One allowance for both kinds of puzzle, served or attempted.
    let card = async || call(&app, "GET", "/api/puzzles/next?tier=easy", None, Value::Null).await.0;
    for _ in 1..PUZZLE_GUEST_PER_HOUR {
        assert_eq!(get(&app, None, "next?tier=easy").await.0, 200);
        assert_eq!(post(&app, None, body_of(&row, &[])).await.0, 200);
    }
    assert_eq!(card().await, 200);
    assert_eq!(card().await, 429);
    assert_eq!(get(&app, None, "next?tier=easy").await.0, 429);
    assert_eq!(post(&app, None, body_of(&row, &[])).await.0, 429);
}

/// Each route of these puzzles, with a method.
const ROUTES: [(&str, &str); 5] = [
    ("GET", "next?tier=easy"),
    ("GET", "daily"),
    ("POST", "attempts"),
    ("GET", "me"),
    ("GET", "00000000-0000-4000-8000-000000000001/solution"),
];

#[tokio::test]
async fn r9973003_bot_tokens_are_refused() {
    let (app, who) = solver().await;
    let token = mint_bot(&app, &who, &["account:read"]).await;
    for (method, path) in ROUTES {
        let (status, _, body) =
            bot_call(&app, method, &format!("{BASE}/{path}"), &token, json!({}), None).await;
        assert!(status == 403 && code_is(&body, "bot_forbidden"), "{method} {path}: {status} {body}");
    }
}

#[tokio::test]
async fn r9973003_the_routes_are_404_unless_both_modes_are_open() {
    for (battlegrounds, puzzles) in [("off", true), ("on", false), ("on", true)] {
        let env = vec![("BATTLEGROUNDS".to_string(), battlegrounds.to_string())];
        let app = test_app_with(TestAppOptions {
            env,
            e2e: false,
            skip_fixtures: true,
            ..TestAppOptions::default()
        })
        .await;
        app.puzzles.set_open(puzzles);
        let who = account(&app, 1, "Solver").await;
        let (_, _, unknown) = call(&app, "GET", "/api/no-such-path", Some(&who.token), Value::Null).await;
        for (method, path) in ROUTES {
            let (status, _, body) =
                call(&app, method, &format!("{BASE}/{path}"), Some(&who.token), json!({})).await;
            let closed = (status, &body) == (404, &unknown);
            assert_eq!(closed, battlegrounds == "off" || !puzzles, "{method} {path}: {status} {body}");
        }
        assert!(bg_stored(&app).await.is_empty());
    }
}
