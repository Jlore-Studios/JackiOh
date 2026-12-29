//! Slice VG-O's scenes (#7992): VG #195 Black Hands priced and set (R7992000), and the slice's watched
//! cards played unlisted (R7992001).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, budget_counter, register_cards};

const BLACK_HANDS: &str = "vainglorious-195";
const UNLICENSED: &str = "core-085";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

fn board(seed: &str, mut p1: Value, mut p2: Value) -> GameState {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "turn": 9, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn vanillas(n: usize) -> Value {
    json!(vec![VANILLA; n])
}

fn priced(state: &GameState) -> (Vec<TrapPrice>, usize) {
    let counter = budget_counter();
    let prices = trap_prices(state, AI, &counter);
    (prices, counter.used())
}

fn price_of(prices: &[TrapPrice], def_id: &str) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == AI)
        .map(|entry| entry.price)
}

fn black_hands(radiant: bool) -> Value {
    json!({ "def": BLACK_HANDS, "radiant": radiant })
}

#[test]
fn r7992000_a_trap_revealed_by_the_second_unit_play_is_priced_by_two_probe_casts() {
    assert_eq!(AI_TRAP_PROBE_ENEMY_UNIT_PLAYS, 2);
    for radiant in [false, true] {
        let state = board(
            "vg-o-black-hands-priced",
            json!({ "backrow": [black_hands(radiant)] }),
            json!({ "hand": vanillas(2) }),
        );
        let (prices, used) = priced(&state);
        let price = price_of(&prices, BLACK_HANDS)
            .unwrap_or_else(|| panic!("Radiant {radiant}: the second cast reveals it: {prices:?}"));
        assert!(
            price > 0.0,
            "Radiant {radiant}: two enemy 4/4s that fight each other are worth it: {price}"
        );
        assert!(
            (1..=AI_TRAP_PROBE_NODES).contains(&used),
            "Radiant {radiant}: {used} nodes"
        );
    }
}

#[test]
fn r7992000_a_trap_revealed_by_the_first_unit_play_keeps_its_price() {
    let state = board(
        "ai-trap-unlicensed",
        json!({ "backrow": [UNLICENSED], "field": vanillas(2) }),
        json!({ "hand": vanillas(1) }),
    );
    let (prices, used) = priced(&state);
    let price = price_of(&prices, UNLICENSED).expect("the first cast reveals it");
    assert!(price > 0.0, "{price}");
    assert_eq!(
        (format!("{price:.6}"), used),
        (UNLICENSED_PRICE.to_string(), UNLICENSED_NODES),
        "one cast staged, beside one for its twin"
    );
}

/// Unlicensed Experimentation's price and nodes, read with `AI_TRAP_PROBE_ENEMY_UNIT_PLAYS` at 1.
const UNLICENSED_PRICE: &str = "17.300000";
const UNLICENSED_NODES: usize = 3;

/// The AI's turn: Black Hands (Radiant when `radiant`) alone in hand, 2 crystals, the foe holding 3 Units.
fn black_hands_scene(seed: &str, radiant: bool) -> GameState {
    board(
        seed,
        json!({ "hand": [black_hands(radiant)], "mana": 2 }),
        json!({ "hand": vanillas(3) }),
    )
}

fn sets(state: &GameState, seed: &str, budget: SearchBudget, def_id: &str) -> (bool, Vec<ActionBody>) {
    let turn = play_ai_turn(state, AI, &mut ai_options(seed, budget));
    let set = turn.state.players[AI]
        .backrow
        .iter()
        .flatten()
        .any(|card| card.def_id == def_id);
    (set, turn.actions.into_iter().map(|action| action.body).collect())
}

#[test]
fn r7992000_hard_sets_black_hands_against_an_opponent_with_two_units_to_play() {
    for radiant in [false, true] {
        for seed in ["vg-o-black-hands-set", "vg-o-black-hands-set-2"] {
            let state = black_hands_scene(seed, radiant);
            let (prices, _) = priced(&state);
            assert!(
                price_of(&prices, BLACK_HANDS).is_some_and(|price| price > 0.0),
                "Radiant {radiant}, {seed}: {prices:?}"
            );
            for budget in [AI_GATE_BUDGET, AI_BUDGET] {
                let (set, actions) = sets(&state, seed, budget, BLACK_HANDS);
                assert!(set, "Radiant {radiant}, {seed} at {budget:?}: {actions:?}");
            }
        }
    }
}

const RONA: &str = "vainglorious-153";
const HALCYON_FOLD: &str = "vainglorious-187";
const SOVEREIGNS_RISE: &str = "vainglorious-219";
const ENTRENCH: &str = "vainglorious-126";
const THROWCON: &str = "vainglorious-196";

/// The turn by which VG #187 costs (4) and #219 (8), at one less a turn.
const HALCYON_FOLD_TURN: i32 = 16;
const SOVEREIGNS_RISE_TURN: i32 = 17;

/// The AI's turn 9 (p1): `card` (on its Radiant face when `radiant`) alone in hand with `mana` crystals, its
/// field `own` against `enemy`, the opponent holding a Vanilla.
fn play_scene(seed: &str, card: &str, radiant: bool, mana: i32, own: Value, enemy: Value) -> GameState {
    board(
        seed,
        json!({ "hand": [{ "def": card, "radiant": radiant }], "field": own, "mana": mana }),
        json!({ "hand": vanillas(1), "field": enemy }),
    )
}

/// Whether the Hard AI's turn on `state` plays its hand's `def_id`, and its actions.
fn plays(state: &GameState, seed: &str, def_id: &str) -> (bool, Vec<ActionBody>) {
    let ids: Vec<String> = state.players[AI]
        .hand
        .iter()
        .filter(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .collect();
    let turn = play_ai_turn(state, AI, &mut ai_options(seed, AI_BUDGET));
    let actions: Vec<ActionBody> = turn.actions.into_iter().map(|action| action.body).collect();
    let played = actions
        .iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if ids.contains(instance_id)));
    (played, actions)
}

fn assert_plays(seed: &str, card: &str, mana: i32, own: Value, enemy: Value, why: &str) {
    assert_plays_on(None, seed, card, mana, (own, enemy), why);
}

/// `assert_plays` on `turn` in place of turn 9.
fn assert_plays_on(
    turn: Option<i32>,
    seed: &str,
    card: &str,
    mana: i32,
    (own, enemy): (Value, Value),
    why: &str,
) {
    for radiant in [false, true] {
        let mut state = play_scene(seed, card, radiant, mana, own.clone(), enemy.clone());
        state.turn = turn.unwrap_or(state.turn);
        let (played, actions) = plays(&state, seed, card);
        assert!(played, "{card} (Radiant {radiant}) {why}: {actions:?}");
    }
}

#[test]
fn r7992001_hard_plays_rona_on_curve_against_a_board_it_outfights() {
    assert_plays(
        "vg-o-rona",
        RONA,
        3,
        json!([]),
        json!(["stand-in (2) 2/2"]),
        "a 6/3 First Strike for its 3 crystals, its hand's only card",
    );
}

#[test]
fn r7992001_hard_casts_halcyon_fold_once_the_turns_have_cheapened_it() {
    assert_plays_on(
        Some(HALCYON_FOLD_TURN),
        "vg-o-halcyon-fold",
        HALCYON_FOLD,
        4,
        (json!([]), json!(["stand-in (3) 3/3"])),
        "four Units for 4 crystals on turn 16",
    );
}

#[test]
fn r7992001_hard_casts_sovereigns_rise_once_the_turns_have_cheapened_it() {
    assert_plays_on(
        Some(SOVEREIGNS_RISE_TURN),
        "vg-o-sovereigns-rise",
        SOVEREIGNS_RISE,
        8,
        (json!([]), json!(["stand-in (3) 3/3"])),
        "nine summons for 8 crystals on turn 17",
    );
}

#[test]
fn r7992001_hard_plays_entrench_with_no_unit_to_lose_a_zone_to() {
    assert_plays(
        "vg-o-entrench",
        ENTRENCH,
        4,
        json!([]),
        json!(["stand-in (3) 4/4", "stand-in (3) 4/4"]),
        "two Defense-Items against two attackers, with no Unit of its own to lock out",
    );
}

#[test]
fn r7992001_hard_plays_certified_throwcon_with_nothing_else_to_spend_on() {
    assert_plays(
        "vg-o-throwcon",
        THROWCON,
        5,
        json!([]),
        json!(["stand-in (3) 3/3"]),
        "a Field Spell and its two Contraptions for its 5 crystals, its hand's only card",
    );
}
