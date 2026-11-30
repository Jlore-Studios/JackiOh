//! Catalog loader. Copies the card catalog into `public.cards`, stamping every row with the catalog
//! version. `jackioh-server seed-catalog`, and the second step of `jackioh-server release`.
//!
//! SPEC §9.4: "catalog is static, versioned, shipped with the client". The client renders card text from
//! its own bundled copy; this table exists so `collection.card_id` and `loadout_deck_cards.card_id` have
//! something to reference and so the server can run L6 ("every card exists in the current catalog version
//! and is not banned") in SQL. Nothing here is a source of truth for card rules.
//!
//! With no argument it seeds the catalog compiled into this binary (`jackioh_cards::catalog_json()`) at the
//! version compiled in with it (`jackioh_cards::catalog_version()`, the newest entry of
//! crates/cards/patches/patches.json). A `CATALOG_VERSION` in the environment that names another version is
//! reported and ignored, as the server ignores it. With a path, it seeds that file instead (a fixture
//! catalog), at `CATALOG_VERSION`, which is then required.
//!
//! R1310000: it writes the starter cards where R111's activation grant reads them, so the list has one
//! source. The stamp grants no account anything (R1310001; R481, R1300001).
//! Surface contract: docs/v0.3.0/SURFACE.md §11.3.
//!
//! R5435000: every tag is checked against the engine's `Tag::ALL` before the connection opens;
//! `public.cards` keeps no tag check of its own.

use anyhow::{Result, anyhow};
use indexmap::IndexMap;
use jackioh_engine::{SetName, Tag, set_ships};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Connection;
use sqlx::postgres::PgConnection;

use crate::env::quoted;

const COMPILED_CATALOG: &str = "crates/cards/catalog.json";

/// The subset of BUILD M4-T1's per-card schema that `public.cards` stores.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub id: String,
    pub index: String,
    pub name: String,
    pub set: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub tags: Vec<String>,
    pub rarity: String,
    pub token: bool,
    pub cost: Value,
}

fn is_entry(value: &Value) -> bool {
    let Some(row) = value.as_object() else {
        return false;
    };
    let text = |key: &str| row.get(key).is_some_and(Value::is_string);
    text("id")
        && text("index")
        && text("name")
        && text("set")
        && text("type")
        && row
            .get("tags")
            .and_then(Value::as_array)
            .is_some_and(|tags| tags.iter().all(Value::is_string))
        && text("rarity")
        && row.get("token").is_some_and(Value::is_boolean)
        && row.contains_key("cost")
}

/// R1420: whether a row's set ships. A row whose `set` names no set the engine knows is left to the
/// schema checks, so it is kept here.
fn ships(row: &Value) -> bool {
    match row.get("set").cloned().map(serde_json::from_value::<SetName>) {
        Some(Ok(set)) => set_ships(set),
        _ => true,
    }
}

fn entry_of(value: &Value) -> CatalogEntry {
    let text = |key: &str| value[key].as_str().unwrap_or_default().to_string();
    CatalogEntry {
        id: text("id"),
        index: text("index"),
        name: text("name"),
        set: text("set"),
        type_: text("type"),
        tags: value["tags"]
            .as_array()
            .map(|tags| {
                tags.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        rarity: text("rarity"),
        token: value["token"].as_bool().unwrap_or(false),
        cost: value["cost"].clone(),
    }
}

/// The three shapes a catalog file may arrive in, reduced to a list of entries. `None` means none of them.
/// The third, the one that matters, is a **record keyed by card id**, as `CardDefs` is and
/// `src/api/catalog.rs` parses it. `text` is the file's text again: a record is re-read into an `IndexMap`
/// so its entries keep the file's order (serde_json's own map sorts its keys).
fn catalog_rows(parsed: &Value, text: &str, path: &str) -> Result<Option<Vec<Value>>> {
    if let Some(rows) = parsed.as_array() {
        return Ok(Some(rows.clone()));
    }
    let Some(object) = parsed.as_object() else {
        return Ok(None);
    };

    if let Some(wrapped) = object.get("cards").and_then(Value::as_array) {
        return Ok(Some(wrapped.clone()));
    }

    let entries: IndexMap<String, Value> = serde_json::from_str(text)?;
    if entries.is_empty() {
        return Ok(None);
    }

    // The key and the entry's own `id` must agree. `seed_catalog` inserts `card.id`, so a record
    // that disagrees with itself would seed a row under an id nothing else in the catalog uses,
    // and `collection.card_id`'s foreign key would point at the wrong card rather than fail.
    for (key, value) in &entries {
        if let Some(id) = value.get("id").and_then(Value::as_str)
            && id != key
        {
            return Err(anyhow!(
                "{path}: entry keyed {} carries id {}",
                quoted(key),
                quoted(id)
            ));
        }
    }
    Ok(Some(entries.into_values().collect()))
}

pub async fn read_catalog(path: &str) -> Result<Vec<CatalogEntry>> {
    let text = tokio::fs::read_to_string(path).await.map_err(|_| {
        anyhow!(
            "cannot read {path}. With no argument the catalog compiled into this binary \
             ({COMPILED_CATALOG}) is seeded; pass an explicit path as the first argument only to seed \
             a fixture catalog instead."
        )
    })?;
    parse_catalog(&text, path)
}

/// `read_catalog` after the read: the text of a catalog, named `path` in every refusal. The
/// compiled-in catalog goes through here too, so the seeder holds it to the same schema as a file.
pub fn parse_catalog(text: &str, path: &str) -> Result<Vec<CatalogEntry>> {
    let parsed: Value = serde_json::from_str(text)?;
    let Some(rows) = catalog_rows(&parsed, text, path)? else {
        return Err(anyhow!(
            "{path}: expected an array of cards, a {{ \"cards\": [...] }} wrapper, or an object keyed \
             by card id"
        ));
    };

    let mut entries = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        if !is_entry(row) {
            return Err(anyhow!("{path}: entry {i} does not match the M4-T1 card schema"));
        }
        // R1420: a card of a set that has not shipped is not seeded, so no account is granted it
        // (0016's grant trigger) until the patch that ships its set.
        if !ships(row) {
            continue;
        }
        entries.push(entry_of(row));
    }
    Ok(entries)
}

/// R5435000: every tag of every entry is one the engine names (`Tag::ALL`), checked before
/// anything connects, so a refused catalog writes nothing. The table keeps no tag list.
pub fn check_tags(entries: &[CatalogEntry]) -> Result<()> {
    for entry in entries {
        for tag in &entry.tags {
            if !Tag::ALL.iter().any(|known| known.as_str() == tag.as_str()) {
                return Err(anyhow!(
                    "card {} carries the tag {}, which the engine does not name \
                     (jackioh_engine::Tag::ALL); nothing was written",
                    quoted(&entry.id),
                    quoted(tag)
                ));
            }
        }
    }
    Ok(())
}

pub async fn seed_catalog(
    connection_string: &str,
    catalog_version: &str,
    entries: &[CatalogEntry],
) -> Result<usize> {
    check_tags(entries)?;
    let mut client = PgConnection::connect(connection_string).await?;
    let written = write_catalog(&mut client, catalog_version, entries).await;
    let closed = client.close().await;
    let written = written?;
    closed?;
    Ok(written)
}

async fn write_catalog(
    client: &mut PgConnection,
    catalog_version: &str,
    entries: &[CatalogEntry],
) -> Result<usize> {
    // One transaction: either the whole catalog version is present or none of it is, so a queue or
    // save request can never see half a catalog (§9.4, "stale catalog version is rejected"). An
    // error drops `tx` uncommitted, which rolls it back.
    let mut tx = client.begin().await?;
    // One statement for every card, and a row already as the catalog has it is not rewritten, so a wake
    // with nothing new writes no card (#2926). A duplicate id keeps its last entry, as the one-row-at-a-time
    // loop it replaced did: one statement cannot touch a row twice. A JSON `null` cost reads as SQL NULL
    // in a recordset, so it is put back to the jsonb `null` the loop stored.
    let latest: IndexMap<&str, &CatalogEntry> = entries.iter().map(|card| (card.id.as_str(), card)).collect();
    sqlx::query(
        r#"insert into public.cards
           (id, card_index, name, set_id, type, tags, rarity, token, cost, catalog_version)
         select c.id, c."index", c.name, c."set", c."type", c.tags, c.rarity, c.token,
                coalesce(c.cost, 'null'::jsonb), $2::text
           from jsonb_to_recordset($1::jsonb)
             as c(id text, "index" text, name text, "set" text, "type" text, tags text[],
                  rarity text, token boolean, cost jsonb)
         on conflict (id) do update set
           card_index = excluded.card_index,
           name = excluded.name,
           set_id = excluded.set_id,
           type = excluded.type,
           tags = excluded.tags,
           rarity = excluded.rarity,
           token = excluded.token,
           cost = excluded.cost,
           catalog_version = excluded.catalog_version
         where (cards.card_index, cards.name, cards.set_id, cards.type, cards.tags, cards.rarity,
                cards.token, cards.cost, cards.catalog_version)
           is distinct from
               (excluded.card_index, excluded.name, excluded.set_id, excluded.type, excluded.tags,
                excluded.rarity, excluded.token, excluded.cost, excluded.catalog_version)"#,
    )
    .bind(serde_json::to_string(&latest.values().collect::<Vec<_>>())?)
    .bind(catalog_version)
    .execute(&mut *tx)
    .await?;
    // SPEC §14.2: the cosmetics registry (`cosmetics.json`, R1295000) beside the catalog, in
    // migration 0045's `public.cosmetics`, so an owned cosmetic has a real foreign key. Upserted and
    // never deleted, as a card is. `chase` keeps its default: nothing reads the column, and the
    // registry's mark is its rarity's (R1333000).
    let cosmetics = crate::cosmetics::shipped().map_err(|error| anyhow!("cosmetics.json: {error}"))?;
    sqlx::query(
        r#"insert into public.cosmetics (id, kind, name, rarity, is_default)
         select c.id, c.kind, c.name, c.rarity, c."default"
           from jsonb_to_recordset($1::jsonb)
             as c(id text, kind text, name text, rarity text, "default" boolean)
         on conflict (id) do update set
           kind = excluded.kind,
           name = excluded.name,
           rarity = excluded.rarity,
           is_default = excluded.is_default"#,
    )
    .bind(serde_json::to_string(&cosmetics)?)
    .execute(&mut *tx)
    .await?;
    // R1310000: the starter cards a new account's activation grant reads (migration 0050).
    sqlx::query(
        "insert into app.settings (key, value) values ('starter_cards', $1::jsonb)
       on conflict (key) do update set value = excluded.value, updated_at = now()",
    )
    .bind(serde_json::to_string(crate::config::STARTER_CARDS)?)
    .execute(&mut *tx)
    .await?;
    // The version the server and the client compare against (`app.assert_catalog_version`).
    sqlx::query(
        "insert into app.settings (key, value) values ('catalog_version', $1::jsonb)
       on conflict (key) do update set value = excluded.value, updated_at = now()",
    )
    .bind(serde_json::to_string(catalog_version)?)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(entries.len())
}

pub async fn run(args: Vec<String>) -> Result<()> {
    let connection_string = super::database_url()?;
    let configured = std::env::var("CATALOG_VERSION").unwrap_or_default();

    let (catalog_version, entries) = match args.first() {
        None => {
            let compiled = jackioh_cards::catalog_version();
            if !configured.is_empty() && configured != compiled {
                eprintln!("{}", crate::env::stale_catalog_version_warning(&configured));
            }
            (
                compiled.to_string(),
                parse_catalog(jackioh_cards::catalog_json(), COMPILED_CATALOG)?,
            )
        }
        Some(path) => {
            if configured.is_empty() {
                return Err(anyhow!(
                    "CATALOG_VERSION is not set (see docs/architecture.md, env-var contract)."
                ));
            }
            (configured, read_catalog(path).await?)
        }
    };

    let count = seed_catalog(&connection_string, &catalog_version, &entries).await?;
    println!("seed-catalog: wrote {count} cards at catalog version {catalog_version}");
    Ok(())
}
