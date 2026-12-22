//! SPEC §9.14, R7858002: which routes a bot token reaches, each facade route with its scope and 403
//! without it, and the token id on every ledger row a token's spend writes.

use std::sync::Arc;

use jackioh_server::api::http::AuthLevel;
use jackioh_server::app::{App, ROUTES};
use jackioh_server::economy::store::{EconomyReason, InventoryGrant, InventoryItem, QuestGrant};
use jackioh_shared::bot_api::BotScope;
use jackioh_shared::economy::ledger::QuestChange;
use serde_json::{Value, json};

use crate::support::common::{api_expect, bot_app, bot_call, code_is, mint_bot, now_ms};
use crate::support::store::{Account, fake, uuid};

/// Every route a bot scope may reach (#7857's allowed list as part 1 builds it, and part 3's standing
/// read, R7860020), method and path.
const BOT_ROUTES: [(&str, &str); 27] = [
    ("GET", "/api/bot/v1/me"),
    ("GET", "/api/bot/v1/collection"),
    ("GET", "/api/bot/v1/wallet"),
    ("GET", "/api/bot/v1/quests"),
    ("POST", "/api/bot/v1/quests/:questId/replace"),
    ("GET", "/api/bot/v1/decks"),
    ("PUT", "/api/bot/v1/decks/:id"),
    ("GET", "/api/bot/v1/trios"),
    ("PUT", "/api/bot/v1/trios/:id"),
    ("POST", "/api/bot/v1/packs/open"),
    ("GET", "/api/bot/v1/standing"),
    // #7861: the qualifier and the Bot Arena (`api/bot_arena.rs`).
    ("POST", "/api/bot/v1/qualify"),
    ("GET", "/api/bot/v1/qualify"),
    ("POST", "/api/bot/v1/arena/queue"),
    ("GET", "/api/bot/v1/arena/queue"),
    ("DELETE", "/api/bot/v1/arena/queue"),
    ("GET", "/api/bot/v1/arena/rating"),
    // #7862: bots meeting people (`api/bot_people.rs`).
    ("POST", "/api/bot/v1/ranked/queue"),
    ("DELETE", "/api/bot/v1/ranked/queue"),
    ("POST", "/api/bot/v1/casual/queue"),
    ("DELETE", "/api/bot/v1/casual/queue"),
    ("GET", "/api/bot/v1/queue"),
    ("GET", "/api/bot/v1/match"),
    ("GET", "/api/bot/v1/ranked"),
    ("GET", "/api/bot/v1/series/:id"),
    ("POST", "/api/bot/v1/series/:id/pick"),
    ("POST", "/api/bot/v1/challenges"),
];

/// What no bot token may ever reach: email, password, username, second factor, deletion, tokens, friend
/// writes, chat, dev and admin.
const NEVER: [&str; 11] =
    ["account", "auth", "username", "email", "password", "factor", "friends", "chat", "dev", "admin", "e2e"];

fn scope_name(scope: BotScope) -> &'static str {
    scope.as_str()
}

fn every_scope_but(scope: BotScope) -> Vec<&'static str> {
    BotScope::ALL.into_iter().filter(|other| *other != scope).map(scope_name).collect()
}

/// `method path` answers 2xx to a token holding only `scope` (its body answered) and 403 `bot_forbidden`
/// to one holding every other scope.
async fn assert_scoped(
    app: &Arc<App>,
    owner: &Account,
    (method, path): (&str, &str),
    scope: BotScope,
    body: Value,
    key: Option<&str>,
) -> Value {
    let without = mint_bot(app, owner, &every_scope_but(scope)).await;
    let (status, _, refused) = bot_call(app, method, path, &without, body.clone(), key).await;
    assert_eq!(status, 403, "{method} {path} without {}: {refused}", scope.as_str());
    assert!(code_is(&refused, "bot_forbidden"), "{refused}");
    let with = mint_bot(app, owner, &[scope_name(scope)]).await;
    let (status, _, answer) = bot_call(app, method, path, &with, body, key).await;
    assert!((200..300).contains(&status), "{method} {path} with {}: {status} {answer}", scope.as_str());
    answer
}

async fn give_pack(app: &App, owner: &Account) {
    let mut tx = app.db.begin(Some(&owner.id)).await.expect("a transaction");
    tx.economy_inventory_grant(&InventoryGrant {
        profile_id: owner.id.clone(),
        item: InventoryItem::SetPack,
        key: "Core".to_string(),
        delta: 2,
        reason: EconomyReason::TokenBar,
        reference: None,
        dev: false,
        at: now_ms(),
    })
    .await
    .expect("the grant")
    .expect("a grant the inventory takes");
    tx.commit().await.expect("the commit");
}

/// `owner` holds the quests `win-3` and `play-3`, none due soon.
async fn hold_quests(app: &App, owner: &Account) {
    let mut tx = app.db.begin(Some(&owner.id)).await.expect("a transaction");
    tx.economy_quests_set_next_due(&owner.id, Some(now_ms() + 86_400_000)).await.expect("the schedule");
    for quest_id in ["win-3", "play-3"] {
        let arrived = tx
            .economy_quests_change(&QuestGrant {
                profile_id: owner.id.clone(),
                quest_id: quest_id.to_string(),
                change: QuestChange::Arrived,
                progress: 0,
                reason: EconomyReason::Dev,
                reference: None,
                dev: true,
                at: now_ms(),
            })
            .await
            .expect("the arrival");
        assert!(arrived, "{quest_id}");
    }
    tx.commit().await.expect("the commit");
}

fn filled(path: &str) -> String {
    path.split('/')
        .map(|segment| if segment.starts_with(':') { uuid(77) } else { segment.to_string() })
        .collect::<Vec<_>>()
        .join("/")
}

#[tokio::test]
async fn r7858002_a_token_on_every_person_route_is_403_bot_forbidden() {
    let (app, owner) = bot_app().await;
    let token = mint_bot(&app, &owner, &BotScope::ALL.map(scope_name)).await;
    let mut walked = 0;
    for (method, path, auth, _) in ROUTES {
        if !matches!(auth, AuthLevel::User | AuthLevel::Active | AuthLevel::ActiveOrGuest) {
            continue;
        }
        let (status, _, body) = bot_call(&app, method, &filled(path), &token, json!({}), None).await;
        assert_eq!(status, 403, "{method} {path}: {body}");
        assert!(code_is(&body, "bot_forbidden"), "{method} {path}: {body}");
        walked += 1;
    }
    assert!(walked > 100, "the walk reached {walked} person routes");
}

#[test]
fn r7858002_no_bot_scope_reaches_a_route_off_the_allowed_list() {
    let mut reachable: Vec<(&str, &str)> = ROUTES
        .iter()
        .filter(|(_, _, auth, _)| matches!(auth, AuthLevel::Bot(_)))
        .map(|(method, path, _, _)| (*method, *path))
        .collect();
    reachable.sort_unstable();
    let mut allowed = BOT_ROUTES.to_vec();
    allowed.sort_unstable();
    assert_eq!(reachable, allowed);
    for (method, path) in &reachable {
        let words: Vec<&str> = path.split(['/', '-', '_']).collect();
        for never in NEVER {
            assert!(!words.contains(&never), "{method} {path} reaches `{never}`");
        }
    }
}

#[tokio::test]
async fn r7858002_me_answers_with_account_read_and_403_without() {
    let (app, owner) = bot_app().await;
    let me = assert_scoped(&app, &owner, BOT_ROUTES[0], BotScope::AccountRead, Value::Null, None).await;
    assert_eq!(me["profileId"], json!(owner.id));
}

#[tokio::test]
async fn r7858002_collection_answers_with_account_read_and_403_without() {
    let (app, owner) = bot_app().await;
    let mine = assert_scoped(&app, &owner, BOT_ROUTES[1], BotScope::AccountRead, Value::Null, None).await;
    assert_eq!(mine["catalogVersion"], json!(app.catalog.version));
    assert!(mine["cards"].is_array(), "{mine}");
}

#[tokio::test]
async fn r7858002_wallet_answers_with_account_read_and_403_without() {
    let (app, owner) = bot_app().await;
    give_pack(&app, &owner).await;
    let wallet = assert_scoped(&app, &owner, BOT_ROUTES[2], BotScope::AccountRead, Value::Null, None).await;
    assert!(wallet["jlore"].is_i64(), "{wallet}");
    assert_eq!(wallet["unopened"], json!([{ "pack": "Core", "count": 2 }]));
}

#[tokio::test]
async fn r7858002_quests_answers_with_account_read_and_403_without() {
    let (app, owner) = bot_app().await;
    hold_quests(&app, &owner).await;
    let quests = assert_scoped(&app, &owner, BOT_ROUTES[3], BotScope::AccountRead, Value::Null, None).await;
    assert!(!quests["quests"].as_array().expect("the quests").is_empty(), "{quests}");
    assert!(quests["replacesLeft"].is_i64(), "{quests}");
}

#[tokio::test]
async fn r7858002_quest_replace_answers_with_economy_write_and_403_without() {
    let (app, owner) = bot_app().await;
    hold_quests(&app, &owner).await;
    let reader = mint_bot(&app, &owner, &["account:read"]).await;
    let (_, _, quests) = bot_call(&app, "GET", "/api/bot/v1/quests", &reader, Value::Null, None).await;
    let quest_id = quests["quests"][0]["questId"].as_str().expect("a held quest").to_string();
    let path = format!("/api/bot/v1/quests/{quest_id}/replace");
    let writer = mint_bot(&app, &owner, &["economy:write"]).await;
    let (status, _, body) = bot_call(&app, "POST", &path, &writer, json!({}), None).await;
    assert_eq!(status, 400, "a spend needs its key: {body}");
    let key = uuid(500);
    let answer =
        assert_scoped(&app, &owner, ("POST", &path), BotScope::EconomyWrite, json!({}), Some(&key)).await;
    assert_eq!(answer["replacesLeft"], json!(0), "{answer}");
    let (status, _, again) = bot_call(&app, "POST", &path, &writer, json!({}), Some(&key)).await;
    assert_eq!((status, again), (200, answer), "the key replays its answer");
}

#[tokio::test]
async fn r7858002_decks_answers_with_account_read_and_403_without() {
    let (app, owner) = bot_app().await;
    let decks = assert_scoped(&app, &owner, BOT_ROUTES[5], BotScope::AccountRead, Value::Null, None).await;
    assert_eq!(decks["decks"], json!([]));
}

#[tokio::test]
async fn r7858002_deck_put_answers_with_decks_write_and_403_without() {
    let (app, owner) = bot_app().await;
    let path = format!("/api/bot/v1/decks/{}", uuid(300));
    let body = json!({ "name": "Bot deck", "cards": [], "catalogVersion": app.catalog.version });
    let deck = assert_scoped(&app, &owner, ("PUT", &path), BotScope::DecksWrite, body, None).await;
    assert_eq!((deck["id"].clone(), deck["name"].clone()), (json!(uuid(300)), json!("Bot deck")));
    let listed = api_expect(200, &app, "GET", "/api/decks", &owner.token, Value::Null).await;
    assert_eq!(listed["decks"][0]["id"], json!(uuid(300)), "the person's own list holds it");
}

#[tokio::test]
async fn r7858002_trios_answers_with_account_read_and_403_without() {
    let (app, owner) = bot_app().await;
    let trios = assert_scoped(&app, &owner, BOT_ROUTES[7], BotScope::AccountRead, Value::Null, None).await;
    assert_eq!(trios["trios"], json!([]));
}

#[tokio::test]
async fn r7858002_trio_put_answers_with_decks_write_and_403_without() {
    let (app, owner) = bot_app().await;
    let path = format!("/api/bot/v1/trios/{}", uuid(400));
    let body = json!({ "name": "Bot trio", "deckIds": [null, null, null] });
    let trio = assert_scoped(&app, &owner, ("PUT", &path), BotScope::DecksWrite, body, None).await;
    assert_eq!(trio["deckIds"], json!([null, null, null]));
}

#[tokio::test]
async fn r7858002_pack_open_answers_with_economy_write_and_403_without() {
    let (app, owner) = bot_app().await;
    give_pack(&app, &owner).await;
    let body = json!({ "pack": "Core" });
    let key = uuid(600);
    let opened = assert_scoped(&app, &owner, BOT_ROUTES[9], BotScope::EconomyWrite, body, Some(&key)).await;
    assert_eq!((opened["pack"].clone(), opened["unopened"].clone()), (json!("Core"), json!(1)));
    let writer = mint_bot(&app, &owner, &["economy:write"]).await;
    let (status, _, refused) =
        bot_call(&app, "POST", BOT_ROUTES[9].1, &writer, json!({ "pack": "Core" }), None).await;
    assert_eq!(status, 400, "a spend needs its key: {refused}");
}

#[tokio::test]
async fn facade_ledger_rows_record_the_token_id() {
    let (app, owner) = bot_app().await;
    give_pack(&app, &owner).await;
    let token = mint_bot(&app, &owner, &["economy:write"]).await;
    let token_id = fake(&app).lock().await.tables.bot_tokens[0].id.clone();
    let (status, _, body) =
        bot_call(&app, "POST", BOT_ROUTES[9].1, &token, json!({ "pack": "Core" }), Some(&uuid(700))).await;
    assert_eq!(status, 200, "{body}");
    api_expect(200, &app, "POST", "/api/packs/open", &owner.token, json!({ "pack": "Core" })).await;

    let mut tx = app.db.begin(Some(&owner.id)).await.expect("a transaction");
    let rows = tx.bot_tokens_ledger_rows(&token_id).await.expect("the rows");
    let ledger = tx.economy_ledger_get(&owner.id).await.expect("the ledger");
    tx.commit().await.expect("the commit");
    let inventory = rows.iter().find(|(table, _)| table == "inventory_grants").map(|(_, n)| *n);
    let opened_by_hand = ledger.inventory.iter().filter(|row| row.delta == -1).count() as i64;
    assert_eq!((opened_by_hand, inventory), (2, Some(1)), "only the token's opening: {rows:?}");
    assert!(rows.iter().any(|(table, _)| table == "collection_grants"), "{rows:?}");
}
