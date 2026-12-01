//! Enchantments that ride a card (docs/classic-sets.md B5 E39; Classic+ #40, #14's `returnAfterResolve`).
//! Kept in every zone, never reset (R78), read by the module owning its rule; no event (see
//! `CardView.enchantments`).

use serde::{Deserialize, Serialize};

use crate::damage::DamageTarget;
use crate::effects::card_scope::{CardScope, cards_in_card_scope};
use crate::effects::targets::{TargetSpec, instance_on_its_stay, resolve_target};
use crate::enchantments::add_enchantment;
use crate::script::Effect;
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{Enchantment, ZoneName};

/// `enchant`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct EnchantArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<CardScope>,
    pub enchantment: Enchantment,
}

/// B5 E39: put `enchantment` on one named card or on a scope's cards.
pub fn enchant(args: EnchantArgs) -> Effect {
    Effect::new("enchant", move |ctx| {
        let mut cards: Vec<CardInstance> = Vec::new();
        if let Some(scope) = &args.scope {
            cards = cards_in_card_scope(ctx, scope, None)
                .into_iter()
                .map(|entry| entry.card)
                .collect();
        } else if let Some(instance_id) = &args.instance_id {
            // R174: an id names the stay it had when the run began.
            cards = instance_on_its_stay(ctx, instance_id).into_iter().collect();
        } else if let Some(target) = &args.target {
            cards = match resolve_target(ctx, target) {
                Some(DamageTarget::Unit { instance }) => vec![instance],
                _ => Vec::new(),
            };
        }
        for card in cards {
            // A card that ceased to exist (R11, R86) carries nothing.
            if card.zone.z() == ZoneName::Gone {
                continue;
            }
            if let Some(live) = find_instance_mut(ctx.sink.state, &card.id) {
                add_enchantment(live, &args.enchantment);
            }
        }
    })
}
