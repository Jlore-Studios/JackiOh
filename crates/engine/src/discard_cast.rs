//! Cast on Discard (Vainglorious, tracker #5865; `docs/vainglorious-set.md` E2, R5865010): a card with
//! `castOnDiscard` that is discarded from a hand is cast from the graveyard it reached, as a queued entry once
//! the discarding effect has resolved: a cast, not a play (R2179002's rule for cast on draw), costing nothing.
//! A Unit needs an open unit zone (R459's rule) and with none stays where it is. No rng; the per-action cap
//! stops endless discard loops.

use crate::config::CAST_ON_DISCARD_ACTION_CAP;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, QueuedTrigger, find_instance, find_instance_mut};
use crate::wire::{CardType, GameEvent, Row, ZoneName};

/// R5865010: a queued Cast on Discard's entry `hook`.
pub const DISCARD_CAST: &str = "@discardCast";

/// R5865010: whether the card casts itself when discarded: its running face's flag.
pub fn casts_on_discard(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).flags().cast_on_discard == Some(true)
}

/// R5865010, R459: a Unit is cast only into an open unit zone of its owner's.
fn room_to_cast(state: &GameState, card: &CardInstance) -> bool {
    crate::faces::card_type_of(state, card) != CardType::Unit
        || crate::zones::first_free_zone(state, card.owner, Row::Units).is_some()
}

/// Whether the card may be cast from its graveyard now: still there, casting on discard, its owner free to
/// cast (R452's random-cast chain) and not barred from playing it (R2533000), with room for a Unit.
fn castable(state: &GameState, card: &CardInstance) -> bool {
    card.zone.z() == ZoneName::Graveyard
        && casts_on_discard(state, card)
        && crate::random_cast::may_cast_now(state, card.owner)
        && !crate::state::barred_from_play(state, card.owner, card)
        && room_to_cast(state, card)
}

/// R5865010: offer one event: a `discarded` card that reached a graveyard and casts on discard queues its own
/// cast, at most `CAST_ON_DISCARD_ACTION_CAP` an action. A unit token ceased to exist (R11) and reaches none.
pub fn offer_discard_cast(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    let GameEvent::Discarded { instance_id, .. } = event else {
        return Vec::new();
    };
    let Some(card) = find_instance(sink.state, instance_id).cloned() else {
        return Vec::new();
    };
    if card.zone.z() != ZoneName::Graveyard || !casts_on_discard(sink.state, &card) {
        return Vec::new();
    }
    if sink.frontier.get().discard_casts >= CAST_ON_DISCARD_ACTION_CAP {
        return Vec::new();
    }
    sink.frontier.get_mut().discard_casts += 1;
    vec![crate::triggers::queue_discard_cast(sink, &card)]
}

/// R5865010: run a queued Cast on Discard if the card is still castable from its graveyard, for its owner.
pub fn run_discard_cast(sink: &mut EngineSink<'_>, entry: &QueuedTrigger) {
    let Some(card) = find_instance(sink.state, &entry.instance_id).cloned() else {
        return;
    };
    if !castable(sink.state, &card) {
        return;
    }
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.controller = live.owner;
    }
    let Some(card) = find_instance(sink.state, &entry.instance_id).cloned() else {
        return;
    };
    crate::resolve::cast_card(
        sink,
        &card,
        crate::resolve::CastOptions {
            from_discard: Some(true),
            ..Default::default()
        },
    );
}
