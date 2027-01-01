//! The Glory rewards (§19.4), a cardless continuation (`GLORY_STEP` in `work::script_step_for`), so one that
//! asks parks the rest (R113).

use indexmap::IndexMap;
use serde_json::Value;

use crate::catalog::{CatalogQueryArgs, def_of, find_def, query_cost};
use crate::config::{
    DISCOVER_OPTIONS, JLARDS_GLORY_CHAOS_CASTS, JLARDS_GLORY_DISCOVER_COST, JLARDS_GLORY_PRIZES,
    JLARDS_GLORY_THRESHOLDS,
};
use crate::draw::add_to_hand;
use crate::effects::cast::{CastRandomArgs, cast_random};
use crate::effects::choose::chosen_options;
use crate::jlards::levels::draft_pool;
use crate::jlards::shop::made_card;
use crate::jlards::{rules_in, side_mut};
use crate::prompts::{OpenPromptArgs, ResumeOptions, open_prompt, resume_self, run_resume};
use crate::resolve::CastAfterward;
use crate::script::{Effect, EffectContext, EngineSink, Hook, hook};
use crate::slumber::is_slumbering;
use crate::state::{GameState, PromptOption, Resume, find_instance_mut};
use crate::subsystems::call_to_chaos::CHAOS_TAG;
use crate::wire::{PlayerId, PromptKind, Selection};

const GLORY_STEP: &str = "@glory";
const PAY_STEP: &str = "@glory:pay";
const TAKE_STEP: &str = "@glory:take";
/// The rewards due, as places in `JLARDS_GLORY_THRESHOLDS`.
const DUE_KEY: &str = "gloryDue";
const PLACE_KEY: &str = "gloryPlace";
const LAST_PLACE: i64 = JLARDS_GLORY_THRESHOLDS.len() as i64 - 1;
const CHAOS_OPTION: &str = "callsToChaos";

pub const GLORY_DISCOVER_PROMPT: &str = "Glory: Discover a card. It costs (0) this turn";
pub const GLORY_PRIZE_PROMPT: &str = "Glory: Choose a prize";
pub const GLORY_CHAOS_LABEL: &str = "5 Calls to Chaos";

pub(crate) fn pay_owed(sink: &mut EngineSink<'_>, player: PlayerId) {
    let Some(side) = side_mut(sink.state, player) else {
        return;
    };
    let due: Vec<Value> = (side.glory_paid..side.glory).map(Value::from).collect();
    if due.is_empty() {
        return;
    }
    side.glory_paid = side.glory;
    let resume = Resume {
        def_id: String::new(),
        hook: GLORY_STEP.to_string(),
        step: PAY_STEP.to_string(),
        radiant: false,
        instance_id: None,
        data: IndexMap::from([(DUE_KEY.to_string(), Value::Array(due))]),
    };
    run_resume(
        sink,
        &resume,
        ResumeOptions {
            controller: Some(player),
            ..ResumeOptions::default()
        },
    );
}

pub(crate) fn reward_step(step: &str) -> Option<Hook> {
    match step {
        PAY_STEP => Some(hook(|ctx| {
            let due = ctx.data.get(DUE_KEY).and_then(Value::as_array);
            due.into_iter()
                .flatten()
                .filter_map(Value::as_i64)
                .map(reward)
                .collect()
        })),
        TAKE_STEP => Some(hook(take)),
        _ => None,
    }
}

fn reward(place: i64) -> Effect {
    Effect::new("gloryReward", move |ctx| offer(ctx, place))
}

fn card_option(state: &GameState, def_id: &str, radiant: bool) -> PromptOption {
    PromptOption {
        key: format!("mode:{def_id}"),
        label: def_of(Some(state), def_id).name.clone(),
        selection: Selection::Mode {
            option: def_id.to_string(),
        },
        cost: None,
        radiant: radiant.then_some(true),
    }
}

fn offer(ctx: &mut EffectContext<'_>, place: i64) {
    let (kind, prompt, options) = match place {
        0 => (PromptKind::Discover, GLORY_DISCOVER_PROMPT, discover_options(ctx)),
        _ => (
            PromptKind::Mode,
            GLORY_PRIZE_PROMPT,
            prize_options(ctx.state, place == LAST_PLACE),
        ),
    };
    let data = IndexMap::from([(PLACE_KEY.to_string(), Value::from(place))]);
    let resume = resume_self(ctx, TAKE_STEP, data);
    let player = ctx.controller;
    open_prompt(
        ctx,
        OpenPromptArgs {
            player,
            kind,
            aim: None,
            prompt: prompt.to_string(),
            options,
            min: Some(1),
            max: Some(1),
            budget: None,
            owner: None,
            resume,
        },
    );
}

fn discover_options(ctx: &mut EffectContext<'_>) -> Vec<PromptOption> {
    let pool: Vec<&str> = draft_pool(rules_in(ctx.state).complexity)
        .into_iter()
        .filter(|id| {
            find_def(Some(&*ctx.state), id).is_some_and(|def| query_cost(def) == JLARDS_GLORY_DISCOVER_COST)
        })
        .collect();
    let shuffled = ctx.rng.shuffle(&pool);
    shuffled
        .into_iter()
        .take(DISCOVER_OPTIONS.max(0) as usize)
        .map(|id| card_option(ctx.state, id, false))
        .collect()
}

fn prize_options(state: &GameState, last: bool) -> Vec<PromptOption> {
    let rules = rules_in(state);
    let mut options: Vec<PromptOption> = JLARDS_GLORY_PRIZES
        .iter()
        .map(|id| card_option(state, id, last && rules.radiant))
        .collect();
    if last && rules.chaos {
        options.push(PromptOption {
            key: format!("mode:{CHAOS_OPTION}"),
            label: GLORY_CHAOS_LABEL.to_string(),
            selection: Selection::Mode {
                option: CHAOS_OPTION.to_string(),
            },
            cost: None,
            radiant: None,
        });
    }
    options
}

fn take(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(option) = chosen_options(ctx).into_iter().next() else {
        return Vec::new();
    };
    if option == CHAOS_OPTION {
        return vec![cast_random(CastRandomArgs {
            query: CatalogQueryArgs {
                tags: Some(vec![CHAOS_TAG]),
                ..CatalogQueryArgs::default()
            }
            .into(),
            count: Some(JLARDS_GLORY_CHAOS_CASTS.into()),
            radiant: None,
            target_enemies: None,
            afterward: Some(CastAfterward::Exile),
        })];
    }
    let last = ctx.data.get(PLACE_KEY).and_then(Value::as_i64) == Some(LAST_PLACE);
    let radiant = last && rules_in(ctx.state).radiant;
    vec![Effect::new("gloryCard", move |ctx| {
        let player = ctx.controller;
        let mut card = made_card(ctx.sink.state, &option, player, radiant);
        let id = card.id.clone();
        add_to_hand(&mut ctx.sink, &mut card);
        let Some(live) = find_instance_mut(ctx.sink.state, &id) else {
            return;
        };
        live.cost_override = Some(0);
        if let Some(side) = side_mut(ctx.sink.state, player) {
            side.free.push(id);
        }
    })]
}

/// Nothing reaches a Dormant card (R1839000), so its price ends with the first turn it ends awake.
pub(crate) fn end_free_costs(state: &mut GameState, player: PlayerId) {
    let ids = side_mut(state, player).map(|side| std::mem::take(&mut side.free));
    let mut kept = Vec::new();
    for id in ids.unwrap_or_default() {
        match find_instance_mut(state, &id) {
            Some(card) if is_slumbering(card) => kept.push(id),
            Some(card) => card.cost_override = None,
            None => {}
        }
    }
    if let Some(side) = side_mut(state, player) {
        side.free = kept;
    }
}
