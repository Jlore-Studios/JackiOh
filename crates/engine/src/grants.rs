//! ME-GRANT (docs/meditative-set.md M5, MD-D13): granted Death abilities, held as plain data.
//!
//! The hook lives in the granter's `Script.grants`; the instance holds only name, face and numbers, so state
//! stays JSON and replays exactly. A grant acts as a granted keyword (§10.4): shown, kept by a copy (R57) and
//! a Vanilla, lost leaving the field (R78).

use indexmap::IndexMap;
use serde_json::{Value, json};

use std::sync::Arc;

use crate::script::{Effect, EffectContext, EffectExpand, EffectPart, Hook, Memo, hook};
use crate::state::{CardInstance, GameState, Grant, GrantOn};

/// The `data` key a granted Death runs under: the grant's JSON, read by `grant_param`.
pub const GRANT_DATA_KEY: &str = "__grant";

/// The hook grant `<defId>#<key>` names on face `radiant`; `None` (doing nothing, not failing) when malformed
/// or unregistered.
pub fn grant_hook(state: &GameState, def_id: &str, radiant: bool, key: &str) -> Option<Hook> {
    crate::scripts::face_ref(state, def_id, radiant)
        .grants
        .get(key)
        .cloned()
}

/// §4.5 step 3 (MD-D13): own Death, then each granted one in order, from the snapshot (R78) so a resume
/// rebuilds it. A grant's JSON sits under `GRANT_DATA_KEY`, the caller's data restored after.
pub fn death_hook_of(state: &GameState, snapshot: &CardInstance) -> Option<Hook> {
    let own = crate::scripts::script_of(state, snapshot).death.clone();
    with_grants(own, grants_on(snapshot, GrantOn::Death))
}

/// R8394000: whether the card's text has a Death ability, own (a `death_when` one only while it holds) or
/// granted.
pub fn has_death_ability(state: &GameState, card: &CardInstance) -> bool {
    let script = crate::scripts::script_of(state, card);
    let own = script.death.is_some()
        && script.death_when.as_ref().is_none_or(|when| {
            when(crate::script::HookArgs {
                state,
                self_: card,
                radiant: card.radiant,
            })
        });
    own || !grants_on(card, GrantOn::Death).is_empty()
}

/// R5237006: the grants a card holds that run `on` (absent is Death), in order.
fn grants_on(card: &CardInstance, on: GrantOn) -> Vec<Grant> {
    card.grants
        .iter()
        .flatten()
        .filter(|grant| grant.on.unwrap_or(GrantOn::Death) == on)
        .cloned()
        .collect()
}

/// R5237006: whether a card holds a granted End of turn ability (FvH #79).
pub fn has_end_of_turn_grant(card: &CardInstance) -> bool {
    card.grants
        .iter()
        .flatten()
        .any(|grant| grant.on == Some(GrantOn::EndOfTurn))
}

/// R5237006 (FvH #79): own End of turn, then each granted one, built from the card alone.
pub fn end_of_turn_hook_of(state: &GameState, card: &CardInstance) -> Option<Hook> {
    let own = crate::scripts::script_of(state, card).end_of_turn.clone();
    with_grants(own, grants_on(card, GrantOn::EndOfTurn))
}

/// ME-GRANT, R5237006: `own`, then each of `grants`' hooks.
fn with_grants(own: Option<Hook>, grants: Vec<Grant>) -> Option<Hook> {
    if grants.is_empty() {
        return own;
    }
    Some(hook(move |ctx| {
        let mut out = Vec::new();
        if let Some(own) = own.clone() {
            out.extend(own(ctx));
        }
        for grant in &grants {
            let Some((def_id, key)) = grant.grant.split_once('#') else {
                continue;
            };
            let Some(hook) = grant_hook(ctx.state, def_id, grant.radiant, key) else {
                continue;
            };
            let staged = json!({
                "grant": grant.grant,
                "radiant": grant.radiant,
                "params": grant.params,
            });
            // R5696000: its effects run under the grant too, so what they make is credited to the granter.
            let effects = under_grant(ctx, &staged, |ctx| hook(ctx));
            out.extend(
                effects
                    .into_iter()
                    .map(|effect| as_granted(effect, staged.clone())),
            );
        }
        out
    }))
}

/// ME-GRANT: `run` with `grant` under `GRANT_DATA_KEY`, the caller's data restored after.
fn under_grant<T>(
    ctx: &mut EffectContext<'_>,
    grant: &Value,
    run: impl FnOnce(&mut EffectContext<'_>) -> T,
) -> T {
    let saved = ctx.data.insert(GRANT_DATA_KEY.to_string(), grant.clone());
    let out = run(ctx);
    match saved {
        Some(value) => {
            ctx.data.insert(GRANT_DATA_KEY.to_string(), value);
        }
        None => {
            ctx.data.shift_remove(GRANT_DATA_KEY);
        }
    }
    out
}

/// R5696000: `effect` applied, and each part of it built (R77, R102), under `grant`, so
/// `generators::record_maker` reads the granter (`granter_of`) whatever card runs the hook.
fn as_granted(effect: Effect, grant: Value) -> Effect {
    let Effect { kind, apply, expand } = effect;
    let applying = grant.clone();
    Effect {
        kind,
        apply: Arc::new(move |ctx: &mut EffectContext<'_>| under_grant(ctx, &applying, |ctx| apply(ctx))),
        expand: expand.map(|expand| -> EffectExpand {
            Arc::new(move |ctx: &mut EffectContext<'_>, memo: &Memo| {
                let part = under_grant(ctx, &grant, |ctx| expand(ctx, memo));
                EffectPart {
                    effects: part
                        .effects
                        .into_iter()
                        .map(|effect| as_granted(effect, grant.clone()))
                        .collect(),
                    memo: part.memo,
                }
            })
        }),
    }
}

/// R5696000: the card whose granted ability `ctx` runs, and the grant's face; `None` outside one.
pub fn granter_of(ctx: &EffectContext<'_>) -> Option<(String, bool)> {
    let grant = ctx.data.get(GRANT_DATA_KEY)?;
    let (def_id, _) = grant.get("grant")?.as_str()?.split_once('#')?;
    let radiant = grant.get("radiant").and_then(Value::as_bool).unwrap_or(false);
    Some((def_id.to_string(), radiant))
}

/// ME-GRANT: the running grant's number for `key`, else the face's, never 0 by accident.
pub fn grant_param(ctx: &EffectContext<'_>, key: &str) -> i32 {
    let grant = ctx.data.get(GRANT_DATA_KEY);
    if let Some(hit) = grant
        .and_then(|grant| grant.get("params"))
        .and_then(|params| params.get(key))
        .and_then(Value::as_i64)
    {
        return hit as i32;
    }
    grant
        .and_then(|grant| grant.get("grant"))
        .and_then(Value::as_str)
        .and_then(|name| name.split_once('#'))
        .and_then(|(def_id, _)| {
            let radiant = grant
                .and_then(|grant| grant.get("radiant"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            crate::catalog::find_def(Some(ctx.state), def_id).and_then(|def| {
                def.params.as_ref().and_then(|params| {
                    params
                        .iter()
                        .find(|param| param.key == key)
                        .map(|param| if radiant { param.radiant } else { param.base })
                })
            })
        })
        .unwrap_or(0)
}

/// ME-GRANT: each grant's face text with its numbers, or its name when the face is gone.
pub fn grant_texts(state: &GameState, card: &CardInstance) -> Option<Vec<String>> {
    let grants = card.grants.as_ref().filter(|grants| !grants.is_empty())?;
    let mut out = Vec::new();
    for grant in grants {
        let Some((def_id, key)) = grant.grant.split_once('#') else {
            continue;
        };
        let Some(def) = crate::catalog::find_def(Some(state), def_id) else {
            continue;
        };
        let face = if grant.radiant {
            crate::wire::FaceKind::Radiant
        } else {
            crate::wire::FaceKind::Base
        };
        let Some(text) = def.face(face).grants.as_ref().and_then(|grants| grants.get(key)) else {
            continue;
        };
        let values: IndexMap<String, i32> = grant.params.clone();
        out.push(crate::wire::fill_text(text, def, face, Some(&values)));
    }
    if out.is_empty() { None } else { Some(out) }
}
