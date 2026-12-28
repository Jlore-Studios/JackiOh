//! Growing a card to GIGA where it stands (§6.1, R9983008).

use serde::{Deserialize, Serialize};

use super::buff::{GrantKeywordArgs, grant_keyword};
use super::targets::{TargetSpec, instance_of};
use crate::restrictions::spell_cannot_reach;
use crate::script::{Effect, EffectContext};
use crate::wire::Keyword;

/// R9983008: the cards `id` would cover were it made GIGA where it stands; `None` when it can't grow, or when
/// the running card can't reach one of them (R5700061).
pub fn growth_covers(ctx: &EffectContext<'_>, id: &str) -> Option<Vec<String>> {
    let state = &*ctx.sink.state;
    let (_, covers) = crate::subsystems::fuse::giga_growth(state, id)?;
    let passed = covers
        .iter()
        .any(|card| spell_cannot_reach(state, ctx.self_.as_ref(), card));
    (!passed).then(|| covers.into_iter().map(|card| card.id).collect())
}

/// `growGiga`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrowGigaArgs {
    pub target: TargetSpec,
}

/// R9983008: gives the card GIGA, then grows it as a Fuse that keeps one does (R5359000).
pub fn grow_giga(args: GrowGigaArgs) -> Effect {
    Effect::new("growGiga", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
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
