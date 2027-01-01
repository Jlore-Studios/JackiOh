//! A private 1v1 lobby with a visitor in it (SPEC §9.5, #10419): a device account, or an account with no code
//! redeemed yet. Which lobbies one may open, enter and play, with what, its rematch and how it gets back into its
//! game. The lobby's own rules are `lobbies.rs`'s, Casual's `casual.rs`'s.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::{PlayerId, deal_emote_hand};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{DEVICE_ACCOUNTS_IN_GAMES_MAX, READY_DECKS, VISITORS_PER_NETWORK_IN_GAMES_MAX};
use jackioh_server::db::store::MatchRow;

use crate::actor::duos::{PROMPTLY, serve};
use crate::api::casual::{
    Guest, agrees, app_on, as_guest, concedes, fill_every_place, frees, game_of, guest, guest_connects,
    guest_queues, network_of, ready, seat_visitors, sees_the_game,
};
use crate::support::common::{api, code_is, seeded};
use crate::support::deps::DEFAULT_TEST_IP;
use crate::support::store::{Account, account, fake_lock, q, uuid};
use crate::support::test_app::{TestAppOptions, test_app_with};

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
async fn r10419000_co_op_2v2_conquest_and_jlards_need_an_account() {
    let app = test_app_with(TestAppOptions {
        env: ["GUEST_PLAY", "JLARDS"].map(|name| (name.to_string(), "on".to_string())).to_vec(),
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    let device = guest(&app, 1).await;
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let [ada, bea] = [account(&app, 2, "Ada").await, account(&app, 3, "Bea").await];
    let closed = [
        json!({ "format": "coop", "difficulty": "easy" }),
        json!({ "format": "2v2" }),
        duel("bo3"),
        duel("jlards"),
    ];
    let mut codes = Vec::new();
    for settings in &closed {
        codes.push(open(&app, Person(&ada), settings.clone()).await);
    }
    for visitor in [Device(&device), Person(&pending)] {
        for settings in &closed {
            needs_an_account(&app, visitor, "POST", LOBBIES, settings.clone()).await;
        }
        for code in &codes {
            needs_an_account(&app, visitor, "GET", &format!("{LOBBIES}/{code}"), Value::Null).await;
            needs_an_account(&app, visitor, "POST", &format!("{LOBBIES}/{code}/enter"), json!({})).await;
        }
        let own = open(&app, visitor, duel("bo1")).await;
        for mode in ["bo3", "jlards"] {
            let body = json!({ "mode": mode });
            needs_an_account(&app, visitor, "POST", &format!("{LOBBIES}/{own}/settings"), body).await;
        }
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
    let coop = json!({ "random": true, "difficulty": "easy" });
    let coop = fine(&app, Person(&ada), "POST", "/api/duos/rooms", coop).await;
    for held in [room, coop] {
        let path = format!("{LOBBIES}/{}", held["code"].as_str().expect("a room's code"));
        needs_an_account(&app, Device(&device), "GET", &path, Value::Null).await;
    }
    act(&app, Person(&bea), &codes[0], "enter", json!({})).await;
    for code in [codes[0].as_str(), "ZZZZZZ"] {
        let (status, answer) =
            ask(&app, Device(&device), "GET", &format!("{LOBBIES}/{code}"), Value::Null).await;
        assert!(status == 404 && code_is(&answer, "not_found"), "{code}: {status} {answer}");
    }
    let data = fake_lock(&app).await;
    let seated = |id: &str| data.tables.lobbies.iter().filter(|lobby| lobby.seats(id)).count();
    assert_eq!((seated(&device.id), seated(&pending.id)), (1, 1), "each in its own lobby alone");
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
