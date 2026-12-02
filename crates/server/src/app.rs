//! The composition root (SURFACE §11.2): the only file that knows about the host, the framework and
//! the driver. Everything below it depends on `App`, so this is where the abstract runtime becomes a
//! concrete one: Supabase Auth, Postgres, axum for HTTP and the WebSocket on one port, the real engine.
//!
//! Nothing here decides a rule or states a constant: every number is `crate::config`'s (R79).
//!
//! BUILD M8's `E2E=1` mode is chosen here and nowhere else. When `env.e2e` is true this file binds
//! the in-memory store of `db/fake.rs` and the fixture provider of `auth.rs` (`E2eAuth`), and runs
//! R144's reseed before the port opens; the route table is the same. `env.rs` refuses `E2E` together
//! with `NODE_ENV=production`, so none of it is reachable in a production deployment.

use std::future::Future;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::anyhow;
use axum::Router;
use axum::extract::Request;
use axum::response::Response;
use indexmap::IndexMap;
use tokio::task::JoinHandle;

use crate::actor;
use crate::api;
use crate::api::cors::{CorsOptions, VITE_DEV_ORIGINS};
use crate::api::http::{ApiResult, AuthLevel, Req};
use crate::auth::{Auth, E2eAuth, SupabaseAuth, SupabaseAuthInput};
use crate::db;
use crate::env::{self, Env};
use crate::loops;

/// The server: every port bound exactly once (SURFACE §11.2). What it keeps in memory is one per app,
/// so a fresh app starts empty and one test's floods, offers or seats never leak into another's.
pub struct App {
    pub env: Env,
    pub db: db::store::Db,
    pub auth: Auth,
    /// The live match actors. Queue, rooms and series start matches through it while the actor
    /// inside it reduces them.
    pub matches: actor::registry::Registry,
    /// §9.8's per-account rate limit at the API (R109, R157).
    pub limiter: api::http::RateLimiter,
    /// SPEC §11 R2478000: the profile id each verified auth user was last resolved to, which refuses
    /// an account whose R109 budget is spent before the store is read.
    pub known_profiles: api::http::KnownProfiles,
    /// #3826: each route's run of internal errors (`api::http::RouteHealth`), which raises
    /// `api.route.failing`.
    pub route_health: api::http::RouteHealth,
    /// R1443: sign-ins by username, counted per address and, apart, per username.
    pub sign_in_limiter: api::http::RateLimiter,
    /// R4008000: the wrong room, co-op room and lobby codes each account and address has tried.
    pub code_guesses: api::guesses::CodeGuesses,
    /// The catalog this build ships, its version and the deployed commit.
    pub catalog: api::catalog::Catalog,
    /// The operator's redemption pause, as this process mirrors it (§9.4, R4131000).
    pub redemption_pause: Mutex<api::codes::PauseState>,
    /// R768: the opened replays and the replay routes' own allowance.
    pub replays: api::replays::Replays,
    /// SPEC §11 R978000: the public card statistics' computed per-patch reports and R1583000's play
    /// rates.
    pub card_stats: api::stats::KeptReports,
    /// SPEC §11 R897000: when each queued profile was last heard from.
    pub queue_presence: api::queue::QueuePresence,
    /// SPEC §11 R1996000: the queue readout last counted, kept for `QUEUE_READOUT_CACHE_TTL_SECONDS`.
    pub queue_readout: api::queue::KeptReadout,
    /// SPEC §11 R672: the rematch offers in memory (`api::rematch`).
    pub rematch_offers: api::rematch::RematchOffers,
    /// SPEC §11 R2092000: the co-op Play again offers in memory (`duos::again`).
    pub duos_again_offers: crate::duos::again::DuosAgainOffers,
    /// SPEC §11 R1523000: the seat ledger, the one game each profile holds (`seats`); `serve` boots it
    /// before the port opens.
    pub seats: crate::seats::Seats,
    // Social: friends, presence, challenges, chat (#937, #938, #941)
    /// SPEC S7: the friend requests' and chat's own allowances (B43, B53).
    pub social: crate::social::Social,
    /// #3619: the allowances of `POST /api/client-errors`, per address and per account.
    pub client_errors: api::client_errors::ClientErrors,
    /// #1035: the setup of the blocking job a whole-log fold runs in (`actor::engine::off_runtime`):
    /// `actor::engine::registered_thread` here; a test's carries its thread's cards over.
    pub engine_thread: actor::engine::EngineThread,
    /// A match its own log does not reproduce, logged and filed for the night bot
    /// (`bug_reports.rs`): GitHub with `CREATE_ISSUES_TOKEN`, a record in a test's app.
    pub bug_reports: crate::bug_reports::BugReports,
    /// SPEC §11 R1935000: the daily super run's last runs, read from GitHub for `/stats` and kept
    /// (`api::ci_runs`); a test's app answers what the test gives it.
    pub ci_runs: api::ci_runs::CiRuns,
    /// §14.12: whether the economy pays out, `config::ECONOMY_LIVE` at boot, on since the economy
    /// went live (R1310000). A field so a test can turn it off; nothing else sets it.
    pub economy_live: bool,
    /// §14.8, #1303: the permits of the practice claims being verified at once,
    /// `PRACTICE_VERIFY_CONCURRENCY` of them (`api::practice`).
    pub practice_verifications: tokio::sync::Semaphore,
    /// SPEC §11 R2422000: how many practice claims are settling now (`api::practice`), so the
    /// shutdown drain waits for every one before it closes the store.
    pub practice_settles: tokio::sync::watch::Sender<usize>,
    /// SPEC §11 R5296000: how many rematch creates and lobby Starts run now on a task of their own
    /// ([`spawn_start`]), so the shutdown drain waits for every one before it closes the store.
    pub starts_running: tokio::sync::watch::Sender<usize>,
    /// SPEC §11 R3500001: the seeds whose settle runs now in this process (`api::practice`), so the
    /// retention sweep never folds a claim a live settle still works on.
    pub practice_settling: Mutex<std::collections::BTreeSet<String>>,
    /// SPEC §11 R2378000: each account's spends, one running and the rest waiting their turn
    /// (`economy::spend_slots`).
    pub spends: crate::economy::spend_slots::SpendSlots,
    /// SPEC §14.13, R2875000: the news entries this build ships (`news.json`, checked at boot by
    /// `economy::news::parse`), oldest first. A field so a test can post its own.
    pub news: Vec<crate::economy::news::NewsEntry>,
    /// SPEC §9.13 (#3727): the daily games' mail and push channels, each `None` while its keys are
    /// unset, and the e2e mode's clock offset (`daily::DailyState`).
    pub daily: crate::daily::DailyState,
}

// The clock

/// Epoch milliseconds, anchored once to the wall clock and advanced by tokio's, so a test's
/// `tokio::time::pause()` and `advance()` move every deadline the server reads. The anchor is a `std`
/// instant, the same in every runtime: anchoring on the first caller's tokio instant would freeze
/// every other runtime's reading at that caller's paused clock.
pub fn now_ms() -> i64 {
    static ANCHOR: OnceLock<(std::time::Instant, i64)> = OnceLock::new();
    let (at, epoch_ms) = *ANCHOR.get_or_init(|| {
        let wall = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_millis() as i64)
            .unwrap_or(0);
        (std::time::Instant::now(), wall)
    });
    reading_at(at, epoch_ms, tokio::time::Instant::now().into_std())
}

/// `now_ms`'s reading at `now` for its anchor, `at` reading `epoch_ms`. `now` comes before `at` only
/// on a test's paused clock, paused before the anchor was taken.
fn reading_at(at: std::time::Instant, epoch_ms: i64, now: std::time::Instant) -> i64 {
    let nanos: i128 = match now.checked_duration_since(at) {
        Some(after) => after.as_nanos() as i128,
        None => -(at.duration_since(now).as_nanos() as i128),
    };
    // Floored on both sides of the anchor, so a clock moved by `n` ms always reads `n` ms later.
    epoch_ms + nanos.div_euclid(1_000_000) as i64
}

// BUILD M8's `E2E=1` mode

/// Not in SPEC: placeholders so `E2E=1 jackioh-server` (`e2e/README.md`) boots with no `.env`, each
/// filled in ONLY when the variable is unset; `env.rs` validates the whole contract whatever the mode.
/// `CATALOG_VERSION` must equal the version this build compiled in (SURFACE §11.3). `CODE_PEPPER` is a
/// throwaway: the fixture invite codes are checked into `e2e/support/config.ts`.
fn e2e_env_defaults() -> Vec<(&'static str, String)> {
    vec![
        ("SUPABASE_URL", "https://e2e-fixture-auth.invalid".to_string()),
        (
            "SUPABASE_SECRET_KEY",
            "e2e-fixture-auth-has-no-supabase".to_string(),
        ),
        ("DATABASE_URL", "memory://e2e-fixture-store".to_string()),
        (
            "CODE_PEPPER",
            "e2e-fixture-code-pepper-not-a-secret-abcdefgh".to_string(),
        ),
        ("PUBLIC_ORIGINS", VITE_DEV_ORIGINS.join(",")),
        ("CATALOG_VERSION", jackioh_cards::catalog_version().to_string()),
        // R3074000: no fixture account has an authenticator app, so the dev dashboard is as
        // staging's: no two-step code.
        ("DEV_STRICT", "off".to_string()),
    ]
}

fn e2e_requested(source: &IndexMap<String, String>) -> bool {
    let raw = source.get("E2E").map(|value| value.trim());
    raw == Some("1") || raw == Some("true")
}

/// `env::load_env`, with the end-to-end placeholders applied first when `E2E` asks for them. The
/// production path is `load_env(environment)` exactly: when `E2E` is unset or false this function
/// adds nothing and changes no message.
pub fn load_server_env(source: &IndexMap<String, String>) -> anyhow::Result<Env> {
    if !e2e_requested(source) {
        return env::load_env(source).map_err(|error| anyhow!("{error}"));
    }
    let mut merged = source.clone();
    for (key, value) in e2e_env_defaults() {
        let unset = merged.get(key).is_none_or(|current| current.trim().is_empty());
        if unset {
            merged.insert(key.to_string(), value);
        }
    }
    env::load_env(&merged).map_err(|error| anyhow!("{error}"))
}

/// The browser origins this deployment trusts: `PUBLIC_ORIGINS` for CORS and the WebSocket `Origin`
/// check (`env.rs`), plus Vite's dev origins in end-to-end mode.
pub fn browser_origins(env: &Env) -> Vec<String> {
    let configured: Vec<String> = env
        .public_origins
        .iter()
        .map(|origin| origin.to_string())
        .collect();
    if !env.e2e {
        return configured;
    }
    let mut origins = configured.clone();
    for origin in VITE_DEV_ORIGINS {
        if !configured.iter().any(|existing| existing == origin) {
            origins.push(origin.to_string());
        }
    }
    origins
}

// The route table

/// What a handler returns before it is awaited: boxed, so every route fits one table.
pub type HandlerFuture<'a> = Pin<Box<dyn Future<Output = ApiResult> + Send + 'a>>;

/// Every handler, boxed by `h!`. SURFACE §11.2 writes `&App`, but a handler that starts a match hands
/// `Registry::start` the `&Arc<App>` its actor keeps, so every handler takes the `Arc`.
pub type Handler = for<'a> fn(&'a Arc<App>, Req) -> HandlerFuture<'a>;

/// One route: method, path (`:name` segments land in `req.params`), auth level, handler.
pub type Route = (&'static str, &'static str, AuthLevel, Handler);

/// Wraps `pub async fn name(app: &Arc<App>, req: Req) -> ApiResult` into a `Handler`.
macro_rules! h {
    ($handler:path) => {{
        fn boxed<'a>(app: &'a Arc<App>, req: Req) -> HandlerFuture<'a> {
            Box::pin($handler(app, req))
        }
        boxed as Handler
    }};
}

/// Every route the server serves, in one table, in the order the router tries them in
/// (`api::http::dispatch`), which tests assert. Auth levels (§9.4): `None` is open; `User` is a
/// verified token and a profile of any status (the code screen); `Active` also needs `status = 'active'`.
pub static ROUTES: &[Route] = &[
    // api/auth.rs
    (
        "POST",
        "/api/auth/signin",
        AuthLevel::None,
        h!(api::auth::sign_in),
    ),
    (
        "POST",
        "/api/auth/username-signin",
        AuthLevel::None,
        h!(api::auth::username_sign_in),
    ),
    (
        "GET",
        "/api/profile",
        AuthLevel::Active,
        h!(api::auth::get_profile),
    ),
    (
        "DELETE",
        "/api/account",
        AuthLevel::User,
        h!(api::auth::delete_account),
    ),
    ("GET", "/api/auth/me", AuthLevel::User, h!(api::auth::get_me)),
    // api/consent.rs (R757000, R757001)
    (
        "POST",
        "/api/account/consent",
        AuthLevel::User,
        h!(api::consent::post_consent),
    ),
    // api/catalog.rs
    (
        "GET",
        "/api/catalog",
        AuthLevel::None,
        h!(api::catalog::get_catalog),
    ),
    (
        "GET",
        "/api/catalog/:version",
        AuthLevel::None,
        h!(api::catalog::get_catalog_version),
    ),
    // api/codes.rs
    (
        "POST",
        "/api/codes/redeem",
        AuthLevel::User,
        h!(api::codes::redeem),
    ),
    (
        "GET",
        "/api/codes/status",
        AuthLevel::User,
        h!(api::codes::get_status),
    ),
    // api/collection.rs
    (
        "GET",
        "/api/collection",
        AuthLevel::Active,
        h!(api::collection::get_collection),
    ),
    // economy/packs.rs (SPEC §14.3, §14.4; #1301)
    (
        "GET",
        "/api/packs",
        AuthLevel::Active,
        h!(crate::economy::packs::get_packs),
    ),
    (
        "POST",
        "/api/packs/buy",
        AuthLevel::Active,
        h!(crate::economy::packs::post_buy),
    ),
    (
        "POST",
        "/api/packs/open",
        AuthLevel::Active,
        h!(crate::economy::packs::post_open),
    ),
    // R3212000: Open all, one spend for several packs of a kind.
    (
        "POST",
        "/api/packs/open-all",
        AuthLevel::Active,
        h!(crate::economy::packs::post_open_all),
    ),
    // economy/tokens.rs (SPEC §14.5; #1305)
    (
        "GET",
        "/api/tokens",
        AuthLevel::Active,
        h!(crate::economy::tokens::get_tokens),
    ),
    (
        "POST",
        "/api/tokens/redeem-card",
        AuthLevel::Active,
        h!(crate::economy::tokens::post_redeem_card),
    ),
    (
        "POST",
        "/api/tokens/redeem-cosmetic",
        AuthLevel::Active,
        h!(crate::economy::tokens::post_redeem_cosmetic),
    ),
    // economy/cosmetic_packs.rs (SPEC §14.6; #1306)
    (
        "GET",
        "/api/cosmetic-packs",
        AuthLevel::Active,
        h!(crate::economy::cosmetic_packs::get_cosmetic_packs),
    ),
    (
        "POST",
        "/api/cosmetic-packs/open",
        AuthLevel::Active,
        h!(crate::economy::cosmetic_packs::post_open),
    ),
    (
        "POST",
        "/api/cosmetic-packs/chase",
        AuthLevel::Active,
        h!(crate::economy::cosmetic_packs::post_chase),
    ),
    // api/economy.rs (#1302)
    (
        "GET",
        "/api/wallet",
        AuthLevel::Active,
        h!(api::economy::get_wallet),
    ),
    (
        "GET",
        "/api/tracks",
        AuthLevel::Active,
        h!(api::economy::get_tracks),
    ),
    // api/quests.rs (#1304)
    (
        "GET",
        "/api/quests",
        AuthLevel::Active,
        h!(api::quests::get_quests),
    ),
    (
        "POST",
        "/api/quests/:questId/replace",
        AuthLevel::Active,
        h!(api::quests::post_replace_quest),
    ),
    (
        "POST",
        "/api/dev/quests",
        AuthLevel::Active,
        h!(api::quests::dev_give_quest),
    ),
    (
        "POST",
        "/api/dev/quests/:questId/complete",
        AuthLevel::Active,
        h!(api::quests::dev_complete_quest),
    ),
    // api/admin.rs (#3074): the dev dashboard (R3074000-R3074003)
    ("GET", "/api/admin/me", AuthLevel::Active, h!(api::admin::get_me)),
    (
        "GET",
        "/api/admin/rating",
        AuthLevel::Active,
        h!(api::admin::get_rating),
    ),
    (
        "PUT",
        "/api/admin/rating",
        AuthLevel::Active,
        h!(api::admin::put_rating),
    ),
    (
        "POST",
        "/api/admin/rating/reset",
        AuthLevel::Active,
        h!(api::admin::post_reset_rating),
    ),
    (
        "GET",
        "/api/admin/leaderboard",
        AuthLevel::Active,
        h!(api::admin::get_leaderboard),
    ),
    (
        "GET",
        "/api/admin/news",
        AuthLevel::Active,
        h!(api::admin::get_posts),
    ),
    (
        "POST",
        "/api/admin/news",
        AuthLevel::Active,
        h!(api::admin::post_post),
    ),
    (
        "DELETE",
        "/api/admin/news/:postId",
        AuthLevel::Active,
        h!(api::admin::delete_post),
    ),
    (
        "GET",
        "/api/admin/audit",
        AuthLevel::Active,
        h!(api::admin::get_audit),
    ),
    // api/news.rs (#2875)
    ("GET", "/api/news", AuthLevel::Active, h!(api::news::get_news)),
    (
        "POST",
        "/api/news/:newsId/claim",
        AuthLevel::Active,
        h!(api::news::post_claim_news),
    ),
    // R3191000: Claim all, one spend for every unclaimed entry.
    (
        "POST",
        "/api/news/claim-all",
        AuthLevel::Active,
        h!(api::news::post_claim_all_news),
    ),
    // api/practice.rs (#1303)
    (
        "POST",
        "/api/practice/seeds",
        AuthLevel::Active,
        h!(api::practice::post_seed),
    ),
    (
        "DELETE",
        "/api/practice/seeds/:seed",
        AuthLevel::Active,
        h!(api::practice::delete_seed),
    ),
    (
        "POST",
        "/api/practice/claims",
        AuthLevel::Active,
        h!(api::practice::post_claim),
    ),
    // api/cosmetics.rs (R1313000)
    (
        "GET",
        "/api/cosmetics",
        AuthLevel::Active,
        h!(api::cosmetics::get_owned_cosmetics),
    ),
    // api/card_picks.rs (R1834000, R1834001)
    (
        "GET",
        "/api/card-picks",
        AuthLevel::Active,
        h!(api::card_picks::get_card_picks),
    ),
    (
        "PUT",
        "/api/card-picks",
        AuthLevel::Active,
        h!(api::card_picks::put_card_pick),
    ),
    (
        "POST",
        "/api/card-picks/upload",
        AuthLevel::Active,
        h!(api::card_picks::upload_card_picks),
    ),
    // api/proficiency.rs (R3013001)
    (
        "GET",
        "/api/proficiency",
        AuthLevel::Active,
        h!(api::proficiency::get_proficiency),
    ),
    (
        "PUT",
        "/api/proficiency/stamp",
        AuthLevel::Active,
        h!(api::proficiency::put_proficiency_stamp),
    ),
    // api/decks.rs
    ("GET", "/api/decks", AuthLevel::Active, h!(api::decks::list_decks)),
    (
        "PUT",
        "/api/decks/:id",
        AuthLevel::Active,
        h!(api::decks::put_deck),
    ),
    (
        "DELETE",
        "/api/decks/:id",
        AuthLevel::Active,
        h!(api::decks::delete_deck),
    ),
    // R3212001: every dirty deck and trio, and every deletion, in one request.
    (
        "POST",
        "/api/decks/sync",
        AuthLevel::Active,
        h!(api::decks::sync_decks),
    ),
    // R2100000: a deck's earlier versions, and the restore of one.
    (
        "GET",
        "/api/decks/:id/versions",
        AuthLevel::Active,
        h!(api::decks::list_deck_versions),
    ),
    (
        "POST",
        "/api/decks/:id/versions/:versionId/restore",
        AuthLevel::Active,
        h!(api::decks::restore_deck_version),
    ),
    (
        "PUT",
        "/api/trios/:id",
        AuthLevel::Active,
        h!(api::decks::put_trio),
    ),
    (
        "POST",
        "/api/trios/import",
        AuthLevel::Active,
        h!(api::decks::import_trio),
    ),
    (
        "DELETE",
        "/api/trios/:id",
        AuthLevel::Active,
        h!(api::decks::delete_trio),
    ),
    // api/queue.rs
    ("POST", "/api/queue", AuthLevel::Active, h!(api::queue::enqueue)),
    ("DELETE", "/api/queue", AuthLevel::Active, h!(api::queue::dequeue)),
    (
        "GET",
        "/api/queue/population",
        AuthLevel::User,
        h!(api::queue::population),
    ),
    // actor/rooms.rs (R1075000's `mine` and `cancel`)
    ("GET", "/api/rooms", AuthLevel::Active, h!(actor::rooms::mine)),
    ("POST", "/api/rooms", AuthLevel::Active, h!(actor::rooms::create)),
    (
        "POST",
        "/api/rooms/:code/join",
        AuthLevel::Active,
        h!(actor::rooms::join),
    ),
    (
        "DELETE",
        "/api/rooms/:code",
        AuthLevel::Active,
        h!(actor::rooms::cancel),
    ),
    // api/series.rs
    (
        "GET",
        "/api/series/:id",
        AuthLevel::Active,
        h!(api::series::get_series),
    ),
    (
        "POST",
        "/api/series/:id/pick",
        AuthLevel::Active,
        h!(api::series::pick),
    ),
    (
        "POST",
        "/api/series/:id/forfeit",
        AuthLevel::Active,
        h!(api::series::forfeit),
    ),
    (
        "GET",
        "/api/matches/:matchId/series",
        AuthLevel::Active,
        h!(api::series::match_series),
    ),
    // api/tutorial.rs
    (
        "GET",
        "/api/tutorial",
        AuthLevel::Active,
        h!(api::tutorial::get_tutorial),
    ),
    (
        "PUT",
        "/api/tutorial",
        AuthLevel::Active,
        h!(api::tutorial::put_tutorial),
    ),
    // api/ranked.rs
    (
        "GET",
        "/api/ranked",
        AuthLevel::Active,
        h!(api::ranked::get_ranked),
    ),
    (
        "GET",
        "/api/leaderboard",
        AuthLevel::Active,
        h!(api::ranked::get_leaderboard),
    ),
    (
        "GET",
        "/api/matches/:matchId/ranks",
        AuthLevel::Active,
        h!(api::ranked::get_match_ranks),
    ),
    // api/rematch.rs
    (
        "POST",
        "/api/matches/:matchId/rematch",
        AuthLevel::Active,
        h!(api::rematch::offer_rematch),
    ),
    (
        "GET",
        "/api/matches/:matchId/rematch",
        AuthLevel::Active,
        h!(api::rematch::rematch_status),
    ),
    // api/settings.rs
    (
        "GET",
        "/api/settings",
        AuthLevel::Active,
        h!(api::settings::get_settings),
    ),
    (
        "PUT",
        "/api/settings",
        AuthLevel::Active,
        h!(api::settings::put_settings),
    ),
    // api/stats.rs
    (
        "GET",
        "/api/stats/cards",
        AuthLevel::None,
        h!(api::stats::get_cards),
    ),
    (
        "GET",
        "/api/stats/cards/:id",
        AuthLevel::None,
        h!(api::stats::get_card),
    ),
    (
        "GET",
        "/api/stats/loading",
        AuthLevel::None,
        h!(api::stats::get_loading),
    ),
    (
        "GET",
        "/api/stats/play-rates",
        AuthLevel::None,
        h!(api::stats::get_play_rates),
    ),
    (
        "GET",
        "/api/stats/games",
        AuthLevel::None,
        h!(api::stats::get_games),
    ),
    (
        "GET",
        "/api/stats/versions",
        AuthLevel::None,
        h!(api::stats::get_versions),
    ),
    // R4681001: the Hall of Fame's four lists, public and cached as the versions are.
    (
        "GET",
        "/api/stats/hall-of-fame",
        AuthLevel::None,
        h!(api::stats::get_hall_of_fame),
    ),
    (
        "GET",
        "/api/stats/ci",
        AuthLevel::None,
        h!(api::ci_runs::get_ci_runs),
    ),
    (
        "GET",
        "/api/stats/player",
        AuthLevel::Active,
        h!(api::stats::get_player),
    ),
    (
        "PUT",
        "/api/stats/player",
        AuthLevel::Active,
        h!(api::stats::put_player),
    ),
    (
        "GET",
        "/api/stats/players",
        AuthLevel::None,
        h!(api::stats::get_players),
    ),
    // api/username.rs (R1435)
    (
        "GET",
        "/api/username/preview",
        AuthLevel::Active,
        h!(api::username::get_preview),
    ),
    (
        "PUT",
        "/api/username",
        AuthLevel::Active,
        h!(api::username::put_username),
    ),
    (
        "POST",
        "/api/username/skip",
        AuthLevel::Active,
        h!(api::username::post_skip),
    ),
    // api/dev.rs (R1300000): a dev account's own tools; each answers anyone else 403 itself.
    ("POST", "/api/dev/xp", AuthLevel::Active, h!(api::dev::give_xp)),
    (
        "POST",
        "/api/dev/jlore",
        AuthLevel::Active,
        h!(api::dev::give_jlore),
    ),
    ("POST", "/api/dev/fill", AuthLevel::Active, h!(api::dev::fill)),
    // R3156001: every cosmetic the fill grants, and nothing else.
    (
        "POST",
        "/api/dev/cosmetics",
        AuthLevel::Active,
        h!(api::dev::cosmetics),
    ),
    (
        "POST",
        "/api/dev/clear/:part",
        AuthLevel::Active,
        h!(api::dev::clear),
    ),
    // R1310003: a token bar filled so it pays at once.
    (
        "POST",
        "/api/dev/bar/:bar",
        AuthLevel::Active,
        h!(api::dev::fill_bar),
    ),
    // R5274000: `/stats`' Fetch live, which lets go of the card statistics the server keeps.
    (
        "POST",
        "/api/dev/stats-refresh",
        AuthLevel::Active,
        h!(api::stats::post_refresh),
    ),
    // Social: watching and shared replays (#939, #940)
    // social/shares.rs (B52). Ahead of `GET /api/replays/:matchId`, which would read `shared` as a
    // match id.
    (
        "GET",
        "/api/replays/shared",
        AuthLevel::Active,
        h!(crate::social::shares::list_shared),
    ),
    (
        "POST",
        "/api/replays/:matchId/shares",
        AuthLevel::Active,
        h!(crate::social::shares::share_replay),
    ),
    // R1435000: the friends the caller shared it with.
    (
        "GET",
        "/api/replays/:matchId/shares",
        AuthLevel::Active,
        h!(crate::social::shares::list_shares),
    ),
    (
        "DELETE",
        "/api/replays/:matchId/shares/:friendId",
        AuthLevel::Active,
        h!(crate::social::shares::unshare_replay),
    ),
    // end Social: watching and shared replays
    // api/replays.rs
    (
        "GET",
        "/api/replays",
        AuthLevel::Active,
        h!(api::replays::list_replays),
    ),
    (
        "GET",
        "/api/replays/:matchId",
        AuthLevel::Active,
        h!(api::replays::get_replay),
    ),
    // Social: friends, presence, challenges, chat (#937, #938, #941)
    // social/*.rs (SPEC S7). `/api/chat/unread` comes before `/api/chat/:friendId`, which would
    // otherwise take it as a friend's id.
    (
        "GET",
        "/api/friends",
        AuthLevel::Active,
        h!(crate::social::friends::get_friends),
    ),
    (
        "GET",
        "/api/friends/recent",
        AuthLevel::Active,
        h!(crate::social::recent::get_recent),
    ),
    (
        "POST",
        "/api/friends/requests",
        AuthLevel::Active,
        h!(crate::social::friends::post_request),
    ),
    (
        "POST",
        "/api/friends/requests/:id/accept",
        AuthLevel::Active,
        h!(crate::social::friends::accept_request),
    ),
    (
        "POST",
        "/api/friends/requests/:id/decline",
        AuthLevel::Active,
        h!(crate::social::friends::decline_request),
    ),
    (
        "DELETE",
        "/api/friends/requests/:id",
        AuthLevel::Active,
        h!(crate::social::friends::cancel_request),
    ),
    (
        "DELETE",
        "/api/friends/:profileId",
        AuthLevel::Active,
        h!(crate::social::friends::remove_friend),
    ),
    (
        "POST",
        "/api/blocks",
        AuthLevel::Active,
        h!(crate::social::friends::post_block),
    ),
    (
        "DELETE",
        "/api/blocks/:profileId",
        AuthLevel::Active,
        h!(crate::social::friends::delete_block),
    ),
    (
        "POST",
        "/api/presence",
        AuthLevel::Active,
        h!(crate::social::presence::heartbeat),
    ),
    (
        "GET",
        "/api/social",
        AuthLevel::Active,
        h!(crate::social::reads::get_social),
    ),
    // R4039000: the notification feed, the caller's own rows.
    (
        "GET",
        "/api/notifications",
        AuthLevel::Active,
        h!(crate::notifications::list),
    ),
    (
        "POST",
        "/api/notifications/read",
        AuthLevel::Active,
        h!(crate::notifications::mark_read),
    ),
    (
        "POST",
        "/api/challenges",
        AuthLevel::Active,
        h!(crate::social::challenges::create),
    ),
    (
        "GET",
        "/api/challenges",
        AuthLevel::Active,
        h!(crate::social::challenges::list),
    ),
    (
        "POST",
        "/api/challenges/:id/decline",
        AuthLevel::Active,
        h!(crate::social::challenges::decline),
    ),
    (
        "DELETE",
        "/api/challenges/:id",
        AuthLevel::Active,
        h!(crate::social::challenges::cancel),
    ),
    (
        "GET",
        "/api/chat/unread",
        AuthLevel::Active,
        h!(crate::social::chat::get_unread),
    ),
    (
        "POST",
        "/api/chat/messages/:id/report",
        AuthLevel::Active,
        h!(crate::social::chat::report),
    ),
    (
        "GET",
        "/api/chat/:friendId",
        AuthLevel::Active,
        h!(crate::social::chat::get_messages),
    ),
    (
        "POST",
        "/api/chat/:friendId",
        AuthLevel::Active,
        h!(crate::social::chat::send),
    ),
    // end Social
    // Duos co-op (#946)
    // Fullsend SPEC S6: duos/rooms.rs and duos/replay.rs.
    (
        "POST",
        "/api/duos/rooms",
        AuthLevel::Active,
        h!(crate::duos::rooms::create),
    ),
    (
        "GET",
        "/api/duos/rooms/:code",
        AuthLevel::Active,
        h!(crate::duos::rooms::get_room),
    ),
    (
        "POST",
        "/api/duos/rooms/:code/join",
        AuthLevel::Active,
        h!(crate::duos::rooms::join),
    ),
    (
        "DELETE",
        "/api/duos/rooms/:code",
        AuthLevel::Active,
        h!(crate::duos::rooms::cancel),
    ),
    (
        "GET",
        "/api/duos/live",
        AuthLevel::Active,
        h!(crate::duos::rooms::live),
    ),
    (
        "GET",
        "/api/duos/matches/:matchId/replay",
        AuthLevel::Active,
        h!(crate::duos::replay::get_replay),
    ),
    (
        "POST",
        "/api/duos/matches/:matchId/again",
        AuthLevel::Active,
        h!(crate::duos::again::offer_again),
    ),
    (
        "GET",
        "/api/duos/matches/:matchId/again",
        AuthLevel::Active,
        h!(crate::duos::again::again_status),
    ),
    // end Duos co-op (#946)
    // Private lobbies (#3730, #3731; R3730000 to R3730006, R3731000): lobby/mod.rs.
    (
        "POST",
        "/api/lobbies",
        AuthLevel::Active,
        h!(crate::lobby::create),
    ),
    ("GET", "/api/lobbies", AuthLevel::Active, h!(crate::lobby::mine)),
    (
        "GET",
        "/api/lobbies/:code",
        AuthLevel::Active,
        h!(crate::lobby::get_lobby),
    ),
    (
        "POST",
        "/api/lobbies/:code/enter",
        AuthLevel::Active,
        h!(crate::lobby::enter),
    ),
    (
        "POST",
        "/api/lobbies/:code/leave",
        AuthLevel::Active,
        h!(crate::lobby::leave),
    ),
    (
        "POST",
        "/api/lobbies/:code/remove",
        AuthLevel::Active,
        h!(crate::lobby::remove),
    ),
    (
        "POST",
        "/api/lobbies/:code/settings",
        AuthLevel::Active,
        h!(crate::lobby::settings),
    ),
    (
        "POST",
        "/api/lobbies/:code/pick",
        AuthLevel::Active,
        h!(crate::lobby::pick),
    ),
    (
        "POST",
        "/api/lobbies/:code/ready",
        AuthLevel::Active,
        h!(crate::lobby::ready),
    ),
    (
        "POST",
        "/api/lobbies/:code/invite",
        AuthLevel::Active,
        h!(crate::lobby::invite),
    ),
    (
        "POST",
        "/api/lobbies/:code/start",
        AuthLevel::Active,
        h!(crate::lobby::start),
    ),
    // R3731000: a 2v2's teams.
    (
        "POST",
        "/api/lobbies/:code/team",
        AuthLevel::Active,
        h!(crate::lobby::team_switch),
    ),
    (
        "POST",
        "/api/lobbies/:code/move",
        AuthLevel::Active,
        h!(crate::lobby::move_member),
    ),
    // daily/ (SPEC §9.13, #3727): daily games over plain HTTPS.
    (
        "GET",
        "/api/daily",
        AuthLevel::Active,
        h!(crate::daily::games::list),
    ),
    (
        "POST",
        "/api/daily/challenges",
        AuthLevel::Active,
        h!(crate::daily::invites::challenge),
    ),
    (
        "POST",
        "/api/daily/challenges/:id/accept",
        AuthLevel::Active,
        h!(crate::daily::invites::accept),
    ),
    (
        "POST",
        "/api/daily/challenges/:id/decline",
        AuthLevel::Active,
        h!(crate::daily::invites::decline),
    ),
    (
        "DELETE",
        "/api/daily/challenges/:id",
        AuthLevel::Active,
        h!(crate::daily::invites::cancel),
    ),
    (
        "POST",
        "/api/daily/seeks",
        AuthLevel::Active,
        h!(crate::daily::invites::seek),
    ),
    (
        "DELETE",
        "/api/daily/seeks/:id",
        AuthLevel::Active,
        h!(crate::daily::invites::cancel_seek),
    ),
    (
        "GET",
        "/api/daily/games/:matchId",
        AuthLevel::Active,
        h!(crate::daily::games::read),
    ),
    (
        "POST",
        "/api/daily/games/:matchId/actions",
        AuthLevel::Active,
        h!(crate::daily::games::act),
    ),
    (
        "GET",
        "/api/daily/settings",
        AuthLevel::Active,
        h!(crate::daily::notify::get_settings),
    ),
    (
        "PUT",
        "/api/daily/settings",
        AuthLevel::Active,
        h!(crate::daily::notify::put_settings),
    ),
    (
        "POST",
        "/api/daily/push",
        AuthLevel::Active,
        h!(crate::daily::notify::add_push),
    ),
    (
        "DELETE",
        "/api/daily/push",
        AuthLevel::User,
        h!(crate::daily::notify::remove_push),
    ),
    // The email's own link and RFC 8058's one-click POST: the token is the key, no sign-in.
    (
        "GET",
        "/api/daily/unsubscribe",
        AuthLevel::None,
        h!(crate::daily::notify::unsubscribe_page),
    ),
    (
        "POST",
        "/api/daily/unsubscribe",
        AuthLevel::None,
        h!(crate::daily::notify::unsubscribe_post),
    ),
    // The Worker's hourly cron (apps/edge `DAILY_SWEEP_PATH`): outside `/api` and `/ws`, which the
    // Worker never forwards from the public, so only it reaches the sweep.
    (
        "POST",
        crate::config::DAILY_SWEEP_PATH,
        AuthLevel::None,
        h!(crate::daily::notify::sweep_route),
    ),
    // R4691000: what the Worker asks as the server goes to sleep (apps/edge `DAILY_NEXT_PATH`), outside
    // `/api` and `/ws` as the sweep is.
    (
        "GET",
        crate::config::DAILY_NEXT_PATH,
        AuthLevel::None,
        h!(crate::daily::notify::next_due_route),
    ),
    // api/e2e.rs (R144): the reseed on demand, end-to-end mode only; anywhere else its handler
    // answers as a path nobody serves.
    (
        "POST",
        api::e2e::E2E_RESEED_PATH,
        AuthLevel::None,
        h!(api::e2e::post_reseed),
    ),
    // #3727: the daily clock's offset, end-to-end mode only, so a spec can watch a move run out.
    (
        "POST",
        api::e2e::E2E_DAILY_CLOCK_PATH,
        AuthLevel::None,
        h!(api::e2e::post_daily_clock),
    ),
    // api/client_errors.rs (#3619): a crash in a player's browser, told to the owners.
    (
        "POST",
        "/api/client-errors",
        AuthLevel::None,
        h!(api::client_errors::post_client_error),
    ),
    // api/health.rs (#861): the Worker reads /healthz's commit, and its daily cron requests /readyz.
    ("GET", "/healthz", AuthLevel::None, h!(api::health::get_healthz)),
    ("GET", "/readyz", AuthLevel::None, h!(api::health::get_readyz)),
];

// Boot

/// Unit conversion, not configuration: R109 states its API allowance *per minute*, and
/// `API_REQUESTS_PER_MINUTE` is the number itself.
const API_RATE_WINDOW_MS: i64 = 60_000;

/// Assembles the app from the environment. Every port is bound exactly once, here.
pub async fn build(env: Env) -> anyhow::Result<Arc<App>> {
    let mut catalog = api::catalog::load_catalog(api::catalog::LoadCatalogOptions {
        version: Some(env.catalog_version.to_string()),
        json: None,
    })
    .await?;
    catalog.commit = env.deployed_commit.clone();

    let (db, auth) = if env.e2e {
        // R111's launch grant reads the catalog.
        let (tokens, bans) = (catalog.clone(), catalog.clone());
        let store = db::fake::create_e2e_store(db::fake::E2eStoreOptions {
            catalog: db::fake::FakeCatalog {
                card_ids: catalog.card_ids.clone(),
                is_token: Arc::new(move |card_id: &str| tokens.is_token(card_id)),
                is_banned: Arc::new(move |card_id: &str| bans.is_banned(card_id)),
            },
            now: Arc::new(now_ms),
            redemption: None,
        });
        (store, Auth::E2e(E2eAuth::new()))
    } else {
        // The pool connects lazily: a store that cannot be reached fails the first request that
        // needs it, loudly, rather than the boot. Its idle timeout closes a connection before
        // Supavisor drops it, except the few it keeps warm, which the `db.heartbeat` loop pings
        // under that timeout (#3208).
        let pool = db::pg::create_postgres_store(&db::pg::PostgresStoreOptions {
            connection_string: env.database_url.to_string(),
            max: None,
        })?;
        let auth = Auth::Supabase(SupabaseAuth::new(SupabaseAuthInput {
            url: env.supabase_url.to_string(),
            secret_key: env.supabase_secret_key.to_string(),
            jwks_url: Some(env.supabase_jwks_url.to_string()),
            jwt_secret: env.supabase_jwt_secret.clone(),
            key_set: None,
            now: None,
        }));
        (db::store::Db::Pg(pool), auth)
    };

    let bug_reports = crate::bug_reports::BugReports::from_env(&env);
    let ci_runs = api::ci_runs::CiRuns::from_env(&env);
    let news = crate::economy::news::shipped().map_err(|error| anyhow!("news.json: {error}"))?;
    let daily = crate::daily::DailyState::from_env(&env);
    let app = Arc::new(App {
        env,
        db,
        auth,
        matches: actor::registry::Registry::new(),
        limiter: api::http::create_rate_limiter(
            crate::config::API_REQUESTS_PER_MINUTE as _,
            API_RATE_WINDOW_MS as _,
        ),
        known_profiles: api::http::KnownProfiles::default(),
        route_health: api::http::RouteHealth::default(),
        sign_in_limiter: api::http::create_rate_limiter(
            crate::config::USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW,
            crate::config::USERNAME_SIGN_IN_WINDOW_MS,
        ),
        code_guesses: api::guesses::CodeGuesses::default(),
        catalog,
        redemption_pause: Mutex::new(api::codes::create_pause_state()),
        replays: api::replays::Replays::default(),
        card_stats: api::stats::KeptReports::default(),
        queue_presence: api::queue::QueuePresence::new(),
        queue_readout: api::queue::KeptReadout::default(),
        rematch_offers: api::rematch::RematchOffers::default(),
        duos_again_offers: crate::duos::again::DuosAgainOffers::default(),
        seats: crate::seats::Seats::default(),
        // Social: friends, presence, challenges, chat (#937, #938, #941)
        // SPEC S7: B49's sweep that marks lapsed challenges expired.
        social: crate::social::Social::default(),
        client_errors: Default::default(),
        engine_thread: actor::engine::registered_thread,
        bug_reports,
        ci_runs,
        economy_live: crate::config::ECONOMY_LIVE,
        practice_verifications: tokio::sync::Semaphore::new(crate::config::PRACTICE_VERIFY_CONCURRENCY),
        practice_settles: tokio::sync::watch::Sender::new(0),
        starts_running: tokio::sync::watch::Sender::new(0),
        practice_settling: Mutex::new(std::collections::BTreeSet::new()),
        spends: crate::economy::spend_slots::SpendSlots::default(),
        news,
        daily,
    });

    if app.env.e2e {
        // Loud, and at `alert` level, because a server holding fixture accounts that accept three
        // hard-coded bearer tokens must never be mistaken for a real one.
        tracing::error!(
            event = "server.e2e_mode",
            warning = "BUILD M8 fixture mode: static test tokens, an in-memory store and no database. Never a production deployment.",
            store = "in-memory",
            auth = "fixture",
        );
        // R144: reseeded on every start, before the port opens, so no request can land on half a
        // fixture set and so spec 10 is repeatable run after run.
        api::e2e::seed_e2e_fixtures(&app)
            .await
            .map_err(|error| anyhow!("{error:?}"))?;
    }
    Ok(app)
}

/// A WebSocket handshake (`Upgrade: websocket`), which `actor::ws_server::handle` answers; anything
/// else on the same path is an ordinary request for the API router.
fn is_websocket_upgrade(request: &Request) -> bool {
    request
        .headers()
        .get("upgrade")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
}

/// The API: CORS first (preflights never reach the router), then the server's own router over `ROUTES`.
/// The browser and the API are separate origins (§9.2); without CORS every `fetch` from `apps/web`
/// is blocked before a handler runs.
async fn serve_api(app: Arc<App>, cors: Arc<CorsOptions>, request: Request) -> Response {
    api::cors::with_cors(&cors, request, move |request| async move {
        api::http::dispatch(&app, ROUTES, request).await
    })
    .await
}

/// SURFACE §11.2: `/ws/match` for the match socket (SPEC §9.2: one WebSocket per player, upgraded on
/// the same listener the API serves) and one fallback that runs `api::http::dispatch`, so its
/// matcher, its order and its 404 for a wrong method, decides every API answer, never axum's.
/// R190: the socket's peer address travels with the request (`ConnectInfo<SocketAddr>`, installed by
/// `serve`), because a request outside the trusted proxy chain is keyed on it.
pub fn router(app: Arc<App>) -> Router {
    let cors = Arc::new(CorsOptions {
        origins: browser_origins(&app.env),
    });

    let ws_app = app.clone();
    let ws_cors = cors.clone();
    let socket = move |request: Request| {
        let app = ws_app.clone();
        let cors = ws_cors.clone();
        async move {
            if is_websocket_upgrade(&request) {
                actor::ws_server::handle(app, request).await
            } else {
                serve_api(app, cors, request).await
            }
        }
    };

    // Social: watching and shared replays (#939, #940)
    // S7's `/ws/watch`, a friend's seat watched SPECTATE_DELAY_MS behind (`social::watch`); as on
    // `/ws/match`, anything but an upgrade on its path is the API's.
    let watch_app = app.clone();
    let watch_cors = cors.clone();
    let watch = move |request: Request| {
        let app = watch_app.clone();
        let cors = watch_cors.clone();
        async move {
            if is_websocket_upgrade(&request) {
                actor::ws_server::handle_watch(app, request).await
            } else {
                serve_api(app, cors, request).await
            }
        }
    };
    // end Social: watching and shared replays
    // R3214000: `/ws/social`, a tab's challenges, unread counts and chat and friends nudges pushed
    // (`social::live`); as on `/ws/match`, anything but an upgrade on its path is the API's.
    let social_app = app.clone();
    let social_cors = cors.clone();
    let social_socket = move |request: Request| {
        let app = social_app.clone();
        let cors = social_cors.clone();
        async move {
            if is_websocket_upgrade(&request) {
                actor::ws_server::handle_social(app, request).await
            } else {
                serve_api(app, cors, request).await
            }
        }
    };
    // api/replays.rs

    // end Social
    // Duos co-op (#946)
    // Fullsend SPEC S6: `/ws/duos`, the co-op socket, beside `/ws/match` (`actor::ws_server::handle_duos`).
    let duos_app = app.clone();
    let duos_cors = cors.clone();
    let duos_socket = move |request: Request| {
        let app = duos_app.clone();
        let cors = duos_cors.clone();
        async move {
            if is_websocket_upgrade(&request) {
                actor::ws_server::handle_duos(app, request).await
            } else {
                serve_api(app, cors, request).await
            }
        }
    };
    // end Duos co-op (#946)
    // api/e2e.rs (R144): the reseed on demand, end-to-end mode only; anywhere else its handler
    // answers as a path nobody serves.

    let fallback = move |request: Request| {
        let app = app.clone();
        let cors = cors.clone();
        async move { serve_api(app, cors, request).await }
    };

    Router::new()
        .route(actor::ws_server::WS_PATH, axum::routing::any(socket))
        // Social (#939): S7's watch socket.
        .route(actor::ws_server::WATCH_PATH, axum::routing::any(watch))
        // R3214000: the social socket.
        .route(actor::ws_server::SOCIAL_PATH, axum::routing::any(social_socket))
        // Duos co-op (#946)
        .route(actor::ws_server::WS_DUOS_PATH, axum::routing::any(duos_socket))
        .fallback(fallback)
        .layer(axum::middleware::map_response(with_security_headers))
}

/// #2629 §3: every answer the server gives says `X-Content-Type-Options: nosniff`, as the site's own
/// files do (`apps/web/public/_headers`), so a browser never reads an API body as a script or a page,
/// and names no `Server` software. The site Worker passes the server's answers on as they are.
pub async fn with_security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    headers.remove(axum::http::header::SERVER);
    response
}

/// One line of JSON per event on stdout: enough for a hosted log drain, nothing to configure.
/// `RUST_LOG` narrows it; the default is `info`. `alerts`, when the deployment can tell anyone,
/// hands every alert line to people as well (`alerts.rs`, #3595).
fn init_logging(alerts: Option<crate::alerts::AlertLayer>) {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let json = tracing_subscriber::fmt::layer()
        .json()
        .flatten_event(true)
        .with_current_span(false)
        .with_target(false)
        .with_writer(std::io::stdout);
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(json)
        .with(alerts)
        .try_init();
}

/// Starts the background loops through `loops::spawn_supervised` and keeps their handles, so
/// `stop_loops` can abort them on shutdown (#861).
fn spawn_loops(app: &Arc<App>) -> Vec<(&'static str, JoinHandle<()>)> {
    // §9.5: the matchmaker's sweeper and the reaper; R260, R263: the series sweeper runs the pick
    // clock and starts a game a restart left unstarted. The retention purge runs once now, since the
    // container sleeps after five idle minutes (apps/edge's `SLEEP_AFTER`). R1454: with `LADDER_BOTS=on`, the bot pool
    // is sized once now and then hourly.
    let mut running = vec![
        (
            "matchmaker",
            loops::spawn_supervised("matchmaker", app.clone(), api::queue::run_matchmaker),
        ),
        (
            "series.sweeper",
            loops::spawn_supervised("series.sweeper", app.clone(), api::series::run_sweeper),
        ),
        (
            "matches.reaper",
            loops::spawn_supervised("matches.reaper", app.clone(), api::results::run_reaper),
        ),
        (
            "retention.purge",
            loops::spawn_supervised("retention.purge", app.clone(), api::retention::run_purge),
        ),
        // Social: friends, presence, challenges, chat (#937, #938, #941)
        // SPEC S7: B49's sweep that marks lapsed challenges expired. (B53's chat purge runs inside
        // `retention.purge`.)
        (
            "challenges.sweeper",
            loops::spawn_supervised(
                "challenges.sweeper",
                app.clone(),
                crate::social::challenges::run_sweeper,
            ),
        ),
        // end Social
        // Duos co-op (#946)
        // Fullsend SPEC S6, B34, B40: expired co-op rooms go, finished actors leave memory, and a live
        // co-op match a restart left without an actor is folded back.
        (
            "duos.sweeper",
            loops::spawn_supervised("duos.sweeper", app.clone(), crate::duos::run_sweeper),
        ),
        // end Duos co-op (#946)
        // SPEC §9.13 (#3727): the daily games' sweep while the server is awake; the Worker's hourly
        // cron runs the same sweep through `POST /daily-sweep` while it sleeps, once one is due (R4691000).
        (
            "daily.sweeper",
            loops::spawn_supervised("daily.sweeper", app.clone(), crate::daily::notify::run_sweeper),
        ),
    ];
    // #3208: the store's heartbeat keeps the pool's warm connections open while the server is quiet.
    if let db::store::Db::Pg(pool) = &app.db {
        running.push((
            "db.heartbeat",
            loops::spawn_supervised("db.heartbeat", pool.clone(), db::pg::heartbeat),
        ));
    }
    if app.env.ladder_bots {
        running.push((
            "bots.pool",
            loops::spawn_supervised("bots.pool", app.clone(), crate::bots::pool::run_bot_pool),
        ));
    }
    running
}

/// Aborts every loop `spawn_loops` started and waits for the tasks to end (#861's drain). An abort
/// also cancels a supervisor's restart wait, so no loop starts again (#1093).
async fn stop_loops(running: Vec<(&'static str, JoinHandle<()>)>) {
    for (_, handle) in &running {
        handle.abort();
    }
    for (name, handle) in running {
        let _ = handle.await;
        tracing::info!(event = "loop.stopped", "loop" = name);
    }
}

/// SIGTERM or Ctrl-C, whichever comes first (#861). The SIGTERM handler is installed when this is
/// called, not when the future is first polled, so a signal in between is not lost. The `Ok(())`
/// pattern turns the Ctrl-C branch off if its handler fails, instead of shutting the server down.
pub fn shutdown_signal() -> std::io::Result<impl Future<Output = ()> + Send + 'static> {
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    Ok(async move {
        #[cfg(unix)]
        let terminated = async move {
            terminate.recv().await;
        };
        #[cfg(not(unix))]
        let terminated = std::future::pending::<()>();
        tokio::select! {
            () = terminated => tracing::info!(event = "server.signal", signal = "SIGTERM"),
            Ok(()) = tokio::signal::ctrl_c() => tracing::info!(event = "server.signal", signal = "SIGINT"),
        }
    })
}

/// [[R5296000]]: one start running on its own task, counted on `App::starts_running` from before the task
/// is spawned until it ends, so the shutdown drain waits for it ([`all_started`]).
struct Starting(Arc<App>);

impl Drop for Starting {
    fn drop(&mut self) {
        self.0
            .starts_running
            .send_modify(|running| *running = running.saturating_sub(1));
    }
}

/// [[R5296000]]: runs `start` (a rematch's create, a lobby's Start) on a task of its own, which outlives the
/// request that awaits it: a request cut off midway no longer stops the start between its steps, so it
/// ends made or undone. The caller awaits the handle; a panic inside answers as its `JoinError`.
pub fn spawn_start<T: Send + 'static>(
    app: &Arc<App>,
    start: impl Future<Output = T> + Send + 'static,
) -> JoinHandle<T> {
    app.starts_running.send_modify(|running| *running += 1);
    let starting = Starting(Arc::clone(app));
    tokio::spawn(async move {
        let _starting = starting;
        start.await
    })
}

/// [[R5296000]]: resolves once no start runs on its own task, those whose callers have gone included. The
/// shutdown drain awaits it before it closes the store (`serve_until`).
pub async fn all_started(app: &App) {
    let mut running = app.starts_running.subscribe();
    let _ = running.wait_for(|running| *running == 0).await;
}

/// Serves `app` on `listener` until `shutdown` resolves, then drains and answers `Ok`.
///
/// NOT IN SPEC (#861): probes and shutdown are operational, like `loops.rs` (#842). The drain, at
/// most `drain` long, stops every actor so result writes land and waits for every socket (axum's
/// graceful shutdown counts no upgraded one), settling practice claim (R2422000) and rematch create or
/// lobby Start on its own task (R5296000) before it closes the store. `pg::close` waits for checked-out connections, so it sits inside the `drain` timeout:
/// do not move it out. Past `drain` it logs `server.drain_timed_out` and still answers `Ok`.
pub async fn serve_until<F>(
    app: Arc<App>,
    listener: tokio::net::TcpListener,
    shutdown: F,
    drain: Duration,
) -> anyhow::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let running = spawn_loops(&app);
    let (stop_accepting, stopping) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(
        axum::serve(
            listener,
            router(app.clone()).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = stopping.await;
        })
        .into_future(),
    );
    shutdown.await;
    tracing::info!(event = "server.draining", "drainSeconds" = drain.as_secs());
    let _ = stop_accepting.send(());
    let drained = tokio::time::timeout(drain, async {
        stop_loops(running).await;
        let served = server.await;
        // #4114: `drain`, not `stop_all`, so a match started or rebuilt after it is stopped too.
        let matches = app.matches.drain().await;
        // #936, #4169: the co-op actors too, each checkpointed, then stopped, so none writes its log
        // after the store closes; each match's log stays, and the next boot folds it back from the
        // checkpoint (`duos::registry`).
        crate::duos::registry::registry(&app).drain().await;
        actor::ws_server::close_all(&app);
        actor::ws_server::all_closed(&app).await;
        // R2422000: a claim's check and pay outlive its request, so they are waited for apart.
        crate::api::practice::all_settled(&app).await;
        // R5296000: so does a rematch's create or a lobby's Start. One that lands after `matches.drain`
        // drains the actor it starts (#4114).
        all_started(&app).await;
        app.db.close().await;
        (served, matches)
    })
    .await;
    match drained {
        Ok((served, matches)) => {
            served??;
            tracing::info!(event = "server.stopped", matches = matches);
        }
        Err(_) => tracing::warn!(event = "server.drain_timed_out", "drainSeconds" = drain.as_secs()),
    }
    Ok(())
}

/// The listener `serve` answers on: `[::]`, which takes IPv4 too while `net.ipv6.bindv6only` is 0,
/// or every IPv4 interface where the host has no IPv6. `localhost` names `::1` first on the CI runners
/// and macOS, so an IPv4-only listener would leave Chrome depending on a fallback from a refused
/// `::1`. An IPv4 peer arrives as `::ffff:a.b.c.d`, which `rate_limit_address` keys as `a.b.c.d` (R190).
async fn bind_listener(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    match tokio::net::TcpListener::bind((Ipv6Addr::UNSPECIFIED, port)).await {
        Ok(listener) => Ok(listener),
        Err(error) => {
            tracing::info!(event = "server.ipv4_only", reason = %error);
            tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await
        }
    }
}

/// Build, open the season, listen on `$PORT`, spawn the background loops, serve until SIGTERM or
/// Ctrl-C, drain.
pub async fn serve(env: Env) -> anyhow::Result<()> {
    // #3595: an alert reaches people through a GitHub issue and an email, when either is set.
    let alerts = crate::alerts::Notifier::from_env(&env);
    let ready = alerts.as_ref().map(crate::alerts::Notifier::ready);
    init_logging(alerts.map(crate::alerts::Notifier::start));
    match ready {
        Some(ready) => tracing::info!(event = "alerts.ready", data = %ready),
        None => tracing::info!(event = "alerts.off"),
    }
    let app = build(env).await?;
    // R1523000: the seat epoch moves on, then the ledger is filled from the database, before the
    // port opens (so before `/readyz` can pass) and before any loop starts. Fatal, as a failed
    // migration is: a server that cannot fence would seat a player its predecessor already seated.
    crate::seats::boot(&app)
        .await
        .map_err(|error| anyhow!("the seat ledger could not boot: {error}"))?;

    // `bug_reports.rs`: whether GitHub takes the token, which `GET /api/catalog` then reports.
    let probing = Arc::clone(&app);
    tokio::spawn(async move { probing.bug_reports.probe().await });

    // R609: the build's season is open before the first request, with its soft reset if this build
    // begins one. A failure is loud but not fatal: the first rated game opens it in its own
    // transaction all the same.
    match api::ranked::open_season(&app).await {
        Ok(opened) => tracing::info!(
            event = "season.current",
            "seasonId" = %opened.season.id,
            opened = ?opened.opened,
            reset = ?opened.reset,
            random_reset = ?opened.random_reset,
        ),
        Err(error) => tracing::error!(event = "season.open_failed", message = %format!("{error:?}")),
    }

    let origins = browser_origins(&app.env);
    let listener = bind_listener(app.env.port).await?;
    let shutdown = shutdown_signal()?;
    tracing::info!(
        event = "server.listening",
        port = %app.env.port,
        "catalogVersion" = %app.catalog.version,
        origins = %serde_json::to_string(&origins).unwrap_or_default(),
        e2e = app.env.e2e,
        "trustedProxyHops" = %app.env.trusted_proxy_hops,
        "ladderBots" = app.env.ladder_bots,
        // R1300000: how many, never which: a dev account's id is its account secret ID.
        "devAccounts" = app.env.dev_profile_ids.len(),
    );

    serve_until(
        app,
        listener,
        shutdown,
        Duration::from_secs(u64::try_from(crate::config::SHUTDOWN_DRAIN_SECONDS).unwrap_or(0)),
    )
    .await
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::reading_at;

    /// `now_ms` floors on both sides of its anchor, so a clock moved by `n` ms always reads `n` ms
    /// later, before the anchor (a test's runtime paused before the first reading) as after it.
    #[test]
    fn now_ms_reads_a_clock_moved_n_ms_n_ms_later_on_both_sides_of_its_anchor() {
        let epoch_ms = 1_700_000_000_000;
        let early = Instant::now();
        // The anchor, 5.3 ms after `early`.
        let at = early + Duration::from_micros(5_300);
        let reading = |now: Instant| reading_at(at, epoch_ms, now);

        assert_eq!(reading(at), epoch_ms);
        assert_eq!(reading(early), epoch_ms - 6);
        assert_eq!(reading(early + Duration::from_millis(1)), epoch_ms - 5);
        assert_eq!(reading(early + Duration::from_millis(5)), epoch_ms - 1);
        assert_eq!(reading(early + Duration::from_millis(6)), epoch_ms);
        assert_eq!(reading(at + Duration::from_micros(2_500)), epoch_ms + 2);
    }
}
