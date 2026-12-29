//! Craft a Field Spell (R9663071, R9663072): its Cost, then Discover its two effects. Each question is a step of
//! its own, so Extended stats counts each answer (R9663076).

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::config::FIELD_CRAFT_EFFECTS;
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, Hook, hook};
use crate::state::Resume;
use crate::subsystems::field_craft::{
    field_cost_named, field_names, field_offers, field_recipe, field_recipe_before_10006, field_words,
};
use crate::wire::{CraftFieldOption, CraftRecipe};

use super::choose::{choose_mode, chosen_options};
use super::craft::{CraftCardArgs, craft_card};

pub const FIELD_CRAFT_COST_STEP: &str = "fieldCraftCost";
pub const FIELD_CRAFT_FIRST_STEP: &str = "fieldCraftFirst";
pub const FIELD_CRAFT_SECOND_STEP: &str = "fieldCraftSecond";

type RecipeOf = fn(i32, [CraftFieldOption; FIELD_CRAFT_EFFECTS]) -> Option<CraftRecipe>;

const COST_KEY: &str = "cost";
const FIRST_KEY: &str = "first";

pub fn choose_field_cost() -> Effect {
    choose_mode(json_as(json!({
        "step": FIELD_CRAFT_COST_STEP,
        "options": field_names(),
        "prompt": "Craft a Field Spell: choose its Cost",
    })))
}

fn effect_named(name: &str) -> Option<CraftFieldOption> {
    name.parse().ok()
}

fn discover_effect(
    ctx: &mut EffectContext<'_>,
    secrets: bool,
    step: &str,
    cost: i32,
    first: Option<CraftFieldOption>,
) -> Effect {
    let offers = field_offers(ctx.rng, secrets, first);
    let options: Vec<&str> = offers.iter().map(|option| option.as_str()).collect();
    let mut data = json!({ COST_KEY: cost });
    if let Some(first) = first {
        data[FIRST_KEY] = json!(first.as_str());
    }
    choose_mode(json_as(json!({
        "step": step,
        "options": options,
        "prompt": if first.is_none() {
            "Craft a Field Spell: Discover its first effect"
        } else {
            "Craft a Field Spell: Discover its second effect"
        },
        "data": data,
    })))
}

fn cost_kept(data: &IndexMap<String, Value>) -> Option<i32> {
    data.get(COST_KEY)
        .and_then(Value::as_i64)
        .and_then(|cost| i32::try_from(cost).ok())
}

/// R10005000: what a craft Discover's option `mode` does at the Cost already chosen; `None` on any other
/// prompt.
pub(crate) fn field_option_text(resume: &Resume, mode: &str) -> Option<String> {
    if resume.step != FIELD_CRAFT_FIRST_STEP && resume.step != FIELD_CRAFT_SECOND_STEP {
        return None;
    }
    field_words(effect_named(mode)?, cost_kept(&resume.data)?)
}

/// For a card's `resume`. The crafted card is on its base face.
pub fn field_craft_steps(secrets: bool) -> IndexMap<&'static str, Hook> {
    steps_crafting(secrets, field_recipe)
}

/// R10006000: the steps of games before it, whose card has an Activate for each effect.
pub fn field_craft_steps_before_10006(secrets: bool) -> IndexMap<&'static str, Hook> {
    steps_crafting(secrets, field_recipe_before_10006)
}

fn steps_crafting(secrets: bool, recipe_of: RecipeOf) -> IndexMap<&'static str, Hook> {
    let cost_chosen: Hook = hook(move |ctx| {
        let picked = chosen_options(ctx).into_iter().next();
        match picked.as_deref().and_then(field_cost_named) {
            Some(cost) => vec![discover_effect(ctx, secrets, FIELD_CRAFT_FIRST_STEP, cost, None)],
            None => vec![],
        }
    });
    let first_chosen: Hook = hook(move |ctx| {
        let picked = chosen_options(ctx).into_iter().next();
        match cost_kept(&ctx.data).zip(picked.as_deref().and_then(effect_named)) {
            Some((cost, first)) => vec![discover_effect(
                ctx,
                secrets,
                FIELD_CRAFT_SECOND_STEP,
                cost,
                Some(first),
            )],
            None => vec![],
        }
    });
    let second_chosen: Hook = hook(move |ctx| {
        let second = chosen_options(ctx).into_iter().next();
        let second = second.as_deref().and_then(effect_named);
        let first = ctx
            .data
            .get(FIRST_KEY)
            .and_then(Value::as_str)
            .and_then(effect_named);
        let recipe = cost_kept(&ctx.data)
            .zip(first.zip(second))
            .and_then(|(cost, (first, second))| recipe_of(cost, [first, second]));
        match recipe {
            Some(recipe) => vec![craft_card(CraftCardArgs {
                recipe,
                radiant: None,
            })],
            None => vec![],
        }
    });
    IndexMap::from([
        (FIELD_CRAFT_COST_STEP, cost_chosen),
        (FIELD_CRAFT_FIRST_STEP, first_chosen),
        (FIELD_CRAFT_SECOND_STEP, second_chosen),
    ])
}
