//! R9020000: a held rest-of-game effect counted over the turns its decision expects (`held_effects_worth`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, decision_prices_at, every_card, register_cards};

const SUBSCRIPTION: &str = "vainglorious-139";
const LOBBYING: &str = "stinkyscape-126";
const CONTRACT: &str = "classicplus-052";
const EXPEDITION: &str = "stinkyscapeplus-082";
const ENIGMATA: &str = "stinkyscapeplus-t-the-enigmata";
const TEARS: &str = "stinkyscapeplus-t-tears-of-the-kwzki-tree";
const DARIO: &str = "vainglorious-097";
const YATES: &str = "vainglorious-069";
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

#[test]
fn r9020000_darios_hunt_keeps_its_flat_value_whatever_the_turns() {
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
    s.play(DARIO, json!({}));
    let mut state = s.state().clone();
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
    let state = scene(&[SUBSCRIPTION, TAUNT], 3, 5, json!([THREE, TWO]));
    assert_eq!(decision_prices_at(&state, AI).stay_turns, Some(1));
    assert_eq!(
        first_plays(&state),
        vec![Some(TAUNT.to_string()); CURSORS as usize]
    );
}

/// On `main` before issue #9020 each of these rivals was played on every cursor.
#[test]
fn r9020000_hard_plays_consumable_subscription_over_a_rival_on_an_early_quiet_board() {
    for rival in ["stand-in (3) 2/4", "stand-in (3) 3/2"] {
        for enemy in [json!([]), json!([TWO])] {
            let state = scene(&[SUBSCRIPTION, rival], 3, 30, enemy);
            assert_eq!(
                first_plays(&state),
                vec![Some(SUBSCRIPTION.to_string()); CURSORS as usize],
                "beside {rival}"
            );
        }
    }
}
