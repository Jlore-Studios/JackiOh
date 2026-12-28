//! The abuse guards a person's socket stands behind (SPEC §9.8): `SeatGuard`, one per human seat of the 1v1
//! and co-op actors (§13.9; R137, R835000, R835002, R2686000) and per watcher (R2609000), and `HelloGate`,
//! which `/ws/duos` and `/ws/watch` hold a socket behind until its hello (R835002). Numbers: `crate::config`.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde_json::json;
use tokio::sync::Notify;

use crate::actor::contracts::SocketHandlers;
use crate::actor::protocol::{SocketErrorCode, encode, error_message};
use crate::actor::ws_server::Socket;
use crate::api::http::{lock, log_alert};
use crate::app::now_ms;
use crate::config::{
    MALFORMED_FRAMES_PER_WINDOW, MATCH_ACTIONS_PER_SECOND, REJECTION_ALERT_THRESHOLD,
    REJECTION_ALERT_WINDOW_MS, WATCH_HELLO_INTERVAL_MS, WS_IDLE_TIMEOUT_SECONDS,
};

/// §9.8: the action flood limit, measured over this window.
pub const FLOOD_WINDOW_MS: i64 = 1000;

/// R835002 (CLAUDE.md rule 9: wire vocabulary, not a tuned number): RFC 6455's policy violation, sent when
/// a seat's malformed frames cross `MALFORMED_FRAMES_PER_WINDOW`.
pub const CLOSE_POLICY_VIOLATED: u16 = 1008;

fn prune(window: &mut VecDeque<i64>, now: i64, span: i64) {
    while window.front().is_some_and(|at| *at <= now - span) {
        window.pop_front();
    }
}

pub struct SeatGuard {
    actions_per_second: usize,
    actions: VecDeque<i64>,
    rejections: VecDeque<i64>,
    alerted: bool,
    malformed: VecDeque<i64>,
    /// R2609000, R2686000: the generation a hello was last answered for, and when (a watcher's id, or a
    /// seat's attach count).
    hello_answered: Option<(u64, i64)>,
}

impl Default for SeatGuard {
    fn default() -> Self {
        Self::of(MATCH_ACTIONS_PER_SECOND)
    }
}

impl SeatGuard {
    pub fn of(actions_per_second: usize) -> Self {
        Self {
            actions_per_second,
            actions: VecDeque::new(),
            rejections: VecDeque::new(),
            alerted: false,
            malformed: VecDeque::new(),
            hello_answered: None,
        }
    }

    /// §9.8 action flood limit (R109), one window per seat (SPEC §11 R137, §5.1), so a flooder cannot spend
    /// the opponent's budget. R157 does the same per account in `api/http.rs`.
    pub fn action_allowed(&mut self, now: i64) -> bool {
        prune(&mut self.actions, now, FLOOD_WINDOW_MS);
        if self.actions.len() >= self.actions_per_second {
            return false;
        }
        self.actions.push_back(now);
        true
    }

    /// R835000: counts a refused action; returns the count when the seat first crosses the alert threshold.
    pub fn note_rejection(&mut self, now: i64) -> Option<usize> {
        prune(&mut self.rejections, now, REJECTION_ALERT_WINDOW_MS);
        self.rejections.push_back(now);
        if self.rejections.len() > REJECTION_ALERT_THRESHOLD && !self.alerted {
            self.alerted = true;
            Some(self.rejections.len())
        } else {
            None
        }
    }

    /// R835002: counts a malformed frame; `true` once past `MALFORMED_FRAMES_PER_WINDOW`: a flooder.
    pub fn note_malformed(&mut self, now: i64) -> bool {
        prune(&mut self.malformed, now, REJECTION_ALERT_WINDOW_MS);
        self.malformed.push_back(now);
        self.malformed.len() > MALFORMED_FRAMES_PER_WINDOW
    }

    /// R2609000, R2686000: `true`, and `now` kept, unless a hello of this `generation` was answered less than
    /// `WATCH_HELLO_INTERVAL_MS` ago, so a flood costs one view per interval. A seat's queued hellos coalesce
    /// first (R835001).
    pub fn hello_answer_allowed(&mut self, generation: u64, now: i64) -> bool {
        if self
            .hello_answered
            .is_some_and(|(last, at)| last == generation && now - at < WATCH_HELLO_INTERVAL_MS)
        {
            return false;
        }
        self.hello_answered = Some((generation, now));
        true
    }
}

/// R835000: raises `match.rejections.unusual` (§9.8) for `profile_id`'s `rejected` refusals.
pub fn alert_unusual_rejections(match_id: &str, profile_id: &str, rejected: usize) {
    log_alert(
        "match.rejections.unusual",
        json!({
            "profileId": profile_id,
            "matchId": match_id,
            "rejected": rejected,
            "windowMs": REJECTION_ALERT_WINDOW_MS,
        }),
    );
}

struct GateState<H> {
    hello: Option<H>,
    closed: bool,
    /// The socket's own malformed budget: no seat is known before the hello.
    guard: SeatGuard,
}

struct Gate<H> {
    state: Mutex<GateState<H>>,
    heard: Notify,
    socket: Socket,
    parse: fn(&str) -> Result<H, String>,
}

impl<H> Gate<H> {
    fn receive(&self, text: &str) {
        let mut state = lock(&self.state);
        // B50: after the hello nothing the socket sends is read.
        if state.hello.is_some() || state.closed {
            return;
        }
        match (self.parse)(text) {
            Ok(hello) => {
                state.hello = Some(hello);
                drop(state);
                self.heard.notify_one();
            }
            Err(reason) => {
                let spent = state.guard.note_malformed(now_ms());
                // The close calls `closed` back, which takes this lock.
                drop(state);
                self.socket
                    .send(encode(&error_message(SocketErrorCode::Malformed, &reason, None)));
                if spent {
                    self.socket
                        .close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
                }
            }
        }
    }

    fn closed(&self) {
        lock(&self.state).closed = true;
        self.heard.notify_one();
    }
}

/// The socket's handlers until its owner attaches it: they keep the first hello and answer every other frame
/// `malformed`, closing with 1008 past `MALFORMED_FRAMES_PER_WINDOW` (R835002). They hold the gate weakly.
pub struct HelloGate<H> {
    gate: Arc<Gate<H>>,
}

impl<H: Clone + Send + 'static> HelloGate<H> {
    /// Installs the gate's handlers on `socket`; call before the transport delivers any frame.
    pub fn install(socket: &Socket, parse: fn(&str) -> Result<H, String>) -> HelloGate<H> {
        let gate = Arc::new(Gate {
            state: Mutex::new(GateState {
                hello: None,
                closed: false,
                guard: SeatGuard::default(),
            }),
            heard: Notify::new(),
            socket: socket.clone(),
            parse,
        });
        let on_message: Weak<Gate<H>> = Arc::downgrade(&gate);
        let on_close = on_message.clone();
        socket.attach(SocketHandlers {
            message: Box::new(move |text: String| {
                if let Some(gate) = on_message.upgrade() {
                    gate.receive(&text);
                }
            }),
            close: Box::new(move || {
                if let Some(gate) = on_close.upgrade() {
                    gate.closed();
                }
            }),
        });
        HelloGate { gate }
    }

    pub async fn wait(&self) -> Option<H> {
        let limit = Duration::from_secs(u64::try_from(WS_IDLE_TIMEOUT_SECONDS).unwrap_or(0));
        let heard = tokio::time::timeout(limit, async {
            loop {
                let notified = self.gate.heard.notified();
                {
                    let state = lock(&self.gate.state);
                    if let Some(hello) = &state.hello {
                        return Some(hello.clone());
                    }
                    if state.closed {
                        return None;
                    }
                }
                notified.await;
            }
        })
        .await;
        heard.unwrap_or(None)
    }
}
