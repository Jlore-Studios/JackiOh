//! The AI's Crit reads past R5865500. R5865608: a side's unspent first-attack crit rider (VG #28 Tension
//! Bow's "your first attack each turn crits") makes its next attack's hit a sure crit in the static trader.
//! R5865609: a chance crit's attack is priced at the odds-weighted mean of its crit and plain outcomes, so a
//! Crit 50 Cleave attack whose crit splash kills a neighbour ranks above an equal kill without one.
//!
//! The cards: Mr. Vanilla 4/4 (Core #8), Zoomerbin Oomen 1/2 (Core #67) under a stats override, VG #28.

use jackioh_ai::*;
use jackioh_engine::items::FIRST_ATTACK_RIDDEN_KEY;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const VANILLA: &str = "core-008";
const OOMEN: &str = "core-067";
/// VG #28 Tension Bow: "Aura: Your first attack each turn Crits."
const TENSION_BOW: &str = "vainglorious-028";
const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

fn board(setup: Value) -> GameState {
    register_cards();
    scenario(setup).state().clone()
}

fn oomen(attack: i32, health: i32, lane: i32) -> Value {
    json!({ "def": OOMEN, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
}

/// Where the attack on `target` and the first play stand in the AI's move order.
fn attack_and_play(state: &GameState, target: &str) -> (usize, usize) {
    let actions = candidate_actions(state, AI, Prices::NONE);
    let attack = actions
        .iter()
        .position(|action| matches!(action, ActionBody::Attack { target_id, .. } if target_id == target))
        .expect("the attack is a candidate");
    let play = actions
        .iter()
        .position(|action| matches!(action, ActionBody::Play { .. }))
        .expect("the hand card's play is a candidate");
    (attack, play)
}

fn attack_at(state: &GameState, target: &str) -> usize {
    candidate_actions(state, AI, Prices::NONE)
        .iter()
        .position(|action| matches!(action, ActionBody::Attack { target_id, .. } if target_id == target))
        .expect("the attack is a candidate")
}

mod r5865608_the_first_attack_rider {
    use super::*;

    /// The AI's Vanilla 4/4 into an enemy 1/8, with a Tension Bow: the rider makes the hit 8, a kill the
    /// Vanilla survives, so it ranks ahead of the hand's play.
    fn bow_board(bow: bool) -> GameState {
        let backrow = if bow {
            json!([{ "def": TENSION_BOW, "faceUp": true, "lane": 1 }])
        } else {
            json!([])
        };
        board(json!({
            "seed": "ai-vg-crit-rider",
            "p1": { "hand": [VANILLA], "field": [VANILLA], "backrow": backrow, "library": LIBRARY },
            "p2": { "field": [oomen(1, 8, 1)], "library": LIBRARY },
        }))
    }

    #[test]
    fn r5865608_an_unspent_crit_rider_makes_the_kill_a_good_trade_ahead_of_the_plays() {
        let state = bow_board(true);
        let target = active_units_of(&state, HUMAN)[0].id.clone();
        let (attack, play) = attack_and_play(&state, &target);
        assert!(attack < play, "the attack at {attack}, the play at {play}");
    }

    #[test]
    fn r5865608_with_no_rider_the_chip_waits_behind_the_plays() {
        let state = bow_board(false);
        let target = active_units_of(&state, HUMAN)[0].id.clone();
        let (attack, play) = attack_and_play(&state, &target);
        assert!(attack > play, "the attack at {attack}, the play at {play}");
    }

    #[test]
    fn r5865608_a_rider_given_this_turn_is_read_no_more() {
        let mut state = bow_board(true);
        let turn = state.turn;
        let bow = every_instance(&state)
            .find(|card| card.def_id == TENSION_BOW)
            .map(|card| card.id.clone())
            .expect("the Tension Bow");
        find_instance_mut(&mut state, &bow)
            .expect("the Tension Bow")
            .memory
            .insert(FIRST_ATTACK_RIDDEN_KEY.to_string(), json!(turn));
        let target = active_units_of(&state, HUMAN)[0].id.clone();
        let (attack, play) = attack_and_play(&state, &target);
        assert!(attack > play, "the attack at {attack}, the play at {play}");
    }
}

mod r5865609_a_chance_crit_at_its_mean {
    use super::*;

    /// The AI's Vanilla 4/4 with Cleave, Crit `crit`: lane 1 holds an enemy 1/4 alone, lane 3 an enemy 1/4
    /// beside a 1/7 in lane 4. Either attack kills its 1/4 and survives; only a crit's splash of 8 kills the
    /// 1/7.
    fn cleave_board(crit: i32) -> (GameState, String, String) {
        register_cards();
        let s = scenario(json!({
            "seed": "ai-vg-crit-mean",
            "p1": { "field": [{ "def": VANILLA, "lane": 3 }], "library": LIBRARY },
            "p2": { "field": [oomen(1, 4, 1), oomen(1, 4, 3), oomen(1, 7, 4)], "library": LIBRARY },
        }));
        let lone = s.unit_at(HUMAN, 1).id;
        let flanked = s.unit_at(HUMAN, 3).id;
        let attacker = s.unit_at(AI, 3).id;
        let mut state = s.state().clone();
        let unit = find_instance_mut(&mut state, &attacker).expect("the Vanilla");
        unit.granted_keywords.push(Keyword::Cleave);
        if crit > 0 {
            unit.granted_keywords.push(Keyword::Crit { n: crit });
        }
        (state, lone, flanked)
    }

    #[test]
    fn r5865609_a_crit_50_cleave_ranks_the_kill_whose_crit_splash_also_kills_first() {
        let (state, lone, flanked) = cleave_board(50);
        assert!(attack_at(&state, &flanked) < attack_at(&state, &lone));
    }

    #[test]
    fn r5865609_with_no_crit_the_two_equal_kills_keep_the_lane_order() {
        let (state, lone, flanked) = cleave_board(0);
        assert!(attack_at(&state, &lone) < attack_at(&state, &flanked));
    }
}
