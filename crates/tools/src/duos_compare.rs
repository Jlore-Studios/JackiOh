//! `cargo jackioh duos-compare --before <file> --after <file>`: the Duos screen (R8199000).
//! It pairs two `gate --duos` runs over the same seeds and reports the candidate AI team's edge,
//! the 1v1 screens' keep-or-revert read for a change confined to the Duos co-op team.
//!
//! ```text
//! cargo jackioh gate --duos --games 200 > before.jsonl   # control; exit code ignored
//! cargo jackioh gate --duos --games 200 > after.jsonl    # candidate; exit code ignored
//! cargo jackioh duos-compare --before before.jsonl --after after.jsonl
//! ```
//!
//! A game line is a `[gate duos]` line whose JSON holds a top-level `seed` (unique across both
//! matchups); report lines carry none. Only `seed`, `won`, `drawn`, `reason` and `actions` are
//! parsed, and every other line is ignored.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use indexmap::IndexMap;

use crate::arena::{SCREEN_MIN_DECIDED, decided_of, paired_interval};

/// Two `gate --duos` runs over the same seeds compared (R8199000).
#[derive(clap::Args, Debug, Clone, PartialEq)]
pub struct Args {
    /// Before: `gate --duos` stdout files, read in order.
    #[arg(long, required = true, num_args = 1.., value_name = "FILE")]
    pub before: Vec<PathBuf>,
    /// After: the run on the build after the change.
    #[arg(long, required = true, num_args = 1.., value_name = "FILE")]
    pub after: Vec<PathBuf>,
}

/// Each `gate --duos` stdout line's prefix.
const GATE_DUOS_PREFIX: &str = "[gate duos] ";

/// A game line's comparison fields (R8199000); the rest of the line is ignored.
#[derive(Debug, Clone, PartialEq)]
struct DuosGame {
    seed: String,
    won: bool,
    drawn: bool,
    reason: Option<String>,
    actions: u64,
}

/// One game's score for the candidate team: win 1, draw 0.5, else 0 (`reason: null` is 0).
fn score(game: &DuosGame) -> f64 {
    if game.won {
        1.0
    } else if game.drawn {
        0.5
    } else {
        0.0
    }
}

/// The game of a `[gate duos]` line holding a top-level `seed`, or `None` for any other
/// line. A broken game line names its file and line.
fn parse_line(line: &str, file: &str, lineno: usize) -> Result<Option<DuosGame>> {
    let Some(json) = line.strip_prefix(GATE_DUOS_PREFIX) else {
        return Ok(None);
    };
    let value: serde_json::Value = serde_json::from_str(json)
        .with_context(|| format!("{file}:{lineno}: no JSON after `{GATE_DUOS_PREFIX}`"))?;
    let Some(seed) = value.get("seed").and_then(|seed| seed.as_str()) else {
        return Ok(None);
    };
    let missing = |name: &str| format!("{file}:{lineno}: game {seed} has no `{name}`");
    let won = value
        .get("won")
        .and_then(|won| won.as_bool())
        .ok_or_else(|| anyhow!(missing("won")))?;
    let drawn = value
        .get("drawn")
        .and_then(|drawn| drawn.as_bool())
        .ok_or_else(|| anyhow!(missing("drawn")))?;
    let actions = value
        .get("actions")
        .and_then(|actions| actions.as_u64())
        .ok_or_else(|| anyhow!(missing("actions")))?;
    Ok(Some(DuosGame {
        seed: seed.to_string(),
        won,
        drawn,
        reason: value
            .get("reason")
            .and_then(|reason| reason.as_str())
            .map(str::to_string),
        actions,
    }))
}

/// Both sides' games by seed. A seed twice on one side (a concatenated run) is an error.
fn read_side(files: &[PathBuf], side: &str) -> Result<IndexMap<String, DuosGame>> {
    let mut games: IndexMap<String, DuosGame> = IndexMap::new();
    for file in files {
        let shown = file.display().to_string();
        let text = std::fs::read_to_string(file).with_context(|| format!("reading {side} file {shown}"))?;
        for (index, line) in text.lines().enumerate() {
            let Some(game) = parse_line(line, &shown, index + 1)? else {
                continue;
            };
            if games.contains_key(&game.seed) {
                return Err(anyhow!(
                    "{side} file {shown} holds seed {} twice: a concatenated run cannot pair (R8199000)",
                    game.seed
                ));
            }
            games.insert(game.seed.clone(), game);
        }
    }
    Ok(games)
}

/// Whether two paired lines differ in `won`, `drawn`, `reason` or `actions` (R8199000).
fn diverged(before: &DuosGame, after: &DuosGame) -> bool {
    before.won != after.won
        || before.drawn != after.drawn
        || before.reason != after.reason
        || before.actions != after.actions
}

/// The screen's verdict (R8199000, R4319000): inconclusive below `SCREEN_MIN_DECIDED`
/// decided deals, else kept only when the interval's low end is above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Keep,
    Drop,
    Inconclusive,
}

fn verdict_of(edge_low: f64, decided: usize) -> Verdict {
    if decided < SCREEN_MIN_DECIDED {
        Verdict::Inconclusive
    } else if edge_low > 0.0 {
        Verdict::Keep
    } else {
        Verdict::Drop
    }
}

/// Two `gate --duos` runs compared, the candidate team's edge deal by deal (R8199000).
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub deals: usize,
    pub edge: f64,
    pub edge_low: f64,
    pub edge_high: f64,
    /// Deals with a nonzero edge, split into candidate-only and control-only wins (one game a
    /// side, not the deal screen's seat-swapped pairs).
    pub decided: usize,
    pub candidate_only: usize,
    pub control_only: usize,
    /// Deals whose lines differ (see `diverged`).
    pub diverged: usize,
    /// Seeds one side only played, left out and counted (R1284000).
    pub left_out_before: usize,
    pub left_out_after: usize,
    pub verdict: Verdict,
}

/// Join the sides on `seed` (R8199000); a seed on one side only is left out, none in common is
/// an error.
fn compare(before: &IndexMap<String, DuosGame>, after: &IndexMap<String, DuosGame>) -> Result<Comparison> {
    let mut edges: Vec<f64> = Vec::new();
    let mut diverged_count = 0usize;
    let mut left_out_before = 0usize;
    for (seed, before_game) in before {
        let Some(after_game) = after.get(seed) else {
            left_out_before += 1;
            continue;
        };
        edges.push(score(after_game) - score(before_game));
        if diverged(before_game, after_game) {
            diverged_count += 1;
        }
    }
    if edges.is_empty() {
        return Err(anyhow!(
            "no seed is on both sides: two runs over the same seeds pair (R8199000)"
        ));
    }
    let left_out_after = after.len() - edges.len();
    let (edge, edge_low, edge_high) = paired_interval(&edges);
    // +1 is the candidate's win alone and −1 the control's: one game a side.
    let (decided, candidate_only, control_only) = decided_of(&edges);
    Ok(Comparison {
        deals: edges.len(),
        edge,
        edge_low,
        edge_high,
        decided,
        candidate_only,
        control_only,
        diverged: diverged_count,
        left_out_before,
        left_out_after,
        verdict: verdict_of(edge_low, decided),
    })
}

/// An edge share with its sign.
fn signed(share: f64) -> String {
    format!("{share:+.3}")
}

/// The comparison as text lines (R8199000).
pub fn render(comparison: &Comparison) -> String {
    let mut lines = vec![
        "duos screen: the candidate AI team's edge over the control on the same co-op deals (R8199000)"
            .to_string(),
        format!(
            "  deals  {} on both sides, edge {} ({} to {}), {} decided ({} candidate-only wins, {} control-only wins), {} diverged",
            comparison.deals,
            signed(comparison.edge),
            signed(comparison.edge_low),
            signed(comparison.edge_high),
            comparison.decided,
            comparison.candidate_only,
            comparison.control_only,
            comparison.diverged,
        ),
    ];
    if comparison.verdict == Verdict::Inconclusive {
        lines.push(format!(
            "  inconclusive: only {} of {} deals decided (R4319000)",
            comparison.decided, SCREEN_MIN_DECIDED
        ));
    }
    if comparison.left_out_before + comparison.left_out_after > 0 {
        lines.push(format!(
            "  left out: {} seed(s) before only and {} after only",
            comparison.left_out_before, comparison.left_out_after
        ));
    }
    lines.push(
        match comparison.verdict {
            Verdict::Keep => "  verdict: keep (the low end of the edge interval is above 0)",
            Verdict::Drop => "  verdict: drop (the low end of the edge interval is not above 0)",
            Verdict::Inconclusive => "  verdict: inconclusive (it neither keeps nor drops the change)",
        }
        .to_string(),
    );
    lines.join("\n")
}

pub fn run(args: Args) -> Result<()> {
    let before = read_side(&args.before, "before")?;
    let after = read_side(&args.after, "after")?;
    println!("{}", render(&compare(&before, &after)?));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One game line with the parsed fields; the rest is noise.
    fn game_line(seed: &str, won: bool, drawn: bool, reason: Option<&str>, actions: u64) -> String {
        let reason = match reason {
            Some(reason) => format!("\"{reason}\""),
            None => "null".to_string(),
        };
        format!(
            "[gate duos] {{\"seed\":\"{seed}\",\"won\":{won},\"drawn\":{drawn},\"reason\":{reason},\"actions\":{actions}}}"
        )
    }

    /// A matchup report line: no top-level `seed`.
    fn report_line() -> String {
        "[gate duos] {\"opponent\":\"random\",\"games\":6,\"wins\":5,\"draws\":1,\"rejected\":0,\"fallbacks\":0,\"slowestDecisionMs\":4.2,\"slowestDecisionSeed\":\"duos-gate:v1:2\",\"meanDecisionMs\":1.1}".to_string()
    }

    fn write_side(name: &str, lines: &[String]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("jackioh-duos-compare-{name}-{}", std::process::id()));
        std::fs::write(&path, lines.join("\n")).expect("test fixture writes");
        path
    }

    /// Ten deals with hand-worked edges [+1 ×3, +0.5, 0 ×3, −1, −0.5 ×2]: mean 0.15,
    /// half-width 0.4394850522, decided 7 (3 candidate-only, 1 control-only wins), all but the
    /// identical drawn deal diverged.
    fn fixture_lines() -> (Vec<String>, Vec<String>) {
        let before = vec![
            game_line("duos-gate:v1:1", false, false, Some("poolEmptied"), 41),
            game_line("duos-gate:v1:2", false, false, Some("turnCap"), 60),
            game_line("duos-gate:v1:greedy:1", false, false, Some("poolEmptied"), 38),
            game_line("duos-gate:v1:3", false, false, Some("poolEmptied"), 50),
            game_line("duos-gate:v1:4", false, true, Some("turnCap"), 60),
            game_line("duos-gate:v1:greedy:2", true, false, Some("poolEmptied"), 44),
            game_line("duos-gate:v1:5", false, false, Some("poolEmptied"), 52),
            game_line("duos-gate:v1:greedy:3", true, false, Some("poolEmptied"), 40),
            game_line("duos-gate:v1:6", true, false, Some("turnCap"), 60),
            game_line("duos-gate:v1:greedy:4", false, true, Some("turnCap"), 60),
        ];
        let after = vec![
            game_line("duos-gate:v1:1", true, false, Some("poolEmptied"), 55),
            game_line("duos-gate:v1:2", true, false, Some("turnCap"), 63),
            game_line("duos-gate:v1:greedy:1", true, false, Some("poolEmptied"), 38),
            game_line("duos-gate:v1:3", false, true, Some("turnCap"), 60),
            game_line("duos-gate:v1:4", false, true, Some("turnCap"), 60),
            game_line("duos-gate:v1:greedy:2", true, false, Some("poolEmptied"), 47),
            game_line("duos-gate:v1:5", false, false, Some("turnCap"), 60),
            game_line("duos-gate:v1:greedy:3", false, false, Some("poolEmptied"), 58),
            game_line("duos-gate:v1:6", false, true, Some("turnCap"), 60),
            // Thrown: `reason: null` scores 0.
            game_line("duos-gate:v1:greedy:4", false, false, None, 12),
        ];
        (before, after)
    }

    #[test]
    fn r8199000_the_edge_interval_and_decided_split_match_hand_values() {
        let (before_games, after_games) = fixture_lines();
        let mut before = vec![report_line(), String::new()];
        before.extend(before_games);
        before.push("[gate duos-slowest-position] {\"seed\":\"duos-gate:v1:2\"}".to_string());
        let mut after = vec![String::new(), report_line()];
        after.extend(after_games);
        let before_path = write_side("hand-before", &before);
        let after_path = write_side("hand-after", &after);
        let compared = compare(
            &read_side(std::slice::from_ref(&before_path), "before").expect("before parses"),
            &read_side(std::slice::from_ref(&after_path), "after").expect("after parses"),
        )
        .expect("ten common seeds pair");
        let _ = std::fs::remove_file(&before_path);
        let _ = std::fs::remove_file(&after_path);
        assert_eq!(compared.deals, 10);
        assert!((compared.edge - 0.15).abs() < 1e-12, "edge {}", compared.edge);
        assert!(
            (compared.edge_low - -0.2894850522).abs() < 1e-9,
            "low {}",
            compared.edge_low
        );
        assert!(
            (compared.edge_high - 0.5894850522).abs() < 1e-9,
            "high {}",
            compared.edge_high
        );
        assert_eq!(compared.decided, 7);
        assert_eq!(compared.candidate_only, 3);
        assert_eq!(compared.control_only, 1);
        assert_eq!(compared.diverged, 9);
        assert_eq!(compared.left_out_before, 0);
        assert_eq!(compared.left_out_after, 0);
        assert_eq!(compared.verdict, Verdict::Inconclusive);
        let text = render(&compared);
        assert!(text.contains("edge +0.150 (-0.289 to +0.589)"), "{text}");
        assert!(
            text.contains("7 decided (3 candidate-only wins, 1 control-only wins)"),
            "{text}"
        );
        assert!(text.contains("9 diverged"), "{text}");
        assert!(text.contains("verdict: inconclusive"), "{text}");
    }

    #[test]
    fn r8199000_identical_outputs_screen_at_zero_and_inconclusive() {
        let (before_games, _) = fixture_lines();
        let before = write_side("same", &before_games);
        let after = write_side("same-after", &before_games);
        let compared = compare(
            &read_side(std::slice::from_ref(&before), "before").expect("before parses"),
            &read_side(std::slice::from_ref(&after), "after").expect("after parses"),
        )
        .expect("same seeds pair");
        let _ = std::fs::remove_file(&before);
        let _ = std::fs::remove_file(&after);
        assert_eq!(compared.deals, 10);
        assert_eq!(compared.edge, 0.0);
        assert_eq!(compared.decided, 0);
        assert_eq!(compared.diverged, 0);
        assert_eq!(compared.verdict, Verdict::Inconclusive);
        assert!(render(&compared).contains("verdict: inconclusive"));
    }

    #[test]
    fn r8199000_a_seed_on_one_side_is_left_out_and_counted() {
        let before = write_side(
            "left-before",
            &[
                game_line("duos-gate:v1:1", true, false, Some("poolEmptied"), 41),
                game_line("duos-gate:v1:2", false, false, Some("poolEmptied"), 41),
            ],
        );
        let after = write_side(
            "left-after",
            &[
                game_line("duos-gate:v1:1", false, false, Some("poolEmptied"), 41),
                game_line("duos-gate:v1:3", true, false, Some("poolEmptied"), 41),
            ],
        );
        let compared = compare(
            &read_side(std::slice::from_ref(&before), "before").expect("before parses"),
            &read_side(std::slice::from_ref(&after), "after").expect("after parses"),
        )
        .expect("one common seed pairs");
        let _ = std::fs::remove_file(&before);
        let _ = std::fs::remove_file(&after);
        assert_eq!(compared.deals, 1);
        assert_eq!(compared.left_out_before, 1);
        assert_eq!(compared.left_out_after, 1);
        assert!(render(&compared).contains("1 seed(s) before only and 1 after only"));
    }

    #[test]
    fn r8199000_a_duplicate_seed_is_refused() {
        let path = write_side(
            "dup",
            &[
                game_line("duos-gate:v1:1", true, false, Some("poolEmptied"), 41),
                game_line("duos-gate:v1:1", false, false, Some("poolEmptied"), 41),
            ],
        );
        let error = read_side(std::slice::from_ref(&path), "before").expect_err("duplicate seed refuses");
        let _ = std::fs::remove_file(&path);
        assert!(error.to_string().contains("twice"), "{error:#}");
    }

    #[test]
    fn r8199000_no_common_seed_is_refused() {
        let before = write_side(
            "none-before",
            &[game_line("duos-gate:v1:1", true, false, Some("poolEmptied"), 41)],
        );
        let after = write_side(
            "none-after",
            &[game_line("duos-gate:v1:2", true, false, Some("poolEmptied"), 41)],
        );
        let error = compare(
            &read_side(std::slice::from_ref(&before), "before").expect("before parses"),
            &read_side(std::slice::from_ref(&after), "after").expect("after parses"),
        )
        .expect_err("no common seed refuses");
        let _ = std::fs::remove_file(&before);
        let _ = std::fs::remove_file(&after);
        assert!(
            error.to_string().contains("no seed is on both sides"),
            "{error:#}"
        );
    }

    #[test]
    fn r8199000_only_game_lines_are_read() {
        // A real flattened `TimedGame` shape; only its game fields read.
        let real = "[gate duos] {\"seed\":\"duos-gate:v1:7\",\"subject\":\"B\",\"opponent\":\"greedy\",\"won\":true,\"drawn\":false,\"reason\":\"poolEmptied\",\"actions\":44,\"rejected\":0,\"slowestDecisionMs\":4.2,\"slowestDecisionAt\":9,\"slowestDecisionOrdinal\":2,\"timedDecisions\":3,\"decisionMsTotal\":9.9}".to_string();
        let lines = [
            String::new(),
            "not a gate line".to_string(),
            report_line(),
            "[gate 1v1] {\"seed\":\"other\"}".to_string(),
            real.clone(),
        ];
        let mut parsed = 0;
        for (index, line) in lines.iter().enumerate() {
            if parse_line(line, "test", index + 1)
                .expect("noise never errors")
                .is_some()
            {
                parsed += 1;
            }
        }
        assert_eq!(parsed, 1);
        let game = parse_line(&real, "test", 1)
            .expect("real shape parses")
            .expect("a game");
        assert_eq!(game.seed, "duos-gate:v1:7");
        assert!(game.won);
    }

    #[test]
    fn r8199000_a_draw_scores_half_and_an_unfinished_game_scores_zero() {
        let won = DuosGame {
            seed: "w".to_string(),
            won: true,
            drawn: false,
            reason: Some("poolEmptied".to_string()),
            actions: 41,
        };
        let drawn = DuosGame {
            seed: "d".to_string(),
            won: false,
            drawn: true,
            reason: Some("turnCap".to_string()),
            actions: 60,
        };
        let lost = DuosGame {
            seed: "l".to_string(),
            won: false,
            drawn: false,
            reason: Some("poolEmptied".to_string()),
            actions: 55,
        };
        let unfinished = DuosGame {
            seed: "u".to_string(),
            won: false,
            drawn: false,
            reason: None,
            actions: 12,
        };
        assert_eq!(score(&won), 1.0);
        assert_eq!(score(&drawn), 0.5);
        assert_eq!(score(&lost), 0.0);
        assert_eq!(score(&unfinished), 0.0);
    }

    #[test]
    fn r8199000_the_keep_rule_needs_the_low_end_above_zero_and_the_decided_floor() {
        assert_eq!(verdict_of(0.001, SCREEN_MIN_DECIDED), Verdict::Keep);
        assert_eq!(verdict_of(0.5, SCREEN_MIN_DECIDED), Verdict::Keep);
        assert_eq!(verdict_of(0.0, SCREEN_MIN_DECIDED), Verdict::Drop);
        assert_eq!(verdict_of(-0.1, SCREEN_MIN_DECIDED + 20), Verdict::Drop);
        assert_eq!(verdict_of(0.5, SCREEN_MIN_DECIDED - 1), Verdict::Inconclusive);
        assert_eq!(verdict_of(-0.5, 0), Verdict::Inconclusive);
    }
}
