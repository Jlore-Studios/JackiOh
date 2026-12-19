//! Once Per Game (R7760000): one mark per player per catalog id, with R3560000's marks; the card still plays.

use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Zone};

pub const ONCE_PER_GAME_MARK: &str = "oncePerGame:";

pub fn once_per_game_key(def_id: &str) -> String {
    format!("{ONCE_PER_GAME_MARK}{def_id}")
}

/// R7760000: whether `player` has made `def_id`'s Once Per Game effect happen this game.
pub fn once_per_game_spent(state: &GameState, player: PlayerId, def_id: &str) -> bool {
    crate::query::once_a_game_used(state, player, &once_per_game_key(def_id))
}

/// R7760000: `effects` behind the running card's mark; nothing once it is set.
pub fn once_per_game(ctx: &EffectContext<'_>, effects: Vec<Effect>) -> Vec<Effect> {
    let Some(def_id) = ctx
        .self_
        .as_ref()
        .map(|card| card.def_id.clone())
        .or_else(|| ctx.def_id.clone())
    else {
        return effects;
    };
    if once_per_game_spent(ctx.state, ctx.controller, &def_id) {
        return Vec::new();
    }
    let key = once_per_game_key(&def_id);
    let mut out = vec![crate::effects::mark_once_a_game(crate::effects::OnceAGameArgs {
        key,
    })];
    out.extend(effects);
    out
}

/// R7760000, §10.8: `oncePerGameSpent`.
pub fn once_per_game_spent_in_hand(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<bool> {
    let held = matches!(card.zone, Zone::Hand { player } if player == viewer);
    (held && once_per_game_spent(state, viewer, &card.def_id)).then_some(true)
}
