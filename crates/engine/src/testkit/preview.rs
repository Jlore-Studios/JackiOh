//! R1420's preview seam: under `testkit` a thread may treat unshipped sets as shipped, to deal their cards
//! while built. Thread-local like the SURFACE §8 registry override, so absent in production (CLAUDE.md rule
//! 4). It opens just what shipping opens (set-less pools, R380, and `catalog::deckable`), so games replay
//! alike.

use std::cell::Cell;

use crate::wire::{CATALOG_SETS, HELD_SINGLE_PLAYER_SETS, SINGLE_PLAYER_SETS, SetName};

thread_local! {
    static PREVIEWED: Cell<Vec<SetName>> = const { Cell::new(Vec::new()) };
}

/// Whether this thread previews `set` (R1420).
pub fn previewed(set: SetName) -> bool {
    previewed_sets().contains(&set)
}

/// The sets this thread previews, in catalog order.
pub fn previewed_sets() -> Vec<SetName> {
    PREVIEWED.with(|cell| {
        let sets = cell.take();
        cell.set(sets.clone());
        sets
    })
}

/// Previews `sets` on this thread until the guard drops. Guards nest.
#[must_use = "the preview ends when the guard drops"]
pub fn preview_sets(sets: &[SetName]) -> PreviewGuard {
    let before = previewed_sets();
    let mut now = before.clone();
    for set in sets {
        if !now.contains(set) {
            now.push(*set);
        }
    }
    now.sort();
    PREVIEWED.with(|cell| cell.set(now));
    PreviewGuard { before }
}

/// Previews every catalog, single-player (R4597001) and held (R4577000) set until the guard drops: the fuzz
/// tool's default, reaching every card (R1420).
#[must_use = "the preview ends when the guard drops"]
pub fn preview_every_set() -> PreviewGuard {
    let sets: Vec<SetName> = CATALOG_SETS
        .iter()
        .chain(SINGLE_PLAYER_SETS.iter())
        .chain(HELD_SINGLE_PLAYER_SETS.iter())
        .copied()
        .collect();
    preview_sets(&sets)
}

/// Restores the earlier previews when it drops.
pub struct PreviewGuard {
    before: Vec<SetName>,
}

impl Drop for PreviewGuard {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.before);
        PREVIEWED.with(|cell| cell.set(before));
    }
}
