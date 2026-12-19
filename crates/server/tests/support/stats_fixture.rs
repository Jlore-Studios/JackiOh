//! The card statistics' memory tests' fixture and allocator (#8053, #8340): a production-shaped store and a
//! count of every heap byte the process holds. A test binary that takes this module counts its allocations
//! process-wide, so it holds one test, as loads cross threads.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};

use indexmap::IndexMap;
use jackioh_engine::config::SWING_TURN_BUCKETS;
use jackioh_engine::wire::stats::{
    CardChoices, CardStats, CardTotal, FaceTally, GAME_MODES, GAME_SOURCES, GameMode, GameSource, GameTotal,
    OfferTally, PILOTS, Pilot, RecordsKey, StatsTotals, SwingSums, SwingTally, Tally, TotalsKey,
};
use jackioh_server::config::PUBLIC_STATS_MIN_LIVE_GAMES;

static HELD: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

fn count(delta: isize) {
    let now = HELD.fetch_add(delta, Ordering::Relaxed) + delta;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

/// The heap bytes the process holds.
pub fn held() -> isize {
    HELD.load(Ordering::Relaxed)
}

/// The most `held` reached since `reset_peak`.
pub fn peak() -> isize {
    PEAK.load(Ordering::Relaxed)
}

pub fn reset_peak() {
    PEAK.store(held(), Ordering::Relaxed);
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

/// Production's 28 patches and a few more, for about its 620k card totals.
pub const FIXTURE_VERSIONS: usize = 32;

pub const FIXTURE_MIN_CARD_TOTALS: usize = 600_000;

const CHOICES_EVERY: usize = 8;

const LIVE_RECORDS_PER_KEY: i64 = PUBLIC_STATS_MIN_LIVE_GAMES;

const DEV_RECORDS_PER_KEY: i64 = PUBLIC_STATS_MIN_LIVE_GAMES / 2;

/// #8340: production's created tokens, about 18k card totals a version under (dev, random, AI): 623k of
/// its 718k on 2026-12-18, 5% with swing parts and a quarter with choices. Every other one is the same id
/// in every version, as a deck's common token chains are.
const TOKEN_SWING_EVERY: usize = 20;

const TOKEN_CHOICES_EVERY: usize = 4;

const MIB: f64 = 1024.0 * 1024.0;

pub fn mib(bytes: isize) -> f64 {
    bytes as f64 / MIB
}

fn tally(games: i32) -> Tally {
    Tally { games, wins: games / 2 + games % 3, draws: games % 5 }
}

/// R4552001's `swing_bucket`s.
fn buckets() -> impl Iterator<Item = i32> {
    (-SWING_TURN_BUCKETS..=SWING_TURN_BUCKETS).filter(|bucket| *bucket != 0)
}

fn swing_sums(seed: i64) -> SwingSums {
    SwingSums {
        buckets: buckets().map(|bucket| (bucket, [seed + i64::from(bucket), seed * 3 - 40])).collect(),
        moments: [seed * 900, seed * 27_000, seed * 810_000],
        cluster: seed * seed,
    }
}

fn swing_tally(seed: i64, cards: &[String]) -> SwingTally {
    SwingTally {
        played: swing_sums(seed),
        acting: swing_sums(seed + 1),
        facing: swing_sums(seed + 2),
        made_acting: cards.iter().take(2).map(|card| (card.clone(), seed)).collect(),
        held_acting: seed,
    }
}

fn face_tally(games: i32) -> FaceTally {
    FaceTally { radiant: tally(games / 4), normal: tally(games) }
}

fn choices(games: i32, cards: &[String]) -> CardChoices {
    CardChoices {
        variants: ["first", "second"].iter().map(|label| (label.to_string(), face_tally(games))).collect(),
        outputs: cards.iter().take(3).map(|card| (card.clone(), face_tally(games))).collect(),
        offers: cards
            .iter()
            .skip(3)
            .take(3)
            .map(|card| {
                (card.clone(), OfferTally { offered: face_tally(games), picked: face_tally(games / 3) })
            })
            .collect(),
        rolled: IndexMap::new(),
    }
}

fn card_total(card: &str, games: i32, swing: bool, chose: bool, cards: &[String]) -> CardTotal {
    let mut stats = CardStats {
        in_deck: tally(games),
        opening_hand: tally(games / 3),
        going_first: tally(games / 2),
        going_second: tally(games - games / 2),
        played: tally(games * 3 / 4),
        drawn_not_played: tally(games / 6),
        played_radiant: tally(games / 8),
        played_normal: tally(games * 5 / 8),
        seen_radiant: tally(games / 7),
        seen_normal: tally(games * 4 / 5),
        created_played: tally(games / 9),
        created_not_played: tally(games / 11),
        created_played_radiant: tally(games / 30),
        created_played_normal: tally(games / 12),
        ..CardTotal::new(card).stats
    };
    if swing {
        *stats.swing.get_mut() = swing_tally(i64::from(games), cards);
        *stats.created_swing.get_mut() = swing_tally(i64::from(games) / 2, cards);
    }
    if chose {
        *stats.choices.get_mut() = choices(games, cards);
    }
    CardTotal { stats, ..CardTotal::new(card) }
}

fn game_total(games: i64) -> GameTotal {
    GameTotal {
        games,
        draws: games / 50,
        first_wins: games / 2,
        reasons: IndexMap::new(),
        turns: (6..30).map(|turn| (turn, games / 24)).collect(),
        counted: games,
        fatigue_games: games / 20,
        fatigue_damage: games / 4,
        traps_set: games * 3,
        traps_fired: games * 2,
        position_switches: games,
        radiant_upgrades: games / 3,
        swing: buckets().map(|bucket| (bucket, [games * 10, games * 30, games * 900])).collect(),
    }
}

/// `tokens` created tokens' totals, each version's, under (dev, random, AI).
fn tokens_of(v: usize, tokens: usize, cards: &[String]) -> impl Iterator<Item = (String, CardTotal)> {
    (0..tokens).map(move |j| {
        let made = &cards[j % cards.len()];
        let token = if j % 2 == 0 {
            format!("t-4:(t-3:stinkyscape-t-dormant-starship+{made})+shared-{j}")
        } else {
            format!("t-4:(t-3:stinkyscape-t-dormant-starship+{made})+v{v}-{j}")
        };
        let games = 20 + ((j * 7 + v * 13) % 90) as i32;
        let total =
            card_total(&token, games, j % TOKEN_SWING_EVERY == 0, j % TOKEN_CHOICES_EVERY == 0, cards);
        (token, total)
    })
}

/// Every catalog card under every key of each of `versions`, swing parts on one key per card, and
/// `tokens` created tokens a version (#8340).
pub fn fixture(versions: &[String], cards: &[String], tokens: usize) -> StatsTotals {
    let mut totals = StatsTotals::default();
    for (v, version) in versions.iter().enumerate() {
        for &source in GAME_SOURCES {
            for &mode in GAME_MODES {
                for &first in PILOTS {
                    for &second in PILOTS {
                        let key =
                            RecordsKey { patch: version.clone(), source, mode, pilots: (first, second) };
                        let records = match source {
                            GameSource::Live => LIVE_RECORDS_PER_KEY,
                            GameSource::Dev => DEV_RECORDS_PER_KEY,
                        };
                        totals.records.insert(key.clone(), records);
                        totals.game_totals.insert(key, game_total(records));
                    }
                }
                for &pilot in PILOTS {
                    let parts = source == GameSource::Live && mode == GameMode::Bo1 && pilot == Pilot::Human;
                    let key = TotalsKey { patch: version.clone(), source, mode, pilot };
                    let mut filed: IndexMap<String, CardTotal> = cards
                        .iter()
                        .enumerate()
                        .map(|(at, card)| {
                            let games = 20 + ((at * 7 + v * 13) % 90) as i32;
                            let chose = parts && at.is_multiple_of(CHOICES_EVERY);
                            (card.clone(), card_total(card, games, parts, chose, cards))
                        })
                        .collect();
                    if source == GameSource::Dev && mode == GameMode::Random && pilot == Pilot::Ai {
                        filed.extend(tokens_of(v, tokens, cards));
                    }
                    totals.cards.insert(key, filed);
                }
            }
        }
    }
    totals
}

/// Printed, never asserted: it holds the fixture.
pub fn resident() -> String {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| status.lines().find(|line| line.starts_with("VmRSS:")).map(str::to_string))
        .map_or_else(
            || "VmRSS: unknown".to_string(),
            |line| line.split_whitespace().collect::<Vec<_>>().join(" "),
        )
}
