//! `cargo jackioh puzzle solve <position-or-puzzle.json> [--goal …] [--budget …]` (§17.4, R8353000): the
//! puzzle solver's report on one position, as pretty JSON. A file holding a `position` key is a puzzle,
//! solved for its goal under its catalog version (R767000) unless `--goal` names another; anything else is a
//! bare position, solved under the build's catalog for `--goal`, or for the goal families alone without one.
//! The budget follows the puzzle's tier (a bare position takes Medium's) unless `--budget` names one.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use jackioh_engine::position::GamePosition;
use jackioh_engine::puzzle::PuzzlePolicy;
use jackioh_run::config::{SOLVER_NODES_EASY, SOLVER_NODES_EXTREME, SOLVER_NODES_HARD, SOLVER_NODES_MEDIUM};
use jackioh_run::puzzle::{Goal, Puzzle, SolveReport, budget_for, solve, solve_puzzle};
use serde_json::Value;

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    pub command: PuzzleCommand,
}

#[derive(clap::Subcommand)]
pub enum PuzzleCommand {
    /// Search one turn of a position or puzzle in full and print the solver's report (§17.4).
    Solve {
        /// A `GamePosition` or a `Puzzle` as JSON.
        file: PathBuf,
        /// lethal, win, clearBoard, survive, mirror or reachHealth:N; a puzzle's own goal by default.
        #[arg(long)]
        goal: Option<String>,
        /// easy, medium, hard, extreme or a node count; the puzzle's tier by default, medium for a position.
        #[arg(long)]
        budget: Option<String>,
    },
}

pub fn run(args: Args) -> Result<()> {
    match args.command {
        PuzzleCommand::Solve { file, goal, budget } => {
            let text =
                fs::read_to_string(&file).with_context(|| format!("{} cannot be read", file.display()))?;
            let report = solve_text(&text, goal.as_deref(), budget.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
    }
}

/// The report on `text`, a position or a puzzle, for `goal` at `budget` as the flags spell them.
pub fn solve_text(text: &str, goal: Option<&str>, budget: Option<&str>) -> Result<SolveReport> {
    jackioh_cards::register_all();
    let value: Value = serde_json::from_str(text).context("the file is not JSON")?;
    let goal = goal.map(parse_goal).transpose()?;
    let budget = budget.map(parse_budget).transpose()?;
    let report = if value.get("position").is_some() {
        let mut puzzle: Puzzle = serde_json::from_value(value).context("not a puzzle")?;
        if let Some(goal) = goal {
            puzzle.goal = goal;
        }
        solve_puzzle(&puzzle, budget.unwrap_or_else(|| budget_for(puzzle.tier)))
    } else {
        let position: GamePosition = serde_json::from_value(value).context("not a position")?;
        solve(
            &position,
            goal,
            PuzzlePolicy::V1,
            budget.unwrap_or(SOLVER_NODES_MEDIUM),
        )
    };
    report.map_err(anyhow::Error::msg)
}

fn parse_goal(text: &str) -> Result<Goal> {
    Ok(match text {
        "lethal" => Goal::Lethal,
        "win" => Goal::Win,
        "clearBoard" => Goal::ClearBoard,
        "survive" => Goal::Survive,
        "mirror" => Goal::Mirror,
        _ => match text.strip_prefix("reachHealth:") {
            Some(n) => Goal::ReachHealth {
                n: n.parse()
                    .with_context(|| format!("reachHealth's health {n:?} is no number"))?,
            },
            None => bail!("no goal {text:?}: lethal, win, clearBoard, survive, mirror or reachHealth:N"),
        },
    })
}

fn parse_budget(text: &str) -> Result<u64> {
    Ok(match text {
        "easy" => SOLVER_NODES_EASY,
        "medium" => SOLVER_NODES_MEDIUM,
        "hard" => SOLVER_NODES_HARD,
        "extreme" => SOLVER_NODES_EXTREME,
        _ => text
            .parse()
            .with_context(|| format!("no budget {text:?}: easy, medium, hard, extreme or a node count"))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSITION: &str = r#"{ "seed": "tools-puzzle", "turn": 9, "active": "p1",
        "p1": { "field": ["core-008"] }, "p2": { "health": 4 } }"#;

    #[test]
    fn puzzle_solve_prints_report() {
        let report = solve_text(POSITION, Some("lethal"), Some("easy")).expect("solves");
        assert!(report.finished);
        let goal = report.goal.expect("a goal");
        assert_eq!(goal.solutions.len(), 1);
        // A goal-less position reads only the families; a puzzle's file solves for its own goal.
        assert!(
            solve_text(POSITION, None, Some("100"))
                .expect("solves")
                .goal
                .is_none()
        );
        let puzzle = serde_json::json!({
            "id": "tools-puzzle", "catalogVersion": jackioh_engine::catalog::catalog_version(),
            "generatorVersion": 1, "policyVersion": "v1", "tier": "easy", "goal": { "kind": "lethal" },
            "position": serde_json::from_str::<Value>(POSITION).expect("JSON"), "rating": 1000,
        });
        let solved = solve_text(&puzzle.to_string(), None, None).expect("solves");
        assert_eq!(solved.budget, SOLVER_NODES_EASY);
        assert_eq!(solved.goal.expect("its goal").goal, Goal::Lethal);
        assert!(solve_text(POSITION, Some("reachHealth:x"), None).is_err());
        assert!(solve_text(POSITION, None, Some("lots")).is_err());
    }
}
