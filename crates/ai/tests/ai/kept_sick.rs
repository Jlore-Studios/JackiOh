//! A Unit its own text keeps summoning sick in the AI's reads (R5745000, #5745): the engine's `stays_sick`
//! (R5237004) holds on its controller's next turn too, so `face_threat` and `unit_worth` (through
//! `can_swing`) count none of its attack without Rush or Charge, and none on a hero without Charge, and
//! `could_attack_next_turn` (so `stands_down`) has it attack nothing it could not. The frozen greedy
//! baseline reads it as before (`kept_sick_read`, off in `GREEDY_EVAL`).
//!
//! The cards: FvH #37 Old Grum, a (2) 20/20 GIGA (40/40 Radiant) that Can't Defend and cannot attack until
//! Reborn; Mr. Vanilla; Core #16 Hit Job, the kill that brings Grum back by Reborn; Core #5 Stockpile.

use jackioh_ai::*;
use jackioh_engine::prelude::returned_by_reborn;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, close, register_cards, trace, unit};

/// FvH #37 Old Grum: summoning sick until it is Reborn.
const GRUM: &str = "felinorsvshumans-037";
const VANILLA: &str = "core-008";
/// Core #16 Hit Job: "Destroy a Unit."
const HIT_JOB: &str = "core-016";
/// Core #5 Stockpile: always playable.
const FILLER: &str = "core-005";
const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

const OFF: EvalWeights = EvalWeights {
    kept_sick_read: false,
    ..AI_EVAL
};

fn full(radiant: bool) -> i32 {
    if radiant { 40 } else { 20 }
}

/// The AI at `health` with `field`, `hand` and 10 mana, facing the human's never-Reborn Old Grum in lane 1
/// (and 2, GIGA).
fn facing(radiant: bool, health: i32, field: Value, hand: Value) -> Scenario {
    register_cards();
    scenario(json!({
        "seed": "ai-kept-sick",
        "p1": { "health": health, "field": field, "hand": hand, "library": LIBRARY, "mana": 10 },
        "p2": { "field": [{ "def": GRUM, "lane": 1, "radiant": radiant }], "library": LIBRARY },
    }))
}

/// The AI's own never-Reborn Old Grum in lane 1. Its printed Brittle 4 (R7867003) is taken off, since its share
/// of the worth scales every stat alike (`brittle_share`) and these tests weigh its sickness alone.
fn own(radiant: bool) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": "ai-kept-sick-own",
        "p1": { "field": [{ "def": GRUM, "lane": 1, "radiant": radiant }], "library": LIBRARY },
        "p2": { "library": LIBRARY },
    }))
    .state()
    .clone();
    let id = unit(&state, AI, GRUM).id.clone();
    find_instance_mut(&mut state, &id).expect("Old Grum").brittle = None;
    state
}

fn grant(state: &mut GameState, player: PlayerId, keyword: Keyword) {
    let id = unit(state, player, GRUM).id.clone();
    find_instance_mut(state, &id)
        .expect("Old Grum")
        .granted_keywords
        .push(keyword);
}

fn reborn(state: &mut GameState, player: PlayerId) {
    let id = unit(state, player, GRUM).id.clone();
    find_instance_mut(state, &id).expect("Old Grum").reborn_spent = Some(true);
}

fn stand_down(state: &GameState) -> ActionBody {
    ActionBody::SwitchPosition {
        instance_id: unit(state, AI, VANILLA).id.clone(),
    }
}

fn walls(state: &GameState) -> Vec<ActionBody> {
    wall_switches(state, AI, &candidate_actions(state, AI, Prices::NONE))
}

fn worth(state: &GameState, w: &EvalWeights) -> f64 {
    unit_worth(state, unit(state, AI, GRUM), w, Prices::NONE)
}

/// Requirement (a): a never-Reborn Old Grum threatens no face damage next turn; once a Hit Job destroyed
/// it and it came back by Reborn, its full attack.
#[test]
fn r5745000_a_never_reborn_old_grum_threatens_no_face_until_it_returns_by_reborn() {
    for radiant in [false, true] {
        let mut s = facing(radiant, HERO_HEALTH, json!([]), json!([HIT_JOB, FILLER]));
        assert_eq!(face_threat(s.state(), HUMAN), 0, "radiant {radiant}");
        assert_eq!(
            face_threat_with(s.state(), HUMAN, &OFF),
            full(radiant),
            "radiant {radiant}"
        );

        let grum = s.unit_at(HUMAN, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&grum)));
        assert!(
            returned_by_reborn(unit(s.state(), HUMAN, GRUM)),
            "it came back by Reborn, radiant {radiant}"
        );
        assert_eq!(face_threat(s.state(), HUMAN), full(radiant), "radiant {radiant}");
    }
}

/// Requirement (b): the AI's own never-Reborn Old Grum counts none of its attack in its worth or face
/// damage; Rush lets it count toward Units only, Charge and its Reborn toward the hero too.
#[test]
fn r5745000_the_ais_own_never_reborn_old_grum_counts_none_of_its_attack() {
    for radiant in [false, true] {
        let s = own(radiant);
        assert_eq!(face_threat(&s, AI), 0, "radiant {radiant}");
        assert_eq!(face_threat_with(&s, AI, &OFF), full(radiant), "radiant {radiant}");
        close(
            worth(&s, &OFF) - worth(&s, &AI_EVAL),
            AI_EVAL.attack * f64::from(full(radiant)),
        );
        assert!(
            evaluate(&s, AI, NextSwing::Enemy, &OFF) > evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL),
            "radiant {radiant}"
        );

        let mut rush = s.clone();
        grant(&mut rush, AI, Keyword::Rush);
        close(worth(&rush, &AI_EVAL), worth(&rush, &OFF));
        assert_eq!(face_threat(&rush, AI), 0, "Rush, radiant {radiant}");

        let mut charge = s.clone();
        grant(&mut charge, AI, Keyword::Charge);
        close(worth(&charge, &AI_EVAL), worth(&charge, &OFF));
        assert_eq!(
            face_threat(&charge, AI),
            full(radiant),
            "Charge, radiant {radiant}"
        );

        let mut back = s.clone();
        reborn(&mut back, AI);
        close(worth(&back, &AI_EVAL), worth(&back, &OFF));
        assert_eq!(face_threat(&back, AI), full(radiant), "Reborn, radiant {radiant}");
    }
}

/// Requirement (c): the AI at 20 life (30 against a Radiant one) facing a never-Reborn enemy Old Grum
/// reads no lethal threat and swings its Mr. Vanilla at the face rather than standing it down.
#[test]
fn r5745000_facing_a_never_reborn_old_grum_the_ai_attacks_rather_than_walling_up() {
    for (radiant, health) in [(false, 20), (true, 20), (true, HERO_HEALTH)] {
        let case = format!("radiant {radiant}, health {health}");
        let state = facing(radiant, health, json!([{ "def": VANILLA, "lane": 4 }]), json!([]))
            .state()
            .clone();
        assert_eq!(face_threat(&state, HUMAN), 0, "{case}");
        assert!(walls(&state).is_empty(), "{case}");
        assert!(!stands_down(&state, &stand_down(&state)), "{case}");
        let lifted =
            evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(&state, AI, NextSwing::Enemy, &OFF);
        assert!(lifted >= AI_EVAL.lethal_threat, "{lifted}, {case}");

        let turn = play_ai_turn(&state, AI, &mut ai_options("ai-kept-sick", AI_BUDGET));
        let switched = turn
            .decisions
            .iter()
            .any(|decision| matches!(decision.action, ActionBody::SwitchPosition { .. }));
        assert!(!switched, "{case}: {}", trace(&turn));
        assert_eq!(
            turn.state.players[HUMAN].hero.health,
            HERO_HEALTH - 4,
            "{case}: {}",
            trace(&turn)
        );
    }
}

/// The read hides no real threat: a Grum that came back by Reborn still reads as lethal at 20 life and
/// has the AI wall up, and one given Rush still stands the 4/4 down (it could attack Units).
#[test]
fn r5745000_a_reborn_old_grum_still_threatens_lethal_and_a_rush_one_still_stands_the_ai_down() {
    for radiant in [false, true] {
        let board = || {
            facing(radiant, 20, json!([{ "def": VANILLA, "lane": 4 }]), json!([]))
                .state()
                .clone()
        };
        let mut state = board();
        reborn(&mut state, HUMAN);
        assert_eq!(face_threat(&state, HUMAN), full(radiant), "radiant {radiant}");
        assert_eq!(walls(&state), vec![stand_down(&state)], "radiant {radiant}");
        assert!(stands_down(&state, &stand_down(&state)), "radiant {radiant}");

        let mut state = board();
        grant(&mut state, HUMAN, Keyword::Rush);
        assert!(
            stands_down(&state, &stand_down(&state)),
            "Rush, radiant {radiant}"
        );
        assert_eq!(face_threat(&state, HUMAN), 0, "Rush, radiant {radiant}");
    }
}

#[test]
fn r5745000_the_flag_is_on_in_ai_eval_and_off_in_greedy_eval() {
    const { assert!(AI_EVAL.kept_sick_read) };
    const { assert!(!GREEDY_EVAL.kept_sick_read) };
    for radiant in [false, true] {
        let s = facing(radiant, HERO_HEALTH, json!([]), json!([]));
        assert_eq!(
            face_threat_with(s.state(), HUMAN, &GREEDY_EVAL),
            full(radiant),
            "radiant {radiant}"
        );
    }
}
