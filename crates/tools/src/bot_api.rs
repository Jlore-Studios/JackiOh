//! `cargo jackioh bot-api openapi [--check]` (SPEC §9.14, The v1 surface; #7864, R7864000): writes
//! `apps/web/public/bot-api/v1/openapi.json`, the Bot API's v1 as OpenAPI 3.1, from the v1 snapshot the
//! server's tests write from its route table (`crates/server/tests/bot_api_v1.schema.json`: each route's
//! method, path, scope, query, body and answer, every socket frame and every named type) and the scopes
//! `jackioh_shared::bot_api::BotScope` names. `--check` writes nothing and fails when the committed file is
//! not what it would write, as CI's V20 step does for the generated types.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use jackioh_shared::bot_api::BotScope;
use serde_json::{Map, Value, json};

/// The snapshot the server's tests write, from the workspace root.
pub const SNAPSHOT: &str = "crates/server/tests/bot_api_v1.schema.json";
/// Where the document goes, from the workspace root; the web build serves `apps/web/public/` as is.
pub const OPENAPI: &str = "apps/web/public/bot-api/v1/openapi.json";

#[derive(Parser)]
pub struct Args {
    #[command(subcommand)]
    command: Sub,
}

#[derive(Subcommand)]
enum Sub {
    /// Write openapi.json from the v1 snapshot; `--check` only compares.
    Openapi {
        #[arg(long)]
        check: bool,
    },
}

/// What each scope lets a token do, for the document's security scheme.
fn scope_words(scope: BotScope) -> &'static str {
    match scope {
        BotScope::AccountRead => {
            "Read the account: its collection, wallet, quests, decks, trios, standing, ratings and queues."
        }
        BotScope::DecksWrite => "Save a deck or a trio, under the same deck rules as a person's.",
        BotScope::EconomyWrite => "Open a pack or replace a quest; each spend needs an Idempotency-Key.",
        BotScope::PlayRanked => "The ranked queue and its Conquest series.",
        BotScope::PlayArena => "The qualifier and the Bot Arena.",
        BotScope::PlayCasual => "The unranked queue against players who opted in, and friends' challenges.",
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Points every `#/definitions/` reference at the document's components.
fn rehome(value: &Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, field)| match (key.as_str(), field) {
                    ("$ref", Value::String(target)) => (
                        key.clone(),
                        Value::String(target.replace("#/definitions/", "#/components/schemas/")),
                    ),
                    _ => (key.clone(), rehome(field)),
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(rehome).collect()),
        other => other.clone(),
    }
}

/// `/api/bot/v1/decks/:id` as OpenAPI spells it, and its path parameters.
fn path_of(path: &str) -> (String, Vec<String>) {
    let mut params = Vec::new();
    let spelled = path
        .split('/')
        .map(|segment| match segment.strip_prefix(':') {
            Some(name) => {
                params.push(name.to_string());
                format!("{{{name}}}")
            }
            None => segment.to_string(),
        })
        .collect::<Vec<_>>()
        .join("/");
    (spelled, params)
}

fn refusal(description: &str) -> Value {
    json!({ "description": description, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Refusal" } } } })
}

/// The document for `snapshot`.
pub fn openapi(snapshot: &Value) -> Result<Value> {
    let version = snapshot["version"]
        .as_str()
        .context("the snapshot names its version")?;
    let mut paths = Map::new();
    for route in snapshot["routes"]
        .as_array()
        .context("the snapshot lists its routes")?
    {
        let method = route["method"]
            .as_str()
            .context("a route's method")?
            .to_ascii_lowercase();
        let (path, path_params) = path_of(route["path"].as_str().context("a route's path")?);
        let mut parameters: Vec<Value> = path_params
            .iter()
            .map(|name| json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } }))
            .collect();
        for (name, schema) in route["query"].as_object().into_iter().flatten() {
            parameters
                .push(json!({ "name": name, "in": "query", "required": false, "schema": rehome(schema) }));
        }
        let scope = route["scope"].as_str();
        let mut operation = Map::new();
        operation.insert(
            "operationId".into(),
            json!(format!("{method} {}", route["path"].as_str().unwrap_or_default())),
        );
        if !parameters.is_empty() {
            operation.insert("parameters".into(), Value::Array(parameters));
        }
        match scope {
            Some(scope) => {
                operation.insert("security".into(), json!([{ "bot": [scope] }]));
                operation.insert("x-jackioh-scope".into(), json!(scope));
            }
            None => {
                operation.insert("security".into(), json!([]));
            }
        }
        if !route["request"].is_null() {
            operation.insert(
                "requestBody".into(),
                json!({ "required": true, "content": { "application/json": { "schema": rehome(&route["request"]) } } }),
            );
        }
        let mut responses = Map::new();
        responses.insert(
            "200".into(),
            json!({ "description": "OK", "content": { "application/json": { "schema": rehome(&route["response"]) } } }),
        );
        responses.insert("400".into(), refusal("A body or query the route cannot read."));
        if scope.is_some() {
            responses.insert(
                "401".into(),
                refusal("No live token: revoked, expired, unknown, or the Bot API is off."),
            );
            responses.insert(
                "403".into(),
                refusal("The token lacks the route's scope, or its standing or the entry bar refuses it."),
            );
        }
        responses.insert(
            "429".into(),
            refusal("Past a request budget: wait `error.details.retryAfterMs` (also `Retry-After`)."),
        );
        operation.insert("responses".into(), Value::Object(responses));
        let entry = paths.entry(path).or_insert_with(|| json!({}));
        entry[method.as_str()] = Value::Object(operation);
    }
    let mut schemas: Map<String, Value> = snapshot["definitions"]
        .as_object()
        .context("the snapshot holds its definitions")?
        .iter()
        .map(|(name, schema)| (name.clone(), rehome(schema)))
        .collect();
    schemas.insert(
        "Refusal".into(),
        json!({
            "type": "object",
            "properties": {
                "error": {
                    "type": "object",
                    "properties": {
                        "code": { "type": "string" },
                        "message": { "type": "string" },
                        "details": { "type": "object", "properties": { "retryAfterMs": { "type": "number" } } },
                    },
                    "required": ["code", "message"],
                },
            },
            "required": ["error"],
        }),
    );
    let scopes: Map<String, Value> = BotScope::ALL
        .iter()
        .map(|scope| (scope.as_str().to_string(), json!(scope_words(*scope))))
        .collect();
    Ok(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "JackiOh Bot API",
            "version": version,
            "description": "A program of your own acting for your account (SPEC §9.14). Written by `cargo jackioh bot-api openapi` \
                            from the server's v1 snapshot; within v1 a change only adds. The match socket and its frames are \
                            under `x-jackioh-socket`.",
        },
        "servers": [{ "url": "/" }],
        "paths": paths,
        "components": {
            "schemas": schemas,
            "securitySchemes": {
                "bot": {
                    "type": "apiKey",
                    "in": "header",
                    "name": "Authorization",
                    "description": "`Bot <token>`, a token its person minted. Each route names the one scope it needs.",
                    "x-jackioh-scopes": scopes,
                },
            },
        },
        "x-jackioh-socket": {
            "socket": snapshot["socket"].clone(),
            "frames": rehome(&snapshot["frames"]),
        },
    }))
}

/// The document's bytes, as the file holds them.
pub fn written(snapshot: &Value) -> Result<String> {
    Ok(format!(
        "{}\n",
        serde_json::to_string_pretty(&openapi(snapshot)?)?
    ))
}

fn read_snapshot() -> Result<Value> {
    let file = root().join(SNAPSHOT);
    let text = fs::read_to_string(&file).with_context(|| format!("read {}", file.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", file.display()))
}

pub fn run(args: Args) -> Result<()> {
    let Sub::Openapi { check } = args.command;
    let text = written(&read_snapshot()?)?;
    let file = root().join(OPENAPI);
    if check {
        let committed = fs::read_to_string(&file).unwrap_or_default();
        if committed != text {
            bail!("{OPENAPI} is stale: run `cargo jackioh bot-api openapi` and commit it");
        }
        println!("{OPENAPI} is current");
        return Ok(());
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&file, text)?;
    println!("wrote {OPENAPI}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r7864000_the_committed_openapi_json_is_what_the_snapshot_writes() {
        let text = written(&read_snapshot().expect("the snapshot")).expect("the document");
        let committed = fs::read_to_string(root().join(OPENAPI)).unwrap_or_default();
        assert!(
            committed == text,
            "{OPENAPI} is stale: run `cargo jackioh bot-api openapi` and commit it"
        );
    }

    #[test]
    fn r7864000_every_route_lands_under_its_path_with_its_scope_and_no_definition_is_left_behind() {
        let snapshot = read_snapshot().expect("the snapshot");
        let doc = openapi(&snapshot).expect("the document");
        for route in snapshot["routes"].as_array().expect("routes") {
            let (path, _) = path_of(route["path"].as_str().expect("a path"));
            let method = route["method"].as_str().expect("a method").to_ascii_lowercase();
            let operation = &doc["paths"][&path][&method];
            assert!(operation.is_object(), "{method} {path}");
            assert_eq!(
                operation["x-jackioh-scope"].as_str(),
                route["scope"].as_str(),
                "{method} {path}"
            );
        }
        let text = serde_json::to_string(&doc).expect("json");
        assert!(!text.contains("#/definitions/"), "every reference is rehomed");
        assert_eq!(
            path_of("/api/bot/v1/series/:id/pick"),
            ("/api/bot/v1/series/{id}/pick".to_string(), vec!["id".to_string()])
        );
    }
}
