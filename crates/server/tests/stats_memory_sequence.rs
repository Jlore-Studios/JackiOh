//! #8053, R8053000: the card statistics' heap above the seeded store while the bot's card-sets reader
//! (`bot/go/internal/cardsets`, `Read`) and a `/stats` reader page through every patch, as a dev account.
//!
//! The fixture assumes production's shape (about 620k card totals): every catalog card under every key of
//! each version, swing parts on one key per card. One test, its count process-wide, as loads cross threads.

mod support {
    pub mod test_app;
}

use std::alloc::{GlobalAlloc, Layout, System};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::time::Instant;

use axum::body::Body;
use indexmap::IndexMap;
use jackioh_engine::config::SWING_TURN_BUCKETS;
use jackioh_engine::wire::stats::{
    CardChoices, CardStats, CardTotal, FaceTally, GAME_MODES, GAME_SOURCES, GameMode, GameSource, GameTotal,
    OfferTally, PILOTS, Pilot, RecordsKey, StatsTotals, SwingSums, SwingTally, Tally, TotalsKey,
};
use jackioh_server::api::catalog::load_patch_versions;
use jackioh_server::app::{self, App};
use jackioh_server::config::{CARD_STATS_MEMORY_BUDGET_BYTES, PUBLIC_STATS_MIN_LIVE_GAMES};
use jackioh_server::db::store::Db;
use tower::ServiceExt;

use support::test_app::{TEST_CATALOG_VERSION, test_app};

static HELD: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

fn count(delta: isize) {
    let now = HELD.fetch_add(delta, Ordering::Relaxed) + delta;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

fn held() -> isize {
    HELD.load(Ordering::Relaxed)
}

fn peak() -> isize {
    PEAK.load(Ordering::Relaxed)
}

fn reset_peak() {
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
const FIXTURE_VERSIONS: usize = 32;

const FIXTURE_MIN_CARD_TOTALS: usize = 600_000;

const CHOICES_EVERY: usize = 8;

const LIVE_RECORDS_PER_KEY: i64 = PUBLIC_STATS_MIN_LIVE_GAMES;

const DEV_RECORDS_PER_KEY: i64 = PUBLIC_STATS_MIN_LIVE_GAMES / 2;

/// R4677000: a dev account reads every patch.
const DEV_TOKEN: &str = "e2e-token-econ";

const MIB: f64 = 1024.0 * 1024.0;

fn mib(bytes: isize) -> f64 {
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

fn card_total(card: &str, at: usize, games: i32, parts: bool, cards: &[String]) -> CardTotal {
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
    if parts {
        *stats.swing.get_mut() = swing_tally(i64::from(games), cards);
        *stats.created_swing.get_mut() = swing_tally(i64::from(games) / 2, cards);
        if at.is_multiple_of(CHOICES_EVERY) {
            *stats.choices.get_mut() = choices(games, cards);
        }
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

fn fixture(versions: &[String], cards: &[String]) -> StatsTotals {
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
                    let filed: IndexMap<String, CardTotal> = cards
                        .iter()
                        .enumerate()
                        .map(|(at, card)| {
                            let games = 20 + ((at * 7 + v * 13) % 90) as i32;
                            (card.clone(), card_total(card, at, games, parts, cards))
                        })
                        .collect();
                    totals.cards.insert(key, filed);
                }
            }
        }
    }
    totals
}

/// What the walk reads of an answer; the rest is skipped, so the test holds no copy.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Patches {
    patch: Option<String>,
    previous_patch: Option<String>,
}

async fn read(app: &Arc<App>, path: &str) -> (Patches, u64) {
    let request = axum::http::Request::builder()
        .method("GET")
        .uri(format!("https://server.test{path}"))
        .header("x-forwarded-for", "203.0.113.7")
        .header("authorization", format!("Bearer {DEV_TOKEN}"))
        .body(Body::empty())
        .unwrap_or_else(|error| panic!("a test request: {error}"));
    let response = app::router(Arc::clone(app))
        .oneshot(request)
        .await
        .unwrap_or_else(|error: std::convert::Infallible| match error {});
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|error| panic!("{path}'s body: {error}"));
    assert_eq!(status, 200, "{path}: {}", String::from_utf8_lossy(&bytes));
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let patches = serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{path}'s body: {error}"));
    (patches, hasher.finish())
}

/// `v0.8.5m`'s patch is `v0.8.5`, as the bot names it.
fn patch_of(version: &str) -> &str {
    version.trim_end_matches(|letter: char| letter.is_ascii_lowercase())
}

/// Printed, never asserted: it holds the fixture.
fn resident() -> String {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| status.lines().find(|line| line.starts_with("VmRSS:")).map(str::to_string))
        .map_or_else(
            || "VmRSS: unknown".to_string(),
            |line| line.split_whitespace().collect::<Vec<_>>().join(" "),
        )
}

struct Weighed {
    baseline: isize,
    peak: isize,
}

impl Weighed {
    async fn read(&mut self, app: &Arc<App>, path: &str) -> (Patches, u64) {
        let before = held();
        reset_peak();
        let started = Instant::now();
        let body = read(app, path).await;
        let read_peak = peak();
        self.peak = self.peak.max(read_peak - self.baseline);
        eprintln!(
            "{path}: held {:+.1} MiB, now {:.1} MiB; peak {:.1} MiB above the store; {} ms; {}",
            mib(held() - before),
            mib(held() - self.baseline),
            mib(read_peak - self.baseline),
            started.elapsed().as_millis(),
            resident(),
        );
        body
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r8053000_the_card_sets_sequence_and_a_stats_reader_stay_under_the_memory_budget() {
    let app = test_app().await;
    let versions = load_patch_versions().await;
    let current = versions
        .iter()
        .position(|version| version == TEST_CATALOG_VERSION)
        .unwrap_or_else(|| panic!("patches.json lists the catalog's version {TEST_CATALOG_VERSION}"));
    assert!(
        current + 1 >= FIXTURE_VERSIONS,
        "patches.json lists {FIXTURE_VERSIONS} versions to the catalog's"
    );
    let kept: Vec<String> = versions[current + 1 - FIXTURE_VERSIONS..=current].to_vec();
    let cards: Vec<String> = jackioh_cards::CATALOG_IDS.clone();

    let totals = fixture(&kept, &cards);
    let rows: usize = totals.cards.values().map(IndexMap::len).sum();
    assert!(rows >= FIXTURE_MIN_CARD_TOTALS, "the fixture holds {rows} card totals, production about 620k");
    let Db::Fake(data) = &app.db else {
        panic!("the test app runs on the fake store");
    };
    data.lock().await.tables.stats_totals = Arc::new(totals);

    let mut weighed = Weighed { baseline: held(), peak: 0 };
    eprintln!("{rows} card totals over {} versions, {} cards; {}", kept.len(), cards.len(), resident());

    // Live figures for every version, dev ones for each patch's newest, as production's log showed.
    let started = Instant::now();
    let (first, _) = weighed.read(&app, "/api/stats/cards?source=live").await;
    let after_first = held() - weighed.baseline;
    let mut walked = Vec::new();
    let mut newest: Vec<String> = Vec::new();
    let mut answers: Vec<(String, u64)> = Vec::new();
    let mut version = first.patch;
    while let Some(at) = version.filter(|at| kept.contains(at)) {
        let path = format!("/api/stats/cards?source=live&patch={at}");
        let (live, answer) = weighed.read(&app, &path).await;
        answers.push((path, answer));
        if !newest.iter().any(|held| patch_of(held) == patch_of(&at)) {
            weighed.read(&app, &format!("/api/stats/cards?source=dev&patch={at}")).await;
            newest.push(at.clone());
        }
        version = live.previous_patch;
        walked.push(at);
    }
    let card_sets = started.elapsed();
    let card_sets_reads = 1 + walked.len() + newest.len();
    assert_eq!(walked, kept.iter().rev().cloned().collect::<Vec<_>>(), "the walk reads every kept version");

    // R1973002: the patch bar lists each patch's newest version.
    let started = Instant::now();
    for at in &newest {
        weighed.read(&app, &format!("/api/stats/cards?patch={at}&mode=all")).await;
        weighed.read(&app, &format!("/api/stats/games?patch={at}&mode=all")).await;
    }
    weighed.read(&app, "/api/stats/play-rates").await;
    let stats_reader = started.elapsed();
    let stats_reads = newest.len() * 2 + 1;

    let after = held() - weighed.baseline;
    eprintln!(
        "after the first read {:.1} MiB; the card-sets reader {} reads in {:.1} s, the /stats reader {} in {:.1} s; \
         held after {:.1} MiB, peak {:.1} MiB, budget {:.1} MiB; {}",
        mib(after_first),
        card_sets_reads,
        card_sets.as_secs_f64(),
        stats_reads,
        stats_reader.as_secs_f64(),
        mib(after),
        mib(weighed.peak),
        CARD_STATS_MEMORY_BUDGET_BYTES as f64 / MIB,
        resident(),
    );
    // R8053000: a window let go for its weight is cut again and answers as it did.
    let (path, answer) = &answers[1];
    let loads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&loads);
    data.lock().await.on_call = Some(Arc::new(move |method: &str| {
        if method == "statsTotals.load" {
            counted.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }));
    let (_, again) = read(&app, path).await;
    assert_eq!(
        loads.load(Ordering::Relaxed),
        1,
        "{path} was still kept: no window was let go for its weight"
    );
    assert_eq!(again, *answer, "{path} answered otherwise once cut again");

    let budget = isize::try_from(CARD_STATS_MEMORY_BUDGET_BYTES).expect("the budget fits an isize");
    assert!(
        weighed.peak < budget,
        "the card statistics peaked at {:.1} MiB above the store, over CARD_STATS_MEMORY_BUDGET_BYTES ({:.1} \
         MiB): the server would not fit a 1 GiB container (#8053)",
        mib(weighed.peak),
        mib(budget),
    );
    assert!(
        after < budget,
        "the card statistics hold {:.1} MiB after the sequence, over CARD_STATS_MEMORY_BUDGET_BYTES ({:.1} MiB)",
        mib(after),
        mib(budget),
    );
}
