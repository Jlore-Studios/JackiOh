//! R6055000: the routes nothing in the tree called are gone, and what replaced each still answers.

use serde_json::Value;

use crate::support::common::{api, app_with_accounts};
use crate::support::deps::call;

#[tokio::test]
async fn r6055000_r1935000_the_daily_runs_route_is_gone() {
    let (app, [ada]) = app_with_accounts(["Ada"]).await;
    let (status, _, body) = call(&app, "GET", "/api/stats/ci", None, Value::Null).await;
    assert_eq!(status, 404, "{body}");
    let (status, body) = api(&app, "GET", "/api/stats/ci", &ada.token, Value::Null).await;
    assert_eq!(status, 404, "{body}");
}

#[tokio::test]
async fn r6055000_r3210000_the_challenges_and_the_unread_counts_are_read_from_the_social_read_alone() {
    let (app, [ada]) = app_with_accounts(["Ada"]).await;
    for path in ["/api/challenges", "/api/chat/unread"] {
        let (status, body) = api(&app, "GET", path, &ada.token, Value::Null).await;
        assert_eq!(status, 404, "{path}: {body}");
    }
    let (status, social) = api(&app, "GET", "/api/social", &ada.token, Value::Null).await;
    assert_eq!(status, 200, "{social}");
    for key in ["incoming", "outgoing", "unread"] {
        assert!(social.get(key).is_some(), "{key}: {social}");
    }
}
