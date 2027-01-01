//! The retention purge (SURFACE §11.2: `api::retention::run_purge(app)`, boot + hourly; no R-row): rows
//! nothing reads any more are deleted once old, so the privacy policy can say how long each is kept
//! (windows: `config.rs`). In Postgres it is one call to `app.purge_expired_rows` (migrations 0013, 0029,
//! 0041). It deletes:
//!
//!  - `code_attempts` past `CODE_ATTEMPT_WINDOW_SECONDS`;
//!  - a finished match's action log (its replay then answers 410, a daily game opens as its result: §9.13,
//!    R3934000) and play telemetry (R1442); its result row is kept;
//!  - a chat message and its reports (SPEC S7, B53);
//!  - a finished co-op match's action log (§13.9);
//!  - a game record's detail once folded into the totals (R1044001);
//!  - a spend's idempotency key (R2124000);
//!  - an expired private lobby (§9.5, §13.9, R3730004);
//!  - in steps of their own: orphaned replay shares (`purge_shares`, R4390001), cancelled queue tickets
//!    (`purge_tickets`, R4446000), lapsed practice seeds (`api::practice::purge_lapsed`, R4317001), an
//!    old version's card totals, rolled up first (`api::stats::roll_up_totals`, R5368000), and a bot
//!    token's conduct and hour rows, old or of a token gone with its account (`purge_bot_records`, R7865001),
//!    with the closed arena tickets and the address hashes of closed tickets in that step (R8776000);
//!  - a finished Battlegrounds game and its seats (`purge_battlegrounds`, R9259005);
//!  - a device account nobody used for a while (`purge_device_accounts`, R10417004);
//!  - the kept ban of a player who left long ago (`db::kept_bans`, R10222009).
//!
//! It also empties an old puzzle attempt's log and keeps the row (`purge_puzzle_logs`, R9094000).

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::api::game_records::{fold_pending, refile_live_game};
use crate::api::http::{log_info, log_warn, now_ms};
use crate::api::practice::Swept;
use crate::api::stats::{RolledUp, roll_up_totals};
use crate::app::App;
use crate::auth::Auth;
use crate::bot_api::store::BotRecordsPurged;
use crate::config::{
    BOT_CONDUCT_RETENTION_DAYS, BOT_HOUR_COUNTS_RETENTION_DAYS, CODE_ATTEMPT_RETENTION_DAYS,
    DEVICE_ACCOUNT_UNUSED_DAYS, GAME_RECORD_RAW_RETENTION_DAYS, GAME_RECORD_REFILE_GRACE_SECONDS,
    GAME_RECORD_REFILE_WINDOW_SECONDS, MATCH_ACTION_RETENTION_DAYS, MS_PER_DAY, MS_PER_SECOND,
    PLAY_TELEMETRY_RETENTION_DAYS, PUZZLE_LOG_RETENTION_DAYS, QUEUE_TICKET_CANCELLED_KEEP_SECONDS,
    RETENTION_PURGE_INTERVAL_SECONDS,
};
use crate::db::store::{RetentionPurgeInput, RetentionPurgeResult, StoreError};
use crate::loops::FailingStreak;

const EPOCH_MS: i64 = 0;

pub async fn purge_expired(app: &App) -> Result<RetentionPurgeResult, StoreError> {
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let purged = tx
        .purge_expired(&RetentionPurgeInput {
            code_attempts_before: now - CODE_ATTEMPT_RETENTION_DAYS * MS_PER_DAY,
            match_actions_ended_before: now - MATCH_ACTION_RETENTION_DAYS * MS_PER_DAY,
            play_telemetry_ended_before: now - PLAY_TELEMETRY_RETENTION_DAYS * MS_PER_DAY,
            game_records_recorded_before: now - GAME_RECORD_RAW_RETENTION_DAYS * MS_PER_DAY,
        })
        .await?;
    tx.commit().await?;
    Ok(purged)
}

/// Deletes every private lobby expired at now, started or not (SPEC §9.5, §13.9, R3730004), then retracts the
/// unstarted ones' invites (R7642000); the count deleted.
pub async fn sweep_lobbies(app: &App) -> Result<u64, StoreError> {
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let reaped = tx.lobbies_reap(now).await?;
    tx.commit().await?;
    crate::lobby::retract_expired(app, &reaped).await;
    Ok(reaped.len() as u64)
}

/// R4390001: deletes every replay share whose match holds no action-log row, the purge having taken it.
pub async fn purge_shares(app: &App) -> Result<i64, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let purged = tx.shares_purge_orphaned().await?;
    tx.commit().await?;
    Ok(purged)
}

/// R4446000: deletes every cancelled queue ticket past `QUEUE_TICKET_CANCELLED_KEEP_SECONDS`.
pub async fn purge_tickets(app: &App) -> Result<i64, StoreError> {
    let cutoff = now_ms() - QUEUE_TICKET_CANCELLED_KEEP_SECONDS * MS_PER_SECOND;
    let mut tx = app.db.begin(None).await?;
    let purged = tx.tickets_purge(cutoff).await?;
    tx.commit().await?;
    Ok(purged)
}

/// R9094000: empties the log of every puzzle attempt past `PUZZLE_LOG_RETENTION_DAYS`, Battlegrounds' too (R9973002);
/// the row stays.
pub async fn purge_puzzle_logs(app: &App) -> Result<u64, StoreError> {
    let before = now_ms() - PUZZLE_LOG_RETENTION_DAYS * MS_PER_DAY;
    let mut tx = app.db.begin(None).await?;
    let purged =
        tx.puzzle_attempts_purge_logs(before).await? + tx.bg_puzzle_attempts_purge_logs(before).await?;
    tx.commit().await?;
    Ok(purged)
}

/// R9259005: deletes every Battlegrounds game that ended `GAME_RECORD_RAW_RETENTION_DAYS` ago, its seats with it.
pub async fn purge_battlegrounds(app: &App) -> Result<u64, StoreError> {
    let before = now_ms() - GAME_RECORD_RAW_RETENTION_DAYS * MS_PER_DAY;
    let mut tx = app.db.begin(None).await?;
    let purged = tx.battlegrounds_games_purge(before).await?;
    tx.commit().await?;
    Ok(purged)
}

/// What one pass of `purge_device_accounts` did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DevicesPurged {
    pub deleted: u64,
    /// Those the store refused to delete, each logged and tried again next pass.
    pub refused: u64,
}

/// R10417004: deletes every device account unused for `DEVICE_ACCOUNT_UNUSED_DAYS`, whether `GUEST_PLAY` is on or
/// not, but one in a game. Each goes in a transaction of its own, so a refusal holds back no other.
pub async fn purge_device_accounts(app: &App) -> Result<DevicesPurged, StoreError> {
    let before = now_ms() - DEVICE_ACCOUNT_UNUSED_DAYS * MS_PER_DAY;
    let mut tx = app.db.begin(None).await?;
    let unused = tx.device_accounts_unused(before).await?;
    tx.commit().await?;
    let mut purged = DevicesPurged::default();
    for profile_id in unused {
        if app.seats.of(&profile_id).is_some() {
            continue;
        }
        match delete_unused_device(app, &profile_id, before).await {
            Ok(true) => {
                app.seats.forget_visitor(&profile_id);
                purged.deleted += 1;
            }
            Ok(false) => {}
            Err(error) => {
                log_warn(
                    "device_accounts.delete_refused",
                    json!({ "message": error.to_string() }),
                );
                purged.refused += 1;
            }
        }
    }
    Ok(purged)
}

async fn delete_unused_device(app: &App, profile_id: &str, before: i64) -> Result<bool, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let deleted = tx.device_accounts_delete_unused(profile_id, before).await?;
    tx.commit().await?;
    Ok(deleted)
}

/// What one pass of `purge_bot_records` took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BotStepPurged {
    /// R7865001: the conduct and hour rows deleted.
    pub records: BotRecordsPurged,
    /// R8776000: the closed arena tickets deleted.
    pub tickets: u64,
    /// R8776000: the closed arena tickets and queue terms kept whose address hash was cleared.
    pub addresses: u64,
}

/// R7865001: deletes a bot token's conduct rows past `BOT_CONDUCT_RETENTION_DAYS` and its hour rows past
/// `BOT_HOUR_COUNTS_RETENTION_DAYS`, and both of every token whose row is gone, its account deleted.
/// R8776000: deletes the closed arena tickets past `QUEUE_TICKET_CANCELLED_KEEP_SECONDS`, each token's
/// newest aside, and clears the address hash of every closed arena or queue ticket past it.
pub async fn purge_bot_records(app: &App) -> Result<BotStepPurged, StoreError> {
    let now = now_ms();
    let closed_before = now - QUEUE_TICKET_CANCELLED_KEEP_SECONDS * MS_PER_SECOND;
    let mut tx = app.db.begin(None).await?;
    let records = tx
        .bot_records_purge(
            now - BOT_CONDUCT_RETENTION_DAYS * MS_PER_DAY,
            now - BOT_HOUR_COUNTS_RETENTION_DAYS * MS_PER_DAY,
        )
        .await?;
    let arena = tx.bot_arena_tickets_purge(closed_before).await?;
    let queued = tx.queue_terms_forget_addresses(closed_before).await?;
    tx.commit().await?;
    Ok(BotStepPurged {
        records,
        tickets: arena.tickets,
        addresses: arena.addresses + queued,
    })
}

/// R1596000: refiles every finished match whose record never landed, while its log is held: each pass,
/// those past the grace, and, a last time, those whose log the purge takes before its next pass.
pub async fn refile_unfiled(app: &App) -> Result<usize, StoreError> {
    let now = now_ms();
    let ranges = [
        (
            now - GAME_RECORD_REFILE_WINDOW_SECONDS * MS_PER_SECOND,
            now - GAME_RECORD_REFILE_GRACE_SECONDS * MS_PER_SECOND,
        ),
        (
            EPOCH_MS,
            now - MATCH_ACTION_RETENTION_DAYS * MS_PER_DAY + RETENTION_PURGE_INTERVAL_SECONDS * MS_PER_SECOND,
        ),
    ];
    let mut filed = 0;
    for (ended_after, ended_before) in ranges {
        let mut tx = app.db.begin(None).await?;
        let unfiled = tx.game_records_unfiled(ended_after, ended_before).await?;
        tx.commit().await?;
        for match_id in unfiled {
            if refile_live_game(app, &match_id).await.is_some() {
                filed += 1;
            }
        }
    }
    Ok(filed)
}

/// The retention purge's loop: once now, since the container may sleep before an hour is up (it stops after
/// two idle minutes, `SLEEP_AFTER` in apps/edge), then every `RETENTION_PURGE_INTERVAL_SECONDS`; a
/// failure is logged and the next run tries again.
pub async fn run_purge(app: Arc<App>) {
    // #3770: a step that fails on every pass for a while is an alert, not a warning each time.
    let mut folding = FailingStreak::new("game_records.fold");
    let mut refiling = FailingStreak::new("game_records.refile");
    let mut rolling = FailingStreak::new("stats.roll_up");
    let mut purging = FailingStreak::new("retention.purge");
    let mut sharing = FailingStreak::new("shares.purge");
    let mut ticketing = FailingStreak::new("tickets.purge");
    let mut botting = FailingStreak::new("bots.purge");
    let mut chatting = FailingStreak::new("chat.purge");
    let mut logging = FailingStreak::new("duos.logs.purge");
    let mut puzzling = FailingStreak::new("puzzles.logs.purge");
    let mut lobbies_over = FailingStreak::new("battlegrounds.purge");
    let mut leaving = FailingStreak::new("device_accounts.purge");
    let mut forgetting = FailingStreak::new("kept_bans.purge");
    let mut expiring = FailingStreak::new("idempotency.sweep");
    let mut lobbying = FailingStreak::new("lobbies.sweep");
    let mut settling = FailingStreak::new("practice.sweep");
    let mut pruning = FailingStreak::new("practice.prune");
    loop {
        // R1044000: records written before the totals are folded first, in transactions of their own, so
        // their detail can go on the purge's cutoff.
        match folding.track(fold_pending(&app.db).await) {
            Ok(done) if done.folded == 0 => {}
            Ok(done) => log_info("game_records.folded", json!({ "records": done.folded })),
            Err(error) => log_warn(
                "game_records.fold_failed",
                json!({ "message": error.to_string() }),
            ),
        }
        // R1596000: a record whose filing failed is filed again before the purge can take its log.
        match refiling.track(refile_unfiled(&app).await) {
            Ok(0) => {}
            Ok(filed) => log_info("game_records.refiled", json!({ "records": filed })),
            Err(error) => log_warn(
                "game_records.refile_failed",
                json!({ "message": error.to_string() }),
            ),
        }
        // R5368000: versions the snapshot no longer keeps as filed, rolled up once their records are in.
        match rolling.track(roll_up_totals(&app).await) {
            Ok(rolled) if rolled == RolledUp::default() => {}
            Ok(rolled) => log_info(
                "stats.rolled_up",
                json!({ "versions": rolled.versions, "rows": rolled.rows }),
            ),
            Err(error) => log_warn("stats.roll_up_failed", json!({ "message": error.to_string() })),
        }
        match purging.track(purge_expired(&app).await) {
            Ok(purged) => {
                if purged.code_attempts + purged.match_actions + purged.play_telemetry + purged.game_records
                    > 0
                {
                    log_info(
                        "retention.purged",
                        json!({
                            "codeAttempts": purged.code_attempts,
                            "matchActions": purged.match_actions,
                            "playTelemetry": purged.play_telemetry,
                            "gameRecords": purged.game_records,
                        }),
                    );
                }
            }
            Err(error) => log_warn("retention.purge_failed", json!({ "message": error.to_string() })),
        }
        // R4390001, after the purge that takes the logs: the shares of a replay that is gone.
        match sharing.track(purge_shares(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("shares.purged", json!({ "shares": purged })),
            Err(error) => log_warn("shares.purge_failed", json!({ "message": error.to_string() })),
        }
        // R4446000: cancelled queue tickets.
        match ticketing.track(purge_tickets(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("tickets.purged", json!({ "tickets": purged })),
            Err(error) => log_warn("tickets.purge_failed", json!({ "message": error.to_string() })),
        }
        // R7865001: bot tokens' conduct and hour rows. R8776000: closed tickets and their address hashes.
        match botting.track(purge_bot_records(&app).await) {
            Ok(purged) if purged == BotStepPurged::default() => {}
            Ok(purged) => log_info(
                "bots.purged",
                json!({
                    "conduct": purged.records.conduct,
                    "hours": purged.records.hours,
                    "tickets": purged.tickets,
                    "addresses": purged.addresses,
                }),
            ),
            Err(error) => log_warn("bots.purge_failed", json!({ "message": error.to_string() })),
        }
        // Play together (#941): B53's chat retention, apart, so one failure never holds the other.
        match chatting.track(crate::social::chat::purge(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("chat.purged", json!({ "messages": purged })),
            Err(error) => log_warn("chat.purge_failed", json!({ "message": error.to_string() })),
        }
        // Duos co-op (#936): the co-op logs.
        match logging.track(crate::duos::purge_expired_logs(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("duos.logs.purged", json!({ "actions": purged })),
            Err(error) => log_warn("duos.logs.purge_failed", json!({ "message": error.to_string() })),
        }
        // R9094000: the puzzle attempts' logs.
        match puzzling.track(purge_puzzle_logs(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("puzzles.logs.purged", json!({ "attempts": purged })),
            Err(error) => log_warn(
                "puzzles.logs.purge_failed",
                json!({ "message": error.to_string() }),
            ),
        }
        match lobbies_over.track(purge_battlegrounds(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("battlegrounds.purged", json!({ "games": purged })),
            Err(error) => log_warn(
                "battlegrounds.purge_failed",
                json!({ "message": error.to_string() }),
            ),
        }
        // R10417004: the device accounts nobody uses.
        match leaving.track(purge_device_accounts(&app).await) {
            Ok(purged) if purged == DevicesPurged::default() => {}
            Ok(purged) => log_info(
                "device_accounts.purged",
                json!({ "accounts": purged.deleted, "refused": purged.refused }),
            ),
            Err(error) => log_warn(
                "device_accounts.purge_failed",
                json!({ "message": error.to_string() }),
            ),
        }
        // R10222009: the bans of players who left long ago.
        if let Auth::Amplify(auth) = &app.auth {
            match forgetting.track(auth.accounts.purge_bans(now_ms()).await) {
                Ok(0) => {}
                Ok(purged) => log_info("kept_bans.purged", json!({ "marks": purged })),
                Err(error) => log_warn("kept_bans.purge_failed", json!({ "message": error.to_string() })),
            }
        }
        // R2124000: the spends' idempotency keys.
        match expiring.track(crate::economy::idempotency::sweep_expired(&app).await) {
            Ok(0) => {}
            Ok(swept) => log_info("idempotency.swept", json!({ "keys": swept })),
            Err(error) => log_warn(
                "idempotency.sweep_failed",
                json!({ "message": error.to_string() }),
            ),
        }
        // R3730004: expired private lobbies.
        match lobbying.track(sweep_lobbies(&app).await) {
            Ok(0) => {}
            Ok(reaped) => log_info("lobbies.reaped", json!({ "lobbies": reaped })),
            Err(error) => log_warn("lobbies.sweep_failed", json!({ "message": error.to_string() })),
        }
        // R2422000, last: each claim it settles re-runs its check, the slowest step.
        match settling.track(crate::api::practice::sweep_unsettled(&app).await) {
            Ok(swept) if swept == Swept::default() => {}
            Ok(swept) => log_info(
                "practice.swept",
                json!({ "paid": swept.paid, "refused": swept.refused }),
            ),
            Err(error) => log_warn("practice.sweep_failed", json!({ "message": error.to_string() })),
        }
        // R4317001, after the sweep (which settles a lapsed claim, making it deletable): lapsed seeds.
        match pruning.track(crate::api::practice::purge_lapsed(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("practice.pruned", json!({ "seeds": purged })),
            Err(error) => log_warn("practice.prune_failed", json!({ "message": error.to_string() })),
        }
        tokio::time::sleep(Duration::from_secs(RETENTION_PURGE_INTERVAL_SECONDS as u64)).await;
    }
}
