//! The Meditative+ batch "outside data and the autopilot" (#1183) meets the AI. KY's Intuition's Discover
//! offers code blocks (R1183005): `legal_actions` lists its three answers and the search tries each
//! through `reduce`. Cognitive Offloading's autopilot (R1183002, R1183003) is the engine's: a seat it plays
//! for is never asked to act, and a line that draws into it comes back with that turn owed, not played
//! (`reduce_unpiloted`), scored where the turn begins as every line that hands a turn over is (#1337).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, is_legal, register_cards, scenario};

const INTUITION: &str = "meditativeplus-025";
const OFFLOADING: &str = "meditativeplus-018";
const FILLER: &str = "core-005";
const COIN: &str = "core-t-coin"; // Gain 1 mana this turn.
const MENACE: &str = "core-019"; // (3) Unit 9/9 Taunt
const BOOTS: &str = "vainglorious-015"; // Activate: Give a Unit Rush.
const MY_PAWN: &str = "core-096";
const FULLCYCLER: &str = "stinkyscape-047";

#[test]
fn r1183005_the_ai_answers_a_code_discover_with_one_of_its_places() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-code-discover",
        "p1": { "hand": [INTUITION, FILLER], "library": [FILLER, FILLER, FILLER] },
        "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
    }));
    s.play(INTUITION, json!({}));
    let state = s.state().clone();
    assert_eq!(state.pending.as_ref().map(|pending| pending.player_id), Some(AI));
    let decision = decide(&state, AI, &mut AiOptions::new(create_rng("ai-code-discover", 0)))
        .expect("the AI answers its prompt");
    assert!(is_legal(&state, AI, &decision.action));
    let ActionBody::Answer { selection, .. } = &decision.action else {
        panic!("the AI answers the Discover: {:?}", decision.action);
    };
    assert!(matches!(
        selection.as_slice(),
        [Selection::Mode { option }] if option.starts_with(effects::CODE_OPTION_PREFIX)
    ));
}

#[test]
fn r1183002_a_seat_the_autopilot_plays_for_is_never_asked_to_act() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-autopilot",
        "active": "p2",
        "p1": {
            "hand": ["core-008", "core-011"],
            "field": ["core-019"],
            "library": [OFFLOADING, FILLER, FILLER, FILLER],
        },
        "p2": { "hand": ["core-011"], "library": [FILLER, FILLER, FILLER] },
    }));
    s.end_turn();
    let state = s.state().clone();
    assert_eq!(state.active, HUMAN, "the AI's seat had its turn played for it");
    assert!(
        state
            .players
            .p1
            .graveyard
            .iter()
            .any(|card| card.def_id == OFFLOADING)
    );
    assert!(!ai_to_act(&state, AI), "nothing waits on the AI's seat");
}

#[test]
fn r1183002_a_line_that_hands_the_autopilot_a_turn_comes_back_with_that_turn_owed() {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-autopilot-line",
        "p1": { "hand": [FILLER], "field": ["core-019"], "library": [FILLER, FILLER, FILLER] },
        "p2": {
            "hand": ["core-008", "core-011"],
            "field": ["core-019"],
            "library": [OFFLOADING, FILLER, FILLER, FILLER],
        },
    }));
    let state = s.state().clone();
    let line = simulate(
        &state,
        AI,
        &ActionBody::EndTurn,
        &create_node_counter(20, None),
        Prices::NONE,
    )
    .expect("the counter gives the step a node")
    .expect("End turn is accepted");
    assert_eq!(line.active, HUMAN, "the line passed the turn");
    assert_eq!(
        subsystems::autopilot::due(&line),
        Some(HUMAN),
        "p2's turn is owed to the autopilot"
    );
    assert!(
        ["core-008", "core-011"]
            .iter()
            .all(|id| line.players.p2.hand.iter().any(|card| card.def_id == *id)),
        "and nothing was played for p2 inside the AI's step"
    );
    assert_eq!(
        line_status(&line, AI, state.turn),
        LineStatus::Passed,
        "the search scores it where p2's turn begins"
    );
    let game = reduce(&state, &Action::new(ActionBody::EndTurn, AI, "game".to_string()));
    assert_eq!(
        game.state.active, AI,
        "a game's End turn plays p2's turn for them"
    );
}

/// `state` with the rest of the AI's turn the autopilot's.
fn piloted(state: &GameState) -> GameState {
    let mut state = state.clone();
    state.players[AI].autopilot = Some(Autopilot {
        turn: state.turn,
        actions: 0,
        aura_actions: None,
    });
    state
}

#[test]
fn r1183003_the_search_offers_only_what_the_autopilot_may_do() {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-autopilot-kinds",
        "p1": { "hand": ["core-008"], "field": ["core-019"], "backrow": [{ "def": BOOTS, "faceUp": true }], "library": [FILLER, FILLER, FILLER], "mana": 5 },
        "p2": { "hand": [FILLER], "field": ["core-008"], "library": [FILLER, FILLER, FILLER] },
    }));
    let kinds = |state: &GameState| -> Vec<ActionType> {
        [candidate_set(state, AI), root_candidate_set(state, AI)]
            .concat()
            .iter()
            .map(ActionBody::action_type)
            .collect()
    };
    assert!(
        kinds(s.state()).contains(&ActionType::Activate),
        "PREMISE: the AI's own turn offers the boots' Activate"
    );
    let on_autopilot = kinds(&piloted(s.state()));
    assert!(
        on_autopilot
            .iter()
            .all(|kind| subsystems::autopilot::takes(*kind)),
        "{on_autopilot:?}"
    );
    for kind in [ActionType::Play, ActionType::Attack, ActionType::EndTurn] {
        assert!(on_autopilot.contains(&kind), "{kind:?}");
    }
}

#[test]
fn r1714000_r1183003_hidden_cards_and_the_seed_never_move_the_autopilots_turn() {
    register_cards();
    let s = scenario(json!({
        "seed": "twin",
        "p1": {
            "hand": ["core-008", "core-011", "core-044"],
            "field": ["core-019", "core-008"],
            "library": [FILLER, "core-008", "core-011"],
            "mana": 6,
        },
        "p2": {
            "hand": ["core-001", "core-002"],
            "field": ["core-008", "core-011"],
            "backrow": [{ "def": "core-060", "faceUp": false }],
            "library": [FILLER, FILLER, FILLER],
        },
    }));
    let state = piloted(s.state());
    let chosen = subsystems::autopilot::choose(&state, AI).expect("an action");
    assert_ne!(chosen, ActionBody::EndTurn, "PREMISE: there is a turn to play");
    type Change = fn(&mut GameState);
    let hidden: [(&str, Change); 4] = [
        ("the seed and its cursor", |twin| {
            twin.seed = "another".to_string();
            twin.rng_cursor += 7;
        }),
        ("the seat's next draws", |twin| twin.players[AI].library.reverse()),
        ("the opponent's hand", |twin| {
            twin.players[HUMAN].hand[0].def_id = "core-097".to_string();
            twin.players[HUMAN].hand[1].def_id = "core-010".to_string();
        }),
        // Of the same cost, which a face-down card shows (R351).
        ("the opponent's Trap", |twin| {
            let trap = twin.players[HUMAN].backrow.iter_mut().flatten().next();
            trap.expect("a Trap").def_id = MY_PAWN.to_string();
        }),
    ];
    for (what, change) in hidden {
        let mut twin = state.clone();
        change(&mut twin);
        assert_eq!(
            subsystems::autopilot::choose(&twin, AI),
            Some(chosen.clone()),
            "{what} moved it"
        );
    }
}

/// My Pawn plays the attacker's turn out through `reduce`, into the other seat's Fullcycler turn.
#[test]
fn r1183002_a_playout_inside_a_search_leaves_the_autopilots_turn_owed() {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-autopilot-nested",
        "p1": { "hand": [], "field": ["core-019"], "library": [FILLER, FILLER, FILLER] },
        "p2": {
            "hand": ["core-008"],
            "backrow": [{ "def": MY_PAWN, "faceUp": false }, { "def": FULLCYCLER, "faceUp": true }],
            "library": [FILLER, FILLER, FILLER],
        },
    }));
    let state = s.state();
    let attack = legal_actions(state, AI)
        .into_iter()
        .find(|body| body.action_type() == ActionType::Attack)
        .expect("an attack");
    let attack = Action::new(attack, AI, "nested".to_string());
    let step = reduce_unpiloted(state, &attack);
    assert!(step.error.is_none(), "{:?}", step.error);
    assert_eq!(
        subsystems::autopilot::due(&step.state),
        Some(HUMAN),
        "the turn My Pawn ended handed p2's over, still to be played"
    );
    let piloted_in = |after: &GameState| {
        subsystems::verdicts_of(after)
            .iter()
            .filter(|verdict| matches!(verdict, jackioh_engine::wire::JudgeVerdict::Piloted { .. }))
            .count()
    };
    assert_eq!(piloted_in(&step.state), 0, "no search ran inside the step");
    assert!(piloted_in(&reduce(state, &attack).state) > 0, "a game plays it");
}

/// The Coin alone is a card spent for a crystal; the Unit it pays for is what makes it worth playing.
#[test]
fn r1183003_a_two_step_line_whose_first_step_alone_is_not_worth_it() {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-autopilot-two-steps",
        "p1": { "hand": [COIN, MENACE], "library": [FILLER, FILLER, FILLER], "mana": 2 },
        "p2": { "hand": [FILLER], "field": ["core-008"], "library": [FILLER, FILLER, FILLER] },
    }));
    let start = piloted(s.state());
    let step = |state: &GameState, def_id: &str, nonce: &str| -> GameState {
        let body = subsystems::autopilot::choose(state, AI).expect("an action");
        let ActionBody::Play { instance_id, .. } = &body else {
            panic!("a play of {def_id}, not {body:?}");
        };
        assert_eq!(
            find_instance(state, instance_id).map(|card| card.def_id.as_str()),
            Some(def_id)
        );
        reduce_unpiloted(state, &Action::new(body, AI, nonce.to_string())).state
    };
    let one = step(&start, COIN, "one");
    let (standing, first) = (judged_value(&start, AI), judged_value(&one, AI));
    assert!(
        first <= standing,
        "PREMISE: {first} after the first step, {standing} doing nothing"
    );
    let two = step(&one, MENACE, "two");
    assert!(judged_value(&two, AI) > standing);
}

#[test]
fn r1183003_a_turns_searches_shrink_with_the_actions_taken() {
    let nodes = |taken: i32| autopilot_budget(taken).nodes;
    assert_eq!([0, 3].map(nodes), [AUTOPILOT_BUDGET.nodes; 2]);
    assert_eq!(nodes(4), AUTOPILOT_BUDGET.nodes / 2);
    assert_eq!(nodes(8), AUTOPILOT_BUDGET.nodes / 3);
    let turn: usize = (0..jackioh_engine::config::AUTOPILOT_MAX_ACTIONS)
        .map(nodes)
        .sum();
    assert!(turn <= 11 * AUTOPILOT_BUDGET.nodes, "{turn} nodes a turn at most");
}
