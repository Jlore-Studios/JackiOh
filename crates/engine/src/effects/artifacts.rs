//! Artifacts' verbs (R6063205): disabling one, disabling a side's, and the Discover over a side's artifacts
//! answered by whichever seat a card names (A18.1 Honest Work, A18.2 Bootstraps). An artifact is otherwise out
//! of every verb's reach (`crate::artifacts`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::targets::{PlayerSpec, player_of};
use crate::catalog::def_of;
use crate::config::DISCOVER_OPTIONS;
use crate::prompts::{OpenPromptArgs, open_prompt, resume_self};
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, PromptOption, find_instance, find_instance_mut};
use crate::wire::{PromptKind, Selection};

/// `disable_artifact`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DisableArtifactArgs {
    /// The artifact; absent, every artifact the run's picks name (a `discover_artifact` answer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// R6063205: disable an artifact for the rest of the game: it stays in its zone, shown, and no hook of it
/// answers again. Anything but an artifact, or one already disabled, is passed by.
pub fn disable_artifact(args: DisableArtifactArgs) -> Effect {
    Effect::new("disableArtifact", move |ctx| {
        let ids: Vec<String> = match &args.instance_id {
            Some(id) => vec![id.clone()],
            None => picked_ids(ctx),
        };
        for id in ids {
            disable(ctx, &id);
        }
    })
}

/// `disable_artifacts`' arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DisableArtifactsArgs {
    /// Whose artifacts, relative to the running card's controller; default the enemy's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// One left as it is ("every other is disabled").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except: Option<String>,
}

/// R6063205: disable every artifact of a side but `except`, in zone order.
pub fn disable_artifacts(args: DisableArtifactsArgs) -> Effect {
    Effect::new("disableArtifacts", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::Enemy));
        let ids: Vec<String> = crate::artifacts::artifacts_of(ctx.state, player)
            .iter()
            .map(|card| card.id.clone())
            .filter(|id| args.except.as_ref() != Some(id))
            .collect();
        for id in ids {
            disable(ctx, &id);
        }
    })
}

/// `discover_artifact`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverArtifactArgs {
    /// The resume step the answer re-enters, run as the running card's controller.
    pub step: String,
    /// Whose artifacts are offered, relative to the running card's controller; default the enemy's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<PlayerSpec>,
    /// Who chooses; default the seat whose artifacts they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerSpec>,
    /// How many are offered, drawn at random without replacement; default `DISCOVER_OPTIONS` (§6.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    /// R6063413: only these artifacts (instance ids) may be offered, the rest of the side's passed by (A18.1
    /// Honest Work's "Obtainable" ones); absent, every live one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
}

/// R6063205: a Discover over a side's live artifacts (§6.3: up to `count` at random, without replacement),
/// asked of `by`, the step resumed as the running card's controller; `chosen_artifact` reads the pick. A side
/// with no live artifact asks nothing.
pub fn discover_artifact(args: DiscoverArtifactArgs) -> Effect {
    Effect::new("discoverArtifact", move |ctx| {
        let of = player_of(ctx, args.of.unwrap_or(PlayerSpec::Enemy));
        let chooser = args.by.map_or(of, |by| player_of(ctx, by));
        let pool: Vec<CardInstance> = crate::artifacts::live_artifacts_of(ctx.state, of)
            .filter(|card| args.only.as_ref().is_none_or(|only| only.contains(&card.id)))
            .cloned()
            .collect();
        if pool.is_empty() {
            return;
        }
        let shuffled = ctx.rng.shuffle(&pool);
        let count = usize::try_from(args.count.unwrap_or(DISCOVER_OPTIONS).max(1)).unwrap_or(1);
        let options: Vec<PromptOption> = shuffled
            .iter()
            .take(count)
            .map(|card| PromptOption {
                key: format!("instance:{}", card.id),
                label: def_of(Some(&*ctx.state), &card.def_id).name.clone(),
                selection: Selection::Instance {
                    instance_id: card.id.clone(),
                },
                cost: None,
                radiant: card.radiant.then_some(true),
            })
            .collect();
        let owner = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        open_prompt(
            ctx,
            OpenPromptArgs {
                player: chooser,
                kind: PromptKind::Discover,
                aim: None,
                prompt: args
                    .prompt
                    .clone()
                    .unwrap_or_else(|| "Discover one of your artifacts".to_string()),
                options,
                min: None,
                max: None,
                budget: None,
                owner: Some(owner),
                resume,
            },
        );
    })
}

/// R6063205: the artifact a `discover_artifact` answer picked, if any.
pub fn chosen_artifact(ctx: &EffectContext<'_>) -> Option<String> {
    picked_ids(ctx).into_iter().next()
}

/// The artifacts among the run's picks, in pick order.
fn picked_ids(ctx: &EffectContext<'_>) -> Vec<String> {
    ctx.targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        })
        .filter(|id| find_instance(ctx.state, id).is_some_and(crate::artifacts::is_artifact))
        .collect()
}

fn disable(ctx: &mut EffectContext<'_>, instance_id: &str) {
    if let Some(card) = find_instance_mut(ctx.state, instance_id)
        && crate::artifacts::is_artifact(card)
        && !crate::artifacts::is_disabled(card)
    {
        card.disabled = Some(true);
    }
}
