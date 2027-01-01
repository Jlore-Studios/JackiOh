//! One actor per Duos co-op match (fullsend SPEC S6, B35–B40): one socket per person (a1, a2, and in a 2v2
//! b1 and b2, R3731002). It carries out what the match host's machine asks and appends every action to
//! `duos_match_actions`. It decides no clock, grace or AI rule and owns no timer: those are
//! `jackioh_shared::host::duos`'s (a lapsed mulligan keeps the hand, §13.2, R268; the grace, B37; the AI's
//! pause and fallback, B36, B38). Refusals are relayed verbatim (B35); a socket gets only its seat's view
//! (B23). Every action takes `apply` (B40), under the dealt catalog (R767000). The AI plays b1, b2 and a
//! person's seat past its grace or clock, off the runtime (R1452), with R270's nonces, never conceding or
//! drawing (R188). Clocks live in the machine, so `(seed, log)` still folds. The ceiling (§9.5, R1047000)
//! is the engine's own action. Seats keep the 1v1's guards (§9.1, R835001, R137, R835000, R835002; a hello
//! under `WATCH_HELLO_INTERVAL_MS` after the last answered one is dropped, R2686000). A panicking action
//! ends in the ceiling's draw (R1253000); pings reach the teammate only, never logged (B39). A friend's
//! watcher gets its person's seat view `SPECTATE_DELAY_MS` late, no legal action (R2881000). One
//! serialized queue; the lock is never held across an `.await` or while a socket is closed (a close calls
//! back into the actor). The restart drain and every `MATCH_CHECKPOINT_MIN_ACTIONS`-th row store a
//! checkpoint a rebuild resumes from (#4169, `duos::checkpoint`).

use std::collections::VecDeque;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use indexmap::IndexMap;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use jackioh_ai::{AiOptions, duos_decide};
use jackioh_engine::Rng;
use jackioh_engine::wire::{DuosAction, DuosActionBody, DuosSeat, DuosView};
use jackioh_shared::host::duos::{
    DuosAck, DuosDecide, DuosLetGo, DuosNote, DuosSeatMessage, DuosTeamB, ai_forbidden,
};
use jackioh_shared::host::timer::{TimerCommand, TimerKey};
use jackioh_shared::host::{
    ActionAnswer, DuosHost, DuosHostEvent, DuosHostOutput, DuosSetup, GreetingPart, LogOutcome,
};

use crate::actor::clock::{Timer, after};
use crate::actor::contracts::{SocketHandlers, one_tx};
use crate::actor::guard::{CLOSE_POLICY_VIOLATED, SeatGuard, alert_unusual_rejections};
use crate::actor::match_actor::{LiveMode, LiveSeat, LiveSeatKind, LiveSummary};
use crate::actor::protocol::{SocketErrorCode, answer_frame};
use crate::actor::registry::panic_text;
use crate::actor::ws_server::{CLOSE_GOING_AWAY, CLOSE_NORMAL, Socket};
use crate::app::{App, now_ms};
use crate::bug_reports::{Finding, FoundIn, RefusedRow};
use crate::config::{
    BOT_DECISION_DEADLINE_MS, DUOS_AI_BUDGET, MATCH_CHECKPOINT_MIN_ACTIONS, MATCH_OVER_CLOSE_CODE,
    MATCH_RECORD_RESULT_ATTEMPTS, MATCH_RECORD_RESULT_BACKOFF_MS, PING_RATE_LIMIT, PING_RATE_WINDOW_MS,
    SEAT_TAKEN_CLOSE_CODE, SEAT_TAKEN_CLOSE_REASON,
};
use crate::db::store::StoreError;
use crate::duos::checkpoint::{DuosCheckpointBody, checkpoint_row};
use crate::duos::engine::Pinned;
use crate::duos::protocol::{
    DuosClientMessage, DuosServerMessage, GraceDeadlines, PingAt, PingKind, PingTarget, ack_message, encode,
    error_message, parse_duos_message,
};
use crate::duos::registry::registry;
use crate::duos::store::{DuosActionRow, DuosMatch, action_json, seat_of_logged};
use crate::duos::{ceiling_draw, finish_match};
use crate::economy::rewards::GameEconomy;
use crate::seats::Seat;

pub use jackioh_shared::host::duos::HUMAN_SEATS;

use jackioh_engine::wire::DUOS_SEATS;
use jackioh_shared::host::duos::slot;

/// One decision the AI owes a seat, run on the blocking pool.
struct AiJob {
    state: jackioh_engine::duos::DuosState,
    seat: DuosSeat,
    seed: String,
    cursor: u32,
    pinned: Pinned,
}

impl AiJob {
    /// B26–B29: `duos_decide` on `{seed}:duos-ai:{seat}` (never the match rng) within
    /// `BOT_DECISION_DEADLINE_MS`, the beam wrapped up at `wrap_up_after_ms` of it (R3498000).
    fn ask(&self) -> (Option<DuosActionBody>, u32) {
        jackioh_cards::register_all();
        let started = std::time::Instant::now();
        let wait = Duration::from_millis(u64::try_from(BOT_DECISION_DEADLINE_MS).unwrap_or(0));
        let deadline = started + wait;
        // R3498000: past the wrap-up the beam explores no further; the reply and other worlds run on.
        let wrap_up_at = started
            + Duration::from_millis(
                u64::try_from(jackioh_ai::wrap_up_after_ms(BOT_DECISION_DEADLINE_MS)).unwrap_or(0),
            );
        let should_stop = move || std::time::Instant::now() >= deadline;
        let wrap_up = move || std::time::Instant::now() >= wrap_up_at;
        // R2575000: the practice AI's budget, cut short by the deadline.
        let mut options = AiOptions {
            rng: Rng::new(&format!("{}:duos-ai:{}", self.seed, self.seat), self.cursor),
            budget: DUOS_AI_BUDGET,
            should_stop: Some(&should_stop),
            wrap_up: Some(&wrap_up),
        };
        let body = self
            .pinned
            .run(|| duos_decide(&self.state, self.seat, &mut options))
            .filter(|body| !ai_forbidden(body));
        (body, options.rng.cursor())
    }
}

pub struct DuosActorInput {
    pub row: DuosMatch,
    pub state: jackioh_engine::duos::DuosState,
    pub log: Vec<DuosActionRow>,
    /// R767000: the catalog the match was dealt from.
    pub pinned: Pinned,
}

enum Task {
    Arm,
    /// R835001: `generation` is the socket generation that sent it.
    Hello {
        seat: DuosSeat,
        generation: u64,
    },
    Attach {
        seat: DuosSeat,
    },
    Disconnect {
        seat: DuosSeat,
    },
    Action {
        seat: DuosSeat,
        nonce: String,
        body: DuosActionBody,
    },
    Submit {
        seat: DuosSeat,
        nonce: String,
        body: DuosActionBody,
        reply: oneshot::Sender<DuosServerMessage>,
    },
    /// A machine timer came due: a clock (B37, B38), the ceiling (R1047000), or an AI seat's pause (B36).
    Timer {
        key: TimerKey,
        id: u32,
    },
    Decided {
        seat: DuosSeat,
        body: Option<DuosActionBody>,
        cursor: u32,
        failed: bool,
    },
    Idle(oneshot::Sender<()>),
    /// #4169: `Some` is the restart drain's, answered once done; `None` is the periodic one.
    Checkpoint(Option<oneshot::Sender<()>>),
}

impl Task {
    fn what(&self) -> String {
        match self {
            Task::Arm => "arm".to_string(),
            Task::Hello { .. } => "hello".to_string(),
            Task::Attach { .. } => "attach".to_string(),
            Task::Disconnect { .. } => "disconnect".to_string(),
            Task::Action { .. } | Task::Submit { .. } => "action".to_string(),
            Task::Timer { key, .. } => format!("expiry:{}", timer_name(*key)),
            Task::Decided { .. } => "ai-move".to_string(),
            Task::Idle(_) => "idle".to_string(),
            Task::Checkpoint(_) => "checkpoint".to_string(),
        }
    }
}

fn timer_name(key: TimerKey) -> &'static str {
    match key {
        TimerKey::DuosMulligan => "mulligan",
        TimerKey::DuosRound => "round",
        TimerKey::DuosPrompt { .. } => "prompt",
        TimerKey::DuosGrace { .. } => "grace",
        TimerKey::DuosCeiling => "ceiling",
        TimerKey::DuosAi { .. } => "ai",
        TimerKey::DuosAiRetry => "ai-retry",
        _ => "other",
    }
}

fn answer_message(nonce: &str, answer: ActionAnswer) -> DuosServerMessage {
    answer_frame(nonce, answer, ack_message, error_message)
}

struct Core {
    host: DuosHost,
    timers: IndexMap<TimerKey, (u32, Timer)>,
    /// By `slot`, as every per-person array here; an AI team's seats stay empty (R3731002).
    sockets: [Option<Socket>; 4],
    /// Action flood (R137, §9.8), refusals (R835000), malformed frames (R835002), hello interval (R2686000).
    guards: [SeatGuard; 4],
    pings: [VecDeque<i64>; 4],
    /// Pending Hello generation, to absorb duplicates (R835001).
    hello_pending: [Option<u64>; 4],
    socket_generation: [u64; 4],
    /// R3694000: the close `halt_with` gave its sockets; a socket handed to the stopped actor gets it too.
    halted_with: Option<(u16, &'static str)>,
    /// Whether the daily Jlore cap held back pay (R1483000).
    jlore_capped: [bool; 4],
    /// Payout per player, from the result write (#1657); `None`, nothing told.
    economy: [Option<GameEconomy>; 4],
    /// R2881000: what the actor keeps for the friends watching a person's seat.
    spectate: DuosSpectate,
    /// R6023000: the newest logged action's `at`, or the match's start.
    last_action_at: i64,
}

struct Shared {
    app: Arc<App>,
    row: DuosMatch,
    /// R767000: the catalog every engine call runs under.
    pinned: Pinned,
    inbox: mpsc::UnboundedSender<Task>,
    core: Mutex<Core>,
}

#[derive(Clone)]
pub struct DuosActor {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for DuosActor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DuosActor")
            .field("match_id", &self.shared.row.id)
            .finish()
    }
}

fn join_error_text(error: tokio::task::JoinError) -> String {
    if error.is_panic() {
        panic_text(error.into_panic())
    } else {
        error.to_string()
    }
}

async fn run_queue(shared: Weak<Shared>, mut inbox: mpsc::UnboundedReceiver<Task>) {
    while let Some(task) = inbox.recv().await {
        let Some(strong) = shared.upgrade() else { break };
        let actor = DuosActor { shared: strong };
        let match_id = actor.shared.row.id.clone();
        let what = task.what();
        if let Err(error) = tokio::spawn(async move { actor.run(task).await }).await {
            tracing::error!(event = "duos.task.threw", matchId = %match_id, what = %what, message = %join_error_text(error));
        }
    }
}

pub fn create_duos_actor(app: Arc<App>, input: DuosActorInput) -> DuosActor {
    let DuosActorInput {
        row,
        state,
        log,
        pinned,
    } = input;
    let next_seq = log.iter().fold(0, |highest, entry| highest.max(entry.seq)) + 1;
    let last_action_at = log.iter().map(|entry| entry.at).max().unwrap_or(row.created_at);
    let acked: Vec<DuosAck> = log
        .iter()
        .filter_map(|entry| {
            seat_of_logged(&entry.action).map(|seat| DuosAck {
                nonce: entry.nonce.clone(),
                seat,
                seq: entry.seq,
            })
        })
        .collect();
    let (host, _) = DuosHost::new(
        DuosSetup {
            match_id: row.id.clone(),
            created_at: row.created_at,
            game: state,
            finished: row.ended_at.is_some(),
            next_seq,
            acked,
            team_b: row.team_b(),
        },
        now_ms(),
    );
    let core = Core {
        host,
        timers: IndexMap::new(),
        sockets: Default::default(),
        guards: Default::default(),
        pings: Default::default(),
        hello_pending: [None; 4],
        socket_generation: [0; 4],
        halted_with: None,
        jlore_capped: [false; 4],
        economy: Default::default(),
        spectate: DuosSpectate::default(),
        last_action_at,
    };
    let (inbox, inbox_rx) = mpsc::unbounded_channel();
    let shared = Arc::new(Shared {
        app,
        row,
        pinned,
        inbox,
        core: Mutex::new(core),
    });
    let actor = DuosActor { shared };
    actor.enqueue(Task::Arm);
    tokio::spawn(run_queue(Arc::downgrade(&actor.shared), inbox_rx));
    actor
}

impl DuosActor {
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.shared.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn match_id_str(&self) -> &str {
        &self.shared.row.id
    }

    fn person(&self, seat: DuosSeat) -> Option<usize> {
        self.shared.row.team_b().person(seat)
    }

    fn enqueue(&self, task: Task) {
        if self.shared.inbox.send(task).is_err() {
            tracing::warn!(event = "duos.queue.closed", matchId = %self.match_id_str());
        }
    }

    async fn run(&self, task: Task) {
        match task {
            Task::Arm => self.on_arm().await,
            Task::Hello { seat, generation } => {
                // §9.5 full view; the Hello flag clears only for a matching generation, so a newer
                // socket's queued Hello stays marked (R835001).
                {
                    let mut core = self.lock();
                    if let Some(index) = self.person(seat)
                        && core.hello_pending[index] == Some(generation)
                    {
                        core.hello_pending[index] = None;
                    }
                }
                self.drive(DuosHostEvent::Hello { seat }).await;
            }
            Task::Attach { seat } => {
                self.drive(DuosHostEvent::Attached { seat }).await;
            }
            Task::Disconnect { seat } => {
                self.drive(DuosHostEvent::Disconnected { seat }).await;
            }
            Task::Action { seat, nonce, body } => {
                let reply = self.answer_action(seat, nonce, body).await;
                let core = self.lock();
                self.send(&core, seat, &reply);
            }
            Task::Submit {
                seat,
                nonce,
                body,
                reply,
            } => {
                let answer = self.answer_action(seat, nonce, body).await;
                let _ = reply.send(answer);
            }
            Task::Timer { key, id } => {
                {
                    // The timer that reported is spent; a newer one under the same key is not.
                    let mut core = self.lock();
                    if core.timers.get(&key).is_some_and(|(held, _)| *held == id) {
                        core.timers.shift_remove(&key);
                    }
                }
                self.drive(DuosHostEvent::TimerFired { key, id }).await;
            }
            Task::Decided {
                seat,
                body,
                cursor,
                failed,
            } => {
                self.drive(DuosHostEvent::Decided {
                    seat,
                    body,
                    cursor,
                    failed,
                })
                .await;
            }
            Task::Idle(done) => {
                let _ = done.send(());
            }
            Task::Checkpoint(done) => {
                self.write_checkpoint().await;
                if let Some(done) = done {
                    let _ = done.send(());
                }
            }
        }
    }

    /// Arms the machine: a person with no socket starts its grace (R744), a match folded back past its
    /// ceiling ends (R1047000), a finished game is ended.
    async fn on_arm(&self) {
        let (over, was_finished) = {
            let core = self.lock();
            (core.host.game().result.is_some(), core.host.is_finished())
        };
        self.drive(DuosHostEvent::Arm).await;
        // R1483000: a rebuilt actor on a finished match reads the cap from the ledger; one about to write
        // the result does so in `on_record`.
        if over && was_finished {
            self.load_jlore_caps(false).await;
        }
    }

    // The machine: events in, outputs carried out

    /// Steps the machine under the match's pinned catalog (R767000).
    fn step_in(&self, core: &mut Core, event: DuosHostEvent) -> Vec<DuosHostOutput> {
        let now = now_ms();
        crate::actor::engine::run_pinned(self.shared.pinned, || core.host.step(event, now))
    }

    /// Feeds the machine one event and carries out its answer, awaits included, in order.
    async fn drive(&self, event: DuosHostEvent) -> Vec<(String, ActionAnswer)> {
        let outputs = {
            let mut core = self.lock();
            self.step_in(&mut core, event)
        };
        let mut answers = Vec::new();
        self.exec(outputs, &mut answers).await;
        answers
    }

    async fn answer_action(&self, seat: DuosSeat, nonce: String, body: DuosActionBody) -> DuosServerMessage {
        let answers = self
            .drive(DuosHostEvent::Action {
                seat,
                nonce: nonce.clone(),
                body,
            })
            .await;
        match answers.into_iter().find(|(answered, _)| *answered == nonce) {
            Some((nonce, answer)) => answer_message(&nonce, answer),
            None => answer_message(&nonce, ActionAnswer::NotRecorded),
        }
    }

    async fn exec(&self, outputs: Vec<DuosHostOutput>, answers: &mut Vec<(String, ActionAnswer)>) {
        for output in outputs {
            let deferred = {
                let mut core = self.lock();
                self.run_sync(&mut core, output, answers)
            };
            if let Some(output) = deferred {
                Box::pin(self.run_async(output, answers)).await;
            }
        }
    }

    /// Carries out the `outputs` that need no await, under the caller's lock.
    fn exec_now(&self, core: &mut Core, outputs: Vec<DuosHostOutput>) {
        let mut ignored = Vec::new();
        for output in outputs {
            if let Some(output) = self.run_sync(core, output, &mut ignored) {
                tracing::error!(event = "duos.output.deferred", matchId = %self.match_id_str(), output = ?output);
            }
        }
    }

    fn run_sync(
        &self,
        core: &mut Core,
        output: DuosHostOutput,
        answers: &mut Vec<(String, ActionAnswer)>,
    ) -> Option<DuosHostOutput> {
        match output {
            DuosHostOutput::Send { seat, message } => self.send_seat(core, seat, message),
            DuosHostOutput::Timer { command } => self.apply_timer(core, command),
            DuosHostOutput::Answer { nonce, answer } => answers.push((nonce, answer)),
            DuosHostOutput::Greeting { seat, part } => {
                // R2881000: the watcher count, which a socket that was away missed.
                if part == GreetingPart::Watchers
                    && let Some(index) = self.person(seat)
                {
                    self.push_watchers_to(core, index);
                }
            }
            DuosHostOutput::Refused { seat } => {
                // R835000: person refusals count toward the unusual-rejection alert.
                if let Some(index) = self.person(seat) {
                    self.note_rejection(core, index, now_ms());
                }
            }
            DuosHostOutput::Panicked { action, seq, message } => {
                self.on_reduce_panicked(&action, seq, &message)
            }
            DuosHostOutput::Pushed { views } => {
                // R2881000: the watchers' record of the change.
                self.spectate_record_in(core, views);
            }
            DuosHostOutput::Decide { request } => self.spawn_search(core, request),
            DuosHostOutput::Note { note } => self.log_note(note),
            other => return Some(other),
        }
        None
    }

    async fn run_async(&self, output: DuosHostOutput, answers: &mut Vec<(String, ActionAnswer)>) {
        match output {
            DuosHostOutput::Append { seq, action, at } => {
                // §9.3: row before state, so the log is never behind the state.
                let logged: Result<Value, StoreError> =
                    action_json(action.seat, &action.nonce, &action.body).map_err(StoreError::from);
                let appended = match logged {
                    Ok(value) => {
                        let row = DuosActionRow {
                            match_id: self.shared.row.id.clone(),
                            seq,
                            nonce: action.nonce.clone(),
                            action: value,
                            at,
                        };
                        one_tx!(self.shared.app.db, |t| t.duos_actions_append(&row).await?)
                    }
                    Err(error) => Err(error),
                };
                let outcome = match appended {
                    Ok(()) => LogOutcome::Written,
                    Err(error) => {
                        tracing::error!(event = "duos.append.failed", matchId = %self.match_id_str(), seq = seq, message = %error);
                        if matches!(error, StoreError::SeqClash(_)) {
                            LogOutcome::Diverged
                        } else {
                            LogOutcome::Failed
                        }
                    }
                };
                // #4169: every MATCH_CHECKPOINT_MIN_ACTIONS-th row is checkpointed, queued behind this
                // task so no answer waits.
                let due = outcome == LogOutcome::Written && seq % MATCH_CHECKPOINT_MIN_ACTIONS == 0;
                let outputs = {
                    let mut core = self.lock();
                    if outcome == LogOutcome::Written {
                        core.last_action_at = core.last_action_at.max(at);
                    }
                    self.step_in(&mut core, DuosHostEvent::Logged { outcome })
                };
                self.exec(outputs, answers).await;
                if due {
                    self.enqueue(Task::Checkpoint(None));
                }
            }
            DuosHostOutput::Record { result, at } => self.on_record(&result, at).await,
            DuosHostOutput::CeilingDraw { at } => self.end_as_ceiling_draw(at).await,
            DuosHostOutput::CheckRow => {
                // A deleted match row takes no more rows; the store says whether it is still there.
                let row = one_tx!(self.shared.app.db, |t| t
                    .duos_matches_get(&self.shared.row.id)
                    .await?);
                let exists = !matches!(row, Ok(None));
                let outputs = {
                    let mut core = self.lock();
                    self.step_in(&mut core, DuosHostEvent::RowChecked { exists })
                };
                self.exec(outputs, answers).await;
            }
            DuosHostOutput::LetGo { reason } => match reason {
                DuosLetGo::Diverged => self.let_go("duos.log.diverged"),
                DuosLetGo::MatchGone => self.let_go("duos.match.gone"),
            },
            other => {
                tracing::error!(event = "duos.output.unhandled", matchId = %self.match_id_str(), output = ?other);
            }
        }
    }

    fn log_note(&self, note: DuosNote) {
        match note {
            DuosNote::ClockExpired { kind } => {
                tracing::info!(event = "duos.clock.expired", matchId = %self.match_id_str(), kind = %kind);
            }
            DuosNote::SeatAiPlaying { seat } => {
                tracing::info!(event = "duos.seat.ai_playing", matchId = %self.match_id_str(), seat = %seat);
            }
            DuosNote::SeatBack { seat } => {
                tracing::info!(event = "duos.seat.back", matchId = %self.match_id_str(), seat = %seat);
            }
            DuosNote::ActionRejected { seat, reason } => {
                tracing::warn!(event = "duos.action.rejected", matchId = %self.match_id_str(), seat = %seat, reason = %reason);
            }
            DuosNote::CeilingRetrying => {
                tracing::warn!(event = "duos.ceiling.retrying", matchId = %self.match_id_str());
            }
            DuosNote::AiRefused { seat, answer } => {
                if let DuosServerMessage::Error { code, message, .. } = answer_message("", answer) {
                    tracing::warn!(event = "duos.ai.refused", matchId = %self.match_id_str(), seat = %seat, code = ?code, message = %message);
                }
            }
        }
    }

    fn apply_timer(&self, core: &mut Core, command: TimerCommand) {
        match command {
            TimerCommand::Set { key, id, at } => {
                let actor = Arc::downgrade(&self.shared);
                let timer = after(at - now_ms(), move |_| {
                    if let Some(shared) = actor.upgrade() {
                        DuosActor { shared }.enqueue(Task::Timer { key, id });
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

    // Sockets only carry their own seat's view (B23).

    fn socket_for<'c>(&self, core: &'c Core, seat: DuosSeat) -> Option<&'c Socket> {
        let index = self.person(seat)?;
        core.sockets[index].as_ref().filter(|socket| socket.is_open())
    }

    fn send(&self, core: &Core, seat: DuosSeat, message: &DuosServerMessage) {
        if let Some(socket) = self.socket_for(core, seat) {
            socket.send(encode(message));
        }
    }

    /// `seat`'s view with the `clock_ms` deadline filled in outside the engine (R79); its watchers'
    /// too (R2881000).
    fn seat_view(&self, core: &Core, seat: DuosSeat) -> DuosView {
        crate::actor::engine::run_pinned(self.shared.pinned, || core.host.view_for(seat, now_ms()))
    }

    fn send_seat(&self, core: &mut Core, seat: DuosSeat, message: DuosSeatMessage) {
        let frame = match message {
            DuosSeatMessage::View {
                view,
                legal,
                forecast,
            } => {
                let index = self.person(seat);
                DuosServerMessage::View {
                    view,
                    legal,
                    forecast,
                    jlore_capped: index.map(|index| core.jlore_capped[index]).unwrap_or(false),
                    economy: index.and_then(|index| core.economy[index].clone()),
                }
            }
            DuosSeatMessage::Clock {
                now,
                round_deadline,
                grace_a1,
                grace_a2,
                grace_b1,
                grace_b2,
            } => DuosServerMessage::Clock {
                now,
                round_deadline,
                grace_deadlines: GraceDeadlines {
                    a1: grace_a1,
                    a2: grace_a2,
                    b1: grace_b1,
                    b2: grace_b2,
                },
            },
            DuosSeatMessage::Teammate {
                connected,
                ai_playing,
            } => DuosServerMessage::Teammate {
                connected,
                ai_playing,
            },
        };
        self.send(core, seat, &frame);
    }

    /// B35: view, legal actions and forecast (R3477000), under the match's catalog (R767000).
    fn push_view(&self, core: &mut Core, seat: DuosSeat) {
        if self.socket_for(core, seat).is_none() {
            return;
        }
        let view = Box::new(self.seat_view(core, seat));
        let (legal, forecast) = crate::actor::engine::run_pinned(self.shared.pinned, || {
            (core.host.legal(seat), core.host.forecast(seat))
        });
        self.send_seat(
            core,
            seat,
            DuosSeatMessage::View {
                view,
                legal,
                forecast: Some(forecast),
            },
        );
    }

    // The end of the match (B40)

    async fn on_record(&self, result: &jackioh_engine::wire::DuosResult, at: i64) {
        let Some(economy) = self.record_result(result, at).await else {
            self.let_go("duos.result.unrecorded");
            return;
        };
        self.release_seats();
        // #4982: a write that paid anyone says whether the daily cap held pay back
        // (`GameEconomy::jlore_capped`), so no second transaction; a repeat, void result or off economy
        // paid none and is read. R10637003: a visitor's seat is never paid.
        let paid = {
            let mut core = self.lock();
            core.economy = economy;
            self.shared
                .row
                .team_b()
                .people()
                .iter()
                .any(|&seat| core.economy[slot(seat)].is_some())
                .then(|| {
                    core.economy
                        .each_ref()
                        .map(|paid| paid.as_ref().is_some_and(|paid| paid.jlore_capped))
                })
        };
        match paid {
            Some(caps) => self.apply_jlore_caps(caps, true),
            None => self.load_jlore_caps(true).await,
        }
        tracing::info!(event = "duos.over", matchId = %self.match_id_str(), outcome = %result.outcome, reason = %result.reason);
    }

    /// R1253000, R1047001: ends the match as a ceiling draw (B40), letting go as `end_abandoned` does.
    async fn end_as_ceiling_draw(&self, at: i64) {
        let result = ceiling_draw();
        if self.record_result(&result, at).await.is_none() {
            self.let_go("duos.result.unrecorded");
            return;
        }
        self.release_seats();
        self.let_go("duos.panicked.drawn");
    }

    /// R1523000: once the result has landed, every person leaves the match's seats.
    fn release_seats(&self) {
        let row = &self.shared.row;
        let seat = Seat::Duos(row.id.clone());
        for (_, person) in row.people() {
            self.shared.app.seats.release(person, &seat);
        }
    }

    /// R1483000: reads off the ledger whether the cap held back pay, for a rebuilt actor or a result write
    /// that paid nobody (#4982); a failed read is only logged.
    async fn load_jlore_caps(&self, announce: bool) {
        let caps = match super::duos_game_jlore_caps(&self.shared.app, self.match_id_str()).await {
            Ok(caps) => caps,
            Err(error) => {
                tracing::warn!(event = "duos.jloreCaps.failed", matchId = %self.match_id_str(), message = %error);
                [false; 4]
            }
        };
        self.apply_jlore_caps(caps, announce);
    }

    /// R1483000: takes `caps`, by `slot`; with `announce`, capped or paid (`Core::economy`, #1657) seats get
    /// fresh views.
    fn apply_jlore_caps(&self, caps: [bool; 4], announce: bool) {
        let mut core = self.lock();
        if caps.iter().any(|capped| *capped) {
            core.jlore_capped = caps;
        }
        for &seat in self.shared.row.team_b().people() {
            if announce
                && self
                    .person(seat)
                    .is_some_and(|index| core.jlore_capped[index] || core.economy[index].is_some())
            {
                self.push_view(&mut core, seat);
            }
        }
    }

    /// Retries `finish_match` ([[R1502000]]) with backoff; a result already there has landed too.
    async fn record_result(
        &self,
        result: &jackioh_engine::wire::DuosResult,
        at: i64,
    ) -> Option<[Option<GameEconomy>; 4]> {
        let round = i64::from(self.lock().host.game().round);
        let mut wait_ms = MATCH_RECORD_RESULT_BACKOFF_MS;
        for attempt in 1..=MATCH_RECORD_RESULT_ATTEMPTS {
            let written = one_tx!(self.shared.app.db, |t| finish_match(
                &mut t,
                &self.shared.app,
                &self.shared.row,
                result,
                round,
                at
            )
            .await?);
            match written {
                Ok(paid) => return Some(paid.unwrap_or_default()),
                Err(error) => {
                    tracing::error!(event = "duos.result.failed", matchId = %self.match_id_str(), attempt = attempt, message = %error);
                }
            }
            if attempt < MATCH_RECORD_RESULT_ATTEMPTS {
                tokio::time::sleep(Duration::from_millis(u64::try_from(wait_ms).unwrap_or(0))).await;
                wait_ms *= 2;
            }
        }
        None
    }

    /// Forgets the actor and closes sockets, for the next socket to fold the log (R1437, R776000).
    fn let_go(&self, event: &'static str) {
        if self.lock().host.is_stopped() {
            return;
        }
        registry(&self.shared.app).forget(self.match_id_str());
        self.halt();
        tracing::warn!(event = event, matchId = %self.match_id_str());
    }

    /// R1253000: `reduce` panicked. The machine caches the nonce failure; this files it with `bug_reports`
    /// (seq and action type, no panic text).
    fn on_reduce_panicked(&self, action: &DuosAction, seq: i64, message: &str) {
        let kind = match &action.body {
            DuosActionBody::Duel { body } => body.action_type().to_string(),
            DuosActionBody::Pass { .. } => "pass".to_string(),
            DuosActionBody::Concede => "concede".to_string(),
        };
        tracing::error!(event = "duos.action.panicked", matchId = %self.match_id_str(), seq = seq, seat = %action.seat, "type" = %kind, message = %message);
        self.shared.app.bug_reports.file(
            self.shared.app.env.deployed_commit.as_deref(),
            Finding {
                match_id: self.match_id_str().to_string(),
                found_in: FoundIn::DuosLive,
                catalog_version: self.shared.row.options.catalog_version.clone(),
                actions: usize::try_from(seq - 1).unwrap_or(0),
                refused: vec![RefusedRow {
                    seq,
                    seat: action.seat.to_string(),
                    action: kind,
                }],
            },
        );
    }

    // The AI's seats (B36–B38)

    /// B26–B29: the AI's search for the seat the machine asked for, on the blocking pool.
    fn spawn_search(&self, core: &Core, request: DuosDecide) {
        let DuosDecide { seat, cursor, .. } = request;
        let job = AiJob {
            state: core.host.game().clone(),
            seat,
            seed: self.shared.row.seed.clone(),
            cursor,
            pinned: self.shared.pinned,
        };
        let weak = Arc::downgrade(&self.shared);
        tokio::spawn(async move {
            let decided =
                tokio::task::spawn_blocking(move || std::panic::catch_unwind(AssertUnwindSafe(|| job.ask())))
                    .await;
            let (body, cursor, failed) = match decided {
                Ok(Ok((body, cursor))) => (body, cursor, false),
                Ok(Err(payload)) => {
                    tracing::error!(event = "duos.ai.threw", seat = %seat, message = %panic_text(payload));
                    (None, cursor, true)
                }
                Err(error) => {
                    tracing::error!(event = "duos.ai.threw", seat = %seat, message = %join_error_text(error));
                    (None, cursor, true)
                }
            };
            if let Some(shared) = weak.upgrade() {
                DuosActor { shared }.enqueue(Task::Decided {
                    seat,
                    body,
                    cursor,
                    failed,
                });
            }
        });
    }

    // Sockets

    fn note_rejection(&self, core: &mut Core, index: usize, now: i64) {
        if let Some(rejected) = core.guards[index].note_rejection(now) {
            let profile_id = self.shared.row.profile_at(DUOS_SEATS[index]);
            alert_unusual_rejections(self.match_id_str(), profile_id, rejected);
        }
    }

    fn on_socket_gone(&self, seat: DuosSeat) {
        {
            let mut core = self.lock();
            let Some(index) = self.person(seat) else { return };
            // An open replacement or halted socket is not a disconnect.
            if core.sockets[index].as_ref().is_none_or(Socket::is_open) {
                return;
            }
            core.sockets[index] = None;
            let outputs = self.step_in(&mut core, DuosHostEvent::Left { seat });
            self.exec_now(&mut core, outputs);
            if core.host.is_stopped() {
                return;
            }
            tracing::info!(event = "duos.socket.closed", matchId = %self.match_id_str(), seat = %seat);
        }
        self.enqueue(Task::Disconnect { seat });
    }

    fn on_frame(&self, seat: DuosSeat, text: &str) {
        let Some(index) = self.person(seat) else { return };
        let message = parse_duos_message(text);
        let mut core = self.lock();
        match message {
            Err(malformed) => {
                tracing::warn!(event = "duos.frame.malformed", matchId = %self.match_id_str(), seat = %seat, reason = %malformed.reason);
                let over = core.guards[index].note_malformed(now_ms());
                self.send(
                    &core,
                    seat,
                    &error_message(SocketErrorCode::Malformed, &malformed.reason, None),
                );
                if over {
                    // R835002: close past the budget; the lock goes first, as the close calls back.
                    let socket = core.sockets[index].clone();
                    drop(core);
                    if let Some(socket) = socket {
                        socket.close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
                    }
                }
            }
            Ok(DuosClientMessage::Hello { .. }) => {
                // R835001: a hello while this socket's last is still queued is absorbed. R2686000: one
                // within WATCH_HELLO_INTERVAL_MS of the last answered is dropped, socket kept; a newer
                // generation always enqueues.
                let generation = core.socket_generation[index];
                if core.hello_pending[index] != Some(generation)
                    && core.guards[index].hello_answer_allowed(generation, now_ms())
                {
                    core.hello_pending[index] = Some(generation);
                    self.enqueue(Task::Hello { seat, generation });
                }
            }
            Ok(DuosClientMessage::Ping { ping, target }) => self.relay_ping(&mut core, seat, ping, target),
            Ok(DuosClientMessage::Action { nonce, body }) => {
                let now = now_ms();
                if !core.guards[index].action_allowed(now) {
                    // §9.8: the overflow is refused; the socket stays open.
                    tracing::warn!(event = "duos.action.flooded", matchId = %self.match_id_str(), seat = %seat);
                    // R835000: flood refusal counts toward unusual-rejection alert.
                    self.note_rejection(&mut core, index, now);
                    self.send(
                        &core,
                        seat,
                        &error_message(
                            SocketErrorCode::RateLimited,
                            "too many actions; slow down",
                            Some(&nonce),
                        ),
                    );
                    return;
                }
                self.enqueue(Task::Action { seat, nonce, body });
            }
        }
    }

    /// B39: relays rate-limited pings to the teammate; a hand target off the team's hand is dropped (R643).
    fn relay_ping(&self, core: &mut Core, seat: DuosSeat, ping: PingKind, target: PingTarget) {
        let Some(index) = self.person(seat) else { return };
        if core.host.is_stopped() {
            return;
        }
        if target.at == PingAt::Hand {
            let size = core
                .host
                .game()
                .duels
                .get(usize::from(target.duel))
                .map(|duel| duel.players[target.side].hand.len());
            let shown =
                target.side == seat.player() && target.index.zip(size).is_some_and(|(at, size)| at < size);
            if !shown {
                return;
            }
        } else if core.host.game().duels.get(usize::from(target.duel)).is_none() {
            return;
        }
        let now = now_ms();
        let window = &mut core.pings[index];
        while window.front().is_some_and(|at| *at <= now - PING_RATE_WINDOW_MS) {
            window.pop_front();
        }
        if window.len() >= PING_RATE_LIMIT {
            return;
        }
        window.push_back(now);
        self.send(
            core,
            seat.teammate(),
            &DuosServerMessage::Ping {
                from: seat,
                ping,
                target,
            },
        );
    }

    /// The seat `profile_id` holds: a1 host, a2 guest, b1 and b2 team B in a 2v2 (R3731002), else none.
    pub fn seat_of(&self, profile_id: &str) -> Option<DuosSeat> {
        self.shared.row.seat_of(profile_id)
    }

    pub fn attach(&self, seat: DuosSeat, socket: Socket) {
        let Some(index) = self.person(seat) else {
            socket.close(Some(CLOSE_NORMAL), Some("that seat is the AI's"));
            return;
        };
        // A socket that went before its handler was in has no close left to run: it takes no seat and
        // steps nothing, so R744's absent grace starts as the other seat attaches (R744, R3767000).
        if !socket.is_open() {
            return;
        }
        let previous = {
            let mut core = self.lock();
            if core.host.is_stopped() {
                Err(core
                    .halted_with
                    .unwrap_or((CLOSE_GOING_AWAY, "the actor is going away")))
            } else {
                // R835001: a new generation, so a hello is never absorbed by an older socket's.
                core.socket_generation[index] += 1;
                let previous = core.sockets[index].replace(socket.clone());
                // R744: the person is here, so no grace is started for it.
                let outputs = self.step_in(&mut core, DuosHostEvent::Connected { seat });
                self.exec_now(&mut core, outputs);
                Ok(previous)
            }
        };
        let previous = match previous {
            Ok(previous) => previous,
            Err((code, reason)) => {
                // Actor stopping: closed as `halt_with` closed its sockets: 1001 (the client reconnects)
                // or `MATCH_OVER_CLOSE_CODE` (it does not) (R3694000).
                socket.close(Some(code), Some(reason));
                return;
            }
        };
        let on_message = Arc::downgrade(&self.shared);
        let on_close = on_message.clone();
        socket.attach(SocketHandlers {
            message: Box::new(move |text: String| {
                if let Some(shared) = on_message.upgrade() {
                    DuosActor { shared }.on_frame(seat, &text);
                }
            }),
            close: Box::new(move || {
                if let Some(shared) = on_close.upgrade() {
                    DuosActor { shared }.on_socket_gone(seat);
                }
            }),
        });
        // The socket may have dropped while being seated, its close handler not yet in, so nothing will
        // report it; `on_socket_gone` acts on a closed seat socket, so this starts the grace (B37).
        if !socket.is_open() {
            self.on_socket_gone(seat);
        }
        if let Some(previous) = previous
            && previous != socket
        {
            // R3767000: as the 1v1 actor's `attach`: the replaced socket gets `SEAT_TAKEN_CLOSE_CODE`.
            previous.close(Some(SEAT_TAKEN_CLOSE_CODE), Some(SEAT_TAKEN_CLOSE_REASON));
        }
        tracing::info!(event = "duos.socket.attached", matchId = %self.match_id_str(), seat = %seat);
        self.enqueue(Task::Attach { seat });
    }

    pub async fn submit(&self, seat: DuosSeat, nonce: String, body: DuosActionBody) -> DuosServerMessage {
        let (reply, answer) = oneshot::channel();
        let failed = error_message(SocketErrorCode::Internal, "the match isn't running", Some(&nonce));
        self.enqueue(Task::Submit {
            seat,
            nonce,
            body,
            reply,
        });
        answer.await.unwrap_or(failed)
    }

    pub async fn idle(&self) {
        let (done, drained) = oneshot::channel();
        if self.shared.inbox.send(Task::Idle(done)).is_err() {
            return;
        }
        let _ = drained.await;
    }

    /// #4169: resolves once the checkpoint after the log's newest row is written (or passed over). The
    /// restart drain calls it before `stop`; a crash or the reaper's `stop` writes none.
    pub async fn checkpoint(&self) {
        let (done, written) = oneshot::channel();
        if self.shared.inbox.send(Task::Checkpoint(Some(done))).is_err() {
            return;
        }
        let _ = written.await;
    }

    /// #4169: writes the checkpoint a rebuild resumes from (`duos::checkpoint`). Skipped once the match is
    /// finished or the actor stopped, and below `MATCH_CHECKPOINT_MIN_ACTIONS` rows. A failed write is
    /// logged, no state in the line, and costs only the shortcut.
    async fn write_checkpoint(&self) {
        let (seq, nonce, body) = {
            let core = self.lock();
            let seq = core.host.next_seq() - 1;
            if core.host.is_finished() || core.host.is_stopped() || seq < MATCH_CHECKPOINT_MIN_ACTIONS {
                return;
            }
            let Some(nonce) = core.host.last_nonce() else {
                return;
            };
            let body = DuosCheckpointBody {
                state: core.host.game().clone(),
            };
            (seq, nonce.to_string(), body)
        };
        let match_id = self.match_id_str();
        let row = match checkpoint_row(&self.shared.row, seq, &nonce, &body, now_ms()) {
            Ok(row) => row,
            Err(error) => {
                tracing::warn!(event = "duos.checkpoint.failed", matchId = %match_id, seq = seq, message = %error);
                return;
            }
        };
        match one_tx!(self.shared.app.db, |t| t
            .duos_matches_put_checkpoint(&row)
            .await?)
        {
            Ok(true) => {
                tracing::info!(event = "duos.checkpoint.written", matchId = %match_id, seq = seq, bytes = row.body.len());
            }
            Ok(false) => tracing::info!(event = "duos.checkpoint.kept", matchId = %match_id, seq = seq),
            Err(error) => {
                tracing::warn!(event = "duos.checkpoint.failed", matchId = %match_id, seq = seq, message = %error);
            }
        }
    }

    pub fn view_for(&self, seat: DuosSeat) -> DuosView {
        let core = self.lock();
        self.shared
            .pinned
            .run(|| jackioh_engine::duos::duos_view_for(core.host.game(), seat))
    }

    /// `duos_hash` of the live state, for a rebuild's check; never sent to a socket.
    pub fn hash(&self) -> String {
        jackioh_engine::duos::duos_hash(self.lock().host.game())
    }

    pub fn next_seq(&self) -> i64 {
        self.lock().host.next_seq()
    }

    /// B37: whether the AI plays this person's seat now.
    pub fn ai_playing(&self, seat: DuosSeat) -> bool {
        self.lock().host.ai_playing(seat)
    }

    pub fn is_finished(&self) -> bool {
        self.lock().host.is_finished()
    }

    pub fn finished_at(&self) -> Option<i64> {
        self.lock().host.finished_at()
    }

    pub fn has_open_socket(&self) -> bool {
        let core = self.lock();
        self.shared
            .row
            .team_b()
            .people()
            .iter()
            .any(|seat| self.socket_for(&core, *seat).is_some())
    }

    /// R6023000: the dev dashboard's summary: each person's seat, then one for an AI team.
    pub fn live_summary(&self) -> LiveSummary {
        let core = self.lock();
        let row = &self.shared.row;
        let mut seats: Vec<LiveSeat> = row
            .people()
            .into_iter()
            .map(|(seat, profile_id)| LiveSeat {
                profile_id: profile_id.to_string(),
                kind: LiveSeatKind::Person,
                socket_open: self.socket_for(&core, seat).is_some(),
            })
            .collect();
        if row.team_b() == DuosTeamB::Ai {
            seats.push(LiveSeat {
                profile_id: String::new(),
                kind: LiveSeatKind::Ai,
                socket_open: false,
            });
        }
        LiveSummary {
            match_id: row.id.clone(),
            mode: LiveMode::Duos,
            seats,
            turn: core.host.game().round,
            started_at: row.created_at,
            last_action_at: core.last_action_at,
            watchers: core
                .spectate
                .watchers
                .iter()
                .filter(|watcher| watcher.socket.is_open())
                .map(|watcher| watcher.profile_id.clone())
                .collect(),
            finished: core.host.is_finished(),
        }
    }

    /// R2092000: which human seats hold open sockets, for Play again (`HUMAN_SEATS`, CLAUDE.md rule 7).
    pub fn presence(&self) -> [bool; 2] {
        let core = self.lock();
        HUMAN_SEATS.map(|seat| self.socket_for(&core, seat).is_some())
    }

    pub async fn stop(&self) {
        self.halt();
        self.idle().await;
    }

    /// R3694000: `stop` for a finished game past its window: sockets close with `MATCH_OVER_CLOSE_CODE`.
    pub async fn stop_match_over(&self) {
        self.halt_with(MATCH_OVER_CLOSE_CODE, MATCH_OVER_CLOSE_REASON);
        self.idle().await;
    }

    /// `stop` without waiting for the queue, so a task on it can call it.
    fn halt(&self) {
        self.halt_with(CLOSE_GOING_AWAY, "the actor is going away");
    }

    fn halt_with(&self, code: u16, reason: &'static str) {
        let sockets = {
            let mut core = self.lock();
            // R3694000: kept under the lock that stops the machine, for a socket `attach` is handed later;
            // a second stop finds no socket to close, so the first close is kept.
            core.halted_with.get_or_insert((code, reason));
            let outputs = self.step_in(&mut core, DuosHostEvent::Stop);
            self.exec_now(&mut core, outputs);
            core.sockets.each_mut().map(Option::take)
        };
        for socket in sockets.into_iter().flatten() {
            if socket.is_open() {
                socket.close(Some(code), Some(reason));
            }
        }
        // R2881000: and so do its watchers.
        self.spectate_close(code, reason);
    }
}

// ---- Watchers (#2881, R2881000) ----
//
// A friend's watch of a person's seat, as a 1v1 match's (`actor::match_actor`, B50, B51): each change
// records each seat's view, `legal: []`; a watcher is sent each view SPECTATE_DELAY_MS after its state.
// That is all it is sent (no ping, `clock`, `teammate`, `jloreCapped` or `economy`) besides its own emote
// hand (R2990001) and the other watchers' emotes. Nothing it sends reaches the reducer, log, a ping or a
// clock: only its emotes are relayed, live, under its own limit (R2990000-R2990003). Past its malformed
// budget it is closed with 1008.

use std::collections::BTreeMap;

use jackioh_engine::{EmoteId, hand_holds};

use crate::actor::match_actor::{MATCH_OVER_CLOSE_REASON, WatchRefused, make_room, refuse_watchers};
use crate::actor::protocol::{spectator_emote_message, spectator_hand_message, watchers_frame};
use crate::config::SPECTATE_DELAY_MS;
use crate::social::watch::{
    WatchFrame, deal_spectator_emote_hand, parse_watch_frame, send_spectator_emote, spectator_emote_allowed,
};

/// A recorded view: the person's view until a watcher is first due it, then its encoded `view` frame.
enum DuosFrameBody {
    View(Box<DuosView>),
    Encoded(String),
}

/// R7676000: what `DuosActor::dev_look` answers.
pub struct DuosDevLook {
    pub finished: bool,
    /// When the view's state was reached, and the view.
    pub shown: Option<(i64, Value)>,
}

/// One recorded view of a person's seat, with when its state was reached and its place in the record.
struct DuosSpectateFrame {
    seq: u64,
    shown_at: i64,
    body: DuosFrameBody,
}

impl DuosSpectateFrame {
    fn text(&mut self, encoded: &mut u64) -> &str {
        if matches!(self.body, DuosFrameBody::View(_))
            && let DuosFrameBody::View(view) =
                std::mem::replace(&mut self.body, DuosFrameBody::Encoded(String::new()))
        {
            self.body = DuosFrameBody::Encoded(encode(&DuosServerMessage::View {
                view,
                legal: Vec::new(),
                // R3477000: a watcher is shown no forecast, as it is shown no legal action.
                forecast: None,
                jlore_capped: false,
                economy: None,
            }));
            *encoded += 1;
        }
        match &self.body {
            DuosFrameBody::Encoded(text) => text,
            DuosFrameBody::View(_) => unreachable!("the body was just encoded"),
        }
    }
}

/// One watching socket: its account, its friend's seat `slot`, the last view sent, its `SeatGuard`
/// (R2609000), and (R2990000, R2990001) its emote name and hand.
struct DuosWatcher {
    id: u64,
    profile_id: String,
    name: String,
    home: usize,
    socket: Socket,
    sent: Option<u64>,
    guard: SeatGuard,
    emote_hand: Vec<EmoteId>,
}

/// What the actor keeps for its watchers: each seat's record (by `slot`) holds the newest view at least
/// SPECTATE_DELAY_MS old and every view since.
#[derive(Default)]
struct DuosSpectate {
    records: [VecDeque<DuosSpectateFrame>; 4],
    watchers: Vec<DuosWatcher>,
    encoded: u64,
    next_seq: u64,
    next_id: u64,
    timer: Option<(Timer, i64)>,
    closed: bool,
    /// R2990002: each watching account's recent emote sends for `emote_gate_within`, kept per account for
    /// the actor's life, so a new socket starts where the last stopped.
    emote_sent_at: BTreeMap<String, Vec<i64>>,
}

/// R1107000: closes the watchers `spectate_let_go_finished` let go, with CLOSE_NORMAL, without the actor's
/// lock (each close handler takes it).
fn close_finished_watchers(watchers: Vec<DuosWatcher>) {
    for watcher in watchers {
        if watcher.socket.is_open() {
            watcher
                .socket
                .close(Some(CLOSE_NORMAL), Some(MATCH_OVER_CLOSE_REASON));
        }
    }
}

impl DuosActor {
    /// B50, R2881000: `profile_id`'s watcher socket on `seat`. A newer socket of the account replaces its
    /// older one (closed with `SEAT_TAKEN_CLOSE_CODE`, R7241000); SPECTATORS_PER_MATCH watchers (both seats
    /// counted) is `Full`; an AI team's seat or an actor going away is `Closed`. Hellos are answered
    /// (R1103000), emotes relayed under `name` (R2990000), other frames count against the malformed budget
    /// (R2609000).
    pub fn attach_watcher(
        &self,
        seat: DuosSeat,
        profile_id: &str,
        name: &str,
        socket: Socket,
    ) -> Result<(), WatchRefused> {
        let Some(home) = self.person(seat) else {
            return Err(WatchRefused::Closed);
        };
        // R2990001: the watcher's own hand, the same on every socket of the account.
        let hand = deal_spectator_emote_hand(&self.shared.row.seed, profile_id);
        let (id, replaced, done) = {
            let mut core = self.lock();
            if core.host.is_stopped() || core.spectate.closed {
                return Err(WatchRefused::Closed);
            }
            let replaced = make_room(&mut core.spectate.watchers, |watcher| {
                watcher.profile_id == profile_id
            })?;
            // Those already watching are sent what has come due first, so each record is down to the view
            // the newcomer starts from.
            self.spectate_flush(&mut core, now_ms());
            let done = self.spectate_let_go_finished(&mut core);
            let id = core.spectate.next_id;
            core.spectate.next_id += 1;
            core.spectate.watchers.push(DuosWatcher {
                id,
                profile_id: profile_id.to_string(),
                name: name.to_string(),
                home,
                socket: socket.clone(),
                sent: None,
                guard: SeatGuard::default(),
                emote_hand: hand.clone(),
            });
            (id, replaced, done)
        };

        let actor = Arc::downgrade(&self.shared);
        let heard = actor.clone();
        socket.attach(SocketHandlers {
            // B50: nothing a watcher sends reaches the reducer or a ping. R1103000: a hello is answered;
            // R2990000: an emote is relayed (none naming a pool id: `malformed`); R2609000: those and
            // anything else count against the malformed budget.
            message: Box::new(move |text: String| {
                let Some(shared) = heard.upgrade() else { return };
                let actor = DuosActor { shared };
                match parse_watch_frame(&text) {
                    WatchFrame::Hello => actor.answer_watcher_hello(id),
                    WatchFrame::Emote(emote) => actor.relay_spectator_emote(id, emote),
                    WatchFrame::Malformed(reason) => actor.note_watcher_junk(id, Some(&reason)),
                    WatchFrame::Junk => actor.note_watcher_junk(id, None),
                }
            }),
            close: Box::new(move || {
                if let Some(shared) = actor.upgrade() {
                    DuosActor { shared }.detach_watcher(id);
                }
            }),
        });
        let replacing = replaced.is_some();
        if let Some(previous) = replaced {
            // R7241000: the replaced watcher stops in `elsewhere` on this code instead of
            // reopening, as a replaced seat does (R3767000).
            previous
                .socket
                .close(Some(SEAT_TAKEN_CLOSE_CODE), Some(SEAT_TAKEN_CLOSE_REASON));
        }
        // R1107000: a watcher already in may just have had the finished game's last view.
        close_finished_watchers(done);
        // A socket that went before its handler was in has no close left to run.
        if !socket.is_open() {
            self.detach_watcher(id);
            return Ok(());
        }

        let mut core = self.lock();
        // R2990001: its emote hand, to it alone, before any view.
        socket.send(encode(&spectator_hand_message(&hand)));
        self.spectate_flush(&mut core, now_ms());
        if !replacing {
            self.push_watchers(&core);
        }
        tracing::info!(event = "duos.watcher.attached", matchId = %self.match_id_str(), seat = %seat, watchers = core.spectate.watchers.len());
        // R1107000: the newcomer's first view may be the finished game's last: then it goes at once.
        let done = self.spectate_let_go_finished(&mut core);
        drop(core);
        close_finished_watchers(done);
        Ok(())
    }

    pub fn watcher_count(&self) -> usize {
        self.lock().spectate.watchers.len()
    }

    /// R7676000: a dev's look at the person's seat `seat`, as a watcher of it is shown it at `now`.
    /// `None` for an AI team's seat and once the match can no longer be watched. It reads alone: it
    /// adds no watcher, sends nothing and arms nothing.
    pub fn dev_look(&self, seat: DuosSeat, now: i64) -> Option<DuosDevLook> {
        let index = self.person(seat)?;
        let core = self.lock();
        if core.host.is_stopped() || core.spectate.closed {
            return None;
        }
        let shown = core.spectate.records[index]
            .iter()
            .rev()
            .find(|record| record.shown_at + SPECTATE_DELAY_MS <= now)
            .and_then(|record| {
                let view = match &record.body {
                    DuosFrameBody::View(view) => serde_json::to_value(view.as_ref()).ok()?,
                    DuosFrameBody::Encoded(text) => {
                        serde_json::from_str::<Value>(text).ok()?.get("view")?.clone()
                    }
                };
                Some((record.shown_at, view))
            });
        Some(DuosDevLook {
            finished: core.host.is_finished(),
            shown,
        })
    }

    /// For the server's tests (`crates/server/tests/`): frames encoded for a watcher.
    pub fn spectate_frames_encoded(&self) -> u64 {
        self.lock().spectate.encoded
    }

    /// B50, B46: revokes the watchers for which `revoked(watcher's account, its friend's, the friend's
    /// teammate's)` holds (unfriended, blocked, deleted), sending forbidden and closing with R148's 4403;
    /// updates every person's count (B51). Returns how many.
    pub fn revoke_watchers(&self, revoked: &dyn Fn(&str, &str, &str) -> bool) -> usize {
        let gone: Vec<DuosWatcher> = {
            let mut core = self.lock();
            let row = &self.shared.row;
            let (gone, kept): (Vec<DuosWatcher>, Vec<DuosWatcher>) =
                std::mem::take(&mut core.spectate.watchers)
                    .into_iter()
                    .partition(|watcher| {
                        let seat = DUOS_SEATS[watcher.home];
                        revoked(
                            &watcher.profile_id,
                            row.profile_at(seat),
                            row.profile_at(seat.teammate()),
                        )
                    });
            core.spectate.watchers = kept;
            if !gone.is_empty() && !core.host.is_stopped() {
                tracing::info!(event = "duos.watcher.revoked", matchId = %self.match_id_str(), revoked = gone.len(), watchers = core.spectate.watchers.len());
                self.push_watchers(&core);
            }
            gone
        };
        refuse_watchers(gone.iter().map(|watcher| &watcher.socket));
        gone.len()
    }

    /// R1103000: a watcher's later hello is answered with its last view again (R1441's probe); none if no
    /// view was sent. R2609000: at most once per `WATCH_HELLO_INTERVAL_MS`.
    fn answer_watcher_hello(&self, id: u64) {
        let mut core = self.lock();
        if core.host.is_stopped() || core.spectate.closed {
            return;
        }
        let DuosSpectate {
            records,
            watchers,
            encoded,
            ..
        } = &mut core.spectate;
        let Some(watcher) = watchers.iter_mut().find(|watcher| watcher.id == id) else {
            return;
        };
        let Some(record) = records[watcher.home]
            .iter_mut()
            .find(|record| watcher.sent == Some(record.seq))
        else {
            return;
        };
        // R2609000: the watcher's id is its one generation (R2686000 gives a seat's socket the same gate).
        if !watcher.guard.hello_answer_allowed(id, now_ms()) {
            return;
        }
        watcher.socket.send(record.text(encoded));
    }

    /// R2609000: a watcher frame that is neither hello nor emote counts against its own
    /// `MALFORMED_FRAMES_PER_WINDOW`, as a seat's does (R835002); so does an emote naming no pool id
    /// (R2990000), answered `malformed` with `answer` first. Past the budget: closed with 1008 (B51).
    fn note_watcher_junk(&self, id: u64, answer: Option<&str>) {
        let socket = {
            let mut core = self.lock();
            if core.host.is_stopped() || core.spectate.closed {
                return;
            }
            let Some(watcher) = core.spectate.watchers.iter_mut().find(|watcher| watcher.id == id) else {
                return;
            };
            let over = watcher.guard.note_malformed(now_ms());
            if let Some(reason) = answer {
                watcher
                    .socket
                    .send(encode(&error_message(SocketErrorCode::Malformed, reason, None)));
            }
            if !over {
                return;
            }
            watcher.socket.clone()
        };
        tracing::warn!(event = "duos.watcher.flooded", matchId = %self.match_id_str());
        // The close calls `detach_watcher` back, which takes the actor's lock.
        socket.close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
    }

    /// R2990000: watcher `id`'s emote, as a 1v1 watcher's (`MatchActor::relay_spectator_emote`): one its
    /// hand does not hold (R2990001) or past its limit (R2990002) is dropped silently; one let through goes
    /// out live as `spectatorEmote` to every person and other watcher, never its sender, and (R2990003) to
    /// none that blocks or is blocked by it. Never queued: no reducer, log or hash sees it.
    fn relay_spectator_emote(&self, id: u64, emote: EmoteId) {
        let (sender_id, frame, recipients) = {
            let mut core = self.lock();
            if core.host.is_stopped() || core.spectate.closed {
                return;
            }
            let Some(watcher) = core.spectate.watchers.iter().find(|watcher| watcher.id == id) else {
                return;
            };
            if !hand_holds(&watcher.emote_hand, emote) {
                tracing::warn!(event = "duos.spectator_emote.outside_hand", matchId = %self.match_id_str(), emote = %emote);
                return;
            }
            let sender_id = watcher.profile_id.clone();
            let frame = encode(&spectator_emote_message(&watcher.name, emote));
            if !spectator_emote_allowed(&mut core.spectate.emote_sent_at, &sender_id, now_ms()) {
                return;
            }
            let people = self
                .shared
                .row
                .people()
                .into_iter()
                .filter_map(|(seat, profile_id)| {
                    core.sockets[slot(seat)]
                        .as_ref()
                        .map(|socket| (profile_id.to_string(), socket.clone()))
                });
            let watchers = core
                .spectate
                .watchers
                .iter()
                .filter(|other| other.id != id)
                .map(|other| (other.profile_id.clone(), other.socket.clone()));
            let recipients: Vec<(String, Socket)> = people.chain(watchers).collect();
            (sender_id, frame, recipients)
        };
        tokio::spawn(send_spectator_emote(
            self.shared.app.clone(),
            sender_id,
            recipients,
            frame,
        ));
    }

    fn detach_watcher(&self, id: u64) {
        let mut core = self.lock();
        let before = core.spectate.watchers.len();
        core.spectate.watchers.retain(|watcher| watcher.id != id);
        if core.spectate.watchers.len() == before || core.host.is_stopped() {
            return;
        }
        tracing::info!(event = "duos.watcher.detached", matchId = %self.match_id_str(), watchers = core.spectate.watchers.len());
        self.push_watchers(&core);
    }

    fn push_watchers(&self, core: &Core) {
        let frame = watchers_frame(core.spectate.watchers.len());
        for index in 0..core.sockets.len() {
            self.send_text_to_seat(core, index, &frame);
        }
    }

    /// B51: the watcher count, 0 included, to the person at `DUOS_SEATS[index]`: what its socket missed.
    fn push_watchers_to(&self, core: &Core, index: usize) {
        let count = core.spectate.watchers.len();
        self.send_text_to_seat(core, index, &watchers_frame(count));
    }

    fn send_text_to_seat(&self, core: &Core, index: usize, text: &str) {
        if let Some(socket) = &core.sockets[index]
            && socket.is_open()
        {
            socket.send(text);
        }
    }

    /// B50: records each person's seat's view as it stands, with the clock as shown, and sends what has
    /// come due. `pushed` holds the views the machine just sent; a view is built only for a person sent none.
    fn spectate_record_in(&self, core: &mut Core, pushed: Vec<(DuosSeat, Box<DuosView>)>) {
        if core.spectate.closed {
            return;
        }
        let now = now_ms();
        let mut pushed = pushed;
        for &seat in self.shared.row.team_b().people() {
            let index = slot(seat);
            let view = match pushed.iter().position(|(sent, _)| *sent == seat) {
                Some(at) => pushed.swap_remove(at).1,
                None => Box::new(self.seat_view(core, seat)),
            };
            let seq = core.spectate.next_seq;
            core.spectate.next_seq += 1;
            core.spectate.records[index].push_back(DuosSpectateFrame {
                seq,
                shown_at: now,
                body: DuosFrameBody::View(view),
            });
        }
        self.spectate_flush(core, now);
    }

    /// Sends each watcher, oldest first, every due view of its friend's seat it lacks; drops views older
    /// than each record's newest due one, and arms the wait for the next.
    fn spectate_flush(&self, core: &mut Core, now: i64) {
        let DuosSpectate {
            records,
            watchers,
            encoded,
            timer,
            closed,
            ..
        } = &mut core.spectate;
        if *closed {
            return;
        }
        for watcher in watchers.iter_mut() {
            for record in records[watcher.home].iter_mut() {
                if record.shown_at + SPECTATE_DELAY_MS > now {
                    break;
                }
                if watcher.sent.is_some_and(|sent| record.seq <= sent) {
                    continue;
                }
                watcher.socket.send(record.text(encoded));
                watcher.sent = Some(record.seq);
            }
        }
        for record in records.iter_mut() {
            while record
                .get(1)
                .is_some_and(|next| next.shown_at + SPECTATE_DELAY_MS <= now)
            {
                record.pop_front();
            }
        }

        let next_due = watchers
            .iter()
            .filter_map(|watcher| {
                records[watcher.home]
                    .iter()
                    .map(|record| record.shown_at + SPECTATE_DELAY_MS)
                    .find(|due| *due > now)
            })
            .min();
        if timer.as_ref().map(|(_, due)| *due) == next_due {
            return;
        }
        if let Some((armed, _)) = timer.take() {
            armed.cancel();
        }
        let Some(due) = next_due else { return };
        let actor = Arc::downgrade(&self.shared);
        let armed = after(due - now, move |id| {
            let Some(shared) = actor.upgrade() else { return };
            let actor = DuosActor { shared };
            let mut core = actor.lock();
            if core.spectate.timer.as_ref().map(|(armed, _)| armed.id()) != Some(id) {
                return;
            }
            if let Some((armed, _)) = core.spectate.timer.take() {
                armed.fired();
            }
            actor.spectate_flush(&mut core, now_ms());
            let done = actor.spectate_let_go_finished(&mut core);
            drop(core);
            close_finished_watchers(done);
        });
        *timer = Some((armed, due));
    }

    /// R1107000, B51: removes the watchers sent the view showing a finished game's result and tells every
    /// person the count. Returns them for `close_finished_watchers`; called after each `spectate_flush`
    /// that can send it. A game ended with no result (R1253000's draw) is let go by `halt` instead.
    #[must_use]
    fn spectate_let_go_finished(&self, core: &mut Core) -> Vec<DuosWatcher> {
        if !core.host.is_finished() || core.host.game().result.is_none() || core.spectate.closed {
            return Vec::new();
        }
        let records = &core.spectate.records;
        let (done, kept): (Vec<DuosWatcher>, Vec<DuosWatcher>) = std::mem::take(&mut core.spectate.watchers)
            .into_iter()
            .partition(|watcher| {
                records[watcher.home]
                    .back()
                    .is_some_and(|last| watcher.sent == Some(last.seq))
            });
        core.spectate.watchers = kept;
        if !done.is_empty() && !core.host.is_stopped() {
            tracing::info!(event = "duos.watcher.finished", matchId = %self.match_id_str(), finished = done.len(), watchers = core.spectate.watchers.len());
            self.push_watchers(core);
        }
        done
    }

    /// The actor stops: every watcher's socket closes with `code` and `reason`, the wait is canceled.
    fn spectate_close(&self, code: u16, reason: &str) {
        let watchers = {
            let mut core = self.lock();
            let spectate = &mut core.spectate;
            spectate.closed = true;
            if let Some((armed, _)) = spectate.timer.take() {
                armed.cancel();
            }
            spectate.records = Default::default();
            std::mem::take(&mut spectate.watchers)
        };
        for watcher in watchers {
            if watcher.socket.is_open() {
                watcher.socket.close(Some(code), Some(reason));
            }
        }
    }
}
