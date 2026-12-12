//! R6721000: a game set up in a format deals both decks from the format's sets, which the game states
//! openly, so determinization resamples a seat's unseen cards from them (extending R4595000). The AI in p1
//! guesses at the human's p2: three hidden hand cards, two library cards and one face-down card.

use indexmap::IndexSet;
use jackioh_ai::{DeterminizeOptions, determinize, redact};
use jackioh_engine::testkit::{
    CostOptions, Format, GameState, SetName, create_rng, def_of, effective_cost, json,
};

use super::support::{AI, HUMAN, register_cards, scenario};

const DRAWS: usize = 200;
const MY_PAWN: &str = "core-096";
/// Core's Traps and Field Traps costing 1 (catalog.json): Bread and Butter, Sheepish, Bear Honeypot, Intern
/// Stimmy and My Pawn.
const CORE_COST_ONE_TRAPS: [&str; 5] = ["core-018", "core-041", "core-060", "core-071", MY_PAWN];
/// A Classic trap costing 2, a cost no trap of the Meditative format has.
const COST_TWO_TRAP: &str = "classic-017";

/// The AI (p1) to move, the human (p2) holding hidden cards and one face-down `trap`.
fn board(trap: &str, format: Option<Format>) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": "r6721000",
        "active": AI,
        "turn": 9,
        "p2": {
            "hand": ["core-002", "core-011", "core-053"],
            "library": ["core-005", "core-016"],
            "backrow": [{ "def": trap, "faceUp": false }],
        },
        "p1": { "field": ["core-008"] },
    }))
    .state()
    .clone();
    state.format = format;
    state
}

/// Every card the AI's world gives the human's hidden zones: hand, library, then the face-down card.
fn sampled(state: &GameState, draw: usize) -> Vec<String> {
    let world = determinize(
        &redact(state, AI),
        AI,
        &mut create_rng(&format!("r6721000:{draw}"), 0),
        DeterminizeOptions::default(),
    );
    let human = &world.players[HUMAN];
    human
        .hand
        .iter()
        .chain(human.library.iter())
        .chain(human.backrow.iter().flatten())
        .map(|card| card.def_id.clone())
        .collect()
}

fn set_of(state: &GameState, id: &str) -> SetName {
    def_of(Some(state), id).set
}

/// R6721000: in a Core game every hidden card is a Core card and the face-down card showing 1 is one of
/// Core's five cost-1 Traps and Field Traps, My Pawn among them; with no format, other sets' cards come up
#[test]
fn r6721000_a_core_game_samples_the_opponents_hidden_cards_from_core() {
    let core = board("core-041", Some(Format::Core));
    let trap_at = 5;
    let mut traps: IndexSet<String> = IndexSet::new();
    for draw in 0..DRAWS {
        let hidden = sampled(&core, draw);
        assert_eq!(hidden.len(), trap_at + 1);
        for id in &hidden {
            let def = def_of(Some(&core), id);
            assert_eq!(def.set, SetName::Core, "{id}");
            assert!(!def.is_token(), "{id}");
        }
        assert!(
            CORE_COST_ONE_TRAPS.contains(&hidden[trap_at].as_str()),
            "{}",
            hidden[trap_at]
        );
        traps.insert(hidden[trap_at].clone());
    }
    assert!(traps.contains(MY_PAWN), "drawn: {traps:?}");

    let unformatted = board("core-041", None);
    let outside_core = (0..DRAWS)
        .flat_map(|draw| sampled(&unformatted, draw))
        .any(|id| set_of(&unformatted, &id) != SetName::Core);
    assert!(outside_core, "a game with no format samples every set");
    let outside_five = (0..DRAWS).any(|draw| {
        let hidden = sampled(&unformatted, draw);
        !CORE_COST_ONE_TRAPS.contains(&hidden[trap_at].as_str())
    });
    assert!(outside_five, "a game with no format reads any cost-1 trap");
}

/// R6721000, R762: a face-down card showing a cost no trap of the format has falls back within the format
#[test]
fn r6721000_a_cost_no_trap_of_the_format_has_falls_back_within_the_format() {
    let meditative = board(COST_TWO_TRAP, Some(Format::Meditative));
    let shown = effective_cost(
        &meditative,
        &meditative.players[HUMAN].backrow[0]
            .clone()
            .expect("the face-down card"),
        CostOptions::default(),
    );
    assert_eq!(shown, 2);
    let held = Format::Meditative.sets();
    for draw in 0..DRAWS {
        let hidden = sampled(&meditative, draw);
        for id in &hidden {
            let set = set_of(&meditative, id);
            assert!(held.contains(&set), "{id} of {set:?}");
        }
    }
}

/// R6721000, R4595000: a seat that names deck sets samples from them in a game that has a format too
#[test]
fn r6721000_a_seat_naming_deck_sets_keeps_them_in_a_game_with_a_format() {
    let mut state = board("core-041", Some(Format::Core));
    state.players[HUMAN].deck_sets = Some(vec![SetName::InfiniteAssault]);
    for draw in 0..DRAWS {
        for id in sampled(&state, draw) {
            assert_eq!(set_of(&state, &id), SetName::InfiniteAssault, "{id}");
        }
    }
}
