//! The reference bot's choices (SPEC §9.14, The v1 surface; #7864, R7864001): what `cargo jackioh bot-play`
//! sends, from nothing but what the match socket gives a bot, the `legal` frame and its seat's `view`. It
//! always sends one of `legal`, never a concession or a draw offer, answers a prompt first, keeps its whole
//! opening hand, plays before it attacks, attacks the hero first, and ends its turn when nothing it plays is
//! left or after `BOT_PLAY_TURN_ACTIONS_MAX` actions in one turn. And when to stop asking: a standing that
//! admits no game, and a 429's `retryAfterMs`. Pure (CLAUDE.md rule 4): JSON in, JSON out, the same answer
//! for the same frames.

use serde_json::Value;

use crate::config::{BOT_PLAY_RETRY_MS, BOT_PLAY_TURN_ACTIONS_MAX};

/// Action types the reference bot never sends: they end or stall a game, or spend outside it.
pub const NEVER_SENT: &[&str] = &[
    "concede",
    "offerDraw",
    "switchPosition",
    "trade",
    "disenchant",
    "marketBuy",
    "marketSell",
    "setAutoEndTurn",
    "emote",
];

/// The order the reference bot takes action types in; a type not listed comes after these but before
/// `endTurn`.
pub const PREFERENCE: &[&str] = &[
    "answer",
    "mulligan",
    "answerDraw",
    "play",
    "activatePower",
    "attack",
    "activate",
];

fn kind(action: &Value) -> &str {
    action.get("type").and_then(Value::as_str).unwrap_or_default()
}

fn rank(action: &Value) -> usize {
    let kind = kind(action);
    if kind == "endTurn" {
        return PREFERENCE.len() + 1;
    }
    PREFERENCE
        .iter()
        .position(|preferred| *preferred == kind)
        .unwrap_or(PREFERENCE.len())
}

/// Whether `target` (an attack's `targetId`) names the opponent's hero.
fn at_hero(target: &str, opponent: &str) -> bool {
    target == opponent || target.contains("hero")
}

/// Among actions of one type, the one to send: the mulligan that keeps the most, the draw answer that
/// plays on, the attack on the hero, else the first.
fn best_of<'a>(same: &[&'a Value], opponent: &str) -> Option<&'a Value> {
    let first = same.first().copied()?;
    match kind(first) {
        "mulligan" => same
            .iter()
            .copied()
            .max_by_key(|action| action.get("keep").and_then(Value::as_array).map_or(0, Vec::len)),
        "answerDraw" => same
            .iter()
            .copied()
            .find(|action| action.get("accept") == Some(&Value::Bool(false)))
            .or(Some(first)),
        "attack" => same
            .iter()
            .copied()
            .find(|action| {
                action
                    .get("targetId")
                    .and_then(Value::as_str)
                    .is_some_and(|target| at_hero(target, opponent))
            })
            .or(Some(first)),
        _ => Some(first),
    }
}

/// The action to send for `legal`, given the seat's `view` and how many actions it sent this turn; `None`
/// when `legal` leaves nothing the reference bot sends.
pub fn choose(legal: &[Value], view: &Value, acted_this_turn: u32) -> Option<Value> {
    let opponent = match view.get("viewer").and_then(Value::as_str) {
        Some("p1") => "p2",
        Some("p2") => "p1",
        _ => "",
    };
    let open: Vec<&Value> = legal
        .iter()
        .filter(|action| !NEVER_SENT.contains(&kind(action)))
        .collect();
    let end_turn = open.iter().copied().find(|action| kind(action) == "endTurn");
    if acted_this_turn >= BOT_PLAY_TURN_ACTIONS_MAX {
        if let Some(end) = end_turn {
            return Some(end.clone());
        }
    }
    let best_rank = open.iter().map(|action| rank(action)).min()?;
    let same: Vec<&Value> = open
        .iter()
        .copied()
        .filter(|action| rank(action) == best_rank)
        .collect();
    best_of(&same, opponent).cloned()
}

/// What the reference bot does about its token's standing (`GET /api/bot/v1/standing`'s `standing`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingMove {
    /// It may play the qualifier (`probation`).
    Qualify,
    /// It may play every game but the qualifier (`good`, `watch`).
    Play,
    /// It waits `BOT_PLAY_RETRY_MS` and asks again (`throttled`), or until the suspension ends (`suspended`).
    Wait,
    /// It stops: the token is `disabled`, or the standing is one it does not know.
    Stop,
}

/// R7864001: a standing that admits no game is waited out, never played into.
pub fn standing_move(standing: &str) -> StandingMove {
    match standing {
        "probation" => StandingMove::Qualify,
        "good" | "watch" => StandingMove::Play,
        "throttled" | "suspended" => StandingMove::Wait,
        _ => StandingMove::Stop,
    }
}

/// How long to wait before asking again after a 429: its `error.details.retryAfterMs` (R192), else
/// `BOT_PLAY_RETRY_MS`.
pub fn retry_after_ms(body: &Value) -> i64 {
    body.pointer("/error/details/retryAfterMs")
        .and_then(Value::as_i64)
        .filter(|ms| *ms > 0)
        .unwrap_or(BOT_PLAY_RETRY_MS)
}

/// How long to wait out a standing of `Wait`: until `suspendedUntil` when the standing names one, else
/// `BOT_PLAY_RETRY_MS`.
pub fn standing_wait_ms(standing: &Value, now_ms: i64) -> i64 {
    standing
        .get("suspendedUntil")
        .and_then(Value::as_i64)
        .map_or(BOT_PLAY_RETRY_MS, |until| (until - now_ms).max(BOT_PLAY_RETRY_MS))
}

/// The turn a `view` frame's view is on, so a caller counts its actions per turn.
pub fn turn_of(view: &Value) -> i64 {
    view.get("turn").and_then(Value::as_i64).unwrap_or_default()
}

/// Whether a `view` frame's view shows the game over.
pub fn game_over(view: &Value) -> bool {
    view.get("result").is_some_and(|result| !result.is_null())
}
