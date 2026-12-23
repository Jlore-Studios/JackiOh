//! Deploy probes (`src/api/health.rs`, #861): GET /healthz and GET /readyz.

use std::sync::Arc;

use serde_json::Value;

use jackioh_server::api::catalog::DEPLOYED_COMMIT_HEADER;
use jackioh_server::api::http::AuthLevel;
use jackioh_server::app;
use jackioh_server::db::pg::{PostgresStoreOptions, create_postgres_store};
use jackioh_server::db::store::Db;

use crate::support::common::with_ban;
use crate::support::deps::{TestAppOptions, call, test_app, test_app_with};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn with_commit(db: Option<Db>) -> TestAppOptions {
    TestAppOptions { env: vec![("DEPLOYED_COMMIT".into(), COMMIT.into())], db, ..TestAppOptions::default() }
}

/// A Postgres pool that can never answer: its address held no listener from the moment the port
/// was taken.
fn unreachable_store() -> Db {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port for the refused address");
    let port = listener.local_addr().expect("the bound address").port();
    drop(listener);
    Db::Pg(
        create_postgres_store(&PostgresStoreOptions {
            connection_string: format!("postgres://jackioh:unused@127.0.0.1:{port}/jackioh"),
            max: None,
        })
        .expect("a pool over a refused address builds"),
        std::sync::Arc::new(jackioh_server::seal::EngineKeys::default()),
    )
}

#[tokio::test]
async fn healthz_answers_200_with_the_catalog_version_and_the_deployed_commit() {
    let app = test_app_with(with_commit(None)).await;
    let (status, headers, body) = call(&app, "GET", "/healthz", None, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(body["status"], Value::String("ok".to_string()));
    assert_eq!(body["version"], Value::String(jackioh_cards::catalog_version().to_string()));
    assert_eq!(
        headers.get(DEPLOYED_COMMIT_HEADER).and_then(|value| value.to_str().ok()).unwrap_or_default(),
        COMMIT
    );
}

#[tokio::test]
async fn healthz_answers_200_with_the_database_down() {
    let app = test_app_with(with_commit(Some(unreachable_store()))).await;
    let (status, _, _) = call(&app, "GET", "/healthz", None, Value::Null).await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn readyz_answers_200_once_the_store_answers() {
    let app = test_app_with(with_commit(None)).await;
    let (status, headers, body) = call(&app, "GET", "/readyz", None, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(body["status"], Value::String("ok".to_string()));
    assert_eq!(body["version"], Value::String(jackioh_cards::catalog_version().to_string()));
    assert_eq!(
        headers.get(DEPLOYED_COMMIT_HEADER).and_then(|value| value.to_str().ok()).unwrap_or_default(),
        COMMIT
    );
}

#[tokio::test(start_paused = true)]
async fn readyz_answers_503_while_the_database_does_not() {
    let app = test_app_with(with_commit(Some(unreachable_store()))).await;
    let (status, _, body) = call(&app, "GET", "/readyz", None, Value::Null).await;
    assert_eq!(status, 503);
    assert_eq!(body["error"]["code"], Value::String("unavailable".to_string()));
}

#[test]
fn both_probes_are_open_get_routes() {
    for path in ["/healthz", "/readyz"] {
        let route = app::ROUTES
            .iter()
            .find(|route| route.0 == "GET" && route.1 == path)
            .unwrap_or_else(|| panic!("ROUTES holds GET {path}"));
        assert_eq!(route.2, AuthLevel::None);
    }
}

// #8780: the tests' apps share the parsed catalog; an app whose catalog differs holds its own.
#[tokio::test]
async fn test_apps_share_one_catalog_and_a_ban_or_a_commit_stays_with_its_app() {
    let first = test_app().await;
    let second = test_app().await;
    assert!(Arc::ptr_eq(&first.catalog, &second.catalog));

    let victim = first.catalog.card_ids[0].clone();
    let catalog = Some(with_ban(&first.catalog, &victim));
    let banned = test_app_with(TestAppOptions { catalog, ..TestAppOptions::default() }).await;
    let committed = test_app_with(with_commit(None)).await;
    assert!(!Arc::ptr_eq(&banned.catalog, &first.catalog));
    assert!(!Arc::ptr_eq(&committed.catalog, &first.catalog));
    assert!(banned.catalog.is_banned(&victim));
    assert_eq!(committed.catalog.commit.as_deref(), Some(COMMIT));

    let later = test_app().await;
    assert!(Arc::ptr_eq(&later.catalog, &first.catalog));
    assert!(!later.catalog.is_banned(&victim));
    assert_eq!(later.catalog.commit, None);
}
