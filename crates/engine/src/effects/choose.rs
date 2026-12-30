//! Prompting effects: Choose one, a target, a card in hand, Discover (SPEC §6.3, §10.6), each resuming at a
//! named step.

use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::targets::{PlayerSpec, player_of};
use crate::catalog::{
    CatalogQueryArgs, DrawTally, def_of, excluding_def_id, query_whole, shuffle_preferring,
};
use crate::config::{DISCOVER_OPTIONS, PERCENT};
use crate::faces::card_type_of;
use crate::mana::effective_cost;
use crate::prompts::{
    ANSWER_KEY, ANSWER_STOP_KEY, OpenPromptArgs, answer_key_of, cell_option_label, hero_option_label,
    open_prompt, resume_self,
};
use crate::resources::roll_resource_unique;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState, PromptOption, Resume};
use crate::wire::{
    CardType, CostRange, FilterOf, FilterSide, OneOrMany, PLAYER_IDS, PlayerId, PromptKind, Row, Selection,
    Tag, ZoneRef, opponent_of,
};
use crate::zones::{BOTH_ROWS, active_units_of, card_at, is_unit_token, row_size, slots_of};

pub(crate) type StepData = Option<IndexMap<String, Value>>;

/// `OpenPromptArgs`, optional fields absent.
fn ask(
    player: PlayerId,
    kind: PromptKind,
    prompt: String,
    options: Vec<PromptOption>,
    resume: Resume,
) -> OpenPromptArgs {
    OpenPromptArgs {
        player,
        kind,
        aim: None,
        prompt,
        options,
        min: None,
        max: None,
        budget: None,
        owner: None,
        resume,
    }
}

/// A slice's kept length; a negative end counts back.
fn slice_end(len: usize, end: i32) -> usize {
    if end < 0 {
        len.saturating_sub(end.unsigned_abs() as usize)
    } else {
        (end as usize).min(len)
    }
}

/// Which cards a `target` prompt may offer.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TargetScope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<FilterSide>,
    /// Any of unit, hero, backrow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Vec<FilterOf>>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<OneOrMany<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_self: Option<bool>,
}

fn sides_of(ctx: &EffectContext<'_>, side: Option<FilterSide>) -> Vec<PlayerId> {
    match side {
        Some(FilterSide::Ally) => vec![ctx.controller],
        Some(FilterSide::Enemy) => vec![opponent_of(ctx.controller)],
        _ => PLAYER_IDS.to_vec(),
    }
}

/// Every card and hero a scope allows: active side first, lane order; a card across the slash from `self_`
/// never (R3554003).
pub fn targets_in_scope(ctx: &EffectContext<'_>, scope: Option<&TargetScope>) -> Vec<Selection> {
    let none = TargetScope::default();
    let scope = scope.unwrap_or(&none);
    let kinds: Vec<FilterOf> = scope.of.clone().unwrap_or_else(|| vec![FilterOf::Unit]);
    let self_id: Option<&str> = ctx.self_.as_ref().map(|card| card.id.as_str());
    let excludes_self = scope.exclude_self == Some(true);
    let far = |card: &CardInstance| !crate::geometry::reaches(ctx.state, ctx.self_.as_ref(), card);
    let mut out: Vec<Selection> = Vec::new();

    for player in sides_of(ctx, scope.side) {
        if kinds.contains(&FilterOf::Unit) {
            for unit in active_units_of(ctx.state, player) {
                if (excludes_self && Some(unit.id.as_str()) == self_id) || far(unit) {
                    continue;
                }
                out.push(Selection::Instance {
                    instance_id: unit.id.clone(),
                });
            }
        }
        if kinds.contains(&FilterOf::Backrow) {
            for slot in slots_of(player, Row::Backrow) {
                let Some(card) = card_at(ctx.state, slot) else {
                    continue;
                };
                if (excludes_self && Some(card.id.as_str()) == self_id) || far(card) {
                    continue;
                }
                // R1081000 (§6.1 Animated): a backrow Unit counts.
                if crate::zones::is_standing_unit(ctx.state, card) {
                    continue;
                }
                out.push(Selection::Instance {
                    instance_id: card.id.clone(),
                });
            }
            // R4665000: a card on a unit zone is a backrow card, no Unit.
            for slot in slots_of(player, Row::Units) {
                let Some(card) = card_at(ctx.state, slot) else {
                    continue;
                };
                if !crate::zones::lies_on_unit_zone(ctx.state, card)
                    || (excludes_self && Some(card.id.as_str()) == self_id)
                    || far(card)
                {
                    continue;
                }
                out.push(Selection::Instance {
                    instance_id: card.id.clone(),
                });
            }
        }
        if kinds.contains(&FilterOf::Hero) {
            out.push(Selection::Hero { player });
        }
    }

    out
}

/// §10.6: prompt `mode` picks (`ctx.targets`), then play-time modes (R81, `ctx.modes`); a resume step may
/// come by either.
pub fn chosen_options(ctx: &EffectContext<'_>) -> Vec<String> {
    let mut picked: Vec<String> = ctx
        .targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Mode { option } => Some(option.clone()),
            _ => None,
        })
        .collect();
    picked.extend(ctx.modes.iter().cloned());
    picked
}

fn label(ctx: &EffectContext<'_>, selection: &Selection) -> String {
    match selection {
        Selection::Hero { player } => hero_option_label(*player, ctx.controller),
        Selection::Instance { instance_id } => match find_on_board(ctx, instance_id) {
            None => instance_id.clone(),
            Some(card) => def_of(Some(&*ctx.state), &card.def_id).name.clone(),
        },
        Selection::Mode { option } => option.clone(),
        Selection::Craft { recipe } => recipe.name(),
        _ => "nothing".to_string(),
    }
}

fn find_on_board<'c>(ctx: &'c EffectContext<'_>, instance_id: &str) -> Option<&'c CardInstance> {
    let state: &'c GameState = &*ctx.state;
    for player in PLAYER_IDS {
        let side = &state.players[player];
        let found = side
            .hand
            .iter()
            .chain(side.graveyard.iter())
            .chain(side.units.iter().flatten().flatten())
            .chain(side.backrow.iter().flatten())
            // R446: a carried Unit stands in the backrow row.
            .chain(side.carried.iter().flatten().flatten())
            .find(|card| card.id == instance_id);
        if found.is_some() {
            return found;
        }
    }
    None
}

/// `choose_mode`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseModeArgs {
    pub options: Vec<String>,
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
    /// B5 E18: who answers; default the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerSpec>,
    /// B5 E18: option captions; absent, the option itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<IndexMap<String, String>>,
}

/// §6.3 Choose one, resuming at `step`. B5 E18: `by` may hand it to the other player; the step runs as this
/// card's controller (`prompts::PROMPT_OWNER_KEY`).
pub fn choose_mode(args: ChooseModeArgs) -> Effect {
    Effect::new("chooseMode", move |ctx| {
        let player = player_of(ctx, args.by.unwrap_or(PlayerSpec::SelfSide));
        let owner = ctx.controller;
        let options: Vec<PromptOption> = args
            .options
            .iter()
            .map(|option| {
                let caption = args
                    .labels
                    .as_ref()
                    .and_then(|labels| labels.get(option))
                    .map(String::as_str)
                    .unwrap_or(option);
                mode_option(option, caption)
            })
            .collect();
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        let mut asked = ask(
            player,
            PromptKind::Mode,
            args.prompt.clone().unwrap_or_else(|| "Choose one".to_string()),
            options,
            resume,
        );
        asked.owner = Some(owner);
        open_prompt(ctx, asked);
    })
}

/// One fixed option; its string is the answer.
fn mode_option(option: &str, label: &str) -> PromptOption {
    PromptOption {
        key: format!("mode:{option}"),
        label: label.to_string(),
        selection: Selection::Mode {
            option: option.to_string(),
        },
        cost: None,
        radiant: None,
    }
}

/// `choose_target`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseTargetArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<TargetScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// A target prompt (§10.6); none legal fizzles it, the card still resolving.
pub fn choose_target(args: ChooseTargetArgs) -> Effect {
    Effect::new("chooseTarget", move |ctx| {
        let selections = targets_in_scope(ctx, args.scope.as_ref());
        if selections.is_empty() {
            return;
        }
        let reader: &EffectContext<'_> = &*ctx;
        let options: Vec<PromptOption> = selections
            .into_iter()
            .map(|selection| PromptOption {
                key: crate::prompts::option_key(&selection),
                label: label(reader, &selection),
                selection,
                cost: None,
                radiant: None,
            })
            .collect();
        let player = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        open_prompt(
            ctx,
            ask(
                player,
                PromptKind::Target,
                args.prompt
                    .clone()
                    .unwrap_or_else(|| "Choose a target".to_string()),
                options,
                resume,
            ),
        );
    })
}

/// `choose_from_hand`'s `where_`.
pub type HandFilter = Arc<dyn Fn(&EffectContext<'_>, &CardInstance) -> bool + Send + Sync>;

/// `choose_from_hand`'s arguments; serde skips the callback `where_`.
#[derive(Serialize, Deserialize, Clone, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseFromHandArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
    /// Whose hand; default the controller's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<PlayerSpec>,
    /// Who picks; default the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerSpec>,
    /// R23: only what this admits is offered (C+ #31: no Immutable card).
    #[serde(skip)]
    pub where_: Option<HandFilter>,
}

impl std::fmt::Debug for ChooseFromHandArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChooseFromHandArgs")
            .field("step", &self.step)
            .field("count", &self.count)
            .field("min", &self.min)
            .field("max", &self.max)
            .field("prompt", &self.prompt)
            .field("data", &self.data)
            .field("of", &self.of)
            .field("by", &self.by)
            .field("where", &self.where_.is_some())
            .finish()
    }
}

/// A hand pick (B5 E16, E17, E18) resumed as this card's controller, seen by the chooser alone (§10.8, R81).
pub fn choose_from_hand(args: ChooseFromHandArgs) -> Effect {
    Effect::new("chooseFromHand", move |ctx| {
        let whose = player_of(ctx, args.of.unwrap_or(PlayerSpec::SelfSide));
        let reader: &EffectContext<'_> = &*ctx;
        let hand: Vec<CardInstance> = reader.state.players[whose]
            .hand
            .iter()
            .filter(|card| args.where_.as_ref().is_none_or(|admits| admits(reader, card)))
            .cloned()
            .collect();
        if hand.is_empty() {
            return;
        }
        let len = hand.len() as i32;
        let count = args.count.unwrap_or(1).min(len);
        let options: Vec<PromptOption> = hand
            .iter()
            .map(|card| PromptOption {
                key: format!("instance:{}", card.id),
                label: def_of(Some(&*reader.state), &card.def_id).name.clone(),
                selection: Selection::Instance {
                    instance_id: card.id.clone(),
                },
                cost: None,
                radiant: if card.radiant { Some(true) } else { None },
            })
            .collect();
        let player = player_of(ctx, args.by.unwrap_or(PlayerSpec::SelfSide));
        let owner = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        let mut asked = ask(
            player,
            PromptKind::Hand,
            args.prompt
                .clone()
                .unwrap_or_else(|| "Choose a card in your hand".to_string()),
            options,
            resume,
        );
        asked.owner = Some(owner);
        asked.min = Some(args.min.unwrap_or(count).min(len));
        asked.max = Some(args.max.unwrap_or(count).min(len));
        open_prompt(ctx, asked);
    })
}

// B5 E17, E18 prompt kinds (docs/classic-sets.md B5)

/// `choose_cost_in_hand`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseCostInHandArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// B5 E17: a `mode` prompt of a hand's costs, read now (R65) as `exile_matching` reads them, so the group
/// chosen is the group exiled.
pub fn choose_cost_in_hand(args: ChooseCostInHandArgs) -> Effect {
    Effect::new("chooseCostInHand", move |ctx| {
        let whose = player_of(ctx, args.of.unwrap_or(PlayerSpec::Enemy));
        let state: &GameState = &*ctx.state;
        let mut groups: IndexMap<i32, Vec<String>> = IndexMap::new();
        for card in &state.players[whose].hand {
            let cost = effective_cost(state, card, Default::default());
            groups
                .entry(cost)
                .or_default()
                .push(def_of(Some(state), &card.def_id).name.clone());
        }
        let mut costs: Vec<i32> = groups.keys().copied().collect();
        costs.sort();
        let options: Vec<PromptOption> = costs
            .iter()
            .map(|cost| {
                let names = groups.get(cost).map(|names| names.join(", ")).unwrap_or_default();
                mode_option(&cost.to_string(), &format!("({cost}) {names}"))
            })
            .collect();
        let player = player_of(ctx, args.by.unwrap_or(PlayerSpec::SelfSide));
        let owner = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        let mut asked = ask(
            player,
            PromptKind::Mode,
            args.prompt.clone().unwrap_or_else(|| "Choose a cost".to_string()),
            options,
            resume,
        );
        asked.owner = Some(owner);
        // R7599000: its groups name every card of that hand.
        if open_prompt(ctx, asked).is_some() {
            crate::revealed_hand::mark_hand_shown(ctx.state, whose);
        }
    })
}

/// `choose_number`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseNumberArgs {
    pub step: String,
    pub from: i32,
    pub to: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// B5 E18: a number from `from` to `to`, read by `chosen_number` (R81: or a `number` `ModeDecl` with the
/// play).
pub fn choose_number(args: ChooseNumberArgs) -> Effect {
    Effect::new("chooseNumber", move |ctx| {
        let low = args.from.min(args.to);
        let high = args.from.max(args.to);
        let options: Vec<PromptOption> = (low..=high)
            .map(|number| {
                let number = number.to_string();
                mode_option(&number, &number)
            })
            .collect();
        let player = player_of(ctx, args.by.unwrap_or(PlayerSpec::SelfSide));
        let owner = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        let mut asked = ask(
            player,
            PromptKind::Number,
            args.prompt
                .clone()
                .unwrap_or_else(|| "Choose a number".to_string()),
            options,
            resume,
        );
        asked.owner = Some(owner);
        open_prompt(ctx, asked);
    })
}

/// B5 E18: the first chosen option that, trimmed, parses as an integer.
pub fn chosen_number(ctx: &EffectContext<'_>) -> Option<i32> {
    for option in chosen_options(ctx) {
        let trimmed = option.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(value) = trimmed.parse::<f64>()
            && value.is_finite()
            && value.fract() == 0.0
        {
            return Some(value as i32);
        }
    }
    None
}

/// `choose_craft`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseCraftArgs {
    pub step: String,
    /// Unread for a potion mode, which fixes its own (R1182000, R1182001).
    #[serde(default)]
    pub cost: i32,
    /// Scratch Pad's canvas or a potion frame (R1182000 to R1182002); absent, #17's crafter, ~20% fewer
    /// points (R3043000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<crate::wire::CraftMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// ME-CRAFT (Meditative #17, R880): the block editor's prompt over seeded presets within budget, answered by
/// one `Selection::Craft` (R90; presets in `legal_actions`, R881, R79). Potion `mode`: R1182000, R1182001;
/// `scratch` (R1182002, R3043000) rolls on whole points, #17 on `TRUE_CRAFT_POINTS_PERCENT`. R1563007: all
/// but Scratch Pad's first prompt draw an offer.
pub fn choose_craft(args: ChooseCraftArgs) -> Effect {
    Effect::new("chooseCraft", move |ctx| {
        let cost = match args.mode.and_then(crate::wire::CraftMode::frame) {
            Some(frame) => crate::subsystems::craft::frame_cost(frame),
            None => args.cost.clamp(0, crate::subsystems::craft::most_cost()),
        };
        let offer = crate::subsystems::craft::roll_offer(&mut *ctx.sink.rng, args.mode, cost);
        let recipes =
            crate::subsystems::craft::presets_for(&mut *ctx.sink.rng, args.mode, cost, offer.as_ref());
        let radiant = args.radiant == Some(true);
        let options: Vec<PromptOption> = recipes
            .into_iter()
            .map(|recipe| PromptOption {
                key: crate::subsystems::craft::craft_id(&recipe),
                label: recipe.name(),
                selection: Selection::Craft { recipe },
                cost: None,
                radiant: radiant.then_some(true),
            })
            .collect();
        let player = ctx.controller;
        let owner = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        let mut asked = ask(
            player,
            PromptKind::Craft,
            args.prompt.clone().unwrap_or_else(|| "Craft a card".to_string()),
            options,
            resume,
        );
        asked.owner = Some(owner);
        asked.budget = Some(cost);
        // A random cast answers from the presets, opening no prompt.
        if open_prompt(ctx, asked).is_some()
            && let Some(pending) = ctx.sink.state.pending.as_mut()
        {
            pending.craft_mode = args.mode;
            pending.craft_offer = offer;
        }
    })
}

/// ME-CRAFT: an answered `craft` prompt's recipe.
pub fn chosen_recipe(ctx: &EffectContext<'_>) -> Option<crate::wire::CraftRecipe> {
    ctx.targets.iter().find_map(|selection| match selection {
        Selection::Craft { recipe } => Some(recipe.clone()),
        _ => None,
    })
}

/// R465: `answer` option ids, in shown order.
pub const ANSWER_OPTION_IDS: &[&str] = &["A", "B", "C", "D", "E", "F", "G", "H"];

/// `choose_answer`'s arguments; `correct` indexes `options`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseAnswerArgs {
    pub step: String,
    pub statement: String,
    pub options: Vec<String>,
    pub correct: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shuffle: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerSpec>,
    /// R1184000: right answers so far in a question sequence, shown with Stop offered last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streak: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// B5 E18, R465: a multiple-choice problem, shuffled under letters. The right letter rides the resume data
/// (`prompts::ANSWER_KEY`), unsent and redacted from the AI (R185). R1184000: `streak` adds Stop
/// (`prompts::ANSWER_STOP_KEY`).
pub fn choose_answer(args: ChooseAnswerArgs) -> Effect {
    Effect::new("chooseAnswer", move |ctx| {
        let given: Vec<(String, usize)> = args
            .options
            .iter()
            .take(ANSWER_OPTION_IDS.len())
            .enumerate()
            .map(|(index, text)| (text.clone(), index))
            .collect();
        if given.len() < 2 || args.correct >= given.len() {
            return;
        }
        let shown = if args.shuffle == Some(false) {
            given
        } else {
            ctx.rng.shuffle(&given)
        };
        let at = shown.iter().position(|(_, index)| *index == args.correct);
        let key = at
            .and_then(|at| ANSWER_OPTION_IDS.get(at))
            .copied()
            .unwrap_or("")
            .to_string();
        let mut options: Vec<PromptOption> = shown
            .iter()
            .enumerate()
            .map(|(index, (text, _))| {
                let id = ANSWER_OPTION_IDS
                    .get(index)
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| index.to_string());
                mode_option(&id, text)
            })
            .collect();
        if args.streak.is_some() {
            options.push(PromptOption {
                key: ANSWER_STOP_KEY.to_string(),
                label: "Stop".to_string(),
                selection: Selection::None,
                cost: None,
                radiant: None,
            });
        }
        let mut data = args.data.clone().unwrap_or_default();
        data.insert(ANSWER_KEY.to_string(), Value::String(key));
        let player = player_of(ctx, args.by.unwrap_or(PlayerSpec::SelfSide));
        let owner = ctx.controller;
        let resume = resume_self(ctx, &args.step, data);
        let mut asked = ask(
            player,
            PromptKind::Answer,
            args.statement.clone(),
            options,
            resume,
        );
        asked.owner = Some(owner);
        if open_prompt(ctx, asked).is_some()
            && let Some(streak) = args.streak
            && let Some(pending) = ctx.sink.state.pending.as_mut()
        {
            pending.streak = Some(streak.max(0));
        }
    })
}

/// R465: whether the `answer` prompt was answered right; false with no key, so the AI's redacted copy learns
/// nothing.
pub fn answered_correctly(ctx: &EffectContext<'_>) -> bool {
    let Some(key) = answer_key_of(&ctx.data) else {
        return false;
    };
    let picked = ctx
        .targets
        .iter()
        .find(|selection| matches!(selection, Selection::Mode { .. }));
    matches!(picked, Some(Selection::Mode { option }) if *option == key)
}

/// Sides relative to the card's controller.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum CellSide {
    Any,
    #[serde(rename = "self")]
    SelfSide,
    Enemy,
}

/// Which board cells a `cell` prompt offers (B5 E18).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CellScope {
    /// Default both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<CellSide>,
    /// Default both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Row>>,
    /// Lanes left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except_lanes: Option<Vec<i32>>,
}

/// `choose_cell`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseCellArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<CellScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// B5 E18: any board cell as a `zone` selection, rows from the chooser's hero outward; `done` adds a no-cell
/// pick.
pub fn choose_cell(args: ChooseCellArgs) -> Effect {
    Effect::new("chooseCell", move |ctx| {
        let chooser = player_of(ctx, args.by.unwrap_or(PlayerSpec::SelfSide));
        let scope = args.cells.clone().unwrap_or_default();
        let rows: Vec<Row> = scope.rows.clone().unwrap_or_else(|| BOTH_ROWS.to_vec());
        let except: IndexSet<i32> = scope
            .except_lanes
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut sides: Vec<(PlayerId, [Row; 2])> = Vec::new();
        if scope.side != Some(CellSide::Enemy) {
            // Not BOTH_ROWS: rows run from the chooser's hero outward, so their own side lists backrow first.
            sides.push((ctx.controller, [Row::Backrow, Row::Units]));
        }
        if scope.side != Some(CellSide::SelfSide) {
            sides.push((opponent_of(ctx.controller), BOTH_ROWS));
        }
        let mut options: Vec<PromptOption> = Vec::new();
        for (player, order) in sides {
            for row in order {
                if !rows.contains(&row) {
                    continue;
                }
                for lane in 1..=row_size(row) {
                    if except.contains(&lane) {
                        continue;
                    }
                    let selection = Selection::Zone { player, row, lane };
                    options.push(PromptOption {
                        key: crate::prompts::option_key(&selection),
                        label: cell_option_label(player, row, lane, chooser),
                        selection,
                        cost: None,
                        radiant: None,
                    });
                }
            }
        }
        if options.is_empty() {
            return;
        }
        if args.done == Some(true) {
            options.push(PromptOption {
                key: "none".to_string(),
                label: "Done".to_string(),
                selection: Selection::None,
                cost: None,
                radiant: None,
            });
        }
        let owner = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        let mut asked = ask(
            chooser,
            PromptKind::Cell,
            args.prompt.clone().unwrap_or_else(|| "Choose a cell".to_string()),
            options,
            resume,
        );
        asked.owner = Some(owner);
        open_prompt(ctx, asked);
    })
}

/// B5 E18: an answered `cell` prompt's cells, in offered order; empty for "done".
pub fn chosen_cells(ctx: &EffectContext<'_>) -> Vec<ZoneRef> {
    ctx.targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Zone { player, row, lane } => Some(ZoneRef {
                player: *player,
                row: *row,
                lane: *lane,
            }),
            _ => None,
        })
        .collect()
}

/// One `choose_reward` option: the id answered, and its caption.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RewardOption {
    pub id: String,
    pub label: String,
}

/// `choose_reward`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChooseRewardArgs {
    pub step: String,
    pub rewards: Vec<RewardOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// B5 E18: a completed quest's reward, read with `chosen_options`, asked of the controller on any turn (R79).
pub fn choose_reward(args: ChooseRewardArgs) -> Effect {
    Effect::new("chooseReward", move |ctx| {
        let options: Vec<PromptOption> = args
            .rewards
            .iter()
            .map(|reward| mode_option(&reward.id, &reward.label))
            .collect();
        let player = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        open_prompt(
            ctx,
            ask(
                player,
                PromptKind::Reward,
                args.prompt
                    .clone()
                    .unwrap_or_else(|| "Choose a reward".to_string()),
                options,
                resume,
            ),
        );
    })
}

/// `PileSpec.zone`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum PileZone {
    Graveyard,
    Exile,
    Hand,
    Library,
    Field,
}

/// A pile a `pick` prompt draws from (B5 E18).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PileSpec {
    pub zone: PileZone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R4586005: a library's top N only, `library[0]` first; otherwise the whole pile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<i32>,
}

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// `c17` → 17, the creation order `state::new_instance` numbers from `nextId`.
fn creation_number(id: &str) -> f64 {
    match id.strip_prefix('c') {
        Some(digits) if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) => {
            digits.parse::<f64>().unwrap_or(MAX_SAFE_INTEGER)
        }
        _ => MAX_SAFE_INTEGER,
    }
}

/// A pile in `pick` order: a library by creation, hiding its order (§9.1), or its top N as they lie; the
/// field's unit tops, then backrow (R13: no dormant card).
fn pile_cards(state: &GameState, player: PlayerId, zone: PileZone, top: Option<i32>) -> Vec<&CardInstance> {
    let side = &state.players[player];
    if zone == PileZone::Library
        && let Some(n) = top
    {
        let n = n.max(0) as usize;
        return side.library.iter().take(n).collect();
    }
    let pile = match zone {
        PileZone::Field => {
            let mut out: Vec<&CardInstance> = active_units_of(state, player);
            for card in crate::zones::backrow_and_lying_of(state, player) {
                // R1081000: a standing Unit is among the units already.
                if !crate::zones::is_standing_unit(state, card) {
                    out.push(card);
                }
            }
            return out;
        }
        PileZone::Graveyard => &side.graveyard,
        PileZone::Exile => &side.exile,
        PileZone::Hand => &side.hand,
        PileZone::Library => &side.library,
    };
    let mut cards: Vec<&CardInstance> = pile.iter().collect();
    if zone == PileZone::Library {
        cards.sort_by(|a, b| creation_number(&a.id).total_cmp(&creation_number(&b.id)));
    }
    cards
}

/// Which cards of those piles a `pick` prompt offers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PickFilter {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<OneOrMany<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_range: Option<CostRange>,
}

fn pickable(state: &GameState, card: &CardInstance, filter: &PickFilter) -> bool {
    if let Some(types) = &filter.type_
        && !types.includes(&card_type_of(state, card))
    {
        return false;
    }
    if let Some(wanted) = &filter.tags {
        // MD-B15, R923: granted tags count.
        let tags = crate::query::tags_of(state, card);
        if !wanted.iter().all(|tag| tags.contains(tag)) {
            return false;
        }
    }
    let cost = effective_cost(state, card, Default::default());
    let range = filter.cost_range.unwrap_or_default();
    if let Some(min) = range.min
        && cost < min
    {
        return false;
    }
    if let Some(max) = range.max
        && cost > max
    {
        return false;
    }
    true
}

/// `choose_pick`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChoosePickArgs {
    pub step: String,
    pub from: Vec<PileSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<PickFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    pub max: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// B5 E18: a pick from piles, capped by `max` or total cost (`budget`, `prompts::why_answer_refused`), each
/// at its cost where it lies (R65). Only the chooser sees the options (R81, §10.8); an enemy face-down card
/// shows as its zone (R177).
pub fn choose_pick(args: ChoosePickArgs) -> Effect {
    Effect::new("choosePick", move |ctx| {
        let filter = args.filter.clone().unwrap_or_default();
        let except: IndexSet<String> = args
            .except
            .as_ref()
            .map(|list| list.iter().cloned().collect())
            .unwrap_or_default();
        let mut seen: IndexSet<String> = IndexSet::new();
        let mut options: Vec<PromptOption> = Vec::new();
        let reader: &EffectContext<'_> = &*ctx;
        let state: &GameState = &*reader.state;
        for pile in &args.from {
            let player = player_of(reader, pile.player.unwrap_or(PlayerSpec::SelfSide));
            for card in pile_cards(state, player, pile.zone, pile.top) {
                if seen.contains(&card.id) || except.contains(&card.id) || !pickable(state, card, &filter) {
                    continue;
                }
                seen.insert(card.id.clone());
                options.push(PromptOption {
                    key: format!("instance:{}", card.id),
                    label: def_of(Some(state), &card.def_id).name.clone(),
                    selection: Selection::Instance {
                        instance_id: card.id.clone(),
                    },
                    cost: Some(effective_cost(state, card, Default::default())),
                    radiant: if card.radiant { Some(true) } else { None },
                });
            }
        }
        if options.is_empty() {
            return;
        }
        let max = args.max.min(options.len() as i32).max(0);
        let min = args.min.unwrap_or(0).max(0).min(max);
        let player = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        let mut asked = ask(
            player,
            PromptKind::Pick,
            args.prompt.clone().unwrap_or_else(|| "Choose cards".to_string()),
            options,
            resume,
        );
        asked.min = Some(min);
        asked.max = Some(max);
        asked.budget = args.budget;
        open_prompt(ctx, asked);
    })
}

/// A Discover's options (R247): `card` (default) catalog ids (§10.8); `index` §5 indices, unique only within
/// the pool's set (`def_by_index`); `code` (R1183005) code blocks alone (`code_block_of`), keyed by place
/// with the cards in the resume data, so nothing names a card before the pick.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DiscoverOffer {
    Card,
    Index,
    Code,
}

/// R1183005: a code option's prefix, before its place (`code-0`).
pub const CODE_OPTION_PREFIX: &str = "code-";

/// R1183005: resume data key of the cards behind a code Discover's places.
pub const CODE_OFFERS_KEY: &str = "codeOffers";

/// R1183005: the catalog id behind a code Discover's pick, if it named an offered place.
pub fn discovered_code_card(ctx: &EffectContext<'_>) -> Option<String> {
    let picked = chosen_options(ctx).into_iter().next()?;
    let at: usize = picked.strip_prefix(CODE_OPTION_PREFIX)?.parse().ok()?;
    ctx.data
        .get(CODE_OFFERS_KEY)?
        .as_array()?
        .get(at)?
        .as_str()
        .map(str::to_string)
}

/// `discover_from_catalog`'s pool, built from the context.
pub type CatalogQueryFn = Arc<dyn Fn(&mut EffectContext<'_>) -> CatalogQueryArgs + Send + Sync>;

/// `discover_from_catalog`'s arguments; `query_fn`, a callback serde skips, wins over `query`.
#[derive(Serialize, Deserialize, Clone, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverFromCatalogArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    #[serde(skip)]
    pub query_fn: Option<CatalogQueryFn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
    /// R247: what an option is. Default `card`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<DiscoverOffer>,
    /// R5239005 (FvH #112): which pool cards are offered. Default `random`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<DiscoverOrder>,
    /// R10343018 (S #T contracts): cards likelier than the rest, over `order`. Absent, every card is as likely.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odds: Option<DiscoverOdds>,
    /// R5239008 (FvH #113): how many options are past versions, keyed by place (`OFFER_OPTION_PREFIX`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past_options: Option<i32>,
    /// R9722000: the pick is given Radiant, so each option that is a card shows its Radiant face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R10232004 (FvH #112): a Choose, not a Discover: the same cards as a `mode` prompt's options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choose: Option<bool>,
}

impl std::fmt::Debug for DiscoverFromCatalogArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscoverFromCatalogArgs")
            .field("step", &self.step)
            .field("query", &self.query)
            .field("query_fn", &self.query_fn.is_some())
            .field("count", &self.count)
            .field("prompt", &self.prompt)
            .field("data", &self.data)
            .field("offer", &self.offer)
            .field("order", &self.order)
            .field("odds", &self.odds)
            .field("past_options", &self.past_options)
            .field("radiant", &self.radiant)
            .field("choose", &self.choose)
            .finish()
    }
}

/// R10343018: a Discover whose cards are not all as likely.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverOdds {
    /// Groups of cards, each card as likely as `weight` others; one in two groups takes the greater.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weighted: Vec<WeightedCards>,
    /// Cards offered in one option at most, by a chance of their own and no other way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<DiscoverGuest>,
}

/// R10343018: `cards` of a Discover's pool, each `weight` times as likely as another.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WeightedCards {
    pub cards: CatalogQueryArgs,
    pub weight: i32,
}

/// R10343018: at `percent`, one option is one of `def_ids`, each as likely.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverGuest {
    pub def_ids: Vec<String>,
    pub percent: i32,
}

/// R5239005: `random` (default) draws uniformly; `dearest` by printed cost (`query_cost`, R65), a tie at the
/// cut drawn by the rng.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DiscoverOrder {
    #[default]
    Random,
    Dearest,
}

/// R5239008: a place-keyed option's prefix, before its place (`offer-0`).
pub const OFFER_OPTION_PREFIX: &str = "offer-";

/// R5239008: resume data key of the cards behind a place-keyed Discover's places.
pub const DISCOVER_OFFERS_KEY: &str = "discoverOffers";

/// R5239008: the catalog id (past included) behind a pick, via place, code (R1183005) or option; `None` for a
/// §5 number (R247).
pub fn discovered_card(ctx: &EffectContext<'_>) -> Option<String> {
    let picked = chosen_options(ctx).into_iter().next()?;
    if let Some(place) = picked.strip_prefix(OFFER_OPTION_PREFIX) {
        let at: usize = place.parse().ok()?;
        return ctx
            .data
            .get(DISCOVER_OFFERS_KEY)?
            .as_array()?
            .get(at)?
            .as_str()
            .map(str::to_string);
    }
    if picked.starts_with(CODE_OPTION_PREFIX) {
        return discovered_code_card(ctx);
    }
    crate::catalog::find_def(Some(&*ctx.state), &picked).map(|def| def.id.clone())
}

/// R5239008: `count` options, `past` of them past versions, drawn in `apply` and shuffled together; neither
/// pool holds the generating card (R387).
fn past_mixed_offer(
    ctx: &mut EffectContext<'_>,
    asked: &CatalogQueryArgs,
    generating: Option<&str>,
    count: usize,
    past: usize,
) -> Vec<&'static crate::wire::CardDef> {
    let past_query = CatalogQueryArgs {
        past: Some(crate::catalog::PastPool::Only),
        ..asked.clone()
    };
    let current_query = CatalogQueryArgs {
        past: None,
        ..asked.clone()
    };
    // R6369000: every set's, each shuffled with the format's fits first, so an offer tops up past them.
    let past_pool = query_whole(&excluding_def_id(Some(&*ctx.state), &past_query, generating));
    let current_pool = query_whole(&excluding_def_id(Some(&*ctx.state), &current_query, generating));
    let mut offer: Vec<&'static crate::wire::CardDef> = shuffle_preferring(ctx.rng, &past_pool, |_| {})
        .into_iter()
        .take(past.min(count))
        .collect();
    let rest = count.saturating_sub(offer.len());
    offer.extend(
        shuffle_preferring(ctx.rng, &current_pool, |_| {})
            .into_iter()
            .take(rest),
    );
    ctx.rng.shuffle(&offer)
}

/// R5239005: the pool shuffled, then for `dearest` stably sorted, so the shuffle breaks ties. R6369000: in a
/// format game, the format's fits first, each part shuffled and sorted on its own (`shuffle_preferring`).
fn in_offer_order(
    ctx: &mut EffectContext<'_>,
    pool: &[&'static crate::wire::CardDef],
    order: Option<DiscoverOrder>,
) -> Vec<&'static crate::wire::CardDef> {
    shuffle_preferring(ctx.rng, pool, |part| {
        if order == Some(DiscoverOrder::Dearest) {
            part.sort_by_key(|def| std::cmp::Reverse(crate::catalog::query_cost(def)));
        }
    })
}

/// R10343018: `count` of `pool` by `odds`: the guest's chance and pick, the rest one weighted draw each without
/// replacement (R6369000: the format's fits first), then shuffled so no place tells the guest.
fn by_odds(
    ctx: &mut EffectContext<'_>,
    pool: &[&'static crate::wire::CardDef],
    odds: &DiscoverOdds,
    count: usize,
) -> Vec<&'static crate::wire::CardDef> {
    let groups: Vec<(i32, Vec<&str>)> = odds
        .weighted
        .iter()
        .map(|group| {
            let cards = query_whole(&group.cards);
            (
                group.weight,
                cards.into_iter().map(|def| def.id.as_str()).collect(),
            )
        })
        .collect();
    let weight = |def: &crate::wire::CardDef| {
        let of = |(weight, ids): &(i32, Vec<&str>)| ids.contains(&def.id.as_str()).then_some(*weight);
        groups.iter().filter_map(of).max().unwrap_or(1).max(0)
    };
    let is_guest = |def: &&crate::wire::CardDef| {
        odds.guest
            .as_ref()
            .is_some_and(|guest| guest.def_ids.contains(&def.id))
    };
    let (guests, mut rest): (Vec<_>, Vec<_>) = pool.iter().copied().partition(is_guest);
    let mut offer: Vec<&'static crate::wire::CardDef> = Vec::new();
    if let Some(guest) = odds.guest.as_ref().filter(|_| !guests.is_empty())
        && ctx.rng.int(PERCENT) < guest.percent
    {
        offer.extend(ctx.rng.pick(&guests).copied());
    }
    while offer.len() < count {
        let preferred = crate::catalog::pool_format().is_some()
            && rest.iter().any(|def| crate::catalog::in_pool_format(def));
        let odds_of = |def: &crate::wire::CardDef| {
            if preferred && !crate::catalog::in_pool_format(def) {
                0
            } else {
                weight(def)
            }
        };
        let total: i32 = rest.iter().map(|def| odds_of(def)).sum();
        if total <= 0 {
            break;
        }
        let mut at = ctx.rng.int(total);
        let Some(place) = rest.iter().position(|def| {
            at -= odds_of(def);
            at < 0
        }) else {
            break;
        };
        offer.push(rest.remove(place));
    }
    ctx.rng.shuffle(&offer)
}

/// §6.3 Discover: 1 of 3 definitions (or numbers, R247) without replacement, never both of a Core-or-snapshot
/// pair (R2204001). `query_fn` is read at apply, a hook being rebuilt on every resume
/// (`prompts::run_resume`): a costly pool (§10.7) builds once.
pub fn discover_from_catalog(args: DiscoverFromCatalogArgs) -> Effect {
    Effect::new("discoverFromCatalog", move |ctx| {
        let asked: CatalogQueryArgs = match &args.query_fn {
            Some(of_context) => of_context(ctx),
            None => args.query.clone().unwrap_or_default(),
        };
        // §5.1: a random pool never offers the card that generated it.
        let generating = ctx
            .self_
            .as_ref()
            .map(|card| card.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        // R9722000: set or absent, never `Some(false)`.
        let radiant = args.radiant.filter(|radiant| *radiant);
        // R5239008: past versions make a place-keyed offer.
        if let Some(past) = args.past_options.filter(|past| *past > 0) {
            let count = args.count.unwrap_or(DISCOVER_OPTIONS).max(0) as usize;
            let offered = past_mixed_offer(ctx, &asked, generating.as_deref(), count, past as usize);
            if offered.is_empty() {
                return;
            }
            let mut data = args.data.clone().unwrap_or_default();
            data.insert(
                DISCOVER_OFFERS_KEY.to_string(),
                Value::Array(offered.iter().map(|def| Value::from(def.id.clone())).collect()),
            );
            let options: Vec<PromptOption> = offered
                .iter()
                .enumerate()
                .map(|(at, def)| {
                    let option = format!("{OFFER_OPTION_PREFIX}{at}");
                    PromptOption {
                        key: format!("mode:{option}"),
                        label: def.name.clone(),
                        selection: Selection::Mode { option },
                        cost: None,
                        // R9722000: every place alike, so the mark tells no past version apart.
                        radiant,
                    }
                })
                .collect();
            let player = ctx.controller;
            let resume = resume_self(ctx, &args.step, data);
            open_prompt(
                ctx,
                ask(
                    player,
                    PromptKind::Discover,
                    args.prompt
                        .clone()
                        .unwrap_or_else(|| "Discover a card".to_string()),
                    options,
                    resume,
                ),
            );
            return;
        }
        // R6369000: every set's; the offer takes the format's fits first (`in_offer_order`).
        let mut pool = query_whole(&excluding_def_id(
            Some(&*ctx.state),
            &asked,
            generating.as_deref(),
        ));
        let by_code = args.offer == Some(DiscoverOffer::Code);
        if by_code {
            pool.retain(|def| crate::catalog::code_block_of(&def.id).is_some());
        }
        if pool.is_empty() {
            return;
        }

        // R2204001, R2511001: skip a card whose pair key an earlier option holds, the shuffle unchanged so
        // replays of v0.5.5 to v0.5.7 hold (`pair_key`); the build pairs none.
        let mut shown_pairs: Vec<&'static str> = Vec::new();
        // R5239005: `dearest` reorders the same shuffle.
        let count = args.count.unwrap_or(DISCOVER_OPTIONS);
        let ordered = match &args.odds {
            Some(odds) => by_odds(ctx, &pool, odds, slice_end(pool.len(), count)),
            None => in_offer_order(ctx, &pool, args.order),
        };
        let shuffled: Vec<_> = ordered
            .into_iter()
            .filter(|def| {
                let key = crate::catalog::pair_key(def);
                let fresh = !shown_pairs.contains(&key);
                if fresh {
                    shown_pairs.push(key);
                }
                fresh
            })
            .collect();
        let end = slice_end(shuffled.len(), count);
        let by_index = args.offer == Some(DiscoverOffer::Index);
        let mut data = args.data.clone().unwrap_or_default();
        if by_code {
            let offered: Vec<Value> = shuffled[..end]
                .iter()
                .map(|def| Value::from(def.id.clone()))
                .collect();
            data.insert(CODE_OFFERS_KEY.to_string(), Value::Array(offered));
        }
        let options: Vec<PromptOption> = shuffled[..end]
            .iter()
            .enumerate()
            .map(|(at, def)| {
                // R1183005: the place, labeled with the code alone.
                if by_code {
                    let option = format!("{CODE_OPTION_PREFIX}{at}");
                    return PromptOption {
                        key: format!("mode:{option}"),
                        label: crate::catalog::code_block_of(&def.id)
                            .unwrap_or_default()
                            .to_string(),
                        selection: Selection::Mode { option },
                        cost: None,
                        radiant: None,
                    };
                }
                // R247: the number alone, naming no card.
                let option = if by_index {
                    def.index.clone()
                } else {
                    def.id.clone()
                };
                PromptOption {
                    key: format!("mode:{option}"),
                    label: if by_index {
                        def.index.clone()
                    } else {
                        def.name.clone()
                    },
                    selection: Selection::Mode { option },
                    cost: None,
                    // R9722000: a number names no card, so it has no face to show.
                    radiant: radiant.filter(|_| !by_index),
                }
            })
            .collect();
        let player = ctx.controller;
        let resume = resume_self(ctx, &args.step, data);
        let (kind, asks) = if args.choose == Some(true) {
            (PromptKind::Mode, "Choose a card")
        } else {
            (PromptKind::Discover, "Discover a card")
        };
        let prompt = args.prompt.clone().unwrap_or_else(|| asks.to_string());
        open_prompt(ctx, ask(player, kind, prompt, options, resume));
    })
}

/// `discover_resource`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverResourceArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
    /// R9722000: the pick is gained Radiant, so each option shows its Radiant face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R5681001: Discover `count` (`DISCOVER_OPTIONS`) different Resources, each rolled as R1840002's on the
/// offer's own tally (R3563000); the pick is `discovered_card`.
pub fn discover_resource(args: DiscoverResourceArgs) -> Effect {
    Effect::new("discoverResource", move |ctx| {
        let count = args.count.unwrap_or(DISCOVER_OPTIONS).max(0);
        let mut offer_tally = DrawTally::new();
        let mut offered: Vec<String> = Vec::new();
        for _ in 0..count {
            let rolled = roll_resource_unique(&*ctx.sink.state, ctx.sink.rng, None, &mut offer_tally);
            let Some(id) = rolled.filter(|id| !offered.contains(id)) else {
                break;
            };
            offered.push(id);
        }
        if offered.is_empty() {
            return;
        }
        let options: Vec<PromptOption> = offered
            .iter()
            .map(|id| {
                let name = crate::catalog::find_def(Some(&*ctx.state), id).map(|def| def.name.clone());
                PromptOption {
                    radiant: args.radiant.filter(|radiant| *radiant),
                    ..mode_option(id, name.as_deref().unwrap_or(id))
                }
            })
            .collect();
        let player = ctx.controller;
        let resume = resume_self(ctx, &args.step, args.data.clone().unwrap_or_default());
        open_prompt(
            ctx,
            ask(
                player,
                PromptKind::Discover,
                args.prompt
                    .clone()
                    .unwrap_or_else(|| "Discover a Resource".to_string()),
                options,
                resume,
            ),
        );
    })
}

/// R5239004: resume data key of a keyword Discover's offer, in order.
pub const DISCOVERED_KEYWORDS_KEY: &str = "discoveredKeywords";

/// R5239004: `discover_keyword`'s arguments; `pool` defaults to R21's combat keywords, `count` to
/// `DISCOVER_OPTIONS`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverKeywordArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<Vec<crate::wire::Keyword>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lacking_on: Option<super::targets::TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// R5239004 (FvH #111): Discover `count` distinct pool keywords the `lacking_on` card lacks now (§10.4), no
/// Taunt for an Indestructible one (R347), drawn in `apply` as a hook is rebuilt on resume
/// (`prompts::run_resume`). The offer rides the resume data; `discovered_keyword` reads the pick.
pub fn discover_keyword(args: DiscoverKeywordArgs) -> Effect {
    Effect::new("discoverKeyword", move |ctx| {
        let held: Vec<crate::wire::Keyword> = match &args.lacking_on {
            None => Vec::new(),
            Some(spec) => match super::targets::resolve_target(ctx, spec) {
                Some(crate::damage::DamageTarget::Unit { instance }) => {
                    let live = crate::state::find_instance(ctx.state, &instance.id)
                        .cloned()
                        .unwrap_or(instance);
                    crate::layers::unit_view(ctx.state, &live).keywords
                }
                _ => return,
            },
        };
        let indestructible = crate::wire::has_keyword(&held, crate::wire::KeywordKind::Indestructible);
        let pool = args.pool.clone();
        let pool = pool.unwrap_or_else(|| super::buff::random_pool_in(ctx.state));
        let pool = crate::skirmish::had_here(ctx.state, pool);
        let mut candidates: Vec<crate::wire::Keyword> = Vec::new();
        for keyword in pool {
            let kind = keyword.kind();
            if crate::wire::has_keyword(&held, kind)
                || (indestructible && kind == crate::wire::KeywordKind::Taunt)
                || candidates.iter().any(|offered| offered.kind() == kind)
            {
                continue;
            }
            candidates.push(keyword);
        }
        let count = args.count.unwrap_or(DISCOVER_OPTIONS).max(0) as usize;
        let offered: Vec<crate::wire::Keyword> =
            ctx.rng.shuffle(&candidates).into_iter().take(count).collect();
        if offered.is_empty() {
            return;
        }
        let mut data = args.data.clone().unwrap_or_default();
        data.insert(
            DISCOVERED_KEYWORDS_KEY.to_string(),
            serde_json::to_value(&offered).unwrap_or_default(),
        );
        let options: Vec<PromptOption> = offered
            .iter()
            .map(|keyword| mode_option(keyword.kind().as_str(), keyword.kind().as_str()))
            .collect();
        let player = ctx.controller;
        let resume = resume_self(ctx, &args.step, data);
        open_prompt(
            ctx,
            ask(
                player,
                PromptKind::Discover,
                "Discover a keyword".to_string(),
                options,
                resume,
            ),
        );
    })
}

/// R5239004: the offered keyword a keyword Discover's pick names, if any.
pub fn discovered_keyword(ctx: &EffectContext<'_>) -> Option<crate::wire::Keyword> {
    let picked = chosen_options(ctx).into_iter().next()?;
    let offered: Vec<crate::wire::Keyword> =
        serde_json::from_value(ctx.data.get(DISCOVERED_KEYWORDS_KEY)?.clone()).ok()?;
    offered
        .into_iter()
        .find(|keyword| keyword.kind().as_str() == picked)
}

/// Library cards `discover_from_library` may reveal (#51's filters); not `catalog::query`, which offers cards
/// the library lacks.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LibraryFilter {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<OneOrMany<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_range: Option<CostRange>,
}

/// #51: "Trap" asks for both trap types (`catalog::TRAP_TYPES`); "Field Trap" asks for those alone.
fn filter_types(filter: &LibraryFilter) -> Option<Vec<CardType>> {
    let asked: &[CardType] = match &filter.type_ {
        None => &[],
        Some(types) => types.as_slice(),
    };
    if asked.is_empty() {
        return None;
    }
    Some(
        asked
            .iter()
            .flat_map(|card_type| {
                if *card_type == CardType::Trap {
                    crate::catalog::TRAP_TYPES.to_vec()
                } else {
                    vec![*card_type]
                }
            })
            .collect(),
    )
}

/// R65: a library card costs its `effective_cost` (R24, R66): no X (0), no embiggen price, its `costMod` and
/// `costOverride` kept (R78, R766).
pub fn matches_library_filter(state: &GameState, card: &CardInstance, filter: &LibraryFilter) -> bool {
    // R218: a unit-token card leaves a library only drawn or played (R11).
    if is_unit_token(state, card) {
        return false;
    }
    if let Some(types) = filter_types(filter)
        && !types.contains(&card_type_of(state, card))
    {
        return false;
    }

    let cost = effective_cost(state, card, Default::default());
    let range = filter.cost_range.unwrap_or_default();
    if let Some(min) = range.min
        && cost < min
    {
        return false;
    }
    if let Some(max) = range.max
        && cost > max
    {
        return false;
    }
    true
}

/// Discover over instances, without replacement, for `ctx.controller` (R50, R60, §10.8).
fn offer_instances(
    ctx: &mut EffectContext<'_>,
    pool: &[CardInstance],
    count: Option<i32>,
    prompt: Option<&str>,
    default_prompt: &str,
    step: &str,
    data: StepData,
) {
    let shuffled = ctx.rng.shuffle(pool);
    let end = slice_end(shuffled.len(), count.unwrap_or(DISCOVER_OPTIONS));
    let options: Vec<PromptOption> = shuffled[..end]
        .iter()
        .map(|card| PromptOption {
            key: format!("instance:{}", card.id),
            label: def_of(Some(&*ctx.state), &card.def_id).name.clone(),
            selection: Selection::Instance {
                instance_id: card.id.clone(),
            },
            cost: None,
            radiant: None,
        })
        .collect();
    let chooser = ctx.controller;
    let resume = resume_self(ctx, step, data.unwrap_or_default());
    open_prompt(
        ctx,
        ask(
            chooser,
            PromptKind::Discover,
            prompt.unwrap_or(default_prompt).to_string(),
            options,
            resume,
        ),
    );
}

/// `discover_from_library`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverFromLibraryArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<LibraryFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// §6.3: "Reveal N matching cards, then choose one", Discover from the library (R60) whose real instances the
/// resume step moves. §10.8: offered to `ctx.controller` alone, from either library.
pub fn discover_from_library(args: DiscoverFromLibraryArgs) -> Effect {
    Effect::new("discoverFromLibrary", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let filter = args.filter.clone().unwrap_or_default();
        let state: &GameState = &*ctx.state;
        let pool: Vec<CardInstance> = state.players[player]
            .library
            .iter()
            .filter(|card| matches_library_filter(state, card, &filter))
            .cloned()
            .collect();
        if pool.is_empty() {
            return;
        }

        offer_instances(
            ctx,
            &pool,
            args.count,
            args.prompt.as_deref(),
            "Choose one of the revealed cards",
            &args.step,
            args.data.clone(),
        );
    })
}

/// `discover_from_graveyard`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverFromGraveyardArgs {
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// R50: from the actual graveyard, so spell tokens there count.
pub fn discover_from_graveyard(args: DiscoverFromGraveyardArgs) -> Effect {
    Effect::new("discoverFromGraveyard", move |ctx| {
        let controller = ctx.controller;
        let graveyard: Vec<CardInstance> = ctx.state.players[controller].graveyard.clone();
        if graveyard.is_empty() {
            return;
        }

        offer_instances(
            ctx,
            &graveyard,
            args.count,
            args.prompt.as_deref(),
            "Discover a card from your graveyard",
            &args.step,
            args.data.clone(),
        );
    })
}

/// R5865312 (VG #80.3 Mechanic Break mk1): Discover among the cards in both exiles (R50);
/// both empty: nothing (R129). The step reads the pick (`discovered_card`) and moves it.
pub fn discover_from_exiles(args: DiscoverFromGraveyardArgs) -> Effect {
    Effect::new("discoverFromExiles", move |ctx| {
        let controller = ctx.controller;
        let mut exiled: Vec<CardInstance> = ctx.state.players[controller].exile.clone();
        exiled.extend(
            ctx.state.players[crate::wire::opponent_of(controller)]
                .exile
                .clone(),
        );
        if exiled.is_empty() {
            return;
        }
        offer_instances(
            ctx,
            &exiled,
            args.count,
            args.prompt.as_deref(),
            "Discover a card from either exile",
            &args.step,
            args.data.clone(),
        );
    })
}
