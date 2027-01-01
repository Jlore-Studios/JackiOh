//! A private lobby with a visitor in it (SPEC §9.5, #10419, #10637): a device account, or an account with no code
//! redeemed yet. Which lobbies one may open, enter and play, with what, its rematch and how it gets back into its
//! game. The lobby's own rules are `lobbies.rs`'s, Casual's `casual.rs`'s.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::{PlayerId, deal_emote_hand};
use jackioh_server::actor::ws_server::WS_CLOSE;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{DEVICE_ACCOUNTS_IN_GAMES_MAX, READY_DECKS, VISITORS_PER_NETWORK_IN_GAMES_MAX};
use jackioh_server::db::store::MatchRow;
use jackioh_server::duos::store::DuosMatch;

use crate::actor::duos::{PROMPTLY, Served, WsClient, serve, settle};
use crate::api::casual::{
    Guest, agrees, app_on, app_with_jlards, app_without_jlards, as_guest, concedes, fill_every_place, frees,
    game_of, guest, guest_connects, guest_queues, network_of, ready, seat_visitors, sees_the_game,
};
use crate::support::common::{api, code_is, seeded};
use crate::support::deps::DEFAULT_TEST_IP;
use crate::support::store::{Account, account, fake_lock, q, uuid};

const LOBBIES: &str = "/api/lobbies";

/// Who a request is from: a device account by its key, or an account by its session.
#[derive(Clone, Copy)]
enum Who<'a> {
    Device(&'a Guest),
    Person(&'a Account),
}
use Who::{Device, Person};

impl Who<'_> {
    fn id(&self) -> &str {
        match self {
            Device(guest) => &guest.id,
            Person(person) => &person.id,
        }
    }
}

async fn ask(app: &Arc<App>, who: Who<'_>, method: &str, path: &str, body: Value) -> (u16, Value) {
    match who {
        Device(guest) => as_guest(app, guest, method, path, body).await,
        Person(person) => api(app, method, path, &person.token, body).await,
    }
}

async fn fine(app: &Arc<App>, who: Who<'_>, method: &str, path: &str, body: Value) -> Value {
    let (status, answer) = ask(app, who, method, path, body).await;
    assert!((200..300).contains(&status), "{method} {path}: {status} {answer}");
    answer
}

async fn act(app: &Arc<App>, who: Who<'_>, code: &str, verb: &str, body: Value) -> Value {
    fine(app, who, "POST", &format!("{LOBBIES}/{code}/{verb}"), body).await
}

async fn view(app: &Arc<App>, who: Who<'_>, code: &str) -> Value {
    fine(app, who, "GET", &format!("{LOBBIES}/{code}"), Value::Null).await
}

async fn open(app: &Arc<App>, who: Who<'_>, settings: Value) -> String {
    fine(app, who, "POST", LOBBIES, settings).await["code"].as_str().expect("a code").to_string()
}

fn duel(mode: &str) -> Value {
    json!({ "format": "duel", "mode": mode })
}

/// Opens a lobby, seats `other` in it and gets both ready with their picks.
async fn both_ready(app: &Arc<App>, sides: [(Who<'_>, Value); 2], mode: &str) -> String {
    let code = open(app, sides[0].0, duel(mode)).await;
    act(app, sides[1].0, &code, "enter", json!({})).await;
    for (who, pick) in sides {
        act(app, who, &code, "pick", pick).await;
        act(app, who, &code, "ready", json!({ "ready": true })).await;
    }
    code
}

async fn start(app: &Arc<App>, host: Who<'_>, code: &str) -> MatchRow {
    let started = act(app, host, code, "start", json!({})).await;
    let id = started["matchId"].as_str().expect("a match id").to_string();
    q!(app, matches_get(&id)).expect("the match")
}

fn random() -> Value {
    json!({ "mode": "random" })
}

fn lent(deck: &str) -> Vec<String> {
    let (_, cards) = READY_DECKS.iter().find(|(id, _)| *id == deck).expect("a ready-made deck");
    cards.iter().map(|card| (*card).to_string()).collect()
}

fn deck_of(row: &MatchRow, who: &str) -> Vec<String> {
    if row.players.0 == who { row.decks.0.clone() } else { row.decks.1.clone() }
}

/// `who` is told that this needs an account, in the words for who they are.
async fn needs_an_account(app: &Arc<App>, who: Who<'_>, method: &str, path: &str, body: Value) {
    let code = if matches!(who, Device(_)) { "device_forbidden" } else { "account_pending" };
    let (status, answer) = ask(app, who, method, path, body.clone()).await;
    assert!(status == 403 && code_is(&answer, code), "{method} {path} {body}: {status} {answer}");
}

#[tokio::test(start_paused = true)]
async fn r10419000_two_device_accounts_play_a_lobby_game_from_open_to_result() {
    let app = app_on(true, false).await;
    let [one, two] = [guest(&app, 1).await, guest(&app, 2).await];
    let code = open(&app, Device(&one), duel("random")).await;
    let mine = fine(&app, Device(&one), "GET", LOBBIES, Value::Null).await;
    assert_eq!(mine["lobbies"][0]["code"], json!(code), "{mine}");
    let seen = view(&app, Device(&two), &code).await;
    assert!(seen["you"].is_null() && seen["seats"][1]["player"].is_null(), "{seen}");
    act(&app, Device(&two), &code, "enter", json!({})).await;
    for who in [Device(&one), Device(&two)] {
        act(&app, who, &code, "pick", random()).await;
        act(&app, who, &code, "ready", json!({ "ready": true })).await;
    }
    let row = start(&app, Device(&one), &code).await;
    assert_eq!(row.ranked, Some(false));
    assert_eq!(view(&app, Device(&two), &code).await["matchId"], json!(row.id));

    let served = serve(&app);
    let path = format!("/ws/match?matchId={}", row.id);
    let first = guest_connects(&served, &path, &one.key).await;
    let second = guest_connects(&served, &path, &two.key).await;
    sees_the_game(&first).await;
    sees_the_game(&second).await;
    concedes(&app, &first).await;
    let result = q!(app, results_get_by_match(&row.id)).expect("a result");
    assert_eq!(result.winner_profile_id.as_deref(), Some(two.id.as_str()));
    assert_eq!(result.rating_before, result.rating_after);
    let data = fake_lock(&app).await;
    assert!(data.tables.rated_games.is_empty() && data.tables.season_ranks.is_empty());
    let books = format!("{:?}", data.tables.economy);
    assert!(!books.contains(&one.id) && !books.contains(&two.id), "a visitor is paid nothing: {books}");
}

#[tokio::test]
async fn r10419000_a_device_account_and_a_person_play_with_ready_made_decks() {
    for device_hosts in [true, false] {
        let app = app_on(true, false).await;
        let guest = guest(&app, 1).await;
        // They own no card, so only a ready-made deck is theirs to bring to Best of 1.
        let ada = account(&app, 1, "Ada").await;
        let mut sides = [(Device(&guest), "humans"), (Person(&ada), "blitz")];
        if !device_hosts {
            sides.reverse();
        }
        let picks = sides.map(|(who, deck)| (who, json!({ "mode": "bo1", "readyDeck": deck })));
        let code = both_ready(&app, picks, "bo1").await;
        for (seat, (who, deck)) in sides.into_iter().enumerate() {
            let seen = view(&app, who, &code).await;
            assert_eq!(seen["yourPick"], json!({ "mode": "bo1", "readyDeck": deck }));
            assert_eq!(seen["seats"][seat]["deck"], json!(deck), "{seen}");
            assert!(seen["seats"][1 - seat]["deck"].is_null(), "the other's deck is unnamed: {seen}");
        }
        let row = start(&app, sides[0].0, &code).await;
        assert_eq!(row.ranked, Some(false));
        for (who, deck) in sides {
            assert_eq!(deck_of(&row, who.id()), lent(deck), "{deck}");
        }
    }
}

#[tokio::test]
async fn r10419000_r10637001_a_conquest_lobby_an_invite_and_a_room_need_an_account() {
    let app = app_with_jlards(true, false, true).await;
    let device = guest(&app, 1).await;
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let ada = account(&app, 2, "Ada").await;
    let conquest = open(&app, Person(&ada), duel("bo3")).await;
    for visitor in [Device(&device), Person(&pending)] {
        needs_an_account(&app, visitor, "POST", LOBBIES, duel("bo3")).await;
        needs_an_account(&app, visitor, "GET", &format!("{LOBBIES}/{conquest}"), Value::Null).await;
        needs_an_account(&app, visitor, "POST", &format!("{LOBBIES}/{conquest}/enter"), json!({})).await;
        let own = open(&app, visitor, duel("bo1")).await;
        let body = json!({ "mode": "bo3" });
        needs_an_account(&app, visitor, "POST", &format!("{LOBBIES}/{own}/settings"), body).await;
        for pick in [json!({ "mode": "bo1", "deckId": uuid(6) }), json!({ "mode": "bo3", "trioId": uuid(5) })]
        {
            needs_an_account(&app, visitor, "POST", &format!("{LOBBIES}/{own}/pick"), pick).await;
        }
        let body = json!({ "profileId": ada.id });
        needs_an_account(&app, visitor, "POST", &format!("{LOBBIES}/{own}/invite"), body).await;
        assert_eq!(view(&app, visitor, &own).await["settings"], duel("bo1"));
    }

    // A classic room's code too, 1v1 or co-op, and what a person is told is unknown stays so.
    let room = fine(&app, Person(&ada), "POST", "/api/rooms", random()).await;
    let coop_room = json!({ "random": true, "difficulty": "easy" });
    let coop_room = fine(&app, Person(&ada), "POST", "/api/duos/rooms", coop_room).await;
    for held in [room, coop_room] {
        let path = format!("{LOBBIES}/{}", held["code"].as_str().expect("a room's code"));
        needs_an_account(&app, Device(&device), "GET", &path, Value::Null).await;
    }
    let (status, answer) = ask(&app, Device(&device), "GET", &format!("{LOBBIES}/ZZZZZZ"), Value::Null).await;
    assert!(status == 404 && code_is(&answer, "not_found"), "{status} {answer}");
    let data = fake_lock(&app).await;
    let seated = |id: &str| data.tables.lobbies.iter().filter(|lobby| lobby.seats(id)).count();
    assert_eq!((seated(&device.id), seated(&pending.id)), (1, 1), "each in its own lobby alone");
}

#[tokio::test]
async fn r10637000_visitors_play_a_jlards_lobby() {
    let app = app_with_jlards(true, false, true).await;
    let device = guest(&app, 1).await;
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let pick = || json!({ "mode": "jlards" });
    let code = both_ready(&app, [(Device(&device), pick()), (Person(&pending), pick())], "jlards").await;
    let row = start(&app, Device(&device), &code).await;
    assert_eq!(row.ranked, Some(false));
    assert!([&row.players.0, &row.players.1].contains(&&device.id), "{:?}", row.players);

    let closed = app_without_jlards().await;
    let device = guest(&closed, 1).await;
    let (status, answer) = ask(&closed, Device(&device), "POST", LOBBIES, duel("jlards")).await;
    assert!(status == 400 && code_is(&answer, "bad_request"), "{status} {answer}");
}

fn coop() -> Value {
    json!({ "format": "coop", "difficulty": "easy" })
}

/// Seats everyone but the host in the host's lobby, and gets all of them ready with their picks.
async fn all_ready(app: &Arc<App>, code: &str, sides: &[(Who<'_>, Value)]) {
    for (n, (who, pick)) in sides.iter().enumerate() {
        if n > 0 {
            act(app, *who, code, "enter", json!({})).await;
        }
        act(app, *who, code, "pick", pick.clone()).await;
    }
    for (who, _) in sides {
        act(app, *who, code, "ready", json!({ "ready": true })).await;
    }
}

async fn duos_row(app: &Arc<App>, host: Who<'_>, code: &str) -> DuosMatch {
    let started = act(app, host, code, "start", json!({})).await;
    let id = started["matchId"].as_str().expect("a match id").to_string();
    q!(app, duos_matches_get(&id)).expect("the match")
}

/// `who` in their seat of the co-op or 2v2 game `row`, by key or by session.
async fn takes_their_seat(served: &Served, row: &DuosMatch, who: Who<'_>) -> WsClient {
    let client = match who {
        Device(guest) => guest_connects(served, "/ws/duos", &guest.key).await,
        Person(person) => served.connect("/ws/duos", &person.token).await,
    };
    client.send_json(json!({ "type": "hello", "matchId": row.id })).await;
    sees_the_game(&client).await;
    client
}

async fn gives_up(client: &WsClient, nonce: &str) {
    let from = client.received();
    client.send_json(json!({ "type": "action", "nonce": nonce, "body": { "kind": "concede" } })).await;
    let answer =
        client.wait_for(from, PROMPTLY, |frame| frame["type"] == "ack" && frame["nonce"] == nonce).await;
    assert!(answer.is_some(), "{:?}", client.frames());
}

#[tokio::test(start_paused = true)]
async fn r10637001_r10637002_visitors_play_a_co_op_game_from_open_to_play_again() {
    let app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let sides =
        [(Device(&device), json!({ "readyDeck": "humans" })), (Person(&pending), json!({ "random": true }))];
    let code = open(&app, sides[0].0, coop()).await;
    all_ready(&app, &code, &sides).await;
    let seen = view(&app, Device(&device), &code).await;
    assert_eq!(seen["yourPick"], json!({ "mode": "bo1", "readyDeck": "humans" }), "{seen}");
    assert_eq!(seen["seats"][0]["deck"], json!("humans"), "{seen}");
    let row = duos_row(&app, Device(&device), &code).await;
    assert_eq!((&row.a1, &row.a2), (&device.id, &pending.id));
    assert_eq!(row.options.decks.a1, lent("humans"));

    let served = serve(&app);
    let mut clients = Vec::new();
    for (who, _) in &sides {
        let live = fine(&app, *who, "GET", "/api/duos/live", Value::Null).await;
        assert_eq!(live["matchId"], json!(row.id));
        clients.push(takes_their_seat(&served, &row, *who).await);
    }
    // Nobody else's key opens it, and its replay is an account's.
    let stranger = guest_connects(&served, "/ws/duos", &guest(&app, 2).await.key).await;
    stranger.send_json(json!({ "type": "hello", "matchId": row.id })).await;
    assert_eq!(stranger.wait_closed(PROMPTLY).await, Some(WS_CLOSE.not_found));
    for (n, client) in clients.iter().enumerate() {
        gives_up(client, &format!("gg-{n}")).await;
        settle().await;
    }
    let over = q!(app, duos_matches_get(&row.id)).expect("the match");
    assert_eq!(over.result.expect("a result")["reason"], json!("concede"));
    let path = format!("/api/duos/matches/{}", row.id);
    for (who, _) in &sides {
        needs_an_account(&app, *who, "GET", &format!("{path}/replay"), Value::Null).await;
    }
    {
        let data = fake_lock(&app).await;
        let books = format!("{:?}", data.tables.economy);
        assert!(!books.contains(&device.id) && !books.contains(&pending.id), "{books}");
        assert!(data.tables.rated_games.is_empty() && data.tables.season_ranks.is_empty());
    }

    // Play again, once the terms are agreed to.
    fake_lock(&app).await.tables.terms_acceptances.retain(|row| row.profile_id != pending.id);
    let again = format!("{path}/again");
    let (status, answer) = ask(&app, Person(&pending), "POST", &again, json!({})).await;
    assert!(status == 403 && code_is(&answer, "consent_owed"), "{status} {answer}");
    agrees(&app, &pending.id).await;
    let offered = fine(&app, Person(&pending), "POST", &again, json!({})).await;
    assert!(offered["matchId"].is_null(), "{offered}");
    let next = fine(&app, Device(&device), "POST", &again, json!({})).await;
    assert_ne!(next["matchId"], json!(row.id));
    assert_eq!(fine(&app, Person(&pending), "GET", &again, Value::Null).await["matchId"], next["matchId"]);
    let next = q!(app, duos_matches_get(next["matchId"].as_str().expect("a new game"))).expect("the game");
    assert_eq!(next.options.decks.a1, lent("humans"), "the ready-made deck again");
}

#[tokio::test(start_paused = true)]
async fn r10637001_r10637003_visitors_and_people_play_a_2v2_and_an_early_end_pays_nobody() {
    let app = app_on(true, false).await;
    let [one, two] = [guest(&app, 1).await, guest(&app, 2).await];
    let [ada, bea] = [account(&app, 1, "Ada").await, account(&app, 2, "Bea").await];
    let sides = [
        (Device(&one), json!({ "random": true })),
        (Person(&ada), json!({ "readyDeck": "blitz" })),
        (Device(&two), json!({ "readyDeck": "humans" })),
        (Person(&bea), json!({ "random": true })),
    ];
    let code = open(&app, Device(&one), json!({ "format": "2v2" })).await;
    act(&app, Device(&two), &code, "enter", json!({})).await;
    // A visitor changes sides, and as the host moves the others.
    let role_of = async |id: &str| {
        let seen = view(&app, Device(&one), &code).await;
        let seats = seen["seats"].as_array().expect("seats").clone();
        let seat = seats.iter().find(|seat| seat["player"]["profileId"] == json!(id)).expect("a seat");
        seat["role"].as_str().expect("a role").to_string()
    };
    let before = role_of(&two.id).await;
    act(&app, Device(&two), &code, "team", json!({})).await;
    assert_ne!(role_of(&two.id).await, before);
    act(&app, Person(&ada), &code, "enter", json!({})).await;
    act(&app, Device(&one), &code, "move", json!({ "profileId": ada.id, "seat": "guest3" })).await;
    assert_eq!(role_of(&ada.id).await, "guest3");
    act(&app, Person(&bea), &code, "enter", json!({})).await;
    for (who, pick) in &sides {
        act(&app, *who, &code, "pick", pick.clone()).await;
    }
    for (who, _) in &sides {
        act(&app, *who, &code, "ready", json!({ "ready": true })).await;
    }
    let row = duos_row(&app, Device(&one), &code).await;
    let served = serve(&app);
    let mut clients = Vec::new();
    for (who, _) in &sides {
        clients.push(takes_their_seat(&served, &row, *who).await);
    }
    for (n, client) in clients.iter().enumerate() {
        gives_up(client, &format!("gg-{n}")).await;
        settle().await;
        if q!(app, duos_matches_get(&row.id)).expect("the match").ended_at.is_some() {
            break;
        }
    }
    let over = q!(app, duos_matches_get(&row.id)).expect("the match");
    assert_eq!(over.result.expect("a result")["reason"], json!("concede"));
    let books = format!("{:?}", fake_lock(&app).await.tables.economy);
    for id in [&one.id, &two.id, &ada.id, &bea.id] {
        assert!(!books.contains(id), "{id} was paid: {books}");
    }
}

#[tokio::test]
async fn r10637001_a_team_lobbys_pick_is_one_of_three_and_a_visitors_saved_deck_is_refused() {
    for settings in [coop(), json!({ "format": "2v2" })] {
        let app = app_on(true, false).await;
        let device = guest(&app, 1).await;
        let pending = seeded(&app, 1, "Pat", "pending").await;
        let ada = account(&app, 2, "Ada").await;
        for visitor in [Device(&device), Person(&pending)] {
            let code = open(&app, visitor, settings.clone()).await;
            let path = format!("{LOBBIES}/{code}/pick");
            for pick in [
                json!({ "deckId": uuid(6) }),
                json!({ "deckId": "not an id" }),
                json!({ "deckId": uuid(6), "readyDeck": "humans" }),
            ] {
                needs_an_account(&app, visitor, "POST", &path, pick).await;
            }
            assert!(view(&app, visitor, &code).await["yourPick"].is_null());
        }
        let code = open(&app, Person(&ada), settings).await;
        for pick in [
            json!({}),
            json!({ "readyDeck": "nobody" }),
            json!({ "readyDeck": "humans", "random": true }),
            json!({ "readyDeck": "humans", "deckId": uuid(6) }),
        ] {
            let path = format!("{LOBBIES}/{code}/pick");
            let (status, answer) = ask(&app, Person(&ada), "POST", &path, pick.clone()).await;
            assert!(status == 400 && code_is(&answer, "bad_request"), "{pick}: {status} {answer}");
        }
        act(&app, Person(&ada), &code, "pick", json!({ "readyDeck": "humans", "random": false })).await;
    }
}

#[tokio::test]
async fn r10637001_with_guest_play_off_every_lobby_refuses_a_visitor() {
    let app = app_with_jlards(false, false, true).await;
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let device = guest(&app, 1).await;
    for settings in [duel("random"), duel("jlards"), coop(), json!({ "format": "2v2" })] {
        needs_an_account(&app, Person(&pending), "POST", LOBBIES, settings.clone()).await;
        let (status, answer) = ask(&app, Device(&device), "POST", LOBBIES, settings).await;
        assert_eq!(status, 401, "{answer}");
    }
    let served = serve(&app);
    let client = guest_connects(&served, "/ws/duos", &device.key).await;
    assert_eq!(client.wait_closed(PROMPTLY).await, Some(WS_CLOSE.unauthorized));
}

#[tokio::test]
async fn r10419000_a_seated_visitor_can_still_leave_a_lobby_switched_to_conquest() {
    let app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    let code = both_ready(&app, [(Person(&ada), random()), (Device(&device), random())], "random").await;
    act(&app, Person(&ada), &code, "settings", json!({ "mode": "bo3" })).await;
    let seen = view(&app, Device(&device), &code).await;
    assert_eq!((&seen["you"], &seen["yourPick"]), (&json!("guest"), &Value::Null), "{seen}");
    let trio = json!({ "mode": "bo3", "trioId": uuid(5) });
    needs_an_account(&app, Device(&device), "POST", &format!("{LOBBIES}/{code}/pick"), trio).await;
    act(&app, Device(&device), &code, "leave", json!({})).await;
    assert!(view(&app, Person(&ada), &code).await["seats"][1]["player"].is_null());
}

#[tokio::test]
async fn r10419000_a_pending_person_who_owes_the_terms_is_asked_first() {
    let app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let pat = Person(&pending);
    let code = both_ready(&app, [(Device(&device), random()), (pat, random())], "random").await;
    let row = start(&app, Device(&device), &code).await;
    let other = open(&app, Device(&guest(&app, 2).await), duel("random")).await;
    fake_lock(&app).await.tables.terms_acceptances.retain(|row| row.profile_id != pending.id);

    let doors = [
        (LOBBIES.to_string(), duel("random")),
        (format!("{LOBBIES}/{other}/enter"), json!({})),
        (format!("/api/matches/{}/rematch", row.id), json!({ "stakes": 1 })),
    ];
    for (path, body) in &doors {
        let (status, answer) = ask(&app, pat, "POST", path, body.clone()).await;
        assert!(status == 403 && code_is(&answer, "consent_owed"), "{path}: {status} {answer}");
    }
    agrees(&app, &pending.id).await;
    // Past that check each door has its own answer about the game Pat is still in.
    let answers = ["already_in_match", "already_in_match", "match_not_finished"];
    for ((path, body), code) in doors.iter().zip(answers) {
        let (status, answer) = ask(&app, pat, "POST", path, body.clone()).await;
        assert!(code_is(&answer, code), "{path}: {status} {answer}");
    }
}

#[tokio::test]
async fn r10419000_a_full_cap_gives_the_start_back() {
    let app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    let code = both_ready(&app, [(Person(&ada), random()), (Device(&device), random())], "random").await;
    let seated = fill_every_place(&app);
    let path = format!("{LOBBIES}/{code}/start");
    let (status, answer) = ask(&app, Person(&ada), "POST", &path, json!({})).await;
    assert!(status == 503 && code_is(&answer, "unavailable"), "{status} {answer}");
    let seen = view(&app, Device(&device), &code).await;
    assert!(seen["startedAt"].is_null(), "{seen}");
    assert_eq!((&seen["seats"][0]["state"], &seen["seats"][1]["state"]), (&json!("ready"), &json!("ready")));

    frees(&app, &seated[0]);
    start(&app, Person(&ada), &code).await;
}

const PLACES_FULL: &str =
    "Guest places are full right now. Try again soon, or sign in to play with an account.";

#[tokio::test]
async fn r10639000_a_start_past_the_share_is_refused_and_given_back() {
    let app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    let code = both_ready(&app, [(Person(&ada), random()), (Device(&device), random())], "random").await;
    let seated = seat_visitors(&app, &network_of(&app, DEFAULT_TEST_IP), VISITORS_PER_NETWORK_IN_GAMES_MAX);
    let path = format!("{LOBBIES}/{code}/start");
    let (status, answer) = ask(&app, Person(&ada), "POST", &path, json!({})).await;
    assert!(status == 503 && code_is(&answer, "unavailable"), "{status} {answer}");
    assert_eq!(answer["error"]["message"], json!(PLACES_FULL));
    let seen = view(&app, Device(&device), &code).await;
    assert!(seen["startedAt"].is_null(), "{seen}");
    assert_eq!((&seen["seats"][0]["state"], &seen["seats"][1]["state"]), (&json!("ready"), &json!("ready")));

    // A server that has not heard from the guest since it started still seats them as a visitor.
    app.seats.forget_visitor(&device.id);
    frees(&app, &seated[0]);
    start(&app, Person(&ada), &code).await;
    let counted = VISITORS_PER_NETWORK_IN_GAMES_MAX - 1;
    for far in 1..DEVICE_ACCOUNTS_IN_GAMES_MAX / VISITORS_PER_NETWORK_IN_GAMES_MAX {
        seat_visitors(&app, &format!("far-{far}"), VISITORS_PER_NETWORK_IN_GAMES_MAX);
    }
    app.seats.hear_visitor("one-more", "new", now_ms());
    assert!(!app.seats.have_room_for(&["one-more"]), "{counted} on the network and the guest make its ten");
}

#[tokio::test(start_paused = true)]
async fn r10639000_a_rematch_past_the_share_is_refused() {
    let app = app_on(true, false).await;
    let [one, two] = [guest(&app, 1).await, guest(&app, 2).await];
    let sides = [(Device(&one), random()), (Device(&two), random())];
    let code = both_ready(&app, sides, "random").await;
    let row = start(&app, Device(&one), &code).await;
    let served = serve(&app);
    let loser = guest_connects(&served, "/ws/match", &one.key).await;
    sees_the_game(&loser).await;
    concedes(&app, &loser).await;

    let seated =
        seat_visitors(&app, &network_of(&app, DEFAULT_TEST_IP), VISITORS_PER_NETWORK_IN_GAMES_MAX - 1);
    let path = format!("/api/matches/{}/rematch", row.id);
    let offer = json!({ "stakes": 1 });
    fine(&app, Device(&one), "POST", &path, offer.clone()).await;
    let (status, answer) = ask(&app, Device(&two), "POST", &path, offer.clone()).await;
    assert_eq!((status, &answer["error"]["message"]), (503, &json!(PLACES_FULL)), "{answer}");

    frees(&app, &seated[0]);
    let made = fine(&app, Device(&two), "POST", &path, offer).await;
    assert!(made["matchId"].is_string(), "{made}");
}

#[tokio::test]
async fn r10419000_no_start_seats_a_visitor_while_guest_play_is_off() {
    let mut app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let [ada, bea] = [account(&app, 1, "Ada").await, account(&app, 2, "Bea").await];
    let code = both_ready(&app, [(Person(&ada), random()), (Device(&device), random())], "random").await;
    // As a server started again with the switch off finds the lobby.
    Arc::get_mut(&mut app).expect("no request is in flight").env.guest_play = false;
    let path = format!("{LOBBIES}/{code}/start");
    let (status, answer) = ask(&app, Person(&ada), "POST", &path, json!({})).await;
    assert_eq!((status, &answer["error"]["details"]["reason"]), (409, &json!("guest_play_off")), "{answer}");
    assert!(game_of(&app, &device.id).await.is_none());

    act(&app, Person(&ada), &code, "remove", json!({ "profileId": device.id })).await;
    act(&app, Person(&bea), &code, "enter", json!({})).await;
    act(&app, Person(&bea), &code, "pick", random()).await;
    act(&app, Person(&bea), &code, "ready", json!({ "ready": true })).await;
    start(&app, Person(&ada), &code).await;
}

#[tokio::test(start_paused = true)]
async fn r10419000_a_device_account_reconnects_within_the_grace() {
    let app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    let code = both_ready(&app, [(Device(&device), random()), (Person(&ada), random())], "random").await;
    let row = start(&app, Device(&device), &code).await;
    let (seat, other) =
        if row.players.0 == device.id { (PlayerId::P1, PlayerId::P2) } else { (PlayerId::P2, PlayerId::P1) };
    let served = serve(&app);
    let person = served.connect(&format!("/ws/match?matchId={}", row.id), &ada.token).await;
    let visitor = guest_connects(&served, "/ws/match", &device.key).await;
    sees_the_game(&person).await;
    sees_the_game(&visitor).await;
    let deadline = || app.matches.get(&row.id).expect("a live match").clocks().grace_deadline[seat];
    assert_eq!(deadline(), None);

    visitor.hang_up().await;
    drop(visitor);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let left = deadline().expect("the grace runs");
    assert!(left > now_ms(), "{left}");

    // The key is all the device has: it names no match.
    let back = guest_connects(&served, "/ws/match", &device.key).await;
    sees_the_game(&back).await;
    assert_eq!(deadline(), None, "back within the grace");

    for (from, sender, reader) in [(seat, &back, &person), (other, &person, &back)] {
        let emote = json!(deal_emote_hand(&row.seed, from)[0]);
        sender.send_json(json!({ "type": "emote", "emote": emote })).await;
        let heard = reader.wait_for(0, PROMPTLY, |frame| frame["type"] == "emote").await;
        let heard = heard.map(|(_, _, frame)| frame);
        assert_eq!(heard, Some(json!({ "type": "emote", "from": from, "emote": emote })));
    }
}

#[tokio::test(start_paused = true)]
async fn r10419001_two_visitors_rematch_a_lobby_game() {
    let app = app_on(true, false).await;
    let [one, two] = [guest(&app, 1).await, guest(&app, 2).await];
    let sides = [(Device(&one), ready("humans")), (Device(&two), ready("fortress"))];
    let code = both_ready(&app, sides, "bo1").await;
    let lobby_game = start(&app, Device(&one), &code).await;
    let again = rematched(&app, [&one, &two], &lobby_game).await;
    assert_eq!(deck_of(&again, &one.id), lent("humans"));
    assert_eq!(deck_of(&again, &two.id), lent("fortress"));

    // A Casual game's rematch is the same one.
    let app = app_on(true, false).await;
    let [one, two] = [guest(&app, 1).await, guest(&app, 2).await];
    for who in [&one, &two] {
        guest_queues(&app, who, ready("blitz")).await;
    }
    let casual = game_of(&app, &one.id).await.expect("the match");
    rematched(&app, [&one, &two], &casual).await;
}

/// Ends `row`, has both players ask for a rematch and answers its match.
async fn rematched(app: &Arc<App>, players: [&Guest; 2], row: &MatchRow) -> MatchRow {
    let served = serve(app);
    let loser = guest_connects(&served, "/ws/match", &players[0].key).await;
    sees_the_game(&loser).await;
    concedes(app, &loser).await;
    let path = format!("/api/matches/{}/rematch", row.id);
    let (status, answer) = as_guest(app, players[0], "POST", &path, json!({ "stakes": 2 })).await;
    assert!(code_is(&answer, "double_requires_ranked"), "{status} {answer}");
    let normal = json!({ "stakes": 1 });
    let offered = fine(app, Device(players[0]), "POST", &path, normal.clone()).await;
    assert!(offered["matchId"].is_null(), "{offered}");
    let seen = fine(app, Device(players[1]), "GET", &path, Value::Null).await;
    assert_eq!(seen["opponentOffer"], json!(1), "{seen}");
    let made = fine(app, Device(players[1]), "POST", &path, normal).await;
    let again = q!(app, matches_get(made["matchId"].as_str().expect("a match id"))).expect("the rematch");
    assert_eq!(again.ranked, Some(false));
    assert_eq!((&again.players.0, &again.players.1), (&row.players.1, &row.players.0), "the seats swap");
    again
}

#[tokio::test]
async fn r10419002_a_visitor_in_a_lobby_reads_as_online() {
    let app = app_on(true, false).await;
    let device = guest(&app, 1).await;
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let ada = account(&app, 2, "Ada").await;
    // The route that makes one records its agreement; the fixture does not.
    agrees(&app, &device.id).await;
    for visitor in [Device(&device), Person(&pending)] {
        let code = open(&app, visitor, duel("random")).await;
        let seen = view(&app, Person(&ada), &code).await;
        assert_eq!(seen["seats"][0]["player"]["status"], json!("online"), "{seen}");
    }

    let off = app_on(false, false).await;
    let pending = seeded(&off, 1, "Pat", "pending").await;
    fine(&off, Person(&pending), "GET", "/api/auth/me", Value::Null).await;
    assert!(q!(off, presence_last_seen(std::slice::from_ref(&pending.id))).is_empty());
}
