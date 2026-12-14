//! Spells whose payoff is the plays they make possible (#7320).
//!
//! R7320000: Core #78 /fullsend (Replenish 3, every card (1) less this turn, the hand exiled at the end of
//! the turn) and FvH #3 KY's Pocket Galaxy (every card in hand and deck now costs (2); its Radiant face
//! Replenishes all) sit in `AI_SEARCH.discount_def_ids`, so a child that cast one is played on beside the
//! beam's best (R4595002) though a play that adds a unit outranks it a step in.
//!
//! R7320001: an own hand card's `costOverride` counts in its hand value as a `costMod` of the same crystals
//! does, and one on an own library card is a mark `library_marks_worth` reads (R5455000), so the hand Pocket
//! Galaxy's base face leaves (dearer or cheaper) reads on the turn it is cast.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, close, register_cards};

const FULLSEND: &str = "core-078";
const GALAXY: &str = "felinorsvshumans-003";
const ONE: &str = "stand-in (1) 1/1";
const THREE_THREE: &str = "stand-in (2) 3/3";
const SEVEN_SEVEN: &str = "stand-in (4) 7/7";
const TWO_TWO: &str = "stand-in (1) 2/2";
const WALL: &str = "stand-in (1) 0/1";
const SPELL: &str = "stand-in (4) Spell";
const CURSORS: u32 = 3;

/// Turn 9, the AI (p1) active with `own` (a library of (1) 1/1s unless it names one), the opponent with a
/// (1) 1/1 in hand and a library of them.
fn board(own: Value) -> GameState {
    register_cards();
    let mut own = own;
    if own.get("library").is_none() {
        own["library"] = json!([ONE, ONE, ONE, ONE]);
    }
    scenario(json!({
        "seed": "r7320000",
        "active": "p1",
        "turn": 9,
        "p1": own,
        "p2": { "hand": [ONE], "library": [ONE, ONE, ONE, ONE] },
    }))
    .state()
    .clone()
}

fn plays(action: &ActionBody, card: &str) -> bool {
    matches!(action, ActionBody::Play { instance_id, .. } if instance_id == card)
}

/// The AI's decisions at `CURSORS` cursors of its full budget.
fn decisions(state: &GameState) -> Vec<Decision> {
    (0..CURSORS)
        .map(|cursor| {
            let mut options = AiOptions::with_budget(create_rng("r7320000-decide", cursor), AI_BUDGET);
            decide(state, AI, &mut options).expect("a decision")
        })
        .collect()
}

fn keys(decision: &Decision) -> Vec<String> {
    decision.line.iter().map(action_key).collect()
}

/// /fullsend beside three (2) 3/3s, 4 crystals: cast, it Replenishes 3 and the 3/3s cost (1), so all three
/// land and the hand it exiles is empty; without it two land.
fn fullsend_before_three() -> GameState {
    board(json!({ "hand": [FULLSEND, THREE_THREE, THREE_THREE, THREE_THREE], "mana": 4 }))
}

#[test]
fn r7320000_a_beam_one_line_wide_plays_on_from_fullsend() {
    let state = fullsend_before_three();
    let fullsend = state.players[AI].hand[0].id.clone();
    let narrow = SearchBudget {
        beam_width: 1,
        ..AI_BUDGET
    };
    let lines = beam_search(&state, AI, &budget_counter(), narrow, Prices::NONE);
    assert!(
        lines.iter().any(|line| {
            line.actions.first().is_some_and(|first| plays(first, &fullsend))
                && line
                    .actions
                    .iter()
                    .filter(|action| matches!(action, ActionBody::Play { .. }))
                    .count()
                    == 4
        }),
        "a line casts /fullsend and plays the three 3/3s: {:?}",
        lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
}

#[test]
fn r7320000_the_ai_casts_fullsend_first_when_its_refund_lands_its_whole_hand() {
    let state = fullsend_before_three();
    let fullsend = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(plays(&decision.action, &fullsend), "{:?}", keys(&decision));
        let landed = decision
            .line
            .iter()
            .filter(|action| matches!(action, ActionBody::Play { .. }))
            .count();
        assert_eq!(landed, 4, "/fullsend and the three 3/3s: {:?}", keys(&decision));
    }
}

/// /fullsend beside two (2) 3/3s and a (4) 7/7: cast, it lands the two 3/3s and exiles the 7/7 at the turn's
/// end; held, the two 3/3s land for the 4 crystals and /fullsend and the 7/7 stay in hand.
#[test]
fn r7320000_the_ai_holds_fullsend_when_its_end_of_turn_exile_costs_more_than_its_refund_buys() {
    let state = board(json!({ "hand": [FULLSEND, THREE_THREE, THREE_THREE, SEVEN_SEVEN], "mana": 4 }));
    let fullsend = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(
            !decision.line.iter().any(|action| plays(action, &fullsend)),
            "{:?}",
            keys(&decision)
        );
    }
}

/// Radiant KY's Pocket Galaxy beside two (4) 7/7s and three (1) 2/2s, 4 crystals: cast, it Replenishes all
/// and the 7/7s cost (2), so both land; without it one 7/7 or the 2/2s do.
#[test]
fn r7320000_the_ai_casts_radiant_pocket_galaxy_then_both_seven_sevens() {
    let state = board(json!({
        "hand": [{ "def": GALAXY, "radiant": true }, SEVEN_SEVEN, SEVEN_SEVEN, TWO_TWO, TWO_TWO, TWO_TWO],
        "mana": 4,
    }));
    let hand: Vec<String> = state.players[AI]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    for decision in decisions(&state) {
        assert!(plays(&decision.action, &hand[0]), "{:?}", keys(&decision));
        for seven in &hand[1..3] {
            assert!(
                decision.line.iter().any(|action| plays(action, seven)),
                "both 7/7s land: {:?}",
                keys(&decision)
            );
        }
    }
}

fn own_hand_card(state: &mut GameState) -> &mut CardInstance {
    &mut state.players[AI].hand[0]
}

fn worth(state: &GameState) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
}

#[test]
fn r7320001_a_cost_override_on_an_own_hand_card_reads_as_a_cost_mod_of_its_crystals() {
    let plain = board(json!({ "hand": [SPELL], "mana": 4 }));
    let mut overridden = plain.clone();
    own_hand_card(&mut overridden).cost_override = Some(2);
    let mut modded = plain.clone();
    own_hand_card(&mut modded).cost_mod = -2;
    close(worth(&overridden), worth(&modded));
    close(worth(&overridden) - worth(&plain), 2.0 * AI_EVAL.hand_cost_delta);

    let mut dearer = plain.clone();
    own_hand_card(&mut dearer).cost_override = Some(5);
    close(worth(&dearer) - worth(&plain), -AI_EVAL.hand_cost_delta);

    let mut both = plain.clone();
    own_hand_card(&mut both).cost_override = Some(2);
    own_hand_card(&mut both).cost_mod = 1;
    close(worth(&both) - worth(&plain), AI_EVAL.hand_cost_delta);

    let mut at_printed = plain.clone();
    own_hand_card(&mut at_printed).cost_override = Some(4);
    close(worth(&at_printed), worth(&plain));
}

#[test]
fn r7320001_a_cost_override_on_an_own_library_card_reads_at_the_library_share() {
    let plain = board(json!({ "hand": [SPELL], "mana": 4, "library": [SPELL, SPELL] }));
    let mut marked = plain.clone();
    marked.players[AI].library[0].cost_override = Some(2);
    assert!(
        marked.players[AI].library[0].known_as.is_some(),
        "the library card has its record"
    );
    close(
        worth(&marked) - worth(&plain),
        AI_EVAL.library_marks * 2.0 * AI_EVAL.hand_cost_delta,
    );
    let mut raised = plain.clone();
    raised.players[AI].library[0].cost_override = Some(6);
    close(
        worth(&raised) - worth(&plain),
        -AI_EVAL.library_marks * 2.0 * AI_EVAL.hand_cost_delta,
    );
}

/// Base KY's Pocket Galaxy beside two (1) 1/1s, a deck of (1) 1/1s, a full unit row and 3 crystals: cast,
/// it only raises every card to (2), so the AI holds it rather than spend the crystals on it.
#[test]
fn r7320001_the_ai_holds_pocket_galaxy_when_it_only_raises_its_cards() {
    let state = board(json!({
        "hand": [GALAXY, ONE, ONE],
        "mana": 3,
        "field": [WALL, WALL, WALL, WALL, WALL],
    }));
    let galaxy = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(
            !decision.line.iter().any(|action| plays(action, &galaxy)),
            "{:?}",
            keys(&decision)
        );
    }
}

/// Base KY's Pocket Galaxy beside a (3) 1/1 and two (4) 7/7s, a deck of (4) 7/7s and 3 crystals: cast, every
/// 7/7 costs (2), two a turn from the next; the AI casts it over the 1/1.
#[test]
fn r7320001_the_ai_casts_pocket_galaxy_over_a_weak_play_when_its_cards_are_dear() {
    let state = board(json!({
        "hand": [GALAXY, "stand-in (3) 1/1", SEVEN_SEVEN, SEVEN_SEVEN],
        "mana": 3,
        "library": [SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN],
    }));
    let galaxy = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(plays(&decision.action, &galaxy), "{:?}", keys(&decision));
    }
}
