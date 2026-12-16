//! Rank shifts (issue #7771, E29, R7771004): VG #211 Unbalanced 5-Stack's "decrease its rank by 1" and
//! "increase their rank by 1", on a Unit's stay (`CardInstance.rank_shift`, `ranks.rs`).

use serde::{Deserialize, Serialize};

use crate::config::{RANK_MIN, RANK_SHIFT_STEP};
use crate::effects::targets::{TargetSpec, instance_by_id_or_spec};
use crate::script::Effect;
use crate::state::find_instance_mut;
use crate::wire::ZoneName;

/// `shift_rank`'s argument: the card, by id or a pick, and how many ranks (below 0: down).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ShiftRankArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    pub by: i32,
}

/// R7771004 (VG #211): "decrease its rank by 1", `RANK_SHIFT_STEP` down.
pub fn rank_down(instance_id: impl Into<String>) -> Effect {
    shift_rank(ShiftRankArgs {
        instance_id: Some(instance_id.into()),
        by: -RANK_SHIFT_STEP,
        ..ShiftRankArgs::default()
    })
}

/// R7771004 (VG #211): "increase their rank by 1", `RANK_SHIFT_STEP` up.
pub fn rank_up(instance_id: impl Into<String>) -> Effect {
    shift_rank(ShiftRankArgs {
        instance_id: Some(instance_id.into()),
        by: RANK_SHIFT_STEP,
        ..ShiftRankArgs::default()
    })
}

/// R7771004: shift a card on the field `by` ranks for its stay (R78's reset ends it). A shift down stops at
/// `RANK_MIN` (a rank-0 card shifted down stays 0, and one shift up raises it again); a card the effect does
/// not reach (Dormant, R1839000) is passed by.
pub fn shift_rank(args: ShiftRankArgs) -> Effect {
    Effect::new("shiftRank", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        if card.zone.z() != ZoneName::Field || crate::restrictions::unaffected_by(ctx, &card) {
            return;
        }
        let by = match crate::ranks::rank_of(ctx.state, &card) {
            Some(rank) => args.by.max(RANK_MIN - rank),
            None => args.by,
        };
        if by == 0 {
            return;
        }
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            let shift = live.rank_shift.unwrap_or(0) + by;
            live.rank_shift = (shift != 0).then_some(shift);
        }
    })
}
