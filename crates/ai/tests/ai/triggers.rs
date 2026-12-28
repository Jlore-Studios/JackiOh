//! A unit's text that answers an event in the AI's evaluation (R5247000): the decision's root stages, on a
//! sandbox copy, one of each event a unit's triggers name of those it can stage (a probe Unit summoned or
//! destroyed on either side, a Unit and a Spell cast by the opponent, a hit on the unit itself), each beside
//! the same event with the unit as its hookless twin (`trigger_prices`); `unit_worth` adds `AI_EVAL.trigger`
//! of the sum. A face-down or enemy hand card is never probed (R185), a trigger on any other event prices
//! nothing, and a zero weight, the frozen baseline's, reads no price.
//!
//! The cards: Distributed Mind (draws when another friendly Unit dies), Hive Overseer (summons a Drone when a
//! friendly Unit dies), Knife Juggler, Rampaging Rhino (discards when hit), Jlockwork Machine (exiles when
//! the opponent plays a card), The Maestro (a Plague Counter when its controller spends mana), Plagiarism
//! Bot, A Wee Whelp, the (1) Traps Sheepish and My Pawn, and Mr. Vanilla, a (1) 4/4 (`plain`). R7471000: Warp
//! Disruptor, a Field Spell forcing an attack on each enemy arrival, priced from either backrow or the hand.
//!
//! Below them, two scenes hold `AI_EVAL.trigger` at its untuned 0.5: at 0, `main`'s weight, the AI's one
//! attacker kills a vanilla 4/6 over a Distributed Mind, and its Hive Overseer trades into a 4/4 where its
//! plain 5/4 would; at 0.5 it kills the engine and keeps its own.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{
    AI, HUMAN, ai_options, budget_counter, close, decision_prices_at, register_cards, unit, with_evolve_cards,
};

const MIND: &str = "infiniteassault-084";
const OVERSEER: &str = "infiniteassault-092";
const JUGGLER: &str = "traininggrounds-018";
const RHINO: &str = "meditative-002";
const JLOCKWORK: &str = "meditative-003";
const MAESTRO: &str = "meditative-069";
const PLAGIARISM: &str = "infiniteassault-181";
const WHELP: &str = "stinkyscapeplus-101";
const VANILLA: &str = "core-008";
const SHEEPISH: &str = "core-041";
const MY_PAWN: &str = "core-096";
/// Enough that neither side is about to fatigue (R9738000).
const LIBRARY: &[&str] = &[VANILLA; 12];

fn board(seed: &str, mut p1: Value, mut p2: Value) -> GameState {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn plain(attack: i32, health: i32) -> Value {
    json!({ "def": VANILLA, "statsOverride": { "attack": attack, "health": health } })
}

fn priced(state: &GameState) -> (Vec<TriggerPrice>, usize) {
    let counter = budget_counter();
    let prices = trigger_prices(state, AI, &counter);
    (prices, counter.used())
}

fn prices_of(triggers: Vec<TriggerPrice>) -> Prices {
    Prices {
        triggers,
        ..Prices::default()
    }
}

fn taunting(mut state: GameState, player: PlayerId) -> GameState {
    let ids: Vec<String> = active_units_of(&state, player)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    for id in ids {
        find_instance_mut(&mut state, &id)
            .expect("a unit on the field")
            .granted_keywords
            .push(Keyword::Taunt);
    }
    state
}

fn price_of(prices: &[TriggerPrice], def_id: &str, controller: PlayerId) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == controller)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{controller}'s {def_id}'s triggers are priced: {prices:?}"))
}

#[test]
fn r5247000_engine_units_price_above_their_twins() {
    for engine in [MIND, OVERSEER, JUGGLER, PLAGIARISM] {
        let state = board("ai-trigger-engines", json!({ "field": [engine] }), json!({}));
        let card = unit(&state, AI, engine);
        let (prices, used) = priced(&state);
        let price = price_of(&prices, engine, AI);
        assert!(price > 0.0, "{engine}: what its text answers counts: {price}");
        assert!(
            (1..=AI_TRIGGER_PROBE_NODES).contains(&used),
            "{engine}: {used} nodes"
        );
        let unpriced = unit_worth(&state, card, &AI_EVAL, Prices::NONE);
        let worth = unit_worth(&state, card, &AI_EVAL, &prices_of(prices));
        close(worth - unpriced, AI_EVAL.trigger * price);
    }
}

#[test]
fn r5247000_drawbacks_price_below_their_twins() {
    for (drawback, p1) in [
        (RHINO, json!({ "field": [RHINO], "hand": [VANILLA] })),
        (JLOCKWORK, json!({ "field": [JLOCKWORK] })),
    ] {
        let state = board("ai-trigger-drawbacks", p1, json!({}));
        let card = unit(&state, AI, drawback);
        let (prices, _) = priced(&state);
        let price = price_of(&prices, drawback, AI);
        assert!(price < 0.0, "{drawback}: its text is a debt: {price}");
        let unpriced = unit_worth(&state, card, &AI_EVAL, Prices::NONE);
        let worth = unit_worth(&state, card, &AI_EVAL, &prices_of(prices));
        assert!(worth < unpriced, "{drawback}: {worth} against {unpriced}");
    }
}

#[test]
fn r5247000_a_vanilla_copy_prices_as_its_twin() {
    // §6.3: a Vanilla card runs no text, so it is its own twin.
    let mut state = board(
        "ai-trigger-vanilla",
        json!({ "field": [MIND, VANILLA] }),
        json!({}),
    );
    let mind = unit(&state, AI, MIND).id.clone();
    find_instance_mut(&mut state, &mind).expect("the Mind").vanilla = true;
    let (prices, used) = priced(&state);
    assert_eq!((prices.clone(), used), (vec![], 0));
    let card = unit(&state, AI, MIND);
    assert_eq!(
        unit_worth(&state, card, &AI_EVAL, &prices_of(prices)),
        unit_worth(&state, card, &AI_EVAL, Prices::NONE)
    );
}

#[test]
fn r5247000_the_ai_kills_the_engine_it_used_to_leave() {
    // Both of the human's units hold Taunt, so the AI's one attacker kills a vanilla 4/6 (worth more than the
    // Mind) or the Mind. At `AI_EVAL.trigger` 0, `main`'s play, it kills the 4/6 on both seeds.
    for (seed, field) in [
        ("ai-trigger-engine", json!([MIND, plain(4, 6)])),
        ("ai-trigger-engine-flipped", json!([plain(4, 6), MIND])),
    ] {
        let state = taunting(
            board(seed, json!({ "field": [plain(7, 7)] }), json!({ "field": field })),
            HUMAN,
        );
        let (mind, body) = (unit(&state, HUMAN, MIND), unit(&state, HUMAN, VANILLA));
        assert!(
            unit_worth(&state, body, &AI_EVAL, Prices::NONE)
                > unit_worth(&state, mind, &AI_EVAL, Prices::NONE),
            "{seed}: the 4/6 is the bigger body"
        );
        let triggers = decision_prices_at(&state, AI).triggers;
        assert!(price_of(&triggers, MIND, HUMAN) > 0.0, "{seed}: {triggers:?}");
        let mind = mind.id.clone();
        let attacker = unit(&state, AI, VANILLA).id.clone();
        for budget in [AI_GATE_BUDGET, AI_BUDGET] {
            let turn = play_ai_turn(&state, AI, &mut ai_options(seed, budget));
            let target = turn.actions.iter().find_map(|action| match &action.body {
                ActionBody::Attack {
                    attacker_id,
                    target_id,
                } if *attacker_id == attacker => Some(target_id.clone()),
                _ => None,
            });
            assert_eq!(
                target.as_deref(),
                Some(mind.as_str()),
                "{seed} at {budget:?}: {:?}",
                turn.actions
            );
        }
    }
}

#[test]
fn r5247000_the_ai_keeps_its_hive_overseer_when_another_attack_trades() {
    // The human's 4/4 holds Taunt, so one of the AI's two attackers trades with it: a plain 5/4 (worth more
    // than the Overseer) or the Overseer. At `AI_EVAL.trigger` 0 the Overseer trades on both seeds.
    let overseer = json!({ "def": OVERSEER, "statsOverride": { "attack": 4, "health": 3 } });
    for (seed, field) in [
        ("ai-trigger-overseer", json!([overseer.clone(), plain(5, 4)])),
        (
            "ai-trigger-overseer-flipped",
            json!([plain(5, 4), overseer.clone()]),
        ),
    ] {
        let state = taunting(
            board(seed, json!({ "field": field }), json!({ "field": [plain(4, 4)] })),
            HUMAN,
        );
        let (own, body) = (unit(&state, AI, OVERSEER), unit(&state, AI, VANILLA));
        assert!(
            unit_worth(&state, body, &AI_EVAL, Prices::NONE)
                > unit_worth(&state, own, &AI_EVAL, Prices::NONE),
            "{seed}: the 5/4 is the bigger body"
        );
        let triggers = decision_prices_at(&state, AI).triggers;
        assert!(price_of(&triggers, OVERSEER, AI) > 0.0, "{seed}: {triggers:?}");
        let (own, foe) = (own.id.clone(), unit(&state, HUMAN, VANILLA).id.clone());
        for budget in [AI_GATE_BUDGET, AI_BUDGET] {
            let turn = play_ai_turn(&state, AI, &mut ai_options(seed, budget));
            let on_field = |id: &str| {
                find_instance(&turn.state, id).is_some_and(|card| card.zone.z() == ZoneName::Field)
            };
            assert!(
                !on_field(&foe),
                "{seed} at {budget:?}: the 4/4 is traded: {:?}",
                turn.actions
            );
            assert!(
                on_field(&own),
                "{seed} at {budget:?}: the Overseer stays: {:?}",
                turn.actions
            );
        }
    }
}

#[test]
fn r5247000_r185_hidden_cards_are_never_probed() {
    let a = board(
        "ai-trigger-r185",
        json!({ "field": [plain(7, 7)] }),
        json!({ "hand": [VANILLA], "backrow": [SHEEPISH], "field": [MIND, plain(3, 5)] }),
    );
    let mut b = a.clone();
    b.players[HUMAN].hand[0].def_id = OVERSEER.to_string();
    b.players[HUMAN]
        .backrow
        .iter_mut()
        .flatten()
        .next()
        .expect("the enemy's Trap is set")
        .def_id = MY_PAWN.to_string();
    let probe_of = |state: &GameState| {
        let public = redact(state, AI);
        let ground = det_ground(&public, AI);
        determinize_on(
            &public,
            AI,
            &mut Rng::new(AI_SEARCH.probe_seed, 0),
            DeterminizeOptions::default(),
            &ground,
        )
    };
    let (on_a, on_b) = (priced(&probe_of(&a)), priced(&probe_of(&b)));
    assert!(price_of(&on_a.0, MIND, HUMAN) > 0.0, "{on_a:?}");
    assert_eq!(
        on_a, on_b,
        "the enemy's hand card and face-down Trap change no price and no node"
    );
    let decide_on = |state: &GameState| {
        decide(state, AI, &mut AiOptions::new(create_rng("ai-trigger-r185", 0))).expect("the AI acts")
    };
    let (on_a, on_b) = (decide_on(&a), decide_on(&b));
    assert_eq!(on_a.action, on_b.action);
    assert_eq!(on_a.line, on_b.line);
}

#[test]
fn r5247000_an_event_the_probe_cannot_stage_prices_nothing() {
    let state = board(
        "ai-trigger-unstaged",
        json!({ "field": [MAESTRO] }),
        json!({ "field": [MAESTRO] }),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r5247000_a_card_that_can_still_evolve_is_left_to_its_evolution() {
    // A death trigger, priced by R4648000; R7619000: on the kept Whelp of before issue #7619, which evolved.
    with_evolve_cards(|| {
        let state = board(
            "ai-trigger-evolve",
            json!({ "field": [WHELP] }),
            json!({ "field": [WHELP] }),
        );
        assert_eq!(priced(&state), (vec![], 0));
    });
}

#[test]
fn r5247000_a_hit_that_would_kill_the_unit_is_not_staged() {
    let state = board(
        "ai-trigger-lethal-hit",
        json!({
            "field": [{ "def": RHINO, "statsOverride": { "attack": 5, "health": 1 } }],
            "hand": [VANILLA],
        }),
        json!({}),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r5247000_a_zero_weight_reads_no_price() {
    const ZERO: EvalWeights = EvalWeights {
        trigger: 0.0,
        ..AI_EVAL
    };
    assert_eq!(GREEDY_EVAL.trigger, 0.0);
    let state = board(
        "ai-trigger-zero",
        json!({ "field": [MIND] }),
        json!({ "field": [OVERSEER] }),
    );
    let (prices, _) = priced(&state);
    assert!(
        price_of(&prices, MIND, AI) > 0.0 && price_of(&prices, OVERSEER, HUMAN) > 0.0,
        "{prices:?}"
    );
    let prices = prices_of(prices);
    let (mind, overseer) = (unit(&state, AI, MIND), unit(&state, HUMAN, OVERSEER));
    for w in [&ZERO, &GREEDY_EVAL] {
        assert_eq!(
            evaluate_priced(&state, AI, NextSwing::Enemy, w, &prices),
            evaluate_priced(&state, AI, NextSwing::Enemy, w, Prices::NONE)
        );
        for card in [mind, overseer] {
            assert_eq!(
                unit_worth(&state, card, w, &prices),
                unit_worth(&state, card, w, Prices::NONE)
            );
            assert_eq!(
                kill_worth(&state, card, w, &prices),
                kill_worth(&state, card, w, Prices::NONE)
            );
        }
    }
}

#[test]
fn r5247000_an_own_hand_unit_is_priced_as_it_would_arrive() {
    // Placed first (R923001).
    let state = board("ai-trigger-hand", json!({ "hand": [RHINO, VANILLA] }), json!({}));
    let (prices, used) = priced(&state);
    assert!(price_of(&prices, RHINO, AI) < 0.0, "{prices:?}");
    assert!(
        (3..=AI_TRIGGER_PROBE_NODES).contains(&used),
        "a spawn and two hits: {used}"
    );
}

#[test]
fn r5247000_the_probes_stay_within_their_cap_and_the_decision_within_its_budget() {
    let field = json!([MIND, OVERSEER, JUGGLER, RHINO, JLOCKWORK]);
    let state = board(
        "ai-trigger-budget",
        json!({ "field": field, "hand": [VANILLA] }),
        json!({ "field": field, "hand": [VANILLA] }),
    );
    let (prices, used) = priced(&state);
    assert!(!prices.is_empty(), "{prices:?}");
    assert!(used <= AI_TRIGGER_PROBE_NODES, "{used}");
    let decision = decide(
        &state,
        AI,
        &mut AiOptions::new(create_rng("ai-trigger-budget", 0)),
    )
    .expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}

const WARP: &str = "stinkyscape-023";

fn warp(radiant: bool) -> Value {
    json!({ "def": WARP, "radiant": radiant })
}

fn warp_of(state: &GameState, player: PlayerId) -> &CardInstance {
    state.players[player]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == WARP)
        .expect("the Warp Disruptor is set")
}

/// R6510002: each Warp Disruptor woken, as its own tests' `played` does.
fn awake(mut state: GameState) -> GameState {
    for player in [AI, HUMAN] {
        for card in state.players[player].backrow.iter_mut().flatten() {
            card.slumber = None;
            card.awakened = Some(true);
        }
    }
    state
}

/// B3.3: the share of itself a card keeps under its Brittle count.
fn kept(card: &CardInstance) -> f64 {
    active_brittle_count(card).map_or(1.0, |count| {
        1.0 - AI_EVAL.brittle_discount / f64::from(count.max(1))
    })
}

fn priced_or_zero(prices: &[TriggerPrice], def_id: &str, controller: PlayerId) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == controller)
        .map(|entry| entry.price)
}

fn gained(state: &GameState, w: &EvalWeights, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, w, prices)
        - evaluate_priced(state, AI, NextSwing::Enemy, w, Prices::NONE)
}

#[test]
fn r7471000_a_set_warp_disruptor_prices_above_zero_against_an_enemy_summon() {
    // Its forced attack sends the 3/8, 5/8 under the aura, into each arriving Mr. Vanilla, 6/4.
    for radiant in [false, true] {
        let state = awake(board(
            "ai-trigger-warp",
            json!({ "field": [plain(3, 8)], "backrow": [warp(radiant)] }),
            json!({}),
        ));
        let (prices, used) = priced(&state);
        let price = price_of(&prices, WARP, AI);
        assert!(price > 0.0, "radiant {radiant}: {prices:?}");
        assert!((1..=AI_TRIGGER_PROBE_NODES).contains(&used), "{used}");
        let worth = AI_EVAL.trigger * kept(warp_of(&state, AI)) * price;
        close(gained(&state, &AI_EVAL, &prices_of(prices)), worth);
    }
}

#[test]
fn r7471000_with_no_unit_to_force_it_prices_nothing() {
    // The aura reads alike beside the twin, its text given back before scoring.
    let state = awake(board(
        "ai-trigger-warp-alone",
        json!({ "backrow": [warp(true)] }),
        json!({}),
    ));
    let (prices, _) = priced(&state);
    close(priced_or_zero(&prices, WARP, AI).unwrap_or(0.0), 0.0);
}

#[test]
fn r7471000_r185_an_enemy_hand_card_changes_no_price() {
    let a = board(
        "ai-trigger-warp-r185",
        json!({ "field": [plain(3, 8)], "backrow": [warp(true)] }),
        json!({ "hand": [VANILLA], "backrow": [SHEEPISH] }),
    );
    let mut b = a.clone();
    b.players[HUMAN].hand[0].def_id = OVERSEER.to_string();
    b.players[HUMAN]
        .backrow
        .iter_mut()
        .flatten()
        .next()
        .expect("the enemy's Trap is set")
        .def_id = MY_PAWN.to_string();
    let probe_of = |state: &GameState| {
        let public = redact(state, AI);
        let ground = det_ground(&public, AI);
        determinize_on(
            &public,
            AI,
            &mut Rng::new(AI_SEARCH.probe_seed, 0),
            DeterminizeOptions::default(),
            &ground,
        )
    };
    let (on_a, on_b) = (priced(&probe_of(&a)), priced(&probe_of(&b)));
    assert!(price_of(&on_a.0, WARP, AI) > 0.0, "{on_a:?}");
    assert_eq!(on_a, on_b);
}

#[test]
fn r7471000_an_enemy_field_spell_prices_as_its_controllers() {
    let state = awake(board(
        "ai-trigger-warp-enemy",
        json!({}),
        json!({ "field": [plain(3, 8)], "backrow": [warp(true)] }),
    ));
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, WARP, HUMAN) > 0.0, "{prices:?}");
}

#[test]
fn r7471000_an_own_hand_field_spell_is_priced_as_it_would_arrive() {
    // Set first (R923001); the base face enters Dormant (R6510002), so its text answers nothing yet.
    let set = board(
        "ai-trigger-warp-hand",
        json!({ "field": [plain(3, 8)], "backrow": [warp(true)] }),
        json!({}),
    );
    let held = board(
        "ai-trigger-warp-hand",
        json!({ "field": [plain(3, 8)], "hand": [warp(true)] }),
        json!({}),
    );
    let ((on_board, set_nodes), (in_hand, held_nodes)) = (priced(&set), priced(&held));
    assert!(price_of(&in_hand, WARP, AI) > 0.0, "{in_hand:?}");
    close(price_of(&in_hand, WARP, AI), price_of(&on_board, WARP, AI));
    assert_eq!(held_nodes, set_nodes + 1, "a spawn more");
    let base = board(
        "ai-trigger-warp-hand",
        json!({ "field": [plain(3, 8)], "hand": [warp(false)] }),
        json!({}),
    );
    assert_eq!(priced(&base), (vec![], 1), "one spawn, then nothing");
}

#[test]
fn r7471000_a_dormant_copy_reads_no_price() {
    let state = awake(board(
        "ai-trigger-warp-dormant",
        json!({ "field": [plain(3, 8)], "backrow": [warp(false)] }),
        json!({}),
    ));
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, WARP, AI) > 0.0, "{prices:?}");
    // R6510002: as the base face enters (R1839000).
    let mut dormant = state.clone();
    let id = warp_of(&state, AI).id.clone();
    find_instance_mut(&mut dormant, &id)
        .expect("the Warp Disruptor")
        .slumber = Some(Slumber { turns: Some(1) });
    assert_eq!(priced(&dormant), (vec![], 0));
    assert_eq!(gained(&dormant, &AI_EVAL, &prices_of(prices)), 0.0);
}

#[test]
fn r7471000_a_zero_weight_reads_no_backrow_price() {
    const ZERO: EvalWeights = EvalWeights {
        trigger: 0.0,
        ..AI_EVAL
    };
    let state = awake(board(
        "ai-trigger-warp-zero",
        json!({ "field": [plain(3, 8)], "backrow": [warp(true)] }),
        json!({}),
    ));
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, WARP, AI) > 0.0, "{prices:?}");
    let prices = prices_of(prices);
    for w in [&ZERO, &GREEDY_EVAL] {
        assert_eq!(gained(&state, w, &prices), 0.0);
    }
}

#[test]
fn r7471000_backrow_probes_stay_within_the_cap() {
    let field = json!([MIND, OVERSEER, JUGGLER, RHINO, JLOCKWORK]);
    let state = awake(board(
        "ai-trigger-warp-budget",
        json!({ "field": field, "backrow": [warp(true)], "hand": [warp(true)] }),
        json!({ "field": field, "backrow": [warp(true)] }),
    ));
    let (_, used) = priced(&state);
    assert!(used <= AI_TRIGGER_PROBE_NODES, "{used}");
    let decision = decide(
        &state,
        AI,
        &mut AiOptions::new(create_rng("ai-trigger-warp-budget", 0)),
    )
    .expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}
