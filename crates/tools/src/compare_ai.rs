//! `cargo jackioh compare-ai [--against <version|commit>] [--deals N] [--shard k/K] [--out dir]` and
//! `compare-ai merge [dir]` (R10153001, SPEC §9.9): this build's AI against an older one, both on today's
//! cards and rules, each deal played twice with the seats swapped (R850000).
//!
//! The older AI is its commit's `crates/ai/`, built on this checkout's engine and cards in a workspace of its
//! own under `target/ai-compare/<commit>/`, and seated as the arena's `bin:` agent. It is a second package,
//! `jackioh-ai-old`, beside today's: the cards take their judge from `jackioh-ai` (R9991000), so an older AI
//! in its place would change what the cards do. Its agent is today's `agent.rs`, compiled against it.
//! `crates/tools/ai-compare/<version>.patch`, when there is one, is applied to it first: only what today's
//! engine needs to compile it, never a decision.
//!
//! An older AI that cannot be built is `not compared`, which exits 0 and is no pass. The run fails only when
//! today's AI is shown to be worse or a game is not clean.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use indexmap::IndexMap;
use jackioh_ai::{AI_GATE_BUDGET, SearchBudget};
use jackioh_engine::{GameResult, PlayerId, STATS_INTERVAL_Z, Winner};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::arena::{
    AgentSpec, ArenaOutcome, Entrant, deal_edges, deal_games, decided_of, entrant, paired_interval,
    play_game, replays, won_by,
};
use crate::gate::{GateShard, games_to_play, gate_shard, json_files};

/// `cargo jackioh compare-ai …`.
#[derive(clap::Args, Debug)]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<CompareCommand>,
    /// The older AI: a shipped version (`v0.10.1p`) or a commit; default the last release's.
    #[arg(long, value_name = "VERSION|COMMIT")]
    pub against: Option<String>,
    /// The deals to play, each twice with the seats swapped.
    #[arg(long, value_name = "N", default_value_t = COMPARE_DEALS)]
    pub deals: i32,
    /// Play only shard k of K ("k/K") of the deals, and write them to `--out` for `compare-ai merge`.
    #[arg(long, value_name = "k/K")]
    pub shard: Option<String>,
    /// Where a shard writes its deals.
    #[arg(long, value_name = "DIR", default_value = DEFAULT_SHARD_DIR)]
    pub out: PathBuf,
}

#[derive(clap::Subcommand, Debug)]
pub enum CompareCommand {
    /// The verdict on a run played in shards.
    Merge {
        /// The directory the shards wrote their files to.
        #[arg(default_value = DEFAULT_SHARD_DIR)]
        dir: PathBuf,
    },
}

const DEFAULT_SHARD_DIR: &str = "target/ai-compare-shards";

/// R10153001: the deals of a run, 400 games.
const COMPARE_DEALS: i32 = 200;

/// Deal `d`'s seed is `compare-ai:<d>`. No screen or tuning run plays it.
const COMPARE_SERIES: &str = "compare-ai";

/// R10153001: a run that decided fewer deals shows no difference. Six is the fewest that chance sends all one
/// way less than 5% of the time (2 in 64); fewer could agree by chance and leave the interval no width.
const COMPARE_MIN_DECIDED: usize = 6;

/// R10153001: decided deals the report lists, so triage replays those seeds.
const DECIDED_SHOWN: usize = 60;

/// The share of runs in which the decline the report names shows, and its normal quantile.
const DETECT_POWER_PERCENT: i32 = 80;
const DETECT_POWER_Z: f64 = 0.8416;

const OLD_PACKAGE: &str = "jackioh-ai-old";
const OLD_AGENT: &str = "jackioh-old-ai-agent";
/// The compiler's errors a `not compared` quotes.
const QUOTED_ERRORS: usize = 5;
const SHORT_COMMIT: usize = 12;

/// Where a comparison reads and builds.
struct Places {
    /// The git repository the older AI's commit is in.
    history: PathBuf,
    /// The checkout whose engine, cards, `agent.rs` and fixes are used.
    today: PathBuf,
    /// The folder the older AI is built in, a folder a commit.
    scratch: PathBuf,
}

impl Places {
    fn of_this_checkout() -> Result<Places> {
        let today = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let today = std::fs::canonicalize(&today).with_context(|| format!("reading {}", today.display()))?;
        Ok(Places {
            history: today.clone(),
            scratch: today.join("target/ai-compare"),
            today,
        })
    }
}

/// The older AI asked for.
#[derive(Clone, Debug, PartialEq)]
struct Older {
    /// Its version, or its short commit when no version shipped from it; its fix's file is named so.
    name: String,
    commit: String,
}

#[derive(Deserialize)]
struct Shipped {
    version: String,
    commit: String,
}

fn older(today: &Path, against: Option<&str>) -> Result<Older> {
    let path = today.join("crates/cards/patches/shipped.json");
    let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let shipped: Vec<Shipped> =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let found = match against {
        None => Some(shipped.last().context("shipped.json lists no release")?),
        // Newest first: a daily patch ships from the commit of its last micro, and names it.
        Some(asked) => shipped
            .iter()
            .rfind(|release| release.version == asked || release.commit == asked),
    };
    if let Some(release) = found {
        return Ok(Older {
            name: release.version.clone(),
            commit: release.commit.clone(),
        });
    }
    let asked = against.unwrap_or_default();
    if asked.len() < 7 || !asked.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!(
            "compare-ai: {asked:?} is no shipped version (crates/cards/patches/shipped.json) and no commit"
        );
    }
    Ok(Older {
        name: asked.chars().take(SHORT_COMMIT).collect(),
        commit: asked.to_string(),
    })
}

/// What two shards of one run share, and any two runs that differ do not.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Header {
    against: String,
    against_commit: String,
    /// This checkout's commit.
    commit: Option<String>,
    /// The fix applied to the older AI, whole.
    fix: Option<String>,
    catalog: String,
    series: String,
    deals: i32,
}

fn fix_path(name: &str) -> String {
    format!("crates/tools/ai-compare/{name}.patch")
}

/// One deal's two games, in order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Deal {
    deal: i32,
    results: Vec<Option<GameResult>>,
    /// Today's AI's seat in each.
    seats: Vec<PlayerId>,
    /// Why a game is not clean, each naming its seed and seats.
    faults: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ShardFile {
    header: Header,
    shard: String,
    not_compared: Option<String>,
    deals: Vec<Deal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Better,
    Worse,
    NoDifference,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Verdict::Better => "better",
            Verdict::Worse => "worse",
            Verdict::NoDifference => "no difference shown",
        }
    }
}

/// The verdict on the deals' edges for today's AI: its 95% interval all above 0 or all below, once
/// `COMPARE_MIN_DECIDED` deals are decided.
fn verdict_of(edges: &[f64]) -> Verdict {
    let (decided, _, _) = decided_of(edges);
    let (_, low, high) = paired_interval(edges);
    if decided < COMPARE_MIN_DECIDED {
        Verdict::NoDifference
    } else if low > 0.0 {
        Verdict::Better
    } else if high < 0.0 {
        Verdict::Worse
    } else {
        Verdict::NoDifference
    }
}

/// What a run came to.
#[derive(Debug, PartialEq)]
enum Outcome {
    NotCompared {
        header: Header,
        reason: String,
        faults: Vec<String>,
    },
    Compared {
        header: Header,
        deals: Vec<Deal>,
    },
}

/// A win rate, a draw half a win, as an edge in [-1, 1] gives it.
fn win_percent(edge: f64) -> f64 {
    50.0 + 50.0 * edge
}

fn edges_of(deals: &[Deal]) -> Vec<f64> {
    let games: Vec<(Option<GameResult>, PlayerId)> = deals
        .iter()
        .flat_map(|deal| deal.results.iter().copied().zip(deal.seats.iter().copied()))
        .collect();
    deal_edges(&games)
}

/// One game from today's seat: won, lost or drawn with its reason, or unfinished.
fn game_mark(result: Option<GameResult>, seat: PlayerId) -> String {
    match result {
        None => "unfinished".to_string(),
        Some(result) if won_by(Some(result), seat) => {
            format!("won ({})", result.reason.as_str())
        }
        Some(result) if won_by(Some(result), seat.opponent()) => {
            format!("lost ({})", result.reason.as_str())
        }
        Some(result) => format!("drawn ({})", result.reason.as_str()),
    }
}

/// One line per decided deal in deal order, capped with a `+N more` note.
fn decided_table(deals: &[Deal], edges: &[f64]) -> String {
    let mut lines: Vec<String> = deals
        .iter()
        .zip(edges.iter())
        .filter(|(_, edge)| **edge != 0.0)
        .map(|(deal, _)| {
            let marks: Vec<String> = deal
                .results
                .iter()
                .copied()
                .zip(deal.seats.iter().copied())
                .map(|(result, seat)| format!("{} {}", seat.as_str(), game_mark(result, seat)))
                .collect();
            format!("[compare-ai] deal {}: {}", deal.deal, marks.join(" | "))
        })
        .collect();
    if lines.len() > DECIDED_SHOWN {
        let rest = lines.len() - DECIDED_SHOWN;
        lines.truncate(DECIDED_SHOWN);
        lines.push(format!("[compare-ai] +{rest} more decided"));
    }
    if lines.is_empty() {
        String::new()
    } else {
        lines.join("\n") + "\n"
    }
}

impl Outcome {
    fn header(&self) -> &Header {
        match self {
            Outcome::NotCompared { header, .. } | Outcome::Compared { header, .. } => header,
        }
    }

    fn faults(&self) -> Vec<&str> {
        match self {
            Outcome::NotCompared { faults, .. } => faults.iter().map(String::as_str).collect(),
            Outcome::Compared { deals, .. } => deals
                .iter()
                .flat_map(|deal| deal.faults.iter().map(String::as_str))
                .collect(),
        }
    }

    /// The report, its last line the verdict.
    fn text(&self) -> String {
        let header = self.header();
        let fix = header
            .fix
            .as_ref()
            .map(|_| format!(", built with {}", fix_path(&header.against)))
            .unwrap_or_default();
        let who = format!(
            "today's AI ({}) against {}'s ({}){fix}, on catalog {}",
            header.commit.as_deref().unwrap_or("commit unknown"),
            header.against,
            header.against_commit,
            header.catalog
        );
        match self {
            Outcome::NotCompared { reason, .. } => {
                format!("[compare-ai] {who}\n{reason}\n[compare-ai] verdict: not compared")
            }
            Outcome::Compared { deals, .. } => {
                let edges = edges_of(deals);
                let (edge, low, high) = paired_interval(&edges);
                let (decided, won, lost) = decided_of(&edges);
                let games: Vec<(Option<GameResult>, PlayerId)> = deals
                    .iter()
                    .flat_map(|deal| deal.results.iter().copied().zip(deal.seats.iter().copied()))
                    .collect();
                let count = |test: &dyn Fn(Option<GameResult>, PlayerId) -> bool| {
                    games.iter().filter(|(result, seat)| test(*result, *seat)).count()
                };
                // The half-width over its own quantile is the edge's standard error.
                let shown = (high - low) / 2.0 / STATS_INTERVAL_Z * (STATS_INTERVAL_Z + DETECT_POWER_Z);
                // Few decided deals leave the interval little or no width, which is no sign of a sharp run.
                let shows = if decided < COMPARE_MIN_DECIDED {
                    format!(
                        "fewer than {COMPARE_MIN_DECIDED} deals decided, too few to say how small a decline this run shows"
                    )
                } else {
                    format!(
                        "a run this size shows a decline to {:.1}% {DETECT_POWER_PERCENT}% of the time",
                        win_percent(-shown)
                    )
                };
                let table = decided_table(deals, &edges);
                format!(
                    "[compare-ai] {who}\n\
                     [compare-ai] {} games on {} deals: {} won, {} lost, {} drawn; {decided} deals decided, \
                     {won} won twice and {lost} lost twice\n\
                     [compare-ai] edge {edge:.3}, 95% interval [{low:.3}, {high:.3}]: it wins {:.1}% \
                     [{:.1}%, {:.1}%]\n\
                     [compare-ai] {shows}\n\
                     {table}[compare-ai] verdict: {}",
                    games.len(),
                    deals.len(),
                    count(&won_by),
                    count(&|result, seat| won_by(result, seat.opponent())),
                    count(&|result, _| result.is_some_and(|result| result.winner == Winner::Draw)),
                    win_percent(edge),
                    win_percent(low),
                    win_percent(high),
                    verdict_of(&edges).as_str()
                )
            }
        }
    }

    /// `Err` only for a game that is not clean or today's AI shown to be worse.
    fn judged(&self) -> Result<()> {
        let mut problems: Vec<String> = Vec::new();
        let faults = self.faults();
        if !faults.is_empty() {
            problems.push(format!("games not clean:\n{}", faults.join("\n")));
        }
        if let Outcome::Compared { header, deals } = self
            && verdict_of(&edges_of(deals)) == Verdict::Worse
        {
            problems.push(format!("today's AI is worse than {}'s", header.against));
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(anyhow!("compare-ai failed: {}", problems.join("\n")))
        }
    }
}

// Building the older AI

fn capture(command: &mut Command, what: &str) -> Result<Output, String> {
    command.output().map_err(|error| format!("{what}: {error}"))
}

/// The command's output, or why it failed, in its own words.
fn succeed(command: &mut Command, what: &str) -> Result<Output, String> {
    let output = capture(command, what)?;
    if output.status.success() {
        return Ok(output);
    }
    Err(format!(
        "{what}: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

/// Today's root manifest for the older AI's workspace: its two members, and every path in this checkout.
fn scratch_manifest(today: &Path) -> Result<String, String> {
    let path = today.join("Cargo.toml");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("reading {}: {error}", path.display()))?;
    let mut members = 0;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("members = ") {
                members += 1;
                return "members = [\"crates/ai\", \"crates/tools\"]".to_string();
            }
            line.replace(
                "path = \"crates/",
                &format!("path = \"{}/crates/", today.display()),
            )
        })
        .collect();
    if members != 1 {
        return Err(format!(
            "{} has {members} `members` lines, not one",
            path.display()
        ));
    }
    Ok(lines.join("\n") + "\n")
}

const AGENT_MANIFEST: &str = r#"[package]
name = "jackioh-old-ai-agent"
version.workspace = true
edition.workspace = true
publish.workspace = true

[dependencies]
jackioh-ai = { package = "jackioh-ai-old", path = "../ai" }
jackioh-engine = { workspace = true, features = ["testkit"] }
jackioh-cards = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
anyhow = { workspace = true }
clap = { workspace = true }
"#;

const AGENT_MAIN: &str =
    "mod agent;\n\nfn main() -> anyhow::Result<()> {\n    agent::run(agent::Args {})\n}\n";

/// The compiler's first errors, each with its place; all cargo said when it compiled nothing (a manifest).
fn quoted_errors(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().collect();
    let quoted: Vec<String> = lines
        .windows(2)
        .filter(|pair| pair[0].starts_with("error") && pair[1].trim_start().starts_with("-->"))
        .take(QUOTED_ERRORS)
        .map(|pair| format!("{} {}", pair[0], pair[1].trim_start()))
        .collect();
    if quoted.is_empty() {
        stderr.trim().to_string()
    } else {
        quoted.join("\n")
    }
}

/// The commit checked out at `dir`; `None` without git.
fn head_of(dir: &Path) -> Option<String> {
    let head = succeed(
        Command::new("git").args(["rev-parse", "HEAD"]).current_dir(dir),
        "reading HEAD",
    );
    let head = String::from_utf8(head.ok()?.stdout).ok()?;
    Some(head.trim().to_string())
}

/// Builds `older`'s agent and answers its path, or why it cannot be compared.
fn build_older(places: &Places, older: &Older, fix: Option<&str>) -> Result<PathBuf, String> {
    let io = |what: String| move |error: std::io::Error| format!("{what}: {error}");
    let commit = format!("{}^{{commit}}", older.commit);
    succeed(
        Command::new("git")
            .args(["cat-file", "-e", &commit])
            .current_dir(&places.history),
        &format!(
            "commit {} is not in this clone (a CI checkout needs `fetch-depth: 0`)",
            older.commit
        ),
    )?;

    let dir = places.scratch.join(&older.commit);
    let agent = places.today.join("crates/tools/src/agent.rs");
    let agent = std::fs::read_to_string(&agent).map_err(io(format!("reading {}", agent.display())))?;
    let manifest = scratch_manifest(&places.today)?;
    let lock = places.today.join("Cargo.lock");
    let lock = std::fs::read_to_string(&lock).map_err(io(format!("reading {}", lock.display())))?;
    // Written again only when an input changed, so a run's later shards build nothing.
    let inputs = format!(
        "{}\n{agent}\n{manifest}\n{lock}\n{AGENT_MANIFEST}\n{AGENT_MAIN}",
        fix.unwrap_or_default()
    );
    let stamp = dir.join("inputs");
    if std::fs::read_to_string(&stamp).ok().as_deref() != Some(inputs.as_str()) {
        let _ = std::fs::remove_file(&stamp);
        let crates = dir.join("crates");
        if crates.exists() {
            std::fs::remove_dir_all(&crates).map_err(io(format!("clearing {}", crates.display())))?;
        }
        std::fs::create_dir_all(crates.join("tools/src"))
            .map_err(io(format!("creating {}", crates.display())))?;
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            std::fs::write(&path, text).map_err(io(format!("writing {}", path.display())))
        };
        let tar = dir.join("ai.tar");
        succeed(
            Command::new("git")
                .arg("archive")
                .arg("--format=tar")
                .arg("-o")
                .arg(&tar)
                .args([older.commit.as_str(), "crates/ai"])
                .current_dir(&places.history),
            "reading the older crates/ai",
        )?;
        // `-m`: the files are as new as this build. At their commit's time, cargo would read them as unchanged.
        succeed(
            Command::new("tar").arg("-xmf").arg(&tar).arg("-C").arg(&dir),
            "unpacking the older crates/ai",
        )?;
        if let Some(fix) = fix {
            write("fix.patch", fix)?;
            // Out of this repository's sight, where `git apply` would skip paths it holds outside the folder.
            let ceiling = std::fs::canonicalize(&places.scratch)
                .map_err(io(format!("reading {}", places.scratch.display())))?;
            succeed(
                Command::new("git")
                    .args(["apply", "fix.patch"])
                    .env("GIT_CEILING_DIRECTORIES", ceiling)
                    .current_dir(&dir),
                &format!("{} does not apply", fix_path(&older.name)),
            )?;
        }
        let old_manifest = dir.join("crates/ai/Cargo.toml");
        let text = std::fs::read_to_string(&old_manifest)
            .map_err(io(format!("reading {}", old_manifest.display())))?;
        let named = "name = \"jackioh-ai\"";
        if !text.contains(named) {
            return Err(format!("the older crates/ai/Cargo.toml has no `{named}`"));
        }
        write(
            "crates/ai/Cargo.toml",
            &text.replacen(named, &format!("name = \"{OLD_PACKAGE}\""), 1),
        )?;
        write("Cargo.toml", &manifest)?;
        write("crates/tools/Cargo.toml", AGENT_MANIFEST)?;
        write("crates/tools/src/agent.rs", &agent)?;
        write("crates/tools/src/main.rs", AGENT_MAIN)?;
        write("Cargo.lock", &lock)?;
        write("inputs", &inputs)?;
    }

    let target = dir.join("target");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = capture(
        Command::new(cargo)
            .args(["build", "--release", "-p", OLD_AGENT, "--manifest-path"])
            .arg(dir.join("Cargo.toml"))
            // Its own, whatever CARGO_TARGET_DIR says: this build may be running out of that one.
            .arg("--target-dir")
            .arg(&target)
            .env("CARGO_TERM_COLOR", "never")
            // Where this checkout's toolchain file is read.
            .current_dir(&places.today),
        "running cargo",
    )?;
    if !output.status.success() {
        return Err(format!(
            "{}'s crates/ai does not build on today's engine:\n{}\n\
             {} may add what the engine now requires (a field, a match arm giving a new variant no value), \
             never change a decision",
            older.name,
            quoted_errors(&String::from_utf8_lossy(&output.stderr)),
            fix_path(&older.name)
        ));
    }
    Ok(target.join("release").join(OLD_AGENT))
}

// Playing

/// What makes a game not clean, on either seat (B31), each line naming the game and who sat where.
fn faults_of(outcome: &ArenaOutcome) -> Result<Vec<String>> {
    let mut faults = outcome.faults();
    faults.extend(outcome.thrown.iter().map(|thrown| format!("thrown: {thrown}")));
    if outcome.result.is_none() {
        faults.push("no result".to_string());
    }
    if !replays(outcome)? {
        faults.push("its log does not fold to its end".to_string());
    }
    let game = &outcome.game;
    Ok(faults
        .into_iter()
        .map(|fault| {
            format!(
                "{} (today's AI on {}, the older on {}): {fault}",
                game.seed,
                game.a_seat.as_str(),
                game.a_seat.opponent().as_str()
            )
        })
        .collect())
}

/// Plays deal `deal`'s two games, all on this thread, so a hold of its pool shift reaches every draw.
fn play_deal(today: &Entrant, older: &Entrant, deal: i32, budget: SearchBudget) -> Result<Deal> {
    let mut results = Vec::new();
    let mut seats = Vec::new();
    let mut faults = Vec::new();
    for mut game in deal_games(today, older, COMPARE_SERIES, deal, true, None)? {
        game.self_budget = budget;
        let outcome = play_game(&game)?;
        faults.extend(faults_of(&outcome)?);
        results.push(outcome.result);
        seats.push(outcome.game.a_seat);
    }
    Ok(Deal {
        deal,
        results,
        seats,
        faults,
    })
}

/// Plays `deals` whole between today's AI and the older one, in parallel, in the order listed.
fn play_deals(today: &Entrant, older: &Entrant, deals: &[i32], budget: SearchBudget) -> Result<Vec<Deal>> {
    let done = AtomicUsize::new(0);
    deals
        .par_iter()
        .map(|&deal| {
            let played = play_deal(today, older, deal, budget)?;
            let done = done.fetch_add(1, Ordering::Relaxed) + 1;
            eprintln!("compare-ai: {done} of {} deals played", deals.len());
            Ok(played)
        })
        .collect()
}

/// Builds the older AI and plays its deals, or says why it is not compared.
fn compare(places: &Places, against: Option<&str>, deals: i32, played: &[i32]) -> Result<Outcome> {
    let older = older(&places.today, against)?;
    let fix = places.today.join(fix_path(&older.name));
    let fix = match fix.exists() {
        true => Some(std::fs::read_to_string(&fix).with_context(|| format!("reading {}", fix.display()))?),
        false => None,
    };
    let header = Header {
        against: older.name.clone(),
        against_commit: older.commit.clone(),
        commit: head_of(&places.today),
        fix: fix.clone(),
        catalog: jackioh_cards::catalog_version().to_string(),
        series: COMPARE_SERIES.to_string(),
        deals,
    };
    eprintln!("compare-ai: building {}'s AI on today's engine", older.name);
    let seated = build_older(places, &older, fix.as_deref()).and_then(|binary| {
        entrant(&AgentSpec::Bin(binary)).map_err(|error| format!("its agent does not answer: {error:#}"))
    });
    let mut old = match seated {
        Ok(old) => old,
        Err(reason) => {
            return Ok(Outcome::NotCompared {
                header,
                reason,
                faults: Vec::new(),
            });
        }
    };
    let today = entrant(&AgentSpec::SelfAi)?;
    // One ban for both seats, so a deal's two games hold the same decks: an old list knows no newer card.
    old.shadow_ban = today.shadow_ban.clone();
    Ok(Outcome::Compared {
        header,
        deals: play_deals(&today, &old, played, AI_GATE_BUDGET)?,
    })
}

// Shards

fn write_shard(outcome: &Outcome, shard: GateShard, dir: &Path) -> Result<PathBuf> {
    let (not_compared, deals) = match outcome {
        Outcome::NotCompared { reason, .. } => (Some(reason.clone()), Vec::new()),
        Outcome::Compared { deals, .. } => (None, deals.clone()),
    };
    let file = ShardFile {
        header: outcome.header().clone(),
        shard: format!("{}/{}", shard.index, shard.count),
        not_compared,
        deals,
    };
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let path = dir.join(format!("compare-ai-{}-of-{}.json", shard.index, shard.count));
    std::fs::write(&path, format!("{}\n", serde_json::to_string_pretty(&file)?))
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

/// The run its shards make up: every deal once, all of one run. One shard not compared leaves the run so.
fn merge(dir: &Path) -> Result<Outcome> {
    let mut header: Option<Header> = None;
    let mut reason: Option<String> = None;
    let mut played: IndexMap<i32, Deal> = IndexMap::new();
    for path in json_files(dir)? {
        let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let file: ShardFile =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        match &header {
            None => header = Some(file.header),
            Some(first) if *first != file.header => bail!(
                "compare-ai merge: shard {} ({}) is of another run than the first file's: {:?}, not {first:?}",
                file.shard,
                path.display(),
                file.header
            ),
            Some(_) => {}
        }
        reason = reason.or(file.not_compared);
        for deal in file.deals {
            let number = deal.deal;
            if deal.results.len() != 2 || deal.seats.len() != 2 {
                bail!(
                    "compare-ai merge: deal {number} in {} is not two games",
                    path.display()
                );
            }
            if played.insert(number, deal).is_some() {
                bail!("compare-ai merge: deal {number} is played twice");
            }
        }
    }
    let header = header.with_context(|| format!("compare-ai merge: no shard in {}", dir.display()))?;
    if let Some(reason) = reason {
        return Ok(Outcome::NotCompared {
            header,
            reason,
            faults: played.into_values().flat_map(|deal| deal.faults).collect(),
        });
    }
    let missing: Vec<String> = (1..=header.deals)
        .filter(|deal| !played.contains_key(deal))
        .map(|deal| deal.to_string())
        .collect();
    if !missing.is_empty() || played.len() != header.deals as usize {
        bail!(
            "compare-ai merge: of {} deals, {} are here and these are missing: [{}]",
            header.deals,
            played.len(),
            missing.join(", ")
        );
    }
    played.sort_keys();
    Ok(Outcome::Compared {
        header,
        deals: played.into_values().collect(),
    })
}

pub fn run(args: Args) -> Result<()> {
    if let Some(CompareCommand::Merge { dir }) = args.command {
        let outcome = merge(&dir)?;
        println!("{}", outcome.text());
        return outcome.judged();
    }
    if args.deals < 1 {
        bail!("compare-ai: --deals must be at least 1, not {}", args.deals);
    }
    let shard = gate_shard(args.shard.as_deref())?;
    jackioh_cards::register_all();
    let started = Instant::now();
    let played = games_to_play(args.deals, shard);
    let outcome = compare(
        &Places::of_this_checkout()?,
        args.against.as_deref(),
        args.deals,
        &played,
    )?;
    let seconds = started.elapsed().as_secs_f64();
    let Some(shard) = shard else {
        println!("{}", outcome.text());
        println!("[compare-ai] {seconds:.0}s, the older AI's build included");
        return outcome.judged();
    };
    let path = write_shard(&outcome, shard, &args.out)?;
    match &outcome {
        Outcome::NotCompared { .. } => println!("{}", outcome.text()),
        Outcome::Compared { deals, .. } => println!(
            "[compare-ai] shard {}/{}: {} deals, written to {} ({seconds:.0}s); `compare-ai merge` gives the verdict",
            shard.index,
            shard.count,
            deals.len(),
            path.display()
        ),
    }
    // A shard's edge is a share of the run's: only what is not clean fails here.
    let faults = outcome.faults();
    if faults.is_empty() {
        Ok(())
    } else {
        Err(anyhow!("compare-ai: games not clean:\n{}", faults.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::{TEST_BUDGET, entrant_at};
    use crate::scratch::{ScratchDir, ScratchRepo};
    use jackioh_ai::{AI_SKILL_MAX, AI_SKILL_MIN};
    use jackioh_engine::GameOverReason;

    fn this_checkout() -> PathBuf {
        Places::of_this_checkout().unwrap().today
    }

    fn header(deals: i32) -> Header {
        Header {
            against: "v0.0.0".into(),
            against_commit: "0".repeat(40),
            commit: Some("1".repeat(40)),
            fix: None,
            catalog: "v0.0.1".into(),
            series: COMPARE_SERIES.into(),
            deals,
        }
    }

    /// A deal today's AI won `wins` games of.
    fn dealt(deal: i32, wins: usize) -> Deal {
        let seats = vec![PlayerId::P1, PlayerId::P2];
        let results = seats
            .iter()
            .enumerate()
            .map(|(at, seat)| {
                Some(GameResult {
                    winner: Winner::from(if at < wins { *seat } else { seat.opponent() }),
                    reason: GameOverReason::HeroDeath,
                })
            })
            .collect();
        Deal {
            deal,
            results,
            seats,
            faults: Vec::new(),
        }
    }

    fn compared(wins: &[usize]) -> Outcome {
        Outcome::Compared {
            header: header(wins.len() as i32),
            deals: (1..).zip(wins).map(|(deal, wins)| dealt(deal, *wins)).collect(),
        }
    }

    /// `deals` deals against this AI at `skill`, on unrotated pools (#3117), held in each rayon job: a worker
    /// keeps its own shift. A fallback is no fault here: `TEST_BUDGET` can run out before a crowded board's
    /// first line is scored, which the gate's budget does not.
    fn played_against(skill: f64, deals: i32) -> Outcome {
        jackioh_cards::register_all();
        let today = entrant(&AgentSpec::SelfAi).unwrap();
        let other = entrant_at(&AgentSpec::SelfAi, skill).unwrap();
        let played = (1..=deals)
            .into_par_iter()
            .map(|deal| {
                let _unshifted = jackioh_engine::testkit::hold_pool_shift(0);
                let mut played = play_deal(&today, &other, deal, TEST_BUDGET)?;
                played.faults.retain(|fault| !fault.ends_with(" fallbacks"));
                Ok(played)
            })
            .collect::<Result<Vec<Deal>>>();
        Outcome::Compared {
            header: header(deals),
            deals: played.unwrap(),
        }
    }

    #[test]
    fn r10153001_the_ai_against_itself_shows_no_difference() {
        let outcome = played_against(AI_SKILL_MAX, 2);
        let Outcome::Compared { deals, .. } = &outcome else {
            panic!("compared")
        };
        assert_eq!(edges_of(deals), [0.0, 0.0]);
        assert!(outcome.text().ends_with("verdict: no difference shown"));
        outcome.judged().unwrap();
    }

    #[test]
    fn r10153001_a_weakened_ai_is_beaten_and_reads_better() {
        // About two deals in three are decided, twice `COMPARE_MIN_DECIDED`, so a card joining a pool moves
        // rolls but not the verdict.
        let outcome = played_against(AI_SKILL_MIN, 20);
        assert!(outcome.text().ends_with("verdict: better"), "{}", outcome.text());
        outcome.judged().unwrap();
    }

    #[test]
    fn r10153001_the_verdict_reads_the_interval_and_the_decided_floor() {
        // Five deals won twice have an interval of [1, 1] and may still be chance.
        assert_eq!(verdict_of(&[1.0; 5]), Verdict::NoDifference);
        assert_eq!(verdict_of(&[1.0; 6]), Verdict::Better);
        assert_eq!(verdict_of(&[-1.0; 6]), Verdict::Worse);
        assert_eq!(
            verdict_of(&[1.0, 1.0, 1.0, 1.0, -1.0, -1.0, -1.0, 0.0]),
            Verdict::NoDifference
        );
        assert_eq!(verdict_of(&[0.0; 200]), Verdict::NoDifference);
        let split = |up: usize, down: usize| [vec![1.0; up], vec![-1.0; down], vec![0.0; 100]].concat();
        assert_eq!(verdict_of(&split(65, 35)), Verdict::Better);
        assert_eq!(verdict_of(&split(35, 65)), Verdict::Worse);
        assert_eq!(verdict_of(&split(45, 55)), Verdict::NoDifference);
    }

    #[test]
    fn r10153001_the_report_gives_the_edge_the_interval_and_the_decline_it_shows() {
        let wins: Vec<usize> = [vec![2; 45], vec![0; 55], vec![1; 100]].concat();
        let text = compared(&wins).text();
        assert!(
            text.contains("400 games on 200 deals: 190 won, 210 lost, 0 drawn; 100 deals decided"),
            "{text}"
        );
        assert!(
            text.contains("edge -0.050, 95% interval [-0.148, 0.048]: it wins 47.5% [42.6%, 52.4%]"),
            "{text}"
        );
        assert!(
            text.contains("shows a decline to 43.0% 80% of the time"),
            "{text}"
        );

        // Nothing decided: a zero-width interval, which must not read as a run that shows any decline.
        let text = compared(&[1; 200]).text();
        assert!(text.contains("0 deals decided"), "{text}");
        assert!(text.contains("fewer than 6 deals decided"), "{text}");
        assert!(!text.contains("shows a decline to"), "{text}");
    }

    fn decided_deal(
        deal: i32,
        first: Option<GameResult>,
        second: Option<GameResult>,
        seats: [PlayerId; 2],
    ) -> Deal {
        Deal {
            deal,
            results: vec![first, second],
            seats: vec![seats[0], seats[1]],
            faults: Vec::new(),
        }
    }

    fn won(seat: PlayerId, reason: GameOverReason) -> Option<GameResult> {
        Some(GameResult {
            winner: Winner::from(seat),
            reason,
        })
    }

    #[test]
    fn r10153001_decided_deals_listed_before_the_verdict() {
        let outcome = Outcome::Compared {
            header: header(6),
            deals: vec![
                decided_deal(
                    1,
                    won(PlayerId::P1, GameOverReason::HeroDeath),
                    won(PlayerId::P2, GameOverReason::Concede),
                    [PlayerId::P1, PlayerId::P2],
                ),
                decided_deal(
                    2,
                    won(PlayerId::P2, GameOverReason::TurnCap),
                    won(PlayerId::P1, GameOverReason::Concede),
                    [PlayerId::P1, PlayerId::P2],
                ),
                decided_deal(
                    3,
                    won(PlayerId::P1, GameOverReason::HeroDeath),
                    won(PlayerId::P1, GameOverReason::HeroDeath),
                    [PlayerId::P1, PlayerId::P2],
                ),
                decided_deal(
                    4,
                    Some(GameResult {
                        winner: Winner::Draw,
                        reason: GameOverReason::TurnCap,
                    }),
                    Some(GameResult {
                        winner: Winner::Draw,
                        reason: GameOverReason::TurnCap,
                    }),
                    [PlayerId::P1, PlayerId::P2],
                ),
                decided_deal(
                    5,
                    won(PlayerId::P1, GameOverReason::HeroDeath),
                    None,
                    [PlayerId::P1, PlayerId::P2],
                ),
                decided_deal(
                    6,
                    Some(GameResult {
                        winner: Winner::Draw,
                        reason: GameOverReason::TurnCap,
                    }),
                    won(PlayerId::P1, GameOverReason::Concede),
                    [PlayerId::P1, PlayerId::P2],
                ),
            ],
        };
        let text = outcome.text();
        let lines: Vec<&str> = text.lines().collect();
        let verdict_at = lines
            .iter()
            .position(|line| line.starts_with("[compare-ai] verdict: "))
            .expect("verdict line");
        assert_eq!(verdict_at, lines.len() - 1, "{text}");
        let table = &lines[..verdict_at].join("\n");
        for deal in [1, 2, 5, 6] {
            assert!(table.contains(&format!("[compare-ai] deal {deal}:")), "{text}");
        }
        for deal in [3, 4] {
            assert!(!table.contains(&format!("[compare-ai] deal {deal}:")), "{text}");
        }
        // Deal order, with today's seats and both games' results and reasons.
        let deal_lines: Vec<&&str> = lines
            .iter()
            .filter(|line| line.starts_with("[compare-ai] deal "))
            .collect();
        assert_eq!(deal_lines.len(), 4, "{text}");
        assert!(deal_lines[0].contains("deal 1:"), "{text}");
        assert!(deal_lines[0].contains("p1 won (hero-death)"), "{text}");
        assert!(deal_lines[0].contains("p2 won (concede)"), "{text}");
        assert!(deal_lines[1].contains("p1 lost (turn-cap)"), "{text}");
        assert!(deal_lines[1].contains("p2 lost (concede)"), "{text}");
        assert!(deal_lines[2].contains("unfinished"), "{text}");
        assert!(deal_lines[3].contains("drawn (turn-cap)"), "{text}");
        // Parser-safe: neither the verdict nor the progress shape.
        for line in deal_lines {
            assert!(!line.contains("verdict:"), "{line}");
            assert!(!line.starts_with("compare-ai:"), "{line}");
        }
    }

    #[test]
    fn r10153001_decided_table_is_capped() {
        let deals: Vec<Deal> = (1..=200).map(|deal| dealt(deal, 0)).collect();
        let outcome = Outcome::Compared {
            header: header(200),
            deals,
        };
        let text = outcome.text();
        assert!(text.ends_with("verdict: worse"), "{text}");
        let deal_lines: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with("[compare-ai] deal "))
            .collect();
        assert_eq!(deal_lines.len(), DECIDED_SHOWN, "{text}");
        assert!(deal_lines[0].contains("deal 1:"), "{text}");
        assert!(deal_lines[DECIDED_SHOWN - 1].contains(&format!("deal {DECIDED_SHOWN}:")));
        assert!(text.contains("[compare-ai] +140 more decided"), "{text}");
        let tail = &text[text.find("[compare-ai] deal ").expect("table")..];
        assert!(tail.len() <= 10_000, "tail is {} chars", tail.len());
    }

    #[test]
    fn r10153001_only_a_worse_ai_or_an_unclean_game_is_an_error() {
        compared(&[2; 8]).judged().unwrap();
        compared(&[1; 8]).judged().unwrap();
        let worse = compared(&[0; 8]).judged().unwrap_err().to_string();
        assert!(worse.contains("today's AI is worse than v0.0.0's"), "{worse}");

        let mut unclean = compared(&[2; 8]);
        if let Outcome::Compared { deals, .. } = &mut unclean {
            deals[3].faults.push("compare-ai:4: p2: 1 fallbacks".into());
        }
        let error = unclean.judged().unwrap_err().to_string();
        assert!(error.contains("compare-ai:4: p2: 1 fallbacks"), "{error}");

        Outcome::NotCompared {
            header: header(8),
            reason: "it does not build".into(),
            faults: Vec::new(),
        }
        .judged()
        .unwrap();
    }

    fn shard_files(dir: &Path, whole: &Outcome, count: i32) -> Vec<PathBuf> {
        let Outcome::Compared { header, deals } = whole else {
            panic!("compared")
        };
        (1..=count)
            .map(|index| {
                let shard = GateShard { index, count };
                let mine = games_to_play(header.deals, Some(shard));
                let part = Outcome::Compared {
                    header: header.clone(),
                    deals: deals
                        .iter()
                        .filter(|deal| mine.contains(&deal.deal))
                        .cloned()
                        .collect(),
                };
                write_shard(&part, shard, dir).unwrap()
            })
            .collect()
    }

    #[test]
    fn r10153001_shards_hold_whole_deals_and_merge_to_the_unsharded_report() {
        let whole = compared(&[2, 1, 0, 2, 2, 1, 0]);
        let dir = ScratchDir::new("compare-ai-shards");
        let files = shard_files(dir.path(), &whole, 3);
        assert_eq!(merge(dir.path()).unwrap(), whole);

        let second = std::fs::read_to_string(&files[1]).unwrap();
        std::fs::remove_file(&files[1]).unwrap();
        let error = merge(dir.path()).unwrap_err().to_string();
        assert!(error.contains("missing: [2, 5]"), "{error}");

        let mut foreign: ShardFile = serde_json::from_str(&second).unwrap();
        foreign.header.commit = Some("2".repeat(40));
        std::fs::write(&files[1], serde_json::to_string(&foreign).unwrap()).unwrap();
        let error = merge(dir.path()).unwrap_err().to_string();
        assert!(error.contains("is of another run"), "{error}");

        std::fs::write(&files[1], &second).unwrap();
        dir.write("again.json", &second);
        let error = merge(dir.path()).unwrap_err().to_string();
        assert!(error.contains("played twice"), "{error}");
        std::fs::remove_file(dir.path().join("again.json")).unwrap();

        // A shard that could not build leaves the run not compared, whatever the others played.
        let none = Outcome::NotCompared {
            header: whole.header().clone(),
            reason: "it does not build".into(),
            faults: Vec::new(),
        };
        write_shard(&none, GateShard { index: 2, count: 3 }, dir.path()).unwrap();
        let merged = merge(dir.path()).unwrap();
        assert!(
            merged
                .text()
                .ends_with("it does not build\n[compare-ai] verdict: not compared")
        );
        merged.judged().unwrap();
    }

    #[test]
    fn r10153001_an_older_ai_that_cannot_build_is_not_compared() {
        jackioh_cards::register_all();
        let old = ScratchRepo::new("compare-ai-old");
        // An older manifest that names a dependency today's workspace has dropped: cargo stops at once.
        old.write(
            "crates/ai/Cargo.toml",
            "[package]\nname = \"jackioh-ai\"\nversion.workspace = true\nedition.workspace = true\n\n\
             [dependencies]\nlong-gone = { workspace = true }\n",
        );
        old.write("crates/ai/src/lib.rs", "");
        let commit = old.commit("an older AI");
        let scratch = ScratchDir::new("compare-ai-build");
        let places = Places {
            history: old.path().to_path_buf(),
            today: this_checkout(),
            scratch: scratch.path().to_path_buf(),
        };
        let refused = |against: &str, why: &str| {
            let outcome = compare(&places, Some(against), 1, &[1]).unwrap();
            let text = outcome.text();
            assert!(matches!(outcome, Outcome::NotCompared { .. }), "{text}");
            assert!(text.contains(why), "{text}");
            assert!(text.ends_with("verdict: not compared"), "{text}");
            for claim in ["better", "worse", "no difference"] {
                assert!(!text.contains(claim), "{claim}: {text}");
            }
            outcome.judged().unwrap();
        };
        refused(&commit, "does not build on today's engine");
        refused(&commit, "long-gone");
        // A shallow clone.
        refused(&"ab".repeat(20), "is not in this clone");

        let error = compare(&places, Some("v0.0.0"), 1, &[1]).unwrap_err().to_string();
        assert!(error.contains("no shipped version"), "{error}");
    }

    #[test]
    fn r10153001_a_failed_build_quotes_the_compiler_or_all_that_cargo_said() {
        let compiler = "warning: unused\nerror[E0063]: missing field `judged`\n    --> ai/src/duos.rs:1157:20\n     |\n\
                        error: could not compile `jackioh-ai-old` (lib) due to 1 previous error\n";
        assert_eq!(
            quoted_errors(compiler),
            "error[E0063]: missing field `judged` --> ai/src/duos.rs:1157:20"
        );
        let manifest = "error: failed to load manifest\n\nCaused by:\n  no `long-gone`\n";
        assert_eq!(quoted_errors(manifest), manifest.trim());
    }

    #[test]
    fn r10153001_the_older_ai_defaults_to_the_last_release_and_every_fix_names_one() {
        let today = this_checkout();
        let last = older(&today, None).unwrap();
        assert_eq!(older(&today, Some(&last.name)).unwrap(), last);
        assert_eq!(older(&today, Some(&last.commit)).unwrap(), last);
        assert_eq!(last.name, jackioh_cards::catalog_version());
        for file in std::fs::read_dir(today.join("crates/tools/ai-compare")).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            assert_eq!(older(&today, Some(&name)).unwrap().name, name);
        }
    }

    #[test]
    fn r10153001_a_commit_two_versions_shipped_from_is_the_newer_one() {
        let checkout = ScratchDir::new("compare-ai-shipped");
        let patches = checkout.path().join("crates/cards/patches");
        std::fs::create_dir_all(&patches).unwrap();
        let shipped =
            |version: &str, commit: &str| serde_json::json!({ "version": version, "commit": commit });
        let commit = "ab".repeat(20);
        let releases = [
            shipped("v0.0.1", &"cd".repeat(20)),
            shipped("v0.0.1b", &commit),
            shipped("v0.0.2", &commit),
        ];
        std::fs::write(
            patches.join("shipped.json"),
            serde_json::to_string(&releases).unwrap(),
        )
        .unwrap();

        let last = older(checkout.path(), None).unwrap();
        assert_eq!(last.name, "v0.0.2");
        assert_eq!(older(checkout.path(), Some(&commit)).unwrap(), last);
        assert_eq!(older(checkout.path(), Some("v0.0.1b")).unwrap().name, "v0.0.1b");
    }

    #[test]
    #[ignore = "daily: a release build of the engine, the cards and an AI, some four minutes; r10153001_an_older_ai_that_cannot_build_is_not_compared drives the same build to its refusal per pull request"]
    fn r10153001_todays_source_builds_as_an_older_ai() {
        jackioh_cards::register_all();
        let scratch = ScratchDir::new("compare-ai-today");
        let places = Places {
            scratch: scratch.path().to_path_buf(),
            ..Places::of_this_checkout().unwrap()
        };
        let head = head_of(&places.history).unwrap();
        let outcome = compare(&places, Some(&head), 1, &[1]).unwrap();
        let Outcome::Compared { deals, .. } = &outcome else {
            panic!("{}", outcome.text())
        };
        assert_eq!(edges_of(deals), [0.0], "{}", outcome.text());
        outcome.judged().unwrap();
    }

    /// Red when the engine now requires what the last release's AI lacks: add its fix. One deal is too few to
    /// read worse, so a weaker AI does not fail it.
    #[test]
    #[ignore = "daily: a release build of the engine, the cards and the last release's AI, some four minutes; r10153001_an_older_ai_that_cannot_build_is_not_compared drives the same build to its refusal per pull request"]
    fn r10153001_the_last_releases_ai_builds_and_plays() {
        jackioh_cards::register_all();
        let scratch = ScratchDir::new("compare-ai-last");
        let places = Places {
            scratch: scratch.path().to_path_buf(),
            ..Places::of_this_checkout().unwrap()
        };
        // The daily job's clone is shallow.
        let last = older(&places.today, None).unwrap();
        crate::changed::ensure_commit(&places.history, &last.commit).unwrap();
        let outcome = compare(&places, None, 1, &[1]).unwrap();
        assert!(matches!(outcome, Outcome::Compared { .. }), "{}", outcome.text());
        outcome.judged().unwrap();
    }
}
