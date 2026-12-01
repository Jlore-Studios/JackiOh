//! Rotate as a verb (SPEC §6.3, §3.1, §3.2; R14, R88, R831000; §8.3 #52).
//!
//! A wrapper of `subsystems/rotation.rs`, which holds the topology (R13, R12, R14, R88, R4, R11,
//! R831000; #52's radiant face), since `rotate_rings` mutates the board, which a script may not
//! (CLAUDE.md rule 5).
//! §3.1 reads left and right from the rotating player's seat.

use serde::{Deserialize, Serialize};

use crate::script::Effect;
use crate::subsystems::rotation::{RotationArgs, rotate_rings};
use crate::wire::RotationDirection;

use super::targets::{PlayerSpec, player_of};

/// `rotate`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RotateArgs {
    pub direction: RotationDirection,
    /// Whose seat left and right are read from (§3.1); default the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perspective: Option<PlayerSpec>,
    /// #52's radiant bounce; default the running face (§5.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// §6.3 Rotate: every field card steps around its ring in the declared direction (R81: a play choice). An
/// empty board still emits `rotated` (§10.10).
pub fn rotate(args: RotateArgs) -> Effect {
    Effect::new("rotate", move |ctx| {
        let rotation = RotationArgs {
            direction: args.direction,
            perspective: player_of(ctx, args.perspective.unwrap_or(PlayerSpec::SelfSide)),
            radiant: Some(args.radiant.unwrap_or(ctx.radiant)),
        };
        let _ = rotate_rings(ctx, &rotation);
    })
}
