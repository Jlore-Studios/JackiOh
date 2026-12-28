//! A unit's Death in the AI's evaluation (R2424000): at a decision's root the AI prices each Death it can
//! read, on either field and among its own hand's Units (placed first), as its controller's evaluation
//! after the sandbox's destroy less after its remove (R923003); `unit_worth` adds `AI_EVAL.death` of the
//! price and `kill_worth` takes all of it off a kill. The frozen baseline and a call not passed a decision's
//! prices read none.
//!
//! The cards: Trigor (Death summons a Trigor with this one's base stats +3/+3); Floodgates (Death destroys
//! all your Units); Training Dummy (Death adds a random Radiant Training Grounds card to your hand); Mr.
//! Vanilla, a (1) 4/4 with no text.
//!
//! R2566000: a Starship Piece's death fuses a copy of it into its owner's Dormant Starship, summoning one
//! first (R1852000), which counts as the unit it wakes as at `slumber_waiting_share` (R2380000), so a piece
//! with no Death of its own is priced too, after every Death. The cards: After Burner, a (2) 4/8 Starship
//! Piece whose one hook is a "When launched" only a Starship fires; S++ #27 Padding, a textless (0) 2/2
//! piece; Hit Job, "Destroy a Unit".
//!
//! R2687000: a backrow card's Death is priced the same way, after the units: each backrow card the AI can
//! read on either side (never a face-down enemy card, R185) and each Field Spell in its own hand (set
//! first), within the same budget; `material` adds `AI_EVAL.death` of the price outside the Brittle share,
//! a crumble being a destroy. The cards: Bauble Bubble, Comet Crash and Job Application (Field Spells, the
//! last a Quest whose Death resummons it at Stage 1); The Narcor Project, a Field Spell whose Death pays only
//! on a Brittle destroy (R1861001); Sheepish and My Pawn, two Traps.
//!
//! R4024000: a Death price is kept per controller, so each side's copy is probed and read on its own board:
//! a Floodgates beside the AI's units costs the AI, the enemy's alone on its board costs the enemy nothing.
//!
//! R5460000: a castable Spell in the AI's hand that would make its own cards Starship Pieces gets them
//! priced at the root, as pieces, by playing it once on the sandbox, last, on a budget of its own. The cards:
//! Kethspiracy, which gives every simple Human and Felinor card on your field, hand and deck Starship Piece
//! (Mr. Vanilla is a simple Human); Stockpile, a (1) Spell that grants nothing.
//!
//! R9740000: a card a line fuses into or makes Radiant after the root keeps its Death's price, a fusion the sum
//! of its ingredients'. The cards: Brother Lar, a (1) 1/1 whose Death summons a Brother Ping; Assault Carrier,
//! a (4) 7/8 whose Death summons Drone Escorts; Radiant Saintess, whose Death makes your other Units Radiant;
//! Ban Hammer, a (1) 1/1 Equip; Merge Conflict, "Fuse two friendly Units".

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{
    AI, HUMAN, act, budget_counter, card_by_id, decision_prices_at, edited, equipped, fused_into,
    register_cards, trace, unit,
};

const TRIGOR: &str = "traininggrounds-025";
const FLOODGATES: &str = "traininggrounds-030";
const TRAINING_DUMMY: &str = "traininggrounds-036";
const VANILLA: &str = "core-008";
const AFTER_BURNER: &str = "stinkyscape-090";
const HIT_JOB: &str = "core-016";
const BAUBLE_BUBBLE: &str = "classicplus-061";
const COMET_CRASH: &str = "stinkyscape-155";
const JOB_APPLICATION: &str = "stinkyscape-112";
const NARCOR_PROJECT: &str = "stinkyscape-039";
const SHEEPISH: &str = "core-041";
const MY_PAWN: &str = "core-096";
const KETHSPIRACY: &str = "felinorsvshumans-114";
const STOCKPILE: &str = "core-005";
/// The Death Permanent Underclassman (meditative-058) grants: "Add a random Book to your hand".
const BOOK_DEATH: &str = "meditative-058#bookDeath";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

fn board(seed: &str, hand: Value, field: Value, enemy: Value) -> GameState {
    register_cards();
    let library = json!([VANILLA, VANILLA, VANILLA, VANILLA]);
    scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "field": field, "library": library },
        "p2": { "hand": [VANILLA], "field": enemy, "library": library },
    }))
    .state()
    .clone()
}

fn priced(state: &GameState) -> (Vec<DeathPrice>, usize) {
    let counter = budget_counter();
    let prices = death_prices(state, AI, &counter);
    (prices, counter.used())
}

fn prices_of(deaths: Vec<DeathPrice>) -> Prices {
    Prices {
        deaths,
        ..Prices::default()
    }
}

fn price_of(prices: &[DeathPrice], def_id: &str) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{def_id}'s Death is priced: {prices:?}"))
}

fn price_for(prices: &[DeathPrice], def_id: &str, controller: PlayerId) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == controller)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{controller:?}'s {def_id} is priced: {prices:?}"))
}

fn priced_order(prices: &[DeathPrice]) -> Vec<(&str, PlayerId)> {
    prices
        .iter()
        .map(|entry| (entry.def_id.as_str(), entry.controller))
        .collect()
}

fn vanilla_three_three() -> f64 {
    3.0 * AI_EVAL.attack + 3.0 * AI_EVAL.health
}

#[test]
fn r2424000_a_trigor_on_the_ai_board_is_worth_more_than_a_vanilla_3_3() {
    let state = board("ai-death-trigor", json!([]), json!([TRIGOR]), json!([]));
    let trigor = unit(&state, AI, TRIGOR);
    let body = unit_worth(&state, trigor, &AI_EVAL, Prices::NONE);
    assert!(
        body > vanilla_three_three(),
        "unpriced, a Trigor is its 3/3 body and its Rush (issue #8566): {body}"
    );
    let (prices, _) = priced(&state);
    let price = price_of(&prices, TRIGOR);
    assert!(
        price > vanilla_three_three(),
        "its Death leaves a 6/6, more than a 3/3: {price}"
    );
    let worth = unit_worth(&state, trigor, &AI_EVAL, &prices_of(prices));
    assert!((worth - (body + AI_EVAL.death * price)).abs() < 1e-9, "{worth}");
    assert!(worth > vanilla_three_three(), "{worth}");
}

#[test]
fn r2424000_killing_an_enemy_trigor_is_worth_less_than_killing_a_vanilla_3_3() {
    let state = board("ai-death-kill", json!([]), json!([VANILLA]), json!([TRIGOR]));
    let trigor = unit(&state, HUMAN, TRIGOR);
    let unpriced_kill = kill_worth(&state, trigor, &AI_EVAL, Prices::NONE);
    assert!(
        (unpriced_kill - unit_worth(&state, trigor, &AI_EVAL, Prices::NONE)).abs() < 1e-9,
        "unpriced, killing a Trigor takes its body: {unpriced_kill}"
    );
    let unpriced_eval = evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL);
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, TRIGOR) > 0.0);
    let prices = prices_of(prices);
    let kill = kill_worth(&state, trigor, &AI_EVAL, &prices);
    let eval = evaluate_priced(&state, AI, NextSwing::Enemy, &AI_EVAL, &prices);
    assert!(
        kill < vanilla_three_three(),
        "the 6/6 it leaves its owner comes off the kill: {kill}"
    );
    assert!(
        eval < unpriced_eval,
        "an enemy Trigor counts for more against the AI: {eval} against {unpriced_eval}"
    );
}

#[test]
fn r2424000_a_death_that_harms_its_owner_prices_below_a_vanilla_body() {
    let state = board(
        "ai-death-floodgates",
        json!([]),
        json!([FLOODGATES, VANILLA, VANILLA]),
        json!([]),
    );
    let floodgates = unit(&state, AI, FLOODGATES);
    let body = unit_worth(&state, floodgates, &AI_EVAL, Prices::NONE);
    let (prices, _) = priced(&state);
    let price = price_of(&prices, FLOODGATES);
    assert!(price < 0.0, "its Death destroys its owner's two 4/4s: {price}");
    let worth = unit_worth(&state, floodgates, &AI_EVAL, &prices_of(prices));
    assert!(worth < body, "{worth} against its body's {body}");
}

#[test]
fn r2424000_a_training_dummy_is_priced_by_the_card_its_death_adds() {
    let state = board("ai-death-dummy", json!([]), json!([TRAINING_DUMMY]), json!([]));
    let (prices, _) = priced(&state);
    let price = price_of(&prices, TRAINING_DUMMY);
    assert!(price > 0.0, "a card in hand is worth something: {price}");
}

#[test]
fn r2424000_a_unit_in_the_ai_hand_is_priced_by_placing_it_first() {
    let state = board("ai-death-hand", json!([TRIGOR]), json!([VANILLA]), json!([]));
    let (prices, used) = priced(&state);
    assert!(price_of(&prices, TRIGOR) > vanilla_three_three(), "{prices:?}");
    assert!(
        (3..=AI_DEATH_PROBE_NODES).contains(&used),
        "a spawn, a destroy and a remove at least: {used}"
    );
}

#[test]
fn r2424000_a_full_unit_row_still_prices_a_hand_unit() {
    let state = board(
        "ai-death-full",
        json!([TRIGOR]),
        json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]),
        json!([]),
    );
    assert_eq!(active_units_of(&state, AI).len(), 5);
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, TRIGOR) > vanilla_three_three(), "{prices:?}");
}

#[test]
fn r2424000_a_board_without_a_death_prices_nothing_and_spends_no_node() {
    let state = board(
        "ai-death-none",
        json!([VANILLA]),
        json!([VANILLA]),
        json!([VANILLA]),
    );
    let (prices, used) = priced(&state);
    assert!(prices.is_empty(), "{prices:?}");
    assert_eq!(used, 0);
}

#[test]
fn r2424000_the_frozen_baseline_and_a_finished_decision_read_no_price() {
    assert_eq!(GREEDY_EVAL.death, 0.0);
    let state = board(
        "ai-death-decide",
        json!([VANILLA]),
        json!([TRIGOR]),
        json!([VANILLA]),
    );
    let trigor = unit(&state, AI, TRIGOR);
    let (prices, _) = priced(&state);
    let greedy = unit_worth(&state, trigor, &GREEDY_EVAL, Prices::NONE);
    let held = unit_worth(&state, trigor, &GREEDY_EVAL, &prices_of(prices));
    assert_eq!(held, greedy, "the frozen baseline reads no price");

    let before = unit_worth(&state, trigor, &AI_EVAL, Prices::NONE);
    assert!(
        before > vanilla_three_three(),
        "unpriced, a Trigor is its 3/3 body and its Rush (issue #8566): {before}"
    );
    decide(&state, AI, &mut AiOptions::new(create_rng("ai-death-decide", 0))).expect("the AI acts");
    assert_eq!(
        unit_worth(&state, trigor, &AI_EVAL, Prices::NONE),
        before,
        "a decision leaves no price behind"
    );
}

/// A stat override (§10.4 layer 1) makes the 4/8.
fn vanilla_four_eight() -> Value {
    json!({ "def": VANILLA, "statsOverride": { "attack": 4, "health": 8 } })
}

/// S++ #27 Padding: no launch text for R5678001 to price on top of the copy.
const PADDING: &str = "stinkyscapeplusplus-027";

#[test]
fn r2566000_a_starship_piece_with_no_death_is_priced_by_the_copy_it_fuses() {
    let state = board("ai-piece-own", json!([]), json!([PADDING]), json!([]));
    let piece = unit(&state, AI, PADDING);
    assert!(death_hook_of(&state, piece).is_none(), "Padding has no Death");
    assert!(is_starship_piece(&state, piece));
    let body = unit_worth(&state, piece, &AI_EVAL, Prices::NONE);
    // R3038000: the Starship its copy fuses into has the Starship tag's Flying and Ranged besides the copy's
    // 2/2, so it wakes as the piece with those two.
    let mut flier = state.clone();
    find_instance_mut(&mut flier, &piece.id)
        .expect("the piece")
        .granted_keywords
        .extend([Keyword::Flying, Keyword::Ranged]);
    let ship = unit_worth(
        &flier,
        find_instance(&flier, &piece.id).expect("the piece"),
        &AI_EVAL,
        Prices::NONE,
    );
    assert!(ship > body, "{ship} against {body}");
    let (prices, used) = priced(&state);
    let price = price_of(&prices, PADDING);
    assert!(
        (price - AI_EVAL.slumber_waiting_share * ship).abs() < 1e-9,
        "its death leaves a Dormant Starship holding its copy, at the slumber share: {price} against {ship}"
    );
    assert!(price > 0.0, "{price}");
    assert!(
        (2..=AI_DEATH_PROBE_NODES).contains(&used),
        "a destroy and a remove at least: {used}"
    );
    let worth = unit_worth(&state, piece, &AI_EVAL, &prices_of(prices));
    assert!((worth - (body + AI_EVAL.death * price)).abs() < 1e-9, "{worth}");
}

#[test]
fn r2566000_killing_an_enemy_piece_is_worth_less_than_killing_a_vanilla_of_its_stats() {
    let state = board(
        "ai-piece-kill",
        json!([]),
        json!([]),
        json!([AFTER_BURNER, vanilla_four_eight()]),
    );
    let piece = unit(&state, HUMAN, AFTER_BURNER);
    let vanilla = unit(&state, HUMAN, VANILLA);
    assert_eq!(
        unit_worth(&state, piece, &AI_EVAL, Prices::NONE),
        unit_worth(&state, vanilla, &AI_EVAL, Prices::NONE),
        "unpriced, the two 4/8s are worth the same"
    );
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, AFTER_BURNER) > 0.0, "{prices:?}");
    let prices = prices_of(prices);
    let (piece_kill, vanilla_kill) = (
        kill_worth(&state, piece, &AI_EVAL, &prices),
        kill_worth(&state, vanilla, &AI_EVAL, &prices),
    );
    assert!(
        piece_kill < vanilla_kill,
        "the copy it fuses into its owner's Starship comes off the kill: {piece_kill} against {vanilla_kill}"
    );
}

#[test]
fn r2566000_given_one_removal_the_ai_destroys_the_vanilla_and_not_the_piece() {
    register_cards();
    let library = json!([VANILLA, VANILLA, VANILLA, VANILLA]);
    for (at, enemy) in [
        ("piece-first", json!([AFTER_BURNER, vanilla_four_eight()])),
        ("vanilla-first", json!([vanilla_four_eight(), AFTER_BURNER])),
    ] {
        let seed = format!("ai-piece-removal-{at}");
        let state = scenario(json!({
            "seed": seed,
            "p1": { "hand": [HIT_JOB], "field": [], "library": library, "mana": 3 },
            "p2": { "hand": [VANILLA], "field": enemy, "library": library },
        }))
        .state()
        .clone();
        let vanilla = unit(&state, HUMAN, VANILLA).id.clone();
        let decision = decide(&state, AI, &mut AiOptions::new(create_rng(&seed, 0))).expect("the AI acts");
        assert!(
            matches!(
                &decision.action,
                ActionBody::Play { targets: Some(targets), .. }
                    if targets.first().cloned() == Some(Selection::Instance { instance_id: vanilla.clone() })
            ),
            "{at}: Hit Job takes the Vanilla, not the piece: {:?}",
            decision.action
        );
    }
}

#[test]
fn r2566000_every_death_is_probed_before_a_starship_piece() {
    let state = board(
        "ai-piece-order",
        json!([]),
        json!([AFTER_BURNER]),
        json!([TRIGOR]),
    );
    let (prices, _) = priced(&state);
    let order: Vec<&str> = prices.iter().map(|entry| entry.def_id.as_str()).collect();
    assert_eq!(
        order,
        [TRIGOR, AFTER_BURNER],
        "the enemy's Trigor first, though the AI's piece is listed ahead of it"
    );

    let (alone, nodes) = priced(&board("ai-piece-order", json!([]), json!([]), json!([TRIGOR])));
    assert_eq!(alone.len(), 1, "{alone:?}");
    let short = death_prices(&state, AI, &create_node_counter(nodes, None));
    let order: Vec<&str> = short.iter().map(|entry| entry.def_id.as_str()).collect();
    assert_eq!(
        order,
        [TRIGOR],
        "with only the Trigor's nodes, the Trigor is priced and the piece is not"
    );
    assert!(
        (price_of(&short, TRIGOR) - price_of(&prices, TRIGOR)).abs() < 1e-9,
        "the Trigor's price is the one it reads beside the piece"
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

fn backrow_card<'a>(state: &'a GameState, player: PlayerId, def_id: &str) -> &'a CardInstance {
    state.players[player]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == def_id)
        .expect("the card is in the backrow")
}

/// The card made Vanilla (§6.3).
fn vanilla_copy(state: &GameState, player: PlayerId, def_id: &str) -> GameState {
    let mut copy = state.clone();
    let card = copy.players[player]
        .backrow
        .iter_mut()
        .flatten()
        .find(|card| card.def_id == def_id)
        .expect("the card is in the backrow");
    card.vanilla = true;
    copy
}

fn grant_book_death(state: &mut GameState, player: PlayerId) {
    for card in state.players[player].backrow.iter_mut().flatten() {
        card.grants = Some(vec![Grant {
            grant: BOOK_DEATH.to_string(),
            radiant: false,
            params: Default::default(),
            on: None,
        }]);
    }
}

fn eval_with(state: &GameState, deaths: Vec<DeathPrice>) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, &prices_of(deaths))
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

#[test]
fn r2687000_a_readable_field_spell_death_counts_for_its_controller_on_either_backrow() {
    for (player, sign) in [(AI, 1.0), (HUMAN, -1.0)] {
        let setup = json!({ "backrow": [JOB_APPLICATION] });
        let state = if player == AI {
            sides("ai-death-backrow", setup, json!({}))
        } else {
            sides("ai-death-backrow", json!({}), setup)
        };
        let (prices, used) = priced(&state);
        let price = price_of(&prices, JOB_APPLICATION);
        assert!(
            price > 0.0,
            "{player:?}: its Death puts it back at Stage 1: {price}"
        );
        assert_eq!(used, 2, "{player:?}: a destroy and a remove");
        let vanilla = vanilla_copy(&state, player, JOB_APPLICATION);
        close(
            eval_with(&state, prices.clone()) - eval_with(&vanilla, prices.clone()),
            sign * AI_EVAL.death * price,
        );
        assert_eq!(
            eval_with(&vanilla, prices),
            evaluate(&vanilla, AI, NextSwing::Enemy, &AI_EVAL),
            "{player:?}: a Vanilla card has no Death to price"
        );
    }
}

#[test]
fn r2687000_a_brittle_field_spell_keeps_its_whole_death_price() {
    let state = sides(
        "ai-death-brittle",
        json!({ "backrow": [BAUBLE_BUBBLE, COMET_CRASH] }),
        json!({}),
    );
    for def_id in [BAUBLE_BUBBLE, COMET_CRASH] {
        assert_eq!(
            active_brittle_count(backrow_card(&state, AI, def_id)),
            Some(1),
            "{def_id}"
        );
    }
    let (prices, _) = priced(&state);
    let (bauble, comet) = (price_of(&prices, BAUBLE_BUBBLE), price_of(&prices, COMET_CRASH));
    assert!(bauble > 0.0 && comet > 0.0, "{prices:?}");
    close(
        eval_with(&state, prices) - evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL),
        AI_EVAL.death * (bauble + comet),
    );
}

#[test]
fn r2687000_a_hand_field_spell_is_priced_by_setting_it_in_the_backrow() {
    let held = sides(
        "ai-death-hand-spell",
        json!({ "hand": [BAUBLE_BUBBLE] }),
        json!({}),
    );
    let (prices, used) = priced(&held);
    let price = price_of(&prices, BAUBLE_BUBBLE);
    assert!(price > 0.0, "{prices:?}");
    assert_eq!(used, 3, "a spawn, a destroy and a remove");
    let set = sides(
        "ai-death-hand-spell",
        json!({ "backrow": [BAUBLE_BUBBLE] }),
        json!({}),
    );
    let (on_backrow, _) = priced(&set);
    close(price, price_of(&on_backrow, BAUBLE_BUBBLE));
}

#[test]
fn r2687000_destroying_an_enemy_field_spell_with_a_death_is_worth_more() {
    let state = sides(
        "ai-death-destroy",
        json!({}),
        json!({ "backrow": [BAUBLE_BUBBLE] }),
    );
    let (prices, _) = priced(&state);
    let price = price_of(&prices, BAUBLE_BUBBLE);
    let mut sandbox = state.clone();
    sandbox.sandbox = Some(true);
    for player in PLAYER_IDS {
        sandbox.players[player].auto_end_turn = Some(false);
    }
    let destroy = ActionBody::Sandbox {
        op: SandboxOp::Destroy {
            instance_id: backrow_card(&state, HUMAN, BAUBLE_BUBBLE).id.clone(),
        },
    };
    let after = simulate(&sandbox, AI, &destroy, &budget_counter(), Prices::NONE)
        .expect("a node")
        .expect("the destroy applies");
    let prices = prices_of(prices);
    let eval =
        |state: &GameState, prices: &Prices| evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices);
    let priced_change = eval(&after, &prices) - eval(&sandbox, &prices);
    let unpriced_change = eval(&after, Prices::NONE) - eval(&sandbox, Prices::NONE);
    close(priced_change - unpriced_change, AI_EVAL.death * price);
    assert!(
        priced_change > unpriced_change,
        "the Stockpiles it leaves its owner come off the destroy: {priced_change} against {unpriced_change}"
    );
}

#[test]
fn r2687000_an_enemy_face_down_card_is_never_probed() {
    let mut sheepish = sides("ai-death-face-down", json!({}), json!({ "backrow": [SHEEPISH] }));
    grant_book_death(&mut sheepish, HUMAN);
    let mut pawn = sheepish.clone();
    for card in pawn.players[HUMAN].backrow.iter_mut().flatten() {
        card.def_id = MY_PAWN.to_string();
    }
    assert_eq!(
        priced(&sheepish),
        (vec![], 0),
        "an enemy face-down card is never probed"
    );
    assert_eq!(priced(&pawn), (vec![], 0));
    assert_eq!(
        evaluate(&sheepish, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&pawn, AI, NextSwing::Enemy, &AI_EVAL),
        "which trap sits face-down is no fact the AI has"
    );
    let held = vec![DeathPrice {
        def_id: SHEEPISH.to_string(),
        radiant: false,
        grants: backrow_card(&sheepish, HUMAN, SHEEPISH)
            .grants
            .clone()
            .unwrap_or_default(),
        stats_override: None,
        controller: HUMAN,
        price: 10.0,
    }];
    assert_eq!(
        eval_with(&sheepish, held),
        evaluate(&sheepish, AI, NextSwing::Enemy, &AI_EVAL),
        "nor priced"
    );

    let mut own = sides("ai-death-face-down", json!({ "backrow": [SHEEPISH] }), json!({}));
    grant_book_death(&mut own, AI);
    let (prices, used) = priced(&own);
    assert!(used >= 2, "its own trap is one the AI reads: {used}");
    price_of(&prices, SHEEPISH);
}

#[test]
fn r2687000_the_narcor_project_is_probed_and_prices_nothing_outside_brittle() {
    let state = sides(
        "ai-death-narcor",
        json!({ "backrow": [NARCOR_PROJECT] }),
        json!({}),
    );
    let (prices, used) = priced(&state);
    assert_eq!(
        price_of(&prices, NARCOR_PROJECT),
        0.0,
        "a sandbox destroy is no Brittle crumble, so its Death pays nothing"
    );
    assert_eq!(used, 2, "a destroy and a remove");
}

#[test]
fn r2687000_backrow_deaths_follow_the_units_and_share_their_budget() {
    let state = sides(
        "ai-death-backrow-order",
        json!({
            "field": [TRIGOR, AFTER_BURNER],
            "backrow": [BAUBLE_BUBBLE],
            "hand": [BAUBLE_BUBBLE, COMET_CRASH],
        }),
        json!({ "field": [TRAINING_DUMMY], "backrow": [JOB_APPLICATION] }),
    );
    let (prices, used) = priced(&state);
    let order: Vec<&str> = prices.iter().map(|entry| entry.def_id.as_str()).collect();
    assert_eq!(
        order,
        [
            TRIGOR,
            TRAINING_DUMMY,
            BAUBLE_BUBBLE,
            JOB_APPLICATION,
            COMET_CRASH,
            AFTER_BURNER
        ],
        "the units, the backrow cards, the hand's Field Spells (the second Bauble Bubble priced once), \
         then the Starship Piece"
    );
    assert!(used <= AI_DEATH_PROBE_NODES, "{used}");

    let (_, nodes) = priced(&sides(
        "ai-death-backrow-order",
        json!({ "field": [TRIGOR] }),
        json!({ "field": [TRAINING_DUMMY] }),
    ));
    let short = death_prices(&state, AI, &create_node_counter(nodes, None));
    let order: Vec<&str> = short.iter().map(|entry| entry.def_id.as_str()).collect();
    assert_eq!(
        order,
        [TRIGOR, TRAINING_DUMMY],
        "with only the units' nodes, no backrow card is priced"
    );
}

#[test]
fn r4024000_a_floodgates_in_the_ai_hand_is_priced_on_the_ai_board_not_the_enemy_s() {
    let state = sides(
        "ai-death-mirror",
        json!({ "hand": [FLOODGATES], "field": [VANILLA, VANILLA] }),
        json!({ "field": [FLOODGATES] }),
    );
    let (prices, used) = priced(&state);
    assert_eq!(
        priced_order(&prices),
        [(FLOODGATES, HUMAN), (FLOODGATES, AI)],
        "the enemy's board, then the seat's hand"
    );
    assert_eq!(
        used, 5,
        "a destroy and a remove, then a spawn, a destroy and a remove"
    );
    let (own, enemy) = (
        price_for(&prices, FLOODGATES, AI),
        price_for(&prices, FLOODGATES, HUMAN),
    );
    assert!(own < 0.0, "its Death destroys the AI's two Vanillas: {own}");
    assert!(
        enemy > own,
        "the enemy's destroys nothing of its own: {enemy} against {own}"
    );
    let floodgates = unit(&state, HUMAN, FLOODGATES);
    close(
        unit_worth(&state, floodgates, &AI_EVAL, &prices_of(prices.clone()))
            - unit_worth(&state, floodgates, &AI_EVAL, Prices::NONE),
        AI_EVAL.death * enemy,
    );
}

#[test]
fn r4024000_each_side_s_floodgates_reads_the_price_of_its_own_board() {
    let state = sides(
        "ai-death-mirror",
        json!({ "field": [FLOODGATES, VANILLA, VANILLA] }),
        json!({ "field": [FLOODGATES] }),
    );
    let (prices, used) = priced(&state);
    assert_eq!(
        priced_order(&prices),
        [(FLOODGATES, AI), (FLOODGATES, HUMAN)],
        "the seat's copy first"
    );
    assert_eq!(used, 4, "a destroy and a remove each");
    let (own, enemy) = (
        price_for(&prices, FLOODGATES, AI),
        price_for(&prices, FLOODGATES, HUMAN),
    );
    assert!(own < enemy, "{own} against {enemy}");
    let held = prices_of(prices.clone());
    for player in [AI, HUMAN] {
        let floodgates = unit(&state, player, FLOODGATES);
        close(
            unit_worth(&state, floodgates, &AI_EVAL, &held)
                - unit_worth(&state, floodgates, &AI_EVAL, Prices::NONE),
            AI_EVAL.death * price_for(&prices, FLOODGATES, player),
        );
    }
    let enemy_only: Vec<DeathPrice> = prices
        .into_iter()
        .filter(|entry| entry.controller == HUMAN)
        .collect();
    let own_floodgates = unit(&state, AI, FLOODGATES);
    close(
        unit_worth(&state, own_floodgates, &AI_EVAL, &prices_of(enemy_only)),
        unit_worth(&state, own_floodgates, &AI_EVAL, Prices::NONE),
    );
}

#[test]
fn r2687000_decide_plays_comet_crash_and_bauble_bubble_when_nothing_else_is_worth_doing() {
    for (card, mana) in [(COMET_CRASH, 2), (BAUBLE_BUBBLE, 2)] {
        let seed = format!("ai-death-play-{card}");
        let state = sides(
            &seed,
            json!({ "hand": [card], "mana": mana }),
            json!({ "hand": [VANILLA] }),
        );
        let held = state.players[AI].hand[0].id.clone();
        for cursor in [0, 1] {
            let decision =
                decide(&state, AI, &mut AiOptions::new(create_rng(&seed, cursor))).expect("the AI acts");
            assert!(
                matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == held),
                "{card} at cursor {cursor}: {:?}",
                decision.action
            );
        }
    }
}

/// R3038003: the root of the removal test holds a Starship Piece, and the hand eval, which scores every
/// finalist (R4159000), keeps the vanilla kill above the piece kill in every determinization by R2566000's
/// margin.
#[test]
fn r3038003_given_one_removal_every_determinization_scores_the_vanilla_kill_above_the_piece_kill() {
    register_cards();
    let library = json!([VANILLA, VANILLA, VANILLA, VANILLA]);
    for (at, enemy) in [
        ("piece-first", json!([AFTER_BURNER, vanilla_four_eight()])),
        ("vanilla-first", json!([vanilla_four_eight(), AFTER_BURNER])),
    ] {
        let seed = format!("ai-piece-removal-{at}");
        let state = scenario(json!({
            "seed": seed,
            "p1": { "hand": [HIT_JOB], "field": [], "library": library, "mana": 3 },
            "p2": { "hand": [VANILLA], "field": enemy, "library": library },
        }))
        .state()
        .clone();
        let public = redact(&state, AI);
        let ground = det_ground(&public, AI);
        let probe = determinize_on(
            &public,
            AI,
            &mut Rng::new(AI_SEARCH.probe_seed, 0),
            DeterminizeOptions::default(),
            &ground,
        );
        let counter = create_node_counter(AI_BUDGET.nodes * 100, None);
        let prices = Prices {
            deaths: death_prices(&probe, AI, &counter),
            ..Prices::default()
        };
        let mut rng = create_rng(&seed, 0);
        let worlds: Vec<GameState> = (0..AI_BUDGET.determinizations)
            .map(|_| determinize_on(&public, AI, &mut rng, DeterminizeOptions::default(), &ground))
            .collect();
        let lines = beam_search(&worlds[0], AI, &counter, AI_BUDGET, &prices);
        let aimed_at = |target: &str| {
            let id = unit(&worlds[0], HUMAN, target).id.clone();
            lines
                .iter()
                .find(|line| {
                    matches!(&line.actions[0], ActionBody::Play { targets: Some(targets), .. }
                        if targets.first() == Some(&Selection::Instance { instance_id: id.clone() }))
                })
                .unwrap_or_else(|| panic!("{at}: a line destroys the {target}"))
        };
        let (piece, vanilla) = (aimed_at(AFTER_BURNER), aimed_at(VANILLA));
        for (k, world) in worlds.iter().enumerate() {
            let hidden = hidden_card_ids(world, AI);
            let score = |line: &Line| {
                replay_line(
                    world,
                    AI,
                    &line.actions,
                    &counter,
                    Some(&hidden),
                    &prices,
                    ReplayFill::OFF,
                )
                .map(|replay| replay.score)
                .expect("the counter has nodes left")
            };
            let (piece_kill, vanilla_kill) = (score(piece), score(vanilla));
            assert!(
                vanilla_kill > piece_kill,
                "{at}, determinization {k}: the vanilla kill {vanilla_kill} against the piece kill {piece_kill}"
            );
        }
    }
}

/// R5460000: Mr. Vanilla is a simple Human, a card Kethspiracy makes a Starship Piece (R5239009).
fn vanilla_is_simple() {
    register_cards();
    assert!(
        is_simple(VANILLA),
        "Mr. Vanilla is simple, so Kethspiracy reaches it"
    );
}

fn landed(state: &GameState, player: PlayerId) -> GameState {
    let id = unit(state, player, VANILLA).id.clone();
    let mut landed = state.clone();
    find_instance_mut(&mut landed, &id)
        .expect("the Vanilla")
        .granted_keywords
        .push(Keyword::StarshipPiece);
    landed
}

#[test]
fn r5460000_a_field_human_kethspiracy_would_make_a_piece_is_priced_as_one() {
    vanilla_is_simple();
    let state = sides(
        "ai-piece-grant-field",
        json!({ "hand": [KETHSPIRACY], "field": [VANILLA], "mana": 1 }),
        json!({ "hand": [VANILLA] }),
    );
    let vanilla = unit(&state, AI, VANILLA);
    assert!(!is_starship_piece(&state, vanilla), "no piece before the cast");
    let (prices, used) = priced(&state);
    let price = price_for(&prices, VANILLA, AI);
    assert!(price > 0.0, "the copy its death would fuse: {price}");
    assert!(
        used <= AI_DEATH_PROBE_NODES + AI_PIECE_GRANT_PROBE_NODES,
        "within the two budgets: {used}"
    );

    let landed = landed(&state, AI);
    let piece = unit(&landed, AI, VANILLA);
    assert!(is_starship_piece(&landed, piece), "a piece once the cast lands");
    close(
        unit_worth(&landed, piece, &AI_EVAL, &prices_of(prices.clone()))
            - unit_worth(&landed, piece, &AI_EVAL, Prices::NONE),
        AI_EVAL.death * price,
    );
    assert!(
        eval_with(&landed, prices.clone()) > eval_with(&landed, vec![]),
        "the landed board counts the piece's price"
    );
    close(eval_with(&state, prices), eval_with(&state, vec![]));
}

#[test]
fn r5460000_a_hand_human_is_priced_by_the_piece_it_would_be_once_spawned() {
    vanilla_is_simple();
    let state = sides(
        "ai-piece-grant-hand",
        json!({ "hand": [KETHSPIRACY, VANILLA], "mana": 1 }),
        json!({ "hand": [VANILLA] }),
    );
    let (prices, used) = priced(&state);
    let price = price_for(&prices, VANILLA, AI);
    assert!(price > 0.0, "the copy its death would fuse once played: {price}");
    assert!(
        (5..=AI_PIECE_GRANT_PROBE_NODES).contains(&used),
        "a play, a spawn, the play again, a destroy and a remove at least: {used}"
    );
}

#[test]
fn r5460000_a_board_with_no_castable_spell_that_makes_a_piece_gets_no_probe() {
    vanilla_is_simple();
    for (at, ai) in [
        (
            "no mana for the Spell",
            json!({ "hand": [KETHSPIRACY], "field": [VANILLA], "mana": 0 }),
        ),
        (
            "no card it could make a piece",
            json!({ "hand": [KETHSPIRACY], "mana": 1 }),
        ),
    ] {
        let state = sides("ai-piece-grant-none", ai, json!({ "hand": [VANILLA] }));
        let (prices, used) = priced(&state);
        assert!(prices.is_empty(), "{at}: {prices:?}");
        assert_eq!(used, 0, "{at}: no clone and no node");
    }

    let state = sides(
        "ai-piece-grant-stockpile",
        json!({ "hand": [STOCKPILE], "field": [VANILLA], "mana": 2 }),
        json!({ "hand": [VANILLA] }),
    );
    let (prices, used) = priced(&state);
    assert!(prices.is_empty(), "Stockpile makes no piece: {prices:?}");
    let held = state.players[AI].hand[0].id.clone();
    let play = legal_actions(&state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == held))
        .expect("Stockpile is castable");
    let mut sandbox = state.clone();
    sandbox.sandbox = Some(true);
    for player in PLAYER_IDS {
        sandbox.players[player].auto_end_turn = Some(false);
    }
    let counter = budget_counter();
    simulate(&sandbox, AI, &play, &counter, Prices::NONE)
        .expect("a node")
        .expect("Stockpile resolves");
    assert!(counter.used() > 0);
    assert_eq!(used, counter.used(), "Stockpile's one play and nothing more");
}

#[test]
fn r5460000_the_piece_grant_probes_come_after_every_death_and_never_take_their_nodes() {
    vanilla_is_simple();
    let state = sides(
        "ai-piece-grant-order",
        json!({ "hand": [KETHSPIRACY], "field": [VANILLA], "mana": 1 }),
        json!({ "field": [TRIGOR] }),
    );
    let (prices, _) = priced(&state);
    assert_eq!(
        priced_order(&prices),
        [(TRIGOR, HUMAN), (VANILLA, AI)],
        "the enemy's Trigor first, though the AI's Vanilla is listed ahead of it"
    );

    let (alone, nodes) = priced(&sides(
        "ai-piece-grant-order",
        json!({ "field": [VANILLA], "mana": 1 }),
        json!({ "field": [TRIGOR] }),
    ));
    assert_eq!(priced_order(&alone), [(TRIGOR, HUMAN)]);
    let short = death_prices(&state, AI, &create_node_counter(nodes, None));
    assert_eq!(
        priced_order(&short),
        [(TRIGOR, HUMAN)],
        "with only the Trigor's nodes, the Trigor is priced and the Vanilla is not"
    );
    let trigor = price_for(&prices, TRIGOR, HUMAN);
    close(price_for(&alone, TRIGOR, HUMAN), trigor);
    close(price_for(&short, TRIGOR, HUMAN), trigor);
}

#[test]
fn r5460000_the_hard_ai_casts_kethspiracy_with_two_humans_and_nothing_else_to_do() {
    vanilla_is_simple();
    let seed = "ai-piece-grant-cast";
    let state = sides(
        seed,
        json!({ "hand": [KETHSPIRACY], "field": [VANILLA, VANILLA], "mana": 1 }),
        json!({ "hand": [VANILLA] }),
    );
    let held = state.players[AI].hand[0].id.clone();
    for cursor in [0, 1] {
        let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng(seed, cursor)));
        assert!(
            turn.decisions.iter().any(|decision| matches!(
                &decision.action,
                ActionBody::Play { instance_id, .. } if *instance_id == held
            )),
            "cursor {cursor}: the AI casts Kethspiracy: {}",
            trace(&turn)
        );
    }
}

/// R5678001: a piece's Death price reads what its Starship's launch text gives (S++ #37, #38).
mod r5678001 {
    use super::*;

    const SPLICING_MATRIX: &str = "stinkyscapeplusplus-037";
    const CHANCEMAKER: &str = "stinkyscapeplusplus-038";
    const MAGIC_MODULE: &str = "stinkyscape-136";

    /// A piece that answers its launch but is not listed, S #136 Magic Module, runs no launch probe:
    /// the run's elite fights moved past their band when it did (`run_sim`'s tiers test).
    #[test]
    fn r5678001_an_unlisted_piece_is_priced_without_its_launch() {
        let used = |piece: &str| priced(&board("ai-launch-unlisted", json!([]), json!([piece]), json!([]))).1;
        assert_eq!(used(MAGIC_MODULE), used(PADDING));
    }

    #[test]
    fn r5678001_a_piece_that_answers_its_launch_is_priced_over_a_textless_piece_of_its_stats() {
        let matrix = price_of(
            &priced(&board(
                "ai-launch-matrix",
                json!([]),
                json!([SPLICING_MATRIX]),
                json!([]),
            ))
            .0,
            SPLICING_MATRIX,
        );
        let padding = price_of(
            &priced(&board("ai-launch-matrix", json!([]), json!([PADDING]), json!([]))).0,
            PADDING,
        );
        assert!(
            matrix > padding + 1.0,
            "the Matrix its launch summons is worth more than nothing: {matrix} against {padding}"
        );
    }

    #[test]
    fn r5678001_a_chancemaker_in_hand_is_priced_by_its_starships_buff() {
        let (prices, used) = priced(&board(
            "ai-launch-chancemaker",
            json!([CHANCEMAKER, PADDING]),
            json!([]),
            json!([]),
        ));
        let chancemaker = price_of(&prices, CHANCEMAKER);
        let padding = price_of(&prices, PADDING);
        assert!(
            chancemaker > padding + 1.0,
            "a d12's buff to its Starship: {chancemaker} against {padding}"
        );
        assert!(used <= AI_DEATH_PROBE_NODES, "{used}");
    }

    const AP_ROUNDS: &str = "stinkyscape-100";

    /// R5678001, R6216005: the Radiant face, a 4/4 whose launch summons two copies of its Starship, is
    /// priced at over twice the base face, a 2/2 whose launch summons one.
    #[test]
    fn r5678001_a_radiant_matrix_is_priced_over_twice_its_base_face() {
        let face = |card: Value| {
            price_of(
                &priced(&board(
                    "ai-launch-matrix-faces",
                    json!([]),
                    json!([card]),
                    json!([]),
                ))
                .0,
                SPLICING_MATRIX,
            )
        };
        let base = face(json!(SPLICING_MATRIX));
        let radiant = face(json!({ "def": SPLICING_MATRIX, "radiant": true }));
        assert!(
            radiant > 2.0 * base,
            "two copies of a 4/4's Starship against one of a 2/2's: {radiant} against {base}"
        );
    }

    /// The AI's AP Rounds dies to its own Hit Job, leaving it a Dormant Starship, with `piece` and a
    /// Vanilla in hand.
    fn beside_a_starship(seed: &str, piece: &str) -> GameState {
        register_cards();
        let library = json!([VANILLA, VANILLA, VANILLA, VANILLA]);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [HIT_JOB, piece, VANILLA],
                "field": [{ "def": AP_ROUNDS, "lane": 1 }],
                "library": library,
                "mana": 10,
            },
            "p2": { "hand": [VANILLA], "library": library },
        }));
        let targets = pick::unit_at(&s, AI, 1);
        s.play(HIT_JOB, json!({ "targets": targets }));
        let state = s.state().clone();
        assert!(
            dormant_starship_of(&state, AI).is_some(),
            "the AP Rounds built the AI a Dormant Starship"
        );
        state
    }

    /// R5678001, R6216005: a Matrix fused into a Starship that holds another piece launches a copy holding
    /// both, so what its launch adds over Padding's textless 2/2 is more there than on an empty board.
    #[test]
    fn r5678001_beside_a_dormant_starship_a_matrix_is_priced_by_a_copy_of_all_it_holds() {
        let empty = |piece: &str| {
            let state = board(
                "ai-launch-matrix-ship",
                json!([piece, VANILLA]),
                json!([]),
                json!([]),
            );
            price_of(&priced(&state).0, piece)
        };
        let beside = |piece: &str| {
            price_of(
                &priced(&beside_a_starship("ai-launch-matrix-ship", piece)).0,
                piece,
            )
        };
        let alone = empty(SPLICING_MATRIX) - empty(PADDING);
        let shipped = beside(SPLICING_MATRIX) - beside(PADDING);
        assert!(
            shipped > alone,
            "the copy holds the AP Rounds too: {shipped} beside the Starship against {alone} alone"
        );
    }
}

const LAR: &str = "classicplus-076";
const CARRIER: &str = "infiniteassault-010";
const SAINTESS: &str = "core-081";
const BAN_HAMMER: &str = "felinorsvshumans-011";
const MERGE_CONFLICT: &str = "infiniteassault-085";

/// The AI's turn with `mana`, `hand` and `field`, facing `enemy`.
fn turn_board(mana: i32, hand: Value, field: Value, enemy: Value) -> GameState {
    sides(
        "ai-death-changed",
        json!({ "mana": mana, "hand": hand, "field": field }),
        json!({ "hand": [VANILLA], "field": enemy }),
    )
}

fn worth(state: &GameState, id: &str, prices: &Prices) -> f64 {
    unit_worth(state, card_by_id(state, id).expect("the unit"), &AI_EVAL, prices)
}

/// What `prices`' Deaths add to unit `id` on `state`, before `AI_EVAL.death`.
fn death_read(state: &GameState, id: &str, prices: &Prices) -> f64 {
    let bare = Prices {
        deaths: Vec::new(),
        ..prices.clone()
    };
    (worth(state, id, prices) - worth(state, id, &bare)) / AI_EVAL.death
}

/// `state` after the AI casts its Merge Conflict on its first two Units, and the Unit they became.
fn merged(state: &GameState) -> (GameState, String) {
    let play = legal_actions(state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { targets: Some(chosen), .. } if chosen.len() == 2))
        .expect("Merge Conflict on two Units");
    let after = act(state, AI, &play);
    let units = active_units_of(&after, AI);
    assert_eq!(units.len(), 1, "two Units became one");
    let id = units[0].id.clone();
    (after, id)
}

#[test]
fn r9740000_an_equipped_unit_keeps_its_death_price() {
    let state = turn_board(2, json!([BAN_HAMMER, BAN_HAMMER]), json!([LAR]), json!([]));
    let lar = unit(&state, AI, LAR).id.clone();
    let prices = decision_prices_at(&state, AI);
    let price = price_for(&prices.deaths, LAR, AI);
    assert!(price > 0.0, "{price}");
    let once = equipped(&state, AI, BAN_HAMMER);
    let twice = equipped(&once, AI, BAN_HAMMER);
    for after in [&once, &twice] {
        assert_ne!(card_by_id(after, &lar).expect("Lar").def_id, LAR);
        close(death_read(after, &lar, &prices), price);
        assert!(worth(after, &lar, &prices) > worth(&state, &lar, &prices));
    }
}

#[test]
fn r9740000_two_fused_deaths_count_both() {
    for other in [CARRIER, LAR] {
        let state = turn_board(2, json!([MERGE_CONFLICT]), json!([LAR, other]), json!([]));
        let prices = decision_prices_at(&state, AI);
        let (after, id) = merged(&state);
        close(
            death_read(&after, &id, &prices),
            price_for(&prices.deaths, LAR, AI) + price_for(&prices.deaths, other, AI),
        );
    }
}

#[test]
fn r9740000_a_unit_made_radiant_is_never_worth_less() {
    let state = turn_board(3, json!([HIT_JOB]), json!([LAR, CARRIER, SAINTESS]), json!([]));
    let id_of = |def_id: &str| unit(&state, AI, def_id).id.clone();
    let prices = decision_prices_at(&state, AI);
    // The Saintess's own Death makes the others Radiant.
    let saintess = id_of(SAINTESS);
    let kill = legal_actions(&state, AI)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Play { targets: Some(chosen), .. }
                if serde_json::to_string(chosen).expect("targets").contains(&format!("\"{saintess}\"")))
        })
        .expect("Hit Job on the Saintess");
    let after = act(&state, AI, &kill);
    for def_id in [LAR, CARRIER] {
        let id = id_of(def_id);
        assert!(card_by_id(&after, &id).expect("the unit").radiant, "{def_id}");
        close(
            death_read(&after, &id, &prices),
            price_for(&prices.deaths, def_id, AI),
        );
        assert!(
            worth(&after, &id, &prices) > worth(&state, &id, &prices),
            "{def_id}"
        );
    }
    let upgraded = edited(&state, &saintess, |card| card.radiant = true);
    assert!(worth(&upgraded, &saintess, &prices) > worth(&state, &saintess, &prices));
    // Fused and then made Radiant, a card reads the same sum.
    let both = turn_board(2, json!([MERGE_CONFLICT]), json!([LAR, CARRIER]), json!([]));
    let prices = decision_prices_at(&both, AI);
    let (fused, id) = merged(&both);
    let radiant = edited(&fused, &id, |card| card.radiant = true);
    close(
        death_read(&radiant, &id, &prices),
        death_read(&fused, &id, &prices),
    );
    assert!(death_read(&radiant, &id, &prices) > 0.0);
}

#[test]
fn r9740000_a_vanilla_or_stolen_changed_card_reads_nothing() {
    // The enemy's own Lar puts a price under its controller, which a stolen changed card reads none of.
    let state = turn_board(1, json!([BAN_HAMMER]), json!([LAR]), json!([LAR]));
    let lar = unit(&state, AI, LAR).id.clone();
    let prices = decision_prices_at(&state, AI);
    assert!(price_for(&prices.deaths, LAR, HUMAN) > 0.0);
    let fused = equipped(&state, AI, BAN_HAMMER);
    let radiant = edited(&state, &lar, |card| card.radiant = true);
    for changed in [fused, radiant] {
        assert!(death_read(&changed, &lar, &prices) > 0.0);
        let vanilla = edited(&changed, &lar, |card| card.vanilla = true);
        assert_eq!(death_read(&vanilla, &lar, &prices), 0.0);
        let stolen = edited(&changed, &lar, |card| card.controller = HUMAN);
        assert_eq!(death_read(&stolen, &lar, &prices), 0.0);
    }
}

#[test]
fn r9740000_an_unchanged_radiant_card_without_an_entry_reads_nothing() {
    let radiant_lar = json!({ "def": LAR, "radiant": true });
    let state = turn_board(1, json!([]), json!([radiant_lar, LAR]), json!([]));
    let id = active_units_of(&state, AI)
        .into_iter()
        .find(|card| card.radiant)
        .expect("the Radiant Lar")
        .id
        .clone();
    let mut prices = decision_prices_at(&state, AI);
    assert!(death_read(&state, &id, &prices) > 0.0);
    // As if its probe had ended in a prompt or found no node left; its base twin keeps an entry.
    prices.deaths.retain(|entry| !entry.radiant);
    assert!(price_for(&prices.deaths, LAR, AI) > 0.0);
    assert_eq!(death_read(&state, &id, &prices), 0.0);
}

#[test]
fn r9740000_a_piece_fused_into_a_non_piece_adds_no_piece_price() {
    let state = turn_board(1, json!([]), json!([LAR, AFTER_BURNER]), json!([]));
    let (lar, burner) = (
        unit(&state, AI, LAR).id.clone(),
        unit(&state, AI, AFTER_BURNER).id.clone(),
    );
    let prices = decision_prices_at(&state, AI);
    let piece = price_for(&prices.deaths, AFTER_BURNER, AI);
    let death = price_for(&prices.deaths, LAR, AI);
    assert!(piece > 0.0, "{piece}");
    let into_lar = fused_into(&state, &lar, &burner);
    close(death_read(&into_lar, &lar, &prices), death);
    // The piece itself, fused into, stays one: its copy and the Lar's Death both count.
    let into_piece = fused_into(&state, &burner, &lar);
    close(death_read(&into_piece, &burner, &prices), piece + death);
}

/// Trigor's stat override is matched as the root held it, since the Fuse folds it into the face.
#[test]
fn r9740000_a_fused_card_matches_the_stat_override_it_had() {
    let grown = json!({ "def": TRIGOR, "statsOverride": { "attack": 6, "health": 6 } });
    let state = turn_board(1, json!([BAN_HAMMER]), json!([grown]), json!([]));
    let id = unit(&state, AI, TRIGOR).id.clone();
    let prices = decision_prices_at(&state, AI);
    let price = price_for(&prices.deaths, TRIGOR, AI);
    let after = equipped(&state, AI, BAN_HAMMER);
    assert_eq!(card_by_id(&after, &id).expect("Trigor").stats_override, None);
    close(death_read(&after, &id, &prices), price);
}
