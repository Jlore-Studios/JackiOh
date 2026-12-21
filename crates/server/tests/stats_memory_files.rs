//! #8340, R8340003: the play versions' load's heap off the statistics files, as production reads its
//! development games (R8150003): created tokens and deck cards' choices in every part. One test, its count
//! process-wide.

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
use jackioh_server::config::STATS_FILES_MEMORY_BUDGET_BYTES;
use jackioh_server::db::stats_files::StatsTables;
use jackioh_server::db::store::Db;
use jackioh_server::env::DEV_TOTALS_URL;
use tower::ServiceExt;

use support::stats_fixture::{
    FIXTURE_MIN_CARD_TOTALS, FIXTURE_VERSIONS, fixture, held, mib, peak, reset_peak, resident,
};
use support::test_app::{TEST_CATALOG_VERSION, TestAppOptions, test_app, test_app_with};

/// The newest of `FIXTURE_VERSIONS`, each as large: a part read whole held one version's, and writing all
/// 32 took minutes unoptimized.
const FILES_VERSIONS: usize = 4;

/// As `stats_memory_versions.rs`' own.
const TOKENS_PER_VERSION: usize = 18_000;

const CHOICES_OFFERS: usize = 16;

/// The Experimental tab's reads, anonymous.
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r8340003_the_play_versions_load_off_the_files_stays_under_its_budget_and_answers_as_the_store() {
    let versions = load_patch_versions().await;
    let current = versions
        .iter()
        .position(|version| version == TEST_CATALOG_VERSION)
        .unwrap_or_else(|| panic!("patches.json lists the catalog's version {TEST_CATALOG_VERSION}"));
    assert!(
        current + 1 >= FIXTURE_VERSIONS,
        "patches.json lists {FIXTURE_VERSIONS} versions to the catalog's"
    );
    let kept: Vec<String> = versions[current + 1 - FILES_VERSIONS..=current].to_vec();
    let cards: Vec<String> = jackioh_cards::CATALOG_IDS.clone();

    // The store's answers, with no token or choices.
    let mut answers = Vec::new();
    {
        let app = test_app().await;
        let Db::Fake(data) = &app.db else {
            panic!("the test app runs on the fake store");
        };
        let totals = fixture(&kept, &cards, 0, 0);
        let rows: usize = totals.cards.values().map(IndexMap::len).sum();
        assert!(
            rows / FILES_VERSIONS * FIXTURE_VERSIONS >= FIXTURE_MIN_CARD_TOTALS,
            "a version holds {} card totals, production's about 620k over {FIXTURE_VERSIONS}",
            rows / FILES_VERSIONS
        );
        data.lock().await.tables.stats_totals = Arc::new(totals);
        for path in READS {
            answers.push(read(&app, path).await);
        }
    }

    let dir = std::env::temp_dir().join(format!("jackioh-stats-memory-files-{}", uuid::Uuid::new_v4()));
    let started = Instant::now();
    StatsTables {
        totals: fixture(&kept, &cards, TOKENS_PER_VERSION, CHOICES_OFFERS),
        ..StatsTables::default()
    }
    .write_dir(&dir)
    .unwrap_or_else(|error| panic!("the fixture's files: {error}"));
    eprintln!("{} versions written in {} ms", kept.len(), started.elapsed().as_millis());
    let app = test_app_with(TestAppOptions {
        env: vec![(DEV_TOTALS_URL.to_owned(), dir.display().to_string())],
        ..TestAppOptions::default()
    })
    .await;
    let baseline = held();
    let mut most = 0;
    for (path, answer) in READS.into_iter().zip(answers) {
        reset_peak();
        let started = Instant::now();
        let read = read(&app, path).await;
        most = most.max(peak() - baseline);
        eprintln!(
            "{path}: now {:.1} MiB, peak {:.1} MiB above the app; {} ms; {}",
            mib(held() - baseline),
            mib(peak() - baseline),
            started.elapsed().as_millis(),
            resident(),
        );
        assert_eq!(
            read, answer,
            "{path} answered otherwise off the files, beside the tokens and the choices"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
    let budget = isize::try_from(STATS_FILES_MEMORY_BUDGET_BYTES).expect("the budget fits an isize");
    eprintln!("peak {:.1} MiB, budget {:.1} MiB", mib(most), mib(budget));
    assert!(
        most < budget,
        "the play versions' load off the files peaked at {:.1} MiB, over STATS_FILES_MEMORY_BUDGET_BYTES ({:.1} \
         MiB): does a part's read hold the cards it drops, the Cards tab's parts or the drills (R8340003)? The \
         server would not fit a 1 GiB container (#8340)",
        mib(most),
        mib(budget),
    );
}
