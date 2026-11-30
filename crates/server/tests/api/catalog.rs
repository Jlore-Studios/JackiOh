//! Catalog and validator bindings (`src/api/catalog.rs`, SPEC §9.4, §11, docs/v0.3.0/README.md V18).
//! - R163: unauthenticated catalog endpoint (R105).
//! - R164: server-side ban list.
//! - R388: GET /api/catalog/:version for shipped patches (§10.1).

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Value, json};
use tower::ServiceExt;

use jackioh_engine::{CardDefs, validator};
use jackioh_server::api::catalog::{self as catalog_api, Catalog, DEPLOYED_COMMIT_HEADER};
use jackioh_server::api::http::AuthLevel;
use jackioh_server::app::{self, App};
use jackioh_server::bug_reports::BUG_REPORTS_HEADER;
use jackioh_server::config::API_REQUESTS_PER_MINUTE;
use jackioh_server::env::load_env;

use crate::support::deps::from_json;
use crate::support::test_app::API_RATE_WINDOW_MS;

// Harness

/// `E2E=1` (the fake store, the fixture auth and R144's fixtures) at the compiled-in catalog version,
/// built by the same two calls `main.rs` makes.
fn test_env() -> IndexMap<String, String> {
    let mut source = IndexMap::new();
    for (name, value) in [("E2E", "1"), ("NODE_ENV", "test"), ("TRUSTED_PROXY_HOPS", "1")] {
        source.insert(name.to_string(), value.to_string());
    }
    source.insert(
        "CATALOG_VERSION".to_string(),
        jackioh_cards::catalog_version().to_string(),
    );
    source
}

async fn app_from(source: &IndexMap<String, String>) -> Arc<App> {
    let env = app::load_server_env(source).expect("the test environment loads");
    app::build(env).await.expect("the test app builds")
}

async fn test_app() -> Arc<App> {
    app_from(&test_env()).await
}

/// The same server, holding `catalog` instead of the one it built.
async fn app_holding(catalog: Catalog) -> Arc<App> {
    let built = Arc::try_unwrap(test_app().await)
        .ok()
        .expect("app::build keeps no second handle on the App it returns");
    Arc::new(App { catalog, ..built })
}

/// One response, read whole: the status, the headers and the body's bytes as text.
struct Reply {
    status: u16,
    headers: HeaderMap,
    text: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).expect("the body is JSON")
    }
}

/// A GET through the whole router (CORS included).
async fn get(app: &Arc<App>, path: &str, token: Option<&str>) -> Reply {
    let mut builder = Request::builder()
        .method("GET")
        .uri(path)
        .header("content-type", "application/json")
        .header("x-forwarded-for", "203.0.113.7");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let request = builder.body(Body::empty()).expect("a well-formed request");
    let response = app::router(app.clone())
        .oneshot(request)
        .await
        .expect("the router always answers");
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("the body reads");
    Reply {
        status,
        headers,
        text: String::from_utf8(bytes.to_vec()).expect("the body is UTF-8"),
    }
}

/// The catalog file the server loads, as raw defs, so the tests count it and not a transcription.
/// R1420: whether an entry's set ships: the server serves, seeds and counts only those.
fn ships(def: &Value) -> bool {
    serde_json::from_value::<jackioh_engine::SetName>(def["set"].clone())
        .map_or(true, jackioh_engine::set_ships)
}

/// `catalog.json`'s entries of the sets that ship (R1420), as the server loads and serves them.
fn catalog_file() -> Value {
    let file: serde_json::Map<String, Value> =
        serde_json::from_str(jackioh_cards::catalog_json()).expect("catalog.json is JSON");
    Value::Object(file.into_iter().filter(|(_, def)| ships(def)).collect())
}

fn sorted_keys(object: &Value) -> Vec<String> {
    let mut keys: Vec<String> = object
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

/// §9.4 L2's `DECK_SIZE`, as a slice length.
const DECK: usize = jackioh_engine::config::DECK_SIZE as usize;

/// The first `count` ids of the catalog that are not tokens, in catalog order.
fn legal(catalog: &Catalog, count: usize) -> Vec<String> {
    catalog
        .card_ids
        .iter()
        .filter(|id| !catalog.is_token(id))
        .take(count)
        .cloned()
        .collect()
}

/// One copy of each, as the validator's collection.
fn one_of_each(ids: &[String]) -> Value {
    Value::Object(ids.iter().map(|id| (id.clone(), json!(1))).collect())
}

/// What a handler hands the shared validator for this catalog handle: its version, every definition,
/// and the ids the handle bans. Bannedness is read through the handle and nowhere else (R164).
fn snapshot(catalog: &Catalog) -> Value {
    let banned: Vec<String> = catalog
        .card_ids
        .iter()
        .filter(|id| catalog.is_banned(id))
        .cloned()
        .collect();
    json!({ "version": catalog.version, "cards": catalog_file(), "banned": banned })
}

/// The validator's verdict: empty for `{ ok: true }`, else its errors.
fn issues(result: impl Serialize) -> Vec<Value> {
    let value = serde_json::to_value(&result).expect("a verdict serializes");
    if value.get("ok") == Some(&json!(true)) || value.get("Ok").is_some() {
        return Vec::new();
    }
    value
        .get("errors")
        .or_else(|| value.get("Err"))
        .and_then(Value::as_array)
        .cloned()
        .expect("a refusal carries its errors")
}

/// `scope: "trio"` (the default): L1–L6 over `decks` (R253).
fn validate_trio(decks: Value, catalog: &Catalog, owned: Value) -> Vec<Value> {
    issues(validator::validate_loadout(&from_json(json!({
        "decks": decks,
        "catalog": snapshot(catalog),
        "collection": owned,
    }))))
}

/// `scope: "deck"`: one Best-of-1 deck on the one-deck rules L2, L3, L5 and L6 (R253).
fn validate_one(deck: Value, catalog: &Catalog, owned: Value) -> Vec<Value> {
    issues(validator::validate_deck(&from_json(json!({
        "deck": deck,
        "catalog": snapshot(catalog),
        "collection": owned,
    }))))
}

/// Unnamed decks from their card lists.
fn decks(lists: &[Vec<String>]) -> Value {
    Value::Array(lists.iter().map(|cards| json!({ "cards": cards })).collect())
}

fn rules(found: &[Value]) -> Vec<String> {
    found
        .iter()
        .map(|issue| issue["rule"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// A complete environment, so `load_env` is asked only about the one variable a test changes.
fn valid_env() -> IndexMap<String, String> {
    let mut source = IndexMap::new();
    for (name, value) in [
        ("SUPABASE_URL", "https://project.supabase.test"),
        (
            "SUPABASE_SECRET_KEY",
            "sb_secret_0123456789abcdefghijklmnopqrstuv",
        ),
        (
            "DATABASE_URL",
            "postgres://postgres:postgres@localhost:5432/jackioh",
        ),
        ("CODE_PEPPER", "a-pepper-of-at-least-thirty-two-characters"),
        ("PUBLIC_ORIGINS", "https://play.jackioh.test"),
        ("NODE_ENV", "test"),
    ] {
        source.insert(name.to_string(), value.to_string());
    }
    source.insert(
        "CATALOG_VERSION".to_string(),
        jackioh_cards::catalog_version().to_string(),
    );
    source
}

// catalog (`mod loaded_catalog`: a `mod catalog` inside `catalog.rs` is clippy's module_inception)

mod loaded_catalog {
    use super::*;

    #[tokio::test]
    async fn loads_crates_cards_catalog_json_compiled_in() {
        let app = test_app().await;
        // §8, §7 and patch v0.2.0 (B2.1): every entry the shipped file holds, across its sets.
        let mut ids = app.catalog.card_ids.clone();
        ids.sort();
        assert_eq!(ids, sorted_keys(&catalog_file()));
        let served = get(&app, "/api/catalog", None).await.json();
        assert!(
            !served["defs"]["core-001"]["name"]
                .as_str()
                .unwrap_or_default()
                .is_empty()
        );
    }

    #[test]
    fn derives_a_version_from_the_catalog_s_own_bytes_so_it_cannot_drift_from_the_data() {
        let version = catalog_api::version_of("{}");
        let hex = version.strip_prefix("c1-").expect("the c1- prefix");
        assert_eq!(hex.len(), 12, "{version}");
        assert!(
            hex.chars()
                .all(|ch| ch.is_ascii_digit() || ('a'..='f').contains(&ch)),
            "{version}"
        );
        assert_eq!(catalog_api::version_of("{}"), catalog_api::version_of("{}"));
        assert_ne!(catalog_api::version_of("{}"), catalog_api::version_of("{ }"));
    }

    /// The server serves the compiled-in version whatever `CATALOG_VERSION` says: a stale or missing
    /// value boots on it, so a card patch ships without a hand edit on the host.
    #[tokio::test]
    async fn serves_the_compiled_in_version_whatever_the_environment_says_section_9_4_both_halves_must_agree()
    {
        let app = test_app().await;
        assert_eq!(app.catalog.version, jackioh_cards::catalog_version());

        let mut stale = valid_env();
        stale.insert("CATALOG_VERSION".to_string(), "core-2026-09".to_string());
        let env = load_env(&stale).expect("a stale CATALOG_VERSION must not stop the boot");
        assert_eq!(env.catalog_version, jackioh_cards::catalog_version());

        let mut unset = valid_env();
        unset.shift_remove("CATALOG_VERSION");
        let env = load_env(&unset).expect("CATALOG_VERSION is optional");
        assert_eq!(env.catalog_version, jackioh_cards::catalog_version());
    }

    #[tokio::test]
    async fn marks_tokens_as_tokens_section_9_4_l3_no_token_tagged_cards_in_a_deck() {
        let app = test_app().await;
        let raw = catalog_file();
        let mut tokens: Vec<String> = app
            .catalog
            .card_ids
            .iter()
            .filter(|id| app.catalog.is_token(id))
            .cloned()
            .collect();
        tokens.sort();
        let mut flagged: Vec<String> = sorted_keys(&raw)
            .into_iter()
            .filter(|id| raw[id.as_str()]["token"] == json!(true))
            .collect();
        flagged.sort();
        assert_eq!(tokens, flagged);
    }

    #[test]
    fn catalog_from_keeps_the_ban_hook_available_for_l6() {
        let catalog = catalog_api::catalog_from(CardDefs::default(), "v0");
        assert!(catalog.card_ids.is_empty());
        assert!(!catalog.is_banned("core-001"));
    }
}

// The loadout validator binding (§9.4: one module, shared)

mod loadout_validator_binding_section_9_4_one_module_shared {
    use super::*;

    #[tokio::test]
    async fn adapts_the_shared_module_s_verdict_without_restating_a_rule() {
        let app = test_app().await;
        let legal = legal(&app.catalog, 3 * DECK);
        let owned = one_of_each(&legal);

        let found = validate_trio(
            decks(&[
                legal[..DECK].to_vec(),
                legal[DECK..2 * DECK].to_vec(),
                legal[2 * DECK..].to_vec(),
            ]),
            &app.catalog,
            owned.clone(),
        );
        assert_eq!(found, Vec::<Value>::new());

        // One deck short of DECK_SIZE: the shared module names the rule, the deck and the card.
        let short = validate_trio(
            decks(&[
                legal[..DECK - 1].to_vec(),
                legal[DECK..2 * DECK].to_vec(),
                legal[2 * DECK..].to_vec(),
            ]),
            &app.catalog,
            owned,
        );
        assert!(rules(&short).contains(&"L2".to_string()));
        assert!(!short[0]["message"].as_str().unwrap_or_default().is_empty());
    }

    #[tokio::test]
    async fn r253_checks_one_best_of_1_deck_on_the_one_deck_rules_when_the_port_asks_for_scope_deck() {
        let app = test_app().await;
        let legal = legal(&app.catalog, DECK);
        let owned = one_of_each(&legal);

        // One legal deck: as a trio it fails L1 (one deck, not three); as a deck it passes.
        assert_eq!(
            rules(&validate_trio(
                decks(std::slice::from_ref(&legal)),
                &app.catalog,
                owned.clone()
            )),
            vec!["L1"]
        );
        assert_eq!(
            validate_one(json!({ "cards": legal }), &app.catalog, owned.clone()),
            Vec::<Value>::new()
        );

        // One card short: L2, naming the deck by the name the player gave it.
        let short = validate_one(
            json!({ "name": "Midrange", "cards": legal[..DECK - 1] }),
            &app.catalog,
            owned,
        );
        assert_eq!(rules(&short), vec!["L2"]);
        assert_eq!(short[0]["deck"], json!(1));
        assert!(
            short[0]["message"]
                .as_str()
                .unwrap_or_default()
                .contains("Midrange")
        );
    }

    #[tokio::test]
    async fn r253_names_a_trio_s_decks_in_its_messages_when_the_port_passes_their_names() {
        let app = test_app().await;
        let legal = legal(&app.catalog, 3 * DECK);
        let owned = one_of_each(&legal);
        let shared = legal[0].clone();
        let mut second = vec![shared.clone()];
        second.extend_from_slice(&legal[DECK + 1..2 * DECK]);
        let found = validate_trio(
            json!([
                { "name": "Aggro", "cards": legal[..DECK] },
                { "name": "Control", "cards": second },
                { "name": "Tempo", "cards": legal[2 * DECK..] },
            ]),
            &app.catalog,
            owned,
        );
        let l4 = found
            .iter()
            .find(|issue| issue["rule"] == json!("L4"))
            .expect("an L4");
        assert_eq!(l4["cardId"], json!(shared));
        let message = l4["message"].as_str().unwrap_or_default();
        assert!(message.contains("Aggro"), "{message}");
        assert!(message.contains("Control"), "{message}");
        assert!(!message.contains("Deck 1"), "{message}");
    }

    #[tokio::test]
    async fn reports_a_card_the_profile_does_not_own_l5_rather_than_silently_allowing_it() {
        let app = test_app().await;
        let legal = legal(&app.catalog, 3 * DECK);
        let found = validate_trio(
            decks(&[
                legal[..DECK].to_vec(),
                legal[DECK..2 * DECK].to_vec(),
                legal[2 * DECK..].to_vec(),
            ]),
            &app.catalog,
            json!({}),
        );
        assert!(rules(&found).contains(&"L5".to_string()));
    }

    #[tokio::test]
    async fn r141_makes_l5_unreachable_on_its_own_given_r111_s_launch_grant_of_one_copy_of_each() {
        let app = test_app().await;
        let catalog = &app.catalog;
        let legal = legal(catalog, 3 * DECK);
        // R111's launch grant: one copy of every non-token card. The test above owns *nothing*,
        // which R111 makes impossible, so L5 on its own is reachable only there.
        let every: Vec<String> = catalog
            .card_ids
            .iter()
            .filter(|id| !catalog.is_token(id))
            .cloned()
            .collect();
        let owned = one_of_each(&every);
        let token = catalog
            .card_ids
            .iter()
            .find(|id| catalog.is_token(id))
            .cloned()
            .unwrap_or_default();
        let with_first =
            |first: Vec<String>| decks(&[first, legal[DECK..2 * DECK].to_vec(), legal[2 * DECK..].to_vec()]);
        let short_one_and = |last: &str| {
            let mut first = legal[..DECK - 1].to_vec();
            first.push(last.to_string());
            first
        };
        let mut in_two = vec![legal[0].clone()];
        in_two.extend_from_slice(&legal[DECK + 1..2 * DECK]);

        let ways = [
            // A second copy of a card: L3 (MAX_COPIES) is broken before L5 can be.
            ("a repeated card", with_first(short_one_and(legal[0].as_str()))),
            // The same card in two decks: L4.
            (
                "a card in two decks",
                decks(&[legal[..DECK].to_vec(), in_two, legal[2 * DECK..].to_vec()]),
            ),
            // A Token, and an id the catalog does not have: L3 and L6.
            ("a token", with_first(short_one_and(token.as_str()))),
            ("an unknown id", with_first(short_one_and("core-does-not-exist"))),
        ];

        let mut saw_l5 = false;
        for (name, way) in ways {
            let found = rules(&validate_trio(way, catalog, owned.clone()));

            assert_ne!(found, Vec::<String>::new(), "{name} should be refused");
            // The ruling itself: whenever L5 fires against an R111 collection, the rule that made it
            // reachable fired too.
            if found.contains(&"L5".to_string()) {
                saw_l5 = true;
                assert!(
                    found.iter().any(|rule| rule != "L5"),
                    "{name}: L5 was the only rule"
                );
            }
        }
        // Otherwise the loop above would prove the claim by never reaching L5 at all.
        assert!(saw_l5, "no case reached L5, so this proves nothing");
    }
}

// R163 — "The catalog a client that ships none can read"

mod r163_the_catalog_endpoint_section_9_1_section_9_4_r105 {
    use super::*;

    #[tokio::test]
    async fn r163_serves_the_whole_unprojected_catalog_to_a_caller_with_no_account_at_all() {
        let app = test_app().await;

        // PREMISE: §9.4's gate is on: a guarded route (`GET /api/collection`) refuses no token.
        let gated = get(&app, "/api/collection", None).await;
        assert_eq!(gated.status, 401);

        let response = get(&app, "/api/catalog", None).await;
        assert_eq!(response.status, 200);
        let body = response.json();

        // R105's version, so a stale client learns it is stale before it builds a deck.
        assert_eq!(body["version"], json!(app.catalog.version));
        assert_eq!(body["version"], json!(jackioh_cards::catalog_version()));

        // Whole: every entry the catalog holds, every one of them.
        let file = catalog_file();
        assert_eq!(body["defs"], file);

        // Unprojected: not one field is trimmed off a card, or the deckbuilder's verdict would stop
        // being the verdict the save runs.
        for card_id in sorted_keys(&file) {
            assert_eq!(
                sorted_keys(&body["defs"][card_id.as_str()]),
                sorted_keys(&file[card_id.as_str()]),
                "{card_id}"
            );
        }
    }

    #[test]
    fn r163_declares_auth_none_like_the_file_it_stands_in_for() {
        let routes: Vec<(String, bool)> = app::ROUTES
            .iter()
            .filter(|(_, path, _, _)| path.starts_with("/api/catalog"))
            .map(|(method, path, auth, _)| (format!("{method} {path}"), matches!(auth, AuthLevel::None)))
            .collect();
        assert_eq!(
            routes.iter().map(|(route, _)| route.as_str()).collect::<Vec<_>>(),
            vec!["GET /api/catalog", "GET /api/catalog/:version"]
        );
        // "The same bytes for everybody, naming no profile": §9.4's gate is about collection, loadout,
        // queue and match, and card data is none of those.
        assert!(routes.iter().all(|(_, open)| *open));
    }

    #[tokio::test]
    async fn r163_hands_a_pending_account_and_an_anonymous_caller_the_identical_bytes() {
        let app = test_app().await;
        // R144's pending fixture: verified email, `profiles.status = 'pending'`.
        let token = "e2e-token-pending";

        let anonymous = get(&app, "/api/catalog", None).await;
        let pending = get(&app, "/api/catalog", Some(token)).await;

        assert_eq!(anonymous.status, 200);
        assert_eq!(pending.status, 200);
        // It names no profile, so it cannot differ by one.
        assert_eq!(pending.text, anonymous.text);
    }
}

// R388 — card patch history: every patch's catalog, served by version

mod r388_get_api_catalog_version_serves_the_catalog_as_each_patch_left_it_b4_2 {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r388_serves_every_patch_in_patches_json_whole_to_a_caller_with_no_account() {
        let app = test_app().await;
        let versions = catalog_api::load_patch_versions().await;
        assert!(!versions.is_empty(), "patches.json has versions");
        let patches_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cards/patches");
        // R5268000: each snapshot is the fold of its version's delta and every one before it.
        let mut folded = serde_json::Map::new();
        for (read, version) in versions.iter().enumerate() {
            // R109: one address's reads, paced under the API's per-minute limit, which the history
            // outgrew at its 301st version (#5461): a new window before each limit's worth.
            if read > 0 && read % API_REQUESTS_PER_MINUTE == 0 {
                tokio::time::advance(Duration::from_millis(
                    u64::try_from(API_RATE_WINDOW_MS).expect("a window"),
                ))
                .await;
            }
            let response = get(&app, &format!("/api/catalog/{version}"), None).await;
            assert_eq!(response.status, 200, "{version}: expected 200");
            let body = response.json();
            assert_eq!(
                body["version"],
                json!(version),
                "{version}: version field matches"
            );
            let path = patches_dir.join("deltas").join(format!("{version}.json"));
            let raw = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
            let delta: serde_json::Value = serde_json::from_str(&raw)
                .unwrap_or_else(|error| panic!("parse {}: {error}", path.display()));
            for id in delta["unset"].as_array().into_iter().flatten() {
                folded.remove(id.as_str().expect("an id"));
            }
            for (id, entry) in delta["set"].as_object().expect("a set") {
                folded.insert(id.clone(), entry.clone());
            }
            let snapshot: CardDefs = serde_json::from_value(serde_json::Value::Object(folded.clone()))
                .unwrap_or_else(|error| panic!("{version}'s snapshot: {error}"));
            let snapshot_value = serde_json::to_value(&snapshot).expect("CardDefs serializes");
            assert_eq!(
                body["defs"], snapshot_value,
                "{version}: defs match snapshot exactly"
            );
        }
    }

    #[tokio::test]
    async fn r4691002_a_shipped_snapshot_may_be_kept_and_the_live_catalog_never() {
        let app = test_app().await;
        let versions = catalog_api::load_patch_versions().await;
        let shipped = versions.first().expect("patches.json has versions");
        let snapshot = get(&app, &format!("/api/catalog/{shipped}"), None).await;
        assert_eq!(snapshot.status, 200);
        assert_eq!(
            snapshot.headers["cache-control"],
            format!(
                "public, max-age={}",
                jackioh_server::config::CATALOG_SNAPSHOT_MAX_AGE_SECONDS
            )
        );
        // The deploy's live check reads the running commit off the live catalog (CLAUDE.md rule 13).
        assert_eq!(
            get(&app, "/api/catalog", None).await.headers["cache-control"],
            "no-store"
        );
        // A version with no snapshot is answered no-store, never kept.
        let unknown = get(&app, "/api/catalog/v9.9.9", None).await;
        assert_eq!(unknown.status, 404);
        assert_ne!(
            unknown.headers.get("cache-control").map(|value| value.as_bytes()),
            Some(snapshot.headers["cache-control"].as_bytes())
        );
    }

    /// #4011's rule for a read a shared cache keeps: the same bytes and the same `Cache-Control` whatever
    /// the request carries, so a cache keyed on the path alone poisons nobody.
    #[tokio::test]
    async fn r4691002_a_shipped_snapshot_is_the_same_bytes_whatever_the_caller_carries() {
        let app = test_app().await;
        let versions = catalog_api::load_patch_versions().await;
        let path = format!("/api/catalog/{}", versions.first().expect("a shipped patch"));
        let variants: [&[(&str, &str)]; 5] = [
            &[],
            &[("authorization", "Bearer e2e-token-p1")],
            &[("accept-language", "fr-FR"), ("cookie", "sid=abc")],
            &[
                ("x-forwarded-host", "evil.example"),
                ("x-original-url", "/api/admin"),
                ("x-rewrite-url", "/api/admin"),
            ],
            &[
                ("authorization", "Bearer e2e-token-p2"),
                ("accept-language", "zh-CN"),
            ],
        ];
        let mut answers = Vec::new();
        for headers in variants {
            let mut builder = Request::builder()
                .method("GET")
                .uri(&path)
                .header("x-forwarded-for", "203.0.113.7");
            for (name, value) in headers {
                builder = builder.header(*name, *value);
            }
            let response = app::router(app.clone())
                .oneshot(builder.body(Body::empty()).expect("a well-formed request"))
                .await
                .expect("the router always answers");
            let cache = response.headers()["cache-control"].clone();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("the body reads");
            answers.push((cache, bytes));
        }
        assert!(
            answers.windows(2).all(|pair| pair[0] == pair[1]),
            "every caller gets the same snapshot"
        );
    }

    #[tokio::test]
    async fn r388_shows_what_a_patch_changed() {
        let app = test_app().await;
        let v0_1_0 = get(&app, "/api/catalog/v0.1.0", None).await.json();
        let v0_2_0 = get(&app, "/api/catalog/v0.2.0", None).await.json();

        let defs_010 = v0_1_0["defs"].as_object().expect("v0.1.0 defs is an object");
        let defs_020 = v0_2_0["defs"].as_object().expect("v0.2.0 defs is an object");

        assert_eq!(defs_010.len(), 109, "v0.1.0 has 109 card defs");
        assert_eq!(defs_020.len(), 317, "v0.2.0 has 317 card defs");

        // core-016 (Hit Job) cost 2 in v0.1.0 and 3 in v0.2.0
        assert_eq!(defs_010["core-016"]["cost"], json!(2));
        assert_eq!(defs_020["core-016"]["cost"], json!(3));
    }

    #[tokio::test]
    async fn r388_serves_the_version_this_server_runs_from_the_catalog_it_loaded_whatever_it_is_called() {
        let catalog = catalog_api::catalog_from(test_app().await.catalog.defs.clone(), "core-1");
        let app = app_holding(catalog.clone()).await;
        let response = get(&app, "/api/catalog/core-1", None).await;
        assert_eq!(response.status, 200);
        let body = response.json();
        assert_eq!(body["version"], "core-1");
        assert_eq!(
            body["defs"],
            serde_json::to_value(&catalog.defs).expect("serializes")
        );
    }

    #[tokio::test]
    async fn r388_answers_an_unknown_or_malformed_version_with_404_and_reads_no_file_for_it() {
        let app = test_app().await;
        for version in ["v9.9.9", "patches", "..%2Fcatalog", "v0.2.0.json", "%00"] {
            let response = get(&app, &format!("/api/catalog/{version}"), None).await;
            assert_eq!(response.status, 404, "{version}");
        }
    }
}

// R164 — "Where L6's ban list lives"

/// A ban held as server state: the catalog data is untouched, only the handle answers differently.
fn with_ban(catalog: &Catalog, banned_id: &str) -> Catalog {
    Catalog {
        banned: [banned_id.to_string()].into_iter().collect(),
        ..catalog.clone()
    }
}

mod r164_where_l6_s_ban_list_lives_section_9_4_r105 {
    use super::*;

    #[tokio::test]
    async fn r164_reads_bannedness_through_the_catalog_handle_never_off_a_card_definition() {
        let app = test_app().await;
        let catalog = &app.catalog;
        let playable = legal(catalog, 3 * DECK);
        let victim = playable[0].clone();
        let owned = one_of_each(&playable);
        let loadout = decks(&[
            playable[..DECK].to_vec(),
            playable[DECK..2 * DECK].to_vec(),
            playable[2 * DECK..].to_vec(),
        ]);

        // PREMISE: the loadout is legal today, so the L6 below comes from the ban and nothing else.
        assert_eq!(
            validate_trio(loadout.clone(), catalog, owned.clone()),
            Vec::<Value>::new()
        );

        let banned = with_ban(catalog, &victim);
        let found = validate_trio(loadout, &banned, owned);

        // L6: "every card exists in the current catalog version and is not banned".
        assert!(rules(&found).contains(&"L6".to_string()));
        let l6 = found
            .iter()
            .find(|issue| issue["rule"] == json!("L6"))
            .expect("an L6");
        assert_eq!(l6["cardId"], json!(victim));
    }

    #[tokio::test]
    async fn r164_keeps_a_ban_out_of_the_catalog_data_so_r105_s_version_does_not_move() {
        let app = test_app().await;
        let victim = app.catalog.card_ids[0].clone();
        let banned = with_ban(&app.catalog, &victim);

        // The failure R164 exists to prevent: a flag on the card would mean a new R105 version, and
        // §9.4's stale-version rejection would invalidate every saved loadout in the game at once.
        assert_eq!(banned.version, app.catalog.version);
        assert_eq!(banned.card_ids, app.catalog.card_ids);
        let served = get(&app_holding(banned).await, "/api/catalog", None).await.json();
        assert_eq!(served["defs"], catalog_file());
        // A card definition carries no ban flag for anything to have been written to.
        let file = catalog_file();
        for card_id in sorted_keys(&file) {
            let flagged: Vec<String> = sorted_keys(&file[card_id.as_str()])
                .into_iter()
                .filter(|key| key.to_lowercase().contains("ban"))
                .collect();
            assert_eq!(flagged, Vec::<String>::new(), "{card_id}");
        }
    }

    #[tokio::test]
    async fn r164_never_hands_the_client_a_copy_of_the_list_the_served_bytes_do_not_change() {
        let app = test_app().await;
        let victim = app.catalog.card_ids[0].clone();

        // R163's route carries the catalog both sides ship; R164 keeps the ban list out of it, so the
        // client has no copy of a list it has no business being able to disagree with.
        let with = get(
            &app_holding(with_ban(&app.catalog, &victim)).await,
            "/api/catalog",
            None,
        )
        .await;
        let without = get(&app_holding(app.catalog.clone()).await, "/api/catalog", None).await;
        assert_eq!(with.text, without.text);
    }

    #[tokio::test]
    async fn r164_bans_nothing_in_section_8_at_launch_and_holds_the_hook_open_for_when_something_is() {
        let app = test_app().await;
        // "Nothing in §8 is banned at launch" — every card, not just a sample.
        let banned: Vec<&String> = app
            .catalog
            .card_ids
            .iter()
            .filter(|id| app.catalog.is_banned(id))
            .collect();
        assert!(banned.is_empty(), "{banned:?}");
        // The single hook, which reads the db agent's `cards` table once there is something to ban.
        assert!(!catalog_api::catalog_from(CardDefs::default(), "v0").is_banned("core-001"));
    }

    #[tokio::test]
    async fn r163_reports_the_deployed_commit_in_a_header_when_one_is_known_and_leaves_the_body_alone() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let mut deployed = test_env();
        // `env.rs` reads `DEPLOYED_COMMIT`, which the Worker hands the container, into the deployed
        // commit `app::build` hands the catalog route.
        deployed.insert("DEPLOYED_COMMIT".to_string(), commit.to_string());

        let known = get(&app_from(&deployed).await, "/api/catalog", None).await;
        let unknown = get(&test_app().await, "/api/catalog", None).await;

        // The live check after `wrangler deploy` compares this header with the commit it deployed.
        assert_eq!(DEPLOYED_COMMIT_HEADER, "x-deployed-commit");
        assert_eq!(
            known
                .headers
                .get(DEPLOYED_COMMIT_HEADER)
                .and_then(|value| value.to_str().ok()),
            Some(commit)
        );
        // No commit (a local server, any the Worker did not start): no header, rather than an empty one.
        assert!(unknown.headers.get(DEPLOYED_COMMIT_HEADER).is_none());
        // The header is not the body: the bytes stay the same for everybody.
        assert_eq!(known.text, unknown.text);
    }

    /// `bug_reports.rs`: whether the server can file a match its log does not reproduce, beside the
    /// commit, so the live check after a deploy shows it. A server with no token says `off`.
    #[tokio::test]
    async fn reports_whether_bug_reports_can_be_filed_in_a_header() {
        let answer = get(&test_app().await, "/api/catalog", None).await;
        assert_eq!(BUG_REPORTS_HEADER, "x-bug-reports");
        assert_eq!(
            answer
                .headers
                .get(BUG_REPORTS_HEADER)
                .and_then(|value| value.to_str().ok()),
            Some("off")
        );
    }
}
