//! R2102000: the practice AI's lethal hint (`lethal_hint`, SPEC §9.9): whether the human has a sure win
//! this turn by what they can see, the same whatever the AI's hidden cards are. The human in p2 has Tempo
//! Timmy 3/3 and Mr. Vanilla 4/4 ready, 7 to the face; the AI in p1 has an empty field and the observe
//! tests' two sets of hidden cards (`observe.rs` holds the property over real states).
//!
//! R7233000: the hint's walk takes only sure steps (`sure_step`, R2660000), so a win that needs a roll or a
//! draw to fall well keeps it dark, though every one of its worlds rolled well.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{HUMAN, register_cards};

struct Hidden {
    hand: [&'static str; 2],
    library: [&'static str; 3],
    trap: &'static str,
}

const SET_A: Hidden = Hidden {
    hand: ["core-002", "core-011"],
    library: ["core-005", "core-016", "core-047"],
    trap: "core-041",
};

const SET_B: Hidden = Hidden {
    hand: ["core-053", "core-020"],
    library: ["core-063", "core-044", "core-072"],
    trap: "core-060",
};

fn board(seed: &str, active: PlayerId, hidden: &Hidden, trapped: bool, health: i32) -> GameState {
    register_cards();
    let backrow = if trapped {
        json!([{ "def": hidden.trap, "faceUp": false }])
    } else {
        json!([])
    };
    scenario(json!({
        "seed": seed,
        "active": active,
        "p1": { "hand": hidden.hand, "library": hidden.library, "backrow": backrow, "health": health },
        "p2": { "field": ["core-011", "core-008"] },
    }))
    .state()
    .clone()
}

/// R2102000: two swings for 7 at an AI on 6 light the hint
#[test]
fn r2102000_a_board_the_human_wins_this_turn_lights_the_hint() {
    let state = board("lethal-hint", PlayerId::P2, &SET_A, false, 6);
    assert!(lethal_hint(&state, HUMAN, None));
}

/// R2102000: a prompt the human must answer first darkens the hint though its answer would win: it lights
/// only in the human's own Main with nothing pending (SPEC §9.9)
#[test]
fn r2102000_an_open_prompt_darkens_the_hint_whose_answer_would_win() {
    register_cards();
    let state = scenario(json!({
        "seed": "lethal-hint-prompt",
        "active": HUMAN,
        "p1": { "library": SET_A.library, "health": 4 },
        "p2": { "field": ["core-008"], "hand": ["core-007"], "mana": 1 },
    }))
    .state()
    .clone();
    assert!(
        lethal_hint(&state, HUMAN, None),
        "the Vanilla's 4 into an AI on 4"
    );
    let scarab = state.players[HUMAN]
        .hand
        .first()
        .map(|card| card.id.clone())
        .unwrap_or_default();
    let play = legal_actions(&state, HUMAN)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == scarab))
        .expect("the Scarab can be played");
    let counter = create_node_counter(LETHAL_HINT_NODES, None);
    let prompted = simulate(&state, HUMAN, &play, &counter, Prices::NONE)
        .and_then(Result::ok)
        .expect("the play runs");
    assert_eq!(
        prompted.pending.as_ref().map(|pending| pending.player_id),
        Some(HUMAN),
        "the Cry's Discover is the human's to answer"
    );
    assert_eq!((prompted.active, prompted.phase), (HUMAN, Phase::Main));
    let counter = create_node_counter(LETHAL_HINT_NODES, None);
    assert!(
        find_lethal(
            std::slice::from_ref(&prompted),
            HUMAN,
            &counter,
            LETHAL_HINT_NODES,
            Prices::NONE
        )
        .is_some(),
        "an answer, then the Vanilla's swing, wins"
    );
    assert!(!lethal_hint(&prompted, HUMAN, None));
}

#[test]
fn r2102000_a_board_the_human_cannot_win_this_turn_lights_nothing() {
    let state = board("lethal-hint", PlayerId::P2, &SET_A, false, 20);
    assert!(!lethal_hint(&state, HUMAN, None));
}

/// R2102000: a clock that has run out stops the search, which lights nothing
#[test]
fn r2102000_a_search_the_clock_stops_lights_nothing() {
    let state = board("lethal-hint", PlayerId::P2, &SET_A, false, 6);
    let stopped = || true;
    assert!(!lethal_hint(&state, HUMAN, Some(&stopped)));
    let running = || false;
    assert!(lethal_hint(&state, HUMAN, Some(&running)));
}

/// R2102000: on the AI's turn the human can win nothing this turn
#[test]
fn r2102000_off_the_humans_own_turn_the_hint_is_dark() {
    let state = board("lethal-hint", PlayerId::P1, &SET_A, false, 6);
    assert!(!lethal_hint(&state, HUMAN, None));
}

#[test]
fn r2102000_two_states_that_differ_only_in_the_ais_hidden_cards_give_one_answer() {
    for trapped in [false, true] {
        for health in [6, 20] {
            let a = board("lethal-hint-a", PlayerId::P2, &SET_A, trapped, health);
            let b = board("lethal-hint-b", PlayerId::P2, &SET_B, trapped, health);
            let case = format!("trapped {trapped}, health {health}");
            assert_ne!(hash_state(&a), hash_state(&b), "{case}");
            assert_eq!(
                hash_state(&redact(&a, HUMAN)),
                hash_state(&redact(&b, HUMAN)),
                "{case}"
            );
            let hint = lethal_hint(&a, HUMAN, None);
            assert_eq!(lethal_hint(&b, HUMAN, None), hint, "{case}");
            if !trapped {
                assert_eq!(hint, health == 6, "{case}");
            }
        }
    }
}

// R4595000: an Infinite Assault enemy's deck is dealt from its own set, so the hint and the AI resample its
// unseen cards from Infinite Assault cards alone.

const ASSAULT_A: Hidden = Hidden {
    hand: ["infiniteassault-001", "infiniteassault-002"],
    library: [
        "infiniteassault-003",
        "infiniteassault-004",
        "infiniteassault-005",
    ],
    trap: "infiniteassault-029",
};

const ASSAULT_B: Hidden = Hidden {
    hand: ["infiniteassault-006", "infiniteassault-007"],
    library: [
        "infiniteassault-008",
        "infiniteassault-009",
        "infiniteassault-010",
    ],
    trap: "infiniteassault-148",
};

fn assault_board(seed: &str, hidden: &Hidden, trapped: bool, health: i32) -> GameState {
    let mut state = board(seed, PlayerId::P2, hidden, trapped, health);
    state.players.p1.deck_sets = Some(vec![SetName::InfiniteAssault]);
    state
}

fn sampled_hidden(state: &GameState, rng: &mut Rng) -> Vec<String> {
    let world = determinize(&redact(state, HUMAN), HUMAN, rng, DeterminizeOptions::default());
    let ai = &world.players.p1;
    ai.hand
        .iter()
        .chain(ai.library.iter())
        .chain(ai.backrow.iter().flatten())
        .map(|card| card.def_id.clone())
        .collect()
}

/// R4595000: the hint's worlds deal an Assault deck's hand, library and face-down card from Infinite
/// Assault cards alone, the face-down card from its Traps of the cost it shows; no set named samples all
#[test]
fn r4595000_the_lethal_hint_against_an_assault_deck_samples_infinite_assault_cards() {
    let assault = assault_board("assault-hint", &ASSAULT_A, true, 6);
    let mut rng = Rng::new("r4595000", 0);
    for _ in 0..LETHAL_HINT_DETERMINIZATIONS {
        let hidden = sampled_hidden(&assault, &mut rng);
        assert_eq!(hidden.len(), 6);
        for id in &hidden {
            let def = find_def(None, id).expect("a catalog card");
            assert_eq!(def.set, SetName::InfiniteAssault, "{id}");
            assert!(!def.is_token(), "{id}");
        }
        let trap = find_def(None, &hidden[5]).expect("the face-down card");
        assert!(
            matches!(trap.type_, CardType::Trap | CardType::FieldTrap),
            "{}",
            trap.id
        );
    }
    let mut unnamed = assault.clone();
    unnamed.players.p1.deck_sets = None;
    let mut rng = Rng::new("r4595000", 0);
    let other_sets = (0..LETHAL_HINT_DETERMINIZATIONS)
        .flat_map(|_| sampled_hidden(&unnamed, &mut rng))
        .any(|id| find_def(None, &id).is_some_and(|def| def.set != SetName::InfiniteAssault));
    assert!(other_sets, "a deck that names no set samples every set");
}

/// R4595000, R185: against an Assault deck the hint answers from what the human sees alone and lights a
/// lethal no face-down card can stop
#[test]
fn r4595000_the_lethal_hint_against_an_assault_deck_reads_only_what_the_human_sees() {
    for trapped in [false, true] {
        for health in [6, 20] {
            let a = assault_board("assault-hint-a", &ASSAULT_A, trapped, health);
            let b = assault_board("assault-hint-b", &ASSAULT_B, trapped, health);
            let case = format!("trapped {trapped}, health {health}");
            assert_eq!(
                hash_state(&redact(&a, HUMAN)),
                hash_state(&redact(&b, HUMAN)),
                "{case}"
            );
            let hint = lethal_hint(&a, HUMAN, None);
            assert_eq!(lethal_hint(&b, HUMAN, None), hint, "{case}");
            if !trapped {
                assert_eq!(hint, health == 6, "{case}");
            }
        }
    }
}

/// R4595000 (the sweep), R185: an Assault board whose Glitch Specter (IA #32) reads its controller's
/// face-down cards, redacted for the human, determinizes without reading the placeholder's definition
#[test]
fn r4595000_a_redacted_face_down_card_counts_for_glitch_specter() {
    register_cards();
    let mut state = scenario(json!({
        "seed": "assault-specter",
        "active": PlayerId::P2,
        "p1": {
            "hand": ASSAULT_A.hand,
            "library": ASSAULT_A.library,
            "field": ["infiniteassault-032"],
            "backrow": [{ "def": ASSAULT_A.trap, "faceUp": false }],
        },
        "p2": { "field": ["core-011"] },
    }))
    .state()
    .clone();
    state.players.p1.deck_sets = Some(vec![SetName::InfiniteAssault]);
    let public = redact(&state, HUMAN);
    assert_eq!(
        jackioh_engine::face_down::face_down_count(&public, PlayerId::P1),
        1
    );
    let mut rng = Rng::new("r4595000-specter", 0);
    let world = determinize(&public, HUMAN, &mut rng, DeterminizeOptions::default());
    assert_eq!(
        jackioh_engine::face_down::face_down_count(&world, PlayerId::P1),
        1
    );
}

#[test]
fn r7234000_the_hint_lights_for_a_lethal_beside_a_created_spice() {
    register_cards();
    let mut state = scenario(json!({
        "seed": "lethal-hint-spice",
        "active": HUMAN,
        "p1": { "library": SET_A.library, "health": 4 },
        "p2": { "hand": ["stinkyscape-089", "core-044"], "mana": 1 },
    }))
    .state()
    .clone();
    for card in state.players[HUMAN]
        .hand
        .iter_mut()
        .filter(|card| card.def_id == "stinkyscape-089")
    {
        card.created = Some(true);
    }
    assert!(lethal_hint(&state, HUMAN, None));
}

// R7233000: the human in p2 against an AI hero on a few health behind Big D-fender (Core #1, 0/7, no
// Taunt), with no face-down card. Knife Juggler (TG #18) comes from hand, so it cannot swing this turn. The
// hint's worlds always come from `LETHAL_HINT_SEED`, and what each one rolls shifts with the hidden cards
// its sampling drew before it: each board's AI hand and library are sized so that every world rolls well,
// which each test checks before it asserts the hint.

/// TG #18 Knife Juggler: (1) 3/2, after you summon a Unit, 1 damage to a random enemy.
const JUGGLER: &str = "traininggrounds-018";
/// Core #3 Right-house defender: (1) 1/1 Taunt that can't attack, the summon that throws a knife.
const DEFENDER: &str = "core-003";
/// Core #5 Stockpile: (1) Draw 2, heal.
const STOCKPILE: &str = "core-005";
/// Core #35 Lunar Eclipse: (1) deal 3.
const ECLIPSE: &str = "core-035";
/// Core #8 Mr. Vanilla, a 4/4 for 4: a blank the human cannot pay for this turn.
const VANILLA: &str = "core-008";
/// The Core #3 defenders in the knife board's hand: each throws a knife, so the walk's worlds can each find
/// a hit.
const KNIVES: usize = 3;

/// The AI's hidden cards on a board: Mr. Vanillas in its hand and library.
struct Unseen {
    hand: usize,
    library: usize,
}

fn r7233000_board(
    seed: &str,
    unseen: Unseen,
    hand: Vec<&str>,
    mana: usize,
    library: Vec<&str>,
    health: i32,
) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "turn": 6,
        "active": HUMAN,
        "p1": {
            "health": health,
            "field": ["core-001"],
            "hand": vec![VANILLA; unseen.hand],
            "library": vec![VANILLA; unseen.library],
        },
        "p2": { "hand": hand, "mana": mana, "library": library },
    }))
    .state()
    .clone()
}

/// Knife Juggler, `KNIVES` defenders and `extra` in hand with the crystals for all of them, against an AI on
/// 1.
fn knife_board(extra: &[&'static str]) -> GameState {
    let mut hand = vec![JUGGLER];
    hand.extend(std::iter::repeat_n(DEFENDER, KNIVES));
    hand.extend_from_slice(extra);
    r7233000_board(
        "r7233000-knife",
        Unseen { hand: 3, library: 5 },
        hand,
        1 + KNIVES + extra.len(),
        vec![VANILLA, VANILLA, VANILLA],
        1,
    )
}

/// The hint's own worlds (`lethal_hint`): `LETHAL_HINT_DETERMINIZATIONS` samples of what the human sees,
/// drawn in turn from one stream on `LETHAL_HINT_SEED`.
fn hint_worlds(state: &GameState) -> Vec<GameState> {
    let public = redact(state, HUMAN);
    let mut rng = Rng::new(LETHAL_HINT_SEED, 0);
    (0..LETHAL_HINT_DETERMINIZATIONS)
        .map(|_| determinize(&public, HUMAN, &mut rng, DeterminizeOptions::default()))
        .collect()
}

/// The line the solver `decide` uses proves on the hint's worlds within the hint's nodes.
fn solver_wins_on_the_hints_worlds(state: &GameState) -> bool {
    let counter = create_node_counter(LETHAL_HINT_NODES, None);
    find_lethal(
        &hint_worlds(state),
        HUMAN,
        &counter,
        LETHAL_HINT_NODES,
        Prices::NONE,
    )
    .is_some()
}

/// R7233000: Knife Juggler then three defenders, each knife hitting the AI's hero on 1 or its Big D-fender
/// at random: every one of the hint's worlds rolls a hit, so the solver `decide` uses proves the line on
/// them, but the match rolls its own knives and the hint stays dark
#[test]
fn r7233000_a_win_a_random_knife_must_roll_keeps_the_hint_dark() {
    let state = knife_board(&[]);
    assert!(
        solver_wins_on_the_hints_worlds(&state),
        "the hint's worlds each roll a knife into the hero"
    );
    assert!(!lethal_hint(&state, HUMAN, None));
}

/// R7233000: Stockpile draws two of a library holding one Lunar Eclipse, which would finish the AI on 3:
/// every one of the hint's worlds draws it, but the human's real library may not
#[test]
fn r7233000_a_win_that_draws_its_burn_keeps_the_hint_dark() {
    let state = r7233000_board(
        "r7233000-draw",
        Unseen { hand: 0, library: 3 },
        vec![STOCKPILE],
        2,
        vec![VANILLA, VANILLA, ECLIPSE],
        3,
    );
    assert!(
        solver_wins_on_the_hints_worlds(&state),
        "the hint's worlds each draw the Eclipse"
    );
    assert!(!lethal_hint(&state, HUMAN, None));
}

/// R7233000: the knife board with a Lunar Eclipse in hand: the line the solver `decide` uses finds first is
/// a knife's, but the hint refuses every knife line and still finds the Eclipse into the hero on 1, which
/// leaves nothing to chance
#[test]
fn r7233000_a_win_with_nothing_to_chance_still_lights_the_hint() {
    let state = knife_board(&[ECLIPSE]);
    let eclipse = state.players[HUMAN]
        .hand
        .iter()
        .find(|card| card.def_id == ECLIPSE)
        .map(|card| card.id.clone())
        .expect("the Eclipse is in hand");
    let counter = create_node_counter(LETHAL_HINT_NODES, None);
    let first = find_lethal(
        &hint_worlds(&state),
        HUMAN,
        &counter,
        LETHAL_HINT_NODES,
        Prices::NONE,
    )
    .expect("the solver finds a line");
    assert!(
        !first
            .iter()
            .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == eclipse)),
        "the solver's first line throws knives: {first:?}"
    );
    assert!(lethal_hint(&state, HUMAN, None));
}
