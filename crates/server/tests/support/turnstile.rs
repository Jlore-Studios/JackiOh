//! A stand-in for Cloudflare's `siteverify`, for the tests of what asks it: device accounts and activation.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::response::IntoResponse;
use serde_json::{Value, json};
use tokio::sync::Notify;

use jackioh_server::app::App;
use jackioh_server::device_accounts::{DeviceAccounts, turnstile::Checker};

pub const SITE_KEY: &str = "0x-a-site-key";
pub const SECRET: &str = "0x-a-secret";
/// The one host of ours (`PUBLIC_ORIGINS`).
pub const OUR_HOST: &str = "play.jackioh.test";

/// `app` with the end-to-end check, so a paused clock never waits on a socket.
pub fn with_fixture_check(app: Arc<App>) -> Arc<App> {
    let app = Arc::try_unwrap(app).unwrap_or_else(|_| panic!("the test app has no second handle yet"));
    Arc::new(App { device_accounts: DeviceAccounts::new(Checker::fixture(None)), ..app })
}

/// What the stand-in for `siteverify` was asked, and whether it is up.
#[derive(Default)]
pub struct Cloudflare {
    pub asked: Mutex<Vec<Value>>,
    spent: Mutex<BTreeSet<String>>,
    pub down: AtomicBool,
    /// A `held-…` token's check started, and may answer.
    pub reached: Notify,
    pub go: Notify,
}

impl Cloudflare {
    pub fn asked(&self) -> usize {
        self.asked.lock().expect("the requests").len()
    }
}

/// Answers by the token's name: `good-…` once, `twice-…` every time (Cloudflare's own check for reuse can lag), `elsewhere-…` for another site, `hang` never, `held-…` passes once
/// `go` lets it, any other refused.
async fn siteverify(State(cloudflare): State<Arc<Cloudflare>>, body: String) -> axum::response::Response {
    let asked: Value = serde_json::from_str(&body).expect("a JSON body");
    let token = asked["response"].as_str().expect("a token").to_string();
    let secret = asked["secret"].clone();
    cloudflare.asked.lock().expect("the requests").push(asked);
    if token == "hang" {
        std::future::pending::<()>().await;
    }
    if token.starts_with("held-") {
        cloudflare.reached.notify_one();
        cloudflare.go.notified().await;
    }
    if cloudflare.down.load(Ordering::SeqCst) {
        return (axum::http::StatusCode::BAD_GATEWAY, "<html>bad gateway</html>").into_response();
    }
    let refused = |code: &str| json!({ "success": false, "error-codes": [code] });
    let passed = |hostname: &str| json!({ "success": true, "hostname": hostname, "error-codes": [] });
    let answer = if secret != json!(SECRET) {
        refused("invalid-input-secret")
    } else if token.starts_with("twice-") {
        passed(OUR_HOST)
    } else if !cloudflare.spent.lock().expect("the tokens").insert(token.clone()) {
        refused("timeout-or-duplicate")
    } else if token.starts_with("good-") || token.starts_with("held-") {
        passed(OUR_HOST)
    } else if token.starts_with("elsewhere-") {
        passed("elsewhere.example")
    } else {
        refused("invalid-input-response")
    };
    axum::Json(answer).into_response()
}

pub async fn cloudflare() -> (Arc<Cloudflare>, String) {
    let state = Arc::new(Cloudflare::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
    let url = format!("http://{}/siteverify", listener.local_addr().expect("its address"));
    let router = axum::Router::new().fallback(siteverify).with_state(Arc::clone(&state));
    tokio::spawn(async move { axum::serve(listener, router).await });
    (state, url)
}
