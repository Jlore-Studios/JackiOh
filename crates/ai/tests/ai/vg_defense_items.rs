//! Vainglorious wave 2's Defense Items and opening cards (#7980): the Hard AI sets VG #9 Slumbering Husk
//! where its cap keeps its Units alive against the board's hits (R7980000), sets VG #214 Capacitor Plate before
//! its heal and swings the Unit the heal rushed (R7980001), casts the Radiant VG #1 Cataclysm Black beside a
//! board of its own (R7980002), and sets VG #8 Aegis (R7980003), VG #10 Lifespring (R7980004) and VG #11
//! Fountain of Renewal (R7980005) by their text, with no reading of their own.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const CATACLYSM: &str = "vainglorious-001";
const AEGIS: &str = "vainglorious-008";
const HUSK: &str = "vainglorious-009";
const LIFESPRING: &str = "vainglorious-010";
const FOUNTAIN: &str = "vainglorious-011";
const PLATE: &str = "vainglorious-214";
const FIG: &str = "core-047";
const STOCKPILE: &str = "core-005";
/// A library of cards no scene can afford, so a draw changes no line.
const LIBRARY: &[&str] = &[
    "stand-in (9) 9/9",
    "stand-in (9) 9/9",
    "stand-in (9) 9/9",
    "stand-in (9) 9/9",
];
const SMALL: &str = "stand-in (3) 2/2";
const SIX: &str = "stand-in (3) 3/6";
const BIG: &str = "stand-in (5) 8/8";

/// The AI's turn (p1) with `mana`: `hand`, its field `own` against `enemy`, its hero at `health` and the
/// human's at `life`.
fn scene(seed: &str, mana: i32, hand: Value, own: Value, enemy: Value, health: i32, life: i32) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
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

/// Where in `line` the AI plays its hand's `def_id`, if it does.
fn play_at(line: &[ActionBody], state: &GameState, def_id: &str) -> Option<usize> {
    let ids: Vec<&str> = state
        .players
        .p1
        .hand
        .iter()
        .filter(|card| card.def_id == def_id)
        .map(|card| card.id.as_str())
        .collect();
    line.iter()
        .position(|action| matches!(action, ActionBody::Play { instance_id, .. } if ids.contains(&instance_id.as_str())))
}

#[test]
fn r7980000_hard_sets_radiant_slumbering_husk_before_a_board_that_hits_past_its_cap() {
    let seed = "vg-husk-set";
    let state = scene(
        seed,
        3,
        json!([{ "def": HUSK, "radiant": true }, SMALL]),
        json!([SIX, SIX]),
        json!([BIG, BIG]),
        30,
        30,
    );
    let line = line(&state, seed);
    assert!(
        play_at(&line, &state, HUSK).is_some(),
        "a 2-damage cap makes each 3/6 outlast two more of the 8/8s' hits: {line:?}"
    );
}

#[test]
fn r7980000_hard_keeps_slumbering_husk_against_an_empty_board() {
    let seed = "vg-husk-set";
    let state = scene(
        seed,
        3,
        json!([{ "def": HUSK, "radiant": true }, SMALL]),
        json!([SIX, SIX]),
        json!([]),
        30,
        30,
    );
    let line = line(&state, seed);
    assert!(
        play_at(&line, &state, HUSK).is_none() && play_at(&line, &state, SMALL).is_some(),
        "with nothing to hit them the cap saves no Unit, and the 2/2 is the better play: {line:?}"
    );
}

#[test]
fn r7980001_hard_sets_capacitor_plate_before_its_heal_and_swings_the_rushed_unit() {
    let seed = "vg-plate";
    let state = scene(
        seed,
        5,
        json!([PLATE, FIG]),
        json!([{ "def": "stand-in (4) 5/8", "damage": 6, "sick": true }]),
        json!(["stand-in (4) 4/4"]),
        30,
        30,
    );
    let unit = state.players.p1.units[0]
        .as_ref()
        .and_then(|pile| pile.last())
        .expect("the sick Unit")
        .id
        .clone();
    let line = line(&state, seed);
    let plate = play_at(&line, &state, PLATE).expect("the Plate is set");
    // The Fig, or the Plate's own Activate since R10742017.
    let heal = line
        .iter()
        .position(|action| match action {
            ActionBody::Play {
                targets: Some(targets),
                ..
            }
            | ActionBody::Activate {
                targets: Some(targets),
                ..
            } => targets
                .iter()
                .any(|target| matches!(target, Selection::Instance { instance_id } if *instance_id == unit)),
            _ => false,
        })
        .expect("the sick Unit is healed");
    assert!(
        plate < heal,
        "the Plate lands before the heal it rushes: {line:?}"
    );
    assert!(play_at(&line, &state, FIG).is_some(), "the Fig is cast: {line:?}");
    assert!(
        line[heal..]
            .iter()
            .any(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == unit)),
        "the healed Unit, rushed, kills the 4/4 the turn it could not have swung: {line:?}"
    );
}

#[test]
fn r7980002_hard_casts_radiant_cataclysm_black_beside_a_board_of_its_own() {
    let seed = "vg-cataclysm-radiant";
    let state = scene(
        seed,
        6,
        json!([{ "def": CATACLYSM, "radiant": true }, STOCKPILE]),
        json!([SIX, SIX]),
        json!([BIG, BIG, BIG]),
        30,
        30,
    );
    let line = line(&state, seed);
    assert!(
        play_at(&line, &state, CATACLYSM).is_some(),
        "the Radiant face destroys only the three 8/8s and keeps its two 3/6s: {line:?}"
    );
}

#[test]
fn r7980003_hard_sets_aegis_with_its_units_on_the_board() {
    let seed = "vg-aegis";
    let state = scene(seed, 4, json!([AEGIS]), json!([SIX, SIX]), json!([BIG]), 30, 30);
    let line = line(&state, seed);
    assert!(
        play_at(&line, &state, AEGIS).is_some(),
        "the aura's Immune to Spells is a keyword on each of its Units: {line:?}"
    );
}

#[test]
fn r7980004_hard_sets_lifespring_with_its_hero_hurt() {
    let seed = "vg-lifespring";
    let state = scene(seed, 2, json!([LIFESPRING]), json!([SIX]), json!([]), 10, 30);
    let line = line(&state, seed);
    assert!(
        play_at(&line, &state, LIFESPRING).is_some(),
        "its End of turn heals 8 of the hero's 20 missing health, each turn it stays: {line:?}"
    );
}

#[test]
fn r7980005_hard_sets_fountain_of_renewal_with_its_hero_hurt() {
    let seed = "vg-fountain";
    let state = scene(seed, 4, json!([FOUNTAIN]), json!([SIX]), json!([]), 10, 30);
    let line = line(&state, seed);
    assert!(
        play_at(&line, &state, FOUNTAIN).is_some(),
        "its End of turn heals 8 of the hero's 20 missing health, each turn it stays: {line:?}"
    );
}

#[test]
fn r7980000_reads_the_cap_off_a_redacted_board() {
    register_cards();
    let state = scenario(json!({
        "seed": "vg-husk-redacted",
        "p1": {
            "hand": [STOCKPILE],
            "field": [SIX],
            "backrow": [{ "def": HUSK, "radiant": true, "faceUp": true }],
            "library": LIBRARY,
        },
        "p2": {
            "hand": [STOCKPILE],
            "field": [BIG],
            "backrow": [{ "def": "vainglorious-006", "faceUp": false }],
            "library": LIBRARY,
        },
    }))
    .state()
    .clone();
    let redacted = observe::redact(&state, AI);
    assert!(
        redacted
            .players
            .p2
            .backrow
            .iter()
            .flatten()
            .any(|card| card.def_id == observe::HIDDEN_DEF_ID),
        "the face-down Trap is hidden from the AI"
    );
    assert_eq!(
        defense_items::capped_hits(&redacted, AI),
        3,
        "at 1 a hit the 3/6 outlasts five more of the 8/8's hits, and three is the most counted"
    );
    assert_eq!(
        defense_items::capped_hits(&redacted, HUMAN),
        0,
        "the hidden Trap caps nothing, and reading it does not panic"
    );
}
