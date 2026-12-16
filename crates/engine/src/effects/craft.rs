//! Mint a crafted card (ME-CRAFT, R882): a transient definition in `state.transient_defs`, like a Fuse's
//! (R77), and a fresh instance in hand (§2.4, R4). R7768004: Vainglorious #95 Craft an Item's chain.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::{CRAFT_ITEM_COSTS, CRAFT_ITEM_ROWS};
use crate::draw::add_to_hand;
use crate::prelude::json_as;
use crate::prompts::{OpenPromptArgs, open_prompt, resume_self};
use crate::script::{Effect, EffectContext, Hook, Script, hook};
use crate::state::{PromptOption, new_instance};
use crate::subsystems::craft::{compile_crafted_def, craft_item_offers, validate_recipe};
use crate::wire::{CraftItemKind, CraftMode, CraftRecipe, PromptKind, Selection, Zone};

use super::choose::{choose_mode, chosen_options};

/// `craft_card`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CraftCardArgs {
    pub recipe: CraftRecipe,
    /// The Radiant face crafts the card Radiant (R882).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// An invalid recipe makes nothing (`prompts` refuses it first). R3043000: the guard holds it to the most any
/// prompt grants: its frame's, or Scratch Pad's budget.
pub fn craft_card(args: CraftCardArgs) -> Effect {
    Effect::new("craftCard", move |ctx| {
        if validate_recipe(&args.recipe, args.recipe.cost, Some(CraftMode::Scratch)).is_err() {
            return;
        }
        let def = compile_crafted_def(&args.recipe);
        if !ctx.sink.state.transient_defs.contains_key(&def.id) {
            ctx.sink.state.transient_defs.insert(def.id.clone(), def.clone());
        }
        let player = ctx.controller;
        let mut card = new_instance(&mut *ctx.sink.state, &def.id, player, Zone::Hand { player });
        if args.radiant == Some(true) {
            card.radiant = true;
        }
        crate::generators::record_generator(ctx, &card);
        let _ = add_to_hand(&mut ctx.sink, &mut card);
    })
}

// R7768004 (VG E18, #95 Craft an Item): choose a kind, then a Cost, then one of five Items, each step one of
// `CRAFT_ITEM_OFFERS` options.

/// R7768004: the kind step's resume key.
pub const CRAFT_ITEM_KIND_STEP: &str = "craftItemKind";
/// R7768004: the Cost step's resume key.
pub const CRAFT_ITEM_COST_STEP: &str = "craftItemCost";
/// R7768004: the Item step's resume key.
pub const CRAFT_ITEM_PICK_STEP: &str = "craftItemPick";
/// R7768004: the resume data key of the kind chosen.
pub const CRAFT_ITEM_KIND_KEY: &str = "craftItemKind";

/// `offer_crafted_items`' arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OfferCraftedItemsArgs {
    pub step: String,
    pub kind: CraftItemKind,
    pub cost: i32,
    /// The options show the Radiant face, as the Item will be added (#95's Radiant face).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
}

/// R7768004: roll `craft_item_offers` with `ctx.rng`, mint each as a transient definition (R882) and open a
/// Discover of them for the controller, resuming at `step` with the picked definition's id. None to offer, no
/// prompt.
pub fn offer_crafted_items(args: OfferCraftedItemsArgs) -> Effect {
    Effect::new("offerCraftedItems", move |ctx| {
        let recipes = craft_item_offers(ctx.sink.rng, args.kind, args.cost);
        let mut options: Vec<PromptOption> = Vec::new();
        for recipe in recipes {
            if validate_recipe(&recipe, recipe.cost, None).is_err() {
                continue;
            }
            let def = compile_crafted_def(&recipe);
            if !ctx.sink.state.transient_defs.contains_key(&def.id) {
                ctx.sink.state.transient_defs.insert(def.id.clone(), def.clone());
            }
            options.push(PromptOption {
                key: format!("mode:{}", def.id),
                label: def.name.clone(),
                selection: Selection::Mode {
                    option: def.id.clone(),
                },
                cost: None,
                radiant: args.radiant.filter(|radiant| *radiant),
            });
        }
        if options.is_empty() {
            return;
        }
        let resume = resume_self(ctx, &args.step, IndexMap::new());
        let player = ctx.controller;
        open_prompt(
            ctx,
            OpenPromptArgs {
                player,
                kind: PromptKind::Discover,
                aim: None,
                prompt: args
                    .prompt
                    .clone()
                    .unwrap_or_else(|| "Craft an Item: choose one".to_string()),
                options,
                min: None,
                max: None,
                budget: None,
                owner: None,
                resume,
            },
        );
    })
}

/// R7768004: the crafted Item a pick names (`offer_crafted_items`' option), its recipe; `None` for any other.
pub fn picked_crafted_item(ctx: &EffectContext<'_>) -> Option<CraftRecipe> {
    let picked = chosen_options(ctx).into_iter().next()?;
    let def = ctx.state.transient_defs.get(&picked)?;
    def.craft.clone().filter(|recipe| recipe.item.is_some())
}

/// R7768004 (VG E18, #95 Craft an Item): the whole crafting as a card's script: its Cry asks the kind
/// (`CRAFT_ITEM_ROWS`' order), then a Cost (`CRAFT_ITEM_COSTS`), then offers five Items of that kind at that Cost
/// (`offer_crafted_items`) and adds the one picked to its controller's hand, Radiant on `radiant` (R882). A
/// card with more text builds on this one's hooks.
pub fn craft_item_script(radiant: bool) -> Script {
    let kinds: Vec<&'static str> = CRAFT_ITEM_ROWS.iter().map(|row| row.kind.as_str()).collect();
    let kind_labels: IndexMap<String, String> = CRAFT_ITEM_ROWS
        .iter()
        .map(|row| (row.kind.as_str().to_string(), row.kind.label().to_string()))
        .collect();
    let ask_kind: Hook = hook(move |_ctx| {
        vec![choose_mode(json_as(json!({
            "step": CRAFT_ITEM_KIND_STEP,
            "options": kinds,
            "labels": kind_labels,
            "prompt": "Craft an Item: choose its kind",
        })))]
    });
    let ask_cost: Hook = hook(|ctx| {
        let Some(kind) = chosen_options(ctx).into_iter().next() else {
            return vec![];
        };
        let costs: Vec<String> = CRAFT_ITEM_COSTS.iter().map(i32::to_string).collect();
        let labels: IndexMap<String, String> = CRAFT_ITEM_COSTS
            .iter()
            .map(|cost| (cost.to_string(), format!("({cost})")))
            .collect();
        vec![choose_mode(json_as(json!({
            "step": CRAFT_ITEM_COST_STEP,
            "options": costs,
            "labels": labels,
            "prompt": "Craft an Item: choose its Cost",
            "data": { CRAFT_ITEM_KIND_KEY: kind },
        })))]
    });
    let offer: Hook = hook(move |ctx| {
        let kind = ctx
            .data
            .get(CRAFT_ITEM_KIND_KEY)
            .and_then(Value::as_str)
            .and_then(|kind| serde_json::from_value::<CraftItemKind>(Value::String(kind.to_string())).ok());
        let cost = chosen_options(ctx)
            .into_iter()
            .next()
            .and_then(|cost| cost.parse::<i32>().ok())
            .filter(|cost| CRAFT_ITEM_COSTS.contains(cost));
        match kind.zip(cost) {
            Some((kind, cost)) => vec![offer_crafted_items(OfferCraftedItemsArgs {
                step: CRAFT_ITEM_PICK_STEP.to_string(),
                kind,
                cost,
                radiant: Some(radiant),
                prompt: None,
            })],
            None => vec![],
        }
    });
    let mint: Hook = hook(move |ctx| match picked_crafted_item(ctx) {
        Some(recipe) => vec![craft_card(CraftCardArgs {
            recipe,
            radiant: Some(radiant),
        })],
        None => vec![],
    });
    Script {
        cry: Some(ask_kind),
        resume: IndexMap::from([
            (CRAFT_ITEM_KIND_STEP, ask_cost),
            (CRAFT_ITEM_COST_STEP, offer),
            (CRAFT_ITEM_PICK_STEP, mint),
        ]),
        ..Script::default()
    }
}
