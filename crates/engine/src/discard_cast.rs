//! Cast on Discard (R5865010): cast from the graveyard by a queued entry, no play (R2179002).

use crate::config::CAST_ON_DISCARD_ACTION_CAP;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, QueuedTrigger, find_instance, find_instance_mut};
use crate::wire::{CardType, GameEvent, Row, ZoneName};

pub const DISCARD_CAST: &str = "@discardCast";

pub fn casts_on_discard(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).flags().cast_on_discard == Some(true) || given(card)
}

/// R459: a Unit needs an open unit zone.
fn room_to_cast(state: &GameState, card: &CardInstance) -> bool {
    crate::faces::card_type_of(state, card) != CardType::Unit
        || crate::zones::first_free_zone(state, card.owner, Row::Units).is_some()
}

/// Still in the graveyard, its owner free to cast (R452) and not barred (R2533000).
fn castable(state: &GameState, card: &CardInstance) -> bool {
    card.zone.z() == ZoneName::Graveyard
        && casts_on_discard(state, card)
        && crate::random_cast::may_cast_now(state, card.owner)
        && !crate::state::barred_from_play(state, card.owner, card)
        && room_to_cast(state, card)
}

/// Queues the cast of a discarded card in a graveyard, up to the action's cap.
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

/// R7767003: Cast on Discard given for good by a `castOnDiscard` enchantment.
fn given(card: &CardInstance) -> bool {
    crate::enchantments::has_enchantment(card, crate::enchantments::EnchantmentKind::CastOnDiscard)
}
