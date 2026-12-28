//! Classic+ Fruit verbs (SPEC §8.7): rolled Grapes (`GRAPE_ODDS`, R382), a priced draw, an enemy hit or
//! friend heal, and a hand replaced by random cards. Card-specific, so here only.

use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogQueryArgs, excluding_def_id, find_def, pick_generated_unique, query_whole};
use crate::chance::{ChanceRoll, tell_own_chance};
use crate::config::{AUSPICIOUS_ROCK_ODDS, GRAPE_ODDS, RollOdds};
use crate::draw::{DrawOutcome, draw_one};
use crate::effects::add_to_hand::{AddToHandArgs, add_to_hand};
use crate::effects::cost::{SetCostModArgs, SetCostOverrideArgs, set_cost_mod, set_cost_override};
use crate::effects::damage::{DamageEffectArgs, DamageFlagArgs, damage};
use crate::effects::heal::{HealArgs, heal};
use crate::effects::radiant::{RadiantTarget, set_radiant};
use crate::effects::targets::{PlayerSpec, TargetSpec, player_of};
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::{CardInstance, find_instance};
use crate::wire::{GameEvent, PlayerId, Selection, ZoneName};
use crate::zones::{OffFieldZone, move_to_zone, report_graveyard_landing};

// `roll_grape` lives in `catalog` (R382's re-roll reads it).
pub use crate::catalog::{roll_grape, roll_weighted};

// Grapes (C+ #65, #66)

/// §6.1: the running card's Lucky X now: printed Lucky as Degrade or Upgrade moved it (B3.4), plus any given
/// (R1438); 0 without.
fn lucky_of(ctx: &EffectContext<'_>) -> i32 {
    ctx.self_
        .as_ref()
        .map_or(0, |own| crate::query::lucky_on(ctx.sink.state, own))
}

/// `addRolledGrapes`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddRolledGrapesArgs {
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R960: which weighted table an `addRolled` rolls on.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum RollTable {
    /// C+ #65, #66's (`GRAPE_ODDS`).
    #[default]
    Grapes,
    /// Meditative #39.1's (`AUSPICIOUS_ROCK_ODDS`).
    AuspiciousRock,
}

impl RollTable {
    /// The config table, worst to best.
    fn odds(self) -> &'static [RollOdds] {
        match self {
            RollTable::Grapes => GRAPE_ODDS,
            RollTable::AuspiciousRock => AUSPICIOUS_ROCK_ODDS,
        }
    }
}

/// `addRolled`'s argument: `count` (default 1) rolls, each added before the next, so a seed fixes cards and
/// order (§10.7).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddRolledArgs {
    pub table: RollTable,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R960, MD-C1: "Add one rolled card to your hand": N independent rolls (R60) on `table`, each added per
/// §6.3, so a full hand burns it (§2.4, R4). The card's Lucky applies unless `lucky` is set, plus ME-LUCK's
/// player Luck (R987, MB11).
pub fn add_rolled(args: AddRolledArgs) -> Effect {
    Effect::new("addRolled", move |ctx| {
        let luck = crate::query::luck_of(&*ctx.sink.state, ctx.controller);
        let lucky = match args.lucky {
            Some(lucky) => lucky + luck,
            None => lucky_of(ctx) + luck,
        };
        let told = |def_id: &str| {
            let odds = args.table.odds().iter().map(|entry| {
                let name = find_def(None, entry.def_id).map_or(entry.def_id, |def| &def.name);
                (
                    entry.def_id.to_string(),
                    name.to_string(),
                    f64::from(entry.percent),
                )
            });
            ChanceRoll::new(def_id, lucky, odds.collect())
        };
        add_rolled_from(
            ctx,
            args.table.odds(),
            Some(&told),
            args.count.unwrap_or(1),
            args.radiant,
            lucky,
            args.player,
        );
    })
}

/// C+ #65, #66: `addRolled` on the Grape table (Radiant faces print Lucky 1).
pub fn add_rolled_grapes(args: AddRolledGrapesArgs) -> Effect {
    Effect::new("addRolledGrapes", move |ctx| {
        // R987: the controller's Luck adds to the card's Lucky.
        let luck = crate::query::luck_of(&*ctx.sink.state, ctx.controller);
        let lucky = match args.lucky {
            Some(lucky) => lucky + luck,
            None => lucky_of(ctx) + luck,
        };
        add_rolled_from(
            ctx,
            GRAPE_ODDS,
            None,
            args.count,
            args.radiant,
            lucky,
            args.player,
        );
    })
}

/// `addRolledGrapes` and `addRolled`'s loop: `count` rolls on `table`, each added (§6.3) before the next.
fn add_rolled_from(
    ctx: &mut EffectContext<'_>,
    table: &[RollOdds],
    told: Option<&dyn Fn(&str) -> ChanceRoll>,
    count: i32,
    radiant: Option<bool>,
    lucky: i32,
    player: Option<PlayerSpec>,
) {
    for _ in 0..count.max(0) {
        if ctx.sink.state.result.is_some() {
            return;
        }
        let def_id = roll_weighted(&mut *ctx.sink.rng, table, lucky);
        if def_id.is_empty() {
            return;
        }
        if let Some(told) = told {
            tell_own_chance(ctx, told(&def_id));
        }
        let add = add_to_hand(AddToHandArgs {
            def_id: Some(def_id),
            player,
            radiant: if radiant == Some(true) { Some(true) } else { None },
            ..AddToHandArgs::default()
        });
        (add.apply)(ctx);
    }
}

// A hit on an enemy, a heal on a friend (C+ #65.2, #65.3)

/// `damageEnemyOrHealFriend`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DamageEnemyOrHealFriendArgs {
    pub amount: i32,
}

/// C+ #65.2, #65.3: the declared target (R81), judged on resolving, takes a §4.4 hit from the running card
/// (Spell Damage counts) if an enemy, else is healed (§6.3 Heal, R19).
pub fn damage_enemy_or_heal_friend(args: DamageEnemyOrHealFriendArgs) -> Effect {
    Effect::new("damageEnemyOrHealFriend", move |ctx| {
        let Some(picked) = ctx.targets.first().cloned() else {
            return;
        };
        let side: Option<PlayerId> = match &picked {
            Selection::Hero { player } => Some(*player),
            Selection::Instance { instance_id } => {
                find_instance(ctx.sink.state, instance_id).map(|card| card.controller)
            }
            _ => None,
        };
        let Some(side) = side else {
            return;
        };
        let spec = TargetSpec::Chosen { index: None };
        let effect = if side == ctx.controller {
            heal(HealArgs::Amount {
                target: spec,
                amount: args.amount,
            })
        } else {
            damage(DamageEffectArgs {
                to: spec,
                amount: args.amount,
                flags: DamageFlagArgs::default(),
            })
        };
        (effect.apply)(ctx);
    })
}

// A draw whose card takes a price (C+ #65.2, #65.3)

/// R596: the card one draw put in hand: the player's first `drawn` after `from` (before its card's cast
/// draws, R58), if it ended in hand; none for a cast-on-draw card, a burn, fatigue or a limited draw (§2.4,
/// R4, R457).
pub fn card_this_draw_put_in_hand(
    sink: &EngineSink<'_>,
    player: PlayerId,
    from: usize,
    outcome: DrawOutcome,
) -> Option<CardInstance> {
    if !matches!(outcome, DrawOutcome::Drawn | DrawOutcome::Token) {
        return None;
    }
    for event in sink.events.iter().skip(from) {
        let GameEvent::Drawn {
            player: drawer,
            instance_id,
            ..
        } = event
        else {
            continue;
        };
        if *drawer != player {
            continue;
        }
        return find_instance(sink.state, instance_id)
            .filter(|card| card.zone.z() == ZoneName::Hand)
            .cloned();
    }
    None
}

/// `drawPriced`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DrawPricedArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// Meditative #79 Radiant: the drawn card turns Radiant (§5.2, §6.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R1185004 (M+ #24): then copies of the drawn card fill the hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_with_copies: Option<bool>,
    /// R8341004: Buffs on the drawn card before its copies are made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrades: Option<i32>,
}

/// C+ #65.2 / #65.3: ONE draw (§2.4: "draw N" is N, so a cast-on-draw prompt pauses the rest, R113), its card
/// taking the price (a stacking `costMod` or a `costOverride`, R65) and riders; no card, nothing (R596).
pub fn draw_priced(args: DrawPricedArgs) -> Effect {
    Effect::new("drawPriced", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let from = ctx.sink.events.len();
        let outcome = draw_one(ctx, player, None);
        let Some(card) = card_this_draw_put_in_hand(ctx, player, from, outcome) else {
            return;
        };
        if args.radiant == Some(true) {
            let made = set_radiant(RadiantTarget {
                target: None,
                instance_id: Some(card.id.clone()),
            });
            (made.apply)(ctx);
        }
        let target = TargetSpec::Instance {
            instance_id: card.id.clone(),
        };
        if let Some(cost) = args.cost_override {
            let price = set_cost_override(SetCostOverrideArgs {
                target: Some(target.clone()),
                cost,
                in_hand_only: Some(true),
            });
            (price.apply)(ctx);
        }
        if let Some(amount) = args.cost_mod {
            let price = set_cost_mod(SetCostModArgs {
                target: Some(target),
                amount,
                in_hand_only: Some(true),
                ..SetCostModArgs::default()
            });
            (price.apply)(ctx);
        }
        let cost_mod_of = |ctx: &EffectContext<'_>| {
            crate::state::find_instance(ctx.state, &card.id).map_or(0, |live| live.cost_mod)
        };
        let before = cost_mod_of(ctx);
        if let Some(times) = args.upgrades.filter(|times| *times > 0) {
            let buffed = crate::effects::tune::upgrade(crate::effects::tune::TuneArgs {
                instance_id: Some(card.id.clone()),
                times: Some(times),
                ..crate::effects::tune::TuneArgs::default()
            });
            (buffed.apply)(ctx);
        }
        if args.fill_with_copies == Some(true) {
            // R8341004: a Cost row is a `cost_mod`, which no copy carries (R1242).
            let bought = if args.upgrades.is_some_and(|times| times > 0) {
                cost_mod_of(ctx) - before
            } else {
                0
            };
            fill_hand_with_copies(ctx, player, &card.id, bought);
        }
    })
}

/// R1185004: copies of `source` (`addToHand`'s `copyOf`, R1242's riders, never a price) into `player`'s hand
/// while it has room (§2.4, `room_in`), at most the starting room, none burned. A vanished source adds
/// nothing. R8341004: `bought` rides each copy as its `costMod`.
fn fill_hand_with_copies(ctx: &mut EffectContext<'_>, player: PlayerId, source: &str, bought: i32) {
    let room =
        |ctx: &EffectContext<'_>| crate::query::room_in(ctx.state, player, crate::zones::OffFieldZone::Hand);
    let mut left = room(ctx);
    while left > 0 && room(ctx) > 0 {
        let player_spec = if player == ctx.controller {
            PlayerSpec::SelfSide
        } else {
            PlayerSpec::Enemy
        };
        let copy = add_to_hand(AddToHandArgs {
            copy_of: Some(source.to_string()),
            player: Some(player_spec),
            cost_mod: (bought != 0).then_some(bought),
            ..AddToHandArgs::default()
        });
        (copy.apply)(ctx);
        left -= 1;
    }
}

// A hand replaced card for card (C+ #65.5)

/// `replaceHandWithRandom`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReplaceHandWithRandomArgs {
    pub query: CatalogQueryArgs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R5238006: each arrival is drawn from the pool minus the definition it replaces; an empty pool gives
    /// nothing. Absent: one pool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_replaced: Option<bool>,
}

/// R416: `player`'s hand to the graveyard as a replace, not a discard (a unit token ceases, R11), and what it
/// held.
fn replace_hand(ctx: &mut EffectContext<'_>, player: PlayerId) -> Vec<CardInstance> {
    // A snapshot: each move splices the hand.
    let replaced: Vec<CardInstance> = ctx.sink.state.players[player].hand.clone();
    for card in &replaced {
        let Some(mut card) = find_instance(ctx.sink.state, &card.id).cloned() else {
            continue;
        };
        if card.zone.z() != ZoneName::Hand {
            continue;
        }
        let moved = move_to_zone(
            ctx.sink.state,
            &mut card,
            OffFieldZone::Graveyard,
            Default::default(),
        );
        let landed = find_instance(ctx.sink.state, &card.id).cloned().unwrap_or(card);
        report_graveyard_landing(ctx, &landed, moved);
    }
    replaced
}

/// R9663162 (S #154 Dice of Doom): "Replace your hand with …", its first half: the controller's hand to the
/// graveyard (R416), for a card that adds a list of its own after it.
pub fn clear_hand_to_replace() -> Effect {
    Effect::new("clearHandToReplace", |ctx| {
        let player = ctx.controller;
        let _ = replace_hand(ctx, player);
    })
}

/// C+ #65.5: each hand card is moved, not discarded, to the graveyard (tokens cease, R11), and as many random
/// `query` cards arrive (repeats allowed, R60, unless `UNIQUE_RANDOM_DRAWS`, R3563000) by §6.3's Add to hand,
/// never the running card's own (R387). An empty hand draws no rng (R129).
pub fn replace_hand_with_random(args: ReplaceHandWithRandomArgs) -> Effect {
    Effect::new("replaceHandWithRandom", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let replaced = replace_hand(ctx, player);
        if replaced.is_empty() {
            return;
        }
        let own = ctx
            .self_
            .as_ref()
            .map(|card| card.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        let asked = excluding_def_id(Some(&*ctx.sink.state), &args.query, own.as_deref());
        // R6369000: every set's, the pick preferring the format.
        let pool = query_whole(&asked);
        if pool.is_empty() {
            return;
        }
        for gone in &replaced {
            if ctx.sink.state.result.is_some() {
                return;
            }
            // R5238006: this slot's pool.
            let own_pool;
            let slot_pool = if args.exclude_replaced == Some(true) {
                own_pool = query_whole(&excluding_def_id(
                    Some(&*ctx.sink.state),
                    &asked,
                    Some(gone.def_id.as_str()),
                ));
                if own_pool.is_empty() {
                    continue;
                }
                &own_pool
            } else {
                &pool
            };
            // R673: may be Glitch; R3563000: drawn via the run's tally (`UNIQUE_RANDOM_DRAWS`).
            let Some(def) = pick_generated_unique(
                &mut *ctx.sink.rng,
                slot_pool,
                Some(&*ctx.sink.state),
                &mut ctx.draw_tally,
            ) else {
                if args.exclude_replaced == Some(true) {
                    continue;
                }
                return;
            };
            let def_id = def.id.clone();
            let add = add_to_hand(AddToHandArgs {
                def_id: Some(def_id),
                player: args.player,
                radiant: if args.radiant == Some(true) {
                    Some(true)
                } else {
                    None
                },
                cost_override: args.cost_override,
                ..AddToHandArgs::default()
            });
            (add.apply)(ctx);
        }
    })
}
