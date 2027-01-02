//! One live lobby (SPEC §18): it alone steps its `BgState`, each step with a fresh secret salt (R9249010), and
//! carries out what `jackioh_shared::host::battlegrounds` decides of clocks, bots and seats. One queue runs
//! everything, a phase's end included, whose fights are played on the blocking pool while the queue waits, so
//! no action lands in between. The lock is never held across an await or while a socket is closed.

use std::collections::{BTreeSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use indexmap::IndexMap;
use tokio::sync::{mpsc, oneshot};

use jackioh_run::battlegrounds::{
    BgAction, BgEntry, BgFightView, BgPhase, BgSeatRecord, BgState, BgStep, BgView, BgWatchTurn,
    bg_bot_action, bg_bot_step, bg_content_version, bg_record, bg_step, bg_view, bg_watched,
};
use jackioh_shared::battlegrounds_loadout::{SeatCard, picks_due, shown_in_fight, shown_in_view};
use jackioh_shared::host::battlegrounds::{
    BgClientMessage, BgErrorCode, BgFacts, BgHost, BgHostEvent, BgHostOutput, BgServerMessage,
};
use jackioh_shared::host::timer::{TimerCommand, TimerKey};
use jackioh_shared::loadout::Loadout;
use jackioh_shared::ranked::battlegrounds_stats::stats_patch;

use crate::actor::clock::{Timer, after};
use crate::actor::contracts::{SocketHandlers, one_tx};
use crate::actor::engine::off_runtime;
use crate::actor::guard::{CLOSE_POLICY_VIOLATED, SeatGuard, alert_unusual_rejections};
use crate::actor::match_actor::{MATCH_OVER_CLOSE_REASON, WatchRefused, refuse_watchers};
use crate::actor::registry::panic_text;
use crate::actor::ws_server::{CLOSE_GOING_AWAY, CLOSE_NORMAL, Socket};
use crate::api::crypto::system_ids;
use crate::app::{App, now_ms};
use crate::battlegrounds::protocol::{encode, error_message, parse_message};
use crate::battlegrounds::records::{RankedEnd, end_ranked};
use crate::battlegrounds::registry::registry;
use crate::battlegrounds::spectate::{Spectate, seats_worn};
use crate::battlegrounds::store::{BgSave, BgSeatRow};
use crate::battlegrounds::{content, lobby, release};
use crate::config::{
    BG_ACTIONS_PER_SECOND, BG_NONCES_KEPT, MATCH_OVER_CLOSE_CODE, MATCH_RECORD_RESULT_ATTEMPTS,
    MATCH_RECORD_RESULT_BACKOFF_MS, SEAT_TAKEN_CLOSE_CODE, SEAT_TAKEN_CLOSE_REASON,
};

const TOO_FAST: &str = "too many actions; slow down";

pub(crate) struct BgActorInput {
    pub id: String,
    pub version: i64,
    pub ranked: bool,
    pub seats: Vec<BgSeatRow>,
    pub state: BgState,
}

enum Task {
    Arm,
    /// The seat's socket came or went; the task reads which.
    Presence {
        seat: usize,
    },
    /// Everything the seat may see, again; the hello's own socket generation.
    Greet {
        seat: usize,
        generation: u64,
    },
    Action {
        seat: usize,
        nonce: String,
        action: BgAction,
    },
    Watch {
        seat: usize,
        turn: BgWatchTurn,
    },
    Timer {
        key: TimerKey,
        id: u32,
    },
    /// A friend's watch is owed something (R9939001).
    Spectate,
    Save(oneshot::Sender<()>),
    Idle(oneshot::Sender<()>),
}

#[derive(Default)]
struct SeatIo {
    socket: Option<Socket>,
    guard: SeatGuard,
    generation: u64,
    greeting: Option<u64>,
    /// The nonces of its latest accepted actions, so one sent twice is done once.
    nonces: VecDeque<String>,
    /// What its socket was last sent: the view, and the round of the fight.
    seen: Option<BgView>,
    fought: Option<i32>,
    /// R9962001: the cards whose picks it was told.
    dressed: BTreeSet<SeatCard>,
    /// R9939000: once it is out, the living seat it watches, and what it was last sent of that one.
    watching: Option<usize>,
    watch_seen: Option<BgView>,
    watch_fought: Option<(usize, i32)>,
}

impl SeatIo {
    fn new() -> Self {
        Self {
            guard: SeatGuard::of(BG_ACTIONS_PER_SECOND),
            ..Self::default()
        }
    }

    fn open(&self) -> Option<&Socket> {
        self.socket.as_ref().filter(|socket| socket.is_open())
    }

    fn send(&self, message: &BgServerMessage) {
        if let Some(socket) = self.open() {
            socket.send(encode(message));
        }
    }
}

struct Core {
    host: BgHost,
    state: Arc<BgState>,
    seats: Vec<SeatIo>,
    timers: IndexMap<TimerKey, (u32, Timer)>,
    /// The row's, as this actor last wrote it.
    version: i64,
    /// The seats placed in the row.
    placed: usize,
    finished_at: Option<i64>,
    /// How it closed its sockets as it stopped, for one handed to it later.
    halted: Option<(u16, &'static str)>,
    /// The friends who watch, and the wait for what they are next owed.
    spectate: Spectate,
    spectate_timer: Option<(Timer, i64)>,
}

struct Shared {
    app: Arc<App>,
    id: String,
    /// R9257001
    ranked: bool,
    seats: Vec<BgSeatRow>,
    /// R9962000: what each seat wears, the whole game.
    loadouts: Arc<[Loadout]>,
    inbox: mpsc::UnboundedSender<Task>,
    core: Mutex<Core>,
}

#[derive(Clone)]
pub struct BgActor {
    shared: Arc<Shared>,
}

enum Refused {
    /// A sentence for the player.
    Rule(String),
    /// A fault of ours, logged.
    Fault,
}

/// One step, or why not. A panic in the rules leaves the lobby as it was.
fn stepped(state: &BgState, step: BgStep) -> Result<BgState, Refused> {
    let entry = BgEntry {
        salt: system_ids.seed(),
        step,
    };
    catch_unwind(AssertUnwindSafe(|| bg_step(state, content(), &entry)))
        .map_err(|payload| {
            tracing::error!(event = "battlegrounds.step.panicked", step = ?entry.step, message = %panic_text(payload));
            Refused::Fault
        })?
        .map_err(Refused::Rule)
}

/// The phase's end, after what its bots had left to do, or every phase's to the end of the game.
pub(super) fn advanced(state: &BgState, to_the_end: bool) -> Result<BgState, String> {
    let step = |state: &BgState, step: BgStep| {
        let entry = BgEntry {
            salt: system_ids.seed(),
            step,
        };
        bg_step(state, content(), &entry)
    };
    let mut state = state.clone();
    loop {
        while let Some(act @ BgStep::Act { .. }) = bg_bot_step(&state, content()) {
            state = step(&state, act)?;
        }
        state = step(&state, BgStep::EndPhase)?;
        for refused in state.fights.iter().filter_map(|fight| fight.refused.as_ref()) {
            tracing::error!(event = "battlegrounds.fight.refused", round = state.round, message = %refused);
        }
        if !to_the_end || state.phase == BgPhase::Over {
            return Ok(state);
        }
    }
}

/// R9256003: the write that calls a game off.
pub(crate) fn voided(id: &str, held: i64, seats: usize, at: i64) -> BgSave {
    let over = BgSeatRow {
        over: true,
        ..BgSeatRow::default()
    };
    BgSave {
        id: id.to_string(),
        held,
        content_version: bg_content_version(content()),
        state: None,
        at,
        voided: true,
        seats: vec![over; seats],
    }
}

fn facts_of(app: &Arc<App>, state: &BgState) -> BgFacts {
    BgFacts {
        clock_ms: registry(app).e2e.get().phase_ms,
        ..BgFacts::of(state)
    }
}

pub(crate) fn create_actor(app: Arc<App>, input: BgActorInput) -> BgActor {
    let BgActorInput {
        id,
        version,
        ranked,
        seats,
        state,
    } = input;
    let people: Vec<bool> = seats.iter().map(|seat| !seat.bot).collect();
    let state = Arc::new(state);
    let loadouts: Arc<[Loadout]> = seats
        .iter()
        .map(|seat| seat.loadout.clone().unwrap_or_else(Loadout::defaults))
        .collect();
    let mut spectate = Spectate::new(Arc::clone(&loadouts));
    spectate.record(&state, None, now_ms());
    let core = Core {
        host: BgHost::new(&people, facts_of(&app, &state)),
        placed: state.seats.iter().filter(|seat| !seat.alive()).count(),
        state,
        seats: seats.iter().map(|_| SeatIo::new()).collect(),
        timers: IndexMap::new(),
        version,
        finished_at: None,
        halted: None,
        spectate,
        spectate_timer: None,
    };
    let (inbox, tasks) = mpsc::unbounded_channel();
    let actor = BgActor {
        shared: Arc::new(Shared {
            app,
            id,
            ranked,
            loadouts,
            seats,
            inbox,
            core: Mutex::new(core),
        }),
    };
    actor.enqueue(Task::Arm);
    tokio::spawn(run_queue(Arc::downgrade(&actor.shared), tasks));
    actor
}

async fn run_queue(shared: Weak<Shared>, mut tasks: mpsc::UnboundedReceiver<Task>) {
    while let Some(task) = tasks.recv().await {
        let Some(shared) = shared.upgrade() else { break };
        let id = shared.id.clone();
        if let Err(error) = tokio::spawn(async move { BgActor { shared }.run(task).await }).await {
            tracing::error!(event = "battlegrounds.task.threw", gameId = %id, message = %error);
        }
    }
}

impl BgActor {
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.shared.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn enqueue(&self, task: Task) {
        // Closed only once the actor is gone.
        let _ = self.shared.inbox.send(task);
    }

    async fn run(&self, task: Task) {
        let stopped = self.lock().host.is_stopped();
        match task {
            Task::Idle(done) => {
                let _ = done.send(());
            }
            Task::Save(done) => {
                if !stopped && self.lock().finished_at.is_none() {
                    self.save().await;
                }
                let _ = done.send(());
            }
            _ if stopped => {}
            Task::Arm => self.drive(BgHostEvent::Arm).await,
            Task::Presence { seat } => {
                let here = self.lock().seats[seat].open().is_some();
                self.drive(if here {
                    BgHostEvent::Attached { seat }
                } else {
                    BgHostEvent::Left { seat }
                })
                .await;
            }
            Task::Greet { seat, generation } => {
                let mut core = self.lock();
                if core.seats[seat].greeting == Some(generation) {
                    core.seats[seat].greeting = None;
                }
                self.greet(&mut core, seat);
            }
            Task::Action { seat, nonce, action } => self.on_action(seat, nonce, action).await,
            Task::Watch { seat, turn } => self.on_watch(seat, turn),
            Task::Timer { key, id } => {
                {
                    let mut core = self.lock();
                    if core.timers.get(&key).is_some_and(|(held, _)| *held == id) {
                        core.timers.shift_remove(&key);
                    }
                }
                self.drive(BgHostEvent::TimerFired { key, id }).await;
            }
            Task::Spectate => self.spectate(),
        }
    }

    // The machine: events in, outputs carried out

    fn tell(&self, event: BgHostEvent) -> Vec<BgHostOutput> {
        self.lock().host.step(event, now_ms())
    }

    fn facts(&self) -> BgHostEvent {
        BgHostEvent::Stepped {
            facts: facts_of(&self.shared.app, &self.lock().state),
        }
    }

    async fn drive(&self, event: BgHostEvent) {
        let mut todo: VecDeque<BgHostOutput> = self.tell(event).into();
        while let Some(output) = todo.pop_front() {
            match output {
                BgHostOutput::Timer { command } => {
                    self.set_timer(command);
                    continue;
                }
                BgHostOutput::Clock => {
                    let mut core = self.lock();
                    for seat in &core.seats {
                        seat.send(&clock(&core));
                    }
                    let deadline = core.host.deadline();
                    core.spectate.clock(deadline);
                    continue;
                }
                BgHostOutput::EndPhase | BgHostOutput::PlayOut => {
                    if !self.advance(output == BgHostOutput::PlayOut).await {
                        return;
                    }
                }
                BgHostOutput::Seat { seat, bot } => {
                    tracing::info!(event = "battlegrounds.seat", gameId = %self.shared.id, seat = seat, bot = bot.is_some());
                    self.act(BgStep::Seat { seat, bot });
                }
                BgHostOutput::Bots => self.bots_act(),
            }
            todo.extend(self.tell(self.facts()));
        }
    }

    /// A step of the host's own.
    fn act(&self, step: BgStep) {
        let mut core = self.lock();
        match stepped(&core.state, step) {
            Ok(next) => core.state = Arc::new(next),
            Err(Refused::Rule(why)) => {
                tracing::error!(event = "battlegrounds.step.refused", gameId = %self.shared.id, message = %why);
            }
            Err(Refused::Fault) => {}
        }
        self.publish(&mut core);
    }

    fn bots_act(&self) {
        let mut core = self.lock();
        for seat in 0..core.seats.len() {
            let Some(strength) = core.state.seats[seat].bot else {
                continue;
            };
            let chosen = catch_unwind(AssertUnwindSafe(|| {
                bg_bot_action(&core.state, content(), seat, strength)
            }));
            // One that faults here faults again as the phase ends, which calls the game off.
            if let Ok(Some(action)) = chosen
                && let Ok(next) = stepped(&core.state, BgStep::Act { seat, action })
            {
                core.state = Arc::new(next);
            }
        }
        self.publish(&mut core);
    }

    /// False when the actor is done for.
    async fn advance(&self, to_the_end: bool) -> bool {
        let state = Arc::clone(&self.lock().state);
        let ran = off_runtime(self.shared.app.engine_thread, move || {
            advanced(&state, to_the_end)
        })
        .await;
        match ran.and_then(|next| next) {
            Ok(next) => {
                let mut core = self.lock();
                if core.host.is_stopped() {
                    return false;
                }
                core.state = Arc::new(next);
            }
            Err(message) => {
                // It would fail again wherever it was resumed.
                tracing::error!(event = "battlegrounds.phase.failed", gameId = %self.shared.id, message = %message);
                self.call_off().await;
                return false;
            }
        }
        if !self.save().await {
            return false;
        }
        self.publish(&mut self.lock());
        true
    }

    async fn on_action(&self, seat: usize, nonce: String, action: BgAction) {
        let left = {
            let mut core = self.lock();
            if !core.seats[seat].nonces.contains(&nonce) {
                match stepped(&core.state, BgStep::Act { seat, action }) {
                    Ok(next) => core.state = Arc::new(next),
                    Err(refused) => {
                        let (code, why) = match &refused {
                            Refused::Rule(why) => (BgErrorCode::IllegalAction, why.as_str()),
                            Refused::Fault => (BgErrorCode::Internal, "something went wrong"),
                        };
                        self.note_rejection(&mut core, seat);
                        core.seats[seat].send(&error_message(code, why, Some(&nonce)));
                        return;
                    }
                }
                let kept = &mut core.seats[seat].nonces;
                if kept.len() >= BG_NONCES_KEPT {
                    kept.pop_front();
                }
                kept.push_back(nonce.clone());
            }
            core.seats[seat].send(&BgServerMessage::Ack { nonce });
            core.state.seats.iter().filter(|own| !own.alive()).count() > core.placed
        };
        // R9256005: a conceded seat frees its person now.
        if left && !self.save().await {
            return;
        }
        self.publish(&mut self.lock());
        self.drive(self.facts()).await;
    }

    /// R9939000: no step of the lobby, whose state it only reads.
    fn on_watch(&self, seat: usize, turn: BgWatchTurn) {
        let mut core = self.lock();
        match bg_watched(&core.state, seat, core.seats[seat].watching, Some(turn)) {
            Some(watched) => {
                core.seats[seat].watching = Some(watched);
                self.show(&mut core, seat);
            }
            None => {
                self.note_rejection(&mut core, seat);
                let why = "Only a player who is out of a game that is still on can watch the others.";
                core.seats[seat].send(&error_message(BgErrorCode::IllegalAction, why, None));
            }
        }
    }

    fn set_timer(&self, command: TimerCommand) {
        let mut core = self.lock();
        match command {
            TimerCommand::Set { key, id, at } => {
                let actor = Arc::downgrade(&self.shared);
                let timer = after(at - now_ms(), move |_| {
                    if let Some(shared) = actor.upgrade() {
                        BgActor { shared }.enqueue(Task::Timer { key, id });
                    }
                });
                core.timers.insert(key, (id, timer));
            }
            TimerCommand::Cancel { key, id } => {
                if core.timers.get(&key).is_some_and(|(held, _)| *held == id) {
                    core.timers.shift_remove(&key);
                }
            }
        }
    }

    // What the sockets are sent (R9256004)

    /// To each seat what of the lobby changed for it.
    fn publish(&self, core: &mut Core) {
        for seat in 0..core.seats.len() {
            self.show(core, seat);
        }
        let (state, deadline, now) = (Arc::clone(&core.state), core.host.deadline(), now_ms());
        core.spectate.record(&state, deadline, now);
        self.arm_spectate(core, now);
    }

    fn show(&self, core: &mut Core, seat: usize) {
        if core.seats[seat].open().is_none() {
            return;
        }
        let view = bg_view(&core.state, content(), seat);
        let own = &mut core.seats[seat];
        if own.seen.as_ref() != Some(&view) {
            own.send(&BgServerMessage::View {
                view: Box::new(view.clone()),
            });
            self.dress(own, &shown_in_view(content(), &view));
            own.seen = Some(view);
        }
        if own.fought != Some(core.state.round)
            && let Some(fight) = BgFightView::of(&core.state, seat)
        {
            let shown = shown_in_fight(content(), seat, &fight);
            own.send(&BgServerMessage::Fight {
                fight: Box::new(fight),
            });
            self.dress(own, &shown);
            own.fought = Some(core.state.round);
        }
        self.show_watched(core, seat);
    }

    /// R9962001: the picks of the cards it was just shown, each once.
    fn dress(&self, own: &mut SeatIo, shown: &BTreeSet<SeatCard>) {
        for (seat, cards) in picks_due(shown, &self.shared.loadouts, &mut own.dressed) {
            own.send(&BgServerMessage::CardLoadouts { seat, cards });
        }
    }

    /// R9939000: to a seat that is out, the seat it watches as that one's own player sees it.
    fn show_watched(&self, core: &mut Core, seat: usize) {
        let watched = bg_watched(&core.state, seat, core.seats[seat].watching, None);
        let own = &mut core.seats[seat];
        own.watching = watched;
        let Some(watched) = watched else { return };
        let view = bg_view(&core.state, content(), watched);
        if own.watch_seen.as_ref() != Some(&view) {
            own.send(&BgServerMessage::Watch {
                view: Box::new(view.clone()),
            });
            self.dress(own, &shown_in_view(content(), &view));
            own.watch_seen = Some(view);
        }
        let fight = (watched, core.state.round);
        if own.watch_fought != Some(fight)
            && let Some(view) = BgFightView::of(&core.state, watched)
        {
            let shown = shown_in_fight(content(), watched, &view);
            own.send(&BgServerMessage::WatchFight {
                fight: Box::new(view),
            });
            self.dress(own, &shown);
            own.watch_fought = Some(fight);
        }
    }

    fn greet(&self, core: &mut Core, seat: usize) {
        let own = &mut core.seats[seat];
        (own.seen, own.fought) = (None, None);
        (own.watch_seen, own.watch_fought) = (None, None);
        own.dressed.clear();
        own.send(&seats_worn(&self.shared.loadouts));
        self.show(core, seat);
        core.seats[seat].send(&clock(core));
    }

    // A friend's watch (R9939001)

    /// `profile_id`'s socket on `friend`'s seat. Everything it is sent is `SPECTATE_DELAY_MS` old, and the seats are
    /// told nothing of it.
    pub fn attach_watcher(
        &self,
        friend: usize,
        profile_id: &str,
        socket: Socket,
    ) -> Result<(), WatchRefused> {
        let (id, replaced) = {
            let mut core = self.lock();
            if core.halted.is_some() {
                return Err(WatchRefused::Closed);
            }
            core.spectate.join(profile_id, friend, socket.clone())?
        };
        let heard = Arc::downgrade(&self.shared);
        let gone = heard.clone();
        socket.attach(SocketHandlers {
            message: Box::new(move |text: String| {
                let Some(shared) = heard.upgrade() else { return };
                let flooding = BgActor { shared }.lock().spectate.heard(id, &text, now_ms());
                if let Some(socket) = flooding {
                    socket.close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
                }
            }),
            close: Box::new(move || {
                if let Some(shared) = gone.upgrade() {
                    BgActor { shared }.lock().spectate.leave(id);
                }
            }),
        });
        if let Some(replaced) = replaced {
            replaced.close(Some(SEAT_TAKEN_CLOSE_CODE), Some(SEAT_TAKEN_CLOSE_REASON));
        }
        // One that went before its handler was in has no close left to run.
        if !socket.is_open() {
            self.lock().spectate.leave(id);
            return Ok(());
        }
        self.spectate();
        Ok(())
    }

    fn spectate(&self) {
        let done = {
            let mut core = self.lock();
            let now = now_ms();
            let done = core.spectate.flush(now);
            self.arm_spectate(&mut core, now);
            done
        };
        // R1107000
        for socket in done {
            socket.close(Some(CLOSE_NORMAL), Some(MATCH_OVER_CLOSE_REASON));
        }
    }

    fn arm_spectate(&self, core: &mut Core, now: i64) {
        let due = core.spectate.next_due(now).filter(|_| core.halted.is_none());
        if core.spectate_timer.as_ref().map(|(_, at)| *at) == due {
            return;
        }
        if let Some((armed, _)) = core.spectate_timer.take() {
            armed.cancel();
        }
        let Some(due) = due else { return };
        let actor = Arc::downgrade(&self.shared);
        let timer = after(due - now, move |_| {
            if let Some(shared) = actor.upgrade() {
                BgActor { shared }.enqueue(Task::Spectate);
            }
        });
        core.spectate_timer = Some((timer, due));
    }

    pub fn watcher_count(&self) -> usize {
        self.lock().spectate.count()
    }

    /// Lets go each watcher for whom `revoked(their account, the friend's, everyone's in the lobby)` holds.
    pub fn revoke_watchers(&self, revoked: &dyn Fn(&str, &str, &[&str]) -> bool) -> usize {
        let seats = &self.shared.seats;
        let owners: Vec<&str> = seats.iter().filter_map(BgSeatRow::owner).collect();
        let gone = self
            .lock()
            .spectate
            .revoke(|watcher, friend| revoked(watcher, seats[friend].owner().unwrap_or_default(), &owners));
        refuse_watchers(&gone);
        gone.len()
    }

    // The row (R9256002)

    /// Writes the lobby as it stands, and its end once it is over. False when the actor let go: another server
    /// has the game, or its end could not be written.
    async fn save(&self) -> bool {
        let (save, placed, records) = {
            let core = self.lock();
            let over = core.state.phase == BgPhase::Over;
            let state = if over {
                None
            } else {
                match serde_json::to_string(&*core.state) {
                    Ok(state) => Some(state),
                    Err(error) => {
                        tracing::error!(event = "battlegrounds.save.failed", gameId = %self.shared.id, message = %error);
                        return true;
                    }
                }
            };
            let seats: Vec<BgSeatRow> = core
                .state
                .seats
                .iter()
                .map(|own| BgSeatRow {
                    hero: own.hero.clone(),
                    place: own.place,
                    over: over || !own.alive(),
                    ..BgSeatRow::default()
                })
                .collect();
            let placed = seats.iter().filter(|seat| seat.over).count();
            let save = BgSave {
                id: self.shared.id.clone(),
                held: core.version,
                content_version: bg_content_version(content()),
                state,
                at: now_ms(),
                voided: false,
                seats,
            };
            let records: Vec<BgSeatRecord> = (0..save.seats.len())
                .filter_map(|seat| bg_record(&core.state, content(), seat).filter(|_| over))
                .collect();
            (save, placed, records)
        };
        match self.write(&save, &records).await {
            Some(true) => {
                let mut core = self.lock();
                core.placed = placed;
                if save.state.is_none() {
                    core.finished_at = Some(save.at);
                    tracing::info!(event = "battlegrounds.over", gameId = %self.shared.id, round = core.state.round);
                }
                true
            }
            Some(false) => false,
            None if save.state.is_none() => {
                self.let_go("battlegrounds.end.unrecorded");
                false
            }
            // The lobby plays on; the next phase's save holds all of it.
            None => true,
        }
    }

    /// Whether `save` was written; none when the store failed. A game's end is tried again.
    async fn write(&self, save: &BgSave, records: &[BgSeatRecord]) -> Option<bool> {
        let attempts = if save.state.is_none() {
            MATCH_RECORD_RESULT_ATTEMPTS
        } else {
            1
        };
        let counts = self.shared.ranked && save.state.is_none() && !save.voided;
        let app = &self.shared.app;
        let end = RankedEnd {
            patch: stats_patch(&app.catalog.version),
            pays: app.economy_live,
            seats: &self.shared.seats,
            records,
        };
        let mut wait_ms = MATCH_RECORD_RESULT_BACKOFF_MS;
        for attempt in 1..=attempts {
            let written = one_tx!(app.db, |t| {
                if counts {
                    end_ranked(&mut t, save, &end).await?
                } else {
                    t.battlegrounds_save(save).await?
                }
            });
            match written {
                Ok(true) => {
                    self.lock().version = save.held + 1;
                    // R10801000: before anyone hears of the end, so the door shows its new ratings.
                    if counts {
                        app.battlegrounds_boards.forget();
                    }
                    release(&self.shared.app, &self.shared.id, &self.shared.seats, |seat| {
                        save.seats[seat].over
                    });
                    if save.state.is_none() && !self.shared.ranked {
                        lobby::tell_reopened(&self.shared.app, &self.shared.seats).await;
                    }
                    return Some(true);
                }
                Ok(false) => {
                    self.let_go("battlegrounds.row.lost");
                    return Some(false);
                }
                Err(error) => {
                    tracing::error!(event = "battlegrounds.save.failed", gameId = %self.shared.id, attempt = attempt, message = %error);
                }
            }
            if attempt < attempts {
                tokio::time::sleep(Duration::from_millis(u64::try_from(wait_ms).unwrap_or(0))).await;
                wait_ms *= 2;
            }
        }
        None
    }

    /// R9256003: a lobby this build cannot play ends with no places.
    async fn call_off(&self) {
        let held = self.lock().version;
        let save = voided(&self.shared.id, held, self.shared.seats.len(), now_ms());
        if self.write(&save, &[]).await == Some(false) {
            return;
        }
        registry(&self.shared.app).forget(&self.shared.id);
        self.halt(MATCH_OVER_CLOSE_CODE, "the game was called off");
    }

    fn let_go(&self, event: &'static str) {
        tracing::warn!(event = event, gameId = %self.shared.id);
        registry(&self.shared.app).forget(&self.shared.id);
        self.halt(CLOSE_GOING_AWAY, "the actor is going away");
    }

    // Sockets

    pub fn seat_of(&self, profile_id: &str) -> Option<usize> {
        self.shared
            .seats
            .iter()
            .position(|seat| seat.profile_id.as_deref() == Some(profile_id))
    }

    /// The seat `id`, a person or a ladder bot, was dealt (R9257000).
    pub fn seat_owned_by(&self, id: &str) -> Option<usize> {
        self.shared.seats.iter().position(|seat| seat.owner() == Some(id))
    }

    pub fn attach(&self, seat: usize, socket: Socket) {
        if !socket.is_open() {
            return;
        }
        let taken = {
            let mut core = self.lock();
            match core.halted {
                Some(halted) => Err(halted),
                None => {
                    let own = &mut core.seats[seat];
                    own.generation += 1;
                    own.greeting = Some(own.generation);
                    Ok((own.socket.replace(socket.clone()), own.generation))
                }
            }
        };
        let (previous, generation) = match taken {
            Ok(taken) => taken,
            Err((code, reason)) => {
                socket.close(Some(code), Some(reason));
                return;
            }
        };
        let on_message = Arc::downgrade(&self.shared);
        let on_close = on_message.clone();
        socket.attach(SocketHandlers {
            message: Box::new(move |text: String| {
                if let Some(shared) = on_message.upgrade() {
                    BgActor { shared }.on_frame(seat, &text);
                }
            }),
            // A socket replaced since is no absence: the task reads the seat's own.
            close: Box::new(move || {
                if let Some(shared) = on_close.upgrade() {
                    BgActor { shared }.enqueue(Task::Presence { seat });
                }
            }),
        });
        if let Some(previous) = previous.filter(|previous| *previous != socket) {
            previous.close(Some(SEAT_TAKEN_CLOSE_CODE), Some(SEAT_TAKEN_CLOSE_REASON));
        }
        self.enqueue(Task::Greet { seat, generation });
        self.enqueue(Task::Presence { seat });
    }

    fn note_rejection(&self, core: &mut Core, seat: usize) {
        if let Some(rejected) = core.seats[seat].guard.note_rejection(now_ms()) {
            let profile_id = self.shared.seats[seat].profile_id.as_deref().unwrap_or_default();
            alert_unusual_rejections(&self.shared.id, profile_id, rejected);
        }
    }

    fn on_frame(&self, seat: usize, text: &str) {
        let message = parse_message(text);
        let mut core = self.lock();
        let now = now_ms();
        match message {
            Err(malformed) => {
                let own = &mut core.seats[seat];
                let over = own.guard.note_malformed(now);
                own.send(&error_message(BgErrorCode::Malformed, &malformed.reason, None));
                let socket = own.socket.clone().filter(|_| over);
                drop(core);
                if let Some(socket) = socket {
                    socket.close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
                }
            }
            Ok(BgClientMessage::Hello { .. }) => {
                let own = &mut core.seats[seat];
                let generation = own.generation;
                if own.greeting != Some(generation) && own.guard.hello_answer_allowed(generation, now) {
                    own.greeting = Some(generation);
                    self.enqueue(Task::Greet { seat, generation });
                }
            }
            Ok(BgClientMessage::Watch { turn }) => {
                if core.seats[seat].guard.action_allowed(now) {
                    self.enqueue(Task::Watch { seat, turn });
                    return;
                }
                self.note_rejection(&mut core, seat);
                core.seats[seat].send(&error_message(BgErrorCode::RateLimited, TOO_FAST, None));
            }
            Ok(BgClientMessage::Action { nonce, action }) => {
                if core.seats[seat].guard.action_allowed(now) {
                    self.enqueue(Task::Action { seat, nonce, action });
                    return;
                }
                self.note_rejection(&mut core, seat);
                core.seats[seat].send(&error_message(BgErrorCode::RateLimited, TOO_FAST, Some(&nonce)));
            }
        }
    }

    // Reads, and the end of the actor

    /// The lobby as it stands. It holds every hand and the seed: never for a client.
    pub fn state(&self) -> Arc<BgState> {
        Arc::clone(&self.lock().state)
    }

    pub fn finished_at(&self) -> Option<i64> {
        self.lock().finished_at
    }

    /// A friend who watches is one until they have had the end.
    pub fn has_open_socket(&self) -> bool {
        let core = self.lock();
        core.spectate.count() > 0 || core.seats.iter().any(|seat| seat.open().is_some())
    }

    pub async fn idle(&self) {
        let (done, drained) = oneshot::channel();
        self.enqueue(Task::Idle(done));
        let _ = drained.await;
    }

    /// The drain's: saved before the sockets hear 1001, so one that comes back at once finds it.
    pub async fn save_and_stop(&self) {
        let (done, saved) = oneshot::channel();
        self.enqueue(Task::Save(done));
        let _ = saved.await;
        self.stop(CLOSE_GOING_AWAY, "the actor is going away").await;
    }

    pub async fn stop(&self, code: u16, reason: &'static str) {
        self.halt(code, reason);
        self.idle().await;
    }

    fn halt(&self, code: u16, reason: &'static str) {
        let sockets: Vec<Socket> = {
            let mut core = self.lock();
            core.halted.get_or_insert((code, reason));
            core.host.step(BgHostEvent::Stop, now_ms());
            core.timers.clear();
            if let Some((armed, _)) = core.spectate_timer.take() {
                armed.cancel();
            }
            let watching = core.spectate.clear();
            let seated = core.seats.iter_mut().filter_map(|seat| seat.socket.take());
            seated.chain(watching).collect()
        };
        for socket in sockets {
            if socket.is_open() {
                socket.close(Some(code), Some(reason));
            }
        }
    }
}

fn clock(core: &Core) -> BgServerMessage {
    BgServerMessage::Clock {
        now: now_ms(),
        deadline: core.host.deadline(),
    }
}
