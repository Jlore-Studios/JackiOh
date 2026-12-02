//! What one card total costs the kept snapshot (R3067000), weighed on a counted heap.
//!
//! Each `CardTotal` once held its five sparse parts inline whether empty or not (R4552001, R4552002,
//! R4672003, R4673001): 1,600 bytes a total where 312 had been, and loading the snapshot got the game
//! server killed, dropping every live game on it. R4965000 bounds how many totals the snapshot keeps. This
//! binary bounds what each one costs, the heap included, which `sparse.rs`'s `size_of` test does not weigh.
//!
//! A binary of its own, because its allocator counts every allocation: in the `server` binary the count
//! slowed the other tests by about a fifth.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use indexmap::{IndexMap, IndexSet};
use jackioh_cards::deck_play_versions;
use jackioh_engine::wire::stats::{
    CardStats, CardTotal, GAME_MODES, GAME_SOURCES, PILOTS, StatsTotals, Tally, TotalsKey,
};
use jackioh_server::db::store::add_card_total;

thread_local! {
    /// The bytes this thread has allocated and not released; negative on a thread that frees another's.
    static HELD: Cell<isize> = const { Cell::new(0) };
}

/// Adds `delta` to this thread's count; `try_with` skips a thread whose locals are torn down.
fn count(delta: isize) {
    let _ = HELD.try_with(|held| held.set(held.get() + delta));
}

fn held() -> isize {
    HELD.with(Cell::get)
}

struct Counted;

// SAFETY: every call goes straight to `System` with the same arguments; only the count is added.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's `layout` contract is passed on.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            count(layout.size() as isize);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as `alloc`.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            count(layout.size() as isize);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System` with `layout`.
        unsafe { System.dealloc(ptr, layout) };
        count(-(layout.size() as isize));
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: as `dealloc`; the caller's `new_size` contract is passed on.
        let moved = unsafe { System.realloc(ptr, layout, new_size) };
        if !moved.is_null() {
            count(new_size as isize - layout.size() as isize);
        }
        moved
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

/// What one card total with only its tallies may hold once the snapshot keeps it: the total itself, its
/// entry in its key's map and its id twice (449 bytes when this was set, 64-bit).
const KEPT_TOTAL_BUDGET_BYTES: usize = 600;

const PATCH: &str = "v0.6.15";

/// Every deck card's totals row under every source, mode and pilot of one patch, its tallies as JSON (as
/// `card_totals.stats` held them before R5366000 moved them to `card_tallies`' columns), with no sparse part.
fn rows() -> Vec<(TotalsKey, String, Vec<u8>)> {
    let plays = deck_play_versions();
    let cards: IndexSet<&str> = plays.iter().map(|play| play.card.as_str()).collect();
    assert!(cards.len() > 200, "{} deck cards", cards.len());
    let tally = |games: i32| Tally {
        games,
        wins: games / 2,
        draws: 1,
    };
    let mut rows = Vec::new();
    for &source in GAME_SOURCES {
        for &mode in GAME_MODES {
            for &pilot in PILOTS {
                let key = TotalsKey {
                    patch: PATCH.to_string(),
                    source,
                    mode,
                    pilot,
                };
                for card in &cards {
                    let stats = CardStats {
                        in_deck: tally(40),
                        opening_hand: tally(12),
                        going_first: tally(20),
                        going_second: tally(20),
                        played: tally(30),
                        drawn_not_played: tally(6),
                        played_radiant: tally(3),
                        played_normal: tally(27),
                        seen_radiant: tally(4),
                        seen_normal: tally(32),
                        ..CardTotal::new(card).stats
                    };
                    let stored = serde_json::to_vec(&stats).expect("a total's stats are stored as JSON");
                    rows.push((key.clone(), card.to_string(), stored));
                }
            }
        }
    }
    rows
}

#[test]
fn a_kept_card_total_costs_the_snapshot_at_most_its_budget_heap_included() {
    let rows = rows();

    // As `stats_totals_load` (`db/pg.rs`) keeps each row, each key's map shrunk to fit at the end.
    let before = held();
    let mut totals = StatsTotals::default();
    for (key, card, stored) in &rows {
        let total = CardTotal {
            stats: serde_json::from_slice::<CardStats>(stored).expect("a stored total reads back"),
            ..CardTotal::new(card)
        };
        add_card_total(totals.cards.entry(key.clone()).or_default(), card.clone(), total);
    }
    for cards in totals.cards.values_mut() {
        cards.shrink_to_fit();
    }
    let kept = usize::try_from(held() - before).expect("the totals hold what they allocated");

    assert_eq!(
        totals.cards.values().map(IndexMap::len).sum::<usize>(),
        rows.len(),
        "every row is kept as a total of its own"
    );
    let per_total = kept / rows.len();
    assert!(
        per_total <= KEPT_TOTAL_BUDGET_BYTES,
        "a kept card total costs {per_total} bytes, over its budget of {KEPT_TOTAL_BUDGET_BYTES}: the snapshot \
         holds hundreds of thousands of them on a 1 GiB server (#4964, #5129). Hold a part most totals leave \
         empty in a `Sparse` (`jackioh_engine::wire::Sparse`), or raise the budget only with a measurement \
         that the server still loads the snapshot"
    );
}
