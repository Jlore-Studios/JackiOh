//! Test `App` builder (SURFACE §11.2): fake store, fixture auth provider and R144's end-to-end fixtures.

use std::sync::{Arc, LazyLock, Mutex};

use futures_util::FutureExt;
use indexmap::IndexMap;

use jackioh_run::battlegrounds::{BgContent, BgGenerated, BgPuzzleRefused};
use jackioh_run::puzzle::{Generated, GoalFamily, Refused, Tier};
use jackioh_server::api::catalog::{Catalog, LoadCatalogOptions, load_catalog};
use jackioh_server::app::{self, App};
use jackioh_server::auth::{Auth, E2eAuth, E2eDeletion};
use jackioh_server::env::Env;

// The fixtures (`e2e/support/config.ts`, SURFACE §11.3)

pub const TEST_CATALOG_VERSION: &str = jackioh_cards::CATALOG_VERSION;

/// Unit conversion, not configuration (`app.rs`'s `API_RATE_WINDOW_MS`): R109's allowance is per minute.
pub const API_RATE_WINDOW_MS: i64 = 60_000;

/// R190: the tests' proxy depth (`json_request` writes one entry).
const TEST_TRUSTED_PROXY_HOPS: &str = "1";

/// End-to-end mode's placeholders (`app::load_server_env`), `NODE_ENV=test`, one trusted proxy hop,
/// then `overrides`.
pub fn test_env(overrides: &[(&str, &str)]) -> Env {
    let mut source: IndexMap<String, String> = IndexMap::new();
    source.insert("E2E".to_string(), "1".to_string());
    source.insert("NODE_ENV".to_string(), "test".to_string());
    source.insert("TRUSTED_PROXY_HOPS".to_string(), TEST_TRUSTED_PROXY_HOPS.to_string());
    for (key, value) in overrides {
        source.insert((*key).to_string(), (*value).to_string());
    }
    app::load_server_env(&source).unwrap_or_else(|error| panic!("the test environment: {error:#}"))
}

pub struct TestAppOptions {
    /// End-to-end mode (`env.e2e`, R143 seeds, R144 fixtures; SURFACE §11.2). True by default.
    pub e2e: bool,
    pub env: Vec<(String, String)>,
    pub catalog: Option<Catalog>,
    /// Leave the store empty: no fixture accounts (R144).
    pub skip_fixtures: bool,
    pub deletion: Option<E2eDeletion>,
    /// A previous app's store, for a restart over it (19.6's series recovery); R144's reseed would
    /// wipe it, so no fixtures are written.
    pub db: Option<jackioh_server::db::store::Db>,
    /// #3727: the daily games' player mail goes to this Resend-shaped endpoint under a test key.
    pub mail_api: Option<String>,
    /// #3727: a VAPID pair (base64url private, public) for the daily games' push.
    pub push_keys: Option<(String, String)>,
    /// #10417: where a Turnstile token is checked; an address nothing answers at by default.
    pub turnstile_url: Option<String>,
}

impl Default for TestAppOptions {
    fn default() -> TestAppOptions {
        TestAppOptions {
            e2e: true,
            env: Vec::new(),
            catalog: None,
            skip_fixtures: false,
            deletion: None,
            db: None,
            mail_api: None,
            push_keys: None,
            turnstile_url: None,
        }
    }
}

pub async fn test_app() -> Arc<App> {
    test_app_with(TestAppOptions::default()).await
}

pub async fn test_app_with(options: TestAppOptions) -> Arc<App> {
    let overrides: Vec<(&str, &str)> =
        options.env.iter().map(|(key, value)| (key.as_str(), value.as_str())).collect();
    let mut env = test_env(&overrides);
    // Outside end-to-end mode `load_env` would demand Supabase and Postgres.
    env.e2e = options.e2e;
    let catalog = catalog_for(options.catalog, &env);

    let auth = E2eAuth::new();
    auth.set_deletion(options.deletion.unwrap_or(E2eDeletion::Deletes));

    let restarted = options.db.is_some();
    // The store stamps rows (and counts §9.4's activation window) on the test's clock, which a paused
    // tokio moves, not the wall clock.
    let db = options.db.unwrap_or_else(|| {
        use jackioh_server::db::fake::{FakeData, default_new_account_settings};
        let data = FakeData::new(Arc::new(app::now_ms), default_new_account_settings(), None);
        jackioh_server::db::store::Db::Fake(Arc::new(tokio::sync::Mutex::new(data)))
    });
    let mailer = options.mail_api.map(|api| jackioh_server::daily::Mailer {
        http: reqwest::Client::new(),
        api,
        key: "re_test_player_mail".to_string(),
    });
    let push = options.push_keys.map(|(private, public)| {
        jackioh_server::daily::webpush::PushKeys::from_base64url(&private, &public)
            .unwrap_or_else(|error| panic!("the test's VAPID pair: {error}"))
    });
    let puzzles_open = jackioh_server::config::PUZZLES_OPEN || env.e2e;
    let app = Arc::new(App {
        env,
        db,
        auth: Auth::E2e(auth),
        matches: jackioh_server::actor::registry::Registry::new(),
        limiter: jackioh_server::api::http::create_rate_limiter(
            jackioh_server::config::API_REQUESTS_PER_MINUTE as _,
            API_RATE_WINDOW_MS as _,
        ),
        known_profiles: jackioh_server::api::http::KnownProfiles::default(),
        route_health: jackioh_server::api::http::RouteHealth::default(),
        sign_in_limiter: jackioh_server::api::sign_in_limits::SignInLimits::default(),
        code_guesses: jackioh_server::api::guesses::CodeGuesses::default(),
        catalog,
        replays: jackioh_server::api::replays::Replays::default(),
        card_stats: jackioh_server::api::stats::KeptReports::default(),
        queue_presence: jackioh_server::api::queue::QueuePresence::new(),
        queue_readout: jackioh_server::api::queue::KeptReadout::default(),
        leaderboards: jackioh_server::api::ranked::KeptLadders::default(),
        battlegrounds_boards: jackioh_server::battlegrounds::board::KeptBoards::default(),
        queue_sweeps: jackioh_server::api::queue::QueueSweeps::default(),
        battlegrounds_sweeps: jackioh_server::api::queue::QueueSweeps::default(),
        rematch_offers: jackioh_server::api::rematch::RematchOffers::default(),
        duos_again_offers: Arc::new(jackioh_server::duos::again::DuosAgainOffers::default()),
        networks: Default::default(),
        seats: jackioh_server::seats::Seats::default(),
        social: jackioh_server::social::Social::default(),
        client_errors: jackioh_server::api::client_errors::ClientErrors::default(),
        engine_thread: test_engine_thread,
        bug_reports: jackioh_server::bug_reports::BugReports::recording(),
        economy_live: jackioh_server::config::ECONOMY_LIVE,
        practice_verifications: tokio::sync::Semaphore::new(
            jackioh_server::config::PRACTICE_VERIFY_CONCURRENCY,
        ),
        practice_settles: tokio::sync::watch::Sender::new(0),
        starts_running: tokio::sync::watch::Sender::new(0),
        practice_settling: Mutex::new(std::collections::BTreeSet::new()),
        spends: jackioh_server::economy::spend_slots::SpendSlots::default(),
        news: jackioh_server::economy::news::shipped().expect("news.json passes news::parse"),
        daily: jackioh_server::daily::DailyState::new(mailer, push),
        peaks: jackioh_server::admin::peaks::Peaks::default(),
        bot_api_live: jackioh_server::config::BOT_API_LIVE,
        bot_limiter: jackioh_server::api::http::create_rate_limiter(
            jackioh_server::config::BOT_REQUESTS_PER_MINUTE,
            API_RATE_WINDOW_MS as _,
        ),
        bot_asked: jackioh_server::api::http::create_rate_limiter(
            jackioh_server::config::BOT_REQUESTS_PER_MINUTE,
            API_RATE_WINDOW_MS as _,
        ),
        bot_tally: jackioh_server::bot_api::conduct::HourTally::default(),
        bot_reports: jackioh_server::api::http::create_rate_limiter(
            jackioh_server::config::BOT_REPORTS_PER_HOUR,
            jackioh_server::config::MS_PER_HOUR,
        ),
        puzzles: jackioh_server::puzzles::PuzzleState::new(puzzles_open, refuse_puzzle),
        bg_puzzles: jackioh_server::battlegrounds::puzzles::BgPuzzleState::new(Arc::new(refuse_bg_puzzle)),
        jlards_closed: std::sync::atomic::AtomicBool::new(false),
        device_accounts: jackioh_server::device_accounts::DeviceAccounts::new(
            jackioh_server::device_accounts::turnstile::Checker::cloudflare(
                options.turnstile_url.unwrap_or_else(|| "http://127.0.0.1:1".to_string()),
            ),
        ),
        upgrade_scope: jackioh_server::app::mint_upgrade_scope(),
    });
    app.puzzles.daily.set_generator(Arc::new(refuse_puzzle));
    if options.e2e && !options.skip_fixtures && !restarted {
        jackioh_server::api::e2e::seed_e2e_fixtures(&app)
            .await
            .unwrap_or_else(|error| panic!("R144's reseed: {error:?}"));
    }
    app
}

/// The shipped catalog with no commit, parsed once for the process (#8780): a parse for each app took 121 ms
/// and kept 3 MB until the process ended. `LazyLock`, not a tokio cell: a paused runtime idling on a cell
/// another thread holds moves its clock on. `load_catalog` never waits, so one poll finishes it.
static SHIPPED_CATALOG: LazyLock<Arc<Catalog>> = LazyLock::new(|| {
    let options = LoadCatalogOptions { version: Some(TEST_CATALOG_VERSION.to_string()), json: None };
    let loaded = load_catalog(options).now_or_never().expect("load_catalog never waits");
    Arc::new(loaded.unwrap_or_else(|error| panic!("the catalog: {error}")))
});

/// The app's catalog: the shared one, or its own copy for a passed catalog, a deployed commit or another
/// version.
fn catalog_for(passed: Option<Catalog>, env: &Env) -> Arc<Catalog> {
    let commit = env.deployed_commit.clone();
    let own = match passed {
        Some(mut catalog) => {
            if catalog.commit.is_none() {
                catalog.commit = commit;
            }
            catalog
        }
        None => {
            let shared = &*SHIPPED_CATALOG;
            if commit.is_none() && shared.version == env.catalog_version {
                return Arc::clone(shared);
            }
            Catalog { commit, version: env.catalog_version.to_string(), ..Catalog::clone(shared) }
        }
    };
    Arc::new(own)
}

/// #1035, R767000: sets the calling thread's registered cards on the blocking pool thread.
fn test_engine_thread() -> Box<dyn FnOnce() + Send> {
    let overrides = jackioh_engine::testkit::thread_overrides();
    Box::new(move || {
        jackioh_cards::register_all();
        overrides.install();
    })
}

/// Why a test app's puzzle generator refuses every seed.
pub const TEST_PUZZLE_REFUSAL: &str = "a test app generates no puzzle";

/// The test apps' puzzle generator. The real one can run for ten minutes on an unlucky seed (R8356003), and a
/// test whose server started it would wait it out: the test's runtime joins its blocking jobs as it drops.
fn refuse_puzzle(_: &str, _: Tier, _: GoalFamily, _: &str) -> Result<Generated, Refused> {
    Err(Refused { reason: TEST_PUZZLE_REFUSAL.to_string(), candidates: 0, nodes: 0, dropped: Vec::new() })
}

/// R9973000: `refuse_puzzle` for Battlegrounds puzzles, whose generator takes seconds to minutes.
fn refuse_bg_puzzle(_: &str, _: Tier, _: &BgContent) -> Result<BgGenerated, BgPuzzleRefused> {
    Err(BgPuzzleRefused { reason: TEST_PUZZLE_REFUSAL.to_string(), lobbies: 0, steps: 0, fights: 0 })
}
