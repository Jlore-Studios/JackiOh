//! Degrade and Upgrade (B3.4, R386; players say Nerf and Buff, R1320) and Classic+ #41 KY's Constant's set
//! number: the verbs that write `tuning`. One application is one change from the rows that can change the
//! card now (B3.4 rule 3), times its multiplier (R1160, ME-TUNEMULT, Meditative #84):
//!
//! ```text
//!   | Row     | Degrade                          | Upgrade                         | Can apply to
//!   | cost    | `costMod` +1, never above (4)    | −1, never below (0)             | in a deck or a hand; never X-cost (R65)
//!   | stats   | −4 split, k to attack            | +4 split                        | a Unit or a card with stats
//!   | keyword | remove one it has                | add one it lacks                | add: see below
//!   | x       | one numbered keyword or X worse  | one better                      | never below 1
//!   | number  | one declared number a step worse | one step better                 | within its bounds
//!   | plague  | remove a Plague Counter          | place one                       | a `usesPlague` card on the field
//! ```
//!
//! Only changes live where the card is (R3888000, `tune_live.rs`): no spent cost (R1748000) or paid Tribute
//! (R2261000); a hidden Nerf reads the being-played column (R1845001). Upgrade keywords: R21 (Unit), R2436000
//! (Field Spell), R1748001 (damaging Spell), R2657005 (Flashback), R2727000 (Cloaked); it may remove Crater
//! (R2727001).
//!
//! R442: row, then item, uniformly; one choice draws nothing (R129), nor does an unchangeable card (Immutable
//! first, rule 2).
//!
//! Events: `degraded` / `upgraded` with `hiddenFrom` (R177), one per application, `none` if unchanged (R440).
//! Only `discover_number` prompts, last, so no pause splits an application (R113).

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::alt_play::priced_type_of;
use crate::brittle_count::active_brittle_count;
use crate::config::{
    MANA_CEILING, TUNE_ATTACK_FLOOR, TUNE_BUFF_ANY_KEYWORDS, TUNE_BUFF_HAND_KEYWORDS, TUNE_BUFF_HAND_REMOVES,
    TUNE_BUFF_REMOVES, TUNE_COST_CAP, TUNE_COST_FLOOR, TUNE_COST_STEP, TUNE_DAMAGE_KEYWORDS,
    TUNE_FIELD_SPELL_KEYWORDS, TUNE_HARMFUL_KEYWORDS, TUNE_HEALTH_FLOOR, TUNE_MULTIPLIER_NONE,
    TUNE_NERF_HAND_KEYWORDS, TUNE_NERF_UNIT_KEYWORDS, TUNE_PLAGUE_STEP, TUNE_STAT_TOTAL, TUNE_X_STEP,
};
use crate::layers::{card_keywords, printed_keywords_of, stats_with_buffs, unclamped_attack, unit_view};
use crate::mana::is_x_cost;
use crate::numbers::{
    NumberRef, NumberedKey, current_stats, number_key, number_on, number_ref_id, numbered_keywords_on,
    numbers_on, own_cost, parse_number_ref,
};
use crate::params::{set_param, step_param, steppable_params_in};
use crate::prompts::{OpenPromptArgs, open_prompt, resume_self};
use crate::script::{Effect, EffectContext};
use crate::state::{BrittleCounter, CardInstance, GameState, PromptOption, find_instance, find_instance_mut};
use crate::tuning::{TUNED_FLOOR, X_KEY, add_step, tidy_tuning, tuned_count, tuning_of, unlucky_of, x_of};
use crate::wire::{
    CardType, GameEvent, Keyword, KeywordKind, PromptKind, Selection, TuningChange, ZoneName, has_keyword,
};

use super::buff::candidates_beside;
use super::card_scope::{CardScope, CardScopeOptions, cards_in_card_scope, unreadable_by};
use super::targets::{TargetSpec, instance_of, instance_on_its_stay, resolve_target};
use super::tune_live::{TuneActs, TuneZone, is_live, keyword_acts, numbered_acts, tune_zone_of};
use crate::damage::DamageTarget;

/// Which way a change goes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TuneDirection {
    #[serde(rename = "degrade")]
    Degrade,
    #[serde(rename = "upgrade")]
    Upgrade,
}

impl TuneDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            TuneDirection::Degrade => "degrade",
            TuneDirection::Upgrade => "upgrade",
        }
    }
}

/// R1160: the face's `tune_multiplier` for that direction; none on Vanilla, at least plain.
pub fn tune_multiplier_of(state: &GameState, card: &CardInstance, direction: TuneDirection) -> i32 {
    let flags = crate::scripts::flags_of(state, card);
    let named = match direction {
        TuneDirection::Degrade => flags.tune_multiplier.and_then(|flags| flags.degrade),
        TuneDirection::Upgrade => flags.tune_multiplier.and_then(|flags| flags.upgrade),
    };
    named.unwrap_or(TUNE_MULTIPLIER_NONE).max(TUNE_MULTIPLIER_NONE)
}

/// Which cards it reaches: one named (`target`, R81; `{ of: "self" }`; `instanceId`), a `scope`, or `random`
/// of it (R60); `times` per card (B3.4 rule 1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TuneArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<CardScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times: Option<i32>,
}

// The menu (B3.4 rule 3)

/// One applicable row and its change.
struct MenuRow {
    row: TuneRow,
    apply: MenuApply,
}

/// A drawn row's change, as read at build time.
enum MenuApply {
    /// `costMod` moves by `delta`.
    Cost { delta: i32 },
    /// A split floored by `attack` and `health`; R1160: `total` is scaled.
    Stats { attack: i32, health: i32, total: i32 },
    /// A keyword row: `count` keywords removed (`own` for the event) or added; a Degrade may add a harmful
    /// one (R2657005's Crater), an Upgrade remove one (R2657005). The first draw spans both, `remove`
    /// first; later ones (R1160) keep its way.
    Keyword {
        own: Vec<Keyword>,
        remove: Vec<KeywordKind>,
        add: Vec<Keyword>,
        count: i32,
    },
    /// One X item drawn and written.
    X { items: Vec<XItem> },
    /// One declared number stepped: `(key, steps, delta)`.
    Number { items: Vec<(String, i32, i32)> },
    /// R1748002: `amount` Plague Counters placed (Upgrade) or removed (Degrade).
    Plague { amount: i32 },
}

/// B3.4 rule 3's menu rows, in its order.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TuneRow {
    #[serde(rename = "cost")]
    Cost,
    #[serde(rename = "stats")]
    Stats,
    #[serde(rename = "keyword")]
    Keyword,
    #[serde(rename = "x")]
    X,
    #[serde(rename = "number")]
    Number,
    #[serde(rename = "plague")]
    Plague,
}

/// Keywords now: five layers in the unit row or backrow-standing (§10.4, R1081000), else four.
fn keywords_now(state: &GameState, card: &CardInstance) -> Vec<Keyword> {
    if crate::zones::in_units_row_or_standing(state, card) {
        unit_view(state, card).keywords
    } else {
        card_keywords(state, card)
    }
}

/// A uniform pick (R442), drawing nothing when there is one choice (R129).
fn pick_one<'a, T>(ctx: &mut EffectContext<'_>, items: &'a [T]) -> &'a T {
    if items.len() == 1 {
        return &items[0];
    }
    match ctx.rng.pick(items) {
        Some(picked) => picked,
        None => panic!("B3.4: a menu row was offered with nothing in it"),
    }
}

/// B3.4 rule 3, cost: one step toward (4) or (0); never X-cost (R65); only while unpaid (R3888000, R1748000,
/// R1845001) and not in a graveyard or exile (R766, R3596001). R1160: `times` steps.
fn cost_row(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Option<MenuRow> {
    if !is_live(state, card, zone, TuneActs::Price) {
        return None;
    }
    let own = own_cost(state, card)?;
    let delta = match direction {
        TuneDirection::Degrade => (TUNE_COST_STEP * times).min(TUNE_COST_CAP - own),
        TuneDirection::Upgrade => 0 - (TUNE_COST_STEP * times).min(own - TUNE_COST_FLOOR),
    };
    if (direction == TuneDirection::Degrade && delta <= 0)
        || (direction == TuneDirection::Upgrade && delta >= 0)
    {
        return None;
    }
    Some(MenuRow {
        row: TuneRow::Cost,
        apply: MenuApply::Cost { delta },
    })
}

/// B3.4 rule 3, stats: a split, k to attack. A Degrade's floors (attack 0, health 1) eat what they refuse, so
/// it needs room. On the field max health moves, damage stays (B3.4 rule 6). Lasting (R3888000).
fn stats_row(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Option<MenuRow> {
    if !is_live(state, card, zone, TuneActs::Lasting) {
        return None;
    }
    let stats = current_stats(state, card)?;
    if direction == TuneDirection::Degrade
        && stats.attack <= TUNE_ATTACK_FLOOR
        && stats.health <= TUNE_HEALTH_FLOOR
    {
        return None;
    }
    Some(MenuRow {
        row: TuneRow::Stats,
        apply: MenuApply::Stats {
            attack: stats.attack,
            health: stats.health,
            total: TUNE_STAT_TOTAL * times,
        },
    })
}

const HARMFUL: &[KeywordKind] = TUNE_HARMFUL_KEYWORDS;

/// B3.4 rule 3, keyword. A Degrade removes one of the card's own keywords (not aura-lent, never harmful),
/// every entry of it, or adds Crater (R2657005). An Upgrade adds R21's (Unit), R1748001's (non-Unit),
/// R2657005's Flashback, then R2727000's Cloaked; or removes its own Can't attack, Can't Defend or Crater
/// (R2727001). Only where live (R3888000); nothing added to Vanilla; face-down reads as itself (R783005).
fn keyword_row(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Option<MenuRow> {
    let live = |kind: KeywordKind| is_live(state, card, zone, keyword_acts(kind));
    let (own, add): (Vec<Keyword>, Vec<Keyword>) = if direction == TuneDirection::Degrade {
        let own: Vec<Keyword> = card_keywords(state, card)
            .into_iter()
            .filter(|keyword| !HARMFUL.contains(&keyword.kind()))
            .collect();
        (own, nerf_candidates(state, card))
    } else {
        let own: Vec<Keyword> = card_keywords(state, card)
            .into_iter()
            .filter(|keyword| {
                TUNE_BUFF_REMOVES.contains(&keyword.kind())
                    || TUNE_BUFF_HAND_REMOVES.contains(&keyword.kind())
            })
            .collect();
        let add = if card.vanilla {
            Vec::new()
        } else {
            let held = keywords_now(state, card);
            let mut add: Vec<Keyword> = if priced_type_of(state, card) == CardType::Unit {
                // R21, R781004: from the combat pool, never Taunt beside Indestructible.
                candidates_beside(&held)
            } else {
                non_unit_candidates(state, card, &held)
            };
            add.extend(lacking(&held, TUNE_BUFF_ANY_KEYWORDS));
            add.extend(buff_hand_candidates(state, card, &held));
            add
        };
        (own, add)
    };
    let own: Vec<Keyword> = own.into_iter().filter(|keyword| live(keyword.kind())).collect();
    let add: Vec<Keyword> = add.into_iter().filter(|keyword| live(keyword.kind())).collect();
    let remove: Vec<KeywordKind> = own
        .iter()
        .map(|keyword| keyword.kind())
        .collect::<IndexSet<KeywordKind>>()
        .into_iter()
        .collect();
    if remove.is_empty() && add.is_empty() {
        return None;
    }
    Some(MenuRow {
        row: TuneRow::Keyword,
        apply: MenuApply::Keyword {
            own,
            remove,
            add,
            count: times,
        },
    })
}

/// `kinds` that `held` lacks, in order.
fn lacking(held: &[Keyword], kinds: &[KeywordKind]) -> Vec<Keyword> {
    kinds
        .iter()
        .filter(|kind| !has_keyword(held, **kind))
        .map(|kind| Keyword::of_kind(*kind, 0))
        .collect()
}

/// R2657005: a Nerf's harmful additions: Crater where live (R3888000), then R5236011's Fragile on a Unit.
/// Never Can't attack or Can't Defend, nothing on Vanilla; Unlucky is the X row's (R5236021).
fn nerf_candidates(state: &GameState, card: &CardInstance) -> Vec<Keyword> {
    if card.vanilla {
        return Vec::new();
    }
    let card_type = priced_type_of(state, card);
    if !matches!(
        card_type,
        CardType::Unit | CardType::FieldSpell | CardType::Trap | CardType::FieldTrap
    ) {
        return Vec::new();
    }
    let held = keywords_now(state, card);
    let mut add = lacking(&held, TUNE_NERF_HAND_KEYWORDS);
    if card_type == CardType::Unit {
        add.extend(lacking(&held, TUNE_NERF_UNIT_KEYWORDS));
    }
    add
}

/// R2727000: Cloaked, if lacking, on a Unit, Spell or Field Spell, never a Trap (R783004); hand-only
/// (R2577000), so live in a deck or hand (R3888000).
fn buff_hand_candidates(state: &GameState, card: &CardInstance, held: &[Keyword]) -> Vec<Keyword> {
    if !matches!(
        priced_type_of(state, card),
        CardType::Unit | CardType::Spell | CardType::FieldSpell
    ) {
        return Vec::new();
    }
    lacking(held, TUNE_BUFF_HAND_KEYWORDS)
}

/// R1748001: a non-Unit's Buff keywords: a Field Spell's (R2436000), then a damaging Spell's, if lacking.
fn non_unit_candidates(state: &GameState, card: &CardInstance, held: &[Keyword]) -> Vec<Keyword> {
    let card_type = priced_type_of(state, card);
    let mut kinds: Vec<KeywordKind> = Vec::new();
    if card_type == CardType::FieldSpell {
        kinds.extend_from_slice(TUNE_FIELD_SPELL_KEYWORDS);
    }
    if matches!(card_type, CardType::Spell | CardType::FieldSpell)
        && crate::catalog::def_of(Some(state), &card.def_id).deals_damage == Some(true)
    {
        kinds.extend_from_slice(TUNE_DAMAGE_KEYWORDS);
    }
    kinds
        .into_iter()
        .filter(|kind| !has_keyword(held, *kind))
        .map(|kind| Keyword::of_kind(kind, 0))
        .collect()
}

fn remove_kind(state: &mut GameState, card_id: &str, kind: KeywordKind) {
    let Some(snapshot) = find_instance(state, card_id).cloned() else {
        return;
    };
    let printed = printed_keywords_of(state, &snapshot)
        .iter()
        .any(|keyword| keyword.kind() == kind);
    let Some(card) = find_instance_mut(state, card_id) else {
        return;
    };
    let tuning = tuning_of(card);
    if printed {
        let mut removed = tuning.remove_keywords.clone().unwrap_or_default();
        if !removed.contains(&kind) {
            removed.push(kind);
            tuning.remove_keywords = Some(removed);
        }
    }
    let added: Vec<Keyword> = tuning
        .add_keywords
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|keyword| keyword.kind() != kind)
        .collect();
    tuning.add_keywords = Some(added);
    card.granted_keywords.retain(|keyword| keyword.kind() != kind);
    tidy_tuning(card);
}

/// `loseKeyword`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LoseKeywordArgs {
    pub target: TargetSpec,
    pub kind: KeywordKind,
}

/// R3567004 (S+ #4 Wolf's Maw): lose one keyword as a Nerf removes it: printed via a `remove_keywords` tuning
/// (every zone, R78), granted outright. Immutable keeps it (R23).
pub fn lose_keyword(args: LoseKeywordArgs) -> Effect {
    Effect::new("loseKeyword", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        if crate::layers::is_immutable(ctx.state, &card) {
            return;
        }
        remove_kind(ctx.state, &card.id, args.kind);
        // R6554000: what a lost Lucky or Unlucky cancelled stays gone.
        crate::luck::settle(ctx.state, &card.id);
    })
}

/// One X-row number and its write.
struct XItem {
    key: String,
    before: i32,
    after: i32,
    write: XWrite,
}

/// What an X item writes.
enum XWrite {
    /// One more X step on `key` in `tuning.x`.
    Step { key: String, delta: i32 },
    /// A Brittle count in force set to `count`.
    Brittle { brittle: BrittleCounter, count: i32 },
}

fn write_x(state: &mut GameState, card_id: &str, write: &XWrite) {
    let Some(card) = find_instance_mut(state, card_id) else {
        return;
    };
    match write {
        XWrite::Step { key, delta } => {
            let tuning = tuning_of(card);
            tuning.x = Some(add_step(tuning.x.as_ref(), key, *delta));
            tidy_tuning(card);
        }
        XWrite::Brittle { brittle, count } => {
            card.brittle = Some(BrittleCounter {
                count: *count,
                ..*brittle
            });
        }
    }
}

/// With one more X step on `key`, to read.
fn with_x_step(card: &CardInstance, key: &str, delta: i32) -> CardInstance {
    let mut tuning = card.tuning.clone().unwrap_or_default();
    tuning.x = Some(add_step(
        card.tuning.as_ref().and_then(|t| t.x.as_ref()),
        key,
        delta,
    ));
    CardInstance {
        tuning: Some(tuning),
        ..card.clone()
    }
}

/// B3.4 rule 3, X: a numbered keyword or X, one `TUNE_X_STEP` (more is better but for Tribute), floored at
/// `TUNED_FLOOR`. A Brittle count in force moves itself (B3.3 rule 5); an unchosen X always moves. Live only
/// (R3888000): X until resolved (SPEC §8.7 row 69), Tribute until paid (R2261000, R1845001), Echo until
/// played.
fn x_items(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Vec<XItem> {
    let mut items: Vec<XItem> = Vec::new();
    let better = if direction == TuneDirection::Upgrade {
        TUNE_X_STEP * times
    } else {
        -TUNE_X_STEP * times
    };
    let step = |key: &str, delta: i32| XWrite::Step {
        key: key.to_string(),
        delta,
    };

    if is_x_cost(state, card) && is_live(state, card, zone, TuneActs::AtResolve) {
        match card.x {
            None => items.push(XItem {
                key: X_KEY.to_string(),
                before: 0,
                after: better,
                write: step(X_KEY, better),
            }),
            Some(x) => {
                // R5148000: X caps at `MANA_CEILING`.
                let before = x_of(card).min(MANA_CEILING);
                let after = tuned_count(&with_x_step(card, X_KEY, better), X_KEY, x).min(MANA_CEILING);
                if after != before {
                    items.push(XItem {
                        key: X_KEY.to_string(),
                        before,
                        after,
                        write: step(X_KEY, after - before),
                    });
                }
            }
        }
    }

    for entry in numbered_keywords_on(state, card) {
        if !is_live(state, card, zone, numbered_acts(entry.key)) {
            continue;
        }
        let key: String = entry.key.as_str().to_string();
        let delta = if entry.better.as_str() == "up" {
            better
        } else {
            -better
        };
        match entry.printed {
            None => {
                let Some(brittle) = card.brittle else {
                    continue;
                };
                let after = TUNED_FLOOR.max(entry.value + delta);
                if after == entry.value {
                    continue;
                }
                items.push(XItem {
                    key,
                    before: entry.value,
                    after,
                    write: XWrite::Brittle {
                        brittle,
                        count: after,
                    },
                });
            }
            Some(printed) => {
                // R5236021: Unlucky steps from 0. R6554000: Lucky and Unlucky move as shown, less what
                // cancelled off them, so a Buff brings no cancelled Lucky back and a Nerf never takes the
                // Lucky left below the floor.
                let stepped = with_x_step(card, &key, delta);
                let (off_lucky, off_unlucky) = crate::luck::face_offsets(card);
                let after = match entry.key {
                    NumberedKey::Unlucky => crate::luck::shown(unlucky_of(&stepped, printed), off_unlucky),
                    NumberedKey::Lucky => TUNED_FLOOR.max(crate::luck::shown(
                        tuned_count(&stepped, &key, printed),
                        off_lucky,
                    )),
                    _ => tuned_count(&stepped, &key, printed),
                };
                if after == entry.value {
                    continue;
                }
                items.push(XItem {
                    write: step(&key, after - entry.value),
                    key,
                    before: entry.value,
                    after,
                });
            }
        }
    }
    items
}

fn x_row(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Option<MenuRow> {
    let items = x_items(state, card, direction, times, zone);
    if items.is_empty() {
        return None;
    }
    Some(MenuRow {
        row: TuneRow::X,
        apply: MenuApply::X { items },
    })
}

/// B3.4 rule 3, number: one declared number stepped, live in `zone` (R3888000); R1160: `times` steps.
fn number_row(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Option<MenuRow> {
    let items: Vec<(String, i32, i32)> = steppable_params_in(state, card, direction, times, zone)
        .into_iter()
        .map(|item| (item.param.key.clone(), item.steps, item.delta))
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(MenuRow {
        row: TuneRow::Number,
        apply: MenuApply::Number { items },
    })
}

/// R1748002: a field card using its Plague Counters gains `TUNE_PLAGUE_STEP` (Upgrade) or loses one if any
/// (Degrade); never Vanilla. Face-up or Dormant only (R3888000, R1487000). R1160: `times` at once.
fn plague_row(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Option<MenuRow> {
    if !is_live(state, card, zone, TuneActs::Plague)
        || card.vanilla
        || crate::catalog::def_of(Some(state), &card.def_id).uses_plague != Some(true)
        || !crate::plague::carries_plague(state, card)
    {
        return None;
    }
    if direction == TuneDirection::Degrade && crate::plague::plague_on(card) == 0 {
        return None;
    }
    Some(MenuRow {
        row: TuneRow::Plague,
        apply: MenuApply::Plague {
            amount: TUNE_PLAGUE_STEP * times,
        },
    })
}

/// Write and report a drawn row's change.
fn apply_row(
    ctx: &mut EffectContext<'_>,
    card_id: &str,
    direction: TuneDirection,
    row: &MenuRow,
) -> TuningChange {
    match &row.apply {
        MenuApply::Cost { delta } => {
            if let Some(card) = find_instance_mut(ctx.state, card_id) {
                card.cost_mod += delta;
            }
            TuningChange::Cost { delta: *delta }
        }
        MenuApply::Stats {
            attack: had_attack,
            health: had_health,
            total,
        } => {
            let k = ctx.rng.int(total + 1);
            let rest = total - k;
            let attack = if direction == TuneDirection::Upgrade {
                k
            } else {
                0 - k.min((had_attack - TUNE_ATTACK_FLOOR).max(0))
            };
            let health = if direction == TuneDirection::Upgrade {
                rest
            } else {
                0 - rest.min((had_health - TUNE_HEALTH_FLOOR).max(0))
            };
            if let Some(card) = find_instance_mut(ctx.state, card_id) {
                let tuning = tuning_of(card);
                tuning.attack = Some(tuning.attack.unwrap_or(0) + attack);
                tuning.health = Some(tuning.health.unwrap_or(0) + health);
                tidy_tuning(card);
            }
            TuningChange::Stats { attack, health }
        }
        MenuApply::Keyword {
            own,
            remove,
            add,
            count,
        } => {
            // R1160: distinct kinds; the first spans both ways (R2657005).
            let mut left: Vec<(bool, Keyword)> = remove
                .iter()
                .map(|kind| {
                    let shown = own
                        .iter()
                        .find(|keyword| keyword.kind() == *kind)
                        .cloned()
                        .unwrap_or_else(|| Keyword::of_kind(*kind, 0));
                    (false, shown)
                })
                .chain(add.iter().map(|keyword| (true, keyword.clone())))
                .collect();
            let mut picked: Vec<Keyword> = Vec::new();
            let mut way: Option<bool> = None;
            for _ in 0..(*count).max(1) {
                if left.is_empty() {
                    break;
                }
                let (added, keyword) = pick_one(ctx, &left).clone();
                way.get_or_insert(added);
                left.retain(|(kept_way, kept)| *kept_way == added && kept.kind() != keyword.kind());
                if added {
                    if let Some(card) = find_instance_mut(ctx.state, card_id) {
                        let tuning = tuning_of(card);
                        let mut gained = tuning.add_keywords.clone().unwrap_or_default();
                        gained.push(keyword.clone());
                        tuning.add_keywords = Some(gained);
                        // §10.4: gained anew, it is up (`buff::grant_to`).
                        if keyword.kind() == KeywordKind::DivineShield {
                            card.divine_shield_spent = None;
                        }
                        if keyword.kind() == KeywordKind::Reborn {
                            card.reborn_spent = None;
                        }
                    }
                } else {
                    remove_kind(ctx.state, card_id, keyword.kind());
                }
                picked.push(keyword);
            }
            let mut moved = picked.into_iter();
            let first = moved.next().expect("a keyword row always moves one");
            let also: Vec<Keyword> = moved.collect();
            TuningChange::Keyword {
                keyword: first,
                added: way == Some(true),
                also: if also.is_empty() { None } else { Some(also) },
            }
        }
        MenuApply::X { items } => {
            let item = pick_one(ctx, items);
            write_x(ctx.state, card_id, &item.write);
            TuningChange::X {
                key: item.key.clone(),
                delta: item.after - item.before,
            }
        }
        MenuApply::Number { items } => {
            let (key, steps, delta) = pick_one(ctx, items).clone();
            if let Some(card) = find_instance_mut(ctx.state, card_id) {
                step_param(card, &key, steps);
            }
            // R3778000: a following Aura draws what the number asks.
            crate::effects::buff::follow_combat_keywords(ctx, card_id);
            TuningChange::Number { key, delta }
        }
        MenuApply::Plague { amount } => {
            let Some(live) = find_instance(ctx.state, card_id).cloned() else {
                return TuningChange::Plague { delta: 0 };
            };
            // R471: a Buff places counters; a Nerf removes them.
            let delta = match direction {
                TuneDirection::Upgrade => crate::plague::place_plague_on(ctx, &live, *amount),
                TuneDirection::Degrade => 0 - crate::plague::remove_plague(ctx, &live, *amount),
            };
            TuningChange::Plague { delta }
        }
    }
}

/// B3.4 rules 1–3: the rows that can change the card in `zone` (R3888000), plague last; R1160 scales;
/// R3047003: no cost row without `with_cost`.
fn menu_of(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    times: i32,
    with_cost: bool,
    zone: TuneZone,
) -> Vec<MenuRow> {
    // Rule 2: Immutable draws nothing.
    if crate::layers::immutable_by(state, card, &keywords_now(state, card)) {
        return Vec::new();
    }
    [
        if with_cost {
            cost_row(state, card, direction, times, zone)
        } else {
            None
        },
        stats_row(state, card, direction, times, zone),
        keyword_row(state, card, direction, times, zone),
        x_row(state, card, direction, times, zone),
        number_row(state, card, direction, times, zone),
        plague_row(state, card, direction, times, zone),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// B3.4 rule 3: the applicable rows now, in order (a pure read for predicates and tests).
pub fn applicable_changes(state: &GameState, card: &CardInstance, direction: TuneDirection) -> Vec<TuneRow> {
    let Some(zone) = tune_zone_of(state, card) else {
        return Vec::new();
    };
    menu_of(state, card, direction, TUNE_MULTIPLIER_NONE, true, zone)
        .into_iter()
        .map(|row| row.row)
        .collect()
}

/// One menu item (`menu_offers`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TuneItem {
    Add(KeywordKind),
    Remove(KeywordKind),
    X(String),
    Number(String),
}

/// One menu change: row and item (`None` for one-item rows).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TuneOffer {
    pub row: TuneRow,
    pub item: Option<TuneItem>,
}

/// R3888000: every change offered now, per item, in order; `as_played` reads the being-played column (§10.5
/// step 3). Pure, for tests and the catalog sweep.
pub fn menu_offers(
    state: &GameState,
    card: &CardInstance,
    direction: TuneDirection,
    as_played: bool,
) -> Vec<TuneOffer> {
    let zone = if as_played {
        Some(TuneZone::Played)
    } else {
        tune_zone_of(state, card)
    };
    let Some(zone) = zone else {
        return Vec::new();
    };
    let mut offers: Vec<TuneOffer> = Vec::new();
    for row in menu_of(state, card, direction, TUNE_MULTIPLIER_NONE, true, zone) {
        let offer = |item: Option<TuneItem>| TuneOffer { row: row.row, item };
        match &row.apply {
            MenuApply::Cost { .. } | MenuApply::Stats { .. } | MenuApply::Plague { .. } => {
                offers.push(offer(None));
            }
            MenuApply::Keyword { remove, add, .. } => {
                offers.extend(remove.iter().map(|kind| offer(Some(TuneItem::Remove(*kind)))));
                offers.extend(
                    add.iter()
                        .map(|keyword| offer(Some(TuneItem::Add(keyword.kind())))),
                );
            }
            MenuApply::X { items } => {
                offers.extend(
                    items
                        .iter()
                        .map(|item| offer(Some(TuneItem::X(item.key.clone())))),
                );
            }
            MenuApply::Number { items } => {
                offers.extend(
                    items
                        .iter()
                        .map(|(key, _, _)| offer(Some(TuneItem::Number(key.clone())))),
                );
            }
        }
    }
    offers
}

// One application, and the cards a verb reaches

/// B3.4 rule 1: one application: a row, then the change. `matches` false cues without changing (R440). The
/// card is reread by id, so repeats draw from the latest.
pub fn tune_once(ctx: &mut EffectContext<'_>, card: &CardInstance, direction: TuneDirection, matches: bool) {
    tune_once_with(ctx, card, direction, matches, Landing::Plain);
}

/// How one application reads the menu (`tune_once_with`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Landing {
    /// Every row live where the card is (R3888000).
    Plain,
    /// No cost row (R3047003).
    SparingCost,
    /// Being played (§10.5 step 3; R1845001, R3888000).
    AsPlayed,
}

/// R3047003: a Marketplace lot's Nerf, no cost row so it keeps costing (0) (R3047001); reported as any Nerf
/// (R177, R440).
pub(crate) fn degrade_sparing_cost(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    tune_once_with(ctx, card, TuneDirection::Degrade, true, Landing::SparingCost);
}

/// R1845001, R3888000: a hidden Nerf at §10.5 step 3 (being-played column: paid price and Tribute spared);
/// reported as any Nerf (R177, R440).
pub(crate) fn degrade_as_played(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    tune_once_with(ctx, card, TuneDirection::Degrade, true, Landing::AsPlayed);
}

fn tune_once_with(
    ctx: &mut EffectContext<'_>,
    card: &CardInstance,
    direction: TuneDirection,
    matches: bool,
    landing: Landing,
) {
    let card = crate::zones::live_or(ctx.state, card);
    // R177: judged before the change moves anything.
    let hidden_from = unreadable_by(ctx.state, &card);
    let times = tune_multiplier_of(ctx.state, &card, direction);
    let zone = if landing == Landing::AsPlayed {
        Some(TuneZone::Played)
    } else {
        tune_zone_of(ctx.state, &card)
    };
    let menu = match zone {
        Some(zone) if matches => menu_of(
            ctx.state,
            &card,
            direction,
            times,
            landing == Landing::Plain,
            zone,
        ),
        _ => Vec::new(),
    };
    if menu.is_empty() && hidden_from.is_empty() {
        return;
    }
    let change = if menu.is_empty() {
        TuningChange::None
    } else {
        let row = pick_one(ctx, &menu);
        let change = apply_row(ctx, &card.id, direction, row);
        // R6554000: a Nerf's Unlucky cancels Lucky at once; a removed one leaves less to cancel.
        crate::luck::settle(ctx.state, &card.id);
        change
    };
    let hidden_from = if hidden_from.is_empty() {
        None
    } else {
        Some(hidden_from)
    };
    ctx.events.push(match direction {
        TuneDirection::Upgrade => GameEvent::Upgraded {
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            change,
            hidden_from,
        },
        TuneDirection::Degrade => GameEvent::Degraded {
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            change,
            hidden_from,
        },
    });
}

/// The card a verb names, in any zone (B3.4 rule 2).
pub(crate) fn named_card(
    ctx: &EffectContext<'_>,
    target: Option<&TargetSpec>,
    instance_id: Option<&str>,
) -> Option<CardInstance> {
    // R174: by id, on its stay.
    if let Some(instance_id) = instance_id {
        return instance_on_its_stay(ctx, instance_id);
    }
    let target = target?;
    match resolve_target(ctx, target)? {
        // Ceased (R11, R86): in no pile.
        DamageTarget::Unit { instance } if instance.zone.z() != ZoneName::Gone => Some(instance),
        _ => None,
    }
}

/// A reached card and whether it may change.
#[derive(Clone, Debug, PartialEq)]
pub struct ReachedCard {
    pub card: CardInstance,
    pub matches: bool,
}

/// The reached cards: the named one, a scope, or `random` ones (R60) drawn uniformly with hidden-pile cards
/// counted regardless of filters (R440), so odds rest on pile sizes and public cards. Scope order (R242);
/// picking all draws nothing (R129).
pub fn reached_cards(
    ctx: &mut EffectContext<'_>,
    args: &TuneArgs,
    direction: TuneDirection,
) -> Vec<ReachedCard> {
    let Some(scope) = &args.scope else {
        return named_card(ctx, args.target.as_ref(), args.instance_id.as_deref())
            .map(|card| vec![ReachedCard { card, matches: true }])
            .unwrap_or_default();
    };
    // MD-B1, R940: a Degrade is harmful.
    let aim = match direction {
        TuneDirection::Degrade => Some(crate::wire::TargetAim::Harm),
        TuneDirection::Upgrade => None,
    };
    let pool: Vec<ReachedCard> = cards_in_card_scope(
        ctx,
        scope,
        Some(&CardScopeOptions {
            whole_hidden_piles: Some(true),
            aim,
        }),
    )
    .into_iter()
    .map(|entry| ReachedCard {
        card: entry.card.clone(),
        matches: entry.matches,
    })
    .collect();
    let Some(random) = args.random else {
        return pool;
    };
    let count = random.max(0) as usize;
    if count == 0 {
        return Vec::new();
    }
    if pool.len() <= count {
        return pool;
    }
    let ids: Vec<String> = pool.iter().map(|entry| entry.card.id.clone()).collect();
    let picked: IndexSet<String> = ctx.rng.shuffle(&ids).into_iter().take(count).collect();
    pool.into_iter()
        .filter(|entry| picked.contains(&entry.card.id))
        .collect()
}

fn tune_effect(kind: &'static str, direction: TuneDirection, args: TuneArgs) -> Effect {
    Effect::new(kind, move |ctx| {
        let times = args.times.unwrap_or(1).max(0);
        if times == 0 {
            return;
        }
        for reached in reached_cards(ctx, &args, direction) {
            for _ in 0..times {
                tune_once(ctx, &reached.card, direction, reached.matches);
            }
        }
    })
}

/// B3.4, R386: Degrade (Nerf, R1320), `times` per card.
pub fn degrade(args: TuneArgs) -> Effect {
    tune_effect("degrade", TuneDirection::Degrade, args)
}

/// B3.4, R386: Upgrade (Buff, R1320), Degrade's mirror (B9 #7).
pub fn upgrade(args: TuneArgs) -> Effect {
    tune_effect("upgrade", TuneDirection::Upgrade, args)
}

// KY's Constant: a number set outright (Classic+ #41)

/// Classic+ #41: set a number to `value` as `tuning` (B3.4 rule 4): stats by the delta reaching it now,
/// others by `tuning.set` (a Brittle count in force set itself).
fn write_number(ctx: &mut EffectContext<'_>, card_id: &str, number: &NumberRef, value: i32) {
    let Some(card) = find_instance(ctx.state, card_id).cloned() else {
        return;
    };
    let state: &GameState = ctx.state;
    match number {
        NumberRef::Cost => {
            if let Some(own) = own_cost(state, &card)
                && let Some(live) = find_instance_mut(ctx.state, card_id)
            {
                live.cost_mod += value - own;
            }
        }
        NumberRef::Attack | NumberRef::Health => {
            let on_field = crate::zones::in_units_row_or_standing(state, &card);
            let attack = matches!(number, NumberRef::Attack);
            let now = if attack {
                if on_field {
                    unclamped_attack(state, &card)
                } else {
                    stats_with_buffs(state, &card).attack
                }
            } else if on_field {
                unit_view(state, &card).health
            } else {
                stats_with_buffs(state, &card).max_health - card.damage
            };
            if let Some(live) = find_instance_mut(ctx.state, card_id) {
                let tuning = tuning_of(live);
                if attack {
                    tuning.attack = Some(tuning.attack.unwrap_or(0) + (value - now));
                } else {
                    tuning.health = Some(tuning.health.unwrap_or(0) + (value - now));
                }
                tidy_tuning(live);
            }
        }
        NumberRef::Param { key } => {
            if let Some(live) = find_instance_mut(ctx.state, card_id) {
                set_param(live, key, value);
            }
            // R3778000: a following Aura draws what the number asks.
            crate::effects::buff::follow_combat_keywords(ctx, card_id);
        }
        // R2657006: the count left (R2179001), at least 1.
        NumberRef::Temporary => {
            if let Some(live) = find_instance_mut(ctx.state, card_id) {
                live.temporary = Some(value.max(TUNED_FLOOR));
            }
        }
        // R2657006: set, not placed (R471).
        NumberRef::Plague => {
            let count = value.max(0);
            if let Some(live) = find_instance_mut(ctx.state, card_id) {
                live.counters.plague = if count == 0 { None } else { Some(count) };
            }
            ctx.events.push(GameEvent::CounterChanged {
                instance_id: card_id.to_string(),
                counter: crate::wire::CounterKind::Plague,
                value: count,
                placed: None,
            });
        }
        NumberRef::Keyword { key } => {
            let key: &str = key.as_str();
            if key == "Brittle"
                && active_brittle_count(&card).is_some()
                && let Some(brittle) = card.brittle
            {
                if let Some(live) = find_instance_mut(ctx.state, card_id) {
                    live.brittle = Some(BrittleCounter {
                        count: value.max(0),
                        ..brittle
                    });
                }
                return;
            }
            // R6554000: Lucky and Unlucky are set as shown, so what cancelled off them stays off.
            let (off_lucky, off_unlucky) = crate::luck::face_offsets(&card);
            let off = if key == KeywordKind::Lucky.as_str() {
                off_lucky
            } else if key == KeywordKind::Unlucky.as_str() {
                off_unlucky
            } else {
                0
            };
            if let Some(live) = find_instance_mut(ctx.state, card_id) {
                let tuning = tuning_of(live);
                let mut set: IndexMap<String, i32> = tuning.set.clone().unwrap_or_default();
                set.insert(key.to_string(), value + off);
                tuning.set = Some(set);
                let mut x: IndexMap<String, i32> = tuning.x.clone().unwrap_or_default();
                x.shift_remove(key);
                tuning.x = Some(x);
                tidy_tuning(live);
            }
        }
    }
}

/// `setNumber`'s `which`: a reference, its option id (`number_ref_id`) or `"random"`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum NumberWhich {
    Ref(NumberRef),
    Id(String),
}

/// `setNumber`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetNumberArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    pub which: NumberWhich,
    pub value: i32,
}

/// Classic+ #41 KY's Constant: set a number to `value`; `"random"` picks uniformly (R60) among those not yet
/// `value` (R129). Missing numbers and Immutable cards (B3.4 rule 2) are left alone; `numberChanged` is
/// hidden as a Degrade's (R177).
pub fn set_number(args: SetNumberArgs) -> Effect {
    Effect::new("setNumber", move |ctx| {
        let Some(card) = named_card(ctx, args.target.as_ref(), args.instance_id.as_deref()) else {
            return;
        };
        let value = args.value;
        let Some(number) = ref_for(ctx, &card, &args.which, value) else {
            return;
        };
        // R3800002: graveyard and exile costs are printed (R766), so a cost set there does nothing.
        if number == NumberRef::Cost && matches!(card.zone.z(), ZoneName::Graveyard | ZoneName::Exile) {
            return;
        }
        let hidden_from = unreadable_by(ctx.state, &card);
        write_number(ctx, &card.id, &number, value);
        // R6554000: a number set cancels as any other Lucky or Unlucky does.
        crate::luck::settle(ctx.state, &card.id);
        let card = find_instance(ctx.state, &card.id).cloned().unwrap_or(card);
        let came_to = number_on(ctx.state, &card, &number).unwrap_or(value);
        ctx.events.push(GameEvent::NumberChanged {
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            key: number_key(&number),
            value: came_to,
            hidden_from: if hidden_from.is_empty() {
                None
            } else {
                Some(hidden_from)
            },
        });
    })
}

/// The number `which` names, if the card has it.
fn ref_for(
    ctx: &mut EffectContext<'_>,
    card: &CardInstance,
    which: &NumberWhich,
    value: i32,
) -> Option<NumberRef> {
    let numbers = numbers_on(ctx.state, card);
    if let NumberWhich::Id(id) = which
        && id == "random"
    {
        let open: Vec<_> = numbers.into_iter().filter(|entry| entry.value != value).collect();
        if open.is_empty() {
            return None;
        }
        return Some(pick_one(ctx, &open).ref_.clone());
    }
    let number = match which {
        NumberWhich::Ref(number) => number.clone(),
        NumberWhich::Id(id) => parse_number_ref(id)?,
    };
    let id = number_ref_id(&number);
    if numbers.iter().any(|entry| entry.id == id) {
        Some(number)
    } else {
        None
    }
}

/// The data key of `discover_number`'s card id.
pub const NUMBER_CARD_KEY: &str = "numberOf";

/// `discoverNumber`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscoverNumberArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    pub value: i32,
    pub count: i32,
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
}

/// Classic+ #41's Radiant: Discover up to `count` numbers not yet `value` (R60, R129), to the caster (R81);
/// the answer re-enters `step` with the card id under `NUMBER_CARD_KEY` (not E18's `number` reader). None:
/// nothing opens.
pub fn discover_number(args: DiscoverNumberArgs) -> Effect {
    Effect::new("discoverNumber", move |ctx| {
        let Some(card) = named_card(ctx, args.target.as_ref(), args.instance_id.as_deref()) else {
            return;
        };
        let open: Vec<_> = numbers_on(ctx.state, &card)
            .into_iter()
            .filter(|entry| entry.value != args.value)
            .collect();
        let count = args.count.max(0) as usize;
        if open.is_empty() || count == 0 {
            return;
        }
        let offered: Vec<_> = if open.len() <= count {
            open
        } else {
            let ids: Vec<String> = open.iter().map(|entry| entry.id.clone()).collect();
            let picked: IndexSet<String> = ctx.rng.shuffle(&ids).into_iter().take(count).collect();
            open.into_iter()
                .filter(|entry| picked.contains(&entry.id))
                .collect()
        };
        let options: Vec<PromptOption> = offered
            .iter()
            .map(|entry| PromptOption {
                key: format!("mode:{}", entry.id),
                label: format!("{} ({})", entry.label, entry.value),
                selection: Selection::Mode {
                    option: entry.id.clone(),
                },
                cost: None,
                radiant: None,
            })
            .collect();
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert(NUMBER_CARD_KEY.to_string(), json!(card.id));
        let resume = resume_self(ctx, &args.step, data);
        let controller = ctx.controller;
        let _ = open_prompt(
            ctx,
            OpenPromptArgs {
                player: controller,
                kind: PromptKind::Discover,
                aim: None,
                prompt: args
                    .prompt
                    .clone()
                    .unwrap_or_else(|| "Choose a number".to_string()),
                options,
                min: None,
                max: None,
                budget: None,
                owner: None,
                resume,
            },
        );
    })
}

/// A `discover_number` answer: number and card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChosenTuningNumber {
    pub instance_id: String,
    pub which: NumberRef,
}

/// The `discover_number` answer for the re-entered step.
pub fn chosen_tuning_number(ctx: &EffectContext<'_>) -> Option<ChosenTuningNumber> {
    let pick = ctx.targets.first();
    let instance_id = ctx.data.get(NUMBER_CARD_KEY).and_then(Value::as_str);
    let (Some(Selection::Mode { option }), Some(instance_id)) = (pick, instance_id) else {
        return None;
    };
    let which = parse_number_ref(option)?;
    Some(ChosenTuningNumber {
        instance_id: instance_id.to_string(),
        which,
    })
}

/// `gainKeywordForGood`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainKeywordForGoodArgs {
    /// The kept keyword (Stinkyscape #154's Lucky 1).
    pub keyword: Keyword,
    /// R4154202 (Classic #37's Radiant): the keeper by id, wherever; absent, the running card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// R1870007 (Stinkyscape #154 Dice of Doom): the running card or `instance_id`'s (R4154202) keeps `keyword`
/// in `tuning` (R386) in every zone (R78, R215). Numbered Armor or Lucky stacks; other kinds don't double.
/// `keywordGranted` hides hidden-zone cards (R177). Another Immutable card keeps it off silently (R5226000,
/// R5113000); the running card's own text gives it (R23).
pub fn gain_keyword_for_good(args: GainKeywordForGoodArgs) -> Effect {
    Effect::new("gainKeywordForGood", move |ctx| {
        let card_id = match &args.instance_id {
            Some(instance_id) => Some(instance_id.clone()),
            None => ctx.live_self().map(|card| card.id.clone()),
        };
        let Some(card_id) = card_id else {
            return;
        };
        let Some(target) = find_instance(ctx.state, &card_id).cloned() else {
            return;
        };
        // R5226000, R5113000: another Immutable card; its own lands (R23).
        if crate::restrictions::immutable_keeps_off(ctx, &target) {
            return;
        }
        let Some(card) = find_instance_mut(ctx.state, &card_id) else {
            return;
        };
        let tuning = tuning_of(card);
        let mut added = tuning.add_keywords.clone().unwrap_or_default();
        added.push(args.keyword.clone());
        tuning.add_keywords = Some(added);
        // R6554000: a kept Lucky cancels Unlucky at once, as tuning, in every zone.
        crate::luck::settle(ctx.state, &card_id);
        ctx.events.push(GameEvent::KeywordGranted {
            instance_id: card_id,
            keyword: args.keyword.clone(),
            lost: None,
        });
    })
}
