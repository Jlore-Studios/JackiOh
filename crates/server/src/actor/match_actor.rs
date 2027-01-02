//! One actor per match (SPEC §9.2, §9.3, §9.5): a socket per player, what the match host's machine asks of
//! it, and every resolved action appended to the log. It decides no rule and owns no clock:
//! `jackioh_shared::host` decides which clock runs and what an expiry becomes (R79; R268's mulligan clock),
//! what a disconnect and a reconnect do (§9.5, R744), what a rematch offer meets (R672), what an aim may show
//! (R738) and the order views are sent in. The actor feeds the machine its events and does what it answers:
//! a tokio timer, a socket send, a store write.
//! The rules are `actor::engine`'s (SURFACE §11.3) under the match's pinned catalog (R388, R767000); a
//! refusal is relayed verbatim. Every clock expiry is a server action on a client's path, since "(seed, log)
//! reconstructs any match" (§9.3). A socket is only sent `view_for` its player (§9.1, §10.8). R1452, R639000:
//! a ladder bot's seat has no socket; the machine asks for its moves and paces them, and the actor only runs
//! the AI's search when asked.
//! Every task runs on one serialized queue, so two `reduce` calls or log appends never interleave; a
//! panicking `reduce` is caught (R1253000). The lock is never held across an `.await` nor while a socket is
//! closed (a close calls back into the actor).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use indexmap::IndexMap;
use tokio::sync::{mpsc, oneshot};

use jackioh_engine::config::JLARDS_COMPLEXITY_DEFAULT;
use jackioh_engine::jlards::JlardsSetup;
use jackioh_engine::{
    Action, ActionBody, EmoteId, GameOverReason, PLAYER_IDS, PerPlayer, Pilot, PlayerId, PlayerView,
    PortraitId, Winner, deal_emote_hand, emote_gate, hand_holds, picked_emote_hand, portrait_or_default,
};
use jackioh_shared::bot_conduct::GameEnding;
use jackioh_shared::bots::decide::BotChoice;
use jackioh_shared::host::bot::BotSeat;
use jackioh_shared::host::post_game::{PostGameFrame, RematchMode};
use jackioh_shared::host::timer::{TimerCommand, TimerKey};
use jackioh_shared::host::{
    ActionAnswer, ActionBy, DecideRequest, DuelEvent, DuelHost, DuelOutput, DuelSetup, GreetingPart,
    HostNote, LetGo, RecordRequest, SeatMessage,
};
use jackioh_shared::series::{SeriesRow, project_series_when};
use serde::Serialize;

use crate::actor::checkpoint::{CheckpointBody, checkpoint_row};
use crate::actor::clock::{Timer, after};
use crate::actor::contracts::{
    ActorDeps, RecordResultInput, SocketHandlers, TerminalOutcome, VoidMatchInput, one_tx,
};
use crate::actor::engine::{self, CreateGameArgs, EngineState, LastBoards, MatchSnapshot, Pinned};
use crate::actor::guard::{CLOSE_POLICY_VIOLATED, SeatGuard, alert_unusual_rejections};
use crate::actor::protocol::{
    ClientMessage, MATCH_VOIDED_CLOSE_REASON, SERVER_NONCE_PREFIX, ServerMessage, SocketErrorCode,
    ack_message, aim_relay_message, answer_frame, automated_of, card_loadouts_message,
    choice_hover_relay_message, clock_message, emote_relay_message, encode, error_message, legal_message,
    loadouts_message, parse_client_message, pilots_of, portraits_message, prompt_for_opponent,
    prompt_for_you, view_message,
};
use crate::actor::telemetry::{self, Recorder};
use crate::actor::ws_server::Socket;
use crate::api::rematch::{RematchStakes, offer_for_bot, rematch_seen};
use crate::api::results::seats_of;
use crate::app::now_ms;
use crate::bot_api::seat::{BotConduct, ConductKind, SeatDriver};
use crate::bot_api::store::BotConductRow;
use crate::bug_reports::{Finding, FoundIn, RefusedRow};
use crate::config::{
    MATCH_CHECKPOINT_MIN_ACTIONS, MATCH_OVER_CLOSE_CODE, MATCH_RECORD_RESULT_ATTEMPTS,
    MATCH_RECORD_RESULT_BACKOFF_MS, MATCH_VOIDED_CLOSE_CODE, POST_GAME_FRAME_VERSION, SEAT_TAKEN_CLOSE_CODE,
    SEAT_TAKEN_CLOSE_REASON,
};
use crate::db::store::{
    BotRow, MatchActionRow, MatchClocks, MatchRow, MatchSeat, MatchStatus, PlayTelemetry, QueueMode,
    StoreError,
};
use crate::economy::rewards::GameEconomy;
use crate::loadout::{Loadout, cards_due, shown_defs};
use crate::ranked::ladder::RankTier;

const PLAYERS: [PlayerId; 2] = PLAYER_IDS;

/// R639000: a bot home's rematch answer on its way, dropped when the sending task ends.
struct Replying {
    actor: Weak<Shared>,
    home: PlayerId,
}

impl Drop for Replying {
    fn drop(&mut self) {
        if let Some(shared) = self.actor.upgrade() {
            let actor = MatchActor { shared };
            let mut core = actor.lock();
            let outputs = actor.step_in(&mut core, DuelEvent::RematchSent { home: self.home });
            actor.exec_now(&mut core, outputs);
        }
    }
}

pub struct MatchActorInput {
    pub match_row: MatchRow,
    pub state: EngineState,
    pub log: Vec<MatchActionRow>,
    /// R679: called once, synchronously, when a Glitch voids the match, before the store forgets it.
    pub on_voided: Option<Box<dyn Fn() + Send + Sync>>,
    pub telemetry: Option<Recorder>,
    pub bots: PerPlayer<Option<BotRow>>,
    pub bot_moved_turn: PerPlayer<Option<i32>>,
    pub series_game: bool,
    pub mode: Option<QueueMode>,
    pub pinned: Pinned,
    pub dealt_cards: BTreeMap<String, (PlayerId, String)>,
}

/// R417, R678: the boards a match was created with.
pub fn last_boards_of(match_row: &MatchRow) -> (Option<LastBoards>, Option<LastBoards>) {
    (match_row.last_boards.clone(), match_row.glitch_boards.clone())
}

/// What a stored 1v1 match was created with. One place, so a setup field added later reaches its start, every
/// fold and the export together. `dealt` is the seats All Random dealt (R258, R433).
pub fn setup_of(match_row: &MatchRow, dealt: Option<Vec<PlayerId>>) -> CreateGameArgs {
    let (last_boards, glitch_boards) = last_boards_of(match_row);
    CreateGameArgs {
        // R10375001, R10807001: the edition and the level a Jlore Jlards match froze.
        jlards: match_row.jlards_edition.map(|edition| JlardsSetup {
            edition,
            complexity: match_row.jlards_complexity.unwrap_or(JLARDS_COMPLEXITY_DEFAULT),
        }),
        ..engine::create_game_args(
            &match_row.seed,
            &match_row.decks,
            last_boards,
            glitch_boards,
            dealt,
            match_row.win_rates.clone(),
            match_row.format,
        )
    }
}

pub fn opening_state(pinned: Pinned, match_row: &MatchRow, dealt: Option<Vec<PlayerId>>) -> EngineState {
    engine::fold(pinned, &engine::fold_args(setup_of(match_row, dealt), Vec::new())).state
}

enum Task {
    Arm,
    Hello {
        home: PlayerId,
        /// R835001: the socket generation that sent it, so an older socket's Hello is never taken for the
        /// newer one's.
        generation: u64,
    },
    Action {
        home: PlayerId,
        nonce: String,
        body: ActionBody,
    },
    /// MD-D29, R1127: an emote that passed the rate gate, minted as an `Emote` action when it runs.
    Emote {
        home: PlayerId,
        emote: EmoteId,
    },
    Submit {
        player: PlayerId,
        nonce: String,
        body: ActionBody,
        reply: oneshot::Sender<ServerMessage>,
    },
    Timer {
        key: TimerKey,
        id: u32,
    },
    Disconnect {
        home: PlayerId,
    },
    Attach {
        home: PlayerId,
    },
    Idle(oneshot::Sender<()>),
    /// #4224: a checkpoint after the log's newest row. `Some` is the restart drain's; `None` is periodic.
    Checkpoint(Option<oneshot::Sender<()>>),
    /// R1452: a bot home's move, decided when the log's next seq was `version`, in turn `turn`.
    Decided {
        home: PlayerId,
        version: i64,
        turn: i32,
        choice: BotChoice,
    },
}

impl Task {
    fn what(&self) -> String {
        match self {
            Task::Arm => "arm".to_string(),
            Task::Hello { .. } => "hello".to_string(),
            Task::Action { body, .. } | Task::Submit { body, .. } => format!("action:{}", body.action_type()),
            Task::Emote { .. } => "emote".to_string(),
            Task::Timer { key, .. } => format!("timer:{}", timer_name(*key)),
            Task::Disconnect { .. } => "disconnect".to_string(),
            Task::Attach { .. } => "attach".to_string(),
            Task::Idle(_) => "idle".to_string(),
            Task::Checkpoint(_) => "checkpoint".to_string(),
            Task::Decided { .. } => "bot-move".to_string(),
        }
    }
}

fn timer_name(key: TimerKey) -> &'static str {
    match key {
        TimerKey::Turn => "turn",
        TimerKey::Prompt => "prompt",
        TimerKey::Mulligan => "mulligan",
        TimerKey::Sequence => "sequence",
        TimerKey::Ceiling => "ceiling",
        TimerKey::Grace { .. } => "grace",
        TimerKey::Aim { .. } => "aim",
        TimerKey::Hover { .. } => "hover",
        TimerKey::BotOffer { .. } => "bot-offer",
        TimerKey::BotReply { .. } => "bot-reply",
        TimerKey::BotRetry => "bot-retry",
        TimerKey::BotMove { .. } => "bot-move",
        TimerKey::BotAim { .. } => "bot-aim",
        TimerKey::BotEmote { .. } => "bot-emote",
        TimerKey::BotLongTurn { .. } => "bot-long-turn",
        TimerKey::BotLeaves { .. } => "bot-leaves",
        TimerKey::BotPace { .. } => "bot-pace",
        _ => "duos",
    }
}

/// Whether a timer's firing is a task on the queue (the clocks', and a bot's move, which act on the
/// match) or answered at once (the relays', and the bots' aim, emotes and offers, which never touch the
/// log).
fn queued_timer(key: TimerKey) -> bool {
    matches!(
        key,
        TimerKey::Turn
            | TimerKey::Prompt
            | TimerKey::Mulligan
            | TimerKey::Sequence
            | TimerKey::Ceiling
            | TimerKey::Grace { .. }
            | TimerKey::BotMove { .. }
            // R7859003: applies a held action.
            | TimerKey::BotPace { .. }
    )
}

/// The actor's in-memory state (§9.2): the machine's, plus sockets, guards, emote relay and watchers.
struct Core {
    host: DuelHost,
    timers: IndexMap<TimerKey, (u32, Timer)>,
    sockets: PerPlayer<Option<Socket>>,
    /// R137, R835000, R835002, R2686000: abuse guard per home seat.
    guards: PerPlayer<SeatGuard>,
    hello_pending: PerPlayer<Option<u64>>,
    /// R835001: bumped on every `attach`, keying `hello_pending` so a reattach's Hello is not swallowed.
    socket_generation: PerPlayer<u64>,
    /// R3694000: the close `halt_with` gave its sockets; a socket handed to the stopped actor gets it.
    halted_with: Option<(u16, &'static str)>,
    emote_history: PerPlayer<Vec<i64>>,
    /// R1351000: mutes emotes if either blocks the other; never cleared.
    emotes_blocked: bool,
    jlore_capped: PerPlayer<bool>,
    economy: PerPlayer<Option<GameEconomy>>,
    telemetry: Recorder,
    tiers: Option<PerPlayer<RankTier>>,
    spectate: Spectate,
    card_picks_sent: PerPlayer<BTreeSet<(PlayerId, String)>>,
    /// R3213000: the newest series `version` the seats were sent, so an older read never follows it.
    series_told: Option<i64>,
    /// R6023000: the newest logged action's `at`, or the match's start.
    last_action_at: i64,
    /// R7859004: by home, the token whose socket last took the seat (kept after it goes).
    drivers: PerPlayer<Option<String>>,
    /// R7859005: each bot seat's conduct, by home and driving token, written with the result.
    conduct: IndexMap<(PlayerId, String), BotConduct>,
}

struct Shared {
    deps: ActorDeps,
    match_row: MatchRow,
    seats: (MatchSeat, MatchSeat),
    portraits: (PortraitId, PortraitId),
    /// R1834002: both seats' loadouts by engine seat, as the row froze them.
    loadouts: (Loadout, Loadout),
    dealt_cards: BTreeMap<String, (PlayerId, String)>,
    /// R1341, R1342: each account's emote hand by home seat, the one its loadout froze (R10041000) or one
    /// dealt from the match seed (same after a restart, reconnect or swap, R677).
    emote_hands: PerPlayer<Vec<EmoteId>>,
    inbox: mpsc::UnboundedSender<Task>,
    on_voided: Option<Box<dyn Fn() + Send + Sync>>,
    bots: PerPlayer<Option<BotRow>>,
    pinned: Pinned,
    /// R641000, R3213000: a Conquest series game, sent its series' view, not a rematch status.
    series_game: bool,
    /// R1372, R3213000: the mode a rematch plays.
    rematch_mode: RematchMode,
    core: Mutex<Core>,
}

#[derive(Clone)]
pub struct MatchActor {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for MatchActor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatchActor")
            .field("match_id", &self.shared.match_row.id)
            .finish()
    }
}

/// R677: the seat the account that began in `home` plays now (and the reverse); a swap is its own inverse.
fn playing(core: &Core, home: PlayerId) -> PlayerId {
    core.host.playing(home)
}

/// R7860000, R7860016: how `outcome` ended for engine seat `seat`. Only its own concede or disconnect is
/// more than a loss.
fn ending_for(outcome: &TerminalOutcome, seat: PlayerId) -> GameEnding {
    if outcome.winner == Winner::Draw {
        return GameEnding::Draw;
    }
    if outcome.winner == Winner::from(seat) {
        return GameEnding::Win;
    }
    match outcome.reason {
        GameOverReason::Concede => GameEnding::Concede,
        GameOverReason::Disconnect => GameEnding::Abandon,
        _ => GameEnding::Loss,
    }
}

/// What the machine is told of the ladder bot at a home seat (R1452). Bots pass for people (`hidden`)
/// (R639000, R645).
fn bot_seat_for(bot: Option<&BotRow>) -> Option<BotSeat> {
    bot.map(|bot| BotSeat {
        strength: u32::try_from(bot.strength).unwrap_or(u32::MAX),
        speed: bot.speed,
        persona: bot.persona,
        hidden: true,
    })
}

fn answer_message(nonce: &str, answer: ActionAnswer) -> ServerMessage {
    answer_frame(nonce, answer, ack_message, error_message)
}

fn panic_message(error: tokio::task::JoinError) -> String {
    if !error.is_panic() {
        return error.to_string();
    }
    jackioh_ai::panic_message(&*error.into_panic())
}

async fn run_queue(shared: Weak<Shared>, mut inbox: mpsc::UnboundedReceiver<Task>) {
    while let Some(task) = inbox.recv().await {
        let Some(strong) = shared.upgrade() else { break };
        let actor = MatchActor { shared: strong };
        let match_id = actor.shared.match_row.id.clone();
        let what = task.what();
        if let Err(error) = tokio::spawn(async move { actor.run(task).await }).await {
            tracing::error!(event = "match.task.threw", matchId = %match_id, what = %what, message = %panic_message(error));
        }
    }
}

pub fn create_match_actor(deps: ActorDeps, input: MatchActorInput) -> MatchActor {
    let MatchActorInput {
        match_row,
        state,
        log,
        on_voided,
        telemetry,
        bots,
        bot_moved_turn,
        series_game,
        mode,
        pinned,
        dealt_cards,
    } = input;
    let seats = seats_of(&match_row);

    let next_seq = log.iter().fold(0, |highest, row| highest.max(row.seq)) + 1;
    let last_action_at = log.iter().map(|row| row.at).max().unwrap_or(match_row.created_at);
    let acked: Vec<(String, PlayerId, i64)> = log
        .iter()
        .map(|row| (row.action.nonce.clone(), row.action.player_id, row.seq))
        .collect();

    let portraits = match_row
        .portraits
        .unwrap_or((portrait_or_default(None), portrait_or_default(None)));
    let loadouts = match_row
        .loadouts
        .clone()
        .unwrap_or_else(|| (Loadout::defaults(), Loadout::defaults()));
    // R10041000: the hand the row froze, else (none picked, or a row from before) R1341's deal.
    let hand_of = |home: PlayerId, loadout: &Loadout| {
        picked_emote_hand(loadout.emotes.iter().map(String::as_str))
            .unwrap_or_else(|| deal_emote_hand(&match_row.seed, home))
    };
    let emote_hands = PerPlayer::new(
        hand_of(PlayerId::P1, &loadouts.0),
        hand_of(PlayerId::P2, &loadouts.1),
    );
    let opening = engine::snapshot(&state);
    let telemetry =
        telemetry.unwrap_or_else(|| Recorder::new(pinned, &match_row.id, match_row.created_at, &opening));
    let setup = DuelSetup {
        match_id: match_row.id.clone(),
        seed: match_row.seed.clone(),
        created_at: match_row.created_at,
        game: state,
        series_game,
        finished: matches!(match_row.status, MatchStatus::Finished),
        next_seq,
        acked,
        clocks: match_row.clocks.clone(),
        bots: PerPlayer::new(bot_seat_for(bots.p1.as_ref()), bot_seat_for(bots.p2.as_ref())),
        bot_moved_turn,
        // R7859002: homes are the loadouts' seats.
        automated: automated_of(&loadouts),
    };
    // R79: the turn clock runs when the match opens, and the ceiling from its start; both armed
    // synchronously, the queued task persists the clocks and resolves a finished match.
    let (host, opening_outputs) = engine::run_pinned(pinned, || DuelHost::new(setup, now_ms()));

    let core = Core {
        host,
        timers: IndexMap::new(),
        sockets: PerPlayer::new(None, None),
        guards: {
            let guard = || SeatGuard::of(crate::jlards::actions_per_second(mode));
            PerPlayer::new(guard(), guard())
        },
        hello_pending: PerPlayer::new(None, None),
        socket_generation: PerPlayer::new(0, 0),
        halted_with: None,
        emote_history: PerPlayer::new(Vec::new(), Vec::new()),
        emotes_blocked: false,
        jlore_capped: PerPlayer::new(false, false),
        economy: PerPlayer::new(None, None),
        telemetry,
        tiers: None,
        spectate: Spectate::new(),
        card_picks_sent: PerPlayer::new(BTreeSet::new(), BTreeSet::new()),
        series_told: None,
        last_action_at,
        drivers: PerPlayer::new(None, None),
        conduct: IndexMap::new(),
    };

    let (inbox, inbox_rx) = mpsc::unbounded_channel();

    let shared = Arc::new(Shared {
        deps,
        match_row,
        seats,
        portraits,
        loadouts,
        dealt_cards,
        emote_hands,
        inbox,
        on_voided,
        bots,
        pinned,
        series_game,
        rematch_mode: match mode {
            Some(QueueMode::Random) => RematchMode::Random,
            Some(QueueMode::Jlards) => RematchMode::Jlards,
            Some(QueueMode::Bo1 | QueueMode::Bo3) | None => RematchMode::Bo1,
        },
        core: Mutex::new(core),
    });
    let actor = MatchActor { shared };
    {
        let mut core = actor.lock();
        actor.exec_now(&mut core, opening_outputs);
    }
    actor.spectate_record();
    actor.enqueue(Task::Arm);
    tokio::spawn(run_queue(Arc::downgrade(&actor.shared), inbox_rx));
    actor
}

impl MatchActor {
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.shared.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn match_id_str(&self) -> &str {
        &self.shared.match_row.id
    }

    fn enqueue(&self, task: Task) {
        if self.shared.inbox.send(task).is_err() {
            tracing::warn!(event = "match.queue.closed", matchId = %self.match_id_str());
        }
    }

    async fn run(&self, task: Task) {
        match task {
            Task::Arm => self.on_arm().await,
            Task::Hello { home, generation } => {
                // §9.5: "Reconnect gets a fresh full view, never a log replay." R835001: the flag is cleared
                // only for the generation that set it.
                {
                    let mut core = self.lock();
                    if core.hello_pending[home] == Some(generation) {
                        core.hello_pending[home] = None;
                    }
                }
                self.drive(DuelEvent::Hello { home }).await;
            }
            Task::Action { home, nonce, body } => {
                // R677: the seat is the one the account plays when the action runs; the reply goes to the
                // sender.
                let answers = self
                    .drive(DuelEvent::Action {
                        by: ActionBy::Home { home },
                        nonce: nonce.clone(),
                        body,
                    })
                    .await;
                let mut core = self.lock();
                let reply = match answers.into_iter().find(|(answered, _)| *answered == nonce) {
                    Some((nonce, answer)) => {
                        // R7859005.
                        if answer == ActionAnswer::Paced {
                            self.note_conduct(&mut core, home, ConductKind::TooFast);
                        }
                        Some(answer_message(&nonce, answer))
                    }
                    // R7859003: held until its gap is out; answered when it is applied.
                    None if core.host.held_nonce(home) == Some(nonce.as_str()) => None,
                    None => Some(answer_message(&nonce, ActionAnswer::NotRecorded)),
                };
                if let Some(reply) = reply {
                    self.send_to_home(&core, home, &reply);
                }
            }
            Task::Submit {
                player,
                nonce,
                body,
                reply,
            } => {
                let answer = self
                    .answer_action(ActionBy::Seat { seat: player }, nonce, body)
                    .await;
                let _ = reply.send(answer);
            }
            Task::Emote { home, emote } => {
                // MD-D29, R1127: an `Emote` action is minted only if a card hears it (R643).
                self.drive(DuelEvent::Emote { home, emote }).await;
            }
            Task::Timer { key, id } => {
                let held = {
                    // The reporting timer is spent; a newer one under the same key is not.
                    let mut core = self.lock();
                    if core.timers.get(&key).is_some_and(|(held, _)| *held == id) {
                        core.timers.shift_remove(&key);
                    }
                    // R7859003: the held action's answer goes to its sender (a held emote's to no one).
                    match key {
                        TimerKey::BotPace { player: home } => core
                            .host
                            .held_nonce(home)
                            .filter(|nonce| !nonce.starts_with(SERVER_NONCE_PREFIX))
                            .map(|nonce| (home, nonce.to_string())),
                        _ => None,
                    }
                };
                let answers = self.drive(DuelEvent::TimerFired { key, id }).await;
                if let Some((home, nonce)) = held
                    && let Some((nonce, answer)) =
                        answers.into_iter().find(|(answered, _)| *answered == nonce)
                {
                    let core = self.lock();
                    self.send_to_home(&core, home, &answer_message(&nonce, answer));
                }
            }
            Task::Disconnect { home } => {
                self.drive(DuelEvent::Disconnected { home }).await;
            }
            Task::Attach { home } => {
                self.drive(DuelEvent::Attached { home }).await;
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
            Task::Decided {
                home,
                version,
                turn,
                choice,
            } => {
                self.drive(DuelEvent::Decided {
                    home,
                    version,
                    turn,
                    choice,
                })
                .await;
            }
        }
    }

    /// Arms the machine (R79): the actor's opening reads, clocks brought up to date, the opening driven.
    async fn on_arm(&self) {
        let (snapshot, was_finished) = {
            let core = self.lock();
            (engine::snapshot(core.host.game()), core.host.is_finished())
        };
        // R1351000: a block either way mutes their emotes; a later one arrives via `mute_emotes_between`.
        let (first, second) = &self.shared.match_row.players;
        match one_tx!(self.shared.deps.db, Some(first), |t| t
            .blocks_between(first, second)
            .await?)
        {
            Ok(true) => {
                self.lock().emotes_blocked = true;
                self.drive(DuelEvent::EmotesMuted).await;
            }
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(event = "match.emote.blocks_failed", matchId = %self.match_id_str(), message = %error);
            }
        }
        if !was_finished {
            let tiers = telemetry::ladder_tiers_or_none(
                &self.shared.deps,
                &self.shared.match_row.id,
                &self.shared.match_row.players,
            )
            .await;
            self.lock().tiers = tiers;
        }
        self.drive(DuelEvent::Arm).await;
        // R1483000: an actor rebuilt on a finished match learns what the cap held back from the ledger.
        if snapshot.result.is_some() && was_finished {
            self.load_jlore_caps(false).await;
        }
    }

    fn step_in(&self, core: &mut Core, event: DuelEvent) -> Vec<DuelOutput> {
        let now = now_ms();
        engine::run_pinned(self.shared.pinned, || core.host.step(event, now))
    }

    /// Feeds the machine one event and carries out its answer in order. Returns answers by nonce.
    async fn drive(&self, event: DuelEvent) -> Vec<(String, ActionAnswer)> {
        let outputs = {
            let mut core = self.lock();
            self.step_in(&mut core, event)
        };
        let mut answers = Vec::new();
        self.exec(outputs, &mut answers).await;
        answers
    }

    /// One action for a seat through the machine (§9.3).
    async fn answer_action(&self, by: ActionBy, nonce: String, body: ActionBody) -> ServerMessage {
        let answers = self
            .drive(DuelEvent::Action {
                by,
                nonce: nonce.clone(),
                body,
            })
            .await;
        match answers.into_iter().find(|(answered, _)| *answered == nonce) {
            Some((nonce, answer)) => answer_message(&nonce, answer),
            None => answer_message(&nonce, ActionAnswer::NotRecorded),
        }
    }

    async fn exec(&self, outputs: Vec<DuelOutput>, answers: &mut Vec<(String, ActionAnswer)>) {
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

    /// Carries out `outputs` that need no await (those of a frame, a relay's timer, a socket's arrival),
    /// under the lock the caller holds.
    fn exec_now(&self, core: &mut Core, outputs: Vec<DuelOutput>) {
        let mut ignored = Vec::new();
        for output in outputs {
            if let Some(output) = self.run_sync(core, output, &mut ignored) {
                tracing::error!(event = "match.output.deferred", matchId = %self.match_id_str(), output = ?output);
            }
        }
    }

    fn run_sync(
        &self,
        core: &mut Core,
        output: DuelOutput,
        answers: &mut Vec<(String, ActionAnswer)>,
    ) -> Option<DuelOutput> {
        match output {
            DuelOutput::Send { home, message } => self.send_seat(core, home, message),
            DuelOutput::Timer { command } => self.apply_timer(core, command),
            DuelOutput::Answer { nonce, answer } => answers.push((nonce, answer)),
            DuelOutput::Greeting { home, part } => match part {
                // R1834003: the loadouts ride before the view, the card picks after it.
                GreetingPart::Before => {
                    core.card_picks_sent[home].clear();
                    self.send_to_home(core, home, &loadouts_message(&self.shared.loadouts));
                }
                // R642: portraits ride again on a reconnect, with the hand (R1342), then the rematch
                // status or series view (R3213000).
                GreetingPart::After => {
                    self.send_to_home(core, home, &self.portraits_for(home));
                    if self.shared.series_game {
                        self.read_series_for(home);
                    } else {
                        self.push_rematch(core, &[home]);
                    }
                }
                // Social (#939): B51's count, missed while away.
                GreetingPart::Watchers => self.push_watchers_to(core, home),
            },
            DuelOutput::Refused { home } => {
                // R7859005: a bot seat's refused action is counted for its token.
                self.note_conduct(core, home, ConductKind::Refused);
                // R835000: reducer refusals count toward the unusual-rejection alert; dedupes never do.
                if let Some((profile_id, rejected)) = self.note_rejection(core, home, now_ms()) {
                    alert_unusual_rejections(self.match_id_str(), &profile_id, rejected);
                }
            }
            DuelOutput::Panicked { action, seq, message } => {
                self.on_reduce_panicked(&action, seq, &message);
            }
            DuelOutput::Applied {
                before,
                action,
                seq,
                at,
                clock_left_ms,
                last_event,
            } => {
                // R1442: the move as it arrived, on the state it was made in.
                if let Some(before) = before {
                    self.note_applied(core, &before, &action);
                    core.telemetry
                        .on_action(&before, &action, seq, at, clock_left_ms, last_event);
                }
            }
            DuelOutput::SeatsSwapped { swapped } => {
                tracing::info!(event = "match.seats.swapped", matchId = %self.match_id_str(), swapped = swapped);
            }
            // The machine's bookkeeping; a bot's persona reads the change inside it (R645).
            DuelOutput::Changed { .. } => {}
            // R645: a bot's emote goes out as a person's does.
            DuelOutput::BotEmote { home, emote } => self.relay_emote(core, home, emote),
            DuelOutput::Pushed { snapshot, mut views } => {
                // R1442: a seat's think time runs from this push.
                core.telemetry.on_pushed(&snapshot, now_ms());
                // Social (#939): B50, sent SPECTATE_DELAY_MS on.
                self.spectate_record_in(core, &mut views);
            }
            DuelOutput::Decide { request } => self.spawn_bot(core, request),
            DuelOutput::OfferRematch { home, stakes, reply } => {
                self.spawn_rematch_offer(home, stakes, reply);
            }
            // R3213000: a bot's linger ended; the person opposite is told.
            DuelOutput::PresenceChanged => self.push_rematch(core, &PLAYERS),
            DuelOutput::Note { note } => {
                // R7859005: a bot seat's own clock running out (the ceiling is no seat's).
                if let HostNote::ClockExpired { kind, player } = &note
                    && kind != "ceiling"
                {
                    let home = playing(core, *player);
                    self.note_conduct(core, home, ConductKind::Expired);
                    // R7860000: the turn clock ended its turn.
                    if kind == "turn"
                        && let Some(token_id) = core.drivers[home].clone()
                    {
                        core.conduct
                            .entry((home, token_id))
                            .or_default()
                            .note_clock_turn();
                    }
                }
                self.log_note(note);
            }
            other => return Some(other),
        }
        None
    }

    async fn run_async(&self, output: DuelOutput, answers: &mut Vec<(String, ActionAnswer)>) {
        match output {
            DuelOutput::PersistClocks { clocks } => self.persist_clocks(clocks).await,
            DuelOutput::Append { seq, action, at } => {
                // §9.3: row before state, so a failed write never leaves the state ahead of the log.
                let row = MatchActionRow {
                    match_id: self.shared.match_row.id.clone(),
                    seq,
                    action,
                    at,
                };
                let appended = one_tx!(self.shared.deps.db, |t| t
                    .matches_append_actions(std::slice::from_ref(&row))
                    .await?);
                let outcome = match appended {
                    Ok(()) => jackioh_shared::host::LogOutcome::Written,
                    Err(error) => {
                        tracing::error!(event = "match.append.failed", matchId = %self.match_id_str(), seq = seq, message = %error);
                        if matches!(error, StoreError::SeqClash(_)) {
                            jackioh_shared::host::LogOutcome::Diverged
                        } else {
                            jackioh_shared::host::LogOutcome::Failed
                        }
                    }
                };
                // #4224: every MATCH_CHECKPOINT_MIN_ACTIONS-th row is checkpointed, queued behind this task.
                let due = outcome == jackioh_shared::host::LogOutcome::Written
                    && seq % MATCH_CHECKPOINT_MIN_ACTIONS == 0;
                let outputs = {
                    let mut core = self.lock();
                    if outcome == jackioh_shared::host::LogOutcome::Written {
                        core.last_action_at = core.last_action_at.max(at);
                    }
                    self.step_in(&mut core, DuelEvent::Logged { outcome })
                };
                self.exec(outputs, answers).await;
                if due {
                    self.enqueue(Task::Checkpoint(None));
                }
            }
            DuelOutput::Record { request } => Box::pin(self.on_record(request, answers)).await,
            DuelOutput::Voided { at } => self.on_void(at).await,
            DuelOutput::CeilingDraw { at } => Box::pin(self.end_as_ceiling_draw(at)).await,
            DuelOutput::LetGo { reason } => match reason {
                LetGo::Diverged => self.let_go_diverged(),
            },
            other => {
                tracing::error!(event = "match.output.unhandled", matchId = %self.match_id_str(), output = ?other);
            }
        }
    }

    fn log_note(&self, note: HostNote) {
        match note {
            HostNote::ClockExpired { kind, player } => {
                tracing::info!(event = "match.clock.expired", matchId = %self.match_id_str(), kind = %kind, player = %player);
            }
            HostNote::ClockRetrying { kind, player, in_ms } => {
                tracing::warn!(event = "match.clock.retrying", matchId = %self.match_id_str(), kind = %kind, player = %player, inMs = in_ms);
            }
            HostNote::ActionRejected {
                player,
                action_type,
                reason,
            } => {
                tracing::warn!(
                    event = "match.action.rejected",
                    matchId = %self.match_id_str(),
                    player = %player,
                    "type" = %action_type,
                    reason = %reason,
                );
            }
            HostNote::BotMoveRefused { player, answer } => {
                if let ServerMessage::Error { code, message, .. } = answer_message("", answer) {
                    tracing::warn!(event = "bot.move.refused", matchId = %self.match_id_str(), player = %player, code = ?code, message = %message);
                }
            }
        }
    }

    /// Carries out a timer the machine asked for: a tokio wait that returns as its `TimerFired`.
    fn apply_timer(&self, core: &mut Core, command: TimerCommand) {
        match command {
            TimerCommand::Set { key, id, at } => {
                let actor = Arc::downgrade(&self.shared);
                let timer = after(at - now_ms(), move |_| {
                    let Some(shared) = actor.upgrade() else { return };
                    let actor = MatchActor { shared };
                    if queued_timer(key) {
                        actor.enqueue(Task::Timer { key, id });
                    } else {
                        actor.on_relay_timer(key, id);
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

    fn on_relay_timer(&self, key: TimerKey, id: u32) {
        let mut core = self.lock();
        if core.timers.get(&key).is_some_and(|(held, _)| *held == id)
            && let Some((_, timer)) = core.timers.shift_remove(&key)
        {
            timer.fired();
        }
        let outputs = self.step_in(&mut core, DuelEvent::TimerFired { key, id });
        self.exec_now(&mut core, outputs);
    }

    // Sending. §10.8: a socket carries only its player's own view.

    fn portraits_for(&self, home: PlayerId) -> ServerMessage {
        self.portraits_with(&self.shared.emote_hands[home])
    }

    fn portraits_with(&self, emotes: &[EmoteId]) -> ServerMessage {
        portraits_message(
            self.shared.portraits.0,
            self.shared.portraits.1,
            emotes,
            self.shared.match_row.format,
            automated_of(&self.shared.loadouts),
        )
    }

    fn send(&self, core: &Core, player: PlayerId, message: &ServerMessage) {
        self.send_to_home(core, playing(core, player), message);
    }

    fn send_to_home(&self, core: &Core, home: PlayerId, message: &impl Serialize) {
        let Some(socket) = &core.sockets[home] else { return };
        if !socket.is_open() {
            return;
        }
        socket.send(encode(message));
    }

    fn view_of(&self, core: &Core, player: PlayerId) -> PlayerView {
        engine::run_pinned(self.shared.pinned, || core.host.view_for(player, now_ms()))
    }

    /// A machine message framed for the account's socket. §10.8: the view and legal actions are for the
    /// seat only (§9.1). R1834003: then new card picks (`cards_due`).
    fn send_seat(&self, core: &mut Core, home: PlayerId, message: SeatMessage) {
        match message {
            SeatMessage::View {
                view,
                legal,
                forecast,
            } => {
                let view = *view;
                let shown = shown_defs(&view, &self.shared.dealt_cards);
                let frame = view_message(
                    view,
                    &legal,
                    forecast,
                    core.jlore_capped[home],
                    core.economy[home].clone(),
                );
                self.send_to_home(core, home, &frame);
                if !core.sockets[home].as_ref().is_some_and(Socket::is_open) {
                    return;
                }
                // R7859000, R7859001: a bot's socket alone gets `legal`.
                if core.drivers[home].is_some() {
                    let actions = engine::bot_legal_actions(&legal);
                    if actions.iter().any(|body| *body != ActionBody::Concede) {
                        self.send_to_home(core, home, &legal_message(actions));
                    }
                }
                for cards in cards_due(&shown, &self.shared.loadouts, &mut core.card_picks_sent[home]) {
                    self.send_to_home(core, home, &card_loadouts_message(cards));
                }
            }
            SeatMessage::Clock { now, clocks } => {
                self.send_to_home(core, home, &clock_message(now, clocks));
            }
            SeatMessage::PromptForYou {
                player,
                choice_id,
                kind,
                deadline,
            } => {
                self.send_to_home(core, home, &prompt_for_you(player, &choice_id, kind, deadline));
            }
            SeatMessage::PromptForOpponent {
                pending_for,
                deadline,
            } => {
                self.send_to_home(core, home, &prompt_for_opponent(pending_for, deadline));
            }
            SeatMessage::Aim { from, aim } => {
                self.send_to_home(core, home, &aim_relay_message(from, aim));
            }
            SeatMessage::ChoiceHover { from, index } => {
                self.send_to_home(core, home, &choice_hover_relay_message(from, index));
            }
        }
    }

    fn push_view(&self, core: &mut Core, player: PlayerId) {
        let home = playing(core, player);
        let view = Box::new(self.view_of(core, player));
        let (legal, forecast) = engine::run_pinned(self.shared.pinned, || {
            (core.host.legal(player), core.host.forecast(player))
        });
        self.send_seat(
            core,
            home,
            SeatMessage::View {
                view,
                legal,
                forecast: Some(forecast),
            },
        );
    }

    async fn persist_clocks(&self, clocks: MatchClocks) {
        // §9.5: "the grace countdown is stored on the match so both clients show it".
        let written = one_tx!(self.shared.deps.db, |t| t
            .matches_set_clocks(self.match_id_str(), &clocks)
            .await?);
        if let Err(error) = written {
            tracing::warn!(event = "match.clocks.persistFailed", matchId = %self.match_id_str(), message = %error);
        }
    }

    /// R679: match voided with no result, ratings or records. Closes sockets with
    /// `MATCH_VOIDED_CLOSE_CODE`, drops the actor; `void_match` deletes it from the store.
    async fn on_void(&self, at: i64) {
        let sockets = {
            let mut core = self.lock();
            PLAYERS.map(|home| core.sockets[home].take())
        };
        for socket in sockets.into_iter().flatten() {
            if socket.is_open() {
                socket.close(Some(MATCH_VOIDED_CLOSE_CODE), Some(MATCH_VOIDED_CLOSE_REASON));
            }
        }
        // Social (#939): the watchers go too.
        self.spectate_close(MATCH_VOIDED_CLOSE_CODE, MATCH_VOIDED_CLOSE_REASON);
        if let Some(on_voided) = &self.shared.on_voided {
            on_voided();
        }
        let input = VoidMatchInput {
            match_id: self.shared.match_row.id.clone(),
            players: self.shared.match_row.players.clone(),
            at,
        };
        if let Err(error) = crate::api::results::void_match(&self.shared.deps, input).await {
            // The row stays live: the next socket rebuilds this actor, folds to the same void, retries.
            tracing::error!(event = "match.void.failed", matchId = %self.match_id_str(), message = %error);
        }
    }

    /// R677: the seats as the results writer credits them: engine seat p1 with the account that plays it
    /// NOW, so the winning seat's account gets the win and each last board goes to the account that ended it.
    fn credited_seats(&self, swapped: bool) -> (MatchSeat, MatchSeat) {
        let (first, second) = &self.shared.match_row.players;
        let (first_deck, second_deck) = &self.shared.match_row.decks;
        (
            MatchSeat {
                profile_id: if swapped { second } else { first }.clone(),
                player: PlayerId::P1,
                deck: first_deck.clone(),
                portrait: None,
                deck_slots: None,
            },
            MatchSeat {
                profile_id: if swapped { first } else { second }.clone(),
                player: PlayerId::P2,
                deck: second_deck.clone(),
                portrait: None,
                deck_slots: None,
            },
        )
    }

    async fn on_record(&self, request: RecordRequest, answers: &mut Vec<(String, ActionAnswer)>) {
        let RecordRequest {
            outcome,
            turns,
            at,
            seats_swapped,
            last_boards,
            final_hash,
        } = request;
        // The results row, rating move and clearing `inMatchId` are `api/results.rs` (M7-T2).
        let input = RecordResultInput {
            match_id: self.shared.match_row.id.clone(),
            // R677: credited by who plays each seat now.
            seats: self.credited_seats(seats_swapped),
            outcome,
            turns,
            at,
            // R417, R565: each seat's board as the game ended, from its own side.
            last_boards: Some(last_boards),
            // R768: the final state's hash, which the match's replay is held to.
            final_hash: Some(final_hash),
            // R7860001: written in the result's transaction.
            conduct: self.conduct_rows(Some(&outcome), turns, at),
        };
        // The write finishes the match row in the same transaction. R1437: a write that never lands leaves
        // the match `live` for the next socket.
        let Some(mut economy) = Box::pin(self.record_result_with_retries(input, true)).await else {
            self.let_go_unrecorded();
            return;
        };
        // #1657: the write answers by engine seat, the core keeps each account's by home. #4711: a write
        // that paid every person's seat says itself whether the daily cap held pay back, so no second
        // transaction; a repeat, or an economy that is off, paid none and is read.
        let paid = {
            let mut core = self.lock();
            for seat in PLAYERS {
                let home = playing(&core, seat);
                core.economy[home] = economy[seat].take();
            }
            let capped = |home: PlayerId| core.economy[home].as_ref().map(|paid| paid.jlore_capped);
            PLAYERS
                .iter()
                .all(|&home| self.shared.bots[home].is_some() || core.economy[home].is_some())
                .then(|| PerPlayer::new(capped(PlayerId::P1), capped(PlayerId::P2)))
        };
        match paid {
            Some(capped) => self.apply_jlore_caps(capped.map(|_, held| held.unwrap_or(false)), true),
            None => self.load_jlore_caps(true).await,
        }
        // R1442: the telemetry goes after the result, so its write can never cost it. R1452, R8803000: a
        // ladder bot's home and a token's are the AI's, so no human figure reads them unasked.
        let pilots = self.pilots();
        let played = {
            let core = self.lock();
            core.telemetry.finish(&pilots, core.tiers.as_ref())
        };
        telemetry::record(&self.shared.deps, &played).await;
        let outputs = {
            let mut core = self.lock();
            self.step_in(&mut core, DuelEvent::ResultRecorded)
        };
        self.exec(outputs, answers).await;

        tracing::info!(
            event = "match.over",
            matchId = %self.match_id_str(),
            winner = %outcome.winner,
            reason = %outcome.reason,
            turns = turns,
        );
    }

    /// R1483000: whether the daily Jlore cap held back pay; with `announce`, capped or paid seats get
    /// fresh views. A failed read is only logged.
    async fn load_jlore_caps(&self, announce: bool) {
        let caps = match crate::api::results::game_jlore_caps(&self.shared.deps, self.match_id_str()).await {
            Ok(caps) => caps,
            Err(error) => {
                tracing::warn!(event = "match.jloreCaps.failed", matchId = %self.match_id_str(), message = %error);
                PerPlayer::new(false, false)
            }
        };
        self.apply_jlore_caps(caps, announce);
    }

    fn apply_jlore_caps(&self, caps: PerPlayer<bool>, announce: bool) {
        let mut core = self.lock();
        if caps.p1 || caps.p2 {
            core.jlore_capped = caps;
        }
        for home in PLAYERS {
            if announce && (core.jlore_capped[home] || core.economy[home].is_some()) {
                let player = playing(&core, home);
                self.push_view(&mut core, player);
            }
        }
    }

    /// R639000: the bot home offers a rematch at `stakes` through a person's route, off the queue. A reply
    /// keeps the bot on the match until it lands.
    fn spawn_rematch_offer(&self, home: PlayerId, stakes: RematchStakes, reply: bool) {
        let deps = Arc::clone(&self.shared.deps);
        let match_id = self.shared.match_row.id.clone();
        let replying = reply.then(|| Replying {
            actor: Arc::downgrade(&self.shared),
            home,
        });
        tokio::spawn(async move {
            // Dropped however the task ends, a panic included.
            let _replying = replying;
            if let Err(error) = offer_for_bot(&deps, &match_id, home, stakes).await {
                tracing::warn!(event = "bot.rematch.failed", matchId = %match_id, home = %home, message = %error.message);
            }
        });
    }

    pub fn on_rematch_offer(&self, from: PlayerId, stakes: RematchStakes) {
        let mut core = self.lock();
        let outputs = self.step_in(&mut core, DuelEvent::RematchOffered { from, stakes });
        self.exec_now(&mut core, outputs);
    }

    // The post-game frames (R3213000)

    /// R3213000: tells each of `homes` with an open socket its rematch status, as `GET
    /// /api/matches/:id/rematch` answers it (CLAUDE.md rule 7). Sent under the core lock, so a seat's last
    /// frame reads the book as it last changed. Lock order: registry, core, book. R8804000: none for a match
    /// a bot token drives a seat of, which offers no rematch.
    fn push_rematch(&self, core: &Core, homes: &[PlayerId]) {
        if PLAYERS.iter().any(|&home| self.automated(home)) {
            return;
        }
        if self.shared.series_game || core.host.is_voided() || core.host.is_stopped() {
            return;
        }
        let seen = rematch_seen(&self.shared.deps, self.match_id_str(), now_ms());
        let here = self.presence_in(core);
        for &home in homes {
            let frame = PostGameFrame::Rematch {
                v: POST_GAME_FRAME_VERSION,
                you_offered: seen[home].you_offered,
                opponent_offer: seen[home].opponent_offer,
                opponent_here: here[home.opponent()],
                match_id: seen[home].match_id.clone(),
                mode: self.shared.rematch_mode,
            };
            self.send_to_home(core, home, &frame);
        }
    }

    /// R3213000: the rematch book changed: each seat is told its status again.
    pub fn tell_rematch(&self) {
        let core = self.lock();
        self.push_rematch(&core, &PLAYERS);
    }

    /// R3213000, R336: tells each of `homes` with an open socket its view of `series` (as `GET
    /// /api/matches/:id/series` answers); `joinable` is the profiles whose in-match flag names the game
    /// (R5417000). A row older than one already sent is dropped, so a slow read never takes a seat back.
    pub fn push_series(&self, series: &SeriesRow, homes: &[PlayerId], joinable: &[String]) {
        let mut core = self.lock();
        if core.host.is_voided()
            || core.host.is_stopped()
            || core.series_told.is_some_and(|told| series.version < told)
        {
            return;
        }
        core.series_told = Some(series.version);
        let now = now_ms();
        for &home in homes {
            let seat = if home == PlayerId::P1 {
                &self.shared.seats.0
            } else {
                &self.shared.seats.1
            };
            let open = joinable.contains(&seat.profile_id);
            if let Some(view) = project_series_when(series, &seat.profile_id, now, open) {
                let frame = PostGameFrame::Series {
                    v: POST_GAME_FRAME_VERSION,
                    series: view,
                };
                self.send_to_home(&core, home, &frame);
            }
        }
    }

    fn read_series_for(&self, home: PlayerId) {
        let actor = Arc::downgrade(&self.shared);
        let deps = Arc::clone(&self.shared.deps);
        let match_id = self.shared.match_row.id.clone();
        tokio::spawn(async move {
            match one_tx!(deps.db, |t| t.series_with_game(&match_id).await?) {
                Ok(Some(series)) => {
                    let open = crate::api::series::joinable(&deps, &series).await;
                    if let Some(shared) = actor.upgrade() {
                        MatchActor { shared }.push_series(&series, &[home], &open);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(event = "match.series.read_failed", matchId = %match_id, home = %home, message = %error);
                }
            }
        });
    }

    /// R1437: retries `record_result` with exponential backoff; idempotent. Returns payouts once landed,
    /// `None` if exhausted. Ceiling draws pay seats but return none: the actor halts at once.
    async fn record_result_with_retries(
        &self,
        input: RecordResultInput,
        rated: bool,
    ) -> Option<PerPlayer<Option<GameEconomy>>> {
        let mut wait_ms = MATCH_RECORD_RESULT_BACKOFF_MS;
        for attempt in 1..=MATCH_RECORD_RESULT_ATTEMPTS {
            let written = if rated {
                Box::pin(crate::api::results::record_result_with_economy(
                    &self.shared.deps,
                    input.clone(),
                ))
                .await
                .map(|recorded| recorded.economy)
            } else {
                Box::pin(crate::api::results::record_ceiling_draw(
                    &self.shared.deps,
                    input.clone(),
                ))
                .await
                .map(|_| PerPlayer::new(None, None))
            };
            match written {
                Ok(economy) => return Some(economy),
                Err(error) => {
                    tracing::error!(event = "match.recordResult.failed", matchId = %self.match_id_str(), attempt = attempt, message = %error);
                }
            }
            if attempt < MATCH_RECORD_RESULT_ATTEMPTS {
                tokio::time::sleep(Duration::from_millis(wait_ms as u64)).await;
                wait_ms *= 2;
            }
        }
        None
    }

    /// R1253000, R112: a clock action whose `reduce` panicked ends the match as a ceiling draw (turns=0,
    /// ratings unchanged), written as R1437 writes any ending. Halts without waiting on the queue.
    async fn end_as_ceiling_draw(&self, at: i64) {
        let mut input = crate::api::results::ceiling_draw_input(&self.shared.match_row, at);
        // R7860001: written in the result's transaction.
        input.conduct = self.conduct_rows(Some(&input.outcome), input.turns, at);
        if Box::pin(self.record_result_with_retries(input, false))
            .await
            .is_none()
        {
            self.let_go_unrecorded();
            return;
        }
        tracing::warn!(event = "match.panicked.drawn", matchId = %self.match_id_str());
        self.shared.deps.matches.forget(self.match_id_str());
        self.halt();
    }

    /// R1437, R679: an unrecorded result leaves the match live; the registry forgets the actor (`stop`
    /// would wait on this queue), so the reconnect's rebuilt actor writes the result.
    fn let_go_unrecorded(&self) {
        self.shared.deps.matches.forget(self.match_id_str());
        self.halt();
        tracing::warn!(event = "match.result.unrecorded", matchId = %self.match_id_str());
    }

    /// R776000: the log holds this actor's next seq already: lets go as `let_go_unrecorded` does.
    fn let_go_diverged(&self) {
        self.shared.deps.matches.forget(self.match_id_str());
        self.halt();
        tracing::warn!(event = "match.log.diverged", matchId = %self.match_id_str());
    }

    /// R1253000: pure `reduce` panicked; state and log stand. Files a bug report with seq and action type
    /// (no private panic text).
    fn on_reduce_panicked(&self, action: &jackioh_engine::Action, seq: i64, message: &str) {
        tracing::error!(
            event = "match.action.panicked",
            matchId = %self.match_id_str(),
            seq = seq,
            player = %action.player_id,
            "type" = %action.action_type(),
            message = %message,
        );
        self.shared.deps.bug_reports.file(
            self.shared.deps.env.deployed_commit.as_deref(),
            Finding {
                match_id: self.match_id_str().to_string(),
                found_in: FoundIn::Live,
                catalog_version: self.shared.match_row.catalog_version.clone(),
                actions: usize::try_from(seq - 1).unwrap_or(0),
                refused: vec![RefusedRow::of(
                    seq,
                    &serde_json::to_value(action).unwrap_or(serde_json::Value::Null),
                )],
            },
        );
    }

    // The bot seat (R1452)

    /// R1452: runs the machine's search off the queue and off the lock, under the pinned catalog and
    /// `BOT_DECISION_DEADLINE_MS` less the clock's margin. The move returns as a `Decided` task.
    fn spawn_bot(&self, core: &mut Core, request: DecideRequest) {
        let (home, version, turn) = (request.home, request.version, request.turn);
        let Some(job) = core.host.job(&request) else {
            self.enqueue(Task::Decided {
                home,
                version,
                turn,
                choice: BotChoice::nothing(request.ai_cursor),
            });
            return;
        };
        let actor = Arc::downgrade(&self.shared);
        let pinned = self.shared.pinned;
        let fallback_cursor = request.ai_cursor;
        tokio::spawn(async move {
            let found = tokio::task::spawn_blocking(move || {
                jackioh_cards::register_all();
                let started = std::time::Instant::now();
                let deadline = started + Duration::from_millis(u64::try_from(job.deadline_ms).unwrap_or(0));
                // R3498000: past the wrap-up the beam explores no further.
                let wrap_up_at = started
                    + Duration::from_millis(
                        u64::try_from(jackioh_ai::wrap_up_after_ms(job.deadline_ms)).unwrap_or(0),
                    );
                let should_stop = move || std::time::Instant::now() >= deadline;
                let wrap_up = move || std::time::Instant::now() >= wrap_up_at;
                pinned.run(|| job.run(Some(&should_stop), Some(&wrap_up)))
            })
            .await;
            let choice = found.unwrap_or_else(|_| BotChoice::nothing(fallback_cursor));
            if let Some(shared) = actor.upgrade() {
                MatchActor { shared }.enqueue(Task::Decided {
                    home,
                    version,
                    turn,
                    choice,
                });
            }
        });
    }

    /// R643, R1342: drops undealt or rate-limited emotes silently. Relays to the opponent and enqueues
    /// `Emote` if a card listens (R1127); the machine offers it to a bot opposite (R645). R1351000:
    /// blocked accounts relay to no one.
    fn relay_emote(&self, core: &mut Core, home: PlayerId, emote: EmoteId) {
        let player = playing(core, home);
        if !hand_holds(&self.shared.emote_hands[home], emote) {
            tracing::warn!(event = "match.emote.outside_hand", matchId = %self.match_id_str(), player = %player, emote = %emote);
            return;
        }
        let now = now_ms();
        let gate = emote_gate(&core.emote_history[home], now);
        if !gate.ok {
            return;
        }
        let mut sent_at = gate.sent_at;
        sent_at.push(now);
        core.emote_history[home] = sent_at;
        // R1351000: if either blocks the other the emote is relayed to no one, recorded nowhere and
        // answered by no persona; a card that hears emotes still hears it.
        if core.emotes_blocked {
            self.enqueue(Task::Emote { home, emote });
            return;
        }
        self.send(core, player.opponent(), &emote_relay_message(player, emote));
        // R1442: recorded until the result, which the telemetry is written with.
        if !core.host.is_finished() {
            let turn = core.host.game().turn;
            core.telemetry.on_emote(home, emote, turn, now);
        }
        // MD-D29, R1127: also a task, so a hearing card answers in turn order behind every queued
        // action. A bot's emote is minted like a person's (R1452).
        self.enqueue(Task::Emote { home, emote });
    }

    fn on_frame(&self, home: PlayerId, text: &str) {
        let message = parse_client_message(text);
        let mut core = self.lock();
        let player = playing(&core, home);

        match message {
            Err(malformed) => {
                // A bad frame is answered, not fatal: the other seat is untouched.
                tracing::warn!(event = "match.frame.malformed", matchId = %self.match_id_str(), player = %player, reason = %malformed.reason);
                // R835002: past `MALFORMED_FRAMES_PER_WINDOW` the seat is a flooder: its socket is closed
                // after the usual answer. The guard is dropped first: the close handler re-locks the actor.
                self.note_conduct(&mut core, home, ConductKind::Malformed);
                let over = core.guards[home].note_malformed(now_ms());
                self.send_to_home(
                    &core,
                    home,
                    &error_message(SocketErrorCode::Malformed, &malformed.reason, None),
                );
                if over {
                    let socket = core.sockets[home].clone();
                    drop(core);
                    if let Some(socket) = socket {
                        socket.close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
                    }
                }
            }
            Ok(ClientMessage::Hello(_)) => {
                // §9.5: "Reconnect gets a fresh full view, never a log replay." R835001: a Hello while one
                // for the same home and generation is queued is absorbed. R2686000: one within
                // WATCH_HELLO_INTERVAL_MS of the last answered is dropped; a reattach always enqueues.
                let generation = core.socket_generation[home];
                if core.hello_pending[home] != Some(generation)
                    && core.guards[home].hello_answer_allowed(generation, now_ms())
                {
                    core.hello_pending[home] = Some(generation);
                    self.enqueue(Task::Hello { home, generation });
                }
            }
            Ok(ClientMessage::Emote(emote)) => self.relay_emote(&mut core, home, emote.emote),
            Ok(ClientMessage::Aim(aim)) => {
                let outputs = self.step_in(&mut core, DuelEvent::Aim { home, aim: aim.aim });
                self.exec_now(&mut core, outputs);
            }
            Ok(ClientMessage::ChoiceHover(hover)) => {
                let outputs = self.step_in(
                    &mut core,
                    DuelEvent::Hover {
                        home,
                        index: hover.index,
                    },
                );
                self.exec_now(&mut core, outputs);
            }
            Ok(ClientMessage::Action(action)) => {
                let now = now_ms();
                if !core.guards[home].action_allowed(now) {
                    // §9.8: reject the overflow; the socket stays open.
                    tracing::warn!(event = "match.action.flooded", matchId = %self.match_id_str(), player = %player);
                    // R835000: a flood rejection counts toward the unusual-rejection alert.
                    let alert = self.note_rejection(&mut core, home, now);
                    // R7859005: and a bot seat's toward its going too fast.
                    self.note_conduct(&mut core, home, ConductKind::TooFast);
                    self.send_to_home(
                        &core,
                        home,
                        &error_message(
                            SocketErrorCode::RateLimited,
                            "too many actions; slow down",
                            Some(&action.nonce),
                        ),
                    );
                    if let Some((profile_id, rejected)) = alert {
                        alert_unusual_rejections(self.match_id_str(), &profile_id, rejected);
                    }
                    return;
                }
                self.enqueue(Task::Action {
                    home,
                    nonce: action.nonce,
                    body: action.body,
                });
            }
        }
    }

    /// R7859005: counts one event for the token driving `home`, if any.
    fn note_conduct(&self, core: &mut Core, home: PlayerId, kind: ConductKind) {
        if let Some(token_id) = core.drivers[home].clone() {
            core.conduct.entry((home, token_id)).or_default().note(kind);
        }
    }

    /// R7860000: one action applied on `before`, counted for the token driving its seat, if any.
    fn note_applied(&self, core: &mut Core, before: &EngineState, action: &Action) {
        let home = playing(core, action.player_id);
        if let Some(token_id) = core.drivers[home].clone() {
            let pinned = self.shared.pinned;
            core.conduct
                .entry((home, token_id))
                .or_default()
                .note_applied(before, action, || {
                    engine::legal_actions(pinned, before, action.player_id)
                });
        }
    }

    /// R7860001: each driving token's row for the result's input, written in the result's transaction. The
    /// ending is by the seat each home plays now (R677); `outcome` is `None` for a ceiling draw.
    fn conduct_rows(&self, outcome: Option<&TerminalOutcome>, turns: i32, at: i64) -> Vec<BotConductRow> {
        let core = self.lock();
        core.conduct
            .iter()
            .map(|((home, token_id), conduct)| {
                let seat = playing(&core, *home);
                BotConductRow {
                    match_id: self.shared.match_row.id.clone(),
                    seat: *home,
                    token_id: token_id.clone(),
                    refused: conduct.refused,
                    too_fast: conduct.too_fast,
                    expired: conduct.expired,
                    malformed: conduct.malformed,
                    recorded_at: at,
                    actions_sent: conduct.actions_sent,
                    turns: conduct.turns,
                    clock_turns: conduct.clock_turns,
                    idle_turns: conduct.idle_turns,
                    ending: Some(outcome.map_or(GameEnding::Draw, |outcome| ending_for(outcome, seat))),
                    ended_turn: Some(turns.max(0)),
                    vs_person: self.vs_person(*home),
                    objected: false,
                }
            })
            .collect()
    }

    fn on_socket_gone(&self, home: PlayerId) {
        {
            let mut core = self.lock();
            // A socket already replaced or dropped by `stop()` is not a disconnect: only the seat's own
            // socket, now closed, is.
            if core.sockets[home].as_ref().is_none_or(Socket::is_open) {
                return;
            }
            core.sockets[home] = None;
            // R738, R2739001: the aim and choice hover of the seat (R677) end with its socket.
            let outputs = self.step_in(&mut core, DuelEvent::Left { home });
            self.exec_now(&mut core, outputs);
            // R3213000: the seat still here is told the other is gone.
            self.push_rematch(&core, &[home.opponent()]);
            if core.host.is_stopped() || core.host.is_finished() {
                return;
            }
            let player = playing(&core, home);
            tracing::info!(event = "match.socket.closed", matchId = %self.match_id_str(), player = %player, home = %home);
        }
        self.enqueue(Task::Disconnect { home });
    }

    // The actor's surface

    pub fn seats(&self) -> &(MatchSeat, MatchSeat) {
        &self.shared.seats
    }

    pub fn seat_of(&self, profile_id: &str) -> Option<PlayerId> {
        let (first, second) = &self.shared.seats;
        [first, second]
            .into_iter()
            .find(|seat| seat.profile_id == profile_id)
            .map(|seat| seat.player)
    }

    /// R1351000: `x` and `y` were just blocked one way or the other. If they are this match's two
    /// accounts, their emotes are muted toward each other until the actor goes. Answers whether they are.
    pub fn mute_emotes_between(&self, x: &str, y: &str) -> bool {
        let (first, second) = &self.shared.match_row.players;
        let seated = (first == x && second == y) || (first == y && second == x);
        if seated {
            let mut core = self.lock();
            core.emotes_blocked = true;
            let outputs = self.step_in(&mut core, DuelEvent::EmotesMuted);
            self.exec_now(&mut core, outputs);
        }
        seated
    }

    /// Hands a connection to the account that began in `home` (`seat_of`). Replaces (and closes, with
    /// `SEAT_TAKEN_CLOSE_CODE`, R3767000) a socket already held.
    pub fn attach(&self, home: PlayerId, socket: Socket) {
        self.attach_driven(home, socket, SeatDriver::Person);
    }

    /// R7859002: whether a bot token drives `home`'s seat, as its loadout froze it.
    pub fn automated(&self, home: PlayerId) -> bool {
        automated_of(&self.shared.loadouts)[home]
    }

    /// R8803000: who chose each home's moves.
    fn pilots(&self) -> PerPlayer<Pilot> {
        let bots = &self.shared.bots;
        pilots_of(
            PerPlayer::new(bots.p1.is_some(), bots.p2.is_some()),
            Some(&self.shared.loadouts),
        )
    }

    /// R7859004: whether the match is ranked, the one mode a token's play scope names.
    /// R7860017, R7859003: whether the seat opposite `home` is a person (neither a token's nor a ladder bot's).
    pub fn vs_person(&self, home: PlayerId) -> bool {
        let other = home.opponent();
        self.shared.bots[other].is_none() && !self.automated(other)
    }

    pub fn ranked(&self) -> bool {
        self.shared.match_row.ranked == Some(true)
    }

    /// `attach` for `driver` (R7859004).
    pub fn attach_driven(&self, home: PlayerId, socket: Socket, driver: SeatDriver) {
        // A socket that went before its handler was in has no close left to run: it takes no seat and
        // steps nothing. An empty seat stays empty, so R744's absent grace starts as the other seat
        // attaches (R3767000). `Registry::attach` still answers `Ok`.
        if !socket.is_open() {
            return;
        }
        let previous = {
            let mut core = self.lock();
            if core.host.is_voided() {
                None
            } else if core.host.is_stopped() {
                // #3678: a stopped actor (`halt`: a restart's drain, the reaper, R776000's let-go) has let
                // its sockets go and left the registry, so a socket handed to it now (a held handle, as
                // `Registry::attach` holds one) would get a greeting that writes the match's stored
                // clocks. It is closed as `halt` closed the others, so the client reconnects and the
                // registry rebuilds the match (§9.5), as `DuosActor::attach` does; R3694000: after the
                // reaper let a finished match go, with `MATCH_OVER_CLOSE_CODE` (no client reconnects on it).
                let (code, reason) = core
                    .halted_with
                    .unwrap_or((CLOSE_GOING_AWAY, "the actor is going away"));
                drop(core);
                socket.close(Some(code), Some(reason));
                return;
            } else {
                let previous = core.sockets[home].replace(socket.clone());
                if let Some(token_id) = driver.token_id() {
                    core.drivers[home] = Some(token_id.to_string());
                    core.conduct.entry((home, token_id.to_string())).or_default();
                }
                // R744: the account has now been here, so no grace starts for it as another attaches.
                let outputs = self.step_in(&mut core, DuelEvent::Connected { home });
                self.exec_now(&mut core, outputs);
                // R3213000: the seat already here is told the other arrived.
                self.push_rematch(&core, &[home.opponent()]);
                // R835001: every attach moves the seat to a new socket generation, so a Hello from this
                // socket is never absorbed by an older one's queued Hello.
                core.socket_generation[home] += 1;
                Some(previous)
            }
        };
        let Some(previous) = previous else {
            // R679: the match no longer exists; a late socket hears only that.
            socket.close(Some(MATCH_VOIDED_CLOSE_CODE), Some(MATCH_VOIDED_CLOSE_REASON));
            return;
        };

        let on_message = Arc::downgrade(&self.shared);
        let on_close = on_message.clone();
        socket.attach(SocketHandlers {
            message: Box::new(move |text: String| {
                if let Some(shared) = on_message.upgrade() {
                    MatchActor { shared }.on_frame(home, &text);
                }
            }),
            close: Box::new(move || {
                if let Some(shared) = on_close.upgrade() {
                    MatchActor { shared }.on_socket_gone(home);
                }
            }),
        });
        // The socket may have dropped while being seated: this starts the grace as any other drop does
        // (`on_socket_gone` acts only on a closed socket; §9.5).
        if !socket.is_open() {
            self.on_socket_gone(home);
        }
        if let Some(previous) = previous
            && previous != socket
        {
            // R3767000: the seat was never empty (no grace, R744), and the replaced socket's client must
            // not reconnect by itself, or two tabs of one account take the seat in turn.
            previous.close(Some(SEAT_TAKEN_CLOSE_CODE), Some(SEAT_TAKEN_CLOSE_REASON));
        }

        let player = playing(&self.lock(), home);
        tracing::info!(event = "match.socket.attached", matchId = %self.match_id_str(), player = %player, home = %home);
        self.enqueue(Task::Attach { home });
    }

    pub fn detach(&self, home: PlayerId) {
        let socket = self.lock().sockets[home].clone();
        let Some(socket) = socket else { return };
        if socket.is_open() {
            socket.close(Some(1000), Some("detached"));
        }
        // A transport that does not call back synchronously still leaves the seat empty.
        self.on_socket_gone(home);
    }

    /// Applies one action as engine seat `player`, stamped here, never taken from the client (§9.1).
    pub async fn submit(&self, player: PlayerId, nonce: String, body: ActionBody) -> ServerMessage {
        let (reply, answer) = oneshot::channel();
        let failed = error_message(SocketErrorCode::Internal, "the match isn't running", Some(&nonce));
        self.enqueue(Task::Submit {
            player,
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

    /// #1169, #4224: resolves once the checkpoint of the state after the log's newest row is written (or
    /// passed over), after every task queued before it. The restart drain calls it before `stop`; a crash
    /// or the reaper's `stop` writes none, and the next rebuild folds from the last checkpoint there is.
    pub async fn checkpoint(&self) {
        let (done, written) = oneshot::channel();
        if self.shared.inbox.send(Task::Checkpoint(Some(done))).is_err() {
            return;
        }
        let _ = written.await;
    }

    /// #1169: writes state checkpoint, telemetry (R1442), and bot turns (R639000) for rebuilds. Skipped if
    /// ended, voided, stopped, or below `MATCH_CHECKPOINT_MIN_ACTIONS`. A failed write is logged.
    async fn write_checkpoint(&self) {
        let (seq, nonce, body) = {
            let core = self.lock();
            let seq = core.host.next_seq() - 1;
            if core.host.is_finished()
                || core.host.is_voided()
                || core.host.is_stopped()
                || seq < MATCH_CHECKPOINT_MIN_ACTIONS
            {
                return;
            }
            let Some(nonce) = core.host.last_nonce() else {
                return;
            };
            let body = CheckpointBody {
                state: core.host.game().clone(),
                telemetry: core.telemetry.clone(),
                bot_moved_turn: core.host.bot_moved_turn().clone(),
            };
            (seq, nonce.to_string(), body)
        };
        let match_id = self.match_id_str();
        let row = match checkpoint_row(&self.shared.match_row, seq, &nonce, &body, now_ms()) {
            Ok(row) => row,
            Err(error) => {
                tracing::warn!(event = "match.checkpoint.failed", matchId = %match_id, seq = seq, message = %error);
                return;
            }
        };
        match one_tx!(self.shared.deps.db, |t| t.matches_put_checkpoint(&row).await?) {
            Ok(true) => {
                tracing::info!(event = "match.checkpoint.written", matchId = %match_id, seq = seq, bytes = row.body.len());
            }
            Ok(false) => tracing::info!(event = "match.checkpoint.kept", matchId = %match_id, seq = seq),
            Err(error) => {
                tracing::warn!(event = "match.checkpoint.failed", matchId = %match_id, seq = seq, message = %error);
            }
        }
    }

    pub fn telemetry(&self) -> PlayTelemetry {
        self.lock().telemetry.finish(&telemetry::LIVE_PILOTS, None)
    }

    pub fn view_for(&self, player: PlayerId) -> PlayerView {
        let core = self.lock();
        self.view_of(&core, player)
    }

    pub fn snapshot(&self) -> MatchSnapshot {
        engine::snapshot(self.lock().host.game())
    }

    pub fn engine_state(&self) -> EngineState {
        self.lock().host.game().clone()
    }

    pub fn spectate_frames_encoded(&self) -> u64 {
        self.lock().spectate.encoded
    }

    pub fn seat_views_built(&self) -> u64 {
        self.lock().host.views_built()
    }

    pub fn clocks(&self) -> MatchClocks {
        self.lock().host.clocks()
    }

    pub async fn stop(&self) {
        self.halt();
        self.idle().await;
    }

    /// R3694000: `stop` for a finished match past its rematch window: `MATCH_OVER_CLOSE_CODE`.
    pub async fn stop_match_over(&self) {
        self.halt_with(MATCH_OVER_CLOSE_CODE, MATCH_OVER_CLOSE_REASON);
        self.idle().await;
    }

    /// `stop` without waiting for the queue to drain, so a task on the queue can call it.
    fn halt(&self) {
        self.halt_with(CLOSE_GOING_AWAY, "the actor is going away");
    }

    fn halt_with(&self, code: u16, reason: &'static str) {
        let sockets = {
            let mut core = self.lock();
            // R3694000: kept under the lock that stops the machine, for a socket `attach` is handed later;
            // the first close is the one kept.
            core.halted_with.get_or_insert((code, reason));
            // The machine stops its clocks and relays and takes their timers back.
            let outputs = self.step_in(&mut core, DuelEvent::Stop);
            self.exec_now(&mut core, outputs);
            PLAYERS.map(|home| core.sockets[home].take())
        };
        for socket in sockets.into_iter().flatten() {
            if socket.is_open() {
                socket.close(Some(code), Some(reason));
            }
        }
        // Social (#939): and its watchers.
        self.spectate_close(code, reason);
    }

    /// R672: seats with an open socket, read by the registry's `presence_of`. R1452: bot seats are present
    /// during play; R639000: post-game they linger until rematch plans or replies finish.
    pub fn presence(&self) -> PerPlayer<bool> {
        self.presence_in(&self.lock())
    }

    /// `presence`, under a lock already held.
    fn presence_in(&self, core: &Core) -> PerPlayer<bool> {
        // The actor's word is the truth about its socket, the machine's about a bot.
        let machine = core.host.presence(now_ms());
        PerPlayer::new(
            machine.p1
                && (self.shared.bots.p1.is_some() || core.sockets.p1.as_ref().is_some_and(Socket::is_open)),
            machine.p2
                && (self.shared.bots.p2.is_some() || core.sockets.p2.as_ref().is_some_and(Socket::is_open)),
        )
    }

    pub fn finished_at(&self) -> Option<i64> {
        self.lock().host.finished_at()
    }

    /// R6023000: the dev dashboard's summary of the match.
    pub fn live_summary(&self) -> LiveSummary {
        let core = self.lock();
        let shared = &self.shared;
        let bots = &shared.bots;
        let (p1, p2) = &shared.match_row.players;
        let pilots = self.pilots();
        let seat = |home: PlayerId, profile_id: &str| LiveSeat {
            profile_id: profile_id.to_string(),
            // R8803000: a token's seat reads `bot` too.
            kind: match pilots[home] {
                Pilot::Ai => LiveSeatKind::Bot,
                Pilot::Human => LiveSeatKind::Person,
            },
            socket_open: core.sockets[home].as_ref().is_some_and(Socket::is_open),
        };
        let mode = if bots.p1.is_some() && bots.p2.is_some() {
            LiveMode::BotVsBot
        } else if shared.match_row.ranked == Some(true) {
            LiveMode::Ranked
        } else {
            LiveMode::Casual
        };
        LiveSummary {
            match_id: shared.match_row.id.clone(),
            mode,
            seats: vec![seat(PlayerId::P1, p1), seat(PlayerId::P2, p2)],
            turn: core.host.game().turn,
            started_at: shared.match_row.created_at,
            last_action_at: core.last_action_at,
            watchers: core
                .spectate
                .watchers
                .iter()
                .filter(|watcher| watcher.socket.is_open())
                .map(|watcher| watcher.profile_id.clone())
                .collect(),
            finished: core.host.finished_at().is_some(),
        }
    }

    pub fn downgrade(&self) -> WeakMatchActor {
        WeakMatchActor {
            shared: Arc::downgrade(&self.shared),
        }
    }
}

/// R6023000: how a game in memory reads on the dev dashboard's Live tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveMode {
    Ranked,
    Casual,
    BotVsBot,
    Duos,
}

impl LiveMode {
    pub fn literal(self) -> &'static str {
        match self {
            LiveMode::Ranked => "ranked",
            LiveMode::Casual => "casual",
            LiveMode::BotVsBot => "botVsBot",
            LiveMode::Duos => "duos",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveSeatKind {
    Person,
    Bot,
    Ai,
}

impl LiveSeatKind {
    pub fn literal(self) -> &'static str {
        match self {
            LiveSeatKind::Person => "person",
            LiveSeatKind::Bot => "bot",
            LiveSeatKind::Ai => "ai",
        }
    }
}

/// One seat: its account (empty for a co-op AI team) and whether its socket is open.
#[derive(Clone, Debug)]
pub struct LiveSeat {
    pub profile_id: String,
    pub kind: LiveSeatKind,
    pub socket_open: bool,
}

/// R6023000: a game in memory as the dev dashboard reads it, holding no game state.
#[derive(Clone, Debug)]
pub struct LiveSummary {
    pub match_id: String,
    pub mode: LiveMode,
    pub seats: Vec<LiveSeat>,
    pub turn: i32,
    pub started_at: i64,
    pub last_action_at: i64,
    /// Each open watching socket's account.
    pub watchers: Vec<String>,
    pub finished: bool,
}

/// `MatchActor::downgrade`. Everything else that outlives a call holds the actor this way too, and `Shared`
/// owns the queue's only sender, so the queue task ends once no `MatchActor` is left.
#[derive(Clone)]
pub struct WeakMatchActor {
    shared: Weak<Shared>,
}

impl WeakMatchActor {
    pub fn is_alive(&self) -> bool {
        self.shared.strong_count() > 0
    }
}

impl MatchActor {
    /// R835000: refused actions per seat; at most one alert per match, on crossing
    /// `REJECTION_ALERT_THRESHOLD` within `REJECTION_ALERT_WINDOW_MS`.
    fn note_rejection(&self, core: &mut Core, home: PlayerId, now: i64) -> Option<(String, usize)> {
        let rejected = core.guards[home].note_rejection(now)?;
        let (first, second) = self.seats();
        let profile_id = [first, second]
            .into_iter()
            .find(|seat| seat.player == home)
            .map(|seat| seat.profile_id.clone())
            .unwrap_or_default();
        Some((profile_id, rejected))
    }
}

pub use jackioh_shared::host::relay::{aim_is_public, hover_is_shown};

// ---- Social: watching and shared replays (#939, #940) ----
// B50, B51: a friend's live 1v1 game watched from their seat. Each change records each seat's view, keyed by
// home (R677); a watcher is sent each view SPECTATE_DELAY_MS after the state it shows, by one armed wait.
// Nothing a watcher's socket sends reaches a reducer, log or clock: its emotes alone are relayed, live, from
// its own hand under its own limit (R2990000-R2990003), never to a persona, a card or the telemetry. Past its
// malformed budget it is closed with 1008.

use crate::actor::protocol::{spectator_emote_message, spectator_hand_message, watchers_frame};
// A watcher's socket closes with `SEAT_TAKEN_CLOSE_CODE` (R7241000) when a newer socket of its account
// replaces it, with `CLOSE_NORMAL` after a finished match's last view (R1107000), `CLOSE_GOING_AWAY` when
// the actor goes, or `MATCH_OVER_CLOSE_CODE` when the reaper lets a finished match go (R3694000).
use crate::actor::ws_server::{CLOSE_GOING_AWAY, CLOSE_NORMAL, WS_CLOSE};
use crate::config::{SPECTATE_DELAY_MS, SPECTATORS_PER_MATCH};
use crate::social::watch::{
    WatchFrame, deal_spectator_emote_hand, parse_watch_frame, send_spectator_emote, spectator_emote_allowed,
};

/// What a revoked watcher's `forbidden` frame and close say (`social::watch`); it never says which change
/// revoked it.
pub const WATCH_NOT_ALLOWED: &str = "you may not watch this match";

/// R1107000: what a finished match's watcher's close says, after its seat's last view.
pub(crate) const MATCH_OVER_CLOSE_REASON: &str = "the match is over";

enum FrameBody {
    View(Box<PlayerView>),
    Encoded(String),
}

/// One recorded view of a seat: its `view` frame (`legal: []`, B50), encoded when a watcher is first due it,
/// when its state was reached, and its place in the record. R1834003: and the `(seat, card)` pairs it shows
/// (`shown_defs`), whose card picks follow it.
struct SpectateFrame {
    seq: u64,
    shown_at: i64,
    body: FrameBody,
    shown: BTreeSet<(PlayerId, String)>,
}

impl SpectateFrame {
    fn text(&mut self, encoded: &mut u64) -> &str {
        if matches!(self.body, FrameBody::View(_))
            && let FrameBody::View(view) =
                std::mem::replace(&mut self.body, FrameBody::Encoded(String::new()))
        {
            // R3477000: a watcher is shown no forecast, as it is shown no legal action.
            self.body = FrameBody::Encoded(encode(&view_message(*view, &[], None, false, None)));
            *encoded += 1;
        }
        match &self.body {
            FrameBody::Encoded(text) => text,
            FrameBody::View(_) => unreachable!("the body was just encoded"),
        }
    }
}

/// R6024000: what `MatchActor::dev_look` answers.
pub struct DevLook {
    pub finished: bool,
    /// When the view's state was reached, and the view.
    pub shown: Option<(i64, serde_json::Value)>,
}

/// One watching socket. R1834003: the pairs whose card picks it has been sent. R2609000: its own
/// `SeatGuard`. R2990000, R2990001: the name its emotes are shown under, and its own emote hand.
struct Watcher {
    id: u64,
    profile_id: String,
    name: String,
    home: PlayerId,
    socket: Socket,
    sent: Option<u64>,
    card_picks_sent: BTreeSet<(PlayerId, String)>,
    guard: SeatGuard,
    emote_hand: Vec<EmoteId>,
}

fn send_cards_due(
    socket: &Socket,
    shown: &BTreeSet<(PlayerId, String)>,
    loadouts: &(Loadout, Loadout),
    sent: &mut BTreeSet<(PlayerId, String)>,
) {
    for cards in cards_due(shown, loadouts, sent) {
        socket.send(encode(&card_loadouts_message(cards)));
    }
}

/// B50, B51: what the actor keeps for its watchers. Each seat's record holds the newest view at least
/// SPECTATE_DELAY_MS old and every view since.
struct Spectate {
    records: PerPlayer<VecDeque<SpectateFrame>>,
    watchers: Vec<Watcher>,
    encoded: u64,
    next_seq: u64,
    next_id: u64,
    timer: Option<(Timer, i64)>,
    closed: bool,
    /// R2990002: each watching account's recent emote sends for `emote_gate_within`, kept for the actor's
    /// life, so a new socket of the account starts where its last one stopped.
    emote_sent_at: BTreeMap<String, Vec<i64>>,
}

impl Spectate {
    fn new() -> Spectate {
        Spectate {
            records: PerPlayer::new(VecDeque::new(), VecDeque::new()),
            watchers: Vec::new(),
            encoded: 0,
            next_seq: 0,
            next_id: 0,
            timer: None,
            closed: false,
            emote_sent_at: BTreeMap::new(),
        }
    }
}

/// R1107000: closes the sockets of the watchers `MatchActor::spectate_let_go_finished` let go, each with
/// CLOSE_NORMAL. Called without the actor's lock, which each socket's close handler takes.
fn close_finished_watchers(watchers: Vec<Watcher>) {
    for watcher in watchers {
        if watcher.socket.is_open() {
            watcher
                .socket
                .close(Some(CLOSE_NORMAL), Some(MATCH_OVER_CLOSE_REASON));
        }
    }
}

/// Why `MatchActor::attach_watcher` turned a watcher away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchRefused {
    Full,
    Closed,
}

impl WatchRefused {
    pub fn message(self) -> &'static str {
        match self {
            WatchRefused::Full => "this match already has as many watchers as it takes",
            WatchRefused::Closed => "this match cannot be watched",
        }
    }
}

/// B50: makes room for a watcher socket of the account `of_account` picks out, on a match or a co-op game. A
/// newer socket takes its older one's place (answered for the caller to close); else a full match is `Full`.
pub(crate) fn make_room<W>(
    watchers: &mut Vec<W>,
    of_account: impl Fn(&W) -> bool,
) -> Result<Option<W>, WatchRefused> {
    let replaced = watchers.iter().position(of_account).map(|at| watchers.remove(at));
    if replaced.is_none() && watchers.len() >= SPECTATORS_PER_MATCH {
        return Err(WatchRefused::Full);
    }
    Ok(replaced)
}

/// B50, B46: sends each revoked watcher's open socket `forbidden` and closes it with R148's 4403, off the
/// lock.
pub(crate) fn refuse_watchers<'a>(sockets: impl IntoIterator<Item = &'a Socket>) {
    let refusal = encode(&error_message(
        SocketErrorCode::Forbidden,
        WATCH_NOT_ALLOWED,
        None,
    ));
    for socket in sockets {
        if socket.is_open() {
            socket.send(&refusal);
            socket.close(Some(WS_CLOSE.forbidden), Some(WATCH_NOT_ALLOWED));
        }
    }
}

impl MatchActor {
    /// B50: `profile_id`'s watcher socket on the seat `home`'s account plays. Hellos are answered (R1103000),
    /// emotes relayed under `name` (R2990000), other frames count against its malformed budget (R2609000).
    pub fn attach_watcher(
        &self,
        home: PlayerId,
        profile_id: &str,
        name: &str,
        socket: Socket,
    ) -> Result<(), WatchRefused> {
        // R2990001: the watcher's own hand, the same on every socket of the account.
        let hand = deal_spectator_emote_hand(&self.shared.match_row.seed, profile_id);
        let (id, replaced, done) = {
            let mut core = self.lock();
            if core.host.is_stopped() || core.host.is_voided() || core.spectate.closed {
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
            core.spectate.watchers.push(Watcher {
                id,
                profile_id: profile_id.to_string(),
                name: name.to_string(),
                home,
                socket: socket.clone(),
                sent: None,
                card_picks_sent: BTreeSet::new(),
                guard: SeatGuard::default(),
                emote_hand: hand.clone(),
            });
            (id, replaced, done)
        };

        let actor = Arc::downgrade(&self.shared);
        let heard = actor.clone();
        socket.attach(SocketHandlers {
            // B50: nothing a watcher sends reaches the reducer. R1103000: a hello is answered; R2990000:
            // an emote is relayed; R2609000: junk counts against the malformed budget.
            message: Box::new(move |text: String| {
                let Some(shared) = heard.upgrade() else { return };
                let actor = MatchActor { shared };
                match parse_watch_frame(&text) {
                    WatchFrame::Hello => actor.answer_watcher_hello(id),
                    WatchFrame::Emote(emote) => actor.relay_spectator_emote(id, emote),
                    WatchFrame::Malformed(reason) => actor.note_watcher_junk(id, Some(&reason)),
                    WatchFrame::Junk => actor.note_watcher_junk(id, None),
                }
            }),
            close: Box::new(move || {
                if let Some(shared) = actor.upgrade() {
                    MatchActor { shared }.detach_watcher(id);
                }
            }),
        });
        let replacing = replaced.is_some();
        if let Some(previous) = replaced {
            // Already out of the list, so its close handler finds nothing to take off.
            // R7241000: the replaced watcher stops in `elsewhere` on this code instead of
            // reopening, as a replaced seat does (R3767000).
            previous
                .socket
                .close(Some(SEAT_TAKEN_CLOSE_CODE), Some(SEAT_TAKEN_CLOSE_REASON));
        }
        close_finished_watchers(done);
        // A socket that went before its handler was in has no close left to run.
        if !socket.is_open() {
            self.detach_watcher(id);
            return Ok(());
        }

        let mut core = self.lock();
        // R1834002: the seats' loadouts before any view, as a seat's socket has them.
        socket.send(encode(&loadouts_message(&self.shared.loadouts)));
        socket.send(encode(&spectator_hand_message(&hand)));
        // R10040000: the heroes both seats wear, with no emote hand: a watcher's own is the one above.
        socket.send(encode(&self.portraits_with(&[])));
        // The newcomer's first view, when one is already SPECTATE_DELAY_MS old.
        self.spectate_flush(&mut core, now_ms());
        if !replacing {
            self.push_watchers(&core);
        }
        tracing::info!(event = "match.watcher.attached", matchId = %self.match_id_str(), home = %home, watchers = core.spectate.watchers.len());
        // R1107000: the newcomer's first view may be the finished match's last; it then goes at once.
        let done = self.spectate_let_go_finished(&mut core);
        drop(core);
        close_finished_watchers(done);
        Ok(())
    }

    pub fn watcher_count(&self) -> usize {
        self.lock().spectate.watchers.len()
    }

    /// R6024000: a dev's look at the seat that began in `home`, as a watcher of it is shown it at `now`:
    /// whether the match has a result, and the newest recorded view at least `SPECTATE_DELAY_MS` old (its
    /// frame's `view`, `legal: []`, no forecast) with when its state was reached, `None` before one is that
    /// old. `None` outright once the match can no longer be watched (stopped, voided or its spectate
    /// closed), as a watcher's attach is refused. It reads alone: it adds no watcher, sends nothing and arms
    /// nothing, so the watcher count, B51's `watchers` frame and the records' pruning are as they were.
    pub fn dev_look(&self, home: PlayerId, now: i64) -> Option<DevLook> {
        let core = self.lock();
        if core.host.is_stopped() || core.host.is_voided() || core.spectate.closed {
            return None;
        }
        let shown = core.spectate.records[home]
            .iter()
            .rev()
            .find(|record| record.shown_at + SPECTATE_DELAY_MS <= now)
            .and_then(|record| {
                let view = match &record.body {
                    FrameBody::View(view) => serde_json::to_value(view.as_ref()).ok()?,
                    FrameBody::Encoded(text) => serde_json::from_str::<serde_json::Value>(text)
                        .ok()?
                        .get("view")?
                        .clone(),
                };
                Some((record.shown_at, view))
            });
        Some(DevLook {
            finished: core.host.finished_at().is_some(),
            shown,
        })
    }

    /// B50, B46: revokes matching watchers (watching off, unfriended, blocked): `forbidden`, then R148's
    /// 4403; updates the players' count (B51). Answers how many.
    pub fn revoke_watchers(&self, revoked: &dyn Fn(&str, &str) -> bool) -> usize {
        let gone: Vec<Watcher> = {
            let mut core = self.lock();
            let (first, second) = &self.shared.seats;
            let friend_of = |home: PlayerId| {
                [first, second]
                    .into_iter()
                    .find(|seat| seat.player == home)
                    .map(|seat| seat.profile_id.as_str())
            };
            let (gone, kept): (Vec<Watcher>, Vec<Watcher>) = std::mem::take(&mut core.spectate.watchers)
                .into_iter()
                .partition(|watcher| {
                    friend_of(watcher.home).is_some_and(|friend| revoked(&watcher.profile_id, friend))
                });
            core.spectate.watchers = kept;
            if !gone.is_empty() && !core.host.is_stopped() {
                tracing::info!(event = "match.watcher.revoked", matchId = %self.match_id_str(), revoked = gone.len(), watchers = core.spectate.watchers.len());
                self.push_watchers(&core);
            }
            gone
        };
        // Already out of the list, so their close handlers find nothing to take off.
        refuse_watchers(gone.iter().map(|watcher| &watcher.socket));
        gone.len()
    }

    /// R1103000: a watcher's later hello is answered with its last view again (R1441's probe). R1834003: no
    /// loadouts ride with it. R2609000: at most once per `WATCH_HELLO_INTERVAL_MS`; a hello that finds no
    /// view starts no interval.
    fn answer_watcher_hello(&self, id: u64) {
        let mut core = self.lock();
        if core.host.is_stopped() || core.spectate.closed {
            return;
        }
        let Spectate {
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
        // R2609000: one answer per WATCH_HELLO_INTERVAL_MS. The watcher's id is its one generation
        // (R2686000 gives a seat's socket the same gate).
        if !watcher.guard.hello_answer_allowed(id, now_ms()) {
            return;
        }
        watcher.socket.send(record.text(encoded));
    }

    /// R2609000: a watcher frame that is neither a hello nor an emote counts against its own
    /// `MALFORMED_FRAMES_PER_WINDOW` (R835002); R2990000: an emote naming no pool id counts too, and is
    /// answered `malformed` with `answer` first. Past the budget the socket is closed with 1008 (B51).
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
        tracing::warn!(event = "match.watcher.flooded", matchId = %self.match_id_str());
        // The close calls `detach_watcher` back, which takes the actor's lock.
        socket.close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
    }

    /// R2990000: watcher `id`'s emote. R2990001: one its hand does not hold is dropped silently, and
    /// R2990002: so is one past its limit (`SPECTATOR_EMOTE_LIMITS`), spending nothing. One let through goes
    /// out live as `spectatorEmote` to each player's socket and every other watcher, and (R2990003) to none
    /// that blocks it or is blocked by it (`send_spectator_emote`, off the lock). It is never queued: no
    /// reducer, log, hash, record, telemetry, persona (R645) or card that hears emotes (R1127) sees it.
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
                tracing::warn!(event = "match.spectator_emote.outside_hand", matchId = %self.match_id_str(), emote = %emote);
                return;
            }
            let sender_id = watcher.profile_id.clone();
            let frame = encode(&spectator_emote_message(&watcher.name, emote));
            if !spectator_emote_allowed(&mut core.spectate.emote_sent_at, &sender_id, now_ms()) {
                return;
            }
            let (first, second) = &self.shared.seats;
            let players = [first, second].into_iter().filter_map(|seat| {
                core.sockets[seat.player]
                    .as_ref()
                    .map(|socket| (seat.profile_id.clone(), socket.clone()))
            });
            let watchers = core
                .spectate
                .watchers
                .iter()
                .filter(|other| other.id != id)
                .map(|other| (other.profile_id.clone(), other.socket.clone()));
            let recipients: Vec<(String, Socket)> = players.chain(watchers).collect();
            (sender_id, frame, recipients)
        };
        tokio::spawn(send_spectator_emote(
            self.shared.deps.clone(),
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
        tracing::info!(event = "match.watcher.detached", matchId = %self.match_id_str(), watchers = core.spectate.watchers.len());
        self.push_watchers(&core);
    }

    fn push_watchers(&self, core: &Core) {
        let frame = watchers_frame(core.spectate.watchers.len());
        for home in PLAYERS {
            self.send_text_to_home(core, home, &frame);
        }
    }

    /// B51: the watcher count, 0 included, to the account that began in `home`: what its socket missed.
    fn push_watchers_to(&self, core: &Core, home: PlayerId) {
        let count = core.spectate.watchers.len();
        self.send_text_to_home(core, home, &watchers_frame(count));
    }

    fn send_text_to_home(&self, core: &Core, home: PlayerId, text: &str) {
        if let Some(socket) = &core.sockets[home]
            && socket.is_open()
        {
            socket.send(text);
        }
    }

    fn spectate_record(&self) {
        let mut core = self.lock();
        self.spectate_record_in(&mut core, &mut PerPlayer::new(None, None));
    }

    /// B50: records each seat's view of the state as it stands, its clock as its player was shown, and
    /// sends whatever has come due. `pushed` holds the views the machine just sent; it builds only for a
    /// seat sent none.
    fn spectate_record_in(&self, core: &mut Core, pushed: &mut PerPlayer<Option<Box<PlayerView>>>) {
        if core.spectate.closed {
            return;
        }
        let now = now_ms();
        for home in PLAYERS {
            let view = match pushed[home].take() {
                Some(view) => view,
                None => Box::new(self.view_of(core, playing(core, home))),
            };
            let shown = shown_defs(&view, &self.shared.dealt_cards);
            let seq = core.spectate.next_seq;
            core.spectate.next_seq += 1;
            core.spectate.records[home].push_back(SpectateFrame {
                seq,
                shown_at: now,
                body: FrameBody::View(view),
                shown,
            });
        }
        self.spectate_flush(core, now);
    }

    /// Sends each watcher, oldest first, every view that has come due (SPECTATE_DELAY_MS after its state)
    /// and not yet had; then drops views older than the newest due one, and arms the wait for the next.
    fn spectate_flush(&self, core: &mut Core, now: i64) {
        let Spectate {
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
                // R1834003: the card picks of what this view newly shows, after it.
                send_cards_due(
                    &watcher.socket,
                    &record.shown,
                    &self.shared.loadouts,
                    &mut watcher.card_picks_sent,
                );
            }
        }
        for home in PLAYERS {
            let record = &mut records[home];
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
            let actor = MatchActor { shared };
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

    /// R1107000, B51: removes watchers who received the final view of a finished match and updates counts.
    /// Returns them for `close_finished_watchers`; called after each `spectate_flush` that can send it.
    #[must_use]
    fn spectate_let_go_finished(&self, core: &mut Core) -> Vec<Watcher> {
        if !core.host.is_finished() || core.spectate.closed {
            return Vec::new();
        }
        let records = &core.spectate.records;
        let (done, kept): (Vec<Watcher>, Vec<Watcher>) = std::mem::take(&mut core.spectate.watchers)
            .into_iter()
            .partition(|watcher| {
                records[watcher.home]
                    .back()
                    .is_some_and(|last| watcher.sent == Some(last.seq))
            });
        core.spectate.watchers = kept;
        if !done.is_empty() && !core.host.is_stopped() {
            tracing::info!(event = "match.watcher.finished", matchId = %self.match_id_str(), finished = done.len(), watchers = core.spectate.watchers.len());
            self.push_watchers(core);
        }
        done
    }

    /// The actor stops or the match is voided: every watcher's socket closes with `code` and `reason`.
    fn spectate_close(&self, code: u16, reason: &str) {
        let watchers = {
            let mut core = self.lock();
            let spectate = &mut core.spectate;
            spectate.closed = true;
            if let Some((armed, _)) = spectate.timer.take() {
                armed.cancel();
            }
            spectate.records = PerPlayer::new(VecDeque::new(), VecDeque::new());
            std::mem::take(&mut spectate.watchers)
        };
        for watcher in watchers {
            if watcher.socket.is_open() {
                watcher.socket.close(Some(code), Some(reason));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B50: a newer socket takes its older one's place, even in a full match; another account finds room
    /// only below SPECTATORS_PER_MATCH.
    #[test]
    fn a_newer_socket_of_the_account_takes_its_place_and_a_full_match_is_full() {
        let mut watchers: Vec<usize> = (0..SPECTATORS_PER_MATCH).collect();
        assert_eq!(make_room(&mut watchers, |watcher| *watcher == 0), Ok(Some(0)));
        assert_eq!(watchers.len(), SPECTATORS_PER_MATCH - 1);
        assert_eq!(make_room(&mut watchers, |_| false), Ok(None));
        watchers.push(SPECTATORS_PER_MATCH);
        assert_eq!(make_room(&mut watchers, |_| false), Err(WatchRefused::Full));
        assert_eq!(watchers.len(), SPECTATORS_PER_MATCH);
    }
}
