//! #6956: Strip Miner mk5 (S++ #16) and Ice Miner mk5 (S++ #18), each a (4) 0/4 whose free Activate gains
//! Resources (#16 three random ones, twice; #18 a Water or a Heavy Water, once a turn). The 2026-12-08
//! sweep saw Hard never play #16's base face and #18's Radiant one, and a re-run on the current tree flagged
//! both base faces. The scenes show the AI playing either miner and mining wherever nothing else in hand
//! scores above it, a full hand whose gains burn included, and passing it over only for a line its own
//! evaluation scores higher: a stronger play, or Float into several dear "Float reduces cost" cards. They
//! run on Easy's 4 crystals and, with a Hard seat's handicap (R181: crystals one over its turns, up to 7,
//! and a second draw each turn), at 5 and 7. There a gain that fills the hand to 9 makes the next turn's
//! second draw burn, and the AI ends its turn rather than take an Ice Miner's base gain at that price. No
//! scene holds a miner its evaluation scores above the line it took.
//! `training/history/screen-6956-miners.md` tabulates them.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, det, register_cards, trace};

const STRIP: &str = "stinkyscapeplusplus-016";
const ICE: &str = "stinkyscapeplusplus-018";
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];
/// FvH #13 Mr. Small, a (5) vanilla 20/20: a hand card the scenes' 4 crystals cannot cast, with no cost
/// text, so neither a play nor Float competes with the miner.
const SMALL: &str = "felinorsvshumans-013";
/// What the Hard scenes add to Mr. Small's cost: (9), above a Hard seat's `mana_cap` of 7, so it stays a
/// card no crystal count of theirs casts.
const PRICED_OUT: i32 = 4;
/// Core #20 Pointmaster, a (2) 6/1 with Rush and First Strike: beside a miner it leaves 1 of 7 crystals.
const POINTMASTER: &str = "core-020";
/// FvH #33 Unstoppable Force, (10), "Float reduces cost": each crystal left at the end of the turn takes
/// (1) off it (R3695000).
const FLOAT: &str = "felinorsvshumans-033";
/// Core #25, a (4) 7/7 with Armor 7: a stronger use of the same 4 crystals.
const SEVEN: &str = "core-025";
const MANA: i32 = 4;
/// An Easy seat's hand beside the miner: two cards.
const EASY_FILLER: usize = 2;
/// A hand at `HAND_CAP` with the miner: nine cards beside it.
const FULL_FILLER: usize = 9;
/// A Hard seat's crystals on its fourth turn and from its sixth on, at its `mana_cap` (R181).
const HARD_CRYSTALS: [i32; 2] = [5, AI_DIFFICULTY.hard.mana_cap];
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

/// The AI with a Hard seat's handicap on the turn that gives it `crystals` (R181: turns started plus its
/// `mana_bonus`), all of them unspent, its field empty, the miner in hand beside `beside` and `dead` Mr.
/// Smalls at (9), against a 4/4.
fn hard_scene(miner: &str, radiant: bool, crystals: i32, beside: &[Value], dead: usize) -> Scenario {
    register_cards();
    let hard = AI_DIFFICULTY.hard;
    let mut hand = vec![json!({ "def": miner, "radiant": radiant })];
    hand.extend(beside.iter().cloned());
    hand.extend((0..dead).map(|_| json!({ "def": SMALL, "costMod": PRICED_OUT })));
    // The active side has started (turn + 1) / 2 turns (the harness's DEFAULTS).
    let turn = 2 * (crystals - hard.mana_bonus) - 1;
    let mut s = scenario(json!({
        "seed": "r6956", "active": AI, "turn": turn,
        "p1": { "hand": hand, "mana": crystals, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK, "field": ["core-008"] },
    }));
    s.state_mut().players[AI].handicap = Some(hard);
    assert_eq!(max_mana_for(&s.state().players[AI]), crystals);
    s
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

    let full = scene(STRIP, false, &[], SMALL, FULL_FILLER - 1);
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

/// A full hand on Easy's 4 crystals: the miner beside nine cards it cannot cast. Every gain past the one
/// slot the miner's own play frees burns (§6.3), and the AI still plays every face and mines it out: a full
/// hand alone is not what holds a miner back.
#[test]
fn a_full_hand_plays_either_miner_and_mines_it_out_though_its_gains_burn() {
    for (miner, radiant, uses) in FACES {
        let s = scene(miner, radiant, &[], SMALL, FULL_FILLER);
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
    let s = scene(STRIP, true, &[SEVEN], SMALL, FULL_FILLER - 1);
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

/// A Hard seat's full hand at 5 and at 7 crystals: the miner beside nine cards no crystal count of theirs
/// casts. Every face is played and mined out on every cursor, and at 7 the 3 crystals left cast what it
/// gained.
#[test]
fn hard_seat_plays_either_miner_and_mines_it_out_at_five_and_seven_crystals() {
    for crystals in HARD_CRYSTALS {
        for (miner, radiant, uses) in FACES {
            let s = hard_scene(miner, radiant, crystals, &[], FULL_FILLER);
            assert_eq!(s.state().players[AI].hand.len(), HAND_CAP as usize);
            assert_eq!(
                ai_plays(&s, miner),
                every_cursor(uses),
                "{miner} radiant {radiant} on {crystals}"
            );
        }
    }
}

/// A Hard seat on 7 crystals with a full hand: beside a (4) 7/7 the miner (4) does not fit too, and the AI
/// plays the 7/7, which its evaluation scores above the mined-out miner, on every face. Beside the 7/7 at
/// (3) both fit, and it plays both and mines the miner out.
#[test]
fn hard_seat_on_seven_crystals_yields_either_miner_to_a_stronger_play_and_plays_both_when_both_fit() {
    let crystals = AI_DIFFICULTY.hard.mana_cap;
    for (miner, radiant, uses) in FACES {
        let s = hard_scene(miner, radiant, crystals, &[json!(SEVEN)], FULL_FILLER - 1);
        let mined_out = score(&mined(&played(s.state(), miner), miner));
        assert!(
            score(&played(s.state(), SEVEN)) > mined_out,
            "{miner} radiant {radiant}"
        );
        assert_eq!(ai_plays(&s, miner), HELD, "{miner} radiant {radiant}");

        let cheap = json!({ "def": SEVEN, "costMod": -1 });
        let s = hard_scene(miner, radiant, crystals, &[cheap], FULL_FILLER - 1);
        assert_eq!(
            ai_plays(&s, miner),
            every_cursor(uses),
            "{miner} radiant {radiant}"
        );
    }
}

/// Ice Miner mk5's base face on 7 crystals beside Pointmaster and eight dead cards. The AI plays both and
/// its Pointmaster takes the 4/4. Then the Activate's gain would hold the hand at 9, and a Hard seat's two
/// draws next turn (`extra_draws_per_turn`) would burn one of them (§6.3), where without it the hand of 8
/// takes both. The reply (`reply_score`) reads that burn and scores ending the turn above the gain on every
/// world, so the AI leaves the Activate unused. With one draw a turn (no handicap) the gain costs no draw:
/// the reply scores it above ending, and the AI takes it.
#[test]
fn a_hard_seats_second_draw_burns_where_ice_miner_mk5s_base_gain_fills_the_hand() {
    let crystals = AI_DIFFICULTY.hard.mana_cap;
    for hard in [true, false] {
        let mut s = hard_scene(ICE, false, crystals, &[json!(POINTMASTER)], FULL_FILLER - 1);
        if !hard {
            s.state_mut().players[AI].handicap = None;
        }
        let kept = if hard { every_cursor(0) } else { every_cursor(1) };
        let handicap = handicap_of(&s.state().players[AI]);
        let draws = (1 + handicap.extra_draws_per_turn) as usize;
        assert_eq!(ai_plays(&s, ICE), kept, "hard {hard}");

        let fielded = played(s.state(), POINTMASTER);
        let pointmaster = s.card(POINTMASTER).id.clone();
        let enemy = active_units_of(s.state(), opponent_of(AI))[0].id.clone();
        let traded = act(
            &fielded,
            AI,
            &ActionBody::Attack {
                attacker_id: pointmaster,
                target_id: enemy,
            },
        );
        let landed = played(&traded, ICE);
        let public = redact(&landed, AI);
        let mut rng = create_rng("r6956", 0);
        for world in 0..AI_GATE_BUDGET.determinizations {
            let world_state = det(&public, AI, &mut rng);
            let hidden = hidden_card_ids(&world_state, AI);
            let counter = create_node_counter(AI_GATE_BUDGET.nodes, None);
            let replied = |state: &GameState| {
                let end = act(state, AI, &ActionBody::EndTurn);
                let after = simulate_reply(&end, AI, &counter, &hidden, Prices::NONE).expect("a reply");
                let score = reply_score(&end, AI, landed.turn, &counter, &hidden, Prices::NONE)
                    .expect("a reply score");
                (after.players[AI].hand.len(), score)
            };
            let (passed_hand, passed) = replied(&world_state);
            let (mined_hand, gained) = replied(&mined(&world_state, ICE));
            assert_eq!(passed_hand, FULL_FILLER - 1 + draws, "hard {hard}, world {world}");
            assert_eq!(
                mined_hand,
                (FULL_FILLER + draws).min(HAND_CAP as usize),
                "hard {hard}, world {world}"
            );
            assert_eq!(
                gained < passed,
                hard,
                "hard {hard}, world {world}: {gained} vs {passed}"
            );
        }
    }
}
