//! `GET /api/battlegrounds/stats` (R9259003), `GET /api/battlegrounds/me/stats` (R9259004) and the hourly purge
//! (R9259005), on the fake store. What a game's end writes is `tests/actor/battlegrounds.rs`'s and
//! `tests/store/battlegrounds_stats.rs`'s.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_run::battlegrounds::{BgFinish, BgFinishCard, BgStatKind};
use jackioh_server::api::retention::purge_battlegrounds;
use jackioh_server::app::{App, now_ms};
use jackioh_server::battlegrounds::stats_store::BgHistoryRow;
use jackioh_server::battlegrounds::store::BgGameRow;
use jackioh_server::config::{
    BG_HISTORY_PAGE, CARD_STATS_CACHE_TTL_SECONDS, CARD_STATS_MAX_AGE_SECONDS, CARD_STATS_MIN_SAMPLE,
    GAME_RECORD_RAW_RETENTION_DAYS, MS_PER_DAY, PUBLIC_STATS_PATCHES_NEWEST,
};
use jackioh_shared::ranked::battlegrounds_stats::{
    BgCardTotal, BgMyStatsView, BgStatsView, BgTally, stats_patch,
};

use crate::support::deps::{TestAppOptions, call, test_app_with};
use crate::support::store::{account, fail_on, fake_lock, q, record_calls, stop_failing, uuid};

const STATS: &str = "/api/battlegrounds/stats";
const MINE: &str = "/api/battlegrounds/me/stats";

async fn app_with(env: &[(&str, &str)]) -> Arc<App> {
    let env = env.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
    test_app_with(TestAppOptions { env, skip_fixtures: true, e2e: false, ..TestAppOptions::default() }).await
}

async fn open_app() -> Arc<App> {
    app_with(&[("BATTLEGROUNDS", "on")]).await
}

fn total(kind: BgStatKind, id: &str, places: &[i32], offers: i64, picks: i64) -> BgCardTotal {
    let mut tally = BgTally::default();
    places.iter().for_each(|place| tally.add(BgTally::of(*place)));
    BgCardTotal { kind, id: id.to_string(), tally, offers, picks }
}

async fn publish(app: &App, patch: &str, rows: &[BgCardTotal]) {
    q!(app, battlegrounds_game_counted(patch, &[]));
    q!(app, battlegrounds_publish(patch, rows));
}

async fn read(app: &Arc<App>, query: &str) -> BgStatsView {
    let (status, headers, body) = call(app, "GET", &format!("{STATS}{query}"), None, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let kept = headers.get("cache-control").and_then(|value| value.to_str().ok()).map(str::to_string);
    assert_eq!(kept, Some(format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}")));
    let view: BgStatsView = serde_json::from_value(body.clone()).expect("the shape a client reads");
    assert_eq!(json!(view), body, "and nothing outside it");
    view
}

#[tokio::test(start_paused = true)]
async fn r9259003_both_routes_are_not_there_while_the_mode_is_closed() {
    let app = app_with(&[]).await;
    let who = account(&app, 1, "Player").await;
    let unknown = call(&app, "GET", "/api/battlegrounds/no-such", Some(&who.token), Value::Null).await;
    for path in [STATS, MINE] {
        let (status, _, body) = call(&app, "GET", path, Some(&who.token), Value::Null).await;
        assert_eq!((status, &body["error"]["code"]), (404, &unknown.2["error"]["code"]), "{path}");
    }
}

#[tokio::test(start_paused = true)]
async fn r9259003_the_totals_are_read_by_patch_and_kept() {
    let app = open_app().await;
    let now = stats_patch(&app.catalog.version).to_string();
    let empty = read(&app, "").await;
    assert_eq!((empty.patch.as_str(), empty.rows.len()), (now.as_str(), 0));
    assert_eq!(empty.patches, [now.as_str()]);

    let many = vec![2; usize::try_from(CARD_STATS_MIN_SAMPLE).expect("a count")];
    let rows = [
        total(BgStatKind::Hero, "bg-hero-gary", &many, 40, 20),
        total(BgStatKind::Tribe, "Human", &many, 0, 0),
    ];
    publish(&app, "v0.0.2", &rows).await;
    publish(&app, "v0.0.10", &rows[..1]).await;
    let first = read(&app, "").await;
    assert_eq!(first.patch, "v0.0.10", "the newest that shows anything");
    assert_eq!(first.patches, [now.as_str(), "v0.0.10", "v0.0.2"]);
    let view = read(&app, "?patch=v0.0.2").await;
    assert_eq!(view.min_games, CARD_STATS_MIN_SAMPLE);
    let [gary, human] = &view.rows[..] else { panic!("{view:?}") };
    assert_eq!((gary.id.as_str(), human.id.as_str()), ("bg-hero-gary", "Human"));
    assert_eq!(
        (gary.figures.average_place, gary.figures.top4_rate, gary.pick_rate),
        (Some(2.0), Some(1.0), Some(0.5))
    );
    assert_eq!((human.offers, human.pick_rate), (0, None));

    for bad in ["?patch=v0.0.3", "?patch=", "?patch=v0.0.2b"] {
        let (status, ..) = call(&app, "GET", &format!("{STATS}{bad}"), None, Value::Null).await;
        assert_eq!(status, 400, "{bad}");
    }

    // Kept, both the list and the rows, until their time.
    publish(&app, "v0.0.2", &rows[..1]).await;
    assert_eq!(read(&app, "?patch=v0.0.2").await, view);
    tokio::time::sleep(std::time::Duration::from_secs(CARD_STATS_CACHE_TTL_SECONDS.unsigned_abs() + 1)).await;
    assert_eq!(read(&app, "?patch=v0.0.2").await.rows.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn r9259003_an_answer_is_what_was_published_and_nothing_a_game_since_added() {
    let app = open_app().await;
    let rows = [total(BgStatKind::Hero, "bg-hero-gary", &[1; 30], 60, 30)];
    publish(&app, "v0.0.2", &rows).await;
    let first = read(&app, "").await;
    let more = [rows[0].clone(), total(BgStatKind::Hero, "bg-hero-ky", &[3; 24], 24, 24)];
    for (patch, added) in [("v0.0.2", &more[..]), ("v0.0.2", &[]), ("v0.0.3", &more)] {
        q!(app, battlegrounds_game_counted(patch, added));
    }
    let env = vec![("BATTLEGROUNDS".to_string(), "on".to_string())];
    let options = TestAppOptions { env, e2e: false, db: Some(app.db.clone()), ..TestAppOptions::default() };
    let other = test_app_with(options).await;
    assert_eq!(read(&other, "").await, first);
    let (status, ..) = call(&other, "GET", &format!("{STATS}?patch=v0.0.3"), None, Value::Null).await;
    assert_eq!(status, 400, "nor that a patch has had a game");
}

#[tokio::test(start_paused = true)]
async fn r9259003_a_reader_is_offered_the_newest_patches_alone() {
    let app = open_app().await;
    for n in 0..9 {
        let row = total(BgStatKind::Hero, "bg-hero-gary", &[1], 1, 1);
        publish(&app, &format!("v0.0.{n}"), &[row]).await;
    }
    let view = read(&app, "").await;
    assert_eq!((view.patch.as_str(), view.patches.len()), ("v0.0.8", PUBLIC_STATS_PATCHES_NEWEST));
    assert_eq!(call(&app, "GET", &format!("{STATS}?patch=v0.0.0"), None, Value::Null).await.0, 400);
}

fn finished(who: &str, n: u32, place: i32, hero: &str) -> BgHistoryRow {
    let unit =
        BgFinishCard { id: "bg-krul".to_string(), radiant: true, attack: 7, health: 9, ..Default::default() };
    BgHistoryRow {
        profile_id: who.to_string(),
        game_id: uuid(5_000 + n),
        ended_at: 1_000 * i64::from(n),
        patch: "v0.0.2".to_string(),
        place,
        hero: Some(hero.to_string()),
        finish: BgFinish {
            units: vec![unit],
            augments: vec!["bg-aug-extra-shelf".to_string()],
            ..Default::default()
        },
        rated: Some((1000.4, 1012.5)),
    }
}

#[tokio::test(start_paused = true)]
async fn r9259004_a_person_reads_their_own_games_and_nobody_elses() {
    let app = open_app().await;
    let (who, other) = (account(&app, 1, "Player").await, account(&app, 2, "Player").await);
    let mine = async |who: &crate::support::store::Account, query: &str| {
        let (status, _, body) =
            call(&app, "GET", &format!("{MINE}{query}"), Some(&who.token), Value::Null).await;
        assert_eq!(status, 200, "{body}");
        let view: BgMyStatsView = serde_json::from_value(body.clone()).expect("the shape a client reads");
        assert_eq!(json!(view), body, "and nothing outside it");
        view
    };
    let none = mine(&who, "").await;
    assert_eq!((none.total.games, none.total.average_place, none.next_after), (0, None, None));
    assert!(none.heroes.is_empty() && none.history.is_empty());

    let count = u32::try_from(BG_HISTORY_PAGE).expect("a page") + 1;
    for n in 0..count {
        let (place, hero) = if n < 4 { (1, "bg-hero-gary") } else { (5, "bg-hero-other") };
        q!(app, battlegrounds_histories_add(&[finished(&who.id, n, place, hero)]));
    }
    q!(app, battlegrounds_histories_add(&[finished(&other.id, 0, 8, "bg-hero-gary")]));
    let first = mine(&who, "").await;
    let games = i64::from(count);
    assert_eq!(first.total.games, games);
    assert_eq!(first.total.first_rate, Some(4.0 / games as f64));
    assert_eq!(first.total.average_place, Some((4 + 5 * (games - 4)) as f64 / games as f64));
    let heroes: Vec<(&str, i64)> =
        first.heroes.iter().map(|one| (one.hero.as_str(), one.figures.games)).collect();
    assert_eq!(heroes, [("bg-hero-gary", 4), ("bg-hero-other", games - 4)], "the best first");
    assert_eq!(first.history.len(), BG_HISTORY_PAGE);
    let newest = &first.history[0];
    assert_eq!((&newest.game_id, newest.place), (&uuid(5_000 + count - 1), 5));
    assert_eq!(
        (newest.rating_before, newest.rating_after),
        (Some(1000), Some(1013)),
        "as the board shows them"
    );
    assert_eq!(newest.finish.units[0].id, "bg-krul");
    let after = first.next_after.expect("another page");
    let last = mine(&who, &format!("?after={after}")).await;
    assert_eq!((last.history.len(), &last.history[0].game_id, &last.next_after), (1, &uuid(5_000), &None));
    assert_eq!((last.total, last.heroes.len()), (first.total, 2), "of all of them on every page");
    assert_eq!(mine(&other, "").await.total.games, 1);

    for bad in [
        "?after=",
        "?after=1",
        "?after=01_00000000-0000-4000-8000-000000000001",
        "?after=99999999999999999_x",
    ] {
        let (status, ..) = call(&app, "GET", &format!("{MINE}{bad}"), Some(&who.token), Value::Null).await;
        assert_eq!(status, 400, "{bad}");
    }
    assert_eq!(call(&app, "GET", MINE, None, Value::Null).await.0, 401);
}

/// `BgSeatRecord::by_bot` and who else played stay on the server.
#[tokio::test(start_paused = true)]
async fn r9259004_neither_answer_tells_a_bots_seat() {
    let app = open_app().await;
    let who = account(&app, 1, "Player").await;
    q!(app, battlegrounds_histories_add(&[finished(&who.id, 1, 3, "bg-hero-gary")]));
    publish(&app, "v0.0.2", &[total(BgStatKind::Hero, "bg-hero-gary", &[3], 2, 1)]).await;
    for path in [STATS, MINE] {
        let (_, _, body) = call(&app, "GET", path, Some(&who.token), Value::Null).await;
        let text = body.to_string().to_lowercase();
        assert!(text.contains("bg-hero-gary"), "{text}");
        for mark in ["\"bot", "bybot", "rounds", "profile", "username", "\"seat", &who.id] {
            assert!(!text.contains(mark), "{mark}: {text}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn reads_that_arrive_together_share_one_patches_read() {
    let app = open_app().await;
    let rows = [total(BgStatKind::Hero, "bg-hero-gary", &[2; 30], 60, 30)];
    publish(&app, "v0.0.2", &rows).await;
    let calls = record_calls(&app).await;

    // The store is held, so both requests are under way before either can read the patches.
    let held = fake_lock(&app).await;
    let reads = [0, 1].map(|_| {
        let app = Arc::clone(&app);
        tokio::spawn(async move { call(&app, "GET", STATS, None, Value::Null).await })
    });
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert!(reads.iter().all(|read| !read.is_finished()));
    drop(held);

    let mut bodies = Vec::new();
    for read in reads {
        let (status, _, body) = read.await.expect("a read");
        assert_eq!(status, 200, "{body}");
        bodies.push(body);
    }
    assert_eq!(bodies[0], bodies[1]);
    let calls = calls.lock().expect("call log");
    assert_eq!(store_calls(&calls, "battlegrounds.publishedPatches"), 1, "{calls:?}");
    assert_eq!(store_calls(&calls, "battlegrounds.published"), 1, "{calls:?}");
}

/// How often the mode's own `method` ran.
fn store_calls(calls: &[String], method: &str) -> usize {
    calls.iter().filter(|call| call.as_str() == method).count()
}

#[tokio::test(start_paused = true)]
async fn a_failed_build_is_shared_and_kept_by_none() {
    let app = open_app().await;
    let rows = [total(BgStatKind::Hero, "bg-hero-gary", &[2; 30], 60, 30)];
    publish(&app, "v0.0.2", &rows).await;
    fail_on(&app, "battlegrounds.publishedPatches", "the patches read failed").await;

    // The store is held, so both requests are under way before the one read can fail.
    let held = fake_lock(&app).await;
    let reads = [0, 1].map(|_| {
        let app = Arc::clone(&app);
        tokio::spawn(async move { call(&app, "GET", STATS, None, Value::Null).await })
    });
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert!(reads.iter().all(|read| !read.is_finished()));
    drop(held);

    let mut bodies = Vec::new();
    for read in reads {
        let (status, _, body) = read.await.expect("a read");
        assert_eq!(status, 500, "{body}");
        bodies.push(body);
    }
    assert_eq!(bodies[0], bodies[1], "the one failure is shared");
    assert_eq!(fake_lock(&app).await.call_counts["battlegrounds.publishedPatches"], 1);

    // Nothing was kept: the next identical request retries, and the one after it reads no store.
    stop_failing(&app).await;
    let first = read(&app, "").await;
    assert_eq!(fake_lock(&app).await.call_counts["battlegrounds.publishedPatches"], 2);
    assert_eq!(read(&app, "").await, first);
    assert_eq!(fake_lock(&app).await.call_counts["battlegrounds.publishedPatches"], 2);
}

#[tokio::test(start_paused = true)]
async fn r9259005_the_hourly_purge_deletes_a_game_a_week_after_its_end() {
    let app = open_app().await;
    let game = |id: u32, ended_at: Option<i64>| BgGameRow {
        id: uuid(id),
        version: 1,
        content_version: "v".to_string(),
        state: None,
        created_at: 0,
        saved_at: 0,
        ended_at,
        voided: false,
        ranked: false,
        seats: Vec::new(),
    };
    let week = now_ms() - GAME_RECORD_RAW_RETENTION_DAYS * MS_PER_DAY;
    {
        let mut data = fake_lock(&app).await;
        data.tables.battlegrounds.games =
            vec![game(1, Some(week - 1)), game(2, Some(week + 60_000)), game(3, None)];
    }
    assert_eq!(purge_battlegrounds(&app).await.expect("a purge"), 1);
    let left: Vec<String> =
        fake_lock(&app).await.tables.battlegrounds.games.iter().map(|row| row.id.clone()).collect();
    assert_eq!(left, [uuid(2), uuid(3)]);
}
