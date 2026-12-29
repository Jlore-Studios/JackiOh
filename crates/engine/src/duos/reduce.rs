//! `duos_begin` and `duos_reduce` (#936 S4): one Duos step, then the settle.
//!
//! A step is a duel action (to its duel's `reduce` under the action's nonce; End turn only marks its seat
//! ended, B5), a pass (B20) or a concede (B11). Then the settle, in order, until nothing moves
//! (`DUOS_SETTLE_CAP`):
//!   1. the judge (B16), unless this pass closes the round (4);
//!   2. round 1 opens once all mulligans resolved and both first turns began (B2, B7);
//!   3. a round seat with only End turn left and no pass is ended (B9, R82's rule);
//!   4. once both round seats ended, however the last one did (End turn, an effect, R456, or 3), End turn
//!      reaches each duel it has not reached, duel 0 then duel 1 (B5, `round_end_nonce`), then one judge
//!      (B16, §13.4);
//!   5. once both duels' turns moved on, the next round opens (B5, B8).
//!
//! Every duel change re-equalizes the pools (B15, `duel_changed`).

use crate::catalog::fused_id_specs;
use crate::config::{DUOS_SETTLE_CAP, SETUP_TURN};
use crate::mana::mana_event;
use crate::reduce::{begin_game, reduce};
use crate::resolve::RETURN_PRICE_KEY;
use crate::state::{CardInstance, EngineError, GameState};
use crate::subsystems::hero_power::POWER_KEY;
use crate::subsystems::judge::DuosTape;
use crate::wire::{
    Action, ActionBody, DUOS_DUELS, DUOS_REASON_CEILING, DUOS_REASON_CONCEDE, DUOS_REASON_DUEL_RESULT,
    DUOS_REASON_POOL_EMPTIED, DUOS_REASON_TURN_CAP, DUOS_REASON_VOIDED, DuosAction, DuosActionBody,
    DuosEvent, DuosOutcome, DuosResult, DuosSeat, GameEvent, GameOverReason, PerTeam, Phase, PlayerId, Team,
    Zone,
};

use super::legal::{auto_end_due, why_duel_refused, why_pass_refused};
use super::state::{DuosBegunTurn, DuosReduceResult, DuosState, duos_seat};

/// The wrapper's nonce prefix, refused on seats' actions so none pre-empts a round close (R270's stall).
pub const DUOS_NONCE_PREFIX: &str = "duos:";

/// The settle's nonce after `duos_begin`.
const BEGIN_NONCE: &str = "duos:begin";

/// Deal both duels and open the mulligans (B1, B2); refused once begun.
pub fn duos_begin(state: &DuosState) -> DuosReduceResult {
    let begun = state.result.is_some()
        || state.duels.iter().any(|game| {
            game.phase != Phase::Setup
                || game.pending.is_some()
                || game.mulligan.is_some()
                || !game.mulliganed.is_empty()
        });
    if begun {
        return DuosReduceResult::refused(state, EngineError::new("the game has already begun"));
    }
    let mut next = state.clone();
    let mut events: Vec<DuosEvent> = Vec::new();
    for duel in 0..DUOS_DUELS {
        let dealt = begin_game(&next.duels[duel]);
        next.duels[duel] = dealt.state;
        duel_changed(&mut next, duel, &dealt.events);
        push_duel_events(&mut events, duel, dealt.events);
    }
    settle(&mut next, BEGIN_NONCE, &mut events);
    DuosReduceResult {
        state: next,
        events,
        error: None,
    }
}

/// Apply one Duos action; a refusal returns the input state and the reason.
pub fn duos_reduce(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
    let mut next = state.clone();
    next.judged = DuosTape::start(action);
    let mut events: Vec<DuosEvent> = Vec::new();
    if let Err(error) = apply(&mut next, action, &mut events) {
        return DuosReduceResult::refused(state, error);
    }
    settle(&mut next, &action.nonce, &mut events);
    DuosReduceResult {
        state: next,
        events,
        error: None,
    }
}

fn apply(state: &mut DuosState, action: &DuosAction, events: &mut Vec<DuosEvent>) -> Result<(), EngineError> {
    if state.result.is_some() {
        return Err(EngineError::new("the game is over"));
    }
    if action.nonce.starts_with(DUOS_NONCE_PREFIX) {
        return Err(EngineError::new(format!(
            r#"a nonce starting "{DUOS_NONCE_PREFIX}" is the round's own"#
        )));
    }
    let seat = action.seat;
    match &action.body {
        DuosActionBody::Duel { body } => {
            why_duel_refused(state, seat, body)?;
            let duel = seat.duel();
            if *body == ActionBody::EndTurn {
                // B5: the duel waits for the other round seat to end.
                state.ended[duel] = true;
                return Ok(());
            }
            let duel_action = Action::new(body.clone(), seat.player(), action.nonce.clone());
            let result = reduce(&state.duels[duel], &state.judged.hand(duel_action));
            if let Some(error) = result.error {
                return Err(EngineError::new(error));
            }
            state.judged.take(&result.state);
            state.duels[duel] = result.state;
            duel_changed(state, duel, &result.events);
            push_duel_events(events, duel, result.events);
            Ok(())
        }
        DuosActionBody::Pass { instance_id } => {
            why_pass_refused(state, seat, instance_id)?;
            pass(state, seat, instance_id, events);
            Ok(())
        }
        DuosActionBody::Concede => concede(state, seat, events),
    }
}

/// B11: a first concede opens the team's offer, the teammate's ends the game; a repeat is refused.
fn concede(state: &mut DuosState, seat: DuosSeat, events: &mut Vec<DuosEvent>) -> Result<(), EngineError> {
    let team = seat.team();
    match state.concede_offer[team] {
        Some(offer) if offer == seat => Err(EngineError::new(
            "your offer to concede stands: the game ends once your teammate concedes too",
        )),
        Some(_) => {
            end(state, events, won_by(team.other(), DUOS_REASON_CONCEDE));
            Ok(())
        }
        None => {
            state.concede_offer[team] = Some(seat);
            Ok(())
        }
    }
}

/// B20: a pass is no draw, play or discard; no duel hears it but the mana (R1140).
fn pass(state: &mut DuosState, seat: DuosSeat, instance_id: &str, events: &mut Vec<DuosEvent>) {
    let from = seat.duel();
    let mate = seat.teammate();
    let to = mate.duel();
    let cost = state.teams[seat.team()].rules.pass_cost;
    let kept = crate::recursion_log::kept(&state.duels[from]);

    let side = &mut state.duels[from].players[seat.player()];
    let Some(at) = side.hand.iter().position(|card| card.id == instance_id) else {
        return;
    };
    let card = side.hand.remove(at);
    if cost != 0 {
        side.mana.current -= cost;
        let paid = mana_event(seat.player(), side);
        push_duel_events(events, from, vec![paid]);
    }
    crate::zones::forget_hand_watch(&mut state.duels[from], instance_id);

    carry_match_defs(state, from, to, &card.def_id);

    let target: &mut GameState = &mut state.duels[to];
    let new_instance_id = format!("c{}", target.next_id);
    target.next_id += 1;
    let receiver = mate.player();
    let moved = passed_card(kept, card, new_instance_id.clone(), receiver);
    target.players[receiver].hand.push(moved);

    state.passes[from] += 1;
    events.push(DuosEvent::Passed {
        from: seat,
        to: mate,
        instance_id: instance_id.to_string(),
        new_instance_id,
    });
}

/// R1168000: a passed card keeps its return price (R153) and power roll (R43); other memory names its old
/// duel (R862, R1246, §13.1).
const PASSED_MEMORY: &[&str] = &[RETURN_PRICE_KEY, POWER_KEY];

/// B20, R1168000: `card` in `receiver`'s hand as `id`, minus duel-bound memory; the AI's pass model shares
/// it. R4592002: `kept` is the recursion log's.
pub fn passed_card(kept: bool, card: CardInstance, id: String, receiver: PlayerId) -> CardInstance {
    let mut moved = card;
    // R5865401, R1140: the pass leaves the hand, ending its Mighty stay.
    crate::heroic::end_hand_stay(&mut moved);
    moved.id = id;
    crate::origin::note_origin(kept, &mut moved);
    moved.owner = receiver;
    moved.controller = receiver;
    moved.zone = Zone::Hand { player: receiver };
    moved
        .memory
        .retain(|key, _| PASSED_MEMORY.contains(&key.as_str()));
    moved
}

/// Match-made definitions go with the card (R77, R102).
fn carry_match_defs(state: &mut DuosState, from: usize, to: usize, def_id: &str) {
    let mut queue: Vec<String> = vec![def_id.to_string()];
    while let Some(id) = queue.pop() {
        let source = &state.duels[from];
        let Some(def) = source.transient_defs.get(&id).cloned() else {
            continue;
        };
        if let Some(specs) = fused_id_specs(Some(source), &id) {
            queue.extend(specs.into_iter().map(|spec| spec.def_id));
        }
        state.duels[to].transient_defs.entry(id).or_insert(def);
    }
}

/// After every step, until nothing moves, in the header's order.
fn settle(state: &mut DuosState, nonce: &str, events: &mut Vec<DuosEvent>) {
    for _pass in 0..DUOS_SETTLE_CAP {
        // R82's auto-ends due this pass: `auto_end_due` reads only its own duel's `ended`, so both are known
        // before either is applied.
        let idle: [bool; DUOS_DUELS] = std::array::from_fn(|duel| auto_end_due(state, duel));
        // §13.4: a pass that closes the round, however its last seat ended (End turn, an effect, R82), is judged
        // only once both End turns are applied, below.
        let closing = state.result.is_none()
            && state.round > 0
            && state.ended.iter().zip(idle).all(|(ended, due)| *ended || due);
        if !closing && judge(state, events) {
            return;
        }
        if state.round == 0 {
            if !first_round_due(state) {
                return;
            }
            open_round(state, events);
            continue;
        }

        let mut moved = false;
        for (duel, due) in idle.into_iter().enumerate() {
            if due {
                state.ended[duel] = true;
                moved = true;
            }
        }
        if state.ended.iter().all(|ended| *ended) {
            // Both End turns, then one judge (B16).
            for duel in 0..DUOS_DUELS {
                if !state.end_applied[duel] && end_round_turn(state, duel, nonce, events) {
                    moved = true;
                }
            }
            if judge(state, events) {
                return;
            }
            if round_closed(state) {
                open_round(state, events);
                continue;
            }
        }
        if !moved {
            return;
        }
    }
}

/// B2: both duels' mulligans resolved and first turns begun.
fn first_round_due(state: &DuosState) -> bool {
    state
        .duels
        .iter()
        .all(|game| game.mulligan.is_none() && game.turn != SETUP_TURN)
}

/// B5: both seats ended, End turn reached both duels, both turns moved on (not prompt-paused).
fn round_closed(state: &DuosState) -> bool {
    state.ended.iter().all(|ended| *ended)
        && state.end_applied.iter().all(|applied| *applied)
        && (0..DUOS_DUELS).all(|duel| turn_moved(state, duel))
}

/// Whether `duel` left the round's turn or was reset (R676, R1168002).
fn turn_moved(state: &DuosState, duel: usize) -> bool {
    state.round_turns[duel] == SETUP_TURN || state.duels[duel].turn != state.round_turns[duel]
}

/// B2, B5, B8, B22: open the next round (`take_round_turn`; R846 keeps an extra turn's team), lapsing concede
/// offers (B11); a turn ended at once (R456, R1168001) still counts, its seat ended.
fn open_round(state: &mut DuosState, events: &mut Vec<DuosEvent>) {
    state.round += 1;
    for duel in 0..DUOS_DUELS {
        state.passes[duel] = 0;
        if take_round_turn(state, duel) {
            continue;
        }
        // No turn since the last round's: a reset duel (R676) joins as its first turn begins.
        let game = &state.duels[duel];
        state.round_seats[duel] = DuosSeat::of(duel, game.active);
        state.round_turns[duel] = game.turn;
        state.ended[duel] = false;
        state.end_applied[duel] = false;
    }
    state.concede_offer = PerTeam::new(None, None);
    events.push(DuosEvent::RoundStarted { round: state.round });
}

/// R1168001: give `duel` the round's turn; whether there was one. One already past (R456) counts as ended
/// (B7), so each duel moves once a round (§13.3).
fn take_round_turn(state: &mut DuosState, duel: usize) -> bool {
    let after = state.round_turns[duel];
    let begun = &mut state.begun[duel];
    let Some(at) = begun.iter().position(|begun| begun.turn > after) else {
        return false;
    };
    let taken = begun[at];
    begun.drain(..=at);
    let over = state.duels[duel].turn > taken.turn;
    state.round_seats[duel] = DuosSeat::of(duel, taken.player);
    state.round_turns[duel] = taken.turn;
    state.ended[duel] = over;
    state.end_applied[duel] = over;
    true
}

/// R1168001: queue the turns `duel` began; a repeated number means a reset (R676), dropping the queue.
fn record_begun(state: &mut DuosState, duel: usize, events: &[GameEvent]) {
    for event in events {
        let GameEvent::TurnStarted { player, turn, .. } = event else {
            continue;
        };
        let begun = &mut state.begun[duel];
        if begun.last().is_some_and(|last| last.turn >= *turn) {
            begun.clear();
        }
        begun.push(DuosBegunTurn {
            turn: *turn,
            player: *player,
        });
    }
}

/// B5: End turn reaches `duel` at the round's close; whether it did (a refusal or replay retries later).
fn end_round_turn(state: &mut DuosState, duel: usize, nonce: &str, events: &mut Vec<DuosEvent>) -> bool {
    let game = &state.duels[duel];
    let nonce = round_end_nonce(nonce, state.round, duel);
    if game.applied.iter().any(|applied| applied.nonce == nonce) {
        return false;
    }
    let action = Action::new(ActionBody::EndTurn, game.active, nonce);
    let result = reduce(game, &state.judged.hand(action));
    if result.error.is_some() {
        return false;
    }
    state.judged.take(&result.state);
    state.end_applied[duel] = true;
    state.duels[duel] = result.state;
    duel_changed(state, duel, &result.events);
    push_duel_events(events, duel, result.events);
    true
}

/// The wrapper's End-turn nonce: namespaced and unique, so a fold replays it.
fn round_end_nonce(nonce: &str, round: i32, duel: usize) -> String {
    format!("{DUOS_NONCE_PREFIX}end:r{round}:d{duel}:{nonce}")
}

/// What follows any change to `duel` (B7, B15, R1168001).
fn duel_changed(state: &mut DuosState, duel: usize, events: &[GameEvent]) {
    sync_pools(state, duel);
    record_begun(state, duel, events);
    if state.round == 0 {
        return;
    }
    if state.duels[duel].turn < state.round_turns[duel] {
        // R1168002: a reset (R676) restarted the turn count; no earlier turn counts.
        state.begun[duel].clear();
        state.round_turns[duel] = SETUP_TURN;
        state.ended[duel] = true;
        state.end_applied[duel] = true;
        return;
    }
    if state.end_applied[duel] || state.duels[duel].turn == state.round_turns[duel] {
        return;
    }
    if state.round_turns[duel] == SETUP_TURN {
        // A reset duel joins as its first turn begins.
        take_round_turn(state, duel);
        return;
    }
    // B7: an effect ended the turn (R456): its seat ended, End turn reached.
    state.ended[duel] = true;
    state.end_applied[duel] = true;
}

/// B15: copy each team's pool from duel `from` everywhere, a spent hero's health too (B13); a reset seat
/// (R676) is a Duos seat again (`duos_seat`, R82 off).
fn sync_pools(state: &mut DuosState, from: usize) {
    for &team in Team::ALL {
        let player = team.player();
        if let Some(life) = state.duels[from].players[player].duos {
            state.teams[team].pool = life.pool;
        }
        let pool = state.teams[team].pool;
        let rules = state.teams[team].rules;
        for (duel, game) in state.duels.iter_mut().enumerate() {
            let side = &mut game.players[player];
            match side.duos.as_mut() {
                Some(life) if duel != from => {
                    life.pool = pool;
                    if life.spent {
                        side.hero.health = pool;
                    }
                }
                Some(_) => {}
                None => duos_seat(side, &rules, pool),
            }
        }
    }
}

/// B16: end the game if over; whether it is.
fn judge(state: &mut DuosState, events: &mut Vec<DuosEvent>) -> bool {
    if state.result.is_some() {
        return true;
    }
    let Some(result) = result_now(state) else {
        return false;
    };
    end(state, events, result);
    true
}

/// B16: a team at 0 pool loses (both: draw); else a duel's ending ends the game (R2, R79, R679, R1168002).
/// Disagreeing endings draw.
fn result_now(state: &DuosState) -> Option<DuosResult> {
    let emptied: Vec<Team> = Team::ALL
        .iter()
        .copied()
        .filter(|team| state.teams[*team].pool <= 0)
        .collect();
    match emptied.as_slice() {
        [] => {}
        [loser] => return Some(won_by(loser.other(), DUOS_REASON_POOL_EMPTIED)),
        _ => return Some(drawn(DUOS_REASON_POOL_EMPTIED)),
    }
    let mut found: Option<DuosResult> = None;
    for game in &state.duels {
        let Some(ended) = game.result else {
            continue;
        };
        let reason = match ended.reason {
            GameOverReason::TurnCap => DUOS_REASON_TURN_CAP,
            GameOverReason::MatchCeiling => DUOS_REASON_CEILING,
            GameOverReason::Voided => DUOS_REASON_VOIDED,
            _ => DUOS_REASON_DUEL_RESULT,
        };
        let this = match ended.winner.player() {
            Some(player) => won_by(Team::of(player), reason),
            None => drawn(reason),
        };
        found = Some(match found {
            None => this,
            Some(first) if first.winner == this.winner => first,
            Some(first) => drawn(&first.reason),
        });
    }
    found
}

fn won_by(team: Team, reason: &str) -> DuosResult {
    DuosResult {
        outcome: DuosOutcome::Win,
        winner: Some(team),
        reason: reason.to_string(),
    }
}

fn drawn(reason: &str) -> DuosResult {
    DuosResult {
        outcome: DuosOutcome::Draw,
        winner: None,
        reason: reason.to_string(),
    }
}

fn end(state: &mut DuosState, events: &mut Vec<DuosEvent>, result: DuosResult) {
    events.push(DuosEvent::Ended {
        result: result.clone(),
    });
    state.result = Some(result);
}

fn push_duel_events(events: &mut Vec<DuosEvent>, duel: usize, from_duel: Vec<GameEvent>) {
    let duel = duel as u8;
    events.extend(from_duel.into_iter().map(|event| DuosEvent::Duel { duel, event }));
}
