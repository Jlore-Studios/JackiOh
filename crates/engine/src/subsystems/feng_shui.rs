//! Meditative #40 Feng Shui: ME-ELEMENT and ME-LUCK (R980–R987).
//!
//! ME-ELEMENT: a card's element is the Hetu (河图) element of its index's last digit (R980). Each player's last
//! face-up play is recorded (R982, §10.5 step 4); at step 3 each Feng Shui judges a play against its player's
//! record (R981): positive when the last element generates the new one, made Radiant (R983); negative when it
//! overcomes it, given Brittle 2 and a hit once resolved (R985). A Radiant judge rewards only its controller
//! and punishes only the opponent (R984); elements are no tags (R986).
//!
//! ME-LUCK: `query::luck_of` (R987). All plain state, so the log folds the same (§9.3).

use serde::{Deserialize, Serialize};

use crate::config::{
    ELEMENT_WITHOUT_DIGIT, FENG_SHUI_DAMAGE, GENERATING_CYCLE, HETU_ELEMENTS, OVERCOMING_CYCLE,
};
use crate::state::{CardInstance, GameState};
use crate::wire::{CardElement, FengShuiOutcome, PLAYER_IDS, PlayerId, PreviewValue};

/// R983: a judgement fixed at §10.5 step 1 for steps 3 and 7; `damage` is the step-7 hit.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FengShuiVerdict {
    pub source_id: String,
    pub outcome: FengShuiOutcome,
    pub damage: i32,
}

/// R980: the last ASCII digit's Hetu element, or 土 with no digit.
pub fn element_of_index(index: &str) -> CardElement {
    let digit = index
        .bytes()
        .rev()
        .find(|byte| byte.is_ascii_digit())
        .map(|byte| usize::from(byte - b'0'));
    match digit {
        Some(digit) => HETU_ELEMENTS[digit],
        None => ELEMENT_WITHOUT_DIGIT,
    }
}

/// R980: a fused card's is the card's it still is (R9157000), else its first ingredient's (R77's order).
pub fn element_of(state: &GameState, def_id: &str) -> CardElement {
    let def_id = crate::catalog::identity_of(def_id);
    match crate::catalog::fused_id_parts(Some(state), def_id).and_then(|parts| parts.into_iter().next()) {
        Some(first) => element_of(state, &first),
        None => element_of_index(&crate::catalog::def_of(Some(state), def_id).index),
    }
}

/// R10742016: a card's own, where a Feng Shui set one in hand.
pub fn element_of_card(state: &GameState, card: &CardInstance) -> CardElement {
    card.element.unwrap_or_else(|| element_of(state, &card.def_id))
}

/// R10742016: `player`'s judged hand cards, in hand order, each take the element the one before generates, from
/// the player's last on (with none, the first keeps its own). Played in that order, every one is rewarded.
pub fn align_hand(state: &mut GameState, player: PlayerId) {
    let mut last = last_element(state, player);
    for at in 0..state.players[player].hand.len() {
        let card = &state.players[player].hand[at];
        if !judged(state, card) {
            continue;
        }
        let element = last.map_or_else(|| element_of_card(state, card), generated_by);
        state.players[player].hand[at].element = Some(element);
        last = Some(element);
    }
}

fn generated_by(element: CardElement) -> CardElement {
    let at = GENERATING_CYCLE
        .iter()
        .position(|known| *known == element)
        .unwrap_or(0);
    GENERATING_CYCLE[(at + 1) % GENERATING_CYCLE.len()]
}

/// R981: `None` for the same element, a reverse relation or a first play.
pub fn reaction(last: Option<CardElement>, played: CardElement) -> Option<FengShuiOutcome> {
    let last = last?;
    if follows_in(&GENERATING_CYCLE, last, played) {
        Some(FengShuiOutcome::Positive)
    } else if follows_in(&OVERCOMING_CYCLE, last, played) {
        Some(FengShuiOutcome::Negative)
    } else {
        None
    }
}

fn follows_in(cycle: &[CardElement; 5], last: CardElement, played: CardElement) -> bool {
    cycle
        .iter()
        .position(|element| *element == last)
        .is_some_and(|at| cycle[(at + 1) % cycle.len()] == played)
}

/// R982: as `record_element` wrote it.
pub fn last_element(state: &GameState, player: PlayerId) -> Option<CardElement> {
    state.players[player]
        .game_log
        .as_ref()
        .and_then(|log| log.last_element)
}

/// R982–R984: acting ones on either side (§3.2), never a face-down one (R33).
fn judges(state: &GameState) -> Vec<CardInstance> {
    let mut out = Vec::new();
    for player in PLAYER_IDS {
        for card in crate::damage::acting_texts_with(state, player, crate::texts::Feature::feng_shui) {
            if crate::scripts::flags_of(state, card).feng_shui == Some(true) {
                out.push(card.clone());
            }
        }
    }
    out
}

/// R982: only a face-up play is judged.
pub fn judged(state: &GameState, card: &CardInstance) -> bool {
    !crate::play_counts::played_face_down(crate::faces::card_type_of(state, card))
}

/// R981–R984: empty if none judges; `damage` is the judge's hit (R985) for `Negative`, else 0.
pub fn verdicts(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<FengShuiVerdict> {
    if !judged(state, card) {
        return Vec::new();
    }
    let Some(outcome) = reaction(last_element(state, player), element_of_card(state, card)) else {
        return Vec::new();
    };
    judges(state)
        .into_iter()
        .filter(|judge| {
            if !judge.radiant {
                return true;
            }
            match outcome {
                FengShuiOutcome::Positive => judge.controller == player,
                FengShuiOutcome::Negative => judge.controller != player,
            }
        })
        .map(|judge| {
            let damage = match outcome {
                FengShuiOutcome::Positive => 0,
                FengShuiOutcome::Negative => FENG_SHUI_DAMAGE.on(judge.radiant),
            };
            FengShuiVerdict {
                source_id: judge.id.clone(),
                outcome,
                damage,
            }
        })
        .collect()
}

/// R983: step 1 reads it for the face the play's choices answer (as R214 fixes Gifted Program's).
pub fn rewards(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    verdicts(state, player, card)
        .iter()
        .any(|verdict| verdict.outcome == FengShuiOutcome::Positive)
}

/// R982: like R451's records, but AI cards count: this hidden rule reveals nothing.
pub fn record_element(state: &mut GameState, player: PlayerId, card: &CardInstance) {
    if !judged(state, card) {
        return;
    }
    let element = element_of_card(state, card);
    if let Some(log) = state.players[player].game_log.as_mut() {
        log.last_element = Some(element);
    }
}

/// R980: `Some` only while a Feng Shui acts (D14).
pub fn shown_element(state: &GameState, judging: Judging, card: &CardInstance) -> Option<CardElement> {
    judging.0.then(|| element_of_card(state, card))
}

/// R980, #5136: whether any Feng Shui judges, asked once per view: `judges` is too slow per card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Judging(bool);

/// The `Judging` of `state` now.
pub fn judging(state: &GameState) -> Judging {
    Judging(!judges(state).is_empty())
}

/// R982: a "last element" line before any play.
pub const NO_ELEMENT_SHOWN: &str = "—";

/// R982: a `preview` line (R280): `value` the 1-based Hetu position (0 for none), `display` glyph or dash
/// (R372).
pub fn element_preview(label: &str, element: Option<CardElement>) -> PreviewValue {
    let (value, display) = match element {
        Some(element) => (
            CardElement::ALL
                .iter()
                .position(|known| *known == element)
                .map_or(0, |at| at as i32 + 1),
            element.as_str().to_string(),
        ),
        None => (0, NO_ELEMENT_SHOWN.to_string()),
    };
    PreviewValue {
        label: label.to_string(),
        value,
        display: Some(display),
        ids: None,
    }
}
