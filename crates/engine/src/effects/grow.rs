//! Growing a card to GIGA where it stands (§6.1, R9983008).

use serde::{Deserialize, Serialize};

use super::buff::{GrantKeywordArgs, grant_keyword};
use super::targets::{TargetSpec, instance_of};
use crate::restrictions::spell_cannot_reach;
use crate::script::Effect;
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::Keyword;

/// R9983008: the cards `id` would cover were `source` to make it GIGA where it stands; `None` when it can't
/// grow, or when `source` can't reach one of them (R5700061, R1839000).
pub fn growth_covers(state: &GameState, source: Option<&CardInstance>, id: &str) -> Option<Vec<String>> {
    if crate::layers::is_immutable(state, find_instance(state, id)?) {
        return None;
    }
    let (_, covers) = crate::subsystems::fuse::giga_growth(state, id)?;
    let passed = covers
        .iter()
        .any(|card| crate::slumber::is_slumbering(card) || spell_cannot_reach(state, source, card));
    (!passed).then(|| covers.into_iter().map(|card| card.id).collect())
}

/// `growGiga`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrowGigaArgs {
    pub target: TargetSpec,
}

/// R9983008: gives the card GIGA, then grows it as a Fuse that keeps one does (R5359000), if it still can.
pub fn grow_giga(args: GrowGigaArgs) -> Effect {
    Effect::new("growGiga", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        if growth_covers(ctx.sink.state, ctx.self_.as_ref(), &card.id).is_none() {
            return;
        }
        let target = TargetSpec::Instance {
            instance_id: card.id.clone(),
        };
        (grant_keyword(GrantKeywordArgs {
            target,
            keyword: Keyword::Giga,
        })
        .apply)(ctx);
        crate::subsystems::fuse::grow_kept_giga(&mut ctx.sink, &card.id);
    })
}
