//! Vainglorious wave 2, slice VG-T's Heroes and their Disciples in the AI (#7997, the sweep of record
//! `training/history/sweep-2026-12-19.md`): VG #123 Commander of the Guard, banned there for one decision
//! re-timed slow (R7997000), and VG #91 Coronation (R7997001), #97 Apex Predator Dario (R7997002), #106 Lyra
//! (R7997003) and #107 Professor's Pet (R7997004), watched for one play each in pass 1. These pin the plays the
//! search already makes on a board where each is plainly right, so none takes a list, hold, weight or reading:
//! a Disciple's Cry makes its Hero (R9652001), scored on the board as it lands, and a Heroic option is a play `legal_actions` lists (R5865020).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, every_card, register_cards};

/// VG #123 Commander of the Guard (3) 2/6, Disciple of Catherine: adds her and summons two Guard Protectors.
const COMMANDER: &str = "vainglorious-123";
/// VG #44 Catherine, the Hero the Commander adds.
const CATHERINE: &str = "vainglorious-044";
const PROTECTOR: &str = "vainglorious-123-1";
/// VG #91 Coronation (1), Quickdraw: a random Heroic card and its Disciple to hand.
const CORONATION: &str = "vainglorious-091";
/// VG #97 Apex Predator Dario (3) 4/1, Disciple of Yates.
const DARIO: &str = "vainglorious-097";
/// VG #69 Yates, Dario's Hero.
const YATES: &str = "vainglorious-069";
const MOUSE: &str = "vainglorious-097-1";
/// VG #106 Lyra, Heroic (3) 3/7 Flying, Ranged.
const LYRA: &str = "vainglorious-106";
/// VG #107 Professor's Pet (2) 1/4, Disciple of Lyra.
const PET: &str = "vainglorious-107";
/// A vanilla of the Commander's and Dario's cost, the play beside each.
const THREE_DROP: &str = "stand-in (3) 3/3";
/// A vanilla of the Pet's cost, the play beside it.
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

/// R7997000: three mana and no Catherine: Hard plays the Commander over a vanilla of its cost, adding
/// Catherine and summoning two Guard Protectors.
#[test]
fn r7997000_hard_plays_commander_of_the_guard_for_catherine_and_her_guards() {
    let seed = "vg-t-commander";
    let state = board(
        seed,
        json!({ "hand": [COMMANDER, THREE_DROP], "mana": 3 }),
        json!({ "hand": [LIB] }),
    );
    let commander = instance_of(&state, COMMANDER);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &commander), "{:?}", turn.actions);
    assert_eq!(hand_holds(&turn.state, CATHERINE), 1, "the Cry adds Catherine");
    assert_eq!(
        units_named(&turn.state, AI, PROTECTOR),
        2,
        "and summons two Guard Protectors"
    );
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

/// R7997002: no Yates anywhere: Hard plays Dario over a vanilla of its cost, adding Yates and three MOUSEs,
/// which it may play at once at (0).
#[test]
fn r7997002_hard_plays_dario_for_yates_and_three_mice() {
    let seed = "vg-t-dario";
    let state = board(
        seed,
        json!({ "hand": [DARIO, THREE_DROP], "mana": 3 }),
        json!({ "hand": [LIB] }),
    );
    let dario = instance_of(&state, DARIO);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &dario), "{:?}", turn.actions);
    assert_eq!(hand_holds(&turn.state, YATES), 1, "the Cry adds Yates");
    assert_eq!(
        every_card(&turn.state)
            .into_iter()
            .filter(|card| card.def_id == MOUSE)
            .count(),
        3,
        "and three MOUSEs"
    );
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

/// R7997004: no Lyra anywhere: Hard plays the Pet over a vanilla of its cost, adding Lyra.
#[test]
fn r7997004_hard_plays_professors_pet_for_lyra() {
    let seed = "vg-t-pet";
    let state = board(
        seed,
        json!({ "hand": [PET, TWO_DROP], "mana": 2 }),
        json!({ "hand": [LIB] }),
    );
    let pet = instance_of(&state, PET);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &pet), "{:?}", turn.actions);
    assert_eq!(hand_holds(&turn.state, LYRA), 1, "the Cry adds Lyra");
}
