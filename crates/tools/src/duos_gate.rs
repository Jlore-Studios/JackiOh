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
//! R6382000), and each matchup's report after its games.

use anyhow::{Result, anyhow};
use rayon::prelude::*;

use jackioh_ai::{
    DUOS_GATE_GAMES_SMOKE, DUOS_GATE_SERIES, DuosGateGame, DuosGateReport, DuosOpponent, duos_gate_game,
    duos_gate_report,
};

pub fn run(games: Option<usize>) -> Result<()> {
    jackioh_cards::register_all();
    let games = games.unwrap_or(DUOS_GATE_GAMES_SMOKE);
    let numbers: Vec<usize> = (1..=games).collect();
    let mut failures: Vec<String> = Vec::new();
    for opponent in DuosOpponent::ALL {
        let played: Vec<DuosGateGame> = numbers
            .par_iter()
            .map(|&n| duos_gate_game(n, DUOS_GATE_SERIES, opponent))
            .collect();
        for game in &played {
            println!(
                "[gate duos] {}",
                serde_json::to_string(game).unwrap_or_else(|error| format!("<{error}>"))
            );
        }
        let report = duos_gate_report(opponent, &played);
        println!(
            "[gate duos] {}",
            serde_json::to_string(&report).unwrap_or_else(|error| format!("<{error}>"))
        );
        if let Err(error) = verdict(&report, &played) {
            failures.push(error.to_string());
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(failures.join("\n")))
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
    use jackioh_ai::{DUOS_GATE_GREEDY_WIN_FLOOR, DUOS_GATE_WIN_FLOOR, DuosSimPanic};
    use jackioh_engine::wire::{DuosSeat, Team};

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
}
