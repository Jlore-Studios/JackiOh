//! #7990: the AI on Vainglorious wave 2's group VG-M, the Treants, the Credits cards and the miners. Each
//! card the sweep of record of 2026-12-19 banned or watched is played by its text here (R7990000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, on_field, register_cards, scenario, trace};

/// VG #148 Gold Miner, a (4) 5/5 whose Death pays Credits.
const GOLD_MINER: &str = "vainglorious-148";
/// VG #149 The Kraken, a (4) 6/28 with Tribute 2 that attacks down its lane at each turn's end.
const KRAKEN: &str = "vainglorious-149";
/// VG #194 Diamond Hands, a (3) Field Spell that holds each of its controller's Units at half once.
const DIAMOND_HANDS: &str = "vainglorious-194";
/// VG #146 Living Forest, a (1) Spell that summons each Treant for its caster's opponent.
const LIVING_FOREST: &str = "vainglorious-146";
/// Training Grounds #10 Fan of Knives, a (1) Spell: Radiant, 2 damage to all enemies.
const FAN_OF_KNIVES: &str = "traininggrounds-010";
const SMALL: &str = "stand-in (1) 1/1 R2/2";
const MENACE: &str = "core-019";
/// Smaller than Midrange Menace's 9/9, so a hit from it would take this Unit below half its Health.
const KEEPER: &str = "stand-in (3) 4/6";
const LIBRARY: &[&str] = &[
    "core-008", "core-011", "core-008", "core-011", "core-008", "core-011",
];

fn ai_turn(state: &GameState, seed: &str) -> AiTurnResult {
    play_ai_turn(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
}

#[test]
fn r7990000_the_ai_lays_gold_miner_on_an_open_board() {
    register_cards();
    let seed = "ai-vg-gold-miner";
    let s = scenario(json!({
        "seed": seed,
        "p1": { "hand": [GOLD_MINER], "mana": 4, "library": LIBRARY },
        "p2": { "library": LIBRARY },
    }));
    let turn = ai_turn(s.state(), seed);
    assert!(on_field(&turn.state, AI, GOLD_MINER), "{}", trace(&turn));
}

#[test]
fn r7990000_the_ai_tributes_two_for_the_kraken_across_an_enemy() {
    register_cards();
    let seed = "ai-vg-kraken";
    let s = scenario(json!({
        "seed": seed,
        "p1": {
            "hand": [KRAKEN],
            "mana": 4,
            "field": [{ "def": SMALL, "lane": 1 }, { "def": SMALL, "lane": 2 }],
            "library": LIBRARY,
        },
        "p2": { "field": [{ "def": MENACE, "lane": 3 }], "library": LIBRARY },
    }));
    let turn = ai_turn(s.state(), seed);
    assert!(on_field(&turn.state, AI, KRAKEN), "{}", trace(&turn));
}

/// R8001000: the face banned for a `timeout`.
#[test]
fn r8001000_hard_tributes_two_for_a_radiant_kraken() {
    register_cards();
    let seed = "ai-vg-kraken-radiant";
    let s = scenario(json!({
        "seed": seed,
        "p1": {
            "hand": [{ "def": KRAKEN, "radiant": true }],
            "mana": 4,
            "field": [{ "def": SMALL, "lane": 1 }, { "def": SMALL, "lane": 2 }],
            "library": LIBRARY,
        },
        "p2": { "field": [{ "def": MENACE, "lane": 3 }], "library": LIBRARY },
    }));
    let turn = ai_turn(s.state(), seed);
    assert!(on_field(&turn.state, AI, KRAKEN), "{}", trace(&turn));
}

#[test]
fn r7990000_the_ai_plays_diamond_hands_with_units_at_risk() {
    register_cards();
    let seed = "ai-vg-diamond-hands";
    let s = scenario(json!({
        "seed": seed,
        "p1": {
            "hand": [DIAMOND_HANDS],
            "mana": 3,
            "field": [{ "def": KEEPER, "lane": 2 }],
            "library": LIBRARY,
        },
        "p2": { "field": [{ "def": MENACE, "lane": 2 }], "library": LIBRARY },
    }));
    let turn = ai_turn(s.state(), seed);
    assert!(
        turn.state.players[AI]
            .backrow
            .iter()
            .flatten()
            .any(|card| card.def_id == DIAMOND_HANDS),
        "{}",
        trace(&turn)
    );
}

/// The third crystal pays for the Unit Fan of Knives draws too, so the pair does not compete with it for mana:
/// at two the choice was near even, and which it was turned on where the pools' rolls landed (R380).
#[test]
fn r7990000_the_ai_casts_living_forest_before_the_sweep_that_kills_its_treants() {
    register_cards();
    let seed = "ai-vg-living-forest";
    let s = scenario(json!({
        "seed": seed,
        "p1": {
            "hand": [LIVING_FOREST, { "def": FAN_OF_KNIVES, "radiant": true }],
            "mana": 3,
            "library": LIBRARY,
        },
        "p2": { "library": LIBRARY },
    }));
    let turn = ai_turn(s.state(), seed);
    // Read as they are paid: the AI may spend the Credits at the Marketplace in the same turn.
    let mut state = s.state().clone();
    let paid = turn.actions.iter().any(|action| {
        state = act(&state, action.player_id, &action.body);
        state.players[AI].market_credits.unwrap_or(0) > 0 && active_units_of(&state, HUMAN).is_empty()
    });
    assert!(
        paid,
        "Gold Treant's Death pays the AI, and no Treant is left: {}",
        trace(&turn)
    );
}

#[test]
fn r7990000_the_ai_keeps_living_forest_when_nothing_clears_its_treants() {
    register_cards();
    let seed = "ai-vg-living-forest-held";
    let s = scenario(json!({
        "seed": seed,
        "p1": { "hand": [LIVING_FOREST], "mana": 1, "library": LIBRARY },
        "p2": { "library": LIBRARY },
    }));
    let turn = ai_turn(s.state(), seed);
    assert!(active_units_of(&turn.state, HUMAN).is_empty(), "{}", trace(&turn));
}
