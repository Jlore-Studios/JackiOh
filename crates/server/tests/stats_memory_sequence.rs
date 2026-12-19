//! #8053, R8053000: the card statistics' heap above the seeded store while the bot's card-sets reader
//! (`bot/go/internal/cardsets`, `Read`) and a `/stats` reader page through every patch, as a dev account.
//!
//! The fixture assumes production's shape (about 620k card totals): every catalog card under every key of
//! each version, swing parts on one key per card (`support::stats_fixture`). One test, its count
//! process-wide, as loads cross threads.

mod support {
    pub mod stats_fixture;
    pub mod test_app;
}

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use axum::body::Body;
use indexmap::IndexMap;
use jackioh_server::api::catalog::load_patch_versions;
use jackioh_server::app::{self, App};
use jackioh_server::config::CARD_STATS_MEMORY_BUDGET_BYTES;
use jackioh_server::db::store::Db;
use tower::ServiceExt;

use support::stats_fixture::{
    FIXTURE_MIN_CARD_TOTALS, FIXTURE_VERSIONS, fixture, held, mib, peak, reset_peak, resident,
};
use support::test_app::{TEST_CATALOG_VERSION, test_app};

/// R4677000: a dev account reads every patch.
const DEV_TOKEN: &str = "e2e-token-econ";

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

    let totals = fixture(&kept, &cards, 0);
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
    let budget = isize::try_from(CARD_STATS_MEMORY_BUDGET_BYTES).expect("the budget fits an isize");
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
        mib(budget),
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
