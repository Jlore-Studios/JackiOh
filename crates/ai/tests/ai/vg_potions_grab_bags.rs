//! Vainglorious wave 2's Potions, Otherworld and grab bags (VG #74 to #90, issue #7987) meet the AI: VG #76
//! Potion Launcher, banned by the 2026-12-19 sweep of record for an `ai:hidden` search panic in one Easy
//! game, is played and launched with no panic beside a Crystal Hoarder and a face-down card.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, is_legal, register_cards, scenario};

/// VG #76 Potion Launcher: a 0/3 Starship Piece whose Activate casts an Unstable Potion at an enemy Unit.
const LAUNCHER: &str = "vainglorious-076";
/// VG #103 Crystal Hoarder, whose aura counts its controller's Spell Damage, a face-down card's among them:
/// the read behind the record's panic in `sweep2:easy:vainglorious-076:23`.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
/// Core #41 Sheepish, a Trap: set face-down in the enemy's backrow.
const SHEEPISH: &str = "core-041";
/// Core #8 Mr. Vanilla.
const VANILLA: &str = "core-008";

fn library() -> Value {
    json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA])
}

/// The AI with `hand`, `mana` and `field`, facing a Crystal Hoarder beside a face-down Trap: the AI's
/// redacted copy reads that Trap as the `ai:hidden` placeholder, and the Hoarder's aura reads it.
fn facing_a_hoarder(seed: &str, hand: Value, mana: i32, field: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "mana": mana, "field": field, "library": library() },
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

/// The AI's decision at `state`, with no panic caught by its search on the way.
fn decides_cleanly(state: &GameState, seed: &str) -> Decision {
    let decision = decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts");
    assert_eq!(decision.first_sim_panic, None, "no panic caught");
    assert_eq!(decision.stats.sim_panics, 0);
    assert!(is_legal(state, AI, &decision.action));
    decision
}

fn id_of(cards: impl IntoIterator<Item = CardInstance>, def_id: &str) -> String {
    cards
        .into_iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id)
        .expect("the card is there")
}

fn units_of(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    state.players[player]
        .units
        .iter()
        .flatten()
        .flat_map(|pile| pile.iter().cloned())
        .collect()
}

/// R7987000: the record banned VG #76 for one Easy game's `ai:hidden` panics, the Hoarder's aura reading a
/// hidden card (R7985001); with three mana and the Launcher in hand, the AI plays it with no panic.
#[test]
fn r7987000_the_ai_plays_a_potion_launcher_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    let seed = "ai-vg-launcher-hidden";
    let state = facing_a_hoarder(seed, json!([LAUNCHER]), 3, json!([]));
    let launcher = id_of(state.players[AI].hand.clone(), LAUNCHER);
    let decision = decides_cleanly(&state, seed);
    assert!(
        matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == launcher),
        "the Launcher played: {:?}",
        decision.action
    );
}

/// R7987000: with the Launcher on the field and nothing to pay, its turn's line launches a potion at the
/// enemy's only Unit, the Hoarder, with no panic.
#[test]
fn r7987000_the_ai_launches_a_potion_at_the_hoarder_beside_a_hidden_card_with_no_panic() {
    let seed = "ai-vg-launcher-activate";
    let state = facing_a_hoarder(seed, json!([]), 0, json!([{ "def": LAUNCHER, "lane": 3 }]));
    let launcher = id_of(units_of(&state, AI), LAUNCHER);
    let hoarder = id_of(units_of(&state, HUMAN), CRYSTAL_HOARDER);
    let decision = decides_cleanly(&state, seed);
    let launched = decision.line.iter().find_map(|action| match action {
        ActionBody::Activate {
            instance_id, targets, ..
        } if *instance_id == launcher => Some(targets.clone()),
        _ => None,
    });
    assert_eq!(
        launched,
        Some(Some(vec![Selection::Instance { instance_id: hoarder }])),
        "the Launcher's potion at the Hoarder: {:?}",
        decision.line
    );
}
