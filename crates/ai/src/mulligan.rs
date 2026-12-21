//! The AI's mulligan (SPEC §2.1, §9.9): send back everything costing more than AI_MULLIGAN.keepMaxCost plus
//! the seat's mana bonus, within its mana cap (`mulligan_keep_bound`, R2977000), and keep the cheap ones to
//! AI_MULLIGAN_CURVE's curve (#993, `mulligan_keep_curved`), ranked by the evaluation's price of a card in
//! hand (R4110000), less the cheap cards the first turn's holds would keep unplayed (R8583000). The answer is
//! R9-shaped (the ids kept). A card's cost here is its `mulligan_cost` (R3936000); the greedy baseline's
//! `mulligan_keep` reads mana alone.

use jackioh_engine::config::OPENING_COINS;
use jackioh_engine::{
    CardDef, CardInstance, GameState, PlayerId, find_def, handicap_of, mana_cap_of, query_cost,
    tribute_cost_of,
};

use crate::candidates::sent_back_at_mulligan;
use crate::config::{AI_EVAL, AI_MULLIGAN_TRIBUTE_ALLOWANCE, AiMulliganCurve};
use crate::evaluate::hand_card_value;

/// R9-shaped: the instance ids to keep: every hand card with queryCost <= keepMaxCost, mana alone: the greedy
/// baseline's keep, at its frozen GREEDY_MULLIGAN bound, which no mana bonus (R2977000) or Tribute moves.
pub fn mulligan_keep(state: &GameState, seat: PlayerId, keep_max_cost: i32) -> Vec<String> {
    kept_by(state, seat, keep_max_cost, |_, def| query_cost(def))
}

fn kept_by(
    state: &GameState,
    seat: PlayerId,
    keep_max_cost: i32,
    cost: impl Fn(&CardInstance, &CardDef) -> i32,
) -> Vec<String> {
    let kept = |card: &&CardInstance| {
        find_def(Some(state), &card.def_id).is_some_and(|def| cost(card, def) <= keep_max_cost)
    };
    let hand = state.players[seat].hand.iter();
    hand.filter(kept).map(|card| card.id.clone()).collect()
}

/// R2977000: the dearest card `seat`'s mulligan keeps by the plain rule. `keep_max_cost` is a no-bonus seat's
/// bound; the seat's `mana_bonus` (R181) moves it up by that much, never past its mana cap (the engine's
/// `mana_cap_of`, R5223000) or below 0. It reads the seat's handicap, never its tier.
pub fn mulligan_keep_bound(state: &GameState, seat: PlayerId, keep_max_cost: i32) -> i32 {
    let side = &state.players[seat];
    keep_max_cost
        .saturating_add(handicap_of(side).mana_bonus)
        .min(mana_cap_of(side))
        .max(0)
}

/// R3936000: what a hand card costs the AI's mulligan: its mana cost, or, while it asks for X units to
/// sacrifice (§6.3 Tribute X, R386, R1841003), the larger of that and X plus AI_MULLIGAN_TRIBUTE_ALLOWANCE.
pub fn mulligan_cost(state: &GameState, card: &CardInstance, def: &CardDef) -> i32 {
    let cost = query_cost(def);
    let tribute = tribute_cost_of(state, card);
    if tribute <= 0 {
        return cost;
    }
    cost.max(tribute.saturating_add(AI_MULLIGAN_TRIBUTE_ALLOWANCE))
}

/// R2977000, R3936000, R4110000: exactly the hand cards whose `mulligan_cost` is at most `keep_max_cost`.
pub fn mulligan_keep_plain(state: &GameState, seat: PlayerId, keep_max_cost: i32) -> Vec<String> {
    kept_by(state, seat, keep_max_cost, |card, def| {
        mulligan_cost(state, card, def)
    })
}

/// #993: filters `mulligan_keep_plain`'s cards (priced by `mulligan_cost`, R3936000) to `curve`, ranked by
/// `hand_card_value` under AI_EVAL (R4110000): caps first-turn plays and requires early curve targets
/// accounting for bonus mana (R181) and The Coin (R244). `keep_max_cost` is a no-bonus seat's bound;
/// `mulligan_keep_bound` raises it by the mana bonus first (R2977000). R8583000: before the curve ranks
/// them, the cheap cards `candidates::sent_back_at_mulligan` names go back (a last resort, a doomed Gullible
/// Treatler, an unsupported Old Grum), so none fills a one-drop slot or counts as the early play. The
/// switch off (`curve.on` false) keeps `mulligan_keep_plain` whole.
pub fn mulligan_keep_curved(
    state: &GameState,
    seat: PlayerId,
    keep_max_cost: i32,
    curve: &AiMulliganCurve,
) -> Vec<String> {
    let keep_max_cost = mulligan_keep_bound(state, seat, keep_max_cost);
    let plain = mulligan_keep_plain(state, seat, keep_max_cost);
    if !curve.on {
        return plain;
    }
    let side = &state.players[seat];
    let within: Vec<&CardInstance> = side.hand.iter().filter(|card| plain.contains(&card.id)).collect();
    let mut cheap: Vec<(&str, i32, f64)> = Vec::new();
    for &card in &within {
        // R8583000: a card the first turn's holds would keep unplayed goes back before the curve ranks.
        if sent_back_at_mulligan(state, seat, card, &within) {
            continue;
        }
        let Some(def) = find_def(Some(state), &card.def_id) else {
            continue;
        };
        cheap.push((
            card.id.as_str(),
            mulligan_cost(state, card, def),
            hand_card_value(state, card, &AI_EVAL),
        ));
    }
    // R4110000: best first by the price of a card in hand; the sort is stable, so ties keep hand order.
    cheap.sort_by(|a, b| b.2.total_cmp(&a.2));

    let mut held: Vec<(&str, i32)> = Vec::new();
    let mut first_turn = 0;
    for &(id, cost, _) in &cheap {
        if cost <= curve.first_turn_max_cost {
            if first_turn == curve.max_first_turn {
                continue;
            }
            first_turn += 1;
        }
        held.push((id, cost));
    }

    let coins = OPENING_COINS.get(seat.seat()).copied().unwrap_or(0);
    let early_max_cost = curve
        .early_turn
        .saturating_add(handicap_of(side).mana_bonus)
        .saturating_add(coins);
    if !held.iter().any(|&(_, cost)| cost <= early_max_cost) {
        held.sort_by_key(|&(_, cost)| cost);
        held.truncate(curve.keep_without_early);
    }

    plain
        .into_iter()
        .filter(|id| held.iter().any(|&(kept, _)| kept == id))
        .collect()
}
