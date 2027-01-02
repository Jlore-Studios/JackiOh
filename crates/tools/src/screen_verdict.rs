//! What the paired screens over one game a seed share (`duos_compare.rs`, `jlards_compare.rs`):
//! the seed-by-seed comparison, the keep-or-drop rule (R8199000, R4319000) and how both are printed.

use indexmap::IndexMap;

use crate::arena::{SCREEN_MIN_DECIDED, decided_of, paired_interval};

/// The screen's verdict (R8199000, R4319000): inconclusive below `SCREEN_MIN_DECIDED`
/// decided games, else kept only when the interval's low end is above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Keep,
    Drop,
    Inconclusive,
}

pub fn verdict_of(edge_low: f64, decided: usize) -> Verdict {
    if decided < SCREEN_MIN_DECIDED {
        Verdict::Inconclusive
    } else if edge_low > 0.0 {
        Verdict::Keep
    } else {
        Verdict::Drop
    }
}

/// An edge share with its sign.
pub fn signed(share: f64) -> String {
    format!("{share:+.3}")
}

/// A screen's game, one a seed.
pub trait ScreenGame {
    /// The candidate's score: a win 1, a draw 0.5, else 0.
    fn score(&self) -> f64;
    /// Whether the other side played the seed out differently.
    fn diverged(&self, other: &Self) -> bool;
}

/// Two runs over the same seeds compared, the candidate's edge game by game.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    /// Seeds both sides played.
    pub pairs: usize,
    pub edge: f64,
    pub edge_low: f64,
    pub edge_high: f64,
    /// Pairs with a nonzero edge, split into candidate-only and control-only wins (one game a side, not the deal
    /// screen's seat-swapped pairs).
    pub decided: usize,
    pub candidate_only: usize,
    pub control_only: usize,
    pub diverged: usize,
    /// Seeds one side only played, left out and counted (R1284000).
    pub left_out_before: usize,
    pub left_out_after: usize,
    pub verdict: Verdict,
}

/// The sides joined on their seed; `None` when they have none in common.
pub fn compare<G: ScreenGame>(
    before: &IndexMap<String, G>,
    after: &IndexMap<String, G>,
) -> Option<Comparison> {
    let mut edges: Vec<f64> = Vec::new();
    let mut diverged = 0;
    for (seed, control) in before {
        let Some(candidate) = after.get(seed) else {
            continue;
        };
        edges.push(candidate.score() - control.score());
        diverged += usize::from(control.diverged(candidate));
    }
    if edges.is_empty() {
        return None;
    }
    let (edge, edge_low, edge_high) = paired_interval(&edges);
    // +1 is the candidate's win alone and −1 the control's.
    let (decided, candidate_only, control_only) = decided_of(&edges);
    Some(Comparison {
        pairs: edges.len(),
        edge,
        edge_low,
        edge_high,
        decided,
        candidate_only,
        control_only,
        diverged,
        left_out_before: before.len() - edges.len(),
        left_out_after: after.len() - edges.len(),
        verdict: verdict_of(edge_low, decided),
    })
}

/// What a screen calls its comparison.
pub struct Words {
    pub header: &'static str,
    /// The pairs: "deals" or "games".
    pub pairs: &'static str,
    /// What follows the floor of decided pairs.
    pub floor: &'static str,
}

/// The comparison as text lines.
pub fn render(comparison: &Comparison, words: &Words) -> String {
    let mut lines = vec![
        words.header.to_string(),
        format!(
            "  {}  {} on both sides, edge {} ({} to {}), {} decided ({} candidate-only wins, {} control-only wins), {} diverged",
            words.pairs,
            comparison.pairs,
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
            "  inconclusive: only {} of {SCREEN_MIN_DECIDED}{} decided (R4319000)",
            comparison.decided, words.floor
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
