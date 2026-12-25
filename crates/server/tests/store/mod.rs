//! Store contract, migrations and CLI tests.
//! Written once by part 1 (SURFACE §1).

pub mod admin_daily;
pub mod admin_daily_plans;
pub mod admin_plans;
pub mod balance_watch;
pub mod card_stats;
pub mod contract;
pub mod cosmetics_fit;
pub mod cutover_dev_stats;
pub mod invite_clusters;
pub mod match_export;
pub mod migrations_pinned;
pub mod mint_code;
pub mod moderate;
pub mod notifications_plans;
pub mod payout_race;
pub mod player_stats_plans;
pub mod postgres;
pub mod puzzle_boards_plans;
pub mod quest_plans;
pub mod redeem_race;
pub mod round_trips;
pub mod season_start;
pub mod seed_accounts;
pub mod seed_catalog;
pub mod stats_files;
pub mod stats_plans;
pub mod timing_fit;

/// #9323: whether DATABASE_URL names the Amplify-shaped database (tests/db/run.sh runs the suite on both).
/// Its login makes no database and no role, as on a real one, so the three cases that need a superuser to
/// make one run on the Supabase half alone.
pub fn on_amplify() -> bool {
    jackioh_server::db::kind::current() == jackioh_server::db::kind::DatabaseKind::Amplify
}

/// #5717: a test-only key, made fresh for each store, never a deployment's (`ENGINE_SECRET_KEY`).
pub fn test_only_engine_key() -> jackioh_server::seal::EngineKey {
    use ring::rand::SecureRandom;
    let mut key = [0; jackioh_server::config::ENGINE_KEY_BYTES];
    ring::rand::SystemRandom::new().fill(&mut key).expect("random bytes");
    key
}

/// The keys a test's Postgres store seals with: a fresh test-only key.
pub fn test_only_engine_keys() -> std::sync::Arc<jackioh_server::seal::EngineKeys> {
    std::sync::Arc::new(
        jackioh_server::seal::EngineKeys::new(Some(test_only_engine_key()), Vec::new()).expect("one key"),
    )
}
