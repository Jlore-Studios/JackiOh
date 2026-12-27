//! Vainglorious wave 2, the heroes of #13 to #40 the sweep of record banned or watched (#7984,
//! `training/history/sweep-2026-12-19.md`): VG #36 Tanyay and #39 Coldlight Joracle, each banned for
//! decisions re-timed slow that this branch's sweep of them did not repeat, and #34 Taka, which this
//! branch's sweep watched again on its pass-1 sample. These pin the plays the search already makes on a
//! board where each is plainly right, so no reading of any is owed: Radiant Tanyay over a vanilla of its
//! cost and size (R437's mark banks a share of its Frozen Grumpjaw, which `can_swing` reads as no threat
//! before the steal), Joracle on an open turn its mana pays for, and Radiant Taka over a vanilla of its
//! cost.
//!
//! R9517000 (#9517): on a busy turn too, Hard plays base Tanyay and K-Pop Fanatic, whose pending steal the
//! evaluation counts at `allured_share`. Both scenes fail at `marked_share`'s half.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, every_card, register_cards};

/// VG #36 Tanyay (3) 2/2; Radiant "Cry: Summon a Frozen Grumpjaw for your opponent. It is Allured".
const TANYAY: &str = "vainglorious-036";
/// VG #35 Grumpjaw, the 3/10 Tanyay summons.
const GRUMPJAW: &str = "vainglorious-035";
/// The play beside it: a vanilla of Radiant Tanyay's cost and size.
const ALTERNATIVE: &str = "stand-in (3) 4/4";
/// VG #39 Coldlight Joracle (2) 2/2, "Cry: Each player draws 2 cards".
const JORACLE: &str = "vainglorious-039";
/// VG #34 Taka (2); Radiant a 6/4 with Evasive, Frenzy and Poisonous.
const TAKA: &str = "vainglorious-034";
/// The play beside Taka: a vanilla of its cost.
const TWO_DROP: &str = "stand-in (2) 2/3";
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

#[test]
fn hard_plays_radiant_tanyay_over_a_vanilla_of_its_cost_and_size() {
    let seed = "vg-wave2-tanyay";
    let state = board(
        seed,
        json!({ "hand": [{ "def": TANYAY, "radiant": true }, ALTERNATIVE], "mana": 3 }),
        json!({ "hand": [LIB] }),
    );
    let tanyay = instance_of(&state, TANYAY);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &tanyay), "{:?}", turn.actions);
    let grumpjaw = units_on_field_of(&turn.state, HUMAN)
        .into_iter()
        .find(|unit| unit.def_id == GRUMPJAW)
        .expect("the Cry summons a Grumpjaw for the opponent");
    assert!(grumpjaw.frozen.is_some(), "the Radiant face Freezes it");
    assert!(
        turn.state
            .marks
            .as_ref()
            .is_some_and(|marks| marks.iter().any(|mark| mark.instance_id == grumpjaw.id)),
        "the Allure marks it for the steal (R437)"
    );
}

#[test]
fn hard_plays_coldlight_joracle_on_an_open_turn_its_mana_pays_for() {
    let seed = "vg-wave2-joracle";
    let state = board(
        seed,
        json!({ "hand": [JORACLE, LIB], "mana": 2 }),
        json!({ "hand": [LIB, LIB, LIB] }),
    );
    let joracle = instance_of(&state, JORACLE);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &joracle), "{:?}", turn.actions);
    assert_eq!(
        turn.state.players[AI].hand.len(),
        3,
        "the Cry draws 2 into the held card"
    );
}

#[test]
fn hard_plays_radiant_taka_over_a_vanilla_of_its_cost() {
    let seed = "vg-wave2-taka";
    let state = board(
        seed,
        json!({ "hand": [{ "def": TAKA, "radiant": true }, TWO_DROP], "mana": 2 }),
        json!({ "hand": [LIB], "field": [{ "def": "stand-in (0) 5/5", "lane": 3 }] }),
    );
    let taka = instance_of(&state, TAKA);
    let turn = hard_turn(&state, seed);
    assert!(played(&turn, &taka), "{:?}", turn.actions);
}

/// Core #50 K-Pop Fanatic (3) 1/1, "Cry: Allure an enemy permanent".
const KPOP: &str = "core-050";
/// The rng seeds each busy scene is played on.
const BUSY_SEEDS: [&str; 4] = ["busy-1", "busy-2", "busy-3", "busy-4"];

/// Hard's turn on `state` plays `def_id` and leaves the Allure's mark on p2's `prey`.
fn assert_allures(state: &GameState, def_id: &str, prey: &str) {
    let card = instance_of(state, def_id);
    for seed in BUSY_SEEDS {
        let turn = hard_turn(state, seed);
        assert!(played(&turn, &card), "{seed}: {:?}", turn.actions);
        let target = units_on_field_of(&turn.state, HUMAN)
            .into_iter()
            .find(|unit| unit.def_id == prey)
            .unwrap_or_else(|| panic!("{seed}: {prey} is on p2's side"));
        assert!(
            turn.state
                .marks
                .as_ref()
                .is_some_and(|marks| marks.iter().any(|mark| mark.instance_id == target.id)),
            "{seed}: the Allure marks {prey} (R437)"
        );
    }
}

#[test]
fn r9517000_hard_plays_base_tanyay_on_a_busy_turn() {
    for mana in [4, 5] {
        let state = board(
            "vg-busy",
            json!({
                "hand": [TANYAY, "stand-in (1) 2/2", "stand-in (1) 1/3", "stand-in (2) 3/3", "stand-in (2) 2/4"],
                "mana": mana,
            }),
            json!({ "hand": [LIB, LIB, LIB], "field": [{ "def": "stand-in (5) 5/5", "lane": 3 }] }),
        );
        assert_allures(&state, TANYAY, GRUMPJAW);
    }
}

#[test]
fn r9517000_hard_allures_an_enemy_5_5_with_k_pop_fanatic_on_a_busy_turn() {
    let prey = "stand-in (5) 5/5";
    let state = board(
        "vg-busy",
        json!({
            "hand": [KPOP, "stand-in (2) 3/3", "stand-in (2) 4/2", "stand-in (3) 4/4", "stand-in (1) 2/2"],
            "field": [{ "def": "stand-in (0) 3/3", "lane": 2 }, { "def": "stand-in (0) 4/3", "lane": 4 }],
            "mana": 5,
        }),
        json!({ "hand": [LIB, LIB, LIB], "field": [{ "def": prey, "lane": 3 }] }),
    );
    assert_allures(&state, KPOP, prey);
}
