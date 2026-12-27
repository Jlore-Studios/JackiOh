//! Jlarna's credit line (R1223–R1225, Meditative #89): a `credit_line` card lets its controller overspend,
//! owing at most the limit. A turn's debt splits into instalments, one per later refresh; one finding too
//! little is forgiven the rest (R1224). Debt outlives the lender; lenders share a line.

use crate::catalog::def_of;
use crate::state::{CardInstance, EngineError, GameState, PlayerState};
use crate::wire::PlayerId;

/// A credit line's limit and instalments a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreditTerms {
    pub limit: i32,
    pub instalments: i32,
}

/// R1223: the line on this field (carried Units lend, R446, R1824000): the largest `credit` and instalments,
/// via `declared_or` (Degrade, Upgrade).
pub fn credit_terms(state: &GameState, player: PlayerId) -> Option<CreditTerms> {
    let mut limit: Option<i32> = None;
    let mut instalments: Option<i32> = None;
    for card in crate::zones::acting_with(
        state,
        player,
        crate::zones::StandingAt::ItsLane,
        crate::texts::Feature::credit_line,
    ) {
        if !crate::subsystems::activate::is_acting_on_field(state, card) {
            continue;
        }
        let flags = crate::scripts::flags_of(state, card);
        let Some(line) = flags.credit_line else {
            continue;
        };
        let line = crate::params::declared_or(state, card, "credit", line);
        limit = Some(limit.unwrap_or(line).max(line));
        let parts =
            crate::params::declared_or(state, card, "instalments", flags.credit_instalments.unwrap_or(1))
                .max(1);
        instalments = Some(instalments.unwrap_or(parts).max(parts));
    }
    match (limit, instalments) {
        (Some(limit), Some(instalments)) => Some(CreditTerms { limit, instalments }),
        _ => None,
    }
}

/// R1223: everything this player owes, the schedule's sum.
pub fn owed_mana_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .owed_instalments
        .as_ref()
        .map(|owed| owed.iter().sum())
        .unwrap_or(0)
}

/// R1223: the limit less what they owe.
pub fn credit_available(state: &GameState, player: PlayerId) -> i32 {
    match credit_terms(state, player) {
        Some(terms) => (terms.limit - owed_mana_of(state, player)).max(0),
        None => 0,
    }
}

/// R1223: mana plus remaining credit, the one affordability check.
pub fn spendable_mana(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].mana.current + credit_available(state, player)
}

/// R3548004: whether `player` can pay `due` (credit counted, R1223; infinite mana pays all). Walks the field
/// only on a shortfall.
pub fn can_pay(state: &GameState, player: PlayerId, due: i32) -> bool {
    due <= spendable_mana(state, player) || crate::mana::has_infinite_mana(state, player)
}

/// R979000: why the price is unaffordable, in §10.5 step 1's words; the seat is the card's holder. R1180004:
/// a play its health price reaches takes no mana.
pub fn why_unaffordable(state: &GameState, card: &CardInstance, cost: i32) -> Result<(), EngineError> {
    let holder = match card.zone {
        crate::wire::Zone::Hand { player } => player,
        _ => card.controller,
    };
    if can_pay(state, holder, crate::mana::mana_due_now(state, card, cost)) {
        return Ok(());
    }
    Err(EngineError::new(format!(
        "{} costs {cost}, more than your mana",
        def_of(Some(state), &card.def_id).name
    )))
}

/// R1223: split a debt into `parts` near-even instalments, larger first.
pub fn split_debt(total: i32, parts: i32) -> Vec<i32> {
    if parts <= 0 {
        return Vec::new();
    }
    let total = total.max(0);
    let base = total.div_euclid(parts);
    let extra = total.rem_euclid(parts);
    (0..parts)
        .map(|index| if index < extra { base + 1 } else { base })
        .collect()
}

/// Drop trailing zeros; empty is `None`, so a creditless game hashes as before.
fn trim(schedule: Vec<i32>) -> Option<Vec<i32>> {
    let mut schedule = schedule;
    while schedule.last() == Some(&0) {
        schedule.pop();
    }
    if schedule.is_empty() { None } else { Some(schedule) }
}

/// R1223: pay `amount`, borrowing the shortfall up to the limit; returns what was borrowed. A turn's debt
/// stays one. R3548004: infinite mana pays 0.
pub fn pay_mana(state: &mut GameState, player: PlayerId, amount: i32) -> i32 {
    if amount > 0 && crate::mana::has_infinite_mana(state, player) {
        return 0;
    }
    let current = state.players[player].mana.current;
    if amount <= current {
        crate::mana::spend_mana(&mut state.players[player], amount);
        return 0;
    }
    let Some(terms) = credit_terms(state, player) else {
        crate::mana::spend_mana(&mut state.players[player], amount);
        return 0;
    };
    let borrow = (amount - current).min(credit_available(state, player)).max(0);
    state.players[player].mana.current = 0;
    if borrow == 0 {
        return 0;
    }
    let old_borrowed = state.players[player].turn_log.mana_borrowed.unwrap_or(0);
    let old_parts = state.players[player].turn_log.borrowed_parts.unwrap_or(0);
    let old_split = split_debt(old_borrowed, old_parts);
    let new_split = split_debt(old_borrowed + borrow, terms.instalments);
    let schedule = state.players[player].owed_instalments.clone().unwrap_or_default();
    let width = schedule.len().max(new_split.len());
    let mut next = Vec::with_capacity(width);
    for index in 0..width {
        let held = schedule.get(index).copied().unwrap_or(0);
        let old = old_split.get(index).copied().unwrap_or(0);
        let new = new_split.get(index).copied().unwrap_or(0);
        next.push(held - old + new);
    }
    state.players[player].owed_instalments = trim(next);
    state.players[player].turn_log.mana_borrowed = Some(old_borrowed + borrow);
    state.players[player].turn_log.borrowed_parts = Some(terms.instalments);
    borrow
}

/// R1224: take the next instalment off a refresh (floored at 0, the rest forgiven); it is the log's
/// `mana_locked`.
pub fn take_instalment(side: &mut PlayerState) {
    let Some(mut schedule) = side.owed_instalments.clone() else {
        return;
    };
    if schedule.is_empty() {
        side.owed_instalments = None;
        return;
    }
    let due = schedule.remove(0).max(0);
    let taken = due.min(side.mana.current).max(0);
    side.mana.current -= taken;
    side.turn_log.mana_locked = if taken > 0 { Some(taken) } else { None };
    side.owed_instalments = trim(schedule);
}

/// R1225: whether a face that Tributes on an unused line acts here; the view shows line use only then.
pub fn lapsing_face_acts(state: &GameState, player: PlayerId) -> bool {
    !lapsing_faces(state, player).is_empty()
}

/// R1225: the `credit_lapses` cards to Tribute at end of turn; none if the player borrowed.
pub fn credit_lapsing(state: &GameState, player: PlayerId) -> Vec<String> {
    if state.players[player].turn_log.mana_borrowed.unwrap_or(0) > 0 {
        return Vec::new();
    }
    lapsing_faces(state, player)
}

/// The acting `credit_lapses` cards here (carried ones too, R446, R1824000); the AI's placeholder (R185)
/// lapses nothing.
fn lapsing_faces(state: &GameState, player: PlayerId) -> Vec<String> {
    let mut out = Vec::new();
    for card in crate::zones::acting_with(
        state,
        player,
        crate::zones::StandingAt::ItsLane,
        crate::texts::Feature::credit_lapses,
    ) {
        if crate::catalog::find_def(Some(state), &card.def_id).is_none()
            || !crate::subsystems::activate::is_acting_on_field(state, card)
        {
            continue;
        }
        if crate::scripts::flags_of(state, card).credit_lapses == Some(true) {
            out.push(card.id.clone());
        }
    }
    out
}
