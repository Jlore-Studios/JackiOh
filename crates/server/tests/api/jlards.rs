//! Jlore Jlards on the server (SPEC §9.5, §9.12, issue #10375): its switch (R10375003), its queue, rooms,
//! lobbies and challenges, and the ladder of its own a game of it moves (R10375000).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::config::JLARDS_EDITION;
use jackioh_engine::{ActionBody, ActionType, PlayerId};
use jackioh_server::actor::engine::{Pinned, legal_actions, summarize_with_swing_turns};
use jackioh_server::actor::registry::stored_fold_args;
use jackioh_server::api::queue::try_pair;
use jackioh_server::api::rematch::rematch_offer_count;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::JLARDS_ACTIONS_PER_SECOND;
use jackioh_server::db::store::{MatchRow, NewBot, QueueMode};
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};
use jackioh_server::jlards::E2E_JLARDS_PATH;
use jackioh_server::ranked::ladder::Ladder;

use crate::support::deps::{TestAppOptions, add_user, call, env_with, test_app_with};
use crate::support::socket::{create_fake_socket, settle};
use crate::support::store::{Account, account, befriend, fake_lock, from, q, uuid};

const CONSTANTS: &str = "/api/jlards/constants";

/// An app with `JLARDS` as given, outside end-to-end mode, over `db` when one is handed on.
async fn app_over(switch: &str, db: Option<jackioh_server::db::store::Db>) -> Arc<App> {
    test_app_with(TestAppOptions {
        env: vec![("JLARDS".to_string(), switch.to_string())],
        e2e: false,
        skip_fixtures: true,
        db,
        ..TestAppOptions::default()
    })
    .await
}

async fn app(switch: &str) -> Arc<App> {
    app_over(switch, None).await
}

/// `open`'s store behind a server whose switch is off, as a deploy that closes the mode leaves it, with the
/// same people signed in.
async fn closed_over(open: &Arc<App>, people: &[&Account]) -> Arc<App> {
    let closed = app_over("off", Some(open.db.clone())).await;
    for who in people {
        let n: u32 = who
            .id
            .rsplit('-')
            .next()
            .and_then(|tail| tail.trim_start_matches('0').parse().ok())
            .expect("uuid(n)");
        assert_eq!(who.id, uuid(n), "an account of `account`'s");
        assert_eq!(
            add_user(&closed, &format!("user-{n}"), &format!("user-{n}@example.test"), true),
            who.token
        );
    }
    closed
}

async fn two(app: &Arc<App>) -> (Account, Account) {
    (account(app, 1, "Ana").await, account(app, 2, "Bo").await)
}

async fn post(app: &Arc<App>, who: &Account, path: &str, body: Value) -> (u16, Value) {
    let (status, _, answer) = call(app, "POST", path, Some(&who.token), body).await;
    (status, answer)
}

async fn get(app: &Arc<App>, who: &Account, path: &str) -> Value {
    let (status, _, answer) = call(app, "GET", path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{path}: {answer}");
    answer
}

async fn matches_made(app: &App) -> usize {
    fake_lock(app).await.tables.matches.iter().filter(|row| !row.players.1.is_empty()).count()
}

#[test]
fn r10375003_jlards_takes_on_or_off_and_is_off_unset() {
    let on = |extra: &[(&str, &str)]| load_env(&env_with(extra)).expect("a valid environment").jlards;
    assert!(!on(&[]), "off unless it is set");
    assert!(!on(&[("JLARDS", " ")]));
    assert!(!on(&[("JLARDS", "off")]));
    assert!(!on(&[("BATTLEGROUNDS", "on")]), "one mode's switch opens no other");
    assert!(on(&[("JLARDS", "on")]));
    let refused = load_env(&env_with(&[("JLARDS", "yes")])).expect_err("only on or off").to_string();
    assert!(refused.contains("JLARDS") && refused.contains("'on'") && refused.contains("'off'"), "{refused}");
    assert!(SERVER_ONLY_ENV_VARS.contains(&"JLARDS"));
}

#[tokio::test(start_paused = true)]
async fn r10375003_the_client_is_told_whether_the_mode_is_open() {
    for (switch, open) in [("on", true), ("off", false)] {
        let app = app(switch).await;
        let (who, _) = two(&app).await;
        assert_eq!(get(&app, &who, "/api/auth/me").await["jlardsOpen"], json!(open));
        let (status, _, body) = call(&app, "GET", CONSTANTS, None, Value::Null).await;
        let (unknown, _, nothing) = call(&app, "GET", "/api/jlards/nothing", None, Value::Null).await;
        if open {
            assert_eq!((status, body), (200, json!({ "open": true })));
        } else {
            assert_eq!((status, body), (unknown, nothing), "a route that is not there");
        }
    }
}

/// Every body that names a mode, with the mode closed: answered as a mode the server never had.
#[tokio::test(start_paused = true)]
async fn r10375003_no_door_takes_the_mode_while_it_is_closed() {
    let app = app("off").await;
    let (a, b) = two(&app).await;
    befriend(&app, &a, &b).await;
    let of = |mode: &str| {
        [
            ("/api/queue", json!({ "mode": mode })),
            ("/api/rooms", json!({ "mode": mode })),
            ("/api/challenges", json!({ "friendId": b.id, "mode": mode })),
            ("/api/lobbies", json!({ "format": "duel", "mode": mode })),
            ("/api/daily/seeks", json!({ "mode": mode, "perMoveDays": 1 })),
        ]
    };
    for ((path, asked), (_, unknown)) in of("jlards").into_iter().zip(of("jlord")) {
        let refused = post(&app, &a, path, asked).await;
        assert!((400..500).contains(&refused.0), "{path}: {refused:?}");
        assert_eq!(refused, post(&app, &a, path, unknown).await, "{path}");
    }
    let (_, room) = post(&app, &a, "/api/rooms", json!({ "mode": "random" })).await;
    let code = room["code"].as_str().expect("a room").to_string();
    let (status, body) =
        post(&app, &b, &format!("/api/rooms/{code}/join"), json!({ "mode": "jlards" })).await;
    assert_eq!((status, &body["error"]["code"]), (400, &json!("bad_request")), "{body}");
    assert_eq!(matches_made(&app).await, 0);
    // Its ladder reads as one the server does not know, which is Constructed (R2778000).
    assert_eq!(get(&app, &a, "/api/ranked?ladder=jlards").await["ladder"], "constructed");
    assert_eq!(get(&app, &a, "/api/leaderboard?ladder=jlards").await["ladder"], "constructed");
}

#[tokio::test(start_paused = true)]
async fn r10380000_only_an_end_to_end_server_opens_and_closes_the_mode() {
    for (switch, open) in [("on", true), ("off", false)] {
        let app = app(switch).await;
        let (_, _, nothing) = call(&app, "POST", "/api/jlards/nothing", None, json!({})).await;
        let (status, _, body) = call(&app, "POST", E2E_JLARDS_PATH, None, json!({ "open": !open })).await;
        assert_eq!((status, &body), (404, &nothing), "JLARDS={switch}: no end-to-end server");
        let (who, _) = two(&app).await;
        assert_eq!(get(&app, &who, "/api/auth/me").await["jlardsOpen"], json!(open), "JLARDS alone says");
    }
}

#[tokio::test(start_paused = true)]
async fn r10380000_a_closed_end_to_end_server_knows_no_jlards() {
    let app =
        test_app_with(TestAppOptions { e2e: true, skip_fixtures: true, ..TestAppOptions::default() }).await;
    let (who, _) = two(&app).await;
    let tell = async |body: Value| call(&app, "POST", E2E_JLARDS_PATH, None, body).await;
    let constants = async || call(&app, "GET", CONSTANTS, None, Value::Null).await.0;
    assert_eq!(
        (get(&app, &who, "/api/auth/me").await["jlardsOpen"].clone(), constants().await),
        (json!(true), 200)
    );
    for bad in [json!({}), json!({ "open": "no" }), json!({ "open": 0 })] {
        assert_eq!(tell(bad.clone()).await.0, 400, "{bad}");
    }
    assert_eq!(constants().await, 200, "a refused body changes nothing");

    let (status, _, body) = tell(json!({ "open": false })).await;
    assert_eq!((status, body), (200, json!({ "open": false })));
    assert_eq!(
        (get(&app, &who, "/api/auth/me").await["jlardsOpen"].clone(), constants().await),
        (json!(false), 404)
    );
    let refused = post(&app, &who, "/api/queue", json!({ "mode": "jlards" })).await;
    assert_eq!(refused.0, 400, "{refused:?}");
    assert_eq!(
        refused,
        post(&app, &who, "/api/queue", json!({ "mode": "jlord" })).await,
        "a mode it never had"
    );

    assert_eq!(tell(json!({ "open": true })).await.0, 200);
    assert_eq!(
        (get(&app, &who, "/api/auth/me").await["jlardsOpen"].clone(), constants().await),
        (json!(true), 200)
    );
    let (status, body) = post(&app, &who, "/api/queue", json!({ "mode": "jlards" })).await;
    assert_eq!(status, 200, "{body}");
}

/// What a deploy that closes the mode finds: a ticket, a room, a lobby and a finished game of it.
#[tokio::test(start_paused = true)]
async fn r10375003_what_was_opened_before_the_mode_closed_starts_nothing() {
    let open = app("on").await;
    let a = account(&open, 1, "Ana").await;
    let c = account(&open, 3, "Cy").await;
    let d = account(&open, 4, "Di").await;
    let (status, body) = post(&open, &a, "/api/queue", json!({ "mode": "jlards" })).await;
    assert_eq!(status, 200, "{body}");
    let (status, room) = post(&open, &c, "/api/rooms", json!({ "mode": "jlards" })).await;
    assert_eq!((status, &room["mode"]), (200, &json!("jlards")), "{room}");
    let (status, lobby) =
        post(&open, &c, "/api/lobbies", json!({ "format": "duel", "mode": "jlards" })).await;
    assert_eq!(status, 201, "{lobby}");
    let lobby = format!("/api/lobbies/{}", lobby["code"].as_str().expect("a lobby"));
    assert_eq!(post(&open, &d, &format!("{lobby}/enter"), Value::Null).await.0, 200);
    for who in [&c, &d] {
        let (status, body) = post(&open, who, &format!("{lobby}/pick"), json!({ "mode": "jlards" })).await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(post(&open, who, &format!("{lobby}/ready"), json!({ "ready": true })).await.0, 204);
    }

    let closed = closed_over(&open, &[&a, &c, &d]).await;
    assert_eq!(q!(closed, tickets_list_open()).len(), 1, "premise: the ticket outlived the deploy");
    assert_eq!(try_pair(&closed).await.expect("a sweep").made, 0);
    let open_tickets = q!(closed, tickets_list_open());
    assert!(open_tickets.is_empty(), "canceled, so nobody waits for a game that cannot come");
    let code = room["code"].as_str().expect("a room");
    for mode in ["jlards", "random"] {
        let (status, body) =
            post(&closed, &d, &format!("/api/rooms/{code}/join"), json!({ "mode": mode })).await;
        assert!((400..500).contains(&status), "{mode}: {body}");
    }
    let (status, body) = post(&closed, &c, &format!("{lobby}/start"), Value::Null).await;
    assert_eq!(
        (status, &body["error"]["message"]),
        (409, &json!("Jlore Jlards is closed right now.")),
        "{body}"
    );
    assert_eq!(matches_made(&closed).await, 0);
}

// ---- A game of it ----

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

async fn row_of(app: &App, match_id: &str) -> MatchRow {
    q!(app, matches_get(match_id)).expect("the match's row")
}

/// What a person at the table does: answers what they are asked, plays and attacks with what they can, buys the
/// dearest pile their mana reaches, then ends the turn.
fn choose(legal: &[ActionBody]) -> Option<ActionBody> {
    const ORDER: [ActionType; 6] = [
        ActionType::Mulligan,
        ActionType::Answer,
        ActionType::Play,
        ActionType::Attack,
        ActionType::Buy,
        ActionType::EndTurn,
    ];
    ORDER.iter().find_map(|kind| legal.iter().rev().find(|body| body.action_type() == *kind).cloned())
}

/// Plays `actor`'s game to its end, `people`'s seats by [`choose`] and any other by its ladder bot, and waits
/// for the result to be written. Answers how many cards were bought.
async fn play_out(app: &App, match_id: &str, people: &[PlayerId]) -> usize {
    let actor = app.matches.get(match_id).expect("the match's actor");
    let mut bought = 0;
    for step in 0..20_000 {
        actor.idle().await;
        let state = actor.engine_state();
        if state.result.is_some() {
            wait_for_result(app, match_id).await;
            return bought;
        }
        let turn = people.iter().find_map(|seat| {
            choose(&legal_actions(Pinned::default(), &state, *seat)).map(|body| (*seat, body))
        });
        let Some((seat, body)) = turn else {
            tokio::time::sleep(BOT_STEP).await;
            continue;
        };
        bought += usize::from(body.action_type() == ActionType::Buy);
        let reply = actor.submit(seat, format!("person-{step}"), body.clone()).await;
        let reply = serde_json::to_value(&reply).expect("a reply");
        assert_eq!(reply["type"], "ack", "{body:?}: {reply}");
    }
    panic!("the game never ended");
}

const BOT_STEP: Duration = Duration::from_millis(250);

async fn wait_for_result(app: &App, match_id: &str) {
    for _ in 0..200 {
        if q!(app, results_get_by_match(match_id)).is_some() {
            return;
        }
        tokio::time::sleep(BOT_STEP).await;
    }
    panic!("no result was written");
}

/// Both people in the queue, and the ranked match it made.
async fn queued(app: &Arc<App>, a: &Account, b: &Account) -> String {
    let (status, waiting) = post(app, a, "/api/queue", json!({ "mode": "jlards" })).await;
    assert_eq!((status, &waiting["status"], &waiting["mode"]), (200, &json!("open"), &json!("jlards")));
    let (status, matched) = post(app, b, "/api/queue", json!({ "mode": "jlards" })).await;
    assert_eq!((status, &matched["status"]), (200, &json!("matched")), "{matched}");
    matched["matchId"].as_str().expect("a match").to_string()
}

/// The match is the mode's: nobody's deck, the edition of the rules it was dealt under, and its own mode.
async fn assert_of_the_mode(app: &App, match_id: &str, ranked: bool) -> MatchRow {
    let row = row_of(app, match_id).await;
    assert_eq!(row.ranked, Some(ranked));
    assert_eq!(row.jlards_edition, Some(JLARDS_EDITION));
    assert_eq!(row.decks, (vec![], vec![]));
    assert_eq!(q!(app, matches_mode_of(match_id)), Some(QueueMode::Jlards));
    row
}

/// Its ladder counts `who`'s one game and the other two hold none.
async fn assert_ranked_on_its_ladder(app: &Arc<App>, who: &Account) {
    for (ladder, games) in [("jlards", 1), ("constructed", 0), ("random", 0)] {
        let standing = get(app, who, &format!("/api/ranked?ladder={ladder}")).await;
        assert_eq!((&standing["ladder"], &standing["record"]["games"]), (&json!(ladder), &json!(games)));
        let board = get(app, who, &format!("/api/leaderboard?ladder={ladder}")).await;
        assert_eq!(board["ladder"], json!(ladder));
        assert_eq!(board["you"]["placementsPlayed"], json!(games), "{ladder}: {board}");
    }
}

/// Reads `who`'s whole replay, which is folded from the row and its log.
async fn replay_steps(app: &Arc<App>, who: &Account, match_id: &str) -> usize {
    let mut steps: Vec<Value> = Vec::new();
    loop {
        let page = get(app, who, &format!("/api/replays/{match_id}?from={}", steps.len())).await;
        let more = page["steps"].as_array().expect("steps").clone();
        assert!(!more.is_empty());
        steps.extend(more);
        if steps.len() as u64 == page["total"].as_u64().expect("a total") {
            break;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
    let last = steps.last().expect("a last step").to_string();
    assert!(last.contains("\"jlards\""), "the replay shows the shop");
    steps.len()
}

#[tokio::test(start_paused = true)]
async fn r10375000_r10375001_two_people_play_a_ranked_game_read_its_ladder_and_rematch() {
    let app = app("on").await;
    let (a, b) = two(&app).await;
    let match_id = queued(&app, &a, &b).await;
    assert_of_the_mode(&app, &match_id, true).await;

    let bought = play_out(&app, &match_id, &[P1, P2]).await;
    assert!(bought > 0, "the shop was used");
    for who in [&a, &b] {
        assert_ranked_on_its_ladder(&app, who).await;
        let profile = q!(app, profiles_get_by_id(&who.id)).expect("a profile");
        let (its, constructed) = (profile.glicko(Ladder::Jlards), profile.glicko(Ladder::Constructed));
        assert_ne!(its.deviation, constructed.deviation, "only its own rating learned from the game");
        assert_eq!(profile.glicko(Ladder::Random), constructed);
        assert!(replay_steps(&app, who, &match_id).await > 1);
    }

    // A rematch is another game of it, unranked unless doubled, whose seats bring no deck either.
    let path = format!("/api/matches/{match_id}/rematch");
    assert_eq!(post(&app, &a, &path, json!({ "stakes": 1 })).await.0, 200);
    let (status, made) = post(&app, &b, &path, json!({ "stakes": 1 })).await;
    let again = made["matchId"].as_str().unwrap_or_else(|| panic!("{status}: {made}")).to_string();
    assert_ne!(again, match_id);
    let row = row_of(&app, &again).await;
    assert_of_the_mode(&app, &again, row.ranked == Some(true)).await;
    assert_eq!(row.players, {
        let first = row_of(&app, &match_id).await.players;
        (first.1, first.0)
    });
}

/// The switch closed between a game and its rematch: the first offer is refused as the status is, and waits for nobody.
#[tokio::test(start_paused = true)]
async fn r10375003_a_rematch_of_a_closed_mode_is_refused_from_its_first_offer() {
    let open = app("on").await;
    let (a, b) = two(&open).await;
    let match_id = queued(&open, &a, &b).await;
    let actor = open.matches.get(&match_id).expect("the match's actor");
    let reply = actor.submit(P1, "concede".to_string(), ActionBody::Concede).await;
    assert_eq!(serde_json::to_value(&reply).expect("a reply")["type"], "ack");
    wait_for_result(&open, &match_id).await;

    let closed = closed_over(&open, &[&a, &b]).await;
    let path = format!("/api/matches/{match_id}/rematch");
    for who in [&a, &b] {
        let (status, body) = post(&closed, who, &path, json!({ "stakes": 1 })).await;
        assert_eq!(
            (status, &body["error"]["message"]),
            (409, &json!("Jlore Jlards is closed right now.")),
            "{body}"
        );
    }
    assert_eq!(call(&closed, "GET", &path, Some(&b.token), Value::Null).await.0, 409);
    assert_eq!(rematch_offer_count(&closed), 0, "nothing was recorded");
}

/// A game that outlives its process is folded again from the row and the log: the same shop, hands and turn.
#[tokio::test(start_paused = true)]
async fn r10375001_a_match_is_rebuilt_and_replayed_in_the_edition_it_froze() {
    let app = app("on").await;
    let (a, b) = two(&app).await;
    let match_id = queued(&app, &a, &b).await;
    let actor = app.matches.get(&match_id).expect("the actor");
    // Two rounds in, long before a hero can fall.
    for step in 0.. {
        let state = actor.engine_state();
        if state.turn == 5 {
            break;
        }
        let (seat, body) = [P1, P2]
            .into_iter()
            .find_map(|seat| choose(&legal_actions(Pinned::default(), &state, seat)).map(|body| (seat, body)))
            .expect("somebody has a move");
        actor.submit(seat, format!("early-{step}"), body).await;
        actor.idle().await;
    }
    let before = actor.engine_state();
    assert!(before.result.is_none() && before.jlards.is_some(), "premise: a game in play");
    actor.checkpoint().await;

    let restarted = app_over("on", Some(app.db.clone())).await;
    let rebuilt = restarted.matches.actor_for(&restarted, &match_id).await.expect("rebuilt");
    assert_eq!(rebuilt.engine_state(), before);

    let row = row_of(&app, &match_id).await;
    let of = |row: &MatchRow| stored_fold_args(row, Vec::new(), Some(QueueMode::Jlards)).jlards;
    assert_eq!(of(&row).map(|setup| setup.edition), Some(JLARDS_EDITION));
    let earlier = MatchRow { jlards_edition: Some(JLARDS_EDITION + 1), ..row.clone() };
    assert_eq!(of(&earlier).map(|setup| setup.edition), Some(JLARDS_EDITION + 1), "never this build's");
    assert!(of(&MatchRow { jlards_edition: None, ..row }).is_none(), "every other match");
}

/// A person nobody else waits for meets a ladder bot, which is rated on the mode's ladder too.
#[tokio::test(start_paused = true)]
async fn r10375000_r10375002_a_person_and_a_bot_play_a_ranked_game_no_statistic_counts() {
    let app = test_app_with(TestAppOptions {
        env: [("JLARDS", "on"), ("LADDER_BOTS", "on")]
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .to_vec(),
        e2e: false,
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    let bot_id = uuid(70);
    let bot: NewBot = from(json!({
        "profileId": bot_id,
        "strength": 2,
        "speed": 1.0,
        "persona": "balanced",
        "activeFromHour": 0,
        "activeHours": 24,
        "decks": [],
        "decksCatalogVersion": app.catalog.version,
        "createdAt": now_ms() - 30 * 86_400_000_i64,
        "seedRating": 1000.0,
    }));
    q!(app, bots_create(&bot));
    let (a, _) = two(&app).await;
    let (_, waiting) = post(&app, &a, "/api/queue", json!({ "mode": "jlards" })).await;
    assert_eq!(waiting["status"], "open", "{waiting}");
    let mut found = None;
    for _ in 0..600 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        // What a waiting client polls, which keeps its ticket live (R897000).
        get(&app, &a, "/api/auth/me").await;
        try_pair(&app).await.expect("a sweep");
        found = fake_lock(&app).await.tables.matches.last().map(|row| row.id.clone());
        if found.is_some() {
            break;
        }
    }
    let match_id = found.expect("a bot filled the queue");
    let row = assert_of_the_mode(&app, &match_id, true).await;
    let (person, seat_of_bot) =
        if row.players.0 == a.id { (P1, &row.players.1) } else { (P2, &row.players.0) };
    assert_eq!(*seat_of_bot, bot_id);

    play_out(&app, &match_id, &[person]).await;
    assert_ranked_on_its_ladder(&app, &a).await;
    let rated = q!(app, ranked_bot(&bot_id, Ladder::Jlards)).expect("the bot's rating on its ladder");
    assert_eq!(rated.games, 1, "the bot stands on it");

    // The fold its quests read, and which files a bug where a log does not reach its result.
    let log = q!(app, matches_actions(&match_id)).into_iter().map(|row| row.action).collect();
    let row = row_of(&app, &match_id).await;
    let args = stored_fold_args(&row, log, Some(QueueMode::Jlards));
    assert!(summarize_with_swing_turns(Pinned::default(), &args).is_some(), "the log reaches its result");

    let data = fake_lock(&app).await;
    assert!(data.tables.game_records.is_empty(), "no card statistic, win rate or cosmetics figure");
    assert!(data.tables.last_boards.is_empty(), "no board another mode's card would deal");
}

#[tokio::test(start_paused = true)]
async fn r10375004_a_seat_may_send_twenty_actions_a_second() {
    let app = app("on").await;
    let (a, b) = two(&app).await;
    let match_id = queued(&app, &a, &b).await;
    let actor = app.matches.get(&match_id).expect("the actor");
    let socket = create_fake_socket();
    app.matches.attach(&app, &match_id, &a.id, socket.socket()).await.expect("attached");
    settle().await;
    socket.clear();
    for n in 0..=JLARDS_ACTIONS_PER_SECOND {
        let action =
            json!({ "type": "setAutoEndTurn", "enabled": n % 2 == 0, "nonce": format!("queued-{n}") });
        socket.receive_json(json!({ "type": "action", "action": action }));
        settle().await;
        actor.idle().await;
    }
    assert_eq!(JLARDS_ACTIONS_PER_SECOND, 20);
    assert_eq!(socket.of_type("ack").len(), JLARDS_ACTIONS_PER_SECOND);
    let refused = socket.of_type("error");
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_eq!(refused[0]["code"], "rate_limited");
}

// ---- Its complexity levels (R10807001) ----

/// The seats' views, the replay and the rematch of a room's game are all at the level its host picked, whatever the
/// guest's join says.
#[tokio::test(start_paused = true)]
async fn r10807001_a_room_plays_its_hosts_level_and_a_rematch_keeps_it() {
    let app = app("on").await;
    let (a, b) = two(&app).await;
    let (status, room) = post(&app, &a, "/api/rooms", json!({ "mode": "jlards", "complexity": 1 })).await;
    assert_eq!(status, 200, "{room}");
    let code = room["code"].as_str().expect("a room").to_string();
    let told = get(&app, &b, &format!("/api/lobbies/{code}")).await;
    assert_eq!((&told["kind"], &told["complexity"]), (&json!("room"), &json!(1)), "said before the join");
    let (status, joined) =
        post(&app, &b, &format!("/api/rooms/{code}/join"), json!({ "mode": "jlards", "complexity": 3 }))
            .await;
    assert_eq!(status, 200, "{joined}");
    let match_id = joined["matchId"].as_str().expect("a match").to_string();
    assert_eq!(assert_of_the_mode(&app, &match_id, false).await.jlards_complexity, Some(1));

    play_out(&app, &match_id, &[P1, P2]).await;
    let page = get(&app, &a, &format!("/api/replays/{match_id}?from=0")).await.to_string();
    assert!(
        page.contains("\"complexity\":1") && !page.contains("radiantPrice"),
        "the replay's shop is level 1's"
    );

    let path = format!("/api/matches/{match_id}/rematch");
    assert_eq!(post(&app, &a, &path, json!({ "stakes": 1 })).await.0, 200);
    let (status, made) = post(&app, &b, &path, json!({ "stakes": 1 })).await;
    let again = made["matchId"].as_str().unwrap_or_else(|| panic!("{status}: {made}"));
    assert_eq!(row_of(&app, again).await.jlards_complexity, Some(1));
}

#[tokio::test(start_paused = true)]
async fn r10807001_a_challenge_is_at_its_challengers_level() {
    let app = app("on").await;
    let (a, b) = two(&app).await;
    befriend(&app, &a, &b).await;
    let asked = json!({ "friendId": b.id, "mode": "jlards", "complexity": 2 });
    let (status, made) = post(&app, &a, "/api/challenges", asked).await;
    assert!((200..300).contains(&status), "{made}");
    let code = q!(app, rooms_open_by_host(&a.id, now_ms())).first().expect("its room").code.clone();
    assert_eq!(get(&app, &b, &format!("/api/lobbies/{code}")).await["complexity"], json!(2));
}

/// The queue, its ladder and its bots play the whole mode.
#[tokio::test(start_paused = true)]
async fn r10807001_the_queue_takes_level_4_alone() {
    let app = app("on").await;
    let (a, _) = two(&app).await;
    for complexity in [1, 2, 3] {
        let (status, body) =
            post(&app, &a, "/api/queue", json!({ "mode": "jlards", "complexity": complexity })).await;
        assert_eq!(status, 400, "{complexity}: {body}");
    }
    let (status, body) = post(&app, &a, "/api/queue", json!({ "mode": "jlards", "complexity": 4 })).await;
    assert_eq!((status, &body["status"]), (200, &json!("open")), "{body}");
}

#[tokio::test(start_paused = true)]
async fn r10807001_a_bad_level_is_refused() {
    let app = app("on").await;
    let (a, b) = two(&app).await;
    befriend(&app, &a, &b).await;
    for bad in [json!(0), json!(5), json!(-1), json!(1.5), json!("1"), json!([1])] {
        for (path, body) in [
            ("/api/rooms", json!({ "mode": "jlards", "complexity": bad })),
            ("/api/challenges", json!({ "friendId": b.id, "mode": "jlards", "complexity": bad })),
        ] {
            assert_eq!(post(&app, &a, path, body.clone()).await.0, 400, "{path} {body}");
        }
    }
    let (status, body) = post(&app, &a, "/api/rooms", json!({ "mode": "random", "complexity": 1 })).await;
    assert_eq!(status, 400, "no other mode has levels: {body}");
}
