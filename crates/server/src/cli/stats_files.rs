//! SPEC §11 R8150001, R8150002: the commands of the development lanes' statistics files
//! (`db::stats_files`).
//!
//! ```text
//! jackioh-server stats-fold --dir <dir> [--batch-name <name>] [--newest-major-only] <records.jsonl>
//! ```
//!
//! R8150002: `stats-import --totals-only` into a site's directory instead of its database: the same checks
//! of the file (R378, R1284000), the same batch (the file's SHA-256, or the name's, R5335000), folded once,
//! and with `--newest-major-only` the records of a version before the newest major left out (R6008000).
//! It prints `stats-import`'s lines under `stats:fold:`, which the gather ledger reads (R6020000).
//!
//! ```text
//! jackioh-server stats-seed --dir <dir>
//! ```
//!
//! R8150001: writes the database at `DATABASE_URL`'s development rows to a new directory, as the tables
//! hold them: each version's card totals, the rolled versions apart, every batch folded. A directory with
//! an index already is refused, so a seed never writes over a day folded since.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail};
use indexmap::IndexMap;

use jackioh_engine::wire::stats::{PatchStep, versions_before_newest_major};
use jackioh_engine::wire::{GameRecord, GameSource};

use crate::cli::import_dev_records::{TotalsOutcome, batch_named, batch_of, dev_records, run_file_path};
use crate::cli::{connect_one, database_url};
use crate::db::stats_files::{INDEX_FILE, StatsTables, fold_into_dir};
use crate::db::store::Db;

const FOLD_USAGE: &str = "Usage: jackioh-server stats-fold --dir <dir> [--batch-name <name>] [--newest-major-only] <records.jsonl>";

const SEED_USAGE: &str = "Usage: jackioh-server stats-seed --dir <dir>";

const DIR_FLAG: &str = "--dir";

const BATCH_NAME_FLAG: &str = "--batch-name";

const NEWEST_MAJOR_ONLY_FLAG: &str = "--newest-major-only";

/// `stats-fold`'s arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldArgs {
    pub dir: String,
    pub path: String,
    pub batch_name: Option<String>,
    pub newest_major_only: bool,
}

/// R8150002: `stats-fold`'s arguments; `--dir` and the file are needed.
pub fn parse_fold_args(args: &[String]) -> anyhow::Result<FoldArgs> {
    let mut dir = None;
    let mut batch_name = None;
    let mut newest_major_only = false;
    let mut path = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == NEWEST_MAJOR_ONLY_FLAG {
            newest_major_only = true;
        } else if arg == DIR_FLAG || arg == BATCH_NAME_FLAG {
            let Some(value) = args
                .next()
                .filter(|value| !value.is_empty() && !value.starts_with("--"))
            else {
                bail!(FOLD_USAGE);
            };
            if arg == DIR_FLAG {
                dir = Some(value.clone());
            } else {
                batch_name = Some(value.clone());
            }
        } else if arg.starts_with("--") || path.is_some() {
            bail!(FOLD_USAGE);
        } else {
            path = Some(arg.clone());
        }
    }
    let (Some(dir), Some(path)) = (dir, path) else {
        bail!(FOLD_USAGE);
    };
    Ok(FoldArgs {
        dir,
        path,
        batch_name,
        newest_major_only,
    })
}

/// What a fold did: the records left out as before the newest major, and the batch's outcome (none when
/// nothing was left to fold, so no batch was claimed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldReport {
    pub left: usize,
    pub outcome: Option<TotalsOutcome>,
}

/// R8150002: folds a record file's `contents` into the directory at `dir` as `batch`; with
/// `newest_major_only`, a record of a version `history` ships before its newest major is left out.
pub fn fold_file(
    dir: &Path,
    contents: &str,
    batch: String,
    newest_major_only: bool,
    history: &[PatchStep],
) -> anyhow::Result<FoldReport> {
    let records = dev_records(contents)?;
    let (kept, left): (Vec<GameRecord>, Vec<GameRecord>) = if newest_major_only {
        let older = versions_before_newest_major(history);
        records
            .into_iter()
            .partition(|record| !older.contains(record.patch.as_str()))
    } else {
        (records, Vec::new())
    };
    if kept.is_empty() {
        return Ok(FoldReport {
            left: left.len(),
            outcome: None,
        });
    }
    let done = fold_into_dir(dir, &batch, &kept).map_err(|error| anyhow!("{error}"))?;
    let outcome = match done {
        Some(done) => TotalsOutcome {
            read: kept.len(),
            folded: done.folded,
            left_out: done.left_out,
            batch,
            again: false,
        },
        None => TotalsOutcome {
            read: kept.len(),
            folded: 0,
            left_out: kept.len(),
            batch,
            again: true,
        },
    };
    Ok(FoldReport {
        left: left.len(),
        outcome: Some(outcome),
    })
}

/// R8150002: the lines `stats-fold` prints for `report`, as `stats-import` words them.
pub fn fold_lines(report: &FoldReport) -> Vec<String> {
    let mut lines = Vec::new();
    if report.left > 0 {
        lines.push(format!(
            "stats:fold: left out {} records of versions before the newest major (R6008000)",
            report.left
        ));
    }
    match &report.outcome {
        None => lines.push("stats:fold: nothing is left to fold, so no batch was claimed".to_string()),
        Some(outcome) if outcome.again => lines.push(format!(
            "stats:fold: read {} records; this file (batch {}) was folded before, so nothing was folded",
            outcome.read, outcome.batch
        )),
        Some(outcome) => lines.push(format!(
            "stats:fold: read {} records, folded {} into the totals, left out {} already folded (batch {})",
            outcome.read, outcome.folded, outcome.left_out, outcome.batch
        )),
    }
    lines
}

pub async fn run_fold(args: Vec<String>) -> anyhow::Result<()> {
    let FoldArgs {
        dir,
        path,
        batch_name,
        newest_major_only,
    } = parse_fold_args(&args)?;
    let env: IndexMap<String, String> = std::env::vars().collect();
    let cwd = std::env::current_dir()?;
    let cwd = cwd.to_string_lossy();
    let file = run_file_path(&path, &env, &cwd);
    let contents = std::fs::read_to_string(&file).map_err(|error| anyhow!("{}: {error}", file.display()))?;
    let batch = batch_name
        .as_deref()
        .map_or_else(|| batch_of(&contents), batch_named);
    let dir = run_file_path(&dir, &env, &cwd);
    let report = fold_file(
        &dir,
        &contents,
        batch,
        newest_major_only,
        &jackioh_cards::patch_history(),
    )?;
    for line in fold_lines(&report) {
        println!("{line}");
    }
    Ok(())
}

/// What a seed wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeedReport {
    pub versions: usize,
    pub rolled: usize,
    pub batches: usize,
}

/// R8150001: writes `db`'s development rows to the directory at `dir`, which must hold no index yet.
pub async fn seed(db: &Db, dir: &Path) -> anyhow::Result<SeedReport> {
    if dir.join(INDEX_FILE).exists() {
        bail!(
            "{} holds statistics files already; a seed writes only a new directory (R8150001)",
            dir.display()
        );
    }
    let mut tx = db.begin(None).await?;
    let rows = tx.stats_rows_export(GameSource::Dev).await?;
    tx.commit().await?;
    let tables = StatsTables {
        totals: rows.totals,
        rollups: rows.rollups,
        thin: rows.thin,
        batches: rows.batches,
        generation: 1,
    };
    tables.write_dir(dir).map_err(|error| anyhow!("{error}"))?;
    let versions: indexmap::IndexSet<&str> =
        tables.totals.cards.keys().map(|key| key.patch.as_str()).collect();
    let rolled: indexmap::IndexSet<&str> = tables.thin.keys().map(|key| key.patch.as_str()).collect();
    Ok(SeedReport {
        versions: versions.len(),
        rolled: rolled.len(),
        batches: tables.batches.len(),
    })
}

pub async fn run_seed(args: Vec<String>) -> anyhow::Result<()> {
    let [flag, dir] = args.as_slice() else {
        bail!(SEED_USAGE);
    };
    if flag != DIR_FLAG {
        bail!(SEED_USAGE);
    }
    let env: IndexMap<String, String> = std::env::vars().collect();
    let cwd = std::env::current_dir()?;
    let dir: PathBuf = run_file_path(dir, &env, &cwd.to_string_lossy());
    let db = connect_one(&database_url()?).await?;
    let report = seed(&db, &dir).await;
    db.close().await;
    let report = report?;
    println!(
        "stats:seed: wrote {} versions' card totals, {} rolled versions and {} batches to {}",
        report.versions,
        report.rolled,
        report.batches,
        dir.display()
    );
    Ok(())
}
