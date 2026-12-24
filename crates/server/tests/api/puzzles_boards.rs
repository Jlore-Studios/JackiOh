//! §17.13: the puzzle leaderboards (`src/puzzles/boards.rs`, migration 0129; issue #8362): who each board
//! lists and in what order (R8362000), its pages across ties (R8362001) and the minute a page is kept (R8362002).

use std::sync::Arc;

use jackioh_server::app::App;
use jackioh_server::config::{
    MS_PER_SECOND, PUZZLE_BOARD_CACHE_PAGES, PUZZLE_BOARD_CACHE_TTL_SECONDS, PUZZLE_BOARD_MIN_RATED,
    PUZZLE_BOARD_PAGE, RUSH_BOARD_MIN_BATTLES,
};
use jackioh_server::db::store::ProfileStatus;
use jackioh_server::puzzles::{PuzzleProfile, RushBests, TierCounts};
use serde_json::{Value, json};

use crate::support::deps::{call, empty_test_app};
use crate::support::store::{Account, account, advance, fake_lock, q, uuid};
use crate::support::test_app::{TestAppOptions, test_app_with};

const BOARDS: &str = "/api/puzzles/leaderboards";

/// Gives `who` a puzzle row, `edit` setting its numbers.
async fn numbers(app: &Arc<App>, who: &Account, edit: impl FnOnce(&mut PuzzleProfile)) {
    let mut row = q!(app, puzzle_profiles_lock(&PuzzleProfile::start(&who.id, 0)));
    edit(&mut row);
    q!(app, puzzle_profiles_put(&row));
}

async fn board(app: &Arc<App>, who: Option<&Account>, query: &str) -> Value {
    let token = who.map(|who| who.token.as_str());
    let (status, _, body) = call(app, "GET", &format!("{BOARDS}?{query}"), token, Value::Null).await;
    // No query or body in the message: they carry a player's id, which CodeQL counts as logged in the clear.
    assert_eq!(status, 200, "a board's page");
    body
}

async fn refused(app: &Arc<App>, query: &str) -> Value {
    let (status, _, body) = call(app, "GET", &format!("{BOARDS}?{query}"), None, Value::Null).await;
    assert_eq!(status, 400, "{query}: {body}");
    body
}

/// `username rank value` of each row.
fn lines(body: &Value) -> Vec<String> {
    let rows = body["rows"].as_array().expect("rows");
    rows.iter()
        .map(|row| format!("{} {} {}", row["username"].as_str().expect("a name"), row["rank"], row["value"]))
        .collect()
}

fn counts(easy: i64, medium: i64, hard: i64) -> TierCounts {
    TierCounts { easy, medium, hard }
}

#[tokio::test]
async fn r8362000_each_board_and_tab_ranks_its_own_count_best_first() {
    let app = empty_test_app().await;
    let ann = account(&app, 1, "Ann").await;
    let bob = account(&app, 2, "Bob").await;
    let cat = account(&app, 3, "Cat").await;
    let none = account(&app, 4, "None").await;
    numbers(&app, &ann, |row| {
        row.dailies = counts(5, 1, 0);
        row.solved = counts(1, 9, 0);
        row.rush_best = RushBests { easy: 3, medium: 0, hard: 1, mixed: 7 };
    })
    .await;
    numbers(&app, &bob, |row| {
        row.dailies = counts(1, 2, 4);
        row.solved = counts(30, 0, 0);
        row.rush_best = RushBests { easy: 9, medium: 2, hard: 0, mixed: 7 };
    })
    .await;
    numbers(&app, &cat, |row| {
        row.dailies = counts(0, 0, 1);
        row.solved = counts(2, 3, 4);
        row.rush_best = RushBests { easy: 0, medium: 4, hard: 0, mixed: 2 };
    })
    .await;
    numbers(&app, &none, |_| {}).await;
    let expected: [(&str, &[&str]); 12] = [
        ("board=daily", &["Bob#2 1 7", "Ann#1 2 6", "Cat#3 3 1"]),
        ("board=daily&tab=easy", &["Ann#1 1 5", "Bob#2 2 1"]),
        ("board=daily&tab=medium", &["Bob#2 1 2", "Ann#1 2 1"]),
        ("board=daily&tab=hard", &["Bob#2 1 4", "Cat#3 2 1"]),
        // All of Rush is Mixed, and a tie shares its place.
        ("board=rush&tab=all", &["Ann#1 1 7", "Bob#2 1 7", "Cat#3 3 2"]),
        ("board=rush&tab=easy", &["Bob#2 1 9", "Ann#1 2 3"]),
        ("board=rush&tab=medium", &["Cat#3 1 4", "Bob#2 2 2"]),
        ("board=rush&tab=hard", &["Ann#1 1 1"]),
        ("board=solved", &["Bob#2 1 30", "Ann#1 2 10", "Cat#3 3 9"]),
        ("board=solved&tab=easy", &["Bob#2 1 30", "Cat#3 2 2", "Ann#1 3 1"]),
        ("board=solved&tab=medium", &["Ann#1 1 9", "Cat#3 2 3"]),
        ("board=solved&tab=hard", &["Cat#3 1 4"]),
    ];
    for (query, rows) in expected {
        let body = board(&app, None, query).await;
        assert_eq!(lines(&body), rows, "{query}");
        assert_eq!((&body["nextAfter"], &body["you"]), (&Value::Null, &Value::Null), "{query}: a guest");
    }
    let body = board(&app, None, "board=solved&tab=hard").await;
    assert_eq!((&body["board"], &body["tab"]), (&json!("solved"), &json!("hard")));
    assert_eq!(body["rows"][0]["profileId"], json!(cat.id));
}

#[tokio::test]
async fn r8362000_a_rating_is_listed_from_its_minimum_of_rated_games() {
    let app = empty_test_app().await;
    let old = account(&app, 1, "Old").await;
    let new = account(&app, 2, "New").await;
    numbers(&app, &old, |row| {
        row.puzzle.rating = 1200.4;
        row.puzzle_rated = PUZZLE_BOARD_MIN_RATED;
        row.battle.rating = 900.0;
        row.battle_games = RUSH_BOARD_MIN_BATTLES;
    })
    .await;
    numbers(&app, &new, |row| {
        row.puzzle.rating = 1900.0;
        row.puzzle_rated = PUZZLE_BOARD_MIN_RATED - 1;
        row.battle.rating = 1500.0;
        row.battle_games = RUSH_BOARD_MIN_BATTLES - 3;
    })
    .await;
    let rating = board(&app, Some(&new), "board=rating").await;
    assert_eq!(lines(&rating), ["Old#1 1 1200"]);
    assert_eq!(rating["you"], json!({ "username": "New#2", "rank": null, "value": 1900, "needed": 1 }));
    let battle = board(&app, Some(&new), "board=battle").await;
    assert_eq!(lines(&battle), ["Old#1 1 900"]);
    assert_eq!(battle["you"], json!({ "username": "New#2", "rank": null, "value": 1500, "needed": 3 }));
    let own = board(&app, Some(&old), "board=battle").await;
    assert_eq!(own["you"], json!({ "username": "Old#1", "rank": 1, "value": 900, "needed": 0 }));
}

#[tokio::test]
async fn r8362000_the_caller_is_placed_whatever_page_is_read() {
    let app = empty_test_app().await;
    let first = account(&app, 1, "First").await;
    let second = account(&app, 2, "Second").await;
    let idle = account(&app, 3, "Idle").await;
    numbers(&app, &first, |row| row.solved = counts(9, 0, 0)).await;
    numbers(&app, &second, |row| row.solved = counts(4, 0, 0)).await;
    let body = board(&app, Some(&second), "board=solved").await;
    assert_eq!(body["you"], json!({ "username": "Second#2", "rank": 2, "value": 4, "needed": 0 }));
    let yours: Vec<&Value> = body["rows"].as_array().expect("rows").iter().map(|row| &row["you"]).collect();
    assert_eq!(yours, [&json!(false), &json!(true)]);
    // Past the end of the board, and for a player with nothing on it.
    let past = board(&app, Some(&second), &format!("board=solved&after=1_{}", uuid(9))).await;
    assert_eq!((lines(&past), &past["you"]["rank"]), (Vec::new(), &json!(2)));
    let body = board(&app, Some(&idle), "board=solved").await;
    assert_eq!(body["you"], json!({ "username": "Idle#3", "rank": null, "value": 0, "needed": 0 }));
    assert!(q!(app, puzzle_profiles_get(&idle.id)).is_none(), "reading stores nothing");
}

#[tokio::test]
async fn r8362000_dev_and_banned_accounts_are_never_listed() {
    let app = test_app_with(TestAppOptions {
        skip_fixtures: true,
        env: vec![("DEV_PROFILE_IDS".to_string(), uuid(1))],
        ..TestAppOptions::default()
    })
    .await;
    let dev = account(&app, 1, "Dev").await;
    let banned = account(&app, 2, "Banned").await;
    let player = account(&app, 3, "Player").await;
    for (who, solved) in [(&dev, 90), (&banned, 80), (&player, 7)] {
        numbers(&app, who, |row| row.solved = counts(solved, 0, 0)).await;
    }
    q!(app, profiles_set_status(&banned.id, ProfileStatus::Banned));
    let body = board(&app, Some(&player), "board=solved").await;
    assert_eq!(lines(&body), ["Player#3 1 7"]);
    assert_eq!(body["you"]["rank"], json!(1), "nobody unlisted is counted ahead");
    let own = board(&app, Some(&dev), "board=solved").await;
    assert_eq!((&own["you"]["rank"], &own["you"]["value"]), (&Value::Null, &json!(90)));
}

#[tokio::test]
async fn r8362001_pages_follow_on_across_a_tie() {
    let app = empty_test_app().await;
    let ahead = 3;
    let tied = PUZZLE_BOARD_PAGE + 5;
    let mut n = 0;
    for value in std::iter::repeat_n(20, ahead).chain(std::iter::repeat_n(8, tied)).chain([2]) {
        n += 1;
        let who = account(&app, n, "P").await;
        numbers(&app, &who, |row| row.dailies = counts(value, 0, 0)).await;
    }
    let first = board(&app, None, "board=daily").await;
    let edge = first["nextAfter"].as_str().expect("a full page has a next").to_string();
    let second = board(&app, None, &format!("board=daily&after={edge}")).await;
    assert_eq!(first["rows"].as_array().map(Vec::len), Some(PUZZLE_BOARD_PAGE));
    assert_eq!(second["nextAfter"], Value::Null, "a short page is the last");
    let all: Vec<String> = lines(&first).into_iter().chain(lines(&second)).collect();
    let expected: Vec<String> = (1..=n as usize)
        .map(|at| match at {
            at if at <= ahead => format!("P#{at} 1 20"),
            at if at <= ahead + tied => format!("P#{at} {} 8", ahead + 1),
            at => format!("P#{at} {at} 2"),
        })
        .collect();
    assert_eq!(all, expected, "nobody twice, nobody skipped, one place for the tie");
}

#[tokio::test]
async fn r8362001_a_board_tab_or_cursor_that_does_not_exist_is_refused() {
    let app = empty_test_app().await;
    for query in
        ["", "board=streak", "board=daily&tab=mixed", "board=rating&tab=easy", "board=battle&tab=hard"]
    {
        refused(&app, query).await;
    }
    for after in ["7", "x", "1.5_00000000-0000-4000-8000-000000000001", "7_nobody"] {
        let body = refused(&app, &format!("board=daily&after={after}")).await;
        assert!(body.to_string().contains("nextAfter"), "{body}");
    }
}

#[tokio::test]
async fn r8362002_a_page_is_kept_for_its_minute_and_the_own_place_is_not() {
    tokio::time::pause();
    let app = empty_test_app().await;
    let who = account(&app, 1, "Solver").await;
    numbers(&app, &who, |row| row.solved = counts(1, 0, 0)).await;
    assert_eq!(lines(&board(&app, Some(&who), "board=solved").await), ["Solver#1 1 1"]);
    numbers(&app, &who, |row| row.solved = counts(2, 0, 0)).await;
    let ttl = PUZZLE_BOARD_CACHE_TTL_SECONDS * MS_PER_SECOND;
    advance(ttl - 1).await;
    let kept = board(&app, Some(&who), "board=solved").await;
    assert_eq!((lines(&kept), &kept["you"]["value"]), (vec!["Solver#1 1 1".to_string()], &json!(2)));
    assert_eq!(
        lines(&board(&app, None, "board=solved&tab=easy").await),
        ["Solver#1 1 2"],
        "each tab its own"
    );
    advance(1).await;
    assert_eq!(lines(&board(&app, None, "board=solved").await), ["Solver#1 1 2"]);
}

#[tokio::test]
async fn r8362002_no_run_of_cursors_grows_the_kept_pages() {
    let app = empty_test_app().await;
    for n in 0..PUZZLE_BOARD_CACHE_PAGES + 10 {
        board(&app, None, &format!("board=daily&after={n}_{}", uuid(1))).await;
    }
    assert_eq!(app.puzzles.boards.held(), PUZZLE_BOARD_CACHE_PAGES);
    assert!(fake_lock(&app).await.tables.puzzles.profiles.is_empty());
}
