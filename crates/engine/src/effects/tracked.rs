//! R5865314 (VG #54 Viola): plays a card tracks on itself (`CardInstance.tracked_plays`).

use serde::{Deserialize, Serialize};

use crate::recursion_log::FaceUpPlay;
use crate::script::Effect;
use crate::state::{CardInstance, find_instance, find_instance_mut};

/// `trackPlay`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TrackPlayArgs {
    pub def_id: String,
    #[serde(default)]
    pub radiant: bool,
    /// The most kept, the oldest dropped first (#54's 3).
    pub keep: i32,
    /// R7782004 (VG #124 Songbird): the card that notes it, by instance id; absent, the running card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// R5865314: the running card (R7782004: or the one named), on the field, notes one play; one off the field
/// notes nothing (R174).
pub fn track_play(args: TrackPlayArgs) -> Effect {
    Effect::new("trackPlay", move |ctx| {
        let named = args.instance_id.clone();
        let Some(this) = named.or_else(|| ctx.self_.as_ref().map(|card| card.id.clone())) else {
            return;
        };
        if !find_instance(ctx.state, &this).is_some_and(|card| card.zone.z() == crate::wire::ZoneName::Field)
        {
            return;
        }
        let type_ = crate::catalog::def_of(Some(&*ctx.state), &args.def_id).type_;
        let turn = ctx.state.turn;
        let keep = usize::try_from(args.keep).unwrap_or(0);
        let Some(live) = find_instance_mut(ctx.state, &this) else {
            return;
        };
        let mut plays = live.tracked_plays.take().unwrap_or_default();
        plays.push(FaceUpPlay {
            def_id: args.def_id.clone(),
            radiant: args.radiant,
            type_,
            chinese: None,
            turn,
        });
        let from = plays.len().saturating_sub(keep);
        plays.drain(..from);
        live.tracked_plays = (!plays.is_empty()).then_some(plays);
    })
}

/// R5865314 (Power Ballad's "consume them all"): the running card forgets its tracked plays.
pub fn clear_tracked_plays() -> Effect {
    Effect::new("clearTrackedPlays", move |ctx| {
        let Some(this) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
            return;
        };
        if let Some(live) = find_instance_mut(ctx.state, &this) {
            live.tracked_plays = None;
        }
    })
}

/// R5865314: the plays `card` tracks, oldest first.
pub fn tracked_plays_of(card: &CardInstance) -> Vec<FaceUpPlay> {
    card.tracked_plays.clone().unwrap_or_default()
}
