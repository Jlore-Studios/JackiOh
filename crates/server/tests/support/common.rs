//! Helpers that more than one test file of the `server` binary used to copy (#5321). The one-home scan
//! (`shared_helpers.rs`) keeps each defined here only.

use std::sync::Arc;

use jackioh_engine::wire::PortraitId;
use jackioh_server::api::catalog::Catalog;
use jackioh_server::app::{self, App};
use jackioh_server::config::PACK_PRICE_JLORE;
use jackioh_server::cosmetics::portrait_cosmetic_id;
use jackioh_server::db::fake::OnCall;
use jackioh_server::db::store::MatchSeat;
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason, InventoryGrant, InventoryItem};
use serde::Serialize;
use serde_json::{Value, json};

use crate::support::deps::{add_user, call, test_app as built_app};
use crate::support::store::{Account, fake, uuid};

/// The profile the economy suites (`cosmetic_packs`, `packs`, `tokens`) seed and spend from.
pub const PROFILE: &str = "p1";

pub async fn api(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body).await;
    (status, body)
}

pub async fn everything(app: &App) -> Value {
    let mut tx = app.db.begin(Some(PROFILE)).await.expect("a transaction");
    let state = json!({
        "jlore": tx.economy_jlore_get(PROFILE).await.expect("the wallet"),
        "inventory": to(&tx.economy_inventory_get(PROFILE).await.expect("the inventory")),
        "counters": to(&tx.economy_counters_get(PROFILE).await.expect("the counters")),
        "cosmetics": to(&tx.economy_cosmetics_get(PROFILE).await.expect("the cosmetics")),
        "ledger": to(&tx.economy_ledger_get(PROFILE).await.expect("the ledger")),
        "collection": to(&tx.collection_get(PROFILE).await.expect("the collection")),
    });
    tx.commit().await.expect("the commit");
    let grants = to(&fake(app).lock().await.tables.grants);
    json!({ "state": state, "collectionGrants": grants })
}

pub async fn seeded(app: &Arc<App>, n: u32, base: &str, status: &str) -> Account {
    let id = uuid(n);
    let user_id = format!("user-{n}");
    let tag = i64::from(n);
    fake(app).lock().await.seed_profile(json!({
        "id": id,
        "userId": user_id,
        "status": status,
        "username": base,
        "usernameTag": tag,
        "usernamePrompted": true,
    }));
    let token = add_user(app, &user_id, &format!("{user_id}@example.test"), true);
    Account { id, name: format!("{base}#{tag}"), token }
}

pub fn code_is(body: &Value, code: &str) -> bool {
    [
        &body["code"],
        &body["error"]["code"],
        &body["error"]["details"]["code"],
        &body["error"]["details"]["reason"],
    ]
    .iter()
    .any(|value| value.as_str() == Some(code))
}

pub async fn record_store_calls(app: &App) -> Arc<std::sync::Mutex<Vec<String>>> {
    let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = Arc::clone(&calls);
    let hook: OnCall = Arc::new(move |method: &str| {
        sink.lock().expect("the call log").push(method.to_string());
        Ok(())
    });
    fake(app).lock().await.on_call = Some(hook);
    calls
}

pub fn millis<T>(value: T) -> u64
where
    u64: TryFrom<T>,
    <u64 as TryFrom<T>>::Error: std::fmt::Debug,
{
    u64::try_from(value).expect("a duration fits a u64")
}

pub fn json_rows<T: Serialize>(rows: &[T]) -> Vec<Value> {
    rows.iter().map(|row| serde_json::to_value(row).expect("a row serializes")).collect()
}

pub async fn block(app: &Arc<App>, who: &Account, whom: &Account) {
    let (status, body) = api(app, "POST", "/api/blocks", &who.token, json!({ "profileId": whom.id })).await;
    assert_eq!(status, 204, "{body}");
}

pub fn event_of(entry: &Value) -> Option<&str> {
    ["event", "message"].iter().find_map(|key| {
        entry
            .get(*key)
            .or_else(|| entry.get("fields").and_then(|fields| fields.get(*key)))
            .and_then(Value::as_str)
    })
}

pub async fn own_portraits(app: &App, profile_id: &str, portraits: &[PortraitId]) {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("a transaction");
    for portrait in portraits {
        let granted = tx
            .economy_cosmetics_grant(&CosmeticGrant {
                profile_id: profile_id.to_string(),
                card_id: None,
                cosmetic_id: portrait_cosmetic_id(*portrait),
                delta: 1,
                reason: EconomyReason::PackOpen,
                reference: None,
                dev: false,
                at: now_ms(),
            })
            .await
            .expect("the grant");
        assert!(granted, "{portrait} was already owned");
    }
    tx.commit().await.expect("the commit");
}

pub async fn grant_item(app: &App, item: InventoryItem, key: &str, delta: i64) {
    let mut tx = app.db.begin(Some(PROFILE)).await.expect("a transaction");
    tx.economy_inventory_grant(&InventoryGrant {
        profile_id: PROFILE.to_string(),
        item,
        key: key.to_string(),
        delta,
        reason: EconomyReason::TokenBar,
        reference: None,
        dev: false,
        at: app::now_ms(),
    })
    .await
    .expect("the grant")
    .expect("a grant the inventory takes");
    tx.commit().await.expect("the commit");
}

pub async fn economy_app(live: bool) -> Arc<App> {
    let mut app = built_app().await;
    Arc::get_mut(&mut app).expect("the test app has no second handle yet").economy_live = live;
    app
}

pub fn real_decks() -> (Vec<String>, Vec<String>) {
    jackioh_cards::register_all();
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    let pool: Vec<String> =
        jackioh_cards::CATALOG.values().filter(|def| !def.token).map(|def| def.id.clone()).collect();
    (pool[..size].to_vec(), pool[size..size * 2].to_vec())
}

pub fn hand_holds(view: &Value, def_id: &str) -> bool {
    view["you"]["hand"].as_array().is_some_and(|cards| cards.iter().any(|card| card["defId"] == def_id))
}

pub fn with_ban(catalog: &Catalog, banned_id: &str) -> Catalog {
    Catalog { banned: [banned_id.to_string()].into_iter().collect(), ..catalog.clone() }
}

pub fn now_ms() -> i64 {
    jackioh_server::app::now_ms()
}

pub fn three_cards(app: &App) -> Vec<String> {
    app.catalog.card_ids.iter().filter(|id| !app.catalog.is_token(id)).take(3).cloned().collect()
}

pub fn seat_of(profile_id: Value, player: &str, deck: Value) -> MatchSeat {
    serde_json::from_value(json!({ "profileId": profile_id, "player": player, "deck": deck }))
        .expect("a MatchSeat")
}

pub fn price() -> i64 {
    i64::from(PACK_PRICE_JLORE)
}

pub fn wall_ms() -> i64 {
    jackioh_server::app::now_ms()
}

pub fn to<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("a store value serializes")
}
