//! The in-game notification feed (SPEC §9.4, §9.13; R4039000; issue #4039): what happened to an account,
//! kept until it has seen it, in place of email. One row per event for one account
//! (`public.notifications`, migration 0093; `store`), written by the code that already handles the
//! event, after that code's own commit (`notify`). A daily game's end tells both players the result as
//! each sees it.
//!
//! A row replaces its recipient's unread row of the same kind, actor and subject, so a daily game's
//! newer move never stacks; nobody is told of their own act, and a block either way writes nothing and
//! deletes the rows between the two (R4348000). Each account keeps its newest `NOTIFICATIONS_KEEP` rows,
//! and the daily sweep deletes rows older than `NOTIFICATIONS_KEEP_DAYS` (`daily::notify::sweep`).
//!
//! - `GET /api/notifications` and `POST /api/notifications/read` list and mark the caller's own rows.
//! - `/ws/social` sends each new row to its recipient's tabs as a `notification` frame
//!   (`social::live::send_notification`); the social read counts them as `notificationsUnread`.

pub mod store;

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiResult, Req, bad_request, now_ms, ok, query_number};
use crate::app::App;
use crate::config::{NOTIFICATIONS_KEEP, NOTIFICATIONS_PAGE, NOTIFICATIONS_PAGE_MAX};
use crate::db::store::{StoreError, Tx};
use crate::social::live::{push_social, send_notification};
use crate::social::{PlayerRef, profiles_by_id};
use store::{NewNotification, NotificationKind, NotificationRow};

pub struct Notice {
    pub to: String,
    pub kind: NotificationKind,
    pub actor: Option<String>,
    pub subject: Option<String>,
    pub payload: Value,
    pub read: bool,
}

impl Notice {
    pub fn new(kind: NotificationKind, to: &str, actor: &str, subject: &str) -> Notice {
        Notice {
            to: to.to_string(),
            kind,
            actor: Some(actor.to_string()),
            subject: Some(subject.to_string()),
            payload: json!({}),
            read: false,
        }
    }

    /// A notice no account caused (R7860019: the server changed a bot token's standing).
    pub fn from_server(kind: NotificationKind, to: &str, subject: &str) -> Notice {
        Notice {
            actor: None,
            ..Notice::new(kind, to, to, subject)
        }
    }

    pub fn with(self, payload: Value) -> Notice {
        Notice { payload, ..self }
    }

    pub fn read(self) -> Notice {
        Notice { read: true, ..self }
    }
}

/// R4039000: writes `notices` in one transaction of their own, then sends each row to its recipient's
/// social sockets and pushes their social read. A notice to its own actor, or between two accounts with
/// a block between them, writes nothing. Called after the event's own commit, on its success path only;
/// a failure is logged and never the event's failure.
pub async fn notify(app: &App, notices: Vec<Notice>) {
    let told = deliver(app, notices).await;
    push_social(app, &told.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// [`notify`] but for the social read: the accounts it wrote to, whose counts the caller pushes with its own.
pub(crate) async fn deliver(app: &App, notices: Vec<Notice>) -> Vec<String> {
    if notices.is_empty() {
        return Vec::new();
    }
    match write(app, notices).await {
        Ok(written) => {
            for (row, frame) in &written {
                if row.read_at.is_none() {
                    send_notification(app, &row.profile_id, frame);
                }
            }
            let mut told: Vec<String> = written.into_iter().map(|(row, _)| row.profile_id).collect();
            told.sort_unstable();
            told.dedup();
            told
        }
        Err(error) => {
            tracing::warn!(event = "notifications.write_failed", message = %error.message);
            Vec::new()
        }
    }
}

/// R4233000: marks the caller's unread rows of `kinds` about `subject` (by `actor` when `Some`) read,
/// after the act that dealt with them committed, in a transaction of its own. A mark that changed any
/// row pushes the caller's social frame. A failure is logged and never fails the caller.
pub async fn mark_subject(
    app: &App,
    profile_id: &str,
    kinds: &[NotificationKind],
    subject: &str,
    actor: Option<&str>,
) {
    let changed = async {
        let mut tx = app.db.begin(Some(profile_id)).await?;
        let changed = tx
            .notifications_mark_subject(profile_id, kinds, subject, actor, now_ms())
            .await?;
        tx.commit().await?;
        Ok::<u64, ApiError>(changed)
    }
    .await;
    match changed {
        Ok(0) => {}
        Ok(_) => push_social(app, &[profile_id]).await,
        Err(error) => {
            tracing::warn!(event = "notifications.mark_failed", message = %error.message);
        }
    }
}

async fn write(app: &App, notices: Vec<Notice>) -> Result<Vec<(NotificationRow, Value)>, ApiError> {
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let mut rows = Vec::new();
    for notice in notices {
        if let Some(actor) = notice.actor.as_deref()
            && (actor == notice.to || tx.blocks_between(actor, &notice.to).await?)
        {
            continue;
        }
        let new = NewNotification {
            profile_id: notice.to,
            kind: notice.kind,
            actor_id: notice.actor,
            subject: notice.subject,
            payload: notice.payload,
            created_at: now,
            read: notice.read,
        };
        rows.push(tx.notifications_add(&new, NOTIFICATIONS_KEEP).await?);
    }
    let frames = frames(&mut tx, &rows).await?;
    tx.commit().await?;
    Ok(rows.into_iter().zip(frames).collect())
}

/// One frame per row, in row order: the actors' profiles read with one `profiles_by_id`, each row through
/// `notification_json`. The push in `notify` and the list in `list` both build their rows this way.
async fn frames(tx: &mut Tx<'_>, rows: &[NotificationRow]) -> Result<Vec<Value>, StoreError> {
    let actors: Vec<String> = rows.iter().filter_map(|row| row.actor_id.clone()).collect();
    let people = profiles_by_id(tx, &actors).await?;
    Ok(rows
        .iter()
        .map(|row| {
            let actor = row
                .actor_id
                .as_deref()
                .and_then(|id| people.get(id))
                .map(PlayerRef::of);
            notification_json(row, actor.as_ref())
        })
        .collect())
}

/// One row as its recipient reads it. Nothing in it is hidden information: the actor is a `PlayerRef`
/// and the payload holds only what its recipient may already read.
pub fn notification_json(row: &NotificationRow, actor: Option<&PlayerRef>) -> Value {
    json!({
        "id": row.id,
        "kind": row.kind,
        "actor": actor,
        "subject": row.subject,
        "payload": row.payload,
        "createdAt": row.created_at,
        "read": row.read_at.is_some(),
    })
}

fn notification_page_bound(req: &Req, name: &str, max: i64) -> Result<Option<i64>, ApiError> {
    let message = format!("\"{name}\" must be a whole number from 1 to {max}");
    query_number(req, name, 1, max, &message, &message)
}

/// R4039000: `before` names a notification's row id, so its refusal says so instead of printing the
/// `i64` bound it is checked against.
fn notification_before(req: &Req) -> Result<Option<i64>, ApiError> {
    let message = "\"before\" must be a notification's id";
    query_number(req, "before", 1, i64::MAX, message, message)
}

/// `GET /api/notifications?before=<id>&limit=<n>`: `200 {notifications, nextBefore, unread}`, newest
/// first, `limit` of them (`NOTIFICATIONS_PAGE` by default, at most `NOTIFICATIONS_PAGE_MAX`).
/// R4039000: a `lobbyInvite` whose lobby is gone, started or expired is deleted as it is read.
pub async fn list(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let before = notification_before(&req)?;
    let limit = notification_page_bound(&req, "limit", NOTIFICATIONS_PAGE_MAX)?.unwrap_or(NOTIFICATIONS_PAGE);
    let now = now_ms();
    let mut tx = app.db.begin(Some(&me)).await?;
    let mut rows = tx.notifications_page(&me, before, limit + 1).await?;
    let next_before = if rows.len() > usize::try_from(limit).unwrap_or(0) {
        rows.truncate(usize::try_from(limit).unwrap_or(0));
        rows.last().map(|row| row.id)
    } else {
        None
    };
    // #7281: one read for every invite's lobby on the page, not one per invite.
    let mut codes: Vec<String> = rows
        .iter()
        .filter(|row| row.kind == NotificationKind::LobbyInvite)
        .filter_map(|row| row.subject.clone())
        .collect();
    codes.sort_unstable();
    codes.dedup();
    let open: HashSet<String> = if codes.is_empty() {
        HashSet::new()
    } else {
        tx.lobbies_get_many(&codes)
            .await?
            .into_iter()
            .filter(|lobby| lobby.open_at(now))
            .map(|lobby| lobby.code)
            .collect()
    };
    let closed: Vec<_> = rows
        .iter()
        .filter(|row| row.kind == NotificationKind::LobbyInvite)
        .filter(|row| !row.subject.as_ref().is_some_and(|code| open.contains(code)))
        .map(|row| row.id)
        .collect();
    if !closed.is_empty() {
        tx.notifications_delete(&me, &closed).await?;
        rows.retain(|row| !closed.contains(&row.id));
    }
    let unread = tx.notifications_unread(&me, now).await?;
    let notifications = frames(&mut tx, &rows).await?;
    tx.commit().await?;
    if !closed.is_empty() {
        push_social(app, &[&me]).await;
    }
    Ok(ok(json!({
        "notifications": notifications,
        "nextBefore": next_before,
        "unread": unread,
    })))
}

/// `POST /api/notifications/read` `{upTo?}`: `200 {unread}`. Marks the caller's unread rows up to `upTo`
/// inclusive (all when absent), read; nobody else's.
pub async fn mark_read(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let up_to = match req.body.get("upTo") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_i64()
                .filter(|id| *id > 0)
                .ok_or_else(|| bad_request("\"upTo\" must be a notification's id"))?,
        ),
    };
    let now = now_ms();
    let mut tx = app.db.begin(Some(&me)).await?;
    tx.notifications_mark_read(&me, up_to, now).await?;
    let unread = tx.notifications_unread(&me, now).await?;
    tx.commit().await?;
    push_social(app, &[&me]).await;
    Ok(ok(json!({ "unread": unread })))
}
