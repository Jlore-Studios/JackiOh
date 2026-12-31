//! `reduce(state, action)` and `legal_actions` (SPEC §9.3, §10.2, §10.5), pure: a refused action leaves the
//! state untouched; the rng is rebuilt from `(state.seed, state.rng_cursor)` (SURFACE §4.1, §6.1) and fused
//! scripts come from the state (SURFACE §6.6).
//!
//! Each rule lives in the module that owns it, which gives both what `legal_actions` offers and what is
//! refused, so the two never disagree (§9.3). An attack can come back with its trap window's prompt open and
//! the combat owed on `state.work` (R113); a Frozen unit's switch is refused (§4.1, R1174000); `turn` owns
//! draws, concede, End turn and the turn cap (§2.2, §2.5, R36); a sandbox action is accepted only by a
//! sandbox game and never listed (R923000–R923003).

use std::ops::ControlFlow;

use serde::{Deserialize, Serialize};

use crate::combat::{
    AttackTarget, aims_of, declare_attack, position_after_switch, switch_position, why_cannot_switch_in,
};
use crate::config::{
    AUTOPILOT_MAX_ACTIONS, MAX_MULLIGAN_SUBSETS, NONCE_HISTORY, OFF_TURN_ANSWER_CAP,
    PUZZLE_POLICY_MAX_ACTIONS, TIMEOUT_ANSWER_CAP, TURN_CAP_PLAYER_TURNS,
};
use crate::damage::StrikeAim;
use crate::game_over::end_game;
use crate::layers::AuraTable;
use crate::loop_cap;
use crate::modifiers::remove_modifier;
use crate::play_choices::{PlayAction, graveyard_play_actions_for, play_actions_for};
use crate::play_steps::run_play_steps;
use crate::prompts::{AnswerInput, answer_prompt, prompt_answers};
use crate::puzzle::PuzzlePolicy;
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::setup::{answer_mulligan, begin_setup, mulligan_owed, mulligan_prompt_for, why_mulligan_refused};
use crate::state::{AppliedAction, CardInstance, EngineError, GameState, ModifierKind, find_instance};
use crate::subsystems::activate::{ActivateAction, abilities_of, activate_ability, activate_actions_for};
use crate::subsystems::ai_policy::play_out_turn;
use crate::subsystems::glitch::reset_match;
use crate::subsystems::hero_power::power_ability_of;
use crate::subsystems::judge::{JudgeTape, ask};
use crate::triggers::{SettleOptions, settle};
use crate::turn::{answer_draw, can_offer_draw, concede, end_turn, has_standing_draw_offer, offer_draw};
use crate::wire::{
    Action, ActionBody, ActionType, EventCause, GameEvent, GameOverReason, JudgeVerdict,
    NON_ACTIVE_ACTION_TYPES, PROMPT_OPEN_ACTION_TYPES, Phase, PlayerId, Winner, opponent_of,
};
use crate::zones::{
    BOTH_ROWS, acting_units_of, card_at, carried_units_of, rears_at, slots_of, standing_units_of,
};

/// What `reduce` returns; on a refusal `error` is `Some`, `state` the unchanged input and `events` empty.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReduceResult {
    pub state: GameState,
    pub events: Vec<GameEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A refusal (SURFACE §4.4.9).
fn refused(state: &GameState, error: &str) -> ReduceResult {
    ReduceResult {
        state: state.clone(),
        events: Vec::new(),
        error: Some(error.to_string()),
    }
}

/// R265: what the open mulligans allow: a seat's own mulligan, game-ending actions and timeouts (R79, R268).
const MULLIGAN_OPEN_ACTION_TYPES: &[ActionType] = &[
    ActionType::Mulligan,
    ActionType::Concede,
    ActionType::SetAutoEndTurn,
    ActionType::Timeout,
    ActionType::DisconnectExpired,
    ActionType::CeilingReached,
];

/// The seat the game waits on first: the prompt's holder, else the first seat owing a mulligan (R265), else
/// the active player. For a harness playing both seats (both may owe a mulligan at once).
pub fn seat_to_act(state: &GameState) -> Option<PlayerId> {
    if let Some(pending) = &state.pending {
        return Some(pending.player_id);
    }
    if let Some(owed) = mulligan_owed(state).first() {
        return Some(*owed);
    }
    Some(state.active)
}

/// §4.2: an enemy unit's instance id, or `hero-<player>`.
pub fn attack_target_id(target: &AttackTarget) -> String {
    aim_id(StrikeAim::from(target))
}

fn aim_id(aim: StrikeAim<'_>) -> String {
    match aim {
        StrikeAim::Unit(unit) => unit.id.clone(),
        StrikeAim::Hero(player) => format!("{}{player}", crate::combat::HERO_TARGET_PREFIX),
    }
}

/// The attacker: in a unit pile (dormant too, so `combat` refuses it, §3.2, R13), carried or in the backrow.
fn attacker_of(state: &GameState, player: PlayerId, instance_id: &str) -> Option<CardInstance> {
    // R446: a carried Unit counts (`combat` refuses it). R4665000: a card lying on a unit zone is no Unit.
    let in_piles = state.players[player]
        .units
        .iter()
        .flatten()
        .flatten()
        .find(|card| card.id == instance_id && !crate::zones::lies_on_unit_zone(state, card))
        .cloned();
    if in_piles.is_some() {
        return in_piles;
    }
    let carried = carried_units_of(state, player)
        .into_iter()
        .find(|card| card.id == instance_id)
        .cloned();
    if carried.is_some() {
        return carried;
    }
    // R1081000: and a Unit standing in a backrow zone, behind its front too (R10343020).
    let standing = standing_units_of(state, player)
        .into_iter()
        .chain(crate::zones::rear_units_of(state, player))
        .find(|card| card.id == instance_id)
        .cloned();
    if standing.is_some() {
        return standing;
    }
    // R9663030: and a hand Unit that may attack from there.
    crate::hand_attack::hand_attackers_of(state, player)
        .find(|card| card.id == instance_id)
        .cloned()
}

/// The target: an enemy unit (Dormant too, for `combat` to refuse, R1839000) or hero, never a friendly one
/// (§4.2 step 2).
fn attack_target_of(state: &GameState, player: PlayerId, target_id: &str) -> Option<AttackTarget> {
    let enemy = opponent_of(player);
    if crate::combat::hero_seat_of(target_id) == Some(enemy) {
        return Some(AttackTarget::Hero { player: enemy });
    }
    let unit = crate::zones::units_on_field_of(state, enemy)
        .into_iter()
        .find(|card| card.id == target_id)
        .cloned()?;
    Some(AttackTarget::Unit { instance: unit })
}

fn attack(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    attacker_id: &str,
    target_id: &str,
) -> Result<(), EngineError> {
    let Some(attacker) = attacker_of(sink.state, player, attacker_id) else {
        return Err(EngineError::new(format!("no unit {attacker_id} you control")));
    };

    // R1200: under a Mayor the target is `"random"` and the engine draws it; any mismatch is refused.
    if target_id == crate::config::RANDOM_ATTACK_TARGET {
        if !crate::random_targets::targets_random(sink.state) {
            return Err(EngineError::new(format!("no target {target_id}")));
        }
        let Some(target) = crate::random_targets::draw_attack_target(sink.state, &mut *sink.rng, &attacker)
        else {
            return Err(EngineError::new(format!("no target {target_id}")));
        };
        return declare_attack(sink, &attacker, &target).map(|_| ());
    }
    if crate::random_targets::targets_random(sink.state) {
        return Err(EngineError::new("targets are drawn at random while a Mayor acts"));
    }

    let Some(target) = attack_target_of(sink.state, player, target_id) else {
        return Err(EngineError::new(format!("no target {target_id}")));
    };

    declare_attack(sink, &attacker, &target).map(|_| ())
}

/// §4.1: the player's own switch, spending exertion (R20 is the effect's).
fn switch_action(sink: &mut EngineSink<'_>, player: PlayerId, instance_id: &str) -> Result<(), EngineError> {
    let Some(unit) = attacker_of(sink.state, player, instance_id) else {
        return Err(EngineError::new(format!("no unit {instance_id} you control")));
    };
    switch_position(sink, &unit, Default::default()).map(|_| ())
}

/// B3.2 rule 10, R384, R752: `activate`, or old logs' `activatePower` (the rolled power, else the only
/// ability).
fn activate_card(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    action: &ActionBody,
) -> Result<(), EngineError> {
    let (instance_id, mut named, targets, modes, tributes, is_power) = match action {
        ActionBody::Activate {
            instance_id,
            ability,
            targets,
            modes,
            tributes,
        } => (
            instance_id.clone(),
            ability.clone(),
            targets.clone(),
            modes.clone(),
            tributes.clone(),
            false,
        ),
        ActionBody::ActivatePower { instance_id, targets } => {
            (instance_id.clone(), None, targets.clone(), None, None, true)
        }
        _ => return Err(EngineError::new("unknown action")),
    };
    let card = find_instance(sink.state, &instance_id).cloned();
    if is_power && let Some(card) = &card {
        named = power_ability_of(sink.state, card).map(|ability| ability.id.to_string());
    }
    let activation = ActivateAction {
        instance_id,
        ability: named,
        targets,
        modes,
        tributes,
    };
    activate_ability(sink, player, &activation).map(|_| ())
}

/// R384, R752: each usable "Activate:" ability, a rolled power included, once per drag target (R81).
fn activation_actions(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<ActionBody> {
    activate_actions_for(state, player, card)
        .into_iter()
        .map(ActionBody::from)
        .collect()
}

/// §4.1 and R49: by `switch_position`'s refusal, so the list and the reducer agree.
fn can_switch(auras: &AuraTable<'_>, unit: &CardInstance) -> bool {
    why_cannot_switch_in(auras, unit, position_after_switch(unit), true).is_ok()
}

/// As `reduce` applies an action, before the loop; the autopilot's trials (R1183003) use it too.
pub(crate) fn apply_action(sink: &mut EngineSink<'_>, action: &Action) -> Result<(), EngineError> {
    match &action.body {
        ActionBody::Mulligan { keep } => {
            // R265: each seat's own mulligan, in either order, sealed (R266).
            why_mulligan_refused(sink.state, action.player_id, keep)?;
            answer_mulligan(sink, action.player_id, keep);
            Ok(())
        }
        ActionBody::Play { .. } => {
            let play = PlayAction::from_body(&action.body).expect("a play action body is a PlayAction");
            // MD-D28, R1125: judged pre-play, before §10.5 step 1, from the player's concealed view.
            if crate::subsystems::pareto::watching(sink.state, action.player_id) {
                let optimal = ask(
                    sink.state,
                    |verdict| match verdict {
                        JudgeVerdict::Optimal { optimal } => Some(*optimal),
                        _ => None,
                    },
                    |state| crate::subsystems::pareto::judge_play(state, action.player_id, &play.instance_id),
                    |optimal| JudgeVerdict::Optimal { optimal: *optimal },
                );
                let turn = sink.state.turn;
                sink.state.play_judgement = Some(crate::state::PlayJudgement {
                    instance_id: play.instance_id.clone(),
                    optimal,
                    turn,
                });
            }
            run_play_steps(sink, action.player_id, &play).map(|_| ())
        }
        ActionBody::Emote { emote } => {
            // MD-D29, R1127: only while a card hears it.
            if !crate::query::emotes_heard(sink.state, action.player_id) {
                return Err(EngineError::new("no card hears emotes"));
            }
            sink.events.push(GameEvent::Emoted {
                player: action.player_id,
                emote: *emote,
            });
            Ok(())
        }
        ActionBody::SwitchPosition { instance_id } => switch_action(sink, action.player_id, instance_id),
        ActionBody::Attack {
            attacker_id,
            target_id,
        } => attack(sink, action.player_id, attacker_id, target_id),
        ActionBody::Activate { .. } | ActionBody::ActivatePower { .. } => {
            // R43, R384: the instance's ability; its module owns costs, choices and use.
            activate_card(sink, action.player_id, &action.body)
        }
        ActionBody::Answer { choice_id, selection } => {
            // §10.6, R122: a card's prompt re-enters its script, an engine one (§10.5 step 6) its answerer.
            let answer = AnswerInput {
                player_id: action.player_id,
                choice_id: choice_id.clone(),
                selection: selection.clone(),
            };
            answer_prompt(sink, &answer).map(|_| ())
        }
        ActionBody::OfferDraw => {
            if !can_offer_draw(sink.state, action.player_id) {
                return Err(EngineError::new("you cannot offer a draw right now"));
            }
            offer_draw(sink, action.player_id);
            Ok(())
        }
        ActionBody::AnswerDraw { accept } => {
            if !has_standing_draw_offer(sink.state, action.player_id) {
                return Err(EngineError::new("there is no draw offer to answer"));
            }
            answer_draw(sink, action.player_id, *accept);
            Ok(())
        }
        ActionBody::Concede => {
            concede(sink, action.player_id);
            Ok(())
        }
        // R923000: refused outside a sandbox game (`sandbox.rs` owns the rule).
        ActionBody::Sandbox { op } => crate::sandbox::apply_sandbox(sink, op),
        ActionBody::EndTurn => {
            end_turn(sink);
            Ok(())
        }
        // R1838000: `trade.rs` owns the rule and the refusal.
        ActionBody::Trade { instance_id } => crate::trade::apply_trade(sink, action.player_id, instance_id),
        // R7760020: `disenchant.rs` owns the rule and the refusal.
        ActionBody::Disenchant { instance_id } => {
            crate::disenchant::apply_disenchant(sink, action.player_id, instance_id)
        }
        // R1853003: `marketplace.rs` owns the rule and its refusals.
        ActionBody::MarketBuy { offer, radiant } => {
            crate::marketplace::apply_market_buy(sink, action.player_id, *offer, *radiant == Some(true))
        }
        // §19.3: `jlards::shop` owns the rule and its refusals.
        ActionBody::Buy { pile, radiant } => {
            crate::jlards::shop::apply_buy(sink, action.player_id, pile, *radiant == Some(true))
        }
        // R4410000: kept so an older client's or log's action reads; always refused.
        ActionBody::MarketSell { .. } => Err(EngineError::new(crate::marketplace::NOTHING_SELLS)),
        // R8352001: a puzzle game keeps R82's automatic turn end off for both seats.
        ActionBody::SetAutoEndTurn { .. } if crate::puzzle::is_puzzle(sink.state) => {
            Err(EngineError::new("a puzzle game keeps the automatic turn end off"))
        }
        ActionBody::SetAutoEndTurn { enabled } => {
            // R345: a preference; `end_due_turns` reads it next, so turning it on may end the turn at once.
            sink.state.players[action.player_id].auto_end_turn = if *enabled { None } else { Some(false) };
            Ok(())
        }
        ActionBody::Timeout => timeout(sink, action),
        ActionBody::DisconnectExpired { player } => {
            end_game(
                sink,
                Winner::from(opponent_of(*player)),
                GameOverReason::Disconnect,
            );
            Ok(())
        }
        ActionBody::CeilingReached => {
            // R79: past the wall-clock ceiling the match is a draw.
            end_game(sink, Winner::Draw, GameOverReason::MatchCeiling);
            Ok(())
        }
    }
}

/// R79 and §2.5: answers only the timed-out player's prompts, by the AI policy. The non-active player's clock
/// answers that one prompt; the active's answers each of theirs, then ends the turn (not past one the other
/// holds).
fn timeout(sink: &mut EngineSink<'_>, action: &Action) -> Result<(), EngineError> {
    let who = action.player_id;
    let turn = sink.state.turn;
    let turn_clock = who == sink.state.active;

    // R268: an open mulligan's clock (R265) keeps this seat's hand, as in Hearthstone, drawing nothing.
    if sink.state.pending.is_none() && sink.state.mulligan.is_some() {
        let keep: Option<Vec<String>> = mulligan_prompt_for(sink.state, who)
            .map(|prompt| prompt.options.iter().map(|option| option.key.clone()).collect());
        if let Some(keep) = keep {
            answer_mulligan(sink, who, &keep);
        }
        return Ok(());
    }

    for _step in 0..TIMEOUT_ANSWER_CAP {
        if sink.state.result.is_some() || sink.state.turn != turn {
            return Ok(());
        }

        if let Some(holder) = sink.state.pending.as_ref().map(|pending| pending.player_id) {
            if holder != who {
                return Ok(());
            }
            let Some(pick) = random_answer(sink, who) else {
                return Ok(());
            };
            // R3925000: each answer is an interaction of its own.
            loop_cap::begin_interaction(sink, Some((who, ActionType::Answer)));
            apply_action(sink, &Action::new(pick, who, action.nonce.clone()))?;
            if !turn_clock {
                return Ok(());
            }
            // The answer's own loop, so a prompt it leads to is open before the next look.
            settle(sink, SettleOptions::default());
            continue;
        }

        if !turn_clock || sink.state.phase != Phase::Main {
            return Ok(());
        }
        loop_cap::begin_interaction(sink, Some((who, ActionType::EndTurn)));
        end_turn(sink);
        settle(sink, SettleOptions::default());
    }
    Ok(())
}

/// R79, R5710000: an unchosen answer to `who`'s prompt: no concession (R84); it leaves a market or sequence
/// (R1002, R1184001), else it is drawn uniformly.
fn random_answer(sink: &mut EngineSink<'_>, who: PlayerId) -> Option<ActionBody> {
    let quit = crate::subsystems::night_market::leave_answer(sink.state)
        .or_else(|| crate::prompts::stop_answer(sink.state));
    if quit.is_some() {
        return quit;
    }
    let answers: Vec<ActionBody> = legal_actions(sink.state, who)
        .into_iter()
        .filter(|body| body.action_type() != ActionType::Concede)
        .collect();
    let index = sink.rng.int(answers.len() as i32);
    answers.get(index.max(0) as usize).cloned()
}

/// R5710000: draws each off-turn prompt's answer once an action settles.
pub(crate) fn answer_off_turn(sink: &mut EngineSink<'_>) {
    #[cfg(feature = "testkit")]
    if crate::testkit::seams::off_turn_held() {
        return;
    }
    for step in 0..OFF_TURN_ANSWER_CAP {
        if sink.state.result.is_some() {
            return;
        }
        let Some(holder) = sink.state.pending.as_ref().map(|pending| pending.player_id) else {
            return;
        };
        if !crate::prompts::asked_off_turn(sink.state, holder) {
            return;
        }
        let Some(pick) = random_answer(sink, holder) else {
            return;
        };
        // R3925000: each answer is an interaction of its own.
        loop_cap::begin_interaction(sink, Some((holder, ActionType::Answer)));
        // R9249020: a skirmish is all one turn.
        let nonce = match &sink.state.skirmish {
            Some(skirmish) => format!("off-turn:{holder}:s{}:a{step}", skirmish.steps),
            None => format!("off-turn:{holder}:t{}:a{step}", sink.state.turn),
        };
        if apply_action(sink, &Action::new(pick, holder, nonce)).is_err() {
            return;
        }
        settle(sink, SettleOptions::default());
    }
}

/// R44, §8 #96: an AI plays out the turn, the player locked out while `aiTurn` is set (R152); a question of
/// theirs outside the playout is the AI's too (§10.7), else the turn would stall (R79).
fn answer_for_locked_out(sink: &mut EngineSink<'_>) {
    for _guard in 0..=TURN_CAP_PLAYER_TURNS {
        if sink.state.result.is_some() {
            return;
        }
        let Some(holder) = sink.state.pending.as_ref().map(|pending| pending.player_id) else {
            return;
        };
        if !sink.state.players[holder].ai_turn {
            return;
        }
        if play_out_turn(sink, holder, Default::default()).actions.is_empty() {
            return;
        }
    }
}

/// B5 E10, R456: what the "your turn ends" rider counts; an answer is part of the action that asked.
const TURN_ACTION_TYPES: &[ActionType] = &[
    ActionType::Play,
    ActionType::Attack,
    ActionType::SwitchPosition,
    ActionType::Activate,
    ActionType::ActivatePower,
];

struct TurnEndsRider {
    id: String,
    actions_left: i32,
    by_instance_id: Option<String>,
}

/// B5 E10, R456: `player`'s rider: the first `turnEnds` modifier whose `thisTurn` expiry, if any, is this
/// turn.
fn turn_ends_rider(state: &GameState, player: PlayerId) -> Option<TurnEndsRider> {
    let modifier = crate::modifiers::turn_ends_of(state, player)?;
    let ModifierKind::TurnEnds {
        actions_left,
        by_instance_id,
    } = &modifier.kind
    else {
        return None;
    };
    Some(TurnEndsRider {
        id: modifier.id.clone(),
        actions_left: *actions_left,
        by_instance_id: by_instance_id.clone(),
    })
}

/// B5 E10, R456: the actor's rider with actions left, read before the action, so a new one counts next.
fn turn_action_counted(state: &GameState, action: &Action) -> Option<String> {
    if !TURN_ACTION_TYPES.contains(&action.action_type()) {
        return None;
    }
    if action.player_id != state.active {
        return None;
    }
    let rider = turn_ends_rider(state, action.player_id)?;
    if rider.actions_left <= 0 {
        None
    } else {
        Some(rider.id)
    }
}

/// R456: spend one once its action is accepted.
fn count_turn_action(state: &mut GameState, player: PlayerId, rider_id: &str) {
    let Some(rider) = turn_ends_rider(state, player) else {
        return;
    };
    if rider.id != rider_id || rider.actions_left <= 0 {
        return;
    }
    for modifier in state.players[player].mods.iter_mut() {
        if modifier.id != rider.id {
            continue;
        }
        if let ModifierKind::TurnEnds { actions_left, .. } = &mut modifier.kind {
            *actions_left -= 1;
            return;
        }
    }
}

/// B5 E10, R456: a spent rider of the active turn, no prompt open, in the main phase (a turn-start one
/// waits).
fn turn_cut_due(state: &GameState) -> Option<TurnEndsRider> {
    if state.result.is_some() || state.pending.is_some() || state.phase != Phase::Main {
        return None;
    }
    let rider = turn_ends_rider(state, state.active)?;
    if rider.actions_left <= 0 {
        Some(rider)
    } else {
        None
    }
}

/// R7767007: the active player's frozen hero, in their main phase with no prompt open: their turn is passed.
fn frozen_turn_due(state: &GameState) -> Option<Option<String>> {
    if state.result.is_some() || state.pending.is_some() || state.phase != Phase::Main {
        return None;
    }
    crate::modifiers::hero_frozen_of(state, state.active)
}

/// R82, R456: end each due turn once the action resolved (cut short, or only ending left unless R345),
/// looping since one may start another. R1844000: first an aura's spent count hands the turn back; R1183002:
/// then an owed autopilot turn plays unless `drive_autopilot` is off (a search's world, the autopilot's own
/// steps).
///
/// Gives back the unit views its last look at what is left to do worked out, for a caller changing nothing they
/// read.
fn end_due_turns(sink: &mut EngineSink<'_>, drive_autopilot: bool) -> crate::views::StillViews {
    for _guard in 0..=TURN_CAP_PLAYER_TURNS {
        answer_off_turn(sink);
        crate::subsystems::autopilot::release_spent_aura(sink.state);
        // R7767007: a frozen hero's turn is passed before anyone, an autopilot included, acts in it.
        if let Some(by_instance_id) = frozen_turn_due(sink.state) {
            let player = sink.state.active;
            loop_cap::begin_interaction(sink, Some((player, ActionType::EndTurn)));
            sink.events.push(GameEvent::TurnCutShort {
                player,
                by_instance_id,
            });
            end_turn(sink);
            settle(sink, SettleOptions::default());
            continue;
        }
        // R8352002: a Survive puzzle's enemy plays its turn by its frozen policy, in every world, as the
        // puzzle's own rule.
        if let Some(policy) = puzzle_policy_due(sink.state) {
            run_puzzle_policy(sink, policy);
            continue;
        }
        if drive_autopilot && let Some(player) = crate::subsystems::autopilot::due(sink.state) {
            run_autopilot(sink, player);
            continue;
        }
        if let Some(cut) = turn_cut_due(sink.state) {
            let player = sink.state.active;
            // R3925000: an interaction of that seat's.
            loop_cap::begin_interaction(sink, Some((player, ActionType::EndTurn)));
            remove_modifier(sink, player, &cut.id);
            sink.events.push(GameEvent::TurnCutShort {
                player,
                by_instance_id: cut.by_instance_id,
            });
            end_turn(sink);
            settle(sink, SettleOptions::default());
            continue;
        }
        crate::views::hold_still(sink.state);
        let due = auto_end_due(sink.state);
        let views = crate::views::stir(sink.state);
        if !due {
            return views;
        }
        let (player, turn) = (sink.state.active, sink.state.turn);
        loop_cap::begin_interaction(sink, Some((player, ActionType::EndTurn)));
        sink.events.push(GameEvent::TurnAutoEnded { player, turn });
        end_turn(sink);
        settle(sink, SettleOptions::default());
    }
    crate::views::StillViews::default()
}

/// R8352002: the policy owes the enemy an action, unless R456's rider or R7767007's frozen hero ends its
/// turn first, as either ends any turn between two actions (`end_due_turns` then ends it).
fn puzzle_policy_due(state: &GameState) -> Option<PuzzlePolicy> {
    if turn_cut_due(state).is_some() || frozen_turn_due(state).is_some() {
        return None;
    }
    crate::subsystems::puzzle_policy::due(state)
}

/// R8352002: plays the enemy's turn of a Survive puzzle: its own prompt answered as R5710000 answers an
/// off-turn one, else `puzzle_policy::choose`'s attack, else End Turn; past `PUZZLE_POLICY_MAX_ACTIONS` or on
/// a refusal, a timeout takes the rest (R79).
fn run_puzzle_policy(sink: &mut EngineSink<'_>, policy: PuzzlePolicy) {
    let turn = sink.state.turn;
    let mut taken: i32 = 0;
    while sink.state.turn == turn && puzzle_policy_due(sink.state) == Some(policy) {
        let enemy = sink.state.active;
        let nonce = format!("puzzle:{enemy}:t{turn}:a{taken}");
        let asked = sink
            .state
            .pending
            .as_ref()
            .is_some_and(|pending| pending.player_id == enemy);
        let body = if taken >= PUZZLE_POLICY_MAX_ACTIONS {
            None
        } else if asked {
            random_answer(sink, enemy)
        } else {
            crate::subsystems::puzzle_policy::choose(sink.state, enemy, policy).or(Some(ActionBody::EndTurn))
        };
        taken += 1;
        let stepped = body
            .is_some_and(|body| puzzle_policy_step(sink, &Action::new(body, enemy, nonce.clone())).is_ok());
        if !stepped {
            let _ = timeout(sink, &Action::new(ActionBody::Timeout, enemy, nonce));
            return;
        }
    }
}

/// R8352002: one of the policy's actions, applied as `autopilot_step` applies one: part of the action that
/// handed the turn over, a refused one changing nothing.
fn puzzle_policy_step(sink: &mut EngineSink<'_>, action: &Action) -> Result<(), EngineError> {
    loop_cap::begin_interaction(sink, Some((action.player_id, action.action_type())));
    let (saved, events_at, rng) = (sink.state.clone(), sink.events.len(), sink.rng.clone());
    let counted = turn_action_counted(sink.state, action);
    if let Err(error) = apply_action(sink, action) {
        // R9991001: what a refused step asked stays asked.
        let judged = std::mem::take(&mut sink.state.judged);
        *sink.state = saved;
        sink.state.judged = judged;
        sink.events.truncate(events_at);
        crate::causes::truncate(sink, events_at);
        #[cfg(feature = "testkit")]
        crate::testkit::seams::truncate_run(sink, events_at);
        *sink.rng = rng;
        return Err(error);
    }
    if let Some(rider_id) = counted {
        count_turn_action(sink.state, action.player_id, &rider_id);
    }
    settle(sink, SettleOptions::default());
    answer_off_turn(sink);
    Ok(())
}

/// R1183002, R1183003: plays `player`'s turn by `autopilot_step`s, a timeout taking the rest past
/// `AUTOPILOT_MAX_ACTIONS` or on a refusal (R79); stops at the turn's or game's end, the other's answer or a
/// spent aura count (R1844000).
fn run_autopilot(sink: &mut EngineSink<'_>, player: PlayerId) {
    let turn = sink.state.turn;
    while sink.state.turn == turn && crate::subsystems::autopilot::due(sink.state) == Some(player) {
        let Some(status) = sink.state.players[player].autopilot else {
            return;
        };
        let nonce = format!("autopilot:{player}:t{turn}:a{}", status.actions);
        let chosen = if status.actions < AUTOPILOT_MAX_ACTIONS {
            ask(
                sink.state,
                |verdict| match verdict {
                    JudgeVerdict::Piloted { body } => Some(body.as_deref().cloned()),
                    _ => None,
                },
                |state| crate::subsystems::autopilot::choose(state, player),
                |body| JudgeVerdict::Piloted {
                    body: body.clone().map(Box::new),
                },
            )
        } else {
            None
        };
        let Some(body) = chosen else {
            let _ = timeout(sink, &Action::new(ActionBody::Timeout, player, nonce));
            return;
        };
        let kind = body.action_type();
        if let Some(status) = sink.state.players[player].autopilot.as_mut() {
            status.actions += 1;
            // R1844000: an aura's count takes R456's actions; an answer is part of the one that asked.
            if let Some(taken) = status.aura_actions.as_mut()
                && TURN_ACTION_TYPES.contains(&kind)
            {
                *taken += 1;
            }
        }
        if autopilot_step(sink, &Action::new(body, player, nonce.clone())).is_err() {
            let _ = timeout(sink, &Action::new(ActionBody::Timeout, player, nonce));
            return;
        }
    }
}

/// R1183002: one autopilot action as `reduce` takes one (counted against R456's rider), but with no state
/// copy or log nonce: it is part of the action that handed the turn over. A refused one changes nothing.
fn autopilot_step(sink: &mut EngineSink<'_>, action: &Action) -> Result<(), EngineError> {
    // R5432000: the fuzz monitor's run record (a turn played out).
    // R8517000
    let frame = crate::causes::open_game(sink, crate::causes::Step::Root);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    let stepped = autopilot_step_now(sink, action);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Playout);
    crate::causes::close(sink, frame);
    stepped
}

fn autopilot_step_now(sink: &mut EngineSink<'_>, action: &Action) -> Result<(), EngineError> {
    // R3925000: its seat's interaction.
    loop_cap::begin_interaction(sink, Some((action.player_id, action.action_type())));
    let (saved, events_at, rng) = (sink.state.clone(), sink.events.len(), sink.rng.clone());
    let counted = turn_action_counted(sink.state, action);
    if let Err(error) = apply_action(sink, action) {
        // R9991001: what a refused step asked stays asked.
        let judged = std::mem::take(&mut sink.state.judged);
        *sink.state = saved;
        sink.state.judged = judged;
        sink.events.truncate(events_at);
        crate::causes::truncate(sink, events_at);
        #[cfg(feature = "testkit")]
        crate::testkit::seams::truncate_run(sink, events_at);
        *sink.rng = rng;
        return Err(error);
    }
    if let Some(rider_id) = counted {
        count_turn_action(sink.state, action.player_id, &rider_id);
    }
    settle(sink, SettleOptions::default());
    answer_off_turn(sink);
    answer_for_locked_out(sink);
    let _ = end_due_turns(sink, false);
    Ok(())
}

/// §2.5, R82: only ending the turn is left, unless turned off (R345); stops at the first other action, as it
/// runs after every action and a full list cost a third of a gate game.
fn auto_end_due(state: &GameState) -> bool {
    if state.result.is_some() || state.pending.is_some() || state.phase != Phase::Main {
        return false;
    }
    let player = state.active;
    if state.players[player].auto_end_turn == Some(false) {
        return false;
    }
    // The first move the board shows settles it; the hand's plays, walked first, take longest to list.
    if state.mulligan.is_none() && a_unit_may_act(state, player) {
        return false;
    }
    let walk = each_legal_action(state, player, &mut |action| match action.action_type() {
        ActionType::EndTurn | ActionType::Concede | ActionType::OfferDraw | ActionType::Emote => {
            ControlFlow::Continue(())
        }
        _ => ControlFlow::Break(()),
    });
    walk.is_continue()
}

/// Whether `each_legal_action` lists an attack or a switch for `player`, whose Main phase it is.
fn a_unit_may_act(state: &GameState, player: PlayerId) -> bool {
    let auras = AuraTable::lazy(state);
    acting_units_of(state, player)
        .into_iter()
        .any(|unit| can_switch(&auras, unit) || !aims_of(&auras, unit).is_empty())
}

fn remember_nonce(state: &mut GameState, nonce: &str, events: &[GameEvent], causes: Vec<EventCause>) {
    state.applied.push(AppliedAction {
        nonce: nonce.to_string(),
        events: events.to_vec(),
        causes,
    });
    if state.applied.len() > NONCE_HISTORY {
        let excess = state.applied.len() - NONCE_HISTORY;
        state.applied.drain(0..excess);
    }
}

/// §9.3, §10.2: apply one action; a refusal returns the input unchanged, a replayed nonce its first events.
pub fn reduce(state: &GameState, action: &Action) -> ReduceResult {
    reduce_watched(state, action, &[])
}

/// `reduce`, for a host whose `seats` someone watches: the same game, whose state also carries each seat's
/// steps for `view_for` (R10440000).
pub fn reduce_watched(state: &GameState, action: &Action, seats: &[PlayerId]) -> ReduceResult {
    let mut stepped = reduce_driving(state, action, true, seats);
    release(&mut stepped.state);
    stepped
}

/// `reduce` for a search's world (§9): an owed autopilot turn (R1183002) stays owed, so no search
/// nests in a node. Games and replays use `reduce`.
pub fn reduce_unpiloted(state: &GameState, action: &Action) -> ReduceResult {
    let mut stepped = reduce_searching(state, action);
    release(&mut stepped.state);
    stepped
}

/// `reduce_unpiloted` for a caller that only reads the state it gets, or steps on from it: what its texts
/// declare (`index_texts`) and its unit views (`hold_still`) stay known. To change that state, copy it first.
pub fn reduce_searching(state: &GameState, action: &Action) -> ReduceResult {
    let mut stepped = reduce_driving(state, action, false, &[]);
    if stepped.error.is_none() && stepped.state.views.kept().is_none() {
        crate::views::hold_still(&mut stepped.state);
    }
    stepped
}

/// Forgets what `reduce_held` knew of a state others may now change.
fn release(state: &mut GameState) {
    crate::texts::forget_texts(state);
    let _ = crate::views::stir(state);
}

/// `drive_autopilot`: whether an owed autopilot turn is played. R2201001: under the game's pool hold.
fn reduce_driving(
    state: &GameState,
    action: &Action,
    drive_autopilot: bool,
    watched: &[PlayerId],
) -> ReduceResult {
    crate::catalog::with_pool_hold(state, || reduce_held(state, action, drive_autopilot, watched))
}

fn reduce_held(
    state: &GameState,
    action: &Action,
    drive_autopilot: bool,
    watched: &[PlayerId],
) -> ReduceResult {
    if let Some(previous) = state.applied.iter().find(|entry| entry.nonce == action.nonce) {
        return ReduceResult {
            state: state.clone(),
            events: previous.events.clone(),
            error: None,
        };
    }

    if state.result.is_some() {
        return refused(state, "the game is over");
    }

    let action_type = action.action_type();

    // A prompt blocks all but its answer and game-ending actions (§9.3, R79).
    if let Some(pending) = &state.pending {
        let allowed = PROMPT_OPEN_ACTION_TYPES.contains(&action_type);
        if !allowed {
            return refused(state, "a prompt is open: answer it first");
        }
        let is_answer = action_type == ActionType::Answer || action_type == ActionType::Mulligan;
        if is_answer && pending.player_id != action.player_id {
            return refused(state, "that prompt belongs to the other player");
        }
    }

    // R265: open mulligans make no seat "not on turn" (§2.1); only mulligans and game-ending actions move.
    let mulligan_open = state.pending.is_none() && state.mulligan.is_some();
    if mulligan_open && !MULLIGAN_OPEN_ACTION_TYPES.contains(&action_type) {
        return refused(state, "the mulligan is open: answer it first");
    }

    let non_active = action.player_id != state.active;
    if non_active
        && !mulligan_open
        && !NON_ACTIVE_ACTION_TYPES.contains(&action_type)
        && state.pending.as_ref().map(|pending| pending.player_id) != Some(action.player_id)
    {
        return refused(state, "it is not your turn");
    }

    let mut next = state.clone();
    next.searched.0 = !drive_autopilot;
    let taped = JudgeTape::open(&mut next, action);
    // R179: composed on entry if none (it came through JSON); a Fuse composes its own.
    crate::scripts::sync_fused_scripts(&mut next);
    crate::texts::carry_texts(state, &mut next);
    let mut events: Vec<GameEvent> = Vec::new();
    // R5432000: the fuzz monitor's run record.
    #[cfg(feature = "testkit")]
    let stream = crate::testkit::seams::open_stream(&next.seed, &events);
    let mut rng = Rng::new(&next.seed, next.rng_cursor);
    let causes;
    let trail;
    let mut views;
    {
        let mut sink = EngineSink::new(&mut next, &mut events, &mut rng);
        crate::trail::watch(&mut sink, watched);
        // R3925000: an interaction, counted against the loop cap.
        loop_cap::begin_interaction(&mut sink, Some((action.player_id, action_type)));

        let counted = turn_action_counted(sink.state, action);
        if let Err(error) = apply_action(&mut sink, action) {
            #[cfg(feature = "testkit")]
            crate::testkit::seams::close_stream(stream, &[], false);
            return refused(state, &error.message);
        }
        if let Some(rider_id) = counted {
            count_turn_action(sink.state, action.player_id, &rider_id);
        }

        // §10.3: settle until done or a prompt waits.
        settle(&mut sink, SettleOptions::default());
        answer_off_turn(&mut sink);
        answer_for_locked_out(&mut sink);
        views = end_due_turns(&mut sink, drive_autopilot);
        // R676: a Glitch's reset goes once its action has settled.
        if sink.state.reset_owed == Some(true) {
            loop_cap::begin_interaction(&mut sink, None);
            views = crate::views::StillViews::default();
            reset_match(&mut sink);
        }
        loop_cap::end_interaction(&sink);
        // R8517000
        causes = crate::causes::take(&mut sink);
        trail = crate::trail::take(&mut sink, &action.nonce);
    }
    // R9131024: nothing waits, so the next action counts its own.
    if next.pending.is_none() && next.work.is_empty() {
        next.cry_triggers = None;
    }
    // R7774010: a Scout's reveal, once the action has settled.
    if next.may_have(crate::texts::Feature::scouts_plays) {
        views = crate::views::StillViews::default();
        crate::subsystems::pareto::reveal_scouted(&mut next);
    }
    if taped {
        next.judged.close();
    }

    next.rng_cursor = rng.cursor();
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_stream(stream, &events, true);
    remember_nonce(&mut next, &action.nonce, &events, causes);
    #[cfg(any(debug_assertions, feature = "testkit"))]
    // Only a search's step leaves the autopilot's turn owed: a release tool checks the real moves alone.
    if cfg!(debug_assertions) || drive_autopilot {
        crate::texts::assert_texts_whole(&next);
    }
    // Nothing since that look changed what a view reads.
    next.views = views;
    next.trail = trail;
    ReduceResult {
        state: next,
        events,
        error: None,
    }
}

/// Start the game: shuffle, deal and open both mulligans (§2.1, R265).
pub fn begin_game(state: &GameState) -> ReduceResult {
    // R2201001: under the game's pool hold.
    crate::catalog::with_pool_hold(state, || begin_held(state))
}

fn begin_held(state: &GameState) -> ReduceResult {
    let mut next = state.clone();
    let mut events: Vec<GameEvent> = Vec::new();
    // R5432000: the fuzz monitor's run record.
    #[cfg(feature = "testkit")]
    let stream = crate::testkit::seams::open_stream(&next.seed, &events);
    let mut rng = Rng::new(&next.seed, next.rng_cursor);
    {
        let mut sink = EngineSink::new(&mut next, &mut events, &mut rng);
        begin_setup(&mut sink);
        loop_cap::end_interaction(&sink);
    }
    next.rng_cursor = rng.cursor();
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_stream(stream, &events, true);
    ReduceResult {
        state: next,
        events,
        error: None,
    }
}

fn mulligan_subsets(ids: &[String]) -> Vec<Vec<String>> {
    // `2 ** ids.length`, which past 63 cards is past any cap anyway.
    let total: u64 = 1u64.checked_shl(ids.len() as u32).unwrap_or(u64::MAX);
    if ids.len() >= 64 || total > MAX_MULLIGAN_SUBSETS as u64 {
        return vec![ids.to_vec(), Vec::new()];
    }
    let mut out: Vec<Vec<String>> = Vec::new();
    for mask in 0..total {
        out.push(
            ids.iter()
                .enumerate()
                .filter(|(i, _)| mask & (1u64 << i) != 0)
                .map(|(_, id)| id.clone())
                .collect(),
        );
    }
    out
}

/// Every unrefused action (§10.2), each from the module that refuses it (R81 choices crossed, bounded by
/// R90).
pub fn legal_actions(state: &GameState, player: PlayerId) -> Vec<ActionBody> {
    let mut out: Vec<ActionBody> = Vec::new();
    let _ = each_legal_action(state, player, &mut |action| {
        out.push(action);
        ControlFlow::Continue(())
    });
    out
}

/// R90, R8353002: whether a bound cut `legal_actions(state, player)`: an open prompt's answers at
/// `MAX_PROMPT_ANSWERS` (a list that fills the bound exactly reads as cut), a mulligan past
/// `MAX_MULLIGAN_SUBSETS`, or a play of a hand or graveyard card or an Activate whose choice combinations R90
/// cut (`ListedChoices.truncated`). It follows `each_legal_action`'s gates, so it reads the list that call
/// gives; the puzzle solver reads it to know whether its search saw every move (§17.4).
pub fn legal_actions_truncated(state: &GameState, player: PlayerId) -> bool {
    if state.result.is_some() {
        return false;
    }
    if let Some(pending) = &state.pending {
        return pending.player_id == player && crate::prompts::prompt_answers_truncated(pending);
    }
    if state.mulligan.is_some() {
        // `mulligan_subsets`' fallback: past the bound it lists only "keep all" and "keep none".
        return mulligan_prompt_for(state, player).is_some_and(|mulligan| {
            1u64.checked_shl(mulligan.options.len() as u32)
                .is_none_or(|total| total > MAX_MULLIGAN_SUBSETS as u64)
        });
    }
    if state.active != player || state.phase != Phase::Main {
        return false;
    }
    let side = &state.players[player];
    if side
        .hand
        .iter()
        .any(|card| crate::play_choices::hand_play_choices_truncated(state, player, card))
        || side
            .graveyard
            .iter()
            .any(|card| crate::play_choices::graveyard_play_choices_truncated(state, player, card))
    {
        return true;
    }
    // Both sides' acting cards: an opponent's ability the player may not use lists nothing, so is never cut.
    [player, opponent_of(player)].into_iter().any(|owner| {
        BOTH_ROWS.into_iter().any(|row| {
            slots_of(owner, row).into_iter().any(|zone_ref| {
                card_at(state, zone_ref).is_some_and(|card| {
                    crate::subsystems::activate::activation_choices_truncated(state, player, card)
                })
            })
        })
    })
}

/// The list's one source, one action at a time: an existence check (`auto_end_due`) stops at a `Break`.
pub(crate) fn each_legal_action(
    state: &GameState,
    player: PlayerId,
    visit: &mut dyn FnMut(ActionBody) -> ControlFlow<()>,
) -> ControlFlow<()> {
    if state.result.is_some() {
        return ControlFlow::Continue(());
    }

    if let Some(pending) = &state.pending {
        // R211: a concede from either seat while a prompt is open (§2.5, BUILD M1-T3); never §10.7's (R84).
        if pending.player_id != player {
            return visit(ActionBody::Concede);
        }
        for answer in prompt_answers(pending) {
            visit(answer)?;
        }
        return visit(ActionBody::Concede);
    }

    if state.mulligan.is_some() {
        // R265: a seat owing a mulligan gets its answers and concede (R211); one that answered, concede.
        let keys: Option<Vec<String>> = mulligan_prompt_for(state, player)
            .map(|mulligan| mulligan.options.iter().map(|option| option.key.clone()).collect());
        let Some(keys) = keys else {
            return visit(ActionBody::Concede);
        };
        for keep in mulligan_subsets(&keys) {
            visit(ActionBody::Mulligan { keep })?;
        }
        return visit(ActionBody::Concede);
    }

    if has_standing_draw_offer(state, player) {
        visit(ActionBody::AnswerDraw { accept: true })?;
        visit(ActionBody::AnswerDraw { accept: false })?;
    }

    // MD-D29, R1127: either seat, while a card hears it, never with a prompt or mulligan open.
    if crate::query::emotes_heard(state, player) {
        for emote in crate::wire::EMOTE_IDS.iter() {
            visit(ActionBody::Emote { emote: *emote })?;
        }
    }

    if state.active != player || state.phase != Phase::Main {
        return visit(ActionBody::Concede);
    }

    let side = &state.players[player];
    for card in &side.hand {
        for play in play_actions_for(state, player, card) {
            visit(ActionBody::from(play))?;
        }
    }
    // B5 E11, R454: a graveyard card a permission on their field lets them play.
    for card in &side.graveyard {
        for play in graveyard_play_actions_for(state, player, card) {
            visit(ActionBody::from(play))?;
        }
    }

    // R1200: under a Mayor each attacker is listed once, untargeted; the reducer draws.
    let random = crate::random_targets::targets_random(state);
    // #892: one aura table for every attacker's targets and switch.
    let auras = AuraTable::lazy(state);
    for unit in acting_units_of(state, player) {
        if random {
            if !aims_of(&auras, unit).is_empty() {
                visit(ActionBody::Attack {
                    attacker_id: unit.id.clone(),
                    target_id: crate::config::RANDOM_ATTACK_TARGET.to_string(),
                })?;
            }
        } else {
            for aim in aims_of(&auras, unit) {
                visit(ActionBody::Attack {
                    attacker_id: unit.id.clone(),
                    target_id: aim_id(aim),
                })?;
            }
        }
        if can_switch(&auras, unit) {
            visit(ActionBody::SwitchPosition {
                instance_id: unit.id.clone(),
            })?;
        }
    }

    // R9663030: a hand Unit that may attack from there; it has no position to switch.
    for unit in crate::hand_attack::hand_attackers_of(state, player) {
        if random && !aims_of(&auras, unit).is_empty() {
            visit(ActionBody::Attack {
                attacker_id: unit.id.clone(),
                target_id: crate::config::RANDOM_ATTACK_TARGET.to_string(),
            })?;
        } else if !random {
            for aim in aims_of(&auras, unit) {
                visit(ActionBody::Attack {
                    attacker_id: unit.id.clone(),
                    target_id: aim_id(aim),
                })?;
            }
        }
    }

    // R43, R384: every card acting on the field: each unit pile's top, then the backrow, lane by lane, a
    // Two-Man rear after its front (R10343020).
    for row in BOTH_ROWS {
        for zone_ref in slots_of(player, row) {
            for card in card_at(state, zone_ref)
                .into_iter()
                .chain(rears_at(state, zone_ref))
            {
                for activation in activation_actions(state, player, card) {
                    visit(activation)?;
                }
            }
        }
    }

    // MD-D9: the opponent's cards' abilities either player may use; a card with none is skipped first.
    for row in BOTH_ROWS {
        for zone_ref in slots_of(opponent_of(player), row) {
            for card in card_at(state, zone_ref)
                .into_iter()
                .chain(rears_at(state, zone_ref))
            {
                let open = abilities_of(state, card)
                    .iter()
                    .any(|decl| decl.cost.is_some_and(|cost| cost.either_player == Some(true)));
                if !open {
                    continue;
                }
                for activation in activation_actions(state, player, card) {
                    visit(activation)?;
                }
            }
        }
    }

    // R1838000: each Tradable hand card, in hand order, that `trade.why_trade_refused` passes.
    for card in &side.hand {
        if crate::trade::why_trade_refused(state, player, &card.id).is_ok() {
            visit(ActionBody::Trade {
                instance_id: card.id.clone(),
            })?;
        }
    }
    // R7760020: each hand card with Disenchant, in hand order, that `disenchant.why_disenchant_refused` passes.
    for card in &side.hand {
        if crate::disenchant::why_disenchant_refused(state, player, &card.id).is_ok() {
            visit(ActionBody::Disenchant {
                instance_id: card.id.clone(),
            })?;
        }
    }
    // R1853003: each lot offered, in order (R2250002), that `marketplace.rs` passes; none sells (R4410000).
    if let Some(market) = &state.marketplace {
        let offered = crate::marketplace::offered_to(market, player).count() as i32;
        for offer in 0..offered {
            // R10343019: a contract's Radiant buy after its plain one.
            for radiant in [None, Some(true)] {
                if crate::marketplace::why_market_buy_refused(state, player, offer, radiant.is_some()).is_ok()
                {
                    visit(ActionBody::MarketBuy { offer, radiant })?;
                }
            }
        }
    }

    // §19.3: each pile in the shop's order, then its Radiant copy, that `jlards::shop` passes.
    if let Some(jlards) = &state.jlards {
        for pile in &jlards.piles {
            for radiant in [None, Some(true)] {
                if crate::jlards::shop::why_buy_refused(state, player, &pile.id, radiant.is_some()).is_ok() {
                    visit(ActionBody::Buy {
                        pile: pile.id.clone(),
                        radiant,
                    })?;
                }
            }
        }
    }

    if can_offer_draw(state, player) {
        visit(ActionBody::OfferDraw)?;
    }

    visit(ActionBody::EndTurn)?;
    visit(ActionBody::Concede)
}
