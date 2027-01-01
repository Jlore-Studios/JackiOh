//! Sign-in on AWS Amplify (#9324), which runs Better Auth. Only a server whose `DATABASE_KIND` is `amplify`
//! uses it.
//!
//! - A session is an opaque token, so nothing about it is known until Amplify is asked: its own signed tokens
//!   use a key it publishes, which #5726 rules out trusting (R9324000).
//! - The server keeps the authenticator apps itself (`second_factor`), because Amplify asks for a code after
//!   a password alone. A session of an account with one is refused until it proves a code (R9324001).

use std::sync::Mutex;
use std::time::Duration;

use hmac::{Hmac, KeyInit as _, Mac as _};
use indexmap::IndexMap;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use super::second_factor::FactorState;
use super::{
    ACCOUNT_DELETION_RETRY_MESSAGE, AuthError, AuthUser, Flights, PasswordGrant, PasswordGrantOutcome,
    ProviderClock, SESSION_CHECK_UNAVAILABLE_MESSAGE, trim_trailing_slash,
};
use crate::api::crypto::random_code;
use crate::api::http::RateLimiter;
use crate::aws::{Call, Signer};
use crate::config::{
    AMPLIFY_BUSY_WAIT_SECONDS, AUTH_PASSWORD_MAX_LENGTH, AUTH_PLACEHOLDER_EMAIL_DOMAIN,
    AUTH_PROVIDER_TIMEOUT_SECONDS, AUTH_SESSION_CHECK_TIMEOUT_SECONDS, AUTH_SESSION_LIVE_CACHE_SECONDS,
    AUTH_SESSION_OUTAGE_CACHE_SECONDS, AUTH_SESSION_OUTAGE_GRACE_SECONDS, AUTH_SESSION_TOKEN_MAX_LENGTH,
    BAN_KEPT_DAYS, JLORE_END_SESSIONS_TIMEOUT_SECONDS, MS_PER_DAY, MS_PER_SECOND, NANOS_PER_MS,
    SECOND_FACTOR_TRIES_PER_WINDOW, SECOND_FACTOR_WINDOW_MS,
};
use crate::db::amplify::{Accounts, SeenAccount, SessionHash};
use crate::db::jlore::Linked;
use crate::jlore::{Login, Standing, is_of};
use crate::seal::EngineKeys;

pub const AMPLIFY_BACKEND_URL: &str = "AMPLIFY_BACKEND_URL";
/// Public: every browser that opens the site holds it.
pub const AMPLIFY_BACKEND_PUBLISHABLE_KEY: &str = "AMPLIFY_BACKEND_PUBLISHABLE_KEY";

const SESSION_HEADER: &str = "x-amplifygen3-session";
const SESSION_COOKIE: &str = "amplifygen3.session_token";
/// A backend served over HTTPS puts this before the cookie's name.
const HOST_PREFIX: &str = "__Host-";
/// The answer comes from the database, not a cached copy. A check does not lengthen the session either: only
/// the browser that holds the cookie can keep the new expiry.
const SESSION_PATH: &str = "/auth/get-session?disableCookieCache=true&disableRefresh=true";
const PASSWORD_PATH: &str = "/auth/sign-in/email";
const REMOVE_USER_PATH: &str = "/auth/admin/remove-user";
const CREATE_USER_PATH: &str = "/auth/admin/create-user";
/// As long as Amplify takes one.
const SCRAPPED_PASSWORD_LENGTH: usize = AUTH_PASSWORD_MAX_LENGTH;
const SET_PASSWORD_PATH: &str = "/auth/admin/set-user-password";
const UPDATE_USER_PATH: &str = "/auth/admin/update-user";
const END_SESSIONS_PATH: &str = "/auth/admin/revoke-user-sessions";
const LIST_SESSIONS_PATH: &str = "/auth/admin/list-user-sessions";
/// What a kept ban's marks stand for (R10222009).
const BANNED_ID: &str = "jlore id";
const BANNED_ADDRESS: &str = "address";
/// `apps/edge/src/roblox.ts`, `placeholderAddress`: keeps that use of `ENGINE_SECRET_KEY` apart from the seals.
const PLACEHOLDER_LABEL: &str = "jackioh:roblox-placeholder:";
/// Of its hash, in bytes.
const PLACEHOLDER_HASH_BYTES: usize = 16;
/// Amplify requires a name and nothing shows it: the client's, `ACCOUNT_NAME` in `net/amplifyAuth.ts`.
const ACCOUNT_NAME: &str = "Player";
const SIGNING_SERVICE: &str = "amplifygen3";
/// R9324010: every request names itself. The front of a backend refuses one with no `User-Agent`, a 403 in
/// plain text before Amplify sees it, and reqwest sends none of its own.
const USER_AGENT: &str = "jackioh-server";
/// How much of a refusal that is not JSON an error repeats, in characters.
const REFUSAL_SHOWN: usize = 160;

pub(crate) fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .expect("a client with one constant header")
}
const USER_NOT_FOUND: &str = "USER_NOT_FOUND";
const LOCKED: &str = "ACCOUNT_TEMPORARILY_LOCKED";
const PROVIDER_PATH: &str = "/auth/sign-in/social";
const CODE_PATH: &str = "/auth/sign-in/email-otp";
/// No account has it, and no mail reaches it.
const NOBODY: &str = "nobody@jackioh.invalid";
/// What refuses a password sign-in for the player's own reasons. Anything else is a fault of ours or
/// Amplify's: a wrong publishable key is a 401 too.
const REFUSALS: [&str; 6] = [
    "INVALID_EMAIL_OR_PASSWORD",
    "INVALID_EMAIL",
    "EMAIL_NOT_VERIFIED",
    "BANNED_USER",
    "PASSWORD_TOO_SHORT",
    "PASSWORD_TOO_LONG",
];

/// The backend's address and its publishable key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backend {
    pub url: String,
    pub publishable_key: String,
}

/// Why a backend's ways in are not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unsure {
    /// It is up, and still took no question after a wait. A server started over and over brings this on.
    TooMany,
    Silent(String),
}

/// What a way in answers with, as a status and a code, when it is on and when it is off.
struct Answers {
    on: &'static [(u16, &'static str)],
    off: (u16, &'static str),
}

const PROVIDER: Answers = Answers {
    on: &[(200, "")],
    off: (404, "PROVIDER_NOT_FOUND"),
};
const PASSWORD: Answers = Answers {
    // Our own tries lock the address, and only a sign-in that is on can say so.
    on: &[(401, "INVALID_EMAIL_OR_PASSWORD"), (403, LOCKED)],
    off: (400, "EMAIL_PASSWORD_DISABLED"),
};
/// Off, the path is gone.
const CODE: Answers = Answers {
    on: &[(400, "INVALID_OTP")],
    off: (404, ""),
};

impl Backend {
    /// From the environment; every problem comes back at once.
    pub fn from_env(read: impl Fn(&str) -> Option<String>) -> Result<Self, Vec<String>> {
        let url = read(AMPLIFY_BACKEND_URL).unwrap_or_default();
        let publishable_key = read(AMPLIFY_BACKEND_PUBLISHABLE_KEY).unwrap_or_default();
        let mut problems = Vec::new();
        if !reqwest::Url::parse(&url).is_ok_and(|url| url.scheme() == "https" && url.path() == "/") {
            problems.push(format!(
                "{AMPLIFY_BACKEND_URL}: required when DATABASE_KIND is amplify: the backend's https address and no path, which sign-ins are checked at (got {url:?})."
            ));
        }
        if publishable_key.is_empty() {
            problems.push(format!(
                "{AMPLIFY_BACKEND_PUBLISHABLE_KEY}: required when DATABASE_KIND is amplify: the backend's public key, sent with every sign-in call."
            ));
        }
        if problems.is_empty() {
            Ok(Self { url, publishable_key })
        } else {
            Err(problems)
        }
    }

    /// Every way to sign in this backend has besides the Jlore Studios login (R10222008), asked of the backend
    /// itself, since a person deploys its settings by hand. An error when it does not say, or has no such login.
    pub async fn other_ways_in(&self) -> Result<Vec<&'static str>, Unsure> {
        let provider = |id: &str| json!({ "provider": id, "disableRedirect": true });
        let password = json!({ "email": NOBODY, "password": NOBODY });
        let code = json!({ "email": NOBODY, "otp": "00000000" });
        let (login, google, roblox, password, code) = tokio::join!(
            self.has("jlore", PROVIDER_PATH, provider("jlore"), PROVIDER),
            self.has("google", PROVIDER_PATH, provider("google"), PROVIDER),
            self.has("roblox", PROVIDER_PATH, provider("roblox"), PROVIDER),
            self.has("password", PASSWORD_PATH, password, PASSWORD),
            self.has("emailed code", CODE_PATH, code, CODE),
        );
        let others = [google, roblox, password, code];
        let open: Vec<&str> = others
            .iter()
            .flatten()
            .filter_map(|(way, on)| on.then_some(*way))
            .collect();
        if !open.is_empty() {
            return Ok(open);
        }
        if others
            .iter()
            .chain([&login])
            .any(|answer| *answer == Err(Unsure::TooMany))
        {
            return Err(Unsure::TooMany);
        }
        for answer in others {
            answer?;
        }
        if !login?.1 {
            return Err(Unsure::Silent("Amplify has no provider called jlore".to_string()));
        }
        Ok(open)
    }

    /// Whether the backend has this way in. One that is asked too much is asked again once.
    async fn has(
        &self,
        way: &'static str,
        path: &str,
        body: Value,
        answers: Answers,
    ) -> Result<(&'static str, bool), Unsure> {
        for waited in [false, true] {
            let answer = http_client()
                .post(format!("{}{path}", trim_trailing_slash(&self.url)))
                .header("apikey", &self.publishable_key)
                .json(&body)
                .timeout(Duration::from_secs(AUTH_SESSION_CHECK_TIMEOUT_SECONDS as u64))
                .send()
                .await
                .map_err(|_| Unsure::Silent(format!("Amplify did not answer about {way}")))?;
            if answer.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                if !waited {
                    let asked = answer
                        .headers()
                        .get("x-retry-after")
                        .and_then(|held| held.to_str().ok());
                    let seconds = asked
                        .and_then(|held| held.parse().ok())
                        .unwrap_or(AMPLIFY_BUSY_WAIT_SECONDS);
                    tokio::time::sleep(Duration::from_secs(seconds.min(AMPLIFY_BUSY_WAIT_SECONDS))).await;
                }
                continue;
            }
            let status = answer.status().as_u16();
            let body = answer.json::<Value>().await.unwrap_or(Value::Null);
            let told = (status, body["code"].as_str().unwrap_or_default());
            let on = answers.on.contains(&told);
            if on || told == answers.off {
                return Ok((way, on));
            }
            return Err(Unsure::Silent(format!(
                "Amplify did not say whether it has {way}: {told:?}"
            )));
        }
        Err(Unsure::TooMany)
    }
}

pub struct AmplifyAuthInput {
    pub backend: Backend,
    pub signer: Signer,
    pub accounts: Accounts,
    /// What an authenticator app's secret is sealed under.
    pub keys: EngineKeys,
    /// The Jlore Studios login (R10222000); `None` where the site does not use it.
    pub login: Option<Login>,
    /// The domain of its stand-in addresses, set before the site uses it. Empty for none.
    pub login_domain: String,
    /// Tests only; `None` reads the real clock.
    pub now: Option<ProviderClock>,
}

type Verified = Result<AuthUser, AuthError>;

/// What Amplify last said of a session. An ended one is forgotten, so the next check asks again.
#[derive(Clone, Debug, Default)]
struct Memo {
    /// The user, and when Amplify last said the session is live (epoch ms).
    live: Option<(AuthUser, i64)>,
    /// When Amplify last did not answer (epoch ms, R3209000).
    silent_at: Option<i64>,
}

fn unread(error: crate::db::store::StoreError) -> AuthError {
    tracing::error!(event = "auth.amplify.account_unread", %error);
    unavailable()
}

/// Nobody could be asked, which signs nobody out (R9324000).
pub(crate) fn unavailable() -> AuthError {
    AuthError::Unavailable(SESSION_CHECK_UNAVAILABLE_MESSAGE.to_string())
}

fn within(since: i64, now: i64, seconds: i64) -> bool {
    now - since < seconds * MS_PER_SECOND
}

impl Memo {
    /// The answer to give without asking.
    fn answer(&self, now: i64) -> Option<Verified> {
        if let Some((user, at)) = &self.live
            && within(*at, now, AUTH_SESSION_LIVE_CACHE_SECONDS)
        {
            return Some(Ok(user.clone()));
        }
        self.silent_at
            .is_some_and(|at| within(at, now, AUTH_SESSION_OUTAGE_CACHE_SECONDS))
            .then(|| self.unanswered(now))
    }

    /// What stands while Amplify is silent: the player a live answer named a short while ago, whose address
    /// counts as unverified (R159).
    fn unanswered(&self, now: i64) -> Verified {
        match &self.live {
            Some((user, at)) if within(*at, now, AUTH_SESSION_OUTAGE_GRACE_SECONDS) => Ok(AuthUser {
                email_verified: false,
                ..user.clone()
            }),
            _ => Err(unavailable()),
        }
    }

    fn useful(&self, now: i64) -> bool {
        self.live
            .as_ref()
            .is_some_and(|(_, at)| within(*at, now, AUTH_SESSION_OUTAGE_GRACE_SECONDS))
            || self
                .silent_at
                .is_some_and(|at| within(at, now, AUTH_SESSION_OUTAGE_CACHE_SECONDS))
    }
}

/// What Amplify said about a session just now.
enum Answer {
    /// The account, and when the session began (epoch ms), 0 when it does not say.
    Live(SeenAccount, i64),
    Ended,
    /// Nobody answered, or not with a session.
    Silent,
}

pub struct AmplifyAuth {
    http: reqwest::Client,
    backend: Backend,
    cookie: String,
    admin: Admin,
    pub accounts: Accounts,
    pub(super) keys: EngineKeys,
    pub(crate) login: Option<Login>,
    login_domain: String,
    /// Codes tried, by our id for the account (R9324003).
    pub(super) factor_tries: RateLimiter,
    now: ProviderClock,
    sessions: Mutex<IndexMap<SessionHash, Memo>>,
    flights: Flights<SessionHash, Verified>,
}

/// Names neither the AWS key nor a session.
impl std::fmt::Debug for AmplifyAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AmplifyAuth")
            .field("url", &self.backend.url)
            .finish_non_exhaustive()
    }
}

/// Whether `token` could be the session cookie's value. It goes into a cookie header, so nothing that could
/// start a second cookie or header gets through.
fn is_session_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= AUTH_SESSION_TOKEN_MAX_LENGTH
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"%._~+/=-".contains(&byte))
}

fn text_of(value: &Value, name: &str) -> Option<String> {
    value[name]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// `GET /auth/get-session`'s body: `null` for a session Amplify does not hold.
fn session_answer(body: &Value) -> Answer {
    if body.is_null() {
        return Answer::Ended;
    }
    let user = &body["user"];
    let Some(auth_id) = text_of(user, "id").filter(|id| body["session"]["userId"] == **id) else {
        return Answer::Silent;
    };
    let email = text_of(user, "email").filter(|email| !is_placeholder(email));
    let account = SeenAccount {
        auth_id,
        email_verified: email.is_some() && user["emailVerified"] == true,
        email,
    };
    Answer::Live(account, began(&body["session"]))
}

fn began(session: &Value) -> i64 {
    session["createdAt"]
        .as_str()
        .and_then(|at| time::OffsetDateTime::parse(at, &time::format_description::well_known::Rfc3339).ok())
        .and_then(|at| i64::try_from(at.unix_timestamp_nanos() / NANOS_PER_MS).ok())
        .unwrap_or(0)
}

/// R9324004: an address made up for a Roblox player. Read as none here, so nothing past this mails or shows
/// one.
fn is_placeholder(email: &str) -> bool {
    email
        .rsplit_once('@')
        .is_some_and(|(_, domain)| domain.eq_ignore_ascii_case(AUTH_PLACEHOLDER_EMAIL_DOMAIN))
}

/// The session cookie among an answer's `Set-Cookie` lines: its value, and its life in seconds.
fn session_cookie(headers: &reqwest::header::HeaderMap, name: &str) -> Option<(String, Option<i64>)> {
    headers.get_all("set-cookie").iter().find_map(|line| {
        let mut parts = line.to_str().ok()?.split(';').map(str::trim);
        let (_, value) = parts.next()?.split_once('=').filter(|(held, _)| *held == name)?;
        let life = parts.find_map(|part| {
            let (attribute, seconds) = part.split_once('=')?;
            attribute
                .eq_ignore_ascii_case("max-age")
                .then(|| seconds.parse().ok())?
        });
        is_session_token(value).then(|| (value.to_string(), life))
    })
}

impl AmplifyAuth {
    pub fn new(input: AmplifyAuthInput) -> AmplifyAuth {
        let url = trim_trailing_slash(&input.backend.url);
        let prefix = if url.starts_with("http://") {
            ""
        } else {
            HOST_PREFIX
        };
        AmplifyAuth {
            http: http_client(),
            cookie: format!("{prefix}{SESSION_COOKIE}"),
            admin: Admin::new(&url, input.signer),
            accounts: input.accounts,
            keys: input.keys,
            login: input.login,
            login_domain: input.login_domain.trim().to_string(),
            factor_tries: RateLimiter::new(SECOND_FACTOR_TRIES_PER_WINDOW, SECOND_FACTOR_WINDOW_MS),
            now: input
                .now
                .unwrap_or_else(|| std::sync::Arc::new(crate::app::now_ms)),
            sessions: Mutex::new(IndexMap::new()),
            flights: Flights::new(),
            backend: Backend {
                url,
                publishable_key: input.backend.publishable_key,
            },
        }
    }

    pub(super) fn now(&self) -> i64 {
        (self.now)()
    }

    pub(super) fn session_key(token: &str) -> SessionHash {
        Sha256::digest(token).into()
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, IndexMap<SessionHash, Memo>> {
        self.sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The player whose live session `token` is. `Unavailable`, never `Invalid`, when Amplify cannot be
    /// asked, so nobody is signed out by an outage (R9324000).
    pub async fn verify(&self, token: &str) -> Verified {
        if !is_session_token(token) {
            return Err(AuthError::Invalid);
        }
        let key = Self::session_key(token);
        let now = self.now();
        let held = self.sessions().get(&key).and_then(|memo| memo.answer(now));
        if let Some(answer) = held {
            return answer;
        }
        self.flights.run(key, || self.ask(key, token)).await
    }

    /// One flight's question. It writes the memo before landing, for later callers.
    async fn ask(&self, key: SessionHash, token: &str) -> Verified {
        let mut user = match self.account(token).await {
            Ok(user) => user,
            Err(AuthError::Unavailable(_)) => return self.unanswered(key),
            Err(error) => return self.refused(&key, error),
        };
        match self.accounts.factor_state(&user.user_id, &key, self.now()).await {
            // R9324001: signed in, and the code is still owed.
            Ok(FactorState {
                on: true,
                proved: false,
            }) => return self.refused(&key, AuthError::Invalid),
            Ok(state) => user.second_factor = state.proved,
            Err(error) => {
                tracing::error!(event = "auth.second_factor.unread", %error);
                return self.unanswered(key);
            }
        }
        let memo = Memo {
            live: Some((user.clone(), self.now())),
            silent_at: None,
        };
        self.remember(key, memo);
        Ok(user)
    }

    fn refused(&self, key: &SessionHash, error: AuthError) -> Verified {
        self.sessions().shift_remove(key);
        Err(error)
    }

    /// Whose live session `token` is, asked now, before any thought of an authenticator app.
    pub(super) async fn account(&self, token: &str) -> Verified {
        if !is_session_token(token) {
            return Err(AuthError::Invalid);
        }
        let account = match self.session_of(token).await {
            Answer::Ended => return Err(AuthError::Invalid),
            Answer::Silent => return Err(unavailable()),
            Answer::Live(account, began) => match &self.login {
                Some(login)
                    if account
                        .email
                        .as_deref()
                        .is_some_and(|email| login.is_stand_in(email)) =>
                {
                    return self.jlore_account(login, account, began).await;
                }
                // R10222008: read before `seen` files the address, which mail would then go to, or makes a player.
                Some(_)
                    if !self
                        .accounts
                        .is_from_before(&account.auth_id)
                        .await
                        .map_err(unread)? =>
                {
                    return Err(AuthError::Invalid);
                }
                None if account
                    .email
                    .as_deref()
                    .is_some_and(|email| is_of(email, &self.login_domain)) =>
                {
                    return self.moved_account(account, began).await;
                }
                _ => account,
            },
        };
        let user_id = self.seen(&account).await?;
        Ok(AuthUser {
            user_id: user_id.ok_or(AuthError::Invalid)?,
            email: account.email,
            email_verified: account.email_verified,
            app_metadata: IndexMap::new(),
            second_factor: false,
        })
    }

    async fn seen(&self, account: &SeenAccount) -> Result<Option<String>, AuthError> {
        self.accounts.seen(account).await.map_err(unread)
    }

    /// R10222001: a player who came from the Jlore Studios login. Its word is asked for the first time they
    /// are seen, and again while it says they may not play, since a notice can come after they do. Otherwise
    /// what we hold stands, so nobody who plays already waits for the login.
    async fn jlore_account(&self, login: &Login, mut account: SeenAccount, began: i64) -> Verified {
        let stand_in = account.email.take().unwrap_or_default();
        // An address of this kind that nobody confirmed was typed by hand: no session of the login's.
        let Some(jlore_id) = login.id_of(&stand_in).filter(|_| account.email_verified) else {
            return Err(AuthError::Invalid);
        };
        let on_file = |has_address: bool| SeenAccount {
            auth_id: account.auth_id.clone(),
            email: has_address.then(|| stand_in.clone()),
            email_verified: has_address,
        };
        let mut held = self.accounts.linked(jlore_id).await.map_err(unread)?;
        if held.is_none() {
            let user_id = self.seen(&on_file(false)).await?.ok_or(AuthError::Invalid)?;
            self.accounts.link(&user_id, jlore_id).await.map_err(unread)?;
        }
        if held.as_ref().is_none_or(|held| held.standing != Standing::Active) {
            let silent = |_| unavailable();
            let person = login.person(jlore_id).await.map_err(silent)?;
            if person.standing == Standing::Active {
                self.look_for_ban(login, jlore_id).await?;
            }
            if person.standing == Standing::Deleted {
                return Err(AuthError::Invalid);
            }
            self.accounts.heard(&person).await.map_err(unread)?;
            held = self.accounts.linked(jlore_id).await.map_err(unread)?;
        }
        let Some(Linked {
            standing: Standing::Active,
            signed_out_at,
            has_address,
        }) = held
        else {
            return Err(AuthError::Invalid);
        };
        if began < signed_out_at {
            return Err(AuthError::Invalid);
        }
        let user_id = self.seen(&on_file(has_address)).await?;
        Ok(AuthUser {
            user_id: user_id.ok_or(AuthError::Invalid)?,
            email: None,
            email_verified: has_address,
            app_metadata: IndexMap::new(),
            second_factor: false,
        })
    }

    /// R10222007: an account of the login's, on a site that does not use it yet or was put back to a server from
    /// before it did. One let in before plays on. A player made for another now would keep out the one the move
    /// brings over.
    async fn moved_account(&self, mut account: SeenAccount, began: i64) -> Verified {
        if !self.accounts.has(&account.auth_id).await.map_err(unread)? {
            return Err(AuthError::Invalid);
        }
        let stand_in = account.email.take().unwrap_or_default();
        let jlore_id = stand_in.split('@').next().unwrap_or_default();
        let held = self.accounts.linked(jlore_id).await.map_err(unread)?;
        if held
            .as_ref()
            .is_some_and(|held| held.standing != Standing::Active || began < held.signed_out_at)
        {
            return Err(AuthError::Invalid);
        }
        let has_address = account.email_verified && held.is_some_and(|held| held.has_address);
        account.email = has_address.then_some(stand_in);
        account.email_verified = has_address;
        let user_id = self.seen(&account).await?;
        Ok(AuthUser {
            user_id: user_id.ok_or(AuthError::Invalid)?,
            email: None,
            email_verified: has_address,
            app_metadata: IndexMap::new(),
            second_factor: false,
        })
    }

    pub(super) async fn jlore_id_of(&self, user_id: &str) -> Result<Option<String>, AuthError> {
        self.accounts.jlore_id_of(user_id).await.map_err(unread)
    }

    /// The marks of a kept ban (R10222009). The current key's come first.
    fn ban_marks(&self, jlore_id: &str, address: Option<&str>) -> Vec<String> {
        let mut marks = self.keys.marks(BANNED_ID, jlore_id);
        if let Some(address) = address {
            marks.extend(self.keys.marks(BANNED_ADDRESS, &address.trim().to_lowercase()));
        }
        marks
    }

    /// R10222009: somebody new here, or with a new address, who was banned before they deleted their account.
    async fn recall_ban(&self, jlore_id: &str, address: Option<&str>) -> Result<(), AuthError> {
        let Some(user_id) = self.accounts.player_of(jlore_id).await.map_err(unread)? else {
            return Ok(());
        };
        let marks = self.ban_marks(jlore_id, address);
        let recalled = self.accounts.recall_ban(&user_id, &marks, self.now()).await;
        if recalled.map_err(unread)? {
            tracing::info!(event = "account.ban_recalled", profileId = user_id);
        }
        Ok(())
    }

    /// R10222009: of somebody the login lets in, and before that is written down (`heard`), after which nobody
    /// looks again.
    pub(crate) async fn look_for_ban(&self, login: &Login, jlore_id: &str) -> Result<(), AuthError> {
        let held = self.accounts.linked(jlore_id).await.map_err(unread)?;
        let address = match held {
            Some(Linked {
                standing: Standing::Active,
                ..
            }) => return Ok(()),
            Some(Linked {
                has_address: true, ..
            }) => None,
            _ => login.address(jlore_id).await.map_err(|_| unavailable())?,
        };
        self.recall_ban(jlore_id, address.as_deref()).await?;
        if address.is_some() {
            self.accounts.has_address(jlore_id).await.map_err(unread)?;
        }
        Ok(())
    }

    /// A login that does not answer stops nobody from leaving (R10222004).
    pub(super) async fn keep_ban(&self, user_id: &str) -> Result<(), AuthError> {
        let Some(login) = &self.login else {
            return Ok(());
        };
        let Some(jlore_id) = self.jlore_id_of(user_id).await? else {
            return Ok(());
        };
        let address = login.address(&jlore_id).await.ok().flatten();
        self.keep_ban_of(user_id, &jlore_id, address.as_deref()).await
    }

    pub(crate) async fn keep_ban_of(
        &self,
        user_id: &str,
        jlore_id: &str,
        address: Option<&str>,
    ) -> Result<(), AuthError> {
        let marks = self.ban_marks(jlore_id, address);
        let until = self.now() + BAN_KEPT_DAYS * MS_PER_DAY;
        self.accounts
            .keep_ban(user_id, &marks, until)
            .await
            .map_err(unread)
    }

    pub(super) async fn look_for_address(&self, user_id: &str) -> Result<bool, AuthError> {
        let Some(login) = &self.login else {
            return Ok(false);
        };
        let Some(jlore_id) = self.jlore_id_of(user_id).await? else {
            return Ok(false);
        };
        let Some(address) = login.address(&jlore_id).await.map_err(|_| unavailable())? else {
            return Ok(false);
        };
        self.recall_ban(&jlore_id, Some(&address)).await?;
        self.accounts.has_address(&jlore_id).await.map_err(unread)?;
        self.forget_sessions(user_id);
        Ok(true)
    }

    pub(super) async fn mail_to(&self, on_file: &str) -> Option<String> {
        match &self.login {
            Some(login) if login.is_stand_in(on_file) => login.address(login.id_of(on_file)?).await.ok()?,
            None if is_of(on_file, &self.login_domain) => None,
            _ => Some(on_file.to_string()),
        }
    }

    /// Nothing waits on this: a login that did not hear goes on sending notices, which we then ignore.
    pub(super) async fn tell_left(&self, jlore_id: &str) {
        if let Some(login) = &self.login
            && login.left(jlore_id).await.is_err()
        {
            tracing::warn!(event = "jlore.left_unheard");
        }
    }

    /// Every session of the account is asked about anew.
    pub(crate) fn forget_sessions(&self, user_id: &str) {
        self.sessions()
            .retain(|_, memo| memo.live.as_ref().is_none_or(|(user, _)| user.user_id != user_id));
    }

    fn unanswered(&self, key: SessionHash) -> Verified {
        let now = self.now();
        let live = self.sessions().get(&key).and_then(|memo| memo.live.clone());
        let memo = Memo {
            live,
            silent_at: Some(now),
        };
        let answer = memo.unanswered(now);
        self.remember(key, memo);
        answer
    }

    fn remember(&self, key: SessionHash, memo: Memo) {
        let now = self.now();
        let mut sessions = self.sessions();
        sessions.retain(|_, held| held.useful(now));
        sessions.insert(key, memo);
    }

    async fn session_of(&self, token: &str) -> Answer {
        let asked = self
            .http
            .get(format!("{}{SESSION_PATH}", self.backend.url))
            .header("apikey", &self.backend.publishable_key)
            .header(SESSION_HEADER, format!("{}={token}", self.cookie))
            .timeout(Duration::from_secs(AUTH_SESSION_CHECK_TIMEOUT_SECONDS as u64))
            .send()
            .await;
        let answer = match asked {
            Ok(answer) => answer,
            Err(error) => {
                let error = error.without_url();
                tracing::warn!(event = "auth.amplify.silent", %error);
                return Answer::Silent;
            }
        };
        let status = answer.status();
        if !status.is_success() {
            // A 401 is about our publishable key: a session Amplify does not hold is a 200 and `null`.
            let ours = status == reqwest::StatusCode::UNAUTHORIZED;
            tracing::error!(
                event = "auth.amplify.refused",
                alert = ours,
                status = status.as_u16()
            );
            return Answer::Silent;
        }
        match answer.json::<Value>().await {
            Ok(body) => session_answer(&body),
            Err(_) => Answer::Silent,
        }
    }

    /// R1443: the session for an address and password, whose cookie the browser then sends as its token.
    pub async fn password_grant(&self, email: &str, password: &str) -> PasswordGrantOutcome {
        let Ok(answer) = self
            .http
            .post(format!("{}{PASSWORD_PATH}", self.backend.url))
            .header("apikey", &self.backend.publishable_key)
            .json(&json!({ "email": email, "password": password }))
            .timeout(Duration::from_secs(AUTH_PROVIDER_TIMEOUT_SECONDS as u64))
            .send()
            .await
        else {
            return PasswordGrantOutcome::Unavailable;
        };
        let status = answer.status();
        let cookie = session_cookie(answer.headers(), &self.cookie);
        let body = answer.json::<Value>().await.unwrap_or(Value::Null);
        if status.is_success() {
            // Amplify's own second step answers so, and `infra/amplify/amplify.jsonc` leaves it off.
            let Some((access_token, expires_in)) = cookie else {
                return PasswordGrantOutcome::Unavailable;
            };
            return PasswordGrantOutcome::Granted(PasswordGrant {
                access_token,
                refresh_token: None,
                expires_in,
                email_verified: body["user"]["emailVerified"] == true,
                second_factor: None,
            });
        }
        let code = body["code"].as_str().unwrap_or_default();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS || code == LOCKED {
            return PasswordGrantOutcome::RateLimited;
        }
        if REFUSALS.contains(&code) {
            return PasswordGrantOutcome::Refused;
        }
        tracing::error!(
            event = "auth.amplify.sign_in_failed",
            status = status.as_u16(),
            code
        );
        PasswordGrantOutcome::Unavailable
    }

    /// Deletes the account in Amplify, its sessions with it. `user_id` is ours; one Amplify no longer holds
    /// is deleted already.
    pub async fn delete_user(&self, user_id: &str) -> Result<(), AuthError> {
        let retry = || AuthError::Unavailable(ACCOUNT_DELETION_RETRY_MESSAGE.to_string());
        let auth_id = self.accounts.auth_id_of(user_id).await.map_err(|error| {
            tracing::error!(event = "auth.amplify.account_unread", %error);
            retry()
        })?;
        if let Some(auth_id) = auth_id
            && !self.removed(&auth_id).await
        {
            return Err(retry());
        }
        self.accounts.forget(user_id);
        self.forget_sessions(user_id);
        Ok(())
    }

    async fn removed(&self, auth_id: &str) -> bool {
        let removed = self.admin.remove_user(auth_id).await;
        if let Err(problem) = &removed {
            tracing::error!(event = "auth.amplify.deletion_failed", %problem);
        }
        removed.is_ok()
    }
}

/// Whose made-up address `email` is (R9324004): a player's id at Roblox. `keys` are the `ENGINE_SECRET_KEY`s as
/// written. One typed by somebody else, who has no key, is nobody's.
pub fn roblox_id_of<'a>(email: &'a str, keys: &[&str]) -> Option<&'a str> {
    let (local, domain) = email.rsplit_once('@')?;
    let (id, hash) = local.split_once('.')?;
    let hash = hex_bytes(hash)?;
    let ours = domain.eq_ignore_ascii_case(AUTH_PLACEHOLDER_EMAIL_DOMAIN)
        && hash.len() == PLACEHOLDER_HASH_BYTES
        && keys.iter().any(|key| {
            let mut mac = <Hmac<Sha256>>::new_from_slice(key.as_bytes()).expect("HMAC takes any key");
            mac.update(format!("{PLACEHOLDER_LABEL}{id}").as_bytes());
            mac.verify_truncated_left(&hash).is_ok()
        });
    ours.then_some(id)
}

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

/// The calls Amplify takes only with the server's AWS signature.
pub struct Admin {
    http: reqwest::Client,
    url: String,
    /// The backend's host, which a signature covers.
    host: String,
    signer: Signer,
}

impl Admin {
    pub fn new(backend_url: &str, signer: Signer) -> Self {
        let url = trim_trailing_slash(backend_url);
        let host = url.split_once("://").map_or(url.as_str(), |(_, host)| host);
        Self {
            http: http_client(),
            host: host.to_string(),
            signer,
            url,
        }
    }

    /// The answer, or `None` when there was none. One that is not JSON is its text.
    async fn post(&self, path: &str, body: &Value) -> Option<(reqwest::StatusCode, Value)> {
        self.post_within(path, body, AUTH_PROVIDER_TIMEOUT_SECONDS as u64)
            .await
    }

    async fn post_within(
        &self,
        path: &str,
        body: &Value,
        seconds: u64,
    ) -> Option<(reqwest::StatusCode, Value)> {
        let (request, body) = (self.http.post(format!("{}{path}", self.url)), body.to_string());
        self.send(request, "POST", path, "", body, seconds).await
    }

    async fn send(
        &self,
        request: reqwest::RequestBuilder,
        method: &'static str,
        path: &str,
        query: &str,
        body: String,
        seconds: u64,
    ) -> Option<(reqwest::StatusCode, Value)> {
        let signed = self.signer.headers(&Call {
            method,
            service: SIGNING_SERVICE,
            host: &self.host,
            path,
            query,
            body: &body,
            names_hash: true,
        });
        let mut request = request.timeout(Duration::from_secs(seconds));
        for (name, value) in signed {
            request = request.header(name, value);
        }
        let answer = request.body(body).send().await.ok()?;
        let status = answer.status();
        let text = answer.text().await.unwrap_or_default();
        Some((status, serde_json::from_str(&text).unwrap_or(Value::String(text))))
    }

    /// Makes an account with no password and returns its id: the one we ask for, or another when Amplify
    /// makes its own (R9324010). Amplify mails nobody. The error names no address.
    pub async fn create_user(&self, id: &str, email: &str, email_verified: bool) -> Result<String, String> {
        let body = json!({
            "email": email,
            "name": ACCOUNT_NAME,
            "data": { "id": id, "emailVerified": email_verified },
        });
        match self.post(CREATE_USER_PATH, &body).await {
            None => Err("Amplify did not answer".to_string()),
            Some((status, body)) => match body["user"]["id"].as_str() {
                Some(made) if status.is_success() => Ok(made.to_string()),
                _ => Err(refusal(status, &body)),
            },
        }
    }

    /// Gives an account the login's stand-in address (R10222007). Its sessions stay, and it is mailed nothing.
    pub async fn set_address(&self, id: &str, email: &str) -> Result<(), String> {
        let body = json!({ "userId": id, "data": { "email": email, "emailVerified": true } });
        self.told(UPDATE_USER_PATH, &body).await
    }

    /// Puts a password nobody knows in place of the account's own (R10222008). Its sessions stay.
    pub async fn scrap_password(&self, id: &str) -> Result<(), String> {
        let body = json!({ "userId": id, "newPassword": random_code(SCRAPPED_PASSWORD_LENGTH) });
        self.told(SET_PASSWORD_PATH, &body).await
    }

    /// Signs an account out everywhere (R10222007), and answers how many sessions Amplify still counts. Each
    /// question is asked once more when Amplify is busy or says nothing.
    pub async fn end_sessions(&self, id: &str) -> Result<usize, String> {
        let body = json!({ "userId": id });
        answered(async || {
            self.post_within(END_SESSIONS_PATH, &body, JLORE_END_SESSIONS_TIMEOUT_SECONDS)
                .await
        })
        .await?;
        // Amplify's front takes this one question as a GET alone, and answers a signed POST with an empty 401.
        let query = format!("userId={id}");
        let left = answered(async || {
            let request = self.http.get(format!("{}{LIST_SESSIONS_PATH}?{query}", self.url));
            self.send(
                request,
                "GET",
                LIST_SESSIONS_PATH,
                &query,
                String::new(),
                JLORE_END_SESSIONS_TIMEOUT_SECONDS,
            )
            .await
        })
        .await?;
        let left = left["sessions"].as_array().ok_or("Amplify gave no list")?;
        Ok(left.len())
    }

    /// Deletes an account, its sessions with it. One Amplify no longer holds is deleted already.
    pub async fn remove_user(&self, id: &str) -> Result<(), String> {
        match self.post(REMOVE_USER_PATH, &json!({ "userId": id })).await {
            None => Err("Amplify did not answer".to_string()),
            Some((status, _)) if status.is_success() => Ok(()),
            Some((_, body)) if body["code"] == USER_NOT_FOUND => Ok(()),
            Some((status, body)) => Err(refusal(status, &body)),
        }
    }

    async fn told(&self, path: &str, body: &Value) -> Result<(), String> {
        match self.post(path, body).await {
            None => Err("Amplify did not answer".to_string()),
            Some((status, _)) if status.is_success() => Ok(()),
            Some((status, body)) => Err(refusal(status, &body)),
        }
    }
}

/// What Amplify says to a question about sessions, asked once more when it is busy or says nothing.
async fn answered(ask: impl AsyncFn() -> Option<(reqwest::StatusCode, Value)>) -> Result<Value, String> {
    let mut answer = ask().await;
    if answer
        .as_ref()
        .is_none_or(|(status, _)| *status == reqwest::StatusCode::TOO_MANY_REQUESTS)
    {
        answer = ask().await;
    }
    match answer {
        None => Err("Amplify did not answer".to_string()),
        Some((status, body)) if status.is_success() => Ok(body),
        Some((status, body)) => Err(refusal(status, &body)),
    }
}

fn refusal(status: reqwest::StatusCode, body: &Value) -> String {
    let said = body["code"].as_str().or(body.as_str()).unwrap_or("no reason");
    let said: String = said.chars().take(REFUSAL_SHOWN).collect();
    format!("Amplify answered {}: {said}", status.as_u16())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The address `apps/edge/src/roblox.test.ts` holds the Worker to.
    #[test]
    fn r10222007_a_made_up_address_names_its_roblox_player_and_a_typed_one_nobody() {
        let made = format!("12345.918ae45de9effd0bd82bb6ab33f19bf9@{AUTH_PLACEHOLDER_EMAIL_DOMAIN}");
        assert_eq!(roblox_id_of(&made, &["new key", "a key"]), Some("12345"));
        assert_eq!(roblox_id_of(&made, &["new key"]), None, "another key");
        for typed in [
            made.replace("12345.", "12346."),
            made.replace("33f19bf9", "33f19bf8"),
            made.replace("918ae45de9effd0bd82bb6ab33f19bf9", "91"),
            made.replace("918ae45d", "é18ae45"),
            made.replace(AUTH_PLACEHOLDER_EMAIL_DOMAIN, "example.test"),
            "12345@example.test".to_string(),
        ] {
            assert_eq!(roblox_id_of(&typed, &["a key"]), None, "{typed}");
        }
    }

    #[test]
    fn a_token_that_could_carry_a_second_cookie_or_header_is_no_token() {
        assert!(is_session_token("q7Xk2mPz9LrT4vWb.c2lnbmF0dXJl%2Bx%2F0%3D"));
        for bad in ["", "a;b=c", "a b", "a,b", "a\r\nx: y", "a\"b", "é"] {
            assert!(!is_session_token(bad), "{bad:?}");
        }
        assert!(!is_session_token(&"a".repeat(AUTH_SESSION_TOKEN_MAX_LENGTH + 1)));
    }

    #[test]
    fn the_backends_settings_are_an_https_address_with_no_path_and_a_key() {
        let read = |url: &'static str, key: &'static str| {
            Backend::from_env(move |name| {
                Some(if name == AMPLIFY_BACKEND_URL { url } else { key }.to_string())
            })
        };
        assert!(read("https://x.backend.amplify.app", "hpk").is_ok());
        for url in [
            "",
            "http://x.backend.amplify.app",
            "https://x.backend.amplify.app/auth",
        ] {
            assert_eq!(
                read(url, "hpk").map_err(|problems| problems.len()),
                Err(1),
                "{url}"
            );
        }
        assert_eq!(
            Backend::from_env(|_| None).map_err(|problems| problems.len()),
            Err(2)
        );
    }
}
