//! The autopilot (Meditative+ #18 Cognitive Offloading, MP5, R1183002, R1183003), by §10.7's judge,
//! the practice AI's own evaluation (R9991000).
//!
//! `reduce::end_due_turns` takes `choose`'s action while `due`, until the turn ends, the other player owes
//! one or `AUTOPILOT_MAX_ACTIONS` (then a timeout's, R79). `choose` is pure: candidates are tried on the
//! concealed copy (R222, R1714000) on the dry run's seed (§9.3). Three steps: (1) their prompt: the best of
//! the first `AUTOPILOT_ANSWERS_TRIED` answers; (2) the best play or attack, when it beats leaving the board as
//! it is (`Outcome::worth_taking`); (3) end the turn. No activation, switch,
//! emote, draw offer or concession.
//!
//! R1844000 (Stinkyscape #46, #47): as an aura, engaged each turn (`engage_aura`), reread each step
//! (`aura_reach`); a count takes R456's actions, not answers, then hands the turn back
//! (`release_spent_aura`).

use crate::combat::AttackTarget;
use crate::config::AUTOPILOT_ANSWERS_TRIED;
use crate::duos_life::effective_life;
use crate::play_choices::PlayAction;
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{Autopilot, CardInstance, GameState, find_instance};
use crate::subsystems::judge::value;
use crate::subsystems::scorer::{DRY_RUN_SEED, concealed_copy, dry_run_plays, projected_board_damage};
use crate::wire::{Action, ActionBody, ActionType, GameEvent, Phase, PlayerId, Winner, opponent_of};

/// R1183002: `player`'s own turn to its end, once, no result; R1844000: an aura's turn becomes whole.
pub fn engage(sink: &mut EngineSink<'_>, player: PlayerId) {
    if sink.state.result.is_some() || sink.state.active != player {
        return;
    }
    let turn = sink.state.turn;
    if let Some(status) = sink.state.players[player].autopilot.as_mut()
        && status.turn == turn
    {
        if status.aura_actions.take().is_some() {
            sink.events.push(GameEvent::AutopilotEngaged { player, turn });
        }
        return;
    }
    sink.state.players[player].autopilot = Some(Autopilot {
        turn,
        actions: 0,
        aura_actions: None,
    });
    sink.events.push(GameEvent::AutopilotEngaged { player, turn });
}

/// R1844000: an autopilot aura's reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuraReach {
    /// The first this-many R456 actions.
    Actions(i32),
    /// The whole turn.
    Turn,
}

/// R1844000: `player`'s autopilot auras' reach (§3.2): a whole turn if any, else the largest printed count.
pub fn aura_reach(state: &GameState, player: PlayerId) -> Option<AuraReach> {
    if !state.may_have(crate::texts::Feature::pilots_turn)
        && !state.may_have(crate::texts::Feature::pilots_actions)
    {
        return None;
    }
    let mut most: Option<i32> = None;
    for card in crate::damage::acting_texts_of(state, player) {
        for text in crate::scripts::texts_of(state, card) {
            if text.flags.pilots_turn == Some(true) {
                return Some(AuraReach::Turn);
            }
            if let Some(count) = text.flags.pilots_actions.filter(|count| *count > 0) {
                most = Some(most.map_or(count, |held| held.max(count)));
            }
        }
    }
    most.map(AuraReach::Actions)
}

/// R1844000: an aura takes the turn as it begins; later arrivals wait.
pub fn engage_aura(sink: &mut EngineSink<'_>, player: PlayerId) {
    if sink.state.result.is_some() || sink.state.active != player || aura_reach(sink.state, player).is_none()
    {
        return;
    }
    let turn = sink.state.turn;
    sink.state.players[player].autopilot = Some(Autopilot {
        turn,
        actions: 0,
        aura_actions: Some(0),
    });
    sink.events.push(GameEvent::AutopilotEngaged { player, turn });
}

/// R1844000: the actions an aura of `limit` has taken this turn, all once it is over.
pub fn aura_actions_taken(state: &GameState, player: PlayerId, limit: i32) -> i32 {
    if state.active != player {
        return 0;
    }
    let status = state.players[player].autopilot;
    let taken = status.and_then(|status| status.aura_actions);
    taken.map_or(limit, |taken| taken.min(limit))
}

/// R1844000: drops a spent or aura-less status, nothing open; Cognitive Offloading's stays.
pub fn release_spent_aura(state: &mut GameState) {
    let player = state.active;
    let Some(taken) = state.players[player]
        .autopilot
        .and_then(|status| status.aura_actions)
    else {
        return;
    };
    if state.pending.is_some() {
        return;
    }
    let spent = match aura_reach(state, player) {
        None => true,
        Some(AuraReach::Actions(limit)) => taken >= limit,
        Some(AuraReach::Turn) => false,
    };
    if spent {
        state.players[player].autopilot = None;
    }
}

/// The active player owes an action: main phase, nothing open, or their prompt; R1844000: on an aura's turn,
/// only with an aura acting and count left, or the last counted action's prompt open.
pub fn due(state: &GameState) -> Option<PlayerId> {
    let player = state.active;
    let status = state.players[player].autopilot?;
    if state.result.is_some() || status.turn != state.turn || state.mulligan.is_some() {
        return None;
    }
    if let Some(taken) = status.aura_actions {
        match aura_reach(state, player) {
            None => return None,
            Some(AuraReach::Actions(limit)) if taken >= limit && state.pending.is_none() => return None,
            Some(_) => {}
        }
    }
    match &state.pending {
        Some(pending) => (pending.player_id == player).then_some(player),
        None => (state.phase == Phase::Main).then_some(player),
    }
}

/// R1183003, R9991000: a trial's result in field order: a win, a lethal board, the judge's value; a loss is none.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct Outcome {
    won: bool,
    lethal: bool,
    value: f64,
}

impl Outcome {
    /// Better than leaving the board as it is, at `standing`.
    fn worth_taking(self, standing: f64) -> bool {
        self.won || self.lethal || self.value > standing
    }
}

/// R1183003: `body` tried on a concealed copy on the dry run's seed; `None` if refused or lost.
fn trial(base: &GameState, player: PlayerId, body: &ActionBody) -> Option<Outcome> {
    trial_with(base, player, |sink| {
        let action = Action::new(body.clone(), player, "autopilot:trial".to_string());
        crate::reduce::apply_action(sink, &action).ok()
    })
}

/// R1183003: `run` on a copy of `base`, settled; `None` if refused or lost.
fn trial_with(
    base: &GameState,
    player: PlayerId,
    run: impl FnOnce(&mut EngineSink<'_>) -> Option<()>,
) -> Option<Outcome> {
    let enemy = opponent_of(player);

    let mut copy = base.clone();
    let mut events = Vec::new();
    let mut rng = Rng::new(DRY_RUN_SEED, 0);
    {
        let mut sink = EngineSink::new(&mut copy, &mut events, &mut rng);
        sink.dry_running = true;
        run(&mut sink)?;
        crate::triggers::settle(&mut sink, crate::triggers::SettleOptions::default());
    }

    let winner = copy.result.as_ref().map(|result| result.winner);
    if winner.is_some_and(|winner| winner != Winner::from(player)) {
        return None;
    }
    let won = winner == Some(Winner::from(player));
    // R2201000: no lethal against a seat that cannot lose.
    let lethal = !won
        && crate::state::can_lose(&copy, enemy)
        && effective_life(&copy, enemy) <= projected_board_damage(&copy, player);
    Some(Outcome {
        won,
        lethal,
        value: value(&copy, player),
    })
}

/// The earlier wins ties.
fn best_of(base: &GameState, player: PlayerId, candidates: &[ActionBody]) -> Option<(ActionBody, Outcome)> {
    let mut best: Option<(ActionBody, Outcome)> = None;
    for body in candidates {
        let Some(outcome) = trial(base, player, body) else {
            continue;
        };
        if best.as_ref().is_none_or(|(_, held)| outcome > *held) {
            best = Some((body.clone(), outcome));
        }
    }
    best
}

/// R7780002: the best-ranked forced attack, by its place in `targets`; ties keep the earlier.
pub fn best_forced_attack(
    state: &GameState,
    attacker: &CardInstance,
    targets: &[AttackTarget],
) -> Option<usize> {
    let player = attacker.controller;
    let base = concealed_copy(state, player);
    let mut best: Option<(usize, Option<Outcome>)> = None;
    for (at, target) in targets.iter().enumerate() {
        let outcome = trial_with(&base, player, |sink| {
            let live = find_instance(sink.state, &attacker.id)?.clone();
            crate::combat::force_attack(sink, &live, target);
            Some(())
        });
        let better = match (&best, outcome) {
            (None, _) => true,
            (Some((_, None)), Some(_)) => true,
            (Some((_, Some(held))), Some(outcome)) => outcome > *held,
            (Some(_), None) => false,
        };
        if better {
            best = Some((at, outcome));
        }
    }
    best.map(|(at, _)| at)
}

/// R1183003: the next action (the header's three steps), `None` with none.
pub fn choose(state: &GameState, player: PlayerId) -> Option<ActionBody> {
    let actions = crate::reduce::legal_actions(state, player);
    let of_type = |kind: ActionType| -> Vec<ActionBody> {
        actions
            .iter()
            .filter(|action| action.action_type() == kind)
            .cloned()
            .collect()
    };

    if state
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id == player)
    {
        let answers: Vec<ActionBody> = of_type(ActionType::Answer)
            .into_iter()
            .take(AUTOPILOT_ANSWERS_TRIED)
            .collect();
        let base = concealed_copy(state, player);
        return best_of(&base, player, &answers)
            .map(|(body, _)| body)
            .or_else(|| answers.first().cloned());
    }

    let mut tried = card_plays(state, player, &of_type(ActionType::Play));
    tried.extend(of_type(ActionType::Attack));
    if !tried.is_empty() {
        let base = concealed_copy(state, player);
        if let Some((action, outcome)) = best_of(&base, player, &tried)
            && outcome.worth_taking(value(&base, player))
        {
            return Some(action);
        }
    }

    of_type(ActionType::EndTurn).into_iter().next()
}

/// R1183003's step 2: each card's listed scorer plays, else its first listed play.
fn card_plays(state: &GameState, player: PlayerId, plays: &[ActionBody]) -> Vec<ActionBody> {
    let mut cards: Vec<&String> = Vec::new();
    for play in plays {
        if let ActionBody::Play { instance_id, .. } = play
            && !cards.contains(&instance_id)
        {
            cards.push(instance_id);
        }
    }
    let mut tried: Vec<ActionBody> = Vec::new();
    for id in cards {
        let Some(card) = find_instance(state, id) else {
            continue;
        };
        let from = tried.len();
        tried.extend(
            dry_run_plays(state, player, card)
                .into_iter()
                .map(ActionBody::from)
                .filter(|body| plays.contains(body)),
        );
        if tried.len() == from {
            tried.extend(
                plays
                    .iter()
                    .find(|body| PlayAction::from_body(body).is_some_and(|play| &play.instance_id == id))
                    .cloned(),
            );
        }
    }
    tried
}
