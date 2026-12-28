//! R8352004, R8352005: the judge, over hand-built puzzles on the real catalog: one per goal with a winning
//! and a losing log, each judged under the build's catalog and under the newest carried version.

use super::*;
use jackioh_engine::catalog::catalog_version;
use jackioh_engine::puzzle::build_puzzle_game;
use jackioh_engine::reduce::legal_actions;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{ActionBody, PlayerId, Row, Selection};
use jackioh_engine::zones::card_at;
use serde_json::json;

/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";
/// Classic #3, Book of Heal: "Heal a target {heal}." for 1.
const HEAL: &str = "classic-003";
/// Training Grounds #31, Level Up!: a Field Spell, "After a friendly Unit attacks, if it destroyed an enemy Unit, it
/// becomes Radiant."
const LEVEL_UP: &str = "traininggrounds-031";
/// Vainglorious #204, Fireball: "Deal {damage} damage." (6) for 2.
const FIREBALL: &str = "vainglorious-204";

fn puzzle(goal: Goal, position: serde_json::Value) -> Puzzle {
    jackioh_cards::register_all();
    Puzzle {
        id: format!("test-{goal:?}"),
        catalog_version: catalog_version().to_string(),
        generator_version: 1,
        policy_version: PuzzlePolicy::V1,
        tier: Tier::Easy,
        goal,
        position: serde_json::from_value(position).expect("a position"),
        rating: 1000,
        solution: None,
    }
}

/// The newest version the build carries (R767000).
fn carried() -> String {
    jackioh_cards::register_all();
    jackioh_cards::carried_versions()
        .last()
        .expect("the build carries an older version")
        .to_string()
}

/// The puzzle's opening state, to read instance ids from.
fn opening(puzzle: &Puzzle) -> GameState {
    build_puzzle_game(&puzzle.position, puzzle.stop()).expect("the position builds")
}

fn act(body: ActionBody) -> Action {
    act_as(body, PlayerId::P1)
}

/// The body's JSON as its nonce: distinct moves, distinct nonces.
fn act_as(body: ActionBody, player: PlayerId) -> Action {
    let nonce = serde_json::to_string(&body).unwrap_or_default();
    Action::new(body, player, nonce)
}

fn unit_id(state: &GameState, player: PlayerId, lane: i32) -> String {
    card_at(
        state,
        jackioh_engine::zones::ZoneSlot {
            player,
            row: Row::Units,
            lane,
        },
    )
    .expect("a unit in that lane")
    .id
    .clone()
}

fn attack(state: &GameState, lane: i32, target: String) -> Action {
    act(ActionBody::Attack {
        attacker_id: unit_id(state, PlayerId::P1, lane),
        target_id: target,
    })
}

fn end_turn() -> Action {
    act(ActionBody::EndTurn)
}

/// Each log judged under the build's catalog and under the newest carried one, to `solved`.
fn holds(puzzle: &Puzzle, log: &[Action], solved: bool) {
    for version in [catalog_version().to_string(), carried()] {
        let mut under = puzzle.clone();
        under.catalog_version = version.clone();
        let verdict = judge(&under, log);
        assert_eq!(
            verdict.solved, solved,
            "{:?} under {version}: {}",
            puzzle.goal, verdict.reason
        );
        assert!(verdict.final_hash.is_some(), "{version}");
    }
}

fn lethal_puzzle(goal: Goal) -> Puzzle {
    puzzle(
        goal,
        json!({
            "seed": "r8352004-lethal", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "health": 4 },
        }),
    )
}

#[test]
fn r8352004_each_goal_wins_and_loses() {
    // Lethal and Win: the 4/4 at the 4-health hero, or a turn passed.
    for goal in [Goal::Lethal, Goal::Win] {
        let lethal = lethal_puzzle(goal);
        let start = opening(&lethal);
        holds(&lethal, &[attack(&start, 1, "hero-p2".to_string())], true);
        holds(&lethal, &[end_turn()], false);
    }

    // ClearBoard: the 4/4 trades into the hurt enemy unit, then Submit.
    let clear = puzzle(
        Goal::ClearBoard,
        json!({
            "seed": "r8352004-clear", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 2, "damage": 2 }] },
        }),
    );
    let start = opening(&clear);
    let enemy = unit_id(&start, PlayerId::P2, 2);
    holds(&clear, &[attack(&start, 1, enemy), end_turn()], true);
    holds(&clear, &[end_turn()], false);

    // Survive: the 4/4 trades with the enemy's before it can swing at a 4-health hero.
    let survive = puzzle(
        Goal::Survive,
        json!({
            "seed": "r8352004-survive", "turn": 9, "active": "p1",
            "p1": { "health": 4, "field": [VANILLA] },
            "p2": { "field": [VANILLA] },
        }),
    );
    let start = opening(&survive);
    let enemy = unit_id(&start, PlayerId::P2, 1);
    holds(&survive, &[attack(&start, 1, enemy), end_turn()], true);
    holds(&survive, &[end_turn()], false);

    // ReachHealth: Book of Heal on the solver's own hero.
    let reach = puzzle(
        Goal::ReachHealth { n: 21 },
        json!({
            "seed": "r8352004-reach", "turn": 9, "active": "p1",
            "p1": { "health": 20, "hand": [HEAL], "mana": 1 },
            "p2": {},
        }),
    );
    let start = opening(&reach);
    let heal = legal_actions(&start, PlayerId::P1)
        .into_iter()
        .find(|body| {
            matches!(body, ActionBody::Play { targets: Some(targets), .. }
                if targets.contains(&Selection::Hero { player: PlayerId::P1 }))
        })
        .expect("Book of Heal may target its caster's hero");
    holds(&reach, &[act(heal), end_turn()], true);
    holds(&reach, &[end_turn()], false);

    // Mirror: a second 4/4 played beside the first matches the enemy's two.
    let mirror = puzzle(
        Goal::Mirror,
        json!({
            "seed": "r8352004-mirror", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA], "hand": [VANILLA], "mana": 1 },
            "p2": { "field": [VANILLA, VANILLA] },
        }),
    );
    let start = opening(&mirror);
    let play = legal_actions(&start, PlayerId::P1)
        .into_iter()
        .find(|body| matches!(body, ActionBody::Play { zone: Some(zone), .. } if zone.lane == 2))
        .expect("Mr. Vanilla may be played in lane 2");
    holds(&mirror, &[act(play), end_turn()], true);
    holds(&mirror, &[end_turn()], false);
}

#[test]
fn r8352004_lethal_mid_turn_solves() {
    let lethal = lethal_puzzle(Goal::Lethal);
    let start = opening(&lethal);
    let verdict = judge(&lethal, &[attack(&start, 1, "hero-p2".to_string())]);
    assert!(verdict.solved, "{}", verdict.reason);
    // The game ended at the attack: a move after it is refused.
    let late = judge(&lethal, &[attack(&start, 1, "hero-p2".to_string()), end_turn()]);
    assert!(!late.solved);
    assert!(late.reason.contains("after the game ended"), "{}", late.reason);
}

/// The 4/4 into an enemy 4/4 with `backrow` beside the solver's, judged as `goal`.
fn trade(goal: Goal, backrow: serde_json::Value, solved: bool) {
    let board = puzzle(
        goal,
        json!({
            "seed": "r9689001-trade", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA], "backrow": backrow },
            "p2": { "field": [{ "def": VANILLA, "lane": 2 }] },
        }),
    );
    let start = opening(&board);
    let enemy = unit_id(&start, PlayerId::P2, 2);
    holds(&board, &[attack(&start, 1, enemy), end_turn()], solved);
    holds(&board, &[end_turn()], false);
}

#[test]
fn r9689001_clear_all_leaves_nothing_of_either_side() {
    // Both die: nothing is left.
    trade(Goal::ClearAll, json!([]), true);
    // The solver's own Field Spell, then its own Unit, is a permanent as much as the enemy's.
    trade(Goal::ClearAll, json!([LEVEL_UP]), false);
    let last = puzzle(
        Goal::ClearAll,
        json!({
            "seed": "r9689001-own", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": {},
        }),
    );
    holds(&last, &[end_turn()], false);
    // Clear board asks for the enemy's Units alone.
    trade(Goal::ClearBoard, json!([LEVEL_UP]), true);
}

#[test]
fn r8352004_killing_your_own_hero_fails() {
    // A conceded game is the solver's hero lost; every goal fails, Survive and Win included.
    for goal in [
        Goal::Lethal,
        Goal::Win,
        Goal::Survive,
        Goal::ClearBoard,
        Goal::ReachHealth { n: 1 },
    ] {
        let lethal = lethal_puzzle(goal);
        let verdict = judge(&lethal, &[act(ActionBody::Concede)]);
        assert!(!verdict.solved, "{goal:?}");
        assert!(
            verdict.reason.contains("hero was lost"),
            "{goal:?}: {}",
            verdict.reason
        );
    }
    // Fireball at the solver's own 5-health hero: lost, whatever the goal.
    for goal in [
        Goal::Lethal,
        Goal::Win,
        Goal::ClearBoard,
        Goal::ClearAll,
        Goal::ReachHealth { n: 1 },
    ] {
        let burn = puzzle(
            goal,
            json!({
                "seed": "r8352004-fireball", "turn": 9, "active": "p1",
                "p1": { "health": 5, "hand": [FIREBALL], "mana": 2 },
                "p2": { "health": 6 },
            }),
        );
        let start = opening(&burn);
        let at_self = legal_actions(&start, PlayerId::P1)
            .into_iter()
            .find(|body| {
                matches!(body, ActionBody::Play { targets: Some(targets), .. }
                    if targets.contains(&Selection::Hero { player: PlayerId::P1 }))
            })
            .expect("Fireball may target its caster's hero");
        let verdict = judge(&burn, &[act(at_self)]);
        assert!(!verdict.solved, "{goal:?}");
        assert!(
            verdict.reason.contains("hero was lost"),
            "{goal:?}: {}",
            verdict.reason
        );
    }
    // And the enemy's swing at a 1-health solver in Survive.
    let survive = puzzle(
        Goal::Survive,
        json!({
            "seed": "r8352004-own-hero", "turn": 9, "active": "p1",
            "p1": { "health": 1 },
            "p2": { "field": [VANILLA] },
        }),
    );
    let verdict = judge(&survive, &[end_turn()]);
    assert!(!verdict.solved);
    assert!(verdict.reason.contains("hero was lost"), "{}", verdict.reason);
}

#[test]
fn r8352004_an_enemy_seat_or_system_action_fails() {
    let lethal = lethal_puzzle(Goal::Win);
    // The enemy's concession would hand the solver a win: refused.
    let enemy = judge(&lethal, &[act_as(ActionBody::Concede, PlayerId::P2)]);
    assert!(!enemy.solved);
    assert!(enemy.reason.contains("not the solver's"), "{}", enemy.reason);
    // So would the enemy's disconnect running out.
    let system = judge(
        &lethal,
        &[act(ActionBody::DisconnectExpired { player: PlayerId::P2 })],
    );
    assert!(!system.solved);
    assert!(
        system.reason.contains("no move a puzzle takes"),
        "{}",
        system.reason
    );
    // A refused move fails the log.
    let refused = judge(
        &lethal,
        &[act(ActionBody::Attack {
            attacker_id: "c999".to_string(),
            target_id: "hero-p2".to_string(),
        })],
    );
    assert!(!refused.solved);
    assert!(refused.reason.contains("was refused"), "{}", refused.reason);
    // A version the build neither is nor carries is refused before anything is built.
    let mut unknown = lethal.clone();
    unknown.catalog_version = "v0.0.0-never".to_string();
    let verdict = judge(&unknown, &[]);
    assert!(!verdict.solved && verdict.final_hash.is_none());
    assert!(verdict.reason.contains("earlier_patch"), "{}", verdict.reason);
    // Too long a log is refused unread.
    let long = vec![end_turn(); crate::config::PUZZLE_LOG_MAX_ACTIONS + 1];
    assert!(!judge(&lethal, &long).solved);
}

#[test]
fn r8352004_the_solution_reaches_its_final_hash() {
    let mut lethal = lethal_puzzle(Goal::Lethal);
    let start = opening(&lethal);
    let log = vec![attack(&start, 1, "hero-p2".to_string())];
    let verdict = judge(&lethal, &log);
    let final_hash = verdict.final_hash.clone().expect("a hash");
    lethal.solution = Some(PuzzleSolution {
        log: log.clone(),
        final_hash: final_hash.clone(),
    });
    let again = judge(&lethal, &lethal.solution.as_ref().expect("set").log);
    assert_eq!(again.final_hash, Some(final_hash));
    // The solution serializes only when set, so a puzzle sent without it carries no `solution` key.
    let shown = serde_json::to_value(Puzzle {
        solution: None,
        ..lethal.clone()
    })
    .expect("serializes");
    assert!(shown.get("solution").is_none());
    assert!(
        serde_json::to_value(&lethal)
            .expect("serializes")
            .get("solution")
            .is_some()
    );
    let back: Puzzle =
        serde_json::from_value(serde_json::to_value(&lethal).expect("serializes")).expect("parses");
    assert_eq!(back, lethal);
}

#[test]
fn r8352005_mirror_compares_the_named_fields() {
    // Equal but for damage: no mirror.
    let hurt = puzzle(
        Goal::Mirror,
        json!({
            "seed": "r8352005-damage", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "damage": 1 }] },
        }),
    );
    assert!(!judge(&hurt, &[end_turn()]).solved);
    // Equal but for Radiant: no mirror.
    let radiant = puzzle(
        Goal::Mirror,
        json!({
            "seed": "r8352005-radiant", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "radiant": true }] },
        }),
    );
    assert!(!judge(&radiant, &[end_turn()]).solved);
    // Equal but for position: no mirror.
    let defense = puzzle(
        Goal::Mirror,
        json!({
            "seed": "r8352005-position", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "position": "DEF" }] },
        }),
    );
    assert!(!judge(&defense, &[end_turn()]).solved);
    // A lane off: no mirror.
    let shifted = puzzle(
        Goal::Mirror,
        json!({
            "seed": "r8352005-lane", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 2 }] },
        }),
    );
    assert!(!judge(&shifted, &[end_turn()]).solved);
    // Sickness and exertion are not compared: a sick, spent unit mirrors a ready one.
    let same = puzzle(
        Goal::Mirror,
        json!({
            "seed": "r8352005-same", "turn": 9, "active": "p1",
            "p1": { "field": [{ "def": VANILLA, "sick": true, "attacked": true }] },
            "p2": { "field": [VANILLA] },
        }),
    );
    let verdict = judge(&same, &[end_turn()]);
    assert!(verdict.solved, "{}", verdict.reason);
    // Two empty rows do not count.
    let empty = puzzle(
        Goal::Mirror,
        json!({ "seed": "r8352005-empty", "turn": 9, "active": "p1" }),
    );
    assert!(!judge(&empty, &[end_turn()]).solved);
}
