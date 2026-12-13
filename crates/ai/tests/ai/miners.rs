//! #6956: Strip Miner mk5 (S++ #16) and Ice Miner mk5 (S++ #18), each a (4) 0/4 whose free Activate gains
//! Resources (#16 three random ones, twice; #18 a Water or a Heavy Water, once a turn). The 2026-12-08
//! sweep saw Hard never play #16's base face and #18's Radiant one, and a re-run on the current tree flagged
//! both base faces. The scenes show the AI playing either miner and mining wherever nothing else in hand
//! scores above it, a full hand whose gains burn included, and passing it over only for a line its own
//! evaluation scores higher: a stronger (4)-drop, or Float into several dear "Float reduces cost" cards. A
//! Hard seat's extra draw each turn holds such a play more often; no scene holds a miner its evaluation
//! scores above the line it took. `training/history/screen-6956-miners.md` tabulates them.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, register_cards, trace};

const STRIP: &str = "stinkyscapeplusplus-016";
const ICE: &str = "stinkyscapeplusplus-018";
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];
/// FvH #13 Mr. Small, a (5) vanilla 20/20: a hand card the scenes' 4 crystals cannot cast, with no cost
/// text, so neither a play nor Float competes with the miner.
const SMALL: &str = "felinorsvshumans-013";
/// FvH #33 Unstoppable Force, (10), "Float reduces cost": each crystal left at the end of the turn takes
/// (1) off it (R3695000).
const FLOAT: &str = "felinorsvshumans-033";
/// Core #25, a (4) 7/7 with Armor 7: a stronger use of the same 4 crystals.
const SEVEN: &str = "core-025";
const MANA: i32 = 4;
/// An Easy seat's hand beside the miner: two cards.
const EASY_FILLER: usize = 2;
/// A Hard seat's hand at `HAND_CAP` with the miner: nine cards beside it.
const HARD_FILLER: usize = 9;
const CURSORS: u32 = 4;
const HELD: &str = "- - - -";

/// Every face of the two miners, with the number of times its Activate is used in a turn.
const FACES: [(&str, bool, usize); 4] = [
    (STRIP, false, 2),
    (STRIP, true, 2),
    (ICE, false, 1),
    (ICE, true, 1),
];

/// The AI on turn 9 with `MANA` crystals and an empty field, the miner in hand (on its Radiant face when
/// `radiant`) beside `beside` and `filler` copies of `filling`, against a 4/4.
fn scene(miner: &str, radiant: bool, beside: &[&str], filling: &str, filler: usize) -> Scenario {
    register_cards();
    let mut hand = vec![json!({ "def": miner, "radiant": radiant })];
    hand.extend(beside.iter().map(|def| json!(def)));
    hand.extend((0..filler).map(|_| json!(filling)));
    scenario(json!({
        "seed": "r6956", "active": AI, "turn": 9,
        "p1": { "hand": hand, "mana": MANA, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK, "field": ["core-008"] },
    }))
}

fn score(state: &GameState) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

/// The state after the AI plays its hand card `def`.
fn played(state: &GameState, def: &str) -> GameState {
    let play = legal_actions(state, AI)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Play { instance_id, .. }
                if state.players[AI].hand.iter().any(|card| card.id == *instance_id && card.def_id == def))
        })
        .unwrap_or_else(|| panic!("a play of {def}"));
    act(state, AI, &play)
}

/// The state after the miner on the field uses every Activate it has left this turn.
fn mined(state: &GameState, miner: &str) -> GameState {
    let mut state = state.clone();
    while let Some(activate) = legal_actions(&state, AI).into_iter().find(|action| {
        matches!(action, ActionBody::Activate { instance_id, .. }
            if find_instance(&state, instance_id).is_some_and(|card| card.def_id == miner))
    }) {
        state = act(&state, AI, &activate);
    }
    state
}

/// What the AI did with the miner on each cursor at `AI_GATE_BUDGET`, the sweep's budget: `P<n>` played it
/// and used its Activate n times, `-` held it.
fn ai_plays(s: &Scenario, miner: &str) -> String {
    let id = s.card(miner).id.clone();
    (0..CURSORS)
        .map(|cursor| {
            let turn = play_ai_turn(
                s.state(),
                AI,
                &mut AiOptions::with_budget(create_rng("r6956", cursor), AI_GATE_BUDGET),
            );
            let played = turn.decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == id),
            );
            let used = turn
                .decisions
                .iter()
                .filter(|decision| {
                    matches!(&decision.action, ActionBody::Activate { instance_id, .. } if *instance_id == id)
                })
                .count();
            assert!(played || used == 0, "{}", trace(&turn));
            if played { format!("P{used}") } else { "-".to_string() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn every_cursor(uses: usize) -> String {
    vec![format!("P{uses}"); CURSORS as usize].join(" ")
}

/// The base face beside two Mr. Smalls, beside eight, and beside the 7/7 and two Mr. Smalls: holding it,
/// playing it, playing and mining it out, and (with the 7/7) playing the 7/7 instead. Beside eight the hand
/// is full once the first gains come and the rest burn: mining adds 2 there, 6 in the smaller hand. The
/// 7/7 scores 14.7 above the mined-out miner.
#[test]
fn strip_miner_mk5_scores_hold_and_play_as_traced() {
    let lone = scene(STRIP, false, &[], SMALL, EASY_FILLER);
    let play = played(lone.state(), STRIP);
    near(score(lone.state()), -34.8);
    near(score(&play), -33.2);
    near(score(&mined(&play, STRIP)), -27.2);

    let full = scene(STRIP, false, &[], SMALL, HARD_FILLER - 1);
    let play = played(full.state(), STRIP);
    near(score(full.state()), -19.8);
    near(score(&play), -18.2);
    near(score(&mined(&play, STRIP)), -16.2);
    assert_eq!(mined(&play, STRIP).players[AI].hand.len(), HAND_CAP as usize);

    let rival = scene(STRIP, false, &[SEVEN], SMALL, EASY_FILLER);
    let play = played(rival.state(), STRIP);
    near(score(rival.state()), -32.6);
    near(score(&play), -31.0);
    near(score(&mined(&play, STRIP)), -25.0);
    near(score(&played(rival.state(), SEVEN)), -10.3);
}

/// An Easy seat's hand: the miner beside two cards it cannot cast. Every face is played and mined out on
/// every cursor.
#[test]
fn easy_position_plays_either_miner_and_mines_it_out() {
    for (miner, radiant, uses) in FACES {
        let s = scene(miner, radiant, &[], SMALL, EASY_FILLER);
        assert_eq!(
            ai_plays(&s, miner),
            every_cursor(uses),
            "{miner} radiant {radiant}"
        );
    }
}

/// A Hard seat's full hand: the miner beside nine cards it cannot cast. Every gain past the one slot the
/// miner's own play frees burns (§6.3), and the AI still plays every face and mines it out: a full hand is
/// not what holds a miner back.
#[test]
fn hard_position_plays_either_miner_from_a_full_hand_whose_gains_burn() {
    for (miner, radiant, uses) in FACES {
        let s = scene(miner, radiant, &[], SMALL, HARD_FILLER);
        assert_eq!(s.state().players[AI].hand.len(), HAND_CAP as usize);
        assert_eq!(
            ai_plays(&s, miner),
            every_cursor(uses),
            "{miner} radiant {radiant}"
        );
    }
}

/// Beside a (4) 7/7 the AI plays the 7/7, which its evaluation scores above the mined-out miner, on Strip's
/// base face and both of Ice's. Strip's Radiant face, six Radiant Resources, is played over it, until a
/// full hand burns most of them.
#[test]
fn either_miner_yields_to_a_seven_seven_its_evaluation_scores_higher() {
    for (miner, radiant) in [(STRIP, false), (ICE, false), (ICE, true)] {
        let s = scene(miner, radiant, &[SEVEN], SMALL, EASY_FILLER);
        let mined_out = score(&mined(&played(s.state(), miner), miner));
        assert!(
            score(&played(s.state(), SEVEN)) > mined_out,
            "{miner} radiant {radiant}"
        );
        assert_eq!(ai_plays(&s, miner), HELD, "{miner} radiant {radiant}");
    }

    let s = scene(STRIP, true, &[SEVEN], SMALL, EASY_FILLER);
    assert_eq!(ai_plays(&s, STRIP), every_cursor(2));
    let s = scene(STRIP, true, &[SEVEN], SMALL, HARD_FILLER - 1);
    assert_eq!(ai_plays(&s, STRIP), HELD);
}

/// A lone Ice Miner mk5 beside two Unstoppable Forces: ending the turn on 4 crystals takes (4) off each, so
/// the passed line nets 2 × 4 × `float_discount` less 4 × `unspent_mana`. The AI floats over the base face,
/// whose mining adds less than that, and plays the Radiant face, whose mining adds more.
#[test]
fn ice_miner_mk5_yields_to_float_where_floating_scores_higher() {
    let floats = 2;
    let float_net =
        f64::from(floats * MANA) * AI_EVAL.float_discount - f64::from(MANA) * AI_EVAL.unspent_mana;
    for (radiant, kept) in [(false, HELD.to_string()), (true, every_cursor(1))] {
        let s = scene(ICE, radiant, &[], FLOAT, floats as usize);
        let gain = score(&mined(&played(s.state(), ICE), ICE)) - score(s.state());
        assert_eq!(
            gain < float_net,
            !radiant,
            "radiant {radiant}: gain {gain} vs float {float_net}"
        );
        assert_eq!(ai_plays(&s, ICE), kept, "radiant {radiant}");
    }
}
