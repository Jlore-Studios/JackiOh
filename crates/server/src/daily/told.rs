//! What a daily game's read or action tells, once it is answered (R8852000): the feed's notices
//! (R4039000), the rows its reader has now seen (R4233000, R5638000) and the social frames (R3214000).
//! One task does them in the order queued, so a game's notices are written before a later read marks
//! them. Email and Web Push wait on outside services and keep their own queue (`NotifyQueue`).

use std::sync::{Arc, OnceLock};

use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, watch};

use crate::api::http::{ApiError, now_ms};
use crate::app::App;
use crate::config::DAILY_TOLD_QUEUE;
use crate::notifications::Notice;
use crate::social::live::push_social;

#[derive(Default)]
pub(crate) struct Told {
    pub notices: Vec<Notice>,
    /// The account and the match whose board it was just shown.
    pub seen: Option<(String, String)>,
    pub social: Vec<String>,
}

pub struct ToldQueue {
    sender: OnceLock<mpsc::Sender<Told>>,
    busy: watch::Sender<usize>,
}

impl Default for ToldQueue {
    fn default() -> ToldQueue {
        ToldQueue {
            sender: OnceLock::new(),
            busy: watch::Sender::new(0),
        }
    }
}

impl ToldQueue {
    /// Resolves once nothing queued is left: the shutdown drain and tests wait on it.
    pub async fn idle(&self) {
        let mut busy = self.busy.subscribe();
        let _ = busy.wait_for(|busy| *busy == 0).await;
    }
}

/// One less left to do as it drops, a panic included.
struct Doing<'a>(&'a ToldQueue);

impl Drop for Doing<'_> {
    fn drop(&mut self) {
        self.0.busy.send_modify(|busy| *busy = busy.saturating_sub(1));
    }
}

/// Queues `told` and returns. With the queue full it is done here instead, late but never lost.
pub(crate) async fn tell(app: &Arc<App>, told: Told) {
    let queue = &app.daily.told;
    let sender = queue.sender.get_or_init(|| start(app));
    queue.busy.send_modify(|busy| *busy += 1);
    if let Err(TrySendError::Full(told) | TrySendError::Closed(told)) = sender.try_send(told) {
        let _doing = Doing(queue);
        Box::pin(deliver(app, told)).await;
    }
}

/// The task. It holds the app only for the entry in hand, so it ends when the app is dropped.
fn start(app: &Arc<App>) -> mpsc::Sender<Told> {
    let (sender, mut receiver) = mpsc::channel::<Told>(DAILY_TOLD_QUEUE);
    let app = Arc::downgrade(app);
    tokio::spawn(async move {
        while let Some(told) = receiver.recv().await {
            let Some(app) = app.upgrade() else { break };
            let _doing = Doing(&app.daily.told);
            // On a task of its own: a panic ends this entry, never the ones queued behind it.
            let telling = Arc::clone(&app);
            if let Err(error) = tokio::spawn(async move { deliver(&telling, told).await }).await {
                tracing::error!(event = "daily.told.failed", message = %error);
            }
        }
    });
    sender
}

/// Every write first, then one social frame for each account whose counts it changed.
async fn deliver(app: &App, told: Told) {
    let Told {
        notices,
        seen,
        mut social,
    } = told;
    social.extend(crate::notifications::deliver(app, notices).await);
    if let Some((me, match_id)) = seen {
        match mark(app, &me, &match_id).await {
            Ok(0) => {}
            Ok(_) => social.push(me),
            // R4233000: a failure marks nothing and fails nothing.
            Err(error) => {
                tracing::warn!(event = "notifications.mark_failed", matchId = %match_id, message = %error.message);
            }
        }
    }
    social.sort_unstable();
    social.dedup();
    let ids: Vec<&str> = social.iter().map(String::as_str).collect();
    push_social(app, &ids).await;
}

/// R4233000: the reader's unread move and ended rows of the game are read. R5638000: and the accepted
/// `dailyAnswered` row that started it, by its payload's `matchId`.
async fn mark(app: &App, me: &str, match_id: &str) -> Result<u64, ApiError> {
    let mut tx = app.db.begin(Some(me)).await?;
    let marked = tx.notifications_mark_game(me, match_id, now_ms()).await?;
    tx.commit().await?;
    Ok(marked)
}
