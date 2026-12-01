//! Hearthstone's yellow glow (SPEC §10.8, §10.9, R195), decided by the engine, never the client (CLAUDE.md
//! rule 7; SURFACE §4.1).
//!
//! First match decides: game over, a field card the viewer does not control, or a hand card off the viewer's
//! main phase or with a prompt open -> false, no hook call (§9.1); `conditionMet` true -> true (a fused def's
//! hooks are or-ed, R196); a granted condition holding now (R662, §10.5 steps 3 and 5) -> true; else false.

use crate::query::{gifted_would_make_radiant, granted_combo_live};
use crate::script::{ConditionContext, ConditionZone};
use crate::state::{CardInstance, GameState};
use crate::subsystems::copied_text::{running_script_of, text_face_of};
use crate::wire::{Phase, PlayerId};

/// R195: whether `viewer` sees `card` glowing. Calls the hook at most once.
pub fn condition_active(
    state: &GameState,
    card: &CardInstance,
    viewer: PlayerId,
    zone: ConditionZone,
) -> bool {
    if state.result.is_some() {
        return false;
    }
    if zone == ConditionZone::Field && card.controller != viewer {
        return false;
    }
    if zone == ConditionZone::Hand
        && !(state.phase == Phase::Main && state.active == viewer && state.pending.is_none())
    {
        return false;
    }
    // B5 E14, R547: a copier glows for the text it has.
    let hook = running_script_of(state, card).condition_met.clone();
    if let Some(hook) = hook {
        let face: CardInstance = text_face_of(state, card).clone();
        let met = hook(ConditionContext {
            state,
            self_: &face,
            controller: viewer,
            radiant: face.radiant,
            zone,
            your_turn: state.active == viewer,
        });
        if met {
            return true;
        }
    }
    zone == ConditionZone::Hand && granted_condition_holds(state, card, viewer)
}

/// R662: a granted condition holds now: a Combo branch or Gifted Program's Radiant.
fn granted_condition_holds(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    granted_combo_live(state, viewer) || gifted_would_make_radiant(state, viewer, card)
}
