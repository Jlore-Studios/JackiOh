//! Store contract, migrations and CLI tests.
//! Written once by part 1 (SURFACE §1).

pub mod admin_daily;
pub mod admin_daily_plans;
pub mod admin_plans;
pub mod amplify_accounts;
pub mod amplify_copy;
pub mod balance_watch;
pub mod battlegrounds_stats;
pub mod card_stats;
pub mod contract;
pub mod cosmetics_fit;
pub mod cutover_dev_stats;
pub mod invite_clusters;
pub mod jlore_accounts;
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
pub mod ranked_race;
pub mod redeem_race;
pub mod round_trips;
pub mod season_start;
pub mod seed_accounts;
pub mod seed_catalog;
pub mod stats_files;
pub mod stats_plans;
pub mod timing_fit;

/// #9323: tests/db/run.sh runs the suite on both databases.
pub fn on_amplify() -> bool {
    jackioh_server::db::kind::current() == jackioh_server::db::kind::DatabaseKind::Amplify
}

/// #9323: a superuser's address, for what Amplify's login may not do: load rows with the triggers off, make a
/// database or a role.
pub fn superuser_url(database_url: &str) -> String {
    match std::env::var("DATABASE_SUPERUSER_URL").ok().filter(|url| !url.is_empty()) {
        Some(url) => url,
        None if on_amplify() => {
            panic!("DATABASE_SUPERUSER_URL is not set: DATABASE_URL's login is no superuser on Amplify")
        }
        None => database_url.to_string(),
    }
}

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

/// Two decks of the real catalog's first cards, so a match row's game folds.
pub fn real_decks() -> (Vec<String>, Vec<String>) {
    jackioh_cards::register_all();
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    let mut cards = jackioh_cards::CATALOG.values().filter(|def| !def.token).map(|def| def.id.clone());
    (cards.by_ref().take(size).collect(), cards.take(size).collect())
}
