//! The Trade in the AI's search (R1838003, R4154400, R7403000): a dead card's only. Meditative #98 Showdown,
//! Tradable, which the AI cannot play at 0 mana; Mr. Vanilla and Stockpile.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, is_legal, register_cards};

const SHOWDOWN: &str = "meditative-098";
const LIBRARY: &[&str] = &[
    "core-008", "core-005", "core-011", "core-019", "core-025", "core-020",
];

fn board(seed: &str) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "mana": 0, "hand": [SHOWDOWN, "core-005"], "library": LIBRARY },
        "p2": { "hand": ["core-005"], "field": ["core-008"], "library": LIBRARY },
    }))
    .state()
    .clone()
}

#[test]
fn r1838003_a_dead_cards_trade_is_a_candidate_before_end_turn() {
    let state = dead_board("ai-trade-candidates", 1);
    let trade = ActionBody::Trade {
        instance_id: double_header_of(&state).id,
    };
    let candidates = candidate_actions(&state, AI, Prices::NONE);
    let at = candidates
        .iter()
        .position(|action| *action == trade)
        .expect("the Trade is a candidate");
    let end = candidates
        .iter()
        .position(|action| *action == ActionBody::EndTurn)
        .expect("End Turn is a candidate");
    assert!(at < end, "the Trade is tried before End Turn: {candidates:?}");
}

#[test]
fn r1838003_the_ai_answers_a_turn_with_a_trade_on_offer_with_a_legal_action() {
    let state = board("ai-trade-decide");
    for k in ["ai-trade-k1", "ai-trade-k2"] {
        let decision = decide(&state, AI, &mut ai_options(k, AI_BUDGET)).expect("a decision");
        assert!(
            is_legal(&state, AI, &decision.action),
            "{k}: {:?}",
            decision.action
        );
        assert_ne!(decision.reason, DecisionReason::Fallback, "{k}");
        assert_eq!(decision.stats.sim_panics, 0, "{k}");
    }
}

#[test]
fn r1838003_the_card_a_trade_would_draw_never_changes_the_decision() {
    let a = dead_board("ai-trade-hidden", 1);
    let mut b = a.clone();
    b.players[AI].library.reverse();
    assert_ne!(
        a.players[AI].library.first().map(|card| card.def_id.clone()),
        b.players[AI].library.first().map(|card| card.def_id.clone()),
        "the two decks would deal a Trade different cards"
    );
    for k in ["ai-trade-k1", "ai-trade-k2", "ai-trade-k3"] {
        assert_eq!(
            decide(&a, AI, &mut ai_options(k, AI_BUDGET)),
            decide(&b, AI, &mut ai_options(k, AI_BUDGET)),
            "{k}"
        );
    }
}

const DOUBLE_HEADER: &str = "meditative-011";

/// The AI's turn holding Double Header and a Mr. Vanilla with 1 mana, at `max` crystals; the human's Mr.
/// Vanilla on the field. At 1 crystal neither this turn's nor the next refresh's pay for Double Header.
fn dead_board(seed: &str, max: i32) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
        "p1": { "mana": 1, "hand": [DOUBLE_HEADER, "core-008"], "library": LIBRARY },
        "p2": { "hand": ["core-005"], "field": ["core-008"], "library": LIBRARY },
    }))
    .state()
    .clone();
    // The refreshes set the maximum from the crystal count (R1854003): the next refresh brings `max` + 1.
    let side = &mut state.players[AI];
    side.turns_started += max - jackioh_engine::mana_crystal_count(side);
    side.mana.max = max;
    state
}

fn double_header_of(state: &GameState) -> CardInstance {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == DOUBLE_HEADER)
        .cloned()
        .expect("Double Header in the AI's hand")
}

#[test]
fn r4154400_a_tradable_card_no_coming_crystals_pay_for_counts_at_a_discount() {
    let dead = dead_board("ai-trade-dead-eval", 1);
    let header = double_header_of(&dead);
    assert!(dead_in_hand(&dead, AI, &header));
    let blind = EvalWeights {
        dead_tradable_discount: 0.0,
        ..AI_EVAL
    };
    let score = |state: &GameState, w: &EvalWeights| evaluate(state, AI, NextSwing::Enemy, w);
    let cost =
        f64::from(jackioh_engine::own_cost(&dead, &header).expect("a cost")).min(AI_EVAL.hand_cost_cap);
    let price = AI_EVAL.hand_card + AI_EVAL.hand_per_cost * cost;
    let lost = score(&dead, &blind) - score(&dead, &AI_EVAL);
    assert!(
        (lost - AI_EVAL.dead_tradable_discount * price).abs() < 1e-9,
        "{lost} vs {}",
        AI_EVAL.dead_tradable_discount * price
    );
    let live = dead_board("ai-trade-dead-eval", 4);
    assert!(!dead_in_hand(&live, AI, &double_header_of(&live)));
    assert_eq!(score(&live, &blind), score(&live, &AI_EVAL));
}

#[test]
fn r4154400_r7403000_a_dead_cards_trade_is_tried_before_the_plays_and_a_live_ones_not_at_all() {
    let position_of = |state: &GameState| {
        let header = double_header_of(state).id;
        let candidates = candidate_actions(state, AI, Prices::NONE);
        let trade = candidates
            .iter()
            .position(|action| matches!(action, ActionBody::Trade { instance_id } if *instance_id == header));
        let play = candidates
            .iter()
            .position(|action| matches!(action, ActionBody::Play { .. }))
            .expect("a play is a candidate");
        (trade, play)
    };
    let (trade, play) = position_of(&dead_board("ai-trade-dead-order", 1));
    assert!(
        trade.expect("the Trade is a candidate") < play,
        "the dead card's Trade first"
    );
    let (trade, _) = position_of(&dead_board("ai-trade-dead-order", 4));
    assert_eq!(trade, None, "a card the next refresh pays for is kept");
}

#[test]
fn r4154400_the_ai_trades_a_card_it_cannot_play_before_its_turn_after_next() {
    let state = dead_board("ai-trade-dead-turn", 1);
    let header = double_header_of(&state).id;
    for k in ["ai-trade-dead-k1", "ai-trade-dead-k2"] {
        let turn = play_ai_turn(&state, AI, &mut ai_options(k, AI_BUDGET));
        assert!(
            turn.decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Trade { instance_id } if *instance_id == header)
            ),
            "{k}: {:?}",
            turn.decisions.iter().map(|decision| &decision.action).collect::<Vec<_>>()
        );
    }
}

/// R4812000: `state` with the AI's crystal count the refreshes set the maximum from (R1854003) at `crystals`,
/// `perm_mod` on its maximum for the rest of the game, `stolen` crystals past the cap (R4331001) and Double
/// Header's cost moved by `cost_mod`, the maximum set as the engine sets it (`max_mana_for`).
fn lowered(state: &GameState, crystals: i32, perm_mod: i32, stolen: i32, cost_mod: i32) -> GameState {
    raised(state, crystals, perm_mod, stolen, cost_mod, 0)
}

/// R5223000: `lowered` with the AI's cap raised by `raise` (R5237003, FvH #18).
fn raised(
    state: &GameState,
    crystals: i32,
    perm_mod: i32,
    stolen: i32,
    cost_mod: i32,
    raise: i32,
) -> GameState {
    let mut state = state.clone();
    let side = &mut state.players[AI];
    side.turns_started += crystals - jackioh_engine::mana_crystal_count(side);
    side.mana.perm_mod = perm_mod;
    side.mana_cap_bonus = Some(raise).filter(|raise| *raise != 0);
    side.stolen_mana_crystals = Some(stolen).filter(|stolen| *stolen != 0);
    side.mana.max = jackioh_engine::max_mana_for(side);
    side.mana.current = side.mana.current.min(side.mana.max);
    side.hand
        .iter_mut()
        .find(|card| card.def_id == DOUBLE_HEADER)
        .expect("Double Header in the AI's hand")
        .cost_mod = cost_mod;
    state
}

fn next_refresh(state: &GameState) -> i32 {
    let mut next = state.players[AI].clone();
    next.turns_started += 1;
    jackioh_engine::max_mana_for(&next)
}

#[test]
fn r4812000_a_maximum_lowered_for_the_rest_of_the_game_at_the_cap_never_pays_for_a_dead_card() {
    // "Lose 1 mana for the rest of the game" (S+ #95 JC Backed, S+ #82 Endless Expedition) at the cap.
    let state = lowered(&dead_board("ai-trade-lowered", 1), 6, -1, 0, 0);
    let header = double_header_of(&state);
    assert_eq!(state.players[AI].mana.max, 4);
    assert_eq!(
        next_refresh(&state),
        4,
        "the maximum stays at 4 for the rest of the game"
    );
    assert_eq!(jackioh_engine::own_cost(&state, &header), Some(5));
    assert!(jackioh_engine::is_tradable(&state, &header));
    assert!(
        dead_in_hand(&state, AI, &header),
        "R4812000: its (5) is above the 4 its next refresh brings"
    );
}

#[test]
fn r4812000_crystals_stolen_past_the_cap_leave_the_next_refresh_growing() {
    let state = lowered(&dead_board("ai-trade-stolen", 1), 3, 0, 2, 1);
    let header = double_header_of(&state);
    assert_eq!(state.players[AI].mana.max, 5);
    assert_eq!(next_refresh(&state), 6);
    assert_eq!(jackioh_engine::own_cost(&state, &header), Some(6));
    assert!(
        !dead_in_hand(&state, AI, &header),
        "R4812000: the 6 its next refresh brings pays for its (6)"
    );
}

#[test]
fn r4812000_the_dead_reading_agrees_with_the_engines_next_refresh() {
    let base = dead_board("ai-trade-grid", 1);
    for crystals in 1..=8 {
        for perm_mod in [0, -1, -2] {
            for stolen in [0, 1, 2] {
                for cost_mod in [-2, -1, 0, 1, 2] {
                    for raise in [0, 1, 2] {
                        // §2.3 floors a negative maximum at 0: unmodelled (R4812000).
                        if crystals.min(jackioh_engine::config::MAX_MANA + raise) + stolen + perm_mod < 0 {
                            continue;
                        }
                        let state = raised(&base, crystals, perm_mod, stolen, cost_mod, raise);
                        let header = double_header_of(&state);
                        let cost = jackioh_engine::own_cost(&state, &header).expect("a cost");
                        assert_eq!(
                            dead_in_hand(&state, AI, &header),
                            cost > next_refresh(&state),
                            "{crystals} crystals, {perm_mod} for the game, {stolen} stolen, cap raised {raise}, \
                             cost {cost}"
                        );
                    }
                }
            }
        }
    }
}

/// R5223000: FvH #18 raised the AI's cap by 2, so 6 crystals of its own stand under the raised cap of 7 and
/// the next refresh brings 7, which pays for a (7) Double Header (unraised, the card was dead).
#[test]
fn r5223000_a_cap_raised_for_the_rest_of_the_game_keeps_the_next_refresh_growing() {
    let state = raised(&dead_board("ai-trade-raised", 1), 6, 0, 0, 2, 2);
    let header = double_header_of(&state);
    assert_eq!(state.players[AI].mana.max, 6);
    assert_eq!(jackioh_engine::mana_cap_of(&state.players[AI]), 7);
    assert_eq!(next_refresh(&state), 7);
    assert_eq!(jackioh_engine::own_cost(&state, &header), Some(7));
    assert!(jackioh_engine::is_tradable(&state, &header));
    assert!(
        !dead_in_hand(&state, AI, &header),
        "R5223000: the 7 its next refresh brings pays for its (7)"
    );
}

const MANA_WELL: &str = "core-006";

/// R7403000: the AI's turn `turn` with `mana` crystals, holding Mana Well and `other`.
fn live_board(turn: i32, mana: i32, other: &str) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-live-trade",
        "active": "p1",
        "turn": turn,
        "p1": { "hand": [MANA_WELL, other], "mana": mana, "library": LIBRARY },
        "p2": { "hand": ["core-005"], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn mana_well_trade(state: &GameState) -> ActionBody {
    let card = state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == MANA_WELL);
    ActionBody::Trade {
        instance_id: card.expect("Mana Well in hand").id.clone(),
    }
}

#[test]
fn r7403000_a_live_tradable_cards_trade_is_legal_and_no_candidate() {
    let state = live_board(3, 2, "stand-in (2) 2/2");
    let trade = mana_well_trade(&state);
    assert!(is_legal(&state, AI, &trade));
    assert!(!candidate_actions(&state, AI, Prices::NONE).contains(&trade));
    assert!(!root_candidate_actions(&state, AI, Prices::NONE).contains(&trade));
}

#[test]
fn r7403000_the_ai_keeps_a_tradable_card_it_can_cast_next_turn() {
    for (turn, mana, other) in [(3, 2, "stand-in (2) 2/2"), (1, 1, "stand-in (1) 1/1")] {
        let start = live_board(turn, mana, other);
        let trade = mana_well_trade(&start);
        for k in ["ai-live-k1", "ai-live-k2", "ai-live-k3"] {
            let mut options = ai_options(k, AI_BUDGET);
            let mut state = start.clone();
            let mut actions = Vec::new();
            while state.active == AI && state.result.is_none() && actions.len() < 8 {
                let decision = decide(&state, AI, &mut options).expect("a decision");
                state = super::support::act(&state, AI, &decision.action);
                actions.push(decision.action);
            }
            assert!(!actions.contains(&trade), "turn {turn}, {k}: {actions:?}");
            assert!(
                actions
                    .iter()
                    .any(|action| matches!(action, ActionBody::Play { .. })),
                "turn {turn}, {k}: {actions:?}"
            );
        }
    }
}

mod r10232011_cataclysm_black {
    use super::*;

    const CLEAR: &str = "vainglorious-001";
    const VANILLA: &str = "core-008";
    /// VG #3 3-Mans Truther, "Cast on Discard".
    const DISCARDED: &str = "vainglorious-003";

    fn traded(hand: &[&str], health: i32, enemies: &[&str]) -> bool {
        register_cards();
        let mut held = vec![CLEAR];
        held.extend(hand);
        let state = scenario(json!({
            "seed": "r10232011",
            "p1": { "mana": 6, "health": health, "hand": held, "library": LIBRARY },
            "p2": { "hand": [VANILLA], "field": enemies, "library": LIBRARY },
        }))
        .state()
        .clone();
        let clear = state.players[AI].hand.iter().find(|card| card.def_id == CLEAR);
        let clear = clear.cloned().expect("Cataclysm Black in the AI's hand");
        let dead = dead_in_hand(&state, AI, &clear);
        let offered = candidate_actions(&state, AI, Prices::NONE)
            .iter()
            .any(|action| matches!(action, ActionBody::Trade { instance_id } if *instance_id == clear.id));
        assert_eq!(offered, dead);
        dead
    }

    #[test]
    fn r10232011_the_ai_trades_it_unless_it_wants_it_cast() {
        assert!(
            traded(&[VANILLA; 4], 30, &[VANILLA]),
            "a hand worth keeping, no danger"
        );
        assert!(!traded(&[VANILLA], 30, &[VANILLA]), "very few cards to lose");
        assert!(
            !traded(&[VANILLA; 4], 1, &[VANILLA]),
            "their board kills it next turn"
        );
        assert!(
            traded(&[DISCARDED, VANILLA, VANILLA, VANILLA], 30, &[VANILLA]),
            "one Cast on Discard is not a lot"
        );
        assert!(
            !traded(&[DISCARDED, DISCARDED, DISCARDED, VANILLA], 30, &[VANILLA]),
            "its discard casts three"
        );
    }
}

mod r10742010_fufuka {
    use super::*;

    const FUFUKA: &str = "vaingloriousplus-010";
    /// A (1) Unit and a (3) one.
    const SMALL: &str = "core-008";
    const LARGE: &str = "core-019";

    fn traded(field: &[&str]) -> bool {
        register_cards();
        let state = scenario(json!({
            "seed": "r10742010",
            "p1": { "mana": 3, "hand": [FUFUKA, SMALL], "field": field, "library": LIBRARY },
            "p2": { "hand": [SMALL], "field": [LARGE], "library": LIBRARY },
        }))
        .state()
        .clone();
        let card = state.players[AI].hand.iter().find(|card| card.def_id == FUFUKA);
        let card = card.cloned().expect("Fufuka in the AI's hand");
        let offered = candidate_actions(&state, AI, Prices::NONE)
            .iter()
            .any(|action| matches!(action, ActionBody::Trade { instance_id } if *instance_id == card.id));
        assert_eq!(offered, dead_in_hand(&state, AI, &card));
        offered
    }

    #[test]
    fn r10742010_the_ai_trades_it_with_no_unit_of_its_own_worth_bringing_back() {
        assert!(traded(&[]), "no Unit, the enemy's own no reason to keep it");
        assert!(traded(&[SMALL]), "a (1) Unit");
        assert!(!traded(&[SMALL, LARGE]), "a (3) Unit");
    }

    #[test]
    fn r10742010_its_turn_trades_it_with_no_units_out() {
        register_cards();
        let state = scenario(json!({
            "seed": "r10742010-turn",
            "p1": { "mana": 1, "hand": [FUFUKA], "library": LIBRARY },
            "p2": { "hand": [SMALL], "field": [LARGE], "library": LIBRARY },
        }))
        .state()
        .clone();
        let card = state.players[AI].hand[0].id.clone();
        let turn = play_ai_turn(&state, AI, &mut ai_options("r10742010-turn", AI_BUDGET));
        assert!(
            turn.decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Trade { instance_id } if *instance_id == card)
            ),
            "{:?}",
            turn.decisions.iter().map(|decision| &decision.action).collect::<Vec<_>>()
        );
    }
}
