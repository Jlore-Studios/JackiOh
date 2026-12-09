//! Friends' dungeon runs (SPEC §15.14, R6063300–R6063303): the upload of a run and of its fights' replay
//! inputs, what is kept, the friends' list, one run's read, the size caps and the owner's setting.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    MS_PER_DAY, RUN_SHARE_FIGHT_BYTES_MAX, RUN_SHARE_FIGHTS_MAX, RUN_SHARE_FILE_BYTES_MAX, RUN_SHARE_KEPT,
    RUN_SHARE_RETENTION_DAYS,
};
use jackioh_server::runs::{RUN_SHARING_GROUP, RUN_SHARING_KEY};

use crate::support::common::api;
use crate::support::deps::empty_test_app;
use crate::support::store::{Account, account, befriend};

/// A run file's shape: the setup, the starting unlocks and `actions` actions of its log.
fn file(seed: &str, actions: usize) -> Value {
    json!({
        "setup": { "seed": seed, "starter": [], "artifacts": [], "curses": [] },
        "unlocks": { "level": 1, "cards": [], "artifacts": [], "owned": null },
        "log": (0..actions).map(|col| json!({ "type": "go", "col": col % 3 })).collect::<Vec<Value>>(),
    })
}

fn summary(row: u32) -> Value {
    json!({
        "rowReached": row, "hp": 40, "maxHp": 50, "score": 120 * row, "cursePoints": 0,
        "phase": "map", "enemy": null,
    })
}

fn run_body(seed: &str, finished: bool, row: u32) -> Value {
    json!({
        "seed": seed, "daily": false, "catalog": "v1.0.0", "startedAt": 1_000,
        "finished": finished, "summary": summary(row), "file": file(seed, 4),
    })
}

struct World {
    app: Arc<App>,
    owner: Account,
    friend: Account,
    stranger: Account,
}

async fn world() -> World {
    let app = empty_test_app().await;
    let owner = account(&app, 1, "Ada").await;
    let friend = account(&app, 2, "Bea").await;
    let stranger = account(&app, 3, "Cy").await;
    befriend(&app, &owner, &friend).await;
    World { app, owner, friend, stranger }
}

/// R6063300 orders runs by `updated_at` in milliseconds, so uploads this far apart never tie.
const UPLOAD_GAP: std::time::Duration = std::time::Duration::from_millis(2);

impl World {
    async fn put(&self, run_id: &str, body: Value) -> (u16, Value) {
        tokio::time::sleep(UPLOAD_GAP).await;
        api(&self.app, "PUT", &format!("/api/runs/{run_id}"), &self.owner.token, body).await
    }

    async fn put_fight(&self, run_id: &str, fight: i64, replay: Value) -> (u16, Value) {
        api(
            &self.app,
            "PUT",
            &format!("/api/runs/{run_id}/fights/{fight}"),
            &self.owner.token,
            json!({ "replay": replay }),
        )
        .await
    }

    async fn list(&self, reader: &Account) -> Vec<Value> {
        let (status, body) = api(&self.app, "GET", "/api/runs/friends", &reader.token, Value::Null).await;
        assert_eq!(status, 200, "{body}");
        body["runs"].as_array().cloned().expect("a list of runs")
    }

    async fn read(&self, reader: &Account, run_id: &str) -> (u16, Value) {
        let path = format!("/api/runs/{}/{run_id}", self.owner.id);
        api(&self.app, "GET", &path, &reader.token, Value::Null).await
    }

    async fn set_sharing(&self, on: bool) {
        let body =
            json!({ "groups": { RUN_SHARING_GROUP: { "at": now_ms(), "values": { RUN_SHARING_KEY: on } } } });
        let (status, answer) = api(&self.app, "PUT", "/api/settings", &self.owner.token, body).await;
        assert_eq!(status, 200, "{answer}");
    }
}

fn ids(runs: &[Value]) -> Vec<String> {
    runs.iter().map(|run| run["runId"].as_str().expect("a run id").to_string()).collect()
}

#[tokio::test]
async fn r6063300_an_upload_keeps_the_run_in_progress_and_the_newest_finished_runs() {
    let w = world().await;
    let finished = usize::try_from(RUN_SHARE_KEPT).expect("a small count") + 2;
    for n in 0..finished {
        let (status, body) = w.put(&format!("done-{n:02}"), run_body("ABCDEF", true, 3)).await;
        assert_eq!(status, 204, "{body}");
    }
    // Two runs in progress: only the newer is kept, as the one a player plays now.
    assert_eq!(w.put("older", run_body("GHIJKL", false, 1)).await.0, 204);
    assert_eq!(w.put("current", run_body("MNOPQR", false, 2)).await.0, 204);

    let listed = ids(&w.list(&w.friend).await);
    let mut expected = vec!["current".to_string()];
    expected.extend((2..finished).rev().map(|n| format!("done-{n:02}")));
    assert_eq!(listed, expected, "newest upload first, the oldest finished and the older current gone");

    // A run written again moves to the front and keeps its fights.
    assert_eq!(w.put_fight("done-05", 0, json!({ "log": [] })).await.0, 204);
    assert_eq!(w.put("done-05", run_body("ABCDEF", true, 4)).await.0, 204);
    let runs = w.list(&w.friend).await;
    assert_eq!(runs[0]["runId"], "done-05");
    assert_eq!(runs[0]["fights"], 1);
    assert_eq!(runs[0]["summary"]["rowReached"], 4);
    assert_eq!(runs[0]["owner"]["profileId"], w.owner.id.as_str());
}

#[tokio::test]
async fn r6063300_the_retention_purge_takes_a_run_past_its_days_with_its_fights() {
    let w = world().await;
    assert_eq!(w.put("kept", run_body("ABCDEF", false, 1)).await.0, 204);
    assert_eq!(w.put_fight("kept", 0, json!({ "log": [] })).await.0, 204);
    let now = now_ms();
    assert_eq!(
        jackioh_server::runs::purge(&w.app, now - RUN_SHARE_RETENTION_DAYS * MS_PER_DAY)
            .await
            .expect("the purge"),
        0,
        "a run written now is within its days"
    );
    assert_eq!(jackioh_server::runs::purge(&w.app, now + MS_PER_DAY).await.expect("the purge"), 1);
    assert!(w.list(&w.friend).await.is_empty());
    assert_eq!(w.read(&w.friend, "kept").await.0, 404);
}

#[tokio::test]
async fn r6063301_a_run_or_a_fight_past_its_cap_or_out_of_shape_is_refused_and_writes_nothing() {
    let w = world().await;
    let mut big = run_body("ABCDEF", false, 1);
    big["file"] = file("ABCDEF", RUN_SHARE_FILE_BYTES_MAX / 20);
    let (status, body) = w.put("big", big).await;
    assert_eq!(status, 400, "{body}");
    assert!(body["error"]["message"].as_str().is_some_and(|message| message.contains("bytes")));

    let mut shapeless = run_body("ABCDEF", false, 1);
    shapeless["file"] = json!({ "log": [] });
    assert_eq!(w.put("shapeless", shapeless).await.0, 400);
    let mut no_summary = run_body("ABCDEF", false, 1);
    no_summary["summary"] = json!({ "rowReached": 1 });
    assert_eq!(w.put("no-summary", no_summary).await.0, 400);
    assert_eq!(w.put("Not_An_Id", run_body("ABCDEF", false, 1)).await.0, 400);
    assert!(w.list(&w.friend).await.is_empty());

    assert_eq!(w.put("run", run_body("ABCDEF", false, 1)).await.0, 204);
    let padding = "x".repeat(RUN_SHARE_FIGHT_BYTES_MAX);
    assert_eq!(w.put_fight("run", 0, json!({ "log": [padding] })).await.0, 400);
    assert_eq!(w.put_fight("run", RUN_SHARE_FIGHTS_MAX, json!({ "log": [] })).await.0, 400);
    assert_eq!(w.put_fight("run", 0, json!("a replay")).await.0, 400);
    assert_eq!(w.put_fight("elsewhere", 0, json!({ "log": [] })).await.0, 404, "no such run");
    assert_eq!(w.put_fight("run", RUN_SHARE_FIGHTS_MAX - 1, json!({ "log": [] })).await.0, 204);
    assert_eq!(w.list(&w.friend).await[0]["fights"], 1);
}

#[tokio::test]
async fn r6063302_a_friend_reads_a_run_and_its_fights_and_anyone_else_gets_an_unknown_run() {
    let w = world().await;
    assert_eq!(w.put("run-1", run_body("ABCDEF", false, 2)).await.0, 204);
    assert_eq!(w.put_fight("run-1", 1, json!({ "log": ["second"] })).await.0, 204);
    assert_eq!(w.put_fight("run-1", 0, json!({ "log": ["first"] })).await.0, 204);
    assert_eq!(w.put_fight("run-1", 0, json!({ "log": ["first, again"] })).await.0, 204);

    let (status, run) = w.read(&w.friend, "run-1").await;
    assert_eq!(status, 200, "{run}");
    assert_eq!(run["runId"], "run-1");
    assert_eq!(run["seed"], "ABCDEF");
    assert_eq!(run["catalog"], "v1.0.0");
    assert_eq!(run["file"], file("ABCDEF", 4));
    assert_eq!(run["owner"]["username"], json!(w.owner.name));
    assert_eq!(
        run["fightReplays"],
        json!([{ "fight": 0, "replay": { "log": ["first, again"] } }, { "fight": 1, "replay": { "log": ["second"] } }])
    );
    // The owner reads its own.
    assert_eq!(
        api(&w.app, "GET", &format!("/api/runs/{}/run-1", w.owner.id), &w.owner.token, Value::Null).await.0,
        200
    );

    // Not a friend: the unknown run's answer, and nothing listed.
    assert_eq!(w.read(&w.stranger, "run-1").await.0, 404);
    assert_eq!(w.read(&w.friend, "run-2").await.0, 404);
    assert!(w.list(&w.stranger).await.is_empty());
    assert!(w.list(&w.owner).await.is_empty(), "the owner's own runs are not a friend's");

    // A block ends it at once, either way.
    let (status, body) =
        api(&w.app, "POST", "/api/blocks", &w.friend.token, json!({ "profileId": w.owner.id })).await;
    assert!(status == 200 || status == 204, "{body}");
    assert_eq!(w.read(&w.friend, "run-1").await.0, 404);
    assert!(w.list(&w.friend).await.is_empty());
}

#[tokio::test]
async fn r6063303_turning_sharing_off_deletes_the_runs_and_refuses_uploads_until_it_is_on_again() {
    let w = world().await;
    assert_eq!(w.put("run-1", run_body("ABCDEF", false, 2)).await.0, 204);
    assert_eq!(w.put_fight("run-1", 0, json!({ "log": [] })).await.0, 204);
    assert_eq!(w.list(&w.friend).await.len(), 1);

    w.set_sharing(false).await;
    assert!(w.list(&w.friend).await.is_empty(), "turning it off deletes what was kept");
    assert_eq!(w.read(&w.friend, "run-1").await.0, 404);
    let (status, body) = w.put("run-1", run_body("ABCDEF", false, 3)).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(w.put_fight("run-1", 0, json!({ "log": [] })).await.0, 409);
    assert!(w.list(&w.friend).await.is_empty(), "a refused upload writes nothing");

    w.set_sharing(true).await;
    assert_eq!(w.put("run-1", run_body("ABCDEF", false, 3)).await.0, 204);
    let runs = w.list(&w.friend).await;
    assert_eq!(ids(&runs), vec!["run-1".to_string()]);
    assert_eq!(runs[0]["fights"], 0, "the fights went with the run");
}
