//! Reveal (Classic #88 Siphon Squad, #65 Ace in the Hole's Radiant; R686): a backrow Trap made public while
//! armed.
//!
//! Revealed is not face-down (`preview::is_face_down`) but NOT face-up: an unfired Trap still fires
//! (`traps::is_spent` keys on `faceUp`). R78's reset clears it. No event: the next view is the reveal.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::brittle_count::start_brittle_on_field;
use crate::effects::targets::{TargetSpec, instance_of};
use crate::prelude::json_as;
use crate::script::Effect;
use crate::state::{find_instance, find_instance_mut};
use crate::wire::{Row, Zone};

/// `{ of: "self" }`, from JSON to name no `TargetSpec` variant.
fn self_spec() -> TargetSpec {
    json_as(json!({ "of": "self" }))
}

/// `reveal`'s arguments (default target: the running card).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RevealArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
}

/// Show a backrow card's face to both players without firing it.
pub fn reveal(args: RevealArgs) -> Effect {
    Effect::new("reveal", move |ctx| {
        let spec = args.target.clone().unwrap_or_else(self_spec);
        let Some(card) = instance_of(ctx, &spec) else {
            return;
        };
        if !matches!(
            card.zone,
            Zone::Field {
                row: Row::Backrow,
                ..
            }
        ) {
            return;
        }
        // R4586004: a warded face-down card is passed over.
        if crate::face_down::face_down_warded(ctx.state, &card, ctx.controller) {
            return;
        }
        let Some(mut shown) = find_instance(ctx.state, &card.id).cloned() else {
            return;
        };
        shown.revealed = Some(true);
        // R687: a printed Brittle starts now that it shows.
        start_brittle_on_field(ctx.state, &mut shown, false);
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            *live = shown;
        }
    })
}

/// `revealHand`'s arguments (default: the enemy's hand).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RevealHandArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<crate::effects::targets::PlayerSpec>,
}

/// R5865300 (VG #31 VG Flare): the cards in that hand now show their faces to the other player, each until
/// it leaves the hand; a card arriving later stays hidden. No event: the next view is the reveal.
pub fn reveal_hand(args: RevealHandArgs) -> Effect {
    Effect::new("revealHand", move |ctx| {
        let spec = args.player.unwrap_or(crate::effects::targets::PlayerSpec::Enemy);
        let holder = crate::effects::targets::player_of(ctx, spec);
        crate::revealed_hand::reveal_hand_now(ctx.state, holder);
    })
}
