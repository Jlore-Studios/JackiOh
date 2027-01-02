//! The composition root (SURFACE §11.2): the only file that knows the host (Supabase Auth, Postgres,
//! axum serving HTTP and the WebSocket on one port) and the real engine. No rule or constant here (R79).
//!
//! It alone picks BUILD M8's `E2E=1` mode: `db/fake.rs`'s store, `auth.rs`'s `E2eAuth` and R144's
//! reseed before the port opens. `env.rs` refuses `E2E` with `NODE_ENV=production`.

use std::future::Future;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::anyhow;
use axum::Router;
use axum::extract::Request;
use axum::response::Response;
use axum::serve::ListenerExt;
use indexmap::IndexMap;
use jackioh_shared::bot_api::BotScope;
use tokio::task::JoinHandle;

use crate::actor;
use crate::api;
use crate::api::cors::{CorsOptions, VITE_DEV_ORIGINS};
use crate::api::http::{ApiResult, AuthLevel, Req};
use crate::auth::amplify::{AmplifyAuth, AmplifyAuthInput, Backend};
use crate::auth::{Auth, E2eAuth, SupabaseAuth, SupabaseAuthInput};
use crate::aws::Signer;
use crate::db;
use crate::device_accounts::DeviceAccounts;
use crate::device_accounts::turnstile::Checker;
use crate::env::{self, Env};
use crate::loops;

static NEXT_UPGRADE_SCOPE: AtomicU64 = AtomicU64::new(1);

pub fn mint_upgrade_scope() -> u64 {
    NEXT_UPGRADE_SCOPE.fetch_add(1, Ordering::Relaxed)
}

/// The server (SURFACE §11.2); its memory is per app, so tests never share it.
pub struct App {
    pub env: Env,
    pub db: db::store::Db,
    pub auth: Auth,
    pub matches: actor::registry::Registry,
    /// §9.8's per-account rate limit at the API (R109, R157).
    pub limiter: api::http::RateLimiter,
    /// SPEC §11 R2478000: each auth user's last profile id, to refuse a spent R109 budget before the store.
    pub known_profiles: api::http::KnownProfiles,
    /// Each route's run of internal errors (`api.route.failing`).
    pub route_health: api::http::RouteHealth,
    /// R1443: username sign-ins, per address and per username.
    pub sign_in_limiter: api::sign_in_limits::SignInLimits,
    /// R4008000: wrong room, co-op and lobby codes, per account and address.
    pub code_guesses: api::guesses::CodeGuesses,
    /// The shipped catalog, version and deployed commit; `Arc` so test apps share one parsed copy (#8780).
    pub catalog: Arc<api::catalog::Catalog>,
    /// R768: the opened replays and the replay routes' own allowance.
    pub replays: api::replays::Replays,
    /// R978000's per-patch card statistics and R1583000's play rates.
    pub card_stats: api::stats::KeptReports,
    /// R897000: when each queued player was last heard from: a person's profile, or a token (R9028000).
    pub queue_presence: api::queue::QueuePresence,
    /// R1996000: the last queue readout, kept for `QUEUE_READOUT_CACHE_TTL_SECONDS`.
    pub queue_readout: api::queue::KeptReadout,
    /// R9581000: each ladder's leaderboard read, kept for `LEADERBOARD_CACHE_TTL_SECONDS`.
    pub leaderboards: api::ranked::KeptLadders,
    /// R10801000: the Battlegrounds board's read, kept as long as a ladder's.
    pub battlegrounds_boards: crate::battlegrounds::board::KeptBoards,
    /// R9573000: each queue's sweeps, one at a time.
    pub queue_sweeps: api::queue::QueueSweeps,
    pub battlegrounds_sweeps: api::queue::QueueSweeps<()>,
    /// R672's rematch offers.
    pub rematch_offers: api::rematch::RematchOffers,
    /// R2092000's co-op Play again offers. Behind `Arc` so a Play again create's claim owns them
    /// onto its own task ([[R6244000]]).
    pub duos_again_offers: Arc<crate::duos::again::DuosAgainOffers>,
    /// R1523000: the seat ledger, one game per profile; `serve` boots it before the port opens.
    pub seats: crate::seats::Seats,
    /// R10638001.
    pub networks: crate::networks::Networks,
    /// SPEC S7: the friend requests' and chat's own allowances (B43, B53).
    pub social: crate::social::Social,
    /// `POST /api/client-errors`'s allowances, per address and per account.
    pub client_errors: api::client_errors::ClientErrors,
    /// A whole-log fold's blocking-job setup (`actor::engine::off_runtime`); a test's keeps its cards.
    pub engine_thread: actor::engine::EngineThread,
    /// Files a match its log does not reproduce for the night bot (`CREATE_ISSUES_TOKEN`).
    pub bug_reports: crate::bug_reports::BugReports,
    /// §14.12, R1310000: whether the economy pays out (`config::ECONOMY_LIVE`); only a test changes it.
    pub economy_live: bool,
    /// §14.8: permits for the practice claims verified at once.
    pub practice_verifications: tokio::sync::Semaphore,
    /// R2422000: the practice claims settling now, which the shutdown drain waits for.
    pub practice_settles: tokio::sync::watch::Sender<usize>,
    /// R5296000: rematch creates and lobby Starts now on their own task ([`spawn_start`]), drained alike.
    pub starts_running: tokio::sync::watch::Sender<usize>,
    /// R3500001: the seeds settling in this process, which the retention sweep never folds.
    pub practice_settling: Mutex<std::collections::BTreeSet<String>>,
    /// R2378000: each account's spends, one running, the rest queued.
    pub spends: crate::economy::spend_slots::SpendSlots,
    /// §14.13, R2875000: this build's `news.json` entries, oldest first.
    pub news: Vec<crate::economy::news::NewsEntry>,
    /// §9.13: the daily games' mail and push channels (`None` while unkeyed) and e2e clock offset.
    pub daily: crate::daily::DailyState,
    /// R6081000: the open days' peaks, in memory.
    pub peaks: crate::admin::peaks::Peaks,
    /// §9.14, R7858001: whether bot tokens are minted and accepted (`config::BOT_API_LIVE`).
    pub bot_api_live: bool,
    /// R7858005: each bot token's own allowance, beside its account's in `limiter`.
    pub bot_limiter: api::http::RateLimiter,
    /// R9757000: what each bot token asked, refused requests too, up to its own allowance: whether a
    /// refusal by its account's limit is the token's own.
    pub bot_asked: api::http::RateLimiter,
    /// R7860010: each bot token's refused requests and queue churn, flushed with its touch.
    pub bot_tally: crate::bot_api::conduct::HourTally,
    /// R7862007: `BOT_REPORTS_PER_HOUR` Report bot requests an hour per account.
    pub bot_reports: crate::api::http::RateLimiter,
    /// §17.8, R8356004: the puzzles' flag, permits, limiters and remembered serves.
    pub puzzles: crate::puzzles::PuzzleState,
    pub bg_puzzles: crate::battlegrounds::puzzles::BgPuzzleState,
    /// R10380000: a browser spec closed Jlore Jlards, in end-to-end mode only.
    pub jlards_closed: std::sync::atomic::AtomicBool,
    /// R10417000: making device accounts.
    pub device_accounts: DeviceAccounts,
    pub upgrade_scope: u64,
}

// The clock

/// Epoch ms: the wall clock once, then tokio's, so `pause()` and `advance()` move every deadline. The
/// anchor is `std`: a tokio one would freeze other runtimes at the first caller's pause.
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

/// `now_ms` at `now`, `at` reading `epoch_ms`; `now` precedes `at` only on a clock paused before it.
fn reading_at(at: std::time::Instant, epoch_ms: i64, now: std::time::Instant) -> i64 {
    let nanos: i128 = match now.checked_duration_since(at) {
        Some(after) => after.as_nanos() as i128,
        None => -(at.duration_since(now).as_nanos() as i128),
    };
    // Floored on both sides of the anchor, so a clock moved by `n` ms always reads `n` ms later.
    epoch_ms + nanos.div_euclid(1_000_000) as i64
}

// BUILD M8's `E2E=1` mode

/// Not in SPEC: placeholders for unset variables, so `E2E=1 jackioh-server` boots with no `.env`.
/// `CATALOG_VERSION` is the compiled one (SURFACE §11.3); `CODE_PEPPER` is a throwaway (the fixture
/// codes are in `e2e/support/config.ts`).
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
        // R3074000: no fixture account has an authenticator app, so no two-step code.
        ("DEV_STRICT", "off".to_string()),
    ]
}

fn e2e_requested(source: &IndexMap<String, String>) -> bool {
    let raw = source.get("E2E").map(|value| value.trim());
    raw == Some("1") || raw == Some("true")
}

/// `env::load_env` after the `E2E` placeholders; without `E2E` it is `load_env(environment)`.
/// Outside `E2E=1` it refuses a missing `ENGINE_SECRET_KEY` (R5717000), which E2E's in-memory store never needs.
pub fn load_server_env(source: &IndexMap<String, String>) -> anyhow::Result<Env> {
    if !e2e_requested(source) {
        let env = env::load_env(source).map_err(|error| anyhow!("{error}"))?;
        if !env.engine_keys.has_current() {
            return Err(anyhow!("{}", env::engine_key_required()));
        }
        return Ok(env);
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

/// The origins CORS and the WebSocket `Origin` check trust: `PUBLIC_ORIGINS`, plus Vite's in E2E mode.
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

/// Boxed, so every route fits one table.
pub type HandlerFuture<'a> = Pin<Box<dyn Future<Output = ApiResult> + Send + 'a>>;

/// Every handler, boxed by `h!`, takes `&Arc<App>` (not SURFACE §11.2's `&App`) for `Registry::start`.
pub type Handler = for<'a> fn(&'a Arc<App>, Req) -> HandlerFuture<'a>;

/// Method, path (`:name` segments land in `req.params`), auth level, handler.
pub type Route = (&'static str, &'static str, AuthLevel, Handler);

/// Boxes `async fn(&Arc<App>, Req) -> ApiResult` into a `Handler`.
macro_rules! h {
    ($handler:path) => {{
        fn boxed<'a>(app: &'a Arc<App>, req: Req) -> HandlerFuture<'a> {
            Box::pin($handler(app, req))
        }
        boxed as Handler
    }};
}

/// Every route, in `api::http::dispatch`'s order, which tests assert. §9.4's levels: `None` is open,
/// `User` a verified token and any profile status (the sign-up screen), `Active` also `status = 'active'`.
pub static ROUTES: &[Route] = &[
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
        "PUT",
        "/api/profile/face",
        AuthLevel::Active,
        h!(api::auth::put_profile_face),
    ),
    (
        "DELETE",
        "/api/account",
        AuthLevel::User,
        h!(api::auth::delete_account),
    ),
    ("GET", api::auth::ME_PATH, AuthLevel::User, h!(api::auth::get_me)),
    // R9324002: a session that still owes its code asks and proves here, so each reads the token itself.
    (
        "GET",
        "/api/auth/second-factor",
        AuthLevel::None,
        h!(api::second_factor::get_state),
    ),
    (
        "POST",
        "/api/auth/second-factor",
        AuthLevel::None,
        h!(api::second_factor::post_start),
    ),
    (
        "POST",
        "/api/auth/second-factor/prove",
        AuthLevel::None,
        h!(api::second_factor::post_prove),
    ),
    (
        "DELETE",
        "/api/auth/second-factor",
        AuthLevel::None,
        h!(api::second_factor::delete_factor),
    ),
    // R10417000: a visitor's account with no sign-up; both are 404 while `GUEST_PLAY` is off.
    (
        "GET",
        "/api/device-accounts",
        AuthLevel::None,
        h!(crate::device_accounts::get_device_accounts),
    ),
    (
        "POST",
        "/api/device-accounts",
        AuthLevel::None,
        h!(crate::device_accounts::post_device_account),
    ),
    // R10222002: the Jlore Studios login's word about a person, which its signature proves.
    (
        "POST",
        "/api/jlore/notice",
        AuthLevel::None,
        h!(crate::jlore::notice::post_notice),
    ),
    (
        "POST",
        "/api/jlore/address",
        AuthLevel::User,
        h!(crate::jlore::notice::post_address),
    ),
    // §9.14, R7858003: a person's bot tokens.
    (
        "POST",
        "/api/account/bots",
        AuthLevel::Active,
        h!(crate::bot_api::account::post_bot),
    ),
    (
        "GET",
        "/api/account/bots",
        AuthLevel::Active,
        h!(crate::bot_api::account::get_bots),
    ),
    (
        "DELETE",
        "/api/account/bots/:id",
        AuthLevel::Active,
        h!(crate::bot_api::account::delete_bot),
    ),
    // R7863000: one token's health, for its person's bots page.
    (
        "GET",
        "/api/account/bots/:id/standing",
        AuthLevel::Active,
        h!(crate::bot_api::account::get_bot_standing),
    ),
    // §9.14, R7858002: the bot facade, each route its token's scope.
    (
        "GET",
        "/api/bot/v1/me",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::facade::get_me),
    ),
    (
        "GET",
        "/api/bot/v1/standing",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::conduct::get_standing),
    ),
    (
        "GET",
        "/api/bot/v1/collection",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::facade::get_collection),
    ),
    (
        "GET",
        "/api/bot/v1/wallet",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::facade::get_wallet),
    ),
    (
        "GET",
        "/api/bot/v1/quests",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::facade::get_quests),
    ),
    (
        "POST",
        "/api/bot/v1/quests/:questId/replace",
        AuthLevel::Bot(BotScope::EconomyWrite),
        h!(crate::bot_api::facade::post_replace_quest),
    ),
    (
        "GET",
        "/api/bot/v1/decks",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::facade::get_decks),
    ),
    (
        "PUT",
        "/api/bot/v1/decks/:id",
        AuthLevel::Bot(BotScope::DecksWrite),
        h!(crate::bot_api::facade::put_deck),
    ),
    (
        "GET",
        "/api/bot/v1/trios",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::facade::get_trios),
    ),
    (
        "PUT",
        "/api/bot/v1/trios/:id",
        AuthLevel::Bot(BotScope::DecksWrite),
        h!(crate::bot_api::facade::put_trio),
    ),
    (
        "POST",
        "/api/bot/v1/packs/open",
        AuthLevel::Bot(BotScope::EconomyWrite),
        h!(crate::bot_api::facade::post_open_pack),
    ),
    // §9.14, #7861: the qualifier and the Bot Arena.
    (
        "POST",
        "/api/bot/v1/qualify",
        AuthLevel::Bot(BotScope::PlayArena),
        h!(crate::bot_api::arena::post_qualify),
    ),
    (
        "GET",
        "/api/bot/v1/qualify",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::arena::get_qualify),
    ),
    (
        "POST",
        "/api/bot/v1/arena/queue",
        AuthLevel::Bot(BotScope::PlayArena),
        h!(crate::bot_api::arena::post_queue),
    ),
    (
        "GET",
        "/api/bot/v1/arena/queue",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::arena::get_queue),
    ),
    (
        "DELETE",
        "/api/bot/v1/arena/queue",
        AuthLevel::Bot(BotScope::PlayArena),
        h!(crate::bot_api::arena::delete_queue),
    ),
    (
        "GET",
        "/api/bot/v1/arena/rating",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::arena::get_rating),
    ),
    // §9.14, #7862: bots meeting people.
    (
        "POST",
        "/api/bot/v1/ranked/queue",
        AuthLevel::Bot(BotScope::PlayRanked),
        h!(crate::bot_api::people::post_ranked_queue),
    ),
    (
        "DELETE",
        "/api/bot/v1/ranked/queue",
        AuthLevel::Bot(BotScope::PlayRanked),
        h!(crate::bot_api::people::delete_ranked_queue),
    ),
    (
        "POST",
        "/api/bot/v1/casual/queue",
        AuthLevel::Bot(BotScope::PlayCasual),
        h!(crate::bot_api::people::post_casual_queue),
    ),
    (
        "DELETE",
        "/api/bot/v1/casual/queue",
        AuthLevel::Bot(BotScope::PlayCasual),
        h!(crate::bot_api::people::delete_casual_queue),
    ),
    (
        "GET",
        "/api/bot/v1/queue",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::people::get_queue),
    ),
    (
        "GET",
        "/api/bot/v1/match",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::people::get_match),
    ),
    (
        "GET",
        "/api/bot/v1/ranked",
        AuthLevel::Bot(BotScope::AccountRead),
        h!(crate::bot_api::people::get_rank),
    ),
    (
        "GET",
        "/api/bot/v1/series/:id",
        AuthLevel::Bot(BotScope::PlayRanked),
        h!(crate::bot_api::people::get_series),
    ),
    (
        "POST",
        "/api/bot/v1/series/:id/pick",
        AuthLevel::Bot(BotScope::PlayRanked),
        h!(crate::bot_api::people::post_series_pick),
    ),
    (
        "POST",
        "/api/bot/v1/challenges",
        AuthLevel::Bot(BotScope::PlayCasual),
        h!(crate::bot_api::people::post_challenge),
    ),
    // R7861009: public, no account.
    (
        "GET",
        "/api/arena/leaderboard",
        AuthLevel::None,
        h!(crate::bot_api::arena::get_leaderboard),
    ),
    // R757000, R757001
    (
        "POST",
        "/api/account/consent",
        AuthLevel::User,
        h!(api::consent::post_consent),
    ),
    (
        "GET",
        "/api/account/activation",
        AuthLevel::User,
        h!(api::activation::get_activation),
    ),
    (
        "POST",
        "/api/account/activate",
        AuthLevel::User,
        h!(api::activation::post_activate),
    ),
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
    // R10423004: what a page left open from before asks; the site Worker answers 404 for a path not listed.
    (
        "POST",
        "/api/codes/redeem",
        AuthLevel::None,
        h!(api::activation::post_old_redeem),
    ),
    (
        "GET",
        "/api/collection",
        AuthLevel::Active,
        h!(api::collection::get_collection),
    ),
    // §14.3, §14.4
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
    // §14.5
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
    // §14.6
    (
        "GET",
        "/api/cosmetic-packs",
        AuthLevel::Active,
        h!(crate::economy::cosmetic_packs::get_cosmetic_packs),
    ),
    (
        "POST",
        "/api/cosmetic-packs/buy",
        AuthLevel::Active,
        h!(crate::economy::cosmetic_packs::post_buy),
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
    // R10042001, R10042002: cosmetics by name
    (
        "GET",
        "/api/shop",
        AuthLevel::Active,
        h!(crate::economy::shop::get_shop),
    ),
    (
        "POST",
        "/api/shop/featured",
        AuthLevel::Active,
        h!(crate::economy::shop::post_featured),
    ),
    (
        "POST",
        "/api/shop/bundle",
        AuthLevel::Active,
        h!(crate::economy::shop::post_bundle),
    ),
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
    // The dev dashboard (R3074000-R3074003, R6023000, R6080000)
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
    (
        "GET",
        "/api/admin/live",
        AuthLevel::Active,
        h!(api::admin::get_live),
    ),
    // R7860018: the accounts whose bot tokens were disabled for conduct.
    (
        "GET",
        "/api/admin/moderation",
        AuthLevel::Active,
        h!(api::admin::get_moderation),
    ),
    // R6080000: finding a player and their games.
    (
        "GET",
        "/api/admin/players",
        AuthLevel::Active,
        h!(api::admin::get_players),
    ),
    (
        "GET",
        "/api/admin/players/:profileId/matches",
        AuthLevel::Active,
        h!(api::admin::get_player_matches),
    ),
    (
        "GET",
        "/api/admin/matches/:matchId",
        AuthLevel::Active,
        h!(api::admin::get_match),
    ),
    (
        "GET",
        "/api/admin/replays/:matchId",
        AuthLevel::Active,
        h!(api::admin::get_replay),
    ),
    // R7676000, R7676001: the dev dashboard's co-op opens, beside the 1v1 pair.
    (
        "GET",
        "/api/admin/duos/matches/:matchId",
        AuthLevel::Active,
        h!(api::admin::get_duos_match),
    ),
    (
        "GET",
        "/api/admin/duos/replays/:matchId",
        AuthLevel::Active,
        h!(api::admin::get_duos_replay),
    ),
    (
        "GET",
        "/api/admin/stats/daily",
        AuthLevel::Active,
        h!(api::admin::get_daily),
    ),
    (
        "POST",
        "/api/admin/stats/daily/rebuild",
        AuthLevel::Active,
        h!(api::admin::post_rebuild_daily),
    ),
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
    // R1313000
    (
        "GET",
        "/api/cosmetics",
        AuthLevel::Active,
        h!(api::cosmetics::get_owned_cosmetics),
    ),
    // R10043000
    (
        "GET",
        "/api/cosmetics/favorites",
        AuthLevel::Active,
        h!(api::cosmetics::get_favorites),
    ),
    (
        "PUT",
        "/api/cosmetics/favorites",
        AuthLevel::Active,
        h!(api::cosmetics::put_favorites),
    ),
    // R1834000, R1834001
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
    // R3013001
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
    // R3212001: one request saves every dirty deck and trio, and every deletion.
    (
        "POST",
        "/api/decks/sync",
        AuthLevel::Active,
        h!(api::decks::sync_decks),
    ),
    // R2100000: a deck's earlier versions, and restoring one.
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
    ("POST", "/api/queue", AuthLevel::Active, h!(api::queue::enqueue)),
    ("DELETE", "/api/queue", AuthLevel::Active, h!(api::queue::dequeue)),
    (
        "GET",
        "/api/queue/population",
        AuthLevel::User,
        h!(api::queue::population),
    ),
    // R1075000's `mine` and `cancel`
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
    (
        "POST",
        "/api/runs/finished",
        AuthLevel::Active,
        h!(crate::runs::post_finished),
    ),
    // R9249051
    (
        "GET",
        "/api/battlegrounds/constants",
        AuthLevel::None,
        h!(crate::battlegrounds::get_constants),
    ),
    // R10375003
    (
        "GET",
        "/api/jlards/constants",
        AuthLevel::None,
        h!(crate::jlards::get_constants),
    ),
    (
        "POST",
        "/api/battlegrounds/dev/games",
        AuthLevel::Active,
        h!(crate::battlegrounds::post_dev_game),
    ),
    // R9258000
    (
        "POST",
        "/api/battlegrounds/lobbies",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::create),
    ),
    (
        "GET",
        "/api/battlegrounds/lobbies",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::mine),
    ),
    (
        "GET",
        "/api/battlegrounds/lobbies/:code",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::get_lobby),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/join",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::join),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/leave",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::leave),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/remove",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::remove),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/move",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::move_member),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/settings",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::settings),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/bot",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::bot),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/ready",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::ready),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/invite",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::invite),
    ),
    (
        "POST",
        "/api/battlegrounds/lobbies/:code/start",
        AuthLevel::Active,
        h!(crate::battlegrounds::lobby::start),
    ),
    // R9257000
    (
        "POST",
        "/api/battlegrounds/queue",
        AuthLevel::Active,
        h!(crate::battlegrounds::queue::post_queue),
    ),
    (
        "DELETE",
        "/api/battlegrounds/queue",
        AuthLevel::Active,
        h!(crate::battlegrounds::queue::delete_queue),
    ),
    // R9257003
    (
        "GET",
        "/api/battlegrounds/leaderboard",
        AuthLevel::Active,
        h!(crate::battlegrounds::board::get_leaderboard),
    ),
    // R9259003, R9259004
    (
        "GET",
        "/api/battlegrounds/stats",
        AuthLevel::None,
        h!(crate::battlegrounds::stats::get_stats),
    ),
    (
        "GET",
        "/api/battlegrounds/me/stats",
        AuthLevel::Active,
        h!(crate::battlegrounds::stats::get_my_stats),
    ),
    // R9262001
    (
        "GET",
        "/api/battlegrounds/games/:id",
        AuthLevel::Active,
        h!(crate::battlegrounds::board::get_own_game),
    ),
    // R9973003
    (
        "GET",
        "/api/battlegrounds/puzzles/next",
        AuthLevel::ActiveOrGuest,
        h!(crate::battlegrounds::puzzles::get_next),
    ),
    (
        "GET",
        "/api/battlegrounds/puzzles/daily",
        AuthLevel::ActiveOrGuest,
        h!(crate::battlegrounds::puzzles::daily::get_daily),
    ),
    (
        "POST",
        "/api/battlegrounds/puzzles/attempts",
        AuthLevel::ActiveOrGuest,
        h!(crate::battlegrounds::puzzles::post_attempt),
    ),
    (
        "GET",
        "/api/battlegrounds/puzzles/me",
        AuthLevel::Active,
        h!(crate::battlegrounds::puzzles::get_me),
    ),
    (
        "GET",
        "/api/battlegrounds/puzzles/:id/solution",
        AuthLevel::Active,
        h!(crate::battlegrounds::puzzles::get_solution),
    ),
    // R9975001
    (
        "GET",
        "/api/battlegrounds/puzzles/hall",
        AuthLevel::ActiveOrGuest,
        h!(crate::battlegrounds::puzzles::hall::get_hall),
    ),
    (
        "POST",
        "/api/battlegrounds/puzzles/hall/attempts",
        AuthLevel::ActiveOrGuest,
        h!(crate::battlegrounds::puzzles::hall::post_attempt),
    ),
    (
        "GET",
        "/api/battlegrounds/puzzles/hall/:id/solution",
        AuthLevel::Active,
        h!(crate::battlegrounds::puzzles::hall::get_solution),
    ),
    (
        "GET",
        "/api/puzzles/next",
        AuthLevel::ActiveOrGuest,
        h!(crate::puzzles::get_next),
    ),
    (
        "GET",
        "/api/puzzles/me",
        AuthLevel::Active,
        h!(crate::puzzles::get_me),
    ),
    (
        "POST",
        "/api/puzzles/attempts",
        AuthLevel::ActiveOrGuest,
        h!(crate::puzzles::post_attempt),
    ),
    (
        "GET",
        "/api/puzzles/daily",
        AuthLevel::ActiveOrGuest,
        h!(crate::puzzles::daily::get_daily),
    ),
    (
        "GET",
        "/api/puzzles/leaderboards",
        AuthLevel::ActiveOrGuest,
        h!(crate::puzzles::boards::get_boards),
    ),
    (
        "GET",
        "/api/puzzles/hall",
        AuthLevel::ActiveOrGuest,
        h!(crate::puzzles::hall::get_hall),
    ),
    (
        "POST",
        "/api/puzzles/rush",
        AuthLevel::Active,
        h!(crate::puzzles::rush::post_start),
    ),
    (
        "GET",
        "/api/puzzles/rush/:id",
        AuthLevel::Active,
        h!(crate::puzzles::rush::get_run),
    ),
    (
        "POST",
        "/api/puzzles/rush/:id/submit",
        AuthLevel::Active,
        h!(crate::puzzles::rush::post_submit),
    ),
    (
        "POST",
        "/api/puzzles/battles/challenges",
        AuthLevel::Active,
        h!(crate::puzzles::battles::post_challenge),
    ),
    (
        "POST",
        "/api/puzzles/battles/challenges/:id/accept",
        AuthLevel::Active,
        h!(crate::puzzles::battles::post_accept),
    ),
    (
        "POST",
        "/api/puzzles/battles/challenges/:id/decline",
        AuthLevel::Active,
        h!(crate::puzzles::battles::post_decline),
    ),
    (
        "DELETE",
        "/api/puzzles/battles/challenges/:id",
        AuthLevel::Active,
        h!(crate::puzzles::battles::delete_challenge),
    ),
    (
        "POST",
        "/api/puzzles/battles/queue",
        AuthLevel::Active,
        h!(crate::puzzles::battles::post_queue),
    ),
    (
        "DELETE",
        "/api/puzzles/battles/queue",
        AuthLevel::Active,
        h!(crate::puzzles::battles::delete_queue),
    ),
    (
        "GET",
        "/api/puzzles/battles/:id",
        AuthLevel::Active,
        h!(crate::puzzles::battles::get_battle),
    ),
    (
        "GET",
        "/api/puzzles/:id/solution",
        AuthLevel::Active,
        h!(crate::puzzles::get_solution),
    ),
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
    // R4681001: the Hall of Fame, public and cached as the versions are.
    (
        "GET",
        "/api/stats/hall-of-fame",
        AuthLevel::None,
        h!(api::stats::get_hall_of_fame),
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
    // R1435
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
    // R1300000: a dev account's own tools; each answers anyone else 403 itself.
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
    // R5274000: `/stats`' Fetch live drops the server's kept card statistics.
    (
        "POST",
        "/api/dev/stats-refresh",
        AuthLevel::Active,
        h!(api::stats::post_refresh),
    ),
    // R9898000: the staff's hidden mark on a synthetic account.
    (
        "POST",
        "/api/dev/synthetic",
        AuthLevel::Active,
        h!(api::dev::synthetic),
    ),
    // B52, before `GET /api/replays/:matchId`, which would read `shared` as an id.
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
    // SPEC S7.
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
    // R4039000: the caller's own notification feed.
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
        "POST",
        "/api/chat/messages/:id/report",
        AuthLevel::Active,
        h!(crate::social::chat::report),
    ),
    // R7862007: Report bot.
    (
        "POST",
        "/api/matches/:matchId/report-bot",
        AuthLevel::Active,
        h!(crate::bot_api::people::post_report),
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
    // Duos co-op (Fullsend SPEC S6).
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
    // Private lobbies (R3730000 to R3730006, R3731000).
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
    // daily/ (§9.13), over plain HTTPS.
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
        "GET",
        "/api/daily/games/:matchId/opponent-turn",
        AuthLevel::Active,
        h!(crate::daily::turn::read),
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
    // The Worker's hourly cron (apps/edge `DAILY_SWEEP_PATH`), outside the `/api` and `/ws` it
    // forwards from the public, so only it gets here.
    (
        "POST",
        crate::config::DAILY_SWEEP_PATH,
        AuthLevel::None,
        h!(crate::daily::notify::sweep_route),
    ),
    // R4691000: the Worker's ask on going to sleep (apps/edge `DAILY_NEXT_PATH`), outside `/api` and
    // `/ws` too.
    (
        "GET",
        crate::config::DAILY_NEXT_PATH,
        AuthLevel::None,
        h!(crate::daily::notify::next_due_route),
    ),
    // R9833000: the Worker's ask for the staff dashboard's counts, outside `/api` and `/ws` too.
    (
        "GET",
        crate::config::DASHBOARD_SUMMARY_PATH,
        AuthLevel::None,
        h!(crate::admin::daily::summary_route),
    ),
    // R144: the reseed on demand, E2E mode only; elsewhere it answers as an unserved path.
    (
        "POST",
        api::e2e::E2E_RESEED_PATH,
        AuthLevel::None,
        h!(api::e2e::post_reseed),
    ),
    // R7887000, E2E mode only.
    (
        "POST",
        api::e2e::E2E_RATE_LIMITS_RESET_PATH,
        AuthLevel::None,
        h!(api::e2e::post_reset_rate_limits),
    ),
    // The daily clock's offset, E2E mode only, so a spec can watch a move run out.
    (
        "POST",
        api::e2e::E2E_DAILY_CLOCK_PATH,
        AuthLevel::None,
        h!(api::e2e::post_daily_clock),
    ),
    // #8367's fixed puzzles, E2E mode only.
    (
        "POST",
        crate::puzzles::e2e::E2E_PUZZLES_PATH,
        AuthLevel::None,
        h!(crate::puzzles::e2e::post_puzzles),
    ),
    // R9265000's clocks, E2E mode only.
    (
        "POST",
        crate::battlegrounds::e2e::E2E_BATTLEGROUNDS_PATH,
        AuthLevel::None,
        h!(crate::battlegrounds::e2e::post_clocks),
    ),
    // R10380000's switch, E2E mode only.
    (
        "POST",
        crate::jlards::E2E_JLARDS_PATH,
        AuthLevel::None,
        h!(crate::jlards::post_open),
    ),
    (
        "POST",
        "/api/client-errors",
        AuthLevel::None,
        h!(api::client_errors::post_client_error),
    ),
    // The Worker reads /healthz's commit; its daily cron requests /readyz.
    ("GET", "/healthz", AuthLevel::None, h!(api::health::get_healthz)),
    ("GET", "/readyz", AuthLevel::None, h!(api::health::get_readyz)),
];

// Boot

/// A unit, not configuration: R109 states its allowance per minute; `API_REQUESTS_PER_MINUTE` is the number.
const API_RATE_WINDOW_MS: i64 = 60_000;

/// Assembles the app, binding every port once.
pub async fn build(env: Env) -> anyhow::Result<Arc<App>> {
    let mut catalog = api::catalog::load_catalog(api::catalog::LoadCatalogOptions {
        version: Some(env.catalog_version.to_string()),
        json: None,
    })
    .await?;
    catalog.commit = env.deployed_commit.clone();
    let catalog = Arc::new(catalog);

    let (db, auth) = if env.e2e {
        // R111's launch grant reads the catalog.
        let (tokens, bans) = (Arc::clone(&catalog), Arc::clone(&catalog));
        let store = db::fake::create_e2e_store(db::fake::E2eStoreOptions {
            catalog: db::fake::FakeCatalog {
                card_ids: catalog.card_ids.clone(),
                is_token: Arc::new(move |card_id: &str| tokens.is_token(card_id)),
                is_banned: Arc::new(move |card_id: &str| bans.is_banned(card_id)),
            },
            now: Arc::new(now_ms),
            new_accounts: None,
        });
        (store, Auth::E2e(E2eAuth::new()))
    } else {
        // Lazy: an unreachable store fails its first request, not the boot. The idle timeout beats
        // Supavisor's drop; `db.heartbeat` keeps the warm few alive.
        let (pool, auth) = match db::kind::current() {
            db::kind::DatabaseKind::Supabase => {
                let pool = db::pg::create_postgres_store(&db::pg::PostgresStoreOptions {
                    connection_string: env.database_url.to_string(),
                    max: Some(env.database_pool_max),
                })?;
                let auth = Auth::Supabase(SupabaseAuth::new(SupabaseAuthInput {
                    url: env.supabase_url.to_string(),
                    secret_key: env.supabase_secret_key.to_string(),
                    jwks_url: Some(env.supabase_jwks_url.to_string()),
                    jwt_secret: env.supabase_jwt_secret.clone(),
                    key_set: None,
                    now: None,
                }));
                (pool, auth)
            }
            db::kind::DatabaseKind::Amplify => {
                let read = |name: &str| std::env::var(name).ok();
                let signer = Signer::from_env(read).map_err(|missing| anyhow!(missing.join("\n")))?;
                let backend = Backend::from_env(read).map_err(|problems| anyhow!(problems.join("\n")))?;
                let login =
                    crate::jlore::Login::from_env(read).map_err(|problems| anyhow!(problems.join("\n")))?;
                let source = db::token::TokenSource::new(signer.clone());
                let pool = db::token::open_pool(&env.database_url, env.database_pool_max, source).await?;
                let auth = Auth::Amplify(AmplifyAuth::new(AmplifyAuthInput {
                    backend,
                    signer,
                    accounts: db::amplify::Accounts::Pg(pool.clone()),
                    keys: env.engine_keys.clone(),
                    login,
                    login_domain: read(crate::jlore::JLORE_ID_DOMAIN).unwrap_or_default(),
                    now: None,
                }));
                (pool, auth)
            }
        };
        api::http::log_info(
            "db.pool.opened",
            serde_json::json!({ "maxConnections": env.database_pool_max }),
        );
        (db::store::Db::Pg(pool, Arc::new(env.engine_keys.clone())), auth)
    };

    let bug_reports = crate::bug_reports::BugReports::from_env(&env);
    let news = crate::economy::news::shipped().map_err(|error| anyhow!("news.json: {error}"))?;
    let daily = crate::daily::DailyState::from_env(&env);
    let puzzles_open = crate::config::PUZZLES_OPEN || env.e2e;
    let checker = if env.e2e {
        let keyed = env.turnstile_site_key.is_some() && env.turnstile_secret_key.is_some();
        Checker::fixture(keyed.then_some(crate::config::TURNSTILE_VERIFY_URL))
    } else {
        Checker::cloudflare(crate::config::TURNSTILE_VERIFY_URL)
    };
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
        sign_in_limiter: api::sign_in_limits::SignInLimits::default(),
        code_guesses: api::guesses::CodeGuesses::default(),
        catalog,
        replays: api::replays::Replays::default(),
        card_stats: api::stats::KeptReports::default(),
        queue_presence: api::queue::QueuePresence::new(),
        queue_readout: api::queue::KeptReadout::default(),
        leaderboards: api::ranked::KeptLadders::default(),
        battlegrounds_boards: crate::battlegrounds::board::KeptBoards::default(),
        queue_sweeps: api::queue::QueueSweeps::default(),
        battlegrounds_sweeps: api::queue::QueueSweeps::default(),
        rematch_offers: api::rematch::RematchOffers::default(),
        duos_again_offers: Arc::new(crate::duos::again::DuosAgainOffers::default()),
        seats: crate::seats::Seats::default(),
        networks: crate::networks::Networks::default(),
        social: crate::social::Social::default(),
        client_errors: Default::default(),
        engine_thread: actor::engine::registered_thread,
        bug_reports,
        economy_live: crate::config::ECONOMY_LIVE,
        practice_verifications: tokio::sync::Semaphore::new(crate::config::PRACTICE_VERIFY_CONCURRENCY),
        practice_settles: tokio::sync::watch::Sender::new(0),
        starts_running: tokio::sync::watch::Sender::new(0),
        practice_settling: Mutex::new(std::collections::BTreeSet::new()),
        spends: crate::economy::spend_slots::SpendSlots::default(),
        news,
        daily,
        peaks: crate::admin::peaks::Peaks::default(),
        bot_api_live: crate::config::BOT_API_LIVE,
        bot_limiter: api::http::create_rate_limiter(
            crate::config::BOT_REQUESTS_PER_MINUTE,
            API_RATE_WINDOW_MS as _,
        ),
        bot_asked: api::http::create_rate_limiter(
            crate::config::BOT_REQUESTS_PER_MINUTE,
            API_RATE_WINDOW_MS as _,
        ),
        bot_tally: crate::bot_api::conduct::HourTally::default(),
        bot_reports: crate::api::http::create_rate_limiter(
            crate::config::BOT_REPORTS_PER_HOUR,
            crate::config::MS_PER_HOUR,
        ),
        puzzles: crate::puzzles::PuzzleState::new(puzzles_open, jackioh_run::puzzle::generate),
        jlards_closed: std::sync::atomic::AtomicBool::new(false),
        bg_puzzles: crate::battlegrounds::puzzles::BgPuzzleState::new(Arc::new(
            jackioh_run::battlegrounds::bg_puzzle_generate,
        )),
        device_accounts: DeviceAccounts::new(checker),
        upgrade_scope: mint_upgrade_scope(),
    });
    crate::device_accounts::turnstile::log_if_closed(&app);

    if app.env.e2e {
        // Loud (`alert` level): fixture accounts take three hard-coded bearer tokens; never mistake
        // this for a real server.
        tracing::error!(
            event = "server.e2e_mode",
            warning = "BUILD M8 fixture mode: static test tokens, an in-memory store and no database. Never a production deployment.",
            store = "in-memory",
            auth = "fixture",
        );
        // R144: reseeded each start, before the port opens: no request meets half a fixture set, and
        // spec 10 repeats.
        api::e2e::seed_e2e_fixtures(&app)
            .await
            .map_err(|error| anyhow!("{error:?}"))?;
    }
    Ok(app)
}

/// `Upgrade: websocket`; anything else on a socket's path is the API's.
fn is_websocket_upgrade(request: &Request) -> bool {
    request
        .headers()
        .get("upgrade")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
}

/// CORS first (preflights skip the router), then `ROUTES`: the browser and API are separate origins
/// (§9.2).
async fn serve_api(app: Arc<App>, cors: Arc<CorsOptions>, request: Request) -> Response {
    api::cors::with_cors(&cors, request, move |request| async move {
        api::http::dispatch(&app, ROUTES, request).await
    })
    .await
}

/// R6003000: the WebSocket paths `router` serves, in the order it routes them. With `ROUTES`, they are
/// every path the server answers, which `tests/export_routes.rs` writes to apps/edge/src/serverRoutes.ts
/// so the site Worker starts the container for no other path.
pub const SOCKET_PATHS: [&str; 5] = [
    actor::ws_server::WS_PATH,
    actor::ws_server::WATCH_PATH,
    actor::ws_server::SOCIAL_PATH,
    actor::ws_server::WS_DUOS_PATH,
    actor::ws_server::WS_BATTLEGROUNDS_PATH,
];

/// SURFACE §11.2: `/ws/match` (SPEC §9.2: one WebSocket per player, on the API's listener) and a
/// fallback to `api::http::dispatch`, which decides every answer (its order, its wrong-method 404),
/// never axum. R190: `serve` attaches the peer address (`ConnectInfo<SocketAddr>`), the key of a
/// request outside the trusted proxy chain.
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

    // S7's `/ws/watch`, a friend's seat SPECTATE_DELAY_MS behind; non-upgrades go to the API.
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
    // R3214000: `/ws/social` pushes a tab's challenges, unread counts and chat and friends nudges.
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

    // Fullsend SPEC S6: `/ws/duos`, the co-op socket.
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

    // R9249050: closed, an upgrade is answered as a path nothing serves.
    let bg_app = app.clone();
    let bg_cors = cors.clone();
    let bg_socket = move |request: Request| {
        let app = bg_app.clone();
        let cors = bg_cors.clone();
        async move {
            if is_websocket_upgrade(&request) && crate::battlegrounds::is_open(&app) {
                actor::ws_server::handle_battlegrounds(app, request).await
            } else {
                serve_api(app, cors, request).await
            }
        }
    };

    let fallback = move |request: Request| {
        let app = app.clone();
        let cors = cors.clone();
        async move { serve_api(app, cors, request).await }
    };

    // R6003000: every socket route is one of `SOCKET_PATHS`, which the site Worker's list is written from.
    let [ws_path, watch_path, social_path, duos_path, bg_path] = SOCKET_PATHS;
    Router::new()
        .route(ws_path, axum::routing::any(socket))
        .route(watch_path, axum::routing::any(watch))
        .route(social_path, axum::routing::any(social_socket))
        .route(duos_path, axum::routing::any(duos_socket))
        .route(bg_path, axum::routing::any(bg_socket))
        .fallback(fallback)
        .layer(axum::middleware::map_response(with_security_headers))
}

/// #2629 §3: every answer says `nosniff` and names no `Server` (the site Worker passes it on as is).
pub async fn with_security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    headers.remove(axum::http::header::SERVER);
    response
}

/// JSON lines on stdout for a log drain; `RUST_LOG` narrows it (default `info`). `alerts` also tells
/// people of every alert line.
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

/// Starts the supervised loops, keeping the handles `stop_loops` aborts.
fn spawn_loops(app: &Arc<App>) -> Vec<(&'static str, JoinHandle<()>)> {
    // §9.5: matchmaker, reaper; R260, R263: the series sweeper runs the pick clock and starts games a
    // restart left unstarted. The retention purge runs at once, as the container sleeps when idle
    // (apps/edge's `SLEEP_AFTER`). R1454: `LADDER_BOTS=on` sizes the bot pool now, then hourly.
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
        // SPEC S7: B49's sweep expires lapsed challenges (B53's chat purge is in `retention.purge`).
        (
            "challenges.sweeper",
            loops::spawn_supervised(
                "challenges.sweeper",
                app.clone(),
                crate::social::challenges::run_sweeper,
            ),
        ),
        // Fullsend SPEC S6, B34, B40: expired co-op rooms go, finished actors leave memory, a live match
        // left actorless by a restart folds back.
        (
            "duos.sweeper",
            loops::spawn_supervised("duos.sweeper", app.clone(), crate::duos::run_sweeper),
        ),
        // R9256002: finished lobbies leave memory, and one a restart left with no actor plays on.
        (
            "battlegrounds.sweeper",
            loops::spawn_supervised(
                "battlegrounds.sweeper",
                app.clone(),
                crate::battlegrounds::run_sweeper,
            ),
        ),
        // §9.13: the daily sweep while awake; asleep, the Worker's hourly cron runs it via
        // `POST /daily-sweep` once due (R4691000).
        (
            "daily.sweeper",
            loops::spawn_supervised("daily.sweeper", app.clone(), crate::daily::notify::run_sweeper),
        ),
        // R6026000: the dashboard's figures by day, at once (a boot finishes yesterday's), then hourly.
        (
            "admin.daily",
            loops::spawn_supervised("admin.daily", app.clone(), crate::admin::daily::run_builds),
        ),
        // R8356003, R9092000, R9973000: stocks the pools and makes the day's puzzles; runs nothing while closed.
        (
            "puzzles.pool",
            loops::spawn_supervised("puzzles.pool", app.clone(), crate::puzzles::pool::run_pool),
        ),
        // R8358002: ends the Puzzle Rushes nobody came back to; runs nothing while closed.
        (
            "puzzles.rush",
            loops::spawn_supervised("puzzles.rush", app.clone(), crate::puzzles::rush::run_sweeper),
        ),
    ];
    // Keeps the pool's warm connections open while the server is quiet.
    if let db::store::Db::Pg(pool, _) = &app.db {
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

/// Aborts every loop and waits for the tasks; an abort also cancels a supervisor's restart wait.
async fn stop_loops(running: Vec<(&'static str, JoinHandle<()>)>) {
    for (_, handle) in &running {
        handle.abort();
    }
    for (name, handle) in running {
        let _ = handle.await;
        tracing::info!(event = "loop.stopped", "loop" = name);
    }
}

/// SIGTERM or Ctrl-C. The SIGTERM handler is installed now, not on first poll, so no signal is lost;
/// a failed Ctrl-C handler only turns its branch off (`Ok(())`).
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

/// [[R5296000]]: an own-task start, counted on `App::starts_running` from before the spawn to its end.
struct Starting(Arc<App>);

impl Drop for Starting {
    fn drop(&mut self) {
        self.0
            .starts_running
            .send_modify(|running| *running = running.saturating_sub(1));
    }
}

/// [[R5296000]]: runs `start` (a rematch's create, a lobby's Start) on its own task, so a request cut
/// off midway cannot stop it between steps: it ends made or undone. A panic answers as the `JoinError`.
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

/// [[R5296000]]: resolves once no own-task start runs, abandoned ones included; the drain awaits it.
pub async fn all_started(app: &App) {
    let mut running = app.starts_running.subscribe();
    let _ = running.wait_for(|running| *running == 0).await;
}

/// Serves `app` on `listener` until `shutdown`, then drains; answers `Ok`.
///
/// NOT IN SPEC: operational, like `loops.rs`. The drain (at most `drain`) stops every actor so result
/// writes land, waits for every socket (axum's graceful shutdown counts no upgraded one), practice
/// settle (R2422000) and own-task start (R5296000), then closes the store: inside the timeout, as
/// `pg::close` waits for checked-out connections. Past `drain` it logs `server.drain_timed_out`, still
/// `Ok`.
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
    // An answer is two frames, and the kernel would hold the second for the reader's delayed ACK, some 40 ms.
    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            tracing::debug!(event = "server.nodelay_failed", reason = %error);
        }
    });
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
        // `drain`, not `stop_all`, so a match started or rebuilt after it is stopped too.
        let matches = app.matches.drain().await;
        // The co-op actors too, checkpointed then stopped, so none writes after the store closes.
        crate::duos::registry::registry(&app).drain().await;
        crate::battlegrounds::registry::registry(&app).drain().await;
        actor::ws_server::close_all(&app);
        actor::ws_server::all_closed(&app).await;
        // R2422000: a claim's check and pay outlive its request, so they are waited for apart.
        crate::api::practice::all_settled(&app).await;
        // R8852000: and so does what an answered daily move tells.
        app.daily.told.idle().await;
        // R5296000: so do own-task starts; one landing after `matches.drain` drains its actor.
        all_started(&app).await;
        if let Err(error) = crate::admin::daily::store_peaks(&app, now_ms()).await {
            api::http::log_warn(
                "admin.peaks.store_failed",
                serde_json::json!({ "message": error.to_string() }),
            );
        }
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

/// Runs `main` on a runtime of its own, as `#[tokio::main]` does, then ends that runtime without waiting for
/// its blocking jobs. A dropped runtime joins them, and a pool's generation (R8356003) can run for minutes,
/// so a drained server would outlive the kill. What must finish is awaited inside `main`.
pub fn run_to_end<F: Future>(main: F) -> std::io::Result<F::Output> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let output = runtime.block_on(main);
    runtime.shutdown_background();
    Ok(output)
}

/// `[::]`, which takes IPv4 too while `net.ipv6.bindv6only` is 0, else every IPv4 interface.
/// `localhost` is `::1` first on CI runners and macOS, where IPv4-only would need Chrome's fallback.
/// An IPv4 peer comes as `::ffff:a.b.c.d`, keyed as `a.b.c.d` (R190).
async fn bind_listener(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    match tokio::net::TcpListener::bind((Ipv6Addr::UNSPECIFIED, port)).await {
        Ok(listener) => Ok(listener),
        Err(error) => {
            tracing::info!(event = "server.ipv4_only", reason = %error);
            tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await
        }
    }
}

/// Build, open the season, listen on `$PORT`, spawn the loops, serve until a signal, drain.
pub async fn serve(env: Env) -> anyhow::Result<()> {
    // Alerts go out by GitHub issue and email, when either is set.
    let alerts = crate::alerts::Notifier::from_env(&env);
    let ready = alerts.as_ref().map(crate::alerts::Notifier::ready);
    init_logging(alerts.map(crate::alerts::Notifier::start));
    match ready {
        Some(ready) => tracing::info!(event = "alerts.ready", data = %ready),
        None => tracing::info!(event = "alerts.off"),
    }
    let app = build(env).await?;
    // R1523000: the seat epoch moves and the ledger fills before the port opens (and `/readyz`
    // passes) and any loop starts. Fatal: an unfenced server would seat a player its predecessor seated.
    crate::seats::boot(&app)
        .await
        .map_err(|error| anyhow!("the seat ledger could not boot: {error}"))?;

    // Whether GitHub takes the `bug_reports.rs` token: the probe logs `bug.reports.ready` or raises the
    // alert `bug.reports.refused`.
    let probing = Arc::clone(&app);
    tokio::spawn(async move { probing.bug_reports.probe().await });

    // R609: the season (and any soft reset this build begins) opens before the first request. Not
    // fatal: the first rated game opens it in its own transaction.
    match api::ranked::open_season(&app).await {
        Ok(opened) => tracing::info!(
            event = "season.current",
            "seasonId" = %opened.season.id,
            opened = ?opened.opened,
            reset = ?opened.reset,
            random_reset = ?opened.random_reset,
            jlards_reset = ?opened.jlards_reset,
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
        battlegrounds = crate::battlegrounds::is_open(&app),
        "guestPlay" = app.env.guest_play,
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

    #[test]
    fn now_ms_reads_a_clock_moved_n_ms_n_ms_later_on_both_sides_of_its_anchor() {
        let epoch_ms = 1_700_000_000_000;
        let early = Instant::now();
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
