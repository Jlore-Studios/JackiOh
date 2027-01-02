//! Private lobbies over HTTP (SPEC §9.5, §13.9; issue #3730; R3730000 to R3730006): a lobby's seats,
//! picks, Ready, settings, invites and the host's Start, 1v1 and co-op, and the classic rooms an old
//! link still opens; and a 2v2 between people (issue #3731; R3731000, R3731001, R3731003).

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{MAX_OPEN_ROOMS_PER_HOST, MAX_SAVED_DECKS, ROOM_CODE_TTL_SECONDS};
use jackioh_server::db::store::CollectionEntry;
use jackioh_server::seats::Seat;

use crate::support::common::{
    api, api_expect, app_with_accounts, battlegrounds_game, block, record_store_calls,
};
use crate::support::engine::playable;
use crate::support::store::{Account, account, advance, befriend, fake, from, store, uuid};

const AT: i64 = 1_700_000_000_000;

fn refused_for(body: &Value, reason: &str) -> bool {
    body["error"]["details"]["reason"] == reason || body["error"]["code"] == reason
}

struct Three {
    app: Arc<App>,
    host: Account,
    guest: Account,
    third: Account,
}

async fn three() -> Three {
    jackioh_cards::register_all();
    let (app, [host, guest, third]) = app_with_accounts(["Ana", "Bo", "Cy"]).await;
    Three { app, host, guest, third }
}

async fn with_saved_deck(app: &Arc<App>, who: &Account, deck_id: &str, name: &str) {
    let rows: Vec<Value> = playable().iter().map(|id| json!({ "cardId": id, "quantity": 1 })).collect();
    let entries: Vec<CollectionEntry> = from(Value::Array(rows));
    store!(app, t => t.collection_upsert_quantities(&who.id, &entries).await.expect("collection.upsertQuantities"));
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    let cards = playable()[..size].to_vec();
    let outcome = store!(app, t => t
        .decks_upsert(
            &from(json!({
                "id": deck_id,
                "profileId": who.id,
                "name": name,
                "cards": cards,
                "portrait": null,
                "catalogVersion": jackioh_cards::catalog_version(),
                "createdAt": AT,
                "updatedAt": AT,
            })),
            MAX_SAVED_DECKS as _,
        )
        .await
        .expect("decks.upsert"));
    assert_eq!(serde_json::to_value(outcome).expect("an outcome"), "created");
}

async fn create(app: &Arc<App>, host: &Account, body: Value) -> String {
    let body = api_expect(201, app, "POST", "/api/lobbies", &host.token, body).await;
    body["code"].as_str().expect("a lobby code").to_string()
}

async fn duel(app: &Arc<App>, host: &Account, mode: &str) -> String {
    create(app, host, json!({ "format": "duel", "mode": mode })).await
}

async fn coop(app: &Arc<App>, host: &Account) -> String {
    create(app, host, json!({ "format": "coop", "difficulty": "easy" })).await
}

async fn act(app: &Arc<App>, who: &Account, code: &str, verb: &str, body: Value) -> (u16, Value) {
    api(app, "POST", &format!("/api/lobbies/{code}/{verb}"), &who.token, body).await
}

async fn start(app: &Arc<App>, host: &Account, code: &str) -> String {
    let (status, started) = act(app, host, code, "start", Value::Null).await;
    assert_eq!(status, 200, "{started}");
    started["matchId"].as_str().expect("a match id").to_string()
}

async fn ok_act(app: &Arc<App>, who: &Account, code: &str, verb: &str, body: Value) {
    let (status, answer) = act(app, who, code, verb, body).await;
    assert!(status == 200 || status == 204, "{verb}: {status} {answer}");
}

async fn read(app: &Arc<App>, who: &Account, code: &str) -> (u16, Value) {
    api(app, "GET", &format!("/api/lobbies/{code}"), &who.token, Value::Null).await
}

async fn view(app: &Arc<App>, who: &Account, code: &str) -> Value {
    let (status, body) = read(app, who, code).await;
    assert_eq!(status, 200, "{body}");
    body
}

fn states(view: &Value) -> Vec<String> {
    view["seats"]
        .as_array()
        .expect("the seats")
        .iter()
        .map(|seat| seat["state"].as_str().expect("a state").to_string())
        .collect()
}

async fn ready_random_duel(t: &Three) -> String {
    let code = duel(&t.app, &t.host, "random").await;
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    for who in [&t.host, &t.guest] {
        ok_act(&t.app, who, &code, "pick", json!({ "mode": "random" })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    code
}

#[tokio::test]
async fn r3730002_two_members_ready_up_and_the_host_starts_a_best_of_1_game() {
    let t = three().await;
    let (host_deck, guest_deck) = (uuid(10), uuid(11));
    with_saved_deck(&t.app, &t.host, &host_deck, "Pyre Control").await;
    with_saved_deck(&t.app, &t.guest, &guest_deck, "Tide Tempo").await;
    let code = duel(&t.app, &t.host, "bo1").await;
    let lobby = view(&t.app, &t.host, &code).await;
    assert_eq!(lobby["kind"], "lobby");
    assert_eq!(lobby["you"], "host");
    assert_eq!(lobby["settings"], json!({ "format": "duel", "mode": "bo1" }));
    assert!(lobby["seats"][1]["player"].is_null(), "{lobby}");

    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    ok_act(&t.app, &t.host, &code, "pick", json!({ "mode": "bo1", "deckId": host_deck })).await;
    ok_act(&t.app, &t.guest, &code, "pick", json!({ "mode": "bo1", "deckId": guest_deck })).await;
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["you"], "guest");
    assert_eq!(seen["seats"][0]["player"]["username"], t.host.name);
    assert_eq!(seen["seats"][1]["player"]["username"], t.guest.name);
    assert_eq!(states(&seen), ["chosen", "chosen"]);
    assert!(seen["seats"][0]["deck"].is_null(), "{seen}");
    assert_eq!(seen["seats"][1]["deck"], "Tide Tempo");
    assert_eq!(seen["yourPick"], json!({ "mode": "bo1", "deckId": guest_deck }));
    assert!(!seen.to_string().contains(&playable()[0]), "no card leaves: {seen}");

    for who in [&t.host, &t.guest] {
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let (status, started) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert_eq!(status, 200, "{started}");
    let match_id = started["matchId"].as_str().expect("a match id").to_string();
    assert!(started["seriesId"].is_null(), "{started}");
    for who in [&t.host, &t.guest] {
        assert_eq!(t.app.seats.of(&who.id), Some(Seat::Match(match_id.clone())));
    }
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["matchId"], match_id.as_str());
    assert!(seen["startedAt"].is_i64(), "{seen}");
    let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert_eq!(status, 409, "{body}");
    assert!(refused_for(&body, "started"), "{body}");
    let (status, body) = act(&t.app, &t.guest, &code, "ready", json!({ "ready": false })).await;
    assert!(status == 409 && refused_for(&body, "started"), "{status} {body}");
    // R3730004: nor is it left once its game is recorded: the lobby takes the other member to the board, so
    // it stays until its TTL.
    for who in [&t.host, &t.guest] {
        let (status, body) = act(&t.app, who, &code, "leave", Value::Null).await;
        assert!(status == 409 && refused_for(&body, "started"), "{status} {body}");
    }
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["you"], "guest", "{seen}");
    assert_eq!(seen["matchId"], match_id.as_str(), "{seen}");
}

#[tokio::test]
async fn r3730002_a_co_op_lobby_starts_with_the_host_as_a1() {
    let t = three().await;
    let code = coop(&t.app, &t.host).await;
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    for who in [&t.host, &t.guest] {
        ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["seats"][0]["random"], true, "{seen}");
    let match_id = start(&t.app, &t.host, &code).await;
    let row = store!(t.app, tx => tx.duos_matches_get(&match_id).await.expect("duos.matches.get"))
        .expect("the co-op match");
    assert_eq!((row.a1.as_str(), row.a2.as_str()), (t.host.id.as_str(), t.guest.id.as_str()));
    assert_eq!(serde_json::to_value(row.difficulty).expect("a difficulty"), "easy");
    assert_eq!(view(&t.app, &t.guest, &code).await["matchId"], match_id.as_str());
}

#[tokio::test]
async fn r3730002_a_co_op_start_refused_for_a_busy_guest_calls_them_the_teammate() {
    let t = three().await;
    let code = coop(&t.app, &t.host).await;
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    for who in [&t.host, &t.guest] {
        ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let elsewhere = Seat::Match("match-elsewhere".to_string());
    t.app.seats.reserve(&[&t.guest.id], elsewhere.clone()).expect("the guest's seat is free").commit();
    let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert_eq!(status, 409, "{body}");
    assert!(refused_for(&body, "busy"), "{body}");
    assert_eq!(body["error"]["message"], "Your teammate is playing another game right now.", "{body}");
    let seen = view(&t.app, &t.host, &code).await;
    assert!(seen["startedAt"].is_null(), "a refused Start is taken back: {seen}");
    assert_eq!(states(&seen), ["ready", "ready"]);
    assert_eq!(t.app.seats.of(&t.host.id), None);

    t.app.seats.release(&t.guest.id, &elsewhere);
    let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn r3730002_start_is_refused_while_a_seat_is_empty_or_unready() {
    let t = three().await;
    let code = duel(&t.app, &t.host, "random").await;
    ok_act(&t.app, &t.host, &code, "pick", json!({ "mode": "random" })).await;
    ok_act(&t.app, &t.host, &code, "ready", json!({ "ready": true })).await;
    let not_ready = |(status, body): (u16, Value)| {
        assert_eq!(status, 409, "{body}");
        assert!(refused_for(&body, "not_ready"), "{body}");
    };
    not_ready(act(&t.app, &t.host, &code, "start", Value::Null).await);
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    not_ready(act(&t.app, &t.host, &code, "start", Value::Null).await);
    ok_act(&t.app, &t.guest, &code, "pick", json!({ "mode": "random" })).await;
    not_ready(act(&t.app, &t.host, &code, "start", Value::Null).await);
    ok_act(&t.app, &t.guest, &code, "ready", json!({ "ready": true })).await;
    ok_act(&t.app, &t.host, &code, "ready", json!({ "ready": false })).await;
    not_ready(act(&t.app, &t.host, &code, "start", Value::Null).await);
    ok_act(&t.app, &t.host, &code, "ready", json!({ "ready": true })).await;
    let (status, body) = act(&t.app, &t.guest, &code, "start", Value::Null).await;
    assert!(status == 409 && refused_for(&body, "not_host"), "{status} {body}");
    assert!(view(&t.app, &t.host, &code).await["startedAt"].is_null());
    assert_eq!(t.app.seats.of(&t.host.id), None);
}

#[tokio::test]
async fn r3730001_ready_needs_a_legal_pick_and_a_new_pick_takes_ready_off() {
    let t = three().await;
    let host_deck = uuid(10);
    with_saved_deck(&t.app, &t.host, &host_deck, "Pyre Control").await;
    let code = duel(&t.app, &t.host, "bo1").await;
    let (status, body) = act(&t.app, &t.host, &code, "ready", json!({ "ready": true })).await;
    assert!(status == 409 && refused_for(&body, "no_pick"), "{status} {body}");
    // R264: a pick in another mode names the lobby's.
    let (status, body) = act(&t.app, &t.host, &code, "pick", json!({ "mode": "random" })).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["details"]["mode"], "bo1", "{body}");
    // R253: a deck that is not the caller's is the deck builder's refusal, and no pick is kept.
    let (status, body) =
        act(&t.app, &t.host, &code, "pick", json!({ "mode": "bo1", "deckId": uuid(99) })).await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(states(&view(&t.app, &t.host, &code).await)[0], "choosing");

    ok_act(&t.app, &t.host, &code, "pick", json!({ "mode": "bo1", "deckId": host_deck })).await;
    ok_act(&t.app, &t.host, &code, "ready", json!({ "ready": true })).await;
    assert_eq!(states(&view(&t.app, &t.host, &code).await)[0], "ready");
    ok_act(&t.app, &t.host, &code, "pick", json!({ "mode": "bo1", "deckId": host_deck })).await;
    let seen = view(&t.app, &t.host, &code).await;
    assert_eq!(states(&seen)[0], "chosen", "a new pick takes Ready off: {seen}");
    assert_eq!(seen["seats"][0]["deck"], "Pyre Control");
}

#[tokio::test]
async fn r3730003_a_settings_change_takes_every_ready_off() {
    let t = three().await;
    let code = ready_random_duel(&t).await;
    assert_eq!(states(&view(&t.app, &t.host, &code).await), ["ready", "ready"]);
    let (status, body) = act(&t.app, &t.guest, &code, "settings", json!({ "mode": "bo1" })).await;
    assert!(status == 409 && refused_for(&body, "not_host"), "{status} {body}");
    let (status, body) = act(&t.app, &t.host, &code, "settings", json!({ "difficulty": "hard" })).await;
    assert_eq!(status, 400, "{body}");
    ok_act(&t.app, &t.host, &code, "settings", json!({ "mode": "random" })).await;
    assert_eq!(states(&view(&t.app, &t.host, &code).await), ["ready", "ready"]);
    // A new mode takes every Ready off, and the picks with it: no pick of one mode plays in another.
    ok_act(&t.app, &t.host, &code, "settings", json!({ "mode": "bo1" })).await;
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["settings"]["mode"], "bo1");
    assert_eq!(states(&seen), ["choosing", "choosing"]);
    assert!(seen["yourPick"].is_null(), "{seen}");

    let code = coop(&t.app, &t.host).await;
    ok_act(&t.app, &t.third, &code, "enter", Value::Null).await;
    for who in [&t.host, &t.third] {
        ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    ok_act(&t.app, &t.host, &code, "settings", json!({ "difficulty": "hard" })).await;
    let seen = view(&t.app, &t.third, &code).await;
    assert_eq!(seen["settings"], json!({ "format": "coop", "difficulty": "hard" }));
    assert_eq!(states(&seen), ["chosen", "chosen"]);
}

#[tokio::test(start_paused = true)]
async fn r3730004_the_host_leaving_closes_the_lobby() {
    let t = three().await;
    let code = ready_random_duel(&t).await;
    let (status, body) = act(&t.app, &t.guest, &code, "leave", Value::Null).await;
    assert_eq!(status, 204, "{body}");
    let seen = view(&t.app, &t.host, &code).await;
    assert!(seen["seats"][1]["player"].is_null(), "{seen}");
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    let (status, body) = act(&t.app, &t.guest, &code, "remove", json!({ "profileId": t.host.id })).await;
    assert!(status == 409 && refused_for(&body, "not_host"), "{status} {body}");
    ok_act(&t.app, &t.host, &code, "remove", json!({ "profileId": t.guest.id })).await;
    let seen = view(&t.app, &t.guest, &code).await;
    assert!(seen["you"].is_null(), "removed, the guest reads the lobby as a visitor: {seen}");
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    let (_, mine) = api(&t.app, "GET", "/api/lobbies", &t.guest.token, Value::Null).await;
    assert_eq!(mine["lobbies"][0]["code"], code.as_str(), "{mine}");
    assert_eq!(mine["lobbies"][0]["you"], "guest", "{mine}");

    // The host leaving closes it for everyone (R110, R1075000).
    let (status, body) = act(&t.app, &t.host, &code, "leave", Value::Null).await;
    assert_eq!(status, 204, "{body}");
    for who in [&t.host, &t.guest] {
        assert_eq!(read(&t.app, who, &code).await.0, 404);
        let (_, mine) = api(&t.app, "GET", "/api/lobbies", &who.token, Value::Null).await;
        assert_eq!(mine["lobbies"], json!([]), "{mine}");
    }

    let code = duel(&t.app, &t.host, "random").await;
    advance(ROOM_CODE_TTL_SECONDS * 1000 / 2).await;
    ok_act(&t.app, &t.host, &code, "pick", json!({ "mode": "random" })).await;
    advance(ROOM_CODE_TTL_SECONDS * 1000 / 2 + 1).await;
    assert_eq!(read(&t.app, &t.host, &code).await.0, 200, "the pick ran the TTL again");
    advance(ROOM_CODE_TTL_SECONDS * 1000 / 2).await;
    assert_eq!(read(&t.app, &t.host, &code).await.0, 404);
}

#[tokio::test]
async fn r3730000_a_blocked_player_can_neither_read_nor_enter() {
    let t = three().await;
    let code = duel(&t.app, &t.host, "random").await;
    let (_, unknown) = read(&t.app, &t.third, "ZZZZZZ").await;
    for (blocker, blocked) in [(&t.host, &t.third), (&t.third, &t.host)] {
        store!(t.app, tx => tx.blocks_add(&blocker.id, &blocked.id, now_ms()).await.expect("blocks.add"));
        let (status, body) = read(&t.app, &t.third, &code).await;
        assert_eq!((status, &body), (404, &unknown), "a block reads as an unknown code");
        let (status, body) = act(&t.app, &t.third, &code, "enter", Value::Null).await;
        assert_eq!(status, 404, "{body}");
        store!(t.app, tx => tx.blocks_remove(&blocker.id, &blocked.id).await.expect("blocks.remove"));
    }
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    store!(t.app, tx => tx.blocks_add(&t.guest.id, &t.host.id, now_ms()).await.expect("blocks.add"));
    let seen = view(&t.app, &t.host, &code).await;
    assert!(seen["seats"][1]["player"].is_null(), "{seen}");
    assert_eq!(read(&t.app, &t.guest, &code).await.0, 404);
    ok_act(&t.app, &t.third, &code, "enter", Value::Null).await;
    store!(t.app, tx => tx.blocks_remove(&t.guest.id, &t.host.id).await.expect("blocks.remove"));
    let (status, body) = read(&t.app, &t.guest, &code).await;
    assert_eq!((status, &body), (404, &unknown), "a full lobby reads as an unknown code");
    assert_eq!(view(&t.app, &t.third, &code).await["you"], "guest");
}

#[tokio::test]
async fn r890000_r3730004_the_room_cap_holds_per_format() {
    let t = three().await;
    let cap = usize::try_from(MAX_OPEN_ROOMS_PER_HOST).expect("a cap");
    assert!(cap > 0);
    for _ in 0..cap {
        duel(&t.app, &t.host, "random").await;
    }
    api_expect(
        409,
        &t.app,
        "POST",
        "/api/lobbies",
        &t.host.token,
        json!({ "format": "duel", "mode": "bo1" }),
    )
    .await;
    for _ in 0..cap {
        coop(&t.app, &t.host).await;
    }
    let (status, body) =
        api(&t.app, "POST", "/api/lobbies", &t.host.token, json!({ "format": "coop", "difficulty": "easy" }))
            .await;
    assert_eq!(status, 409, "{body}");
    api_expect(200, &t.app, "POST", "/api/rooms", &t.host.token, json!({ "mode": "random" })).await;
    let (_, mine) = api(&t.app, "GET", "/api/lobbies", &t.host.token, Value::Null).await;
    let duel_code = mine["lobbies"]
        .as_array()
        .and_then(|lobbies| lobbies.iter().find(|lobby| lobby["settings"]["format"] == "duel"))
        .and_then(|lobby| lobby["code"].as_str())
        .expect("a duel lobby")
        .to_string();
    ok_act(&t.app, &t.host, &duel_code, "leave", Value::Null).await;
    duel(&t.app, &t.host, "bo1").await;
}

#[tokio::test(start_paused = true)]
async fn r3730004_a_lobby_create_reaps_nothing_and_leaves_a_strangers_expired_lobby_for_the_sweep() {
    let t = three().await;
    let stranger = duel(&t.app, &t.third, "random").await;
    advance(ROOM_CODE_TTL_SECONDS * 1000).await;
    let calls = record_store_calls(&t.app).await;
    let reaps = || {
        calls.lock().expect("the call log").iter().filter(|method| method.as_str() == "lobbies.reap").count()
    };
    // A create by someone else writes once and reaps nothing, even with an expired lobby stored.
    let fresh = duel(&t.app, &t.host, "random").await;
    assert_eq!(reaps(), 0, "a lobby create reaps nothing");
    assert!(
        store!(t.app, tx => tx.lobbies_get(&stranger).await.expect("lobbies.get")).is_some(),
        "a stranger's expired lobby lingers for the sweep"
    );
    assert!(
        store!(t.app, tx => tx.lobbies_get(&fresh).await.expect("lobbies.get")).is_some(),
        "the new lobby is stored"
    );
    let renewed = duel(&t.app, &t.third, "bo1").await;
    assert_eq!(reaps(), 0, "a capped create reaps nothing either");
    assert!(
        store!(t.app, tx => tx.lobbies_get(&renewed).await.expect("lobbies.get")).is_some(),
        "an expired lobby frees its host's cap"
    );
    assert!(
        store!(t.app, tx => tx.lobbies_get(&stranger).await.expect("lobbies.get")).is_some(),
        "the stranger's expired lobby still lingers for the sweep"
    );
    fake(&t.app).lock().await.on_call = None;
}

#[tokio::test]
async fn r3730000_a_member_holds_no_seat_and_start_re_checks_both() {
    let t = three().await;
    let code = ready_random_duel(&t).await;
    // R1523000: a lobby holds no seat; its members may play elsewhere until the Start.
    assert_eq!(t.app.seats.of(&t.host.id), None);
    assert_eq!(t.app.seats.of(&t.guest.id), None);
    let elsewhere = Seat::Match("match-elsewhere".to_string());
    t.app.seats.reserve(&[&t.guest.id], elsewhere.clone()).expect("the guest's seat is free").commit();
    let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert_eq!(status, 409, "{body}");
    assert!(refused_for(&body, "busy"), "{body}");
    assert_eq!(body["error"]["message"], "Your opponent is playing another game right now.", "{body}");
    let seen = view(&t.app, &t.host, &code).await;
    assert!(seen["startedAt"].is_null(), "a refused Start is taken back: {seen}");
    assert_eq!(states(&seen), ["ready", "ready"]);
    assert_eq!(t.app.seats.of(&t.host.id), None);

    t.app.seats.release(&t.guest.id, &elsewhere);
    let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn r9256005_a_lobby_shows_a_member_in_battlegrounds_as_in_a_game() {
    let t = three().await;
    let code = duel(&t.app, &t.host, "random").await;
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    battlegrounds_game(&t.app, &[&t.guest]).await;

    let seen = view(&t.app, &t.host, &code).await;

    assert_eq!(seen["seats"][1]["player"]["status"], "inMatch", "{seen}");
    assert_eq!(seen["seats"][0]["player"]["status"], "online", "{seen}");
}

#[tokio::test]
async fn r3730006_an_old_play_room_code_still_joins() {
    let t = three().await;
    let room =
        api_expect(200, &t.app, "POST", "/api/rooms", &t.host.token, json!({ "mode": "random" })).await;
    let code = room["code"].as_str().expect("a room code").to_string();
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["kind"], "room", "{seen}");
    assert_eq!(seen["mode"], "random");
    assert_eq!(seen["host"]["username"], t.host.name);
    let (status, body) =
        api(&t.app, "POST", &format!("/api/rooms/{code}/join"), &t.guest.token, json!({ "mode": "random" }))
            .await;
    assert_eq!(status, 200, "{body}");
    assert!(body["matchId"].is_string(), "{body}");
    assert_eq!(read(&t.app, &t.third, &code).await.0, 404);

    let room = api_expect(
        201,
        &t.app,
        "POST",
        "/api/duos/rooms",
        &t.third.token,
        json!({ "difficulty": "hard", "random": true }),
    )
    .await;
    let code = room["code"].as_str().expect("a room code").to_string();
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["kind"], "coopRoom", "{seen}");
    assert_eq!(seen["difficulty"], "hard");
}

#[tokio::test]
async fn r149_a_private_lobby_skips_codes_a_room_a_coop_room_and_a_lobby_hold() {
    use jackioh_server::actor::rooms::script_room_codes;
    use jackioh_server::duos::rooms::script_room_codes as script_coop_codes;
    use jackioh_server::lobby::script_lobby_codes;

    let t = three().await;
    // One row of each kind holds its own code.
    {
        let _codes = script_room_codes(&["AAA234"]);
        let room =
            api_expect(200, &t.app, "POST", "/api/rooms", &t.host.token, json!({ "mode": "random" })).await;
        assert_eq!(room["code"], "AAA234");
    }
    {
        let _codes = script_coop_codes(&["BBB234"]);
        let (status, room) = api(
            &t.app,
            "POST",
            "/api/duos/rooms",
            &t.host.token,
            json!({ "difficulty": "easy", "random": true }),
        )
        .await;
        assert_eq!(status, 201, "{room}");
        assert_eq!(room["code"], "BBB234");
    }
    {
        let _codes = script_lobby_codes(&["CCC234"]);
        let code = create(&t.app, &t.guest, json!({ "format": "duel", "mode": "random" })).await;
        assert_eq!(code, "CCC234");
    }
    // The script offers those three and then a free one: the lobby gets the free one.
    let _codes = script_lobby_codes(&["AAA234", "BBB234", "CCC234", "DDD234"]);
    let code = create(&t.app, &t.host, json!({ "format": "duel", "mode": "random" })).await;
    assert_eq!(code, "DDD234");

    // None of the three rows moved: each kind keeps its code and the lobby holds the next one.
    assert!(store!(t.app, tx => tx.rooms_get("AAA234").await.expect("rooms.get")).is_some());
    assert!(store!(t.app, tx => tx.duos_rooms_get("BBB234").await.expect("duos.rooms.get")).is_some());
    assert!(store!(t.app, tx => tx.lobbies_get("CCC234").await.expect("lobbies.get")).is_some());
    assert!(store!(t.app, tx => tx.lobbies_get("DDD234").await.expect("lobbies.get")).is_some());
}

#[tokio::test]
async fn r149_a_private_lobby_with_no_free_code_is_unavailable() {
    use jackioh_server::lobby::script_lobby_codes;

    use crate::support::deps::record_logs;

    let t = three().await;
    {
        let _codes = script_lobby_codes(&["AAA234"]);
        let code = create(&t.app, &t.guest, json!({ "format": "duel", "mode": "random" })).await;
        assert_eq!(code, "AAA234");
    }
    let before = fake(&t.app).lock().await.tables.lobbies.len();

    let logs = record_logs();
    let _codes = script_lobby_codes(&["AAA234"]);
    let (status, body) =
        api(&t.app, "POST", "/api/lobbies", &t.host.token, json!({ "format": "duel", "mode": "random" }))
            .await;

    assert_eq!(status, 503, "{body}");
    assert_eq!(body["error"]["code"], "unavailable", "{body}");
    assert!(
        body["error"]["message"].as_str().unwrap_or_default().contains("we couldn't make a lobby code"),
        "{body}"
    );
    // Loud: an exhausted code space is an operator's problem, not a retry loop.
    let alerts = logs.named("lobby.code.exhausted");
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0].level, "alert");
    assert_eq!(fake(&t.app).lock().await.tables.lobbies.len(), before, "no new lobby is stored");
}

#[tokio::test]
async fn r3730005_an_invite_needs_a_friend_with_no_block() {
    let t = three().await;
    let code = duel(&t.app, &t.host, "random").await;
    let invite = |who: &Account| json!({ "profileId": who.id });
    let (status, body) = act(&t.app, &t.host, &code, "invite", invite(&t.guest)).await;
    assert_eq!(status, 404, "a stranger is not invited: {body}");
    befriend(&t.app, &t.host, &t.guest).await;
    let (status, body) = act(&t.app, &t.host, &code, "invite", invite(&t.guest)).await;
    assert_eq!(status, 204, "{body}");
    store!(t.app, tx => tx.blocks_add(&t.guest.id, &t.host.id, now_ms()).await.expect("blocks.add"));
    let (status, body) = act(&t.app, &t.host, &code, "invite", invite(&t.guest)).await;
    assert_eq!(status, 404, "a block ends the invite: {body}");
    store!(t.app, tx => tx.blocks_remove(&t.guest.id, &t.host.id).await.expect("blocks.remove"));
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    let (status, body) = act(&t.app, &t.host, &code, "invite", invite(&t.guest)).await;
    assert!(status == 409 && refused_for(&body, "already_in"), "{status} {body}");
    befriend(&t.app, &t.host, &t.third).await;
    let (status, body) = act(&t.app, &t.host, &code, "invite", invite(&t.third)).await;
    assert!(status == 409 && refused_for(&body, "full"), "{status} {body}");
}

// A 2v2 between people (issue #3731, R3731000 to R3731003)

struct Five {
    app: Arc<App>,
    host: Account,
    guest: Account,
    third: Account,
    fourth: Account,
    fifth: Account,
}

async fn five() -> Five {
    let Three { app, host, guest, third } = three().await;
    let fourth = account(&app, 4, "Di").await;
    let fifth = account(&app, 5, "Ed").await;
    Five { app, host, guest, third, fourth, fifth }
}

async fn two_v_two(app: &Arc<App>, host: &Account) -> String {
    create(app, host, json!({ "format": "2v2" })).await
}

fn lineup_of(view: &Value) -> Vec<(String, Option<String>)> {
    view["seats"]
        .as_array()
        .expect("the seats")
        .iter()
        .map(|seat| {
            (
                seat["role"].as_str().expect("a role").to_string(),
                seat["player"]["profileId"].as_str().map(str::to_string),
            )
        })
        .collect()
}

async fn full_two_v_two(t: &Five) -> String {
    let code = two_v_two(&t.app, &t.host).await;
    for who in [&t.guest, &t.third, &t.fourth] {
        ok_act(&t.app, who, &code, "enter", Value::Null).await;
    }
    for who in [&t.host, &t.guest, &t.third, &t.fourth] {
        ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    code
}

#[tokio::test]
async fn r3731000_a_two_v_two_lobby_seats_four_in_two_teams() {
    let t = five().await;
    let code = two_v_two(&t.app, &t.host).await;
    let seen = view(&t.app, &t.host, &code).await;
    assert_eq!(seen["settings"], json!({ "format": "2v2" }), "{seen}");
    assert_eq!(
        lineup_of(&seen),
        vec![
            ("host".to_string(), Some(t.host.id.clone())),
            ("guest".to_string(), None),
            ("guest2".to_string(), None),
            ("guest3".to_string(), None),
        ]
    );
    for (who, role) in [(&t.guest, "guest"), (&t.third, "guest2"), (&t.fourth, "guest3")] {
        assert_eq!(view(&t.app, who, &code).await["you"], Value::Null);
        ok_act(&t.app, who, &code, "enter", Value::Null).await;
        assert_eq!(view(&t.app, who, &code).await["you"], role, "{role}");
    }
    let mine = api_expect(200, &t.app, "GET", "/api/lobbies", &t.fourth.token, Value::Null).await;
    assert_eq!(mine["lobbies"][0]["you"], "guest3", "{mine}");
    assert_eq!(read(&t.app, &t.fifth, &code).await.0, 404);
    let (status, body) = act(&t.app, &t.fifth, &code, "enter", Value::Null).await;
    assert!(status == 409 && refused_for(&body, "full"), "{status} {body}");
    let (status, body) = act(&t.app, &t.host, &code, "settings", json!({ "difficulty": "hard" })).await;
    assert_eq!(status, 400, "{body}");
    for who in [&t.host, &t.guest, &t.third] {
        ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert!(status == 409 && refused_for(&body, "not_ready"), "{status} {body}");
}

#[tokio::test]
async fn r3731000_switch_team_and_the_hosts_move_take_every_ready_off() {
    let t = five().await;
    let code = two_v_two(&t.app, &t.host).await;
    for who in [&t.guest, &t.third] {
        ok_act(&t.app, who, &code, "enter", Value::Null).await;
    }
    for who in [&t.host, &t.guest, &t.third] {
        ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let all_off = |seen: &Value| states(seen).iter().all(|state| state == "chosen" || state == "choosing");
    ok_act(&t.app, &t.guest, &code, "team", Value::Null).await;
    let seen = view(&t.app, &t.host, &code).await;
    assert_eq!(
        lineup_of(&seen),
        vec![
            ("host".to_string(), Some(t.host.id.clone())),
            ("guest".to_string(), None),
            ("guest2".to_string(), Some(t.third.id.clone())),
            ("guest3".to_string(), Some(t.guest.id.clone())),
        ]
    );
    assert_eq!(states(&seen), ["chosen", "choosing", "chosen", "chosen"], "{seen}");
    assert!(all_off(&seen));
    ok_act(&t.app, &t.third, &code, "team", Value::Null).await;
    ok_act(&t.app, &t.fourth, &code, "enter", Value::Null).await;
    let seen = view(&t.app, &t.host, &code).await;
    let seated: Vec<Option<String>> = lineup_of(&seen).into_iter().map(|(_, id)| id).collect();
    assert_eq!(
        seated,
        vec![
            Some(t.host.id.clone()),
            Some(t.third.id.clone()),
            Some(t.fourth.id.clone()),
            Some(t.guest.id.clone()),
        ]
    );
    let (status, body) = act(&t.app, &t.guest, &code, "team", Value::Null).await;
    assert!(status == 409 && refused_for(&body, "team_full"), "{status} {body}");
    let (status, body) = act(&t.app, &t.host, &code, "team", Value::Null).await;
    assert!(status == 409 && refused_for(&body, "host_stays"), "{status} {body}");
    for who in [&t.host, &t.third, &t.fourth, &t.guest] {
        ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let moved = json!({ "profileId": t.fourth.id, "seat": "guest" });
    let (status, body) = act(&t.app, &t.third, &code, "move", moved.clone()).await;
    assert!(status == 409 && refused_for(&body, "not_host"), "{status} {body}");
    ok_act(&t.app, &t.host, &code, "move", moved).await;
    let seen = view(&t.app, &t.host, &code).await;
    let seated: Vec<Option<String>> = lineup_of(&seen).into_iter().map(|(_, id)| id).collect();
    assert_eq!(
        seated,
        vec![
            Some(t.host.id.clone()),
            Some(t.fourth.id.clone()),
            Some(t.third.id.clone()),
            Some(t.guest.id.clone()),
        ]
    );
    assert!(all_off(&seen), "{seen}");
    let (status, body) =
        act(&t.app, &t.host, &code, "move", json!({ "profileId": t.host.id, "seat": "guest2" })).await;
    assert_eq!(status, 404, "{body}");
    let (status, body) =
        act(&t.app, &t.host, &code, "move", json!({ "profileId": t.guest.id, "seat": "host" })).await;
    assert_eq!(status, 400, "{body}");
    let other = coop(&t.app, &t.host).await;
    ok_act(&t.app, &t.fifth, &other, "enter", Value::Null).await;
    assert_eq!(act(&t.app, &t.fifth, &other, "team", Value::Null).await.0, 400);
}

#[tokio::test]
async fn r3731000_the_other_teams_deck_is_shown_by_its_state_alone() {
    let t = five().await;
    let code = two_v_two(&t.app, &t.host).await;
    for who in [&t.guest, &t.third, &t.fourth] {
        ok_act(&t.app, who, &code, "enter", Value::Null).await;
    }
    let (host_deck, third_deck) = (uuid(310), uuid(311));
    with_saved_deck(&t.app, &t.host, &host_deck, "Host's deck").await;
    with_saved_deck(&t.app, &t.third, &third_deck, "Third's deck").await;
    ok_act(&t.app, &t.host, &code, "pick", json!({ "deckId": host_deck })).await;
    ok_act(&t.app, &t.guest, &code, "pick", json!({ "random": true })).await;
    ok_act(&t.app, &t.third, &code, "pick", json!({ "deckId": third_deck })).await;
    ok_act(&t.app, &t.fourth, &code, "pick", json!({ "random": true })).await;
    let shown = |seen: &Value| -> Vec<(Value, Value)> {
        seen["seats"]
            .as_array()
            .expect("the seats")
            .iter()
            .map(|seat| (seat["deck"].clone(), seat["random"].clone()))
            .collect()
    };
    let hidden = (Value::Null, json!(false));
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(
        shown(&seen),
        vec![
            (json!("Host's deck"), json!(false)),
            (Value::Null, json!(true)),
            hidden.clone(),
            hidden.clone()
        ],
        "{seen}"
    );
    assert_eq!(states(&seen), ["chosen"; 4]);
    let seen = view(&t.app, &t.fourth, &code).await;
    assert_eq!(
        shown(&seen),
        vec![hidden.clone(), hidden, (json!("Third's deck"), json!(false)), (Value::Null, json!(true))],
        "{seen}"
    );
    assert_eq!(seen["yourPick"], json!({ "mode": "random" }), "{seen}");
}

#[tokio::test]
async fn r3731000_a_block_between_two_guests_drops_the_later() {
    let t = five().await;
    let code = two_v_two(&t.app, &t.host).await;
    for who in [&t.guest, &t.third, &t.fourth] {
        ok_act(&t.app, who, &code, "enter", Value::Null).await;
    }
    store!(t.app, tx => tx.blocks_add(&t.fourth.id, &t.guest.id, now_ms()).await.expect("blocks.add"));
    let seen = view(&t.app, &t.host, &code).await;
    assert_eq!(lineup_of(&seen)[3], ("guest3".to_string(), None), "{seen}");
    assert_eq!(read(&t.app, &t.fourth, &code).await.0, 404);
    assert_eq!(act(&t.app, &t.fourth, &code, "enter", Value::Null).await.0, 404);
    let (_, unknown) = read(&t.app, &t.fifth, "ZZZZZZ").await;
    store!(t.app, tx => tx.blocks_add(&t.third.id, &t.fifth.id, now_ms()).await.expect("blocks.add"));
    assert_eq!(read(&t.app, &t.fifth, &code).await, (404, unknown));
    assert_eq!(act(&t.app, &t.fifth, &code, "enter", Value::Null).await.0, 404);
    befriend(&t.app, &t.guest, &t.fifth).await;
    let (status, body) = act(&t.app, &t.guest, &code, "invite", json!({ "profileId": t.fifth.id })).await;
    assert_eq!(status, 404, "{body}");
    // Once the block is gone the visitor reads it, enters the empty seat and is no one's to drop.
    store!(t.app, tx => tx.blocks_remove(&t.third.id, &t.fifth.id).await.expect("blocks.remove"));
    ok_act(&t.app, &t.guest, &code, "invite", json!({ "profileId": t.fifth.id })).await;
    ok_act(&t.app, &t.fifth, &code, "enter", Value::Null).await;
    assert_eq!(view(&t.app, &t.fifth, &code).await["you"], "guest3");
}

#[tokio::test]
async fn blocks_for_a_lobby_open_and_invite_are_batched() {
    let t = five().await;
    let code = two_v_two(&t.app, &t.host).await;
    for who in [&t.guest, &t.third, &t.fourth] {
        ok_act(&t.app, who, &code, "enter", Value::Null).await;
    }
    // A block between two seated members, and one between a member and a visitor.
    block(&t.app, &t.fourth, &t.guest).await;
    block(&t.app, &t.third, &t.fifth).await;
    befriend(&t.app, &t.guest, &t.fifth).await;
    let calls = record_store_calls(&t.app).await;
    let take = || {
        let mut log = calls.lock().expect("the call log");
        let asked = log.clone();
        log.clear();
        asked
    };
    // A member's open answers the member-member checks in one read, dropping the later guest.
    let seen = view(&t.app, &t.host, &code).await;
    assert_eq!(lineup_of(&seen)[3], ("guest3".to_string(), None), "{seen}");
    let asked = take();
    let batched = |name: &str| asked.iter().filter(|method| method.as_str() == name).count();
    assert_eq!(batched("blocks.between_many"), 1, "{asked:?}");
    assert_eq!(batched("blocks.between"), 0, "{asked:?}");
    // A visitor a member blocks reads the lobby as an unknown code, from one read too.
    assert_eq!(read(&t.app, &t.fifth, &code).await.0, 404);
    let asked = take();
    let batched = |name: &str| asked.iter().filter(|method| method.as_str() == name).count();
    assert_eq!(batched("blocks.between_many"), 1, "{asked:?}");
    assert_eq!(batched("blocks.between"), 0, "{asked:?}");
    // An invite a member blocks refuses: one batched read for the open, one for the invite loop.
    // The friendship's own single-pair read stays.
    let (status, body) = act(&t.app, &t.guest, &code, "invite", json!({ "profileId": t.fifth.id })).await;
    assert_eq!(status, 404, "{body}");
    let asked = take();
    let batched = |name: &str| asked.iter().filter(|method| method.as_str() == name).count();
    assert_eq!(batched("blocks.between_many"), 2, "{asked:?}");
    assert_eq!(batched("blocks.between"), 1, "{asked:?}");
    fake(&t.app).lock().await.on_call = None;
}

/// The first seeds whose coin lands each way (R1989000's `seat_coin_p1_first`).
fn seeds_each_way() -> (String, String) {
    let seed = |want: bool| {
        (0..)
            .map(|n| format!("seed-2v2-{n}"))
            .find(|seed| jackioh_server::api::queue::seat_coin_p1_first(seed) == want)
            .expect("a seed")
    };
    (seed(true), seed(false))
}

#[tokio::test]
async fn r3731001_the_seeds_coin_picks_which_lobby_team_plays_a() {
    let (heads, tails) = seeds_each_way();
    for (seed, host_team_first) in [(heads, true), (tails, false)] {
        let t = five().await;
        let code = full_two_v_two(&t).await;
        let (status, started) = act(&t.app, &t.host, &code, "start", json!({ "seed": seed })).await;
        assert_eq!(status, 200, "{started}");
        let match_id = started["matchId"].as_str().expect("a match id").to_string();
        assert!(started["seriesId"].is_null(), "{started}");
        let row = store!(t.app, tx => tx.duos_matches_get(&match_id).await.expect("duos.matches.get"))
            .expect("the 2v2 match");
        let (team_a, team_b) = if host_team_first {
            ([&t.host, &t.guest], [&t.third, &t.fourth])
        } else {
            ([&t.third, &t.fourth], [&t.host, &t.guest])
        };
        assert_eq!(
            [row.a1.as_str(), row.a2.as_str(), row.b1.as_str(), row.b2.as_str()],
            [team_a[0].id.as_str(), team_a[1].id.as_str(), team_b[0].id.as_str(), team_b[1].id.as_str()],
            "{seed}"
        );
        assert_eq!(row.seed, seed);
        // R3731002: team B is two people on the humans' rules, with no handicap and no tier read.
        assert_eq!(row.team_b(), jackioh_shared::host::DuosTeamB::People);
        assert_eq!(row.options.teams.b, jackioh_engine::config::DUOS_HUMAN_TEAM);
        assert_eq!((row.options.handicaps.b1, row.options.handicaps.b2), (None, None));
        assert_eq!(row.options.dealt.len(), 4, "every random pick is dealt");
        assert_eq!(serde_json::to_value(row.difficulty).expect("a difficulty"), "easy");
        for who in [&t.host, &t.guest, &t.third, &t.fourth] {
            assert_eq!(t.app.seats.of(&who.id), Some(Seat::Duos(match_id.clone())), "{}", who.id);
        }
    }
}

#[tokio::test]
async fn r3731003_a_two_v_two_offers_no_play_again() {
    let t = five().await;
    let code = full_two_v_two(&t).await;
    let match_id = start(&t.app, &t.host, &code).await;
    let draw = json!({ "outcome": "draw", "winner": null, "reason": "ceiling" });
    assert!(
        store!(t.app, tx => tx.duos_matches_finish(&match_id, &draw, now_ms()).await.expect("duos.matches.finish"))
    );
    let path = format!("/api/duos/matches/{match_id}/again");
    for who in [&t.host, &t.fourth] {
        let body = api_expect(409, &t.app, "POST", &path, &who.token, json!({})).await;
        assert_eq!(body["error"]["message"], "a 2v2 game cannot be played again", "{body}");
        let body = api_expect(200, &t.app, "GET", &path, &who.token, Value::Null).await;
        assert_eq!(body["unavailable"], true, "{body}");
        assert!(body["matchId"].is_null(), "{body}");
    }
    assert_eq!(api(&t.app, "GET", &path, &t.fifth.token, Value::Null).await.0, 404);
}

#[tokio::test]
async fn r3731000_a_two_v_two_start_refused_for_a_busy_player_says_a_player() {
    let t = five().await;
    let code = full_two_v_two(&t).await;
    let elsewhere = Seat::Match("match-elsewhere".to_string());
    t.app
        .seats
        .reserve(&[&t.fourth.id], elsewhere.clone())
        .expect("the fourth player's seat is free")
        .commit();
    let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
    assert_eq!(status, 409, "{body}");
    assert!(refused_for(&body, "busy"), "{body}");
    assert_eq!(body["error"]["message"], "A player is playing another game right now.", "{body}");
    let seen = view(&t.app, &t.host, &code).await;
    assert!(seen["startedAt"].is_null(), "a refused Start is taken back: {seen}");
    assert_eq!(states(&seen), ["ready"; 4]);
    assert_eq!(t.app.seats.of(&t.host.id), None);
    t.app.seats.release(&t.fourth.id, &elsewhere);
}

// R4039000: a lobby invite in the notification feed

mod r4039000_the_invite_feed {
    use super::*;
    use crate::support::store::{feed, feed_kinds};

    async fn invites(app: &Arc<App>, who: &Account) -> (Vec<(Value, Value)>, Value) {
        let body = feed(app, who).await;
        let listed = body["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["kind"] == "lobbyInvite")
            .map(|row| (row["subject"].clone(), row["payload"].clone()))
            .collect();
        (listed, body["unread"].clone())
    }

    #[tokio::test]
    async fn r4039000_an_invite_lists_until_the_host_leaves_or_starts() {
        let t = three().await;
        befriend(&t.app, &t.host, &t.guest).await;
        befriend(&t.app, &t.third, &t.host).await;
        api(&t.app, "POST", "/api/notifications/read", &t.guest.token, json!({})).await;
        let invite = |who: &Account| json!({ "profileId": who.id });

        let left = duel(&t.app, &t.host, "random").await;
        ok_act(&t.app, &t.host, &left, "invite", invite(&t.guest)).await;
        ok_act(&t.app, &t.host, &left, "invite", invite(&t.guest)).await;
        let started = coop(&t.app, &t.host).await;
        ok_act(&t.app, &t.host, &started, "invite", invite(&t.guest)).await;
        assert_eq!(
            invites(&t.app, &t.guest).await,
            (
                vec![
                    (json!(started), json!({ "format": "coop" })),
                    (json!(left), json!({ "format": "duel" })),
                ],
                json!(2)
            )
        );
        assert_eq!(feed_kinds(&feed(&t.app, &t.host).await), vec!["friendRequest", "friendAccepted"]);
        assert_eq!(invites(&t.app, &t.third).await.0, Vec::new());

        ok_act(&t.app, &t.host, &left, "leave", Value::Null).await;
        assert_eq!(
            invites(&t.app, &t.guest).await,
            (vec![(json!(started), json!({ "format": "coop" }))], json!(1))
        );

        let mut lobby =
            store!(t.app, tx => tx.lobbies_get(&started).await.expect("lobbies.get")).expect("the lobby");
        let rev = lobby.rev;
        lobby.rev += 1;
        lobby.started_at = Some(now_ms());
        assert!(store!(t.app, tx => tx.lobbies_update(&lobby, rev).await.expect("lobbies.update")));
        assert_eq!(invites(&t.app, &t.guest).await, (Vec::new(), json!(0)));
    }
}

// R4072000: an unstarted lobby follows the running catalog on its next read.

mod r4072000_catalog_move {
    use super::*;

    async fn age_catalog(app: &Arc<App>, code: &str) -> i64 {
        let mut lobby =
            store!(app, tx => tx.lobbies_get(code).await.expect("lobbies.get")).expect("the lobby");
        let rev = lobby.rev;
        lobby.catalog_version = "v-before-the-deploy".to_string();
        assert!(store!(app, tx => tx.lobbies_update(&lobby, rev).await.expect("lobbies.update")));
        rev
    }

    async fn repick_and_ready(t: &Three, code: &str, host_deck: &str, guest_deck: &str) {
        ok_act(&t.app, &t.host, code, "pick", json!({ "mode": "bo1", "deckId": host_deck })).await;
        ok_act(&t.app, &t.guest, code, "pick", json!({ "mode": "bo1", "deckId": guest_deck })).await;
        for who in [&t.host, &t.guest] {
            ok_act(&t.app, who, code, "ready", json!({ "ready": true })).await;
        }
    }

    #[tokio::test]
    async fn r4072000_an_unstarted_duel_moves_to_the_running_catalog_on_read() {
        let t = three().await;
        let (host_deck, guest_deck) = (uuid(10), uuid(11));
        with_saved_deck(&t.app, &t.host, &host_deck, "Pyre Control").await;
        with_saved_deck(&t.app, &t.guest, &guest_deck, "Tide Tempo").await;
        let code = duel(&t.app, &t.host, "bo1").await;
        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        repick_and_ready(&t, &code, &host_deck, &guest_deck).await;
        assert_eq!(states(&view(&t.app, &t.host, &code).await), ["ready", "ready"]);

        age_catalog(&t.app, &code).await;
        let seen = view(&t.app, &t.host, &code).await;
        assert_eq!(states(&seen), ["choosing", "choosing"], "{seen}");
        assert!(seen["yourPick"].is_null(), "{seen}");
        assert_eq!(seen["seats"][0]["player"]["username"], t.host.name);
        assert_eq!(seen["seats"][1]["player"]["username"], t.guest.name);
        let stored =
            store!(t.app, tx => tx.lobbies_get(&code).await.expect("lobbies.get")).expect("the lobby");
        assert_eq!(stored.catalog_version, jackioh_cards::catalog_version());

        repick_and_ready(&t, &code, &host_deck, &guest_deck).await;
        let (status, started) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert_eq!(status, 200, "{started}");
        assert!(!started["matchId"].is_null(), "{started}");
    }

    #[tokio::test]
    async fn r4072000_a_co_op_lobby_moves_and_starts_again() {
        let t = three().await;
        let code = coop(&t.app, &t.host).await;
        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        for who in [&t.host, &t.guest] {
            ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
            ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
        }
        age_catalog(&t.app, &code).await;
        let seen = view(&t.app, &t.host, &code).await;
        assert_eq!(states(&seen), ["choosing", "choosing"], "{seen}");
        for who in [&t.host, &t.guest] {
            ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
            ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
        }
        let match_id = start(&t.app, &t.host, &code).await;
        let row = store!(t.app, tx => tx.duos_matches_get(&match_id).await.expect("duos.matches.get"))
            .expect("the co-op match");
        assert_eq!((row.a1.as_str(), row.a2.as_str()), (t.host.id.as_str(), t.guest.id.as_str()));
    }

    #[tokio::test]
    async fn r4072000_a_2v2_lobby_keeps_four_seats_and_two_teams() {
        let t = five().await;
        let code = full_two_v_two(&t).await;
        let lineup = lineup_of(&view(&t.app, &t.host, &code).await);
        age_catalog(&t.app, &code).await;
        let seen = view(&t.app, &t.host, &code).await;
        assert_eq!(lineup_of(&seen), lineup, "{seen}");
        assert_eq!(states(&seen), ["choosing", "choosing", "choosing", "choosing"], "{seen}");
        assert_eq!(seen["settings"], json!({ "format": "2v2" }), "{seen}");
        for who in [&t.host, &t.guest, &t.third, &t.fourth] {
            ok_act(&t.app, who, &code, "pick", json!({ "random": true })).await;
            ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
        }
        let (status, started) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert_eq!(status, 200, "{started}");
        assert!(!started["matchId"].is_null(), "{started}");
    }

    #[tokio::test]
    async fn r4072000_a_friend_enters_a_lobby_left_under_an_older_catalog() {
        let t = three().await;
        let code = duel(&t.app, &t.host, "random").await;
        age_catalog(&t.app, &code).await;
        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        let seen = view(&t.app, &t.guest, &code).await;
        assert_eq!(seen["you"], "guest", "{seen}");
        assert_eq!(states(&seen), ["choosing", "choosing"], "{seen}");
    }

    #[tokio::test]
    async fn r4072000_a_started_lobby_under_an_older_catalog_is_left_alone() {
        let t = three().await;
        let code = ready_random_duel(&t).await;
        let match_id = start(&t.app, &t.host, &code).await;
        age_catalog(&t.app, &code).await;
        let seen = view(&t.app, &t.guest, &code).await;
        assert!(!seen["startedAt"].is_null(), "{seen}");
        assert_eq!(seen["matchId"], match_id.as_str(), "{seen}");
        assert_eq!(states(&seen), ["ready", "ready"], "{seen}");
        let stored =
            store!(t.app, tx => tx.lobbies_get(&code).await.expect("lobbies.get")).expect("the lobby");
        assert_eq!(stored.catalog_version, "v-before-the-deploy");
    }

    #[tokio::test]
    async fn r4072000_two_reads_racing_the_move_both_get_the_lobby() {
        let t = three().await;
        let code = ready_random_duel(&t).await;
        let aged_rev = age_catalog(&t.app, &code).await;
        let ((host_status, host_body), (guest_status, guest_body)) =
            tokio::join!(read(&t.app, &t.host, &code), read(&t.app, &t.guest, &code));
        assert_eq!(host_status, 200, "{host_body}");
        assert_eq!(guest_status, 200, "{guest_body}");
        let stored =
            store!(t.app, tx => tx.lobbies_get(&code).await.expect("lobbies.get")).expect("the lobby");
        assert_eq!(stored.catalog_version, jackioh_cards::catalog_version());
        assert_eq!(stored.rev, aged_rev + 1, "moved exactly once: {stored:?}");
    }
}

mod r4233000_read_on_open {
    //! R4233000 (#4233): entering a lobby marks its `lobbyInvite` read, and an invite whose lobby started,
    //! expired or closed counts as unread nowhere.
    use super::*;
    use crate::support::store::feed;

    async fn invites(app: &Arc<App>, who: &Account) -> (Vec<(Value, Value)>, Value) {
        let body = feed(app, who).await;
        let listed = body["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["kind"] == "lobbyInvite")
            .map(|row| (row["subject"].clone(), row["read"].clone()))
            .collect();
        (listed, body["unread"].clone())
    }

    async fn social_unread(app: &Arc<App>, who: &Account) -> Value {
        let social = api_expect(200, app, "GET", "/api/social", &who.token, Value::Null).await;
        social["notificationsUnread"].clone()
    }

    #[tokio::test]
    async fn r4233000_entering_a_lobby_marks_its_invite_read() {
        let t = three().await;
        befriend(&t.app, &t.host, &t.guest).await;
        api(&t.app, "POST", "/api/notifications/read", &t.guest.token, json!({})).await;
        let code = duel(&t.app, &t.host, "random").await;
        let invite = json!({ "profileId": t.guest.id });
        ok_act(&t.app, &t.host, &code, "invite", invite).await;
        assert_eq!(social_unread(&t.app, &t.guest).await, json!(1));

        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        assert_eq!(invites(&t.app, &t.guest).await, (vec![(json!(code), json!(true))], json!(0)));
        assert_eq!(social_unread(&t.app, &t.guest).await, json!(0));
    }

    #[tokio::test]
    async fn r4233000_a_dead_lobby_invite_is_not_counted() {
        let t = three().await;
        befriend(&t.app, &t.host, &t.guest).await;
        api(&t.app, "POST", "/api/notifications/read", &t.guest.token, json!({})).await;
        let invite = json!({ "profileId": t.guest.id });

        let gone = duel(&t.app, &t.host, "random").await;
        ok_act(&t.app, &t.host, &gone, "invite", invite.clone()).await;
        assert_eq!(social_unread(&t.app, &t.guest).await, json!(1));
        ok_act(&t.app, &t.host, &gone, "leave", Value::Null).await;
        assert_eq!(social_unread(&t.app, &t.guest).await, json!(0), "a closed lobby's invite counts nowhere");

        let ended = duel(&t.app, &t.host, "random").await;
        ok_act(&t.app, &t.host, &ended, "invite", invite).await;
        let mut lobby =
            store!(t.app, tx => tx.lobbies_get(&ended).await.expect("lobbies.get")).expect("the lobby");
        let rev = lobby.rev;
        lobby.rev += 1;
        lobby.started_at = Some(now_ms());
        assert!(store!(t.app, tx => tx.lobbies_update(&lobby, rev).await.expect("lobbies.update")));
        assert_eq!(
            social_unread(&t.app, &t.guest).await,
            json!(0),
            "a started lobby's invite counts nowhere"
        );
        lobby.rev += 1;
        lobby.started_at = None;
        lobby.expires_at = now_ms() - 1;
        assert!(store!(t.app, tx => tx.lobbies_update(&lobby, rev + 1).await.expect("lobbies.update")));
        assert_eq!(
            social_unread(&t.app, &t.guest).await,
            json!(0),
            "an expired lobby's invite counts nowhere"
        );

        let body = feed(&t.app, &t.guest).await;
        assert_eq!(body["unread"], 0, "{body}");
        assert!(
            body["notifications"].as_array().expect("rows").iter().all(|row| row["kind"] != "lobbyInvite"),
            "{body}"
        );
    }

    /// #4291 (F17): an invite into a lobby another player filled still counts, though it reads as gone to the
    /// friend (unspecified: R4233000 leaves out only gone, started or expired).
    #[tokio::test]
    async fn r4233000_an_invite_to_a_full_lobby_still_counts() {
        let t = three().await;
        befriend(&t.app, &t.host, &t.guest).await;
        api(&t.app, "POST", "/api/notifications/read", &t.guest.token, json!({})).await;
        let code = duel(&t.app, &t.host, "random").await;
        ok_act(&t.app, &t.host, &code, "invite", json!({ "profileId": t.guest.id })).await;
        ok_act(&t.app, &t.third, &code, "enter", Value::Null).await;
        assert_eq!(read(&t.app, &t.guest, &code).await.0, 404, "full, it reads as gone to the friend");
        assert_eq!(social_unread(&t.app, &t.guest).await, json!(1));
        assert_eq!(invites(&t.app, &t.guest).await, (vec![(json!(code), json!(false))], json!(1)));
    }

    /// #4291 (F16): an entered invite stays in Recent, read, while its lobby is open; once closed, the next
    /// page deletes it (unspecified: R4039001 keeps rows as history, R4039000 lists an invite while its lobby
    /// is open).
    #[tokio::test]
    async fn r4233000_an_entered_invite_leaves_recent_once_its_lobby_closes() {
        let t = three().await;
        befriend(&t.app, &t.host, &t.guest).await;
        api(&t.app, "POST", "/api/notifications/read", &t.guest.token, json!({})).await;
        let code = duel(&t.app, &t.host, "random").await;
        ok_act(&t.app, &t.host, &code, "invite", json!({ "profileId": t.guest.id })).await;
        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        assert_eq!(invites(&t.app, &t.guest).await, (vec![(json!(code), json!(true))], json!(0)));

        ok_act(&t.app, &t.host, &code, "leave", Value::Null).await;
        assert_eq!(invites(&t.app, &t.guest).await, (vec![], json!(0)));
    }
}

mod lobby_states_5005 {
    //! #5005: a private lobby as an implicit state (`docs/implicit-states.md`, state 17): combinations no
    //! test reached.
    use super::*;
    use jackioh_server::config::MAX_SAVED_TRIOS;

    /// Every playable card in `who`'s collection, three disjoint saved decks and a trio of them (`uuid(base +
    /// 3)`), whose id it answers.
    async fn with_saved_trio(app: &Arc<App>, who: &Account, base: u32) -> String {
        let cards = playable();
        let rows: Vec<Value> = cards.iter().map(|id| json!({ "cardId": id, "quantity": 1 })).collect();
        let entries: Vec<CollectionEntry> = from(Value::Array(rows));
        store!(app, t => t.collection_upsert_quantities(&who.id, &entries).await.expect("collection.upsertQuantities"));
        let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
        let deck_ids: Vec<String> = (0..3).map(|n| uuid(base + n)).collect();
        for (n, deck_id) in deck_ids.iter().enumerate() {
            let outcome = store!(app, t => t
                .decks_upsert(
                    &from(json!({
                        "id": deck_id,
                        "profileId": who.id,
                        "name": format!("{} {}", who.name, n + 1),
                        "cards": cards[n * size..(n + 1) * size].to_vec(),
                        "portrait": null,
                        "catalogVersion": jackioh_cards::catalog_version(),
                        "createdAt": AT,
                        "updatedAt": AT,
                    })),
                    MAX_SAVED_DECKS as _,
                )
                .await
                .expect("decks.upsert"));
            assert_eq!(serde_json::to_value(outcome).expect("an outcome"), "created");
        }
        let trio_id = uuid(base + 3);
        let outcome = store!(app, t => t
            .trios_upsert(
                &from(json!({
                    "id": trio_id,
                    "profileId": who.id,
                    "name": format!("{}'s trio", who.name),
                    "deckIds": deck_ids,
                    "createdAt": AT,
                    "updatedAt": AT,
                })),
                MAX_SAVED_TRIOS as _,
            )
            .await
            .expect("trios.upsert"));
        assert_eq!(serde_json::to_value(outcome).expect("an outcome"), "created");
        trio_id
    }

    async fn ready_conquest(t: &Three) -> String {
        let host_trio = with_saved_trio(&t.app, &t.host, 400).await;
        let guest_trio = with_saved_trio(&t.app, &t.guest, 410).await;
        let code = duel(&t.app, &t.host, "bo3").await;
        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        for (who, trio) in [(&t.host, &host_trio), (&t.guest, &guest_trio)] {
            ok_act(&t.app, who, &code, "pick", json!({ "mode": "bo3", "trioId": trio })).await;
            ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
        }
        code
    }

    /// #5005 (J8): a seat freed and retaken leaves the other Readies as they were (unspecified: R3730003 and
    /// R3731000 clear them only for a settings or team change), so the Start waits on the newcomer's Ready
    /// alone.
    #[tokio::test]
    async fn r3730004_a_seat_freed_and_filled_again_keeps_the_others_ready() {
        let t = three().await;
        let code = ready_random_duel(&t).await;
        ok_act(&t.app, &t.guest, &code, "leave", Value::Null).await;
        ok_act(&t.app, &t.third, &code, "enter", Value::Null).await;
        let seen = view(&t.app, &t.third, &code).await;
        assert_eq!(seen["you"], "guest", "{seen}");
        assert_eq!(states(&seen), ["ready", "choosing"], "{seen}");

        ok_act(&t.app, &t.third, &code, "pick", json!({ "mode": "random" })).await;
        ok_act(&t.app, &t.third, &code, "ready", json!({ "ready": true })).await;
        let match_id = start(&t.app, &t.host, &code).await;
        for who in [&t.host, &t.third] {
            assert_eq!(t.app.seats.of(&who.id), Some(Seat::Match(match_id.clone())));
        }
        assert_eq!(t.app.seats.of(&t.guest.id), None);
    }

    /// #5005 (J23): a Conquest lobby's Start begins a series: the lobby names the series, no match
    /// (R3730002).
    #[tokio::test]
    async fn r3730002_a_conquest_lobby_starts_a_series_and_names_no_match() {
        let t = three().await;
        let code = ready_conquest(&t).await;
        let (status, started) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert_eq!(status, 200, "{started}");
        assert!(started["matchId"].is_null(), "{started}");
        let series_id = started["seriesId"].as_str().expect("a series id").to_string();
        for who in [&t.host, &t.guest] {
            let seen = view(&t.app, who, &code).await;
            assert!(seen["startedAt"].is_i64(), "{seen}");
            assert!(seen["matchId"].is_null(), "{seen}");
            assert_eq!(seen["seriesId"], series_id.as_str(), "{seen}");
            assert!(
                matches!(t.app.seats.of(&who.id), Some(Seat::Series { id, .. }) if id == series_id),
                "{:?}",
                t.app.seats.of(&who.id)
            );
        }
        api_expect(200, &t.app, "GET", &format!("/api/series/{series_id}"), &t.host.token, Value::Null).await;
    }

    /// #5005 (J30): a started lobby is left to its TTL, game over or not (R3730004): it reads as started,
    /// nobody leaves or restarts it, no list holds it, and a read writes nothing.
    #[tokio::test(start_paused = true)]
    async fn r3730004_a_started_lobby_outlives_its_game_until_its_ttl() {
        let t = three().await;
        let code = ready_conquest(&t).await;
        let (status, started) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert_eq!(status, 200, "{started}");
        let series_id = started["seriesId"].as_str().expect("a series id").to_string();
        // Its game ends before it is played: the guest forfeits the series at its first pick.
        let (status, body) =
            api(&t.app, "POST", &format!("/api/series/{series_id}/forfeit"), &t.guest.token, Value::Null)
                .await;
        assert_eq!(status, 200, "{body}");

        advance(ROOM_CODE_TTL_SECONDS * 1000 / 2).await;
        for who in [&t.host, &t.guest] {
            let seen = view(&t.app, who, &code).await;
            assert!(seen["startedAt"].is_i64(), "{seen}");
            assert_eq!(seen["seriesId"], series_id.as_str(), "{seen}");
            let (status, body) = act(&t.app, who, &code, "leave", Value::Null).await;
            assert!(status == 409 && refused_for(&body, "started"), "{status} {body}");
            let (_, mine) = api(&t.app, "GET", "/api/lobbies", &who.token, Value::Null).await;
            assert_eq!(mine["lobbies"], json!([]), "{mine}");
        }
        let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert!(status == 409 && refused_for(&body, "started"), "{status} {body}");

        advance(ROOM_CODE_TTL_SECONDS * 1000 / 2).await;
        for who in [&t.host, &t.guest] {
            assert_eq!(read(&t.app, who, &code).await.0, 404);
        }
    }

    /// #5005 (J27): a member holds no seat until a Start (R3730000), so a guest sits in two lobbies; once the
    /// first starts, the second's Start finds them `busy` and is taken back, Readies kept (R3730002).
    #[tokio::test]
    async fn r3730000_a_guest_in_two_lobbies_is_busy_for_the_second_start() {
        let t = three().await;
        let first = ready_random_duel(&t).await;
        let second = duel(&t.app, &t.third, "random").await;
        ok_act(&t.app, &t.guest, &second, "enter", Value::Null).await;
        for who in [&t.third, &t.guest] {
            ok_act(&t.app, who, &second, "pick", json!({ "mode": "random" })).await;
            ok_act(&t.app, who, &second, "ready", json!({ "ready": true })).await;
        }
        let (status, started) = act(&t.app, &t.host, &first, "start", Value::Null).await;
        assert_eq!(status, 200, "{started}");
        let match_id = started["matchId"].as_str().expect("a match id").to_string();

        let (status, body) = act(&t.app, &t.third, &second, "start", Value::Null).await;
        assert_eq!(status, 409, "{body}");
        assert!(refused_for(&body, "busy"), "{body}");
        let seen = view(&t.app, &t.third, &second).await;
        assert!(seen["startedAt"].is_null(), "{seen}");
        assert_eq!(states(&seen), ["ready", "ready"], "{seen}");
        assert_eq!(seen["seats"][1]["player"]["profileId"], t.guest.id.as_str(), "{seen}");
        assert_eq!(t.app.seats.of(&t.third.id), None);
        assert_eq!(t.app.seats.of(&t.guest.id), Some(Seat::Match(match_id)));
    }

    /// #5005 (J31): a block between host and guest after the Start drops no one (unspecified: R3730000 drops
    /// a newly blocked guest on the next read, silent on a started lobby): both still read it, naming their
    /// game.
    #[tokio::test]
    async fn r3730000_a_block_after_the_start_drops_no_one() {
        let t = three().await;
        let code = ready_random_duel(&t).await;
        let (status, started) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert_eq!(status, 200, "{started}");
        let match_id = started["matchId"].as_str().expect("a match id").to_string();
        api_expect(204, &t.app, "POST", "/api/blocks", &t.guest.token, json!({ "profileId": t.host.id }))
            .await;

        for who in [&t.host, &t.guest] {
            let seen = view(&t.app, who, &code).await;
            assert_eq!(seen["seats"][1]["player"]["profileId"], t.guest.id.as_str(), "{seen}");
            assert_eq!(seen["matchId"], match_id.as_str(), "{seen}");
        }
        assert_eq!(view(&t.app, &t.guest, &code).await["you"], "guest");
    }
}

// R5296000 — a lobby's Start outlives its request

/// R5296000: from its Start's write a lobby's game starts on its own task, so a cut-off Start still ends with
/// the game or back to not started.
mod r5296000_a_start_outlives_its_request {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    use jackioh_server::app::all_started;
    use jackioh_server::db::store::StoreError;

    use super::*;
    use crate::support::store::fake_lock;

    const STUCK: Duration = Duration::from_secs(20);

    /// A ready All Random 1v1 lobby whose Start is cut off while the game's first store call after the
    /// Start's write is held, failing when `fail`. Answers the code once the start ends.
    async fn dropped_start(t: &Three, fail: bool) -> String {
        let code = ready_random_duel(t).await;
        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = Mutex::new(release_rx);
        let held = AtomicBool::new(false);
        fake_lock(&t.app).await.on_call = Some(Arc::new(move |called: &str| -> Result<(), StoreError> {
            if called == "rooms.create" && !held.swap(true, Ordering::SeqCst) {
                entered_tx.send(()).ok();
                release_rx.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).recv_timeout(STUCK).ok();
                if fail {
                    return Err(StoreError::Other("the database hiccuped".to_string()));
                }
            }
            Ok(())
        }));

        let (app, token, path) =
            (Arc::clone(&t.app), t.host.token.clone(), format!("/api/lobbies/{code}/start"));
        let request = tokio::spawn(async move { api(&app, "POST", &path, &token, Value::Null).await });
        entered.recv_timeout(STUCK).expect("the start reached the store");
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the start waits on the test");
        tokio::time::timeout(STUCK, all_started(&t.app)).await.expect("the start ran to its end");
        fake_lock(&t.app).await.on_call = None;
        code
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5296000_a_start_whose_request_is_dropped_still_starts_its_game() {
        let t = three().await;
        let code = dropped_start(&t, false).await;
        let seen = view(&t.app, &t.host, &code).await;
        let match_id = seen["matchId"].as_str().expect("the lobby holds its game").to_string();
        assert!(seen["startedAt"].is_i64(), "{seen}");
        for who in [&t.host, &t.guest] {
            assert_eq!(t.app.seats.of(&who.id), Some(Seat::Match(match_id.clone())));
        }
        let (status, body) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert_eq!(status, 409, "{body}");
        assert!(refused_for(&body, "started"), "{body}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5296000_a_start_whose_request_is_dropped_and_whose_game_fails_is_taken_back() {
        let t = three().await;
        let code = dropped_start(&t, true).await;
        let seen = view(&t.app, &t.host, &code).await;
        assert!(seen["startedAt"].is_null(), "{seen}");
        assert!(seen["matchId"].is_null(), "{seen}");
        for who in [&t.host, &t.guest] {
            assert_eq!(t.app.seats.of(&who.id), None);
        }
        let (status, started) = act(&t.app, &t.host, &code, "start", Value::Null).await;
        assert_eq!(status, 200, "{started}");
        assert!(started["matchId"].is_string(), "{started}");
    }
}

// R6658000 (issue #6658): a lobby read whose block-drop write loses its compare-and-set runs the pass
// again on the fresh row instead of answering `409 changed`.
mod r6658000_lost_drop_write {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use jackioh_server::config::LOBBY_READ_ATTEMPTS;
    use jackioh_server::db::fake::{CallOutcome, FakeTables};

    use super::*;

    /// Stages a rival write on the fake's `lobbies.update` seam: once, bumps the lobby row's `rev`
    /// in the tables (so the request's compare-and-set loses), dropping the guest as the winning
    /// write when asked. Answers how many drop writes the hook met, so each test proves the race
    /// it staged really fired.
    async fn rival_write(app: &Arc<App>, code: &str, drop_guest: bool) -> Arc<AtomicUsize> {
        let code = code.to_string();
        let fires = Arc::new(AtomicUsize::new(0));
        let fired = Arc::clone(&fires);
        fake(app).lock().await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "lobbies.update"
                && fired.fetch_add(1, Ordering::SeqCst) == 0
                && let Some(row) = tables.lobbies.iter_mut().find(|lobby| lobby.code == code)
            {
                row.rev += 1;
                if drop_guest {
                    row.guest = None;
                }
            }
            // `lobbies.update` runs on the plain `call` seam, so `Lose` is ignored there: the `rev`
            // bump above is what loses the request's compare-and-set.
            CallOutcome::Proceed
        }));
        fires
    }

    async fn clear_rival(app: &Arc<App>) {
        fake(app).lock().await.before_call = None;
    }

    /// A 1v1 lobby whose guest sits in it and blocks the host, ready for the next read to drop them.
    async fn blocked_duel(t: &Three) -> String {
        let code = duel(&t.app, &t.host, "random").await;
        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        store!(t.app, tx => tx.blocks_add(&t.guest.id, &t.host.id, now_ms()).await.expect("blocks.add"));
        code
    }

    #[tokio::test]
    async fn r6658000_read_after_a_lost_drop_write_answers_200_without_the_guest() {
        let t = three().await;
        let code = blocked_duel(&t).await;
        // The rival member's read wins the drop itself: the retry finds nobody left to drop.
        let met = rival_write(&t.app, &code, true).await;
        let (status, seen) = read(&t.app, &t.host, &code).await;
        clear_rival(&t.app).await;
        assert_eq!(met.load(Ordering::SeqCst), 1, "only the lost drop write ran");
        assert_eq!(status, 200, "{seen}");
        assert!(seen["seats"][1]["player"].is_null(), "{seen}");
        assert_eq!(read(&t.app, &t.guest, &code).await.0, 404);
    }

    #[tokio::test]
    async fn r6658000_ready_after_a_lost_drop_write_succeeds() {
        let t = three().await;
        let code = duel(&t.app, &t.host, "random").await;
        ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
        ok_act(&t.app, &t.host, &code, "pick", json!({ "mode": "random" })).await;
        store!(t.app, tx => tx.blocks_add(&t.guest.id, &t.host.id, now_ms()).await.expect("blocks.add"));
        let met = rival_write(&t.app, &code, false).await;
        let (status, body) = act(&t.app, &t.host, &code, "ready", json!({ "ready": true })).await;
        clear_rival(&t.app).await;
        assert_eq!(met.load(Ordering::SeqCst), 3, "the lost drop, the retry's drop, the Ready");
        assert_eq!(status, 204, "{body}");
        let seen = view(&t.app, &t.host, &code).await;
        assert!(seen["seats"][1]["player"].is_null(), "{seen}");
    }

    #[tokio::test]
    async fn r6658000_a_win_that_kept_the_guest_still_drops_them() {
        let t = three().await;
        let code = blocked_duel(&t).await;
        // The winning write leaves the blocked guest seated, so only a retry that re-runs the block
        // judging — not a plain re-read — drops them.
        let met = rival_write(&t.app, &code, false).await;
        let (status, seen) = read(&t.app, &t.host, &code).await;
        clear_rival(&t.app).await;
        assert_eq!(met.load(Ordering::SeqCst), 2, "the lost drop and the retry's drop");
        assert_eq!(status, 200, "{seen}");
        assert!(seen["seats"][1]["player"].is_null(), "the retry dropped the guest: {seen}");
        assert_eq!(read(&t.app, &t.guest, &code).await.0, 404);
    }

    #[tokio::test]
    async fn r6658000_two_v_two_race_still_drops_only_the_later_guest() {
        let t = five().await;
        let code = two_v_two(&t.app, &t.host).await;
        for who in [&t.guest, &t.third, &t.fourth] {
            ok_act(&t.app, who, &code, "enter", Value::Null).await;
        }
        store!(t.app, tx => tx.blocks_add(&t.fourth.id, &t.guest.id, now_ms()).await.expect("blocks.add"));
        let met = rival_write(&t.app, &code, false).await;
        let seen = view(&t.app, &t.host, &code).await;
        clear_rival(&t.app).await;
        assert_eq!(met.load(Ordering::SeqCst), 2, "the lost drop and the retry's drop");
        assert_eq!(lineup_of(&seen)[3], ("guest3".to_string(), None), "{seen}");
        assert_eq!(read(&t.app, &t.fourth, &code).await.0, 404);
    }

    #[tokio::test]
    async fn r6658000_a_race_lost_on_every_pass_answers_changed() {
        let t = three().await;
        let code = blocked_duel(&t).await;
        let losses = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&losses);
        let raced = code.clone();
        fake(&t.app).lock().await.before_call =
            Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
                if method == "lobbies.update" {
                    counted.fetch_add(1, Ordering::SeqCst);
                    if let Some(row) = tables.lobbies.iter_mut().find(|lobby| lobby.code == raced) {
                        row.rev += 1;
                    }
                }
                CallOutcome::Proceed
            }));
        let (status, body) = read(&t.app, &t.host, &code).await;
        clear_rival(&t.app).await;
        assert_eq!(status, 409, "{body}");
        assert!(refused_for(&body, "changed"), "{body}");
        assert_eq!(losses.load(Ordering::SeqCst), LOBBY_READ_ATTEMPTS, "one lost drop write per pass");
    }
}

// R6370000 — an All Random 1v1 lobby's card format

#[tokio::test]
async fn r6370000_the_host_s_card_format_is_seen_and_a_change_takes_every_ready_off() {
    let t = three().await;
    let code =
        create(&t.app, &t.host, json!({ "format": "duel", "mode": "random", "cardFormat": "core" })).await;
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    for who in [&t.host, &t.guest] {
        ok_act(&t.app, who, &code, "pick", json!({ "mode": "random" })).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["settings"], json!({ "format": "duel", "mode": "random", "cardFormat": "core" }));
    assert_eq!(states(&seen), ["ready", "ready"]);
    ok_act(&t.app, &t.host, &code, "settings", json!({ "mode": "random", "cardFormat": "core" })).await;
    assert_eq!(states(&view(&t.app, &t.host, &code).await), ["ready", "ready"]);
    let (status, body) =
        act(&t.app, &t.guest, &code, "settings", json!({ "mode": "random", "cardFormat": "classic" })).await;
    assert!(status == 409 && refused_for(&body, "not_host"), "{status} {body}");
    ok_act(&t.app, &t.host, &code, "settings", json!({ "mode": "random", "cardFormat": "random" })).await;
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["settings"]["cardFormat"], "random");
    assert_eq!(states(&seen), ["chosen", "chosen"]);
    assert_eq!(seen["yourPick"], json!({ "mode": "random" }));
    ok_act(&t.app, &t.host, &code, "settings", json!({ "mode": "random" })).await;
    assert_eq!(view(&t.app, &t.host, &code).await["settings"], json!({ "format": "duel", "mode": "random" }));
}

#[tokio::test]
async fn r6370000_a_start_deals_in_the_lobby_s_card_format() {
    let t = three().await;
    let code =
        create(&t.app, &t.host, json!({ "format": "duel", "mode": "random", "cardFormat": "stinkyscape" }))
            .await;
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    // Each pick names another format, or none: the lobby's setting decides.
    for (who, pick) in
        [(&t.host, json!({ "mode": "random", "format": "core" })), (&t.guest, json!({ "mode": "random" }))]
    {
        ok_act(&t.app, who, &code, "pick", pick).await;
        ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let match_id = start(&t.app, &t.host, &code).await;
    let row =
        store!(t.app, t => t.matches_get(&match_id).await.expect("matches.get")).expect("the match row");
    assert_eq!(row.format, Some(jackioh_engine::Format::Stinkyscape));
    for deck in [&row.decks.0, &row.decks.1] {
        for id in deck {
            let set = jackioh_cards::CATALOG.get(id).expect("a catalog card").set;
            assert!(jackioh_engine::Format::Stinkyscape.holds(set), "{id} is of {set}");
        }
    }
}

#[tokio::test]
async fn r6370000_a_card_format_outside_all_random_is_refused() {
    let t = three().await;
    for body in [
        json!({ "format": "duel", "mode": "bo1", "cardFormat": "core" }),
        json!({ "format": "duel", "mode": "bo3", "cardFormat": "all" }),
        json!({ "format": "duel", "mode": "random", "cardFormat": "nope" }),
        json!({ "format": "coop", "difficulty": "easy", "cardFormat": "core" }),
        json!({ "format": "2v2", "cardFormat": "random" }),
    ] {
        let (status, refused) = api(&t.app, "POST", "/api/lobbies", &t.host.token, body.clone()).await;
        assert_eq!(status, 400, "{body}: {refused}");
    }
    let code = duel(&t.app, &t.host, "bo1").await;
    let (status, refused) =
        act(&t.app, &t.host, &code, "settings", json!({ "mode": "bo1", "cardFormat": "core" })).await;
    assert_eq!(status, 400, "{refused}");
    let code = coop(&t.app, &t.host).await;
    let (status, refused) =
        act(&t.app, &t.host, &code, "settings", json!({ "difficulty": "hard", "cardFormat": "core" })).await;
    assert_eq!(status, 400, "{refused}");
}

// R10807001 — a Jlore Jlards lobby's level

#[tokio::test]
async fn r10807001_a_lobbys_level_is_the_hosts_and_takes_ready_off() {
    let t = three().await;
    let asked = json!({ "format": "duel", "mode": "jlards", "complexity": 1 });
    let code = create(&t.app, &t.host, asked.clone()).await;
    ok_act(&t.app, &t.guest, &code, "enter", Value::Null).await;
    let ready_both = async || {
        for who in [&t.host, &t.guest] {
            ok_act(&t.app, who, &code, "pick", json!({ "mode": "jlards" })).await;
            ok_act(&t.app, who, &code, "ready", json!({ "ready": true })).await;
        }
    };
    ready_both().await;
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["settings"], asked, "the guest is told the level");
    assert_eq!(states(&seen), ["ready", "ready"]);

    let (status, body) =
        act(&t.app, &t.guest, &code, "settings", json!({ "mode": "jlards", "complexity": 2 })).await;
    assert!(status == 409 && refused_for(&body, "not_host"), "{status} {body}");
    ok_act(&t.app, &t.host, &code, "settings", json!({ "mode": "jlards", "complexity": 4 })).await;
    let seen = view(&t.app, &t.guest, &code).await;
    assert_eq!(seen["settings"], json!({ "format": "duel", "mode": "jlards" }), "the whole mode is left out");
    assert_eq!(states(&seen), ["chosen", "chosen"], "a guest says yes to the level again");

    ok_act(&t.app, &t.host, &code, "settings", json!({ "mode": "jlards", "complexity": 2 })).await;
    // A pick's own level says nothing: the lobby's decides.
    ok_act(&t.app, &t.host, &code, "pick", json!({ "mode": "jlards", "complexity": 3 })).await;
    ready_both().await;
    let match_id = start(&t.app, &t.host, &code).await;
    let row =
        store!(t.app, t => t.matches_get(&match_id).await.expect("matches.get")).expect("the match row");
    assert_eq!(row.jlards_complexity, Some(2));
}

#[tokio::test]
async fn r10807001_a_level_outside_jlards_is_refused() {
    let t = three().await;
    for body in [
        json!({ "format": "duel", "mode": "bo1", "complexity": 1 }),
        json!({ "format": "duel", "mode": "random", "complexity": 4 }),
        json!({ "format": "duel", "mode": "jlards", "complexity": 0 }),
        json!({ "format": "duel", "mode": "jlards", "complexity": 5 }),
        json!({ "format": "duel", "mode": "jlards", "complexity": "1" }),
    ] {
        let (status, refused) = api(&t.app, "POST", "/api/lobbies", &t.host.token, body.clone()).await;
        assert_eq!(status, 400, "{body}: {refused}");
    }
}
