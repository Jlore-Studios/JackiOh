//! Daily games (SPEC §9.13, #3727): a game played a move at a time over plain HTTPS, with nothing in
//! memory between moves, lost on time (R3727000), holding no seat (R3727004), pinned to its catalog
//! (R3727005), its open challenges cancelled by a block (R3727007), holding its accounts from deletion
//! (R3727008), and "your move" sent by email and Web Push, to a browser's push service only. A finished
//! game whose moves the retention purge took opens as its stored result and refuses every move
//! (R3934000). It stays for the other player when one deletes their account, naming that opponent by
//! nobody (R4621000).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use indexmap::IndexMap;
use ring::rand::{SecureRandom, SystemRandom};
use ring::{agreement, signature};
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use jackioh_engine::config::RANDOM_ATTACK_TARGET;
use jackioh_engine::testkit::{clear_overrides, register_catalog, register_shipped};
use jackioh_engine::{CardCost, CardDefs, ShippedCatalog};
use jackioh_server::api::catalog::{LoadCatalogOptions, load_catalog};
use jackioh_server::api::queue::try_pair;
use jackioh_server::api::retention::purge_expired;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    DAILY_EMAIL_MIN_GAP_HOURS, DAILY_MAX_ACTIVE_GAMES, DAILY_PLAYER_EMAILS_PER_DAY, DAILY_REMINDER_HOURS,
    MATCH_ACTION_RETENTION_DAYS, MS_PER_DAY, MS_PER_HOUR, NOTIFICATIONS_KEEP_DAYS, PUSH_MAX_DEVICES,
};
use jackioh_server::daily::notify::{push_payload, sweep};
use jackioh_server::db::store::{DailyNotifyRow, MatchStatus, ProfileStatus, PushSubRow};
use jackioh_shared::economy::rewards::utc_day_bounds;
use jackioh_shared::notify::{NotifyInput, WaitingGame, decide_notify};

use crate::support::deps::{
    TestAppOptions, add_user, call, json_request, record_logs, send as send_request, test_app_with,
};
use crate::support::engine::{TEST_GLITCH_VOID, fake_deck, install_test_cards};
use crate::support::store::{
    Account, account, befriend, fail_on, fake, fake_lock, record_calls, stop_failing,
};

async fn api(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body).await;
    (status, body)
}

fn code_of(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

async fn app_with(db: Option<jackioh_server::db::store::Db>, options: TestAppOptions) -> Arc<App> {
    jackioh_cards::register_all();
    test_app_with(TestAppOptions {
        skip_fixtures: true,
        db,
        ..options
    })
    .await
}

/// A new process over `app`'s store: nothing in memory carried over, the accounts signed in again.
async fn restart(app: &Arc<App>, people: &mut [&mut Account]) -> Arc<App> {
    let restarted = app_with(Some(app.db.clone()), TestAppOptions::default()).await;
    for person in people.iter_mut() {
        person.token = sign_in_again(&restarted, person);
    }
    restarted
}

fn sign_in_again(app: &App, person: &Account) -> String {
    let n: u64 = person
        .id
        .rsplit('-')
        .next()
        .and_then(|digits| digits.parse().ok())
        .expect("an id `account` made");
    let email = if n == NO_EMAIL {
        String::new()
    } else {
        format!("user-{n}@example.test")
    };
    add_user(app, &format!("user-{n}"), &email, true)
}

const NO_EMAIL: u64 = 4;

async fn person(app: &Arc<App>, n: u32, base: &str) -> Account {
    account(app, n, base).await
}

/// No email address, so none is ever sent to it, as for a Roblox sign-up (R3147000).
async fn person_without_email(app: &Arc<App>, n: u32, base: &str) -> Account {
    let id = crate::support::store::uuid(n);
    let user_id = format!("user-{n}");
    let tag = i64::from(n);
    fake(app).lock().await.seed_profile(json!({
        "id": id,
        "userId": user_id,
        "status": "active",
        "username": base,
        "usernameTag": tag,
        "usernamePrompted": true,
        "email": "",
    }));
    let token = add_user(app, &user_id, "", true);
    Account {
        id,
        name: format!("{base}#{tag}"),
        token,
    }
}

async fn two_friends() -> (Arc<App>, Account, Account) {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    (app, ada, bo)
}

fn random_challenge(friend: &Account, days: i64) -> Value {
    json!({ "friendId": friend.id, "mode": "random", "perMoveDays": days })
}

async fn daily_game(app: &Arc<App>, from: &Account, to: &Account, days: i64) -> String {
    let (status, body) = api(
        app,
        "POST",
        "/api/daily/challenges",
        &from.token,
        random_challenge(to, days),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    let id = body["id"].as_str().expect("a challenge id").to_string();
    let (status, body) = api(
        app,
        "POST",
        &format!("/api/daily/challenges/{id}/accept"),
        &to.token,
        json!({ "mode": "random" }),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    body["matchId"].as_str().expect("a match id").to_string()
}

async fn read(app: &Arc<App>, who: &Account, match_id: &str) -> Value {
    let (status, body) = api(
        app,
        "GET",
        &format!("/api/daily/games/{match_id}"),
        &who.token,
        Value::Null,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn send(
    app: &Arc<App>,
    who: &Account,
    match_id: &str,
    after: i64,
    nonce: &str,
    action: Value,
) -> (u16, Value) {
    api(
        app,
        "POST",
        &format!("/api/daily/games/{match_id}/actions"),
        &who.token,
        json!({ "after": after, "nonce": nonce, "action": action }),
    )
    .await
}

/// Whether `GET /api/daily` lists `match_id` for `who` as holding the move. The list marks nothing,
/// unlike opening the board (R4233000).
async fn list_has_move(app: &Arc<App>, who: &Account, match_id: &str) -> bool {
    let (status, list) = api(app, "GET", "/api/daily", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{list}");
    list["games"]
        .as_array()
        .expect("games")
        .iter()
        .find(|game| game["matchId"] == match_id)
        .expect("the game is listed")["hasMove"]
        == true
}

fn legal_has(game: &Value, kind: &str) -> bool {
    game["legal"]
        .as_array()
        .is_some_and(|legal| legal.iter().any(|action| action["type"] == kind))
}

fn legal_attack_ids(game: &Value) -> Vec<(String, String)> {
    game["legal"]
        .as_array()
        .expect("legal")
        .iter()
        .filter(|action| action["type"] == "attack")
        .map(ids_of)
        .collect()
}

/// Each entry of `game`'s forecast as `(attackerId, targetId)` (R3855000).
fn forecast_ids(game: &Value) -> Vec<(String, String)> {
    game["forecast"]["attacks"]
        .as_array()
        .expect("a forecast's attacks")
        .iter()
        .map(ids_of)
        .collect()
}

/// The attacks of `ids` with a forecast entry: not those whose target a Mayor draws (R1200), which
/// carry the sentinel target (R4188001).
fn forecast_of_attacks(ids: Vec<(String, String)>) -> Vec<(String, String)> {
    ids.into_iter()
        .filter(|(_, target_id)| target_id != RANDOM_ATTACK_TARGET)
        .collect()
}

fn ids_of(entry: &Value) -> (String, String) {
    let id = |key: &str| entry[key].as_str().expect("an id").to_string();
    (id("attackerId"), id("targetId"))
}

/// Keeps the whole hand at the mulligan, else ends the turn, else gives the first answer to a prompt.
fn next_move(game: &Value) -> Value {
    if legal_has(game, "mulligan") {
        let keep: Vec<Value> = game["view"]["you"]["hand"]
            .as_array()
            .map(|hand| hand.iter().map(|card| card["instanceId"].clone()).collect())
            .unwrap_or_default();
        return json!({ "type": "mulligan", "keep": keep });
    }
    if legal_has(game, "endTurn") {
        return json!({ "type": "endTurn" });
    }
    game["legal"]
        .as_array()
        .and_then(|legal| legal.iter().find(|action| action["type"] != "concede"))
        .cloned()
        .unwrap_or_else(|| panic!("no move to make: {game}"))
}

async fn one_move(app: &Arc<App>, players: [&Account; 2], match_id: &str, n: usize) -> usize {
    for (i, who) in players.iter().enumerate() {
        let game = read(app, who, match_id).await;
        if game["hasMove"] != true {
            continue;
        }
        let seq = game["seq"].as_i64().expect("a seq");
        let (status, body) = send(app, who, match_id, seq, &format!("move-{n}"), next_move(&game)).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["seq"], seq + 1, "{body}");
        return i;
    }
    panic!("nobody holds the move")
}

async fn past_the_mulligan(app: &Arc<App>, players: [&Account; 2], match_id: &str) {
    for n in 0..2 {
        let game = read(app, players[0], match_id).await;
        if game["view"]["phase"] != "mulligan" && !legal_has(&game, "mulligan") {
            let other = read(app, players[1], match_id).await;
            if !legal_has(&other, "mulligan") {
                return;
            }
        }
        one_move(app, players, match_id, 100 + n).await;
    }
}

async fn holder<'a>(app: &Arc<App>, players: [&'a Account; 2], match_id: &str) -> (&'a Account, &'a Account) {
    let first = read(app, players[0], match_id).await;
    if first["hasMove"] == true {
        (players[0], players[1])
    } else {
        (players[1], players[0])
    }
}

/// A fake HTTP service recording each request's path and body: `status` for a path ending in `/gone`,
/// 200 for the rest.
async fn fake_service(status: StatusCode) -> (String, Arc<StdMutex<Vec<(String, HeaderMap, Vec<u8>)>>>) {
    type Seen = Arc<StdMutex<Vec<(String, HeaderMap, Vec<u8>)>>>;
    async fn take(
        State((seen, status)): State<(Seen, StatusCode)>,
        uri: Uri,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> StatusCode {
        seen.lock()
            .expect("the requests")
            .push((uri.path().to_string(), headers, body.to_vec()));
        if uri.path().ends_with("/gone") {
            status
        } else {
            StatusCode::CREATED
        }
    }
    let seen: Seen = Arc::new(StdMutex::new(Vec::new()));
    let router = Router::new()
        .route("/{*rest}", axum::routing::post(take))
        .with_state((Arc::clone(&seen), status));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a local port");
    let address = listener.local_addr().expect("its address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    (format!("http://{address}"), seen)
}

type Requests = Arc<StdMutex<Vec<(String, HeaderMap, Vec<u8>)>>>;

/// A fake service that records every request, holds it until the returned gate opens (`add_permits(1)`:
/// each request gives the permit back, so one opens it for good), and answers `status`.
async fn held_service(status: StatusCode) -> (String, Requests, Arc<Semaphore>) {
    type Held = (Requests, StatusCode, Arc<Semaphore>);
    async fn take(
        State((seen, status, gate)): State<Held>,
        uri: Uri,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> StatusCode {
        seen.lock()
            .expect("the requests")
            .push((uri.path().to_string(), headers, body.to_vec()));
        let _held = gate.acquire().await;
        status
    }
    let seen: Requests = Arc::new(StdMutex::new(Vec::new()));
    let gate = Arc::new(Semaphore::new(0));
    let router = Router::new()
        .route("/{*rest}", axum::routing::post(take))
        .with_state((Arc::clone(&seen), status, Arc::clone(&gate)));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a local port");
    let address = listener.local_addr().expect("its address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    (format!("http://{address}"), seen, gate)
}

/// How long a move may take to answer while a service holds its answer: under the 10 s a send waits
/// (`PLAYER_EMAIL_TIMEOUT_MS`, `PUSH_TIMEOUT_MS`).
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

async fn answers_at_once<T>(what: &str, future: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(ANSWERS_WITHIN, future)
        .await
        .unwrap_or_else(|_| panic!("{what} waited on the held service"))
}

/// Polls `done`, which the notifier's task makes hold after a move has answered.
async fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("never: {what}");
}

async fn notifier_idle(app: &Arc<App>) {
    tokio::time::timeout(Duration::from_secs(20), app.daily.notifier.idle())
        .await
        .expect("the notifier goes idle");
}

// The game: played over HTTPS, rebuilt from the store between moves

#[tokio::test]
async fn a_daily_game_is_played_to_its_end_across_a_restart() {
    let (mut app, mut ada, mut bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;

    // R3727002: at the mulligan the move is each seat's still owing one.
    let mut movers = Vec::new();
    for n in 0..8 {
        app = restart(&app, &mut [&mut ada, &mut bo]).await;
        movers.push(one_move(&app, [&ada, &bo], &match_id, n).await);
    }
    assert!(movers.contains(&0) && movers.contains(&1), "{movers:?}");

    app = restart(&app, &mut [&mut ada, &mut bo]).await;
    let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
    let other_id = other.id.clone();
    let game = read(&app, on_move, &match_id).await;
    let seq = game["seq"].as_i64().expect("a seq");
    assert_eq!(seq, 8, "every move is in the log");
    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        seq,
        "concede",
        json!({ "type": "concede" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(body["lostOnTime"], false, "{body}");

    app = restart(&app, &mut [&mut ada, &mut bo]).await;
    let other = if ada.id == other_id { &ada } else { &bo };
    let theirs = read(&app, other, &match_id).await;
    assert_eq!(theirs["over"], true, "{theirs}");
    assert_eq!(theirs["holds"], json!([]), "{theirs}");
    let (status, list) = api(&app, "GET", "/api/daily", &other.token, Value::Null).await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["games"][0]["result"]["outcome"], "win", "{list}");
    assert_eq!(list["waiting"], 0, "{list}");
    // §9.5: the result is recorded, so the replay opens.
    let (status, replay) = api(
        &app,
        "GET",
        &format!("/api/replays/{match_id}"),
        &other.token,
        Value::Null,
    )
    .await;
    assert_eq!(status, 200, "{replay}");
}

#[tokio::test]
async fn a_daily_game_never_builds_a_live_actor() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    assert!(app.matches.actor_for(&app, &match_id).await.is_err());
    let (status, body) = api(
        &app,
        "POST",
        &format!("/api/matches/{match_id}/rematch"),
        &ada.token,
        json!({ "stakes": 1 }),
    )
    .await;
    assert_eq!((status, code_of(&body)), (409, "daily"), "{body}");
}

#[tokio::test]
async fn the_same_action_sent_twice_applies_once() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    let action = next_move(&game);
    let (first, once) = send(&app, on_move, &match_id, 0, "twice", action.clone()).await;
    let (second, again) = send(&app, on_move, &match_id, 0, "twice", action).await;
    assert_eq!((first, second), (200, 200), "{once} {again}");
    assert_eq!(once["seq"], 1);
    assert_eq!(again["seq"], 1, "the retry applied nothing: {again}");
}

#[tokio::test]
async fn a_stale_action_is_refused() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    let seq = game["seq"].as_i64().expect("a seq");
    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        seq - 1,
        "stale",
        json!({ "type": "endTurn" }),
    )
    .await;
    assert_eq!((status, code_of(&body)), (409, "stale"), "{body}");
    assert_eq!(
        body["game"]["seq"], seq,
        "the refusal carries the game as it stands: {body}"
    );
    let (_, waiting) = holder(&app, [&ada, &bo], &match_id).await;
    let theirs = read(&app, waiting, &match_id).await;
    assert_eq!(theirs["hasMove"], false);
    assert!(!legal_has(&theirs, "endTurn"), "{theirs}");
}

/// §9.13: only the holder sends anything but a concede. The engine takes `setAutoEndTurn` from either seat
/// at any time; a daily game taking it from the other player would let them append rows, each making the
/// holder's next move stale until it lost on time.
#[tokio::test]
async fn a_player_not_holding_the_move_may_only_concede() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (on_move, waiting) = holder(&app, [&ada, &bo], &match_id).await;
    let seq = read(&app, on_move, &match_id).await["seq"]
        .as_i64()
        .expect("a seq");

    for (n, action) in [
        json!({ "type": "setAutoEndTurn", "enabled": true }),
        json!({ "type": "endTurn" }),
    ]
    .into_iter()
    .enumerate()
    {
        let (status, body) = send(&app, waiting, &match_id, seq, &format!("not-mine-{n}"), action).await;
        assert_eq!((status, code_of(&body)), (422, "not_your_move"), "{body}");
        assert_eq!(body["game"]["seq"], seq, "nothing was logged: {body}");
    }
    let theirs = read(&app, waiting, &match_id).await;
    let offered: Vec<&Value> = theirs["legal"].as_array().expect("legal").iter().collect();
    assert_eq!(offered, vec![&json!({ "type": "concede" })], "{theirs}");

    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        seq,
        "mine",
        json!({ "type": "endTurn" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["seq"], seq + 1, "{body}");
}

/// R3855000: a daily game's read, and every answer to an action, carries the engine's forecast of the
/// seat's attacks (R3477000): one entry per attack its `legal` lists, in order, none while the other seat
/// holds the move. The game is dealt from a random seed, so the test plays a card when one is legal and
/// ends its turn otherwise, until a seat has an attack. A Mayor on the field draws every attack's target
/// (R1200), and such an attack has no entry (R4188001). A deal can end before either seat has an attack
/// (Olivian Expanse's KYS Last Exam on turn 2); the test then deals another.
#[tokio::test]
async fn r3855000_a_daily_read_carries_the_forecast_of_its_seats_legal_attacks() {
    const MOVES_TO_AN_ATTACK: usize = 60;
    /// More deals than random decks ever end early in a row.
    const DEALS: usize = 5;
    let (app, ada, bo) = two_friends().await;
    let mut match_id = daily_game(&app, &ada, &bo, 1).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;

    let (mut found, mut deals, mut moves) = (None, 1, 0);
    for n in 0.. {
        let (on_move, waiting) = holder(&app, [&ada, &bo], &match_id).await;
        let game = read(&app, on_move, &match_id).await;
        if game["over"] == true {
            assert!(deals < DEALS, "{DEALS} deals ended before an attack: {game}");
            (deals, moves) = (deals + 1, 0);
            match_id = daily_game(&app, &ada, &bo, 1).await;
            past_the_mulligan(&app, [&ada, &bo], &match_id).await;
            continue;
        }
        if legal_has(&game, "attack") {
            found = Some((on_move, waiting, game));
            break;
        }
        if moves == MOVES_TO_AN_ATTACK {
            break;
        }
        moves += 1;
        let action = game["legal"]
            .as_array()
            .and_then(|legal| legal.iter().find(|action| action["type"] == "play"))
            .cloned()
            .unwrap_or_else(|| next_move(&game));
        let seq = game["seq"].as_i64().expect("a seq");
        let (status, body) = send(&app, on_move, &match_id, seq, &format!("fc-{n}"), action).await;
        assert_eq!(status, 200, "{body}");
    }
    let (on_move, waiting, game) = found.expect("a seat with a legal attack");

    let attacks = legal_attack_ids(&game);
    assert!(!attacks.is_empty(), "{game}");
    assert_eq!(forecast_ids(&game), forecast_of_attacks(attacks), "{game}");
    assert!(game["forecast"]["lethal"].is_boolean(), "{game}");

    let none = json!({ "attacks": [], "lethal": false });
    let theirs = read(&app, waiting, &match_id).await;
    assert_eq!(theirs["forecast"], none, "{theirs}");
    let seq = game["seq"].as_i64().expect("a seq");
    let (status, body) = send(
        &app,
        waiting,
        &match_id,
        seq,
        "fc-not-mine",
        json!({ "type": "setAutoEndTurn", "enabled": true }),
    )
    .await;
    assert_eq!((status, code_of(&body)), (422, "not_your_move"), "{body}");
    assert_eq!(body["game"]["forecast"], none, "{body}");

    let attack = game["legal"]
        .as_array()
        .and_then(|legal| legal.iter().find(|action| action["type"] == "attack"))
        .cloned()
        .expect("a legal attack");
    let (status, body) = send(&app, on_move, &match_id, seq, "fc-attack", attack).await;
    assert_eq!(status, 200, "{body}");
    assert!(body["forecast"].is_object(), "{body}");
    assert_eq!(
        forecast_ids(&body),
        forecast_of_attacks(legal_attack_ids(&body)),
        "{body}"
    );
}

/// Two requests under one nonce with different actions, both read at one seq: the store takes the second
/// append as a retry of the first, so the second's clock must not overwrite the first's logged move. The
/// first (`setAutoEndTurn`) commits after the second (`endTurn`) read the game and before it writes, as a
/// race on Postgres would.
#[tokio::test]
async fn one_nonce_sent_twice_at_once_with_two_actions_keeps_the_logged_one_s_clock() {
    use jackioh_engine::{Action, ActionBody, PlayerId};
    use jackioh_server::db::fake::{CallOutcome, FakeTables};
    use jackioh_server::db::store::MatchActionRow;
    use std::sync::atomic::AtomicBool;

    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (on_move, waiting) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    let seq = game["seq"].as_i64().expect("a seq");
    let seat: PlayerId = serde_json::from_value(game["seat"].clone()).expect("a seat");
    let deadline = game["holds"][0]["deadline"].clone();

    let fired = Arc::new(AtomicBool::new(false));
    let (id, once) = (match_id.clone(), Arc::clone(&fired));
    fake(&app).lock().await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
        // The second request's last load read; its transaction commits what this writes.
        if method == "matches.checkpoint" && !once.swap(true, Ordering::SeqCst) {
            tables.match_actions.push(MatchActionRow {
                match_id: id.clone(),
                seq: seq + 1,
                action: Action::new(ActionBody::SetAutoEndTurn { enabled: true }, seat, "one-nonce"),
                at: 0,
            });
            if let Some(row) = tables.daily.games.iter_mut().find(|row| row.match_id == id) {
                row.seq = seq + 1;
            }
        }
        CallOutcome::Proceed
    }));
    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        seq,
        "one-nonce",
        json!({ "type": "endTurn" }),
    )
    .await;
    fake(&app).lock().await.before_call = None;
    assert!(fired.load(Ordering::SeqCst), "the race ran");
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["seq"], seq + 1, "{body}");

    // The holder keeps the move with the same deadline, and the other player is offered only a concede:
    // nobody loses on time for a move never logged.
    let mine = read(&app, on_move, &match_id).await;
    assert_eq!(mine["hasMove"], true, "{mine}");
    assert_eq!(mine["holds"][0]["deadline"], deadline, "{mine}");
    assert!(legal_has(&mine, "endTurn"), "{mine}");
    let theirs = read(&app, waiting, &match_id).await;
    assert_eq!(theirs["hasMove"], false, "{theirs}");
}

// R3727000: an expired move loses for its holder, whether the sweep or a read finds it first

#[tokio::test]
async fn r3727000_a_move_after_its_deadline_is_refused_and_lost_on_time() {
    for through_the_sweep in [true, false] {
        let (app, ada, bo) = two_friends().await;
        let match_id = daily_game(&app, &ada, &bo, 1).await;
        past_the_mulligan(&app, [&ada, &bo], &match_id).await;
        let (late, waiting) = holder(&app, [&ada, &bo], &match_id).await;
        let game = read(&app, late, &match_id).await;
        let seq = game["seq"].as_i64().expect("a seq");

        app.daily.set_offset(MS_PER_DAY - 60_000);
        assert_eq!(read(&app, waiting, &match_id).await["over"], false);
        app.daily.set_offset(MS_PER_DAY);
        if through_the_sweep {
            let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
            assert_eq!(status, 200, "{swept}");
            assert_eq!(swept["settled"], 1, "{swept}");
        }

        let (status, body) = send(
            &app,
            late,
            &match_id,
            seq,
            "too-late",
            json!({ "type": "endTurn" }),
        )
        .await;
        assert_eq!((status, code_of(&body)), (409, "time_up"), "{body}");
        let theirs = read(&app, waiting, &match_id).await;
        assert_eq!(theirs["over"], true, "{theirs}");
        assert_eq!(theirs["lostOnTime"], true, "{theirs}");
        assert_eq!(theirs["seq"], seq + 1, "one server action ends it: {theirs}");
        let (_, list) = api(&app, "GET", "/api/daily", &waiting.token, Value::Null).await;
        assert_eq!(
            list["games"][0]["result"],
            json!({ "outcome": "win", "reason": "disconnect" }),
            "{list}"
        );
        let (_, list) = api(&app, "GET", "/api/daily", &late.token, Value::Null).await;
        assert_eq!(list["games"][0]["result"]["outcome"], "loss", "{list}");
    }
}

// R4390000: a lapsed invite is deleted whatever became of it; the game it started plays on

#[tokio::test]
async fn r4390000_the_sweep_deletes_lapsed_invites_and_the_game_an_accept_started_plays_on() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 14).await;
    let (status, cancelled) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&bo, 3),
    )
    .await;
    assert_eq!(status, 201, "{cancelled}");
    let (status, body) = api(
        &app,
        "DELETE",
        &format!(
            "/api/daily/challenges/{}",
            cancelled["id"].as_str().expect("a challenge id")
        ),
        &ada.token,
        Value::Null,
    )
    .await;
    assert_eq!(status, 204, "{body}");
    let (status, seek) = api(
        &app,
        "POST",
        "/api/daily/seeks",
        &ada.token,
        json!({ "mode": "random", "perMoveDays": 3 }),
    )
    .await;
    assert_eq!(status, 201, "{seek}");
    assert_eq!(fake_lock(&app).await.tables.daily.invites.len(), 3);

    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["purged"], 0, "none has lapsed yet: {swept}");
    assert_eq!(fake_lock(&app).await.tables.daily.invites.len(), 3);

    app.daily
        .set_offset(jackioh_server::config::DAILY_CHALLENGE_TTL_DAYS * MS_PER_DAY + 1);
    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["expired"], 1, "the open seek: {swept}");
    assert_eq!(swept["purged"], 3, "{swept}");
    assert_eq!(swept["settled"], 0, "the game's clock has days left: {swept}");
    assert!(fake_lock(&app).await.tables.daily.invites.is_empty());

    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    assert_eq!(game["over"], false, "{game}");
    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        game["seq"].as_i64().expect("a seq"),
        "concede",
        json!({ "type": "concede" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(read(&app, other, &match_id).await["over"], true);
}

// R3934000: a finished game whose moves the retention purge took

/// Dates the end of `match_id` past the retention window and runs the purge: the log rows it took.
/// `finished_at` moves, not the clock: the purge reads the wall clock, which the offset leaves alone.
async fn purge_its_log(app: &Arc<App>, match_id: &str) -> i64 {
    {
        let mut data = fake_lock(app).await;
        let row = data
            .tables
            .matches
            .iter_mut()
            .find(|row| row.id == match_id)
            .expect("the match row");
        row.finished_at = Some(now_ms() - (MATCH_ACTION_RETENTION_DAYS + 1) * MS_PER_DAY);
    }
    purge_expired(app).await.expect("the purge runs").match_actions
}

async fn log_rows(app: &Arc<App>, match_id: &str) -> usize {
    fake_lock(app)
        .await
        .tables
        .match_actions
        .iter()
        .filter(|row| row.match_id == match_id)
        .count()
}

#[tokio::test]
async fn r3934000_a_finished_game_whose_moves_were_purged_opens_as_its_result_and_refuses_every_move() {
    let (app, ada, bo) = two_friends().await;
    let cy = person(&app, 3, "Cy").await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let seq = read(&app, &ada, &match_id).await["seq"].as_i64().expect("a seq");
    let (status, body) = send(
        &app,
        &ada,
        &match_id,
        seq,
        "concede",
        json!({ "type": "concede" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Finished);

    let inside = read(&app, &bo, &match_id).await;
    assert_eq!(inside["over"], true, "{inside}");
    assert!(inside["view"].is_object(), "{inside}");
    assert!(inside.get("expired").is_none(), "{inside}");
    let (_, list) = api(&app, "GET", "/api/daily", &bo.token, Value::Null).await;
    let row = list["games"][0].clone();
    assert_eq!(row["matchId"], match_id.as_str(), "{list}");

    assert!(purge_its_log(&app, &match_id).await > 0, "the purge took the log");
    assert_eq!(log_rows(&app, &match_id).await, 0);

    for (who, outcome) in [(&ada, "loss"), (&bo, "win")] {
        let game = read(&app, who, &match_id).await;
        assert_eq!(game["over"], true, "{game}");
        assert_eq!(game["expired"], true, "{game}");
        assert_eq!(game["result"]["outcome"], outcome, "{game}");
        assert_eq!(game["result"]["reason"], "concede", "{game}");
        for hidden in ["view", "legal", "forecast"] {
            assert!(game.get(hidden).is_none(), "{hidden} in {game}");
        }
    }
    let game = read(&app, &bo, &match_id).await;
    for key in [
        "matchId",
        "seat",
        "opponent",
        "turn",
        "life",
        "result",
        "endedAt",
        "mode",
        "perMoveDays",
    ] {
        assert_eq!(game[key], row[key], "{key}: {game} against {row}");
    }

    // A move, from either seat, is refused as over, never as stale, and writes nothing.
    for (who, nonce, action) in [
        (&ada, "after-purge-a", json!({ "type": "endTurn" })),
        (&bo, "after-purge-b", json!({ "type": "concede" })),
    ] {
        let (status, body) = send(&app, who, &match_id, seq + 1, nonce, action).await;
        assert_eq!((status, code_of(&body)), (409, "over"), "{body}");
        assert_eq!(body["game"]["expired"], true, "{body}");
        assert_eq!(body["game"]["over"], true, "{body}");
    }
    assert_eq!(log_rows(&app, &match_id).await, 0);

    let (status, body) = api(
        &app,
        "GET",
        &format!("/api/daily/games/{match_id}"),
        &cy.token,
        Value::Null,
    )
    .await;
    assert_eq!(status, 404, "{body}");

    let (status, list) = api(&app, "GET", "/api/daily", &ada.token, Value::Null).await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["games"][0]["over"], true, "{list}");
    assert_eq!(list["games"][0]["result"]["outcome"], "loss", "{list}");
}

#[tokio::test]
async fn r3934000_a_game_lost_on_time_whose_moves_were_purged_opens_as_won_on_time_and_answers_time_up() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (late, waiting) = holder(&app, [&ada, &bo], &match_id).await;
    app.daily.set_offset(MS_PER_DAY);
    let settled = read(&app, waiting, &match_id).await;
    assert_eq!(settled["lostOnTime"], true, "{settled}");
    let seq = settled["seq"].as_i64().expect("a seq");

    assert!(purge_its_log(&app, &match_id).await > 0, "the purge took the log");

    let game = read(&app, waiting, &match_id).await;
    assert_eq!(game["expired"], true, "{game}");
    assert_eq!(
        game["result"],
        json!({ "outcome": "win", "reason": "disconnect" }),
        "{game}"
    );
    let (status, body) = send(
        &app,
        late,
        &match_id,
        seq,
        "too-late",
        json!({ "type": "endTurn" }),
    )
    .await;
    assert_eq!((status, code_of(&body)), (409, "time_up"), "{body}");
    assert_eq!(body["game"]["expired"], true, "{body}");
    assert_eq!(log_rows(&app, &match_id).await, 0);
}

// R3727004: a daily game holds no seat; the cap bounds them

#[tokio::test]
async fn r3727004_a_player_at_the_daily_cap_still_plays_a_live_game_and_is_refused_one_more_daily() {
    let (app, ada, bo) = two_friends().await;
    let cy = person(&app, 3, "Cy").await;
    let mut games = Vec::new();
    for _ in 0..DAILY_MAX_ACTIVE_GAMES {
        games.push(daily_game(&app, &ada, &bo, 14).await);
    }
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&bo, 14),
    )
    .await;
    assert_eq!((status, code_of(&body)), (409, "daily_full"), "{body}");
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/seeks",
        &ada.token,
        json!({ "mode": "random", "perMoveDays": 1 }),
    )
    .await;
    assert_eq!((status, code_of(&body)), (409, "daily_full"), "{body}");

    let (status, body) = api(
        &app,
        "POST",
        "/api/queue",
        &ada.token,
        json!({ "mode": "random" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let game = read(&app, &ada, &games[0]).await;
    let seq = game["seq"].as_i64().expect("a seq");
    let (status, body) = send(
        &app,
        &ada,
        &games[0],
        seq,
        "concede-0",
        json!({ "type": "concede" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    let mut tx = app.db.begin(None).await.expect("a transaction");
    assert!(
        tx.tickets_open_for_profile(&ada.id)
            .await
            .expect("a read")
            .is_some()
    );
    tx.commit().await.expect("commit");

    let (status, body) = api(&app, "POST", "/api/queue", &cy.token, json!({ "mode": "random" })).await;
    assert_eq!(status, 200, "{body}");
    try_pair(&app).await.expect("a sweep");
    let (status, me) = api(&app, "GET", "/api/auth/me", &ada.token, Value::Null).await;
    assert_eq!(status, 200, "{me}");
    let live = me["currentMatchId"]
        .as_str()
        .expect("in a live match")
        .to_string();
    assert!(!games.contains(&live));
    assert!(app.matches.actor_for(&app, &live).await.is_ok());
    assert_eq!(read(&app, &ada, &games[1]).await["over"], false);
}

/// R3727004, #3842: a rival send taking the account's last place between the early count and the write
/// (as the write's transaction takes the account's daily lock) leaves the challenge, the accept, the
/// waiting seek and the pairing seek refused `daily_full`. A refused accept leaves its challenge open, and
/// a refused pairing seek puts back the seek it claimed.
#[tokio::test]
async fn r3727004_a_challenge_an_accept_or_a_seek_whose_rival_took_the_last_place_is_refused() {
    use jackioh_server::db::fake::{CallOutcome, FakeTables};
    use jackioh_server::db::store::{DailyInviteKind, DailyInviteRow, DailyInviteState, QueueMode};
    use std::sync::atomic::AtomicBool;

    let seek = json!({ "mode": "random", "perMoveDays": 1 });
    for case in ["challenge", "accept", "seek", "pair"] {
        let (app, ada, bo) = two_friends().await;
        let cy = person(&app, 3, "Cy").await;
        for _ in 1..DAILY_MAX_ACTIVE_GAMES {
            daily_game(&app, &ada, &bo, 14).await;
        }
        let mut challenge_id = String::new();
        if case == "accept" {
            let (status, body) = api(
                &app,
                "POST",
                "/api/daily/challenges",
                &bo.token,
                random_challenge(&ada, 14),
            )
            .await;
            assert_eq!(status, 201, "{case}: {body}");
            challenge_id = body["id"].as_str().expect("a challenge id").to_string();
        }
        if case == "pair" {
            let (status, body) = api(&app, "POST", "/api/daily/seeks", &cy.token, seek.clone()).await;
            assert_eq!(status, 201, "{case}: {body}");
        }

        // Ada's rival send, committed just before her request's write takes the lock.
        let rival = DailyInviteRow {
            id: "00000000-0000-4000-8000-000000003842".into(),
            kind: DailyInviteKind::Seek,
            from_profile: ada.id.clone(),
            to_profile: None,
            mode: QueueMode::Bo1,
            per_move_days: 7,
            choice: json!({ "mode": "random" }),
            state: DailyInviteState::Open,
            match_id: None,
            created_at: 0,
            expires_at: app.daily.now() + MS_PER_DAY,
        };
        let fired = Arc::new(AtomicBool::new(false));
        let once = Arc::clone(&fired);
        fake(&app).lock().await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "daily.lock" && !once.swap(true, Ordering::SeqCst) {
                tables.daily.invites.push(rival.clone());
            }
            CallOutcome::Proceed
        }));
        let (status, body) = match case {
            "challenge" => {
                api(
                    &app,
                    "POST",
                    "/api/daily/challenges",
                    &ada.token,
                    random_challenge(&bo, 14),
                )
                .await
            }
            "accept" => {
                api(
                    &app,
                    "POST",
                    &format!("/api/daily/challenges/{challenge_id}/accept"),
                    &ada.token,
                    json!({ "mode": "random" }),
                )
                .await
            }
            _ => api(&app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await,
        };
        fake(&app).lock().await.before_call = None;
        assert_eq!((status, code_of(&body)), (409, "daily_full"), "{case}: {body}");
        assert!(fired.load(Ordering::SeqCst), "{case}: the write took the lock");

        let mut tx = app.db.begin(None).await.expect("a transaction");
        let held = tx
            .daily_active_count(ada.id.as_str(), app.daily.now())
            .await
            .expect("a count");
        tx.commit().await.expect("commit");
        assert_eq!(
            held,
            i64::from(DAILY_MAX_ACTIVE_GAMES),
            "{case}: Ada holds the cap, no more"
        );
        if case == "accept" {
            let (_, list) = api(&app, "GET", "/api/daily", &ada.token, Value::Null).await;
            assert_eq!(
                list["challenges"]["incoming"].as_array().map(Vec::len),
                Some(1),
                "{case}: the challenge is still open: {list}"
            );
        }
        if case == "pair" {
            let (_, list) = api(&app, "GET", "/api/daily", &cy.token, Value::Null).await;
            assert_eq!(
                list["seeks"].as_array().map(Vec::len),
                Some(1),
                "{case}: Cy's seek is back: {list}"
            );
            assert_eq!(list["games"], json!([]), "{case}: {list}");
        }
    }
}

/// R3727004: a game already lost on time counts no more toward the cap. At 20 games with one past its
/// deadline and no sweep or read of it, a challenge, an accept, a waiting seek and a pairing seek each
/// settle it first (R3727000) and go through; its opponent holds the `dailyEnded` notice.
#[tokio::test]
async fn r3727004_a_game_lost_on_time_no_longer_counts_toward_the_daily_cap() {
    use crate::support::store::feed;

    let seek = json!({ "mode": "random", "perMoveDays": 1 });
    for case in ["challenge", "accept", "seek", "pair"] {
        let (app, ada, bo) = two_friends().await;
        let cy = person(&app, 3, "Cy").await;
        befriend(&app, &ada, &cy).await;
        let overdue = daily_game(&app, &ada, &bo, 1).await;
        for _ in 1..DAILY_MAX_ACTIVE_GAMES {
            daily_game(&app, &ada, &bo, 14).await;
        }
        let mut challenge_id = String::new();
        if case == "accept" {
            let (status, body) = api(
                &app,
                "POST",
                "/api/daily/challenges",
                &cy.token,
                random_challenge(&ada, 14),
            )
            .await;
            assert_eq!(status, 201, "{case}: {body}");
            challenge_id = body["id"].as_str().expect("a challenge id").to_string();
        }
        if case == "pair" {
            let (status, body) = api(&app, "POST", "/api/daily/seeks", &cy.token, seek.clone()).await;
            assert_eq!(status, 201, "{case}: {body}");
        }
        app.daily.set_offset(MS_PER_DAY);
        let (status, body) = match case {
            "challenge" => {
                api(
                    &app,
                    "POST",
                    "/api/daily/challenges",
                    &ada.token,
                    random_challenge(&cy, 14),
                )
                .await
            }
            "accept" => {
                api(
                    &app,
                    "POST",
                    &format!("/api/daily/challenges/{challenge_id}/accept"),
                    &ada.token,
                    json!({ "mode": "random" }),
                )
                .await
            }
            _ => api(&app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await,
        };
        assert_eq!(status, 201, "{case}: {body}");
        match case {
            "challenge" => assert!(body["id"].is_string(), "{case}: {body}"),
            "seek" => assert!(body["seekId"].is_string(), "{case}: {body}"),
            _ => assert!(body["matchId"].is_string(), "{case}: {body}"),
        }
        let game = read(&app, &bo, &overdue).await;
        assert_eq!(game["over"], true, "{case}: {game}");
        assert_eq!(game["lostOnTime"], true, "{case}: {game}");
        let ended: Vec<Value> = feed(&app, &bo).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["kind"] == "dailyEnded")
            .cloned()
            .collect();
        assert_eq!(ended.len(), 1, "{case}: {ended:?}");
        assert_eq!(ended[0]["subject"], json!(overdue), "{case}: {ended:?}");
        assert_eq!(
            ended[0]["payload"]["reason"],
            json!("disconnect"),
            "{case}: {ended:?}"
        );
    }
}

// Challenges

#[tokio::test]
async fn a_daily_challenge_to_an_offline_friend_opens_and_to_a_stranger_is_refused() {
    let (app, ada, bo) = two_friends().await;
    let cy = person(&app, 3, "Cy").await;
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&bo, 7),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    let (_, theirs) = api(&app, "GET", "/api/daily", &bo.token, Value::Null).await;
    assert_eq!(
        theirs["challenges"]["incoming"][0]["from"]["profileId"],
        ada.id.as_str(),
        "{theirs}"
    );
    assert_eq!(theirs["challenges"]["incoming"][0]["perMoveDays"], 7, "{theirs}");

    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&cy, 7),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&bo, 2),
    )
    .await;
    assert_eq!((status, code_of(&body)), (422, "bad_time"), "{body}");
}

#[tokio::test]
async fn r3727007_a_block_cancels_open_daily_challenges_and_a_running_game_goes_on() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&bo, 7),
    )
    .await;
    assert_eq!(status, 201, "{body}");

    let (status, body) = api(
        &app,
        "POST",
        "/api/blocks",
        &bo.token,
        json!({ "profileId": ada.id }),
    )
    .await;
    assert!(status == 201 || status == 204, "{status} {body}");

    for who in [&ada, &bo] {
        let (_, list) = api(&app, "GET", "/api/daily", &who.token, Value::Null).await;
        assert_eq!(
            list["challenges"],
            json!({ "incoming": [], "outgoing": [] }),
            "{list}"
        );
        assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
    }
    let game = read(&app, &ada, &match_id).await;
    assert_eq!(game["over"], false, "{game}");
    let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        game["seq"].as_i64().expect("a seq"),
        "after-block",
        next_move(&game),
    )
    .await;
    assert_eq!(status, 200, "{body}");
}

// R4019000: a banned challenger's open challenge cannot be accepted and leaves the inbox;
// unbanned, it accepts again.

#[tokio::test]
async fn r4019000_a_banned_challengers_challenge_cannot_be_accepted() {
    let (app, ada, bo) = two_friends().await;
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&bo, 1),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    let id = body["id"].as_str().expect("a challenge id").to_string();

    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Banned)
            .await
            .expect("the ban");
        tx.commit().await.expect("commit");
    }

    let (status, body) = api(
        &app,
        "POST",
        &format!("/api/daily/challenges/{id}/accept"),
        &bo.token,
        json!({ "mode": "random" }),
    )
    .await;
    // 404, as to a non-friend.
    assert_eq!((status, code_of(&body)), (404, "not_found"), "{body}");
    let (_, list) = api(&app, "GET", "/api/daily", &bo.token, Value::Null).await;
    assert_eq!(list["games"], json!([]), "{list}");
    assert_eq!(
        list["challenges"],
        json!({ "incoming": [], "outgoing": [] }),
        "{list}"
    );

    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Active)
            .await
            .expect("the unban");
        tx.commit().await.expect("commit");
    }
    let (status, body) = api(
        &app,
        "POST",
        &format!("/api/daily/challenges/{id}/accept"),
        &bo.token,
        json!({ "mode": "random" }),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    assert!(body["matchId"].is_string(), "{body}");
}

// R4019000: a seek posted while a banned account's matching seek waits never pairs with it;
// the banned seek pairs again once the ban is lifted.

#[tokio::test]
async fn r4019000_a_seek_never_pairs_with_a_banned_seek() {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    let cy = person(&app, 3, "Cy").await;
    let seek = json!({ "mode": "random", "perMoveDays": 3 });

    let (status, body) = api(&app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await;
    assert_eq!(status, 201, "{body}");
    assert!(body["seekId"].is_string(), "{body}");
    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Banned)
            .await
            .expect("the ban");
        tx.commit().await.expect("commit");
    }

    let (status, body) = api(&app, "POST", "/api/daily/seeks", &bo.token, seek.clone()).await;
    assert_eq!(status, 201, "{body}");
    assert!(body["seekId"].is_string(), "no banned pairing: {body}");

    let (status, body) = api(&app, "POST", "/api/daily/seeks", &cy.token, seek.clone()).await;
    assert_eq!(status, 201, "{body}");
    assert!(body["matchId"].is_string(), "{body}");

    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Active)
            .await
            .expect("the unban");
        tx.commit().await.expect("commit");
    }
    let dan = person(&app, 4, "Dan").await;
    let (status, body) = api(&app, "POST", "/api/daily/seeks", &dan.token, seek).await;
    assert_eq!(status, 201, "{body}");
    assert!(body["matchId"].is_string(), "the unbanned seek pairs: {body}");
}

// R3727008: a running daily game holds its account from deletion

#[tokio::test]
async fn r3727008_an_account_playing_a_daily_game_is_deleted_only_once_the_game_ends() {
    for by_time in [false, true] {
        let (app, ada, bo) = two_friends().await;
        let match_id = daily_game(&app, &ada, &bo, 1).await;

        for who in [&ada, &bo] {
            let (status, body) = api(&app, "DELETE", "/api/account", &who.token, Value::Null).await;
            assert_eq!((status, code_of(&body)), (409, "conflict"), "{body}");
        }
        let game = read(&app, &bo, &match_id).await;
        assert_eq!(game["over"], false, "{game}");

        if by_time {
            // Both mulligans ran out: the game holds nothing, since the delete ends it on time first.
            app.daily.set_offset(MS_PER_DAY);
        } else {
            let seq = read(&app, &ada, &match_id).await["seq"].as_i64().expect("a seq");
            let (status, body) = send(
                &app,
                &ada,
                &match_id,
                seq,
                "ada-concedes",
                json!({ "type": "concede" }),
            )
            .await;
            assert_eq!(status, 200, "{body}");
        }
        let (status, body) = api(&app, "DELETE", "/api/account", &ada.token, Value::Null).await;
        assert_eq!(status, 204, "by time {by_time}: {body}");
        let mut tx = app.db.begin(None).await.expect("a transaction");
        let row = tx
            .matches_get(&match_id)
            .await
            .expect("a read")
            .expect("the match stays");
        tx.commit().await.expect("commit");
        assert_eq!(row.status, MatchStatus::Finished, "by time {by_time}");
    }
}

// R4621000: a finished daily game stays for the other player when one deletes their account

#[tokio::test]
async fn r4621000_a_finished_daily_game_stays_for_the_other_player_when_one_deletes_their_account() {
    let gone = json!({ "profileId": "", "username": "" });
    for purged in [false, true] {
        let (app, ada, bo) = two_friends().await;
        let match_id = daily_game(&app, &ada, &bo, 3).await;
        past_the_mulligan(&app, [&ada, &bo], &match_id).await;
        let seq = read(&app, &ada, &match_id).await["seq"].as_i64().expect("a seq");
        let (status, body) = send(
            &app,
            &ada,
            &match_id,
            seq,
            "concede",
            json!({ "type": "concede" }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(match_status(&app, &match_id).await, MatchStatus::Finished);

        let (status, body) = api(&app, "DELETE", "/api/account", &ada.token, Value::Null).await;
        assert_eq!(status, 204, "purged {purged}: {body}");
        if purged {
            assert!(purge_its_log(&app, &match_id).await > 0, "the purge took the log");
        }

        let (status, list) = api(&app, "GET", "/api/daily", &bo.token, Value::Null).await;
        assert_eq!(status, 200, "purged {purged}: {list}");
        let row = &list["games"][0];
        assert_eq!(row["matchId"], match_id.as_str(), "purged {purged}: {list}");
        assert_eq!(row["over"], true, "purged {purged}: {list}");
        assert_eq!(row["result"]["outcome"], "win", "purged {purged}: {list}");
        assert_eq!(row["opponent"], gone, "purged {purged}: {list}");

        let game = read(&app, &bo, &match_id).await;
        assert_eq!(game["opponent"], gone, "purged {purged}: {game}");
        assert_eq!(game["over"], true, "purged {purged}: {game}");
        if purged {
            assert_eq!(game["expired"], true, "{game}");
            assert_eq!(game["result"]["outcome"], "win", "{game}");
        } else {
            assert!(game["view"].is_object(), "{game}");
            assert!(!game["view"]["result"].is_null(), "{game}");
            assert!(game.get("expired").is_none(), "{game}");
        }

        let (status, body) = send(
            &app,
            &bo,
            &match_id,
            seq + 1,
            "after-the-delete",
            json!({ "type": "endTurn" }),
        )
        .await;
        assert_eq!((status, code_of(&body)), (409, "over"), "purged {purged}: {body}");
        assert_eq!(body["game"]["opponent"], gone, "purged {purged}: {body}");

        // R768: its replay still opens from Bo's seat while its log is kept.
        if !purged {
            let (status, replay) = api(
                &app,
                "GET",
                &format!("/api/replays/{match_id}"),
                &bo.token,
                Value::Null,
            )
            .await;
            assert_eq!(status, 200, "{replay}");
        }

        let (status, body) = api(
            &app,
            "POST",
            "/api/daily/challenges",
            &bo.token,
            random_challenge(&ada, 3),
        )
        .await;
        assert_eq!(status, 404, "purged {purged}: {body}");
    }
}

/// §9.13: a sweep while another runs (the Worker's cron beside the server's own loop) does nothing, so
/// no notice goes twice; the next sweep does the work.
#[tokio::test]
async fn a_sweep_while_another_runs_does_nothing() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    app.daily.set_offset(MS_PER_DAY);
    let running = app.daily.begin_sweep().expect("no sweep runs yet");
    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["settled"], 0, "{swept}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Live);
    drop(running);
    let (_, _, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(swept["settled"], 1, "{swept}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Finished);
}

/// §9.13: an accept and its game are written in one transaction, so an accept whose game fails to start
/// leaves the challenge open; a seek a failed start claimed goes back to the queue.
#[tokio::test]
async fn a_daily_game_that_fails_to_start_leaves_its_challenge_or_seek_open() {
    let (app, ada, bo) = two_friends().await;
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/challenges",
        &ada.token,
        random_challenge(&bo, 1),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    let id = body["id"].as_str().expect("a challenge id").to_string();
    let accept = format!("/api/daily/challenges/{id}/accept");
    fail_on(&app, "dailyGames.create", "the store cannot answer").await;
    let (status, body) = api(&app, "POST", &accept, &bo.token, json!({ "mode": "random" })).await;
    stop_failing(&app).await;
    assert_eq!(status, 500, "{body}");
    let (_, list) = api(&app, "GET", "/api/daily", &bo.token, Value::Null).await;
    assert_eq!(list["games"], json!([]), "{list}");
    assert_eq!(
        list["challenges"]["incoming"].as_array().map(Vec::len),
        Some(1),
        "the challenge is still open: {list}"
    );
    let (status, body) = api(&app, "POST", &accept, &bo.token, json!({ "mode": "random" })).await;
    assert_eq!(status, 201, "{body}");

    let seek = json!({ "mode": "random", "perMoveDays": 3 });
    let (status, body) = api(&app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await;
    assert_eq!(status, 201, "{body}");
    assert!(body["seekId"].is_string(), "{body}");
    fail_on(&app, "dailyGames.create", "the store cannot answer").await;
    let (status, body) = api(&app, "POST", "/api/daily/seeks", &bo.token, seek.clone()).await;
    stop_failing(&app).await;
    assert_eq!(status, 500, "{body}");
    let (_, list) = api(&app, "GET", "/api/daily", &ada.token, Value::Null).await;
    assert_eq!(
        list["seeks"].as_array().map(Vec::len),
        Some(1),
        "Ada's seek is back: {list}"
    );
    let (status, body) = api(&app, "POST", "/api/daily/seeks", &bo.token, seek).await;
    assert_eq!(status, 201, "{body}");
    assert!(body["matchId"].is_string(), "it pairs with Ada's seek: {body}");
}

async fn match_status(app: &Arc<App>, match_id: &str) -> MatchStatus {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let row = tx
        .matches_get(match_id)
        .await
        .expect("a read")
        .expect("the match row");
    tx.commit().await.expect("commit");
    row.status
}

/// §9.13: a game over whose result's write failed is written by the next sweep, so its match is never
/// left `live` with no result.
#[tokio::test]
async fn a_daily_result_whose_write_failed_is_written_by_the_next_sweep() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    let seq = read(&app, &ada, &match_id).await["seq"].as_i64().expect("a seq");
    fail_on(&app, "results.insert", "the store cannot answer").await;
    let (status, body) = send(
        &app,
        &ada,
        &match_id,
        seq,
        "ada-concedes",
        json!({ "type": "concede" }),
    )
    .await;
    stop_failing(&app).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Live);

    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["settled"], 1, "{swept}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Finished);
    let (_, _, again) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(again["settled"], 0, "nothing is left to write: {again}");
}

/// R679: a daily game a Glitch voids is forgotten as a live one is: no result, match row, log or daily
/// game left, out of both lists, and neither account held from deletion by it.
#[tokio::test]
async fn r679_a_daily_game_a_glitch_voids_is_forgotten_and_holds_neither_account() {
    install_test_cards();
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    // Both decks become ones the void opens in (Quickdraw), so whichever seat takes the first turn holds it.
    {
        let mut data = fake_lock(&app).await;
        let row = data
            .tables
            .matches
            .iter_mut()
            .find(|row| row.id == match_id)
            .expect("the match row");
        row.decks = (fake_deck(&[TEST_GLITCH_VOID]), fake_deck(&[TEST_GLITCH_VOID]));
    }
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    let glitch = game["view"]["you"]["hand"]
        .as_array()
        .and_then(|hand| hand.iter().find(|card| card["defId"] == TEST_GLITCH_VOID))
        .and_then(|card| card["instanceId"].as_str())
        .unwrap_or_else(|| panic!("the void opens in hand: {game}"))
        .to_string();
    let seq = game["seq"].as_i64().expect("a seq");
    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        seq,
        "the-void",
        json!({ "type": "play", "instanceId": glitch }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(
        body["view"]["result"],
        json!({ "winner": "draw", "reason": "voided" }),
        "{body}"
    );

    {
        let data = fake_lock(&app).await;
        let tables = &data.tables;
        assert!(
            tables.matches.iter().all(|row| row.id != match_id),
            "the match row is forgotten"
        );
        assert!(
            tables.match_actions.iter().all(|row| row.match_id != match_id),
            "and its log"
        );
        assert!(
            tables.daily.games.iter().all(|row| row.match_id != match_id),
            "and its daily game"
        );
        assert!(tables.results.is_empty(), "no result is written");
    }
    for who in [&ada, &bo] {
        let (status, list) = api(&app, "GET", "/api/daily", &who.token, Value::Null).await;
        assert_eq!(status, 200, "{list}");
        assert_eq!(list["games"], json!([]), "{list}");
        let (status, body) = api(
            &app,
            "GET",
            &format!("/api/daily/games/{match_id}"),
            &who.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 404, "{body}");
    }
    let (status, body) = api(&app, "DELETE", "/api/account", &bo.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
    clear_overrides();
}

// R3727005: a game keeps the catalog it started on

const PLAYED_ON: &str = "v-daily-pinned";

#[tokio::test]
async fn r3727005_a_daily_game_plays_on_its_catalog_after_a_patch_ships_and_its_replay_hashes() {
    // As `actor/pinned.rs` deploys: the cards as shipped, then the next build's, every card priced past
    // any mana.
    jackioh_cards::register_all();
    let shipped: CardDefs = jackioh_engine::catalog::registered_catalog().clone();
    register_shipped(vec![ShippedCatalog::new(
        PLAYED_ON,
        shipped.clone(),
        IndexMap::new(),
    )]);
    let mut priced_out = shipped;
    for def in priced_out.values_mut() {
        def.cost = CardCost::Fixed(jackioh_engine::config::MAX_MANA + 1);
    }
    register_catalog(priced_out);

    let mut catalog = load_catalog(LoadCatalogOptions {
        version: None,
        json: None,
    })
    .await
    .expect("the catalog");
    catalog.version = PLAYED_ON.to_string();
    let first = test_app_with(TestAppOptions {
        skip_fixtures: true,
        catalog: Some(catalog),
        ..TestAppOptions::default()
    })
    .await;
    let mut ada = person(&first, 1, "Ada").await;
    let mut bo = person(&first, 2, "Bo").await;
    befriend(&first, &ada, &bo).await;
    let match_id = daily_game(&first, &ada, &bo, 1).await;

    let app = test_app_with(TestAppOptions {
        skip_fixtures: true,
        db: Some(first.db.clone()),
        ..TestAppOptions::default()
    })
    .await;
    for who in [&mut ada, &mut bo] {
        who.token = sign_in_again(&app, who);
    }
    assert_ne!(app.catalog.version, PLAYED_ON);
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    // A card is played at its old price, which the new build would refuse: turns end until a seat can pay.
    let mut found = None;
    for n in 0..12 {
        let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
        let game = read(&app, on_move, &match_id).await;
        assert_eq!(game["catalogVersion"], PLAYED_ON, "{game}");
        assert_eq!(game["olderCatalog"], true, "{game}");
        let play = game["legal"]
            .as_array()
            .and_then(|legal| legal.iter().find(|action| action["type"] == "play").cloned());
        if let Some(play) = play {
            found = Some((on_move, game, play));
            break;
        }
        one_move(&app, [&ada, &bo], &match_id, 200 + n).await;
    }
    let (on_move, game, play) = found.expect("a card the started-on catalog lets a seat play");
    let seq = game["seq"].as_i64().expect("a seq");
    let (status, body) = send(&app, on_move, &match_id, seq, "pinned-play", play).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = send(
        &app,
        on_move,
        &match_id,
        seq + 1,
        "pinned-concede",
        json!({ "type": "concede" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");

    let (status, replay) = api(
        &app,
        "GET",
        &format!("/api/replays/{match_id}"),
        &ada.token,
        Value::Null,
    )
    .await;
    assert_eq!(status, 200, "{replay}");
    clear_overrides();
}

// Telling a player it's their move

#[tokio::test]
async fn the_sweep_emails_once_per_account_and_none_when_off_or_without_email() {
    let (quiet, ada, bo) = two_friends().await;
    let cy = person(&quiet, 3, "Cy").await;
    fake(&quiet).lock().await.seed_profile(json!({
        "id": "00000000-0000-4000-8000-000000000004",
        "userId": "user-4",
        "status": "active",
        "username": "Dee",
        "usernameTag": 4,
        "usernamePrompted": true,
        "email": "",
    }));
    let dee = Account {
        id: "00000000-0000-4000-8000-000000000004".to_string(),
        name: "Dee#4".to_string(),
        token: add_user(&quiet, "user-4", "", true),
    };
    befriend(&quiet, &cy, &dee).await;
    daily_game(&quiet, &ada, &bo, 1).await;
    daily_game(&quiet, &ada, &bo, 3).await;
    daily_game(&quiet, &cy, &dee, 1).await;
    let (status, body) = api(
        &quiet,
        "PUT",
        "/api/daily/settings",
        &bo.token,
        json!({ "emailOn": false }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["emailOn"], false, "{body}");

    let (mail_api, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions {
            mail_api: Some(format!("{mail_api}/emails")),
            ..TestAppOptions::default()
        },
    )
    .await;
    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["emailed"], 2, "Ada and Cy, once each: {swept}");

    let mails: Vec<(HeaderMap, Value)> = seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(_, headers, body)| {
            (
                headers.clone(),
                serde_json::from_slice(body).expect("a JSON mail"),
            )
        })
        .collect();
    let to: Vec<&str> = mails
        .iter()
        .filter_map(|(_, mail)| mail["to"][0].as_str())
        .collect();
    assert_eq!(to.len(), 2, "{to:?}");
    assert!(
        to.contains(&format!("{}@example.test", ada.id).as_str()),
        "{to:?}"
    );
    assert!(to.contains(&format!("{}@example.test", cy.id).as_str()), "{to:?}");
    let (headers, to_ada) = mails
        .iter()
        .find(|(_, mail)| mail["to"][0] == format!("{}@example.test", ada.id).as_str())
        .expect("Ada's mail");
    assert_eq!(headers["authorization"], "Bearer re_test_player_mail");
    assert_eq!(
        to_ada["subject"], "Your move in 2 JackiOh daily games",
        "{to_ada}"
    );
    assert_eq!(
        to_ada["text"]
            .as_str()
            .map(|text| text.matches("- Your game against Bo#2: http").count()),
        Some(2),
        "{to_ada}"
    );
    assert!(
        to_ada["headers"]["List-Unsubscribe"]
            .as_str()
            .is_some_and(|value| value.contains("/api/daily/unsubscribe?token="))
    );
    assert_eq!(
        to_ada["headers"]["List-Unsubscribe-Post"],
        "List-Unsubscribe=One-Click"
    );

    // The gap holds: a second sweep at once sends none.
    let (_, _, again) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(again["emailed"], 0, "{again}");

    // Opening the link changes nothing (RFC 8058 §1: a mail scanner follows every link): its page's
    // button posts the one-click.
    let token = to_ada["headers"]["List-Unsubscribe"]
        .as_str()
        .and_then(|value| value.split("token=").nth(1))
        .map(|token| token.trim_end_matches('>').to_string())
        .expect("a token");
    let link = format!("/api/daily/unsubscribe?token={token}");
    let (status, _headers, page) = call(&app, "GET", &link, None, Value::Null).await;
    assert_eq!(status, 200, "{page}");
    assert!(
        page.as_str().is_some_and(|page| page.contains("method=\"post\"")
            && page.contains("name=\"List-Unsubscribe\" value=\"One-Click\"")),
        "{page}"
    );
    let ada_token = sign_in_again(&app, &ada);
    let (_, settings) = api(&app, "GET", "/api/daily/settings", &ada_token, Value::Null).await;
    assert_eq!(settings["emailOn"], true, "{settings}");

    let mut one_click = json_request(
        "POST",
        &format!("/api/daily/unsubscribe?token={token}"),
        &Value::Null,
        None,
        None,
    );
    one_click.headers_mut().insert(
        "content-type",
        axum::http::HeaderValue::from_static("application/x-www-form-urlencoded"),
    );
    *one_click.body_mut() = axum::body::Body::from("List-Unsubscribe=One-Click");
    let (status, _headers, body) = send_request(&app, one_click).await;
    assert_eq!(status, 200, "{body}");
    let (_, settings) = api(&app, "GET", "/api/daily/settings", &ada_token, Value::Null).await;
    assert_eq!(settings["emailOn"], false, "{settings}");

    // And as §3.1 asks, `multipart/form-data`.
    let (status, settings) = api(
        &app,
        "PUT",
        "/api/daily/settings",
        &ada_token,
        json!({ "emailOn": true }),
    )
    .await;
    assert_eq!((status, &settings["emailOn"]), (200, &json!(true)), "{settings}");
    let mut multipart = json_request("POST", &link, &Value::Null, None, None);
    multipart.headers_mut().insert(
        "content-type",
        axum::http::HeaderValue::from_static("multipart/form-data; boundary=jackioh"),
    );
    *multipart.body_mut() = axum::body::Body::from(
        "--jackioh\r\nContent-Disposition: form-data; name=\"List-Unsubscribe\"\r\n\r\nOne-Click\r\n--jackioh--\r\n",
    );
    let (status, _headers, body) = send_request(&app, multipart).await;
    assert_eq!(status, 200, "{body}");
    let (_, settings) = api(&app, "GET", "/api/daily/settings", &ada_token, Value::Null).await;
    assert_eq!(settings["emailOn"], false, "{settings}");
}

/// #4016 (item 17 of #3897: template injection): the daily mail sends no HTML part, and the unsubscribe
/// page's body is one of its fixed strings whatever `token` it is sent, `<script>` included. The game
/// lines are plain text (§9.4, R1432), so nothing needs escaping; the handler UUID-parses the token
/// before it reaches the page.
#[tokio::test]
async fn daily_email_has_no_html_part_and_unsubscribe_page_reflects_no_token() {
    let (quiet, ada, bo) = two_friends().await;
    let match_id = daily_game(&quiet, &ada, &bo, 1).await;

    let (mail_api, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions {
            mail_api: Some(format!("{mail_api}/emails")),
            ..TestAppOptions::default()
        },
    )
    .await;
    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(status, 200, "{swept}");
    assert!(swept["emailed"].as_u64().unwrap_or_default() >= 1, "{swept}");

    let mails: Vec<Value> = seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(_, _, body)| serde_json::from_slice(body).expect("a JSON mail"))
        .collect();
    // No HTML part is ever sent. If one is added, this test must grow escaping asserts for the opponent
    // username and the match id.
    for mail in &mails {
        assert!(mail.get("html").is_none(), "{mail}");
    }
    let text = mails
        .iter()
        .filter_map(|mail| mail["text"].as_str())
        .find(|text| text.contains(match_id.as_str()))
        .expect("a mail listing the game");
    assert!(text.contains("- Your game against "), "{text}");

    let page_of = |body: &str| {
        format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>JackiOh</title></head><body>{body}</body></html>"
        )
    };
    let not_ours = page_of(
        "<p>That link is not one of ours any more. You can turn daily game emails off from the Daily screen.</p>",
    );
    for token in [
        String::new(),
        "not-a-uuid".to_string(),
        "%3Cscript%3Ealert(1)%3C%2Fscript%3E".to_string(),
    ] {
        let (status, _headers, body) = call(
            &app,
            "GET",
            &format!("/api/daily/unsubscribe?token={token}"),
            None,
            Value::Null,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let body = body.as_str().expect("an HTML page");
        assert_eq!(body, not_ours, "{body}");
        assert!(!body.contains("alert(1)"), "{body}");
        assert!(!body.contains("<script>"), "{body}");
    }

    let token = uuid::Uuid::new_v4().to_string();
    let (status, _headers, body) = call(
        &app,
        "GET",
        &format!("/api/daily/unsubscribe?token={token}"),
        None,
        Value::Null,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body.as_str().expect("an HTML page"),
        page_of(&format!(
            "<p>Stop the emails about your daily games?</p>\
             <form method=\"post\" action=\"/api/daily/unsubscribe?token={token}\">\
             <input type=\"hidden\" name=\"List-Unsubscribe\" value=\"One-Click\">\
             <button type=\"submit\">Turn off daily game emails</button></form>"
        )),
        "{body}"
    );

    let (status, _headers, body) = call(
        &app,
        "POST",
        "/api/daily/unsubscribe?token=%3Cscript%3Ealert(1)%3C%2Fscript%3E",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body.as_str().expect("an HTML page"), not_ours, "{body}");

    // #4838: a URN UUID token gets the not-ours page (200, not 500).
    let (status, _headers, body) = call(
        &app,
        "POST",
        "/api/daily/unsubscribe?token=urn:uuid:67e55044-10b1-426f-9247-bb680e5fe0c8",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body.as_str().expect("an HTML page"), not_ours, "{body}");
}

/// A raw P-256 pair, base64url, as `daily::webpush`'s own tests cut it from a PKCS#8 document.
fn vapid_pair() -> (String, String) {
    let pkcs8 = signature::EcdsaKeyPair::generate_pkcs8(
        &signature::ECDSA_P256_SHA256_FIXED_SIGNING,
        &SystemRandom::new(),
    )
    .expect("a document");
    let bytes = pkcs8.as_ref();
    (
        URL_SAFE_NO_PAD.encode(&bytes[36..68]),
        URL_SAFE_NO_PAD.encode(&bytes[bytes.len() - 65..]),
    )
}

fn browser_keys() -> (String, String) {
    let rng = SystemRandom::new();
    let private = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).expect("a key");
    let public = private.compute_public_key().expect("its public key");
    let mut auth = [0_u8; 16];
    rng.fill(&mut auth).expect("random bytes");
    (
        URL_SAFE_NO_PAD.encode(public.as_ref()),
        URL_SAFE_NO_PAD.encode(auth),
    )
}

/// A device whose push service answers `status`, and one answering 201, are pushed. Returns the service's
/// base URL and the endpoints left.
async fn push_answered(status: StatusCode) -> (String, Vec<String>) {
    let (push_api, seen) = fake_service(status).await;
    let app = app_with(
        None,
        TestAppOptions {
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    let (status, settings) = api(&app, "GET", "/api/daily/settings", &ada.token, Value::Null).await;
    assert_eq!(status, 200, "{settings}");
    assert!(settings["vapidPublicKey"].is_string(), "{settings}");
    for (n, path) in [(1, "gone"), (2, "live")] {
        let (p256dh, auth) = browser_keys();
        let mut tx = app.db.begin(None).await.expect("a transaction");
        tx.push_subs_add(&PushSubRow {
            id: format!("sub-{n}"),
            profile_id: ada.id.clone(),
            endpoint: format!("{push_api}/push/{n}/{path}"),
            p256dh,
            auth,
            created_at: n,
        })
        .await
        .expect("a subscription");
        tx.commit().await.expect("commit");
    }

    daily_game(&app, &bo, &ada, 1).await;
    notifier_idle(&app).await;
    let pushed: Vec<(String, HeaderMap)> = seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(path, headers, _)| (path.clone(), headers.clone()))
        .collect();
    assert_eq!(pushed.len(), 2, "{pushed:?}");
    for (_, headers) in &pushed {
        assert_eq!(headers["content-encoding"], "aes128gcm");
        assert!(
            headers["authorization"]
                .to_str()
                .is_ok_and(|value| value.starts_with("vapid t="))
        );
    }
    let left = push_endpoints(&app, &ada).await;
    (push_api, left)
}

#[tokio::test]
async fn a_push_subscription_answered_410_is_deleted() {
    let (push_api, left) = push_answered(StatusCode::GONE).await;
    assert_eq!(left, vec![format!("{push_api}/push/2/live")]);
}

/// §9.13, #3844: a subscription its push service answers 403, as after the VAPID keys change, is
/// deleted too, not retried every sweep.
#[tokio::test]
async fn a_push_subscription_answered_403_is_deleted() {
    let (push_api, left) = push_answered(StatusCode::FORBIDDEN).await;
    assert_eq!(left, vec![format!("{push_api}/push/2/live")]);
}

#[tokio::test]
async fn a_push_subscription_answered_404_is_deleted() {
    let (push_api, left) = push_answered(StatusCode::NOT_FOUND).await;
    assert_eq!(left, vec![format!("{push_api}/push/2/live")]);
}

/// §9.13, #3844: a throttled push (429) is retried by the next sweep, so no row goes: only 404, 410
/// and 403 delete.
#[tokio::test]
async fn a_push_subscription_answered_429_is_kept() {
    let (push_api, left) = push_answered(StatusCode::TOO_MANY_REQUESTS).await;
    assert_eq!(
        left,
        vec![
            format!("{push_api}/push/1/gone"),
            format!("{push_api}/push/2/live")
        ]
    );
}

/// R5725000: a push carries only `title`, `body` and `url`, never a seed or a hand's card.
#[tokio::test]
async fn r5725000_a_push_carries_only_its_title_body_and_url() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    let other_id = daily_game(&app, &bo, &ada, 7).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let mut secrets = Vec::new();
    for who in [&ada, &bo] {
        let game = read(&app, who, &match_id).await;
        for card in game["view"]["you"]["hand"].as_array().expect("a hand") {
            for key in ["defId", "instanceId"] {
                secrets.push(card[key].as_str().expect("an id").to_string());
            }
        }
    }
    assert!(!secrets.is_empty(), "the hands hold cards");
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let row = tx
        .matches_get(&match_id)
        .await
        .expect("a read")
        .expect("the match");
    tx.commit().await.expect("commit");
    assert!(!row.seed.is_empty() && row.seed != match_id);
    secrets.push(row.seed);

    let now = now_ms();
    let waiting = |id: &str| WaitingGame {
        match_id: id.to_string(),
        since: now,
        deadline: now + 3 * MS_PER_DAY,
    };
    let input = |waiting: Vec<WaitingGame>| NotifyInput {
        email_on: false,
        has_email: false,
        push_devices: 1,
        last_email_at: None,
        last_push_at: None,
        waiting,
    };
    let one = decide_notify(&input(vec![waiting(&match_id)]), now);
    let two = decide_notify(&input(vec![waiting(&match_id), waiting(&other_id)]), now);
    assert!(one.push && two.push);
    for (plan, title, url) in [
        (
            one,
            "Your move in a JackiOh daily game",
            format!("/daily/{match_id}"),
        ),
        (two, "Your move in 2 JackiOh daily games", "/daily".to_string()),
    ] {
        let payload = push_payload(&plan);
        let object = payload.as_object().expect("an object");
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["body", "title", "url"]);
        assert!(object.values().all(Value::is_string), "{payload}");
        assert_eq!(object["title"], title);
        assert_eq!(object["url"], url);
        assert_eq!(object["body"], "Open JackiOh to play your move.");
        // An instance id (`c12`) could match hex in the url's match id.
        let text = payload.to_string().replace(&match_id, "");
        for secret in &secrets {
            assert!(!text.contains(secret.as_str()), "{secret} in {text}");
        }
    }
}

async fn push_endpoints(app: &Arc<App>, who: &Account) -> Vec<String> {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let held = tx.push_subs_of(&who.id).await.expect("a read");
    tx.commit().await.expect("commit");
    held.into_iter().map(|row| row.endpoint).collect()
}

/// §9.8: `POST /api/daily/push` keeps an endpoint only at a browser's push service, so a player cannot
/// aim the server's pushes at an address, a local host or a name of their own.
#[tokio::test]
async fn a_push_endpoint_not_at_a_browsers_push_service_is_refused() {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let (p256dh, auth) = browser_keys();
    let keys = json!({ "p256dh": p256dh, "auth": auth });
    for endpoint in [
        "https://169.254.169.254/latest/meta-data",
        "https://127.0.0.1:8787/daily-sweep",
        "https://localhost/daily-sweep",
        "https://push.example.net/send/abc",
        "https://fcm.googleapis.com.example.net/send/abc",
        "http://fcm.googleapis.com/fcm/send/abc",
    ] {
        let (status, body) = api(
            &app,
            "POST",
            "/api/daily/push",
            &ada.token,
            json!({ "endpoint": endpoint, "keys": keys }),
        )
        .await;
        assert_eq!(
            (status, code_of(&body)),
            (400, "bad_request"),
            "{endpoint}: {body}"
        );
    }
    assert!(push_endpoints(&app, &ada).await.is_empty());

    let browser = "https://fcm.googleapis.com/fcm/send/abc:APA91b";
    let (status, body) = api(
        &app,
        "POST",
        "/api/daily/push",
        &ada.token,
        json!({ "endpoint": browser, "keys": keys }),
    )
    .await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(push_endpoints(&app, &ada).await, vec![browser.to_string()]);
}

/// §9.13 (PU12): a subscription added past `PUSH_MAX_DEVICES` replaces the account's oldest, at the POST.
#[tokio::test]
async fn a_subscription_added_past_push_max_devices_replaces_the_oldest_at_once() {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let (p256dh, auth) = browser_keys();
    let keys = json!({ "p256dh": p256dh, "auth": auth });
    let endpoints: Vec<String> = (0..=PUSH_MAX_DEVICES)
        .map(|device| format!("https://fcm.googleapis.com/fcm/send/device-{device}"))
        .collect();
    for (device, endpoint) in endpoints.iter().enumerate() {
        app.daily
            .set_offset(i64::try_from(device).expect("a few devices") * 1000);
        let (status, body) = api(
            &app,
            "POST",
            "/api/daily/push",
            &ada.token,
            json!({ "endpoint": endpoint, "keys": keys }),
        )
        .await;
        assert_eq!(status, 204, "{body}");
    }
    assert_eq!(push_endpoints(&app, &ada).await, endpoints[1..].to_vec());
}

/// §9.8: a push follows no redirect, so a push service's answer cannot send it on anywhere else.
#[tokio::test]
async fn a_push_follows_no_redirect() {
    let (elsewhere, seen) = fake_service(StatusCode::GONE).await;
    let landing = format!("{elsewhere}/landed");
    let hops = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&hops);
    let router = Router::new().route(
        "/{*rest}",
        axum::routing::post(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            let landing = landing.clone();
            async move {
                (
                    StatusCode::TEMPORARY_REDIRECT,
                    [(axum::http::header::LOCATION, landing)],
                )
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a local port");
    let hop = format!("http://{}/push/hop", listener.local_addr().expect("its address"));
    tokio::spawn(async move { axum::serve(listener, router).await });

    let app = app_with(
        None,
        TestAppOptions {
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    let (p256dh, auth) = browser_keys();
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.push_subs_add(&PushSubRow {
        id: "sub-hop".to_string(),
        profile_id: ada.id.clone(),
        endpoint: hop.clone(),
        p256dh,
        auth,
        created_at: 1,
    })
    .await
    .expect("a subscription");
    tx.commit().await.expect("commit");

    // Her device is pushed, and the redirect it is answered is not followed. A redirect is no 404 or
    // 410, so the subscription stays.
    daily_game(&app, &bo, &ada, 1).await;
    notifier_idle(&app).await;
    assert_eq!(hops.load(Ordering::SeqCst), 1, "the push service is asked");
    assert!(seen.lock().expect("the requests").is_empty());
    assert_eq!(push_endpoints(&app, &ada).await, vec![hop]);
}

async fn subscribe(app: &Arc<App>, who: &Account, n: i64, endpoint: String) {
    let (p256dh, auth) = browser_keys();
    let mut tx = app.db.begin(None).await.expect("a transaction");
    tx.push_subs_add(&PushSubRow {
        id: format!("sub-{n}"),
        profile_id: who.id.clone(),
        endpoint,
        p256dh,
        auth,
        created_at: n,
    })
    .await
    .expect("a subscription");
    tx.commit().await.expect("commit");
}

async fn notify_row(app: &Arc<App>, who: &Account) -> DailyNotifyRow {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let row = tx.daily_notify_get(&who.id).await.expect("a read");
    tx.commit().await.expect("commit");
    row
}

#[tokio::test]
async fn a_move_is_answered_before_its_email_goes_and_the_email_still_arrives() {
    let (mail_api, seen, gate) = held_service(StatusCode::OK).await;
    let app = app_with(
        None,
        TestAppOptions {
            mail_api: Some(format!("{mail_api}/emails")),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;

    let match_id = answers_at_once("the accept", daily_game(&app, &ada, &bo, 1)).await;
    eventually("the first mail reached the service", || {
        seen.lock().expect("the requests").len() == 1
    })
    .await;
    answers_at_once("the moves", async {
        past_the_mulligan(&app, [&ada, &bo], &match_id).await;
        one_move(&app, [&ada, &bo], &match_id, 1).await;
    })
    .await;
    assert_eq!(seen.lock().expect("the requests").len(), 1);

    gate.add_permits(1);
    notifier_idle(&app).await;
    // Bo's mail, held since the mulligan, and the mail of whoever holds the move now: the task reaches Ada
    // only after the turn has passed, so she is mailed only when the move passed to her.
    let (holding, _) = holder(&app, [&ada, &bo], &match_id).await;
    let mailed = [&bo, holding];
    let mut expected: Vec<String> = mailed
        .iter()
        .map(|who| format!("{}@example.test", who.id))
        .collect();
    expected.sort();
    expected.dedup();
    let mut to: Vec<String> = seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(_, _, body)| {
            let mail: Value = serde_json::from_slice(body).expect("a JSON mail");
            mail["to"][0].as_str().unwrap_or_default().to_string()
        })
        .collect();
    to.sort();
    assert_eq!(to, expected);
    for who in mailed {
        assert!(notify_row(&app, who).await.last_email_at.is_some());
    }
}

/// §9.13: with the push service failing, the player a game waits on is not held up on any action: a failed
/// push is never marked.
#[tokio::test]
async fn a_failing_push_service_never_holds_the_actions_of_the_player_it_waits_on() {
    let (push_api, seen, gate) = held_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    let app = app_with(
        None,
        TestAppOptions {
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;

    answers_at_once("the first accept", daily_game(&app, &bo, &ada, 1)).await;
    eventually("Ada's push reached the service", || {
        seen.lock().expect("the requests").len() == 1
    })
    .await;
    let second = answers_at_once("the second accept", daily_game(&app, &bo, &ada, 3)).await;
    let third = answers_at_once("the third accept", daily_game(&app, &bo, &ada, 7)).await;
    answers_at_once("Ada's first action", one_move(&app, [&ada, &bo], &second, 1)).await;
    answers_at_once("Ada's second action", one_move(&app, [&ada, &bo], &third, 2)).await;

    gate.add_permits(1);
    notifier_idle(&app).await;
    assert_eq!(notify_row(&app, &ada).await.last_push_at, None);
}

/// §9.13: a profile waiting for the notifier's task is not queued again, so two moves before the
/// task reaches it decide for it once.
#[tokio::test]
async fn a_profile_queued_twice_before_the_task_reaches_it_is_notified_once() {
    let (push_api, seen, gate) = held_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    let app = app_with(
        None,
        TestAppOptions {
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;

    let first = answers_at_once("the first accept", daily_game(&app, &bo, &ada, 1)).await;
    eventually("Ada's push reached the service", || {
        seen.lock().expect("the requests").len() == 1
    })
    .await;
    answers_at_once("Bo's move", one_move(&app, [&bo, &ada], &first, 1)).await;
    let second = answers_at_once("the second accept", daily_game(&app, &bo, &ada, 3)).await;
    answers_at_once("Bo's second move", one_move(&app, [&bo, &ada], &second, 2)).await;

    gate.add_permits(1);
    notifier_idle(&app).await;
    assert_eq!(seen.lock().expect("the requests").len(), 2);
}

/// Takes `n` of the UTC day's player emails, as that many sends would (#3843).
async fn spend_emails(app: &Arc<App>, day: i64, n: i32) {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    for k in 1..=n {
        assert!(
            tx.daily_email_claim(day, DAILY_PLAYER_EMAILS_PER_DAY)
                .await
                .expect("a claim"),
            "email {k} of {n} was free"
        );
    }
    tx.commit().await.expect("commit");
}

fn requests_to(seen: &Requests, path: &str) -> usize {
    seen.lock()
        .expect("the requests")
        .iter()
        .filter(|(at, _, _)| at == path)
        .count()
}

/// §9.13, #3843: once the UTC day's `DAILY_PLAYER_EMAILS_PER_DAY` are spent, a restarted server's sweep
/// sends no email and still pushes, logs the cap once, and marks no email sent, so the next day's sweep
/// sends both.
#[tokio::test]
async fn past_the_days_player_email_cap_the_sweep_still_pushes_and_the_next_day_emails() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (service, seen) = fake_service(StatusCode::OK).await;
    subscribe(&quiet, &ada, 1, format!("{service}/push/1/ada")).await;
    subscribe(&quiet, &bo, 2, format!("{service}/push/2/bo")).await;
    let now = quiet.daily.now();
    let today = utc_day_bounds(now).0;
    spend_emails(&quiet, today, DAILY_PLAYER_EMAILS_PER_DAY).await;

    // A restart: the cap is the store's, not the process's.
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions {
            mail_api: Some(format!("{service}/emails")),
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let logs = record_logs();
    let swept = sweep(&app, now).await.expect("a sweep");
    assert_eq!((swept.emailed, swept.pushed), (0, 2));
    assert_eq!(requests_to(&seen, "/emails"), 0);
    assert_eq!(logs.named("daily.email.capped").len(), 1, "{:?}", logs.entries());
    for who in [&ada, &bo] {
        let row = notify_row(&app, who).await;
        assert_eq!((row.last_email_at, row.last_push_at), (None, Some(now)));
    }

    let tomorrow = now + MS_PER_DAY;
    let swept = sweep(&app, tomorrow).await.expect("a sweep");
    assert_eq!((swept.emailed, swept.pushed), (2, 0));
    assert_eq!(requests_to(&seen, "/emails"), 2);
    for who in [&ada, &bo] {
        assert_eq!(notify_row(&app, who).await.last_email_at, Some(tomorrow));
    }
    assert_eq!(logs.named("daily.email.capped").len(), 1);
}

/// §9.13, #3843: the after-move task and the sweep take from one count: with one email of the day left, a
/// start that waits on both players emails one, and the sweep after it emails nobody.
#[tokio::test]
async fn the_after_move_queue_and_the_sweep_share_the_days_player_email_cap() {
    let (service, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        None,
        TestAppOptions {
            mail_api: Some(format!("{service}/emails")),
            ..TestAppOptions::default()
        },
    )
    .await;
    // Noon UTC, so the day cannot turn between the start and the sweep.
    let real = app.daily.now();
    app.daily
        .set_offset(utc_day_bounds(real).0 + MS_PER_DAY / 2 - real);
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    spend_emails(
        &app,
        utc_day_bounds(app.daily.now()).0,
        DAILY_PLAYER_EMAILS_PER_DAY - 1,
    )
    .await;

    daily_game(&app, &ada, &bo, 3).await;
    notifier_idle(&app).await;
    assert_eq!(seen.lock().expect("the requests").len(), 1);
    let mut emailed = 0;
    for who in [&ada, &bo] {
        emailed += usize::from(notify_row(&app, who).await.last_email_at.is_some());
    }
    assert_eq!(emailed, 1);

    let swept = sweep(&app, app.daily.now()).await.expect("a sweep");
    assert_eq!(swept.emailed, 0);
    assert_eq!(seen.lock().expect("the requests").len(), 1);
}

/// §9.13, #3843: an email the mail service refused gives its place back, so an outage spends none of
/// the day's `DAILY_PLAYER_EMAILS_PER_DAY`.
#[tokio::test]
async fn an_email_the_mail_service_refused_spends_none_of_the_days_cap() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (service, seen) = fake_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions {
            mail_api: Some(format!("{service}/emails/gone")),
            ..TestAppOptions::default()
        },
    )
    .await;
    let now = app.daily.now();
    let swept = sweep(&app, now).await.expect("a sweep");
    assert_eq!(swept.emailed, 0);
    assert_eq!(requests_to(&seen, "/emails/gone"), 2);

    let today = utc_day_bounds(now).0;
    spend_emails(&app, today, DAILY_PLAYER_EMAILS_PER_DAY).await;
    let mut tx = app.db.begin(None).await.expect("a transaction");
    assert!(
        !tx.daily_email_claim(today, DAILY_PLAYER_EMAILS_PER_DAY)
            .await
            .expect("a claim")
    );
    tx.commit().await.expect("commit");
}

/// §9.13: the after-move task and the sweep deciding for one profile at once send one email and one push.
/// The task's send holds the profile's lock across decide, send and mark-sent; the sweep waits on it, then
/// re-reads fresh state and finds nothing due.
#[tokio::test]
async fn the_after_move_task_and_the_sweep_send_one_profile_one_email_and_push() {
    let (mail_api, mail_seen, mail_gate) = held_service(StatusCode::OK).await;
    let (push_api, push_seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        None,
        TestAppOptions {
            mail_api: Some(format!("{mail_api}/emails")),
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;
    subscribe(&app, &bo, 2, format!("{push_api}/push/2/bo")).await;

    answers_at_once("the accept", daily_game(&app, &ada, &bo, 1)).await;
    eventually("Bo's mail reached the service", || {
        mail_seen.lock().expect("the requests").len() == 1
    })
    .await;

    // The sweep starts while that send is held: it collides with the task on Bo.
    let sweep = tokio::spawn({
        let app = Arc::clone(&app);
        async move { sweep(&app, app.daily.now()).await }
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    // The sweep cannot finish while the gate is closed: its sends stall, or it waits on the acceptor's
    // lock. Which holder it reaches first is the seats' coin toss, so the challenger's mail may have gone.
    assert!(!sweep.is_finished(), "the sweep collides instead of finishing");
    assert!(
        (1..=2).contains(&mail_seen.lock().expect("the requests").len()),
        "one or two mails while gated: {:?}",
        mail_seen.lock().expect("the requests").len()
    );

    mail_gate.add_permits(1);
    let swept = sweep.await.expect("the sweep").expect("a sweep");
    notifier_idle(&app).await;

    // One email per recipient and one push per device, however the two collided: the sweep sent the
    // challenger's notices, or waited on the queue's locks and sent none.
    assert_eq!(mail_seen.lock().expect("the requests").len(), 2);
    let mut to: Vec<String> = mail_seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(_, _, body)| {
            serde_json::from_slice::<Value>(body).expect("a JSON mail")["to"][0]
                .as_str()
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    to.sort();
    assert_eq!(
        to,
        vec![
            format!("{}@example.test", ada.id),
            format!("{}@example.test", bo.id)
        ]
    );
    let mut paths: Vec<String> = push_seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(path, _, _)| path.clone())
        .collect();
    paths.sort();
    assert_eq!(paths, vec!["/push/1/ada".to_string(), "/push/2/bo".to_string()]);
    for who in [&ada, &bo] {
        let row = notify_row(&app, who).await;
        assert!(row.last_email_at.is_some(), "{}", who.name);
        assert!(row.last_push_at.is_some(), "{}", who.name);
    }
    assert!(
        swept.emailed <= 1,
        "the sweep emailed at most one: {}",
        swept.emailed
    );
    assert_eq!(
        swept.pushed, swept.emailed,
        "the sweep pushed for each profile it emailed"
    );
}

/// R5548000 (§9.13): a sweep that started before the move passed to the player marks the push it sends
/// with the moment its message covered, so a sweep at the present sends none. The game starts before Ada
/// subscribes and she has no address, so the move's own task sends nothing.
#[tokio::test]
async fn r5548000_a_sweep_started_before_the_move_marks_the_push_it_sends() {
    let (push_api, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        None,
        TestAppOptions {
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person_without_email(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    befriend(&app, &ada, &bo).await;
    let stale = app.daily.now() - 1;
    daily_game(&app, &ada, &bo, 1).await;
    notifier_idle(&app).await;
    assert!(
        seen.lock().expect("the requests").is_empty(),
        "the move's task sent nothing: no device yet, no address"
    );

    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;
    let swept = sweep(&app, stale).await.expect("a sweep");
    assert_eq!(swept.pushed, 1, "{}", swept.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 1);

    let swept = sweep(&app, app.daily.now()).await.expect("a sweep");
    assert_eq!(swept.pushed, 0, "{}", swept.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 1);
}

/// R5548000 (§9.13): once an email has listed a game, a sweep past the email gap sends no second email
/// while that game is the only one waiting; a game that starts waiting after it still does.
#[tokio::test]
async fn r5548000_an_email_lists_a_game_once_until_a_new_game_waits() {
    let (quiet, mut ada, mut bo) = two_friends().await;
    let stale = quiet.daily.now() - 1;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;

    let (service, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions {
            mail_api: Some(format!("{service}/emails")),
            ..TestAppOptions::default()
        },
    )
    .await;
    ada.token = sign_in_again(&app, &ada);
    bo.token = sign_in_again(&app, &bo);
    let swept = sweep(&app, stale).await.expect("a sweep");
    assert_eq!(swept.emailed, 2, "{}", swept.emailed);
    assert_eq!(requests_to(&seen, "/emails"), 2);

    app.daily
        .set_offset(DAILY_EMAIL_MIN_GAP_HOURS * MS_PER_HOUR + MS_PER_HOUR);
    let swept = sweep(&app, app.daily.now()).await.expect("a sweep");
    assert_eq!(swept.emailed, 0, "{}", swept.emailed);
    assert_eq!(requests_to(&seen, "/emails"), 2);

    daily_game(&app, &ada, &bo, 3).await;
    notifier_idle(&app).await;
    assert_eq!(requests_to(&seen, "/emails"), 4);
}

/// §9.13: the exclusion is per profile: a stalled send for one account never delays another's.
#[tokio::test]
async fn a_stalled_send_for_one_account_never_delays_another() {
    let (held_api, held_seen, held_gate) = held_service(StatusCode::CREATED).await;
    let (quick_api, quick_seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        None,
        TestAppOptions {
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let ada = person(&app, 1, "Ada").await;
    let bo = person(&app, 2, "Bo").await;
    let cy = person(&app, 3, "Cy").await;
    let dan = person(&app, 5, "Dan").await;
    befriend(&app, &bo, &dan).await;
    befriend(&app, &cy, &ada).await;

    let first = daily_game(&app, &bo, &dan, 7).await;
    past_the_mulligan(&app, [&bo, &dan], &first).await;
    for n in 0..8 {
        let (on_move, _) = holder(&app, [&bo, &dan], &first).await;
        if on_move.id == bo.id {
            break;
        }
        one_move(&app, [&bo, &dan], &first, n).await;
    }
    let (on_move, _) = holder(&app, [&bo, &dan], &first).await;
    assert_eq!(on_move.id, bo.id, "Bo holds the first game's move");
    notifier_idle(&app).await;

    subscribe(&app, &ada, 1, format!("{held_api}/push/ada")).await;
    subscribe(&app, &bo, 2, format!("{quick_api}/push/bo")).await;

    answers_at_once("the accept", daily_game(&app, &cy, &ada, 7)).await;
    eventually("Ada's push reached the service", || {
        held_seen.lock().expect("the requests").len() == 1
    })
    .await;

    // Bo's game was created first, so the sweep reaches him without touching Ada's lock.
    let sweep = tokio::spawn({
        let app = Arc::clone(&app);
        async move { sweep(&app, app.daily.now()).await }
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        quick_seen.lock().expect("the requests").len(),
        1,
        "Bo is pushed while Ada's send is held"
    );
    assert_eq!(
        held_seen.lock().expect("the requests").len(),
        1,
        "Ada is pushed once, not once per caller"
    );
    assert!(!sweep.is_finished(), "the sweep waits on Ada's lock");

    held_gate.add_permits(1);
    let swept = sweep.await.expect("the sweep").expect("a sweep");
    notifier_idle(&app).await;

    assert_eq!(held_seen.lock().expect("the requests").len(), 1);
    assert_eq!((swept.emailed, swept.pushed), (0, 1));
    assert!(notify_row(&app, &bo).await.last_push_at.is_some());
    assert!(notify_row(&app, &ada).await.last_push_at.is_some());
}

#[tokio::test]
async fn the_social_read_counts_the_daily_games_waiting_on_you() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
    let (_, mine) = api(&app, "GET", "/api/social", &on_move.token, Value::Null).await;
    let (_, theirs) = api(&app, "GET", "/api/social", &other.token, Value::Null).await;
    assert_eq!(
        (mine["dailyWaiting"].clone(), theirs["dailyWaiting"].clone()),
        (json!(1), json!(0))
    );
    app.daily.set_offset(MS_PER_DAY);
    let (_, mine) = api(&app, "GET", "/api/social", &on_move.token, Value::Null).await;
    assert_eq!(mine["dailyWaiting"], 0);
}

/// Ada on a fresh app, with one daily game per entry of `days` (days per move), each against a new
/// friend, at its mulligan: the match ids in order.
async fn ada_with_games(days: &[i64]) -> (Arc<App>, Account, Vec<String>) {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let names = ["Bo", "Cy", "Di", "Em", "Fi", "Gi"];
    let mut ids = Vec::with_capacity(days.len());
    for (i, d) in days.iter().enumerate() {
        let friend = person(&app, 10 + i as u32, names[i]).await;
        befriend(&app, &ada, &friend).await;
        ids.push(daily_game(&app, &ada, &friend, *d).await);
    }
    (app, ada, ids)
}

async fn mulligan(app: &Arc<App>, ada: &Account, match_id: &str) -> Value {
    let game = read(app, ada, match_id).await;
    let seq = game["seq"].as_i64().expect("a seq");
    let (status, body) = send(
        app,
        ada,
        match_id,
        seq,
        &format!("mulligan-{match_id}"),
        next_move(&game),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body
}

// R3727000: a move past its deadline is lost and waits on nobody, so Next game skips it.
#[tokio::test]
async fn r3727000_next_game_skips_a_game_already_lost_on_time() {
    let (app, ada, ids) = ada_with_games(&[3, 1, 3]).await;
    app.daily.set_offset(MS_PER_DAY);
    let answer = mulligan(&app, &ada, &ids[0]).await;
    assert_eq!(answer["nextGame"], json!(ids[2]), "{answer}");

    // Only a lapsed game left: no next game.
    let (app, ada, ids) = ada_with_games(&[3, 1]).await;
    app.daily.set_offset(MS_PER_DAY);
    let answer = mulligan(&app, &ada, &ids[0]).await;
    assert!(answer["nextGame"].is_null(), "{answer}");

    // No lapse: the least time left first.
    let (app, ada, ids) = ada_with_games(&[3, 7, 1]).await;
    let answer = mulligan(&app, &ada, &ids[0]).await;
    assert_eq!(answer["nextGame"], json!(ids[2]), "{answer}");
}

// R4039000: what the daily games write to the notification feed

mod r4039000_daily_feed {
    use super::*;
    use crate::support::store::{feed, feed_kinds};

    async fn unread(app: &Arc<App>, who: &Account) -> Vec<Value> {
        feed(app, who).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["read"] == false)
            .cloned()
            .collect()
    }

    async fn read_all(app: &Arc<App>, who: &Account) {
        let (status, body) = api(app, "POST", "/api/notifications/read", &who.token, json!({})).await;
        assert_eq!((status, body), (200, json!({ "unread": 0 })));
    }

    async fn of_kind(app: &Arc<App>, who: &Account, kind: &str) -> Vec<Value> {
        feed(app, who).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["kind"] == kind)
            .cloned()
            .collect()
    }

    async fn move_now(app: &Arc<App>, who: &Account, match_id: &str, nonce: &str) -> Value {
        let game = read(app, who, match_id).await;
        assert_eq!(game["hasMove"], true, "{game}");
        let (status, body) = send(
            app,
            who,
            match_id,
            game["seq"].as_i64().expect("a seq"),
            nonce,
            next_move(&game),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        body
    }

    async fn begun(app: &Arc<App>, ada: &Account, bo: &Account) -> String {
        let match_id = daily_game(app, ada, bo, 1).await;
        past_the_mulligan(app, [ada, bo], &match_id).await;
        read_all(app, ada).await;
        read_all(app, bo).await;
        match_id
    }

    /// A hand-over's game is All Random, dealt from a random seed, and a card can end the turn of the
    /// seat the move passes to before it holds it, so the move comes straight back (Classic+ #26 Tommy
    /// Tempo, Meditative+ #18 Cognitive Offloading). A hand-over test deals again, up to this many times,
    /// until every move hands over. A pass is read off the list, which marks nothing (R4233000).
    const DEALS: usize = 8;

    #[tokio::test]
    async fn r4039000_a_handover_tells_the_next_holder_alone() {
        for _ in 0..DEALS {
            let (app, ada, bo) = two_friends().await;
            let match_id = begun(&app, &ada, &bo).await;
            let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
            move_now(&app, on_move, &match_id, "hand-over").await;
            // R4233000: the pass is read off the list, which marks nothing, so the recipient's row stays
            // unread when the feed is checked.
            if !list_has_move(&app, other, &match_id).await {
                continue;
            }
            let told = unread(&app, other).await;
            assert_eq!(
                told,
                vec![json!({
                    "id": told[0]["id"],
                    "kind": "dailyMove",
                    "actor": { "profileId": on_move.id, "username": on_move.name },
                    "subject": match_id,
                    "payload": {},
                    "createdAt": told[0]["createdAt"],
                    "read": false,
                })]
            );
            assert_eq!(
                unread(&app, on_move).await,
                Vec::<Value>::new(),
                "the mover is told nothing"
            );
            return;
        }
        panic!("the move passed in none of {DEALS} deals");
    }

    #[tokio::test]
    async fn r4039000_a_second_move_stands_beside_a_read_row() {
        for _ in 0..DEALS {
            let (app, ada, bo) = two_friends().await;
            let match_id = begun(&app, &ada, &bo).await;
            let (first, second) = holder(&app, [&ada, &bo], &match_id).await;
            let base_first = of_kind(&app, first, "dailyMove").await.len();
            let base_second = of_kind(&app, second, "dailyMove").await.len();
            move_now(&app, first, &match_id, "one").await;
            if !list_has_move(&app, second, &match_id).await {
                continue;
            }
            let told = of_kind(&app, second, "dailyMove").await;
            assert_eq!(told.len(), base_second + 1, "{told:?}");
            assert_eq!(told[0]["read"], json!(false), "{told:?}");
            move_now(&app, second, &match_id, "two").await;
            if !list_has_move(&app, first, &match_id).await {
                continue;
            }
            move_now(&app, first, &match_id, "three").await;
            if !list_has_move(&app, second, &match_id).await {
                continue;
            }
            // R4233000: Second opened its board between the two moves to it, marking the first row read, so
            // the newer move stands beside it instead of replacing it (the store replaces an unread row).
            let again = of_kind(&app, second, "dailyMove").await;
            assert_eq!(again.len(), base_second + 2, "{again:?}");
            assert_eq!(again[0]["read"], json!(false), "{again:?}");
            assert!(again[1..].iter().all(|row| row["read"] == true), "{again:?}");
            assert!(again[0]["id"].as_i64() > told[0]["id"].as_i64(), "{again:?}");
            let firsts = of_kind(&app, first, "dailyMove").await;
            assert_eq!(firsts.len(), base_first + 1, "First was told once: {firsts:?}");
            assert!(firsts.iter().all(|row| row["read"] == true), "{firsts:?}");

            read_all(&app, second).await;
            move_now(&app, second, &match_id, "four").await;
            if !list_has_move(&app, first, &match_id).await {
                continue;
            }
            move_now(&app, first, &match_id, "five").await;
            if !list_has_move(&app, second, &match_id).await {
                continue;
            }
            let rows = of_kind(&app, second, "dailyMove").await;
            assert_eq!(rows.len(), base_second + 3, "{rows:?}");
            assert_eq!(rows[0]["read"], json!(false), "{rows:?}");
            assert!(rows[1..].iter().all(|row| row["read"] == true), "{rows:?}");
            return;
        }
        panic!("every move passed in none of {DEALS} deals");
    }

    #[tokio::test]
    async fn r4039000_a_concession_tells_both_their_result() {
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        let game = read(&app, &ada, &match_id).await;
        let (status, body) = send(
            &app,
            &ada,
            &match_id,
            game["seq"].as_i64().expect("a seq"),
            "concede",
            json!({ "type": "concede" }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        // R4233000: the conceder's own row is written already read; the other player's stays unread.
        for (who, other, outcome, read) in [(&ada, &bo, "loss", true), (&bo, &ada, "win", false)] {
            let rows = of_kind(&app, who, "dailyEnded").await;
            assert_eq!(rows.len(), 1, "{}: {rows:?}", who.name);
            assert_eq!(rows[0]["subject"], json!(match_id));
            assert_eq!(rows[0]["actor"]["profileId"], json!(other.id));
            assert_eq!(
                rows[0]["payload"],
                json!({ "outcome": outcome, "reason": "concede" })
            );
            assert_eq!(rows[0]["read"], json!(read), "{}: {rows:?}", who.name);
        }
        assert_eq!(unread(&app, &ada).await, Vec::<Value>::new());
        assert_eq!(unread(&app, &bo).await.len(), 1);
    }

    #[tokio::test]
    async fn r4039000_time_up_tells_both_on_time() {
        for through_the_sweep in [true, false] {
            let (app, ada, bo) = two_friends().await;
            let match_id = begun(&app, &ada, &bo).await;
            let (late, waiting) = holder(&app, [&ada, &bo], &match_id).await;
            app.daily.set_offset(MS_PER_DAY);
            if through_the_sweep {
                let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
                assert_eq!((status, swept["settled"].clone()), (200, json!(1)), "{swept}");
                for (who, outcome) in [(late, "loss"), (waiting, "win")] {
                    let rows = unread(&app, who).await;
                    assert_eq!(
                        rows.iter()
                            .map(|row| (row["kind"].clone(), row["payload"].clone()))
                            .collect::<Vec<_>>(),
                        vec![(
                            json!("dailyEnded"),
                            json!({ "outcome": outcome, "reason": "disconnect" })
                        )],
                        "{}: {rows:?}",
                        who.name
                    );
                }
            } else {
                assert_eq!(read(&app, waiting, &match_id).await["lostOnTime"], true);
                // R4233000: a loss on time is the server's act, so both rows are written unread, and the read
                // that settled the game marked the reader's own.
                let rows = unread(&app, late).await;
                assert_eq!(
                    rows.iter()
                        .map(|row| (row["kind"].clone(), row["payload"].clone()))
                        .collect::<Vec<_>>(),
                    vec![(
                        json!("dailyEnded"),
                        json!({ "outcome": "loss", "reason": "disconnect" })
                    )],
                    "{}: {rows:?}",
                    late.name
                );
                let rows = of_kind(&app, waiting, "dailyEnded").await;
                assert_eq!(rows.len(), 1, "{rows:?}");
                assert_eq!(
                    rows[0]["payload"],
                    json!({ "outcome": "win", "reason": "disconnect" }),
                    "{rows:?}"
                );
                assert_eq!(rows[0]["read"], json!(true), "{rows:?}");
            }
            read(&app, late, &match_id).await;
            assert_eq!(of_kind(&app, waiting, "dailyEnded").await.len(), 1);
        }
    }

    #[tokio::test]
    async fn r4039000_a_challenge_its_decline_and_a_cancel() {
        let (app, ada, bo) = two_friends().await;
        read_all(&app, &ada).await;
        read_all(&app, &bo).await;
        let (status, body) = api(
            &app,
            "POST",
            "/api/daily/challenges",
            &ada.token,
            random_challenge(&bo, 3),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let id = body["id"].as_str().expect("a challenge id").to_string();
        let rows = unread(&app, &bo).await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(
            (
                rows[0]["kind"].clone(),
                rows[0]["subject"].clone(),
                rows[0]["payload"].clone()
            ),
            (
                json!("dailyChallenge"),
                json!(id),
                json!({ "mode": "random", "perMoveDays": 3 })
            )
        );
        assert_eq!(rows[0]["actor"]["profileId"], json!(ada.id));
        assert_eq!(unread(&app, &ada).await, Vec::<Value>::new());

        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/daily/challenges/{id}/decline"),
            &bo.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        let rows = unread(&app, &ada).await;
        assert_eq!(
            rows.iter()
                .map(|row| (
                    row["kind"].clone(),
                    row["subject"].clone(),
                    row["payload"].clone()
                ))
                .collect::<Vec<_>>(),
            vec![(json!("dailyAnswered"), json!(id), json!({ "answer": "declined" }))]
        );
        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0]["subject"], json!(id), "{rows:?}");
        assert_eq!(rows[0]["read"], json!(true), "{rows:?}");
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());

        read_all(&app, &ada).await;
        read_all(&app, &bo).await;
        let (_, body) = api(
            &app,
            "POST",
            "/api/daily/challenges",
            &ada.token,
            random_challenge(&bo, 7),
        )
        .await;
        let id = body["id"].as_str().expect("a challenge id").to_string();
        read_all(&app, &bo).await;
        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/daily/challenges/{id}"),
            &ada.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(unread(&app, &ada).await, Vec::<Value>::new());
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());

        let (_, body) = api(
            &app,
            "POST",
            "/api/daily/challenges",
            &ada.token,
            random_challenge(&bo, 1),
        )
        .await;
        let id = body["id"].as_str().expect("a challenge id").to_string();
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/daily/challenges/{id}/accept"),
            &bo.token,
            json!({ "mode": "random" }),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let rows = unread(&app, &ada).await;
        assert_eq!(
            rows.iter()
                .map(|row| (
                    row["kind"].clone(),
                    row["subject"].clone(),
                    row["payload"].clone()
                ))
                .collect::<Vec<_>>(),
            vec![(
                json!("dailyAnswered"),
                json!(id),
                json!({ "answer": "accepted", "matchId": body["matchId"] })
            )]
        );
    }

    #[tokio::test]
    async fn r4039000_a_seek_pairing_tells_the_waiting_seeker() {
        let app = app_with(None, TestAppOptions::default()).await;
        let ada = person(&app, 1, "Ada").await;
        let bo = person(&app, 2, "Bo").await;
        let seek = json!({ "mode": "random", "perMoveDays": 3 });
        let (status, body) = api(&app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await;
        assert_eq!(status, 201, "{body}");
        assert_eq!(
            feed_kinds(&feed(&app, &ada).await),
            Vec::<String>::new(),
            "a seek alone tells nobody"
        );
        let (status, body) = api(&app, "POST", "/api/daily/seeks", &bo.token, seek).await;
        assert_eq!(status, 201, "{body}");
        let match_id = body["matchId"].as_str().expect("it paired").to_string();
        let rows = unread(&app, &ada).await;
        assert_eq!(
            rows.iter()
                .map(|row| (
                    row["kind"].clone(),
                    row["subject"].clone(),
                    row["actor"]["profileId"].clone()
                ))
                .collect::<Vec<_>>(),
            vec![(json!("dailyMove"), json!(match_id), json!(bo.id))]
        );
        assert_eq!(
            feed_kinds(&feed(&app, &bo).await),
            Vec::<String>::new(),
            "the claimer is told nothing"
        );
    }

    #[tokio::test]
    async fn r4039000_a_block_writes_nothing() {
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        let (status, body) = api(
            &app,
            "POST",
            "/api/blocks",
            &bo.token,
            json!({ "profileId": ada.id }),
        )
        .await;
        assert!(status == 201 || status == 204, "{status} {body}");
        // R3727007: the game goes on, and neither is told of the other's moves, nor of its end.
        let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
        move_now(&app, on_move, &match_id, "after-block").await;
        let game = read(&app, &ada, &match_id).await;
        let (status, body) = send(
            &app,
            &ada,
            &match_id,
            game["seq"].as_i64().expect("a seq"),
            "concede",
            json!({ "type": "concede" }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(unread(&app, &ada).await, Vec::<Value>::new());
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());
    }

    #[tokio::test]
    async fn r4039000_email_available_follows_the_mailer() {
        let (mail_api, _seen) = fake_service(StatusCode::OK).await;
        for (mail, available) in [(Some(mail_api), true), (None, false)] {
            let app = app_with(
                None,
                TestAppOptions {
                    mail_api: mail,
                    ..TestAppOptions::default()
                },
            )
            .await;
            let ada = person(&app, 1, "Ada").await;
            let (status, settings) = api(&app, "GET", "/api/daily/settings", &ada.token, Value::Null).await;
            assert_eq!(
                (status, settings["emailAvailable"].clone()),
                (200, json!(available)),
                "{settings}"
            );
            let (status, settings) = api(
                &app,
                "PUT",
                "/api/daily/settings",
                &ada.token,
                json!({ "emailOn": false }),
            )
            .await;
            assert_eq!(
                (status, settings["emailAvailable"].clone()),
                (200, json!(available)),
                "{settings}"
            );
        }
    }
}

mod r4233000_read_on_open {
    //! R4233000 (#4233): a notification counts as seen once its owner opens or answers what it is about:
    //! reading a daily board (or sending an action there) marks that game's rows read, and the row told to
    //! the player whose own act ended the game is written already read.
    use super::*;
    use crate::support::store::{feed, feed_kinds};

    async fn unread(app: &Arc<App>, who: &Account) -> Vec<Value> {
        feed(app, who).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["read"] == false)
            .cloned()
            .collect()
    }

    async fn read_all(app: &Arc<App>, who: &Account) {
        let (status, body) = api(app, "POST", "/api/notifications/read", &who.token, json!({})).await;
        assert_eq!((status, body), (200, json!({ "unread": 0 })));
    }

    async fn of_kind(app: &Arc<App>, who: &Account, kind: &str) -> Vec<Value> {
        feed(app, who).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["kind"] == kind)
            .cloned()
            .collect()
    }

    async fn move_now(app: &Arc<App>, who: &Account, match_id: &str, nonce: &str) -> Value {
        let game = read(app, who, match_id).await;
        assert_eq!(game["hasMove"], true, "{game}");
        let (status, body) = send(
            app,
            who,
            match_id,
            game["seq"].as_i64().expect("a seq"),
            nonce,
            next_move(&game),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        body
    }

    async fn begun(app: &Arc<App>, ada: &Account, bo: &Account) -> String {
        let match_id = daily_game(app, ada, bo, 1).await;
        past_the_mulligan(app, [ada, bo], &match_id).await;
        read_all(app, ada).await;
        read_all(app, bo).await;
        match_id
    }

    async fn social_unread(app: &Arc<App>, who: &Account) -> Value {
        let (status, social) = api(app, "GET", "/api/social", &who.token, Value::Null).await;
        assert_eq!(status, 200, "{social}");
        social["notificationsUnread"].clone()
    }

    /// As `r4039000_daily_feed`'s `DEALS`.
    const DEALS: usize = 8;

    #[tokio::test]
    async fn r4233000_a_board_read_marks_its_move_rows_read() {
        for _ in 0..DEALS {
            let (app, ada, bo) = two_friends().await;
            let match_id = begun(&app, &ada, &bo).await;
            let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
            move_now(&app, on_move, &match_id, "hand-over").await;
            if !list_has_move(&app, other, &match_id).await {
                continue;
            }
            assert_eq!(unread(&app, other).await.len(), 1);
            assert_eq!(social_unread(&app, other).await, json!(1));

            read(&app, other, &match_id).await;
            assert_eq!(unread(&app, other).await, Vec::<Value>::new());
            assert_eq!(social_unread(&app, other).await, json!(0));
            let rows = of_kind(&app, other, "dailyMove").await;
            assert_eq!(rows.len(), 1, "{rows:?}");
            assert_eq!(rows[0]["subject"], json!(match_id), "{rows:?}");
            assert_eq!(rows[0]["read"], json!(true), "{rows:?}");
            read(&app, other, &match_id).await;
            assert_eq!(unread(&app, other).await, Vec::<Value>::new());
            assert_eq!(social_unread(&app, other).await, json!(0));
            assert_eq!(of_kind(&app, other, "dailyMove").await.len(), 1);
            return;
        }
        panic!("the move passed in none of {DEALS} deals");
    }

    #[tokio::test]
    async fn r4233000_an_action_marks_the_same_rows() {
        for _ in 0..DEALS {
            let (app, ada, bo) = two_friends().await;
            let match_id = begun(&app, &ada, &bo).await;
            let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
            move_now(&app, on_move, &match_id, "hand-over").await;
            if !list_has_move(&app, other, &match_id).await {
                continue;
            }
            assert_eq!(unread(&app, other).await.len(), 1);
            let answered = move_now(&app, other, &match_id, "answer").await;
            assert_eq!(unread(&app, other).await, Vec::<Value>::new(), "after the action");
            assert_eq!(social_unread(&app, other).await, json!(0));
            let rows = of_kind(&app, other, "dailyMove").await;
            assert_eq!(rows.len(), 1, "{rows:?}");
            assert_eq!(rows[0]["read"], json!(true), "{rows:?}");
            assert!(answered["seq"].as_i64().is_some_and(|seq| seq > 0));
            return;
        }
        panic!("the move passed in none of {DEALS} deals");
    }

    #[tokio::test]
    async fn r4233000_the_senders_own_ended_row_is_written_read() {
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        let game = read(&app, &bo, &match_id).await;
        let (status, body) = send(
            &app,
            &bo,
            &match_id,
            game["seq"].as_i64().expect("a seq"),
            "concede",
            json!({ "type": "concede" }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let rows = of_kind(&app, &bo, "dailyEnded").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0]["subject"], json!(match_id), "{rows:?}");
        assert_eq!(
            rows[0]["payload"],
            json!({ "outcome": "loss", "reason": "concede" }),
            "{rows:?}"
        );
        assert_eq!(rows[0]["read"], json!(true), "{rows:?}");
        assert_eq!(social_unread(&app, &bo).await, json!(0));
        let rows = of_kind(&app, &ada, "dailyEnded").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0]["read"], json!(false), "{rows:?}");
        assert_eq!(social_unread(&app, &ada).await, json!(1));
        assert!(feed_kinds(&feed(&app, &bo).await).contains(&"dailyEnded".to_string()));
    }

    #[tokio::test]
    async fn r4233000_accepting_or_declining_a_daily_challenge_marks_its_row() {
        let (app, ada, bo) = two_friends().await;
        read_all(&app, &ada).await;
        read_all(&app, &bo).await;
        let (status, body) = api(
            &app,
            "POST",
            "/api/daily/challenges",
            &ada.token,
            random_challenge(&bo, 3),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let first = body["id"].as_str().expect("a challenge id").to_string();
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/daily/challenges/{first}/decline"),
            &bo.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0]["subject"], json!(first), "{rows:?}");
        assert_eq!(rows[0]["read"], json!(true), "{rows:?}");
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());

        let (status, body) = api(
            &app,
            "POST",
            "/api/daily/challenges",
            &ada.token,
            random_challenge(&bo, 7),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let second = body["id"].as_str().expect("a challenge id").to_string();
        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(rows.len(), 2, "{rows:?}");
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/daily/challenges/{second}/accept"),
            &bo.token,
            json!({ "mode": "random" }),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(
            rows.iter()
                .map(|row| (row["subject"].clone(), row["read"].clone()))
                .collect::<Vec<_>>(),
            vec![(json!(second), json!(true)), (json!(first), json!(true)),],
            "{rows:?}"
        );
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());
    }

    /// #4291 (F12), R5638000: the accept's `dailyAnswered` row links the board, and reading the board marks
    /// it read with the game's move and ended rows, so the challenger's bell drops its dot for a game they
    /// are already in. The row's subject stays the challenge's id; a declined answer has no board and is
    /// marked only by the inbox.
    #[tokio::test]
    async fn r5638000_opening_the_board_marks_the_accept_that_started_it() {
        let (app, ada, bo) = two_friends().await;
        read_all(&app, &ada).await;
        read_all(&app, &bo).await;
        let (status, body) = api(
            &app,
            "POST",
            "/api/daily/challenges",
            &ada.token,
            random_challenge(&bo, 3),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let challenge = body["id"].as_str().expect("a challenge id").to_string();
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/daily/challenges/{challenge}/accept"),
            &bo.token,
            json!({ "mode": "random" }),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let match_id = body["matchId"].as_str().expect("a match id").to_string();
        let answered = of_kind(&app, &ada, "dailyAnswered").await;
        assert_eq!(answered.len(), 1, "{answered:?}");
        assert_eq!(answered[0]["payload"]["matchId"], json!(match_id), "{answered:?}");
        assert_eq!(answered[0]["read"], json!(false), "{answered:?}");

        let game = read(&app, &ada, &match_id).await;
        assert_eq!(game["matchId"], json!(match_id), "{game}");
        let answered = of_kind(&app, &ada, "dailyAnswered").await;
        assert_eq!(answered[0]["subject"], json!(challenge), "{answered:?}");
        assert_eq!(answered[0]["read"], json!(true), "{answered:?}");
        assert_eq!(social_unread(&app, &ada).await, json!(0));

        let (status, body) = send(
            &app,
            &ada,
            &match_id,
            game["seq"].as_i64().expect("a seq"),
            "r5638000-concede",
            json!({ "type": "concede" }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["over"], true, "{body}");
        let answered = of_kind(&app, &ada, "dailyAnswered").await;
        assert_eq!(answered[0]["read"], json!(true), "{answered:?}");
        assert_eq!(social_unread(&app, &ada).await, json!(0));

        assert!(purge_its_log(&app, &match_id).await > 0, "the purge took the log");
        let game = read(&app, &ada, &match_id).await;
        assert_eq!(game["expired"], json!(true), "{game}");
        let answered = of_kind(&app, &ada, "dailyAnswered").await;
        assert_eq!(answered[0]["read"], json!(true), "{answered:?}");
        assert_eq!(social_unread(&app, &ada).await, json!(0));
    }

    /// #4291 (F13), R5535000: a challenge its sender cancels, one an unfriending closes (R3727007) and one
    /// that lapses unanswered each stop counting, though their rows stay listed unread.
    #[tokio::test]
    async fn r5535000_a_challenge_cancelled_unfriended_or_lapsed_stops_counting_and_stays_listed() {
        let (app, ada, bo) = two_friends().await;
        read_all(&app, &ada).await;
        read_all(&app, &bo).await;
        let challenge = |days: i64| {
            let app = app.clone();
            let ada_token = ada.token.clone();
            let body = random_challenge(&bo, days);
            async move {
                let (status, body) = api(&app, "POST", "/api/daily/challenges", &ada_token, body).await;
                assert_eq!(status, 201, "{body}");
                body["id"].as_str().expect("a challenge id").to_string()
            }
        };
        let cancelled = challenge(3).await;
        assert_eq!(social_unread(&app, &bo).await, json!(1));
        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/daily/challenges/{cancelled}"),
            &ada.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(social_unread(&app, &bo).await, json!(0));

        let unfriended = challenge(3).await;
        assert_eq!(social_unread(&app, &bo).await, json!(1));
        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/friends/{}", bo.id),
            &ada.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(social_unread(&app, &bo).await, json!(0));
        befriend(&app, &ada, &bo).await;
        assert_eq!(social_unread(&app, &bo).await, json!(0));

        let lapsed = challenge(7).await;
        assert_eq!(social_unread(&app, &bo).await, json!(1));
        app.daily
            .set_offset(jackioh_server::config::DAILY_CHALLENGE_TTL_DAYS * MS_PER_DAY + 1);
        let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
        assert_eq!(status, 200, "{swept}");
        assert_eq!(swept["expired"], 1, "{swept}");
        assert_eq!(social_unread(&app, &bo).await, json!(0));

        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(
            rows.iter()
                .map(|row| (row["subject"].clone(), row["read"].clone()))
                .collect::<Vec<_>>(),
            vec![
                (json!(lapsed), json!(false)),
                (json!(unfriended), json!(false)),
                (json!(cancelled), json!(false)),
            ],
            "{rows:?}"
        );
    }

    #[tokio::test]
    async fn r4233000_a_mark_failure_leaves_the_move_answered() {
        let logs = record_logs();
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
        let before = read(&app, on_move, &match_id).await;
        fail_on(&app, "notifications.markGame", "the store cannot answer").await;
        // Every mark fails, and the move is still answered: the failure is logged, never the
        // act's.
        let game = read(&app, on_move, &match_id).await;
        let (status, body) = send(
            &app,
            on_move,
            &match_id,
            game["seq"].as_i64().expect("a seq"),
            "marked-fail",
            next_move(&game),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["seq"], before["seq"].as_i64().expect("a seq") + 1, "{body}");
        stop_failing(&app).await;
        assert!(
            !logs.named("notifications.mark_failed").is_empty(),
            "{:?}",
            logs.entries()
        );
    }
}

/// #4510: the list reads every game's portraits in one match read, not one whole match per game.
#[tokio::test]
async fn list_reads_every_games_portraits_in_one_match_read() {
    use jackioh_engine::wire::PortraitId;
    let (app, ada, bo) = two_friends().await;
    let first = daily_game(&app, &ada, &bo, 1).await;
    let second = daily_game(&app, &bo, &ada, 1).await;
    let dealt = [
        (&first, (PortraitId::Gary, PortraitId::Timmy)),
        (&second, (PortraitId::Dfender, PortraitId::Shredder)),
    ];
    {
        let mut data = fake_lock(&app).await;
        for (match_id, pair) in dealt {
            let row = data
                .tables
                .matches
                .iter_mut()
                .find(|row| &row.id == match_id)
                .expect("the game's match");
            row.portraits = Some(pair);
        }
    }

    let calls = record_calls(&app).await;
    let (status, ada_list) = api(&app, "GET", "/api/daily", &ada.token, Value::Null).await;
    assert_eq!(status, 200, "{ada_list}");
    let seen = calls.lock().expect("call log").clone();
    stop_failing(&app).await;
    assert_eq!(
        seen.iter()
            .filter(|call| call.as_str() == "matches.portraits")
            .count(),
        1,
        "{seen:?}"
    );
    assert!(!seen.iter().any(|call| call == "matches.get"), "{seen:?}");

    let (_, bo_list) = api(&app, "GET", "/api/daily", &bo.token, Value::Null).await;
    for (match_id, pair) in dealt {
        let pick = |list: &Value| {
            let game = list["games"]
                .as_array()
                .and_then(|games| games.iter().find(|game| game["matchId"] == json!(match_id)))
                .unwrap_or_else(|| panic!("{match_id} in {list}"))
                .clone();
            (game["portraits"]["me"].clone(), game["portraits"]["them"].clone())
        };
        let (mine, theirs) = pick(&ada_list);
        let (bo_mine, bo_theirs) = pick(&bo_list);
        assert_eq!((&mine, &theirs), (&bo_theirs, &bo_mine), "{match_id}");
        let mut both = vec![
            mine.as_str().expect("a portrait").to_string(),
            theirs.as_str().expect("a portrait").to_string(),
        ];
        both.sort();
        let mut want = vec![pair.0.as_str().to_string(), pair.1.as_str().to_string()];
        want.sort();
        assert_eq!(both, want, "{match_id}");
    }
}

// R4691000: when a sweep next has something to do, which the Worker asks as the server goes to sleep

async fn next_due_at(app: &Arc<App>) -> Option<i64> {
    let (status, _headers, body) = call(app, "GET", "/daily-next", None, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body["nextDueAt"].as_i64()
}

async fn deadline_of(app: &Arc<App>, match_id: &str) -> i64 {
    fake_lock(app)
        .await
        .tables
        .daily
        .games
        .iter()
        .find(|game| game.match_id == match_id)
        .and_then(|game| game.next_deadline_at)
        .expect("a running game's deadline")
}

fn due_now(due: Option<i64>, before: i64, after: i64) {
    let due = due.expect("something due");
    assert!(before <= due && due <= after, "{before} <= {due} <= {after}");
}

#[tokio::test]
async fn r4691000_next_due_is_the_first_deadline_lapse_or_purge_a_sweep_has() {
    let empty = app_with(None, TestAppOptions::default()).await;
    assert_eq!(next_due_at(&empty).await, None, "nothing stored, nothing due");
    let (app, ada, bo) = two_friends().await;

    // No mail key and no device: the game's deadline comes before the accepted challenge's lapse (a
    // week) and the feed's oldest row's keep.
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    let deadline = deadline_of(&app, &match_id).await;
    assert_eq!(next_due_at(&app).await, Some(deadline));

    app.daily.set_offset(2 * MS_PER_DAY);
    let before = app.daily.now();
    let due = next_due_at(&app).await;
    due_now(due, before, app.daily.now());
    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!((status, swept["settled"].as_i64()), (200, Some(1)), "{swept}");
    let lapse = fake_lock(&app)
        .await
        .tables
        .daily
        .invites
        .iter()
        .map(|invite| invite.expires_at)
        .min();
    assert!(lapse.is_some(), "the accepted challenge is kept to its lapse");
    assert_eq!(next_due_at(&app).await, lapse);

    app.daily
        .set_offset(jackioh_server::config::DAILY_CHALLENGE_TTL_DAYS * MS_PER_DAY + 1);
    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!(status, 200, "{swept}");
    let oldest = fake_lock(&app)
        .await
        .tables
        .notifications
        .rows
        .iter()
        .map(|row| row.created_at)
        .min()
        .expect("the game's feed rows");
    assert_eq!(
        next_due_at(&app).await,
        Some(oldest + NOTIFICATIONS_KEEP_DAYS * MS_PER_DAY + 1)
    );
}

#[tokio::test]
async fn r4691000_next_due_counts_a_waiting_accounts_next_email() {
    let (quiet, ada, bo) = two_friends().await;
    let match_id = daily_game(&quiet, &ada, &bo, 3).await;
    let (mail_api, _seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions {
            mail_api: Some(format!("{mail_api}/emails")),
            ..TestAppOptions::default()
        },
    )
    .await;
    let before = app.daily.now();
    let due = next_due_at(&app).await;
    due_now(due, before, app.daily.now());

    let (status, _headers, swept) = call(&app, "POST", "/daily-sweep", None, Value::Null).await;
    assert_eq!((status, swept["emailed"].as_i64()), (200, Some(2)), "{swept}");
    let deadline = deadline_of(&app, &match_id).await;
    assert_eq!(
        next_due_at(&app).await,
        Some(deadline - DAILY_REMINDER_HOURS * MS_PER_HOUR)
    );
}

// R5440000: a pairing seek claims the waiting seek only with the game it writes

mod r5440000_a_pairing_seek_claims_with_its_game {
    use super::*;
    use jackioh_server::db::fake::{CallOutcome, FakeTables};
    use jackioh_server::db::store::{BlockRow, DailyInviteRow, DailyInviteState};
    use std::sync::mpsc;
    use tokio::task::JoinHandle;

    const STUCK: Duration = Duration::from_secs(20);

    /// Long enough for a task waiting on the fake's lock to be queued before the lock frees.
    const QUEUED: Duration = Duration::from_millis(300);

    fn seek_body() -> Value {
        json!({ "mode": "random", "perMoveDays": 3 })
    }

    async fn waiting_seek(app: &Arc<App>, ada: &Account) -> String {
        let (status, body) = api(app, "POST", "/api/daily/seeks", &ada.token, seek_body()).await;
        assert_eq!(status, 201, "{body}");
        body["seekId"].as_str().expect("a seek id").to_string()
    }

    /// A pairing seek held in its prepare: the card statistics' first load blocks, holding the fake's lock
    /// as a transaction does.
    struct Held {
        request: JoinHandle<(u16, Value)>,
        release: mpsc::Sender<()>,
        seen: Arc<StdMutex<Option<(DailyInviteState, String)>>>,
    }

    async fn hold_pairing(app: &Arc<App>, who: &Account) -> Held {
        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = StdMutex::new(release_rx);
        let seen = Arc::new(StdMutex::new(None));
        let slot = Arc::clone(&seen);
        let held = Arc::new(std::sync::atomic::AtomicBool::new(false));
        fake_lock(app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "statsTotals.loadRecords" && !held.swap(true, Ordering::SeqCst) {
                *slot.lock().expect("the sample") = tables
                    .daily
                    .invites
                    .first()
                    .map(|row| (row.state, row.id.clone()));
                entered_tx.send(()).ok();
                release_rx
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .recv_timeout(STUCK)
                    .ok();
            }
            CallOutcome::Proceed
        }));
        let (task_app, token) = (Arc::clone(app), who.token.clone());
        let request =
            tokio::spawn(
                async move { api(&task_app, "POST", "/api/daily/seeks", &token, seek_body()).await },
            );
        entered
            .recv_timeout(STUCK)
            .expect("the pairing reached its prepare");
        Held {
            request,
            release,
            seen,
        }
    }

    async fn list_of(app: &Arc<App>, who: &Account) -> Value {
        let (status, list) = api(app, "GET", "/api/daily", &who.token, Value::Null).await;
        assert_eq!(status, 200, "{list}");
        list
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5440000_a_cut_off_pairing_seek_leaves_the_waiting_seek_listed() {
        let (app, ada, bo) = two_friends().await;
        let seek_id = waiting_seek(&app, &ada).await;
        let held = hold_pairing(&app, &bo).await;

        // A task queued on the fake's lock takes it the moment the held transaction ends, so the request's
        // next store call waits: it yields there, and the abort lands.
        let (task_app, (free_tx, free)) = (Arc::clone(&app), tokio::sync::oneshot::channel::<()>());
        let queued = tokio::spawn(async move {
            let guard = fake_lock(&task_app).await;
            free.await.ok();
            drop(guard);
        });
        tokio::time::sleep(QUEUED).await;
        // Cut off, as a client's timeout or a closing proxy does.
        held.request.abort();
        held.release.send(()).expect("the pairing waits on the test");
        assert!(held.request.await.is_err(), "the request was not cut off");
        free_tx.send(()).ok();
        queued.await.expect("the queued task");
        fake_lock(&app).await.before_call = None;

        let ada_list = list_of(&app, &ada).await;
        let seeks = ada_list["seeks"].as_array().cloned().unwrap_or_default();
        let games = ada_list["games"].as_array().cloned().unwrap_or_default();
        assert!(
            !(seeks.is_empty() && games.is_empty()),
            "Ada's seek is lost: {ada_list}"
        );
        assert_eq!(seeks.len(), 1, "{ada_list}");
        assert_eq!(seeks[0]["id"], json!(seek_id), "{ada_list}");
        assert!(games.is_empty(), "{ada_list}");
        let bo_list = list_of(&app, &bo).await;
        assert_eq!(bo_list["games"], json!([]), "{bo_list}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5440000_a_seek_still_lists_as_open_while_its_pairing_is_held_in_the_prepare() {
        let (app, ada, bo) = two_friends().await;
        let seek_id = waiting_seek(&app, &ada).await;
        let held = hold_pairing(&app, &bo).await;
        assert_eq!(
            held.seen.lock().expect("the sample").clone(),
            Some((DailyInviteState::Open, seek_id)),
            "the waiting seek is open while the prepare waits"
        );
        held.release.send(()).expect("the pairing waits on the test");
        let (status, body) = held.request.await.expect("the request");
        fake_lock(&app).await.before_call = None;
        assert_eq!(status, 201, "{body}");
        let match_id = body["matchId"].as_str().expect("a match id").to_string();
        for who in [&ada, &bo] {
            let list = list_of(&app, who).await;
            assert_eq!(list["seeks"], json!([]), "{list}");
            assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
            assert_eq!(list["games"][0]["matchId"], json!(match_id), "{list}");
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5440000_two_seekers_racing_for_one_waiting_seek_start_one_game() {
        let (app, ada, bo) = two_friends().await;
        let cy = person(&app, 3, "Cy").await;
        waiting_seek(&app, &ada).await;
        let ((bo_status, bo_body), (cy_status, cy_body)) = tokio::join!(
            api(&app, "POST", "/api/daily/seeks", &bo.token, seek_body()),
            api(&app, "POST", "/api/daily/seeks", &cy.token, seek_body()),
        );
        assert_eq!((bo_status, cy_status), (201, 201), "{bo_body} {cy_body}");
        let paired = [&bo_body, &cy_body]
            .iter()
            .filter(|body| body["matchId"].is_string())
            .count();
        let opened = [&bo_body, &cy_body]
            .iter()
            .filter(|body| body["seekId"].is_string())
            .count();
        assert_eq!((paired, opened), (1, 1), "{bo_body} {cy_body}");
        let list = list_of(&app, &ada).await;
        assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
    }

    /// Each way the waiting seek can stop fitting between the read and the claim.
    fn spoil(case: &'static str, ada_id: String, bo_id: String) -> impl Fn(&mut FakeTables) {
        move |tables: &mut FakeTables| match case {
            "canceled" => {
                for row in tables
                    .daily
                    .invites
                    .iter_mut()
                    .filter(|row| row.from_profile == ada_id)
                {
                    row.state = DailyInviteState::Cancelled;
                }
            }
            "blocked" => tables.social.blocks.push(BlockRow {
                blocker: ada_id.clone(),
                blocked: bo_id.clone(),
                created_at: 0,
            }),
            _ => {
                for profile in tables.profiles.iter_mut().filter(|p| p.id == ada_id) {
                    profile.status = ProfileStatus::Banned;
                }
            }
        }
    }

    #[tokio::test]
    async fn r5440000_a_seek_taken_canceled_blocked_or_banned_between_the_read_and_the_claim_is_not_claimed()
    {
        for case in ["canceled", "blocked", "banned"] {
            let (app, ada, bo) = two_friends().await;
            let seek_id = waiting_seek(&app, &ada).await;
            let spoiled = spoil(case, ada.id.clone(), bo.id.clone());
            let fired = Arc::new(AtomicUsize::new(0));
            let count = Arc::clone(&fired);
            fake_lock(&app).await.before_call =
                Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
                    if method == "daily.seekClaim" && count.fetch_add(1, Ordering::SeqCst) == 0 {
                        spoiled(tables);
                    }
                    CallOutcome::Proceed
                }));
            let (status, body) = api(&app, "POST", "/api/daily/seeks", &bo.token, seek_body()).await;
            fake_lock(&app).await.before_call = None;
            assert_eq!(status, 201, "{case}: {body}");
            assert!(
                body["seekId"].is_string(),
                "{case}: Bo opened their own seek: {body}"
            );
            assert!(fired.load(Ordering::SeqCst) >= 1, "{case}: the claim ran");
            let (games, invites) = {
                let data = fake_lock(&app).await;
                (data.tables.daily.games.len(), data.tables.daily.invites.clone())
            };
            assert_eq!(games, 0, "{case}: no game for either");
            let ada_seek = invites.iter().find(|row| row.id == seek_id).expect("Ada's seek");
            assert_ne!(ada_seek.state, DailyInviteState::Paired, "{case}");
            assert_eq!(ada_seek.match_id, None, "{case}");
        }
    }

    #[tokio::test]
    async fn r5440000_a_refused_claim_pairs_with_the_next_waiting_seek() {
        let (app, ada, bo) = two_friends().await;
        let dee = person(&app, 4, "Dee").await;
        let ada_seek = waiting_seek(&app, &ada).await;
        {
            let mut tx = app.db.begin(Some(&dee.id)).await.expect("a transaction");
            let older = tx
                .daily_invites_get(&ada_seek)
                .await
                .expect("a read")
                .expect("Ada's seek");
            let row = DailyInviteRow {
                id: "00000000-0000-4000-8000-000000005440".into(),
                from_profile: dee.id.clone(),
                created_at: older.created_at + 1,
                ..older
            };
            assert!(
                tx.daily_invites_create(&row, app.daily.now())
                    .await
                    .expect("a write")
            );
            tx.commit().await.expect("commit");
        }
        let spoiled = spoil("canceled", ada.id.clone(), bo.id.clone());
        let fired = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&fired);
        fake_lock(&app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "daily.seekClaim" && count.fetch_add(1, Ordering::SeqCst) == 0 {
                spoiled(tables);
            }
            CallOutcome::Proceed
        }));
        let (status, body) = api(&app, "POST", "/api/daily/seeks", &bo.token, seek_body()).await;
        fake_lock(&app).await.before_call = None;
        assert_eq!(status, 201, "{body}");
        let match_id = body["matchId"]
            .as_str()
            .expect("Bo paired with Dee's seek")
            .to_string();
        let list = list_of(&app, &dee).await;
        assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
        assert_eq!(list["games"][0]["matchId"], json!(match_id), "{list}");
        let list = list_of(&app, &ada).await;
        assert_eq!(list["games"], json!([]), "{list}");
    }
}
