//! S+ #40 Mender ("End of turn: Heal your Units in this lane and adjacent lanes to full", R3556002) priced in
//! each lane its play can take (R10126000), and tried in its best lane first (R10126001). A scene that plays
//! it keeps the turn open with a second play: where Mender is the last action, the turn ends by itself (R82)
//! and every lane's line is scored whatever the search keeps.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, budget_counter, close, decision_prices_at, every_card, register_cards};

const MENDER: &str = "stinkyscapeplus-040";
/// A Field Spell with a turn hook of its own.
const MANA_WELL: &str = "core-006";
const BODY: &str = "stand-in (4) 4/9";
const ONE_DROP: &str = "stand-in (1) 1/2";
const LIB: &str = "stand-in (3) 3/3";
const SEEDS: [&str; 4] = ["a", "b", "c", "d"];

/// The AI at 1 mana with `hand`, a 4/9 at 2 health in each lane of `hurt` and a whole one in each of `whole`.
fn scene(hand: Value, hurt: &[i32], whole: &[i32]) -> GameState {
    register_cards();
    let hurt = hurt
        .iter()
        .map(|lane| json!({ "def": BODY, "lane": lane, "damage": 7 }));
    let whole = whole.iter().map(|lane| json!({ "def": BODY, "lane": lane }));
    let field: Vec<Value> = hurt.chain(whole).collect();
    let library = [LIB; 6];
    scenario(json!({
        "seed": "mender-lanes",
        "p1": { "hand": hand, "mana": 1, "field": field, "library": library },
        "p2": { "hand": [LIB], "library": library },
    }))
    .state()
    .clone()
}

fn mender_prices(state: &GameState) -> Vec<TurnHookPrice> {
    turn_hook_prices(state, AI, &budget_counter())
        .into_iter()
        .filter(|entry| entry.def_id == MENDER)
        .collect()
}

fn lanes(prices: &[TurnHookPrice]) -> Vec<Option<i32>> {
    prices.iter().map(|entry| entry.lane).collect()
}

fn held(state: &GameState, def_id: &str) -> String {
    every_card(state)
        .into_iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def_id} is in the scene"))
}

/// The backrow lane `action` sets `instance` in, if it does.
fn set_lane(action: &ActionBody, instance: &str) -> Option<i32> {
    match action {
        ActionBody::Play {
            instance_id,
            zone: Some(zone),
            ..
        } if instance_id == instance => Some(zone.lane),
        _ => None,
    }
}

fn listed_lanes(state: &GameState, actions: &[ActionBody]) -> Vec<i32> {
    let mender = held(state, MENDER);
    actions
        .iter()
        .filter_map(|action| set_lane(action, &mender))
        .collect()
}

#[test]
fn r10126000_a_hand_mender_is_priced_in_each_lane_that_reaches_a_unit() {
    let prices = mender_prices(&scene(json!([MENDER]), &[5], &[]));
    assert_eq!(lanes(&prices), [Some(4), Some(5)], "{prices:?}");
    assert!(prices.iter().all(|entry| entry.price > 0.0), "{prices:?}");
    // Lane 4 alone reaches both.
    let prices = mender_prices(&scene(json!([MENDER]), &[3, 5], &[]));
    assert_eq!(lanes(&prices), [2, 3, 4, 5].map(Some), "{prices:?}");
    let best = prices.iter().max_by(|a, b| a.price.total_cmp(&b.price));
    assert_eq!(best.and_then(|entry| entry.lane), Some(4), "{prices:?}");
}

#[test]
fn r10126000_a_radiant_mender_is_priced_beside_healthy_units() {
    let hand = |radiant: bool| json!([{ "def": MENDER, "radiant": radiant }]);
    let radiant = mender_prices(&scene(hand(true), &[], &[5]));
    assert_eq!(lanes(&radiant), [Some(4), Some(5)], "{radiant:?}");
    assert!(
        radiant.iter().all(|entry| entry.price > 0.0),
        "its Divine Shield: {radiant:?}"
    );
    let base = mender_prices(&scene(hand(false), &[], &[5]));
    assert!(
        base.iter().all(|entry| entry.price == 0.0),
        "nobody to heal: {base:?}"
    );
}

/// `state` after the AI sets Mender in `lane`.
fn set_in(state: &GameState, lane: i32) -> GameState {
    let mender = held(state, MENDER);
    let play = legal_actions(state, AI)
        .into_iter()
        .find(|action| set_lane(action, &mender) == Some(lane))
        .unwrap_or_else(|| panic!("Mender can be set in lane {lane}"));
    act(state, AI, play)
}

#[test]
fn r10126000_a_heal_is_not_counted_again_each_turn_it_stays() {
    let state = scene(json!([MENDER, ONE_DROP]), &[5], &[]);
    let prices = Prices {
        turn_hooks: mender_prices(&state),
        stay_turns: Some(8),
        ..Prices::default()
    };
    let there = prices
        .turn_hooks
        .iter()
        .find(|entry| entry.lane == Some(5))
        .expect("lane 5 is priced");
    assert_eq!(there.later.len(), AI_LANE_UNIT_HOOK_FIRINGS - 1, "{there:?}");
    close(there.later[0], 0.0);
    let eval = |state: &GameState| evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, &prices);
    let gain = eval(&set_in(&state, 5)) - eval(&set_in(&state, 1));
    close(gain, AI_EVAL.turn_hook * there.price);
}

#[test]
fn r10126000_five_lanes_are_priced_and_the_next_card_still_is() {
    let state = scene(json!([MENDER, MANA_WELL]), &[2, 4], &[]);
    let prices = turn_hook_prices(&state, AI, &budget_counter());
    let (mender, rest): (Vec<_>, Vec<_>) = prices.into_iter().partition(|entry| entry.def_id == MENDER);
    assert_eq!(lanes(&mender), [1, 2, 3, 4, 5].map(Some), "{mender:?}");
    assert!(mender.iter().all(|entry| !entry.later.is_empty()), "{mender:?}");
    assert!(rest.iter().any(|entry| entry.def_id == MANA_WELL), "{rest:?}");
}

#[test]
fn r10126001_the_best_lane_leads_a_menders_placements() {
    let state = scene(json!([MENDER, ONE_DROP]), &[3, 5], &[]);
    let prices = decision_prices_at(&state, AI);
    let capped = listed_lanes(&state, &candidate_actions(&state, AI, &prices));
    assert_eq!(capped.len(), AI_SEARCH.zone_variants as usize, "{capped:?}");
    assert_eq!(capped[0], 4, "the one lane that heals both: {capped:?}");
    let root = listed_lanes(&state, &root_candidate_actions(&state, AI, &prices));
    assert_eq!(root[0], 4, "{root:?}");
    // With no price the lanes come as they stand, and lanes 2 and 4 are one placement.
    let unpriced = listed_lanes(&state, &root_candidate_actions(&state, AI, Prices::NONE));
    assert_eq!(unpriced, [1, 2, 3, 5]);
}

#[test]
fn r10126001_a_replay_offers_the_lane_the_search_chose() {
    let state = scene(json!([MENDER, ONE_DROP]), &[5], &[]);
    let prices = decision_prices_at(&state, AI);
    let one_drop = held(&state, ONE_DROP);
    let first = root_candidate_actions(&state, AI, &prices)
        .into_iter()
        .find(|action| set_lane(action, &one_drop).is_some())
        .expect("the one-drop is offered");
    let mender = held(&state, MENDER);
    let then = candidate_actions(&act(&state, AI, first.clone()), AI, &prices)
        .into_iter()
        .find(|action| set_lane(action, &mender).is_some())
        .expect("Mender is offered");
    assert!(matches!(set_lane(&then, &mender), Some(4 | 5)), "{then:?}");
    let line = [first, then];
    let replay = |prices: &Prices| {
        replay_line(
            &state,
            AI,
            &line,
            &budget_counter(),
            None,
            prices,
            ReplayFill::OFF,
        )
        .expect("the counter pays")
    };
    assert!(!replay(&prices).cut, "the search's own lane is offered");
    assert!(
        replay(Prices::NONE).cut,
        "in lane order the cap leaves lane 5 out, so the scene tests the read"
    );
}

#[test]
fn r10126001_hard_sets_mender_where_the_heal_is_worth_most() {
    for (hurt, wanted) in [
        (&[5][..], &[4, 5][..]),
        (&[4, 5][..], &[4, 5][..]),
        (&[3, 5][..], &[4][..]),
        (&[1][..], &[1, 2][..]),
    ] {
        let state = scene(json!([MENDER, ONE_DROP]), hurt, &[]);
        let mender = held(&state, MENDER);
        for seed in SEEDS {
            let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng(seed, 0)));
            let lane = turn
                .actions
                .iter()
                .find_map(|action| set_lane(&action.body, &mender));
            assert!(
                lane.is_some_and(|lane| wanted.contains(&lane)),
                "hurt in {hurt:?}, seed {seed}: set in {lane:?}, not one of {wanted:?}"
            );
        }
    }
}
