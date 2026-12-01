//! Shuffling an EXISTING card into a library (§6.3, R80, R316; Classic #30 Recycle): it keeps its id and all
//! R78 carries, through `draw::shuffle_into_library` (R97, R311, R43).
//!
//! R80, R316: a refused card in its owner's graveyard STAYS (no second `enteredGraveyard`), reported by
//! `libraryOverflow`; any other goes to the graveyard, or ceases to exist as a unit-token card (R11).
//!
//! R1867006 (Stinkyscape #12.3): `player` names another library; the card becomes theirs first, so R78's
//! reset and the arrival land on their card (R12).

use serde::{Deserialize, Serialize};

use crate::draw::shuffle_into_library;
use crate::script::Effect;
use crate::state::{find_instance, find_instance_mut};

use super::targets::{PlayerSpec, player_of};

/// `shuffleCardInto`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ShuffleCardIntoArgs {
    pub instance_id: String,
    /// R1867006: the library's owner; default the card's owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// §6.3, R80, R316: a card gone is skipped.
pub fn shuffle_card_into(args: ShuffleCardIntoArgs) -> Effect {
    Effect::new("shuffleCardInto", move |ctx| {
        // R3806000: a set Spell's "shuffle this" names where its reveal sends it, so under Paranoia it stays
        // set.
        let is_self = ctx.self_.as_ref().is_some_and(|me| me.id == args.instance_id);
        if is_self
            && find_instance(ctx.state, &args.instance_id).is_some_and(crate::alt_play::resolving_at_set)
        {
            return;
        }
        // R1867006: on the live card, since the move refreshes its working copy from it.
        if let Some(spec) = args.player {
            let owner = player_of(ctx, spec);
            let kept = crate::recursion_log::kept(ctx.state);
            if let Some(live) = find_instance_mut(ctx.state, &args.instance_id) {
                crate::origin::note_origin(kept, live);
                live.owner = owner;
                live.controller = owner;
            }
        }
        let Some(mut card) = find_instance(ctx.state, &args.instance_id).cloned() else {
            return;
        };
        shuffle_into_library(ctx, &mut card, true, None);
    })
}
