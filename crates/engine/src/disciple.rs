//! Disciple (R7760010, R7760011): a Unit tagged Disciple prints "Disciple of X", X a Heroic card (E3,
//! R5865020), and either helps X become Mighty or, "if X is already Mighty", helps it further. The link is the
//! Disciple script's own: it names X's catalog id.
//!
//! - **Mighty in hand or on the field** (R7760010). A Heroic card is Mighty in a hand when its Mighty play is
//!   open by terms it met there (R5865401: Unlucky outcomes, letters spelled) or it was marked Mighty; on the
//!   field when it resolved Mighty (R5865403). Nowhere else counts. `heroic_mighty` reads every copy the
//!   player holds or controls.
//! - **"Add X to your hand" takes it from wherever it is** (R7760011): the topmost copy in the player's deck,
//!   else the newest in their graveyard, else a new one is made (`add_to_hand`). Asked Radiant, the card taken
//!   becomes Radiant; else it keeps its face. A full hand burns it, as any card reaching one (§2.4).

use serde::{Deserialize, Serialize};

use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Zone};

/// R7760010: whether this Heroic card is Mighty where it is now.
pub fn is_mighty(state: &GameState, card: &CardInstance) -> bool {
    let marked = card.heroic.as_ref().and_then(|memory| memory.mighty) == Some(true);
    match card.zone {
        Zone::Hand { .. } => {
            marked
                || crate::heroic::mighty_terms(state, card).is_some_and(|terms| {
                    (terms.unlucky.is_some() || terms.letters.is_some())
                        && crate::heroic::mighty_open(state, card)
                })
        }
        Zone::Field { .. } => marked,
        _ => false,
    }
}

/// R7760010: whether `player` holds or controls a Mighty `heroic` (its catalog id), either face.
pub fn heroic_mighty(state: &GameState, player: PlayerId, heroic: &str) -> bool {
    crate::state::every_instance(state)
        .filter(|card| match card.zone {
            Zone::Hand { player: holder } => holder == player,
            Zone::Field { .. } => card.controller == player,
            _ => false,
        })
        .any(|card| card.def_id == heroic && is_mighty(state, card))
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

/// R7760011: the card `addWherever` takes for `player`: the topmost `def_id` in their deck, else the newest
/// in their graveyard.
pub fn wherever_card(state: &GameState, player: PlayerId, def_id: &str) -> Option<CardInstance> {
    let side = &state.players[player];
    side.library
        .iter()
        .find(|card| card.def_id == def_id)
        .or_else(|| side.graveyard.iter().rev().find(|card| card.def_id == def_id))
        .cloned()
}

/// R7760011: "Add X to your hand", X taken from the controller's deck or graveyard when it is there, else made.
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
