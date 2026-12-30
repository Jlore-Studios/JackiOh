//! The Glory rewards (§19.4), paid as their player's turn starts, once the hand is known and before the main
//! phase. They run as a cardless continuation (`GLORY_STEP` in `work::script_step_for`), so one that asks parks
//! the rest as a card's own list does (R113).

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
use crate::jlards::pool::DRAFT_POOL;
use crate::jlards::shop::made_card;
use crate::jlards::side_mut;
use crate::prompts::{OpenPromptArgs, ResumeOptions, open_prompt, resume_self, run_resume};
use crate::resolve::CastAfterward;
use crate::script::{Effect, EffectContext, EngineSink, Hook, hook};
use crate::state::{GameState, PromptOption, Resume, find_instance_mut};
use crate::subsystems::call_to_chaos::CHAOS_TAG;
use crate::wire::{PlayerId, PromptKind, Selection};

/// Every step of a reward starts with this, which no card's step does.
const GLORY_STEP: &str = "@glory";
/// Pays what is owed, `DUE_KEY`'s rewards in order.
const PAY_STEP: &str = "@glory:pay";
/// Takes the answer: a card to hand, or the casts.
const TAKE_STEP: &str = "@glory:take";
/// The rewards due, as places in `JLARDS_GLORY_THRESHOLDS`.
const DUE_KEY: &str = "gloryDue";
/// Which reward an answer is for, as `DUE_KEY`'s.
const PLACE_KEY: &str = "gloryPlace";
/// The last reward, whose prizes are Radiant.
const LAST_PLACE: i64 = JLARDS_GLORY_THRESHOLDS.len() as i64 - 1;
/// The answer that casts the Calls to Chaos.
const CHAOS_OPTION: &str = "callsToChaos";

/// The first reward's prompt.
pub const GLORY_DISCOVER_PROMPT: &str = "Glory: Discover a card. It costs (0) this turn";
/// The second's and the third's.
pub const GLORY_PRIZE_PROMPT: &str = "Glory: Choose a prize";
/// The third's last option.
pub const GLORY_CHAOS_LABEL: &str = "5 Calls to Chaos";

/// Pays `player` every reward their Valor has earned and not been paid; one that asks pauses the turn's start.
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

/// A reward step's hook, for `work::script_step_for`; `None` for any other step.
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

/// Opens the prompt of the reward at `place` among the thresholds.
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

/// Up to three of the draft pool's cards of `JLARDS_GLORY_DISCOVER_COST`, whether or not a pile sells them.
fn discover_options(ctx: &mut EffectContext<'_>) -> Vec<PromptOption> {
    let pool: Vec<&str> = DRAFT_POOL
        .iter()
        .copied()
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

/// The prizes, Radiant beside the Calls to Chaos at the last threshold.
fn prize_options(state: &GameState, last: bool) -> Vec<PromptOption> {
    let mut options: Vec<PromptOption> = JLARDS_GLORY_PRIZES
        .iter()
        .map(|id| card_option(state, id, last))
        .collect();
    if last {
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

/// The answer: the Calls to Chaos cast at once, exiled as they resolve, or the card to hand at (0) until the turn
/// ends.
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
    let radiant = ctx.data.get(PLACE_KEY).and_then(Value::as_i64) == Some(LAST_PLACE);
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

/// As `player`'s turn ends, the rewards that cost (0) this turn cost what they did.
pub(crate) fn end_free_costs(state: &mut GameState, player: PlayerId) {
    let ids = side_mut(state, player).map(|side| std::mem::take(&mut side.free));
    for id in ids.unwrap_or_default() {
        if let Some(card) = find_instance_mut(state, &id) {
            card.cost_override = None;
        }
    }
}
