//! Artifacts (§3, §5.1, R6063200–R6063209): cards in a per-seat zone for the whole game whose hooks answer as a permanent's do; nothing else walks the zone, so nothing else reaches them.

use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, ZoneName};
use crate::zones::{StandingAt, acting_on};

/// R6063201: whether `card` sits in an artifact zone.
pub fn is_artifact(card: &CardInstance) -> bool {
    card.zone.z() == ZoneName::Artifacts
}

/// R6063205: whether an artifact is disabled for the rest of the game.
pub fn is_disabled(card: &CardInstance) -> bool {
    card.disabled == Some(true)
}

/// R6063201: every artifact in `player`'s zone, in the order setup laid them, disabled ones included.
pub fn artifacts_of(state: &GameState, player: PlayerId) -> &[CardInstance] {
    state.players[player].artifacts.as_deref().unwrap_or(&[])
}

/// R6063203, R6063205: `player`'s artifacts whose hooks answer: every one not disabled, in zone order.
pub fn live_artifacts_of(state: &GameState, player: PlayerId) -> impl Iterator<Item = &CardInstance> {
    artifacts_of(state, player)
        .iter()
        .filter(|card| !is_disabled(card))
}

/// R6063203: the cards whose lasting text answers on `player`'s side: `zones::acting_on`'s, then its live artifacts.
pub fn hook_sources(state: &GameState, player: PlayerId, standing: StandingAt) -> Vec<&CardInstance> {
    let mut out = acting_on(state, player, standing);
    out.extend(live_artifacts_of(state, player));
    out
}
