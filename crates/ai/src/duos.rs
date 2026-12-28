//! Duos co-op for the practice AI (#936 S5, B26–B32): an AI seat of a `DuosState` (two 1v1 duels side by
//! side) plays its own duel with `decide_with_pool_loss` (B26, B27; R4188000), passing the cards
//! `duos_passes` names before its turn ends (B27). It never concedes, so never opens a concede offer.
//!
//! Knowledge (B29): `decide` and `duos_pool_loss` read a duel only through `redact` (R185, §13.6), and
//! `duos_passes` only the teammate's own side, so no opponent's hidden card reaches a decision.
//!
//! The gate (B32, `duos_gate_game`, `duos_gate_report`): the Easy AI team against a `DuosOpponent`
//! (#1760); a refused action, a fallback (#1385), a caught panic (#1429), in a search, the pool-loss or
//! the pass count, or a thrown error stopping a game (#7853), fails it. Pure and seeded (CLAUDE.md rule
//! 4): budgets count `reduce` calls, streams are seeded by game and seat. Each game keeps a row per AI-team
//! decision, its reason, action and search stats (`DuosDecisionRow`, R6382000), which decide nothing.

use std::cmp::Ordering;
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::IndexSet;
use jackioh_engine::config::{
    AI_DIFFICULTY, AI_END_TURN_PROBABILITY, DUOS_HUMAN_TEAM, Difficulty, duos_ai_team,
};
use jackioh_engine::duos::{
    DuosReplayInput, DuosState, duos_begin, duos_create, duos_fold, duos_hash, duos_legal_actions,
    duos_reduce, duos_seats_to_act, passed_card,
};
use jackioh_engine::subsystems::{self, AI_SKIPPED_ACTIONS, recorded_duos};
use jackioh_engine::wire::{
    DUOS_SEATS, DuosAction, DuosActionBody, DuosCreateOptions, DuosDecks, DuosHandicaps, DuosOutcome,
    DuosSeat, PerTeam, Team,
};
use jackioh_engine::{
    Action, ActionBody, ActionType, CardInstance, CostOptions, GameState, OffFieldZone, PlayerId, Rng, Zone,
    can_pay, effective_cost, has_infinite_mana, legal_actions, mana_per_turn_of, natural_mana_on, needs_zone,
    open_zones, reduce_unpiloted, refresh_mana_with_bonus, room_in, row_for_card,
};
use serde::{Deserialize, Serialize};

use crate::baselines::greedy_action;
use crate::config::{
    AI_EVAL, AI_SEARCH, DUOS_GATE_BUDGET, DUOS_GATE_GREEDY_WIN_FLOOR, DUOS_GATE_MAX_DECISION_ROWS,
    DUOS_GATE_WIN_FLOOR, DUOS_PASS_MARGIN_PER_COST, DUOS_PASS_MAX_FOLLOWUPS, DUOS_PASS_MIN_GAIN,
    DUOS_PASS_PROBE_SEED,
};
use crate::decide::decide_with_pool_loss;
use crate::deck::{AiDeckOptions, build_ai_deck};
use crate::determinize::{DeterminizeOptions, determinize};
use crate::evaluate::{NextSwing, evaluate, face_threat, hand_card_value};
use crate::match_::{fallback_order, keep_row_past_cap};
use crate::observe::redact;
use crate::types::{AiOptions, Decision, DecisionReason, SearchBudget, SearchStats};

/// B32: the gate's frozen seed series. Game n of a run is `${series}:${n}`; its decks are dealt from
/// `${seed}:deck:${seat}` and each seat's controller draws from `${seed}:ctl:${seat}`.
pub const DUOS_GATE_SERIES: &str = "duos-gate:v1";

/// A gate game's action cap before it is scored unfinished: two duels at a 1v1 game's ceiling
/// (`match_.rs`'s AI_MATCH).
const DUOS_GATE_MAX_ACTIONS: usize = 6000;

// The AI seat

/// An AI seat's next action: `decide_with_pool_loss`'s (R4188000), or a pass `duos_passes` names before its
/// turn's end (B26, B27); None when it owes nothing. Deterministic (B31) on `options.rng`.
pub fn duos_decide(state: &DuosState, seat: DuosSeat, options: &mut AiOptions) -> Option<DuosActionBody> {
    duos_decision(state, seat, options).map(|decision| decision.body)
}

/// `duos_decide`'s action and where it came from (#1385).
#[derive(Clone, Debug, PartialEq)]
pub struct DuosDecision {
    pub body: DuosActionBody,
    /// The wrapper's `fallback` picked the action or `decide` fell back (B31); any fails the gate (§13.7).
    pub fallback: bool,
    /// Panics `decide`'s search caught (#1429), 0 when the wrapper decided alone; any fails the gate (§13.7).
    pub sim_panics: usize,
    /// The first one's message (`Decision::first_sim_panic`).
    pub first_sim_panic: Option<String>,
    /// The message of a panic caught while counting the pool loss (`duos_pool_loss`, R4188000), which then
    /// counted 0; None when it ran calm, or for a stand-in decider's own move. Any fails the gate (§13.7).
    pub pool_panic: Option<String>,
    /// Likewise the first panic caught while counting the passes (`duos_passes`, B28): it then named none, or
    /// those its skip or R1127000's cost order left.
    pub pass_panic: Option<String>,
    /// What `decide_with_pool_loss` answered (R6382000), kept when the wrapper sent something else (a `Pass`
    /// before its `endTurn`, or its own fallback when decide's kind was not offered); None when it answered
    /// nothing, or for a stand-in decider's own move.
    pub decision: Option<Decision>,
}

/// What `seat` may send while the game is on: `None` once it is over, or when the concede is all it has.
fn offered(state: &DuosState, seat: DuosSeat) -> Option<Vec<DuosActionBody>> {
    let legal = duos_legal_actions(state, seat);
    let nothing = legal.iter().all(|body| matches!(body, DuosActionBody::Concede));
    (state.result.is_none() && !nothing).then_some(legal)
}

/// `duos_decide` with whether its action came off a fallback path (#1385).
pub fn duos_decision(state: &DuosState, seat: DuosSeat, options: &mut AiOptions) -> Option<DuosDecision> {
    let legal = offered(state, seat)?;
    let duel = state.duels.get(seat.duel())?;
    // `decide` already tried its action on the true duel (decide.rs `submitted`) and the wrapper refuses by
    // kind, so an offered kind is sent as decided, whatever order its ids are listed in.
    let (pool_loss, pool_panic) = pool_loss_checked(state, seat);
    let decided = decide_with_pool_loss(duel, seat.player(), options, pool_loss);
    let sim_panics = decided.as_ref().map_or(0, |decision| decision.stats.sim_panics);
    let first_sim_panic = decided
        .as_ref()
        .and_then(|decision| decision.first_sim_panic.clone());
    let mut pass_panic = None;
    let chosen = match decided
        .as_ref()
        .map(|decision| (&decision.action, decision.reason))
    {
        Some((ActionBody::EndTurn, reason)) if offers(&legal, ActionType::EndTurn) => Some((
            pass_or_end(state, seat, &legal, &mut pass_panic),
            reason == DecisionReason::Fallback,
        )),
        Some((action, reason)) if offers(&legal, action.action_type()) => Some((
            DuosActionBody::Duel { body: action.clone() },
            reason == DecisionReason::Fallback,
        )),
        _ => fallback(state, seat, &legal, &mut pass_panic).map(|body| (body, true)),
    };
    chosen.map(|(body, fell_back)| DuosDecision {
        body,
        fallback: fell_back,
        sim_panics,
        first_sim_panic,
        pool_panic,
        pass_panic,
        decision: decided,
    })
}

/// R4188000: what the teammate's duel is about to take off the pool next round: the face damage its enemy
/// board could deal (`face_threat` on it redacted for the teammate, R185, §13.6) less the teammate's HP
/// while not spent, in [0, pool]; 0 off the teammate's turn, with an extra turn owed (R846), or on a panic
/// (`duos_decision` keeps that panic's message, B32, #1429).
pub fn duos_pool_loss(state: &DuosState, seat: DuosSeat) -> i32 {
    pool_loss_checked(state, seat).0
}

/// `duos_pool_loss` and the message of the panic its count caught, if any (then the loss is 0).
fn pool_loss_checked(state: &DuosState, seat: DuosSeat) -> (i32, Option<String>) {
    // `redact` runs on the true duel, as in `duos_passes`.
    caught_pool_loss(|| pool_loss_of(state, seat))
}

/// `compute`'s answer and None, or 0 and the message of the panic it raised (B32, #1429).
fn caught_pool_loss(compute: impl FnOnce() -> i32) -> (i32, Option<String>) {
    match catch_unwind(AssertUnwindSafe(compute)) {
        Ok(loss) => (loss, None),
        Err(payload) => (0, Some(crate::simulate::panic_message(payload.as_ref()))),
    }
}

fn pool_loss_of(state: &DuosState, seat: DuosSeat) -> i32 {
    let mate = seat.teammate();
    let Some(mate_duel) = state.duels.get(mate.duel()) else {
        return 0;
    };
    let player = mate.player();
    let side = &mate_duel.players[player];
    if mate_duel.active != player || side.extra_turns.unwrap_or(0) > 0 {
        return 0;
    }
    let Some(life) = side.duos else {
        return 0;
    };
    let threat = face_threat(&redact(mate_duel, player), player.opponent());
    // §13.4: a spent seat's `health` reads the pool.
    let own = if life.spent { 0 } else { side.hero.health };
    (threat - own).max(0).min(life.pool)
}

fn offers(legal: &[DuosActionBody], kind: ActionType) -> bool {
    legal
        .iter()
        .any(|body| matches!(body, DuosActionBody::Duel { body: inner } if inner.action_type() == kind))
}

/// B27: the first of `duos_passes`' cards the wrapper offers a `Pass` for, else the turn's end; a panic
/// their count caught goes in `panicked` (B32).
fn pass_or_end(
    state: &DuosState,
    seat: DuosSeat,
    legal: &[DuosActionBody],
    panicked: &mut Option<String>,
) -> DuosActionBody {
    let (passes, panic) = passes_checked(state, seat);
    *panicked = panic;
    passes
        .into_iter()
        .find(|id| {
            legal
                .iter()
                .any(|body| matches!(body, DuosActionBody::Pass { instance_id } if instance_id == id))
        })
        .map(|instance_id| DuosActionBody::Pass { instance_id })
        .unwrap_or(DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        })
}

/// When `decide` answered nothing offered: `duel_fallback`, passes before the turn's end; None (only
/// passes and the concede left) while it waits on another seat's prompt.
fn fallback(
    state: &DuosState,
    seat: DuosSeat,
    legal: &[DuosActionBody],
    panicked: &mut Option<String>,
) -> Option<DuosActionBody> {
    if offers(legal, ActionType::EndTurn) {
        return Some(pass_or_end(state, seat, legal, panicked));
    }
    duel_fallback(legal)
}

/// The duel fallback, no passes: the first offered duel action in `fallback_order`.
fn duel_fallback(legal: &[DuosActionBody]) -> Option<DuosActionBody> {
    let duel_actions = legal.iter().filter_map(|body| match body {
        DuosActionBody::Duel { body } => Some(body),
        _ => None,
    });
    fallback_order(duel_actions)
        .first()
        .map(|action| DuosActionBody::Duel {
            body: ActionBody::clone(action),
        })
}

// Passing

/// The hand cards `seat` should pass as its turn ends, best first (B28): those its teammate can play this
/// turn (`can_pay`, R3548004), ranked by its best follow-up (R1127000) and worth passing (R1723000,
/// R2827000), then, at `pass_cost` 0, those it can afford next turn and the seat cannot.
pub fn duos_passes(state: &DuosState, seat: DuosSeat) -> Vec<String> {
    passes_checked(state, seat).0
}

/// `duos_passes` and the message of the first panic its count caught, if any: one that escaped (then it
/// names none), a follow-up's skipped step or a ranking's (R1127000).
fn passes_checked(state: &DuosState, seat: DuosSeat) -> (Vec<String>, Option<String>) {
    // `redact` and `determinize` run on the true duel, as in `decide`.
    let mut skipped = None;
    let (passes, raised) = caught_passes(|| passes_of(state, seat, &mut skipped));
    (passes, skipped.or(raised))
}

/// `compute`'s answer and None, or no pass and the message of the panic it raised (B32, #1429).
fn caught_passes(compute: impl FnOnce() -> Vec<String>) -> (Vec<String>, Option<String>) {
    match catch_unwind(AssertUnwindSafe(compute)) {
        Ok(passes) => (passes, None),
        Err(payload) => (Vec::new(), Some(crate::simulate::panic_message(payload.as_ref()))),
    }
}

fn passes_of(state: &DuosState, seat: DuosSeat, panicked: &mut Option<String>) -> Vec<String> {
    if state.result.is_some() || !open_round_seat(state, seat) {
        return Vec::new();
    }
    let mate = seat.teammate();
    let (Some(duel), Some(mate_duel)) = (state.duels.get(seat.duel()), state.duels.get(mate.duel())) else {
        return Vec::new();
    };
    let rules = state.teams[seat.team()].rules;
    let player = seat.player();

    // B19, B28: the passes left this round, the teammate's free hand slots and what the seat's mana
    // pays for, whichever is fewest.
    let made = state.passes.get(seat.duel()).copied().unwrap_or(0);
    let free_slots = room_in(mate_duel, mate.player(), OffFieldZone::Hand);
    let paid_for = if rules.pass_cost > 0 {
        duel.players[player].mana.current / rules.pass_cost
    } else {
        i32::MAX
    };
    let room = (rules.pass_cap - made).min(free_slots).min(paid_for);
    let Ok(room) = usize::try_from(room) else {
        return Vec::new();
    };
    if room == 0 {
        return Vec::new();
    }

    let probe = own_probe(duel, player);
    let playable: IndexSet<String> = legal_actions(&probe, player)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { instance_id, .. } => Some(instance_id),
            _ => None,
        })
        .collect();
    let mate_probe = mate_probe(mate_duel, mate.player());
    let mate_acts = open_round_seat(state, mate);
    let mate_next = next_turn_mana(mate_duel, mate.player());
    let own_next = next_turn_mana(&probe, player);

    // R6148000: infinite mana acting now pays next turn too; a Dormant giver's doesn't (R3548004).
    let mate_free = has_infinite_mana(mate_duel, mate.player());
    let own_free = has_infinite_mana(&probe, player);

    // (the teammate's price, hand index, id)
    let mut now: Vec<(i32, usize, String)> = Vec::new();
    let mut later: Vec<(i32, usize, String)> = Vec::new();
    for (index, card) in probe.players[player].hand.iter().enumerate() {
        let cost = own_cost(&probe, card);
        let (receiving, given) = received(&probe, card, &mate_probe, mate.player());
        let mate_cost = own_cost(&receiving, &given);
        if mate_acts
            && can_pay(mate_duel, mate.player(), mate_cost)
            && (has_zone_for(&probe, card, mate_duel, mate.player())
                || mate_can_play(&receiving, &given, mate.player()))
        {
            now.push((mate_cost, index, card.id.clone()));
        } else if rules.pass_cost == 0
            && (mate_cost <= mate_next || mate_free)
            && cost > own_next
            && !own_free
        {
            later.push((mate_cost, index, card.id.clone()));
        }
    }
    let ranking_panic = rank_now(
        &mut now,
        &probe,
        player,
        &playable,
        &mate_probe,
        mate.player(),
        rules.pass_cost,
    );
    keep_first(panicked, ranking_panic);
    best_first(&mut later);
    now.into_iter()
        .chain(later)
        .take(room)
        .map(|(_, _, id)| id)
        .collect()
}

/// B4, B19: the seat is its duel's round seat and has not ended its turn this round.
fn open_round_seat(state: &DuosState, seat: DuosSeat) -> bool {
    state.round > 0
        && state.round_seats.get(seat.duel()) == Some(&seat)
        && state.ended.get(seat.duel()) == Some(&false)
}

/// The seat's own duel as `decide`'s step 4 sees it: no hidden card in reach, no caller's stream touched.
fn own_probe(duel: &GameState, player: PlayerId) -> GameState {
    probe_on(duel, player, AI_SEARCH.probe_seed)
}

fn probe_on(duel: &GameState, player: PlayerId, seed: &str) -> GameState {
    determinize(
        &redact(duel, player),
        player,
        &mut Rng::new(seed, 0),
        DeterminizeOptions::default(),
    )
}

/// A card's own price (R65, R396), as a card out of hand: no discount or aura reaches it, so a pass keeps
/// it (B20). A cost hook reads the duel given, hence the teammate's probe for its price.
fn own_cost(duel: &GameState, card: &CardInstance) -> i32 {
    let mut off_hand = card.clone();
    off_hand.zone = Zone::Library { player: card.owner };
    effective_cost(duel, &off_hand, CostOptions::default())
}

/// B28, the cheap check: a Spell, or an open zone of the card's row on the teammate's side
/// (`mate_can_play` finds the other landings).
fn has_zone_for(card_state: &GameState, card: &CardInstance, mate_duel: &GameState, mate: PlayerId) -> bool {
    if !needs_zone(card_state, card) {
        return true;
    }
    let row = row_for_card(card_state, card);
    !open_zones(mate_duel, mate, row).is_empty()
}

/// B28: the teammate can play the passed card on its probe (`received`): landings an open zone misses, by
/// Stack (§6.2), Flying (R1081000), Equip (R1086), a stack base (R1281) or its own Tribute (R391).
fn mate_can_play(receiving: &GameState, given: &CardInstance, mate: PlayerId) -> bool {
    legal_actions(receiving, mate)
        .iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == given.id))
}

/// What `player`'s next refresh gives (§2.3, R181) as its turn start would (`turn.rs`), riders, natural
/// mana, "+N mana per turn" (R4440052) and a credit line (R1224) included.
fn next_turn_mana(duel: &GameState, player: PlayerId) -> i32 {
    let mut next = duel.players[player].clone();
    next.turns_started += 1;
    refresh_mana_with_bonus(&mut next, natural_mana_on(duel), mana_per_turn_of(duel, player));
    next.mana.current
}

/// Costliest first, then in hand order.
fn best_first(cards: &mut [(i32, usize, String)]) {
    cards.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
}

/// R1127000: the cards the teammate can play now, best follow-up first, ties costliest then by hand order,
/// kept only when worth passing (R1723000, R2827000). A scoring panic keeps them all in cost order.
/// Returns the first panic its scoring skipped or caught (#1429).
fn rank_now(
    now: &mut Vec<(i32, usize, String)>,
    own_probe: &GameState,
    seat_player: PlayerId,
    playable: &IndexSet<String>,
    mate_probe: &GameState,
    mate: PlayerId,
    pass_cost: i32,
) -> Option<String> {
    if now.is_empty() {
        return None;
    }
    let mut skipped = None;
    let raised = ranked(now, |now| {
        let baseline = mate_baseline(mate_probe, mate, &mut skipped);
        now.iter()
            .map(|(cost, index, id)| {
                let score = pass_score(own_probe, seat_player, id, mate_probe, mate, &mut skipped);
                let own_gain = playable
                    .contains(id)
                    .then(|| own_use_gain(own_probe, seat_player, id, &mut skipped));
                let gain = own_probe.players[seat_player]
                    .hand
                    .iter()
                    .find(|card| card.id == *id)
                    .map_or(f64::NEG_INFINITY, |passed| {
                        let (gain, panic) =
                            pass_gain(own_probe, passed, score, &baseline, mate, pass_cost, own_gain);
                        keep_first(&mut skipped, panic);
                        gain
                    });
                (score, gain, *cost, *index, id.clone())
            })
            .collect()
    });
    skipped.or(raised)
}

/// `rank_now`'s order of `score`'s rows (score, gain, cost, index, id) for `now`; on a panic, `now` in cost
/// order and the panic's message.
fn ranked(
    now: &mut Vec<(i32, usize, String)>,
    score: impl FnOnce(&[(i32, usize, String)]) -> Vec<(f64, f64, i32, usize, String)>,
) -> Option<String> {
    let mut scored = match catch_unwind(AssertUnwindSafe(|| score(now))) {
        Ok(scored) => scored,
        Err(payload) => {
            best_first(now);
            return Some(crate::simulate::panic_message(payload.as_ref()));
        }
    };
    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(Ordering::Equal)
            .then(b.2.cmp(&a.2))
            .then(a.3.cmp(&b.3))
    });
    *now = scored
        .into_iter()
        .filter(|(_, gain, ..)| *gain > 0.0)
        .map(|(_, _, cost, index, id)| (cost, index, id))
        .collect();
    None
}

/// Puts `message` in `sink` unless it already holds an earlier one.
fn keep_first(sink: &mut Option<String>, message: Option<String>) {
    if sink.is_none() {
        *sink = message;
    }
}

/// R1127000: the teammate's best follow-up with the passed card added (`received`): the best `evaluate`
/// over at most `DUOS_PASS_MAX_FOLLOWUPS` `Play`s, the card's own first, then the teammate's best-valued
/// cards' (R4932000), else the probe's own. Refused or panicking steps are skipped, a panic kept in
/// `panicked`; no hidden card or caller stream is read.
fn pass_score(
    own_probe: &GameState,
    seat_player: PlayerId,
    card_id: &str,
    mate_probe: &GameState,
    mate: PlayerId,
    panicked: &mut Option<String>,
) -> f64 {
    let Some(passed) = own_probe.players[seat_player]
        .hand
        .iter()
        .find(|card| card.id == card_id)
    else {
        return f64::NEG_INFINITY;
    };
    let (receiving, given) = received(own_probe, passed, mate_probe, mate);
    // The card sits at the hand's end, so a plain prefix would cut its plays off behind a full hand's.
    let mut own_plays = Vec::new();
    let mut other_plays = Vec::new();
    for action in legal_actions(&receiving, mate) {
        match &action {
            ActionBody::Play { instance_id, .. } if *instance_id == given.id => {
                own_plays.push(action);
            }
            ActionBody::Play { .. } => other_plays.push(action),
            _ => {}
        }
    }
    let room = DUOS_PASS_MAX_FOLLOWUPS.saturating_sub(own_plays.len());
    let plays = own_plays
        .into_iter()
        .chain(best_valued_plays(&receiving, mate, other_plays, room))
        .take(DUOS_PASS_MAX_FOLLOWUPS);
    best_step(&receiving, mate, PASS_SCORE_NONCE, plays, panicked)
        .map(|(value, _)| value)
        .unwrap_or_else(|| evaluate(&receiving, mate, NextSwing::Enemy, &AI_EVAL))
}

/// R4932000: `plays` cut to at most `limit`: as listed when within it, else each card's first play, the
/// cards `mate`'s hand values most first, ties in list order, an off-hand card (a graveyard play, R454)
/// last. The hand is read as it stands (R1143), with no engine step.
fn best_valued_plays(
    state: &GameState,
    mate: PlayerId,
    plays: Vec<ActionBody>,
    limit: usize,
) -> Vec<ActionBody> {
    if plays.len() <= limit {
        return plays;
    }
    let hand = &state.players[mate].hand;
    let worth = |id: &str| {
        hand.iter()
            .find(|card| card.id == id)
            .map_or(f64::NEG_INFINITY, |card| hand_card_value(state, card, &AI_EVAL))
    };
    let mut cards: IndexSet<String> = IndexSet::new();
    let mut firsts: Vec<(f64, ActionBody)> = plays
        .into_iter()
        .filter_map(|action| {
            let ActionBody::Play { instance_id, .. } = &action else {
                return None;
            };
            if !cards.insert(instance_id.clone()) {
                return None;
            }
            let value = worth(instance_id);
            Some((value, action))
        })
        .collect();
    // A stable sort: equal values keep list order.
    firsts.sort_by(|a, b| b.0.total_cmp(&a.0));
    firsts.into_iter().take(limit).map(|(_, action)| action).collect()
}

/// `best_step`'s nonce tags (`<tag>:<n>`): the scoring's and, after the teammate's best play, the passed
/// card's (R1723000). The engine answers a nonce its state holds with the state unchanged and no error
/// (§10.2), so a step on a state another step left needs its own tag (#4795).
const PASS_SCORE_NONCE: &str = "duos-pass-score";
const PASS_AFTER_NONCE: &str = "duos-pass-after";

/// The best `evaluate` for `mate` over `plays`, one engine step each on `from` under `tag`, and its state;
/// None when none applies. Refused or panicking steps are skipped (R1127000), as is one that changed
/// nothing (#4795); a skipped panic is kept in `panicked` (#1429).
fn best_step(
    from: &GameState,
    mate: PlayerId,
    tag: &str,
    plays: impl IntoIterator<Item = ActionBody>,
    panicked: &mut Option<String>,
) -> Option<(f64, GameState)> {
    let mut best: Option<(f64, GameState)> = None;
    for (at, body) in plays.into_iter().enumerate() {
        let applied = catch_unwind(AssertUnwindSafe(|| {
            reduce_unpiloted(from, &Action::new(body, mate, format!("{tag}:{at}")))
        }));
        let applied = match applied {
            Ok(applied) => applied,
            Err(payload) => {
                keep_first(panicked, Some(crate::simulate::panic_message(payload.as_ref())));
                continue;
            }
        };
        if applied.error.is_some() || applied.state == *from {
            continue;
        }
        let value = evaluate(&applied.state, mate, NextSwing::Enemy, &AI_EVAL);
        if best.as_ref().is_none_or(|(held, _)| value > *held) {
            best = Some((value, applied.state));
        }
    }
    best
}

/// R2827000: what the seat's best use of the passed card gains it: the best `evaluate` over at most
/// `DUOS_PASS_MAX_FOLLOWUPS` of its `Play`s on its own probe less the probe's (card in hand), 0 when none
/// applies; within its own duel (duels' scores do not compare) and that card's plays only.
fn own_use_gain(
    own_probe: &GameState,
    seat_player: PlayerId,
    card_id: &str,
    panicked: &mut Option<String>,
) -> f64 {
    let plays: Vec<ActionBody> = legal_actions(own_probe, seat_player)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card_id))
        .take(DUOS_PASS_MAX_FOLLOWUPS)
        .collect();
    best_step(own_probe, seat_player, PASS_SCORE_NONCE, plays, panicked).map_or(0.0, |(value, _)| {
        value - evaluate(own_probe, seat_player, NextSwing::Enemy, &AI_EVAL)
    })
}

/// R1723000: the teammate's best follow-up with no pass: the best `evaluate` over the first `Play` of at
/// most `DUOS_PASS_MAX_FOLLOWUPS` best-valued hand cards (R4932000), with its state; else the probe's.
fn mate_baseline(mate_probe: &GameState, mate: PlayerId, panicked: &mut Option<String>) -> (f64, GameState) {
    let mut cards: IndexSet<String> = IndexSet::new();
    let firsts: Vec<ActionBody> = legal_actions(mate_probe, mate)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if cards.insert(instance_id.clone())))
        .collect();
    let plays = best_valued_plays(mate_probe, mate, firsts, DUOS_PASS_MAX_FOLLOWUPS);
    best_step(mate_probe, mate, PASS_SCORE_NONCE, plays, panicked).unwrap_or_else(|| {
        (
            evaluate(mate_probe, mate, NextSwing::Enemy, &AI_EVAL),
            mate_probe.clone(),
        )
    })
}

/// R1723000: the team's gain from passing the card, in `evaluate`'s points: the teammate's best follow-up
/// with it (R1127000) or, if higher, its best play after `mate_baseline`'s, less the baseline, its worth
/// in the seat's hand, `DUOS_PASS_MARGIN_PER_COST` per crystal of pass cost and `DUOS_PASS_MIN_GAIN`.
/// R2827000: a card the seat can play too takes the lower of that and its excess over `own_gain`. With it
/// the first panic its step skipped.
fn pass_gain(
    own_probe: &GameState,
    passed: &CardInstance,
    score: f64,
    baseline: &(f64, GameState),
    mate: PlayerId,
    pass_cost: i32,
    own_gain: Option<f64>,
) -> (f64, Option<String>) {
    let (baseline_value, after_baseline) = baseline;
    let (receiving, given) = received(own_probe, passed, after_baseline, mate);
    let card_plays: Vec<ActionBody> = legal_actions(&receiving, mate)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == given.id))
        .take(DUOS_PASS_MAX_FOLLOWUPS)
        .collect();
    let mut panicked = None;
    let after = best_step(&receiving, mate, PASS_AFTER_NONCE, card_plays, &mut panicked)
        .map_or(f64::NEG_INFINITY, |(value, _)| value);
    let keep = hand_card_value(own_probe, passed, &AI_EVAL);
    let price = DUOS_PASS_MARGIN_PER_COST * f64::from(pass_cost);
    let gain = score.max(after) - baseline_value - keep - price - DUOS_PASS_MIN_GAIN;
    (own_gain.map_or(gain, |own| gain.min(gain - own)), panicked)
}

/// The teammate's duel as the seat may read it (`probe_on` its seat, `DUOS_PASS_PROBE_SEED`): its hand and
/// face-down cards (the team's, B29), no hidden opponent card.
fn mate_probe(mate_duel: &GameState, mate: PlayerId) -> GameState {
    probe_on(mate_duel, mate, DUOS_PASS_PROBE_SEED)
}

/// `card` passed into a copy of the teammate's probe as B20 moves it, and the card there: `passed_card`'s
/// (R1168000), with its match-made definitions and the duel's next instance id (both duels number from the
/// same start).
fn received(
    own_probe: &GameState,
    card: &CardInstance,
    mate_probe: &GameState,
    mate: PlayerId,
) -> (GameState, CardInstance) {
    let mut receiving = mate_probe.clone();
    carry_match_defs(own_probe, &mut receiving, &card.def_id);
    let kept = jackioh_engine::recursion_log::kept(own_probe);
    let given = passed_card(kept, card.clone(), format!("c{}", receiving.next_id), mate);
    receiving.next_id += 1;
    receiving.players[mate].hand.push(given.clone());
    (receiving, given)
}

/// B20's carry: a card whose definition lives only in the seat's duel (fused or crafted, R77, R102) takes
/// it, with every match-made definition it is made of.
fn carry_match_defs(from: &GameState, to: &mut GameState, def_id: &str) {
    let mut queue: Vec<String> = vec![def_id.to_string()];
    while let Some(id) = queue.pop() {
        let Some(def) = from.transient_defs.get(&id) else {
            continue;
        };
        queue.extend(subsystems::fused_ingredients(from, &id).unwrap_or_default());
        to.transient_defs.entry(id).or_insert_with(|| def.clone());
    }
}

// The random policy and the gate

/// §10.7's random policy for a Duos seat, the concede and `AI_SKIPPED_ACTIONS` left out: the turn's end
/// alone or with AI_END_TURN_PROBABILITY, else a uniform pick, passes included; no draw without a choice.
pub fn duos_random_action(state: &DuosState, seat: DuosSeat, rng: &mut Rng) -> Option<DuosActionBody> {
    let mut end_turn: Option<DuosActionBody> = None;
    let mut others: Vec<DuosActionBody> = Vec::new();
    for body in duos_legal_actions(state, seat) {
        match &body {
            DuosActionBody::Concede => {}
            DuosActionBody::Duel { body: duel } if AI_SKIPPED_ACTIONS.contains(&duel.action_type()) => {}
            DuosActionBody::Duel {
                body: ActionBody::EndTurn,
            } => end_turn = Some(body),
            _ => others.push(body),
        }
    }
    if others.is_empty() {
        return end_turn;
    }
    if end_turn.is_some() && rng.chance(AI_END_TURN_PROBABILITY) {
        return end_turn;
    }
    let at = rng.int(others.len() as i32);
    usize::try_from(at).ok().and_then(|at| others.into_iter().nth(at))
}

/// B32's second opponent (#1760): the 1v1 gates' greedy baseline (`greedy_action`) on the seat's duel,
/// else `duel_fallback`'s, reading through its `redact` (R185). It never passes: a yardstick sharing
/// `duos_passes` would move with the AI it measures.
pub fn duos_greedy_action(state: &DuosState, seat: DuosSeat, rng: &mut Rng) -> Option<DuosActionBody> {
    let legal = offered(state, seat)?;
    let duel = state.duels.get(seat.duel())?;
    match greedy_action(duel, seat.player(), rng) {
        Some(action) if offers(&legal, action.action_type()) => Some(DuosActionBody::Duel { body: action }),
        _ => duel_fallback(&legal),
    }
}

/// B32: the team the Easy AI team plays in a gate game (#1760).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum DuosOpponent {
    /// Every seat on §10.7's random policy (`duos_random_action`).
    #[default]
    Random,
    /// Every seat on the one-ply greedy baseline (`duos_greedy_action`).
    Greedy,
}

impl DuosOpponent {
    /// The gate's matchups, in the order it plays them.
    pub const ALL: [DuosOpponent; 2] = [DuosOpponent::Random, DuosOpponent::Greedy];

    /// The share of its games the AI team must win against this team.
    pub fn win_floor(self) -> f64 {
        match self {
            DuosOpponent::Random => DUOS_GATE_WIN_FLOOR,
            DuosOpponent::Greedy => DUOS_GATE_GREEDY_WIN_FLOOR,
        }
    }

    /// Game n's seed (against random, the seeds B32 always played).
    pub fn seed(self, series: &str, n: usize) -> String {
        match self {
            DuosOpponent::Random => format!("{series}:{n}"),
            DuosOpponent::Greedy => format!("{series}:greedy:{n}"),
        }
    }

    fn action(self, state: &DuosState, seat: DuosSeat, rng: &mut Rng) -> Option<DuosActionBody> {
        match self {
            DuosOpponent::Random => duos_random_action(state, seat, rng),
            DuosOpponent::Greedy => duos_greedy_action(state, seat, rng),
        }
    }
}

impl std::fmt::Display for DuosOpponent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DuosOpponent::Random => "random",
            DuosOpponent::Greedy => "greedy",
        })
    }
}

/// Gate: the Easy AI team against one opponent team (B32). `draws` counts for nothing; any `rejected`,
/// `fallbacks`, `sim_panics`, `pool_panics`, `pass_panics`, `replay_errors` or `thrown` fails the gate.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuosGateReport {
    /// The team the AI team played (#1760).
    pub opponent: DuosOpponent,
    pub games: usize,
    pub wins: usize,
    pub draws: usize,
    /// `DuosGateGame::rejected`, summed (either team).
    pub rejected: usize,
    /// `DuosGateGame::fallbacks`, summed.
    pub fallbacks: usize,
    /// `DuosGateGame::sim_panics`, summed.
    pub sim_panics: usize,
    /// `DuosGateGame::pool_panics`, summed.
    #[serde(default)]
    pub pool_panics: usize,
    /// `DuosGateGame::pass_panics`, summed.
    #[serde(default)]
    pub pass_panics: usize,
    /// `DuosGateGame::replay_errors`, summed.
    pub replay_errors: usize,
    /// The games with a `DuosGateGame::first_thrown` (#7853).
    #[serde(default)]
    pub thrown: usize,
}

impl DuosGateReport {
    pub fn rate(&self) -> f64 {
        if self.games == 0 {
            0.0
        } else {
            self.wins as f64 / self.games as f64
        }
    }

    /// B32: at least one game, the opponent's `win_floor` won, and no action refused on either team (an AI
    /// bug or a gap between `duos_legal_actions` and `duos_reduce`), fallen back (#1385) or panicked
    /// (#1429), in a search, the pool-loss or the pass count, no game stopped by a thrown error (#7853), as
    /// in the 1v1 gates (B31), and every game folding from its own action log to its live end state
    /// (`DuosGateGame::replay_errors`, as the 1v1 gate's `replay_errors`).
    pub fn passes(&self) -> bool {
        self.games > 0
            && self.rejected == 0
            && self.fallbacks == 0
            && self.sim_panics == 0
            && self.pool_panics == 0
            && self.pass_panics == 0
            && self.replay_errors == 0
            && self.thrown == 0
            && self.wins as f64 >= self.opponent.win_floor() * self.games as f64
    }
}

/// The first panic an AI seat caught in a gate game (#1429), in its search (`DuosGateGame::first_sim_panic`)
/// its pool-loss count (`DuosGateGame::first_pool_panic`) or its pass count (`first_pass_panic`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosSimPanic {
    pub seat: DuosSeat,
    pub message: String,
}

/// What stopped a gate game (#7853), as 1v1's `ThrownError`: a seat's choice or `duos_reduce` panicking, no
/// seat sending anything while it is live, or a refused action no replacement survives.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosThrownError {
    pub seat: DuosSeat,
    pub message: String,
}

/// R6382000: one AI-team decision of a gate game, for tuning; no count or verdict reads it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosDecisionRow {
    /// The game's action number it was sent at (its nonce is `g{at}`).
    pub at: usize,
    pub seat: DuosSeat,
    /// What the seat sent (`DuosDecision::body`), refused or not.
    pub body: DuosActionBody,
    /// The 1v1 decision's action (`Decision::action`); None when it answered nothing.
    pub action: Option<ActionBody>,
    /// Its reason (`Decision::reason`).
    pub reason: Option<DecisionReason>,
    /// Its search's stats (`Decision::stats`).
    pub stats: Option<SearchStats>,
    /// `DuosDecision::fallback`.
    pub fallback: bool,
    /// `DuosDecision::sim_panics`.
    pub sim_panics: usize,
    /// Whether the decision's pool-loss count panicked (`DuosDecision::pool_panic` is some); a line recorded
    /// before the field reads false.
    #[serde(default)]
    pub pool_panic: bool,
    /// Likewise whether its pass count panicked (`DuosDecision::pass_panic`).
    #[serde(default)]
    pub pass_panic: bool,
}

/// One gate game, as `duos_gate_game` played it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosGateGame {
    pub seed: String,
    /// The team the AI played (`duos_gate_subject`).
    pub subject: Team,
    /// The team the AI played against (#1760).
    pub opponent: DuosOpponent,
    pub won: bool,
    pub drawn: bool,
    /// The result's reason ("poolEmptied", "turnCap", …); None when the game reached
    /// DUOS_GATE_MAX_ACTIONS or a thrown error stopped it.
    pub reason: Option<String>,
    pub actions: usize,
    /// Actions `duos_reduce` refused, each replaced by the random policy's.
    pub rejected: usize,
    /// Of `rejected`, the actions the AI team sent; the rest were the opponent team's.
    pub ai_rejected: usize,
    /// AI actions off a fallback path (`DuosDecision::fallback`), sent as chosen; any fails the gate (#1385).
    pub fallbacks: usize,
    /// Panics the AI team's searches caught (`DuosDecision::sim_panics`); any fails the gate (#1429).
    pub sim_panics: usize,
    /// The first of them, by seat; None when there is none.
    pub first_sim_panic: Option<DuosSimPanic>,
    /// Panics the AI team's pool-loss counts caught (`DuosDecision::pool_panic`), each counted as 0; any
    /// fails the gate (#1429).
    #[serde(default)]
    pub pool_panics: usize,
    /// The first of them, by seat; None when there is none.
    #[serde(default)]
    pub first_pool_panic: Option<DuosSimPanic>,
    /// Panics the AI team's pass counts caught (`DuosDecision::pass_panic`), one per decision; any fails
    /// the gate (#1429).
    #[serde(default)]
    pub pass_panics: usize,
    /// The first of them, by seat; None when there is none.
    #[serde(default)]
    pub first_pass_panic: Option<DuosSimPanic>,
    /// R6382000: the AI team's decisions in order, the first `DUOS_GATE_MAX_DECISION_ROWS` and after them
    /// only those with a fallback or a panic (in the search, the pool-loss or the pass count), so the rows'
    /// `fallback`s, `sim_panics`, `pool_panic`s and `pass_panic`s sum to the game's counts; read by no count
    /// or verdict.
    #[serde(default)]
    pub decisions: Vec<DuosDecisionRow>,
    /// The AI team's decisions past the cap that `decisions` left out.
    #[serde(default)]
    pub decisions_cut: usize,
    /// `duos_hash` of the fold (`duos_fold`) of the game's accepted actions, in order; "" in a game
    /// recorded before the replay check.
    #[serde(default)]
    pub replay_hash: String,
    /// What the replay got wrong, any of it failing the gate: 1 when the fold refused an accepted action,
    /// and 1 more when its end hash is not the live game's.
    #[serde(default)]
    pub replay_errors: usize,
    /// The error that stopped the game, any failing the gate; None in a game it did not stop (#7853).
    #[serde(default)]
    pub first_thrown: Option<DuosThrownError>,
}

/// Game n (1-based): the AI is team A when n is odd and team B when n is even, so a run measures it
/// both going first (team A is P1 in both duels) and with The Coin.
pub fn duos_gate_subject(n: usize) -> Team {
    if n % 2 == 1 { Team::A } else { Team::B }
}

/// The report of the games against `opponent` among `played`.
pub fn duos_gate_report(opponent: DuosOpponent, played: &[DuosGateGame]) -> DuosGateReport {
    let played: Vec<&DuosGateGame> = played.iter().filter(|game| game.opponent == opponent).collect();
    DuosGateReport {
        opponent,
        games: played.len(),
        wins: played.iter().filter(|game| game.won).count(),
        draws: played.iter().filter(|game| game.drawn).count(),
        rejected: played.iter().map(|game| game.rejected).sum(),
        fallbacks: played.iter().map(|game| game.fallbacks).sum(),
        sim_panics: played.iter().map(|game| game.sim_panics).sum(),
        pool_panics: played.iter().map(|game| game.pool_panics).sum(),
        pass_panics: played.iter().map(|game| game.pass_panics).sum(),
        replay_errors: played.iter().map(|game| game.replay_errors).sum(),
        thrown: played.iter().filter(|game| game.first_thrown.is_some()).count(),
    }
}

/// Game n of the series against `opponent`, the gate's own: the AI team on `duos_decision` at
/// DUOS_GATE_BUDGET, the budget the server deals every AI-played Duos seat (R6467000;
/// `duos_gate_game_with`).
pub fn duos_gate_game(n: usize, series: &str, opponent: DuosOpponent) -> DuosGateGame {
    duos_gate_game_with(n, series, opponent, DUOS_GATE_BUDGET, duos_decision)
}

/// R7219000: handed each AI-team decision row `duos_gate_game_with_hook` builds, kept or cut; a hook
/// that only watches leaves the game as the untimed gate plays it.
pub type DuosDecisionRowHook<'a> = dyn FnMut(DuosDecisionRow) + 'a;

/// How an AI-team seat decides in a gate game: `duos_decision`, or a test's weakened stand-in (#1760).
pub type DuosGateDecider = fn(&DuosState, DuosSeat, &mut AiOptions<'_>) -> Option<DuosDecision>;

/// Game n (1-based): seed `opponent.seed(series, n)`, every seat Easy with a `build_ai_deck` deck, the AI
/// team on `ai` at `budget`, the other on `opponent`'s policy, each seat its own stream. A refused action
/// is replaced by the random policy's and counted; a panicking choice or reduce, no seat sending anything, or
/// no replacement surviving stops the game with a thrown error (#7853).
/// The accepted actions are logged and folded once after the game (`duos_fold`): a refusal, or an end
/// hash that is not the live state's, is a replay error. The gate times this path from the tool side
/// (`timed_decision` in `crates/tools`, R6654000), around the same `duos_decision` this game calls, and
/// re-times its slowest decision through the 1v1 perf gate's yardstick (R6833000): the game itself plays
/// no differently timed than untimed.
pub fn duos_gate_game_with(
    n: usize,
    series: &str,
    opponent: DuosOpponent,
    budget: SearchBudget,
    ai: DuosGateDecider,
) -> DuosGateGame {
    duos_gate_game_with_hook(n, series, opponent, budget, ai, None)
}

/// R7219000: `duos_gate_game_with`, handing each AI-team decision row to `on_row` before the cap takes
/// it, so the timed gate keeps its slowest decision's row even past the cap. `None` plays exactly as
/// `duos_gate_game_with` always has.
pub fn duos_gate_game_with_hook(
    n: usize,
    series: &str,
    opponent: DuosOpponent,
    budget: SearchBudget,
    ai: DuosGateDecider,
    on_row: Option<&mut DuosDecisionRowHook<'_>>,
) -> DuosGateGame {
    duos_gate_game_capped(
        n,
        series,
        opponent,
        budget,
        ai,
        on_row,
        DUOS_GATE_MAX_DECISION_ROWS,
    )
}

/// `duos_gate_game_with_hook` keeping `row_cap` rows before the cut (R6382000): the tests' seam onto a
/// cut row.
fn duos_gate_game_capped(
    n: usize,
    series: &str,
    opponent: DuosOpponent,
    budget: SearchBudget,
    ai: DuosGateDecider,
    mut on_row: Option<&mut DuosDecisionRowHook<'_>>,
    row_cap: usize,
) -> DuosGateGame {
    let seed = opponent.seed(series, n);
    let subject = duos_gate_subject(n);
    let options = duos_gate_options(&seed, subject);
    let mut state = duos_begin(&duos_create(&options)).state;
    let mut log: Vec<DuosAction> = Vec::new();
    let mut rngs: [Rng; 4] = DUOS_SEATS.map(|seat| Rng::new(&format!("{seed}:ctl:{seat}"), 0));

    let mut actions = 0usize;
    let mut rejected = 0usize;
    let mut ai_rejected = 0usize;
    let mut fallbacks = 0usize;
    let mut sim_panics = 0usize;
    let mut first_sim_panic: Option<DuosSimPanic> = None;
    let mut pool_panics = 0usize;
    let mut first_pool_panic: Option<DuosSimPanic> = None;
    let mut pass_panics = 0usize;
    let mut first_pass_panic: Option<DuosSimPanic> = None;
    let mut decisions: Vec<DuosDecisionRow> = Vec::new();
    let mut decisions_cut = 0usize;
    let mut first_thrown: Option<DuosThrownError> = None;
    'game: while state.result.is_none() && actions < DUOS_GATE_MAX_ACTIONS {
        // The first listed seat with something to send acts; an AI seat waiting on a prompt lets the next go.
        let mut picked: Option<(DuosSeat, usize, DuosActionBody)> = None;
        for seat in duos_seats_to_act(&state) {
            let slot = gate_slot(seat);
            let chosen = if seat.team() == subject {
                let mut options = AiOptions::with_budget(rngs[slot].clone(), budget);
                let decided = catch_unwind(AssertUnwindSafe(|| ai(&state, seat, &mut options)));
                rngs[slot] = options.rng;
                let decided = match decided {
                    Ok(decided) => decided,
                    Err(error) => {
                        let message = format!(
                            "the AI decider threw (round {}): {}",
                            state.round,
                            crate::simulate::panic_message(error.as_ref())
                        );
                        first_thrown = Some(DuosThrownError { seat, message });
                        break 'game;
                    }
                };
                decided.map(|decision| {
                    if decision.fallback {
                        fallbacks += 1;
                    }
                    sim_panics += decision.sim_panics;
                    if first_sim_panic.is_none()
                        && let Some(message) = &decision.first_sim_panic
                    {
                        first_sim_panic = Some(DuosSimPanic {
                            seat,
                            message: message.clone(),
                        });
                    }
                    if let Some(message) = &decision.pool_panic {
                        pool_panics += 1;
                        if first_pool_panic.is_none() {
                            first_pool_panic = Some(DuosSimPanic {
                                seat,
                                message: message.clone(),
                            });
                        }
                    }
                    if let Some(message) = &decision.pass_panic {
                        pass_panics += 1;
                        if first_pass_panic.is_none() {
                            first_pass_panic = Some(DuosSimPanic {
                                seat,
                                message: message.clone(),
                            });
                        }
                    }
                    // The first seat with an action sends it, so this decision is sent as action `actions`.
                    let row = decision_row(actions, seat, &decision);
                    // R7219000: the row goes out before the cap takes it, so a timed game keeps its
                    // slowest decision's row even past the cap; watching changes nothing played.
                    if let Some(hook) = on_row.as_mut() {
                        hook(row.clone());
                    }
                    keep_row(&mut decisions, &mut decisions_cut, row, row_cap);
                    decision.body
                })
            } else {
                match catch_unwind(AssertUnwindSafe(|| {
                    opponent.action(&state, seat, &mut rngs[slot])
                })) {
                    Ok(chosen) => chosen,
                    Err(error) => {
                        let message = format!(
                            "the {opponent} policy threw (round {}): {}",
                            state.round,
                            crate::simulate::panic_message(error.as_ref())
                        );
                        first_thrown = Some(DuosThrownError { seat, message });
                        break 'game;
                    }
                }
            };
            if let Some(chosen) = chosen {
                picked = Some((seat, slot, chosen));
                break;
            }
        }
        let Some((seat, slot, chosen)) = picked else {
            // The first seat listed owed it; none listed, a live game's impossible case, names A1.
            let listed = duos_seats_to_act(&state).first().copied();
            let seat = listed.unwrap_or(DUOS_SEATS[0]);
            let owed = match listed {
                Some(seat) => format!("{seat} listed first"),
                None => "no seat listed".to_string(),
            };
            let message = format!(
                "no action for any seat while the game is live (round {}; {owed})",
                state.round
            );
            first_thrown = Some(DuosThrownError { seat, message });
            break;
        };

        let sent = DuosAction {
            seat,
            nonce: format!("g{actions}"),
            body: chosen,
            judged: Vec::new(),
        };
        let (refused, stepped) =
            accept_or_replace(&state, sent, || duos_random_action(&state, seat, &mut rngs[slot]));
        if refused {
            rejected += 1;
            if seat.team() == subject {
                ai_rejected += 1;
            }
        }
        match stepped {
            Ok((accepted, next)) => {
                log.push(accepted);
                state = next;
                actions += 1;
            }
            Err(message) => {
                first_thrown = Some(DuosThrownError { seat, message });
                break;
            }
        }
    }

    let replayed = duos_fold(&DuosReplayInput { options, log });
    let replay_errors =
        usize::from(replayed.refused_at.is_some()) + usize::from(replayed.hash != duos_hash(&state));

    let result = state.result.as_ref();
    DuosGateGame {
        seed,
        subject,
        opponent,
        won: result
            .is_some_and(|result| result.outcome == DuosOutcome::Win && result.winner == Some(subject)),
        drawn: result.is_some_and(|result| result.outcome == DuosOutcome::Draw),
        reason: result.map(|result| result.reason.clone()),
        actions,
        rejected,
        ai_rejected,
        fallbacks,
        sim_panics,
        first_sim_panic,
        pool_panics,
        first_pool_panic,
        pass_panics,
        first_pass_panic,
        decisions,
        decisions_cut,
        replay_hash: replayed.hash,
        replay_errors,
        first_thrown,
    }
}

/// One gate step (#7853): `sent`, or on its refusal `replacement`'s answer, under one catch as 1v1's
/// `play_match` does. Whether `sent` was refused, and the action and state accepted, else the thrown message.
fn accept_or_replace(
    state: &DuosState,
    sent: DuosAction,
    replacement: impl FnOnce() -> Option<DuosActionBody>,
) -> (bool, Result<(DuosAction, DuosState), String>) {
    let kind = body_kind(&sent.body);
    let mut refused = false;
    let stepped = catch_unwind(AssertUnwindSafe(|| {
        let reduced = duos_reduce(state, &sent);
        if reduced.error.is_none() {
            return Some((recorded_duos(sent, &reduced.state), reduced.state));
        }
        refused = true;
        let replaced = DuosAction {
            body: replacement()?,
            ..sent
        };
        let retried = duos_reduce(state, &replaced);
        retried
            .error
            .is_none()
            .then(|| (recorded_duos(replaced, &retried.state), retried.state))
    }));
    let round = state.round;
    let accepted = match stepped {
        Ok(Some(accepted)) => Ok(accepted),
        Ok(None) => Err(format!(
            "no legal replacement for a refused \"{kind}\" (round {round})"
        )),
        Err(error) => Err(format!(
            "reducing a \"{kind}\" threw (round {round}): {}",
            crate::simulate::panic_message(error.as_ref())
        )),
    };
    (refused, accepted)
}

/// A body's kind, as the analysis loader's `sent` column names it: `pass`, `concede` or the duel action's.
fn body_kind(body: &DuosActionBody) -> &'static str {
    match body {
        DuosActionBody::Duel { body } => body.action_type().as_str(),
        DuosActionBody::Pass { .. } => "pass",
        DuosActionBody::Concede => "concede",
    }
}

/// R6382000: the row of `decision`, sent by `seat` as action `at`.
fn decision_row(at: usize, seat: DuosSeat, decision: &DuosDecision) -> DuosDecisionRow {
    let decided = decision.decision.as_ref();
    DuosDecisionRow {
        at,
        seat,
        body: decision.body.clone(),
        action: decided.map(|decided| decided.action.clone()),
        reason: decided.map(|decided| decided.reason),
        stats: decided.map(|decided| decided.stats),
        fallback: decision.fallback,
        sim_panics: decision.sim_panics,
        pool_panic: decision.pool_panic.is_some(),
        pass_panic: decision.pass_panic.is_some(),
    }
}

/// R6382000: keeps `row` while fewer than `cap` are kept, and past them only a fallback's or a panic's (a
/// search's, a pool-loss or a pass count's); each other row past them is counted in `cut`.
fn keep_row(rows: &mut Vec<DuosDecisionRow>, cut: &mut usize, row: DuosDecisionRow, cap: usize) {
    let survives_past_cap = row.fallback || row.sim_panics > 0 || row.pool_panic || row.pass_panic;
    keep_row_past_cap(rows, cut, row, cap, survives_past_cap);
}

/// A seat's place in DUOS_SEATS: the index of its controller's stream.
fn gate_slot(seat: DuosSeat) -> usize {
    DUOS_SEATS.iter().position(|each| *each == seat).unwrap_or(0)
}

/// A gate game's options: four Easy decks by the AI's deck rule (R186's ban included), Easy's handicap
/// on every seat (AI_DIFFICULTY.easy, §9.9), the AI team's rules by `duos_ai_team`.
fn duos_gate_options(seed: &str, subject: Team) -> DuosCreateOptions {
    let handicap = AI_DIFFICULTY.easy;
    let deck = |seat: DuosSeat| -> Vec<String> {
        build_ai_deck(
            &mut Rng::new(&format!("{seed}:deck:{seat}"), 0),
            handicap.deck_size,
            &AiDeckOptions {
                mana_cap: Some(handicap.mana_cap),
                ..AiDeckOptions::default()
            },
        )
    };
    let ai_rules = duos_ai_team(Difficulty::Easy);
    DuosCreateOptions {
        seed: seed.to_string(),
        decks: DuosDecks {
            a1: deck(DuosSeat::A1),
            a2: deck(DuosSeat::A2),
            b1: deck(DuosSeat::B1),
            b2: deck(DuosSeat::B2),
        },
        catalog: None,
        teams: Some(match subject {
            Team::A => PerTeam {
                a: ai_rules,
                b: DUOS_HUMAN_TEAM,
            },
            Team::B => PerTeam {
                a: DUOS_HUMAN_TEAM,
                b: ai_rules,
            },
        }),
        handicaps: Some(DuosHandicaps {
            a1: Some(handicap),
            a2: Some(handicap),
            b1: Some(handicap),
            b2: Some(handicap),
        }),
        dealt: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duel_fallback_sends_the_first_duel_action_of_the_shared_order_and_never_a_pass() {
        let duel = |body: ActionBody| DuosActionBody::Duel { body };
        let pass = DuosActionBody::Pass {
            instance_id: "h1".to_string(),
        };
        let play = duel(ActionBody::Play {
            instance_id: "p1".to_string(),
            zone: None,
            x: None,
            embiggen: None,
            equip: None,
            tributes: None,
            targets: None,
            modes: None,
            plague: None,
            face_down: None,
        });
        let answer = duel(ActionBody::Answer {
            choice_id: "c1".to_string(),
            selection: Vec::new(),
        });
        let mulligan = duel(ActionBody::Mulligan { keep: Vec::new() });
        let mut legal = vec![
            pass.clone(),
            DuosActionBody::Concede,
            play,
            answer.clone(),
            mulligan,
        ];
        assert_eq!(duel_fallback(&legal), Some(answer));
        legal.push(duel(ActionBody::EndTurn));
        assert_eq!(duel_fallback(&legal), Some(duel(ActionBody::EndTurn)));
        let nothing = [
            pass,
            DuosActionBody::Concede,
            duel(ActionBody::Concede),
            duel(ActionBody::Emote {
                emote: jackioh_engine::EmoteId::Greetings,
            }),
        ];
        assert_eq!(duel_fallback(&nothing), None);
    }

    fn row(at: usize, fallback: bool, sim_panics: usize) -> DuosDecisionRow {
        DuosDecisionRow {
            at,
            seat: DuosSeat::A1,
            body: DuosActionBody::Duel {
                body: ActionBody::EndTurn,
            },
            action: Some(ActionBody::EndTurn),
            reason: Some(if fallback {
                DecisionReason::Fallback
            } else {
                DecisionReason::Search
            }),
            stats: Some(SearchStats::default()),
            fallback,
            sim_panics,
            pool_panic: false,
            pass_panic: false,
        }
    }

    #[test]
    fn b32_a_pool_loss_count_that_panics_answers_0_with_its_message_and_a_calm_one_none() {
        assert_eq!(caught_pool_loss(|| 3), (3, None));
        assert_eq!(caught_pool_loss(|| 0), (0, None));
        let panicked = caught_pool_loss(|| panic!("pool loss broke"));
        assert_eq!(panicked, (0, Some("pool loss broke".to_string())));
        let formatted = caught_pool_loss(|| panic!("broke at {}", 7));
        assert_eq!(formatted, (0, Some("broke at 7".to_string())));
    }

    #[test]
    fn b32_a_pass_count_that_panics_answers_no_pass_with_its_message_and_a_calm_one_none() {
        let named = || vec!["c3".to_string(), "c5".to_string()];
        assert_eq!(caught_passes(named), (named(), None));
        assert_eq!(caught_passes(Vec::new), (Vec::new(), None));
        let panicked = caught_passes(|| panic!("passes broke"));
        assert_eq!(panicked, (Vec::new(), Some("passes broke".to_string())));
        let formatted = caught_passes(|| panic!("broke at {}", 7));
        assert_eq!(formatted, (Vec::new(), Some("broke at 7".to_string())));
    }

    #[test]
    fn r1127000_a_scoring_panic_keeps_cost_order_and_hands_its_message_out() {
        let cards = || {
            vec![
                (1, 0, "c1".to_string()),
                (4, 1, "c2".to_string()),
                (4, 2, "c3".to_string()),
            ]
        };
        let mut now = cards();
        let raised = ranked(&mut now, |_| panic!("scoring broke at {}", 2));
        assert_eq!(raised.as_deref(), Some("scoring broke at 2"));
        let cost_order =
            [(4, 1, "c2"), (4, 2, "c3"), (1, 0, "c1")].map(|(cost, at, id)| (cost, at, id.to_string()));
        assert_eq!(now, cost_order);
        // Calm: ranked by score, those gaining nothing dropped, and no message.
        let mut now = cards();
        let calm = ranked(&mut now, |rows| {
            rows.iter()
                .map(|(cost, index, id)| {
                    (
                        f64::from(id.as_bytes()[1]),
                        f64::from(*cost) - 2.0,
                        *cost,
                        *index,
                        id.clone(),
                    )
                })
                .collect()
        });
        assert_eq!(calm, None);
        assert_eq!(now, vec![(4, 2, "c3".to_string()), (4, 1, "c2".to_string())]);
    }

    #[test]
    fn r6382000_past_the_cap_only_fallback_and_panic_rows_are_kept_and_the_rest_counted() {
        let played = [
            row(0, false, 0),
            row(1, true, 0),
            row(2, false, 0),
            row(3, true, 0),
            row(4, false, 2),
            row(5, false, 0),
            row(6, true, 1),
        ];
        let (mut rows, mut cut) = (Vec::new(), 0);
        for each in played.iter().cloned() {
            keep_row(&mut rows, &mut cut, each, 2);
        }
        let kept: Vec<usize> = rows.iter().map(|row| row.at).collect();
        assert_eq!(kept, [0, 1, 3, 4, 6]);
        assert_eq!(cut, 2);
        assert_eq!(rows.len() + cut, played.len());
        let fallbacks = |rows: &[DuosDecisionRow]| rows.iter().filter(|row| row.fallback).count();
        let panics = |rows: &[DuosDecisionRow]| rows.iter().map(|row| row.sim_panics).sum::<usize>();
        assert_eq!(fallbacks(&rows), fallbacks(&played));
        assert_eq!(panics(&rows), panics(&played));
    }

    #[test]
    fn r6382000_keep_row_keeps_a_pool_panicked_row_past_the_cap() {
        let pooled = |at: usize| DuosDecisionRow {
            pool_panic: true,
            ..row(at, false, 0)
        };
        let played = [
            row(0, false, 0),
            pooled(1),
            row(2, false, 0),
            pooled(3),
            row(4, false, 0),
        ];
        let (mut rows, mut cut) = (Vec::new(), 0);
        for each in played.iter().cloned() {
            keep_row(&mut rows, &mut cut, each, 1);
        }
        let kept: Vec<usize> = rows.iter().map(|row| row.at).collect();
        assert_eq!(kept, [0, 1, 3]);
        assert_eq!(cut, 2);
        let pools = |rows: &[DuosDecisionRow]| rows.iter().filter(|row| row.pool_panic).count();
        assert_eq!(pools(&rows), pools(&played));
    }

    #[test]
    fn r6382000_keep_row_keeps_a_pass_panicked_row_past_the_cap() {
        let passed = |at: usize| DuosDecisionRow {
            pass_panic: true,
            ..row(at, false, 0)
        };
        let played = [
            row(0, false, 0),
            passed(1),
            row(2, false, 0),
            passed(3),
            row(4, false, 0),
        ];
        let (mut rows, mut cut) = (Vec::new(), 0);
        for each in played.iter().cloned() {
            keep_row(&mut rows, &mut cut, each, 1);
        }
        let kept: Vec<usize> = rows.iter().map(|row| row.at).collect();
        assert_eq!(kept, [0, 1, 3]);
        assert_eq!(cut, 2);
        let passes = |rows: &[DuosDecisionRow]| rows.iter().filter(|row| row.pass_panic).count();
        assert_eq!(passes(&rows), passes(&played));
    }

    /// A cheap stand-in AI team for a whole game: the greedy baseline, never off a fallback path, so its
    /// rows past the cap are cut.
    fn greedy_team(state: &DuosState, seat: DuosSeat, options: &mut AiOptions<'_>) -> Option<DuosDecision> {
        duos_greedy_action(state, seat, &mut options.rng).map(|body| DuosDecision {
            body,
            fallback: false,
            sim_panics: 0,
            first_sim_panic: None,
            pool_panic: None,
            pass_panic: None,
            decision: None,
        })
    }

    #[test]
    fn r7219000_a_duos_gate_game_hands_every_ai_team_row_to_the_hook_before_the_cap_and_watching_changes_nothing()
     {
        jackioh_cards::register_all();
        let (n, series, opponent) = (1, "r7219000", DuosOpponent::Random);
        let cap = 2;

        let mut seen: Vec<DuosDecisionRow> = Vec::new();
        let mut watch = |row: DuosDecisionRow| seen.push(row);
        let game = duos_gate_game_capped(
            n,
            series,
            opponent,
            DUOS_GATE_BUDGET,
            greedy_team,
            Some(&mut watch),
            cap,
        );
        assert!(
            game.decisions_cut > 0,
            "the game must run past the cap of {cap} for the hook to see a cut row"
        );
        assert_eq!(
            seen.len(),
            game.decisions.len() + game.decisions_cut,
            "the hook sees each AI-team row, kept or cut, once"
        );
        // The rows the hook saw, capped as the game caps them, are the game's own rows and cut: it saw
        // each row before the cap took it, in order, none twice and none missing.
        let (mut kept, mut cut) = (Vec::new(), 0usize);
        for row in seen {
            keep_row(&mut kept, &mut cut, row, cap);
        }
        assert_eq!(kept, game.decisions);
        assert_eq!(cut, game.decisions_cut);

        let unwatched = duos_gate_game_capped(n, series, opponent, DUOS_GATE_BUDGET, greedy_team, None, cap);
        assert_eq!(game, unwatched, "watching the rows changes nothing played");

        // `duos_gate_game_with_hook` hands its hook the rows too, at the real cap, and plays as
        // `duos_gate_game_with` does.
        let mut seen: Vec<DuosDecisionRow> = Vec::new();
        let mut watch = |row: DuosDecisionRow| seen.push(row);
        let hooked = duos_gate_game_with_hook(
            n,
            series,
            opponent,
            DUOS_GATE_BUDGET,
            greedy_team,
            Some(&mut watch),
        );
        assert!(!seen.is_empty());
        assert_eq!(seen.len(), hooked.decisions.len() + hooked.decisions_cut);
        assert_eq!(
            hooked,
            duos_gate_game_with(n, series, opponent, DUOS_GATE_BUDGET, greedy_team)
        );
    }

    /// `greedy_team` until round 2, where it panics: a stand-in AI team with a planted bug (#7853).
    fn greedy_team_until_round_2(
        state: &DuosState,
        seat: DuosSeat,
        options: &mut AiOptions<'_>,
    ) -> Option<DuosDecision> {
        if state.round >= 2 {
            panic!("a planted decider bug");
        }
        greedy_team(state, seat, options)
    }

    /// A stand-in AI team that never answers (#7853).
    fn silent_team(_: &DuosState, _: DuosSeat, _: &mut AiOptions<'_>) -> Option<DuosDecision> {
        None
    }

    #[test]
    fn b32_a_gate_game_whose_ai_decider_panics_records_the_seat_and_message_and_ends_there() {
        jackioh_cards::register_all();
        let opponent = DuosOpponent::Random;
        let played: Vec<DuosGateGame> = (1..=2)
            .map(|n| {
                duos_gate_game_with(
                    n,
                    "b32-thrown",
                    opponent,
                    DUOS_GATE_BUDGET,
                    greedy_team_until_round_2,
                )
            })
            .collect();
        for game in &played {
            let thrown = game
                .first_thrown
                .as_ref()
                .expect("the planted panic is a thrown error");
            assert_eq!(
                thrown.seat.team(),
                game.subject,
                "{}: an AI-team seat threw",
                game.seed
            );
            assert!(
                thrown.message.starts_with("the AI decider threw (round "),
                "{}",
                thrown.message
            );
            assert!(
                thrown.message.ends_with("a planted decider bug"),
                "{}",
                thrown.message
            );
            assert_eq!(game.reason, None, "the game stops unfinished");
            assert!(game.actions > 0);
            assert_eq!(game.replay_errors, 0, "the thrown step leaves the log foldable");
        }
        let report = duos_gate_report(opponent, &played);
        assert_eq!(report.thrown, 2, "the run played on past the first game's panic");
        assert!(!report.passes());
    }

    #[test]
    fn b32_a_gate_game_where_no_seat_sends_anything_records_a_thrown_error() {
        jackioh_cards::register_all();
        let game = duos_gate_game_with(
            1,
            "b32-silent",
            DuosOpponent::Random,
            DUOS_GATE_BUDGET,
            silent_team,
        );
        let thrown = game
            .first_thrown
            .expect("a live game nobody acts in is a thrown error");
        assert_eq!(thrown.seat, DuosSeat::A1);
        assert!(
            thrown
                .message
                .starts_with("no action for any seat while the game is live"),
            "{}",
            thrown.message
        );
        assert!(thrown.message.contains("a1 listed first"), "{}", thrown.message);
        assert!(
            game.actions > 0,
            "team B, on the random policy, acts before the AI team is owed"
        );
        assert_eq!(game.replay_errors, 0);
    }

    #[test]
    fn b32_a_refused_action_no_replacement_survives_is_a_thrown_error() {
        jackioh_cards::register_all();
        let state = duos_begin(&duos_create(&duos_gate_options("b32-step", Team::A))).state;
        let seat = duos_seats_to_act(&state)[0];
        let action = |body: DuosActionBody| DuosAction {
            seat,
            nonce: "g0".to_string(),
            body,
            judged: Vec::new(),
        };
        let refused_body = DuosActionBody::Pass {
            instance_id: "no-such-card".to_string(),
        };
        let legal =
            duos_random_action(&state, seat, &mut Rng::new("b32-step", 0)).expect("a listed seat can act");

        let (refused, stepped) = accept_or_replace(&state, action(refused_body.clone()), || None);
        assert!(refused);
        assert_eq!(
            stepped.err().as_deref(),
            Some("no legal replacement for a refused \"pass\" (round 0)")
        );

        let (refused, stepped) = accept_or_replace(&state, action(refused_body.clone()), || {
            Some(refused_body.clone())
        });
        assert!(refused);
        assert!(stepped.is_err_and(|message| message.starts_with("no legal replacement")));

        let (refused, stepped) =
            accept_or_replace(&state, action(refused_body.clone()), || panic!("a planted bug"));
        assert!(refused);
        assert_eq!(
            stepped.err().as_deref(),
            Some("reducing a \"pass\" threw (round 0): a planted bug")
        );

        let (refused, stepped) = accept_or_replace(&state, action(refused_body), || Some(legal.clone()));
        assert!(refused);
        let (accepted, _) = stepped.expect("a legal replacement is accepted");
        assert_eq!(
            (accepted.seat, accepted.nonce.as_str(), &accepted.body),
            (seat, "g0", &legal)
        );

        let (refused, stepped) = accept_or_replace(&state, action(legal.clone()), || None);
        assert!(!refused);
        assert!(stepped.is_ok());
    }
}
