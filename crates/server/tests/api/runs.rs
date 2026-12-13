//! R6027000: finished runs counted per day (`src/runs.rs`, migration 0108; issue #6027).

use jackioh_server::config::RUN_FINISHES_PER_HOUR;
use jackioh_server::runs::RunDailyCount;
use serde_json::{Value, json};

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
