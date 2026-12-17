//! R4595003: a simulated step pays one more node for every `AI_SEARCH.events_per_node` events it emitted
//! past `AI_SEARCH.free_events`. Behind a Suppressive Aura a summoned 1/1 Drone dies at once, Hive
//! Overseer summons another, and the loop runs to the engine's cap: one Play, thousands of events (the
//! sweep's `sweep:easy:infiniteassault-029:6`, turn 18).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, register_cards, scenario};

const DRONE: &str = "infiniteassault-004-1";
const OVERSEER: &str = "infiniteassault-092";
const SUPPRESSIVE: &str = "core-046";
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];

/// The loop's board: the AI's Hive Overseer behind the enemy's Suppressive Aura, a Drone in hand.
fn looping() -> (GameState, ActionBody) {
    register_cards();
    let s = scenario(json!({
        "seed": "r4595003", "active": AI, "turn": 9,
        "p1": { "hand": [DRONE], "field": [OVERSEER], "mana": 3, "library": DECK },
        "p2": { "field": [SUPPRESSIVE], "library": DECK },
    }));
    let id = s.card(DRONE).id.clone();
    let play = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("the Drone can be played");
    (s.state().clone(), play)
}

/// R5679003: a step run to the loop cap pays a few hundred ordinary steps' worth, as it costs on the clock.
#[test]
fn r5679003_a_decisions_budget_pays_for_a_handful_of_steps_run_to_the_loop_cap() {
    const MOST_CAPPED_STEPS: usize = 10;
    let (state, play) = looping();
    let stepped = reduce_unpiloted(&state, &Action::new(play, AI, "loop".to_string()));
    assert!(stepped.error.is_none());
    assert!(
        stepped
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::LoopCapped { .. })),
        "PREMISE: the loop runs to the engine's cap"
    );
    let paid = 1 + event_surcharge_nodes(&stepped);
    assert!(
        AI_BUDGET.nodes / paid <= MOST_CAPPED_STEPS,
        "a capped step pays {paid} nodes: the budget runs {} of them",
        AI_BUDGET.nodes / paid
    );
}

#[test]
fn r4595003_a_step_that_runs_a_summon_loop_pays_a_node_per_events_per_node_events() {
    let (state, play) = looping();
    let state = &state;
    let stepped = reduce_unpiloted(state, &Action::new(play.clone(), AI, "loop".to_string()));
    assert!(stepped.error.is_none());
    let per = AI_SEARCH.events_per_node as usize;
    let free = AI_SEARCH.free_events as usize;
    assert!(
        stepped.events.len() >= free + 10 * per,
        "PREMISE: the loop runs long: {} events",
        stepped.events.len()
    );
    assert_eq!(
        event_surcharge_nodes(&stepped),
        (stepped.events.len() - free) / per
    );

    let counter = budget_counter();
    simulate(state, AI, &play, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    assert_eq!(
        counter.used(),
        1 + (stepped.events.len() - free) / per,
        "the step's node and its events'"
    );
}

const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";

/// R8038000: the loop on a board where every summon also wakes five Drone Interceptors' arrival triggers
/// (S T-drone-interceptor), as on the sweep's `sweep:easy:stinkyscape-150:6` (turn 16): the AI's Hive
/// Overseer beside its own Suppressive Aura, a Drone in hand, the enemy's backrow full of Interceptors.
fn crowded_looping() -> (GameState, ActionBody) {
    register_cards();
    let s = scenario(json!({
        "seed": "r8038000", "active": AI, "turn": 9,
        "p1": { "hand": [DRONE], "field": [OVERSEER, SUPPRESSIVE], "mana": 3, "library": DECK },
        "p2": { "backrow": [INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR], "library": DECK },
    }));
    let id = s.card(DRONE).id.clone();
    let play = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("the Drone can be played");
    (s.state().clone(), play)
}

/// R8038000: a step the engine's loop cap stopped counts at least `RESOLUTION_EVENT_CAP` events, however
/// few it reached the cap on: here under `free_events`, where it paid its one node alone.
#[test]
fn r8038000_a_step_the_loop_cap_stopped_pays_as_one_that_emitted_the_caps_events() {
    const MOST_CAPPED_STEPS: usize = 10;
    let (state, play) = crowded_looping();
    let state = &state;
    let stepped = reduce_unpiloted(state, &Action::new(play.clone(), AI, "loop".to_string()));
    assert!(stepped.error.is_none());
    assert!(
        stepped
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::LoopCapped { .. })),
        "PREMISE: the loop runs to the engine's cap"
    );
    let free = AI_SEARCH.free_events as usize;
    let per = AI_SEARCH.events_per_node as usize;
    assert!(
        stepped.events.len() < free && stepped.events.len() >= 100 * per,
        "PREMISE: the cap trips short of `free_events`: {} events",
        stepped.events.len()
    );
    let paid = 1 + (RESOLUTION_EVENT_CAP - free) / per;
    assert_eq!(1 + event_surcharge_nodes(&stepped), paid);
    assert!(
        AI_BUDGET.nodes / paid <= MOST_CAPPED_STEPS,
        "a capped step pays {paid} nodes: the budget runs {} of them",
        AI_BUDGET.nodes / paid
    );

    let counter = budget_counter();
    simulate(state, AI, &play, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    assert_eq!(counter.used(), paid, "the step's node and its events'");
}

/// R8038000: a step under `free_events` the cap did not stop still pays its one node.
#[test]
fn r8038000_an_uncapped_step_under_free_events_still_pays_one_node() {
    register_cards();
    let s = scenario(json!({
        "seed": "r8038000", "active": AI, "turn": 9,
        "p1": { "hand": [DRONE], "field": [OVERSEER], "mana": 3, "library": DECK },
        "p2": { "backrow": [INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR], "library": DECK },
    }));
    let id = s.card(DRONE).id.clone();
    let play = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("the Drone can be played");
    let stepped = reduce_unpiloted(s.state(), &Action::new(play.clone(), AI, "plain".to_string()));
    assert!(stepped.error.is_none());
    assert!(
        !stepped
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::LoopCapped { .. })),
        "PREMISE: no Aura, so the Drone lives and nothing loops"
    );
    assert_eq!(event_surcharge_nodes(&stepped), 0);

    let counter = budget_counter();
    simulate(s.state(), AI, &play, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    assert_eq!(counter.used(), 1, "one node, as before");
}
