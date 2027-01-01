//! Amplify only (#9323): its database takes no lasting password, but a token AWS Sign-In gives for the
//! server's AWS key. It opens connections until it expires, an hour at most, so `keep_fresh` renews the
//! pool's, and `MAX_CONNECTION_AGE` retires a connection before Amplify closes it at an hour.

use std::str::FromStr as _;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgSslMode};

use crate::aws::{Call, Signer};
use crate::config::POOL_PING_AFTER_IDLE_MS;
use crate::db::kind::{self, DatabaseKind};
use crate::db::pg;

/// Amplify closes a connection an hour old.
pub const MAX_CONNECTION_AGE: Duration = Duration::from_secs(50 * 60);
/// A token is renewed once this share of its life is left.
const RENEW_WITH_LEFT: u32 = 4;
const RETRY_AFTER: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

const SERVICE: &str = "signin";
const PATH: &str = "/v1/token";
const QUERY: &str = "x-amz-client-auth-method=iam";
const BODY: &str = r#"{"grant_type":"client_credentials","resource":"amplifygen3.amazonaws.com"}"#;

pub struct TokenSource {
    http: reqwest::Client,
    base: String,
    signer: Signer,
}

pub struct DatabaseToken {
    password: String,
    pub expires_in: Duration,
}

#[derive(serde::Deserialize)]
struct Answer {
    access_token: String,
    expires_in: u64,
}

fn token_request(host: &str) -> Call<'_> {
    Call {
        method: "POST",
        service: SERVICE,
        host,
        path: PATH,
        query: QUERY,
        body: BODY,
        names_hash: false,
    }
}

impl TokenSource {
    pub fn new(signer: Signer) -> Self {
        Self::at(
            ["https://", signer.region(), ".oauth.signin.aws"].concat(),
            signer,
        )
    }

    /// `new`, asking `base`: a test's stand-in for AWS.
    pub fn at(base: String, signer: Signer) -> Self {
        Self {
            http: reqwest::Client::new(),
            base,
            signer,
        }
    }

    pub async fn token(&self) -> anyhow::Result<DatabaseToken> {
        let host = self
            .base
            .split_once("://")
            .map_or(self.base.as_str(), |(_, host)| host);
        let mut request = self
            .http
            .post(format!("{}{PATH}?{QUERY}", self.base))
            .timeout(REQUEST_TIMEOUT)
            .body(BODY);
        for (name, value) in self.signer.headers(&token_request(host)) {
            request = request.header(name, value);
        }
        let answer = request.send().await.context("AWS Sign-In did not answer")?;
        let status = answer.status();
        if !status.is_success() {
            // AWS's reason names the refused action and never the key's secret half.
            let reason: String = answer
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect();
            bail!("AWS Sign-In refused the database token: {status} {reason}");
        }
        let answer: Answer = answer
            .json()
            .await
            .map_err(|_| anyhow!("AWS Sign-In's answer holds no token"))?;
        Ok(DatabaseToken {
            password: answer.access_token,
            expires_in: Duration::from_secs(answer.expires_in),
        })
    }
}

fn holds_password(connection_string: &str) -> bool {
    let server = connection_string
        .split_once("://")
        .map_or(connection_string, |(_, rest)| rest);
    let server = server.split(['/', '?']).next().unwrap_or("");
    server
        .rsplit_once('@')
        .is_some_and(|(login, _)| login.contains(':'))
}

/// How to connect to `connection_string`: as it says, and on Amplify with a fresh token for its password,
/// over TLS that checks the server's name.
pub async fn connect_options(connection_string: &str) -> anyhow::Result<PgConnectOptions> {
    let options = PgConnectOptions::from_str(connection_string)?;
    match kind::current() {
        DatabaseKind::Supabase => Ok(options),
        DatabaseKind::Amplify => {
            // A test's database, whose password is in its address. Amplify's address holds none.
            if holds_password(connection_string) {
                return Ok(options);
            }
            let signer = Signer::from_env(|name| std::env::var(name).ok())
                .map_err(|missing| anyhow!(missing.join("\n")))?;
            Ok(with_token(options, &TokenSource::new(signer).token().await?))
        }
    }
}

pub fn with_token(options: PgConnectOptions, token: &DatabaseToken) -> PgConnectOptions {
    options.password(&token.password).ssl_mode(PgSslMode::VerifyFull)
}

/// How long to use a token that lasts `expires_in` before asking for the next.
pub fn renew_after(expires_in: Duration) -> Duration {
    expires_in - expires_in / RENEW_WITH_LEFT
}

/// A pool on Amplify's database, and what keeps its password fresh.
pub async fn open_pool(connection_string: &str, max: u32, source: TokenSource) -> anyhow::Result<PgPool> {
    let options = PgConnectOptions::from_str(connection_string)?;
    let first = source.token().await?;
    let pool = pg::pool_options(max, Duration::from_millis(POOL_PING_AFTER_IDLE_MS.unsigned_abs()))
        .max_lifetime(MAX_CONNECTION_AGE)
        .connect_lazy_with(with_token(options.clone(), &first));
    let renewal = Renewal {
        pool: pool.clone(),
        options,
        source: Arc::new(source),
    };
    crate::loops::spawn_supervised("db.token", renewal, keep_fresh);
    Ok(pool)
}

#[derive(Clone)]
pub struct Renewal {
    pub pool: PgPool,
    pub options: PgConnectOptions,
    pub source: Arc<TokenSource>,
}

/// Renews the pool's password for as long as the server runs. Open connections are untouched; each new one
/// takes the newest token. A failed renewal is tried again, the held token still good for a while.
pub async fn keep_fresh(held: Renewal) {
    while !held.pool.is_closed() {
        let wait = match held.source.token().await {
            Ok(token) => {
                held.pool
                    .set_connect_options(with_token(held.options.clone(), &token));
                renew_after(token.expires_in)
            }
            Err(error) => {
                tracing::error!(event = "db.token.refused", alert = true, %error);
                RETRY_AFTER
            }
        };
        tokio::time::sleep(wait).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_address_with_a_password_in_it_goes_without_a_token() {
        for held in [
            "postgres://amplify_admin:x@127.0.0.1:5432/jackioh",
            "postgresql://a:b@h/d?sslmode=disable",
        ] {
            assert!(holds_password(held), "{held}");
        }
        for none in [
            "postgres://amplify_admin@x.db.amplify.app:5432/amplify",
            "postgres://h:5432/d?a=b:c@d",
        ] {
            assert!(!holds_password(none), "{none}");
        }
    }

    #[test]
    fn a_token_is_renewed_before_it_ends_however_short() {
        assert_eq!(renew_after(Duration::from_secs(3600)), Duration::from_secs(2700));
        assert_eq!(renew_after(Duration::from_secs(8)), Duration::from_secs(6));
    }

    async fn answering(status: u16, body: &'static str) -> TokenSource {
        let app = axum::Router::new().fallback(move |request: axum::extract::Request| async move {
            let signed = request.headers().get("authorization").is_some_and(|held| {
                held.to_str()
                    .is_ok_and(|text| text.starts_with("AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/"))
            });
            let asked = request.uri().to_string() == format!("{PATH}?{QUERY}") && request.method() == "POST";
            let status = if signed && asked { status } else { 400 };
            (axum::http::StatusCode::from_u16(status).expect("a status"), body)
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let base = format!("http://{}", listener.local_addr().expect("its address"));
        tokio::spawn(async move { axum::serve(listener, app).await });
        TokenSource::at(base, crate::aws::tests::signer(None))
    }

    #[tokio::test]
    async fn the_token_and_its_own_expiry_are_read_and_a_refusal_gives_awss_reason() {
        let source = answering(
            200,
            r#"{"access_token":"tok","token_type":"Bearer","expires_in":431}"#,
        )
        .await;
        let token = source.token().await.expect("a token");
        assert_eq!(
            (token.password.as_str(), token.expires_in),
            ("tok", Duration::from_secs(431))
        );

        let refused = answering(403, "not authorized to perform: signin:CreateOAuth2Token").await;
        let Err(error) = refused.token().await else {
            panic!("a refusal is no token")
        };
        let error = error.to_string();
        assert!(
            error.contains("403") && error.contains("signin:CreateOAuth2Token"),
            "{error}"
        );
        assert!(!error.contains("wJalr"), "{error}");

        let empty = answering(200, r#"{"access_token":17}"#).await;
        let Err(error) = empty.token().await else {
            panic!("no token")
        };
        assert!(!error.to_string().contains("17"), "{error}");
    }
}
