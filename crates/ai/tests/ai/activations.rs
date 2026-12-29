//! A unit's Activate in the AI's evaluation (R2564000): the decision's root tries each visible unit's
//! Activate at the start of its controller's next turn (`activation_prices`), and `unit_worth` adds
//! `AI_EVAL.activation` of the best use's price, for either side's units. A face-down or hand card is never
//! probed, so hidden cards change no decision (R185); the frozen baseline and a call not passed a decision's
//! prices read none. R3575400 has since priced the seat's own hand cards, so the boards here keep no
//! Activate in the AI's hand unless they mean to price one (`crates/ai/tests/ai/starship_equip.rs` is its
//! file). R2603000 prices a face-up backrow card's Activate, a Field Spell's, the same way.
//!
//! The Cannons are Starship Pieces: when one dies, a copy of it fuses into its owner's Dormant Starship
//! (R1852000), which can fire it again. A board whose Cannon must destroy a Twisted Sorcerer (5/5) holds a
//! Cannon mk4, whose 6 damage does. So the removal below is a transform, which is no death. The tribute is
//! made beside a Voidwalker, whose aura exiles the tributed card; a tributed Cannon has still died, so it
//! fuses all the same (R4207000), into a Dormant Starship the probes never try, and the AI keeps the Cannon
//! for its Activate (at `AI_EVAL.activation` 0 it gives the Cannon up).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{
    AI, HUMAN, TWO_GUNS, act, budget_counter, install_two_guns, on_field, register_cards, row, unit,
};

const CANNON: &str = "stinkyscape-052";
const CANNON_V4: &str = "stinkyscape-056";
const GREASER: &str = "meditative-100";
const POLYMORPH: &str = "meditative-024";
const THE_ROCK: &str = "core-066";
const POSTDOC: &str = "core-061";
const SORCERER: &str = "core-068";
const VOIDWALKER: &str = "classic-050";
const MENACE: &str = "core-019";
const VANILLA: &str = "core-008";
const SHEEPISH: &str = "core-041";
const MY_PAWN: &str = "core-096";
const PUNISH: &str = "classic-020";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

fn board(seed: &str, mut p1: Value, mut p2: Value) -> GameState {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn priced(state: &GameState) -> (Vec<ActivationPrice>, usize) {
    let counter = budget_counter();
    let prices = activation_prices(state, AI, &counter);
    (prices, counter.used())
}

fn prices_of(activations: Vec<ActivationPrice>) -> Prices {
    Prices {
        activations,
        ..Prices::default()
    }
}

fn price_of(prices: &[ActivationPrice], def_id: &str, controller: PlayerId) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == controller)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{controller}'s {def_id}'s Activate is priced: {prices:?}"))
}

/// A Mr. Vanilla cut to 3/3. Cannon mk4 is a 0/3: unpriced it is the smaller kill (3 against 6.6), with its
/// shot, which destroys the 5/5, the bigger one, which the printed 4/4's 8.8 could outweigh.
fn smaller_vanilla() -> Value {
    json!({ "def": VANILLA, "statsOverride": { "attack": 3, "health": 3 } })
}

fn cannon_against_vanilla(seed: &str, hand: Value, backrow: Value) -> GameState {
    board(
        seed,
        json!({ "hand": hand, "field": [SORCERER] }),
        json!({ "hand": [VANILLA], "field": [CANNON_V4, smaller_vanilla()], "backrow": backrow }),
    )
}

/// The Postdoc as a 1/2, a vanilla on the field (its Cry fires only as it is played), so the printed 2/4
/// (6.4) is not the plain loss the AI tributes first beside a Cannon's body and shot.
fn lesser_postdoc() -> Value {
    json!({ "def": POSTDOC, "statsOverride": { "attack": 1, "health": 2 } })
}

fn sorcerer_resting(mut state: GameState) -> GameState {
    let sorcerer = unit(&state, AI, SORCERER).id.clone();
    let turn = state.turn;
    find_instance_mut(&mut state, &sorcerer)
        .expect("the Sorcerer is on the field")
        .summoned_turn = Some(turn);
    state
}

#[test]
fn r2564000_an_own_cannon_is_priced_by_the_unit_its_shot_destroys() {
    let state = board(
        "ai-activation-own",
        json!({ "field": [CANNON_V4] }),
        json!({ "field": [SORCERER] }),
    );
    let cannon = unit(&state, AI, CANNON_V4);
    let sorcerer = unit_worth(&state, unit(&state, HUMAN, SORCERER), &AI_EVAL, Prices::NONE);
    let body = unit_worth(&state, cannon, &AI_EVAL, Prices::NONE);
    let (prices, used) = priced(&state);
    let price = price_of(&prices, CANNON_V4, AI);
    assert!(
        price >= sorcerer,
        "its shot destroys the enemy's 5/5: {price} against {sorcerer}"
    );
    assert!(
        (3..=AI_ACTIVATION_PROBE_NODES).contains(&used),
        "two turn ends and a use at least: {used}"
    );
    let worth = unit_worth(&state, cannon, &AI_EVAL, &prices_of(prices));
    assert!(
        (worth - (body + AI_EVAL.activation * price)).abs() < 1e-9,
        "{worth} against {body} and {price}"
    );
}

#[test]
fn r2564000_an_enemy_cannon_is_worth_more_to_destroy_than_a_bigger_vanilla() {
    let state = cannon_against_vanilla("ai-activation-enemy", json!([]), json!([]));
    let (cannon, vanilla) = (unit(&state, HUMAN, CANNON_V4), unit(&state, HUMAN, VANILLA));
    let (unpriced_cannon, unpriced_vanilla) = (
        kill_worth(&state, cannon, &AI_EVAL, Prices::NONE),
        kill_worth(&state, vanilla, &AI_EVAL, Prices::NONE),
    );
    assert!(
        unpriced_cannon < unpriced_vanilla,
        "unpriced, the 0/3 is the smaller kill: {unpriced_cannon} against {unpriced_vanilla}"
    );
    let unpriced_eval = evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL);
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, CANNON_V4, HUMAN) > 0.0);
    let prices = prices_of(prices);
    let cannon_kill = kill_worth(&state, cannon, &AI_EVAL, &prices);
    let vanilla_kill = kill_worth(&state, vanilla, &AI_EVAL, &prices);
    let eval = evaluate_priced(&state, AI, NextSwing::Enemy, &AI_EVAL, &prices);
    assert!(
        cannon_kill > vanilla_kill,
        "the shot it fires each turn counts: {cannon_kill} against {vanilla_kill}"
    );
    assert!(
        eval < unpriced_eval,
        "an enemy Cannon counts for more against the AI: {eval} against {unpriced_eval}"
    );
}

#[test]
fn r2564000_r3575400_a_board_and_hand_without_an_activate_price_nothing_and_spend_no_node() {
    let state = board(
        "ai-activation-none",
        json!({ "hand": [VANILLA], "field": [VANILLA] }),
        json!({ "field": [VANILLA] }),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r2564000_given_one_removal_the_ai_removes_the_enemy_cannon() {
    let state = sorcerer_resting(cannon_against_vanilla(
        "ai-activation-removal",
        json!([POLYMORPH]),
        json!([]),
    ));
    let cannon = unit(&state, HUMAN, CANNON_V4).id.clone();
    let polymorph = state.players[AI].hand[0].id.clone();
    let turn = play_ai_turn(
        &state,
        AI,
        &mut AiOptions::new(create_rng("ai-activation-removal", 0)),
    );
    let targets = turn.actions.iter().find_map(|action| match &action.body {
        ActionBody::Play {
            instance_id, targets, ..
        } if *instance_id == polymorph => Some(targets.clone()),
        _ => None,
    });
    assert_eq!(
        targets,
        Some(Some(vec![Selection::Instance { instance_id: cannon }])),
        "{:?}",
        turn.actions
    );
}

#[test]
fn r2564000_the_ai_tributes_its_vanilla_before_its_cannon() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-activation-tribute",
        "p1": {
            "hand": [THE_ROCK],
            "field": [CANNON_V4, lesser_postdoc(), { "def": MENACE, "position": "DEF" }],
            "library": LIBRARY,
        },
        "p2": { "hand": [VANILLA], "field": [SORCERER, VOIDWALKER], "library": LIBRARY },
    }));
    let target = s.unit_at(HUMAN, 1).id.clone();
    s.activate(
        CANNON_V4,
        json!({ "ability": "cannon", "targets": pick::id(&target) }),
    );
    let state = s.state().clone();
    assert_eq!(
        active_units_of(&state, HUMAN).len(),
        1,
        "the use is spent on the Sorcerer and the Voidwalker is left"
    );
    let postdoc = unit(&state, AI, POSTDOC).id.clone();
    let rock = state.players[AI].hand[0].id.clone();
    let turn = play_ai_turn(
        &state,
        AI,
        &mut AiOptions::new(create_rng("ai-activation-tribute", 0)),
    );
    let tributes = turn.actions.iter().find_map(|action| match &action.body {
        ActionBody::Play {
            instance_id,
            tributes,
            ..
        } if *instance_id == rock => Some(tributes.clone()),
        _ => None,
    });
    assert_eq!(tributes, Some(Some(vec![postdoc])), "{:?}", turn.actions);
    assert!(on_field(&turn.state, AI, CANNON_V4), "the Cannon stays");
}

#[test]
fn r2564000_a_face_down_card_is_never_probed_and_hidden_cards_change_no_decision() {
    let hidden = board(
        "ai-activation-hidden",
        json!({ "field": [SORCERER] }),
        json!({ "hand": [CANNON], "backrow": [SHEEPISH], "field": [VANILLA] }),
    );
    assert_eq!(
        priced(&hidden),
        (vec![], 0),
        "a Cannon in the enemy's hand and its face-down Trap are never probed"
    );

    let a = sorcerer_resting(cannon_against_vanilla(
        "ai-activation-r185",
        json!([POLYMORPH]),
        json!([SHEEPISH]),
    ));
    let mut b = a.clone();
    b.players[HUMAN].hand[0].def_id = CANNON.to_string();
    let trap = b.players[HUMAN]
        .backrow
        .iter_mut()
        .flatten()
        .next()
        .expect("the enemy's Trap is set");
    trap.def_id = MY_PAWN.to_string();
    let decide_on = |state: &GameState| {
        decide(
            state,
            AI,
            &mut AiOptions::new(create_rng("ai-activation-r185", 0)),
        )
        .expect("the AI acts")
    };
    let (on_a, on_b) = (decide_on(&a), decide_on(&b));
    assert_eq!(on_a.action, on_b.action);
    assert_eq!(on_a.line, on_b.line);
}

#[test]
fn r2564000_the_probes_stay_within_their_cap_and_the_decision_within_its_budget() {
    let state = board(
        "ai-activation-budget",
        json!({ "field": [CANNON, { "def": CANNON, "radiant": true }] }),
        json!({ "field": [CANNON, { "def": CANNON, "radiant": true }, SORCERER] }),
    );
    let (_, used) = priced(&state);
    assert!((2..=AI_ACTIVATION_PROBE_NODES).contains(&used), "{used}");
    let decision = decide(
        &state,
        AI,
        &mut AiOptions::new(create_rng("ai-activation-budget", 0)),
    )
    .expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}

#[test]
fn r2564000_the_frozen_baseline_and_a_finished_decision_read_no_price() {
    assert_eq!(GREEDY_EVAL.activation, 0.0);
    let state = board(
        "ai-activation-decide",
        json!({ "hand": [VANILLA], "field": [CANNON_V4] }),
        json!({ "field": [SORCERER] }),
    );
    let cannon = unit(&state, AI, CANNON_V4);
    let (prices, _) = priced(&state);
    assert!(price_of(&prices, CANNON_V4, AI) > 0.0);
    let prices = prices_of(prices);
    let greedy = unit_worth(&state, cannon, &GREEDY_EVAL, Prices::NONE);
    let held = unit_worth(&state, cannon, &GREEDY_EVAL, &prices);
    assert_eq!(held, greedy, "the frozen baseline reads no price");

    let before = unit_worth(&state, cannon, &AI_EVAL, Prices::NONE);
    assert!(
        unit_worth(&state, cannon, &AI_EVAL, &prices) > before,
        "passed the prices, a Cannon counts its Activate over its unpriced {before}"
    );
    decide(
        &state,
        AI,
        &mut AiOptions::new(create_rng("ai-activation-decide", 0)),
    )
    .expect("the AI acts");
    assert_eq!(
        unit_worth(&state, cannon, &AI_EVAL, Prices::NONE),
        before,
        "a decision leaves no price behind"
    );
}

#[test]
fn r2603000_an_own_power_to_punish_raises_the_evaluation_by_its_price() {
    let state = board(
        "ai-activation-field-spell-own",
        json!({ "backrow": [PUNISH] }),
        json!({ "hand": [VANILLA], "field": [SORCERER] }),
    );
    let unpriced = evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL);
    let (prices, used) = priced(&state);
    let price = price_of(&prices, PUNISH, AI);
    assert!(price > 0.0, "a use punishes the enemy: {price}");
    assert!(
        (3..=AI_ACTIVATION_PROBE_NODES).contains(&used),
        "two turn ends and a use at least: {used}"
    );
    let prices = prices_of(prices);
    let eval = evaluate_priced(&state, AI, NextSwing::Enemy, &AI_EVAL, &prices);
    assert!(
        (eval - (unpriced + AI_EVAL.activation * price)).abs() < 1e-9,
        "{eval} against {unpriced} and {price}"
    );
    assert_eq!(
        evaluate_priced(&state, AI, NextSwing::Enemy, &GREEDY_EVAL, &prices),
        evaluate(&state, AI, NextSwing::Enemy, &GREEDY_EVAL),
        "the frozen baseline reads no price"
    );
}

#[test]
fn r2603000_an_enemy_power_to_punish_lowers_the_evaluation_by_its_price() {
    let state = board(
        "ai-activation-field-spell-enemy",
        json!({ "hand": [VANILLA], "field": [SORCERER] }),
        json!({ "backrow": [PUNISH] }),
    );
    let unpriced = evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL);
    let (prices, _) = priced(&state);
    let price = price_of(&prices, PUNISH, HUMAN);
    assert!(price > 0.0, "a use punishes the AI: {price}");
    let eval = evaluate_priced(&state, AI, NextSwing::Enemy, &AI_EVAL, &prices_of(prices));
    assert!(
        (eval - (unpriced - AI_EVAL.activation * price)).abs() < 1e-9,
        "{eval} against {unpriced} and {price}"
    );
}

#[test]
fn r2603000_an_enemy_face_down_card_is_never_probed_and_changes_no_price() {
    let a = board(
        "ai-activation-field-spell-hidden",
        json!({ "backrow": [PUNISH] }),
        json!({ "hand": [VANILLA], "field": [SORCERER], "backrow": [SHEEPISH] }),
    );
    let mut b = a.clone();
    b.players[HUMAN]
        .backrow
        .iter_mut()
        .flatten()
        .next()
        .expect("the enemy's Trap is set")
        .def_id = MY_PAWN.to_string();
    let (on_a, on_b) = (priced(&a), priced(&b));
    assert!(price_of(&on_a.0, PUNISH, AI) > 0.0);
    assert!(
        on_a.0.iter().all(|entry| entry.controller == AI),
        "only the AI's Power to Punish is priced: {on_a:?}"
    );
    assert_eq!(
        on_a, on_b,
        "the enemy's face-down Trap changes no price and no node"
    );
}

/// R4515000: a card with two Activates has both tried at the root, each at the enemy's most valuable Unit
/// first, so it is priced at the better: the 7-damage gun's kill of the lane-5 Greaser.
#[test]
fn r4515000_a_card_with_two_activates_is_priced_at_the_better_of_the_two() {
    install_two_guns();
    let state = board(
        "ai-spread-two-guns",
        json!({ "field": [TWO_GUNS] }),
        json!({ "field": row(json!(VANILLA), GREASER) }),
    );
    let abilities: Vec<Option<String>> = legal_actions(&state, AI)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Activate { ability, .. } => Some(ability),
            _ => None,
        })
        .collect();
    for gun in ["ping", "snipe"] {
        assert!(abilities.contains(&Some(gun.to_string())), "{gun}: {abilities:?}");
    }
    let greaser = unit_worth(&state, unit(&state, HUMAN, GREASER), &AI_EVAL, Prices::NONE);
    let (prices, used) = priced(&state);
    let price = price_of(&prices, TWO_GUNS, AI);
    assert!(
        price >= greaser,
        "its 7-damage gun destroys the enemy's Greaser: {price} against {greaser}"
    );
    assert!(used <= AI_ACTIVATION_PROBE_NODES, "{used}");
}

/// R4515000, R185: the tries are ordered by the AI's own Units and the enemy's visible Cannon mk4 alone,
/// so a hand card of the enemy's changes no decision.
#[test]
fn r4515000_hidden_cards_change_no_decision_where_an_enemy_cannon_v4_faces_five_units() {
    let a = board(
        "ai-spread-r185",
        json!({ "field": row(json!(VANILLA), GREASER) }),
        json!({ "hand": [VANILLA], "field": [CANNON_V4] }),
    );
    let mut b = a.clone();
    b.players[HUMAN].hand[0].def_id = CANNON.to_string();
    let decide_on = |state: &GameState| {
        decide(state, AI, &mut AiOptions::new(create_rng("ai-spread-r185", 0))).expect("the AI acts")
    };
    let (on_a, on_b) = (decide_on(&a), decide_on(&b));
    assert_eq!(on_a.action, on_b.action);
    assert_eq!(on_a.line, on_b.line);
}

/// R5678000: S++ #13 and #14 Precision Miner's use is priced by its Discover's best answer.
mod r5678000 {
    use super::*;

    const PRECISION_MK4: &str = "stinkyscapeplusplus-013";
    const PRECISION_MK5: &str = "stinkyscapeplusplus-014";

    #[test]
    fn r5678000_an_own_precision_miner_is_priced_by_the_resource_its_discover_gives() {
        let state = board(
            "ai-activation-discover-own",
            json!({ "field": [PRECISION_MK4] }),
            json!({ "field": [VANILLA] }),
        );
        let (prices, used) = priced(&state);
        let price = price_of(&prices, PRECISION_MK4, AI);
        assert!(price > 0.0, "the Discover's pick is worth something: {price}");
        assert!(used <= AI_ACTIVATION_PROBE_NODES, "{used}");
        let miner = unit(&state, AI, PRECISION_MK4);
        let body = unit_worth(&state, miner, &AI_EVAL, Prices::NONE);
        let worth = unit_worth(&state, miner, &AI_EVAL, &prices_of(prices));
        assert!(
            worth > body,
            "its Activate adds to its 0/3 body: {worth} against {body}"
        );
    }

    #[test]
    fn r5678000_an_enemy_precision_miner_is_priced_too() {
        let state = board(
            "ai-activation-discover-enemy",
            json!({ "field": [VANILLA] }),
            json!({ "field": [PRECISION_MK4] }),
        );
        let (prices, _) = priced(&state);
        assert!(price_of(&prices, PRECISION_MK4, HUMAN) > 0.0, "{prices:?}");
    }

    #[test]
    fn r5678000_r3575400_a_precision_miner_in_hand_is_priced_as_it_would_stand() {
        let state = board(
            "ai-activation-discover-hand",
            json!({ "hand": [PRECISION_MK5], "field": [VANILLA] }),
            json!({ "field": [VANILLA] }),
        );
        let (prices, _) = priced(&state);
        assert!(price_of(&prices, PRECISION_MK5, AI) > 0.0, "{prices:?}");
    }
}

/// VG+ #14 J-lease's crafted Field Spell, one Activate for both of its effects.
mod r10006000 {
    use jackioh_engine::subsystems::craft::compile_crafted_def;
    use jackioh_engine::subsystems::field_craft::field_recipe;
    use jackioh_engine::wire::CraftFieldOption as Field;

    use super::*;

    /// A Field Spell `crafted` makes into a crafted one.
    const STAND: &str = "vainglorious-053";
    const MOST_ACTIONS: usize = 12;

    /// `state` with its `STAND` the Field Spell of `options` at `cost`, and its id.
    fn crafted(mut state: GameState, cost: i32, options: [Field; 2]) -> (GameState, String) {
        let def = compile_crafted_def(&field_recipe(cost, options).expect("a known Cost"));
        let side = &mut state.players[AI];
        let card = side
            .hand
            .iter_mut()
            .chain(side.backrow.iter_mut().flatten())
            .find(|card| card.def_id == STAND)
            .expect("the stand-in");
        card.def_id = def.id.clone();
        let id = card.id.clone();
        state.transient_defs.insert(def.id.clone(), def);
        (state, id)
    }

    /// The AI's actions to the end of its turn.
    fn turn(mut state: GameState) -> Vec<ActionBody> {
        let mut taken = Vec::new();
        while state.active == AI && state.result.is_none() && taken.len() < MOST_ACTIONS {
            let rng = create_rng("ai-crafted-field", taken.len() as u32);
            let action = decide(&state, AI, &mut AiOptions::new(rng))
                .expect("the AI acts")
                .action;
            state = act(&state, AI, &action);
            taken.push(action);
        }
        taken
    }

    fn uses(taken: &[ActionBody], id: &str) -> usize {
        taken
            .iter()
            .filter(|action| matches!(action, ActionBody::Activate { instance_id, .. } if instance_id == id))
            .count()
    }

    #[test]
    fn r10006000_the_ai_uses_a_crafted_field_spell() {
        for (options, answers) in [
            ([Field::BurstingGeyser, Field::RadiantCrystals], 0),
            ([Field::RunicInscriptions, Field::EdgeOfTheWorld], 2),
        ] {
            let field = json!({ "field": [VANILLA], "backrow": [STAND] });
            let state = board("ai-crafted-field", field, json!({ "field": [VANILLA] }));
            let (state, id) = crafted(state, 3, options);
            let taken = turn(state);
            assert_eq!(uses(&taken, &id), 1, "{options:?}: {taken:?}");
            let answered = taken
                .iter()
                .filter(|action| matches!(action, ActionBody::Answer { .. }))
                .count();
            assert!(answered >= answers, "{options:?}: {taken:?}");
        }
    }

    #[test]
    fn r10006000_the_ai_plays_a_crafted_field_spell_from_hand() {
        let hand = json!({ "hand": [STAND], "field": [VANILLA], "mana": 3 });
        let state = board("ai-crafted-field-hand", hand, json!({ "field": [VANILLA] }));
        let (state, id) = crafted(state, 3, [Field::BurstingGeyser, Field::SnappingPlants]);
        let taken = turn(state);
        let played = |action: &ActionBody| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id);
        assert!(taken.iter().any(played), "{taken:?}");
        assert_eq!(uses(&taken, &id), 1, "{taken:?}");
    }
}
