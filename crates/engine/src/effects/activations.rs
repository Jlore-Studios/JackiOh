//! Another card's Activate (Stinkyscape #26): refusing a card its abilities (R1876000), and running a card's
//! ability as the running card's effect (R1876001), `spendUse` spending a use it has (R2521003).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::DURABILITY_SPENT_OUT;
use crate::effects::targets::{TargetSpec, instance_by_id_or_spec};
use crate::prompts::{HookInstance, HookResumableOptions, run_hook_resumable};
use crate::script::{ActivationDecl, ActivationUses, Effect, activation_hook, hook};
use crate::state::find_instance_mut;
use crate::subsystems::activate::{
    ACTIVATION_DATA_KEY, ACTIVATIONS_MEMORY_KEY, ActivationPaid, abilities_of, ability_uses_this_turn,
    durability_left, is_acting_on_field, mark_use, spend_durability, uses_allowed_now,
};
use crate::zones::{StandingAt, acting_on, acts_on_field};

/// R1876000: where the refusal is kept; R78's reset clears it as the card leaves the field.
pub const OWN_ACTIVATE_REFUSED_KEY: &str = "ownActivateRefused";

/// `refuseOwnActivate`'s and `runActivation`'s argument: the card (first chosen by default) and its
/// `ability`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ActivationOfArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability: Option<String>,
    /// R2521003 (S #26): run only if unused this turn, then spend every use this turn (Buffed extras too,
    /// R884000). Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spend_use: Option<bool>,
}

/// R3548003: the Refresh ability id; a fusion's second is `refresh#2` (R102).
pub const REFRESH_ABILITY_ID: &str = "refresh";

/// R3548003: whether this id is a Refresh, the engine's or a fusion's copy.
pub fn is_refresh_ability(id: &str) -> bool {
    id == REFRESH_ABILITY_ID || id.starts_with("refresh#")
}

/// Write the card's uses record to the state and the context's copy, as `hero_power` does.
fn write_uses(ctx: &mut crate::script::EffectContext<'_>, id: &str, record: Value) {
    if let Some(card) = find_instance_mut(&mut *ctx.sink.state, id) {
        card.memory
            .insert(ACTIVATIONS_MEMORY_KEY.to_string(), record.clone());
    }
    if let Some(card) = ctx.self_.as_mut().filter(|card| card.id == id) {
        card.memory.insert(ACTIVATIONS_MEMORY_KEY.to_string(), record);
    }
}

/// Drop the card's uses record from the state and the context's copy.
fn drop_uses(ctx: &mut crate::script::EffectContext<'_>, id: &str) {
    if let Some(card) = find_instance_mut(&mut *ctx.sink.state, id) {
        card.memory.shift_remove(ACTIVATIONS_MEMORY_KEY);
    }
    if let Some(card) = ctx.self_.as_mut().filter(|card| card.id == id) {
        card.memory.shift_remove(ACTIVATIONS_MEMORY_KEY);
    }
}

/// R3548003: "Refresh" for Activates: restore this turn's uses of the controller's non-Refresh Activates
/// (`count` becomes the Refresh counts' sum). No cooldown change or event. R5236003: spent Durability stays
/// spent.
pub fn refresh_activates() -> Effect {
    Effect::new("refreshActivates", move |ctx| {
        let turn = ctx.sink.state.turn;
        let controller = ctx.controller;
        let ids: Vec<String> = acting_on(ctx.sink.state, controller, StandingAt::ItsLane)
            .iter()
            .map(|card| card.id.clone())
            .collect();
        for id in ids {
            let state = &*ctx.sink.state;
            let Some(card) = crate::state::find_instance(state, &id).cloned() else {
                continue;
            };
            let is_this_turn = card
                .memory
                .get(ACTIVATIONS_MEMORY_KEY)
                .and_then(|raw| raw.get("turn"))
                .and_then(Value::as_f64)
                == Some(f64::from(turn));
            if !is_this_turn {
                continue;
            }
            let refresh: Vec<String> = abilities_of(state, &card)
                .into_iter()
                .filter(|decl| is_refresh_ability(&decl.id))
                .map(|decl| decl.id)
                .collect();
            if refresh.is_empty() {
                drop_uses(ctx, &id);
                continue;
            }
            let mut kept = serde_json::Map::new();
            let mut count = 0;
            for ability in &refresh {
                let uses = ability_uses_this_turn(state, &card, ability);
                if uses > 0 {
                    kept.insert(ability.clone(), json!(uses));
                    count += uses;
                }
            }
            write_uses(
                ctx,
                &id,
                json!({ "turn": turn, "count": count, "abilities": kept }),
            );
        }
    })
}

/// R3548003: a "Refresh" Activate with `uses` a turn (#11): restores every other Activate; a used Refresh
/// stays spent.
pub fn refresh_ability(uses: ActivationUses) -> ActivationDecl {
    ActivationDecl {
        id: REFRESH_ABILITY_ID.to_string(),
        label: "Refresh".to_string(),
        uses,
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|_| vec![refresh_activates()]),
    }
}

/// R1876000: the named field card is refused its abilities while it stays (`subsystems::activate` reads the
/// mark); `run_activation` still runs them.
pub fn refuse_own_activate(args: ActivationOfArgs) -> Effect {
    Effect::new("refuseOwnActivate", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        if !acts_on_field(ctx.state, &card) {
            return;
        }
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            live.memory
                .insert(OWN_ACTIVATE_REFUSED_KEY.to_string(), Value::Bool(true));
        }
    })
}

/// R1876001: run the named card's ability (`ability`, else its first with no target or mode) as the running
/// card's, the card as `self`. No cost, no play (R384); without `spend_use` no use is spent or read, nor a
/// refusal (R1876000). Never a targeted or moded one, nor a card off the field (R13).
///
/// R2521003: with `spend_use` it needs a use left (`uses_allowed`, B3.2 rules 1, 3 and 9) and spends one
/// (`mark_use`). Still no `activated` event.
pub fn run_activation(args: ActivationOfArgs) -> Effect {
    Effect::new("runActivation", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        if !is_acting_on_field(ctx.state, &card) {
            return;
        }
        let Some(decl) = abilities_of(ctx.state, &card).into_iter().find(|decl| {
            decl.targets.is_empty()
                && decl.modes.is_empty()
                && args.ability.as_ref().is_none_or(|ability| *ability == decl.id)
        }) else {
            return;
        };
        if args.spend_use == Some(true) {
            if ability_uses_this_turn(ctx.state, &card, &decl.id) > 0 {
                return;
            }
            // R5236001: spent Durability, no use to spend.
            if durability_left(ctx.state, &card).is_some_and(|left| left <= DURABILITY_SPENT_OUT) {
                return;
            }
            for _ in 0..uses_allowed_now(ctx.state, &card, &decl) {
                mark_use(ctx.state, &card.id, &decl.id);
            }
            // R5236000: one run is one use: exactly 1 Durability.
            spend_durability(&mut ctx.sink, &card.id);
        }
        let controller = ctx.controller;
        let paid = ActivationPaid {
            ability: decl.id.clone(),
            tributed: Vec::new(),
        };
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert(
            ACTIVATION_DATA_KEY.to_string(),
            serde_json::to_value(&paid).unwrap_or(Value::Null),
        );
        let mut instance = HookInstance::from(&card);
        instance.controller = controller;
        run_hook_resumable(
            ctx,
            instance,
            &activation_hook(&decl.id),
            HookResumableOptions {
                controller: Some(controller),
                targets: Some(Vec::new()),
                modes: Some(Vec::new()),
                data: Some(data),
                exits_from: None,
                parent: None,
            },
        );
    })
}
