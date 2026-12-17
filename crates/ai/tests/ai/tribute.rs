//! R7318000, R7318001: Tribute lines past the beam's width, and a card's Tribute sets in a decision's width.
//! R7203033: a Tribute X card's largest X first among its plays.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards};

/// S #74 Paragon-X: 10/1, Tribute 3, Charge, Flying, Ranged, Divine Shield, Evasive.
const PARAGON: &str = "stinkyscape-074";
/// S #115 Scornboi: 12/9, Tribute 3.
const SCORNBOI: &str = "stinkyscape-115";
/// TG #25 Trigor: 3/3, Tribute 3.
const TRIGOR: &str = "traininggrounds-025";
/// S #96 Ocean Tsunami: 6/6, Tribute 2.
const TSUNAMI: &str = "stinkyscape-096";
/// What both libraries hold: a 1/1 that costs 9.
const INERT: &str = "stand-in (9) 1/1";
/// Four cheaper Units, which outrank Paragon-X one step in.
const CHEAPER: &[&str] = &[
    "stand-in (3) 3/4",
    "stand-in (2) 2/3",
    "stand-in (1) 1/2",
    "stand-in (2) 3/2",
];

/// The AI's turn 9 with 4 mana: `hand`, its field `own` against `enemy`, the human's hero at 25.
fn scene(hand: &[&str], own: &[&str], enemy: &[&str]) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": "ai-tribute",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": hand, "field": own, "mana": 4, "library": [INERT, INERT, INERT, INERT] },
        "p2": { "hand": ["stand-in (1) 1/1"], "field": enemy, "library": [INERT, INERT, INERT, INERT] },
    }))
    .state()
    .clone();
    state.players.p2.hero.health = 25;
    state
}

fn decision(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts")
}

/// The instance id of `def_id` in the AI's hand.
fn held(state: &GameState, def_id: &str) -> String {
    state
        .players
        .p1
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .expect("the card in hand")
        .id
        .clone()
}

/// The step of the chosen line that plays `id`, with the Tribute set it pays, if it does.
fn tribute_play(line: &[ActionBody], id: &str) -> Option<(usize, Vec<String>)> {
    line.iter().enumerate().find_map(|(at, action)| match action {
        ActionBody::Play {
            instance_id,
            tributes,
            ..
        } if instance_id == id => Some((at, tributes.clone().unwrap_or_default())),
        _ => None,
    })
}

#[test]
fn r7318000_tributes_three_small_units_for_paragon_x_past_the_cheaper_plays() {
    // One step in, Paragon-X has cost a 1/3, a 3/5 and a 1/1, the cheaper plays outrank it and the beam cut
    // it. Kept past the width, its line hits at once with Charge behind the Divine Shield (the 7/7, or the
    // hero past a 4/4 and a 5/5) and keeps the 10/1.
    for enemy in [
        &["stand-in (7) 7/7"][..],
        &["stand-in (1) 0/6", "stand-in (7) 7/7"][..],
        &["stand-in (4) 4/4", "stand-in (5) 5/5"][..],
    ] {
        let mut hand = vec![PARAGON];
        hand.extend(CHEAPER);
        let state = scene(
            &hand,
            &["stand-in (1) 1/3", "stand-in (3) 3/5", "stand-in (1) 1/1"],
            enemy,
        );
        let paragon = held(&state, PARAGON);
        let chosen = decision(&state, "t1");
        let (at, tributes) = tribute_play(&chosen.line, &paragon)
            .unwrap_or_else(|| panic!("against {enemy:?} it plays Paragon-X: {:?}", chosen.line));
        assert_eq!(tributes.len(), 3, "for its three Units");
        assert!(
            chosen.line[at + 1..].iter().any(|action| matches!(
                action,
                ActionBody::Attack { attacker_id, .. } if *attacker_id == paragon
            )),
            "and attacks with it at once: {:?}",
            chosen.line
        );
    }
}

#[test]
fn r7318000_holds_paragon_x_where_its_tribute_costs_more_than_it_buys() {
    // Three big Units are worth more than the 10/1 that replaces them, and their 12 and its 10 fall short
    // of the 25 the hero has: the kept line is judged at its end.
    let mut hand = vec![PARAGON];
    hand.extend(CHEAPER);
    let state = scene(
        &hand,
        &["stand-in (5) 3/9", "stand-in (5) 4/8", "stand-in (6) 5/7"],
        &["stand-in (2) 2/2"],
    );
    let paragon = held(&state, PARAGON);
    let chosen = decision(&state, "r7318000-held");
    assert_eq!(
        tribute_play(&chosen.line, &paragon),
        None,
        "it holds Paragon-X: {:?}",
        chosen.line
    );
}

#[test]
fn r7318001_tribute_sets_do_not_scale_a_decision_budget_down() {
    // Five 1/1s and four Tribute cards: one play for each set of Units that pays each card, past the
    // reference width, where the cards held and in play are well under it.
    let state = scene(
        &[PARAGON, SCORNBOI, TRIGOR, TSUNAMI],
        &["stand-in (1) 1/1"; 5],
        &["stand-in (3) 3/3"],
    );
    let public = redact(&state, AI);
    let probe = probe_world(&public, AI, &det_ground(&public, AI));
    let candidates = candidate_actions(&probe, AI, Prices::NONE);
    let reference = AI_SEARCH.fat_reference as usize;
    let tribute_plays = candidates
        .iter()
        .filter(|action| matches!(action, ActionBody::Play { tributes: Some(set), .. } if !set.is_empty()))
        .count();
    assert!(
        candidates.len() > reference && candidates.len() - tribute_plays < reference,
        "{} candidates, {tribute_plays} of them Tribute sets",
        candidates.len()
    );
    // Counted whole, the sets would scale the budget to this (R2575000).
    let scaled = AI_BUDGET.nodes.min(AI_SEARCH.fat_budget_nodes as usize) * reference / candidates.len();
    let chosen = decision(&state, "r7318001");
    assert!(
        chosen.stats.stopped_by == StoppedBy::Exhausted && chosen.stats.nodes > scaled,
        "it searches to the end, past the {scaled} nodes a width of {} would leave it: {} nodes, {:?}",
        candidates.len(),
        chosen.stats.nodes,
        chosen.stats.stopped_by
    );
}

/// S #86 Prototype-X2: (4) 8/8, Tribute X, Cry: Discover X-1 Epic Weapons (R7203032).
const PROTOTYPE: &str = "stinkyscape-086";

/// The X each of `id`'s plays names, in the order the candidates hold them.
fn x_order(candidates: &[ActionBody], id: &str) -> Vec<i32> {
    let mut seen = Vec::new();
    for action in candidates {
        if let ActionBody::Play {
            instance_id,
            x: Some(x),
            ..
        } = action
            && instance_id == id
            && !seen.contains(x)
        {
            seen.push(*x);
        }
    }
    seen
}

#[test]
fn r7203033_prototype_x2s_largest_tribute_x_comes_first_among_its_plays() {
    // Every X costs the same (4), so the price leaves them level; the largest X, the most Weapons, goes
    // first, as a mana X card's dearest X does, not the fewest Units tributed.
    let state = scene(&[PROTOTYPE], &CHEAPER[..3], &[]);
    let id = held(&state, PROTOTYPE);
    let order = x_order(&candidate_actions(&state, AI, Prices::NONE), &id);
    assert_eq!(
        order,
        vec![3, 2, 1],
        "Prototype-X2's plays by X, in candidate order"
    );
}
