//! `AI_PLAYS_PER_TURN` (R5224001): the AI plays at most that many cards in one turn, whatever their
//! instances. `AI_SAME_CARD_PLAYS_PER_TURN` (#1885) caps one instance, and a card that hands back a fresh
//! copy of itself as it is played dodges it: S+ #83 Offworld Replicant, Stacked while IA #72 Overclock to
//! Infinity made every card cost (0), evolved and added a new Replicant to the hand each play, and S+ #3
//! High Evolutionary's aura made that twice. Each play scored a little better than ending the turn, so the
//! Hard AI played 559 Replicants in one turn, to the sweep's action cap: FvH #144 Plagiarized: Doomsday
//! Clock's `timeout` ban (`sweep:hard:felinorsvshumans-144:radiant:6`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, TEST_BUDGET, ai_options, register_cards};

const VANILLA: &str = "core-008";
/// S+ #83 Offworld Replicant: "Stack. Evolves when this is Stacked on something. Evolve: Add a copy of this
/// to your hand."
const REPLICANT: &str = "stinkyscapeplus-083";
/// IA #72 Overclock to Infinity: "Your cards cost (0) this turn."
const OVERCLOCK: &str = "infiniteassault-072";
/// S+ #3 High Evolutionary: "Aura: Your evolutions trigger twice."
const HIGH_EVOLUTIONARY: &str = "stinkyscapeplus-003";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

/// The AI's turn with Mr. Vanilla in hand, its turn log counting `played` cards played this turn, none
/// of them the Vanilla; and the Vanilla's play.
fn played(played: usize) -> (GameState, ActionBody) {
    register_cards();
    let mut state = scenario(json!({
        "seed": "ai-plays-per-turn",
        "p1": { "hand": [VANILLA], "mana": 10, "library": LIBRARY },
        "p2": { "library": LIBRARY },
    }))
    .state()
    .clone();
    let vanilla = state.players[AI].hand[0].id.clone();
    let log = &mut state.players[AI].turn_log;
    log.played_ids = (0..played).map(|n| format!("gone-{n}")).collect();
    log.cards_played = i32::try_from(played).expect("a count");
    let play = legal_actions(&state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == vanilla))
        .expect("the Vanilla is legal to play");
    (state, play)
}

/// The AI's turn with Overclock to Infinity cast, a Replicant in hand, and its five unit zones full: a
/// Replicant, High Evolutionary and three Vanillas. So every Replicant it plays Stacks, evolves and adds
/// two more to its hand, at (0).
fn replicant_loop() -> GameState {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-plays-per-turn-loop",
        "p1": {
            "hand": [OVERCLOCK, REPLICANT],
            "mana": 4,
            "field": [REPLICANT, HIGH_EVOLUTIONARY, VANILLA, VANILLA, VANILLA],
            "library": LIBRARY,
        },
        "p2": { "library": LIBRARY },
    }));
    let overclock = s.card(OVERCLOCK).id.clone();
    let cast = reduce(
        s.state(),
        &Action::new(
            json_as(json!({ "type": "play", "instanceId": overclock })),
            AI,
            "overclock",
        ),
    );
    assert_eq!(cast.error, None);
    cast.state
}

mod the_ai_plays_at_most_ai_plays_per_turn_cards_a_turn_r5224001 {
    use super::*;

    #[test]
    fn r5224001_a_card_is_a_candidate_until_the_turn_has_played_the_cap_and_then_none_is() {
        let (state, play) = played(AI_PLAYS_PER_TURN - 1);
        assert!(candidate_actions(&state, AI, Prices::NONE).contains(&play));
        let (state, play) = played(AI_PLAYS_PER_TURN);
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        assert!(!candidates.contains(&play), "{candidates:?}");
        assert!(candidates.contains(&ActionBody::EndTurn));
        assert!(
            legal_actions(&state, AI).contains(&play),
            "still legal: the cap is the AI's own"
        );
    }

    #[test]
    fn r5224001_the_ai_playing_the_replicant_loop_ends_its_turn_within_the_cap() {
        let state = replicant_loop();
        let turn = play_ai_turn(&state, AI, &mut ai_options("ai-plays-per-turn-loop", TEST_BUDGET));
        let plays = turn
            .actions
            .iter()
            .filter(|action| matches!(action.body, ActionBody::Play { .. }))
            .count();
        // The loop is real: past the one-instance cap, the fresh copies keep coming.
        assert!(plays > AI_SAME_CARD_PLAYS_PER_TURN, "{plays} plays");
        assert!(plays <= AI_PLAYS_PER_TURN, "{plays} plays");
        assert_eq!(
            turn.actions.last().map(|action| &action.body),
            Some(&ActionBody::EndTurn),
            "the AI ends its turn: {plays} plays over {} actions",
            turn.actions.len()
        );
        assert_ne!(turn.state.active, AI);
    }
}
