//! R6027000: finished runs counted per day (`src/runs.rs`, migration 0108; issue #6027).

use jackioh_run::config::{ASSAULT_LEVELS, RUN_MAP_ROWS};
use jackioh_server::api::http::AuthLevel;
use jackioh_server::app;
use jackioh_server::config::RUN_FINISHES_PER_HOUR;
use jackioh_server::runs::{RunDailyCount, RunMode, read_finish};
use serde_json::{Map, Value, json};

use crate::support::deps::{call, test_app};

const TOKEN: &str = "e2e-token-p1";
const OTHER_TOKEN: &str = "e2e-token-p2";
const PATH: &str = "/api/runs/finished";

async fn rows(app: &jackioh_server::app::App) -> Vec<RunDailyCount> {
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    let rows = tx.runs_daily_list().await.expect("runs.daily.list");
    tx.commit().await.expect("commit");
    rows
}

#[tokio::test]
async fn r6027000_two_finishes_add_two_to_one_row_and_keep_no_account() {
    let app = test_app().await;
    let catalog = app.catalog.version.clone();
    let body = json!({ "mode": "dungeon", "floor": 9, "won": false, "catalog": catalog });
    for token in [TOKEN, OTHER_TOKEN] {
        let (status, _, _) = call(&app, "POST", PATH, Some(token), body.clone()).await;
        assert_eq!(status, 204);
    }
    let kept = rows(&app).await;
    assert_eq!(kept.len(), 1, "{kept:?}");
    let row = &kept[0];
    assert_eq!((row.mode.as_str(), row.floor, row.won, row.count), ("dungeon", 9, false, 2));
    assert_eq!(row.catalog, catalog);
    // Another outcome is another row.
    let won = json!({ "mode": "assault", "floor": 20, "won": true, "catalog": catalog });
    let (status, _, _) = call(&app, "POST", PATH, Some(TOKEN), won).await;
    assert_eq!(status, 204);
    assert_eq!(rows(&app).await.len(), 2);
}

#[tokio::test]
async fn r6027000_a_signed_out_bad_or_stale_finish_counts_nothing() {
    let app = test_app().await;
    let catalog = app.catalog.version.clone();
    let ok = json!({ "mode": "dungeon", "floor": 1, "won": true, "catalog": catalog });
    let (status, _, _) = call(&app, "POST", PATH, None, ok).await;
    assert_eq!(status, 401);
    let bad = json!({ "mode": "dungeon", "floor": 999, "won": true, "catalog": catalog });
    let (status, _, _) = call(&app, "POST", PATH, Some(TOKEN), bad).await;
    assert_eq!(status, 400);
    let stale = json!({ "mode": "dungeon", "floor": 1, "won": true, "catalog": "not-this-one" });
    let (status, _, body) = call(&app, "POST", PATH, Some(TOKEN), stale).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(body.pointer("/error/code").and_then(Value::as_str), Some("update_required"));
    assert!(rows(&app).await.is_empty());
}

#[tokio::test]
async fn r6910000_burst_past_the_hourly_allowance_is_slowed_and_counts_nothing_more() {
    let app = test_app().await;
    let catalog = app.catalog.version.clone();
    let body = json!({ "mode": "dungeon", "floor": 3, "won": false, "catalog": catalog });
    for _ in 0..RUN_FINISHES_PER_HOUR {
        let (status, _, _) = call(&app, "POST", PATH, Some(TOKEN), body.clone()).await;
        assert_eq!(status, 204);
    }
    for _ in 0..3 {
        let (status, _, text) = call(&app, "POST", PATH, Some(TOKEN), body.clone()).await;
        assert_eq!(status, 429, "{text}");
        assert_eq!(text.pointer("/error/code").and_then(Value::as_str), Some("rate_limited"));
        assert!(text.pointer("/error/details/retryAfterMs").is_some_and(Value::is_number), "{text}");
    }
    let kept = rows(&app).await;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].count, RUN_FINISHES_PER_HOUR as i64);
    // Another account's allowance is its own.
    let (status, _, _) = call(&app, "POST", PATH, Some(OTHER_TOKEN), body).await;
    assert_eq!(status, 204);
    assert_eq!(rows(&app).await[0].count, RUN_FINISHES_PER_HOUR as i64 + 1);
}

#[tokio::test]
async fn r6910000_honest_finishes_across_modes_still_add_rows() {
    let app = test_app().await;
    let catalog = app.catalog.version.clone();
    let finishes =
        [("dungeon", 4, false), ("dungeon", 12, true), ("assault", 7, false), ("assault", 20, true)];
    for (mode, floor, won) in finishes {
        let body = json!({ "mode": mode, "floor": floor, "won": won, "catalog": catalog });
        let (status, _, _) = call(&app, "POST", PATH, Some(TOKEN), body).await;
        assert_eq!(status, 204);
    }
    let kept = rows(&app).await;
    assert_eq!(kept.len(), finishes.len(), "{kept:?}");
    assert!(kept.iter().all(|row| row.count == 1));
}

// The web's reporter restates the server's route and body (`apps/web/src/net/runCounts.ts`), and it
// swallows every failure on purpose, so a drift would silently dry the counts up. Only single lines are
// read: the path constant, the mode alias and the one line that builds the body.
const CLIENT: &str = include_str!("../../../../apps/web/src/net/runCounts.ts");

fn client_line(marker: &str) -> &'static str {
    CLIENT
        .lines()
        .find(|line| line.trim_start().starts_with(marker))
        .unwrap_or_else(|| panic!("runCounts.ts no longer has a line starting `{marker}`"))
}

fn client_path() -> &'static str {
    let line = client_line("export const RUN_FINISHED_PATH =");
    line.split('"').nth(1).unwrap_or_else(|| panic!("no string literal on `{line}`"))
}

fn client_modes() -> Vec<&'static str> {
    client_line("export type RunCountMode =").split('"').skip(1).step_by(2).collect()
}

/// The body the client builds, keyed as its `const body = { … }` line keys it, with the server's values.
fn client_body(mode: RunMode, floor: i64, won: bool, catalog: &str) -> Value {
    let line = client_line("const body =");
    let inner = line
        .split_once('{')
        .and_then(|(_, rest)| rest.rsplit_once('}'))
        .map(|(inner, _)| inner)
        .unwrap_or_else(|| panic!("no object literal on `{line}`"));
    let mut body = Map::new();
    for field in inner.split(',') {
        let key = field.split(':').next().unwrap_or_default().trim();
        let value = match key {
            "mode" => json!(mode.name()),
            "floor" => json!(floor),
            "won" => json!(won),
            "catalog" => json!(catalog),
            other => panic!("the client's body names `{other}`, which this test has no value for"),
        };
        body.insert(key.to_string(), value);
    }
    Value::Object(body)
}

#[test]
fn r6027000_the_clients_path_is_a_served_post_route() {
    let path = client_path();
    assert_eq!(path, PATH, "the client's RUN_FINISHED_PATH drifted from the server's route");
    assert!(
        app::ROUTES.iter().any(|(method, route, auth, _)| *method == "POST"
            && *route == path
            && matches!(auth, AuthLevel::Active)),
        "the client's {path} is no served POST route open to a signed-in account"
    );
}

#[test]
fn r6027000_the_clients_modes_are_the_servers() {
    let mut web = client_modes();
    let mut server = vec![RunMode::Dungeon.name(), RunMode::Assault.name()];
    web.sort_unstable();
    server.sort_unstable();
    assert_eq!(web, server, "the web's RunCountMode drifted from the server's RunMode");
}

#[tokio::test]
async fn r6027000_a_body_shaped_like_the_clients_passes_the_servers_validation() {
    let app = test_app().await;
    let catalog = app.catalog.version.clone();
    let dungeon_top = i64::try_from(RUN_MAP_ROWS).expect("the map's rows fit an i64");
    let cases = [(RunMode::Dungeon, 0, dungeon_top), (RunMode::Assault, 1, i64::from(ASSAULT_LEVELS))];
    for (mode, low, high) in cases {
        for floor in [low, high] {
            let body = client_body(mode, floor, true, &catalog);
            assert!(read_finish(&body, &catalog).is_ok(), "{mode:?} floor {floor}: {body}");
            let (status, _, answer) = call(&app, "POST", client_path(), Some(TOKEN), body).await;
            assert_eq!(status, 204, "{mode:?} floor {floor}: {answer}");
        }
        for floor in [low - 1, high + 1] {
            let body = client_body(mode, floor, false, &catalog);
            assert!(read_finish(&body, &catalog).is_err(), "{mode:?} floor {floor} must be refused");
            // The other account, so the refusals do not spend the first one's hourly allowance.
            let (status, _, _) = call(&app, "POST", client_path(), Some(OTHER_TOKEN), body).await;
            assert_eq!(status, 400, "{mode:?} floor {floor}");
        }
    }
}
