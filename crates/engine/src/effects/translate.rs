//! ME-CN's verb (docs/meditative-set.md; R1300, R1301), Meditative #32 and #35: it sets only the instance's
//! `chinese` flag, which makes the card CN wherever tags are read (`query::tags_of`, R1176000). Immutable
//! does not stop it: only the shown language changes (MD-B11).
//!
//! Events (R440, R1301): `translated` only for a card both players see (a unit, a face-up backrow card);
//! elsewhere silent, read off the owner's view (`CardView.chinese`).

use serde::{Deserialize, Serialize};

use super::card_scope::{CardScope, Readers, cards_in_card_scope, readers_of};
use super::targets::{TargetSpec, instance_of, instance_on_its_stay};
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{GameEvent, ZoneName};

/// Which cards `translate` reaches: one card (spec or captured id), or a scope.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TranslateArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<CardScope>,
}

fn reached(ctx: &EffectContext<'_>, args: &TranslateArgs) -> Vec<CardInstance> {
    if let Some(scope) = &args.scope {
        return cards_in_card_scope(ctx, scope, None)
            .into_iter()
            .map(|entry| entry.card)
            .collect();
    }
    // R174: a card named by id is aimed at the stay it had when the run began.
    let card = if let Some(instance_id) = &args.instance_id {
        instance_on_its_stay(ctx, instance_id)
    } else {
        args.target.as_ref().and_then(|target| instance_of(ctx, target))
    };
    card.into_iter().collect()
}

/// ME-CN (R1300): Chinese from now on. Already Chinese or gone (R11, R86): skipped silently.
pub fn translate(args: TranslateArgs) -> Effect {
    Effect::new("translate", move |ctx| {
        for card in reached(ctx, &args) {
            if card.zone.z() == ZoneName::Gone || card.chinese == Some(true) {
                continue;
            }
            let public = readers_of(ctx.state, &card) == Readers::Everyone;
            let Some(stored) = find_instance_mut(&mut *ctx.state, &card.id) else {
                continue;
            };
            stored.chinese = Some(true);
            if public {
                ctx.events.push(GameEvent::Translated { instance_id: card.id });
            }
        }
    })
}
