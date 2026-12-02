//! R4595002: a child whose step made the seat's other hand cards cheaper (Infinite Assault #72
//! Overclock to Infinity's "Your cards cost (0) this turn") is played on beside the beam's best, so
//! the plays the discount pays for are searched, though a play that adds a unit outranks it a step in.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, ids, register_cards, scenario};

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

/// R5419001, R5419002, R5419003: Half-True Craft a Card's line, each pick of its Discovers searched and
/// left the steps to play what it makes, and an answer that hands the seat its fused card read at the
/// better of holding and playing it.
mod each_pick_of_half_true_craft_a_card_is_searched_r5419001 {
    use super::*;

    /// The AI's turn at 4 crystals on `seed`, Half-True Craft a Card beside the Menace and the 4/4.
    fn craft_on(seed: &str) -> Scenario {
        register_cards();
        scenario(json!({
            "seed": seed, "active": AI, "turn": 9,
            "p1": { "hand": [HALF_TRUE, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }))
    }

    /// The seat's answers of its open prompt, by `action_key`.
    fn answers(state: &GameState) -> Vec<ActionBody> {
        let mut answers: Vec<ActionBody> = legal_actions(state, AI)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Answer { .. }))
            .collect();
        answers.sort_by_key(action_key);
        answers
    }

    /// The card `next`'s hand holds that `before`'s did not.
    fn added<'a>(before: &GameState, next: &'a GameState) -> &'a CardInstance {
        let held = ids(&before.players[AI].hand);
        next.players[AI]
            .hand
            .iter()
            .find(|card| !held.contains(&card.id))
            .expect("the fused card")
    }

    #[test]
    fn r5419001_a_beam_one_line_wide_tries_every_pick_of_half_true_craft_a_cards_first_discover() {
        let s = craft_on("r5224002");
        let state = s.state();
        let craft = s.card(HALF_TRUE).id.clone();
        let cast_body: ActionBody = json_as(json!({ "type": "play", "instanceId": craft }));
        let offered: IndexSet<String> = answers(&act(state, AI, cast_body))
            .iter()
            .map(action_key)
            .collect();
        assert_eq!(offered.len(), 3, "its first Discover offers three");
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
        // The first answers of the lines that cast it and answer both its Discovers.
        let tried: IndexSet<String> = lines
            .iter()
            .filter(|line| {
                matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == craft)
            })
            .filter_map(|line| match (line.actions.get(1), line.actions.get(2)) {
                (Some(first @ ActionBody::Answer { .. }), Some(ActionBody::Answer { .. })) => {
                    Some(action_key(first))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            tried,
            offered,
            "{:?}",
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
    }

    /// R5419003: on its Radiant face, at a `max_depth` of 4, the cast and its three answers fill the line,
    /// so only steps the depth does not count leave it the play of the fused card.
    #[test]
    fn r5419003_a_radiant_half_true_craft_a_cards_answers_leave_its_line_the_play_of_its_fused_card() {
        register_cards();
        let s = scenario(json!({
            "seed": "r5224002", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": HALF_TRUE, "radiant": true }, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        let state = s.state();
        let craft = s.card(HALF_TRUE).id.clone();
        let held = ids(&state.players[AI].hand);
        let short = SearchBudget {
            max_depth: 4,
            ..AI_BUDGET
        };
        let lines = beam_search(
            state,
            AI,
            &create_node_counter(AI_BUDGET.nodes, None),
            short,
            Prices::NONE,
        );
        let plays_the_fused_card = |line: &Line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == craft)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        };
        assert!(
            lines.iter().any(plays_the_fused_card),
            "{:?}",
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn r5419002_an_auto_answer_takes_the_discover_whose_fused_card_plays_best() {
        let s = craft_on("r5419002");
        let state = s.state();
        let craft = s.card(HALF_TRUE).id.clone();
        let cast = act(
            state,
            AI,
            json_as::<ActionBody>(json!({ "type": "play", "instanceId": craft })),
        );
        let first = answers(&cast).into_iter().next().expect("Discover 1");
        let second = act(&cast, AI, first);
        // Each answer of Discover 2: what holding its fused card scores, and the better of that and
        // playing it.
        let scored: Vec<(ActionBody, f64, f64)> = answers(&second)
            .into_iter()
            .map(|answer| {
                let next = act(&second, AI, &answer);
                let held = evaluate(&next, AI, NextSwing::Seat, &AI_EVAL);
                let card = added(&second, &next).id.clone();
                let play = candidate_actions(&next, AI, Prices::NONE)
                    .into_iter()
                    .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card))
                    .expect("a play of the fused card");
                let after = act(&next, AI, play);
                let played = if after.pending.as_ref().is_some_and(|pending| pending.player_id == AI) {
                    held
                } else {
                    evaluate(&after, AI, NextSwing::Seat, &AI_EVAL)
                };
                (answer, held, held.max(played))
            })
            .collect();
        assert_eq!(scored.len(), 3, "Discover 2 offers three");
        // The first of the highest, as `best_auto_answer` keeps it.
        let best_by = |pick: fn(&(ActionBody, f64, f64)) -> f64| {
            scored
                .iter()
                .fold(None::<&(ActionBody, f64, f64)>, |best, entry| match best {
                    Some(kept) if pick(entry) <= pick(kept) => Some(kept),
                    _ => Some(entry),
                })
                .map(|entry| entry.0.clone())
                .expect("an answer")
        };
        let best_held = best_by(|entry| entry.1);
        let best = best_by(|entry| entry.2);
        assert_ne!(
            action_key(&best_held),
            action_key(&best),
            "the seed deals a pick whose fused card plays best but is not held best: {scored:?}"
        );
        let expected = self_def_ids(Some(&second), &added(&second, &act(&second, AI, &best)).def_id);
        let (reached, _) = own_prompt_answered(
            &second,
            AI,
            &create_node_counter(AI_BUDGET.nodes, None),
            Prices::NONE,
        )
        .expect("its Discover answered");
        let fused = added(&second, &reached);
        assert_eq!(
            self_def_ids(Some(&reached), &fused.def_id),
            expected,
            "{scored:?}"
        );
    }
}
