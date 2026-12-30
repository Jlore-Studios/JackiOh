//! Helpers that more than one test file of the `server` binary used to copy (#5321). The one-home scan
//! (`shared_helpers.rs`) keeps each defined here only.

use std::sync::Arc;

use jackioh_engine::wire::PortraitId;
use jackioh_server::api::catalog::Catalog;
use jackioh_server::app::{self, App};
use jackioh_server::battlegrounds::store::{BgGameRow, BgSave, BgSeatRow};
use jackioh_server::config::{
    ECONOMY_SPENDS_RUNNING_MAX, ECONOMY_SPENDS_WAITING_MAX, PACK_PRICE_JLORE, SPEND_BUSY_RETRY_AFTER_MS,
};
use jackioh_server::cosmetics::portrait_cosmetic_id;
use jackioh_server::db::fake::OnCall;
use jackioh_server::db::store::{MatchSeat, StartMatchInput};
use jackioh_server::economy::spend_slots::SPEND_BUSY_MESSAGE;
use jackioh_server::economy::store::{
    CosmeticGrant, EconomyReason, InventoryGrant, InventoryItem, JloreGrant, JloreReason,
};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::support::deps::{
    AppHandle, TEST_CATALOG_VERSION, add_user, call, empty_test_app, test_app as built_app,
};
use crate::support::engine::{fake_deck, install_test_cards};
use crate::support::store::{Account, account, fake, uuid};

/// The profile the economy suites (`cosmetic_packs`, `packs`, `tokens`) seed and spend from.
pub const PROFILE: &str = "p1";

pub async fn api(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body).await;
    (status, body)
}

/// `api`, asserting it answers `status`; answers the body.
pub async fn api_expect(
    status: u16,
    app: impl AppHandle,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
) -> Value {
    let (answered, _, body) = call(app, method, path, Some(token), body).await;
    assert_eq!(answered, status, "{method} {path}: {body}");
    body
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
    api_expect(204, app, "POST", "/api/blocks", &who.token, json!({ "profileId": whom.id })).await;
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

/// Funds `p1`'s wallet as a game pays it (§14.8).
pub async fn fund(app: &App, jlore: i64) {
    fund_of(app, PROFILE, jlore).await;
}

/// Funds `profile_id`'s wallet as a game pays it (§14.8).
pub async fn fund_of(app: &App, profile_id: &str, jlore: i64) {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("a transaction");
    tx.economy_jlore_grant(&JloreGrant {
        profile_id: profile_id.to_string(),
        delta: jlore,
        reason: JloreReason::Game,
        reference: None,
        dev: false,
        at: app::now_ms(),
    })
    .await
    .expect("the grant")
    .expect("a grant the wallet takes");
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

/// The profile id of the fixture account `user_id`.
pub async fn profile_id_of(app: &App, user_id: &str) -> String {
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    let profile = tx
        .profiles_get_by_user_id(user_id)
        .await
        .expect("profiles.getByUserId")
        .unwrap_or_else(|| panic!("the fixture account {user_id} has a profile"));
    tx.commit().await.expect("commit");
    profile.id
}

/// `value` as a `usize`, for counts the store keeps in another integer type.
pub fn count<T>(value: T) -> usize
where
    usize: TryFrom<T>,
    <usize as TryFrom<T>>::Error: std::fmt::Debug,
{
    usize::try_from(value).expect("a count fits a usize")
}

// R2378000: an account runs one spend at a time, the rest waiting their turn

/// Yields a test waits through for the spend slots to reach a count.
const YIELDS: usize = 1_000;

/// Waits until `profile_id` holds `claims` spends, running or waiting.
pub async fn until_claims(app: &App, profile_id: &str, claims: usize) {
    for _ in 0..YIELDS {
        if app.spends.claims(profile_id) == claims {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("{profile_id} has {} spends, not {claims}", app.spends.claims(profile_id));
}

/// `count` spends of `profile_id`'s own, running or waiting, each held until the sender is dropped.
pub async fn hold_turns(app: &Arc<App>, profile_id: &str, count: usize) -> watch::Sender<()> {
    let (release, held) = watch::channel(());
    for _ in 0..count {
        let (app, mut held, profile_id) = (Arc::clone(app), held.clone(), profile_id.to_owned());
        tokio::spawn(async move {
            let _turn = app.spends.claim(&profile_id).await;
            held.changed().await.ok();
        });
    }
    until_claims(app, profile_id, count).await;
    release
}

/// Spends one account can hold at once, running and waiting.
pub fn full() -> usize {
    ECONOMY_SPENDS_RUNNING_MAX + ECONOMY_SPENDS_WAITING_MAX
}

/// `status` and `body` are the 429 a spend gets when its account's queue is full.
pub fn assert_busy(status: u16, body: &Value) {
    assert_eq!(status, 429, "{body}");
    assert_eq!(body["error"]["code"], json!("rate_limited"), "{body}");
    assert_eq!(body["error"]["message"], json!(SPEND_BUSY_MESSAGE), "{body}");
    assert_eq!(body["error"]["details"]["retryAfterMs"], json!(SPEND_BUSY_RETRY_AFTER_MS), "{body}");
}

/// How many of `item` under `key` `PROFILE` holds.
pub async fn held(app: &App, item: InventoryItem, key: &str) -> i64 {
    let mut tx = app.db.begin(Some(PROFILE)).await.expect("a transaction");
    let inventory = tx.economy_inventory_get(PROFILE).await.expect("the inventory");
    tx.commit().await.expect("the commit");
    inventory.iter().find(|entry| entry.item == item && entry.key == key).map_or(0, |entry| entry.count)
}

/// This thread's `tracing` lines as JSON while the guard lives; the actor's tasks run here too, on
/// `#[tokio::test]`'s current-thread runtime.
#[derive(Clone, Default)]
pub struct JsonLogs(Arc<std::sync::Mutex<Vec<u8>>>);

pub struct JsonLogWriter(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for JsonLogWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the log buffer").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for JsonLogs {
    type Writer = JsonLogWriter;

    fn make_writer(&'a self) -> JsonLogWriter {
        JsonLogWriter(Arc::clone(&self.0))
    }
}

impl JsonLogs {
    pub fn record() -> (JsonLogs, tracing::subscriber::DefaultGuard) {
        let logs = JsonLogs::default();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .flatten_event(true)
            .with_max_level(tracing::Level::TRACE)
            .with_writer(logs.clone())
            .finish();
        let guard = crate::support::deps::set_log_default(subscriber);
        (logs, guard)
    }

    pub fn entries(&self) -> Vec<Value> {
        let bytes = self.0.lock().expect("the log buffer").clone();
        String::from_utf8_lossy(&bytes).lines().filter_map(|line| serde_json::from_str(line).ok()).collect()
    }

    /// The lines that name `event` (SURFACE §11.3 keeps the event names), in whichever field.
    pub fn of(&self, event: &str) -> Vec<Value> {
        self.entries().into_iter().filter(|entry| event_of(entry) == Some(event)).collect()
    }

    pub fn has(&self, event: &str) -> bool {
        self.entries().iter().any(|entry| event_of(entry) == Some(event))
    }

    pub fn count(&self, event: &str) -> usize {
        self.entries().iter().filter(|entry| event_of(entry) == Some(event)).count()
    }
}

/// A live 1v1 match between `p1` and `p2` on the real registry, both profiles marked in it.
pub async fn start_live_match(app: &Arc<App>, match_id: &str, p1: &Account, p2: &Account, ranked: bool) {
    start_match(app, match_id, [p1, p2], ranked, (false, false)).await;
}

/// `start_live_match`, unranked, with a bot token driving each seat `automated` names (R7859002).
pub async fn start_token_match(
    app: &Arc<App>,
    match_id: &str,
    seats: [&Account; 2],
    automated: (bool, bool),
) {
    start_match(app, match_id, seats, false, automated).await;
}

async fn start_match(
    app: &Arc<App>,
    match_id: &str,
    [p1, p2]: [&Account; 2],
    ranked: bool,
    automated: (bool, bool),
) {
    install_test_cards();
    let input: StartMatchInput = serde_json::from_value(json!({
        "matchId": match_id,
        "seed": format!("seed-{match_id}"),
        "catalogVersion": TEST_CATALOG_VERSION,
        "ranked": ranked,
        "seats": [
            { "profileId": p1.id, "player": "p1", "deck": fake_deck(&[]) },
            { "profileId": p2.id, "player": "p2", "deck": fake_deck(&[]) },
        ],
        "automated": automated,
    }))
    .expect("a StartMatchInput");
    app.matches.start(app, input).await.expect("the registry starts the match");
    for profile_id in [&p1.id, &p2.id] {
        let mut tx = app.db.begin(None).await.expect("a store transaction");
        tx.profiles_set_in_match(profile_id, Some(match_id)).await.expect("profiles.setInMatch");
        tx.commit().await.expect("commit");
    }
}

/// A live Battlegrounds game seating `players`, written as its row: no actor or socket.
pub async fn battlegrounds_game(app: &App, players: &[&Account]) -> BgGameRow {
    let seat = |who: &&Account| BgSeatRow { profile_id: Some(who.id.clone()), ..BgSeatRow::default() };
    let game = BgGameRow {
        id: "bg-live".to_string(),
        version: 1,
        content_version: "v".to_string(),
        state: Some("{}".to_string()),
        created_at: 0,
        saved_at: 0,
        ended_at: None,
        voided: false,
        ranked: false,
        seats: players.iter().map(seat).collect(),
    };
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    tx.battlegrounds_create(&game).await.expect("battlegrounds.create");
    tx.commit().await.expect("commit");
    game
}

/// Places `who` in `game`, which runs on for the others (R9256005).
pub async fn battlegrounds_place(app: &App, game: &mut BgGameRow, who: &Account) {
    let seat = game.seat_of(&who.id).expect("a seat in the game");
    (game.seats[seat].place, game.seats[seat].over) = (Some(8), true);
    let save = BgSave {
        id: game.id.clone(),
        held: game.version,
        content_version: game.content_version.clone(),
        state: game.state.clone(),
        at: 1,
        voided: false,
        seats: game.seats.clone(),
    };
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    assert!(tx.battlegrounds_save(&save).await.expect("battlegrounds.save"), "the version held");
    tx.commit().await.expect("commit");
    game.version += 1;
}

/// S6: a Duos room hosted by `host` and joined by `guest`; answers the match id.
pub async fn duos_match(app: &Arc<App>, host: &Account, guest: &Account) -> String {
    jackioh_cards::register_all();
    let (status, created) =
        api(app, "POST", "/api/duos/rooms", &host.token, json!({ "difficulty": "easy", "random": true }))
            .await;
    assert_eq!(status, 201, "{created}");
    let code = created["code"].as_str().expect("a room code").to_string();
    let (status, joined) =
        api(app, "POST", &format!("/api/duos/rooms/{code}/join"), &guest.token, json!({ "random": true }))
            .await;
    assert_eq!(status, 200, "{joined}");
    joined["matchId"].as_str().expect("a match id").to_string()
}

/// A closure that POSTs its body to `path` as `token` and answers `(status, body)`, for a test that
/// sends one route many bodies.
pub fn poster(
    app: &Arc<App>,
    token: &str,
    path: &'static str,
) -> impl Fn(Value) -> std::pin::Pin<Box<dyn std::future::Future<Output = (u16, Value)> + Send>> {
    let (app, token) = (Arc::clone(app), token.to_owned());
    move |body| {
        let (app, token) = (Arc::clone(&app), token.clone());
        Box::pin(async move { api(&app, "POST", path, &token, body).await })
    }
}

/// A seat loadout as the match frame carries it (R1953001): its table, field, card back and foil, every other
/// kind at its default, R3335000's four Starship kinds among them.
pub fn seat_loadout(table: &str, field: &str, card_back: &str, foil: &str) -> Value {
    json!({
        "table": table,
        "field": field,
        "cardBack": card_back,
        "foil": foil,
        "finish": "finish-plain",
        "border": "border-standard",
        "starshipHull": "starship-hull-standard",
        "starshipLivery": "starship-livery-standard",
        "starshipTrail": "starship-trail-standard",
        "starshipPieceSkin": "starship-piece-skin-standard",
    })
}

/// A seat loadout with every kind at its default.
pub fn default_seat_loadout() -> Value {
    seat_loadout("table-tavern", "field-none", "card-back-standard", "foil-none")
}

/// An empty test app with an active account per name, numbered from 1 (`account(&app, 1, names[0])`, ...).
pub async fn app_with_accounts<const N: usize>(names: [&str; N]) -> (Arc<App>, [Account; N]) {
    let app = empty_test_app().await;
    let mut accounts = Vec::with_capacity(N);
    for (n, name) in (1..).zip(names) {
        accounts.push(account(&app, n, name).await);
    }
    let accounts: [Account; N] = accounts.try_into().unwrap_or_else(|_| panic!("{N} accounts"));
    (app, accounts)
}

pub fn not_offered(status: u16, answer: &Value, cosmetic: &dyn std::fmt::Display) {
    assert_eq!(
        (status, answer["error"]["message"].clone()),
        (400, json!("that cosmetic isn't offered on that card")),
        "{cosmetic}: {answer}"
    );
}

/// SPEC §9.14: an empty test app with the Bot API live and one active account, `account(&app, 1, "Botter")`.
pub async fn bot_app() -> (Arc<App>, Account) {
    let mut app = empty_test_app().await;
    Arc::get_mut(&mut app).expect("the test app has no second handle yet").bot_api_live = true;
    let owner = account(&app, 1, "Botter").await;
    (app, owner)
}

/// R7858001: an empty test app with the Bot API's switch turned off, as `config::BOT_API_LIVE` was until
/// part 8 (#7865), for the tests that hold what the switch shuts.
pub async fn dark_app() -> Arc<App> {
    let mut app = empty_test_app().await;
    Arc::get_mut(&mut app).expect("the test app has no second handle yet").bot_api_live = false;
    app
}

/// A bot token `owner` mints with `scopes` through `POST /api/account/bots`.
pub async fn mint_bot(app: &Arc<App>, owner: &Account, scopes: &[&str]) -> String {
    let body = json!({ "name": "runner", "scopes": scopes, "expiresInDays": 30 });
    let minted = api_expect(201, app, "POST", "/api/account/bots", &owner.token, body).await;
    minted["token"].as_str().expect("a minted token").to_string()
}

/// A request under `Authorization: Bot <token>`, with an `Idempotency-Key` when `key` names one.
pub async fn bot_call(
    app: &Arc<App>,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
    key: Option<&str>,
) -> (u16, axum::http::HeaderMap, Value) {
    let mut request = crate::support::deps::json_request(method, path, &body, None, None);
    let headers = request.headers_mut();
    headers.insert("authorization", format!("Bot {token}").parse().expect("a header"));
    if let Some(key) = key {
        headers.insert("idempotency-key", key.parse().expect("a header"));
    }
    crate::support::deps::send(app, request).await
}
