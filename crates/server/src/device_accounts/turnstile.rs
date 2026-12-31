//! R10417002: a visitor's Turnstile token, checked with Cloudflare by the server itself. Neither the token nor
//! the secret is ever logged, and the visitor's address is not sent.

use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use crate::app::App;
use crate::config::TURNSTILE_TIMEOUT_MS;

/// Cloudflare's codes for a token that is wrong, old or used. Any other names a fault of ours or its own.
const VISITOR_CODES: [&str; 2] = ["invalid-input-response", "timeout-or-duplicate"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    /// The token is no good, or was made on another site.
    Refused,
    /// Cloudflare did not say, and why, for the log.
    Unanswered(String),
}

/// `siteverify`'s answer.
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
struct Answer {
    success: bool,
    hostname: String,
    #[serde(rename = "error-codes")]
    error_codes: Vec<String>,
}

/// No redirect: the body holds the secret.
pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(TURNSTILE_TIMEOUT_MS))
        .build()
        .expect("a client")
}

/// The log's detail for no answer: a fixed cause read off the failure, never the error's text.
fn cause(error: &reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "connect"
    } else if error.is_decode() || error.is_body() {
        "response-body"
    } else {
        "request"
    }
}

/// Asks once: Cloudflare spends the token on the first ask, so a second would read as a reuse.
pub async fn check(app: &App, secret: &str, token: &str) -> Verdict {
    let asked = app
        .device_accounts
        .http
        .post(&app.device_accounts.verify_url)
        .json(&json!({ "secret": secret, "response": token }))
        .send()
        .await;
    let answer = match asked {
        Ok(response) => response.json::<Answer>().await,
        Err(error) => Err(error),
    };
    match answer {
        Ok(answer) => judge(&answer, &app.env.public_origins),
        Err(error) => Verdict::Unanswered(cause(&error).to_string()),
    }
}

fn judge(answer: &Answer, origins: &[String]) -> Verdict {
    if answer.success {
        let ours = origins
            .iter()
            .filter_map(|origin| reqwest::Url::parse(origin).ok())
            .any(|url| {
                url.host_str()
                    .is_some_and(|host| host.eq_ignore_ascii_case(&answer.hostname))
            });
        if !ours {
            tracing::warn!(event = "device_accounts.other_host", hostname = %answer.hostname);
        }
        return if ours { Verdict::Passed } else { Verdict::Refused };
    }
    let visitors = answer
        .error_codes
        .iter()
        .all(|code| VISITOR_CODES.contains(&code.as_str()));
    if visitors && !answer.error_codes.is_empty() {
        Verdict::Refused
    } else {
        Verdict::Unanswered(format!("refused with {:?}", answer.error_codes))
    }
}
