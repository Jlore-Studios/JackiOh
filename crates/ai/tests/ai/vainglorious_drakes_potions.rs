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

const CONJURE_DRAKES: &str = "vainglorious-050";
const KOSHKA: &str = "vainglorious-052";
/// VG #103 Crystal Hoarder, whose aura counts its controller's Spell Damage, a face-down card's among them.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
/// Core #41 Sheepish, a Trap: set face-down in the enemy's backrow.
const SHEEPISH: &str = "core-041";

/// The AI, with three mana and `card` Radiant in hand, facing a Crystal Hoarder beside a face-down Trap: the
/// AI's redacted copy reads that Trap as the `ai:hidden` placeholder, and the Hoarder's aura reads it.
fn facing_a_hoarder(seed: &str, card: &str) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": [{ "def": card, "radiant": true }], "mana": 3, "library": library() },
        "p2": {
            "hand": [VANILLA],
            "field": [{ "def": CRYSTAL_HOARDER, "lane": 3 }],
            "backrow": [SHEEPISH],
            "library": library(),
        },
    }))
    .state()
    .clone()
}

/// The AI plays `card` from its hand, and its search catches no panic on the way.
fn plays_it_cleanly(seed: &str, card: &str) {
    let state = facing_a_hoarder(seed, card);
    let id = id_in_hand(&state, card);
    let decision = decide_at(&state, seed);
    assert_eq!(decision.first_sim_panic, None, "no panic caught");
    assert_eq!(decision.stats.sim_panics, 0);
    assert!(is_legal(&state, AI, &decision.action));
    assert!(
        matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == id),
        "{card} played: {:?}",
        decision.action
    );
}

/// R7985000, R7985001: the 2026-12-19 sweep of record banned VG #50 for `ai:hidden` search panics on its
/// Radiant face, the Hoarder's aura reading a hidden card; the AI plays it with no panic.
#[test]
fn r7985000_easy_plays_a_radiant_conjure_drakes_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    plays_it_cleanly("ai-vg-conjure-drakes-hidden", CONJURE_DRAKES);
}

/// R7985000, R7985001: as VG #50, VG #52 Koshka's Radiant face.
#[test]
fn r7985001_easy_plays_a_radiant_koshka_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    plays_it_cleanly("ai-vg-koshka-hidden", KOSHKA);
}

const GIGA_DRAKE: &str = "vainglorious-051";

/// R8001000: the face Hard never played.
#[test]
fn r8001000_hard_plays_giga_drake_on_an_open_board() {
    register_cards();
    let seed = "ai-vg-giga-drake";
    let state = scenario(json!({
        "seed": seed,
        "p1": { "hand": [GIGA_DRAKE, VANILLA, VANILLA], "mana": 4, "library": library() },
        "p2": { "hand": [VANILLA], "field": [SMALL], "library": library() },
    }))
    .state()
    .clone();
    let id = id_in_hand(&state, GIGA_DRAKE);
    let line = decide_at(&state, seed).line;
    assert!(
        line.iter()
            .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id)),
        "{line:?}"
    );
}
