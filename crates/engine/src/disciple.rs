//! What a Disciple read before issue #9652 (R9652001), kept for the replays of then (R767000): a Heroic card's
//! Mighty in hand or on the field (R7760010), and "Add X to your hand" from the deck, then the graveyard, else
//! made (R7760011).

use serde::{Deserialize, Serialize};

use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Zone};

/// R7760010.
pub fn is_mighty(state: &GameState, card: &CardInstance) -> bool {
    let marked = card.heroic.as_ref().and_then(|memory| memory.mighty) == Some(true);
    match card.zone {
        Zone::Hand { .. } => {
            marked
                || crate::heroic::mighty_terms(state, card)
                    .is_some_and(|terms| terms.open_in_hand() && crate::heroic::mighty_open(state, card))
        }
        Zone::Field { .. } => marked,
        _ => false,
    }
}

/// R7760010: in `player`'s hand or under their control.
pub fn heroic_mighty(state: &GameState, player: PlayerId, heroic: &str) -> bool {
    crate::state::every_instance(state)
        .filter(|card| match card.zone {
            Zone::Hand { player: holder } => holder == player,
            Zone::Field { .. } => card.controller == player,
            _ => false,
        })
        .any(|card| crate::catalog::identity_of(&card.def_id) == heroic && is_mighty(state, card))
}

/// `addWherever`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddWhereverArgs {
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R7760011: the topmost in the deck, else the newest in the graveyard.
pub fn wherever_card(state: &GameState, player: PlayerId, def_id: &str) -> Option<CardInstance> {
    let side = &state.players[player];
    side.library
        .iter()
        .find(|card| crate::catalog::identity_of(&card.def_id) == def_id)
        .or_else(|| {
            side.graveyard
                .iter()
                .rev()
                .find(|card| crate::catalog::identity_of(&card.def_id) == def_id)
        })
        .cloned()
}

/// R7760011.
pub fn add_wherever(args: AddWhereverArgs) -> Effect {
    Effect::new("addWherever", move |ctx: &mut EffectContext<'_>| {
        let player = ctx.controller;
        match wherever_card(ctx.state, player, &args.def_id) {
            Some(card) => {
                let take = crate::effects::take_wherever(card, player, args.radiant == Some(true));
                (take.apply)(ctx);
            }
            None => {
                let add = crate::effects::add_to_hand(crate::effects::AddToHandArgs {
                    def_id: Some(args.def_id.clone()),
                    radiant: args.radiant,
                    ..Default::default()
                });
                (add.apply)(ctx);
            }
        }
    })
}
