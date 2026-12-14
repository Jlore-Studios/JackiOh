//! Slice VG-B's scenes (R5865662): the Hard AI plays the held set's board clear VG #1 Cataclysm Black
//! where the clear buys it the board and holds it where it would cost it its own, and spends an Item's plain
//! Activate (VG #15 Sprint Boots) where it opens a lethal line, though neither is listed in `AI_SEARCH`.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards};

const CATACLYSM: &str = "vainglorious-001";
const BOOTS: &str = "vainglorious-015";
const STOCKPILE: &str = "core-005";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, STOCKPILE, VANILLA, STOCKPILE];

/// The AI's turn (p1): `hand`, `backrow`, its field `own` against `enemy`, its hero at `health` and the
/// human's at `life`.
fn scene(
    seed: &str,
    hand: Value,
    backrow: Value,
    own: Value,
    enemy: Value,
    health: i32,
    life: i32,
) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "backrow": backrow, "field": own, "library": LIBRARY, "mana": 6 },
        "p2": { "hand": [STOCKPILE], "field": enemy, "library": LIBRARY },
    }))
    .state()
    .clone();
    state.players.p1.hero.health = health;
    state.players.p2.hero.health = life;
    state
}

fn line(state: &GameState, seed: &str) -> Vec<ActionBody> {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .expect("the AI acts")
        .line
}

fn plays(line: &[ActionBody], state: &GameState, def_id: &str) -> bool {
    let ids: Vec<&str> = state
        .players
        .p1
        .hand
        .iter()
        .filter(|card| card.def_id == def_id)
        .map(|card| card.id.as_str())
        .collect();
    line.iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if ids.contains(&instance_id.as_str())))
}

#[test]
fn r5865662_hard_casts_cataclysm_black_against_a_board_that_would_kill_it() {
    let seed = "vg-b-clear";
    let big = "stand-in (5) 8/8";
    let state = scene(
        seed,
        json!([CATACLYSM, STOCKPILE]),
        json!([]),
        json!([]),
        json!([big, big, big]),
        12,
        30,
    );
    assert!(
        plays(&line(&state, seed), &state, CATACLYSM),
        "the clear saves it from 24 damage"
    );
}

#[test]
fn r5865662_hard_holds_cataclysm_black_when_the_board_is_its_own() {
    let seed = "vg-b-hold";
    let big = "stand-in (5) 8/8";
    let state = scene(
        seed,
        json!([CATACLYSM, STOCKPILE]),
        json!([]),
        json!([big, big, big]),
        json!(["stand-in (1) 1/1"]),
        30,
        30,
    );
    assert!(
        !plays(&line(&state, seed), &state, CATACLYSM),
        "the clear would cost it three 8/8s for a 1/1"
    );
}

#[test]
fn r5865662_hard_gives_a_fresh_unit_charge_with_sprint_boots_for_lethal() {
    let seed = "vg-b-boots";
    let state = scene(
        seed,
        json!(["stand-in (1) 4/4"]),
        json!([{ "def": BOOTS, "radiant": true, "faceUp": true }]),
        json!([]),
        json!([]),
        30,
        4,
    );
    let boots = state
        .players
        .p1
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == BOOTS)
        .expect("the Boots")
        .id
        .clone();
    let line = line(&state, seed);
    assert!(
        line.iter().any(
            |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == boots)
        ),
        "Charge opens the 4 damage the hero has left: {line:?}"
    );
}
