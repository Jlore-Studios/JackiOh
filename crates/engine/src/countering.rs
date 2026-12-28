//! Counter a Ranged attack or an Activate (Stinkyscape+ #43, SPEC §6.3 Counter, R3550005).
//!
//! A countered Ranged attack deals no damage, canceled before §4.2 step 4's trap window; a countered Activate
//! does nothing, its use and costs spent. Both share a turn's budget. A forced attack opens no window (R121).

use serde_json::Value;

use crate::script::EngineSink;
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{GameEvent, KeywordKind, PlayerId, Row, has_keyword};

/// A counter trap's note of this turn's counters, `{ turn, count }`.
const COUNTERED_KEY: &str = "@countered";

/// How much `card` countered this turn.
pub fn countered_this_turn(state: &crate::state::GameState, card: &CardInstance) -> i64 {
    card.memory
        .get(COUNTERED_KEY)
        .filter(|record| record.get("turn").and_then(Value::as_i64) == Some(i64::from(state.turn)))
        .and_then(|record| record.get("count").and_then(Value::as_i64))
        .unwrap_or(0)
}

/// The first trap countering for anyone but `against`, in R68's order: another side's, its `perTurn` unspent
/// (R386) or unlimited (`counters_ranged_all`).
fn counter_for(state: &crate::state::GameState, against: PlayerId) -> Option<CardInstance> {
    crate::traps::traps_in_order(state)
        .into_iter()
        .filter(|card| card.zone.z() == crate::wire::ZoneName::Field && card.controller != against)
        .find(|card| {
            let flags = crate::scripts::flags_of(state, card);
            if flags.counters_ranged_all == Some(true) {
                return true;
            }
            let Some(budget) = flags.counters_ranged else {
                return false;
            };
            let budget = crate::params::declared_or(state, card, "perTurn", budget);
            countered_this_turn(state, card) < i64::from(budget)
        })
}

/// Spend one of `card`'s counters, as `traps::fire_trap` fires.
fn spend(sink: &mut EngineSink<'_>, card: &CardInstance) {
    let turn = sink.state.turn;
    let count = countered_this_turn(sink.state, card) + 1;
    let at = crate::zones::slot_of(sink.state, card);
    let again = crate::traps::fires_again(sink.state, card);
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.memory.insert(
            COUNTERED_KEY.to_string(),
            serde_json::json!({ "turn": turn, "count": count }),
        );
    }
    // R8517000: the counter answers the attack or Activate it counters.
    let answered = crate::causes::latest(sink, |event| {
        matches!(
            event,
            GameEvent::AttackDeclared { .. } | GameEvent::Activated { .. }
        )
    });
    sink.events.push(GameEvent::TrapFired {
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        controller: card.controller,
        row: at.map_or(Row::Backrow, |slot| slot.row),
        lane: at.map_or(0, |slot| slot.lane),
        again,
        // R4586007: a counter's firing answers no attack.
        attacker_id: None,
    });
    crate::causes::anchor_last(sink, answered);
    // §5.1: fired, so face-up now (R33).
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.face_up = Some(true);
    }
}

/// R3550005: counter a declared Ranged attack (never a forced one, R121); true if countered.
pub(crate) fn counter_declared_attack(sink: &mut EngineSink<'_>, attacker: &CardInstance) -> bool {
    if !has_keyword(
        &crate::layers::unit_view(sink.state, attacker).keywords,
        KeywordKind::Ranged,
    ) {
        return false;
    }
    let Some(card) = counter_for(sink.state, attacker.controller) else {
        return false;
    };
    spend(sink, &card);
    if let Some(open) = sink.state.declared_attack.as_mut() {
        open.cancelled = true;
        let attacker_id = open.attacker_id.clone();
        let target_id = open.target_id.clone();
        crate::items::drop_attack_rider(sink.state, &attacker_id);
        crate::hand_attack::stay_in_hand(sink.state, &attacker_id);
        sink.events.push(GameEvent::AttackCancelled {
            attacker_id,
            target_id,
            by_instance_id: card.id.clone(),
        });
    }
    crate::traps::consume_trap(sink, &card);
    true
}

/// R3550005: counter an `activate` action, its costs left spent; true if countered.
pub(crate) fn counter_activation(sink: &mut EngineSink<'_>, player: PlayerId) -> bool {
    let Some(card) = counter_for(sink.state, player) else {
        return false;
    };
    spend(sink, &card);
    crate::traps::consume_trap(sink, &card);
    true
}
