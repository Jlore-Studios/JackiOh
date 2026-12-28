//! #6956: the scenes `training/history/screen-6956-miners.md` tabulates. Strip Miner mk5 (S++ #16) and Ice
//! Miner mk5 (S++ #18) are played and mined wherever nothing scores above them, on Easy's crystals and a
//! Hard seat's (R181), and passed over only for a line the AI's own evaluation scores higher.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, det, register_cards, trace};

const STRIP: &str = "stinkyscapeplusplus-016";
const ICE: &str = "stinkyscapeplusplus-018";
/// Eight cards: as many as a Hard seat's coming turn draws, so neither side is about to fatigue (R9738000).
const DECK: [&str; 8] = [
    "core-008", "core-011", "core-020", "core-008", "core-011", "core-020", "core-008", "core-011",
];
/// The record's Mr. Small (FvH #13) as it was, a (5) vanilla: uncastable on 4 crystals, with no cost text to
/// compete.
const SMALL: &str = "stand-in (5) 20/20";
/// It at (9), above a Hard seat's `mana_cap` of 8.
const PRICED_OUT: i32 = 4;
const POINTMASTER: &str = "core-020";
/// FvH #33 Unstoppable Force, "Float reduces cost" (R3695000).
const FLOAT: &str = "felinorsvshumans-033";
/// Core #25, a (4) 7/7.
const SEVEN: &str = "core-025";
const MANA: i32 = 4;
const EASY_FILLER: usize = 2;
const FULL_FILLER: usize = 9;
/// Seven crystals fit a (4) and a (3), and no second (4).
const SEVEN_CRYSTALS: i32 = 7;
const HARD_CRYSTALS: [i32; 2] = [5, SEVEN_CRYSTALS];
const CURSORS: u32 = 4;
const HELD: &str = "- - - -";

/// Each face with its Activate's uses in a turn: Strip's once since #8341,
/// twice before.
const FACES: [(&str, bool, usize); 4] = [
    (STRIP, false, 1),
    (STRIP, true, 1),
    (ICE, false, 1),
    (ICE, true, 1),
];

fn scene(miner: &str, radiant: bool, beside: &[&str], filling: &str, filler: usize) -> Scenario {
    let enemy = json!({ "hand": ["core-011"], "library": DECK, "field": ["core-008"] });
    scene_against(miner, radiant, beside, filling, filler, enemy)
}

/// `scene` against `enemy`, p2's side of the scenario.
fn scene_against(
    miner: &str,
    radiant: bool,
    beside: &[&str],
    filling: &str,
    filler: usize,
    enemy: Value,
) -> Scenario {
    register_cards();
    let mut hand = vec![json!({ "def": miner, "radiant": radiant })];
    hand.extend(beside.iter().map(|def| json!(def)));
    hand.extend((0..filler).map(|_| json!(filling)));
    scenario(json!({
        "seed": "r6956", "active": AI, "turn": 9,
        "p1": { "hand": hand, "mana": MANA, "library": DECK },
        "p2": enemy,
    }))
}

/// #7130's enemy: no hand or library for `determinize` to fill from a pool (R380), no automatic turn end (R345).
/// #7418: and a Marketplace of `MARKETPLACE_TABLE`'s named lots alone, so no offer rolls from a set's catalog
/// order (R2250002) and the scene holds whatever card joins a pool.
fn bare_scene(miner: &str, radiant: bool, beside: &[&str], filling: &str, filler: usize) -> Scenario {
    let named: Vec<MarketLot> = MARKETPLACE_TABLE
        .iter()
        .filter(|lot| matches!(lot.pool, MarketPool::Ids(_) | MarketPool::OpenIds(_)))
        .copied()
        .collect();
    register_marketplace_table(Box::leak(named.into_boxed_slice()));
    let bare = json!({ "hand": [], "library": [], "field": ["core-008"] });
    let mut s = scene_against(miner, radiant, beside, filling, filler, bare);
    s.state_mut().players[opponent_of(AI)].auto_end_turn = Some(false);
    assert!(
        hidden_instance_ids(s.state(), AI).is_empty(),
        "nothing hidden from the AI"
    );
    s
}

fn hard_scene(miner: &str, radiant: bool, crystals: i32, beside: &[Value], dead: usize) -> Scenario {
    let enemy = json!({ "hand": ["core-011"], "library": DECK, "field": ["core-008"] });
    hard_scene_against(miner, radiant, crystals, beside, dead, enemy)
}

/// `hard_scene` against `enemy`, p2's side of the scenario.
fn hard_scene_against(
    miner: &str,
    radiant: bool,
    crystals: i32,
    beside: &[Value],
    dead: usize,
    enemy: Value,
) -> Scenario {
    register_cards();
    let hard = AI_DIFFICULTY.hard;
    let mut hand = vec![json!({ "def": miner, "radiant": radiant })];
    hand.extend(beside.iter().cloned());
    hand.extend((0..dead).map(|_| json!({ "def": SMALL, "costMod": PRICED_OUT })));
    // The harness starts (turn + 1) / 2 turns on the active side.
    let turn = 2 * (crystals - hard.mana_bonus) - 1;
    let mut s = scenario(json!({
        "seed": "r6956", "active": AI, "turn": turn,
        "p1": { "hand": hand, "mana": crystals, "library": DECK },
        "p2": enemy,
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

/// Per cursor at `AI_GATE_BUDGET`: `P<n>` played the miner and activated it n times, `-` held it.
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

/// The numbers the record's scene table cites.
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

/// Radiant Strip's line, casting the Radiant Resources it gained, is level with the 7/7 until a full hand burns
/// most of its gains. #7441: against `bare_scene`.
#[test]
fn either_miner_yields_to_a_seven_seven_its_evaluation_scores_higher() {
    for (miner, radiant) in [(STRIP, false), (ICE, false), (ICE, true)] {
        let s = bare_scene(miner, radiant, &[SEVEN], SMALL, EASY_FILLER);
        let mined_out = score(&mined(&played(s.state(), miner), miner));
        assert!(
            score(&played(s.state(), SEVEN)) > mined_out,
            "{miner} radiant {radiant}"
        );
        assert_eq!(ai_plays(&s, miner), HELD, "{miner} radiant {radiant}");
    }

    // #7418: level, so each cursor's worlds decide it. Its line buys off a shelf of the one named lot, Warp
    // Disruptors and Scanning Probes together (R7580000), its Buffs drawn at the roll (R7580002), and every
    // cursor mines out, with one use since #8341.
    let s = bare_scene(STRIP, true, &[SEVEN], SMALL, EASY_FILLER);
    assert_eq!(ai_plays(&s, STRIP), every_cursor(1));
    let s = bare_scene(STRIP, true, &[SEVEN], SMALL, FULL_FILLER - 1);
    assert_eq!(ai_plays(&s, STRIP), HELD);
}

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

#[test]
fn hard_seat_on_seven_crystals_yields_either_miner_to_a_stronger_play_and_plays_both_when_both_fit() {
    let crystals = SEVEN_CRYSTALS;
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
        // R7203011: base Strip's use may repeat a Resource; every cursor mines out, buying off the shelf its use
        // opens (R7580000, R7580002), so the pools are held.
        let plays = with_pool_shift(0, || ai_plays(&s, miner));
        assert_eq!(plays, every_cursor(uses), "{miner} radiant {radiant}");
    }
}

/// The gain holds the hand at 9, so a Hard seat's second draw next turn burns (§6.3); `reply_score` reads
/// that and ends the turn, where one draw a turn takes the gain. #7130: the enemy holds no hand and no library,
/// so `determinize` samples no card from a random pool and the decision stands whatever card joins one (R380).
/// Its automatic turn end is off (R345), so its empty turn is not skipped (R82) and hands the AI no second turn.
#[test]
fn a_hard_seats_second_draw_burns_where_ice_miner_mk5s_base_gain_fills_the_hand() {
    let crystals = SEVEN_CRYSTALS;
    let bare = json!({ "hand": [], "library": [], "field": ["core-008"] });
    for hard in [true, false] {
        let beside = [json!(POINTMASTER)];
        let mut s = hard_scene_against(ICE, false, crystals, &beside, FULL_FILLER - 1, bare.clone());
        s.state_mut().players[opponent_of(AI)].auto_end_turn = Some(false);
        assert!(
            hidden_instance_ids(s.state(), AI).is_empty(),
            "nothing hidden from the AI"
        );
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
