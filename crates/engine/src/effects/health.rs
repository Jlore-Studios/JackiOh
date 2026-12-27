//! Set health, heals turned into damage (docs/classic-sets.md B5 E7, E8), and set stats (R1185002).

use serde::{Deserialize, Serialize};

use crate::damage::{DamageTarget, set_hero_health};
use crate::effects::targets::{BoardScope, TargetSpec, cards_in_scope, resolve_target};
use crate::layers::{unit_view, worn_stats_override};
use crate::script::Effect;
use crate::state::{find_instance, find_instance_mut};
use crate::wire::{AttackHealth, GameEvent, Tuning};

/// `setHealth`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetHealthArgs {
    pub to: TargetSpec,
    pub value: i32,
}

/// B5 E7: "Set a hero's health to N": no damage or heal, so no Armor, cap, replacement or answer (R18
/// nearest).
pub fn set_health(args: SetHealthArgs) -> Effect {
    Effect::new("setHealth", move |ctx| {
        let Some(DamageTarget::Hero { player }) = resolve_target(ctx, &args.to) else {
            return;
        };
        let source_id = ctx.self_.as_ref().map(|card| card.id.clone());
        set_hero_health(ctx, player, args.value, source_id);
    })
}

/// `setStatsAll`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetStatsAllArgs {
    #[serde(flatten)]
    pub scope: BoardScope,
    pub attack: i32,
    pub health: i32,
}

/// R1185002: Hearthstone's "set": §10.4 layer 1 becomes `stats` (`statsOverride`, R41), buffs and tuning go
/// (R781003), damage heals; layer 5's auras apply. A doubled X/X face (R349) keeps the gap as tuning; R78's
/// reset clears all.
fn set_stats_on(ctx: &mut crate::script::EffectContext<'_>, id: &str, stats: AttackHealth) {
    let Some(mut set) = find_instance(ctx.state, id).cloned() else {
        return;
    };
    write_set_stats(ctx.state, &mut set, stats);
    if let Some(live) = find_instance_mut(ctx.state, id) {
        *live = set;
    }
}

/// R1185002's write on `set`, wherever it is (R9663073: a copy not on the field yet).
pub(crate) fn write_set_stats(
    state: &crate::state::GameState,
    set: &mut crate::state::CardInstance,
    stats: AttackHealth,
) {
    // R175, R444: reset ends Set Stats, but an X/X token keeps its summoned face for Reborn or Flicker.
    crate::zones::remember_summoned_token_face(state, set);
    crate::effects::transform::to_printed_stats(set);
    set.stats_override = Some(stats);
    set.damage = 0;
    let def = crate::catalog::def_of(Some(state), &set.def_id);
    if let Some(worn) = worn_stats_override(def, set)
        && worn != stats
    {
        let tuning = set.tuning.get_or_insert_with(Tuning::default);
        tuning.attack = Some(stats.attack - worn.attack);
        tuning.health = Some(stats.health - worn.health);
    }
}

/// R1185002: set one field (or carried) Unit, unless Immutable (R23), announcing its new numbers
/// (`numberChanged`).
fn set_one(
    ctx: &mut crate::script::EffectContext<'_>,
    unit: &crate::state::CardInstance,
    stats: AttackHealth,
) {
    if !crate::zones::in_units_row_or_standing(ctx.state, unit) && !crate::zones::is_carried(ctx.state, unit)
    {
        return;
    }
    if crate::layers::is_immutable(ctx.state, unit) {
        return;
    }
    set_stats_on(ctx, &unit.id, stats);
    let Some(now) = find_instance(ctx.state, &unit.id).cloned() else {
        return;
    };
    let view = unit_view(ctx.state, &now);
    for (key, value) in [("attack", view.attack), ("health", view.health)] {
        ctx.events.push(GameEvent::NumberChanged {
            instance_id: now.id.clone(),
            def_id: now.def_id.clone(),
            key: key.to_string(),
            value,
            hidden_from: None,
        });
    }
}

/// §6.3 Set stats (R1185002) on each Unit the scope names (R13, R446, R1081000), a Spell's passing the Immune
/// to Spells.
pub fn set_stats_all(args: SetStatsAllArgs) -> Effect {
    Effect::new("setStatsAll", move |ctx| {
        let stats = AttackHealth {
            attack: args.attack,
            health: args.health,
        };
        for unit in cards_in_scope(ctx, &args.scope) {
            set_one(ctx, &unit, stats);
        }
    })
}

/// `setStats`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetStatsArgs {
    pub target: TargetSpec,
    pub attack: i32,
    pub health: i32,
}

/// §6.3 Set stats on one Unit (R2198000); the declared target (R81) settles Immune to Spells.
pub fn set_stats(args: SetStatsArgs) -> Effect {
    Effect::new("setStats", move |ctx| {
        let Some(DamageTarget::Unit { instance: unit }) = resolve_target(ctx, &args.target) else {
            return;
        };
        let stats = AttackHealth {
            attack: args.attack,
            health: args.health,
        };
        set_one(ctx, &unit, stats);
    })
}

/// `giveStatLine`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GiveStatLineArgs {
    pub target: TargetSpec,
    pub attack: i32,
    pub health: i32,
}

/// R3566004 (Stinkyscape+ #6.2): give a lineless card `attack`/`health` wherever it sits, so later buffs
/// count (R2280000) and its Animated play makes a Unit; a lined or Immune card is passed by. Not a set
/// (R1185002): nothing healed, tuned or announced.
pub fn give_stat_line(args: GiveStatLineArgs) -> Effect {
    Effect::new("giveStatLine", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        if crate::layers::has_stat_line(ctx.state, &instance)
            || crate::layers::is_immutable(ctx.state, &instance)
        {
            return;
        }
        if let Some(live) = find_instance_mut(ctx.state, &instance.id) {
            live.stats_override = Some(AttackHealth {
                attack: args.attack,
                health: args.health,
            });
        }
    })
}
