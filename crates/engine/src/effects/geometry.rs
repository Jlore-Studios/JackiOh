//! Board geometry and damage routing verbs (Stinkyscape+, R3554000–R3554009).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::config::{BLACK_HOLE_LANE, SLASH_BASE_LANE, SLASH_LANES, UNIT_ZONES};
use crate::damage::{DamageArgs, DamageFlags, DamageTarget, deal_damage};
use crate::effects::choose::{ChooseModeArgs, choose_mode, chosen_options};
use crate::effects::targets::{
    BoardScope, PlayerSpec, ScopeSide, TargetSpec, cards_in_scope, resolve_target,
};
use crate::geometry::{BlackHole, ChainKind};
use crate::script::{Effect, EffectContext};
use crate::state::{BoardPlace, CardInstance, PendingChoice, find_instance, find_instance_mut};
use crate::wire::{
    CardType, GameEvent, KeywordKind, PLAYER_IDS, PlayerId, PromptKind, Row, Selection, Zone, ZoneRef,
    opponent_of,
};
use crate::zones::BOTH_ROWS;

/// `openBlackHole`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OpenBlackHoleArgs {
    /// Radiant: only the opponent's, at their turn start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_only: Option<bool>,
    /// R3561000: the permanents it closes after; `None`: the engine's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<i32>,
    /// R4440050: pulls at turn end instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_end: Option<bool>,
    /// R7905000: swallows and pulls Dormant piles too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swallows_dormant: Option<bool>,
}

/// R3554000 (S+ #77): open a Black Hole mid-lane, replacing any open one.
pub fn open_black_hole(args: OpenBlackHoleArgs) -> Effect {
    Effect::new("openBlackHole", move |ctx| {
        let pulls = if args.opponent_only == Some(true) {
            Some(opponent_of(ctx.controller))
        } else {
            None
        };
        ctx.state.black_hole = Some(BlackHole {
            capacity: args.capacity,
            at_end: (args.at_end == Some(true)).then_some(true),
            swallows_dormant: (args.swallows_dormant == Some(true)).then_some(true),
            ..BlackHole::new(BLACK_HOLE_LANE, pulls)
        });
    })
}

/// R8364002 (PB #12 Rotator): every enemy Unit moves one lane right, the last wrapping round to the first.
pub fn step_enemy_row() -> Effect {
    Effect::new("stepEnemyRow", |ctx| {
        step_row_now(ctx, opponent_of(ctx.controller))
    })
}

/// `stepRow`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StepRowArgs {
    pub player: PlayerId,
}

/// R9983006 (PB #32 Conveyor Belt): `step_enemy_row` for `player`'s Units.
pub fn step_row(args: StepRowArgs) -> Effect {
    Effect::new("stepRow", move |ctx| step_row_now(ctx, args.player))
}

fn step_row_now(ctx: &mut EffectContext<'_>, player: PlayerId) {
    for (instance_id, from_lane, to_lane) in crate::geometry::step_row_right(ctx.state, player) {
        ctx.events.push(GameEvent::UnitMoved {
            instance_id,
            player,
            row: Row::Units,
            from_lane,
            to_lane,
        });
    }
}

/// `slashBoard`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SlashBoardArgs {
    /// One of `SLASH_LANES`, default `SLASH_BASE_LANE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
}

/// R3554002 (S+ #78): exile the lane's permanents, Dormant too, and void it for good; a second slash or a
/// lane off `SLASH_LANES` does nothing. R7867007: one that can't be exiled is Bounced.
pub fn slash_board(args: SlashBoardArgs) -> Effect {
    Effect::new("slashBoard", move |ctx| {
        if ctx.state.slashed_lane.is_some() {
            return;
        }
        let lane = args.lane.unwrap_or(SLASH_BASE_LANE);
        if !SLASH_LANES.contains(&lane) {
            return;
        }
        let mut met: Vec<String> = Vec::new();
        for player in PLAYER_IDS {
            for row in BOTH_ROWS {
                let slot = crate::zones::ZoneSlot { player, row, lane };
                // A covering GIGA goes once, by its anchor.
                if let Some(found) = crate::giga::covering(ctx.state, slot).cloned()
                    && !met.contains(&found.id)
                {
                    met.push(found.id.clone());
                    if let Some(at) = crate::zones::slot_of(ctx.state, &found) {
                        clear_zone(ctx, at);
                    }
                    continue;
                }
                clear_zone(ctx, slot);
            }
        }
        ctx.state.slashed_lane = Some(lane);
    })
}

/// R3554002: exile what stands at `slot`; R7867007: a card that can't be exiled (R7781010) is Bounced to its
/// owner's hand instead, so the void strands nothing.
fn clear_zone(ctx: &mut EffectContext<'_>, slot: crate::zones::ZoneSlot) {
    crate::geometry::exile_zone(ctx, slot);
    for card in crate::zones::zone_contents(ctx.state, slot) {
        if let Some(live) = find_instance(ctx.state, &card.id).cloned() {
            crate::effects::move_::bounce_card(ctx, &live);
        }
    }
}

/// R3554002: the Radiant lane pick, a `mode` prompt over `SLASH_LANES` (so the AI and timeout answer it).
pub fn ask_slash_lane(step: impl Into<String>) -> Effect {
    let options: Vec<String> = SLASH_LANES.iter().map(|lane| lane.to_string()).collect();
    let labels = SLASH_LANES
        .iter()
        .map(|lane| (lane.to_string(), format!("Lane {lane}")))
        .collect();
    choose_mode(ChooseModeArgs {
        options,
        step: step.into(),
        prompt: Some(SLASH_PROMPT.to_string()),
        data: None,
        by: None,
        labels: Some(labels),
    })
}

/// R3554002: the lane pick's question, which names it.
const SLASH_PROMPT: &str = "Slash the board: choose the lane";

/// R5718000: a slash lane pick's lanes.
pub(crate) fn slash_lane_places(pending: &PendingChoice) -> Option<IndexMap<String, BoardPlace>> {
    if pending.kind != PromptKind::Mode || pending.prompt != SLASH_PROMPT {
        return None;
    }
    Some(
        mode_options(pending)
            .filter_map(|(key, option)| {
                let lane: i32 = option.parse().ok()?;
                SLASH_LANES.contains(&lane).then(|| (key, BoardPlace::lane(lane)))
            })
            .collect(),
    )
}

pub(crate) fn mode_options(pending: &PendingChoice) -> impl Iterator<Item = (String, &str)> {
    pending
        .options
        .iter()
        .filter_map(|option| match &option.selection {
            Selection::Mode { option: picked } => Some((option.key.clone(), picked.as_str())),
            _ => None,
        })
}

/// R5718000: a line tile Discover's enemy zones (y 2 Units, 3 backrow).
pub(crate) fn line_places(pending: &PendingChoice) -> Option<IndexMap<String, BoardPlace>> {
    if pending.kind != PromptKind::Mode || pending.resume.step != LINE_STEP {
        return None;
    }
    let enemy = opponent_of(pending.player_id);
    Some(
        mode_options(pending)
            .filter_map(|(key, option)| {
                let (x, y) = option_point(option)?;
                let row = if y == 2 { Row::Units } else { Row::Backrow };
                Some((key, BoardPlace::zone(enemy, row, x + 1)))
            })
            .collect(),
    )
}

/// R3554002: the slash lane an answer picked, if any.
pub fn chosen_slash_lane(ctx: &EffectContext<'_>) -> Option<i32> {
    chosen_options(ctx)
        .iter()
        .filter_map(|option| option.parse::<i32>().ok())
        .find(|lane| SLASH_LANES.contains(lane))
}

/// R5482004 (S+ #78 Radiant): mark the controller for good: a slashed board's Spell cast on one half is cast
/// on both, Left first (`play_steps::cast_half_chosen`). Idempotent.
pub fn duplicate_across_halves() -> Effect {
    Effect::new("duplicateAcrossHalves", move |ctx| {
        let player = ctx.controller;
        let marked = ctx.state.both_halves.get_or_insert_with(Vec::new);
        if !marked.contains(&player) {
            marked.push(player);
        }
    })
}

/// R3554005: the rules a line runs under (#109, #126, #127).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRules {
    /// Damage to each Unit on the line.
    pub amount: i32,
    /// Enemy tiles offered; `None`, all.
    pub offers: Option<i32>,
    /// Hit each neighbour too, `via` Cleave.
    pub cleave: bool,
    /// Draws the line as a laser (Corvus).
    pub laser: bool,
    /// Pierces Armor; S+ T-AI-7 does not (R3571000).
    pub pierce: bool,
}

/// R3554005: the resume step the tile answer re-enters.
pub const LINE_STEP: &str = "lineTile";

/// R3554005: a cell as the prompt names it, `"x,y"` from the caster's seat.
fn line_option(x: i32, y: i32) -> String {
    format!("{x},{y}")
}

/// R3554005: the cell an option names, if any.
fn option_point(option: &str) -> Option<(i32, i32)> {
    let (x, y) = option.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// R3554005: the enemy-tile Discover, drawn on opening, of enemy cells off the void lane and on the source's
/// half.
pub fn line_damage_begin(rules: LineRules) -> Vec<Effect> {
    vec![Effect::new("lineTile", move |ctx| {
        let half = ctx
            .self_
            .as_ref()
            .and_then(|source| crate::geometry::half_of_card(ctx.state, source));
        let void = ctx.state.slashed_lane;
        let mut free: Vec<(i32, i32)> = Vec::new();
        for lane in 1..=UNIT_ZONES {
            if void == Some(lane) || !crate::geometry::lane_in_half(ctx.state, lane, half) {
                continue;
            }
            // y 2 and 3 from the caster's seat: enemy Units, then backrow.
            free.push((lane - 1, 2));
            free.push((lane - 1, 3));
        }
        let mut offered: Vec<(i32, i32)> = match rules.offers {
            Some(n) => ctx
                .sink
                .rng
                .shuffle(&free)
                .into_iter()
                .take(n.max(0) as usize)
                .collect(),
            None => free,
        };
        offered.sort();
        let options: Vec<String> = offered.iter().map(|(x, y)| line_option(*x, *y)).collect();
        let labels = offered
            .iter()
            .map(|(x, y)| {
                let side = if *y == 2 { "enemy Units" } else { "enemy backrow" };
                (line_option(*x, *y), format!("Lane {}, {side}", x + 1))
            })
            .collect();
        let ask = choose_mode(ChooseModeArgs {
            options,
            step: LINE_STEP.to_string(),
            prompt: Some("Discover an enemy tile".to_string()),
            data: None,
            by: None,
            labels: Some(labels),
        });
        (ask.apply)(ctx);
    })]
}

/// Whether `card` is a field Unit face the line meets, not Dormant.
fn is_line_unit(state: &crate::state::GameState, card: &CardInstance) -> bool {
    crate::zones::is_unit_face(state, card) && !crate::slumber::is_slumbering(card)
}

/// R3554005: the answer: the source-to-tile line (as KY's papaya draws it) hits every Unit on it, either
/// side.
pub fn line_damage_answered(rules: LineRules, ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(source) = ctx.live_self().cloned() else {
        return Vec::new();
    };
    let Some(at) = crate::zones::slot_of(ctx.state, &source) else {
        return Vec::new();
    };
    let Some((x, y)) = chosen_options(ctx)
        .iter()
        .filter_map(|option| option_point(option))
        .next()
    else {
        return Vec::new();
    };
    let to = crate::subsystems::papaya::zone_of_point(
        ctx.controller,
        &crate::subsystems::papaya::PapayaPoint { x, y },
    );
    let from = ZoneRef {
        player: at.player,
        row: at.row,
        lane: at.lane,
    };
    let cells = crate::geometry::line_cells(&from, &to);
    let mut drawn: Vec<ZoneRef> = vec![from];
    drawn.extend(cells.iter().copied());
    let player = ctx.controller;
    let laser = rules.laser;
    let mut effects = vec![Effect::new("lineDrawn", move |ctx| {
        ctx.events.push(GameEvent::LineDrawn {
            player,
            cells: drawn.clone(),
            laser: laser.then_some(true),
        });
    })];
    // The Units on the line, each once, in lane order.
    let mut ids: Vec<String> = Vec::new();
    for cell in cells {
        let slot = crate::zones::ZoneSlot {
            player: cell.player,
            row: cell.row,
            lane: cell.lane,
        };
        if let Some(found) = crate::giga::occupant_at(ctx.state, slot).cloned()
            && is_line_unit(ctx.state, &found)
            && !ids.contains(&found.id)
        {
            ids.push(found.id.clone());
        }
    }
    let amount = rules.amount;
    let cleave = rules.cleave;
    let pierce = rules.pierce;
    effects.push(Effect::new("lineDamage", move |ctx| {
        let Some(source) = ctx.live_self().cloned().or(ctx.self_.clone()) else {
            return;
        };
        let mut hit: Vec<String> = Vec::new();
        for id in &ids {
            let Some(live) = find_instance(ctx.state, id).cloned() else {
                continue;
            };
            if !is_line_unit(ctx.state, &live) {
                continue;
            }
            deal_damage(
                ctx,
                DamageArgs {
                    source: Some(source.clone()),
                    target: DamageTarget::Unit {
                        instance: live.clone(),
                    },
                    amount,
                    flags: Some(DamageFlags {
                        ignore_armor: pierce.then_some(true),
                        ..DamageFlags::default()
                    }),
                },
            );
            hit.push(live.id.clone());
            if !cleave {
                continue;
            }
            // Each unhit neighbour.
            let mut neighbours: Vec<CardInstance> = Vec::new();
            for slot in crate::giga::adjacent_slots(ctx.state, &live) {
                if let Some(found) = crate::giga::occupant_at(ctx.state, slot).cloned()
                    && is_line_unit(ctx.state, &found)
                    && crate::zones::is_adjacent_card(ctx.state, &live, &found)
                    && !hit.contains(&found.id)
                    && !ids.contains(&found.id)
                {
                    neighbours.push(found);
                }
            }
            for found in neighbours {
                deal_damage(
                    ctx,
                    DamageArgs {
                        source: Some(source.clone()),
                        target: DamageTarget::Unit {
                            instance: found.clone(),
                        },
                        amount,
                        flags: Some(DamageFlags {
                            ignore_armor: pierce.then_some(true),
                            via: Some(KeywordKind::Cleave),
                            ..DamageFlags::default()
                        }),
                    },
                );
                hit.push(found.id.clone());
            }
        }
    }));
    effects
}

/// `chainLightning`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChainLightningArgs {
    pub to: TargetSpec,
    pub amount: i32,
}

/// Next slots from `unit` as it stood when hit: same-row neighbours, its lane's other row.
fn chain_slots(state: &crate::state::GameState, unit: &CardInstance) -> Vec<crate::zones::ZoneSlot> {
    let mut slots = crate::giga::adjacent_slots(state, unit);
    if let Zone::Field { player, row, .. } = unit.zone {
        let other = crate::giga::other_row(row);
        for lane in crate::giga::lanes_of(unit) {
            slots.push(crate::zones::ZoneSlot {
                player,
                row: other,
                lane,
            });
        }
    }
    slots
}

/// R3554006 (#38 Arc): hit a Unit for `amount`, then jump at random to an unhit Unit beside any hit until
/// none is left: the whole connected group is hit whatever the draws.
pub fn chain_lightning(args: ChainLightningArgs) -> Effect {
    Effect::new("chainLightning", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.to) else {
            return;
        };
        let source = ctx.self_.clone();
        chain_jumps(ctx, source, instance, args.amount, None, true);
    })
}

/// R3554006's walk from `first`: hit it (when `hit_first`), then jump as `chain_lightning` does, each jump
/// `amount` with `flags`. R5865214: an attack's chain starts past the hit its strike made.
pub(crate) fn chain_jumps(
    sink: &mut crate::script::EngineSink<'_>,
    source: Option<CardInstance>,
    first: CardInstance,
    amount: i32,
    flags: Option<DamageFlags>,
    hit_first: bool,
) {
    let mut struck: Vec<CardInstance> = Vec::new();
    let mut next = Some(first);
    let mut hit_this = hit_first;
    while let Some(last) = next {
        if hit_this
            && let Some(live) = find_instance(sink.state, &last.id).cloned()
            && is_line_unit(sink.state, &live)
        {
            deal_damage(
                sink,
                DamageArgs {
                    source: source.clone(),
                    target: DamageTarget::Unit { instance: live },
                    amount,
                    flags,
                },
            );
        }
        hit_this = true;
        // The unit as hit anchors later jumps, dead or alive.
        struck.push(last);
        let hit: Vec<&str> = struck.iter().map(|unit| unit.id.as_str()).collect();
        let mut candidates: Vec<CardInstance> = Vec::new();
        for done in &struck {
            for slot in chain_slots(sink.state, done) {
                if let Some(found) = crate::giga::occupant_at(sink.state, slot).cloned()
                    && is_line_unit(sink.state, &found)
                    && crate::zones::acts_on_field(sink.state, &found)
                    && !hit.contains(&found.id.as_str())
                    && !candidates.iter().any(|unit: &CardInstance| unit.id == found.id)
                    && crate::geometry::reaches(sink.state, source.as_ref(), &found)
                {
                    candidates.push(found);
                }
            }
        }
        next = sink.rng.pick(&candidates).cloned();
    }
}

/// `chainUnits`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChainUnitsArgs {
    pub side: PlayerSpec,
    pub kind: ChainKind,
}

/// R3554007 (S+ #7): chain `side`'s field Units for good: chained enemies each take what one takes; chained
/// allies split it, rounded down.
pub fn chain_units(args: ChainUnitsArgs) -> Effect {
    Effect::new("chainUnits", move |ctx| {
        let next = ctx.state.chains_made.unwrap_or(0) + 1;
        ctx.state.chains_made = Some(next);
        let side = match args.side {
            PlayerSpec::SelfSide => ScopeSide::SelfSide,
            PlayerSpec::Enemy => ScopeSide::Enemy,
        };
        let scope = BoardScope {
            side: Some(side),
            rows: None,
            types: Some(vec![CardType::Unit]),
            tags: None,
            not_tags: None,
            exclude_self: None,
            win_rate_below: None,
        };
        let ids: Vec<String> = cards_in_scope(ctx, &scope)
            .iter()
            .map(|unit| unit.id.clone())
            .collect();
        if args.kind == ChainKind::Spread && !ids.is_empty() {
            ctx.state.spread_chains.get_or_insert_with(Vec::new).push(next);
        }
        for id in ids {
            let Some(live) = find_instance_mut(ctx.state, &id) else {
                continue;
            };
            match args.kind {
                ChainKind::Shared | ChainKind::Spread => live.shared_chain = Some(next),
                ChainKind::Split => live.split_chain = Some(next),
            }
        }
    })
}
