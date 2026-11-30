//! Telling a player it is their move (SPEC §9.13, #3727), and the sweep that keeps the daily games going
//! while nobody is online. What to send is `jackioh_shared::notify::decide_notify`'s, pure; this file
//! only reads its inputs and sends what it answers.
//!
//! - Email goes through Resend (`PLAYER_EMAIL_API_URL`) under the player mail's own key
//!   (`PLAYER_RESEND_API_KEY`), with RFC 8058's one-click unsubscribe (`List-Unsubscribe`,
//!   `List-Unsubscribe-Post`) and a link to each waiting game's board. With the key unset none is sent.
//!   At most `DAILY_PLAYER_EMAILS_PER_DAY` go in a UTC day across every account (#3843); past it, push
//!   only.
//! - Web Push goes to every device the account turned it on for (`daily::webpush`); a subscription
//!   its push service answers 404, 410 or 403 (the VAPID keys changed) is deleted. With the VAPID
//!   keys unset none is sent.
//! - After a move the decision runs on one task (`NotifyQueue`), once the move has been answered: a slow or
//!   failing mail or push service delays only the notifications behind it, never a player's move.
//!   The task and the sweep decide for one profile at a time under its `DailyState::notify_lock`,
//!   so a move landing while a sweep sends notifies once, not twice.
//! - The sweep (`POST /daily-sweep`, the Worker's hourly cron, and `run_sweeper` while the server is
//!   awake) lapses old invites, ends every game whose move ran out (R3727000), decides for every
//!   player a game waits on, and deletes the notification feed's rows past `NOTIFICATIONS_KEEP_DAYS`
//!   (R4039000).
//! - Email and Web Push are extras: the in-game feed (`crate::notifications`) is the channel that is
//!   always on, and `GET /api/daily/settings`'s `emailAvailable` says whether email is sent at all.
//! - `GET`/`PUT /api/daily/settings`, `POST`/`DELETE /api/daily/push`, and
//!   `GET`/`POST /api/daily/unsubscribe?token=`.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::body::Body;
use axum::http::{StatusCode, header};
use axum::response::Response;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};

use jackioh_shared::economy::rewards::utc_day_bounds;
use jackioh_shared::notify::{NotifyInput, NotifyPlan, WaitingGame, decide_notify, next_notify_at};

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiResult, Req, bad_request, bool as body_bool, lock, log_warn, ok, str};
use crate::api::queue::new_uuid;
use crate::app::App;
use crate::config::{
    DAILY_NOTIFY_QUEUE, DAILY_PLAYER_EMAILS_PER_DAY, DAILY_SWEEP_MINUTES, MS_PER_DAY,
    NOTIFICATIONS_KEEP_DAYS, PLAYER_EMAIL_FROM, PLAYER_EMAIL_TIMEOUT_MS, PUSH_FIELD_MAX_LENGTH,
    PUSH_MAX_DEVICES,
};
use crate::daily::games::{load, settle, waiting_of};
use crate::daily::webpush::{self, PushOutcome, Subscription};
use crate::db::store::{DailyGameRow, DailyNotifyRow, PushSubRow, StoreError, Tx};
use crate::loops::FailingStreak;
use crate::social::live::push_social;
use crate::social::{no_content, profiles_by_id};

/// The site's own address, which the emails link back to: the first public origin.
fn site(app: &App) -> String {
    app.env
        .public_origins
        .first()
        .map(|origin| origin.trim_end_matches('/').to_string())
        .unwrap_or_default()
}

/// What one decision sent.
#[derive(Default)]
struct Sent {
    emailed: bool,
    pushed: bool,
}

/// Decides for `profile_id` at `now` and sends what is due, marking each channel that went.
///
/// Holds the profile's exclusion (`DailyState::notify_lock`) across decide, send and mark-sent, so
/// the after-move task and the sweep never decide for one account at once: the second to arrive
/// waits, then re-reads fresh `last_email_at`/`last_push_at` and finds nothing due (§9.13). The
/// mark covers everything the message listed: each sent channel is marked with the later of `now`
/// and the newest `since` among the games listed, so a game whose move landed after `now` counts
/// as announced (R5548000).
async fn notify_one(app: &Arc<App>, profile_id: &str, now: i64) -> Result<Sent, ApiError> {
    let guard = app.daily.notify_lock(profile_id);
    let _held = guard.lock().await;
    let mut tx = app.db.begin(None).await?;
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
    // The opponents' names, for the email's lines.
    let opponents: IndexMap<String, String> = {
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
    };
    tx.commit().await?;
    let plan = decide_notify(&input, now);
    let mut sent = Sent::default();
    if plan.email {
        // #3843: one of the UTC day's `DAILY_PLAYER_EMAILS_PER_DAY`, taken before the send, so player
        // mail never spends the Resend day the sign-in and password mail share. Past it nothing is
        // marked sent, so the email goes the next day, and the push below still goes.
        let day = utc_day_bounds(now).0;
        if claim_email(app, day).await? {
            sent.emailed = send_email(
                app,
                profile_id,
                &email,
                &settings.unsubscribe_token,
                &plan,
                &opponents,
            )
            .await;
            if !sent.emailed {
                release_email(app, day).await;
            }
        } else if app.daily.first_capped(day) {
            log_warn(
                "daily.email.capped",
                json!({ "day": day, "cap": DAILY_PLAYER_EMAILS_PER_DAY }),
            );
        }
    }
    if plan.push {
        sent.pushed = send_pushes(app, &subscriptions, &plan, now).await;
    }
    if sent.emailed || sent.pushed {
        // R5548000: the mark covers everything the message listed, including a game whose move
        // landed after `now`: the later of `now` and the newest `since` among the games listed.
        let covered = plan
            .games
            .iter()
            .map(|game| game.since)
            .max()
            .unwrap_or(now)
            .max(now);
        let mut tx = app.db.begin(None).await?;
        tx.daily_notify_sent(
            profile_id,
            sent.emailed.then_some(covered),
            sent.pushed.then_some(covered),
        )
        .await?;
        tx.commit().await?;
    }
    Ok(sent)
}

/// What [`decide_notify`] reads of one account with `waiting` on it, and what sending needs besides.
struct Account {
    input: NotifyInput,
    email: String,
    settings: DailyNotifyRow,
    subscriptions: Vec<PushSubRow>,
}

/// Reads [`Account`] for `profile_id` in `tx`.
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
    let input = NotifyInput {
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
    };
    Ok(Account {
        input,
        email,
        settings,
        subscriptions,
    })
}

/// The games of `rows` waiting on `profile_id` at `now`. R3727000: a move past its deadline is lost,
/// settled or not yet, so it waits on nobody.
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
/// spent: the cap then holds one fewer that day, never one more.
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

/// The words of a "your move" message: its subject and the line for each game.
fn subject_of(plan: &NotifyPlan) -> String {
    match plan.games.len() {
        1 => "Your move in a JackiOh daily game".to_string(),
        n => format!("Your move in {n} JackiOh daily games"),
    }
}

/// Sends one email listing every game waiting; whether Resend took it.
async fn send_email(
    app: &App,
    profile_id: &str,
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
        .header("idempotency-key", format!("daily/{profile_id}/{}", new_uuid()))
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

/// Pushes to each device; deletes a subscription its push service says is gone. Whether one went.
async fn send_pushes(app: &App, subscriptions: &[PushSubRow], plan: &NotifyPlan, now: i64) -> bool {
    let Some(keys) = &app.daily.push else {
        return false;
    };
    let first = plan
        .games
        .first()
        .map(|game| game.match_id.as_str())
        .unwrap_or_default();
    let payload = json!({
        "title": subject_of(plan),
        "body": "Open JackiOh to play your move.",
        "url": if plan.games.len() == 1 { format!("/daily/{first}") } else { "/daily".to_string() },
    });
    let mut any = false;
    for row in subscriptions {
        let subscription = Subscription {
            endpoint: &row.endpoint,
            p256dh: &row.p256dh,
            auth: &row.auth,
        };
        match webpush::send(&app.daily.http, keys, &subscription, &payload, now / 1000).await {
            PushOutcome::Sent => any = true,
            PushOutcome::Gone => {
                tracing::info!(event = "daily.push.gone", profileId = %row.profile_id);
                let deleted = async {
                    let mut tx = app.db.begin(None).await?;
                    tx.push_subs_delete(&row.endpoint, None).await?;
                    tx.commit().await
                }
                .await;
                if let Err(error) = deleted {
                    tracing::warn!(event = "daily.push.delete_failed", message = %error);
                }
            }
            PushOutcome::Failed(reason) => {
                tracing::warn!(event = "daily.push.failed", profileId = %row.profile_id, reason = %reason);
            }
        }
    }
    any
}

/// The profiles the notifier's task has yet to decide for (§9.13). One task, started by the first move,
/// takes them in the order they came; a move never waits for it.
pub struct NotifyQueue {
    /// The task's channel, `DAILY_NOTIFY_QUEUE` deep, made together with the task.
    sender: OnceLock<mpsc::Sender<String>>,
    /// The profiles in the channel. One in it is not queued again, so two moves before the task
    /// reaches a profile decide for it once; the task takes it out as it takes it off the channel.
    queued: Mutex<IndexSet<String>>,
    /// The profiles queued or being decided for; [`NotifyQueue::idle`] waits for it to reach 0.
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
    /// Queues each of `profiles` the task has not yet got in its channel. One the channel cannot take
    /// (full, or closed) is dropped and logged: nothing unsent is marked sent, so the next sweep
    /// decides for it.
    fn enqueue(&self, app: &Arc<App>, profiles: &[&str]) {
        let sender = self.sender.get_or_init(|| start(app));
        // Held across `try_send`, which never waits, so the set and the channel agree: the task's
        // removal of a profile it took waits for this insert.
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
/// only for the profile in hand, so it ends (its channel closing) when the app is dropped.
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

/// After a move or a start: queues both players for the notifier's task and returns, so the answer
/// never waits on a mail or push service (§9.13). The one the move passed to is told once the task
/// reaches it.
pub(crate) fn after_move(app: &Arc<App>, profiles: &[&str]) {
    app.daily.notifier.enqueue(app, profiles);
}

/// What one sweep did.
#[derive(Default, serde::Serialize)]
pub struct Swept {
    pub expired: usize,
    /// Invites deleted past their lapse, whatever became of them (R4390000).
    pub purged: usize,
    pub settled: usize,
    pub emailed: usize,
    pub pushed: usize,
}

/// §9.13: one sweep at `now`; nothing while another sweep runs, which does this one's work.
pub async fn sweep(app: &Arc<App>, now: i64) -> Result<Swept, ApiError> {
    let mut swept = Swept::default();
    let Some(_running) = app.daily.begin_sweep() else {
        tracing::info!(event = "daily.sweep.skipped");
        return Ok(swept);
    };
    let mut tx = app.db.begin(None).await?;
    let lapsed = tx.daily_invites_expire(now).await?;
    // R4390000: an invite is kept no longer than its lapse, whatever became of it; the rows just
    // expired are already in `lapsed` for the pushes below.
    let deleted = tx.daily_invites_purge(now).await?;
    let due = tx.daily_games_due(now).await?;
    // R4039000: the notification feed keeps no row past NOTIFICATIONS_KEEP_DAYS, read or not.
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
        push_social(app, &told).await;
    }
    for match_id in due {
        // One game's failure is that game's: the next sweep tries it again.
        let settled = async {
            match load(app, &match_id).await? {
                Some(loaded) => settle(app, loaded, now).await.map(|_| true),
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
    tx.commit().await?;
    let mut holders: IndexSet<String> = IndexSet::new();
    for row in &running {
        for player in [&row.players.0, &row.players.1] {
            if !waiting_of(std::slice::from_ref(row), player).is_empty() {
                holders.insert(player.clone());
            }
        }
    }
    for profile_id in holders {
        match notify_one(app, &profile_id, now).await {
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
/// nothing will until a request changes what is stored: a running game's deadline (now, for one past
/// it or a result to write again), each waiting account's next notification (`next_notify_at`), the
/// next invite to lapse and the oldest feed row's `NOTIFICATIONS_KEEP_DAYS`. Only a request changes
/// any of these, and each request runs on an awake server, so the answer as it goes to sleep holds
/// until it wakes: the Worker asks then (`GET /daily-next`), and its hourly cron leaves a sleeping
/// server asleep until the time has come.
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
    // The purge deletes a row once it is older than the keep, so a millisecond past it.
    due.extend(oldest.map(|at| at + NOTIFICATIONS_KEEP_DAYS * MS_PER_DAY + 1));
    let mut holders: IndexSet<&str> = IndexSet::new();
    for row in &running {
        holders.extend([row.players.0.as_str(), row.players.1.as_str()]);
    }
    for profile_id in holders {
        let waiting = waiting_at(&running, profile_id, now);
        if waiting.is_empty() {
            continue;
        }
        let account = read_account(app, &mut tx, profile_id, waiting).await?;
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

/// The sweep every `DAILY_SWEEP_MINUTES` while the server is awake.
pub async fn run_sweeper(app: Arc<App>) {
    // #3770: a sweep that fails on every pass for a while is an alert, not just a warning each time.
    let mut sweeping = FailingStreak::new("daily.sweeper");
    loop {
        tokio::time::sleep(Duration::from_secs(DAILY_SWEEP_MINUTES * 60)).await;
        if let Err(error) = sweeping.track(sweep(&app, app.daily.now()).await) {
            log_warn("daily.sweep_failed", json!({ "message": error.message }));
        }
    }
}

/// `GET /api/daily/settings`'s answer for `profile_id`.
async fn settings_json(app: &App, profile_id: &str, email: &str) -> Result<Value, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let settings = tx.daily_notify_get(profile_id).await?;
    let devices = tx.push_subs_of(profile_id).await?.len();
    tx.commit().await?;
    Ok(json!({
        "emailOn": settings.email_on,
        "hasEmail": !email.trim().is_empty(),
        // The browser subscribes with it; null while the server sends no push.
        "vapidPublicKey": app.daily.push.as_ref().map(|keys| keys.public_key()),
        "pushDevices": devices,
        // R4039000: whether the server sends player email at all (PLAYER_RESEND_API_KEY); without it
        // the settings offer no email toggle.
        "emailAvailable": app.daily.mailer.is_some(),
    }))
}

/// `GET /api/daily/settings`.
pub async fn get_settings(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    Ok(ok(settings_json(app, &profile.id, &profile.email).await?))
}

/// `PUT /api/daily/settings` `{emailOn}`.
pub async fn put_settings(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let email_on = body_bool(&req.body, "emailOn")?;
    let mut tx = app.db.begin(None).await?;
    tx.daily_notify_put(&profile.id, email_on).await?;
    tx.commit().await?;
    Ok(ok(settings_json(app, &profile.id, &profile.email).await?))
}

/// A push subscription's field, bounded (§9.8).
fn field(value: Option<&Value>, name: &str) -> Result<String, ApiError> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty() && text.len() <= PUSH_FIELD_MAX_LENGTH)
        .map(str::to_string)
        .ok_or_else(|| bad_request(format!("\"{name}\" must be a push subscription's")))
}

/// `POST /api/daily/push` `{endpoint, keys: {p256dh, auth}}`: this device's subscription. 204.
pub async fn add_push(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let endpoint = field(req.body.get("endpoint"), "endpoint")?;
    // §9.8: a browser's push service only, so a push reaches nothing the caller picked.
    if !webpush::is_push_service(&endpoint) {
        return Err(bad_request(
            "We can't send notifications through this browser's push service. Try another browser.",
        ));
    }
    let keys = req.body.get("keys");
    let row = PushSubRow {
        id: new_uuid(),
        profile_id: me.clone(),
        endpoint,
        p256dh: field(keys.and_then(|keys| keys.get("p256dh")), "keys.p256dh")?,
        auth: field(keys.and_then(|keys| keys.get("auth")), "keys.auth")?,
        created_at: app.daily.now(),
    };
    let mut tx = app.db.begin(None).await?;
    tx.push_subs_add(&row).await?;
    // §9.8: a new device past `PUSH_MAX_DEVICES` replaces the oldest.
    let held = tx.push_subs_of(&me).await?;
    for old in held.iter().take(held.len().saturating_sub(PUSH_MAX_DEVICES)) {
        tx.push_subs_delete(&old.endpoint, Some(&me)).await?;
    }
    tx.commit().await?;
    Ok(no_content())
}

/// `DELETE /api/daily/push` `{endpoint}`: this device's subscription goes (signing out). 204.
pub async fn remove_push(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let endpoint = str(&req.body, "endpoint")?;
    let mut tx = app.db.begin(None).await?;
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

/// What a token's link says when the token is none of ours.
const NOT_OURS: &str =
    "That link is not one of ours any more. You can turn daily game emails off from the Daily screen.";

/// A small page holding `body`.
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
/// Opening it changes nothing (RFC 8058 §1): a mail scanner that follows every link in an email turns
/// nobody's emails off. The button posts what a mail client's one-click posts. A token is a uuid, and
/// only its parsed form reaches the page.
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
            "<p>You won't get emails about your daily games any more. You can turn them back on from the Daily screen.</p>",
        )
    } else {
        html_page(&format!("<p>{NOT_OURS}</p>"))
    }
}
