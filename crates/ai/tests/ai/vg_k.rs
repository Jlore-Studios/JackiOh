//! Slice VG-K's scenes, Vainglorious wave 2's group of plain Spells, Infusions and Units (#7988).
//! R7988000: VG #128 Ultimate Bravery is a `discount_def_ids` card, so a beam one line wide still plays on
//! from its cast into the (0) Items it adds. R7988001: the Hard AI plays the group's other judged cards by
//! their text, with no list of their own: VG #110 Baron's Power Play where the clear wins it the board (and
//! holds it where it would cost its own), VG #93 Crystal Infusion before a damaging Spell, VG #100, #102 and
//! #139 on an open turn, and VG #138 Big Haul with mana left for what it adds (held, on its base face, with
//! none, as its Items are Temporary 1).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, ids, register_cards};

const BRAVERY: &str = "vainglorious-128";
const POWER_PLAY: &str = "vainglorious-110";
const CRYSTAL_INFUSION: &str = "vainglorious-093";
const STREET_MAGICIAN: &str = "vainglorious-100";
const JAMAZON: &str = "vainglorious-102";
const SUBSCRIPTION: &str = "vainglorious-139";
const BIG_HAUL: &str = "vainglorious-138";
const FIREBALL: &str = "vainglorious-204";
const STOCKPILE: &str = "core-005";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, STOCKPILE, VANILLA, STOCKPILE];

/// The AI's turn (p1) at `mana`: `hand`, its field `own` against `enemy`, its hero at `health` and the
/// human's at `life`.
fn scene(seed: &str, hand: Value, own: Value, enemy: Value, mana: i32, health: i32, life: i32) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed, "active": AI, "turn": 9,
        "p1": { "hand": hand, "field": own, "library": LIBRARY, "mana": mana },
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

/// Whether `line` plays a card of `def_id` the AI holds in `state`.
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

fn keys(lines: &[Line]) -> Vec<Vec<String>> {
    lines
        .iter()
        .map(|line| line.actions.iter().map(action_key).collect())
        .collect()
}

#[test]
fn r7988000_a_beam_one_line_wide_plays_a_free_item_after_ultimate_bravery() {
    for radiant in [false, true] {
        let seed = format!("vg-k-bravery-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": BRAVERY, "radiant": radiant }, VANILLA]),
            json!([]),
            json!(["stand-in (3) 4/4"]),
            4,
            30,
            30,
        );
        let bravery = state
            .players
            .p1
            .hand
            .iter()
            .find(|card| card.def_id == BRAVERY)
            .expect("Ultimate Bravery in hand")
            .id
            .clone();
        let held = ids(&state.players.p1.hand);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(&state, AI, &budget_counter(), narrow, Prices::NONE);
        let plays_an_added_item = |line: &Line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == bravery)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        };
        assert!(
            lines.iter().any(plays_an_added_item),
            "Radiant {radiant}: a line casts Ultimate Bravery, then a (0) Item it added: {:?}",
            keys(&lines)
        );
    }
}

#[test]
fn r7988000_hard_casts_ultimate_bravery_with_the_mana_for_it() {
    for radiant in [false, true] {
        let seed = format!("vg-k-bravery-cast-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": BRAVERY, "radiant": radiant }]),
            json!([]),
            json!(["stand-in (3) 4/4"]),
            4,
            30,
            30,
        );
        let line = line(&state, &seed);
        assert!(
            plays(&line, &state, BRAVERY),
            "Radiant {radiant}: five (0) Items for 4 mana: {line:?}"
        );
    }
}

#[test]
fn r7988001_hard_casts_barons_power_play_against_a_board_that_would_kill_it() {
    for radiant in [false, true] {
        let seed = format!("vg-k-power-play-{radiant}");
        let big = "stand-in (5) 8/8";
        let state = scene(
            &seed,
            json!([{ "def": POWER_PLAY, "radiant": radiant }, STOCKPILE]),
            json!([]),
            json!([big, big, big]),
            6,
            12,
            30,
        );
        let line = line(&state, &seed);
        assert!(
            plays(&line, &state, POWER_PLAY),
            "Radiant {radiant}: the clear saves it from 24 damage: {line:?}"
        );
    }
}

#[test]
fn r7988001_hard_holds_barons_power_play_when_the_board_is_its_own() {
    let seed = "vg-k-power-play-hold";
    let big = "stand-in (5) 8/8";
    let state = scene(
        seed,
        json!([POWER_PLAY, STOCKPILE]),
        json!([big, big, big]),
        json!(["stand-in (1) 1/1"]),
        6,
        30,
        30,
    );
    let line = line(&state, seed);
    assert!(
        !plays(&line, &state, POWER_PLAY),
        "the base face's clear would cost it three 8/8s for a 1/1: {line:?}"
    );
}

#[test]
fn r7988001_hard_lays_crystal_infusion_before_its_damaging_spell() {
    let seed = "vg-k-crystal-infusion";
    let state = scene(
        seed,
        json!([CRYSTAL_INFUSION, FIREBALL]),
        json!([]),
        json!(["stand-in (4) 7/7"]),
        3,
        30,
        30,
    );
    let line = line(&state, seed);
    let infusion = state
        .players
        .p1
        .hand
        .iter()
        .find(|card| card.def_id == CRYSTAL_INFUSION)
        .expect("Crystal Infusion in hand")
        .id
        .clone();
    let fireball = state
        .players
        .p1
        .hand
        .iter()
        .find(|card| card.def_id == FIREBALL)
        .expect("Fireball in hand")
        .id
        .clone();
    let at = |id: &str| {
        line.iter()
            .position(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id))
    };
    assert!(
        matches!((at(&infusion), at(&fireball)), (Some(lay), Some(cast)) if lay < cast),
        "its Spell Damage +1 lets the Fireball kill the 7/7: {line:?}"
    );
}

#[test]
fn r7988001_hard_plays_street_magician_after_a_card_for_its_combo() {
    let seed = "vg-k-street-magician";
    let state = scene(
        seed,
        json!([STREET_MAGICIAN, VANILLA]),
        json!([]),
        json!(["stand-in (1) 1/1"]),
        2,
        30,
        30,
    );
    let line = line(&state, seed);
    assert!(
        plays(&line, &state, STREET_MAGICIAN),
        "a 3/4 and a (0) Item for 1 mana: {line:?}"
    );
}

#[test]
fn r7988001_hard_casts_jamazon_jrime_on_an_open_turn() {
    for radiant in [false, true] {
        let seed = format!("vg-k-jamazon-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": JAMAZON, "radiant": radiant }]),
            json!([]),
            json!([]),
            4,
            30,
            30,
        );
        let line = line(&state, &seed);
        assert!(
            plays(&line, &state, JAMAZON),
            "Radiant {radiant}: a (0) Item each turn for the game: {line:?}"
        );
    }
}

#[test]
fn r7988001_hard_casts_consumable_subscription_on_an_open_turn() {
    for radiant in [false, true] {
        let seed = format!("vg-k-subscription-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": SUBSCRIPTION, "radiant": radiant }]),
            json!([]),
            json!([]),
            3,
            30,
            30,
        );
        let line = line(&state, &seed);
        assert!(
            plays(&line, &state, SUBSCRIPTION),
            "Radiant {radiant}: a (0) Consumable now and each turn: {line:?}"
        );
    }
}

#[test]
fn r7988001_hard_casts_big_haul_with_mana_to_spend_on_what_it_adds() {
    for radiant in [false, true] {
        let seed = format!("vg-k-haul-{radiant}");
        let state = scene(
            &seed,
            json!([{ "def": BIG_HAUL, "radiant": radiant }]),
            json!([]),
            json!(["stand-in (3) 4/4"]),
            3,
            30,
            30,
        );
        let line = line(&state, &seed);
        assert!(
            plays(&line, &state, BIG_HAUL),
            "Radiant {radiant}: three Consumable-Items for (0): {line:?}"
        );
    }
}

#[test]
fn r7988001_hard_holds_a_base_big_haul_with_no_mana_for_its_temporary_items() {
    let seed = "vg-k-haul-hold";
    let state = scene(
        seed,
        json!([BIG_HAUL]),
        json!([]),
        json!(["stand-in (3) 4/4"]),
        0,
        30,
        30,
    );
    let line = line(&state, seed);
    assert!(
        !plays(&line, &state, BIG_HAUL),
        "its Temporary 1 Items would leave the hand unplayed at the turn's end: {line:?}"
    );
}
