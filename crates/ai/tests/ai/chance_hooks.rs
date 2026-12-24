//! R7388000: a turn hook's chance roll priced at its odds (S+ #55 Thorium Reactor).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, decision_prices_at, register_cards};

const THORIUM_REACTOR: &str = "stinkyscapeplus-055";
const TWO: &str = "stand-in (2) 2/3";
const LIB: &str = "stand-in (9) 1/1";
/// The AI's own draws: within its crystals, so what they count in hand is no part of the choice (R9124000).
const OWN_LIBRARY: [&str; 10] = ["stand-in (4) 1/1"; 10];
const CURSORS: u32 = 4;
const TURN_ACTIONS: usize = 10;
const DOOMED_LIFE: i32 = 26;
const SAFE_LIFE: i32 = 38;

fn scene(life: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-chance-hooks",
        "active": "p1",
        "turn": 7,
        "p1": {
            "hand": [THORIUM_REACTOR, TWO],
            "mana": 4,
            "health": life,
            "library": OWN_LIBRARY,
        },
        "p2": { "hand": [LIB], "field": [TWO], "library": [LIB, LIB, LIB, LIB, LIB, LIB, LIB, LIB, LIB, LIB] },
    }))
    .state()
    .clone()
}

fn reactor_price(state: &GameState) -> f64 {
    decision_prices_at(state, AI)
        .turn_hooks
        .iter()
        .find(|entry| entry.def_id == THORIUM_REACTOR)
        .map(|entry| entry.price)
        .expect("the hand's reactor is priced")
}

fn sets_reactor(state: &GameState, cursor: u32) -> bool {
    let mut current = state.clone();
    for _ in 0..TURN_ACTIONS {
        if current.active != AI || current.result.is_some() {
            break;
        }
        let decision = decide(
            &current,
            AI,
            &mut AiOptions::new(create_rng("ai-chance-hooks", cursor)),
        )
        .expect("the AI decides");
        if let ActionBody::Play { instance_id, .. } = &decision.action
            && current.players[AI]
                .hand
                .iter()
                .any(|card| card.id == *instance_id && card.def_id == THORIUM_REACTOR)
        {
            return true;
        }
        current = act(&current, AI, &decision.action);
    }
    false
}

#[test]
fn r7388000_a_turn_hooks_chance_roll_is_priced_at_its_odds() {
    let doomed = reactor_price(&scene(DOOMED_LIFE));
    let safe = reactor_price(&scene(SAFE_LIFE));
    assert!(doomed < 0.0, "doomed {doomed}");
    assert!(safe > 0.0 && safe > doomed, "safe {safe}, doomed {doomed}");
    let floor = 0.12 * -AI_EVAL.lethal_threat;
    assert!(
        doomed > floor,
        "doomed {doomed} counts its miss too, above {floor}"
    );
}

#[test]
fn r7388000_the_ai_holds_thorium_reactor_where_a_blow_up_ends_the_game() {
    let state = scene(DOOMED_LIFE);
    let set: Vec<u32> = (0..CURSORS)
        .filter(|cursor| sets_reactor(&state, *cursor))
        .collect();
    assert!(set.is_empty(), "set at {DOOMED_LIFE} life on streams {set:?}");
}

#[test]
fn r7388000_the_ai_sets_thorium_reactor_where_it_survives_a_blow_up() {
    let state = scene(SAFE_LIFE);
    let held: Vec<u32> = (0..CURSORS)
        .filter(|cursor| !sets_reactor(&state, *cursor))
        .collect();
    assert!(held.is_empty(), "held at {SAFE_LIFE} life on streams {held:?}");
}
