//! A bot token's seat on the match socket (SPEC §9.14, "A bot's seat"; #7859): the upgrade's checks
//! (R7859004), the `legal` frame (R7859000, R7859001), the `automated` mark (R7859002), the pace against a
//! person (R7859003), the conduct written with the result (R7859005), a seat that never connects (R9413000),
//! the pilot its game and telemetry are filed under (R8803000) and which refused upgrades its hour counts
//! (R9757000). Sockets come in through `handle_match_socket`, the upgrade's checks, with the credential
//! `ws_server` reads off the handshake.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::PlayerId::{self, P1, P2};
use jackioh_engine::{ActionBody, Phase};
use jackioh_server::actor::engine::{self, Pinned};
use jackioh_server::actor::match_actor::MatchActor;
use jackioh_server::actor::registry::stored_fold_args;
use jackioh_server::actor::ws_server::{
    MatchCredential, SocketLimits, WS_CLOSE, WS_SUBPROTOCOL, bearer_protocol, handle_match_socket,
};
use jackioh_server::app::App;
use jackioh_server::bot_api::people_store::{PeopleSeatKind, PeopleSeatRow};
use jackioh_server::bot_api::seat::bot_protocol;
use jackioh_server::bot_api::store::BotConductRow;
use jackioh_server::cli::timing_fit::fit_think_times;
use jackioh_server::config::{
    BOT_HOUR_REFUSALS_MAX, BOT_MIN_ACTION_GAP_MS, BOT_REQUESTS_PER_MINUTE, DISCONNECT_GRACE_SECONDS,
    MATCH_ACTIONS_PER_SECOND, PersonaName, WS_CLOSE_ADDRESS_FULL,
};
use jackioh_server::db::store::{Pilot, QueueMode};
use jackioh_shared::bot_conduct::{BotStanding, GameEnding};
use jackioh_shared::host::clock::turn_clock_ms;

use super::ws_server::{listen_held_to, open};
use crate::api::bot_conduct::{Bench, another_token, bench, owner_spends_the_account, refused};
use crate::support::common::{api_expect, bot_app, mint_bot};
use crate::support::deps::TEST_CATALOG_VERSION;
use crate::support::engine::{fake_deck, install_test_cards};
use crate::support::socket::{FakeSocket, create_fake_socket, settle};
use crate::support::store::{Account, account, fake_lock, q, to_json};

const MATCH_ID: &str = "00000000-0000-4000-8000-000000007859";
const PLAY: &[&str] = &["play:ranked", "account:read"];
/// How many socket steps a whole game may take before the test calls it stuck (R389's turn cap ends one
/// long before).
const MOST_STEPS: usize = 6_000;
/// The pause between two socket actions of a played game: the per-match rate limit's spacing.
const ACTION_STEP_MS: u64 = 1_000 / MATCH_ACTIONS_PER_SECOND as u64;

/// The card only the rival's deck holds in a match that files its game.
const RIVAL_CARD: &str = "test-lethal";

fn rival_deck(mode: Option<QueueMode>) -> Vec<String> {
    fake_deck(if mode.is_some() { &[RIVAL_CARD] } else { &[] })
}

struct Table {
    app: Arc<App>,
    owner: Account,
    rival: Account,
    owner_token: String,
    rival_token: String,
}

impl Table {
    fn actor(&self) -> MatchActor {
        self.app.matches.get(MATCH_ID).expect("the match's actor")
    }

    async fn idle(&self) {
        settle().await;
        if let Some(actor) = self.app.matches.get(MATCH_ID) {
            actor.idle().await;
        }
        settle().await;
    }
}

/// Two accounts with a token each (`scopes`), in a match whose seats `automated` freezes as a bot's.
async fn token_match(automated: (bool, bool), ranked: bool, scopes: &[&str]) -> Table {
    token_match_in(automated, ranked, scopes, None).await
}

/// `token_match` in `mode`, which a match needs to leave a game record (§9.11). The rival's deck holds
/// `RIVAL_CARD`, so the two decklists differ.
async fn token_match_in(
    automated: (bool, bool),
    ranked: bool,
    scopes: &[&str],
    mode: Option<QueueMode>,
) -> Table {
    install_test_cards();
    let (app, owner) = bot_app().await;
    let rival = account(&app, 2, "Rival").await;
    let owner_token = mint_bot(&app, &owner, scopes).await;
    let rival_token = mint_bot(&app, &rival, scopes).await;
    // R7861000: a token takes a ranked seat once it has qualified, off probation.
    for profile_id in [&owner.id, &rival.id] {
        for token in q!(app, bot_tokens_list(profile_id)) {
            let qualified = jackioh_server::bot_api::store::BotStandingUpdate {
                standing: BotStanding::Good,
                strikes: 0,
                suspended_until: None,
                standing_since: 0,
                reasons: Vec::new(),
            };
            q!(app, bot_standing_set(&token.id, &qualified));
        }
    }
    let input = serde_json::from_value(json!({
        "matchId": MATCH_ID,
        "seed": "seed-bot-token-seat",
        "catalogVersion": TEST_CATALOG_VERSION,
        "ranked": ranked,
        "mode": mode,
        "seats": [
            { "profileId": owner.id, "player": "p1", "deck": fake_deck(&[]) },
            { "profileId": rival.id, "player": "p2", "deck": rival_deck(mode) },
        ],
        "automated": [automated.0, automated.1],
    }))
    .expect("a StartMatchInput");
    app.matches.start(&app, input).await.expect("the registry starts the match");
    // R7862009: as the ranked queue does, each automated seat of a ranked match is bound to its account's
    // token; an unranked match here binds none.
    if ranked {
        let seats = [(&owner.id, automated.0), (&rival.id, automated.1)];
        for (profile_id, _) in seats.into_iter().filter(|(_, seat_automated)| *seat_automated) {
            let token = q!(app, bot_tokens_list(profile_id)).into_iter().next().expect("the account's token");
            q!(
                app,
                bot_people_seats_insert(&PeopleSeatRow {
                    match_id: Some(MATCH_ID.to_string()),
                    series_id: None,
                    profile_id: profile_id.clone(),
                    token_id: token.id,
                    kind: PeopleSeatKind::Ranked,
                    created_at: 0,
                })
            );
        }
    }
    for profile_id in [&owner.id, &rival.id] {
        let mut tx = app.db.begin(None).await.expect("a store transaction");
        tx.profiles_set_in_match(profile_id, Some(MATCH_ID)).await.expect("profiles.setInMatch");
        tx.commit().await.expect("commit");
    }
    Table { app, owner, rival, owner_token, rival_token }
}

async fn connect(t: &Table, credential: MatchCredential) -> FakeSocket {
    let socket = create_fake_socket();
    let uri: axum::http::Uri = format!("/ws/match?matchId={MATCH_ID}").parse().expect("a uri");
    handle_match_socket(&t.app, &socket.socket(), &uri, credential).await;
    t.idle().await;
    socket
}

fn bot(token: &str) -> MatchCredential {
    MatchCredential::Bot { token: token.to_string(), address: "127.0.0.1".to_string() }
}

fn person(account: &Account) -> MatchCredential {
    MatchCredential::Bearer(Some(account.token.clone()))
}

/// The `legal` frame that follows the newest `view`, if one does.
fn pending_legal(socket: &FakeSocket) -> Option<Vec<Value>> {
    let messages = socket.messages();
    let last_view = messages.iter().rposition(|message| message["type"] == "view")?;
    messages[last_view + 1..]
        .iter()
        .find(|message| message["type"] == "legal")
        .map(|message| message["actions"].as_array().expect("a list of actions").clone())
}

/// What `seat`'s `legal` frame must list: its `legal_actions` less the server-only types.
fn expected_legal(actor: &MatchActor, seat: PlayerId) -> Vec<Value> {
    let state = actor.engine_state();
    let legal = engine::legal_actions(Pinned::of(TEST_CATALOG_VERSION).expect("a pin"), &state, seat);
    engine::bot_legal_actions(&legal).iter().map(|body| serde_json::to_value(body).expect("json")).collect()
}

fn act(socket: &FakeSocket, nonce: &str, body: &Value) {
    let mut action = body.clone();
    action["nonce"] = json!(nonce);
    socket.receive_json(json!({ "type": "action", "action": action }));
}

fn answer_to(socket: &FakeSocket, nonce: &str) -> Option<Value> {
    socket.messages().into_iter().find(|message| {
        (message["type"] == "ack" || message["type"] == "error") && message["nonce"] == json!(nonce)
    })
}

/// A tiny seeded pick, so a run plays the same game every time.
struct Pick(u64);

impl Pick {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % u64::try_from(below).expect("a count")).expect("an index")
    }

    /// One of `legal`, never a concession or a draw offer; ends the turn a third of the time it may.
    fn choose(&mut self, legal: &[Value]) -> Option<Value> {
        let open: Vec<&Value> =
            legal.iter().filter(|body| body["type"] != "concede" && body["type"] != "offerDraw").collect();
        if open.is_empty() {
            return None;
        }
        if let Some(end) = open.iter().find(|body| body["type"] == "endTurn")
            && self.next(3) == 0
        {
            return Some((*end).clone());
        }
        Some(open[self.next(open.len())].clone())
    }
}

/// Plays from `legal` frames alone until the game ends or `most` steps pass, checking every frame against
/// `legal_actions` (R7859001). Each action goes `ACTION_STEP_MS` after the last, inside the per-match rate
/// limit (`MATCH_ACTIONS_PER_SECOND`, which a bot meets as any seat does). Answers each action's nonce and
/// the time it was sent.
async fn play_from_legal(t: &Table, sockets: &PerSeat, most: usize, pick: &mut Pick) -> Vec<(String, i64)> {
    let mut sent = Vec::new();
    for step in 0..most {
        if t.actor().engine_state().result.is_some() {
            return sent;
        }
        let pending = [(P1, pending_legal(&sockets.p1)), (P2, pending_legal(&sockets.p2))];
        for (seat, legal) in &pending {
            if let Some(legal) = legal {
                assert_eq!(*legal, expected_legal(&t.actor(), *seat), "step {step}: {seat}'s legal frame");
            }
        }
        let chosen = pending.iter().find_map(|(seat, legal)| {
            legal.as_ref().and_then(|legal| pick.choose(legal)).map(|body| (*seat, body))
        });
        let Some((seat, body)) = chosen else {
            panic!("step {step}: neither seat was left anything to do");
        };
        let socket = sockets.of(seat);
        sockets.p1.clear();
        sockets.p2.clear();
        let nonce = format!("{seat}-{step}");
        tokio::time::advance(Duration::from_millis(ACTION_STEP_MS)).await;
        sent.push((nonce.clone(), jackioh_server::app::now_ms()));
        act(socket, &nonce, &body);
        t.idle().await;
        let answer = answer_to(socket, &nonce).unwrap_or_else(|| panic!("step {step}: no answer to {nonce}"));
        assert_eq!(answer["type"], "ack", "step {step}: {body} was answered {answer}");
    }
    sent
}

struct PerSeat {
    p1: FakeSocket,
    p2: FakeSocket,
}

impl PerSeat {
    fn of(&self, seat: PlayerId) -> &FakeSocket {
        match seat {
            P1 => &self.p1,
            P2 => &self.p2,
        }
    }
}

fn frames_hold_key(socket: &FakeSocket, frame_type: &str, key: &str) -> bool {
    socket.of_type(frame_type).iter().any(|frame| frame.get(key).is_some())
}

#[tokio::test(start_paused = true)]
async fn r7859000_a_bot_seat_gets_legal_and_a_person_and_a_watcher_never_do() {
    let t = token_match((true, false), true, PLAY).await;
    let robot = connect(&t, bot(&t.owner_token)).await;
    let human = connect(&t, person(&t.rival)).await;
    let watcher = account(&t.app, 3, "Watcher").await;
    let watching = create_fake_socket();
    t.app
        .matches
        .attach_watcher(&t.app, MATCH_ID, &t.owner.id, &watcher.id, &watcher.name, watching.socket())
        .await
        .expect("the watcher attaches");
    t.idle().await;
    assert!(!robot.of_type("legal").is_empty(), "the bot's greeting carries its legal actions");
    let mulligan =
        pending_legal(&robot).and_then(|legal| legal.into_iter().find(|body| body["type"] == "mulligan"));
    act(&robot, "m-bot", &mulligan.expect("a mulligan is legal"));
    t.idle().await;
    tokio::time::advance(Duration::from_secs(10)).await;
    t.idle().await;
    assert!(!human.of_type("view").is_empty() && !watching.messages().is_empty());
    assert!(human.of_type("legal").is_empty(), "a person's socket: {:?}", human.of_type("legal"));
    assert!(watching.of_type("legal").is_empty(), "a watcher: {:?}", watching.of_type("legal"));
}

#[tokio::test(start_paused = true)]
async fn r7859001_the_legal_list_is_the_seats_legal_actions_after_every_change() {
    let t = token_match((true, true), true, PLAY).await;
    let sockets =
        PerSeat { p1: connect(&t, bot(&t.owner_token)).await, p2: connect(&t, bot(&t.rival_token)).await };
    let played = play_from_legal(&t, &sockets, 60, &mut Pick(7859)).await;
    assert!(played.len() > 2, "{played:?}");
}

#[tokio::test(start_paused = true)]
async fn r7859001_r7859003_two_bot_seats_play_a_whole_game_from_legal_alone_and_the_log_folds_to_its_hash() {
    let t = token_match((true, true), true, PLAY).await;
    let sockets =
        PerSeat { p1: connect(&t, bot(&t.owner_token)).await, p2: connect(&t, bot(&t.rival_token)).await };
    let sent = play_from_legal(&t, &sockets, MOST_STEPS, &mut Pick(1)).await;
    t.idle().await;
    let live = t.actor().engine_state();
    assert!(live.result.is_some(), "the game ended");

    let row = q!(t.app, matches_get(MATCH_ID)).expect("the match row");
    let log = q!(t.app, matches_actions(MATCH_ID));
    // R7859003: with no person in the match, every action was applied the moment it was sent, each seat's
    // `ACTION_STEP_MS` (less than `BOT_MIN_ACTION_GAP_MS`) after its last: none waited out a gap.
    assert!(ACTION_STEP_MS < u64::try_from(BOT_MIN_ACTION_GAP_MS).expect("a gap"));
    for (nonce, at) in &sent {
        let row =
            log.iter().find(|row| &row.action.nonce == nonce).unwrap_or_else(|| panic!("{nonce} logged"));
        assert_eq!(row.at, *at, "{nonce} was applied when it was sent");
    }
    let mode = q!(t.app, matches_mode_of(MATCH_ID));
    let actions = log.into_iter().map(|row| row.action).collect();
    let folded = engine::fold(
        Pinned::of(&row.catalog_version).expect("a pin"),
        &stored_fold_args(&row, actions, mode),
    );
    assert!(folded.errors.is_empty(), "the fold refused {:?}", folded.errors.first());
    let hash = engine::hash_state(&folded.state);
    assert_eq!(hash, engine::hash_state(&live));
    assert_eq!(row.final_hash.as_deref(), Some(hash.as_str()));
    assert_eq!(serde_json::to_value(folded.state.result).ok(), serde_json::to_value(live.result).ok());
}

#[tokio::test(start_paused = true)]
async fn r7859002_a_token_seat_is_automated_in_portraits_loadouts_and_replay_and_a_ladder_bot_is_not() {
    let t = token_match((true, false), true, PLAY).await;
    let robot = connect(&t, bot(&t.owner_token)).await;
    let human = connect(&t, person(&t.rival)).await;
    let watcher = account(&t.app, 3, "Watcher").await;
    let watching = create_fake_socket();
    t.app
        .matches
        .attach_watcher(&t.app, MATCH_ID, &t.owner.id, &watcher.id, &watcher.name, watching.socket())
        .await
        .expect("the watcher attaches");
    t.idle().await;
    let mark = json!({ "p1": true, "p2": false });
    for socket in [&robot, &human] {
        assert_eq!(socket.of_type("portraits")[0]["automated"], mark);
        assert_eq!(socket.of_type("loadouts")[0]["automated"], mark);
    }
    assert_eq!(watching.of_type("loadouts")[0]["automated"], mark, "the watch socket");

    human.receive_json(json!({ "type": "action", "action": { "type": "concede", "nonce": "give-up" } }));
    t.idle().await;
    assert!(t.actor().engine_state().result.is_some());
    let page =
        api_expect(200, &t.app, "GET", &format!("/api/replays/{MATCH_ID}"), &t.rival.token, Value::Null)
            .await;
    assert_eq!(page["automated"], mark, "the replay");

    // R2614000: a ladder bot's seat is no token's; no frame, and nothing a replay reads, marks it.
    let ladder = super::bot_seat::bot_match("seed-ladder-unmarked", P1, PersonaName::Balanced, true).await;
    for frame_type in ["portraits", "loadouts"] {
        assert!(!ladder.socket.of_type(frame_type).is_empty(), "{frame_type}");
        assert!(!frames_hold_key(&ladder.socket, frame_type, "automated"), "{frame_type}");
    }
    // The frozen loadouts a replay page reads its mark from.
    assert!(!ladder.actor.automated(P1) && !ladder.actor.automated(P2));
}

#[tokio::test(start_paused = true)]
async fn r7859003_against_a_person_bot_actions_are_applied_the_gap_apart() {
    let t = token_match((true, false), true, PLAY).await;
    let robot = connect(&t, bot(&t.owner_token)).await;
    let human = connect(&t, person(&t.rival)).await;
    let mulligan = |socket: &FakeSocket, legal: Option<Vec<Value>>| {
        let legal = legal.unwrap_or_else(|| {
            socket.of_type("view").last().expect("a view")["legal"].as_array().expect("legal").clone()
        });
        legal.into_iter().find(|body| body["type"] == "mulligan").expect("a mulligan is legal")
    };
    act(&robot, "m-bot", &mulligan(&robot, pending_legal(&robot)));
    t.idle().await;
    assert_eq!(answer_to(&robot, "m-bot").expect("an answer")["type"], "ack");
    act(&human, "m-person", &mulligan(&human, None));
    t.idle().await;
    if t.actor().engine_state().active == P2 {
        act(&human, "end-person", &json!({ "type": "endTurn" }));
        t.idle().await;
    }
    assert_eq!(t.actor().engine_state().active, P1);

    act(&robot, "end-bot", &json!({ "type": "endTurn" }));
    t.idle().await;
    assert!(answer_to(&robot, "end-bot").is_none(), "held inside the gap");
    let gap = u64::try_from(BOT_MIN_ACTION_GAP_MS).expect("a gap");
    tokio::time::advance(Duration::from_millis(gap - 1)).await;
    t.idle().await;
    assert!(answer_to(&robot, "end-bot").is_none(), "still held");
    tokio::time::advance(Duration::from_millis(1)).await;
    t.idle().await;
    assert_eq!(answer_to(&robot, "end-bot").expect("answered once the gap is out")["type"], "ack");

    let log = q!(t.app, matches_actions(MATCH_ID));
    let at = |nonce: &str| log.iter().find(|row| row.action.nonce == nonce).map(|row| row.at).expect(nonce);
    assert!(at("end-bot") - at("m-bot") >= BOT_MIN_ACTION_GAP_MS, "{} {}", at("end-bot"), at("m-bot"));
}

#[tokio::test(start_paused = true)]
async fn r7859004_a_token_without_the_modes_scope_is_refused_at_the_upgrade() {
    let t = token_match((true, false), true, &["account:read"]).await;
    let refused = connect(&t, bot(&t.owner_token)).await;
    assert_eq!(refused.close_code(), Some(WS_CLOSE.forbidden));
    let error = refused.of_type("error");
    assert_eq!(error[0]["code"], "forbidden");
    assert!(error[0]["message"].as_str().is_some_and(|message| message.contains("play:ranked")), "{error:?}");

    // An unranked match no queue or challenge bound a token to takes none (R7862009).
    let unranked = token_match((true, false), false, PLAY).await;
    assert_eq!(connect(&unranked, bot(&unranked.owner_token)).await.close_code(), Some(WS_CLOSE.forbidden));

    // A token that does not pass is one refusal, as a `Bot` route's is (R7858001).
    let unknown = connect(&t, bot("jkb_not-a-token")).await;
    assert_eq!(unknown.close_code(), Some(WS_CLOSE.unauthorized));
    assert_eq!(unknown.of_type("error")[0]["message"], "this bot token is not valid");
}

#[tokio::test(start_paused = true)]
async fn r7859004_a_token_on_a_persons_seat_and_a_person_on_a_bot_seat_are_refused() {
    let t = token_match((true, false), true, PLAY).await;
    let on_persons_seat = connect(&t, bot(&t.rival_token)).await;
    assert_eq!(on_persons_seat.close_code(), Some(WS_CLOSE.forbidden));
    let on_bots_seat = connect(&t, person(&t.owner)).await;
    assert_eq!(on_bots_seat.close_code(), Some(WS_CLOSE.forbidden));
    assert!(
        on_bots_seat.of_type("error")[0]["message"].as_str().is_some_and(|text| text.contains("bot token"))
    );
    // The seats' rightful drivers are taken.
    assert!(connect(&t, bot(&t.owner_token)).await.is_open());
    assert!(connect(&t, person(&t.rival)).await.is_open());
}

#[tokio::test(start_paused = true)]
async fn r7859005_r7860000_a_bot_seats_conduct_is_counted_and_written_with_the_result() {
    let t = token_match((true, false), true, PLAY).await;
    let robot = connect(&t, bot(&t.owner_token)).await;
    let human = connect(&t, person(&t.rival)).await;
    let token_id = q!(t.app, bot_tokens_list(&t.owner.id))[0].id.clone();

    robot.receive("not json");
    t.idle().await;
    let mulligan =
        |legal: Vec<Value>| legal.into_iter().find(|body| body["type"] == "mulligan").expect("a mulligan");
    act(&robot, "m-bot", &mulligan(pending_legal(&robot).expect("legal")));
    let person_legal =
        human.of_type("view").last().expect("a view")["legal"].as_array().expect("legal").clone();
    act(&human, "m-person", &mulligan(person_legal));
    t.idle().await;

    // R7860000: whether ending the turn now would be its turn and idle.
    let pin = Pinned::of(TEST_CATALOG_VERSION).expect("a pin");
    let turn_now = |t: &Table| {
        let state = t.actor().engine_state();
        let legal = engine::legal_actions(pin, &state, P1);
        let ours = state.active == P1 && state.phase == Phase::Main;
        let idle = state.players[P1].mana.current > 0
            && legal.iter().any(|body| matches!(body, ActionBody::Play { .. }));
        (i32::from(ours), i32::from(ours && idle))
    };
    let (e1_turn, e1_idle) = turn_now(&t);

    // Inside the gap: the first is held, the second paced.
    act(&robot, "e1", &json!({ "type": "endTurn" }));
    act(&robot, "e2", &json!({ "type": "endTurn" }));
    t.idle().await;
    assert_eq!(answer_to(&robot, "e2").expect("paced")["code"], "rate_limited");
    tokio::time::advance(Duration::from_millis(u64::try_from(BOT_MIN_ACTION_GAP_MS).expect("a gap"))).await;
    t.idle().await;
    let e1_refused = i32::from(answer_to(&robot, "e1").expect("e1 answered")["type"] == "error");
    let mut refused = e1_refused;

    // The person hands the bot the turn, and the bot's clock runs out.
    if t.actor().engine_state().active == P2 {
        act(&human, "end-person", &json!({ "type": "endTurn" }));
        t.idle().await;
    }
    assert_eq!(t.actor().engine_state().active, P1);
    let (_, timeout_idle) = turn_now(&t);
    let turn_ms = turn_clock_ms(t.actor().engine_state().turn);
    tokio::time::advance(Duration::from_millis(u64::try_from(turn_ms).expect("a clock") + 1_000)).await;
    t.idle().await;
    assert_eq!(t.actor().engine_state().active, P2, "the bot's turn timed out");

    // Not its turn: the reducer refuses.
    act(&robot, "late", &json!({ "type": "endTurn" }));
    t.idle().await;
    assert_eq!(answer_to(&robot, "late").expect("refused")["code"], "illegal_action");
    refused += 1;

    human.receive_json(json!({ "type": "action", "action": { "type": "concede", "nonce": "give-up" } }));
    t.idle().await;
    assert!(t.actor().engine_state().result.is_some());

    let rows = q!(t.app, bot_conduct_for_token(&token_id));
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    assert_eq!((row.match_id.as_str(), row.seat, row.token_id.as_str()), (MATCH_ID, P1, token_id.as_str()));
    assert_eq!((row.refused, row.too_fast, row.expired, row.malformed), (refused, 1, 1, 1), "{row:?}");
    // R7860000: four actions sent (the mulligan, e1, the paced e2, the late one); its turns are e1's when it
    // ended one and the one the clock ended; the person conceded, so the bot won against a person.
    let e1_ended = e1_turn * (1 - e1_refused);
    assert_eq!(row.actions_sent, 4, "{row:?}");
    assert_eq!((row.turns, row.clock_turns), (e1_ended + 1, 1), "{row:?}");
    // The turn the clock ended had mana and a play, yet it is a clock turn only, never also idle.
    assert_eq!(timeout_idle, 1, "the timed-out turn could have played");
    assert_eq!(row.idle_turns, e1_idle * (1 - e1_refused), "{row:?}");
    assert_eq!(row.ending, Some(GameEnding::Win), "{row:?}");
    assert!(row.ended_turn.is_some_and(|turn| turn >= 1), "{row:?}");
    assert!(row.vs_person && !row.objected, "{row:?}");
    // The person's seat is counted for no one.
    let rival_token = q!(t.app, bot_tokens_list(&t.rival.id))[0].id.clone();
    assert!(q!(t.app, bot_conduct_for_token(&rival_token)).is_empty());
}

/// Sets the owner's token to `standing` with a suspension ending at `until`.
async fn set_standing(t: &Table, standing: BotStanding, until: Option<i64>) -> String {
    let token_id = q!(t.app, bot_tokens_list(&t.owner.id))[0].id.clone();
    let update = jackioh_server::bot_api::store::BotStandingUpdate {
        standing,
        strikes: 1,
        suspended_until: until,
        standing_since: 0,
        reasons: Vec::new(),
    };
    q!(t.app, bot_standing_set(&token_id, &update));
    token_id
}

#[tokio::test(start_paused = true)]
async fn r7860017_a_throttled_token_is_refused_a_seat_against_a_person() {
    let t = token_match((true, false), true, PLAY).await;
    let token_id = set_standing(&t, BotStanding::Throttled, None).await;
    let refused = connect(&t, bot(&t.owner_token)).await;
    assert_eq!(refused.close_code(), Some(WS_CLOSE.forbidden));
    let message = refused.of_type("error")[0]["message"].as_str().unwrap_or_default().to_string();
    assert!(message.contains("throttled"), "{message}");
    // R7860010: a throttled token's refused seat counts in its hour.
    assert_eq!(t.app.bot_tally.take(&token_id).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn r7860017_a_suspended_token_is_refused_at_the_socket_and_returns_as_probation() {
    let t = token_match((true, false), true, PLAY).await;
    let hour = jackioh_server::config::BOT_CONDUCT_HOUR_MS;
    let token_id = set_standing(&t, BotStanding::Suspended, Some(jackioh_server::app::now_ms() + hour)).await;
    let refused = connect(&t, bot(&t.owner_token)).await;
    assert_eq!(refused.close_code(), Some(WS_CLOSE.forbidden));
    assert!(
        refused.of_type("error")[0]["message"].as_str().is_some_and(|message| message.contains("suspended"))
    );
    tokio::time::advance(Duration::from_millis(u64::try_from(hour).expect("an hour"))).await;
    // Back on probation, it plays the qualifier again before a ranked seat (R7861000).
    let back = connect(&t, bot(&t.owner_token)).await;
    assert_eq!(back.close_code(), Some(WS_CLOSE.forbidden), "{:?}", back.of_type("error"));
    assert!(
        back.of_type("error")[0]["message"].as_str().is_some_and(|message| message.contains("probation")),
        "{:?}",
        back.of_type("error")
    );
    let standing = q!(t.app, bot_standing_get(&token_id)).expect("a standing");
    assert_eq!((standing.standing, standing.strikes), (BotStanding::Probation, 1));
    let feed = q!(t.app, notifications_page(&t.owner.id, None, 10));
    assert_eq!(feed.len(), 1, "the lapse is one change: {feed:?}");
    assert_eq!(feed[0].payload["standing"], "probation");
}

/// Every seat keeps its opening hand, then the rival concedes; answers the record the game left.
async fn file_a_conceded_game(t: &Table, robot: &FakeSocket, rival: &FakeSocket) -> Value {
    let keep = |seat: PlayerId| {
        let legal = expected_legal(&t.actor(), seat);
        legal.into_iter().find(|body| body["type"] == "mulligan").expect("a mulligan")
    };
    act(robot, "keep-owner", &keep(P1));
    act(rival, "keep-rival", &keep(P2));
    t.idle().await;
    act(rival, "give-up", &json!({ "type": "concede" }));
    t.idle().await;
    // Against a person a token's action may be held for the gap (R7859003).
    tokio::time::advance(Duration::from_millis(u64::try_from(BOT_MIN_ACTION_GAP_MS).expect("a gap"))).await;
    t.idle().await;
    assert!(t.actor().engine_state().result.is_some(), "the rival conceded");
    let records = to_json(&fake_lock(&t.app).await.tables.game_records);
    let records = records.as_array().expect("a list");
    assert_eq!(records.len(), 1, "one game filed");
    records[0].clone()
}

/// The decklists the ladder bots are dealt from, each sorted (`bots::pool`).
async fn peoples_decklists(t: &Table) -> Vec<Vec<String>> {
    let record = to_json(&fake_lock(&t.app).await.tables.game_records)[0].clone();
    let patch = record["patch"].as_str().expect("a patch").to_string();
    q!(t.app, stats_decklists(&patch)).into_iter().map(|list| list.key).collect()
}

#[tokio::test(start_paused = true)]
async fn r8803000_two_token_seats_file_ai_and_leave_no_decklist() {
    let t = token_match_in((true, true), true, PLAY, Some(QueueMode::Bo1)).await;
    let (robot, rival) = (connect(&t, bot(&t.owner_token)).await, connect(&t, bot(&t.rival_token)).await);
    let record = file_a_conceded_game(&t, &robot, &rival).await;
    assert_eq!(record["source"], "live");
    assert_eq!(record["pilots"], json!({ "p1": "ai", "p2": "ai" }));
    assert_eq!(peoples_decklists(&t).await, Vec::<Vec<String>>::new());
}

#[tokio::test(start_paused = true)]
async fn r8803000_a_token_against_a_person_files_ai_and_human_and_keeps_only_the_persons_decklist() {
    let t = token_match_in((true, false), true, PLAY, Some(QueueMode::Bo1)).await;
    let (robot, human) = (connect(&t, bot(&t.owner_token)).await, connect(&t, person(&t.rival)).await);
    let record = file_a_conceded_game(&t, &robot, &human).await;
    assert_eq!(record["pilots"], json!({ "p1": "ai", "p2": "human" }));
    let mut persons = rival_deck(Some(QueueMode::Bo1));
    persons.sort();
    assert_eq!(peoples_decklists(&t).await, vec![persons]);
}

#[tokio::test(start_paused = true)]
async fn r8803000_a_token_seats_telemetry_is_ai_and_no_think_time_is_fitted_from_it() {
    let t = token_match_in((true, false), true, PLAY, Some(QueueMode::Bo1)).await;
    let (robot, human) = (connect(&t, bot(&t.owner_token)).await, connect(&t, person(&t.rival)).await);
    file_a_conceded_game(&t, &robot, &human).await;

    let played = q!(t.app, play_telemetry_of(MATCH_ID));
    let pilot_at = |seat: PlayerId| if seat == P1 { Pilot::Ai } else { Pilot::Human };
    for seat in [P1, P2] {
        assert!(played.action_timings.iter().any(|row| row.seat == seat), "{seat} left a timing");
        assert!(played.match_signals.iter().any(|row| row.seat == seat), "{seat} left its signals");
    }
    for row in &played.action_timings {
        assert_eq!(row.pilot, pilot_at(row.seat), "{row:?}");
    }
    for row in &played.match_signals {
        assert_eq!(row.pilot, pilot_at(row.seat), "{row:?}");
    }
    // Every fitted sample is one of the person's moves.
    let fitted: usize = fit_think_times(&played.action_timings, 1).iter().map(|fit| fit.samples).sum();
    let persons = played.action_timings.iter().filter(|row| row.seat == P2).count();
    assert_eq!(fitted, persons);
}

// #8870, state 40 (BS4): the seat is the bound token's alone.
#[tokio::test(start_paused = true)]
async fn r7862009_a_bound_seat_refuses_the_accounts_other_token() {
    let t = token_match((true, false), true, PLAY).await;
    let bound = q!(t.app, bot_tokens_list(&t.owner.id))[0].id.clone();
    let other = mint_bot(&t.app, &t.owner, PLAY).await;
    let good = jackioh_server::bot_api::store::BotStandingUpdate {
        standing: BotStanding::Good,
        strikes: 0,
        suspended_until: None,
        standing_since: 0,
        reasons: Vec::new(),
    };
    for token in q!(t.app, bot_tokens_list(&t.owner.id)).iter().filter(|token| token.id != bound) {
        q!(t.app, bot_standing_set(&token.id, &good));
    }
    let refused = connect(&t, bot(&other)).await;
    assert_eq!(refused.close_code(), Some(WS_CLOSE.forbidden));
    assert_eq!(refused.of_type("error")[0]["message"], "another bot token plays this seat");
    assert!(connect(&t, bot(&t.owner_token)).await.is_open());
}

// #8870, state 40 (BS6): the mark is frozen with the match.
#[tokio::test(start_paused = true)]
async fn r7859002_a_seat_whose_token_is_revoked_still_refuses_its_person() {
    let t = token_match((true, false), true, PLAY).await;
    let bound = q!(t.app, bot_tokens_list(&t.owner.id))[0].id.clone();
    let path = format!("/api/account/bots/{bound}");
    api_expect(200, &t.app, "DELETE", &path, &t.owner.token, json!({})).await;
    let revoked = connect(&t, bot(&t.owner_token)).await;
    assert_eq!(revoked.close_code(), Some(WS_CLOSE.unauthorized));
    let owner = connect(&t, person(&t.owner)).await;
    assert_eq!(owner.close_code(), Some(WS_CLOSE.forbidden));
    assert_eq!(owner.of_type("error")[0]["message"], "a bot token plays this seat");
}

// #8870, state 40 (BS8): R7860017 refuses the next upgrade; whether the open socket closes is unspecified.
#[tokio::test(start_paused = true)]
async fn a_token_throttled_during_its_game_keeps_its_socket_and_is_refused_the_next() {
    let t = token_match((true, false), true, PLAY).await;
    let held = connect(&t, bot(&t.owner_token)).await;
    assert!(held.is_open());
    set_standing(&t, BotStanding::Throttled, None).await;
    t.idle().await;
    assert!(held.is_open());
    let next = connect(&t, bot(&t.owner_token)).await;
    assert_eq!(next.close_code(), Some(WS_CLOSE.forbidden));
    assert!(held.is_open(), "a refused upgrade takes no seat");
}

// ---- R9413000: a token's seat that never connects ----

/// Lets the disconnect grace (R79) of whichever seat is away run out and waits for the match's result.
async fn run_out_the_grace(t: &Table) {
    let grace = u64::try_from(DISCONNECT_GRACE_SECONDS).expect("a grace");
    tokio::time::advance(Duration::from_secs(grace)).await;
    for _ in 0..200 {
        t.idle().await;
        if q!(t.app, results_get_by_match(MATCH_ID)).is_some() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no result after the grace");
}

async fn owners_conduct(t: &Table) -> Vec<BotConductRow> {
    let token_id = q!(t.app, bot_tokens_list(&t.owner.id))[0].id.clone();
    q!(t.app, bot_conduct_for_token(&token_id))
}

#[tokio::test(start_paused = true)]
async fn r9413000_a_token_that_never_attaches_has_one_abandon_row_once_the_grace_runs_out() {
    let t = token_match((true, false), true, PLAY).await;
    let _human = connect(&t, person(&t.rival)).await;
    assert!(owners_conduct(&t).await.is_empty(), "nothing before the result");
    run_out_the_grace(&t).await;

    let result = q!(t.app, results_get_by_match(MATCH_ID)).expect("the result");
    assert_eq!(result.winner_profile_id.as_deref(), Some(t.rival.id.as_str()), "the person wins");
    let rows = owners_conduct(&t).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    assert_eq!((row.match_id.as_str(), row.seat), (MATCH_ID, P1));
    assert_eq!(row.ending, Some(GameEnding::Abandon), "{row:?}");
    assert!(row.vs_person && !row.objected, "{row:?}");
    assert_eq!(
        (row.refused, row.too_fast, row.expired, row.malformed, row.actions_sent, row.turns),
        (0, 0, 0, 0, 0, 0),
        "{row:?}"
    );
    // The person's seat is counted for no one.
    let rival_token = q!(t.app, bot_tokens_list(&t.rival.id))[0].id.clone();
    assert!(q!(t.app, bot_conduct_for_token(&rival_token)).is_empty());
}

#[tokio::test(start_paused = true)]
async fn r9413000_a_bot_that_attached_and_left_has_one_row() {
    let t = token_match((true, false), true, PLAY).await;
    let robot = connect(&t, bot(&t.owner_token)).await;
    let _human = connect(&t, person(&t.rival)).await;
    robot.receive("not json");
    t.idle().await;
    robot.drop();
    t.idle().await;
    run_out_the_grace(&t).await;

    let rows = owners_conduct(&t).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        (rows[0].ending, rows[0].malformed),
        (Some(GameEnding::Abandon), 1),
        "its actor's row: {rows:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn r9413000_a_person_who_never_shows_up_gives_the_bot_no_abandon() {
    let t = token_match((true, false), true, PLAY).await;
    let _robot = connect(&t, bot(&t.owner_token)).await;
    run_out_the_grace(&t).await;

    let result = q!(t.app, results_get_by_match(MATCH_ID)).expect("the result");
    assert_eq!(result.winner_profile_id.as_deref(), Some(t.owner.id.as_str()));
    let rows = owners_conduct(&t).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].ending, Some(GameEnding::Win), "{rows:?}");
}

#[tokio::test(start_paused = true)]
async fn r9413000_a_seat_the_server_refused_is_no_abandon() {
    let t = token_match((true, false), true, PLAY).await;
    set_standing(&t, BotStanding::Throttled, None).await;
    let refused = connect(&t, bot(&t.owner_token)).await;
    assert_eq!(refused.close_code(), Some(WS_CLOSE.forbidden));
    let _human = connect(&t, person(&t.rival)).await;
    run_out_the_grace(&t).await;

    assert!(owners_conduct(&t).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn r9413000_a_bot_that_never_returns_after_a_restart_abandoned_the_game() {
    let t = token_match((true, false), true, PLAY).await;
    let _robot = connect(&t, bot(&t.owner_token)).await;
    let _human = connect(&t, person(&t.rival)).await;
    t.app.matches.stop(MATCH_ID).await;
    let _back = connect(&t, person(&t.rival)).await;
    run_out_the_grace(&t).await;

    let rows = owners_conduct(&t).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0].seat, rows[0].ending), (P1, Some(GameEnding::Abandon)), "{rows:?}");
}

/// R9577000: a bot's socket signs in as a person's does: it is its account's, no longer a handshake of its
/// address, so the bots a developer runs behind one address leave the next one its handshake.
#[tokio::test]
async fn r9577000_a_bots_socket_is_counted_as_its_accounts_once_its_token_passes() {
    let t = token_match((true, false), true, PLAY).await;
    let limits =
        SocketLimits { handshakes_per_address: 1, connections_per_address: 1, ..SocketLimits::default() };
    let listening = listen_held_to(&t.app, limits).await;
    let query = format!("matchId={MATCH_ID}");
    let mut bot = open(listening.port, &query, &[WS_SUBPROTOCOL, &bot_protocol(&t.owner_token)]).await.open();
    assert_eq!(bot.first_view().await["viewer"], "p1");
    // Not 429: the bot's handshake is over. Refused as the address's second connection: the bot is its first.
    let person = open(listening.port, &query, &[WS_SUBPROTOCOL, &bearer_protocol(&t.rival.token)]).await;
    assert_eq!(person.open().close_code().await, WS_CLOSE_ADDRESS_FULL);
}

// ---- R9757000: which refused upgrades a token's hour counts ----

/// The close code of an upgrade for a match the account is not in. One the limits let through is then
/// refused without a seat, which counts nothing, so the hour holds only rate-limit refusals.
async fn upgrade(b: &Bench, token: &str) -> u16 {
    let socket = create_fake_socket();
    let uri: axum::http::Uri = format!("/ws/match?matchId={MATCH_ID}").parse().expect("a uri");
    handle_match_socket(&b.app, &socket.socket(), &uri, bot(token)).await;
    settle().await;
    socket.close_code().expect("a closed socket")
}

#[tokio::test(start_paused = true)]
async fn r9757000_an_upgrade_the_account_refuses_inside_the_allowance_is_not_counted() {
    let b = bench().await;
    owner_spends_the_account(&b).await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        assert_eq!(upgrade(&b, &b.token).await, WS_CLOSE.rate_limited);
    }
    assert_eq!(refused(&b, &b.token_id), 0);
    assert_eq!(upgrade(&b, &b.token).await, WS_CLOSE.rate_limited);
    assert_eq!(refused(&b, &b.token_id), 1);
}

#[tokio::test(start_paused = true)]
async fn r9757000_an_upgrade_past_the_tokens_own_allowance_is_counted() {
    let b = bench().await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        assert_ne!(upgrade(&b, &b.token).await, WS_CLOSE.rate_limited);
    }
    assert_eq!(refused(&b, &b.token_id), 0);
    for _ in 0..5 {
        assert_eq!(upgrade(&b, &b.token).await, WS_CLOSE.rate_limited);
    }
    assert_eq!(refused(&b, &b.token_id), 5);
}

#[tokio::test(start_paused = true)]
async fn r9757000_three_tokens_flooding_upgrades_are_each_counted() {
    let b = bench().await;
    let tokens =
        [(b.token.clone(), b.token_id.clone()), another_token(&b, PLAY).await, another_token(&b, PLAY).await];
    let over = usize::try_from(BOT_HOUR_REFUSALS_MAX).expect("a max");
    let mut granted = [0_usize; 3];
    for _ in 0..BOT_REQUESTS_PER_MINUTE + over + 1 {
        for (granted, (token, _)) in granted.iter_mut().zip(&tokens) {
            if upgrade(&b, token).await != WS_CLOSE.rate_limited {
                *granted += 1;
            }
        }
    }
    for (granted, (_, token_id)) in granted.into_iter().zip(&tokens) {
        assert!(granted < BOT_REQUESTS_PER_MINUTE, "the account's limit, not its own, refused it: {granted}");
        let counted = refused(&b, token_id);
        assert!(counted > over, "past the hour's limit: {counted}");
    }
}
