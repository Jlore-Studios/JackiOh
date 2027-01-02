//! BUILD M8's `E2E=1` test server: the fixture accounts and R144's reseed, at boot and on
//! `POST /api/e2e/reseed`; `crate::auth::E2eAuth` (SURFACE §11.1), built from `E2E_ACCOUNTS`, honors the
//! fixture tokens. `e2e-p1` to `e2e-p4` are active and own every card (an activation grants only the
//! starter cards, R1310000; spec 55, R3731000), `e2e-pending` is pending, `e2e-new` is too and owes the age
//! check and the terms (R10423000), and R1310004's `e2e-econ` is a dev account in end-to-end mode alone
//! ([`is_e2e_dev`]).
//!
//! SPEC §11 R144: the reseed makes a spec that activates a pending account repeatable
//! with no restart. The values are a contract with `e2e/support/config.ts`. Nothing here is reachable in
//! production: `app.rs` builds it only under `env.e2e`, and `env.rs` refuses `E2E` with
//! `NODE_ENV=production`:
//! ```text
//! "E2E: must not be set together with NODE_ENV=production — BUILD M8's fixture accounts and
//!  seeded games must never be reachable in a production deployment."
//! ```

use std::sync::Arc;

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::json;

use crate::api::collection::grant_entire_catalog;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, log_info, now_ms, ok_of};
use crate::app::App;
use crate::config::{MIN_ACCOUNT_AGE_YEARS, RATING_START, TERMS_VERSION};
use crate::db::store::{Db, ProfileCreateInput, ProfileStatus, TermsSource};

// ---- Fixture accounts (`e2e/support/config.ts`, `accounts`) ----

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum E2EAccountStatus {
    Pending,
    Active,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct E2EAccount {
    pub user_id: &'static str,
    pub email: &'static str,
    pub password: &'static str,
    pub token: &'static str,
    pub status: E2EAccountStatus,
    pub username: &'static str,
    /// R1310004: whether the server counts the account as a dev account (§14.10) in end-to-end mode, as
    /// `DEV_PROFILE_IDS` would (profile ids are drawn afresh at every reseed).
    pub dev: bool,
    /// Whether it still owes the age check and the terms (R757000, R757001), as a sign-up through Google does.
    pub owes_consent: bool,
}

/// R5715000: never prints the password.
impl std::fmt::Debug for E2EAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("E2EAccount")
            .field("user_id", &self.user_id)
            .field("email", &self.email)
            .field("password", &crate::env::REDACTED)
            .field("token", &self.token)
            .field("status", &self.status)
            .field("username", &self.username)
            .field("dev", &self.dev)
            .field("owes_consent", &self.owes_consent)
            .finish()
    }
}

/// §9.4 makes a verified email a precondition of becoming active, so every fixture is verified; `profiles.status` tells them apart.
pub const E2E_ACCOUNTS: &[E2EAccount] = &[
    E2EAccount {
        user_id: "e2e-p1",
        email: "e2e-p1@jackioh.test",
        password: "e2e-p1-password",
        token: "e2e-token-p1",
        status: E2EAccountStatus::Active,
        username: "e2e_p1",
        dev: false,
        owes_consent: false,
    },
    E2EAccount {
        user_id: "e2e-p2",
        email: "e2e-p2@jackioh.test",
        password: "e2e-p2-password",
        token: "e2e-token-p2",
        status: E2EAccountStatus::Active,
        username: "e2e_p2",
        dev: false,
        owes_consent: false,
    },
    E2EAccount {
        user_id: "e2e-p3",
        email: "e2e-p3@jackioh.test",
        password: "e2e-p3-password",
        token: "e2e-token-p3",
        status: E2EAccountStatus::Active,
        username: "e2e_p3",
        dev: false,
        owes_consent: false,
    },
    E2EAccount {
        user_id: "e2e-p4",
        email: "e2e-p4@jackioh.test",
        password: "e2e-p4-password",
        token: "e2e-token-p4",
        status: E2EAccountStatus::Active,
        username: "e2e_p4",
        dev: false,
        owes_consent: false,
    },
    E2EAccount {
        user_id: "e2e-pending",
        email: "e2e-pending@jackioh.test",
        password: "e2e-pending-password",
        token: "e2e-token-pending",
        status: E2EAccountStatus::Pending,
        username: "e2e_pending",
        dev: false,
        owes_consent: false,
    },
    // R10423000: signs up in spec 10.
    E2EAccount {
        user_id: "e2e-new",
        email: "e2e-new@jackioh.test",
        password: "e2e-new-password",
        token: "e2e-token-new",
        status: E2EAccountStatus::Pending,
        username: "e2e_new",
        dev: false,
        owes_consent: true,
    },
    // R1310004: the economy loop's (spec 45): the starting rewards (R1310000), the dev tools (R1310003).
    E2EAccount {
        user_id: "e2e-econ",
        email: "e2e-econ@jackioh.test",
        password: "e2e-econ-password",
        token: "e2e-token-econ",
        status: E2EAccountStatus::Pending,
        username: "e2e_econ",
        dev: true,
        owes_consent: false,
    },
];

/// R1310004: whether `user_id` is a fixture the end-to-end server counts as a dev account;
/// `api::dev::is_dev` asks only when `env.e2e` is set, which `env.rs` refuses in production.
pub fn is_e2e_dev(user_id: &str) -> bool {
    E2E_ACCOUNTS
        .iter()
        .any(|account| account.dev && account.user_id == user_id)
}

// ---- The fixture Turnstile check (`e2e/support/config.ts`) ----

/// What `GET /api/account/activation` names as the widget's key in end-to-end mode.
pub const E2E_TURNSTILE_SITE_KEY: &str = "e2e-turnstile-site";
/// The one token `turnstile::Checker::Fixture` passes, which the specs' stand-in for Cloudflare's script hands out.
pub const E2E_TURNSTILE_TOKEN: &str = "e2e-turnstile-pass";

// ---- R144: the reseed ----

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct E2ESeedSummary {
    pub profiles: IndexMap<String, String>,
    pub granted_cards: usize,
}

/// R144 with the contract's fixtures: what `app.rs` runs at boot under `E2E=1` (and `post_reseed`), before
/// the port opens, so no request lands on half a fixture set.
pub async fn seed_e2e_fixtures(app: &App) -> Result<E2ESeedSummary, ApiError> {
    seed_e2e_fixtures_with(app, E2E_ACCOUNTS).await
}

/// R144. Wipes every row and rewrites the fixtures, so running it twice leaves what once does. Accounts are
/// created `pending` and flipped with `profiles_set_status`, where the in-memory store carries R111's
/// trigger, so an active fixture holds a starter grant (R1310000); R1310004 grants the rest.
pub async fn seed_e2e_fixtures_with(app: &App, accounts: &[E2EAccount]) -> Result<E2ESeedSummary, ApiError> {
    let now = now_ms();

    let Db::Fake(store) = &app.db else {
        return Err(ApiError::internal(
            "R144's reseed needs the in-memory store; this server holds Postgres",
        ));
    };
    store.lock().await.reset();
    // R144, R3210000: every presence row goes too, so the router's touch writes again at once; else an
    // account heard just before the reseed reads offline and a challenge to it is 409 `offline` (spec 57).
    app.social.presence.clear();
    // R10801000: as does a kept Battlegrounds board.
    app.battlegrounds_boards.forget();
    // R1523000: the wipe took the seat epoch and every seat, so the ledger boots again.
    crate::seats::boot(app).await?;

    let mut profiles: IndexMap<String, String> = IndexMap::new();
    let mut granted_cards = 0;
    for account in accounts {
        let mut tx = app.db.begin(None).await?;
        let profile = tx
            .profiles_create(&ProfileCreateInput {
                user_id: account.user_id.to_string(),
                email: account.email.to_string(),
                rating: RATING_START,
                at: now,
            })
            .await?;
        if account.status == E2EAccountStatus::Active {
            tx.profiles_set_status(&profile.id, ProfileStatus::Active).await?;
        }
        // R757000, R757001: signed up through the age screen and the terms box.
        if !account.owes_consent {
            tx.consent_record_age(&profile.id, MIN_ACCOUNT_AGE_YEARS, now)
                .await?;
            tx.consent_record_terms(&profile.id, TERMS_VERSION, TermsSource::Signup, now)
                .await?;
        }
        tx.commit().await?;
        // R1435: a fixed name.
        store.lock().await.name_fixture(&profile.id, account.username);
        if account.status == E2EAccountStatus::Active {
            // R1310004: every card, past the starter cards.
            grant_entire_catalog(app, &profile.id, None).await?;
            granted_cards = store.lock().await.grants_for(&profile.id).len();
        }
        profiles.insert(account.user_id.to_string(), profile.id.clone());
    }

    log_info(
        "e2e.fixtures.seeded",
        json!({
            "profiles": profiles,
            "grantedCards": granted_cards,
        }),
    );

    Ok(E2ESeedSummary {
        profiles,
        granted_cards,
    })
}

// ---- R144: the reseed on demand ----

pub const E2E_RESEED_PATH: &str = "/api/e2e/reseed";

/// `POST /api/e2e/reseed` (`AuthLevel::None`): R144's reseed on demand, answering the `E2ESeedSummary`.
/// Outside end-to-end mode it answers as `api::http::dispatch` does for a path nobody serves, so a
/// production server neither runs it nor shows it exists. It wipes every row: specs run one at a time.
pub async fn post_reseed(app: &Arc<App>, _req: Req) -> ApiResult {
    if !app.env.e2e {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"));
    }
    ok_of(&seed_e2e_fixtures(app).await?)
}

pub const E2E_RATE_LIMITS_RESET_PATH: &str = "/api/e2e/rate-limits/reset";

/// R7887000: empties `app.limiter` before each e2e spec file; 404 outside end-to-end mode.
pub async fn post_reset_rate_limits(app: &Arc<App>, _req: Req) -> ApiResult {
    if !app.env.e2e {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"));
    }
    let cleared = app.limiter.clear();
    log_info("e2e.rate_limits.reset", json!({ "cleared": cleared }));
    ok_of(&json!({ "cleared": cleared }))
}

pub const E2E_DAILY_CLOCK_PATH: &str = "/api/e2e/daily-clock";

/// `POST /api/e2e/daily-clock` `{offsetMs}` (`AuthLevel::None`, #3727): the daily games' clock reads
/// `offsetMs` ahead of the server's (0 resets), so spec 53 can watch a move run out (R3727000). Outside
/// end-to-end mode it answers as a path nobody serves, as the reseed does.
pub async fn post_daily_clock(app: &Arc<App>, req: Req) -> ApiResult {
    if !app.env.e2e {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"));
    }
    let offset_ms = req
        .body
        .get("offsetMs")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| ApiError::new(ApiErrorCode::BadRequest, "\"offsetMs\" must be a whole number"))?;
    app.daily.set_offset(offset_ms);
    ok_of(&serde_json::json!({ "offsetMs": offset_ms }))
}
