//! R3214000: `/ws/social`, one live socket per signed-in tab, over the app on in-memory pipes
//! (`super::duos::serve`). It signs in as `/ws/match` does, sends the account's social read first, then a
//! `social`, `chat` or `friends` frame to each account a change concerns, rechecks its session every
//! `SOCIAL_SESSION_CHECK_SECONDS`, and is capped per account and per address apart from the other sockets.
//! R9530000: a `social` frame follows its change's answer, so a test counting frames from here on waits
//! for the ones owed first (`frames_sent`).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::testkit::clear_overrides;
use jackioh_run::puzzle::Tier;
use jackioh_server::actor::ws_server::{SOCIAL_PATH, WATCH_PATH, WS_CLOSE, WS_SUBPROTOCOL, bearer_protocol};
use jackioh_server::api::http::account_key;
use jackioh_server::app::{App, now_ms};
use jackioh_server::bot_api::people_store::BotChallengeRow;
use jackioh_server::config::{
    API_REQUESTS_PER_MINUTE, AUTH_SESSION_LIVE_CACHE_SECONDS, CHALLENGE_TTL_MS, MALFORMED_FRAMES_PER_WINDOW,
    RUSH_BATTLE_COUNTDOWN_MS, RUSH_BATTLE_POLL_MS, RUSH_BATTLE_WAIT_MS, RUSH_GRACE_MS, RUSH_STRIKES,
    SOCIAL_SESSION_CHECK_SECONDS, SOCIAL_SOCKETS_PER_ACCOUNT, WS_CLOSE_ADDRESS_FULL,
    WS_CLOSE_ADDRESS_FULL_REASON, WS_MAX_CONNECTIONS_PER_ADDRESS,
};
use jackioh_server::db::store::ProfileStatus;
use jackioh_server::puzzles::rush::RushKind;
use jackioh_server::social::live::{TOO_MANY_TABS, push_social};
use jackioh_shared::config::MS_PER_DAY;

use super::duos::{
    PROMPTLY, Served, WsClient, assert_refused_for_its_sign_in, ms, offers_without_a_credential, serve,
    settle,
};
use crate::support::common::{api, api_expect, app_with_accounts, mint_bot};
use crate::support::deps::{add_user, empty_test_app, fake_auth, record_logs};
use crate::support::engine::{
    TEST_GLITCH_SWAP, TEST_GLITCH_VOID, TEST_LETHAL, fake_deck, install_test_cards,
};
use crate::support::puzzles::seed;
use crate::support::store::{
    Account, account, befriend, fail_on, fake, q, record_calls, stop_failing, store, uuid,
};

/// RFC 6455 policy violation: past the malformed budget (R835002).
const CLOSE_POLICY_VIOLATED: u16 = 1008;

fn check_interval() -> Duration {
    Duration::from_secs(u64::try_from(SOCIAL_SESSION_CHECK_SECONDS).expect("a positive interval"))
}

async fn connected(served: &Served, who: &Account) -> WsClient {
    let client = served.connect(SOCIAL_PATH, &who.token).await;
    client
        .wait_for(0, PROMPTLY, |frame| frame["type"] == "social")
        .await
        .unwrap_or_else(|| panic!("no first social frame: {:?}", client.frames()));
    client
}

async fn next_social(client: &WsClient, from: usize) -> Value {
    client
        .wait_for(from, PROMPTLY, |frame| frame["type"] == "social")
        .await
        .unwrap_or_else(|| panic!("no social frame from {from}: {:?}", client.frames()))
        .2
}

/// R9530000: every `social` frame owed is sent and has reached its client.
async fn frames_sent(app: &App) {
    app.social.live.idle().await;
    settle().await;
}

async fn assert_told_nothing(client: &WsClient, from: usize, who: &str) {
    let told = client.wait_for(from, PROMPTLY, |_| true).await;
    assert!(told.is_none(), "{who} was told {:?}", client.frames());
}

async fn refusal(client: &WsClient) -> (Value, Option<u16>) {
    let (_, _, frame) = client
        .wait_for(0, PROMPTLY, |frame| frame["type"] == "error" && frame["code"] == "forbidden")
        .await
        .unwrap_or_else(|| panic!("no forbidden: {:?}", client.frames()));
    (frame, client.wait_closed(PROMPTLY).await)
}

fn len(list: &Value) -> usize {
    list.as_array().map_or(0, Vec::len)
}

async fn heartbeat(app: &Arc<App>, who: &Account) {
    api_expect(204, app, "POST", "/api/presence", &who.token, Value::Null).await;
}

async fn challenge(app: &Arc<App>, from: &Account, to: &Account) -> (String, String) {
    let (status, body) =
        api(app, "POST", "/api/challenges", &from.token, json!({ "mode": "random", "friendId": to.id }))
            .await;
    assert_eq!(status, 201, "{body}");
    (
        body["challengeId"].as_str().expect("a challenge id").to_string(),
        body["roomCode"].as_str().expect("a room code").to_string(),
    )
}

async fn three_friends(app: &Arc<App>) -> (Account, Account, Account) {
    jackioh_cards::register_all();
    let ana = account(app, 1, "Ana").await;
    let bob = account(app, 2, "Bob").await;
    let cy = account(app, 3, "Cy").await;
    befriend(app, &ana, &bob).await;
    befriend(app, &ana, &cy).await;
    befriend(app, &bob, &cy).await;
    for who in [&ana, &bob, &cy] {
        heartbeat(app, who).await;
    }
    (ana, bob, cy)
}

async fn set_status(app: &Arc<App>, profile_id: &str, status: ProfileStatus) {
    q!(app, profiles_set_status(profile_id, status));
}

mod r3214000_signing_in {
    //! The upgrade signs in as `/ws/match`'s does (R1379000, R2478000, §9.4's gate); the first frame is the
    //! social read.
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_socket_is_sent_its_own_social_read_and_only_jackioh_v1_is_echoed() {
        let (app, [ana]) = app_with_accounts(["Ana"]).await;
        let served = serve(&app);

        let offered = bearer_protocol(&ana.token);
        let (client, echoed) = served.connect_offering(SOCIAL_PATH, &[WS_SUBPROTOCOL, &offered]).await;
        assert_eq!(echoed.as_deref(), Some(WS_SUBPROTOCOL));
        let first = next_social(&client, 0).await;
        assert_eq!(
            first,
            json!({
                "type": "social",
                "incoming": [],
                "outgoing": [],
                "unread": {},
                "dailyWaiting": 0,
                "notificationsUnread": 0,
                "rush": { "incoming": [], "outgoing": [], "battle": null },
            })
        );
        assert!(client.close_code().is_none());
        for frame in client.frames() {
            let text = frame.to_string();
            assert!(!text.contains(&ana.token) && !text.contains(&offered), "{text}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_r1379000_a_socket_with_no_usable_credential_is_refused_with_4401() {
        let app = empty_test_app().await;
        let served = serve(&app);
        for offer in offers_without_a_credential() {
            let protocols: Vec<&str> = offer.iter().map(String::as_str).collect();
            let (client, _) = served.connect_offering(SOCIAL_PATH, &protocols).await;
            assert_refused_for_its_sign_in(&client, "token-expired").await;
            assert!(client.of_type("social").is_empty(), "{offer:?}: {:?}", client.frames());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_pending_or_banned_account_is_refused_with_4403() {
        let app = empty_test_app().await;
        let served = serve(&app);
        for (n, status, message) in [
            (1u32, "pending", "redeem an invite code to activate this account"),
            (2, "banned", "this account is banned"),
        ] {
            let user_id = format!("user-{n}");
            fake(&app).lock().await.seed_profile(json!({
                "id": uuid(n),
                "userId": user_id,
                "status": status,
            }));
            let token = add_user(&app, &user_id, &format!("{user_id}@example.test"), true);
            let client = served.connect(SOCIAL_PATH, &token).await;
            let (frame, close) = refusal(&client).await;
            assert_eq!(frame["message"], message, "{status}");
            assert_eq!(close, Some(WS_CLOSE.forbidden), "{status}");
            assert!(client.of_type("social").is_empty(), "{status}: {:?}", client.frames());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_r2478000_an_upgrade_past_the_accounts_budget_is_closed_with_4429() {
        let (app, [ana]) = app_with_accounts(["Ana"]).await;
        for _ in 0..API_REQUESTS_PER_MINUTE {
            assert!(app.limiter.allow(&account_key(&ana.id), now_ms()));
        }
        let served = serve(&app);
        let client = served.connect(SOCIAL_PATH, &ana.token).await;
        let (frame, close) = refusal(&client).await;
        assert_eq!(frame["message"], "too many requests; slow down");
        assert_eq!(close, Some(WS_CLOSE.rate_limited));
        assert!(client.of_type("social").is_empty(), "{:?}", client.frames());
    }
}

mod r3214000_what_is_pushed {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_challenge_and_its_answer_reach_its_two_accounts_and_no_one_else() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        let (challenge_id, _) = challenge(&app, &ana, &bob).await;
        let ana_read = next_social(&ana_ws, from_ana).await;
        assert_eq!(len(&ana_read["outgoing"]), 1, "{ana_read}");
        assert_eq!(ana_read["outgoing"][0]["challengeId"], challenge_id.as_str());
        assert_eq!(len(&ana_read["incoming"]), 0, "{ana_read}");
        let bob_read = next_social(&bob_ws, from_bob).await;
        assert_eq!(len(&bob_read["incoming"]), 1, "{bob_read}");
        assert_eq!(bob_read["incoming"][0]["challengeId"], challenge_id.as_str());
        assert_eq!(len(&bob_read["outgoing"]), 0, "{bob_read}");

        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        let (status, body) =
            api(&app, "POST", &format!("/api/challenges/{challenge_id}/decline"), &bob.token, Value::Null)
                .await;
        assert_eq!(status, 204, "{body}");
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&bob_ws, from_bob, "Bob")] {
            let read = next_social(client, from).await;
            assert_eq!((len(&read["incoming"]), len(&read["outgoing"])), (0, 0), "{who}: {read}");
        }
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9208000_a_refused_join_reaches_both_accounts() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        let from_bob = bob_ws.received();
        let (challenge_id, code) = challenge(&app, &ana, &bob).await;
        assert_eq!(len(&next_social(&bob_ws, from_bob).await["incoming"]), 1);
        // A token of Ana's, on probation as every new one is, is recorded as the challenge's maker.
        mint_bot(&app, &ana, &["play:casual"]).await;
        let token_id = q!(app, bot_tokens_list(&ana.id))[0].id.clone();
        q!(app, bot_challenges_insert(&BotChallengeRow { challenge_id, token_id, created_at: now_ms() }));
        frames_sent(&app).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());

        let path = format!("/api/rooms/{code}/join");
        let (status, body) = api(&app, "POST", &path, &bob.token, json!({ "mode": "random" })).await;
        assert_eq!(status, 404, "{body}");
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&bob_ws, from_bob, "Bob")] {
            let read = next_social(client, from).await;
            assert_eq!((len(&read["incoming"]), len(&read["outgoing"])), (0, 0), "{who}: {read}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r8359002_a_rush_challenge_reaches_its_two_accounts_alone() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());
        let path = "/api/puzzles/battles/challenges";
        let challenge = api_expect(201, &app, "POST", path, &ana.token, json!({ "friendId": bob.id })).await;
        let ana_read = next_social(&ana_ws, from_ana).await;
        assert_eq!(ana_read["rush"]["outgoing"][0]["challengeId"], challenge["challengeId"], "{ana_read}");
        let bob_read = next_social(&bob_ws, from_bob).await;
        assert_eq!(bob_read["rush"]["incoming"][0]["challengeId"], challenge["challengeId"], "{bob_read}");
        assert_eq!(len(&bob_read["incoming"]), 0, "no room to join: {bob_read}");

        frames_sent(&app).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        tokio::time::sleep(ms(CHALLENGE_TTL_MS)).await;
        for (client, from) in [(&ana_ws, from_ana), (&bob_ws, from_bob)] {
            let read = next_social(client, from).await;
            assert_eq!(read["rush"], json!({ "incoming": [], "outgoing": [], "battle": null }), "it lapsed");
        }
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    /// More puzzles than the strikes that end a run.
    async fn seed_rush(app: &App) {
        for k in 0..=usize::try_from(RUSH_STRIKES).expect("a count") {
            seed(app, &format!("puzzle-{k}"), Tier::Easy, f64::from(RushKind::Mixed.aim(k))).await;
        }
    }

    /// Asks the rated queue once.
    async fn queue(app: &Arc<App>, who: &Account) -> Value {
        api_expect(200, app, "POST", "/api/puzzles/battles/queue", &who.token, Value::Null).await
    }

    /// Crosses the whole of `battle`, asking the server nothing: `clients` are told nothing up to its deadline's
    /// grace, and just past it each is sent a frame naming no battle. Answers those frames.
    async fn told_once_time_is_up(app: &Arc<App>, battle: &str, clients: &[&WsClient]) -> Vec<Value> {
        let deadline = q!(app, battles_get(battle, false)).expect("the battle").deadline;
        tokio::time::sleep(ms(deadline - now_ms())).await;
        settle().await;
        let from: Vec<usize> = clients.iter().map(|client| client.received()).collect();
        tokio::time::sleep(ms(deadline + RUSH_GRACE_MS - now_ms())).await;
        settle().await;
        for (client, from) in clients.iter().zip(&from) {
            assert_eq!(client.received(), *from, "told before the time was up: {:?}", client.frames());
        }
        let mut frames = Vec::new();
        for (client, from) in clients.iter().zip(from) {
            let read = next_social(client, from).await;
            assert_eq!(read["rush"]["battle"], Value::Null, "{read}");
            frames.push(read);
        }
        frames
    }

    /// Ana's challenge accepted by Bob: the battle.
    async fn friends_battle(app: &Arc<App>, ana: &Account, bob: &Account) -> String {
        let path = "/api/puzzles/battles/challenges";
        let challenge = api_expect(201, app, "POST", path, &ana.token, json!({ "friendId": bob.id })).await;
        let id = challenge["challengeId"].as_str().expect("a challenge id");
        let path = format!("{path}/{id}/accept");
        let made = api_expect(200, app, "POST", &path, &bob.token, Value::Null).await;
        made["battleId"].as_str().expect("a battle id").to_string()
    }

    #[tokio::test(start_paused = true)]
    async fn r8359002_a_player_who_strikes_out_is_told_their_battle_is_over() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        seed_rush(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let battle = friends_battle(&app, &ana, &bob).await;
        let path = format!("/api/puzzles/battles/{battle}");
        let read = api_expect(200, &app, "GET", &path, &ana.token, Value::Null).await;
        let run = format!("/api/puzzles/rush/{}", read["you"]["runId"].as_str().expect("a run"));
        tokio::time::sleep(ms(RUSH_BATTLE_COUNTDOWN_MS)).await;
        settle().await;
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        for strike in 1..=RUSH_STRIKES {
            let state = api_expect(200, &app, "GET", &run, &ana.token, Value::Null).await;
            let miss = json!({ "k": state["k"], "log": [] });
            api_expect(200, &app, "POST", &format!("{run}/submit"), &ana.token, miss).await;
            if strike < RUSH_STRIKES {
                assert_told_nothing(&ana_ws, from_ana, "Ana").await;
            }
        }
        let read = next_social(&ana_ws, from_ana).await;
        assert_eq!(read["rush"]["battle"], Value::Null, "{read}");
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r8359002_an_abandoned_battle_leaves_both_players_sockets_once_its_time_is_up() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        seed_rush(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let from_cy = cy_ws.received();
        let battle = friends_battle(&app, &ana, &bob).await;
        told_once_time_is_up(&app, &battle, &[&ana_ws, &bob_ws]).await;
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r8359003_a_battle_with_a_simulated_opponent_ends_with_the_same_frame() {
        jackioh_cards::register_all();
        let (app, [ana, bob, dee]) = app_with_accounts(["Ana", "Bob", "Dee"]).await;
        seed_rush(&app).await;
        let served = serve(&app);
        let (ana_ws, dee_ws) = (connected(&served, &ana).await, connected(&served, &dee).await);

        assert_eq!(queue(&app, &ana).await["state"], "waiting");
        let battle = queue(&app, &bob).await["battleId"].as_str().expect("two pair").to_string();
        let person = told_once_time_is_up(&app, &battle, &[&ana_ws]).await;

        let asked = now_ms();
        let ghost = loop {
            let waited = now_ms() - asked;
            assert!(waited <= RUSH_BATTLE_WAIT_MS + RUSH_BATTLE_POLL_MS, "no opponent after {waited} ms");
            let answer = queue(&app, &dee).await;
            if let Some(battle) = answer["battleId"].as_str() {
                break battle.to_string();
            }
            tokio::time::sleep(ms(RUSH_BATTLE_POLL_MS)).await;
        };
        assert_eq!(told_once_time_is_up(&app, &ghost, &[&dee_ws]).await, person);
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_lapsed_challenge_leaves_both_sockets() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        challenge(&app, &ana, &bob).await;
        frames_sent(&app).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());

        tokio::time::sleep(ms(CHALLENGE_TTL_MS)).await;
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&bob_ws, from_bob, "Bob")] {
            let read = next_social(client, from).await;
            assert_eq!((len(&read["incoming"]), len(&read["outgoing"])), (0, 0), "{who}: {read}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_an_accepted_challenge_reaches_the_challenger_once_its_game_started() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let ana_ws = connected(&served, &ana).await;
        let from_ana = ana_ws.received();
        let (_, room_code) = challenge(&app, &ana, &bob).await;
        next_social(&ana_ws, from_ana).await;
        let from_ana = ana_ws.received();

        let body = api_expect(
            200,
            &app,
            "POST",
            &format!("/api/rooms/{room_code}/join"),
            &bob.token,
            json!({ "mode": "random" }),
        )
        .await;
        let read = next_social(&ana_ws, from_ana).await;
        assert_eq!(len(&read["outgoing"]), 0, "{read}");
        let me = api_expect(200, &app, "GET", "/api/auth/me", &ana.token, Value::Null).await;
        assert_eq!(me["currentMatchId"], body["matchId"], "{me}");
        assert!(me["currentMatchId"].is_string(), "{me}");
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_chat_message_reaches_its_two_accounts_and_carries_no_body() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        let words = "meet me in the arena at nine";
        api_expect(201, &app, "POST", &format!("/api/chat/{}", bob.id), &ana.token, json!({ "body": words }))
            .await;

        let (_, _, nudge) = bob_ws
            .wait_for(from_bob, PROMPTLY, |frame| frame["type"] == "chat")
            .await
            .unwrap_or_else(|| panic!("Bob: no chat frame: {:?}", bob_ws.frames()));
        assert_eq!(nudge, json!({ "type": "chat", "friendId": ana.id }));
        let read = next_social(&bob_ws, from_bob).await;
        assert_eq!(read["unread"], json!({ ana.id.clone(): 1 }), "{read}");
        let (_, _, nudge) = ana_ws
            .wait_for(from_ana, PROMPTLY, |frame| frame["type"] == "chat")
            .await
            .unwrap_or_else(|| panic!("Ana: no chat frame: {:?}", ana_ws.frames()));
        assert_eq!(nudge, json!({ "type": "chat", "friendId": bob.id }));
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
        for client in [&ana_ws, &bob_ws, &cy_ws] {
            for frame in client.frames() {
                assert!(!frame.to_string().contains(words), "{frame}");
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r9566000_a_message_sent_again_nudges_once() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        let from_bob = bob_ws.received();
        let path = format!("/api/chat/{}", bob.id);
        let body = json!({ "body": "gg", "id": "67e55044-10b1-426f-9247-bb680e5fe0c8" });
        api_expect(201, &app, "POST", &path, &ana.token, body.clone()).await;
        next_social(&bob_ws, from_bob).await;
        settle().await;

        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        api_expect(201, &app, "POST", &path, &ana.token, body).await;
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_read_reaches_only_its_reader_and_only_when_it_marked_one() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        api_expect(201, &app, "POST", &format!("/api/chat/{}", bob.id), &ana.token, json!({ "body": "hi" }))
            .await;
        frames_sent(&app).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());

        let conversation = format!("/api/chat/{}", ana.id);
        api_expect(200, &app, "GET", &conversation, &bob.token, Value::Null).await;
        let read = next_social(&bob_ws, from_bob).await;
        assert_eq!(read["unread"], json!({}), "{read}");
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;

        let from_bob = bob_ws.received();
        api_expect(200, &app, "GET", &conversation, &bob.token, Value::Null).await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_friends_list_changes_reach_both_and_a_block_of_a_stranger_tells_them_nothing() {
        let (app, [ana, bob, cy, dee]) = app_with_accounts(["Ana", "Bob", "Cy", "Dee"]).await;
        befriend(&app, &ana, &bob).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws, dee_ws) = (
            connected(&served, &ana).await,
            connected(&served, &bob).await,
            connected(&served, &cy).await,
            connected(&served, &dee).await,
        );
        let told_of_friends = |client: &WsClient, from: usize| client.of_type_since(from, "friends").len();

        let from: Vec<usize> =
            [&ana_ws, &bob_ws, &cy_ws, &dee_ws].iter().map(|client| client.received()).collect();
        api_expect(201, &app, "POST", "/api/friends/requests", &ana.token, json!({ "username": cy.name }))
            .await;
        settle().await;
        assert_eq!(told_of_friends(&ana_ws, from[0]), 1, "{:?}", ana_ws.frames());
        assert_eq!(told_of_friends(&cy_ws, from[2]), 1, "{:?}", cy_ws.frames());
        assert_told_nothing(&bob_ws, from[1], "Bob").await;
        assert_told_nothing(&dee_ws, from[3], "Dee").await;

        let (from_ana, from_dee) = (ana_ws.received(), dee_ws.received());
        api_expect(204, &app, "POST", "/api/blocks", &ana.token, json!({ "profileId": dee.id })).await;
        settle().await;
        assert_eq!(told_of_friends(&ana_ws, from_ana), 1, "{:?}", ana_ws.frames());
        assert_told_nothing(&dee_ws, from_dee, "Dee").await;

        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        api_expect(204, &app, "POST", "/api/blocks", &ana.token, json!({ "profileId": bob.id })).await;
        settle().await;
        assert_eq!(told_of_friends(&ana_ws, from_ana), 1, "{:?}", ana_ws.frames());
        assert_eq!(told_of_friends(&bob_ws, from_bob), 1, "{:?}", bob_ws.frames());
        next_social(&bob_ws, from_bob).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_hello_is_answered_with_a_social_read_and_junk_closes_past_the_budget() {
        let (app, [ana]) = app_with_accounts(["Ana"]).await;
        let served = serve(&app);
        let ana_ws = connected(&served, &ana).await;
        let from = ana_ws.received();

        ana_ws.send_json(json!({ "type": "hello" })).await;
        ana_ws.send_json(json!({ "type": "hello" })).await;
        next_social(&ana_ws, from).await;
        settle().await;
        assert_eq!(ana_ws.of_type_since(from, "social").len(), 1, "{:?}", ana_ws.frames());

        let from = ana_ws.received();
        for _ in 0..=MALFORMED_FRAMES_PER_WINDOW {
            ana_ws.send_text("not a hello").await;
        }
        assert_eq!(ana_ws.wait_closed(PROMPTLY).await, Some(CLOSE_POLICY_VIOLATED));
        let malformed = ana_ws.of_type_since(from, "error");
        assert!(
            !malformed.is_empty() && malformed.iter().all(|frame| frame["code"] == "malformed"),
            "{malformed:?}"
        );
    }
}

mod r3214000_the_session_while_open {
    //! The session is rechecked every `SOCIAL_SESSION_CHECK_SECONDS`, an R194 window at most.
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r3214000_a_revoked_session_is_closed_within_the_r194_window() {
        const { assert!(SOCIAL_SESSION_CHECK_SECONDS <= AUTH_SESSION_LIVE_CACHE_SECONDS) };
        let (app, [ana]) = app_with_accounts(["Ana"]).await;
        let served = serve(&app);
        let ana_ws = connected(&served, &ana).await;

        fake_auth(&app).revoke_token(&ana.token);
        assert_eq!(ana_ws.wait_closed(check_interval() + PROMPTLY).await, Some(WS_CLOSE.unauthorized));
        let refusal = ana_ws.of_type("error");
        assert_eq!(refusal.len(), 1, "{refusal:?}");
        assert_eq!(refusal[0]["code"], "forbidden");
        assert_eq!(refusal[0]["message"], "sign in first");
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_an_account_banned_while_open_is_closed_at_the_next_check() {
        let (app, [ana]) = app_with_accounts(["Ana"]).await;
        let served = serve(&app);
        let ana_ws = connected(&served, &ana).await;

        tokio::time::sleep(check_interval() * 2).await;
        assert!(ana_ws.close_code().is_none(), "{:?}", ana_ws.frames());

        set_status(&app, &ana.id, ProfileStatus::Banned).await;
        assert_eq!(ana_ws.wait_closed(check_interval() + PROMPTLY).await, Some(WS_CLOSE.forbidden));
        let refusal = ana_ws.of_type("error");
        assert_eq!(refusal.len(), 1, "{refusal:?}");
        assert_eq!(refusal[0]["message"], "this account is banned");
    }
}

mod r3214000_the_connection_limits {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r3214000_an_account_holds_at_most_social_sockets_per_account() {
        let (app, [ana, bob]) = app_with_accounts(["Ana", "Bob"]).await;
        let served = serve(&app);
        let mut held = Vec::new();
        for _ in 0..SOCIAL_SOCKETS_PER_ACCOUNT {
            held.push(connected(&served, &ana).await);
        }

        let past = served.connect(SOCIAL_PATH, &ana.token).await;
        let (frame, close) = refusal(&past).await;
        assert_eq!(frame["message"], TOO_MANY_TABS);
        assert_eq!(close, Some(WS_CLOSE.forbidden));
        assert!(past.of_type("social").is_empty(), "{:?}", past.frames());
        let _bob_ws = connected(&served, &bob).await;

        held.remove(0).hang_up().await;
        let _again = connected(&served, &ana).await;
        assert!(held.iter().all(|client| client.close_code().is_none()));
    }

    #[tokio::test(start_paused = true)]
    async fn r3214000_r9577000_social_sockets_count_apart_per_address_and_leave_other_slots_free() {
        let app = empty_test_app().await;
        let accounts_needed = WS_MAX_CONNECTIONS_PER_ADDRESS.div_ceil(SOCIAL_SOCKETS_PER_ACCOUNT);
        let mut accounts = Vec::new();
        for n in 0..=accounts_needed {
            let n = u32::try_from(n).expect("a few accounts") + 1;
            accounts.push(account(&app, n, "Ana").await);
        }
        let served = serve(&app);
        let mut held = Vec::new();
        for k in 0..WS_MAX_CONNECTIONS_PER_ADDRESS {
            held.push(connected(&served, &accounts[k / SOCIAL_SOCKETS_PER_ACCOUNT]).await);
        }

        // One more account than the address may hold is told so, on a socket it can read.
        let newcomer = &accounts[accounts_needed];
        let past = served.connect(SOCIAL_PATH, &newcomer.token).await;
        let (frame, close) = refusal(&past).await;
        assert_eq!(frame["message"], WS_CLOSE_ADDRESS_FULL_REASON);
        assert_eq!(close, Some(WS_CLOSE_ADDRESS_FULL));
        // Match, co-op and watch sockets of an address are counted apart, so idle tabs take none.
        let watching = served.connect(WATCH_PATH, &newcomer.token).await;
        tokio::time::sleep(PROMPTLY).await;
        assert!(watching.close_code().is_none(), "{:?}", watching.frames());
        assert!(held.iter().all(|client| client.close_code().is_none()));
    }
}

mod r3730000_lobbies {
    //! A private lobby's changes reach its members alone (R3730000), an invite the friend alone (R3730005),
    //! as a bare word over `/ws/social`.
    use super::*;

    async fn next_of(client: &WsClient, from: usize, kind: &str, who: &str) -> Value {
        client
            .wait_for(from, PROMPTLY, |frame| frame["type"] == kind)
            .await
            .unwrap_or_else(|| panic!("{who}: no {kind} frame: {:?}", client.frames()))
            .2
    }

    #[tokio::test(start_paused = true)]
    async fn r3730000_every_lobby_change_reaches_its_members_alone() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let (status, body) =
            api(&app, "POST", "/api/lobbies", &ana.token, json!({ "format": "duel", "mode": "random" }))
                .await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a lobby code").to_string();
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        api_expect(200, &app, "POST", &format!("/api/lobbies/{code}/enter"), &bob.token, Value::Null).await;
        let word = json!({ "type": "lobby", "code": code });
        assert_eq!(next_of(&ana_ws, from_ana, "lobby", "Ana").await, word);
        assert_eq!(next_of(&bob_ws, from_bob, "lobby", "Bob").await, word);
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;

        let from_bob = bob_ws.received();
        api_expect(204, &app, "POST", &format!("/api/lobbies/{code}/leave"), &bob.token, Value::Null).await;
        assert_eq!(next_of(&bob_ws, from_bob, "lobby", "Bob").await, word);
    }

    // #5005 (J19): an account's deletion takes its lobbies (0090's cascade), so their other members are told.
    #[tokio::test(start_paused = true)]
    async fn r3730000_an_account_deletion_closes_its_lobbies_and_tells_their_members() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, cy_ws) = (connected(&served, &ana).await, connected(&served, &cy).await);
        let (status, body) =
            api(&app, "POST", "/api/lobbies", &ana.token, json!({ "format": "duel", "mode": "random" }))
                .await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a lobby code").to_string();
        api_expect(200, &app, "POST", &format!("/api/lobbies/{code}/enter"), &bob.token, Value::Null).await;
        let word = json!({ "type": "lobby", "code": code });
        assert_eq!(next_of(&ana_ws, 0, "lobby", "Ana").await, word);
        let (from_ana, from_cy) = (ana_ws.received(), cy_ws.received());

        api_expect(204, &app, "DELETE", "/api/account", &bob.token, Value::Null).await;

        assert_eq!(next_of(&ana_ws, from_ana, "lobby", "Ana").await, word);
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
        api_expect(404, &app, "GET", &format!("/api/lobbies/{code}"), &ana.token, Value::Null).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r4072000_the_move_reaches_every_member() {
        // R4072000: the move onto the running catalog tells every member.
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let (status, body) =
            api(&app, "POST", "/api/lobbies", &ana.token, json!({ "format": "duel", "mode": "random" }))
                .await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a lobby code").to_string();
        api_expect(200, &app, "POST", &format!("/api/lobbies/{code}/enter"), &bob.token, Value::Null).await;
        for who in [&ana, &bob] {
            let (status, body) = api(
                &app,
                "POST",
                &format!("/api/lobbies/{code}/pick"),
                &who.token,
                json!({ "mode": "random" }),
            )
            .await;
            assert_eq!(status, 204, "{body}");
            api_expect(
                204,
                &app,
                "POST",
                &format!("/api/lobbies/{code}/ready"),
                &who.token,
                json!({ "ready": true }),
            )
            .await;
        }
        let lobby = store!(&app, tx => tx.lobbies_get(&code).await.expect("lobbies.get")).expect("the lobby");
        let rev = lobby.rev;
        let mut aged = lobby.clone();
        aged.catalog_version = "v-before-the-deploy".to_string();
        assert!(store!(&app, tx => tx.lobbies_update(&aged, rev).await.expect("lobbies.update")));
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        api_expect(200, &app, "GET", &format!("/api/lobbies/{code}"), &ana.token, Value::Null).await;
        let word = json!({ "type": "lobby", "code": code });
        assert_eq!(next_of(&ana_ws, from_ana, "lobby", "Ana").await, word);
        assert_eq!(next_of(&bob_ws, from_bob, "lobby", "Bob").await, word);
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r3730005_an_invite_reaches_the_friend_alone() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/lobbies",
            &ana.token,
            json!({ "format": "coop", "difficulty": "medium" }),
        )
        .await;
        let code = body["code"].as_str().expect("a lobby code").to_string();
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        api_expect(
            204,
            &app,
            "POST",
            &format!("/api/lobbies/{code}/invite"),
            &ana.token,
            json!({ "profileId": bob.id }),
        )
        .await;
        assert_eq!(
            next_of(&bob_ws, from_bob, "lobbyInvite", "Bob").await,
            json!({
                "type": "lobbyInvite",
                "code": code,
                "format": "coop",
                "from": { "profileId": ana.id, "username": ana.name },
            })
        );
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }
}

mod r5476000_invite_gone {
    //! R5476000: closing a lobby, starting its game or its expiring unstarted (R7642000) tells every invited
    //! non-member friend `lobbyInviteGone`, then their new count. A refused Start sends nothing.
    use jackioh_server::api::retention::sweep_lobbies;
    use jackioh_server::lobby::store::Lobby;

    use super::*;

    async fn next_of(client: &WsClient, from: usize, kind: &str, who: &str) -> Value {
        client
            .wait_for(from, PROMPTLY, |frame| frame["type"] == kind)
            .await
            .unwrap_or_else(|| panic!("{who}: no {kind} frame: {:?}", client.frames()))
            .2
    }

    #[tokio::test(start_paused = true)]
    async fn r5476000_a_close_sends_lobby_invite_gone_and_a_new_count() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        // Mark Bob's feed read so the invite is the only unread row, waiting out the read's own social frame.
        let from_bob = bob_ws.received();
        api_expect(200, &app, "POST", "/api/notifications/read", &bob.token, Value::Null).await;
        assert_eq!(next_social(&bob_ws, from_bob).await["notificationsUnread"], 0);
        let (status, body) =
            api(&app, "POST", "/api/lobbies", &ana.token, json!({ "format": "duel", "mode": "random" }))
                .await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a lobby code").to_string();
        let from_bob = bob_ws.received();

        api_expect(
            204,
            &app,
            "POST",
            &format!("/api/lobbies/{code}/invite"),
            &ana.token,
            json!({ "profileId": bob.id }),
        )
        .await;
        assert_eq!(
            next_of(&bob_ws, from_bob, "lobbyInvite", "Bob").await,
            json!({
                "type": "lobbyInvite",
                "code": code,
                "format": "duel",
                "from": { "profileId": ana.id, "username": ana.name },
            })
        );
        assert_eq!(next_social(&bob_ws, from_bob).await["notificationsUnread"], 1);
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());

        api_expect(204, &app, "POST", &format!("/api/lobbies/{code}/leave"), &ana.token, Value::Null).await;
        assert_eq!(
            next_of(&bob_ws, from_bob, "lobbyInviteGone", "Bob").await,
            json!({ "type": "lobbyInviteGone", "code": code }),
        );
        assert_eq!(next_social(&bob_ws, from_bob).await["notificationsUnread"], 0);
        assert!(
            ana_ws.of_type_since(from_ana, "lobbyInviteGone").is_empty(),
            "Ana was told {:?}",
            ana_ws.frames()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r5476000_a_start_sends_it_to_the_unseated_invitee_alone() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        // Mark Cy's feed read first, as the close test does for Bob.
        let from_cy = cy_ws.received();
        api_expect(200, &app, "POST", "/api/notifications/read", &cy.token, Value::Null).await;
        assert_eq!(next_social(&cy_ws, from_cy).await["notificationsUnread"], 0);
        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/lobbies",
            &ana.token,
            json!({ "format": "coop", "difficulty": "medium" }),
        )
        .await;
        let code = body["code"].as_str().expect("a lobby code").to_string();
        let from_cy = cy_ws.received();

        api_expect(
            204,
            &app,
            "POST",
            &format!("/api/lobbies/{code}/invite"),
            &ana.token,
            json!({ "profileId": cy.id }),
        )
        .await;
        assert_eq!(
            next_of(&cy_ws, from_cy, "lobbyInvite", "Cy").await,
            json!({
                "type": "lobbyInvite",
                "code": code,
                "format": "coop",
                "from": { "profileId": ana.id, "username": ana.name },
            })
        );
        assert_eq!(next_social(&cy_ws, from_cy).await["notificationsUnread"], 1);
        api_expect(200, &app, "POST", &format!("/api/lobbies/{code}/enter"), &bob.token, Value::Null).await;
        for who in [&ana, &bob] {
            let (status, body) = api(
                &app,
                "POST",
                &format!("/api/lobbies/{code}/pick"),
                &who.token,
                json!({ "random": true }),
            )
            .await;
            assert_eq!(status, 204, "{body}");
            api_expect(
                204,
                &app,
                "POST",
                &format!("/api/lobbies/{code}/ready"),
                &who.token,
                json!({ "ready": true }),
            )
            .await;
        }
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        api_expect(200, &app, "POST", &format!("/api/lobbies/{code}/start"), &ana.token, Value::Null).await;
        assert_eq!(
            next_of(&cy_ws, from_cy, "lobbyInviteGone", "Cy").await,
            json!({ "type": "lobbyInviteGone", "code": code }),
        );
        assert_eq!(next_social(&cy_ws, from_cy).await["notificationsUnread"], 0);
        assert!(
            ana_ws.of_type_since(from_ana, "lobbyInviteGone").is_empty(),
            "Ana was told {:?}",
            ana_ws.frames()
        );
        assert!(
            bob_ws.of_type_since(from_bob, "lobbyInviteGone").is_empty(),
            "Bob was told {:?}",
            bob_ws.frames()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r5476000_a_refused_start_sends_nothing() {
        let app = empty_test_app().await;
        let (ana, _bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, cy_ws) = (connected(&served, &ana).await, connected(&served, &cy).await);
        // Mark Cy's feed read first, so the invite's frames are the last Cy heard before the refused Start.
        let from_cy = cy_ws.received();
        api_expect(200, &app, "POST", "/api/notifications/read", &cy.token, Value::Null).await;
        assert_eq!(next_social(&cy_ws, from_cy).await["notificationsUnread"], 0);
        let (status, body) =
            api(&app, "POST", "/api/lobbies", &ana.token, json!({ "format": "duel", "mode": "random" }))
                .await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a lobby code").to_string();
        let from_cy = cy_ws.received();

        api_expect(
            204,
            &app,
            "POST",
            &format!("/api/lobbies/{code}/invite"),
            &ana.token,
            json!({ "profileId": cy.id }),
        )
        .await;
        assert_eq!(
            next_of(&cy_ws, from_cy, "lobbyInvite", "Cy").await,
            json!({
                "type": "lobbyInvite",
                "code": code,
                "format": "duel",
                "from": { "profileId": ana.id, "username": ana.name },
            })
        );
        frames_sent(&app).await;
        let (from_ana, from_cy) = (ana_ws.received(), cy_ws.received());

        // The guest seat is empty, so the Start is refused and the lobby given back: nothing new
        // for Cy or Ana.
        let body =
            api_expect(409, &app, "POST", &format!("/api/lobbies/{code}/start"), &ana.token, Value::Null)
                .await;
        assert_eq!(body["error"]["details"]["reason"], "not_ready", "{body}");
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
    }

    /// Ana's duel lobby with Bob invited, Bob's invite frames and count waited out; its code.
    async fn invited_lobby(app: &Arc<App>, ana: &Account, bob: &Account, bob_ws: &WsClient) -> String {
        let from_bob = bob_ws.received();
        api_expect(200, app, "POST", "/api/notifications/read", &bob.token, Value::Null).await;
        assert_eq!(next_social(bob_ws, from_bob).await["notificationsUnread"], 0);
        let body = api_expect(
            201,
            app,
            "POST",
            "/api/lobbies",
            &ana.token,
            json!({ "format": "duel", "mode": "random" }),
        )
        .await;
        let code = body["code"].as_str().expect("a lobby code").to_string();
        let from_bob = bob_ws.received();
        api_expect(
            204,
            app,
            "POST",
            &format!("/api/lobbies/{code}/invite"),
            &ana.token,
            json!({ "profileId": bob.id }),
        )
        .await;
        next_of(bob_ws, from_bob, "lobbyInvite", "Bob").await;
        assert_eq!(next_social(bob_ws, from_bob).await["notificationsUnread"], 1);
        code
    }

    /// The lobby's expiry moved into the past, and its game marked started when `started`.
    async fn expire(app: &Arc<App>, code: &str, started: bool) {
        let read: Lobby = q!(app, lobbies_get(code)).expect("the lobby");
        let mut next = read.clone();
        next.rev = read.rev + 1;
        next.expires_at = now_ms() - 1;
        next.started_at = started.then(|| now_ms() - 2);
        assert!(q!(app, lobbies_update(&next, read.rev)));
    }

    #[tokio::test(start_paused = true)]
    async fn r7642000_an_expiring_lobby_sends_lobby_invite_gone_and_a_new_count() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        let code = invited_lobby(&app, &ana, &bob, &bob_ws).await;
        expire(&app, &code, false).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());

        assert_eq!(sweep_lobbies(&app).await.expect("the lobby sweep"), 1);
        assert_eq!(
            next_of(&bob_ws, from_bob, "lobbyInviteGone", "Bob").await,
            json!({ "type": "lobbyInviteGone", "code": code }),
        );
        assert_eq!(next_social(&bob_ws, from_bob).await["notificationsUnread"], 0);
        assert!(
            ana_ws.of_type_since(from_ana, "lobbyInviteGone").is_empty(),
            "Ana was told {:?}",
            ana_ws.frames()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r7642000_a_lobby_reaped_by_a_new_lobby_sends_lobby_invite_gone() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let bob_ws = connected(&served, &bob).await;
        let code = invited_lobby(&app, &ana, &bob, &bob_ws).await;
        expire(&app, &code, false).await;
        let from_bob = bob_ws.received();

        api_expect(
            201,
            &app,
            "POST",
            "/api/lobbies",
            &ana.token,
            json!({ "format": "duel", "mode": "random" }),
        )
        .await;
        assert_eq!(
            next_of(&bob_ws, from_bob, "lobbyInviteGone", "Bob").await,
            json!({ "type": "lobbyInviteGone", "code": code }),
        );
        assert_eq!(next_social(&bob_ws, from_bob).await["notificationsUnread"], 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r7642000_an_expired_started_lobby_sends_nothing_again() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let bob_ws = connected(&served, &bob).await;
        let code = invited_lobby(&app, &ana, &bob, &bob_ws).await;
        expire(&app, &code, true).await;
        let from_bob = bob_ws.received();

        assert_eq!(sweep_lobbies(&app).await.expect("the lobby sweep"), 1);
        // A read's own social frame comes after anything the sweep sent, so Bob has heard it all by then.
        api_expect(200, &app, "POST", "/api/notifications/read", &bob.token, Value::Null).await;
        assert_eq!(next_social(&bob_ws, from_bob).await["notificationsUnread"], 0);
        assert!(
            bob_ws.of_type_since(from_bob, "lobbyInviteGone").is_empty(),
            "Bob was told {:?}",
            bob_ws.frames()
        );
    }
}

mod r4039000_frames {
    //! R4039000: a feed row reaches each of the account's sockets as a `notification` frame, the social read
    //! after it, and no other account's.
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r4039000_a_notification_reaches_every_socket_of_its_account_alone() {
        let (app, [ana, bob, cy]) = app_with_accounts(["Ana", "Bob", "Cy"]).await;
        let served = serve(&app);
        let (bob_one, bob_two, ana_ws, cy_ws) = (
            connected(&served, &bob).await,
            connected(&served, &bob).await,
            connected(&served, &ana).await,
            connected(&served, &cy).await,
        );
        let from: Vec<usize> =
            [&bob_one, &bob_two, &ana_ws, &cy_ws].iter().map(|client| client.received()).collect();

        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/friends/requests",
            &ana.token,
            json!({ "username": bob.name }),
        )
        .await;
        let request_id = body["requestId"].as_str().expect("a request id").to_string();
        for (client, at) in [(&bob_one, from[0]), (&bob_two, from[1])] {
            let (index, _, frame) = client
                .wait_for(at, PROMPTLY, |frame| frame["type"] == "notification")
                .await
                .unwrap_or_else(|| panic!("Bob: no notification frame: {:?}", client.frames()));
            assert_eq!(
                frame,
                json!({
                    "type": "notification",
                    "notification": {
                        "id": frame["notification"]["id"],
                        "kind": "friendRequest",
                        "actor": { "profileId": ana.id, "username": ana.name },
                        "subject": request_id,
                        "payload": {},
                        "createdAt": frame["notification"]["createdAt"],
                        "read": false,
                    },
                })
            );
            assert_eq!(next_social(client, index).await["notificationsUnread"], 1);
        }
        settle().await;
        for (client, at, who) in [(&ana_ws, from[2], "Ana"), (&cy_ws, from[3], "Cy")] {
            assert!(
                client.of_type_since(at, "notification").is_empty(),
                "{who} was told {:?}",
                client.frames()
            );
        }
        assert_told_nothing(&cy_ws, from[3], "Cy").await;
    }
}

mod r4233000_push {
    //! R4233000: a mark that changes a row pushes the owner's social frame, the new count, to its sockets.
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r4233000_a_mark_pushes_the_new_count() {
        let (app, [ana, bob]) = app_with_accounts(["Ana", "Bob"]).await;
        let served = serve(&app);
        let (_ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);

        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/friends/requests",
            &ana.token,
            json!({ "username": bob.name }),
        )
        .await;
        let request_id = body["requestId"].as_str().expect("a request id").to_string();
        let from = bob_ws.received();
        bob_ws
            .wait_for(from, PROMPTLY, |frame| frame["type"] == "notification")
            .await
            .unwrap_or_else(|| panic!("Bob: no notification frame: {:?}", bob_ws.frames()));
        assert_eq!(next_social(&bob_ws, from).await["notificationsUnread"], 1);

        // Bob accepts: answering marks the row and pushes his count of none, and nothing else.
        let from = bob_ws.received();
        let (status, body) =
            api(&app, "POST", &format!("/api/friends/requests/{request_id}/accept"), &bob.token, Value::Null)
                .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(next_social(&bob_ws, from).await["notificationsUnread"], 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r4233000_a_board_read_pushes_the_new_count() {
        use jackioh_server::config::NOTIFICATIONS_KEEP;
        use jackioh_server::notifications::store::{NewNotification, NotificationKind};

        let (app, [ana, bob]) = app_with_accounts(["Ana", "Bob"]).await;
        befriend(&app, &ana, &bob).await;

        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/daily/challenges",
            &ana.token,
            json!({ "friendId": bob.id, "mode": "random", "perMoveDays": 3 }),
        )
        .await;
        let challenge_id = body["id"].as_str().expect("a challenge id").to_string();
        let body = api_expect(
            201,
            &app,
            "POST",
            &format!("/api/daily/challenges/{challenge_id}/accept"),
            &bob.token,
            json!({ "mode": "random" }),
        )
        .await;
        let match_id = body["matchId"].as_str().expect("a match id").to_string();

        // One unread `dailyMove` row, as a handed-over move writes it; only opening the board pushes.
        let mut tx = app.db.begin(None).await.expect("a store transaction begins");
        tx.notifications_add(
            &NewNotification {
                profile_id: bob.id.clone(),
                kind: NotificationKind::DailyMove,
                actor_id: Some(ana.id.clone()),
                subject: Some(match_id.clone()),
                payload: json!({}),
                created_at: now_ms(),
                read: false,
            },
            NOTIFICATIONS_KEEP,
        )
        .await
        .expect("the row is written");
        tx.commit().await.expect("the row commits");
        let social = api_expect(200, &app, "GET", "/api/social", &bob.token, Value::Null).await;
        assert_eq!(social["notificationsUnread"], 1);

        let served = serve(&app);
        let bob_ws = connected(&served, &bob).await;

        // Bob opens the board: the read marks the row and pushes his count of none, nothing else.
        let from = bob_ws.received();
        api_expect(200, &app, "GET", &format!("/api/daily/games/{match_id}"), &bob.token, Value::Null).await;
        assert_eq!(next_social(&bob_ws, from).await["notificationsUnread"], 0);

        let from = bob_ws.received();
        api_expect(200, &app, "GET", &format!("/api/daily/games/{match_id}"), &bob.token, Value::Null).await;
        assert_told_nothing(&bob_ws, from, "Bob").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r4233000_a_mark_reaches_every_socket_of_its_account() {
        let (app, [ana, bob]) = app_with_accounts(["Ana", "Bob"]).await;
        let served = serve(&app);
        let tabs = [connected(&served, &bob).await, connected(&served, &bob).await];
        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/friends/requests",
            &ana.token,
            json!({ "username": bob.name }),
        )
        .await;
        let request_id = body["requestId"].as_str().expect("a request id").to_string();
        for tab in &tabs {
            let from = 0;
            tab.wait_for(from, PROMPTLY, |frame| frame["type"] == "notification")
                .await
                .unwrap_or_else(|| panic!("a tab of Bob's: no notification frame: {:?}", tab.frames()));
        }
        frames_sent(&app).await;

        let from: Vec<usize> = tabs.iter().map(WsClient::received).collect();
        let (status, body) =
            api(&app, "POST", &format!("/api/friends/requests/{request_id}/accept"), &bob.token, Value::Null)
                .await;
        assert_eq!(status, 200, "{body}");
        for (tab, from) in tabs.iter().zip(from) {
            assert_eq!(next_social(tab, from).await["notificationsUnread"], 0);
        }
    }

    /// #4291 (F2): a daily game's ending told to the player who conceded it is written read, so only the
    /// other player's socket gets a `notification`.
    #[tokio::test(start_paused = true)]
    async fn r4233000_a_conceders_own_ended_row_sends_them_no_notification() {
        let (app, [ana, bob]) = app_with_accounts(["Ana", "Bob"]).await;
        befriend(&app, &ana, &bob).await;
        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/daily/challenges",
            &ana.token,
            json!({ "friendId": bob.id, "mode": "random", "perMoveDays": 3 }),
        )
        .await;
        let challenge_id = body["id"].as_str().expect("a challenge id").to_string();
        let body = api_expect(
            201,
            &app,
            "POST",
            &format!("/api/daily/challenges/{challenge_id}/accept"),
            &bob.token,
            json!({ "mode": "random" }),
        )
        .await;
        let match_id = body["matchId"].as_str().expect("a match id").to_string();
        let game =
            api_expect(200, &app, "GET", &format!("/api/daily/games/{match_id}"), &bob.token, Value::Null)
                .await;

        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        let (ana_from, bob_from) = (ana_ws.received(), bob_ws.received());
        api_expect(
            200,
            &app,
            "POST",
            &format!("/api/daily/games/{match_id}/actions"),
            &bob.token,
            json!({ "after": game["seq"], "nonce": "concede", "action": { "type": "concede" } }),
        )
        .await;
        let (_, _, told) = ana_ws
            .wait_for(ana_from, PROMPTLY, |frame| frame["type"] == "notification")
            .await
            .unwrap_or_else(|| panic!("Ana: no notification frame: {:?}", ana_ws.frames()));
        assert_eq!(told["notification"]["kind"], "dailyEnded", "{told}");
        assert!(
            bob_ws.wait_for(bob_from, PROMPTLY, |frame| frame["type"] == "notification").await.is_none(),
            "Bob was told of his own concession: {:?}",
            bob_ws.frames()
        );
    }
}

mod r4348000_block_push {
    //! R4348000: a block deletes the notifications between the two either way, and each one's sockets get the
    //! new count.
    use super::*;

    /// `from` befriends then unfriends `to`: `to`'s `friendAccepted` row stays unread for `from`. (A
    /// cancelled request's row counts nowhere, R5535000.)
    async fn befriend_and_unfriend(app: &Arc<App>, from: &Account, to: &Account) {
        befriend(app, from, to).await;
        api_expect(204, app, "DELETE", &format!("/api/friends/{}", to.id), &from.token, Value::Null).await;
    }

    /// R4348000: a block removing only notifications pushes both counts and leaves a third party's row
    /// counted (#4550, docs/implicit-states.md §11 F30).
    #[tokio::test(start_paused = true)]
    async fn r4348000_a_block_that_removes_only_notifications_pushes_both_the_new_count() {
        let (app, [ana, bob, cy]) = app_with_accounts(["Ana", "Bob", "Cy"]).await;
        befriend_and_unfriend(&app, &ana, &bob).await;
        befriend_and_unfriend(&app, &bob, &ana).await;
        api_expect(201, &app, "POST", "/api/friends/requests", &cy.token, json!({ "username": ana.name }))
            .await;

        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        assert_eq!(next_social(&ana_ws, 0).await["notificationsUnread"], 2);
        assert_eq!(next_social(&bob_ws, 0).await["notificationsUnread"], 1);

        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        api_expect(204, &app, "POST", "/api/blocks", &ana.token, json!({ "profileId": bob.id })).await;
        assert_eq!(next_social(&ana_ws, from_ana).await["notificationsUnread"], 1);
        assert_eq!(next_social(&bob_ws, from_bob).await["notificationsUnread"], 0);
    }
}

mod r5535000_gone {
    //! R5535000: a cancelled friend request or daily challenge sends its recipient's sockets
    //! `notificationGone`, then the new count; the sender hears nothing.
    use super::*;

    /// `client` is sent `gone` from `from` on, then a `social` frame counting `unread`.
    async fn gone_then_count(client: &WsClient, from: usize, gone: Value, unread: i64, who: &str) {
        let (at, _, frame) = client
            .wait_for(from, PROMPTLY, |frame| frame["type"] == "notificationGone")
            .await
            .unwrap_or_else(|| panic!("{who}: no notificationGone frame: {:?}", client.frames()));
        assert_eq!(frame, gone, "{who}");
        let frames = client.frames();
        assert!(
            frames[from..at].iter().all(|frame| frame["type"] != "social"),
            "{who} heard the count before the toast went: {frames:?}"
        );
        assert_eq!(next_social(client, at).await["notificationsUnread"], unread, "{who}");
    }

    #[tokio::test(start_paused = true)]
    async fn r5535000_a_friend_request_cancel_sends_notification_gone_then_the_new_count() {
        let (app, [ana, bob]) = app_with_accounts(["Ana", "Bob"]).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);

        let from_bob = bob_ws.received();
        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/friends/requests",
            &ana.token,
            json!({ "username": bob.name }),
        )
        .await;
        let request_id = body["requestId"].as_str().expect("a request id").to_string();
        let (at, _, _) = bob_ws
            .wait_for(from_bob, PROMPTLY, |frame| frame["type"] == "notification")
            .await
            .unwrap_or_else(|| panic!("Bob: no notification frame: {:?}", bob_ws.frames()));
        assert_eq!(next_social(&bob_ws, at).await["notificationsUnread"], 1);

        frames_sent(&app).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        let (status, body) =
            api(&app, "DELETE", &format!("/api/friends/requests/{request_id}"), &ana.token, Value::Null)
                .await;
        assert_eq!(status, 204, "{body}");
        gone_then_count(
            &bob_ws,
            from_bob,
            json!({ "type": "notificationGone", "kind": "friendRequest", "subject": request_id }),
            0,
            "Bob",
        )
        .await;
        settle().await;
        assert!(
            ana_ws.of_type_since(from_ana, "notificationGone").is_empty(),
            "Ana was told {:?}",
            ana_ws.frames()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r5535000_a_daily_challenge_cancel_sends_notification_gone_then_the_new_count() {
        let (app, [ana, bob]) = app_with_accounts(["Ana", "Bob"]).await;
        befriend(&app, &ana, &bob).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);

        // Ana challenges Bob: he hears the row and a count of one.
        let from_bob = bob_ws.received();
        let body = api_expect(
            201,
            &app,
            "POST",
            "/api/daily/challenges",
            &ana.token,
            json!({ "friendId": bob.id, "mode": "random", "perMoveDays": 3 }),
        )
        .await;
        let challenge_id = body["id"].as_str().expect("a challenge id").to_string();
        let (at, _, _) = bob_ws
            .wait_for(from_bob, PROMPTLY, |frame| frame["type"] == "notification")
            .await
            .unwrap_or_else(|| panic!("Bob: no notification frame: {:?}", bob_ws.frames()));
        assert_eq!(next_social(&bob_ws, at).await["notificationsUnread"], 1);

        frames_sent(&app).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        let (status, body) =
            api(&app, "DELETE", &format!("/api/daily/challenges/{challenge_id}"), &ana.token, Value::Null)
                .await;
        assert_eq!(status, 204, "{body}");
        gone_then_count(
            &bob_ws,
            from_bob,
            json!({ "type": "notificationGone", "kind": "dailyChallenge", "subject": challenge_id }),
            0,
            "Bob",
        )
        .await;
        settle().await;
        assert!(
            ana_ws.of_type_since(from_ana, "notificationGone").is_empty(),
            "Ana was told {:?}",
            ana_ws.frames()
        );
    }
}

mod r5604000_gone {
    //! R5604000: a replay share taken back sends the friend's sockets `notificationGone`, then the new count;
    //! the sharer hears nothing, nor anyone when no share was held.
    use super::*;
    use crate::support::store::from;
    use jackioh_server::db::store::{MatchActionRow, MatchRow};

    /// `client` is sent `gone` from `from` on, then a `social` frame counting `unread`.
    async fn gone_then_count(client: &WsClient, from: usize, gone: Value, unread: i64, who: &str) {
        let (at, _, frame) = client
            .wait_for(from, PROMPTLY, |frame| frame["type"] == "notificationGone")
            .await
            .unwrap_or_else(|| panic!("{who}: no notificationGone frame: {:?}", client.frames()));
        assert_eq!(frame, gone, "{who}");
        let frames = client.frames();
        assert!(
            frames[from..at].iter().all(|frame| frame["type"] != "social"),
            "{who} heard the count before the toast went: {frames:?}"
        );
        assert_eq!(next_social(client, at).await["notificationsUnread"], unread, "{who}");
    }

    /// A finished match between `players` with one action logged: enough for a seat holder to share it.
    async fn seed_finished(app: &Arc<App>, match_id: &str, players: (&str, &str)) {
        let now = now_ms();
        let row: MatchRow = from(json!({
            "id": match_id,
            "seed": "share-gone-seed",
            "players": [players.0, players.1],
            "decks": [[], []],
            "catalogVersion": jackioh_cards::catalog_version(),
            "ranked": false,
            "status": "finished",
            "createdAt": now,
            "finishedAt": now,
            "clocks": { "turnDeadline": null, "promptDeadline": null, "graceDeadline": { "p1": null, "p2": null }, "ceilingAt": now + 3_600_000 },
        }));
        let conceded: MatchActionRow = from(json!({
            "matchId": match_id,
            "seq": 1,
            "action": { "type": "concede", "playerId": "p1", "nonce": "share-gone-concede" },
            "at": now,
        }));
        store!(app, t => t.matches_create(&row).await.expect("matches.create"));
        store!(app, t => t.matches_append_actions(&[conceded]).await.expect("matches.append"));
    }

    #[tokio::test(start_paused = true)]
    async fn r5604000_a_share_take_back_sends_notification_gone_then_the_new_count() {
        let (app, [ana, bob, cy]) = app_with_accounts(["Ana", "Bob", "Cy"]).await;
        befriend(&app, &ana, &cy).await;
        let match_id = uuid(4242);
        seed_finished(&app, &match_id, (&ana.id, &bob.id)).await;
        let served = serve(&app);
        let (ana_ws, cy_ws) = (connected(&served, &ana).await, connected(&served, &cy).await);

        let from_cy = cy_ws.received();
        api_expect(
            204,
            &app,
            "POST",
            &format!("/api/replays/{match_id}/shares"),
            &ana.token,
            json!({ "friendId": cy.id }),
        )
        .await;
        let (at, _, _) = cy_ws
            .wait_for(from_cy, PROMPTLY, |frame| frame["type"] == "notification")
            .await
            .unwrap_or_else(|| panic!("Cy: no notification frame: {:?}", cy_ws.frames()));
        assert_eq!(next_social(&cy_ws, at).await["notificationsUnread"], 1);

        frames_sent(&app).await;
        let (from_ana, from_cy) = (ana_ws.received(), cy_ws.received());
        api_expect(
            204,
            &app,
            "DELETE",
            &format!("/api/replays/{match_id}/shares/{}", cy.id),
            &ana.token,
            Value::Null,
        )
        .await;
        gone_then_count(
            &cy_ws,
            from_cy,
            json!({ "type": "notificationGone", "kind": "replayShared", "subject": match_id }),
            0,
            "Cy",
        )
        .await;
        settle().await;
        assert!(
            ana_ws.of_type_since(from_ana, "notificationGone").is_empty(),
            "Ana was told {:?}",
            ana_ws.frames()
        );

        frames_sent(&app).await;
        let (from_ana, from_cy) = (ana_ws.received(), cy_ws.received());
        api_expect(
            204,
            &app,
            "DELETE",
            &format!("/api/replays/{match_id}/shares/{}", cy.id),
            &ana.token,
            Value::Null,
        )
        .await;
        settle().await;
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&cy_ws, from_cy, "Cy")] {
            assert!(
                client.of_type_since(from, "notificationGone").is_empty(),
                "{who} was told {:?}",
                client.frames()
            );
            assert!(
                client.of_type_since(from, "social").is_empty(),
                "{who} heard a new count {:?}",
                client.frames()
            );
        }
    }
}

mod r9530000_behind_the_answer {
    //! R9530000: a change is answered once it is saved, and the `social` frames it owes are read and sent
    //! behind the answer.
    use super::*;

    /// A store call only the `social` read makes.
    const SNAPSHOT_CALL: &str = "chat.unread";

    async fn say(app: &Arc<App>, from: &Account, to: &Account) {
        let path = format!("/api/chat/{}", to.id);
        api_expect(201, app, "POST", &path, &from.token, json!({ "body": "hi" })).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9530000_a_message_is_answered_before_the_friends_panel_is_read() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let bob_ws = connected(&served, &bob).await;
        let from = bob_ws.received();
        let calls = record_calls(&app).await;

        say(&app, &ana, &bob).await;
        let at_the_answer = calls.lock().expect("the call log").clone();
        assert!(!at_the_answer.iter().any(|call| call == SNAPSHOT_CALL), "{at_the_answer:?}");

        let (at, _, _) = bob_ws
            .wait_for(from, PROMPTLY, |frame| frame["type"] == "chat")
            .await
            .unwrap_or_else(|| panic!("Bob: no chat frame: {:?}", bob_ws.frames()));
        let read = next_social(&bob_ws, from).await;
        assert_eq!(read["unread"], json!({ ana.id.clone(): 1 }), "{read}");
        frames_sent(&app).await;
        assert_eq!(bob_ws.of_type_since(from, "social").len(), 1, "{:?}", bob_ws.frames());
        assert!(
            bob_ws.frames()[from..=at].iter().all(|frame| frame["type"] != "social"),
            "the count came first: {:?}",
            bob_ws.frames()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r9530000_changes_in_a_row_end_with_the_final_state() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let bob_ws = connected(&served, &bob).await;
        let from = bob_ws.received();

        say(&app, &ana, &bob).await;
        say(&app, &cy, &bob).await;
        say(&app, &ana, &bob).await;
        frames_sent(&app).await;

        let reads = bob_ws.of_type_since(from, "social");
        let last = reads.last().unwrap_or_else(|| panic!("no social frame: {:?}", bob_ws.frames()));
        assert_eq!(last["unread"], json!({ ana.id.clone(): 2, cy.id.clone(): 1 }), "{reads:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn r9530000_a_change_during_a_read_sends_one_frame_read_after_it() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let served = serve(&app);
        let bob_ws = connected(&served, &bob).await;
        let from = bob_ws.received();
        // Bob is noted again from inside his first read.
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (seen, noted, bob_id) = (reads.clone(), Arc::downgrade(&app), bob.id.clone());
        fake(&app).lock().await.on_call = Some(Arc::new(move |called: &str| {
            if called == SNAPSHOT_CALL && seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                push_social(&noted.upgrade().expect("the app"), &[&bob_id]);
            }
            Ok(())
        }));

        say(&app, &ana, &bob).await;
        frames_sent(&app).await;

        assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 2, "read once more");
        assert_eq!(bob_ws.of_type_since(from, "social").len(), 1, "{:?}", bob_ws.frames());
    }

    #[tokio::test(start_paused = true)]
    async fn r9530000_a_read_that_fails_or_panics_holds_back_no_later_frame() {
        let logs = record_logs();
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let served = serve(&app);
        let (bob_ws, cy_ws) = (connected(&served, &bob).await, connected(&served, &cy).await);
        let (from_bob, from_cy) = (bob_ws.received(), cy_ws.received());
        let all_read = || async {
            tokio::time::timeout(PROMPTLY, app.social.live.idle()).await.expect("no account is left owed");
            settle().await;
        };

        fail_on(&app, SNAPSHOT_CALL, "the store is away").await;
        say(&app, &ana, &bob).await;
        all_read().await;
        assert_eq!(logs.named("social.live.read_failed").len(), 1, "{:?}", logs.entries());

        fake(&app).lock().await.on_call = Some(Arc::new(|called: &str| {
            assert!(called != SNAPSHOT_CALL, "the read panics");
            Ok(())
        }));
        say(&app, &ana, &bob).await;
        all_read().await;
        assert_eq!(logs.named("social.live.read_failed").len(), 2, "{:?}", logs.entries());
        assert!(bob_ws.of_type_since(from_bob, "social").is_empty(), "{:?}", bob_ws.frames());

        stop_failing(&app).await;
        say(&app, &ana, &bob).await;
        say(&app, &ana, &cy).await;
        assert_eq!(next_social(&bob_ws, from_bob).await["unread"], json!({ ana.id.clone(): 3 }));
        assert_eq!(next_social(&cy_ws, from_cy).await["unread"], json!({ ana.id.clone(): 1 }));
    }
}

mod r9531000_who_a_daily_move_tells {
    //! R9531000: an action's `social` frames go to the accounts it changed the move for, and to both players
    //! when it ends the game.
    use super::*;

    /// Ana and Bob, a tab of each open, in the daily games they start.
    struct Table {
        app: Arc<App>,
        players: [Account; 2],
        tabs: [WsClient; 2],
        _served: Served,
    }

    async fn both_tabs_open() -> Table {
        install_test_cards();
        let (app, players) = app_with_accounts(["Ana", "Bob"]).await;
        befriend(&app, &players[0], &players[1]).await;
        let served = serve(&app);
        let tabs = [connected(&served, &players[0]).await, connected(&served, &players[1]).await];
        Table { app, players, tabs, _served: served }
    }

    impl Table {
        /// A game at its mulligan, both decks `extra` first and fillers; each of them has Quickdraw, so
        /// the opening hand holds `extra`.
        async fn game(&self, extra: &[&str]) -> String {
            let [ana, bob] = &self.players;
            let body = api_expect(
                201,
                &self.app,
                "POST",
                "/api/daily/challenges",
                &ana.token,
                json!({ "friendId": bob.id, "mode": "random", "perMoveDays": 3 }),
            )
            .await;
            let challenge = body["id"].as_str().expect("a challenge id");
            let accept = format!("/api/daily/challenges/{challenge}/accept");
            let body =
                api_expect(201, &self.app, "POST", &accept, &bob.token, json!({ "mode": "random" })).await;
            let id = body["matchId"].as_str().expect("a match id").to_string();
            let store = fake(&self.app);
            let mut data = store.lock().await;
            let row = data.tables.matches.iter_mut().find(|row| row.id == id).expect("the match row");
            row.decks = (fake_deck(extra), fake_deck(extra));
            drop(data);
            id
        }

        async fn started(&self, extra: &[&str]) -> String {
            let id = self.game(extra).await;
            for player in 0..2 {
                self.mulligan(player, &id).await;
            }
            id
        }

        async fn read(&self, player: usize, id: &str) -> Value {
            let path = format!("/api/daily/games/{id}");
            let body =
                api_expect(200, &self.app, "GET", &path, &self.players[player].token, Value::Null).await;
            self.app.daily.told.idle().await;
            body
        }

        /// The player, 0 or 1, the game waits on.
        async fn holder(&self, id: &str) -> usize {
            usize::from(self.read(0, id).await["hasMove"] != true)
        }

        async fn act(&self, player: usize, id: &str, action: Value) -> Value {
            let seq = self.read(player, id).await["seq"].as_i64().expect("a seq");
            let path = format!("/api/daily/games/{id}/actions");
            let body = json!({ "after": seq, "nonce": uuid::Uuid::new_v4().to_string(), "action": action });
            api_expect(200, &self.app, "POST", &path, &self.players[player].token, body).await
        }

        async fn mulligan(&self, player: usize, id: &str) {
            let game = self.read(player, id).await;
            let hand = game["view"]["you"]["hand"].as_array().expect("a hand");
            let keep: Vec<Value> = hand.iter().map(|card| card["instanceId"].clone()).collect();
            self.act(player, id, json!({ "type": "mulligan", "keep": keep })).await;
        }

        /// Plays `def_id` from `player`'s hand.
        async fn play(&self, player: usize, id: &str, def_id: &str) -> Value {
            let game = self.read(player, id).await;
            let card = game["view"]["you"]["hand"]
                .as_array()
                .and_then(|hand| hand.iter().find(|card| card["defId"] == def_id))
                .unwrap_or_else(|| panic!("no {def_id} in hand: {game}"));
            self.act(player, id, json!({ "type": "play", "instanceId": card["instanceId"] })).await
        }

        /// Both boards read, so nothing is left to mark (R4233000), and everything sent has arrived;
        /// answers where each tab's frames stand.
        async fn quiet(&self, id: &str) -> [usize; 2] {
            for player in 0..2 {
                self.read(player, id).await;
            }
            self.arrived().await;
            [self.tabs[0].received(), self.tabs[1].received()]
        }

        async fn arrived(&self) {
            self.app.daily.told.idle().await;
            tokio::time::sleep(PROMPTLY).await;
        }

        /// The `dailyWaiting` of each `social` frame each tab was sent since `from`.
        async fn counts(&self, from: [usize; 2]) -> [Vec<i64>; 2] {
            self.arrived().await;
            [0, 1].map(|player| {
                self.tabs[player]
                    .of_type_since(from[player], "social")
                    .iter()
                    .map(|frame| frame["dailyWaiting"].as_i64().expect("a count"))
                    .collect()
            })
        }

        /// Each tab was sent a frame since `from`, and every one of them counts no game waiting.
        async fn both_told_none_waits(&self, from: [usize; 2], what: &str) {
            for (player, counts) in self.counts(from).await.into_iter().enumerate() {
                assert!(!counts.is_empty(), "{what}: player {player} was told nothing");
                assert!(counts.iter().all(|count| *count == 0), "{what}: player {player}: {counts:?}");
            }
        }
    }

    /// `[mine, theirs]` by player, `player`'s first.
    fn by_player<T>(player: usize, mine: T, theirs: T) -> [T; 2] {
        if player == 0 { [mine, theirs] } else { [theirs, mine] }
    }

    #[tokio::test(start_paused = true)]
    async fn r9531000_a_mid_turn_play_sends_neither_player_a_frame() {
        let table = both_tabs_open().await;
        let id = table.started(&[]).await;
        let holder = table.holder(&id).await;
        let game = table.read(holder, &id).await;
        let held = game["view"]["you"]["hand"].as_array().expect("a hand");
        let card = fake_deck(&[])
            .into_iter()
            .find(|def| held.iter().any(|card| card["defId"] == def.as_str()))
            .expect("a filler in hand");
        let from = table.quiet(&id).await;

        let played = table.play(holder, &id, &card).await;
        assert_eq!(played["holds"], game["holds"], "the play passed nothing: {played}");
        table.arrived().await;
        for ((tab, from), who) in table.tabs.iter().zip(from).zip(&table.players) {
            assert_told_nothing(tab, from, &who.name).await;
        }
        clear_overrides();
    }

    #[tokio::test(start_paused = true)]
    async fn r9531000_an_ended_turn_sends_both_players_their_count() {
        let table = both_tabs_open().await;
        let id = table.started(&[]).await;
        let holder = table.holder(&id).await;
        let from = table.quiet(&id).await;

        table.act(holder, &id, json!({ "type": "endTurn" })).await;
        assert_eq!(table.counts(from).await, by_player(holder, vec![0], vec![1]));
        let next = 1 - holder;
        let told = table.tabs[next].of_type_since(from[next], "notification");
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0]["notification"]["kind"], "dailyMove", "{told:?}");
        clear_overrides();
    }

    #[tokio::test(start_paused = true)]
    async fn r9531000_a_first_mulligan_tells_its_player_alone() {
        let table = both_tabs_open().await;
        let id = table.game(&[]).await;
        let from = table.quiet(&id).await;

        table.mulligan(0, &id).await;
        assert_eq!(table.counts(from).await, [vec![0], vec![]]);
        clear_overrides();
    }

    #[tokio::test(start_paused = true)]
    async fn r9531000_a_draw_offer_and_a_seat_swap_tell_both_accounts() {
        let table = both_tabs_open().await;
        let id = table.started(&[TEST_GLITCH_SWAP]).await;
        let holder = table.holder(&id).await;
        let other = 1 - holder;

        let from = table.quiet(&id).await;
        table.act(holder, &id, json!({ "type": "offerDraw" })).await;
        assert_eq!(table.counts(from).await, by_player(holder, vec![0], vec![1]), "the offer");

        let from = table.quiet(&id).await;
        table.act(other, &id, json!({ "type": "answerDraw", "accept": false })).await;
        assert_eq!(table.counts(from).await, by_player(holder, vec![1], vec![0]), "its refusal");

        // R677: the seats trade, so the same seat is still to move and the other account holds it.
        let from = table.quiet(&id).await;
        table.play(holder, &id, TEST_GLITCH_SWAP).await;
        assert_eq!(table.counts(from).await, by_player(holder, vec![0], vec![1]), "the swap");
        // Read after the count: opening a board marks its row and sends a frame of its own (R4233000).
        assert_eq!(table.holder(&id).await, other, "the swap handed the move over");
        clear_overrides();
    }

    #[tokio::test(start_paused = true)]
    async fn r9531000_a_concession_a_win_a_loss_on_time_and_a_void_tell_both() {
        let table = both_tabs_open().await;

        // Conceded by the player who does not hold the move.
        let id = table.started(&[]).await;
        let other = 1 - table.holder(&id).await;
        let from = table.quiet(&id).await;
        table.act(other, &id, json!({ "type": "concede" })).await;
        table.both_told_none_waits(from, "a concession").await;

        let id = table.started(&[TEST_LETHAL]).await;
        let holder = table.holder(&id).await;
        let from = table.quiet(&id).await;
        let won = table.play(holder, &id, TEST_LETHAL).await;
        assert_eq!(won["over"], true, "{won}");
        table.both_told_none_waits(from, "a win").await;

        // R679: a voided game writes no notice, so only its own end tells the player who was waiting.
        let id = table.started(&[TEST_GLITCH_VOID]).await;
        let holder = table.holder(&id).await;
        let from = table.quiet(&id).await;
        let voided = table.play(holder, &id, TEST_GLITCH_VOID).await;
        assert_eq!(voided["over"], true, "{voided}");
        table.both_told_none_waits(from, "a void").await;

        let id = table.started(&[]).await;
        let from = table.quiet(&id).await;
        table.app.daily.set_offset(3 * MS_PER_DAY);
        let swept =
            jackioh_server::daily::notify::sweep(&table.app, table.app.daily.now()).await.expect("a sweep");
        assert_eq!(swept.settled, 1);
        table.both_told_none_waits(from, "a loss on time").await;
        clear_overrides();
    }
}

mod r9756000_the_sweep_tells {
    //! R9756000: the purges that survive a restart tell the players. Every row here goes straight into the
    //! store, so no timer holds it: the sweeps alone leave each socket.
    use super::*;
    use jackioh_server::config::RUSH_SWEEP_AFTER_MS;
    use jackioh_server::db::store::{ChallengeRow, ChallengeState, QueueMode};
    use jackioh_server::puzzles::battles::{Battle, BattleChallenge, BattleKind, Ghost, Rival};
    use jackioh_server::puzzles::rush::{RushRun, sweep as rush_sweep};
    use jackioh_server::social::challenges::sweep as challenges_sweep;

    fn challenge_row(id: String, from: &str, to: &str, at: i64, expires_at: i64) -> ChallengeRow {
        ChallengeRow {
            id,
            from_profile: from.to_string(),
            to_profile: to.to_string(),
            room_code: "ROOM01".to_string(),
            mode: QueueMode::Random,
            created_at: at,
            expires_at,
            state: ChallengeState::Open,
        }
    }

    fn rush_challenge(id: String, from: &str, to: &str, at: i64, expires_at: i64) -> BattleChallenge {
        BattleChallenge {
            id,
            from_profile: from.to_string(),
            to_profile: to.to_string(),
            created_at: at,
            expires_at,
        }
    }

    /// A friend battle of `a` and `b` with an open run each, and no timer behind it. Run ids count
    /// from `run_base`, which each battle in a test moves past.
    fn friend_battle(id: &str, a: &str, b: &str, at: i64, ttl: i64, run_base: u32) -> (Battle, Vec<RushRun>) {
        let battle = Battle {
            id: id.to_string(),
            kind: BattleKind::Friend,
            seed: "battle-seed".to_string(),
            puzzles: vec!["p-1".to_string()],
            starts_at: at,
            deadline: at + ttl,
            a: Some(a.to_string()),
            b: Rival::Player(Some(b.to_string())),
            settled_at: None,
            winner: None,
            a_move: None,
            b_move: None,
        };
        let run = |profile: &str, n: u32| RushRun {
            id: uuid(n),
            profile_id: profile.to_string(),
            rush: RushKind::Mixed,
            battle: Some(battle.id.clone()),
            seed: battle.seed.clone(),
            started_at: battle.starts_at,
            deadline: battle.deadline,
            puzzles: Vec::new(),
            served_at: battle.starts_at,
            score: 0,
            strikes: 0,
            last_solve_at: None,
            finished_at: None,
        };
        let runs = vec![run(a, run_base), run(b, run_base + 1)];
        (battle, runs)
    }

    async fn insert_battle(app: &Arc<App>, battle: &Battle, runs: &[RushRun]) {
        q!(app, battles_insert(battle));
        for run in runs {
            q!(app, rush_insert(run));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r9756000_a_challenge_no_timer_holds_leaves_both_sockets_at_the_sweep() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let now = now_ms();
        q!(
            app,
            challenges_create(&challenge_row(uuid(11), &ana.id, &bob.id, now, now + CHALLENGE_TTL_MS), now)
        );
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        assert_eq!(len(&ana_ws.of_type("social")[0]["outgoing"]), 1, "Ana keeps it");
        assert_eq!(len(&bob_ws.of_type("social")[0]["incoming"]), 1, "Bob keeps it");
        frames_sent(&app).await;
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        // Before the lapse the sweep deletes nothing and tells nobody.
        assert_eq!(challenges_sweep(&app).await.expect("a sweep"), 0);
        frames_sent(&app).await;
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;

        tokio::time::sleep(ms(CHALLENGE_TTL_MS)).await;
        assert_eq!(challenges_sweep(&app).await.expect("a sweep"), 1);
        frames_sent(&app).await;
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&bob_ws, from_bob, "Bob")] {
            let read = next_social(client, from).await;
            assert_eq!((len(&read["incoming"]), len(&read["outgoing"])), (0, 0), "{who}: {read}");
        }
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;

        // A second sweep finds nothing and tells nobody.
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        assert_eq!(challenges_sweep(&app).await.expect("a sweep"), 0);
        frames_sent(&app).await;
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9756000_an_answered_challenge_is_purged_in_silence() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let now = now_ms();
        // An expired row: lapsed, then replaced by a live one of the same pair.
        q!(
            app,
            challenges_create(&challenge_row(uuid(21), &ana.id, &cy.id, now - 10_000, now - 1), now - 10_000)
        );
        q!(
            app,
            challenges_create(&challenge_row(uuid(22), &ana.id, &cy.id, now, now + CHALLENGE_TTL_MS), now)
        );
        let declined = challenge_row(uuid(23), &bob.id, &ana.id, now - 10_000, now);
        q!(app, challenges_create(&declined, now - 10_000));
        q!(app, challenges_close(&declined.id, ChallengeState::Declined));
        let canceled = challenge_row(uuid(24), &ana.id, &bob.id, now - 10_000, now);
        q!(app, challenges_create(&canceled, now - 10_000));
        q!(app, challenges_close(&canceled.id, ChallengeState::Canceled));
        let accepted = challenge_row(uuid(25), &bob.id, &cy.id, now - 10_000, now);
        q!(app, challenges_create(&accepted, now - 10_000));
        q!(app, challenges_close(&accepted.id, ChallengeState::Accepted));
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        frames_sent(&app).await;
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        // Four lapsed rows go; the live replacement stays; nobody is told.
        assert_eq!(challenges_sweep(&app).await.expect("a sweep"), 4);
        frames_sent(&app).await;
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9756000_a_rush_challenge_no_timer_holds_leaves_both_sockets_at_the_sweep() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let now = now_ms();
        q!(
            app,
            battle_challenges_insert(&rush_challenge(
                uuid(31),
                &ana.id,
                &bob.id,
                now,
                now + CHALLENGE_TTL_MS
            ))
        );
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        let (ana_first, bob_first) = (&ana_ws.of_type("social")[0], &bob_ws.of_type("social")[0]);
        assert_eq!(len(&ana_first["rush"]["outgoing"]), 1, "{ana_first}");
        assert_eq!(len(&bob_first["rush"]["incoming"]), 1, "{bob_first}");
        frames_sent(&app).await;
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        rush_sweep(&app).await.expect("a sweep");
        frames_sent(&app).await;
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;

        tokio::time::sleep(ms(CHALLENGE_TTL_MS)).await;
        rush_sweep(&app).await.expect("a sweep");
        frames_sent(&app).await;
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&bob_ws, from_bob, "Bob")] {
            let read = next_social(client, from).await;
            assert_eq!(
                (len(&read["rush"]["incoming"]), len(&read["rush"]["outgoing"])),
                (0, 0),
                "{who}: {read}"
            );
            assert_eq!(read["rush"]["battle"], Value::Null, "{who}: {read}");
        }
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9756000_a_friend_battle_no_timer_holds_leaves_both_sockets_once_settled() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let now = now_ms();
        let (battle, runs) = friend_battle(&uuid(41), &ana.id, &bob.id, now, 60_000, 101);
        insert_battle(&app, &battle, &runs).await;
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        assert_eq!(ana_ws.of_type("social")[0]["rush"]["battle"], json!(battle.id), "Ana keeps it");
        assert_eq!(bob_ws.of_type("social")[0]["rush"]["battle"], json!(battle.id), "Bob keeps it");
        frames_sent(&app).await;
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        // Settled by the sweep, past the grace and the sweep's wait: both are told.
        tokio::time::sleep(ms(60_000 + RUSH_GRACE_MS + RUSH_SWEEP_AFTER_MS + 1)).await;
        rush_sweep(&app).await.expect("a sweep");
        frames_sent(&app).await;
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&bob_ws, from_bob, "Bob")] {
            let read = next_social(client, from).await;
            assert_eq!(read["rush"]["battle"], Value::Null, "{who}: {read}");
        }
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
        assert!(q!(app, battles_get(&battle.id, false)).expect("the battle").settled_at.is_some());

        // Settled by one player's read, just past the grace: both are told again.
        let now = now_ms();
        let (second, second_runs) = friend_battle(&uuid(42), &ana.id, &bob.id, now, 60_000, 103);
        insert_battle(&app, &second, &second_runs).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());
        tokio::time::sleep(ms(60_000 + RUSH_GRACE_MS + 1)).await;
        api_expect(200, &app, "GET", &format!("/api/puzzles/battles/{}", second.id), &ana.token, Value::Null)
            .await;
        frames_sent(&app).await;
        for (client, from, who) in [(&ana_ws, from_ana, "Ana"), (&bob_ws, from_bob, "Bob")] {
            let read = next_social(client, from).await;
            assert_eq!(read["rush"]["battle"], Value::Null, "{who}: {read}");
        }
        assert!(q!(app, battles_get(&second.id, false)).expect("the battle").settled_at.is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn r9756000_a_rated_battle_settles_in_silence_whoever_the_opponent() {
        let app = empty_test_app().await;
        let (ana, bob, cy) = three_friends(&app).await;
        let now = now_ms();
        let rated = |id: &str, b: Rival| Battle {
            kind: BattleKind::Rated,
            a: Some(ana.id.clone()),
            b,
            ..friend_battle(id, &ana.id, &bob.id, now, 60_000, 111).0
        };
        let people = rated(&uuid(51), Rival::Player(Some(bob.id.clone())));
        let haunted = Battle {
            a: Some(cy.id.clone()),
            ..rated(
                &uuid(52),
                Rival::Ghost(Ghost { name: "Ghosty#1".to_string(), rating: 1_000.0, timeline: Vec::new() }),
            )
        };
        // Cy's battle is the haunted one, so every account plays at most one.
        let mut run_id: u32 = 111;
        for battle in [&people, &haunted] {
            let mut runs = Vec::new();
            for player in battle.players() {
                let id = run_id;
                run_id += 1;
                runs.push(RushRun {
                    id: uuid(id),
                    profile_id: (*player).clone(),
                    rush: RushKind::Mixed,
                    battle: Some(battle.id.clone()),
                    seed: battle.seed.clone(),
                    started_at: battle.starts_at,
                    deadline: battle.deadline,
                    puzzles: Vec::new(),
                    served_at: battle.starts_at,
                    score: 0,
                    strikes: 0,
                    last_solve_at: None,
                    finished_at: None,
                });
            }
            insert_battle(&app, battle, &runs).await;
        }
        let served = serve(&app);
        let (ana_ws, bob_ws, cy_ws) =
            (connected(&served, &ana).await, connected(&served, &bob).await, connected(&served, &cy).await);
        frames_sent(&app).await;
        let (from_ana, from_bob, from_cy) = (ana_ws.received(), bob_ws.received(), cy_ws.received());

        tokio::time::sleep(ms(60_000 + RUSH_GRACE_MS + RUSH_SWEEP_AFTER_MS + 1)).await;
        rush_sweep(&app).await.expect("a sweep");
        frames_sent(&app).await;
        for battle in [&people, &haunted] {
            assert!(q!(app, battles_get(&battle.id, false)).expect("the battle").settled_at.is_some());
        }
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
        assert_told_nothing(&cy_ws, from_cy, "Cy").await;
    }

    #[tokio::test(start_paused = true)]
    async fn r9756000_a_friend_battle_both_have_ended_tells_nobody_again() {
        let app = empty_test_app().await;
        let (ana, bob, _cy) = three_friends(&app).await;
        let now = now_ms();
        let (battle, mut runs) = friend_battle(&uuid(61), &ana.id, &bob.id, now, 60_000, 105);
        // Both sides struck out before the deadline, as an ended run reads.
        for run in &mut runs {
            run.strikes = RUSH_STRIKES;
            run.finished_at = Some(now + 10_000);
        }
        insert_battle(&app, &battle, &runs).await;
        let served = serve(&app);
        let (ana_ws, bob_ws) = (connected(&served, &ana).await, connected(&served, &bob).await);
        frames_sent(&app).await;
        let (from_ana, from_bob) = (ana_ws.received(), bob_ws.received());

        // The read settles it, in time: nobody hears a second frame.
        api_expect(200, &app, "GET", &format!("/api/puzzles/battles/{}", battle.id), &ana.token, Value::Null)
            .await;
        frames_sent(&app).await;
        assert!(q!(app, battles_get(&battle.id, false)).expect("the battle").settled_at.is_some());
        assert_told_nothing(&ana_ws, from_ana, "Ana").await;
        assert_told_nothing(&bob_ws, from_bob, "Bob").await;
    }
}
