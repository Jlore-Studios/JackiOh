//! "…, then …" after the deaths a list's destroys caused (SPEC §4.5, R59, R113, R174; Classic #43).
//!
//! A destroy only marks and §4.5's check follows the effect (R59), so this checks mid-list (§4.5 steps 1–5)
//! and applies the rest on a fresh stay mark (R174), a Reborn body arriving anew (R83). A Death hook may ask
//! (R113): check and rest are a part's two entries, so a resume re-enters at the rest.

use std::sync::Arc;

use serde_json::Value;

use crate::resolve::lazy_part;
use crate::script::{Effect, EffectContext, EffectExpand, EffectPart, Memo};
use crate::state_check::state_check;
use crate::stays::exit_mark;

/// `after_state_check`'s rest of the text, built after the check.
pub type AfterCheckBuild = Arc<dyn Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync>;

/// Run `f` with `exits_from` set, then restore the mark.
fn with_exits_from<R>(
    ctx: &mut EffectContext<'_>,
    exits_from: u32,
    f: impl FnOnce(&mut EffectContext<'_>) -> R,
) -> R {
    let before = ctx.exits_from.replace(exits_from);
    let out = f(ctx);
    ctx.exits_from = before;
    out
}

/// The effect (a part's entries too) at the fresh mark.
fn at_mark(effect: Effect, exits_from: u32) -> Effect {
    let apply = effect.apply.clone();
    let expand: Option<EffectExpand> = effect.expand.clone().map(|expand| -> EffectExpand {
        Arc::new(move |ctx: &mut EffectContext<'_>, memo: &Memo| {
            let built = with_exits_from(ctx, exits_from, |ctx| expand(ctx, memo));
            EffectPart {
                effects: built
                    .effects
                    .into_iter()
                    .map(|inner| at_mark(inner, exits_from))
                    .collect(),
                memo: built.memo,
            }
        })
    });
    Effect {
        kind: effect.kind,
        apply: Arc::new(move |ctx: &mut EffectContext<'_>| {
            with_exits_from(ctx, exits_from, |ctx| apply(ctx));
        }),
        expand,
    }
}

/// The outer part's memo; its shape is fixed.
const PART_MEMO: &str = "afterStateCheck";

/// §4.5 here: resolve everything marked so far.
fn check_now() -> Effect {
    Effect::new("stateCheckNow", |ctx| {
        if ctx.state.result.is_some() {
            return;
        }
        state_check(ctx);
    })
}

/// §4.5, R59: check, then apply `build`'s rest (after any answer, R113) on a fresh stay (R174).
pub fn after_state_check(
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    let build: AfterCheckBuild = Arc::new(build);
    lazy_part(
        "afterStateCheck",
        move |_ctx: &mut EffectContext<'_>, _memo: &Memo| {
            let build = build.clone();
            EffectPart {
                effects: vec![
                    check_now(),
                    lazy_part(
                        "afterStateCheck:rest",
                        move |ctx: &mut EffectContext<'_>, memo: &Memo| {
                            let exits_from = match memo {
                                Some(value @ Value::Number(_)) => value.as_f64().map(|mark| mark as u32),
                                _ => None,
                            }
                            .unwrap_or_else(|| exit_mark(ctx.state));
                            let effects = with_exits_from(ctx, exits_from, |ctx| build(ctx))
                                .into_iter()
                                .map(|effect| at_mark(effect, exits_from))
                                .collect();
                            EffectPart {
                                effects,
                                memo: Some(Value::from(exits_from)),
                            }
                        },
                    ),
                ],
                // A memo survives a JSON round trip.
                memo: Some(Value::String(PART_MEMO.to_string())),
            }
        },
    )
}
