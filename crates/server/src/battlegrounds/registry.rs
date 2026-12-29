//! The live lobbies' actors, and how one comes back from its row (R9256002, R9256003).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Weak};

use indexmap::IndexMap;
use tokio::sync::OnceCell;

use jackioh_run::battlegrounds::{BgState, bg_resumes};
use jackioh_shared::host::again::again_window_lapsed;

use crate::actor::contracts::one_tx;
use crate::actor::match_actor::MATCH_OVER_CLOSE_REASON;
use crate::actor::registry::{AttachError, rebuild_once};
use crate::actor::ws_server::{CLOSE_GOING_AWAY, Socket};
use crate::api::http::{ApiError, ApiErrorCode, lock};
use crate::app::{App, now_ms};
use crate::battlegrounds::actor::{BgActor, BgActorInput, create_actor, voided};
use crate::battlegrounds::careers::Careers;
use crate::battlegrounds::e2e::E2eClocks;
use crate::battlegrounds::stats::KeptStats;
use crate::battlegrounds::store::BgGameRow;
use crate::battlegrounds::{content, is_open, lobby, release};
use crate::config::MATCH_OVER_CLOSE_CODE;
use crate::db::store::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BgAttachError {
    /// No such game, or no seat in it: one answer (§9.1).
    NotFound,
    Internal(String),
}

impl From<StoreError> for BgAttachError {
    fn from(error: StoreError) -> BgAttachError {
        BgAttachError::Internal(error.to_string())
    }
}

type Resumed = Result<BgActor, BgAttachError>;

#[derive(Default)]
pub struct BgRegistry {
    actors: Mutex<IndexMap<String, BgActor>>,
    resuming: Mutex<IndexMap<String, Arc<OnceCell<Resumed>>>>,
    /// Set once: an actor made after the drain began is drained, not kept.
    draining: AtomicBool,
    /// R9257002: when the ladder bots last played each other.
    pub(super) careers: Careers,
    /// R9259003.
    pub stats: KeptStats,
    /// R9265000: the lobby's own clocks, unless an end-to-end server was told others.
    pub(super) e2e: E2eClocks,
}

type Held = (Weak<App>, Arc<BgRegistry>);

static REGISTRIES: LazyLock<Mutex<Vec<Held>>> = LazyLock::new(|| Mutex::new(Vec::new()));

pub fn registry(app: &Arc<App>) -> Arc<BgRegistry> {
    let mut held = lock(&REGISTRIES);
    held.retain(|(owner, _)| owner.strong_count() > 0);
    if let Some((_, found)) = held
        .iter()
        .find(|(owner, _)| std::ptr::eq(owner.as_ptr(), Arc::as_ptr(app)))
    {
        return Arc::clone(found);
    }
    let made = Arc::new(BgRegistry::default());
    held.push((Arc::downgrade(app), Arc::clone(&made)));
    made
}

/// The registry of `app` if one was made, never making one.
pub fn registry_if_made(app: &App) -> Option<Arc<BgRegistry>> {
    lock(&REGISTRIES)
        .iter()
        .find(|(owner, _)| owner.strong_count() > 0 && std::ptr::eq(owner.as_ptr(), app))
        .map(|(_, found)| Arc::clone(found))
}

impl BgRegistry {
    /// The actor of the game `row` just wrote, or claimed.
    pub(crate) async fn start(&self, app: &Arc<App>, row: &BgGameRow, state: BgState) -> BgActor {
        let actor = create_actor(
            Arc::clone(app),
            BgActorInput {
                id: row.id.clone(),
                version: row.version,
                ranked: row.ranked,
                seats: row.seats.clone(),
                state,
            },
        );
        let kept = {
            let mut actors = lock(&self.actors);
            let kept = !self.draining.load(Ordering::SeqCst);
            if kept {
                actors.insert(row.id.clone(), actor.clone());
            }
            kept
        };
        if !kept {
            actor.save_and_stop().await;
        }
        actor
    }

    async fn resume(&self, app: &Arc<App>, id: &str) -> Resumed {
        let row = one_tx!(app.db, |t| t.battlegrounds_get(id).await?)?;
        let Some(mut row) = row.filter(|row| row.ended_at.is_none()) else {
            return Err(BgAttachError::NotFound);
        };
        let saved = row
            .state
            .as_deref()
            .and_then(|state| serde_json::from_str::<BgState>(state).ok())
            .filter(|state| is_open(app) && bg_resumes(state, &row.content_version, content()));
        let Some(state) = saved else {
            let save = voided(id, row.version, row.seats.len(), now_ms());
            if one_tx!(app.db, |t| t.battlegrounds_save(&save).await?)? {
                release(app, id, &row.seats, |_| true);
                lobby::tell_reopened(app, &row.seats).await;
                tracing::warn!(event = "battlegrounds.voided", gameId = %id, contentVersion = %row.content_version);
            }
            return Err(BgAttachError::NotFound);
        };
        if !one_tx!(app.db, |t| t
            .battlegrounds_claim(id, row.version, now_ms())
            .await?)?
        {
            return Err(BgAttachError::Internal(
                "another server took the game".to_string(),
            ));
        }
        row.version += 1;
        tracing::info!(event = "battlegrounds.resumed", gameId = %id, round = state.round);
        Ok(self.start(app, &row, state).await)
    }

    pub async fn actor_for(&self, app: &Arc<App>, id: &str) -> Result<BgActor, BgAttachError> {
        if let Some(existing) = self.get(id) {
            return Ok(existing);
        }
        rebuild_once(&self.resuming, id, || self.resume(app, id)).await
    }

    /// Asks for the seat before it resumes anything.
    pub async fn attach(
        &self,
        app: &Arc<App>,
        id: &str,
        profile_id: &str,
        socket: Socket,
    ) -> Result<(), BgAttachError> {
        let actor = match self.get(id) {
            Some(actor) => actor,
            None => {
                let row = one_tx!(app.db, |t| t.battlegrounds_get(id).await?)?;
                if row.is_none_or(|row| row.ended_at.is_some() || row.seat_of(profile_id).is_none()) {
                    return Err(BgAttachError::NotFound);
                }
                self.actor_for(app, id).await?
            }
        };
        let seat = actor.seat_of(profile_id).ok_or(BgAttachError::NotFound)?;
        actor.attach(seat, socket);
        Ok(())
    }

    /// R9939001: a friend's watch, once `social::watch` has judged it may, answered as a co-op game's is.
    pub async fn attach_watcher(
        &self,
        app: &Arc<App>,
        id: &str,
        friend_id: &str,
        watcher_id: &str,
        socket: Socket,
    ) -> Result<(), AttachError> {
        let not_found = || AttachError::Api(ApiError::new(ApiErrorCode::NotFound, "no such game"));
        let actor = self.actor_for(app, id).await.map_err(|error| match error {
            BgAttachError::NotFound => not_found(),
            BgAttachError::Internal(message) => AttachError::Internal(message),
        })?;
        let friend = actor.seat_owned_by(friend_id).ok_or_else(not_found)?;
        actor
            .attach_watcher(friend, watcher_id, socket)
            .map_err(|refused| AttachError::Api(ApiError::new(ApiErrorCode::Conflict, refused.message())))
    }

    /// None for a game not in memory.
    pub fn watcher_count(&self, id: &str) -> usize {
        self.get(id).map_or(0, |actor| actor.watcher_count())
    }

    /// How many watchers `BgActor::revoke_watchers` let go, over every game in memory.
    pub fn revoke_watchers(&self, revoked: impl Fn(&str, &str, &[&str]) -> bool) -> usize {
        let actors: Vec<BgActor> = lock(&self.actors).values().cloned().collect();
        actors.iter().map(|actor| actor.revoke_watchers(&revoked)).sum()
    }

    pub fn get(&self, id: &str) -> Option<BgActor> {
        lock(&self.actors).get(id).cloned()
    }

    /// R9576000: whether a game in memory is still being played, a finished one waiting to be reaped aside.
    pub fn any_live(&self) -> bool {
        let actors: Vec<BgActor> = lock(&self.actors).values().cloned().collect();
        actors.iter().any(|actor| actor.finished_at().is_none())
    }

    pub(crate) fn forget(&self, id: &str) {
        lock(&self.actors).shift_remove(id);
    }

    /// Saves and stops every actor; the next process, or the next socket, resumes them.
    pub async fn stop_all(&self) -> usize {
        let actors: Vec<BgActor> = lock(&self.actors).drain(..).map(|(_, actor)| actor).collect();
        let count = actors.len();
        let mut stopping = tokio::task::JoinSet::new();
        for actor in actors {
            stopping.spawn(async move { actor.save_and_stop().await });
        }
        while stopping.join_next().await.is_some() {}
        count
    }

    /// The restart drain (`app::serve_until`).
    pub async fn drain(&self) -> usize {
        self.draining.store(true, Ordering::SeqCst);
        self.stop_all().await
    }

    /// Drops each finished actor nobody watches, or whose end is `REMATCH_OFFER_TTL_MS` old.
    pub async fn reap_finished(&self, now: i64) {
        let due: Vec<(BgActor, bool)> = {
            let mut actors = lock(&self.actors);
            let due: Vec<(String, bool)> = actors
                .iter()
                .filter_map(|(id, actor)| {
                    let old = again_window_lapsed(actor.finished_at()?, now);
                    (old || !actor.has_open_socket()).then(|| (id.clone(), old))
                })
                .collect();
            due.into_iter()
                .filter_map(|(id, old)| actors.shift_remove(&id).map(|actor| (actor, old)))
                .collect()
        };
        for (actor, old) in due {
            if old {
                actor.stop(MATCH_OVER_CLOSE_CODE, MATCH_OVER_CLOSE_REASON).await;
            } else {
                actor.stop(CLOSE_GOING_AWAY, "the game is over").await;
            }
        }
    }
}
