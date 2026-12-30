//! Brittle X (docs/classic-sets.md B3.3, R385): the count, its tick and its crumbling. `turn.rs` runs
//! `brittle_tick` after the mana refresh (§2.2, R62) and settles after it.
//!
//! Counts tick on the field only (R638). Hidden information (R440): a count the other player may not read
//! ticks silently; a crumble never does.

use serde_json::json;

use crate::config::{BACKROW_ZONES, BRITTLE_TICK, UNIT_ZONES};
use crate::prelude::json_as;
use crate::preview::is_face_down;
use crate::script::EngineSink;
use crate::state::{BrittleCounter, CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{CounterKind, GameEvent, PlayerId, Row, ZoneName};

pub use crate::brittle_count::{
    active_brittle_count, gain_brittle_count, give_brittle_count, printed_brittle_of, start_brittle_on_field,
};

/// B3.3 rule 2, R638: the cards whose counts tick, in R68's order (a card under a Stack is off the field,
/// R13, bar a Two-Man rear, R10343020), read once as copies. A Dormant card's waits (§6.1 Dormant, R1839000, R4454004).
fn ticked_cards(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    let side = &state.players[player];
    let mut cards: Vec<CardInstance> = Vec::new();
    // As `zones::active_units_of`: tops by lane, then carried Units (R446).
    for lane in 0..UNIT_ZONES.max(0) as usize {
        if let Some(pile) = side.units.get(lane).and_then(|pile| pile.as_ref()) {
            cards.extend_from_slice(crate::zones::acting_in(pile));
        }
    }
    for held in side.carried.iter().flatten().flatten() {
        cards.push(held.clone());
    }
    for lane in 0..BACKROW_ZONES.max(0) as usize {
        if let Some(card) = side.backrow.get(lane).and_then(|card| card.as_ref()) {
            cards.push(card.clone());
        }
        let slot = crate::zones::ZoneSlot {
            player,
            row: Row::Backrow,
            lane: crate::capped_i32(lane + 1),
        };
        cards.extend_from_slice(crate::zones::rears_at(state, slot));
    }
    cards.retain(|card| !crate::slumber::is_slumbering(card));
    cards
}

/// B3.3 rule 2: due after the rest of its start turn (`since`) and an opponent turn (B9 #41's t + 2).
pub fn brittle_due(state: &GameState, card: &CardInstance) -> bool {
    crate::query::brittle_due_by(card, state.turn)
}

/// B3.3 rule 3: a count at 0 crumbles its card, an ordinary destroy (§6.3) that Indestructible ignores (R46),
/// rechecked every tick. R215's graveyard reset spends the count (R441).
pub(crate) fn crumble(sink: &mut EngineSink<'_>, card: &CardInstance) {
    sink.events.push(GameEvent::Crumbled {
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        owner: card.owner,
        zone: ZoneName::Field,
    });
    // The destroy reads no controller.
    let mut ctx = crate::resolve::make_context(sink, None, Default::default());
    let effect = crate::effects::destroy::destroy(json_as(json!({
        "target": { "of": "instance", "instanceId": card.id }
    })));
    (effect.apply)(&mut ctx);
}

/// B3.3 rule 2, R638: at `player`'s turn start, each due Brittle count drops by 1, crumbling its card at 0
/// (rule 3); cards are read once, so none is met twice.
pub fn brittle_tick(sink: &mut EngineSink<'_>, player: PlayerId) {
    for listed in ticked_cards(sink.state, player) {
        // The card now: an earlier tick may have moved it.
        let card = find_instance(sink.state, &listed.id).cloned().unwrap_or(listed);
        let count = active_brittle_count(&card);
        let (Some(count), Some(brittle)) = (count, card.brittle) else {
            continue;
        };
        if !brittle_due(sink.state, &card) {
            continue;
        }
        if count > 0 {
            let next = (count - BRITTLE_TICK).max(0);
            if let Some(live) = find_instance_mut(sink.state, &card.id) {
                live.brittle = Some(BrittleCounter {
                    count: next,
                    ..brittle
                });
            }
            if !is_face_down(sink.state, &card) {
                sink.events.push(GameEvent::CounterChanged {
                    instance_id: card.id.clone(),
                    counter: CounterKind::Brittle,
                    value: next,
                    placed: None,
                });
            }
            if next > 0 {
                continue;
            }
        }
        crumble(sink, &card);
    }
}
