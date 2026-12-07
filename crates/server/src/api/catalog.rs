//! The card catalog the server checks loadouts and queue requests against (SPEC §9.4), compiled in
//! from `crates/cards/catalog.json` so a deploy cannot ship a server and a catalog that disagree.

use std::sync::Arc;

use axum::body::Body;
use axum::response::Response;
use jackioh_engine::validator::CatalogSnapshot;
use jackioh_engine::{CardDef, CardDefs, made_by_a_rule, set_ships};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req};
use crate::app::App;
use crate::bug_reports::BUG_REPORTS_HEADER;
use crate::config::CATALOG_SNAPSHOT_MAX_AGE_SECONDS;

/// The patch list in the order made (R388, B4.2).
pub(crate) const PATCHES_JSON: &str = include_str!("../../../cards/patches/patches.json");

const CATALOG_SOURCE: &str = "crates/cards/catalog.json";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "the card catalog could not be read from {location}: {cause}. It is the 100 cards plus 9 tokens of SPEC §8; the server will not invent them."
)]
pub struct CatalogUnavailableError {
    pub location: String,
    pub cause: String,
}

impl CatalogUnavailableError {
    pub fn new(location: &str, cause: impl std::fmt::Display) -> CatalogUnavailableError {
        CatalogUnavailableError {
            location: location.to_string(),
            cause: cause.to_string(),
        }
    }
}

/// The catalog and the deploy's git commit (SURFACE §11.2).
#[derive(Clone, Debug, PartialEq)]
pub struct Catalog {
    /// What the client must match at save and queue (§9.4).
    pub version: String,
    pub defs: CardDefs,
    pub card_ids: Vec<String>,
    /// `env.deployed_commit`, sent as `x-deployed-commit`.
    pub commit: Option<String>,
    /// R164: the ban list, server state. Empty at launch.
    pub banned: Vec<String>,
    pub defs_json: String,
}

impl Catalog {
    /// The catalog as the shared validator reads it (§9.4).
    pub fn snapshot(&self) -> CatalogSnapshot {
        CatalogSnapshot {
            version: self.version.clone(),
            cards: self.defs.clone(),
            banned: Some(self.banned.clone()),
        }
    }

    pub fn is_token(&self, card_id: &str) -> bool {
        match self.defs.get(card_id) {
            None => false,
            Some(def) => def.is_token(),
        }
    }

    /// R1857001, R5497000: whether only a rule makes the card (Glitch, the Dormant Starship).
    pub fn is_rule_made(&self, card_id: &str) -> bool {
        match self.defs.get(card_id) {
            None => false,
            Some(def) => made_by_a_rule(def),
        }
    }

    // §9.4 L6, R164: bans are server state, not catalog data (nothing in §8 is banned at launch): a card
    // flag would make a ban a new R105 version, and the stale-version rejection would void every saved
    // loadout.
    pub fn is_banned(&self, card_id: &str) -> bool {
        self.banned.iter().any(|banned| banned == card_id)
    }

    pub fn defs_json(&self) -> &str {
        &self.defs_json
    }
}

fn is_card_def(value: &Value) -> bool {
    let Some(def) = value.as_object() else {
        return false;
    };
    def.get("id").is_some_and(Value::is_string)
        && def.get("name").is_some_and(Value::is_string)
        && def.get("tags").is_some_and(Value::is_array)
        && def.get("base").is_some_and(Value::is_object)
}

/// The version when none is configured (R105), for tests and tooling (`app.rs` always passes
/// `CATALOG_VERSION`). Its `c1-` prefix cannot collide with a configured one.
pub fn version_of(json: &str) -> String {
    let digest = Sha256::digest(json.as_bytes());
    let hex = crate::api::crypto::hex(&digest);
    format!("c1-{}", &hex[..12])
}

/// `Catalog` over a `defId -> CardDef` map.
pub fn catalog_from(defs: CardDefs, version: &str) -> Catalog {
    let card_ids = defs.keys().cloned().collect();
    // `CardDef`'s serde shape is the catalog's, field order and absences included.
    let defs_json =
        serde_json::to_string(&defs).unwrap_or_else(|error| panic!("CardDefs serialize: {error}"));
    Catalog {
        version: version.to_string(),
        defs,
        card_ids,
        commit: None,
        banned: Vec::new(),
        defs_json,
    }
}

/// Catalog text in place of the compiled-in one (tests pass a broken one).
#[derive(Clone, Debug, Default)]
pub struct LoadCatalogOptions {
    pub version: Option<String>,
    pub json: Option<String>,
}

/// The catalog, refused loudly when it is not one.
pub async fn load_catalog(options: LoadCatalogOptions) -> Result<Catalog, CatalogUnavailableError> {
    let json = options
        .json
        .unwrap_or_else(|| jackioh_cards::catalog_json().to_string());

    // An ordered map first, so a bad entry is named and the catalog's order survives.
    let parsed: Value =
        serde_json::from_str(&json).map_err(|cause| CatalogUnavailableError::new(CATALOG_SOURCE, cause))?;
    if !parsed.is_object() {
        return Err(CatalogUnavailableError::new(
            CATALOG_SOURCE,
            "expected a defId -> CardDef object",
        ));
    }
    let entries: indexmap::IndexMap<String, Value> =
        serde_json::from_str(&json).map_err(|cause| CatalogUnavailableError::new(CATALOG_SOURCE, cause))?;
    if entries.is_empty() {
        return Err(CatalogUnavailableError::new(
            CATALOG_SOURCE,
            "the catalog is empty",
        ));
    }
    let mut defs = CardDefs::new();
    for (key, value) in entries {
        if !is_card_def(&value) {
            return Err(CatalogUnavailableError::new(
                CATALOG_SOURCE,
                format!("\"{key}\" is not a CardDef"),
            ));
        }
        let def: CardDef = serde_json::from_value(value).map_err(|_| {
            CatalogUnavailableError::new(CATALOG_SOURCE, format!("\"{key}\" is not a CardDef"))
        })?;
        // R1420: an unshipped set's card is unknown to the server until `SHIPPED_SETS` lists it.
        if !set_ships(def.set) {
            continue;
        }
        defs.insert(key, def);
    }

    let version = options.version.unwrap_or_else(|| version_of(&json));
    Ok(catalog_from(defs, &version))
}

// The patch (R376, R388)

fn patch_list() -> Result<Value, String> {
    serde_json::from_str(PATCHES_JSON)
        .map_err(|cause| format!("the patch list could not be read from patches.json: {cause}"))
}

/// Every patch version in `patches.json`, in release order.
pub async fn load_patch_versions() -> Vec<String> {
    let Ok(Value::Array(list)) = patch_list() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| entry.get("version").and_then(Value::as_str))
        .filter(|version| !version.is_empty())
        .map(str::to_string)
        .collect()
}

// Routes

/// The header `GET /api/catalog` sends the deployed commit in, when known.
pub const DEPLOYED_COMMIT_HEADER: &str = "x-deployed-commit";

/// `GET /api/catalog`, unauthenticated: the whole catalog and R105's version (R163, §9.4).
/// CLAUDE.md rule 13: it stays for the e2e runs and the deploy workflows (promote-production.yml,
/// deploy-staging.yml), whose check after `wrangler deploy` polls it for the deployed commit. The
/// commit goes in a header so the body is the same bytes for everybody (R163).
pub async fn get_catalog(app: &Arc<App>, _req: Req) -> ApiResult {
    let catalog = &app.catalog;
    let version = serde_json::to_string(&catalog.version).unwrap_or_else(|_| "\"\"".to_string());
    let body = format!("{{\"version\":{version},\"defs\":{}}}", catalog.defs_json());
    let mut builder = Response::builder()
        .status(200)
        .header("content-type", "application/json; charset=utf-8")
        .header("cache-control", "no-store")
        .header(BUG_REPORTS_HEADER, app.bug_reports.readiness().as_str());
    if let Some(commit) = &catalog.commit {
        builder = builder.header(DEPLOYED_COMMIT_HEADER, commit.as_str());
    }
    Ok(builder
        .body(Body::from(body))
        .unwrap_or_else(|error| panic!("a catalog response: {error}")))
}

/// `GET /api/catalog/:version` (SPEC §9.4, R388, B4.2), public: patch `version`'s `{ version, defs }`
/// from `jackioh_cards::snapshot_defs_at` (without the extra entries a replay's catalog adds, R5575000),
/// cached `CATALOG_SNAPSHOT_MAX_AGE_SECONDS` (R4691002), or `app.catalog` (`no-store`) when it matches.
/// Any other version is 404, reading no file it names.
pub async fn get_catalog_version(app: &Arc<App>, req: Req) -> ApiResult {
    let version = req.params.get("version").map(String::as_str).unwrap_or_default();
    if let Some(defs) = jackioh_cards::snapshot_defs_at(version) {
        let version_json = serde_json::to_string(version).unwrap_or_else(|_| "\"\"".to_string());
        let defs_json =
            serde_json::to_string(&defs).unwrap_or_else(|error| panic!("CardDefs serialize: {error}"));
        let body = format!("{{\"version\":{version_json},\"defs\":{defs_json}}}");
        // R4691002: the same bytes for everybody, so browser and edge caches keep it.
        let response = Response::builder()
            .status(200)
            .header("content-type", "application/json; charset=utf-8")
            .header(
                "cache-control",
                format!("public, max-age={CATALOG_SNAPSHOT_MAX_AGE_SECONDS}"),
            )
            .body(Body::from(body))
            .unwrap_or_else(|error| panic!("a catalog response: {error}"));
        return Ok(response);
    }
    if !version.is_empty() && version == app.catalog.version {
        let version_json = serde_json::to_string(&app.catalog.version).unwrap_or_else(|_| "\"\"".to_string());
        let body = format!(
            "{{\"version\":{version_json},\"defs\":{}}}",
            app.catalog.defs_json()
        );
        let response = Response::builder()
            .status(200)
            .header("content-type", "application/json; charset=utf-8")
            .header("cache-control", "no-store")
            .body(Body::from(body))
            .unwrap_or_else(|error| panic!("a catalog response: {error}"));
        return Ok(response);
    }
    Err(ApiError::new(
        ApiErrorCode::NotFound,
        format!("No card patch has the catalog version \"{version}\"."),
    ))
}
