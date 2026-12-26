//! R7054000: the AI puts an enemy alternative win within one turn's reach out of reach. Each scene's control
//! has the threshold one point higher, past reach, where the AI takes the value line instead.

use jackioh_ai::{AI_BUDGET, AI_EVAL, AiOptions, play_ai_turn};
use jackioh_engine::testkit::{
    AltWinCondition, GameState, HERO_HEALTH, MAX_MANA, ModifierExpiry, ModifierKind, PlayerId,
    PlayerModifier, active_units_of, board_totals, create_rng, json,
};

use super::support::{AI, HUMAN, register_cards, scenario, trace};

const VANILLA: &str = "core-008"; // Mr. Vanilla
const FILLER: &str = "core-005"; // Stockpile
const ECLIPSE: &str = "core-035"; // Lunar Eclipse
const BIG: &str = "stand-in (5) 8/8";
const SMALL: &str = "stand-in (1) 2/2";
const WALL: &str = "stand-in (4) 2/12";
const STRIKER: &str = "stand-in (5) 10/2";

/// p1's turn by which both seats have started `MAX_MANA` turns.
const CAPPED_TURN: i32 = 2 * MAX_MANA + 1;

const SEEDS: [&str; 3] = ["r7054000-a", "r7054000-b", "r7054000-c"];

fn holding(mut state: GameState, condition: AltWinCondition, threshold: i32) -> GameState {
    state.players[HUMAN].mods.push(PlayerModifier {
        id: "m7054".to_string(),
        expiry: ModifierExpiry::Never,
        kind: ModifierKind::AltWin { condition, threshold },
    });
    for player in [AI, HUMAN] {
        assert_eq!(
            state.players[player].mana.max, MAX_MANA,
            "setup: {player:?} is at the cap"
        );
    }
    state
}

fn board_reach() -> i32 {
    (AI_EVAL.alt_win_reach_board * f64::from(MAX_MANA)).floor() as i32
}

fn health_reach() -> i32 {
    (AI_EVAL.alt_win_reach_health * f64::from(MAX_MANA)).floor() as i32
}

fn lesser_total(state: &GameState) -> i32 {
    let (attack, health) = board_totals(state, HUMAN);
    attack.min(health)
}

fn threshold(state: &GameState) -> i32 {
    state.players[HUMAN]
        .mods
        .iter()
        .find_map(|held| match held.kind {
            ModifierKind::AltWin { threshold, .. } => Some(threshold),
            _ => None,
        })
        .expect("the enemy holds the win")
}

/// Lunar Eclipse or an 8/8 (one play) against Mr. Vanilla and a 2/2, a lesser total of 6.
fn board_scene(past: i32) -> GameState {
    register_cards();
    let s = scenario(json!({
        "seed": "r7054000-board",
        "turn": CAPPED_TURN,
        "p1": { "hand": [ECLIPSE, BIG], "library": [FILLER, FILLER, FILLER] },
        "p2": { "field": [VANILLA, SMALL], "library": [FILLER, FILLER, FILLER] },
    }));
    let state = s.state().clone();
    let at = lesser_total(&state) + board_reach() + past;
    holding(state, AltWinCondition::Board, at)
}

/// A ready 2/12: 2 face damage, or a trade into a 10/2 it survives.
fn health_scene(past: i32) -> GameState {
    register_cards();
    let s = scenario(json!({
        "seed": "r7054000-health",
        "turn": CAPPED_TURN,
        "p1": { "field": [WALL], "library": [FILLER, FILLER, FILLER] },
        "p2": { "field": [STRIKER], "library": [FILLER, FILLER, FILLER] },
    }));
    let state = s.state().clone();
    assert_eq!(
        state.players[HUMAN].hero.health, HERO_HEALTH,
        "setup: the enemy hero is at full health"
    );
    holding(
        state,
        AltWinCondition::Health,
        HERO_HEALTH + health_reach() + past,
    )
}

fn ai_turn(start: &GameState, seed: &str) -> (GameState, String) {
    let mut options = AiOptions::with_budget(create_rng(seed, 0), AI_BUDGET);
    let turn = play_ai_turn(start, AI, &mut options);
    (turn.state.clone(), trace(&turn))
}

fn on_field(state: &GameState, player: PlayerId, def_id: &str) -> bool {
    active_units_of(state, player)
        .iter()
        .any(|unit| unit.def_id == def_id)
}

#[test]
fn r7054000_the_ai_removes_the_unit_that_brings_a_board_win_into_reach() {
    let start = board_scene(0);
    for seed in SEEDS {
        let (end, line) = ai_turn(&start, seed);
        assert!(
            threshold(&end) - lesser_total(&end) > board_reach(),
            "on {seed} the board win stayed in reach: {line}"
        );
        assert!(
            !on_field(&end, AI, BIG),
            "on {seed} the AI played the 8/8 instead: {line}"
        );
    }
}

#[test]
fn r7054000_one_point_past_reach_the_ai_takes_the_board_value_line() {
    let start = board_scene(1);
    for seed in SEEDS {
        let (end, line) = ai_turn(&start, seed);
        assert!(
            on_field(&end, AI, BIG),
            "on {seed} the AI left the 8/8 in hand: {line}"
        );
        assert_eq!(
            lesser_total(&end),
            lesser_total(&start),
            "on {seed} the AI spent its turn on the enemy board: {line}"
        );
    }
}

#[test]
fn r7054000_the_ai_goes_face_to_put_a_health_win_out_of_reach() {
    let start = health_scene(0);
    for seed in SEEDS {
        let (end, line) = ai_turn(&start, seed);
        assert!(
            threshold(&end) - end.players[HUMAN].hero.health > health_reach(),
            "on {seed} the health win stayed in reach: {line}"
        );
        assert!(
            on_field(&end, HUMAN, STRIKER),
            "on {seed} the AI traded instead: {line}"
        );
    }
}

#[test]
fn r7054000_one_point_past_reach_the_ai_trades_instead() {
    let start = health_scene(1);
    for seed in SEEDS {
        let (end, line) = ai_turn(&start, seed);
        assert!(
            !on_field(&end, HUMAN, STRIKER),
            "on {seed} the AI left the 10/2 standing: {line}"
        );
        assert_eq!(
            end.players[HUMAN].hero.health, HERO_HEALTH,
            "on {seed} the AI went face: {line}"
        );
    }
}
