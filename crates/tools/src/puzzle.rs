//! `cargo jackioh puzzle solve`: the solver's report as pretty JSON (§17.4; a puzzle under its catalog, R767000).
//! `cargo jackioh puzzle gen`: generated puzzles and their reports, one JSON line each (§17.5, R8354000).
//! `cargo jackioh puzzle bg-solve` and `puzzle bg-gen`: the same of Battlegrounds puzzles (§18.15, `puzzle/bg.rs`), and
//! `puzzle bg-hall`: their Hall of Fame as a table, solved anew (R9975000).

mod bg;

use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use jackioh_engine::position::GamePosition;
use jackioh_engine::puzzle::PuzzlePolicy;
use jackioh_run::config::{SOLVER_NODES_EASY, SOLVER_NODES_EXTREME, SOLVER_NODES_HARD, SOLVER_NODES_MEDIUM};
use jackioh_run::puzzle::{
    Goal, GoalFamily, Puzzle, SolveReport, Tier, budget_for, generate, solve, solve_puzzle,
};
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
        /// lethal, win, clearBoard, clearAll, survive, mirror or reachHealth:N; a puzzle's own goal by default.
        #[arg(long)]
        goal: Option<String>,
        /// easy, medium, hard, extreme or a node count; the puzzle's tier by default, medium for a position.
        #[arg(long)]
        budget: Option<String>,
    },
    /// Generate puzzles and print each with its solve report, or why its seed made none (§17.5).
    Gen {
        /// easy, medium, hard or extreme.
        #[arg(long)]
        tier: String,
        /// lethal, mirror, clearBoard, clearAll, survive, reachHealth or win; every one the tier deals by default.
        #[arg(long)]
        goal: Option<String>,
        /// The first seed; with --count n the next are `<seed>-1` to `<seed>-(n-1)`.
        #[arg(long)]
        seed: String,
        #[arg(long, default_value_t = 1)]
        count: u32,
    },
    /// Search a Battlegrounds puzzle's shop turn for its shortest answers and print the report (§18.15).
    BgSolve(bg::SolveArgs),
    /// Generate Battlegrounds puzzles and print each with its answer, or why its seed made none (§18.15).
    BgGen(bg::GenArgs),
    /// Solve every puzzle of Battlegrounds' Hall of Fame and print them as a Markdown table, one that broke marked.
    BgHall,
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
        PuzzleCommand::Gen {
            tier,
            goal,
            seed,
            count,
        } => {
            let tier = parse_tier(&tier)?;
            let families = match goal {
                Some(goal) => vec![parse_family(&goal)?],
                None => GoalFamily::of_tier(tier).to_vec(),
            };
            jackioh_cards::register_all();
            for at in 0..count {
                let seed = if at == 0 {
                    seed.clone()
                } else {
                    format!("{seed}-{at}")
                };
                for family in &families {
                    println!("{}", gen_line(&seed, tier, *family)?);
                }
            }
            Ok(())
        }
        PuzzleCommand::BgSolve(args) => bg::solve(&args),
        PuzzleCommand::BgGen(args) => bg::generate(&args),
        PuzzleCommand::BgHall => bg::hall(),
    }
}

/// One generated puzzle with its report, or why its seed made none, as a JSON line.
pub fn gen_line(seed: &str, tier: Tier, family: GoalFamily) -> Result<String> {
    let line = match generate(seed, tier, family, jackioh_engine::catalog::catalog_version()) {
        Ok(generated) => serde_json::json!({ "seed": seed, "family": family, "generated": generated }),
        Err(refused) => serde_json::json!({ "seed": seed, "family": family, "refused": refused }),
    };
    Ok(serde_json::to_string(&line)?)
}

fn parse_tier(text: &str) -> Result<Tier> {
    Ok(match text {
        "easy" => Tier::Easy,
        "medium" => Tier::Medium,
        "hard" => Tier::Hard,
        // R8365000: the Hall of Fame's candidates.
        "extreme" => Tier::HallOfFame,
        _ => bail!("no tier {text:?} generates: easy, medium, hard or extreme"),
    })
}

fn parse_family(text: &str) -> Result<GoalFamily> {
    GoalFamily::ALL
        .into_iter()
        .find(|family| family.name() == text)
        .with_context(|| {
            format!(
                "no goal family {text:?}: lethal, mirror, clearBoard, clearAll, survive, reachHealth or win"
            )
        })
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
        "clearAll" => Goal::ClearAll,
        "survive" => Goal::Survive,
        "mirror" => Goal::Mirror,
        _ => match text.strip_prefix("reachHealth:") {
            Some(n) => Goal::ReachHealth {
                n: n.parse()
                    .with_context(|| format!("reachHealth's health {n:?} is no number"))?,
            },
            None => {
                bail!("no goal {text:?}: lethal, win, clearBoard, clearAll, survive, mirror or reachHealth:N")
            }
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

    #[test]
    fn puzzle_gen_reads_its_flags() {
        assert_eq!(parse_tier("medium").expect("a tier"), Tier::Medium);
        assert!(parse_tier("hallOfFame").is_err());
        for family in GoalFamily::ALL {
            assert_eq!(parse_family(family.name()).expect("a family"), family);
        }
        assert!(parse_family("reachHealth:5").is_err());
        jackioh_cards::register_all();
        let refused: Value = serde_json::from_str(
            &gen_line("tools-refused-b", Tier::HallOfFame, GoalFamily::Win).expect("a line"),
        )
        .expect("JSON");
        assert!(refused["refused"]["reason"].is_string(), "{refused}");
    }
}
