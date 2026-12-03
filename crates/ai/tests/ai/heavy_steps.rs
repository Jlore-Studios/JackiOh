//! R4595003: a simulated step pays one more node for every `AI_SEARCH.events_per_node` events it
//! emitted past `AI_SEARCH.free_events`. Behind a Suppressive Aura a summoned 1/1 Drone dies at once, Hive Overseer summons
//! another, and the loop runs to the engine's cap: one Play, thousands of events (the sweep's
//! `sweep:easy:infiniteassault-029:6`, turn 18).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards, scenario};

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

/// R5679003: a step the loop runs to the engine's cap pays a few hundred ordinary steps' worth, as it
/// costs on the clock (about 330 ms against 1.3 ms an ordinary step on #5679's crowded board), so a
/// decision's whole budget runs a handful of them, not a hundred.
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

    let counter = create_node_counter(AI_BUDGET.nodes, None);
    simulate(state, AI, &play, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    assert_eq!(
        counter.used(),
        1 + (stepped.events.len() - free) / per,
        "the step's node and its events'"
    );
}
