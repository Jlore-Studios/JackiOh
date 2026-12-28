//! R6026000: the dashboard's figures by day (`src/admin/daily.rs`, migration 0111; issue #6026): the
//! pass that keeps today's and yesterday's rows, the read of the window, the rebuild and who may reach
//! either route, and R6081000's peaks (`src/admin/peaks.rs`; issue #6081). Over the in-memory store;
//! `tests/store/admin_daily.rs` holds the figures against both.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::admin::daily::{
    AdminDailyRow, backfill_pass, build_pass, day_of, parse_day, store_peaks,
};
use jackioh_server::admin::peaks::{Sample, sample};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    ADMIN_DAILY_BACKFILL_MAX, ADMIN_DAILY_DAYS_MAX, ADMIN_DAILY_OPEN_DAYS, ADMIN_PEAKS_SAMPLE_MINUTES,
    MS_PER_DAY, PRESENCE_TTL_MS,
};
use jackioh_shared::economy::rewards::utc_day_bounds;

use crate::support::common::api;
use crate::support::deps::{TestAppOptions, add_user, test_app_with};
use crate::support::store::{fake_lock, from, q, record_calls};

const DEV: &str = "d0000000-0000-4000-8000-000006026000";
const OTHER: &str = "d0000000-0000-4000-8000-000006026001";
const HOUR_MS: i64 = MS_PER_DAY / 24;
const READ: &str = "/api/admin/stats/daily";
const REBUILD: &str = "/api/admin/stats/daily/rebuild";

fn admin_options() -> TestAppOptions {
    TestAppOptions {
        skip_fixtures: true,
        env: vec![
            ("DEV_PROFILE_IDS".to_string(), DEV.to_string()),
            ("DEV_STRICT".to_string(), "off".to_string()),
        ],
        ..TestAppOptions::default()
    }
}

/// A lax server (no two-step code) with the dev's and the other account's tokens.
async fn admin_app() -> (Arc<App>, String, String) {
    let app = test_app_with(admin_options()).await;
    let mut tokens = Vec::new();
    for (n, id) in [(1, DEV), (2, OTHER)] {
        let user_id = format!("user-{n}");
        fake_lock(&app).await.seed_profile(json!({
            "id": id,
            "userId": user_id,
            "status": "active",
            "username": format!("Daily{n}"),
            "usernamePrompted": true,
        }));
        tokens.push(add_user(&app, &user_id, &format!("{user_id}@example.test"), true));
    }
    let other = tokens.pop().expect("the other's token");
    let dev = tokens.pop().expect("the dev's token");
    (app, dev, other)
}

/// A game between the dev and the other account that ended at `ended_at`, an hour long.
async fn finish_game(app: &App, id: &str, ended_at: i64) {
    let mut data = fake_lock(app).await;
    data.tables.matches.push(from(json!({
        "id": id,
        "seed": "seed-1",
        "players": [DEV, OTHER],
        "decks": [[], []],
        "catalogVersion": "v1",
        "status": "finished",
        "createdAt": ended_at - HOUR_MS,
        "finishedAt": ended_at,
        "clocks": { "turnDeadline": null, "promptDeadline": null,
                    "graceDeadline": { "p1": null, "p2": null }, "ceilingAt": ended_at },
    })));
    data.tables.results.push(from(json!({
        "matchId": id,
        "players": [DEV, OTHER],
        "winnerProfileId": DEV,
        "reason": "concede",
        "turns": 9,
        "endedAt": ended_at,
        "ratingBefore": [1000, 1000],
        "ratingAfter": [1000, 1000],
    })));
}

async fn stored(app: &App, day: &str) -> Option<AdminDailyRow> {
    q!(app, admin_daily_get(day))
}

async fn put(app: &App, day: &str, figures: Value, at: i64) {
    q!(app, admin_daily_put(day, &figures, at));
}

async fn pass(app: &App, now: i64) -> Vec<String> {
    build_pass(app, now).await.expect("a pass")
}

fn total(row: &AdminDailyRow) -> Value {
    row.figures["games"]["total"].clone()
}

async fn expect(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value, status: u16) -> Value {
    let (got, answer) = api(app, method, path, token, body).await;
    assert_eq!(got, status, "{method} {path}: {answer}");
    answer
}

#[tokio::test]
async fn r6026000_a_boot_the_next_day_finishes_yesterday_and_a_later_pass_leaves_it_final() {
    let (app, _, _) = admin_app().await;
    let day = parse_day("2026-12-01").expect("a day");
    let name = day_of(day);
    finish_game(&app, "game-early", day + 10 * HOUR_MS).await;

    assert_eq!(pass(&app, day + 12 * HOUR_MS).await, vec![name.clone(), day_of(day - MS_PER_DAY)]);
    assert_eq!(stored(&app, &name).await.map(|row| total(&row)), Some(json!(1)));

    // A game after that pass, and the server asleep until the next day's wake.
    finish_game(&app, "game-late", day + 20 * HOUR_MS).await;
    let wake = day + MS_PER_DAY + HOUR_MS / 2;
    assert_eq!(pass(&app, wake).await, vec![day_of(day + MS_PER_DAY), name.clone()]);
    let finished = stored(&app, &name).await.expect("the day's row");
    assert_eq!(total(&finished), json!(2), "{}", finished.figures);
    assert_eq!(finished.built_at, wake);
    assert!(stored(&app, &day_of(day + MS_PER_DAY)).await.is_some());

    // Two days on, the day is no pass's: a game planted in it changes nothing.
    finish_game(&app, "game-planted", day + 21 * HOUR_MS).await;
    let built = pass(&app, day + 2 * MS_PER_DAY + HOUR_MS).await;
    assert!(!built.contains(&name), "{built:?}");
    assert_eq!(stored(&app, &name).await, Some(finished));
}

/// Every day of the range older than the open window, built with an old stamp, but for those `gaps` back.
async fn built_but(app: &App, today: i64, gaps: &[i64]) {
    for back in ADMIN_DAILY_OPEN_DAYS..ADMIN_DAILY_DAYS_MAX {
        if !gaps.contains(&back) {
            put(app, &day_of(today - back * MS_PER_DAY), json!({ "games": { "total": 0 } }), 1).await;
        }
    }
}

#[tokio::test]
async fn r6026000_a_boot_builds_a_missed_day_and_with_no_gap_only_the_open_window() {
    let (app, _, _) = admin_app().await;
    let today = parse_day("2026-12-20").expect("a day");
    let now = today + 12 * HOUR_MS;
    finish_game(&app, "game-gap", today - 5 * MS_PER_DAY + 3 * HOUR_MS).await;
    built_but(&app, today, &[5]).await;

    let window = pass(&app, now).await;
    assert_eq!(window, vec![day_of(today), day_of(today - MS_PER_DAY)]);
    let built = backfill_pass(&app, now).await.expect("a backfill");
    assert_eq!(built, vec![day_of(today - 5 * MS_PER_DAY)]);
    let row = stored(&app, &built[0]).await.expect("the gap's row");
    assert_eq!(total(&row), json!(1), "{}", row.figures);
    assert_eq!(row.built_at, now);

    // Nothing is missing now: the next boot builds the window and nothing else.
    assert_eq!(pass(&app, now).await.len(), ADMIN_DAILY_OPEN_DAYS as usize);
    assert_eq!(backfill_pass(&app, now).await.expect("a backfill"), Vec::<String>::new());
}

#[tokio::test]
async fn r6026000_a_backfill_leaves_built_days_alone_and_builds_a_day_holding_only_peaks() {
    let (app, _, _) = admin_app().await;
    let today = parse_day("2026-12-20").expect("a day");
    let now = today + 12 * HOUR_MS;
    built_but(&app, today, &[4, 9]).await;
    let kept = day_of(today - 6 * MS_PER_DAY);
    put(&app, &kept, json!({ "games": { "total": 3 }, "peaks": { "minutes": 5 } }), 7).await;
    let peaks_only = day_of(today - 9 * MS_PER_DAY);
    put(&app, &peaks_only, json!({ "peaks": { "minutes": 8 } }), 9).await;
    let before =
        q!(app, admin_daily_range(&day_of(today - ADMIN_DAILY_DAYS_MAX * MS_PER_DAY), &day_of(today)));

    let built = backfill_pass(&app, now).await.expect("a backfill");
    assert_eq!(built, vec![day_of(today - 4 * MS_PER_DAY), peaks_only.clone()]);

    let after =
        q!(app, admin_daily_range(&day_of(today - ADMIN_DAILY_DAYS_MAX * MS_PER_DAY), &day_of(today)));
    for row in &before {
        if row.day != peaks_only {
            assert_eq!(after.iter().find(|r| r.day == row.day), Some(row), "{} changed", row.day);
        }
    }
    let healed = stored(&app, &peaks_only).await.expect("the day's row");
    assert!(healed.figures.get("games").is_some(), "{}", healed.figures);
    assert_eq!(healed.figures["peaks"], json!({ "minutes": 8 }));
    assert!(
        stored(&app, &day_of(today - 4 * MS_PER_DAY)).await.expect("the gap").figures.get("peaks").is_none()
    );
}

#[tokio::test]
async fn r6026000_a_backfill_builds_at_most_the_cap_a_boot_newest_first() {
    let (app, _, _) = admin_app().await;
    let today = parse_day("2026-12-20").expect("a day");
    let now = today + 12 * HOUR_MS;
    let cap = i64::try_from(ADMIN_DAILY_BACKFILL_MAX).expect("a small cap");
    assert!(ADMIN_DAILY_DAYS_MAX - ADMIN_DAILY_OPEN_DAYS > 2 * cap, "two boots stay inside the range");

    let first = backfill_pass(&app, now).await.expect("a backfill");
    let newest: Vec<String> = (ADMIN_DAILY_OPEN_DAYS..ADMIN_DAILY_OPEN_DAYS + cap)
        .map(|back| day_of(today - back * MS_PER_DAY))
        .collect();
    assert_eq!(first, newest);
    let second = backfill_pass(&app, now).await.expect("a backfill");
    let next: Vec<String> = (ADMIN_DAILY_OPEN_DAYS + cap..ADMIN_DAILY_OPEN_DAYS + 2 * cap)
        .map(|back| day_of(today - back * MS_PER_DAY))
        .collect();
    assert_eq!(second, next);
    assert!(stored(&app, &day_of(today - ADMIN_DAILY_DAYS_MAX * MS_PER_DAY)).await.is_none());
}

#[tokio::test]
async fn r6026000_the_daily_read_answers_the_window_oldest_first_and_refuses_bad_days() {
    let (app, dev, _) = admin_app().await;
    let now = now_ms();
    let today = utc_day_bounds(now).0;
    let back = |days: i64| day_of(today - days * MS_PER_DAY);
    for days in [0, 1, 2, 6, 7, ADMIN_DAILY_DAYS_MAX] {
        put(&app, &back(days), json!({ "games": { "total": days } }), now).await;
    }

    let week = expect(&app, "GET", &format!("{READ}?days=7"), &dev, Value::Null, 200).await;
    let rows = week["rows"].as_array().expect("rows");
    let days: Vec<&str> = rows.iter().filter_map(|row| row["day"].as_str()).collect();
    assert_eq!(days, [back(6), back(2), back(1), back(0)]);
    let finals: Vec<bool> = rows.iter().filter_map(|row| row["final"].as_bool()).collect();
    assert_eq!(finals, [true, true, false, false]);
    assert_eq!(rows[0]["figures"], json!({ "games": { "total": 6 } }));
    assert_eq!(rows[0]["builtAt"], json!(now));

    let all = expect(&app, "GET", READ, &dev, Value::Null, 200).await;
    assert_eq!(all["rows"].as_array().map(Vec::len), Some(5), "{all}");
    assert_eq!(all["rows"][0]["day"], json!(back(7)));

    for days in ["0", "91", "-1", "7.5", "x", ""] {
        let answer = expect(&app, "GET", &format!("{READ}?days={days}"), &dev, Value::Null, 400).await;
        assert_eq!(answer["error"]["code"], "bad_request", "{days}: {answer}");
    }
    assert!(fake_lock(&app).await.tables.admin.actions.is_empty(), "a read writes no audit row");
}

#[tokio::test]
async fn r6026000_a_rebuild_writes_its_audit_row_and_refuses_a_day_outside_the_window() {
    let (app, dev, _) = admin_app().await;
    let today = utc_day_bounds(now_ms()).0;
    let day = today - 3 * MS_PER_DAY;
    finish_game(&app, "game-old", day + HOUR_MS).await;

    let built = expect(&app, "POST", REBUILD, &dev, json!({ "day": day_of(day) }), 200).await;
    assert_eq!(built["row"]["day"], json!(day_of(day)));
    assert_eq!(built["row"]["figures"]["games"]["total"], json!(1));
    assert_eq!(built["row"]["final"], json!(true));

    // The rebuild keeps a group it does not build.
    put(&app, &day_of(day), json!({ "peaks": { "online": 4 } }), today).await;
    let again = expect(&app, "POST", REBUILD, &dev, json!({ "day": day_of(day) }), 200).await;
    assert_eq!(again["row"]["figures"]["peaks"], json!({ "online": 4 }));

    let actions = fake_lock(&app).await.tables.admin.actions.clone();
    assert_eq!(actions.len(), 2);
    for action in &actions {
        assert_eq!(action.route, "POST /api/admin/stats/daily/rebuild");
        assert_eq!(action.profile_id.as_deref(), Some(DEV));
        assert_eq!(action.request, json!({ "day": day_of(day) }));
    }
    assert_eq!(actions[0].before, Value::Null, "a day never built had nothing before");
    assert_eq!(actions[0].after, built["row"]["figures"]);
    assert_eq!(actions[1].before["peaks"], json!({ "online": 4 }));
    assert_eq!(actions[1].after, again["row"]["figures"]);

    for body in [
        json!({ "day": day_of(today + MS_PER_DAY) }),
        json!({ "day": day_of(today - ADMIN_DAILY_DAYS_MAX * MS_PER_DAY) }),
        json!({ "day": "2026/12/01" }),
        json!({ "day": 20261201 }),
        json!({}),
    ] {
        let answer = expect(&app, "POST", REBUILD, &dev, body.clone(), 400).await;
        assert_eq!(answer["error"]["code"], "bad_request", "{body}: {answer}");
    }
    let oldest = json!({ "day": day_of(today - (ADMIN_DAILY_DAYS_MAX - 1) * MS_PER_DAY) });
    expect(&app, "POST", REBUILD, &dev, oldest, 200).await;
    assert_eq!(fake_lock(&app).await.tables.admin.actions.len(), 3, "a refusal writes no audit row");
}

#[tokio::test]
async fn r6026000_a_non_dev_gets_403_from_both_stats_routes() {
    let (app, _, other) = admin_app().await;
    let today = day_of(now_ms());
    for (method, path) in [("GET", format!("{READ}?days=7")), ("POST", REBUILD.to_string())] {
        let answer = expect(&app, method, &path, &other, json!({ "day": today }), 403).await;
        assert_eq!(answer["error"]["code"], "forbidden", "{method} {path}: {answer}");
    }
    assert_eq!(fake_lock(&app).await.tables.admin, Default::default(), "a refusal writes nothing");
}

#[tokio::test]
async fn r9833000_the_summary_counts_the_game_just_played() {
    let (app, _, _) = admin_app().await;
    let now = now_ms();
    let today = utc_day_bounds(now).0;
    let older = today - 5 * MS_PER_DAY;
    put(&app, &day_of(older), json!({ "games": { "total": 3 } }), older).await;
    put(&app, &day_of(today - ADMIN_DAILY_DAYS_MAX * MS_PER_DAY), json!({ "games": {} }), older).await;
    finish_game(&app, "game-now", now).await;

    let summary = expect(&app, "GET", "/dashboard-summary", "", Value::Null, 200).await;

    let rows = summary["rows"].as_array().expect("rows");
    let days: Vec<&str> = rows.iter().filter_map(|row| row["day"].as_str()).collect();
    assert_eq!(days, [day_of(older), day_of(today - MS_PER_DAY), day_of(today)], "the window, oldest first");
    assert_eq!(rows[2]["figures"]["games"]["total"], json!(1), "built as it is asked");
    assert_eq!(summary["accounts"]["people"], json!(2));
    assert!(summary["asOf"].as_i64().is_some_and(|at| at >= now));
}

/// `path`'s answer to a dev account's `POST`.
async fn mark(app: &Arc<App>, token: &str, body: Value) -> (u16, Value) {
    api(app, "POST", "/api/dev/synthetic", token, body).await
}

#[tokio::test]
async fn r9898000_the_summary_lists_the_newest_accounts_by_username_alone() {
    let (app, dev, _) = admin_app().await;
    let now = now_ms();
    q!(app, presence_touch(OTHER, now));
    finish_game(&app, "game-now", now).await;
    let (status, answer) = mark(&app, &dev, json!({ "username": "Daily2", "synthetic": true })).await;
    assert_eq!((status, answer), (200, json!({ "username": "Daily2", "synthetic": true })));

    let summary = expect(&app, "GET", "/dashboard-summary", "", Value::Null, 200).await;

    let people = summary["people"].as_array().expect("people");
    assert_eq!(people.len(), 2, "{summary}");
    let of = |name: &str| people.iter().find(|one| one["username"] == json!(name)).expect("listed");
    assert_eq!((&of("Daily1")["admin"], &of("Daily1")["synthetic"]), (&json!(true), &json!(false)));
    assert_eq!((&of("Daily2")["admin"], &of("Daily2")["synthetic"]), (&json!(false), &json!(true)));
    assert_eq!((&of("Daily2")["lastSeenAt"], &of("Daily2")["games"]), (&json!(now), &json!(1)));
    let text = summary.to_string();
    for private in [DEV, OTHER, "user-1", "example.test"] {
        assert!(!text.contains(private), "{private} in the summary");
    }
}

#[tokio::test]
async fn r9898000_only_a_dev_account_marks_and_nothing_a_player_reads_says_so() {
    let (app, dev, other) = admin_app().await;
    let body = json!({ "username": "daily2", "synthetic": true });
    assert_eq!(mark(&app, &other, body.clone()).await.0, 403);
    assert_eq!(mark(&app, &dev, json!({ "username": "Nobody", "synthetic": true })).await.0, 404);
    assert_eq!(mark(&app, &dev, json!({ "username": "Daily2", "synthetic": "yes" })).await.0, 400);
    assert_eq!(mark(&app, &dev, body).await.0, 200);

    let audited = q!(app, admin_actions_page(&Default::default(), 10));
    let rows: Vec<&str> = audited.iter().map(|row| row.route.as_str()).collect();
    assert_eq!(rows, ["POST /api/dev/synthetic"], "a refusal writes none");
    assert_eq!(audited[0].request, json!({ "profileId": OTHER, "synthetic": true }));
    assert_eq!(
        (&audited[0].before, &audited[0].after),
        (&json!({ "synthetic": false }), &json!({ "synthetic": true }))
    );

    for path in ["/api/auth/me", "/api/friends", "/api/stats/players"] {
        let (status, answer) = api(&app, "GET", path, &other, Value::Null).await;
        assert!(!answer.to_string().contains("synthetic"), "{path} {status}: {answer}");
        assert_ne!(status, 404, "{path}");
    }
}

fn online(people: i64) -> Sample {
    Sample { online: people, live_matches: 0, sockets: 0, queues: Vec::new() }
}

fn peaks(row: &AdminDailyRow) -> Value {
    row.figures["peaks"].clone()
}

#[tokio::test]
async fn r6081000_peaks_keep_the_day_max_and_its_time() {
    let (app, _, _) = admin_app().await;
    let day = parse_day("2026-12-01").expect("a day");
    for (hour, people) in [(1, 3), (2, 7), (3, 5)] {
        app.peaks.record(&online(people), day + hour * HOUR_MS);
    }
    pass(&app, day + 4 * HOUR_MS).await;
    let row = stored(&app, &day_of(day)).await.expect("the day's row");
    assert_eq!(peaks(&row)["online"], json!({ "value": 7, "at": day + 2 * HOUR_MS }), "{}", row.figures);
    assert_eq!(peaks(&row)["sampledMinutes"], json!(3 * ADMIN_PEAKS_SAMPLE_MINUTES));
    assert_eq!(
        peaks(&row)["liveMatches"],
        json!({ "value": 0, "at": day + HOUR_MS }),
        "a tie keeps the first"
    );

    pass(&app, day + 5 * HOUR_MS).await;
    assert_eq!(peaks(&stored(&app, &day_of(day)).await.expect("the row")), peaks(&row));
}

#[tokio::test]
async fn r6081000_a_restart_and_a_lower_sample_never_lower_a_stored_peak() {
    let (app, _, _) = admin_app().await;
    let day = parse_day("2026-12-01").expect("a day");
    app.peaks.record(&online(7), day + HOUR_MS);
    pass(&app, day + 2 * HOUR_MS).await;

    let restarted = test_app_with(TestAppOptions { db: Some(app.db.clone()), ..admin_options() }).await;
    restarted.peaks.record(&online(4), day + 3 * HOUR_MS);
    pass(&restarted, day + 4 * HOUR_MS).await;
    let row = stored(&restarted, &day_of(day)).await.expect("the day's row");
    assert_eq!(peaks(&row)["online"], json!({ "value": 7, "at": day + HOUR_MS }), "{}", row.figures);
    assert_eq!(peaks(&row)["sampledMinutes"], json!(2 * ADMIN_PEAKS_SAMPLE_MINUTES));
}

#[tokio::test]
async fn r6081000_the_drain_stores_the_peaks_and_keeps_the_rest_of_the_row() {
    let (app, _, _) = admin_app().await;
    let day = parse_day("2026-12-01").expect("a day");
    finish_game(&app, "game-1", day + HOUR_MS).await;
    pass(&app, day + 2 * HOUR_MS).await;
    let built = stored(&app, &day_of(day)).await.expect("the day's row");

    app.peaks.record(&online(2), day + 3 * HOUR_MS);
    assert_eq!(store_peaks(&app, day + 4 * HOUR_MS).await.expect("the drain's write"), vec![day_of(day)]);
    let drained = stored(&app, &day_of(day)).await.expect("the day's row");
    assert_eq!(peaks(&drained)["online"], json!({ "value": 2, "at": day + 3 * HOUR_MS }));
    assert_eq!(peaks(&drained)["sampledMinutes"], json!(ADMIN_PEAKS_SAMPLE_MINUTES));
    assert_eq!(total(&drained), total(&built));
    assert_eq!(drained.built_at, built.built_at, "the drain builds nothing");

    store_peaks(&app, day + 5 * HOUR_MS).await.expect("a second drain");
    assert_eq!(stored(&app, &day_of(day)).await, Some(drained), "no minute is stored twice");
}

#[tokio::test]
async fn r6081000_a_day_without_samples_has_no_peak_and_sampling_writes_nothing() {
    let (app, _, _) = admin_app().await;
    let day = parse_day("2026-12-01").expect("a day");
    pass(&app, day + HOUR_MS).await;
    let row = stored(&app, &day_of(day)).await.expect("the day's row");
    assert_eq!(peaks(&row), json!({ "sampledMinutes": 0 }), "a day the server slept through");

    let now = now_ms();
    {
        let mut data = fake_lock(&app).await;
        data.tables.social.presence.insert(DEV.to_string(), now);
        data.tables.social.presence.insert(OTHER.to_string(), now - 2 * PRESENCE_TTL_MS);
    }
    let calls = record_calls(&app).await;
    let taken = sample(&app, now).await.expect("a sample");
    assert_eq!(taken.online, 1, "only the profile seen within PRESENCE_TTL_MS");
    assert_eq!(taken.live_matches, 0);
    assert_eq!(taken.queues.len(), 3, "{:?}", taken.queues);
    assert_eq!(*calls.lock().expect("the call log"), vec!["tickets.listOpen", "presence.countSince"]);
}
