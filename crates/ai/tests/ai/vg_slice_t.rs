//! Vainglorious wave 2, slice VG-T's Heroes and their Disciples in the AI (#7997, the sweep of record
//! `training/history/sweep-2026-12-19.md`): VG #123 Commander of the Guard, banned there for one decision
//! re-timed slow (R7997000), and VG #91 Coronation (R7997001), #97 Deathstalker Dario (R7997002), #106 Lyra
//! (R7997003) and #107 Professor's Pet (R7997004), watched for one play each in pass 1. These pin the plays the
//! search already makes on a board where each is plainly right, so none takes a list, hold, weight or reading:
//! a Disciple's Cry is its Hero fetched, or the Mighty line once its Hero is Mighty (R7760010), both scored on
//! the board as they land, and a Heroic option is a play `legal_actions` lists (R5865020).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, every_card, register_cards};

/// VG #123 Commander of the Guard (3) 2/6, Disciple of Catherine: fetches her and summons two Sheep.
const COMMANDER: &str = "vainglorious-123";
/// VG #44 Catherine, the Hero the Commander fetches.
const CATHERINE: &str = "vainglorious-044";
const SHEEP: &str = "core-t-sheep";
/// VG #91 Coronation (1), Quickdraw: a random Heroic card and its Disciple to hand.
const CORONATION: &str = "vainglorious-091";
/// VG #97 Deathstalker Dario (2) 4/1, Disciple of Yates.
const DARIO: &str = "vainglorious-097";
/// VG #69 Yates, Dario's Hero.
const YATES: &str = "vainglorious-069";
const MOUSE: &str = "vainglorious-097-1";
const COMPANION: &str = "vainglorious-097-2";
/// VG #106 Lyra, Heroic (3) 3/7 Flying, Ranged.
const LYRA: &str = "vainglorious-106";
/// VG #107 Professor's Pet (2) 1/4, Disciple of Lyra.
const PET: &str = "vainglorious-107";
/// A vanilla of the Commander's cost, the play beside it.
const THREE_DROP: &str = "stand-in (3) 3/3";
/// A vanilla of Dario's and the Pet's cost, the play beside each.
const TWO_DROP: &str = "stand-in (2) 2/3";
/// Dies to the base eternal hunt's 2 damage.
const TWO_HEALTH: &str = "stand-in (1) 2/2";
const LIB: &str = "stand-in (3) 3/3";
const LIBRARY: &[&str] = &[LIB, LIB, LIB, LIB, LIB, LIB];

fn board(seed: &str, p1: Value, p2: Value) -> GameState {
    register_cards();
    let mut p1 = p1;
    p1["library"] = json!(LIBRARY);
    let mut p2 = p2;
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn instance_of(state: &GameState, def_id: &str) -> String {
    every_card(state)
        .into_iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def_id} is in the scene"))
}

/// The Heroic card `def_id` of the AI's made Mighty, as its Disciple's Cry reads it (R7760010).
fn make_mighty(state: &mut GameState, def_id: &str) {
    let id = instance_of(state, def_id);
    let card = jackioh_engine::state::find_instance_mut(state, &id).expect("the Heroic card");
    let mut memory = card.heroic.clone().unwrap_or_default();
    memory.mighty = Some(true);
    card.heroic = Some(memory);
    assert!(jackioh_engine::heroic_mighty(state, AI, def_id));
}

fn hard_turn(state: &GameState, seed: &str) -> AiTurnResult {
    play_ai_turn(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
}

fn played(turn: &AiTurnResult, instance: &str) -> bool {
    turn.actions
        .iter()
        .any(|action| matches!(&action.body, ActionBody::Play { instance_id, .. } if instance_id == instance))
}

fn hand_holds(state: &GameState, def_id: &str) -> usize {
    state.players[AI]
        .hand
        .iter()
        .filter(|card| card.def_id == def_id)
        .count()
}

fn units_named(state: &GameState, player: PlayerId, def_id: &str) -> usize {
    units_on_field_of(state, player)
        .into_iter()
        .filter(|unit| unit.def_id == def_id)
        .count()
}

/// R7997000: three mana and no Catherine: Hard plays the Commander over a vanilla of its cost, fetching
/// Catherine and summoning two Sheep.
#[test]
fn r7997000_hard_plays_commander_of_the_guard_for_catherine_and_her_sheep() {
    let seed = "vg-t-commander";
    let state = board(
        seed,
        json!({ "hand": [COMMANDER, THREE_DROP], "mana": 3 }),
        json!({ "hand": [LIB] }),
    );
    let commander = instance_of(&state, COMMANDER);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &commander), "{:?}", turn.actions);
    assert_eq!(hand_holds(&turn.state, CATHERINE), 1, "the Cry fetches Catherine");
    assert_eq!(units_named(&turn.state, AI, SHEEP), 2, "and summons two Sheep");
}

/// R7997001: an open turn with its one mana spare: Hard casts Coronation for a Heroic card and its Disciple.
#[test]
fn r7997001_hard_casts_coronation_on_a_spare_turn() {
    let seed = "vg-t-coronation";
    let state = board(
        seed,
        json!({ "hand": [CORONATION], "mana": 1 }),
        json!({ "hand": [LIB] }),
    );
    let coronation = instance_of(&state, CORONATION);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &coronation), "{:?}", turn.actions);
    assert!(
        !turn.state.players[AI].hand.is_empty(),
        "the Cry adds a Heroic card to the emptied hand"
    );
}

/// R7997002: a Mighty Yates on the AI's field and three enemy 2/2s: Hard plays Dario over a vanilla of its cost,
/// and the eternal hunt kills all three and summons the build-a-companion.
#[test]
fn r7997002_hard_plays_dario_for_the_eternal_hunt_beside_a_mighty_yates() {
    let seed = "vg-t-dario-hunt";
    let mut state = board(
        seed,
        json!({ "hand": [DARIO, TWO_DROP], "mana": 2, "field": [{ "def": YATES, "lane": 5 }] }),
        json!({
            "hand": [LIB],
            "field": [
                { "def": TWO_HEALTH, "lane": 1 },
                { "def": TWO_HEALTH, "lane": 2 },
                { "def": TWO_HEALTH, "lane": 3 },
            ],
        }),
    );
    make_mighty(&mut state, YATES);
    let dario = instance_of(&state, DARIO);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &dario), "{:?}", turn.actions);
    assert_eq!(
        units_named(&turn.state, HUMAN, TWO_HEALTH),
        0,
        "the hunt kills every 2/2"
    );
    assert!(
        every_card(&turn.state)
            .into_iter()
            .any(|card| card.def_id == COMPANION && card.controller == AI),
        "and summons the build-a-companion"
    );
}

/// R7997002: no Yates anywhere: Hard plays Dario over a vanilla of its cost, fetching Yates and three MOUSEs.
#[test]
fn r7997002_hard_plays_dario_to_fetch_yates_and_go_hunting() {
    let seed = "vg-t-dario-fetch";
    let state = board(
        seed,
        json!({ "hand": [DARIO, TWO_DROP], "mana": 2 }),
        json!({ "hand": [LIB] }),
    );
    let dario = instance_of(&state, DARIO);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &dario), "{:?}", turn.actions);
    assert_eq!(hand_holds(&turn.state, YATES), 1, "the Cry fetches Yates");
    assert_eq!(hand_holds(&turn.state, MOUSE), 3, "and three MOUSEs");
}

/// R7997003: three mana and Lyra beside a vanilla of her cost: Hard plays her, with an option declared.
#[test]
fn r7997003_hard_plays_lyra_and_declares_an_option() {
    let seed = "vg-t-lyra";
    let state = board(
        seed,
        json!({ "hand": [LYRA, THREE_DROP], "mana": 3 }),
        json!({ "hand": [LIB], "field": [{ "def": TWO_HEALTH, "lane": 3 }] }),
    );
    let lyra = instance_of(&state, LYRA);
    let turn = hard_turn(&state, seed);
    let modes = turn.actions.iter().find_map(|action| match &action.body {
        ActionBody::Play {
            instance_id, modes, ..
        } if *instance_id == lyra => Some(modes.clone().unwrap_or_default()),
        _ => None,
    });
    let modes = modes.unwrap_or_else(|| panic!("plays Lyra: {:?}", turn.actions));
    assert!(!modes.is_empty(), "declares an option: {modes:?}");
}

/// R7997004: a Mighty Lyra on the AI's field: Hard plays the Pet over a vanilla of its cost, and its Cry casts
/// Appropriations rather than fetch a second Lyra.
#[test]
fn r7997004_hard_plays_professors_pet_beside_a_mighty_lyra() {
    let seed = "vg-t-pet-mighty";
    let mut state = board(
        seed,
        json!({ "hand": [PET, TWO_DROP], "mana": 2, "field": [{ "def": LYRA, "lane": 5 }] }),
        json!({ "hand": [LIB] }),
    );
    make_mighty(&mut state, LYRA);
    let pet = instance_of(&state, PET);
    let library = state.players[AI].library.len();
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &pet), "{:?}", turn.actions);
    assert_eq!(
        hand_holds(&turn.state, LYRA),
        0,
        "the Mighty line fetches no Lyra"
    );
    assert_eq!(
        turn.state.players[AI].library.len(),
        library,
        "and shuffles in no Books"
    );
}

/// R7997004: no Lyra anywhere: Hard plays the Pet over a vanilla of its cost, fetching Lyra.
#[test]
fn r7997004_hard_plays_professors_pet_to_fetch_lyra() {
    let seed = "vg-t-pet-fetch";
    let state = board(
        seed,
        json!({ "hand": [PET, TWO_DROP], "mana": 2 }),
        json!({ "hand": [LIB] }),
    );
    let pet = instance_of(&state, PET);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &pet), "{:?}", turn.actions);
    assert_eq!(hand_holds(&turn.state, LYRA), 1, "the Cry fetches Lyra");
}
