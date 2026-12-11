//! R6368000: which format picks pair and what a pair plays, shared so the server and clients agree.

use jackioh_engine::{Format, FormatPick, Rng};

/// R6368000: `all` pairs only with `all`, a format with itself or `random`, `random` with any but `all`.
pub fn formats_pair(a: FormatPick, b: FormatPick) -> bool {
    match (a, b) {
        (FormatPick::All, FormatPick::All) => true,
        (FormatPick::All, _) | (_, FormatPick::All) => false,
        (FormatPick::Random, _) | (_, FormatPick::Random) => true,
        (FormatPick::Format(a), FormatPick::Format(b)) => a == b,
    }
}

/// R6368000: the pick a pair plays, never `Random`, or `None` if they do not pair; two `random`s draw a
/// format on the seed's own `{seed}:format` stream.
pub fn resolve_format(a: FormatPick, b: FormatPick, seed: &str) -> Option<FormatPick> {
    if !formats_pair(a, b) {
        return None;
    }
    match (a, b) {
        (FormatPick::Format(format), _) | (_, FormatPick::Format(format)) => Some(FormatPick::Format(format)),
        (FormatPick::Random, FormatPick::Random) => Rng::new(&format!("{seed}:format"), 0)
            .pick(Format::ALL)
            .copied()
            .map(FormatPick::Format),
        (FormatPick::All, _) | (_, FormatPick::All) => Some(FormatPick::All),
    }
}
