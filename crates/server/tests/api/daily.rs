//! Daily games (SPEC §9.13): R3727000, R3727004, R3727005, R3727007, R3727008, R3934000, R4621000,
//! R8433000, R8433001, R8433002, R8481000, R9175000, R9988000.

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
use jackioh_server::actor::checkpoint::RULES_FINGERPRINT;
use jackioh_server::api::catalog::{LoadCatalogOptions, load_catalog};
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::game_records::refile_live_game;
use jackioh_server::api::queue::try_pair;
use jackioh_server::api::retention::purge_expired;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    DAILY_EMAIL_MIN_GAP_HOURS, DAILY_MAX_ACTIVE_GAMES, DAILY_PLAYER_EMAILS_PER_DAY, DAILY_REMINDER_HOURS,
    MATCH_ACTION_RETENTION_DAYS, MAX_SAVED_DECKS, MS_PER_DAY, MS_PER_HOUR, NOTIFICATIONS_KEEP_DAYS,
    PUSH_FIELD_MAX_LENGTH, PUSH_MAX_DEVICES,
};
use jackioh_server::daily::notify::{push_payload, sweep};
use jackioh_server::db::store::{DailyNotifyRow, MatchCheckpointRow, MatchStatus, ProfileStatus, PushSubRow};
use jackioh_shared::economy::rewards::utc_day_bounds;
use jackioh_shared::notify::{NotifyInput, WaitingGame, decide_notify};

use crate::support::common::{api, api_expect, real_decks, record_store_calls};
use crate::support::deps::{
    TestAppOptions, add_user, call, call_with_key, json_request, record_logs, send as send_request,
    test_app_with,
};
use crate::support::engine::{TEST_GLITCH_SWAP, TEST_GLITCH_VOID, fake_deck, install_test_cards};
use crate::support::store::{
    Account, account, befriend, fail_on, fake, fake_lock, feed, from, q, record_calls, stop_failing,
};

fn code_of(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

async fn app_with(db: Option<jackioh_server::db::store::Db>, options: TestAppOptions) -> Arc<App> {
    jackioh_cards::register_all();
    test_app_with(TestAppOptions { skip_fixtures: true, db, ..options }).await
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
    let n: u64 =
        person.id.rsplit('-').next().and_then(|digits| digits.parse().ok()).expect("an id `account` made");
    let email = if n == NO_EMAIL { String::new() } else { format!("user-{n}@example.test") };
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
    Account { id, name: format!("{base}#{tag}"), token }
}

async fn two_friends() -> (Arc<App>, Account, Account) {
    let app = app_with(None, TestAppOptions::default()).await;
    let (ada, bo) = friends(&app).await;
    (app, ada, bo)
}

/// Ada (1) and Bo (2), friends.
async fn friends(app: &Arc<App>) -> (Account, Account) {
    let ada = person(app, 1, "Ada").await;
    let bo = person(app, 2, "Bo").await;
    befriend(app, &ada, &bo).await;
    (ada, bo)
}

fn random_challenge(friend: &Account, days: i64) -> Value {
    json!({ "friendId": friend.id, "mode": "random", "perMoveDays": days })
}

async fn daily_game(app: &Arc<App>, from: &Account, to: &Account, days: i64) -> String {
    let body =
        api_expect(201, app, "POST", "/api/daily/challenges", &from.token, random_challenge(to, days)).await;
    let id = body["id"].as_str().expect("a challenge id").to_string();
    let body = api_expect(
        201,
        app,
        "POST",
        &format!("/api/daily/challenges/{id}/accept"),
        &to.token,
        json!({ "mode": "random" }),
    )
    .await;
    body["matchId"].as_str().expect("a match id").to_string()
}

/// `pairs` games between fresh pairs of friends, so that many games wait on a move.
async fn waiting_pairs(app: &Arc<App>, first: u32, pairs: u32) {
    for k in 0..pairs {
        let base_a = format!("Pair{k}a");
        let base_b = format!("Pair{k}b");
        let a = person(app, first + 2 * k, &base_a).await;
        let b = person(app, first + 2 * k + 1, &base_b).await;
        befriend(app, &a, &b).await;
        daily_game(app, &a, &b, 3).await;
    }
}

async fn read(app: &Arc<App>, who: &Account, match_id: &str) -> Value {
    let (status, body) =
        api(app, "GET", &format!("/api/daily/games/{match_id}"), &who.token, Value::Null).await;
    app.daily.told.idle().await;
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
    let answer = api(
        app,
        "POST",
        &format!("/api/daily/games/{match_id}/actions"),
        &who.token,
        json!({ "after": after, "nonce": nonce, "action": action }),
    )
    .await;
    app.daily.told.idle().await;
    answer
}

/// Whether `GET /api/daily` lists `match_id` as `who`'s move. Marks nothing (R4233000).
async fn list_has_move(app: &Arc<App>, who: &Account, match_id: &str) -> bool {
    let list = api_expect(200, app, "GET", "/api/daily", &who.token, Value::Null).await;
    list["games"]
        .as_array()
        .expect("games")
        .iter()
        .find(|game| game["matchId"] == match_id)
        .expect("the game is listed")["hasMove"]
        == true
}

fn legal_has(game: &Value, kind: &str) -> bool {
    game["legal"].as_array().is_some_and(|legal| legal.iter().any(|action| action["type"] == kind))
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
    game["forecast"]["attacks"].as_array().expect("a forecast's attacks").iter().map(ids_of).collect()
}

/// The attacks of `ids` with a forecast entry, not a Mayor's drawn target (R1200, R4188001).
fn forecast_of_attacks(ids: Vec<(String, String)>) -> Vec<(String, String)> {
    ids.into_iter().filter(|(_, target_id)| target_id != RANDOM_ATTACK_TARGET).collect()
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
    if first["hasMove"] == true { (players[0], players[1]) } else { (players[1], players[0]) }
}

/// A fake HTTP service recording each request: `status` for a path ending `/gone`, else 200.
async fn fake_service(status: StatusCode) -> (String, Arc<StdMutex<Vec<(String, HeaderMap, Vec<u8>)>>>) {
    type Seen = Arc<StdMutex<Vec<(String, HeaderMap, Vec<u8>)>>>;
    async fn take(
        State((seen, status)): State<(Seen, StatusCode)>,
        uri: Uri,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> StatusCode {
        seen.lock().expect("the requests").push((uri.path().to_string(), headers, body.to_vec()));
        if uri.path().ends_with("/gone") { status } else { StatusCode::CREATED }
    }
    let seen: Seen = Arc::new(StdMutex::new(Vec::new()));
    let router =
        Router::new().route("/{*rest}", axum::routing::post(take)).with_state((Arc::clone(&seen), status));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a local port");
    let address = listener.local_addr().expect("its address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    (format!("http://{address}"), seen)
}

type Requests = Arc<StdMutex<Vec<(String, HeaderMap, Vec<u8>)>>>;

/// A fake service recording every request, held until the gate opens (one permit opens it for good).
async fn held_service(status: StatusCode) -> (String, Requests, Arc<Semaphore>) {
    type Held = (Requests, StatusCode, Arc<Semaphore>);
    async fn take(
        State((seen, status, gate)): State<Held>,
        uri: Uri,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> StatusCode {
        seen.lock().expect("the requests").push((uri.path().to_string(), headers, body.to_vec()));
        let _held = gate.acquire().await;
        status
    }
    let seen: Requests = Arc::new(StdMutex::new(Vec::new()));
    let gate = Arc::new(Semaphore::new(0));
    let router = Router::new().route("/{*rest}", axum::routing::post(take)).with_state((
        Arc::clone(&seen),
        status,
        Arc::clone(&gate),
    ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a local port");
    let address = listener.local_addr().expect("its address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    (format!("http://{address}"), seen, gate)
}

/// A move's answer bound while a service stalls: under the 10 s send timeouts.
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

async fn daily_sweep(app: &Arc<App>) -> (u16, Value) {
    let (status, _headers, body) = call(app, "POST", "/daily-sweep", None, Value::Null).await;
    app.daily.told.idle().await;
    (status, body)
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
    let (status, body) = send(&app, on_move, &match_id, seq, "concede", json!({ "type": "concede" })).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(body["lostOnTime"], false, "{body}");

    app = restart(&app, &mut [&mut ada, &mut bo]).await;
    let other = if ada.id == other_id { &ada } else { &bo };
    let theirs = read(&app, other, &match_id).await;
    assert_eq!(theirs["over"], true, "{theirs}");
    assert_eq!(theirs["holds"], json!([]), "{theirs}");
    let list = api_expect(200, &app, "GET", "/api/daily", &other.token, Value::Null).await;
    assert_eq!(list["games"][0]["result"]["outcome"], "win", "{list}");
    assert_eq!(list["waiting"], 0, "{list}");
    // §9.5: the result is recorded, so the replay opens.
    api_expect(200, &app, "GET", &format!("/api/replays/{match_id}"), &other.token, Value::Null).await;
}

#[tokio::test]
async fn a_daily_game_never_builds_a_live_actor() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    assert!(app.matches.actor_for(&app, &match_id).await.is_err());
    let (status, body) =
        api(&app, "POST", &format!("/api/matches/{match_id}/rematch"), &ada.token, json!({ "stakes": 1 }))
            .await;
    assert_eq!(status, 409, "{body}");
    let refusal = json!({ "error": { "code": "daily", "message": "A daily game's rematch is a new daily challenge." } });
    assert_eq!(body, refusal);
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
    let (status, body) = send(&app, on_move, &match_id, seq - 1, "stale", json!({ "type": "endTurn" })).await;
    assert_eq!((status, code_of(&body)), (409, "stale"), "{body}");
    assert_eq!(body["game"]["seq"], seq, "the refusal carries the game as it stands: {body}");
    let (_, waiting) = holder(&app, [&ada, &bo], &match_id).await;
    let theirs = read(&app, waiting, &match_id).await;
    assert_eq!(theirs["hasMove"], false);
    assert!(!legal_has(&theirs, "endTurn"), "{theirs}");
}

/// §9.13: only the holder sends anything but a concede. Taking `setAutoEndTurn` from the other seat
/// would let them make the holder's moves stale until it lost on time.
#[tokio::test]
async fn a_player_not_holding_the_move_may_only_concede() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (on_move, waiting) = holder(&app, [&ada, &bo], &match_id).await;
    let seq = read(&app, on_move, &match_id).await["seq"].as_i64().expect("a seq");

    for (n, action) in [json!({ "type": "setAutoEndTurn", "enabled": true }), json!({ "type": "endTurn" })]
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

    let (status, body) = send(&app, on_move, &match_id, seq, "mine", json!({ "type": "endTurn" })).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["seq"], seq + 1, "{body}");
}

/// R3855000: a daily read and every action's answer carry the seat's attack forecast (R3477000), one
/// entry per legal attack, none off-move. A Mayor's drawn attacks have none (R1200, R4188001). A deal
/// that ends before any attack is dealt again.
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
    assert_eq!(forecast_ids(&body), forecast_of_attacks(legal_attack_ids(&body)), "{body}");
}

// R9238000: the opponent's last turn, shown again

async fn opponent_turn(app: &Arc<App>, who: &Account, match_id: &str, query: &str) -> (u16, Value) {
    let path = format!("/api/daily/games/{match_id}/opponent-turn{query}");
    api(app, "GET", &path, &who.token, Value::Null).await
}

fn step_numbers(turn: &Value) -> Vec<i64> {
    let steps = turn["steps"].as_array().expect("steps");
    steps.iter().map(|step| step["step"].as_i64().expect("a step's number")).collect()
}

/// The turn of whoever holds the move, ended and played on until the other holds it: random decks can leave the
/// mover a choice or another turn after the end of one, and one move then is not the whole turn (#9544).
async fn end_turn(app: &Arc<App>, players: [&Account; 2], match_id: &str) {
    let (mover, _) = holder(app, players, match_id).await;
    while holder(app, players, match_id).await.0.id == mover.id {
        let (seq, _) = log_head(app, match_id).await;
        one_move(app, players, match_id, 500 + usize::try_from(seq).expect("a seq")).await;
    }
}

#[tokio::test]
async fn r9238000_the_opponents_moves_since_the_players_last_are_shown_from_the_players_own_seat() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (first, second) = holder(&app, [&ada, &bo], &match_id).await;
    // Nobody has taken a turn yet.
    for who in [first, second] {
        assert_eq!(read(&app, who, &match_id).await["opponentTurn"], "none");
        let (status, body) = opponent_turn(&app, who, &match_id, "").await;
        assert_eq!((status, &body["turn"], &body["unseen"]), (200, &Value::Null, &Value::Null), "{body}");
        assert_eq!(step_numbers(&body), Vec::<i64>::new(), "{body}");
    }

    let before = read(&app, second, &match_id).await;
    let start = before["seq"].as_i64().expect("a seq");
    end_turn(&app, [&ada, &bo], &match_id).await;
    let after = read(&app, second, &match_id).await;
    let end = after["seq"].as_i64().expect("a seq");
    assert_eq!(after["opponentTurn"], "new", "{after}");
    let (status, body) = opponent_turn(&app, second, &match_id, "").await;
    assert_eq!(status, 200, "{body}");
    let span = json!({ "from": start, "to": end });
    assert_eq!((&body["unseen"], &body["turn"], &body["seq"]), (&span, &span, &json!(end)), "{body}");
    assert_eq!(step_numbers(&body), (start..=end).collect::<Vec<i64>>(), "{body}");
    // CLAUDE.md rule 7: each step is the view this seat's own read answered then, nothing more.
    let steps = body["steps"].as_array().expect("steps");
    assert_eq!(steps[0]["view"], before["view"]);
    assert_eq!(steps[steps.len() - 1]["view"], after["view"]);

    // The one who moved is owed nothing.
    assert_eq!(read(&app, first, &match_id).await["opponentTurn"], "none");
    let (_, body) = opponent_turn(&app, first, &match_id, "").await;
    assert_eq!((&body["turn"], &body["unseen"]), (&Value::Null, &Value::Null), "{body}");

    // Once the player has answered, the turn is only there to be shown again.
    end_turn(&app, [&ada, &bo], &match_id).await;
    assert_eq!(read(&app, second, &match_id).await["opponentTurn"], "seen");
    let (_, body) = opponent_turn(&app, second, &match_id, "").await;
    assert_eq!((&body["unseen"], &body["turn"]), (&Value::Null, &span), "{body}");
    assert_eq!(step_numbers(&body), (start..=end).collect::<Vec<i64>>(), "{body}");
}

/// R677: a swap inside the opponent's turn ends the page, and the next one is seen from the seat the player
/// plays since.
#[tokio::test]
async fn r9238000_r677_the_opponents_turn_stops_at_a_glitch_swap_and_goes_on_from_the_new_seat() {
    install_test_cards();
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    {
        let mut data = fake_lock(&app).await;
        let row = data.tables.matches.iter_mut().find(|row| row.id == match_id).expect("the match row");
        row.decks = (fake_deck(&[TEST_GLITCH_SWAP]), fake_deck(&[TEST_GLITCH_SWAP]));
    }
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (first, second) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, first, &match_id).await;
    let glitch = game["view"]["you"]["hand"]
        .as_array()
        .and_then(|hand| hand.iter().find(|card| card["defId"] == TEST_GLITCH_SWAP))
        .and_then(|card| card["instanceId"].as_str())
        .unwrap_or_else(|| panic!("the swap opens in hand: {game}"))
        .to_string();
    let before = read(&app, second, &match_id).await;
    let start = before["seq"].as_i64().expect("a seq");
    let play = json!({ "type": "play", "instanceId": glitch });
    let (status, body) = send(&app, first, &match_id, start, "the-swap", play).await;
    assert_eq!(status, 200, "{body}");
    let after = read(&app, second, &match_id).await;
    assert_eq!(after["seq"], start + 1, "{after}");
    assert_ne!(before["view"]["viewer"], after["view"]["viewer"], "the swap moved the player: {after}");

    let (status, body) = opponent_turn(&app, second, &match_id, "").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["unseen"], json!({ "from": start, "to": start + 1 }), "{body}");
    assert_eq!(step_numbers(&body), vec![start], "{body}");
    assert_eq!(body["steps"][0]["view"], before["view"]);
    let (status, body) = opponent_turn(&app, second, &match_id, &format!("?from={}", start + 1)).await;
    assert_eq!((status, step_numbers(&body)), (200, vec![start + 1]), "{body}");
    assert_eq!(body["steps"][0]["view"], after["view"]);
    let (status, body) = opponent_turn(&app, second, &match_id, &format!("?from={}", start + 2)).await;
    assert_eq!((status, code_of(&body)), (400, "bad_request"), "{body}");
    clear_overrides();
}

#[tokio::test]
async fn r9238000_only_the_games_players_read_it_and_only_the_steps_of_that_turn() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (_, second) = holder(&app, [&ada, &bo], &match_id).await;
    end_turn(&app, [&ada, &bo], &match_id).await;
    let (_, body) = opponent_turn(&app, second, &match_id, "").await;
    let (from, to) = (body["turn"]["from"].as_i64().expect("from"), body["turn"]["to"].as_i64().expect("to"));

    let (status, body) = opponent_turn(&app, second, &match_id, &format!("?from={to}")).await;
    assert_eq!((status, step_numbers(&body)), (200, vec![to]), "{body}");
    let (status, body) = opponent_turn(&app, second, &match_id, &format!("?from={from}&count=1")).await;
    assert_eq!((status, step_numbers(&body)), (200, vec![from]), "{body}");
    for outside in [from - 1, to + 1] {
        let (status, body) = opponent_turn(&app, second, &match_id, &format!("?from={outside}")).await;
        assert_eq!((status, code_of(&body)), (400, "bad_request"), "{body}");
    }

    let stranger = person(&app, 3, "Cy").await;
    let (status, body) = opponent_turn(&app, &stranger, &match_id, "").await;
    assert_eq!((status, code_of(&body)), (404, "not_found"), "{body}");
}

#[tokio::test]
async fn r9238000_a_log_the_rules_now_refuse_shows_no_steps_and_a_purged_one_is_gone() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let (_, second) = holder(&app, [&ada, &bo], &match_id).await;
    end_turn(&app, [&ada, &bo], &match_id).await;
    plant_refused_row(&app, &match_id, 1).await;
    let (status, body) = opponent_turn(&app, second, &match_id, "").await;
    assert_eq!((status, &body["turn"], &body["unseen"]), (200, &Value::Null, &Value::Null), "{body}");
    assert_eq!(step_numbers(&body), Vec::<i64>::new(), "{body}");

    let seq = read(&app, second, &match_id).await["seq"].as_i64().expect("a seq");
    let nonce = seq.to_string();
    let (status, body) = send(&app, second, &match_id, seq, &nonce, json!({ "type": "concede" })).await;
    assert_eq!(status, 200, "{body}");
    purge_its_log(&app, &match_id).await;
    let (status, body) = opponent_turn(&app, second, &match_id, "").await;
    assert_eq!((status, code_of(&body)), (410, "gone"), "{body}");
}

/// Two actions under one nonce at one seq: the store takes the second as a retry, so its clock must not
/// overwrite the first's logged move. The first commits between the second's read and write.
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
    let (status, body) = send(&app, on_move, &match_id, seq, "one-nonce", json!({ "type": "endTurn" })).await;
    fake(&app).lock().await.before_call = None;
    assert!(fired.load(Ordering::SeqCst), "the race ran");
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["seq"], seq + 1, "{body}");

    // Same holder and deadline: nobody loses on time for a move never logged.
    let mine = read(&app, on_move, &match_id).await;
    assert_eq!(mine["hasMove"], true, "{mine}");
    assert_eq!(mine["holds"][0]["deadline"], deadline, "{mine}");
    assert!(legal_has(&mine, "endTurn"), "{mine}");
    let theirs = read(&app, waiting, &match_id).await;
    assert_eq!(theirs["hasMove"], false, "{theirs}");
}

// R8433000 to R8433002: a checkpoint after every move, the state as played across a change of rules

/// The game's checkpoint, if the store holds one.
async fn stored_checkpoint(app: &Arc<App>, match_id: &str) -> Option<MatchCheckpointRow> {
    fake_lock(app).await.tables.match_checkpoints.iter().find(|row| row.match_id == match_id).cloned()
}

/// The seq and nonce of the log's newest row.
async fn log_head(app: &Arc<App>, match_id: &str) -> (i64, String) {
    let tables = &fake_lock(app).await.tables;
    let head = tables.match_actions.iter().filter(|row| row.match_id == match_id).max_by_key(|row| row.seq);
    let head = head.expect("a logged row");
    (head.seq, head.action.nonce.clone())
}

/// Rewrites the logged row `seq` as an attack by no unit under its own nonce, so the log's fold refuses
/// it, as a build whose rules changed refuses a row the game was played with.
async fn plant_refused_row(app: &Arc<App>, match_id: &str, seq: i64) {
    let mut fake = fake_lock(app).await;
    let row = fake
        .tables
        .match_actions
        .iter_mut()
        .find(|row| row.match_id == match_id && row.seq == seq)
        .expect("the logged row");
    row.action = serde_json::from_value(json!({
        "type": "attack", "attackerId": "no-such-card", "targetId": "hero-p2",
        "playerId": "p1", "nonce": row.action.nonce,
    }))
    .expect("an action");
}

const OTHER_RULES: &str = "0000000000000000";

/// What a seat's read shows of the game: its view, its legal actions and the log's seq.
fn board_of(game: &Value) -> Value {
    json!({ "view": game["view"], "legal": game["legal"], "seq": game["seq"] })
}

#[tokio::test]
async fn r8433001_a_daily_game_checkpoints_after_every_action_it_logs() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    assert!(stored_checkpoint(&app, &match_id).await.is_none(), "nothing logged, nothing stored");
    for n in 0..6 {
        one_move(&app, [&ada, &bo], &match_id, n).await;
        let saved = stored_checkpoint(&app, &match_id).await.expect("a checkpoint after every logged action");
        assert_eq!((saved.seq, saved.nonce.clone()), log_head(&app, &match_id).await, "move {n}");
        assert_eq!(saved.rules, RULES_FINGERPRINT);
    }

    let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
    let seq = read(&app, on_move, &match_id).await["seq"].as_i64().expect("a seq");
    let (status, body) = send(&app, on_move, &match_id, seq, "concede", json!({ "type": "concede" })).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert!(stored_checkpoint(&app, &match_id).await.is_none(), "a finished game holds none");
}

#[tokio::test]
async fn r8433000_a_daily_game_whose_whole_fold_refuses_plays_on_from_its_checkpoint() {
    let logs = record_logs();
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    for n in 0..4 {
        one_move(&app, [&ada, &bo], &match_id, n).await;
    }
    let earlier = stored_checkpoint(&app, &match_id).await.expect("the fourth move's checkpoint");
    for n in 4..8 {
        one_move(&app, [&ada, &bo], &match_id, n).await;
    }
    let as_played =
        (board_of(&read(&app, &ada, &match_id).await), board_of(&read(&app, &bo, &match_id).await));
    let (head, _) = log_head(&app, &match_id).await;
    assert!(earlier.seq < head, "{} < {head}", earlier.seq);

    // A deploy of other rules, which refuse the game's first row: its checkpoint is of the rules it was
    // played under, and behind the log's head.
    fake_lock(&app).await.tables.match_checkpoints.retain(|row| row.match_id != match_id);
    fake_lock(&app)
        .await
        .tables
        .match_checkpoints
        .push(MatchCheckpointRow { rules: OTHER_RULES.to_string(), ..earlier.clone() });
    plant_refused_row(&app, &match_id, 1).await;

    let first = board_of(&read(&app, &ada, &match_id).await);
    assert_eq!(first, as_played.0, "the board as played");
    let resumed = logs.named("daily.checkpoint.resumed");
    assert_eq!(resumed.len(), 1);
    assert_eq!(
        resumed[0].data,
        json!({ "matchId": match_id, "seq": earlier.seq, "reason": "rules" }),
        "only the seq and the reason, never the body"
    );
    assert_eq!(logs.named("daily.fold.errors").len(), 1);
    let reports = app.bug_reports.recorded();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].body.contains("| 1 | p1 | `attack` |"), "{}", reports[0].body);
    let restamped = stored_checkpoint(&app, &match_id).await.expect("the head's checkpoint");
    assert_eq!((restamped.seq, restamped.rules.as_str()), (head, RULES_FINGERPRINT));

    // The next read resumes from it as any read does: no whole fold, nothing more filed.
    assert_eq!(board_of(&read(&app, &bo, &match_id).await), as_played.1);
    assert_eq!(board_of(&read(&app, &ada, &match_id).await), as_played.0);
    assert_eq!(logs.named("daily.fold.errors").len(), 1);
    assert_eq!(logs.named("daily.checkpoint.resumed").len(), 1);
    assert_eq!(app.bug_reports.recorded().len(), 1);

    // And the game plays on after its head.
    one_move(&app, [&ada, &bo], &match_id, 8).await;
    assert_eq!(log_head(&app, &match_id).await.0, head + 1);
}

#[tokio::test]
async fn r8433002_a_daily_fold_refusal_is_filed_as_a_daily_game() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    for n in 0..3 {
        one_move(&app, [&ada, &bo], &match_id, n).await;
    }
    fake_lock(&app).await.tables.match_checkpoints.retain(|row| row.match_id != match_id);
    plant_refused_row(&app, &match_id, 1).await;

    read(&app, &ada, &match_id).await;
    let reports = app.bug_reports.recorded();
    assert_eq!(reports.len(), 1, "{reports:?}");
    let title = &reports[0].title;
    assert!(title.contains(&format!("match {match_id} (daily) does not rebuild from its log")), "{title}");
    assert!(title.contains("(DailyRebuild/"), "{title}");
    assert!(reports[0].body.contains("loading the daily game from its log"), "{}", reports[0].body);
    assert!(!reports[0].body.contains("no-such-card"), "{}", reports[0].body);
}

// R8481000: opening a finished game a later build's rules refuse files nothing

#[tokio::test]
async fn r8481000_a_finished_daily_games_fold_refusal_is_logged_and_files_nothing() {
    let logs = record_logs();
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    for n in 0..3 {
        one_move(&app, [&ada, &bo], &match_id, n).await;
    }
    let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
    let seq = read(&app, on_move, &match_id).await["seq"].as_i64().expect("a seq");
    let (status, body) = send(&app, on_move, &match_id, seq, "concede", json!({ "type": "concede" })).await;
    assert_eq!((status, &body["over"]), (200, &json!(true)), "{body}");
    let (_, before) = api(&app, "GET", "/api/daily", &ada.token, Value::Null).await;

    plant_refused_row(&app, &match_id, 1).await;
    for player in [&ada, &bo] {
        assert_eq!(read(&app, player, &match_id).await["over"], true);
    }
    assert_eq!(logs.named("daily.fold.finished").len(), 2, "each read says so in the server's log");
    assert!(logs.named("daily.fold.errors").is_empty());
    assert!(app.bug_reports.recorded().is_empty(), "{:?}", app.bug_reports.recorded());
    let (_, after) = api(&app, "GET", "/api/daily", &ada.token, Value::Null).await;
    assert_eq!(after["games"][0]["result"], before["games"][0]["result"], "its result stands");
}

// R9988000: a finished daily game older than the build's rules, whose record does not fold, files nothing

#[tokio::test]
async fn r9988000_a_daily_game_of_an_earlier_version_whose_record_does_not_fold_files_nothing() {
    const EARLIER: &str = "v-earlier";
    for earlier in [true, false] {
        let logs = record_logs();
        let (app, ada, bo) = two_friends().await;
        register_shipped(vec![ShippedCatalog::new(EARLIER, jackioh_cards::CATALOG.clone(), IndexMap::new())]);
        let match_id = daily_game(&app, &ada, &bo, 3).await;
        for n in 0..3 {
            one_move(&app, [&ada, &bo], &match_id, n).await;
        }
        let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
        let seq = read(&app, on_move, &match_id).await["seq"].as_i64().expect("a seq");
        let (status, body) =
            send(&app, on_move, &match_id, seq, "concede", json!({ "type": "concede" })).await;
        assert_eq!((status, &body["over"]), (200, &json!(true)), "{body}");
        let result = q!(app, results_get_by_match(&match_id)).expect("the result");

        // The row that ended the game is one the build refuses, so the fold reaches no result.
        plant_refused_row(&app, &match_id, seq + 1).await;
        {
            let mut fake = fake_lock(&app).await;
            fake.tables.game_records.clear();
            if earlier {
                let row = fake.tables.matches.iter_mut().find(|row| row.id == match_id).expect("the match");
                row.catalog_version = EARLIER.to_string();
            }
        }
        assert!(refile_live_game(&app, &match_id).await.is_none());

        let reports = app.bug_reports.recorded();
        let said = logs.named("game.record.earlier_rules");
        if earlier {
            assert!(reports.is_empty(), "{reports:?}");
            assert_eq!(said.len(), 1);
            let data = said[0].data.to_string();
            assert!(data.contains(&(seq + 1).to_string()), "names the refused row: {data}");
            assert!(!data.contains("no-such-card"), "and no card: {data}");
        } else {
            assert!(said.is_empty());
            assert_eq!(reports.len(), 1, "{reports:?}");
            assert!(reports[0].title.contains("(FinishedLog/"), "{}", reports[0].title);
        }
        let after = q!(app, results_get_by_match(&match_id)).expect("the result");
        assert_eq!(format!("{after:?}"), format!("{result:?}"), "the result stands");
        clear_overrides();
    }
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
            let (status, swept) = daily_sweep(&app).await;
            assert_eq!(status, 200, "{swept}");
            assert_eq!(swept["settled"], 1, "{swept}");
        }

        let (status, body) = send(&app, late, &match_id, seq, "too-late", json!({ "type": "endTurn" })).await;
        assert_eq!((status, code_of(&body)), (409, "time_up"), "{body}");
        let theirs = read(&app, waiting, &match_id).await;
        assert_eq!(theirs["over"], true, "{theirs}");
        assert_eq!(theirs["lostOnTime"], true, "{theirs}");
        assert_eq!(theirs["seq"], seq + 1, "one server action ends it: {theirs}");
        let (_, list) = api(&app, "GET", "/api/daily", &waiting.token, Value::Null).await;
        assert_eq!(list["games"][0]["result"], json!({ "outcome": "win", "reason": "disconnect" }), "{list}");
        let (_, list) = api(&app, "GET", "/api/daily", &late.token, Value::Null).await;
        assert_eq!(list["games"][0]["result"]["outcome"], "loss", "{list}");
    }
}

/// A one-day game past the mulligan, its deadline gone by and nothing having read it since: answers
/// the match id, the player whose move ran out and the one waiting on it.
async fn overdue_game(app: &Arc<App>, ada: Account, bo: Account) -> (String, Account, Account) {
    let match_id = daily_game(app, &ada, &bo, 1).await;
    past_the_mulligan(app, [&ada, &bo], &match_id).await;
    let ada_holds = holder(app, [&ada, &bo], &match_id).await.0.id == ada.id;
    app.daily.set_offset(MS_PER_DAY);
    if ada_holds { (match_id, ada, bo) } else { (match_id, bo, ada) }
}

#[tokio::test]
async fn r3727000_the_list_settles_an_overdue_game_before_it_answers() {
    let (app, ada, bo) = two_friends().await;
    let (match_id, late, waiting) = overdue_game(&app, ada, bo).await;

    let list = daily_list(&app, &waiting).await;
    assert_eq!(list["games"][0]["matchId"], json!(match_id), "{list}");
    assert_eq!(list["games"][0]["over"], true, "{list}");
    assert_eq!(list["games"][0]["result"], json!({ "outcome": "win", "reason": "disconnect" }), "{list}");
    assert_eq!(list["waiting"], 0, "{list}");
    let list = daily_list(&app, &late).await;
    assert_eq!(list["games"][0]["result"]["outcome"], "loss", "{list}");
}

#[tokio::test]
async fn r3727000_a_game_that_fails_to_settle_is_still_listed_as_running() {
    let (app, ada, bo) = two_friends().await;
    let (match_id, late, _) = overdue_game(&app, ada, bo).await;

    fail_on(&app, "matches.appendActions", "the store cannot answer").await;
    let list = daily_list(&app, &late).await;
    stop_failing(&app).await;
    assert_eq!(list["games"][0]["matchId"], json!(match_id), "{list}");
    assert_eq!(list["games"][0]["over"], false, "{list}");
    assert_eq!(list["games"][0]["result"], Value::Null, "{list}");

    let list = daily_list(&app, &late).await;
    assert_eq!(list["games"][0]["over"], true, "{list}");
}

// R4390000: a lapsed invite is deleted whatever became of it; the game it started plays on

#[tokio::test]
async fn r4390000_the_sweep_deletes_lapsed_invites_and_the_game_an_accept_started_plays_on() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 14).await;
    let (status, cancelled) =
        api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 3)).await;
    assert_eq!(status, 201, "{cancelled}");
    let (status, body) = api(
        &app,
        "DELETE",
        &format!("/api/daily/challenges/{}", cancelled["id"].as_str().expect("a challenge id")),
        &ada.token,
        Value::Null,
    )
    .await;
    assert_eq!(status, 204, "{body}");
    let (status, seek) =
        api(&app, "POST", "/api/daily/seeks", &ada.token, json!({ "mode": "random", "perMoveDays": 3 }))
            .await;
    assert_eq!(status, 201, "{seek}");
    assert_eq!(fake_lock(&app).await.tables.daily.invites.len(), 3);

    let (status, swept) = daily_sweep(&app).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["purged"], 0, "none has lapsed yet: {swept}");
    assert_eq!(fake_lock(&app).await.tables.daily.invites.len(), 3);

    app.daily.set_offset(jackioh_server::config::DAILY_CHALLENGE_TTL_DAYS * MS_PER_DAY + 1);
    let (status, swept) = daily_sweep(&app).await;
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

/// Dates `match_id`'s end past retention and purges: the log rows taken. The purge reads the wall clock.
async fn purge_its_log(app: &Arc<App>, match_id: &str) -> i64 {
    {
        let mut data = fake_lock(app).await;
        let row = data.tables.matches.iter_mut().find(|row| row.id == match_id).expect("the match row");
        row.finished_at = Some(now_ms() - (MATCH_ACTION_RETENTION_DAYS + 1) * MS_PER_DAY);
    }
    purge_expired(app).await.expect("the purge runs").match_actions
}

async fn log_rows(app: &Arc<App>, match_id: &str) -> usize {
    fake_lock(app).await.tables.match_actions.iter().filter(|row| row.match_id == match_id).count()
}

#[tokio::test]
async fn r3934000_a_finished_game_whose_moves_were_purged_opens_as_its_result_and_refuses_every_move() {
    let (app, ada, bo) = two_friends().await;
    let cy = person(&app, 3, "Cy").await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    past_the_mulligan(&app, [&ada, &bo], &match_id).await;
    let seq = read(&app, &ada, &match_id).await["seq"].as_i64().expect("a seq");
    let (status, body) = send(&app, &ada, &match_id, seq, "concede", json!({ "type": "concede" })).await;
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
    for key in ["matchId", "seat", "opponent", "turn", "life", "result", "endedAt", "mode", "perMoveDays"] {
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

    api_expect(404, &app, "GET", &format!("/api/daily/games/{match_id}"), &cy.token, Value::Null).await;

    let list = api_expect(200, &app, "GET", "/api/daily", &ada.token, Value::Null).await;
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
    assert_eq!(game["result"], json!({ "outcome": "win", "reason": "disconnect" }), "{game}");
    let (status, body) = send(&app, late, &match_id, seq, "too-late", json!({ "type": "endTurn" })).await;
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
    let (status, body) =
        api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 14)).await;
    assert_eq!((status, code_of(&body)), (409, "daily_full"), "{body}");
    let (status, body) =
        api(&app, "POST", "/api/daily/seeks", &ada.token, json!({ "mode": "random", "perMoveDays": 1 }))
            .await;
    assert_eq!((status, code_of(&body)), (409, "daily_full"), "{body}");

    api_expect(200, &app, "POST", "/api/queue", &ada.token, json!({ "mode": "random" })).await;
    let game = read(&app, &ada, &games[0]).await;
    let seq = game["seq"].as_i64().expect("a seq");
    let (status, body) = send(&app, &ada, &games[0], seq, "concede-0", json!({ "type": "concede" })).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    let mut tx = app.db.begin(None).await.expect("a transaction");
    assert!(tx.tickets_open_for_profile(&ada.id).await.expect("a read").is_some());
    tx.commit().await.expect("commit");

    api_expect(200, &app, "POST", "/api/queue", &cy.token, json!({ "mode": "random" })).await;
    try_pair(&app).await.expect("a sweep");
    let me = api_expect(200, &app, "GET", "/api/auth/me", &ada.token, Value::Null).await;
    let live = me["currentMatchId"].as_str().expect("in a live match").to_string();
    assert!(!games.contains(&live));
    assert!(app.matches.actor_for(&app, &live).await.is_ok());
    assert_eq!(read(&app, &ada, &games[1]).await["over"], false);
}

/// R3727004: a rival send taking the last place between the count and the write refuses each send
/// `daily_full`; a refused accept leaves its challenge open, a refused pairing seek restores its claim.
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
            let (status, body) =
                api(&app, "POST", "/api/daily/challenges", &bo.token, random_challenge(&ada, 14)).await;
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
        // R9592000: a pairing seek now takes the account's lock in its opening transaction too, so
        // the `pair` case's rival must land on the claim's recount, the second `daily.lock`, not the first.
        let fired = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&fired);
        let once = Arc::new(AtomicUsize::new(0));
        let pair = case == "pair";
        fake(&app).lock().await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "daily.lock" && once.fetch_add(1, Ordering::SeqCst) == usize::from(pair) {
                tables.daily.invites.push(rival.clone());
                done.store(true, Ordering::SeqCst);
            }
            CallOutcome::Proceed
        }));
        let (status, body) = match case {
            "challenge" => {
                api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 14)).await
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

        let held = q!(app, daily_active_count(ada.id.as_str(), app.daily.now()));
        assert_eq!(held, i64::from(DAILY_MAX_ACTIVE_GAMES), "{case}: Ada holds the cap, no more");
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
            assert_eq!(list["seeks"].as_array().map(Vec::len), Some(1), "{case}: Cy's seek is back: {list}");
            assert_eq!(list["games"], json!([]), "{case}: {list}");
        }
    }
}

/// R3727004: a game lost on time no longer counts toward the cap; each send at the cap settles it first
/// (R3727000) and goes through.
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
            let (status, body) =
                api(&app, "POST", "/api/daily/challenges", &cy.token, random_challenge(&ada, 14)).await;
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
                api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&cy, 14)).await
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
        assert_eq!(ended[0]["payload"]["reason"], json!("disconnect"), "{case}: {ended:?}");
    }
}

// Challenges

#[tokio::test]
async fn a_daily_challenge_to_an_offline_friend_opens_and_to_a_stranger_is_refused() {
    let (app, ada, bo) = two_friends().await;
    let cy = person(&app, 3, "Cy").await;

    api_expect(201, &app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 7)).await;
    let (_, theirs) = api(&app, "GET", "/api/daily", &bo.token, Value::Null).await;
    assert_eq!(theirs["challenges"]["incoming"][0]["from"]["profileId"], ada.id.as_str(), "{theirs}");
    assert_eq!(theirs["challenges"]["incoming"][0]["perMoveDays"], 7, "{theirs}");

    let (status, body) =
        api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&cy, 7)).await;
    assert_eq!(status, 404, "{body}");
    let (status, body) =
        api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 2)).await;
    assert_eq!((status, code_of(&body)), (422, "bad_time"), "{body}");
}

/// `GET /api/daily` as `who`.
async fn daily_list(app: &Arc<App>, who: &Account) -> Value {
    api_expect(200, app, "GET", "/api/daily", &who.token, Value::Null).await
}

/// The invite `id` in one of `list`'s three invite lists.
fn listed<'a>(list: &'a Value, lane: &str, id: &str) -> &'a Value {
    let rows = if lane == "seeks" { &list["seeks"] } else { &list["challenges"][lane] };
    rows.as_array()
        .and_then(|rows| rows.iter().find(|row| row["id"] == id))
        .unwrap_or_else(|| panic!("no {lane} invite {id}: {list}"))
}

/// Sends `from`'s challenge to `to`, naming `format` unless null; answers its id.
async fn challenge_in(app: &Arc<App>, from: &Account, to: &Account, format: Value) -> String {
    let mut body = random_challenge(to, 1);
    if !format.is_null() {
        body["format"] = format;
    }
    let body = api_expect(201, app, "POST", "/api/daily/challenges", &from.token, body).await;
    body["id"].as_str().expect("a challenge id").to_string()
}

async fn friend_of(app: &Arc<App>, of: &Account, n: u32, base: &str) -> Account {
    let friend = person(app, n, base).await;
    befriend(app, of, &friend).await;
    friend
}

#[tokio::test]
async fn r9175000_the_daily_list_names_an_invites_format() {
    let (app, ada, bo) = two_friends().await;
    let cy = friend_of(&app, &ada, 3, "Cy").await;
    let di = friend_of(&app, &ada, 5, "Di").await;
    let ed = friend_of(&app, &ada, 6, "Ed").await;

    let core = challenge_in(&app, &ada, &bo, json!("core")).await;
    let unnamed = challenge_in(&app, &ada, &cy, Value::Null).await;
    let all = challenge_in(&app, &ada, &di, json!("all")).await;

    // R111: the launch grant, so Ada owns a deck's cards.
    grant_entire_catalog(&app, &ada.id, None).await.expect("the launch grant");
    let deck_id = "00000000-0000-4000-8000-000000009175";
    let now = now_ms();
    q!(
        &app,
        decks_upsert(
            &from(json!({
                "id": deck_id,
                "profileId": ada.id,
                "name": "Ada's deck",
                "cards": real_decks().0,
                "portrait": null,
                "catalogVersion": app.catalog.version,
                "createdAt": now,
                "updatedAt": now,
            })),
            MAX_SAVED_DECKS as i64,
        )
    );
    let body = json!({ "friendId": ed.id, "mode": "bo1", "deckId": deck_id, "perMoveDays": 1 });
    let body = api_expect(201, &app, "POST", "/api/daily/challenges", &ada.token, body).await;
    let bo1 = body["id"].as_str().expect("a challenge id").to_string();

    let seek = json!({ "mode": "random", "perMoveDays": 3, "format": "random" });
    let body = api_expect(201, &app, "POST", "/api/daily/seeks", &ada.token, seek).await;
    let seek = body["seekId"].as_str().expect("a seek id").to_string();

    let list = daily_list(&app, &ada).await;
    assert_eq!(listed(&list, "outgoing", &core)["format"], "core", "{list}");
    // The stored pick, never a drawn format.
    assert_eq!(listed(&list, "seeks", &seek)["format"], "random", "{list}");
    for id in [&unnamed, &all, &bo1] {
        let row = listed(&list, "outgoing", id);
        assert!(row.as_object().is_some_and(|row| !row.contains_key("format")), "{row}");
    }
    let theirs = daily_list(&app, &bo).await;
    assert_eq!(listed(&theirs, "incoming", &core)["format"], "core", "{theirs}");
}

#[tokio::test]
async fn r9175000_an_invite_whose_stored_choice_is_unreadable_still_lists() {
    let (app, ada, bo) = two_friends().await;
    let cy = friend_of(&app, &ada, 3, "Cy").await;
    let unreadable = challenge_in(&app, &ada, &bo, json!("core")).await;
    let fine = challenge_in(&app, &ada, &cy, json!("core")).await;
    // A format this build does not know, as a newer build's row after a rollback.
    fake_lock(&app)
        .await
        .tables
        .daily
        .invites
        .iter_mut()
        .find(|row| row.id == unreadable)
        .expect("the stored challenge")
        .choice = json!({ "mode": "random", "format": "someday" });

    let list = daily_list(&app, &ada).await;
    let row = listed(&list, "outgoing", &unreadable);
    assert!(row.as_object().is_some_and(|row| !row.contains_key("format")), "{row}");
    assert_eq!(listed(&list, "outgoing", &fine)["format"], "core", "{list}");
}

#[tokio::test]
async fn r3727007_a_block_cancels_open_daily_challenges_and_a_running_game_goes_on() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;

    api_expect(201, &app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 7)).await;

    let (status, body) = api(&app, "POST", "/api/blocks", &bo.token, json!({ "profileId": ada.id })).await;
    assert!(status == 201 || status == 204, "{status} {body}");

    for who in [&ada, &bo] {
        let (_, list) = api(&app, "GET", "/api/daily", &who.token, Value::Null).await;
        assert_eq!(list["challenges"], json!({ "incoming": [], "outgoing": [] }), "{list}");
        assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
    }
    let game = read(&app, &ada, &match_id).await;
    assert_eq!(game["over"], false, "{game}");
    let (on_move, _) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    let (status, body) =
        send(&app, on_move, &match_id, game["seq"].as_i64().expect("a seq"), "after-block", next_move(&game))
            .await;
    assert_eq!(status, 200, "{body}");
}

// R4019000: a banned challenger's open challenge cannot be accepted and leaves the inbox;
// unbanned, it accepts again.

#[tokio::test]
async fn r4019000_a_banned_challengers_challenge_cannot_be_accepted() {
    let (app, ada, bo) = two_friends().await;
    let body =
        api_expect(201, &app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 1)).await;
    let id = body["id"].as_str().expect("a challenge id").to_string();

    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Banned).await.expect("the ban");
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
    assert_eq!(list["challenges"], json!({ "incoming": [], "outgoing": [] }), "{list}");

    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Active).await.expect("the unban");
        tx.commit().await.expect("commit");
    }
    let body = api_expect(
        201,
        &app,
        "POST",
        &format!("/api/daily/challenges/{id}/accept"),
        &bo.token,
        json!({ "mode": "random" }),
    )
    .await;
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

    let body = api_expect(201, &app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await;
    assert!(body["seekId"].is_string(), "{body}");
    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Banned).await.expect("the ban");
        tx.commit().await.expect("commit");
    }

    let body = api_expect(201, &app, "POST", "/api/daily/seeks", &bo.token, seek.clone()).await;
    assert!(body["seekId"].is_string(), "no banned pairing: {body}");

    let body = api_expect(201, &app, "POST", "/api/daily/seeks", &cy.token, seek.clone()).await;
    assert!(body["matchId"].is_string(), "{body}");

    {
        let mut tx = app.db.begin(Some(&ada.id)).await.expect("a transaction");
        tx.profiles_set_status(&ada.id, ProfileStatus::Active).await.expect("the unban");
        tx.commit().await.expect("commit");
    }
    let dan = person(&app, 4, "Dan").await;
    let body = api_expect(201, &app, "POST", "/api/daily/seeks", &dan.token, seek).await;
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
            let (status, body) =
                send(&app, &ada, &match_id, seq, "ada-concedes", json!({ "type": "concede" })).await;
            assert_eq!(status, 200, "{body}");
        }
        let (status, body) = api(&app, "DELETE", "/api/account", &ada.token, Value::Null).await;
        assert_eq!(status, 204, "by time {by_time}: {body}");
        let mut tx = app.db.begin(None).await.expect("a transaction");
        let row = tx.matches_get(&match_id).await.expect("a read").expect("the match stays");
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
        let (status, body) = send(&app, &ada, &match_id, seq, "concede", json!({ "type": "concede" })).await;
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

        let (status, body) =
            send(&app, &bo, &match_id, seq + 1, "after-the-delete", json!({ "type": "endTurn" })).await;
        assert_eq!((status, code_of(&body)), (409, "over"), "purged {purged}: {body}");
        assert_eq!(body["game"]["opponent"], gone, "purged {purged}: {body}");

        // R768: its replay still opens from Bo's seat while its log is kept.
        if !purged {
            api_expect(200, &app, "GET", &format!("/api/replays/{match_id}"), &bo.token, Value::Null).await;
        }

        let (status, body) =
            api(&app, "POST", "/api/daily/challenges", &bo.token, random_challenge(&ada, 3)).await;
        assert_eq!(status, 404, "purged {purged}: {body}");
    }
}

/// §9.13: a sweep while another runs does nothing, so no notice goes twice.
#[tokio::test]
async fn a_sweep_while_another_runs_does_nothing() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    app.daily.set_offset(MS_PER_DAY);
    let running = app.daily.begin_sweep().expect("no sweep runs yet");
    let (status, swept) = daily_sweep(&app).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["settled"], 0, "{swept}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Live);
    drop(running);
    let (_, swept) = daily_sweep(&app).await;
    assert_eq!(swept["settled"], 1, "{swept}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Finished);
}

/// §9.13: an accept whose game fails to start leaves the challenge open; a claimed seek goes back.
#[tokio::test]
async fn a_daily_game_that_fails_to_start_leaves_its_challenge_or_seek_open() {
    let (app, ada, bo) = two_friends().await;
    let body =
        api_expect(201, &app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 1)).await;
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
    api_expect(201, &app, "POST", &accept, &bo.token, json!({ "mode": "random" })).await;

    let seek = json!({ "mode": "random", "perMoveDays": 3 });
    let body = api_expect(201, &app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await;
    assert!(body["seekId"].is_string(), "{body}");
    fail_on(&app, "dailyGames.create", "the store cannot answer").await;
    let (status, body) = api(&app, "POST", "/api/daily/seeks", &bo.token, seek.clone()).await;
    stop_failing(&app).await;
    assert_eq!(status, 500, "{body}");
    let (_, list) = api(&app, "GET", "/api/daily", &ada.token, Value::Null).await;
    assert_eq!(list["seeks"].as_array().map(Vec::len), Some(1), "Ada's seek is back: {list}");
    let body = api_expect(201, &app, "POST", "/api/daily/seeks", &bo.token, seek).await;
    assert!(body["matchId"].is_string(), "it pairs with Ada's seek: {body}");
}

async fn match_status(app: &Arc<App>, match_id: &str) -> MatchStatus {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    let row = tx.matches_get(match_id).await.expect("a read").expect("the match row");
    tx.commit().await.expect("commit");
    row.status
}

/// §9.13: a result whose write failed is written by the next sweep.
#[tokio::test]
async fn a_daily_result_whose_write_failed_is_written_by_the_next_sweep() {
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    let seq = read(&app, &ada, &match_id).await["seq"].as_i64().expect("a seq");
    fail_on(&app, "results.insert", "the store cannot answer").await;
    let (status, body) = send(&app, &ada, &match_id, seq, "ada-concedes", json!({ "type": "concede" })).await;
    stop_failing(&app).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Live);

    let (status, swept) = daily_sweep(&app).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["settled"], 1, "{swept}");
    assert_eq!(match_status(&app, &match_id).await, MatchStatus::Finished);
    let (_, again) = daily_sweep(&app).await;
    assert_eq!(again["settled"], 0, "nothing is left to write: {again}");
}

/// R679: a daily game a Glitch voids leaves nothing behind, as a live one does.
#[tokio::test]
async fn r679_a_daily_game_a_glitch_voids_is_forgotten_and_holds_neither_account() {
    install_test_cards();
    let (app, ada, bo) = two_friends().await;
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    // Both decks become ones the void opens in (Quickdraw), so whichever seat takes the first turn holds it.
    {
        let mut data = fake_lock(&app).await;
        let row = data.tables.matches.iter_mut().find(|row| row.id == match_id).expect("the match row");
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
    let (status, body) =
        send(&app, on_move, &match_id, seq, "the-void", json!({ "type": "play", "instanceId": glitch }))
            .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");
    assert_eq!(body["view"]["result"], json!({ "winner": "draw", "reason": "voided" }), "{body}");

    {
        let data = fake_lock(&app).await;
        let tables = &data.tables;
        assert!(tables.matches.iter().all(|row| row.id != match_id), "the match row is forgotten");
        assert!(tables.match_actions.iter().all(|row| row.match_id != match_id), "and its log");
        assert!(tables.daily.games.iter().all(|row| row.match_id != match_id), "and its daily game");
        assert!(tables.results.is_empty(), "no result is written");
    }
    for who in [&ada, &bo] {
        let list = api_expect(200, &app, "GET", "/api/daily", &who.token, Value::Null).await;
        assert_eq!(list["games"], json!([]), "{list}");
        let (status, body) =
            api(&app, "GET", &format!("/api/daily/games/{match_id}"), &who.token, Value::Null).await;
        assert_eq!(status, 404, "{body}");
    }
    api_expect(204, &app, "DELETE", "/api/account", &bo.token, Value::Null).await;
    clear_overrides();
}

// R3727005: a game keeps the catalog it started on

const PLAYED_ON: &str = "v-daily-pinned";

#[tokio::test]
async fn r3727005_a_daily_game_plays_on_its_catalog_after_a_patch_ships_and_its_replay_hashes() {
    // As `actor/pinned.rs`: the next build prices every card past any mana.
    jackioh_cards::register_all();
    let shipped: CardDefs = jackioh_engine::catalog::registered_catalog().clone();
    register_shipped(vec![ShippedCatalog::new(PLAYED_ON, shipped.clone(), IndexMap::new())]);
    let mut priced_out = shipped;
    for def in priced_out.values_mut() {
        def.cost = CardCost::Fixed(jackioh_engine::config::MAX_MANA + 1);
    }
    register_catalog(priced_out);

    let mut catalog =
        load_catalog(LoadCatalogOptions { version: None, json: None }).await.expect("the catalog");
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
    // Turns end until a seat can pay a card's old price.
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
    let (status, body) =
        send(&app, on_move, &match_id, seq + 1, "pinned-concede", json!({ "type": "concede" })).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["over"], true, "{body}");

    api_expect(200, &app, "GET", &format!("/api/replays/{match_id}"), &ada.token, Value::Null).await;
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
    let body =
        api_expect(200, &quiet, "PUT", "/api/daily/settings", &bo.token, json!({ "emailOn": false })).await;
    assert_eq!(body["emailOn"], false, "{body}");

    let (mail_api, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { mail_api: Some(format!("{mail_api}/emails")), ..TestAppOptions::default() },
    )
    .await;
    let (status, swept) = daily_sweep(&app).await;
    assert_eq!(status, 200, "{swept}");
    assert_eq!(swept["emailed"], 2, "Ada and Cy, once each: {swept}");

    let mails: Vec<(HeaderMap, Value)> = seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(_, headers, body)| (headers.clone(), serde_json::from_slice(body).expect("a JSON mail")))
        .collect();
    let to: Vec<&str> = mails.iter().filter_map(|(_, mail)| mail["to"][0].as_str()).collect();
    assert_eq!(to.len(), 2, "{to:?}");
    assert!(to.contains(&format!("{}@example.test", ada.id).as_str()), "{to:?}");
    assert!(to.contains(&format!("{}@example.test", cy.id).as_str()), "{to:?}");
    let (headers, to_ada) = mails
        .iter()
        .find(|(_, mail)| mail["to"][0] == format!("{}@example.test", ada.id).as_str())
        .expect("Ada's mail");
    assert_eq!(headers["authorization"], "Bearer re_test_player_mail");
    assert_eq!(to_ada["subject"], "Your move in 2 JackiOh daily games", "{to_ada}");
    assert_eq!(
        to_ada["text"].as_str().map(|text| text.matches("- Your game against Bo#2: http").count()),
        Some(2),
        "{to_ada}"
    );
    assert!(
        to_ada["headers"]["List-Unsubscribe"]
            .as_str()
            .is_some_and(|value| value.contains("/api/daily/unsubscribe?token="))
    );
    assert_eq!(to_ada["headers"]["List-Unsubscribe-Post"], "List-Unsubscribe=One-Click");

    // The gap holds: a second sweep at once sends none.
    let (_, again) = daily_sweep(&app).await;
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

    let mut one_click =
        json_request("POST", &format!("/api/daily/unsubscribe?token={token}"), &Value::Null, None, None);
    one_click
        .headers_mut()
        .insert("content-type", axum::http::HeaderValue::from_static("application/x-www-form-urlencoded"));
    *one_click.body_mut() = axum::body::Body::from("List-Unsubscribe=One-Click");
    let (status, _headers, body) = send_request(&app, one_click).await;
    assert_eq!(status, 200, "{body}");
    let (_, settings) = api(&app, "GET", "/api/daily/settings", &ada_token, Value::Null).await;
    assert_eq!(settings["emailOn"], false, "{settings}");

    // And as §3.1 asks, `multipart/form-data`.
    let (status, settings) =
        api(&app, "PUT", "/api/daily/settings", &ada_token, json!({ "emailOn": true })).await;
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

/// #4016: no HTML part in the mail, and the unsubscribe page is a fixed string whatever `token`. The
/// game lines are plain text (§9.4, R1432).
#[tokio::test]
async fn daily_email_has_no_html_part_and_unsubscribe_page_reflects_no_token() {
    let (quiet, ada, bo) = two_friends().await;
    let match_id = daily_game(&quiet, &ada, &bo, 1).await;

    let (mail_api, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { mail_api: Some(format!("{mail_api}/emails")), ..TestAppOptions::default() },
    )
    .await;
    let (status, swept) = daily_sweep(&app).await;
    assert_eq!(status, 200, "{swept}");
    assert!(swept["emailed"].as_u64().unwrap_or_default() >= 1, "{swept}");

    let mails: Vec<Value> = seen
        .lock()
        .expect("the requests")
        .iter()
        .map(|(_, _, body)| serde_json::from_slice(body).expect("a JSON mail"))
        .collect();
    // An HTML part would need escaping asserts here.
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
        "<p>That link is not one of ours anymore. You can turn daily game emails off on the Daily games page.</p>",
    );
    for token in [String::new(), "not-a-uuid".to_string(), "%3Cscript%3Ealert(1)%3C%2Fscript%3E".to_string()]
    {
        let (status, _headers, body) =
            call(&app, "GET", &format!("/api/daily/unsubscribe?token={token}"), None, Value::Null).await;
        assert_eq!(status, 200, "{body}");
        let body = body.as_str().expect("an HTML page");
        assert_eq!(body, not_ours, "{body}");
        assert!(!body.contains("alert(1)"), "{body}");
        assert!(!body.contains("<script>"), "{body}");
    }

    let token = uuid::Uuid::new_v4().to_string();
    let (status, _headers, body) =
        call(&app, "GET", &format!("/api/daily/unsubscribe?token={token}"), None, Value::Null).await;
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
    (URL_SAFE_NO_PAD.encode(&bytes[36..68]), URL_SAFE_NO_PAD.encode(&bytes[bytes.len() - 65..]))
}

async fn push_app() -> Arc<App> {
    app_with(None, TestAppOptions { push_keys: Some(vapid_pair()), ..TestAppOptions::default() }).await
}

fn browser_keys() -> (String, String) {
    let rng = SystemRandom::new();
    let private = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).expect("a key");
    let public = private.compute_public_key().expect("its public key");
    let mut auth = [0_u8; 16];
    rng.fill(&mut auth).expect("random bytes");
    (URL_SAFE_NO_PAD.encode(public.as_ref()), URL_SAFE_NO_PAD.encode(auth))
}

/// Pushes a device answered `status` and one answered 201: the base URL and the endpoints left.
async fn push_answered(status: StatusCode) -> (String, Vec<String>) {
    let (push_api, seen) = fake_service(status).await;
    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
    let settings = api_expect(200, &app, "GET", "/api/daily/settings", &ada.token, Value::Null).await;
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
        assert!(headers["authorization"].to_str().is_ok_and(|value| value.starts_with("vapid t=")));
    }
    let left = push_endpoints(&app, &ada).await;
    (push_api, left)
}

#[tokio::test]
async fn a_push_subscription_answered_410_is_deleted() {
    let (push_api, left) = push_answered(StatusCode::GONE).await;
    assert_eq!(left, vec![format!("{push_api}/push/2/live")]);
}

/// §9.13: a hanging push service stalls only its own device. The slow device is subscribed first,
/// so a sequential loop would hang on it for its whole timeout; the fast device is still pushed
/// without waiting that out.
#[tokio::test]
async fn a_hung_push_device_does_not_hold_up_the_fast_one() {
    let (slow_api, slow_seen, gate) = held_service(StatusCode::CREATED).await;
    let (fast_api, fast_seen) = fake_service(StatusCode::OK).await;
    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
    subscribe(&app, &ada, 1, format!("{slow_api}/push/1/slow")).await;
    subscribe(&app, &ada, 2, format!("{fast_api}/push/2/fast")).await;

    answers_at_once("the accept", daily_game(&app, &bo, &ada, 1)).await;
    // The fast push arrives while the slow send is still held behind its closed gate.
    answers_at_once("the fast push while the slow one is held", async {
        eventually("the fast push reached its service", || {
            fast_seen.lock().expect("the requests").len() == 1
        })
        .await;
    })
    .await;

    gate.add_permits(1);
    notifier_idle(&app).await;
    // The fast device's send marked the round, and neither service was asked twice.
    assert!(notify_row(&app, &ada).await.last_push_at.is_some());
    assert_eq!(slow_seen.lock().expect("the requests").len(), 1);
    assert_eq!(fast_seen.lock().expect("the requests").len(), 1);
}

/// §9.13: one account's gone subscriptions are all deleted together: two answered 410 plus one
/// live, and only the live endpoint is left while the round is marked sent.
#[tokio::test]
async fn gone_push_subscriptions_of_one_account_are_all_deleted() {
    let (push_api, seen) = fake_service(StatusCode::GONE).await;
    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
    for (n, path) in [(1, "gone"), (2, "gone"), (3, "live")] {
        subscribe(&app, &ada, n, format!("{push_api}/push/{n}/{path}")).await;
    }

    daily_game(&app, &bo, &ada, 1).await;
    notifier_idle(&app).await;
    assert_eq!(seen.lock().expect("the requests").len(), 3);
    assert_eq!(push_endpoints(&app, &ada).await, vec![format!("{push_api}/push/3/live")]);
    assert!(notify_row(&app, &ada).await.last_push_at.is_some());
}

/// §9.13: a 403 (VAPID keys changed) deletes the subscription.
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

/// §9.13: a 429 is retried next sweep; only 404, 410 and 403 delete.
#[tokio::test]
async fn a_push_subscription_answered_429_is_kept() {
    let (push_api, left) = push_answered(StatusCode::TOO_MANY_REQUESTS).await;
    assert_eq!(left, vec![format!("{push_api}/push/1/gone"), format!("{push_api}/push/2/live")]);
}

/// §9.13: the settings count the held push devices, and no one else's.
#[tokio::test]
async fn s913_settings_push_devices_counts_the_held_subscriptions() {
    let app = app_with(None, TestAppOptions::default()).await;
    let (ada, bo) = friends(&app).await;
    let devices = |settings: &Value| settings["pushDevices"].as_u64().expect("a device count");
    let held = |n: i64, who: &Account| PushSubRow {
        id: format!("sub-{n}-{}", who.id.as_str()),
        profile_id: who.id.clone(),
        endpoint: format!("https://push.example.test/{}-{n}", who.id.as_str()),
        p256dh: format!("p256dh-{n}"),
        auth: format!("auth-{n}"),
        created_at: n,
    };
    let settings = api_expect(200, &app, "GET", "/api/daily/settings", &ada.token, Value::Null).await;
    assert_eq!(devices(&settings), 0, "{settings}");
    q!(app, push_subs_add(&held(0, &ada)));
    let settings = api_expect(200, &app, "GET", "/api/daily/settings", &ada.token, Value::Null).await;
    assert_eq!(devices(&settings), 1, "{settings}");
    for n in 1..10_i64 {
        q!(app, push_subs_add(&held(n, &ada)));
    }
    q!(app, push_subs_add(&held(0, &bo)));
    // The read counts without fetching the secrets: no full-row push read is logged.
    let calls = record_store_calls(&app).await;
    let settings = api_expect(200, &app, "GET", "/api/daily/settings", &ada.token, Value::Null).await;
    assert_eq!(devices(&settings), 10, "{settings}");
    let settings = api_expect(200, &app, "GET", "/api/daily/settings", &bo.token, Value::Null).await;
    assert_eq!(devices(&settings), 1, "{settings}");
    let seen = calls.lock().expect("the call log").clone();
    assert!(seen.contains(&"pushSubs.count".to_string()), "{seen:?}");
    assert!(!seen.iter().any(|call| call == "pushSubs.of" || call == "pushSubs.ofMany"), "{seen:?}");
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
    let row = tx.matches_get(&match_id).await.expect("a read").expect("the match");
    tx.commit().await.expect("commit");
    assert!(!row.seed.is_empty() && row.seed != match_id);
    secrets.push(row.seed);

    let now = now_ms();
    let waiting =
        |id: &str| WaitingGame { match_id: id.to_string(), since: now, deadline: now + 3 * MS_PER_DAY };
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
        (one, "Your move in a JackiOh daily game", format!("/daily/{match_id}")),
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
    let held = q!(app, push_subs_of(&who.id));
    held.into_iter().map(|row| row.endpoint).collect()
}

/// §9.8: `POST /api/daily/push` keeps only a browser push service's endpoint.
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
        let (status, body) =
            api(&app, "POST", "/api/daily/push", &ada.token, json!({ "endpoint": endpoint, "keys": keys }))
                .await;
        assert_eq!((status, code_of(&body)), (400, "bad_request"), "{endpoint}: {body}");
    }
    assert!(push_endpoints(&app, &ada).await.is_empty());

    let browser = "https://fcm.googleapis.com/fcm/send/abc:APA91b";
    let (status, body) =
        api(&app, "POST", "/api/daily/push", &ada.token, json!({ "endpoint": browser, "keys": keys })).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(push_endpoints(&app, &ada).await, vec![browser.to_string()]);
}

/// §9.8: `POST /api/daily/push` keeps only keys that decode to a 65-byte point and a 16-byte secret,
/// the ones `encrypt` needs, and writes no row for any other.
#[tokio::test]
async fn a_push_keys_that_can_never_encrypt_are_refused() {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let (p256dh, auth) = browser_keys();
    let short_auth = URL_SAFE_NO_PAD.encode([7_u8; 15]);
    let long_point = URL_SAFE_NO_PAD.encode([4_u8; 66]);
    let endpoint = "https://fcm.googleapis.com/fcm/send/abc:APA91b";
    for (bad_p256dh, bad_auth) in [
        ("not base64!".to_string(), auth.clone()),
        (p256dh.clone(), "not base64!".to_string()),
        (format!("{p256dh}="), auth.clone()),
        (p256dh.clone(), format!("{auth}==")),
        (auth.clone(), auth.clone()),
        (p256dh.clone(), p256dh.clone()),
        (long_point, auth.clone()),
        (p256dh.clone(), short_auth),
    ] {
        let keys = json!({ "p256dh": bad_p256dh, "auth": bad_auth });
        let (status, body) =
            api(&app, "POST", "/api/daily/push", &ada.token, json!({ "endpoint": endpoint, "keys": keys }))
                .await;
        assert_eq!((status, code_of(&body)), (400, "bad_request"), "{keys}: {body}");
    }
    assert!(push_endpoints(&app, &ada).await.is_empty());

    let keys = json!({ "p256dh": p256dh, "auth": auth });
    let (status, body) =
        api(&app, "POST", "/api/daily/push", &ada.token, json!({ "endpoint": endpoint, "keys": keys })).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(push_endpoints(&app, &ada).await, vec![endpoint.to_string()]);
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
        app.daily.set_offset(i64::try_from(device).expect("a few devices") * 1000);
        let (status, body) =
            api(&app, "POST", "/api/daily/push", &ada.token, json!({ "endpoint": endpoint, "keys": keys }))
                .await;
        assert_eq!(status, 204, "{body}");
    }
    assert_eq!(push_endpoints(&app, &ada).await, endpoints[1..].to_vec());
}

/// §9.8: `DELETE /api/daily/push` refuses an endpoint past `PUSH_FIELD_MAX_LENGTH`,
/// as `POST` does, and deletes nothing.
#[tokio::test]
async fn an_overlong_push_remove_is_refused() {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let kept = "https://fcm.googleapis.com/fcm/send/kept".to_string();
    subscribe(&app, &ada, 1, kept.clone()).await;
    let overlong = format!("https://fcm.googleapis.com/fcm/send/{}", "x".repeat(PUSH_FIELD_MAX_LENGTH));
    assert!(overlong.len() > PUSH_FIELD_MAX_LENGTH);
    let (status, body) =
        api(&app, "DELETE", "/api/daily/push", &ada.token, json!({ "endpoint": overlong })).await;
    assert_eq!((status, code_of(&body)), (400, "bad_request"), "{body}");
    assert_eq!(push_endpoints(&app, &ada).await, vec![kept]);
}

/// §9.8: a remove with an endpoint at exactly `PUSH_FIELD_MAX_LENGTH` reaches the delete path.
#[tokio::test]
async fn a_push_remove_at_the_field_cap_reaches_the_delete_path() {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let base = "https://fcm.googleapis.com/fcm/send/";
    let endpoint = format!("{base}{}", "x".repeat(PUSH_FIELD_MAX_LENGTH - base.len()));
    assert_eq!(endpoint.len(), PUSH_FIELD_MAX_LENGTH);
    subscribe(&app, &ada, 1, endpoint.clone()).await;
    api_expect(204, &app, "DELETE", "/api/daily/push", &ada.token, json!({ "endpoint": endpoint })).await;
    assert!(push_endpoints(&app, &ada).await.is_empty());
}

/// §9.8: a valid subscription added by `POST` is removed by `DELETE`.
#[tokio::test]
async fn a_valid_push_subscription_round_trips_through_remove() {
    let app = app_with(None, TestAppOptions::default()).await;
    let ada = person(&app, 1, "Ada").await;
    let (p256dh, auth) = browser_keys();
    let endpoint = "https://fcm.googleapis.com/fcm/send/round-trip".to_string();
    api_expect(
        204,
        &app,
        "POST",
        "/api/daily/push",
        &ada.token,
        json!({ "endpoint": endpoint, "keys": { "p256dh": p256dh, "auth": auth } }),
    )
    .await;
    assert_eq!(push_endpoints(&app, &ada).await, vec![endpoint.clone()]);
    api_expect(204, &app, "DELETE", "/api/daily/push", &ada.token, json!({ "endpoint": endpoint })).await;
    assert!(push_endpoints(&app, &ada).await.is_empty());
}

/// §9.8: a push follows no redirect.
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
            async move { (StatusCode::TEMPORARY_REDIRECT, [(axum::http::header::LOCATION, landing)]) }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a local port");
    let hop = format!("http://{}/push/hop", listener.local_addr().expect("its address"));
    tokio::spawn(async move { axum::serve(listener, router).await });

    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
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

    // Pushed, redirect not followed; no 404 or 410, so the subscription stays.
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
    q!(app, daily_notify_get(&who.id))
}

#[tokio::test]
async fn a_move_is_answered_before_its_email_goes_and_the_email_still_arrives() {
    let (mail_api, seen, gate) = held_service(StatusCode::OK).await;
    let app = app_with(
        None,
        TestAppOptions { mail_api: Some(format!("{mail_api}/emails")), ..TestAppOptions::default() },
    )
    .await;
    let (ada, bo) = friends(&app).await;

    let match_id = answers_at_once("the accept", daily_game(&app, &ada, &bo, 1)).await;
    eventually("the first mail reached the service", || seen.lock().expect("the requests").len() == 1).await;
    answers_at_once("the moves", async {
        past_the_mulligan(&app, [&ada, &bo], &match_id).await;
        one_move(&app, [&ada, &bo], &match_id, 1).await;
    })
    .await;
    assert_eq!(seen.lock().expect("the requests").len(), 1);

    gate.add_permits(1);
    notifier_idle(&app).await;
    // Bo's held mail, and the current holder's: Ada is mailed only once the move passed to her.
    let (holding, _) = holder(&app, [&ada, &bo], &match_id).await;
    let mailed = [&bo, holding];
    let mut expected: Vec<String> = mailed.iter().map(|who| format!("{}@example.test", who.id)).collect();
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

/// §9.13: a failing push service holds up no action, and a failed push is never marked.
#[tokio::test]
async fn a_failing_push_service_never_holds_the_actions_of_the_player_it_waits_on() {
    let (push_api, seen, gate) = held_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;

    answers_at_once("the first accept", daily_game(&app, &bo, &ada, 1)).await;
    eventually("Ada's push reached the service", || seen.lock().expect("the requests").len() == 1).await;
    let second = answers_at_once("the second accept", daily_game(&app, &bo, &ada, 3)).await;
    let third = answers_at_once("the third accept", daily_game(&app, &bo, &ada, 7)).await;
    answers_at_once("Ada's first action", one_move(&app, [&ada, &bo], &second, 1)).await;
    // Bo's mulligan starts the turn, so this action passes the move while Ada's push is held (R9531000).
    answers_at_once("Bo's action", one_move(&app, [&ada, &bo], &second, 2)).await;
    answers_at_once("Ada's second action", one_move(&app, [&ada, &bo], &third, 3)).await;

    gate.add_permits(1);
    notifier_idle(&app).await;
    assert_eq!(notify_row(&app, &ada).await.last_push_at, None);
}

/// §9.13: a profile already queued for the notifier is not queued again.
#[tokio::test]
async fn a_profile_queued_twice_before_the_task_reaches_it_is_notified_once() {
    let (push_api, seen, gate) = held_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;

    answers_at_once("the first accept", daily_game(&app, &bo, &ada, 1)).await;
    eventually("Ada's push reached the service", || seen.lock().expect("the requests").len() == 1).await;
    // Each accept queues both players: the second queues Ada, the third finds her queued.
    answers_at_once("the second accept", daily_game(&app, &bo, &ada, 3)).await;
    answers_at_once("the third accept", daily_game(&app, &bo, &ada, 7)).await;

    gate.add_permits(1);
    notifier_idle(&app).await;
    assert_eq!(seen.lock().expect("the requests").len(), 2);
}

/// The notifier's decisions since the last count: each reads its account's settings once.
async fn decisions(app: &Arc<App>, calls: &StdMutex<Vec<String>>) -> usize {
    notifier_idle(app).await;
    let mut calls = calls.lock().expect("call log");
    let decided = calls.iter().filter(|call| *call == "dailyNotify.get").count();
    calls.clear();
    decided
}

/// R9531000: a move that passes to nobody queues no decision; one that passes queues one, for the
/// account that gained it.
#[tokio::test]
async fn r9531000_only_a_passed_move_queues_a_notifier_decision() {
    install_test_cards();
    let (push_api, seen) = fake_service(StatusCode::OK).await;
    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;
    subscribe(&app, &bo, 2, format!("{push_api}/push/2/bo")).await;
    let match_id = daily_game(&app, &ada, &bo, 3).await;
    {
        let mut data = fake_lock(&app).await;
        let row = data.tables.matches.iter_mut().find(|row| row.id == match_id).expect("the match row");
        row.decks = (fake_deck(&[]), fake_deck(&[]));
    }
    notifier_idle(&app).await;
    let calls = record_calls(&app).await;

    one_move(&app, [&ada, &bo], &match_id, 1).await;
    assert_eq!(decisions(&app, &calls).await, 0, "a first mulligan passes to nobody");
    one_move(&app, [&ada, &bo], &match_id, 2).await;
    assert_eq!(decisions(&app, &calls).await, 1, "the second starts a turn");

    let (on_move, next) = holder(&app, [&ada, &bo], &match_id).await;
    let game = read(&app, on_move, &match_id).await;
    let card = &game["view"]["you"]["hand"][0];
    let seq = game["seq"].as_i64().expect("a seq");
    let play = json!({ "type": "play", "instanceId": card["instanceId"] });
    calls.lock().expect("call log").clear();
    let (status, played) = send(&app, on_move, &match_id, seq, "a-play", play).await;
    assert_eq!(status, 200, "{played}");
    assert_eq!(played["holds"], game["holds"], "the play passed nothing: {played}");
    assert_eq!(decisions(&app, &calls).await, 0, "a mid-turn play");

    let path = |who: &Account| if who.id == ada.id { "/push/1/ada" } else { "/push/2/bo" };
    let before = (requests_to(&seen, path(on_move)), requests_to(&seen, path(next)));
    let end = json!({ "type": "endTurn" });
    let (status, body) = send(&app, on_move, &match_id, seq + 1, "an-end", end).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(decisions(&app, &calls).await, 1, "the turn passed");
    let after = (requests_to(&seen, path(on_move)), requests_to(&seen, path(next)));
    assert_eq!(after, (before.0, before.1 + 1), "the next player alone is pushed");
    clear_overrides();
}

/// §9.13: only the email names the opponents, so a decision with no email due reads no names.
#[tokio::test]
async fn r9531000_opponents_names_are_read_only_for_an_email() {
    let app = push_app().await;
    let (ada, bo) = friends(&app).await;
    daily_game(&app, &ada, &bo, 3).await;
    notifier_idle(&app).await;
    let (push_api, _seen) = fake_service(StatusCode::OK).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;
    subscribe(&app, &bo, 2, format!("{push_api}/push/2/bo")).await;
    let calls = record_calls(&app).await;

    let swept = sweep(&app, app.daily.now()).await.expect("a sweep");
    assert_eq!((swept.emailed, swept.pushed), (0, 2), "both mulligans are pushed");
    let calls = calls.lock().expect("call log");
    let names = calls.iter().filter(|call| *call == "profiles.getMany").count();
    assert_eq!(names, 1, "the sweep's one read of the waiting accounts: {calls:?}");
}

/// Takes `n` of the UTC day's player emails, as that many sends would (#3843).
async fn spend_emails(app: &Arc<App>, day: i64, n: i32) {
    let mut tx = app.db.begin(None).await.expect("a transaction");
    for k in 1..=n {
        assert!(
            tx.daily_email_claim(day, DAILY_PLAYER_EMAILS_PER_DAY).await.expect("a claim"),
            "email {k} of {n} was free"
        );
    }
    tx.commit().await.expect("commit");
}

fn requests_to(seen: &Requests, path: &str) -> usize {
    seen.lock().expect("the requests").iter().filter(|(at, _, _)| at == path).count()
}

/// §9.13: past the day's `DAILY_PLAYER_EMAILS_PER_DAY`, a restarted sweep only pushes, logs the cap
/// once, and leaves the email for the next day.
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

/// §9.13: the after-move task and the sweep share one count.
#[tokio::test]
async fn the_after_move_queue_and_the_sweep_share_the_days_player_email_cap() {
    let (service, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        None,
        TestAppOptions { mail_api: Some(format!("{service}/emails")), ..TestAppOptions::default() },
    )
    .await;
    // Noon UTC, so the day cannot turn between the start and the sweep.
    let real = app.daily.now();
    app.daily.set_offset(utc_day_bounds(real).0 + MS_PER_DAY / 2 - real);
    let (ada, bo) = friends(&app).await;
    spend_emails(&app, utc_day_bounds(app.daily.now()).0, DAILY_PLAYER_EMAILS_PER_DAY - 1).await;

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

/// §9.13: a refused email gives its place in `DAILY_PLAYER_EMAILS_PER_DAY` back.
#[tokio::test]
async fn an_email_the_mail_service_refused_spends_none_of_the_days_cap() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (service, seen) = fake_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { mail_api: Some(format!("{service}/emails/gone")), ..TestAppOptions::default() },
    )
    .await;
    let now = app.daily.now();
    let swept = sweep(&app, now).await.expect("a sweep");
    assert_eq!(swept.emailed, 0);
    assert_eq!(requests_to(&seen, "/emails/gone"), 2);

    let today = utc_day_bounds(now).0;
    spend_emails(&app, today, DAILY_PLAYER_EMAILS_PER_DAY).await;
    let mut tx = app.db.begin(None).await.expect("a transaction");
    assert!(!tx.daily_email_claim(today, DAILY_PLAYER_EMAILS_PER_DAY).await.expect("a claim"));
    tx.commit().await.expect("commit");
}

/// §9.13: the task and the sweep on one profile at once send one email and one push: the task's lock
/// spans decide, send and mark-sent, and the sweep then finds nothing due.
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
    let (ada, bo) = friends(&app).await;
    subscribe(&app, &ada, 1, format!("{push_api}/push/1/ada")).await;
    subscribe(&app, &bo, 2, format!("{push_api}/push/2/bo")).await;

    answers_at_once("the accept", daily_game(&app, &ada, &bo, 1)).await;
    eventually("Bo's mail reached the service", || mail_seen.lock().expect("the requests").len() == 1).await;

    // The sweep starts while that send is held: it collides with the task on Bo.
    let sweep = tokio::spawn({
        let app = Arc::clone(&app);
        async move { sweep(&app, app.daily.now()).await }
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    // The sweep stalls behind the gate; which seat it reaches first is a coin toss.
    assert!(!sweep.is_finished(), "the sweep collides instead of finishing");
    assert!(
        (1..=2).contains(&mail_seen.lock().expect("the requests").len()),
        "one or two mails while gated: {:?}",
        mail_seen.lock().expect("the requests").len()
    );

    mail_gate.add_permits(1);
    let swept = sweep.await.expect("the sweep").expect("a sweep");
    notifier_idle(&app).await;

    // One email per recipient and one push per device, however the two collided.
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
    assert_eq!(to, vec![format!("{}@example.test", ada.id), format!("{}@example.test", bo.id)]);
    let mut paths: Vec<String> =
        push_seen.lock().expect("the requests").iter().map(|(path, _, _)| path.clone()).collect();
    paths.sort();
    assert_eq!(paths, vec!["/push/1/ada".to_string(), "/push/2/bo".to_string()]);
    for who in [&ada, &bo] {
        let row = notify_row(&app, who).await;
        assert!(row.last_email_at.is_some(), "{}", who.name);
        assert!(row.last_push_at.is_some(), "{}", who.name);
    }
    assert!(swept.emailed <= 1, "the sweep emailed at most one: {}", swept.emailed);
    assert_eq!(swept.pushed, swept.emailed, "the sweep pushed for each profile it emailed");
}

/// R5548000 (§9.13): a sweep started before the move passed marks its push with the moment it covered,
/// so a sweep now sends none.
#[tokio::test]
async fn r5548000_a_sweep_started_before_the_move_marks_the_push_it_sends() {
    let (push_api, seen) = fake_service(StatusCode::OK).await;
    let app = push_app().await;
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

#[tokio::test]
async fn retry_after_push_claim_sends_no_second_push() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (push_api, seen) = fake_service(StatusCode::OK).await;
    subscribe(&quiet, &ada, 1, format!("{push_api}/push/1/ada")).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { push_keys: Some(vapid_pair()), ..TestAppOptions::default() },
    )
    .await;
    let now = app.daily.now();
    let swept = sweep(&app, now).await.expect("a sweep");
    assert_eq!((swept.emailed, swept.pushed), (0, 1), "emailed={} pushed={}", swept.emailed, swept.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 1);
    assert_eq!(notify_row(&app, &ada).await.last_push_at, Some(now));

    let again = sweep(&app, now).await.expect("a sweep");
    assert_eq!((again.emailed, again.pushed), (0, 0), "emailed={} pushed={}", again.emailed, again.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 1);
}

#[tokio::test]
async fn retry_with_same_plan_sends_once_and_prunes_gone() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (push_api, seen) = fake_service(StatusCode::GONE).await;
    subscribe(&quiet, &ada, 1, format!("{push_api}/push/1/gone")).await;
    subscribe(&quiet, &ada, 2, format!("{push_api}/push/2/live")).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { push_keys: Some(vapid_pair()), ..TestAppOptions::default() },
    )
    .await;
    let now = app.daily.now();
    let swept = sweep(&app, now).await.expect("a sweep");
    assert_eq!((swept.emailed, swept.pushed), (0, 1), "emailed={} pushed={}", swept.emailed, swept.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 2);
    assert_eq!(requests_to(&seen, "/push/2/live"), 1);
    assert_eq!(push_endpoints(&app, &ada).await, vec![format!("{push_api}/push/2/live")]);
    assert_eq!(notify_row(&app, &ada).await.last_push_at, Some(now));

    let again = sweep(&app, now).await.expect("a sweep");
    assert_eq!((again.emailed, again.pushed), (0, 0), "emailed={} pushed={}", again.emailed, again.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 2);
    assert_eq!(requests_to(&seen, "/push/2/live"), 1);
    assert_eq!(push_endpoints(&app, &ada).await, vec![format!("{push_api}/push/2/live")]);
}

#[tokio::test]
async fn push_send_failing_everywhere_leaves_next_sweep_due() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (push_api, seen) = fake_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    subscribe(&quiet, &ada, 1, format!("{push_api}/push/1/gone")).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { push_keys: Some(vapid_pair()), ..TestAppOptions::default() },
    )
    .await;
    let now = app.daily.now();
    let swept = sweep(&app, now).await.expect("a sweep");
    assert_eq!((swept.emailed, swept.pushed), (0, 0), "emailed={} pushed={}", swept.emailed, swept.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 1);
    assert_eq!(notify_row(&app, &ada).await.last_push_at, None);

    let again = sweep(&app, now).await.expect("a sweep");
    assert_eq!((again.emailed, again.pushed), (0, 0), "emailed={} pushed={}", again.emailed, again.pushed);
    assert_eq!(seen.lock().expect("the requests").len(), 2);
    assert_eq!(notify_row(&app, &ada).await.last_push_at, None);
}

/// #8441 (docs/implicit-states.md, state 37, DN7): an email that went but whose mark-sent write failed is
/// due again, and its retry carries the same Resend `Idempotency-Key` (`email_key`: the previous mark and
/// the games, both unchanged), so the mail service drops the second (§9.13, #7849).
#[tokio::test]
async fn an_email_whose_mark_failed_goes_again_under_its_idempotency_key() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (service, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { mail_api: Some(format!("{service}/emails")), ..TestAppOptions::default() },
    )
    .await;
    let keys = |seen: &Requests| -> Vec<String> {
        seen.lock()
            .expect("the requests")
            .iter()
            .filter(|(at, _, _)| at == "/emails")
            .map(|(_, headers, _)| {
                headers
                    .get("idempotency-key")
                    .and_then(|key| key.to_str().ok())
                    .expect("an idempotency key")
                    .to_string()
            })
            .collect()
    };
    let now = app.daily.now();
    fail_on(&app, "dailyNotify.sent", "the store cannot answer").await;
    let swept = sweep(&app, now).await.expect("a sweep");
    stop_failing(&app).await;
    assert_eq!(swept.emailed, 0, "the mark failed, so nothing counts as sent");
    // Both players owe the game something at its start, so each is emailed once, under a key of their own.
    let mut first = keys(&seen);
    first.sort();
    assert_eq!(first.len(), 2, "{first:?}");
    assert_ne!(first[0], first[1]);
    assert_eq!(notify_row(&app, &ada).await.last_email_at, None);

    let again = sweep(&app, now).await.expect("a sweep");
    assert_eq!(again.emailed, 2);
    let mut retried = keys(&seen).split_off(2);
    retried.sort();
    assert_eq!(retried, first, "each retry reuses its account's key");
    assert_eq!(notify_row(&app, &ada).await.last_email_at, Some(now));
}

/// #8441 (state 37, DN4): a push claimed (`last_push_at` moved before the send, #7934) whose send failed
/// and whose release then failed stays claimed: the next sweep sends no push for those games. Neither
/// §9.13 nor #7934 says whether a lost reminder is preferred to a second one here (unspecified).
#[tokio::test]
async fn a_failed_push_whose_claim_could_not_be_released_is_not_sent_again() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (push_api, seen) = fake_service(StatusCode::INTERNAL_SERVER_ERROR).await;
    subscribe(&quiet, &ada, 1, format!("{push_api}/push/1/gone")).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { push_keys: Some(vapid_pair()), ..TestAppOptions::default() },
    )
    .await;
    let now = app.daily.now();
    fail_on(&app, "dailyNotify.pushRelease", "the store cannot answer").await;
    let swept = sweep(&app, now).await.expect("a sweep");
    stop_failing(&app).await;
    assert_eq!(swept.pushed, 0);
    assert_eq!(seen.lock().expect("the requests").len(), 1);
    assert_eq!(notify_row(&app, &ada).await.last_push_at, Some(now), "the claim stands");

    let again = sweep(&app, now).await.expect("a sweep");
    assert_eq!(again.pushed, 0);
    assert_eq!(seen.lock().expect("the requests").len(), 1, "no second push for the same games");
}

/// #8870 (state 37, DN12): neither channel is lost: the email goes on the next sweep (§9.13).
#[tokio::test]
async fn an_email_whose_day_count_could_not_be_read_leaves_the_push_to_go() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (service, seen) = fake_service(StatusCode::OK).await;
    subscribe(&quiet, &ada, 1, format!("{service}/push/1/live")).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions {
            mail_api: Some(format!("{service}/emails")),
            push_keys: Some(vapid_pair()),
            ..TestAppOptions::default()
        },
    )
    .await;
    let now = app.daily.now();
    fail_on(&app, "dailyEmail.claim", "the store cannot answer").await;
    let swept = sweep(&app, now).await.expect("a sweep");
    stop_failing(&app).await;
    assert_eq!((swept.emailed, swept.pushed), (0, 1), "emailed={} pushed={}", swept.emailed, swept.pushed);
    assert_eq!((requests_to(&seen, "/emails"), requests_to(&seen, "/push/1/live")), (0, 1));

    let again = sweep(&app, now).await.expect("a sweep");
    assert_eq!((again.emailed, again.pushed), (2, 0), "emailed={} pushed={}", again.emailed, again.pushed);
    assert_eq!((requests_to(&seen, "/emails"), requests_to(&seen, "/push/1/live")), (2, 1));
}

/// #8870 (state 37, DN13): a server stopped while the email goes has claimed the push and never sent it. What
/// the next server does: the email is due again, the push is not (no source says which should win).
#[tokio::test]
async fn a_push_claimed_by_a_server_stopped_before_its_send_does_not_go() {
    let (quiet, ada, bo) = two_friends().await;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;
    let (service, seen, gate) = held_service(StatusCode::OK).await;
    subscribe(&quiet, &ada, 1, format!("{service}/push/1/live")).await;
    subscribe(&quiet, &bo, 2, format!("{service}/push/2/live")).await;
    let options = || TestAppOptions {
        mail_api: Some(format!("{service}/emails")),
        push_keys: Some(vapid_pair()),
        ..TestAppOptions::default()
    };
    let stopped = app_with(Some(quiet.db.clone()), options()).await;
    let now = stopped.daily.now();
    let running = tokio::spawn({
        let app = Arc::clone(&stopped);
        async move { sweep(&app, now).await.map(|_| ()) }
    });
    eventually("the email reaches the service", || requests_to(&seen, "/emails") > 0).await;
    running.abort();
    assert!(running.await.expect_err("the stop").is_cancelled());
    let pushes = || requests_to(&seen, "/push/1/live") + requests_to(&seen, "/push/2/live");
    assert_eq!(pushes(), 0, "stopped before the push");

    gate.add_permits(Semaphore::MAX_PERMITS);
    let next = app_with(Some(quiet.db.clone()), options()).await;
    let swept = sweep(&next, now).await.expect("a sweep");
    // One of the two profiles was in hand at the stop: only the other's push goes.
    assert_eq!((swept.emailed, swept.pushed), (2, 1), "emailed={} pushed={}", swept.emailed, swept.pushed);
    assert_eq!(pushes(), 1);
}

/// R5548000 (§9.13): a game already emailed gets no second email; a newly waiting game does.
#[tokio::test]
async fn r5548000_an_email_lists_a_game_once_until_a_new_game_waits() {
    let (quiet, mut ada, mut bo) = two_friends().await;
    let stale = quiet.daily.now() - 1;
    daily_game(&quiet, &ada, &bo, 3).await;
    notifier_idle(&quiet).await;

    let (service, seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { mail_api: Some(format!("{service}/emails")), ..TestAppOptions::default() },
    )
    .await;
    ada.token = sign_in_again(&app, &ada);
    bo.token = sign_in_again(&app, &bo);
    let swept = sweep(&app, stale).await.expect("a sweep");
    assert_eq!(swept.emailed, 2, "{}", swept.emailed);
    assert_eq!(requests_to(&seen, "/emails"), 2);

    app.daily.set_offset(DAILY_EMAIL_MIN_GAP_HOURS * MS_PER_HOUR + MS_PER_HOUR);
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
    let app = push_app().await;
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
    eventually("Ada's push reached the service", || held_seen.lock().expect("the requests").len() == 1).await;

    // Bo's game was created first, so the sweep reaches him without touching Ada's lock.
    let sweep = tokio::spawn({
        let app = Arc::clone(&app);
        async move { sweep(&app, app.daily.now()).await }
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(quick_seen.lock().expect("the requests").len(), 1, "Bo is pushed while Ada's send is held");
    assert_eq!(held_seen.lock().expect("the requests").len(), 1, "Ada is pushed once, not once per caller");
    assert!(sweep.is_finished(), "the sweep skips Ada's claimed push instead of waiting on its lock");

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
    assert_eq!((mine["dailyWaiting"].clone(), theirs["dailyWaiting"].clone()), (json!(1), json!(0)));
    app.daily.set_offset(MS_PER_DAY);
    let (_, mine) = api(&app, "GET", "/api/social", &on_move.token, Value::Null).await;
    assert_eq!(mine["dailyWaiting"], 0);
}

/// Ada with one daily game at its mulligan per entry of `days`, each against a new friend.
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
    let (status, body) =
        send(app, ada, match_id, seq, &format!("mulligan-{match_id}"), next_move(&game)).await;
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
    let (status, body) =
        send(app, who, match_id, game["seq"].as_i64().expect("a seq"), nonce, next_move(&game)).await;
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

// R4039000: what the daily games write to the notification feed

mod r4039000_daily_feed {
    use super::*;
    use crate::support::store::feed_kinds;

    /// Redeals allowed until every move hands over: an All Random card can bounce the move straight
    /// back. A pass is read off the list, which marks nothing (R4233000).
    const DEALS: usize = 8;

    #[tokio::test]
    async fn r4039000_a_handover_tells_the_next_holder_alone() {
        for _ in 0..DEALS {
            let (app, ada, bo) = two_friends().await;
            let match_id = begun(&app, &ada, &bo).await;
            let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
            move_now(&app, on_move, &match_id, "hand-over").await;
            // R4233000: the list marks nothing, so the row stays unread.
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
            assert_eq!(unread(&app, on_move).await, Vec::<Value>::new(), "the mover is told nothing");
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
            // R4233000: the first row was read, so the newer one stands beside it, not over it.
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
            assert_eq!(rows[0]["payload"], json!({ "outcome": outcome, "reason": "concede" }));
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
                let (status, swept) = daily_sweep(&app).await;
                assert_eq!((status, swept["settled"].clone()), (200, json!(1)), "{swept}");
                for (who, outcome) in [(late, "loss"), (waiting, "win")] {
                    let rows = unread(&app, who).await;
                    assert_eq!(
                        rows.iter()
                            .map(|row| (row["kind"].clone(), row["payload"].clone()))
                            .collect::<Vec<_>>(),
                        vec![(json!("dailyEnded"), json!({ "outcome": outcome, "reason": "disconnect" }))],
                        "{}: {rows:?}",
                        who.name
                    );
                }
            } else {
                assert_eq!(read(&app, waiting, &match_id).await["lostOnTime"], true);
                // R4233000: both rows written unread; the settling read marked the reader's.
                let rows = unread(&app, late).await;
                assert_eq!(
                    rows.iter().map(|row| (row["kind"].clone(), row["payload"].clone())).collect::<Vec<_>>(),
                    vec![(json!("dailyEnded"), json!({ "outcome": "loss", "reason": "disconnect" }))],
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
        let (status, body) =
            api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 3)).await;
        assert_eq!(status, 201, "{body}");
        let id = body["id"].as_str().expect("a challenge id").to_string();
        let rows = unread(&app, &bo).await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(
            (rows[0]["kind"].clone(), rows[0]["subject"].clone(), rows[0]["payload"].clone()),
            (json!("dailyChallenge"), json!(id), json!({ "mode": "random", "perMoveDays": 3 }))
        );
        assert_eq!(rows[0]["actor"]["profileId"], json!(ada.id));
        assert_eq!(unread(&app, &ada).await, Vec::<Value>::new());

        let (status, body) =
            api(&app, "POST", &format!("/api/daily/challenges/{id}/decline"), &bo.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
        let rows = unread(&app, &ada).await;
        assert_eq!(
            rows.iter()
                .map(|row| (row["kind"].clone(), row["subject"].clone(), row["payload"].clone()))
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
        let (_, body) =
            api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 7)).await;
        let id = body["id"].as_str().expect("a challenge id").to_string();
        read_all(&app, &bo).await;
        let (status, body) =
            api(&app, "DELETE", &format!("/api/daily/challenges/{id}"), &ada.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(unread(&app, &ada).await, Vec::<Value>::new());
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());

        let (_, body) =
            api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 1)).await;
        let id = body["id"].as_str().expect("a challenge id").to_string();
        let body = api_expect(
            201,
            &app,
            "POST",
            &format!("/api/daily/challenges/{id}/accept"),
            &bo.token,
            json!({ "mode": "random" }),
        )
        .await;
        let rows = unread(&app, &ada).await;
        assert_eq!(
            rows.iter()
                .map(|row| (row["kind"].clone(), row["subject"].clone(), row["payload"].clone()))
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
        api_expect(201, &app, "POST", "/api/daily/seeks", &ada.token, seek.clone()).await;
        assert_eq!(feed_kinds(&feed(&app, &ada).await), Vec::<String>::new(), "a seek alone tells nobody");
        let body = api_expect(201, &app, "POST", "/api/daily/seeks", &bo.token, seek).await;
        let match_id = body["matchId"].as_str().expect("it paired").to_string();
        let rows = unread(&app, &ada).await;
        assert_eq!(
            rows.iter()
                .map(|row| (row["kind"].clone(), row["subject"].clone(), row["actor"]["profileId"].clone()))
                .collect::<Vec<_>>(),
            vec![(json!("dailyMove"), json!(match_id), json!(bo.id))]
        );
        assert_eq!(feed_kinds(&feed(&app, &bo).await), Vec::<String>::new(), "the claimer is told nothing");
    }

    #[tokio::test]
    async fn r4039000_a_block_writes_nothing() {
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        let (status, body) =
            api(&app, "POST", "/api/blocks", &bo.token, json!({ "profileId": ada.id })).await;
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
            let app = app_with(None, TestAppOptions { mail_api: mail, ..TestAppOptions::default() }).await;
            let ada = person(&app, 1, "Ada").await;
            let (status, settings) = api(&app, "GET", "/api/daily/settings", &ada.token, Value::Null).await;
            assert_eq!((status, settings["emailAvailable"].clone()), (200, json!(available)), "{settings}");
            let (status, settings) =
                api(&app, "PUT", "/api/daily/settings", &ada.token, json!({ "emailOn": false })).await;
            assert_eq!((status, settings["emailAvailable"].clone()), (200, json!(available)), "{settings}");
        }
    }
}

mod r4233000_read_on_open {
    //! R4233000: reading or acting on a daily board marks its rows read; the ender's row is born read.
    use super::*;
    use crate::support::store::feed_kinds;

    async fn social_unread(app: &Arc<App>, who: &Account) -> Value {
        let social = api_expect(200, app, "GET", "/api/social", &who.token, Value::Null).await;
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
        assert_eq!(rows[0]["payload"], json!({ "outcome": "loss", "reason": "concede" }), "{rows:?}");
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
        let (status, body) =
            api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 3)).await;
        assert_eq!(status, 201, "{body}");
        let first = body["id"].as_str().expect("a challenge id").to_string();
        let (status, body) =
            api(&app, "POST", &format!("/api/daily/challenges/{first}/decline"), &bo.token, Value::Null)
                .await;
        assert_eq!(status, 204, "{body}");
        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0]["subject"], json!(first), "{rows:?}");
        assert_eq!(rows[0]["read"], json!(true), "{rows:?}");
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());

        let (status, body) =
            api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 7)).await;
        assert_eq!(status, 201, "{body}");
        let second = body["id"].as_str().expect("a challenge id").to_string();
        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(rows.len(), 2, "{rows:?}");
        api_expect(
            201,
            &app,
            "POST",
            &format!("/api/daily/challenges/{second}/accept"),
            &bo.token,
            json!({ "mode": "random" }),
        )
        .await;
        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(
            rows.iter().map(|row| (row["subject"].clone(), row["read"].clone())).collect::<Vec<_>>(),
            vec![(json!(second), json!(true)), (json!(first), json!(true)),],
            "{rows:?}"
        );
        assert_eq!(unread(&app, &bo).await, Vec::<Value>::new());
    }

    /// R5638000: the accept's `dailyAnswered` row links the board, whose read marks it; a declined
    /// answer is marked only by the inbox.
    #[tokio::test]
    async fn r5638000_opening_the_board_marks_the_accept_that_started_it() {
        let (app, ada, bo) = two_friends().await;
        read_all(&app, &ada).await;
        read_all(&app, &bo).await;
        let (status, body) =
            api(&app, "POST", "/api/daily/challenges", &ada.token, random_challenge(&bo, 3)).await;
        assert_eq!(status, 201, "{body}");
        let challenge = body["id"].as_str().expect("a challenge id").to_string();
        let body = api_expect(
            201,
            &app,
            "POST",
            &format!("/api/daily/challenges/{challenge}/accept"),
            &bo.token,
            json!({ "mode": "random" }),
        )
        .await;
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

    /// R5535000: cancelled, unfriended (R3727007) and lapsed challenges stop counting, rows still unread.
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
                let body = api_expect(201, &app, "POST", "/api/daily/challenges", &ada_token, body).await;
                body["id"].as_str().expect("a challenge id").to_string()
            }
        };
        let cancelled = challenge(3).await;
        assert_eq!(social_unread(&app, &bo).await, json!(1));
        let (status, body) =
            api(&app, "DELETE", &format!("/api/daily/challenges/{cancelled}"), &ada.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(social_unread(&app, &bo).await, json!(0));

        let unfriended = challenge(3).await;
        assert_eq!(social_unread(&app, &bo).await, json!(1));
        api_expect(204, &app, "DELETE", &format!("/api/friends/{}", bo.id), &ada.token, Value::Null).await;
        assert_eq!(social_unread(&app, &bo).await, json!(0));
        befriend(&app, &ada, &bo).await;
        assert_eq!(social_unread(&app, &bo).await, json!(0));

        let lapsed = challenge(7).await;
        assert_eq!(social_unread(&app, &bo).await, json!(1));
        app.daily.set_offset(jackioh_server::config::DAILY_CHALLENGE_TTL_DAYS * MS_PER_DAY + 1);
        let (status, swept) = daily_sweep(&app).await;
        assert_eq!(status, 200, "{swept}");
        assert_eq!(swept["expired"], 1, "{swept}");
        assert_eq!(social_unread(&app, &bo).await, json!(0));

        let rows = of_kind(&app, &bo, "dailyChallenge").await;
        assert_eq!(
            rows.iter().map(|row| (row["subject"].clone(), row["read"].clone())).collect::<Vec<_>>(),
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
        // Every mark fails; the move is still answered.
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
        assert!(!logs.named("notifications.mark_failed").is_empty(), "{:?}", logs.entries());
    }
}

mod r8852000_a_move_is_one_write {
    use super::*;
    use crate::support::store::record_calls;

    /// What a read asks of the store before it answers.
    const READ: [&str; 6] = [
        "dailyGames.get",
        "matches.get",
        "matches.actions",
        "matches.checkpoint",
        "profiles.getById",
        "dailyGames.of",
    ];

    /// The recorded calls past the caller's own lookup.
    fn from_the_game(calls: &Arc<std::sync::Mutex<Vec<String>>>) -> Vec<String> {
        let calls = calls.lock().expect("the calls").clone();
        let at = calls.iter().position(|call| call == READ[0]).expect("the game is read");
        calls[at..].to_vec()
    }

    #[tokio::test]
    async fn r8852000_a_move_reads_once_writes_once_and_tells_behind_its_answer() {
        let (app, ada, bo) = two_friends().await;
        let match_id = daily_game(&app, &ada, &bo, 3).await;
        let game = read(&app, &ada, &match_id).await;

        let calls = record_calls(&app).await;
        read(&app, &ada, &match_id).await;
        let mut want: Vec<&str> = READ.to_vec();
        want.push("notifications.markGame");
        assert_eq!(from_the_game(&calls), want, "a read");

        let calls = record_calls(&app).await;
        let seq = game["seq"].as_i64().expect("a seq");
        let (status, body) = send(&app, &ada, &match_id, seq, "keep", next_move(&game)).await;
        assert_eq!(status, 200, "{body}");
        app.daily.notifier.idle().await;
        let all = from_the_game(&calls);
        let mut answered: Vec<&str> = READ.to_vec();
        answered.extend(["matches.appendActions", "dailyGames.put", "matches.putCheckpoint"]);
        let before_the_answer: Vec<&str> = all
            .iter()
            .map(String::as_str)
            .filter(|call| answered.contains(call))
            .take(answered.len())
            .collect();
        assert_eq!(before_the_answer, answered, "{all:?}");
        for told in ["notifications.add", "notifications.markGame"] {
            assert!(all.iter().filter(|call| *call == told).count() <= 1, "{told} once at most: {all:?}");
        }
    }

    #[tokio::test]
    async fn r8852000_an_answer_waits_for_nothing_it_tells() {
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
        // The feed cannot be written.
        fail_on(&app, "notifications.add", "the store cannot answer").await;
        let seq = read(&app, on_move, &match_id).await["seq"].as_i64().expect("a seq");
        let (status, body) =
            send(&app, on_move, &match_id, seq, "concede", json!({ "type": "concede" })).await;
        assert_eq!((status, &body["over"]), (200, &json!(true)), "{body}");
        stop_failing(&app).await;
        assert_eq!(read(&app, other, &match_id).await["over"], true);
    }

    #[tokio::test]
    async fn r8852000_a_game_that_ends_on_a_read_is_told_before_the_read_marks_it() {
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        app.daily.set_offset(MS_PER_DAY + 1);
        read(&app, &ada, &match_id).await;
        let ended = of_kind(&app, &ada, "dailyEnded").await;
        assert_eq!(ended.len(), 1, "{ended:?}");
        assert_eq!(ended[0]["read"], json!(true), "the read that settled it has seen it: {ended:?}");
        assert_eq!(unread(&app, &bo).await.iter().filter(|row| row["kind"] == "dailyEnded").count(), 1);
    }

    #[tokio::test]
    async fn r8852000_a_telling_that_panics_loses_none_queued_behind_it() {
        let (app, ada, bo) = two_friends().await;
        let match_id = begun(&app, &ada, &bo).await;
        let (on_move, other) = holder(&app, [&ada, &bo], &match_id).await;
        let seq = read(&app, on_move, &match_id).await["seq"].as_i64().expect("a seq");
        // The concession queues its board's mark, then what it tells.
        fake(&app).lock().await.on_call = Some(Arc::new(|called: &str| {
            assert_ne!(called, "notifications.markGame", "the mark panics");
            Ok(())
        }));
        let nonce = seq.to_string();
        let conceded = send(&app, on_move, &match_id, seq, &nonce, json!({ "type": "concede" }));
        let (status, body) =
            tokio::time::timeout(Duration::from_secs(20), conceded).await.expect("the queue comes to rest");
        assert_eq!(status, 200, "{body}");
        stop_failing(&app).await;
        assert_eq!(of_kind(&app, other, "dailyEnded").await.len(), 1, "the other player is told");
    }

    #[tokio::test]
    async fn r8852000_a_checkpoint_the_store_refuses_fails_no_move() {
        let logs = record_logs();
        let (app, ada, bo) = two_friends().await;
        let match_id = daily_game(&app, &ada, &bo, 3).await;
        one_move(&app, [&ada, &bo], &match_id, 0).await;
        fail_on(&app, "matches.putCheckpoint", "the store cannot answer").await;
        one_move(&app, [&ada, &bo], &match_id, 1).await;
        stop_failing(&app).await;
        let (head, _) = log_head(&app, &match_id).await;
        assert_eq!(head, 2, "the action is logged once");
        assert_eq!(stored_checkpoint(&app, &match_id).await.expect("the first move's").seq, 1);
        assert_eq!(logs.named("daily.checkpoint.failed").len(), 1, "{:?}", logs.entries());
        one_move(&app, [&ada, &bo], &match_id, 2).await;
        assert_eq!(stored_checkpoint(&app, &match_id).await.expect("the third move's").seq, 3);
    }
}

/// #9314: with no game overdue, the list reads the daily games once.
#[tokio::test]
async fn list_reads_the_daily_games_once_when_none_is_overdue() {
    let (app, ada, bo) = two_friends().await;
    daily_game(&app, &ada, &bo, 1).await;

    let calls = record_calls(&app).await;
    daily_list(&app, &ada).await;
    let seen = calls.lock().expect("call log").clone();
    stop_failing(&app).await;
    assert_eq!(seen.iter().filter(|call| call.as_str() == "dailyGames.of").count(), 1, "{seen:?}");
}

/// #4510: the list reads all portraits in one match read.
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
            let row =
                data.tables.matches.iter_mut().find(|row| &row.id == match_id).expect("the game's match");
            row.portraits = Some(pair);
        }
    }

    let calls = record_calls(&app).await;
    let ada_list = api_expect(200, &app, "GET", "/api/daily", &ada.token, Value::Null).await;
    let seen = calls.lock().expect("call log").clone();
    stop_failing(&app).await;
    assert_eq!(seen.iter().filter(|call| call.as_str() == "matches.portraits").count(), 1, "{seen:?}");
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

    // No mail or device: the game's deadline comes first.
    let match_id = daily_game(&app, &ada, &bo, 1).await;
    let deadline = deadline_of(&app, &match_id).await;
    assert_eq!(next_due_at(&app).await, Some(deadline));

    app.daily.set_offset(2 * MS_PER_DAY);
    let before = app.daily.now();
    let due = next_due_at(&app).await;
    due_now(due, before, app.daily.now());
    let (status, swept) = daily_sweep(&app).await;
    assert_eq!((status, swept["settled"].as_i64()), (200, Some(1)), "{swept}");
    let lapse = fake_lock(&app).await.tables.daily.invites.iter().map(|invite| invite.expires_at).min();
    assert!(lapse.is_some(), "the accepted challenge is kept to its lapse");
    assert_eq!(next_due_at(&app).await, lapse);

    app.daily.set_offset(jackioh_server::config::DAILY_CHALLENGE_TTL_DAYS * MS_PER_DAY + 1);
    let (status, swept) = daily_sweep(&app).await;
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
    assert_eq!(next_due_at(&app).await, Some(oldest + NOTIFICATIONS_KEEP_DAYS * MS_PER_DAY + 1));
}

#[tokio::test]
async fn r4691000_next_due_counts_a_waiting_accounts_next_email() {
    let (quiet, ada, bo) = two_friends().await;
    let match_id = daily_game(&quiet, &ada, &bo, 3).await;
    let (mail_api, _seen) = fake_service(StatusCode::OK).await;
    let app = app_with(
        Some(quiet.db.clone()),
        TestAppOptions { mail_api: Some(format!("{mail_api}/emails")), ..TestAppOptions::default() },
    )
    .await;
    let before = app.daily.now();
    let due = next_due_at(&app).await;
    due_now(due, before, app.daily.now());

    let (status, swept) = daily_sweep(&app).await;
    assert_eq!((status, swept["emailed"].as_i64()), (200, Some(2)), "{swept}");
    let deadline = deadline_of(&app, &match_id).await;
    assert_eq!(next_due_at(&app).await, Some(deadline - DAILY_REMINDER_HOURS * MS_PER_HOUR));
}

/// The sleep-time check reads every waiting account's notice inputs in one statement each: the
/// store calls stay flat however many accounts wait (before #7248 they grow by 3 per account).
#[tokio::test]
async fn r4691000_next_due_store_calls_do_not_grow_with_the_waiting_accounts() {
    async fn calls_for(pairs: u32) -> Vec<String> {
        let app = app_with(None, TestAppOptions::default()).await;
        waiting_pairs(&app, 1, pairs).await;
        notifier_idle(&app).await;
        let calls = record_store_calls(&app).await;
        next_due_at(&app).await;
        stop_failing(&app).await;
        let mut seen = calls.lock().expect("the call log").clone();
        seen.sort();
        seen
    }
    let two = calls_for(2).await;
    let twelve = calls_for(12).await;
    assert!(two.contains(&"dailyNotify.getMany".to_string()), "{two:?}");
    assert!(two.contains(&"pushSubs.ofMany".to_string()), "{two:?}");
    assert_eq!(two, twelve, "2 and 12 waiting pairs cost the same store calls");
}

/// With no channel due the sweep sends nothing, so its store calls stay flat however many
/// accounts wait (before #7248 each waiting account costs its own transaction of reads).
#[tokio::test]
async fn s913_sweep_with_nothing_due_store_calls_do_not_grow_with_the_waiting_accounts() {
    async fn calls_for(pairs: u32) -> Vec<String> {
        // No mailer or push keys: no channel is ever due, so the sweep sends nothing.
        let app = app_with(None, TestAppOptions::default()).await;
        waiting_pairs(&app, 1, pairs).await;
        notifier_idle(&app).await;
        let calls = record_store_calls(&app).await;
        let (status, swept) = daily_sweep(&app).await;
        assert_eq!(status, 200, "{swept}");
        assert_eq!((swept["emailed"].clone(), swept["pushed"].clone()), (json!(0), json!(0)), "{swept}");
        stop_failing(&app).await;
        let mut seen = calls.lock().expect("the call log").clone();
        seen.sort();
        seen
    }
    let two = calls_for(2).await;
    let twelve = calls_for(12).await;
    assert!(two.contains(&"dailyNotify.getMany".to_string()), "{two:?}");
    assert!(two.contains(&"pushSubs.ofMany".to_string()), "{two:?}");
    assert_eq!(two, twelve, "2 and 12 waiting pairs cost the same store calls");
}

// R5440000: a pairing seek claims the waiting seek only with the game it writes

mod r5440000_a_pairing_seek_claims_with_its_game {
    use super::*;
    use crate::support::store::MATCH_WIN_RATES_READ;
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
        let body = api_expect(201, app, "POST", "/api/daily/seeks", &ada.token, seek_body()).await;
        body["seekId"].as_str().expect("a seek id").to_string()
    }

    /// A pairing seek held in its prepare, holding the fake's lock as a transaction does.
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
            if method == MATCH_WIN_RATES_READ && !held.swap(true, Ordering::SeqCst) {
                *slot.lock().expect("the sample") =
                    tables.daily.invites.first().map(|row| (row.state, row.id.clone()));
                entered_tx.send(()).ok();
                release_rx.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).recv_timeout(STUCK).ok();
            }
            CallOutcome::Proceed
        }));
        let (task_app, token) = (Arc::clone(app), who.token.clone());
        let request =
            tokio::spawn(
                async move { api(&task_app, "POST", "/api/daily/seeks", &token, seek_body()).await },
            );
        entered.recv_timeout(STUCK).expect("the pairing reached its prepare");
        Held { request, release, seen }
    }

    async fn list_of(app: &Arc<App>, who: &Account) -> Value {
        api_expect(200, app, "GET", "/api/daily", &who.token, Value::Null).await
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5440000_a_cut_off_pairing_seek_leaves_the_waiting_seek_listed() {
        let (app, ada, bo) = two_friends().await;
        let seek_id = waiting_seek(&app, &ada).await;
        let held = hold_pairing(&app, &bo).await;

        // A queued task takes the lock first, so the request's next store call yields and the abort lands.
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
        assert!(!(seeks.is_empty() && games.is_empty()), "Ada's seek is lost: {ada_list}");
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
        let paired = [&bo_body, &cy_body].iter().filter(|body| body["matchId"].is_string()).count();
        let opened = [&bo_body, &cy_body].iter().filter(|body| body["seekId"].is_string()).count();
        assert_eq!((paired, opened), (1, 1), "{bo_body} {cy_body}");
        let list = list_of(&app, &ada).await;
        assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
    }

    /// Each way the waiting seek can stop fitting between the read and the claim.
    fn spoil(case: &'static str, ada_id: String, bo_id: String) -> impl Fn(&mut FakeTables) {
        move |tables: &mut FakeTables| match case {
            "canceled" => {
                for row in tables.daily.invites.iter_mut().filter(|row| row.from_profile == ada_id) {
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
            assert!(body["seekId"].is_string(), "{case}: Bo opened their own seek: {body}");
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
            let older = tx.daily_invites_get(&ada_seek).await.expect("a read").expect("Ada's seek");
            let row = DailyInviteRow {
                id: "00000000-0000-4000-8000-000000005440".into(),
                from_profile: dee.id.clone(),
                created_at: older.created_at + 1,
                ..older
            };
            assert!(tx.daily_invites_create(&row, app.daily.now()).await.expect("a write"));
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
        let match_id = body["matchId"].as_str().expect("Bo paired with Dee's seek").to_string();
        let list = list_of(&app, &dee).await;
        assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
        assert_eq!(list["games"][0]["matchId"], json!(match_id), "{list}");
        let list = list_of(&app, &ada).await;
        assert_eq!(list["games"], json!([]), "{list}");
    }
}

// R9592000: two fitting seeks at once become one game, never two waiting seeks

mod r9592000_two_seeks_at_once_pair {
    use super::*;
    use jackioh_server::db::fake::{CallOutcome, FakeTables};
    use jackioh_server::db::store::{DailyInviteKind, DailyInviteState, QueueMode};

    /// Long enough for a task waiting on the fake's lock to be queued before the lock frees.
    const QUEUED: Duration = Duration::from_millis(300);

    fn seek_body() -> Value {
        json!({ "mode": "random", "perMoveDays": 3 })
    }

    async fn seek(app: &Arc<App>, who: &Account) -> (u16, Value) {
        api(app, "POST", "/api/daily/seeks", &who.token, seek_body()).await
    }

    async fn list_of(app: &Arc<App>, who: &Account) -> Value {
        api_expect(200, app, "GET", "/api/daily", &who.token, Value::Null).await
    }

    /// Both requests queued on the fake's lock, so their transactions alternate: on the old seek both
    /// peeks ran before either insert and both waited; now the second's peek sees the first's seek.
    async fn raced(app: &Arc<App>, ada: &Account, bo: &Account) -> ((u16, Value), (u16, Value)) {
        let guard = fake_lock(app).await;
        let (ada_app, bo_app) = (Arc::clone(app), Arc::clone(app));
        let (ada_token, bo_token) = (ada.token.clone(), bo.token.clone());
        let ada_req =
            tokio::spawn(
                async move { api(&ada_app, "POST", "/api/daily/seeks", &ada_token, seek_body()).await },
            );
        let bo_req =
            tokio::spawn(
                async move { api(&bo_app, "POST", "/api/daily/seeks", &bo_token, seek_body()).await },
            );
        tokio::time::sleep(QUEUED).await;
        drop(guard);
        let (ada_answer, bo_answer) = tokio::join!(ada_req, bo_req);
        (ada_answer.expect("Ada's seek"), bo_answer.expect("Bo's seek"))
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn r9592000_two_seeks_at_once_start_one_game_and_leave_none_open() {
        let (app, ada, bo) = two_friends().await;
        let ((ada_status, ada_body), (bo_status, bo_body)) = raced(&app, &ada, &bo).await;
        assert_eq!((ada_status, bo_status), (201, 201), "{ada_body} {bo_body}");
        let paired = [&ada_body, &bo_body].iter().filter(|body| body["matchId"].is_string()).count();
        let opened = [&ada_body, &bo_body].iter().filter(|body| body["seekId"].is_string()).count();
        assert_eq!((paired, opened), (1, 1), "{ada_body} {bo_body}");
        let match_id = [&ada_body, &bo_body]
            .iter()
            .find_map(|body| body["matchId"].as_str())
            .expect("the game's id")
            .to_string();
        for who in [&ada, &bo] {
            let list = list_of(&app, who).await;
            assert_eq!(list["seeks"], json!([]), "{list}");
            assert_eq!(list["games"].as_array().map(Vec::len), Some(1), "{list}");
            assert_eq!(list["games"][0]["matchId"], json!(match_id), "{list}");
        }
        let invites = fake_lock(&app).await.tables.daily.invites.clone();
        assert!(
            invites.iter().all(|row| row.state != DailyInviteState::Open),
            "no seek stays open: {invites:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn r9592000_two_seeks_at_once_for_each_players_last_place_stay_within_the_cap() {
        let (app, ada, bo) = two_friends().await;
        for _ in 1..DAILY_MAX_ACTIVE_GAMES {
            daily_game(&app, &ada, &bo, 14).await;
        }
        let ((ada_status, ada_body), (bo_status, bo_body)) = raced(&app, &ada, &bo).await;
        assert_eq!((ada_status, bo_status), (201, 201), "{ada_body} {bo_body}");
        let paired = [&ada_body, &bo_body].iter().filter(|body| body["matchId"].is_string()).count();
        let opened = [&ada_body, &bo_body].iter().filter(|body| body["seekId"].is_string()).count();
        assert_eq!((paired, opened), (1, 1), "{ada_body} {bo_body}");
        for who in [&ada, &bo] {
            let list = list_of(&app, who).await;
            assert_eq!(list["seeks"], json!([]), "{list}");
            assert_eq!(
                list["games"].as_array().map(Vec::len),
                Some(DAILY_MAX_ACTIVE_GAMES as usize),
                "{list}"
            );
            let held = q!(app, daily_active_count(who.id.as_str(), app.daily.now()));
            assert_eq!(held, i64::from(DAILY_MAX_ACTIVE_GAMES), "{list}");
        }
    }

    /// More lost claims than the old `DAILY_SEEK_PAIR_ATTEMPTS` bound allowed, while another fitting seek
    /// waits: the caller still pairs instead of opening its own.
    #[tokio::test]
    async fn r9592000_a_seeker_who_loses_several_claims_still_pairs_with_one_who_waits() {
        let (app, ada, bo) = two_friends().await;
        // Each waiter blocks every earlier one, so the setup seeks all wait instead of pairing with
        // each other; none blocks Bo, so all still fit them.
        let mut waited = Vec::new();
        for (n, name) in [(3, "Cy"), (4, "Dee"), (5, "Eli"), (6, "Fin")] {
            let waiter = person(&app, n, name).await;
            for other in &waited {
                api(&app, "POST", "/api/blocks", &waiter.token, json!({ "profileId": other })).await;
            }
            waited.push(waiter.id.clone());
            let (status, body) = seek(&app, &waiter).await;
            assert_eq!(status, 201, "{body}");
            assert!(body["seekId"].is_string(), "{body}");
        }
        for other in &waited {
            api(&app, "POST", "/api/blocks", &ada.token, json!({ "profileId": other })).await;
        }
        let (status, body) = seek(&app, &ada).await;
        assert_eq!(status, 201, "{body}");
        assert!(body["seekId"].is_string(), "{body}");

        // Spoil the first four claims by canceling each oldest fitting seek, leaving Ada's for the fifth.
        let spoiled = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&spoiled);
        let bo_id = bo.id.clone();
        let now = app.daily.now();
        fake_lock(&app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "daily.seekClaim" && count.load(Ordering::SeqCst) < 4 {
                let oldest = tables
                    .daily
                    .invites
                    .iter_mut()
                    .filter(|row| {
                        row.kind == DailyInviteKind::Seek
                            && row.state == DailyInviteState::Open
                            && row.mode == QueueMode::Random
                            && row.per_move_days == 3
                            && row.from_profile != bo_id
                            && row.expires_at > now
                            && tables
                                .profiles
                                .iter()
                                .any(|p| p.id == row.from_profile && p.status == ProfileStatus::Active)
                            && !tables.social.blocks.iter().any(|block| {
                                (block.blocker == row.from_profile && block.blocked == bo_id)
                                    || (block.blocker == bo_id && block.blocked == row.from_profile)
                            })
                    })
                    .min_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)))
                    .map(|row| row.from_profile.clone());
                if let Some(from) = oldest {
                    for row in tables.daily.invites.iter_mut().filter(|row| row.from_profile == from) {
                        row.state = DailyInviteState::Cancelled;
                    }
                }
                count.fetch_add(1, Ordering::SeqCst);
            }
            CallOutcome::Proceed
        }));
        let (status, body) = seek(&app, &bo).await;
        fake_lock(&app).await.before_call = None;
        assert_eq!(status, 201, "{body}");
        assert!(body["matchId"].is_string(), "Bo pairs with the waiting seek: {body}");
        assert!(spoiled.load(Ordering::SeqCst) >= 4, "the claims were spoiled");
        assert_eq!(list_of(&app, &bo).await["games"].as_array().map(Vec::len), Some(1));
        assert_eq!(list_of(&app, &ada).await["games"].as_array().map(Vec::len), Some(1));
    }
}

// R6370000 — a daily game's format

/// The started match's format and decks, from the store.
async fn format_and_decks(app: &Arc<App>, match_id: &str) -> (Option<jackioh_engine::Format>, Vec<String>) {
    let data = fake_lock(app).await;
    let row = data.tables.matches.iter().find(|row| row.id == match_id).expect("the match row");
    (row.format, row.decks.0.iter().chain(row.decks.1.iter()).cloned().collect())
}

fn assert_in(cards: &[String], format: jackioh_engine::Format) {
    for id in cards {
        let set = jackioh_cards::CATALOG.get(id).expect("a catalog card").set;
        assert!(format.holds(set), "{id} is of {set}, outside {format}");
    }
}

#[tokio::test]
async fn r6370000_a_daily_challenge_plays_the_challenger_s_format() {
    use jackioh_engine::Format;
    let (app, ada, bo) = two_friends().await;
    let mut asked = random_challenge(&bo, 3);
    asked["format"] = json!("junk");
    api_expect(400, &app, "POST", "/api/daily/challenges", &ada.token, asked.clone()).await;
    asked["format"] = json!("classic");
    let body = api_expect(201, &app, "POST", "/api/daily/challenges", &ada.token, asked).await;
    let id = body["id"].as_str().expect("a challenge id").to_string();
    // The accept asks another format: the challenger's decides.
    let body = api_expect(
        201,
        &app,
        "POST",
        &format!("/api/daily/challenges/{id}/accept"),
        &bo.token,
        json!({ "mode": "random", "format": "core" }),
    )
    .await;
    let match_id = body["matchId"].as_str().expect("a match id").to_string();
    let (format, cards) = format_and_decks(&app, &match_id).await;
    assert_eq!(format, Some(Format::Classic));
    assert_in(&cards, Format::Classic);
    for who in [&ada, &bo] {
        assert_eq!(read(&app, who, &match_id).await["format"], "classic", "both seats read it");
    }
}

#[tokio::test]
async fn r6370000_daily_seeks_pair_only_when_their_formats_pair() {
    use jackioh_engine::Format;
    let app = app_with(None, TestAppOptions::default()).await;
    let seek = |format: Option<&str>| {
        let mut body = json!({ "mode": "random", "perMoveDays": 3 });
        if let Some(format) = format {
            body["format"] = json!(format);
        }
        body
    };
    let post = |who: &Account, body: Value| {
        let (app, token) = (Arc::clone(&app), who.token.clone());
        async move { api(&app, "POST", "/api/daily/seeks", &token, body).await }
    };
    let core = person(&app, 1, "Core").await;
    let classic = person(&app, 2, "Classic").await;
    let random = person(&app, 3, "Random").await;
    let all = person(&app, 4, "All").await;
    let late = person(&app, 5, "Late").await;
    let players_of = |match_id: String| {
        let app = Arc::clone(&app);
        async move {
            let data = fake_lock(&app).await;
            data.tables.matches.iter().find(|row| row.id == match_id).expect("the match").players.clone()
        }
    };

    let (status, body) = post(&core, seek(Some("core"))).await;
    assert_eq!((status, body.get("seekId").is_some()), (201, true), "{body}");
    // Another format never pairs.
    let (status, body) = post(&classic, seek(Some("classic"))).await;
    assert_eq!((status, body.get("seekId").is_some()), (201, true), "{body}");
    // A random seek pairs with a waiting format seek and plays its format.
    let (status, body) = post(&random, seek(Some("random"))).await;
    assert_eq!(status, 201, "{body}");
    let match_id = body["matchId"].as_str().expect("a match").to_string();
    let (format, cards) = format_and_decks(&app, &match_id).await;
    let players = players_of(match_id).await;
    let (taken, left, left_format) = if [&players.0, &players.1].contains(&&core.id) {
        (Format::Core, &classic, "classic")
    } else {
        (Format::Classic, &core, "core")
    };
    assert_eq!(format, Some(taken));
    assert_in(&cards, taken);
    // An "all" seek (no format) never pairs with a format seek.
    let (status, body) = post(&all, seek(None)).await;
    assert_eq!((status, body.get("seekId").is_some()), (201, true), "{body}");
    // The same format pairs, passing over the "all" one.
    let (status, body) = post(&late, seek(Some(left_format))).await;
    assert_eq!(status, 201, "{body}");
    let match_id = body["matchId"].as_str().expect("a match").to_string();
    let (format, cards) = format_and_decks(&app, &match_id).await;
    let left_played: Format = serde_json::from_value(json!(left_format)).expect("a format");
    assert_eq!(format, Some(left_played));
    assert_in(&cards, left_played);
    let players = players_of(match_id).await;
    assert!([&players.0, &players.1].contains(&&left.id), "the {left_format} seek was the one taken");
}

// #8506: a daily route's future stays small

/// What one daily route's future may hold (#8506: past it, opt-level 0 overflowed a worker's stack).
const DAILY_ROUTE_FUTURE_BYTES: usize = 16 * 1024;

fn future_bytes<'a, Fut: std::future::Future>(
    _route: &impl Fn(&'a Arc<App>, jackioh_server::api::http::Req) -> Fut,
) -> usize {
    std::mem::size_of::<Fut>()
}

#[test]
fn a_daily_routes_future_stays_under_its_budget() {
    use jackioh_server::daily::{games, invites, notify};
    let routes = [
        ("read", future_bytes(&games::read)),
        ("act", future_bytes(&games::act)),
        ("list", future_bytes(&games::list)),
        ("challenge", future_bytes(&invites::challenge)),
        ("accept", future_bytes(&invites::accept)),
        ("seek", future_bytes(&invites::seek)),
        ("sweep", future_bytes(&notify::sweep_route)),
    ];
    let over: Vec<_> = routes.iter().filter(|(_, bytes)| *bytes > DAILY_ROUTE_FUTURE_BYTES).collect();
    assert!(over.is_empty(), "over {DAILY_ROUTE_FUTURE_BYTES} B: {over:?}");
}

/// R9566000: a daily seek or accept sent again after its answer was lost.
mod resend {
    use super::*;

    const KEY: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";
    const OTHER_KEY: &str = "0f1e2d3c-4b5a-4968-8776-655443322110";

    fn seek_body(days: i64) -> Value {
        json!({ "mode": "random", "perMoveDays": days })
    }

    async fn seek(app: &Arc<App>, who: &Account, key: &str, days: i64) -> (u16, Value) {
        let (status, _, body) =
            call_with_key(app, "POST", "/api/daily/seeks", Some(&who.token), seek_body(days), key).await;
        (status, body)
    }

    async fn accept(app: &Arc<App>, who: &Account, id: &str) -> (u16, Value) {
        let path = format!("/api/daily/challenges/{id}/accept");
        api(app, "POST", &path, &who.token, json!({ "mode": "random" })).await
    }

    async fn challenged(app: &Arc<App>, from: &Account, to: &Account) -> String {
        let body = random_challenge(to, 3);
        let body = api_expect(201, app, "POST", "/api/daily/challenges", &from.token, body).await;
        body["id"].as_str().expect("a challenge id").to_string()
    }

    /// Bo's seek and Cy's both wait, neither pairing with the other's: a second try would pair again.
    async fn two_waiting_seeks(app: &Arc<App>, bo: &Account) -> Account {
        let cy = person(app, 3, "Cy").await;
        api(app, "POST", "/api/blocks", &cy.token, json!({ "profileId": bo.id })).await;
        for who in [bo, &cy] {
            let body = api_expect(201, app, "POST", "/api/daily/seeks", &who.token, seek_body(3)).await;
            assert!(body["seekId"].is_string(), "{body}");
        }
        cy
    }

    async fn listed(app: &Arc<App>, who: &Account, what: &str) -> usize {
        let list = api_expect(200, app, "GET", "/api/daily", &who.token, Value::Null).await;
        list[what].as_array().map(Vec::len).expect("a list")
    }

    #[tokio::test]
    async fn r9566000_a_seek_sent_again_with_its_key_answers_the_game_it_paired() {
        let (app, ada, bo) = two_friends().await;
        let cy = two_waiting_seeks(&app, &bo).await;
        // The game takes Ada's last place, so a resend counted again would be refused.
        for _ in 1..DAILY_MAX_ACTIVE_GAMES {
            daily_game(&app, &ada, &bo, 14).await;
        }
        let first = seek(&app, &ada, KEY, 3).await;
        assert_eq!(first.0, 201, "{}", first.1);
        assert!(first.1["matchId"].is_string(), "{}", first.1);
        assert_eq!(seek(&app, &ada, KEY, 3).await, first);
        assert_eq!(listed(&app, &ada, "games").await, DAILY_MAX_ACTIVE_GAMES as usize);
        // Either's: seeks opened in one millisecond are taken in the order of their random ids.
        let waiting = listed(&app, &bo, "seeks").await + listed(&app, &cy, "seeks").await;
        assert_eq!(waiting, 1, "the seek the first press left still waits");
        // Another press is another seek, and another account's key is its own.
        assert_eq!(seek(&app, &ada, OTHER_KEY, 3).await.0, 409);
        let dee = person(&app, 5, "Dee").await;
        let theirs = seek(&app, &dee, KEY, 1).await;
        assert!(theirs.1["seekId"].is_string(), "{}", theirs.1);
    }

    #[tokio::test]
    async fn r9566000_a_seek_sent_again_with_its_key_answers_the_seek_it_opened() {
        let (app, ada, bo) = two_friends().await;
        let first = seek(&app, &ada, KEY, 3).await;
        assert_eq!(first.0, 201, "{}", first.1);
        assert!(first.1["seekId"].is_string(), "{}", first.1);
        assert_eq!(seek(&app, &ada, KEY, 3).await, first);
        assert_eq!(listed(&app, &ada, "seeks").await, 1);
        // Paired since, it still answers so and opens no other.
        assert!(seek(&app, &bo, OTHER_KEY, 3).await.1["matchId"].is_string());
        assert_eq!(seek(&app, &ada, KEY, 3).await, first);
        assert_eq!((listed(&app, &ada, "seeks").await, listed(&app, &ada, "games").await), (0, 1));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r9566000_two_seeks_at_once_with_one_key_start_one_game() {
        let (app, ada, bo) = two_friends().await;
        two_waiting_seeks(&app, &bo).await;
        let (one, two) = tokio::join!(seek(&app, &ada, KEY, 3), seek(&app, &ada, KEY, 3));
        assert!(one.1["matchId"].is_string(), "{}", one.1);
        assert_eq!(one, two);
        assert_eq!((listed(&app, &ada, "games").await, listed(&app, &ada, "seeks").await), (1, 0));
    }

    /// The first send commits after the second read the key and before it takes the lock, as when the
    /// first is still preparing its game: the read under the lock is what answers.
    #[tokio::test]
    async fn r9566000_a_seek_or_accept_committed_meanwhile_is_answered_under_the_lock() {
        use jackioh_server::db::fake::{CallOutcome, FakeTables};
        use jackioh_server::db::store::DailyInviteState;
        use std::sync::atomic::AtomicBool;

        for case in ["pair", "open"] {
            let (app, ada, bo) = two_friends().await;
            let first = seek(&app, &ada, KEY, 3).await;
            assert_eq!(first.0, 201, "{case}: {}", first.1);
            if case == "pair" {
                // Bo's seek waits, so the resend prepares a game with it.
                api_expect(204, &app, "DELETE", &seek_path(&first.1), &ada.token, Value::Null).await;
                assert_eq!(seek(&app, &bo, OTHER_KEY, 3).await.0, 201);
            }
            let kept = Arc::new(StdMutex::new(std::mem::take(
                &mut fake(&app).lock().await.tables.economy.idempotency_keys,
            )));
            let fired = Arc::new(AtomicBool::new(false));
            let once = Arc::clone(&fired);
            fake(&app).lock().await.before_call =
                Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
                    if method == "daily.lock" && !once.swap(true, Ordering::SeqCst) {
                        tables.economy.idempotency_keys = std::mem::take(&mut kept.lock().expect("the keys"));
                    }
                    CallOutcome::Proceed
                }));
            assert_eq!(seek(&app, &ada, KEY, 3).await, first, "{case}");
            fake(&app).lock().await.before_call = None;
            assert!(fired.load(Ordering::SeqCst), "{case}: the resend reached its write");
            assert_eq!(listed(&app, &ada, "games").await, 0, "{case}");
        }

        let (app, ada, bo) = two_friends().await;
        let id = challenged(&app, &ada, &bo).await;
        let started = "00000000-0000-4000-8000-000000009566";
        fake(&app).lock().await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "daily.lock" {
                for row in &mut tables.daily.invites {
                    row.state = DailyInviteState::Accepted;
                    row.match_id = Some(started.to_string());
                }
            }
            CallOutcome::Proceed
        }));
        assert_eq!(accept(&app, &bo, &id).await, (201, json!({ "matchId": started })));
        fake(&app).lock().await.before_call = None;
        assert_eq!(listed(&app, &bo, "games").await, 0, "the second accept wrote no game");
    }

    fn seek_path(answer: &Value) -> String {
        format!("/api/daily/seeks/{}", answer["seekId"].as_str().expect("a seek id"))
    }

    #[tokio::test]
    async fn r9566000_a_seek_key_with_another_body_is_422_and_a_refused_seek_keeps_none() {
        let (app, ada, _bo) = two_friends().await;
        let first = seek(&app, &ada, KEY, 3).await;
        assert_eq!(first.0, 201, "{}", first.1);
        let (status, body) = seek(&app, &ada, KEY, 7).await;
        assert_eq!((status, code_of(&body)), (422, "idempotency_key_reused"), "{body}");
        assert_eq!(seek(&app, &ada, "not-a-uuid", 7).await.0, 400);

        let (status, body) = seek(&app, &ada, OTHER_KEY, 3).await;
        assert_eq!((status, code_of(&body)), (409, "already_seeking"), "{body}");
        api_expect(204, &app, "DELETE", &seek_path(&first.1), &ada.token, Value::Null).await;
        let (status, body) = seek(&app, &ada, OTHER_KEY, 3).await;
        assert_eq!(status, 201, "its key runs once the refusal no longer holds: {body}");
    }

    #[tokio::test]
    async fn r9566000_an_accept_sent_again_answers_its_game_to_the_recipient_alone() {
        let (app, ada, bo) = two_friends().await;
        let cy = person(&app, 3, "Cy").await;
        let id = challenged(&app, &ada, &bo).await;
        let first = accept(&app, &bo, &id).await;
        assert_eq!(first.0, 201, "{}", first.1);
        assert!(first.1["matchId"].is_string(), "{}", first.1);
        assert_eq!(accept(&app, &bo, &id).await, first);
        for who in [&ada, &cy] {
            assert_eq!(accept(&app, who, &id).await.0, 404);
        }
        let answered = of_kind(&app, &ada, "dailyAnswered").await;
        assert_eq!(answered.len(), 1, "the challenger is told once: {answered:?}");
        // The game began, so what changes after it does not take the answer back.
        let block = json!({ "profileId": ada.id });
        let (status, _) = api(&app, "POST", "/api/blocks", &bo.token, block).await;
        assert!((200..300).contains(&status), "the block: {status}");
        assert_eq!(accept(&app, &bo, &id).await, first);
        assert_eq!(listed(&app, &bo, "games").await, 1);
    }

    #[tokio::test]
    async fn r9566000_a_challenge_declined_or_canceled_is_still_404() {
        let (app, ada, bo) = two_friends().await;
        for (who, method, tail) in [(&bo, "POST", "/decline"), (&ada, "DELETE", "")] {
            let id = challenged(&app, &ada, &bo).await;
            let path = format!("/api/daily/challenges/{id}{tail}");
            api_expect(204, &app, method, &path, &who.token, Value::Null).await;
            assert_eq!(accept(&app, &bo, &id).await.0, 404);
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r9566000_two_accepts_at_once_start_one_game_and_both_answer_it() {
        let (app, ada, bo) = two_friends().await;
        let id = challenged(&app, &ada, &bo).await;
        let (one, two) = tokio::join!(accept(&app, &bo, &id), accept(&app, &bo, &id));
        assert_eq!(one.0, 201, "{}", one.1);
        assert_eq!(one, two);
        assert_eq!(listed(&app, &bo, "games").await, 1);
    }
}
