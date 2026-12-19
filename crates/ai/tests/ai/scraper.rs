//! Scraper AI tests (C8 #4592, R4592003, R4592004, R4592005), and the reply playing the hand a Ground Truth
//! reveals (R7235000).

use jackioh_ai::observe::{HIDDEN_DEF_ID, hidden_instance_ids, redact};
use jackioh_ai::{
    AI_BUDGET, DecisionReason, Prices, create_node_counter, decide, hidden_card_ids, simulate_reply,
};
use jackioh_engine::testkit::PlayerId::P1;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, ai_options, register_cards, run_puzzle, scenario, trace};

const GROUND_TRUTH: &str = "infiniteassault-191";
const DATA_POINT: &str = "infiniteassault-170";
const PATTERN_RECOGNITION: &str = "infiniteassault-184";
const FILLER: &str = "core-005";
/// Core #44 True Strike: (1) Pierce, deal 4 to any Unit or hero.
const TRUE_STRIKE: &str = "core-044";
/// Core #8 Mr. Vanilla, a Unit with no text, standing in Ground Truth's place on the boards without one.
const VANILLA: &str = "core-008";
const STOCKPILE: &str = "core-005";
const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

#[test]
fn r4592003_a_hand_revealed_by_ground_truth_is_not_hidden_from_the_seat() {
    register_cards();
    let s = scenario(json!({
        "p1": { "field": [{ "def": GROUND_TRUTH, "lane": 1 }], "mana": 10 },
        "p2": { "hand": [FILLER, FILLER], "mana": 10 },
    }));

    let hidden = hidden_instance_ids(s.state(), P1);
    for card in s.hand(PlayerId::P2) {
        assert!(
            !hidden.contains(&card.id),
            "card {} should not be hidden when opponent hand is revealed",
            card.id
        );
    }
}

/// R7235000: the opponent's cards in `hidden_card_ids` agree with `hidden_instance_ids` on both of its
/// zones.
fn assert_agrees_with_the_observation(state: &GameState) {
    let hidden = hidden_card_ids(state, AI);
    let observed = hidden_instance_ids(state, AI);
    let side = &state.players[HUMAN];
    for card in side.hand.iter().chain(side.library.iter()) {
        assert_eq!(
            hidden.contains(&card.id),
            observed.contains(&card.id),
            "card {} ({}) is hidden from the reply exactly when the observation hides it",
            card.id,
            card.def_id
        );
    }
}

#[test]
fn r7235000_a_hand_ground_truth_reveals_is_known_to_the_reply() {
    register_cards();
    let board = |p1_field: &[&str], p2_field: &[&str]| {
        scenario(json!({
            "p1": { "field": p1_field, "library": LIBRARY },
            "p2": { "field": p2_field, "hand": [TRUE_STRIKE, FILLER], "library": LIBRARY },
        }))
    };

    let revealed = board(&[GROUND_TRUTH], &[]);
    let hidden = hidden_card_ids(revealed.state(), AI);
    assert_eq!(revealed.hand(HUMAN).len(), 2);
    for card in revealed.hand(HUMAN) {
        assert!(
            !hidden.contains(&card.id),
            "{} is revealed, not hidden",
            card.def_id
        );
    }
    let library = &revealed.state().players[HUMAN].library;
    assert!(!library.is_empty());
    for card in library {
        assert!(
            hidden.contains(&card.id),
            "the library card {} stays hidden",
            card.def_id
        );
    }
    assert_agrees_with_the_observation(revealed.state());

    let unrevealed = board(&[VANILLA], &[]);
    let hidden = hidden_card_ids(unrevealed.state(), AI);
    for card in unrevealed.hand(HUMAN) {
        assert!(
            hidden.contains(&card.id),
            "{} is hidden without a Ground Truth",
            card.def_id
        );
    }
    assert_agrees_with_the_observation(unrevealed.state());

    // The enemy's Ground Truth reveals the AI's hand to the enemy, not the enemy's to the AI.
    let enemy = board(&[], &[GROUND_TRUTH]);
    let hidden = hidden_card_ids(enemy.state(), AI);
    for card in enemy.hand(HUMAN) {
        assert!(
            hidden.contains(&card.id),
            "{} is hidden under an enemy Ground Truth",
            card.def_id
        );
    }
    assert_agrees_with_the_observation(enemy.state());
}

/// R5865300: the cards of the opponent's hand revealed one at a time are seen by the AI's observation, the
/// reply and its sampled worlds alike, and a card drawn later, or the library, is not.
#[test]
fn r5865300_a_hand_card_revealed_one_at_a_time_is_known_to_the_ai() {
    register_cards();
    let s = scenario(json!({
        "p1": { "field": [VANILLA], "library": LIBRARY },
        "p2": { "hand": [TRUE_STRIKE, FILLER, TRUE_STRIKE], "library": LIBRARY },
    }));
    let mut state = s.state().clone();
    let ids: Vec<String> = state.players[HUMAN]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    // The first and the last card were revealed; the middle one was not.
    state.players[HUMAN].revealed_hand_cards = Some(vec![ids[0].clone(), ids[2].clone()]);

    let hidden = hidden_instance_ids(&state, AI);
    assert!(
        !hidden.contains(&ids[0]) && !hidden.contains(&ids[2]),
        "a revealed card is seen"
    );
    assert!(hidden.contains(&ids[1]), "an unrevealed hand card stays hidden");
    for card in &state.players[HUMAN].library {
        assert!(
            hidden.contains(&card.id),
            "the library card {} stays hidden",
            card.def_id
        );
    }
    assert_agrees_with_the_observation(&state);

    let seen = redact(&state, AI);
    let face = |at: usize| {
        seen.players[HUMAN]
            .hand
            .iter()
            .find(|card| card.id == ids[at])
            .expect("the card is still in hand")
            .def_id
            .clone()
    };
    assert_eq!(face(0), TRUE_STRIKE, "the redacted world keeps a revealed face");
    assert_eq!(face(2), TRUE_STRIKE, "the redacted world keeps a revealed face");
    assert_eq!(
        face(1),
        HIDDEN_DEF_ID,
        "the redacted world blanks an unrevealed card"
    );
}

/// P1 on 4 health with `p1_unit` on the field and turn 9 ended; P2 holds True Strike and has its crystals.
fn ended_on_four(p1_unit: &str) -> GameState {
    register_cards();
    let s = scenario(json!({
        "seed": "ground-truth-reply",
        "active": "p1",
        "turn": 9,
        "p1": { "health": 4, "field": [p1_unit], "library": LIBRARY },
        "p2": { "hand": [TRUE_STRIKE], "library": LIBRARY },
    }));
    let ended = act(s.state(), AI, &ActionBody::EndTurn);
    assert_eq!(ended.active, HUMAN);
    ended
}

fn reply_winner(ended: &GameState) -> Option<Winner> {
    simulate_reply(
        ended,
        AI,
        &create_node_counter(40, None),
        &hidden_card_ids(ended, AI),
        Prices::NONE,
    )
    .expect("a reply")
    .result
    .map(|result| result.winner)
}

#[test]
fn r7235000_the_reply_casts_a_revealed_burn_spell_for_lethal() {
    let revealed = ended_on_four(GROUND_TRUTH);
    assert_eq!(reply_winner(&revealed), Some(Winner::from(HUMAN)));

    let unrevealed = ended_on_four(VANILLA);
    assert_eq!(reply_winner(&unrevealed), None);
}

#[test]
fn r7235000_facing_a_revealed_lethal_the_ai_heals_out_of_it() {
    let run = run_puzzle(
        "ground-truth-heal",
        json!({
            "p1": {
                "health": 4,
                "mana": 1,
                "field": [GROUND_TRUTH],
                "hand": [STOCKPILE, VANILLA],
                "library": LIBRARY,
            },
            "p2": { "hand": [TRUE_STRIKE], "library": LIBRARY },
        }),
    );
    assert!(
        run.end.players[AI].hero.health > 4,
        "the AI ends its turn above True Strike's reach: {}",
        trace(&run.turn)
    );
}

#[test]
fn r4592004_the_ai_answers_pattern_recognitions_picks() {
    register_cards();
    let mut s = scenario(json!({
        "p1": { "hand": [PATTERN_RECOGNITION], "mana": 10 },
        "p2": { "library": ["core-001", "core-008", "core-010"] },
    }));
    s.play(PATTERN_RECOGNITION, json!({}));
    assert!(s.state().pending.is_some());

    let decision = decide(s.state(), AI, &mut ai_options("scraper-pattern-1", AI_BUDGET))
        .expect("a decision on first pick");
    assert_eq!(decision.reason, DecisionReason::Prompt);
    let ActionBody::Answer {
        selection: target, ..
    } = decision.action
    else {
        panic!("expected answer action");
    };
    s.answer(serde_json::to_value(&target).unwrap());

    assert!(s.state().pending.is_some());
    let decision2 = decide(s.state(), AI, &mut ai_options("scraper-pattern-2", AI_BUDGET))
        .expect("a decision on exile pick");
    assert_eq!(decision2.reason, DecisionReason::Prompt);
    let ActionBody::Answer {
        selection: target2, ..
    } = decision2.action
    else {
        panic!("expected answer action");
    };
    s.answer(serde_json::to_value(&target2).unwrap());
    assert!(s.state().pending.is_none());
}

#[test]
fn r4592005_the_ai_answers_data_points_discover() {
    register_cards();
    let mut s = scenario(json!({
        "p1": { "hand": [DATA_POINT], "mana": 10 },
        "p2": { "library": ["core-001", "core-008", "core-010"] },
    }));
    s.play(DATA_POINT, json!({}));
    assert!(s.state().pending.is_some());

    let decision = decide(s.state(), AI, &mut ai_options("scraper-data-point", AI_BUDGET))
        .expect("a decision on discover");
    assert_eq!(decision.reason, DecisionReason::Prompt);
    let ActionBody::Answer {
        selection: target, ..
    } = decision.action
    else {
        panic!("expected answer action");
    };
    s.answer(serde_json::to_value(&target).unwrap());
    assert!(s.state().pending.is_none());
    assert_eq!(s.hand(P1).len(), 1);
}

/// R7599000: a card the AI saw in the opponent's hand (a look's option) is known to the reply as the
/// observation knows it, Ground Truth or none.
#[test]
fn r7599000_the_reply_knows_a_seen_card_and_agrees_with_the_observation() {
    let mut ended = ended_on_four(VANILLA);
    assert_eq!(
        reply_winner(&ended),
        None,
        "unseen, the True Strike is not played"
    );
    let strike = ended.players[HUMAN].hand[0].id.clone();
    ended.players[HUMAN].revealed_hand_cards = Some(vec![strike.clone()]);
    assert!(!hidden_card_ids(&ended, AI).contains(&strike));
    assert!(!hidden_instance_ids(&ended, AI).contains(&strike));
    assert_agrees_with_the_observation(&ended);
    assert_eq!(
        reply_winner(&ended),
        Some(Winner::from(HUMAN)),
        "seen, the True Strike is cast for lethal"
    );
}
