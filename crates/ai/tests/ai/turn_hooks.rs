//! A backrow card's turn hooks in the AI's evaluation (R2477000): the decision's root fires each
//! start-of-turn and end-of-turn hook of the seat's backrow and hand Field Spells once (`turn_hook_prices`),
//! and `material` adds `AI_EVAL.turn_hook` of the price. R9457000: a hook that prompts is answered at its
//! best and priced, a staying card's never above 0. The frozen
//! baseline reads no price, and a call not passed a decision's prices reads none. R2565000 prices the same
//! hooks for a Unit on either field and a Field Spell readable in the enemy's backrow; a face-down enemy card
//! is never probed (R185). R2689000 counts the start-of-turn and end-of-turn part of a price once for each
//! time its controller's turn runs it, and prices the opponent's turn start. R4024000: a price is kept per
//! controller. R5436000: an End of turn another card granted a unit (FvH #79 Post Human Aesthetist's Steal,
//! R5237006) is priced as the holder's own.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, budget_counter, close, decision_prices_at, register_cards, unit};

const MANA_WELL: &str = "core-006";
const RUSH_TOKEN_FARM: &str = "core-058";
const UNBIASED_IMMIGRATION: &str = "core-059";
const ANGUISH_AMULET: &str = "core-065";
const ACE_IN_THE_HOLE: &str = "classic-065";
const POWER_TO_THRIVE: &str = "classic-081";
const LEVEL_UP: &str = "traininggrounds-031";
const HOOKLESS_2: &str = "stand-in (2) Field Spell";
const MUTATE_SPELL: &str = "classic-078";
const VANILLA: &str = "core-008";
const GATLING_PEA: &str = "meditative-013";
const GRAVEDIGGER: &str = "core-037";
const MELTDOWN_LAYER: &str = "stinkyscape-t-meltdown-layer";
const HIT_JOB: &str = "core-016";
const HARMONY_SPIRIT: &str = "meditativeplus-021";
const FED_FAUCI: &str = "core-091";
const JOINT_FILING: &str = "meditative-009";
const LIVING_BOMB: &str = "classic-062";
const SHREDDER_10: &str = "core-013";
const DANGEROUS_VARIANT: &str = "felinorsvshumans-101";
const DEEP_CRAWLER: &str = "infiniteassault-185";
const PLAGIARIZED_CRAWLER: &str = "felinorsvshumans-171";
const MENCION_STRONGHOLD: &str = "stinkyscapeplusplus-040";
const RIVAL: &str = "stand-in (2) 3/3";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

fn board(seed: &str, hand: Value, backrow: Value, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "backrow": backrow, "library": LIBRARY },
        "p2": { "hand": [VANILLA], "backrow": enemy, "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn priced(state: &GameState) -> (Vec<TurnHookPrice>, usize) {
    let counter = budget_counter();
    let prices = turn_hook_prices(state, AI, &counter);
    (prices, counter.used())
}

fn price_of(prices: &[TurnHookPrice], def_id: &str, radiant: bool) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.radiant == radiant)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{def_id}'s turn hooks are priced: {prices:?}"))
}

fn price_for(prices: &[TurnHookPrice], def_id: &str, controller: PlayerId) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && !entry.radiant && entry.controller == controller)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{controller:?}'s {def_id} is priced: {prices:?}"))
}

fn priced_order(prices: &[TurnHookPrice]) -> Vec<(&str, PlayerId)> {
    prices
        .iter()
        .map(|entry| (entry.def_id.as_str(), entry.controller))
        .collect()
}

fn opponent_turn_of(prices: &[TurnHookPrice], def_id: &str, radiant: bool) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.radiant == radiant)
        .map(|entry| entry.opponent_turn)
        .unwrap_or_else(|| panic!("{def_id}'s turn hooks are priced: {prices:?}"))
}

fn prices_of(turn_hooks: Vec<TurnHookPrice>) -> Prices {
    Prices {
        turn_hooks,
        ..Prices::default()
    }
}

fn eval_with(state: &GameState, prices: Vec<TurnHookPrice>) -> f64 {
    let prices = Prices {
        turn_hooks: prices,
        ..Prices::default()
    };
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, &prices)
}

fn held_eval(state: &GameState) -> f64 {
    eval_with(state, priced(state).0)
}

fn mana_well_on_curve(tier: Handicap) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": "ai-hook-curve",
        "turn": 5,
        "p1": { "hand": [MANA_WELL], "mana": 3, "library": LIBRARY },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone();
    state.players[AI].handicap = Some(tier);
    // Mana Well is Tradable since #6216, and a Trade for a (1) to play beats it here: none is left this turn,
    // so the choice is the play or holding the well.
    state.players[AI].trades_per_turn = Some(0);
    state
}

#[test]
fn r2477000_an_own_mana_well_prices_the_crystal_it_gains() {
    let state = board("ai-hook-well", json!([]), json!([MANA_WELL]), json!([]));
    let (prices, used) = priced(&state);
    close(price_of(&prices, MANA_WELL, false), AI_EVAL.next_turn_mana);
    assert_eq!(
        used, 3,
        "one start-of-turn hook, one node; R7391001: two chained firings that repeat"
    );

    let radiant = board(
        "ai-hook-well",
        json!([]),
        json!([{ "def": MANA_WELL, "radiant": true }]),
        json!([]),
    );
    let (prices, _) = priced(&radiant);
    close(price_of(&prices, MANA_WELL, true), 2.0 * AI_EVAL.next_turn_mana);
}

#[test]
fn r2477000_an_own_hook_field_spell_scores_above_a_hookless_one_of_its_cost() {
    for (hooked, hookless) in [(RUSH_TOKEN_FARM, HOOKLESS_2), (MANA_WELL, HOOKLESS_2)] {
        let with_hook = board("ai-hook-pair", json!([]), json!([hooked]), json!([]));
        let without = board("ai-hook-pair", json!([]), json!([hookless]), json!([]));
        close(
            evaluate(&with_hook, AI, NextSwing::Enemy, &AI_EVAL),
            evaluate(&without, AI, NextSwing::Enemy, &AI_EVAL),
        );
        let (prices, _) = priced(&with_hook);
        let price = price_of(&prices, hooked, false);
        assert!(price > 0.0, "{hooked}'s firing pays its owner: {price}");
        let (hooked_eval, hookless_eval) = (held_eval(&with_hook), held_eval(&without));
        assert!(
            hooked_eval > hookless_eval,
            "{hooked} {hooked_eval} against {hookless} {hookless_eval}"
        );
    }
}

#[test]
fn r2477000_an_anguish_amulet_scores_no_more_than_a_hookless_one() {
    let mask = board("ai-hook-mask", json!([]), json!([ANGUISH_AMULET]), json!([]));
    let (prices, used) = priced(&mask);
    let price = price_of(&prices, ANGUISH_AMULET, false);
    assert!(
        price <= 0.0,
        "R9457000: its answered hook is no gain a stay repeats: {price}"
    );
    assert_eq!(
        used, 5,
        "R9457000: the firing and its three answers; R7391001: a chain that stops at the prompt"
    );
    let mutate = board("ai-hook-mask", json!([]), json!([MUTATE_SPELL]), json!([]));
    let (mask_eval, mutate_eval) = (held_eval(&mask), held_eval(&mutate));
    assert!(mask_eval <= mutate_eval, "{mask_eval} against {mutate_eval}");
}

#[test]
fn r2477000_an_enemy_face_down_card_is_priced_as_before() {
    let held = |controller: PlayerId| {
        [ACE_IN_THE_HOLE]
            .map(|def_id| TurnHookPrice {
                def_id: def_id.to_string(),
                radiant: false,
                grants: Vec::new(),
                controller,
                price: 10.0,
                opponent_turn: 0.0,
                later: Vec::new(),
                priced_on: (0, PlayerId::P1),
                lane: None,
            })
            .to_vec()
    };
    let enemy = board("ai-hook-enemy", json!([]), json!([]), json!([ACE_IN_THE_HOLE]));
    assert_eq!(
        priced(&enemy),
        (vec![], 0),
        "an enemy face-down card is never probed"
    );
    assert_eq!(
        eval_with(&enemy, held(HUMAN)),
        evaluate(&enemy, AI, NextSwing::Enemy, &AI_EVAL),
        "nor priced"
    );

    let own = board("ai-hook-enemy", json!([]), json!([ACE_IN_THE_HOLE]), json!([]));
    close(
        eval_with(&own, held(AI)) - evaluate(&own, AI, NextSwing::Enemy, &AI_EVAL),
        AI_EVAL.turn_hook * 10.0,
    );
}

#[test]
fn r2477000_a_hand_field_spell_is_priced_by_setting_it_first() {
    let state = board("ai-hook-hand", json!([MANA_WELL]), json!([]), json!([]));
    let (prices, used) = priced(&state);
    close(price_of(&prices, MANA_WELL, false), AI_EVAL.next_turn_mana);
    assert_eq!(
        used, 4,
        "a spawn and a firing; R7391001: two chained firings that repeat"
    );
}

#[test]
fn r2477000_a_board_without_a_turn_hook_prices_nothing_and_spends_no_node() {
    let state = board(
        "ai-hook-none",
        json!([VANILLA, POWER_TO_THRIVE]),
        json!([LEVEL_UP]),
        json!([]),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r2477000_the_probes_stay_within_their_cap_and_the_decision_within_its_budget() {
    let state = board(
        "ai-hook-budget",
        json!([MANA_WELL, { "def": MANA_WELL, "radiant": true }, UNBIASED_IMMIGRATION]),
        json!([RUSH_TOKEN_FARM, ANGUISH_AMULET, ACE_IN_THE_HOLE, LEVEL_UP]),
        json!([]),
    );
    let (_, used) = priced(&state);
    assert!((1..=AI_TURN_HOOK_PROBE_NODES).contains(&used), "{used}");
    let decision =
        decide(&state, AI, &mut AiOptions::new(create_rng("ai-hook-budget", 0))).expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}

#[test]
fn r2477000_decide_plays_mana_well_with_spare_mana_at_medium_and_hard() {
    for tier in [AI_DIFFICULTY.medium, AI_DIFFICULTY.hard] {
        let state = mana_well_on_curve(tier);
        let well = state.players[AI].hand[0].id.clone();
        for cursor in 0..2 {
            let decision = decide(
                &state,
                AI,
                &mut AiOptions::new(create_rng("ai-hook-curve", cursor)),
            )
            .expect("a decision");
            assert!(
                matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == well),
                "{tier:?} cursor {cursor}: {:?}",
                decision.action
            );
        }
    }
}

#[test]
fn r2477000_the_frozen_baseline_and_a_finished_decision_read_no_price() {
    assert_eq!(GREEDY_EVAL.turn_hook, 0.0);
    let state = board(
        "ai-hook-decide",
        json!([VANILLA]),
        json!([RUSH_TOKEN_FARM]),
        json!([]),
    );
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, RUSH_TOKEN_FARM, false) > 0.0);
    let greedy = evaluate(&state, AI, NextSwing::Enemy, &GREEDY_EVAL);
    let prices = Prices {
        turn_hooks: prices,
        ..Prices::default()
    };
    let held = evaluate_priced(&state, AI, NextSwing::Enemy, &GREEDY_EVAL, &prices);
    assert_eq!(held, greedy, "the frozen baseline reads no price");

    let before = evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL);
    decide(&state, AI, &mut AiOptions::new(create_rng("ai-hook-decide", 0))).expect("the AI acts");
    assert_eq!(
        evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL),
        before,
        "a decision leaves no price behind"
    );
}

fn sides(seed: &str, p1: Value, p2: Value) -> GameState {
    register_cards();
    let side = |setup: Value| {
        let mut merged = serde_json::Map::new();
        merged.insert("library".to_string(), json!(LIBRARY));
        merged.extend(setup.as_object().expect("a side's setup").clone());
        Value::Object(merged)
    };
    scenario(json!({ "seed": seed, "p1": side(p1), "p2": side(p2) }))
        .state()
        .clone()
}

#[test]
fn r2565000_a_unit_with_a_turn_hook_is_priced_on_either_field() {
    let own = sides("ai-hook-unit", json!({ "field": [GATLING_PEA] }), json!({}));
    let (prices, used) = priced(&own);
    assert!(price_of(&prices, GATLING_PEA, false) > 0.0, "{prices:?}");
    assert_eq!(used, 1, "one end-of-turn hook, one node");

    let enemy = sides("ai-hook-unit", json!({}), json!({ "field": [GATLING_PEA] }));
    let (prices, used) = priced(&enemy);
    assert!(
        price_of(&prices, GATLING_PEA, false) > 0.0,
        "the enemy's hit is priced from its side: {prices:?}"
    );
    assert_eq!(used, 1);

    let both = sides(
        "ai-hook-unit",
        json!({ "field": [GATLING_PEA] }),
        json!({ "field": [GATLING_PEA] }),
    );
    let (prices, used) = priced(&both);
    assert_eq!(
        priced_order(&prices),
        [(GATLING_PEA, AI), (GATLING_PEA, HUMAN)],
        "each side's copy is priced on its own board, the seat's first (R4024000)"
    );
    assert_eq!(used, 2, "one end-of-turn hook each");
}

#[test]
fn r4024000_a_shredder_on_each_side_is_priced_on_the_board_it_hits() {
    let state = sides(
        "ai-hook-shredder",
        json!({ "field": [SHREDDER_10] }),
        json!({ "field": [SHREDDER_10, VANILLA, VANILLA, VANILLA] }),
    );
    let (prices, used) = priced(&state);
    assert_eq!(
        priced_order(&prices),
        [(SHREDDER_10, AI), (SHREDDER_10, HUMAN)],
        "the seat's copy first"
    );
    assert_eq!(used, 2, "one end-of-turn hook each");
    let (own, enemy) = (
        price_for(&prices, SHREDDER_10, AI),
        price_for(&prices, SHREDDER_10, HUMAN),
    );
    assert!(
        own > enemy,
        "four units to hit against one: {own} against {enemy}"
    );
    let held = prices_of(prices.clone());
    for player in [AI, HUMAN] {
        let shredder = unit(&state, player, SHREDDER_10);
        close(
            unit_worth(&state, shredder, &AI_EVAL, &held)
                - unit_worth(&state, shredder, &AI_EVAL, Prices::NONE),
            AI_EVAL.turn_hook * price_for(&prices, SHREDDER_10, player),
        );
    }
}

#[test]
fn r4024000_a_shredder_in_the_ai_hand_is_not_priced_by_the_enemy_s_copy() {
    let state = sides(
        "ai-hook-shredder",
        json!({ "hand": [SHREDDER_10] }),
        json!({ "field": [SHREDDER_10, VANILLA, VANILLA, VANILLA] }),
    );
    let (prices, used) = priced(&state);
    assert_eq!(
        priced_order(&prices),
        [(SHREDDER_10, HUMAN), (SHREDDER_10, AI)],
        "the enemy's board, then the seat's hand"
    );
    assert_eq!(used, 3, "a firing, then a spawn and a firing");
    let (own, enemy) = (
        price_for(&prices, SHREDDER_10, AI),
        price_for(&prices, SHREDDER_10, HUMAN),
    );
    assert!(
        own > enemy,
        "the hand copy hits four units: {own} against {enemy}"
    );
}

#[test]
fn r2565000_unit_worth_carries_the_price_for_the_unit_s_controller() {
    for (seed, p1, p2, owner) in [
        ("ai-hook-worth", json!({ "field": [GATLING_PEA] }), json!({}), AI),
        (
            "ai-hook-worth",
            json!({}),
            json!({ "field": [GATLING_PEA] }),
            HUMAN,
        ),
    ] {
        let state = sides(seed, p1, p2);
        let pea = unit(&state, owner, GATLING_PEA);
        let (prices, _) = priced(&state);
        let price = price_of(&prices, GATLING_PEA, false);
        let prices = prices_of(prices);
        let bare = unit_worth(&state, pea, &AI_EVAL, Prices::NONE);
        let held = unit_worth(&state, pea, &AI_EVAL, &prices);
        close(held - bare, AI_EVAL.turn_hook * price);
        let kill_bare = kill_worth(&state, pea, &AI_EVAL, Prices::NONE);
        let kill_held = kill_worth(&state, pea, &AI_EVAL, &prices);
        close(kill_held - kill_bare, AI_EVAL.turn_hook * price);
        let greedy = unit_worth(&state, pea, &GREEDY_EVAL, &prices);
        close(greedy, unit_worth(&state, pea, &GREEDY_EVAL, Prices::NONE));
    }
}

#[test]
fn r2565000_an_enemy_engine_scores_below_a_blank_body_and_an_own_one_above() {
    let engine = sides("ai-hook-side", json!({}), json!({ "field": [GATLING_PEA] }));
    let (prices, _) = priced(&engine);
    let bare = evaluate(&engine, AI, NextSwing::Enemy, &AI_EVAL);
    assert!(
        eval_with(&engine, prices) < bare,
        "an enemy engine counts for its owner"
    );

    let own = sides("ai-hook-side", json!({ "field": [GATLING_PEA] }), json!({}));
    let (prices, _) = priced(&own);
    assert!(
        eval_with(&own, prices) > evaluate(&own, AI, NextSwing::Enemy, &AI_EVAL),
        "an own engine counts for the seat"
    );
}

#[test]
fn r2565000_an_enemy_face_up_field_spell_is_priced_a_face_down_trap_is_not() {
    let state = board(
        "ai-hook-readable",
        json!([]),
        json!([]),
        json!([ACE_IN_THE_HOLE, MANA_WELL]),
    );
    let (prices, used) = priced(&state);
    assert_eq!(
        used, 3,
        "the Field Spell's one hook and two chained firings (R7391001), nothing for the trap"
    );
    assert_eq!(prices.len(), 1, "{prices:?}");
    assert!(
        price_of(&prices, MANA_WELL, false) > 0.0,
        "the enemy's mana is the enemy's gain"
    );
    let bare = evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL);
    close(
        bare - eval_with(&state, prices),
        AI_EVAL.turn_hook * AI_EVAL.next_turn_mana,
    );
    let trap = vec![TurnHookPrice {
        def_id: ACE_IN_THE_HOLE.to_string(),
        radiant: false,
        grants: Vec::new(),
        controller: HUMAN,
        price: 10.0,
        opponent_turn: 0.0,
        later: Vec::new(),
        priced_on: (0, PlayerId::P1),
        lane: None,
    }];
    close(eval_with(&state, trap), bare);
}

#[test]
fn r2565000_a_hand_unit_is_priced_by_placing_it_first() {
    let state = sides("ai-hook-hand-unit", json!({ "hand": [GATLING_PEA] }), json!({}));
    let (prices, used) = priced(&state);
    assert!(price_of(&prices, GATLING_PEA, false) > 0.0, "{prices:?}");
    assert_eq!(used, 2, "a spawn and a firing");

    let full = sides(
        "ai-hook-hand-unit",
        json!({ "hand": [GATLING_PEA], "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }),
        json!({}),
    );
    assert_eq!(active_units_of(&full, AI).len(), 5);
    let (prices, _) = priced(&full);
    assert!(
        price_of(&prices, GATLING_PEA, false) > 0.0,
        "a full row still prices it: {prices:?}"
    );
}

#[test]
fn r2565000_a_hand_unit_without_a_turn_hook_is_not_probed() {
    let state = sides(
        "ai-hook-hand-plain",
        json!({ "hand": [VANILLA, HIT_JOB] }),
        json!({ "field": [VANILLA] }),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r2565000_a_turn_hook_that_harms_its_holder_prices_below_zero() {
    let own = sides("ai-hook-harm", json!({ "field": [MELTDOWN_LAYER] }), json!({}));
    let (prices, _) = priced(&own);
    assert!(
        price_of(&prices, MELTDOWN_LAYER, false) < 0.0,
        "its end of turn costs it health: {prices:?}"
    );
    let worth = unit_worth(&own, unit(&own, AI, MELTDOWN_LAYER), &AI_EVAL, Prices::NONE);
    let held = unit_worth(&own, unit(&own, AI, MELTDOWN_LAYER), &AI_EVAL, &prices_of(prices));
    assert!(held < worth, "{held} against {worth}");

    let enemy = sides("ai-hook-harm", json!({}), json!({ "field": [MELTDOWN_LAYER] }));
    let (prices, _) = priced(&enemy);
    assert!(price_of(&prices, MELTDOWN_LAYER, false) < 0.0, "{prices:?}");
}

#[test]
fn r2565000_a_gravedigger_is_priced_by_the_card_it_returns() {
    let full = sides(
        "ai-hook-digger",
        json!({ "field": [GRAVEDIGGER], "graveyard": [VANILLA, VANILLA] }),
        json!({}),
    );
    let (prices, used) = priced(&full);
    assert!(price_of(&prices, GRAVEDIGGER, false) > 0.0, "{prices:?}");
    assert_eq!(used, 1);
}

#[test]
fn r2565000_the_probes_of_two_crowded_boards_stay_within_their_cap_and_the_decision_within_its_budget() {
    let state = sides(
        "ai-hook-crowd",
        json!({
            "hand": [GATLING_PEA, MANA_WELL, { "def": GRAVEDIGGER, "radiant": true }],
            "field": [GRAVEDIGGER, MELTDOWN_LAYER],
            "backrow": [RUSH_TOKEN_FARM],
            "graveyard": [VANILLA, VANILLA],
        }),
        json!({
            "field": [GATLING_PEA, { "def": GATLING_PEA, "radiant": true }, GRAVEDIGGER],
            "backrow": [UNBIASED_IMMIGRATION, ACE_IN_THE_HOLE],
            "graveyard": [VANILLA, VANILLA],
        }),
    );
    let (prices, used) = priced(&state);
    assert!((1..=AI_TURN_HOOK_PROBE_NODES).contains(&used), "{used}");
    assert!(
        prices.iter().all(|entry| entry.def_id != ACE_IN_THE_HOLE),
        "{prices:?}"
    );
    let decision =
        decide(&state, AI, &mut AiOptions::new(create_rng("ai-hook-crowd", 0))).expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}

fn played_target(action: &ActionBody) -> Option<&str> {
    match action {
        ActionBody::Play {
            targets: Some(targets),
            ..
        } => match targets.first() {
            Some(Selection::Instance { instance_id }) => Some(instance_id),
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn r2565000_decide_removes_a_gatling_pea_before_a_vanilla_unit_of_better_stats() {
    // A 3/7 body is worth a little more than the Pea's 2/6 and Armor 2 (10.6 against 10) before the price.
    let state = sides(
        "ai-hook-removal",
        json!({ "hand": [HIT_JOB], "mana": 3 }),
        json!({ "field": [GATLING_PEA, { "def": VANILLA, "statsOverride": { "attack": 3, "health": 7 } }] }),
    );
    let pea = unit(&state, HUMAN, GATLING_PEA).id.clone();
    for cursor in 0..2 {
        let decision = decide(
            &state,
            AI,
            &mut AiOptions::new(create_rng("ai-hook-removal", cursor)),
        )
        .expect("the AI acts");
        assert_eq!(
            played_target(&decision.action),
            Some(pea.as_str()),
            "cursor {cursor}: {:?}",
            decision.action
        );
    }
}

#[test]
fn r2565000_decide_trades_a_vanilla_unit_before_its_own_gravedigger() {
    // A 4/5 Mr. Vanilla and a Gravedigger are the same body; the enemy's Taunt 5/4 kills what attacks it, so
    // one trades. The AI keeps the Gravedigger, wherever it stands in the row.
    let vanilla = json!({ "def": VANILLA, "statsOverride": { "attack": 4, "health": 5 } });
    let taunt = json!({ "def": HARMONY_SPIRIT, "statsOverride": { "attack": 5, "health": 4 } });
    for field in [json!([GRAVEDIGGER, vanilla]), json!([vanilla, GRAVEDIGGER])] {
        let state = sides(
            "ai-hook-trade",
            json!({ "field": field, "graveyard": [VANILLA, VANILLA] }),
            json!({ "field": [taunt] }),
        );
        let digger = unit(&state, AI, GRAVEDIGGER).id.clone();
        let (prices, _) = priced(&state);
        assert!(price_of(&prices, GRAVEDIGGER, false) > 0.0, "{prices:?}");
        for cursor in 0..2 {
            let decision = decide(
                &state,
                AI,
                &mut AiOptions::new(create_rng("ai-hook-trade", cursor)),
            )
            .expect("the AI acts");
            match &decision.action {
                ActionBody::Attack { attacker_id, .. } => {
                    assert_ne!(*attacker_id, digger, "cursor {cursor}: {:?}", decision.action)
                }
                other => panic!("cursor {cursor}: the AI trades: {other:?}"),
            }
        }
    }
}

#[test]
fn r2689000_joint_filing_multiplies_a_unit_s_turn_hook_price_for_its_controller_alone() {
    let filed = |backrow: Value, enemy: Value| {
        sides(
            "ai-hook-filing",
            json!({ "field": [{ "def": FED_FAUCI, "counters": { "plague": 1 } }], "backrow": backrow }),
            json!({ "backrow": enemy }),
        )
    };
    let (prices, _) = priced(&filed(json!([JOINT_FILING]), json!([])));
    let price = price_of(&prices, FED_FAUCI, false);
    close(price, AI_EVAL.next_turn_mana);
    let prices = prices_of(prices);
    for (backrow, enemy, runs) in [
        (json!([]), json!([]), 1.0),
        (json!([JOINT_FILING]), json!([]), 2.0),
        (json!([{ "def": JOINT_FILING, "radiant": true }]), json!([]), 3.0),
        (json!([]), json!([JOINT_FILING]), 1.0),
    ] {
        let state = filed(backrow, enemy);
        let fauci = unit(&state, AI, FED_FAUCI);
        close(
            unit_worth(&state, fauci, &AI_EVAL, &prices) - unit_worth(&state, fauci, &AI_EVAL, Prices::NONE),
            runs * AI_EVAL.turn_hook * price,
        );
    }
}

#[test]
fn r2689000_a_radiant_living_bomb_is_priced_by_the_enemy_s_plagued_permanents() {
    let plagued = json!({ "def": VANILLA, "counters": { "plague": 1 } });
    let bomb = json!({ "def": LIVING_BOMB, "radiant": true });
    let bombed = |backrow: Value, enemy: Value| {
        sides(
            "ai-hook-bomb",
            json!({ "backrow": backrow }),
            json!({ "field": enemy }),
        )
    };
    let lift = |state: &GameState, prices: &[TurnHookPrice]| {
        eval_with(state, prices.to_vec()) - evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
    };

    let none = bombed(json!([bomb]), json!([VANILLA]));
    let one = bombed(json!([bomb]), json!([plagued, VANILLA]));
    let two = bombed(json!([bomb]), json!([plagued, plagued]));
    let (none_prices, _) = priced(&none);
    let (one_prices, used) = priced(&one);
    let (two_prices, _) = priced(&two);
    assert_eq!(used, 1, "one start-of-the-opponent's-turn hook, one node");
    close(price_of(&one_prices, LIVING_BOMB, true), 0.0);
    assert!(
        opponent_turn_of(&one_prices, LIVING_BOMB, true) > 0.0,
        "{one_prices:?}"
    );
    close(lift(&none, &none_prices), 0.0);
    let (lift_one, lift_two) = (lift(&one, &one_prices), lift(&two, &two_prices));
    assert!(lift_one > 0.0, "{lift_one}");
    assert!(lift_two > lift_one, "{lift_two} against {lift_one}");

    let filing = bombed(json!([bomb, JOINT_FILING]), json!([plagued, VANILLA]));
    close(lift(&filing, &one_prices), lift_one);
}

#[test]
fn r2689000_a_radiant_living_bomb_in_hand_is_priced_by_setting_it_first() {
    let state = sides(
        "ai-hook-bomb-hand",
        json!({ "hand": [{ "def": LIVING_BOMB, "radiant": true }] }),
        json!({ "field": [{ "def": VANILLA, "counters": { "plague": 1 } }] }),
    );
    let (prices, used) = priced(&state);
    assert_eq!(used, 2, "a spawn and a firing");
    assert!(opponent_turn_of(&prices, LIVING_BOMB, true) > 0.0, "{prices:?}");
}

/// R5436000: Post Human Aesthetist (FvH #79), whose Cry gives a Human of either side its End of turn.
const AESTHETIST: &str = "felinorsvshumans-079";
const AESTHETIST_GRANT: &str = "felinorsvshumans-079#endOfTurn";
const BOOK_DEATH: &str = "meditative-058#bookDeath";

/// R5436000: FvH #79's Radiant grant, "End of turn: Steal a random enemy Unit" (R5237006).
fn steal_grant() -> Grant {
    Grant {
        grant: AESTHETIST_GRANT.to_string(),
        radiant: true,
        params: Default::default(),
        on: Some(GrantOn::EndOfTurn),
    }
}

fn grant_to(state: &mut GameState, player: PlayerId, lane: usize, grant: Grant) -> String {
    let id = active_units_of(state, player)[lane - 1].id.clone();
    find_instance_mut(state, &id)
        .expect("the unit is on the field")
        .grants
        .get_or_insert_with(Vec::new)
        .push(grant);
    id
}

fn price_lift(state: &GameState, card: &CardInstance, prices: &Prices) -> f64 {
    unit_worth(state, card, &AI_EVAL, prices) - unit_worth(state, card, &AI_EVAL, Prices::NONE)
}

fn granted_board(seed: &str, holder: PlayerId) -> (GameState, GameState) {
    let bare = sides(seed, json!({ "field": [VANILLA] }), json!({ "field": [VANILLA] }));
    let mut granted = bare.clone();
    grant_to(&mut granted, holder, 1, steal_grant());
    (granted, bare)
}

/// Two plagued Fed Faucis on the AI's field, a Mr. Vanilla on the human's.
fn two_faucis(seed: &str) -> GameState {
    let fauci = json!({ "def": FED_FAUCI, "counters": { "plague": 1 } });
    sides(
        seed,
        json!({ "field": [fauci, fauci] }),
        json!({ "field": [VANILLA] }),
    )
}

#[test]
fn r5436000_an_enemy_human_holding_a_granted_steal_scores_below_the_same_board_without_it() {
    let (granted, bare) = granted_board("ai-hook-grant-enemy", HUMAN);
    let (prices, used) = priced(&granted);
    assert_eq!(used, 1, "the granted End of turn's one firing: {prices:?}");
    let price = price_for(&prices, VANILLA, HUMAN);
    assert!(price > 0.0, "a Steal pays its holder's controller: {price}");
    close(
        evaluate(&granted, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&bare, AI, NextSwing::Enemy, &AI_EVAL),
    );
    let stealer = unit(&granted, HUMAN, VANILLA);
    close(
        price_lift(&granted, stealer, &prices_of(prices.clone())),
        AI_EVAL.turn_hook * price,
    );
    let (held, without) = (
        eval_with(&granted, prices),
        evaluate(&bare, AI, NextSwing::Enemy, &AI_EVAL),
    );
    assert!(
        held < without,
        "an enemy stealing Human counts for its owner: {held} against {without}"
    );
}

#[test]
fn r5436000_an_own_human_holding_a_granted_steal_scores_above_the_same_board_without_it() {
    let (granted, bare) = granted_board("ai-hook-grant-own", AI);
    let (prices, _) = priced(&granted);
    let price = price_for(&prices, VANILLA, AI);
    assert!(price > 0.0, "a Steal pays its holder's controller: {price}");
    let (held, without) = (
        eval_with(&granted, prices),
        evaluate(&bare, AI, NextSwing::Enemy, &AI_EVAL),
    );
    assert!(
        held > without,
        "an own stealing Human counts for the seat: {held} against {without}"
    );
}

#[test]
fn r5436000_a_granted_copy_and_a_bare_copy_of_one_human_each_read_their_own_price() {
    let fauci = json!({ "def": FED_FAUCI, "counters": { "plague": 1 } });
    let alone = sides(
        "ai-hook-pair",
        json!({ "field": [fauci] }),
        json!({ "field": [VANILLA] }),
    );
    let bare_price = price_of(&priced(&alone).0, FED_FAUCI, false);
    close(bare_price, AI_EVAL.next_turn_mana);
    for granted_lane in [1usize, 2] {
        let mut state = two_faucis("ai-hook-pair");
        grant_to(&mut state, AI, granted_lane, steal_grant());
        let (prices, used) = priced(&state);
        assert_eq!(
            used, 3,
            "lane {granted_lane}: a bare copy's one firing and the granted copy's two: {prices:?}"
        );
        let mut own: Vec<f64> = prices
            .iter()
            .filter(|entry| entry.def_id == FED_FAUCI && entry.controller == AI)
            .map(|entry| entry.price)
            .collect();
        own.sort_by(f64::total_cmp);
        assert_eq!(
            own.len(),
            2,
            "lane {granted_lane}: one price per copy: {prices:?}"
        );
        close(own[0], bare_price);
        assert!(
            own[1] > own[0],
            "lane {granted_lane}: the granted copy also steals: {own:?}"
        );
        let held = prices_of(prices);
        let units = active_units_of(&state, AI);
        let (bare, granted) = (units[2 - granted_lane], units[granted_lane - 1]);
        close(price_lift(&state, bare, &held), AI_EVAL.turn_hook * bare_price);
        let (granted_lift, bare_lift) = (
            price_lift(&state, granted, &held),
            price_lift(&state, bare, &held),
        );
        assert!(
            granted_lift > bare_lift,
            "lane {granted_lane}: {granted_lift} against {bare_lift}"
        );
    }
}

#[test]
fn r5436000_a_granted_death_does_not_split_a_copy_s_turn_hook_price() {
    let mut state = two_faucis("ai-hook-pair");
    grant_to(
        &mut state,
        AI,
        1,
        Grant {
            grant: BOOK_DEATH.to_string(),
            radiant: false,
            params: Default::default(),
            on: None,
        },
    );
    let (prices, used) = priced(&state);
    let own = prices
        .iter()
        .filter(|entry| entry.def_id == FED_FAUCI && entry.controller == AI)
        .count();
    assert_eq!(own, 1, "a granted Death changes no turn hook: {prices:?}");
    assert_eq!(used, 1, "{prices:?}");
}

#[test]
fn r5436000_decide_removes_a_human_holding_a_granted_steal_before_a_human_of_far_better_stats() {
    // The AI's look at the enemy's turn already sees one Steal, so without the price it aims at the other
    // Human from 14/14; with it, from 20/20. 16/16 sits between.
    let weak = json!({ "def": VANILLA, "statsOverride": { "attack": 2, "health": 2 } });
    let strong = json!({ "def": VANILLA, "statsOverride": { "attack": 16, "health": 16 } });
    for granted_lane in [1usize, 2] {
        let field = if granted_lane == 1 {
            json!([weak, strong])
        } else {
            json!([strong, weak])
        };
        let mut state = sides(
            "ai-hook-grant-removal",
            json!({
                "hand": [HIT_JOB],
                "mana": 3,
                "field": [{ "def": AESTHETIST, "radiant": true, "position": "DEF" }],
            }),
            json!({ "field": field }),
        );
        let stealer = grant_to(&mut state, HUMAN, granted_lane, steal_grant());
        for cursor in 0..2 {
            let decision = decide(
                &state,
                AI,
                &mut AiOptions::new(create_rng("ai-hook-grant-removal", cursor)),
            )
            .expect("the AI acts");
            assert_eq!(
                played_target(&decision.action),
                Some(stealer.as_str()),
                "lane {granted_lane}, cursor {cursor}: {:?}",
                decision.action
            );
        }
    }
}

#[test]
fn r9457000_a_dangerous_variant_is_priced_for_its_controller_on_either_side() {
    let fielded = json!({ "field": [DANGEROUS_VARIANT] });
    for (place, p1, p2, controller) in [
        ("the seat's field", fielded.clone(), json!({}), AI),
        ("the enemy's field", json!({}), fielded, HUMAN),
        (
            "the seat's hand",
            json!({ "hand": [DANGEROUS_VARIANT] }),
            json!({}),
            AI,
        ),
    ] {
        let (prices, _) = priced(&sides("ai-hook-variant", p1, p2));
        let price = price_for(&prices, DANGEROUS_VARIANT, controller);
        assert!(price > 0.0, "{place}: {price}");
    }
}

#[test]
fn r9457000_the_ai_plays_dangerous_variant_first_on_an_empty_board() {
    const SEEDS: usize = 12;
    let first_plays = (0..SEEDS)
        .filter(|seed| {
            let seed = format!("ai-hook-variant-{seed}");
            let state = sides(
                &seed,
                json!({ "hand": [DANGEROUS_VARIANT, RIVAL], "mana": 2 }),
                json!({}),
            );
            let variant = state.players[AI].hand[0].id.clone();
            let decision =
                decide(&state, AI, &mut AiOptions::new(create_rng(&seed, 0))).expect("the AI acts");
            matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == variant)
        })
        .count();
    assert!(2 * first_plays > SEEDS, "{first_plays} of {SEEDS}");
}

/// Priced through the redacted view, as a decision prices it: the raw state would show the real deck.
#[test]
fn r9457000_a_deep_crawler_is_priced_alike_whatever_the_hidden_deck_holds() {
    let facing = |library: &[&str]| {
        let state = sides(
            "ai-hook-crawler",
            json!({ "field": [DEEP_CRAWLER] }),
            json!({ "library": library }),
        );
        price_for(&decision_prices_at(&state, AI).turn_hooks, DEEP_CRAWLER, AI)
    };
    let price = facing(&[VANILLA, GATLING_PEA, GRAVEDIGGER, HIT_JOB]);
    assert!(price > 0.0, "{price}");
    assert_eq!(
        facing(&[HIT_JOB, GRAVEDIGGER, GATLING_PEA, VANILLA]),
        price,
        "the deck's order"
    );
    assert_eq!(
        facing(&[SHREDDER_10, SHREDDER_10, MUTATE_SPELL, FED_FAUCI]),
        price,
        "the deck's cards"
    );
}

#[test]
fn r9457000_a_staying_card_s_answered_hook_never_prices_above_zero() {
    for (def_id, radiant) in [
        (ANGUISH_AMULET, false),
        (ANGUISH_AMULET, true),
        (MENCION_STRONGHOLD, true),
    ] {
        let state = sides(
            "ai-hook-stay",
            json!({
                "field": [RIVAL, RIVAL],
                "backrow": [{ "def": def_id, "radiant": radiant }],
            }),
            json!({ "field": [RIVAL] }),
        );
        let (prices, _) = priced(&state);
        let entry = prices
            .iter()
            .find(|entry| entry.def_id == def_id && entry.radiant == radiant)
            .unwrap_or_else(|| panic!("{def_id} is priced: {prices:?}"));
        assert!(entry.price <= 0.0, "{def_id}: {}", entry.price);
        assert!(entry.later.is_empty(), "{def_id}: {:?}", entry.later);
    }
}

#[test]
fn r9457000_answered_probes_stay_within_their_cap() {
    let state = sides(
        "ai-hook-asking",
        json!({
            "hand": [DANGEROUS_VARIANT, { "def": DANGEROUS_VARIANT, "radiant": true }],
            "field": [DEEP_CRAWLER, { "def": PLAGIARIZED_CRAWLER, "radiant": true }],
        }),
        json!({ "field": [DANGEROUS_VARIANT, DEEP_CRAWLER, PLAGIARIZED_CRAWLER] }),
    );
    let (prices, used) = priced(&state);
    assert!(
        price_of(&prices, PLAGIARIZED_CRAWLER, true) > 0.0,
        "three prompts are within AI_TURN_HOOK_PROBE_ANSWERS: {prices:?}"
    );
    assert!((1..=AI_TURN_HOOK_PROBE_NODES).contains(&used), "{used}");
    let decision =
        decide(&state, AI, &mut AiOptions::new(create_rng("ai-hook-asking", 0))).expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}
