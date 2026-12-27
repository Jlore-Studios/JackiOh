//! Quests (docs/classic-sets.md B5 E33), Classic #90 In Too Deep (SPEC §8.6 row 90, §10.1, §10.6, §10.8;
//! R404): the script declares the tree (`Script.quests`), its `questCompleted` trigger returns rewards
//! (§10.6); this module counts.
//!
//! State: `memory.quest` (§10.1), JSON for the hash (§9.3), reset off the field (R78). Counting starts at
//! opening (R404), after arrival (R212).
//!
//! R1854000–R1854004: staged quests (`Script.stages`), one stage at a time; empty fields are skipped, keeping
//! hashes.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::def_of;
use crate::config::FIRST_QUEST_STAGE;
use crate::faces::card_type_of;
use crate::layers::unit_view;
use crate::params::params_view;
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::{CardInstance, GameState, active_first, find_instance, find_instance_mut};
use crate::stays::moves_in;
use crate::texts::Feature;
use crate::wire::{
    CardType, FaceKind, GameEvent, GameEventType, PlayerId, QuestItemView, QuestOpenView, QuestStageState,
    QuestStageView, QuestView, Row, Tag, ZoneName, fill_text, opponent_of,
};
use crate::zones::{active_units_of, card_at, slots_of};

// The tree

// Counted goals (R404) move on events (stopped or fatigue draws count nothing, R541); board goals are read at
// state checks.
pub use crate::script::{
    QuestBook, QuestDef, QuestGoal, QuestRewardDef, QuestStage, QuestStageGoal, QuestStageReward, staged_book,
};

fn is_board_goal(goal: &QuestGoal) -> bool {
    matches!(
        goal,
        QuestGoal::PermanentsControlled { .. }
            | QuestGoal::UnitTotals { .. }
            | QuestGoal::UnitsInGraveyard { .. }
    )
}

/// Progress's denominator; a goal met once is 1.
pub fn quest_goal_of(quest: &QuestDef) -> i32 {
    match &quest.goal {
        QuestGoal::Draws { count }
        | QuestGoal::EnemyPermanentsDestroyed { count }
        | QuestGoal::CardsExiled { count }
        | QuestGoal::PermanentsControlled { count }
        | QuestGoal::UnitsInGraveyard { count }
        | QuestGoal::UnitsMadeRadiant { count, .. }
        | QuestGoal::UnitsDied { count, .. }
        | QuestGoal::CardsStolen { count }
        | QuestGoal::Disenchants { count }
        | QuestGoal::DifferentCostsInTurn { count } => *count,
        QuestGoal::DamageToEnemies { amount } => *amount,
        QuestGoal::UnitTotals { total } => *total,
        QuestGoal::UnspentManaAtTurnEnd { .. }
        | QuestGoal::DeckEmptiedByDraw
        | QuestGoal::PlayCosting { .. }
        | QuestGoal::DamageInstance { .. }
        | QuestGoal::ByEffect { .. } => 1,
    }
}

/// The running face's tree (none if Vanilla, R115; SURFACE §6.6); R1854000: stages use their compiled book.
pub fn quest_book_of(state: &GameState, card: &CardInstance) -> Option<QuestBook> {
    if !crate::scripts::read_text(state, card, |text| {
        text.has(Feature::quests) || text.has(Feature::stages)
    }) {
        return None;
    }
    let script = crate::scripts::script_of(state, card);
    if let Some(book) = script.quests.as_ref() {
        return Some(book.clone());
    }
    if script.stages.is_empty() {
        None
    } else {
        Some(staged_book(&script.stages))
    }
}

/// R1854000: a staged quest's stages.
pub fn quest_stages_of(state: &GameState, card: &CardInstance) -> Vec<QuestStage> {
    let script = crate::scripts::script_of(state, card);
    if script.quests.is_some() {
        return Vec::new();
    }
    script.stages.clone()
}

pub fn quest_def_of<'b>(book: &'b QuestBook, id: &str) -> Option<&'b QuestDef> {
    book.quests.iter().find(|quest| quest.id == id)
}

pub fn quest_reward_of<'b>(book: &'b QuestBook, id: &str) -> Option<&'b QuestRewardDef> {
    book.rewards.iter().find(|reward| reward.id == id)
}

/// R1854000: the stage holding quest `id`.
pub fn stage_of_quest(stages: &[QuestStage], id: &str) -> Option<u32> {
    stages
        .iter()
        .position(|stage| stage.goals.iter().any(|goal| goal.id == id))
        .map(|at| at as u32 + FIRST_QUEST_STAGE)
}

fn stage_def(stages: &[QuestStage], stage: u32) -> Option<&QuestStage> {
    stage
        .checked_sub(FIRST_QUEST_STAGE)
        .and_then(|at| stages.get(at as usize))
}

// The line on the instance (§10.1)

pub const QUEST_MEMORY_KEY: &str = "quest";

/// R1854004: `stage` opens after `turns` more of its controller's turns start.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HearBack {
    pub turns: i32,
    pub stage: u32,
}

/// R1854002: a `differentCostsInTurn` quest's costs and their turn.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TurnCosts {
    pub turn: i32,
    pub costs: Vec<i32>,
}

/// `memory.quest`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct QuestMemory {
    /// Open quests, in order.
    pub active: Vec<String>,
    /// Counts, capped at goal.
    pub progress: IndexMap<String, i32>,
    /// Completed quests.
    pub done: Vec<String>,
    /// Held auras (rewards L and M).
    pub auras: Vec<String>,
    /// Reward-opened quests awaiting their opening report.
    pub waiting: Vec<String>,
    /// R1854000: a staged line's stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<u32>,
    /// R1854004: the hear-back stage and turns left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hear_back: Option<HearBack>,
    /// R1854001: quests an effect completed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub met: Vec<String>,
    /// R1854002: costs this turn per `differentCostsInTurn` quest.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub costs: IndexMap<String, TurnCosts>,
}

fn string_list(raw: Option<&Value>) -> Vec<String> {
    match raw {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn finite_count(value: &Value) -> Option<i32> {
    value
        .as_f64()
        .filter(|number| number.is_finite())
        .map(|number| number as i32)
}

/// The card's quest line, read defensively.
pub fn quest_memory_of(card: &CardInstance) -> Option<QuestMemory> {
    let raw = card.memory.get(QUEST_MEMORY_KEY)?;
    // An object, or an array (no named fields).
    if !raw.is_object() && !raw.is_array() {
        return None;
    }
    let mut progress: IndexMap<String, i32> = IndexMap::new();
    match raw.get("progress") {
        Some(Value::Object(entries)) => {
            for (id, value) in entries {
                if let Some(count) = finite_count(value) {
                    progress.insert(id.clone(), count);
                }
            }
        }
        Some(Value::Array(items)) => {
            for (at, value) in items.iter().enumerate() {
                if let Some(count) = finite_count(value) {
                    progress.insert(at.to_string(), count);
                }
            }
        }
        _ => {}
    }
    Some(QuestMemory {
        active: string_list(raw.get("active")),
        progress,
        done: string_list(raw.get("done")),
        auras: string_list(raw.get("auras")),
        waiting: string_list(raw.get("waiting")),
        stage: raw
            .get("stage")
            .and_then(finite_count)
            .filter(|stage| *stage > 0)
            .map(|stage| stage as u32),
        hear_back: raw
            .get("hearBack")
            .and_then(|value| serde_json::from_value::<HearBack>(value.clone()).ok()),
        met: string_list(raw.get("met")),
        costs: raw
            .get("costs")
            .and_then(|value| serde_json::from_value::<IndexMap<String, TurnCosts>>(value.clone()).ok())
            .unwrap_or_default(),
    })
}

fn write_memory(card: &mut CardInstance, memory: &QuestMemory) {
    card.memory.insert(
        QUEST_MEMORY_KEY.to_string(),
        serde_json::to_value(memory).unwrap_or(Value::Null),
    );
}

fn store_memory(state: &mut GameState, card_id: &str, memory: &QuestMemory) {
    if let Some(card) = find_instance_mut(state, card_id) {
        write_memory(card, memory);
    }
}

/// Held auras (for `aura` and `graveyard_play`).
pub fn held_quest_auras(card: &CardInstance) -> Vec<String> {
    quest_memory_of(card)
        .map(|memory| memory.auras)
        .unwrap_or_default()
}

// Board goals

fn backrow_cards_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    slots_of(player, Row::Backrow)
        .iter()
        .filter_map(|slot| card_at(state, slot))
        .collect()
}

/// Quest 3: `player`'s unit pile tops and backrow cards.
fn permanents_controlled(state: &GameState, player: PlayerId) -> i32 {
    // R1081000: count a backrow Unit once.
    let units = active_units_of(state, player);
    let backrow = backrow_cards_of(state, player)
        .into_iter()
        .filter(|card| !units.iter().any(|unit| unit.id == card.id))
        .count();
    (units.len() + backrow) as i32
}

/// Quest 6: the lower of `player`'s Units' total attack and health (§10.4).
fn unit_totals(state: &GameState, player: PlayerId) -> i32 {
    let mut attack = 0;
    let mut health = 0;
    for unit in active_units_of(state, player).iter() {
        let view = unit_view(state, unit);
        attack += view.attack;
        health += view.health.max(0);
    }
    attack.min(health)
}

/// Quest 10: graveyard Units, by their type there (B2.7).
fn units_in_graveyard(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .graveyard
        .iter()
        .filter(|card| card_type_of(state, card) == CardType::Unit)
        .count() as i32
}

fn board_value(state: &GameState, player: PlayerId, goal: &QuestGoal) -> i32 {
    match goal {
        QuestGoal::PermanentsControlled { .. } => permanents_controlled(state, player),
        QuestGoal::UnitTotals { .. } => unit_totals(state, player),
        QuestGoal::UnitsInGraveyard { .. } => units_in_graveyard(state, player),
        _ => 0,
    }
}

fn costs_this_turn(state: &GameState, memory: &QuestMemory, id: &str) -> i32 {
    memory
        .costs
        .get(id)
        .filter(|record| record.turn == state.turn)
        .map_or(0, |record| record.costs.len() as i32)
}

/// Progress now (count or board), capped at the goal.
pub fn quest_progress_of(state: &GameState, card: &CardInstance, quest: &QuestDef) -> i32 {
    let goal = quest_goal_of(quest);
    let value = if is_board_goal(&quest.goal) {
        board_value(state, card.controller, &quest.goal)
    } else if matches!(quest.goal, QuestGoal::DifferentCostsInTurn { .. }) {
        quest_memory_of(card).map_or(0, |memory| costs_this_turn(state, &memory, &quest.id))
    } else {
        quest_memory_of(card)
            .and_then(|memory| memory.progress.get(&quest.id).copied())
            .unwrap_or(0)
    };
    goal.min(value).max(0)
}

/// R1854002: a `playCosting` cost: `remembered` memory, else the goal's.
pub fn quest_cost_of(card: &CardInstance, goal: &QuestGoal) -> Option<i32> {
    let QuestGoal::PlayCosting { cost, remembered } = goal else {
        return None;
    };
    let held = remembered
        .as_ref()
        .and_then(|key| card.memory.get(key))
        .and_then(finite_count);
    Some(held.unwrap_or(*cost))
}

// What the card shows of a goal (R9022000)

/// R9022000, R102: `card` as the text declaring quest `id` reads it: a fused card's ingredient at each level,
/// with its definition, face and memory.
fn quest_text_of(state: &GameState, card: &CardInstance, id: &str) -> CardInstance {
    let (def_id, radiant) = crate::subsystems::unit_text::text_def_of(card);
    let mut text = CardInstance {
        def_id: def_id.to_string(),
        radiant,
        ..card.clone()
    };
    loop {
        let specs = crate::catalog::fused_id_specs(Some(state), &text.def_id).unwrap_or_default();
        let found = specs.into_iter().enumerate().find(|(_, spec)| {
            let face = text.radiant || spec.radiant == Some(true);
            let script = crate::scripts::face_ref(state, &spec.def_id, face);
            stage_of_quest(&script.stages, id).is_some()
        });
        let Some((index, spec)) = found else {
            return text;
        };
        text = CardInstance {
            def_id: spec.def_id,
            radiant: text.radiant || spec.radiant == Some(true),
            ..crate::subsystems::fuse::as_ingredient_text(&text, index)
        };
    }
}

/// R9022000: quest `id`'s words with the card's numbers now.
fn quest_words_now(state: &GameState, card: &CardInstance, id: &str, words: &str) -> String {
    if !words.contains('{') {
        return words.to_string();
    }
    let text = quest_text_of(state, card, id);
    let face = if text.radiant {
        FaceKind::Radiant
    } else {
        FaceKind::Base
    };
    let def = def_of(Some(state), &text.def_id);
    fill_text(words, def, face, params_view(state, &text).as_ref())
}

/// R9022000: the progress and goal the card shows; a counted `byEffect` goal's are its own count, capped, and
/// its number, which complete nothing (`complete` reads `quest_goal_of`). R9126000: the AI reads it too.
pub fn shown_progress_of(state: &GameState, card: &CardInstance, quest: &QuestDef) -> (i32, i32) {
    let QuestGoal::ByEffect {
        counted: Some(counted),
    } = &quest.goal
    else {
        return (quest_progress_of(state, card, quest), quest_goal_of(quest));
    };
    let text = quest_text_of(state, card, &quest.id);
    let goal = params_view(state, &text)
        .and_then(|params| params.get(&counted.param).copied())
        .unwrap_or_else(|| quest_goal_of(quest));
    let count = text
        .memory
        .get(&counted.remembered)
        .and_then(finite_count)
        .unwrap_or(0);
    (goal.min(count).max(0), goal)
}

// Opening

fn report(sink: &mut EngineSink<'_>, card: &CardInstance, quest: &QuestDef, progress: i32) {
    sink.events.push(GameEvent::QuestProgressed {
        player: card.controller,
        instance_id: card.id.clone(),
        quest: quest.id.clone(),
        progress,
        goal: shown_progress_of(sink.state, card, quest).1,
    });
}

/// Open `id` unless ever opened (R404); `live` counts at once, else after its opening report. Quest 9's empty
/// deck is met at once.
fn open_on(sink: &mut EngineSink<'_>, card_id: &str, id: &str, live: bool) {
    let Some(mut card) = find_instance(sink.state, card_id).cloned() else {
        return;
    };
    let Some(book) = quest_book_of(sink.state, &card) else {
        return;
    };
    let Some(quest) = quest_def_of(&book, id).cloned() else {
        return;
    };
    let mut memory = quest_memory_of(&card).unwrap_or_default();
    if memory.active.iter().any(|open| open == id) || memory.done.iter().any(|done| done == id) {
        return;
    }
    memory.active.push(id.to_string());
    if !is_board_goal(&quest.goal) {
        let empty_deck = matches!(quest.goal, QuestGoal::DeckEmptiedByDraw)
            && sink.state.players[card.controller].library.is_empty();
        memory
            .progress
            .insert(id.to_string(), if empty_deck { quest_goal_of(&quest) } else { 0 });
    }
    if !live {
        memory.waiting.push(id.to_string());
    }
    write_memory(&mut card, &memory);
    store_memory(sink.state, card_id, &memory);
    let (progress, _) = shown_progress_of(sink.state, &card, &quest);
    report(sink, &card, &quest, progress);
}

/// R1854000: open stage `stage`: open quests close, a hear-back wait ends, its old goals are forgotten, and
/// one opens (match rng if several).
fn open_stage_on(sink: &mut EngineSink<'_>, card_id: &str, stage: u32, live: bool) {
    let Some(card) = find_instance(sink.state, card_id).cloned() else {
        return;
    };
    let stages = quest_stages_of(sink.state, &card);
    let Some(def) = stage_def(&stages, stage).cloned() else {
        return;
    };
    let mut memory = quest_memory_of(&card).unwrap_or_default();
    let closing: Vec<String> = memory.active.drain(..).collect();
    let goals: Vec<String> = def.goals.iter().map(|goal| goal.id.clone()).collect();
    for id in closing.iter().chain(goals.iter()) {
        memory.progress.shift_remove(id);
        memory.costs.shift_remove(id);
    }
    memory.waiting.clear();
    memory.met.clear();
    memory.done.retain(|id| !goals.contains(id));
    memory.hear_back = None;
    memory.stage = Some(stage);
    store_memory(sink.state, card_id, &memory);
    let pick = match goals.len() {
        0 => None,
        1 => goals.first().cloned(),
        _ => sink.rng.pick(&goals).cloned(),
    };
    if let Some(id) = pick {
        open_on(sink, card_id, &id, live);
    }
}

/// A field card without a line opens its first quest or stage (R1854000).
fn open_first_if_new(sink: &mut EngineSink<'_>, card_id: &str) {
    let Some(card) = find_instance(sink.state, card_id).cloned() else {
        return;
    };
    if quest_memory_of(&card).is_some() {
        return;
    }
    let Some(book) = quest_book_of(sink.state, &card) else {
        return;
    };
    store_memory(sink.state, card_id, &QuestMemory::default());
    if quest_stages_of(sink.state, &card).is_empty() {
        open_on(sink, card_id, &book.first, true);
    } else {
        open_stage_on(sink, card_id, FIRST_QUEST_STAGE, true);
    }
}

/// Open the running card's quest `id`, counting from now (R404, `QuestMemory.waiting`), unless it left the
/// field (R174, R78).
pub fn open_quest(id: impl Into<String>) -> Effect {
    let id: String = id.into();
    Effect::new("openQuest", move |ctx| {
        let Some(self_) = quest_card_of(ctx) else {
            return;
        };
        open_on(ctx, &self_.id, &id, false);
    })
}

/// Hold a reward's aura on the running card until it leaves (R78).
pub fn hold_quest_aura(reward_id: impl Into<String>) -> Effect {
    let reward_id: String = reward_id.into();
    Effect::new("holdQuestAura", move |ctx| {
        let Some(self_) = quest_card_of(ctx) else {
            return;
        };
        let Some(mut memory) = quest_memory_of(&self_) else {
            return;
        };
        if memory.auras.contains(&reward_id) {
            return;
        }
        memory.auras.push(reward_id.clone());
        store_memory(ctx.sink.state, &self_.id, &memory);
    })
}

/// R4331000: a line with nothing open, waiting, met or heard back with, and no aura held.
pub(crate) fn line_spent(memory: &QuestMemory) -> bool {
    memory.active.is_empty()
        && memory.waiting.is_empty()
        && memory.met.is_empty()
        && memory.hear_back.is_none()
        && memory.auras.is_empty()
}

/// The running quest card, if still on its run's stay (R174).
pub(crate) fn quest_card_of(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let on_stay = crate::effects::targets::self_on_its_stay(ctx)?;
    let self_ = find_instance(ctx.sink.state, &on_stay.id)?.clone();
    if !crate::zones::acts_on_field(ctx.sink.state, &self_) || quest_book_of(ctx.sink.state, &self_).is_none()
    {
        return None;
    }
    Some(self_)
}

// Moving a staged line on (R1854000, R1854004), for the reward effects.

pub(crate) fn current_stage_of(card: &CardInstance) -> Option<u32> {
    quest_memory_of(card).and_then(|memory| memory.stage)
}

/// R1854000: `effects::open_stage`.
pub(crate) fn open_stage_now(ctx: &mut EffectContext<'_>, stage: u32) {
    let Some(card) = quest_card_of(ctx) else {
        return;
    };
    open_stage_on(ctx, &card.id, stage, false);
}

/// R1854004: hear back with `stage` after `turns` turn starts (≤0: now), replacing an earlier wait.
pub(crate) fn hear_back_on(ctx: &mut EffectContext<'_>, turns: i32, stage: u32) {
    let Some(card) = quest_card_of(ctx) else {
        return;
    };
    if stage_def(&quest_stages_of(ctx.sink.state, &card), stage).is_none() {
        return;
    }
    if turns <= 0 {
        open_stage_on(ctx, &card.id, stage, false);
        return;
    }
    let mut memory = quest_memory_of(&card).unwrap_or_default();
    memory.hear_back = Some(HearBack { turns, stage });
    store_memory(ctx.sink.state, &card.id, &memory);
}

/// R1854004: at `player`'s turn start (R62's Brittle stage), waiting lines count down in R68's order, opening
/// at 0.
pub fn hear_back_at_turn_start(sink: &mut EngineSink<'_>, player: PlayerId) {
    for card in quest_cards_in_order(sink.state) {
        if card.controller != player || !crate::zones::acts_on_field(sink.state, &card) {
            continue;
        }
        let Some(mut memory) = quest_memory_of(&card) else {
            continue;
        };
        let Some(wait) = memory.hear_back else {
            continue;
        };
        if wait.turns > 1 {
            memory.hear_back = Some(HearBack {
                turns: wait.turns - 1,
                stage: wait.stage,
            });
            store_memory(sink.state, &card.id, &memory);
        } else {
            open_stage_on(sink, &card.id, wait.stage, false);
        }
    }
}

/// R1854000: the stage the running card's own `questCompleted` names; `None` for others.
pub fn completed_stage_of(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<u32> {
    let GameEvent::QuestCompleted {
        instance_id, quest, ..
    } = event
    else {
        return None;
    };
    let card = ctx.self_.as_ref()?;
    if card.id != *instance_id {
        return None;
    }
    stage_of_quest(&quest_stages_of(ctx.sink.state, card), quest)
}

// Completing by an effect (R1854001)

/// R1854001: mark `card_id`'s open quests met for `notice_quests` (opening its first if lineless).
fn complete_open_on(sink: &mut EngineSink<'_>, card_id: &str) {
    open_first_if_new(sink, card_id);
    let Some(card) = find_instance(sink.state, card_id).cloned() else {
        return;
    };
    let Some(mut memory) = quest_memory_of(&card) else {
        return;
    };
    let mut changed = false;
    for id in memory.active.clone() {
        if !memory.met.contains(&id) {
            memory.met.push(id);
            changed = true;
        }
    }
    if changed {
        store_memory(sink.state, card_id, &memory);
    }
}

/// R9126000: mark `card_id`'s open quest `quest_id` alone met, for `notice_quests`; nothing if it is not open.
/// No card does this: the AI prices one quest's reward with it.
pub fn complete_quest(sink: &mut EngineSink<'_>, card_id: &str, quest_id: &str) {
    let Some(mut memory) = find_instance(sink.state, card_id).and_then(quest_memory_of) else {
        return;
    };
    let open = memory.active.iter().any(|id| id == quest_id);
    if !open || memory.met.iter().any(|id| id == quest_id) {
        return;
    }
    memory.met.push(quest_id.to_string());
    store_memory(sink.state, card_id, &memory);
}

/// R1854001 (Stinkyscape #6 Tylannt): `player`'s face-up Quest-tagged quest cards acting on the field, in
/// lane order: the Quests `player` is on (R7867000).
pub fn quests_of(state: &GameState, player: PlayerId) -> Vec<String> {
    quest_cards_in_order(state)
        .into_iter()
        .filter(|card| {
            card.controller == player
                && crate::zones::acts_on_field(state, card)
                && !crate::preview::is_face_down(state, card)
                && crate::query::tags_of(state, card).contains(&Tag::Quest)
        })
        .map(|card| card.id)
        .collect()
}

/// R1854001: each of `quests_of(player)` completes what it has open.
pub(crate) fn complete_quests_of(sink: &mut EngineSink<'_>, player: PlayerId) {
    let cards = quests_of(sink.state, player);
    for id in cards {
        complete_open_on(sink, &id);
    }
}

/// R1854001: the running card's open quests, any tags (`byEffect`, Job Application).
pub(crate) fn complete_this_quest_now(ctx: &mut EffectContext<'_>) {
    let Some(card) = quest_card_of(ctx) else {
        return;
    };
    complete_open_on(ctx, &card.id);
}

// Counting

/// Quest cards on the field in R68's order.
fn quest_cards_in_order(state: &GameState) -> Vec<CardInstance> {
    if !state.may_have(Feature::quests) && !state.may_have(Feature::stages) {
        return Vec::new();
    }
    let sides = active_first(state);
    let mut out: Vec<CardInstance> = Vec::new();
    for player in sides {
        let units = active_units_of(state, player);
        // R1081000: a backrow Unit once.
        let backrow: Vec<&CardInstance> = backrow_cards_of(state, player)
            .into_iter()
            .filter(|card| !units.iter().any(|unit| unit.id == card.id))
            .collect();
        for card in units.into_iter().chain(backrow) {
            if quest_book_of(state, card).is_some() {
                out.push(card.clone());
            }
        }
    }
    out
}

/// R212: a card's side at an event: from a later control change or `destroyed`, else now.
fn side_when(state: &GameState, id: &str, after: &[GameEvent]) -> Option<PlayerId> {
    if let Some(hero) = crate::combat::hero_seat_of(id) {
        return Some(hero);
    }
    for event in after {
        match event {
            GameEvent::ControlChanged {
                instance_id,
                controller,
                ..
            } if instance_id == id => return Some(opponent_of(*controller)),
            GameEvent::Destroyed {
                instance_id,
                controller,
                ..
            } if instance_id == id => return Some(*controller),
            _ => {}
        }
    }
    if let Some(card) = find_instance(state, id) {
        return Some(match card.zone.z() {
            ZoneName::Field => card.controller,
            ZoneName::Resolving => card.zone.player(),
            _ => card.owner,
        });
    }
    // R11: a vanished token's leaving named its owner.
    for event in after {
        match event {
            GameEvent::Bounced {
                instance_id, owner, ..
            }
            | GameEvent::Exiled {
                instance_id, owner, ..
            } if instance_id == id => return Some(*owner),
            _ => {}
        }
    }
    None
}

/// R11: a token never enters exile.
fn entered_exile(state: &GameState, def_id: &str) -> bool {
    let def = def_of(Some(state), def_id);
    !(def.token && def.type_ == CardType::Unit)
}

/// R1854002: a Unit with `tag` (any if none), now or by def once gone (R11).
fn is_unit_tagged(state: &GameState, instance_id: &str, def_id: &str, tag: Option<Tag>) -> bool {
    let card_type = match find_instance(state, instance_id) {
        Some(card) => card_type_of(state, card),
        None => def_of(Some(state), def_id).type_,
    };
    card_type == CardType::Unit && has_tag(state, instance_id, def_id, tag)
}

/// R1854002: `is_unit_tagged` for any card type (R11).
fn has_tag(state: &GameState, instance_id: &str, def_id: &str, tag: Option<Tag>) -> bool {
    let Some(tag) = tag else {
        return true;
    };
    match find_instance(state, instance_id) {
        Some(card) => crate::query::tags_of(state, card).contains(&tag),
        None => def_of(Some(state), def_id).tags.contains(&tag),
    }
}

/// One event's credit to a `goal` quest of `me`'s; `after`: later events.
fn credit_of(
    state: &GameState,
    card: &CardInstance,
    goal: &QuestGoal,
    event: &GameEvent,
    me: PlayerId,
    after: &[GameEvent],
) -> i32 {
    match (goal, event) {
        (QuestGoal::Draws { .. }, GameEvent::Drawn { player, .. }) => i32::from(*player == me),
        (QuestGoal::DeckEmptiedByDraw, GameEvent::Drawn { player, emptied, .. }) => {
            i32::from(*player == me && *emptied == Some(true))
        }
        (QuestGoal::EnemyPermanentsDestroyed { .. }, GameEvent::Destroyed { controller, .. }) => {
            i32::from(*controller == opponent_of(me))
        }
        (
            QuestGoal::UnspentManaAtTurnEnd { mana },
            GameEvent::TurnEnded {
                player, unspent_mana, ..
            },
        ) => i32::from(*player == me && *unspent_mana >= *mana),
        (QuestGoal::Disenchants { .. }, GameEvent::Disenchanted { player, .. }) => i32::from(*player == me),
        (QuestGoal::CardsExiled { .. }, GameEvent::Exiled { def_id, .. }) => {
            i32::from(entered_exile(state, def_id))
        }
        (
            QuestGoal::DamageToEnemies { .. },
            GameEvent::Damage {
                source_id,
                target_id,
                amount,
                ..
            },
        ) => {
            let Some(source_id) = source_id else {
                return 0;
            };
            if *amount <= 0 {
                return 0;
            }
            if side_when(state, source_id, after) != Some(me) {
                return 0;
            }
            if side_when(state, target_id, after) == Some(opponent_of(me)) {
                *amount
            } else {
                0
            }
        }
        // R1854002: a tagged Unit of yours made Radiant, in any zone.
        (
            QuestGoal::UnitsMadeRadiant { tag, .. },
            GameEvent::RadiantSet {
                instance_id,
                def_id,
                zone,
            },
        ) => i32::from(zone.player() == me && is_unit_tagged(state, instance_id, def_id, *tag)),
        // R1854002, R172: a tagged Unit died yours; R4423000: as it was (`byPrint`, R767000).
        (
            QuestGoal::UnitsDied { tag, by_print, .. },
            GameEvent::Destroyed {
                instance_id,
                def_id,
                controller,
                ..
            },
        ) => {
            let unit = if *by_print == Some(true) {
                is_unit_tagged(state, instance_id, def_id, *tag)
            } else {
                crate::query::is_unit_death(state, event) && has_tag(state, instance_id, def_id, *tag)
            };
            i32::from(*controller == me && unit)
        }
        // R1854002, R56, R70: your play or cast at the goal's cost.
        (
            QuestGoal::PlayCosting { .. },
            GameEvent::CardPlayed {
                player, cost_paid, ..
            },
        ) => i32::from(*player == me && quest_cost_of(card, goal) == Some(*cost_paid)),
        // R1854002: one hit of `amount`+ your hero took or yours dealt.
        (
            QuestGoal::DamageInstance { amount: least },
            GameEvent::Damage {
                source_id,
                target_id,
                amount,
                ..
            },
        ) => {
            if *amount < *least || *amount <= 0 {
                return 0;
            }
            let dealt = source_id
                .as_ref()
                .is_some_and(|source| side_when(state, source, after) == Some(me));
            let taken = crate::combat::hero_seat_of(target_id) == Some(me);
            i32::from(dealt || taken)
        }
        _ => 0,
    }
}

/// The events counted goals read.
const COUNTED_EVENTS: [GameEventType; 8] = [
    GameEventType::Drawn,
    GameEventType::Destroyed,
    GameEventType::TurnEnded,
    GameEventType::Exiled,
    GameEventType::Damage,
    GameEventType::RadiantSet,
    GameEventType::CardPlayed,
    // R7783006.
    GameEventType::Disenchanted,
];

/// R1854002: a play's cost joins `differentCostsInTurn` quests; `Some(progress)` if moved.
fn count_play_cost(
    state: &GameState,
    memory: &mut QuestMemory,
    id: &str,
    event: &GameEvent,
    me: PlayerId,
) -> Option<i32> {
    let GameEvent::CardPlayed {
        player, cost_paid, ..
    } = event
    else {
        return None;
    };
    if *player != me {
        return None;
    }
    let record = memory.costs.entry(id.to_string()).or_default();
    if record.turn != state.turn {
        *record = TurnCosts {
            turn: state.turn,
            costs: Vec::new(),
        };
    }
    if record.costs.contains(cost_paid) {
        return None;
    }
    record.costs.push(*cost_paid);
    Some(record.costs.len() as i32)
}

/// §10.3, R404: an event reaching the loop, before traps and triggers, moves the open quests it counts for
/// (`questProgressed`); `after` is read first, so a card moved since missed it (R212).
pub fn observe_quest_event(
    sink: &mut EngineSink<'_>,
    event: &GameEvent,
    after: &dyn Fn(&EngineSink<'_>) -> Vec<GameEvent>,
) {
    let cards = quest_cards_in_order(sink.state);
    if cards.is_empty() {
        return;
    }

    if let GameEvent::QuestProgressed {
        instance_id, quest, ..
    } = event
    {
        let card = cards.iter().find(|candidate| candidate.id == *instance_id);
        if let Some(card) = card
            && let Some(mut memory) = quest_memory_of(card)
            && memory.waiting.contains(quest)
        {
            memory.waiting.retain(|id| id != quest);
            store_memory(sink.state, &card.id, &memory);
        }
        return;
    }

    let later: Vec<GameEvent> = after(sink);
    let moves = moves_in(&later, Some(&*sink.state));
    for card in &cards {
        if moves.moved.contains(&card.id) {
            continue;
        }
        open_first_if_new(sink, &card.id);
        if !COUNTED_EVENTS.contains(&event.event_type()) {
            continue;
        }
        // R1854002: its own play precedes its quest (R404).
        if matches!(event, GameEvent::CardPlayed { instance_id, .. } if *instance_id == card.id) {
            continue;
        }
        let Some(live) = find_instance(sink.state, &card.id).cloned() else {
            continue;
        };
        let Some(book) = quest_book_of(sink.state, &live) else {
            continue;
        };
        let Some(mut memory) = quest_memory_of(&live) else {
            continue;
        };
        let me = moves
            .controller_before
            .get(&card.id)
            .copied()
            .unwrap_or(live.controller);
        let mut changed = false;
        for id in memory.active.clone() {
            if memory.waiting.contains(&id) {
                continue;
            }
            let Some(quest) = quest_def_of(&book, &id) else {
                continue;
            };
            if is_board_goal(&quest.goal) {
                continue;
            }
            let goal = quest_goal_of(quest);
            if matches!(quest.goal, QuestGoal::DifferentCostsInTurn { .. }) {
                if costs_this_turn(sink.state, &memory, &id) >= goal {
                    continue;
                }
                if let Some(progress) = count_play_cost(sink.state, &mut memory, &id, event, me) {
                    changed = true;
                    report(sink, &live, quest, goal.min(progress));
                }
                continue;
            }
            let before = memory.progress.get(&id).copied().unwrap_or(0);
            if before >= goal {
                continue;
            }
            let credit = credit_of(sink.state, &live, &quest.goal, event, me, &later);
            if credit <= 0 {
                continue;
            }
            let progress = goal.min(before + credit);
            memory.progress.insert(id.clone(), progress);
            changed = true;
            report(sink, &live, quest, progress);
        }
        if changed {
            store_memory(sink.state, &live.id, &memory);
        }
    }
}

/// R1854002: steals move `thief`'s `cardsStolen` quests here; the loop strips `how`
/// (`GameEvent::as_rules_read`, R1366).
pub fn note_steal(sink: &mut EngineSink<'_>, thief: PlayerId) {
    for card in quest_cards_in_order(sink.state) {
        if card.controller != thief || !crate::zones::acts_on_field(sink.state, &card) {
            continue;
        }
        let Some(book) = quest_book_of(sink.state, &card) else {
            continue;
        };
        let Some(mut memory) = quest_memory_of(&card) else {
            continue;
        };
        let mut changed = false;
        for id in memory.active.clone() {
            let Some(quest) = quest_def_of(&book, &id) else {
                continue;
            };
            if !matches!(quest.goal, QuestGoal::CardsStolen { .. }) {
                continue;
            }
            let goal = quest_goal_of(quest);
            let before = memory.progress.get(&id).copied().unwrap_or(0);
            if before >= goal {
                continue;
            }
            memory.progress.insert(id.clone(), before + 1);
            changed = true;
            report(sink, &card, quest, before + 1);
        }
        if changed {
            store_memory(sink.state, &card.id, &memory);
        }
    }
}

// Completion

fn complete(state: &GameState, card: &CardInstance, quest: &QuestDef, memory: &QuestMemory) -> bool {
    // R1854001.
    if memory.met.contains(&quest.id) {
        return true;
    }
    if is_board_goal(&quest.goal) {
        return board_value(state, card.controller, &quest.goal) >= quest_goal_of(quest);
    }
    if matches!(quest.goal, QuestGoal::DifferentCostsInTurn { .. }) {
        return costs_this_turn(state, memory, &quest.id) >= quest_goal_of(quest);
    }
    memory.progress.get(&quest.id).copied().unwrap_or(0) >= quest_goal_of(quest)
}

/// §4.5, R404: after the state check, met quests move to `done` and report (`questCompleted`) in R68's order,
/// then opening order, each with its own rewards.
pub fn notice_quests(sink: &mut EngineSink<'_>) {
    for card in quest_cards_in_order(sink.state) {
        open_first_if_new(sink, &card.id);
        let Some(live) = find_instance(sink.state, &card.id).cloned() else {
            continue;
        };
        let Some(book) = quest_book_of(sink.state, &live) else {
            continue;
        };
        let Some(memory) = quest_memory_of(&live) else {
            continue;
        };
        let completed: Vec<String> = memory
            .active
            .iter()
            .filter(|id| {
                quest_def_of(&book, id).is_some_and(|quest| complete(sink.state, &live, quest, &memory))
            })
            .cloned()
            .collect();
        if completed.is_empty() {
            continue;
        }
        let mut done = memory.done.clone();
        done.extend(completed.iter().cloned());
        let next = QuestMemory {
            active: memory
                .active
                .iter()
                .filter(|id| !completed.contains(id))
                .cloned()
                .collect(),
            done,
            waiting: memory
                .waiting
                .iter()
                .filter(|id| !completed.contains(id))
                .cloned()
                .collect(),
            met: memory
                .met
                .iter()
                .filter(|id| !completed.contains(id))
                .cloned()
                .collect(),
            costs: memory
                .costs
                .iter()
                .filter(|(id, _)| !completed.contains(id))
                .map(|(id, record)| (id.clone(), record.clone()))
                .collect(),
            ..memory.clone()
        };
        store_memory(sink.state, &live.id, &next);
        for quest in completed {
            sink.events.push(GameEvent::QuestCompleted {
                player: live.controller,
                instance_id: live.id.clone(),
                quest,
            });
        }
    }
}

// The view (§10.8)

/// R1854000: each stage's state (hear-back turns too, R1854004).
fn stages_view(
    state: &GameState,
    card: &CardInstance,
    stages: &[QuestStage],
    memory: &QuestMemory,
) -> Vec<QuestStageView> {
    let current = memory.stage.unwrap_or(FIRST_QUEST_STAGE);
    stages
        .iter()
        .enumerate()
        .map(|(at, stage)| {
            let number = at as u32 + FIRST_QUEST_STAGE;
            let ids: Vec<&str> = stage.goals.iter().map(|goal| goal.id.as_str()).collect();
            let open: Vec<&str> = ids
                .iter()
                .copied()
                .filter(|id| memory.active.iter().any(|active| active == id))
                .collect();
            let finished: Vec<&str> = ids
                .iter()
                .copied()
                .filter(|id| memory.done.iter().any(|done| done == id))
                .collect();
            let hear_back = memory
                .hear_back
                .filter(|wait| wait.stage == number)
                .map(|wait| wait.turns);
            let stands = if hear_back.is_some() || number > current {
                QuestStageState::Upcoming
            } else if !open.is_empty() {
                QuestStageState::Current
            } else {
                QuestStageState::Done
            };
            // The drawn goal once open; every possible goal before.
            let shown: Vec<&str> = match stands {
                QuestStageState::Current => open,
                QuestStageState::Done if !finished.is_empty() => finished,
                _ => ids,
            };
            QuestStageView {
                name: stage.name.clone(),
                state: stands,
                goals: stage
                    .goals
                    .iter()
                    .filter(|goal| shown.contains(&goal.id.as_str()))
                    .map(|goal| quest_words_now(state, card, &goal.id, &goal.text))
                    .collect(),
                reward: stage.goals.first().map_or_else(
                    || stage.reward.text.clone(),
                    |goal| quest_words_now(state, card, &goal.id, &stage.reward.text),
                ),
                hear_back,
            }
        })
        .collect()
}

/// R404, §10.8: open quests, progress, rewards, auras, all public; R1854000 adds stages, R1854002 a
/// `playCosting` cost, R9022000 a counted goal's count.
pub fn quest_view_of(state: &GameState, card: &CardInstance) -> Option<QuestView> {
    let book = quest_book_of(state, card)?;
    let memory = quest_memory_of(card)?;
    if !crate::zones::acts_on_field(state, card) {
        return None;
    }
    let reward_text = |id: &str| -> String {
        quest_reward_of(&book, id)
            .map(|reward| reward.text.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let stages = quest_stages_of(state, card);
    Some(QuestView {
        open: memory
            .active
            .iter()
            .filter_map(|id| {
                let quest = quest_def_of(&book, id)?;
                let (progress, goal) = shown_progress_of(state, card, quest);
                Some(QuestOpenView {
                    id: id.clone(),
                    text: quest_words_now(state, card, id, &quest.text),
                    progress,
                    goal,
                    rewards: quest
                        .rewards
                        .iter()
                        .map(|reward| QuestItemView {
                            id: reward.clone(),
                            text: quest_words_now(state, card, id, &reward_text(reward)),
                        })
                        .collect(),
                    cost: quest_cost_of(card, &quest.goal),
                })
            })
            .collect(),
        auras: memory
            .auras
            .iter()
            .map(|id| QuestItemView {
                id: id.clone(),
                text: reward_text(id),
            })
            .collect(),
        stages: if stages.is_empty() {
            None
        } else {
            Some(stages_view(state, card, &stages, &memory))
        },
    })
}
