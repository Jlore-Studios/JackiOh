//! #8340, R8340000: the card statistics' heap above the seeded store while anyone reads the play versions'
//! tables and the Hall of Fame, the reads that load every version's card totals (R5174000).
//!
//! The fixture is R8053000's (`support::stats_fixture`) and production's created tokens beside it: about
//! 18k a version under development's random AI games, 87% of production's card totals on 2026-12-18. One
//! test, its count process-wide, as loads cross threads.

mod support {
    pub mod stats_fixture;
    pub mod test_app;
}

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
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

/// Production's created tokens a version: 623k card totals over its 34 patches on 2026-12-18.
const TOKENS_PER_VERSION: usize = 18_000;

const FIXTURE_MIN_TOKEN_TOTALS: usize = 550_000;

/// What `/stats`' Experimental tab reads, Major patch running first, as anyone reads it.
const READS: [&str; 4] = [
    "/api/stats/versions?scope=major",
    "/api/stats/versions",
    "/api/stats/hall-of-fame",
    "/api/stats/versions?pilot=human",
];

/// The body's hash, so the test holds no copy.
async fn read(app: &Arc<App>, path: &str) -> u64 {
    let request = axum::http::Request::builder()
        .method("GET")
        .uri(format!("https://server.test{path}"))
        .header("x-forwarded-for", "203.0.113.7")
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
    hasher.finish()
}

async fn seeded(versions: &[String], cards: &[String], tokens: usize) -> Arc<App> {
    let app = test_app().await;
    let totals = fixture(versions, cards, tokens);
    let rows: usize = totals.cards.values().map(IndexMap::len).sum();
    assert!(rows >= FIXTURE_MIN_CARD_TOTALS, "the fixture holds {rows} card totals, production about 620k");
    let Db::Fake(data) = &app.db else {
        panic!("the test app runs on the fake store");
    };
    data.lock().await.tables.stats_totals = Arc::new(totals);
    app
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r8340000_the_play_versions_load_stays_under_the_budget_and_answers_as_with_no_tokens() {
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
    assert!(
        kept.len() * TOKENS_PER_VERSION >= FIXTURE_MIN_TOKEN_TOTALS,
        "the fixture holds {} created tokens' totals, production about 620k",
        kept.len() * TOKENS_PER_VERSION
    );

    // The answers on a store with no created token, which no play version reads.
    let mut answers = Vec::new();
    {
        let app = seeded(&kept, &cards, 0).await;
        for path in READS {
            answers.push(read(&app, path).await);
        }
    }

    let app = seeded(&kept, &cards, TOKENS_PER_VERSION).await;
    let baseline = held();
    let mut most = 0;
    eprintln!("{} versions with {TOKENS_PER_VERSION} created tokens each; {}", kept.len(), resident());
    for (path, answer) in READS.into_iter().zip(answers) {
        let before = held();
        reset_peak();
        let started = Instant::now();
        let read = read(&app, path).await;
        let read_peak = peak() - baseline;
        most = most.max(read_peak);
        eprintln!(
            "{path}: held {:+.1} MiB, now {:.1} MiB; peak {:.1} MiB above the store; {} ms; {}",
            mib(held() - before),
            mib(held() - baseline),
            mib(read_peak),
            started.elapsed().as_millis(),
            resident(),
        );
        assert_eq!(read, answer, "{path} answered otherwise beside the created tokens");
    }
    let after = held() - baseline;
    let budget = isize::try_from(CARD_STATS_MEMORY_BUDGET_BYTES).expect("the budget fits an isize");
    eprintln!("held after {:.1} MiB, peak {:.1} MiB, budget {:.1} MiB", mib(after), mib(most), mib(budget));
    assert!(
        most < budget,
        "the play versions' load peaked at {:.1} MiB above the store, over CARD_STATS_MEMORY_BUDGET_BYTES \
         ({:.1} MiB): does it keep the created tokens? The server would not fit a 1 GiB container (#8340)",
        mib(most),
        mib(budget),
    );
    assert!(
        after < budget,
        "the play versions' snapshot holds {:.1} MiB, over CARD_STATS_MEMORY_BUDGET_BYTES ({:.1} MiB)",
        mib(after),
        mib(budget),
    );
}
