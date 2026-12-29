//! Transform and Vanilla (§6.3) rewrite a card, so Immutable refuses both (R23). A Transform puts a new
//! instance in place with no Cry (R1), but it arrives and runs its start-of-game clause (R4816000); the old
//! card ceases to exist (R35). Vanilla is a flag the layers read (§10.4), so stats, buffs and damage survive
//! it and the shared definition stays unedited. A retired card reaches `zones::cease_to_exist` as a copy: it
//! has left its pile.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::catalog::{
    CatalogQueryArgs, def_of, excluding_def_id, glitch_or_not, is_card, pick_generated_unique, prefer_format,
    query_cost, query_whole,
};
use crate::damage::DamageTarget;
use crate::effects::tune::TuneDirection;
use crate::enchantments::add_enchantment;
use crate::faces::card_type_of;
use crate::layers::unit_view;
use crate::prelude::json_as;
use crate::query::lucky_on;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut, new_instance};
use crate::temporary::is_temporary_card;
use crate::wire::{
    AttackHealth, CardDef, CardType, CostRange, Enchantment, GameEvent, Keyword, OneOrMany, PLAYER_IDS,
    PlayerId, Rarity, Row, Tuning, Zone, ZoneName, opponent_of,
};
use crate::zones::{
    LibraryPosition, MoveToZoneOptions, OffFieldZone, cease_to_exist, is_carried, move_to_zone, pile_at,
    replace_in_zone, slot_of, zone_of,
};

use super::card_scope::{CardScope, CardScopeOptions, cards_in_card_scope};
use super::summon::{clone_of, row_of};
use super::targets::{TargetSpec, instance_by_id_or_spec, instance_on_its_stay, resolve_target};

/// Which card to rewrite: a pick (R81), or an id a trigger read off its event (#41).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TransformTarget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// §6.3 Replace in place (`zones::replace_in_zone`): no summon (§6.2), so no §3.2 Lock or reservation (R64)
/// refuses it, #36's (R46, R15) included (R35); a Stack pile keeps its dormant cards (§3.2).
fn replace_on_field(
    ctx: &mut EffectContext<'_>,
    old: &CardInstance,
    def: &CardDef,
    radiant: bool,
) -> Option<CardInstance> {
    let at = slot_of(ctx.state, old)?;
    // R446, R1081000: carried or backrow-standing, replaced as a Unit.
    let row_here = if is_carried(ctx.state, old) || crate::zones::stands_in_backrow(ctx.state, old) {
        Row::Units
    } else {
        at.row
    };
    if row_of(def.type_) != Some(row_here) {
        return None;
    }

    let turn = ctx.state.turn;
    let mut replacement = new_instance(&mut *ctx.state, &def.id, old.owner, zone_of(at));
    replacement.radiant = radiant;
    if old.position.is_some() {
        replacement.position = old.position;
    }
    // R659: summoning sick (§4.1) unless text lifts it (R424).
    replacement.summoned_turn = Some(turn);
    crate::generators::record_generator(ctx, &replacement);
    let replacement_id = replacement.id.clone();

    if !replace_in_zone(&mut *ctx.state, old, &mut replacement) {
        return None;
    }
    // §6.3, R35: no graveyard, exile or Death trigger; R174 still counts it leaving.
    let mut retired = old.clone();
    cease_to_exist(&mut *ctx.state, &mut retired);
    // §3.2: a Field Spell is public; a Trap stays face-down (R33).
    if def.type_ == CardType::FieldSpell
        && let Some(live) = find_instance_mut(ctx.state, &replacement_id)
    {
        live.face_up = Some(true);
    }
    find_instance(ctx.state, &replacement_id).cloned()
}

/// R4816000, R151: the start-of-game clause runs after `transformed`, as in `summon_onto` (R3134002), for the
/// controller (`subsystems::fuse`).
fn run_arrival_clause(ctx: &mut EffectContext<'_>, id: &str) {
    let Some(live) = find_instance(ctx.state, id).cloned() else {
        return;
    };
    if live.zone.z() != ZoneName::Field {
        return;
    }
    let controller = live.controller;
    crate::prompts::run_start_of_game(ctx, &live, controller);
}

fn off_field_pile(ctx: &EffectContext<'_>, player: PlayerId, at: OffFieldZone) -> Vec<CardInstance> {
    let side = &ctx.state.players[player];
    match at {
        OffFieldZone::Hand => side.hand.clone(),
        OffFieldZone::Library => side.library.clone(),
        OffFieldZone::Graveyard => side.graveyard.clone(),
        OffFieldZone::Exile => side.exile.clone(),
    }
}

/// R35's other zones: a library or hand replacement takes the old index; other piles append.
fn replace_off_field(
    ctx: &mut EffectContext<'_>,
    old: &CardInstance,
    def: &CardDef,
    radiant: bool,
) -> Option<CardInstance> {
    // Mid-resolution or ceased (R11): in no pile.
    let at = match old.zone.z() {
        ZoneName::Hand => OffFieldZone::Hand,
        ZoneName::Library => OffFieldZone::Library,
        ZoneName::Graveyard => OffFieldZone::Graveyard,
        ZoneName::Exile => OffFieldZone::Exile,
        ZoneName::Field | ZoneName::Resolving | ZoneName::Gone => return None,
    };
    // R11: a unit token would cease there, so it is refused rather than thinning the pile.
    if matches!(at, OffFieldZone::Graveyard | OffFieldZone::Exile) && def.token && def.type_ == CardType::Unit
    {
        return None;
    }

    let owner = old.owner;
    let index = off_field_pile(ctx, owner, at)
        .iter()
        .position(|card| card.id == old.id)?;

    // R7599000: a card seen in a hand is seen as what it becomes there.
    let seen = at == OffFieldZone::Hand && crate::revealed_hand::is_marked(ctx.state, owner, &old.id);
    let mut retired = old.clone();
    cease_to_exist(&mut *ctx.state, &mut retired);
    // R312: no `knownAs`: a library replacement counts unknown (R177).
    let zone = match at {
        OffFieldZone::Hand => Zone::Hand { player: owner },
        OffFieldZone::Library => Zone::Library { player: owner },
        OffFieldZone::Graveyard => Zone::Graveyard { player: owner },
        OffFieldZone::Exile => Zone::Exile { player: owner },
    };
    let mut replacement = new_instance(&mut *ctx.state, &def.id, owner, zone);
    replacement.radiant = radiant;
    crate::generators::record_generator(ctx, &replacement);
    let replacement_id = replacement.id.clone();
    let made = replacement.clone();
    let _ = move_to_zone(
        &mut *ctx.state,
        &mut replacement,
        at,
        MoveToZoneOptions {
            position: Some(LibraryPosition::At(index as i32)),
            ..MoveToZoneOptions::default()
        },
    );
    // R671: a hand keeps its order.
    if at == OffFieldZone::Hand {
        let hand = &mut ctx.state.players[owner].hand;
        // Else the last card gives way.
        let moved = match hand.iter().position(|card| card.id == replacement_id) {
            Some(now) => Some(hand.remove(now)),
            None => {
                if let Some(gone) = hand.pop() {
                    crate::revealed_hand::forget_revealed(ctx.state, &gone.id);
                }
                None
            }
        };
        let card = moved.unwrap_or_else(|| made.clone());
        let hand = &mut ctx.state.players[owner].hand;
        let to = index.min(hand.len());
        hand.insert(to, card);
        if seen {
            crate::revealed_hand::remark(ctx.state, owner, &replacement_id);
        }
    }
    Some(find_instance(ctx.state, &replacement_id).cloned().unwrap_or(made))
}

/// `transform`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TransformArgs {
    #[serde(flatten)]
    pub target: TransformTarget,
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// MD-B10, R921: the price, in a hand or deck (R766).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    /// ME-CN, R921: shown in Chinese (Meditative #37).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// R9994003 (VG #87.1): the new card is Buffed this many times (R386).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade: Option<i32>,
}

/// MD-B10, R921: `costOverride` only in a hand or library (R766); `chinese` anywhere.
fn apply_transform_riders(
    ctx: &mut EffectContext<'_>,
    id: &str,
    cost_override: Option<i32>,
    chinese: Option<bool>,
) {
    let Some(live) = find_instance_mut(ctx.state, id) else {
        return;
    };
    if let Some(cost_override) = cost_override
        && matches!(live.zone, Zone::Hand { .. } | Zone::Library { .. })
    {
        live.cost_override = Some(cost_override);
    }
    if chinese == Some(true) {
        live.chinese = Some(true);
    }
}

/// §6.3 Transform into `defId` (R1, R23), refused where the zone cannot hold it (§5.1).
pub fn transform(args: TransformArgs) -> Effect {
    Effect::new("transform", move |ctx| {
        let Some(old) = instance_by_id_or_spec(
            ctx,
            args.target.instance_id.as_deref(),
            args.target.target.as_ref(),
        ) else {
            return;
        };
        if !transformable(ctx, &old) {
            return;
        }
        let def = def_of(Some(&*ctx.state), &args.def_id).clone();
        if let Some(replacement) = replace_card(ctx, &old, &def, args.radiant == Some(true)) {
            let id = replacement.id.clone();
            apply_transform_riders(ctx, &id, args.cost_override, args.chinese);
            for _ in 0..args.upgrade.unwrap_or(0) {
                crate::effects::tune::tune_once(ctx, &replacement, TuneDirection::Upgrade, true);
            }
        }
    })
}

/// R23: Immutable blocks a field Transform (§6.3); off the field it is a replacement, so R35 still applies
/// and a library keeps its count (§9.1).
fn transformable(ctx: &EffectContext<'_>, old: &CardInstance) -> bool {
    !(old.zone.z() == ZoneName::Field && crate::layers::is_immutable(ctx.state, old))
}

/// Replace `old` with a new `def` card in place; `None` when refused.
fn replace_card(
    ctx: &mut EffectContext<'_>,
    old: &CardInstance,
    def: &CardDef,
    radiant: bool,
) -> Option<CardInstance> {
    let from_def_id = old.def_id.clone();
    let hidden_from = unreadable_by(ctx, old);
    let replacement = if old.zone.z() == ZoneName::Field {
        replace_on_field(ctx, old, def, radiant)
    } else {
        replace_off_field(ctx, old, def, radiant)
    }?;

    ctx.events.push(GameEvent::Transformed {
        instance_id: old.id.clone(),
        from_def_id,
        to_def_id: replacement.def_id.clone(),
        new_instance_id: replacement.id.clone(),
        hidden_from: if hidden_from.is_empty() {
            None
        } else {
            Some(hidden_from)
        },
        creator: None,
    });
    crate::generators::credit_creator(ctx, &replacement.id);
    run_arrival_clause(ctx, &replacement.id);
    Some(
        find_instance(ctx.state, &replacement.id)
            .cloned()
            .unwrap_or(replacement),
    )
}

/// R177: who could not read the card where it is (library: both, §9.1; hand: the opponent; face-down: all but
/// its controller, R33), kept on the event since a ceased card has no zone.
fn unreadable_by(ctx: &EffectContext<'_>, card: &CardInstance) -> Vec<PlayerId> {
    match card.zone {
        Zone::Library { .. } => PLAYER_IDS.to_vec(),
        Zone::Hand { player } => vec![opponent_of(player)],
        Zone::Field {
            row: Row::Backrow, ..
        } if card.face_up != Some(true) => {
            let type_ = card_type_of(ctx.state, card);
            if crate::catalog::TRAP_TYPES.contains(&type_) {
                vec![opponent_of(card.controller)]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

/// R781003: Vanilla's printed stats (§6.3): buffs and `tuning` stats go; other tuning, `statsOverride` and
/// Radiant stay.
pub(crate) fn to_printed_stats(card: &mut CardInstance) {
    card.buffs = AttackHealth { attack: 0, health: 0 };
    // R4587000: this-turn Attack goes, keywords stay.
    if let Some(held) = card.turn_buff.as_mut() {
        held.attack = 0;
    }
    // R5237001: likewise for N turns.
    for held in card.timed_buffs.iter_mut().flatten() {
        held.attack = 0;
    }
    if let Some(tuning) = card.tuning.as_mut() {
        tuning.attack = None;
        tuning.health = None;
        if *tuning == Tuning::default() {
            card.tuning = None;
        }
    }
}

/// §6.3 Vanilla: printed keywords and scripts stop and stats go printed (R781003), damage kept, but the lost
/// stats kill no Unit (1 health left). Immutable refuses (R23); the layers read the flag (§10.4); R78 clears
/// it.
pub fn vanilla(args: TransformTarget) -> Effect {
    Effect::new("vanilla", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        if crate::layers::is_immutable(ctx.state, &card) {
            return;
        }
        if card.vanilla {
            return;
        }

        // R1081000: backrow-standing too.
        let in_units_row = crate::zones::in_units_row_or_standing(ctx.state, &card);
        let alive_before = in_units_row && unit_view(ctx.state, &card).health > 0;
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            live.vanilla = true;
            to_printed_stats(live);
        }
        crate::freeze::note_subdued(&mut *ctx.sink.state, ctx.controller, &card);
        if alive_before && let Some(live) = find_instance(ctx.state, &card.id).cloned() {
            let view = unit_view(ctx.state, &live);
            if view.health <= 0
                && let Some(stored) = find_instance_mut(ctx.state, &card.id)
            {
                stored.damage = (view.max_health - 1).max(0);
            }
        }
        // Both sides name the same card, for the client's animation.
        ctx.events.push(GameEvent::Transformed {
            instance_id: card.id.clone(),
            from_def_id: card.def_id.clone(),
            to_def_id: card.def_id.clone(),
            new_instance_id: card.id.clone(),
            hidden_from: None,
            creator: None,
        });
        // R1174000: removes Frozen, as Silence does Freeze.
        crate::freeze::unfreeze(&mut ctx.sink, &card.id);
        // R3540004: and Burn and Toxic.
        crate::afflictions::clear_afflictions(&mut ctx.sink, &card.id);
    })
}

// Transform variants (B5 E24; §6.3, R23, R35).

/// On the field the same row (R35, R1081000); in a graveyard or exile no unit token (R11).
fn can_replace(state: &GameState, old: &CardInstance, def: &CardDef) -> bool {
    match old.zone {
        Zone::Field { .. } if crate::zones::stands_in_backrow(state, old) => {
            row_of(def.type_) == Some(Row::Units)
        }
        Zone::Field { row, .. } => row_of(def.type_) == Some(row),
        Zone::Graveyard { .. } | Zone::Exile { .. } => !(def.token && def.type_ == CardType::Unit),
        Zone::Hand { .. } | Zone::Library { .. } => true,
        _ => false,
    }
}

/// `transformRandom`'s `"keep"`: the old face.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum KeepFace {
    #[serde(rename = "keep")]
    Keep,
}

/// `transformRandom`'s `radiant`: `boolean | "keep"`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum TransformRadiant {
    Flag(bool),
    Keep(KeepFace),
}

/// `transformRandom`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TransformRandomArgs {
    #[serde(flatten)]
    pub target: TransformTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<TransformRadiant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_to_attack: Option<bool>,
    /// MD-B10, R921: the scope's cards (Meditative #32).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<CardScope>,
    /// MD-B10, R921: one definition for all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same: Option<bool>,
    /// MD-B10, R921: the price, in a hand or deck (R766).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    /// ME-CN, R921: shown in Chinese.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// MD-B18, R925: a hand replacement runs its arrival hooks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrives: Option<bool>,
    /// R5700050: the running card's Lucky (§6.1) rolls that many more, keeping the lowest Attack + Health.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky_lower_stats: Option<bool>,
}

/// E24, Classic+ #73.1 Classic Golem (R2285002): a §6.3 Transform into a `query` draw with `ctx.rng` (§5.1,
/// B4.1), narrowed to cards that could take the place (R35). Immutable refuses (R23); nothing to draw draws
/// nothing (R129); `readyToAttack` lifts sickness (R424).
///
/// MD-B10, R921 (Meditative #32): `scope` replaces each scope card; `same` draws one definition for all (R31,
/// R671, R35). Each hand or deck replacement rolls Glitch (R673).
pub fn transform_random(args: TransformRandomArgs) -> Effect {
    Effect::new("transformRandom", move |ctx| {
        let olds: Vec<CardInstance> = match &args.scope {
            // MD-B1, R940: harmful.
            Some(scope) => cards_in_card_scope(
                ctx,
                scope,
                Some(&CardScopeOptions {
                    aim: Some(crate::wire::TargetAim::Harm),
                    ..Default::default()
                }),
            )
            .into_iter()
            .map(|entry| entry.card)
            .filter(|card| transformable(ctx, card))
            .collect(),
            None => match instance_by_id_or_spec(
                ctx,
                args.target.instance_id.as_deref(),
                args.target.target.as_ref(),
            ) {
                Some(old) if transformable(ctx, &old) => vec![old],
                _ => Vec::new(),
            },
        };
        // R129: with nothing to replace, nothing is drawn.
        if olds.is_empty() {
            return;
        }
        let own: Option<String> = match &ctx.self_ {
            Some(this) => Some(this.def_id.clone()),
            None => ctx.def_id.clone(),
        };
        let asked = excluding_def_id(
            Some(&*ctx.state),
            &args.query.clone().unwrap_or_default(),
            own.as_deref(),
        );
        // `same`: one definition all could take. R6369000: every set's fits, the pick preferring the format.
        let shared: Option<CardDef> = if args.same == Some(true) {
            let pool: Vec<&CardDef> = query_whole(&asked)
                .into_iter()
                .filter(|def| olds.iter().all(|old| can_replace(&*ctx.state, old, def)))
                .collect();
            pick_generated_unique(ctx.sink.rng, &pool, None, &mut ctx.draw_tally).cloned()
        } else {
            None
        };
        if args.same == Some(true) && shared.is_none() {
            return;
        }
        let lucky = match args.lucky_lower_stats {
            Some(true) => ctx.live_self().map_or(0, |card| lucky_on(&*ctx.sink.state, card)),
            _ => 0,
        };
        for old in &olds {
            // R673: Glitch only in a hand or deck; it is only ever played.
            let held = matches!(old.zone, Zone::Hand { .. } | Zone::Library { .. });
            let radiant = match args.radiant {
                Some(TransformRadiant::Keep(_)) => old.radiant,
                Some(TransformRadiant::Flag(flag)) => flag,
                None => false,
            };
            let def: Option<CardDef> = match &shared {
                Some(shared) if held => Some(glitch_or_not(ctx.sink.rng, shared, &*ctx.sink.state).clone()),
                Some(shared) => Some(shared.clone()),
                None => {
                    // R6369000: every set's fits, the pick preferring the format.
                    let pool: Vec<&CardDef> = query_whole(&asked)
                        .into_iter()
                        .filter(|def| can_replace(&*ctx.state, old, def))
                        .collect();
                    let glitch: Option<&GameState> = if held { Some(&*ctx.sink.state) } else { None };
                    let tally = &mut ctx.draw_tally;
                    let total = |def: Option<&CardDef>| {
                        def.map_or(i32::MAX, |def| {
                            let face = if radiant { &def.radiant } else { &def.base };
                            face.attack.unwrap_or(0) + face.health.unwrap_or(0)
                        })
                    };
                    // R3563000: unique while the tally holds.
                    ctx.sink
                        .rng
                        .lucky(
                            lucky,
                            |rng| pick_generated_unique(rng, &pool, glitch, tally),
                            |kept, next| if total(next) < total(kept) { next } else { kept },
                        )
                        .cloned()
                }
            };
            let Some(def) = def else {
                continue;
            };
            let replacement = replace_card(ctx, old, &def, radiant);
            let Some(replacement) = replacement else {
                continue;
            };
            if args.ready_to_attack == Some(true)
                && replacement.zone.z() == ZoneName::Field
                && let Some(live) = find_instance_mut(ctx.state, &replacement.id)
            {
                live.summoned_turn = None;
            }
            let id = replacement.id.clone();
            apply_transform_riders(ctx, &id, args.cost_override, args.chinese);
            // MD-B18, R925: opt-in, hand only (#37).
            if args.arrives == Some(true)
                && let Some(live) = find_instance(ctx.state, &id).cloned()
                && matches!(live.zone, Zone::Hand { .. })
            {
                crate::draw::run_arrival_hooks(ctx, &live);
            }
        }
    })
}

/// `transformCostStep`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TransformCostStepArgs {
    #[serde(flatten)]
    pub target: TransformTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<CardScope>,
    pub step: i32,
}

/// R3557004 (Stinkyscape+ #103 Transcend, #104 Tireless Cultivation, #105 Spacersi): Replace (§6.3, R35) each
/// reachable card (R23, R1839000) in place, no Cry (R691), with one of its type whose printed price (R65) is
/// its own plus `step`, from §5.1's pool (R380, R1420), never the running card (R387). Else the closest
/// higher (R5238010: lower for a negative step, floor (0)); else it stays (R129). Field cost changes move
/// nothing.
pub fn transform_cost_step(args: TransformCostStepArgs) -> Effect {
    Effect::new("transformCostStep", move |ctx| {
        let olds: Vec<CardInstance> = match &args.scope {
            Some(scope) => cards_in_card_scope(ctx, scope, None)
                .into_iter()
                .filter(|entry| entry.matches)
                .map(|entry| entry.card)
                .collect(),
            None => instance_by_id_or_spec(
                ctx,
                args.target.instance_id.as_deref(),
                args.target.target.as_ref(),
            )
            .into_iter()
            .collect(),
        };
        let own: Option<String> = match &ctx.self_ {
            Some(this) => Some(this.def_id.clone()),
            None => ctx.def_id.clone(),
        };
        for old in olds {
            if !transformable(ctx, &old) || crate::slumber::is_slumbering(&old) {
                continue;
            }
            let start = query_cost(def_of(Some(&*ctx.state), &old.def_id));
            // R5238010: a negative step (Devolve) takes the highest at or below `start + step`, floored at 0;
            // else the lowest at or above.
            let down = args.step < 0;
            let range = if down {
                CostRange {
                    min: None,
                    max: Some((start + args.step).max(0)),
                }
            } else {
                CostRange {
                    min: Some(start + args.step),
                    max: None,
                }
            };
            let asked = excluding_def_id(
                Some(&*ctx.state),
                &CatalogQueryArgs {
                    type_: Some(OneOrMany::One(card_type_of(ctx.state, &old))),
                    cost_range: Some(range),
                    ..CatalogQueryArgs::default()
                },
                own.as_deref(),
            );
            // R6369000: the format's fits when any, before the closest price is read.
            let higher: Vec<&CardDef> = prefer_format(
                query_whole(&asked)
                    .into_iter()
                    .filter(|def| can_replace(&*ctx.state, &old, def))
                    .collect(),
            );
            // Exact, else the closest past it (R5238010).
            let prices = higher.iter().map(|def| query_cost(def));
            let closest = if down { prices.max() } else { prices.min() };
            let Some(price) = closest else {
                continue;
            };
            let pool: Vec<&CardDef> = higher
                .into_iter()
                .filter(|def| query_cost(def) == price)
                .collect();
            // R3563000: unique while the tally holds.
            let Some(def) = pick_generated_unique(ctx.sink.rng, &pool, None, &mut ctx.draw_tally).cloned()
            else {
                continue;
            };
            replace_card(ctx, &old, &def, old.radiant);
        }
    })
}

/// R7768002 (VG #112): the pool's non-token Units (R380, R1420) costing `BETTER_COST_STEP` more than `old`
/// (R65) with more Attack, Health and `loc` (R1846000), the rarer alone if any; never `exclude` (R387), in
/// §5.1's order.
pub fn better_in_every_way(old: &CardDef, exclude: Option<&str>) -> Vec<&'static CardDef> {
    let cost = query_cost(old) + crate::config::BETTER_COST_STEP;
    let asked = excluding_def_id(
        None,
        &CatalogQueryArgs {
            type_: Some(OneOrMany::One(CardType::Unit)),
            cost_range: Some(CostRange {
                min: Some(cost),
                max: Some(cost),
            }),
            ..CatalogQueryArgs::default()
        },
        exclude,
    );
    let attack = old.base.attack.unwrap_or(0);
    let health = old.base.health.unwrap_or(0);
    let loc = old.loc.unwrap_or(0);
    let better: Vec<&'static CardDef> = query_whole(&asked)
        .into_iter()
        .filter(|def| {
            def.base.attack.unwrap_or(0) > attack
                && def.base.health.unwrap_or(0) > health
                && def.loc.unwrap_or(0) > loc
        })
        .collect();
    let rank = |def: &CardDef| {
        crate::config::BETTER_RARITY_ORDER
            .iter()
            .position(|rarity| *rarity == def.rarity)
    };
    let rarer: Vec<&'static CardDef> = better
        .iter()
        .copied()
        .filter(|def| rank(def) > rank(old))
        .collect();
    if rarer.is_empty() { better } else { rarer }
}

/// `transformBetter`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TransformBetterArgs {
    #[serde(flatten)]
    pub target: TransformTarget,
    /// Absent: the old face; `true`: Radiant (#112).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<TransformRadiant>,
}

/// R7768002 (VG #112): Transform (§6.3) the target Unit in place into a random [`better_in_every_way`] one, no
/// Cry (R1); Immutable refuses (R23), and none better does nothing (R129).
pub fn transform_better(args: TransformBetterArgs) -> Effect {
    Effect::new("transformBetter", move |ctx| {
        let Some(old) = instance_by_id_or_spec(
            ctx,
            args.target.instance_id.as_deref(),
            args.target.target.as_ref(),
        ) else {
            return;
        };
        if !transformable(ctx, &old)
            || card_type_of(ctx.state, &old) != CardType::Unit
            || !matches!(old.zone, Zone::Field { .. } | Zone::Hand { .. })
        {
            return;
        }
        let own: Option<String> = match &ctx.self_ {
            Some(this) => Some(this.def_id.clone()),
            None => ctx.def_id.clone(),
        };
        let old_def = def_of(Some(&*ctx.state), &old.def_id).clone();
        let pool: Vec<&CardDef> = prefer_format(
            better_in_every_way(&old_def, own.as_deref())
                .into_iter()
                .filter(|def| can_replace(&*ctx.state, &old, def))
                .collect(),
        );
        if pool.is_empty() {
            return;
        }
        let radiant = match args.radiant {
            Some(TransformRadiant::Flag(flag)) => flag,
            Some(TransformRadiant::Keep(_)) | None => old.radiant,
        };
        let held = matches!(old.zone, Zone::Hand { .. });
        let glitch: Option<&GameState> = if held { Some(&*ctx.sink.state) } else { None };
        // R3563000: unique while the tally holds.
        let Some(def) = pick_generated_unique(ctx.sink.rng, &pool, glitch, &mut ctx.draw_tally).cloned()
        else {
            return;
        };
        replace_card(ctx, &old, &def, radiant);
    })
}

/// `transformBeneath`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TransformBeneathArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<TargetSpec>,
}

/// R57's copy replaces `old` as a Transform result (a new body, §4.1); `old` ceases (R35), then
/// `transformed`, hidden as `old` (R177), then the arrival clause (R4816000).
fn copy_takes_place(ctx: &mut EffectContext<'_>, old: &CardInstance, mut copy: CardInstance) {
    if old.position.is_some() {
        copy.position = old.position;
    }
    copy.summoned_turn = Some(ctx.state.turn);
    let hidden_from = unreadable_by(ctx, old);
    let copy_id = copy.id.clone();
    let copy_def_id = copy.def_id.clone();
    if !replace_in_zone(&mut *ctx.state, old, &mut copy) {
        return;
    }
    if let Some(live) = find_instance_mut(ctx.state, &copy_id) {
        live.controller = old.controller;
    }
    let mut retired = old.clone();
    cease_to_exist(&mut *ctx.state, &mut retired);
    ctx.events.push(GameEvent::Transformed {
        instance_id: old.id.clone(),
        from_def_id: old.def_id.clone(),
        to_def_id: copy_def_id,
        new_instance_id: copy_id.clone(),
        hidden_from: if hidden_from.is_empty() {
            None
        } else {
            Some(hidden_from)
        },
        creator: None,
    });
    crate::generators::credit_creator(ctx, &copy_id);
    run_arrival_clause(ctx, &copy_id);
}

/// E24, Classic+ #4 Juhan Biggest Bat: each dormant card beneath the top of `of`'s pile (default the running
/// card) is Replaced (§6.3) by R57's copy of the top, in place, still dormant (R13); Immutable stays (R23);
/// the replaced cease (R35).
pub fn transform_beneath(args: TransformBeneathArgs) -> Effect {
    Effect::new("transformBeneath", move |ctx| {
        let spec = args.of.clone().unwrap_or(TargetSpec::SelfCard);
        let Some(DamageTarget::Unit { instance: top }) = resolve_target(ctx, &spec) else {
            return;
        };
        let Some(at) = slot_of(ctx.state, &top) else {
            return;
        };
        if at.row != Row::Units {
            return;
        }
        let Some(pile) = pile_at(ctx.state, at).cloned() else {
            return;
        };
        if pile.first().map(|card| card.id.as_str()) != Some(top.id.as_str()) {
            return;
        }
        for old in pile.iter().skip(1) {
            // R1839003: reached by nothing.
            if crate::layers::is_immutable(ctx.state, old) || crate::slumber::is_slumbering(old) {
                continue;
            }
            let copy = clone_of(ctx, &top, old.owner, &json_as(json!({ "of": { "of": "self" } })));
            copy_takes_place(ctx, old, copy);
        }
    })
}

/// R4592007 (Infinite Assault #179 Style Transfer): transforms a unit into an R57 copy of another unit.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TransformIntoCopyArgs {
    pub target: TargetSpec,
    pub of: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

pub fn transform_into_copy(args: TransformIntoCopyArgs) -> Effect {
    Effect::new("transformIntoCopy", move |ctx| {
        let Some(DamageTarget::Unit { instance: old }) = resolve_target(ctx, &args.target) else {
            return;
        };
        let Some(DamageTarget::Unit { instance: source }) = resolve_target(ctx, &args.of) else {
            return;
        };
        if crate::layers::is_immutable(ctx.state, &old) || crate::slumber::is_slumbering(&old) {
            return;
        }
        let mut copy = clone_of(
            ctx,
            &source,
            old.owner,
            &json_as(json!({ "of": { "of": "instance", "instanceId": source.id } })),
        );
        if args.radiant == Some(true) {
            copy.radiant = true;
        }
        copy_takes_place(ctx, &old, copy);
    })
}

/// `swapBook`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SwapBookArgs {
    pub instance_id: String,
    pub from: String,
}

/// Classic #55 Book of Wildfire, R671: the `instanceId` hand card is Replaced (§6.3, R35) by another
/// non-token Book (R380, §5.1), not `from`'s, in place. A Temporary Book stays so (R637, R2179001): the swap
/// precedes cleanup.
pub fn swap_book(args: SwapBookArgs) -> Effect {
    Effect::new("swapBook", move |ctx| {
        let Some(old) = instance_on_its_stay(ctx, &args.instance_id) else {
            return;
        };
        if old.zone.z() != ZoneName::Hand {
            return;
        }
        let books: CatalogQueryArgs = json_as(json!({ "tags": ["Book"] }));
        // R6369000: every set's, the pick preferring the format. R9455000: either may have a card fused in.
        let pool: Vec<&CardDef> = query_whole(&books)
            .into_iter()
            .filter(|def| !is_card(&old.def_id, &def.id) && !is_card(&args.from, &def.id))
            .collect();
        // R3563000: unique while `UNIQUE_RANDOM_DRAWS` holds.
        let Some(def) = pick_generated_unique(ctx.sink.rng, &pool, None, &mut ctx.draw_tally) else {
            return;
        };
        let temporary = is_temporary_card(ctx.state, &old)
            .then(|| crate::temporary::temporary_number(&crate::layers::card_keywords(ctx.state, &old)))
            .flatten();
        let Some(replacement) = replace_card(ctx, &old, def, old.radiant) else {
            return;
        };
        if let Some(live) = find_instance_mut(ctx.state, &replacement.id) {
            let _ = add_enchantment(
                live,
                &Enchantment::SwapsBook {
                    from: args.from.clone(),
                },
            );
            if let Some(count) = temporary {
                live.granted_keywords.push(Keyword::Temporary {
                    n: (count > 1).then_some(count),
                });
            }
        }
    })
}

/// `traceTransform`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TraceTransformArgs {
    pub instance_id: String,
    pub rarity: Rarity,
}

/// VG #155 to #159 Traces (R7767001): Replace (§6.3, R35) the hand card in place with a random playable
/// (R7767000) pool card of `rarity` (R380, R6369000), keeping Radiant, cost (R7767002), Temporary (R637) and
/// the Trace's text until played.
pub fn trace_transform(args: TraceTransformArgs) -> Effect {
    Effect::new("traceTransform", move |ctx| {
        let Some(old) = instance_on_its_stay(ctx, &args.instance_id) else {
            return;
        };
        if old.zone.z() != ZoneName::Hand {
            return;
        }
        let wanted: CatalogQueryArgs = CatalogQueryArgs {
            rarity: Some(OneOrMany::One(args.rarity)),
            token: Some(false),
            ..CatalogQueryArgs::default()
        };
        let pool: Vec<&CardDef> = crate::catalog::query(&wanted)
            .into_iter()
            .filter(|def| !crate::trace::never_played_def(&def.id))
            .collect();
        // R3563000: unique while `UNIQUE_RANDOM_DRAWS` holds.
        let Some(def) = pick_generated_unique(ctx.sink.rng, &pool, None, &mut ctx.draw_tally) else {
            return;
        };
        let kept = crate::trace::trace_kept_cost(&old);
        let temporary = is_temporary_card(ctx.state, &old)
            .then(|| crate::temporary::temporary_number(&crate::layers::card_keywords(ctx.state, &old)))
            .flatten();
        let Some(replacement) = replace_card(ctx, &old, def, old.radiant) else {
            return;
        };
        if let Some(live) = find_instance_mut(ctx.state, &replacement.id) {
            let _ = add_enchantment(
                live,
                &Enchantment::Trace {
                    rarity: args.rarity,
                    cost: kept,
                },
            );
            if let Some(cost) = kept {
                live.cost_override = Some(cost);
            }
            if let Some(count) = temporary {
                live.granted_keywords.push(Keyword::Temporary {
                    n: (count > 1).then_some(count),
                });
            }
        }
    })
}

/// R671: a Book swap's source, or `None`.
pub fn book_swap_source_of(card: &CardInstance) -> Option<String> {
    card.enchantments.iter().flatten().find_map(|entry| match entry {
        Enchantment::SwapsBook { from } => Some(from.clone()),
        _ => None,
    })
}
