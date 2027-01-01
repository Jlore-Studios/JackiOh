//! R9939001: `/ws/watch` for a live Battlegrounds game: a friend's side, `SPECTATE_DELAY_MS` behind, and the others'.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use tokio::time::Instant;

use jackioh_run::battlegrounds::{BgAction, BgFightView, BgPhase, bg_view};
use jackioh_run::config::BG_SEATS_MAX;
use jackioh_server::actor::guard::{CLOSE_POLICY_VIOLATED, FLOOD_WINDOW_MS};
use jackioh_server::actor::ws_server::{CLOSE_GOING_AWAY, CLOSE_NORMAL, WATCH_PATH, WS_CLOSE};
use jackioh_server::battlegrounds::content;
use jackioh_server::battlegrounds::registry::registry;
use jackioh_server::config::{
    MALFORMED_FRAMES_PER_WINDOW, SEAT_TAKEN_CLOSE_CODE, SPECTATE_DELAY_MS, SPECTATORS_PER_MATCH,
};

use super::battlegrounds::{
    Lobby, PERSON_PACE, act, answer_to, assert_told_as_shown, dressed_lobby, first_dies, held_shop, in_phase,
    lobby, over, shown, turn,
};
use super::duos::{PROMPTLY, WsClient, ms, settle};
use crate::support::common::{api_expect, block};
use crate::support::store::{Account, account, befriend};

async fn watch(h: &Lobby, who: &Account, friend: &Account) -> WsClient {
    let client = h.served.connect(WATCH_PATH, &who.token).await;
    client.send_json(json!({ "type": "hello", "matchId": h.id, "friendId": friend.id })).await;
    settle().await;
    client
}

/// A friend of the person in `seat`, under account `number`, and their watch.
async fn fan(h: &Lobby, number: u32, seat: usize) -> (Account, WsClient) {
    let who = account(&h.app, number, "Fan").await;
    befriend(&h.app, &who, &h.people[seat]).await;
    let client = watch(h, &who, &h.people[seat]).await;
    assert!(client.close_code().is_none(), "{:?}", client.frames());
    (who, client)
}

async fn assert_let_go(client: &WsClient) {
    settle().await;
    assert_eq!(client.wait_closed(PROMPTLY).await, Some(WS_CLOSE.forbidden), "{:?}", client.frames());
    assert_eq!(client.of_type("error").pop().expect("a refusal")["code"], "forbidden");
}

async fn assert_forbidden(client: &WsClient) {
    assert_let_go(client).await;
    assert_eq!(client.frames().len(), 1, "{:?}", client.frames());
}

async fn caught_up(h: &Lobby) {
    tokio::time::sleep(ms(SPECTATE_DELAY_MS + 100)).await;
    shown(h).await;
}

fn seat_shown(client: &WsClient) -> usize {
    let last = client.of_type("watch").pop().expect("a watched view");
    usize::try_from(last["view"]["seat"].as_u64().expect("a seat")).expect("a small one")
}

fn kinds(client: &WsClient) -> BTreeSet<String> {
    client.frames().iter().map(|frame| frame["type"].as_str().expect("a type").to_string()).collect()
}

#[tokio::test(start_paused = true)]
async fn r9939001_a_friend_watches_the_friends_side_spectate_delay_ms_late() {
    let h = lobby(2).await;
    let players = [h.seat(0).await, h.seat(1).await];
    let shop = in_phase(1, BgPhase::Shop);
    tokio::join!(h.play(&players[0], 0, &shop), h.play(&players[1], 1, &shop));
    let (_, watcher) = fan(&h, 9, 0).await;
    caught_up(&h).await;
    assert_eq!(seat_shown(&watcher), 0, "the friend's");

    let done = Instant::now();
    assert_eq!(answer_to(&players[0], act("", BgAction::Freeze { on: true })).await["type"], "ack");
    let (_, at, frame) = watcher
        .wait_for(0, ms(SPECTATE_DELAY_MS + 1_000), |frame| {
            frame["type"] == "watch" && frame["view"]["own"]["shop"]["frozen"] == true
        })
        .await
        .expect("the friend's move");
    assert!(at >= done + ms(SPECTATE_DELAY_MS), "{:?} after it", at - done);
    assert_eq!(frame["view"]["seat"], 0);

    // The fight, and the clock as much later as everything else.
    h.wait_until(in_phase(1, BgPhase::Combat)).await;
    let (state, deadline) =
        (h.state(), players[0].of_type("clock").pop().expect("a clock")["deadline"].clone());
    let fight = json!(BgFightView::of(&state, 0));
    assert!(watcher.of_type("watchFight").is_empty(), "not yet");
    caught_up(&h).await;
    let fights = watcher.of_type("watchFight");
    assert_eq!(fights.iter().map(|frame| &frame["fight"]).collect::<Vec<_>>(), [&fight]);
    let clocks = watcher.of_type("clock");
    let later = json!(deadline.as_i64().expect("a deadline") + SPECTATE_DELAY_MS);
    assert!(clocks.iter().any(|clock| clock["deadline"] == later), "{clocks:?}");

    // Nothing but these, and the players are sent what they would be with nobody watching.
    let sent = ["clock", "loadouts", "watch", "watchFight"].map(str::to_string);
    assert_eq!(kinds(&watcher), BTreeSet::from(sent));
    for player in &players {
        let told = ["ack", "clock", "fight", "loadouts", "view"].map(str::to_string);
        assert!(kinds(player).is_subset(&BTreeSet::from(told)), "{:?}", kinds(player));
    }
}

#[tokio::test(start_paused = true)]
async fn r9962001_a_friend_who_watches_is_told_the_picks_of_what_they_are_shown() {
    let h = dressed_lobby(2).await;
    let players = [h.seat(0).await, h.seat(1).await];
    let (_, watcher) = fan(&h, 9, 0).await;
    tokio::join!(
        h.play(&players[0], 0, in_phase(2, BgPhase::Shop)),
        h.play(&players[1], 1, in_phase(2, BgPhase::Shop)),
    );
    caught_up(&h).await;
    watcher.send_json(turn("next")).await;
    settle().await;
    assert_eq!(seat_shown(&watcher), 1);
    assert_eq!(watcher.frames()[0], players[0].frames()[0], "what the seats wear, before anything else");
    assert_eq!(assert_told_as_shown(&watcher, None), BTreeSet::from([0, 1]));

    // The hello again is answered from the start, picks included.
    let from = watcher.received();
    let hello = json!({ "type": "hello", "matchId": h.id, "friendId": h.people[0].id });
    watcher.send_json(hello).await;
    settle().await;
    assert_eq!(watcher.of_type_since(from, "loadouts").len(), 1);
    assert!(!watcher.of_type_since(from, "cardLoadouts").is_empty());
}

#[tokio::test(start_paused = true)]
async fn r9939001_a_watch_goes_round_the_living_and_on_from_a_friend_who_dies() {
    let (h, clients) = first_dies(3).await;
    let (_, watcher) = fan(&h, 9, 1).await;
    caught_up(&h).await;
    assert_eq!(seat_shown(&watcher), 1);
    for way in ["next", "previous"] {
        let mut seen = Vec::new();
        for _ in 1..BG_SEATS_MAX {
            watcher.send_json(turn(way)).await;
            settle().await;
            seen.push(seat_shown(&watcher));
        }
        let round = if way == "next" { [2, 3, 4, 5, 6, 7, 1] } else { [7, 6, 5, 4, 3, 2, 1] };
        assert_eq!(seen, round, "{way}");
        tokio::time::sleep(ms(FLOOD_WINDOW_MS)).await;
    }

    assert_eq!(answer_to(&clients[1], act("leave", BgAction::Concede)).await["type"], "ack");
    settle().await;
    assert_eq!(seat_shown(&watcher), 1, "as it was");
    caught_up(&h).await;
    assert_eq!(seat_shown(&watcher), 2);

    let (_, late) = fan(&h, 10, 1).await;
    caught_up(&h).await;
    assert_eq!(seat_shown(&late), 2);

    // Out, the friend may delete their account, and there is no friend left to watch.
    api_expect(204, &h.app, "DELETE", "/api/account", &h.people[1].token, Value::Null).await;
    assert_let_go(&watcher).await;
    assert_let_go(&late).await;
}

#[tokio::test(start_paused = true)]
async fn r9939001_the_end_is_the_friends_final_view_and_closes_the_watch() {
    let h = lobby(2).await;
    let players = [h.seat(0).await, h.seat(1).await];
    let (_, watcher) = fan(&h, 9, 0).await;
    for player in &players {
        assert_eq!(answer_to(player, act("leave", BgAction::Concede)).await["type"], "ack");
    }
    h.wait_until(over).await;
    for player in &players {
        player.hang_up().await;
    }
    // Kept for the watcher, whom the end is still owed.
    registry(&h.app).reap_finished(jackioh_server::app::now_ms()).await;
    let end = json!(bg_view(&h.state(), content(), 0));
    assert_eq!(watcher.wait_closed(ms(SPECTATE_DELAY_MS + 1_000)).await, Some(CLOSE_NORMAL));
    assert_eq!(watcher.of_type("watch").pop().expect("the end")["view"], end);
    assert_eq!(h.actor().watcher_count(), 0);
}

#[tokio::test(start_paused = true)]
async fn r9939001_a_stranger_a_player_and_one_blocked_with_anyone_in_the_game_are_refused() {
    let (h, _clients) = first_dies(3).await;
    let [stranger, blocked, shunned, shunner] =
        [(9, "Sy"), (10, "Bo"), (11, "Sid"), (12, "Sal")].map(|(n, name)| (n, name));
    let mut who = Vec::new();
    for (number, name) in [stranger, blocked, shunned, shunner] {
        who.push(account(&h.app, number, name).await);
    }
    for friend in who[1..].iter().chain([&h.people[0], &h.people[2]]) {
        befriend(&h.app, friend, &h.people[1]).await;
    }
    block(&h.app, &h.people[1], &who[1]).await;
    block(&h.app, &h.people[2], &who[2]).await;
    block(&h.app, &who[3], &h.people[0]).await;
    for refused in who.iter().chain([&h.people[0], &h.people[2]]) {
        assert_forbidden(&watch(&h, refused, &h.people[1]).await).await;
    }
    assert_eq!(h.actor().watcher_count(), 0);
}

#[tokio::test(start_paused = true)]
async fn r9939001_an_unfriend_a_block_with_anyone_or_a_deleted_account_ends_the_watch_at_once() {
    let h = lobby(2).await;
    let _players = [h.seat(0).await, h.seat(1).await];
    let (host, other) = (&h.people[0], &h.people[1]);
    let (unfriended, first) = fan(&h, 9, 0).await;
    let (blocked, second) = fan(&h, 10, 0).await;
    let (shunned, third) = fan(&h, 11, 0).await;
    let (leaver, fourth) = fan(&h, 12, 0).await;
    let (friend, stays) = fan(&h, 13, 0).await;
    assert_eq!(h.actor().watcher_count(), 5);

    let gone = format!("/api/friends/{}", unfriended.id);
    api_expect(204, &h.app, "DELETE", &gone, &host.token, Value::Null).await;
    assert_let_go(&first).await;
    block(&h.app, &blocked, host).await;
    assert_let_go(&second).await;
    block(&h.app, other, &shunned).await;
    assert_let_go(&third).await;
    api_expect(204, &h.app, "DELETE", "/api/account", &leaver.token, Value::Null).await;
    assert_let_go(&fourth).await;

    // Ending a friendship with someone else in the game ends nothing.
    befriend(&h.app, &friend, other).await;
    let gone = format!("/api/friends/{}", friend.id);
    api_expect(204, &h.app, "DELETE", &gone, &other.token, Value::Null).await;
    settle().await;
    assert!(stays.close_code().is_none());
    assert_eq!(h.actor().watcher_count(), 1);
}

#[tokio::test(start_paused = true)]
async fn r9939001_a_game_takes_spectators_per_match_and_one_socket_an_account() {
    let h = lobby(1).await;
    let _me = h.seat(0).await;
    let mut watching = Vec::new();
    for number in (9..).take(SPECTATORS_PER_MATCH) {
        watching.push(fan(&h, number, 0).await);
    }
    let late = account(&h.app, 40, "Late").await;
    befriend(&h.app, &late, &h.people[0]).await;
    assert_forbidden(&watch(&h, &late, &h.people[0]).await).await;

    let (who, first) = &watching[0];
    caught_up(&h).await;
    first.send_json(turn("next")).await;
    settle().await;
    let second = watch(&h, who, &h.people[0]).await;
    assert_eq!(first.wait_closed(PROMPTLY).await, Some(SEAT_TAKEN_CLOSE_CODE));
    assert_eq!(seat_shown(&second), 1, "whom the first watched");
    assert_eq!(h.actor().watcher_count(), SPECTATORS_PER_MATCH);
}

#[tokio::test(start_paused = true)]
async fn r9939001_nothing_a_watcher_sends_reaches_the_game() {
    let (h, _clients) = held_shop(2).await;
    let (who, watcher) = fan(&h, 9, 1).await;
    let before = h.state();
    let from = watcher.received();
    for sent in [
        act("n", BgAction::Concede),
        act("m", BgAction::Freeze { on: true }),
        json!({ "type": "emote", "emote": "heart" }),
    ] {
        watcher.send_json(sent).await;
        tokio::time::sleep(PERSON_PACE).await;
    }
    shown(&h).await;
    assert_eq!(*h.state(), *before);
    assert!(watcher.of_type_since(from, "error").is_empty() && watcher.of_type_since(from, "ack").is_empty());

    // A hello is a request for what it was last sent, as a page that wakes sends one.
    caught_up(&h).await;
    let from = watcher.received();
    let hello = json!({ "type": "hello", "matchId": h.id, "friendId": h.people[1].id });
    watcher.send_json(hello).await;
    settle().await;
    assert_eq!(watcher.of_type_since(from, "watch").len(), 1, "{}", who.name);
}

#[tokio::test(start_paused = true)]
async fn r9939001_a_watcher_who_joins_before_the_delay_is_shown_nothing_until_it_is_due() {
    let h = lobby(1).await;
    let (_, watcher) = fan(&h, 9, 0).await;
    let hello = json!({ "type": "hello", "matchId": h.id, "friendId": h.people[0].id });
    for early in [turn("previous"), hello] {
        watcher.send_json(early).await;
        settle().await;
    }
    assert!(watcher.frames().is_empty(), "{:?}", watcher.frames());
    caught_up(&h).await;
    assert_eq!(watcher.frames()[0]["type"], "loadouts");
    assert_eq!(seat_shown(&watcher), 0, "a turn asked for before there was a view is dropped");
}

#[tokio::test(start_paused = true)]
async fn r9939001_a_second_socket_for_another_friend_starts_on_that_friends_side() {
    let h = lobby(2).await;
    let (who, first) = fan(&h, 9, 0).await;
    befriend(&h.app, &who, &h.people[1]).await;
    caught_up(&h).await;
    first.send_json(turn("previous")).await;
    settle().await;
    assert_eq!(seat_shown(&first), BG_SEATS_MAX - 1);
    let second = watch(&h, &who, &h.people[1]).await;
    assert_eq!(first.wait_closed(PROMPTLY).await, Some(SEAT_TAKEN_CLOSE_CODE));
    assert_eq!(seat_shown(&second), 1);
    assert_eq!(h.actor().watcher_count(), 1);
}

#[tokio::test(start_paused = true)]
async fn r9939001_an_unfriend_while_the_end_is_owed_closes_the_watch_without_it() {
    let h = lobby(1).await;
    let player = h.seat(0).await;
    let (who, watcher) = fan(&h, 9, 0).await;
    caught_up(&h).await;
    assert_eq!(answer_to(&player, act("leave", BgAction::Concede)).await["type"], "ack");
    h.wait_until(over).await;
    let gone = format!("/api/friends/{}", who.id);
    api_expect(204, &h.app, "DELETE", &gone, &h.people[0].token, Value::Null).await;
    assert_let_go(&watcher).await;
    let last = watcher.of_type("watch").pop().expect("a watched view");
    assert_ne!(last["view"]["phase"], json!(BgPhase::Over));
}

#[tokio::test(start_paused = true)]
async fn r9939001_a_watch_comes_back_to_the_friends_side_after_a_restart() {
    let h = lobby(2).await;
    let (who, before) = fan(&h, 9, 0).await;
    caught_up(&h).await;
    before.send_json(turn("previous")).await;
    settle().await;
    registry(&h.app).stop_all().await;
    assert_eq!(before.wait_closed(PROMPTLY).await, Some(CLOSE_GOING_AWAY));
    let back = watch(&h, &who, &h.people[0]).await;
    caught_up(&h).await;
    assert_eq!(seat_shown(&back), 0);
}

#[tokio::test(start_paused = true)]
async fn r2609000_a_watcher_past_the_malformed_budget_is_closed_unanswered() {
    let h = lobby(1).await;
    let (_, watcher) = fan(&h, 9, 0).await;
    for _ in 0..=MALFORMED_FRAMES_PER_WINDOW {
        assert!(watcher.close_code().is_none());
        watcher.send_json(json!({ "type": "emote", "emote": "heart" })).await;
        settle().await;
    }
    assert_eq!(watcher.wait_closed(PROMPTLY).await, Some(CLOSE_POLICY_VIOLATED));
    assert!(watcher.of_type("error").is_empty());
    assert_eq!(h.actor().watcher_count(), 0);
}
