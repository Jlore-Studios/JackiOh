//! §18.15 (#9975), R9975001: the routes of Battlegrounds' Puzzle Hall of Fame (`src/battlegrounds/puzzles/hall.rs`,
//! migration 0156).

use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use jackioh_run::battlegrounds::{BgAction, BgHallPuzzle, bg_hall_of_fame, bg_puzzle_told};
use jackioh_server::app::App;
use jackioh_server::battlegrounds::content;
use serde_json::{Value, json};

use crate::support::common::{bot_call, code_is, mint_bot};
use crate::support::deps::{TestAppOptions, call, empty_test_app, test_app_with};
use crate::support::store::{Account, account, fake_lock, q};

const BASE: &str = "/api/battlegrounds/puzzles";

static HALL: LazyLock<Vec<BgHallPuzzle>> = LazyLock::new(|| bg_hall_of_fame(content()));

async fn solver() -> (Arc<App>, Account) {
    let app = empty_test_app().await;
    let who = account(&app, 1, "Solver").await;
    (app, who)
}

async fn get(app: &Arc<App>, token: Option<&str>, path: &str) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", &format!("{BASE}/{path}"), token, Value::Null).await;
    (status, body)
}

fn body_of(held: &BgHallPuzzle, log: &[BgAction]) -> Value {
    json!({ "puzzleId": held.id, "version": held.puzzle.version, "log": log, "clientMs": 0 })
}

async fn post(app: &Arc<App>, token: Option<&str>, body: Value) -> (u16, Value) {
    let (status, _, answer) = call(app, "POST", &format!("{BASE}/hall/attempts"), token, body).await;
    (status, answer)
}

async fn hall_of(app: &Arc<App>, token: Option<&str>) -> Value {
    let (status, body) = get(app, token, "hall").await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn kept(app: &App) -> usize {
    fake_lock(app).await.tables.battlegrounds.puzzles.hall_solves.len()
}

#[tokio::test]
async fn r9975001_the_hall_lists_twenty_and_leaks_no_answer() {
    let (app, who) = solver().await;
    for token in [None, Some(who.token.as_str())] {
        let body = hall_of(&app, token).await;
        assert_eq!(body["solved"], json!(0));
        let text = body.to_string();
        let shown = body["puzzles"].as_array().expect("the puzzles");
        assert_eq!((shown.len(), HALL.len()), (20, 20));
        for (entry, held) in shown.iter().zip(HALL.iter()) {
            assert_eq!(entry["puzzle"]["puzzle"], json!(held.puzzle), "{}", held.id);
            assert_eq!(
                (&entry["title"], &entry["hint"], &entry["solved"], &entry["puzzle"]["id"]),
                (&json!(held.title), &json!(held.hint), &json!(false), &json!(held.id))
            );
            let keys = |value: &Value| -> BTreeSet<String> {
                value.as_object().expect("an object").keys().cloned().collect()
            };
            assert_eq!(keys(entry), BTreeSet::from(["title", "hint", "solved", "puzzle"].map(String::from)));
            assert_eq!(
                keys(&entry["puzzle"]),
                BTreeSet::from(["id", "tier", "rating", "puzzle"].map(String::from))
            );
            for log in [&held.solution, &held.tempting] {
                assert!(!text.contains(&json!(log).to_string()), "{}", held.id);
            }
            assert!(!text.contains(&held.idea), "{}", held.id);
        }
    }
}

#[tokio::test]
async fn r9975001_a_solve_is_kept_once_and_moves_no_rating() {
    let (app, who) = solver().await;
    let held = &HALL[0];
    let before = get(&app, Some(&who.token), "me").await.1;
    assert_eq!(before["hallSolved"], json!(0));
    for counted in [true, false] {
        let (status, answer) = post(&app, Some(&who.token), body_of(held, &held.solution)).await;
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["verdict"]["solved"], json!(true));
        assert_eq!(answer["counted"], json!(counted));
        assert_eq!((&answer["rated"], &answer["tooFast"]), (&json!(false), &json!(false)));
        assert_eq!((&answer["rating"], &answer["solved"]), (&Value::Null, &Value::Null));
    }
    let hall = hall_of(&app, Some(&who.token)).await;
    assert_eq!(hall["solved"], json!(1));
    let marks = hall["puzzles"].as_array().expect("the puzzles").iter();
    let solved: Vec<&Value> =
        marks.filter(|entry| entry["solved"] == json!(true)).map(|entry| &entry["puzzle"]["id"]).collect();
    assert_eq!(solved, [&json!(held.id)]);
    let mut after = get(&app, Some(&who.token), "me").await.1;
    assert_eq!(after["hallSolved"], json!(1));
    after["hallSolved"] = json!(0);
    assert_eq!(after, before, "no rating, count or streak moves");
    assert_eq!(q!(app, bg_puzzle_profiles_get(&who.id)), None);
}

#[tokio::test]
async fn r9975001_a_miss_and_a_guests_solve_keep_nothing() {
    let (app, who) = solver().await;
    let held = &HALL[0];
    let (status, missed) = post(&app, Some(&who.token), body_of(held, &held.tempting)).await;
    assert_eq!((status, &missed["verdict"]["solved"]), (200, &json!(false)), "{missed}");
    let (status, solved) = post(&app, None, body_of(held, &held.solution)).await;
    assert_eq!((status, &solved["verdict"]["solved"]), (200, &json!(true)), "{solved}");
    assert_eq!((&missed["counted"], &solved["counted"]), (&json!(false), &json!(false)));
    assert_eq!(kept(&app).await, 0);
}

#[tokio::test]
async fn r9975001_the_solution_waits_for_a_solve() {
    let (app, who) = solver().await;
    let held = &HALL[0];
    let path = format!("hall/{}/solution", held.id);
    assert_eq!(get(&app, None, &path).await.0, 401);
    post(&app, Some(&who.token), body_of(held, &held.tempting)).await;
    assert_eq!(get(&app, Some(&who.token), &path).await.0, 409);
    post(&app, Some(&who.token), body_of(held, &held.solution)).await;
    let (status, answer) = get(&app, Some(&who.token), &path).await;
    assert_eq!(status, 200, "{answer}");
    let told = bg_puzzle_told(&held.puzzle, &held.solution, content()).expect("a legal answer");
    assert_eq!(answer, json!({ "puzzleId": held.id, "log": held.solution, "told": told, "why": held.idea }));
}

#[tokio::test]
async fn r9975001_another_version_is_409_and_an_unknown_puzzle_404() {
    let (app, who) = solver().await;
    let held = &HALL[0];
    let mut body = body_of(held, &held.solution);
    body["version"]["content"] = json!("another");
    assert_eq!(post(&app, Some(&who.token), body).await.0, 409);
    let mut body = body_of(held, &held.solution);
    body["puzzleId"] = json!("bg-hof-99");
    assert_eq!(post(&app, Some(&who.token), body).await.0, 404);
    assert_eq!(get(&app, Some(&who.token), "hall/bg-hof-99/solution").await.0, 404);
    assert_eq!(post(&app, Some(&who.token), json!({ "puzzleId": held.id })).await.0, 400);
    assert_eq!(kept(&app).await, 0);
}

const ROUTES: [(&str, &str); 3] =
    [("GET", "hall"), ("POST", "hall/attempts"), ("GET", "hall/bg-hof-01/solution")];

#[tokio::test]
async fn r9975001_bot_tokens_and_closed_modes_are_refused() {
    let (app, who) = solver().await;
    let token = mint_bot(&app, &who, &["account:read"]).await;
    for (method, path) in ROUTES {
        let (status, _, body) =
            bot_call(&app, method, &format!("{BASE}/{path}"), &token, json!({}), None).await;
        assert!(status == 403 && code_is(&body, "bot_forbidden"), "{method} {path}: {status} {body}");
    }
    for (battlegrounds, puzzles) in [("off", true), ("on", false), ("on", true)] {
        let env = vec![("BATTLEGROUNDS".to_string(), battlegrounds.to_string())];
        let options = TestAppOptions { env, e2e: false, skip_fixtures: true, ..TestAppOptions::default() };
        let app = test_app_with(options).await;
        app.puzzles.set_open(puzzles);
        let who = account(&app, 1, "Solver").await;
        let (_, _, unknown) = call(&app, "GET", "/api/no-such-path", Some(&who.token), Value::Null).await;
        for (method, path) in ROUTES {
            let (status, _, body) =
                call(&app, method, &format!("{BASE}/{path}"), Some(&who.token), json!({})).await;
            let closed = (status, &body) == (404, &unknown);
            assert_eq!(closed, battlegrounds == "off" || !puzzles, "{method} {path}: {status} {body}");
        }
    }
}
