//! What one card total costs the kept snapshot (R3067000), weighed on a counted heap.
//!
//! Inline sparse parts (R4552001, R4552002, R4672003, R4673001) once made a total 1,600 bytes, not 312, and
//! loading the snapshot got the server killed. R4965000 bounds the count of totals; this binary bounds each
//! one's cost, heap included, which `sparse.rs`'s `size_of` test does not weigh.
//!
//! R7748000: the snapshot's whole cost, held and at its peak, no longer grows with the patches kept.
//!
//! Its own binary: the counting allocator slowed the `server` binary's tests by about a fifth.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use indexmap::{IndexMap, IndexSet};
use jackioh_cards::deck_play_versions;
use jackioh_engine::wire::stats::{
    CardStats, CardTotal, GAME_MODES, GAME_SOURCES, GameMode, GameSource, ModeFilter, PILOTS, PatchStep,
    PatchTier, Pilot, PilotFilter, PlayVersion, PlayVersionQuery, RecordsKey, StatsTotals, Tally, TotalsKey,
    WindowQuery, WindowRequest, card_family, play_version_figures, play_version_id, windowed_card_stats,
};
use jackioh_server::api::stats::{snapshot_filing, window_folds};
use jackioh_server::config::CARD_STATS_MIN_SAMPLE;
use jackioh_server::db::store::{CardRows, add_card_total};

thread_local! {
    /// The bytes this thread has allocated and not released; negative on a thread that frees another's.
    static HELD: Cell<isize> = const { Cell::new(0) };
    /// The most `HELD` reached since `reset_peak`.
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

/// Adds `delta` to this thread's count; `try_with` skips a thread whose locals are torn down.
fn count(delta: isize) {
    let _ = HELD.try_with(|held| {
        let now = held.get() + delta;
        held.set(now);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(now)));
    });
}

fn held() -> isize {
    HELD.with(Cell::get)
}

/// The peak since `reset_peak`, above `HELD` when it was called.
fn reset_peak() {
    PEAK.with(|peak| peak.set(held()));
}

fn peak() -> isize {
    PEAK.with(Cell::get)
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

/// Every deck card's totals row under every source, mode and pilot of one patch, tallies as JSON (the
/// `card_totals.stats` shape before R5366000), with no sparse part.
fn rows() -> Vec<(TotalsKey, String, Vec<u8>)> {
    let plays = deck_play_versions();
    let cards: IndexSet<&str> = plays.iter().map(|play| play.card.as_str()).collect();
    assert!(cards.len() > 200, "{} deck cards", cards.len());
    let tally = |games: i32| Tally { games, wins: games / 2, draws: 1 };
    let mut rows = Vec::new();
    for &source in GAME_SOURCES {
        for &mode in GAME_MODES {
            for &pilot in PILOTS {
                let key = TotalsKey { patch: PATCH.to_string(), source, mode, pilot };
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

/// R7748000: deck cards the synthetic load files, about the catalog's.
const MEMORY_CARDS: usize = 200;

/// R7748000: the patches of the smaller synthetic line; the larger has twice as many.
const MEMORY_PATCHES: usize = 12;

/// R8714000: the families a synthetic micro plays. Their new play versions share a map of their own under each
/// key, and an `IndexMap` has 3, 7 or 14 slots: a full one weighs the totals, not its spare slots.
const MEMORY_MICRO_PLAYS: usize = 7;

/// R7748000: how far the bounded snapshot's held and peak bytes may move when the patches double: records
/// and the version list grow with them, the card totals must not.
const MEMORY_DOUBLED_SLACK: f64 = 1.05;

/// R7748000: the most a cut may peak above its snapshot, as a share of the snapshot's held bytes. Measured
/// when set (64-bit, 200 cards): 0.21 for the kept snapshot's window, 0.25 for the folded one's play
/// versions' table (R8714000); 1.34 for the kept one with the engine's copy of the card totals
/// (`split_by_version` before R7748000).
const MEMORY_CUT_SHARE: f64 = 0.5;

/// R7748000: how much the as-filed run (`snapshot_filing`) must grow when the patches double, so the test
/// can see growth at all.
const MEMORY_FILED_GROWTH: f64 = 1.8;

/// One synthetic line: a major, then `patches` patches each followed by a micro playing
/// `MEMORY_MICRO_PLAYS` families.
fn line(patches: usize, cards: &[&str]) -> Vec<PatchStep> {
    let mut history =
        vec![PatchStep { version: "v9.0.0".to_string(), tier: PatchTier::Major, plays: Vec::new() }];
    for n in 1..=patches {
        history.push(PatchStep { version: format!("v9.0.{n}"), tier: PatchTier::Patch, plays: Vec::new() });
        history.push(PatchStep {
            version: format!("v9.0.{n}a"),
            tier: PatchTier::Micro,
            plays: (0..MEMORY_MICRO_PLAYS)
                .map(|k| card_family(cards[(n * MEMORY_MICRO_PLAYS + k) % cards.len()]).to_string())
                .collect(),
        });
    }
    history
}

/// Each card's play versions on `history`: one, split where a micro plays its family.
fn plays_of(history: &[PatchStep], cards: &[&str]) -> Vec<PlayVersion> {
    let mut plays = Vec::new();
    for card in cards {
        let mut from = 0;
        let mut cut = |from: usize, to: usize| {
            let versions: Vec<String> = history[from..to].iter().map(|step| step.version.clone()).collect();
            plays.push(PlayVersion {
                id: play_version_id(card, &versions[0]),
                card: card.to_string(),
                name: card.to_string(),
                live: to == history.len(),
                versions,
                iteration: 1,
                iteration_letters: String::new(),
            });
        };
        for (at, step) in history.iter().enumerate().skip(1) {
            if step.tier == PatchTier::Micro && step.plays.iter().any(|family| family == card_family(card)) {
                cut(from, at);
                from = at;
            }
        }
        cut(from, history.len());
    }
    plays
}

/// One live record per version, so no patch is gameless (R1973001); the rows below carry the cards.
fn records_of(history: &[PatchStep]) -> StatsTotals {
    let mut records = StatsTotals::default();
    for step in history {
        let key = RecordsKey {
            patch: step.version.clone(),
            source: GameSource::Live,
            mode: GameMode::Bo1,
            pilots: (Pilot::Human, Pilot::Human),
        };
        records.records.insert(key, 2);
    }
    records
}

/// What a load holds and peaks at, and the extra the cut peaks at above it, in bytes.
struct Weighed {
    held: isize,
    load_peak: isize,
    cut_extra: isize,
}

/// Streams every version's row of every source, mode, pilot and card through `rows` as `stats_totals_load`
/// (`db/pg.rs`) does (`CardRows::file`, then `add_card_total`), then cuts what the server cuts from it: the
/// window at the newest version or, with `plays`, the play versions' table alone (R8340000, R8714000).
fn weigh(history: &[PatchStep], cards: &[&str], rows: &CardRows, plays: Option<&[PlayVersion]>) -> Weighed {
    let tally = |games: i32| Tally { games, wins: games / 2, draws: 1 };
    let before = held();
    reset_peak();
    let mut totals = records_of(history);
    for step in history {
        for &source in GAME_SOURCES {
            for &mode in GAME_MODES {
                for &pilot in PILOTS {
                    for card in cards {
                        let Some(patch) = rows.file(&step.version, card) else {
                            continue;
                        };
                        let key = TotalsKey { patch: patch.to_string(), source, mode, pilot };
                        let total = CardTotal {
                            stats: CardStats {
                                in_deck: tally(40),
                                played: tally(30),
                                seen_normal: tally(32),
                                ..CardTotal::new(card).stats
                            },
                            ..CardTotal::new(card)
                        };
                        add_card_total(totals.cards.entry(key).or_default(), card.to_string(), total);
                    }
                }
            }
        }
    }
    for cards in totals.cards.values_mut() {
        cards.shrink_to_fit();
    }
    let held_now = held();
    let load_peak = peak() - before;
    reset_peak();
    if let Some(plays) = plays {
        let query = PlayVersionQuery {
            versions: plays,
            tokens: &[],
            history,
            live_pilot: PilotFilter::Unified,
            mode: ModeFilter::All,
            min_sample: CARD_STATS_MIN_SAMPLE,
        };
        let table = play_version_figures(&totals, &query);
        assert_eq!(table.versions.len(), plays.len());
        assert!(table.versions.iter().all(|row| row.games > 0), "every play version has its figures");
    } else {
        let at = history.last().map(|step| step.version.as_str()).unwrap_or_default();
        let query = WindowQuery {
            history,
            at,
            live_pilot: PilotFilter::Unified,
            mode: ModeFilter::All,
            request: WindowRequest::Gated,
        };
        let report = windowed_card_stats(&totals, &query);
        assert_eq!(report.cards.len(), cards.len(), "every card has its figures at {at}");
    }
    let cut_extra = peak() - held_now;
    let weighed = Weighed { held: held_now - before, load_peak, cut_extra };
    drop(totals);
    weighed
}

#[test]
fn r7748000_the_snapshot_and_its_cut_hold_no_more_when_the_kept_patches_double() {
    let catalog = deck_play_versions();
    let cards: Vec<&str> = catalog
        .iter()
        .map(|play| play.card.as_str())
        .collect::<IndexSet<&str>>()
        .into_iter()
        .take(MEMORY_CARDS)
        .collect();
    assert_eq!(cards.len(), MEMORY_CARDS);

    // Per patch count: the kept snapshot, the folded one, the as-filed run's held bytes and the play versions.
    let mut weighed: Vec<(Weighed, Weighed, isize, usize)> = Vec::new();
    for patches in [MEMORY_PATCHES, MEMORY_PATCHES * 2] {
        let history = line(patches, &cards);
        let plays = plays_of(&history, &cards);
        let records = records_of(&history);
        let at = history.last().map(|step| step.version.clone()).unwrap_or_default();
        let kept = CardRows::Folds(window_folds(&history, &records, None, &at));
        let folded = CardRows::Folds(window_folds(&history, &records, Some(&plays), &at));
        let run = CardRows::Filed(snapshot_filing(&history, &records, &plays, &at));
        weighed.push((
            weigh(&history, &cards, &kept, None),
            weigh(&history, &cards, &folded, Some(&plays)),
            weigh(&history, &cards, &run, None).held,
            plays.len(),
        ));
    }
    let [
        (small_kept, small_folded, small_filed, small_plays),
        (large_kept, large_folded, large_filed, large_plays),
    ] = &weighed[..]
    else {
        panic!("two patch counts were weighed");
    };

    let ratio = |large: isize, small: isize| large as f64 / small.max(1) as f64;
    // The kept snapshot holds two totals per card and key whatever the patches, and, short of games, one more
    // for each further window a micro opens in reach (R9292000); the folded one a total per play version span, so it
    // may grow as its play versions do (each micro here plays `MEMORY_MICRO_PLAYS` more cards).
    let more_plays = *large_plays as f64 / *small_plays as f64;
    for (name, small, large, allowed) in [
        ("kept", small_kept, large_kept, MEMORY_DOUBLED_SLACK),
        ("folded", small_folded, large_folded, MEMORY_DOUBLED_SLACK * more_plays),
    ] {
        for (what, small, large) in [
            ("held", small.held, large.held),
            ("load peak", small.load_peak, large.load_peak),
            ("cut peak", small.held + small.cut_extra, large.held + large.cut_extra),
        ] {
            assert!(
                ratio(large, small) <= allowed,
                "the {name} snapshot's {what} went from {small} to {large} bytes as its patches doubled: a load \
                 holding every patch's totals got production's server killed (#7748)"
            );
        }
        for one in [small, large] {
            assert!(
                one.cut_extra as f64 <= one.held as f64 * MEMORY_CUT_SHARE,
                "the {name} snapshot's cut peaked {} bytes above its {} held: does a cut copy the totals?",
                one.cut_extra,
                one.held
            );
        }
    }
    assert!(
        ratio(*large_filed, *small_filed) >= MEMORY_FILED_GROWTH,
        "the as-filed run held {small_filed} then {large_filed} bytes: the doubled line no longer shows growth"
    );
}
