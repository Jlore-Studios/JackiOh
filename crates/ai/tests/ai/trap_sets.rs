//! A face-down Trap of the AI's own counted by what one reveal gives it (R7322000): the decision's root stages,
//! on a sandbox copy, each event its triggers answer of those it can stage (an attack by a probe Unit of the
//! opponent's, a Unit and a Spell the opponent casts, a probe Unit of its own destroyed), its chance tuned to
//! certain and its prompts answered by their first answer, beside the same event with the Trap as its hookless
//! twin (`trap_prices`); a Trap in hand it could set now is set first. `material` adds `AI_EVAL.trap_reveal` of
//! that price, never below 0, times its chance to reveal on the opponent's coming turn (`reveal_chance`:
//! R1849009's roll once per Unit that could attack, rolled again for luck). An enemy face-down card is never
//! probed (R185), a Trap whose event the probe cannot stage prices nothing, and a zero weight, the frozen
//! baseline's, reads no price.
//!
//! The cards: S #174 Aerelret and S #22 Gatinsir (a chance to reveal on an enemy attack), #85 Unlicensed
//! Experimentation (reveals when the opponent plays a permanent of a type its controller has), S #144 Prepare
//! For Liftoff (reveals when a Starship Piece of its controller's dies), Counterspell (counters the
//! opponent's next Spell), Groom Shroom (a (3) Trap) and Mr. Vanilla, a (1) 4/4.
//!
//! Below them, two scenes hold `AI_EVAL.trap_reveal` at its untuned 0.5: at 0, `main`'s play, the AI with two
//! units, three crystals and Unlicensed Experimentation beside a (3) 2/2 plays the 2/2; at 0.5 it sets the
//! Trap. With no unit to fuse onto, it still plays the 2/2.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, budget_counter, close, register_cards};

const AERELRET: &str = "stinkyscape-174";
const GATINSIR: &str = "stinkyscape-022";
const UNLICENSED: &str = "core-085";
const LIFTOFF: &str = "stinkyscape-144";
const COUNTERSPELL: &str = "classic-017";
const GROOM_SHROOM: &str = "classicplus-002";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

fn board(seed: &str, mut p1: Value, mut p2: Value) -> GameState {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "turn": 9, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn vanillas(n: usize) -> Value {
    json!(vec![VANILLA; n])
}

fn priced(state: &GameState) -> (Vec<TrapPrice>, usize) {
    let counter = budget_counter();
    let prices = trap_prices(state, AI, &counter);
    (prices, counter.used())
}

fn prices_of(traps: Vec<TrapPrice>) -> Prices {
    Prices {
        traps,
        ..Prices::default()
    }
}

fn price_of(prices: &[TrapPrice], def_id: &str) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == AI)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("the AI's {def_id} is priced: {prices:?}"))
}

fn set_card<'a>(state: &'a GameState, player: PlayerId, def_id: &str) -> &'a CardInstance {
    state.players[player]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == def_id)
        .expect("the Trap is set")
}

fn scored(state: &GameState, w: &EvalWeights, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, w, prices)
}

/// Each Trap set face-down in the AI's backrow, beside what lets it reveal.
fn set_traps() -> Vec<(&'static str, GameState)> {
    vec![
        (
            AERELRET,
            board(
                "ai-trap-aerelret",
                json!({ "backrow": [AERELRET] }),
                json!({ "field": vanillas(3) }),
            ),
        ),
        (
            GATINSIR,
            board(
                "ai-trap-gatinsir",
                json!({ "backrow": [GATINSIR] }),
                json!({ "field": vanillas(3) }),
            ),
        ),
        (
            UNLICENSED,
            board(
                "ai-trap-unlicensed",
                json!({ "backrow": [UNLICENSED], "field": vanillas(2) }),
                json!({ "hand": vanillas(1) }),
            ),
        ),
    ]
}

#[test]
fn r7322000_a_set_trap_counts_what_its_reveal_gives() {
    for (trap, state) in set_traps() {
        let (prices, used) = priced(&state);
        let price = price_of(&prices, trap);
        assert!(price > 0.0, "{trap}: what its reveal gives counts: {price}");
        assert!((1..=AI_TRAP_PROBE_NODES).contains(&used), "{trap}: {used} nodes");
        let chance = reveal_chance(&state, set_card(&state, AI, trap));
        let unpriced = scored(&state, &AI_EVAL, Prices::NONE);
        let worth = scored(&state, &AI_EVAL, &prices_of(prices));
        close(worth - unpriced, AI_EVAL.trap_reveal * price * chance);
    }
}

#[test]
fn r7322000_a_trap_in_hand_is_priced_as_it_would_be_set() {
    // Set first (R923001), within its crystals.
    for (trap, mana, p1, p2) in [
        (
            AERELRET,
            4,
            json!({ "hand": [AERELRET] }),
            json!({ "field": vanillas(3) }),
        ),
        (
            UNLICENSED,
            3,
            json!({ "hand": [UNLICENSED], "field": vanillas(2) }),
            json!({ "hand": vanillas(1) }),
        ),
    ] {
        let mut p1 = p1;
        p1["mana"] = json!(mana);
        let state = board("ai-trap-hand", p1.clone(), p2.clone());
        let (prices, used) = priced(&state);
        assert!(price_of(&prices, trap) > 0.0, "{trap}: {prices:?}");
        assert!(
            (2..=AI_TRAP_PROBE_NODES).contains(&used),
            "{trap}: a set and its events: {used}"
        );
        p1["mana"] = json!(mana - 1);
        let short = board("ai-trap-hand-short", p1, p2);
        assert_eq!(priced(&short), (vec![], 0), "{trap}: it can't be set this turn");
    }
}

#[test]
fn r7322000_r1849009_a_chance_trap_rolls_once_for_each_coming_attacker() {
    let chance_with = |attackers: usize, luck: &[Keyword]| {
        let mut state = board(
            "ai-trap-chance",
            json!({ "backrow": [AERELRET] }),
            json!({ "field": vanillas(attackers) }),
        );
        let id = set_card(&state, AI, AERELRET).id.clone();
        find_instance_mut(&mut state, &id)
            .expect("the Trap")
            .granted_keywords
            .extend(luck.iter().cloned());
        reveal_chance(&state, set_card(&state, AI, AERELRET))
    };
    // Its printed 30%, rolled at least once.
    let roll = chance_with(1, &[]);
    close(roll, 0.3);
    close(chance_with(0, &[]), roll);
    close(chance_with(3, &[]), 1.0 - (1.0 - roll).powi(3));
    // R987, R5236020: Lucky keeps either of two rolls, Unlucky the worse, and the two cancel.
    close(
        chance_with(1, &[Keyword::Lucky { n: 1 }]),
        1.0 - (1.0 - roll).powi(2),
    );
    close(chance_with(1, &[Keyword::Unlucky { n: 1 }]), roll * roll);
    close(
        chance_with(1, &[Keyword::Lucky { n: 1 }, Keyword::Unlucky { n: 1 }]),
        roll,
    );
    // A Trap that prints no chance reveals on its event.
    let (_, state) = set_traps().pop().expect("Unlicensed Experimentation");
    close(reveal_chance(&state, set_card(&state, AI, UNLICENSED)), 1.0);
}

#[test]
fn r7322000_a_trap_its_event_cannot_reveal_prices_nothing() {
    // No Starship Piece to die, and no event the probe stages (S #144).
    let liftoff = board(
        "ai-trap-liftoff",
        json!({ "backrow": [LIFTOFF], "hand": [LIFTOFF], "field": vanillas(1), "mana": 1 }),
        json!({ "field": vanillas(1) }),
    );
    assert_eq!(priced(&liftoff), (vec![], 0));
    // No unit of the type the opponent plays to fuse it onto: staged, never revealed.
    let unlicensed = board(
        "ai-trap-unlicensed-alone",
        json!({ "backrow": [UNLICENSED] }),
        json!({ "hand": vanillas(1) }),
    );
    let (prices, used) = priced(&unlicensed);
    assert_eq!(prices, vec![]);
    assert!(used <= AI_TRAP_PROBE_NODES, "{used}");
    assert_eq!(
        scored(&unlicensed, &AI_EVAL, &prices_of(prices)),
        scored(&unlicensed, &AI_EVAL, Prices::NONE)
    );
}

#[test]
fn r7322000_a_reveal_that_costs_adds_nothing() {
    // The probe Spell is Vanilla, so Counterspell's reveal only spends it.
    let state = board(
        "ai-trap-counterspell",
        json!({ "backrow": [COUNTERSPELL], "field": vanillas(1) }),
        json!({ "field": vanillas(1) }),
    );
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, COUNTERSPELL) <= 0.0, "{prices:?}");
    assert_eq!(
        scored(&state, &AI_EVAL, &prices_of(prices)),
        scored(&state, &AI_EVAL, Prices::NONE)
    );
}

#[test]
fn r7322000_r185_an_enemy_face_down_trap_is_never_probed() {
    let a = board(
        "ai-trap-r185",
        json!({ "field": vanillas(3) }),
        json!({ "backrow": [AERELRET, UNLICENSED], "field": vanillas(1) }),
    );
    assert_eq!(priced(&a), (vec![], 0));
    // Each swapped for a Trap of its cost, which its controller's spent crystals showed.
    let mut b = a.clone();
    for card in b.players[HUMAN].backrow.iter_mut().flatten() {
        card.def_id = if card.def_id == AERELRET {
            GATINSIR
        } else {
            GROOM_SHROOM
        }
        .to_string();
    }
    let decide_on = |state: &GameState| {
        decide(state, AI, &mut AiOptions::new(create_rng("ai-trap-r185", 0))).expect("the AI acts")
    };
    let (on_a, on_b) = (decide_on(&a), decide_on(&b));
    assert_eq!(on_a.action, on_b.action);
    assert_eq!(on_a.line, on_b.line);
}

#[test]
fn r7322000_a_zero_weight_reads_no_price() {
    const ZERO: EvalWeights = EvalWeights {
        trap_reveal: 0.0,
        ..AI_EVAL
    };
    assert_eq!(GREEDY_EVAL.trap_reveal, 0.0);
    for (trap, state) in set_traps() {
        let (prices, _) = priced(&state);
        assert!(price_of(&prices, trap) > 0.0, "{trap}: {prices:?}");
        let prices = prices_of(prices);
        for w in [&ZERO, &GREEDY_EVAL] {
            assert_eq!(
                scored(&state, w, &prices),
                scored(&state, w, Prices::NONE),
                "{trap}"
            );
        }
    }
}

/// Unlicensed Experimentation and a (3) 2/2 in hand, three crystals, `field` 4/4s of the AI's facing an empty
/// board, and two cards in the opponent's hand.
fn unlicensed_scene(seed: &str, field: usize) -> GameState {
    board(
        seed,
        json!({ "hand": [UNLICENSED, "stand-in (3) 2/2"], "field": vanillas(field), "mana": 3 }),
        json!({ "hand": vanillas(2) }),
    )
}

fn sets_unlicensed(state: &GameState, seed: &str, budget: SearchBudget) -> (bool, Vec<ActionBody>) {
    let turn = play_ai_turn(state, AI, &mut ai_options(seed, budget));
    let set = turn.state.players[AI]
        .backrow
        .iter()
        .flatten()
        .any(|card| card.def_id == UNLICENSED);
    (set, turn.actions.into_iter().map(|action| action.body).collect())
}

#[test]
fn r7322000_the_ai_sets_unlicensed_experimentation_beside_its_units() {
    for seed in ["ai-trap-set-unlicensed", "ai-trap-set-unlicensed-2"] {
        let state = unlicensed_scene(seed, 2);
        let (prices, _) = priced(&state);
        assert!(price_of(&prices, UNLICENSED) > 0.0, "{seed}: {prices:?}");
        for budget in [AI_GATE_BUDGET, AI_BUDGET] {
            let (set, actions) = sets_unlicensed(&state, seed, budget);
            assert!(set, "{seed} at {budget:?}: {actions:?}");
        }
    }
}

#[test]
fn r7322000_the_ai_plays_the_unit_when_nothing_could_reveal_the_trap() {
    for seed in ["ai-trap-hold-unlicensed", "ai-trap-hold-unlicensed-2"] {
        let state = unlicensed_scene(seed, 0);
        assert_eq!(priced(&state).0, vec![], "{seed}");
        for budget in [AI_GATE_BUDGET, AI_BUDGET] {
            let (set, actions) = sets_unlicensed(&state, seed, budget);
            assert!(!set, "{seed} at {budget:?}: {actions:?}");
        }
    }
}

#[test]
fn r7322000_the_probes_stay_within_their_cap_and_the_decision_within_its_budget() {
    let state = board(
        "ai-trap-budget",
        json!({
            "backrow": [AERELRET, GATINSIR, UNLICENSED],
            "hand": [AERELRET, GATINSIR, UNLICENSED],
            "field": vanillas(2),
            "mana": 10,
        }),
        json!({ "field": vanillas(3), "hand": vanillas(1) }),
    );
    let (prices, used) = priced(&state);
    assert!(!prices.is_empty(), "{prices:?}");
    assert!(used <= AI_TRAP_PROBE_NODES, "{used}");
    let decision =
        decide(&state, AI, &mut AiOptions::new(create_rng("ai-trap-budget", 0))).expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}
