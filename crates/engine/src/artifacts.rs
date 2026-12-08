//! Artifacts (§3, §5.1, R6063200–R6063209): a dungeon run's cards that sit in a per-seat zone for the whole
//! game, `PlayerState.artifacts`, laid at setup (`state::lay_artifacts`). Their scripts' hooks answer as a
//! permanent's do, for their seat, but nothing else reaches them: no target, choice, move, copy, count or
//! random pool of the field holds one, since none of those walks the zone.
//!
//! The readers that ask a card's lasting text walk `hook_sources` (the side's acting cards, then its live
//! artifacts); the aura layer (`layers::aura_sources`), the trigger registry (`triggers::holder_sites`), the
//! start-of-game walk (`setup::finish_setup`) and the Activate listing (`reduce::each_legal_action`) each add
//! `live_artifacts_of` in one place. A disabled artifact (`CardInstance.disabled`, R6063205) stays in the zone,
//! shown, and answers nothing.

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

/// R6063203: the cards whose lasting text answers on `player`'s side: `zones::acting_on`'s, then the side's
/// live artifacts. A rule that reads a card's text (a cost rule, a draw limit, a hero guard, a multiplier, a
/// static flag) walks this; a rule that reads permanents (a count, a target, a pool) walks `acting_on`.
pub fn hook_sources(state: &GameState, player: PlayerId, standing: StandingAt) -> Vec<&CardInstance> {
    let mut out = acting_on(state, player, standing);
    out.extend(live_artifacts_of(state, player));
    out
}
