//! A ladder bot's emote persona (SPEC §9.9, R645, R1344; #638): rolls, trigger detection, caps,
//! and rate limit (`AI_PERSONAS`, `AI_EMOTE`).
//!
//! R645: cosmetic only. A persona reads nothing but the bot seat's redacted `PlayerView`, events
//! it carries, and its own injected rng, returning emote intents. It never touches game state, action
//! log, or search. R1344: every roll picks only from the bot seat's dealt hand, or sends nothing.
//! R643: `emote_gate` takes whole milliseconds, rounding `now + delay_ms` to nearest millisecond.
//!
//! R639000: a ladder bot is dealt its persona by `BOT_PERSONA_WEIGHTS` and waits out emotes inside
//! `BOT_EMOTE_DELAY_FIT` and `BOT_EMOTE_REPLY_DELAY_FIT` (`EmotePersona::with_delays`).
//!
//! The match host's machine holds one `EmotePersona` per bot that passes for a person (R1452) and rolls it
//! on its own stream (`{seed}:bot-persona:{home}`): each method takes the draws as `rng`, so the persona is
//! plain data and part of the host's checkpoint (the host contract).

use serde::{Deserialize, Serialize};

use jackioh_engine::Rng;
use jackioh_engine::wire::{
    EMOTE_IDS, EmoteId, GameEvent, Phase, PlayerId, PlayerView, SideView, emote_gate, hand_holds, opponent_of,
};

use crate::config::{
    AI_EMOTE, AI_PERSONAS, BOT_PERSONA_WEIGHTS, EmoteDelayFit, EmoteReplyKey, EmoteTrigger,
    PERSONA_DEAL_STEPS, PERSONA_NAMES, PersonaName, persona_spec,
};

pub const PRACTICE_EMOTE_DELAY: EmoteDelayFit = EmoteDelayFit {
    samples: 0,
    min_ms: AI_EMOTE.delay_min_ms,
    max_ms: AI_EMOTE.delay_max_ms,
};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AiEmote {
    pub emote: EmoteId,
    pub delay_ms: f64,
}

fn side_of(view: &PlayerView, seat: PlayerId) -> &SideView {
    if view.you.player == seat {
        &view.you
    } else {
        &view.opponent
    }
}

fn unit_count(side: &SideView) -> usize {
    side.units.iter().filter(|unit| unit.is_some()).count()
}

fn max_attack_of(side: &SideView) -> i32 {
    side.units
        .iter()
        .flatten()
        .fold(0, |top, unit| top.max(unit.attack))
}

fn hero_id(seat: PlayerId) -> String {
    format!("hero-{seat}")
}

/// R645: the weighted deal, one draw. A tutorial bot is always Silent instead.
pub fn pick_persona(rng: &mut dyn FnMut() -> f64) -> PersonaName {
    deal_by(rng, &AI_PERSONAS.map(|(_, spec)| spec.weight))
}

pub fn pick_bot_persona(rng: &mut dyn FnMut() -> f64) -> PersonaName {
    deal_by(rng, &BOT_PERSONA_WEIGHTS.weights)
}

fn deal_by(rng: &mut dyn FnMut() -> f64, weights: &[f64; 4]) -> PersonaName {
    // Whole-number thresholds keep 0.85 in Silent despite floating-point summation.
    let draw = (rng() * PERSONA_DEAL_STEPS).floor();
    let mut cumulative = 0.0;
    for (name, weight) in PERSONA_NAMES.iter().zip(weights) {
        cumulative += (weight * PERSONA_DEAL_STEPS).round();
        if draw < cumulative {
            return *name;
        }
    }
    // A hostile rng returning 1 cannot pick nothing: the last interval is closed from the left.
    PersonaName::Silent
}

fn pick_from(pool: &[EmoteId], rng: &mut dyn FnMut() -> f64) -> Option<EmoteId> {
    let drawn = (rng() * pool.len() as f64).floor();
    let last = pool.len().checked_sub(1)?;
    if drawn.is_nan() || drawn < 0.0 {
        return None;
    }
    pool.get((drawn as usize).min(last)).copied()
}

pub fn roll_delay(rng: &mut dyn FnMut() -> f64, window: &EmoteDelayFit) -> f64 {
    window.min_ms + rng() * (window.max_ms - window.min_ms)
}

pub fn pool_in_hand(pool: &[EmoteId], hand: &[EmoteId]) -> Vec<EmoteId> {
    pool.iter()
        .copied()
        .filter(|emote| hand_holds(hand, *emote))
        .collect()
}

/// R645 trigger roll, R1344 filtering the pool by `hand`. The draws are the chance, then the pick, then the
/// delay; a dash draws nothing. Caps and the rate limit are `EmotePersona`'s.
pub fn roll_for_trigger(
    persona: PersonaName,
    trigger: EmoteTrigger,
    rng: &mut dyn FnMut() -> f64,
    hand: &[EmoteId],
) -> Option<AiEmote> {
    roll_for_trigger_within(persona, trigger, rng, hand, &PRACTICE_EMOTE_DELAY)
}

pub fn roll_for_trigger_within(
    persona: PersonaName,
    trigger: EmoteTrigger,
    rng: &mut dyn FnMut() -> f64,
    hand: &[EmoteId],
    window: &EmoteDelayFit,
) -> Option<AiEmote> {
    let row = persona_spec(persona).trigger(trigger)?;
    if rng() >= row.chance {
        return None;
    }
    let emote = pick_from(&pool_in_hand(row.pool, hand), rng)?;
    Some(AiEmote {
        emote,
        delay_ms: roll_delay(rng, window),
    })
}

/// R645, R1344: the reply row a player's `emote` is answered as, or `None` (a yawn, a shrug, a thinking
/// face and a gasp earn none).
pub fn reply_key_of(emote: EmoteId) -> Option<EmoteReplyKey> {
    match emote {
        EmoteId::Greetings | EmoteId::Wave => Some(EmoteReplyKey::Greetings),
        EmoteId::WellPlayed
        | EmoteId::Thanks
        | EmoteId::Clap
        | EmoteId::ThumbsUp
        | EmoteId::Heart
        | EmoteId::Salute
        | EmoteId::Clover
        | EmoteId::VanillaNod
        | EmoteId::DfenderBlock
        | EmoteId::FelinorsPurr => Some(EmoteReplyKey::Compliment),
        EmoteId::Threaten
        | EmoteId::Laugh
        | EmoteId::WahWah
        | EmoteId::Angry
        | EmoteId::Fire
        | EmoteId::Skull
        | EmoteId::Cool
        | EmoteId::Party
        | EmoteId::Snail
        | EmoteId::GaryWink
        | EmoteId::TimmyDash
        | EmoteId::ShredderBeep
        | EmoteId::Crown
        | EmoteId::Treasure
        | EmoteId::SilasJuggle
        | EmoteId::FienderPounce
        | EmoteId::WagtoggleRoar
        | EmoteId::BigMaxBoom
        | EmoteId::TyrantGlare
        | EmoteId::StarshipLaunch
        | EmoteId::DoomsayerDoom
        | EmoteId::VoidStare => Some(EmoteReplyKey::Taunt),
        EmoteId::Oops | EmoteId::Sob | EmoteId::Facepalm | EmoteId::Sweat | EmoteId::Melting => {
            Some(EmoteReplyKey::Apology)
        }
        EmoteId::Yawn
        | EmoteId::Shrug
        | EmoteId::Thinking
        | EmoteId::Gasp
        | EmoteId::Popcorn
        | EmoteId::Coffee
        | EmoteId::Dice
        | EmoteId::MindBlown
        | EmoteId::YilegptThink => None,
    }
}

/// R645 reply roll, with R1344's hand filtering. An emote with no row draws nothing.
pub fn roll_for_reply(
    persona: PersonaName,
    emote: EmoteId,
    rng: &mut dyn FnMut() -> f64,
    hand: &[EmoteId],
) -> Option<(AiEmote, EmoteReplyKey)> {
    roll_for_reply_within(persona, emote, rng, hand, &PRACTICE_EMOTE_DELAY)
}

pub fn roll_for_reply_within(
    persona: PersonaName,
    emote: EmoteId,
    rng: &mut dyn FnMut() -> f64,
    hand: &[EmoteId],
    window: &EmoteDelayFit,
) -> Option<(AiEmote, EmoteReplyKey)> {
    let key = reply_key_of(emote)?;
    let row = persona_spec(persona).reply(key)?;
    if rng() >= row.chance {
        return None;
    }
    let picked = pick_from(&pool_in_hand(row.pool, hand), rng)?;
    Some((
        AiEmote {
            emote: picked,
            delay_ms: roll_delay(rng, window),
        },
        key,
    ))
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
struct Moment {
    active: PlayerId,
    phase: Phase,
}

fn send_instant(now: i64, delay_ms: f64) -> i64 {
    (now as f64 + delay_ms).round() as i64
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct EmotePersona {
    persona: PersonaName,
    seat: PlayerId,
    hand: Vec<EmoteId>,
    trigger_delay: EmoteDelayFit,
    reply_delay: EmoteDelayFit,
    #[cfg_attr(feature = "ts", ts(type = "Array<number>"))]
    sent_at: Vec<i64>,
    sent_match: usize,
    sent_own_turn: usize,
    sent_other_turn: usize,
    replies_used: Vec<EmoteReplyKey>,
    kills_this_turn: usize,
    big_play_rolled_turn: Option<i32>,
    long_turn_rolled_turn: Option<i32>,
    last_moment: Option<Moment>,
}

impl EmotePersona {
    /// A persona for `seat`, choosing within `hand` (`None`: the whole pool, `EMOTE_IDS`).
    pub fn new(persona: PersonaName, seat: PlayerId, hand: Option<Vec<EmoteId>>) -> Self {
        EmotePersona {
            persona,
            seat,
            hand: hand.unwrap_or_else(|| EMOTE_IDS.to_vec()),
            trigger_delay: PRACTICE_EMOTE_DELAY,
            reply_delay: PRACTICE_EMOTE_DELAY,
            sent_at: Vec::new(),
            sent_match: 0,
            sent_own_turn: 0,
            sent_other_turn: 0,
            replies_used: Vec::new(),
            kills_this_turn: 0,
            big_play_rolled_turn: None,
            long_turn_rolled_turn: None,
            last_moment: None,
        }
    }

    /// R639000: the persona, with its triggered emotes and replies waiting inside `trigger` and `reply`.
    pub fn with_delays(self, trigger: EmoteDelayFit, reply: EmoteDelayFit) -> Self {
        EmotePersona {
            trigger_delay: trigger,
            reply_delay: reply,
            ..self
        }
    }

    /// R677: a Glitch's swap moved the bot to the other engine seat.
    pub fn set_seat(&mut self, seat: PlayerId) {
        self.seat = seat;
    }

    /// R645's caps and R643's shared limiter; a blocked emote is dropped, never queued.
    fn admit(
        &mut self,
        roll: Option<AiEmote>,
        moment: Moment,
        now: i64,
        match_exempt: bool,
    ) -> Option<AiEmote> {
        let roll = roll?;
        let at = send_instant(now, roll.delay_ms);
        if moment.phase == Phase::Over {
            // R645 exempts a finished game from the caps, not from R643's rate limit.
            if !emote_gate(&self.sent_at, at).ok {
                return None;
            }
            self.sent_at.push(at);
            return Some(roll);
        }
        let caps = persona_spec(self.persona).caps;
        let own_turn = moment.active == self.seat;
        let (sent, cap) = if own_turn {
            (self.sent_own_turn, caps.own_turn)
        } else {
            (self.sent_other_turn, caps.other_turn)
        };
        if sent >= cap {
            return None;
        }
        if !match_exempt && self.sent_match >= caps.per_match {
            return None;
        }
        if !emote_gate(&self.sent_at, at).ok {
            return None;
        }
        if own_turn {
            self.sent_own_turn += 1;
        } else {
            self.sent_other_turn += 1;
        }
        if !match_exempt {
            self.sent_match += 1;
        }
        self.sent_at.push(at);
        Some(roll)
    }

    fn fire(
        &mut self,
        rng: &mut dyn FnMut() -> f64,
        trigger: EmoteTrigger,
        moment: Moment,
        now: i64,
        match_exempt: bool,
        out: &mut Vec<AiEmote>,
    ) {
        let roll = roll_for_trigger_within(self.persona, trigger, rng, &self.hand, &self.trigger_delay);
        if let Some(admitted) = self.admit(roll, moment, now, match_exempt) {
            out.push(admitted);
        }
    }

    pub fn on_events(
        &mut self,
        rng: &mut dyn FnMut() -> f64,
        fresh: &[GameEvent],
        prev: Option<&PlayerView>,
        view: &PlayerView,
        now: i64,
    ) -> Vec<AiEmote> {
        let mut out = Vec::new();
        let seat = self.seat;
        let foe = opponent_of(seat);
        let you = side_of(view, seat);
        let enemy = side_of(view, foe);
        let own_hero = hero_id(seat);
        let foe_hero = hero_id(foe);
        let moment = Moment {
            active: view.active,
            phase: view.phase,
        };
        self.last_moment = Some(moment);

        if prev.is_some_and(|prev| prev.mulligan.is_some()) && view.mulligan.is_none() {
            self.fire(rng, EmoteTrigger::MulliganEnd, moment, now, true, &mut out);
        }

        for event in fresh {
            match event {
                GameEvent::TurnStarted { player, .. } => {
                    if *player == seat {
                        self.sent_own_turn = 0;
                    } else {
                        self.sent_other_turn = 0;
                    }
                    self.kills_this_turn = 0;
                    if *player != seat {
                        continue;
                    }
                    let ahead = you.hero.health - enemy.hero.health >= AI_EMOTE.lead_health
                        || unit_count(you) >= unit_count(enemy) + AI_EMOTE.lead_units;
                    if ahead {
                        self.fire(rng, EmoteTrigger::TurnStartAhead, moment, now, false, &mut out);
                    }
                }
                GameEvent::Damage {
                    target_id, amount, ..
                } => {
                    if *target_id == foe_hero && *amount >= AI_EMOTE.big_hit {
                        self.fire(rng, EmoteTrigger::DealtBigHit, moment, now, false, &mut out);
                    }
                    if *target_id == own_hero && *amount >= AI_EMOTE.big_hit {
                        self.fire(rng, EmoteTrigger::TookBigHit, moment, now, false, &mut out);
                        self.fire(rng, EmoteTrigger::PlayerBigPlay, moment, now, false, &mut out);
                    }
                }
                GameEvent::HealthLost { player, amount } | GameEvent::Fatigue { player, amount, .. } => {
                    if *player == seat && *amount >= AI_EMOTE.big_hit {
                        self.fire(rng, EmoteTrigger::TookBigHit, moment, now, false, &mut out);
                    }
                }
                GameEvent::Destroyed {
                    controller,
                    attack,
                    killer_id,
                    ..
                } => {
                    if killer_id.is_none() {
                        continue;
                    }
                    if *controller == seat {
                        let top = prev.map_or(*attack, |prev| max_attack_of(side_of(prev, seat)));
                        if *attack >= top {
                            self.fire(rng, EmoteTrigger::LostTopUnit, moment, now, false, &mut out);
                        }
                        if view.active != seat {
                            self.kills_this_turn += 1;
                            if self.kills_this_turn >= AI_EMOTE.kills_for_big_play
                                && self.big_play_rolled_turn != Some(view.turn)
                            {
                                self.big_play_rolled_turn = Some(view.turn);
                                self.fire(rng, EmoteTrigger::PlayerBigPlay, moment, now, false, &mut out);
                            }
                        }
                    } else {
                        let top = prev.map_or(*attack, |prev| max_attack_of(side_of(prev, foe)));
                        if *attack >= top {
                            self.fire(rng, EmoteTrigger::KilledTopUnit, moment, now, false, &mut out);
                        }
                    }
                }
                GameEvent::GameOver { winner, .. } => match winner.player() {
                    // R645 exempts the end-of-match emotes from the match cap.
                    Some(player) if player == seat => {
                        self.fire(rng, EmoteTrigger::MatchWon, moment, now, true, &mut out);
                    }
                    Some(_) => self.fire(rng, EmoteTrigger::MatchLost, moment, now, true, &mut out),
                    None => {}
                },
                _ => {}
            }
        }
        out
    }

    /// R645: a player's emote may earn a reply, each reply row at most once a match, spent only when sent.
    pub fn on_player_emote(
        &mut self,
        rng: &mut dyn FnMut() -> f64,
        emote: EmoteId,
        now: i64,
    ) -> Vec<AiEmote> {
        let Some((roll, key)) =
            roll_for_reply_within(self.persona, emote, rng, &self.hand, &self.reply_delay)
        else {
            return Vec::new();
        };
        if self.replies_used.contains(&key) {
            return Vec::new();
        }
        let moment = self.last_moment.unwrap_or(Moment {
            active: opponent_of(self.seat),
            phase: Phase::Mulligan,
        });
        match self.admit(Some(roll), moment, now, false) {
            Some(admitted) => {
                self.replies_used.push(key);
                vec![admitted]
            }
            None => Vec::new(),
        }
    }

    pub fn on_player_turn_long(
        &mut self,
        rng: &mut dyn FnMut() -> f64,
        view: &PlayerView,
        now: i64,
    ) -> Vec<AiEmote> {
        let moment = Moment {
            active: view.active,
            phase: view.phase,
        };
        self.last_moment = Some(moment);
        if view.active == self.seat || self.long_turn_rolled_turn == Some(view.turn) {
            return Vec::new();
        }
        self.long_turn_rolled_turn = Some(view.turn);
        let roll = roll_for_trigger_within(
            self.persona,
            EmoteTrigger::PlayerTurnLong,
            rng,
            &self.hand,
            &self.trigger_delay,
        );
        self.admit(roll, moment, now, false).into_iter().collect()
    }
}

/// R5269000: a persona and the stream it rolls on, as a host with no machine of its own holds them (the
/// practice page): each roll draws from `Rng::new(seed, cursor)` and moves `cursor` on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PersonaStream {
    pub persona: EmotePersona,
    pub seed: String,
    pub cursor: u32,
}

impl PersonaStream {
    /// R645, R5269000: the practice AI's persona for `seat`, choosing within `hand` (R1344); a lesson's is
    /// Silent and draws nothing.
    pub fn deal(seed: String, seat: PlayerId, hand: Vec<EmoteId>, lesson: bool) -> Self {
        let mut rng = Rng::new(&seed, 0);
        let name = if lesson {
            PersonaName::Silent
        } else {
            pick_persona(&mut || rng.next())
        };
        PersonaStream {
            persona: EmotePersona::new(name, seat, Some(hand)),
            cursor: rng.cursor(),
            seed,
        }
    }

    pub fn roll<T>(&mut self, roll: impl FnOnce(&mut EmotePersona, &mut dyn FnMut() -> f64) -> T) -> T {
        let mut rng = Rng::new(&self.seed, self.cursor);
        let rolled = roll(&mut self.persona, &mut || rng.next());
        self.cursor = rng.cursor();
        rolled
    }
}
