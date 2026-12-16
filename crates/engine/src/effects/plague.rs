//! Plague Counters as verbs (§6.3; docs/classic-sets.md B5 E19; R471), the counter itself `crate::plague`'s.
//!
//! PROMPTS (SURFACE §6.6; R113, R122, R689): `place_plague_tokens` opens one `target` prompt,
//! `answer_placement` places and drains. The check waits for the whole effect (R59): #42's shrunk unit dies
//! after the last placement. An unasked placement (R452; a Mayor, R1200) draws from the prompt's options
//! (R450; R4353002), Mayor Lucky rerolling (R1201), seen by I22 (#4540).

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::catalog::def_of;
use crate::effects::targets::{BoardScope, TargetSpec, cards_in_scope_aimed, instance_of};
use crate::plague::{place_plague_on, reachable_permanents_on_field, remove_plague};
use crate::prelude::json_as;
use crate::prompts::{AnswerInput, OpenPromptArgs, open_prompt, resume_at, resume_of, take_answer};
use crate::random_cast::{cast_mode_for_prompt, is_enemy_pick, prefer_enemies};
use crate::script::{Effect, EngineSink};
use crate::state::{CardInstance, EngineError, GameState, PromptOption, Resume, find_instance};
use crate::wire::{PlayerId, PromptKind, Selection, ZoneName};
use crate::work::{begin_work_cascade, drain_work};
use crate::zones::is_buried;

/// `{ of: "self" }`, from JSON so this file names no `TargetSpec` variant.
fn self_spec() -> TargetSpec {
    json_as(json!({ "of": "self" }))
}

/// A permanent on the field, not dormant (R13).
fn on_field(state: &GameState, card: Option<&CardInstance>) -> bool {
    match card {
        Some(card) => card.zone.z() == ZoneName::Field && !is_buried(state, card),
        None => false,
    }
}

/// `placePlague`'s arguments: the target defaults to the running card.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlacePlagueArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    pub amount: i32,
}

/// Classic #39, #59, Classic+ #3, #87: `amount` on `target`, times its multiplier (R471); none off the field.
pub fn place_plague(args: PlacePlagueArgs) -> Effect {
    Effect::new("placePlague", move |ctx| {
        let spec = args.target.clone().unwrap_or_else(self_spec);
        let card = instance_of(ctx, &spec);
        if !on_field(ctx.state, card.as_ref()) {
            return;
        }
        if let Some(card) = card {
            place_plague_on(ctx, &card, args.amount);
        }
    })
}

/// `placePlagueEach`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlacePlagueEachArgs {
    pub scope: BoardScope,
    pub amount: i32,
}

/// One placement on each card of a scope, in R68's order (Classic #63: face-down backrow cards too).
pub fn place_plague_each(args: PlacePlagueEachArgs) -> Effect {
    Effect::new("placePlagueEach", move |ctx| {
        // MD-B1, R940: harmful, passing an immune card in a tribal scope.
        let cards: Vec<CardInstance> = cards_in_scope_aimed(ctx, &args.scope, crate::wire::TargetAim::Harm)
            .into_iter()
            .collect();
        for card in &cards {
            place_plague_on(ctx, card, args.amount);
        }
    })
}

/// `placePlagueRandom`'s arguments: the scope defaults to every unit on both sides.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlacePlagueRandomArgs {
    pub count: i32,
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<BoardScope>,
}

/// `count` distinct random cards (Classic #42), all if fewer (R60), in R68's order; empty, no draw (R129).
pub fn place_plague_random(args: PlacePlagueRandomArgs) -> Effect {
    Effect::new("placePlagueRandom", move |ctx| {
        let scope: BoardScope = match &args.scope {
            Some(scope) => scope.clone(),
            None => json_as(json!({ "side": "any", "rows": ["units"] })),
        };
        // MD-B1, R940: a harmful walk.
        let pool: Vec<CardInstance> = cards_in_scope_aimed(ctx, &scope, crate::wire::TargetAim::Harm)
            .into_iter()
            .collect();
        let count = args.count;
        if pool.is_empty() || count <= 0 {
            return;
        }
        let picked: IndexSet<String> = ctx
            .sink
            .rng
            .shuffle(&pool)
            .into_iter()
            .take(count as usize)
            .map(|card| card.id)
            .collect();
        for card in &pool {
            if picked.contains(&card.id) {
                place_plague_on(ctx, card, args.amount);
            }
        }
    })
}

/// `consumePlague`'s arguments: the target defaults to the running card, the amount to 1.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ConsumePlagueArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<i32>,
}

/// Up to `amount` off `target` (Classic #78), floored at 0.
pub fn consume_plague(args: ConsumePlagueArgs) -> Effect {
    Effect::new("consumePlague", move |ctx| {
        let spec = args.target.clone().unwrap_or_else(self_spec);
        let Some(card) = instance_of(ctx, &spec) else {
            return;
        };
        remove_plague(ctx, &card, args.amount.unwrap_or(1));
    })
}

// N placements, each a prompt (R471, R113, R122)

/// The placement prompt's hook, answered by `answer_placement` (R122).
pub const PLAGUE_PLACEMENT_HOOK: &str = "plague:placement";

/// Each placement's tokens and how many land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlacementData {
    amount: i32,
    count: i32,
}

/// A JSON number as an integer.
fn number_of(value: Option<&Value>) -> Option<i32> {
    let value = value?;
    if let Some(n) = value.as_i64() {
        return Some(n as i32);
    }
    value.as_f64().map(|n| n as i32)
}

fn placement_data(data: &IndexMap<String, Value>) -> Option<PlacementData> {
    let amount = number_of(data.get("amount"))?;
    let count = number_of(data.get("count"))?;
    Some(PlacementData { amount, count })
}

/// An option's label; `view_for` hides an unreadable card (R177).
fn label_of(state: &GameState, card: &CardInstance) -> String {
    def_of(Some(state), &card.def_id).name.clone()
}

/// R3554003: whether the placement's source (the resume's card) reaches `card` across the slash.
fn source_reaches(state: &GameState, resume: &Resume, card: &CardInstance) -> bool {
    let source = resume
        .instance_id
        .as_deref()
        .and_then(|id| find_instance(state, id));
    crate::geometry::reaches(state, source, card)
}

/// Open the placement prompt over reachable permanents (R68's order; not Dormant, R4322000, nor for a Spell
/// Immune to Spells, R4453000, nor across the slash, R3554003), narrowed by the targeting point (R450,
/// R4353002); false when none: fizzle, no draw (R129).
fn ask_placement(sink: &mut EngineSink<'_>, player: PlayerId, resume: Resume, from_spell: bool) -> bool {
    let cards: Vec<CardInstance> = reachable_permanents_on_field(sink.state, player)
        .into_iter()
        .filter(|card| !(from_spell && crate::restrictions::immune_to_spells(sink.state, card)))
        .filter(|card| source_reaches(sink.state, &resume, card))
        .cloned()
        .collect();
    if cards.is_empty() {
        return false;
    }
    let data = placement_data(&resume.data);
    let tokens = data.map_or(1, |data| data.amount);
    let count = data.map_or(1, |data| data.count).max(1);
    let total = tokens * count;
    let options: Vec<PromptOption> = cards
        .iter()
        .map(|card| PromptOption {
            key: format!("instance:{}", card.id),
            label: label_of(sink.state, card),
            selection: Selection::Instance {
                instance_id: card.id.clone(),
            },
            cost: None,
            radiant: None,
        })
        .collect();
    let prompt = if total == 1 {
        "Place a Plague Counter on a permanent".to_string()
    } else {
        format!("Place {total} Plague Counters on a permanent")
    };
    let args = OpenPromptArgs {
        player,
        kind: PromptKind::Target,
        aim: None,
        prompt,
        options,
        min: None,
        max: None,
        budget: None,
        owner: None,
        resume,
    };
    // B5 E12, R452: a random cast asks nobody: all on one random permanent (R60); `open_prompt` would ask.
    let mode = cast_mode_for_prompt(sink.state, player, args.resume.instance_id.as_deref());
    // R1200: a Mayor draws it at random too.
    let random = mode.is_some_and(|mode| mode.random) || crate::random_targets::targets_random(sink.state);
    if random {
        // R450, R452, R4353002: drawn from the prompt's options, never an Evasive card for a Spell.
        let legal: IndexSet<String> = crate::targeting_point::targetable_options(sink.state, &args)
            .into_iter()
            .filter_map(|option| match option.selection {
                Selection::Instance { instance_id } => Some(instance_id),
                _ => None,
            })
            .collect();
        let now: Vec<CardInstance> = cards
            .into_iter()
            .filter(|card| legal.contains(&card.id))
            .collect();
        let pool: Vec<CardInstance> = if mode.is_some_and(|mode| mode.friends_only) {
            // R1850004: a friends-only cast places on its own side.
            crate::random_cast::friends_only(sink.state, player, &now, |card: &CardInstance| {
                Selection::Instance {
                    instance_id: card.id.clone(),
                }
            })
        } else if mode.is_some_and(|mode| mode.target_enemies) {
            prefer_enemies(
                sink.state,
                player,
                &now,
                |card: &CardInstance| Selection::Instance {
                    instance_id: card.id.clone(),
                },
                1,
            )
        } else {
            now
        };
        if pool.is_empty() {
            return false;
        }
        // R1201: a Mayor Lucky rerolls, keeping it only on the enemy side (R656). Luck 0 is the one `rng.int`
        // always drawn: no-Lucky games replay byte for byte.
        let luck = crate::random_targets::mayor_luck(sink.state, player);
        let state: &GameState = sink.state;
        let enemy = |at: i32| -> bool {
            usize::try_from(at)
                .ok()
                .and_then(|at| pool.get(at))
                .is_some_and(|card| {
                    is_enemy_pick(
                        state,
                        player,
                        &Selection::Instance {
                            instance_id: card.id.clone(),
                        },
                    )
                })
        };
        let at = sink.rng.lucky(
            luck,
            |rng| rng.int(pool.len() as i32),
            |first, second| {
                if enemy(second) && !enemy(first) {
                    second
                } else {
                    first
                }
            },
        );
        let Some(card) = usize::try_from(at).ok().and_then(|at| pool.get(at)).cloned() else {
            return false;
        };
        // I22 (#4540): the fuzz monitor checks this draw (`testkit::seams`).
        #[cfg(feature = "testkit")]
        {
            let by = if crate::random_targets::targets_random(sink.state) {
                crate::testkit::seams::TargetDrawBy::Mayor
            } else {
                crate::testkit::seams::TargetDrawBy::RandomCast
            };
            let source = args
                .resume
                .instance_id
                .as_deref()
                .and_then(|id| find_instance(sink.state, id));
            let picks = [Selection::Instance {
                instance_id: card.id.clone(),
            }];
            crate::testkit::seams::record_target_draw(sink.state, source, player, by, &picks);
        }
        for _ in 0..count {
            place_plague_on(sink, &card, tokens);
        }
        return false;
    }
    let asked = open_prompt(sink, args);
    asked.is_some()
}

/// `placePlagueTokens`'s arguments: `amount` (each placement's tokens) defaults to 1.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlacePlagueTokensArgs {
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<i32>,
}

/// B5 E19, R689 (Classic #61, #70, #76, #90 reward D): `count` placements on one permanent, either side,
/// picked in one prompt; the other player sees only that (§10.6, R81).
pub fn place_plague_tokens(args: PlacePlagueTokensArgs) -> Effect {
    Effect::new("placePlagueTokens", move |ctx| {
        let count = args.count;
        if count <= 0 {
            return;
        }
        let def_id = ctx
            .self_
            .as_ref()
            .map(|me| me.def_id.clone())
            .or_else(|| ctx.def_id.clone())
            .unwrap_or_default();
        let mut request = json!({
            "defId": def_id,
            "hook": PLAGUE_PLACEMENT_HOOK,
            "step": "place",
            "radiant": ctx.radiant,
            "data": { "amount": args.amount.unwrap_or(1).max(1), "count": count },
        });
        if let Some(me) = &ctx.self_ {
            request["instanceId"] = json!(me.id);
        }
        let resume: Resume = resume_at(json_as(request));
        let controller = ctx.controller;
        let from_spell = crate::restrictions::effect_is_from_spell(ctx);
        ask_placement(ctx, controller, resume, from_spell);
    })
}

/// R122, R689: the answer, via `prompts::take_answer` (R450), placing nothing on a pick across the slash
/// (R3554003); then the interrupted work resumes (R113).
pub fn answer_placement(sink: &mut EngineSink<'_>, answer: &AnswerInput) -> Result<(), EngineError> {
    let Some(pending) = sink.state.pending.clone() else {
        return Err(EngineError::new("no prompt is open"));
    };
    let resume = resume_of(&pending.resume);
    let Some(data) = placement_data(&resume.data) else {
        return Err(EngineError::new("that prompt carries no placement"));
    };
    // R450, R689: one target, so the targeting point applies (#4815).
    let picked = take_answer(sink, &pending, answer)?.into_iter().next();
    begin_work_cascade(sink);
    let card = match &picked {
        Some(Selection::Instance { instance_id }) => find_instance(sink.state, instance_id).cloned(),
        _ => None,
    };
    if let Some(card) = card.filter(|card| source_reaches(sink.state, &resume, card)) {
        let times = data.count.max(1);
        for _ in 0..times {
            place_plague_on(sink, &card, data.amount);
        }
    }

    drain_work(sink);
    Ok(())
}
