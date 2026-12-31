//! §17.4, R8353000–R8353003: the solver over hand-built positions on the real catalog, each with a known
//! answer, and its keys over hand-changed states.

use super::*;
use crate::config::{
    SOLVER_LANE_KEYWORDS, SOLVER_LANE_WORDS, SOLVER_NODES_EASY, SOLVER_ORDER_SAMPLES, SOLVER_SOLUTION_CAP,
};
use jackioh_engine::catalog::catalog_version;
use jackioh_engine::puzzle::{PuzzleStop, build_puzzle_game};
use jackioh_engine::reduce::{legal_actions, reduce};
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{ActionBody, KeywordKind, PlayerId};
use serde_json::json;
use std::collections::BTreeSet;

/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";
/// PB #18, Pressure Vessel: "Death: Deal {damage} damage to both heroes and all Units."
const PRESSURE_VESSEL: &str = "puzzlebox-018";
/// PB #20, Short Fuse: "Trigger a Unit's Death." for 1.
const SHORT_FUSE: &str = "puzzlebox-020";
/// IA #145, Packet Filter: a 1-cost 1/4 with Taunt.
const PACKET_FILTER: &str = "infiniteassault-145";
/// Vainglorious #204, Fireball: "Deal {damage} damage." (6) for 2.
const FIREBALL: &str = "vainglorious-204";
/// Vainglorious #205, Pyro Blast: "Deal {damage} damage." (10) for 3.
const PYRO_BLAST: &str = "vainglorious-205";
/// Vainglorious #206, Crackle: "Deal {low} to {high} damage." (2 to 6) for 1, rolled.
const CRACKLE: &str = "vainglorious-206";
/// Classic #3, Book of Heal: "Heal a target {heal}." (9) for 1.
const HEAL: &str = "classic-003";
/// Meditative #20, Aestheticize the Game: Tradable; for 0, choose a win while it is true (hero 100+ health…).
const AESTHETICIZE: &str = "meditative-020";
/// Classic #44, Back from the GY: for 4, a budgeted pick of the graveyard's Units, summoned.
const BACK_FROM_THE_GY: &str = "classic-044";
/// Meditative #17, True Craft a Card: for 0, a craft prompt, open-ended.
const TRUE_CRAFT: &str = "meditative-017";
/// Training Grounds #21, Flame Tongue Totem: "Aura: Adjacent Units have +{attack} Attack."
const FLAME_TONGUE: &str = "traininggrounds-021";
/// Vainglorious #26, Tyrant's Monocle: "Aura: Your Units have Crit +{crit}."
const MONOCLE: &str = "vainglorious-026";

fn puzzle(goal: Goal, position: serde_json::Value) -> Puzzle {
    jackioh_cards::register_all();
    Puzzle {
        id: format!("solve-{goal:?}"),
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

fn solved(puzzle: &Puzzle) -> SolveReport {
    solve_puzzle(puzzle, SOLVER_NODES_EASY).expect("the position builds")
}

fn goal_of(report: &SolveReport) -> &GoalReport {
    report.goal.as_ref().expect("a goal was asked")
}

fn line_of(report: &SolveReport) -> Vec<Action> {
    goal_of(report).line.clone().expect("a winning line")
}

/// The report proves its count: the walk saw every line.
fn assert_finished(report: &SolveReport) {
    assert!(
        report.finished && !report.budget_spent && !report.truncated && !report.open_ended,
        "{report:?}"
    );
}

fn lethal_one() -> Puzzle {
    puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8353001-lethal-one", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "health": 4 },
        }),
    )
}

fn lethal_two() -> Puzzle {
    puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8353001-lethal-two", "turn": 9, "active": "p1",
            "p1": { "hand": [FIREBALL, PYRO_BLAST], "mana": 3 },
            "p2": { "health": 4 },
        }),
    )
}

/// A Taunt 1/4 shields a 4/2. Only the 4/4 kills the Taunt and only then may the 2/4 swing at the 4/2.
fn clear_in_order() -> Puzzle {
    puzzle(
        Goal::ClearBoard,
        json!({
            "seed": "solve-clear-order", "turn": 9, "active": "p1",
            "p1": { "field": [
                { "def": VANILLA, "lane": 1 },
                { "def": VANILLA, "lane": 2, "statsOverride": { "attack": 2, "health": 4 } },
            ] },
            "p2": { "field": [
                { "def": PACKET_FILTER, "lane": 1 },
                { "def": VANILLA, "lane": 2, "statsOverride": { "attack": 4, "health": 2 } },
            ] },
        }),
    )
}

fn mirror() -> Puzzle {
    puzzle(
        Goal::Mirror,
        json!({
            "seed": "solve-mirror", "turn": 9, "active": "p1",
            "p1": { "hand": [VANILLA], "mana": 1 },
            "p2": { "field": [{ "def": VANILLA, "lane": 2 }] },
        }),
    )
}

/// The enemy's 4/4 swings at a 4-health hero unless a unit in Defense Position draws its attack. Four spent
/// units fill lanes 2 to 5, so the one blocking line plays Mr. Vanilla into lane 1 and switches it.
fn survive() -> Puzzle {
    let spent = |lane: i32| json!({ "def": VANILLA, "lane": lane, "attacked": true });
    puzzle(
        Goal::Survive,
        json!({
            "seed": "solve-survive", "turn": 9, "active": "p1",
            "p1": {
                "health": 4, "hand": [VANILLA], "mana": 1,
                "field": [spent(2), spent(3), spent(4), spent(5)],
            },
            "p2": { "field": [VANILLA] },
        }),
    )
}

#[test]
fn r8353001_lethal_one_winning_end_state() {
    let report = solved(&lethal_one());
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!(goal.solutions.len(), 1, "{report:?}");
    assert!(!goal.more && !goal.drew_rng);
    let line = line_of(&report);
    assert_eq!(line.len(), 1);
    assert!(matches!(&line[0].body, ActionBody::Attack { target_id, .. } if target_id == "hero-p2"));
}

#[test]
fn r8353001_lethal_two_winning_end_states() {
    // Fireball or Pyro Blast at the 4-health hero: the mana pays for one, and each leaves a different card.
    let report = solved(&lethal_two());
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!(goal.solutions.len(), 2, "{report:?}");
    assert!(!goal.more);
    // Fireball is listed first, so its line is the one reported.
    let line = line_of(&report);
    let opening = build_puzzle_game(&lethal_two().position, PuzzleStop::AfterSubmit).expect("builds");
    let fireball = &opening.players.p1.hand[0];
    assert_eq!(fireball.def_id, FIREBALL);
    assert!(matches!(&line[0].body, ActionBody::Play { instance_id, .. } if *instance_id == fireball.id));
}

#[test]
fn r8353001_lethal_no_win() {
    let report = solved(&puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8353001-lethal-none", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "health": 10 },
        }),
    ));
    assert_finished(&report);
    let goal = goal_of(&report);
    assert!(goal.solutions.is_empty() && !goal.more);
    assert!(goal.line.is_none() && goal.order_share.is_none());
    let best = report.best.expect("end states were reached");
    assert_eq!(best.enemy_damage, 4);
    assert!(!best.enemy_dead && !best.won);
}

#[test]
fn clear_board_only_one_order_wins() {
    let puzzle = clear_in_order();
    let report = solved(&puzzle);
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!(goal.solutions.len(), 1, "{report:?}");
    let opening = build_puzzle_game(&puzzle.position, puzzle.stop()).expect("builds");
    let line = line_of(&report);
    // The 4/4 at the Taunt, then the 2/4 at the 4/2, then Submit.
    assert_eq!(line.len(), 3, "{line:?}");
    let attacker = |action: &Action| match &action.body {
        ActionBody::Attack { attacker_id, .. } => attacker_id.clone(),
        other => panic!("an attack, not {other:?}"),
    };
    assert_eq!(attacker(&line[0]), unit_in(&opening, PlayerId::P1, 1));
    assert_eq!(attacker(&line[1]), unit_in(&opening, PlayerId::P1, 2));
    assert!(matches!(line[2].body, ActionBody::EndTurn));
    // Swapped, the 2/4's attack comes while the Taunt stands and is refused: some samples lose.
    let share = goal.order_share.expect("a winning line has its share");
    assert_eq!(share.tried, SOLVER_ORDER_SAMPLES);
    assert!(share.won > 0 && share.won < share.tried, "{share:?}");
    let swapped = vec![line[1].clone(), line[0].clone(), line[2].clone()];
    assert!(!judge(&puzzle, &renonced(&swapped)).solved);
}

#[test]
fn mirror_found_in_its_lane_only() {
    let report = solved(&mirror());
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!(goal.solutions.len(), 1, "{report:?}");
    let line = line_of(&report);
    assert!(
        matches!(&line[0].body, ActionBody::Play { zone: Some(zone), .. } if zone.lane == 2),
        "{line:?}"
    );
    assert_eq!(goal.solutions[0].values.mirror_distance, 0);
}

#[test]
fn survive_one_blocking_line() {
    let report = solved(&survive());
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!(goal.solutions.len(), 1, "{report:?}");
    let line = line_of(&report);
    assert_eq!(line.len(), 3, "{line:?}");
    assert!(matches!(&line[0].body, ActionBody::Play { zone: Some(zone), .. } if zone.lane == 1));
    assert!(matches!(line[1].body, ActionBody::SwitchPosition { .. }));
    assert!(matches!(line[2].body, ActionBody::EndTurn));
    let best = report.best.expect("end states");
    assert!(!best.hero_dead && best.health == 4);
}

/// VG #197 Tempo Discard in `PARKING_VERSION`: "End of turn: Give a card in your hand Cast on Discard.", a
/// `choose_from_hand` prompt that parks the turn's end until the solver answers it (random since #9994).
const TEMPO_DISCARD: &str = "vainglorious-197";
const PARKING_VERSION: &str = "v0.10.1d";

/// The enemy's unit row is already empty, but Submit leaves the game running on Tempo Discard's prompt.
fn submit_parked_on_a_prompt() -> Puzzle {
    let parked = puzzle(
        Goal::ClearBoard,
        json!({
            "seed": "r8353000-parked-submit", "turn": 9, "active": "p1",
            "p1": { "hand": [VANILLA], "backrow": [{ "def": TEMPO_DISCARD, "faceUp": true }], "mana": 0 },
        }),
    );
    Puzzle {
        catalog_version: PARKING_VERSION.to_string(),
        ..parked
    }
}

#[test]
fn r8353000_a_prompt_parking_submit_is_walked_on() {
    let puzzle = submit_parked_on_a_prompt();
    let submitted = under_version(PARKING_VERSION, || {
        let opening = build_puzzle_game(&puzzle.position, puzzle.stop()).expect("builds");
        play(&opening, ActionBody::EndTurn, "submit")
    })
    .expect("a carried version");
    assert!(
        submitted.result.is_none() && submitted.pending.is_some(),
        "the turn's end is parked"
    );
    let report = solved(&puzzle);
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!(goal.solutions.len(), 1, "{report:?}");
    let line = line_of(&report);
    assert_eq!(line.len(), 2, "{line:?}");
    assert!(matches!(line[0].body, ActionBody::EndTurn));
    assert!(matches!(line[1].body, ActionBody::Answer { .. }));
    let verdict = judge(&puzzle, &line);
    assert!(verdict.solved, "{}", verdict.reason);
    // The parked state is no end state: only the answered one is.
    assert_eq!(report.tree.end_states, 1, "{report:?}");
}

#[test]
fn reach_health_won_with_aestheticize() {
    // Traded, Aestheticize the Game goes under the top card and draws it: Book of Heal, which heals past 25.
    let traded = puzzle(
        Goal::ReachHealth { n: 25 },
        json!({
            "seed": "solve-reach-trade", "turn": 9, "active": "p1",
            "p1": { "health": 20, "hand": [AESTHETICIZE], "library": [HEAL, VANILLA, VANILLA], "mana": 1 },
            "p2": {},
        }),
    );
    let report = solved(&traded);
    assert_finished(&report);
    let goal = goal_of(&report);
    assert!(!goal.solutions.is_empty(), "{report:?}");
    let line = line_of(&report);
    assert!(matches!(line[0].body, ActionBody::Trade { .. }), "{line:?}");
    assert!(judge(&traded, &line).solved);

    // Played in its health mode, its win ends the game mid-turn once Book of Heal lifts the hero to 100:
    // a win, but no Submit, so no ReachHealth (R8352004). Book of Heal alone, then Submit, is.
    let alt_win = puzzle(
        Goal::ReachHealth { n: 100 },
        json!({
            "seed": "solve-reach-alt-win", "turn": 9, "active": "p1",
            "p1": { "health": 95, "hand": [AESTHETICIZE, HEAL], "library": [VANILLA], "mana": 1 },
            "p2": {},
        }),
    );
    let report = solved(&alt_win);
    assert_finished(&report);
    let goal = goal_of(&report);
    assert!(!goal.solutions.is_empty(), "{report:?}");
    assert!(goal.solutions.iter().all(|solution| !solution.values.won));
    assert!(
        report.best.expect("end states").won,
        "the alt win is an end state"
    );
    let line = line_of(&report);
    assert!(judge(&alt_win, &line).solved);
}

#[test]
fn r8365001_a_win_condition_set_first_or_last_is_one_solution() {
    let puzzle = puzzle(
        Goal::Win,
        json!({
            "seed": "r8365001-either-order", "turn": 9, "active": "p1",
            "p1": { "health": 95, "hand": [AESTHETICIZE, HEAL], "library": [VANILLA], "mana": 1 },
            "p2": {},
        }),
    );
    let report = solved(&puzzle);
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!((goal.solutions.len(), goal.more), (1, false), "{goal:?}");
    let order = goal.order_share.expect("an order share");
    assert_eq!(order.won, order.tried, "either card may go first");
}

#[test]
fn r8353002_truncated_listing_is_unfinished() {
    // Twelve 1-cost Units in the graveyard and a budget of 5: Back from the GY's pick offers more sets than
    // `MAX_PROMPT_ANSWERS`.
    let report = solve_puzzle(
        &puzzle(
            Goal::Lethal,
            json!({
                "seed": "r8353002-truncated", "turn": 9, "active": "p1",
                "p1": { "hand": [BACK_FROM_THE_GY], "graveyard": vec![VANILLA; 12], "mana": 4 },
                "p2": { "health": 30 },
            }),
        ),
        SOLVER_NODES_EASY / 10,
    )
    .expect("builds");
    assert!(report.truncated && !report.finished, "{report:?}");
}

#[test]
fn r8353002_budget_cut_is_unfinished() {
    let report = solve_puzzle(&lethal_two(), 1).expect("builds");
    assert!(report.budget_spent && !report.finished, "{report:?}");
    assert_eq!(report.nodes_used, 1);
    // The same position with room enough finishes.
    assert_finished(&solved(&lethal_two()));
}

#[test]
fn r8353002_craft_prompt_is_unfinished() {
    let report = solved(&puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8353002-craft", "turn": 9, "active": "p1",
            "p1": { "hand": [TRUE_CRAFT], "mana": 1 },
            "p2": { "health": 30 },
        }),
    ));
    assert!(report.open_ended && !report.finished, "{report:?}");
}

/// The opening state of `puzzle`.
fn opening(puzzle: &Puzzle) -> GameState {
    build_puzzle_game(&puzzle.position, puzzle.stop()).expect("builds")
}

fn unit_in(state: &GameState, player: PlayerId, lane: i32) -> String {
    state.players[player].units[(lane - 1) as usize]
        .as_ref()
        .and_then(|pile| pile.last())
        .expect("a unit in that lane")
        .id
        .clone()
}

/// The line with fresh nonces, as the judge would get it.
fn renonced(line: &[Action]) -> Vec<Action> {
    line.iter()
        .enumerate()
        .map(|(at, action)| Action::new(action.body.clone(), action.player_id, format!("re-{at}")))
        .collect()
}

fn play(state: &GameState, body: ActionBody, nonce: &str) -> GameState {
    let result = reduce(state, &Action::new(body, PlayerId::P1, nonce.to_string()));
    assert!(result.error.is_none(), "{:?}", result.error);
    result.state
}

#[test]
fn r8353000_key_merges_equal_lines() {
    // One attack under two nonces: the nonce history differs, nothing else.
    let start = opening(&lethal_two());
    let fireball = start.players.p1.hand[0].id.clone();
    let body = legal_actions(&start, PlayerId::P1)
        .into_iter()
        .find(|body| matches!(body, ActionBody::Play { instance_id, .. } if *instance_id == fireball))
        .expect("Fireball is playable");
    let once = play(&start, body.clone(), "first");
    let again = play(&start, body, "second");
    assert_ne!(once.applied, again.applied);
    assert_eq!(transposition_key(&once), transposition_key(&again));
    assert_eq!(end_state_key(&once), end_state_key(&again));

    // Two 4/4s at a 30-health hero, in either order: the same state from there on.
    let two = opening(&puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8353000-transpose", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA, VANILLA] },
            "p2": {},
        }),
    ));
    let swing = |state: &GameState, lane: i32, nonce: &str| {
        play(
            state,
            ActionBody::Attack {
                attacker_id: unit_in(state, PlayerId::P1, lane),
                target_id: "hero-p2".to_string(),
            },
            nonce,
        )
    };
    let left_first = swing(&swing(&two, 1, "a"), 2, "b");
    let right_first = swing(&swing(&two, 2, "c"), 1, "d");
    assert_eq!(transposition_key(&left_first), transposition_key(&right_first));
}

#[test]
fn r8353000_key_splits_rng_cursor_and_exertion() {
    let start = opening(&lethal_one());
    let mut moved = start.clone();
    moved.rng_cursor += 1;
    assert_ne!(transposition_key(&start), transposition_key(&moved));
    assert_ne!(end_state_key(&start), end_state_key(&moved));
    let mut spent = start.clone();
    if let Some(pile) = spent.players.p1.units[0].as_mut()
        && let Some(unit) = pile.last_mut()
    {
        unit.exertion.attacked = true;
    }
    assert_ne!(transposition_key(&start), transposition_key(&spent));
    assert_ne!(end_state_key(&start), end_state_key(&spent));
    // The next id keys random streams (R223): kept apart mid-line, dropped at an end.
    let mut later = start.clone();
    later.next_id += 1;
    assert_ne!(transposition_key(&start), transposition_key(&later));
    assert_eq!(end_state_key(&start), end_state_key(&later));
}

#[test]
fn r8353001_two_copies_played_either_way_are_one_solution() {
    // Two Fireballs in hand, mana for one: which copy burns the hero is no different end state.
    let report = solved(&puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8353001-copies", "turn": 9, "active": "p1",
            "p1": { "hand": [FIREBALL, FIREBALL], "mana": 2 },
            "p2": { "health": 4 },
        }),
    ));
    assert_finished(&report);
    assert_eq!(goal_of(&report).solutions.len(), 1, "{report:?}");
}

#[test]
fn r8353001_a_rolled_win_is_marked() {
    // Crackle rolls 2 to 6 at a 2-health hero: it always wins, and its line drew from the Rng.
    let report = solved(&puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8353001-rolled", "turn": 9, "active": "p1",
            "p1": { "hand": [CRACKLE], "mana": 1 },
            "p2": { "health": 2 },
        }),
    ));
    assert_finished(&report);
    let goal = goal_of(&report);
    assert!(goal.drew_rng && goal.solutions.iter().all(|solution| solution.drew_rng));
}

/// The distinct end states a Vanilla played on `field` (p1's units) and Submit reach, every end winning.
fn placements(seed: &str, field: serde_json::Value) -> u64 {
    let report = solved(&puzzle(
        Goal::Win,
        json!({
            "seed": seed, "turn": 9, "active": "p1",
            "p1": { "hand": [VANILLA], "mana": 1, "field": field },
            "p2": {},
        }),
    ));
    assert_finished(&report);
    report.tree.end_states
}

#[test]
fn r8353001_empty_board_lanes_merge() {
    // An empty board: lanes 2 to 4 alike, each edge lane apart, so three placements, each submitted as it
    // lands (R9269002), and Submit alone.
    let report = solved(&puzzle(
        Goal::ClearBoard,
        json!({
            "seed": "r8353001-empty", "turn": 9, "active": "p1",
            "p1": { "hand": [VANILLA], "mana": 1 },
            "p2": {},
        }),
    ));
    assert_finished(&report);
    let goal = goal_of(&report);
    assert_eq!(report.tree.end_states, 4, "{report:?}");
    assert_eq!((goal.solutions.len(), goal.more), (4, false));
    // A spell at either hero ends it in two more ways.
    let report = solved(&puzzle(
        Goal::ClearBoard,
        json!({
            "seed": "r8353001-more", "turn": 9, "active": "p1",
            "p1": { "hand": [VANILLA, FIREBALL], "mana": 2 },
            "p2": {},
        }),
    ));
    let goal = goal_of(&report);
    assert_eq!(goal.solutions.len(), SOLVER_SOLUTION_CAP);
    assert!(goal.more, "six winning ends, four kept");
}

#[test]
fn r9269002_a_line_ends_where_submit_solves() {
    let board = json!({
        "seed": "r9269002", "turn": 9, "active": "p1",
        "p1": { "field": [VANILLA, VANILLA] },
        "p2": { "field": [{ "def": VANILLA, "lane": 1, "statsOverride": { "attack": 0, "health": 1 } }] },
    });
    let report = solved(&puzzle(Goal::ClearBoard, board));
    assert_finished(&report);
    let line = line_of(&report);
    let submit = line.last().map(|action| &action.body);
    assert_eq!(submit, Some(&ActionBody::EndTurn), "{line:?}");
    // Either 4/4 clears the 0/1 on its own or after the other has acted; nothing follows the attack that does.
    let goal = goal_of(&report);
    assert!(
        goal.solutions
            .iter()
            .all(|solution| solution.values.enemy_units == 0)
    );
    assert!(report.tree.max_depth <= 3, "{report:?}");
}

#[test]
fn r9269001_a_near_miss_is_one_step_short() {
    let near = |seed: &str, p1: serde_json::Value, health: i32| {
        let report = solved(&puzzle(
            Goal::Lethal,
            json!({ "seed": seed, "turn": 9, "active": "p1", "p1": p1, "p2": { "health": health } }),
        ));
        assert_finished(&report);
        let goal = goal_of(&report);
        assert!(goal.solutions.is_empty(), "{goal:?}");
        goal.near_misses > 0
    };
    let ready = json!({ "field": [VANILLA] });
    assert!(near("r9269001-two-short", ready.clone(), 6));
    assert!(!near("r9269001-three-short", ready, 7));
    let blast = json!({
        "hand": [SHORT_FUSE], "mana": 1, "health": 1, "field": [{ "def": PRESSURE_VESSEL, "attacked": true }],
    });
    assert!(near("r9269001-both-die", blast, 1));
}

#[test]
fn r8353001_adjacency_keeps_lanes_apart() {
    // A spent plain unit in lane 1: lanes 3 and 4 alike, lane 2 (beside it) and lane 5 (an edge) apart; each
    // placement in either position, and Submit alone.
    let plain = placements(
        "r8353001-plain",
        json!([{ "def": VANILLA, "lane": 1, "attacked": true }]),
    );
    // Flame Tongue Totem in lane 1 reads adjacency: a unit beside it has more Attack, and no lane merges
    // while it stands.
    let totem = placements(
        "r8353001-totem",
        json!([{ "def": FLAME_TONGUE, "lane": 1, "attacked": true }]),
    );
    assert_eq!(plain, 3 * 2 + 1, "lanes 2, 3 or 4, 5");
    assert_eq!(totem, 4 * 2 + 1, "lanes 2, 3, 4, 5");
}

#[test]
fn r10481000_monocle_keeps_lanes_apart() {
    // A spent plain unit in lane 1 and Monocle face-up in the backrow lane: its Crit aura never reaches
    // the text scan, but Crit is lane-aware, so each of lanes 2, 3, 4 and 5 walks apart.
    let report = solved(&puzzle(
        Goal::Win,
        json!({
            "seed": "r10481000-monocle", "turn": 9, "active": "p1",
            "p1": {
                "hand": [VANILLA], "mana": 1,
                "field": [{ "def": VANILLA, "lane": 1, "attacked": true }],
                "backrow": [{ "def": MONOCLE, "faceUp": true, "lane": 1 }],
            },
            "p2": {},
        }),
    ));
    assert_finished(&report);
    assert_eq!(report.tree.end_states, 4 * 2 + 1, "{report:?}");
}

#[test]
fn r10481000_given_unlucky_keeps_lanes_apart() {
    // A spent plain unit in lane 1 carrying given Unlucky 1: its definition shows no lane word, but the
    // standing-unit scan reads the granted keyword, so each of lanes 2, 3, 4 and 5 walks apart.
    let report = solved(&puzzle(
        Goal::Win,
        json!({
            "seed": "r10481000-unlucky", "turn": 9, "active": "p1",
            "p1": {
                "hand": [VANILLA], "mana": 1,
                "field": [{ "def": VANILLA, "lane": 1, "attacked": true,
                    "grantedKeywords": [{ "kind": "Unlucky", "n": 1 }] }],
            },
            "p2": {},
        }),
    ));
    assert_finished(&report);
    assert_eq!(report.tree.end_states, 4 * 2 + 1, "{report:?}");
}

/// R8353001, R10343020: the solver's lane-aware keyword list is held to its §17.4 row. The
/// constant, the restated list here and the row name the same set, so adding or removing a keyword
/// on one side without the others fails the build. Order is not behavior (`solve.rs` only calls
/// `contains`), so a reorder alone stays green; whole strings are compared, never substrings
/// (`Starship` is in `Starship Piece`, `Animated` in `Animated on your turn`, `Lucky` in `Unlucky`).
#[test]
fn solver_lane_keywords_match_the_spec_row() {
    /// The `SOLVER_LANE_KEYWORDS` row restated, one kind per line in the constant's order: an engine
    /// change that is not a spec change fails here (`tune_live.rs` strikes the same bargain).
    const EXPECTED: [KeywordKind; 18] = [
        KeywordKind::Cleave,
        KeywordKind::Giga,
        KeywordKind::Wide,
        KeywordKind::TwoManL,
        KeywordKind::TwoManR,
        KeywordKind::Crater,
        KeywordKind::Stack,
        KeywordKind::Animated,
        KeywordKind::AnimatedOnYourTurn,
        KeywordKind::Flexible,
        KeywordKind::Flying,
        KeywordKind::Ranged,
        KeywordKind::StarshipPiece,
        KeywordKind::Starship,
        KeywordKind::Lucky,
        KeywordKind::Unlucky,
        KeywordKind::Crit,
        KeywordKind::Evolve,
    ];
    /// SPEC §17.4 read at compile time (`include_str!`: CLAUDE.md rule 4).
    const NOTE: &str = include_str!("../../../../spec/17-puzzles.md");
    let held: BTreeSet<KeywordKind> = EXPECTED.into_iter().collect();
    let constant: BTreeSet<KeywordKind> = SOLVER_LANE_KEYWORDS.into_iter().collect();
    assert_eq!(
        held.len(),
        EXPECTED.len(),
        "the restated list names no keyword twice"
    );
    assert_eq!(
        constant.len(),
        SOLVER_LANE_KEYWORDS.len(),
        "the constant names no keyword twice"
    );
    assert_eq!(
        held, constant,
        "the constant and the restated list name the same keywords"
    );
    let row = NOTE
        .lines()
        .find(|line| line.starts_with("| `SOLVER_LANE_KEYWORDS` |"))
        .expect("the §17.4 SOLVER_LANE_KEYWORDS row");
    let after_colon = row
        .split_once(':')
        .expect("the row names keywords after a colon")
        .1;
    let cell = after_colon
        .split_once('|')
        .expect("the row's keyword cell ends")
        .0;
    let rowed: BTreeSet<&str> = cell
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    let expected: BTreeSet<&str> = EXPECTED.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        expected.len(),
        EXPECTED.len(),
        "no two kinds share a display spelling"
    );
    assert_eq!(
        rowed, expected,
        "the row and the restated list name the same keywords"
    );
}

/// R8353001: the solver's lane-aware word list is held to its §17.4 row. The
/// constant, the restated list here and the row name the same set, so adding, removing or renaming a word
/// on one side without the others fails the build. Order is not behavior (`solve.rs` matches whole
/// lowercased words with `contains`), so a reorder alone stays green; whole strings are compared, and
/// `neighbo` stays a substring stem on purpose (neighbor/neighbour spellings).
#[test]
fn solver_lane_words_match_the_spec_row() {
    /// The `SOLVER_LANE_WORDS` row restated, in the constant's order: a code change that is not a spec
    /// change fails here.
    const EXPECTED: [&str; 11] = [
        "lane", "adjacent", "neighbo", "beside", "left", "right", "opposite", "across", "middle", "random",
        "zone",
    ];
    /// SPEC §17.4 read at compile time (`include_str!`: CLAUDE.md rule 4).
    const NOTE: &str = include_str!("../../../../spec/17-puzzles.md");
    let held: BTreeSet<&str> = EXPECTED.into_iter().collect();
    let constant: BTreeSet<&str> = SOLVER_LANE_WORDS.into_iter().collect();
    assert_eq!(
        held.len(),
        EXPECTED.len(),
        "the restated list names no word twice"
    );
    assert_eq!(
        constant.len(),
        SOLVER_LANE_WORDS.len(),
        "the constant names no word twice"
    );
    assert_eq!(
        held, constant,
        "the constant and the restated list name the same words"
    );
    let row = NOTE
        .lines()
        .find(|line| line.starts_with("| `SOLVER_LANE_WORDS` |"))
        .expect("the §17.4 SOLVER_LANE_WORDS row");
    let after_colon = row.split_once(':').expect("the row names words after a colon").1;
    let cell = after_colon.split_once('|').expect("the row's word cell ends").0;
    let rowed: BTreeSet<&str> = cell
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    assert_eq!(rowed, held, "the row and the restated list name the same words");
}

#[test]
fn r8353000_winning_line_judges_solved() {
    for puzzle in [lethal_one(), lethal_two(), clear_in_order(), mirror(), survive()] {
        let report = solved(&puzzle);
        let line = line_of(&report);
        let verdict = judge(&puzzle, &line);
        assert!(verdict.solved, "{:?}: {}", puzzle.goal, verdict.reason);
    }
}

#[test]
fn r8353003_families_and_best_values() {
    // No goal: the turn stops at Submit and only the families are read. A 4/4 against a 10-health hero.
    let position = serde_json::from_value(json!({
        "seed": "r8353003-families", "turn": 9, "active": "p1",
        "p1": { "field": [VANILLA] },
        "p2": { "health": 10 },
    }))
    .expect("a position");
    jackioh_cards::register_all();
    let report = solve(&position, None, PuzzlePolicy::V1, SOLVER_NODES_EASY).expect("builds");
    assert_finished(&report);
    assert!(report.goal.is_none());
    assert_eq!(
        report.best,
        Some(FamilyValues {
            enemy_damage: 4,
            enemy_dead: false,
            enemy_units: 0,
            own_units: 1,
            permanents: 1,
            mirror_distance: 1,
            health: jackioh_engine::config::HERO_HEALTH,
            won: false,
            hero_dead: false,
        })
    );
}

#[test]
fn report_is_deterministic_and_round_trips() {
    for puzzle in [clear_in_order(), lethal_two(), mirror()] {
        let first = serde_json::to_string(&solved(&puzzle)).expect("serializes");
        let second = serde_json::to_string(&solved(&puzzle)).expect("serializes");
        assert_eq!(first, second);
        let back: SolveReport = serde_json::from_str(&first).expect("parses");
        assert_eq!(serde_json::to_string(&back).expect("serializes"), first);
        // And a puzzle that went through JSON solves the same.
        let carried: Puzzle =
            serde_json::from_str(&serde_json::to_string(&puzzle).expect("serializes")).expect("parses");
        assert_eq!(
            serde_json::to_string(&solved(&carried)).expect("serializes"),
            first
        );
    }
}

/// R8353000: a small fixed position keeps well under the Easy budget; the daily test below records the node
/// counts of larger ones.
#[test]
fn solve_small_position_within_budget() {
    let report = solved(&clear_in_order());
    assert_finished(&report);
    assert!(report.nodes_used <= SOLVER_NODES_EASY / 100, "{report:?}");
}

#[test]
#[ignore = "daily: node counts over a fixed set of larger positions; solve_small_position_within_budget keeps the budget rule per pull request"]
fn daily_solver_node_counts() {
    let larger = |seed: &str, goal: Goal, hand: serde_json::Value| {
        let mut puzzle = puzzle(
            goal,
            json!({
                "seed": seed, "turn": 9, "active": "p1",
                "p1": {
                    "field": [VANILLA, { "def": VANILLA, "statsOverride": { "attack": 2, "health": 4 } }],
                    "hand": hand,
                    "mana": 3,
                },
                "p2": {
                    "health": 8,
                    "field": [PACKET_FILTER, { "def": VANILLA, "statsOverride": { "attack": 4, "health": 2 } }],
                },
            }),
        );
        puzzle.tier = Tier::Medium;
        puzzle
    };
    for (seed, goal, hand) in [
        ("daily-lethal", Goal::Lethal, json!([FIREBALL, HEAL])),
        ("daily-clear", Goal::ClearBoard, json!([FIREBALL, VANILLA])),
        ("daily-survive", Goal::Survive, json!([PACKET_FILTER, HEAL])),
        ("daily-mirror", Goal::Mirror, json!([VANILLA, PACKET_FILTER])),
    ] {
        let report = solve_puzzle(&larger(seed, goal, hand), budget_for(Tier::Medium)).expect("builds");
        println!(
            "{seed}: {} nodes, {} states, {} end states, longest line {}, finished {}, solutions {}",
            report.nodes_used,
            report.tree.states,
            report.tree.end_states,
            report.tree.max_depth,
            report.finished,
            goal_of(&report).solutions.len()
        );
        assert!(report.nodes_used <= budget_for(Tier::Medium));
    }
}
