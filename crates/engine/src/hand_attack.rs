//! R9663030 (VG+ #6 Vamos Machine): "can attack once from your hand. After it does, it's resummoned". It attacks
//! as if from the field: Taunts and attack restrictions bind it, summoning sickness and position do not.

use serde_json::Value;

use crate::combat::is_active_on_field;
use crate::layers::AuraTable;
use crate::script::EngineSink;
use crate::state::{CardInstance, EngineError, GameState, find_instance, find_instance_mut};
use crate::wire::{CardType, KeywordKind, PlayerId, Zone, has_keyword};

/// The memory key of the attack held: `true` until it is declared, then the turn it was declared on.
pub const HAND_ATTACK_KEY: &str = "handAttack";

pub fn in_own_hand(card: &CardInstance) -> bool {
    matches!(card.zone, Zone::Hand { player } if player == card.controller)
}

pub fn holds_hand_attack(state: &GameState, card: &CardInstance) -> bool {
    in_own_hand(card)
        && card.memory.get(HAND_ATTACK_KEY) == Some(&Value::Bool(true))
        && crate::faces::card_type_of(state, card) == CardType::Unit
}

pub fn hand_attackers_of(state: &GameState, player: PlayerId) -> impl Iterator<Item = &CardInstance> {
    state.players[player]
        .hand
        .iter()
        .filter(move |card| holds_hand_attack(state, card))
}

fn attacks_from_hand(state: &GameState, card: &CardInstance) -> bool {
    in_own_hand(card)
        && card
            .memory
            .get(HAND_ATTACK_KEY)
            .is_some_and(|held| held.as_bool() == Some(true) || held.as_i64() == Some(i64::from(state.turn)))
}

/// On the field, or attacking from its hand (§4.2, §4.3).
pub fn stands_to_attack(state: &GameState, card: &CardInstance) -> bool {
    is_active_on_field(state, card) || attacks_from_hand(state, card)
}

pub(crate) fn why_cannot_declare_from_hand(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
) -> Result<(), EngineError> {
    let state = auras.state();
    if !holds_hand_attack(state, attacker) {
        return Err(EngineError::new("that unit is not on the field"));
    }
    let view = auras.unit_view(attacker);
    if view.attack <= 0 {
        return Err(EngineError::new("a unit with 0 attack cannot attack"));
    }
    if has_keyword(&view.keywords, KeywordKind::CantAttack) {
        return Err(EngineError::new("that unit cannot attack"));
    }
    crate::effects::firewall::attack_limit_refusal(state, attacker)
}

/// It counts toward an attack limit (R4591002).
pub(crate) fn spend_hand_attack(state: &mut GameState, attacker: &CardInstance) {
    let turn = state.turn;
    if let Some(live) = find_instance_mut(state, &attacker.id) {
        live.memory.insert(HAND_ATTACK_KEY.to_string(), Value::from(turn));
    }
    crate::effects::firewall::note_limited_attacker(state, attacker);
}

pub(crate) fn give_hand_attack(state: &mut GameState, id: &str) {
    let Some(live) = find_instance_mut(state, id) else {
        return;
    };
    live.memory.insert(HAND_ATTACK_KEY.to_string(), Value::Bool(true));
}

/// Its attack from the hand was called off: what the turn lent it goes (R78).
pub(crate) fn stay_in_hand(state: &mut GameState, id: &str) {
    if owes_resummon(state, id)
        && let Some(live) = find_instance_mut(state, id)
    {
        live.memory.shift_remove(HAND_ATTACK_KEY);
        live.turn_buff = None;
    }
}

pub(crate) fn owes_resummon(state: &GameState, id: &str) -> bool {
    find_instance(state, id).is_some_and(|card| {
        in_own_hand(card) && card.memory.get(HAND_ATTACK_KEY) == Some(&Value::from(state.turn))
    })
}

/// Once its combat has closed, if it is still in that hand.
pub(crate) fn resummon(sink: &mut EngineSink<'_>, id: &str) {
    if sink.state.result.is_some() {
        return;
    }
    let Some(card) = find_instance(sink.state, id)
        .filter(|card| in_own_hand(card))
        .cloned()
    else {
        return;
    };
    if let Some(live) = find_instance_mut(sink.state, id) {
        live.memory.shift_remove(HAND_ATTACK_KEY);
    }
    let card = find_instance(sink.state, id).cloned().unwrap_or(card);
    let mut ctx = crate::resolve::make_context(sink, Some(&card), crate::resolve::HookOptions::default());
    crate::effects::summon::summon_existing_card(&mut ctx, &card, card.controller);
    if let Some(live) = find_instance_mut(ctx.state, id).filter(|card| in_own_hand(card)) {
        live.turn_buff = None;
    }
}
