//! R10417002, R10423001: a visitor's Turnstile token, checked with Cloudflare by the server itself, for a device
//! account and for a new account's activation (`api::activation`). It fails closed. Neither the token nor the
//! secret is ever logged, and the visitor's address is not sent.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::e2e::{E2E_TURNSTILE_SITE_KEY, E2E_TURNSTILE_TOKEN};
use crate::api::http::{ApiError, ApiErrorCode, RateLimiter, bad_request, create_rate_limiter, now_ms, str};
use crate::app::App;
use crate::bot_api::token_hash;
use crate::config::{TURNSTILE_TIMEOUT_MS, TURNSTILE_TOKEN_LIFE_MS, TURNSTILE_TOKEN_MAX_BYTES};
use crate::env::{TURNSTILE_SECRET_KEY, TURNSTILE_SITE_KEY};

/// Cloudflare's codes for a token that is wrong, old or used. Any other names a fault of ours or its own.
const VISITOR_CODES: [&str; 2] = ["invalid-input-response", "timeout-or-duplicate"];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict {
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

/// Who is asked about a token.
pub enum Checker {
    Cloudflare(Box<Cloudflare>),
    /// The end-to-end server's, which `app::build` gives no other. An activation passes `E2E_TURNSTILE_TOKEN` alone
    /// and reaches nobody. A device account is Cloudflare's to pass when the server has keys (spec 71).
    Fixture(Option<Box<Cloudflare>>),
}

pub struct Cloudflare {
    http: reqwest::Client,
    /// `config::TURNSTILE_VERIFY_URL`; a test's own.
    verify_url: String,
    /// The tokens asked about while each could still pass, by hash: Cloudflare may pass one twice when both
    /// asks come at once. `None` for the end-to-end server, since Cloudflare's test keys give everybody one token.
    asked: Option<RateLimiter>,
}

impl Cloudflare {
    /// No redirect: the body holds the secret.
    fn new(verify_url: impl Into<String>, asked: Option<RateLimiter>) -> Box<Cloudflare> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_millis(TURNSTILE_TIMEOUT_MS))
            .build()
            .expect("a client");
        Box::new(Cloudflare {
            http,
            verify_url: verify_url.into(),
            asked,
        })
    }
}

impl Checker {
    pub fn cloudflare(verify_url: impl Into<String>) -> Checker {
        let asked = create_rate_limiter(1, TURNSTILE_TOKEN_LIFE_MS);
        Checker::Cloudflare(Cloudflare::new(verify_url, Some(asked)))
    }

    /// `E2E=1`'s, with where to ask about a device account when the server has keys.
    pub fn fixture(verify_url: Option<&str>) -> Checker {
        Checker::Fixture(verify_url.map(|url| Cloudflare::new(url, None)))
    }

    /// Asks once: Cloudflare spends the token on the first ask, so a second would read as a reuse.
    async fn check(&self, keys: Keys<'_>, token: &str, origins: &[String]) -> Verdict {
        let (cloudflare, secret) = match (self, keys.secret) {
            (Checker::Fixture(_), None) if token == E2E_TURNSTILE_TOKEN => return Verdict::Passed,
            (Checker::Fixture(None), _) | (_, None) => return Verdict::Refused,
            (Checker::Fixture(Some(cloudflare)) | Checker::Cloudflare(cloudflare), Some(secret)) => {
                (cloudflare, secret)
            }
        };
        if let Some(asked) = &cloudflare.asked
            && !asked.allow(&token_hash(token), now_ms())
        {
            return Verdict::Refused;
        }
        let asked = cloudflare
            .http
            .post(&cloudflare.verify_url)
            .json(&json!({ "secret": secret, "response": token }))
            .send()
            .await;
        let answer = match asked {
            Ok(response) => response.json::<Answer>().await,
            Err(error) => Err(error),
        };
        match answer {
            Ok(answer) => judge(&answer, origins),
            Err(error) => Verdict::Unanswered(error.without_url().to_string()),
        }
    }
}

/// The widget's public key and the secret that checks its tokens.
#[derive(Clone, Copy)]
pub struct Keys<'a> {
    pub site: &'a str,
    /// `None` for the end-to-end fixture, which asks nobody.
    secret: Option<&'a str>,
}

const FIXTURE_KEYS: Keys<'static> = Keys {
    site: E2E_TURNSTILE_SITE_KEY,
    secret: None,
};

/// Both keys, or none while either is missing. `GUEST_PLAY` has no say: sign-up needs them too (R10423001).
pub fn keys(app: &App) -> Option<Keys<'_>> {
    if matches!(app.device_accounts.checker, Checker::Fixture(None)) {
        return Some(FIXTURE_KEYS);
    }
    Some(Keys {
        site: app.env.turnstile_site_key.as_deref()?,
        secret: Some(app.env.turnstile_secret_key.as_deref()?),
    })
}

/// `keys`, for an activation: the end-to-end server's are the fixture's, whatever keys it has.
pub fn activation_keys(app: &App) -> Option<Keys<'_>> {
    match app.device_accounts.checker {
        Checker::Fixture(_) => Some(FIXTURE_KEYS),
        Checker::Cloudflare(_) => keys(app),
    }
}

/// R10423001: says at boot why no new account can become active.
pub fn log_if_closed(app: &App) {
    if activation_keys(app).is_some() {
        return;
    }
    let missing: Vec<&str> = [
        (TURNSTILE_SITE_KEY, &app.env.turnstile_site_key),
        (TURNSTILE_SECRET_KEY, &app.env.turnstile_secret_key),
    ]
    .into_iter()
    .filter(|(_, value)| value.is_none())
    .map(|(name, _)| name)
    .collect();
    tracing::error!(event = "sign_up.closed", missing = %missing.join(", "));
}

/// The body's `turnstileToken`, no longer than one Cloudflare makes.
pub fn token_of(body: &Value) -> Result<String, ApiError> {
    let token = str(body, "turnstileToken")?;
    if token.len() > TURNSTILE_TOKEN_MAX_BYTES {
        return Err(bad_request("\"turnstileToken\" is too long"));
    }
    Ok(token)
}

/// `Ok` only for a token Cloudflare passed: 403 `check_failed` for a refused one, and `unavailable()` when it
/// did not say.
pub async fn pass(
    app: &App,
    keys: Keys<'_>,
    token: &str,
    unavailable: impl Fn() -> ApiError,
) -> Result<(), ApiError> {
    let checker = &app.device_accounts.checker;
    match checker.check(keys, token, &app.env.public_origins).await {
        Verdict::Passed => Ok(()),
        Verdict::Refused => Err(ApiError::new(
            ApiErrorCode::CheckFailed,
            "The check didn't pass. Try it again.",
        )),
        Verdict::Unanswered(reason) => {
            tracing::warn!(event = "turnstile.unanswered", reason = %reason);
            Err(unavailable())
        }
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
            tracing::warn!(event = "turnstile.other_host", hostname = %answer.hostname);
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
