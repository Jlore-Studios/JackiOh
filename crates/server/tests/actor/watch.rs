//! B50, B51 (#936, `.fullsend/SPEC.md` S7): watching a friend's live 1v1 game over `GET /ws/watch`.
//! A friend's hello for a live match, ranked or unranked, that has room gets the friend's seat's
//! views, each `SPECTATE_DELAY_MS` after the state it shows, with `legal: []`, whatever the friend's
//! settings say (R2615000); full, non-friend and blocked are `forbidden` then closed; a watcher's
//! frames never reach the reducer; a watcher leaving changes nothing in the match; the players' own
//! match sockets hear `watchers {count}` when the count changes.
//!
//! The match is a real one on the registry, played with the server tests' cards
//! (`support::engine`); its players are attached with in-memory sockets (`support::socket`). The watcher
//! is a real WebSocket over the app served on in-memory pipes (`actor/duos.rs`'s harness), on tokio's
//! paused clock.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use jackioh_engine::EMOTE_WINDOW_MS;
use jackioh_server::actor::guard::CLOSE_POLICY_VIOLATED;
use jackioh_server::actor::ws_server::{WS_SUBPROTOCOL, bearer_protocol};
use jackioh_server::app::App;
use jackioh_server::config::{
    MALFORMED_FRAMES_PER_WINDOW, PLAYER_SETTINGS_BYTES_MAX, PLAYER_SETTINGS_GROUPS_MAX, SPECTATE_DELAY_MS,
    SPECTATORS_PER_MATCH, WATCH_HELLO_INTERVAL_MS, WS_IDLE_TIMEOUT_SECONDS,
};
use jackioh_server::db::store::{PlayerSettingsLimits, PlayerSettingsMergeInput, StartMatchInput};
use jackioh_server::economy::store::CardPicks;

use super::duos::{
    PROMPTLY, Served, WsClient, api, assert_refused_for_its_sign_in, ms, offers_without_a_credential, serve,
    settle,
};
use crate::support::deps::{TEST_CATALOG_VERSION, empty_test_app};
use crate::support::engine::{fake_deck, install_test_cards};
use crate::support::socket::{FakeSocket, create_fake_socket};
use crate::support::store::{Account, account, befriend, uuid};

/// S7's watch socket.
const WATCH_PATH: &str = "/ws/watch";
/// How long after the watcher's hello the players act, so the delay is measured from their action.
const BEFORE_THE_PLAYERS_ACT: Duration = Duration::from_secs(5);
/// How late past `SPECTATE_DELAY_MS` a delayed view may still arrive.
const DELAY_SLACK: Duration = Duration::from_secs(1);
/// How far either side of `WS_IDLE_TIMEOUT_SECONDS` the hello gate's deadline is looked for.
const IDLE_SLACK: Duration = Duration::from_secs(1);

fn count<T>(value: T) -> usize
where
    usize: TryFrom<T>,
    <usize as TryFrom<T>>::Error: std::fmt::Debug,
{
    usize::try_from(value).expect("a count fits a usize")
}

async fn block(app: &Arc<App>, who: &Account, whom: &Account) {
    let (status, body) = api(
        app,
        "POST",
        "/api/blocks",
        &who.token,
        json!({ "profileId": whom.id }),
    )
    .await;
    assert_eq!(status, 204, "{body}");
}

/// A live 1v1 match between `p1` and `p2` on the real registry, both marked in it.
async fn start_match(app: &Arc<App>, match_id: &str, p1: &Account, p2: &Account, ranked: bool) {
    install_test_cards();
    let input: StartMatchInput = serde_json::from_value(json!({
        "matchId": match_id,
        "seed": format!("seed-{match_id}"),
        "catalogVersion": TEST_CATALOG_VERSION,
        "ranked": ranked,
        "seats": [
            { "profileId": p1.id, "player": "p1", "deck": fake_deck(&[]) },
            { "profileId": p2.id, "player": "p2", "deck": fake_deck(&[]) },
        ],
    }))
    .expect("a StartMatchInput");
    app.matches
        .start(app, input)
        .await
        .expect("the registry starts the match");
    for profile_id in [&p1.id, &p2.id] {
        let mut tx = app.db.begin(None).await.expect("a store transaction");
        tx.profiles_set_in_match(profile_id, Some(match_id))
            .await
            .expect("profiles.setInMatch");
        tx.commit().await.expect("commit");
    }
}

/// The friend (p1) and a rival (p2) in a live match with their sockets attached; a watcher who is
/// the friend's friend; the app served.
struct World {
    app: Arc<App>,
    served: Served,
    match_id: String,
    friend: Account,
    watcher: Account,
    p1: FakeSocket,
    p2: FakeSocket,
}

async fn world(ranked: bool) -> World {
    world_dressed(ranked, false).await
}

/// R1834002: dresses both players before their match starts: the friend's account wears a playmat,
/// and every card of both decks a pick of its own (the friend's a border, the rival's a foil).
async fn dress(app: &Arc<App>, friend: &Account, rival: &Account) {
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    let input: PlayerSettingsMergeInput = serde_json::from_value(json!({
        "profileId": friend.id,
        "groups": { "cosmetics": { "at": 1, "values": { "table": "table-felt" } } },
        "at": 1,
    }))
    .expect("a PlayerSettingsMergeInput");
    let limits = PlayerSettingsLimits {
        max_groups: i64::try_from(PLAYER_SETTINGS_GROUPS_MAX).expect("a cap"),
        max_bytes: i64::try_from(PLAYER_SETTINGS_BYTES_MAX).expect("a cap"),
    };
    tx.player_settings_merge(&input, &limits)
        .await
        .expect("playerSettings.merge");
    for card in fake_deck(&[]) {
        for (who, picks) in [
            (friend, json!({ "cardId": card, "border": "border-bone" })),
            (rival, json!({ "cardId": card, "foil": "foil-rainbow" })),
        ] {
            let picks: CardPicks = serde_json::from_value(picks).expect("a CardPicks");
            tx.economy_card_picks_put(&who.id, &picks, 1)
                .await
                .expect("economy.cardPicks.put");
        }
    }
    tx.commit().await.expect("commit");
}

/// `world`, the players dressed first when `dressed` says so (R1834002).
async fn world_dressed(ranked: bool, dressed: bool) -> World {
    install_test_cards();
    let app = empty_test_app().await;
    let friend = account(&app, 11, "Fern").await;
    let rival = account(&app, 12, "Rex").await;
    let watcher = account(&app, 13, "Wes").await;
    befriend(&app, &watcher, &friend).await;
    if dressed {
        dress(&app, &friend, &rival).await;
    }
    let match_id = uuid(400);
    start_match(&app, &match_id, &friend, &rival, ranked).await;
    let p1 = create_fake_socket();
    let p2 = create_fake_socket();
    app.matches
        .attach(&app, &match_id, &friend.id, p1.socket())
        .await
        .expect("the friend attaches");
    app.matches
        .attach(&app, &match_id, &rival.id, p2.socket())
        .await
        .expect("the rival attaches");
    settle().await;
    let served = serve(&app);
    World {
        app,
        served,
        match_id,
        friend,
        watcher,
        p1,
        p2,
    }
}

impl World {
    /// `who` says hello to watch the friend in this match.
    async fn watch(&self, who: &Account) -> WsClient {
        self.watch_match(&self.match_id, who).await
    }

    async fn watch_match(&self, match_id: &str, who: &Account) -> WsClient {
        let client = self.served.connect(WATCH_PATH, &who.token).await;
        client
            .send_json(json!({ "type": "hello", "matchId": match_id, "friendId": self.friend.id }))
            .await;
        settle().await;
        client
    }

    /// Both players keep their whole opening hand: the friend's turn 1 begins.
    async fn keep_both(&self) {
        for (socket, nonce) in [(&self.p1, "keep-p1"), (&self.p2, "keep-p2")] {
            let view = last_view_of(socket);
            let keep: Vec<Value> = view["you"]["hand"]
                .as_array()
                .expect("a hand")
                .iter()
                .map(|card| card["instanceId"].clone())
                .collect();
            socket.receive_json(json!({
                "type": "action",
                "action": { "type": "mulligan", "keep": keep, "nonce": nonce },
            }));
            settle().await;
        }
    }

    /// The friend concedes: the game is over.
    async fn friend_concedes(&self) {
        self.p1.receive_json(json!({
            "type": "action",
            "action": { "type": "concede", "nonce": "f-concede" },
        }));
        settle().await;
    }
}

/// A player's latest `PlayerView`.
fn last_view_of(socket: &FakeSocket) -> Value {
    socket
        .of_type("view")
        .last()
        .map(|frame| frame["view"].clone())
        .expect("the player has a view")
}

fn hand_ids(view: &Value) -> Vec<Value> {
    view["you"]["hand"]
        .as_array()
        .map(|hand| hand.iter().map(|card| card["instanceId"].clone()).collect())
        .unwrap_or_default()
}

/// The counts a player's match socket was told, in order.
fn watcher_counts(socket: &FakeSocket) -> Vec<Value> {
    socket
        .of_type("watchers")
        .iter()
        .map(|frame| frame["count"].clone())
        .collect()
}

/// `forbidden`, then the socket closes, and no view ever arrived.
async fn assert_forbidden(client: &WsClient) {
    let refusal = client
        .wait_for(0, PROMPTLY, |frame| {
            frame["type"] == "error" && frame["code"] == "forbidden"
        })
        .await;
    assert!(refusal.is_some(), "no forbidden: {:?}", client.frames());
    assert!(
        client.wait_closed(PROMPTLY).await.is_some(),
        "the socket stays open after forbidden"
    );
    assert!(client.of_type("view").is_empty(), "{:?}", client.frames());
}

// B50 — who may watch, and what they see

mod b50_watching_a_friend {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b50_a_friend_watches_the_friends_seat_spectate_delay_ms_late_with_no_legal_actions() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
        tokio::time::sleep(BEFORE_THE_PLAYERS_ACT).await;
        let acted = Instant::now();
        w.keep_both().await;
        let friends_view = last_view_of(&w.p1);
        assert_eq!(friends_view["phase"], "main", "{friends_view}");
        let delay = ms(SPECTATE_DELAY_MS);

        let (_, at, frame) = watcher
            .wait_for(0, delay + DELAY_SLACK, |frame| {
                frame["type"] == "view" && frame["view"]["phase"] == "main"
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the turn begin: {:?}", watcher.frames()));

        assert!(
            at >= acted + delay,
            "shown {:?} after the state, before the delay",
            at - acted
        );
        assert_eq!(frame["legal"], json!([]), "{frame}");
        assert_eq!(frame["view"]["viewer"], "p1", "the friend's seat: {frame}");
        assert_eq!(
            hand_ids(&frame["view"]),
            hand_ids(&friends_view),
            "the friend's own hand"
        );
        for view in watcher.of_type("view") {
            assert_eq!(view["legal"], json!([]), "{view}");
            assert_eq!(view["view"]["viewer"], "p1", "{view}");
        }
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
    }

    #[tokio::test(start_paused = true)]
    async fn r3477000_a_watchers_view_frames_never_carry_a_forecast_and_the_seats_do() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
        tokio::time::sleep(BEFORE_THE_PLAYERS_ACT).await;
        w.keep_both().await;
        watcher
            .wait_for(0, ms(SPECTATE_DELAY_MS) + DELAY_SLACK, |frame| {
                frame["type"] == "view" && frame["view"]["phase"] == "main"
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the turn begin: {:?}", watcher.frames()));

        let shown = watcher.of_type("view");
        assert!(!shown.is_empty());
        for frame in shown {
            assert!(
                frame.get("forecast").is_none(),
                "R3477000: a watcher's forecast: {frame}"
            );
        }
        let seats = w.p1.of_type("view");
        assert!(!seats.is_empty());
        for frame in seats {
            assert!(
                frame["forecast"].is_object(),
                "R3477000: the seat's forecast: {frame}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b50_a_ranked_match_is_watchable_like_an_unranked_one() {
        let w = world(true).await;
        let watcher = w.watch(&w.watcher).await;
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
        tokio::time::sleep(BEFORE_THE_PLAYERS_ACT).await;
        let acted = Instant::now();
        w.keep_both().await;
        let friends_view = last_view_of(&w.p1);
        assert_eq!(friends_view["phase"], "main", "{friends_view}");
        let delay = ms(SPECTATE_DELAY_MS);

        let (_, at, frame) = watcher
            .wait_for(0, delay + DELAY_SLACK, |frame| {
                frame["type"] == "view" && frame["view"]["phase"] == "main"
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the turn begin: {:?}", watcher.frames()));

        assert!(
            at >= acted + delay,
            "shown {:?} after the state, before the delay",
            at - acted
        );
        assert_eq!(frame["legal"], json!([]), "{frame}");
        assert_eq!(frame["view"]["viewer"], "p1", "the friend's seat: {frame}");
        assert_eq!(
            hand_ids(&frame["view"]),
            hand_ids(&friends_view),
            "the friend's own hand"
        );
        for view in watcher.of_type("view") {
            assert_eq!(view["legal"], json!([]), "{view}");
            assert_eq!(view["view"]["viewer"], "p1", "{view}");
        }
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
    }

    #[tokio::test(start_paused = true)]
    async fn r2615000_no_setting_of_the_friends_refuses_a_friend() {
        let w = world(false).await;
        // What a client from before R2615000 sends to turn watching off: the groups merge, the key
        // beside them is read as nothing.
        let (status, body) = api(
            &w.app,
            "PUT",
            "/api/settings",
            &w.friend.token,
            json!({ "groups": {}, "allowSpectators": false }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert!(body["settings"].get("allowSpectators").is_none(), "{body}");

        let watcher = w.watch(&w.watcher).await;

        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
        assert!(watcher.close_code().is_none(), "admitted");
        assert_eq!(watcher_counts(&w.p1).last(), Some(&json!(1)));
    }

    #[tokio::test(start_paused = true)]
    async fn b50_b51_a_full_match_is_forbidden_to_one_watcher_more() {
        let w = world(false).await;
        let cap = count(SPECTATORS_PER_MATCH);
        let mut admitted = vec![w.watch(&w.watcher).await];
        for k in 1..cap {
            let fan = account(&w.app, 20 + u32::try_from(k).expect("a small index"), "Fan").await;
            befriend(&w.app, &fan, &w.friend).await;
            admitted.push(w.watch(&fan).await);
        }
        settle().await;
        for client in &admitted {
            assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
            assert!(client.close_code().is_none(), "an admitted watcher stays");
        }
        let late = account(&w.app, 90, "Late").await;
        befriend(&w.app, &late, &w.friend).await;

        let refused = w.watch(&late).await;

        assert_forbidden(&refused).await;
        assert_eq!(watcher_counts(&w.p1).last(), Some(&json!(cap)));
        assert_eq!(watcher_counts(&w.p2).last(), Some(&json!(cap)));
    }

    #[tokio::test(start_paused = true)]
    async fn b50_a_watcher_who_is_not_the_players_friend_is_forbidden() {
        let w = world(false).await;
        let stranger = account(&w.app, 30, "Stan").await;

        let watcher = w.watch(&stranger).await;

        assert_forbidden(&watcher).await;
        assert!(
            watcher_counts(&w.p1).iter().all(|count| *count == json!(0)),
            "nobody joined: {:?}",
            watcher_counts(&w.p1)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn b50_b46_a_block_either_way_is_forbidden() {
        let w = world(false).await;
        let other = account(&w.app, 31, "Ola").await;
        befriend(&w.app, &other, &w.friend).await;
        // The friend blocks the first watcher; the second blocks the friend.
        block(&w.app, &w.friend, &w.watcher).await;
        block(&w.app, &other, &w.friend).await;

        for who in [&w.watcher, &other] {
            let watcher = w.watch(who).await;
            assert_forbidden(&watcher).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b50_a_match_the_friend_does_not_play_is_forbidden() {
        let w = world(false).await;
        let left = account(&w.app, 32, "Lee").await;
        let right = account(&w.app, 33, "Rae").await;
        let elsewhere = uuid(401);
        start_match(&w.app, &elsewhere, &left, &right, false).await;

        for match_id in [elsewhere, uuid(402)] {
            let watcher = w.watch_match(&match_id, &w.watcher).await;
            assert_forbidden(&watcher).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b50_an_uppercase_hello_is_admitted_to_the_friends_live_match() {
        // `uuid()` ids are digits-only, so uppercasing one is a no-op: the match id names hex
        // letters instead, and without the fix the seat check misses and the hello is forbidden.
        install_test_cards();
        let app = empty_test_app().await;
        let friend = account(&app, 11, "Fern").await;
        let rival = account(&app, 12, "Rex").await;
        let watcher = account(&app, 13, "Wes").await;
        befriend(&app, &watcher, &friend).await;
        let match_id = "67e55044-10b1-426f-9247-bb680e5fe0d01";
        start_match(&app, match_id, &friend, &rival, false).await;
        let p1 = create_fake_socket();
        let p2 = create_fake_socket();
        app.matches
            .attach(&app, match_id, &friend.id, p1.socket())
            .await
            .expect("the friend attaches");
        app.matches
            .attach(&app, match_id, &rival.id, p2.socket())
            .await
            .expect("the rival attaches");
        settle().await;
        let served = serve(&app);
        let client = served.connect(WATCH_PATH, &watcher.token).await;
        client
            .send_json(json!({
                "type": "hello",
                "matchId": match_id.to_ascii_uppercase(),
                "friendId": friend.id.to_ascii_uppercase(),
            }))
            .await;
        assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
        tokio::time::sleep(BEFORE_THE_PLAYERS_ACT).await;
        for (socket, nonce) in [(&p1, "keep-p1"), (&p2, "keep-p2")] {
            let view = last_view_of(socket);
            let keep: Vec<Value> = view["you"]["hand"]
                .as_array()
                .expect("a hand")
                .iter()
                .map(|card| card["instanceId"].clone())
                .collect();
            socket.receive_json(json!({
                "type": "action",
                "action": { "type": "mulligan", "keep": keep, "nonce": nonce },
            }));
            settle().await;
        }
        let delay = ms(SPECTATE_DELAY_MS);
        let (_, _, frame) = client
            .wait_for(0, delay + DELAY_SLACK, |frame| {
                frame["type"] == "view" && frame["view"]["phase"] == "main"
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the turn begin: {:?}", client.frames()));
        assert_eq!(frame["view"]["viewer"], "p1", "the friend's seat: {frame}");
        assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
    }

    #[tokio::test(start_paused = true)]
    async fn b50_a_watchers_frames_after_hello_never_reach_the_reducer() {
        let w = world(false).await;
        w.keep_both().await;
        let watcher = w.watch(&w.watcher).await;
        settle().await;
        w.p1.clear();
        w.p2.clear();

        watcher
            .send_json(json!({ "type": "action", "action": { "type": "endTurn", "nonce": "w-end" } }))
            .await;
        watcher
            .send_json(json!({
                "type": "action",
                "nonce": "w-duos",
                "body": { "kind": "duel", "body": { "type": "endTurn" } },
            }))
            .await;
        watcher
            .send_json(json!({ "type": "hello", "matchId": w.match_id, "friendId": w.friend.id }))
            .await;
        watcher.send_text("not json").await;
        settle().await;

        for socket in [&w.p1, &w.p2] {
            assert!(socket.of_type("view").is_empty(), "{:?}", socket.messages());
            assert!(socket.of_type("ack").is_empty(), "{:?}", socket.messages());
        }
        assert!(watcher.of_type("ack").is_empty(), "{:?}", watcher.frames());
        assert!(
            watcher.of_type("error").is_empty(),
            "ignored, not answered: {:?}",
            watcher.frames()
        );
        // The friend's own end of turn still lands: the reducer was there all along.
        w.p1.receive_json(json!({ "type": "action", "action": { "type": "endTurn", "nonce": "f-end" } }));
        settle().await;
        assert_eq!(last_view_of(&w.p2)["active"], "p2");
    }

    #[tokio::test(start_paused = true)]
    async fn b50_b51_a_watcher_leaving_changes_nothing_in_the_match_but_the_count() {
        let w = world(false).await;
        w.keep_both().await;
        let watcher = w.watch(&w.watcher).await;
        settle().await;
        assert_eq!(watcher_counts(&w.p1).last(), Some(&json!(1)));
        w.p1.clear();
        w.p2.clear();

        watcher.hang_up().await;
        settle().await;

        for socket in [&w.p1, &w.p2] {
            assert!(socket.of_type("view").is_empty(), "{:?}", socket.messages());
            assert_eq!(watcher_counts(socket), vec![json!(0)]);
        }
        let presence = w.app.matches.presence_of(&w.match_id).expect("the match is live");
        assert!(presence.p1 && presence.p2, "both players are still there");
    }
}

// B51 — the count on the players' sockets

mod b51_the_watcher_count {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b51_the_players_match_sockets_hear_the_watcher_count_each_time_it_changes() {
        let w = world(false).await;
        let second = account(&w.app, 14, "Wil").await;
        befriend(&w.app, &second, &w.friend).await;
        w.p1.clear();
        w.p2.clear();

        let first = w.watch(&w.watcher).await;
        let _second = w.watch(&second).await;
        first.hang_up().await;
        settle().await;

        for socket in [&w.p1, &w.p2] {
            assert_eq!(watcher_counts(socket), vec![json!(1), json!(2), json!(1)]);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b51_a_seat_that_reconnects_after_the_last_watcher_left_is_greeted_with_zero() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        settle().await;
        assert_eq!(watcher_counts(&w.p1).last(), Some(&json!(1)));
        w.p1.drop();
        settle().await;
        watcher.hang_up().await;
        settle().await;
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);
        let back = create_fake_socket();
        w.app
            .matches
            .attach(&w.app, &w.match_id, &w.friend.id, back.socket())
            .await
            .expect("the seat reattaches");
        back.receive_json(json!({ "type": "hello" }));
        settle().await;
        assert_eq!(watcher_counts(&back), vec![json!(0)], "{:?}", back.messages());
    }

    #[tokio::test(start_paused = true)]
    async fn b51_a_seat_that_reconnects_while_watched_is_greeted_with_one() {
        let w = world(false).await;
        let _watcher = w.watch(&w.watcher).await;
        settle().await;
        w.p1.drop();
        settle().await;
        let back = create_fake_socket();
        w.app
            .matches
            .attach(&w.app, &w.match_id, &w.friend.id, back.socket())
            .await
            .expect("the seat reattaches");
        back.receive_json(json!({ "type": "hello" }));
        settle().await;
        assert_eq!(watcher_counts(&back), vec![json!(1)], "{:?}", back.messages());
    }
}

// B50, B46 — a watch the friend withdraws, or that an unfriend or a block ends, ends at once

mod b50_b46_a_watch_ends_when_its_leave_does {
    use super::*;

    /// `forbidden`, as a refused hello gets, then the socket closes with R148's 4403.
    async fn assert_let_go(client: &WsClient) {
        let refusal = client
            .wait_for(0, PROMPTLY, |frame| {
                frame["type"] == "error" && frame["code"] == "forbidden"
            })
            .await;
        assert!(refusal.is_some(), "no forbidden: {:?}", client.frames());
        assert_eq!(
            client.wait_closed(PROMPTLY).await,
            Some(4403),
            "{:?}",
            client.frames()
        );
    }

    /// The world with a second friend of the friend's watching too, both admitted; the players' counts
    /// cleared.
    async fn two_watching() -> (World, Account, WsClient, WsClient) {
        let w = world(false).await;
        let other = account(&w.app, 15, "Oda").await;
        befriend(&w.app, &other, &w.friend).await;
        let first = w.watch(&w.watcher).await;
        let second = w.watch(&other).await;
        settle().await;
        for client in [&first, &second] {
            assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
            assert!(client.close_code().is_none(), "admitted");
        }
        assert_eq!(watcher_counts(&w.p1).last(), Some(&json!(2)));
        w.p1.clear();
        w.p2.clear();
        (w, other, first, second)
    }

    #[tokio::test(start_paused = true)]
    async fn r2615000_no_setting_lets_a_watcher_go_only_the_friendship_does() {
        let (w, _other, first, second) = two_watching().await;

        // The body a client from before R2615000 sent alone is no body of settings now, and the one it
        // sent beside the groups merges them and lets nobody go.
        let (alone, body) = api(
            &w.app,
            "PUT",
            "/api/settings",
            &w.friend.token,
            json!({ "allowSpectators": false }),
        )
        .await;
        assert_eq!(alone, 400, "{body}");
        let (beside, body) = api(
            &w.app,
            "PUT",
            "/api/settings",
            &w.friend.token,
            json!({ "groups": {}, "allowSpectators": false }),
        )
        .await;
        assert_eq!(beside, 200, "{body}");
        settle().await;

        for client in [&first, &second] {
            assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
            assert!(client.close_code().is_none(), "still watching");
        }
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn b50_b45_an_unfriend_either_way_lets_that_watcher_go_and_no_other() {
        for friend_removes in [true, false] {
            let (w, _other, first, second) = two_watching().await;
            let (who, whom) = if friend_removes {
                (&w.friend, &w.watcher)
            } else {
                (&w.watcher, &w.friend)
            };

            let (status, body) = api(
                &w.app,
                "DELETE",
                &format!("/api/friends/{}", whom.id),
                &who.token,
                Value::Null,
            )
            .await;
            assert_eq!(status, 204, "{body}");
            settle().await;

            assert_let_go(&first).await;
            assert!(second.close_code().is_none(), "the other friend still watches");
            assert!(second.of_type("error").is_empty(), "{:?}", second.frames());
            for socket in [&w.p1, &w.p2] {
                assert_eq!(watcher_counts(socket), vec![json!(1)], "{:?}", socket.messages());
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b50_b46_a_block_either_way_lets_that_watcher_go_and_no_other() {
        for friend_blocks in [true, false] {
            let (w, _other, first, second) = two_watching().await;
            let (who, whom) = if friend_blocks {
                (&w.friend, &w.watcher)
            } else {
                (&w.watcher, &w.friend)
            };

            block(&w.app, who, whom).await;
            settle().await;

            assert_let_go(&first).await;
            assert!(second.close_code().is_none(), "the other friend still watches");
            for socket in [&w.p1, &w.p2] {
                assert_eq!(watcher_counts(socket), vec![json!(1)], "{:?}", socket.messages());
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn b50_a_watcher_who_deletes_its_account_is_let_go_at_once_and_the_players_hear_the_count() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        assert!(watcher.of_type("error").is_empty(), "{:?}", watcher.frames());
        assert_eq!(watcher_counts(&w.p1).last(), Some(&json!(1)));
        w.p1.clear();
        w.p2.clear();

        let (status, body) = api(&w.app, "DELETE", "/api/account", &w.watcher.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
        settle().await;

        assert_let_go(&watcher).await;
        for socket in [&w.p1, &w.p2] {
            assert_eq!(
                watcher_counts(socket).last(),
                Some(&json!(0)),
                "{:?}",
                socket.messages()
            );
        }
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);
    }
}

// R835002 — the gate before the hello

mod r835002_the_hello_gate {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r835002_a_watch_socket_that_sends_no_hello_is_refused_after_the_idle_timeout() {
        let w = world(false).await;
        let idle = Duration::from_secs(u64::try_from(WS_IDLE_TIMEOUT_SECONDS).expect("a span"));

        // Signed in, and then silent: the pings it answers keep it alive, the deadline does not.
        let client = w.served.connect(WATCH_PATH, &w.watcher.token).await;
        assert_eq!(client.wait_closed(idle - IDLE_SLACK).await, None);
        assert_eq!(client.wait_closed(IDLE_SLACK * 2).await, Some(4403));

        assert!(
            client
                .of_type("error")
                .iter()
                .any(|frame| frame["code"] == "forbidden"),
            "{:?}",
            client.frames()
        );
        assert!(client.of_type("view").is_empty(), "{:?}", client.frames());
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);
    }
}

// R1107000 — a watch ends with the match

mod r1107000_a_watch_ends_with_the_match {
    use super::*;

    /// RFC 6455's normal closure.
    const CLOSE_NORMAL: u16 = 1000;
    /// What the close of a finished match's watcher says.
    const MATCH_OVER: &str = "the match is over";

    fn result_of(socket: &FakeSocket) -> Value {
        last_view_of(socket)["result"].clone()
    }

    #[tokio::test(start_paused = true)]
    async fn r1107000_a_caught_up_watcher_is_sent_the_last_view_then_closed_and_the_players_hear_the_count() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        w.keep_both().await;
        let delay = ms(SPECTATE_DELAY_MS);
        assert!(
            watcher
                .wait_for(0, delay + DELAY_SLACK, |frame| {
                    frame["type"] == "view" && frame["view"]["phase"] == "main"
                })
                .await
                .is_some(),
            "the watcher never saw the turn begin: {:?}",
            watcher.frames()
        );
        assert_eq!(watcher_counts(&w.p1).last(), Some(&json!(1)));
        w.p1.clear();
        w.p2.clear();

        w.friend_concedes().await;
        let result = result_of(&w.p1);
        assert!(!result.is_null(), "the game is not over: {}", last_view_of(&w.p1));

        // Nothing closes it before the view with the result is due.
        assert_eq!(watcher.wait_closed(delay - DELAY_SLACK).await, None);
        assert_eq!(watcher.wait_closed(DELAY_SLACK * 2).await, Some(CLOSE_NORMAL));
        let views = watcher.of_type("view");
        assert_eq!(
            views.last().map(|frame| &frame["view"]["result"]),
            Some(&result),
            "{views:?}"
        );
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);
        for socket in [&w.p1, &w.p2] {
            assert_eq!(watcher_counts(socket), vec![json!(0)]);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r1107000_a_watcher_who_joined_mid_match_gets_every_view_it_is_owed_through_the_last_before_the_close()
     {
        let w = world(false).await;
        w.keep_both().await;
        let watcher = w.watch(&w.watcher).await;
        w.friend_concedes().await;
        let result = result_of(&w.p1);
        assert!(!result.is_null(), "the game is not over: {}", last_view_of(&w.p1));
        assert!(watcher.of_type("view").is_empty(), "{:?}", watcher.frames());
        let delay = ms(SPECTATE_DELAY_MS);

        assert_eq!(watcher.wait_closed(delay + DELAY_SLACK).await, Some(CLOSE_NORMAL));

        let views = watcher.of_type("view");
        let (last, before) = views.split_last().expect("the watcher was sent its views");
        assert_eq!(last["view"]["result"], result, "{views:?}");
        assert!(
            before.iter().all(|frame| frame["view"]["result"].is_null()),
            "{before:?}"
        );
        assert!(
            before.iter().any(|frame| frame["view"]["phase"] == "main"),
            "the views leading up to the last were skipped: {before:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1107000_a_watcher_let_in_once_the_last_view_is_due_gets_it_and_goes_at_once() {
        let w = world(false).await;
        w.keep_both().await;
        w.friend_concedes().await;
        let result = result_of(&w.p1);
        assert!(!result.is_null(), "the game is not over: {}", last_view_of(&w.p1));
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + DELAY_SLACK).await;
        w.p1.clear();
        w.p2.clear();

        // Straight to the actor: the hello refuses a match whose result has landed.
        let late = create_fake_socket();
        w.app
            .matches
            .attach_watcher(
                &w.app,
                &w.match_id,
                &w.friend.id,
                &w.watcher.id,
                &w.watcher.name,
                late.socket(),
            )
            .await
            .expect("the actor takes the watcher");
        settle().await;

        let views = late.of_type("view");
        assert_eq!(views.len(), 1, "{views:?}");
        assert_eq!(views[0]["view"]["result"], result);
        assert_eq!(late.close_code(), Some(CLOSE_NORMAL));
        assert_eq!(late.close_reason().as_deref(), Some(MATCH_OVER));
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);
        for socket in [&w.p1, &w.p2] {
            assert_eq!(watcher_counts(socket), vec![json!(1), json!(0)]);
        }
    }
}

// R1103000 — a watcher's later hello is answered, so a wake probe hears a live socket

mod r1103000_a_watchers_later_hello {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r1103000_a_watchers_later_hello_is_answered_with_the_view_it_was_last_sent_and_nothing_newer() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        let hello = json!({ "type": "hello", "matchId": w.match_id, "friendId": w.friend.id });

        // No view is due yet, so there is nothing to answer with.
        watcher.send_json(hello.clone()).await;
        settle().await;
        assert!(watcher.of_type("view").is_empty(), "{:?}", watcher.frames());

        w.keep_both().await;
        let delay = ms(SPECTATE_DELAY_MS);
        assert!(
            watcher
                .wait_for(0, delay + DELAY_SLACK, |frame| {
                    frame["type"] == "view" && frame["view"]["phase"] == "main"
                })
                .await
                .is_some(),
            "the watcher never saw the turn begin: {:?}",
            watcher.frames()
        );
        settle().await;
        let sent = watcher.of_type("view");
        let last = sent.last().cloned().expect("the watcher was sent its views");
        assert_eq!(last["view"]["active"], "p1", "{last}");
        // The friend ends the turn: a state the watcher is not owed for SPECTATE_DELAY_MS.
        w.p1.receive_json(json!({ "type": "action", "action": { "type": "endTurn", "nonce": "f-end" } }));
        settle().await;
        assert_eq!(last_view_of(&w.p2)["active"], "p2");
        w.p1.clear();
        w.p2.clear();
        let received = watcher.received();

        watcher.send_json(hello).await;
        settle().await;

        let answered = watcher.frames().split_off(received);
        assert_eq!(
            answered,
            vec![last],
            "the view it was last sent, again, and nothing else"
        );
        for socket in [&w.p1, &w.p2] {
            assert!(socket.of_type("view").is_empty(), "{:?}", socket.messages());
            assert!(socket.of_type("ack").is_empty(), "{:?}", socket.messages());
        }

        // Any other frame is still dropped unread.
        let received = watcher.received();
        watcher.send_text("not json").await;
        watcher
            .send_json(json!({ "type": "action", "action": { "type": "endTurn", "nonce": "w-end" } }))
            .await;
        settle().await;
        assert_eq!(watcher.received(), received, "{:?}", watcher.frames());
    }
}

// R2609000 — a watcher's socket keeps a seat's limits

mod r2609000_a_watcher_keeps_a_seats_limits {
    use super::*;

    /// The acceptance's burst of hellos.
    const HELLO_BURST: usize = 50;

    #[tokio::test(start_paused = true)]
    async fn r2609000_a_burst_of_hellos_is_answered_once_per_interval_and_the_players_play_on() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        let hello = json!({ "type": "hello", "matchId": w.match_id, "friendId": w.friend.id });

        w.keep_both().await;
        assert!(
            watcher
                .wait_for(0, ms(SPECTATE_DELAY_MS) + DELAY_SLACK, |frame| {
                    frame["type"] == "view" && frame["view"]["phase"] == "main"
                })
                .await
                .is_some(),
            "the watcher never saw the turn begin: {:?}",
            watcher.frames()
        );
        settle().await;
        let last = watcher
            .of_type("view")
            .last()
            .cloned()
            .expect("the watcher was sent its views");
        assert_eq!(last["view"]["active"], "p1", "{last}");
        let received = watcher.received();
        let started = Instant::now();

        for _ in 0..HELLO_BURST / 2 {
            watcher.send_json(hello.clone()).await;
        }
        // Mid-burst the friend plays: the action lands as it would with no watcher.
        w.p1.receive_json(json!({ "type": "action", "action": { "type": "endTurn", "nonce": "f-end" } }));
        settle().await;
        for _ in 0..HELLO_BURST / 2 {
            watcher.send_json(hello.clone()).await;
        }
        settle().await;

        assert!(
            started.elapsed() < ms(WATCH_HELLO_INTERVAL_MS),
            "the burst outlasted one interval"
        );
        assert_eq!(
            watcher.frames().split_off(received),
            vec![last.clone()],
            "one view for the whole burst"
        );
        assert_eq!(last_view_of(&w.p2)["active"], "p2", "the friend's action landed");

        // An interval later a hello is answered again, with the same view: the end of the turn is
        // not due yet.
        tokio::time::sleep(ms(WATCH_HELLO_INTERVAL_MS)).await;
        let received = watcher.received();
        watcher.send_json(hello).await;
        settle().await;
        assert_eq!(watcher.frames().split_off(received), vec![last]);
    }

    #[tokio::test(start_paused = true)]
    async fn r2609000_junk_past_the_malformed_budget_closes_the_watchers_socket_with_1008_and_the_players_hear_the_count()
     {
        let w = world(false).await;
        w.keep_both().await;
        let watcher = w.watch(&w.watcher).await;
        settle().await;
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 1);
        w.p1.clear();
        w.p2.clear();
        let received = watcher.received();

        for _ in 0..MALFORMED_FRAMES_PER_WINDOW {
            watcher.send_text("not json").await;
        }
        settle().await;
        assert_eq!(watcher.close_code(), None, "the budget itself is allowed");
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 1);

        watcher.send_text("not json").await;
        assert_eq!(watcher.wait_closed(PROMPTLY).await, Some(CLOSE_POLICY_VIOLATED));
        settle().await;
        assert!(
            watcher.of_type_since(received, "error").is_empty(),
            "junk gets no reply: {:?}",
            watcher.frames()
        );
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);

        for socket in [&w.p1, &w.p2] {
            assert_eq!(watcher_counts(socket), vec![json!(0)]);
            assert!(socket.of_type("view").is_empty(), "{:?}", socket.messages());
            assert_eq!(socket.close_code(), None);
        }
        let presence = w.app.matches.presence_of(&w.match_id).expect("the match is live");
        assert!(presence.p1 && presence.p2, "both players are still there");
        w.p1.receive_json(json!({ "type": "action", "action": { "type": "endTurn", "nonce": "f-end" } }));
        settle().await;
        assert_eq!(last_view_of(&w.p2)["active"], "p2", "the friend's action landed");
    }
}

// R1351000 — a block mutes the players' emotes

mod r1351000_a_block_mutes_the_players_emotes {
    use super::*;

    /// The `n`th emote of the hand `socket` was dealt (R1342).
    fn dealt(socket: &FakeSocket, n: usize) -> Value {
        socket.of_type("portraits").last().expect("a portraits frame")["emotes"][n].clone()
    }

    #[tokio::test(start_paused = true)]
    async fn r1351000_a_block_made_mid_match_through_the_api_mutes_both_players_emotes() {
        let w = world(false).await;

        // PREMISE: before the block the friend's emote reaches the rival.
        w.p1.receive_json(json!({ "type": "emote", "emote": dealt(&w.p1, 0) }));
        settle().await;
        assert_eq!(w.p2.of_type("emote").len(), 1);

        // The friend blocks the rival (uuid 12), through the API, while the match is live.
        let (status, body) = api(
            &w.app,
            "POST",
            "/api/blocks",
            &w.friend.token,
            json!({ "profileId": uuid(12) }),
        )
        .await;
        assert_eq!(status, 204, "{body}");
        settle().await;

        // Past the rate window, so only the block can be why nothing relays.
        tokio::time::sleep(ms(EMOTE_WINDOW_MS)).await;
        w.p1.receive_json(json!({ "type": "emote", "emote": dealt(&w.p1, 1) }));
        w.p2.receive_json(json!({ "type": "emote", "emote": dealt(&w.p2, 0) }));
        settle().await;

        assert_eq!(w.p2.of_type("emote").len(), 1);
        assert_eq!(w.p1.of_type("emote"), Vec::<Value>::new());
        for socket in [&w.p1, &w.p2] {
            assert_eq!(socket.of_type("error"), Vec::<Value>::new());
        }
    }
}

// R1379000 — the credential on the handshake

mod r1379000_the_credential_on_the_handshake {
    //! R1379000, R148, R1115000: watcher offers token as `jackioh.bearer.` subprotocol beside `jackioh.v1`.
    use super::*;

    impl World {
        /// The hello that names the friend in this match.
        fn hello(&self) -> Value {
            json!({ "type": "hello", "matchId": self.match_id, "friendId": self.friend.id })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r1379000_a_watcher_offering_its_token_is_answered_jackioh_v1_and_let_in() {
        let w = world(false).await;
        let offered = bearer_protocol(&w.watcher.token);
        let (client, protocol) = w
            .served
            .connect_offering(WATCH_PATH, &[WS_SUBPROTOCOL, &offered])
            .await;
        assert_eq!(protocol.as_deref(), Some(WS_SUBPROTOCOL));
        client.send_json(w.hello()).await;
        settle().await;
        assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r1379000_a_missing_malformed_or_refused_credential_is_refused_with_4401() {
        let w = world(false).await;
        for offered in offers_without_a_credential() {
            let offer: Vec<&str> = offered.iter().map(String::as_str).collect();
            let (client, protocol) = w.served.connect_offering(WATCH_PATH, &offer).await;
            let echoed = (!offer.is_empty()).then_some(WS_SUBPROTOCOL);
            assert_eq!(protocol.as_deref(), echoed, "{offer:?}");
            client.send_json(w.hello()).await;
            assert_refused_for_its_sign_in(&client, &w.watcher.token).await;
            assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r1379000_a_renewed_token_lets_in_the_watcher_its_refused_one_could_not() {
        let w = world(false).await;
        let refused = w.served.connect(WATCH_PATH, "token-expired").await;
        refused.send_json(w.hello()).await;
        assert_refused_for_its_sign_in(&refused, "token-expired").await;
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);

        let renewed = w.watch(&w.watcher).await;
        assert!(renewed.of_type("error").is_empty(), "{:?}", renewed.frames());
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 1);
    }
}

/// R1834002, R1834003: watcher is sent both seats' loadouts as it attaches; picks follow delayed view.
mod r1834003_a_watcher_wears_the_seats_loadouts {
    use super::*;
    use crate::support::store::named_cards;

    #[tokio::test(start_paused = true)]
    async fn r1834003_a_watcher_follows_its_delayed_view() {
        let w = world_dressed(false, true).await;
        let watcher = w.watch(&w.watcher).await;
        tokio::time::sleep(BEFORE_THE_PLAYERS_ACT).await;
        let acted = Instant::now();
        w.keep_both().await;
        let delay = ms(SPECTATE_DELAY_MS);
        let (_, at, _) = watcher
            .wait_for(0, delay + DELAY_SLACK, |frame| {
                frame["type"] == "view" && frame["view"]["phase"] == "main"
            })
            .await
            .unwrap_or_else(|| panic!("the watcher never saw the turn begin: {:?}", watcher.frames()));
        assert!(at >= acted + delay);
        settle().await;

        let frames = watcher.frames();
        let defaults = json!({
            "table": "table-tavern",
            "field": "field-none",
            "cardBack": "card-back-standard",
            "foil": "foil-none",
            "finish": "finish-plain",
            "border": "border-standard",
            // R3335000: the four Starship kinds, each its default.
            "starshipHull": "starship-hull-standard",
            "starshipLivery": "starship-livery-standard",
            "starshipTrail": "starship-trail-standard",
            "starshipPieceSkin": "starship-piece-skin-standard",
        });
        let mut friend = defaults.clone();
        friend["table"] = json!("table-felt");
        // The loadouts come first, before any view, and once.
        assert_eq!(
            frames.first(),
            Some(&json!({ "type": "loadouts", "p1": friend, "p2": defaults }))
        );
        assert_eq!(watcher.of_type("loadouts").len(), 1);

        // Each card's picks follow a view that shows that card, and only the friend's seat's: the
        // rival's hand is a count in the friend's view, and nothing of it is on the field yet.
        let mut view: Option<Value> = None;
        let mut sent: Vec<String> = Vec::new();
        for frame in &frames {
            match frame["type"].as_str() {
                Some("view") => view = Some(frame["view"].clone()),
                Some("cardLoadouts") => {
                    let shown = named_cards(view.as_ref().expect("a view before any card's picks"));
                    assert_eq!(frame["seat"], "p1", "{frame}");
                    for entry in frame["cards"].as_array().into_iter().flatten() {
                        let card = entry["cardId"].as_str().unwrap_or_default().to_string();
                        assert!(shown.iter().any(|(_, def)| *def == card), "{card} was not shown");
                        assert_eq!(entry["border"], "border-bone", "{entry}");
                        assert!(!sent.contains(&card), "{card} was sent twice");
                        sent.push(card);
                    }
                }
                _ => {}
            }
        }
        // Every card the friend holds, as the watcher's latest view shows it, has had its picks.
        let latest = view.expect("a view");
        let held: Vec<String> = latest["you"]["hand"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|card| card["defId"].as_str().map(str::to_string))
            .collect();
        assert!(!held.is_empty());
        for card in held {
            assert!(
                sent.contains(&card),
                "{card} is shown and its picks were not sent"
            );
        }
    }
}

// R2990000-R2990003 — a watcher's emotes from the sidelines

mod r2990000_a_watchers_emotes {
    //! A watcher throws emotes from its own hand of emoji (R2990001) under its own limit (R2990002); each
    //! is relayed live to both players' match sockets and every other watcher, never to its sender, and
    //! never to one either way of a block (R2990003); none reaches the reducer, the log or the hash.
    use jackioh_engine::{EMOJI_EMOTE_IDS, VOICE_EMOTE_IDS};
    use jackioh_server::actor::engine::hash_state;
    use jackioh_server::config::{
        SPECTATOR_EMOTE_COOLDOWN_MS, SPECTATOR_EMOTE_HAND_SIZE, SPECTATOR_EMOTE_WINDOW_MAX,
        SPECTATOR_EMOTE_WINDOW_MS,
    };

    use super::*;

    /// The hand the watcher was dealt, from its `spectatorHand` frame (R2990001).
    fn hand_of(client: &WsClient) -> Vec<Value> {
        client
            .of_type("spectatorHand")
            .last()
            .and_then(|frame| frame["emotes"].as_array().cloned())
            .unwrap_or_else(|| panic!("no spectatorHand frame: {:?}", client.frames()))
    }

    fn emote(id: &Value) -> Value {
        json!({ "type": "emote", "emote": id })
    }

    fn relayed(who: &Account, id: &Value) -> Value {
        json!({ "type": "spectatorEmote", "watcher": who.name, "emote": id })
    }

    /// The match's log, as the store holds it.
    async fn logged(w: &World) -> usize {
        let mut tx = w.app.db.begin(None).await.expect("a store transaction");
        let rows = tx.matches_actions(&w.match_id).await.expect("matches.actions");
        tx.commit().await.expect("commit");
        rows.len()
    }

    fn state_hash(w: &World) -> String {
        let actor = w.app.matches.get(&w.match_id).expect("the live actor");
        hash_state(&actor.engine_state())
    }

    /// The world with a second friend of the friend's (Vic) watching beside the first.
    async fn two_watching() -> (World, Account, WsClient, WsClient) {
        let w = world(false).await;
        let vic = account(&w.app, 14, "Vic").await;
        befriend(&w.app, &vic, &w.friend).await;
        let sender = w.watch(&w.watcher).await;
        let other = w.watch(&vic).await;
        settle().await;
        for client in [&sender, &other] {
            assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
            assert!(client.close_code().is_none(), "admitted");
        }
        (w, vic, sender, other)
    }

    #[tokio::test(start_paused = true)]
    async fn r2990001_a_watcher_is_sent_its_own_hand_of_emoji_after_the_loadouts_and_before_any_view() {
        let (_w, _vic, sender, other) = two_watching().await;
        for client in [&sender, &other] {
            let frames = client.frames();
            assert_eq!(
                frames.first().map(|frame| &frame["type"]),
                Some(&json!("loadouts"))
            );
            assert_eq!(
                frames.get(1).map(|frame| &frame["type"]),
                Some(&json!("spectatorHand"))
            );
            assert_eq!(client.of_type("spectatorHand").len(), 1, "{frames:?}");
            let hand = hand_of(client);
            assert_eq!(hand.len(), SPECTATOR_EMOTE_HAND_SIZE, "{hand:?}");
            for id in &hand {
                assert!(
                    EMOJI_EMOTE_IDS.iter().any(|emoji| json!(emoji.as_str()) == *id),
                    "{id} is not an emoji"
                );
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r2990000_a_watchers_emote_reaches_both_players_and_every_other_watcher_live_and_never_its_sender()
     {
        let (w, _vic, sender, other) = two_watching().await;
        w.keep_both().await;
        let hand = hand_of(&sender);
        let (actions, hash) = (logged(&w).await, state_hash(&w));
        w.p1.clear();
        w.p2.clear();
        let (sender_from, other_from) = (sender.received(), other.received());
        let thrown = Instant::now();

        sender.send_json(emote(&hand[0])).await;
        settle().await;

        let expected = relayed(&w.watcher, &hand[0]);
        for socket in [&w.p1, &w.p2] {
            assert_eq!(socket.of_type("spectatorEmote"), vec![expected.clone()]);
            assert!(socket.of_type("emote").is_empty(), "{:?}", socket.messages());
            assert!(socket.of_type("view").is_empty(), "{:?}", socket.messages());
            assert!(socket.of_type("ack").is_empty(), "{:?}", socket.messages());
        }
        let (_, at, frame) = other
            .wait_for(other_from, PROMPTLY, |frame| frame["type"] == "spectatorEmote")
            .await
            .unwrap_or_else(|| panic!("the other watcher never heard it: {:?}", other.frames()));
        assert_eq!(frame, expected);
        assert!(
            at < thrown + ms(SPECTATE_DELAY_MS),
            "relayed {:?} late",
            at - thrown
        );
        assert_eq!(other.of_type_since(other_from, "spectatorEmote").len(), 1);
        // No echo: the sender shows its own locally.
        assert!(
            sender.of_type_since(sender_from, "spectatorEmote").is_empty(),
            "{:?}",
            sender.frames()
        );
        assert!(sender.of_type("error").is_empty(), "{:?}", sender.frames());
        // Never the game's: no action logged, the state untouched.
        assert_eq!(logged(&w).await, actions);
        assert_eq!(state_hash(&w), hash);
        let actor = w.app.matches.get(&w.match_id).expect("the live actor");
        assert!(actor.telemetry().emote_events.is_empty(), "no emote telemetry");
    }

    #[tokio::test(start_paused = true)]
    async fn r2990001_an_emote_outside_the_hand_or_a_voice_line_is_dropped_silently_and_spends_none_of_the_limit()
     {
        let (w, _vic, sender, other) = two_watching().await;
        let hand = hand_of(&sender);
        let outside = EMOJI_EMOTE_IDS
            .iter()
            .map(|id| json!(id.as_str()))
            .find(|id| !hand.contains(id))
            .expect("an emoji the hand does not hold");
        w.p1.clear();
        w.p2.clear();
        let other_from = other.received();

        sender.send_json(emote(&outside)).await;
        for voice in VOICE_EMOTE_IDS {
            sender.send_json(emote(&json!(voice.as_str()))).await;
        }
        settle().await;

        for socket in [&w.p1, &w.p2] {
            assert!(
                socket.of_type("spectatorEmote").is_empty(),
                "{:?}",
                socket.messages()
            );
        }
        assert!(other.of_type_since(other_from, "spectatorEmote").is_empty());
        assert!(
            sender.of_type("error").is_empty(),
            "dropped silently: {:?}",
            sender.frames()
        );
        assert!(sender.close_code().is_none());

        // None of the limit was spent: an emote of the hand goes at once, inside any cooldown.
        sender.send_json(emote(&hand[0])).await;
        settle().await;
        for socket in [&w.p1, &w.p2] {
            assert_eq!(
                socket.of_type("spectatorEmote"),
                vec![relayed(&w.watcher, &hand[0])]
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r2990000_an_emote_outside_the_pool_is_answered_malformed_and_closes_the_socket_past_the_budget()
    {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        settle().await;
        w.p1.clear();
        w.p2.clear();
        let from = watcher.received();

        for _ in 0..MALFORMED_FRAMES_PER_WINDOW {
            watcher
                .send_json(json!({ "type": "emote", "emote": "sobbing" }))
                .await;
        }
        settle().await;
        let answers = watcher.of_type_since(from, "error");
        assert_eq!(
            answers.len(),
            MALFORMED_FRAMES_PER_WINDOW,
            "{:?}",
            watcher.frames()
        );
        for answer in &answers {
            assert_eq!(answer["code"], "malformed", "{answer}");
            assert_eq!(
                answer["message"], r#""emote" must be a known emote id"#,
                "{answer}"
            );
        }
        assert_eq!(watcher.close_code(), None, "the budget itself is allowed");

        watcher.send_json(json!({ "type": "emote", "emote": 7 })).await;
        assert_eq!(watcher.wait_closed(PROMPTLY).await, Some(CLOSE_POLICY_VIOLATED));
        // Answered before the close, as a seat's is (R835002).
        assert_eq!(
            watcher.of_type_since(from, "error").len(),
            MALFORMED_FRAMES_PER_WINDOW + 1
        );
        for socket in [&w.p1, &w.p2] {
            assert!(
                socket.of_type("spectatorEmote").is_empty(),
                "{:?}",
                socket.messages()
            );
            assert_eq!(socket.close_code(), None);
        }
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r2990002_emotes_past_the_watchers_limits_are_dropped_silently_until_the_window_passes() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        let hand = hand_of(&watcher);
        let heard = || w.p1.of_type("spectatorEmote").len();
        let cooldown = ms(SPECTATOR_EMOTE_COOLDOWN_MS);
        let one_ms = Duration::from_millis(1);
        w.p1.clear();
        let first = Instant::now();

        watcher.send_json(emote(&hand[0])).await;
        settle().await;
        assert_eq!(heard(), 1);

        // Inside the cooldown: dropped, unanswered.
        tokio::time::sleep(cooldown - one_ms).await;
        watcher.send_json(emote(&hand[1])).await;
        settle().await;
        assert_eq!(heard(), 1, "inside the cooldown");

        // At the cooldown, and so on up to the window's cap.
        tokio::time::sleep(one_ms).await;
        for sent in 2..=SPECTATOR_EMOTE_WINDOW_MAX {
            watcher.send_json(emote(&hand[1])).await;
            settle().await;
            assert_eq!(heard(), sent, "emote {sent} of the window");
            tokio::time::sleep(cooldown).await;
        }

        // Past the cooldown, but the window holds its cap.
        watcher.send_json(emote(&hand[2])).await;
        settle().await;
        assert_eq!(heard(), SPECTATOR_EMOTE_WINDOW_MAX, "past the window's cap");

        // Once the first ages out of the window, one more goes.
        let window_ends = first + ms(SPECTATOR_EMOTE_WINDOW_MS);
        tokio::time::sleep_until(window_ends - one_ms).await;
        watcher.send_json(emote(&hand[2])).await;
        settle().await;
        assert_eq!(heard(), SPECTATOR_EMOTE_WINDOW_MAX, "the window has not passed");
        tokio::time::sleep(one_ms).await;
        watcher.send_json(emote(&hand[2])).await;
        settle().await;
        assert_eq!(heard(), SPECTATOR_EMOTE_WINDOW_MAX + 1, "the window passed");

        assert!(
            watcher.of_type("error").is_empty(),
            "dropped silently: {:?}",
            watcher.frames()
        );
        assert!(watcher.close_code().is_none());
        assert_eq!(
            w.p2.of_type("spectatorEmote").len(),
            SPECTATOR_EMOTE_WINDOW_MAX + 1
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r2990002_a_new_socket_of_the_watcher_keeps_its_limit() {
        let w = world(false).await;
        let first = w.watch(&w.watcher).await;
        let hand = hand_of(&first);
        w.p1.clear();
        first.send_json(emote(&hand[0])).await;
        settle().await;
        assert_eq!(w.p1.of_type("spectatorEmote").len(), 1);

        // The same account on a new socket, inside the cooldown: the same hand, the same limit.
        let second = w.watch(&w.watcher).await;
        assert_eq!(first.wait_closed(PROMPTLY).await, Some(1000), "replaced");
        assert_eq!(hand_of(&second), hand);
        second.send_json(emote(&hand[1])).await;
        settle().await;
        assert_eq!(w.p1.of_type("spectatorEmote").len(), 1, "inside the cooldown");

        tokio::time::sleep(ms(SPECTATOR_EMOTE_COOLDOWN_MS)).await;
        second.send_json(emote(&hand[1])).await;
        settle().await;
        assert_eq!(
            w.p1.of_type("spectatorEmote").last(),
            Some(&relayed(&w.watcher, &hand[1]))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r2990003_a_block_between_the_watcher_and_the_rival_keeps_its_emotes_from_the_rival_alone() {
        let (w, vic, sender, other) = two_watching().await;
        let hand = hand_of(&sender);
        // The watcher blocks the rival (uuid 12), and the other watcher blocks the watcher; neither
        // ends a watch (B46 ends one only between the watcher and the friend it watches).
        let (status, body) = api(
            &w.app,
            "POST",
            "/api/blocks",
            &w.watcher.token,
            json!({ "profileId": uuid(12) }),
        )
        .await;
        assert_eq!(status, 204, "{body}");
        block(&w.app, &vic, &w.watcher).await;
        settle().await;
        w.p1.clear();
        w.p2.clear();
        let other_from = other.received();

        sender.send_json(emote(&hand[0])).await;
        settle().await;

        assert_eq!(
            w.p1.of_type("spectatorEmote"),
            vec![relayed(&w.watcher, &hand[0])]
        );
        assert!(w.p2.of_type("spectatorEmote").is_empty(), "{:?}", w.p2.messages());
        assert!(other.of_type_since(other_from, "spectatorEmote").is_empty());
        for client in [&sender, &other] {
            assert!(client.close_code().is_none(), "the watch goes on");
            assert!(client.of_type("error").is_empty(), "{:?}", client.frames());
        }
        assert_eq!(w.app.matches.watcher_count(&w.match_id), 2);
    }
}

// What the record reuses: the views the seats were sent, encoded once and only for a watcher

mod the_record_reuses_the_seats_views {
    use super::*;

    impl World {
        fn actor(&self) -> jackioh_server::actor::match_actor::MatchActor {
            self.app.matches.get(&self.match_id).expect("the live match")
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_match_nobody_watches_encodes_no_watcher_frame() {
        let w = world(false).await;
        w.keep_both().await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + DELAY_SLACK).await;
        settle().await;
        assert_eq!(w.actor().spectate_frames_encoded(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_change_with_both_seats_connected_builds_two_views() {
        let w = world(false).await;
        let actor = w.actor();
        let built = actor.seat_views_built();
        let view = last_view_of(&w.p1);
        let keep: Vec<Value> = view["you"]["hand"]
            .as_array()
            .expect("a hand")
            .iter()
            .map(|card| card["instanceId"].clone())
            .collect();
        w.p1.receive_json(json!({
            "type": "action",
            "action": { "type": "mulligan", "keep": keep, "nonce": "keep-p1" },
        }));
        settle().await;
        assert_eq!(actor.seat_views_built(), built + 2);
        w.keep_both().await;
        settle().await;
        assert_eq!(
            actor.seat_views_built(),
            built + 4,
            "one more change, two more views"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_newcomer_is_sent_the_newest_due_view_at_once() {
        let w = world(false).await;
        w.keep_both().await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + DELAY_SLACK).await;
        assert_eq!(w.actor().spectate_frames_encoded(), 0);

        let watcher = w.watch(&w.watcher).await;

        let views = watcher.of_type("view");
        assert_eq!(views.len(), 1, "{:?}", watcher.frames());
        assert_eq!(views[0]["view"]["phase"], "main", "{}", views[0]);
        assert_eq!(w.actor().spectate_frames_encoded(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_watchers_frame_is_the_seats_own_view_with_no_legal_action_or_forecast() {
        let w = world(false).await;
        let watcher = w.watch(&w.watcher).await;
        tokio::time::sleep(BEFORE_THE_PLAYERS_ACT).await;
        w.keep_both().await;
        let seats = last_view_of(&w.p1);
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + DELAY_SLACK).await;
        settle().await;

        let frames = watcher.of_type("view");
        let shown = frames.last().expect("the watcher was sent a view");
        // The same pushed view, clock included.
        assert_eq!(shown["view"], seats, "{shown}");
        assert_eq!(shown["legal"], json!([]), "{shown}");
        assert!(shown.get("forecast").is_none(), "{shown}");
    }

    #[tokio::test(start_paused = true)]
    async fn two_watchers_of_one_seat_share_each_encode() {
        let w = world(false).await;
        let fan = account(&w.app, 21, "Fan").await;
        befriend(&w.app, &fan, &w.friend).await;
        let first = w.watch(&w.watcher).await;
        let second = w.watch(&fan).await;
        tokio::time::sleep(BEFORE_THE_PLAYERS_ACT).await;
        w.keep_both().await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + DELAY_SLACK).await;
        settle().await;

        let frames = first.of_type("view");
        assert!(frames.len() >= 2, "{:?}", first.frames());
        assert_eq!(second.of_type("view"), frames, "both are sent the same frames");
        assert_eq!(
            w.actor().spectate_frames_encoded(),
            u64::try_from(frames.len()).expect("a count"),
            "each frame encoded once, for both"
        );
    }
}
