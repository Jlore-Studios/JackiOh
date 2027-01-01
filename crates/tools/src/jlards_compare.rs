//! `cargo jackioh jlards-compare --before <file> --after <file>`: the Jlards screen
//! (training/improve.md, R4319000). It pairs two `jlards-sim --json` runs over the same seeds
//! and reports the candidate build's edge, the deal screen's keep-or-revert read for a change
//! confined to the Jlards mode.
//!
//! ```text
//! cargo jackioh jlards-sim --a hard --b money --seed jlards --games 400 --json > before.json
//! cargo jackioh jlards-sim --a hard --b money --seed jlards --games 400 --json > after.json
//! cargo jackioh jlards-compare --before before.json --after after.json
//! ```
//!
//! The change picks the matchup, and a new `JlardsWeights` value takes no second build: the guide has both.
//!
//! Only the reports' `gameRows` are parsed: each row's `seed`, `aSeat`, `winner`, `reason` and
//! `actions`. Every other field (wall-clock times, card tables) is ignored, so two builds' runs
//! pair even though their timings differ.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use indexmap::IndexMap;

use crate::arena::{SCREEN_MIN_DECIDED, decided_of, paired_interval};

/// Two `jlards-sim --json` runs over the same seeds compared (training/improve.md).
#[derive(clap::Args, Debug, Clone, PartialEq)]
pub struct Args {
    /// Before: `jlards-sim --json` stdout files, read in order.
    #[arg(long, required = true, num_args = 1.., value_name = "FILE")]
    pub before: Vec<PathBuf>,
    /// After: the run on the build after the change.
    #[arg(long, required = true, num_args = 1.., value_name = "FILE")]
    pub after: Vec<PathBuf>,
}

/// A `gameRows` row's comparison fields; the rest of the report is ignored.
#[derive(Debug, Clone, PartialEq)]
struct JlardsGame {
    seed: String,
    a_seat: String,
    winner: String,
    reason: String,
    actions: u64,
}

/// One game's score for policy `a`: its win 1, a draw 0.5, else 0 (`unfinished` scores 0,
/// like a thrown Duos game).
pub(crate) fn score_of(winner: &str, a_seat: &str) -> f64 {
    if winner == "draw" {
        0.5
    } else if winner == a_seat {
        1.0
    } else {
        0.0
    }
}

fn score(game: &JlardsGame) -> f64 {
    score_of(&game.winner, &game.a_seat)
}

/// The game row of a parsed `gameRows` entry, or an error naming its file and row.
fn parse_row(value: &serde_json::Value, file: &str, index: usize) -> Result<JlardsGame> {
    let missing = |name: &str| format!("{file}: row {} has no `{name}`", index + 1);
    let seed = value
        .get("seed")
        .and_then(|seed| seed.as_str())
        .ok_or_else(|| anyhow!(missing("seed")))?;
    let a_seat = value
        .get("aSeat")
        .or_else(|| value.get("a_seat"))
        .and_then(|seat| seat.as_str())
        .ok_or_else(|| anyhow!(missing("aSeat")))?;
    let winner = value
        .get("winner")
        .and_then(|winner| winner.as_str())
        .ok_or_else(|| anyhow!(missing("winner")))?;
    let reason = value
        .get("reason")
        .and_then(|reason| reason.as_str())
        .ok_or_else(|| anyhow!(missing("reason")))?;
    let actions = value
        .get("actions")
        .and_then(|actions| actions.as_u64())
        .ok_or_else(|| anyhow!(missing("actions")))?;
    Ok(JlardsGame {
        seed: seed.to_string(),
        a_seat: a_seat.to_string(),
        winner: winner.to_string(),
        reason: reason.to_string(),
        actions,
    })
}

/// Both sides' games by seed. A report that is not JSON, or holds no `gameRows`, names the
/// `--json` rerun; a seed twice on one side (a concatenated run) is an error.
fn read_side(files: &[PathBuf], side: &str) -> Result<IndexMap<String, JlardsGame>> {
    let mut games: IndexMap<String, JlardsGame> = IndexMap::new();
    for file in files {
        let shown = file.display().to_string();
        let text = std::fs::read_to_string(file).with_context(|| format!("reading {side} file {shown}"))?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .with_context(|| format!("{side} file {shown} is not JSON: rerun jlards-sim with --json"))?;
        let rows = value
            .get("gameRows")
            .or_else(|| value.get("game_rows"))
            .and_then(|rows| rows.as_array())
            .ok_or_else(|| anyhow!("{side} file {shown} holds no gameRows: rerun jlards-sim with --json"))?;
        for (index, row) in rows.iter().enumerate() {
            let game = parse_row(row, &shown, index)?;
            if games.contains_key(&game.seed) {
                return Err(anyhow!(
                    "{side} file {shown} holds seed {} twice: a concatenated run cannot pair",
                    game.seed
                ));
            }
            games.insert(game.seed.clone(), game);
        }
    }
    Ok(games)
}

/// Whether two paired rows differ in `winner`, `reason` or `actions`.
fn diverged(before: &JlardsGame, after: &JlardsGame) -> bool {
    before.winner != after.winner || before.reason != after.reason || before.actions != after.actions
}

/// The screen's verdict (R4319000): inconclusive below `SCREEN_MIN_DECIDED` decided games,
/// else kept only when the interval's low end is above 0.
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

/// Two `jlards-sim --json` runs compared, the candidate build's edge game by game.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub games: usize,
    pub edge: f64,
    pub edge_low: f64,
    pub edge_high: f64,
    /// Games with a nonzero edge, split into candidate-only and control-only wins.
    pub decided: usize,
    pub candidate_only: usize,
    pub control_only: usize,
    /// Rows whose lines differ (see `diverged`).
    pub diverged: usize,
    /// Seeds one side only played, left out and counted.
    pub left_out_before: usize,
    pub left_out_after: usize,
    pub verdict: Verdict,
}

/// Join the sides on `seed`; a seed on one side only is left out, none in common is an error.
fn compare(
    before: &IndexMap<String, JlardsGame>,
    after: &IndexMap<String, JlardsGame>,
) -> Result<Comparison> {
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
            "no seed is on both sides: two runs over the same seeds pair"
        ));
    }
    let left_out_after = after.len() - edges.len();
    let (edge, edge_low, edge_high) = paired_interval(&edges);
    // +1 is the candidate's win alone and −1 the control's.
    let (decided, candidate_only, control_only) = decided_of(&edges);
    Ok(Comparison {
        games: edges.len(),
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

/// The comparison as text lines.
pub fn render(comparison: &Comparison) -> String {
    let mut lines = vec![
        "jlards screen: the candidate build's edge over the control on the same Jlards deals (training/improve.md)"
            .to_string(),
        format!(
            "  games  {} on both sides, edge {} ({} to {}), {} decided ({} candidate-only wins, {} control-only wins), {} diverged",
            comparison.games,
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
            "  inconclusive: only {} of {} decided (R4319000)",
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

    fn row(game: usize, seed: &str, winner: &str, reason: &str, actions: u64) -> serde_json::Value {
        serde_json::json!({
            "game": game,
            "seed": seed,
            "aSeat": "p1",
            "winner": winner,
            "reason": reason,
            "actions": actions,
        })
    }

    fn write_side(name: &str, rows: &[serde_json::Value]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("jackioh-jlards-compare-{name}-{}", std::process::id()));
        let report = serde_json::json!({
            "games": rows.len(),
            "seconds": 1.0,
            "gamesAMinute": 60.0,
            "gameRows": rows,
        });
        std::fs::write(&path, serde_json::to_string(&report).expect("fixture serializes"))
            .expect("test fixture writes");
        path
    }

    /// Ten games with hand-worked edges [+1 ×3, +0.5, 0 ×3, −1, −0.5 ×2]: mean 0.15,
    /// half-width 0.4394850522, decided 7 (3 candidate-only, 1 control-only wins), all but the
    /// identical drawn game diverged.
    fn fixture_rows() -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
        let before = vec![
            row(0, "jlards:0", "p2", "valor", 41),
            row(1, "jlards:1", "p2", "turn-cap", 60),
            row(2, "jlards:2", "p2", "valor", 38),
            row(3, "jlards:3", "p2", "valor", 50),
            row(4, "jlards:4", "draw", "turn-cap", 60),
            row(5, "jlards:5", "p1", "valor", 44),
            row(6, "jlards:6", "p2", "valor", 52),
            row(7, "jlards:7", "p1", "valor", 40),
            row(8, "jlards:8", "p1", "turn-cap", 60),
            row(9, "jlards:9", "draw", "turn-cap", 60),
        ];
        let after = vec![
            row(0, "jlards:0", "p1", "valor", 55),
            row(1, "jlards:1", "p1", "turn-cap", 63),
            row(2, "jlards:2", "p1", "valor", 38),
            row(3, "jlards:3", "draw", "turn-cap", 60),
            row(4, "jlards:4", "draw", "turn-cap", 60),
            row(5, "jlards:5", "p1", "valor", 47),
            row(6, "jlards:6", "p2", "turn-cap", 60),
            row(7, "jlards:7", "p2", "valor", 58),
            row(8, "jlards:8", "draw", "turn-cap", 60),
            row(9, "jlards:9", "unfinished", "unfinished", 12),
        ];
        (before, after)
    }

    #[test]
    fn r4319000_the_edge_interval_and_decided_split_match_hand_values() {
        let (before_rows, after_rows) = fixture_rows();
        let before_path = write_side("hand-before", &before_rows);
        let after_path = write_side("hand-after", &after_rows);
        let compared = compare(
            &read_side(std::slice::from_ref(&before_path), "before").expect("before parses"),
            &read_side(std::slice::from_ref(&after_path), "after").expect("after parses"),
        )
        .expect("ten common seeds pair");
        let _ = std::fs::remove_file(&before_path);
        let _ = std::fs::remove_file(&after_path);
        assert_eq!(compared.games, 10);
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
    fn r4319000_identical_runs_screen_at_zero_and_inconclusive() {
        let (before_rows, _) = fixture_rows();
        let before = write_side("same", &before_rows);
        let after = write_side("same-after", &before_rows);
        let compared = compare(
            &read_side(std::slice::from_ref(&before), "before").expect("before parses"),
            &read_side(std::slice::from_ref(&after), "after").expect("after parses"),
        )
        .expect("same seeds pair");
        let _ = std::fs::remove_file(&before);
        let _ = std::fs::remove_file(&after);
        assert_eq!(compared.games, 10);
        assert_eq!(compared.edge, 0.0);
        assert_eq!(compared.decided, 0);
        assert_eq!(compared.diverged, 0);
        assert_eq!(compared.verdict, Verdict::Inconclusive);
        assert!(render(&compared).contains("verdict: inconclusive"));
    }

    #[test]
    fn decision_rows_change_no_verdict() {
        let (before, mut after) = fixture_rows();
        let read = |name: &str, rows: &[serde_json::Value]| {
            read_side(&[write_side(name, rows)], name).expect("a side reads")
        };
        let control = read("rows-before", &before);
        let plain = render(&compare(&control, &read("rows-without", &after)).expect("pairs"));
        for row in &mut after {
            row["decisions"] =
                serde_json::json!([{ "turn": 1, "seat": "p1", "action": { "type": "endTurn" } }]);
        }
        let with_rows = render(&compare(&control, &read("rows-with", &after)).expect("pairs"));
        assert_eq!(with_rows, plain);
    }

    #[test]
    fn r4319000_a_seed_on_one_side_is_left_out_and_counted() {
        let before = write_side(
            "left-before",
            &[
                row(0, "jlards:0", "p1", "valor", 41),
                row(1, "jlards:1", "p2", "valor", 41),
            ],
        );
        let after = write_side(
            "left-after",
            &[
                row(0, "jlards:0", "p2", "valor", 41),
                row(2, "jlards:2", "p1", "valor", 41),
            ],
        );
        let compared = compare(
            &read_side(std::slice::from_ref(&before), "before").expect("before parses"),
            &read_side(std::slice::from_ref(&after), "after").expect("after parses"),
        )
        .expect("one common seed pairs");
        let _ = std::fs::remove_file(&before);
        let _ = std::fs::remove_file(&after);
        assert_eq!(compared.games, 1);
        assert_eq!(compared.left_out_before, 1);
        assert_eq!(compared.left_out_after, 1);
        assert!(render(&compared).contains("1 seed(s) before only and 1 after only"));
    }

    #[test]
    fn r4319000_a_duplicate_seed_is_refused() {
        let path = write_side(
            "dup",
            &[
                row(0, "jlards:0", "p1", "valor", 41),
                row(0, "jlards:0", "p2", "valor", 41),
            ],
        );
        let error = read_side(std::slice::from_ref(&path), "before").expect_err("duplicate seed refuses");
        let _ = std::fs::remove_file(&path);
        assert!(error.to_string().contains("twice"), "{error:#}");
    }

    #[test]
    fn r4319000_no_common_seed_is_refused() {
        let before = write_side("none-before", &[row(0, "jlards:0", "p1", "valor", 41)]);
        let after = write_side("none-after", &[row(1, "jlards:1", "p1", "valor", 41)]);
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
    fn r4319000_non_json_input_names_the_json_rerun() {
        let path = std::env::temp_dir().join(format!("jackioh-jlards-compare-plain-{}", std::process::id()));
        std::fs::write(&path, "jlards:0 p1 wins\n").expect("fixture writes");
        let error = read_side(std::slice::from_ref(&path), "before").expect_err("plain text refuses");
        let _ = std::fs::remove_file(&path);
        assert!(error.to_string().contains("--json"), "{error:#}");
    }

    #[test]
    fn r4319000_the_keep_rule_needs_the_low_end_above_zero_and_the_decided_floor() {
        assert_eq!(verdict_of(0.001, SCREEN_MIN_DECIDED), Verdict::Keep);
        assert_eq!(verdict_of(0.5, SCREEN_MIN_DECIDED), Verdict::Keep);
        assert_eq!(verdict_of(0.0, SCREEN_MIN_DECIDED), Verdict::Drop);
        assert_eq!(verdict_of(-0.1, SCREEN_MIN_DECIDED + 20), Verdict::Drop);
        assert_eq!(verdict_of(0.5, SCREEN_MIN_DECIDED - 1), Verdict::Inconclusive);
        assert_eq!(verdict_of(-0.5, 0), Verdict::Inconclusive);
    }

    #[test]
    fn r4319000_a_draw_scores_half_and_an_unfinished_game_scores_zero() {
        let won = JlardsGame {
            seed: "w".to_string(),
            a_seat: "p1".to_string(),
            winner: "p1".to_string(),
            reason: "valor".to_string(),
            actions: 41,
        };
        let drawn = JlardsGame {
            seed: "d".to_string(),
            a_seat: "p1".to_string(),
            winner: "draw".to_string(),
            reason: "turn-cap".to_string(),
            actions: 60,
        };
        let lost = JlardsGame {
            seed: "l".to_string(),
            a_seat: "p1".to_string(),
            winner: "p2".to_string(),
            reason: "valor".to_string(),
            actions: 55,
        };
        let unfinished = JlardsGame {
            seed: "u".to_string(),
            a_seat: "p1".to_string(),
            winner: "unfinished".to_string(),
            reason: "unfinished".to_string(),
            actions: 12,
        };
        assert_eq!(score(&won), 1.0);
        assert_eq!(score(&drawn), 0.5);
        assert_eq!(score(&lost), 0.0);
        assert_eq!(score(&unfinished), 0.0);
    }
}
