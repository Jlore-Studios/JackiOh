//! The helpers every server test file carried its own copy of (#1491, #2385).
//! `tests/support/shared_helpers.rs` refuses a new copy.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::FutureExt;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::{Mutex, MutexGuard};

use jackioh_server::app::App;
use jackioh_server::config::NOTIFICATIONS_PAGE_MAX;
use jackioh_server::db::fake::{CallOutcome, FakeData, FakeTables, HeldBegin};
use jackioh_server::db::store::{Db, StoreError, TicketStatus};

use crate::support::deps::{add_user, call};

/// Yields after `sleep_settled`'s sleep, as many as the actor tests' own `settle`.
const SLEEP_SETTLE_YIELDS: usize = 8;

/// More transactions than any request `slow_store` slows makes.
const SLOW_STORE_TURNS_MAX: usize = 64;

pub fn fake(app: &App) -> Arc<Mutex<FakeData>> {
    Arc::clone(fake_ref(app))
}

/// The fake store behind the test app, borrowed so a lock on it can be held in a `let`.
pub fn fake_ref(app: &App) -> &Arc<Mutex<FakeData>> {
    match &app.db {
        Db::Fake(data) => data,
        Db::Pg(..) => panic!("the test app runs on the fake store"),
    }
}

pub async fn fake_lock(app: &App) -> MutexGuard<'_, FakeData> {
    fake_ref(app).lock().await
}

pub fn to_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("a serializable value")
}

pub fn from<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("{error}: {value}"))
}

pub async fn table(app: &App, pick: impl Fn(&FakeData) -> Value) -> Vec<Value> {
    let data = fake(app);
    let data = data.lock().await;
    match pick(&data) {
        Value::Array(rows) => rows,
        other => panic!("not a table: {other}"),
    }
}

pub async fn fake_read(app: &App, read: impl Fn(&FakeData) -> Value) -> Value {
    let data = fake_ref(app).lock().await;
    read(&data)
}

pub async fn fail_on(app: &App, method: &'static str, message: &'static str) {
    fake(app).lock().await.on_call =
        Some(Arc::new(
            move |called: &str| {
                if called == method { Err(StoreError::Other(message.to_string())) } else { Ok(()) }
            },
        ));
}

pub async fn stop_failing(app: &App) {
    fake(app).lock().await.on_call = None;
}

/// R9575000: holds the first transaction to begin after `method`'s `times`th call, as a slow database round trip
/// would, while every other caller reads on: `reached` tells the test it waits, `go` lets it through.
pub async fn hold_after(app: &App, method: &'static str, times: usize) -> Arc<HeldBegin> {
    let held = Arc::new(HeldBegin::default());
    let (door, calls) = (Arc::clone(&held), AtomicUsize::new(0));
    let mut data = fake_ref(app).lock().await;
    data.held_begin = Some(Arc::clone(&held));
    data.on_call = Some(Arc::new(move |called: &str| {
        if called == method && calls.fetch_add(1, Ordering::SeqCst) + 1 == times {
            door.armed.store(true, Ordering::SeqCst);
        }
        Ok(())
    }));
    held
}

pub async fn record_calls(app: &App) -> Arc<std::sync::Mutex<Vec<String>>> {
    let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = Arc::clone(&calls);
    fake(app).lock().await.on_call = Some(Arc::new(move |called: &str| {
        seen.lock().expect("call log").push(called.to_string());
        Ok(())
    }));
    calls
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadSample {
    /// Tickets still `open`, which `GET /api/auth/me` answers `queued: true` for.
    pub open_tickets: usize,
    pub flagged: usize,
    pub seated: usize,
    pub claimed_rooms: usize,
}

/// R6004001: the one store read a match start makes of the card statistics: the kept win-rate row.
pub const MATCH_WIN_RATES_READ: &str = "statsAnswers.get";

/// R5351000: records the tables at the first `MATCH_WIN_RATES_READ` (a start's read of the statistics)
/// without blocking it: a hook holding the read would hold the fake's one lock and every other read.
/// Read the sample once the start has run; `stop_sampling` clears it.
pub async fn sample_at_first_load(
    app: &Arc<App>,
    watched: &[&str],
) -> Arc<std::sync::Mutex<Option<LoadSample>>> {
    let sample = Arc::new(std::sync::Mutex::new(None));
    let slot = Arc::clone(&sample);
    // Weak: the hook lives in the app's own store, so a strong handle would be a cycle.
    let weak = Arc::downgrade(app);
    let watched: Vec<String> = watched.iter().map(|id| id.to_string()).collect();
    fake(app).lock().await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
        let mut slot = slot.lock().expect("the sample");
        if method == MATCH_WIN_RATES_READ && slot.is_none() {
            let app = weak.upgrade().expect("the app");
            *slot = Some(LoadSample {
                open_tickets: tables
                    .tickets
                    .iter()
                    .filter(|ticket| ticket.status == TicketStatus::Open)
                    .count(),
                flagged: tables.profiles.iter().filter(|profile| profile.in_match_id.is_some()).count(),
                seated: watched.iter().filter(|id| app.seats.of(id).is_some()).count(),
                claimed_rooms: tables
                    .rooms
                    .iter()
                    .filter(|room| room.guest_profile_id.is_some() || room.match_id.is_some())
                    .count(),
            });
        }
        CallOutcome::Proceed
    }));
    sample
}

pub async fn stop_sampling(app: &App) {
    fake(app).lock().await.before_call = None;
}

/// HMAC-SHA256 as lower-case hex (RFC 2104 over `sha2`, no MAC crate).
pub fn hmac_sha256_hex(key: &str, message: &str) -> String {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        let digest = Sha256::digest(key.as_bytes());
        block[..digest.len()].copy_from_slice(&digest);
    } else {
        block[..key.len()].copy_from_slice(key.as_bytes());
    }
    let inner_pad: Vec<u8> = block.iter().map(|byte| byte ^ 0x36).collect();
    let outer_pad: Vec<u8> = block.iter().map(|byte| byte ^ 0x5c).collect();
    let mut inner = Sha256::new();
    inner.update(&inner_pad);
    inner.update(message.as_bytes());
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(&outer_pad);
    outer.update(&inner[..]);
    outer.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn uuid<T>(n: T) -> String
where
    u64: TryFrom<T>,
    <u64 as TryFrom<T>>::Error: std::fmt::Debug,
{
    let n = u64::try_from(n).expect("an id's number is not negative");
    format!("00000000-0000-4000-8000-{n:012}")
}

pub async fn advance<T>(ms: T)
where
    u64: TryFrom<T>,
    <u64 as TryFrom<T>>::Error: std::fmt::Debug,
{
    let ms = u64::try_from(ms).expect("time moves forward");
    tokio::time::advance(Duration::from_millis(ms)).await;
}

pub async fn advance_and_yield(ms: i64) {
    advance(ms).await;
    tokio::task::yield_now().await;
}

/// The fake store's lock is fair, so a waiter behind another is served after it. A neighbor that lets each
/// waiter through one transaction at a time, taking the lock back after it, until `reached`, then keeps the
/// store from everyone for `ms` on the paused clock (#9574). Spawn it once the request it slows waits.
pub async fn slow_store(app: Arc<App>, reached: impl Fn(&App) -> bool, ms: i64) {
    let mut store = fake_lock(&app).await;
    for _ in 0..SLOW_STORE_TURNS_MAX {
        for _ in 0..SLEEP_SETTLE_YIELDS {
            tokio::task::yield_now().await;
        }
        if reached(&app) {
            tokio::time::sleep(Duration::from_millis(u64::try_from(ms).expect("time moves forward"))).await;
            return;
        }
        let mut next = std::pin::pin!(fake_lock(&app));
        assert!((&mut next).now_or_never().is_none(), "this holds the lock");
        drop(store);
        store = next.await;
    }
    panic!("the request never came as far as the test wants it");
}

/// Sleeps `ms` on tokio's paused clock so every due timer fires in deadline order, then yields
/// `SLEEP_SETTLE_YIELDS` times so what they woke runs. A negative `ms` sleeps 0.
pub async fn sleep_settled(ms: i64) {
    tokio::time::sleep(Duration::from_millis(u64::try_from(ms.max(0)).unwrap_or(0))).await;
    for _ in 0..SLEEP_SETTLE_YIELDS {
        tokio::task::yield_now().await;
    }
}

#[derive(Clone)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub token: String,
}

pub async fn account(app: &Arc<App>, n: u32, base: &str) -> Account {
    let id = uuid(n);
    let user_id = format!("user-{n}");
    let tag = i64::from(n);
    fake(app).lock().await.seed_profile(json!({
        "id": id,
        "userId": user_id,
        "status": "active",
        "username": base,
        "usernameTag": tag,
        "usernamePrompted": true,
    }));
    let token = add_user(app, &user_id, &format!("{user_id}@example.test"), true);
    Account { id, name: format!("{base}#{tag}"), token }
}

pub async fn befriend(app: &Arc<App>, a: &Account, b: &Account) {
    let (status, _headers, body) =
        call(app, "POST", "/api/friends/requests", Some(&a.token), json!({ "username": b.name })).await;
    assert_eq!(status, 201, "{body}");
    let request_id = body["requestId"].as_str().expect("a request id").to_string();
    let (status, _headers, body) =
        call(app, "POST", &format!("/api/friends/requests/{request_id}/accept"), Some(&b.token), Value::Null)
            .await;
    assert_eq!(status, 200, "{body}");
}

/// R4039000: `who`'s `GET /api/notifications?limit=NOTIFICATIONS_PAGE_MAX` 200 body.
pub async fn feed(app: &Arc<App>, who: &Account) -> Value {
    let (status, _headers, body) = call(
        app,
        "GET",
        &format!("/api/notifications?limit={NOTIFICATIONS_PAGE_MAX}"),
        Some(&who.token),
        Value::Null,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body
}

pub fn feed_kinds(body: &Value) -> Vec<String> {
    body["notifications"]
        .as_array()
        .map(|rows| rows.iter().filter_map(|row| row["kind"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

pub fn named_cards(view: &Value) -> Vec<(String, String)> {
    let mut named = Vec::new();
    let mut stack = vec![view];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(fields) => {
                if let (Some(Value::String(instance)), Some(Value::String(def))) =
                    (fields.get("instanceId"), fields.get("defId"))
                {
                    named.push((instance.clone(), def.clone()));
                }
                stack.extend(fields.values());
            }
            Value::Array(entries) => stack.extend(entries),
            _ => {}
        }
    }
    named
}

/// Every key `expected` names holds the same value in `actual` (objects partially, arrays element
/// for element); nothing else is compared (#2160).
pub fn assert_match(actual: &Value, expected: &Value) {
    fn matches(actual: &Value, expected: &Value) -> bool {
        match (actual, expected) {
            (Value::Object(have), Value::Object(want)) => {
                want.iter().all(|(key, value)| have.get(key).is_some_and(|got| matches(got, value)))
            }
            (Value::Array(have), Value::Array(want)) => {
                have.len() == want.len() && have.iter().zip(want).all(|(got, value)| matches(got, value))
            }
            _ => actual == expected,
        }
    }
    assert!(matches(actual, expected), "expected {actual} to match {expected}");
}

macro_rules! q {
    ($app:expr, $method:ident($($arg:expr),* $(,)?)) => {{
        let mut tx = $app.db.begin(None).await.expect("begin");
        let out = tx.$method($($arg),*).await.expect(stringify!($method));
        tx.commit().await.expect("commit");
        out
    }};
}
pub(crate) use q;

macro_rules! store {
    ($app:expr, $t:ident => $call:expr) => {{
        let mut $t = $app
            .db
            .begin(None)
            .await
            .expect("the fake store opens a transaction");
        let out = $call;
        $t.commit().await.expect("the fake store commits");
        out
    }};
    ($app:expr, |$t:ident| $call:expr) => {{
        let mut $t = $app.db.begin(None).await.expect("a store transaction begins");
        let out = $call
            .await
            .expect(concat!("the store answers ", stringify!($call)));
        $t.commit().await.expect("the store transaction commits");
        out
    }};
    ($db:expr, $method:ident($($arg:expr),* $(,)?)) => {{
        let mut t = $db.begin(None).await.expect("begin");
        let out = t.$method($($arg),*).await.unwrap_or_else(|error| panic!("{}: {error:?}", stringify!($method)));
        t.commit().await.expect("commit");
        out
    }};
}
pub(crate) use store;

macro_rules! try_store {
    ($db:expr, $method:ident($($arg:expr),* $(,)?)) => {{
        let mut t = $db.begin(None).await.expect("begin");
        let out = t.$method($($arg),*).await;
        if out.is_ok() {
            t.commit().await.expect("commit");
        }
        out
    }};
}
pub(crate) use try_store;
