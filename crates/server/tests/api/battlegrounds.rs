//! The `BATTLEGROUNDS` switch (R9249050) and what tells the client (R9249051).

use std::sync::Arc;

use jackioh_run::battlegrounds::{
    BgAction, BgContent, BgGenerated, BgPhase, BgPuzzle, BgPuzzleGoal, BgPuzzlePosition, BgPuzzleProof,
    BgPuzzleRefused, bg_puzzle_seeds, bg_puzzle_version,
};
use jackioh_run::config::{BG_HERO_SECONDS, BG_SEATS_MAX};
use jackioh_run::puzzle::Tier;
use jackioh_server::actor::ws_server::{WS_SUBPROTOCOL, bearer_protocol};
use jackioh_server::app::{App, ROUTES, SOCKET_PATHS};
use jackioh_server::battlegrounds::e2e::E2E_BATTLEGROUNDS_PATH;
use jackioh_server::battlegrounds::puzzles::{BgPuzzles, stock};
use jackioh_server::battlegrounds::registry::registry;
use jackioh_server::battlegrounds::{Player, start_game};
use jackioh_server::config::{BG_TAKEOVER_STRENGTH, MS_PER_HOUR, MS_PER_SECOND, PUZZLE_GUEST_PER_HOUR};
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};
use serde_json::{Value, json};

use crate::actor::duos::serve;
use crate::support::deps::{TestAppOptions, call, env_with, test_app_with};
use crate::support::store::{account, q, sleep_settled, uuid};

const CONSTANTS: &str = "/api/battlegrounds/constants";
const ME: &str = "/api/auth/me";
const DEV_GAMES: &str = "/api/battlegrounds/dev/games";
const PUZZLES: &str = "/api/battlegrounds/puzzles";
const SOCKET: &str = "/ws/battlegrounds";

/// An app with `BATTLEGROUNDS` as given, in end-to-end mode or not.
async fn app_with(switch: Option<&str>, e2e: bool) -> Arc<App> {
    let env = switch.map(|value| ("BATTLEGROUNDS".to_string(), value.to_string())).into_iter().collect();
    test_app_with(TestAppOptions { env, e2e, skip_fixtures: true, ..TestAppOptions::default() }).await
}

async fn person(app: &Arc<App>, n: u32) -> Player {
    let who = account(app, n, "Player").await;
    Player::Person { profile_id: who.id, name: who.name }
}

fn robot() -> Player {
    Player::Bot { profile_id: None, name: "Rival".to_string(), strength: BG_TAKEOVER_STRENGTH }
}

#[test]
fn r9249050_battlegrounds_takes_on_or_off_and_is_off_unset() {
    let on = |extra: &[(&str, &str)]| load_env(&env_with(extra)).expect("a valid environment").battlegrounds;
    assert!(!on(&[]), "off unless it is set");
    assert!(!on(&[("BATTLEGROUNDS", " ")]));
    assert!(!on(&[("BATTLEGROUNDS", "off")]));
    assert!(on(&[("BATTLEGROUNDS", "on")]));
    let refused = load_env(&env_with(&[("BATTLEGROUNDS", "yes")])).expect_err("only on or off").to_string();
    assert!(
        refused.contains("BATTLEGROUNDS") && refused.contains("'on'") && refused.contains("'off'"),
        "{refused}"
    );
    assert!(SERVER_ONLY_ENV_VARS.contains(&"BATTLEGROUNDS"));
}

#[tokio::test(start_paused = true)]
async fn r9249050_a_closed_mode_answers_as_a_route_that_does_not_exist() {
    for switch in [None, Some("off")] {
        let app = app_with(switch, false).await;
        let (status, _, body) = call(&app, "GET", CONSTANTS, None, Value::Null).await;
        let (unknown, _, nothing) = call(&app, "GET", "/api/battlegrounds/nothing", None, Value::Null).await;
        assert_eq!((status, &body), (404, &nothing), "{switch:?}");
        assert_eq!(status, unknown);
    }
}

#[tokio::test(start_paused = true)]
async fn r9249050_an_open_mode_and_end_to_end_mode_answer() {
    for (switch, e2e) in [(Some("on"), false), (None, true), (Some("off"), true)] {
        let app = app_with(switch, e2e).await;
        let (status, _, body) = call(&app, "GET", CONSTANTS, None, Value::Null).await;
        assert_eq!((status, body), (200, json!({ "open": true })), "{switch:?}, e2e {e2e}");
    }
}

#[tokio::test(start_paused = true)]
async fn r9249051_me_says_whether_battlegrounds_is_open() {
    for (switch, open) in [("on", true), ("off", false)] {
        let app = app_with(Some(switch), false).await;
        let who = account(&app, 1, "Player").await;
        let (status, _, me) = call(&app, "GET", ME, Some(&who.token), Value::Null).await;
        assert_eq!((status, &me["battlegroundsOpen"]), (200, &json!(open)), "{me}");
    }
}

/// Every path of the server that names the mode, and its sockets, whose upgrade is a real one. The answer is the
/// one an unknown path gets, word for word: a 404 of the route's own would say the mode is there.
#[tokio::test(start_paused = true)]
async fn r9249050_the_socket_and_every_route_are_404_while_closed() {
    let env = [("BATTLEGROUNDS", "off".to_string()), ("DEV_PROFILE_IDS", uuid(1))]
        .map(|(name, value)| (name.to_string(), value));
    let app = test_app_with(TestAppOptions {
        env: env.to_vec(),
        e2e: false,
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    let who = account(&app, 1, "Player").await;
    let unknown = call(&app, "GET", "/api/battlegrounds/nothing", Some(&who.token), Value::Null).await;
    assert_eq!(unknown.0, 404);
    let routes: Vec<(&str, &str)> = ROUTES
        .iter()
        .filter(|route| route.1.contains("battlegrounds"))
        .map(|route| (route.0, route.1))
        .collect();
    assert!(routes.len() > 1, "{routes:?}");
    for (method, path) in routes {
        let (status, _, body) = call(&app, method, path, Some(&who.token), Value::Null).await;
        assert_eq!((status, &body), (404, &unknown.2), "{method} {path}");
    }

    let sockets: Vec<&str> = SOCKET_PATHS.into_iter().filter(|path| path.contains("battlegrounds")).collect();
    assert_eq!(sockets, [SOCKET]);
    let offer = [WS_SUBPROTOCOL, &bearer_protocol(&who.token)];
    assert_eq!(serve(&app).upgrade_status(SOCKET, &offer).await, 404);
    let open = app_with(Some("on"), false).await;
    assert_eq!(serve(&open).upgrade_status(SOCKET, &offer).await, 101);
}

/// The test above finds a route by its path, so a route the mode answers has the mode in its path.
#[test]
fn r9249050_every_route_of_the_mode_names_it() {
    let source = include_str!("../../src/app.rs");
    let handled = source.matches("h!(crate::battlegrounds::").count();
    let named = ROUTES.iter().filter(|route| route.1.contains("battlegrounds")).count();
    assert_eq!(
        handled, named,
        "a route with a handler in crate::battlegrounds, and one whose path says battlegrounds"
    );
}

#[tokio::test(start_paused = true)]
async fn r9265000_only_an_end_to_end_server_takes_other_clocks() {
    let app = app_with(Some("on"), false).await;
    let (_, _, nothing) = call(&app, "POST", "/api/battlegrounds/nothing", None, json!({})).await;
    let (status, _, body) =
        call(&app, "POST", E2E_BATTLEGROUNDS_PATH, None, json!({ "phaseMs": 1, "fillMs": 0 })).await;
    assert_eq!((status, &body), (404, &nothing), "an open mode is no end-to-end server");

    // Its clocks are the mode's own still.
    let id = start_game(&app, vec![person(&app, 1).await, robot()], |taken| panic!("{taken:?}"))
        .await
        .expect("a game");
    let game = registry(&app).get(&id).expect("its actor");
    sleep_settled(i64::from(BG_HERO_SECONDS) * MS_PER_SECOND - 1).await;
    game.idle().await;
    assert_eq!(game.state().phase, BgPhase::Hero);
}

#[tokio::test(start_paused = true)]
async fn r9265000_a_phase_lasts_as_long_as_the_end_to_end_server_was_told() {
    let app = app_with(None, true).await;
    let tell = async |body: Value| call(&app, "POST", E2E_BATTLEGROUNDS_PATH, None, body).await;
    for bad in [json!({ "phaseMs": -1 }), json!({ "phaseMs": "2" }), json!({ "fillMs": MS_PER_HOUR + 1 })] {
        assert_eq!(tell(bad.clone()).await.0, 400, "{bad}");
    }
    let long = 2 * i64::from(BG_HERO_SECONDS) * MS_PER_SECOND;
    let (status, _, body) = tell(json!({ "phaseMs": long })).await;
    assert_eq!((status, body), (200, json!({ "phaseMs": long, "fillMs": null })));

    let id = start_game(&app, vec![person(&app, 1).await, robot()], |taken| panic!("{taken:?}"))
        .await
        .expect("a game");
    let game = registry(&app).get(&id).expect("its actor");
    let phase = async || {
        game.idle().await;
        let state = game.state();
        (state.round, state.phase)
    };
    sleep_settled(long - 1).await;
    assert_eq!(phase().await, (0, BgPhase::Hero), "longer than the mode's own");
    // Told so while the hero pick runs, the next phase has it.
    assert_eq!(tell(json!({ "phaseMs": 1_000 })).await.0, 200);
    sleep_settled(1).await;
    assert_eq!(phase().await, (1, BgPhase::Shop));
    sleep_settled(1_000).await;
    assert_eq!(phase().await, (1, BgPhase::Combat));
    assert_eq!(tell(json!({})).await.2, json!({ "phaseMs": null, "fillMs": null }));
}

#[tokio::test(start_paused = true)]
async fn r9265000_an_end_to_end_server_fills_a_ranked_lobby_when_told() {
    let app = app_with(None, true).await;
    let who = account(&app, 1, "Player").await;
    let join = async || call(&app, "POST", "/api/battlegrounds/queue", Some(&who.token), json!({})).await.2;
    assert_eq!(join().await["matched"], false, "no bots of its own");
    call(&app, "DELETE", "/api/battlegrounds/queue", Some(&who.token), Value::Null).await;

    assert_eq!(call(&app, "POST", E2E_BATTLEGROUNDS_PATH, None, json!({ "fillMs": 0 })).await.0, 200);
    let joined = join().await;
    assert_eq!(joined["matched"], true, "{joined}");
    let row = q!(app, battlegrounds_get(joined["gameId"].as_str().expect("a game"))).expect("its row");
    assert!(row.ranked);
    assert_eq!(row.seats.iter().filter(|seat| seat.bot_profile_id.is_some()).count(), BG_SEATS_MAX - 1);
}

#[tokio::test(start_paused = true)]
async fn the_dev_route_seats_one_person_and_seven_bots() {
    let app = test_app_with(TestAppOptions {
        env: vec![("BATTLEGROUNDS".to_string(), "on".to_string()), ("DEV_PROFILE_IDS".to_string(), uuid(1))],
        e2e: false,
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    let (dev, other) = (account(&app, 1, "Dev").await, account(&app, 2, "Player").await);
    let (status, _, body) = call(&app, "POST", DEV_GAMES, Some(&other.token), json!({})).await;
    assert_eq!((status, &body["error"]["code"]), (403, &json!("forbidden")), "{body}");

    let (status, _, body) = call(&app, "POST", DEV_GAMES, Some(&dev.token), json!({})).await;
    assert_eq!(status, 201, "{body}");
    let id = body["gameId"].as_str().expect("a game id").to_string();
    let row = q!(app, battlegrounds_get(&id)).expect("the game's row");
    assert_eq!(row.seats.iter().filter(|seat| seat.bot).count(), 7);
    assert_eq!(row.seats[0].profile_id.as_deref(), Some(dev.id.as_str()));
    let state = registry(&app).get(&id).expect("its actor").state();
    let mut names: Vec<&str> = state.seats.iter().map(|seat| seat.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 8, "no two alike: {names:?}");

    let (status, _, again) = call(&app, "POST", DEV_GAMES, Some(&dev.token), json!({})).await;
    assert_eq!((status, &again["error"]["code"]), (409, &json!("already_in_match")), "{again}");
    assert_eq!(again["error"]["details"], json!({ "battlegroundsGameId": id }));
}

#[tokio::test(start_paused = true)]
async fn r9256005_me_names_the_live_game() {
    let app = app_with(None, true).await;
    let who = account(&app, 1, "Player").await;
    let me = async || call(&app, "GET", ME, Some(&who.token), Value::Null).await.2;
    assert_eq!(me().await["currentBattlegroundsGameId"], Value::Null);
    let (status, _, body) = call(&app, "POST", DEV_GAMES, Some(&who.token), json!({})).await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(me().await["currentBattlegroundsGameId"], body["gameId"]);
}

/// A puzzle named by its seed, with an answer beside it; Hard's seeds make none.
fn bg_puzzle_stub(seed: &str, tier: Tier, content: &BgContent) -> Result<BgGenerated, BgPuzzleRefused> {
    if tier == Tier::Hard {
        return Err(BgPuzzleRefused { reason: "no puzzle".to_string(), lobbies: 1, steps: 0, fights: 0 });
    }
    Ok(BgGenerated {
        seed: seed.to_string(),
        tier,
        rating: 1000,
        puzzle: BgPuzzle {
            version: bg_puzzle_version(content),
            position: BgPuzzlePosition::default(),
            goal: BgPuzzleGoal::Win,
            seeds: bg_puzzle_seeds(seed),
        },
        solution: vec![BgAction::Buy { uid: 1 }],
        told: vec!["Buy it.".to_string()],
        lessons: Vec::new(),
        why: "It is one.".to_string(),
        proof: BgPuzzleProof { moves: 1, warbands: 1, states: 1 },
    })
}

/// An open app whose Battlegrounds puzzles `bg_puzzle_stub` makes, none of them yet.
async fn puzzle_app() -> Arc<App> {
    let mut app =
        Arc::try_unwrap(app_with(Some("on"), false).await).unwrap_or_else(|_| panic!("the only one"));
    app.battlegrounds_puzzles = BgPuzzles::new(bg_puzzle_stub);
    Arc::new(app)
}

async fn puzzle_of(app: &Arc<App>, tier: &str, token: Option<&str>) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", &format!("{PUZZLES}?tier={tier}"), token, Value::Null).await;
    (status, body)
}

/// A request makes none: a tier is a 503 until the loop has stocked it, and then its puzzle every time.
#[tokio::test(start_paused = true)]
async fn r10668000_a_tier_serves_its_one_puzzle_once_stocked_and_never_an_answer() {
    let app = puzzle_app().await;
    let (status, body) = puzzle_of(&app, "easy", None).await;
    assert_eq!((status, &body["error"]["code"]), (503, &json!("unavailable")), "{body}");

    stock(&app).await;
    let content = jackioh_server::battlegrounds::content();
    let who = account(&app, 1, "Player").await;
    for tier in ["easy", "medium"] {
        let (status, first) = puzzle_of(&app, tier, None).await;
        assert_eq!(status, 200, "{first}");
        assert_eq!(puzzle_of(&app, tier, Some(&who.token)).await, (200, first.clone()));
        let keys: Option<Vec<&str>> = first.as_object().map(|body| body.keys().map(String::as_str).collect());
        assert_eq!(keys, Some(vec!["puzzle"]), "{first}");
        let puzzle: BgPuzzle =
            serde_json::from_value(first["puzzle"].clone()).expect("a puzzle and nothing more");
        assert_eq!(puzzle.version, bg_puzzle_version(content));
        let seed = format!("bg-{tier}-{}-1", puzzle.version.content);
        assert_eq!(puzzle.seeds, bg_puzzle_seeds(&seed), "the build's first seed");
    }
    // Its seeds are spent.
    let (status, body) = puzzle_of(&app, "hard", None).await;
    assert_eq!(status, 503, "{body}");
}

#[tokio::test(start_paused = true)]
async fn r10668000_a_guest_has_an_hours_allowance_and_an_account_none() {
    let app = puzzle_app().await;
    stock(&app).await;
    for _ in 0..PUZZLE_GUEST_PER_HOUR {
        assert_eq!(puzzle_of(&app, "easy", None).await.0, 200);
    }
    assert_eq!(puzzle_of(&app, "easy", None).await.0, 429);
    let who = account(&app, 1, "Player").await;
    assert_eq!(puzzle_of(&app, "easy", Some(&who.token)).await.0, 200);
}

/// §18.15: another tier is a 400, and a closed mode a 404.
#[tokio::test(start_paused = true)]
async fn bg_puzzles_refuse_bad_tiers_and_are_404_while_closed() {
    let app = puzzle_app().await;
    for query in ["", "?tier=bogus", "?tier=", "?tier=hallOfFame"] {
        let (status, _, body) = call(&app, "GET", &format!("{PUZZLES}{query}"), None, Value::Null).await;
        assert_eq!(status, 400, "{query}: {body}");
    }

    let closed = app_with(Some("off"), false).await;
    let shut = account(&closed, 1, "Player").await;
    let unknown = call(&closed, "GET", "/api/battlegrounds/nothing", Some(&shut.token), Value::Null).await;
    assert_eq!(puzzle_of(&closed, "easy", Some(&shut.token)).await, (404, unknown.2));
}
