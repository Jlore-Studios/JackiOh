//! Cosmetics owned by account (`src/api/cosmetics.rs`, SPEC §14.2, R1313000, R1833000, #1833).

use std::sync::Arc;

use jackioh_server::api::http::AuthLevel;
use jackioh_server::app::{self, App};
use jackioh_server::cosmetics::{ANIMATED_ART_ID_PREFIX, CosmeticKind, shipped};
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason};
use serde_json::{Value, json};

use crate::support::common::profile_id_of;
use crate::support::deps::{call, test_app};

const TOKEN: &str = "e2e-token-p1";
const USER: &str = "e2e-p1";
const OTHER_TOKEN: &str = "e2e-token-p2";
const OTHER_USER: &str = "e2e-p2";
const PENDING_TOKEN: &str = "e2e-token-pending";

/// Grants `profile_id` the cosmetic `cosmetic_id`, on `card_id` or the account (`None`), as a dev grant.
async fn own(app: &App, profile_id: &str, card_id: Option<&str>, cosmetic_id: &str) {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("a store transaction");
    let granted = tx
        .economy_cosmetics_grant(&CosmeticGrant {
            profile_id: profile_id.to_owned(),
            card_id: card_id.map(str::to_owned),
            cosmetic_id: cosmetic_id.to_owned(),
            delta: 1,
            reason: EconomyReason::Dev,
            reference: None,
            dev: true,
            at: app::now_ms(),
        })
        .await
        .expect("economy.cosmetics.grant");
    tx.commit().await.expect("commit");
    assert!(granted, "{cosmetic_id} was not owned before");
}

async fn get(app: &Arc<App>, bearer: Option<&str>) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", "/api/cosmetics", bearer, Value::Null).await;
    (status, body)
}

#[test]
fn r1313000_the_route_is_one_active_get() {
    let routes: Vec<(String, bool)> = app::ROUTES
        .iter()
        .filter(|(_, path, _, _)| *path == "/api/cosmetics")
        .map(|(method, path, auth, _)| (format!("{method} {path}"), matches!(auth, AuthLevel::Active)))
        .collect();
    assert_eq!(routes, vec![("GET /api/cosmetics".to_owned(), true)]);
}

#[tokio::test]
async fn r1313000_get_api_cosmetics_answers_the_callers_own_and_nobody_elses() {
    let app = test_app().await;
    let profile = profile_id_of(&app, USER).await;
    let other = profile_id_of(&app, OTHER_USER).await;
    own(&app, &profile, Some("core-008"), "full-art-mr-vanilla").await;
    own(&app, &profile, None, "table-felt").await;
    own(&app, &other, Some("core-004"), "full-art-gary-the-gambler").await;
    own(&app, &other, None, "field-rain").await;

    assert_eq!(
        get(&app, Some(TOKEN)).await,
        (
            200,
            json!({ "cards": [{ "cardId": "core-008", "cosmeticId": "full-art-mr-vanilla" }], "account": ["table-felt"] })
        )
    );
    assert_eq!(
        get(&app, Some(OTHER_TOKEN)).await,
        (
            200,
            json!({ "cards": [{ "cardId": "core-004", "cosmeticId": "full-art-gary-the-gambler" }], "account": ["field-rain"] })
        )
    );
    // A query naming another profile changes nothing: the profile is the verified token's.
    let (status, _, body) =
        call(&app, "GET", &format!("/api/cosmetics?profileId={other}"), Some(TOKEN), Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(body["cards"][0]["cosmeticId"], "full-art-mr-vanilla");
}

#[tokio::test]
async fn r1313000_get_api_cosmetics_refuses_a_signed_out_caller() {
    let app = test_app().await;
    let (status, body) = get(&app, None).await;
    assert_eq!(status, 401, "{body}");
    // An active account that owns nothing past the starter cosmetics reads two empty lists, and a
    // pending one is turned away like every active route turns it.
    assert_eq!(get(&app, Some(TOKEN)).await, (200, json!({ "cards": [], "account": [] })));
    assert_eq!(get(&app, Some(PENDING_TOKEN)).await.0, 403);
}

#[tokio::test]
async fn r1833000_an_existing_account_owns_none_of_the_36() {
    let app = test_app().await;
    let profile = profile_id_of(&app, USER).await;
    own(&app, &profile, Some("core-008"), "full-art-mr-vanilla").await;
    own(&app, &profile, None, "portrait-gary").await;
    // #1833's 36: the picked kinds' entries that are neither a default nor a starter (R1833000), aside from
    // #2755's Jlorious card back (R2755000) and #3335's earned-only ones (R3335002).
    let new: Vec<String> = shipped()
        .expect("the shipped registry")
        .into_iter()
        .filter(|cosmetic| {
            CosmeticKind::PICKED.contains(&cosmetic.kind)
                && !cosmetic.default
                && !cosmetic.starter
                && !cosmetic.earned_only()
        })
        .map(|cosmetic| cosmetic.id)
        .collect();
    assert_eq!(new.len(), 36);

    let (status, body) = get(&app, Some(TOKEN)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!({ "cards": [{ "cardId": "core-008", "cosmeticId": "full-art-mr-vanilla" }], "account": ["portrait-gary"] })
    );
    let listed = body.to_string();
    for id in &new {
        assert!(!listed.contains(&format!("\"{id}\"")), "{id} is owned");
    }
    let (status, body) = get(&app, Some(OTHER_TOKEN)).await;
    assert_eq!((status, body), (200, json!({ "cards": [], "account": [] })));
}

#[tokio::test]
async fn r2655000_an_existing_account_owns_none_of_the_57() {
    let app = test_app().await;
    let profile = profile_id_of(&app, USER).await;
    own(&app, &profile, Some("core-008"), "full-art-mr-vanilla").await;
    // #2655's 57: every full art but the six portrait cards' Epics and #2715's Animated arts, none a default
    // or a starter (R2655000).
    let new: Vec<String> = shipped()
        .expect("the shipped registry")
        .into_iter()
        .filter(|cosmetic| cosmetic.kind == CosmeticKind::FullArt)
        .filter(|cosmetic| !cosmetic.default && !cosmetic.starter)
        .map(|cosmetic| cosmetic.id)
        .filter(|id| !id.starts_with(ANIMATED_ART_ID_PREFIX))
        .filter(|id| {
            ![
                "full-art-big-d-fender",
                "full-art-gary-the-gambler",
                "full-art-mr-vanilla",
                "full-art-tempo-timmy",
                "full-art-duplicating-felinors",
                "full-art-jlockeed-shredder-10",
            ]
            .contains(&id.as_str())
        })
        .collect();
    assert_eq!(new.len(), 57);

    // Nothing grants them: the account reads what it was given, and none of the 57.
    let (status, body) = get(&app, Some(TOKEN)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!({ "cards": [{ "cardId": "core-008", "cosmeticId": "full-art-mr-vanilla" }], "account": [] })
    );
    let listed = body.to_string();
    for id in &new {
        assert!(!listed.contains(&format!("\"{id}\"")), "{id} is owned");
    }
    let (status, body) = get(&app, Some(OTHER_TOKEN)).await;
    assert_eq!((status, body), (200, json!({ "cards": [], "account": [] })));
}

#[tokio::test]
async fn r2715000_an_existing_account_owns_none_of_the_21() {
    let app = test_app().await;
    let profile = profile_id_of(&app, USER).await;
    own(&app, &profile, Some("core-008"), "full-art-mr-vanilla").await;
    own(&app, &profile, Some("core-008"), "full-art-mr-vanilla-signed").await;
    // #2715's 21: one Animated art on each full-art card, none a default or a starter (R2715000).
    let new: Vec<String> = shipped()
        .expect("the shipped registry")
        .into_iter()
        .filter(|cosmetic| cosmetic.kind == CosmeticKind::FullArt)
        .filter(|cosmetic| cosmetic.id.starts_with(ANIMATED_ART_ID_PREFIX))
        .inspect(|cosmetic| assert!(!cosmetic.default && !cosmetic.starter, "{}", cosmetic.id))
        .map(|cosmetic| cosmetic.id)
        .collect();
    assert_eq!(new.len(), 21);

    // Nothing grants them: the account reads what it was given, and none of the 21.
    let (status, body) = get(&app, Some(TOKEN)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!({ "cards": [
            { "cardId": "core-008", "cosmeticId": "full-art-mr-vanilla" },
            { "cardId": "core-008", "cosmeticId": "full-art-mr-vanilla-signed" },
        ], "account": [] })
    );
    let listed = body.to_string();
    for id in &new {
        assert!(!listed.contains(&format!("\"{id}\"")), "{id} is owned");
    }
    let (status, body) = get(&app, Some(OTHER_TOKEN)).await;
    assert_eq!((status, body), (200, json!({ "cards": [], "account": [] })));
}

#[tokio::test]
async fn r2725000_r2940000_r2942000_r2943000_r2944000_r3017000_an_existing_account_owns_none_of_the_versions_and_augments()
 {
    let app = test_app().await;
    let profile = profile_id_of(&app, USER).await;
    own(&app, &profile, Some("core-008"), "full-art-mr-vanilla-signed").await;
    own(&app, &profile, Some("core-008"), "animated-mr-vanilla").await;
    // #2725's three (R2725000), #2940's three (R2940000), #2942's three (R2942000), #2943's two (R2943000),
    // #2944's two (R2944000), #3015's fifteen levels (R3015000) and #3017's twelve (R3017000).
    let new: Vec<String> = shipped()
        .expect("the shipped registry")
        .into_iter()
        .filter(|cosmetic| matches!(cosmetic.kind, CosmeticKind::Version | CosmeticKind::Augment))
        .inspect(|cosmetic| assert!(!cosmetic.default && !cosmetic.starter, "{}", cosmetic.id))
        .map(|cosmetic| cosmetic.id)
        .collect();
    assert_eq!(
        new,
        [
            "version-full-art",
            "augment-animated",
            "augment-signature",
            "version-alt-art",
            "version-sketch",
            "version-alt-full-art",
            "version-extended-art",
            "version-pixel",
            "version-comic",
            "version-set-showcase",
            "version-out-of-frame",
            "version-immersive",
            "version-prismatic",
            "version-animated",
            "version-full-art-animated",
            "version-full-art-signed",
            "version-alt-full-art-animated",
            "version-alt-full-art-signed",
            "version-sketch-full-art",
            "version-sketch-full-art-animated",
            "version-sketch-full-art-signed",
            "version-extended-art-animated",
            "version-pixel-animated",
            "version-comic-animated",
            "version-set-showcase-animated",
            "version-out-of-frame-animated",
            "version-immersive-animated",
            "version-prismatic-animated",
            "version-night",
            "version-night-animated",
            "version-neon",
            "version-neon-animated",
            "version-watercolor",
            "version-watercolor-animated",
            "version-stained-glass",
            "version-stained-glass-animated",
            "version-woodcut",
            "version-woodcut-animated",
            "version-tarot",
            "version-tarot-animated",
        ]
    );

    // Nothing in the server grants them: the account reads what it was given, and none of the forty, even
    // those
    // its retired full arts count as owning (R2725002, R3015006), read where they are worn; only migration
    // 0083
    // wrote them as rows, once.
    let (status, body) = get(&app, Some(TOKEN)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!({ "cards": [
            { "cardId": "core-008", "cosmeticId": "animated-mr-vanilla" },
            { "cardId": "core-008", "cosmeticId": "full-art-mr-vanilla-signed" },
        ], "account": [] })
    );
    let listed = body.to_string();
    for id in &new {
        assert!(!listed.contains(&format!("\"{id}\"")), "{id} is owned");
    }
    let (status, body) = get(&app, Some(OTHER_TOKEN)).await;
    assert_eq!((status, body), (200, json!({ "cards": [], "account": [] })));
}

const FAVORITES: &str = "/api/cosmetics/favorites";

async fn put_favorites(app: &Arc<App>, body: Value) -> (u16, Value) {
    let (status, _, answer) = call(app, "PUT", FAVORITES, Some(TOKEN), body).await;
    (status, answer)
}

async fn read_favorites(app: &Arc<App>, bearer: &str) -> Value {
    let (status, _, body) = call(app, "GET", FAVORITES, Some(bearer), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body["favorites"].clone()
}

#[tokio::test]
async fn r10043000_favorites_are_saved_and_read_back() {
    let app = test_app().await;
    let profile = profile_id_of(&app, USER).await;
    own(&app, &profile, None, "portrait-gary").await;
    // No setting was ever saved, so there is no row yet.
    assert_eq!(read_favorites(&app, TOKEN).await, json!({}));

    let heroes = json!(["portrait-gary", "portrait-vanilla"]);
    let (status, body) = put_favorites(&app, json!({ "kind": "portrait", "ids": heroes })).await;
    assert_eq!((status, body), (200, json!({ "kind": "portrait", "ids": heroes })));
    let tables = json!(["table-felt", "table-wood"]);
    assert_eq!(put_favorites(&app, json!({ "kind": "table", "ids": tables })).await.0, 200);
    assert_eq!(read_favorites(&app, TOKEN).await, json!({ "portrait": heroes, "table": tables }));
    assert_eq!(read_favorites(&app, OTHER_TOKEN).await, json!({}), "another account's");

    // A kind's list is replaced whole, and an empty one clears it.
    assert_eq!(put_favorites(&app, json!({ "kind": "table", "ids": ["table-wood"] })).await.0, 200);
    assert_eq!(put_favorites(&app, json!({ "kind": "portrait", "ids": [] })).await.0, 200);
    assert_eq!(read_favorites(&app, TOKEN).await, json!({ "table": ["table-wood"] }));
}

#[tokio::test]
async fn r10043000_an_unowned_favorite_is_refused_and_nothing_is_written() {
    let app = test_app().await;
    assert_eq!(put_favorites(&app, json!({ "kind": "cardBack", "ids": ["card-back-lacquer"] })).await.0, 200);
    let (status, body) = put_favorites(
        &app,
        json!({ "kind": "cardBack", "ids": ["card-back-starfield", "card-back-nebula"] }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"]["message"], "\"cardBack\" is a cosmetic this account does not own");
    assert_eq!(read_favorites(&app, TOKEN).await, json!({ "cardBack": ["card-back-lacquer"] }));
    let (status, _, _) = call(&app, "PUT", FAVORITES, None, json!({ "kind": "table", "ids": [] })).await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn r10043000_another_kind_or_a_repeat_is_400() {
    let app = test_app().await;
    for body in [
        json!({ "kind": "table", "ids": ["field-rain"] }),
        json!({ "kind": "table", "ids": ["table-felt", "table-felt"] }),
        json!({ "kind": "table", "ids": ["table-nobody"] }),
        json!({ "kind": "table", "ids": "table-felt" }),
        json!({ "kind": "table", "ids": [1] }),
        json!({ "kind": "table" }),
        json!({ "kind": "foil", "ids": [] }),
        json!({ "kind": "profilePicture", "ids": [] }),
        json!({ "ids": [] }),
    ] {
        assert_eq!(put_favorites(&app, body.clone()).await.0, 400, "{body}");
    }
    assert_eq!(read_favorites(&app, TOKEN).await, json!({}));
}
