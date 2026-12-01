//! Whether a card is being cast on draw right now (SPEC §2.4, §6.2, R58; Classic+ #26): the draw holds its
//! `drawn` under the card's id until that cast resolves (`draw_complete::hold_draw`).

use crate::state::{CardInstance, GameState};

/// R58: whether `card` is being cast by the draw that drew it.
pub fn is_cast_on_draw(state: &GameState, card: &CardInstance) -> bool {
    state
        .held_draws
        .as_ref()
        .is_some_and(|held| held.contains(&card.id))
}
