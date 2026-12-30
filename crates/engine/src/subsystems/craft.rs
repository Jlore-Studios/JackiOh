//! ME-CRAFT, Meditative #17 True Craft a Card (`docs/meditative-set.md` M6 #17, R880–R883): the block table
//! (R21's keywords plus Armor and Echo, hooks, verbs), validator, compiler (R882), seeded presets (R881) and
//! preview (R880).
//!
//! Meditative+ (#1182): the potion frame (`CraftFrame`, R1182000, R1182001), a Potion-tagged When cast Spell
//! (R1563008); Scratch Pad's from-scratch mode (R1182002). Other prompts draw an offer from the match rng
//! (R1563007); hero Armor is retired (R1563009); the mode keys an unframed recipe's points (R3043000).
//!
//! Vainglorious #95 Craft an Item (R7768004): Item recipes framed by `CRAFT_ITEM_ROWS`. Vainglorious+ #14's Field
//! Spells (R9663071) are `field_craft`'s, reached through the same three doors here.
//!
//! Pure (rule 4): the presets read only the match rng; the id hashes fixed-order JSON.

use std::sync::Arc;

use serde_json::json;

use crate::catalog::{FUSED_DIGEST_MARK, standard_cost_cap};
use crate::config::{
    CRAFT_ADJECTIVES, CRAFT_ECHO_POINTS_PER_N, CRAFT_HAT_PRICES, CRAFT_HUGE_POTION_BUDGET_MULTIPLE,
    CRAFT_HUGE_POTION_COST, CRAFT_ID_PREFIX, CRAFT_ITEM_OFFERS, CRAFT_ITEM_ROWS, CRAFT_KEYWORD_PRICES,
    CRAFT_LOC_BUDGET, CRAFT_LOC_SKELETON, CRAFT_MAX_COST, CRAFT_MAX_EFFECTS, CRAFT_MAX_N, CRAFT_MAX_STAT,
    CRAFT_NOUNS, CRAFT_OFFER_HATS, CRAFT_OFFER_KEYWORDS, CRAFT_OFFER_VERBS, CRAFT_POTION_COST,
    CRAFT_POTION_POINTS, CRAFT_PRESET_BASE_HEALTH, CRAFT_PRESET_KEYWORD_MIN_POINTS, CRAFT_PRESETS,
    CRAFT_RADIANT_MULTIPLIER, CRAFT_RETIRED_VERBS, CRAFT_UNPRICED_POINTS, CRAFT_VERB_PRICES,
    craft_points_budget, true_craft_points_budget,
};
use indexmap::IndexMap;

use crate::effects::add_to_hand::add_to_hand;
use crate::effects::{
    ForEachCardArgs, GrantKeywordArgs, TargetSpec, add_random_from_catalog, bounce, buff, buff_all_units,
    chosen_options, damage, damage_all, damage_split, degrade, destroy, discard_random,
    discover_from_catalog, draw, for_each_card, gain_hero_armor, gain_mana, grant_keyword, heal,
    lock_random_zone, summon, upgrade,
};
use crate::params::param;
use crate::prelude::json_as;
use crate::rng::Rng;
use crate::script::{
    ActivationCost, ActivationDecl, ActivationUses, CardScripts, Effect, EffectContext, Hook, Script,
    StaticFlags, TriggerDef, hook,
};
use crate::state::find_instance;
use crate::subsystems::fuse::fused_digest;
use crate::wire::{
    CardCost, CardDef, CardFace, CardType, CraftEffect, CraftFrame, CraftHat, CraftHatKind, CraftItemKind,
    CraftItemRow, CraftKeyword, CraftKeywordPrice, CraftMode, CraftOffer, CraftPreview, CraftRecipe,
    CraftVerb, CraftVerbPrice, GameEvent, GameEventType, Keyword, KeywordKind, Param, ParamBetter, Rarity,
    SetName, Tag, TargetDecl, opponent_of,
};
use crate::zones::active_units_of;

// The id (R882)

/// `craft:` plus the digest of the recipe's canonical JSON (R179, R468's form); the def keeps the recipe
/// (`CardDef.craft`) for the scripts.
pub fn craft_id(recipe: &CraftRecipe) -> String {
    let json = serde_json::to_string(recipe).unwrap_or_default();
    format!("{CRAFT_ID_PREFIX}{FUSED_DIGEST_MARK}{}", fused_digest(&json))
}

/// R10343000: the most a craft may cost: `CRAFT_MAX_COST`, or the folding version's (R767000).
pub fn most_cost() -> i32 {
    standard_cost_cap(CRAFT_MAX_COST)
}

// The potion frame (R1182000, R1182001)

/// (1) for a Potion, (3) for a HUGE Potion.
pub fn frame_cost(frame: CraftFrame) -> i32 {
    match frame {
        CraftFrame::Potion => CRAFT_POTION_COST,
        CraftFrame::HugePotion => CRAFT_HUGE_POTION_COST,
    }
}

/// Potion: below the crafter's at its cost, a Spell having no stats (R1563008); HUGE: a multiple (R1182001);
/// unframed: the crafter's (R880) by mode (R3043000), `TRUE_CRAFT_POINTS_PERCENT` of it for Meditative #17's,
/// all for Scratch Pad's (R1182002).
pub fn points_budget(frame: Option<CraftFrame>, mode: Option<CraftMode>, cost: i32) -> i32 {
    let cost = cost.clamp(0, most_cost());
    match frame {
        None if mode.is_none() => true_craft_points_budget(cost),
        None => craft_points_budget(cost),
        Some(CraftFrame::Potion) => CRAFT_POTION_POINTS,
        Some(CraftFrame::HugePotion) => CRAFT_HUGE_POTION_BUDGET_MULTIPLE * CRAFT_POTION_POINTS,
    }
}

fn frame_label(frame: CraftFrame) -> &'static str {
    match frame {
        CraftFrame::Potion => "Potion",
        CraftFrame::HugePotion => "HUGE Potion",
    }
}

/// C #84's "Tribute this", whose cost it shares.
const POTION_ABILITY: &str = "tribute";
const POTION_ABILITY_LABEL: &str = "Tribute this";

// Prices (R883)

fn verb_price(verb: CraftVerb) -> &'static CraftVerbPrice {
    CRAFT_VERB_PRICES
        .iter()
        .find(|row| row.verb == verb)
        .expect("every CraftVerb has a price row")
}

fn keyword_price(kind: KeywordKind) -> Option<&'static CraftKeywordPrice> {
    CRAFT_KEYWORD_PRICES.iter().find(|row| row.kind == kind)
}

/// R883; a kind with no row is no block. Saturating (#4827).
fn keyword_points(kind: KeywordKind, n: Option<i32>) -> i32 {
    keyword_price(kind).map_or(CRAFT_UNPRICED_POINTS, |row| {
        row.points
            .saturating_add(row.per_n.saturating_mul(n.unwrap_or(0)))
    })
}

fn hat_price(hat: CraftHatKind) -> &'static crate::wire::CraftHatPrice {
    CRAFT_HAT_PRICES
        .iter()
        .find(|row| row.hat == hat)
        .expect("every CraftHatKind has a price row")
}

/// A `grantKeyword` naming none costs nothing; the validator refuses it. Saturating (#4827).
fn effect_points(effect: &CraftEffect) -> i32 {
    if effect.verb == CraftVerb::GrantKeyword {
        return effect.keyword.map_or(0, |kind| keyword_points(kind, effect.n));
    }
    let row = verb_price(effect.verb);
    let price = row
        .points
        .saturating_add(row.per_n.saturating_mul(effect.n.unwrap_or(0)));
    if row.halve {
        price.saturating_add(1) / 2
    } else {
        price
    }
}

/// Saturating: at most `i32::MAX`, never wrapping under a budget (#4827).
pub fn recipe_points(recipe: &CraftRecipe) -> i32 {
    let mut points: i32 = 0;
    if recipe.type_ == CardType::Unit {
        points = points.saturating_add(recipe.attack.saturating_add(recipe.health).saturating_sub(1));
    }
    for keyword in &recipe.keywords {
        points = points.saturating_add(keyword_points(keyword.kind, keyword.n));
    }
    points = points.saturating_add(recipe.echo.saturating_mul(CRAFT_ECHO_POINTS_PER_N));
    for hat in &recipe.hats {
        let multiplier = hat_price(hat.hat).multiplier;
        let effects = hat.effects.iter().map(effect_points).fold(0, i32::saturating_add);
        points = points.saturating_add(multiplier.saturating_mul(effects));
    }
    points
}

/// A targeted verb's row counts its `TargetDecl` line.
pub fn recipe_loc(recipe: &CraftRecipe) -> i32 {
    let mut loc = CRAFT_LOC_SKELETON;
    for hat in &recipe.hats {
        loc += hat_price(hat.hat).lines;
        for effect in &hat.effects {
            loc += verb_price(effect.verb).lines;
        }
    }
    loc
}

// The validator (R880)

fn is_reveal_hat(hat: CraftHatKind) -> bool {
    matches!(
        hat,
        CraftHatKind::OpponentPlaysUnit | CraftHatKind::OpponentPlaysSpell | CraftHatKind::OpponentAttacks
    )
}

/// Empty is valid. `cost` is the `number` prompt's choice; `mode` keys an unframed recipe's points
/// (R3043000). A framed recipe (R1182000, R1182001, R1563008) is a When cast Spell at its frame's cost; a
/// retired verb (R1563009) is no block. R9663071: a crafted Field Spell is `field_craft`'s to judge.
pub fn validate_recipe(recipe: &CraftRecipe, cost: i32, mode: Option<CraftMode>) -> Result<(), Vec<String>> {
    if recipe.field.is_some() {
        return super::field_craft::validate_field(recipe);
    }
    let mut reasons: Vec<String> = Vec::new();
    if recipe.one_activate.is_some() {
        reasons.push("only a crafted Field Spell has one Activate for its effects".to_string());
    }
    let most = most_cost();
    if !(0..=most).contains(&cost) {
        reasons.push(format!("the cost is {cost}, outside 0 to {most}"));
    }
    if cost != recipe.cost {
        reasons.push(format!(
            "the recipe's cost is {}, but the chosen cost is {cost}",
            recipe.cost
        ));
    }
    if let Some(frame) = recipe.frame {
        let label = frame_label(frame);
        if recipe.cost != frame_cost(frame) {
            reasons.push(format!(
                "a {label} costs ({}), not ({})",
                frame_cost(frame),
                recipe.cost
            ));
        }
        if recipe.type_ != CardType::Spell {
            reasons.push(format!("a {label} is a Spell"));
        }
        if recipe.hats.len() != 1 || recipe.hats[0].hat != CraftHatKind::WhenCast {
            reasons.push(format!("a {label} has exactly one hat, its When cast"));
        }
    }
    // R7768004: an Item keeps its kind's frame.
    if let Some(kind) = recipe.item {
        let row = item_row(kind);
        if recipe.frame.is_some() {
            reasons.push("an Item has no potion frame".to_string());
        }
        if recipe.type_ != row.type_ {
            reasons.push(format!("a {} Item is a {}", kind.label(), row.type_.as_str()));
        }
        for hat in &recipe.hats {
            if !row.hats.contains(&hat.hat) {
                reasons.push(format!("a {} Item takes no {}", kind.label(), hat_label(hat.hat)));
            }
            for effect in &hat.effects {
                if !row.verbs.contains(&effect.verb) {
                    reasons.push(format!(
                        "a {} Item uses no {}",
                        kind.label(),
                        verb_name(effect.verb)
                    ));
                }
            }
        }
    }
    if !matches!(
        recipe.type_,
        CardType::Unit | CardType::Spell | CardType::FieldSpell | CardType::Trap
    ) {
        reasons.push(format!("a {} cannot be crafted", recipe.type_.as_str()));
    }
    if !CRAFT_ADJECTIVES.contains(&recipe.adjective.as_str()) {
        reasons.push(format!("\"{}\" is not one of the name words", recipe.adjective));
    }
    if !CRAFT_NOUNS.contains(&recipe.noun.as_str()) {
        reasons.push(format!("\"{}\" is not one of the name words", recipe.noun));
    }
    if recipe.type_ == CardType::Unit {
        if recipe.attack < 0 {
            reasons.push(format!("attack is {}, below 0", recipe.attack));
        }
        if recipe.attack > CRAFT_MAX_STAT {
            reasons.push(format!("attack is {}, above {CRAFT_MAX_STAT}", recipe.attack));
        }
        if recipe.health < 1 {
            reasons.push(format!("health is {}, below 1", recipe.health));
        }
        if recipe.health > CRAFT_MAX_STAT {
            reasons.push(format!("health is {}, above {CRAFT_MAX_STAT}", recipe.health));
        }
    } else if recipe.attack != 0 || recipe.health != 1 {
        reasons.push("only a Unit has stats".to_string());
    }
    let mut seen_keywords: Vec<KeywordKind> = Vec::new();
    for keyword in &recipe.keywords {
        if seen_keywords.contains(&keyword.kind) {
            reasons.push(format!("{} is listed twice", keyword.kind.as_str()));
        } else {
            seen_keywords.push(keyword.kind);
        }
        if keyword_price(keyword.kind).is_none() {
            reasons.push(format!("{} is not a craft block", keyword.kind.as_str()));
        }
        let spell = keyword_price(keyword.kind).is_some_and(|row| row.spell);
        if recipe.type_ == CardType::Spell {
            if !spell {
                reasons.push(format!(
                    "a Spell takes only Lifesteal and Pierce, not {}",
                    keyword.kind.as_str()
                ));
            }
        } else if recipe.type_ != CardType::Unit {
            reasons.push(format!(
                "a {} takes no keywords, not {}",
                recipe.type_.as_str(),
                keyword.kind.as_str()
            ));
        }
        if keyword.kind == KeywordKind::Armor {
            if keyword.n.is_none_or(|n| !(1..=CRAFT_MAX_N).contains(&n)) {
                reasons.push(format!(
                    "Armor is {}, outside 1 to {CRAFT_MAX_N}",
                    keyword.n.unwrap_or(0)
                ));
            }
        } else if keyword.n.is_some() {
            reasons.push(format!("{} takes no number", keyword.kind.as_str()));
        }
    }
    if recipe.echo != 0 && recipe.type_ != CardType::Spell {
        reasons.push("only a Spell echoes".to_string());
    }
    if recipe.echo < 0 || recipe.echo > CRAFT_MAX_N {
        reasons.push(format!("Echo is {}, outside 0 to {CRAFT_MAX_N}", recipe.echo));
    }
    let mut seen_hats: Vec<CraftHatKind> = Vec::new();
    for hat in &recipe.hats {
        if seen_hats.contains(&hat.hat) {
            reasons.push(format!("{} is listed twice", hat_label(hat.hat)));
        } else {
            seen_hats.push(hat.hat);
        }
        // R1563008: no type takes the retired Activate hat.
        if !hat_price(hat.hat).types.contains(&recipe.type_) {
            reasons.push(format!(
                "a {} takes no {}",
                recipe.type_.as_str(),
                hat_label(hat.hat)
            ));
        }
        if hat.effects.is_empty() {
            reasons.push(format!("{} has no effect under it", hat_label(hat.hat)));
        }
    }
    let when_casts = recipe
        .hats
        .iter()
        .filter(|hat| hat.hat == CraftHatKind::WhenCast)
        .count();
    if recipe.type_ == CardType::Spell && when_casts != 1 {
        reasons.push("a Spell has exactly one When cast".to_string());
    }
    if recipe.type_ == CardType::Trap && recipe.hats.iter().filter(|hat| is_reveal_hat(hat.hat)).count() != 1
    {
        reasons.push("a Trap has exactly one reveal hat".to_string());
    }
    if recipe.type_ == CardType::FieldSpell && recipe.hats.is_empty() {
        reasons.push("a Field Spell has at least one hat".to_string());
    }
    let effects: i32 = recipe.hats.iter().map(|hat| hat.effects.len() as i32).sum();
    if effects > CRAFT_MAX_EFFECTS as i32 {
        reasons.push(format!("it has {effects} effects, more than {CRAFT_MAX_EFFECTS}"));
    }
    for hat in &recipe.hats {
        let targeted_ok = matches!(hat.hat, CraftHatKind::Cry | CraftHatKind::WhenCast);
        for effect in &hat.effects {
            let row = verb_price(effect.verb);
            if CRAFT_RETIRED_VERBS.contains(&effect.verb) {
                reasons.push(format!(
                    "{} is no craft block since #1563",
                    verb_name(effect.verb)
                ));
            }
            if row.takes_n {
                if effect.n.is_none_or(|n| !(1..=CRAFT_MAX_N).contains(&n)) {
                    reasons.push(format!(
                        "{} needs a number from 1 to {CRAFT_MAX_N}",
                        verb_name(effect.verb)
                    ));
                }
            } else if effect.n.is_some() {
                reasons.push(format!("{} takes no number", verb_name(effect.verb)));
            }
            if effect.verb == CraftVerb::GrantKeyword {
                match effect.keyword {
                    None => reasons.push("granting a keyword needs one".to_string()),
                    Some(KeywordKind::Armor) => {
                        reasons.push("Armor is a face number, not a granted keyword".to_string())
                    }
                    // R883: a keyword outside the table is no block (#4827).
                    Some(kind) if keyword_price(kind).is_none() => {
                        reasons.push(format!("{} is not a craft block", kind.as_str()))
                    }
                    Some(_) => {}
                }
            } else if effect.keyword.is_some() {
                reasons.push(format!(
                    "only granting a keyword names one, not {}",
                    verb_name(effect.verb)
                ));
            }
            if effect.verb != CraftVerb::AddRandom
                && effect.verb != CraftVerb::Discover
                && effect.card_type.is_some()
            {
                reasons.push(format!(
                    "only adding or discovering a card names a type, not {}",
                    verb_name(effect.verb)
                ));
            }
            if row.targeted && !targeted_ok {
                reasons.push(format!(
                    "{} aims only under Cry or When cast",
                    verb_name(effect.verb)
                ));
            }
        }
    }
    let budget = points_budget(recipe.frame, mode, cost);
    let points = recipe_points(recipe);
    if points > budget {
        reasons.push(format!("it costs {points} points, over the budget of {budget}"));
    }
    let loc = recipe_loc(recipe);
    if loc > CRAFT_LOC_BUDGET {
        reasons.push(format!(
            "it is {loc} lines, over the budget of {CRAFT_LOC_BUDGET}"
        ));
    }
    if reasons.is_empty() { Ok(()) } else { Err(reasons) }
}

/// R880: `validate_recipe` at the prompt's cost and points (R3043000), in its mode's frame (R1182000,
/// R1182002), with offered blocks only (R1563007).
pub fn validate_answer(
    recipe: &CraftRecipe,
    cost: i32,
    mode: Option<CraftMode>,
    offer: Option<&CraftOffer>,
) -> Result<(), Vec<String>> {
    let mut reasons = validate_recipe(recipe, cost, mode).err().unwrap_or_default();
    let wanted = mode.and_then(CraftMode::frame);
    if recipe.frame != wanted {
        reasons.push(match wanted {
            Some(frame) => format!("this prompt crafts a {}", frame_label(frame)),
            None => "this prompt crafts no Potion".to_string(),
        });
    }
    // R7768004: only #95 makes an Item.
    if recipe.item.is_some() {
        reasons.push("this prompt crafts no Item".to_string());
    }
    // R9663071: only VG+ #14 makes a Field Spell of chosen effects.
    if recipe.field.is_some() {
        reasons.push("this prompt crafts no Field Spell of chosen effects".to_string());
    }
    if let Some(offer) = offer {
        reasons.extend(outside_offer(recipe, offer));
    }
    if reasons.is_empty() { Ok(()) } else { Err(reasons) }
}

/// R1563007: a sentence per block the prompt did not offer.
fn outside_offer(recipe: &CraftRecipe, offer: &CraftOffer) -> Vec<String> {
    let mut reasons: Vec<String> = Vec::new();
    let mut keywords: Vec<KeywordKind> = recipe.keywords.iter().map(|block| block.kind).collect();
    for hat in &recipe.hats {
        if !offer.hats.contains(&hat.hat) {
            reasons.push(format!("{} was not offered", hat_label(hat.hat)));
        }
        for effect in &hat.effects {
            if !offer.verbs.contains(&effect.verb) {
                reasons.push(format!("{} was not offered", verb_name(effect.verb)));
            }
            keywords.extend(effect.keyword);
        }
    }
    for kind in keywords {
        if !offer.keywords.contains(&kind) {
            reasons.push(format!("{} was not offered", kind.as_str()));
        }
    }
    reasons.dedup();
    reasons
}

fn verb_name(verb: CraftVerb) -> &'static str {
    match verb {
        CraftVerb::DamageTarget => "dealing damage to a target",
        CraftVerb::DamageEnemyHero => "dealing damage to the enemy hero",
        CraftVerb::DamageRandomEnemy => "dealing damage to a random enemy",
        CraftVerb::DamageEachEnemy => "dealing damage to each enemy",
        CraftVerb::HealTarget => "healing a target",
        CraftVerb::HealYourHero => "healing your hero",
        CraftVerb::HealYourSide => "healing your side",
        CraftVerb::Draw => "drawing cards",
        CraftVerb::GainMana => "gaining mana",
        CraftVerb::GainArmor => "gaining Armor",
        CraftVerb::SummonRush => "summoning a Rush Token",
        CraftVerb::SummonFelinor => "summoning a Felinor Token",
        CraftVerb::SummonSheep => "summoning a Sheep Token",
        CraftVerb::BuffTarget => "giving a unit +N/+N",
        CraftVerb::BuffYourUnits => "giving your units +N/+N",
        CraftVerb::GrantKeyword => "granting a keyword",
        CraftVerb::Destroy => "destroying a unit",
        CraftVerb::Bounce => "bouncing a unit",
        CraftVerb::AddRandom => "adding a random card",
        CraftVerb::Discover => "discovering a card",
        CraftVerb::OpponentDiscards => "discarding from the opponent",
        CraftVerb::BuffRandomCard => "Buffing a random card",
        CraftVerb::NerfRandomEnemyCard => "Nerfing a random enemy card",
        CraftVerb::LockRandomZone => "locking a random enemy zone",
    }
}

/// `CardDef.refs` (R279).
pub(super) fn summon_token(verb: CraftVerb) -> Option<&'static str> {
    match verb {
        CraftVerb::SummonRush => Some("core-t-rush"),
        CraftVerb::SummonFelinor => Some("core-t-felinor"),
        CraftVerb::SummonSheep => Some("core-t-sheep"),
        _ => None,
    }
}

fn hat_label(hat: CraftHatKind) -> &'static str {
    match hat {
        CraftHatKind::Cry => "Cry",
        CraftHatKind::Death => "Death",
        CraftHatKind::StartOfTurn => "Start of turn",
        CraftHatKind::EndOfTurn => "End of turn",
        CraftHatKind::WhenCast => "When cast",
        CraftHatKind::OpponentPlaysUnit => "Reveals when your opponent plays a Unit",
        CraftHatKind::OpponentPlaysSpell => "Reveals when your opponent plays a Spell",
        CraftHatKind::OpponentAttacks => "Reveals when your opponent attacks",
        CraftHatKind::Activate => "Activate",
    }
}

// The definition compiler (R882)

/// With their `bK` keys, in hat-then-effect order: the one walk the definition and scripts share.
fn numbered(recipe: &CraftRecipe) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    for (hi, hat) in recipe.hats.iter().enumerate() {
        for (ei, effect) in hat.effects.iter().enumerate() {
            if verb_price(effect.verb).takes_n {
                out.push((hi, ei, format!("b{}", out.len() + 1)));
            }
        }
    }
    out
}

fn key_of(numbered: &[(usize, usize, String)], hi: usize, ei: usize) -> Option<String> {
    numbered
        .iter()
        .find(|(nhi, nei, _)| *nhi == hi && *nei == ei)
        .map(|(_, _, key)| key.clone())
}

/// Armor and Echo are face numbers: Nerf and Buff never move them (R883).
fn keyword_of(block: &CraftKeyword, doubled: bool) -> Keyword {
    match block.kind {
        KeywordKind::Armor => Keyword::Armor {
            n: block
                .n
                .unwrap_or(1)
                .saturating_mul(if doubled { CRAFT_RADIANT_MULTIPLIER } else { 1 }),
        },
        KeywordKind::Taunt => Keyword::Taunt,
        KeywordKind::Rush => Keyword::Rush,
        KeywordKind::Charge => Keyword::Charge,
        KeywordKind::FirstStrike => Keyword::FirstStrike,
        KeywordKind::Poisonous => Keyword::Poisonous,
        KeywordKind::Lifesteal => Keyword::Lifesteal,
        KeywordKind::Reborn => Keyword::Reborn,
        KeywordKind::DivineShield => Keyword::DivineShield,
        KeywordKind::Trample => Keyword::Trample,
        KeywordKind::Cleave => Keyword::Cleave,
        KeywordKind::Pierce => Keyword::Pierce,
        KeywordKind::Deft => Keyword::Deft,
        KeywordKind::Windfury => Keyword::Windfury,
        _ => Keyword::Deft,
    }
}

fn keyword_text(block: &CraftKeyword, doubled: bool) -> String {
    match block.kind {
        KeywordKind::Armor => format!(
            "Armor {}",
            block
                .n
                .unwrap_or(1)
                .saturating_mul(if doubled { CRAFT_RADIANT_MULTIPLIER } else { 1 })
        ),
        kind => kind.as_str().to_string(),
    }
}

/// A Unit with no number beyond its stats gains the cheapest table keyword it lacks when Radiant (R275,
/// R882).
fn face_keywords(recipe: &CraftRecipe, radiant: bool) -> Vec<Keyword> {
    let mut keywords: Vec<Keyword> = recipe
        .keywords
        .iter()
        .map(|block| keyword_of(block, radiant))
        .collect();
    if radiant
        && recipe.type_ == CardType::Unit
        && !recipe
            .keywords
            .iter()
            .any(|block| block.kind == KeywordKind::Armor)
        && !recipe.hats.iter().any(|hat| {
            hat.effects
                .iter()
                .any(|effect| verb_price(effect.verb).takes_n && effect.n.is_some())
        })
    {
        let has = |kind: KeywordKind| recipe.keywords.iter().any(|block| block.kind == kind);
        // `min_by_key` keeps the first of equals: palette order breaks a tie.
        let gained = CRAFT_KEYWORD_PRICES
            .iter()
            .filter(|row| row.kind != KeywordKind::Armor && !has(row.kind))
            .min_by_key(|row| row.points)
            .map(|row| row.kind)
            .unwrap_or(KeywordKind::Armor);
        keywords.push(keyword_of(
            &CraftKeyword {
                kind: gained,
                n: Some(1),
            },
            false,
        ));
    }
    keywords
}

/// Core #5, #6 and #41's style; `{key}` (or `{key|one|many}`) is the number both faces print.
fn effect_sentence(effect: &CraftEffect, key: Option<&str>) -> String {
    let key = key.unwrap_or("b0");
    let typed = effect.card_type.map(|type_| type_.as_str().to_string());
    let of = typed.as_deref().unwrap_or("card");
    match effect.verb {
        CraftVerb::DamageTarget => format!("Deal {{{key}}} damage to a target."),
        CraftVerb::DamageEnemyHero => format!("Deal {{{key}}} damage to the enemy hero."),
        CraftVerb::DamageRandomEnemy => format!("Deal {{{key}}} damage to a random enemy."),
        CraftVerb::DamageEachEnemy => format!("Deal {{{key}}} damage to each enemy."),
        CraftVerb::HealTarget => format!("Heal a target {{{key}}}."),
        CraftVerb::HealYourHero => format!("Heal your hero {{{key}}}."),
        CraftVerb::HealYourSide => format!("Heal your hero and your units {{{key}}}."),
        CraftVerb::Draw => format!("Draw {{{key}|card|cards}}."),
        CraftVerb::GainMana => format!("Gain {{{key}}} mana."),
        CraftVerb::GainArmor => format!("Your hero gains {{{key}}} Armor."),
        CraftVerb::SummonRush => "Summon a Rush Token.".to_string(),
        CraftVerb::SummonFelinor => "Summon a Felinor Token.".to_string(),
        CraftVerb::SummonSheep => "Summon a Sheep Token.".to_string(),
        CraftVerb::BuffTarget => format!("Give a unit +{{{key}}}/+{{{key}}}."),
        CraftVerb::BuffYourUnits => format!("Give your units +{{{key}}}/+{{{key}}}."),
        CraftVerb::GrantKeyword => format!(
            "Give a unit {}.",
            effect
                .keyword
                .map(|kind| kind.as_str().to_string())
                .unwrap_or_default()
        ),
        CraftVerb::Destroy => "Destroy a unit.".to_string(),
        CraftVerb::Bounce => "Bounce a unit.".to_string(),
        CraftVerb::AddRandom => format!("Add a random {of} card to your hand."),
        CraftVerb::Discover => format!("Discover a {of} card."),
        CraftVerb::OpponentDiscards => format!("Your opponent discards {{{key}|card|cards}}."),
        CraftVerb::BuffRandomCard => "Buff a random card of yours.".to_string(),
        CraftVerb::NerfRandomEnemyCard => "Nerf a random enemy card.".to_string(),
        CraftVerb::LockRandomZone => "Lock a random enemy zone.".to_string(),
    }
}

fn hat_sentence(recipe: &CraftRecipe, hi: usize, numbered: &[(usize, usize, String)]) -> String {
    let hat = &recipe.hats[hi];
    let effects: Vec<String> = hat
        .effects
        .iter()
        .enumerate()
        .map(|(ei, effect)| effect_sentence(effect, key_of(numbered, hi, ei).as_deref()))
        .collect();
    let label = match hat.hat {
        CraftHatKind::Cry => "Cry: ",
        CraftHatKind::Death => "Death: ",
        CraftHatKind::StartOfTurn => "Start of turn: ",
        CraftHatKind::EndOfTurn => "End of turn: ",
        CraftHatKind::WhenCast => "",
        CraftHatKind::OpponentPlaysUnit => "Reveals when your opponent plays a Unit: ",
        CraftHatKind::OpponentPlaysSpell => "Reveals when your opponent plays a Spell: ",
        CraftHatKind::OpponentAttacks => "Reveals when your opponent attacks: ",
        CraftHatKind::Activate => "Activate: Tribute this. ",
    };
    format!("{label}{}", effects.join(" "))
}

fn face_text(recipe: &CraftRecipe, radiant: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut keywords: Vec<String> = recipe
        .keywords
        .iter()
        .map(|block| keyword_text(block, radiant))
        .collect();
    if recipe.type_ == CardType::Spell && recipe.echo > 0 {
        keywords.push(format!(
            "Echo {}",
            recipe
                .echo
                .saturating_mul(if radiant { CRAFT_RADIANT_MULTIPLIER } else { 1 })
        ));
    }
    if !keywords.is_empty() {
        lines.push(keywords.join(", "));
    }
    let numbered = numbered(recipe);
    for hi in 0..recipe.hats.len() {
        lines.push(hat_sentence(recipe, hi, &numbered));
    }
    lines.join(" ")
}

/// R882: total, so preview and reducer agree on every recipe (saturating, #4827).
pub fn compile_crafted_def(recipe: &CraftRecipe) -> CardDef {
    if let Some(options) = &recipe.field {
        return super::field_craft::compile_field_def(recipe, options);
    }
    let id = craft_id(recipe);
    let numbered = numbered(recipe);
    let mut refs: Vec<String> = Vec::new();
    for hat in &recipe.hats {
        for effect in &hat.effects {
            if let Some(token) = summon_token(effect.verb)
                && !refs.contains(&token.to_string())
            {
                refs.push(token.to_string());
            }
        }
    }
    let params: Vec<Param> = numbered
        .iter()
        .map(|(hi, ei, key)| {
            let n = recipe.hats[*hi].effects[*ei].n.unwrap_or(1).max(1);
            Param {
                key: key.clone(),
                base: n,
                radiant: n.saturating_mul(CRAFT_RADIANT_MULTIPLIER),
                better: ParamBetter::Up,
                step: None,
                min: Some(1),
                max: None,
                tuned_on: None,
                power: None,
                read: None,
                read_on: None,
            }
        })
        .collect();
    let face = |radiant: bool| {
        let (attack, health) = if recipe.type_ == CardType::Unit {
            let times = if radiant { CRAFT_RADIANT_MULTIPLIER } else { 1 };
            (
                Some(recipe.attack.saturating_mul(times)),
                Some(recipe.health.saturating_mul(times)),
            )
        } else {
            (None, None)
        };
        CardFace {
            type_: None,
            attack,
            health,
            x_stats: None,
            keywords: face_keywords(recipe, radiant),
            text: face_text(recipe, radiant),
            grants: None,
        }
    };
    // R1182000: a Potion is Meditative+ and tagged (as M+ #11 to #13); the rest untagged (R882).
    let (set, tags) = match (recipe.frame, recipe.item) {
        (Some(_), _) => (SetName::MeditativePlus, vec![Tag::Potion]),
        // R7768004: a Vainglorious Item, tagged by kind.
        (None, Some(kind)) => (SetName::Vainglorious, vec![Tag::Item, kind.tag()]),
        (None, None) => (SetName::Meditative, Vec::new()),
    };
    CardDef {
        id: id.clone(),
        index: id,
        name: recipe.name(),
        set,
        type_: recipe.type_,
        tags,
        rarity: Rarity::Mythic,
        printed_rarity: None,
        flavor: None,
        token: false,
        cost: CardCost::Fixed(recipe.cost),
        refs: if refs.is_empty() { None } else { Some(refs) },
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
        base: face(false),
        radiant: face(true),
    }
}

// The script compiler (R882)

#[derive(Clone)]
struct CompiledEffect {
    effect: CraftEffect,
    key: Option<String>,
    target: Option<usize>,
}

/// Damage and heal: any unit or hero; the rest: another unit (R883); a Potion's Activate never itself
/// (R1182000).
fn target_filter(verb: CraftVerb, activation: bool) -> serde_json::Value {
    match verb {
        CraftVerb::DamageTarget | CraftVerb::HealTarget if activation => {
            json!({ "side": "any", "of": ["unit", "hero"], "excludeSelf": true })
        }
        CraftVerb::DamageTarget | CraftVerb::HealTarget => {
            json!({ "side": "any", "of": ["unit", "hero"] })
        }
        _ => json!({ "side": "any", "of": ["unit"], "excludeSelf": true }),
    }
}

fn effect_of(ctx: &mut EffectContext<'_>, compiled: &CompiledEffect) -> Vec<Effect> {
    let effect = &compiled.effect;
    let n = compiled.key.as_deref().map(|key| param(&*ctx, key)).unwrap_or(1);
    let chosen = || json!({ "of": "chosen", "index": compiled.target.unwrap_or(0) });
    match effect.verb {
        CraftVerb::DamageTarget => vec![damage(json_as(json!({ "to": chosen(), "amount": n })))],
        CraftVerb::DamageEnemyHero => {
            vec![damage(json_as(
                json!({ "to": { "of": "enemyHero" }, "amount": n }),
            ))]
        }
        CraftVerb::DamageRandomEnemy => {
            vec![damage_split(json_as(
                json!({ "amount": n, "among": "enemies", "perHit": n }),
            ))]
        }
        CraftVerb::DamageEachEnemy => {
            vec![damage_all(json_as(
                json!({ "amount": n, "heroes": true, "side": "enemy" }),
            ))]
        }
        CraftVerb::HealTarget => vec![heal(json_as(json!({ "target": chosen(), "amount": n })))],
        CraftVerb::HealYourHero => {
            vec![heal(json_as(
                json!({ "target": { "of": "selfHero" }, "amount": n }),
            ))]
        }
        CraftVerb::HealYourSide => {
            let controller = ctx.controller;
            let ids: Vec<String> = active_units_of(ctx.state, controller)
                .iter()
                .map(|card| card.id.clone())
                .collect();
            let mut out = vec![heal(json_as(
                json!({ "target": { "of": "selfHero" }, "amount": n }),
            ))];
            out.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(move |_| ids.clone()),
                each: Arc::new(move |id: &str| {
                    heal(json_as(json!({
                        "target": { "of": "instance", "instanceId": id },
                        "amount": n,
                    })))
                }),
            }));
            out
        }
        CraftVerb::Draw => vec![draw(json_as(json!({ "count": n })))],
        CraftVerb::GainMana => vec![gain_mana(json_as(json!({ "amount": n })))],
        CraftVerb::GainArmor => vec![gain_hero_armor(json_as(json!({ "amount": n })))],
        CraftVerb::SummonRush => {
            vec![summon(json_as(json!({ "defId": "core-t-rush" })))]
        }
        CraftVerb::SummonFelinor => {
            vec![summon(json_as(json!({ "defId": "core-t-felinor" })))]
        }
        CraftVerb::SummonSheep => {
            vec![summon(json_as(json!({ "defId": "core-t-sheep" })))]
        }
        CraftVerb::BuffTarget => vec![buff(json_as(
            json!({ "target": chosen(), "attack": n, "health": n }),
        ))],
        CraftVerb::BuffYourUnits => vec![buff_all_units(json_as(
            json!({ "side": "self", "attack": n, "health": n }),
        ))],
        CraftVerb::GrantKeyword => vec![grant_keyword(GrantKeywordArgs {
            target: TargetSpec::Chosen {
                index: compiled.target,
            },
            // The validator refuses Armor and unpriced kinds (R883).
            keyword: Keyword::of_kind(effect.keyword.unwrap_or(KeywordKind::Taunt), 1),
        })],
        CraftVerb::Destroy => vec![destroy(json_as(json!({ "target": chosen() })))],
        CraftVerb::Bounce => vec![bounce(json_as(json!({ "target": chosen() })))],
        CraftVerb::AddRandom => vec![add_random_from_catalog(json_as(json!({
            "query": { "type": effect.card_type },
            "count": 1,
        })))],
        CraftVerb::Discover => vec![discover_from_catalog(json_as(json!({
            "step": DISCOVER_STEP,
            "query": { "type": effect.card_type },
            "prompt": "Discover a card",
        })))],
        CraftVerb::OpponentDiscards => {
            vec![discard_random(json_as(json!({ "count": n, "player": "enemy" })))]
        }
        CraftVerb::BuffRandomCard => vec![upgrade(json_as(
            json!({ "scope": { "zones": ["hand", "field"] }, "random": 1 }),
        ))],
        CraftVerb::NerfRandomEnemyCard => vec![degrade(json_as(json!({
            "scope": { "side": "enemy", "zones": ["hand", "field"] },
            "random": 1,
        })))],
        CraftVerb::LockRandomZone => {
            vec![lock_random_zone(json_as(json!({ "side": "enemy" })))]
        }
    }
}

/// Adds the pick, as Core #7's does.
const DISCOVER_STEP: &str = "discover";

/// Core #41's shape; attack (R883), never a forced one (R121).
fn reveal_trigger(hat: CraftHatKind, compiled: Vec<CompiledEffect>) -> TriggerDef {
    let (id, on) = match hat {
        CraftHatKind::OpponentPlaysUnit => ("crafted-reveal-unit", vec![GameEventType::CardPlayed]),
        CraftHatKind::OpponentPlaysSpell => ("crafted-reveal-spell", vec![GameEventType::CardPlayed]),
        _ => ("crafted-reveal-attack", vec![GameEventType::AttackDeclared]),
    };
    TriggerDef::new(id, &on, move |ctx, _event| {
        let mut out = Vec::new();
        for one in &compiled {
            out.extend(effect_of(ctx, one));
        }
        out
    })
    .with_when(move |ctx, event| match event {
        GameEvent::CardPlayed { player, .. } => {
            if *player == ctx.controller {
                return false;
            }
            // R783005: the play as it counts.
            let played = crate::query::played_type_of(&*ctx.state, event);
            (hat == CraftHatKind::OpponentPlaysUnit && played == Some(CardType::Unit))
                || (hat == CraftHatKind::OpponentPlaysSpell && played == Some(CardType::Spell))
        }
        // R121: a forced attack is the forcing effect's.
        GameEvent::AttackDeclared {
            attacker_id, forced, ..
        } => {
            !*forced
                && find_instance(ctx.state, attacker_id)
                    .is_some_and(|attacker| attacker.controller == opponent_of(ctx.controller))
        }
        _ => false,
    })
}

/// Both faces share the hooks but Echo, a face number (R883). A Potion's Activate costs the card itself, once
/// per turn, targets in the `activate` action (R1182000, R384).
fn compile_face(recipe: &CraftRecipe, numbered: &[(usize, usize, String)], radiant: bool) -> Script {
    let mut targets: Vec<TargetDecl> = Vec::new();
    let mut activation_targets: Vec<TargetDecl> = Vec::new();
    let mut compiled_hats: Vec<Vec<CompiledEffect>> = Vec::new();
    for (hi, hat) in recipe.hats.iter().enumerate() {
        let activation = hat.hat == CraftHatKind::Activate;
        let mut compiled: Vec<CompiledEffect> = Vec::new();
        for (ei, effect) in hat.effects.iter().enumerate() {
            let target = if verb_price(effect.verb).targeted {
                let decls = if activation {
                    &mut activation_targets
                } else {
                    &mut targets
                };
                let index = decls.len();
                decls.push(TargetDecl::target(1, 1, target_filter(effect.verb, activation)));
                Some(index)
            } else {
                None
            };
            compiled.push(CompiledEffect {
                effect: effect.clone(),
                key: key_of(numbered, hi, ei),
                target,
            });
        }
        compiled_hats.push(compiled);
    }
    let mut cry: Option<Hook> = None;
    let mut death: Option<Hook> = None;
    let mut start_of_turn: Option<Hook> = None;
    let mut end_of_turn: Option<Hook> = None;
    let mut triggers: Vec<TriggerDef> = Vec::new();
    let mut activations: Vec<ActivationDecl> = Vec::new();
    for (hat, compiled) in recipe.hats.iter().map(|hat| hat.hat).zip(compiled_hats) {
        if is_reveal_hat(hat) {
            triggers.push(reveal_trigger(hat, compiled));
            continue;
        }
        let run = move |ctx: &mut EffectContext<'_>| {
            let mut out = Vec::new();
            for one in &compiled {
                out.extend(effect_of(ctx, one));
            }
            out
        };
        match hat {
            CraftHatKind::Cry | CraftHatKind::WhenCast => cry = Some(hook(run)),
            CraftHatKind::Death => death = Some(hook(run)),
            CraftHatKind::StartOfTurn => start_of_turn = Some(hook(run)),
            CraftHatKind::EndOfTurn => end_of_turn = Some(hook(run)),
            CraftHatKind::Activate => activations.push(ActivationDecl {
                id: POTION_ABILITY.to_string(),
                label: POTION_ABILITY_LABEL.to_string(),
                uses: ActivationUses::Count(1),
                cost: Some(ActivationCost {
                    tribute_self: Some(true),
                    ..ActivationCost::default()
                }),
                targets: activation_targets.clone(),
                modes: Vec::new(),
                can_activate: None,
                has: None,
                run: hook(run),
            }),
            _ => {}
        }
    }
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    if recipe.hats.iter().any(|hat| {
        hat.effects
            .iter()
            .any(|effect| effect.verb == CraftVerb::Discover)
    }) {
        resume.insert(
            DISCOVER_STEP,
            hook(|ctx| match chosen_options(ctx).into_iter().next() {
                Some(def_id) => vec![add_to_hand(json_as(json!({ "defId": def_id })))],
                None => vec![],
            }),
        );
    }
    let echo = if recipe.echo > 0 {
        Some(
            recipe
                .echo
                .saturating_mul(if radiant { CRAFT_RADIANT_MULTIPLIER } else { 1 }),
        )
    } else {
        None
    };
    Script {
        cry,
        death,
        start_of_turn,
        end_of_turn,
        triggers,
        resume,
        static_flags: echo.map(|echo| StaticFlags {
            echo: Some(echo),
            ..StaticFlags::default()
        }),
        targets,
        activations,
        ..Script::default()
    }
}

/// Rebuilt from the definition (R882).
pub fn compile_crafted_scripts(recipe: &CraftRecipe) -> CardScripts {
    if let Some(options) = &recipe.field {
        return super::field_craft::compile_field_scripts(recipe, options);
    }
    let numbered = numbered(recipe);
    CardScripts {
        base: compile_face(recipe, &numbered, false),
        radiant: compile_face(recipe, &numbered, true),
    }
}

// The presets (R881)

/// The Unit preset's 2-point keywords.
const UNIT_PRESET_KEYWORDS: &[KeywordKind] = &[
    KeywordKind::Taunt,
    KeywordKind::Rush,
    KeywordKind::FirstStrike,
    KeywordKind::Cleave,
    KeywordKind::Trample,
    KeywordKind::Pierce,
    KeywordKind::Lifesteal,
];

fn price_at(verb: CraftVerb, n: i32) -> i32 {
    effect_points(&CraftEffect {
        verb,
        n: Some(n),
        keyword: None,
        card_type: None,
    })
}

fn fitting_n(verb: CraftVerb, multiplier: i32, budget: i32) -> Option<i32> {
    (1..=CRAFT_MAX_N)
        .rev()
        .find(|n| multiplier * price_at(verb, *n) <= budget)
}

/// At its least, aiming allowed (R883), needing only its number (a granted keyword is the player's pick).
fn fits_alone(verb: CraftVerb, hat: CraftHatKind, budget: i32) -> bool {
    let row = verb_price(verb);
    let aims_ok = !row.targeted || matches!(hat, CraftHatKind::Cry | CraftHatKind::WhenCast);
    let affordable = if row.takes_n {
        fitting_n(verb, hat_price(hat).multiplier, budget).is_some()
    } else {
        hat_price(hat).multiplier * row.points <= budget
    };
    aims_ok && affordable && verb != CraftVerb::GrantKeyword && !CRAFT_RETIRED_VERBS.contains(&verb)
}

fn preset_name(rng: &mut Rng) -> (String, String) {
    let adjective = rng.pick(CRAFT_ADJECTIVES).copied().unwrap_or("Pure").to_string();
    let noun = rng.pick(CRAFT_NOUNS).copied().unwrap_or("Closure").to_string();
    (adjective, noun)
}

fn preset_recipe(
    rng: &mut Rng,
    cost: i32,
    type_: CardType,
    keywords: Vec<CraftKeyword>,
    hats: Vec<CraftHat>,
) -> CraftRecipe {
    let (adjective, noun) = preset_name(rng);
    CraftRecipe {
        cost,
        type_,
        adjective,
        noun,
        attack: 0,
        health: CRAFT_PRESET_BASE_HEALTH,
        keywords,
        echo: 0,
        hats,
        frame: None,
        item: None,
        field: None,
        one_activate: None,
    }
}

/// An offered 2-point keyword if affordable, the rest in stats; a Unit needs no hat.
fn preset_unit(rng: &mut Rng, cost: i32, budget: i32, offer: &CraftOffer) -> CraftRecipe {
    let offered: Vec<KeywordKind> = UNIT_PRESET_KEYWORDS
        .iter()
        .copied()
        .filter(|kind| offer.keywords.contains(kind))
        .collect();
    let keyword = if budget >= CRAFT_PRESET_KEYWORD_MIN_POINTS {
        rng.pick(&offered)
            .copied()
            .map(|kind| CraftKeyword { kind, n: None })
    } else {
        None
    };
    let spent = keyword
        .as_ref()
        .map(|block| keyword_price(block.kind).map(|row| row.points).unwrap_or(0))
        .unwrap_or(0);
    let rest = (budget - spent).max(0);
    let attack = rest / 2;
    let mut recipe = preset_recipe(
        rng,
        cost,
        CardType::Unit,
        keyword.into_iter().collect(),
        Vec::new(),
    );
    recipe.attack = attack;
    recipe.health = CRAFT_PRESET_BASE_HEALTH + rest - attack;
    recipe
}

/// At the largest N that fits.
fn preset_effect(
    rng: &mut Rng,
    cost: i32,
    type_: CardType,
    hats: &[CraftHatKind],
    budget: i32,
    offer: &CraftOffer,
) -> Option<CraftRecipe> {
    let offered_hats: Vec<CraftHatKind> = hats
        .iter()
        .copied()
        .filter(|hat| offer.hats.contains(hat))
        .collect();
    let hat = rng.pick(&offered_hats).copied()?;
    let verbs: Vec<CraftVerb> = offer
        .verbs
        .iter()
        .copied()
        .filter(|verb| fits_alone(*verb, hat, budget))
        .collect();
    let verb = rng.pick(&verbs).copied()?;
    let multiplier = hat_price(hat).multiplier;
    // R883: no `n` on a verb that takes none.
    let n = if verb_price(verb).takes_n {
        fitting_n(verb, multiplier, budget)
    } else {
        None
    };
    Some(preset_recipe(
        rng,
        cost,
        type_,
        Vec::new(),
        vec![CraftHat {
            hat,
            effects: vec![CraftEffect {
                verb,
                n,
                keyword: None,
                card_type: None,
            }],
        }],
    ))
}

/// Unit, Spell, Field Spell and Trap within the mode's budget (R3043000), drawn (R881) from the offer
/// (R1563007); a type it cannot build has none.
pub fn craft_presets(
    rng: &mut Rng,
    mode: Option<CraftMode>,
    cost: i32,
    offer: &CraftOffer,
) -> Vec<CraftRecipe> {
    let cost = cost.clamp(0, most_cost());
    let budget = points_budget(None, mode, cost);
    let mut out = vec![preset_unit(rng, cost, budget, offer)];
    out.extend(preset_effect(
        rng,
        cost,
        CardType::Spell,
        &[CraftHatKind::WhenCast],
        budget,
        offer,
    ));
    out.extend(preset_effect(
        rng,
        cost,
        CardType::FieldSpell,
        &[
            CraftHatKind::StartOfTurn,
            CraftHatKind::EndOfTurn,
            CraftHatKind::Cry,
        ],
        budget,
        offer,
    ));
    out.extend(preset_effect(
        rng,
        cost,
        CardType::Trap,
        &[
            CraftHatKind::OpponentPlaysUnit,
            CraftHatKind::OpponentPlaysSpell,
            CraftHatKind::OpponentAttacks,
        ],
        budget,
        offer,
    ));
    out.truncate(CRAFT_PRESETS);
    out
}

/// R1182000, R1182001, R1563008: up to `CRAFT_PRESETS` Potions, one offered verb each at the largest N that
/// fits; drawn as R881's are.
pub fn craft_potion_presets(rng: &mut Rng, frame: CraftFrame, offer: &CraftOffer) -> Vec<CraftRecipe> {
    let cost = frame_cost(frame);
    let budget = points_budget(Some(frame), None, cost);
    let mut verbs: Vec<CraftVerb> = offer
        .verbs
        .iter()
        .copied()
        .filter(|verb| fits_alone(*verb, CraftHatKind::WhenCast, budget))
        .collect();
    let mut out: Vec<CraftRecipe> = Vec::new();
    while out.len() < CRAFT_PRESETS && !verbs.is_empty() {
        let verb = verbs.remove(rng.int(verbs.len() as i32) as usize);
        let n = if verb_price(verb).takes_n {
            Some(fitting_n(verb, 1, budget).unwrap_or(1))
        } else {
            None
        };
        let (adjective, noun) = preset_name(rng);
        out.push(CraftRecipe {
            cost,
            type_: CardType::Spell,
            adjective,
            noun,
            attack: 0,
            health: CRAFT_PRESET_BASE_HEALTH,
            keywords: Vec::new(),
            echo: 0,
            hats: vec![CraftHat {
                hat: CraftHatKind::WhenCast,
                effects: vec![CraftEffect {
                    verb,
                    n,
                    keyword: None,
                    card_type: None,
                }],
            }],
            frame: Some(frame),
            item: None,
            field: None,
            one_activate: None,
        });
    }
    out
}

/// R7768004: `kind`'s frame in `CRAFT_ITEM_ROWS`.
pub fn item_row(kind: CraftItemKind) -> &'static CraftItemRow {
    CRAFT_ITEM_ROWS
        .iter()
        .find(|row| row.kind == kind)
        .unwrap_or_else(|| panic!("CRAFT_ITEM_ROWS has no {} row", kind.as_str()))
}

/// R7768004 (VG #95): up to `CRAFT_ITEM_OFFERS` Items of `kind` at `cost`, each one hatted effect at the
/// largest N within #17's budget (R3043000), no two alike; drawn as R881's presets are.
pub fn craft_item_offers(rng: &mut Rng, kind: CraftItemKind, cost: i32) -> Vec<CraftRecipe> {
    let row = item_row(kind);
    let cost = cost.clamp(0, most_cost());
    let budget = points_budget(None, None, cost);
    let pairs: Vec<(CraftHatKind, CraftVerb)> = row
        .hats
        .iter()
        .flat_map(|hat| row.verbs.iter().map(move |verb| (*hat, *verb)))
        .filter(|(hat, verb)| fits_alone(*verb, *hat, budget))
        .collect();
    rng.shuffle(&pairs)
        .into_iter()
        .take(CRAFT_ITEM_OFFERS)
        .map(|(hat, verb)| {
            // R883: no `n` on a verb that takes none.
            let n = if verb_price(verb).takes_n {
                fitting_n(verb, hat_price(hat).multiplier, budget)
            } else {
                None
            };
            let mut recipe = preset_recipe(
                rng,
                cost,
                row.type_,
                Vec::new(),
                vec![CraftHat {
                    hat,
                    effects: vec![CraftEffect {
                        verb,
                        n,
                        keyword: None,
                        card_type: None,
                    }],
                }],
            );
            recipe.item = Some(kind);
            recipe
        })
        .collect()
}

/// R1563008: no retired Activate.
fn free_hats() -> Vec<CraftHatKind> {
    CRAFT_HAT_PRICES
        .iter()
        .filter(|row| !row.types.is_empty())
        .map(|row| row.hat)
        .collect()
}

/// In the pool's order.
fn draw_some<T: Copy + PartialEq>(rng: &mut Rng, pool: &[T], count: usize) -> Vec<T> {
    if pool.len() <= count {
        return pool.to_vec();
    }
    let drawn: Vec<T> = rng.shuffle(pool).into_iter().take(count).collect();
    pool.iter().copied().filter(|item| drawn.contains(item)).collect()
}

/// R1563007: `None` for Scratch Pad's; verbs that fit the mode's budget alone (R3043000).
pub fn roll_offer(rng: &mut Rng, mode: Option<CraftMode>, cost: i32) -> Option<CraftOffer> {
    if mode == Some(CraftMode::Scratch) {
        return None;
    }
    let frame = mode.and_then(CraftMode::frame);
    let budget = points_budget(frame, mode, cost);
    let keywords: Vec<KeywordKind> = CRAFT_KEYWORD_PRICES.iter().map(|row| row.kind).collect();
    let hats = match frame {
        Some(_) => vec![CraftHatKind::WhenCast],
        None => free_hats(),
    };
    // Granting a keyword fits when the cheapest does.
    let cheapest_keyword = CRAFT_KEYWORD_PRICES
        .iter()
        .map(|row| row.points + row.per_n)
        .min()
        .unwrap_or(1);
    let verbs: Vec<CraftVerb> = CRAFT_VERB_PRICES
        .iter()
        .map(|row| row.verb)
        .filter(|verb| match verb {
            CraftVerb::GrantKeyword => cheapest_keyword <= budget,
            _ => fits_alone(*verb, CraftHatKind::WhenCast, budget),
        })
        .collect();
    Some(CraftOffer {
        keywords: draw_some(rng, &keywords, CRAFT_OFFER_KEYWORDS),
        hats: draw_some(rng, &hats, CRAFT_OFFER_HATS),
        verbs: draw_some(rng, &verbs, CRAFT_OFFER_VERBS),
    })
}

/// Meditative #17's (R881) within the mode's points (R3043000), or the frame's Potions (R1182000), from the
/// offer (R1563007) or the whole palette (R1182002).
pub fn presets_for(
    rng: &mut Rng,
    mode: Option<CraftMode>,
    cost: i32,
    offer: Option<&CraftOffer>,
) -> Vec<CraftRecipe> {
    let whole = whole_palette();
    let offer = offer.unwrap_or(&whole);
    match mode.and_then(CraftMode::frame) {
        Some(frame) => craft_potion_presets(rng, frame, offer),
        None => craft_presets(rng, mode, cost, offer),
    }
}

/// What Scratch Pad's canvas holds.
pub fn whole_palette() -> CraftOffer {
    CraftOffer {
        keywords: CRAFT_KEYWORD_PRICES.iter().map(|row| row.kind).collect(),
        hats: free_hats(),
        verbs: CRAFT_VERB_PRICES
            .iter()
            .map(|row| row.verb)
            .filter(|verb| !CRAFT_RETIRED_VERBS.contains(verb))
            .collect(),
    }
}

// The preview (R880)

/// The engine's verdict, budgets (R3043000) and card, so the client decides nothing (rule 7).
pub fn craft_preview(recipe: &CraftRecipe, cost: i32, mode: Option<CraftMode>) -> CraftPreview {
    CraftPreview {
        valid: validate_recipe(recipe, cost, mode).is_ok(),
        reasons: validate_recipe(recipe, cost, mode).err().unwrap_or_default(),
        points: recipe_points(recipe),
        points_budget: points_budget(recipe.frame, mode, cost),
        loc: recipe_loc(recipe),
        loc_budget: CRAFT_LOC_BUDGET,
        def: compile_crafted_def(recipe),
    }
}

/// R1563007: judged by `validate_answer`, as the reducer judges.
pub fn craft_preview_for(
    recipe: &CraftRecipe,
    cost: i32,
    mode: Option<CraftMode>,
    offer: Option<&CraftOffer>,
) -> CraftPreview {
    let verdict = validate_answer(recipe, cost, mode, offer);
    CraftPreview {
        valid: verdict.is_ok(),
        reasons: verdict.err().unwrap_or_default(),
        ..craft_preview(recipe, cost, mode)
    }
}
