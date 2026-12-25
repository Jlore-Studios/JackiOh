//! Store contract, migrations and CLI tests.
//! Written once by part 1 (SURFACE §1).

pub mod admin_daily;
pub mod admin_daily_plans;
pub mod admin_plans;
pub mod amplify_accounts;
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
pub fn on_amplify() -> bool {
    jackioh_server::db::kind::current() == jackioh_server::db::kind::DatabaseKind::Amplify
}

/// #9323: the address a superuser signs in at, for what no login of the server's may do: load rows with the
/// triggers off, make a database or a role. The case itself runs as DATABASE_URL's login, which on Amplify is
/// refused whatever the real one is. Supabase's DATABASE_URL is the superuser's already.
pub fn superuser_url(database_url: &str) -> String {
    match std::env::var("DATABASE_SUPERUSER_URL").ok().filter(|url| !url.is_empty()) {
        Some(url) => url,
        None if on_amplify() => {
            panic!("DATABASE_SUPERUSER_URL is not set: DATABASE_URL's login is no superuser on Amplify")
        }
        None => database_url.to_string(),
    }
}

/// Runs `sql` once at `superuser_url`, on a connection of its own.
pub async fn as_superuser(database_url: &str, sql: String) {
    use sqlx::Connection;
    let mut superuser = sqlx::postgres::PgConnection::connect(&superuser_url(database_url))
        .await
        .expect("the superuser's connection");
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&mut superuser)
        .await
        .expect("the superuser's statements");
    superuser.close().await.expect("the superuser's connection closes");
}

/// What the managed service provides before the migrations run, for a database a case makes itself.
pub fn managed_pieces() -> &'static str {
    if on_amplify() {
        include_str!("../sql/00_amplify_stub.sql")
    } else {
        include_str!("../db/bootstrap.sql")
    }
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
