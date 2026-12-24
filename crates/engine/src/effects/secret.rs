//! ME-SECRET's verbs (Meditative MB05, R860–R865; docs/meditative-set.md); they write the state so scripts
//! stay effect lists (CLAUDE.md rule 5).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::add_to_hand::{AddToHandArgs, add_to_hand};
use super::delay::{DelayArgs, DelayAt, DelayPlayer, delay};
use super::targets::PlayerSpec;
use crate::prompts::RESUME_HOOK;
use crate::script::Effect;
use crate::secrets::{SECRET_KEY, judge, secret_of};
use crate::state::SecretRecord;
use crate::wire::{GameEvent, Phase, PredictOutcome, SecretChoice};

/// The linked card, carrying the secret's id (R862).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SecretLink {
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
}

/// `keep_secret`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct KeepSecretArgs {
    pub choice: SecretChoice,
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<SecretLink>,
}

/// `guess_secret`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GuessSecretArgs {
    pub secret_id: String,
    pub guess: SecretChoice,
}

/// `resolve_secret`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ResolveSecretArgs {
    pub secret_id: String,
}

/// R860, R861: file the choice as a secret (only its existence told), arm the reward, hand over the link; the
/// id comes off `next_id`, moved only when a secret is kept (D14), so replays match.
pub fn keep_secret(args: KeepSecretArgs) -> Effect {
    Effect::new("keepSecret", move |ctx| {
        let controller = ctx.controller;
        let id = format!("secret-{}", ctx.state.next_id);
        ctx.state.next_id += 1;
        ctx.state.secrets.get_or_insert_with(Vec::new).push(SecretRecord {
            id: id.clone(),
            owner: controller,
            choice: Some(args.choice),
            revealed: None,
        });
        ctx.events.push(GameEvent::SecretChosen {
            player: controller,
            secret_id: id.clone(),
        });
        // R861: the caster's `next` start-of-turn delayed step (R62), carrying the id, not the choice.
        let mut data = IndexMap::new();
        data.insert(SECRET_KEY.to_string(), Value::String(id.clone()));
        (delay(DelayArgs {
            at: DelayAt {
                phase: Phase::Start,
                player: DelayPlayer::SelfSide,
            },
            step: args.step.clone(),
            hook: Some(RESUME_HOOK.to_string()),
            data: Some(data),
            next: Some(true),
            watch: None,
            mark: None,
            hand_watch: None,
            turns: None,
            label: None,
        })
        .apply)(ctx);
        // R862: so its guess is judged against this secret.
        if let Some(link) = &args.link {
            let mut memory = IndexMap::new();
            memory.insert(SECRET_KEY.to_string(), Value::String(id.clone()));
            (add_to_hand(AddToHandArgs {
                def_id: Some(link.def_id.clone()),
                instance: None,
                player: Some(link.player.unwrap_or(PlayerSpec::Enemy)),
                radiant: None,
                cost_override: link.cost_override,
                embiggen_cost_override: None,
                no_embiggen_premium: None,
                cost_mod: None,
                temporary: None,
                temporary_count: None,
                chinese: None,
                stats_override: None,
                armor_override: None,
                tuning: None,
                lucky: None,
                copy_of: None,
                exact: None,
                memory: Some(memory),
                fixed_x: None,
                stamped: None,
                copied_stamp: None,
                stamp_random: None,
                at: None,
            })
            .apply)(ctx);
        }
    })
}

/// R862, R864: judge `guess` (no secret: no event, no penalty). Revealed once, `predicted` public; a win
/// removes secret and reward.
pub fn guess_secret(args: GuessSecretArgs) -> Effect {
    Effect::new("guessSecret", move |ctx| {
        let controller = ctx.controller;
        let Some(record) = secret_of(ctx.state, &args.secret_id) else {
            return;
        };
        let (owner, choice) = (record.owner, record.choice);
        let Some(choice) = choice else {
            return;
        };
        let outcome = judge(args.guess, choice);
        let hidden = record.revealed != Some(true);
        if hidden {
            ctx.events.push(GameEvent::SecretRevealed {
                player: owner,
                secret_id: args.secret_id.clone(),
                choice,
            });
        }
        ctx.events.push(GameEvent::Predicted {
            player: controller,
            secret_id: args.secret_id.clone(),
            guess: args.guess,
            outcome,
        });
        let Some(secrets) = ctx.state.secrets.as_mut() else {
            return;
        };
        if outcome == PredictOutcome::Won {
            secrets.retain(|secret| secret.id != args.secret_id);
            if secrets.is_empty() {
                ctx.state.secrets = None;
            }
            // R864: every delayed entry keyed to the secret goes with it.
            let secret_id = json!(args.secret_id);
            ctx.state
                .delayed
                .retain(|entry| entry.resume.data.get(SECRET_KEY) != Some(&secret_id));
        } else if let Some(secret) = secrets.iter_mut().find(|secret| secret.id == args.secret_id) {
            secret.revealed = Some(true);
        }
    })
}

/// R861: revealing it first unless a judged guess did.
pub fn resolve_secret(args: ResolveSecretArgs) -> Effect {
    Effect::new("resolveSecret", move |ctx| {
        let Some(record) = secret_of(ctx.state, &args.secret_id) else {
            return;
        };
        let (owner, choice, hidden) = (record.owner, record.choice, record.revealed != Some(true));
        if hidden && let Some(choice) = choice {
            ctx.events.push(GameEvent::SecretRevealed {
                player: owner,
                secret_id: args.secret_id.clone(),
                choice,
            });
        }
        if let Some(secrets) = ctx.state.secrets.as_mut() {
            secrets.retain(|secret| secret.id != args.secret_id);
            if secrets.is_empty() {
                ctx.state.secrets = None;
            }
        }
    })
}
