//! #8340, R8340000: the play versions' load's heap above R8053000's store, production's created tokens and
//! (R8340001) its deck cards' choices. One test, its count process-wide.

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
use jackioh_server::config::PLAY_VERSIONS_MEMORY_BUDGET_BYTES;
use jackioh_server::db::store::Db;
use tower::ServiceExt;

use support::stats_fixture::{
    FIXTURE_MIN_CARD_TOTALS, FIXTURE_VERSIONS, fixture, held, mib, peak, reset_peak, resident,
};
use support::test_app::{TEST_CATALOG_VERSION, test_app};

/// About production's: 623k over 34 patches.
const TOKENS_PER_VERSION: usize = 18_000;

const FIXTURE_MIN_TOKEN_TOTALS: usize = 550_000;

/// R8340001: production's deck card rows held 4.8 KB of choices on average on 2026-12-19.
const CHOICES_OFFERS: usize = 16;

const FIXTURE_MIN_CHOICES_BYTES: usize = 4_000;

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

async fn seeded(versions: &[String], cards: &[String], tokens: usize, offers: usize) -> Arc<App> {
    let app = test_app().await;
    let totals = fixture(versions, cards, tokens, offers);
    let rows: usize = totals.cards.values().map(IndexMap::len).sum();
    assert!(rows >= FIXTURE_MIN_CARD_TOTALS, "the fixture holds {rows} card totals, production about 620k");
    if offers > 0 {
        let newest = totals.cards.values().last().and_then(|cards| cards.values().next());
        let choices = newest.map(|total| serde_json::to_string(&total.stats.choices)).transpose();
        let bytes =
            choices.unwrap_or_else(|error| panic!("choices as JSON: {error}")).map_or(0, |json| json.len());
        assert!(
            bytes >= FIXTURE_MIN_CHOICES_BYTES,
            "a deck card's choices hold {bytes} bytes, production's 4.8 KB"
        );
    }
    let Db::Fake(data) = &app.db else {
        panic!("the test app runs on the fake store");
    };
    data.lock().await.tables.stats_totals = Arc::new(totals);
    app
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r8340000_r8340002_the_play_versions_load_stays_under_its_budget_and_answers_as_with_no_tokens() {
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

    // The answers with no token.
    let mut answers = Vec::new();
    {
        let app = seeded(&kept, &cards, 0, 0).await;
        for path in READS {
            answers.push(read(&app, path).await);
        }
    }

    let app = seeded(&kept, &cards, TOKENS_PER_VERSION, CHOICES_OFFERS).await;
    let baseline = held();
    let mut most = 0;
    let mut peaks = Vec::new();
    eprintln!("{} versions with {TOKENS_PER_VERSION} created tokens each; {}", kept.len(), resident());
    for (path, answer) in READS.into_iter().zip(answers) {
        let before = held();
        reset_peak();
        let started = Instant::now();
        let read = read(&app, path).await;
        let read_peak = peak() - baseline;
        most = most.max(read_peak);
        peaks.push(read_peak);
        eprintln!(
            "{path}: held {:+.1} MiB, now {:.1} MiB; peak {:.1} MiB above the store; {} ms; {}",
            mib(held() - before),
            mib(held() - baseline),
            mib(read_peak),
            started.elapsed().as_millis(),
            resident(),
        );
        assert_eq!(read, answer, "{path} answered otherwise beside the created tokens and the choices");
    }
    // The first read loads the snapshot and builds its kept tables (R5364000): beside the snapshot it holds
    // no more than a later read's table does, so nothing the load read first is kept through them.
    let (loading, later) = peaks.split_first().expect("a read");
    let later = later.iter().copied().max().unwrap_or(0);
    assert!(
        *loading <= later,
        "the loading read peaked at {:.1} MiB above the store, over a later read's {:.1} MiB: does the load \
         keep what it read first (its records or the play versions) through `keep_answers` (R8340002)?",
        mib(*loading),
        mib(later),
    );
    let after = held() - baseline;
    let budget = isize::try_from(PLAY_VERSIONS_MEMORY_BUDGET_BYTES).expect("the budget fits an isize");
    eprintln!("held after {:.1} MiB, peak {:.1} MiB, budget {:.1} MiB", mib(after), mib(most), mib(budget));
    assert!(
        most < budget,
        "the play versions' load peaked at {:.1} MiB above the store, over PLAY_VERSIONS_MEMORY_BUDGET_BYTES \
         ({:.1} MiB): does it keep the created tokens or the choices, or a table every version's parts \
         (R8340002)? The server would not fit a 1 GiB container (#8340)",
        mib(most),
        mib(budget),
    );
    assert!(
        after < budget,
        "the play versions' snapshot holds {:.1} MiB, over PLAY_VERSIONS_MEMORY_BUDGET_BYTES ({:.1} MiB)",
        mib(after),
        mib(budget),
    );
}
