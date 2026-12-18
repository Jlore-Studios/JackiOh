//! VG #190 Deal with the Devil's "End of turn: Discard this" (E14, R7767004): a hand trigger a card prints,
//! a real discard (§6.3), so Cast on Discard casts it (R5865010).

use crate::effects::move_::{DiscardArgs, discard};
use crate::effects::targets::TargetSpec;
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::wire::{GameEvent, GameEventType, ZoneName};

pub const DISCARD_THIS_TRIGGER_ID: &str = "discard-this";

/// R7767004: at its holder's turn end, the card in hand is discarded, before the end-of-turn cleanup's
/// Temporary discards (R637).
pub fn discard_this_trigger() -> TriggerDef {
    TriggerDef::new(
        DISCARD_THIS_TRIGGER_ID,
        &[GameEventType::TurnEnded],
        run_discard_this,
    )
}

fn run_discard_this(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let Some(self_) = ctx.live_self().cloned() else {
        return vec![];
    };
    if self_.zone.z() != ZoneName::Hand {
        return vec![];
    }
    match event {
        GameEvent::TurnEnded { player, .. } if *player == ctx.controller => {}
        _ => return vec![],
    }
    vec![discard(DiscardArgs {
        target: Some(TargetSpec::Instance {
            instance_id: self_.id.clone(),
        }),
    })]
}
