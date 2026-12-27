//! #9580: `DATABASE_POOL_MAX` sets the size of the Postgres pool, and a long wait for one of its
//! connections is warned about once a period.

use std::sync::Arc;
use std::time::Duration;

use jackioh_server::config::{
    POOL_MAX_CEILING, POOL_MAX_DEFAULT, POOL_MAX_FLOOR, POOL_PING_AFTER_IDLE_MS, POOL_WAIT_WARN_EVERY_MS,
    POOL_WAIT_WARN_MS,
};
use jackioh_server::db::pg;
use jackioh_server::db::store::Db;
use jackioh_server::env::load_env;
use jackioh_server::seal::EngineKeys;
use serde_json::json;
use tokio::net::TcpListener;

use crate::support::deps::{env_with, record_logs};

const WAITED: &str = "db.pool.waited";

fn pool_max(raw: &str) -> u32 {
    load_env(&env_with(&[("DATABASE_POOL_MAX", raw)])).expect("a valid environment").database_pool_max
}

#[test]
fn database_pool_max_defaults_to_ten_and_takes_its_range() {
    assert_eq!((POOL_MAX_FLOOR, POOL_MAX_DEFAULT, POOL_MAX_CEILING), (5, 10, 100));
    let unset = load_env(&env_with(&[])).expect("a valid environment");
    assert_eq!(unset.database_pool_max, 10);
    assert_eq!(pool_max(""), 10);
    assert_eq!(pool_max("  "), 10);
    assert_eq!(pool_max("5"), 5);
    assert_eq!(pool_max(" 25 "), 25);
    assert_eq!(pool_max("100"), 100);
}

#[test]
fn a_bad_database_pool_max_stops_the_boot() {
    for bad in ["4", "101", "0", "-1", "1e1", "0x10", "ten", "99999999999999999999"] {
        let refused =
            load_env(&env_with(&[("DATABASE_POOL_MAX", bad)])).expect_err("a bad pool size fails at boot");
        let message = refused.to_string();
        assert!(message.contains("DATABASE_POOL_MAX"), "{message}");
        assert!(message.contains("from 5 to 100"), "{message}");
        assert!(message.contains(&format!("(got \"{bad}\")")), "{message}");
    }
}

/// The pool connects lazily, so this needs no database.
#[tokio::test]
async fn the_store_opens_with_the_configured_size() {
    let env = load_env(&env_with(&[
        ("DATABASE_URL", "postgres://postgres:postgres@127.0.0.1:1/jackioh"),
        ("DATABASE_POOL_MAX", "25"),
    ]))
    .expect("a valid environment");
    let logs = record_logs();
    let app = jackioh_server::app::build(env).await.expect("the app builds");

    let Db::Pg(pool, _) = &app.db else { panic!("a server outside E2E is on Postgres") };
    assert_eq!(pool.options().get_max_connections(), 25);
    let opened = logs.named("db.pool.opened");
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].data["data"], json!({ "maxConnections": 25 }));
    pool.close().await;
}

/// A pool of one whose connection is never answered: both begins wait out the pool's timeout on the paused
/// clock, so they are long waits without a database or a real second.
#[tokio::test(start_paused = true)]
async fn a_full_pool_logs_the_warning_once_per_period() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a silent server's port");
    let port = listener.local_addr().expect("its address").port();
    let silent = tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((socket, _)) = listener.accept().await {
            held.push(socket);
        }
    });
    let ping_after_idle = Duration::from_millis(POOL_PING_AFTER_IDLE_MS.unsigned_abs());
    let pool = pg::pool_options(1, ping_after_idle)
        .connect_lazy(&format!("postgres://postgres:postgres@127.0.0.1:{port}/jackioh?sslmode=disable"))
        .expect("the pool");
    let keys = Arc::new(EngineKeys::default());
    let waits = pg::PoolWaits::new();
    let logs = record_logs();

    let (first, second) = tokio::join!(
        pg::begin_noting(&waits, &pool, &keys, None),
        pg::begin_noting(&waits, &pool, &keys, None),
    );
    assert!(first.is_err() && second.is_err(), "nothing answers");
    let warned = logs.named(WAITED);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert_eq!(warned[0].level, "warn");
    assert_eq!(warned[0].data["data"]["suppressed"], json!(0));
    assert_eq!(warned[0].data["data"]["maxConnections"], json!(1));

    tokio::time::advance(Duration::from_millis(POOL_WAIT_WARN_EVERY_MS.unsigned_abs())).await;
    assert!(pg::begin_noting(&waits, &pool, &keys, None).await.is_err());
    let warned = logs.named(WAITED);
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert_eq!(warned[1].data["data"]["suppressed"], json!(1));
    silent.abort();
}

#[test]
fn a_period_counts_the_waits_it_does_not_log() {
    let waits = pg::PoolWaits::new();
    let logs = record_logs();
    let long = |ms: u64, now: i64| waits.note(Duration::from_millis(ms), 10, now);
    let start = 1_000_000;

    long(600, start);
    long(9_000, start + 1);
    long(700, start + POOL_WAIT_WARN_EVERY_MS - 1);
    assert_eq!(logs.named(WAITED).len(), 1);
    long(800, start + POOL_WAIT_WARN_EVERY_MS);

    let warned = logs.named(WAITED);
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert_eq!(
        warned[1].data["data"],
        json!({ "waitedMs": 800, "longestMs": 9_000, "suppressed": 2, "maxConnections": 10 })
    );
}

#[test]
fn a_short_wait_logs_nothing() {
    let waits = pg::PoolWaits::new();
    let logs = record_logs();
    let limit = POOL_WAIT_WARN_MS.unsigned_abs();

    waits.note(Duration::from_millis(limit - 1), 10, 0);
    assert!(logs.named(WAITED).is_empty());
    waits.note(Duration::from_millis(limit), 10, 0);
    assert_eq!(logs.named(WAITED).len(), 1);
}
