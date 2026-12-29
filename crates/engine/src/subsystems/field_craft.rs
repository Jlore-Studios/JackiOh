//! VG+ #14 J-lease's crafted Field Spells (R9663071, R9663072, R10006000): the eleven effects at their three Costs, the
//! offers and the compiler. A crafted card like any other (R882); its amounts are `config.rs`'s.

use indexmap::IndexMap;
use serde_json::json;

use super::craft::{craft_id, recipe_loc, summon_token};
use crate::config::{
    CRYSTAL_COPY_STATS, DISCOVER_OPTIONS, EDGE_SET_COST, FIELD_CRAFT_COSTS, FIELD_CRAFT_DURABILITY,
    FIELD_CRAFT_EFFECTS, FIELD_CRAFT_NAMES, FIELD_CRAFT_RADIANT_DURABILITY, GEYSER_DAMAGE, LAVA_ARMOR,
    MOONLIGHT_RARITY, NEST_TOKENS, PORTAL_CARDS, RUNIC_DISCOUNT, SNAPPING_ATTACK, STAMPEDE_UNITS,
    TROVE_CREDITS, TROVE_JADE, TUNE_MIN_AMOUNT, TUNE_SET_COST_FLOOR,
};
use crate::effects::add_to_hand::add_to_hand;
use crate::effects::{
    add_jade, add_random_from_catalog, buff_all_units, chosen_options, damage_all, discover_from_catalog,
    fill_board, gain_hero_armor, gain_market_credits, give_from_hand, recruit, steal_to_piles, summon,
    summon_copy_with, summon_random,
};
use crate::params::param;
use crate::prelude::json_as;
use crate::rng::Rng;
use crate::script::{ActivationDecl, ActivationUses, CardScripts, Effect, EffectContext, Script, hook};
use crate::wire::{
    CardCost, CardDef, CardFace, CardType, CraftFieldOption, CraftRecipe, CraftVerb, FaceKind, Keyword,
    Param, ParamBetter, Rarity, SetName, TargetDecl, fill_text,
};

const RUNIC_STEP: &str = "runicInscriptions";
const EDGE_STEP: &str = "edgeOfTheWorld";

const USES: i32 = 1;

/// R10006000: the one Activate's id, whatever its effects.
pub const FIELD_ACTIVATE: &str = "craftedField";

const LAST: usize = FIELD_CRAFT_COSTS.len() - 1;

/// The place of `cost` in `FIELD_CRAFT_COSTS`, which the amounts go by.
fn tier_of(cost: i32) -> Option<usize> {
    FIELD_CRAFT_COSTS.iter().position(|known| *known == cost)
}

/// "The River", "Base Walls", "The Fountain": its name at each Cost.
pub fn field_names() -> Vec<String> {
    FIELD_CRAFT_NAMES
        .iter()
        .map(|(first, last)| format!("{first} {last}"))
        .collect()
}

pub fn field_cost_named(name: &str) -> Option<i32> {
    let at = field_names().iter().position(|known| known == name)?;
    FIELD_CRAFT_COSTS.get(at).copied()
}

/// `None` for a Cost none is made at.
pub fn field_recipe(cost: i32, options: [CraftFieldOption; FIELD_CRAFT_EFFECTS]) -> Option<CraftRecipe> {
    let (first, last) = FIELD_CRAFT_NAMES[tier_of(cost)?];
    Some(CraftRecipe {
        cost,
        type_: CardType::FieldSpell,
        adjective: first.to_string(),
        noun: last.to_string(),
        attack: 0,
        health: 0,
        keywords: Vec::new(),
        echo: 0,
        hats: Vec::new(),
        frame: None,
        item: None,
        field: Some(options),
        one_activate: Some(true),
    })
}

/// R10006000: the recipe games before it crafted, an Activate for each effect.
pub fn field_recipe_before_10006(
    cost: i32,
    options: [CraftFieldOption; FIELD_CRAFT_EFFECTS],
) -> Option<CraftRecipe> {
    Some(CraftRecipe {
        one_activate: None,
        ..field_recipe(cost, options)?
    })
}

/// R9663072: with `secrets`, one of the offers is always a secret effect.
pub fn field_offers(rng: &mut Rng, secrets: bool, taken: Option<CraftFieldOption>) -> Vec<CraftFieldOption> {
    let offered = DISCOVER_OPTIONS.max(0) as usize;
    let mut pool: Vec<CraftFieldOption> = CraftFieldOption::ALL
        .iter()
        .copied()
        .filter(|option| Some(*option) != taken && (secrets || !option.is_secret()))
        .collect();
    if !secrets {
        return rng.shuffle(&pool).into_iter().take(offered).collect();
    }
    let hidden: Vec<CraftFieldOption> = pool.iter().copied().filter(|option| option.is_secret()).collect();
    let Some(sure) = rng.pick(&hidden).copied() else {
        return Vec::new();
    };
    pool.retain(|option| *option != sure);
    let mut offers = vec![sure];
    offers.extend(rng.shuffle(&pool).into_iter().take(offered.saturating_sub(1)));
    rng.shuffle(&offers)
}

pub fn validate_field(recipe: &CraftRecipe) -> Result<(), Vec<String>> {
    let Some(options) = recipe.field else {
        return Err(vec!["a crafted Field Spell has its effects".to_string()]);
    };
    let mut reasons: Vec<String> = Vec::new();
    // R10006000: with the mark or, from an older game, without it.
    let known = if recipe.one_activate.is_none() {
        field_recipe_before_10006(recipe.cost, options)
    } else {
        field_recipe(recipe.cost, options)
    };
    match known {
        None => reasons.push(format!("no Field Spell is crafted at ({})", recipe.cost)),
        Some(made) if made != *recipe => {
            reasons.push("a crafted Field Spell holds its effects and nothing else".to_string());
        }
        Some(_) => {}
    }
    if options
        .iter()
        .enumerate()
        .any(|(at, option)| options[..at].contains(option))
    {
        reasons.push("a crafted Field Spell's effects are different".to_string());
    }
    if reasons.is_empty() { Ok(()) } else { Err(reasons) }
}

/// An effect's words at a Cost and the numbers they print.
fn words_of(option: CraftFieldOption, tier: usize) -> (&'static str, Vec<(&'static str, i32)>) {
    let by_cost = |words: [&'static str; FIELD_CRAFT_COSTS.len()]| words[tier];
    match option {
        CraftFieldOption::BurstingGeyser => (
            "Deal {damage} damage to all enemies",
            vec![("damage", GEYSER_DAMAGE[tier])],
        ),
        CraftFieldOption::LavaStream => ("Your hero gains {armor} Armor", vec![("armor", LAVA_ARMOR[tier])]),
        CraftFieldOption::NestingGrounds => match NEST_TOKENS.get(tier) {
            Some(tokens) => (
                "Summon {tokens|Rush Token|Rush Tokens}",
                vec![("tokens", *tokens)],
            ),
            None => ("Fill your board with Rush Tokens", vec![]),
        },
        CraftFieldOption::RadiantCrystals => (
            by_cost([
                "Summon a 1/1 copy of a friendly Unit",
                "Summon a copy of a friendly Unit",
                "Summon a Radiant copy of a friendly Unit",
            ]),
            vec![],
        ),
        CraftFieldOption::RunicInscriptions => (
            by_cost([
                "Discover a Spell. It costs ({discount}) less",
                "Discover a Spell. It costs ({discount}) less",
                "Discover a Radiant Spell. It costs ({discount}) less",
            ]),
            vec![("discount", RUNIC_DISCOUNT[tier])],
        ),
        CraftFieldOption::ShiningMoonlight => (
            by_cost([
                "Summon a random Common Crystal Item",
                "Summon a random Rare Crystal Item",
                "Summon a random Epic Crystal Item",
            ]),
            vec![],
        ),
        CraftFieldOption::SnappingPlants => (
            "Give your Units +{attack} Attack",
            vec![("attack", SNAPPING_ATTACK[tier])],
        ),
        CraftFieldOption::EdgeOfTheWorld if tier == LAST => (
            "Discover a Terminus card. It costs ({setCost})",
            vec![("setCost", EDGE_SET_COST)],
        ),
        CraftFieldOption::EdgeOfTheWorld => (
            by_cost([
                "Add a random Terminus card to your hand",
                "Discover a Terminus card",
                "Discover a Terminus card",
            ]),
            vec![],
        ),
        CraftFieldOption::UnendingStampede if tier == LAST => (
            "Recruit your {units} most expensive Units",
            vec![("units", STAMPEDE_UNITS)],
        ),
        CraftFieldOption::UnendingStampede => (
            by_cost([
                "Recruit a Unit",
                "Recruit your most expensive Unit",
                "Recruit your most expensive Unit",
            ]),
            vec![],
        ),
        CraftFieldOption::TreasureTrove => (
            "Gain {jade} Jade and {credits} Credits",
            vec![("jade", TROVE_JADE[tier]), ("credits", TROVE_CREDITS[tier])],
        ),
        CraftFieldOption::MysteriousPortal => (
            "Steal {cards|random card|random cards} from each of your opponent's hand, deck and graveyard into \
             your own",
            vec![("cards", PORTAL_CARDS[tier])],
        ),
    }
}

/// R10005000: `option`'s words at `cost` as the crafted card prints them, its numbers filled; `None` for a
/// Cost none is made at.
pub fn field_words(option: CraftFieldOption, cost: i32) -> Option<String> {
    let tier = tier_of(cost)?;
    let def = compile_field_def(&field_recipe(cost, [option, option])?, &[option]);
    let words = format!("{}.", words_of(option, tier).0);
    Some(fill_text(&words, &def, FaceKind::Base, None))
}

/// The effects' words, one after the other.
fn words_of_all(options: &[CraftFieldOption], tier: usize) -> String {
    let words: Vec<&str> = options.iter().map(|option| words_of(*option, tier).0).collect();
    words.join(". ")
}

/// R10006000: the effects each Activate does.
fn activates<'a>(
    recipe: &CraftRecipe,
    options: &'a [CraftFieldOption],
) -> impl Iterator<Item = &'a [CraftFieldOption]> {
    let each = if recipe.one_activate == Some(true) {
        options.len()
    } else {
        1
    };
    options.chunks(each.max(1))
}

fn declared((key, amount): (&'static str, i32)) -> Param {
    let set_cost = key == "setCost";
    Param {
        key: key.to_string(),
        base: amount,
        radiant: amount,
        better: if set_cost {
            ParamBetter::Down
        } else {
            ParamBetter::Up
        },
        step: None,
        min: Some(if set_cost {
            TUNE_SET_COST_FLOOR
        } else {
            TUNE_MIN_AMOUNT
        }),
        max: None,
        tuned_on: None,
        power: None,
        read: None,
        read_on: None,
    }
}

/// Total, as `compile_crafted_def` is: an unknown Cost reads as the lowest.
pub fn compile_field_def(recipe: &CraftRecipe, options: &[CraftFieldOption]) -> CardDef {
    let id = craft_id(recipe);
    let tier = tier_of(recipe.cost).unwrap_or(0);
    let params: Vec<Param> = options
        .iter()
        .flat_map(|option| words_of(*option, tier).1)
        .map(declared)
        .collect();
    let refs: Option<Vec<String>> = options.contains(&CraftFieldOption::NestingGrounds).then(|| {
        summon_token(CraftVerb::SummonRush)
            .into_iter()
            .map(str::to_string)
            .collect()
    });
    let face = |durability: i32| {
        let mut lines = vec![format!("Durability {durability}")];
        lines.extend(
            activates(recipe, options).map(|effects| format!("Activate: {}.", words_of_all(effects, tier))),
        );
        CardFace {
            type_: None,
            attack: None,
            health: None,
            x_stats: None,
            keywords: vec![Keyword::Durability { n: durability }],
            text: lines.join("\n"),
            grants: None,
        }
    };
    CardDef {
        id: id.clone(),
        index: id,
        name: recipe.name(),
        set: SetName::VaingloriousPlus,
        type_: recipe.type_,
        tags: Vec::new(),
        rarity: Rarity::Mythic,
        printed_rarity: None,
        flavor: None,
        token: false,
        cost: CardCost::Fixed(recipe.cost),
        refs,
        params: if params.is_empty() { None } else { Some(params) },
        deals_damage: None,
        spell_damage: None,
        uses_plague: None,
        resource: None,
        loc: Some(recipe_loc(recipe)),
        radiant_fallback: None,
        ingredients: None,
        craft: Some(recipe.clone()),
        snapshot_of: None,
        look_of: None,
        base: face(FIELD_CRAFT_DURABILITY),
        radiant: face(FIELD_CRAFT_RADIANT_DURABILITY),
    }
}

fn terminus_pool() -> serde_json::Value {
    json!({ "tags": ["Terminus"], "withTokens": true })
}

fn effects_of(ctx: &EffectContext<'_>, option: CraftFieldOption, tier: usize) -> Vec<Effect> {
    let rush = || summon_token(CraftVerb::SummonRush).unwrap_or_default();
    let last = tier == LAST;
    match option {
        CraftFieldOption::BurstingGeyser => vec![damage_all(json_as(
            json!({ "amount": param(ctx, "damage"), "heroes": true, "side": "enemy" }),
        ))],
        CraftFieldOption::LavaStream => {
            vec![gain_hero_armor(json_as(json!({ "amount": param(ctx, "armor") })))]
        }
        CraftFieldOption::NestingGrounds if last => vec![fill_board(json_as(json!({ "defId": rush() })))],
        CraftFieldOption::NestingGrounds => (0..param(ctx, "tokens"))
            .map(|_| summon(json_as(json!({ "defId": rush() }))))
            .collect(),
        CraftFieldOption::RadiantCrystals => {
            let mut args = json!({ "of": { "of": "chosen" } });
            if tier == 0 {
                args["stats"] = json!({ "attack": CRYSTAL_COPY_STATS, "health": CRYSTAL_COPY_STATS });
            }
            if last {
                args["radiant"] = json!(true);
            }
            vec![summon_copy_with(json_as(args))]
        }
        CraftFieldOption::RunicInscriptions => vec![discover_from_catalog(json_as(json!({
            "step": RUNIC_STEP,
            "query": { "type": "Spell" },
            "prompt": if last { "Discover a Radiant Spell" } else { "Discover a Spell" },
            "radiant": last,
        })))],
        // §3.2, R33: only a permanent can be summoned.
        CraftFieldOption::ShiningMoonlight => vec![summon_random(json_as(json!({
            "query": {
                "type": ["Unit", "Field Spell", "Trap", "Field Trap"],
                "tags": ["Crystal-Item"],
                "rarity": MOONLIGHT_RARITY[tier],
            },
        })))],
        CraftFieldOption::SnappingPlants => vec![buff_all_units(json_as(
            json!({ "side": "self", "attack": param(ctx, "attack") }),
        ))],
        CraftFieldOption::EdgeOfTheWorld if tier == 0 => {
            vec![add_random_from_catalog(json_as(
                json!({ "query": terminus_pool() }),
            ))]
        }
        CraftFieldOption::EdgeOfTheWorld => vec![discover_from_catalog(json_as(json!({
            "step": EDGE_STEP,
            "query": terminus_pool(),
            "prompt": "Discover a Terminus card",
        })))],
        CraftFieldOption::UnendingStampede => vec![recruit(json_as(json!({
            "filter": { "type": "Unit" },
            "dearest": tier > 0,
            "count": if last { param(ctx, "units") } else { 1 },
        })))],
        CraftFieldOption::TreasureTrove => vec![
            add_jade(json_as(json!({ "amount": param(ctx, "jade") }))),
            gain_market_credits(json_as(json!({ "amount": param(ctx, "credits") }))),
        ],
        CraftFieldOption::MysteriousPortal => {
            let count = param(ctx, "cards");
            vec![
                give_from_hand(json_as(
                    json!({ "from": "enemy", "cards": "random", "count": count }),
                )),
                steal_to_piles(json_as(json!({ "count": count }))),
            ]
        }
    }
}

/// R10006000: the effects run in order as one list, whose length no board changes: a prompt parks its tail.
fn activation(id: &str, options: &[CraftFieldOption], tier: usize) -> ActivationDecl {
    let effects = options.to_vec();
    ActivationDecl {
        id: id.to_string(),
        label: words_of_all(options, tier),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: if options.contains(&CraftFieldOption::RadiantCrystals) {
            vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "ally", "of": ["unit"] }),
            )]
        } else {
            Vec::new()
        },
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            effects
                .iter()
                .flat_map(|option| effects_of(ctx, *option, tier))
                .collect()
        }),
    }
}

/// The faces differ in Durability alone, which is the definition's.
pub fn compile_field_scripts(recipe: &CraftRecipe, options: &[CraftFieldOption]) -> CardScripts {
    let tier = tier_of(recipe.cost).unwrap_or(0);
    let last = tier == LAST;
    let runic = hook(move |ctx| match chosen_options(ctx).into_iter().next() {
        Some(picked) => vec![add_to_hand(json_as(json!({
            "defId": picked,
            "radiant": last,
            "costMod": -param(ctx, "discount"),
        })))],
        None => vec![],
    });
    let edge = hook(move |ctx| {
        let Some(picked) = chosen_options(ctx).into_iter().next() else {
            return vec![];
        };
        let mut args = json!({ "defId": picked });
        if last {
            args["costOverride"] = json!(param(ctx, "setCost"));
        }
        vec![add_to_hand(json_as(args))]
    });
    let face = Script {
        activations: activates(recipe, options)
            .map(|effects| {
                let id = if recipe.one_activate == Some(true) {
                    FIELD_ACTIVATE
                } else {
                    effects[0].as_str()
                };
                activation(id, effects, tier)
            })
            .collect(),
        resume: IndexMap::from([(RUNIC_STEP, runic), (EDGE_STEP, edge)]),
        ..Script::default()
    };
    CardScripts {
        base: face.clone(),
        radiant: face,
    }
}
