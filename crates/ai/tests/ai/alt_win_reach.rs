//! R7054000 (issue #7054): the AI reads an enemy alternative win whose shortfall is within one turn's public
//! reach as a lethal threat (`evaluate.rs`'s `alt_win_in_reach`), so it spends its turn putting the win out
//! of reach. Each scene has a control: the same position with the threshold one point higher, so the
//! shortfall is one past reach in every read, where the AI takes the value line instead. Only the cliff
//! differs between the two, since `decide` reads `AI_EVAL` and takes no weights of its own. Both seats are at
//! the crystal cap, so every read (the beam's, the closed line's and the reply's) sees the enemy's next turn
//! bring `MAX_MANA` crystals.

use jackioh_ai::{AI_BUDGET, AI_EVAL, AiOptions, play_ai_turn};
use jackioh_engine::testkit::{
    AltWinCondition, GameState, HERO_HEALTH, MAX_MANA, ModifierExpiry, ModifierKind, PlayerId,
    PlayerModifier, active_units_of, board_totals, create_rng, json,
};

use super::support::{AI, HUMAN, register_cards, scenario, trace};

const VANILLA: &str = "core-008"; // Mr. Vanilla
const FILLER: &str = "core-005"; // Stockpile
const ECLIPSE: &str = "core-035"; // Lunar Eclipse
/// The board scene's value line: a body worth far more than what the removal takes off the enemy.
const BIG: &str = "stand-in (4) 8/8";
/// The enemy's second unit in the board scene, which brings its board win into reach.
const SMALL: &str = "stand-in (1) 2/2";
/// The health scene's attacker: 2 damage puts the win out of reach, and it survives the trade.
const WALL: &str = "stand-in (4) 2/12";
/// The enemy's unit in the health scene, the trade the AI makes when the win is out of reach.
const STRIKER: &str = "stand-in (5) 10/2";

const SEEDS: [&str; 3] = ["r7054000-a", "r7054000-b", "r7054000-c"];

/// `state` with the enemy holding an alternative win (Meditative #20's `AltWin`), both seats at the cap.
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

/// The enemy's reach next turn for a board win, at the cap.
fn board_reach() -> i32 {
    (AI_EVAL.alt_win_reach_board * f64::from(MAX_MANA)).floor() as i32
}

/// The enemy's reach next turn for a health win, at the cap.
fn health_reach() -> i32 {
    (AI_EVAL.alt_win_reach_health * f64::from(MAX_MANA)).floor() as i32
}

/// The enemy's lesser acting-Unit total (R849).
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

/// The AI's turn with Lunar Eclipse and an 8/8 for four in hand, four crystals (one play or the other) and
/// an empty field, so the enemy's reply has nothing to attack into that would move its totals; the enemy
/// holds Mr. Vanilla and a 2/2, a lesser total of 6, and a board win `past` points beyond its reach.
fn board_scene(past: i32) -> GameState {
    register_cards();
    let s = scenario(json!({
        "seed": "r7054000-board",
        "p1": { "hand": [ECLIPSE, BIG], "library": [FILLER, FILLER, FILLER] },
        "p2": { "field": [VANILLA, SMALL], "library": [FILLER, FILLER, FILLER] },
    }));
    let state = s.state().clone();
    let at = lesser_total(&state) + board_reach() + past;
    holding(state, AltWinCondition::Board, at)
}

/// The AI's turn with a ready 2/12 and nothing in hand, against a 10/2 it can trade into and survive; the
/// enemy hero, at full health, holds a health win `past` points beyond its reach.
fn health_scene(past: i32) -> GameState {
    register_cards();
    let s = scenario(json!({
        "seed": "r7054000-health",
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

/// The AI's whole turn from `start` at `AI_BUDGET`, and its trace.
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
