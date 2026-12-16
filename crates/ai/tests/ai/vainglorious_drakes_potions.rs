//! Vainglorious slice VG-D (#5865) meets the AI: Blastcrystal Potion's needed Unit target on either side,
//! which costs its caster a mana crystal, is spent on the enemy's threat, never on the AI's own Unit; and
//! the Volcanic Potion's sweep of every Unit is cast where it clears the enemy's small Units and none of its own.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, is_legal, register_cards, scenario};

const BLASTCRYSTAL: &str = "vainglorious-078-1";
const VOLCANIC: &str = "vainglorious-078-2";
/// Core #19 Midrange Menace, a body with 9 Health.
const MENACE: &str = "core-019";
/// Core #8 Mr. Vanilla.
const VANILLA: &str = "core-008";
/// A 1/1 with no text.
const SMALL: &str = "stand-in (1) 1/1 R2/2";

fn library() -> Value {
    json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA])
}

fn board(seed: &str, hand: Value, field: Value, enemy_field: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "mana": 3, "field": field, "library": library() },
        "p2": { "hand": [VANILLA], "field": enemy_field, "library": library() },
    }))
    .state()
    .clone()
}

fn decide_at(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts")
}

fn id_in_hand(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the card is in the AI's hand")
}

fn unit_id(state: &GameState, player: PlayerId, def_id: &str) -> String {
    state.players[player]
        .units
        .iter()
        .flatten()
        .flat_map(|pile| pile.iter())
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the unit stands")
}

#[test]
fn the_ai_aims_blastcrystal_potion_at_the_enemys_threat() {
    let seed = "ai-vg-blastcrystal";
    let state = board(
        seed,
        json!([BLASTCRYSTAL]),
        json!([{ "def": VANILLA, "lane": 1 }]),
        json!([{ "def": MENACE, "lane": 3 }]),
    );
    let potion = id_in_hand(&state, BLASTCRYSTAL);
    let threat = unit_id(&state, HUMAN, MENACE);
    let decision = decide_at(&state, seed);
    assert!(is_legal(&state, AI, &decision.action));
    match &decision.action {
        ActionBody::Play {
            instance_id,
            targets: Some(targets),
            ..
        } if *instance_id == potion => {
            assert_eq!(
                targets,
                &vec![Selection::Instance { instance_id: threat }],
                "the enemy's Menace"
            );
        }
        other => panic!("the AI casts the potion at the threat first: {other:?}"),
    }
}

#[test]
fn the_ai_casts_volcanic_potion_to_clear_the_enemys_small_units() {
    let seed = "ai-vg-volcanic";
    let state = board(
        seed,
        json!([VOLCANIC]),
        json!([]),
        json!([{ "def": SMALL, "lane": 2 }, { "def": SMALL, "lane": 3 }, { "def": SMALL, "lane": 4 }]),
    );
    let potion = id_in_hand(&state, VOLCANIC);
    let decision = decide_at(&state, seed);
    assert!(is_legal(&state, AI, &decision.action));
    assert!(
        matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == potion),
        "the sweep first: {:?}",
        decision.action
    );
}

const TWILIGHT: &str = "vainglorious-045";
const MIDDAY: &str = "vainglorious-048";

/// The card the AI plays first from `hand` with 3 mana on an empty board.
fn first_play(seed: &str, hand: Value) -> (GameState, Option<String>) {
    let state = board(seed, hand, json!([]), json!([]));
    let decision = decide_at(&state, seed);
    assert!(is_legal(&state, AI, &decision.action));
    let played = match &decision.action {
        ActionBody::Play { instance_id, .. } => Some(instance_id.clone()),
        _ => None,
    };
    (state, played)
}

#[test]
fn the_ai_plays_twilight_drake_before_the_card_that_would_shrink_its_hand() {
    let seed = "ai-vg-twilight";
    let (state, played) = first_play(seed, json!([TWILIGHT, VANILLA]));
    assert_eq!(
        played,
        Some(id_in_hand(&state, TWILIGHT)),
        "the Drake while the Vanilla is still held"
    );
}

#[test]
fn the_ai_plays_midday_drake_after_the_card_that_empties_a_space() {
    let seed = "ai-vg-midday";
    let (state, played) = first_play(seed, json!([MIDDAY, VANILLA]));
    assert_eq!(
        played,
        Some(id_in_hand(&state, VANILLA)),
        "the Vanilla first, one more empty space"
    );
}

const CATACLYSM: &str = "vainglorious-001";
const STOCKPILE: &str = "core-005";

/// The sweep's Hard pass never cast the Radiant VG #1 in its games; here, where it spares the AI's board and
/// clears the enemy's, Hard casts it.
#[test]
fn the_ai_casts_radiant_cataclysm_black_that_spares_its_own_board() {
    let seed = "ai-vg-radiant-cataclysm";
    let big = "stand-in (5) 8/8";
    register_cards();
    let state = scenario(json!({
        "seed": seed,
        "p1": {
            "hand": [{ "def": CATACLYSM, "radiant": true }, STOCKPILE],
            "field": [big, big],
            "library": library(),
            "mana": 6,
        },
        "p2": { "hand": [STOCKPILE], "field": [big, big, big], "library": library() },
    }))
    .state()
    .clone();
    let cataclysm = id_in_hand(&state, CATACLYSM);
    let line = decide(&state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .expect("the AI acts")
        .line;
    assert!(
        line.iter().any(
            |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == cataclysm)
        ),
        "three enemy 8/8s for a Stockpile: {line:?}"
    );
}
