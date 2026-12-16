//! Deal damage through §4.4, to one target or a scope, from `ctx.self_`.

use serde::{Deserialize, Serialize};

use crate::damage::{DamageArgs, DamageFlags, DamageTarget, deal_damage};
// R1848001: a stated Trample's excess.
pub use crate::damage::TrampleOnto;
use crate::effects::targets::{BoardScope, TargetSpec, cards_in_scope_aimed, resolve_target, sides_of};
use crate::rng::Rng;
use crate::script::Effect;
use crate::wire::{KeywordKind, TargetAim};

/// §4.4 modifiers an effect puts on its own damage.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DamageFlagArgs {
    /// True Strike ignores Armor (§4.4 step 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignore_armor: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat: Option<bool>,
    /// R85: the damage's own Lifesteal, not the source's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifesteal: Option<bool>,
    /// B5 E6: Trample of its own (Classic #83): the excess over the Unit's health hits its hero as a new
    /// instance. A Spell's printed Trample counts too (stated, it survives a repeat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trample: Option<bool>,
    /// R1848001 (Stinkyscape #3): trample onto adjacent Units (`adjacent`), then the hero
    /// (`adjacentAndHero`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trample_onto: Option<TrampleOnto>,
    /// R1841001: a hit on a hero is halved, rounded down, before Armor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_to_heroes: Option<bool>,
}

/// `damage`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DamageEffectArgs {
    pub to: TargetSpec,
    pub amount: i32,
    #[serde(flatten)]
    pub flags: DamageFlagArgs,
}

/// One spelling of the flags, so a sweep's hit equals a single one (§4.4).
fn damage_flags(args: &DamageFlagArgs) -> DamageFlags {
    DamageFlags {
        ignore_armor: Some(args.ignore_armor == Some(true)),
        combat: Some(args.combat == Some(true)),
        lifesteal: Some(args.lifesteal == Some(true)),
        trample: if args.trample == Some(true) {
            Some(true)
        } else {
            None
        },
        poisonous: None,
        attacking: None,
        trample_onto: args.trample_onto,
        half_to_heroes: if args.half_to_heroes == Some(true) {
            Some(true)
        } else {
            None
        },
        via: None,
        // R3554007: an effect's own hit is never a chain's.
        chain_hit: false,
        // R5865000: an effect's hit rolls by its source's Crit, as any hit.
        crit: None,
        crit_rolled: false,
        delayed: false,
    }
}

pub fn damage(args: DamageEffectArgs) -> Effect {
    Effect::new("damage", move |ctx| {
        let Some(target) = resolve_target(ctx, &args.to) else {
            return;
        };
        let source = ctx.self_.clone();
        deal_damage(
            ctx,
            DamageArgs {
                source,
                target,
                amount: args.amount,
                flags: Some(damage_flags(&args.flags)),
            },
        );
    })
}

/// R2521001: one face of a sweep's weighted roll (Stinkyscape #53).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DamageOdds {
    pub amount: i32,
    pub weight: i32,
}

/// R3559000 (S+ #35): a Unit target with `keyword` as its hit comes (§10.4) takes `amount` instead, drawing
/// none.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct KeywordDamage {
    pub keyword: KeywordKind,
    pub amount: i32,
}

/// `damageAll`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DamageAllArgs {
    pub amount: i32,
    /// Also each scoped side's hero, after every unit (#13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heroes: Option<bool>,
    /// R2521001: each target rolls its own amount over these odds, just before its hit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odds: Option<Vec<DamageOdds>>,
    /// R2521001, §6.1 Lucky X: extra rolls, highest kept; the whole X, Luck included (R987).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    /// R3559000: a Unit with this keyword takes its `amount`, rolling nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword_instead: Option<KeywordDamage>,
    #[serde(flatten)]
    pub flags: DamageFlagArgs,
    #[serde(flatten)]
    pub scope: BoardScope,
}

/// Damage over a scope (§4.4): one §4.4 instance per target in `cardsInScope` order, then each side's hero
/// with `heroes` (#13). Targets are read before the first hit, as §4.5 checks no state between hits (R59);
/// one absorbing its hit fizzles.
///
/// R2521001: with `odds`, each target rolls just before its hit (Hearthstone's Lightning Storm). R3559000:
/// see `keywordInstead`.
pub fn damage_all(args: DamageAllArgs) -> Effect {
    Effect::new("damageAll", move |ctx| {
        let flags = damage_flags(&args.flags);
        // MD-B1, R940: harmful (immunity in a tribal scope).
        let targets = cards_in_scope_aimed(ctx, &args.scope, TargetAim::Harm);

        for instance in targets {
            let source = ctx.self_.clone();
            // R3559000: read off the live card as the hit comes.
            let instead = args.keyword_instead.filter(|instead| {
                crate::state::find_instance(ctx.state, &instance.id)
                    .is_some_and(|live| crate::layers::unit_has(ctx.state, live, instead.keyword))
            });
            let amount = match instead {
                Some(instead) => instead.amount,
                None => sweep_amount(&mut *ctx.sink.rng, &args),
            };
            deal_damage(
                ctx,
                DamageArgs {
                    source,
                    target: DamageTarget::Unit { instance },
                    amount,
                    flags: Some(flags),
                },
            );
        }

        if args.heroes != Some(true) {
            return;
        }
        for player in sides_of(ctx, args.scope.side) {
            let source = ctx.self_.clone();
            let amount = sweep_amount(&mut *ctx.sink.rng, &args);
            deal_damage(
                ctx,
                DamageArgs {
                    source,
                    target: DamageTarget::Hero { player },
                    amount,
                    flags: Some(flags),
                },
            );
        }
    })
}

/// R2521001: `amount`, or with `odds` one weighted roll, `lucky` more times keeping the highest (§6.1 Lucky
/// X); without `odds`, no draw.
fn sweep_amount(rng: &mut Rng, args: &DamageAllArgs) -> i32 {
    let Some(odds) = args.odds.as_deref() else {
        return args.amount;
    };
    let roll = |rng: &mut Rng| roll_odds(rng, odds, args.amount);
    let lucky = args.lucky.unwrap_or(0);
    // R5236020: below 0 net luck, keep the lowest.
    if lucky != 0 {
        rng.lucky(lucky, roll, Ord::max)
    } else {
        roll(rng)
    }
}

/// One `rng.int` draw over the summed weights, walked in order; an empty list draws nothing (`fallback`).
fn roll_odds(rng: &mut Rng, odds: &[DamageOdds], fallback: i32) -> i32 {
    let total: i32 = odds.iter().map(|face| face.weight).sum();
    let mut at = rng.int(total);
    for face in odds {
        if at < face.weight {
            return face.amount;
        }
        at -= face.weight;
    }
    odds.last().map_or(fallback, |face| face.amount)
}

/// `hitHandUnit`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HitHandUnitArgs {
    pub instance_id: String,
    pub amount: i32,
    /// A survivor is marked to land Frozen (`FREEZE_ON_LANDING`), a Freeze being field state (R78).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeze: Option<bool>,
    /// A survivor gains this keyword in the hand, kept as it lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<crate::wire::Keyword>,
}

/// R7782010: the memory key of a hand card that lands Frozen when it is played (`play_steps::place_step`).
pub const FREEZE_ON_LANDING: &str = "@freezeOnLanding";

/// R7782010 (VG #177 Malene): a hit on a Unit card in a hand lowers its Health, a buff it carries as it lands
/// (damage is field state, R78); one left at 0 Health is discarded, and an Immutable one that survives is
/// unchanged (R23). Off a hand, or not a Unit, nothing.
pub fn hit_hand_unit(args: HitHandUnitArgs) -> Effect {
    Effect::new("hitHandUnit", move |ctx| {
        let Some(card) = crate::state::find_instance(ctx.state, &args.instance_id).cloned() else {
            return;
        };
        let unit = crate::faces::card_type_of(ctx.state, &card) == crate::wire::CardType::Unit;
        if card.zone.z() != crate::wire::ZoneName::Hand || !unit || args.amount <= 0 {
            return;
        }
        let health = crate::numbers::current_stats(ctx.state, &card).map_or(0, |stats| stats.health);
        if args.amount >= health {
            crate::effects::move_::discard_from_hand(&mut ctx.sink, &card);
            return;
        }
        // R23: an Immutable card's record never changes; the hit only destroys it.
        if crate::layers::is_immutable(ctx.state, &card) {
            return;
        }
        let hit = card;
        let Some(live) = crate::state::find_instance_mut(ctx.state, &hit.id) else {
            return;
        };
        live.buffs.health -= args.amount;
        if args.freeze == Some(true) {
            live.memory
                .insert(FREEZE_ON_LANDING.to_string(), serde_json::Value::Bool(true));
        }
        if let Some(keyword) = &args.keyword {
            live.granted_keywords.push(keyword.clone());
        }
    })
}
