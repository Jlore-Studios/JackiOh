//! The `BATTLEGROUNDS` switch (R9249050) and what tells the client (R9249051).

use std::sync::Arc;

use jackioh_server::actor::ws_server::{WS_SUBPROTOCOL, bearer_protocol};
use jackioh_server::app::App;
use jackioh_server::battlegrounds::registry::registry;
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};
use serde_json::{Value, json};

use crate::actor::duos::serve;
use crate::support::deps::{TestAppOptions, call, env_with, test_app_with};
use crate::support::store::{account, q, uuid};

const CONSTANTS: &str = "/api/battlegrounds/constants";
const ME: &str = "/api/auth/me";
const DEV_GAMES: &str = "/api/battlegrounds/dev/games";
const SOCKET: &str = "/ws/battlegrounds";

/// An app with `BATTLEGROUNDS` as given, in end-to-end mode or not.
async fn app_with(switch: Option<&str>, e2e: bool) -> Arc<App> {
    let env = switch.map(|value| ("BATTLEGROUNDS".to_string(), value.to_string())).into_iter().collect();
    test_app_with(TestAppOptions { env, e2e, skip_fixtures: true, ..TestAppOptions::default() }).await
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

/// Every Battlegrounds route, and the socket, whose upgrade is a real one.
#[tokio::test(start_paused = true)]
async fn r9249050_the_socket_and_every_route_are_404_while_closed() {
    let app = app_with(None, false).await;
    let who = account(&app, 1, "Player").await;
    let routes: Vec<(&str, &str)> = jackioh_server::app::ROUTES
        .iter()
        .filter(|route| route.1.starts_with("/api/battlegrounds"))
        .map(|route| (route.0, route.1))
        .collect();
    assert!(routes.len() > 1, "{routes:?}");
    for (method, path) in routes {
        let (status, _, body) = call(&app, method, path, Some(&who.token), Value::Null).await;
        assert_eq!((status, &body["error"]["code"]), (404, &json!("not_found")), "{method} {path}");
    }
    let offer = [WS_SUBPROTOCOL, &bearer_protocol(&who.token)];
    assert_eq!(serve(&app).upgrade_status(SOCKET, &offer).await, 404);
    let open = app_with(Some("on"), false).await;
    assert_eq!(serve(&open).upgrade_status(SOCKET, &offer).await, 101);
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
