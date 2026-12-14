//! `POST /api/client-errors` (#3619): a crash in a player's browser, raised as the `client.error`
//! alert. The limits are per address and per account, the body is capped, and nothing but five known
//! fields reaches the log.

use std::time::Duration;

use serde_json::{Value, json};

use jackioh_server::api::http::AuthLevel;
use jackioh_server::app;
use jackioh_server::config::{
    CLIENT_ERROR_BODY_MAX_BYTES, CLIENT_ERROR_MESSAGE_MAX_CHARS, CLIENT_ERROR_REPORTS_PER_ACCOUNT,
    CLIENT_ERROR_REPORTS_PER_ADDRESS, CLIENT_ERROR_TRIGGERS, CLIENT_ERROR_WINDOW_MS,
};

use crate::support::deps::{DEFAULT_TEST_IP, json_request, record_logs, send, test_app};

const PATH: &str = "/api/client-errors";

fn report() -> Value {
    json!({
        "trigger": "error",
        "message": "TypeError: boom",
        "stack": "TypeError: boom\n    at f (https://play.jackioh.test/assets/index-abc.js:1:2)",
        "route": "/play",
        "catalogVersion": "0.6.4",
    })
}

fn ip(n: usize) -> String {
    format!("198.51.100.{n}")
}

#[tokio::test(start_paused = true)]
async fn a_report_raises_the_client_error_alert() {
    let app = test_app().await;
    let logs = record_logs();
    let mut body = report();
    body["hand"] = json!(["secret-card"]);
    let (status, _, answer) = send(&app, json_request("POST", PATH, &body, None, None)).await;
    assert_eq!(status, 200);
    assert_eq!(answer, json!({ "reported": true }));

    let lines = logs.named("client.error");
    assert_eq!(lines.len(), 1, "one alert");
    assert_eq!(lines[0].level, "alert");
    assert_eq!(lines[0].data["data"], report(), "five known fields, the extra one dropped");
    let everything =
        serde_json::to_string(&logs.entries().iter().map(|e| e.data.clone()).collect::<Vec<_>>())
            .expect("json");
    assert!(!everything.contains("secret-card"), "{everything}");
    assert!(!everything.contains(DEFAULT_TEST_IP), "{everything}");
}

#[tokio::test(start_paused = true)]
async fn long_fields_are_cut_and_a_huge_body_is_refused() {
    let app = test_app().await;
    let logs = record_logs();
    let mut body = report();
    body["message"] = json!("m".repeat(5_000));
    let (status, _, _) = send(&app, json_request("POST", PATH, &body, None, None)).await;
    assert_eq!(status, 200);
    let lines = logs.named("client.error");
    let kept = lines[0].data["data"]["message"].as_str().expect("message");
    assert_eq!(kept.chars().count(), CLIENT_ERROR_MESSAGE_MAX_CHARS);

    let mut huge = report();
    huge["stack"] = json!("s".repeat(CLIENT_ERROR_BODY_MAX_BYTES + 1));
    let (status, _, _) = send(&app, json_request("POST", PATH, &huge, None, None)).await;
    assert_eq!(status, 400);
    assert_eq!(logs.named("client.error").len(), 1, "the huge body raised nothing");
}

#[tokio::test(start_paused = true)]
async fn a_report_is_measured_in_bytes_at_the_cap() {
    let app = test_app().await;
    let logs = record_logs();
    let with_stack = |stack: &str| {
        let mut body = report();
        body["stack"] = json!(stack);
        body
    };
    let room = CLIENT_ERROR_BODY_MAX_BYTES - with_stack("").to_string().len();

    let ascii = with_stack(&"s".repeat(room));
    assert_eq!(ascii.to_string().len(), CLIENT_ERROR_BODY_MAX_BYTES);
    let (status, _, _) = send(&app, json_request("POST", PATH, &ascii, None, Some(&ip(1)))).await;
    assert_eq!(status, 200, "ASCII report at exactly the cap");
    let over = with_stack(&"s".repeat(room + 1));
    let (status, _, _) = send(&app, json_request("POST", PATH, &over, None, Some(&ip(2)))).await;
    assert_eq!(status, 400, "ASCII report one byte over");
    assert_eq!(logs.named("client.error").len(), 1);

    // `é` is two bytes: `room` is even or odd, so one `s` takes the odd byte.
    let pad = format!("{}{}", "é".repeat(room / 2), "s".repeat(room % 2));
    let multibyte = with_stack(&pad);
    assert_eq!(multibyte.to_string().len(), CLIENT_ERROR_BODY_MAX_BYTES);
    assert!(multibyte.to_string().chars().count() < CLIENT_ERROR_BODY_MAX_BYTES);
    let (status, _, _) = send(&app, json_request("POST", PATH, &multibyte, None, Some(&ip(3)))).await;
    assert_eq!(status, 200, "multibyte report at exactly the cap");
    let over = with_stack(&format!("{pad}é"));
    assert_eq!(over.to_string().len(), CLIENT_ERROR_BODY_MAX_BYTES + 2);
    let (status, _, _) = send(&app, json_request("POST", PATH, &over, None, Some(&ip(4)))).await;
    assert_eq!(status, 400, "multibyte report two bytes over");
    assert_eq!(logs.named("client.error").len(), 2, "only the two at the cap raised the alert");
}

#[tokio::test(start_paused = true)]
async fn a_bad_trigger_or_a_missing_message_or_stack_is_400() {
    let app = test_app().await;
    let logs = record_logs();
    for (field, value) in [
        ("trigger", json!("nonsense")),
        ("trigger", Value::Null),
        ("message", Value::Null),
        ("stack", Value::Null),
    ] {
        let mut body = report();
        body[field] = value;
        let (status, _, _) = send(&app, json_request("POST", PATH, &body, None, None)).await;
        assert_eq!(status, 400, "{field}");
    }
    assert!(logs.named("client.error").is_empty());
}

#[tokio::test(start_paused = true)]
async fn junk_reports_do_not_spend_the_address_allowance() {
    let app = test_app().await;
    let logs = record_logs();
    let address = "203.0.113.60";
    let mut junks: Vec<Value> = Vec::new();
    for _ in 0..CLIENT_ERROR_REPORTS_PER_ADDRESS + 5 {
        let mut unknown = report();
        unknown["trigger"] = json!("nonsense");
        junks.push(unknown);
    }
    let mut null_trigger = report();
    null_trigger["trigger"] = Value::Null;
    junks.push(null_trigger);
    let mut missing_message = report();
    missing_message.as_object_mut().expect("object").remove("message");
    junks.push(missing_message);
    let mut missing_stack = report();
    missing_stack.as_object_mut().expect("object").remove("stack");
    junks.push(missing_stack);
    let mut bad_route = report();
    bad_route["route"] = json!(42);
    junks.push(bad_route);
    for (n, junk) in junks.iter().enumerate() {
        let (status, _, _) = send(&app, json_request("POST", PATH, junk, None, Some(address))).await;
        assert_eq!(status, 400, "junk {n}");
    }
    assert!(logs.named("client.error").is_empty(), "junk raises nothing");

    let (status, _, _) = send(&app, json_request("POST", PATH, &report(), None, Some(address))).await;
    assert_eq!(status, 200, "a well-formed report after the junk");
    for n in 1..CLIENT_ERROR_REPORTS_PER_ADDRESS {
        let (status, _, _) = send(&app, json_request("POST", PATH, &report(), None, Some(address))).await;
        assert_eq!(status, 200, "well-formed report {n}");
    }
    let (status, _, answer) = send(&app, json_request("POST", PATH, &report(), None, Some(address))).await;
    assert_eq!(status, 429, "the allowance still runs out");
    assert!(answer["error"]["details"]["retryAfterMs"].as_i64().expect("wait") > 0);
}

#[tokio::test(start_paused = true)]
async fn junk_reports_do_not_spend_the_account_allowance() {
    let app = test_app().await;
    let token = Some("e2e-token-p1");
    for n in 0..CLIENT_ERROR_REPORTS_PER_ACCOUNT + 5 {
        let mut junk = report();
        junk["trigger"] = json!("nonsense");
        let (status, _, _) = send(&app, json_request("POST", PATH, &junk, token, Some(&ip(n)))).await;
        assert_eq!(status, 400, "junk {n}");
    }

    for n in 0..CLIENT_ERROR_REPORTS_PER_ACCOUNT {
        let (status, _, _) =
            send(&app, json_request("POST", PATH, &report(), token, Some(&ip(100 + n)))).await;
        assert_eq!(status, 200, "well-formed report {n}");
    }
    let (status, _, _) = send(&app, json_request("POST", PATH, &report(), token, Some(&ip(200)))).await;
    assert_eq!(status, 429, "the account allowance still runs out");
}

#[tokio::test(start_paused = true)]
async fn an_oversized_body_is_refused_before_any_allowance() {
    let app = test_app().await;
    let address = "203.0.113.61";
    for n in 0..CLIENT_ERROR_REPORTS_PER_ADDRESS {
        let (status, _, _) = send(&app, json_request("POST", PATH, &report(), None, Some(address))).await;
        assert_eq!(status, 200, "report {n}");
    }
    let mut huge = report();
    huge["stack"] = json!("s".repeat(CLIENT_ERROR_BODY_MAX_BYTES + 1));
    let (status, _, _) = send(&app, json_request("POST", PATH, &huge, None, Some(address))).await;
    assert_eq!(status, 400, "an oversized body is 400 even at the address limit");
}

#[tokio::test(start_paused = true)]
async fn a_junk_report_at_an_exhausted_address_is_400_not_429() {
    let app = test_app().await;
    let address = "203.0.113.62";
    for n in 0..CLIENT_ERROR_REPORTS_PER_ADDRESS {
        let (status, _, _) = send(&app, json_request("POST", PATH, &report(), None, Some(address))).await;
        assert_eq!(status, 200, "report {n}");
    }
    let mut junk = report();
    junk["trigger"] = json!("nonsense");
    let (status, _, _) = send(&app, json_request("POST", PATH, &junk, None, Some(address))).await;
    assert_eq!(status, 400, "shape is checked before the allowance");
}

#[tokio::test(start_paused = true)]
async fn one_address_is_limited_per_window() {
    let app = test_app().await;
    for n in 0..CLIENT_ERROR_REPORTS_PER_ADDRESS {
        let (status, _, _) =
            send(&app, json_request("POST", PATH, &report(), None, Some("203.0.113.50"))).await;
        assert_eq!(status, 200, "report {n}");
    }
    let (status, _, answer) =
        send(&app, json_request("POST", PATH, &report(), None, Some("203.0.113.50"))).await;
    assert_eq!(status, 429);
    assert!(answer["error"]["details"]["retryAfterMs"].as_i64().expect("wait") > 0);

    let (status, _, _) = send(&app, json_request("POST", PATH, &report(), None, Some("203.0.113.51"))).await;
    assert_eq!(status, 200, "another address");

    tokio::time::advance(Duration::from_millis(CLIENT_ERROR_WINDOW_MS as u64)).await;
    let (status, _, _) = send(&app, json_request("POST", PATH, &report(), None, Some("203.0.113.50"))).await;
    assert_eq!(status, 200, "a window later");
}

#[tokio::test(start_paused = true)]
async fn one_account_is_limited_across_addresses() {
    let app = test_app().await;
    for n in 0..CLIENT_ERROR_REPORTS_PER_ACCOUNT {
        let (status, _, _) =
            send(&app, json_request("POST", PATH, &report(), Some("e2e-token-p1"), Some(&ip(n)))).await;
        assert_eq!(status, 200, "report {n}");
    }
    let (status, _, _) =
        send(&app, json_request("POST", PATH, &report(), Some("e2e-token-p1"), Some(&ip(200)))).await;
    assert_eq!(status, 429);
    let (status, _, _) = send(&app, json_request("POST", PATH, &report(), None, Some(&ip(201)))).await;
    assert_eq!(status, 200, "a signed-out visitor is not that account");
}

#[tokio::test(start_paused = true)]
async fn an_unverifiable_token_reports_as_anonymous() {
    let app = test_app().await;
    let (status, _, _) = send(&app, json_request("POST", PATH, &report(), Some("nonsense"), None)).await;
    assert_eq!(status, 200);
}

#[test]
fn the_route_is_a_post_open_to_anyone() {
    assert!(app::ROUTES.iter().any(|(method, path, auth, _)| *method == "POST"
        && *path == PATH
        && matches!(auth, AuthLevel::None)));
}

// The web's `ClientErrorTrigger` union must stay the server's `CLIENT_ERROR_TRIGGERS`: a trigger
// the web sends but the server does not know is refused with 400 and dropped silently by the
// fire-and-forget send path, so a drift would lose crash reports without anyone noticing. Only
// the alias statement is read, never the whole file: the words `error` and `boundary` also appear
// as call-site literals in the install listeners.
#[test]
fn the_web_trigger_union_matches_client_error_triggers() {
    let source = include_str!("../../../../apps/web/src/net/clientErrors.ts");
    let marker = "export type ClientErrorTrigger =";
    let from = source.find(marker).expect("the web names its client-error trigger union");
    let rest = &source[from + marker.len()..];
    let statement = &rest[..rest.find(';').expect("the union ends with a semicolon")];
    let mut web: Vec<&str> = statement.split('"').skip(1).step_by(2).collect();
    let mut server: Vec<&str> = CLIENT_ERROR_TRIGGERS.to_vec();
    web.sort_unstable();
    server.sort_unstable();
    assert_eq!(web, server, "the web's ClientErrorTrigger union drifted from CLIENT_ERROR_TRIGGERS");
}
