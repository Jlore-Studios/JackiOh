//! #7993: the held-Trace price (R7993000) and VG #198, #154, #197, #220 and #161 played by their text.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, close, is_legal, register_cards, scenario};

const COMMON_TRACE: &str = "vainglorious-155";
const MYTHIC_TRACE: &str = "vainglorious-159";
const WEIGHTED_TRACE: &str = "vainglorious-218";
const PETAL: &str = "vainglorious-154";
const OCEAN_TRACENAMI: &str = "vainglorious-161";
const TEMPO_DISCARD: &str = "vainglorious-197";
const STINKY_CODER: &str = "vainglorious-198";
const THE_FORGOTTEN: &str = "vainglorious-220";
const VANILLA: &str = "core-008";
/// A 4-cost 7/7.
const SEVEN: &str = "core-025";

fn library() -> Value {
    json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA])
}

fn board(seed: &str, p1: Value, p2: Value) -> GameState {
    register_cards();
    let (mut p1, mut p2) = (p1, p2);
    p1["library"] = library();
    p2["library"] = library();
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn id_in_hand(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the card is in the AI's hand")
}

fn plays(decision: &Decision, id: &str) -> bool {
    matches!(&decision.action, ActionBody::Play { instance_id, .. } if instance_id == id)
}

/// A legal decision at the sweep's budget, within its nodes, every world scored, no panic.
fn decide_within_the_sweeps_budget(state: &GameState, seed: &str) -> Decision {
    let decision = decide(state, AI, &mut ai_options(seed, AI_GATE_BUDGET)).expect("the AI acts");
    assert!(is_legal(state, AI, &decision.action), "{:?}", decision.action);
    assert_eq!(decision.stats.sim_panics, 0, "{:?}", decision.stats);
    assert!(
        decision.stats.nodes <= AI_GATE_BUDGET.nodes,
        "{:?}",
        decision.stats
    );
    assert!(!decision.fell_short(), "{:?}", decision.stats);
    decision
}

mod a_held_trace_is_priced_as_the_card_it_becomes_r7993000 {
    use super::*;

    fn holding(seed: &str, p1_hand: &[&str], p2_hand: &[&str]) -> GameState {
        board(
            seed,
            json!({ "hand": p1_hand, "mana": 4 }),
            json!({ "hand": p2_hand }),
        )
    }

    fn worth(state: &GameState, w: &EvalWeights) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, w)
    }

    fn set_to(state: &GameState, cost: i32) -> GameState {
        let mut next = state.clone();
        next.players[AI].hand[0].cost_override = Some(cost);
        next
    }

    /// R7993000, R7767002, R177: rarity prices, a (0) against them, none in the greedy baseline or theirs.
    #[test]
    fn r7993000_a_held_trace_is_worth_a_card_of_its_rarity() {
        let common = holding("r7993000-common", &[COMMON_TRACE], &[VANILLA]);
        let mythic = holding("r7993000-mythic", &[MYTHIC_TRACE], &[VANILLA]);
        close(
            worth(&mythic, &AI_EVAL) - worth(&common, &AI_EVAL),
            AI_EVAL.hand_per_cost * (AI_TRACE_COST_MYTHIC - AI_TRACE_COST_COMMON),
        );
        for (state, price) in [(&common, AI_TRACE_COST_COMMON), (&mythic, AI_TRACE_COST_MYTHIC)] {
            close(
                worth(&set_to(state, 0), &AI_EVAL) - worth(state, &AI_EVAL),
                AI_EVAL.hand_cost_delta * price,
            );
            close(
                worth(&set_to(state, 9), &AI_EVAL) - worth(state, &AI_EVAL),
                -AI_EVAL.hand_cost_delta * (AI_EVAL.hand_cost_cap - price),
            );
        }
        let free = holding("r7993000-free", &["stand-in (0) Spell"], &[VANILLA]);
        close(
            worth(&mythic, &AI_EVAL) - worth(&free, &AI_EVAL),
            AI_EVAL.hand_per_cost * AI_TRACE_COST_MYTHIC,
        );
        close(worth(&mythic, &GREEDY_EVAL), worth(&common, &GREEDY_EVAL));
        close(
            worth(&set_to(&mythic, 0), &GREEDY_EVAL),
            worth(&mythic, &GREEDY_EVAL),
        );
        let theirs = holding("r7993000-theirs", &[VANILLA], &[MYTHIC_TRACE]);
        let plain = holding("r7993000-theirs", &[VANILLA], &[VANILLA]);
        close(worth(&theirs, &AI_EVAL), worth(&plain, &AI_EVAL));
    }

    /// R7993000: Hard plays Weighted Trace with the mana for it.
    #[test]
    fn r7993000_the_ai_plays_weighted_trace_with_mana_to_spare() {
        for radiant in [false, true] {
            let seed = format!("ai-vg-weighted-trace-{radiant}");
            let state = board(
                &seed,
                json!({ "hand": [{ "def": WEIGHTED_TRACE, "radiant": radiant }], "mana": 2 }),
                json!({ "hand": [VANILLA] }),
            );
            let trace = id_in_hand(&state, WEIGHTED_TRACE);
            let decision = decide_within_the_sweeps_budget(&state, &seed);
            assert!(
                plays(&decision, &trace),
                "radiant {radiant}: {:?}",
                decision.action
            );
        }
    }
}

/// R7993001: Easy plays a Radiant Stinky Coder on two mana within the sweep's budget.
#[test]
fn r7993001_easy_plays_a_radiant_stinky_coder_within_the_sweeps_budget() {
    let seed = "ai-vg-stinky-coder";
    let state = board(
        seed,
        json!({ "hand": [{ "def": STINKY_CODER, "radiant": true }, SEVEN], "mana": 2 }),
        json!({ "hand": [VANILLA] }),
    );
    let coder = id_in_hand(&state, STINKY_CODER);
    let decision = decide_within_the_sweeps_budget(&state, seed);
    assert!(plays(&decision, &coder), "{:?}", decision.action);
}

/// R7993002: Hard plays Petal on three mana.
#[test]
fn r7993002_hard_plays_petal_on_three_mana() {
    for radiant in [false, true] {
        let seed = format!("ai-vg-petal-{radiant}");
        let state = board(
            &seed,
            json!({ "hand": [{ "def": PETAL, "radiant": radiant }, SEVEN], "mana": 3 }),
            json!({ "hand": [VANILLA] }),
        );
        let petal = id_in_hand(&state, PETAL);
        let decision = decide_within_the_sweeps_budget(&state, &seed);
        assert!(
            plays(&decision, &petal),
            "radiant {radiant}: {:?}",
            decision.action
        );
    }
}

/// R7993003: Hard plays Tempo Discard on one mana.
#[test]
fn r7993003_hard_plays_tempo_discard_on_one_mana() {
    for radiant in [false, true] {
        let seed = format!("ai-vg-tempo-discard-{radiant}");
        let state = board(
            &seed,
            json!({ "hand": [{ "def": TEMPO_DISCARD, "radiant": radiant }, SEVEN, SEVEN], "mana": 1 }),
            json!({ "hand": [VANILLA] }),
        );
        let tempo = id_in_hand(&state, TEMPO_DISCARD);
        let decision = decide_within_the_sweeps_budget(&state, &seed);
        assert!(
            plays(&decision, &tempo),
            "radiant {radiant}: {:?}",
            decision.action
        );
    }
}

/// R7993004: Hard plays The Forgotten on three mana.
#[test]
fn r7993004_hard_plays_the_forgotten_on_three_mana() {
    for radiant in [false, true] {
        let seed = format!("ai-vg-the-forgotten-{radiant}");
        let state = board(
            &seed,
            json!({ "hand": [{ "def": THE_FORGOTTEN, "radiant": radiant }], "mana": 3 }),
            json!({ "hand": [VANILLA, VANILLA, VANILLA] }),
        );
        let forgotten = id_in_hand(&state, THE_FORGOTTEN);
        let decision = decide_within_the_sweeps_budget(&state, &seed);
        assert!(
            plays(&decision, &forgotten),
            "radiant {radiant}: {:?}",
            decision.action
        );
    }
}

/// R7993004, R7760020: with no mana, Hard Disenchants a base-face The Forgotten.
#[test]
fn r7993004_hard_disenchants_the_forgotten_it_cannot_pay() {
    let seed = "ai-vg-the-forgotten-disenchant";
    let state = board(
        seed,
        json!({ "hand": [THE_FORGOTTEN], "mana": 0 }),
        json!({ "hand": [VANILLA, VANILLA, VANILLA, VANILLA] }),
    );
    let forgotten = id_in_hand(&state, THE_FORGOTTEN);
    let decision = decide_within_the_sweeps_budget(&state, seed);
    assert!(
        matches!(&decision.action, ActionBody::Disenchant { instance_id } if *instance_id == forgotten),
        "{:?}",
        decision.action
    );
}

/// R7993005: Hard plays Ocean Tracenami on four mana within the sweep's budget.
#[test]
fn r7993005_hard_plays_ocean_tracenami_within_the_sweeps_budget() {
    for radiant in [false, true] {
        let seed = format!("ai-vg-ocean-tracenami-{radiant}");
        let state = board(
            &seed,
            json!({ "hand": [{ "def": OCEAN_TRACENAMI, "radiant": radiant }, VANILLA], "mana": 4 }),
            json!({ "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 3 }] }),
        );
        let ocean = id_in_hand(&state, OCEAN_TRACENAMI);
        let decision = decide_within_the_sweeps_budget(&state, &seed);
        assert!(
            plays(&decision, &ocean),
            "radiant {radiant}: {:?}",
            decision.action
        );
    }
}
