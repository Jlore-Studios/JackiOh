//! A Battlegrounds lobby's host decisions (SPEC §18.1, §18.11; R9256000, R9256001): when a phase ends, when the
//! bots act, and when a seat goes to a bot and back. It holds no `BgState`: the host tells it the facts after
//! each step, because a step needs a secret salt and a phase's end is blocking work. The socket's frames too.

use jackioh_engine::PlayerId;
use jackioh_run::battlegrounds::combat::{CombatInput, CombatResult};
use jackioh_run::battlegrounds::{BgAction, BgFoe, BgPace, BgPhase, BgState, BgView, bg_shop_seconds};
use jackioh_run::config::{BG_COMBAT_SECONDS_MAX, BG_HERO_SECONDS};
use serde::{Deserialize, Serialize};

use super::timer::{Countdown, Fx, TimerCommand, TimerKey};
use crate::config::{
    BG_BOT_INTERVAL_MS, BG_PLAYBACK_ATTACK_MS, BG_PLAYBACK_LEAD_MS, BG_TAKEOVER_STRENGTH,
    DISCONNECT_GRACE_SECONDS, MS_PER_SECOND,
};

/// A seat as the machine reads it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BgSeatFacts {
    pub alive: bool,
    pub ready: bool,
    /// A bot plays it now.
    pub bot: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BgFacts {
    pub round: i32,
    pub phase: BgPhase,
    pub pace: BgPace,
    pub seats: Vec<BgSeatFacts>,
    /// The attacks of the round's longest fight.
    pub attacks: i32,
}

impl BgFacts {
    pub fn of(state: &BgState) -> BgFacts {
        BgFacts {
            round: state.round,
            phase: state.phase,
            pace: state.pace,
            seats: state
                .seats
                .iter()
                .map(|own| BgSeatFacts {
                    alive: own.alive(),
                    ready: own.ready,
                    bot: own.bot.is_some(),
                })
                .collect(),
            attacks: state
                .fights
                .iter()
                .map(|fight| fight.result.attacks)
                .max()
                .and_then(|attacks| i32::try_from(attacks).ok())
                .unwrap_or(0),
        }
    }

    fn phase_ms(&self) -> i64 {
        match self.phase {
            BgPhase::Hero => i64::from(BG_HERO_SECONDS) * MS_PER_SECOND,
            BgPhase::Shop => i64::from(bg_shop_seconds(self.round, self.pace)) * MS_PER_SECOND,
            BgPhase::Combat => (BG_PLAYBACK_LEAD_MS + i64::from(self.attacks) * BG_PLAYBACK_ATTACK_MS)
                .min(i64::from(BG_COMBAT_SECONDS_MAX) * MS_PER_SECOND),
            BgPhase::Over => 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgHostEvent {
    /// The first: clocks start, and the grace of everyone not here (R744).
    Arm,
    Attached {
        seat: usize,
    },
    Left {
        seat: usize,
    },
    /// The lobby after a step, or after several.
    Stepped {
        facts: BgFacts,
    },
    TimerFired {
        key: TimerKey,
        id: u32,
    },
    Stop,
}

/// What the host does, in order. After every one but `Timer` and `Clock` it answers with `Stepped`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgHostOutput {
    Timer {
        command: TimerCommand,
    },
    /// Play what the bots have left of the phase, then end it.
    EndPhase,
    /// Nobody can come back to play: play the lobby to its end.
    PlayOut,
    Seat {
        seat: usize,
        bot: Option<usize>,
    },
    /// One action of each bot.
    Bots,
    /// Tell every seat the phase's deadline.
    Clock,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Person {
    /// Dealt to a person, whoever plays it now.
    person: bool,
    connected: bool,
    grace: Countdown,
    /// The grace ran out: a bot takes the seat as the next shop starts.
    lapsed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BgHost {
    seats: Vec<Person>,
    facts: BgFacts,
    /// The round and phase the clock runs for, and those it asked to end.
    running: Option<(i32, BgPhase)>,
    ending: Option<(i32, BgPhase)>,
    clock: Countdown,
    bots: Countdown,
    stopped: bool,
    fx: Fx,
    #[serde(skip)]
    out: Vec<BgHostOutput>,
}

impl BgHost {
    /// `people` says of each seat whether it was dealt to a person.
    pub fn new(people: &[bool], facts: BgFacts) -> BgHost {
        BgHost {
            seats: people
                .iter()
                .map(|person| Person {
                    person: *person,
                    ..Person::default()
                })
                .collect(),
            facts,
            ..BgHost::default()
        }
    }

    pub fn step(&mut self, event: BgHostEvent, now: i64) -> Vec<BgHostOutput> {
        let settled = self.facts.phase == BgPhase::Over
            && !matches!(event, BgHostEvent::Stepped { .. } | BgHostEvent::Stop);
        if self.stopped || settled {
            return Vec::new();
        }
        match event {
            BgHostEvent::Arm => {
                for seat in 0..self.seats.len() {
                    self.start_grace(seat, now);
                }
                self.on_facts(now);
            }
            BgHostEvent::Attached { seat } => self.on_attached(seat, now),
            BgHostEvent::Left { seat } => {
                if let Some(own) = self.seats.get_mut(seat) {
                    own.connected = false;
                }
                self.start_grace(seat, now);
            }
            BgHostEvent::Stepped { facts } => {
                self.facts = facts;
                self.on_facts(now);
            }
            BgHostEvent::TimerFired { key, id } => self.on_timer(key, id, now),
            BgHostEvent::Stop => {
                self.stopped = true;
                self.cancel_all();
            }
        }
        std::mem::take(&mut self.out)
    }

    /// When the phase ends unless everyone is Ready first; none once the game is over.
    pub fn deadline(&self) -> Option<i64> {
        self.clock.deadline
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// A living seat its person still plays, here or not.
    fn holds(&self, seat: usize) -> bool {
        self.seats.get(seat).is_some_and(|own| own.person)
            && self
                .facts
                .seats
                .get(seat)
                .is_some_and(|facts| facts.alive && !facts.bot)
    }

    fn on_attached(&mut self, seat: usize, now: i64) {
        let taken_over = self
            .facts
            .seats
            .get(seat)
            .is_some_and(|facts| facts.alive && facts.bot);
        let Some(own) = self.seats.get_mut(seat).filter(|own| own.person) else {
            return;
        };
        own.connected = true;
        own.lapsed = false;
        own.grace.cancel(TimerKey::BgGrace { seat }, &mut self.fx);
        self.flush();
        if taken_over {
            self.out.push(BgHostOutput::Seat { seat, bot: None });
        } else {
            self.settle(now);
        }
    }

    fn start_grace(&mut self, seat: usize, now: i64) {
        if !self.holds(seat) {
            return;
        }
        let own = &mut self.seats[seat];
        if own.connected || own.lapsed || own.grace.timer.is_some() {
            return;
        }
        let at = now + DISCONNECT_GRACE_SECONDS * MS_PER_SECOND;
        own.grace.timer = Some(self.fx.set(TimerKey::BgGrace { seat }, at));
        own.grace.deadline = Some(at);
        self.flush();
    }

    fn on_facts(&mut self, now: i64) {
        for seat in 0..self.seats.len() {
            if !self.holds(seat) {
                self.seats[seat]
                    .grace
                    .cancel(TimerKey::BgGrace { seat }, &mut self.fx);
            }
        }
        if self.facts.phase == BgPhase::Over {
            self.cancel_all();
            self.out.push(BgHostOutput::Clock);
            return;
        }
        let at = (self.facts.round, self.facts.phase);
        if self.running != Some(at) {
            self.running = Some(at);
            self.clock.cancel(TimerKey::BgPhase, &mut self.fx);
            self.bots.cancel(TimerKey::BgBots, &mut self.fx);
            let ends = now + self.facts.phase_ms();
            self.clock.timer = Some(self.fx.set(TimerKey::BgPhase, ends));
            self.clock.deadline = Some(ends);
            self.flush();
            if self.facts.phase == BgPhase::Shop {
                for seat in 0..self.seats.len() {
                    if self.holds(seat) && self.seats[seat].lapsed {
                        self.out.push(BgHostOutput::Seat {
                            seat,
                            bot: Some(BG_TAKEOVER_STRENGTH),
                        });
                    }
                }
            }
            self.out.push(BgHostOutput::Clock);
        }
        self.settle(now);
    }

    /// Ends the phase if it may end now, else sees that the bots have a timer while one has something to do.
    fn settle(&mut self, now: i64) {
        self.flush();
        let living = |facts: &BgFacts, seat: usize| facts.seats.get(seat).is_some_and(|own| own.alive);
        if !self
            .seats
            .iter()
            .enumerate()
            .any(|(seat, own)| own.person && living(&self.facts, seat))
        {
            self.end(BgHostOutput::PlayOut);
            return;
        }
        let mut held = (0..self.seats.len()).filter(|seat| self.holds(*seat)).peekable();
        let someone = held.peek().is_some();
        if someone && held.all(|seat| self.seats[seat].connected && self.facts.seats[seat].ready) {
            self.end(BgHostOutput::EndPhase);
            return;
        }
        let shopping = matches!(self.facts.phase, BgPhase::Hero | BgPhase::Shop);
        let busy = self
            .facts
            .seats
            .iter()
            .any(|own| own.alive && own.bot && !own.ready);
        if shopping && busy && self.bots.timer.is_none() {
            self.bots.timer = Some(self.fx.set(TimerKey::BgBots, now + BG_BOT_INTERVAL_MS));
            self.flush();
        }
    }

    /// Asks for each phase's end once.
    fn end(&mut self, output: BgHostOutput) {
        if self.ending != self.running {
            self.ending = self.running;
            self.out.push(output);
        }
    }

    fn on_timer(&mut self, key: TimerKey, id: u32, now: i64) {
        match key {
            TimerKey::BgPhase if self.clock.armed_by(id) => {
                self.clock.take_fired();
                self.end(BgHostOutput::EndPhase);
            }
            TimerKey::BgBots if self.bots.armed_by(id) => {
                self.bots.take_fired();
                if self.ending != self.running {
                    self.out.push(BgHostOutput::Bots);
                }
            }
            TimerKey::BgGrace { seat } => {
                if let Some(own) = self.seats.get_mut(seat).filter(|own| own.grace.armed_by(id)) {
                    own.grace = Countdown::default();
                    own.lapsed = true;
                    self.settle(now);
                }
            }
            _ => {}
        }
    }

    fn cancel_all(&mut self) {
        self.clock.cancel(TimerKey::BgPhase, &mut self.fx);
        self.bots.cancel(TimerKey::BgBots, &mut self.fx);
        for (seat, own) in self.seats.iter_mut().enumerate() {
            own.grace.cancel(TimerKey::BgGrace { seat }, &mut self.fx);
        }
        self.flush();
    }

    fn flush(&mut self) {
        let commands = self.fx.take();
        self.out.extend(
            commands
                .into_iter()
                .map(|command| BgHostOutput::Timer { command }),
        );
    }
}

// The frames of `/ws/battlegrounds` (R9256004)

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgClientMessage {
    /// The first frame, naming the game (else the one the account is in); later, a request for everything again.
    Hello {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        game_id: Option<String>,
    },
    /// Ready in a combat says its playback has been seen.
    Action { nonce: String, action: BgAction },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum BgErrorCode {
    Malformed,
    IllegalAction,
    /// The socket is refused, and closes.
    Forbidden,
    RateLimited,
    Internal,
}

/// The fight a seat is in: both warbands, which the client plays again (R9249009).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgFightView {
    pub round: i32,
    /// The combat's side the seat is.
    pub side: PlayerId,
    pub foe: BgFoe,
    pub input: CombatInput,
    pub result: CombatResult,
    /// What the loser takes.
    pub damage: i32,
}

impl BgFightView {
    /// None for a seat that fights nobody, one only copied as a ghost among them.
    pub fn of(state: &BgState, seat: usize) -> Option<BgFightView> {
        if state.phase != BgPhase::Combat {
            return None;
        }
        state.fights.iter().find_map(|fight| {
            let pair = fight.pair;
            let (side, foe) = if pair.a == seat {
                (
                    PlayerId::P1,
                    BgFoe {
                        seat: pair.b,
                        ghost: pair.ghost,
                    },
                )
            } else if pair.b == seat && !pair.ghost {
                (
                    PlayerId::P2,
                    BgFoe {
                        seat: pair.a,
                        ghost: false,
                    },
                )
            } else {
                return None;
            };
            Some(BgFightView {
                round: state.round,
                side,
                foe,
                input: fight.input.clone(),
                result: fight.result.clone(),
                damage: fight.damage,
            })
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgServerMessage {
    View {
        view: Box<BgView>,
    },
    /// As a combat starts, and to whoever comes back during one.
    Fight {
        fight: Box<BgFightView>,
    },
    /// When the phase ends unless everyone is Ready first, and the server's own time, both in epoch ms.
    Clock {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        deadline: Option<i64>,
    },
    Ack {
        nonce: String,
    },
    Error {
        code: BgErrorCode,
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        nonce: Option<String>,
    },
}

// What `GET /api/battlegrounds/lobbies/:code` answers (R9258000)

/// A seat of a custom lobby: a person's, a bot's, or with neither an empty one.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgLobbySeatView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub username: Option<String>,
    /// A bot's strength.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub bot: Option<usize>,
    pub ready: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgLobbyView {
    pub code: String,
    /// The path a link to it opens.
    pub link: String,
    pub seats: Vec<BgLobbySeatView>,
    pub pace: BgPace,
    /// The host's seat, and the reader's own: none for someone who only holds the code.
    pub host: Option<usize>,
    pub you: Option<usize>,
    pub started: bool,
    /// The game it plays now, for its people alone.
    pub game_id: Option<String>,
    /// When it closes unless something changes, in epoch ms. None of its games is cut short by it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub expires_at: i64,
}
