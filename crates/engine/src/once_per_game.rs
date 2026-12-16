//! Once Per Game (R7760000): "This effect can only happen once per game." One mark per player per card, its
//! catalog id, kept with R3560000's once-a-game marks on the player: the first time a player's copy makes the
//! marked effect happen, the mark is set, and later the marked effect of every copy of theirs, either face,
//! does nothing. The card still plays, and its other text still runs. "Once Per Game" alone on a line marks
//! the card's whole text; "Once Per Game:" marks the text after it.
//!
//! A card script writes `once_per_game(ctx, effects)` around the marked effects. Meditative #19.1 Temporal
//! Rift's extra turn keeps its own mark (`PlayerState.rift_extra_turn`, R846), which its keyword names.

use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Zone};

/// R7760000: the prefix of a card's mark among the player's once-a-game marks.
pub const ONCE_PER_GAME_MARK: &str = "oncePerGame:";

/// R7760000: the mark of `def_id`'s Once Per Game.
pub fn once_per_game_key(def_id: &str) -> String {
    format!("{ONCE_PER_GAME_MARK}{def_id}")
}

/// R7760000: whether `player` has made `def_id`'s Once Per Game effect happen this game.
pub fn once_per_game_spent(state: &GameState, player: PlayerId, def_id: &str) -> bool {
    crate::query::once_a_game_used(state, player, &once_per_game_key(def_id))
}

/// R7760000: `effects` and the running card's mark, for its controller; nothing once the mark is set. A hook
/// with no card (a delayed effect) runs `effects` unmarked.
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

/// R7760000, §10.8: the viewer's own hand card whose Once Per Game the viewer has spent; `true` or absent.
pub fn once_per_game_spent_in_hand(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<bool> {
    let held = matches!(card.zone, Zone::Hand { player } if player == viewer);
    (held && once_per_game_spent(state, viewer, &card.def_id)).then_some(true)
}
