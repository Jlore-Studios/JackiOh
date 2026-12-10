//! Summon this from your hand or deck (docs/classic-sets.md B5 E26; Classic #66, Classic+ #37): §6.3's Summon
//! of an existing card, no Cry (R1), into the row's leftmost open zone (R64), else an empty Locked one
//! (R688), sick for its turn (§4.1); nothing when the row is full or the card left hand and library.

use serde_json::json;

use crate::effects::summon::{SummonArgs, summon};
use crate::effects::targets::TargetSpec;
use crate::prelude::json_as;
use crate::script::Effect;
use crate::wire::ZoneName;

/// B5 E26: summon the running card out of hand or library (no Cry, R64).
pub fn summon_this() -> Effect {
    Effect::new("summonThis", |ctx| {
        let zone = ctx.live_self().map(|me| me.zone.z());
        if zone != Some(ZoneName::Hand) && zone != Some(ZoneName::Library) {
            return;
        }
        // `{ of: "self" }` from JSON, naming no `TargetSpec` variant.
        let this: TargetSpec = json_as(json!({ "of": "self" }));
        let effect = summon(SummonArgs {
            instance: Some(this),
            ..SummonArgs::default()
        });
        (effect.apply)(ctx);
    })
}
