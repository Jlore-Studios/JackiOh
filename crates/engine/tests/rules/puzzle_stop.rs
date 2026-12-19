//! R8352001: the puzzle game's stop (§17.1).

use jackioh_engine::puzzle::{PuzzlePolicy, PuzzleStop, build_puzzle_game};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::{unit_def, vanilla_catalog};
use crate::rules::fixtures::harness::{both, play_random_game};

/// End of turn: 1 damage to the enemy hero.
const PING: &str = "ps-ping";
/// End of turn: Choose one; either answer deals the enemy hero 2.
const ASKER: &str = "ps-asker";

fn hit_enemy(amount: i32) -> Effect {
    jackioh_engine::effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn setup() {
    let mut defs = vanilla_catalog(2 * DECK_SIZE, 1);
    for def in [
        unit_def(960, json!({ "id": PING, "name": "Stop Pinger" })),
        unit_def(961, json!({ "id": ASKER, "name": "Stop Asker" })),
    ] {
        defs.insert(def.id.clone(), def);
    }
    register_catalog(defs);
    let mut scripts: IndexMap<String, CardScripts> = IndexMap::new();
    scripts.insert(
        PING.to_string(),
        both(Script {
            end_of_turn: Some(hook(|_ctx| vec![hit_enemy(1)])),
            ..Script::default()
        }),
    );
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert("picked", hook(|_ctx| vec![hit_enemy(2)]));
    scripts.insert(
        ASKER.to_string(),
        both(Script {
            end_of_turn: Some(hook(|_ctx| {
                vec![jackioh_engine::effects::choose_mode(json_as(
                    json!({ "options": ["left", "right"], "step": "picked" }),
                ))]
            })),
            resume,
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

fn puzzle(stop: PuzzleStop, value: Value) -> GameState {
    setup();
    let mut base = json!({ "seed": "r8352001", "turn": 9, "active": "p1" });
    if let (Some(base), Some(extra)) = (base.as_object_mut(), value.as_object()) {
        for (key, field) in extra {
            base.insert(key.clone(), field.clone());
        }
    }
    build_puzzle_game(&json_as(base), stop).expect("the position builds")
}

fn step(state: &GameState, body: ActionBody, player: PlayerId, nonce: &str) -> ReduceResult {
    let result = reduce(state, &Action::new(body, player, nonce));
    assert_eq!(result.error, None, "{nonce}");
    result
}

fn started(events: &[GameEvent]) -> Vec<PlayerId> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::TurnStarted { player, .. } => Some(*player),
            _ => None,
        })
        .collect()
}

fn submitted(state: &GameState) -> bool {
    state.result
        == Some(GameResult {
            winner: Winner::Draw,
            reason: GameOverReason::PuzzleSubmitted,
        })
}

#[test]
fn r8352001_submit_stops_after_the_end_of_turn_steps_before_the_enemy_starts() {
    let state = puzzle(
        PuzzleStop::AfterSubmit,
        json!({ "p1": { "field": [PING] }, "p2": { "library": ["fx-1", "fx-2"] } }),
    );
    let ended = step(&state, ActionBody::EndTurn, P1, "submit");
    assert!(submitted(&ended.state), "{:?}", ended.state.result);
    assert_eq!(ended.state.players[P2].hero.health, HERO_HEALTH - 1);
    assert!(
        ended
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::TurnEnded { player: P1, .. }))
    );
    assert_eq!(started(&ended.events), Vec::<PlayerId>::new());
    assert_eq!(ended.state.players[P2].library.len(), 2);
    assert_eq!((ended.state.turn, ended.state.active), (9, P1));
    let after = reduce(&ended.state, &Action::new(ActionBody::EndTurn, P1, "again"));
    assert!(after.error.is_some());
}

#[test]
fn r8352001_a_paused_end_of_turn_still_stops() {
    let state = puzzle(PuzzleStop::AfterSubmit, json!({ "p1": { "field": [ASKER] } }));
    let paused = step(&state, ActionBody::EndTurn, P1, "submit");
    assert_eq!(paused.state.result, None);
    assert_eq!(
        paused.state.pending.as_ref().map(|pending| pending.player_id),
        Some(P1)
    );
    let answer = legal_actions(&paused.state, P1)
        .into_iter()
        .find(|body| matches!(body, ActionBody::Answer { .. }))
        .expect("the end of turn asks the solver");
    let ended = step(&paused.state, answer, P1, "answer");
    assert!(submitted(&ended.state), "{:?}", ended.state.result);
    assert_eq!(ended.state.players[P2].hero.health, HERO_HEALTH - 2);
    assert_eq!(started(&ended.events), Vec::<PlayerId>::new());
}

#[test]
fn r8352001_after_enemy_turn_plays_policy_v1_and_stops_before_your_turn() {
    let state = puzzle(
        PuzzleStop::AfterEnemyTurn {
            policy: PuzzlePolicy::V1,
        },
        json!({
            "p1": { "health": 10, "library": ["fx-1"] },
            "p2": { "field": ["fx-2"], "library": ["fx-3"] },
        }),
    );
    let ended = step(&state, ActionBody::EndTurn, P1, "submit");
    assert!(submitted(&ended.state), "{:?}", ended.state.result);
    assert_eq!(started(&ended.events), vec![P2]);
    assert_eq!(ended.state.players[P1].hero.health, 8);
    assert_eq!(ended.state.players[P1].library.len(), 1);
    assert_eq!((ended.state.turn, ended.state.active), (10, P2));
    assert!(
        ended
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::TurnEnded { player: P2, .. }))
    );
}

#[test]
fn r8352001_no_extra_turn_no_turn_cap_no_auto_end() {
    let survive = PuzzleStop::AfterEnemyTurn {
        policy: PuzzlePolicy::V1,
    };
    let state = puzzle(survive, json!({ "turn": TURN_CAP_PLAYER_TURNS - 1 }));
    let ended = step(&state, ActionBody::EndTurn, P1, "submit");
    assert!(submitted(&ended.state), "{:?}", ended.state.result);
    assert_eq!(ended.state.turn, TURN_CAP_PLAYER_TURNS);

    let mut owed = puzzle(survive, json!({}));
    owed.players[P1].extra_turns = Some(1);
    let ended = step(&owed, ActionBody::EndTurn, P1, "submit");
    assert_eq!(started(&ended.events), vec![P2]);
    assert!(submitted(&ended.state));

    let state = puzzle(PuzzleStop::AfterSubmit, json!({ "p1": { "field": ["fx-1"] } }));
    assert_eq!(state.players[P1].auto_end_turn, Some(false));
    assert_eq!(state.players[P2].auto_end_turn, Some(false));
    let refused = reduce(
        &state,
        &Action::new(ActionBody::SetAutoEndTurn { enabled: true }, P1, "auto"),
    );
    assert!(refused.error.is_some());
    let unit = card_at(
        &state,
        ZoneSlot {
            player: P1,
            row: Row::Units,
            lane: 1,
        },
    )
    .expect("the unit")
    .id
    .clone();
    let swung = step(
        &state,
        ActionBody::Attack {
            attacker_id: unit,
            target_id: "hero-p2".to_string(),
        },
        P1,
        "swing",
    );
    assert_eq!(swung.state.result, None);
    assert_eq!((swung.state.active, swung.state.phase), (P1, Phase::Main));
}

#[test]
fn r8352001_a_game_without_puzzle_hashes_as_before() {
    // This game's hash at a6bbce006, before puzzles.
    let game = play_random_game("r8352001-golden", None);
    assert_eq!(game.state.puzzle, None);
    assert_eq!(game.log.len(), 224);
    assert_eq!(hash_state(&game.state), "6cc30e16");
}
