//! Animate (docs/classic-sets.md B3.1, R383, R445): the verb ending an Animated Trap's list (Classic #5,
//! #38), the Effect over `animated::animate_card` (CLAUDE.md rule 5).

use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, instance_of};
use crate::script::Effect;
use crate::state::Position;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AnimateArgs {
    /// B3.1 rule 2: Attack unless the text says otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// The card to animate; the script's own by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
}

/// B3.1 rules 2 and 4: move the card from its backrow zone to its lane's unit zone, else the leftmost open
/// one, as a face-up, summoning-sick Unit, never leaving the field. A Unit stays put; with no open zone it
/// stays (a Trap face-up). Not a summon (R445). R2280000: needs Animated and stats.
pub fn animate(args: AnimateArgs) -> Effect {
    Effect::new("animate", move |ctx| {
        let this = TargetSpec::SelfCard;
        let Some(card) = instance_of(ctx, args.target.as_ref().unwrap_or(&this)) else {
            return;
        };
        if crate::animated::animated_kind_of(ctx.state, &card).is_none() {
            return;
        }
        let _ = crate::animated::animate_card(
            ctx,
            &card,
            crate::animated::AnimateOptions {
                position: args.position,
            },
        );
    })
}
