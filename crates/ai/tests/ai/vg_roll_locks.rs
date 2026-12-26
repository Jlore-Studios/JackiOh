//! VG #125 and #163 to #171 in search (#7994): each is played by its text, with no reading of its own.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, every_card, register_cards};

const BLACKFEATHER: &str = "vainglorious-125";
const ROLL_LOCK_TOP: &str = "vainglorious-163";
const ROLL_LOCK_BOT: &str = "vainglorious-167";
const SWEAR_ROLL: &str = "vainglorious-171";
const ROLL_LOCKS: [&str; 5] = [
    ROLL_LOCK_TOP,
    "vainglorious-164",
    "vainglorious-165",
    "vainglorious-166",
    ROLL_LOCK_BOT,
];
const CRYSTAL_HOARDER: &str = "vainglorious-103";
/// A Trap: face-down, the other seat reads it as `ai:hidden`.
const SHEEPISH: &str = "core-041";
const META_PLAYS: &str = "vainglorious-169";
/// Core #8 Mr. Vanilla, a 4/4 Human.
const HUMAN_VANILLA: &str = "core-008";
const UNTAGGED: &str = "stand-in (3) 4/4";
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

fn decide_at(state: &GameState, seat: PlayerId, seed: &str) -> Decision {
    decide(state, seat, &mut AiOptions::new(create_rng(seed, 0))).expect("the seat acts")
}

fn allure_marked(state: &GameState, instance: &str) -> bool {
    state
        .marks
        .as_ref()
        .is_some_and(|marks| marks.iter().any(|mark| mark.instance_id == instance))
}

#[test]
fn r7994000_hard_casts_roll_lock_top_over_a_vanilla_of_its_cost() {
    let seed = "vg-roll-lock-top";
    let state = board(
        seed,
        json!({ "hand": [ROLL_LOCK_TOP, "stand-in (4) 4/4"], "mana": 4 }),
        json!({ "hand": [LIB] }),
    );
    let lock = instance_of(&state, ROLL_LOCK_TOP);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &lock), "{:?}", turn.actions);
    assert!(
        units_on_field_of(&turn.state, AI).len() >= 2,
        "its two Losers stand: {:?}",
        turn.actions
    );
    assert!(
        turn.state.players[AI]
            .hand
            .iter()
            .any(|card| card.def_id == BLACKFEATHER),
        "its six Units reach the hand, Blackfeather among them"
    );
}

/// A Cry's random choice (R1869001) may move one of the pair away.
#[test]
fn r7994001_hard_casts_meta_plays_over_a_vanilla_of_its_cost() {
    let seed = "vg-meta-plays";
    let state = board(
        seed,
        json!({ "hand": [META_PLAYS, "stand-in (4) 4/4"], "mana": 4 }),
        json!({ "hand": [LIB] }),
    );
    let meta = instance_of(&state, META_PLAYS);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &meta), "{:?}", turn.actions);
    assert!(
        !units_on_field_of(&turn.state, AI).is_empty(),
        "its Units stand: {:?}",
        turn.actions
    );
}

#[test]
fn r7994002_hard_plays_blackfeather_and_allures_a_human() {
    let seed = "vg-blackfeather-base";
    let state = board(
        seed,
        json!({ "hand": [BLACKFEATHER], "mana": 3 }),
        json!({ "hand": [LIB], "field": [{ "def": HUMAN_VANILLA, "lane": 3 }] }),
    );
    let blackfeather = instance_of(&state, BLACKFEATHER);
    let human = instance_of(&state, HUMAN_VANILLA);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &blackfeather), "{:?}", turn.actions);
    assert!(allure_marked(&turn.state, &human), "{:?}", turn.actions);
    assert!(
        units_on_field_of(&turn.state, HUMAN)
            .iter()
            .any(|unit| unit.id == human),
        "the Allured Human waits for the steal at the start of the AI's next turn"
    );
}

#[test]
fn r7994002_hard_plays_a_radiant_blackfeather_and_allures_a_non_human() {
    let seed = "vg-blackfeather-radiant";
    let state = board(
        seed,
        json!({ "hand": [{ "def": BLACKFEATHER, "radiant": true }], "mana": 3 }),
        json!({ "hand": [LIB], "field": [{ "def": UNTAGGED, "lane": 3 }] }),
    );
    let blackfeather = instance_of(&state, BLACKFEATHER);
    let target = instance_of(&state, UNTAGGED);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &blackfeather), "{:?}", turn.actions);
    assert!(allure_marked(&turn.state, &target), "{:?}", turn.actions);
}

/// R7985001: no `ai:hidden` panic in either seat's search.
#[test]
fn r7994003_roll_lock_bot_and_its_six_raise_no_hidden_card_panic() {
    let seed = "vg-roll-lock-bot";
    let state = board(
        seed,
        json!({ "hand": [{ "def": ROLL_LOCK_BOT, "radiant": true }], "mana": 4, "backrow": [SHEEPISH] }),
        json!({ "hand": [LIB], "field": [{ "def": CRYSTAL_HOARDER, "lane": 3 }], "backrow": [SHEEPISH] }),
    );
    let lock = instance_of(&state, ROLL_LOCK_BOT);
    let first = decide_at(&state, AI, seed);
    assert_eq!(first.first_sim_panic, None);
    assert_eq!(first.stats.sim_panics, 0);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &lock), "{:?}", turn.actions);
    assert_eq!(turn.state.active, HUMAN, "the AI's turn is over");
    let reply = decide_at(&turn.state, HUMAN, seed);
    assert_eq!(reply.first_sim_panic, None);
    assert_eq!(reply.stats.sim_panics, 0);
}

#[test]
fn r7994004_hard_casts_swear_roll_for_a_roll_lock() {
    let seed = "vg-swear-roll";
    let state = board(
        seed,
        json!({ "hand": [SWEAR_ROLL, LIB], "mana": 0 }),
        json!({ "hand": [LIB] }),
    );
    let swear = instance_of(&state, SWEAR_ROLL);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &swear), "{:?}", turn.actions);
    let sworn = turn.state.players[AI]
        .hand
        .iter()
        .filter(|card| ROLL_LOCKS.contains(&card.def_id.as_str()))
        .count();
    assert_eq!(sworn, 1, "{:?}", turn.actions);
}
