//! R9256000 to R9256005: live lobbies through `GET /ws/battlegrounds`, whole games of scripted people and bots
//! on the paused clock.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Value, json};
use tokio::time::Duration;

use jackioh_run::battlegrounds::{
    BgAction, BgFightView, BgPhase, BgState, bg_bot_action, bg_shop_seconds, bg_view,
};
use jackioh_run::config::{BG_HERO_SECONDS, BG_SEATS_MAX, BG_SHOP_SECONDS_MAX};
use jackioh_server::api::http::ApiError;
use jackioh_server::app::{App, now_ms};
use jackioh_server::battlegrounds::actor::BgActor;
use jackioh_server::battlegrounds::registry::registry;
use jackioh_server::battlegrounds::store::BgGameRow;
use jackioh_server::battlegrounds::{Player, content, start_game, sweep};
use jackioh_server::config::{
    BG_RESUME_AFTER_MS, BG_TAKEOVER_STRENGTH, DISCONNECT_GRACE_MS, MATCH_OVER_CLOSE_CODE,
    REMATCH_OFFER_TTL_MS, SEAT_TAKEN_CLOSE_CODE,
};
use jackioh_server::seats::Seat;
use jackioh_shared::host::battlegrounds::BgServerMessage;

use super::duos::{PROMPTLY, Served, WsClient, ms, serve, settle};
use crate::support::deps::{TestAppOptions, empty_test_app, record_logs, test_app_with};
use crate::support::store::{Account, account, fail_on, fake_lock, q, stop_failing};

const PATH: &str = "/ws/battlegrounds";
/// Under `MATCH_ACTIONS_PER_SECOND`.
const PERSON_PACE: Duration = Duration::from_millis(250);
/// How long a person watches what they cannot hurry.
const PERSON_WAITS: Duration = Duration::from_millis(500);
const GOING_AWAY: u16 = 1001;

struct Lobby {
    app: Arc<App>,
    served: Served,
    people: Vec<Account>,
    id: String,
}

fn seats_of(people: &[Account]) -> Vec<Player> {
    let mut seats: Vec<Player> = people
        .iter()
        .map(|who| Player::Person { profile_id: who.id.clone(), name: who.name.clone() })
        .collect();
    while seats.len() < BG_SEATS_MAX {
        let name = format!("Rival {}", seats.len());
        seats.push(Player::Bot { name, strength: BG_TAKEOVER_STRENGTH });
    }
    seats
}

fn busy(taken: jackioh_server::seats::Taken) -> ApiError {
    ApiError::internal(format!("busy: {taken:?}"))
}

/// `count` people in the first seats and bots in the rest.
async fn lobby(count: u32) -> Lobby {
    let app = empty_test_app().await;
    let mut people = Vec::new();
    for n in 1..=count {
        people.push(account(&app, n, "Player").await);
    }
    let id = start_game(&app, seats_of(&people), busy).await.expect("a game");
    Lobby { served: serve(&app), app, people, id }
}

impl Lobby {
    fn actor(&self) -> BgActor {
        registry(&self.app).get(&self.id).expect("the game's actor")
    }

    fn state(&self) -> Arc<BgState> {
        self.actor().state()
    }

    async fn seat(&self, who: usize) -> WsClient {
        let client = self.served.connect(PATH, &self.people[who].token).await;
        client.send_json(json!({ "type": "hello", "gameId": self.id })).await;
        client
            .wait_for(0, PROMPTLY, |frame| frame["type"] == "clock")
            .await
            .unwrap_or_else(|| panic!("hello got no clock: {:?}", client.frames()));
        client
    }

    async fn row(&self) -> BgGameRow {
        q!(self.app, battlegrounds_get(&self.id)).expect("the game's row")
    }

    /// The seat plays, as a bot of the same strength would, until `done` or its place.
    async fn play(&self, client: &WsClient, seat: usize, done: impl Fn(&BgState) -> bool) {
        self.play_at(client, seat, true, done).await;
    }

    /// `hurried` or never Ready.
    async fn play_at(&self, client: &WsClient, seat: usize, hurried: bool, done: impl Fn(&BgState) -> bool) {
        loop {
            let actor = self.actor();
            actor.idle().await;
            let state = actor.state();
            if done(&state) || state.phase == BgPhase::Over || state.seats[seat].place.is_some() {
                return;
            }
            let action = bg_bot_action(&state, content(), seat, BG_TAKEOVER_STRENGTH)
                .filter(|action| hurried || !matches!(action, BgAction::Ready { .. }));
            let wait = match action {
                Some(action) => {
                    client.send_json(act("", action)).await;
                    PERSON_PACE
                }
                None => PERSON_WAITS,
            };
            tokio::time::sleep(wait).await;
        }
    }

    async fn wait_until(&self, done: impl Fn(&BgState) -> bool) {
        while !done(&self.state()) {
            tokio::time::sleep(PERSON_WAITS).await;
            self.actor().idle().await;
        }
    }
}

fn act(nonce: &str, action: BgAction) -> Value {
    let nonce = if nonce.is_empty() { format!("n{}-{:?}", now_ms(), action) } else { nonce.to_string() };
    json!({ "type": "action", "nonce": nonce, "action": action })
}

fn ready(state: &BgState) -> BgAction {
    BgAction::Ready { round: state.round, phase: state.phase }
}

async fn answer_to(client: &WsClient, sent: Value) -> Value {
    let from = client.received();
    client.send_json(sent.clone()).await;
    client
        .wait_for(from, PROMPTLY, |frame| frame["nonce"] == sent["nonce"])
        .await
        .unwrap_or_else(|| panic!("no answer to {sent}: {:?}", client.frames()))
        .2
}

fn over(state: &BgState) -> bool {
    state.phase == BgPhase::Over
}

fn in_phase(round: i32, phase: BgPhase) -> impl Fn(&BgState) -> bool {
    move |state| (state.round, state.phase) == (round, phase)
}

/// Every place once, the first the winner's, and the row the same.
fn assert_placed(state: &BgState, row: &BgGameRow) {
    let places: BTreeSet<i32> = state.seats.iter().filter_map(|seat| seat.place).collect();
    assert_eq!(places.len(), BG_SEATS_MAX, "{places:?}");
    assert_eq!((places.first(), places.last()), (Some(&1), Some(&8)));
    let kept: Vec<Option<i32>> = row.seats.iter().map(|seat| seat.place).collect();
    assert_eq!(kept, state.seats.iter().map(|seat| seat.place).collect::<Vec<_>>());
    assert!(row.ended_at.is_some() && row.state.is_none() && !row.voided, "{row:?}");
    assert!(row.seats.iter().all(|seat| seat.over && seat.hero.is_some()), "{row:?}");
}

#[tokio::test(start_paused = true)]
async fn r9256000_a_person_and_seven_bots_play_from_the_heroes_to_the_places() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(h.id.clone())));
    h.play(&me, 0, over).await;
    h.wait_until(over).await;
    settle().await;

    let row = h.row().await;
    assert_placed(&h.state(), &row);
    assert_eq!(h.app.seats.of(&h.people[0].id), None);
    let last = me.of_type("view").pop().expect("a view");
    assert_eq!(last["view"]["phase"], "over", "{last}");
    assert_eq!(me.of_type("clock").pop().expect("a clock")["deadline"], Value::Null);
    assert!(me.of_type("error").is_empty(), "{:?}", me.of_type("error"));
    assert!(!me.of_type("fight").is_empty());

    tokio::time::sleep(ms(REMATCH_OFFER_TTL_MS)).await;
    sweep(&h.app).await.expect("a sweep");
    assert!(registry(&h.app).get(&h.id).is_none());
    assert_eq!(me.wait_closed(PROMPTLY).await, Some(MATCH_OVER_CLOSE_CODE));
}

#[tokio::test(start_paused = true)]
async fn r9256000_a_lobby_nobody_hurries_runs_to_its_clocks() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play_at(&me, 0, false, over).await;
    h.actor().idle().await;
    // Out of it, the person is waited for no more, and the bots play it out.
    let state = h.state();
    let last = i32::try_from(state.seats[0].results.len()).expect("the rounds it fought");
    h.wait_until(over).await;
    settle().await;
    let row = h.row().await;
    assert_placed(&h.state(), &row);
    let clocks = BG_HERO_SECONDS + (1..=last).map(bg_shop_seconds).sum::<i32>();
    let took = row.ended_at.expect("its end") - row.created_at;
    assert!(took >= i64::from(clocks) * 1_000, "{took} ms, {last} rounds of {clocks} s");
}

#[tokio::test(start_paused = true)]
async fn ten_lobbies_at_once_all_reach_their_places() {
    let app = empty_test_app().await;
    let mut games = tokio::task::JoinSet::new();
    for n in 1..=10 {
        let people = vec![account(&app, n, "Player").await];
        let id = start_game(&app, seats_of(&people), busy).await.expect("a game");
        let h = Lobby { served: serve(&app), app: Arc::clone(&app), people, id };
        games.spawn(async move {
            let me = h.seat(0).await;
            h.play(&me, 0, over).await;
            h.wait_until(over).await;
            settle().await;
            assert_placed(&h.state(), &h.row().await);
        });
    }
    assert_eq!(games.join_all().await.len(), 10);
}

#[tokio::test(start_paused = true)]
async fn r9256001_two_people_and_a_leaver_finish_with_the_leavers_own_place() {
    let h = lobby(2).await;
    let (me, leaver) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&leaver, 1, &shop));
    leaver.hang_up().await;
    h.play(&me, 0, |state| state.seats[1].bot.is_some()).await;
    let state = h.state();
    assert_eq!(state.seats[1].bot, Some(BG_TAKEOVER_STRENGTH));
    assert_eq!(state.phase, BgPhase::Shop, "a bot takes a seat as a shop starts");

    // Back, the seat is theirs at once, and gone again a bot's.
    let back = h.seat(1).await;
    h.actor().idle().await;
    assert_eq!(h.state().seats[1].bot, None);
    back.hang_up().await;
    h.play(&me, 0, |state| state.seats[1].bot.is_some()).await;
    h.play(&me, 0, over).await;
    h.wait_until(over).await;
    settle().await;
    let row = h.row().await;
    assert_placed(&h.state(), &row);
    assert_eq!(row.seats[1].profile_id.as_deref(), Some(h.people[1].id.as_str()));
    assert!(!row.seats[1].bot, "dealt to a person");
}

#[tokio::test(start_paused = true)]
async fn r9256001_a_lobby_everyone_left_plays_on_to_its_places() {
    let h = lobby(1).await;
    h.wait_until(|state| state.seats[0].bot.is_some()).await;
    h.wait_until(over).await;
    settle().await;
    assert_placed(&h.state(), &h.row().await);
}

#[tokio::test(start_paused = true)]
async fn r9256004_a_reconnect_in_each_phase_gets_the_view_the_clock_and_the_fight() {
    let h = lobby(1).await;
    let mut me = h.seat(0).await;
    for (round, phase) in [(0, BgPhase::Hero), (1, BgPhase::Shop), (1, BgPhase::Combat), (2, BgPhase::Shop)] {
        h.play(&me, 0, in_phase(round, phase)).await;
        let (before, view) = (me, h.state());
        me = h.seat(0).await;
        assert_eq!(before.wait_closed(PROMPTLY).await, Some(SEAT_TAKEN_CLOSE_CODE));
        let kinds: Vec<Value> = me.frames().iter().map(|frame| frame["type"].clone()).collect();
        let expected =
            if phase == BgPhase::Combat { vec!["view", "fight", "clock"] } else { vec!["view", "clock"] };
        assert_eq!(kinds, expected, "{phase:?}");
        assert_eq!(me.frames()[0]["view"], json!(bg_view(&view, content(), 0)), "{phase:?}");
        if phase == BgPhase::Combat {
            assert_eq!(me.frames()[1]["fight"], json!(BgFightView::of(&view, 0)));
        }
        let clock = me.of_type("clock").remove(0);
        let left = clock["deadline"].as_i64().expect("a deadline") - clock["now"].as_i64().expect("a time");
        assert!(left > 0 && left <= i64::from(BG_SHOP_SECONDS_MAX) * 1_000, "{clock}");
        assert_eq!(h.state().seats[0].bot, None);
    }
}

#[tokio::test(start_paused = true)]
async fn r9256002_a_restart_in_the_shop_and_in_combat_resumes_the_same_state() {
    for phase in [BgPhase::Shop, BgPhase::Combat] {
        let mut h = lobby(1).await;
        let me = h.seat(0).await;
        h.play(&me, 0, in_phase(1, phase)).await;
        if phase == BgPhase::Shop {
            // Mid-shop: only the drain has what was done since the hero pick.
            h.play(&me, 0, |state| state.seats[0].counts.actions > 1).await;
        }
        let before = h.state();
        assert_eq!(before.phase, phase);
        registry(&h.app).drain().await;
        assert_eq!(me.wait_closed(PROMPTLY).await, Some(GOING_AWAY));

        let app = test_app_with(TestAppOptions { db: Some(h.app.db.clone()), ..TestAppOptions::default() });
        let app = app.await;
        jackioh_server::seats::boot(&app).await.expect("the seat ledger boots");
        assert_eq!(app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(h.id.clone())));
        signed_in_again(&app, &h.people[0]);
        h = Lobby { served: serve(&app), app, ..h };
        let me = h.seat(0).await;
        assert_eq!(*h.state(), *before, "{phase:?}");
        h.play(&me, 0, over).await;
        h.wait_until(over).await;
        settle().await;
        assert_placed(&h.state(), &h.row().await);
    }
}

/// The account's sign-in on another app over the same store.
fn signed_in_again(app: &App, who: &Account) {
    let user = who.token.strip_prefix("token-").unwrap_or(&who.token).to_string();
    crate::support::deps::add_user(app, &user, &format!("{user}@example.test"), true);
}

#[tokio::test(start_paused = true)]
async fn r9256002_a_game_no_server_plays_is_resumed_by_the_sweep_and_its_old_actor_lets_go() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    let app = test_app_with(TestAppOptions { db: Some(h.app.db.clone()), ..TestAppOptions::default() }).await;
    sweep(&app).await.expect("a sweep");
    assert!(registry(&app).get(&h.id).is_none(), "saved a moment ago: another server has it");

    let logs = record_logs();
    let row = h.row().await;
    assert!(q!(h.app, battlegrounds_claim(&h.id, row.version, now_ms())), "another server took it");
    let kept = h.row().await;
    // Ready ends the shop, and with it comes a save, which finds the row another's.
    client_ready(&h, &me).await;
    assert_eq!(me.wait_closed(PROMPTLY).await, Some(GOING_AWAY));
    assert_eq!(logs.named("battlegrounds.row.lost").len(), 1);
    assert_eq!(h.row().await, kept, "nothing was written");
    assert!(registry(&h.app).get(&h.id).is_none());

    tokio::time::sleep(ms(BG_RESUME_AFTER_MS + 1)).await;
    assert_eq!(sweep(&app).await.expect("a sweep"), Vec::<String>::new());
    assert!(registry(&app).get(&h.id).is_some(), "nobody plays it: the sweep does");
}

async fn client_ready(h: &Lobby, client: &WsClient) {
    client.send_json(act("", ready(&h.state()))).await;
}

#[tokio::test(start_paused = true)]
async fn r9256002_a_lobby_plays_on_through_a_failed_save() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    let kept = h.row().await;
    fail_on(&h.app, "battlegrounds.save", "the store is away").await;
    h.play(&me, 0, in_phase(1, BgPhase::Combat)).await;
    assert_eq!(h.row().await, kept);
    stop_failing(&h.app).await;
    h.play(&me, 0, in_phase(2, BgPhase::Shop)).await;
    let row = h.row().await;
    let saved: BgState = serde_json::from_str(row.state.as_deref().expect("a state")).expect("the lobby");
    assert_eq!((saved.round, saved.phase, row.version), (2, BgPhase::Shop, kept.version + 1));
}

#[tokio::test(start_paused = true)]
async fn r9256003_a_lobby_this_build_cannot_play_is_voided_without_places() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    registry(&h.app).stop_all().await;
    {
        let mut data = fake_lock(&h.app).await;
        let row = &mut data.tables.battlegrounds.games[0];
        let mut state: BgState =
            serde_json::from_str(row.state.as_deref().expect("a state")).expect("the lobby");
        state.seats[1].hero = Some("a-hero-no-build-has".to_string());
        row.state = Some(serde_json::to_string(&state).expect("its JSON"));
    }
    let back = h.served.connect(PATH, &h.people[0].token).await;
    back.send_json(json!({ "type": "hello" })).await;
    assert_eq!(back.wait_closed(PROMPTLY).await, Some(4404));
    let row = h.row().await;
    assert!(row.voided && row.ended_at.is_some() && row.state.is_none(), "{row:?}");
    assert!(row.seats.iter().all(|seat| seat.place.is_none() && seat.over), "{row:?}");
    assert_eq!(h.app.seats.of(&h.people[0].id), None);
}

#[tokio::test(start_paused = true)]
async fn a_refused_action_changes_nothing() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    h.play(&me, 0, in_phase(1, BgPhase::Shop)).await;
    let before = h.state();
    let views = me.of_type("view").len();
    for (nonce, action) in [
        ("card", BgAction::Buy { uid: 9_999 }),
        ("round", BgAction::Refresh { round: 7 }),
        ("late", BgAction::Ready { round: 0, phase: BgPhase::Hero }),
    ] {
        let answer = answer_to(&me, act(nonce, action)).await;
        assert_eq!(
            (&answer["type"], &answer["code"]),
            (&json!("error"), &json!("illegal_action")),
            "{answer}"
        );
    }
    let from = me.received();
    me.send_json(json!({ "type": "action", "nonce": "x", "action": { "type": "cheat" } })).await;
    let refused = me.wait_for(from, PROMPTLY, |frame| frame["code"] == "malformed").await;
    assert!(refused.is_some(), "{:?}", me.frames());
    assert_eq!(*h.state(), *before);
    assert_eq!(me.of_type("view").len(), views, "no view for nothing");

    // One sent twice is done once, and answered twice. The refused ones spent the second's allowance too.
    tokio::time::sleep(PROMPTLY).await;
    let buy = BgAction::Buy { uid: before.seats[0].shop.units[0].uid };
    let sent = act("buy", buy);
    let answer = answer_to(&me, sent.clone()).await;
    assert_eq!(answer["type"], "ack", "{answer}");
    let bought = h.state();
    assert_eq!(bought.seats[0].hand.len(), before.seats[0].hand.len() + 1);
    assert_eq!(answer_to(&me, sent).await["type"], "ack");
    assert_eq!(*h.state(), *bought);
}

/// Every key anywhere in a frame.
fn keys(value: &Value, into: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (key, inner) in fields {
                into.insert(key.clone());
                keys(inner, into);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys(item, into)),
        _ => {}
    }
}

#[tokio::test(start_paused = true)]
async fn r9256004_no_message_of_a_full_game_holds_what_its_seat_may_not_see() {
    let h = lobby(2).await;
    let clients = [h.seat(0).await, h.seat(1).await];
    let seed = h.state().seed.clone();
    let mut compared = 0;
    let mut last = [0, 0];
    while !over(&h.state()) {
        for (seat, client) in clients.iter().enumerate() {
            let acted = std::cell::Cell::new(false);
            h.play(client, seat, |_| acted.replace(true)).await;
        }
        settle().await;
        h.actor().idle().await;
        settle().await;
        for (seat, client) in clients.iter().enumerate() {
            let views = client.of_type_since(last[seat], "view");
            if let Some(view) = views.last() {
                last[seat] = client.received();
                assert_eq!(view["view"], json!(bg_view(&h.state(), content(), seat)), "seat {seat}");
                compared += 1;
            }
        }
        if h.state().seats[..2].iter().all(|seat| seat.place.is_some()) {
            h.wait_until(over).await;
        }
    }
    settle().await;
    assert!(compared > 20, "{compared} views compared");

    for (seat, client) in clients.iter().enumerate() {
        let mut fights = 0;
        for frame in client.frames() {
            let text = frame.to_string();
            assert!(!text.contains(&seed), "the lobby's seed: {text}");
            let mut names = BTreeSet::new();
            keys(&frame, &mut names);
            for secret in ["bot", "bots", "strength", "salt", "steps", "pool", "refused", "profileId"] {
                assert!(!names.contains(secret), "{secret}: {text}");
            }
            let read: BgServerMessage =
                serde_json::from_value(frame.clone()).expect("a frame of the protocol");
            assert_eq!(json!(read), frame, "nothing outside the protocol's types");
            match read {
                BgServerMessage::View { view } => assert_eq!(view.seat, seat),
                BgServerMessage::Fight { fight } => {
                    fights += 1;
                    assert_ne!(fight.foe.seat, seat);
                    assert_eq!(
                        names.iter().filter(|name| *name == "seed").count(),
                        1,
                        "the combat's: {text}"
                    );
                }
                _ => assert!(!names.contains("seed"), "{text}"),
            }
        }
        assert!(fights > 0);
    }
}

#[tokio::test(start_paused = true)]
async fn r9256005_a_placed_player_may_start_another_game_while_the_lobby_plays_on() {
    let h = lobby(2).await;
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&other, 1, &shop));
    let mine = vec![Player::Person { profile_id: h.people[0].id.clone(), name: "Player".to_string() }];
    let twice = [mine, seats_of(&[]).split_off(1)].concat();
    assert!(start_game(&h.app, twice.clone(), busy).await.is_err(), "one game at a time");

    let answer = answer_to(&me, act("leave", BgAction::Concede)).await;
    assert_eq!(answer["type"], "ack", "{answer}");
    h.actor().idle().await;
    let row = h.row().await;
    assert!(row.seats[0].over && row.seats[0].place.is_some() && row.ended_at.is_none(), "{row:?}");
    assert_eq!(h.app.seats.of(&h.people[0].id), None);
    let next = start_game(&h.app, twice, busy).await.expect("another game");
    assert_ne!(next, h.id);
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(next.clone())));

    // The first game's end does not free the second's seat.
    h.play(&other, 1, over).await;
    h.wait_until(over).await;
    settle().await;
    assert_placed(&h.state(), &h.row().await);
    assert_eq!(h.app.seats.of(&h.people[0].id), Some(Seat::Battlegrounds(next)));
}

#[tokio::test(start_paused = true)]
async fn r9256004_a_reconnect_after_a_concession_ended_the_game_closes_nobody() {
    let app = empty_test_app().await;
    let people = vec![account(&app, 1, "Player").await, account(&app, 2, "Player").await];
    let seats = seats_of(&people)[..2].to_vec();
    let id = start_game(&app, seats, busy).await.expect("a game of two");
    let h = Lobby { served: serve(&app), app, people, id };
    let (me, other) = (h.seat(0).await, h.seat(1).await);
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&me, 0, &shop), h.play(&other, 1, &shop));
    assert_eq!(answer_to(&other, act("leave", BgAction::Concede)).await["type"], "ack");
    h.actor().idle().await;
    assert!(over(&h.state()));
    let kept = h.row().await;
    assert_eq!(kept.seats.iter().map(|seat| seat.place).collect::<Vec<_>>(), [Some(1), Some(2)]);

    let logs = record_logs();
    me.hang_up().await;
    let back = h.seat(0).await;
    h.actor().idle().await;
    settle().await;
    assert_eq!((back.close_code(), other.close_code()), (None, None));
    assert_eq!(back.of_type("view").pop().expect("a view")["view"]["phase"], "over");
    assert_eq!(back.of_type("clock").pop().expect("a clock")["deadline"], Value::Null);
    for event in ["battlegrounds.phase.failed", "battlegrounds.row.lost", "battlegrounds.step.refused"] {
        assert!(logs.named(event).is_empty(), "{event}");
    }
    assert_eq!(h.row().await, kept);
}

#[tokio::test(start_paused = true)]
async fn r9256001_a_dropped_socket_keeps_the_seat_for_the_grace() {
    let h = lobby(1).await;
    let me = h.seat(0).await;
    me.hang_up().await;
    tokio::time::sleep(ms(DISCONNECT_GRACE_MS) - PROMPTLY).await;
    assert_eq!(h.state().seats[0].bot, None);
    let back = h.seat(0).await;
    tokio::time::sleep(ms(DISCONNECT_GRACE_MS)).await;
    assert_eq!(h.state().seats[0].bot, None, "back in time");
    assert_eq!(back.close_code(), None);
}
