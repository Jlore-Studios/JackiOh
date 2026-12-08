//! Issue #3575, fullsend 3's Starship Pieces, Equip and launches in the AI:
//!
//! - R3575400: the seat's own hand cards' Activates are priced at its root, as a card on the field is
//!   priced a turn later (`activation_prices`), so a play whose worth is the Activate it leaves reads it.
//! - R3575402: a shipyard's turn-start fuse (R3539004) is priced as its turn text (`turn_hook_prices`),
//!   outside the slumber share, since it fuses while the card sleeps.
//! - R3575404: a Dormant card's awakening Activate is priced, the launch among them (R1839002), and for
//!   that use alone the card need not be the instance left standing (R3539004).
//! - R4799003: a Dormant Starship whose one ability is the engine's launch counts it in full too.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, register_cards, unit};

/// Stinkyscape #100 AP Rounds: a Starship Piece that prints only keywords (Pierce).
const AP_ROUNDS: &str = "stinkyscape-100";
/// Core #16 Hit Job: "Destroy a Unit".
const HIT_JOB: &str = "core-016";

/// Stinkyscape #56 Cannon mk4: (3) 0/3, Starship Piece, "Activate: Deal 6 damage to an enemy Unit", enough to
/// destroy the Twisted Sorcerer (5/5); Cannon mk3 until issue #4783 took its damage to 4.
const CANNON: &str = "stinkyscape-056";
/// The mana that plays the Cannon and leaves none for the Vanilla beside it.
const CANNON_MANA: i32 = 3;
/// Stinkyscape+ #157 Phantom Shipyard: (4) 0/0, a shipyard Dormant until launched (R3539004).
const SHIPYARD: &str = "stinkyscapeplus-157";
const SORCERER: &str = "core-068";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

/// The AI's turn with the AI's side `p1` and the human's `p2`, each with `LIBRARY` added.
fn board(seed: &str, mut p1: Value, mut p2: Value) -> Scenario {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
}

fn activation_price_of(prices: &[ActivationPrice], def_id: &str, controller: PlayerId) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == controller)
        .map(|entry| entry.price)
}

#[test]
fn r3575400_an_own_hand_cards_activate_is_priced_and_the_enemys_hand_never() {
    let state = board(
        "ai-r3575400-hand",
        json!({ "hand": [CANNON, VANILLA], "mana": CANNON_MANA }),
        json!({ "hand": [CANNON], "field": [SORCERER] }),
    )
    .state()
    .clone();
    let sorcerer = unit_worth(&state, unit(&state, HUMAN, SORCERER), &AI_EVAL, Prices::NONE);
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let prices = activation_prices(&state, AI, &counter);
    let price = activation_price_of(&prices, CANNON, AI)
        .unwrap_or_else(|| panic!("the AI's hand Cannon is priced: {prices:?}"));
    assert!(
        price >= sorcerer,
        "its shot destroys the enemy's 5/5 a turn after it is played: {price} against {sorcerer}"
    );
    assert_eq!(
        activation_price_of(&prices, CANNON, HUMAN),
        None,
        "the enemy's hand is hidden and never probed"
    );
    assert!(
        counter.used() <= AI_ACTIVATION_PROBE_NODES + AI_HAND_ACTIVATION_PROBE_NODES,
        "within the two caps: {}",
        counter.used()
    );

    // The Cannon the AI plays reads the price the root gave it.
    let mut played = board(
        "ai-r3575400-hand",
        json!({ "hand": [CANNON, VANILLA], "mana": CANNON_MANA }),
        json!({ "hand": [CANNON], "field": [SORCERER] }),
    );
    played.play(CANNON, json!({ "zone": 1 }));
    let after = played.state().clone();
    let cannon = unit(&after, AI, CANNON);
    let priced = Prices {
        activations: prices,
        ..Prices::default()
    };
    let gained =
        unit_worth(&after, cannon, &AI_EVAL, &priced) - unit_worth(&after, cannon, &AI_EVAL, Prices::NONE);
    assert!(
        (gained - AI_EVAL.activation * price).abs() < 1e-9,
        "{gained} against {price}"
    );
}

#[test]
fn r3575400_a_hand_without_an_activate_spends_no_node() {
    let state = board(
        "ai-r3575400-none",
        json!({ "hand": [VANILLA], "field": [VANILLA] }),
        json!({ "field": [VANILLA] }),
    )
    .state()
    .clone();
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    assert_eq!(activation_prices(&state, AI, &counter), vec![]);
    assert_eq!(counter.used(), 0);
}

#[test]
fn r3575402_a_shipyards_turn_start_fuse_is_priced_in_hand_and_on_the_field() {
    let mut s = board(
        "ai-r3575402-yard",
        json!({ "hand": [SHIPYARD, VANILLA], "mana": 5 }),
        json!({ "hand": [VANILLA], "field": [VANILLA] }),
    );
    let in_hand = s.state().clone();
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let hand_prices = turn_hook_prices(&in_hand, AI, &counter);
    let hand_price = hand_prices
        .iter()
        .find(|entry| entry.def_id == SHIPYARD)
        .unwrap_or_else(|| panic!("the hand shipyard is priced: {hand_prices:?}"))
        .price;
    assert!(
        hand_price > 0.0,
        "a piece fused in is worth something: {hand_price}"
    );

    s.play(SHIPYARD, json!({ "zone": 1 }));
    let placed = s.state().clone();
    let yard = units_on_field_of(&placed, AI)
        .into_iter()
        .find(|card| card.def_id == SHIPYARD)
        .expect("the shipyard on the field")
        .clone();
    assert!(is_slumbering(&yard), "it lies Dormant until launched");
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let field_prices = turn_hook_prices(&placed, AI, &counter);
    assert!(
        field_prices
            .iter()
            .any(|entry| entry.def_id == SHIPYARD && entry.price > 0.0),
        "and on the field: {field_prices:?}"
    );
    let priced = Prices {
        turn_hooks: field_prices.clone(),
        ..Prices::default()
    };
    let price = field_prices
        .iter()
        .find(|entry| entry.def_id == SHIPYARD)
        .map(|entry| entry.price)
        .unwrap_or_default();
    let gained = evaluate_priced(&placed, AI, NextSwing::Enemy, &AI_EVAL, &priced)
        - evaluate_priced(&placed, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE);
    assert!(
        (gained - AI_EVAL.turn_hook * price).abs() < 1e-9,
        "outside the slumber share, the probe already read the hull at it: {gained} against {price}"
    );
    assert_eq!(
        evaluate_priced(&placed, AI, NextSwing::Enemy, &GREEDY_EVAL, &priced),
        evaluate(&placed, AI, NextSwing::Enemy, &GREEDY_EVAL),
        "the frozen baseline reads no price"
    );
}

#[test]
fn r3575404_a_dormant_shipyards_launch_is_priced_though_it_exiles_the_hull() {
    // Played, the shipyard lies Dormant with no piece, so its launch is refused; at the seat's next
    // turn start its yard has fused one in (R3539004) and the probe prices that launch.
    let mut s = board(
        "ai-r3575404-launch",
        json!({ "hand": [SHIPYARD, VANILLA], "mana": 5 }),
        json!({ "hand": [VANILLA], "field": [VANILLA] }),
    );
    s.play(SHIPYARD, json!({ "zone": 1 }));
    let placed = s.state().clone();
    let yard = units_on_field_of(&placed, AI)
        .into_iter()
        .find(|card| card.def_id == SHIPYARD)
        .expect("the shipyard on the field")
        .clone();
    assert!(
        acts_to_awaken(&placed, &yard),
        "it acts for its awakening alone (R1839002)"
    );
    assert!(
        !active_units_of(&placed, AI)
            .into_iter()
            .any(|unit| unit.id == yard.id),
        "and is no active unit, so R2564000's walk left it out (R1839000)"
    );
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let prices = activation_prices(&placed, AI, &counter);
    let price = activation_price_of(&prices, SHIPYARD, AI)
        .unwrap_or_else(|| panic!("the Dormant shipyard's launch is priced: {prices:?}"));
    assert!(
        price > 0.0,
        "the Starship it stands up is worth something: {price}"
    );
    let priced = Prices {
        activations: prices,
        ..Prices::default()
    };
    let gained = evaluate_priced(&placed, AI, NextSwing::Enemy, &AI_EVAL, &priced)
        - evaluate_priced(&placed, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE);
    assert!(
        (gained - AI_EVAL.activation * price).abs() < 1e-9,
        "the sleeper is worth `activation` of its launch, not the slumber share of that: the price was \
         read from the sleeping hull, so it already holds the wait: {gained} against {price}"
    );
}

#[test]
fn r4799003_a_launch_only_starships_launch_counts_in_full() {
    // The AI's AP Rounds dies to its own Hit Job and builds it a Dormant Starship whose one ability is
    // the engine's launch (R1852003), which it has only while it slumbers: its awake copy prices none.
    let mut s = board(
        "ai-r4799003-launch",
        json!({ "hand": [HIT_JOB, VANILLA], "field": [{ "def": AP_ROUNDS, "lane": 1 }], "mana": 10 }),
        json!({ "hand": [VANILLA], "field": [VANILLA] }),
    );
    let targets = pick::unit_at(&s, AI, 1);
    s.play(HIT_JOB, json!({ "targets": targets }));
    let placed = s.state().clone();
    let hull = dormant_starship_of(&placed, AI)
        .expect("the AP Rounds built the AI a Dormant Starship")
        .clone();
    assert!(acts_to_awaken(&placed, &hull), "it acts for its launch alone");
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let prices = activation_prices(&placed, AI, &counter);
    let price = activation_price_of(&prices, &hull.def_id, AI)
        .unwrap_or_else(|| panic!("the Dormant Starship's launch is priced: {prices:?}"));
    assert!(
        price > 0.0,
        "the Starship it launches is worth something: {price}"
    );
    let priced = Prices {
        activations: prices,
        ..Prices::default()
    };
    let gained = evaluate_priced(&placed, AI, NextSwing::Enemy, &AI_EVAL, &priced)
        - evaluate_priced(&placed, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE);
    assert!(
        (gained - AI_EVAL.activation * price).abs() < 1e-9,
        "the hull is worth `activation` of its launch, as a shipyard is, though its awake copy has no \
         launch to count inside the slumber share: {gained} against {price}"
    );
}

/// R5156000: the AI's shipyard on `state` that has fused a piece in, so its definition is no longer
/// `SHIPYARD`'s (R3539004).
fn fused_yard(state: &GameState) -> CardInstance {
    units_on_field_of(state, AI)
        .into_iter()
        .find(|card| is_dormant_starship(card) && card.def_id != SHIPYARD)
        .unwrap_or_else(|| panic!("the AI's shipyard fused a piece in"))
        .clone()
}

/// R5156000: the root's turn-hook and activation prices for `seat` on `state`.
fn root_prices(state: &GameState) -> Prices {
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let turn_hooks = turn_hook_prices(state, AI, &counter);
    let activations = activation_prices(state, AI, &counter);
    Prices {
        turn_hooks,
        activations,
        ..Prices::default()
    }
}

/// R5156000: what `prices` add to the AI's evaluation of `state`.
fn priced_gain(state: &GameState, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
        - evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE)
}

/// R5156000: the one entry of `entries` keyed by the AI's `def_id`, its price.
fn sole_price<T>(entries: &[T], def_id: &str, key: impl Fn(&T) -> (&str, PlayerId, f64)) -> f64 {
    let found: Vec<f64> = entries
        .iter()
        .map(&key)
        .filter(|(def, controller, _)| *def == def_id && *controller == AI)
        .map(|(_, _, price)| price)
        .collect();
    assert_eq!(found.len(), 1, "one entry for {def_id}");
    found[0]
}

#[test]
fn r5156000_a_played_shipyard_keeps_its_prices_once_a_piece_fuses_in() {
    let mut s = board(
        "ai-r5156000-played",
        json!({ "hand": [SHIPYARD, VANILLA], "mana": 5 }),
        json!({ "hand": [VANILLA], "field": [VANILLA] }),
    );
    s.play(SHIPYARD, json!({ "zone": 1 }));
    let placed = s.state().clone();
    let prices = root_prices(&placed);
    let fuse = sole_price(&prices.turn_hooks, SHIPYARD, |e| {
        (&e.def_id, e.controller, e.price)
    });
    let launch = sole_price(&prices.activations, SHIPYARD, |e| {
        (&e.def_id, e.controller, e.price)
    });
    assert!(fuse > 0.0 && launch > 0.0, "both priced: {fuse}, {launch}");

    // The reply's turn start, as `simulate_reply` plays it: the yard fuses a piece in and changes its name.
    s.end_turn().end_turn();
    let fused = s.state().clone();
    let yard = fused_yard(&fused);
    assert!(yard.def_id != SHIPYARD);
    let gained = priced_gain(&fused, &prices);
    assert!(
        (gained - (AI_EVAL.turn_hook * fuse + AI_EVAL.activation * launch)).abs() < 1e-9,
        "the fused yard ({}) reads the fuse and the launch its root probed: {gained} against {fuse} and {launch}",
        yard.def_id
    );
}

#[test]
fn r5156000_a_grown_shipyard_keeps_its_prices_after_one_more_fuse() {
    let mut s = board(
        "ai-r5156000-grown",
        json!({ "hand": [SHIPYARD, VANILLA], "mana": 5 }),
        json!({ "hand": [VANILLA], "field": [VANILLA] }),
    );
    s.play(SHIPYARD, json!({ "zone": 1 }));
    s.end_turn().end_turn();
    let grown = s.state().clone();
    let once = fused_yard(&grown);
    let prices = root_prices(&grown);
    let fuse = sole_price(&prices.turn_hooks, &once.def_id, |e| {
        (&e.def_id, e.controller, e.price)
    });
    let launch = sole_price(&prices.activations, &once.def_id, |e| {
        (&e.def_id, e.controller, e.price)
    });
    assert!(fuse != 0.0 && launch > 0.0, "both priced: {fuse}, {launch}");

    s.end_turn().end_turn();
    let again = s.state().clone();
    let twice = fused_yard(&again);
    assert!(twice.def_id != once.def_id, "a second piece fused in");
    // Read through its hull, the twice-fused yard reads what the same entries keyed by its new name give.
    let mut exact = prices.clone();
    for entry in &mut exact.turn_hooks {
        if entry.def_id == once.def_id {
            entry.def_id.clone_from(&twice.def_id);
        }
    }
    for entry in &mut exact.activations {
        if entry.def_id == once.def_id {
            entry.def_id.clone_from(&twice.def_id);
        }
    }
    let gained = priced_gain(&again, &prices);
    assert!(gained > 0.0, "it keeps its prices: {gained}");
    assert!(
        (gained - priced_gain(&again, &exact)).abs() < 1e-9,
        "{gained} against {}",
        priced_gain(&again, &exact)
    );
}

#[test]
fn r5156000_the_ai_plays_a_shipyard_on_a_quiet_turn() {
    // 4 mana, an empty enemy board, and beside the shipyard only a (2) 1/2. The AI's four Vanillas leave one
    // lane open, so each play is one first action and both reach the reply (`shortlist_lines`), where the
    // shipyard has fused a piece in: with its fuse and launch still read, it is the better use of the turn on
    // every seed. Without the hull's prices the 1/2 wins on some of them, so every seed is held.
    register_cards();
    let field: Vec<Value> = (1..=4)
        .map(|lane| json!({ "def": VANILLA, "lane": lane }))
        .collect();
    let s = scenario(json!({
        "seed": "ai-r5156000-decide",
        "active": AI,
        "turn": 9,
        "p1": { "hand": [SHIPYARD, "stand-in (2) 1/2"], "mana": 4, "library": LIBRARY, "field": field },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }));
    let yard = s.card(SHIPYARD).id.clone();
    for budget in [AI_GATE_BUDGET, AI_BUDGET] {
        for seed in [
            "r5156000-a",
            "r5156000-b",
            "r5156000-c",
            "r5156000-d",
            "r5156000-e",
            "r5156000-f",
        ] {
            let turn = play_ai_turn(s.state(), AI, &mut ai_options(seed, budget));
            assert!(
                turn.decisions.iter().any(|decision| matches!(&decision.action,
                    ActionBody::Play { instance_id, .. } if *instance_id == yard)),
                "the shipyard is not played at {budget:?} on {seed}: {:?}",
                turn.decisions
                    .iter()
                    .map(|decision| &decision.action)
                    .collect::<Vec<_>>()
            );
        }
    }
}
