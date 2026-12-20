//! #7991: Hard uses VG-N's three one-step Activates with no `activation_line_def_ids` listing (R7991000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards, scenario, trace};

const MINER: &str = "vainglorious-180";
const CAVE: &str = "vainglorious-183";
const CRYSTAL: &str = "vainglorious-191";
const MINIONS: [&str; 4] = [
    "vainglorious-180-1",
    "vainglorious-180-2",
    "vainglorious-180-3",
    "vainglorious-180-4",
];
/// Rupture Cascade's 2 to each kills it; Halcyon Missiles' three 1s cannot kill two.
const SMALL: &str = "stand-in (1) 2/2";
const LIBRARY: &[&str] = &[
    "core-008", "core-011", "core-008", "core-011", "core-008", "core-011",
];

fn ai_turn(state: &GameState, seed: &str) -> AiTurnResult {
    play_ai_turn(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
}

fn instance_of(cards: impl IntoIterator<Item = CardInstance>, def_id: &str) -> String {
    cards
        .into_iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id)
        .expect("the card is there")
}

fn activations(turn: &AiTurnResult, instance: &str) -> Vec<Option<Vec<String>>> {
    turn.decisions
        .iter()
        .filter_map(|decision| match &decision.action {
            ActionBody::Activate {
                instance_id, modes, ..
            } if instance_id == instance => Some(modes.clone()),
            _ => None,
        })
        .collect()
}

fn minions(state: &GameState) -> usize {
    active_units_of(state, AI)
        .into_iter()
        .filter(|unit| MINIONS.contains(&unit.def_id.as_str()))
        .count()
}

/// R7991000: once on the base face, twice on the Radiant face.
#[test]
fn r7991000_hard_activates_minion_miner_unlisted() {
    register_cards();
    assert!(
        !AI_SEARCH.activation_line_def_ids.contains(&MINER),
        "the Miner is unlisted"
    );
    for (radiant, uses) in [(false, 1), (true, 2)] {
        let seed = format!("ai-vg-minion-miner-{radiant}");
        let s = scenario(json!({
            "seed": seed,
            "p1": {
                "field": [{ "def": MINER, "lane": 3, "radiant": radiant }],
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }));
        let miner = instance_of(active_units_of(s.state(), AI).into_iter().cloned(), MINER);
        let turn = ai_turn(s.state(), &seed);
        assert_eq!(
            activations(&turn, &miner).len(),
            uses,
            "radiant {radiant}: {}",
            trace(&turn)
        );
        assert_eq!(minions(&turn.state), uses, "radiant {radiant}: {}", trace(&turn));
    }
}

/// R7991000: the line a listing (R5679001) would keep, found unlisted.
#[test]
fn r7991000_hard_plays_minion_miner_and_activates_it_the_turn_it_lands() {
    register_cards();
    for (radiant, uses) in [(false, 1), (true, 2)] {
        let seed = format!("ai-vg-minion-miner-played-{radiant}");
        let s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": MINER, "radiant": radiant }],
                "mana": 4,
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }));
        let miner = instance_of(s.state().players[AI].hand.clone(), MINER);
        let turn = ai_turn(s.state(), &seed);
        assert!(
            turn.decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == miner)
            ),
            "radiant {radiant}: {}",
            trace(&turn)
        );
        assert_eq!(
            activations(&turn, &miner).len(),
            uses,
            "radiant {radiant}: {}",
            trace(&turn)
        );
        assert_eq!(minions(&turn.state), uses, "radiant {radiant}: {}", trace(&turn));
    }
}

#[test]
fn r7991000_hard_activates_minion_cave_unlisted() {
    register_cards();
    assert!(
        !AI_SEARCH.activation_line_def_ids.contains(&CAVE),
        "the Cave is unlisted"
    );
    for radiant in [false, true] {
        let seed = format!("ai-vg-minion-cave-{radiant}");
        let s = scenario(json!({
            "seed": seed,
            "p1": {
                "backrow": [{ "def": CAVE, "radiant": radiant, "faceUp": true }],
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }));
        let cave = instance_of(s.state().players[AI].backrow.iter().flatten().cloned(), CAVE);
        let turn = ai_turn(s.state(), &seed);
        assert_eq!(
            activations(&turn, &cave).len(),
            1,
            "radiant {radiant}: {}",
            trace(&turn)
        );
        assert_eq!(minions(&turn.state), 1, "radiant {radiant}: {}", trace(&turn));
    }
}

#[test]
fn r7991000_hard_plays_minion_cave_and_activates_it_the_turn_it_lands() {
    register_cards();
    for radiant in [false, true] {
        let seed = format!("ai-vg-minion-cave-played-{radiant}");
        let s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": CAVE, "radiant": radiant }],
                "mana": 3,
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }));
        let cave = instance_of(s.state().players[AI].hand.clone(), CAVE);
        let turn = ai_turn(s.state(), &seed);
        assert_eq!(
            activations(&turn, &cave).len(),
            1,
            "radiant {radiant}: {}",
            trace(&turn)
        );
        assert_eq!(minions(&turn.state), 1, "radiant {radiant}: {}", trace(&turn));
    }
}

/// R7991000: a Crystal at None (no Infusion remembered) picks the Spell that clears the board.
#[test]
fn r7991000_hard_casts_vain_crystals_cascade_into_a_board_it_clears() {
    register_cards();
    assert!(
        !AI_SEARCH.activation_line_def_ids.contains(&CRYSTAL),
        "the Crystal is unlisted"
    );
    let seed = "ai-vg-vain-crystal-cascade";
    let s = scenario(json!({
        "seed": seed,
        "p1": { "field": [{ "def": CRYSTAL, "lane": 3 }], "library": LIBRARY },
        "p2": {
            "field": [{ "def": SMALL, "lane": 2 }, { "def": SMALL, "lane": 4 }],
            "library": LIBRARY,
        },
    }));
    let crystal = instance_of(active_units_of(s.state(), AI).into_iter().cloned(), CRYSTAL);
    let turn = ai_turn(s.state(), seed);
    assert_eq!(
        activations(&turn, &crystal),
        vec![Some(vec!["Rupture Cascade".to_string()])],
        "{}",
        trace(&turn)
    );
    assert!(active_units_of(&turn.state, HUMAN).is_empty(), "{}", trace(&turn));
}
