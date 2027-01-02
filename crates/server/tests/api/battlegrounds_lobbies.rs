//! Battlegrounds custom lobbies over HTTP (SPEC §18.12; R9258000, R9258003, R9258005): their seats, bots, pace,
//! Ready, invites and Start. Whole games of them are `actor/battlegrounds.rs`'s.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

use jackioh_server::actor::ws_server::SOCIAL_PATH;
use jackioh_server::app::{App, now_ms};
use jackioh_server::battlegrounds::lobby_store::BgLobby;
use jackioh_server::battlegrounds::store::{BgGameRow, BgSave};
use jackioh_server::battlegrounds::sweep;
use jackioh_server::config::{
    BG_LIVE_GAMES_MAX, BG_LOBBY_TTL_MS, CHALLENGES_PER_HOUR, LOBBY_READ_ATTEMPTS, PRESENCE_TTL_MS,
};
use jackioh_server::db::fake::{CallOutcome, FakeTables};
use jackioh_server::seats::Seat;

use crate::actor::duos::{PROMPTLY, serve};
use crate::support::common::{
    api, api_expect, app_with_accounts, battlegrounds_game, battlegrounds_place, block, code_is, millis,
    record_store_calls, start_live_match,
};
use crate::support::deps::{empty_test_app, record_logs};
use crate::support::store::{Account, account, advance, befriend, fake, fake_lock, hold_after, q, uuid};

const LOBBIES: &str = "/api/battlegrounds/lobbies";

/// What a member's read of their lobby begins: the caller's lookup, then one for seats and names together
/// (3 when the names took their own).
const LOBBY_READ_TRANSACTIONS: usize = 2;

/// What each membership question's request begins, the caller's lookup first. A create: one membership read and
/// the create.
const CREATE_TRANSACTIONS: usize = 3;
/// A join: the target's read, one membership read and the write.
const JOIN_TRANSACTIONS: usize = 4;
/// The caller's own lobby: one membership read.
const MY_LOBBY_TRANSACTIONS: usize = 2;

pub(crate) async fn make(app: &Arc<App>, host: &Account, body: Value) -> String {
    let made = api_expect(201, app, "POST", LOBBIES, &host.token, body).await;
    let code = made["code"].as_str().expect("a lobby code").to_string();
    assert_eq!(made["link"], json!(format!("/battlegrounds/lobby/{code}")));
    code
}

pub(crate) async fn act(app: &Arc<App>, who: &Account, code: &str, verb: &str, body: Value) -> (u16, Value) {
    api(app, "POST", &format!("{LOBBIES}/{code}/{verb}"), &who.token, body).await
}

pub(crate) async fn ok_act(app: &Arc<App>, who: &Account, code: &str, verb: &str, body: Value) -> Value {
    let (status, answer) = act(app, who, code, verb, body).await;
    assert!(status == 200 || status == 204, "{verb}: {status} {answer}");
    answer
}

async fn read(app: &Arc<App>, who: &Account, code: &str) -> (u16, Value) {
    api(app, "GET", &format!("{LOBBIES}/{code}"), &who.token, Value::Null).await
}

pub(crate) async fn view(app: &Arc<App>, who: &Account, code: &str) -> Value {
    let (status, body) = read(app, who, code).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// A lobby of `seats` with `people` in its first ones, the first its host, and bots in the rest.
pub(crate) async fn filled(app: &Arc<App>, people: &[Account], seats: usize, pace: &str) -> String {
    let code = make(app, &people[0], json!({ "seats": seats, "pace": pace })).await;
    for who in &people[1..] {
        ok_act(app, who, &code, "join", Value::Null).await;
    }
    for seat in people.len()..seats {
        let bot = json!({ "seat": seat, "strength": seat % 5 + 1 });
        ok_act(app, &people[0], &code, "bot", bot).await;
    }
    code
}

pub(crate) async fn all_ready(app: &Arc<App>, people: &[Account], code: &str) {
    for who in people {
        ok_act(app, who, code, "ready", json!({ "ready": true })).await;
    }
}

pub(crate) async fn started(app: &Arc<App>, people: &[Account], code: &str) -> String {
    all_ready(app, people, code).await;
    let body = ok_act(app, &people[0], code, "start", Value::Null).await;
    body["gameId"].as_str().expect("a game id").to_string()
}

/// `(status, details.reason)`.
fn refusal((status, body): (u16, Value)) -> (u16, String) {
    (status, body["error"]["details"]["reason"].as_str().unwrap_or_default().to_string())
}

fn because(reason: &str) -> (u16, String) {
    (409, reason.to_string())
}

/// The friend's beat, so an invite reads them as online (B47): the friend makes no request of their own.
async fn heartbeat(app: &Arc<App>, who: &Account) {
    api_expect(204, app, "POST", "/api/presence", &who.token, Value::Null).await;
}

/// Who sits where: a name, a bot's strength or nothing.
fn seats(view: &Value) -> Vec<Value> {
    let seats = view["seats"].as_array().expect("the seats");
    seats
        .iter()
        .map(|seat| if seat["bot"].is_null() { seat["username"].clone() } else { seat["bot"].clone() })
        .collect()
}

fn readies(view: &Value) -> Vec<bool> {
    view["seats"].as_array().expect("the seats").iter().map(|seat| seat["ready"] == true).collect()
}

async fn lobby(app: &App, code: &str) -> BgLobby {
    q!(app, bg_lobbies_get(code)).expect("the lobby")
}

/// The code `GET /api/battlegrounds/lobbies` names for `who`, or null.
async fn my_lobby(app: &Arc<App>, who: &Account) -> Value {
    api_expect(200, app, "GET", LOBBIES, &who.token, Value::Null).await["lobby"].clone()
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_full_or_started_lobby_refuses_a_join_with_its_reason() {
    let (app, [host, guest, late]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let code = make(&app, &host, json!({ "seats": 2 })).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    assert_eq!(refusal(act(&app, &late, &code, "join", Value::Null).await), because("full"));
    let id = started(&app, &[host.clone(), guest.clone()], &code).await;
    assert_eq!(refusal(act(&app, &late, &code, "join", Value::Null).await), because("started"));

    let (theirs, passing) = (view(&app, &guest, &code).await, view(&app, &late, &code).await);
    assert_eq!(
        (&theirs["started"], &theirs["gameId"], &theirs["you"]),
        (&json!(true), &json!(id), &json!(1))
    );
    assert_eq!(
        (&passing["started"], &passing["gameId"], &passing["you"]),
        (&json!(true), &Value::Null, &Value::Null)
    );
    for (who, verb, body) in [
        (&host, "settings", json!({ "seats": 4 })),
        (&host, "bot", json!({ "seat": 1, "strength": 1 })),
        (&host, "move", json!({ "profileId": guest.id, "seat": 0 })),
        (&host, "remove", json!({ "profileId": guest.id })),
        (&host, "start", Value::Null),
        (&guest, "ready", json!({ "ready": false })),
    ] {
        assert_eq!(refusal(act(&app, who, &code, verb, body).await), because("started"), "{verb}");
    }
    ok_act(&app, &host, &code, "leave", Value::Null).await;
    assert_eq!(view(&app, &guest, &code).await["host"], 1);
}

#[tokio::test(start_paused = true)]
async fn r9258000_the_host_leaving_hands_the_role_on_and_the_last_person_closes_it() {
    let (app, [host, second, third]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let code = make(&app, &host, json!({ "seats": 4 })).await;
    ok_act(&app, &second, &code, "join", Value::Null).await;
    ok_act(&app, &third, &code, "join", Value::Null).await;
    ok_act(&app, &host, &code, "bot", json!({ "seat": 3, "strength": 5 })).await;
    ok_act(&app, &host, &code, "move", json!({ "profileId": third.id, "seat": 0 })).await;
    let shown = view(&app, &host, &code).await;
    assert_eq!(seats(&shown), [json!(third.name), json!(second.name), json!(host.name), json!(5)]);
    assert_eq!((&shown["host"], &shown["you"]), (&json!(2), &json!(2)));

    ok_act(&app, &host, &code, "leave", Value::Null).await;
    assert_eq!(view(&app, &third, &code).await["host"], 1, "the second to join");
    ok_act(&app, &second, &code, "remove", json!({ "profileId": third.id })).await;
    ok_act(&app, &third, &code, "join", Value::Null).await;
    ok_act(&app, &second, &code, "leave", Value::Null).await;
    assert_eq!(view(&app, &third, &code).await["host"], 0);
    ok_act(&app, &third, &code, "leave", Value::Null).await;
    assert_eq!(read(&app, &third, &code).await.0, 404);
    assert!(fake_lock(&app).await.tables.battlegrounds.lobbies.is_empty(), "a bot keeps none open");
}

#[tokio::test(start_paused = true)]
async fn r9258000_seats_below_its_people_are_refused_and_bots_make_room() {
    let (app, [host, second, third]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let people = [host.clone(), second.clone(), third.clone()];
    let code = filled(&app, &people, 8, "normal").await;
    ok_act(&app, &host, &code, "move", json!({ "profileId": third.id, "seat": 7 })).await;
    all_ready(&app, &people, &code).await;
    let set = async |body: Value| act(&app, &host, &code, "settings", body).await;
    assert_eq!(refusal(set(json!({ "seats": 2 })).await), because("too_few_seats"));
    assert_eq!(readies(&view(&app, &host, &code).await).iter().filter(|ready| **ready).count(), 3);

    // Seat 2 is a bot's since the move: the person past the end takes it.
    assert_eq!(set(json!({ "seats": 3 })).await.0, 204);
    let shown = view(&app, &host, &code).await;
    assert_eq!(seats(&shown), [json!(host.name), json!(second.name), json!(third.name)]);
    assert_eq!(readies(&shown), [false; 3], "other seats, another agreement");
    assert_eq!(set(json!({ "seats": 5 })).await.0, 204);
    ok_act(&app, &host, &code, "move", json!({ "profileId": third.id, "seat": 4 })).await;
    ok_act(&app, &host, &code, "bot", json!({ "seat": 2, "strength": 2 })).await;
    assert_eq!(set(json!({ "seats": 4 })).await.0, 204);
    let shown = view(&app, &host, &code).await;
    assert_eq!(seats(&shown), [json!(host.name), json!(second.name), json!(2), json!(third.name)]);

    let rev = lobby(&app, &code).await.rev;
    all_ready(&app, &people, &code).await;
    assert_eq!(set(json!({ "seats": 4, "pace": "normal" })).await.0, 204);
    assert_eq!(lobby(&app, &code).await.rev, rev + 3, "nothing changed, so nothing is written");
    assert_eq!(set(json!({ "pace": "fast" })).await.0, 204);
    let shown = view(&app, &host, &code).await;
    assert_eq!((&shown["pace"], readies(&shown)), (&json!("fast"), vec![false; 4]));
    for body in
        [json!({ "seats": 1 }), json!({ "seats": 9 }), json!({ "seats": "4" }), json!({ "pace": "blitz" })]
    {
        assert_eq!(set(body.clone()).await.0, 400, "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn r9258000_people_coming_going_and_moving_leave_the_others_ready() {
    let (app, [host, guest, third]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let code = make(&app, &host, json!({ "seats": 3 })).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    all_ready(&app, &[host.clone(), guest.clone()], &code).await;
    let shown = async || readies(&view(&app, &host, &code).await);
    ok_act(&app, &third, &code, "join", Value::Null).await;
    assert_eq!(shown().await, [true, true, false], "a join");
    ok_act(&app, &host, &code, "move", json!({ "profileId": guest.id, "seat": 2 })).await;
    assert_eq!(shown().await, [true, false, true], "a move takes its Ready along");
    ok_act(&app, &third, &code, "leave", Value::Null).await;
    assert_eq!(shown().await, [true, false, true], "a leave");
    ok_act(&app, &host, &code, "remove", json!({ "profileId": guest.id })).await;
    assert_eq!(shown().await, [true, false, false], "a removal");
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_bot_takes_and_leaves_an_empty_seat() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let code = make(&app, &host, json!({ "seats": 3 })).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    all_ready(&app, &[host.clone(), guest.clone()], &code).await;
    let set = async |body: Value| act(&app, &host, &code, "bot", body).await;
    assert_eq!(set(json!({ "seat": 2, "strength": 1 })).await.0, 204);
    let shown = view(&app, &host, &code).await;
    assert_eq!((seats(&shown)[2].clone(), readies(&shown)), (json!(1), vec![false; 3]));
    assert_eq!(set(json!({ "seat": 2, "strength": 5 })).await.0, 204);
    assert_eq!(seats(&view(&app, &host, &code).await)[2], 5);
    assert_eq!(refusal(set(json!({ "seat": 1, "strength": 1 })).await), because("taken"));
    assert_eq!(refusal(set(json!({ "seat": 1, "strength": null })).await), because("taken"));
    for body in [
        json!({ "seat": 2, "strength": 0 }),
        json!({ "seat": 2, "strength": 6 }),
        json!({ "seat": 3, "strength": 1 }),
        json!({ "strength": 1 }),
    ] {
        assert_eq!(set(body.clone()).await.0, 400, "{body}");
    }
    for strength in [0, 6] {
        let (status, body) = set(json!({ "seat": 2, "strength": strength })).await;
        assert_eq!(status, 400);
        assert_eq!(body["error"]["message"], r#""strength" must be 1 to 5"#);
    }
    assert_eq!(set(json!({ "seat": 2, "strength": null })).await.0, 204);
    assert_eq!(seats(&view(&app, &host, &code).await)[2], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_blocked_person_cannot_be_invited_or_join() {
    let (app, [host, member, friend]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let code = make(&app, &host, json!({})).await;
    ok_act(&app, &member, &code, "join", Value::Null).await;
    let invite = async || act(&app, &host, &code, "invite", json!({ "profileId": friend.id })).await;
    assert_eq!(invite().await.0, 404, "a stranger");
    befriend(&app, &host, &friend).await;
    heartbeat(&app, &friend).await;
    assert_eq!(invite().await.0, 204);
    block(&app, &friend, &member).await;
    assert_eq!(invite().await.0, 404);
    let unknown = act(&app, &friend, "ZZZZZZ", "join", Value::Null).await;
    assert_eq!(unknown.0, 404);
    assert_eq!(act(&app, &friend, &code, "join", Value::Null).await, unknown);
    assert_eq!(read(&app, &friend, &code).await, unknown);

    api_expect(204, &app, "DELETE", &format!("/api/blocks/{}", member.id), &friend.token, Value::Null).await;
    ok_act(&app, &friend, &code, "join", Value::Null).await;
    assert_eq!(refusal(invite().await), because("already_in"));
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_later_block_drops_the_later_member() {
    let (app, [host, second, third]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let people = [host.clone(), second.clone(), third.clone()];
    let code = make(&app, &host, json!({ "seats": 3 })).await;
    ok_act(&app, &second, &code, "join", Value::Null).await;
    ok_act(&app, &third, &code, "join", Value::Null).await;
    let id = started(&app, &people, &code).await;
    block(&app, &third, &second).await;
    assert_eq!(view(&app, &third, &code).await["gameId"], json!(id));
    let row = q!(app, battlegrounds_get(&id)).expect("the game");
    let end = BgSave {
        id,
        held: row.version,
        content_version: row.content_version,
        state: None,
        at: now_ms(),
        voided: true,
        seats: row.seats,
    };
    assert!(q!(app, battlegrounds_save(&end)));

    assert_eq!(read(&app, &third, &code).await.0, 404);
    let shown = view(&app, &host, &code).await;
    assert_eq!(seats(&shown), [json!(host.name), json!(second.name), Value::Null]);
}

#[tokio::test(start_paused = true)]
async fn r9258000_my_lobby_drops_the_later_member_a_block_separates() {
    let (app, [host, guest, stranger]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let code = make(&app, &host, json!({})).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    block(&app, &guest, &host).await;
    // The first read since the block, so nothing else has dropped them.
    assert_eq!(my_lobby(&app, &guest).await, Value::Null);
    assert_eq!(lobby(&app, &code).await.seat_of(&guest.id), None);
    assert_eq!(my_lobby(&app, &host).await, json!(code));
    assert_eq!(my_lobby(&app, &stranger).await, Value::Null);

    // The host's read drops the later member too, and still names the lobby.
    let unblock = format!("/api/blocks/{}", host.id);
    api_expect(204, &app, "DELETE", &unblock, &guest.token, Value::Null).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    block(&app, &guest, &host).await;
    assert_eq!(my_lobby(&app, &host).await, json!(code));
    assert_eq!(lobby(&app, &code).await.seat_of(&guest.id), None);
    assert_eq!(my_lobby(&app, &guest).await, Value::Null);
}

#[tokio::test(start_paused = true)]
async fn r9258000_create_drops_a_blocked_stale_membership() {
    let (app, [first_host, first_guest, second_host, second_guest]) =
        app_with_accounts(["Ana", "Bo", "Cy", "De"]).await;
    // The guest joins later either way, so either block direction drops the guest.
    for (host, guest, guest_blocks) in
        [(&first_host, &first_guest, true), (&second_host, &second_guest, false)]
    {
        let old = make(&app, host, json!({})).await;
        ok_act(&app, guest, &old, "join", Value::Null).await;
        if guest_blocks {
            block(&app, guest, host).await;
        } else {
            block(&app, host, guest).await;
        }
        // No read of the old lobby in between: creating drops the stale membership at once.
        let (status, made) = api(&app, "POST", LOBBIES, &guest.token, json!({})).await;
        assert_eq!(status, 201, "{made}");
        let fresh = made["code"].as_str().expect("a code").to_string();
        assert_eq!(lobby(&app, &old).await.seat_of(&guest.id), None, "the block drops the guest");
        assert_eq!(my_lobby(&app, guest).await, json!(fresh));
        assert_eq!(
            refusal(api(&app, "POST", LOBBIES, &host.token, json!({})).await),
            because("in_lobby"),
            "the host they left behind is still in a live open lobby"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn r9258000_my_lobby_keeps_both_while_their_game_runs() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let people = [host.clone(), guest.clone()];
    let code = filled(&app, &people, 2, "normal").await;
    started(&app, &people, &code).await;
    block(&app, &guest, &host).await;
    let rev = lobby(&app, &code).await.rev;
    assert_eq!(my_lobby(&app, &guest).await, json!(code));
    assert_eq!(my_lobby(&app, &host).await, json!(code));
    assert_eq!(lobby(&app, &code).await.rev, rev);
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_blocked_member_creates_at_once() {
    // Either direction of the block: the later joiner creates at once, and the healed
    // lobby no longer seats them.
    for host_blocks in [false, true] {
        let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
        let old = make(&app, &host, json!({})).await;
        ok_act(&app, &guest, &old, "join", Value::Null).await;
        if host_blocks {
            block(&app, &host, &guest).await;
        } else {
            block(&app, &guest, &host).await;
        }
        let (status, made) = api(&app, "POST", LOBBIES, &guest.token, json!({})).await;
        assert_eq!(status, 201, "{made}");
        let code = made["code"].as_str().expect("a code").to_string();
        assert_ne!(code, old);
        let healed = lobby(&app, &old).await;
        assert_eq!(healed.seat_of(&guest.id), None, "the healed lobby");
        assert!(healed.seat_of(&host.id).is_some(), "the host stays");
        assert_eq!(my_lobby(&app, &guest).await, json!(code));
    }
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_blocked_member_joins_at_once() {
    // The shared door: the later joiner joins a third party's open lobby at once too.
    for host_blocks in [false, true] {
        let (app, [host, guest, third]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
        let old = make(&app, &host, json!({})).await;
        ok_act(&app, &guest, &old, "join", Value::Null).await;
        let fresh = make(&app, &third, json!({})).await;
        if host_blocks {
            block(&app, &host, &guest).await;
        } else {
            block(&app, &guest, &host).await;
        }
        ok_act(&app, &guest, &fresh, "join", Value::Null).await;
        assert_eq!(lobby(&app, &old).await.seat_of(&guest.id), None, "the healed lobby");
        assert_eq!(my_lobby(&app, &guest).await, json!(fresh));
    }
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_block_during_the_game_keeps_both_in_the_lobby() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let people = [host.clone(), guest.clone()];
    let code = filled(&app, &people, 2, "normal").await;
    started(&app, &people, &code).await;
    block(&app, &guest, &host).await;
    let rev = lobby(&app, &code).await.rev;
    // The game's own refusal comes first (create checks it before the lobby door), and the
    // block drops nobody while it runs.
    for who in [&host, &guest] {
        let (status, body) = api(&app, "POST", LOBBIES, &who.token, json!({})).await;
        assert_eq!(status, 409, "{body}");
        assert_eq!(body["error"]["message"], json!("Finish your Battlegrounds game first."), "{body}");
    }
    assert_eq!(my_lobby(&app, &host).await, json!(code));
    assert_eq!(my_lobby(&app, &guest).await, json!(code));
    let kept = lobby(&app, &code).await;
    assert_eq!(kept.rev, rev, "no seat freed");
    assert!(kept.seat_of(&host.id).is_some() && kept.seat_of(&guest.id).is_some());
}

/// A lobby of `host` and `guest`, who a block now separates: `guest`, the later to join, is due to be dropped.
async fn blocked_pair(app: &Arc<App>, host: &Account, guest: &Account) -> String {
    let code = make(app, host, json!({})).await;
    ok_act(app, guest, &code, "join", Value::Null).await;
    block(app, guest, host).await;
    code
}

async fn create_as(app: &Arc<App>, who: &Account) -> (u16, Value) {
    api(app, "POST", LOBBIES, &who.token, json!({})).await
}

/// Runs `first` to its first transaction after the `times`th `method` call, then `second`, then the rest of
/// `first`.
async fn overtaken<F: Future, S: Future>(
    app: &App,
    method: &'static str,
    times: usize,
    first: F,
    second: S,
) -> (F::Output, S::Output) {
    let held = hold_after(app, method, times).await;
    tokio::pin!(first);
    tokio::select! {
        _ = &mut first => panic!("the first request was never held"),
        () = held.reached.notified() => {}
    }
    let second = second.await;
    held.go.notify_one();
    let first = first.await;
    let mut data = fake_lock(app).await;
    (data.on_call, data.held_begin) = (None, None);
    (first, second)
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_create_or_join_that_loses_the_drop_to_another_read_goes_through() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let old = blocked_pair(&app, &host, &guest).await;
    let create = create_as(&app, &guest);
    let ((status, made), _) =
        overtaken(&app, "blocks.between_many", 1, create, view(&app, &host, &old)).await;
    assert_eq!(status, 201, "{made}");
    assert_eq!(lobby(&app, &old).await.seat_of(&guest.id), None);
    assert_eq!(my_lobby(&app, &guest).await, made["code"]);

    let (app, [host, guest, third]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let old = blocked_pair(&app, &host, &guest).await;
    let fresh = make(&app, &third, json!({})).await;
    // The join reads its target's blocks first: the second read is its membership's.
    let join = act(&app, &guest, &fresh, "join", Value::Null);
    let ((status, body), _) = overtaken(&app, "blocks.between_many", 2, join, view(&app, &host, &old)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(lobby(&app, &old).await.seat_of(&guest.id), None);
    assert_eq!(my_lobby(&app, &guest).await, json!(fresh));
}

/// The rival of a drop write that keeps `guest` seated: another revision, at every membership read up to
/// `times` of them.
async fn keep_writing(app: &App, times: usize) -> Arc<AtomicUsize> {
    let fires = Arc::new(AtomicUsize::new(0));
    let fired = Arc::clone(&fires);
    fake_lock(app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
        if method == "blocks.between_many" && fired.fetch_add(1, Ordering::SeqCst) < times {
            tables.battlegrounds.lobbies[0].rev += 1;
        }
        CallOutcome::Proceed
    }));
    fires
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_drop_lost_to_a_write_that_kept_the_guest_still_frees_them() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let old = blocked_pair(&app, &host, &guest).await;
    let fires = keep_writing(&app, 1).await;
    let (status, made) = create_as(&app, &guest).await;
    fake_lock(&app).await.before_call = None;
    assert_eq!(status, 201, "{made}");
    assert_eq!(fires.load(Ordering::SeqCst), 2, "a second pass read the blocks again");
    assert_eq!(lobby(&app, &old).await.seat_of(&guest.id), None);
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_membership_drop_lost_on_every_pass_answers_changed() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let old = blocked_pair(&app, &host, &guest).await;
    keep_writing(&app, usize::MAX).await;
    fake_lock(&app).await.take_counts();
    let answer = create_as(&app, &guest).await;
    let (calls, _) = fake_lock(&app).await.take_counts();
    fake_lock(&app).await.before_call = None;
    assert_eq!(refusal(answer), because("changed"));
    assert_eq!(calls.get("bgLobbies.write"), Some(&LOBBY_READ_ATTEMPTS), "{calls:?}");
    assert!(lobby(&app, &old).await.seat_of(&guest.id).is_some(), "no drop landed");
}

#[tokio::test(start_paused = true)]
async fn r9258000_two_racing_creates_leave_the_player_in_one_lobby() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    blocked_pair(&app, &host, &guest).await;
    let first = create_as(&app, &guest);
    let (first, (status, made)) =
        overtaken(&app, "blocks.between_many", 1, first, create_as(&app, &guest)).await;
    assert_eq!(status, 201, "{made}");
    assert_eq!(refusal(first), because("in_lobby"), "they are in the lobby the other one made");
    let code = made["code"].as_str().expect("a code");
    assert_eq!(my_lobby(&app, &guest).await, json!(code));

    ok_act(&app, &guest, code, "leave", Value::Null).await;
    assert_eq!(create_as(&app, &guest).await.0, 201);
}

#[tokio::test(start_paused = true)]
async fn a_lobby_membership_check_takes_one_store_transaction() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let counted = async || fake_lock(&app).await.take_counts();
    // A first request also records presence, in its own transaction: get everyone's out of the way.
    let warm = async |who: &Account| api_expect(200, &app, "GET", LOBBIES, &who.token, Value::Null).await;
    warm(&host).await;
    warm(&guest).await;

    counted().await;
    let code = make(&app, &host, json!({})).await;
    let (calls, begins) = counted().await;
    assert_eq!(begins, CREATE_TRANSACTIONS, "{calls:?}");
    assert_eq!(calls.get("bgLobbies.of"), Some(&1), "{calls:?}");
    assert_eq!(calls.get("bgLobbies.get"), None, "{calls:?}");

    ok_act(&app, &guest, &code, "join", Value::Null).await;
    let (calls, begins) = counted().await;
    assert_eq!(begins, JOIN_TRANSACTIONS, "{calls:?}");
    assert_eq!(calls.get("bgLobbies.of"), Some(&1), "{calls:?}");
    assert_eq!(calls.get("bgLobbies.get"), Some(&1), "{calls:?}");
    assert_eq!(calls.get("blocks.between_many"), Some(&1), "the target's: {calls:?}");

    assert_eq!(my_lobby(&app, &guest).await, json!(code));
    let (calls, begins) = counted().await;
    assert_eq!(begins, MY_LOBBY_TRANSACTIONS, "{calls:?}");
    assert_eq!(calls.get("bgLobbies.of"), Some(&1), "{calls:?}");
    assert_eq!(calls.get("bgLobbies.get"), None, "{calls:?}");
    assert_eq!(calls.get("blocks.between_many"), Some(&1), "{calls:?}");

    // Their own ran out: the same transactions delete it and make the next.
    advance(BG_LOBBY_TTL_MS).await;
    warm(&host).await;
    counted().await;
    make(&app, &host, json!({})).await;
    let (calls, begins) = counted().await;
    assert_eq!(begins, CREATE_TRANSACTIONS, "{calls:?}");
    assert_eq!(calls.get("bgLobbies.of"), Some(&1), "{calls:?}");
    assert_eq!(calls.get("bgLobbies.delete"), Some(&1), "{calls:?}");
}

#[tokio::test(start_paused = true)]
async fn r9258000_my_lobby_is_null_for_one_removed_between_its_reads() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let code = make(&app, &host, json!({})).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    let fires = Arc::new(AtomicUsize::new(0));
    let (fired, gone) = (Arc::clone(&fires), guest.id.clone());
    // The block makes the membership read drop them, and the removal beats that write.
    block(&app, &guest, &host).await;
    fake_lock(&app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
        if method == "blocks.between_many" && fired.fetch_add(1, Ordering::SeqCst) == 0 {
            let lobby = &mut tables.battlegrounds.lobbies[0];
            lobby.free(&gone);
            lobby.rev += 1;
        }
        CallOutcome::Proceed
    }));
    let seen = my_lobby(&app, &guest).await;
    fake_lock(&app).await.before_call = None;
    assert_eq!(fires.load(Ordering::SeqCst), 1, "the removal ran");
    assert_eq!(seen, Value::Null);
}

#[tokio::test(start_paused = true)]
async fn a_lobby_read_takes_one_store_transaction() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let code = filled(&app, &[host.clone(), guest.clone()], 3, "normal").await;
    view(&app, &guest, &code).await;
    fake_lock(&app).await.take_counts();
    let shown = view(&app, &guest, &code).await;
    let (calls, begins) = fake_lock(&app).await.take_counts();
    assert_eq!(seats(&shown), [json!(host.name), json!(guest.name), json!(3)]);
    assert_eq!(begins, LOBBY_READ_TRANSACTIONS, "{calls:?}");
    assert_eq!(calls.get("bgLobbies.get"), Some(&1), "{calls:?}");
    assert_eq!(calls.get("profiles.getMany"), None, "{calls:?}");
}

#[tokio::test(start_paused = true)]
async fn a_lobby_read_names_its_seats_as_of_one_instant() {
    let (app, [host, guest, newcomer]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let code = make(&app, &host, json!({ "seats": 3 })).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    let held = hold_after(&app, "bgLobbies.get", 1).await;
    let reading = view(&app, &host, &code);
    tokio::pin!(reading);
    // A read that begins nothing after its lobby is answered with `reached` never firing.
    let shown = tokio::select! {
        shown = &mut reading => shown,
        () = held.reached.notified() => {
            assert!(q!(app, profiles_remove(&guest.id)));
            ok_act(&app, &newcomer, &code, "join", Value::Null).await;
            held.go.notify_one();
            reading.await
        }
    };
    {
        let mut data = fake_lock(&app).await;
        (data.on_call, data.held_begin) = (None, None);
    }
    let named: Vec<(Value, Value)> = shown["seats"]
        .as_array()
        .expect("the seats")
        .iter()
        .map(|seat| (seat["profileId"].clone(), seat["username"].clone()))
        .collect();
    let roster = |second: &Account| {
        vec![
            (json!(host.id), json!(host.name)),
            (json!(second.id), json!(second.name)),
            (Value::Null, Value::Null),
        ]
    };
    assert!(named == roster(&guest) || named == roster(&newcomer), "one instant's roster: {named:?}");
}

#[tokio::test(start_paused = true)]
async fn r9258000_one_lobby_a_person_and_an_expired_one_frees_them() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let mine = async |who: &Account| api_expect(200, &app, "GET", LOBBIES, &who.token, Value::Null).await;
    assert_eq!(mine(&host).await["lobby"], Value::Null);
    let first = make(&app, &host, json!({})).await;
    assert_eq!(mine(&host).await["lobby"], json!(first));
    assert_eq!(refusal(api(&app, "POST", LOBBIES, &host.token, json!({})).await), because("in_lobby"));
    let second = make(&app, &guest, json!({})).await;
    assert_eq!(refusal(act(&app, &host, &second, "join", Value::Null).await), because("in_lobby"));

    advance(BG_LOBBY_TTL_MS - 1_000).await;
    ok_act(&app, &guest, &second, "ready", json!({ "ready": true })).await;
    advance(1_000).await;
    assert_eq!(mine(&host).await["lobby"], Value::Null);
    assert_eq!(read(&app, &host, &first).await.0, 404);
    assert_eq!(act(&app, &host, &first, "leave", Value::Null).await.0, 404);
    ok_act(&app, &host, &second, "join", Value::Null).await;

    // One whose game runs has no time out, and the sweep takes one that has nobody.
    let id = started(&app, &[guest.clone(), host.clone()], &{
        ok_act(&app, &guest, &second, "settings", json!({ "seats": 2 })).await;
        second.clone()
    })
    .await;
    fake_lock(&app).await.tables.battlegrounds.lobbies[0].expires_at = 0;
    sweep(&app).await.expect("a sweep");
    assert_eq!(view(&app, &host, &second).await["gameId"], json!(id));
    fake_lock(&app).await.tables.battlegrounds.lobbies[0].game_id = None;
    sweep(&app).await.expect("a sweep");
    assert!(fake_lock(&app).await.tables.battlegrounds.lobbies.is_empty());
}

#[tokio::test]
async fn r149_a_battlegrounds_lobby_skips_a_taken_code() {
    use jackioh_server::battlegrounds::lobby::script_lobby_codes;

    let (app, [host, guest, _]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let first = make(&app, &host, json!({ "seats": 2 })).await;

    // The script offers the first lobby's code and then a free one: the second host gets the free one.
    let _codes = script_lobby_codes(&[first.as_str(), "BBB234"]);
    let second = make(&app, &guest, json!({ "seats": 2 })).await;
    assert_eq!(second, "BBB234");

    // The first lobby keeps its host.
    assert_eq!(seats(&view(&app, &host, &first).await)[0], json!(host.name));
    assert_eq!(view(&app, &guest, &second).await["seats"][0]["username"], json!(guest.name));
}

#[tokio::test]
async fn r149_a_battlegrounds_lobby_with_no_free_code_is_unavailable() {
    use jackioh_server::battlegrounds::lobby::script_lobby_codes;

    let (app, [host, guest, _]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let first = make(&app, &host, json!({ "seats": 2 })).await;
    let before = fake(&app).lock().await.tables.battlegrounds.lobbies.len();

    // Every mint draws the held lobby's code, so the bounded mint runs out.
    let logs = record_logs();
    let _codes = script_lobby_codes(&[first.as_str()]);
    let (status, body) = api(&app, "POST", LOBBIES, &guest.token, json!({ "seats": 2 })).await;

    assert_eq!(status, 503, "{body}");
    assert_eq!(body["error"]["code"], "unavailable", "{body}");
    assert!(
        body["error"]["message"].as_str().unwrap_or_default().contains("we couldn't make a lobby code"),
        "{body}"
    );
    // Loud: an exhausted code space is an operator's problem, not a retry loop.
    let alerts = logs.named("battlegrounds.lobby.code.exhausted");
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0].level, "alert");
    assert_eq!(fake(&app).lock().await.tables.battlegrounds.lobbies.len(), before, "no new lobby is stored");
    // The refused host is in no lobby afterwards.
    let mine = api_expect(200, &app, "GET", LOBBIES, &guest.token, Value::Null).await;
    assert_eq!(mine["lobby"], Value::Null);
    assert_eq!(seats(&view(&app, &host, &first).await)[0], json!(host.name));
}

#[tokio::test(start_paused = true)]
async fn r9258000_a_create_or_join_reaps_nothing_and_leaves_strangers_expired_lobbies_for_the_sweep() {
    let (app, [host, guest, third, fourth]) = app_with_accounts(["Ana", "Bo", "Cy", "De"]).await;
    let first = make(&app, &third, json!({})).await;
    let second = make(&app, &fourth, json!({})).await;
    advance(BG_LOBBY_TTL_MS).await;
    let calls = record_store_calls(&app).await;
    let reaps = || {
        calls
            .lock()
            .expect("the call log")
            .iter()
            .filter(|method| method.as_str() == "bgLobbies.reap")
            .count()
    };
    // A create and a join by people in no lobby reap nothing, even with expired lobbies stored.
    let fresh = make(&app, &host, json!({})).await;
    ok_act(&app, &guest, &fresh, "join", Value::Null).await;
    assert_eq!(reaps(), 0, "a clean create and join reap nothing");
    for code in [&first, &second] {
        assert!(
            q!(app, bg_lobbies_get(code.as_str())).is_some(),
            "another person's expired lobby lingers for the sweep"
        );
    }
    // One whose own lobby ran out creates at once, deleting only their own expired lobby.
    let (status, renewed) = api(&app, "POST", LOBBIES, &third.token, json!({})).await;
    assert_eq!(status, 201, "{renewed}");
    assert_eq!(reaps(), 0, "an expired one of theirs reaps nothing");
    assert!(
        q!(app, bg_lobbies_get(renewed["code"].as_str().expect("a code"))).is_some(),
        "their new lobby is stored"
    );
    assert!(
        q!(app, bg_lobbies_get(first.as_str())).is_none(),
        "their own expired lobby is gone with their create"
    );
    assert!(
        q!(app, bg_lobbies_get(second.as_str())).is_some(),
        "a stranger's expired lobby still lingers for the sweep"
    );
    // Another whose own lobby ran out joins at once the same way.
    ok_act(&app, &fourth, &fresh, "join", Value::Null).await;
    assert_eq!(reaps(), 0, "an expired one of theirs reaps nothing on a join either");
    assert!(
        q!(app, bg_lobbies_get(second.as_str())).is_none(),
        "their own expired lobby is gone with their join"
    );
    fake_lock(&app).await.on_call = None;
}

#[tokio::test(start_paused = true)]
async fn r9258000_only_the_host_changes_the_lobby() {
    let (app, [host, guest, outsider]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    let code = make(&app, &host, json!({})).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    let before = lobby(&app, &code).await;
    for (verb, body) in [
        ("settings", json!({ "seats": 4 })),
        ("bot", json!({ "seat": 5, "strength": 3 })),
        ("move", json!({ "profileId": guest.id, "seat": 4 })),
        ("remove", json!({ "profileId": host.id })),
        ("start", Value::Null),
    ] {
        assert_eq!(
            refusal(act(&app, &guest, &code, verb, body.clone()).await),
            because("not_host"),
            "{verb}"
        );
        assert_eq!(act(&app, &outsider, &code, verb, body).await.0, 404, "{verb}");
    }
    for (verb, body) in [
        ("ready", json!({ "ready": true })),
        ("leave", Value::Null),
        ("invite", json!({ "profileId": host.id })),
    ] {
        assert_eq!(act(&app, &outsider, &code, verb, body).await.0, 404, "{verb}");
    }
    assert_eq!(act(&app, &host, &code, "remove", json!({ "profileId": outsider.id })).await.0, 404);
    assert_eq!(act(&app, &host, &code, "remove", json!({ "profileId": host.id })).await.0, 400);
    assert_eq!(lobby(&app, &code).await, before);
}

#[tokio::test(start_paused = true)]
async fn r9258000_an_invite_reaches_the_friends_social_socket() {
    let (app, [host, friend]) = app_with_accounts(["Ana", "Bo"]).await;
    befriend(&app, &host, &friend).await;
    heartbeat(&app, &friend).await;
    let code = make(&app, &host, json!({})).await;
    let served = serve(&app);
    let (theirs, mine) =
        (served.connect(SOCIAL_PATH, &friend.token).await, served.connect(SOCIAL_PATH, &host.token).await);
    for client in [&theirs, &mine] {
        assert!(client.wait_for(0, PROMPTLY, |frame| frame["type"] == "social").await.is_some());
    }
    ok_act(&app, &host, &code, "invite", json!({ "profileId": friend.id })).await;
    let (_, _, invited) = theirs
        .wait_for(0, PROMPTLY, |frame| frame["type"] == "battlegroundsInvite")
        .await
        .unwrap_or_else(|| panic!("no invite: {:?}", theirs.frames()));
    let from = json!({ "profileId": host.id, "username": host.name });
    assert_eq!(invited, json!({ "type": "battlegroundsInvite", "code": code, "from": from }));

    let nudge = json!({ "type": "battlegroundsLobby", "code": code });
    let mut told = mine.received();
    ok_act(&app, &friend, &code, "join", Value::Null).await;
    assert!(mine.wait_for(told, PROMPTLY, |frame| *frame == nudge).await.is_some(), "a join is told");
    told = mine.received();
    ok_act(&app, &friend, &code, "leave", Value::Null).await;
    assert!(mine.wait_for(told, PROMPTLY, |frame| *frame == nudge).await.is_some(), "a leave is told");
}

#[tokio::test(start_paused = true)]
async fn an_invite_into_a_full_lobby_is_refused() {
    let (app, [host, friend]) = app_with_accounts(["Ana", "Bo"]).await;
    befriend(&app, &host, &friend).await;
    let code = filled(&app, std::slice::from_ref(&host), 2, "normal").await;
    let invited = act(&app, &host, &code, "invite", json!({ "profileId": friend.id })).await;
    assert_eq!(refusal(invited), because("full"));
}

/// R3730005's allowance, which every challenge and invite shares.
#[tokio::test(start_paused = true)]
async fn an_invite_past_the_hourly_allowance_is_refused_with_its_own_words() {
    let (app, [host, friend]) = app_with_accounts(["Ana", "Bo"]).await;
    befriend(&app, &host, &friend).await;
    heartbeat(&app, &friend).await;
    let code = make(&app, &host, json!({})).await;
    let friend_id = json!({ "profileId": friend.id });
    // One that names no friend counts too: an attempt is counted before anything is read.
    assert_eq!(act(&app, &host, &code, "invite", json!({ "profileId": host.id })).await.0, 404);
    for _ in 1..CHALLENGES_PER_HOUR {
        ok_act(&app, &host, &code, "invite", friend_id.clone()).await;
    }
    let (status, body) = act(&app, &host, &code, "invite", friend_id).await;
    assert_eq!((status, &body["error"]["code"]), (429, &json!("rate_limited")), "{body}");
    assert_eq!(body["error"]["message"], "too many invites; try again later");
    let challenge = json!({ "friendId": friend.id });
    let (status, body) = api(&app, "POST", "/api/challenges", &host.token, challenge).await;
    assert_eq!((status, &body["error"]["message"]), (429, &json!("too many challenges; try again later")));
}

#[tokio::test]
async fn r10542000_an_invite_to_a_friend_in_a_live_match_is_409_busy() {
    let (app, [host, friend]) = app_with_accounts(["Ana", "Bo"]).await;
    let rival = account(&app, 3, "Rex").await;
    befriend(&app, &host, &friend).await;
    heartbeat(&app, &friend).await;
    let code = make(&app, &host, json!({})).await;
    start_live_match(&app, &uuid(600), &friend, &rival, false).await;
    heartbeat(&app, &friend).await;

    let served = serve(&app);
    let theirs = served.connect(SOCIAL_PATH, &friend.token).await;
    assert!(theirs.wait_for(0, PROMPTLY, |frame| frame["type"] == "social").await.is_some());
    let from = theirs.received();
    let (status, body) = act(&app, &host, &code, "invite", json!({ "profileId": friend.id })).await;
    assert_eq!(status, 409, "{body}");
    assert!(code_is(&body, "busy"), "{body}");
    assert_eq!(body["error"]["message"], "They're playing a game right now.", "{body}");
    assert!(
        theirs.wait_for(from, PROMPTLY, |frame| frame["type"] == "battlegroundsInvite").await.is_none(),
        "no invite frame: {:?}",
        theirs.frames()
    );
}

#[tokio::test]
async fn r10542000_an_invite_to_a_friend_in_battlegrounds_is_409_busy() {
    let (app, [host, friend]) = app_with_accounts(["Ana", "Bo"]).await;
    befriend(&app, &host, &friend).await;
    heartbeat(&app, &friend).await;
    let code = make(&app, &host, json!({})).await;
    let mut game = battlegrounds_game(&app, &[&friend]).await;

    let (status, body) = act(&app, &host, &code, "invite", json!({ "profileId": friend.id })).await;
    assert_eq!(status, 409, "{body}");
    assert!(code_is(&body, "busy"), "{body}");
    assert_eq!(body["error"]["message"], "They're playing a game right now.", "{body}");

    battlegrounds_place(&app, &mut game, &friend).await;
    ok_act(&app, &host, &code, "invite", json!({ "profileId": friend.id })).await;
}

#[tokio::test(start_paused = true)]
async fn r10542000_an_invite_to_an_offline_friend_is_409_offline() {
    let (app, [host, friend]) = app_with_accounts(["Ana", "Bo"]).await;
    befriend(&app, &host, &friend).await;
    heartbeat(&app, &friend).await;
    let code = make(&app, &host, json!({})).await;
    // The heartbeat lapses (B47): the friend is offline.
    advance(millis(PRESENCE_TTL_MS) + 1).await;
    heartbeat(&app, &host).await;

    let (status, body) = act(&app, &host, &code, "invite", json!({ "profileId": friend.id })).await;
    assert_eq!(status, 409, "{body}");
    assert!(code_is(&body, "offline"), "{body}");
    assert_eq!(body["error"]["message"], "They're not online.", "{body}");
}

#[tokio::test(start_paused = true)]
async fn r10542000_an_invite_to_an_online_idle_friend_sends_one_frame_and_spends_one_allowance() {
    let (app, [host, friend]) = app_with_accounts(["Ana", "Bo"]).await;
    befriend(&app, &host, &friend).await;
    heartbeat(&app, &friend).await;
    let code = make(&app, &host, json!({})).await;
    let served = serve(&app);
    let theirs = served.connect(SOCIAL_PATH, &friend.token).await;
    assert!(theirs.wait_for(0, PROMPTLY, |frame| frame["type"] == "social").await.is_some());

    let invited = json!({ "profileId": friend.id });
    ok_act(&app, &host, &code, "invite", invited.clone()).await;
    assert!(
        theirs.wait_for(0, PROMPTLY, |frame| frame["type"] == "battlegroundsInvite").await.is_some(),
        "no invite frame: {:?}",
        theirs.frames()
    );
    assert_eq!(theirs.of_type("battlegroundsInvite").len(), 1, "{:?}", theirs.frames());
    for _ in 1..CHALLENGES_PER_HOUR {
        ok_act(&app, &host, &code, "invite", invited.clone()).await;
    }
    let (status, body) = act(&app, &host, &code, "invite", invited).await;
    assert_eq!((status, &body["error"]["code"]), (429, &json!("rate_limited")), "{body}");
}

#[tokio::test(start_paused = true)]
async fn r9258003_start_waits_for_every_ready_and_seat_and_names_a_busy_player() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let people = [host.clone(), guest.clone()];
    let code = make(&app, &host, json!({ "seats": 3 })).await;
    ok_act(&app, &guest, &code, "join", Value::Null).await;
    let start = async || act(&app, &host, &code, "start", Value::Null).await;
    all_ready(&app, &people, &code).await;
    assert_eq!(refusal(start().await), because("not_ready"), "an empty seat");
    ok_act(&app, &host, &code, "bot", json!({ "seat": 2, "strength": 3 })).await;
    ok_act(&app, &guest, &code, "ready", json!({ "ready": true })).await;
    assert_eq!(refusal(start().await), because("not_ready"), "the host too");
    ok_act(&app, &host, &code, "ready", json!({ "ready": true })).await;

    for (who, words) in [(&guest, guest.name.as_str()), (&host, "Finish your current game first.")] {
        let elsewhere = app.seats.reserve(&[who.id.as_str()], Seat::Match("elsewhere".to_string()));
        let (status, body) = start().await;
        assert_eq!(refusal((status, body.clone())), because("busy"));
        let message = body["error"]["message"].as_str().expect("a sentence");
        assert!(message.contains(words), "{message}");
        drop(elsewhere);
    }
    let shown = view(&app, &host, &code).await;
    assert_eq!((&shown["started"], readies(&shown)), (&json!(false), vec![true, true, false]));
    assert!(fake_lock(&app).await.tables.battlegrounds.games.is_empty());
    assert_eq!(start().await.0, 200);
    for who in &people {
        assert!(matches!(app.seats.of(&who.id), Some(Seat::Battlegrounds(_))));
    }
}

#[tokio::test(start_paused = true)]
async fn r9258003_a_lobby_changed_under_a_start_starts_nothing() {
    let (app, [host, guest]) = app_with_accounts(["Ana", "Bo"]).await;
    let people = [host.clone(), guest.clone()];
    let code = filled(&app, &people, 2, "normal").await;
    all_ready(&app, &people, &code).await;
    let (weak, once) = (Arc::downgrade(&app), std::sync::atomic::AtomicBool::new(false));
    fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
        if method == "profiles.getMany" && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let app = weak.upgrade().expect("the app");
            tokio::spawn(async move {
                let mut data = fake_lock(&app).await;
                let lobby = &mut data.tables.battlegrounds.lobbies[0];
                (lobby.rev, lobby.seats[1]) = (lobby.rev + 1, None);
            });
        }
        Ok(())
    }));
    assert_eq!(refusal(act(&app, &host, &code, "start", Value::Null).await), because("changed"));
    fake_lock(&app).await.on_call = None;
    assert!(fake_lock(&app).await.tables.battlegrounds.games.is_empty());
    assert!(people.iter().all(|who| app.seats.of(&who.id).is_none()));
    let shown = view(&app, &host, &code).await;
    assert_eq!((&shown["started"], readies(&shown)), (&json!(false), vec![true, false]));

    ok_act(&app, &guest, &code, "join", Value::Null).await;
    ok_act(&app, &guest, &code, "ready", json!({ "ready": true })).await;
    assert_eq!(act(&app, &host, &code, "start", Value::Null).await.0, 200);
}

pub(crate) fn live_game(n: i64) -> BgGameRow {
    BgGameRow {
        id: format!("live-{n}"),
        version: 1,
        content_version: "v".to_string(),
        state: Some("{}".to_string()),
        created_at: now_ms(),
        saved_at: now_ms(),
        ended_at: None,
        voided: false,
        ranked: false,
        seats: Vec::new(),
    }
}

#[tokio::test(start_paused = true)]
async fn r9258005_the_live_cap_counts_custom_games() {
    let app = empty_test_app().await;
    let (host, other) = (account(&app, 1, "Ana").await, account(&app, 2, "Bo").await);
    fake_lock(&app).await.tables.battlegrounds.games = (2..BG_LIVE_GAMES_MAX).map(live_game).collect();
    let (one, two) = (
        filled(&app, std::slice::from_ref(&host), 2, "normal").await,
        filled(&app, std::slice::from_ref(&other), 2, "normal").await,
    );
    started(&app, std::slice::from_ref(&host), &one).await;
    let dev = |who: &Account| (who.token.clone(), "/api/battlegrounds/dev/games");
    fake_lock(&app).await.tables.battlegrounds.games.push(live_game(0));
    all_ready(&app, std::slice::from_ref(&other), &two).await;
    assert_eq!(refusal(act(&app, &other, &two, "start", Value::Null).await), because("server_full"));
    let (token, path) = dev(&other);
    assert_eq!(refusal(api(&app, "POST", path, &token, json!({})).await), because("server_full"));
    assert_eq!(view(&app, &other, &two).await["started"], false);
    assert!(app.seats.of(&other.id).is_none());

    fake_lock(&app).await.tables.battlegrounds.games.pop();
    assert_eq!(act(&app, &other, &two, "start", Value::Null).await.0, 200);
}
