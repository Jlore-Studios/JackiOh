//! Battlegrounds with no account (#10421): the unranked queue (R10421000, R10421001), and what else a visitor
//! reaches (R10421003). A whole game of one is `tests/actor/battlegrounds.rs`'s.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_run::config::BG_SEATS_MAX;
use jackioh_server::app::{App, now_ms};
use jackioh_server::battlegrounds::queue::sweep;
use jackioh_server::battlegrounds::ranked_store::BgTicketRow;
use jackioh_server::battlegrounds::registry::registry;
use jackioh_server::battlegrounds::store::BgGameRow;
use jackioh_server::config::VISITORS_PER_NETWORK_IN_GAMES_MAX;
use jackioh_server::db::store::ProfileStatus;

use super::battlegrounds_ranked::{PAST_FALLBACK, app_with, bots, games, people, rate, waiting};
use super::casual::{Guest, agrees, as_guest, frees, guest, network_of, seat_visitors};
use crate::support::common::{api, api_expect, code_is, seeded};
use crate::support::deps::{DEFAULT_TEST_IP, TestAppOptions, add_user, test_app_with};
use crate::support::store::{Account, account, fake_lock, q};

const QUEUE: &str = "/api/battlegrounds/queue";
const LOBBIES: &str = "/api/battlegrounds/lobbies";

async fn open_app() -> Arc<App> {
    app_with(&[("BATTLEGROUNDS", "on"), ("LADDER_BOTS", "on"), ("GUEST_PLAY", "on")]).await
}

fn unranked() -> Value {
    json!({ "ranked": false })
}

/// The same store served with guest play off, as after a restart.
async fn switched_off(app: &App) -> Arc<App> {
    let env = ["BATTLEGROUNDS", "LADDER_BOTS"].map(|name| (name.to_string(), "on".to_string())).to_vec();
    test_app_with(TestAppOptions { env, db: Some(app.db.clone()), e2e: false, ..TestAppOptions::default() })
        .await
}

/// A ticket whose owner was heard from just now, and has waited `waited_ms`.
async fn ticket(app: &App, id: &str, ranked: bool, waited_ms: i64) {
    app.queue_presence.touch(id, now_ms());
    let row = BgTicketRow {
        id: format!("ticket-{id}"),
        profile_id: id.to_string(),
        rating: 1000.0,
        enqueued_at: now_ms() - waited_ms,
        ranked,
    };
    assert!(q!(app, battlegrounds_ticket_insert(&row)));
}

fn people_of(game: &BgGameRow) -> Vec<&str> {
    let mut ids: Vec<&str> = game.seats.iter().filter_map(|seat| seat.profile_id.as_deref()).collect();
    ids.sort_unstable();
    ids
}

fn sorted<'a>(ids: impl IntoIterator<Item = &'a String>) -> Vec<&'a str> {
    let mut ids: Vec<&str> = ids.into_iter().map(String::as_str).collect();
    ids.sort_unstable();
    ids
}

#[tokio::test(start_paused = true)]
async fn r10421000_the_unranked_queue_opens_only_with_both_switches_on() {
    for (battlegrounds, guest_play, unranked_is, ranked_is) in
        [("on", "on", 200, 200), ("on", "off", 503, 200), ("off", "on", 404, 404)]
    {
        let app = app_with(&[("BATTLEGROUNDS", battlegrounds), ("GUEST_PLAY", guest_play)]).await;
        let [ada, bea] = [account(&app, 1, "Ada").await, account(&app, 2, "Bea").await];
        let (status, body) = api(&app, "POST", QUEUE, &ada.token, unranked()).await;
        assert_eq!(status, unranked_is, "{battlegrounds} {guest_play}: {body}");
        // One that says nothing is ranked, as before there were two.
        let (status, body) = api(&app, "POST", QUEUE, &bea.token, json!({})).await;
        assert_eq!(status, ranked_is, "{battlegrounds} {guest_play}: {body}");
        let held = q!(app, battlegrounds_tickets());
        assert_eq!(held.iter().filter(|ticket| ticket.ranked).count(), usize::from(ranked_is == 200));
        assert_eq!(held.iter().filter(|ticket| !ticket.ranked).count(), usize::from(unranked_is == 200));
    }
    let app = open_app().await;
    let ada = account(&app, 1, "Ada").await;
    for ranked in [json!("no"), json!(0)] {
        let (status, body) = api(&app, "POST", QUEUE, &ada.token, json!({ "ranked": ranked })).await;
        assert_eq!(status, 400, "{body}");
    }
    api_expect(200, &app, "POST", QUEUE, &ada.token, unranked()).await;
    let (status, body) = api(&app, "POST", QUEUE, &ada.token, json!({ "ranked": true })).await;
    assert!(status == 409 && code_is(&body, "already_queued"), "one ticket across both: {body}");
}

#[tokio::test(start_paused = true)]
async fn r10421000_a_visitor_is_refused_ranked_and_a_pending_person_owes_consent_first() {
    let app = open_app().await;
    let guest = guest(&app, 1).await;
    let pat = seeded(&app, 2, "Pat", "pending").await;
    fake_lock(&app).await.tables.terms_acceptances.clear();
    for body in [json!({}), json!({ "ranked": true }), json!({ "ranked": null })] {
        let (status, answer) = as_guest(&app, &guest, "POST", QUEUE, body.clone()).await;
        assert!(status == 403 && code_is(&answer, "device_forbidden"), "{body}: {status} {answer}");
        let (status, answer) = api(&app, "POST", QUEUE, &pat.token, body.clone()).await;
        assert!(status == 403 && code_is(&answer, "account_pending"), "{body}: {status} {answer}");
    }
    let (status, answer) = api(&app, "POST", QUEUE, &pat.token, unranked()).await;
    assert!(status == 403 && code_is(&answer, "consent_owed"), "{status} {answer}");
    let (status, answer) = api(&app, "POST", LOBBIES, &pat.token, json!({})).await;
    assert!(status == 403 && code_is(&answer, "consent_owed"), "a lobby too: {status} {answer}");
    assert!(waiting(&app).await.is_empty());

    agrees(&app, &pat.id).await;
    api_expect(200, &app, "POST", QUEUE, &pat.token, unranked()).await;
    let (status, answer) = as_guest(&app, &guest, "POST", QUEUE, unranked()).await;
    assert_eq!((status, answer), (200, json!({ "matched": false, "gameId": null })));
    let (_, me) = as_guest(&app, &guest, "GET", "/api/auth/me", Value::Null).await;
    assert_eq!(me["battlegroundsQueued"], json!(true), "{me}");
    let left = as_guest(&app, &guest, "DELETE", QUEUE, json!({})).await;
    assert_eq!(left, (200, json!({ "cancelled": true })));
    assert_eq!(waiting(&app).await, std::slice::from_ref(&pat.id));
}

#[tokio::test(start_paused = true)]
async fn r10421000_guest_play_turned_off_empties_the_unranked_queue_alone() {
    let app = open_app().await;
    let guest = guest(&app, 1).await;
    let [ada, bea] = [account(&app, 2, "Ada").await, account(&app, 3, "Bea").await];
    let off = switched_off(&app).await;
    for (id, ranked) in [(&guest.id, false), (&ada.id, false), (&bea.id, true)] {
        ticket(&off, id, ranked, 0).await;
    }
    sweep(&off).await.expect("a sweep");
    assert_eq!(waiting(&off).await, std::slice::from_ref(&bea.id));
}

#[tokio::test(start_paused = true)]
async fn r10421001_the_longest_waits_start_whatever_their_ratings_and_never_with_a_ranked_ticket() {
    let app = open_app().await;
    let people = people(&app, 8).await;
    let [one, two] = [guest(&app, 1).await, guest(&app, 2).await];
    for (n, who) in (0..).zip(&people) {
        rate(&app, &who.id, 400.0 + 300.0 * f64::from(n), 9).await;
    }
    // A ranked ticket older than all of them makes no eighth.
    ticket(&app, &people[7].id, true, 9_000).await;
    ticket(&app, &one.id, false, 8_000).await;
    for (n, who) in (0..).zip(&people[..6]) {
        ticket(&app, &who.id, false, 7_000 - n).await;
    }
    sweep(&app).await.expect("a sweep");
    assert!(games(&app).await.is_empty(), "seven unranked and one ranked");

    ticket(&app, &people[6].id, false, 100).await;
    ticket(&app, &two.id, false, 200).await;
    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a game");
    assert!(!game.ranked && game.seats.iter().all(|seat| !seat.bot));
    let expected = sorted(people[..6].iter().map(|who| &who.id).chain([&one.id, &two.id]));
    assert_eq!(people_of(&game), expected, "the eight who waited longest");
    assert_eq!(waiting(&app).await, [people[7].id.clone(), people[6].id.clone()]);
}

#[tokio::test(start_paused = true)]
async fn r10421001_past_the_fallback_bots_take_the_empty_seats_unmarked() {
    let app = open_app().await;
    let ids = bots(&app, 30).await;
    for (n, id) in (0..).zip(&ids) {
        rate(&app, id, 600.0 + 40.0 * f64::from(n), 9).await;
    }
    let guest = guest(&app, 1).await;
    ticket(&app, &guest.id, false, 0).await;
    sweep(&app).await.expect("a sweep");
    assert!(games(&app).await.is_empty(), "not yet");
    fake_lock(&app).await.tables.battlegrounds.tickets[0].enqueued_at -= PAST_FALLBACK;
    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a game");
    assert!(!game.ranked);
    assert_eq!(people_of(&game), [guest.id.as_str()]);
    let state = registry(&app).get(&game.id).expect("its actor").state();
    assert!(state.seats.iter().all(|seat| !seat.says_bot), "as in ranked, nobody is told");
    let easiest: Vec<&String> = ids[..14].iter().collect();
    let seated: Vec<&String> = game.seats.iter().filter_map(|seat| seat.bot_profile_id.as_ref()).collect();
    assert_eq!(seated.len(), BG_SEATS_MAX - 1);
    assert!(seated.iter().all(|id| easiest.contains(id)), "only visitors: the lowest rated");

    // Beside someone with an account, bots near them; one overdue wait starts everyone who waits.
    let ada = account(&app, 2, "Ada").await;
    let late = super::casual::guest(&app, 3).await;
    fake_lock(&app).await.tables.battlegrounds.tickets.clear();
    ticket(&app, &ada.id, false, PAST_FALLBACK).await;
    ticket(&app, &late.id, false, 0).await;
    fake_lock(&app).await.tables.battlegrounds.tickets[0].rating = 1_760.0;
    sweep(&app).await.expect("a sweep");
    let game = games(&app).await.pop().expect("a second game");
    assert_eq!(people_of(&game), sorted([&ada.id, &late.id]));
    let near = |id: &String| ids.iter().position(|bot| bot == id).is_some_and(|n| n >= 14);
    assert!(game.seats.iter().filter_map(|seat| seat.bot_profile_id.as_ref()).all(near), "{game:?}");
}

#[tokio::test(start_paused = true)]
async fn r10421001_a_visitor_with_no_guest_place_holds_nobody_up() {
    let app = open_app().await;
    bots(&app, 14).await;
    let network = network_of(&app, DEFAULT_TEST_IP);
    let seated = seat_visitors(&app, &network, VISITORS_PER_NETWORK_IN_GAMES_MAX);
    let guest = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    let (status, body) = as_guest(&app, &guest, "POST", QUEUE, unranked()).await;
    assert_eq!(status, 200, "{body}");
    ticket(&app, &ada.id, false, 0).await;
    for ticket in &mut fake_lock(&app).await.tables.battlegrounds.tickets {
        ticket.enqueued_at -= PAST_FALLBACK;
    }
    sweep(&app).await.expect("a sweep");
    assert_eq!(people_of(&games(&app).await[0]), [ada.id.as_str()]);
    assert_eq!(waiting(&app).await, std::slice::from_ref(&guest.id), "it keeps its place");

    frees(&app, &seated[0]);
    sweep(&app).await.expect("a sweep");
    assert_eq!(people_of(&games(&app).await[1]), [guest.id.as_str()]);
    assert!(!app.seats.have_room_for(&["another"]) || app.seats.of(&guest.id).is_some());
}

async fn guest_acts(app: &Arc<App>, guest: &Guest, code: &str, verb: &str, body: Value) -> (u16, Value) {
    as_guest(app, guest, "POST", &format!("{LOBBIES}/{code}/{verb}"), body).await
}

async fn acts(app: &Arc<App>, who: &Account, code: &str, verb: &str, body: Value) -> (u16, Value) {
    api(app, "POST", &format!("{LOBBIES}/{code}/{verb}"), &who.token, body).await
}

#[tokio::test(start_paused = true)]
async fn r10421003_a_device_account_opens_enters_and_starts_a_custom_lobby_but_invites_nobody() {
    let app = open_app().await;
    let [host, other] = [guest(&app, 1).await, guest(&app, 2).await];
    let ada = account(&app, 1, "Ada").await;
    let (status, made) = as_guest(&app, &host, "POST", LOBBIES, json!({ "seats": 4 })).await;
    assert_eq!(status, 201, "{made}");
    let code = made["code"].as_str().expect("a code");
    let (_, mine) = as_guest(&app, &host, "GET", LOBBIES, Value::Null).await;
    assert_eq!(mine["lobby"], json!(code));
    assert_eq!(guest_acts(&app, &other, code, "join", Value::Null).await.0, 200);
    assert_eq!(acts(&app, &ada, code, "join", Value::Null).await.0, 200);
    let (status, seen) = as_guest(&app, &other, "GET", &format!("{LOBBIES}/{code}"), Value::Null).await;
    assert_eq!((status, &seen["you"], &seen["seats"][2]["username"]), (200, &json!(1), &json!(ada.name)));
    for (verb, body) in [
        ("move", json!({ "profileId": other.id, "seat": 3 })),
        ("settings", json!({ "pace": "fast" })),
        ("bot", json!({ "seat": 1, "strength": 2 })),
    ] {
        let (status, answer) = guest_acts(&app, &host, code, verb, body).await;
        assert_eq!(status, 204, "{verb}: {answer}");
    }
    let invite = json!({ "profileId": ada.id });
    let (status, answer) = guest_acts(&app, &host, code, "invite", invite).await;
    assert!(status == 403 && code_is(&answer, "device_forbidden"), "{status} {answer}");

    let ready = json!({ "ready": true });
    for guest in [&host, &other] {
        assert_eq!(guest_acts(&app, guest, code, "ready", ready.clone()).await.0, 204);
    }
    assert_eq!(acts(&app, &ada, code, "ready", ready.clone()).await.0, 204);

    // Its host an account's by then, the lobby waits while the switch is off: no socket would take a guest's key.
    let off = switched_off(&app).await;
    let (status, answer) = guest_acts(&off, &host, code, "start", Value::Null).await;
    assert_eq!(status, 401, "no key is read: {answer}");
    q!(app, profiles_set_status(&host.id, ProfileStatus::Active));

    let (status, answer) = guest_acts(&app, &host, code, "start", Value::Null).await;
    assert_eq!(status, 200, "{answer}");
    let path = format!("/api/battlegrounds/games/{}", answer["gameId"].as_str().expect("a game"));
    let (status, shown) = as_guest(&app, &other, "GET", &path, Value::Null).await;
    assert_eq!(status, 200, "{shown}");
    assert!(!games(&app).await[0].ranked);
}

#[tokio::test(start_paused = true)]
async fn r10421003_no_start_seats_a_visitor_while_guest_play_is_off() {
    let app = open_app().await;
    let ada = account(&app, 1, "Ada").await;
    let guest = guest(&app, 1).await;
    let made = api_expect(201, &app, "POST", LOBBIES, &ada.token, json!({ "seats": 2 })).await;
    let code = made["code"].as_str().expect("a code");
    assert_eq!(guest_acts(&app, &guest, code, "join", Value::Null).await.0, 200);
    let ready = json!({ "ready": true });
    assert_eq!(guest_acts(&app, &guest, code, "ready", ready.clone()).await.0, 204);
    assert_eq!(acts(&app, &ada, code, "ready", ready).await.0, 204);

    let off = switched_off(&app).await;
    let token = add_user(&off, "user-1", "user-1@example.test", true);
    let (status, answer) = api(&off, "POST", &format!("{LOBBIES}/{code}/start"), &token, Value::Null).await;
    assert!(status == 409 && code_is(&answer, "guest_play_off"), "{status} {answer}");
    assert!(games(&app).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r10421003_the_leaderboard_and_own_statistics_refuse_a_device_account() {
    let app = open_app().await;
    let guest = guest(&app, 1).await;
    for path in ["/api/battlegrounds/leaderboard", "/api/battlegrounds/me/stats"] {
        let (status, answer) = as_guest(&app, &guest, "GET", path, Value::Null).await;
        assert!(status == 403 && code_is(&answer, "device_forbidden"), "{path}: {status} {answer}");
    }
}
