//! A friend's watch of a live lobby (R9939001), over `/ws/watch` as a 1v1's is: the lobby as it stood
//! `SPECTATE_DELAY_MS` ago, from one living seat, the friend's while they live. Which account may watch is
//! `social::watch`'s to say. This holds the watchers and what they are owed and touches no `BgState`; the actor
//! arms the wait, and closes the sockets handed back to it once its lock is let go.

use std::collections::VecDeque;
use std::sync::Arc;

use jackioh_run::battlegrounds::{BgFightView, BgPhase, BgState, BgView, BgWatchTurn, bg_living, bg_view};
use jackioh_shared::host::battlegrounds::{BgClientMessage, BgServerMessage};

use crate::actor::guard::SeatGuard;
use crate::actor::match_actor::{WatchRefused, make_room};
use crate::actor::ws_server::Socket;
use crate::battlegrounds::content;
use crate::battlegrounds::protocol::{encode, parse_message};
use crate::config::{BG_ACTIONS_PER_SECOND, SPECTATE_DELAY_MS};
use crate::social::watch::parse_watch_hello;

/// The lobby after a step, when it came to be so, and when its phase ends.
struct Shown {
    state: Arc<BgState>,
    at: i64,
    deadline: Option<i64>,
}

impl Shown {
    fn due(&self) -> i64 {
        self.at + SPECTATE_DELAY_MS
    }
}

struct Watcher {
    id: u64,
    profile_id: String,
    /// The friend's seat, and the living one shown.
    friend: usize,
    watching: usize,
    socket: Socket,
    guard: SeatGuard,
    /// What it was last sent.
    seen: Option<BgView>,
    fought: Option<(usize, i32)>,
    clock: Option<(i32, BgPhase, Option<i64>)>,
    /// It has had the end.
    done: bool,
}

impl Watcher {
    fn show(&mut self, shown: &Shown, now: i64) {
        let state = &shown.state;
        self.done = state.phase == BgPhase::Over;
        // The end is told from the friend's side, whoever was watched last.
        let seat = if self.done {
            self.friend
        } else {
            bg_living(state, self.watching, None).unwrap_or(self.watching)
        };
        self.watching = seat;
        let view = bg_view(state, content(), seat);
        if self.seen.as_ref() != Some(&view) {
            self.send(&BgServerMessage::Watch {
                view: Box::new(view.clone()),
            });
            self.seen = Some(view);
        }
        if self.fought != Some((seat, state.round))
            && let Some(fight) = BgFightView::of(state, seat)
        {
            self.send(&BgServerMessage::WatchFight {
                fight: Box::new(fight),
            });
            self.fought = Some((seat, state.round));
        }
        let clock = (state.round, state.phase, shown.deadline);
        if self.clock != Some(clock) {
            // As late as the rest, so the time left is what the player had.
            self.send(&BgServerMessage::Clock {
                now,
                deadline: shown.deadline.map(|ends| ends + SPECTATE_DELAY_MS),
            });
            self.clock = Some(clock);
        }
    }

    fn turn(&mut self, turn: BgWatchTurn, shown: Option<&Shown>, now: i64) {
        let Some(shown) = shown else { return };
        if let Some(seat) = bg_living(&shown.state, self.watching, Some(turn)) {
            self.watching = seat;
            self.show(shown, now);
        }
    }

    fn send(&self, message: &BgServerMessage) {
        if self.socket.is_open() {
            self.socket.send(encode(message));
        }
    }
}

#[derive(Default)]
pub(super) struct Spectate {
    /// The newest state at least `SPECTATE_DELAY_MS` old and every one since; without a watcher, the newest alone.
    record: VecDeque<Shown>,
    watchers: Vec<Watcher>,
    next_id: u64,
}

impl Spectate {
    pub(super) fn record(&mut self, state: &Arc<BgState>, deadline: Option<i64>, now: i64) {
        if self
            .record
            .back()
            .is_some_and(|last| Arc::ptr_eq(&last.state, state))
        {
            return;
        }
        self.record.push_back(Shown {
            state: Arc::clone(state),
            at: now,
            deadline,
        });
        self.trim(now);
    }

    /// The phase's clock starts after its first state is recorded.
    pub(super) fn clock(&mut self, deadline: Option<i64>) {
        let phase = |shown: &Shown| (shown.state.round, shown.state.phase);
        let Some(newest) = self.record.back().map(phase) else {
            return;
        };
        for shown in self.record.iter_mut().filter(|shown| phase(shown) == newest) {
            shown.deadline = deadline;
        }
    }

    fn trim(&mut self, now: i64) {
        while self.record.len() > 1 && (self.watchers.is_empty() || self.record[1].due() <= now) {
            self.record.pop_front();
        }
    }

    /// Its id, and the account's older socket, which it replaces (R7241000).
    pub(super) fn join(
        &mut self,
        profile_id: &str,
        friend: usize,
        socket: Socket,
    ) -> Result<(u64, Option<Socket>), WatchRefused> {
        let replaced = make_room(&mut self.watchers, |watcher| watcher.profile_id == profile_id)?;
        let id = self.next_id;
        self.next_id += 1;
        self.watchers.push(Watcher {
            id,
            profile_id: profile_id.to_string(),
            friend,
            // A second socket goes on with the player the first one watched.
            watching: replaced
                .as_ref()
                .filter(|old| old.friend == friend)
                .map_or(friend, |old| old.watching),
            socket,
            guard: SeatGuard::of(BG_ACTIONS_PER_SECOND),
            seen: None,
            fought: None,
            clock: None,
            done: false,
        });
        Ok((id, replaced.map(|old| old.socket)))
    }

    pub(super) fn leave(&mut self, id: u64) {
        self.watchers.retain(|watcher| watcher.id != id);
    }

    pub(super) fn count(&self) -> usize {
        self.watchers.len()
    }

    pub(super) fn clear(&mut self) -> Vec<Socket> {
        self.record.clear();
        self.watchers.drain(..).map(|watcher| watcher.socket).collect()
    }

    /// Sends everyone what has come due, and answers the sockets that have had the end, to be closed.
    pub(super) fn flush(&mut self, now: i64) -> Vec<Socket> {
        self.trim(now);
        if let Some(shown) = self.record.front().filter(|shown| shown.due() <= now) {
            for watcher in &mut self.watchers {
                watcher.show(shown, now);
            }
        }
        self.watchers
            .extract_if(.., |watcher| watcher.done)
            .map(|watcher| watcher.socket)
            .collect()
    }

    /// When someone is next owed something.
    pub(super) fn next_due(&self, now: i64) -> Option<i64> {
        if self.watchers.is_empty() {
            return None;
        }
        self.record.iter().map(Shown::due).find(|due| *due > now)
    }

    /// A watcher's frame: a hello is answered with what it was last sent (R1103000), a turn with the next living
    /// player. Anything else counts as malformed (R2609000), and past that budget the socket is answered, to be closed.
    pub(super) fn heard(&mut self, id: u64, text: &str, now: i64) -> Option<Socket> {
        let shown = self.record.front().filter(|shown| shown.due() <= now);
        let watcher = self.watchers.iter_mut().find(|watcher| watcher.id == id)?;
        if parse_watch_hello(text).is_ok() {
            if watcher.guard.hello_answer_allowed(id, now)
                && let Some(shown) = shown
            {
                (watcher.seen, watcher.fought, watcher.clock) = (None, None, None);
                watcher.show(shown, now);
            }
            return None;
        }
        if let Ok(BgClientMessage::Watch { turn }) = parse_message(text) {
            if watcher.guard.action_allowed(now) {
                watcher.turn(turn, shown, now);
            }
            return None;
        }
        watcher.guard.note_malformed(now).then(|| watcher.socket.clone())
    }

    /// Takes out the watchers `revoked(the watcher's account, the friend's seat)` names (R9939001).
    pub(super) fn revoke(&mut self, revoked: impl Fn(&str, usize) -> bool) -> Vec<Socket> {
        self.watchers
            .extract_if(.., |watcher| revoked(&watcher.profile_id, watcher.friend))
            .map(|watcher| watcher.socket)
            .collect()
    }
}
