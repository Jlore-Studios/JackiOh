//! SPEC §11 R162: CORS contract for REST surface (SURFACE §11.3, §9.1).

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{HeaderMap, Request, header};
use indexmap::IndexMap;
use tower::ServiceExt;

use jackioh_server::api::cors::{CorsOptions, VITE_DEV_ORIGINS, is_origin_allowed, same_origin, with_cors};
use jackioh_server::app::{ROUTES, browser_origins};
use jackioh_server::env::{Env, load_env};

fn test_env(public_origins: &str, e2e: bool) -> Env {
    let mut source: IndexMap<String, String> = IndexMap::new();
    for (name, value) in [
        ("SUPABASE_URL", "https://project.supabase.test"),
        ("SUPABASE_SECRET_KEY", "secret"),
        ("DATABASE_URL", "postgres://localhost/jackioh"),
        ("SUPABASE_JWKS_URL", "https://project.supabase.test/auth/v1/.well-known/jwks.json"),
        ("CODE_PEPPER", "pepper-pepper-pepper-pepper-pepper-pepper"),
        ("PORT", "8787"),
        ("PUBLIC_ORIGINS", public_origins),
        ("NODE_ENV", "test"),
        ("E2E", if e2e { "1" } else { "0" }),
    ] {
        source.insert(name.to_string(), value.to_string());
    }
    source.insert("CATALOG_VERSION".to_string(), jackioh_cards::catalog_version().to_string());
    match load_env(&source) {
        Ok(env) => env,
        Err(problems) => panic!("the test environment loads: {problems}"),
    }
}

const APP: &str = "http://localhost:5173";
const OTHER: &str = "https://play.jackioh.test";
const ALLOWED: [&str; 2] = [APP, OTHER];

const STRANGER: &str = "https://evil.example";

const PATH: &str = "/api/queue/population";
const BODY: &str = r#"{"population":3}"#;

struct Reply {
    status: u16,
    headers: HeaderMap,
    text: String,
}

impl Reply {
    fn header(&self, name: &str) -> Option<String> {
        self.headers.get(name).and_then(|value| value.to_str().ok()).map(str::to_string)
    }
}

#[derive(Default)]
struct Init<'a> {
    origin: Option<&'a str>,
    method: Option<&'a str>,
    preflight: bool,
}

struct Wrapped {
    calls: Arc<AtomicUsize>,
    service: axum::Router,
}

impl Wrapped {
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    async fn send(&self, init: Init<'_>) -> Reply {
        let method = if init.preflight { "OPTIONS" } else { init.method.unwrap_or("GET") };
        let mut builder = Request::builder().method(method).uri(PATH);
        if let Some(origin) = init.origin {
            builder = builder.header("origin", origin);
        }
        if init.preflight {
            builder = builder.header("access-control-request-method", "POST");
        }
        let request = builder.body(Body::empty()).expect("a well-formed request");
        let response = self.service.clone().oneshot(request).await.expect("the router always answers");
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.expect("the body reads");
        Reply { status, headers, text: String::from_utf8(bytes.to_vec()).expect("the body is UTF-8") }
    }
}

/// `with_cors` around a handler that records every entry and answers the same 200, so any difference below
/// comes from the CORS layer.
fn wrapped(origins: &[&str]) -> Wrapped {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let handler = axum::Router::new().fallback(move || {
        let seen = seen.clone();
        async move {
            seen.fetch_add(1, Ordering::SeqCst);
            ([(header::CONTENT_TYPE, "application/json")], BODY)
        }
    });
    let options =
        Arc::new(CorsOptions { origins: origins.iter().map(|origin| origin.to_string()).collect() });
    let service = axum::Router::new().fallback(move |request: axum::extract::Request| {
        let (options, handler) = (options.clone(), handler.clone());
        async move {
            with_cors(&options, request, |request| async move {
                handler.oneshot(request).await.unwrap_or_else(|never| match never {})
            })
            .await
        }
    });
    Wrapped { calls, service }
}

/// (advertised but unused, used but not advertised); both empty when they agree.
fn method_drift<'a>(
    advertised: &str,
    route_methods: impl IntoIterator<Item = &'a str>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let advertised: BTreeSet<String> =
        advertised.split(',').map(|method| method.trim().to_string()).collect();
    let expected: BTreeSet<String> =
        route_methods.into_iter().chain(["OPTIONS"]).map(str::to_string).collect();
    (advertised.difference(&expected).cloned().collect(), expected.difference(&advertised).cloned().collect())
}

const WEB_API_TS: &str = include_str!("../../../../apps/web/src/net/api.ts");

fn web_send_headers(source: &str) -> BTreeSet<String> {
    let after_send = source.split_once("async function send<").map_or(source, |(_, rest)| rest);
    let body = after_send.split_once("const controller").map_or(after_send, |(head, _)| head);
    let mut names = BTreeSet::new();
    for line in body.lines() {
        if let Some((_, rest)) = line.split_once("headers.") {
            let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            if !name.is_empty() {
                names.insert(name.to_ascii_lowercase());
            }
        }
        for (marker, quote) in [("headers[\"", '"'), ("headers['", '\'')] {
            if let Some((_, rest)) = line.split_once(marker) {
                let name: String = rest.chars().take_while(|c| *c != quote).collect();
                if !name.is_empty() {
                    names.insert(name.to_ascii_lowercase());
                }
            }
        }
    }
    names
}

fn header_drift(advertised: &str, web: &BTreeSet<String>) -> (BTreeSet<String>, BTreeSet<String>) {
    let advertised: BTreeSet<String> = advertised
        .split(',')
        .map(|header| header.trim().to_ascii_lowercase())
        .filter(|header| !header.is_empty())
        .collect();
    (advertised.difference(web).cloned().collect(), web.difference(&advertised).cloned().collect())
}

// R162

mod r162_the_cors_contract_for_the_rest_surface_section_9_1_section_9_2_section_9_8 {
    use super::*;

    #[tokio::test]
    async fn r162_echoes_the_one_origin_that_asked_never_star_and_never_allows_credentials() {
        let layer = wrapped(&ALLOWED);

        let first = layer.send(Init { origin: Some(APP), ..Init::default() }).await;
        let second = layer.send(Init { origin: Some(OTHER), ..Init::default() }).await;

        assert_eq!(layer.calls(), 2);
        assert_eq!(first.status, 200);
        assert_eq!(first.text, BODY);

        // Echoed *as itself*: each request gets its own origin back, not the first in the list.
        assert_eq!(first.header("access-control-allow-origin").as_deref(), Some(APP));
        assert_eq!(second.header("access-control-allow-origin").as_deref(), Some(OTHER));
        for response in [&first, &second] {
            assert_ne!(response.header("access-control-allow-origin").as_deref(), Some("*"));
            assert_eq!(response.header("access-control-allow-credentials"), None);
            // The answer depends on the request's origin: a shared cache must key on it.
            assert_eq!(response.header("vary").as_deref(), Some("Origin"));
        }
    }

    #[tokio::test]
    async fn r162_answers_an_allowed_preflight_itself_with_the_same_echo_and_no_credentials() {
        let layer = wrapped(&ALLOWED);

        let preflight = layer.send(Init { origin: Some(APP), preflight: true, ..Init::default() }).await;

        // The preflight never reaches the router, which knows no OPTIONS route and would 404 it.
        assert_eq!(layer.calls(), 0);
        assert_eq!(preflight.status, 204);
        assert_eq!(preflight.header("access-control-allow-origin").as_deref(), Some(APP));
        assert_ne!(preflight.header("access-control-allow-origin").as_deref(), Some("*"));
        assert_eq!(preflight.header("access-control-allow-credentials"), None);
        assert_eq!(preflight.header("vary").as_deref(), Some("Origin"));
        // The methods the router allows and the three headers `apps/web/src/net/api.ts` sends, a
        // spend's `Idempotency-Key` among them (R2124000).
        assert!(preflight.header("access-control-allow-methods").unwrap_or_default().contains("POST"));
        assert_eq!(
            preflight.header("access-control-allow-headers").as_deref(),
            Some("authorization, content-type, idempotency-key")
        );
    }

    #[tokio::test]
    async fn preflight_methods_are_the_routers_methods_plus_options() {
        let layer = wrapped(&ALLOWED);

        let preflight = layer.send(Init { origin: Some(APP), preflight: true, ..Init::default() }).await;
        let advertised = preflight.header("access-control-allow-methods").expect("a preflight lists methods");

        let (extra, missing) = method_drift(&advertised, ROUTES.iter().map(|(method, ..)| *method));
        assert!(extra.is_empty(), "advertised but no route uses them: {extra:?}");
        assert!(missing.is_empty(), "a route uses them but the preflight omits them: {missing:?}");
    }

    #[test]
    fn preflight_methods_check_fails_when_a_route_adds_patch() {
        let routes = ROUTES.iter().map(|(method, ..)| *method).chain(["PATCH"]);

        let (extra, missing) = method_drift("GET, POST, PUT, DELETE, OPTIONS", routes);

        assert!(extra.is_empty());
        assert_eq!(missing, BTreeSet::from(["PATCH".to_string()]));
    }

    #[test]
    fn preflight_methods_check_fails_when_a_route_method_is_removed() {
        let routes = ROUTES.iter().map(|(method, ..)| *method).filter(|method| *method != "DELETE");

        let (extra, missing) = method_drift("GET, POST, PUT, DELETE, OPTIONS", routes);

        assert_eq!(extra, BTreeSet::from(["DELETE".to_string()]));
        assert!(missing.is_empty());
    }

    #[tokio::test]
    async fn preflight_headers_are_the_web_sends_plus_nothing() {
        let layer = wrapped(&ALLOWED);

        let preflight = layer.send(Init { origin: Some(APP), preflight: true, ..Init::default() }).await;
        let advertised = preflight.header("access-control-allow-headers").expect("a preflight lists headers");

        let web = web_send_headers(WEB_API_TS);
        assert_eq!(
            web,
            BTreeSet::from([
                "authorization".to_string(),
                "content-type".to_string(),
                "idempotency-key".to_string()
            ]),
            "the parser reads the three headers send() sets"
        );

        let (extra, missing) = header_drift(&advertised, &web);
        assert!(extra.is_empty(), "advertised but the web never sends: {extra:?}");
        assert!(missing.is_empty(), "the web sends them but the preflight omits them: {missing:?}");
    }

    #[test]
    fn preflight_headers_check_fails_when_a_web_header_is_added() {
        let mut web = web_send_headers(WEB_API_TS);
        web.insert("x-trace".to_string());

        let (extra, missing) = header_drift("authorization, content-type, idempotency-key", &web);

        assert!(extra.is_empty());
        assert_eq!(missing, BTreeSet::from(["x-trace".to_string()]));
    }

    #[test]
    fn preflight_headers_check_fails_when_a_web_header_is_removed() {
        let mut web = web_send_headers(WEB_API_TS);
        assert!(web.remove("idempotency-key"));

        let (extra, missing) = header_drift("authorization, content-type, idempotency-key", &web);

        assert_eq!(extra, BTreeSet::from(["idempotency-key".to_string()]));
        assert!(missing.is_empty());
    }

    #[tokio::test]
    async fn r162_gives_an_unlisted_origin_the_ordinary_response_with_no_cors_headers_not_a_403() {
        let layer = wrapped(&ALLOWED);

        // PREMISE FIRST: without it the assertions below would pass against a layer that never ran.
        let allowed = layer.send(Init { origin: Some(APP), ..Init::default() }).await;
        assert_eq!(allowed.status, 200);
        assert_eq!(allowed.header("access-control-allow-origin").as_deref(), Some(APP));

        let unlisted = layer.send(Init { origin: Some(STRANGER), ..Init::default() }).await;

        assert_eq!(layer.calls(), 2);
        assert_eq!(unlisted.status, 200);
        assert_ne!(unlisted.status, 403);
        assert_eq!(unlisted.text, BODY);
        assert_eq!(unlisted.header("content-type").as_deref(), Some("application/json"));
        assert_eq!(unlisted.header("access-control-allow-origin"), None);
        assert_eq!(unlisted.header("access-control-allow-credentials"), None);
    }

    #[tokio::test]
    async fn r162_refuses_an_unlisted_preflight_by_silence_rather_than_by_a_status() {
        let layer = wrapped(&ALLOWED);

        let allowed = layer.send(Init { origin: Some(APP), preflight: true, ..Init::default() }).await;
        assert_eq!(allowed.header("access-control-allow-origin").as_deref(), Some(APP));

        let unlisted = layer.send(Init { origin: Some(STRANGER), preflight: true, ..Init::default() }).await;

        assert_eq!(unlisted.status, 204);
        assert_ne!(unlisted.status, 403);
        assert_eq!(unlisted.header("access-control-allow-origin"), None);
        assert_eq!(unlisted.header("access-control-allow-methods"), None);
        assert_eq!(layer.calls(), 0);
    }

    #[tokio::test]
    async fn r162_leaves_a_caller_with_no_origin_at_all_completely_alone_section_9_1_not_a_browser() {
        let layer = wrapped(&ALLOWED);

        let decorated = layer.send(Init { origin: Some(APP), ..Init::default() }).await;
        assert_eq!(decorated.header("access-control-allow-origin").as_deref(), Some(APP));

        let curl = layer.send(Init::default()).await;

        assert_eq!(layer.calls(), 2);
        assert_eq!(curl.status, 200);
        assert_eq!(curl.text, BODY);
        assert_eq!(curl.header("access-control-allow-origin"), None);
        // `cy.request` and the e2e `wsPlayer` task are not subject to CORS, so the server's own rules
        // must be the only thing that ever refuses them.
        assert_eq!(curl.header("access-control-allow-credentials"), None);
    }

    #[test]
    fn r162_reads_one_list_for_both_doors_so_cors_and_the_websocket_origin_check_cannot_diverge() {
        // `app.rs` builds the list once for `with_cors` and the WebSocket upgrade's origin check.
        let origins = browser_origins(&test_env(OTHER, true));
        assert!(origins.iter().any(|origin| origin == OTHER));
        for dev in VITE_DEV_ORIGINS {
            assert!(origins.iter().any(|origin| origin == dev), "{dev}");
        }

        assert!(is_origin_allowed(&origins, Some(OTHER)));
        assert!(is_origin_allowed(&origins, Some(APP)));
        assert!(!is_origin_allowed(&origins, Some(STRANGER)));
        assert!(!is_origin_allowed(&origins, None));

        // A hand-written PUBLIC_ORIGINS may carry a trailing slash; a browser never sends one.
        assert!(is_origin_allowed(&[format!("{OTHER}/")], Some(OTHER)));
    }

    #[tokio::test]
    async fn origin_normalization_has_one_home_and_both_doors_agree() {
        let spellings =
            [APP, "http://localhost:5173/", "  http://localhost:5173//  ", "HTTP://Localhost:5173/"];
        let stripped = [
            "http://localhost:5173",
            "http://localhost:5173",
            "http://localhost:5173",
            "HTTP://Localhost:5173",
        ];

        for (a, a_stripped) in spellings.iter().zip(stripped) {
            assert!(is_origin_allowed(&[a.to_string()], Some(APP)), "{a:?} as a listed entry");
            assert!(is_origin_allowed(&[APP.to_string()], Some(a)), "{a:?} as the request's origin");
            assert!(!is_origin_allowed(&[a.to_string()], Some(STRANGER)), "{a:?} vs a stranger");
            assert!(
                !is_origin_allowed(&[a.to_string()], Some("http://localhost:5174")),
                "{a:?} vs another port"
            );
            for b in spellings {
                assert!(same_origin(a, b), "{a:?} vs {b:?}");
            }
            assert!(!same_origin(a, STRANGER), "{a:?} vs a stranger");

            let layer = wrapped(&[a]);
            let reply = layer.send(Init { origin: Some(APP), ..Init::default() }).await;
            assert_eq!(reply.header("access-control-allow-origin").as_deref(), Some(APP), "{a:?} listed");

            let layer = wrapped(&[APP]);
            let reply = layer.send(Init { origin: Some(a), ..Init::default() }).await;
            assert_eq!(
                reply.header("access-control-allow-origin").as_deref(),
                Some(a_stripped),
                "{a:?} requested"
            );
        }
    }

    // R162: every response layer touches carries Vary: Origin.
    #[tokio::test]
    async fn r162_carries_vary_origin_on_every_response_the_layer_touches_refusals_included() {
        let layer = wrapped(&ALLOWED);

        let allowed = layer.send(Init { origin: Some(APP), ..Init::default() }).await;
        assert_eq!(allowed.header("vary").as_deref(), Some("Origin"));

        let refused = layer.send(Init { origin: Some(STRANGER), preflight: true, ..Init::default() }).await;
        assert_eq!(refused.status, 204);
        assert_eq!(refused.header("access-control-allow-origin"), None);
        assert_eq!(refused.header("vary").as_deref(), Some("Origin"));

        let unlisted = layer.send(Init { origin: Some(STRANGER), ..Init::default() }).await;
        assert_eq!(unlisted.status, 200);
        assert_eq!(unlisted.text, BODY);
        assert_eq!(unlisted.header("access-control-allow-origin"), None);
        assert_eq!(unlisted.header("vary").as_deref(), Some("Origin"));

        let anonymous = layer.send(Init::default()).await;
        assert_eq!(anonymous.status, 200);
        assert_eq!(anonymous.header("vary").as_deref(), Some("Origin"));
    }

    #[tokio::test]
    async fn r7858006_bot_paths_carry_no_cors_headers() {
        let layer = wrapped(&ALLOWED);
        for (method, path, preflight) in [
            ("GET", "/api/bot/v1/me", false),
            ("OPTIONS", "/api/bot/v1/packs/open", true),
            ("GET", "/api/account/bots", false),
        ] {
            let mut builder = Request::builder().method(method).uri(path).header("origin", APP);
            if preflight {
                builder = builder.header("access-control-request-method", "POST");
            }
            let request = builder.body(Body::empty()).expect("a well-formed request");
            let response = layer.service.clone().oneshot(request).await.expect("the router always answers");
            let echoed = response.headers().get("access-control-allow-origin").is_some();
            let bot = path.starts_with("/api/bot/");
            assert_eq!(echoed, !bot, "{method} {path}");
            assert_eq!(response.headers().get("vary").is_some(), !bot, "{method} {path}");
        }
        // The preflight reached the router, which answers it as it would any unknown method.
        assert_eq!(layer.calls(), 3);
    }
}
