//! Vainglorious wave 2's group of VG-R's Mobile Losers, ICE, Glory and the shop (#7995): the Hard AI plays each
//! by its text, with no list, hold or weight of its own. R7995000: VG #4 Mobile Losers onto an empty field.
//! R7995001: VG #98 ICE with the mana for it, and Hit Job over a second ICE once its Once Per Game is spent.
//! R7995002: VG #99 Glory, and a Disenchant of one of its Items that makes another affordable. R7995003: VG #111 Jacobi Trash
//! Plebian against a board of costly Units. R7995004: VG #217 KY's Archive, both Discovers answered.
//! R7995005: VG #101 VG Item Shop, the market opened, bought from and left.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, register_cards};

const LOSERS: &str = "vainglorious-004";
const FIVE: [&str; 5] = [
    "vainglorious-004-1",
    "vainglorious-004-2",
    "vainglorious-004-3",
    "vainglorious-004-4",
    "vainglorious-004-5",
];
const ICE: &str = "vainglorious-098";
const GLORY: &str = "vainglorious-099";
const SHOP: &str = "vainglorious-101";
const JACOBI: &str = "vainglorious-111";
const ARCHIVE: &str = "vainglorious-217";
/// Core #16 Hit Job: (3) Destroy target unit.
const HIT_JOB: &str = "core-016";
const LIB: &str = "stand-in (3) 3/3";
const LIBRARY: &[&str] = &[LIB, LIB, LIB, LIB, LIB, LIB];

/// The AI's turn (p1) at `mana`: `hand`, its field `own` against `enemy`.
fn scenario_at(seed: &str, hand: Value, own: Value, enemy: Value, mana: i32) -> Scenario {
    register_cards();
    scenario(json!({
        "seed": seed, "active": AI, "turn": 9,
        "p1": { "hand": hand, "field": own, "library": LIBRARY, "mana": mana },
        "p2": { "hand": [LIB], "field": enemy, "library": LIBRARY },
    }))
}

fn scene(seed: &str, hand: Value, own: Value, enemy: Value, mana: i32) -> GameState {
    scenario_at(seed, hand, own, enemy, mana).state().clone()
}

fn options(seed: &str) -> AiOptions<'static> {
    AiOptions::new(create_rng(seed, 0))
}

fn line(state: &GameState, seed: &str) -> Vec<ActionBody> {
    decide(state, AI, &mut options(seed)).expect("the AI acts").line
}

fn hard_turn(state: &GameState, seed: &str) -> AiTurnResult {
    play_ai_turn(state, AI, &mut options(seed))
}

fn held(state: &GameState, def_id: &str) -> Vec<String> {
    state
        .players
        .p1
        .hand
        .iter()
        .filter(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .collect()
}

fn plays_in_line(line: &[ActionBody], state: &GameState, def_id: &str) -> bool {
    let ids = held(state, def_id);
    line.iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if ids.contains(instance_id)))
}

fn played(turn: &AiTurnResult, instance: &str) -> bool {
    turn.actions
        .iter()
        .any(|action| matches!(&action.body, ActionBody::Play { instance_id, .. } if instance_id == instance))
}

fn trace(turn: &AiTurnResult) -> Vec<String> {
    turn.actions
        .iter()
        .map(|action| action_key(&action.body))
        .collect()
}

#[test]
fn r7995000_hard_casts_mobile_losers_onto_an_empty_field() {
    for radiant in [false, true] {
        let seed = format!("vg-r-losers-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": LOSERS, "radiant": radiant }, LIB]),
            json!([]),
            json!(["stand-in (2) 2/2", "stand-in (2) 2/2"]),
            4,
        );
        let losers = held(&state, LOSERS).remove(0);
        let turn = hard_turn(&state, &seed);
        assert!(
            played(&turn, &losers),
            "Radiant {radiant}: five bodies for 4 mana: {:?}",
            trace(&turn)
        );
        // The board as the cast leaves it, before Jungle Mobile Loser's End of turn attack.
        let mut cast = state.clone();
        for action in &turn.actions {
            cast = act(&cast, AI, &action.body);
            if matches!(&action.body, ActionBody::Play { instance_id, .. } if *instance_id == losers) {
                break;
            }
        }
        let lanes: Vec<String> = (1..=jackioh_engine::config::UNIT_ZONES)
            .filter_map(|lane| {
                card_at(
                    &cast,
                    ZoneRef {
                        player: AI,
                        row: Row::Units,
                        lane,
                    },
                )
            })
            .map(|card| card.def_id.clone())
            .collect();
        let expected: Vec<String> = FIVE.iter().map(|id| id.to_string()).collect();
        assert_eq!(
            lanes, expected,
            "Radiant {radiant}: the five left to right (R7780000)"
        );
    }
}

#[test]
fn r7995001_hard_casts_ice_with_mana_to_spare() {
    for radiant in [false, true] {
        let seed = format!("vg-r-ice-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": ICE, "radiant": radiant }]),
            json!([]),
            json!(["stand-in (3) 3/3"]),
            5,
        );
        let line = line(&state, &seed);
        assert!(
            plays_in_line(&line, &state, ICE),
            "Radiant {radiant}: a pack summoned for 5 mana: {line:?}"
        );
    }
}

#[test]
fn r7995001_hard_holds_a_second_ice_once_spent() {
    let seed = "vg-r-ice-spent";
    let threat = "stand-in (5) 6/6";
    let mut s = scenario_at(seed, json!([ICE, ICE, HIT_JOB]), json!([]), json!([threat]), 10);
    let first = held(s.state(), ICE).remove(0);
    s.play(first.as_str(), json!({}));
    let state = s.state().clone();
    assert!(
        jackioh_engine::prelude::once_per_game_spent(&state, AI, ICE),
        "the first ICE spent its Once Per Game"
    );
    assert_eq!(state.players.p1.mana.current, 5, "mana for one of the two");
    let line = line(&state, seed);
    assert!(
        !plays_in_line(&line, &state, ICE) && plays_in_line(&line, &state, HIT_JOB),
        "a second ICE still plays but does nothing (R7760000), so the 5 mana goes to Hit Job on the 6/6: {line:?}"
    );
}

#[test]
fn r7995002_hard_casts_glory() {
    for radiant in [false, true] {
        let seed = format!("vg-r-glory-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": GLORY, "radiant": radiant }]),
            json!([]),
            json!(["stand-in (3) 3/3"]),
            2,
        );
        let line = line(&state, &seed);
        assert!(
            plays_in_line(&line, &state, GLORY),
            "Radiant {radiant}: three Items for 2 mana: {line:?}"
        );
    }
}

/// The Items a resolved Glory added to the AI's hand, each with its `disenchantDiscount`.
fn glory_items(state: &GameState) -> Vec<CardInstance> {
    state
        .players
        .p1
        .hand
        .iter()
        .filter(|card| {
            card.enchantments
                .iter()
                .flatten()
                .any(|entry| matches!(entry, Enchantment::DisenchantDiscount { .. }))
        })
        .cloned()
        .collect()
}

/// A resolved Glory from `seed`, its Items and what each costs.
fn resolved_glory(seed: &str) -> (Scenario, Vec<CardInstance>, Vec<i32>) {
    let mut s = scenario_at(seed, json!([GLORY]), json!([]), json!([]), 10);
    s.play(GLORY, json!({}));
    let items = glory_items(s.state());
    let costs = items.iter().map(|card| play_cost(s.state(), card)).collect();
    (s, items, costs)
}

/// The Items are a roll (R380): Hard does not always give one up to reach an Item costing below 2.
#[test]
fn r7995002_hard_disenchants_a_glory_item_to_afford_another() {
    let dealt = seed_where("vg-r-glory-disenchant", |seed| {
        resolved_glory(seed).2.iter().all(|cost| *cost >= 2)
    });
    let seed = dealt.as_str();
    let (mut s, items, costs) = resolved_glory(seed);
    assert_eq!(items.len(), 3, "Glory added three Items");
    let cheapest = *costs.iter().min().expect("three Items");
    // One short of every Item: only a Disenchant of one brings another in reach.
    s.state_mut().players.p1.mana.current = cheapest - 1;
    let state = s.state().clone();
    let turn = hard_turn(&state, seed);
    let ids: Vec<&str> = items.iter().map(|card| card.id.as_str()).collect();
    let disenchanted = turn
        .actions
        .iter()
        .any(|action| matches!(&action.body, ActionBody::Disenchant { instance_id } if ids.contains(&instance_id.as_str())));
    let played_item = items.iter().any(|card| played(&turn, &card.id));
    assert!(
        disenchanted && played_item,
        "costs {costs:?} with {} mana: a Disenchant, then an Item: {:?}",
        cheapest - 1,
        trace(&turn)
    );
}

#[test]
fn r7995003_hard_plays_jacobi_against_a_costly_board() {
    for radiant in [false, true] {
        let seed = format!("vg-r-jacobi-{radiant}");
        let big = "stand-in (7) 6/6";
        let state = scene(
            &seed,
            json!([{ "def": JACOBI, "radiant": radiant }, LIB]),
            json!([]),
            json!([big, big]),
            4,
        );
        let line = line(&state, &seed);
        assert!(
            plays_in_line(&line, &state, JACOBI),
            "Radiant {radiant}: its Cry sends two 7-cost Units back to hand: {line:?}"
        );
    }
}

#[test]
fn r7995004_hard_casts_kys_archive_and_answers_both_discovers() {
    for radiant in [false, true] {
        let seed = format!("vg-r-archive-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": ARCHIVE, "radiant": radiant }]),
            json!([]),
            json!(["stand-in (3) 3/3"]),
            1,
        );
        let archive = held(&state, ARCHIVE).remove(0);
        let turn = hard_turn(&state, &seed);
        assert!(played(&turn, &archive), "Radiant {radiant}: {:?}", trace(&turn));
        assert!(
            turn.state.pending.is_none(),
            "Radiant {radiant}: both Discovers answered"
        );
        // Which card it takes follows the roll, and one that costs 0 it may play at once.
        let p1 = &turn.state.players.p1;
        let fielded = p1
            .units
            .iter()
            .flatten()
            .flatten()
            .chain(p1.backrow.iter().flatten());
        let version = p1
            .hand
            .iter()
            .chain(fielded)
            .chain(&p1.graveyard)
            .find(|card| past_card_of(&card.def_id) != card.def_id)
            .unwrap_or_else(|| panic!("Radiant {radiant}: a past version added: {:?}", trace(&turn)));
        assert_eq!(version.radiant, radiant, "on the cast's face");
    }
}

#[test]
fn r7995005_hard_opens_the_item_shop_buys_and_leaves() {
    for radiant in [false, true] {
        let seed = format!("vg-r-shop-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": SHOP, "radiant": radiant }]),
            json!([]),
            json!(["stand-in (3) 3/3"]),
            1,
        );
        let shop = held(&state, SHOP).remove(0);
        let before = state.players.p1.hand.len();
        let turn = hard_turn(&state, &seed);
        assert!(played(&turn, &shop), "Radiant {radiant}: {:?}", trace(&turn));
        assert!(turn.state.pending.is_none(), "Radiant {radiant}: the market left");
        assert!(
            turn.state.players.p1.hand.len() >= before,
            "Radiant {radiant}: an Item bought for the shop it spent: {:?}",
            trace(&turn)
        );
    }
}
