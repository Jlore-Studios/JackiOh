//! SERVER-ONLY (SURFACE §11.1): every environment variable, its default and its refusal. It reads
//! secrets that bypass every RLS policy: the Supabase secret key, the raw Postgres connection string,
//! the address-hash pepper. SPEC §9.1 makes the server the sole writer of collection, loadouts
//! and matches, which holds only if these never reach a browser bundle: nothing in `apps/web` reads
//! this module (its generated constants come from `config.rs` only, SURFACE §5.1).
//!
//! It reads only `./config` (R190's two proxy-hop bounds), the compiled-in catalog version (SURFACE
//! §11.3) and the map handed to it; its callers (`main.rs` and the CLIs) read the process environment.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use indexmap::IndexMap;

use crate::auth::amplify::{AMPLIFY_BACKEND_PUBLISHABLE_KEY, AMPLIFY_BACKEND_URL, Backend};
use crate::aws::{AWS_ACCESS_KEY_ID, AWS_REGION, AWS_SECRET_ACCESS_KEY, Signer};
use crate::config::{
    BUG_REPORT_REPO_DEFAULT, DEFAULT_TRUSTED_PROXY_HOPS, DEV_PROFILE_IDS, DEV_STRICT, ENGINE_KEY_BYTES,
    MAX_TRUSTED_PROXY_HOPS, POOL_MAX_CEILING, POOL_MAX_DEFAULT, POOL_MAX_FLOOR,
};
use crate::db::copy::{COPY_KEEP_ACCOUNTS, COPY_SUPABASE_DATA};
use crate::db::kind::{self, AMPLIFY_DATABASE_URL, DATABASE_KIND, DatabaseKind};
use crate::jlore::moving::JLORE_MOVE_PLAYERS;
use crate::jlore::{JLORE_ID_DOMAIN, JLORE_LOGIN_URL, JLORE_MESSAGE_KEY, Login};
use crate::seal::{EngineKey, EngineKeys};

/// The deployment environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeEnv {
    Development,
    Test,
    Production,
}

impl NodeEnv {
    pub fn as_str(self) -> &'static str {
        match self {
            NodeEnv::Development => "development",
            NodeEnv::Test => "test",
            NodeEnv::Production => "production",
        }
    }
}

impl std::fmt::Display for NodeEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The server's validated, typed environment (SPEC §9.1, §9.4, §9.5), each field its variable
/// snake_cased (`SUPABASE_URL` → `supabase_url`). Its `Debug` names every field but prints no secret
/// (the secret key, the connection string, the shared JWT secret, the pepper), so a `{:?}` in a log
/// line cannot leak one.
#[derive(Clone, PartialEq)]
pub struct Env {
    /// Supabase project URL, e.g. https://<ref>.supabase.co. Server-only by convention (no VITE_ prefix).
    pub supabase_url: String,
    /// Supabase secret key (or legacy service_role JWT). Server-only: bypasses every RLS policy.
    pub supabase_secret_key: String,
    /// Direct Postgres connection string for transactional work (§9.4, §9.5). Server-only.
    pub database_url: String,
    /// #9580: `DATABASE_POOL_MAX`, the most connections the Postgres pool holds: `POOL_MAX_FLOOR` to
    /// `POOL_MAX_CEILING`, default `POOL_MAX_DEFAULT`. Public.
    pub database_pool_max: u32,
    /// JWKS endpoint that verifies browser Supabase Auth JWTs; defaults from SUPABASE_URL.
    pub supabase_jwks_url: String,
    /// Supabase's HS256 sign-in secret, if set: the one key that holds if every elliptic curve and RSA
    /// breaks (#5714, #5724). At least `MIN_JWT_SECRET_LENGTH` characters.
    pub supabase_jwt_secret: Option<String>,
    /// Server-side pepper for the HMAC of client addresses and of a spend's body (§9.4, R2124000). Server-only,
    /// secret.
    pub code_pepper: String,
    pub port: u16,
    /// Allowed browser origins for CORS and WebSocket `Origin` checks.
    pub public_origins: Vec<String>,
    pub node_env: NodeEnv,
    /// BUILD M8's E2E=1 test-server mode (fixture accounts, seeded games). Must be false in prod.
    pub e2e: bool,
    /// Always the catalog version compiled into this binary (`jackioh_cards::catalog_version()`,
    /// SURFACE §11.3), which `release` stamps on `public.cards` and the client must send (§9.4);
    /// `CATALOG_VERSION` in the environment cannot change it.
    pub catalog_version: String,
    /// SPEC §11 R190: how many `X-Forwarded-For` entries, counted from the right, this deployment's own
    /// proxies wrote: 0 to `MAX_TRUSTED_PROXY_HOPS`, default `DEFAULT_TRUSTED_PROXY_HOPS`; 0 ignores the
    /// header and keys every request on the socket's peer address.
    pub trusted_proxy_hops: usize,
    /// `DEPLOYED_COMMIT`: the commit this build runs, the full sha `wrangler deploy` hands the Worker
    /// (`--var DEPLOYED_COMMIT:<sha>`) and the Worker the container (apps/edge/src/routing.ts); `None`
    /// elsewhere. `GET /api/catalog`, `/healthz` and `/readyz` send it as `x-deployed-commit`: the
    /// Worker restarts a container whose `/healthz` names another commit than its own, and the deploy
    /// workflows' live checks wait for `/api/catalog` to name the deployed one, which the catalog
    /// version cannot show when a push leaves the catalog as it was. Only a hex string is kept, since
    /// it is echoed into a header.
    pub deployed_commit: Option<String>,
    /// R1453: `LADDER_BOTS=on` seats a ladder bot in a ranked match (for Conquest, a series, R641000)
    /// whose ticket waited past its fallback time with no person to pair, and keeps the bot pool
    /// (R1454). Off unless `on`, since the bots decide in this process (SPEC §9.12) and want a host
    /// with room for the AI's search.
    pub ladder_bots: bool,
    /// R9249050: `BATTLEGROUNDS=on`.
    pub battlegrounds: bool,
    /// R10417000: `GUEST_PLAY=on` opens device accounts.
    pub guest_play: bool,
    /// R10417002: `TURNSTILE_SITE_KEY`, the widget's public key.
    pub turnstile_site_key: Option<String>,
    /// R10417002: `TURNSTILE_SECRET_KEY`, which checks the widget's tokens. Secret.
    pub turnstile_secret_key: Option<String>,
    /// R10375003: `JLARDS=on`, which opens Jlore Jlards.
    pub jlards: bool,
    /// `CREATE_ISSUES_TOKEN`: a token that may open issues in `github_issues_repo`, with which the
    /// server files a report of a match its own log does not reproduce (`bug_reports.rs`); unset, a
    /// finding is only logged. Secret.
    pub github_issues_token: Option<String>,
    /// `GITHUB_ISSUES_REPO`: the `owner/name` a report is filed in;
    /// unset, `BUG_REPORT_REPO_DEFAULT`.
    pub github_issues_repo: String,
    /// R1300000: `DEV_PROFILE_IDS`, the dev accounts' profile ids (SPEC §14.10), each a canonical
    /// lower-case hyphenated UUID. Empty when unset: no dev accounts.
    pub dev_profile_ids: Vec<String>,
    /// R3074000: `DEV_STRICT`, the dev dashboard's strict mode (SPEC §14.10), on unless set to `off`:
    /// a hand-set rating is then off the public ladder until it is reset (R3074001).
    pub dev_strict: bool,
    /// `ALERT_RESEND_API_KEY`: a Resend key that may send from jackioh.com, with which an alert is
    /// emailed to `alert_emails` (`alerts.rs`); unset, to nobody. Secret.
    pub alert_email_key: Option<String>,
    /// `ALERT_EMAILS`: the addresses an alert is emailed to, comma-separated; an entry that is not an
    /// address is left out with a warning that never prints it. Empty when unset. Private: kept in a
    /// Worker secret, since the repository is public.
    pub alert_emails: Vec<String>,
    /// `PLAYER_RESEND_API_KEY`: a Resend key that may send from jackioh.com, apart from the operators'
    /// alert key, for the daily games' "your move" emails (`daily::notify`); unset, no player is
    /// emailed. Secret.
    pub player_email_key: Option<String>,
    /// `VAPID_PRIVATE_KEY`: the server's RFC 8292 signing key (the raw P-256 scalar, base64url) for the
    /// daily games' Web Push (`daily::webpush`); unset, no push is sent. Secret.
    pub vapid_private_key: Option<String>,
    /// `VAPID_PUBLIC_KEY`: its public half (the raw uncompressed point, base64url), which
    /// `GET /api/daily/settings` gives the browser to subscribe with. Public, but kept with the private
    /// key so the two always match. Unset, no push is sent.
    pub vapid_public_key: Option<String>,
    /// SPEC §11 R8150003: `DEV_TOTALS_URL`, where the site serves its development lanes' statistics files
    /// (`db::stats_files`): an address, or a local directory for a command. Set, the development games'
    /// totals are read from the files and the live games' from the database; unset, the database's are
    /// read whole. Public.
    pub dev_totals_url: Option<String>,
    /// #5717: `ENGINE_SECRET_KEY`, the AES-256 key a game's seed and checkpoints are sealed under in the
    /// database (`seal.rs`, R5717000), and `ENGINE_SECRET_KEYS_OLD`, the keys a rotation still opens with
    /// (R5717001). Required outside `E2E=1`. Secret: `Debug` prints only their ids.
    pub engine_keys: EngineKeys,
}

/// What a hand-written `Debug` prints in place of a secret (R5715000).
pub const REDACTED: &str = "<redacted>";

impl std::fmt::Debug for Env {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Env")
            .field("supabase_url", &self.supabase_url)
            .field("supabase_secret_key", &REDACTED)
            .field("database_url", &REDACTED)
            .field("database_pool_max", &self.database_pool_max)
            .field("supabase_jwks_url", &self.supabase_jwks_url)
            .field(
                "supabase_jwt_secret",
                &self.supabase_jwt_secret.as_ref().map(|_| REDACTED),
            )
            .field("code_pepper", &REDACTED)
            .field("port", &self.port)
            .field("public_origins", &self.public_origins)
            .field("node_env", &self.node_env)
            .field("e2e", &self.e2e)
            .field("catalog_version", &self.catalog_version)
            .field("trusted_proxy_hops", &self.trusted_proxy_hops)
            .field("deployed_commit", &self.deployed_commit)
            .field("ladder_bots", &self.ladder_bots)
            .field("battlegrounds", &self.battlegrounds)
            .field("guest_play", &self.guest_play)
            .field("turnstile_site_key", &self.turnstile_site_key)
            .field(
                "turnstile_secret_key",
                &self.turnstile_secret_key.as_ref().map(|_| REDACTED),
            )
            .field("jlards", &self.jlards)
            .field(
                "github_issues_token",
                &self.github_issues_token.as_ref().map(|_| REDACTED),
            )
            .field("github_issues_repo", &self.github_issues_repo)
            // A dev account's id is its account secret ID (R1300000): only how many are listed.
            .field("dev_profile_ids", &self.dev_profile_ids.len())
            .field("dev_strict", &self.dev_strict)
            .field(
                "alert_email_key",
                &self.alert_email_key.as_ref().map(|_| REDACTED),
            )
            // A person's address: only how many are listed.
            .field("alert_emails", &self.alert_emails.len())
            .field(
                "player_email_key",
                &self.player_email_key.as_ref().map(|_| REDACTED),
            )
            .field(
                "vapid_private_key",
                &self.vapid_private_key.as_ref().map(|_| REDACTED),
            )
            .field("vapid_public_key", &self.vapid_public_key)
            .field("dev_totals_url", &self.dev_totals_url)
            .field("engine_keys", &self.engine_keys)
            .finish()
    }
}

/// Every problem found, not just the first. `Display` puts one per line, each naming the variable,
/// what it is for, and where to obtain it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvError {
    pub problems: Vec<String>,
}

impl std::fmt::Display for EnvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let lines: Vec<String> = self
            .problems
            .iter()
            .map(|problem| format!("  - {problem}"))
            .collect();
        write!(
            f,
            "Invalid server environment — {} problem(s):\n{}",
            self.problems.len(),
            lines.join("\n")
        )
    }
}

impl std::error::Error for EnvError {}

/// The client-visible half of the environment contract (`apps/web`; Vite exposes only `VITE_`-prefixed
/// variables to the browser bundle), listed for documentation only: this module never reads them, and
/// none may carry a secret. `SUPABASE_SECRET_KEY` in particular must never get a `VITE_` alias.
pub const PUBLIC_ENV_VARS: &[&str] = &[
    "VITE_SUPABASE_URL",
    "VITE_SUPABASE_PUBLISHABLE_KEY",
    // R9324005: the Amplify backend the client signs in with, and its publishable key.
    "VITE_AMPLIFY_BACKEND_URL",
    "VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY",
    // R10222005: the Jlore Studios login the client opens, and the domain of its stand-in addresses.
    "VITE_JLORE_LOGIN_URL",
    "VITE_JLORE_ID_DOMAIN",
    "VITE_SERVER_HTTP_URL",
    "VITE_SERVER_WS_URL",
    // The address the bundle is served from, which its canonical links and sitemap name.
    "VITE_SITE_ORIGIN",
    "VITE_CATALOG_VERSION",
    // R666: which OAuth providers the sign-in screen offers, by name only (no client id, no secret).
    "VITE_AUTH_OAUTH_PROVIDERS",
    // R2983000: Google's web client ID for its own button; public, never its client secret.
    "VITE_GOOGLE_CLIENT_ID",
];

/// The server-only half: every variable `load_env` reads. A lint or test can assert this list and
/// `PUBLIC_ENV_VARS` are disjoint and that none of these ever gains a `VITE_` prefix.
pub const SERVER_ONLY_ENV_VARS: &[&str] = &[
    "SUPABASE_URL",
    "SUPABASE_SECRET_KEY",
    "DATABASE_URL",
    COPY_KEEP_ACCOUNTS,
    COPY_SUPABASE_DATA,
    DATABASE_KIND,
    AMPLIFY_DATABASE_URL,
    AMPLIFY_BACKEND_URL,
    AMPLIFY_BACKEND_PUBLISHABLE_KEY,
    AWS_ACCESS_KEY_ID,
    AWS_SECRET_ACCESS_KEY,
    AWS_REGION,
    JLORE_LOGIN_URL,
    JLORE_ID_DOMAIN,
    JLORE_MESSAGE_KEY,
    JLORE_MOVE_PLAYERS,
    "DATABASE_POOL_MAX",
    "SUPABASE_JWKS_URL",
    "SUPABASE_JWT_SECRET",
    "CODE_PEPPER",
    "PORT",
    "PUBLIC_ORIGINS",
    "NODE_ENV",
    "E2E",
    "CATALOG_VERSION",
    "TRUSTED_PROXY_HOPS",
    "DEPLOYED_COMMIT",
    "LADDER_BOTS",
    "BATTLEGROUNDS",
    "JLARDS",
    "GUEST_PLAY",
    TURNSTILE_SITE_KEY,
    TURNSTILE_SECRET_KEY,
    "CREATE_ISSUES_TOKEN",
    "GITHUB_ISSUES_REPO",
    DEV_PROFILE_IDS,
    DEV_STRICT,
    "ALERT_RESEND_API_KEY",
    "ALERT_EMAILS",
    "PLAYER_RESEND_API_KEY",
    "VAPID_PRIVATE_KEY",
    "VAPID_PUBLIC_KEY",
    DEV_TOTALS_URL,
    ENGINE_SECRET_KEY,
    ENGINE_SECRET_KEYS_OLD,
];

pub const TURNSTILE_SITE_KEY: &str = "TURNSTILE_SITE_KEY";
pub const TURNSTILE_SECRET_KEY: &str = "TURNSTILE_SECRET_KEY";
pub const ENGINE_SECRET_KEY: &str = "ENGINE_SECRET_KEY";
/// R8150003: the development lanes' statistics files (`Env::dev_totals_url`).
pub const DEV_TOTALS_URL: &str = "DEV_TOTALS_URL";
pub const ENGINE_SECRET_KEYS_OLD: &str = "ENGINE_SECRET_KEYS_OLD";

const MIN_CODE_PEPPER_LENGTH: usize = 32;
/// #5724: the shortest `SUPABASE_JWT_SECRET` that boots, Supabase's minimum: one token lets an attacker
/// test guesses at the key offline.
const MIN_JWT_SECRET_LENGTH: usize = 32;
const DEFAULT_PORT: u16 = 8787;
const DEFAULT_NODE_ENV: NodeEnv = NodeEnv::Development;

/// Where every secret in this contract comes from, for error messages only — never logged with a value.
const SUPABASE_DASHBOARD_HINT: &str =
    "in the Supabase dashboard under Project Settings > API (or > Data API for newer projects)";

/// JS `String.prototype.trim`: strips JS's WhiteSpace and LineTerminator code points (which differ
/// from Rust's `char::is_whitespace` at U+0085 and U+FEFF).
fn js_trim(value: &str) -> &str {
    value.trim_matches(jackioh_engine::wire::is_js_space)
}

/// JS `JSON.stringify` of a string, for the `(got …)` part of a message.
pub(crate) fn quoted(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| format!("\"{value}\""))
}

/// JS `value.length`: UTF-16 code units.
fn js_length(value: &str) -> usize {
    value.encode_utf16().count()
}

/// JS `Number(text)` for the strings an environment variable can hold: whitespace-trimmed, empty is
/// 0, `0x`/`0o`/`0b` integer literals, `Infinity` with an optional sign, otherwise a decimal literal;
/// anything else is NaN.
pub(crate) fn js_number(text: &str) -> f64 {
    let trimmed = js_trim(text);
    if trimmed.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = trimmed.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |total, c| {
                total * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    match trimmed {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let decimal = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'));
    if !decimal {
        return f64::NAN;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

fn is_non_empty(value: Option<&str>) -> bool {
    value.is_some_and(|text| !js_trim(text).is_empty())
}

/// An `https:` URL, as the WHATWG parser (`reqwest::Url`) reads it.
fn parse_https_url(value: &str) -> Option<reqwest::Url> {
    reqwest::Url::parse(value)
        .ok()
        .filter(|url| url.scheme() == "https")
}

fn parse_port(value: Option<&str>, problems: &mut Vec<String>) -> u16 {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return DEFAULT_PORT;
    };
    let parsed = js_number(raw);
    if parsed.fract() != 0.0 || !parsed.is_finite() || parsed <= 0.0 || parsed > 65535.0 {
        problems.push(format!(
            "PORT: the TCP port the server listens on. Must be an integer between 1 and 65535 (got {}). Optional; defaults to {DEFAULT_PORT} if unset.",
            quoted(raw)
        ));
        return DEFAULT_PORT;
    }
    parsed as u16
}

fn parse_node_env(value: Option<&str>, problems: &mut Vec<String>) -> NodeEnv {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return DEFAULT_NODE_ENV;
    };
    match raw {
        "development" => NodeEnv::Development,
        "test" => NodeEnv::Test,
        "production" => NodeEnv::Production,
        _ => {
            problems.push(format!(
                "NODE_ENV: the deployment environment. Must be one of 'development', 'test' or 'production' (got {}). Optional; defaults to '{DEFAULT_NODE_ENV}'.",
                quoted(raw)
            ));
            DEFAULT_NODE_ENV
        }
    }
}

fn parse_e2e(value: Option<&str>, problems: &mut Vec<String>) -> bool {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return false;
    };
    match raw {
        "1" | "true" => true,
        "0" | "false" => false,
        _ => {
            problems.push(format!(
                "E2E: BUILD M8's test-server flag (fixture accounts, seeded games). Must be one of '1', 'true', '0' or 'false' (got {}). Optional; defaults to false. Set by the e2e test runner, never by a production deploy.",
                quoted(raw)
            ));
            false
        }
    }
}

fn parse_trusted_proxy_hops(value: Option<&str>, problems: &mut Vec<String>) -> usize {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return DEFAULT_TRUSTED_PROXY_HOPS;
    };
    let trimmed = js_trim(raw);
    // A digit string too long for a u64 is far above the bound, as JS's `Number` would read it.
    let digits = !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit());
    let parsed = if digits { trimmed.parse::<u64>().ok() } else { None };
    match parsed {
        Some(hops) if hops <= MAX_TRUSTED_PROXY_HOPS as u64 => hops as usize,
        _ => {
            problems.push(format!(
                "TRUSTED_PROXY_HOPS: how many X-Forwarded-For entries, counted from the right, this deployment's own proxies write (R190; behind the Cloudflare Worker, 1). Must be an integer from 0 to {MAX_TRUSTED_PROXY_HOPS} (got {}). Optional; defaults to {DEFAULT_TRUSTED_PROXY_HOPS}. 0 ignores the header and keys every request on its peer address. The api.forwarded_for log lines report the fewest entries any request carried; this must not be more than that.",
                quoted(raw)
            ));
            DEFAULT_TRUSTED_PROXY_HOPS
        }
    }
}

/// #9580: digits only, as `parse_trusted_proxy_hops` reads them (`parse_port` takes `1e1` and `0x10`).
fn parse_database_pool_max(value: Option<&str>, problems: &mut Vec<String>) -> u32 {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return POOL_MAX_DEFAULT;
    };
    let trimmed = js_trim(raw);
    let digits = trimmed.chars().all(|c| c.is_ascii_digit());
    match digits.then(|| trimmed.parse::<u32>().ok()).flatten() {
        Some(size) if (POOL_MAX_FLOOR..=POOL_MAX_CEILING).contains(&size) => size,
        _ => {
            problems.push(format!(
                "DATABASE_POOL_MAX: the most connections the server's Postgres pool holds. Must be a whole number from {POOL_MAX_FLOOR} to {POOL_MAX_CEILING} (got {}). Optional; defaults to {POOL_MAX_DEFAULT}. The database's pooler has its own limit, and a deploy briefly runs two servers, so twice this must fit under it.",
                quoted(raw)
            ));
            POOL_MAX_DEFAULT
        }
    }
}

fn parse_ladder_bots(value: Option<&str>, problems: &mut Vec<String>) -> bool {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return false;
    };
    match js_trim(raw) {
        "on" => true,
        "off" => false,
        _ => {
            problems.push(format!(
                "LADDER_BOTS: whether a ranked ticket that waits past its fallback time with no one to pair with is seated against a ladder bot (R1453, R641000), which this server plays itself. Must be 'on' or 'off' (got {}). Optional; defaults to 'off'.",
                quoted(raw)
            ));
            false
        }
    }
}

/// R9249050, R10375003: a mode's switch `name`, `on` or `off`; unset or blank is `off`.
fn parse_mode_switch(name: &str, mode: &str, value: Option<&str>, problems: &mut Vec<String>) -> bool {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return false;
    };
    match js_trim(raw) {
        "on" => true,
        "off" => false,
        _ => {
            problems.push(format!(
                "{name}: whether players can open the {mode} mode. Must be 'on' or 'off' (got {}). Optional; defaults to 'off'.",
                quoted(raw)
            ));
            false
        }
    }
}

/// R10417000: unset or blank is `off`.
fn parse_guest_play(value: Option<&str>, problems: &mut Vec<String>) -> bool {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return false;
    };
    match js_trim(raw) {
        "on" => true,
        "off" => false,
        _ => {
            problems.push(format!(
                "GUEST_PLAY: whether a visitor can get a device account without signing up (R10417000). Must be 'on' or 'off' (got {}). Optional; defaults to 'off'.",
                quoted(raw)
            ));
            false
        }
    }
}

/// R3074000: `DEV_STRICT`, `on` or `off`; unset or blank is `on`, so a server nobody configured is
/// as strict as production.
fn parse_dev_strict(value: Option<&str>, problems: &mut Vec<String>) -> bool {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return true;
    };
    match js_trim(raw) {
        "on" => true,
        "off" => false,
        _ => {
            problems.push(format!(
                "{DEV_STRICT}: whether the dev dashboard is strict (SPEC §14.10, R3074000): a hand-set rating is then off the public ladder. Must be 'on' or 'off' (got {}). Optional; defaults to 'on'. Staging sets 'off'.",
                quoted(raw)
            ));
            true
        }
    }
}

/// Unset or blank is none: `CREATE_ISSUES_TOKEN` (unset files no report) and `ALERT_RESEND_API_KEY`
/// (unset emails no alert).
fn parse_optional_secret(value: Option<&str>) -> Option<String> {
    value
        .filter(|text| is_non_empty(Some(text)))
        .map(|raw| js_trim(raw).to_string())
}

/// `ALERT_EMAILS`, comma-separated. An entry with no `@` between two non-empty parts, or holding
/// JavaScript `\s` whitespace (as the Worker's `parseAlertEmails`), is left out, and the warning
/// counts them without printing one.
fn parse_alert_emails(value: Option<&str>) -> Vec<String> {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return Vec::new();
    };
    let entries: Vec<&str> = raw
        .split(',')
        .map(js_trim)
        .filter(|entry| !entry.is_empty())
        .collect();
    let is_address = |entry: &str| {
        !entry.chars().any(jackioh_engine::wire::is_js_space)
            && entry.split_once('@').is_some_and(|(name, domain)| {
                !name.is_empty() && domain.contains('.') && !domain.contains('@')
            })
    };
    let addresses: Vec<String> = entries
        .iter()
        .filter(|entry| is_address(entry))
        .map(|entry| entry.to_string())
        .collect();
    if addresses.len() < entries.len() {
        eprintln!(
            "ALERT_EMAILS: {} of its {} entries are not email addresses and were left out",
            entries.len() - addresses.len(),
            entries.len()
        );
    }
    addresses
}

fn parse_github_issues_repo(value: Option<&str>, problems: &mut Vec<String>) -> String {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return BUG_REPORT_REPO_DEFAULT.to_string();
    };
    let trimmed = js_trim(raw);
    let parts: Vec<&str> = trimmed.split('/').collect();
    let named = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    };
    if parts.len() == 2 && parts.iter().all(|part| named(part)) {
        return trimmed.to_string();
    }
    problems.push(format!(
        "GITHUB_ISSUES_REPO: the owner/name of the GitHub repository the server files a report in when a match's own log does not reproduce it (got {}). Optional; defaults to {BUG_REPORT_REPO_DEFAULT}.",
        quoted(raw)
    ));
    BUG_REPORT_REPO_DEFAULT.to_string()
}

/// R1300000: `DEV_PROFILE_IDS`, comma-separated profile ids, each kept canonical (a lower-case UUID
/// with hyphens, whatever case or form it was written in); blank entries are skipped, and unset or
/// blank lists none. One problem names every entry that is no UUID. `seed-catalog` reads the same
/// variable through here (R1300001).
pub fn parse_dev_profile_ids(value: Option<&str>) -> Result<Vec<String>, String> {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        return Ok(Vec::new());
    };
    let mut ids = Vec::new();
    let mut malformed = Vec::new();
    for entry in raw.split(',').map(js_trim).filter(|entry| !entry.is_empty()) {
        match uuid::Uuid::parse_str(entry) {
            Ok(id) => ids.push(id.hyphenated().to_string()),
            Err(_) => malformed.push(quoted(entry)),
        }
    }
    if !malformed.is_empty() {
        return Err(format!(
            "{DEV_PROFILE_IDS}: the comma-separated profile ids of the dev accounts (SPEC §14.10), each a profile id (a UUID, as the account page's \"Reveal\" under \"Sign-in & security\" shows it) (got {}). Optional; unset means no dev accounts.",
            malformed.join(", ")
        ));
    }
    Ok(ids)
}

/// Never a problem: anything that is not a git SHA is simply not reported.
fn parse_deployed_commit(value: Option<&str>) -> Option<String> {
    let trimmed = js_trim(value?).to_lowercase();
    let length = trimmed.len();
    let hex = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    ((7..=64).contains(&length) && hex).then_some(trimmed)
}

fn parse_public_origins(value: Option<&str>, problems: &mut Vec<String>) -> Vec<String> {
    let Some(raw) = value.filter(|text| is_non_empty(Some(text))) else {
        problems.push(
            "PUBLIC_ORIGINS: comma-separated browser origins allowed for CORS and the WebSocket Origin check (e.g. https://app.example.com,https://staging.example.com). Set by you for this deployment; there is no dashboard value to copy."
                .to_string(),
        );
        return Vec::new();
    };
    raw.split(',')
        .map(js_trim)
        .filter(|origin| !origin.is_empty())
        .map(str::to_string)
        .collect()
}

fn engine_key(name: &str, raw: &str) -> Result<EngineKey, String> {
    STANDARD
        .decode(js_trim(raw))
        .ok()
        .and_then(|bytes| EngineKey::try_from(bytes.as_slice()).ok())
        .ok_or_else(|| {
            format!(
                "{name}: must be {ENGINE_KEY_BYTES} random bytes in base64, as `openssl rand -base64 {ENGINE_KEY_BYTES}` prints them (got a value of length {}, which is not).",
                js_length(raw)
            )
        })
}

/// #5717: `ENGINE_SECRET_KEY` (unset or blank is none) and `ENGINE_SECRET_KEYS_OLD`, comma-separated. The
/// server, `migrate` and the CLIs read them through here; whether a missing key is a problem is theirs.
pub fn parse_engine_keys(current: Option<&str>, old: Option<&str>) -> Result<EngineKeys, Vec<String>> {
    let mut problems = Vec::new();
    let current = current.filter(|raw| is_non_empty(Some(raw))).and_then(|raw| {
        engine_key(ENGINE_SECRET_KEY, raw)
            .map_err(|problem| problems.push(problem))
            .ok()
    });
    let old: Vec<EngineKey> = old
        .unwrap_or("")
        .split(',')
        .map(js_trim)
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            engine_key(ENGINE_SECRET_KEYS_OLD, entry)
                .map_err(|problem| problems.push(problem))
                .ok()
        })
        .collect();
    if !problems.is_empty() {
        return Err(problems);
    }
    EngineKeys::new(current, old).map_err(|problem| vec![problem])
}

/// R5717000: why a server outside `E2E=1` refuses to start without `ENGINE_SECRET_KEY`.
pub fn engine_key_required() -> EnvError {
    EnvError {
        problems: vec![format!(
            "{ENGINE_SECRET_KEY}: the AES-256 key every game's seed and checkpoint is sealed under in the database (#5717), {ENGINE_KEY_BYTES} random bytes in base64 (`openssl rand -base64 {ENGINE_KEY_BYTES}`). Required unless E2E=1. A Worker secret, different on staging and production, with an offline copy: without it no game in progress can resume (docs/deploy-cloudflare.md, section 4)."
        )],
    }
}

/// Validates and types the process environment (SPEC §9.1, §9.4, §9.5), pure in `source` so a test
/// need not touch the process environment. Any problems come back as one `EnvError` listing them all.
pub fn load_env(source: &IndexMap<String, String>) -> Result<Env, EnvError> {
    let read = |name: &str| source.get(name).map(String::as_str);
    let mut problems: Vec<String> = Vec::new();

    let supabase_url_raw = read("SUPABASE_URL");
    let mut supabase_url = String::new();
    match supabase_url_raw {
        Some(raw) if is_non_empty(Some(raw)) => {
            if parse_https_url(raw).is_none() {
                problems.push(format!(
                    "SUPABASE_URL: must be a valid https URL (e.g. https://<ref>.supabase.co) (got {}). Find it {SUPABASE_DASHBOARD_HINT}.",
                    quoted(raw)
                ));
            } else {
                supabase_url = raw.to_string();
            }
        }
        _ => problems.push(format!(
            "SUPABASE_URL: the project URL (e.g. https://<ref>.supabase.co), used to reach the Data API and to derive the default JWKS URL. Find it {SUPABASE_DASHBOARD_HINT}."
        )),
    }

    let secret_key_raw = read("SUPABASE_SECRET_KEY");
    if !is_non_empty(secret_key_raw) {
        problems.push(format!(
            "SUPABASE_SECRET_KEY: the secret API key (sb_secret_...), which maps to the Postgres service_role and bypasses every RLS policy — SPEC §9.1 relies on this so the server is the only writer of collection, loadouts and matches. A legacy service_role JWT is accepted as a deprecated fallback. Find it {SUPABASE_DASHBOARD_HINT}, in the 'Secret keys' (or legacy 'service_role') section. Never expose this to a client bundle."
        ));
    }

    let database_url_raw = kind::database_url(read);
    if !is_non_empty(database_url_raw) {
        problems.push(format!(
            "DATABASE_URL: a direct Postgres connection string, used for the transactional work the Data API cannot express — an account's activation (§9.4), saveLoadout's all-or-nothing write (§9.4) and the atomic matchmaking ticket claim (§9.5). Find it {SUPABASE_DASHBOARD_HINT}, under Project Settings > Database > Connection string (use the pooled/transaction connection string for a serverless deployment)."
        ));
    }

    // #9323: read by `db::kind::current`, and refused here before anything runs on a guess.
    match DatabaseKind::parse(read(DATABASE_KIND)) {
        Err(problem) => problems.push(problem),
        Ok(DatabaseKind::Supabase) => {}
        Ok(DatabaseKind::Amplify) => {
            let read = |name: &str| source.get(name).cloned();
            problems.extend(Signer::from_env(read).err().unwrap_or_default());
            problems.extend(Backend::from_env(read).err().unwrap_or_default());
            problems.extend(Login::from_env(read).err().unwrap_or_default());
        }
    }

    let jwks_url_raw = read("SUPABASE_JWKS_URL");
    let mut supabase_jwks_url = String::new();
    match jwks_url_raw {
        Some(raw) if is_non_empty(Some(raw)) => {
            if parse_https_url(raw).is_none() {
                problems.push(format!(
                    "SUPABASE_JWKS_URL: optional, but if set must be a valid https URL (got {}). Defaults to '${{SUPABASE_URL}}/auth/v1/.well-known/jwks.json' when unset.",
                    quoted(raw)
                ));
            } else {
                supabase_jwks_url = raw.to_string();
            }
        }
        _ => {
            if !supabase_url.is_empty() {
                // Asymmetric verification (RS256/ES256) against this JWKS is the supported path for
                // checking a browser's Supabase Auth JWT; only the verified `sub` is trusted as the
                // profile id. A JWKS response must never be cached longer than Supabase's own
                // 10-minute edge cache, or a just-rotated key would still verify old, revoked tokens.
                supabase_jwks_url = format!("{supabase_url}/auth/v1/.well-known/jwks.json");
            }
            // else: SUPABASE_URL itself already failed above; that problem is reported once, not twice.
        }
    }

    let jwt_secret_raw = read("SUPABASE_JWT_SECRET");
    // Optional; set, it verifies HS256 tokens (preferred, #5724: see `Env`). Whoever holds it can mint
    // any profile id, so it is a Worker secret only, and a short one is refused.
    let supabase_jwt_secret = jwt_secret_raw
        .filter(|raw| is_non_empty(Some(raw)))
        .map(str::to_string);
    if let Some(secret) = &supabase_jwt_secret
        && js_length(secret) < MIN_JWT_SECRET_LENGTH
    {
        problems.push(format!(
            "SUPABASE_JWT_SECRET: must be at least {MIN_JWT_SECRET_LENGTH} characters long, since an HMAC key is only as strong as its length (got a value of length {}). Use the project's JWT secret from the Supabase dashboard (Project Settings, JWT Keys).",
            js_length(secret)
        ));
    }

    let code_pepper_raw = read("CODE_PEPPER");
    let mut code_pepper = String::new();
    match code_pepper_raw {
        Some(raw) if is_non_empty(Some(raw)) => {
            if js_length(raw) < MIN_CODE_PEPPER_LENGTH {
                problems.push(format!(
                    "CODE_PEPPER: must be at least {MIN_CODE_PEPPER_LENGTH} characters long so a weak pepper fails at boot, not in production (got a value of length {}). Generate one with e.g. `openssl rand -base64 48`.",
                    js_length(raw)
                ));
            } else {
                code_pepper = raw.to_string();
            }
        }
        _ => problems.push(format!(
            "CODE_PEPPER: the server-side pepper for the HMAC that turns an IP address into account_activations.ip_hash (§9.8) and a spend's body into its idempotency key's hash (R2124000). Must be at least {MIN_CODE_PEPPER_LENGTH} characters of random data (e.g. `openssl rand -base64 48`). This is not a Supabase dashboard value — generate and store it yourself as a deployment secret."
        )),
    }

    let database_pool_max = parse_database_pool_max(read("DATABASE_POOL_MAX"), &mut problems);
    let port = parse_port(read("PORT"), &mut problems);
    let node_env = parse_node_env(read("NODE_ENV"), &mut problems);
    let e2e = parse_e2e(read("E2E"), &mut problems);
    let public_origins = parse_public_origins(read("PUBLIC_ORIGINS"), &mut problems);
    let trusted_proxy_hops = parse_trusted_proxy_hops(read("TRUSTED_PROXY_HOPS"), &mut problems);
    let ladder_bots = parse_ladder_bots(read("LADDER_BOTS"), &mut problems);
    let battlegrounds = parse_mode_switch(
        "BATTLEGROUNDS",
        "Battlegrounds",
        read("BATTLEGROUNDS"),
        &mut problems,
    );
    let jlards = parse_mode_switch("JLARDS", "Jlore Jlards", read("JLARDS"), &mut problems);
    let guest_play = parse_guest_play(read("GUEST_PLAY"), &mut problems);
    // R10417002: never a problem, since a missing one closes sign-up and device accounts and nothing else (R10423001).
    let turnstile_site_key = parse_optional_secret(read(TURNSTILE_SITE_KEY));
    let turnstile_secret_key = parse_optional_secret(read(TURNSTILE_SECRET_KEY));
    let github_issues_token = parse_optional_secret(read("CREATE_ISSUES_TOKEN"));
    let github_issues_repo = parse_github_issues_repo(read("GITHUB_ISSUES_REPO"), &mut problems);
    let dev_profile_ids = parse_dev_profile_ids(read(DEV_PROFILE_IDS)).unwrap_or_else(|problem| {
        problems.push(problem);
        Vec::new()
    });
    let dev_strict = parse_dev_strict(read(DEV_STRICT), &mut problems);
    // Optional, and never a problem: a secret put by hand restarts the Worker's container, so a boot
    // refused over an alert setting would take the site down between two puts.
    let alert_email_key = parse_optional_secret(read("ALERT_RESEND_API_KEY"));
    let alert_emails = parse_alert_emails(read("ALERT_EMAILS"));
    // Optional too, for the same reason: with any unset, its channel is off.
    let player_email_key = parse_optional_secret(read("PLAYER_RESEND_API_KEY"));
    let vapid_private_key = parse_optional_secret(read("VAPID_PRIVATE_KEY"));
    let vapid_public_key = parse_optional_secret(read("VAPID_PUBLIC_KEY"));
    // Optional and never a problem: unset, the database's totals are read whole.
    let dev_totals_url = parse_optional_secret(read(DEV_TOTALS_URL));

    // R5717000: required by the server outside E2E (`app::load_server_env`), not by every CLI.
    let engine_keys = match parse_engine_keys(read(ENGINE_SECRET_KEY), read(ENGINE_SECRET_KEYS_OLD)) {
        Ok(keys) => keys,
        Err(found) => {
            problems.extend(found);
            EngineKeys::default()
        }
    };

    if e2e && node_env == NodeEnv::Production {
        problems.push(
            "E2E: must not be set together with NODE_ENV=production — BUILD M8's fixture accounts and seeded games must never be reachable in a production deployment."
                .to_string(),
        );
    }

    // SURFACE §11.3: this build serves its compiled-in catalog whatever the environment says. A
    // `CATALOG_VERSION` naming another was kept by a host from an older deploy (the Worker passes none,
    // apps/edge/src/routing.ts): reported and ignored, so a card patch ships with no hand edit.
    let catalog_version = jackioh_cards::catalog_version().to_string();
    if let Some(raw) = read("CATALOG_VERSION").filter(|raw| is_non_empty(Some(raw)))
        && raw != catalog_version
    {
        eprintln!("{}", stale_catalog_version_warning(raw));
    }

    if !problems.is_empty() {
        return Err(EnvError { problems });
    }

    Ok(Env {
        supabase_url,
        supabase_secret_key: secret_key_raw.unwrap_or("").to_string(),
        database_url: database_url_raw.unwrap_or("").to_string(),
        database_pool_max,
        supabase_jwks_url,
        supabase_jwt_secret,
        code_pepper,
        port,
        public_origins,
        node_env,
        e2e,
        catalog_version,
        trusted_proxy_hops,
        deployed_commit: parse_deployed_commit(read("DEPLOYED_COMMIT")),
        ladder_bots,
        battlegrounds,
        guest_play,
        turnstile_site_key,
        turnstile_secret_key,
        jlards,
        github_issues_token,
        github_issues_repo,
        dev_profile_ids,
        dev_strict,
        alert_email_key,
        alert_emails,
        player_email_key,
        vapid_private_key,
        vapid_public_key,
        dev_totals_url,
        engine_keys,
    })
}

/// What the server and `seed-catalog` print when `CATALOG_VERSION` names another catalog than the
/// compiled-in one, which both serve and seed regardless.
pub fn stale_catalog_version_warning(configured: &str) -> String {
    let compiled = jackioh_cards::catalog_version();
    format!(
        "CATALOG_VERSION is {}, but this build's catalog is {} (the newest patch in crates/cards/patches/patches.json): serving and seeding {compiled}, and ignoring the environment's value. Set it to {compiled}, or unset it, to silence this.",
        quoted(configured),
        quoted(compiled)
    )
}
