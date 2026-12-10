//! Admin script: writes one stored match as the file `cargo jackioh replay` folds, exactly as the server
//! folds it (SPEC §9.3: a match is its seed, decks, boards and log).
//!
//! ```text
//! jackioh-server match-export <match id> [--out=<match.json>]
//! jackioh-server match-export <match id> | cargo jackioh replay
//! ```
//!
//! Reads through the store (DATABASE_URL). A 1v1 or daily match (`public.matches`) is written as the
//! `ReplayInput` the rebuild folds (`actor::registry::stored_fold_args`: the boards, the All Random deal
//! R258/R433 and the win-rate snapshot R3049000 included), plus its `catalogVersion`, its `versions` marker
//! (R1371000) and its `finalHash` when the row has one. A co-op match (`public.duos_matches`) is written as `{options, log}`, as the
//! co-op rebuild folds it. The file holds both hands and the whole log, so it goes to the person's terminal
//! or a file and never into an issue. Without `--out` it is printed on stdout.
//!
//! An id found in neither table, and a finished match whose log the retention purge took (R1285000), exit 1
//! and name the id.

use std::path::PathBuf;

use anyhow::{anyhow, bail};
use serde_json::{Value, json};

use jackioh_cards::versions::VERSIONS_KEY;
use jackioh_engine::DuosReplayInput;
use jackioh_engine::config::VERSIONS_SCHEME;

use crate::actor::contracts::one_tx;
use crate::actor::registry::stored_fold_args;
use crate::cli::card_stats::flag;
use crate::cli::{connect_one, database_url};
use crate::db::store::{Db, MatchStatus};
use crate::duos::engine::create_options;
use crate::duos::store::action_of;
use crate::env::quoted;

const USAGE: &str = "Usage: jackioh-server match-export <match id> [--out=<file>]

  <match id>      A 1v1, daily or co-op match's id (the id in a bug report's title or body).
  --out=<file>    Write the file here; an existing file is replaced. Default: print it on stdout.

Fold it with `cargo jackioh replay < <file>`.";

#[derive(Clone, Debug, PartialEq)]
pub struct ExportOptions {
    pub match_id: String,
    pub out: Option<PathBuf>,
}

pub fn parse_args(argv: &[String]) -> anyhow::Result<ExportOptions> {
    let mut match_id: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    for arg in argv {
        if arg.starts_with("--") {
            let Some((name, raw)) = flag(arg) else {
                bail!("Unrecognized argument {}.\n\n{USAGE}", quoted(arg));
            };
            match name {
                "out" => out = Some(PathBuf::from(raw)),
                _ => bail!("Unrecognized option --{name}.\n\n{USAGE}"),
            }
        } else if match_id.replace(arg.clone()).is_some() {
            bail!("Only one match id at a time.\n\n{USAGE}");
        }
    }
    let Some(match_id) = match_id else {
        bail!("A match id is required.\n\n{USAGE}");
    };
    Ok(ExportOptions { match_id, out })
}

/// What a store read found of a match id.
enum Found {
    OneVsOne {
        row: Box<crate::db::store::MatchRow>,
        log: Vec<crate::db::store::MatchActionRow>,
        mode: Option<crate::db::store::QueueMode>,
    },
    CoOp {
        row: Box<crate::duos::store::DuosMatch>,
        log: Vec<crate::duos::store::DuosActionRow>,
    },
}

/// The file's JSON for `match_id`, or the reason there is none.
pub async fn export(db: &Db, match_id: &str) -> anyhow::Result<Value> {
    let found = one_tx!(db, |t| {
        match t.matches_get(match_id).await? {
            Some(row) => {
                let log = t.matches_actions(match_id).await?;
                // A daily game has no series, room or ticket: its own row names the mode (`daily::games`).
                let mode = match t.daily_games_get(match_id).await? {
                    Some(daily) => Some(daily.mode),
                    None => t.matches_mode_of(match_id).await?,
                };
                Some(Found::OneVsOne {
                    row: Box::new(row),
                    log,
                    mode,
                })
            }
            None => match t.duos_matches_get(match_id).await? {
                Some(row) => {
                    let log = t.duos_actions(match_id).await?;
                    Some(Found::CoOp {
                        row: Box::new(row),
                        log,
                    })
                }
                None => None,
            },
        }
    })
    .map_err(|error| anyhow!("match {}: {error}", quoted(match_id)))?;
    let Some(found) = found else {
        bail!("No match {} in matches or duos_matches.", quoted(match_id));
    };
    match found {
        Found::OneVsOne { row, log, mode } => {
            if row.status == MatchStatus::Finished && log.is_empty() {
                bail!(
                    "Match {} is finished and its log was purged (R1285000): there is nothing to fold.",
                    quoted(match_id)
                );
            }
            let args = stored_fold_args(&row, log.into_iter().map(|entry| entry.action).collect(), mode);
            let mut file = serde_json::to_value(&args)?;
            if let Some(object) = file.as_object_mut() {
                object.insert("catalogVersion".to_string(), json!(row.catalog_version));
                // R1371000: a file without the marker names its versions by the pre-retcon scheme.
                object.insert(VERSIONS_KEY.to_string(), json!(VERSIONS_SCHEME));
                if let Some(final_hash) = &row.final_hash {
                    object.insert("finalHash".to_string(), json!(final_hash));
                }
            }
            Ok(file)
        }
        Found::CoOp { row, log } => {
            if row.ended_at.is_some() && log.is_empty() {
                bail!(
                    "Co-op match {} is finished and its log was purged (R1285000): there is nothing to fold.",
                    quoted(match_id)
                );
            }
            let log = log
                .iter()
                .map(|entry| {
                    action_of(&entry.action).map_err(|error| {
                        anyhow!(
                            "Match {}: log row {} does not read: {error}",
                            quoted(match_id),
                            entry.seq
                        )
                    })
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            let mut file = serde_json::to_value(DuosReplayInput {
                options: create_options(&row),
                log,
            })?;
            // `DuosCreateOptions` has no catalog version, but `cargo jackioh replay` pins a co-op file by
            // `options.catalogVersion` (as the co-op rebuild pins by the row's): without it the file folds
            // under this build's catalog. `DuosReplayInput` ignores the extra key.
            if let Some(object) = file.as_object_mut() {
                object.insert(VERSIONS_KEY.to_string(), json!(VERSIONS_SCHEME));
            }
            if let Some(options) = file.get_mut("options").and_then(Value::as_object_mut) {
                options.insert("catalogVersion".to_string(), json!(row.options.catalog_version));
            }
            Ok(file)
        }
    }
}

pub async fn run(args: Vec<String>) -> anyhow::Result<()> {
    let options = parse_args(&args)?;
    let connection_string = database_url()?;

    let db = connect_one(&connection_string).await?;
    let outcome = export(&db, &options.match_id).await;
    db.close().await;
    let text = serde_json::to_string(&outcome?)?;
    match &options.out {
        Some(path) => {
            tokio::fs::write(path, format!("{text}\n"))
                .await
                .map_err(|error| anyhow!("{}: {error}", path.display()))?;
            eprintln!(
                "match-export: wrote match {} to {}",
                options.match_id,
                path.display()
            );
        }
        None => println!("{text}"),
    }
    Ok(())
}
