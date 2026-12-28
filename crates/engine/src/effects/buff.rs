//! Permanent stat buffs and keyword grants: §10.4's layer 4, stored on the instance (§10.4 sums them),
//! dropped by R78 off the field.
//!
//! B5 E38: one on a card in hand or deck rides it onto the field (skipping R78's reset; R243 shows the
//! owner), gone in a graveyard or exile (R215). Writes go by id, as resolvers hand back copies.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::config::{RANDOM_KEYWORD_POOL, SELF_ECHO_GAIN_CAP, SKIRMISH_KEYWORD_POOL};
use crate::damage::DamageTarget;
use crate::effects::card_scope::{CardScope, Readers, cards_in_card_scope};
use crate::effects::radiant::RadiantTarget;
use crate::effects::targets::{PlayerSpec, TargetSpec, instance_by_id_or_spec, player_of, resolve_target};
use crate::layers::unit_view;
use crate::params::param;
use crate::script::{Effect, EffectContext, HookArgs};
use crate::state::{CardInstance, GameState, Grant, find_instance, find_instance_mut};
use crate::wire::{GameEvent, Keyword, KeywordKind, PlayerId, ZoneName, has_keyword};
use crate::zones::active_units_of;

/// A stat change in attack, max health, or both (#4, #43, #63).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BuffAmount {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<i32>,
}

/// R21's pool, unnumbered keywords (R1025000; R1615000).
const POOL_KEYWORDS: &[(&str, Keyword)] = &[
    ("Taunt", Keyword::Taunt),
    ("Flying", Keyword::Flying),
    ("Ranged", Keyword::Ranged),
    ("Rush", Keyword::Rush),
    ("First Strike", Keyword::FirstStrike),
    ("Poisonous", Keyword::Poisonous),
    ("Lifesteal", Keyword::Lifesteal),
    ("Reborn", Keyword::Reborn),
    ("Divine Shield", Keyword::DivineShield),
    ("Trample", Keyword::Trample),
    ("Cleave", Keyword::Cleave),
    ("Pierce", Keyword::Pierce),
    ("Windfury", Keyword::Windfury),
    ("Deft", Keyword::Deft),
    // S01 (R3551004): the fifteenth entry.
    ("Frenzy", Keyword::Frenzy),
];

fn pool_of(entries: &[&str]) -> Vec<Keyword> {
    entries
        .iter()
        .map(|entry| match POOL_KEYWORDS.iter().find(|(key, _)| key == entry) {
            Some((_, keyword)) => keyword.clone(),
            None => panic!("pool entry \"{entry}\" has no keyword (R21)"),
        })
        .collect()
}

/// R21's pool in order, which random keywords draw from (B3.4 too).
pub fn random_pool_keywords() -> Vec<Keyword> {
    pool_of(RANDOM_KEYWORD_POOL)
}

/// R9968000: the pool of a skirmish and of the shops around it.
pub fn skirmish_pool_keywords() -> Vec<Keyword> {
    pool_of(SKIRMISH_KEYWORD_POOL)
}

/// The pool of `state`'s game.
pub fn random_pool_in(state: &GameState) -> Vec<Keyword> {
    if crate::skirmish::is_skirmish(state) {
        skirmish_pool_keywords()
    } else {
        random_pool_keywords()
    }
}

fn amount_of(attack: Option<i32>, health: Option<i32>) -> BuffAmount {
    BuffAmount { attack, health }
}

/// R7619002: how many times a stat gain lands on `unit`: once, or on a card in a hand one more time for
/// each extra run of the strongest hand-buff multiplier acting on that hand's side (R820).
fn hand_buff_times(state: &GameState, unit: &CardInstance) -> i32 {
    let zone = find_instance(state, &unit.id).map_or(&unit.zone, |live| &live.zone);
    match zone {
        crate::wire::Zone::Hand { player } => {
            1 + crate::multipliers::extra_runs(state, *player, crate::multipliers::Multiplied::HandBuffs)
                .max(0)
        }
        _ => 1,
    }
}

/// A layer-4 buff; `report` false is R440's silent change. R5113000: Immutable refuses others' buffs.
/// R7619002: a gain (never a loss) on a card in a hand is multiplied by `hand_buff_times`.
fn apply_buff(ctx: &mut EffectContext<'_>, unit: &CardInstance, amount: &BuffAmount, report: bool) {
    let times = hand_buff_times(ctx.sink.state, unit);
    let gained = |n: i32| if n > 0 { n.saturating_mul(times) } else { n };
    let attack = gained(amount.attack.unwrap_or(0));
    let health = gained(amount.health.unwrap_or(0));
    if (attack == 0 && health == 0) || crate::restrictions::immutable_keeps_off(ctx, unit) {
        return;
    }
    if let Some(live) = find_instance_mut(ctx.sink.state, &unit.id) {
        live.buffs.attack += attack;
        live.buffs.health += health;
    }
    // Totals come from `unitView`.
    if report {
        ctx.sink.events.push(GameEvent::Buffed {
            instance_id: unit.id.clone(),
            attack,
            health,
        });
    }
}

/// R7767009: `apply_buff` unreported (R440), for a growth in a hand (`hand_growth.rs`).
pub(crate) fn buff_silently(ctx: &mut EffectContext<'_>, unit: &CardInstance, attack: i32, health: i32) {
    apply_buff(ctx, unit, &amount_of(Some(attack), Some(health)), false);
}

/// `buff`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BuffArgs {
    pub target: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<i32>,
}

/// "+X/+Y" on one unit, a layer-4 buff (§10.4).
pub fn buff(args: BuffArgs) -> Effect {
    Effect::new("buff", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        apply_buff(ctx, &instance, &amount_of(args.attack, args.health), true);
    })
}

/// `buffAllUnits`' side.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum BuffAllSide {
    One(PlayerSpec),
    Both(BuffAllBoth),
}

/// The literal "both".
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum BuffAllBoth {
    #[serde(rename = "both")]
    Both,
}

/// `buffAllUnits`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BuffAllUnitsArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<BuffAllSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<i32>,
}

/// #43's "+X/+Y to every unit you control", in lane order; a Spell's skips Spell-immune Units (R4453000).
pub fn buff_all_units(args: BuffAllUnitsArgs) -> Effect {
    Effect::new("buffAllUnits", move |ctx| {
        let players: Vec<PlayerId> = match args.side {
            Some(BuffAllSide::Both(_)) => {
                vec![
                    player_of(ctx, PlayerSpec::SelfSide),
                    player_of(ctx, PlayerSpec::Enemy),
                ]
            }
            Some(BuffAllSide::One(side)) => vec![player_of(ctx, side)],
            None => vec![player_of(ctx, PlayerSpec::SelfSide)],
        };
        let amount = amount_of(args.attack, args.health);
        for player in players {
            let units: Vec<CardInstance> = active_units_of(ctx.sink.state, player)
                .into_iter()
                .cloned()
                .collect();
            for unit in &units {
                // R4453000: skip a Unit Immune to Spells (§6.1).
                if crate::restrictions::unaffected_by(ctx, unit) {
                    continue;
                }
                apply_buff(ctx, unit, &amount, true);
            }
        }
    })
}

/// R21, §10.4: the grant itself, on one instance.
pub(crate) fn grant_onto(unit: &mut CardInstance, keyword: &Keyword) {
    if keyword.kind() == KeywordKind::DivineShield {
        unit.divine_shield_spent = None;
    }
    if keyword.kind() == KeywordKind::Reborn {
        unit.reborn_spent = None;
    }

    // R5236020, R5359004: Unlucky and Durability sum like Lucky.
    let stacks = crate::tuning::sums_across_sources(keyword.kind());
    let already = unit.granted_keywords.iter().any(|k| k.kind() == keyword.kind());
    if stacks || !already {
        unit.granted_keywords.push(keyword.clone());
    }
}

/// Add a keyword to `grantedKeywords` (§10.4), a set but for Armor, Lucky, Unlucky and Durability, which sum
/// (§6.1, R5236020, R5359004); a spent Divine Shield or Reborn returns. R2280001: Animated on a backrow card
/// with stats animates at the next check. R5113000: Immutable refuses others' grants.
fn grant_to(ctx: &mut EffectContext<'_>, unit: &mut CardInstance, keyword: &Keyword, report: bool) {
    if !crate::restrictions::immutable_keeps_off(ctx, unit) {
        land_grant(ctx, unit, keyword, report);
    }
}

/// After Immutable lets it through (R5113000). R9944000: one the game has no card with lands nowhere.
fn land_grant(ctx: &mut EffectContext<'_>, unit: &mut CardInstance, keyword: &Keyword, report: bool) {
    if crate::skirmish::lacks(ctx.sink.state, keyword.kind()) {
        return;
    }
    let animated = keyword.kind() == KeywordKind::Animated;
    let was = animated && crate::animated::ready_to_animate(ctx.sink.state, &unit.id);
    match find_instance_mut(ctx.sink.state, &unit.id) {
        Some(live) => {
            grant_onto(live, keyword);
            // R6554000: a given Lucky or Unlucky cancels the other at once.
            crate::luck::settle(ctx.sink.state, &unit.id);
            if let Some(live) = find_instance(ctx.sink.state, &unit.id) {
                *unit = live.clone();
            }
        }
        None => {
            grant_onto(unit, keyword);
            crate::luck::settle_instance(ctx.sink.state, unit);
        }
    }
    if animated {
        crate::animated::owe_animation(ctx.sink.state, &unit.id, was);
    }

    if report {
        ctx.sink.events.push(GameEvent::KeywordGranted {
            instance_id: unit.id.clone(),
            keyword: keyword.clone(),
            lost: None,
        });
    }
}

/// `grantKeyword`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantKeywordArgs {
    pub target: TargetSpec,
    pub keyword: Keyword,
}

pub fn grant_keyword(args: GrantKeywordArgs) -> Effect {
    Effect::new("grantKeyword", move |ctx| grant_keyword_on(ctx, &args, true))
}

/// R5113000: `grant_keyword` as a summon's rider, which Immutable lets through.
pub(crate) fn grant_arriving_keyword(args: GrantKeywordArgs) -> Effect {
    Effect::new("grantKeyword", move |ctx| grant_keyword_on(ctx, &args, false))
}

/// `grantKeyword`'s body; no Immutable refusal on arrival (R5113000).
fn grant_keyword_on(ctx: &mut EffectContext<'_>, args: &GrantKeywordArgs, refused_by_immutable: bool) {
    let Some(DamageTarget::Unit { mut instance }) = resolve_target(ctx, &args.target) else {
        return;
    };
    if refused_by_immutable && crate::restrictions::immutable_keeps_off(ctx, &instance) {
        return;
    }
    land_grant(ctx, &mut instance, &args.keyword, true);
}

/// A keyword given to a card already returned to a hand by the same effect list.
pub(crate) fn grant_in_hand(ctx: &mut EffectContext<'_>, id: &str, keyword: &Keyword) {
    if let Some(mut held) = find_instance(ctx.sink.state, id).cloned() {
        land_grant(ctx, &mut held, keyword, true);
    }
}

/// `grantKeywords`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantKeywordsArgs {
    pub target: TargetSpec,
    pub keywords: Vec<Keyword>,
}

/// R5113001 (S+ #46): `keywords` to one card in order, target and Immutable read once first, so giving
/// Immutable or Immune to Spells still gives the rest (R3547002).
pub fn grant_keywords(args: GrantKeywordsArgs) -> Effect {
    Effect::new("grantKeywords", move |ctx| {
        let Some(DamageTarget::Unit { mut instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        if crate::restrictions::immutable_keeps_off(ctx, &instance) {
            return;
        }
        for keyword in &args.keywords {
            land_grant(ctx, &mut instance, keyword, true);
        }
    })
}

/// R1870002: Echo repeats a resolving card gave itself (`gain_echo`); R215's reset clears them.
pub const ECHO_GAINED_KEY: &str = "echoGained";

/// `gainEcho`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainEchoArgs {
    /// Repeats gained (1 for Stinkyscape #4.2).
    pub amount: i32,
}

/// R1870002 (Stinkyscape #4.2): `amount` more Echo repeats for the resolving card (§6.2, via
/// `state.echoQueue`), at most `SELF_ECHO_GAIN_CAP` a play.
pub fn gain_echo(args: GainEchoArgs) -> Effect {
    Effect::new("gainEcho", move |ctx| {
        let Some(card) = ctx.live_self().cloned() else {
            return;
        };
        if card.zone.z() != ZoneName::Resolving {
            return;
        }
        let gained = card
            .memory
            .get(ECHO_GAINED_KEY)
            .and_then(serde_json::Value::as_i64)
            .map_or(0, |gained| gained as i32);
        let amount = args.amount.min(SELF_ECHO_GAIN_CAP - gained);
        if amount <= 0 {
            return;
        }
        let controller = ctx.controller;
        crate::echo::add_echo_repeats(&mut ctx.sink, &card, controller, amount);
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            live.memory.insert(
                ECHO_GAINED_KEY.to_string(),
                serde_json::Value::from(gained + amount),
            );
        }
    })
}

/// `grantAbility`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantAbilityArgs {
    #[serde(flatten)]
    pub target: RadiantTarget,
    pub grant: String,
    #[serde(default)]
    pub radiant: bool,
    #[serde(default)]
    pub params: IndexMap<String, i32>,
    /// R5237006: when it runs; absent, as the card dies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<crate::state::GrantOn>,
}

/// ME-GRANT (MD-D13): grant a field card a Death ability, data on the instance, the hook registered by the
/// granter's `Script.grants`, run after its own Death. R5237006: `on: EndOfTurn` makes it End of turn (FvH
/// #79). R5653000: another card's grant passes an Immutable card by, as a granted keyword does; its own
/// lands (R23).
pub fn grant_ability(args: GrantAbilityArgs) -> Effect {
    Effect::new("grantAbility", move |ctx| {
        // R174: by id at its stay, else the first chosen (as `setRadiant`).
        let card = instance_by_id_or_spec(
            ctx,
            args.target.instance_id.as_deref(),
            args.target.target.as_ref(),
        );
        let Some(card) = card else {
            return;
        };
        if card.zone.z() != ZoneName::Field {
            return;
        }
        // R5653000: Immutable refuses another card's grant.
        if crate::restrictions::immutable_keeps_off(ctx, &card) {
            return;
        }
        let Some(live) = find_instance_mut(ctx.state, &card.id) else {
            return;
        };
        let grant = Grant {
            grant: args.grant.clone(),
            radiant: args.radiant,
            params: args.params.clone(),
            // R5237006: Death is written absent, as before.
            on: args.on.filter(|on| *on != crate::state::GrantOn::Death),
        };
        let grants = live.grants.get_or_insert_with(Vec::new);
        if !grants.contains(&grant) {
            grants.push(grant);
        }
    })
}

/// Pool keywords this unit holds from no source (§10.4, R21).
fn pool_candidates(ctx: &EffectContext<'_>, unit: &CardInstance) -> Vec<Keyword> {
    let held = unit_view(ctx.sink.state, unit).keywords;
    candidates_beside(random_pool_in(ctx.sink.state), &held)
}

/// R21, R781004: the combat keywords of `pool` that `held` leaves open: none held, no Taunt beside Indestructible (R347).
pub fn candidates_beside(pool: Vec<Keyword>, held: &[Keyword]) -> Vec<Keyword> {
    let indestructible = has_keyword(held, KeywordKind::Indestructible);
    pool.into_iter()
        .filter(|keyword| !has_keyword(held, keyword.kind()))
        .filter(|keyword| !(indestructible && keyword.kind() == KeywordKind::Taunt))
        .collect()
}

/// R781004: `draw_combat_keywords`' default memory key (§10.1).
pub const COMBAT_KEYWORDS_KEY: &str = "combatKeywords";

/// `drawCombatKeywords`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DrawCombatKeywordsArgs {
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// R781004 (Meditative #65): §10.4 takes no rng, so `count` different pool keywords (R21,
/// `candidates_beside`) are drawn once at an event into `memory` for `conditionalKeywords` (R78 clears them).
pub fn draw_combat_keywords(args: DrawCombatKeywordsArgs) -> Effect {
    Effect::new("drawCombatKeywords", move |ctx| {
        let key = args
            .key
            .clone()
            .unwrap_or_else(|| COMBAT_KEYWORDS_KEY.to_string());
        let Some(me) = ctx.live_self().cloned() else {
            return;
        };
        if me.zone.z() != ZoneName::Field || me.memory.contains_key(&key) {
            return;
        }
        let mut held = unit_view(ctx.sink.state, &me).keywords;
        let mut drawn: Vec<Keyword> = Vec::new();
        for _ in 0..args.count.max(0) {
            let candidates = candidates_beside(random_pool_in(ctx.sink.state), &held);
            let Some(keyword) = ctx.sink.rng.pick(&candidates).cloned() else {
                break;
            };
            held.push(keyword.clone());
            drawn.push(keyword);
        }
        if let Some(live) = find_instance_mut(ctx.sink.state, &me.id) {
            live.memory.insert(
                key,
                serde_json::to_value(&drawn).unwrap_or(serde_json::Value::Null),
            );
        }
    })
}

/// R781004: the kept keywords, read back defensively (JSON).
pub fn drawn_combat_keywords(card: &CardInstance, key: Option<&str>) -> Vec<Keyword> {
    card.memory
        .get(key.unwrap_or(COMBAT_KEYWORDS_KEY))
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

/// R3778000: what blocks a new draw: the card's keywords and all of `kept`.
fn held_beside(state: &GameState, card: &CardInstance, kept: &[Keyword]) -> Vec<Keyword> {
    let mut held = unit_view(state, card).keywords;
    held.extend(kept.iter().cloned());
    held
}

/// R3778000: top `card`'s field list `key` up to `count`: the list is never shortened in a stay, so only the
/// excess is drawn, appended, by R781004's rules (R21's pool via `candidates_beside`, every one left when
/// fewer remain). With no list yet, the arrival draw.
fn top_up_onto(ctx: &mut EffectContext<'_>, card: &CardInstance, count: i32, key: &str) {
    let mut kept = drawn_combat_keywords(card, Some(key));
    let want = usize::try_from(count).unwrap_or(0);
    if kept.len() >= want && card.memory.contains_key(key) {
        return;
    }
    let mut held = held_beside(ctx.sink.state, card, &kept);
    while kept.len() < want {
        let candidates = candidates_beside(random_pool_in(ctx.sink.state), &held);
        let Some(keyword) = ctx.sink.rng.pick(&candidates).cloned() else {
            break;
        };
        held.push(keyword.clone());
        kept.push(keyword);
    }
    if let Some(live) = find_instance_mut(ctx.sink.state, &card.id) {
        live.memory.insert(
            key.to_string(),
            serde_json::to_value(&kept).unwrap_or(serde_json::Value::Null),
        );
    }
}

/// R3778000: for an Aura following its number, the running card's list topped up to `count` (arrival and
/// fusion draw).
pub fn top_up_combat_keywords(args: DrawCombatKeywordsArgs) -> Effect {
    Effect::new("topUpCombatKeywords", move |ctx| {
        let key = args.key.as_deref().unwrap_or(COMBAT_KEYWORDS_KEY);
        let Some(me) = ctx.live_self().cloned() else {
            return;
        };
        if me.zone.z() == ZoneName::Field {
            top_up_onto(ctx, &me, args.count, key);
        }
    })
}

/// R3778000: "Has {number} random combat keywords": the list's first as many as the number reads (R386), so a
/// lower number hides the newest. Draws nothing (§10.4).
pub fn aura_combat_keywords(args: &HookArgs<'_>, number: &str, key: Option<&str>) -> Vec<Keyword> {
    let shown = usize::try_from(param(args, number)).unwrap_or(0);
    drawn_combat_keywords(args.self_, key)
        .into_iter()
        .take(shown)
        .collect()
}

/// R3778000: after a verb raises a field card's declared number, a card following it
/// (`Script::combat_keywords_follow`) draws the excess over its list; with no list yet its arrival (or fusion
/// or copy, R4839000) draw is still to come.
pub(crate) fn follow_combat_keywords(ctx: &mut EffectContext<'_>, card_id: &str) {
    if find_instance(ctx.sink.state, card_id)
        .is_some_and(|card| card.memory.contains_key(COMBAT_KEYWORDS_KEY))
    {
        top_up_to_number(ctx, card_id);
    }
}

/// R3778000, R4839000: top `card_id`'s list up to the number its text follows (`top_up_onto`); off the field
/// or following none, nothing. Also for `copy_unit_text`'s copier.
pub(crate) fn top_up_to_number(ctx: &mut EffectContext<'_>, card_id: &str) {
    let Some(card) = find_instance(ctx.sink.state, card_id).cloned() else {
        return;
    };
    if card.zone.z() != ZoneName::Field {
        return;
    }
    let Some(number) = crate::scripts::script_of(ctx.sink.state, &card).combat_keywords_follow else {
        return;
    };
    let count = param(
        &HookArgs {
            state: &*ctx.sink.state,
            self_: &card,
            radiant: card.radiant,
        },
        number,
    );
    top_up_onto(ctx, &card, count, COMBAT_KEYWORDS_KEY);
}

/// `grantRandomKeywords`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantRandomKeywordsArgs {
    pub target: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
}

/// R21: #63's and #80's random keywords, none held. R5113000: none, and no draw, for Immutable (R129).
pub fn grant_random_keywords(args: GrantRandomKeywordsArgs) -> Effect {
    Effect::new("grantRandomKeywords", move |ctx| {
        grant_random_on(ctx, &args, true)
    })
}

/// R5113000: `grant_random_keywords` as a summon's roll, which Immutable lets through.
pub(crate) fn grant_arriving_random_keywords(args: GrantRandomKeywordsArgs) -> Effect {
    Effect::new("grantRandomKeywords", move |ctx| {
        grant_random_on(ctx, &args, false)
    })
}

/// `grantRandomKeywords`' body; no Immutable refusal on arrival (R5113000).
fn grant_random_on(ctx: &mut EffectContext<'_>, args: &GrantRandomKeywordsArgs, refused_by_immutable: bool) {
    let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
        return;
    };
    if refused_by_immutable && crate::restrictions::immutable_keeps_off(ctx, &instance) {
        return;
    }
    let mut unit = find_instance(ctx.sink.state, &instance.id)
        .cloned()
        .unwrap_or(instance);
    let count = args.count.unwrap_or(1).max(0);

    for _ in 0..count {
        // Recomputed per draw, so the last grant leaves the pool.
        let candidates = pool_candidates(ctx, &unit);
        if candidates.is_empty() {
            return;
        }
        let Some(keyword) = ctx.sink.rng.pick(&candidates).cloned() else {
            return;
        };
        land_grant(ctx, &mut unit, &keyword, true);
    }
}

/// `buffCards`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BuffCardsArgs {
    pub scope: CardScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<i32>,
}

/// B5 E38: "+X/+Y" to every card a card scope reaches (Classic+ #40); silent in a pile someone may not read,
/// lest `buffed` count the filters' passes (R440, R243).
pub fn buff_cards(args: BuffCardsArgs) -> Effect {
    Effect::new("buffCards", move |ctx| {
        let amount = amount_of(args.attack, args.health);
        let scoped = cards_in_card_scope(ctx, &args.scope, None);
        for entry in &scoped {
            apply_buff(ctx, &entry.card, &amount, entry.readers == Readers::Everyone);
        }
    })
}

/// `grantKeywordCards`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantKeywordCardsArgs {
    pub scope: CardScope,
    pub keyword: Keyword,
}

/// B5 E38: grant `keyword` as `buffCards` gives stats (Classic+ #77, R440).
pub fn grant_keyword_cards(args: GrantKeywordCardsArgs) -> Effect {
    Effect::new("grantKeywordCards", move |ctx| {
        let scoped = cards_in_card_scope(ctx, &args.scope, None);
        for entry in scoped {
            let mut card = entry.card.clone();
            grant_to(ctx, &mut card, &args.keyword, entry.readers == Readers::Everyone);
        }
    })
}
