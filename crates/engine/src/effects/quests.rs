//! Quest verbs (#1854, R1854000, R1854001, R1854004); the line itself is `subsystems::quests`'.

use serde::{Deserialize, Serialize};

use crate::script::Effect;
use crate::state::find_instance;
use crate::subsystems::quests::{
    complete_quests_of, complete_this_quest_now, current_stage_of, hear_back_on, line_spent, open_stage_now,
    quest_card_of, quest_memory_of,
};
use crate::zones::{OffFieldZone, move_to_zone, report_graveyard_landing};

/// R7867000 (Stinkyscape #6 Tylannt): whether `player` is on a Quest, holding a card `complete_quests` reaches.
pub fn on_a_quest(state: &crate::state::GameState, player: crate::wire::PlayerId) -> bool {
    !crate::subsystems::quests::quests_of(state, player).is_empty()
}

/// R1854001 (Stinkyscape #6 Tylannt): every Quest card on its controller's side completes its open stage,
/// noticed at the next state check.
pub fn complete_quests() -> Effect {
    Effect::new("completeQuests", move |ctx| {
        let player = ctx.controller;
        complete_quests_of(ctx, player);
    })
}

/// R1854001: the running card completes its own current stage (a `byEffect` goal).
pub fn complete_this_quest() -> Effect {
    Effect::new("completeThisQuest", complete_this_quest_now)
}

/// R1854000: the line opens stage `stage` (1-based) afresh, closing its open quests.
pub fn open_stage(stage: u32) -> Effect {
    Effect::new("openStage", move |ctx| open_stage_now(ctx, stage))
}

/// R1854000: the line opens its next stage, or is done after the last.
pub fn next_stage() -> Effect {
    Effect::new("nextStage", move |ctx| {
        let Some(card) = quest_card_of(ctx) else {
            return;
        };
        let Some(stage) = current_stage_of(&card) else {
            return;
        };
        open_stage_now(ctx, stage + 1);
    })
}

/// R4331000: a single-use final reward ends the line; once `line_spent`, the card goes to the graveyard by
/// `send_to_graveyard`'s plain move (R3044000), not a death. A card that left the field since its run began
/// stays put (R174).
pub fn end_quest_line() -> Effect {
    Effect::new("endQuestLine", move |ctx| {
        let Some(card) = quest_card_of(ctx) else {
            return;
        };
        if !quest_memory_of(&card).is_some_and(|memory| line_spent(&memory)) {
            return;
        }
        let mut card = card;
        let moved = move_to_zone(ctx.state, &mut card, OffFieldZone::Graveyard, Default::default());
        let landed = find_instance(ctx.state, &card.id).cloned().unwrap_or(card);
        report_graveyard_landing(ctx, &landed, moved);
    })
}

/// `hear_back`'s arguments: turns to wait, and the stage heard back with (default the next).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HearBackArgs {
    pub turns: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<u32>,
}

/// R1854004 (Stinkyscape #112 Job Application): the next stage opens at the start of its controller's Nth
/// turn from now, before that turn's triggers and draw (at once for N ≤ 0).
pub fn hear_back(args: HearBackArgs) -> Effect {
    Effect::new("hearBack", move |ctx| {
        let Some(card) = quest_card_of(ctx) else {
            return;
        };
        let Some(stage) = args
            .stage
            .or_else(|| current_stage_of(&card).map(|stage| stage + 1))
        else {
            return;
        };
        hear_back_on(ctx, args.turns, stage);
    })
}
