//! `cargo jackioh puzzle bg-solve`, `puzzle bg-gen` (§18.15, R9972000 to R9972003) and `puzzle bg-hall` (R9975000).

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use jackioh_run::battlegrounds::{
    BgContent, BgGenerated, BgHallPuzzle, BgPuzzle, BgPuzzleCard, BgPuzzleGoal, BgPuzzleRefused,
    BgPuzzleShop, BgPuzzleSide, BgSolveBudget, BgSolveReport, bg_content, bg_hall_of_fame,
    bg_puzzle_generate, bg_puzzle_judge, bg_puzzle_solve, bg_puzzle_told,
};
use jackioh_run::config::{BG_PUZZLE_SOLVE_FIGHTS, BG_PUZZLE_SOLVE_MOVES, BG_PUZZLE_SOLVE_STEPS};
use jackioh_run::puzzle::Tier;
use rayon::prelude::*;
use serde_json::Value;

#[derive(clap::Args)]
pub struct SolveArgs {
    /// A `BgPuzzle`, or a line of `bg-gen`, as JSON.
    file: PathBuf,
    /// The longest answer looked for.
    #[arg(long, default_value_t = BG_PUZZLE_SOLVE_MOVES)]
    moves: usize,
    /// The actions tried.
    #[arg(long, default_value_t = BG_PUZZLE_SOLVE_STEPS)]
    steps: u64,
    #[arg(long, default_value_t = BG_PUZZLE_SOLVE_FIGHTS)]
    fights: u64,
}

#[derive(clap::Args)]
pub struct GenArgs {
    /// easy, medium or hard.
    #[arg(long)]
    tier: String,
    /// The first seed; with --count n the next are `<seed>-1` to `<seed>-(n-1)`.
    #[arg(long)]
    seed: String,
    #[arg(long, default_value_t = 1)]
    count: u32,
    /// Markdown for a person: the position, the answer and why it is a puzzle.
    #[arg(long)]
    text: bool,
}

pub fn solve(args: &SolveArgs) -> Result<()> {
    let text =
        fs::read_to_string(&args.file).with_context(|| format!("{} cannot be read", args.file.display()))?;
    let budget = BgSolveBudget {
        moves: args.moves,
        steps: args.steps,
        fights: args.fights,
    };
    println!("{}", serde_json::to_string_pretty(&solve_text(&text, budget)?)?);
    Ok(())
}

/// The report on the puzzle in `text`.
fn solve_text(text: &str, budget: BgSolveBudget) -> Result<BgSolveReport> {
    jackioh_cards::register_all();
    let mut value: Value = serde_json::from_str(text).context("the file is not JSON")?;
    if let Some(made) = value.pointer_mut("/generated/puzzle") {
        value = made.take();
    }
    let puzzle: BgPuzzle = serde_json::from_value(value).context("not a Battlegrounds puzzle")?;
    bg_puzzle_solve(&puzzle, &bg_content(), budget).map_err(anyhow::Error::msg)
}

type Made = Result<BgGenerated, BgPuzzleRefused>;

pub fn generate(args: &GenArgs) -> Result<()> {
    let tier = tier_of(&args.tier)?;
    jackioh_cards::register_all();
    let content = bg_content();
    let seeds: Vec<String> = (0..args.count)
        .map(|at| {
            if at == 0 {
                args.seed.clone()
            } else {
                format!("{}-{at}", args.seed)
            }
        })
        .collect();
    // Each seed's is its own function, and they come out in the seeds' order.
    let made: Vec<Made> = seeds
        .par_iter()
        .with_max_len(1)
        .map(|seed| bg_puzzle_generate(seed, tier, &content))
        .collect();
    for (seed, made) in seeds.iter().zip(&made) {
        if args.text {
            println!("{}", told(seed, made, &content));
        } else {
            println!("{}", line(seed, made)?);
        }
    }
    Ok(())
}

/// The Hall of Fame, a row a puzzle, each solved on the cards as they are.
pub fn hall() -> Result<()> {
    jackioh_cards::register_all();
    let content = bg_content();
    let hall = bg_hall_of_fame(&content);
    let rows: Vec<(String, bool)> = hall
        .par_iter()
        .with_max_len(1)
        .enumerate()
        .map(|(at, held)| hall_row(at + 1, held, &content))
        .collect();
    println!("| # | Name | Idea | Answer | Tier | Answers found |\n| --- | --- | --- | --- | --- | --- |");
    for (row, _) in &rows {
        println!("{row}");
    }
    let broken = rows.iter().filter(|(_, holds)| !holds).count();
    if broken > 0 {
        bail!("{broken} of them no longer hold");
    }
    Ok(())
}

/// `held` as the table's row, and whether its answer is still a shortest one.
fn hall_row(number: usize, held: &BgHallPuzzle, content: &BgContent) -> (String, bool) {
    let solved = bg_puzzle_judge(&held.puzzle, &held.solution, content);
    let solved = solved.is_ok_and(|verdict| verdict.solved);
    let report = bg_puzzle_solve(&held.puzzle, content, BgSolveBudget::default());
    let found = report
        .ok()
        .filter(|report| report.moves == Some(held.solution.len()));
    let answers = match &found {
        Some(report) if solved => report.warbands.to_string(),
        _ => "**broken**".into(),
    };
    let told = bg_puzzle_told(&held.puzzle, &held.solution, content);
    let told = told.map_or_else(|refused| refused, |told| told.join("; "));
    let tier = format!("{:?}", held.tier);
    let row = format!(
        "| {number} | {} | {} | {told} | {tier} | {answers} |",
        held.title, held.idea
    );
    (row, solved && found.is_some())
}

fn tier_of(text: &str) -> Result<Tier> {
    match super::parse_tier(text)? {
        Tier::HallOfFame => bail!("no Battlegrounds puzzle is {text}: easy, medium or hard"),
        tier => Ok(tier),
    }
}

fn line(seed: &str, made: &Made) -> Result<String> {
    let line = match made {
        Ok(generated) => serde_json::json!({ "seed": seed, "generated": generated }),
        Err(refused) => serde_json::json!({ "seed": seed, "refused": refused }),
    };
    Ok(serde_json::to_string(&line)?)
}

/// One seed's puzzle as Markdown.
fn told(seed: &str, made: &Made, content: &BgContent) -> String {
    let made = match made {
        Ok(made) => made,
        Err(refused) => return format!("**{seed}**: no puzzle. {}\n", refused.reason),
    };
    let position = &made.puzzle.position;
    let mut out = format!(
        "**{seed}** ({}): {}. Round {}, {} gold\n",
        made.rating,
        goal(made.puzzle.goal),
        position.round,
        position.gold
    );
    let mut row = |name: &str, words: String| {
        if !words.is_empty() {
            let _ = writeln!(out, "- {name}: {words}");
        }
    };
    row("Enemy", side(&position.enemy, content));
    let mut own = side(&position.solver, content);
    if !position.hand.is_empty() {
        let _ = write!(own, "; hand {}", cards(position.hand.iter(), content));
    }
    row("You", own);
    let shops = std::iter::once(&position.shop).chain(&position.refreshes);
    let shops: Vec<String> = shops.map(|shown| shop(shown, content)).collect();
    row("Shop", shops.join("; refreshed "));
    for find in &position.finds {
        let options: Vec<&str> = find.options.iter().map(|id| name(id, content)).collect();
        row("A fused copy finds", options.join(", "));
    }
    row("Answer", made.told.join("; "));
    row("Why", made.why.clone());
    out
}

fn goal(goal: BgPuzzleGoal) -> String {
    match goal {
        BgPuzzleGoal::Win => "win every fight".into(),
        BgPuzzleGoal::WinWith { units } => format!("win every fight with {units} Units left or more"),
        BgPuzzleGoal::Survive => "live through every fight".into(),
        BgPuzzleGoal::WinWithout { .. } => "win every fight without what the goal forbids".into(),
    }
}

fn name<'c>(id: &'c str, content: &'c BgContent) -> &'c str {
    let unit = content.units.get(id).map(|unit| &unit.name);
    let spell = || content.spells.get(id).map(|spell| &spell.name);
    let backrow = || content.backrow.get(id).map(|card| &card.name);
    unit.or_else(spell).or_else(backrow).map_or(id, String::as_str)
}

fn card(card: &BgPuzzleCard, content: &BgContent) -> String {
    let radiant = if card.radiant { "Radiant " } else { "" };
    let stats = content.units.get(&card.id).map_or(String::new(), |unit| {
        let (attack, health) = unit.stats(card.radiant);
        format!(" {}/{}", attack + card.attack, health + card.health)
    });
    let gained: Vec<&str> = card
        .keywords
        .iter()
        .map(|keyword| keyword.kind().as_str())
        .collect();
    let gained = if gained.is_empty() {
        String::new()
    } else {
        format!(" with {}", gained.join(" and "))
    };
    format!("{radiant}{}{stats}{gained}", name(&card.id, content))
}

fn cards<'a>(held: impl Iterator<Item = &'a BgPuzzleCard>, content: &BgContent) -> String {
    let told: Vec<String> = held.map(|held| card(held, content)).collect();
    told.join(", ")
}

fn side(side: &BgPuzzleSide, content: &BgContent) -> String {
    let row = |row: &[Option<BgPuzzleCard>]| {
        let placed = row.iter().enumerate();
        let placed: Vec<String> = placed
            .filter_map(|(at, held)| Some(format!("[{}] {}", at + 1, card(held.as_ref()?, content))))
            .collect();
        placed.join(", ")
    };
    let hero = content.heroes.get(&side.hero);
    let hero = hero.map_or("", |hero| hero.name.as_str());
    let augments = side.augments.iter().filter_map(|id| content.augments.get(id));
    let augments: Vec<&str> = augments.map(|augment| augment.name.as_str()).collect();
    let mut parts = vec![format!("{hero}, Tier {}", side.tier), row(&side.board)];
    if side.backrow.iter().any(Option::is_some) {
        parts.push(format!("backrow {}", row(&side.backrow)));
    }
    if !augments.is_empty() {
        parts.push(format!("augments {}", augments.join(", ")));
    }
    parts.join("; ")
}

fn shop(shop: &BgPuzzleShop, content: &BgContent) -> String {
    let units = shop.units.iter().map(|unit| {
        let held = BgPuzzleCard {
            id: unit.id.clone(),
            attack: unit.attack,
            health: unit.health,
            ..BgPuzzleCard::default()
        };
        card(&held, content)
    });
    let others = shop.spell.iter().chain(&shop.backrow);
    let all: Vec<String> = units
        .chain(others.map(|id| name(id, content).to_string()))
        .collect();
    all.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r9975000_puzzle_bg_hall_tells_a_puzzle_and_marks_a_broken_one() {
        jackioh_cards::register_all();
        let content = bg_content();
        let hall = bg_hall_of_fame(&content);
        let held = &hall[0];
        let (row, holds) = hall_row(1, held, &content);
        let told = bg_puzzle_told(&held.puzzle, &held.solution, &content).expect("a legal answer");
        assert!(
            holds && row.contains(&held.title) && row.contains(&held.idea) && row.contains(&told.join("; "))
        );
        let broken = BgHallPuzzle {
            solution: held.tempting.clone(),
            ..held.clone()
        };
        let (row, holds) = hall_row(1, &broken, &content);
        assert!(!holds && row.contains("**broken**"), "{row}");
    }

    #[test]
    fn puzzle_bg_commands_solve_and_make_puzzles() {
        assert_eq!(tier_of("medium").expect("a tier"), Tier::Medium);
        assert!(tier_of("extreme").is_err());
        assert!(tier_of("impossible").is_err());

        jackioh_cards::register_all();
        let content = bg_content();
        let made = bg_puzzle_generate("s-4", Tier::Medium, &content);
        let words = told("s-4", &made, &content);
        for part in ["- Enemy: ", "- You: ", "- Shop: ", "- Answer: ", "- Why: "] {
            assert!(words.contains(part), "{part}: {words}");
        }
        let written = line("s-4", &made).expect("a line");
        let made = made.expect("a puzzle");
        let bare = serde_json::to_string(&made.puzzle).expect("JSON");
        assert!(!bare.contains("solution"));
        for text in [written, bare.clone()] {
            let report = solve_text(&text, BgSolveBudget::default()).expect("a report");
            assert_eq!(report.moves, Some(made.solution.len()));
            assert!(report.answers.iter().any(|answer| answer.log == made.solution));
        }

        let budget = BgSolveBudget::default();
        assert!(solve_text("no JSON", budget).is_err());
        assert!(solve_text("{}", budget).is_err());
        let other = bare.replace(&made.puzzle.version.content, "another content");
        assert!(solve_text(&other, budget).is_err());
        let refused = Err(BgPuzzleRefused {
            reason: "Nothing.".into(),
            lobbies: 1,
            steps: 2,
            fights: 3,
        });
        assert!(line("x", &refused).expect("a line").contains("\"refused\""));
        assert!(told("x", &refused, &content).contains("Nothing."));
    }
}
