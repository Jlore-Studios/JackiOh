//! The Battlegrounds switch (`src/battlegrounds/`): `BATTLEGROUNDS`, its gate (R9249050) and what tells the
//! client (R9249051).

use std::sync::Arc;

use jackioh_server::app::App;
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};
use serde_json::{Value, json};

use crate::support::deps::{TestAppOptions, call, env_with, test_app_with};
use crate::support::store::account;

const CONSTANTS: &str = "/api/battlegrounds/constants";
const ME: &str = "/api/auth/me";

/// An app with `BATTLEGROUNDS` as given, in end-to-end mode or, as a deployed server is, out of it.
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
