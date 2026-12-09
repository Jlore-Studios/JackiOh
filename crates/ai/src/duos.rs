//! Duos co-op for the practice AI (#936 S5, B26–B32): the AI plays one seat of a `DuosState`, two
//! plain 1v1 duels side by side, by playing that seat's own duel with the 1v1 `decide` (B26, B27),
//! as `decide_with_pool_loss`: its threat judged against its life less what its teammate's duel is
//! about to take off the team's pool (`duos_pool_loss`, R4188000). When `decide` would end the turn,
//! the seat first passes the cards `duos_passes` names, one per call (B27). Like `decide` it never
//! concedes, so it never opens a team's concede offer.
//!
//! Knowledge (B29): `decide` reads its duel only through `redact` and its determinizations (R185),
//! `duos_passes` reads of the teammate only its own side, and `duos_pool_loss` reads the teammate's duel
//! only through `redact` from the teammate's seat (§13.6), so an opponent's hidden card never reaches a
//! decision.
//!
//! The gate (B32): each of its games (`duos_gate_game`, summed by `duos_gate_report`) plays the Easy
//! AI team against a `DuosOpponent` (#1760); a refused action, a fallback (#1385) or a caught panic
//! (#1429) fails it. Pure and seeded (CLAUDE.md rule 4): a budget counts `reduce` calls, every stream
//! is seeded from the game's seed and its seat.

use std::cmp::Ordering;
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::IndexSet;
use jackioh_engine::config::{
    AI_DIFFICULTY, AI_END_TURN_PROBABILITY, DUOS_HUMAN_TEAM, Difficulty, duos_ai_team,
};
use jackioh_engine::duos::{
    DuosState, duos_begin, duos_create, duos_legal_actions, duos_reduce, duos_seats_to_act, passed_card,
};
use jackioh_engine::subsystems::{self, AI_SKIPPED_ACTIONS};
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
    AI_EVAL, AI_GATE_BUDGET, AI_SEARCH, DUOS_GATE_GREEDY_WIN_FLOOR, DUOS_GATE_WIN_FLOOR,
    DUOS_PASS_MARGIN_PER_COST, DUOS_PASS_MAX_FOLLOWUPS, DUOS_PASS_MIN_GAIN, DUOS_PASS_PROBE_SEED,
};
use crate::decide::decide_with_pool_loss;
use crate::deck::{AiDeckOptions, build_ai_deck};
use crate::determinize::{DeterminizeOptions, determinize};
use crate::evaluate::{NextSwing, evaluate, face_threat, hand_card_value};
use crate::observe::redact;
use crate::types::{AiOptions, DecisionReason, SearchBudget};

/// B32: the gate's frozen seed series. Game n of a run is `${series}:${n}`; its decks are dealt from
/// `${seed}:deck:${seat}` and each seat's controller draws from `${seed}:ctl:${seat}`.
pub const DUOS_GATE_SERIES: &str = "duos-gate:v1";

/// The most actions one gate game takes before it is scored unfinished: two duels, each with the
/// ceiling a 1v1 match runner gives one game (`match_.rs`'s AI_MATCH).
const DUOS_GATE_MAX_ACTIONS: usize = 6000;

// The AI seat

/// The action an AI-played seat takes next, or None when it owes nothing: the 1v1 `decide`'s on its
/// duel (`decide_with_pool_loss`, R4188000), or a pass `duos_passes` names before it ends the turn
/// (B26, B27). Deterministic for the same state and options (B31): `options.rng` is `decide`'s only
/// stream, and the caller reads its cursor back afterwards.
pub fn duos_decide(state: &DuosState, seat: DuosSeat, options: &mut AiOptions) -> Option<DuosActionBody> {
    duos_decision(state, seat, options).map(|decision| decision.body)
}

/// `duos_decide`'s action and where it came from (#1385).
#[derive(Clone, Debug, PartialEq)]
pub struct DuosDecision {
    pub body: DuosActionBody,
    /// True when the action is not the 1v1 decision's own: the wrapper's `fallback` picked it
    /// (`decide` answered nothing the wrapper offers), or `decide` itself fell back
    /// (`DecisionReason::Fallback`, which fails the 1v1 gates, B31). The gate fails on any (§13.7).
    pub fallback: bool,
    /// The panics the 1v1 decision's search caught (`SearchStats::sim_panics`, #1429), 0 when the
    /// wrapper decided alone; the gate fails on any (§13.7).
    pub sim_panics: usize,
    /// The first one's message (`Decision::first_sim_panic`).
    pub first_sim_panic: Option<String>,
}

/// What `seat` may send while the game is on: `None` once it is over, or when the concede is all it has.
fn offered(state: &DuosState, seat: DuosSeat) -> Option<Vec<DuosActionBody>> {
    let legal = duos_legal_actions(state, seat);
    let nothing = legal.iter().all(|body| matches!(body, DuosActionBody::Concede));
    (state.result.is_none() && !nothing).then_some(legal)
}

/// `duos_decide`, with whether its action came off a fallback path (#1385): the same stream, the same
/// action.
pub fn duos_decision(state: &DuosState, seat: DuosSeat, options: &mut AiOptions) -> Option<DuosDecision> {
    let legal = offered(state, seat)?;
    let duel = state.duels.get(seat.duel())?;
    // `decide` has already tried its action on the duel's true state (decide.rs `submitted`); the
    // wrapper's own refusals are by kind (a seat that has ended, a draw offer), so an action of a
    // kind the wrapper offers is sent as decided. A mulligan's keep or an answer's selection may list
    // its ids in another order than `duos_legal_actions` does, and means the same.
    let decided = decide_with_pool_loss(duel, seat.player(), options, duos_pool_loss(state, seat));
    let sim_panics = decided.as_ref().map_or(0, |decision| decision.stats.sim_panics);
    let first_sim_panic = decided
        .as_ref()
        .and_then(|decision| decision.first_sim_panic.clone());
    let chosen = match decided.map(|decision| (decision.action, decision.reason)) {
        Some((ActionBody::EndTurn, reason)) if offers(&legal, ActionType::EndTurn) => Some((
            pass_or_end(state, seat, &legal),
            reason == DecisionReason::Fallback,
        )),
        Some((action, reason)) if offers(&legal, action.action_type()) => Some((
            DuosActionBody::Duel { body: action },
            reason == DecisionReason::Fallback,
        )),
        _ => fallback(state, seat, &legal).map(|body| (body, true)),
    };
    chosen.map(|(body, fell_back)| DuosDecision {
        body,
        fallback: fell_back,
        sim_panics,
        first_sim_panic,
    })
}

/// R4188000: what the enemy board of `seat`'s teammate's duel is about to take off the team's pool next
/// round: the face damage it could deal the teammate (`face_threat` on that duel redacted for the
/// teammate, R185, §13.6), less the teammate's own HP while not spent, at least 0, at most the pool.
/// 0 unless that duel is on the teammate's turn with no extra turn owed to it (R846), and on a panic.
pub fn duos_pool_loss(state: &DuosState, seat: DuosSeat) -> i32 {
    // `redact` runs on the true duel, as in `duos_passes`.
    catch_unwind(AssertUnwindSafe(|| pool_loss_of(state, seat))).unwrap_or(0)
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

/// Whether the wrapper offers a duel action of this kind.
fn offers(legal: &[DuosActionBody], kind: ActionType) -> bool {
    legal
        .iter()
        .any(|body| matches!(body, DuosActionBody::Duel { body: inner } if inner.action_type() == kind))
}

/// B27: the first of `duos_passes`' cards the wrapper offers a `Pass` for, else the turn's end.
fn pass_or_end(state: &DuosState, seat: DuosSeat, legal: &[DuosActionBody]) -> DuosActionBody {
    duos_passes(state, seat)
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

/// What the seat sends when `decide` answered nothing the wrapper offers: `duel_fallback`, with the
/// turn's end taken after its passes. None when only passes and the concede are left: the seat waits
/// (another seat's prompt in its duel blocks it).
fn fallback(state: &DuosState, seat: DuosSeat, legal: &[DuosActionBody]) -> Option<DuosActionBody> {
    if offers(legal, ActionType::EndTurn) {
        return Some(pass_or_end(state, seat, legal));
    }
    duel_fallback(legal)
}

/// The duel action a seat falls back on without passing: the turn's end when offered, else the first
/// answer or mulligan, else the first other duel action §10.7's policy would take (`replacements_for`
/// order). None when only passes and the concede are left.
fn duel_fallback(legal: &[DuosActionBody]) -> Option<DuosActionBody> {
    if offers(legal, ActionType::EndTurn) {
        return Some(DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        });
    }
    let duel_actions: Vec<&ActionBody> = legal
        .iter()
        .filter_map(|body| match body {
            DuosActionBody::Duel { body } => Some(body),
            _ => None,
        })
        .collect();
    let answer = duel_actions
        .iter()
        .find(|action| matches!(action.action_type(), ActionType::Answer | ActionType::Mulligan));
    let other = || {
        duel_actions
            .iter()
            .find(|action| !AI_SKIPPED_ACTIONS.contains(&action.action_type()))
    };
    answer.or_else(other).map(|action| DuosActionBody::Duel {
        body: ActionBody::clone(action),
    })
}

// Passing

/// The cards `seat` should pass now (at the end of its own turn), best first: ids of its hand cards
/// (B28). A card qualifies when its teammate can play it this turn, whether or not the seat can play
/// it itself, or, with the team's `pass_cost` 0, when the teammate can afford it next turn and the
/// seat cannot. This turn's price is the engine's `can_pay`, credit and infinite mana counted
/// (R3548004); next turn is read as the field stands, so a side with infinite mana acting on its field
/// now affords any price then, and a Dormant giver counts for nothing (R6148000). The this-turn ones
/// come first, ranked by the teammate's best bounded follow-up (R1127000), and are named only when
/// worth passing (R1723000), a card the seat can play itself only past R2827000's own-use hurdle
/// beside it.
pub fn duos_passes(state: &DuosState, seat: DuosSeat) -> Vec<String> {
    // `redact` and `determinize` run on the true duel, as in `decide`; a failure there is no pass.
    catch_unwind(AssertUnwindSafe(|| passes_of(state, seat))).unwrap_or_default()
}

fn passes_of(state: &DuosState, seat: DuosSeat) -> Vec<String> {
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

    // R6148000: infinite mana acting on a field now pays that side's next turn too; a Dormant giver's
    // flag sleeps (R3548004), so it counts for nothing.
    let mate_free = has_infinite_mana(mate_duel, mate.player());
    let own_free = has_infinite_mana(&probe, player);

    // (the teammate's price, hand index, id): the plays the teammate can make this round, whether
    // or not the seat can play them itself (R2827000), then (pass cost 0 only) the cards it can pay
    // for next turn and the seat cannot.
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
    rank_now(
        &mut now,
        &probe,
        player,
        &playable,
        &mate_probe,
        mate.player(),
        rules.pass_cost,
    );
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

/// The seat's own duel as `decide`'s forced-move check sees it (decide.rs step 4): one determinization
/// of `redact` on the fixed probe seed, so the seat's own legal plays are read with no hidden card in
/// reach and without touching any caller's stream.
fn own_probe(duel: &GameState, player: PlayerId) -> GameState {
    probe_on(duel, player, AI_SEARCH.probe_seed)
}

/// One determinization of `redact` from `player`'s seat on the fixed `seed`.
fn probe_on(duel: &GameState, player: PlayerId, seed: &str) -> GameState {
    determinize(
        &redact(duel, player),
        player,
        &mut Rng::new(seed, 0),
        DeterminizeOptions::default(),
    )
}

/// A card's own price (R65, R396): its override or printed cost with its cost modifier, floored, read
/// as a card out of a hand. No player's discount, field aura or face-down card's aura reaches it, so it
/// is the part of the price a pass keeps (B20). A cost hook reads the duel it is given, so the
/// teammate's price is read on the teammate's probe (`received`).
fn own_cost(duel: &GameState, card: &CardInstance) -> i32 {
    let mut off_hand = card.clone();
    off_hand.zone = Zone::Library { player: card.owner };
    effective_cost(duel, &off_hand, CostOptions::default())
}

/// B28: the teammate has a zone for the card: a Spell needs none, any other card an open zone of its
/// row on the teammate's own side. The cheap check: a card it refuses may still land another way
/// (`mate_can_play`).
fn has_zone_for(card_state: &GameState, card: &CardInstance, mate_duel: &GameState, mate: PlayerId) -> bool {
    if !needs_zone(card_state, card) {
        return true;
    }
    let row = row_for_card(card_state, card);
    !open_zones(mate_duel, mate, row).is_empty()
}

/// B28: the teammate has a legal play of the passed card, read off the probe that holds it
/// (`received`): the landings an open zone of its row misses, onto an occupied zone with Stack (§6.2),
/// into the backrow with Flying (R1081000), onto a host with Equip (R1086), onto a stack base (R1281)
/// or into the zone its own Tribute frees (R391), each as the engine lists it.
fn mate_can_play(receiving: &GameState, given: &CardInstance, mate: PlayerId) -> bool {
    legal_actions(receiving, mate)
        .iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == given.id))
}

/// What `player`'s next refresh gives (§2.3, R181), as its turn's start gives it (`turn.rs`): the turn
/// counted, then the engine's refresh, with the rider and a lost refresh as they stand, natural mana and
/// the "+N mana per turn" (R4440052) as the field stands, and a credit line's instalment taken off it
/// (R1224).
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

/// R1127000: order the cards the teammate can play now by the teammate's best bounded follow-up
/// with each, highest first; ties by costliest first, then hand order. R1723000: then drop every card
/// whose pass is not worth making (`pass_gain` at or under 0). R2827000: a card the seat can play
/// itself faces the own-use hurdle too. Scoring can never crash the pass list: a scoring panic falls
/// back to the cost order, every card kept.
fn rank_now(
    now: &mut Vec<(i32, usize, String)>,
    own_probe: &GameState,
    seat_player: PlayerId,
    playable: &IndexSet<String>,
    mate_probe: &GameState,
    mate: PlayerId,
    pass_cost: i32,
) {
    if now.is_empty() {
        return;
    }
    let scored = catch_unwind(AssertUnwindSafe(|| {
        let baseline = mate_baseline(mate_probe, mate);
        now.iter()
            .map(|(cost, index, id)| {
                let score = pass_score(own_probe, seat_player, id, mate_probe, mate);
                let own_gain = playable
                    .contains(id)
                    .then(|| own_use_gain(own_probe, seat_player, id));
                let gain = own_probe.players[seat_player]
                    .hand
                    .iter()
                    .find(|card| card.id == *id)
                    .map_or(f64::NEG_INFINITY, |passed| {
                        pass_gain(own_probe, passed, score, &baseline, mate, pass_cost, own_gain)
                    });
                (score, gain, *cost, *index, id.clone())
            })
            .collect::<Vec<_>>()
    }));
    let Ok(mut scored) = scored else {
        best_first(now);
        return;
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
}

/// R1127000: the teammate's best bounded follow-up with the passed card in hand (added as B20's pass
/// adds it, `received`): the maximum of `evaluate` over at most `DUOS_PASS_MAX_FOLLOWUPS` legal `Play`
/// actions, each one engine step on `mate_probe`, else of the receiving probe. No hidden opponent card
/// and no caller stream is ever read; a refused or panicking follow-up is skipped. The room the card's
/// own plays leave takes the teammate's other plays, its best-valued cards' first plays when they are
/// more (R4932000).
fn pass_score(
    own_probe: &GameState,
    seat_player: PlayerId,
    card_id: &str,
    mate_probe: &GameState,
    mate: PlayerId,
) -> f64 {
    let Some(passed) = own_probe.players[seat_player]
        .hand
        .iter()
        .find(|card| card.id == card_id)
    else {
        return f64::NEG_INFINITY;
    };
    let (receiving, given) = received(own_probe, passed, mate_probe, mate);
    // The passed card's own plays first, then the teammate's other plays in the room left, cut by
    // `best_valued_plays` (R4932000): the card sits at the hand's end, so a plain prefix would cut its
    // plays off behind a full hand's.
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
    best_step(&receiving, mate, PASS_SCORE_NONCE, plays)
        .map(|(value, _)| value)
        .unwrap_or_else(|| evaluate(&receiving, mate, NextSwing::Enemy, &AI_EVAL))
}

/// R4932000: `plays` cut to at most `limit` to score. A list within `limit` is kept as it came, in
/// `legal_actions` order. A longer one keeps the first play of each card it names, the cards `mate`'s
/// hand values most first (`hand_card_value` on `state`), ties in list order, a card outside the hand
/// (a graveyard play, R454) last: the hand is read as it stands, at any size (R1143), and no engine
/// step is added.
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

/// The nonces of `best_step`'s steps, `<tag>:<n>`: the scoring's own and, on the state the teammate's
/// best play left, the passed card's (R1723000). The engine answers a nonce its state already holds with
/// that state unchanged and no error (§10.2), so a step on a state another step left takes a tag of its
/// own (#4795).
const PASS_SCORE_NONCE: &str = "duos-pass-score";
const PASS_AFTER_NONCE: &str = "duos-pass-after";

/// The best of `evaluate` from `mate`'s seat over `plays`, each applied by one engine step to `from`
/// under a nonce `tag` names, with the state it left; None when none applies. A refused or panicking
/// step is skipped (R1127000), and so is one that left `from` as it was, which made no play (#4795).
fn best_step(
    from: &GameState,
    mate: PlayerId,
    tag: &str,
    plays: impl IntoIterator<Item = ActionBody>,
) -> Option<(f64, GameState)> {
    let mut best: Option<(f64, GameState)> = None;
    for (at, body) in plays.into_iter().enumerate() {
        let applied = catch_unwind(AssertUnwindSafe(|| {
            reduce_unpiloted(from, &Action::new(body, mate, format!("{tag}:{at}")))
        }));
        let Ok(applied) = applied else { continue };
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

/// R2827000: what the seat's own best bounded use of the passed card gains it, in `evaluate`'s
/// points: the best of `evaluate` over at most `DUOS_PASS_MAX_FOLLOWUPS` legal `Play` actions of that
/// card on its own probe, less the probe's own value, which still counts the card in hand; 0 when no
/// play applies. A gain within the seat's own duel, since two duels' scores do not compare. Only plays
/// of that card count, never the seat's overall best line (which may not use the card and would
/// wrongly block passes).
fn own_use_gain(own_probe: &GameState, seat_player: PlayerId, card_id: &str) -> f64 {
    let plays: Vec<ActionBody> = legal_actions(own_probe, seat_player)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card_id))
        .take(DUOS_PASS_MAX_FOLLOWUPS)
        .collect();
    best_step(own_probe, seat_player, PASS_SCORE_NONCE, plays).map_or(0.0, |(value, _)| {
        value - evaluate(own_probe, seat_player, NextSwing::Enemy, &AI_EVAL)
    })
}

/// R1723000: the teammate's own best bounded follow-up, with no pass: the best of `evaluate` over the
/// first legal `Play` of each of at most `DUOS_PASS_MAX_FOLLOWUPS` of its hand cards (the best-valued
/// ones when it lists more, R4932000), scored as `pass_score` scores, with the state it left; the
/// probe's own value and the probe when none applies.
fn mate_baseline(mate_probe: &GameState, mate: PlayerId) -> (f64, GameState) {
    let mut cards: IndexSet<String> = IndexSet::new();
    let firsts: Vec<ActionBody> = legal_actions(mate_probe, mate)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if cards.insert(instance_id.clone())))
        .collect();
    let plays = best_valued_plays(mate_probe, mate, firsts, DUOS_PASS_MAX_FOLLOWUPS);
    best_step(mate_probe, mate, PASS_SCORE_NONCE, plays).unwrap_or_else(|| {
        (
            evaluate(mate_probe, mate, NextSwing::Enemy, &AI_EVAL),
            mate_probe.clone(),
        )
    })
}

/// R1723000: what passing the card gains the team, in `evaluate`'s points: the teammate's best bounded
/// follow-up with it (R1127000) or, when higher, the card's best play after the teammate's own best play
/// (`mate_baseline`), since the mana that play leaves may pay for it too; less the baseline's value, the
/// card's worth in the seat's hand, `DUOS_PASS_MARGIN_PER_COST` per crystal of the pass cost and
/// `DUOS_PASS_MIN_GAIN`: worth making above 0. R2827000: a card the seat can play itself brings what
/// its own play of it gains it (`own_gain`, `own_use_gain`), and the pass must beat that play too, gain
/// against gain, the lower of the two ruling: that play's gain has the card's worth in hand off it as
/// the pass's has, so a card the teammate uses no better than the seat is kept by the pass's price and
/// `DUOS_PASS_MIN_GAIN`. A card the seat cannot play brings `None`.
fn pass_gain(
    own_probe: &GameState,
    passed: &CardInstance,
    score: f64,
    baseline: &(f64, GameState),
    mate: PlayerId,
    pass_cost: i32,
    own_gain: Option<f64>,
) -> f64 {
    let (baseline_value, after_baseline) = baseline;
    let (receiving, given) = received(own_probe, passed, after_baseline, mate);
    let card_plays: Vec<ActionBody> = legal_actions(&receiving, mate)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == given.id))
        .take(DUOS_PASS_MAX_FOLLOWUPS)
        .collect();
    let after = best_step(&receiving, mate, PASS_AFTER_NONCE, card_plays)
        .map_or(f64::NEG_INFINITY, |(value, _)| value);
    let keep = hand_card_value(own_probe, passed, &AI_EVAL);
    let price = DUOS_PASS_MARGIN_PER_COST * f64::from(pass_cost);
    let gain = score.max(after) - baseline_value - keep - price - DUOS_PASS_MIN_GAIN;
    own_gain.map_or(gain, |own| gain.min(gain - own))
}

/// The teammate's duel as the seat may read it: one determinization of `redact` from the teammate's
/// seat on the fixed `DUOS_PASS_PROBE_SEED`, built exactly like `own_probe`, so its own hand and
/// face-down cards (the team's to share, B29) are there and no hidden opponent card is.
fn mate_probe(mate_duel: &GameState, mate: PlayerId) -> GameState {
    probe_on(mate_duel, mate, DUOS_PASS_PROBE_SEED)
}

/// `card` passed into a copy of the teammate's probe, as B20's pass moves it: its match-made
/// definitions go along, it takes the duel's next instance id (both duels number their cards from
/// the same start, so the id it holds in the seat's duel may name another card in the teammate's),
/// and it is the card `passed_card` makes (R1168000). The probe after the pass, and the card in it.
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

/// B20's carry onto a probe: a card whose definition lives in the seat's duel alone (a fused or
/// crafted card's, R77, R102) takes it to the teammate's, and with it every match-made definition
/// it is made of.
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

/// §10.7's random policy for one Duos seat, over `duos_legal_actions`: the concede and the duel
/// actions the policy never takes (`AI_SKIPPED_ACTIONS`) left out, the turn's end taken when nothing
/// else is on offer or with AI_END_TURN_PROBABILITY, otherwise a uniform pick among the rest, passes
/// included. No draw is taken when there is no choice. None when the seat has nothing to send.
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

/// B32's second opponent (#1760): the 1v1 gates' one-ply greedy baseline (`greedy_action`) on the
/// seat's own duel, else `duel_fallback`'s. It never passes: a yardstick that shared `duos_passes`
/// would move with the AI it measures. It reads its duel through `greedy_action`'s `redact` alone
/// (R185) and draws on `rng` only there. None when the seat has nothing to send.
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

    /// Game n's seed: `${series}:${n}` against random (the seeds B32 always played), and
    /// `${series}:greedy:${n}` against greedy.
    pub fn seed(self, series: &str, n: usize) -> String {
        match self {
            DuosOpponent::Random => format!("{series}:{n}"),
            DuosOpponent::Greedy => format!("{series}:greedy:{n}"),
        }
    }

    /// This team's action for one of its seats, on that seat's stream.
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

/// Gate: the Easy AI team against one opponent team (B32). `wins` counts the games the AI team won;
/// `draws` is reported beside them and counts for nothing; any `rejected` action, any `fallbacks` or
/// any `sim_panics` fails the gate.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuosGateReport {
    /// The team the AI team played (#1760).
    pub opponent: DuosOpponent,
    pub games: usize,
    pub wins: usize,
    pub draws: usize,
    /// Actions `duos_reduce` refused, summed over the games, on either team (`DuosGateGame::rejected`).
    pub rejected: usize,
    /// AI actions that came off a fallback path, summed over the games (`DuosGateGame::fallbacks`).
    pub fallbacks: usize,
    /// Panics the AI seats' searches caught, summed over the games (`DuosGateGame::sim_panics`).
    pub sim_panics: usize,
}

impl DuosGateReport {
    /// wins / games (0 for no games).
    pub fn rate(&self) -> f64 {
        if self.games == 0 {
            0.0
        } else {
            self.wins as f64 / self.games as f64
        }
    }

    /// B32: the AI team won at least its opponent's floor (`DuosOpponent::win_floor`) of a run of at
    /// least one game; no action was refused on either team (an AI bug or a gap between
    /// `duos_legal_actions` and `duos_reduce`), no AI action came off a fallback path (#1385), and no AI
    /// seat's search caught a panic (#1429): each fails it as it fails the 1v1 gates (B31).
    pub fn passes(&self) -> bool {
        self.games > 0
            && self.rejected == 0
            && self.fallbacks == 0
            && self.sim_panics == 0
            && self.wins as f64 >= self.opponent.win_floor() * self.games as f64
    }
}

/// The first panic an AI seat's search caught in a Duos gate game (`DuosGateGame::first_sim_panic`,
/// #1429): the seat and its message.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosSimPanic {
    pub seat: DuosSeat,
    pub message: String,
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
    /// DUOS_GATE_MAX_ACTIONS, or no seat owed an action before it ended.
    pub reason: Option<String>,
    /// The actions applied.
    pub actions: usize,
    /// Actions `duos_reduce` refused, each replaced by the random policy's.
    pub rejected: usize,
    /// Of `rejected`, the actions the AI team sent; the rest were the opponent team's.
    pub ai_rejected: usize,
    /// The AI team's actions that came off a fallback path (`DuosDecision::fallback`), each sent as
    /// chosen; any fails the gate (#1385).
    pub fallbacks: usize,
    /// Panics the AI team's searches caught (`DuosDecision::sim_panics`), summed; any fails the gate
    /// (#1429).
    pub sim_panics: usize,
    /// The first of them, by the seat that caught it; None when there is none.
    pub first_sim_panic: Option<DuosSimPanic>,
}

/// Game n (1-based): the AI is team A when n is odd and team B when n is even, so a run measures it
/// both going first (team A is P1 in both duels) and with The Coin.
pub fn duos_gate_subject(n: usize) -> Team {
    if n % 2 == 1 { Team::A } else { Team::B }
}

/// The report a run of these games against `opponent` makes; games against another opponent are left
/// out.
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
    }
}

/// Game n of the series against `opponent`, the gate's own: the AI team on `duos_decision` at
/// AI_GATE_BUDGET (`duos_gate_game_with`).
pub fn duos_gate_game(n: usize, series: &str, opponent: DuosOpponent) -> DuosGateGame {
    duos_gate_game_with(n, series, opponent, AI_GATE_BUDGET, duos_decision)
}

/// How an AI-team seat decides in a gate game: `duos_decision`, or a test's weakened stand-in that
/// shows what the gate catches (#1760).
pub type DuosGateDecider = fn(&DuosState, DuosSeat, &mut AiOptions<'_>) -> Option<DuosDecision>;

/// Game n (1-based) of the series: seed `opponent.seed(series, n)`, every seat on AI_DIFFICULTY.easy
/// with a `build_ai_deck` deck, the AI team acting through `ai` at `budget` and the other through
/// `opponent`'s policy, each on its own stream. A refused action is replaced by the random policy's and
/// counted in `rejected`; a game no seat sends anything in stops unfinished.
pub fn duos_gate_game_with(
    n: usize,
    series: &str,
    opponent: DuosOpponent,
    budget: SearchBudget,
    ai: DuosGateDecider,
) -> DuosGateGame {
    let seed = opponent.seed(series, n);
    let subject = duos_gate_subject(n);
    let mut state = duos_begin(&duos_create(&duos_gate_options(&seed, subject))).state;
    let mut rngs: [Rng; 4] = DUOS_SEATS.map(|seat| Rng::new(&format!("{seed}:ctl:{seat}"), 0));

    let mut actions = 0usize;
    let mut rejected = 0usize;
    let mut ai_rejected = 0usize;
    let mut fallbacks = 0usize;
    let mut sim_panics = 0usize;
    let mut first_sim_panic: Option<DuosSimPanic> = None;
    while state.result.is_none() && actions < DUOS_GATE_MAX_ACTIONS {
        // The first listed seat that sends something acts; an AI seat that owes nothing (it waits on
        // another seat's prompt in its duel) lets the next one go.
        let mut picked: Option<(DuosSeat, usize, DuosActionBody)> = None;
        for seat in duos_seats_to_act(&state) {
            let slot = gate_slot(seat);
            let chosen = if seat.team() == subject {
                let mut options = AiOptions::with_budget(rngs[slot].clone(), budget);
                let decided = ai(&state, seat, &mut options);
                rngs[slot] = options.rng;
                if let Some(decision) = &decided {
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
                }
                decided.map(|decision| decision.body)
            } else {
                opponent.action(&state, seat, &mut rngs[slot])
            };
            if let Some(chosen) = chosen {
                picked = Some((seat, slot, chosen));
                break;
            }
        }
        let Some((seat, slot, chosen)) = picked else {
            break;
        };

        let nonce = format!("g{actions}");
        let reduced = duos_reduce(
            &state,
            &DuosAction {
                seat,
                nonce: nonce.clone(),
                body: chosen,
            },
        );
        let next = if reduced.error.is_none() {
            reduced.state
        } else {
            rejected += 1;
            if seat.team() == subject {
                ai_rejected += 1;
            }
            let Some(replacement) = duos_random_action(&state, seat, &mut rngs[slot]) else {
                break;
            };
            let retried = duos_reduce(
                &state,
                &DuosAction {
                    seat,
                    nonce,
                    body: replacement,
                },
            );
            if retried.error.is_some() {
                break;
            }
            retried.state
        };
        state = next;
        actions += 1;
    }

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
    }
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
