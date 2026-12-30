//! Telling a player it is their move (SPEC §9.13, #3727), and the sweep that keeps the daily games going
//! while nobody is online. What to send is `jackioh_shared::notify::decide_notify`'s, pure; this file
//! reads its inputs and sends what it answers.
//!
//! - Email goes through Resend (`PLAYER_EMAIL_API_URL`) under `PLAYER_RESEND_API_KEY`, with RFC 8058's
//!   one-click unsubscribe (`List-Unsubscribe`, `List-Unsubscribe-Post`) and a link to each waiting
//!   game's board. With the key unset none is sent. At most `DAILY_PLAYER_EMAILS_PER_DAY` go in a UTC
//!   day across every account (#3843); past it, push only.
//! - Web Push goes to every device the account turned it on for (`daily::webpush`); a subscription its
//!   push service answers 404, 410 or 403 (the VAPID keys changed) is deleted. With the VAPID keys unset
//!   none is sent.
//! - After a move the decision runs on one task (`NotifyQueue`), once the move has been answered: a slow
//!   or failing service delays only the notifications behind it, never a move. The task and the sweep
//!   decide for one profile at a time under `DailyState::notify_lock`, so a move landing while a sweep
//!   sends notifies once.
//! - The sweep (`POST /daily-sweep`, the Worker's hourly cron, and `run_sweeper` while the server is
//!   awake) lapses old invites, ends every game whose move ran out (R3727000), decides for every player
//!   a game waits on, and deletes the feed's rows past `NOTIFICATIONS_KEEP_DAYS` (R4039000).
//! - Email and Web Push are extras: the in-game feed (`crate::notifications`) is always on, and
//!   `GET /api/daily/settings`'s `emailAvailable` says whether email is sent at all.
//! - `GET`/`PUT /api/daily/settings`, `POST`/`DELETE /api/daily/push`, `GET`/`POST /api/daily/unsubscribe`.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::body::Body;
use axum::http::{StatusCode, header};
use axum::response::Response;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

use jackioh_shared::economy::rewards::utc_day_bounds;
use jackioh_shared::notify::{NotifyInput, NotifyPlan, WaitingGame, decide_notify, next_notify_at};

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiResult, Req, bad_request, bool as body_bool, lock, log_warn, ok};
use crate::api::queue::new_uuid;
use crate::app::App;
use crate::config::{
    DAILY_NOTIFY_QUEUE, DAILY_PLAYER_EMAILS_PER_DAY, DAILY_SWEEP_MINUTES, MS_PER_DAY,
    NOTIFICATIONS_KEEP_DAYS, PLAYER_EMAIL_FROM, PLAYER_EMAIL_TIMEOUT_MS, PUSH_ACCOUNT_DEADLINE_MS,
    PUSH_FIELD_MAX_LENGTH, PUSH_MAX_DEVICES,
};
use crate::daily::games::{load, settle, waiting_of};
use crate::daily::webpush::{self, PushOutcome, Subscription};
use crate::db::store::{DailyGameRow, DailyNotifyRow, PushSubRow, StoreError, Tx};
use crate::loops::FailingStreak;
use crate::social::live::push_social;
use crate::social::{no_content, profiles_by_id};

fn site(app: &App) -> String {
    app.env
        .public_origins
        .first()
        .map(|origin| origin.trim_end_matches('/').to_string())
        .unwrap_or_default()
}

#[derive(Default)]
struct Sent {
    emailed: bool,
    pushed: bool,
}

/// Decides for `profile_id` at `now` and sends what is due, marking each channel that went.
///
/// Holds `DailyState::notify_lock` across decide, claim, send and mark-sent, so the after-move task
/// and the sweep never decide for one account at once: the second waits, re-reads
/// `last_email_at`/`last_push_at` and finds nothing due (§9.13). Each sent channel is marked with
/// the later of `now` and the newest `since` among the games listed, so a game whose move landed
/// after `now` counts as announced (R5548000).
async fn notify_one(app: &Arc<App>, profile_id: &str, now: i64) -> Result<Sent, ApiError> {
    let guard = app.daily.notify_lock(profile_id);
    let _held = guard.lock().await;
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let rows = tx.daily_games_of(profile_id, 0).await?;
    let waiting = waiting_at(&rows, profile_id, now);
    if waiting.is_empty() {
        tx.commit().await?;
        return Ok(Sent::default());
    }
    let Account {
        input,
        email,
        settings,
        subscriptions,
    } = read_account(app, &mut tx, profile_id, waiting).await?;
    let mut plan = decide_notify(&input, now);
    // Only the email names the opponents, so only it reads them.
    let opponents: IndexMap<String, String> = if plan.email {
        let ids: Vec<String> = rows
            .iter()
            .flat_map(|row| [row.players.0.clone(), row.players.1.clone()])
            .filter(|id| id != profile_id)
            .collect();
        let people = profiles_by_id(&mut tx, &ids).await?;
        rows.iter()
            .filter_map(|row| {
                let other = if row.players.0 == profile_id {
                    &row.players.1
                } else {
                    &row.players.0
                };
                Some((row.match_id.clone(), people.get(other)?.username()))
            })
            .collect()
    } else {
        IndexMap::new()
    };
    let covered = (plan.email || plan.push).then(|| {
        plan.games
            .iter()
            .map(|game| game.since)
            .max()
            .unwrap_or(now)
            .max(now)
    });
    let mut push_claim: Option<(Option<i64>, i64)> = None;
    if plan.push {
        let covered = covered.expect("a push plan lists its games");
        if tx
            .daily_notify_push_claim(profile_id, settings.last_push_at, covered)
            .await?
        {
            push_claim = Some((settings.last_push_at, covered));
        } else {
            plan.push = false;
        }
    }
    tx.commit().await?;
    let mut sent = Sent::default();
    if plan.email {
        // #3843: one of the UTC day's `DAILY_PLAYER_EMAILS_PER_DAY`, taken before the send, so player
        // mail never spends the Resend day sign-in and password mail share. Past it nothing is marked
        // sent: the email goes the next day, and the push still goes.
        let day = utc_day_bounds(now).0;
        match claim_email(app, day).await {
            Ok(true) => {
                if let Some(to) = app.auth.mail_to(&email).await {
                    sent.emailed = send_email(
                        app,
                        profile_id,
                        input.last_email_at,
                        &to,
                        &settings.unsubscribe_token,
                        &plan,
                        &opponents,
                    )
                    .await;
                }
                if !sent.emailed {
                    release_email(app, day).await;
                }
            }
            Ok(false) => {
                if app.daily.first_capped(day) {
                    log_warn(
                        "daily.email.capped",
                        json!({ "day": day, "cap": DAILY_PLAYER_EMAILS_PER_DAY }),
                    );
                }
            }
            // The push is claimed already, so it still goes; the email, unmarked, is due at the next sweep.
            Err(error) => {
                tracing::warn!(event = "daily.email.claim_failed", day, message = %error);
            }
        }
    }
    if plan.push {
        sent.pushed = send_pushes(app, &subscriptions, &plan, now).await;
        if !sent.pushed
            && let Some((old, claimed)) = push_claim
        {
            let released = async {
                let mut tx = app.db.begin(Some(profile_id)).await?;
                let released = tx.daily_notify_push_release(profile_id, claimed, old).await?;
                tx.commit().await?;
                Ok::<bool, ApiError>(released)
            }
            .await;
            if let Err(error) = released {
                tracing::warn!(event = "daily.push.release_failed", message = %error);
            }
        }
    }
    if sent.emailed {
        let covered = covered.expect("an email plan lists its games");
        let mut tx = app.db.begin(Some(profile_id)).await?;
        tx.daily_notify_sent(profile_id, Some(covered), None).await?;
        tx.commit().await?;
    }
    Ok(sent)
}

struct Account {
    input: NotifyInput,
    email: String,
    settings: DailyNotifyRow,
    subscriptions: Vec<PushSubRow>,
}

async fn read_account(
    app: &App,
    tx: &mut Tx<'_>,
    profile_id: &str,
    waiting: Vec<WaitingGame>,
) -> Result<Account, StoreError> {
    let settings = tx.daily_notify_get(profile_id).await?;
    let profile = tx.profiles_get_by_id(profile_id).await?;
    let subscriptions = tx.push_subs_of(profile_id).await?;
    let email = profile.map(|profile| profile.email).unwrap_or_default();
    let input = notify_input(app, &settings, &email, &subscriptions, waiting);
    Ok(Account {
        input,
        email,
        settings,
        subscriptions,
    })
}

/// What [`read_account`] decides from, one builder for every reader so none drifts.
fn notify_input(
    app: &App,
    settings: &DailyNotifyRow,
    email: &str,
    subscriptions: &[PushSubRow],
    waiting: Vec<WaitingGame>,
) -> NotifyInput {
    NotifyInput {
        // A channel whose keys the server was not given is off (§9.13).
        email_on: settings.email_on && app.daily.mailer.is_some(),
        has_email: !email.trim().is_empty(),
        push_devices: if app.daily.push.is_some() {
            u32::try_from(subscriptions.len()).unwrap_or(u32::MAX)
        } else {
            0
        },
        last_email_at: settings.last_email_at,
        last_push_at: settings.last_push_at,
        waiting,
    }
}

/// [`read_account`] for every waiting account: one statement each for settings, profiles and devices.
async fn read_accounts(
    app: &App,
    tx: &mut Tx<'_>,
    waiting: &IndexMap<String, Vec<WaitingGame>>,
) -> Result<IndexMap<String, Account>, StoreError> {
    let ids: Vec<String> = waiting.keys().cloned().collect();
    let settings = tx.daily_notify_get_many(&ids).await?;
    let profiles = tx.profiles_get_many(&ids).await?;
    let subscriptions = tx.push_subs_of_many(&ids).await?;
    let emails: IndexMap<&str, &str> = profiles
        .iter()
        .map(|profile| (profile.id.as_str(), profile.email.as_str()))
        .collect();
    let mut out = IndexMap::new();
    for (profile_id, games) in waiting {
        let (Some(row), Some(subs)) = (settings.get(profile_id), subscriptions.get(profile_id)) else {
            continue;
        };
        let email = emails.get(profile_id.as_str()).copied().unwrap_or_default();
        let input = notify_input(app, row, email, subs, games.clone());
        out.insert(
            profile_id.clone(),
            Account {
                input,
                email: email.to_string(),
                settings: row.clone(),
                subscriptions: subs.clone(),
            },
        );
    }
    Ok(out)
}

fn waiting_at(rows: &[DailyGameRow], profile_id: &str, now: i64) -> Vec<WaitingGame> {
    waiting_of(rows, profile_id)
        .into_iter()
        .filter(|(_, _, deadline)| *deadline > now)
        .map(|(match_id, since, deadline)| WaitingGame {
            match_id,
            since,
            deadline,
        })
        .collect()
}

/// #3843: takes one of the UTC day's player emails (`Tx::daily_email_claim`); false once the day's
/// `DAILY_PLAYER_EMAILS_PER_DAY` are all taken.
async fn claim_email(app: &App, day: i64) -> Result<bool, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let claimed = tx.daily_email_claim(day, DAILY_PLAYER_EMAILS_PER_DAY).await?;
    tx.commit().await?;
    Ok(claimed)
}

/// #3843: gives back the email a failed send took. One that cannot be given back is logged and left
/// spent: the cap holds one fewer that day, never one more.
async fn release_email(app: &App, day: i64) {
    let released = async {
        let mut tx = app.db.begin(None).await?;
        tx.daily_email_release(day).await?;
        tx.commit().await
    }
    .await;
    if let Err(error) = released {
        tracing::warn!(event = "daily.email.release_failed", day, message = %error);
    }
}

fn subject_of(plan: &NotifyPlan) -> String {
    match plan.games.len() {
        1 => "Your move in a JackiOh daily game".to_string(),
        n => format!("Your move in {n} JackiOh daily games"),
    }
}

/// Resend `Idempotency-Key` (§9.13): the previous mark, so a retry reuses the key and the reminder is new.
fn email_key(profile_id: &str, last_email_at: Option<i64>, plan: &NotifyPlan) -> String {
    let mut pairs: Vec<(&str, i64)> = plan
        .games
        .iter()
        .map(|game| (game.match_id.as_str(), game.since))
        .collect();
    pairs.sort_unstable();
    let mut hasher = Sha256::new();
    hasher.update(profile_id.as_bytes());
    hasher.update([0x1f]);
    match last_email_at {
        None => hasher.update([0]),
        Some(at) => {
            hasher.update([1]);
            hasher.update(at.to_le_bytes());
        }
    }
    for (match_id, since) in pairs {
        hasher.update([0x1f]);
        hasher.update(match_id.as_bytes());
        hasher.update([0x1f]);
        hasher.update(since.to_le_bytes());
    }
    format!("daily/{}", crate::api::crypto::hex(&hasher.finalize()))
}

async fn send_email(
    app: &App,
    profile_id: &str,
    last_email_at: Option<i64>,
    to: &str,
    token: &str,
    plan: &NotifyPlan,
    opponents: &IndexMap<String, String>,
) -> bool {
    let Some(mailer) = &app.daily.mailer else {
        return false;
    };
    let site = site(app);
    let unsubscribe = format!("{site}/api/daily/unsubscribe?token={token}");
    let lines: Vec<String> = plan
        .games
        .iter()
        .map(|game| {
            let against = opponents
                .get(&game.match_id)
                .map(|name| format!(" against {name}"))
                .unwrap_or_default();
            format!("- Your game{against}: {site}/daily/{}", game.match_id)
        })
        .collect();
    let text = format!(
        "It's your move.\n\n{}\n\nTo stop these emails: {unsubscribe}\n",
        lines.join("\n")
    );
    let sent = mailer
        .http
        .post(&mailer.api)
        .bearer_auth(&mailer.key)
        .header("user-agent", "jackioh-server")
        .header("idempotency-key", email_key(profile_id, last_email_at, plan))
        .timeout(Duration::from_millis(PLAYER_EMAIL_TIMEOUT_MS))
        .json(&json!({
            "from": PLAYER_EMAIL_FROM,
            "to": [to],
            "subject": subject_of(plan),
            "text": text,
            // RFC 2369 and RFC 8058: one click unsubscribes.
            "headers": {
                "List-Unsubscribe": format!("<{unsubscribe}>"),
                "List-Unsubscribe-Post": "List-Unsubscribe=One-Click",
            },
        }))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status);
    match sent {
        Ok(_) => {
            tracing::info!(event = "daily.emailed", profileId = %profile_id, games = plan.games.len());
            true
        }
        Err(error) => {
            tracing::warn!(event = "daily.email.failed", profileId = %profile_id, message = %error);
            false
        }
    }
}

/// The Web Push message for `plan`: `title`, `body` and `url`, nothing secret (R5725000).
pub fn push_payload(plan: &NotifyPlan) -> Value {
    let first = plan
        .games
        .first()
        .map(|game| game.match_id.as_str())
        .unwrap_or_default();
    json!({
        "title": subject_of(plan),
        "body": "Open JackiOh to play your move.",
        "url": if plan.games.len() == 1 { format!("/daily/{first}") } else { "/daily".to_string() },
    })
}

async fn send_pushes(app: &Arc<App>, subscriptions: &[PushSubRow], plan: &NotifyPlan, now: i64) -> bool {
    if app.daily.push.is_none() {
        return false;
    }
    let payload = push_payload(plan);
    // One task per device, all at once: a hanging push service stalls only its own send, never the
    // account's other devices (§9.13). Each task owns an `Arc<App>` clone and its row's fields, so
    // the fan-out needs no `'static` borrow of the caller; `subscriptions.len()` is already capped
    // at `PUSH_MAX_DEVICES`, so it is bounded without a new limit.
    let mut sending = JoinSet::new();
    for (index, row) in subscriptions.iter().enumerate() {
        let app = Arc::clone(app);
        let endpoint = row.endpoint.clone();
        let p256dh = row.p256dh.clone();
        let auth = row.auth.clone();
        let payload = payload.clone();
        sending.spawn(async move {
            let subscription = Subscription {
                endpoint: &endpoint,
                p256dh: &p256dh,
                auth: &auth,
            };
            let outcome = match app.daily.push.as_ref() {
                Some(keys) => webpush::send(&app.daily.http, keys, &subscription, &payload, now / 1000).await,
                None => PushOutcome::Failed("the server has no VAPID keys".to_string()),
            };
            (index, outcome)
        });
    }
    // The per-send `PUSH_TIMEOUT_MS` caps each device; this deadline is only a backstop so one slow
    // host cannot stall the sweep. Sends finished before it keep their outcomes; the rest count as
    // failed, and dropping the set aborts their tasks.
    let mut outcomes: Vec<Option<PushOutcome>> = (0..subscriptions.len()).map(|_| None).collect();
    let drained = async {
        while let Some(joined) = sending.join_next().await {
            match joined {
                Ok((index, outcome)) => outcomes[index] = Some(outcome),
                Err(error) => tracing::warn!(event = "daily.push.failed", reason = %error),
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_millis(PUSH_ACCOUNT_DEADLINE_MS), drained).await;
    // In subscription order, so concurrency does not interleave the logs.
    let mut any = false;
    let mut gone: Vec<&str> = Vec::new();
    for (row, outcome) in subscriptions.iter().zip(outcomes.iter_mut()) {
        match outcome
            .take()
            .unwrap_or_else(|| PushOutcome::Failed("the per-account push deadline passed".to_string()))
        {
            PushOutcome::Sent => any = true,
            PushOutcome::Gone => {
                tracing::info!(event = "daily.push.gone", profileId = %row.profile_id);
                gone.push(row.endpoint.as_str());
            }
            PushOutcome::Failed(reason) => {
                tracing::warn!(event = "daily.push.failed", profileId = %row.profile_id, reason = %reason);
            }
        }
    }
    if !gone.is_empty() {
        let deleted = async {
            let mut tx = app.db.begin(None).await?;
            for endpoint in &gone {
                tx.push_subs_delete(endpoint, None).await?;
            }
            tx.commit().await
        }
        .await;
        if let Err(error) = deleted {
            tracing::warn!(event = "daily.push.delete_failed", message = %error);
        }
    }
    any
}

/// The profiles the notifier's task has yet to decide for (§9.13), taken in the order they came by one
/// task started by the first move; a move never waits for it.
pub struct NotifyQueue {
    sender: OnceLock<mpsc::Sender<String>>,
    /// The profiles in the channel. One in it is not queued again, so two moves before the task reaches
    /// it decide once.
    queued: Mutex<IndexSet<String>>,
    busy: watch::Sender<usize>,
}

impl Default for NotifyQueue {
    fn default() -> NotifyQueue {
        NotifyQueue {
            sender: OnceLock::new(),
            queued: Mutex::new(IndexSet::new()),
            busy: watch::Sender::new(0),
        }
    }
}

impl NotifyQueue {
    /// Queues each of `profiles` not yet in the channel. One the channel cannot take is dropped and
    /// logged: nothing unsent is marked sent, so the next sweep decides for it.
    fn enqueue(&self, app: &Arc<App>, profiles: &[&str]) {
        let sender = self.sender.get_or_init(|| start(app));
        // Held across `try_send`, which never waits, so the set and the channel agree: the task's
        // removal of a profile waits for this insert.
        let mut queued = lock(&self.queued);
        for profile_id in profiles {
            if queued.contains(*profile_id) {
                continue;
            }
            match sender.try_send((*profile_id).to_string()) {
                Ok(()) => {
                    queued.insert((*profile_id).to_string());
                    self.busy.send_modify(|busy| *busy += 1);
                }
                Err(error) => log_warn(
                    "daily.notify.dropped",
                    json!({ "profileId": profile_id, "message": error.to_string() }),
                ),
            }
        }
    }

    /// Resolves once nothing is queued or being decided for. Tests wait on it; the server never does:
    /// what a stop leaves unsent, the next sweep sends.
    pub async fn idle(&self) {
        let mut busy = self.busy.subscribe();
        let _ = busy.wait_for(|busy| *busy == 0).await;
    }
}

/// The notifier's task: decides for each profile in the order queued, one at a time. It holds the app
/// only for the profile in hand, so it ends when the app is dropped.
fn start(app: &Arc<App>) -> mpsc::Sender<String> {
    let (sender, mut receiver) = mpsc::channel::<String>(DAILY_NOTIFY_QUEUE);
    let app = Arc::downgrade(app);
    tokio::spawn(async move {
        while let Some(profile_id) = receiver.recv().await {
            let Some(app) = app.upgrade() else { break };
            // Taken off before it is decided for: a move that lands meanwhile queues it again.
            lock(&app.daily.notifier.queued).shift_remove(profile_id.as_str());
            if let Err(error) = notify_one(&app, &profile_id, app.daily.now()).await {
                log_warn(
                    "daily.notify_failed",
                    json!({ "profileId": profile_id, "message": error.message }),
                );
            }
            app.daily
                .notifier
                .busy
                .send_modify(|busy| *busy = busy.saturating_sub(1));
        }
    });
    sender
}

/// After a start, or a move that passed: queues each of `profiles` for the notifier's task and returns,
/// so the answer never waits on a mail or push service (§9.13). A start passes both players; a move only
/// the accounts that gained it (R9531000).
pub(crate) fn after_move(app: &Arc<App>, profiles: &[&str]) {
    app.daily.notifier.enqueue(app, profiles);
}

#[derive(Default, serde::Serialize)]
pub struct Swept {
    pub expired: usize,
    pub purged: usize,
    pub settled: usize,
    pub emailed: usize,
    pub pushed: usize,
}

/// §9.13: one sweep at `now`; nothing while another sweep runs, which does this one's work.
/// [`decide_notify`] only picks the candidates; [`notify_one`] re-decides each under `notify_lock` (#4479).
pub async fn sweep(app: &Arc<App>, now: i64) -> Result<Swept, ApiError> {
    let mut swept = Swept::default();
    let Some(_running) = app.daily.begin_sweep() else {
        tracing::info!(event = "daily.sweep.skipped");
        return Ok(swept);
    };
    let mut tx = app.db.begin(None).await?;
    let lapsed = tx.daily_invites_expire(now).await?;
    // R4390000: an invite is kept no longer than its lapse; the just-expired rows are already in `lapsed`.
    let deleted = tx.daily_invites_purge(now).await?;
    let due = tx.daily_games_due(now).await?;
    let purged = tx
        .notifications_purge(now - NOTIFICATIONS_KEEP_DAYS * MS_PER_DAY)
        .await?;
    tx.commit().await?;
    if purged > 0 {
        tracing::info!(event = "notifications.purged", rows = purged);
    }
    if deleted > 0 {
        tracing::info!(event = "daily.invites.purged", rows = deleted);
    }
    swept.expired = lapsed.len();
    swept.purged = usize::try_from(deleted).unwrap_or_default();
    for invite in &lapsed {
        let mut told = vec![invite.from_profile.as_str()];
        told.extend(invite.to_profile.as_deref());
        push_social(app, &told);
    }
    for match_id in due {
        let settled = async {
            match load(app, &match_id).await? {
                Some(loaded) => Box::pin(settle(app, loaded, now)).await.map(|_| true),
                None => Ok(false),
            }
        }
        .await;
        match settled {
            Ok(true) => swept.settled += 1,
            Ok(false) => {}
            Err(error) => log_warn(
                "daily.settle_failed",
                json!({ "matchId": match_id, "message": error.message }),
            ),
        }
    }
    let mut tx = app.db.begin(None).await?;
    let running = tx.daily_games_running().await?;
    let mut holders: IndexSet<String> = IndexSet::new();
    for row in &running {
        for player in [&row.players.0, &row.players.1] {
            if !waiting_of(std::slice::from_ref(row), player).is_empty() {
                holders.insert(player.clone());
            }
        }
    }
    let mut waiting: IndexMap<String, Vec<WaitingGame>> = IndexMap::new();
    for holder in &holders {
        let games = waiting_at(&running, holder, now);
        if !games.is_empty() {
            waiting.insert(holder.clone(), games);
        }
    }
    let candidates = read_accounts(app, &mut tx, &waiting).await?;
    tx.commit().await?;
    for (profile_id, account) in &candidates {
        let plan = decide_notify(&account.input, now);
        if !plan.email && !plan.push {
            continue;
        }
        match notify_one(app, profile_id, now).await {
            Ok(sent) => {
                swept.emailed += usize::from(sent.emailed);
                swept.pushed += usize::from(sent.pushed);
            }
            Err(error) => log_warn(
                "daily.notify_failed",
                json!({ "profileId": profile_id, "message": error.message }),
            ),
        }
    }
    Ok(swept)
}

/// `POST /daily-sweep`: the Worker's hourly cron. Outside `/api`, so only the Worker reaches it.
pub async fn sweep_route(app: &Arc<App>, _req: Req) -> ApiResult {
    let swept = sweep(app, app.daily.now()).await?;
    tracing::info!(
        event = "daily.swept",
        expired = swept.expired,
        purged = swept.purged,
        settled = swept.settled,
        emailed = swept.emailed,
        pushed = swept.pushed
    );
    Ok(ok(
        serde_json::to_value(&swept).map_err(|error| ApiError::internal(error.to_string()))?
    ))
}

/// R4691000: the first time at or after `now` a sweep has something to do (SPEC §9.13), or `None` when
/// nothing will until a request changes what is stored: a running game's deadline (now, for one past it
/// or a result to write again), each waiting account's next notification (`next_notify_at`), the next
/// invite to lapse and the oldest feed row's `NOTIFICATIONS_KEEP_DAYS`. Each request runs on an awake
/// server, so the answer as it goes to sleep holds until it wakes: the Worker asks then
/// (`GET /daily-next`), and its hourly cron leaves a sleeping server asleep until then.
pub async fn next_due(app: &Arc<App>, now: i64) -> Result<Option<i64>, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let overdue = !tx.daily_games_due(now).await?.is_empty();
    let running = tx.daily_games_running().await?;
    let lapse = tx.daily_invites_next_lapse().await?;
    let oldest = tx.notifications_oldest_at().await?;
    let mut due: Vec<i64> = running.iter().filter_map(|row| row.next_deadline_at).collect();
    if overdue {
        due.push(now);
    }
    due.extend(lapse);
    due.extend(oldest.map(|at| at + NOTIFICATIONS_KEEP_DAYS * MS_PER_DAY + 1));
    let mut holders: IndexSet<&str> = IndexSet::new();
    for row in &running {
        holders.extend([row.players.0.as_str(), row.players.1.as_str()]);
    }
    let mut waiting: IndexMap<String, Vec<WaitingGame>> = IndexMap::new();
    for holder in holders {
        let games = waiting_at(&running, holder, now);
        if !games.is_empty() {
            waiting.insert(holder.to_string(), games);
        }
    }
    let accounts = read_accounts(app, &mut tx, &waiting).await?;
    for account in accounts.values() {
        due.extend(next_notify_at(&account.input, now));
    }
    tx.commit().await?;
    Ok(due.into_iter().min().map(|at| at.max(now)))
}

/// `GET /daily-next`: [`next_due`] as `{ "nextDueAt": <epoch ms> | null }`, for the Worker as the server
/// goes to sleep. Outside `/api`, so only the Worker reaches it.
pub async fn next_due_route(app: &Arc<App>, _req: Req) -> ApiResult {
    let next = next_due(app, app.daily.now()).await?;
    Ok(ok(json!({ "nextDueAt": next })))
}

pub async fn run_sweeper(app: Arc<App>) {
    // #3770: a sweep failing on every pass for a while is an alert, not a warning each time.
    let mut sweeping = FailingStreak::new("daily.sweeper");
    loop {
        tokio::time::sleep(Duration::from_secs(DAILY_SWEEP_MINUTES * 60)).await;
        if let Err(error) = sweeping.track(sweep(&app, app.daily.now()).await) {
            log_warn("daily.sweep_failed", json!({ "message": error.message }));
        }
    }
}

async fn settings_json(app: &App, profile_id: &str, email: &str) -> Result<Value, ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let settings = tx.daily_notify_get(profile_id).await?;
    let devices = tx.push_subs_count(profile_id).await?;
    tx.commit().await?;
    Ok(json!({
        "emailOn": settings.email_on,
        "hasEmail": !email.trim().is_empty(),
        "vapidPublicKey": app.daily.push.as_ref().map(|keys| keys.public_key()),
        "pushDevices": devices,
        // R4039000: whether the server sends player email at all (PLAYER_RESEND_API_KEY).
        "emailAvailable": app.daily.mailer.is_some(),
    }))
}

pub async fn get_settings(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    Ok(ok(settings_json(app, &profile.id, &profile.email).await?))
}

pub async fn put_settings(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let email_on = body_bool(&req.body, "emailOn")?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    tx.daily_notify_put(&profile.id, email_on).await?;
    tx.commit().await?;
    Ok(ok(settings_json(app, &profile.id, &profile.email).await?))
}

fn field(value: Option<&Value>, name: &str) -> Result<String, ApiError> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty() && text.len() <= PUSH_FIELD_MAX_LENGTH)
        .map(str::to_string)
        .ok_or_else(|| bad_request(format!("\"{name}\" must be a push subscription's")))
}

pub async fn add_push(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let endpoint = field(req.body.get("endpoint"), "endpoint")?;
    // §9.8: a browser's push service only, so a push reaches nothing the caller picks.
    if !webpush::is_push_service(&endpoint) {
        return Err(bad_request(
            "We can't send notifications through this browser's push service. Try another browser.",
        ));
    }
    let keys = req.body.get("keys");
    let p256dh = field(keys.and_then(|keys| keys.get("p256dh")), "keys.p256dh")?;
    let auth = field(keys.and_then(|keys| keys.get("auth")), "keys.auth")?;
    // §9.8: keys that can never encrypt would fail every sweep and never be healed, so they are refused here.
    if let Err(problem) = webpush::decode_keys(&p256dh, &auth) {
        return Err(bad_request(format!(
            "\"keys.p256dh\" and \"keys.auth\" must be a push subscription's: {problem}"
        )));
    }
    let row = PushSubRow {
        id: new_uuid(),
        profile_id: me.clone(),
        endpoint,
        p256dh,
        auth,
        created_at: app.daily.now(),
    };
    let mut tx = app.db.begin(Some(&me)).await?;
    tx.push_subs_add(&row).await?;
    let held = tx.push_subs_of(&me).await?;
    for old in held.iter().take(held.len().saturating_sub(PUSH_MAX_DEVICES)) {
        tx.push_subs_delete(&old.endpoint, Some(&me)).await?;
    }
    tx.commit().await?;
    Ok(no_content())
}

pub async fn remove_push(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let endpoint = field(req.body.get("endpoint"), "endpoint")?;
    let mut tx = app.db.begin(Some(&me)).await?;
    tx.push_subs_delete(&endpoint, Some(&me)).await?;
    tx.commit().await?;
    Ok(no_content())
}

/// Turns the email off for the token's account; false for a token that is none.
async fn unsubscribe(app: &App, req: &Req) -> Result<bool, ApiError> {
    let token = req.query.get("token").cloned().unwrap_or_default();
    let mut tx = app.db.begin(None).await?;
    let done = tx.daily_notify_unsubscribe(&token).await?;
    tx.commit().await?;
    Ok(done)
}

const NOT_OURS: &str =
    "That link is not one of ours anymore. You can turn daily game emails off on the Daily games page.";

fn html_page(body: &str) -> ApiResult {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>JackiOh</title></head><body>{body}</body></html>"
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Body::from(page))
        .map_err(|error| ApiError::internal(error.to_string()))
}

/// `GET /api/daily/unsubscribe?token=`: the email's own link, a page whose button turns the emails off.
/// Opening it changes nothing (RFC 8058 §1): a mail scanner that follows every link turns nobody's
/// emails off. A token is a uuid, and only its parsed form reaches the page.
pub async fn unsubscribe_page(_app: &Arc<App>, req: Req) -> ApiResult {
    let token = req.query.get("token").map(String::as_str).unwrap_or_default();
    let Ok(token) = uuid::Uuid::parse_str(token) else {
        return html_page(&format!("<p>{NOT_OURS}</p>"));
    };
    html_page(&format!(
        "<p>Stop the emails about your daily games?</p>\
         <form method=\"post\" action=\"/api/daily/unsubscribe?token={token}\">\
         <input type=\"hidden\" name=\"List-Unsubscribe\" value=\"One-Click\">\
         <button type=\"submit\">Turn off daily game emails</button></form>"
    ))
}

/// `POST /api/daily/unsubscribe?token=`: RFC 8058's one-click unsubscribe, and the page's button: a
/// page saying what came of it.
pub async fn unsubscribe_post(app: &Arc<App>, req: Req) -> ApiResult {
    if unsubscribe(app, &req).await? {
        html_page(
            "<p>You won't get emails about your daily games anymore. You can turn them on again on the Daily games page.</p>",
        )
    } else {
        html_page(&format!("<p>{NOT_OURS}</p>"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(match_id: &str, since: i64) -> WaitingGame {
        WaitingGame {
            match_id: match_id.to_string(),
            since,
            deadline: since + 3 * 24 * 60 * 60 * 1000,
        }
    }

    fn plan(games: Vec<WaitingGame>) -> NotifyPlan {
        NotifyPlan {
            email: true,
            push: false,
            games,
        }
    }

    #[test]
    fn daily_email_key_is_stable_for_a_retry_and_splits_on_plan_or_mark() {
        let mark = Some(1_769_472_000_000);
        let games = vec![game("match-b", 1_000), game("match-a", 2_000)];
        let key = email_key("profile-1", mark, &plan(games.clone()));
        assert_eq!(
            email_key("profile-1", mark, &plan(games.clone())),
            key,
            "a retry of the same plan reuses its key",
        );
        assert_eq!(
            email_key(
                "profile-1",
                mark,
                &plan(vec![game("match-a", 2_000), game("match-b", 1_000)])
            ),
            key,
            "the key does not depend on the plan's listing order",
        );
        assert_ne!(
            email_key("profile-1", mark, &plan(vec![game("match-a", 2_000)])),
            key,
            "a changed game set keys differently",
        );
        assert_ne!(
            email_key(
                "profile-1",
                mark,
                &plan(vec![game("match-a", 2_000), game("match-b", 3_000)])
            ),
            key,
            "a new move (a new `since`) keys differently",
        );
        assert_ne!(
            email_key("profile-1", mark.map(|at| at + 1), &plan(games.clone())),
            key,
            "a different previous mark keys differently",
        );
        assert_ne!(
            email_key("profile-2", mark, &plan(games.clone())),
            key,
            "another profile keys differently",
        );
        assert_ne!(
            email_key("profile-1", None, &plan(games.clone())),
            email_key("profile-1", Some(0), &plan(games)),
            "no mark differs from a mark at zero",
        );
        assert!(key.len() <= 256, "Resend's longest key: {key}");
    }

    #[test]
    fn daily_reminder_on_the_day_of_the_first_email_keys_differently() {
        const HOUR_MS: i64 = 60 * 60 * 1000;
        let passed = 1_769_472_000_000 + 2 * HOUR_MS;
        let games = vec![game("match-a", passed)];
        let first = email_key("profile-1", None, &plan(games.clone()));
        let reminder = email_key("profile-1", Some(passed), &plan(games.clone()));
        assert_ne!(
            reminder, first,
            "the reminder is a new send, not a replay of the first email",
        );
        assert_eq!(
            email_key("profile-1", Some(passed), &plan(games)),
            reminder,
            "a retry of the reminder reuses its key",
        );
    }
}
