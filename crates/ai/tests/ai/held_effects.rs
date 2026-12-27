//! R9020000: a held rest-of-game effect counted over the turns its decision expects (`held_effects_worth`).
//! R9127000: each of those firings at what one gave on the root's sandbox (`held_effect_prices`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, budget_counter, close, decision_prices_at, every_card, register_cards};

const SUBSCRIPTION: &str = "vainglorious-139";
const LOBBYING: &str = "stinkyscape-126";
const CONTRACT: &str = "classicplus-052";
const EXPEDITION: &str = "stinkyscapeplus-082";
const ENIGMATA: &str = "stinkyscapeplus-t-the-enigmata";
const TEARS: &str = "stinkyscapeplus-t-tears-of-the-kwzki-tree";
const FOREVER_WAR: &str = "stinkyscapeplus-026";
const NARRATOR: &str = "infiniteassault-031";
const VOYAGE: &str = "stinkyscapeplus-080";
const DARIO: &str = "vainglorious-097";
const YATES: &str = "vainglorious-069";
const COIN: &str = "core-t-coin";
const TWO: &str = "stand-in (2) 2/3";
const THREE: &str = "stand-in (3) 3/4";
const TAUNT: &str = "stand-in (3) 3/4 Taunt";
const LIB: &str = "stand-in (3) 3/3";
const CURSORS: u32 = 4;
/// One firing: half the flat 3.0, which stands for two (`AI_HELD_EFFECT_FLAT_FIRINGS`).
const FIRING: f64 = 1.5;

/// The AI's turn with `card` in hand and the mana for it, its hand otherwise empty.
fn holding(card: &str) -> Scenario {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-held-effects",
        "active": "p1",
        "turn": 5,
        "p1": { "hand": [card], "mana": 10, "library": [LIB, LIB, LIB, LIB, LIB, LIB] },
        "p2": { "hand": [TWO], "library": [LIB, LIB, LIB, LIB, LIB, LIB] },
    }));
    // No turn ends itself once its player has nothing to do.
    for player in PLAYER_IDS {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// The state right after the AI casts `card`.
fn cast(card: &str) -> Scenario {
    let mut s = holding(card);
    s.play(card, json!({}));
    s
}

fn is_held(held: &PlayerModifier) -> bool {
    matches!(held.kind, ModifierKind::StartOfTurnEffect { .. })
}

fn held_by(state: &GameState, player: PlayerId) -> usize {
    state.players[player].mods.iter().filter(|m| is_held(m)).count()
}

fn over(stay_turns: Option<i32>) -> Prices {
    Prices {
        stay_turns,
        ..Prices::default()
    }
}

/// What the held effects of both sides add to `state`'s score for the AI.
fn worth_under(state: &GameState, weights: &EvalWeights, prices: &Prices) -> f64 {
    let mut bare = state.clone();
    for player in PLAYER_IDS {
        bare.players[player].mods.retain(|m| !is_held(m));
    }
    let score = |state: &GameState| evaluate_priced(state, AI, NextSwing::Enemy, weights, prices);
    score(state) - score(&bare)
}

fn worth(state: &GameState, turns: i32) -> f64 {
    worth_under(state, &AI_EVAL, &over(Some(turns)))
}

/// The firings at the turns `ks`, counted from the root's next, each `stay_turn_share` of the turn before.
fn firings(ks: impl IntoIterator<Item = i32>) -> f64 {
    ks.into_iter().map(|k| AI_EVAL.stay_turn_share.powi(k)).sum()
}

fn mark_run(state: &mut GameState) {
    let turn = state.turn;
    for player in PLAYER_IDS {
        for held in &mut state.players[player].mods {
            if let ModifierKind::StartOfTurnEffect { ran_turn, .. } = &mut held.kind {
                *ran_turn = Some(turn);
            }
        }
    }
}

fn scene(hand: &[&str], mana: i32, life: i32, enemy: Value) -> GameState {
    scene_of(json!(hand), mana, life, enemy)
}

fn scene_of(hand: Value, mana: i32, life: i32, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-held-effects",
        "active": "p1",
        "turn": 5,
        "p1": {
            "hand": hand,
            "mana": mana,
            "health": life,
            "library": [LIB, LIB, LIB, LIB, LIB, LIB],
        },
        "p2": { "hand": [TWO, THREE], "field": enemy, "library": [LIB, LIB, LIB, LIB] },
    }))
    .state()
    .clone()
}

/// The card each cursor's first decision plays.
fn first_plays(state: &GameState) -> Vec<Option<String>> {
    (0..CURSORS)
        .map(|cursor| {
            let mut options = AiOptions::new(create_rng("ai-held-effects", cursor));
            let decision = decide(state, AI, &mut options).expect("the AI acts");
            let ActionBody::Play { instance_id, .. } = &decision.action else {
                return None;
            };
            let card = state.players[AI]
                .hand
                .iter()
                .find(|card| card.id == *instance_id)?;
            Some(card.def_id.clone())
        })
        .collect()
}

#[test]
fn r9020000_a_held_effect_is_worth_more_over_ten_turns_than_over_one() {
    for card in [SUBSCRIPTION, LOBBYING, CONTRACT] {
        let state = cast(card).state().clone();
        assert_eq!(held_by(&state, AI), 1, "{card}");
        close(worth(&state, 10), FIRING * firings(0..10));
        assert!(worth(&state, 10) > worth(&state, 1), "{card}");
    }
}

#[test]
fn r9020000_one_turn_expected_counts_at_most_one_firing() {
    let mut state = cast(SUBSCRIPTION).state().clone();
    close(worth(&state, 1), FIRING);
    mark_run(&mut state);
    close(worth(&state, 1), 0.0);
}

#[test]
fn r9020000_a_firing_the_reply_played_is_not_counted_again() {
    let mut s = cast(LOBBYING);
    let before = worth(s.state(), 10);
    s.end_turn();
    close(worth(s.state(), 10), before);
    let hand = s.state().players[AI].hand.len();
    s.end_turn();
    assert!(
        s.state().players[AI].hand.len() > hand + 1,
        "its turn start drew a card and added one"
    );
    close(before - worth(s.state(), 10), FIRING);
}

#[test]
fn r9020000_outside_a_decision_and_under_greedy_eval_a_held_effect_keeps_its_flat_value() {
    let state = cast(SUBSCRIPTION).state().clone();
    for prices in [Prices::NONE.clone(), Prices::default()] {
        close(
            worth_under(&state, &AI_EVAL, &prices),
            AI_EVAL.start_of_turn_effect,
        );
    }
    let greedy = |stay_turns| worth_under(&state, &GREEDY_EVAL, &over(stay_turns));
    close(greedy(None), GREEDY_EVAL.start_of_turn_effect);
    close(greedy(Some(10)), GREEDY_EVAL.start_of_turn_effect);
}

#[test]
fn r9020000_endless_expedition_counts_the_turns_it_fires_on() {
    let mut s = cast(EXPEDITION);
    let hand = |s: &Scenario| s.state().players[AI].hand.len();
    close(worth(s.state(), 10), FIRING * firings([0, 2, 4, 6, 8]));
    close(worth(s.state(), 1), FIRING);
    // Its first turn start adds a card beside the draw: the next to fire is two turns on.
    let held = hand(&s);
    s.end_turn().end_turn();
    assert_eq!(hand(&s), held + 2);
    close(worth(s.state(), 10), FIRING * firings([2, 4, 6, 8]));
    // The second adds none: the next turn's fires.
    let held = hand(&s);
    s.end_turn().end_turn();
    assert_eq!(hand(&s), held + 1);
    close(worth(s.state(), 10), FIRING * firings([1, 3, 5, 7, 9]));
}

/// The state right after the AI's Dario gives the enemy his hunt.
fn hunted() -> GameState {
    hunted_with(None)
}

/// The same with `food` fused into Dario first.
fn hunted_with(food: Option<&str>) -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-held-effects-hunt",
        "p1": { "hand": [DARIO], "mana": 2, "field": [{ "def": YATES, "lane": 5 }], "library": [LIB, LIB, LIB] },
        "p2": { "hand": [LIB], "library": [LIB, LIB, LIB] },
    }));
    // Yates made Mighty, as Dario's Cry reads it (R7760010).
    let yates = every_card(s.state())
        .into_iter()
        .find(|card| card.def_id == YATES)
        .map(|card| card.id.clone())
        .expect("Yates is on the field");
    jackioh_engine::state::find_instance_mut(s.state_mut(), &yates)
        .expect("Yates")
        .heroic
        .get_or_insert_with(Default::default)
        .mighty = Some(true);
    let dario = match food {
        Some(food) => s.fuse_in(DARIO, food).id,
        None => s.card(DARIO).id.clone(),
    };
    s.play(dario.as_str(), json!({}));
    s.state().clone()
}

#[test]
fn r9020000_darios_hunt_keeps_its_flat_value_whatever_the_turns() {
    let mut state = hunted();
    assert_eq!(held_by(&state, HUMAN), 1, "the enemy holds the hunt");
    for _ in 0..2 {
        for turns in [1, 10] {
            close(worth(&state, turns), -AI_EVAL.start_of_turn_effect);
        }
        mark_run(&mut state);
    }
}

#[test]
fn r9020000_an_effect_both_players_hold_cancels_out() {
    for card in [ENIGMATA, TEARS] {
        let mut state = cast(card).state().clone();
        assert_eq!((held_by(&state, AI), held_by(&state, HUMAN)), (1, 1), "{card}");
        for turns in [1, 10] {
            close(worth(&state, turns), 0.0);
        }
        mark_run(&mut state);
        for turns in [1, 10] {
            close(worth(&state, turns), 0.0);
        }
    }
}

#[test]
fn r9020000_hard_plays_the_taunt_over_consumable_subscription_facing_lethal() {
    let state = scene(&[SUBSCRIPTION, TAUNT], 4, 5, json!([THREE, TWO]));
    assert_eq!(decision_prices_at(&state, AI).stay_turns, Some(1));
    assert_eq!(
        first_plays(&state),
        vec![Some(TAUNT.to_string()); CURSORS as usize]
    );
}

/// On `main` before issue #9020 each of these rivals was played on every cursor.
#[test]
fn r9020000_hard_plays_consumable_subscription_over_a_rival_on_an_early_quiet_board() {
    for rival in ["stand-in (4) 2/4", "stand-in (4) 3/2"] {
        for enemy in [json!([]), json!([TWO])] {
            let state = scene(&[SUBSCRIPTION, rival], 4, 30, enemy);
            assert_eq!(
                first_plays(&state),
                vec![Some(SUBSCRIPTION.to_string()); CURSORS as usize],
                "beside {rival}"
            );
        }
    }
}

fn face(card: &str, radiant: bool) -> Value {
    json!({ "def": card, "radiant": radiant })
}

/// The AI's turn with `card` in hand, the mana for it and `own` against `enemy` on the board.
fn board(card: Value, mana: i32, own: &Value, enemy: &Value) -> Scenario {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-held-effects-price",
        "active": "p1",
        "turn": 5,
        "p1": { "hand": [card], "mana": mana, "field": own, "library": [LIB, LIB, LIB, LIB, LIB, LIB] },
        "p2": { "hand": [TWO], "field": enemy, "library": [LIB, LIB, LIB, LIB, LIB, LIB] },
    }));
    for player in PLAYER_IDS {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// A quiet board before and after the AI casts `card`.
fn before_and_after(card: &str, radiant: bool) -> (GameState, GameState) {
    let mut s = board(face(card, radiant), 10, &json!([]), &json!([]));
    let before = s.state().clone();
    s.play(card, json!({}));
    (before, s.state().clone())
}

/// `state` with every held effect re-entering `card`'s Call to Chaos `step` under `hook`, made this turn.
fn as_call(mut state: GameState, card: &str, hook: &str, step: &str) -> GameState {
    for player in PLAYER_IDS {
        let started = state.players[player].turns_started;
        for held in &mut state.players[player].mods {
            if let ModifierKind::StartOfTurnEffect { resume, .. } = &mut held.kind {
                resume.def_id = card.to_string();
                resume.hook = hook.to_string();
                resume.step = step.to_string();
                resume.data.insert("fromTurn".to_string(), json!(started));
                resume.data.insert("radiant".to_string(), json!(true));
            }
        }
    }
    state
}

fn priced(state: &GameState) -> Vec<HeldEffectPrice> {
    decision_prices_at(state, AI).held_effects
}

/// The one price of `state`'s decision.
fn price(state: &GameState) -> f64 {
    let prices = priced(state);
    assert_eq!(prices.len(), 1, "{prices:?}");
    prices[0].price
}

/// `held_effect_prices` on `state`'s probe world, and the nodes it spent.
fn probed(state: &GameState) -> (Vec<HeldEffectPrice>, usize) {
    let public = redact(state, AI);
    let world = probe_world(&public, AI, &det_ground(&public, AI));
    let counter = budget_counter();
    (held_effect_prices(&world, AI, &counter), counter.used())
}

/// The held effects of `state` over `turns` at `held_effects`' prices.
fn priced_worth(state: &GameState, turns: i32, held_effects: Vec<HeldEffectPrice>) -> f64 {
    let prices = Prices {
        held_effects,
        ..over(Some(turns))
    };
    worth_under(state, &AI_EVAL, &prices)
}

#[test]
fn r9127000_radiant_forever_war_counts_more_than_the_base_face_and_both_more_than_the_flat_firing() {
    let mut worths = Vec::new();
    for radiant in [false, true] {
        let (hand, held) = before_and_after(FOREVER_WAR, radiant);
        close(price(&hand), price(&held));
        let worth = priced_worth(&held, 10, priced(&held));
        close(worth, priced_worth(&held, 10, priced(&hand)));
        close(worth, price(&held) * firings(0..10));
        worths.push(worth);
    }
    assert!(worths[0] > FIRING * firings(0..10), "{worths:?}");
    assert!(worths[1] > worths[0], "{worths:?}");
}

#[test]
fn r9127000_an_effect_that_casts_a_call_to_chaos_counts_more_than_one_average_card() {
    for (own, enemy) in [
        (json!([]), json!([])),
        (json!([THREE]), json!([THREE])),
        (json!([]), json!([THREE, TWO])),
        (json!([THREE, TWO]), json!([TWO])),
    ] {
        let mut s = board(json!(LOBBYING), 10, &own, &enemy);
        s.play(LOBBYING, json!({}));
        let card = s.state().clone();
        let call = as_call(card.clone(), "meditative-095", "@chaosEternal", "chaosEternal");
        let (call, card) = (price(&call), price(&card));
        assert!(
            call > card,
            "{own} against {enemy}: {call} for a Call, {card} for a card"
        );
    }
}

#[test]
fn r9127000_endless_expedition_is_priced_at_a_turn_it_fires_on() {
    let (_, mut held) = before_and_after(EXPEDITION, false);
    let made = price(&held);
    assert!(made > FIRING, "{made}");
    close(
        priced_worth(&held, 10, priced(&held)),
        made * firings([0, 2, 4, 6, 8]),
    );
    held.players[AI].turns_started += 1;
    close(price(&held), made);
    close(
        priced_worth(&held, 10, priced(&held)),
        made * firings([1, 3, 5, 7, 9]),
    );
}

#[test]
fn r9127000_training_grounds_call_is_priced_on_the_turn_it_was_made() {
    let (_, held) = before_and_after(LOBBYING, false);
    let card = price(&held);
    let call = price(&as_call(
        held,
        "traininggrounds-039",
        "@chaosTgAlternate",
        "chaosTgAlternate",
    ));
    assert!(call > card, "{call} for a Radiant Call, {card} for a card");
}

#[test]
fn r9127000_darios_hunt_and_the_effects_both_players_hold_take_no_price() {
    let state = hunted();
    assert_eq!(held_by(&state, HUMAN), 1, "the enemy holds the hunt");
    assert_eq!(probed(&state), (Vec::new(), 0));
    close(
        priced_worth(&state, 10, priced(&state)),
        -AI_EVAL.start_of_turn_effect,
    );
    for card in [ENIGMATA, TEARS] {
        let state = cast(card).state().clone();
        assert_eq!((held_by(&state, AI), held_by(&state, HUMAN)), (1, 1), "{card}");
        assert_eq!(probed(&state), (Vec::new(), 0), "{card}");
        close(priced_worth(&state, 10, priced(&state)), 0.0);
    }
}

#[test]
fn r9127000_without_a_price_each_effect_counts_as_before() {
    let (_, held) = before_and_after(FOREVER_WAR, false);
    let flat = |state: &GameState, prices: Vec<HeldEffectPrice>| {
        assert!(prices.is_empty(), "{prices:?}");
        close(priced_worth(state, 10, prices), FIRING * firings(0..10));
    };
    flat(
        &held,
        held_effect_prices(&held, AI, &create_node_counter(0, None)),
    );

    let mut asked = scenario(json!({
        "seed": "ai-held-effects-asked",
        "p1": { "hand": [FOREVER_WAR, NARRATOR], "mana": 10, "library": [CONTRACT, LOBBYING, EXPEDITION, LIB, TWO] },
        "p2": { "hand": [TWO], "library": [LIB, LIB, LIB] },
    }));
    asked.play(FOREVER_WAR, json!({}));
    asked.play(NARRATOR, json!({ "zone": 1 }));
    let asked = asked.state().clone();
    assert!(asked.pending.is_some(), "setup: its pick is open");
    flat(&asked, held_effect_prices(&asked, AI, &budget_counter()));

    let mut full = board(
        json!(FOREVER_WAR),
        10,
        &json!([THREE, THREE, THREE, THREE, THREE]),
        &json!([]),
    );
    full.play(FOREVER_WAR, json!({}));
    let full = full.state().clone();
    let (prices, nodes) = probed(&full);
    assert_eq!(nodes, 1, "the firing that found no room");
    flat(&full, prices);

    close(
        worth_under(&held, &AI_EVAL, Prices::NONE),
        AI_EVAL.start_of_turn_effect,
    );
}

#[test]
fn r9127000_nothing_held_and_nothing_listed_spends_no_node() {
    let none = json!([]);
    for (card, mana) in [
        // No such effect; a listed card short of its cost; one waived for its play.
        (THREE, 10),
        (LOBBYING, 1),
        (VOYAGE, 10),
    ] {
        let s = board(json!(card), mana, &none, &none);
        assert_eq!(probed(s.state()), (Vec::new(), 0), "{card}");
    }
    let (_, nodes) = probed(board(json!(LOBBYING), 10, &none, &none).state());
    assert!((2..=AI_HELD_EFFECT_PROBE_NODES).contains(&nodes), "{nodes}");
}

#[test]
fn r9127000_the_enemys_effect_is_priced_as_its_holders_and_counts_against_the_seat() {
    let (_, mut state) = before_and_after(FOREVER_WAR, true);
    let moved = std::mem::take(&mut state.players[AI].mods);
    state.players[HUMAN].mods.extend(moved);
    let prices = priced(&state);
    assert_eq!(prices.len(), 1, "{prices:?}");
    assert_eq!(prices[0].holder, HUMAN);
    assert!(prices[0].price > FIRING, "{prices:?}");
    let counted = prices[0].price * firings(0..10);
    close(priced_worth(&state, 10, prices), -counted);

    // A card only the enemy's hand holds is never read.
    let mut hidden = board(json!(TWO), 10, &json!([]), &json!([])).state().clone();
    hidden.players[HUMAN].hand = board(json!(FOREVER_WAR), 10, &json!([]), &json!([]))
        .state()
        .players[AI]
        .hand
        .clone();
    assert_eq!(held_effect_prices(&hidden, AI, &budget_counter()), Vec::new());
}

#[test]
fn r9127000_greedy_eval_ignores_the_price() {
    let (_, held) = before_and_after(FOREVER_WAR, true);
    let prices = decision_prices_at(&held, AI);
    assert_eq!(prices.held_effects.len(), 1);
    close(
        worth_under(&held, &GREEDY_EVAL, &prices),
        GREEDY_EVAL.start_of_turn_effect,
    );
}

#[test]
fn r9127000_hard_plays_the_taunt_over_forever_war_facing_lethal() {
    for radiant in [false, true] {
        let hand = json!([face(FOREVER_WAR, radiant), TAUNT]);
        let state = scene_of(hand, 3, 5, json!([THREE, TWO]));
        assert_eq!(
            first_plays(&state),
            vec![Some(TAUNT.to_string()); CURSORS as usize],
            "Radiant: {radiant}"
        );
    }
}

/// On `main` before issue #9127 each of these rivals was played on every cursor.
#[test]
fn r9127000_hard_plays_radiant_forever_war_over_a_rival_on_an_early_quiet_board() {
    for (radiant, mana, rival) in [
        (false, 2, "stand-in (2) 3/3"),
        (false, 3, "stand-in (3) 3/4"),
        (true, 3, "stand-in (3) 5/5"),
        (true, 4, "stand-in (4) 7/7"),
    ] {
        for enemy in [json!([]), json!([TWO])] {
            let state = scene_of(json!([face(FOREVER_WAR, radiant), rival]), mana, 30, enemy);
            assert_eq!(
                first_plays(&state),
                vec![Some(FOREVER_WAR.to_string()); CURSORS as usize],
                "Radiant: {radiant}, beside {rival}"
            );
        }
    }
}

/// `card` with a Coin fused in, cast by the AI.
fn cast_fused(card: &str) -> Scenario {
    let mut s = holding(card);
    let fused = s.fuse_in(card, COIN);
    assert_ne!(fused.def_id, card);
    s.play(&fused, json!({}));
    s
}

/// R9157000: fused into, it is still the card that fires at every other turn.
#[test]
fn r9157000_endless_expedition_with_a_card_fused_in_counts_the_turns_it_fires_on() {
    let mut state = cast_fused(EXPEDITION).state().clone();
    assert_eq!(held_by(&state, AI), 1);
    close(worth(&state, 10), FIRING * firings([0, 2, 4, 6, 8]));
    state.players[AI].turns_started += 1;
    close(worth(&state, 10), FIRING * firings([1, 3, 5, 7, 9]));
}

#[test]
fn r9157000_darios_hunt_with_a_card_fused_in_keeps_its_flat_value() {
    let state = hunted_with(Some(COIN));
    assert_eq!(held_by(&state, HUMAN), 1, "the enemy holds the hunt");
    for turns in [1, 10] {
        close(worth(&state, turns), -AI_EVAL.start_of_turn_effect);
    }
    assert_eq!(probed(&state), (Vec::new(), 0), "and takes no price");
}

#[test]
fn r9157000_an_effect_both_players_hold_takes_no_price_with_a_card_fused_in() {
    for card in [ENIGMATA, TEARS] {
        let state = cast_fused(card).state().clone();
        assert_eq!((held_by(&state, AI), held_by(&state, HUMAN)), (1, 1), "{card}");
        assert_eq!(probed(&state), (Vec::new(), 0), "{card}");
    }
}
