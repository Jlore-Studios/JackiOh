//! R7322000: a face-down Trap of the AI's own priced by one staged reveal (`evaluate::trap_prices`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, budget_counter, close, register_cards};

const AERELRET: &str = "stinkyscape-174";
const GATINSIR: &str = "stinkyscape-022";
const UNLICENSED: &str = "core-085";
const LIFTOFF: &str = "stinkyscape-144";
const COUNTERSPELL: &str = "classic-017";
const COUNTER_SPELL_PLUS: &str = "vaingloriousplus-020";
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
            COUNTER_SPELL_PLUS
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

/// Unlicensed Experimentation and a (3) 2/2 in hand, three crystals and `field` 4/4s facing an empty board.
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

const AUCTIONEER: &str = "classic-038";
const CHEAP: &str = "stand-in (5) 2/2";

/// R7470000: a set Auctioneer beside `hand`, with the AI's turn log as `played` cards this turn left it.
fn auction_scene(seed: &str, backrow: Value, hand: Value, played: i32) -> GameState {
    let mut state = board(seed, json!({ "backrow": [backrow], "hand": hand }), json!({}));
    state.players[AI].turn_log.cards_played = played;
    state
}

#[test]
fn r7470000_a_set_auctioneer_prices_once_its_hand_reaches_its_count() {
    let reached = auction_scene("ai-trap-auction", json!(AUCTIONEER), vanillas(3), 0);
    // Its next refresh's crystals pay three Vanillas, never three (5)s.
    assert!(
        reached.players[AI].mana.max + 1 < 10,
        "{:?}",
        reached.players[AI].mana
    );
    let (prices, used) = priced(&reached);
    let price = price_of(&prices, AUCTIONEER);
    assert!(price > 0.0, "{prices:?}");
    assert!(used <= AI_TRAP_PROBE_NODES, "{used}");
    close(reveal_chance(&reached, set_card(&reached, AI, AUCTIONEER)), 1.0);
    let unpriced = scored(&reached, &AI_EVAL, Prices::NONE);
    close(
        scored(&reached, &AI_EVAL, &prices_of(prices)) - unpriced,
        AI_EVAL.trap_reveal * price,
    );
    for (seed, hand) in [
        ("ai-trap-auction-two", vanillas(2)),
        ("ai-trap-auction-dear", json!([CHEAP, CHEAP, CHEAP])),
    ] {
        let short = auction_scene(seed, json!(AUCTIONEER), hand, 0);
        let (prices, used) = priced(&short);
        assert_eq!(prices, vec![], "{seed}");
        assert!(used <= AI_TRAP_PROBE_NODES, "{seed}: {used}");
        assert_eq!(
            scored(&short, &AI_EVAL, &prices_of(prices)),
            scored(&short, &AI_EVAL, Prices::NONE),
            "{seed}"
        );
    }
}

#[test]
fn r7470000_the_radiant_face_reveals_on_its_second_play() {
    let radiant = json!({ "def": AUCTIONEER, "radiant": true });
    let two = auction_scene("ai-trap-auction-radiant", radiant.clone(), vanillas(2), 0);
    assert!(price_of(&priced(&two).0, AUCTIONEER) > 0.0);
    let one = auction_scene("ai-trap-auction-radiant-one", radiant, vanillas(1), 0);
    assert_eq!(priced(&one).0, vec![]);
}

#[test]
fn r7470000_a_hand_auctioneer_is_priced_as_it_would_be_set() {
    let hand = |cards: usize, mana: i32| {
        let mut held = vec![json!(AUCTIONEER)];
        held.extend(std::iter::repeat_n(json!(VANILLA), cards));
        board(
            "ai-trap-auction-hand",
            json!({ "hand": held, "mana": mana }),
            json!({}),
        )
    };
    let (prices, used) = priced(&hand(3, 3));
    assert!(price_of(&prices, AUCTIONEER) > 0.0, "{prices:?}");
    assert!(
        (2..=AI_TRAP_PROBE_NODES).contains(&used),
        "a set and its casts: {used}"
    );
    assert_eq!(priced(&hand(3, 2)), (vec![], 0), "it can't be set this turn");
    // Setting it is no play, so two Vanillas never reach its third.
    assert_eq!(priced(&hand(2, 3)).0, vec![]);
}

#[test]
fn r7470000_plays_made_this_turn_never_block_the_coming_turns_count() {
    let fresh = auction_scene("ai-trap-auction-played", json!(AUCTIONEER), vanillas(3), 0);
    let played = auction_scene("ai-trap-auction-played", json!(AUCTIONEER), vanillas(3), 4);
    let price = price_of(&priced(&fresh).0, AUCTIONEER);
    close(price_of(&priced(&played).0, AUCTIONEER), price);
}

#[test]
fn r7470000_own_plays_take_only_what_the_other_events_leave() {
    let state = board(
        "ai-trap-auction-budget",
        json!({
            "backrow": [AUCTIONEER, COUNTERSPELL, UNLICENSED],
            "hand": [UNLICENSED, VANILLA, VANILLA, VANILLA],
            "field": vanillas(2),
        }),
        json!({ "hand": vanillas(1) }),
    );
    let (prices, used) = priced(&state);
    assert!(used <= AI_TRAP_PROBE_NODES, "{used}");
    assert!(price_of(&prices, COUNTERSPELL) <= 0.0, "{prices:?}");
    assert!(price_of(&prices, UNLICENSED) > 0.0, "{prices:?}");
}
