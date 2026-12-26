//! S+ #69 Exotic Jelly Bean (#8321): the AI casts it only when crystals would go unspent.
//!
//! Screen (#8321), reverted: `AI_EVAL.radiant_lender` 0.6 on an own hand card with a hand aura (the Essence).
//! Forced pairs, `stats --force stinkyscapeplus-069`, seeds 1 to 41 against the control (the base's own AI),
//! 37 played on both: 0 decided, 0 to wins, 0 to losses, inconclusive (needs 20 decided). Held 0.6, the 2-cost
//! cast's per-cost hand price (2 × `hand_per_cost`) for the Essence, which `hand_aura` cost lends already price
//! (`hand_cost_delta`). Reverted: inconclusive, as the issue's rule asks.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards};

const JELLYBEAN: &str = "stinkyscapeplus-069";
const UNIT: &str = "stand-in (2) 3/3";
const LIBRARY: &str = "stand-in (1) 1/1";
/// Decision cursors read.
const CURSORS: u32 = 3;

fn board(radiant: bool, mana: i32, others: &[&str]) -> GameState {
    register_cards();
    let mut hand = vec![json!({ "def": JELLYBEAN, "radiant": radiant })];
    hand.extend(others.iter().map(|id| json!(id)));
    scenario(json!({
        "seed": "s69-jellybean",
        "active": "p1",
        "turn": 3,
        "p1": { "hand": hand, "mana": mana, "library": [LIBRARY, LIBRARY, LIBRARY, LIBRARY] },
        "p2": { "hand": [LIBRARY], "library": [LIBRARY, LIBRARY, LIBRARY, LIBRARY] },
    }))
    .state()
    .clone()
}

/// The AI's planned line at each cursor.
fn lines(state: &GameState) -> Vec<Vec<ActionBody>> {
    (0..CURSORS)
        .map(|cursor| {
            let mut options = AiOptions::with_budget(create_rng("s69-jellybean-decide", cursor), AI_BUDGET);
            let decision = decide(state, AI, &mut options).expect("a decision");
            assert_eq!(decision.stats.sim_errors, 0);
            let mut line = vec![decision.action];
            line.extend(decision.line);
            line
        })
        .collect()
}

fn plays(line: &[ActionBody], id: &str) -> bool {
    line.iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id))
}

fn id_of(state: &GameState, def: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def)
        .expect("the card is in hand")
        .id
        .clone()
}

#[test]
fn the_ai_casts_exotic_jelly_bean_with_spare_mana_on_both_faces() {
    for radiant in [false, true] {
        let state = board(radiant, 2, &[]);
        let bean = id_of(&state, JELLYBEAN);
        for line in lines(&state) {
            assert!(plays(&line, &bean), "radiant {radiant}: {line:?}");
        }
    }
}

#[test]
fn the_ai_casts_it_beside_a_unit_when_the_crystals_pay_for_both() {
    for radiant in [false, true] {
        let state = board(radiant, 4, &[UNIT]);
        let bean = id_of(&state, JELLYBEAN);
        let unit = id_of(&state, UNIT);
        for line in lines(&state) {
            assert!(plays(&line, &bean), "radiant {radiant}: {line:?}");
            assert!(plays(&line, &unit), "radiant {radiant}: {line:?}");
        }
    }
}

#[test]
fn the_ai_plays_the_unit_instead_when_the_mana_is_needed_elsewhere() {
    for radiant in [false, true] {
        let state = board(radiant, 2, &[UNIT]);
        let bean = id_of(&state, JELLYBEAN);
        let unit = id_of(&state, UNIT);
        for line in lines(&state) {
            assert!(plays(&line, &unit), "radiant {radiant}: {line:?}");
            // The Radiant Essence takes (1) off the Unit beside it, which pays for the Jelly Bean.
            assert_eq!(plays(&line, &bean), radiant, "radiant {radiant}: {line:?}");
        }
    }
}
