//! Player settings on account (`src/api/settings.rs`, SPEC §9.1, R633, R634).
//! Authorization, request validation, monotonic updates, and clock handling.

use std::sync::Arc;
use std::time::Duration;

use jackioh_server::app::App;
use jackioh_server::config::{
    PLAYER_SETTINGS_BYTES_MAX, PLAYER_SETTINGS_GROUPS_MAX, PLAYER_SETTINGS_KEYS_MAX,
    PLAYER_SETTINGS_NAME_MAX_LENGTH, PLAYER_SETTINGS_TEXT_MAX_LENGTH,
};
use serde_json::{Map, Value, json};

use crate::support::common::{count, profile_id_of, wall_ms};
use crate::support::deps::{call, test_app};
use crate::support::store::{from, q};

const TOKEN: &str = "e2e-token-p1";
const USER: &str = "e2e-p1";
const OTHER_TOKEN: &str = "e2e-token-p2";
const OTHER_USER: &str = "e2e-p2";
const PENDING_TOKEN: &str = "e2e-token-pending";
const PENDING_USER: &str = "e2e-pending";

const PAST_SAFE_INTEGER: i64 = 9_007_199_254_740_993;

struct Fixture {
    app: Arc<App>,
    profile: String,
    other: String,
    pending: String,
}

async fn setup() -> Fixture {
    let app = test_app().await;
    let profile = profile_id_of(&app, USER).await;
    let other = profile_id_of(&app, OTHER_USER).await;
    let pending = profile_id_of(&app, PENDING_USER).await;
    Fixture { app, profile, other, pending }
}

fn object(entries: impl IntoIterator<Item = (String, Value)>) -> Value {
    Value::Object(entries.into_iter().collect::<Map<String, Value>>())
}

fn is_match(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => {
            expected.iter().all(|(key, value)| actual.get(key).is_some_and(|held| is_match(held, value)))
        }
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() == expected.len()
                && actual.iter().zip(expected).all(|(held, value)| is_match(held, value))
        }
        _ => actual == expected,
    }
}

async fn set_status(app: &App, profile_id: &str, status: &str) {
    q!(app, profiles_set_status(profile_id, from(json!(status))));
}

async fn stored(fixture: &Fixture) -> Vec<String> {
    let mut held = Vec::new();
    for profile_id in [&fixture.profile, &fixture.other, &fixture.pending] {
        let row = q!(fixture.app, player_settings_get(profile_id));
        if row.is_some() {
            held.push(profile_id.clone());
        }
    }
    held
}

async fn get(app: &Arc<App>, bearer: &str) -> (u16, Value) {
    let (status, _, body) = call(app, "GET", "/api/settings", Some(bearer), Value::Null).await;
    (status, body)
}

async fn put(app: &Arc<App>, body: Value, bearer: &str) -> (u16, Value) {
    let (status, _, body) = call(app, "PUT", "/api/settings", Some(bearer), body).await;
    (status, body)
}

fn settings_of(response: (u16, Value)) -> Value {
    let (status, body) = response;
    assert_eq!(status, 200, "{body}");
    body["settings"].clone()
}

mod r633_the_routes_an_active_account_and_only_about_itself {
    use super::*;

    #[tokio::test]
    async fn r633_declares_get_and_put_api_settings_both_active() {
        // GET and PUT exist, every other method on the path is the router's 404, and both turn a pending
        // account away, which a `user` route would not.
        let f = setup().await;
        assert_eq!(get(&f.app, TOKEN).await.0, 200);
        assert_eq!(put(&f.app, json!({ "groups": {} }), TOKEN).await.0, 200);
        for method in ["POST", "DELETE", "PATCH"] {
            let (status, _, body) = call(&f.app, method, "/api/settings", Some(TOKEN), json!({})).await;
            assert_eq!(status, 404, "{method} /api/settings");
            assert_eq!(body["error"]["code"], "not_found");
        }
        assert_eq!(get(&f.app, PENDING_TOKEN).await.0, 403);
        assert_eq!(put(&f.app, json!({ "groups": {} }), PENDING_TOKEN).await.0, 403);
    }

    #[tokio::test]
    async fn r633_refuses_a_caller_with_no_token_401_and_a_pending_or_banned_account_403_writing_nothing() {
        let f = setup().await;
        set_status(&f.app, &f.other, "banned").await;
        let (pending, banned) = (PENDING_TOKEN, OTHER_TOKEN);
        let body = json!({ "groups": { "audio": { "at": 1, "values": { "master": 0.5 } } } });

        let (no_token, _, _) = call(&f.app, "PUT", "/api/settings", None, body.clone()).await;
        assert_eq!(no_token, 401);
        for bearer in [pending, banned] {
            assert_eq!(get(&f.app, bearer).await.0, 403);
            assert_eq!(put(&f.app, body.clone(), bearer).await.0, 403);
        }
        assert!(stored(&f).await.is_empty());
    }

    #[tokio::test]
    async fn r633_r2615000_reads_an_account_with_no_settings_yet_as_none_and_writes_land_on_the_callers_own_row_only()
     {
        let f = setup().await;
        // R2615000: the answer is the groups alone; `allowSpectators` went with the setting.
        assert_eq!(settings_of(get(&f.app, TOKEN).await), json!({ "groups": {} }));

        // A body naming another profile changes nothing about whose row is written: the profile is the
        // verified token's.
        settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": 5, "values": { "master": 0.5 } } }, "profileId": f.other }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(
            settings_of(get(&f.app, TOKEN).await),
            json!({ "groups": { "audio": { "at": 5, "values": { "master": 0.5 } } } })
        );
        assert_eq!(settings_of(get(&f.app, OTHER_TOKEN).await), json!({ "groups": {} }));
        assert_eq!(stored(&f).await, std::slice::from_ref(&f.profile));
    }
}

mod r634_a_write_replaces_a_group_only_with_a_strictly_later_one {
    use super::*;

    #[tokio::test]
    async fn r634_a_later_group_replaces_the_stored_one_whole_an_older_or_tied_one_changes_nothing_the_answer_is_what_is_stored()
     {
        let f = setup().await;
        let t = wall_ms() - 60_000;
        settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": t, "values": { "master": 0.5, "muted": false } } } }),
                TOKEN,
            )
            .await,
        );

        let later = settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": t + 1000, "values": { "master": 0.9 } } } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(later["groups"]["audio"], json!({ "at": t + 1000, "values": { "master": 0.9 } }));

        let older = settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": t + 500, "values": { "master": 0.1 } } } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(older, later);
        let tied = settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": t + 1000, "values": { "master": 0.2 } } } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(tied, later);
        assert_eq!(settings_of(get(&f.app, TOKEN).await), later);
    }

    #[tokio::test]
    async fn r634_a_group_a_write_does_not_name_stays_and_one_write_can_win_one_group_and_lose_another() {
        let f = setup().await;
        let t = wall_ms() - 60_000;
        settings_of(
            put(
                &f.app,
                json!({
                    "groups": {
                        "gameplay": { "at": t + 100, "values": { "dragToPlay": false } },
                        "audio": { "at": t, "values": { "master": 0.4 } }
                    }
                }),
                TOKEN,
            )
            .await,
        );

        let merged = settings_of(
            put(
                &f.app,
                json!({
                    "groups": {
                        "audio": { "at": t + 200, "values": { "master": 0.7 } },
                        "gameplay": { "at": t, "values": { "dragToPlay": true } }
                    }
                }),
                TOKEN,
            )
            .await,
        );

        assert_eq!(merged["groups"]["audio"], json!({ "at": t + 200, "values": { "master": 0.7 } }));
        assert_eq!(merged["groups"]["gameplay"], json!({ "at": t + 100, "values": { "dragToPlay": false } }));
        let with_fx = settings_of(
            put(&f.app, json!({ "groups": { "fx": { "at": t, "values": { "speed": 2 } } } }), TOKEN).await,
        );
        let expected = json!({ "groups": { "audio": { "at": t + 200 }, "gameplay": { "at": t + 100 }, "fx": { "at": t } } });
        assert!(is_match(&with_fx, &expected), "{with_fx}");
        let unchanged = settings_of(put(&f.app, json!({ "groups": {} }), TOKEN).await);
        assert!(
            is_match(&unchanged, &json!({ "groups": { "audio": {}, "gameplay": {}, "fx": {} } })),
            "{unchanged}"
        );
    }

    #[tokio::test]
    async fn r634_takes_a_group_timed_after_the_servers_clock_as_made_now_so_a_clock_running_ahead_cannot_pin_it()
     {
        let f = setup().await;
        let before = wall_ms();
        let ahead = settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": before + 86_400_000, "values": { "master": 0.1 } } } }),
                TOKEN,
            )
            .await,
        );
        let after = wall_ms();
        let now = ahead["groups"]["audio"]["at"].as_i64().expect("a stored time");
        assert!((before..=after).contains(&now), "{now} is the server's now, between {before} and {after}");
        assert_eq!(ahead["groups"]["audio"], json!({ "at": now, "values": { "master": 0.1 } }));

        while wall_ms() <= now {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let device = wall_ms();
        let later = settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": device, "values": { "master": 0.8 } } } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(later["groups"]["audio"], json!({ "at": device, "values": { "master": 0.8 } }));
    }

    #[tokio::test]
    async fn r634_keeps_a_group_the_client_no_longer_has_and_hands_back_every_value_it_was_given() {
        let f = setup().await;
        let values = json!({ "on": true, "level": 0.25, "station": "lofi", "count": 3, "negative": -2 });
        let answer = settings_of(
            put(&f.app, json!({ "groups": { "old-store": { "at": 1, "values": values } } }), TOKEN).await,
        );
        assert_eq!(answer["groups"]["old-store"], json!({ "at": 1, "values": values }));
    }
}

mod r633_the_body_is_checked_before_anything_is_stored {
    use super::*;

    async fn refused(app: &Arc<App>, body: Value) -> Value {
        let (status, answer) = put(app, body, TOKEN).await;
        assert_eq!(status, 400, "{answer}");
        answer
    }

    #[tokio::test]
    async fn r633_refuses_a_body_whose_groups_are_not_an_object() {
        let f = setup().await;
        for body in [
            json!({}),
            json!({ "groups": null }),
            json!({ "groups": [] }),
            json!({ "groups": "audio" }),
            json!({ "groups": 1 }),
        ] {
            assert_eq!(refused(&f.app, body).await["error"]["code"], "bad_request");
        }
        assert!(stored(&f).await.is_empty());
    }

    #[tokio::test]
    async fn r633_refuses_a_group_whose_id_is_not_a_lower_case_slug_of_a_bounded_length() {
        let f = setup().await;
        let group = json!({ "at": 1, "values": {} });
        let too_long = "a".repeat(count(PLAYER_SETTINGS_NAME_MAX_LENGTH) + 1);
        for id in ["Audio", "a b", "1a", "-a", "a--b", "a-", "", too_long.as_str()] {
            refused(&f.app, json!({ "groups": object([(id.to_string(), group.clone())]) })).await;
        }
        let longest = "a".repeat(count(PLAYER_SETTINGS_NAME_MAX_LENGTH));
        let answer = settings_of(put(&f.app, json!({ "groups": object([(longest, group)]) }), TOKEN).await);
        assert!(answer["groups"].is_object(), "{answer}");
    }

    #[tokio::test]
    async fn r633_refuses_a_group_that_is_not_at_values_with_a_whole_millisecond_time() {
        let f = setup().await;
        for group in [
            json!(null),
            json!(1),
            json!([]),
            json!("x"),
            json!({}),
            json!({ "at": 1 }),
            json!({ "values": {} }),
            json!({ "at": "1", "values": {} }),
            json!({ "at": -1, "values": {} }),
            json!({ "at": 1.5, "values": {} }),
            json!({ "at": PAST_SAFE_INTEGER, "values": {} }),
            json!({ "at": 1, "values": [] }),
            json!({ "at": 1, "values": null }),
        ] {
            assert_eq!(
                refused(&f.app, json!({ "groups": { "audio": group } })).await["error"]["code"],
                "bad_request"
            );
        }
        assert!(stored(&f).await.is_empty());
    }

    #[tokio::test]
    async fn r633_refuses_values_that_are_not_flat_booleans_finite_numbers_and_short_texts_and_names_that_are_not_words()
     {
        let f = setup().await;
        let too_long = "x".repeat(count(PLAYER_SETTINGS_TEXT_MAX_LENGTH) + 1);
        for value in [json!(null), json!([]), json!({}), json!([1]), json!({ "a": 1 }), json!(too_long)] {
            refused(&f.app, json!({ "groups": { "audio": { "at": 1, "values": { "master": value } } } }))
                .await;
        }
        let long_name = "x".repeat(count(PLAYER_SETTINGS_NAME_MAX_LENGTH) + 1);
        for name in ["", "1a", "a b", "a-b", "a.b", "__proto__x!", long_name.as_str()] {
            let values = object([(name.to_string(), json!(1))]);
            refused(&f.app, json!({ "groups": { "audio": { "at": 1, "values": values } } })).await;
        }
        let longest = "x".repeat(count(PLAYER_SETTINGS_TEXT_MAX_LENGTH));
        let answer = settings_of(
            put(
                &f.app,
                json!({ "groups": { "audio": { "at": 1, "values": { "station": longest } } } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(answer["groups"]["audio"]["values"], json!({ "station": longest }));
    }

    #[tokio::test]
    async fn r633_refuses_more_groups_and_more_settings_in_a_group_than_an_account_holds() {
        let f = setup().await;
        let many = object(
            (0..count(PLAYER_SETTINGS_GROUPS_MAX) + 1)
                .map(|at| (format!("group-{at}"), json!({ "at": 1, "values": {} }))),
        );
        let message = refused(&f.app, json!({ "groups": many })).await["error"]["message"].clone();
        assert!(
            message.as_str().unwrap_or_default().contains(&PLAYER_SETTINGS_GROUPS_MAX.to_string()),
            "{message}"
        );
        let values =
            object((0..count(PLAYER_SETTINGS_KEYS_MAX) + 1).map(|at| (format!("k{at}"), json!(true))));
        let message = refused(&f.app, json!({ "groups": { "audio": { "at": 1, "values": values } } })).await
            ["error"]["message"]
            .clone();
        assert!(
            message.as_str().unwrap_or_default().contains(&PLAYER_SETTINGS_KEYS_MAX.to_string()),
            "{message}"
        );
        let fits = object((0..count(PLAYER_SETTINGS_KEYS_MAX)).map(|at| (format!("k{at}"), json!(true))));
        let answer = settings_of(
            put(&f.app, json!({ "groups": { "audio": { "at": 1, "values": fits } } }), TOKEN).await,
        );
        let held = answer["groups"]["audio"]["values"].as_object().map_or(0, Map::len);
        assert_eq!(held, count(PLAYER_SETTINGS_KEYS_MAX));
    }

    #[tokio::test]
    async fn r633_answers_a_result_past_the_accounts_caps_with_409_and_writes_nothing() {
        let f = setup().await;
        let filled = object(
            (0..count(PLAYER_SETTINGS_GROUPS_MAX))
                .map(|at| (format!("group-{at}"), json!({ "at": 1, "values": { "on": true } }))),
        );
        settings_of(put(&f.app, json!({ "groups": filled }), TOKEN).await);
        let (status, body) =
            put(&f.app, json!({ "groups": { "one-more": { "at": 1, "values": {} } } }), TOKEN).await;
        assert_eq!(status, 409, "{body}");
        assert_eq!(
            body["error"]["details"],
            json!({ "groups": PLAYER_SETTINGS_GROUPS_MAX, "bytes": PLAYER_SETTINGS_BYTES_MAX })
        );
        let held = settings_of(get(&f.app, TOKEN).await);
        assert!(held["groups"].get("one-more").is_none(), "{held}");
    }

    #[tokio::test]
    async fn r633_answers_a_result_past_the_byte_cap_with_409_and_a_group_already_held_can_still_be_replaced()
    {
        let f = setup().await;
        let text = "x".repeat(count(PLAYER_SETTINGS_TEXT_MAX_LENGTH));
        let wide = |prefix: &str| {
            object((0..count(PLAYER_SETTINGS_KEYS_MAX)).map(|at| (format!("{prefix}{at}"), json!(text))))
        };
        settings_of(
            put(&f.app, json!({ "groups": { "first": { "at": 1, "values": wide("a") } } }), TOKEN).await,
        );
        settings_of(
            put(&f.app, json!({ "groups": { "second": { "at": 1, "values": wide("b") } } }), TOKEN).await,
        );
        assert_eq!(
            put(&f.app, json!({ "groups": { "third": { "at": 1, "values": wide("c") } } }), TOKEN).await.0,
            409
        );
        let shrunk = settings_of(
            put(&f.app, json!({ "groups": { "first": { "at": 2, "values": { "a0": true } } } }), TOKEN).await,
        );
        assert_eq!(shrunk["groups"]["first"], json!({ "at": 2, "values": { "a0": true } }));
    }
}

/// R1834001, R1833000: cosmetics group's picks must be owned ids of their kinds.
use jackioh_server::economy::store::{CosmeticGrant, EconomyReason};

async fn own(app: &App, profile: &str, card: Option<&str>, id: &str) {
    let mut tx = app.db.begin(Some(profile)).await.expect("a transaction");
    let granted = tx
        .economy_cosmetics_grant(&CosmeticGrant {
            profile_id: profile.to_string(),
            card_id: card.map(str::to_owned),
            cosmetic_id: id.to_owned(),
            delta: 1,
            reason: EconomyReason::PackOpen,
            reference: None,
            dev: false,
            at: wall_ms(),
        })
        .await
        .expect("the grant");
    assert!(granted, "{id} was already owned");
    tx.commit().await.expect("the commit");
}

mod r1834001_the_cosmetics_group_holds_owned_ids_of_their_kinds {
    use super::*;

    #[tokio::test]
    async fn r1834001_the_cosmetics_group_refuses_an_unowned_pick() {
        let f = setup().await;
        // R4403000: a pick the account does not own is never stored, while the rest of the write merges. A
        // per-card cosmetic owned on one card is no account-wide pick, nor is one only another account holds.
        own(&f.app, &f.profile, Some("core-002"), "foil-glitter").await;
        own(&f.app, &f.other, None, "table-marble").await;
        let t = wall_ms() - 60_000;
        let answer = settings_of(
            put(
                &f.app,
                json!({ "groups": {
                    "cosmetics": { "at": t, "values": { "foil": "foil-glitter", "table": "table-marble" } },
                    "audio": { "at": t, "values": { "master": 0.5 } },
                } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(answer["groups"]["audio"]["values"], json!({ "master": 0.5 }));
        let values = &answer["groups"]["cosmetics"]["values"];
        assert!(values.get("foil").is_none(), "{values}");
        assert!(values.get("table").is_none(), "{values}");

        // Once the account holds the table, the same write keeps it; the foil it does not own is not stored.
        own(&f.app, &f.profile, None, "table-marble").await;
        let answer = settings_of(
            put(
                &f.app,
                json!({ "groups": {
                    "cosmetics": { "at": t + 1000, "values": { "foil": "foil-glitter", "table": "table-marble" } },
                } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(answer["groups"]["cosmetics"]["values"], json!({ "table": "table-marble" }));
    }

    #[tokio::test]
    async fn r4403000_an_unowned_table_is_left_out_while_the_rest_of_the_write_merges() {
        let f = setup().await;
        let t = wall_ms() - 60_000;
        let (status, body) = put(
            &f.app,
            json!({ "groups": {
                "cosmetics": { "at": t, "values": { "table": "table-marble", "cardBack": "card-back-starfield" } },
                "audio": { "at": t, "values": { "master": 0.5 } },
            } }),
            TOKEN,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["settings"]["groups"]["audio"]["values"], json!({ "master": 0.5 }));
        assert_eq!(
            body["settings"]["groups"]["cosmetics"]["values"],
            json!({ "cardBack": "card-back-starfield" })
        );
        let held = settings_of(get(&f.app, TOKEN).await);
        assert_eq!(held["groups"]["cosmetics"]["values"], json!({ "cardBack": "card-back-starfield" }));
        assert!(held["groups"]["cosmetics"]["values"].get("table").is_none(), "{held}");
    }

    #[tokio::test]
    async fn r4403000_a_later_unowned_pick_keeps_the_stored_pick_at_the_new_time() {
        let f = setup().await;
        own(&f.app, &f.profile, None, "table-marble").await;
        let t = wall_ms() - 60_000;
        settings_of(
            put(
                &f.app,
                json!({ "groups": { "cosmetics": { "at": t, "values": { "table": "table-marble" } } } }),
                TOKEN,
            )
            .await,
        );
        // A later write naming a table the account does not own keeps the stored one, at the new time.
        let answer = settings_of(
            put(
                &f.app,
                json!({ "groups": { "cosmetics": { "at": t + 1000, "values": { "table": "table-chessboard" } } } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(
            answer["groups"]["cosmetics"],
            json!({ "at": t + 1000, "values": { "table": "table-marble" } })
        );
    }

    #[tokio::test]
    async fn r10040000_saves_a_favorite_the_account_owns() {
        let f = setup().await;
        own(&f.app, &f.profile, None, "portrait-ky").await;
        let t = wall_ms() - 60_000;
        for (n, id) in ["portrait-ky", "portrait-vanilla"].into_iter().enumerate() {
            let at = t + i64::try_from(n).expect("a small index");
            let write = json!({ "groups": { "cosmetics": { "at": at, "values": { "portrait": id } } } });
            settings_of(put(&f.app, write, TOKEN).await);
            let held = settings_of(get(&f.app, TOKEN).await);
            assert_eq!(held["groups"]["cosmetics"]["values"], json!({ "portrait": id }));
        }
        // A later write that names none clears it.
        let cleared = json!({ "groups": { "cosmetics": { "at": t + 10, "values": {} } } });
        let answer = settings_of(put(&f.app, cleared, TOKEN).await);
        assert_eq!(answer["groups"]["cosmetics"]["values"], json!({}));
    }

    #[tokio::test]
    async fn r10040000_leaves_out_one_it_does_not_own() {
        let f = setup().await;
        own(&f.app, &f.other, None, "portrait-ky").await;
        own(&f.app, &f.profile, None, "portrait-gary").await;
        let t = wall_ms() - 60_000;
        let write = |at: i64, id: &str| json!({ "groups": { "cosmetics": { "at": at, "values": { "portrait": id } } } });
        let answer = settings_of(put(&f.app, write(t, "portrait-ky"), TOKEN).await);
        assert_eq!(answer["groups"]["cosmetics"]["values"], json!({}));
        // R4403000: a stored favorite outlives a later one the account does not own.
        settings_of(put(&f.app, write(t + 1, "portrait-gary"), TOKEN).await);
        let answer = settings_of(put(&f.app, write(t + 2, "portrait-ky"), TOKEN).await);
        assert_eq!(answer["groups"]["cosmetics"]["values"], json!({ "portrait": "portrait-gary" }));
    }

    #[tokio::test]
    async fn r10040000_refuses_another_kind() {
        let f = setup().await;
        for value in [json!("table-felt"), json!("ky"), json!("portrait-nobody"), json!(true)] {
            let write = json!({ "groups": { "cosmetics": { "at": 1, "values": { "portrait": value } } } });
            let (status, body) = put(&f.app, write, TOKEN).await;
            assert_eq!(status, 400, "{value}: {body}");
            assert_eq!(
                body["error"]["message"],
                json!("\"cosmetics.portrait\" is not a cosmetic id of its kind")
            );
        }
        assert!(stored(&f).await.is_empty());
    }

    #[tokio::test]
    async fn r1834001_the_cosmetics_group_refuses_another_kind() {
        let f = setup().await;
        for (key, value) in [
            ("foil", json!("border-wood")),
            ("finish", json!("finish-from-the-future")),
            ("border", json!("full-art-mr-vanilla")),
            ("table", json!("field-rain")),
            ("field", json!("portrait-gary")),
            ("cardBack", json!(true)),
        ] {
            let (status, body) = put(
                &f.app,
                json!({ "groups": { "cosmetics": { "at": 1, "values": { key: value } } } }),
                TOKEN,
            )
            .await;
            assert_eq!(status, 400, "{key}: {body}");
            assert_eq!(body["error"]["code"], "bad_request");
            assert_eq!(
                body["error"]["message"],
                json!(format!("\"cosmetics.{key}\" is not a cosmetic id of its kind"))
            );
        }
        assert!(stored(&f).await.is_empty());

        // Owned ids of their kinds are kept, beside any other key the client keeps there; another group is
        // not checked for picks.
        let values = json!({
            "foil": "foil-rainbow",
            "finish": "finish-plain",
            "border": "border-circuit",
            "table": "table-felt",
            "field": "field-embers",
            "cardBack": "card-back-starfield",
            "shown": true,
        });
        let answer = settings_of(
            put(
                &f.app,
                json!({ "groups": {
                    "cosmetics": { "at": 2, "values": values.clone() },
                    "audio": { "at": 2, "values": { "foil": "anything" } },
                } }),
                TOKEN,
            )
            .await,
        );
        assert_eq!(answer["groups"]["cosmetics"]["values"], values);
    }
}

mod r10041001_the_emotes_group_holds_a_whole_hand_of_owned_emotes {
    use super::*;

    fn hand(last: &str) -> Value {
        json!({
            "voice1": "greetings", "voice2": "oops", "voice3": "threaten",
            "emoji1": "laugh", "emoji2": "sob", "emoji3": "fire", "emoji4": "heart", "emoji5": last,
        })
    }

    fn write(at: i64, values: Value) -> Value {
        json!({ "groups": {
            "emotes": { "at": at, "values": values },
            "audio": { "at": at, "values": { "master": 0.5 } },
        } })
    }

    #[tokio::test]
    async fn r10041001_a_hand_is_saved_and_read_back() {
        let f = setup().await;
        let t = wall_ms() - 60_000;
        own(&f.app, &f.profile, None, "emote-popcorn").await;
        settings_of(put(&f.app, write(t, hand("popcorn")), TOKEN).await);
        let held = settings_of(get(&f.app, TOKEN).await);
        assert_eq!(held["groups"]["emotes"], json!({ "at": t, "values": hand("popcorn") }));

        // No slot filled is the pick taken back: the next match deals a hand (R1341).
        let answer = settings_of(put(&f.app, write(t + 1, json!({})), TOKEN).await);
        assert_eq!(answer["groups"]["emotes"], json!({ "at": t + 1, "values": {} }));
    }

    #[tokio::test]
    async fn r10041001_an_unowned_emote_keeps_the_stored_hand_and_the_rest_merges() {
        let f = setup().await;
        let t = wall_ms() - 60_000;
        // Another account's emote is not this one's.
        own(&f.app, &f.other, None, "emote-popcorn").await;
        let answer = settings_of(put(&f.app, write(t, hand("popcorn")), TOKEN).await);
        assert_eq!(answer["groups"]["emotes"]["values"], json!({}));
        assert_eq!(answer["groups"]["audio"]["values"], json!({ "master": 0.5 }));

        settings_of(put(&f.app, write(t + 1, hand("party")), TOKEN).await);
        let answer = settings_of(put(&f.app, write(t + 2, hand("popcorn")), TOKEN).await);
        assert_eq!(answer["groups"]["emotes"], json!({ "at": t + 2, "values": hand("party") }));
    }

    #[tokio::test]
    async fn r10041001_a_misshapen_hand_is_400() {
        let f = setup().await;
        let with = |key: &str, value: Value| {
            let mut values = hand("party");
            values[key] = value;
            values
        };
        let mut short = hand("party");
        short.as_object_mut().expect("an object").remove("emoji5");
        for values in [
            short,
            with("emoji5", json!("laugh")),
            with("emoji5", json!("thanks")),
            with("emoji5", json!("emote-from-the-future")),
            with("emoji5", json!(true)),
        ] {
            let (status, body) = put(&f.app, write(1, values.clone()), TOKEN).await;
            assert_eq!(status, 400, "{values}: {body}");
            assert_eq!(body["error"]["code"], "bad_request");
        }
        assert!(stored(&f).await.is_empty());
    }
}
