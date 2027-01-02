//! The Postgres round trips a request costs (#3208), counted by a proxy between the pool and the
//! database: every ReadyForQuery the server sends is one round trip a client waited for. The pool is
//! `pg::pool_options`', at size 1 so every count is on one connection, each statement prepared by a
//! first, uncounted pass. Then the pool's checkout ping and heartbeat, and that a ban applies to the
//! next request. Without `DATABASE_URL` every case returns at once, so `cargo test` stays hermetic.

use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::body::Body;
use jackioh_run::puzzle::{Tier, band};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::ws_server::Socket;
use jackioh_server::auth::Auth;
use jackioh_server::config::{
    BOT_API_LIVE, BOT_FALLBACK_MAX_SECONDS, MS_PER_SECOND, NOTIFICATIONS_KEEP, PACK_PRICE_JLORE,
    PACKS_BUY_MAX, POOL_PING_AFTER_IDLE_MS, POOL_ROUND_TRIP_PINGS,
};
use jackioh_server::db::pg;
use jackioh_server::db::store::{ChallengeRow, ChallengeState, Db, MatchActionRow, QueueMode};
use jackioh_server::economy::store::{JloreGrant, JloreReason};
use jackioh_server::notifications::store::{NewNotification, NotificationKind};
use jackioh_server::puzzles::battles::{Battle, BattleKind, Rival};
use jackioh_server::puzzles::rush::{RushKind, RushRun};
use jackioh_server::puzzles::{PuzzleKind, PuzzleRow};
use jackioh_shared::config::MS_PER_DAY;
use jackioh_shared::ranked::glicko2::START_GLICKO;
use serde_json::Value;
use sqlx::Row;
use sqlx::postgres::{PgConnectOptions, PgPool, PgSslMode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tower::ServiceExt;

use crate::support::solved_puzzle::solved_puzzle;
use crate::support::test_app::{TestAppOptions, test_app_with};

/// `GET /api/settings`, an authenticated read of one row: two transactions (caller lookup, handler).
/// Before #3208, 14: per transaction the checkout ping, `BEGIN`, the session statement twice, the
/// select, `COMMIT` and sqlx's release ping. After, 8: `BEGIN` with the session statement, the select,
/// `COMMIT`, and the two release pings.
const ONE_ROW_READ_ROUND_TRIPS: usize = 8;

/// `begin`, `profiles_get_by_id`, `player_settings_get` and `commit` for one profile. Before #3208, 9.
const TWO_METHOD_ROUND_TRIPS: usize = 5;

/// The checkout ping's threshold in
/// `pings_a_connection_idle_past_the_threshold_and_not_one_checked_out_at_once`; production's is
/// `POOL_PING_AFTER_IDLE_MS`.
const TEST_PING_AFTER_IDLE_MS: u64 = 200;

const SETTLE_POLL_MS: u64 = 10;
const SETTLE_TRIES: usize = 200;

const READY_FOR_QUERY: u8 = b'Z';
const HEADER_BYTES: usize = 5;
const LENGTH_BYTES: usize = 4;

fn database_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok().filter(|url| !url.is_empty())
}

struct Proxy {
    port: u16,
    opened: Arc<AtomicUsize>,
    ready: Arc<AtomicUsize>,
    accepting: JoinHandle<()>,
}

impl Proxy {
    async fn start(url: &str) -> Proxy {
        let upstream = PgConnectOptions::from_str(url).expect("DATABASE_URL parses");
        let target = format!("{}:{}", upstream.get_host(), upstream.get_port());
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("the proxy's port");
        let port = listener.local_addr().expect("the proxy's address").port();
        let opened = Arc::new(AtomicUsize::new(0));
        let ready = Arc::new(AtomicUsize::new(0));
        let (counted, readied) = (opened.clone(), ready.clone());
        let accepting = tokio::spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                counted.fetch_add(1, Ordering::SeqCst);
                let (target, readied) = (target.clone(), readied.clone());
                tokio::spawn(async move {
                    let Ok(server) = TcpStream::connect(&target).await else {
                        return;
                    };
                    // The proxy writes a message in parts: with Nagle's delay each trip would cost 40 ms.
                    let _ = (client.set_nodelay(true), server.set_nodelay(true));
                    let (mut client_read, mut client_write) = client.into_split();
                    let (mut server_read, mut server_write) = server.into_split();
                    let upstream = tokio::spawn(async move {
                        let _ = tokio::io::copy(&mut client_read, &mut server_write).await;
                    });
                    let _ = forward_counting(&mut server_read, &mut client_write, &readied).await;
                    upstream.abort();
                });
            }
        });
        Proxy { port, opened, ready, accepting }
    }

    /// The database's options through the proxy, TLS off so the stream is framed from its first byte.
    fn options(&self, url: &str) -> PgConnectOptions {
        PgConnectOptions::from_str(url)
            .expect("DATABASE_URL parses")
            .host("127.0.0.1")
            .port(self.port)
            .ssl_mode(PgSslMode::Disable)
    }

    fn ready(&self) -> usize {
        self.ready.load(Ordering::SeqCst)
    }

    fn opened(&self) -> usize {
        self.opened.load(Ordering::SeqCst)
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

async fn forward_counting(
    from: &mut OwnedReadHalf,
    to: &mut OwnedWriteHalf,
    ready: &AtomicUsize,
) -> std::io::Result<()> {
    let mut header = [0u8; HEADER_BYTES];
    loop {
        from.read_exact(&mut header).await?;
        let mut length = [0u8; LENGTH_BYTES];
        length.copy_from_slice(&header[1..]);
        let length = usize::try_from(u32::from_be_bytes(length)).unwrap_or(0);
        let mut body = vec![0u8; length.saturating_sub(LENGTH_BYTES)];
        from.read_exact(&mut body).await?;
        if header[0] == READY_FOR_QUERY {
            ready.fetch_add(1, Ordering::SeqCst);
        }
        to.write_all(&header).await?;
        to.write_all(&body).await?;
    }
}

/// Waits until every connection is back in the pool (a dropped one returns on a task of its own).
async fn settle(pool: &PgPool) {
    for _ in 0..SETTLE_TRIES {
        if pool.num_idle() == pool.size() as usize {
            return;
        }
        tokio::time::sleep(Duration::from_millis(SETTLE_POLL_MS)).await;
    }
    panic!("the pool never settled: {} idle of {}", pool.num_idle(), pool.size());
}

async fn admin(url: &str) -> PgPool {
    let admin = PgPool::connect(url).await.expect("the admin connection");
    sqlx::raw_sql(jackioh_server::db::kind::query_text(
        "truncate public.player_settings, public.profiles, auth.users restart identity cascade",
    ))
    .execute(&admin)
    .await
    .expect("truncate");
    super::contract::seed_cards(&admin).await;
    admin
}

fn ping_after_idle() -> Duration {
    Duration::from_millis(u64::try_from(POOL_PING_AFTER_IDLE_MS).expect("a positive threshold"))
}

fn store_pool(proxy: &Proxy, url: &str) -> PgPool {
    pg::pool_options(1, ping_after_idle()).connect_lazy_with(proxy.options(url))
}

async fn app_over(pool: &PgPool) -> Arc<jackioh_server::app::App> {
    test_app_with(TestAppOptions {
        db: Some(Db::Pg(pool.clone(), super::test_only_engine_keys())),
        ..TestAppOptions::default()
    })
    .await
}

/// An active account the fixture auth signs in: its auth user, profile and bearer token.
async fn active_user(admin: &PgPool, app: &jackioh_server::app::App) -> (String, String) {
    let email = format!("{}@example.test", uuid::Uuid::new_v4());
    let row = sqlx::query(jackioh_server::db::kind::query_text(
        "insert into auth.users (email, email_confirmed_at) values ($1, now()) returning id",
    ))
    .bind(&email)
    .fetch_one(admin)
    .await
    .expect("insert the auth user");
    let id = row.try_get::<uuid::Uuid, _>("id").expect("the auth user's id").to_string();
    sqlx::query("update public.profiles set status = 'active' where id = $1::uuid")
        .bind(&id)
        .execute(admin)
        .await
        .expect("activate the profile");
    let Auth::E2e(auth) = &app.auth else {
        panic!("the test app signs in with the fixture auth");
    };
    let token = auth.add_user(&id, &email, true);
    (id, token)
}

async fn get(app: &Arc<jackioh_server::app::App>, path: &str, token: &str) -> (u16, Value) {
    let request = axum::http::Request::builder()
        .method("GET")
        .uri(format!("https://server.test{path}"))
        .header("x-forwarded-for", "203.0.113.7")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .expect("a test request");
    let response = jackioh_server::app::router(app.clone())
        .oneshot(request)
        .await
        .unwrap_or_else(|error: std::convert::Infallible| match error {});
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.expect("a response body");
    let body =
        if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap_or(Value::Null) };
    (status, body)
}

#[tokio::test]
async fn pins_a_one_row_authenticated_read() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;

    assert_eq!(get(&app, "/api/settings", &token).await.0, 200);
    settle(&pool).await;
    let (ready, opened) = (proxy.ready(), proxy.opened());
    assert_eq!(get(&app, "/api/settings", &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, ONE_ROW_READ_ROUND_TRIPS);
    assert_eq!(proxy.opened() - opened, 0, "a warm connection serves the request");
    pool.close().await;
    admin.close().await;
}

/// #6128: `GET /api/leaderboard` with no standing: the caller lookup's 4 (as in
/// `ONE_ROW_READ_ROUND_TRIPS`), then `BEGIN` with the session statement, the standings select, `COMMIT`
/// and the release ping. Before #6128, 9: the read began as the viewer and every statement in it reads as
/// nobody, so the standings read sent the session statement again. R7862005: while the Bot API is live, one
/// more, the tokens' standings select (`bot_people_standings`); with no token on the ladder, the read of
/// their owners' usernames is skipped. R9581000: a read the server has kept costs the caller lookup alone.
const LEADERBOARD_ROUND_TRIPS: usize = 8 + if BOT_API_LIVE { 1 } else { 0 };
/// The caller lookup's alone.
const KEPT_LEADERBOARD_ROUND_TRIPS: usize = 4;

#[tokio::test]
async fn pins_the_leaderboard_read() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;

    // The first request opens the connection and prepares the statements. It reads the other ladder, whose
    // statements are the same, so the one measured below is not kept yet (R9581000).
    assert_eq!(get(&app, "/api/leaderboard", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(get(&app, "/api/leaderboard?ladder=random", &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, LEADERBOARD_ROUND_TRIPS);
    let ready = proxy.ready();
    assert_eq!(get(&app, "/api/leaderboard?ladder=random", &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, KEPT_LEADERBOARD_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// R10801000: the caller lookup's 4, then `BEGIN` with the session statement, the one select, `COMMIT` and
/// the release ping. Before, 9 for an unlisted caller's first page and 11 for a listed one's later page.
const BOARD_ROUND_TRIPS: usize = 8;
/// The caller lookup's alone.
const KEPT_BOARD_ROUND_TRIPS: usize = 4;

#[tokio::test]
async fn r10801000_pins_the_battlegrounds_leaderboard_read() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let open = async || {
        test_app_with(TestAppOptions {
            db: Some(Db::Pg(pool.clone(), super::test_only_engine_keys())),
            env: vec![("BATTLEGROUNDS".to_string(), "on".to_string())],
            ..TestAppOptions::default()
        })
        .await
    };
    // The first request opens the connection and prepares the statements, through an app of its own: asked
    // of the one measured, its answer would still be kept.
    let (warm, app) = (open().await, open().await);
    let (_, warm_token) = active_user(&admin, &warm).await;
    let (_, token) = active_user(&admin, &app).await;
    let path = "/api/battlegrounds/leaderboard";

    assert_eq!(get(&warm, path, &warm_token).await.0, 200);
    // An app's first request for an account costs more than the next; that one is not the board's.
    assert_eq!(get(&app, "/api/settings", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(get(&app, path, &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, BOARD_ROUND_TRIPS);
    let ready = proxy.ready();
    assert_eq!(get(&app, path, &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, KEPT_BOARD_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// `GET /api/auth/me`: one transaction for the caller lookup and the route: `BEGIN` with the session
/// statement, the profile select, one select of the series, consent, queue ticket, co-op match and bot's
/// game (R8982000, #6128), `COMMIT` and the release ping. Before #9580, 8: the route's read was a
/// transaction of its own.
const ME_ROUND_TRIPS: usize = 5;

#[tokio::test]
async fn pins_the_me_read() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;

    assert_eq!(get(&app, "/api/auth/me", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(get(&app, "/api/auth/me", &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, ME_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// A daily game `p1` holds the move of, written straight to the store.
async fn waiting_game(app: &Arc<jackioh_server::app::App>, p1: &str, p2: &str, now: i64) {
    use jackioh_engine::{PerPlayer, PlayerId};
    use jackioh_server::db::store::{DailyGameRow, MatchRow};
    use jackioh_shared::host::daily::{DailyBoard, DailyClock, DailyHold};

    let match_id = uuid::Uuid::new_v4().to_string();
    let deadline = now + 3 * MS_PER_DAY;
    let row: MatchRow = serde_json::from_value(serde_json::json!({
        "id": match_id,
        "seed": "seed-1",
        "players": [p1, p2],
        "decks": [[], []],
        "catalogVersion": "core-1",
        "status": "live",
        "createdAt": now,
        "finishedAt": null,
        "clocks": {
            "turnDeadline": now + 75_000,
            "promptDeadline": null,
            "graceDeadline": {"p1": null, "p2": null},
            "ceilingAt": now + 3_600_000,
        },
    }))
    .expect("a match row");
    let game = DailyGameRow {
        match_id: match_id.clone(),
        players: (p1.to_string(), p2.to_string()),
        mode: QueueMode::Bo1,
        per_move_days: 3,
        clock: DailyClock {
            per_move_days: 3,
            holds: vec![DailyHold { player: PlayerId::P1, key: "1:p1".to_string(), since: now, deadline }],
        },
        board: DailyBoard { turn: 1, life: PerPlayer::new(30, 28), seats_swapped: false, result: None },
        next_deadline_at: Some(deadline),
        seq: 0,
        created_at: now,
        ended_at: None,
    };
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.matches_create(&row).await.expect("the match row");
    tx.daily_games_create(&game).await.expect("the daily game");
    tx.commit().await.expect("commit");
}

/// `GET /daily-next` without credentials, as the site Worker asks it.
async fn next_due(app: &Arc<jackioh_server::app::App>) -> (u16, Value) {
    let request = axum::http::Request::builder()
        .method("GET")
        .uri("https://server.test/daily-next")
        .header("x-forwarded-for", "203.0.113.7")
        .body(Body::empty())
        .expect("a test request");
    let response = jackioh_server::app::router(app.clone())
        .oneshot(request)
        .await
        .unwrap_or_else(|error: std::convert::Infallible| match error {});
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.expect("a response body");
    let body =
        if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap_or(Value::Null) };
    (status, body)
}

/// #7248: `GET /daily-next` costs the same round trips with 2 and with 12 waiting accounts: the
/// notice settings, the profiles and the push devices go in one statement each.
#[tokio::test]
async fn next_due_round_trips_are_constant_in_the_waiting_accounts() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let now = app.daily.now();

    for _ in 0..2 {
        let (p1, _) = active_user(&admin, &app).await;
        let (p2, _) = active_user(&admin, &app).await;
        waiting_game(&app, &p1, &p2, now).await;
    }

    assert_eq!(next_due(&app).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(next_due(&app).await.0, 200);
    settle(&pool).await;
    let two = proxy.ready() - ready;

    for _ in 0..10 {
        let (p1, _) = active_user(&admin, &app).await;
        let (p2, _) = active_user(&admin, &app).await;
        waiting_game(&app, &p1, &p2, now).await;
    }
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(next_due(&app).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, two, "2 and 12 waiting pairs cost the same round trips");
    pool.close().await;
    admin.close().await;
}

/// `admin`, its puzzle tables empty: a leftover puzzle would change the counts.
async fn puzzles_admin(url: &str) -> PgPool {
    let admin = PgPool::connect(url).await.expect("the admin connection");
    sqlx::raw_sql(jackioh_server::db::kind::query_text(super::contract::TRUNCATE))
        .execute(&admin)
        .await
        .expect("truncate");
    super::contract::seed_cards(&admin).await;
    admin
}

async fn store_puzzle(app: &jackioh_server::app::App, row: &PuzzleRow) {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    assert!(tx.puzzles_insert(row).await.expect("the puzzle"), "{} was stored before", row.puzzle.id);
    tx.commit().await.expect("commit");
}

/// #9093: one solo Rush answer. Caller 4, run and puzzle 5, pick 5, record 11; 38 before.
const RUSH_ANSWER_ROUND_TRIPS: usize = 25;

#[tokio::test]
async fn pins_a_puzzle_rush_answer() {
    let Some(url) = database_url() else { return };
    let admin = puzzles_admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;
    for k in 0..4 {
        let mut puzzle = solved_puzzle(&format!("puzzle-{k:02}"), Tier::Easy);
        puzzle.rating = RushKind::Easy.aim(k);
        store_puzzle(&app, &PuzzleRow::generated(puzzle, "test-seed", 1)).await;
    }

    let (status, run) = post(&app, "/api/puzzles/rush", &token, serde_json::json!({ "rush": "easy" })).await;
    assert_eq!(status, 200, "{run}");
    let path = format!("/api/puzzles/rush/{}/submit", run["id"].as_str().expect("a run id"));
    // Two strikes leave the run open; the first prepares the statements.
    let (status, first) = post(&app, &path, &token, serde_json::json!({ "k": 0, "log": [] })).await;
    assert_eq!(status, 200, "{first}");
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, second) = post(&app, &path, &token, serde_json::json!({ "k": 1, "log": [] })).await;
    assert_eq!(status, 200, "{second}");
    settle(&pool).await;
    assert_eq!((second["strikes"].as_i64(), second["finishedAt"].clone()), (Some(2), Value::Null));
    assert!(second["puzzle"]["id"].is_string(), "the next puzzle: {second}");
    assert_eq!(proxy.ready() - ready, RUSH_ANSWER_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// The puzzles a stored battle lists: one more than the measured answer serves.
const BATTLE_LIST: usize = 4;

/// A friend battle of `players` that is on, each run holding the list's first puzzle, written straight to the
/// store: a challenge waits out its countdown on the real clock. The battle's id and each player's run id.
async fn running_battle(app: &jackioh_server::app::App, players: [&str; 2]) -> (String, [String; 2]) {
    let mut listed = Vec::new();
    for k in 0..BATTLE_LIST {
        let id = format!("puzzle-{k:02}");
        store_puzzle(app, &PuzzleRow::generated(solved_puzzle(&id, Tier::Easy), "test-seed", 1)).await;
        listed.push(id);
    }
    let seed = uuid::Uuid::new_v4().to_string();
    let starts_at = jackioh_server::app::now_ms() - 1;
    let battle = Battle {
        id: uuid::Uuid::new_v4().to_string(),
        kind: BattleKind::Friend,
        seed: seed.clone(),
        puzzles: listed,
        starts_at,
        deadline: starts_at + MS_PER_DAY,
        a: Some(players[0].to_string()),
        b: Rival::Player(Some(players[1].to_string())),
        settled_at: None,
        winner: None,
        a_move: None,
        b_move: None,
    };
    let runs = players.map(|player| RushRun {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id: player.to_string(),
        rush: RushKind::Mixed,
        battle: Some(battle.id.clone()),
        seed: seed.clone(),
        started_at: battle.starts_at,
        deadline: battle.deadline,
        puzzles: vec![battle.puzzles[0].clone()],
        served_at: battle.starts_at,
        score: 0,
        strikes: 0,
        last_solve_at: None,
        finished_at: None,
    });
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.battles_insert(&battle).await.expect("the battle");
    for run in &runs {
        tx.rush_insert(run).await.expect("a run");
    }
    tx.commit().await.expect("commit");
    (battle.id, runs.map(|run| run.id))
}

/// #9568: one score check of a running Rush battle: the caller lookup's 4, then `BEGIN` with the session
/// statement, the battle, its runs, the two names, `COMMIT` and the release ping. 13 before, the names in a
/// transaction of their own.
const RUSH_BATTLE_READ_ROUND_TRIPS: usize = 10;

#[tokio::test]
async fn pins_a_rush_battle_score_check() {
    let Some(url) = database_url() else { return };
    let admin = puzzles_admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (me, token) = active_user(&admin, &app).await;
    let (other, _) = active_user(&admin, &app).await;
    let (_, outsider) = active_user(&admin, &app).await;
    let (battle, _) = running_battle(&app, [&me, &other]).await;
    let path = format!("/api/puzzles/battles/{battle}");

    assert_eq!(get(&app, &path, &token).await.0, 200);
    assert_eq!(get(&app, &path, &outsider).await.0, 404);
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, body) = get(&app, &path, &token).await;
    assert_eq!(status, 200, "{body}");
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, RUSH_BATTLE_READ_ROUND_TRIPS);
    assert_eq!(body["state"], "playing", "{body}");
    assert!(body["you"]["name"].is_string() && body["opponent"]["name"].is_string(), "{body}");

    // Someone not in it is refused one round trip short of that: no name is read for them.
    let ready = proxy.ready();
    assert_eq!(get(&app, &path, &outsider).await.0, 404);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, RUSH_BATTLE_READ_ROUND_TRIPS - 1);
    pool.close().await;
    admin.close().await;
}

/// #9568: one battle answer: the caller, the run and its puzzle and the record as in `RUSH_ANSWER_ROUND_TRIPS`,
/// and the next puzzle's one transaction. 28 before, the battle and the puzzle each in one of their own.
const RUSH_BATTLE_ANSWER_ROUND_TRIPS: usize = 25;

#[tokio::test]
async fn pins_a_rush_battle_answer() {
    let Some(url) = database_url() else { return };
    let admin = puzzles_admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (me, token) = active_user(&admin, &app).await;
    let (other, _) = active_user(&admin, &app).await;
    let (_, [run, _]) = running_battle(&app, [&me, &other]).await;
    let path = format!("/api/puzzles/rush/{run}/submit");

    // Two strikes leave the run open; the first prepares the statements.
    let (status, first) = post(&app, &path, &token, serde_json::json!({ "k": 0, "log": [] })).await;
    assert_eq!(status, 200, "{first}");
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, second) = post(&app, &path, &token, serde_json::json!({ "k": 1, "log": [] })).await;
    assert_eq!(status, 200, "{second}");
    settle(&pool).await;
    assert_eq!((second["strikes"].as_i64(), second["finishedAt"].clone()), (Some(2), Value::Null));
    assert_eq!(second["puzzle"]["id"], "puzzle-02", "the list's third: {second}");
    assert_eq!(proxy.ready() - ready, RUSH_BATTLE_ANSWER_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// #9093: `GET /api/puzzles/next`, 17 before: the serve check opened a transaction to change nothing.
/// #9414: 14 before the rating read opened as nobody.
const NEXT_PUZZLE_ROUND_TRIPS: usize = 13;

#[tokio::test]
async fn pins_the_next_puzzle_read() {
    let Some(url) = database_url() else { return };
    let admin = puzzles_admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;
    // Within `PUZZLE_PICK_SPREAD` of a new player, at the Easy band's top.
    let mut puzzle = solved_puzzle("puzzle-next", Tier::Easy);
    puzzle.rating = band(Tier::Easy).1;
    store_puzzle(&app, &PuzzleRow::generated(puzzle, "test-seed", 1)).await;

    let (status, body) = get(&app, "/api/puzzles/next?tier=easy", &token).await;
    assert_eq!(status, 200, "{body}");
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(get(&app, "/api/puzzles/next?tier=easy", &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, NEXT_PUZZLE_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// #9093: `GET /api/puzzles/daily` with its three puzzles, 22 before: 3 more for each serve check.
/// #9414: 13 before the attempts read opened as nobody.
const DAILY_PUZZLES_ROUND_TRIPS: usize = 12;

#[tokio::test]
async fn pins_the_daily_puzzles_read() {
    let Some(url) = database_url() else { return };
    let admin = puzzles_admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;
    // A past day: nothing is made, and midnight changes nothing.
    let day = "2026-01-05";
    for tier in [Tier::Easy, Tier::Medium, Tier::Hard] {
        let mut row = PuzzleRow::generated(solved_puzzle(&format!("puzzle-{tier:?}"), tier), "test-seed", 1);
        row.kind = PuzzleKind::Daily;
        row.day = Some(day.to_string());
        row.daily_tier = Some(tier);
        store_puzzle(&app, &row).await;
    }
    let path = format!("/api/puzzles/daily?day={day}");

    let (status, body) = get(&app, &path, &token).await;
    assert_eq!(status, 200, "{body}");
    assert!((0..3).all(|slot| body["puzzles"][slot]["puzzle"]["id"].is_string()), "{body}");
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(get(&app, &path, &token).await.0, 200);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, DAILY_PUZZLES_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// #9414: `GET /api/notifications` with one row that names an actor, 11 before.
const NOTIFICATIONS_ROUND_TRIPS: usize = 10;

#[tokio::test]
async fn pins_the_notifications_read() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (me, token) = active_user(&admin, &app).await;
    let (friend, _) = active_user(&admin, &app).await;
    let new = NewNotification {
        profile_id: me,
        kind: NotificationKind::FriendAccepted,
        actor_id: Some(friend),
        subject: None,
        payload: serde_json::json!({}),
        created_at: app.daily.now(),
        read: false,
    };
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.notifications_add(&new, NOTIFICATIONS_KEEP).await.expect("the notification");
    tx.commit().await.expect("commit");

    assert_eq!(get(&app, "/api/notifications", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, body) = get(&app, "/api/notifications", &token).await;
    assert_eq!(status, 200, "{body}");
    assert!(body["notifications"][0]["actor"].is_object(), "the actor is named: {body}");
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, NOTIFICATIONS_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// `GET /api/social` with one open challenge to the caller, 19 before #9414 and 17 before #9532.
const SOCIAL_ROUND_TRIPS: usize = 16;

#[tokio::test]
async fn pins_the_social_read_with_an_open_challenge() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (me, token) = active_user(&admin, &app).await;
    let (friend, _) = active_user(&admin, &app).await;
    // The route reads the real clock.
    let since_epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("now");
    let now = i64::try_from(since_epoch.as_millis()).expect("epoch ms");
    let challenge = ChallengeRow {
        id: uuid::Uuid::new_v4().to_string(),
        from_profile: friend,
        to_profile: me,
        room_code: "ABC234".to_string(),
        mode: QueueMode::Bo1,
        created_at: now,
        expires_at: now + MS_PER_DAY,
        state: ChallengeState::Open,
    };
    let mut tx = app.db.begin(None).await.expect("a transaction");
    assert!(tx.challenges_create(&challenge, now).await.expect("the challenge"));
    tx.commit().await.expect("commit");

    assert_eq!(get(&app, "/api/social", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, body) = get(&app, "/api/social", &token).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["incoming"].as_array().map(Vec::len), Some(1), "{body}");
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, SOCIAL_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// #9532: `GET /api/social` with no unread message and no open challenge, 16 before.
const QUIET_SOCIAL_ROUND_TRIPS: usize = 14;

#[tokio::test]
async fn pins_the_social_read_of_a_quiet_account() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;

    assert_eq!(get(&app, "/api/social", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, body) = get(&app, "/api/social", &token).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["incoming"], serde_json::json!([]), "{body}");
    assert_eq!(body["outgoing"], serde_json::json!([]), "{body}");
    assert_eq!(body["unread"], serde_json::json!({}), "{body}");
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, QUIET_SOCIAL_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

#[tokio::test]
async fn pins_a_two_method_transaction() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (profile_id, _) = active_user(&admin, &app).await;

    let mut counted = Vec::new();
    for _ in 0..2 {
        settle(&pool).await;
        let ready = proxy.ready();
        let mut tx = app.db.begin(Some(&profile_id)).await.expect("begin");
        tx.profiles_get_by_id(&profile_id).await.expect("profiles_get_by_id");
        tx.player_settings_get(&profile_id).await.expect("player_settings_get");
        tx.commit().await.expect("commit");
        settle(&pool).await;
        counted.push(proxy.ready() - ready);
    }
    assert_eq!(counted[1], TWO_METHOD_ROUND_TRIPS);
    assert_eq!(proxy.opened(), 1);
    pool.close().await;
    admin.close().await;
}

#[tokio::test]
async fn pings_a_connection_idle_past_the_threshold_and_not_one_checked_out_at_once() {
    let Some(url) = database_url() else { return };
    let proxy = Proxy::start(&url).await;
    let threshold = Duration::from_millis(TEST_PING_AFTER_IDLE_MS);
    let pool = pg::pool_options(1, threshold).connect_lazy_with(proxy.options(&url));
    drop(pool.acquire().await.expect("open the connection"));
    settle(&pool).await;

    let ready = proxy.ready();
    let conn = pool.acquire().await.expect("checked out at once");
    assert_eq!(proxy.ready() - ready, 0, "a connection idle under the threshold is not pinged");
    drop(conn);
    settle(&pool).await;

    tokio::time::sleep(threshold * 2).await;
    let ready = proxy.ready();
    let conn = pool.acquire().await.expect("checked out after idling");
    assert_eq!(proxy.ready() - ready, 1, "a connection idle past the threshold is pinged");
    drop(conn);
    settle(&pool).await;
    assert_eq!(proxy.opened(), 1, "the same connection throughout");
    pool.close().await;
}

#[tokio::test]
async fn the_heartbeat_pings_each_warm_connection_and_keeps_it() {
    let Some(url) = database_url() else { return };
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    drop(pool.acquire().await.expect("open the connection"));
    settle(&pool).await;

    let (ready, opened) = (proxy.ready(), proxy.opened());
    assert_eq!(pg::heartbeat_tick(&pool).await, 1);
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, 2);
    assert_eq!(proxy.opened() - opened, 0);
    assert_eq!(pool.size(), 1);
    pool.close().await;
}

#[tokio::test]
async fn the_databases_delay_is_read_off_an_idle_connection() {
    let Some(url) = database_url() else { return };
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    assert_eq!(pg::round_trip(&pool).await, None, "nothing is idle in a pool never used");
    drop(pool.acquire().await.expect("open the connection"));
    settle(&pool).await;

    let ready = proxy.ready();
    assert!(pg::round_trip(&pool).await.is_some_and(|median| !median.is_zero()));
    settle(&pool).await;
    assert!(proxy.ready() - ready >= POOL_ROUND_TRIP_PINGS);
    assert_eq!(proxy.opened(), 1);
    pool.close().await;
}

#[tokio::test]
async fn the_heartbeat_leaves_a_pool_above_its_warm_size_alone() {
    let Some(url) = database_url() else { return };
    let pool = pg::pool_options(3, ping_after_idle())
        .connect_lazy_with(PgConnectOptions::from_str(&url).expect("DATABASE_URL parses"));
    let mut held = Vec::new();
    for _ in 0..3 {
        held.push(pool.acquire().await.expect("a connection"));
    }
    drop(held);
    settle(&pool).await;
    assert_eq!(pg::heartbeat_tick(&pool).await, 0);
    assert_eq!(pool.size(), 3);
    pool.close().await;
}

#[tokio::test]
async fn a_ban_applies_to_the_next_request() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let pool = pg::pool_options(1, ping_after_idle())
        .connect_lazy_with(PgConnectOptions::from_str(&url).expect("DATABASE_URL parses"));
    let app = app_over(&pool).await;
    let (id, token) = active_user(&admin, &app).await;
    assert_eq!(get(&app, "/api/settings", &token).await.0, 200);

    sqlx::query("update public.profiles set status = 'banned' where id = $1::uuid")
        .bind(&id)
        .execute(&admin)
        .await
        .expect("ban the profile");
    let (status, body) = get(&app, "/api/settings", &token).await;
    assert_eq!(status, 403);
    assert_eq!(body["error"]["code"], "account_banned");
    pool.close().await;
    admin.close().await;
}

/// A login role that is no member of `service_role`, so `pg::begin`'s session statement fails for it,
/// and the statement that makes it once per cluster (the shards' databases share their roles). On Amplify
/// it switches to no role, so there it fails in a database of the case's own where nobody may set a setting.
const OUTSIDER_ROLE: &str = "store_probe_outsider";
const OUTSIDER_PASSWORD: &str = "outsider";
const OUTSIDER_SETUP: &str = "do $$ begin
  if not exists (select from pg_roles where rolname = 'store_probe_outsider') then
    create role store_probe_outsider login password 'outsider';
  end if;
end $$";

/// `pg::begin` sends its session statement and `BEGIN` as one message; a failed session statement
/// must leave the connection outside any transaction, since sqlx then neither rolls it back nor
/// closes it, and hands it to the next request.
#[tokio::test]
async fn a_begin_whose_session_statement_fails_leaves_its_connection_out_of_any_transaction() {
    let Some(url) = database_url() else { return };
    super::as_superuser(&url, OUTSIDER_SETUP.to_string()).await;
    let mut options = PgConnectOptions::from_str(&url)
        .expect("DATABASE_URL parses")
        .username(OUTSIDER_ROLE)
        .password(OUTSIDER_PASSWORD);
    let own_database = format!("jackioh_outsider_{}", std::process::id());
    if super::on_amplify() {
        super::as_superuser(&url, format!("create database {own_database}")).await;
        let superuser = PgConnectOptions::from_str(&super::superuser_url(&url))
            .expect("DATABASE_SUPERUSER_URL parses")
            .database(&own_database);
        let superuser = PgPool::connect_with(superuser).await.expect("the case's own database");
        sqlx::raw_sql("revoke execute on function pg_catalog.set_config(text, text, boolean) from public")
            .execute(&superuser)
            .await
            .expect("nobody may set a setting there");
        superuser.close().await;
        options = options.database(&own_database);
    }
    let pool = pg::pool_options(1, ping_after_idle()).connect_lazy_with(options);
    let backend = |row: &sqlx::postgres::PgRow| row.try_get::<i32, _>("pid").expect("pid");
    let before =
        sqlx::query("select pg_backend_pid() as pid").fetch_one(&pool).await.expect("the outsider connects");
    let before = backend(&before);
    settle(&pool).await;

    let subject = uuid::Uuid::new_v4().to_string();
    let Err(error) = Db::Pg(pool.clone(), super::test_only_engine_keys()).begin(Some(&subject)).await else {
        panic!("the outsider's session statement cannot succeed");
    };
    assert!(error.to_string().contains("permission denied"), "{error}");
    settle(&pool).await;

    // The same connection answers, outside any transaction (a local setting from one statement is
    // gone by the next).
    sqlx::raw_sql("set local jackioh.probe_left_open = 'open'")
        .execute(&pool)
        .await
        .expect("the connection is not left in a failed transaction");
    let after = sqlx::query(
        "select pg_backend_pid() as pid, \
         coalesce(current_setting('jackioh.probe_left_open', true), '') as left_open",
    )
    .fetch_one(&pool)
    .await
    .expect("the connection still answers");
    assert_eq!(backend(&after), before, "the same connection");
    assert_eq!(
        after.try_get::<String, _>("left_open").expect("left_open"),
        "",
        "no transaction was left open on it"
    );
    pool.close().await;
    if super::on_amplify() {
        super::as_superuser(&url, format!("drop database {own_database} with (force)")).await;
    }
}

async fn post(app: &Arc<jackioh_server::app::App>, path: &str, token: &str, body: Value) -> (u16, Value) {
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(format!("https://server.test{path}"))
        .header("x-forwarded-for", "203.0.113.7")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("a test request");
    let response = jackioh_server::app::router(app.clone())
        .oneshot(request)
        .await
        .unwrap_or_else(|error: std::convert::Infallible| match error {});
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.expect("a response body");
    let body =
        if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap_or(Value::Null) };
    (status, body)
}

/// `GET /api/daily` with one running game and nothing overdue: the caller lookup, then one
/// transaction for the games, invites, portraits and names. Before #9314, 21: the running games
/// were read in two more transactions first, to settle any overdue one and to count them.
const DAILY_LIST_ROUND_TRIPS: usize = 13;

#[tokio::test]
async fn pins_the_daily_list_read() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (p1, token) = active_user(&admin, &app).await;
    let (p2, _) = active_user(&admin, &app).await;
    waiting_game(&app, &p1, &p2, app.daily.now()).await;

    assert_eq!(get(&app, "/api/daily", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, list) = get(&app, "/api/daily", &token).await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, DAILY_LIST_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// `GET /api/lobbies`: the caller lookup, then `BEGIN` with the session statement, the lobbies select,
/// `COMMIT` and the release ping. 9 before #9429, whose `one_tx!` began as nobody and then stamped the
/// caller.
const LOBBIES_ROUND_TRIPS: usize = 8;

#[tokio::test]
async fn pins_the_lobbies_read() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (_, token) = active_user(&admin, &app).await;
    let (status, made) =
        post(&app, "/api/lobbies", &token, serde_json::json!({ "format": "duel", "mode": "random" })).await;
    assert_eq!(status, 201, "{made}");

    assert_eq!(get(&app, "/api/lobbies", &token).await.0, 200);
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, held) = get(&app, "/api/lobbies", &token).await;
    assert_eq!(status, 200, "{held}");
    assert_eq!(held["lobbies"][0]["code"], made["code"], "{held}");
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, LOBBIES_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// A daily board's read in all, the mark behind its answer included. 20 before #9414.
const DAILY_READ_ROUND_TRIPS: usize = 19;

/// Those before the answer: 14, and the ping a returned connection takes, on either side.
const DAILY_READ_ANSWERED_BY: usize = 15;

/// The first player's mulligan in all, what it tells included. 42 before #9414, 39 before #9531 (R9531000):
/// it passes the move to nobody, so no notifier decision follows it.
const DAILY_MOVE_ROUND_TRIPS: usize = 25;

/// Those before the answer: 20, and the ping likewise.
const DAILY_MOVE_ANSWERED_BY: usize = 21;

#[tokio::test]
async fn r8852000_pins_a_daily_read_and_a_daily_move() {
    let Some(url) = database_url() else { return };
    jackioh_cards::register_all();
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = pg::pool_options(1, ping_after_idle()).connect_lazy_with(proxy.options(&url));
    let app = app_over(&pool).await;
    // The first game prepares every statement, uncounted.
    let mut counted = ((0, 0), (0, 0));
    for _ in 0..2 {
        let (_, one) = active_user(&admin, &app).await;
        let (_, two) = active_user(&admin, &app).await;
        let seek = serde_json::json!({ "mode": "random", "perMoveDays": 3 });
        assert_eq!(post(&app, "/api/daily/seeks", &one, seek.clone()).await.0, 201);
        let (status, body) = post(&app, "/api/daily/seeks", &two, seek).await;
        assert_eq!(status, 201, "{body}");
        let game = format!("/api/daily/games/{}", body["matchId"].as_str().expect("paired at once"));
        get(&app, &game, &one).await;
        idle(&app, &pool).await;

        let at = proxy.ready();
        let (status, read) = get(&app, &game, &one).await;
        let answered = proxy.ready() - at;
        assert_eq!(status, 200, "{read}");
        idle(&app, &pool).await;
        counted.0 = (answered, proxy.ready() - at);

        let keep: Vec<Value> = read["view"]["you"]["hand"]
            .as_array()
            .expect("a hand")
            .iter()
            .map(|card| card["instanceId"].clone())
            .collect();
        let action = serde_json::json!({
            "after": read["seq"], "nonce": "keep", "action": { "type": "mulligan", "keep": keep },
        });
        let at = proxy.ready();
        let (status, body) = post(&app, &format!("{game}/actions"), &one, action).await;
        let answered = proxy.ready() - at;
        assert_eq!(status, 200, "{body}");
        idle(&app, &pool).await;
        counted.1 = (answered, proxy.ready() - at);
    }
    let ((read_by, read), (move_by, whole_move)) = counted;
    assert_eq!((read, whole_move), (DAILY_READ_ROUND_TRIPS, DAILY_MOVE_ROUND_TRIPS), "a read, a move");
    assert!(read_by <= DAILY_READ_ANSWERED_BY, "a read answered after {read_by}");
    assert!(move_by <= DAILY_MOVE_ANSWERED_BY, "a move answered after {move_by}");
}

/// `POST /api/chat/:friendId` in all with the friend's tab closed: the caller lookup, then the send's own
/// transaction.
const CHAT_SEND_ROUND_TRIPS: usize = 11;

/// The same with the friend's tab open, the `social` read behind the answer included. 23 before #9532.
const CHAT_SEND_TOLD_ROUND_TRIPS: usize = 22;

/// Those before the answer, the tab open or not: 10, and the ping a returned connection takes, on either
/// side. 22 with the tab open before R9530000, which read the friend's `social` frame before answering.
const CHAT_SEND_ANSWERED_BY: usize = 11;

#[tokio::test]
async fn r9530000_pins_a_chat_message_whether_or_not_the_friend_is_online() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (me, token) = active_user(&admin, &app).await;
    let (friend, friend_token) = active_user(&admin, &app).await;
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.friends_make(&me, &friend, 1).await.expect("the friendship");
    tx.commit().await.expect("commit");
    let path = format!("/api/chat/{friend}");

    let mut tab = None;
    let mut counted = [(0, 0); 2];
    for (online, counted) in counted.iter_mut().enumerate() {
        if online == 1 {
            let (socket, frames) = Socket::channel();
            let live = jackioh_server::social::live::serve(&app, &socket, Some(friend_token.clone())).await;
            tab = Some((live.expect("the friend's tab"), frames));
        }
        // The first message prepares every statement, uncounted.
        for _ in 0..2 {
            app.social.live.idle().await;
            settle(&pool).await;
            let at = proxy.ready();
            let (status, body) = post(&app, &path, &token, serde_json::json!({ "body": "hi" })).await;
            let answered = proxy.ready() - at;
            assert_eq!(status, 201, "{body}");
            app.social.live.idle().await;
            settle(&pool).await;
            *counted = (answered, proxy.ready() - at);
        }
    }
    let [(offline_by, offline), (online_by, online)] = counted;
    assert_eq!((offline, online), (CHAT_SEND_ROUND_TRIPS, CHAT_SEND_TOLD_ROUND_TRIPS), "offline, online");
    assert!(offline_by <= CHAT_SEND_ANSWERED_BY, "offline, answered after {offline_by}");
    assert!(online_by <= CHAT_SEND_ANSWERED_BY, "online, answered after {online_by}");
    drop(tab);
    pool.close().await;
    admin.close().await;
}

/// Actions sent at most while looking for the card plays `r9531000_pins_a_mid_turn_play` counts.
const MID_TURN_SEARCH_ACTIONS: usize = 60;

/// A card played in the middle of a turn in all, what is queued behind its answer included. 39 before
/// #9531 (R9531000), which decided for both players after it. No social socket is open here, so neither
/// number counts a `social` frame's reads.
const DAILY_MID_TURN_PLAY_ROUND_TRIPS: usize = 25;

#[tokio::test]
async fn r9531000_pins_a_mid_turn_play() {
    let Some(url) = database_url() else { return };
    jackioh_cards::register_all();
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = pg::pool_options(1, ping_after_idle()).connect_lazy_with(proxy.options(&url));
    let app = app_over(&pool).await;
    let (_, one) = active_user(&admin, &app).await;
    let (_, two) = active_user(&admin, &app).await;
    let seek = serde_json::json!({ "mode": "random", "perMoveDays": 3 });
    assert_eq!(post(&app, "/api/daily/seeks", &one, seek.clone()).await.0, 201);
    let (status, body) = post(&app, "/api/daily/seeks", &two, seek).await;
    assert_eq!(status, 201, "{body}");
    let game = format!("/api/daily/games/{}", body["matchId"].as_str().expect("paired at once"));

    // The decks are dealt at random, so turns are played out until a card can be: the first such play
    // prepares its statements, the second is counted.
    let mut plays = 0;
    let mut counted = None;
    for step in 0..MID_TURN_SEARCH_ACTIONS {
        let mut holder = None;
        for token in [&one, &two] {
            let (status, read) = get(&app, &game, token).await;
            assert_eq!(status, 200, "{read}");
            if read["hasMove"] == true {
                holder = Some((token, read));
                break;
            }
        }
        idle(&app, &pool).await;
        let (token, read) = holder.expect("a running game waits on a player");
        let legal = read["legal"].as_array().expect("legal actions");
        let of = |kind: &str| legal.iter().find(|action| action["type"] == kind);
        let action = if of("mulligan").is_some() {
            let keep: Vec<Value> = read["view"]["you"]["hand"]
                .as_array()
                .expect("a hand")
                .iter()
                .map(|card| card["instanceId"].clone())
                .collect();
            serde_json::json!({ "type": "mulligan", "keep": keep })
        } else {
            of("play")
                .or_else(|| of("endTurn"))
                .or_else(|| {
                    let never = ["concede", "offerDraw", "setAutoEndTurn"];
                    legal.iter().find(|action| never.iter().all(|kind| action["type"] != *kind))
                })
                .expect("an action to send")
                .clone()
        };
        let played = action["type"] == "play";
        let send = serde_json::json!({ "after": read["seq"], "nonce": format!("n{step}"), "action": action });
        let at = proxy.ready();
        let (status, after) = post(&app, &format!("{game}/actions"), token, send).await;
        assert_eq!(status, 200, "{after}");
        idle(&app, &pool).await;
        if played && after["holds"] == read["holds"] {
            plays += 1;
            if plays == 2 {
                counted = Some(proxy.ready() - at);
                break;
            }
        }
    }
    let counted = counted.expect("two card plays that passed nothing");
    assert_eq!(counted, DAILY_MID_TURN_PLAY_ROUND_TRIPS, "a mid-turn play");
}

/// Nothing is left behind an answer, and its connections are back.
async fn idle(app: &Arc<jackioh_server::app::App>, pool: &PgPool) {
    app.daily.told.idle().await;
    app.daily.notifier.idle().await;
    settle(pool).await;
}

/// #9489: `POST /api/packs/buy` costs the same round trips however many packs it buys: they go in one
/// batched grant and one read answers the count held. Before #9489, 3 more for each pack.
const PACK_BUY_ROUND_TRIPS: usize = 12;

#[tokio::test]
async fn pins_a_pack_buy_whatever_its_count() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (profile_id, token) = active_user(&admin, &app).await;
    // Two priming buys, then the counted ones: the first buy inserts the inventory row and the second
    // updates it, and each prepares statements.
    let counts = [1, 1, 1, 2, PACKS_BUY_MAX];
    let mut tx = app.db.begin(Some(&profile_id)).await.expect("a transaction");
    tx.economy_jlore_grant(&JloreGrant {
        profile_id: profile_id.clone(),
        delta: i64::from(PACK_PRICE_JLORE) * counts.iter().sum::<usize>() as i64,
        reason: JloreReason::Game,
        reference: None,
        dev: false,
        at: jackioh_server::app::now_ms(),
    })
    .await
    .expect("the grant")
    .expect("a grant the wallet takes");
    tx.commit().await.expect("commit");

    let mut held = 0;
    let mut costs = Vec::new();
    for count in counts {
        settle(&pool).await;
        let ready = proxy.ready();
        let body = serde_json::json!({ "pack": "Core", "count": count });
        let (status, bought) = post(&app, "/api/packs/buy", &token, body).await;
        assert_eq!(status, 200, "{bought}");
        held += count;
        assert_eq!(bought["unopened"].as_u64(), Some(held as u64), "{bought}");
        settle(&pool).await;
        costs.push(proxy.ready() - ready);
    }
    assert_eq!(costs[2..], [PACK_BUY_ROUND_TRIPS; 3], "buys of 1, 2 and {PACKS_BUY_MAX} packs");
    pool.close().await;
    admin.close().await;
}

/// #9579: a ranked match's result, saved through `record_result`: the season, the two players' locks, the
/// ladder's cut and its counts, both ratings and season rows, the result, both payouts and the match's end. 90
/// before #9579, which read the whole ladder under one lock for the site; the counts are one of the two more.
/// Then 92, until the fold's read of the match's mode served its record too: this match has none, so it files none
/// and opens no transaction to.
const RANKED_RESULT_ROUND_TRIPS: usize = 89;

/// The placed rows a larger ladder has.
const LARGER_LADDER_ROWS: usize = 40;

#[tokio::test]
async fn pins_a_ranked_result() {
    use jackioh_engine::{GameOverReason, PlayerId, Winner};
    use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
    use jackioh_server::api::ranked::{SeasonDeps, build_season_id, open_season};
    use jackioh_server::api::results::record_result;
    use jackioh_server::db::store::{MatchRow, MatchSeat};
    use jackioh_server::ranked::ladder::fresh_rank;

    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    open_season(&app).await.expect("the season opens");

    let decks = super::real_decks();
    // The first result prepares the statements. Each pair is new, so every payout is a first game's.
    let mut costs = Vec::new();
    for ladder_rows in [0, 0, LARGER_LADDER_ROWS] {
        for _ in 0..ladder_rows {
            let (profile_id, _) = active_user(&admin, &app).await;
            let mut rank = fresh_rank(&build_season_id(&SeasonDeps::current()), &profile_id, 0);
            rank.games = 10;
            rank.ladder = Some(10);
            let mut tx = app.db.begin(None).await.expect("a transaction");
            tx.ranked_put_rank(&rank).await.expect("a season row");
            tx.commit().await.expect("commit");
        }
        // Seated in id order, the order of their locks: each change of subject is a round trip.
        let (one, _) = active_user(&admin, &app).await;
        let (two, _) = active_user(&admin, &app).await;
        let (one, two) = if one < two { (one, two) } else { (two, one) };
        let now = jackioh_server::app::now_ms();
        let row: MatchRow = serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4().to_string(),
            "seed": "seed-1",
            "players": [one, two],
            "decks": [decks.0, decks.1],
            "catalogVersion": app.catalog.version,
            "ranked": true,
            "status": "live",
            "createdAt": now,
            "finishedAt": null,
            "clocks": {
                "turnDeadline": null,
                "promptDeadline": null,
                "graceDeadline": {"p1": null, "p2": null},
                "ceilingAt": now,
            },
        }))
        .expect("a match row");
        let mut tx = app.db.begin(None).await.expect("a transaction");
        tx.matches_create(&row).await.expect("a match");
        for profile_id in [&one, &two] {
            // No quest arrives, so none adds a write.
            tx.economy_quests_set_next_due(profile_id, Some(now + MS_PER_DAY)).await.expect("no quest");
        }
        tx.commit().await.expect("commit");
        let seat = |profile_id: &str, player: PlayerId| MatchSeat {
            profile_id: profile_id.to_string(),
            player,
            deck: Vec::new(),
            portrait: None,
            deck_slots: None,
        };
        let input = RecordResultInput {
            match_id: row.id.clone(),
            seats: (seat(&one, PlayerId::P1), seat(&two, PlayerId::P2)),
            outcome: TerminalOutcome { winner: Winner::P1, reason: GameOverReason::Concede },
            turns: 7,
            at: now,
            last_boards: None,
            final_hash: None,
            conduct: Vec::new(),
        };
        settle(&pool).await;
        let ready = proxy.ready();
        let saved = record_result(&app, input).await.expect("the result saves");
        settle(&pool).await;
        assert!(saved.rating_after.0 > saved.rating_before.0, "premise: the result is rated");
        costs.push(proxy.ready() - ready);
    }
    assert_eq!(costs[1..], [RANKED_RESULT_ROUND_TRIPS; 2], "an empty ladder and one of {LARGER_LADDER_ROWS}");
    pool.close().await;
    admin.close().await;
}

/// The transaction that ends a ranked Battlegrounds game, all that its last players wait for before their places (#10009).
/// Its game in the public statistics' `BG_STATS_PUBLISH_GAMES`th is two more: what they show is read and written.
const BATTLEGROUNDS_END_ROUND_TRIPS: usize = 12;
/// A phase's save, which everyone waits for: `BEGIN` with the session statement, the game with its seats, `COMMIT`.
const BATTLEGROUNDS_SAVE_ROUND_TRIPS: usize = 3;
/// A start, its connection's release among them. Seven of them read what the people wear in one transaction of its own,
/// however many people there are (R9962000).
const BATTLEGROUNDS_START_ROUND_TRIPS: usize = 17;

#[tokio::test]
async fn pins_a_ranked_battlegrounds_end_whatever_its_seats_cards_and_rounds() {
    use jackioh_run::battlegrounds::{BgCardCount, BgFinish, BgSeatRecord, BgStatKind};
    use jackioh_server::battlegrounds::records::{RankedEnd, end_ranked};
    use jackioh_server::battlegrounds::store::{BgGameRow, BgSave, BgSeatRow};
    use jackioh_server::config::BG_STATS_PUBLISH_GAMES;

    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let patch = format!("v-{}", uuid::Uuid::new_v4());
    let mut accounts = Vec::new();
    for _ in 0..24 {
        accounts.push(active_user(&admin, &app).await.0);
    }

    // Two sets of people. The first game prepares the statements, and the last two are the ones that are published.
    let shapes = [
        (0, 8, 9, 9),
        (0, 8, 9, 9),
        (8, 8, 1, 1),
        (8, 8, 300, 40),
        (0, 1, 60, 12),
        (0, 8, 60, 12),
        (0, 8, 60, 12),
    ];
    let mut saves = Vec::new();
    let mut ends = Vec::new();
    for (n, (first, people, cards, rounds)) in shapes.into_iter().enumerate() {
        let id = uuid::Uuid::new_v4().to_string();
        let now = jackioh_server::app::now_ms();
        let seats: Vec<BgSeatRow> = (0..8)
            .map(|seat| {
                let person = seat < people;
                BgSeatRow {
                    profile_id: person.then(|| accounts[first + seat].clone()),
                    bot: !person,
                    bot_profile_id: (!person).then(|| accounts[16 + seat].clone()),
                    ..BgSeatRow::default()
                }
            })
            .collect();
        let count = |n: usize| BgCardCount {
            kind: BgStatKind::Unit,
            id: format!("unit-{n}"),
            used: true,
            offers: 2,
            picks: 1,
        };
        let records: Vec<BgSeatRecord> = (1..=8)
            .map(|place| BgSeatRecord {
                place,
                rounds,
                by_bot: false,
                hero: Some(format!("hero-{place}")),
                finish: BgFinish::default(),
                counts: (0..cards).map(count).collect(),
            })
            .collect();
        let row = BgGameRow {
            id: id.clone(),
            version: 1,
            content_version: "v".to_string(),
            state: Some("{}".to_string()),
            created_at: now,
            saved_at: now,
            ended_at: None,
            voided: false,
            ranked: true,
            seats: seats.clone(),
        };
        let placed = |over: bool| {
            let at = |(seat, record): (&BgSeatRow, &BgSeatRecord)| BgSeatRow {
                hero: record.hero.clone(),
                place: over.then_some(record.place),
                over,
                ..seat.clone()
            };
            seats.iter().zip(&records).map(at).collect::<Vec<_>>()
        };
        let mut save = BgSave {
            id,
            held: 1,
            content_version: "v".to_string(),
            state: Some("{}".to_string()),
            at: now,
            voided: false,
            seats: placed(false),
        };
        let mut tx = app.db.begin(None).await.expect("a transaction");
        tx.battlegrounds_create(&row).await.expect("a game");
        tx.commit().await.expect("commit");
        let published = n >= 5;
        if published {
            let sql =
                "update public.battlegrounds_published_stats set counted = published + $2 where patch = $1";
            sqlx::query(sql)
                .bind(&patch)
                .bind(BG_STATS_PUBLISH_GAMES - 1)
                .execute(&admin)
                .await
                .expect("the games before it");
        }

        settle(&pool).await;
        let ready = proxy.ready();
        let mut tx = app.db.begin(None).await.expect("a transaction");
        assert!(tx.battlegrounds_save(&save).await.expect("a save"));
        tx.commit().await.expect("commit");
        saves.push(proxy.ready() - ready);

        (save.held, save.state, save.seats) = (2, None, placed(true));
        let end = RankedEnd { patch: &patch, pays: true, seats: &seats, records: &records };
        settle(&pool).await;
        let ready = proxy.ready();
        let mut tx = app.db.begin(None).await.expect("a transaction");
        assert!(end_ranked(&mut tx, &save, &end).await.expect("an end"));
        tx.commit().await.expect("commit");
        ends.push(proxy.ready() - ready);
        settle(&pool).await;

        let mut tx = app.db.begin(None).await.expect("a transaction");
        for who in seats.iter().filter_map(|seat| seat.profile_id.as_ref()) {
            assert!(!tx.economy_tracks_get(who).await.expect("the tracks").is_empty(), "premise: it pays");
        }
        let shown = tx.battlegrounds_published(&patch).await.expect("the statistics");
        assert_eq!(!shown.is_empty(), published, "premise: the last two are published");
        tx.commit().await.expect("commit");
    }
    println!("a save {saves:?}, an end {ends:?}");
    assert_eq!(saves[1..], [BATTLEGROUNDS_SAVE_ROUND_TRIPS; 6]);
    assert_eq!(ends[1..5], [BATTLEGROUNDS_END_ROUND_TRIPS; 4], "by seats, cards and rounds");
    assert_eq!(ends[6], BATTLEGROUNDS_END_ROUND_TRIPS + 2, "one that is published");
    pool.close().await;
    admin.close().await;
}

#[tokio::test]
async fn pins_a_battlegrounds_start_whatever_its_people() {
    use jackioh_server::battlegrounds::{Player, start_game};

    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    // As a boot leaves it, whatever other tests did to the one row.
    let epoch = sqlx::query_scalar("select epoch from app.seat_epoch").fetch_one(&admin).await;
    app.seats.set_epoch(epoch.expect("the epoch"));
    let mut costs = Vec::new();
    for people in [8, 1, 8] {
        let mut players = Vec::new();
        for n in 0..8 {
            let name = format!("P{n}");
            players.push(if n < people {
                Player::Person { profile_id: active_user(&admin, &app).await.0, name }
            } else {
                Player::Bot { profile_id: None, name, strength: 3 }
            });
        }
        settle(&pool).await;
        let ready = proxy.ready();
        let busy = |_| jackioh_server::api::http::ApiError::internal("busy");
        let started = start_game(&app, players, busy).await;
        let id = started.unwrap_or_else(|error| panic!("a start: {}", error.message));
        settle(&pool).await;
        costs.push(proxy.ready() - ready);
        // Nobody else's test finds it live.
        sqlx::query("delete from public.battlegrounds_games where id = $1::uuid")
            .bind(&id)
            .execute(&admin)
            .await
            .expect("the game is gone");
    }
    println!("a start {costs:?}");
    assert_eq!(costs[1..], [BATTLEGROUNDS_START_ROUND_TRIPS; 2]);
    pool.close().await;
    admin.close().await;
}

/// One Battlegrounds watch check, of the two a hello makes, its connection's release among them: 12 before
/// #10709, 9 before #10759.
const BATTLEGROUNDS_WATCH_ROUND_TRIPS: usize = 7;

#[tokio::test]
async fn pins_a_battlegrounds_watch_check() {
    use jackioh_server::battlegrounds::store::{BgGameRow, BgSeatRow};
    use jackioh_server::social::watch::{WatchHello, Watched, may_watch};

    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (viewer, _) = active_user(&admin, &app).await;
    let (friend, _) = active_user(&admin, &app).await;
    let now = jackioh_server::app::now_ms();
    let id = uuid::Uuid::new_v4().to_string();
    let row = BgGameRow {
        id: id.clone(),
        version: 1,
        content_version: "v".to_string(),
        state: Some("{}".to_string()),
        created_at: now,
        saved_at: now,
        ended_at: None,
        voided: false,
        ranked: false,
        seats: vec![BgSeatRow { profile_id: Some(friend.clone()), ..BgSeatRow::default() }],
    };
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.friends_make(&viewer, &friend, now).await.expect("friends");
    tx.battlegrounds_create(&row).await.expect("a game");
    tx.commit().await.expect("commit");

    let hello = WatchHello { match_id: id.clone(), friend_id: friend };
    let allowed = may_watch(&app, &viewer, &hello).await.expect("a check");
    assert_eq!(allowed, Some(Watched::Battlegrounds), "premise: it may be watched");
    settle(&pool).await;
    let ready = proxy.ready();
    assert_eq!(may_watch(&app, &viewer, &hello).await.expect("a check"), allowed);
    settle(&pool).await;
    let cost = proxy.ready() - ready;
    // Nobody else's test finds it live.
    sqlx::query("delete from public.battlegrounds_games where id = $1::uuid")
        .bind(&id)
        .execute(&admin)
        .await
        .expect("the game is gone");
    assert_eq!(cost, BATTLEGROUNDS_WATCH_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// #10124: a finished match with a result row and a kept log, seeded on the store alone (no engine
/// game is played): its catalog version is unshipped, so opening it is refused without folding, while
/// the page-open reads still run exactly as a watched replay's do.
async fn seed_finished_replay(app: &Arc<jackioh_server::app::App>, id: &str, p1: &str, p2: &str) {
    use jackioh_engine::{Action, ActionBody, PlayerId as Seat};
    use jackioh_server::db::store::{MatchRow, ResultRow};

    let now = app.daily.now();
    let created_at = now - 3_600_000;
    let row: MatchRow = serde_json::from_value(serde_json::json!({
        "id": id,
        "seed": "replay-pin-seed",
        "players": [p1, p2],
        "decks": [[], []],
        "catalogVersion": "v0.0.1-old",
        "status": "live",
        "createdAt": created_at,
        "finishedAt": null,
        "clocks": serde_json::to_value(initial_clocks(created_at)).expect("clocks"),
    }))
    .expect("a match row");
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.matches_create(&row).await.expect("the match row");
    let log: Vec<MatchActionRow> = [Seat::P1, Seat::P2]
        .into_iter()
        .enumerate()
        .map(|(n, seat)| MatchActionRow {
            match_id: id.to_string(),
            seq: i64::try_from(n + 1).expect("a small seq"),
            action: Action::new(ActionBody::EndTurn, seat, format!("replay-pin-{n}")),
            at: created_at,
        })
        .collect();
    tx.matches_append_actions(&log).await.expect("the log");
    let result: ResultRow = serde_json::from_value(serde_json::json!({
        "matchId": id,
        "players": [p1, p2],
        "winnerProfileId": p1,
        "reason": "concede",
        "turns": 5,
        "endedAt": now,
        "ratingBefore": [1000, 1000],
        "ratingAfter": [1000, 1000],
    }))
    .expect("a result row");
    tx.results_insert(&result).await.expect("the result");
    tx.matches_finish(id, now).await.expect("the finish");
    tx.commit().await.expect("commit");
}

/// #10124: `GET /api/replays/:matchId` of a kept opening: the caller lookup, then one transaction
/// holding the page open's single matches-row read, the fold already refused and kept. Before, 11:
/// the seat check, the actions count, the row and the result read one statement each beside the same
/// lookup and commit (an uncached open read two more, the series and the mode, for 14 against 9 now).
const REPLAY_PAGE_OPEN_ROUND_TRIPS: usize = 8;

#[tokio::test]
async fn pins_a_replay_page_open() {
    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let app = app_over(&pool).await;
    let (me, token) = active_user(&admin, &app).await;
    let (other, _) = active_user(&admin, &app).await;
    let match_id = uuid::Uuid::new_v4().to_string();
    seed_finished_replay(&app, &match_id, &me, &other).await;
    let path = format!("/api/replays/{match_id}");

    // The first request opens the connection and prepares the statements; the opening is refused
    // without folding (an unshipped catalog) and kept, so the measured page turn reads no log.
    let (status, body) = get(&app, &path, &token).await;
    assert_eq!(status, 422, "{body}");
    settle(&pool).await;
    let ready = proxy.ready();
    let (status, body) = get(&app, &path, &token).await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(body["error"]["code"], "replay_unavailable", "{body}");
    assert_eq!(body["error"]["details"]["reason"], "earlier_patch", "{body}");
    settle(&pool).await;
    assert_eq!(proxy.ready() - ready, REPLAY_PAGE_OPEN_ROUND_TRIPS);
    pool.close().await;
    admin.close().await;
}

/// #10903: a Battlegrounds queue sweep that starts nothing: the queue's six reads in one transaction (9),
/// then the idle bots' four in another (7), each with `BEGIN`, `COMMIT` and the release ping. A
/// transaction for each read would make it 40.
const BATTLEGROUNDS_QUEUE_SWEEP_ROUND_TRIPS: usize = 16;

#[tokio::test]
async fn pins_a_battlegrounds_queue_sweep() {
    use jackioh_server::battlegrounds::queue::sweep;
    use jackioh_server::battlegrounds::ranked_store::BgTicketRow;
    use jackioh_server::db::store::NewBot;

    let Some(url) = database_url() else { return };
    let admin = admin(&url).await;
    let proxy = Proxy::start(&url).await;
    let pool = store_pool(&proxy, &url);
    let env = ["BATTLEGROUNDS", "LADDER_BOTS"].map(|name| (name.to_string(), "on".to_string()));
    let app = test_app_with(TestAppOptions {
        db: Some(Db::Pg(pool.clone(), super::test_only_engine_keys())),
        env: env.to_vec(),
        ..TestAppOptions::default()
    })
    .await;

    // Fewer than a lobby, even with the bots, so no sweep starts a game.
    let now = jackioh_server::app::now_ms();
    let mut waiting = Vec::new();
    for _ in 0..5 {
        waiting.push(active_user(&admin, &app).await.0);
    }
    let bots: [String; 2] = std::array::from_fn(|_| uuid::Uuid::new_v4().to_string());
    let mut tx = app.db.begin(None).await.expect("a transaction");
    for (n, profile_id) in waiting.iter().enumerate() {
        // The first is past its fallback time, so the sweep reads the idle bots.
        let waited = if n == 0 { BOT_FALLBACK_MAX_SECONDS * MS_PER_SECOND } else { 0 };
        let ticket = BgTicketRow {
            id: uuid::Uuid::new_v4().to_string(),
            profile_id: profile_id.clone(),
            rating: START_GLICKO.rating,
            enqueued_at: now - waited,
            ranked: true,
        };
        assert!(tx.battlegrounds_ticket_insert(&ticket).await.expect("a ticket"));
    }
    for profile_id in &bots {
        let bot: NewBot = serde_json::from_value(serde_json::json!({
            "profileId": profile_id, "strength": 0, "speed": 1.0, "persona": "balanced",
            "activeFromHour": 0, "activeHours": 24, "decks": [], "decksCatalogVersion": null,
            "createdAt": now, "seedRating": 1000.0,
        }))
        .expect("a bot");
        tx.bots_create(&bot).await.expect("a ladder bot");
    }
    tx.commit().await.expect("commit");

    // The first sweep prepares the statements, uncounted.
    let mut counted = Vec::new();
    for _ in 0..3 {
        // Heard from just now, so no sweep sets a ticket aside as silent.
        for profile_id in &waiting {
            app.queue_presence.touch(profile_id, jackioh_server::app::now_ms());
        }
        settle(&pool).await;
        let ready = proxy.ready();
        sweep(&app).await.expect("a sweep");
        settle(&pool).await;
        counted.push(proxy.ready() - ready);
    }
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let left = tx.battlegrounds_tickets_drop(&waiting).await.expect("the tickets");
    tx.commit().await.expect("commit");
    // Nobody else's test finds the bots.
    sqlx::query("delete from public.profiles where id = any($1::text[]::uuid[])")
        .bind(bots.to_vec())
        .execute(&admin)
        .await
        .expect("the bots are gone");
    assert_eq!(left, waiting.len() as u64, "premise: nobody was seated or dropped");
    assert_eq!(counted[1..], [BATTLEGROUNDS_QUEUE_SWEEP_ROUND_TRIPS; 2]);
    pool.close().await;
    admin.close().await;
}
