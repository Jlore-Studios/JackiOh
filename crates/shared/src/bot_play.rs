//! R7864001: the reference bot's choices from the `legal` frame and its seat's `view`, and its backoff.

use serde_json::Value;

use crate::config::{BOT_PLAY_RETRY_MS, BOT_PLAY_TURN_ACTIONS_MAX};

/// Never sent: they end or stall a game, or spend outside it.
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

/// The order of action types; one not listed comes next, then `endTurn`.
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

fn at_hero(target: &str, opponent: &str) -> bool {
    target == opponent || target.contains("hero")
}

/// Among one type: the biggest keep, a declined draw, the hero, else the first.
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

/// The action to send, given how many it sent this turn; `None` when nothing in `legal` is sent.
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
    if acted_this_turn >= BOT_PLAY_TURN_ACTIONS_MAX
        && let Some(end) = end_turn
    {
        return Some(end.clone());
    }
    let best_rank = open.iter().map(|action| rank(action)).min()?;
    let same: Vec<&Value> = open
        .iter()
        .copied()
        .filter(|action| rank(action) == best_rank)
        .collect();
    best_of(&same, opponent).cloned()
}

/// What to do about the token's standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingMove {
    Qualify,
    Play,
    Wait,
    Stop,
}

pub fn standing_move(standing: &str) -> StandingMove {
    match standing {
        "probation" => StandingMove::Qualify,
        "good" | "watch" => StandingMove::Play,
        "throttled" | "suspended" => StandingMove::Wait,
        _ => StandingMove::Stop,
    }
}

/// A 429's `error.details.retryAfterMs` (R192), else `BOT_PLAY_RETRY_MS`.
pub fn retry_after_ms(body: &Value) -> i64 {
    body.pointer("/error/details/retryAfterMs")
        .and_then(Value::as_i64)
        .filter(|ms| *ms > 0)
        .unwrap_or(BOT_PLAY_RETRY_MS)
}

/// Until `suspendedUntil`, else `BOT_PLAY_RETRY_MS`.
pub fn standing_wait_ms(standing: &Value, now_ms: i64) -> i64 {
    standing
        .get("suspendedUntil")
        .and_then(Value::as_i64)
        .map_or(BOT_PLAY_RETRY_MS, |until| (until - now_ms).max(BOT_PLAY_RETRY_MS))
}

pub fn turn_of(view: &Value) -> i64 {
    view.get("turn").and_then(Value::as_i64).unwrap_or_default()
}

pub fn game_over(view: &Value) -> bool {
    view.get("result").is_some_and(|result| !result.is_null())
}
