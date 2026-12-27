//! Once Per Game (R7760000): one mark per player per catalog id, with R3560000's marks; the card still plays.

use crate::catalog::{identity_of, past_card_of};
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

/// R7760000: `effects` behind the mark of `def_id`; nothing once it is set. R9455000: `def_id` is the card
/// whose text this is, whatever the text was fused into.
pub fn once_per_game(ctx: &EffectContext<'_>, def_id: &str, effects: Vec<Effect>) -> Vec<Effect> {
    if once_per_game_spent(ctx.state, ctx.controller, def_id) {
        return Vec::new();
    }
    let key = once_per_game_key(def_id);
    let mut out = vec![crate::effects::mark_once_a_game(crate::effects::OnceAGameArgs {
        key,
    })];
    out.extend(effects);
    out
}

/// R7760000, §10.8: `oncePerGameSpent`, asked of the card it is (R9455000), a past version's included (R3538002).
pub fn once_per_game_spent_in_hand(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<bool> {
    let held = matches!(card.zone, Zone::Hand { player } if player == viewer);
    let card = past_card_of(identity_of(&card.def_id));
    (held && once_per_game_spent(state, viewer, card)).then_some(true)
}
