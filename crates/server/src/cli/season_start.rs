//! Admin script: opens the build's season (R609), the same path the server takes at boot.
//!
//! A season is named by the minor version of the newest patch (R375), so the first deploy of a new minor
//! version starts one. Opening it runs R609's soft reset in the same transaction as the season row: a
//! season is either open and reset or neither.
//!
//! Run it ahead of such a deploy, against a copy of the live database first (R609):
//!
//! ```text
//! jackioh-server season-start --dry-run
//! ```
//!
//! `--dry-run` runs the identical path and rolls the transaction back, printing the report the real run
//! would write. A season already open is never touched, so it is safe to re-run.

use std::time::Duration;

use anyhow::{anyhow, bail};
use indexmap::IndexMap;
use serde_json::json;

use crate::api::ranked::{OpenedSeason, SeasonDeps, open_season_in_tx};
use crate::db::pg::assert_postgres_url;
use crate::db::store::Db;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SeasonStartOptions {
    pub dry_run: bool,
}

pub fn parse_season_start_args(argv: &[String]) -> anyhow::Result<SeasonStartOptions> {
    let mut dry_run = false;
    for arg in argv {
        if arg == "--dry-run" {
            dry_run = true;
        } else {
            bail!(
                "usage: db:season-start [--dry-run] — unknown argument {}",
                serde_json::to_string(arg).unwrap_or_else(|_| format!("\"{arg}\""))
            );
        }
    }
    Ok(SeasonStartOptions { dry_run })
}

/// R609's season open, through the same `open_season_in_tx` the boot path calls. A dry run drops the
/// transaction without `commit`.
pub async fn start_season(
    store: &Db,
    deps: &SeasonDeps,
    options: SeasonStartOptions,
) -> anyhow::Result<OpenedSeason> {
    let mut t = store.begin(None).await.map_err(|e| anyhow!("{e}"))?;
    let opened = open_season_in_tx(&mut t, deps)
        .await
        .map_err(|e| anyhow!("{e}"))?;
    if options.dry_run {
        drop(t);
    } else {
        t.commit().await.map_err(|e| anyhow!("{e}"))?;
    }
    Ok(opened)
}

async fn connect(connection_string: &str, keys: crate::seal::EngineKeys) -> anyhow::Result<Db> {
    assert_postgres_url(connection_string)?;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .idle_timeout(Duration::from_secs(10))
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(crate::db::token::connect_options(connection_string).await?)
        .await?;
    Ok(Db::Pg(pool, std::sync::Arc::new(keys)))
}

pub async fn run(args: Vec<String>) -> anyhow::Result<()> {
    let options = parse_season_start_args(&args)?;
    let source: IndexMap<String, String> = std::env::vars().collect();
    let env = crate::env::load_env(&source).map_err(|e| anyhow!("{e}"))?;
    let store = connect(&env.database_url, env.engine_keys.clone()).await?;

    // The newest patch's version is compiled into the binary (docs/v0.3.0/SURFACE.md §11.3).
    let deps = SeasonDeps {
        patch_version: jackioh_cards::catalog_version().to_string(),
    };
    let result = start_season(&store, &deps, options).await;

    if let Db::Pg(pool, _) = &store {
        pool.close().await;
    }
    let opened = result?;

    println!(
        "{}",
        json!({
            "season": opened.season.id,
            "patchVersion": opened.season.patch_version,
            "opened": opened.opened,
            "dryRun": options.dry_run,
            "reset": serde_json::to_value(&opened.reset)?,
            // R2778000, R10375000: the other ladders' resets, apart.
            "randomReset": serde_json::to_value(&opened.random_reset)?,
            "jlardsReset": serde_json::to_value(&opened.jlards_reset)?,
        })
    );
    let outcome = if options.dry_run {
        "dry run — every write above was rolled back".to_string()
    } else if opened.opened {
        format!("season {} opened", opened.season.id)
    } else {
        format!("season {} was already open; nothing written", opened.season.id)
    };
    eprintln!("season-start: {outcome}");
    Ok(())
}
