//! R9575000 (§9.5): a player the server has put in a 1v1 match joins it while it is still starting. Each test
//! holds a door's start at one transaction, as a slow database would, and opens `/ws/match` meanwhile.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::task::JoinHandle;

use jackioh_server::actor::ws_server::{MatchCredential, WS_CLOSE, handle_match_socket};
use jackioh_server::api::http::ApiError;
use jackioh_server::api::queue::try_pair;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{MATCH_START_RECHECK_MS, MATCH_START_WAIT_SECONDS};
use jackioh_server::db::fake::HeldBegin;
use jackioh_server::seats::Seat;

use crate::support::deps::{call, test_app};
use crate::support::engine::playable;
use crate::support::socket::{FakeSocket, create_fake_socket, settle};
use crate::support::store::{Account, account, fail_on, fake_lock, from, hold_after, stop_failing};

const CLAIM: &str = "tickets.claimPair";
const FLAG: &str = "profiles.setInMatch";
/// A queue pair's or a room's transaction sets both players' flags.
const BOTH: usize = 2;

const NO_SUCH_MATCH: &str = "no such match";
const NOT_YOURS: &str = "you're not in that match";

/// Real time where the clock is not paused; a paused clock jumps to it only when nothing else can run.
const STUCK: Duration = Duration::from_secs(120);

type Sweep = JoinHandle<Result<usize, ApiError>>;

struct Pair {
    app: Arc<App>,
    a: Account,
    b: Account,
    held: Arc<HeldBegin>,
    sweep: Sweep,
    match_id: String,
}

async fn queued() -> (Arc<App>, Account, Account) {
    let app = test_app().await;
    let (a, b) = (account(&app, 1, "One").await, account(&app, 2, "Two").await);
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    for (n, who) in [&a, &b].into_iter().enumerate() {
        app.queue_presence.touch(&who.id, now_ms());
        let ticket = from(json!({
            "id": format!("ticket-{n}"),
            "profileId": who.id,
            "rating": 1000,
            "mode": "bo1",
            "deck": playable()[..size],
            "trio": null,
            "catalogVersion": app.catalog.version,
            "enqueuedAt": now_ms() - 1_000,
            "status": "open",
            "matchId": null,
        }));
        fake_lock(&app).await.tables.tickets.push(ticket);
    }
    (app, a, b)
}

/// Two queued players whose pairing is held at the first transaction after `method`'s `times`th call.
async fn pairing_held_after(method: &'static str, times: usize) -> Pair {
    let (app, a, b) = queued().await;
    let held = hold_after(&app, method, times).await;
    let sweeper = Arc::clone(&app);
    let sweep = tokio::spawn(async move { try_pair(&sweeper).await.map(|report| report.made) });
    tokio::time::timeout(STUCK, held.reached.notified()).await.expect("the start is held");
    let match_id =
        fake_lock(&app).await.tables.tickets[0].match_id.clone().expect("the claimed ticket's match");
    assert!(!app.matches.has(&match_id), "the match does not stand yet");
    Pair { app, a, b, held, sweep, match_id }
}

async fn made(sweep: Sweep) -> usize {
    tokio::time::timeout(STUCK, sweep)
        .await
        .expect("the sweep ends")
        .expect("the sweep's task ends")
        .expect("the sweep answers")
}

/// Opens `/ws/match` as `who`; the task ends once the socket is seated or refused.
fn open(app: &Arc<App>, match_id: &str, who: &Account) -> (Arc<FakeSocket>, JoinHandle<()>) {
    open_with(app, match_id, MatchCredential::Bearer(Some(who.token.clone())))
}

fn open_with(
    app: &Arc<App>,
    match_id: &str,
    credential: MatchCredential,
) -> (Arc<FakeSocket>, JoinHandle<()>) {
    let socket = Arc::new(create_fake_socket());
    let (app, half) = (Arc::clone(app), socket.socket());
    let uri: axum::http::Uri = format!("/ws/match?matchId={match_id}").parse().expect("a uri");
    let task = tokio::spawn(async move { handle_match_socket(&app, &half, &uri, credential).await });
    (socket, task)
}

async fn done(task: JoinHandle<()>) {
    tokio::time::timeout(STUCK, task).await.expect("the socket is answered").expect("its task ends");
    settle().await;
}

async fn current_match(app: &Arc<App>, who: &Account) -> Value {
    let (status, _, body) = call(app, "GET", "/api/auth/me", Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body["currentMatchId"].clone()
}

fn assert_refused(socket: &FakeSocket, code: u16, words: &str) {
    assert_eq!((socket.close_code(), socket.close_reason()), (Some(code), Some(words.to_string())));
    assert!(socket.of_type("view").is_empty());
}

/// R9575000: a door's start held at `held` seats the socket opened meanwhile, once it stands.
pub(crate) async fn assert_waits_for_the_start(
    app: &Arc<App>,
    held: &HeldBegin,
    match_id: &str,
    credential: MatchCredential,
) {
    assert!(!app.matches.has(match_id), "the match does not stand yet");
    let (socket, task) = open_with(app, match_id, credential);
    settle().await;
    assert!(socket.is_open(), "it waits for the start: {:?}", socket.close_reason());
    held.go.notify_one();
    done(task).await;
    assert!(!socket.of_type("view").is_empty(), "{:?}", socket.close_reason());
}

#[tokio::test(start_paused = true)]
async fn r9575000_a_socket_opened_between_the_flags_and_the_match_gets_its_first_view() {
    let Pair { app, a, b, held, sweep, match_id } = pairing_held_after(FLAG, BOTH).await;
    for who in [&a, &b] {
        assert_eq!(current_match(&app, who).await, json!(match_id), "the account already names the match");
    }
    let (one, one_task) = open(&app, &match_id, &a);
    let (two, two_task) = open(&app, &match_id, &b);
    settle().await;
    for socket in [&one, &two] {
        assert!(socket.is_open(), "it waits for the start: {:?}", socket.close_reason());
        assert!(socket.messages().is_empty());
    }

    held.go.notify_one();
    assert_eq!(made(sweep).await, 1);
    done(one_task).await;
    done(two_task).await;
    for socket in [&one, &two] {
        assert!(socket.is_open(), "{:?}", socket.close_reason());
        assert!(!socket.of_type("view").is_empty());
    }
}

/// The 4403 of issue #9575: an enqueue whose ticket another player's sweep claimed answers the match's id before
/// the in-match flags land, so the socket's profile read shows no match.
#[tokio::test(start_paused = true)]
async fn r9575000_a_socket_opened_between_the_claim_and_the_flags_waits_too() {
    let Pair { app, a, held, sweep, match_id, .. } = pairing_held_after(CLAIM, 1).await;
    assert_eq!(current_match(&app, &a).await, Value::Null, "no flag names it yet");
    let credential = MatchCredential::Bearer(Some(a.token.clone()));
    assert_waits_for_the_start(&app, &held, &match_id, credential).await;
    assert_eq!(made(sweep).await, 1);
}

#[tokio::test(start_paused = true)]
async fn r9575000_a_start_that_fails_refuses_the_waiting_socket_and_frees_both_players() {
    let Pair { app, a, b, held, sweep, match_id } = pairing_held_after(FLAG, BOTH).await;
    let (socket, task) = open(&app, &match_id, &a);
    settle().await;
    assert!(socket.is_open());

    fail_on(&app, "matches.create", "the database hiccuped").await;
    held.go.notify_one();
    assert_eq!(made(sweep).await, 0);
    done(task).await;
    stop_failing(&app).await;
    assert_refused(&socket, WS_CLOSE.not_found, NO_SUCH_MATCH);
    for who in [&a, &b] {
        assert_eq!(current_match(&app, who).await, Value::Null);
        assert_eq!(app.seats.of(&who.id), None);
    }
    let (again, task) = open(&app, &match_id, &a);
    done(task).await;
    assert_refused(&again, WS_CLOSE.forbidden, NOT_YOURS);
}

#[tokio::test(start_paused = true)]
async fn r9575000_a_stranger_is_refused_at_once_whether_the_match_is_starting_or_was_never_one() {
    let Pair { app, held, sweep, match_id, .. } = pairing_held_after(FLAG, BOTH).await;
    let stranger = account(&app, 3, "Three").await;
    for asked in [match_id.as_str(), "00000000-0000-4000-8000-000000009575"] {
        let before = tokio::time::Instant::now();
        let (socket, task) = open(&app, asked, &stranger);
        done(task).await;
        assert_refused(&socket, WS_CLOSE.forbidden, NOT_YOURS);
        assert_eq!(before.elapsed(), Duration::ZERO, "no wait tells the stranger the match exists");
    }
    held.go.notify_one();
    assert_eq!(made(sweep).await, 1);
}

#[tokio::test(start_paused = true)]
async fn r9575000_a_wait_ends_at_its_limit_and_a_later_socket_still_joins() {
    let Pair { app, a, held, sweep, match_id, .. } = pairing_held_after(FLAG, BOTH).await;
    let before = tokio::time::Instant::now();
    let waiting: Vec<_> = (0..50).map(|_| open(&app, &match_id, &a)).collect();
    settle().await;
    assert_eq!(
        current_match(&app, &a).await,
        json!(match_id),
        "fifty waiting sockets hold no lock and no transaction"
    );
    for (socket, task) in waiting {
        done(task).await;
        assert_refused(&socket, WS_CLOSE.not_found, NO_SUCH_MATCH);
    }
    let limit = Duration::from_secs(u64::try_from(MATCH_START_WAIT_SECONDS).expect("a wait"));
    assert!(before.elapsed() >= limit && before.elapsed() < limit * 2, "{:?}", before.elapsed());

    let (late, task) = open(&app, &match_id, &a);
    settle().await;
    held.go.notify_one();
    assert_eq!(made(sweep).await, 1);
    done(task).await;
    assert!(!late.of_type("view").is_empty(), "{:?}", late.close_reason());
}

#[tokio::test(start_paused = true)]
async fn r9575000_a_socket_that_leaves_while_it_waits_stops_waiting_and_takes_no_seat() {
    let Pair { app, a, held, sweep, match_id, .. } = pairing_held_after(FLAG, BOTH).await;
    let before = tokio::time::Instant::now();
    let (gone, task) = open(&app, &match_id, &a);
    settle().await;
    FakeSocket::drop(&gone);
    done(task).await;
    let recheck = Duration::from_millis(u64::try_from(MATCH_START_RECHECK_MS).expect("a recheck"));
    assert!(before.elapsed() <= recheck, "it waited on for {:?}", before.elapsed());

    held.go.notify_one();
    assert_eq!(made(sweep).await, 1);
    let presence = app.matches.presence_of(&match_id).expect("the match stands");
    assert!(!presence.p1 && !presence.p2);
}

/// A server that stopped between the flags and the match's row left nobody starting it.
#[tokio::test(start_paused = true)]
async fn r9575000_a_match_no_start_is_making_is_refused_without_a_wait() {
    let app = test_app().await;
    let who = account(&app, 1, "One").await;
    let lost = "00000000-0000-4000-8000-000000009576";
    for profile in fake_lock(&app).await.tables.profiles.iter_mut().filter(|profile| profile.id == who.id) {
        profile.in_match_id = Some(lost.to_string());
    }
    jackioh_server::seats::hydrate(&app).await.expect("the ledger fills");
    assert_eq!(app.seats.of(&who.id), Some(Seat::Match(lost.to_string())));

    let before = tokio::time::Instant::now();
    let (socket, task) = open(&app, lost, &who);
    done(task).await;
    assert_refused(&socket, WS_CLOSE.not_found, NO_SUCH_MATCH);
    assert_eq!(before.elapsed(), Duration::ZERO);
}

/// The profile was read before the flags landed, and the start ended before the seat check: the ledger, which
/// gave the seat, still answers.
#[tokio::test(start_paused = true)]
async fn r9575000_a_profile_read_older_than_the_flags_does_not_refuse_the_seat() {
    let Pair { app, a, held, sweep, match_id, .. } = pairing_held_after(FLAG, BOTH).await;
    held.go.notify_one();
    assert_eq!(made(sweep).await, 1);
    for profile in &mut fake_lock(&app).await.tables.profiles {
        profile.in_match_id = None;
    }
    let (socket, task) = open(&app, &match_id, &a);
    done(task).await;
    assert!(!socket.of_type("view").is_empty(), "{:?}", socket.close_reason());
}

#[tokio::test(start_paused = true)]
async fn r9575000_a_room_joins_host_waits_for_its_match_as_well() {
    let app = test_app().await;
    let (host, guest) = (account(&app, 1, "One").await, account(&app, 2, "Two").await);
    let random = json!({ "mode": "random" });
    let (status, _, room) = call(&app, "POST", "/api/rooms", Some(&host.token), random.clone()).await;
    assert_eq!(status, 200, "{room}");
    let held = hold_after(&app, FLAG, BOTH).await;
    let (joining, token) = (Arc::clone(&app), guest.token.clone());
    let path = format!("/api/rooms/{}/join", room["code"].as_str().expect("a code"));
    let join = tokio::spawn(async move { call(&joining, "POST", &path, Some(&token), random).await });
    tokio::time::timeout(STUCK, held.reached.notified()).await.expect("the join is held");

    let match_id = current_match(&app, &host).await;
    let credential = MatchCredential::Bearer(Some(host.token.clone()));
    assert_waits_for_the_start(&app, &held, match_id.as_str().expect("the host's match"), credential).await;
    let (status, _, joined) = join.await.expect("the join ends");
    assert_eq!((status, &joined["matchId"]), (200, &match_id), "{joined}");
}
