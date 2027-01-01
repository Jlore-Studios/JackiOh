//! Casual (SPEC §9.5, #10418): the queue with no rank on the line, open to people and to visitors (a device
//! account, or a signed-up account not active yet). Who may bring what, who meets whom, what a game leaves
//! behind, and the match socket a device key opens. The rules without a server are `crates/shared/tests/`'s
//! `bot_people.rs` and `bots_boundary.rs`.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::actor::ws_server::{WS_CLOSE, WS_SUBPROTOCOL};
use jackioh_server::api::crypto::hashes_for_pepper;
use jackioh_server::api::e2e::E2E_TURNSTILE_TOKEN;
use jackioh_server::api::queue::try_pair;
use jackioh_server::app::{App, SOCKET_PATHS, now_ms};
use jackioh_server::bot_api::token_hash;
use jackioh_server::config::{
    DEVICE_ACCOUNTS_IN_GAMES_MAX, MAX_FAIR_GAP, MIN_ACCOUNT_AGE_YEARS, READY_DECKS, TERMS_VERSION,
    VISITOR_NETWORK_KEEP_MS, VISITORS_PER_NETWORK_IN_GAMES_MAX,
};
use jackioh_server::db::store::{MatchRow, ProfileStatus, QueueMode, TermsSource, TicketStatus};
use jackioh_server::device_accounts::{WS_DEVICE_PROTOCOL_PREFIX, store::DeviceAccount};
use jackioh_server::seats::Seat;

use crate::actor::duos::{PROMPTLY, Served, WsClient, serve};
use crate::api::bot_people::{admit, bot_of, bot_queue, opt_in, relink, save_trio};
use crate::api::bots::{BotSpec, give_trio, new_bot, pass, past_any_fallback};
use crate::support::common::{api, api_expect, code_is, seeded};
use crate::support::deps::{DEFAULT_TEST_IP, json_request, send};
use crate::support::store::{Account, account, fake_lock, q, uuid};
use crate::support::test_app::{TestAppOptions, test_app_with};
use crate::support::turnstile::with_fixture_check;

const QUEUE: &str = "/api/queue";

pub(crate) async fn app_on(guest_play: bool, bot_api: bool) -> Arc<App> {
    app_with_jlards(guest_play, bot_api, false).await
}

pub(crate) async fn app_with_jlards(guest_play: bool, bot_api: bool, jlards: bool) -> Arc<App> {
    let on = |name: &str, on: bool| (name.to_string(), if on { "on" } else { "off" }.to_string());
    let mut app = test_app_with(TestAppOptions {
        env: vec![
            on("GUEST_PLAY", guest_play),
            on("LADDER_BOTS", true),
            on("BATTLEGROUNDS", true),
            on("JLARDS", jlards),
        ],
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    Arc::get_mut(&mut app).expect("the test app has no second handle yet").bot_api_live = bot_api;
    app
}

/// Guest play with Jlore Jlards closed, which end-to-end mode always opens (R10375003).
pub(crate) async fn app_without_jlards() -> Arc<App> {
    let mut app = app_on(true, false).await;
    Arc::get_mut(&mut app).expect("the test app has no second handle yet").env.e2e = false;
    app
}

async fn casual_app() -> Arc<App> {
    app_on(true, true).await
}

pub(crate) struct Guest {
    pub(crate) id: String,
    pub(crate) key: String,
}

/// A device account as its route stores one; `device_accounts.rs` has the route.
pub(crate) async fn guest(app: &App, n: u32) -> Guest {
    let (id, key) = (uuid(9_000 + n), format!("jkd_{n}"));
    let account = DeviceAccount {
        profile_id: id.clone(),
        key_hash: token_hash(&key),
        created_at: now_ms(),
        last_used_at: now_ms(),
    };
    q!(app, device_accounts_create(&account));
    Guest { id, key }
}

pub(crate) async fn as_guest(
    app: &Arc<App>,
    guest: &Guest,
    method: &str,
    path: &str,
    body: Value,
) -> (u16, Value) {
    as_guest_from(app, guest, DEFAULT_TEST_IP, method, path, body).await
}

pub(crate) async fn as_guest_from(
    app: &Arc<App>,
    guest: &Guest,
    ip: &str,
    method: &str,
    path: &str,
    body: Value,
) -> (u16, Value) {
    let mut request = json_request(method, path, &body, None, Some(ip));
    let header = format!("Device {}", guest.key).parse().expect("a header");
    request.headers_mut().insert("authorization", header);
    let (status, _, body) = send(app, request).await;
    (status, body)
}

fn random() -> Value {
    json!({ "mode": "random", "ranked": false })
}

pub(crate) fn ready(id: &str) -> Value {
    json!({ "mode": "bo1", "readyDeck": id, "ranked": false })
}

pub(crate) async fn guest_queues(app: &Arc<App>, guest: &Guest, body: Value) -> Value {
    let (status, body) = as_guest(app, guest, "POST", QUEUE, body).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn queues(app: &Arc<App>, who: &Account, body: Value) -> Value {
    api_expect(200, app, "POST", QUEUE, &who.token, body).await
}

/// `who`'s open ticket has waited `ms` longer than it has.
async fn waited(app: &App, who: &str, ms: i64) {
    let mut data = fake_lock(app).await;
    let mut open = data.tables.tickets.iter_mut();
    let ticket = open.find(|ticket| ticket.profile_id == who && ticket.status == TicketStatus::Open);
    ticket.expect("an open ticket").enqueued_at -= ms;
}

async fn rate(app: &App, who: &str, rating: f64) {
    let mut data = fake_lock(app).await;
    let profile = data.tables.profiles.iter_mut().find(|row| row.id == who).expect("the profile");
    (profile.rating, profile.random_rating) = (rating, rating);
}

pub(crate) async fn game_of(app: &App, who: &str) -> Option<MatchRow> {
    let data = fake_lock(app).await;
    data.tables.matches.iter().find(|row| row.players.0 == who || row.players.1 == who).cloned()
}

/// Whom `who` was seated against, in an unranked game.
async fn met(app: &App, who: &str) -> Option<String> {
    let row = game_of(app, who).await?;
    assert_eq!(row.ranked, Some(false), "a Casual game is unranked");
    Some(if row.players.0 == who { row.players.1 } else { row.players.0 })
}

async fn waits(app: &App, who: &str) -> bool {
    q!(app, tickets_open_for_profile(who)).is_some()
}

async fn sweep(app: &Arc<App>) -> usize {
    let report = try_pair(app).await.expect("a sweep");
    assert!(report.failed.is_empty(), "no start failed");
    report.made
}

pub(crate) async fn agrees(app: &App, who: &str) {
    q!(app, consent_record_age(who, MIN_ACCOUNT_AGE_YEARS, now_ms()));
    q!(app, consent_record_terms(who, TERMS_VERSION, TermsSource::Signup, now_ms()));
}

pub(crate) fn device_offer(key: &str) -> String {
    use base64::Engine as _;
    let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(key);
    format!("{WS_DEVICE_PROTOCOL_PREFIX}{encoded}")
}

pub(crate) async fn guest_connects(served: &Served, path: &str, key: &str) -> WsClient {
    let (client, echoed) = served.connect_offering(path, &[WS_SUBPROTOCOL, &device_offer(key)]).await;
    assert_eq!(echoed.as_deref(), Some(WS_SUBPROTOCOL), "the key is never echoed");
    client
}

pub(crate) async fn sees_the_game(client: &WsClient) {
    let seen = client.wait_for(0, PROMPTLY, |frame| frame["type"] == "view").await;
    assert!(seen.is_some(), "{:?}", client.frames());
}

pub(crate) async fn concedes(app: &App, client: &WsClient) {
    client.send_json(json!({ "type": "action", "action": { "type": "concede", "nonce": "gg" } })).await;
    for _ in 0..200 {
        if !fake_lock(app).await.tables.results.is_empty() {
            return;
        }
        pass(10).await;
    }
    panic!("no result: {:?}", client.frames());
}

#[tokio::test]
async fn r10418000_casual_is_open_with_guest_play_and_no_bot_api() {
    for (guest_play, bot_api, open) in
        [(true, false, 200), (false, true, 200), (true, true, 200), (false, false, 503)]
    {
        let app = app_on(guest_play, bot_api).await;
        let ada = account(&app, 1, "Ada").await;
        let (status, body) = api(&app, "POST", QUEUE, &ada.token, random()).await;
        assert_eq!(status, open, "guest play {guest_play}, bot API {bot_api}: {body}");
        assert_eq!(waits(&app, &ada.id).await, open == 200);
    }
}

#[tokio::test]
async fn r10420004_the_account_read_says_whether_guest_play_is_on() {
    for (guest_play, bot_api) in [(true, false), (false, true)] {
        let app = app_on(guest_play, bot_api).await;
        let ada = account(&app, 1, "Ada").await;
        let (status, me) = api(&app, "GET", "/api/auth/me", &ada.token, json!({})).await;
        assert_eq!((status, &me["guestPlay"]), (200, &json!(guest_play)), "{me}");
    }
}

#[tokio::test]
async fn r10418000_a_visitor_is_refused_ranked_conquest_and_a_saved_deck() {
    let app = casual_app().await;
    let guest = guest(&app, 1).await;
    let pending = seeded(&app, 2, "Pat", "pending").await;
    let refused = [
        json!({}),
        json!({ "mode": "random" }),
        json!({ "mode": "random", "ranked": true }),
        json!({ "mode": "bo1", "readyDeck": "humans" }),
        json!({ "mode": "bo3", "trioId": uuid(5), "ranked": false }),
        json!({ "mode": "jlards" }),
        json!({ "mode": "bo1", "deckId": uuid(6), "ranked": false }),
        json!({ "mode": "bo1", "deckId": uuid(6), "readyDeck": "humans", "ranked": false }),
    ];
    for body in refused {
        let (status, answer) = as_guest(&app, &guest, "POST", QUEUE, body.clone()).await;
        assert!(status == 403 && code_is(&answer, "device_forbidden"), "{body}: {status} {answer}");
        let (status, answer) = api(&app, "POST", QUEUE, &pending.token, body.clone()).await;
        assert!(status == 403 && code_is(&answer, "account_pending"), "{body}: {status} {answer}");
    }
    assert!(!waits(&app, &guest.id).await && !waits(&app, &pending.id).await);

    // Either may join what is left, and leave it.
    for body in [random(), ready("blitz")] {
        guest_queues(&app, &guest, body.clone()).await;
        let (status, left) = as_guest(&app, &guest, "DELETE", QUEUE, json!({})).await;
        assert_eq!((status, &left["cancelled"]), (200, &json!(true)), "{left}");
        queues(&app, &pending, body).await;
        let left = api_expect(200, &app, "DELETE", QUEUE, &pending.token, json!({})).await;
        assert_eq!(left["cancelled"], json!(true));
    }

    // While the switch is off the gate is the one a pending account always met.
    let off = app_on(false, true).await;
    let pending = seeded(&off, 2, "Pat", "pending").await;
    let (status, answer) = api(&off, "POST", QUEUE, &pending.token, random()).await;
    assert!(status == 403 && code_is(&answer, "account_pending"), "{status} {answer}");
}

#[tokio::test(start_paused = true)]
async fn r10637000_visitors_play_casual_jlards_and_nothing_of_theirs_moves() {
    let jlards = || json!({ "mode": "jlards", "ranked": false });
    let app = app_with_jlards(true, false, true).await;
    let guest = guest(&app, 1).await;
    let pending = seeded(&app, 2, "Pat", "pending").await;
    guest_queues(&app, &guest, jlards()).await;
    queues(&app, &pending, jlards()).await;
    assert_eq!(met(&app, &guest.id).await, Some(pending.id.clone()));
    let row = game_of(&app, &guest.id).await.expect("the match");

    let served = serve(&app);
    let client = guest_connects(&served, &format!("/ws/match?matchId={}", row.id), &guest.key).await;
    sees_the_game(&client).await;
    concedes(&app, &client).await;
    let result = q!(app, results_get_by_match(&row.id)).expect("a result");
    assert_eq!(result.winner_profile_id.as_deref(), Some(pending.id.as_str()));
    assert_eq!(result.rating_before, result.rating_after);
    {
        let data = fake_lock(&app).await;
        assert!(data.tables.rated_games.is_empty() && data.tables.season_ranks.is_empty());
        let books = format!("{:?}", data.tables.economy);
        assert!(!books.contains(&guest.id) && !books.contains(&pending.id), "{books}");
    }

    // Ranked Jlards needs an account while the mode is open too, and a closed mode is an unknown one.
    for body in [json!({ "mode": "jlards" }), json!({ "mode": "jlards", "ranked": true })] {
        let (status, answer) = as_guest(&app, &guest, "POST", QUEUE, body.clone()).await;
        assert!(status == 403 && code_is(&answer, "device_forbidden"), "{body}: {status} {answer}");
    }
    let closed = app_without_jlards().await;
    let guest = self::guest(&closed, 1).await;
    let (status, answer) = as_guest(&closed, &guest, "POST", QUEUE, jlards()).await;
    assert!(status == 400 && code_is(&answer, "bad_request"), "{status} {answer}");
}

#[tokio::test]
async fn r10418000_a_pending_person_who_owes_the_age_check_or_terms_is_refused() {
    let app = casual_app().await;
    // Each is seeded with both; the first owes both, the others one.
    let [nothing, aged, agreed] = [
        seeded(&app, 1, "Nil", "pending").await,
        seeded(&app, 2, "Age", "pending").await,
        seeded(&app, 3, "Ter", "pending").await,
    ];
    {
        let mut data = fake_lock(&app).await;
        data.tables.age_checks.retain(|row| row.profile_id == aged.id);
        data.tables.terms_acceptances.retain(|row| row.profile_id == agreed.id);
    }
    for owing in [&nothing, &aged, &agreed] {
        let (status, body) = api(&app, "POST", QUEUE, &owing.token, random()).await;
        assert!(status == 403 && code_is(&body, "consent_owed"), "{}: {status} {body}", owing.name);
        assert!(!waits(&app, &owing.id).await);
        agrees(&app, &owing.id).await;
        queues(&app, owing, random()).await;
        api_expect(200, &app, "DELETE", QUEUE, &owing.token, json!({})).await;
    }
}

#[tokio::test]
async fn r10418000_every_ready_made_deck_is_legal_and_ranked_takes_none() {
    let app = casual_app().await;
    let guest = guest(&app, 1).await;
    // An account that owns no card may still bring one.
    let ada = account(&app, 2, "Ada").await;
    for (id, cards) in READY_DECKS {
        guest_queues(&app, &guest, ready(id)).await;
        let ticket = q!(app, tickets_open_for_profile(&guest.id)).expect("a ticket");
        assert_eq!(ticket.deck, *cards, "{id}");
        as_guest(&app, &guest, "DELETE", QUEUE, json!({})).await;
        queues(&app, &ada, ready(id)).await;
        api_expect(200, &app, "DELETE", QUEUE, &ada.token, json!({})).await;
    }

    let refused = [
        (json!({ "mode": "bo1", "readyDeck": "humans", "ranked": true }), "only for Casual"),
        (json!({ "mode": "bo1", "readyDeck": "humans" }), "only for Casual"),
        (json!({ "mode": "bo1", "readyDeck": "nobody", "ranked": false }), "id of a ready-made deck"),
        (json!({ "mode": "bo1", "readyDeck": 1, "ranked": false }), "id of a ready-made deck"),
        (json!({ "mode": "bo1", "readyDeck": "humans", "deckId": uuid(6), "ranked": false }), "not both"),
        (json!({ "mode": "bo1", "readyDeck": "humans", "format": "Core", "ranked": false }), "format"),
    ];
    for (body, why) in refused {
        let (status, answer) = api(&app, "POST", QUEUE, &ada.token, body.clone()).await;
        assert_eq!(status, 400, "{body}: {answer}");
        assert!(
            answer["error"]["message"].as_str().is_some_and(|said| said.contains(why)),
            "{body}: {answer}"
        );
    }
    let (status, answer) = api(&app, "POST", "/api/rooms", &ada.token, ready("humans")).await;
    assert_eq!(status, 400, "a room takes none: {answer}");
}

#[tokio::test]
async fn r10418001_casual_pairs_the_longest_wait_whatever_the_rating() {
    let app = casual_app().await;
    let far = MAX_FAIR_GAP as f64 * 3.0;
    let [old, young, near] =
        [account(&app, 1, "Old").await, account(&app, 2, "Young").await, account(&app, 3, "Near").await];
    for (who, rating) in [(&old, 1000.0), (&young, 1000.0 + far), (&near, 1000.0)] {
        rate(&app, &who.id, rating).await;
    }
    queues(&app, &old, random()).await;
    queues(&app, &young, ready("humans")).await;
    assert!(waits(&app, &old.id).await && waits(&app, &young.id).await, "never across modes");
    waited(&app, &old.id, 9_000).await;
    waited(&app, &young.id, 5_000).await;
    // Both wait for one mode as the third joins it: the two who waited longest meet, though the third is nearer
    // in rating to the first.
    for ticket in &mut fake_lock(&app).await.tables.tickets {
        (ticket.mode, ticket.deck) = (QueueMode::Random, Vec::new());
    }
    queues(&app, &near, random()).await;
    assert_eq!(met(&app, &old.id).await, Some(young.id.clone()));
    assert!(waits(&app, &near.id).await);
    // A device account is a person like any other here, its made-up rating read by nobody.
    let guest = guest(&app, 1).await;
    rate(&app, &guest.id, 1000.0 + far).await;
    guest_queues(&app, &guest, random()).await;
    assert_eq!(met(&app, &guest.id).await, Some(near.id.clone()));

    // Ranked still refuses the gap.
    let [one, other] = [account(&app, 7, "One").await, account(&app, 8, "Other").await];
    rate(&app, &one.id, 1000.0).await;
    rate(&app, &other.id, 1000.0 + far).await;
    for who in [&one, &other] {
        queues(&app, who, json!({ "mode": "random" })).await;
    }
    assert!(waits(&app, &one.id).await && waits(&app, &other.id).await);
}

#[tokio::test]
async fn r10418001_a_device_account_never_meets_a_bot_token() {
    let app = casual_app().await;
    let bot = bot_of(&app, account(&app, 1, "Owner").await).await;
    admit(&app, &bot).await;
    let guest = guest(&app, 1).await;
    let pending = seeded(&app, 2, "Pat", "pending").await;
    // No route gives a visitor the setting, so the store is told it is on.
    let ada = account(&app, 3, "Ada").await;
    opt_in(&app, &ada, true).await;
    {
        let mut data = fake_lock(&app).await;
        let held = data.tables.player_settings.iter().find(|row| row.profile_id == ada.id);
        let held = held.expect("the settings").clone();
        for visitor in [&guest.id, &pending.id] {
            let mut row = held.clone();
            row.profile_id = visitor.clone();
            data.tables.player_settings.push(row);
        }
    }
    assert_eq!(bot_queue(&app, &bot, "casual").await.0, 200);
    relink(&app, &bot.owner.id, "ip-elsewhere").await;

    guest_queues(&app, &guest, random()).await;
    assert_eq!(sweep(&app).await, 0);
    assert!(waits(&app, &guest.id).await && waits(&app, &bot.owner.id).await);
    // Another visitor is met at once, so only the token kept the first waiting.
    queues(&app, &pending, random()).await;
    assert_eq!(met(&app, &guest.id).await, Some(pending.id.clone()));
    assert!(waits(&app, &bot.owner.id).await);
    // And a person who turned the setting on meets the token.
    queues(&app, &ada, random()).await;
    assert_eq!(met(&app, &ada.id).await, Some(bot.owner.id.clone()));
}

#[tokio::test(start_paused = true)]
async fn r10418001_a_casual_ticket_past_its_fallback_meets_an_ai_opponent() {
    let app = casual_app().await;
    let easy = new_bot(&app, BotSpec::rated(700.0)).await;
    let middling = new_bot(&app, BotSpec::rated(1500.0)).await;
    let strong = new_bot(&app, BotSpec::rated(2000.0)).await;
    give_trio(&app, &strong).await;
    let guest = guest(&app, 1).await;
    let ada = account(&app, 2, "Ada").await;
    let cy = account(&app, 3, "Cy").await;
    rate(&app, &ada.id, 1500.0).await;
    // Rated as the middling bot is, which a visitor's ticket must not read.
    rate(&app, &guest.id, 1500.0).await;

    guest_queues(&app, &guest, ready("fortress")).await;
    queues(&app, &ada, random()).await;
    assert_eq!(sweep(&app).await, 0, "a bot comes only past the fallback");
    waited(&app, &guest.id, past_any_fallback()).await;
    waited(&app, &ada.id, past_any_fallback()).await;
    assert_eq!(sweep(&app).await, 2);
    assert_eq!(met(&app, &guest.id).await, Some(easy.clone()), "the lowest rated");
    assert_eq!(met(&app, &ada.id).await, Some(middling.clone()), "the nearest in rating");

    // Conquest falls back to a series, unranked too.
    jackioh_server::api::collection::grant_entire_catalog(&app, &cy.id, None).await.expect("the cards");
    let trio = save_trio(&app, &cy.id, 1).await;
    queues(&app, &cy, json!({ "mode": "bo3", "trioId": trio, "ranked": false })).await;
    waited(&app, &cy.id, past_any_fallback()).await;
    assert_eq!(sweep(&app).await, 1);
    let series = fake_lock(&app).await.tables.series[0].clone();
    assert_eq!(series.ranked, Some(false));
    assert!([&series.sides.0.profile_id, &series.sides.1.profile_id].contains(&&strong));

    // The result moves neither side, and the bot stays for a rematch as it does after a ranked game (R1452).
    let ratings = fake_lock(&app).await.tables.bots.clone();
    let row = game_of(&app, &ada.id).await.expect("the match");
    let served = serve(&app);
    let client = served.connect(&format!("/ws/match?matchId={}", row.id), &ada.token).await;
    sees_the_game(&client).await;
    concedes(&app, &client).await;
    assert_eq!(fake_lock(&app).await.tables.bots, ratings);
    assert!(fake_lock(&app).await.tables.rated_games.is_empty());
    let rematch = format!("/api/matches/{}/rematch", row.id);
    let here = api_expect(200, &app, "GET", &rematch, &ada.token, Value::Null).await;
    assert_eq!(here["opponentHere"], json!(true), "{here}");
    // And it is listed as a person would be.
    let recent = api_expect(200, &app, "GET", "/api/friends/recent", &ada.token, Value::Null).await;
    assert_eq!(recent["recent"][0]["profileId"], json!(middling), "{recent}");
}

#[tokio::test(start_paused = true)]
async fn r10418001_no_ai_opponent_in_casual_while_guest_play_is_off() {
    let app = app_on(false, true).await;
    new_bot(&app, BotSpec::rated(1000.0)).await;
    let ada = account(&app, 1, "Ada").await;
    let bea = account(&app, 2, "Bea").await;
    queues(&app, &ada, random()).await;
    waited(&app, &ada.id, past_any_fallback()).await;
    assert_eq!(sweep(&app).await, 0);
    assert!(waits(&app, &ada.id).await);
    queues(&app, &bea, json!({ "mode": "random" })).await;
    waited(&app, &bea.id, past_any_fallback()).await;
    assert_eq!(sweep(&app).await, 1, "ranked has its own");

    // A guest's ticket left from before the switch went off is cancelled, not seated: no socket takes the key.
    let guest = guest(&app, 1).await;
    let mut left = q!(app, tickets_open_for_profile(&ada.id)).expect("the ticket");
    let of_the_guest = uuid(77);
    (left.id, left.profile_id) = (of_the_guest.clone(), guest.id.clone());
    q!(app, tickets_insert(&left));
    {
        let mut data = fake_lock(&app).await;
        let mut terms = data.tables.queue_ticket_terms[0].clone();
        terms.ticket_id = of_the_guest.clone();
        data.tables.queue_ticket_terms.push(terms);
    }
    app.queue_presence.touch(&guest.id, now_ms());
    assert_eq!(sweep(&app).await, 0);
    let ticket = q!(app, tickets_get(&of_the_guest)).expect("the ticket");
    assert_eq!(ticket.status, TicketStatus::Canceled);
    assert!(waits(&app, &ada.id).await, "and the person keeps theirs");
}

#[tokio::test]
async fn r10418000_guest_play_turned_off_ends_a_waiting_visitors_ticket_and_keeps_a_persons() {
    let mut app = app_on(true, false).await;
    let guest = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    guest_queues(&app, &guest, ready("humans")).await;
    queues(&app, &ada, random()).await;
    assert!(waits(&app, &guest.id).await && waits(&app, &ada.id).await);
    // As a server started again with the switch off finds the queue.
    Arc::get_mut(&mut app).expect("no request is in flight").env.guest_play = false;
    assert_eq!(sweep(&app).await, 0);
    assert!(!waits(&app, &guest.id).await, "no socket would take the key");
    assert!(waits(&app, &ada.id).await, "Casual is closed, and nothing ends a person's wait in it");
}

#[tokio::test]
async fn r10418001_a_full_cap_leaves_the_device_account_waiting_and_the_person_queued() {
    let app = casual_app().await;
    let seated = fill_every_place(&app);
    let guest = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    guest_queues(&app, &guest, random()).await;
    queues(&app, &ada, random()).await;
    assert!(waits(&app, &guest.id).await && waits(&app, &ada.id).await, "neither lost their place");

    frees(&app, &seated[0]);
    assert_eq!(sweep(&app).await, 1);
    assert_eq!(met(&app, &guest.id).await, Some(ada.id.clone()));
}

/// The network the server hashes `ip` to.
pub(crate) fn network_of(app: &App, ip: &str) -> String {
    hashes_for_pepper(&app.env.code_pepper).ip(ip)
}

/// Seats `count` visitors of `network`, each in a game of its own that is in the ledger alone; their ids.
pub(crate) fn seat_visitors(app: &App, network: &str, count: usize) -> Vec<String> {
    let ids: Vec<String> = (0..count).map(|n| format!("seated-{network}-{n}")).collect();
    for id in &ids {
        app.seats.hear_visitor(id, network, now_ms());
        app.seats.reserve(&[id], Seat::Match(format!("m-{id}"))).expect("a seat").commit();
    }
    ids
}

/// Every guest place taken, by networks nobody else here is on.
pub(crate) fn fill_every_place(app: &App) -> Vec<String> {
    let mut left = DEVICE_ACCOUNTS_IN_GAMES_MAX;
    let mut seated = Vec::new();
    while left > 0 {
        let count = left.min(VISITORS_PER_NETWORK_IN_GAMES_MAX);
        seated.extend(seat_visitors(app, &format!("far-{left}"), count));
        left -= count;
    }
    seated
}

pub(crate) fn frees(app: &App, id: &str) {
    app.seats.release(id, &Seat::Match(format!("m-{id}")));
}

const ELSEWHERE: &str = "198.51.100.9";

async fn guest_queues_from(app: &Arc<App>, guest: &Guest, ip: &str) {
    let (status, body) = as_guest_from(app, guest, ip, "POST", QUEUE, random()).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test(start_paused = true)]
async fn r10639000_a_network_at_its_share_waits_and_holds_nobody_up() {
    let app = casual_app().await;
    new_bot(&app, BotSpec::rated(1000.0)).await;
    let seated = seat_visitors(&app, &network_of(&app, DEFAULT_TEST_IP), VISITORS_PER_NETWORK_IN_GAMES_MAX);
    let [oldest, away] = [guest(&app, 1).await, guest(&app, 2).await];
    let ada = account(&app, 1, "Ada").await;
    guest_queues(&app, &oldest, random()).await;
    pass(10).await;
    queues(&app, &ada, random()).await;
    assert!(waits(&app, &oldest.id).await && waits(&app, &ada.id).await, "neither lost their place");

    // The ones behind it meet, and it gets no AI opponent either.
    guest_queues_from(&app, &away, ELSEWHERE).await;
    assert_eq!(met(&app, &away.id).await, Some(ada.id.clone()));
    waited(&app, &oldest.id, past_any_fallback()).await;
    assert_eq!(sweep(&app).await, 0);
    assert!(waits(&app, &oldest.id).await);

    frees(&app, &seated[0]);
    assert_eq!(sweep(&app).await, 1, "the last place of its network");
    assert!(game_of(&app, &oldest.id).await.is_some());
}

#[tokio::test(start_paused = true)]
async fn r10639000_a_pending_account_is_counted_and_an_active_one_is_not() {
    let app = with_fixture_check(casual_app().await);
    seat_visitors(&app, &network_of(&app, DEFAULT_TEST_IP), VISITORS_PER_NETWORK_IN_GAMES_MAX - 1);
    let pat = seeded(&app, 1, "Pat", "pending").await;
    agrees(&app, &pat.id).await;
    let guest = guest(&app, 1).await;
    let people = [account(&app, 2, "Ada").await, account(&app, 3, "Bea").await, account(&app, 4, "Cy").await];

    // Pat takes the network's last place, so the guest waits, and two people on that network do not.
    queues(&app, &pat, random()).await;
    queues(&app, &people[0], random()).await;
    assert_eq!(met(&app, &pat.id).await, Some(people[0].id.clone()));
    guest_queues(&app, &guest, random()).await;
    queues(&app, &people[1], random()).await;
    assert!(waits(&app, &guest.id).await && waits(&app, &people[1].id).await);
    queues(&app, &people[2], random()).await;
    assert_eq!(met(&app, &people[1].id).await, Some(people[2].id.clone()));

    // Pat's account becomes active in the middle of the game, which frees the place.
    let body = json!({ "turnstileToken": E2E_TURNSTILE_TOKEN });
    api_expect(200, &app, "POST", "/api/account/activate", &pat.token, body).await;
    assert!(app.seats.of(&pat.id).is_some(), "still in the game");
    let dee = account(&app, 5, "Dee").await;
    queues(&app, &dee, random()).await;
    assert_eq!(met(&app, &guest.id).await, Some(dee.id.clone()));

    // An account activated while a request of its own named it a visitor is held out by nothing either.
    let [eve, flo] = [account(&app, 6, "Eve").await, account(&app, 7, "Flo").await];
    app.seats.hear_visitor(&eve.id, &network_of(&app, DEFAULT_TEST_IP), now_ms());
    assert!(!app.seats.have_room_for(&[&eve.id]));
    queues(&app, &eve, random()).await;
    queues(&app, &flo, random()).await;
    assert_eq!(met(&app, &eve.id).await, Some(flo.id.clone()));
}

#[tokio::test(start_paused = true)]
async fn r10639000_a_restart_counts_each_networks_places_again() {
    let app = casual_app().await;
    let pat = seeded(&app, 1, "Pat", "pending").await;
    agrees(&app, &pat.id).await;
    queues(&app, &pat, random()).await;
    for n in 1..VISITORS_PER_NETWORK_IN_GAMES_MAX as u32 {
        guest_queues(&app, &guest(&app, n).await, random()).await;
    }
    let kept = fake_lock(&app).await.tables.guest_places.clone();
    assert_eq!(kept.len(), VISITORS_PER_NETWORK_IN_GAMES_MAX, "every place, Pat's included");
    let network = network_of(&app, DEFAULT_TEST_IP);
    assert!(kept.iter().all(|place| place.network == network && place.network != DEFAULT_TEST_IP));

    let again = test_app_with(TestAppOptions {
        env: vec![("GUEST_PLAY".to_string(), "on".to_string())],
        db: Some(app.db.clone()),
        ..TestAppOptions::default()
    })
    .await;
    jackioh_server::seats::boot(&again).await.expect("the ledger boots");
    let [next, away] = [guest(&again, 50).await, guest(&again, 51).await];
    let ada = account(&again, 2, "Ada").await;
    guest_queues(&again, &next, random()).await;
    queues(&again, &ada, random()).await;
    assert!(waits(&again, &next.id).await && waits(&again, &ada.id).await, "the network is still full");
    guest_queues_from(&again, &away, ELSEWHERE).await;
    assert_eq!(met(&again, &away.id).await, Some(ada.id.clone()), "and another gets in");
    assert!(waits(&again, &next.id).await);
}

#[tokio::test(start_paused = true)]
async fn r10639000_a_network_is_forgotten_once_its_place_is_free() {
    let app = casual_app().await;
    let [one, two, starting] = [guest(&app, 1).await, guest(&app, 2).await, guest(&app, 3).await];
    guest_queues(&app, &one, random()).await;
    guest_queues(&app, &two, random()).await;
    let held = async || -> Vec<String> {
        let data = fake_lock(&app).await;
        data.tables.guest_places.iter().map(|place| place.profile_id.clone()).collect()
    };
    pass(10).await;
    jackioh_server::seats::reconcile(&app).await;
    assert_eq!(held().await.len(), 2, "both are in the game");

    let id = game_of(&app, &one.id).await.expect("the match").id;
    app.matches.stop(&id).await;
    q!(app, matches_finish(&id, now_ms()));
    for who in [&one, &two] {
        q!(app, profiles_set_in_match(&who.id, None));
    }
    // One whose game is about to be recorded: kept after the tick's read began.
    q!(app, guest_places_keep(&starting.id, &network_of(&app, DEFAULT_TEST_IP), now_ms() + 1));
    jackioh_server::seats::reconcile(&app).await;
    assert_eq!(held().await, std::slice::from_ref(&starting.id));

    // In memory no longer than it is of use.
    let share = seat_visitors(&app, &network_of(&app, DEFAULT_TEST_IP), VISITORS_PER_NETWORK_IN_GAMES_MAX);
    assert!(!app.seats.have_room_for(&[&one.id]) && share.len() == VISITORS_PER_NETWORK_IN_GAMES_MAX);
    pass(VISITOR_NETWORK_KEEP_MS + 1_000).await;
    jackioh_server::seats::reconcile(&app).await;
    assert!(app.seats.have_room_for(&[&one.id]), "met again, the store says who they are");
    assert!(held().await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r10418002_a_casual_game_moves_no_rating_rank_or_season_record_and_pays_the_visitor_nothing() {
    let app = casual_app().await;
    let guest = guest(&app, 1).await;
    let ada = account(&app, 1, "Ada").await;
    let profiles = async || {
        let data = fake_lock(&app).await;
        [&guest.id, &ada.id]
            .map(|id| data.tables.profiles.iter().find(|row| row.id == *id).expect("a profile").clone())
    };
    let before = profiles().await;
    guest_queues(&app, &guest, ready("humans")).await;
    queues(&app, &ada, ready("blitz")).await;
    assert_eq!(met(&app, &guest.id).await, Some(ada.id.clone()));
    let id = game_of(&app, &guest.id).await.expect("the match").id;

    let served = serve(&app);
    let path = format!("/ws/match?matchId={id}");
    let person = served.connect(&path, &ada.token).await;
    let visitor = guest_connects(&served, &path, &guest.key).await;
    sees_the_game(&person).await;
    sees_the_game(&visitor).await;
    // The person gives up at once, so the guest has won: what a win would pay is what is not there. Nor is the
    // person paid, for a game left this early (R10640000).
    concedes(&app, &person).await;
    pass(1_000).await;

    let result = q!(app, results_get_by_match(&id)).expect("a result");
    assert_eq!(result.winner_profile_id.as_deref(), Some(guest.id.as_str()));
    assert_eq!(result.rating_before, result.rating_after);
    assert_eq!(profiles().await, before, "no rating moved, and both are free");
    let data = fake_lock(&app).await;
    assert!(data.tables.season_ranks.is_empty() && data.tables.rated_games.is_empty());
    let books = format!("{:?}", data.tables.economy);
    assert!(!books.contains(&ada.id), "the person is paid for a game left at once: {books}");
    assert!(!books.contains(&guest.id), "a wallet, track, quest or card of a guest's: {books}");
    drop(data);
    // Free to queue again.
    guest_queues(&app, &guest, random()).await;
}

#[tokio::test(start_paused = true)]
async fn r10418003_the_match_socket_takes_a_device_key_and_the_social_and_watch_sockets_do_not() {
    let app = casual_app().await;
    let [one, two, idle] = [guest(&app, 1).await, guest(&app, 2).await, guest(&app, 3).await];
    let pending = seeded(&app, 1, "Pat", "pending").await;
    let ada = account(&app, 2, "Ada").await;
    guest_queues(&app, &one, random()).await;
    guest_queues(&app, &two, random()).await;
    let id = game_of(&app, &one.id).await.expect("the match").id;
    queues(&app, &pending, random()).await;
    queues(&app, &ada, random()).await;
    let theirs = game_of(&app, &pending.id).await.expect("the other match").id;

    let served = serve(&app);
    let path = format!("/ws/match?matchId={id}");
    sees_the_game(&guest_connects(&served, &path, &one.key).await).await;
    // With no match named, its own.
    sees_the_game(&guest_connects(&served, "/ws/match", &two.key).await).await;
    // A pending person plays by the session they have.
    sees_the_game(&served.connect(&format!("/ws/match?matchId={theirs}"), &pending.token).await).await;

    let refused = async |served: &Served, path: &str, key: &str, code: u16| {
        let client = guest_connects(served, path, key).await;
        assert_eq!(client.wait_closed(PROMPTLY).await, Some(code), "{path} {key}: {:?}", client.frames());
        assert!(client.of_type("view").is_empty(), "{path}");
    };
    refused(&served, &path, &idle.key, WS_CLOSE.forbidden).await;
    refused(&served, "/ws/match", &idle.key, WS_CLOSE.not_found).await;
    refused(&served, &path, "jkd_nobody", WS_CLOSE.unauthorized).await;
    refused(&served, &path, "", WS_CLOSE.unauthorized).await;
    for other in
        SOCKET_PATHS.iter().filter(|path| !["/ws/match", "/ws/battlegrounds", "/ws/duos"].contains(path))
    {
        refused(&served, &format!("{other}?matchId={id}"), &one.key, WS_CLOSE.unauthorized).await;
        let client = served.connect(&format!("{other}?matchId={theirs}"), &pending.token).await;
        assert_eq!(client.wait_closed(PROMPTLY).await, Some(WS_CLOSE.forbidden), "{other}: a pending person");
    }
    // A key offered at all makes the upgrade a device's: a good session beside a bad key seats nobody.
    let bearer = jackioh_server::actor::ws_server::bearer_protocol(&ada.token);
    let beside = [WS_SUBPROTOCOL, &bearer, &device_offer("jkd_nobody")];
    let (client, _) = served.connect_offering("/ws/match", &beside).await;
    assert_eq!(client.wait_closed(PROMPTLY).await, Some(WS_CLOSE.unauthorized));

    q!(app, profiles_set_status(&one.id, ProfileStatus::Banned));
    refused(&served, &path, &one.key, WS_CLOSE.forbidden).await;

    // The same account on the budget its requests spend.
    while app.limiter.allow(&format!("account:{}", two.id), now_ms()) {}
    refused(&served, &path, &two.key, WS_CLOSE.rate_limited).await;

    let off = app_on(false, true).await;
    let shut = guest(&off, 1).await;
    refused(&serve(&off), "/ws/match", &shut.key, WS_CLOSE.unauthorized).await;
}
