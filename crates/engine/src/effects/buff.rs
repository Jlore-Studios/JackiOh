//! Permanent stat buffs and keyword grants: layer 4 of §10.4, under layer 5's auras, so stored on the
//! instance; §10.4 computes the totals, so nothing here writes a stat. R78 drops both as the card
//! leaves the field.
//!
//! B5 E38: a buff or grant may land on a card in a hand or a deck too and ride it onto the field, as a
//! draw, a play and a Recruit skip R78's reset (R243 shows it to the hand's owner); it goes as the card
//! reaches a graveyard or an exile pile from there (R215). The resolvers hand back copies, so every
//! write goes through `state::find_instance_mut` by id.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::config::{RANDOM_KEYWORD_POOL, SELF_ECHO_GAIN_CAP};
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

/// A stat change in attack, max health, or both (#4 Gary, #43 Friend of Felinors, #63).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BuffAmount {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<i32>,
}

/// R21's pool, as text in config; each entry an unnumbered keyword (R1025000; #1615, R1615000).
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
    // S01 (R3551004): Frenzy joins the pool as its fifteenth entry.
    ("Frenzy", Keyword::Frenzy),
];

/// R21's pool as keywords, in the pool's order: what a random keyword is drawn from (B3.4's Upgrade too).
pub fn random_pool_keywords() -> Vec<Keyword> {
    RANDOM_KEYWORD_POOL
        .iter()
        .map(|entry| match POOL_KEYWORDS.iter().find(|(key, _)| key == entry) {
            Some((_, keyword)) => keyword.clone(),
            None => panic!("RANDOM_KEYWORD_POOL entry \"{entry}\" has no keyword (R21)"),
        })
        .collect()
}

fn amount_of(attack: Option<i32>, health: Option<i32>) -> BuffAmount {
    BuffAmount { attack, health }
}

/// A layer-4 buff on one card. `report` false leaves out the `buffed` event: R440's silent change to a
/// card of a hidden pile a scope reached (`buffCards`). R5113000: another card's buff or debuff passes
/// an Immutable card by.
fn apply_buff(ctx: &mut EffectContext<'_>, unit: &CardInstance, amount: &BuffAmount, report: bool) {
    let attack = amount.attack.unwrap_or(0);
    let health = amount.health.unwrap_or(0);
    if (attack == 0 && health == 0) || crate::restrictions::immutable_keeps_off(ctx, unit) {
        return;
    }
    if let Some(live) = find_instance_mut(ctx.sink.state, &unit.id) {
        live.buffs.attack += attack;
        live.buffs.health += health;
    }
    // The event carries this buff's change; totals are read through `unitView`.
    if report {
        ctx.sink.events.push(GameEvent::Buffed {
            instance_id: unit.id.clone(),
            attack,
            health,
        });
    }
}

/// `buff`'s argument: `{ target } & BuffAmount`.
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

/// "+X/+Y" on one unit: a permanent layer-4 buff (§10.4).
pub fn buff(args: BuffArgs) -> Effect {
    Effect::new("buff", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        apply_buff(ctx, &instance, &amount_of(args.attack, args.health), true);
    })
}

/// `buffAllUnits`' side: a `PlayerSpec`, or "both".
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum BuffAllSide {
    One(PlayerSpec),
    Both(BuffAllBoth),
}

/// The literal "both" of `buffAllUnits`' side.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum BuffAllBoth {
    #[serde(rename = "both")]
    Both,
}

/// `buffAllUnits`' argument: `{ side?: PlayerSpec | "both" } & BuffAmount`.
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

/// "+X/+Y to every unit you control" (#43), in lane order, one `buffed` event each; a Spell's passes a
/// Unit Immune to Spells by (R4453000).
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
                // R4453000: a Spell's "every Unit" passes a Unit Immune to Spells by (§6.1).
                if crate::restrictions::unaffected_by(ctx, unit) {
                    continue;
                }
                apply_buff(ctx, unit, &amount, true);
            }
        }
    })
}

/// R21, §10.4: the grant itself, on one instance, by the rules `grant_to` states.
pub(crate) fn grant_onto(unit: &mut CardInstance, keyword: &Keyword) {
    if keyword.kind() == KeywordKind::DivineShield {
        unit.divine_shield_spent = None;
    }
    if keyword.kind() == KeywordKind::Reborn {
        unit.reborn_spent = None;
    }

    // R5236020: Unlucky sums across its grants as Lucky does; R5359004: so does Durability.
    let stacks = crate::tuning::sums_across_sources(keyword.kind());
    let already = unit.granted_keywords.iter().any(|k| k.kind() == keyword.kind());
    if stacks || !already {
        unit.granted_keywords.push(keyword.clone());
    }
}

/// Add a keyword to `grantedKeywords` (§10.4): a set, except that Armor, Lucky, Unlucky and Durability sum
/// across sources (§6.1, R5236020, R5359004); a spent Divine Shield or used Reborn comes back. The grant lands on the live card and `unit`
/// is brought up to date from it (a card in no pile: the copy). R2280001: an Animated granted to a
/// backrow card with stats that first gives it both owes it its animation at the next state check.
/// R5113000: another card's grant passes an Immutable card by.
fn grant_to(ctx: &mut EffectContext<'_>, unit: &mut CardInstance, keyword: &Keyword, report: bool) {
    if !crate::restrictions::immutable_keeps_off(ctx, unit) {
        land_grant(ctx, unit, keyword, report);
    }
}

/// `grant_to`'s grant once Immutable has let it through (R5113000).
fn land_grant(ctx: &mut EffectContext<'_>, unit: &mut CardInstance, keyword: &Keyword, report: bool) {
    let animated = keyword.kind() == KeywordKind::Animated;
    let was = animated && crate::animated::ready_to_animate(ctx.sink.state, &unit.id);
    match find_instance_mut(ctx.sink.state, &unit.id) {
        Some(live) => {
            grant_onto(live, keyword);
            *unit = live.clone();
        }
        None => grant_onto(unit, keyword),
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

/// R5113000: `grant_keyword` as a summon's `keywords` rider gives it to the fresh card it brings: how
/// the card arrives, which Immutable lets through.
pub(crate) fn grant_arriving_keyword(args: GrantKeywordArgs) -> Effect {
    Effect::new("grantKeyword", move |ctx| grant_keyword_on(ctx, &args, false))
}

/// `grantKeyword`'s body: `refused_by_immutable` false for a card's arrival (R5113000).
fn grant_keyword_on(ctx: &mut EffectContext<'_>, args: &GrantKeywordArgs, refused_by_immutable: bool) {
    let Some(DamageTarget::Unit { mut instance }) = resolve_target(ctx, &args.target) else {
        return;
    };
    if refused_by_immutable && crate::restrictions::immutable_keeps_off(ctx, &instance) {
        return;
    }
    land_grant(ctx, &mut instance, &args.keyword, true);
}

/// `grantKeywords`' argument: one card and the keywords it is given together.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantKeywordsArgs {
    pub target: TargetSpec,
    pub keywords: Vec<Keyword>,
}

/// R5113001 (S+ #46 Phase Fabric): `keywords` given to one card together, in order, each as
/// `grantKeyword` gives it: the target is resolved and Immutable read once, before the first lands, so a
/// list that gives Immutable or Immune to Spells still gives the rest beside it (R3547002).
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

/// R1870002: the Echo repeats a resolving card has given itself in this play (`gain_echo`), in its
/// `memory`, which R215's reset clears as it lands from the resolving zone.
pub const ECHO_GAINED_KEY: &str = "echoGained";

/// `gainEcho`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainEchoArgs {
    /// The repeats it gains: 1 for Stinkyscape #4.2 KY's Last Exam's "this gains Echo +1".
    pub amount: i32,
}

/// R1870002 (Stinkyscape #4.2 KY's Last Exam): the resolving card is owed `amount` more Echo repeats
/// (§6.2, on `state.echoQueue` as Core #79 Twinspell's grant is), at most `SELF_ECHO_GAIN_CAP` a play.
/// A card no longer resolving (its own list put it back in a hand) gains nothing.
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

/// `grantAbility`'s argument: the card, the grant `<defId>#<key>`, the face it was granted on, and
/// the numbers it was granted with.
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
    /// R5237006: when the granted ability runs; absent, as the card dies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<crate::state::GrantOn>,
}

/// ME-GRANT (MD-D13): grant a card on the field a Death ability. The instance carries only the name and
/// numbers as data; the granting card's script registers the hook (`Script.grants`), and
/// `grants::death_hook_of` runs it after the card's own Death. R5237006: with `on: EndOfTurn` it is an
/// End of turn ability instead, run at the holder's controller's end of turn after its own
/// (`grants::end_of_turn_hook_of`), FvH #79's "runs as the Human's own".
pub fn grant_ability(args: GrantAbilityArgs) -> Effect {
    Effect::new("grantAbility", move |ctx| {
        // R174: as `setRadiant` resolves it: by id at its stay when the run began, else the first chosen.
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
        let Some(live) = find_instance_mut(ctx.state, &card.id) else {
            return;
        };
        let grant = Grant {
            grant: args.grant.clone(),
            radiant: args.radiant,
            params: args.params.clone(),
            // R5237006: a Death is written as absent, as every grant was before.
            on: args.on.filter(|on| *on != crate::state::GrantOn::Death),
        };
        let grants = live.grants.get_or_insert_with(Vec::new);
        if !grants.contains(&grant) {
            grants.push(grant);
        }
    })
}

/// Every pool keyword this unit does not hold from any source, read through the layers (§10.4, R21).
fn pool_candidates(ctx: &EffectContext<'_>, unit: &CardInstance) -> Vec<Keyword> {
    let held = unit_view(ctx.sink.state, unit).keywords;
    candidates_beside(&held)
}

/// R21, R781004: the combat keywords a card holding `held` may still be given: none it has, and no
/// Taunt beside Indestructible (R347).
pub(crate) fn candidates_beside(held: &[Keyword]) -> Vec<Keyword> {
    let indestructible = has_keyword(held, KeywordKind::Indestructible);
    random_pool_keywords()
        .into_iter()
        .filter(|keyword| !has_keyword(held, keyword.kind()))
        .filter(|keyword| !(indestructible && keyword.kind() == KeywordKind::Taunt))
        .collect()
}

/// R781004: where `draw_combat_keywords` keeps a card's draw (§10.1), unless its argument names a key.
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

/// R781004 (Meditative #65 Keymaster Keenus): §10.4's layers read with no rng, so the keywords are
/// drawn at an event and kept in the card's `memory`, read back through `conditionalKeywords` (so a
/// Vanilla takes them and R78's reset clears them). It draws `count` different ones (R21's pool, by
/// `candidates_beside`); a card holding a draw keeps it, so one arrival draws once.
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
            let candidates = candidates_beside(&held);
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

/// R781004: the keywords `draw_combat_keywords` kept on the card, read back defensively (JSON).
pub fn drawn_combat_keywords(card: &CardInstance, key: Option<&str>) -> Vec<Keyword> {
    card.memory
        .get(key.unwrap_or(COMBAT_KEYWORDS_KEY))
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

/// R3778000: what a card holding the list `kept` holds for a new draw: every keyword it has from any
/// source, read through the layers, and every one on the list, shown or not.
fn held_beside(state: &GameState, card: &CardInstance, kept: &[Keyword]) -> Vec<Keyword> {
    let mut held = unit_view(state, card).keywords;
    held.extend(kept.iter().cloned());
    held
}

/// R3778000: tops the list `key` of `card`, a card on the field, up to `count`: the card keeps one
/// ordered list for its stay on the field and never shortens it, so this draws only what `count` asks
/// beyond it, appended in draw order, by R781004's rules (R21's pool through `candidates_beside`, none
/// the card holds from any source or has on the list, no Taunt beside Indestructible, every one left
/// when fewer remain). On a card with no list yet it is the arrival draw, draw for draw.
fn top_up_onto(ctx: &mut EffectContext<'_>, card: &CardInstance, count: i32, key: &str) {
    let mut kept = drawn_combat_keywords(card, Some(key));
    let want = usize::try_from(count).unwrap_or(0);
    if kept.len() >= want && card.memory.contains_key(key) {
        return;
    }
    let mut held = held_beside(ctx.sink.state, card, &kept);
    while kept.len() < want {
        let candidates = candidates_beside(&held);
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

/// R3778000: `draw_combat_keywords` for an Aura that follows its number (`aura_combat_keywords`): on
/// the running card on the field, the list topped up to `count` (`top_up_onto`), where the older verb
/// keeps any draw the card holds. Its arrival draw and its fusion's.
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

/// R3778000: what the Aura "Has {number} random combat keywords" gives: the first as many of the
/// card's list as its number reads now (R386), so a lower number takes the newest off and the number
/// back returns them. A `conditionalKeywords` read: it draws nothing (§10.4).
pub fn aura_combat_keywords(args: &HookArgs<'_>, number: &str, key: Option<&str>) -> Vec<Keyword> {
    let shown = usize::try_from(param(args, number)).unwrap_or(0);
    drawn_combat_keywords(args.self_, key)
        .into_iter()
        .take(shown)
        .collect()
}

/// R3778000: run by each verb that may raise a card's declared number on the field (a Buff's Number
/// row, a number set outright, the card made Radiant) once it has: a card whose text follows the number
/// (`Script::combat_keywords_follow`) draws what the number, read as its Aura reads it, asks beyond
/// its list, as the change resolves. Nothing is queued, and every other card is left as it was. A card
/// holding no list yet has its arrival draw (or its fusion's, or its copy's, R4839000) still to come,
/// which reads the number as it is then, so it draws nothing here.
pub(crate) fn follow_combat_keywords(ctx: &mut EffectContext<'_>, card_id: &str) {
    if find_instance(ctx.sink.state, card_id)
        .is_some_and(|card| card.memory.contains_key(COMBAT_KEYWORDS_KEY))
    {
        top_up_to_number(ctx, card_id);
    }
}

/// R3778000, R4839000: tops the list of `card_id`, a card on the field, up to the number its text
/// follows (`Script::combat_keywords_follow`), read as its Aura reads it (`top_up_onto`); a card off the
/// field, or whose text follows no number, draws nothing. `follow_combat_keywords` runs it on a card
/// holding a list; `copy_unit_text` on the copier as the copied text lands, as a Fuse's kept card draws
/// its own.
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

/// R21: #63 Plastic Surgery's and #80 Zao Gao's random keywords, none the unit already has. R5113000:
/// none for an Immutable unit, and nothing drawn for it (R129).
pub fn grant_random_keywords(args: GrantRandomKeywordsArgs) -> Effect {
    Effect::new("grantRandomKeywords", move |ctx| {
        grant_random_on(ctx, &args, true)
    })
}

/// R5113000: `grant_random_keywords` as a summon's `random_keywords` roll gives them to the fresh card
/// it brings: how the card arrives, which Immutable lets through.
pub(crate) fn grant_arriving_random_keywords(args: GrantRandomKeywordsArgs) -> Effect {
    Effect::new("grantRandomKeywords", move |ctx| {
        grant_random_on(ctx, &args, false)
    })
}

/// `grantRandomKeywords`' body: `refused_by_immutable` false for a card's arrival (R5113000).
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
        // Recomputed each draw, so the keyword just granted is out of the pool for the next one.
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

/// `buffCards`' argument: `{ scope: CardScope } & BuffAmount`.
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

/// B5 E38: every card a card scope reaches, on the field and in hands and decks, gets "+X/+Y" (Classic+
/// #40 Appropriations). R440: a card of a pile someone may not read changes silently, as a `buffed`
/// there would count the cards the scope's filters let through; its owner reads it off its view (R243).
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

/// B5 E38: every card a card scope reaches gains `keyword` (Classic+ #77 Anti-Softlock), carried onto
/// the field as `buffCards`' stats are and reported the same way (R440).
pub fn grant_keyword_cards(args: GrantKeywordCardsArgs) -> Effect {
    Effect::new("grantKeywordCards", move |ctx| {
        let scoped = cards_in_card_scope(ctx, &args.scope, None);
        for entry in scoped {
            let mut card = entry.card.clone();
            grant_to(ctx, &mut card, &args.keyword, entry.readers == Readers::Everyone);
        }
    })
}
