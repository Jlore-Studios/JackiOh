//! `POST /api/e2e/puzzles` (#8367): what `e2e/cypress/e2e/65-puzzles.cy.ts` stands on.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use jackioh_run::battlegrounds::bg_hall_of_fame;
use jackioh_run::puzzle::{HallPuzzle, Tier};
use jackioh_server::api::e2e::{E2E_ACCOUNTS, seed_e2e_fixtures};
use jackioh_server::app::App;
use jackioh_server::battlegrounds::content;
use jackioh_server::config::{PUZZLE_BOARD_MIN_RATED, RUSH_BOARD_MIN_BATTLES, RUSH_DURATION_MS};
use jackioh_server::puzzles::e2e::{E2E_PUZZLES, E2E_PUZZLES_PATH};
use serde_json::{Value, json};

use crate::support::deps::{call, empty_test_app};
use crate::support::puzzles::{daily_stub, line_of, seed, solved_puzzle};
use crate::support::store::{Account, account, q, to_json};

const HALL: &str = "hof-01";

/// End-to-end mode on, a puzzle of the pool's own stored, and one refused seed among the fixed ones.
async fn stocked() -> (Arc<App>, Account) {
    let app = empty_test_app().await;
    let mut app = Arc::try_unwrap(app).unwrap_or_else(|_| panic!("the only reference"));
    app.env.e2e = true;
    let app = Arc::new(app);
    app.puzzles.daily.set_generator(daily_stub(|seed, _| seed != "e2e-puzzle-2").0);
    let hall = HallPuzzle { title: "First".to_string(), puzzle: solved_puzzle(HALL, Tier::HallOfFame) };
    app.puzzles.hall.set_puzzles(vec![hall]).await;
    seed(&app, "pool-made", Tier::Easy, 900.0).await;
    let who = account(&app, 1, "Solver").await;
    (app, who)
}

async fn ask(app: &Arc<App>, body: Value) -> (u16, Value) {
    let (status, _, answer) = call(app, "POST", E2E_PUZZLES_PATH, None, body).await;
    (status, answer)
}

#[tokio::test(start_paused = true)]
async fn the_fixed_puzzles_replace_the_pool_s_and_come_with_their_lines() {
    let (app, who) = stocked().await;
    for _ in 0..2 {
        let (status, answer) = ask(&app, json!({ "profileId": who.id })).await;
        assert_eq!(status, 200, "{answer}");
        let lines = answer["lines"].as_object().expect("the lines");
        // The pool's, the day's and the Hall of Fame's.
        assert_eq!(lines.len(), E2E_PUZZLES + 2, "{:?}", lines.keys().collect::<Vec<_>>());
        assert_eq!(lines[HALL], to_json(&line_of(&solved_puzzle(HALL, Tier::HallOfFame))));
        assert_eq!(answer["rushMs"], json!(RUSH_DURATION_MS));
        let held = q!(app, rush_candidates(&who.id));
        assert_eq!(held.len(), E2E_PUZZLES);
        assert!(held.iter().all(|puzzle| lines.contains_key(&puzzle.id)));
    }
    let (_, _, daily) = call(&app, "GET", "/api/puzzles/daily", Some(&who.token), Value::Null).await;
    let of_day = daily["puzzles"][0]["puzzle"]["id"].as_str().expect("the day's Easy");
    assert!(of_day.starts_with("puzzle-e2e-puzzle-"), "{daily}");

    let player = q!(app, puzzle_profiles_get(&who.id)).expect("a puzzle profile");
    assert_eq!(player.puzzle_rated, PUZZLE_BOARD_MIN_RATED - 1);
    assert_eq!(player.battle_games, RUSH_BOARD_MIN_BATTLES - 1);
}

const HELD_FOR: Duration = Duration::from_secs(20);

fn held_until(let_go: &AtomicBool) {
    let started = Instant::now();
    while !let_go.load(Ordering::SeqCst) && started.elapsed() < HELD_FOR {
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[tokio::test]
async fn an_ask_whose_caller_hangs_up_leaves_its_puzzles_to_the_next() {
    let (app, who) = stocked().await;
    let let_go = Arc::new(AtomicBool::new(false));
    let gate = Arc::clone(&let_go);
    let (generator, asked) = daily_stub(move |_, _| {
        held_until(&gate);
        true
    });
    app.puzzles.daily.set_generator(generator);
    let body = json!({ "profileId": who.id });
    let hung_up = tokio::spawn({
        let (app, body) = (Arc::clone(&app), body.clone());
        async move { ask(&app, body).await }
    });
    while asked.lock().expect("the seeds").is_empty() {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    hung_up.abort();
    assert!(hung_up.await.expect_err("the caller hung up").is_cancelled());
    let_go.store(true, Ordering::SeqCst);
    let (status, answer) = ask(&app, body).await;
    assert_eq!(status, 200, "{answer}");
    let mut seeds: Vec<String> =
        asked.lock().expect("the seeds").iter().map(|(seed, ..)| seed.clone()).collect();
    let made = seeds.len();
    seeds.sort();
    seeds.dedup();
    assert_eq!(seeds.len(), made, "a seed was made again");
}

#[tokio::test]
async fn a_slow_seed_holds_up_no_other() {
    let (app, who) = stocked().await;
    let let_go = Arc::new(AtomicBool::new(false));
    let gate = Arc::clone(&let_go);
    let slow = |seed: &str| seed == "e2e-puzzle-0";
    app.puzzles.daily.set_generator(
        daily_stub(move |seed, _| {
            if slow(seed) {
                held_until(&gate);
            }
            true
        })
        .0,
    );
    let (status, answer) = ask(&app, json!({ "profileId": who.id })).await;
    let_go.store(true, Ordering::SeqCst);
    assert_eq!(status, 200, "{answer}");
    let lines = answer["lines"].as_object().expect("the lines");
    assert!(!lines.contains_key("puzzle-e2e-puzzle-0"), "the answer waited for the slow seed");
}

/// The spec's player is a fixture account, whose id in the fixtures' store is no UUID.
#[tokio::test(start_paused = true)]
async fn it_takes_a_fixture_account_by_the_id_the_seed_gave_it() {
    let (app, _) = stocked().await;
    seed_e2e_fixtures(&app).await.expect("the reseed");
    let player = q!(app, profiles_get_by_user_id(E2E_ACCOUNTS[0].user_id)).expect("a profile");
    let (status, answer) = ask(&app, json!({ "profileId": player.id })).await;
    assert_eq!(status, 200, "{answer}");
}

#[tokio::test(start_paused = true)]
async fn a_rush_started_after_lasts_as_long_as_it_was_told() {
    let (app, who) = stocked().await;
    for (body, lasts) in [
        (json!({ "profileId": who.id, "rushMs": 45_000 }), 45_000),
        (json!({ "profileId": who.id }), RUSH_DURATION_MS),
    ] {
        let (status, answer) = ask(&app, body).await;
        assert_eq!((status, &answer["rushMs"]), (200, &json!(lasts)));
        let rush = json!({ "rush": "easy" });
        let (status, _, run) = call(&app, "POST", "/api/puzzles/rush", Some(&who.token), rush).await;
        assert_eq!(status, 200, "{run}");
        let at = |field: &str| run[field].as_i64().expect("a time");
        assert_eq!(at("deadline") - at("startedAt"), lasts);
    }
}

#[tokio::test(start_paused = true)]
async fn it_is_no_path_outside_end_to_end_mode_and_refuses_a_bad_body() {
    let (app, who) = stocked().await;
    for body in [
        json!({}),
        json!({ "profileId": "nobody" }),
        json!({ "profileId": who.id, "rushMs": 0 }),
        json!({ "profileId": who.id, "rushMs": RUSH_DURATION_MS + 1 }),
    ] {
        assert_eq!(ask(&app, body.clone()).await.0, 400, "{body}");
    }
    let mut app = Arc::try_unwrap(app).unwrap_or_else(|_| panic!("the only reference"));
    app.env.e2e = false;
    let app = Arc::new(app);
    let refused = ask(&app, json!({ "profileId": who.id })).await;
    let (status, _, unknown) = call(&app, "POST", "/api/e2e/no-such-route", None, Value::Null).await;
    assert_eq!(refused, (status, unknown));
    assert_eq!(status, 404);
}

/// #9974: `e2e/cypress/e2e/73-battlegrounds-puzzles.cy.ts` stands on it.
#[tokio::test(start_paused = true)]
async fn the_e2e_stock_serves_a_battlegrounds_puzzle_its_line_solves() {
    const BASE: &str = "/api/battlegrounds/puzzles";
    let (app, who) = stocked().await;
    let body = json!({ "profileId": who.id, "battlegrounds": true });
    // Asked again, as by a retried spec: one that was played before is not in the way.
    for solves in 1..=2 {
        let (status, answer) = ask(&app, body.clone()).await;
        assert_eq!(status, 200, "{answer}");
        let lines = answer["lines"].as_object().expect("the lines");
        let hall = bg_hall_of_fame(content());
        assert_eq!(lines.len(), 1 + hall.len());
        assert!(hall.iter().all(|held| lines[&held.id] == json!(held.solution)));
        let (status, _, next) =
            call(&app, "GET", &format!("{BASE}/next?tier=easy"), Some(&who.token), Value::Null).await;
        assert_eq!(status, 200, "{next}");
        let id = next["puzzle"]["id"].as_str().expect("an id");
        let attempt = json!({
            "puzzleId": id,
            "version": next["puzzle"]["puzzle"]["version"],
            "log": lines[id],
            "clientMs": 60_000,
        });
        tokio::time::advance(Duration::from_secs(60)).await;
        let (status, _, judged) =
            call(&app, "POST", &format!("{BASE}/attempts"), Some(&who.token), attempt).await;
        assert_eq!(status, 200, "{judged}");
        assert_eq!(judged["verdict"]["solved"], json!(true));
        assert_eq!(judged["solved"]["easy"], json!(solves));
    }

    let mut closed = Arc::try_unwrap(app).unwrap_or_else(|_| panic!("the only reference"));
    closed.env.e2e = false;
    assert_eq!(ask(&Arc::new(closed), body).await.0, 404);
}
