//! Operator levers onto the server's abuse controls (SPEC §9.4): ban an account, pause new
//! accounts (R10423003); and the chat reports players file (B53).
//!
//! ```text
//! jackioh-server moderate ban <profile-id>
//! jackioh-server moderate unban <profile-id>
//! jackioh-server moderate new-accounts <on|off>
//! jackioh-server moderate chat-reports
//! ```
//!
//! A ban applies at once even mid-match: new requests and upgrades are refused (`assert_active`), while
//! the running actor is untouched and the reaper owns the in-flight game.
//!
//! A lever that changes something writes one `admin_actions` row in its own
//! transaction (R3074000's audit, migration 0096): its route (`MODERATE_ROUTES`), the request and the
//! states before and after.
//!
//! `chat-reports` prints each message as stored (masked by the word filter); a report lives as long as its
//! message, `CHAT_RETENTION_DAYS` (`docs/compliance.md` §6).

use anyhow::{anyhow, bail};
use indexmap::IndexMap;
use serde_json::json;

use crate::admin::store::{
    MODERATE_BAN_ROUTE, MODERATE_NEW_ACCOUNTS_ROUTE, MODERATE_UNBAN_ROUTE, NewAdminAction,
};
use crate::app::now_ms;
use crate::cli::connect_one;
use crate::config::CHAT_RETENTION_DAYS;
use crate::db::store::{ChatReportListing, Db, ProfileKind, ProfileStatus};
use crate::env::{load_env, quoted};
use crate::social::iso;

const USAGE: &str = "Usage: jackioh-server moderate <command> [arguments]
       (from a checkout: cargo run --release -p jackioh-server -- moderate <command> [arguments])

  ban <profile-id>      Ban the account: its next Active request answers account_banned
                        and its /ws/match upgrade is refused. Idempotent.
  unban <profile-id>    Restore a banned account to active, a device account to pending.
                        Refuses a pending account.
  new-accounts <on|off> Pause (off) or resume (on) new accounts for everyone, the
                        only global pause (§9.4, R10423003). While paused no account
                        becomes active; those already active notice nothing. Idempotent.
  chat-reports          List every chat report held, oldest first: when, the reason,
                        the reporter, the sender and the message. Changes nothing.

Prints what changed and writes it to the dev dashboard's audit. An unknown profile
is refused without writing anything.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModerateCommand {
    Ban { profile_id: String },
    Unban { profile_id: String },
    NewAccounts { enabled: bool },
    ChatReports,
}

pub fn parse_moderate_args(argv: &[String]) -> anyhow::Result<ModerateCommand> {
    let Some((verb, rest)) = argv.split_first() else {
        bail!("Moderate needs a command.\n\n{USAGE}");
    };
    match verb.as_str() {
        "ban" | "unban" => {
            let [profile_id] = rest else {
                bail!("{verb} takes exactly one profile id.\n\n{USAGE}");
            };
            if profile_id.is_empty() {
                bail!(
                    "{verb} takes exactly one profile id (got {}).\n\n{USAGE}",
                    quoted(profile_id)
                );
            }
            if verb == "ban" {
                Ok(ModerateCommand::Ban {
                    profile_id: profile_id.clone(),
                })
            } else {
                Ok(ModerateCommand::Unban {
                    profile_id: profile_id.clone(),
                })
            }
        }
        "new-accounts" => {
            let [state] = rest else {
                bail!("new-accounts takes exactly one of on, off.\n\n{USAGE}");
            };
            match state.as_str() {
                "on" => Ok(ModerateCommand::NewAccounts { enabled: true }),
                "off" => Ok(ModerateCommand::NewAccounts { enabled: false }),
                _ => bail!(
                    "new-accounts takes exactly one of on, off (got {}).\n\n{USAGE}",
                    quoted(state)
                ),
            }
        }
        "chat-reports" => {
            if !rest.is_empty() {
                bail!("chat-reports takes no arguments.\n\n{USAGE}");
            }
            Ok(ModerateCommand::ChatReports)
        }
        _ => bail!("Unrecognized moderate command {}.\n\n{USAGE}", quoted(verb)),
    }
}

/// Bans the profile through `profiles_set_status`; its next request answers `account_banned`.
pub async fn ban_profile(db: &Db, profile_id: &str) -> anyhow::Result<String> {
    let mut tx = db.begin(Some(profile_id)).await?;
    let profile = tx.profiles_get_by_id(profile_id).await?;
    let Some(profile) = profile else {
        bail!("no such profile {profile_id}");
    };
    if profile.status == ProfileStatus::Banned {
        tx.commit().await?;
        return Ok(format!("already banned {profile_id}"));
    }
    tx.profiles_set_status(profile_id, ProfileStatus::Banned)
        .await
        .map_err(|error| anyhow!("{error}"))?;
    tx.admin_actions_append(&NewAdminAction::lever(
        MODERATE_BAN_ROUTE,
        json!({ "profileId": profile_id }),
        json!({ "status": profile.status.as_str() }),
        json!({ "status": ProfileStatus::Banned.as_str() }),
        now_ms(),
    ))
    .await?;
    tx.commit().await?;
    Ok(format!("banned {profile_id}"))
}

/// Restores a banned profile to active. A pending account is refused: unbanning it would skip the checks
/// on a new account (R10423000). Back to pending goes a device account, all it ever is (R10417001), and a
/// player banned before they were let in, whom those checks have not asked anything yet (R10222009).
pub async fn unban_profile(db: &Db, profile_id: &str) -> anyhow::Result<String> {
    let mut tx = db.begin(Some(profile_id)).await?;
    let profile = tx.profiles_get_by_id(profile_id).await?;
    let Some(profile) = profile else {
        bail!("no such profile {profile_id}");
    };
    if profile.status == ProfileStatus::Pending && profile.kind != ProfileKind::Device {
        bail!("cannot unban {profile_id}: it never finished signing up (still pending)");
    }
    let restored = match profile.kind {
        ProfileKind::Device => ProfileStatus::Pending,
        ProfileKind::Human if !profile.activated => ProfileStatus::Pending,
        ProfileKind::Human | ProfileKind::Bot => ProfileStatus::Active,
    };
    if profile.status == restored {
        tx.commit().await?;
        return Ok(format!("already {restored} {profile_id}"));
    }
    tx.profiles_set_status(profile_id, restored)
        .await
        .map_err(|error| anyhow!("{error}"))?;
    tx.admin_actions_append(&NewAdminAction::lever(
        MODERATE_UNBAN_ROUTE,
        json!({ "profileId": profile_id }),
        json!({ "status": profile.status.as_str() }),
        json!({ "status": restored.as_str() }),
        now_ms(),
    ))
    .await?;
    tx.commit().await?;
    Ok(format!("unbanned {profile_id}"))
}

/// R10423003: flips the pause on new accounts, whose activation then gets a 503.
pub async fn set_new_accounts(db: &Db, enabled: bool) -> anyhow::Result<String> {
    let mut tx = db.begin(None).await?;
    let previous = tx.new_accounts_set_enabled(enabled).await?;
    if previous != enabled {
        tx.admin_actions_append(&NewAdminAction::lever(
            MODERATE_NEW_ACCOUNTS_ROUTE,
            json!({ "enabled": enabled }),
            json!({ "enabled": previous }),
            json!({ "enabled": enabled }),
            now_ms(),
        ))
        .await?;
    }
    tx.commit().await?;
    Ok(match (enabled, previous) {
        (false, true) => "new accounts paused".to_string(),
        (false, false) => "new accounts already paused".to_string(),
        (true, false) => "new accounts resumed".to_string(),
        (true, true) => "new accounts already resumed".to_string(),
    })
}

/// B53: every chat report the store holds, oldest first, as the lines `chat-reports` prints.
pub async fn chat_reports(db: &Db) -> anyhow::Result<String> {
    let mut tx = db.begin(None).await?;
    let reports = tx.chat_reports_all().await?;
    tx.commit().await?;
    if reports.is_empty() {
        return Ok(format!(
            "no chat reports (each is kept until its message is {CHAT_RETENTION_DAYS} days old)"
        ));
    }
    let lines: Vec<String> = reports.iter().map(report_lines).collect();
    Ok(format!(
        "{} chat report(s), oldest first (each kept until its message is {CHAT_RETENTION_DAYS} days old):\n\n{}",
        reports.len(),
        lines.join("\n\n")
    ))
}

fn report_lines(listing: &ChatReportListing) -> String {
    let ChatReportListing { report, message } = listing;
    format!(
        "{}  report {}  reason {:?}\n  reporter {}\n  sender   {}  (ban with: moderate ban {})\n  message  {} sent {}: {:?}",
        iso(report.created_at),
        report.id,
        report.reason,
        report.reporter,
        message.from_profile,
        message.from_profile,
        message.id,
        iso(message.created_at),
        message.body,
    )
}

pub async fn run(args: Vec<String>) -> anyhow::Result<()> {
    let command = parse_moderate_args(&args)?;
    let source: IndexMap<String, String> = std::env::vars().collect();
    let env = load_env(&source).map_err(|error| anyhow!("{error}"))?;

    let db = connect_one(&env.database_url).await?;
    let outcome = match &command {
        ModerateCommand::Ban { profile_id } => ban_profile(&db, profile_id).await,
        ModerateCommand::Unban { profile_id } => unban_profile(&db, profile_id).await,
        ModerateCommand::NewAccounts { enabled } => set_new_accounts(&db, *enabled).await,
        ModerateCommand::ChatReports => chat_reports(&db).await,
    };
    db.close().await;
    let line = outcome?;
    println!("{line}");
    Ok(())
}
