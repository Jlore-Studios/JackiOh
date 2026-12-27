//! R9663030 (VG+ #6 Vamos Machine): return a Unit to its controller's hand ready to attack from there
//! (`crate::hand_attack` holds the attack's rules).

use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, instance_of};
use crate::script::Effect;
use crate::state::find_instance;
use crate::wire::{Keyword, ZoneName};

/// `returnToAttack`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReturnToAttackArgs {
    pub target: TargetSpec,
    /// Made Radiant once in the hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// §6.3 Bounce, then in the hand: Radiant if asked, Ranged, and one attack from there. It was seen going back,
/// so its face shows to the opponent until it leaves (R5865300). A burned or ceased one gets nothing.
pub fn return_to_attack(args: ReturnToAttackArgs) -> Effect {
    Effect::new("returnToAttack", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        crate::effects::move_::bounce_card(ctx, &card);
        let Some(held) = find_instance(ctx.state, &card.id)
            .filter(|live| live.zone.z() == ZoneName::Hand)
            .cloned()
        else {
            return;
        };
        if args.radiant == Some(true) {
            crate::effects::radiant::make_radiant(ctx, &held);
        }
        crate::effects::buff::grant_in_hand(ctx, &held.id, &Keyword::Ranged);
        crate::hand_attack::give_hand_attack(&mut *ctx.state, &held.id);
        crate::revealed_hand::note_seen(&mut *ctx.state, held.controller, [held.id.as_str()]);
    })
}
