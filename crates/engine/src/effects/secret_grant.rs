//! A keyword granted in secret (R5238001, FvH #46): real on the target, while the other seat sees it on the
//! target and every decoy alike.
//!
//! The disguise is `CardInstance.shown_to_opponent` (`keywords_shown_to`, `believe_secret_grants`); R78's
//! reset takes it off (`zones::reset_instance`). No event, as a hidden Nerf (R1845000): a `keywordGranted`
//! would name the real card. The target is picked beforehand, so no prompt.

use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, resolve_target};
use crate::damage::DamageTarget;
use crate::script::Effect;
use crate::state::{CardInstance, GameState, every_instance, find_instance_mut};
use crate::wire::{Keyword, PlayerId};

/// `grantKeywordSecretly`'s argument: the target, the decoys and the keyword.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SecretGrantArgs {
    pub target: TargetSpec,
    /// Ids also shown the keyword (the target among them or not).
    pub decoys: Vec<String>,
    pub keyword: Keyword,
}

/// R5238001: grant as `grant_keyword` does (§10.4; R5113000), with no event, then mark the target and decoys
/// found. A target naming no card fizzles it all.
pub fn grant_keyword_secretly(args: SecretGrantArgs) -> Effect {
    Effect::new("grantKeywordSecretly", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        if !crate::restrictions::immutable_keeps_off(ctx, &instance)
            && let Some(live) = find_instance_mut(ctx.state, &instance.id)
        {
            crate::effects::buff::grant_onto(live, &args.keyword);
        }
        let mut marked: Vec<String> = vec![instance.id.clone()];
        for decoy in &args.decoys {
            if !marked.contains(decoy) {
                marked.push(decoy.clone());
            }
        }
        for id in marked {
            if let Some(card) = find_instance_mut(ctx.state, &id) {
                show_to_opponent(card, &args.keyword);
            }
        }
    })
}

/// R5238001: the disguise on one card, once per kind.
fn show_to_opponent(card: &mut CardInstance, keyword: &Keyword) {
    let shown = card.shown_to_opponent.get_or_insert_with(Vec::new);
    if !shown.iter().any(|held| held.kind() == keyword.kind()) {
        shown.push(keyword.clone());
    }
}

/// R5238001: `keywords` to the controller; to the other seat, plus each disguised keyword it lacks.
pub fn keywords_shown_to(card: &CardInstance, viewer: PlayerId, keywords: Vec<Keyword>) -> Vec<Keyword> {
    let Some(shown) = card.shown_to_opponent.as_ref() else {
        return keywords;
    };
    if viewer == card.controller {
        return keywords;
    }
    let mut out = keywords;
    for keyword in shown {
        if !out.iter().any(|held| held.kind() == keyword.kind()) {
            out.push(keyword.clone());
        }
    }
    out
}

/// R5238001: whether any card wears a disguise, so a one-seat copy must `believe_secret_grants`.
pub fn any_secret_grant(state: &GameState) -> bool {
    every_instance(state).any(|card| card.shown_to_opponent.is_some())
}

/// R5238001: `viewer`'s copy is granted the disguised keywords on cards it does not control, then every
/// disguise drops, so it cannot tell which was real. Called by `redact`, `concealed_copy` and
/// `combat_forecast`, after `forget_hidden_nerfs`.
pub fn believe_secret_grants(state: &mut GameState, viewer: PlayerId) {
    let marked: Vec<String> = every_instance(state)
        .filter(|card| card.shown_to_opponent.is_some())
        .map(|card| card.id.clone())
        .collect();
    for id in marked {
        let Some(card) = find_instance_mut(state, &id) else {
            continue;
        };
        let shown = card.shown_to_opponent.take().unwrap_or_default();
        if card.controller == viewer {
            continue;
        }
        for keyword in shown {
            if !card
                .granted_keywords
                .iter()
                .any(|held| held.kind() == keyword.kind())
            {
                card.granted_keywords.push(keyword);
            }
        }
    }
}
