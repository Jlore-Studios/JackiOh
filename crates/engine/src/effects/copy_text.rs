//! Copy a Unit's text (R1850000; Stinkyscape #20) while the copier stays on the field.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::effects::targets::{TargetSpec, instance_by_id_or_spec};
use crate::script::Effect;
use crate::state::{find_instance, find_instance_mut};
use crate::subsystems::unit_text::{UNIT_TEXT_KEY, text_def_of};
use crate::wire::{CardType, GameEvent};

/// `copyUnitText`'s argument: the Unit (default first chosen); `radiant` copies its Radiant text.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CopyUnitTextArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R1850000: the running card copies the text a field Unit runs now, on its face or (`radiant`) its Radiant
/// face; name, cost, type, tags and stats stay. Reported as an in-place `transformed`. Nothing if the copier
/// is off the field or Immutable (§6.1, R23), or the target is no field Unit, the copier, or Vanilla (§6.3).
/// A copied keyword-drawing Aura draws the copier's own (R4839000).
pub fn copy_unit_text(args: CopyUnitTextArgs) -> Effect {
    Effect::new("copyUnitText", move |ctx| {
        let Some(copier) = ctx
            .self_
            .as_ref()
            .and_then(|me| find_instance(ctx.state, &me.id))
            .cloned()
        else {
            return;
        };
        if !crate::zones::acts_on_field(ctx.state, &copier) || crate::layers::is_immutable(ctx.state, &copier)
        {
            return;
        }
        let Some(source) = instance_by_id_or_spec(ctx, None, args.target.as_ref()) else {
            return;
        };
        let Some(source) = find_instance(ctx.state, &source.id).cloned() else {
            return;
        };
        if source.id == copier.id
            || source.vanilla
            || !crate::zones::acts_on_field(ctx.state, &source)
            || crate::faces::card_type_of(ctx.state, &source) != CardType::Unit
        {
            return;
        }
        let (def_id, radiant) = text_def_of(&source);
        let record = json!({ "defId": def_id, "radiant": radiant || args.radiant == Some(true) });
        if let Some(live) = find_instance_mut(ctx.state, &copier.id) {
            live.memory.insert(UNIT_TEXT_KEY.to_string(), record);
        }
        // R4839000: draw the copier's own keywords.
        crate::effects::buff::top_up_to_number(ctx, &copier.id);
        ctx.events.push(GameEvent::Transformed {
            instance_id: copier.id.clone(),
            from_def_id: copier.def_id.clone(),
            to_def_id: copier.def_id.clone(),
            new_instance_id: copier.id.clone(),
            hidden_from: None,
            creator: None,
        });
    })
}
