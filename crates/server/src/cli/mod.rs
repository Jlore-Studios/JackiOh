//! The server's command-line tools (SURFACE §11.1), among them the play telemetry's `timing_fit` (R1442),
//! §9.8's `invite_clusters` and the ladder bots' `bot_calibrate` (R748000) and
//! `cosmetics_fit` (R1834006). Each module's `pub async fn run(args: Vec<String>)` is handed the arguments
//! after the subcommand (`main.rs`). Written once by part 1 (SURFACE §1).

pub mod balance_watch;
pub mod bot_calibrate;
pub mod card_stats;
pub mod cosmetics_fit;
pub mod export_records;
pub mod import_dev_records;
pub mod invite_clusters;
pub mod match_export;
pub mod moderate;
pub mod season_start;
pub mod seed_accounts;
pub mod seed_catalog;
pub mod stats_files;
pub mod timing_fit;

use anyhow::{anyhow, bail};

use crate::db::store::Db;

/// The store's connection string, `DATABASE_URL`.
pub fn database_url() -> anyhow::Result<String> {
    let connection_string = crate::db::kind::database_url_from_env();
    if connection_string.is_empty() {
        bail!("DATABASE_URL is not set (see docs/architecture.md, env-var contract).");
    }
    Ok(connection_string)
}

pub(crate) fn is_integer(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0
}

/// #5717: `ENGINE_SECRET_KEY` and `ENGINE_SECRET_KEYS_OLD` from the process environment (`env::parse_engine_keys`),
/// for `migrate` and the CLIs. Unset is no key: a call that seals or opens a game's seed then fails naming it.
pub fn engine_keys() -> anyhow::Result<std::sync::Arc<crate::seal::EngineKeys>> {
    use crate::env::{ENGINE_SECRET_KEY, ENGINE_SECRET_KEYS_OLD, parse_engine_keys};
    let read = |name: &str| std::env::var(name).ok();
    parse_engine_keys(
        read(ENGINE_SECRET_KEY).as_deref(),
        read(ENGINE_SECRET_KEYS_OLD).as_deref(),
    )
    .map(std::sync::Arc::new)
    .map_err(|problems| anyhow!("{}", problems.join("\n")))
}

/// One connection, wrapped as the `Db` every store call takes.
pub async fn connect_one(connection_string: &str) -> anyhow::Result<Db> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(crate::db::token::connect_options(connection_string).await?)
        .await
        .map_err(|error| anyhow!("{error}"))?;
    Ok(Db::Pg(pool, engine_keys()?))
}
