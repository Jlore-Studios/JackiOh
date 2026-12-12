//! `cargo jackioh gate --duos [--games N]`: the Duos gate (#936 B32, S5). `jackioh_ai::duos` plays and
//! measures the games; this file runs them, prints the report and fails under the floor.
//!
//! Two matchups (#1760), one per `DuosOpponent`: the Easy AI team against §10.7's random policy and against
//! a team on the 1v1 greedy baseline, `DUOS_GATE_GAMES_SMOKE` games each without `--games`. Games are pure
//! in their opponent and number, so they run in parallel. A matchup passes when the AI team wins at least
//! `DuosOpponent::win_floor` of them (a draw counts for nothing) with no refused action, AI fallback,
//! caught search panic (#1429), caught pool-loss panic (`DuosGateGame::pool_panics`, B32, #1429) or game
//! that does not fold from its own action log to its live end state
//! (`DuosGateGame::replay_errors`); else the gate exits 1, one message per failed matchup. Each game prints as
//! one `[gate duos]` JSON line, its AI team's per-decision rows included (`DuosGateGame::decisions`,
//! R6382000), and each matchup's report after its games, with each game line's slowest AI-team
//! decision in milliseconds and each report's slowest and mean (R6654000), read by no count or verdict.

use anyhow::{Result, anyhow};
use rayon::prelude::*;
use serde::Serialize;
use std::cell::RefCell;
use std::time::{Duration, Instant};

use jackioh_ai::{
    AiOptions, DUOS_GATE_BUDGET, DUOS_GATE_GAMES_SMOKE, DUOS_GATE_MAX_DECISION_ROWS, DUOS_GATE_SERIES,
    DuosDecision, DuosGateGame, DuosGateReport, DuosOpponent, duos_decision, duos_gate_game_with,
    duos_gate_report,
};
use jackioh_engine::duos::DuosState;
use jackioh_engine::wire::DuosSeat;

use crate::gate::MS_PER_SECOND;

pub fn run(games: Option<usize>) -> Result<()> {
    jackioh_cards::register_all();
    let games = games.unwrap_or(DUOS_GATE_GAMES_SMOKE);
    let numbers: Vec<usize> = (1..=games).collect();
    let mut failures: Vec<String> = Vec::new();
    for opponent in DuosOpponent::ALL {
        let played: Vec<TimedGame> = numbers
            .par_iter()
            .map(|&n| play_timed_game(n, opponent))
            .collect();
        for game in &played {
            println!(
                "[gate duos] {}",
                serde_json::to_string(game).unwrap_or_else(|error| format!("<{error}>"))
            );
        }
        let plain: Vec<DuosGateGame> = played.iter().map(|game| game.game.clone()).collect();
        let report = TimedReport::from_report(duos_gate_report(opponent, &plain), &played);
        println!(
            "[gate duos] {}",
            serde_json::to_string(&report).unwrap_or_else(|error| format!("<{error}>"))
        );
        if let Err(error) = verdict(&report.report, &plain) {
            failures.push(error.to_string());
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(failures.join("\n")))
    }
}

thread_local! {
    /// One game runs whole on one rayon worker, so this thread's buffer of its AI-team decision
    /// durations is sound; cleared and drained per game (rule 4 bans statics in pure crates only).
    static TIMINGS: RefCell<Vec<Duration>> = const { RefCell::new(Vec::new()) };
}

/// `duos_gate_game_with`'s decider timing `duos_decision` (R6654000): one duration per `Some`.
fn timed_decision(state: &DuosState, seat: DuosSeat, options: &mut AiOptions<'_>) -> Option<DuosDecision> {
    let started = Instant::now();
    let decided = duos_decision(state, seat, options);
    if decided.is_some() {
        TIMINGS.with(|timings| timings.borrow_mut().push(started.elapsed()));
    }
    decided
}

/// One game through the timed path (R6654000).
fn play_timed_game(n: usize, opponent: DuosOpponent) -> TimedGame {
    TIMINGS.with(|timings| timings.borrow_mut().clear());
    let game = duos_gate_game_with(n, DUOS_GATE_SERIES, opponent, DUOS_GATE_BUDGET, timed_decision);
    let timings = TIMINGS.with(|timings| std::mem::take(&mut *timings.borrow_mut()));
    TimedGame::from_game(game, &timings)
}

fn ms_of(duration: Duration) -> f64 {
    duration.as_secs_f64() * MS_PER_SECOND
}

/// R6654000: the longest of `timings` with its ordinal (first of equal maxima); None when empty.
fn slowest(timings: &[Duration]) -> Option<(usize, Duration)> {
    let mut longest: Option<(usize, Duration)> = None;
    for (ordinal, &timing) in timings.iter().enumerate() {
        if longest.is_none_or(|(_, held)| timing > held) {
            longest = Some((ordinal, timing));
        }
    }
    longest
}

/// R6654000: one gate game with its AI-team timing, the game flattened so `analysis/` reads the
/// line as before; no count or verdict reads the timing.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct TimedGame {
    #[serde(flatten)]
    game: DuosGateGame,
    /// Longest timed decision in milliseconds; None (never 0) when none was timed.
    slowest_decision_ms: Option<f64>,
    /// Action number the slowest decision was sent at; None past `DUOS_GATE_MAX_DECISION_ROWS`.
    slowest_decision_at: Option<usize>,
    /// The slowest decision's ordinal among the timed decisions.
    slowest_decision_ordinal: Option<usize>,
    timed_decisions: usize,
    decision_ms_total: f64,
}

impl TimedGame {
    fn from_game(game: DuosGateGame, timings: &[Duration]) -> Self {
        let (ordinal, ms) = match slowest(timings) {
            Some((ordinal, longest)) => (Some(ordinal), Some(ms_of(longest))),
            None => (None, None),
        };
        let at = match ordinal {
            Some(ordinal) if ordinal < DUOS_GATE_MAX_DECISION_ROWS => {
                game.decisions.get(ordinal).map(|row| row.at)
            }
            _ => None,
        };
        Self {
            slowest_decision_ms: ms,
            slowest_decision_at: at,
            slowest_decision_ordinal: ordinal,
            timed_decisions: timings.len(),
            decision_ms_total: timings.iter().map(|&timing| ms_of(timing)).sum(),
            game,
        }
    }
}

/// R6654000: one matchup's report with its AI-team timing: the slowest over its games (with
/// seed) and the mean over every timed decision; None when none timed.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct TimedReport {
    #[serde(flatten)]
    report: DuosGateReport,
    slowest_decision_ms: Option<f64>,
    slowest_decision_seed: Option<String>,
    mean_decision_ms: Option<f64>,
}

impl TimedReport {
    fn from_report(report: DuosGateReport, played: &[TimedGame]) -> Self {
        let mut slowest_ms: Option<f64> = None;
        let mut slowest_seed: Option<String> = None;
        let mut total = 0.0;
        let mut count = 0usize;
        for game in played {
            total += game.decision_ms_total;
            count += game.timed_decisions;
            if let Some(ms) = game.slowest_decision_ms
                && slowest_ms.is_none_or(|held| ms > held)
            {
                slowest_ms = Some(ms);
                slowest_seed = Some(game.game.seed.clone());
            }
        }
        Self {
            slowest_decision_ms: slowest_ms,
            slowest_decision_seed: slowest_seed,
            mean_decision_ms: if count > 0 {
                Some(total / count as f64)
            } else {
                None
            },
            report,
        }
    }
}

/// Pass, or an `Err` naming the opponent, the floor, the counts and every offending game (#1429).
fn verdict(report: &DuosGateReport, played: &[DuosGateGame]) -> Result<()> {
    if report.passes() {
        return Ok(());
    }
    let not_won: Vec<String> = played
        .iter()
        .filter(|game| !game.won)
        .map(|game| {
            format!(
                "{} (AI team {}, {})",
                game.seed,
                game.subject,
                game.reason.as_deref().unwrap_or("unfinished")
            )
        })
        .collect();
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
    let fell_back: Vec<String> = played
        .iter()
        .filter(|game| game.fallbacks > 0)
        .map(|game| format!("{} ({} fallbacks)", game.seed, game.fallbacks))
        .collect();
    let panicked: Vec<String> = played
        .iter()
        .filter(|game| game.sim_panics > 0)
        .map(|game| match &game.first_sim_panic {
            Some(first) => format!(
                "{} ({} search panics, the first in {}'s search: {})",
                game.seed, game.sim_panics, first.seat, first.message
            ),
            None => format!("{} ({} search panics)", game.seed, game.sim_panics),
        })
        .collect();
    let pool_panicked: Vec<String> = played
        .iter()
        .filter(|game| game.pool_panics > 0)
        .map(|game| match &game.first_pool_panic {
            Some(first) => format!(
                "{} ({} pool-loss panics, the first in {}'s pool loss: {})",
                game.seed, game.pool_panics, first.seat, first.message
            ),
            None => format!("{} ({} pool-loss panics)", game.seed, game.pool_panics),
        })
        .collect();
    let did_not_replay: Vec<String> = played
        .iter()
        .filter(|game| game.replay_errors > 0)
        .map(|game| {
            format!(
                "{} (AI team {}, {} replay errors)",
                game.seed, game.subject, game.replay_errors
            )
        })
        .collect();
    Err(anyhow!(
        "the Duos gate failed against the {} team: {} wins and {} draws in {} games ({:.3}), {} needed; \
         {} actions refused, none allowed; {} fallback actions, none allowed; {} search panics, none \
         allowed; {} pool-loss panics, none allowed; {} replay errors, none allowed; not won: {}; refused: \
         {}; fell back: {}; panicked: {}; pool loss failed: {}; did not replay: {}",
        report.opponent,
        report.wins,
        report.draws,
        report.games,
        report.rate(),
        report.opponent.win_floor(),
        report.rejected,
        report.fallbacks,
        report.sim_panics,
        report.pool_panics,
        report.replay_errors,
        listed(&not_won),
        listed(&refused),
        listed(&fell_back),
        listed(&panicked),
        listed(&pool_panicked),
        listed(&did_not_replay)
    ))
}

fn listed(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items.join(", ")
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use jackioh_ai::{DUOS_GATE_GREEDY_WIN_FLOOR, DUOS_GATE_WIN_FLOOR, DuosDecisionRow, DuosSimPanic};
    use jackioh_engine::ActionBody;
    use jackioh_engine::wire::{DuosActionBody, DuosSeat, Team};

    fn game(n: usize, won: bool) -> DuosGateGame {
        DuosGateGame {
            seed: format!("{DUOS_GATE_SERIES}:{n}"),
            subject: jackioh_ai::duos_gate_subject(n),
            opponent: DuosOpponent::Random,
            won,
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
            decisions: Vec::new(),
            decisions_cut: 0,
            replay_hash: "00000000".to_string(),
            replay_errors: 0,
        }
    }

    #[test]
    fn b32_the_duos_gate_passes_at_the_floor_and_fails_one_win_under_it() {
        let needed = (DUOS_GATE_WIN_FLOOR * DUOS_GATE_GAMES_SMOKE as f64).ceil() as usize;
        let at_floor: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
            .map(|n| game(n, n <= needed))
            .collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &at_floor), &at_floor).is_ok());

        let under: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, n < needed)).collect();
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &under), &under)
            .unwrap_err()
            .to_string();
        assert!(error.contains(&format!("{DUOS_GATE_SERIES}:{needed}")), "{error}");
    }

    #[test]
    fn b32_the_greedy_matchup_passes_at_its_own_floor_and_fails_one_win_under_it() {
        let greedy = |n: usize, won: bool| DuosGateGame {
            seed: DuosOpponent::Greedy.seed(DUOS_GATE_SERIES, n),
            opponent: DuosOpponent::Greedy,
            ..game(n, won)
        };
        let needed = (DUOS_GATE_GREEDY_WIN_FLOOR * DUOS_GATE_GAMES_SMOKE as f64).ceil() as usize;
        let at_floor: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
            .map(|n| greedy(n, n <= needed))
            .collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Greedy, &at_floor), &at_floor).is_ok());

        let under: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
            .map(|n| greedy(n, n < needed))
            .collect();
        let error = verdict(&duos_gate_report(DuosOpponent::Greedy, &under), &under)
            .unwrap_err()
            .to_string();
        assert!(error.contains("against the greedy team"), "{error}");
        assert!(
            error.contains(&format!("{DUOS_GATE_SERIES}:greedy:{needed}")),
            "{error}"
        );
    }

    #[test]
    fn b32_the_ai_plays_team_a_in_odd_games_and_team_b_in_even_ones() {
        assert_eq!(jackioh_ai::duos_gate_subject(1), Team::A);
        assert_eq!(jackioh_ai::duos_gate_subject(2), Team::B);
    }

    #[test]
    fn b32_a_refused_action_fails_the_duos_gate_with_every_game_won_and_names_its_seed_and_team() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[2].rejected = 2;
        played[2].ai_rejected = 1;
        played[3].rejected = 1;
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "{DUOS_GATE_SERIES}:3 (AI team a, 2 refused, 1 by the AI team)"
            )),
            "{error}"
        );
        assert!(
            error.contains(&format!(
                "{DUOS_GATE_SERIES}:4 (AI team b, 1 refused, 0 by the AI team)"
            )),
            "{error}"
        );
        assert!(error.contains("3 actions refused"), "{error}");
    }

    #[test]
    fn b32_a_replay_error_fails_the_duos_gate_with_every_game_won_and_names_its_seed() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[4].replay_errors = 1;
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!("{DUOS_GATE_SERIES}:5 (AI team a, 1 replay errors)")),
            "{error}"
        );
        assert!(error.contains("1 replay errors, none allowed"), "{error}");
    }

    #[test]
    fn b32_a_fallback_fails_the_duos_gate_with_every_game_won_and_names_its_seed_and_count() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[2].fallbacks = 2;
        played[3].fallbacks = 1;
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "fell back: {DUOS_GATE_SERIES}:3 (2 fallbacks), {DUOS_GATE_SERIES}:4 (1 fallbacks)"
            )),
            "{error}"
        );
        assert!(error.contains("3 fallback actions, none allowed"), "{error}");
        assert!(error.contains("refused: none"), "{error}");
    }

    #[test]
    fn b32_a_search_panic_fails_the_duos_gate_with_every_game_won_and_names_its_seed_seat_and_message() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[2].sim_panics = 2;
        played[2].first_sim_panic = Some(DuosSimPanic {
            seat: DuosSeat::A2,
            message: "a guessed world broke".into(),
        });
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "panicked: {DUOS_GATE_SERIES}:3 (2 search panics, the first in a2's search: a guessed world \
                 broke)"
            )),
            "{error}"
        );
        assert!(error.contains("2 search panics, none allowed"), "{error}");
        assert!(error.contains("fell back: none"), "{error}");
    }

    #[test]
    fn b32_a_pool_loss_panic_fails_the_duos_gate_with_every_game_won_and_names_its_seed_seat_and_message() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[3].pool_panics = 1;
        played[3].first_pool_panic = Some(DuosSimPanic {
            seat: DuosSeat::B1,
            message: "a teammate's board broke".into(),
        });
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "pool loss failed: {DUOS_GATE_SERIES}:4 (1 pool-loss panics, the first in b1's pool loss: a \
                 teammate's board broke)"
            )),
            "{error}"
        );
        assert!(error.contains("1 pool-loss panics, none allowed"), "{error}");
        assert!(error.contains("0 search panics, none allowed"), "{error}");
        assert!(error.contains("; panicked: none"), "{error}");
    }

    #[test]
    fn b32_no_games_is_no_pass() {
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &[]), &[]).is_err());
    }

    fn row(at: usize) -> DuosDecisionRow {
        DuosDecisionRow {
            at,
            seat: DuosSeat::A1,
            body: DuosActionBody::Duel {
                body: ActionBody::EndTurn,
            },
            action: None,
            reason: None,
            stats: None,
            fallback: false,
            sim_panics: 0,
        }
    }

    #[test]
    fn r6654000_slowest_keeps_the_longest_decision_and_its_ordinal() {
        assert_eq!(slowest(&[]), None);
        assert_eq!(
            slowest(&[
                Duration::from_millis(3),
                Duration::from_millis(9),
                Duration::from_millis(5)
            ]),
            Some((1, Duration::from_millis(9)))
        );
        assert_eq!(
            slowest(&[Duration::from_millis(7), Duration::from_millis(7)]),
            Some((0, Duration::from_millis(7)))
        );
        let mut lined = game(1, true);
        lined.decisions = vec![row(4), row(9)];
        let timed = TimedGame::from_game(lined, &[Duration::from_millis(2), Duration::from_millis(6)]);
        assert_eq!(timed.slowest_decision_ordinal, Some(1));
        assert_eq!(timed.slowest_decision_at, Some(9));
        assert_eq!(timed.timed_decisions, 2);
        // Past the row cap, no `at`.
        let mut many = game(1, true);
        many.decisions = (0..=DUOS_GATE_MAX_DECISION_ROWS).map(row).collect();
        let mut timings = vec![Duration::ZERO; DUOS_GATE_MAX_DECISION_ROWS + 1];
        timings[DUOS_GATE_MAX_DECISION_ROWS] = Duration::from_millis(1);
        let past = TimedGame::from_game(many, &timings);
        assert_eq!(past.slowest_decision_ordinal, Some(DUOS_GATE_MAX_DECISION_ROWS));
        assert_eq!(past.slowest_decision_at, None);
        // No timed decision is None, never 0.
        let none = TimedGame::from_game(game(1, true), &[]);
        assert_eq!(none.slowest_decision_ms, None);
        assert_eq!(none.slowest_decision_at, None);
        assert_eq!(none.slowest_decision_ordinal, None);
        assert_eq!(none.timed_decisions, 0);
    }

    #[test]
    fn r6654000_a_one_game_gate_run_reports_a_finite_slowest_decision_that_brackets_every_timing() {
        jackioh_cards::register_all();
        TIMINGS.with(|timings| timings.borrow_mut().clear());
        let wall = Instant::now();
        let live = duos_gate_game_with(
            1,
            DUOS_GATE_SERIES,
            DuosOpponent::Random,
            DUOS_GATE_BUDGET,
            timed_decision,
        );
        let wall_ms = ms_of(wall.elapsed());
        let timings = TIMINGS.with(|timings| std::mem::take(&mut *timings.borrow_mut()));
        let timed = TimedGame::from_game(live, &timings);
        assert!(
            timed.timed_decisions > 0,
            "a gate game times its AI-team decisions"
        );
        let slowest_ms = timed
            .slowest_decision_ms
            .expect("a timed game has a slowest decision");
        assert!(slowest_ms.is_finite() && slowest_ms >= 0.0, "{slowest_ms}");
        let max_ms = ms_of(*timings.iter().max().expect("a decision was timed"));
        assert_eq!(timed.slowest_decision_ms, Some(max_ms));
        for timing in &timings {
            assert!(ms_of(*timing) <= slowest_ms, "{timing:?} over {slowest_ms}");
        }
        assert!(slowest_ms <= wall_ms, "{slowest_ms} over {wall_ms}");
        // Timing cannot change play: the same game untimed.
        let plain = jackioh_ai::duos_gate_game(1, DUOS_GATE_SERIES, DuosOpponent::Random);
        assert_eq!(timed.game.actions, plain.actions);
        assert_eq!(timed.game.won, plain.won);
        assert_eq!(timed.game.replay_hash, plain.replay_hash);
    }

    #[test]
    fn r6654000_the_timed_game_line_keeps_the_original_keys() {
        let lined = game(1, true);
        let timed = TimedGame::from_game(lined.clone(), &[Duration::from_millis(2)]);
        let line = serde_json::to_string(&timed).expect("a timed game serialises");
        let back: DuosGateGame = serde_json::from_str(&line).expect("the timed line reads as its game");
        assert_eq!(back, lined);
        assert!(line.contains("slowestDecisionMs"), "{line}");
    }

    #[test]
    fn r6654000_the_report_mean_is_total_over_count() {
        let first = TimedGame::from_game(
            game(1, true),
            &[Duration::from_millis(10), Duration::from_millis(30)],
        );
        let second = TimedGame::from_game(game(2, false), &[Duration::from_millis(20)]);
        let plain = [first.game.clone(), second.game.clone()];
        let timed =
            TimedReport::from_report(duos_gate_report(DuosOpponent::Random, &plain), &[first, second]);
        assert_eq!(timed.slowest_decision_ms, Some(ms_of(Duration::from_millis(30))));
        assert_eq!(
            timed.slowest_decision_seed.as_deref(),
            Some(format!("{DUOS_GATE_SERIES}:1").as_str())
        );
        let mean = timed.mean_decision_ms.expect("two timed games have a mean");
        let expected = (ms_of(Duration::from_millis(10))
            + ms_of(Duration::from_millis(30))
            + ms_of(Duration::from_millis(20)))
            / 3.0;
        assert!((mean - expected).abs() < 1e-9, "{mean} against {expected}");
        assert_eq!(timed.report.games, 2);
        assert_eq!(timed.report.wins, 1);
        // Nothing timed is nothing reported, never 0.
        let empty = TimedReport::from_report(duos_gate_report(DuosOpponent::Random, &[]), &[]);
        assert_eq!(empty.slowest_decision_ms, None);
        assert_eq!(empty.slowest_decision_seed, None);
        assert_eq!(empty.mean_decision_ms, None);
    }
}
