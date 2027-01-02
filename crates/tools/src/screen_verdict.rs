//! What the paired screens over one game a seed share (`duos_compare.rs`, `jlards_compare.rs`):
//! the keep-or-drop rule (R8199000, R4319000) and how an edge is printed.

use crate::arena::SCREEN_MIN_DECIDED;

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
