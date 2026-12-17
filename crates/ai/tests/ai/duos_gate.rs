//! B32 (#936, #1760): the Duos gate at smoke size. The Easy AI team (both seats on `duos_decide`) against a
//! random-policy team must win at least DUOS_GATE_WIN_FLOOR of DUOS_GATE_GAMES_SMOKE games, and against a
//! greedy team (each seat on the 1v1 greedy baseline) at least DUOS_GATE_GREEDY_WIN_FLOOR. No action may be
//! refused, none may come off a fallback path (#1385), no AI seat's search or pool-loss count may catch a
//! panic (#1429), no game may stop on a thrown error (#7853), and
//! every game must fold from its own action log to its live end state; a failure names each game's seed, which `duos_gate_game(n, "gate", opponent)` replays. A seat that passes
//! its first card first still clears the random floor and fails the greedy one, the greedy matchup's reason.
//! Every game here plays the AI team at DUOS_GATE_BUDGET, the gate's own (R6467000).
//! It plays whole Duos games, so it runs in `ai_slow.rs`, daily (`#[ignore]`).

use std::collections::BTreeSet;

use jackioh_ai::{
    AiOptions, DUOS_GATE_BUDGET, DUOS_GATE_GAMES_SMOKE, DUOS_GATE_GREEDY_WIN_FLOOR, DecisionReason,
    DuosDecision, DuosDecisionRow, DuosGateGame, DuosGateReport, DuosOpponent, DuosThrownError, SearchBudget,
    SearchStats, duos_decision, duos_gate_game, duos_gate_game_with, duos_gate_report, duos_gate_subject,
};
use jackioh_engine::duos::{DuosState, duos_legal_actions};
use jackioh_engine::testkit::ActionBody;
use jackioh_engine::wire::{DuosActionBody, DuosSeat};

use super::support::register_cards;

#[test]
#[ignore = "daily: twenty whole Duos games; duos.rs's tests hold the AI's Duos seats per pull request"]
fn b32_the_easy_ai_team_beats_a_random_policy_team_in_at_least_the_floor_of_the_smoke_games() {
    assert_the_gate_passes(DuosOpponent::Random);
}

#[test]
#[ignore = "daily: twenty whole Duos games against the greedy team; duos.rs's greedy-seat tests and this file's report tests hold it per pull request"]
fn b32_the_easy_ai_team_beats_a_greedy_team_in_at_least_its_floor_of_the_smoke_games() {
    assert_the_gate_passes(DuosOpponent::Greedy);
}

fn assert_the_gate_passes(opponent: DuosOpponent) {
    register_cards();
    let played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
        .map(|n| duos_gate_game(n, "gate", opponent))
        .collect();
    let report = duos_gate_report(opponent, &played);
    assert_eq!(report.games, DUOS_GATE_GAMES_SMOKE);
    assert!(
        report.wins + report.draws <= report.games,
        "{} wins, {} draws",
        report.wins,
        report.draws
    );
    let floor = opponent.win_floor() * DUOS_GATE_GAMES_SMOKE as f64;
    assert!(
        report.wins as f64 >= floor,
        "{} wins of {} games against the {opponent} team, under the floor of {floor}",
        report.wins,
        report.games
    );
    let refused: Vec<String> = played
        .iter()
        .filter(|game| game.rejected > 0)
        .map(|game| {
            format!(
                "{} (AI team {}, {} refused, {} by the AI team)",
                game.seed, game.subject, game.rejected, game.ai_rejected
            )
        })
        .collect();
    assert_eq!(report.rejected, 0, "refused: {}", refused.join(", "));
    let fell_back: Vec<String> = played
        .iter()
        .filter(|game| game.fallbacks > 0)
        .map(|game| format!("{} ({} fallbacks)", game.seed, game.fallbacks))
        .collect();
    assert_eq!(report.fallbacks, 0, "fell back: {}", fell_back.join(", "));
    let panicked: Vec<String> = played
        .iter()
        .filter(|game| game.sim_panics > 0)
        .map(|game| {
            format!(
                "{} ({} search panics, the first {:?})",
                game.seed, game.sim_panics, game.first_sim_panic
            )
        })
        .collect();
    assert_eq!(report.sim_panics, 0, "panicked: {}", panicked.join(", "));
    let pool_panicked: Vec<String> = played
        .iter()
        .filter(|game| game.pool_panics > 0)
        .map(|game| {
            format!(
                "{} ({} pool-loss panics, the first {:?})",
                game.seed, game.pool_panics, game.first_pool_panic
            )
        })
        .collect();
    assert_eq!(
        report.pool_panics,
        0,
        "pool loss failed: {}",
        pool_panicked.join(", ")
    );
    let pass_panicked: Vec<String> = played
        .iter()
        .filter(|game| game.pass_panics > 0)
        .map(|game| {
            format!(
                "{} ({} pass-count panics, the first {:?})",
                game.seed, game.pass_panics, game.first_pass_panic
            )
        })
        .collect();
    assert_eq!(
        report.pass_panics,
        0,
        "pass count failed: {}",
        pass_panicked.join(", ")
    );
    let diverged: Vec<String> = played
        .iter()
        .filter(|game| game.replay_errors > 0)
        .map(|game| format!("{} ({} replay errors)", game.seed, game.replay_errors))
        .collect();
    assert_eq!(report.replay_errors, 0, "did not replay: {}", diverged.join(", "));
    let threw: Vec<String> = played
        .iter()
        .filter_map(|game| {
            let thrown = game.first_thrown.as_ref()?;
            Some(format!("{} ({}: {})", game.seed, thrown.seat, thrown.message))
        })
        .collect();
    assert_eq!(report.thrown, 0, "threw: {}", threw.join(", "));
    assert!(report.passes());
}

/// #1760's weakened pass heuristic: once per round in its duel, before anything else, the seat passes the
/// first card the wrapper lets it pass; otherwise it decides as the AI does.
fn passes_its_first_card_first(
    state: &DuosState,
    seat: DuosSeat,
    options: &mut AiOptions<'_>,
) -> Option<DuosDecision> {
    let first = if state.passes.get(seat.duel()) == Some(&0) {
        duos_legal_actions(state, seat)
            .into_iter()
            .find(|body| matches!(body, DuosActionBody::Pass { .. }))
    } else {
        None
    };
    match first {
        Some(body) => Some(DuosDecision {
            body,
            fallback: false,
            sim_panics: 0,
            first_sim_panic: None,
            pool_panic: None,
            pass_panic: None,
            decision: None,
        }),
        None => duos_decision(state, seat, options),
    }
}

fn weakened_run(opponent: DuosOpponent) -> DuosGateReport {
    register_cards();
    let played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
        .map(|n| duos_gate_game_with(n, "gate", opponent, DUOS_GATE_BUDGET, passes_its_first_card_first))
        .collect();
    duos_gate_report(opponent, &played)
}

#[test]
#[ignore = "daily: twenty whole Duos games with a weakened pass; this file's report tests hold the floor per pull request"]
fn b32_a_seat_that_passes_its_first_card_first_still_clears_the_random_floor() {
    let report = weakened_run(DuosOpponent::Random);
    println!("{report:?}");
    assert!(report.passes(), "{report:?}");
}

#[test]
#[ignore = "daily: twenty whole Duos games with a weakened pass; this file's report tests hold the floor per pull request"]
fn b32_a_seat_that_passes_its_first_card_first_fails_the_greedy_floor() {
    let report = weakened_run(DuosOpponent::Greedy);
    println!("{report:?}");
    assert_eq!(
        (
            report.rejected,
            report.fallbacks,
            report.sim_panics,
            report.pool_panics,
            report.pass_panics,
            report.replay_errors,
            report.thrown
        ),
        (0, 0, 0, 0, 0, 0, 0),
        "it fails on wins alone: {report:?}"
    );
    assert!(!report.passes(), "{report:?}");
}

/// A run of DUOS_GATE_GAMES_SMOKE games against `opponent`, every one won, nothing refused, no fallback.
fn every_game_won(opponent: DuosOpponent) -> Vec<DuosGateGame> {
    (1..=DUOS_GATE_GAMES_SMOKE)
        .map(|n| DuosGateGame {
            seed: opponent.seed("gate", n),
            subject: duos_gate_subject(n),
            opponent,
            won: true,
            drawn: false,
            reason: Some("poolEmptied".to_string()),
            actions: 1,
            rejected: 0,
            ai_rejected: 0,
            fallbacks: 0,
            sim_panics: 0,
            first_sim_panic: None,
            pool_panics: 0,
            first_pool_panic: None,
            pass_panics: 0,
            first_pass_panic: None,
            decisions: Vec::new(),
            decisions_cut: 0,
            replay_hash: "00000000".to_string(),
            replay_errors: 0,
            first_thrown: None,
        })
        .collect()
}

#[test]
fn b32_a_refused_action_fails_the_duos_gate_report_even_with_every_game_won() {
    let clean = every_game_won(DuosOpponent::Random);
    assert_eq!(duos_gate_report(DuosOpponent::Random, &clean).rejected, 0);
    assert!(duos_gate_report(DuosOpponent::Random, &clean).passes());

    let mut refused = clean.clone();
    refused[0].rejected = 1;
    refused[0].ai_rejected = 1;
    refused[1].rejected = 2;
    let report = duos_gate_report(DuosOpponent::Random, &refused);
    assert_eq!(report.wins, DUOS_GATE_GAMES_SMOKE);
    assert_eq!(report.rejected, 3);
    assert!(!report.passes());
}

#[test]
fn b32_a_fallback_action_fails_the_duos_gate_report_even_with_every_game_won() {
    let clean = every_game_won(DuosOpponent::Random);
    assert_eq!(duos_gate_report(DuosOpponent::Random, &clean).fallbacks, 0);
    assert!(duos_gate_report(DuosOpponent::Random, &clean).passes());

    let mut fell_back = clean.clone();
    fell_back[0].fallbacks = 1;
    fell_back[1].fallbacks = 2;
    let report = duos_gate_report(DuosOpponent::Random, &fell_back);
    assert_eq!(report.wins, DUOS_GATE_GAMES_SMOKE);
    assert_eq!(report.rejected, 0);
    assert_eq!(report.fallbacks, 3);
    assert!(!report.passes());
}

#[test]
fn b32_a_search_panic_fails_the_duos_gate_report_even_with_every_game_won() {
    let clean = every_game_won(DuosOpponent::Random);
    assert_eq!(duos_gate_report(DuosOpponent::Random, &clean).sim_panics, 0);
    assert!(duos_gate_report(DuosOpponent::Random, &clean).passes());

    let mut panicked = clean.clone();
    panicked[0].sim_panics = 1;
    panicked[1].sim_panics = 2;
    let report = duos_gate_report(DuosOpponent::Random, &panicked);
    assert_eq!(report.wins, DUOS_GATE_GAMES_SMOKE);
    assert_eq!(report.rejected, 0);
    assert_eq!(report.fallbacks, 0);
    assert_eq!(report.sim_panics, 3);
    assert!(!report.passes());
}

#[test]
fn b32_a_pool_loss_panic_fails_the_duos_gate_report() {
    let clean = every_game_won(DuosOpponent::Random);
    assert_eq!(duos_gate_report(DuosOpponent::Random, &clean).pool_panics, 0);
    assert!(duos_gate_report(DuosOpponent::Random, &clean).passes());

    let mut panicked = clean.clone();
    panicked[1].pool_panics = 1;
    let report = duos_gate_report(DuosOpponent::Random, &panicked);
    assert_eq!(report.wins, DUOS_GATE_GAMES_SMOKE);
    assert_eq!(
        (
            report.rejected,
            report.fallbacks,
            report.sim_panics,
            report.replay_errors
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(report.pool_panics, 1);
    assert!(!report.passes(), "{report:?}");

    panicked[1].pool_panics = 0;
    assert!(duos_gate_report(DuosOpponent::Random, &panicked).passes());
}

#[test]
fn b32_a_pass_count_panic_fails_the_duos_gate_report() {
    let clean = every_game_won(DuosOpponent::Random);
    assert_eq!(duos_gate_report(DuosOpponent::Random, &clean).pass_panics, 0);
    assert!(duos_gate_report(DuosOpponent::Random, &clean).passes());

    let mut panicked = clean.clone();
    panicked[2].pass_panics = 1;
    let report = duos_gate_report(DuosOpponent::Random, &panicked);
    assert_eq!(report.wins, DUOS_GATE_GAMES_SMOKE);
    assert_eq!(
        (
            report.rejected,
            report.fallbacks,
            report.sim_panics,
            report.pool_panics,
            report.replay_errors
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(report.pass_panics, 1);
    assert!(!report.passes(), "{report:?}");

    panicked[2].pass_panics = 0;
    assert!(duos_gate_report(DuosOpponent::Random, &panicked).passes());
}

#[test]
fn b32_a_replay_error_fails_the_duos_gate_report_even_with_every_game_won() {
    let clean = every_game_won(DuosOpponent::Random);
    assert_eq!(duos_gate_report(DuosOpponent::Random, &clean).replay_errors, 0);
    assert!(duos_gate_report(DuosOpponent::Random, &clean).passes());

    // One game whose fold refused an accepted action, one whose fold ended on a different hash.
    let mut diverged = clean.clone();
    diverged[0].replay_errors = 1;
    diverged[1].replay_errors = 1;
    diverged[1].replay_hash = "ffffffff".to_string();
    let report = duos_gate_report(DuosOpponent::Random, &diverged);
    assert_eq!(report.wins, DUOS_GATE_GAMES_SMOKE);
    assert_eq!(report.rejected, 0);
    assert_eq!(report.fallbacks, 0);
    assert_eq!(report.sim_panics, 0);
    assert_eq!(report.replay_errors, 2);
    assert!(!report.passes());

    let mut one = clean;
    one[0].replay_errors = 1;
    assert!(!duos_gate_report(DuosOpponent::Random, &one).passes());
}

#[test]
fn b32_a_gate_game_replays_to_its_own_end_hash() {
    register_cards();
    let game = duos_gate_game(1, "gate", DuosOpponent::Random);
    assert_eq!(game.replay_errors, 0, "{game:?}");
    assert_eq!(game.replay_hash.len(), 8, "{game:?}");
    assert!(game.actions > 0, "{game:?}");
    assert_eq!(game.first_thrown, None, "{game:?}");
    let report = duos_gate_report(DuosOpponent::Random, std::slice::from_ref(&game));
    assert_eq!(report.replay_errors, 0, "{report:?}");
}

#[test]
fn b32_a_thrown_error_fails_the_duos_gate_report_even_with_every_game_won() {
    let clean = every_game_won(DuosOpponent::Random);
    assert_eq!(duos_gate_report(DuosOpponent::Random, &clean).thrown, 0);
    assert!(duos_gate_report(DuosOpponent::Random, &clean).passes());

    let mut threw = clean.clone();
    threw[3].first_thrown = Some(DuosThrownError {
        seat: DuosSeat::B2,
        message: "the AI decider threw (round 4): broke".to_string(),
    });
    let report = duos_gate_report(DuosOpponent::Random, &threw);
    assert_eq!(report.wins, DUOS_GATE_GAMES_SMOKE);
    assert_eq!(
        (
            report.rejected,
            report.fallbacks,
            report.sim_panics,
            report.pool_panics,
            report.pass_panics,
            report.replay_errors
        ),
        (0, 0, 0, 0, 0, 0)
    );
    assert_eq!(report.thrown, 1);
    assert!(!report.passes(), "{report:?}");
}

#[test]
fn b32_a_gate_game_line_without_thrown_fields_reads_back_as_none() {
    let mut game = every_game_won(DuosOpponent::Random).remove(0);
    game.first_thrown = Some(DuosThrownError {
        seat: DuosSeat::A1,
        message: "no action for any seat while the game is live (round 3; a1 listed first)".to_string(),
    });
    let mut value = serde_json::to_value(&game).expect("serializes");
    assert_eq!(value["firstThrown"]["seat"], "a1");
    assert_eq!(
        value["firstThrown"]["message"],
        "no action for any seat while the game is live (round 3; a1 listed first)"
    );
    value.as_object_mut().expect("an object").remove("firstThrown");
    let back: DuosGateGame = serde_json::from_value(value).expect("reads back");
    assert_eq!(back.first_thrown, None);

    let report = duos_gate_report(DuosOpponent::Random, std::slice::from_ref(&game));
    let mut value = serde_json::to_value(report).expect("serializes");
    assert_eq!(value["thrown"], 1);
    value.as_object_mut().expect("an object").remove("thrown");
    let back: DuosGateReport = serde_json::from_value(value).expect("reads back");
    assert_eq!(back.thrown, 0);
}

#[test]
fn b32_a_starved_ai_team_counts_its_fallbacks_and_fails_the_duos_gate() {
    register_cards();
    // No node to search with: `decide`'s search scores nothing and falls back (decide.rs step 7).
    let starved = SearchBudget {
        nodes: 0,
        lethal_nodes: 0,
        ..DUOS_GATE_BUDGET
    };
    let game = duos_gate_game_with(1, "gate", DuosOpponent::Random, starved, duos_decision);
    assert!(game.fallbacks > 0, "{game:?}");
    let report = duos_gate_report(DuosOpponent::Random, std::slice::from_ref(&game));
    assert_eq!(report.fallbacks, game.fallbacks);
    assert!(!report.passes(), "{report:?}");
}

#[test]
fn b32_a_greedy_run_is_held_to_its_own_floor() {
    let needed = (DUOS_GATE_GREEDY_WIN_FLOOR * DUOS_GATE_GAMES_SMOKE as f64).ceil() as usize;
    let run = |wins: usize| -> DuosGateReport {
        let mut played = every_game_won(DuosOpponent::Greedy);
        for (n, game) in (1..).zip(played.iter_mut()) {
            game.won = n <= wins;
        }
        duos_gate_report(DuosOpponent::Greedy, &played)
    };

    let at_floor = run(needed);
    assert_eq!((at_floor.opponent, at_floor.wins), (DuosOpponent::Greedy, needed));
    assert!(at_floor.passes(), "{at_floor:?}");

    let under = run(needed - 1);
    assert_eq!(under.wins, needed - 1);
    assert!(!under.passes(), "{under:?}");
}

#[test]
fn b32_a_report_counts_only_its_own_opponents_games() {
    let mut played = every_game_won(DuosOpponent::Random);
    played.extend(
        every_game_won(DuosOpponent::Greedy)
            .into_iter()
            .map(|game| DuosGateGame { won: false, ..game }),
    );

    let random = duos_gate_report(DuosOpponent::Random, &played);
    assert_eq!(
        (random.opponent, random.games, random.wins),
        (DuosOpponent::Random, DUOS_GATE_GAMES_SMOKE, DUOS_GATE_GAMES_SMOKE)
    );
    assert!(random.passes(), "{random:?}");

    let greedy = duos_gate_report(DuosOpponent::Greedy, &played);
    assert_eq!(
        (greedy.opponent, greedy.games, greedy.wins),
        (DuosOpponent::Greedy, DUOS_GATE_GAMES_SMOKE, 0)
    );
    assert!(!greedy.passes(), "{greedy:?}");
}

#[test]
fn b32_each_opponent_deals_its_own_seeds() {
    assert_eq!(DuosOpponent::Random.seed("gate", 3), "gate:3");
    assert_eq!(DuosOpponent::Greedy.seed("gate", 3), "gate:greedy:3");
    assert_eq!(DuosOpponent::Random.to_string(), "random");
    assert_eq!(DuosOpponent::Greedy.to_string(), "greedy");
    assert_eq!(DuosOpponent::ALL, [DuosOpponent::Random, DuosOpponent::Greedy]);
}

// R6382000: each gate game keeps a row per AI-team decision, beside the counts and read by none of them

/// The budget `b32_a_starved_ai_team_counts_its_fallbacks_and_fails_the_duos_gate` starves the AI team with.
const STARVED: SearchBudget = SearchBudget {
    nodes: 0,
    lethal_nodes: 0,
    ..DUOS_GATE_BUDGET
};

fn fallback_rows(game: &DuosGateGame) -> usize {
    game.decisions.iter().filter(|row| row.fallback).count()
}

fn panic_rows(game: &DuosGateGame) -> usize {
    game.decisions.iter().map(|row| row.sim_panics).sum()
}

#[test]
fn r6382000_a_starved_gate_game_keeps_one_row_per_ai_decision_matching_its_counts() {
    register_cards();
    let game = duos_gate_game_with(1, "gate", DuosOpponent::Random, STARVED, duos_decision);
    assert!(game.fallbacks > 0, "{game:?}");
    assert!(!game.decisions.is_empty(), "{game:?}");
    assert_eq!(fallback_rows(&game), game.fallbacks);
    assert_eq!(panic_rows(&game), game.sim_panics);
    for pair in game.decisions.windows(2) {
        assert!(pair[0].at < pair[1].at, "{pair:?}");
    }
    for row in &game.decisions {
        assert!(row.at < game.actions, "{row:?} of {} actions", game.actions);
        assert_eq!(row.seat.team(), game.subject, "{row:?}");
        assert_eq!(row.stats.is_some(), row.reason.is_some(), "{row:?}");
        assert_eq!(row.action.is_some(), row.reason.is_some(), "{row:?}");
        // decide's own fallback is the seat's; a fallback it did not call is the wrapper's, which sent
        // something other than decide's action.
        if row.reason == Some(DecisionReason::Fallback) {
            assert!(row.fallback, "{row:?}");
        } else if row.fallback {
            let as_decided = row.action.clone().map(|body| DuosActionBody::Duel { body });
            assert_ne!(Some(&row.body), as_decided.as_ref(), "{row:?}");
        }
    }
    assert!(
        game.decisions
            .iter()
            .any(|row| row.reason == Some(DecisionReason::Fallback)),
        "a starved search falls back: {game:?}"
    );
}

/// A stand-in whose search reports one caught panic on every decision of an odd round.
fn panics_on_odd_rounds(
    state: &DuosState,
    seat: DuosSeat,
    options: &mut AiOptions<'_>,
) -> Option<DuosDecision> {
    let mut decided = duos_decision(state, seat, options)?;
    if state.round % 2 == 1 {
        decided.sim_panics += 1;
        decided
            .first_sim_panic
            .get_or_insert_with(|| format!("round {} at {seat}", state.round));
    }
    Some(decided)
}

#[test]
fn r6382000_panic_rows_match_the_games_panic_count() {
    register_cards();
    let game = duos_gate_game_with(1, "gate", DuosOpponent::Random, STARVED, panics_on_odd_rounds);
    assert!(game.sim_panics > 0, "{game:?}");
    assert_eq!(panic_rows(&game), game.sim_panics);
    assert_eq!(fallback_rows(&game), game.fallbacks);
    let first = game
        .decisions
        .iter()
        .find(|row| row.sim_panics > 0)
        .expect("a panic row");
    let named = game
        .first_sim_panic
        .as_ref()
        .expect("the game names its first panic");
    assert_eq!(first.seat, named.seat);
}

/// A stand-in whose pool-loss count reports a caught panic on every decision.
fn pool_panics_every_decision(
    state: &DuosState,
    seat: DuosSeat,
    options: &mut AiOptions<'_>,
) -> Option<DuosDecision> {
    let mut decided = duos_decision(state, seat, options)?;
    decided.pool_panic = Some(format!("pool loss at round {} by {seat}", state.round));
    Some(decided)
}

#[test]
fn b32_a_gate_game_counts_each_pool_loss_panic_and_names_the_first_seat_and_message() {
    register_cards();
    let calm = duos_gate_game_with(1, "gate", DuosOpponent::Random, STARVED, duos_decision);
    assert_eq!((calm.pool_panics, &calm.first_pool_panic), (0, &None), "{calm:?}");

    let game = duos_gate_game_with(
        1,
        "gate",
        DuosOpponent::Random,
        STARVED,
        pool_panics_every_decision,
    );
    assert!(game.pool_panics > 0, "{game:?}");
    // One per AI-team decision: each is a row or counted cut.
    assert_eq!(
        game.pool_panics,
        game.decisions.len() + game.decisions_cut,
        "{game:?}"
    );
    // Every row's pool flag is kept, so they sum to the game's count (R6382000).
    assert_eq!(
        game.decisions.iter().filter(|row| row.pool_panic).count(),
        game.pool_panics,
        "{game:?}"
    );
    // The stand-in touches only the pool-loss flag: the search's count is the calm game's.
    assert_eq!(game.sim_panics, calm.sim_panics, "{game:?}");
    assert_eq!(game.first_sim_panic, calm.first_sim_panic, "{game:?}");
    let first = game
        .first_pool_panic
        .as_ref()
        .expect("the game names its first pool-loss panic");
    // The first AI-team decision is the first row kept.
    let row = game.decisions.first().expect("a decision row");
    assert_eq!(first.seat, row.seat, "{game:?}");
    assert!(first.message.starts_with("pool loss at round "), "{first:?}");
    assert!(first.message.ends_with(&format!(" by {}", row.seat)), "{first:?}");
    let report = duos_gate_report(DuosOpponent::Random, std::slice::from_ref(&game));
    assert_eq!(report.pool_panics, game.pool_panics);
    assert!(!report.passes(), "{report:?}");
}

/// A stand-in whose pass count reports a caught panic on every decision.
fn pass_panics_every_decision(
    state: &DuosState,
    seat: DuosSeat,
    options: &mut AiOptions<'_>,
) -> Option<DuosDecision> {
    let mut decided = duos_decision(state, seat, options)?;
    decided.pass_panic = Some(format!("passes at round {} by {seat}", state.round));
    Some(decided)
}

#[test]
fn b32_a_gate_game_counts_each_pass_count_panic_and_names_the_first_seat_and_message() {
    register_cards();
    let calm = duos_gate_game_with(1, "gate", DuosOpponent::Random, STARVED, duos_decision);
    assert_eq!((calm.pass_panics, &calm.first_pass_panic), (0, &None), "{calm:?}");

    let game = duos_gate_game_with(
        1,
        "gate",
        DuosOpponent::Random,
        STARVED,
        pass_panics_every_decision,
    );
    assert!(game.pass_panics > 0, "{game:?}");
    // One per AI-team decision: each is a row or counted cut.
    assert_eq!(
        game.pass_panics,
        game.decisions.len() + game.decisions_cut,
        "{game:?}"
    );
    // Every row's pass flag is kept, so they sum to the game's count (R6382000).
    assert_eq!(
        game.decisions.iter().filter(|row| row.pass_panic).count(),
        game.pass_panics,
        "{game:?}"
    );
    // The stand-in touches only the pass flag: the other counts are the calm game's.
    assert_eq!(
        (game.sim_panics, game.pool_panics),
        (calm.sim_panics, calm.pool_panics),
        "{game:?}"
    );
    let first = game
        .first_pass_panic
        .as_ref()
        .expect("the game names its first pass-count panic");
    let row = game.decisions.first().expect("a decision row");
    assert_eq!(first.seat, row.seat, "{game:?}");
    assert!(first.message.starts_with("passes at round "), "{first:?}");
    assert!(first.message.ends_with(&format!(" by {}", row.seat)), "{first:?}");
    let report = duos_gate_report(DuosOpponent::Random, std::slice::from_ref(&game));
    assert_eq!(report.pass_panics, game.pass_panics);
    assert!(!report.passes(), "{report:?}");
}

#[test]
fn b32_a_gate_game_line_without_pass_panic_fields_reads_back_as_none() {
    let mut game = every_game_won(DuosOpponent::Random).remove(0);
    game.pass_panics = 3;
    game.first_pass_panic = Some(jackioh_ai::DuosSimPanic {
        seat: DuosSeat::B1,
        message: "passes broke".to_string(),
    });
    let mut value = serde_json::to_value(&game).expect("serializes");
    assert_eq!(value["passPanics"], 3);
    assert_eq!(value["firstPassPanic"]["seat"], "b1");
    assert_eq!(value["firstPassPanic"]["message"], "passes broke");
    let fields = value.as_object_mut().expect("an object");
    fields.remove("passPanics");
    fields.remove("firstPassPanic");
    let back: DuosGateGame = serde_json::from_value(value).expect("reads back");
    assert_eq!((back.pass_panics, back.first_pass_panic), (0, None));

    let report = duos_gate_report(DuosOpponent::Random, std::slice::from_ref(&game));
    let mut value = serde_json::to_value(report).expect("serializes");
    assert_eq!(value["passPanics"], 3);
    value.as_object_mut().expect("an object").remove("passPanics");
    let back: DuosGateReport = serde_json::from_value(value).expect("reads back");
    assert_eq!(back.pass_panics, 0);
}

#[test]
fn b32_a_gate_game_line_without_pool_panic_fields_reads_back_as_none() {
    let mut game = every_game_won(DuosOpponent::Random).remove(0);
    game.pool_panics = 2;
    game.first_pool_panic = Some(jackioh_ai::DuosSimPanic {
        seat: DuosSeat::A2,
        message: "broke".to_string(),
    });
    let mut value = serde_json::to_value(&game).expect("serializes");
    assert_eq!(value["poolPanics"], 2);
    assert_eq!(value["firstPoolPanic"]["seat"], "a2");
    assert_eq!(value["firstPoolPanic"]["message"], "broke");
    let fields = value.as_object_mut().expect("an object");
    fields.remove("poolPanics");
    fields.remove("firstPoolPanic");
    let back: DuosGateGame = serde_json::from_value(value).expect("reads back");
    assert_eq!((back.pool_panics, back.first_pool_panic), (0, None));

    let report = duos_gate_report(DuosOpponent::Random, std::slice::from_ref(&game));
    let mut value = serde_json::to_value(report).expect("serializes");
    assert_eq!(value["poolPanics"], 2);
    value.as_object_mut().expect("an object").remove("poolPanics");
    let back: DuosGateReport = serde_json::from_value(value).expect("reads back");
    assert_eq!(back.pool_panics, 0);
}

#[test]
fn r6382000_a_decision_row_line_without_pool_panic_reads_back_as_false() {
    let row = DuosDecisionRow {
        at: 1,
        seat: DuosSeat::A1,
        body: DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        },
        action: None,
        reason: None,
        stats: None,
        fallback: false,
        sim_panics: 0,
        pool_panic: true,
        pass_panic: false,
    };
    let mut value = serde_json::to_value(&row).expect("serializes");
    assert_eq!(value["poolPanic"], true);
    value.as_object_mut().expect("an object").remove("poolPanic");
    let back: DuosDecisionRow = serde_json::from_value(value).expect("reads back");
    assert!(!back.pool_panic);
}

#[test]
fn r6382000_a_decision_row_line_without_pass_panic_reads_back_as_false() {
    let row = DuosDecisionRow {
        at: 2,
        seat: DuosSeat::B2,
        body: DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        },
        action: None,
        reason: None,
        stats: None,
        fallback: false,
        sim_panics: 0,
        pool_panic: false,
        pass_panic: true,
    };
    let mut value = serde_json::to_value(&row).expect("serializes");
    assert_eq!(value["passPanic"], true);
    value.as_object_mut().expect("an object").remove("passPanic");
    let back: DuosDecisionRow = serde_json::from_value(value).expect("reads back");
    assert!(!back.pass_panic);
}

#[test]
fn r6382000_the_report_and_verdict_read_no_row() {
    let flagged = DuosDecisionRow {
        at: 0,
        seat: DuosSeat::A1,
        body: DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        },
        action: None,
        reason: Some(DecisionReason::Fallback),
        stats: Some(SearchStats::default()),
        fallback: true,
        sim_panics: 3,
        pool_panic: false,
        pass_panic: false,
    };
    let clean = every_game_won(DuosOpponent::Random);
    let mut marked = clean.clone();
    for game in &mut marked {
        game.decisions = vec![flagged.clone(), flagged.clone()];
        game.decisions_cut = 7;
    }
    let report = duos_gate_report(DuosOpponent::Random, &marked);
    assert!(report.passes(), "{report:?}");
    assert_eq!(report, duos_gate_report(DuosOpponent::Random, &clean));
    assert_eq!((report.fallbacks, report.sim_panics), (0, 0));
}

fn keys(value: &serde_json::Value) -> BTreeSet<String> {
    value.as_object().expect("an object").keys().cloned().collect()
}

#[test]
fn r6382000_a_decision_row_serializes_the_fields_the_analysis_loader_reads() {
    let row = DuosDecisionRow {
        at: 4,
        seat: DuosSeat::B2,
        body: DuosActionBody::Pass {
            instance_id: "c12".to_string(),
        },
        action: Some(ActionBody::EndTurn),
        reason: Some(DecisionReason::Search),
        stats: Some(SearchStats {
            nodes: 9,
            ..SearchStats::default()
        }),
        fallback: false,
        sim_panics: 0,
        pool_panic: true,
        pass_panic: true,
    };
    let value = serde_json::to_value(&row).expect("serializes");
    let want: BTreeSet<String> = [
        "at",
        "seat",
        "body",
        "action",
        "reason",
        "stats",
        "fallback",
        "simPanics",
        "poolPanic",
        "passPanic",
    ]
    .map(String::from)
    .into();
    assert_eq!(keys(&value), want);
    assert_eq!(value["poolPanic"], true);
    assert_eq!(value["passPanic"], true);
    assert_eq!(value["body"]["kind"], "pass");
    assert_eq!(value["body"]["instanceId"], "c12");
    assert_eq!(value["action"]["type"], "endTurn");
    assert_eq!(value["reason"], "search");
    let stats: BTreeSet<String> = [
        "nodes",
        "determinizations",
        "lines",
        "simErrors",
        "simPanics",
        "stoppedBy",
        "replied",
        "worldsScored",
        "replaysCut",
        "score",
    ]
    .map(String::from)
    .into();
    assert_eq!(keys(&value["stats"]), stats);

    let mut game = every_game_won(DuosOpponent::Random).remove(0);
    game.decisions = vec![row];
    let value = serde_json::to_value(&game).expect("serializes");
    let fields = keys(&value);
    for name in [
        "seed",
        "subject",
        "opponent",
        "fallbacks",
        "simPanics",
        "decisions",
        "decisionsCut",
    ] {
        assert!(fields.contains(name), "{name} in {fields:?}");
    }
    assert_eq!(value["decisions"].as_array().map(Vec::len), Some(1));
    let back: DuosGateGame = serde_json::from_value(value).expect("reads back");
    assert_eq!(back, game);
}
