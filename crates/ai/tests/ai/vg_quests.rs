//! Vainglorious wave 2's quests in the AI (#7996, slice VG-S's #96 Hero's Journey and #215 Frozen Through
//! Time). Hero's Journey's ban was a panic in `redact`, not its own fault (R7996000): the opponent's VG #103
//! Crystal Hoarder summed Spell Damage over a face-down backrow card `redact` had made a placeholder, which
//! R7985001's guard now skips. Frozen Through Time needs no list of its own (R7996001): the search plays it,
//! and its Winters, by their text, and holds The First Winter over a hand it would ruin (R9124000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, card_by_id, register_cards};

/// VG #96 Hero's Journey, a (2) Field Spell quest whose Cry adds a random Epic Disciple.
const HEROS_JOURNEY: &str = "vainglorious-096";
/// VG #103 Crystal Hoarder, a (1) 2/2 with +1/+1 for each Spell Damage its controller has.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
/// Classic #23 Devil's Pact, a Field Spell printing Spell Damage +1 (R1563002).
const DEVILS_PACT: &str = "classic-023";
/// Core #41 Sheepish, a Trap that waits for an enemy Unit's play.
const SHEEPISH: &str = "core-041";
/// VG #215 Frozen Through Time, a (1) Field Spell quest whose Cry adds The First Winter.
const FROZEN_THROUGH_TIME: &str = "vainglorious-215";
/// VG #215.1 The First Winter, a (2) Spell: transform your hand into Permafrost.
const FIRST_WINTER: &str = "vainglorious-215-1";
const FILLER: &str = "core-005";
/// Core #8 Mr. Vanilla, a plain Unit to hold in hand.
const VANILLA: &str = "core-008";
/// Core #25 4-mana 7/7, a live Unit the AI cannot yet afford with two mana.
const SEVEN_SEVEN: &str = "core-025";
/// A strong (2) Unit, worth more this turn than either (3) one.
const TWO_DROP: &str = "stand-in (2) 6/6";
const THREE_DROP: &str = "stand-in (3) 2/2";

fn decided(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut ai_options(seed, AI_BUDGET)).expect("a decision")
}

fn played_def(state: &GameState, action: &ActionBody) -> Option<String> {
    match action {
        ActionBody::Play { instance_id, .. } => {
            card_by_id(state, instance_id).map(|card| card.def_id.clone())
        }
        _ => None,
    }
}

fn played(state: &GameState, decision: &Decision) -> Option<String> {
    played_def(state, &decision.action)
}

/// The opponent stands a Crystal Hoarder beside a face-up Devil's Pact and a face-down Sheepish; the AI
/// holds `hand` with `mana`.
fn hoarder_board(hand: &[&str], mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-vg-quests-hoarder",
        "active": "p1",
        "turn": 7,
        "p1": { "hand": hand, "mana": mana, "library": [FILLER, FILLER, FILLER, FILLER] },
        "p2": {
            "field": [CRYSTAL_HOARDER],
            "backrow": [
                { "def": DEVILS_PACT, "faceUp": true, "lane": 1 },
                { "def": SHEEPISH, "faceUp": false, "lane": 2 },
            ],
            "library": [FILLER, FILLER, FILLER, FILLER],
        },
    }))
    .state()
    .clone()
}

fn hoarder_of(state: &GameState) -> CardInstance {
    state.players[HUMAN]
        .units
        .iter()
        .flatten()
        .filter_map(|pile| pile.first())
        .find(|card| card.def_id == CRYSTAL_HOARDER)
        .cloned()
        .expect("the Hoarder stands")
}

/// R7996000: `redact` hides the Sheepish and recomputes the layers, which runs the Hoarder's aura over
/// the placeholder; by R7985001 it reads the Devil's Pact's Spell Damage and no face of the placeholder.
#[test]
fn r7996000_redact_reads_crystal_hoarders_spell_damage_past_a_set_card() {
    let state = hoarder_board(&[VANILLA], 1);
    let hoarder = hoarder_of(&state);
    let truth = unit_view(&state, &hoarder);
    assert_eq!(
        (truth.attack, truth.health),
        (3, 3),
        "Devil's Pact's Spell Damage +1 counts"
    );

    let seen = redact(&state, AI);
    let set = seen.players[HUMAN]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == HIDDEN_DEF_ID);
    assert!(set.is_some(), "the Sheepish is a placeholder");
    let shown = unit_view(&seen, &hoarder_of(&seen));
    assert_eq!((shown.attack, shown.health), (truth.attack, truth.health));
}

/// R7996000: sweep:easy:vainglorious-096:4's position, in short: the AI holds Hero's Journey and the mana for
/// it across that board, and its decision plays the quest rather than panicking in `redact` (R7985001).
#[test]
fn r7996000_the_ai_plays_heros_journey_with_no_search_panic() {
    let state = hoarder_board(&[HEROS_JOURNEY], 2);
    let decision = decided(&state, "ai-vg-quests-journey");
    assert_eq!(played(&state, &decision).as_deref(), Some(HEROS_JOURNEY));
}

/// R7996001: with its one mana and nothing else to spend it on, the AI casts Frozen Through Time, whose Cry
/// adds The First Winter.
#[test]
fn r7996001_the_ai_casts_frozen_through_time() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-vg-quests-winter",
        "active": "p1",
        "turn": 3,
        "p1": { "hand": [FROZEN_THROUGH_TIME], "mana": 1, "library": [FILLER, FILLER, FILLER, FILLER] },
        "p2": { "library": [FILLER, FILLER, FILLER, FILLER] },
    }))
    .state()
    .clone();
    let decision = decided(&state, "ai-vg-quests-winter");
    assert_eq!(played(&state, &decision).as_deref(), Some(FROZEN_THROUGH_TIME));
}

/// R7996001, R9124000: with Frozen Through Time's quest on the field and two mana, The First Winter is the only
/// card the AI can play, and it holds it: the cast would turn three live 4-mana 7/7s (2.2 each) into Permafrost
/// it cannot afford ((9) by its turn's end, 1.3 each), and nothing in the evaluation prices the quest's step.
#[test]
fn r7996001_r9124000_the_ai_holds_the_first_winter_when_it_is_its_only_play() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-vg-quests-first-winter",
        "active": "p1",
        "turn": 7,
        "p1": {
            "hand": [FIRST_WINTER, SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN],
            "mana": 2,
            "backrow": [{ "def": FROZEN_THROUGH_TIME, "faceUp": true, "lane": 1 }],
            "library": [FILLER, FILLER, FILLER, FILLER],
        },
        "p2": { "library": [FILLER, FILLER, FILLER, FILLER] },
    }))
    .state()
    .clone();
    let plays: Vec<Option<String>> = legal_actions(&state, AI)
        .iter()
        .filter(|action| matches!(action, ActionBody::Play { .. }))
        .map(|action| played_def(&state, action))
        .collect();
    assert!(!plays.is_empty(), "The First Winter is in reach");
    assert!(
        plays.iter().all(|def| def.as_deref() == Some(FIRST_WINTER)),
        "The First Winter is the only play: {plays:?}"
    );
    let decision = decided(&state, "ai-vg-quests-first-winter");
    assert_eq!(played(&state, &decision), None, "decided {:?}", decision.action);
}

/// R9124000: with a (2) Unit to play and two (3) cards to keep, the AI plays the Unit and leaves its last two
/// mana unspent rather than cast The First Winter.
#[test]
fn r9124000_the_ai_casts_its_unit_and_not_the_first_winter() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-vg-quests-unit-first",
        "active": "p1",
        "turn": 9,
        "p1": {
            "hand": [FIRST_WINTER, TWO_DROP, THREE_DROP, THREE_DROP],
            "mana": 4,
            "library": [FILLER, FILLER, FILLER, FILLER],
        },
        "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
    }))
    .state()
    .clone();
    for seed in [
        "ai-vg-quests-unit-1",
        "ai-vg-quests-unit-2",
        "ai-vg-quests-unit-3",
    ] {
        let turn = play_ai_turn(&state, AI, &mut ai_options(seed, AI_BUDGET));
        let plays: Vec<String> = turn
            .decisions
            .iter()
            .filter_map(|decision| match &decision.action {
                ActionBody::Play { instance_id, .. } => state.players[AI]
                    .hand
                    .iter()
                    .find(|card| card.id == *instance_id)
                    .map(|card| card.def_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(plays, [TWO_DROP], "{seed}");
    }
}
