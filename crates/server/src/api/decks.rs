//! Saved decks and trios (SPEC §9.4, R250–R256), and what a queue ticket or a room is made with (R253,
//! R257, R264). Both are drafts (R250, R252): a save checks structure only, D1–D5 for a deck (portrait
//! owned, R641, R1827000; cosmetics from the registry and owned, R1297000, R1833000) and T1–T3 for a
//! trio; legality (L1–L6) is judged at queue (R253). Every refusal passes `jackioh_engine::validator`'s
//! issues through as `details`, so the deck builder and the server say the same words (§9.4).
//!
//! Ids are minted by the client, so `PUT` is an idempotent upsert a dropped connection can retry (R256);
//! the store decides create-or-update, the cap and ownership in one locked statement. R257's legacy queue
//! body (no `mode`) is refused (SURFACE §11.3). R2100000: every save keeps a version of its name and
//! cards; a restore saves one as a new version, so the one it replaced stays, and keeps the deck's own
//! portrait and cosmetic picks.

use std::sync::Arc;

use axum::http::StatusCode;
use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::{Map, Value, json};

use jackioh_engine::config::JLARDS_COMPLEXITY_DEFAULT;
use jackioh_engine::jlards::levels::find_rules;
use jackioh_engine::validator;
use jackioh_engine::wire::emotes::{is_portrait_id, portrait_or_default};
use jackioh_engine::{Format, FormatPick, LeanPick, SHIPPED_SETS, SetName};

use crate::api::collection::{caller_profile, owned_in};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, log_info, now_ms, ok_of, optional_str, str,
    string_list, to_json,
};
use crate::app::App;
use crate::config::{
    DECK_NAME_MAX_LENGTH, DECK_SYNC_ITEMS_MAX, DECK_VERSION_DEBOUNCE_MS, DECK_VERSIONS_KEPT,
    DRAFT_ISSUES_REPORTED_MAX, MAX_SAVED_DECKS, MAX_SAVED_TRIOS, READY_DECKS,
};
use crate::cosmetics::{self, CosmeticKind};
use crate::db::store::{
    DeckVersion, FrozenDeck, FrozenTrio, QueueMode, SavedDeck, SavedTrio, TrioSlots, TrioUpsertOutcome, Tx,
    UpsertOutcome,
};
use crate::loadout::{DeckSlots, DeckSlotsExt};
use crate::seats::{Seat, Taken};

/// R256: a client-minted UUID, checked before any store call (Postgres would 500) and lower-cased as Postgres prints it.
fn saved_id_of(raw: Option<&Value>) -> Option<String> {
    let text = raw?.as_str()?;
    if crate::auth::is_uuid(text) {
        Some(text.to_ascii_lowercase())
    } else {
        None
    }
}

pub(crate) fn path_id_of(raw: Option<&String>, what: &str) -> Result<String, ApiError> {
    match raw.filter(|text| crate::auth::is_uuid(text)) {
        Some(text) => Ok(text.to_ascii_lowercase()),
        None => Err(bad_request(format!("that is not a {what} id"))),
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeckView {
    pub id: String,
    pub name: String,
    pub cards: Vec<String>,
    pub portrait: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_cosmetic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_cosmetic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_back_cosmetic: Option<String>,
    pub catalog_version: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrioView {
    pub id: String,
    pub name: String,
    pub deck_ids: Vec<Option<String>>,
    pub created_at: i64,
    pub updated_at: i64,
}

pub(crate) fn deck_view(deck: &SavedDeck) -> DeckView {
    DeckView {
        id: deck.id.clone(),
        name: deck.name.clone(),
        cards: deck.cards.clone(),
        portrait: deck.portrait.clone(),
        table_cosmetic: deck.table_cosmetic.clone(),
        field_cosmetic: deck.field_cosmetic.clone(),
        card_back_cosmetic: deck.card_back_cosmetic.clone(),
        catalog_version: deck.catalog_version.clone(),
        created_at: deck.created_at,
        updated_at: deck.updated_at,
    }
}

/// R1297000: a deck's pick of `kind` under `key`, absent or `null` meaning none. An id the shipped
/// registry does not list under that kind is refused; the client still draws an unknown id as the
/// default, as a later build may drop one a deck holds.
fn deck_cosmetic(body: &Value, key: &str, kind: CosmeticKind) -> Result<Option<String>, ApiError> {
    let pick = optional_str(body, key)?;
    match pick {
        Some(id) if !cosmetics::is_id_of(kind, &id) => {
            Err(bad_request(format!("\"{key}\" is not a cosmetic id of its kind")))
        }
        pick => Ok(pick),
    }
}

const UNOWNED_PORTRAIT: &str = "\"portrait\" is a portrait this account does not own.";

fn slots_in(slots: &TrioSlots) -> Vec<Option<String>> {
    vec![slots.0.clone(), slots.1.clone(), slots.2.clone()]
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeckVersionView {
    pub id: String,
    pub name: String,
    pub cards: Vec<String>,
    pub saved_at: i64,
}

fn version_view(version: &DeckVersion) -> DeckVersionView {
    DeckVersionView {
        id: version.id.clone(),
        name: version.name.clone(),
        cards: version.cards.clone(),
        saved_at: version.saved_at,
    }
}

fn deck_version_of(deck_id: &str, profile_id: &str, name: &str, cards: &[String], at: i64) -> DeckVersion {
    DeckVersion {
        id: uuid::Uuid::new_v4().to_string(),
        deck_id: deck_id.to_string(),
        profile_id: profile_id.to_string(),
        name: name.to_string(),
        cards: cards.to_vec(),
        saved_at: at,
    }
}

pub(crate) fn trio_view(trio: &SavedTrio) -> TrioView {
    TrioView {
        id: trio.id.clone(),
        name: trio.name.clone(),
        deck_ids: slots_in(&trio.deck_ids),
        created_at: trio.created_at,
        updated_at: trio.updated_at,
    }
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeckLimits {
    pub decks: i64,
    pub trios: i64,
    pub name_length: i64,
}

pub const LIMITS: DeckLimits = DeckLimits {
    decks: MAX_SAVED_DECKS as i64,
    trios: MAX_SAVED_TRIOS as i64,
    name_length: DECK_NAME_MAX_LENGTH as i64,
};

/// Another profile's id is answered as if it did not exist (the store's `not_owner`), so an id reveals
/// nothing about anyone else's decks. A save refused by D1–D4 or T1–T3 gets the first issue's sentence
/// and at most `DRAFT_ISSUES_REPORTED_MAX` issues in `details`, so junk cannot buy a large answer.
fn draft_refused(message: &str, issues: &[Value]) -> ApiError {
    let reported: Vec<Value> = issues.iter().take(DRAFT_ISSUES_REPORTED_MAX).cloned().collect();
    ApiError::with_details(ApiErrorCode::BadRequest, message, Value::Array(reported))
}

fn not_found(what: &str) -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, format!("There is no such {what}."))
}

fn issues_json<T: Serialize>(issues: &T) -> Result<Vec<Value>, ApiError> {
    match to_json(issues)? {
        Value::Array(entries) => Ok(entries),
        _ => Err(ApiError::internal(
            "a validator check answered something other than a list of issues",
        )),
    }
}

fn first_message(issues: &[Value]) -> Option<String> {
    issues.first()?.get("message")?.as_str().map(str::to_string)
}

// ---- Body readers ----

fn name_of(body: &Value) -> Result<String, ApiError> {
    match body.get("name") {
        Some(Value::String(value)) => Ok(value.clone()),
        _ => Err(bad_request("\"name\" must be a string")),
    }
}

fn slots_of(body: &Value) -> Result<Vec<Option<String>>, ApiError> {
    let bad = || bad_request("\"deckIds\" must be a list of deck ids or null");
    let value = body.get("deckIds").and_then(Value::as_array).ok_or_else(bad)?;
    value
        .iter()
        .map(|entry| {
            if entry.is_null() {
                return Ok(None);
            }
            saved_id_of(Some(entry)).map(Some).ok_or_else(bad)
        })
        .collect()
}

/// §9.4: the catalog is "static, versioned, shipped with the client", and R253 checks the version a
/// client sends at save: a builder one release behind would save ids it cannot know are gone. Checked
/// before D3, which would call them undeckable. BUILD M6-T2: a stale `catalogVersion` gets "update
/// required".
fn assert_current_catalog(app: &App, catalog_version: &str) -> Result<(), ApiError> {
    if catalog_version != app.catalog.version {
        return Err(ApiError::with_details(
            ApiErrorCode::UpdateRequired,
            "update required",
            json!({ "expected": app.catalog.version, "received": catalog_version }),
        ));
    }
    Ok(())
}

/// R250 D3, R251, R5497000: a deckable card is one the current catalog has that is neither a Token nor
/// a card only a rule makes.
fn deckable_in(app: &App) -> impl Fn(&str) -> bool + '_ {
    let known: IndexSet<&str> = app.catalog.card_ids.iter().map(String::as_str).collect();
    move |card_id: &str| {
        known.contains(card_id) && !app.catalog.is_token(card_id) && !app.catalog.is_rule_made(card_id)
    }
}

fn deck_draft_issues(
    app: &App,
    name: &str,
    cards: &[String],
    portrait: Option<&str>,
    with_portrait: bool,
) -> Result<Vec<Value>, ApiError> {
    let is_deckable = deckable_in(app);
    let is_portrait = |id: &str| is_portrait_id(&Value::from(id));
    let issues = validator::check_deck_draft(&validator::DeckDraftInput {
        name: name.to_string(),
        cards: cards.to_vec(),
        is_deckable: &is_deckable,
        name_max_length: DECK_NAME_MAX_LENGTH,
        portrait: portrait.map(str::to_string),
        is_portrait: if with_portrait { Some(&is_portrait) } else { None },
    });
    issues_json(&issues)
}

fn trio_draft_issues(name: &str, deck_ids: &[Option<String>]) -> Result<Vec<Value>, ApiError> {
    let input: validator::TrioDraftInput = serde_json::from_value(
        json!({ "name": name, "deckIds": deck_ids, "nameMaxLength": DECK_NAME_MAX_LENGTH }),
    )?;
    issues_json(&validator::check_trio_draft(&input))
}

fn trio_slots_of(deck_ids: &[Option<String>]) -> Result<TrioSlots, ApiError> {
    match deck_ids {
        [first, second, third] => Ok((first.clone(), second.clone(), third.clone())),
        _ => Err(ApiError::internal(format!(
            "T2 passed a trio of {} slots",
            deck_ids.len()
        ))),
    }
}

// ---- A trio import (R340, R341) ----

#[derive(Clone, Debug, PartialEq, Eq)]
struct ImportedDeckInput {
    id: String,
    name: String,
    cards: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ImportedTrioInput {
    id: String,
    name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrioImportInput {
    catalog_version: String,
    trio: ImportedTrioInput,
    slots: Vec<Option<ImportedDeckInput>>,
}

const IMPORT_SHAPE: &str =
    "A trio import is { catalogVersion, trio: { id, name }, slots: [3 × ({ id, name, cards } or null)] }";

fn record_of(value: Option<&Value>) -> Option<&Map<String, Value>> {
    value?.as_object()
}

/// R341: the body, read without trusting any of it. Shapes are checked here; the draft rules judge the
/// contents.
fn import_of(body: &Value) -> Result<TrioImportInput, ApiError> {
    let catalog_version = str(body, "catalogVersion")?;
    let trio = record_of(body.get("trio"));
    let trio_id = trio.and_then(|trio| saved_id_of(trio.get("id")));
    let trio_name = trio.and_then(|trio| trio.get("name")).and_then(Value::as_str);
    let (Some(trio_id), Some(trio_name)) = (trio_id, trio_name) else {
        return Err(bad_request(IMPORT_SHAPE));
    };
    let raw_slots = match body.get("slots").and_then(Value::as_array) {
        Some(slots) if slots.len() == validator::TRIO_DECKS => slots,
        _ => return Err(bad_request(IMPORT_SHAPE)),
    };
    let slots = raw_slots
        .iter()
        .map(|raw| -> Result<Option<ImportedDeckInput>, ApiError> {
            if raw.is_null() {
                return Ok(None);
            }
            let deck = record_of(Some(raw));
            let id = deck.and_then(|deck| saved_id_of(deck.get("id")));
            let name = deck.and_then(|deck| deck.get("name")).and_then(Value::as_str);
            let (Some(id), Some(name)) = (id, name) else {
                return Err(bad_request(IMPORT_SHAPE));
            };
            Ok(Some(ImportedDeckInput {
                id,
                name: name.to_string(),
                cards: string_list(raw, "cards")?,
            }))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TrioImportInput {
        catalog_version,
        trio: ImportedTrioInput {
            id: trio_id,
            name: trio_name.to_string(),
        },
        slots,
    })
}

fn imported_deck_label(slot: usize, name: &str) -> String {
    format!("Deck {} (“{}”)", slot + 1, name)
}

/// R340: the room check, in the words the workshop shows. Ids the caller already owns are a retry of an
/// import that landed (R256): they take no new slot.
async fn assert_import_room(
    t: &mut Tx<'_>,
    profile_id: &str,
    deck_ids: &[String],
    trio_id: &str,
) -> Result<(), ApiError> {
    let decks = t.decks_list(profile_id).await?;
    let trios = t.trios_list(profile_id).await?;
    let held_decks: IndexSet<&str> = decks.iter().map(|deck| deck.id.as_str()).collect();
    let adding_decks = deck_ids
        .iter()
        .filter(|id| !held_decks.contains(id.as_str()))
        .count();
    let adding_trios = if trios.iter().any(|trio| trio.id == trio_id) {
        0
    } else {
        1
    };
    let input: validator::ImportRoomInput = serde_json::from_value(json!({
        "saved": { "decks": decks.len(), "trios": trios.len() },
        "limits": { "decks": MAX_SAVED_DECKS, "trios": MAX_SAVED_TRIOS },
        "adding": { "decks": adding_decks, "trios": adding_trios },
    }))?;
    let room = to_json(&validator::check_import_room(&input))?;
    if room.get("ok").and_then(Value::as_bool) == Some(true) {
        return Ok(());
    }
    let message = room.get("message").and_then(Value::as_str).unwrap_or_default();
    Err(ApiError::with_details(
        ApiErrorCode::Conflict,
        format!("{message} Nothing was imported."),
        json!({
            "decksShort": room.get("decksShort").cloned().unwrap_or(Value::Null),
            "triosShort": room.get("triosShort").cloned().unwrap_or(Value::Null),
            "limits": { "decks": MAX_SAVED_DECKS, "trios": MAX_SAVED_TRIOS },
        }),
    ))
}

fn import_outcome_refused(what: &str, outcome: &str) -> ApiError {
    if outcome == "not_owner" {
        return not_found(what);
    }
    ApiError::new(
        ApiErrorCode::Conflict,
        "Your decks changed while this import was on its way. Nothing was imported; try again.",
    )
}

fn upsert_outcome_name(outcome: &UpsertOutcome) -> &'static str {
    match outcome {
        UpsertOutcome::Created => "created",
        UpsertOutcome::Updated => "updated",
        UpsertOutcome::Limit => "limit",
        UpsertOutcome::NotOwner => "not_owner",
    }
}

fn trio_outcome_name(outcome: &TrioUpsertOutcome) -> &'static str {
    match outcome {
        TrioUpsertOutcome::Created => "created",
        TrioUpsertOutcome::Updated => "updated",
        TrioUpsertOutcome::Limit => "limit",
        TrioUpsertOutcome::NotOwner => "not_owner",
        TrioUpsertOutcome::UnknownDeck => "unknown_deck",
    }
}

// ---- Routes ----

// All nine routes are `AuthLevel::Active` rows of `app.rs`'s `ROUTES`, so a pending account gets 403
// (§9.4: "no collection, loadout, queue or match").

/// `GET /api/decks`. Oldest first, with the server's catalog version so a stale client finds out early.
pub async fn list_decks(app: &Arc<App>, req: Req) -> ApiResult {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct DecksBody {
        catalog_version: String,
        decks: Vec<DeckView>,
        trios: Vec<TrioView>,
        limits: DeckLimits,
    }
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let decks = tx.decks_list(&profile.id).await?;
    let trios = tx.trios_list(&profile.id).await?;
    tx.commit().await?;
    ok_of(&DecksBody {
        catalog_version: app.catalog.version.clone(),
        decks: decks.iter().map(deck_view).collect(),
        trios: trios.iter().map(trio_view).collect(),
        limits: LIMITS,
    })
}

/// `PUT /api/decks/:id`. R250, R256: create or replace one deck. D1–D5 only: a draft may be incomplete or
/// unowned, though its portrait (R1827000) and playmat, backdrop and card back (R1833000) must be owned.
pub async fn put_deck(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "deck")?;
    let deck = save_deck(app, &profile.id, &id, &req.body).await?;
    ok_of(&json!({ "deck": deck }))
}

pub(crate) async fn save_deck(
    app: &App,
    profile_id: &str,
    id: &str,
    body: &Value,
) -> Result<DeckView, ApiError> {
    let raw_name = name_of(body)?;
    let cards = string_list(body, "cards")?;
    let catalog_version = str(body, "catalogVersion")?;
    let portrait = optional_str(body, "portrait")?;
    let table_cosmetic = deck_cosmetic(body, "tableCosmetic", CosmeticKind::Table)?;
    let field_cosmetic = deck_cosmetic(body, "fieldCosmetic", CosmeticKind::Field)?;
    let card_back_cosmetic = deck_cosmetic(body, "cardBackCosmetic", CosmeticKind::CardBack)?;

    assert_current_catalog(app, &catalog_version)?;
    let name = validator::normalize_name(&raw_name);
    let issues = deck_draft_issues(app, &name, &cards, portrait.as_deref(), true)?;
    if let Some(first) = first_message(&issues) {
        return Err(draft_refused(&first, &issues));
    }

    let now = now_ms();
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let picks = [
        ("tableCosmetic", CosmeticKind::Table, &table_cosmetic),
        ("fieldCosmetic", CosmeticKind::Field, &field_cosmetic),
        ("cardBackCosmetic", CosmeticKind::CardBack, &card_back_cosmetic),
    ];
    if portrait.is_some() || picks.iter().any(|(_, _, pick)| pick.is_some()) {
        let owned = tx.economy_cosmetics_get(profile_id).await?;
        if let Some(picked) = portrait.as_deref()
            && !cosmetics::owns_portrait(portrait_or_default(Some(picked)), &owned.account)
        {
            let issues = issues_json(&[validator::DraftIssue {
                rule: validator::DraftRule::D5,
                message: UNOWNED_PORTRAIT.to_string(),
                card_id: None,
            }])?;
            return Err(draft_refused(UNOWNED_PORTRAIT, &issues));
        }
        // R1833000: so is an unowned playmat, backdrop or card back, by the check every write of a pick
        // makes, since a match shows it to the other seat (R1834001).
        for (key, kind, pick) in picks {
            if let Some(id) = pick
                && let Err(refusal) = cosmetics::check_pick(cosmetics::registry(), &owned, kind, id, None)
            {
                return Err(bad_request(refusal.message(key)));
            }
        }
    }
    let outcome = tx
        .decks_upsert(
            &SavedDeck {
                id: id.to_string(),
                profile_id: profile_id.to_string(),
                name: name.clone(),
                cards: cards.clone(),
                portrait: portrait.clone(),
                table_cosmetic: table_cosmetic.clone(),
                field_cosmetic: field_cosmetic.clone(),
                card_back_cosmetic: card_back_cosmetic.clone(),
                catalog_version: catalog_version.clone(),
                created_at: now,
                updated_at: now,
            },
            MAX_SAVED_DECKS as i64,
        )
        .await?;
    match outcome {
        UpsertOutcome::NotOwner => return Err(not_found("deck")),
        UpsertOutcome::Limit => {
            return Err(ApiError::with_details(
                ApiErrorCode::Conflict,
                format!("You can keep {MAX_SAVED_DECKS} decks at most; delete one to save another."),
                json!({ "limit": MAX_SAVED_DECKS }),
            ));
        }
        UpsertOutcome::Created | UpsertOutcome::Updated => {}
    }
    let kept = tx
        .deck_versions_keep(
            &deck_version_of(id, profile_id, &name, &cards, now),
            Some(DECK_VERSION_DEBOUNCE_MS),
            DECK_VERSIONS_KEPT as i64,
        )
        .await?;

    let saved = tx.decks_get(id).await?;
    tx.commit().await?;
    // Deleted between the write and the read by the player's other tab: say so plainly.
    let Some(saved) = saved.filter(|deck| deck.profile_id == profile_id) else {
        return Err(not_found("deck"));
    };
    log_info(
        "deck.saved",
        json!({
            "profileId": profile_id,
            "deckId": id,
            "outcome": upsert_outcome_name(&outcome),
            "cards": cards.len(),
            "version": kept.as_str(),
        }),
    );
    Ok(deck_view(&saved))
}

/// `DELETE /api/decks/:id`. Idempotent: `deleted: false` when this profile has no such deck. Every trio
/// slot that named it becomes empty in the same statement (R252).
pub async fn delete_deck(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "deck")?;
    let deleted = remove_deck(app, &profile.id, &id).await?;
    ok_of(&json!({ "deleted": deleted }))
}

async fn remove_deck(app: &App, profile_id: &str, id: &str) -> Result<bool, ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let deleted = tx.decks_remove(profile_id, id).await?;
    tx.commit().await?;
    if deleted {
        log_info("deck.deleted", json!({ "profileId": profile_id, "deckId": id }));
    }
    Ok(deleted)
}

/// `GET /api/decks/:id/versions`. R2100000: the deck's earlier versions, newest first; another profile's
/// deck reads as missing.
pub async fn list_deck_versions(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "deck")?;
    let mut tx = app.db.begin(None).await?;
    if own_deck(&mut tx, &profile.id, &id).await?.is_none() {
        return Err(not_found("deck"));
    }
    let versions = tx.deck_versions_list(&profile.id, &id).await?;
    tx.commit().await?;
    ok_of(&json!({ "versions": versions.iter().map(version_view).collect::<Vec<_>>() }))
}

/// `POST /api/decks/:id/versions/:versionId/restore`. R2100000: saves the version's name and cards as the
/// deck's, checked as a save is (catalog version, then D1–D5), kept as a new version that never replaces
/// the newest, so the restore can itself be undone.
pub async fn restore_deck_version(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "deck")?;
    let version_id = path_id_of(req.params.get("versionId"), "version")?;
    let catalog_version = str(&req.body, "catalogVersion")?;
    assert_current_catalog(app, &catalog_version)?;

    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let Some(deck) = own_deck(&mut tx, &profile.id, &id).await? else {
        return Err(not_found("deck"));
    };
    let versions = tx.deck_versions_list(&profile.id, &id).await?;
    let Some(version) = versions.into_iter().find(|version| version.id == version_id) else {
        return Err(not_found("version"));
    };
    let issues = deck_draft_issues(app, &version.name, &version.cards, deck.portrait.as_deref(), true)?;
    if let Some(first) = first_message(&issues) {
        return Err(draft_refused(&first, &issues));
    }
    let outcome = tx
        .decks_upsert(
            &SavedDeck {
                name: version.name.clone(),
                cards: version.cards.clone(),
                catalog_version,
                updated_at: now,
                ..deck
            },
            MAX_SAVED_DECKS as i64,
        )
        .await?;
    if outcome != UpsertOutcome::Updated {
        return Err(not_found("deck"));
    }
    let kept = tx
        .deck_versions_keep(
            &deck_version_of(&id, &profile.id, &version.name, &version.cards, now),
            None,
            DECK_VERSIONS_KEPT as i64,
        )
        .await?;
    let saved = tx.decks_get(&id).await?;
    let versions = tx.deck_versions_list(&profile.id, &id).await?;
    tx.commit().await?;
    let Some(saved) = saved.filter(|deck| deck.profile_id == profile.id) else {
        return Err(not_found("deck"));
    };
    log_info(
        "deck.restored",
        json!({ "profileId": profile.id, "deckId": id, "versionId": version_id, "version": kept.as_str() }),
    );
    ok_of(&json!({
        "deck": deck_view(&saved),
        "versions": versions.iter().map(version_view).collect::<Vec<_>>(),
    }))
}

/// `PUT /api/trios/:id`. R252, R256: create or replace one trio. T1–T3 only: its decks may be incomplete
/// or share cards, which R253 judges at queue. A slot naming a deck this profile has not saved yet is a
/// conflict the client resolves by saving that deck first (an offline draft syncing out of order).
pub async fn put_trio(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "trio")?;
    let trio = save_trio(app, &profile.id, &id, &req.body).await?;
    ok_of(&json!({ "trio": trio }))
}

pub(crate) async fn save_trio(
    app: &App,
    profile_id: &str,
    id: &str,
    body: &Value,
) -> Result<TrioView, ApiError> {
    let raw_name = name_of(body)?;
    let deck_ids = slots_of(body)?;

    let name = validator::normalize_name(&raw_name);
    let issues = trio_draft_issues(&name, &deck_ids)?;
    if let Some(first) = first_message(&issues) {
        return Err(draft_refused(&first, &issues));
    }
    let slots = trio_slots_of(&deck_ids)?;

    let now = now_ms();
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let outcome = tx
        .trios_upsert(
            &SavedTrio {
                id: id.to_string(),
                profile_id: profile_id.to_string(),
                name,
                deck_ids: slots,
                created_at: now,
                updated_at: now,
            },
            MAX_SAVED_TRIOS as i64,
        )
        .await?;
    match outcome {
        TrioUpsertOutcome::NotOwner => return Err(not_found("trio")),
        TrioUpsertOutcome::Limit => {
            return Err(ApiError::with_details(
                ApiErrorCode::Conflict,
                format!("You can keep {MAX_SAVED_TRIOS} trios at most; delete one to save another."),
                json!({ "limit": MAX_SAVED_TRIOS }),
            ));
        }
        TrioUpsertOutcome::UnknownDeck => {
            return Err(ApiError::with_details(
                ApiErrorCode::Conflict,
                "This trio names a deck that isn't saved yet; save the deck first.",
                json!({ "unknownDeck": true }),
            ));
        }
        TrioUpsertOutcome::Created | TrioUpsertOutcome::Updated => {}
    }

    let saved = tx.trios_get(id).await?;
    tx.commit().await?;
    let Some(saved) = saved.filter(|trio| trio.profile_id == profile_id) else {
        return Err(not_found("trio"));
    };
    log_info(
        "trio.saved",
        json!({ "profileId": profile_id, "trioId": id, "outcome": trio_outcome_name(&outcome) }),
    );
    Ok(trio_view(&saved))
}

/// `POST /api/trios/import`. R340, R341: a trio code's decks and the trio naming them, all or nothing.
/// The client decoded the code (R339) and minted every id; this checks it as any save would, then the
/// room under both caps (R340), in one transaction, so a retry with the same ids takes no new slot.
/// Unowned and shared cards are kept: both are judged at queue (R253).
pub async fn import_trio(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let input = import_of(&req.body)?;
    assert_current_catalog(app, &input.catalog_version)?;

    let mut decks: Vec<Option<ImportedDeckInput>> = Vec::with_capacity(input.slots.len());
    for (slot, deck) in input.slots.iter().enumerate() {
        let Some(deck) = deck else {
            decks.push(None);
            continue;
        };
        let name = validator::normalize_name(&deck.name);
        let issues = deck_draft_issues(app, &name, &deck.cards, None, false)?;
        if let Some(first) = first_message(&issues) {
            return Err(draft_refused(
                &format!("{}: {}", imported_deck_label(slot, &name), first),
                &issues,
            ));
        }
        decks.push(Some(ImportedDeckInput {
            id: deck.id.clone(),
            name,
            cards: deck.cards.clone(),
        }));
    }
    let deck_ids: Vec<Option<String>> = decks
        .iter()
        .map(|deck| deck.as_ref().map(|deck| deck.id.clone()))
        .collect();
    let trio_name = validator::normalize_name(&input.trio.name);
    let trio_issues = trio_draft_issues(&trio_name, &deck_ids)?;
    if let Some(first) = first_message(&trio_issues) {
        return Err(draft_refused(&first, &trio_issues));
    }
    let filled_ids: Vec<String> = deck_ids.iter().flatten().cloned().collect();
    let slots = trio_slots_of(&deck_ids)?;

    let now = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    assert_import_room(&mut tx, &profile.id, &filled_ids, &input.trio.id).await?;
    // Each deck one millisecond after the one before: the list is oldest first with ties broken on the
    // random id, so one instant for all three would not list them in slot order (R341).
    for (order, deck) in (0_i64..).zip(decks.iter().flatten()) {
        let at = now + order;
        let outcome = tx
            .decks_upsert(
                &SavedDeck {
                    id: deck.id.clone(),
                    profile_id: profile.id.clone(),
                    name: deck.name.clone(),
                    cards: deck.cards.clone(),
                    portrait: None,
                    table_cosmetic: None,
                    field_cosmetic: None,
                    card_back_cosmetic: None,
                    catalog_version: input.catalog_version.clone(),
                    created_at: at,
                    updated_at: at,
                },
                MAX_SAVED_DECKS as i64,
            )
            .await?;
        if !matches!(outcome, UpsertOutcome::Created | UpsertOutcome::Updated) {
            return Err(import_outcome_refused("deck", upsert_outcome_name(&outcome)));
        }
        tx.deck_versions_keep(
            &deck_version_of(&deck.id, &profile.id, &deck.name, &deck.cards, at),
            Some(DECK_VERSION_DEBOUNCE_MS),
            DECK_VERSIONS_KEPT as i64,
        )
        .await?;
    }
    let outcome = tx
        .trios_upsert(
            &SavedTrio {
                id: input.trio.id.clone(),
                profile_id: profile.id.clone(),
                name: trio_name,
                deck_ids: slots,
                created_at: now,
                updated_at: now,
            },
            MAX_SAVED_TRIOS as i64,
        )
        .await?;
    if !matches!(outcome, TrioUpsertOutcome::Created | TrioUpsertOutcome::Updated) {
        return Err(import_outcome_refused("trio", trio_outcome_name(&outcome)));
    }
    tx.commit().await?;

    let mut tx = app.db.begin(None).await?;
    // One read for the filled slots, walked in order, so a repeated id answers twice and the
    // first gone or foreign deck refuses, exactly as the per-slot loop did.
    let read = tx.decks_get_many(&filled_ids).await?;
    let mut saved_decks: Vec<DeckView> = Vec::with_capacity(filled_ids.len());
    for id in &filled_ids {
        match read
            .iter()
            .find(|deck| deck.id == *id && deck.profile_id == profile.id)
        {
            Some(saved) => saved_decks.push(deck_view(saved)),
            None => return Err(not_found("deck")),
        }
    }
    let saved_trio = tx.trios_get(&input.trio.id).await?;
    tx.commit().await?;
    let Some(saved_trio) = saved_trio.filter(|trio| trio.profile_id == profile.id) else {
        return Err(not_found("trio"));
    };
    log_info(
        "trio.imported",
        json!({ "profileId": profile.id, "trioId": input.trio.id, "decks": filled_ids.len() }),
    );
    ok_of(&json!({ "decks": saved_decks, "trio": trio_view(&saved_trio) }))
}

pub async fn delete_trio(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "trio")?;
    let deleted = remove_trio(app, &profile.id, &id).await?;
    ok_of(&json!({ "deleted": deleted }))
}

async fn remove_trio(app: &App, profile_id: &str, id: &str) -> Result<bool, ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let deleted = tx.trios_remove(profile_id, id).await?;
    tx.commit().await?;
    if deleted {
        log_info("trio.deleted", json!({ "profileId": profile_id, "trioId": id }));
    }
    Ok(deleted)
}

fn sync_list<'b>(body: &'b Value, key: &str) -> Result<&'b [Value], ApiError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(bad_request(format!("\"{key}\" must be an array"))),
    }
}

/// One item's answer in a sync: its route's own answer, or the error its route would answer. A server
/// fault fails the whole request: an item saved before it stays saved, and saving it again changes
/// nothing (R256).
fn sync_answer(id: &Value, outcome: Result<Value, ApiError>) -> Result<Value, ApiError> {
    let mut answer = match outcome {
        Ok(answer) => answer,
        Err(error)
            if StatusCode::from_u16(error.status()).map_or(true, |status| status.is_server_error()) =>
        {
            return Err(error);
        }
        Err(error) => {
            let mut body = error.body();
            body["status"] = json!(error.status());
            body
        }
    };
    answer["id"] = id.clone();
    Ok(answer)
}

fn sync_id_of(raw: Option<&Value>, what: &str) -> Result<String, ApiError> {
    path_id_of(raw.and_then(Value::as_str).map(str::to_string).as_ref(), what)
}

/// `POST /api/decks/sync`. R3212001: the deck builder's whole autosave pass in one request, `{ decks,
/// trios, deletedTrios, deletedDecks }`. They run in that order (a trio may name a deck saved just
/// before it), each as its own route runs it, in its own transaction, so each is as idempotent as its
/// `PUT` or `DELETE` (R256). A refused item refuses alone; the rest still save. The answer holds one
/// entry per item, in the request's order: `{ id, deck }`, `{ id, trio }`, `{ id, deleted }` or `{ id,
/// status, error }` for a refusal. More than `DECK_SYNC_ITEMS_MAX` items is 400, running none. No spend.
pub async fn sync_decks(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let decks = sync_list(&req.body, "decks")?;
    let trios = sync_list(&req.body, "trios")?;
    let deleted_trios = sync_list(&req.body, "deletedTrios")?;
    let deleted_decks = sync_list(&req.body, "deletedDecks")?;
    let items = decks.len() + trios.len() + deleted_trios.len() + deleted_decks.len();
    if items > DECK_SYNC_ITEMS_MAX {
        return Err(bad_request(format!(
            "A sync carries {DECK_SYNC_ITEMS_MAX} items at most, not {items}."
        )));
    }
    let mut saved_decks = Vec::with_capacity(decks.len());
    for item in decks {
        let outcome = match sync_id_of(item.get("id"), "deck") {
            Ok(id) => save_deck(app, &profile.id, &id, item)
                .await
                .map(|deck| json!({ "deck": deck })),
            Err(error) => Err(error),
        };
        saved_decks.push(sync_answer(item.get("id").unwrap_or(&Value::Null), outcome)?);
    }
    let mut saved_trios = Vec::with_capacity(trios.len());
    for item in trios {
        let outcome = match sync_id_of(item.get("id"), "trio") {
            Ok(id) => save_trio(app, &profile.id, &id, item)
                .await
                .map(|trio| json!({ "trio": trio })),
            Err(error) => Err(error),
        };
        saved_trios.push(sync_answer(item.get("id").unwrap_or(&Value::Null), outcome)?);
    }
    let mut removed_trios = Vec::with_capacity(deleted_trios.len());
    for item in deleted_trios {
        let outcome = match sync_id_of(Some(item), "trio") {
            Ok(id) => remove_trio(app, &profile.id, &id)
                .await
                .map(|deleted| json!({ "deleted": deleted })),
            Err(error) => Err(error),
        };
        removed_trios.push(sync_answer(item, outcome)?);
    }
    let mut removed_decks = Vec::with_capacity(deleted_decks.len());
    for item in deleted_decks {
        let outcome = match sync_id_of(Some(item), "deck") {
            Ok(id) => remove_deck(app, &profile.id, &id)
                .await
                .map(|deleted| json!({ "deleted": deleted })),
            Err(error) => Err(error),
        };
        removed_decks.push(sync_answer(item, outcome)?);
    }
    ok_of(&json!({
        "decks": saved_decks,
        "trios": saved_trios,
        "deletedTrios": removed_trios,
        "deletedDecks": removed_decks,
    }))
}

// ---- The queue-time half: what a ticket or a room is made with (R253, R257, R264) ----

/// What `POST /api/queue`, `POST /api/rooms` and `POST /api/rooms/:code/join` were asked for, parsed but
/// not yet looked up (R257).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ModeChoiceInput {
    Bo1 {
        deck_id: String,
    },
    Bo3 {
        trio_id: String,
    },
    Random {
        #[serde(rename = "leanSet", skip_serializing_if = "Option::is_none")]
        lean: Option<LeanPick>,
        /// R6370000: the format pick to be paired on; absent is `all`, so a choice stored before it reads
        /// as it did.
        #[serde(default, skip_serializing_if = "every_set")]
        format: FormatPick,
    },
    /// R10375000: no deck. R10807001: its complexity level alone, absent for the whole mode.
    Jlards {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        complexity: Option<u8>,
    },
}

/// R6370000: whether a pick is `all`, which a stored choice leaves out.
pub fn every_set(pick: &FormatPick) -> bool {
    *pick == FormatPick::All
}

impl ModeChoiceInput {
    pub(crate) fn mode(&self) -> QueueMode {
        match self {
            ModeChoiceInput::Bo1 { .. } => QueueMode::Bo1,
            ModeChoiceInput::Bo3 { .. } => QueueMode::Bo3,
            ModeChoiceInput::Random { .. } => QueueMode::Random,
            ModeChoiceInput::Jlards { .. } => QueueMode::Jlards,
        }
    }
}

/// What a ticket, a room or a lobby's pick (R3730001) freezes (§9.4: "Decks are frozen into the queue
/// ticket"); a daily invite stores it and reads it back when answered (§9.13).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum FrozenChoice {
    Bo1 {
        deck: FrozenDeck,
    },
    Bo3 {
        trio: Box<FrozenTrio>,
    },
    Random {
        #[serde(rename = "leanSet", skip_serializing_if = "Option::is_none")]
        lean: Option<LeanPick>,
        /// R6370000: as `ModeChoiceInput::Random`'s.
        #[serde(default, skip_serializing_if = "every_set")]
        format: FormatPick,
    },
    /// R10807001: as `ModeChoiceInput::Jlards`'s.
    Jlards {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        complexity: Option<u8>,
    },
}

/// R6370000: a body's `format`, the All Random format pick: `"all"` (also absent or `null`, so an older
/// client plays as before), `"random"` or a format's id; anything else is a 400.
pub fn format_of(body: &Value) -> Result<FormatPick, ApiError> {
    format_at(body, "format")
}

/// R6370000: `format_of` under `key` (a private lobby's `cardFormat`, as its `format` is the lobby's kind).
pub fn format_at(body: &Value, key: &str) -> Result<FormatPick, ApiError> {
    let refusal = || {
        bad_request(format!(
            "\"{key}\" must be \"all\", \"random\" or a format ({})",
            Format::ALL
                .iter()
                .map(|format| format.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    };
    match body.get(key) {
        None | Some(Value::Null) => Ok(FormatPick::All),
        Some(Value::String(text)) => {
            serde_json::from_value(Value::String(text.clone())).map_err(|_| refusal())
        }
        Some(_) => Err(refusal()),
    }
}

/// R6370000: Best of 1 and Conquest play the decks the players bring, so a `format` on their body, even
/// `"all"`, is a 400.
fn no_format(body: &Value, mode: &str) -> Result<(), ApiError> {
    match body.get("format") {
        None | Some(Value::Null) => Ok(()),
        Some(_) => Err(bad_request(format!(
            "\"format\" is All Random's; {mode} plays the decks you bring"
        ))),
    }
}

fn has_complexity(body: &Value) -> bool {
    body.get("complexity").is_some_and(|value| !value.is_null())
}

fn no_complexity() -> ApiError {
    bad_request("\"complexity\" is Jlore Jlards' alone")
}

/// R10807001: a body's `complexity`, Jlore Jlards' level: `None` for the whole mode, whether the body says 4 or
/// nothing, as an older client does. Any value but a level is a 400.
pub fn complexity_of(body: &Value) -> Result<Option<u8>, ApiError> {
    if !has_complexity(body) {
        return Ok(None);
    }
    let level = body["complexity"]
        .as_u64()
        .and_then(|level| u8::try_from(level).ok())
        .and_then(find_rules)
        .ok_or_else(|| {
            bad_request(format!(
                "\"complexity\" must be a whole number from 1 to {JLARDS_COMPLEXITY_DEFAULT}"
            ))
        })?;
    Ok((level.complexity != JLARDS_COMPLEXITY_DEFAULT).then_some(level.complexity))
}

/// R10807001: a `complexity` on a body that plays another mode is a 400. While the mode is closed it is not read,
/// so no answer names the mode (R10375003).
pub fn refuse_complexity(app: &App, body: &Value) -> Result<(), ApiError> {
    if crate::jlards::is_open(app) && has_complexity(body) {
        return Err(no_complexity());
    }
    Ok(())
}

/// R6370000: the format a resolved pick deals in, `None` for every shipped set (`all`, R380).
pub fn format_played(pick: Option<FormatPick>) -> Option<Format> {
    match pick {
        Some(FormatPick::Format(format)) => Some(format),
        Some(FormatPick::All | FormatPick::Random) | None => None,
    }
}

/// R924000: a body's `leanSet`, the "More cards from" pick for the player's own dealt deck: `"newest"` or
/// a set that ships (R1420); absent or `null` is no lean, anything else a 400. Newest is the server's to
/// resolve when it deals (R1371). An older client's R1372 `leanNewest` still reads (`true` is newest); a
/// body with both is read by `leanSet`.
pub fn lean_of(body: &Value) -> Result<Option<LeanPick>, ApiError> {
    match body.get("leanSet") {
        None | Some(Value::Null) => {}
        Some(Value::String(text)) => {
            return LeanPick::parse(text).map(Some).ok_or_else(|| {
                bad_request(format!(
                    "\"leanSet\" must be \"newest\" or a set that ships ({}), got {text:?}",
                    SHIPPED_SETS.map(SetName::as_str).join(", ")
                ))
            });
        }
        Some(_) => {
            return Err(bad_request(
                "\"leanSet\" must be \"newest\" or the name of a set that ships",
            ));
        }
    }
    match body.get("leanNewest") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(lean)) => Ok(lean.then_some(LeanPick::Newest)),
        Some(_) => Err(bad_request("\"leanNewest\" must be true or false")),
    }
}

/// R257: `{ mode: "bo1", deckId } | { mode: "bo3", trioId } | { mode: "random", leanSet?, format? }`. Only
/// the fields the mode needs are read; a malformed one is a 400, and so is a body with no `mode` (R257's
/// legacy `deckIndex` form too). R6370000: a `format` on Best of 1 or Conquest is a 400 too. R10375003:
/// `{ mode: "jlards", complexity? }` (R10807001) while Jlore Jlards is open, else a mode the server does not know.
pub fn read_mode_choice(app: &App, body: &Value) -> Result<ModeChoiceInput, ApiError> {
    mode_choice_of(body, crate::jlards::is_open(app))
}

/// [`read_mode_choice`], told whether Jlore Jlards is open.
pub fn mode_choice_of(body: &Value, jlards_open: bool) -> Result<ModeChoiceInput, ApiError> {
    let mode = body.get("mode").and_then(Value::as_str);
    match mode {
        Some("jlards") if jlards_open => Ok(ModeChoiceInput::Jlards {
            complexity: complexity_of(body)?,
        }),
        _ if jlards_open && has_complexity(body) => Err(no_complexity()),
        Some("random") => Ok(ModeChoiceInput::Random {
            lean: lean_of(body)?,
            format: format_of(body)?,
        }),
        Some("bo3") => match no_format(body, "Conquest").map(|()| saved_id_of(body.get("trioId")))? {
            Some(trio_id) => Ok(ModeChoiceInput::Bo3 { trio_id }),
            None => Err(bad_request(
                "Conquest needs \"trioId\", the id of one of your trios",
            )),
        },
        Some("bo1") => {
            no_format(body, "Best of 1")?;
            let raw_deck_id = body.get("deckId").filter(|value| !value.is_null());
            let Some(raw_deck_id) = raw_deck_id else {
                return Err(bad_request(
                    "Best of 1 needs \"deckId\", the id of one of your decks",
                ));
            };
            match saved_id_of(Some(raw_deck_id)) {
                Some(deck_id) => Ok(ModeChoiceInput::Bo1 { deck_id }),
                None => Err(bad_request("\"deckId\" must be the id of one of your decks")),
            }
        }
        _ => Err(crate::jlards::unknown_mode(jlards_open)),
    }
}

/// R165, R253: every refusal the player fixes in the deck builder is a `loadout_invalid` (422), never a
/// 404, which would send a client looking for a route that works.
const DECK_GONE: &str = "That deck is no longer saved; pick another.";
const TRIO_GONE: &str = "That trio is no longer saved; pick another.";

fn refused(message: &str) -> ApiError {
    ApiError::new(ApiErrorCode::LoadoutInvalid, message)
}

/// One of this profile's own decks, or none: another profile's deck is not theirs to play.
async fn own_deck(t: &mut Tx<'_>, profile_id: &str, deck_id: &str) -> Result<Option<SavedDeck>, ApiError> {
    let deck = t.decks_get(deck_id).await?;
    Ok(deck.filter(|deck| deck.profile_id == profile_id))
}

async fn chosen_deck(t: &mut Tx<'_>, profile_id: &str, deck_id: &str) -> Result<SavedDeck, ApiError> {
    own_deck(t, profile_id, deck_id)
        .await?
        .ok_or_else(|| refused(DECK_GONE))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadoutScope {
    Deck,
    Trio,
}

/// The single call to the shared validator at queue time (§9.4: "at save and again at queue"). R253:
/// `scope` picks the rules; L5 reads the collection and L6 the current catalog, whatever version the deck
/// was saved under. The first issue is the error's message; every issue rides along as `details`.
fn assert_legal(
    app: &App,
    owned: &IndexMap<String, i64>,
    decks: &[validator::LoadoutDeck],
    scope: LoadoutScope,
) -> Result<(), ApiError> {
    let banned: Vec<validator::CardId> = app
        .catalog
        .card_ids
        .iter()
        .filter(|card_id| app.catalog.is_banned(card_id))
        .cloned()
        .collect();
    let collection: validator::Collection = owned
        .iter()
        .map(|(card_id, quantity)| (card_id.clone(), i32::try_from(*quantity).unwrap_or(i32::MAX)))
        .collect();
    let result = match scope {
        LoadoutScope::Deck => {
            let deck = decks.first().cloned().unwrap_or_default();
            validator::validate_deck_in(
                &deck,
                &app.catalog.version,
                &app.catalog.defs,
                &banned,
                &collection,
            )
        }
        LoadoutScope::Trio => validator::validate_loadout_in(
            decks,
            &app.catalog.version,
            &app.catalog.defs,
            &banned,
            &collection,
        ),
    };
    if result.ok {
        return Ok(());
    }
    let Some(first) = result.errors.first() else {
        return Err(ApiError::internal(
            "the validator refused a loadout without saying why",
        ));
    };
    let message = first.message.clone();
    let details = to_json(&result.errors)?;
    Err(ApiError::with_details(
        ApiErrorCode::LoadoutInvalid,
        message,
        details,
    ))
}

fn listed(deck: &SavedDeck) -> validator::LoadoutDeck {
    validator::LoadoutDeck {
        name: Some(deck.name.clone()),
        cards: deck.cards.clone(),
    }
}

fn freeze(deck: &SavedDeck) -> FrozenDeck {
    // R642: the portrait freezes with the deck. R1834002: and its slots, judged when the match begins.
    FrozenDeck {
        name: deck.name.clone(),
        cards: deck.cards.clone(),
        portrait: Some(deck.portrait.clone()),
        slots: DeckSlots::of_deck(deck),
    }
}

/// What a queue ticket or a 1v1 lobby's pick asks for: a mode's own choice, or for Casual and a lobby
/// `{ mode: "bo1", readyDeck }` (R10418000, R10419000), which no room, challenge or bot token takes. A lobby stores
/// it so; one stored before ready-made decks reads as the mode's.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum TicketChoice {
    Ready {
        mode: QueueMode,
        #[serde(rename = "readyDeck")]
        id: String,
    },
    Mode(ModeChoiceInput),
}

impl TicketChoice {
    pub(crate) fn mode(&self) -> QueueMode {
        match self {
            TicketChoice::Ready { mode, .. } => *mode,
            TicketChoice::Mode(choice) => choice.mode(),
        }
    }
}

fn ready_cards(id: &str) -> Result<&'static [&'static str], ApiError> {
    READY_DECKS
        .iter()
        .find(|(ready, _)| *ready == id)
        .map(|(_, cards)| *cards)
        .ok_or_else(|| bad_request("\"readyDeck\" must be the id of a ready-made deck"))
}

/// R10418000: `POST /api/queue`'s choice, and a 1v1 lobby's (R10419000, never `ranked`): [`read_mode_choice`]'s, or `{ mode: "bo1", readyDeck }` with the id of one
/// of `READY_DECKS`. A 400 in ranked, where a deck's cards are ones the player owns, beside a `deckId`, and for an
/// id that names none.
pub fn read_ticket_choice(app: &App, body: &Value, ranked: bool) -> Result<TicketChoice, ApiError> {
    let named = |key: &str| body.get(key).filter(|value| !value.is_null());
    let ready = named("readyDeck").filter(|_| body.get("mode").and_then(Value::as_str) == Some("bo1"));
    let Some(ready) = ready else {
        return Ok(TicketChoice::Mode(read_mode_choice(app, body)?));
    };
    no_format(body, "Best of 1")?;
    if ranked {
        return Err(bad_request(
            "a ready-made deck is only for Casual and private lobbies",
        ));
    }
    if named("deckId").is_some() {
        return Err(bad_request(
            "Best of 1 takes \"deckId\" or \"readyDeck\", not both",
        ));
    }
    let id = ready.as_str().unwrap_or_default();
    ready_cards(id)?;
    Ok(TicketChoice::Ready {
        mode: QueueMode::Bo1,
        id: id.to_string(),
    })
}

/// [`freeze_choice`] for a ticket or a 1v1 lobby's pick. A ready-made deck is held to the same rules but L5: whoever brings it need not own
/// its cards.
pub async fn freeze_ticket(
    app: &App,
    profile_id: &str,
    choice: &TicketChoice,
) -> Result<FrozenChoice, ApiError> {
    let (id, cards) = match choice {
        TicketChoice::Mode(choice) => return freeze_choice(app, profile_id, choice).await,
        TicketChoice::Ready { id, .. } => (id, ready_cards(id)?),
    };
    let deck = validator::LoadoutDeck {
        name: Some(id.to_string()),
        cards: cards.iter().map(|card| (*card).to_string()).collect(),
    };
    let lent: IndexMap<String, i64> = deck.cards.iter().map(|card| (card.clone(), 1)).collect();
    assert_legal(app, &lent, std::slice::from_ref(&deck), LoadoutScope::Deck)?;
    Ok(FrozenChoice::Bo1 {
        deck: FrozenDeck {
            name: id.to_string(),
            cards: deck.cards,
            portrait: Some(None),
            slots: None,
        },
    })
}

/// Loads the chosen deck or trio, checks it by R253 and returns the frozen copy the ticket or room keeps,
/// so editing it while queued cannot change the game (§9.8: "Deck swapped after matchmaking"). An empty
/// trio slot is not skipped, so a two-deck trio fails L1. All Random freezes only the lean (R258, R1372)
/// and Jlore Jlards only its level (R10375000, R10807001).
pub async fn freeze_choice(
    app: &App,
    profile_id: &str,
    choice: &ModeChoiceInput,
) -> Result<FrozenChoice, ApiError> {
    let (deck_id, trio_id) = match choice {
        ModeChoiceInput::Random { lean, format } => {
            return Ok(FrozenChoice::Random {
                lean: *lean,
                format: *format,
            });
        }
        ModeChoiceInput::Jlards { complexity } => {
            return Ok(FrozenChoice::Jlards {
                complexity: *complexity,
            });
        }
        ModeChoiceInput::Bo1 { deck_id } => (Some(deck_id), None),
        ModeChoiceInput::Bo3 { trio_id } => (None, Some(trio_id)),
    };
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let owned = owned_in(&mut tx, profile_id).await?;

    if let Some(deck_id) = deck_id {
        let deck = chosen_deck(&mut tx, profile_id, deck_id).await?;
        tx.commit().await?;
        assert_legal(app, &owned, &[listed(&deck)], LoadoutScope::Deck)?;
        return Ok(FrozenChoice::Bo1 { deck: freeze(&deck) });
    }

    let trio_id = trio_id.map(String::as_str).unwrap_or_default();
    let trio = match tx.trios_get(trio_id).await? {
        Some(trio) if trio.profile_id == profile_id => trio,
        _ => return Err(refused(TRIO_GONE)),
    };
    // One read for the trio's filled slots; the walk below rebuilds slot order, so a deck named
    // in two slots appears twice and a gone or foreign deck's slot is dropped, exactly as the
    // per-slot loop did.
    let wanted: Vec<String> = slots_in(&trio.deck_ids).into_iter().flatten().collect();
    let read = tx.decks_get_many(&wanted).await?;
    let mut filled: Vec<SavedDeck> = Vec::with_capacity(wanted.len());
    for deck_id in &wanted {
        if let Some(deck) = read
            .iter()
            .find(|deck| deck.id == *deck_id && deck.profile_id == profile_id)
        {
            filled.push(deck.clone());
        }
    }
    tx.commit().await?;
    let decks: Vec<validator::LoadoutDeck> = filled.iter().map(listed).collect();
    assert_legal(app, &owned, &decks, LoadoutScope::Trio)?;

    let [first, second, third] = filled.as_slice() else {
        return Err(ApiError::internal(format!(
            "the validator passed trio {} with {} decks",
            trio.id,
            filled.len()
        )));
    };
    Ok(FrozenChoice::Bo3 {
        trio: Box::new(FrozenTrio {
            name: trio.name.clone(),
            decks: (freeze(first), freeze(second), freeze(third)),
        }),
    })
}

/// R264, R1065000: the refusal a profile holding `seat` meets at a door into another game: its game is
/// decided, and a second would make it two places at once. `already_in_match`, with the series or co-op
/// match to go back to in `details`.
pub fn in_game(seat: &Seat) -> ApiError {
    match seat {
        Seat::Match(_) | Seat::Series { game: Some(_), .. } => already_in_match(),
        Seat::Series { id, game: None } => ApiError::with_details(
            ApiErrorCode::AlreadyInMatch,
            "Finish your Conquest series first.",
            json!({ "seriesId": id }),
        ),
        Seat::Duos(id) => ApiError::with_details(
            ApiErrorCode::AlreadyInMatch,
            "Finish your co-op match first.",
            json!({ "duosMatchId": id }),
        ),
        Seat::Battlegrounds(id) => ApiError::with_details(
            ApiErrorCode::AlreadyInMatch,
            "Finish your Battlegrounds game first.",
            json!({ "battlegroundsGameId": id }),
        ),
    }
}

/// R264: `already_in_match` with no details, "finish your current match first": what a profile in a match
/// meets (`in_game`), and what a door answers for a seat that may be another player's, so it says
/// nothing of that player's game (R1065000): a pair's seat the queue's compare-and-set refused (R890000),
/// a rematch's or a co-op Play again's.
pub fn already_in_match() -> ApiError {
    ApiError::new(ApiErrorCode::AlreadyInMatch, "finish your current match first")
}

/// R10417003, R10639000: a door's answer when the guest places are full, all of them or one network's, and hold one
/// of its players out. Whoever is at the door reads it, so it does not say "you".
pub fn guest_places_full() -> ApiError {
    ApiError::new(
        ApiErrorCode::Unavailable,
        "Guest places are full right now. Try again soon, or sign in to play with an account.",
    )
}

/// The player's own refused seat: the game they are in, or R10417003's cap.
pub fn seat_refusal(taken: &Taken) -> ApiError {
    taken.seat.as_ref().map_or_else(guest_places_full, in_game)
}

/// [`already_in_match`], unless R10417003's cap refused the seat.
pub fn pair_refusal(taken: &Taken) -> ApiError {
    match taken.seat {
        Some(_) => already_in_match(),
        None => guest_places_full(),
    }
}

/// R1065000: a join refused because the room's host holds a game (matched since the room opened).
pub fn host_busy() -> ApiError {
    ApiError::new(
        ApiErrorCode::Conflict,
        "The host of that lobby is playing another game right now.",
    )
}

/// R1065000, R1523000: a room's join whose seats the ledger refused: the joiner's own game or the host's.
pub fn join_refusal(joiner: &str, taken: &Taken) -> ApiError {
    if taken.profile == joiner || taken.seat.is_none() {
        seat_refusal(taken)
    } else {
        host_busy()
    }
}

/// R264, R1065000: a profile in a match, in an unfinished series or in a live co-op match can neither
/// queue nor create or join a room (`in_game`). An advisory read of the seat ledger (R1523000): the door
/// that starts a game reserves its seats, which is what stops a second one.
pub async fn assert_free_to_play(app: &App, profile_id: &str) -> Result<(), ApiError> {
    match app.seats.of(profile_id) {
        None => Ok(()),
        Some(seat) => Err(in_game(&seat)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(error: &ApiError) -> (ApiErrorCode, &str, Option<&Value>) {
        (error.code, error.message.as_str(), error.details.as_ref())
    }

    #[test]
    fn a_seat_in_a_match_is_told_to_finish_it_with_no_details() {
        let refused = already_in_match();
        assert_eq!(
            said(&refused),
            (
                ApiErrorCode::AlreadyInMatch,
                "finish your current match first",
                None
            )
        );
        for seat in [
            Seat::Match("m-1".to_string()),
            Seat::Series {
                id: "s-1".to_string(),
                game: Some("m-2".to_string()),
            },
        ] {
            assert_eq!(said(&in_game(&seat)), said(&refused), "{seat:?}");
        }
    }

    #[test]
    fn a_refused_join_names_the_joiners_game_or_the_hosts() {
        let taken = |profile: &str| Taken {
            profile: profile.to_string(),
            seat: Some(Seat::Duos("d-1".to_string())),
        };
        assert_eq!(
            said(&join_refusal("guest", &taken("guest"))),
            said(&in_game(&Seat::Duos("d-1".to_string())))
        );
        assert_eq!(said(&join_refusal("guest", &taken("host"))), said(&host_busy()));
    }

    #[test]
    fn r10417003_a_full_cap_is_never_told_as_a_game_somebody_is_in() {
        let taken = Taken {
            profile: "host".to_string(),
            seat: None,
        };
        for refused in [
            join_refusal("host", &taken),
            join_refusal("guest", &taken),
            seat_refusal(&taken),
            pair_refusal(&taken),
        ] {
            assert_eq!(said(&refused), said(&guest_places_full()));
        }
    }
}
