//! The Shop's featured section and hero bundles (`src/economy/shop.rs`, SPEC §14.6, #10042). The clock is paused, so
//! the featured items stand still while a test reads them.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::api::http::AuthLevel;
use jackioh_server::app::{self, App};
use jackioh_server::config::{BUNDLE_PRICE_PERCENT, COSMETIC_PRICES_JLORE, FEATURED_PERIOD_DAYS, MS_PER_DAY};
use jackioh_server::cosmetics::{FLEET_CAPSTONE, JLORIOUS_CARD_BACK, shipped};
use jackioh_server::economy::idempotency::{RequestKey, Spent};
use jackioh_server::economy::shop::buy_featured_once;
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason};
use jackioh_shared::economy::shop::{Featured, ForSale, featured_at, price_of};

use crate::support::common::{
    PROFILE, api_expect, assert_busy, everything, full, fund, hold_turns, to, until_claims,
};
use crate::support::deps::{add_user, call, call_with_key, empty_test_app};
use crate::support::store::{advance, fake, uuid};

const FEATURED: &str = "/api/shop/featured";
const BUNDLE: &str = "/api/shop/bundle";
const ROUTES: [(&str, &str); 3] = [("GET", "/api/shop"), ("POST", FEATURED), ("POST", BUNDLE)];

/// King Wagtoggle's bundle: a Legendary hero, an Epic picture, a Legendary frame and a Legendary emote.
const WAGTOGGLE: [&str; 4] = ["portrait-wagtoggle", "picture-crown", "frame-embers", "emote-wagtoggle-roar"];

async fn setup() -> (Arc<App>, String) {
    let app = empty_test_app().await;
    fake(&app).lock().await.seed_profile(json!({ "id": PROFILE, "userId": "u1", "status": "active" }));
    let token = add_user(&app, "u1", "p1@example.test", true);
    (app, token)
}

fn featured() -> Featured {
    featured_at(&shipped().expect("the registry"), app::now_ms())
}

fn first_featured() -> ForSale {
    featured().items.into_iter().next().expect("a featured hero")
}

fn in_bundle(by_name: i64) -> i64 {
    by_name * BUNDLE_PRICE_PERCENT / 100
}

fn wagtoggle_price() -> i64 {
    3 * in_bundle(COSMETIC_PRICES_JLORE.legendary) + in_bundle(COSMETIC_PRICES_JLORE.epic)
}

/// Gives the account a cosmetic a pack granted it.
async fn give(app: &App, cosmetic_id: &str) {
    let mut tx = app.db.begin(Some(PROFILE)).await.expect("a transaction");
    let granted = tx
        .economy_cosmetics_grant(&CosmeticGrant {
            profile_id: PROFILE.to_string(),
            card_id: None,
            cosmetic_id: cosmetic_id.to_string(),
            delta: 1,
            reason: EconomyReason::PackOpen,
            reference: None,
            dev: false,
            at: app::now_ms(),
        })
        .await
        .expect("the grant");
    assert!(granted, "{cosmetic_id} was already owned");
    tx.commit().await.expect("the commit");
}

/// Each row the Shop wrote: a Jlore row's delta and a cosmetic row's id, with their `ref`.
async fn shop_rows(app: &App) -> (Vec<(i64, String)>, Vec<(String, String)>) {
    let mut tx = app.db.begin(Some(PROFILE)).await.expect("a transaction");
    let ledger = tx.economy_ledger_get(PROFILE).await.expect("the ledger");
    tx.commit().await.expect("the commit");
    (
        ledger
            .jlore
            .into_iter()
            .filter(|row| to(&row.reason) == json!("shop"))
            .map(|row| (row.delta, row.reference.unwrap_or_default()))
            .collect(),
        ledger
            .cosmetics
            .into_iter()
            .filter(|row| row.reason == EconomyReason::Shop)
            .map(|row| (row.cosmetic_id, row.reference.unwrap_or_default()))
            .collect(),
    )
}

/// A purchase refused with `status`, the message holding `words`, that changed nothing the account has.
async fn refused(app: &Arc<App>, token: &str, path: &str, body: Value, status: u16, words: &str) {
    let before = everything(app).await;
    let answer = api_expect(status, app, "POST", path, token, body).await;
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains(words), "{path}: {answer}");
    assert_eq!(everything(app).await, before, "{path}: a refusal writes nothing");
}

#[tokio::test(start_paused = true)]
async fn r10042001_the_shop_answers_what_is_featured_and_bundled_for_the_caller() {
    let (app, token) = setup().await;
    fund(&app, 5).await;
    let hero = first_featured();
    give(&app, &hero.cosmetic_id).await;
    let body = api_expect(200, &app, "GET", "/api/shop", &token, Value::Null).await;
    assert_eq!(body["jlore"], json!(5));
    let items = featured().items;
    let shown: Vec<Value> = items
        .iter()
        .map(|item| json!({ "cosmeticId": item.cosmetic_id, "price": item.price, "owned": *item == hero }))
        .collect();
    assert_eq!(body["featured"], json!(shown));
    let ends = body["endsInMs"].as_i64().expect("a length of time");
    assert!(ends > 0 && ends <= FEATURED_PERIOD_DAYS * MS_PER_DAY, "{ends}");
    assert_eq!(body["prices"], to(&COSMETIC_PRICES_JLORE));
    assert_eq!(
        (body["bundlePercent"].clone(), body["periodDays"].clone()),
        (json!(BUNDLE_PRICE_PERCENT), json!(FEATURED_PERIOD_DAYS))
    );
    let bundle = body["bundles"]
        .as_array()
        .and_then(|all| all.iter().find(|bundle| bundle["bundleId"] == json!("bundle-wagtoggle")))
        .expect("King Wagtoggle's bundle");
    assert_eq!(bundle["pieces"].as_array().map(Vec::len), Some(WAGTOGGLE.len()));
}

#[tokio::test(start_paused = true)]
async fn r10042001_buys_a_featured_cosmetic() {
    let (app, token) = setup().await;
    for item in featured().items {
        fund(&app, item.price).await;
        let body =
            api_expect(200, &app, "POST", FEATURED, &token, json!({ "cosmeticId": item.cosmetic_id })).await;
        assert_eq!(body, json!({ "jlore": 0, "granted": [item.cosmetic_id] }));
    }
    let bought = featured().items;
    let (spends, grants) = shop_rows(&app).await;
    assert_eq!(spends, bought.iter().map(|item| (-item.price, item.cosmetic_id.clone())).collect::<Vec<_>>());
    assert_eq!(
        grants,
        bought.iter().map(|item| (item.cosmetic_id.clone(), item.cosmetic_id.clone())).collect::<Vec<_>>()
    );
    let owned = everything(&app).await["state"]["cosmetics"]["account"].clone();
    for item in &bought {
        assert!(owned.as_array().expect("the cosmetics").contains(&json!(item.cosmetic_id)), "{owned}");
    }
}

#[tokio::test(start_paused = true)]
async fn r10042001_refuses_an_owned_an_unfeatured_and_an_earned_only_cosmetic() {
    let (app, token) = setup().await;
    fund(&app, 100_000).await;
    let hero = first_featured();
    give(&app, &hero.cosmetic_id).await;
    let buy = |id: &str| json!({ "cosmeticId": id });
    refused(&app, &token, FEATURED, buy(&hero.cosmetic_id), 409, "already owned").await;

    let items = featured().items;
    let registry = shipped().expect("the registry");
    let elsewhere = registry
        .iter()
        .find(|cosmetic| {
            price_of(cosmetic).is_some() && !items.iter().any(|item| item.cosmetic_id == cosmetic.id)
        })
        .expect("a sellable cosmetic that is not featured");
    refused(&app, &token, FEATURED, buy(&elsewhere.id), 409, "no longer featured").await;

    for id in [
        JLORIOUS_CARD_BACK,
        FLEET_CAPSTONE,
        "card-back-qed",
        "portrait-vanilla",
        "table-wood",
        "foil-cracked-ice",
        "no-such-cosmetic",
    ] {
        refused(&app, &token, FEATURED, buy(id), 400, "no cosmetic for sale").await;
    }
    refused(&app, &token, FEATURED, json!({}), 400, "cosmeticId").await;

    // Too little Jlore, by one.
    let (app, token) = setup().await;
    fund(&app, hero.price - 1).await;
    refused(&app, &token, FEATURED, buy(&hero.cosmetic_id), 409, "not enough Jlore").await;
}

#[tokio::test(start_paused = true)]
async fn r10042001_a_retry_after_the_section_changed_replays() {
    let (app, _) = setup().await;
    let registry = shipped().expect("the registry");
    let hero = first_featured();
    fund(&app, 2 * hero.price).await;
    let key = |n: u32| RequestKey { key: uuid(n), route: FEATURED, body_hash: "0".repeat(64) };
    let first = key(10042101);
    let bought = buy_featured_once(&app, PROFILE, &registry, &hero.cosmetic_id, Some(&first))
        .await
        .and_then(Spent::now)
        .expect("the purchase");
    let after = everything(&app).await;

    advance(FEATURED_PERIOD_DAYS * MS_PER_DAY).await;
    assert_ne!(first_featured(), hero, "the section changed");
    match buy_featured_once(&app, PROFILE, &registry, &hero.cosmetic_id, Some(&first)).await {
        Ok(Spent::Before { status, body }) => assert_eq!((status, body), (200, to(&bought))),
        other => panic!("the retry did not replay: {other:?}"),
    }
    let late = buy_featured_once(&app, PROFILE, &registry, &hero.cosmetic_id, Some(&key(10042102))).await;
    assert_eq!(late.expect_err("no longer featured").status(), 409);
    assert_eq!(everything(&app).await, after);
}

#[tokio::test(start_paused = true)]
async fn r10042001_two_tabs_charge_once() {
    for keyed in [true, false] {
        for (path, body, price) in [
            (FEATURED, json!({ "cosmeticId": first_featured().cosmetic_id }), first_featured().price),
            (BUNDLE, json!({ "bundleId": "bundle-wagtoggle" }), wagtoggle_price()),
        ] {
            let (app, token) = setup().await;
            fund(&app, 3 * price).await;
            let tab = |n: u32| {
                let (app, token, body) = (Arc::clone(&app), token.clone(), body.clone());
                async move {
                    if keyed {
                        call_with_key(&app, "POST", path, Some(&token), body, &uuid(n)).await
                    } else {
                        call(&app, "POST", path, Some(&token), body).await
                    }
                }
            };
            let (one, two) = tokio::join!(tab(10042201), tab(10042202));
            let mut statuses = [one.0, two.0];
            statuses.sort_unstable();
            assert_eq!(statuses, [200, 409], "{path}, keyed {keyed}: {} {}", one.2, two.2);
            assert_eq!(everything(&app).await["state"]["jlore"], json!(2 * price), "{path}, keyed {keyed}");
            assert_eq!(shop_rows(&app).await.0.len(), 1);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn r10042002_a_bundle_partly_owned_charges_and_grants_the_rest() {
    let (app, token) = setup().await;
    give(&app, WAGTOGGLE[2]).await;
    let price = wagtoggle_price() - in_bundle(COSMETIC_PRICES_JLORE.legendary);
    fund(&app, price + 3).await;
    let body = api_expect(200, &app, "POST", BUNDLE, &token, json!({ "bundleId": "bundle-wagtoggle" })).await;
    let rest = [WAGTOGGLE[0], WAGTOGGLE[1], WAGTOGGLE[3]];
    assert_eq!(body, json!({ "jlore": 3, "granted": rest }));
    let reference = "bundle-wagtoggle".to_string();
    assert_eq!(
        shop_rows(&app).await,
        (
            vec![(-price, reference.clone())],
            rest.iter().map(|id| ((*id).to_string(), reference.clone())).collect()
        )
    );
}

#[tokio::test(start_paused = true)]
async fn r10042002_a_bundle_owned_in_full_is_refused() {
    let (app, token) = setup().await;
    fund(&app, 100_000).await;
    for id in WAGTOGGLE {
        give(&app, id).await;
    }
    let body = json!({ "bundleId": "bundle-wagtoggle" });
    refused(&app, &token, BUNDLE, body, 409, "already owned").await;
    refused(&app, &token, BUNDLE, json!({ "bundleId": "bundle-nobody" }), 400, "no bundle for sale").await;
    let view = api_expect(200, &app, "GET", "/api/shop", &token, Value::Null).await;
    let bundle = view["bundles"]
        .as_array()
        .and_then(|all| all.iter().find(|bundle| bundle["bundleId"] == json!("bundle-wagtoggle")))
        .expect("the bundle is still listed");
    assert_eq!(bundle["price"], json!(0));
    assert!(bundle["pieces"].as_array().expect("pieces").iter().all(|piece| piece["owned"] == json!(true)));
}

#[tokio::test(start_paused = true)]
async fn r10042002_too_little_jlore_writes_nothing() {
    let (app, token) = setup().await;
    fund(&app, wagtoggle_price() - 1).await;
    refused(&app, &token, BUNDLE, json!({ "bundleId": "bundle-wagtoggle" }), 409, "not enough Jlore").await;
}

#[tokio::test(start_paused = true)]
async fn r10042002_the_same_key_twice_buys_one_bundle() {
    let (app, token) = setup().await;
    fund(&app, 2 * wagtoggle_price()).await;
    let body = json!({ "bundleId": "bundle-wagtoggle" });
    let key = uuid(10042301);
    let (status, _, first) = call_with_key(&app, "POST", BUNDLE, Some(&token), body.clone(), &key).await;
    assert_eq!((status, &first["granted"]), (200, &json!(WAGTOGGLE)), "{first}");
    let after = everything(&app).await;
    let (status, _, again) = call_with_key(&app, "POST", BUNDLE, Some(&token), body, &key).await;
    assert_eq!((status, again), (200, first));
    assert_eq!(everything(&app).await, after);
}

#[tokio::test]
async fn r10042001_the_shop_s_routes_need_an_active_account_and_its_purchases_a_turn() {
    let (app, token) = setup().await;
    let declared: Vec<(&str, &str, bool)> = app::ROUTES
        .iter()
        .filter(|route| route.1.starts_with("/api/shop"))
        .map(|route| (route.0, route.1, matches!(route.2, AuthLevel::Active)))
        .collect();
    assert_eq!(declared, ROUTES.map(|(method, path)| (method, path, true)));
    for (method, path) in ROUTES {
        let (status, _, body) = call(&app, method, path, None, json!({})).await;
        assert_eq!(status, 401, "{method} {path}: {body}");
    }

    let release = hold_turns(&app, PROFILE, full()).await;
    for (path, body) in
        [(FEATURED, json!({ "cosmeticId": "x" })), (BUNDLE, json!({ "bundleId": "bundle-wagtoggle" }))]
    {
        let (status, _, answer) = call(&app, "POST", path, Some(&token), body).await;
        assert_busy(status, &answer);
    }
    drop(release);
    until_claims(&app, PROFILE, 0).await;
}
