//! Anomalies and the Scanning Probes (Stinkyscape, #1855, M08; R1855000–R1855003), on fixture scripts until
//! the set uses them (S20).
//!
//! - `replace_board`: exile your board for a preset one, then each laid Unit's Cry fires, choices random
//!   (R1855001); not #87's `swap` (R88, R171).
//! - `scan_for_anomaly`: Radiant, plain or miss, each miss raising later odds (R1855003).

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::chance::{ChanceRoll, tell_own_chance};
use crate::combat::{SwitchPositionOptions, switch_position};
use crate::config::{
    ANOMALY_PLAIN_CHANCE, ANOMALY_PLAIN_STEP, ANOMALY_RADIANT_CHANCE, ANOMALY_RADIANT_STEP,
    ANOMALY_ROLL_SIDES,
};
use crate::cry_trigger::trigger_random_cry_of;
use crate::faces::{card_type_of_face, running_face_of};
use crate::plague::permanents_on_field;
use crate::query::{luck_of, lucky_on};
use crate::resolve::lazy_part;
use crate::script::{Effect, EffectPart};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{CardType, GameEvent, PLAYER_IDS, Position, Row, TargetAim};
use crate::zones::{BOTH_ROWS, ZoneSlot, card_at, exile_to_pile};

use super::add_to_hand::{AddToHandArgs, add_to_hand};
use super::summon::{SummonPlacement, row_of, summon_fresh, summon_fresh_standing};
use super::targets::{BoardScope, ScopeSide, cards_in_scope_aimed};

/// One preset card: definition, zone, and how it lies.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PresetCard {
    pub def_id: String,
    /// Its row (§5.1); a Flying Unit may stand in the backrow (R1081000, R1879001), else the other row lays
    /// nothing.
    pub row: Row,
    pub lane: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// `DEF` switches a laid Unit to Defense (R20); Attack is the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// R1855002: memory riders set as it lands (R862's shape, e.g. `effects::tray::RESOURCE_POOL_KEY`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<IndexMap<String, Value>>,
    /// R1879002: laid atop a Unit this replacement laid there (R1842000); plain in an empty zone, never on
    /// another card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<bool>,
}

/// `replaceBoard`'s argument, laid in order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReplaceBoardArgs {
    pub board: Vec<PresetCard>,
    /// R3337000: the Anomaly's code `boardReplaced` names, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anomaly: Option<String>,
}

/// R1855001: a laid Unit's owed-Cry mark (its preset index).
pub const PRESET_CRY_OWED_KEY: &str = "presetCryOwed";

/// R1855001: clear stale owed-Cry marks (one under a Stack).
fn clear_owed_cries(state: &mut GameState) {
    for player in PLAYER_IDS {
        let side = &mut state.players[player];
        let cards = side
            .units
            .iter_mut()
            .flatten()
            .flatten()
            .chain(side.backrow.iter_mut().flatten())
            .chain(side.backrow_piles.iter_mut().flatten().flatten())
            .chain(side.carried.iter_mut().flatten().flatten());
        for card in cards {
            card.memory.shift_remove(PRESET_CRY_OWED_KEY);
        }
    }
}

/// R1855000–R1855002: built from `args` alone, so a rebuild resumes after a pause (R113).
pub fn replace_board(args: ReplaceBoardArgs) -> Effect {
    lazy_part("replaceBoard", move |ctx, _memo| {
        let player = ctx.controller;
        let source_id = ctx.self_.as_ref().map(|me| me.id.clone());
        let anomaly = args.anomaly.clone();
        let mut effects = vec![Effect::new("replaceBoardExile", move |at| {
            at.events.push(GameEvent::BoardReplaced {
                player,
                anomaly: anomaly.clone(),
            });
            clear_owed_cries(at.state);
            // R1855000: Dormant (R1839000) and immune (E35) cards stay; `seen` stops at one that stays.
            let scope = BoardScope {
                side: Some(ScopeSide::SelfSide),
                rows: Some(BOTH_ROWS.to_vec()),
                ..BoardScope::default()
            };
            let mut seen: IndexSet<String> = IndexSet::new();
            loop {
                let fresh: Vec<CardInstance> = cards_in_scope_aimed(at, &scope, TargetAim::Harm)
                    .into_iter()
                    .filter(|card| seen.insert(card.id.clone()))
                    .collect();
                if fresh.is_empty() {
                    break;
                }
                for card in fresh {
                    exile_to_pile(at, card);
                }
            }
        })];
        effects.extend(args.board.iter().enumerate().map(|(index, entry)| {
            let entry = entry.clone();
            let source_id = source_id.clone();
            Effect::new("replaceBoardLay", move |at| {
                let radiant = entry.radiant == Some(true);
                let card_type = card_type_of_face(at.state, &entry.def_id, radiant);
                let is_unit = card_type == CardType::Unit;
                // R1879001: a Flexible Unit may stand in the backrow (Flying innately, R3543000).
                let stands =
                    entry.row == Row::Backrow && is_unit && prints_flying(at.state, &entry.def_id, radiant);
                if row_of(card_type) != Some(entry.row) && !stands {
                    return;
                }
                let slot = ZoneSlot {
                    player,
                    row: entry.row,
                    lane: entry.lane,
                };
                // R1879002: only on a card this replacement laid, still marked.
                let stack = entry.stack == Some(true)
                    && entry.row == Row::Units
                    && card_at(at.state, slot)
                        .is_some_and(|top| top.memory.contains_key(PRESET_CRY_OWED_KEY));
                let placement = SummonPlacement {
                    lane: Some(entry.lane),
                    stack: stack.then_some(true),
                    radiant: entry.radiant,
                    source_id: source_id.clone(),
                    ..SummonPlacement::default()
                };
                // R1855000: a summon (R1), into the named zone or nowhere (R47, R64, R688).
                let laid = if stands {
                    summon_fresh_standing(at, &entry.def_id, player, &placement)
                } else {
                    summon_fresh(at, &entry.def_id, player, &placement)
                };
                let Some(card) = laid else {
                    return;
                };
                if let Some(live) = find_instance_mut(at.state, &card.id) {
                    for (key, value) in entry.memory.iter().flatten() {
                        live.memory.insert(key.clone(), value.clone());
                    }
                    if is_unit {
                        live.memory.insert(PRESET_CRY_OWED_KEY.to_string(), json!(index));
                    }
                }
                if is_unit && entry.position == Some(Position::Def) {
                    let _ = switch_position(
                        at,
                        &card,
                        SwitchPositionOptions {
                            spend_exertion: Some(false),
                            to: Some(Position::Def),
                        },
                    );
                }
            })
        }));
        // One per entry; only a laid Unit left a mark (R1879001).
        effects.extend(args.board.iter().enumerate().map(|(index, _)| {
            Effect::new("replaceBoardCry", move |at| {
                // R1855001: a card gone lost its mark with its memory (R78, R174).
                let mark = json!(index);
                let Some(id) = permanents_on_field(at.state, player)
                    .into_iter()
                    .find(|card| card.memory.get(PRESET_CRY_OWED_KEY) == Some(&mark))
                    .map(|card| card.id.clone())
                else {
                    return;
                };
                let Some(card) = find_instance_mut(at.state, &id).map(|card| {
                    card.memory.shift_remove(PRESET_CRY_OWED_KEY);
                    card.clone()
                }) else {
                    return;
                };
                // R1855001: a triggered Cry (R467), choices random (R452's), across a pause.
                trigger_random_cry_of(&mut at.sink, &card, player);
            })
        }));
        EffectPart { effects, memo: None }
    })
}

/// R1879001: whether a face of `def_id` prints a Flexible keyword (Flying innately, R3543000).
fn prints_flying(state: &GameState, def_id: &str, radiant: bool) -> bool {
    running_face_of(state, def_id, radiant)
        .keywords
        .iter()
        .any(|keyword| crate::layers::grants_flexible(keyword.kind()))
}

/// R1855003: scan results worst first, so Lucky keeps the best.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnomalyScan {
    Miss,
    Plain,
    Radiant,
}

/// R1855003: Radiant and plain chances in `ANOMALY_ROLL_SIDES` after `misses`, each miss a step, capped.
pub fn anomaly_chances(misses: i32) -> (i32, i32) {
    let misses = misses.max(0);
    let radiant = ANOMALY_RADIANT_CHANCE
        .saturating_add(misses.saturating_mul(ANOMALY_RADIANT_STEP))
        .clamp(0, ANOMALY_ROLL_SIDES);
    let plain = ANOMALY_PLAIN_CHANCE
        .saturating_add(misses.saturating_mul(ANOMALY_PLAIN_STEP))
        .clamp(0, ANOMALY_ROLL_SIDES - radiant);
    (radiant, plain)
}

/// R1855003: what `roll` finds: lowest Radiant, next plain.
pub fn anomaly_scan_of(roll: i32, misses: i32) -> AnomalyScan {
    let (radiant, plain) = anomaly_chances(misses);
    if roll < radiant {
        AnomalyScan::Radiant
    } else if roll < radiant + plain {
        AnomalyScan::Plain
    } else {
        AnomalyScan::Miss
    }
}

/// `scanForAnomaly`'s argument: the card a find adds.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanForAnomalyArgs {
    pub def_id: String,
}

/// R1855003: the Probes' roll, luck-based (R1438), keeping the best; a miss counts silently
/// (`PlayerState.anomaly_misses`). R8907000: only a miss is Unlucky: a plain find's cue
/// would tell the other seat it is not Radiant (§9.1).
pub fn scan_for_anomaly(args: ScanForAnomalyArgs) -> Effect {
    Effect::new("scanForAnomaly", move |ctx| {
        let player = ctx.controller;
        let misses = ctx.sink.state.players[player].anomaly_misses.unwrap_or(0);
        let lucky = ctx
            .self_
            .as_ref()
            .map_or(0, |card| lucky_on(ctx.sink.state, card))
            + luck_of(ctx.sink.state, player);
        let found = ctx.sink.rng.lucky(
            lucky,
            |rng| anomaly_scan_of(rng.int(ANOMALY_ROLL_SIDES), misses),
            |a, b| a.max(b),
        );
        let (radiant, plain) = anomaly_chances(misses);
        let odds = [
            (AnomalyScan::Miss, "Nothing", ANOMALY_ROLL_SIDES - radiant - plain),
            (AnomalyScan::Plain, "Anomaly Found!", plain),
            (AnomalyScan::Radiant, "Radiant Anomaly Found!", radiant),
        ];
        let landed = odds
            .iter()
            .find(|(scan, ..)| *scan == found)
            .map_or("", |(_, words, _)| words);
        let odds = odds.map(|(_, words, weight)| (words.to_string(), words.to_string(), f64::from(weight)));
        tell_own_chance(ctx, ChanceRoll::new(landed, lucky, odds.to_vec()));
        if found == AnomalyScan::Miss {
            ctx.sink.state.players[player].anomaly_misses = Some(misses.saturating_add(1));
            let source = ctx.live_self().cloned();
            crate::unlucky::note_failed_roll_of(&mut ctx.sink, player, source.as_ref());
            return;
        }
        let add = add_to_hand(AddToHandArgs {
            def_id: Some(args.def_id.clone()),
            radiant: (found == AnomalyScan::Radiant).then_some(true),
            ..AddToHandArgs::default()
        });
        (add.apply)(ctx);
    })
}
