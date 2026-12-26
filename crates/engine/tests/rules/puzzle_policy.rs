//! R8352002: policy v1 (§17.3), its choices pinned on fixed positions.

use jackioh_engine::puzzle::{PuzzlePolicy, PuzzleStop, build_puzzle_game};
use jackioh_engine::subsystems::puzzle_policy;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::{unit_def, vanilla_catalog};
use crate::rules::fixtures::harness::both;

/// 1/9 Taunt.
const WALL: &str = "pv-wall";
/// 3/3 that can't attack.
const IDLER: &str = "pv-idler";
/// Start of turn: summon a Rush token and a plain 2/2 beside it.
const CALLER: &str = "pv-caller";
/// 1/1; attacking, asks its controller to choose one: 1 or 2 to the solver.
const ASKER: &str = "pv-asker";
/// 0/5 Taunt; attacked, asks its controller (off turn) to choose one: 1 or 2 to the enemy.
const WATCHER: &str = "pv-watcher";
/// 0/5; at its controller's start of turn, that turn ends after one more action (R456's rider).
const TEMPO: &str = "pv-tempo";
/// 1/1; attacking, freezes its controller's hero (R7767007).
const FROST: &str = "pv-frost";
const RUSH_TOKEN: &str = "fx-token-rush";

const V1: PuzzleStop = PuzzleStop::AfterEnemyTurn {
    policy: PuzzlePolicy::V1,
};

fn hit_solver(amount: i32) -> Effect {
    jackioh_engine::effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn ask(step: &str) -> Effect {
    jackioh_engine::effects::choose_mode(json_as(json!({ "options": ["one", "two"], "step": step })))
}

/// The answer's option, wherever the resume reads it.
fn answered_two(ctx: &EffectContext) -> bool {
    ctx.modes.iter().any(|mode| mode == "two")
        || ctx.targets.contains(&Selection::Mode {
            option: "two".to_string(),
        })
}

fn setup() {
    let mut defs = vanilla_catalog(2 * DECK_SIZE, 1);
    for def in [
        unit_def(
            970,
            json!({ "id": WALL, "name": "Policy Wall", "attack": 1, "health": 9, "keywords": [{ "kind": "Taunt" }] }),
        ),
        unit_def(
            971,
            json!({ "id": IDLER, "name": "Policy Idler", "attack": 3, "health": 3, "keywords": [{ "kind": "Can't attack" }] }),
        ),
        unit_def(
            972,
            json!({ "id": CALLER, "name": "Policy Caller", "attack": 0, "health": 5 }),
        ),
        unit_def(
            973,
            json!({ "id": ASKER, "name": "Policy Asker", "attack": 1, "health": 1 }),
        ),
        unit_def(
            974,
            json!({ "id": WATCHER, "name": "Policy Watcher", "attack": 0, "health": 5, "keywords": [{ "kind": "Taunt" }] }),
        ),
        unit_def(
            975,
            json!({ "id": TEMPO, "name": "Policy Tempo", "attack": 0, "health": 5 }),
        ),
        unit_def(
            976,
            json!({ "id": FROST, "name": "Policy Frost", "attack": 1, "health": 1 }),
        ),
    ] {
        defs.insert(def.id.clone(), def);
    }
    register_catalog(defs);
    let mut scripts: IndexMap<String, CardScripts> = IndexMap::new();
    scripts.insert(
        CALLER.to_string(),
        both(Script {
            start_of_turn: Some(hook(|_ctx| {
                vec![
                    jackioh_engine::effects::summon(json_as(json!({ "defId": RUSH_TOKEN }))),
                    jackioh_engine::effects::summon(json_as(json!({ "defId": "fx-1" }))),
                ]
            })),
            ..Script::default()
        }),
    );
    let mut asker_resume: IndexMap<&'static str, Hook> = IndexMap::new();
    asker_resume.insert(
        "picked",
        hook(|ctx| vec![hit_solver(if answered_two(ctx) { 2 } else { 1 })]),
    );
    scripts.insert(
        ASKER.to_string(),
        both(Script {
            when_attacks: Some(hook(|_ctx| vec![ask("picked")])),
            resume: asker_resume,
            ..Script::default()
        }),
    );
    let mut watcher_resume: IndexMap<&'static str, Hook> = IndexMap::new();
    watcher_resume.insert(
        "seen",
        hook(|ctx| {
            let amount = if answered_two(ctx) { 2 } else { 1 };
            vec![jackioh_engine::effects::damage(json_as(
                json!({ "to": { "of": "enemyHero" }, "amount": amount }),
            ))]
        }),
    );
    scripts.insert(
        WATCHER.to_string(),
        both(Script {
            ally_attacked: Some(hook(|_ctx| vec![ask("seen")])),
            resume: watcher_resume,
            ..Script::default()
        }),
    );
    scripts.insert(
        TEMPO.to_string(),
        both(Script {
            start_of_turn: Some(hook(|_ctx| {
                vec![jackioh_engine::effects::end_turn_after_actions(json_as(
                    json!({ "actions": 1 }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        FROST.to_string(),
        both(Script {
            when_attacks: Some(hook(|_ctx| {
                vec![jackioh_engine::effects::freeze_hero(json_as(json!({})))]
            })),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

fn puzzle(value: Value) -> GameState {
    setup();
    let mut base = json!({ "seed": "r8352002", "turn": 9, "active": "p1", "p1": { "health": 40 } });
    if let (Some(base), Some(extra)) = (base.as_object_mut(), value.as_object()) {
        for (key, field) in extra {
            base.insert(key.clone(), field.clone());
        }
    }
    build_puzzle_game(&json_as(base), V1).expect("the position builds")
}

/// The enemy's turn played: its attacks in order, as (attacker's def id, target).
fn played(state: &GameState) -> (ReduceResult, Vec<(String, String)>) {
    let result = reduce(state, &Action::new(ActionBody::EndTurn, P1, "submit"));
    assert_eq!(result.error, None);
    assert_eq!(
        result.state.result.map(|result| result.reason),
        Some(GameOverReason::PuzzleSubmitted)
    );
    let attacks = result
        .events
        .iter()
        .filter_map(|event| match event {
            GameEvent::AttackDeclared {
                attacker_id,
                target_id,
                ..
            } => {
                let def = find_instance(&result.state, attacker_id)
                    .map(|card| card.def_id.clone())
                    .or_else(|| find_instance(state, attacker_id).map(|card| card.def_id.clone()))
                    .unwrap_or_else(|| attacker_id.clone());
                let target = if target_id.starts_with("hero-") {
                    target_id.clone()
                } else {
                    let lane = find_instance(&result.state, target_id)
                        .map(|card| match card.zone {
                            Zone::Field { lane, .. } => lane,
                            _ => 0,
                        })
                        .unwrap_or(0);
                    format!("lane {lane}")
                };
                Some((def, target))
            }
            _ => None,
        })
        .collect();
    (result, attacks)
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn r8352002_attacks_the_hero_in_lane_order() {
    let state = puzzle(json!({
        "p2": { "field": [{ "def": "fx-3", "lane": 3 }, { "def": "fx-1", "lane": 1 }, { "def": "fx-5", "lane": 5 }] },
    }));
    let (result, attacks) = played(&state);
    assert_eq!(
        attacks,
        pairs(&[("fx-1", "hero-p1"), ("fx-3", "hero-p1"), ("fx-5", "hero-p1")])
    );
    assert_eq!(result.state.players[P1].hero.health, 40 - 6);
    assert!(
        !result
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::CardPlayed { .. }))
    );
}

#[test]
fn r8352002_goes_through_taunt_lowest_lane_first() {
    let state = puzzle(json!({
        "p1": { "health": 40, "field": [{ "def": WALL, "lane": 4 }, { "def": WALL, "lane": 2 }, { "def": "fx-9", "lane": 1 }] },
        "p2": { "field": [{ "def": "fx-1", "lane": 1 }, { "def": "fx-2", "lane": 2 }] },
    }));
    let (result, attacks) = played(&state);
    assert_eq!(attacks, pairs(&[("fx-1", "lane 2"), ("fx-2", "lane 2")]));
    assert_eq!(result.state.players[P1].hero.health, 40);
}

#[test]
fn r8352002_defense_position_does_not_attack() {
    let state = puzzle(json!({
        "p2": { "field": [{ "def": "fx-1", "lane": 1, "position": "DEF" }, { "def": "fx-2", "lane": 2 }] },
    }));
    let (_, attacks) = played(&state);
    assert_eq!(attacks, pairs(&[("fx-2", "hero-p1")]));
}

#[test]
fn r8352002_a_unit_that_cannot_attack_waits() {
    let state = puzzle(json!({
        "p2": { "field": [{ "def": IDLER, "lane": 1 }, { "def": "fx-2", "lane": 2 }] },
    }));
    let (_, attacks) = played(&state);
    assert_eq!(attacks, pairs(&[("fx-2", "hero-p1")]));
    let idle = puzzle(
        json!({ "turn": 10, "active": "p2", "p1": { "health": 40, "field": [] }, "p2": { "field": [IDLER] } }),
    );
    assert_eq!(puzzle_policy::choose(&idle, P2, PuzzlePolicy::V1), None);
}

#[test]
fn r8352002_rush_attacks_a_sick_unit_waits() {
    let state = puzzle(json!({
        "p1": { "health": 40, "field": [{ "def": WALL, "lane": 3 }] },
        "p2": { "field": [{ "def": CALLER, "lane": 1 }] },
    }));
    let (result, attacks) = played(&state);
    assert_eq!(attacks, pairs(&[(RUSH_TOKEN, "lane 3")]));
    assert_eq!(result.state.players[P1].hero.health, 40);
    let open = puzzle(json!({ "p2": { "field": [{ "def": CALLER, "lane": 1 }] } }));
    let (_, attacks) = played(&open);
    assert_eq!(attacks, Vec::<(String, String)>::new());
}

/// The enemy's `turnCutShort`s.
fn cut_short(result: &ReduceResult) -> usize {
    result
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::TurnCutShort { player: P2, .. }))
        .count()
}

#[test]
fn r8352002_a_turn_ending_rider_ends_the_enemy_turn_after_one_attack() {
    let state = puzzle(json!({
        "p2": { "field": [{ "def": TEMPO, "lane": 1 }, { "def": "fx-1", "lane": 2 }, { "def": "fx-2", "lane": 3 }] },
    }));
    let (result, attacks) = played(&state);
    assert_eq!(attacks, pairs(&[("fx-1", "hero-p1")]));
    assert_eq!(result.state.players[P1].hero.health, 40 - 2);
    assert_eq!(cut_short(&result), 1);
}

#[test]
fn r8352002_a_hero_frozen_mid_turn_ends_the_enemy_turn() {
    let state = puzzle(json!({
        "p2": { "field": [{ "def": FROST, "lane": 1 }, { "def": "fx-2", "lane": 2 }] },
    }));
    let (result, attacks) = played(&state);
    assert_eq!(attacks, pairs(&[(FROST, "hero-p1")]));
    assert_eq!(result.state.players[P1].hero.health, 40 - 1);
    assert_eq!(cut_short(&result), 1);
}

#[test]
fn r8352002_an_off_turn_prompt_is_answered_from_the_seed() {
    let state = puzzle(json!({
        "p1": { "health": 40, "field": [{ "def": WATCHER, "lane": 2 }] },
        "p2": { "field": [{ "def": ASKER, "lane": 1 }] },
    }));
    let (result, attacks) = played(&state);
    assert_eq!(attacks, pairs(&[(ASKER, "lane 2")]));
    let answered: Vec<PlayerId> = result
        .events
        .iter()
        .filter_map(|event| match event {
            GameEvent::PromptAnswered { player, .. } => Some(*player),
            _ => None,
        })
        .collect();
    assert!(answered.contains(&P2), "{answered:?}");
    assert!(answered.contains(&P1), "{answered:?}");
    assert_eq!(result.state.pending, None);
    assert_eq!(
        (
            result.state.players[P1].hero.health,
            result.state.players[P2].hero.health
        ),
        PINNED_HEALTH
    );
    assert_eq!(hash_state(&result.state), PINNED_HASH);
}

/// The enemy answered "one" (1 to the solver), the solver "two" (2, and 1 of fatigue, to the enemy).
const PINNED_HEALTH: (i32, i32) = (39, 27);
/// That game's final hash.
const PINNED_HASH: &str = "36beaa41";
