//! R4595002: a child whose step made the seat's other hand cards cheaper (Infinite Assault #72
//! Overclock to Infinity's "Your cards cost (0) this turn") is played on beside the beam's best, so
//! the plays the discount pays for are searched, though a play that adds a unit outranks it a step in.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ids, register_cards, scenario};

const OVERCLOCK: &str = "infiniteassault-072";
const MENACE: &str = "core-019"; // (3) Unit 9/9 Taunt
const VANILLA: &str = "core-008"; // (1) Unit 4/4
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];

#[test]
fn r4595002_a_beam_one_line_wide_still_plays_on_from_a_discount() {
    register_cards();
    let s = scenario(json!({
        "seed": "r4595002", "active": AI, "turn": 9,
        "p1": { "hand": [{ "def": OVERCLOCK, "radiant": true }, MENACE, VANILLA], "mana": 4, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }));
    let state = s.state();
    let overclock = s.card(OVERCLOCK).id.clone();
    let narrow = SearchBudget {
        beam_width: 1,
        ..AI_BUDGET
    };
    let lines = beam_search(
        state,
        AI,
        &create_node_counter(AI_BUDGET.nodes, None),
        narrow,
        Prices::NONE,
    );
    let opens_with_overclock = |line: &Line| matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == overclock);
    let from_overclock: Vec<&Line> = lines.iter().filter(|line| opens_with_overclock(line)).collect();
    assert!(
        from_overclock.iter().any(|line| line.actions.len() >= 3),
        "a line plays the Menace and the 4/4 for (0) after the Overclock: {:?}",
        lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
}

/// R5224002: FvH #34 Half-True Craft a Card, "Discover 2 cards. Fuse them and add the result to your hand.
/// It costs (0)." Its worth is the fused card's play, which comes after its two Discovers, so a play that
/// adds a unit outranks it a step in, as Overclock's does.
const HALF_TRUE: &str = "felinorsvshumans-034";

mod half_true_craft_a_card_is_a_discount_r5224002 {
    use super::*;

    /// The AI's turn at 4 crystals, Half-True Craft a Card beside the Menace and the 4/4.
    fn craft_beside_units() -> Scenario {
        register_cards();
        scenario(json!({
            "seed": "r5224002", "active": AI, "turn": 9,
            "p1": { "hand": [HALF_TRUE, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }))
    }

    #[test]
    fn r5224002_a_beam_one_line_wide_still_plays_on_from_half_true_craft_a_card_past_its_discovers() {
        let s = craft_beside_units();
        let state = s.state();
        let craft = s.card(HALF_TRUE).id.clone();
        let held = ids(&state.players[AI].hand);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(
            state,
            AI,
            &create_node_counter(AI_BUDGET.nodes, None),
            narrow,
            Prices::NONE,
        );
        let keys = || {
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        // Past the cast and its two answers, the line plays the fused card, which no hand held before.
        let plays_the_fused_card = |line: &Line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == craft)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        };
        assert!(lines.iter().any(plays_the_fused_card), "{:?}", keys());
    }
}
