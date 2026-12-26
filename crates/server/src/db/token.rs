//! Amplify only (#9323): its database takes no lasting password, but a token AWS Sign-In gives for the
//! server's AWS key. It opens connections until it expires, an hour at most, so `keep_fresh` renews the
//! pool's, and `MAX_CONNECTION_AGE` retires a connection before Amplify closes it at an hour.

use std::str::FromStr as _;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgSslMode};

use crate::config::POOL_PING_AFTER_IDLE_MS;
use crate::db::kind::{self, DatabaseKind};
use crate::db::pg;

pub const AWS_ACCESS_KEY_ID: &str = "AWS_ACCESS_KEY_ID";
pub const AWS_SECRET_ACCESS_KEY: &str = "AWS_SECRET_ACCESS_KEY";
/// Only a borrowed key has one; the server's own does not.
pub const AWS_SESSION_TOKEN: &str = "AWS_SESSION_TOKEN";
pub const AWS_REGION: &str = "AWS_REGION";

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

#[derive(Clone)]
pub struct AwsKey {
    pub id: String,
    pub secret: String,
    pub session: Option<String>,
}

pub struct TokenSource {
    http: reqwest::Client,
    base: String,
    region: String,
    key: AwsKey,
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

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn mac(key: &[u8], text: &str) -> Vec<u8> {
    let mut mac = <Hmac<Sha256>>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// AWS Signature Version 4 of the token request, at `at` (`YYYYMMDDTHHMMSSZ`).
fn authorization(key: &AwsKey, region: &str, host: &str, at: &str) -> String {
    let day = &at[..8];
    let mut headers = format!("content-type:application/json\nhost:{host}\nx-amz-date:{at}\n");
    let mut signed = "content-type;host;x-amz-date".to_string();
    if let Some(session) = &key.session {
        headers.push_str(&format!("x-amz-security-token:{session}\n"));
        signed.push_str(";x-amz-security-token");
    }
    let body = hex(&Sha256::digest(BODY));
    let request = format!("POST\n{PATH}\n{QUERY}\n{headers}\n{signed}\n{body}");
    let scope = format!("{day}/{region}/{SERVICE}/aws4_request");
    let text = format!(
        "AWS4-HMAC-SHA256\n{at}\n{scope}\n{}",
        hex(&Sha256::digest(request))
    );
    let signing = [region, SERVICE, "aws4_request"].iter().fold(
        mac(format!("AWS4{}", key.secret).as_bytes(), day),
        |held, part| mac(&held, part),
    );
    let signature = hex(&mac(&signing, &text));
    format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}",
        key.id
    )
}

fn amz_date(at: time::OffsetDateTime) -> String {
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

impl TokenSource {
    pub fn new(region: &str, key: AwsKey) -> Self {
        Self::at(["https://", region, ".oauth.signin.aws"].concat(), region, key)
    }

    /// `new`, asking `base`: a test's stand-in for AWS.
    pub fn at(base: String, region: &str, key: AwsKey) -> Self {
        Self {
            http: reqwest::Client::new(),
            base,
            region: region.to_string(),
            key,
        }
    }

    /// From the environment; every missing name comes back at once.
    pub fn from_env(read: impl Fn(&str) -> Option<String>) -> Result<Self, Vec<String>> {
        let read = |name: &str| read(name).filter(|value| !value.is_empty());
        let missing: Vec<String> = [AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY, AWS_REGION]
            .into_iter()
            .filter(|name| read(name).is_none())
            .map(|name| format!("{name}: required when DATABASE_KIND is amplify, whose database password is a token this key asks for."))
            .collect();
        match (
            read(AWS_ACCESS_KEY_ID),
            read(AWS_SECRET_ACCESS_KEY),
            read(AWS_REGION),
        ) {
            (Some(id), Some(secret), Some(region)) => Ok(Self::new(
                &region,
                AwsKey {
                    id,
                    secret,
                    session: read(AWS_SESSION_TOKEN),
                },
            )),
            _ => Err(missing),
        }
    }

    pub async fn token(&self) -> anyhow::Result<DatabaseToken> {
        let host = self
            .base
            .split_once("://")
            .map_or(self.base.as_str(), |(_, host)| host);
        let at = amz_date(time::OffsetDateTime::now_utc());
        let mut request = self
            .http
            .post(format!("{}{PATH}?{QUERY}", self.base))
            .timeout(REQUEST_TIMEOUT)
            .header("content-type", "application/json")
            .header("x-amz-date", &at)
            .header("authorization", authorization(&self.key, &self.region, host, &at))
            .body(BODY);
        if let Some(session) = &self.key.session {
            request = request.header("x-amz-security-token", session);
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
            let source = TokenSource::from_env(|name| std::env::var(name).ok())
                .map_err(|missing| anyhow!(missing.join("\n")))?;
            Ok(with_token(options, &source.token().await?))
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

    fn key(session: Option<&str>) -> AwsKey {
        AwsKey {
            id: "AKIDEXAMPLE".to_string(),
            secret: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string(),
            session: session.map(str::to_string),
        }
    }

    /// Signed by botocore, AWS's own library, for the same request and AWS's published example key.
    #[test]
    fn the_signature_is_the_one_awss_library_makes() {
        let host = "us-east-2.oauth.signin.aws";
        for (session, signed, signature) in [
            (
                None,
                "",
                "3d7b82b3d8150a91757b2e93c459d38ff3bb841b459739bd19c5a807a2ef0606",
            ),
            (
                Some("SESSIONTOKENEXAMPLE"),
                ";x-amz-security-token",
                "9f2101d95c9ce9fd49e6ba341edd33b771c9ba5a2bf4837101bab5604ea7049a",
            ),
        ] {
            assert_eq!(
                authorization(&key(session), "us-east-2", host, "20261225T120000Z"),
                format!(
                    "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261225/us-east-2/signin/aws4_request, \
                     SignedHeaders=content-type;host;x-amz-date{signed}, Signature={signature}"
                )
            );
        }
    }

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

    #[test]
    fn every_missing_name_is_reported_at_once_and_an_empty_one_is_missing() {
        let Err(missing) = TokenSource::from_env(|name| (name == AWS_REGION).then(String::new)) else {
            panic!("no key is no source");
        };
        assert_eq!(missing.len(), 3, "{missing:?}");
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
        TokenSource::at(base, "us-east-2", key(None))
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
