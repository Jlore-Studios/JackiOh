//! Trigger a Cry (docs/classic-sets.md B5 E13, R467), over `crate::cry_trigger`, which owns the sequence.

use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, instance_on_its_stay, resolve_target};
use crate::cry_trigger::{cry_place_of, trigger_cry_of, trigger_random_cry_of};
use crate::damage::DamageTarget;
use crate::script::Effect;
use crate::state::{CardInstance, GameState};

/// `trigger_cry`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TriggerCryArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// R1869001: the controller's choices drawn at random, as R1855001's are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random: Option<bool>,
}

/// B5 E13: trigger the Cry of `target` (default the first choice) or `instanceId`, chosen by this card's
/// controller or (`random`) the rng (R1869001). A pile top or face-up Field Spell runs it as itself
/// (R1873003), a graveyard Unit with no "this".
pub fn trigger_cry(args: TriggerCryArgs) -> Effect {
    Effect::new("triggerCry", move |ctx| {
        let card = match &args.instance_id {
            Some(instance_id) => instance_on_its_stay(ctx, instance_id),
            None => {
                let first_choice = TargetSpec::Chosen { index: None };
                match resolve_target(ctx, args.target.as_ref().unwrap_or(&first_choice)) {
                    Some(DamageTarget::Unit { instance }) => Some(instance),
                    _ => None,
                }
            }
        };
        let Some(card) = card else {
            return;
        };
        let controller = ctx.controller;
        if args.random == Some(true) {
            trigger_random_cry_of(ctx, &card, controller);
        } else {
            trigger_cry_of(ctx, &card, controller);
        }
    })
}

/// B5 E13: whether this card's Cry can trigger where it lies (a target check).
pub fn has_triggerable_cry(state: &GameState, card: &CardInstance) -> bool {
    cry_place_of(state, card).is_some()
}

/// `trigger_death`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TriggerDeathArgs {
    /// The card whose Death runs, on its stay at the script's start (R174).
    pub instance_id: String,
}

/// R4154205 (Stinkyscape #70): run `instanceId`'s Death as it stands, without its dying, as its controller's;
/// nothing if off the field or Deathless.
pub fn trigger_death(args: TriggerDeathArgs) -> Effect {
    Effect::new("triggerDeath", move |ctx| {
        let Some(card) = instance_on_its_stay(ctx, &args.instance_id) else {
            return;
        };
        crate::state_check::run_death_hooks(ctx, std::slice::from_ref(&card));
    })
}
