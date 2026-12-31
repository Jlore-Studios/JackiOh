//! Admin script: the invite-cluster watch (SPEC §9.8, "watch for clusters of accounts sharing an IP hash").
//!
//! ```text
//! jackioh-server invite-clusters [--window=<seconds>] [--min-accounts=<N>]
//! ```
//!
//! Reads `public.account_activations` through the store (DATABASE_URL) and prints, as Markdown, every IP hash
//! that at least `--min-accounts` distinct accounts became active from in the last `--window`
//! seconds (R10423002): several accounts behind one address is the cheapest way to farm the ranked ladder.
//!
//! It is advisory and read-only: a campus, household or carrier's NAT puts many honest players behind one
//! hash, so it bans nothing. It prints counts and the first `INVITE_CLUSTER_HASH_PREFIX_LEN` characters of
//! each hash: no full hash, profile id, email or address (§9.4 peppers the address hash). Defaults are in `config.rs` (CLAUDE.md rule 9).

use anyhow::bail;

use crate::app::now_ms;
use crate::cli::{connect_one, database_url};
use crate::config::{
    ACTIVATION_RETENTION_DAYS, INVITE_CLUSTER_HASH_PREFIX_LEN, INVITE_CLUSTER_MIN_ACCOUNTS,
    INVITE_CLUSTER_WINDOW_SECONDS,
};
use crate::db::store::{Db, StoreError};
use crate::env::quoted;

fn usage() -> String {
    format!(
        "Usage: jackioh-server invite-clusters [options]

  --window=<seconds>    How far back to look. Default: {INVITE_CLUSTER_WINDOW_SECONDS}; at most {MAX_WINDOW_SECONDS}, the
                        {ACTIVATION_RETENTION_DAYS} days account_activations rows are kept.
  --min-accounts=<N>    List an IP hash behind at least N distinct accounts. Default: {INVITE_CLUSTER_MIN_ACCOUNTS}.

Advisory and read-only: it prints counts and shortened hashes for a person to review, and
changes nothing."
    )
}

const SECONDS_PER_DAY: i64 = 24 * 60 * 60;

/// The longest `--window` worth reading: older `account_activations` rows are purged.
const MAX_WINDOW_SECONDS: i64 = ACTIVATION_RETENTION_DAYS * SECONDS_PER_DAY;

const MAX_MIN_ACCOUNTS: i64 = i32::MAX as i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InviteClustersOptions {
    pub window_seconds: i64,
    pub min_accounts: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClusterRow {
    pub ip_hash_prefix: String,
    pub accounts: i64,
    pub activations: i64,
}

/// `--name=value` with a lowercase-and-hyphen name and a non-empty value.
fn named(arg: &str) -> Option<(&str, &str)> {
    let (name, value) = arg.strip_prefix("--")?.split_once('=')?;
    let name_ok = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-');
    (name_ok && !value.is_empty()).then_some((name, value))
}

fn bounded(name: &str, raw: &str, min: i64, max: i64) -> anyhow::Result<i64> {
    match raw.parse::<i64>() {
        Ok(value) if (min..=max).contains(&value) => Ok(value),
        _ => bail!(
            "--{name} must be a whole number from {min} to {max} (got {}).\n\n{}",
            quoted(raw),
            usage()
        ),
    }
}

pub fn parse_invite_clusters_args(argv: &[String]) -> anyhow::Result<InviteClustersOptions> {
    let mut options = InviteClustersOptions {
        window_seconds: INVITE_CLUSTER_WINDOW_SECONDS,
        min_accounts: INVITE_CLUSTER_MIN_ACCOUNTS,
    };
    for arg in argv {
        let Some((name, raw)) = named(arg) else {
            bail!("Unrecognized argument {}.\n\n{}", quoted(arg), usage());
        };
        match name {
            "window" => options.window_seconds = bounded(name, raw, 1, MAX_WINDOW_SECONDS)?,
            "min-accounts" => options.min_accounts = bounded(name, raw, 1, MAX_MIN_ACCOUNTS)?,
            _ => bail!("Unrecognized option --{name}.\n\n{}", usage()),
        }
    }
    Ok(options)
}

pub async fn invite_clusters_report(
    db: &Db,
    options: &InviteClustersOptions,
) -> Result<Vec<ClusterRow>, StoreError> {
    let since = now_ms() - options.window_seconds * 1000;
    let mut tx = db.begin(None).await?;
    let mut clusters = tx.activations_clusters(since).await?;
    tx.commit().await?;
    clusters.retain(|cluster| cluster.accounts >= options.min_accounts);
    clusters.sort_by(|a, b| {
        b.accounts
            .cmp(&a.accounts)
            .then(b.activations.cmp(&a.activations))
            .then_with(|| a.ip_hash.cmp(&b.ip_hash))
    });
    Ok(clusters
        .into_iter()
        .map(|cluster| ClusterRow {
            ip_hash_prefix: cluster
                .ip_hash
                .chars()
                .take(INVITE_CLUSTER_HASH_PREFIX_LEN)
                .collect(),
            accounts: cluster.accounts,
            activations: cluster.activations,
        })
        .collect())
}

pub fn render_invite_clusters(rows: &[ClusterRow], options: &InviteClustersOptions) -> String {
    let mut out = String::from("# Invite clusters\n\n");
    if rows.is_empty() {
        out.push_str(&format!(
            "No invite clusters at or above {} accounts in the last {} seconds.\n",
            options.min_accounts, options.window_seconds
        ));
        return out;
    }
    out.push_str(&format!(
        "IP hashes behind at least {} distinct accounts in the last {} seconds.\n\n",
        options.min_accounts, options.window_seconds
    ));
    out.push_str("| IP hash (prefix) | Accounts | Activations |\n| --- | ---: | ---: |\n");
    for row in rows {
        out.push_str(&format!(
            "| `{}` | {} | {} |\n",
            row.ip_hash_prefix, row.accounts, row.activations
        ));
    }
    out.push_str(
        "\nAdvisory only: nothing was changed. Many honest players can share one address (a campus, a \
         household, a carrier's NAT), so a person reviews each row before acting. Hashes are \
         shortened to their first characters.\n",
    );
    out
}

pub async fn run(args: Vec<String>) -> anyhow::Result<()> {
    let options = parse_invite_clusters_args(&args)?;
    let connection_string = database_url()?;
    let db = connect_one(&connection_string).await?;
    let outcome = invite_clusters_report(&db, &options).await;
    db.close().await;
    let rows = outcome?;
    print!("{}", render_invite_clusters(&rows, &options));
    Ok(())
}
