//! R7319000: a staying card's per-turn text counted over the turns its decision expects (`stay_firings`), and R9458000: an
//! Activate's only on the turns its cooldown lets it be used (`stay_uses`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, budget_counter, close, decision_prices_at, register_cards};

const MANA_WELL: &str = "core-006";
const CN_JADE_WELL: &str = "meditative-044";
/// Its Activate has no Durability, where CN Jade Well has had 3 since #10343.
const DRONE_HANGER: &str = "stinkyscape-168";
const FRUIT_TREE: &str = "classicplus-063";
const TWINSPELL: &str = "core-079";
const SHEEPISH: &str = "core-041";
const GATLING_PEA: &str = "meditative-013";
const FOUNTAIN_OF_RENEWAL: &str = "vainglorious-011";
const ATLAS_PAULDRON: &str = "vainglorious-012";
const SPRINT_BOOTS: &str = "vainglorious-015";
const JOURNEY_BOOTS: &str = "vainglorious-135";
/// A made-up price of one use.
const USE: f64 = 10.0;
const ONE: &str = "stand-in (1) 1/2";
const TWO: &str = "stand-in (2) 2/3";
const THREE: &str = "stand-in (3) 3/4";
/// The 2/3 a crystal cheaper than Fruit Tree.
const DEAR_TWO_THREE: &str = "stand-in (3) 2/3";
const TAUNT: &str = "stand-in (3) 3/4 Taunt";
const LIB: &str = "stand-in (3) 3/3";
const CURSORS: u32 = 4;

fn scene(hand: &[&str], backrow: Value, field: Value, mana: i32, life: i32, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-field-stay",
        "active": "p1",
        "turn": 5,
        "p1": {
            "hand": hand,
            "backrow": backrow,
            "field": field,
            "mana": mana,
            "health": life,
            "library": [LIB, LIB, LIB, LIB, LIB, LIB],
        },
        "p2": { "hand": [TWO, THREE], "field": enemy, "library": [LIB, LIB, LIB, LIB] },
    }))
    .state()
    .clone()
}

fn board(backrow: Value, field: Value, enemy_backrow: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-field-stay-board",
        "p1": { "backrow": backrow, "field": field, "library": [LIB, LIB, LIB, LIB] },
        "p2": { "hand": [TWO], "backrow": enemy_backrow, "field": [TWO], "library": [LIB, LIB, LIB, LIB] },
    }))
    .state()
    .clone()
}

/// The firings a stay of `turns` counts: one, then `stay_turn_share` of the one before for each turn on.
fn firings(turns: i32) -> f64 {
    (0..turns).map(|k| AI_EVAL.stay_turn_share.powi(k)).sum()
}

fn eval(state: &GameState, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
}

fn hooks_of(state: &GameState, stay_turns: Option<i32>) -> Prices {
    Prices {
        turn_hooks: turn_hook_prices(state, AI, &budget_counter()),
        stay_turns,
        ..Prices::default()
    }
}

fn hook_price(prices: &Prices, def_id: &str, controller: PlayerId) -> f64 {
    prices
        .turn_hooks
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == controller)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{def_id} is priced: {:?}", prices.turn_hooks))
}

fn activation_of(def_id: &str, controller: PlayerId, price: f64) -> ActivationPrice {
    ActivationPrice {
        def_id: def_id.to_string(),
        radiant: false,
        controller,
        power: None,
        price,
    }
}

fn played(state: &GameState, action: &ActionBody) -> Option<String> {
    let ActionBody::Play { instance_id, .. } = action else {
        return None;
    };
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.id == *instance_id)
        .map(|card| card.def_id.clone())
}

/// The card each cursor's first decision plays.
fn first_plays(state: &GameState) -> Vec<Option<String>> {
    (0..CURSORS)
        .map(|cursor| {
            let decision = decide(
                state,
                AI,
                &mut AiOptions::new(create_rng("ai-field-stay", cursor)),
            )
            .expect("the AI acts");
            played(state, &decision.action)
        })
        .collect()
}

/// Every card the AI plays over its turn from `state`.
fn turn_plays(state: &GameState, cursor: u32) -> Vec<String> {
    let mut options = AiOptions::new(create_rng("ai-field-stay", cursor));
    let mut current = state.clone();
    let mut plays = Vec::new();
    for _ in 0..12 {
        if current.active != AI || current.result.is_some() {
            break;
        }
        let decision = decide(&current, AI, &mut options).expect("the AI acts");
        plays.extend(played(&current, &decision.action));
        current = act(&current, AI, &decision.action);
    }
    plays
}

#[test]
fn r7319000_an_own_mana_well_counts_each_turn_the_root_expects_it_to_stay() {
    let state = board(json!([MANA_WELL]), json!([]), json!([]));
    let once = hooks_of(&state, None);
    let price = hook_price(&once, MANA_WELL, AI);
    close(price, AI_EVAL.next_turn_mana);
    let bare = eval(&state, Prices::NONE);
    close(eval(&state, &once) - bare, AI_EVAL.turn_hook * price);
    for turns in [1, 2, 15] {
        let stayed = hooks_of(&state, Some(turns));
        close(
            eval(&state, &stayed) - bare,
            AI_EVAL.turn_hook * price * firings(turns),
        );
    }
}

#[test]
fn r7319000_an_enemy_mana_well_counts_its_stay_against_the_seat() {
    let state = board(json!([]), json!([]), json!([MANA_WELL]));
    let stayed = hooks_of(&state, Some(15));
    let price = hook_price(&stayed, MANA_WELL, HUMAN);
    assert!(price > 0.0, "the enemy's crystal is the enemy's gain: {price}");
    close(
        eval(&state, Prices::NONE) - eval(&state, &stayed),
        AI_EVAL.turn_hook * price * firings(15),
    );
}

/// A face-down Sheepish given FvH #79's "End of turn" (R5237006).
fn sheepish_with_an_end_of_turn() -> GameState {
    let mut state = board(json!([SHEEPISH]), json!([]), json!([]));
    let trap = state.players[AI]
        .backrow
        .iter_mut()
        .flatten()
        .next()
        .expect("the Sheepish is set");
    trap.grants.get_or_insert_with(Vec::new).push(Grant {
        grant: "felinorsvshumans-079#endOfTurn".to_string(),
        radiant: true,
        params: Default::default(),
        on: Some(GrantOn::EndOfTurn),
    });
    state
}

#[test]
fn r7319000_a_unit_and_a_trap_count_one_firing_whatever_the_stay() {
    for (state, def_id) in [
        (board(json!([]), json!([GATLING_PEA]), json!([])), GATLING_PEA),
        (sheepish_with_an_end_of_turn(), SHEEPISH),
    ] {
        let grants: Vec<Grant> = state.players[AI]
            .backrow
            .iter()
            .flatten()
            .filter(|card| card.def_id == def_id)
            .flat_map(|card| card.grants.iter().flatten().cloned())
            .collect();
        // A made-up price of 10, as R2477000's own face-down card has.
        let once = Prices {
            turn_hooks: vec![TurnHookPrice {
                def_id: def_id.to_string(),
                radiant: false,
                grants,
                controller: AI,
                price: 10.0,
                opponent_turn: 0.0,
                later: Vec::new(),
                priced_on: (0, PlayerId::P1),
                lane: None,
            }],
            ..Prices::default()
        };
        let stayed = Prices {
            stay_turns: Some(15),
            ..once.clone()
        };
        assert!(
            eval(&state, &once) > eval(&state, Prices::NONE),
            "{def_id} is priced"
        );
        close(eval(&state, &stayed), eval(&state, &once));
    }
}

#[test]
fn r7319000_a_brittle_count_caps_the_stay() {
    let mut state = board(json!([MANA_WELL]), json!([]), json!([]));
    let well = state.players[AI]
        .backrow
        .iter_mut()
        .flatten()
        .find(|card| card.def_id == MANA_WELL)
        .expect("the well is set");
    well.brittle = Some(BrittleCounter {
        count: 2,
        since: 0,
        printed: None,
    });
    let price = hook_price(&hooks_of(&state, None), MANA_WELL, AI);
    close(
        eval(&state, &hooks_of(&state, Some(15))) - eval(&state, &hooks_of(&state, None)),
        AI_EVAL.turn_hook * price * (firings(2) - 1.0),
    );
}

#[test]
fn r7319000_an_activate_counts_its_stay_and_a_spent_durability_none_past_its_uses() {
    let state = board(
        json!([DRONE_HANGER, CN_JADE_WELL, TWINSPELL]),
        json!([]),
        json!([]),
    );
    let bare = eval(&state, Prices::NONE);
    let with = |def_id: &str, stay_turns: Option<i32>| Prices {
        activations: vec![activation_of(def_id, AI, 10.0)],
        stay_turns,
        ..Prices::default()
    };
    close(
        eval(&state, &with(DRONE_HANGER, None)) - bare,
        AI_EVAL.activation * 10.0,
    );
    close(
        eval(&state, &with(DRONE_HANGER, Some(15))) - bare,
        AI_EVAL.activation * 10.0 * firings(15),
    );
    close(
        eval(&state, &with(CN_JADE_WELL, Some(15))) - bare,
        AI_EVAL.activation * 10.0 * firings(3),
    );
    // Core #79 Twinspell's base face has Durability 1: one use left is one firing.
    close(
        eval(&state, &with(TWINSPELL, Some(15))) - bare,
        AI_EVAL.activation * 10.0,
    );
}

#[test]
fn r7319000_the_root_reads_the_race() {
    let quiet = scene(&[], json!([]), json!([]), 3, 30, json!([]));
    assert_eq!(quiet.turn, 5);
    assert_eq!(
        expected_turns_left(&quiet),
        (TURN_CAP_PLAYER_TURNS - 5) / 2,
        "no threat: each player's half of the player-turns the cap leaves"
    );
    let open = scene(&[], json!([]), json!([]), 3, 30, json!([TWO]));
    assert_eq!(expected_turns_left(&open), 15, "30 life at 2 a turn");
    let short = scene(&[], json!([]), json!([]), 3, 5, json!([THREE, TWO]));
    assert_eq!(expected_turns_left(&short), 1, "5 life at 5 a turn");
    let ours = scene(&[], json!([]), json!([THREE, THREE]), 3, 30, json!([]));
    let enemy_life = ours.players[HUMAN].hero.health;
    assert_eq!(
        expected_turns_left(&ours),
        (enemy_life + 5) / 6,
        "its own threat ends the game too"
    );
    assert_eq!(decision_prices_at(&open, AI).stay_turns, Some(15));
    assert_eq!(Prices::NONE.stay_turns, None);
    assert_eq!(Prices::default().stay_turns, None);
}

#[test]
fn r7319000_decide_plays_drone_hanger_over_a_2_3_on_every_cursor() {
    let state = scene(&[DRONE_HANGER, TWO], json!([]), json!([]), 3, 30, json!([TWO]));
    assert_eq!(
        first_plays(&state),
        vec![Some(DRONE_HANGER.to_string()); CURSORS as usize]
    );
}

#[test]
fn r7319000_decide_plays_fruit_tree_over_a_2_3_and_a_crystal_left_on_every_cursor() {
    let state = scene(
        &[FRUIT_TREE, DEAR_TWO_THREE],
        json!([]),
        json!([]),
        4,
        30,
        json!([TWO]),
    );
    assert_eq!(
        first_plays(&state),
        vec![Some(FRUIT_TREE.to_string()); CURSORS as usize]
    );
}

#[test]
fn r7319000_decide_spends_four_crystals_on_fruit_tree_and_a_1_2_over_two_units() {
    let state = scene(&[FRUIT_TREE, TWO, ONE], json!([]), json!([]), 4, 30, json!([TWO]));
    for cursor in 0..2 {
        let plays = turn_plays(&state, cursor);
        assert!(
            plays.iter().any(|card| card == FRUIT_TREE),
            "cursor {cursor}: {plays:?}"
        );
        assert!(
            !plays.iter().any(|card| card == TWO),
            "cursor {cursor}: {plays:?}"
        );
    }
}

#[test]
fn r7319000_decide_sets_a_taunt_over_fruit_tree_when_the_race_is_one_turn() {
    let state = scene(
        &[FRUIT_TREE, TAUNT],
        json!([]),
        json!([]),
        3,
        5,
        json!([THREE, TWO]),
    );
    assert_eq!(decision_prices_at(&state, AI).stay_turns, Some(1));
    assert_eq!(
        first_plays(&state),
        vec![Some(TAUNT.to_string()); CURSORS as usize]
    );
}

/// R1841000: an extra turn cooldown, which sits out one of its user's turns after a use.
fn extra_turn() -> Option<ActivationCost> {
    Some(ActivationCost {
        extra_turn_cooldown: Some(true),
        ..ActivationCost::default()
    })
}

/// R3550003: a cooldown of `turns`, which sits out one turn fewer.
fn cooldown(turns: i32) -> Option<ActivationCost> {
    Some(ActivationCost {
        cooldown_turns: Some(turns),
        ..ActivationCost::default()
    })
}

/// `def_id`'s script with its abilities' costs, in order, set to `costs`, for this thread until the next call.
fn with_costs(def_id: &str, costs: &[Option<ActivationCost>]) {
    let mut scripts = jackioh_cards::scripts_of();
    let card = scripts.get_mut(def_id).expect("the card has a script");
    assert_eq!(card.base.activations.len(), costs.len(), "{def_id}'s abilities");
    for (decl, cost) in card.base.activations.iter_mut().zip(costs) {
        decl.cost = *cost;
    }
    register_scripts(scripts);
}

/// What `controller`'s `def_id`, one use worth `USE`, adds to the AI's evaluation over a stay.
fn activate_gain(state: &GameState, def_id: &str, controller: PlayerId, stay_turns: Option<i32>) -> f64 {
    let prices = Prices {
        activations: vec![activation_of(def_id, controller, USE)],
        stay_turns,
        ..Prices::default()
    };
    eval(state, &prices) - eval(state, Prices::NONE)
}

/// The gain of uses on `turns` of the stay, the coming one 0, each at its own turn's share.
fn used_on(turns: &[i32]) -> f64 {
    let shares: f64 = turns.iter().map(|&turn| AI_EVAL.stay_turn_share.powi(turn)).sum();
    AI_EVAL.activation * USE * shares
}

fn own_backrow_card<'a>(state: &'a mut GameState, def_id: &str) -> &'a mut CardInstance {
    state.players[AI]
        .backrow
        .iter_mut()
        .flatten()
        .find(|card| card.def_id == def_id)
        .expect("the card is in the backrow")
}

/// Each stay and the turns an every-other-turn Activate is used on in it.
const EVERY_OTHER: [(i32, &[i32]); 5] = [
    (1, &[0]),
    (2, &[0]),
    (3, &[0, 2]),
    (4, &[0, 2]),
    (15, &[0, 2, 4, 6, 8, 10, 12, 14]),
];

#[test]
fn r9458000_atlas_pauldrons_activate_counts_every_other_turn() {
    let state = board(json!([ATLAS_PAULDRON]), json!([]), json!([]));
    close(activate_gain(&state, ATLAS_PAULDRON, AI, None), used_on(&[0]));
    let spaced = EVERY_OTHER.map(|(stay, turns)| {
        let gain = activate_gain(&state, ATLAS_PAULDRON, AI, Some(stay));
        close(gain, used_on(turns));
        (stay, gain)
    });
    with_costs(ATLAS_PAULDRON, &[None]);
    for (stay, gain) in spaced {
        let every_turn = activate_gain(&state, ATLAS_PAULDRON, AI, Some(stay));
        close(every_turn, AI_EVAL.activation * USE * firings(stay));
        if stay == 1 {
            close(gain, every_turn);
        } else {
            assert!(gain < every_turn, "a stay of {stay}: {gain} against {every_turn}");
        }
    }
}

#[test]
fn r9458000_an_enemy_atlas_pauldron_counts_its_spaced_stay_against_the_seat() {
    let state = board(json!([]), json!([]), json!([ATLAS_PAULDRON]));
    for (stay, turns) in EVERY_OTHER {
        close(
            activate_gain(&state, ATLAS_PAULDRON, HUMAN, Some(stay)),
            -used_on(turns),
        );
    }
    with_costs(ATLAS_PAULDRON, &[None]);
    close(
        activate_gain(&state, ATLAS_PAULDRON, HUMAN, Some(15)),
        -AI_EVAL.activation * USE * firings(15),
    );
}

#[test]
fn r9458000_a_field_spell_without_a_cooldown_counts_every_turn() {
    let state = board(json!([DRONE_HANGER]), json!([]), json!([]));
    for stay in [1, 2, 3, 15] {
        close(
            activate_gain(&state, DRONE_HANGER, AI, Some(stay)),
            AI_EVAL.activation * USE * firings(stay),
        );
    }
}

#[test]
fn r9458000_durability_caps_the_uses_and_brittle_the_turns() {
    let mut boots = board(json!([SPRINT_BOOTS]), json!([]), json!([]));
    with_costs(SPRINT_BOOTS, &[extra_turn()]);
    // Durability 3: three uses, over five turns.
    close(
        activate_gain(&boots, SPRINT_BOOTS, AI, Some(15)),
        used_on(&[0, 2, 4]),
    );
    close(activate_gain(&boots, SPRINT_BOOTS, AI, Some(3)), used_on(&[0, 2]));
    own_backrow_card(&mut boots, SPRINT_BOOTS).durability_spent = Some(2);
    close(activate_gain(&boots, SPRINT_BOOTS, AI, Some(15)), used_on(&[0]));

    let mut pauldron = board(json!([ATLAS_PAULDRON]), json!([]), json!([]));
    own_backrow_card(&mut pauldron, ATLAS_PAULDRON).brittle = Some(BrittleCounter {
        count: 3,
        since: 0,
        printed: None,
    });
    // The Activate sits inside the Brittle share, so against one firing of the same card.
    let once = activate_gain(&pauldron, ATLAS_PAULDRON, AI, None);
    assert!(once > 0.0, "{once}");
    close(
        activate_gain(&pauldron, ATLAS_PAULDRON, AI, Some(15)) / once,
        used_on(&[0, 2]) / used_on(&[0]),
    );
}

#[test]
fn r9458000_a_card_is_spaced_only_when_every_ability_cools_down_by_the_shortest() {
    let state = board(json!([JOURNEY_BOOTS]), json!([]), json!([]));
    for (costs, turns) in [
        ([extra_turn(), None, extra_turn()], [0, 1, 2]),
        ([extra_turn(), cooldown(3), cooldown(3)], [0, 2, 4]),
        ([cooldown(3), cooldown(3), cooldown(3)], [0, 3, 6]),
    ] {
        with_costs(JOURNEY_BOOTS, &costs);
        close(
            activate_gain(&state, JOURNEY_BOOTS, AI, Some(15)),
            used_on(&turns),
        );
    }
}

#[test]
fn r9458000_fountain_of_renewals_end_of_turn_is_not_spaced() {
    let state = board(json!([FOUNTAIN_OF_RENEWAL]), json!([]), json!([]));
    let healing = |stay_turns: Option<i32>| Prices {
        turn_hooks: vec![TurnHookPrice {
            def_id: FOUNTAIN_OF_RENEWAL.to_string(),
            radiant: false,
            grants: Vec::new(),
            controller: AI,
            price: USE,
            opponent_turn: 0.0,
            later: Vec::new(),
            priced_on: (0, PlayerId::P1),
            lane: None,
        }],
        stay_turns,
        ..Prices::default()
    };
    let bare = eval(&state, Prices::NONE);
    for stay in [1, 2, 3, 15] {
        close(
            eval(&state, &healing(Some(stay))) - bare,
            AI_EVAL.turn_hook * USE * firings(stay),
        );
    }
}
