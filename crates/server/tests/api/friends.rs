//! Friend requests, blocks, and presence (B43, B47, #936): add, accept, decline, cancel, and unfriend.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{FRIEND_REQUESTS_PER_HOUR, MAX_FRIENDS, PRESENCE_TTL_MS, TERMS_VERSION};
use jackioh_server::db::store::StartMatchInput;

use crate::support::deps::{TEST_CATALOG_VERSION, add_user, call, empty_test_app, json_request, send};
use crate::support::engine::{fake_deck, install_test_cards};
use crate::support::store::{Account, account, advance, befriend, fake, uuid};

/// Unit conversions, not configuration.
const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 3_600_000;

/// How many accepts the cap test makes before it lets §9.8's per-account minute pass.
const ACCEPTS_PER_MINUTE: usize = 100;

/// A config count as a `usize`, whichever integer type `config.rs` gives it.
fn count<T>(value: T) -> usize
where
    usize: TryFrom<T>,
    <usize as TryFrom<T>>::Error: std::fmt::Debug,
{
    usize::try_from(value).expect("a count fits a usize")
}

/// A config duration as milliseconds, whichever integer type `config.rs` gives it.
fn millis<T>(value: T) -> u64
where
    u64: TryFrom<T>,
    <u64 as TryFrom<T>>::Error: std::fmt::Debug,
{
    u64::try_from(value).expect("a duration fits a u64")
}

/// One signed-in account: its profile id, its username as shown (`name#tag`) and its token.
/// An account seeded with `status`, username `base#n`.
async fn seeded(app: &Arc<App>, n: u32, base: &str, status: &str) -> Account {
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
    Account {
        id,
        name: format!("{base}#{tag}"),
        token,
    }
}

async fn api(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body).await;
    (status, body)
}

/// Whether a refusal's body carries `code`: S7's `{code}`, or the repo's envelope.
fn code_is(body: &Value, code: &str) -> bool {
    [
        &body["code"],
        &body["error"]["code"],
        &body["error"]["details"]["code"],
        &body["error"]["details"]["reason"],
    ]
    .iter()
    .any(|value| value.as_str() == Some(code))
}

async fn request(app: &Arc<App>, from: &Account, username: &str) -> (u16, Value) {
    api(
        app,
        "POST",
        "/api/friends/requests",
        &from.token,
        json!({ "username": username }),
    )
    .await
}

/// `from` asks `to`; answers the request id.
async fn requested(app: &Arc<App>, from: &Account, to: &Account) -> String {
    let (status, body) = request(app, from, &to.name).await;
    assert_eq!(status, 201, "{body}");
    body["requestId"].as_str().expect("a request id").to_string()
}

/// `requested`, from the address of `friend`'s own: R4008001's per-address limit counts every account
/// behind one address, and a test that makes more requests than it allows names each its own.
async fn requested_from_own_address(app: &Arc<App>, from: &Account, to: &Account, friend: u32) -> String {
    let ip = format!("198.51.{}.{}", friend / 256, friend % 256);
    let body = json!({ "username": to.name });
    let (status, _headers, body) = send(
        app,
        json_request(
            "POST",
            "/api/friends/requests",
            &body,
            Some(&from.token),
            Some(&ip),
        ),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    body["requestId"].as_str().expect("a request id").to_string()
}

async fn accept(app: &Arc<App>, who: &Account, request_id: &str) -> (u16, Value) {
    api(
        app,
        "POST",
        &format!("/api/friends/requests/{request_id}/accept"),
        &who.token,
        Value::Null,
    )
    .await
}

async fn block(app: &Arc<App>, who: &Account, whom: &Account) {
    let (status, body) = api(
        app,
        "POST",
        "/api/blocks",
        &who.token,
        json!({ "profileId": whom.id }),
    )
    .await;
    assert_eq!(status, 204, "{body}");
}

async fn heartbeat(app: &Arc<App>, who: &Account) {
    let (status, body) = api(app, "POST", "/api/presence", &who.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
}

/// `GET /api/friends` for `who`.
async fn lists(app: &Arc<App>, who: &Account) -> Value {
    let (status, body) = api(app, "GET", "/api/friends", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

fn len(list: &Value) -> usize {
    list.as_array().map_or(0, Vec::len)
}

/// The `profileId`s of a `friends` or `blocked` list.
fn profile_ids(list: &Value) -> Vec<String> {
    list.as_array()
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| entry["profileId"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The entry of `friends` for `profile_id`.
fn friend_entry(lists: &Value, profile_id: &str) -> Value {
    lists["friends"]
        .as_array()
        .and_then(|friends| {
            friends
                .iter()
                .find(|friend| friend["profileId"] == profile_id)
                .cloned()
        })
        .unwrap_or_else(|| panic!("{profile_id} is not among the friends: {lists}"))
}

fn assert_player_ref(value: &Value, account: &Account) {
    assert_eq!(value["profileId"], json!(account.id), "{value}");
    assert_eq!(value["username"], json!(account.name), "{value}");
}

/// A live, unranked or ranked, 1v1 match between `p1` and `p2` on the real registry, with both
/// profiles marked in it.
async fn live_match(app: &Arc<App>, match_id: &str, p1: &Account, p2: &Account, ranked: bool) {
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
    }))
    .expect("a StartMatchInput");
    app.matches
        .start(app, input)
        .await
        .expect("the registry starts the match");
    for profile_id in [&p1.id, &p2.id] {
        let mut tx = app.db.begin(None).await.expect("a store transaction");
        tx.profiles_set_in_match(profile_id, Some(match_id))
            .await
            .expect("profiles.setInMatch");
        tx.commit().await.expect("commit");
    }
}

/// S6: a Duos room hosted by `host` and joined by `guest`; answers the match id.
async fn duos_match(app: &Arc<App>, host: &Account, guest: &Account) -> String {
    jackioh_cards::register_all();
    let (status, created) = api(
        app,
        "POST",
        "/api/duos/rooms",
        &host.token,
        json!({ "difficulty": "easy", "random": true }),
    )
    .await;
    assert_eq!(status, 201, "{created}");
    let code = created["code"].as_str().expect("a room code").to_string();
    let (status, joined) = api(
        app,
        "POST",
        &format!("/api/duos/rooms/{code}/join"),
        &guest.token,
        json!({ "random": true }),
    )
    .await;
    assert_eq!(status, 200, "{joined}");
    joined["matchId"].as_str().expect("a match id").to_string()
}

// B43 — a request by exact `name#tag`

mod b43_a_request_by_name_and_tag {
    use super::*;

    #[tokio::test]
    async fn b43_a_request_by_exact_name_and_tag_is_pending_on_both_sides() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;

        let request_id = requested(&app, &ada, &bea).await;

        let mine = lists(&app, &ada).await;
        assert_eq!(len(&mine["outgoing"]), 1, "{mine}");
        let outgoing = &mine["outgoing"][0];
        assert_eq!(outgoing["requestId"], json!(request_id));
        assert_player_ref(&outgoing["from"], &ada);
        assert_player_ref(&outgoing["to"], &bea);
        assert!(outgoing["createdAt"].is_string(), "{outgoing}");
        assert_eq!(len(&mine["incoming"]), 0, "{mine}");
        assert_eq!(len(&mine["friends"]), 0, "{mine}");

        let theirs = lists(&app, &bea).await;
        assert_eq!(len(&theirs["incoming"]), 1, "{theirs}");
        assert_eq!(theirs["incoming"][0]["requestId"], json!(request_id));
        assert_player_ref(&theirs["incoming"][0]["from"], &ada);
        assert_player_ref(&theirs["incoming"][0]["to"], &bea);
        assert_eq!(len(&theirs["outgoing"]), 0, "{theirs}");
        assert_eq!(len(&theirs["friends"]), 0, "{theirs}");
    }

    #[tokio::test]
    async fn b43_an_unknown_name_a_wrong_tag_or_a_missing_tag_answers_404_not_found_and_creates_nothing() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;

        for typed in ["Nobody#1".to_string(), "Bea#3".to_string(), "Bea".to_string()] {
            let (status, body) = request(&app, &ada, &typed).await;
            assert_eq!(status, 404, "{typed}: {body}");
            assert!(code_is(&body, "not_found"), "{typed}: {body}");
        }
        assert_eq!(len(&lists(&app, &ada).await["outgoing"]), 0);
        assert_eq!(len(&lists(&app, &bea).await["incoming"]), 0);
    }

    #[tokio::test]
    async fn b43_b46_a_blocked_pair_answers_the_same_404_as_an_unknown_name_in_either_direction() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let (unknown_status, unknown) = request(&app, &ada, "Nobody#9").await;
        assert_eq!(unknown_status, 404, "{unknown}");

        block(&app, &ada, &bea).await;

        for (from, to) in [(&ada, &bea), (&bea, &ada)] {
            let (status, body) = request(&app, from, &to.name).await;
            assert_eq!(status, unknown_status, "{body}");
            assert!(code_is(&body, "not_found"), "{body}");
            assert!(
                !body.to_string().to_lowercase().contains("block"),
                "a refusal never says a block is why: {body}"
            );
        }
        assert_eq!(len(&lists(&app, &ada).await["incoming"]), 0);
        assert_eq!(len(&lists(&app, &bea).await["incoming"]), 0);
    }

    #[tokio::test]
    async fn b43_a_request_to_oneself_is_409_self() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;

        let (status, body) = request(&app, &ada, &ada.name).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "self"), "{body}");
        assert_eq!(len(&lists(&app, &ada).await["outgoing"]), 0);
    }

    #[tokio::test]
    async fn b43_a_request_to_a_friend_is_409_already_friends() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        befriend(&app, &ada, &bea).await;

        for (from, to) in [(&ada, &bea), (&bea, &ada)] {
            let (status, body) = request(&app, from, &to.name).await;
            assert_eq!(status, 409, "{body}");
            assert!(code_is(&body, "already_friends"), "{body}");
        }
        assert_eq!(len(&lists(&app, &ada).await["outgoing"]), 0);
        assert_eq!(len(&lists(&app, &bea).await["outgoing"]), 0);
    }

    #[tokio::test]
    async fn b43_a_second_request_to_the_same_player_is_409_already_requested() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        requested(&app, &ada, &bea).await;

        let (status, body) = request(&app, &ada, &bea.name).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "already_requested"), "{body}");
        assert_eq!(len(&lists(&app, &bea).await["incoming"]), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn b43_a_request_from_a_player_holding_max_friends_is_409_friend_cap() {
        let app = empty_test_app().await;
        let hub = account(&app, 1, "Hub").await;
        let cap = count(MAX_FRIENDS);
        for k in 0..cap {
            let n = 1_000 + u32::try_from(k).expect("a small index");
            let pal = account(&app, n, "Pal").await;
            let request_id = requested_from_own_address(&app, &pal, &hub, n).await;
            let (status, body) = accept(&app, &hub, &request_id).await;
            assert_eq!(status, 200, "friend {k}: {body}");
            if (k + 1) % ACCEPTS_PER_MINUTE == 0 {
                advance(MINUTE_MS + 1).await;
            }
        }
        assert_eq!(len(&lists(&app, &hub).await["friends"]), cap);
        let late = account(&app, 9_000, "Late").await;

        let (status, body) = request(&app, &hub, &late.name).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "friend_cap"), "{body}");
        assert_eq!(len(&lists(&app, &late).await["incoming"]), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn b43_past_friend_requests_per_hour_a_request_answers_429_until_the_hour_has_passed() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let limit = count(FRIEND_REQUESTS_PER_HOUR);
        let mut targets = Vec::new();
        for k in 0..limit + 2 {
            targets.push(account(&app, 100 + u32::try_from(k).expect("a small index"), "Pal").await);
        }
        for target in targets.iter().take(limit) {
            requested(&app, &ada, target).await;
        }

        let (status, body) = request(&app, &ada, &targets[limit].name).await;
        assert_eq!(status, 429, "{body}");
        assert_eq!(len(&lists(&app, &targets[limit]).await["incoming"]), 0);

        advance(HOUR_MS + 1).await;
        let (status, body) = request(&app, &ada, &targets[limit + 1].name).await;
        assert_eq!(status, 201, "{body}");
    }

    #[tokio::test]
    async fn b43_the_friend_routes_turn_away_a_pending_account_and_a_caller_with_no_token() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let pending = seeded(&app, 2, "Pen", "pending").await;

        let (status, _) = api(&app, "GET", "/api/friends", &pending.token, Value::Null).await;
        assert_eq!(status, 403);
        let (status, _) = request(&app, &pending, &ada.name).await;
        assert_eq!(status, 403);
        let (status, _, _) = call(&app, "GET", "/api/friends", None, Value::Null).await;
        assert_eq!(status, 401);
        assert_eq!(len(&lists(&app, &ada).await["incoming"]), 0);
    }
}

// B44 — the mutual add

mod b44_the_mutual_add {
    use super::*;

    #[tokio::test]
    async fn b44_a_request_the_other_side_already_sent_makes_them_friends_at_once() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        requested(&app, &ada, &bea).await;

        let (status, body) = request(&app, &bea, &ada.name).await;

        assert!((200..300).contains(&status), "{status}: {body}");
        for (who, other) in [(&ada, &bea), (&bea, &ada)] {
            let held = lists(&app, who).await;
            assert_eq!(profile_ids(&held["friends"]), vec![other.id.clone()], "{held}");
            assert_eq!(len(&held["incoming"]), 0, "{held}");
            assert_eq!(len(&held["outgoing"]), 0, "{held}");
        }
    }
}

// B45 — accept, decline, cancel, unfriend

mod b45_accept_decline_cancel_and_unfriend {
    use super::*;

    #[tokio::test]
    async fn b45_accept_makes_a_friendship_answers_the_friend_and_deletes_the_request() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let request_id = requested(&app, &ada, &bea).await;

        let (status, body) = accept(&app, &bea, &request_id).await;

        assert_eq!(status, 200, "{body}");
        let friend = &body["friend"];
        assert_player_ref(friend, &ada);
        assert!(
            ["offline", "online", "inMatch"].contains(&friend["status"].as_str().unwrap_or("")),
            "{friend}"
        );
        assert!(friend["matchId"].is_null(), "{friend}");
        assert!(friend["watchable"].is_boolean(), "{friend}");
        assert!(friend["since"].is_string(), "{friend}");

        for (who, other) in [(&ada, &bea), (&bea, &ada)] {
            let held = lists(&app, who).await;
            assert_eq!(profile_ids(&held["friends"]), vec![other.id.clone()], "{held}");
            assert_player_ref(&friend_entry(&held, &other.id), other);
            assert_eq!(len(&held["incoming"]), 0, "{held}");
            assert_eq!(len(&held["outgoing"]), 0, "{held}");
        }
        // The request is gone: accepting it again finds nothing.
        assert_eq!(accept(&app, &bea, &request_id).await.0, 404);
    }

    #[tokio::test]
    async fn b45_accepting_an_unknown_request_is_404() {
        let app = empty_test_app().await;
        let bea = account(&app, 2, "Bea").await;

        let (status, body) = accept(&app, &bea, &uuid(777)).await;

        assert_eq!(status, 404, "{body}");
        assert_eq!(len(&lists(&app, &bea).await["friends"]), 0);
    }

    #[tokio::test]
    async fn b45_the_sender_cannot_accept_their_own_request() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let request_id = requested(&app, &ada, &bea).await;

        let (status, body) = accept(&app, &ada, &request_id).await;

        assert_ne!(status, 200, "{body}");
        assert_eq!(len(&lists(&app, &ada).await["friends"]), 0);
        assert_eq!(len(&lists(&app, &bea).await["incoming"]), 1);
    }

    #[tokio::test]
    async fn b45_decline_deletes_the_request_and_makes_no_friendship() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let request_id = requested(&app, &ada, &bea).await;

        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/friends/requests/{request_id}/decline"),
            &bea.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        for who in [&ada, &bea] {
            let held = lists(&app, who).await;
            assert_eq!(len(&held["friends"]), 0, "{held}");
            assert_eq!(len(&held["incoming"]), 0, "{held}");
            assert_eq!(len(&held["outgoing"]), 0, "{held}");
        }
        // Declined, not remembered: Ada may ask again.
        assert_eq!(request(&app, &ada, &bea.name).await.0, 201);
    }

    #[tokio::test]
    async fn b45_declining_an_unknown_request_is_404() {
        let app = empty_test_app().await;
        let bea = account(&app, 2, "Bea").await;

        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/friends/requests/{}/decline", uuid(777)),
            &bea.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 404, "{body}");
    }

    #[tokio::test]
    async fn b45_the_sender_cancels_a_request_and_it_is_gone_for_both() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let request_id = requested(&app, &ada, &bea).await;

        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/friends/requests/{request_id}"),
            &ada.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        assert_eq!(len(&lists(&app, &ada).await["outgoing"]), 0);
        assert_eq!(len(&lists(&app, &bea).await["incoming"]), 0);
        assert_eq!(accept(&app, &bea, &request_id).await.0, 404);
        assert_eq!(len(&lists(&app, &bea).await["friends"]), 0);
    }

    #[tokio::test]
    async fn b45_removing_a_friend_ends_the_friendship_on_both_sides() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        befriend(&app, &ada, &bea).await;

        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/friends/{}", bea.id),
            &ada.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        assert_eq!(len(&lists(&app, &ada).await["friends"]), 0);
        assert_eq!(len(&lists(&app, &bea).await["friends"]), 0);
        // Not friends any more, so a new request is a request again.
        assert_eq!(request(&app, &bea, &ada.name).await.0, 201);
    }
}

// B46 — blocks

mod b46_blocks {
    use super::*;

    #[tokio::test]
    async fn b46_a_block_removes_the_friendship_and_lists_the_blocked_player_for_the_blocker_only() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        befriend(&app, &ada, &bea).await;

        block(&app, &ada, &bea).await;

        let blocker = lists(&app, &ada).await;
        assert_eq!(len(&blocker["friends"]), 0, "{blocker}");
        assert_eq!(
            profile_ids(&blocker["blocked"]),
            vec![bea.id.clone()],
            "{blocker}"
        );
        assert_player_ref(&blocker["blocked"][0], &bea);
        let blocked = lists(&app, &bea).await;
        assert_eq!(len(&blocked["friends"]), 0, "{blocked}");
        assert_eq!(len(&blocked["blocked"]), 0, "{blocked}");
    }

    #[tokio::test]
    async fn b46_a_block_removes_pending_requests_in_both_directions() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let cy = account(&app, 3, "Cy").await;
        // Ada asked Bea; Cy asked Ada.
        requested(&app, &ada, &bea).await;
        requested(&app, &cy, &ada).await;

        block(&app, &ada, &bea).await;
        block(&app, &ada, &cy).await;

        let held = lists(&app, &ada).await;
        assert_eq!(len(&held["incoming"]), 0, "{held}");
        assert_eq!(len(&held["outgoing"]), 0, "{held}");
        assert_eq!(len(&lists(&app, &bea).await["incoming"]), 0);
        assert_eq!(len(&lists(&app, &cy).await["outgoing"]), 0);
    }

    #[tokio::test]
    async fn b46_a_block_stops_new_requests_both_ways_until_the_blocker_unblocks() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        block(&app, &bea, &ada).await;
        assert_eq!(request(&app, &ada, &bea.name).await.0, 404);
        assert_eq!(request(&app, &bea, &ada.name).await.0, 404);

        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/blocks/{}", ada.id),
            &bea.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        assert_eq!(len(&lists(&app, &bea).await["blocked"]), 0);
        // Unblocked is not befriended: the friendship the block ended stays ended.
        assert_eq!(len(&lists(&app, &bea).await["friends"]), 0);
        assert_eq!(request(&app, &ada, &bea.name).await.0, 201);
    }
}

// R3732001 — what a friend's row says besides their status

mod r3732001_a_friends_row_says_more {
    use super::*;

    /// `who`'s heartbeat written as the store keeps it, `ago_ms` before now; answers its time.
    async fn seen(app: &Arc<App>, who: &Account, ago_ms: i64) -> i64 {
        let at = now_ms() - ago_ms;
        fake(app)
            .lock()
            .await
            .tables
            .social
            .presence
            .insert(who.id.clone(), at);
        at
    }

    #[tokio::test]
    async fn r3732001_an_offline_friend_carries_when_they_were_last_seen_and_an_online_one_does_not() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let cyd = account(&app, 3, "Cyd").await;
        let dov = account(&app, 4, "Dov").await;
        for friend in [&bea, &cyd, &dov] {
            befriend(&app, &ada, friend).await;
        }
        // Bea is past the TTL, Cyd beat just now, and Dov has no heartbeat on record at all.
        let at = seen(&app, &bea, millis(PRESENCE_TTL_MS) as i64 + 5_000).await;
        seen(&app, &cyd, 1_000).await;
        fake(&app)
            .lock()
            .await
            .tables
            .social
            .presence
            .shift_remove(&dov.id);

        let listed = lists(&app, &ada).await;

        let offline = friend_entry(&listed, &bea.id);
        assert_eq!(offline["status"], "offline", "{offline}");
        assert_eq!(
            offline["lastSeenAt"],
            json!(jackioh_server::social::iso(at)),
            "{offline}"
        );
        let online = friend_entry(&listed, &cyd.id);
        assert_eq!(online["status"], "online", "{online}");
        assert!(online.get("lastSeenAt").is_none(), "{online}");
        let never = friend_entry(&listed, &dov.id);
        assert_eq!(never["status"], "offline", "{never}");
        assert!(never.get("lastSeenAt").is_none(), "{never}");
    }

    #[tokio::test]
    async fn r3732001_a_friend_in_a_1v1_game_carries_its_turn_and_a_co_op_friend_carries_none() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let rex = account(&app, 3, "Rex").await;
        let eli = account(&app, 4, "Eli").await;
        let gus = account(&app, 5, "Gus").await;
        let cyd = account(&app, 6, "Cyd").await;
        for friend in [&bea, &eli, &cyd] {
            befriend(&app, &ada, friend).await;
        }
        let match_id = uuid(530);
        live_match(&app, &match_id, &bea, &rex, false).await;
        duos_match(&app, &eli, &gus).await;
        heartbeat(&app, &cyd).await;

        let listed = lists(&app, &ada).await;

        let duel = friend_entry(&listed, &bea.id);
        assert_eq!(duel["status"], "inMatch", "{duel}");
        let turn = app
            .matches
            .get(&match_id)
            .expect("the live match")
            .snapshot()
            .turn;
        assert_eq!(duel["turn"], json!(turn), "{duel}");
        let coop = friend_entry(&listed, &eli.id);
        assert_eq!(coop["status"], "inMatch", "{coop}");
        assert!(coop.get("turn").is_none(), "{coop}");
        let idle = friend_entry(&listed, &cyd.id);
        assert!(idle.get("turn").is_none(), "{idle}");
    }

    #[tokio::test]
    async fn r3732001_an_online_friend_with_an_open_lobby_carries_its_code_and_a_full_or_started_one_none() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let cyd = account(&app, 3, "Cyd").await;
        let dov = account(&app, 4, "Dov").await;
        for friend in [&bea, &cyd, &dov] {
            befriend(&app, &ada, friend).await;
        }
        let mut codes = Vec::new();
        for host in [&bea, &cyd, &dov] {
            let (status, body) = api(
                &app,
                "POST",
                "/api/lobbies",
                &host.token,
                json!({ "format": "duel", "mode": "random" }),
            )
            .await;
            assert_eq!(status, 201, "{body}");
            codes.push(body["code"].as_str().expect("a lobby code").to_string());
        }
        for host in [&bea, &cyd, &dov] {
            heartbeat(&app, host).await;
        }

        let listed = lists(&app, &ada).await;
        for (host, code) in [&bea, &cyd, &dov].into_iter().zip(&codes) {
            assert_eq!(
                friend_entry(&listed, &host.id)["lobbyCode"],
                json!(code),
                "{host:?}",
                host = host.name
            );
        }

        // Cyd's seat is taken (by Ada, who holds the code), Dov's lobby has started, and Bea
        // drops off: only an online friend's lobby with an empty seat is named.
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/lobbies/{}/enter", codes[1]),
            &ada.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        fake(&app)
            .lock()
            .await
            .tables
            .lobbies
            .iter_mut()
            .filter(|lobby| lobby.code == codes[2])
            .for_each(|lobby| lobby.started_at = Some(now_ms()));
        seen(&app, &bea, millis(PRESENCE_TTL_MS) as i64 + 5_000).await;

        let listed = lists(&app, &ada).await;
        for (host, why) in [(&bea, "offline"), (&cyd, "full"), (&dov, "started")] {
            let entry = friend_entry(&listed, &host.id);
            assert!(entry.get("lobbyCode").is_none(), "{why}: {entry}");
        }
    }

    #[tokio::test]
    async fn r3732001_a_two_v_two_lobby_keeps_its_code_until_every_seat_is_taken() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let cyd = account(&app, 3, "Cyd").await;
        let dov = account(&app, 4, "Dov").await;
        let eli = account(&app, 5, "Eli").await;
        befriend(&app, &ada, &bea).await;
        let (status, body) = api(
            &app,
            "POST",
            "/api/lobbies",
            &bea.token,
            json!({ "format": "2v2" }),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a lobby code").to_string();
        heartbeat(&app, &bea).await;

        // The first two entrants each leave an empty seat, so the row keeps the code.
        for who in [&cyd, &dov] {
            let (status, body) = api(
                &app,
                "POST",
                &format!("/api/lobbies/{code}/enter"),
                &who.token,
                Value::Null,
            )
            .await;
            assert_eq!(status, 200, "{body}");
            let entry = friend_entry(&lists(&app, &ada).await, &bea.id);
            assert_eq!(entry["lobbyCode"], json!(code), "{entry}");
        }

        // The third fills the last seat, and the row names no lobby.
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/lobbies/{code}/enter"),
            &eli.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let entry = friend_entry(&lists(&app, &ada).await, &bea.id);
        assert!(entry.get("lobbyCode").is_none(), "{entry}");
    }
}

// B47 — status

mod b47_status {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b47_a_friend_with_no_heartbeat_within_presence_ttl_is_offline_with_no_match() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        befriend(&app, &ada, &bea).await;
        // Bea never sends `POST /api/presence`; whatever else her accept counted for is past too.
        advance(millis(PRESENCE_TTL_MS) + 1).await;

        let friend = friend_entry(&lists(&app, &ada).await, &bea.id);

        assert_eq!(friend["status"], "offline", "{friend}");
        assert!(friend["matchId"].is_null(), "{friend}");
        assert_eq!(friend["watchable"], json!(false), "{friend}");
    }

    #[tokio::test(start_paused = true)]
    async fn b47_a_heartbeat_shows_a_friend_online_until_presence_ttl_has_passed() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        befriend(&app, &ada, &bea).await;

        heartbeat(&app, &bea).await;
        assert_eq!(
            friend_entry(&lists(&app, &ada).await, &bea.id)["status"],
            "online"
        );

        advance(millis(PRESENCE_TTL_MS) - 1).await;
        assert_eq!(
            friend_entry(&lists(&app, &ada).await, &bea.id)["status"],
            "online"
        );

        advance(2).await;
        let friend = friend_entry(&lists(&app, &ada).await, &bea.id);
        assert_eq!(friend["status"], "offline", "{friend}");

        // Another heartbeat brings them back.
        heartbeat(&app, &bea).await;
        assert_eq!(
            friend_entry(&lists(&app, &ada).await, &bea.id)["status"],
            "online"
        );
    }

    #[tokio::test]
    async fn r970002_a_heartbeat_records_nothing_while_the_account_owes_the_terms() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        // The terms changed since Bea agreed: she holds no agreement to the version in force. Taken
        // before she befriends, since every signed-in request counts as presence (R3210000).
        fake(&app)
            .lock()
            .await
            .tables
            .terms_acceptances
            .retain(|row| row.profile_id != bea.id);
        befriend(&app, &ada, &bea).await;

        heartbeat(&app, &bea).await;
        assert_eq!(
            friend_entry(&lists(&app, &ada).await, &bea.id)["status"],
            "offline"
        );
        assert!(
            !fake(&app)
                .lock()
                .await
                .tables
                .social
                .presence
                .contains_key(&bea.id)
        );

        // Once she agrees, her next beat counts.
        let (status, body) = api(
            &app,
            "POST",
            "/api/account/consent",
            &bea.token,
            json!({ "termsVersion": TERMS_VERSION }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        heartbeat(&app, &bea).await;
        assert_eq!(
            friend_entry(&lists(&app, &ada).await, &bea.id)["status"],
            "online"
        );
    }

    #[tokio::test]
    async fn b47_b50_a_friend_in_a_live_unranked_1v1_is_in_match_naming_it_and_watchable() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let rex = account(&app, 3, "Rex").await;
        befriend(&app, &ada, &bea).await;
        let match_id = uuid(500);

        live_match(&app, &match_id, &bea, &rex, false).await;

        let friend = friend_entry(&lists(&app, &ada).await, &bea.id);
        assert_eq!(friend["status"], "inMatch", "{friend}");
        assert_eq!(friend["matchId"], json!(match_id), "{friend}");
        assert_eq!(friend["watchable"], json!(true), "{friend}");
    }

    #[tokio::test]
    async fn b47_b50_a_friend_in_a_ranked_match_is_in_match_and_watchable() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let rex = account(&app, 3, "Rex").await;
        befriend(&app, &ada, &bea).await;
        let match_id = uuid(501);

        live_match(&app, &match_id, &bea, &rex, true).await;

        let friend = friend_entry(&lists(&app, &ada).await, &bea.id);
        assert_eq!(friend["status"], "inMatch", "{friend}");
        assert_eq!(friend["matchId"], json!(match_id), "{friend}");
        assert_eq!(friend["watchable"], json!(true), "{friend}");
    }

    #[tokio::test]
    async fn b47_r2615000_a_friend_is_watchable_whatever_their_settings_say() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let rex = account(&app, 3, "Rex").await;
        befriend(&app, &ada, &bea).await;
        let (status, body) = api(
            &app,
            "PUT",
            "/api/settings",
            &bea.token,
            json!({ "groups": {}, "allowSpectators": false }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let match_id = uuid(502);

        live_match(&app, &match_id, &bea, &rex, false).await;

        let friend = friend_entry(&lists(&app, &ada).await, &bea.id);
        assert_eq!(friend["status"], "inMatch", "{friend}");
        assert_eq!(friend["watchable"], json!(true), "{friend}");
    }

    #[tokio::test]
    async fn r2881000_a_friend_in_a_duos_match_is_in_match_naming_it_and_watchable() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let gus = account(&app, 3, "Gus").await;
        befriend(&app, &ada, &bea).await;

        let match_id = duos_match(&app, &bea, &gus).await;

        let friend = friend_entry(&lists(&app, &ada).await, &bea.id);
        assert_eq!(friend["status"], "inMatch", "{friend}");
        assert_eq!(friend["matchId"], json!(match_id), "{friend}");
        assert_eq!(friend["watchable"], json!(true), "{friend}");
        assert_eq!(friend["duos"], json!(true), "{friend}");
    }

    #[tokio::test]
    async fn r2881000_a_coop_friend_is_not_watchable_by_their_own_teammate() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        befriend(&app, &ada, &bea).await;

        // Bea hosts and Ada joins: they are each other's teammate.
        let match_id = duos_match(&app, &bea, &ada).await;

        let friend = friend_entry(&lists(&app, &ada).await, &bea.id);
        assert_eq!(friend["status"], "inMatch", "{friend}");
        assert_eq!(friend["matchId"], json!(match_id), "{friend}");
        assert_eq!(friend["duos"], json!(true), "{friend}");
        assert_eq!(friend["watchable"], json!(false), "{friend}");
    }

    /// A watcher of a co-op seat is shown its teammate's duel (§13.6), so a block between the viewer
    /// and the friend's teammate, either way, offers no Watch.
    #[tokio::test]
    async fn r2881000_a_coop_friend_is_not_watchable_by_one_standing_blocked_with_their_teammate() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let gus = account(&app, 3, "Gus").await;
        let cyd = account(&app, 4, "Cyd").await;
        let dov = account(&app, 5, "Dov").await;
        for viewer in [&ada, &cyd, &dov] {
            befriend(&app, viewer, &bea).await;
        }
        let match_id = duos_match(&app, &bea, &gus).await;
        // Bea's teammate Gus blocks Ada, and Cyd blocks Gus; Dov stands blocked with neither.
        block(&app, &gus, &ada).await;
        block(&app, &cyd, &gus).await;

        for (viewer, watchable) in [(&ada, false), (&cyd, false), (&dov, true)] {
            let friend = friend_entry(&lists(&app, viewer).await, &bea.id);
            assert_eq!(friend["matchId"], json!(match_id), "{friend}");
            assert_eq!(friend["duos"], json!(true), "{friend}");
            assert_eq!(friend["watchable"], json!(watchable), "{}: {friend}", viewer.name);
        }
    }

    /// Every store method the fake is asked to run from here on, by name, in order.
    async fn record_store_calls(app: &App) -> Arc<std::sync::Mutex<Vec<String>>> {
        let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = Arc::clone(&calls);
        let hook: jackioh_server::db::fake::OnCall = Arc::new(move |method: &str| {
            sink.lock().expect("the call log").push(method.to_string());
            Ok(())
        });
        fake(app).lock().await.on_call = Some(hook);
        calls
    }

    /// The store methods one `GET /api/friends` of `who`'s asked for, by name, the social ones only
    /// (a match or co-op actor running beside the request may be writing too).
    async fn friends_list_reads(app: &Arc<App>, who: &Account) -> (Value, Vec<String>) {
        const SOCIAL: [&str; 7] = [
            "friends.",
            "blocks.",
            "presence.",
            "profiles.",
            "series.",
            "duos.matches.liveFor",
            "lobbies.",
        ];
        let calls = record_store_calls(app).await;
        let listed = lists(app, who).await;
        fake(app).lock().await.on_call = None;
        let asked: Vec<String> = calls
            .lock()
            .expect("the call log")
            .iter()
            .filter(|method| SOCIAL.iter().any(|prefix| method.starts_with(prefix)))
            .cloned()
            .collect();
        (listed, asked)
    }

    #[tokio::test]
    async fn b47_the_friends_list_reads_the_same_few_set_based_queries_whatever_the_number_of_friends() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        befriend(&app, &ada, &bea).await;
        heartbeat(&app, &bea).await;
        let (_, one_friend) = friends_list_reads(&app, &ada).await;

        // Four more friends: in a live unranked 1v1, between the games of a Conquest series, in a
        // co-op match, and offline.
        let cyd = account(&app, 3, "Cyd").await;
        let rex = account(&app, 4, "Rex").await;
        let dov = account(&app, 5, "Dov").await;
        let eli = account(&app, 6, "Eli").await;
        let gus = account(&app, 7, "Gus").await;
        let fay = account(&app, 8, "Fay").await;
        for friend in [&cyd, &dov, &eli, &fay] {
            befriend(&app, &ada, friend).await;
        }
        // R3210000: Fay's accept counted; she has said nothing for longer than the TTL.
        fake(&app)
            .lock()
            .await
            .tables
            .social
            .presence
            .insert(fay.id.clone(), now_ms() - PRESENCE_TTL_MS - 1);
        live_match(&app, &uuid(510), &cyd, &rex, false).await;
        let trio = json!({
            "name": "T",
            "decks": [{ "name": "a", "cards": [] }, { "name": "b", "cards": [] }, { "name": "c", "cards": [] }],
        });
        let series: jackioh_server::db::store::SeriesRow = serde_json::from_value(json!({
            "id": uuid(520),
            "sides": [
                { "profileId": dov.id, "trio": trio, "wins": 0, "pick": null },
                { "profileId": rex.id, "trio": trio, "wins": 1, "pick": null },
            ],
            "catalogVersion": TEST_CATALOG_VERSION,
            "ranked": false,
            "seedBase": "seed",
            "status": "picking",
            "games": [],
            "nextMatchId": uuid(521),
            "pickDeadline": null,
            "winner": null,
            "endReason": null,
            "ratingBefore": null,
            "ratingAfter": null,
            "createdAt": 0,
            "updatedAt": 0,
            "endedAt": null,
            "version": 1,
        }))
        .expect("a SeriesRow");
        let mut tx = app.db.begin(None).await.expect("a store transaction");
        tx.series_create(&series).await.expect("series.create");
        tx.commit().await.expect("commit");
        let coop = duos_match(&app, &eli, &gus).await;

        let (listed, five_friends) = friends_list_reads(&app, &ada).await;

        assert_eq!(
            five_friends, one_friend,
            "the same reads for five friends as for one: no read per friend"
        );
        for per_friend in [
            "series.active",
            "duos.matches.liveFor",
            "friends.get",
            "blocks.between",
        ] {
            assert!(
                !five_friends.iter().any(|method| method == per_friend),
                "{per_friend}: {five_friends:?}"
            );
        }
        // R3732001: and the open lobbies of every online friend are one read of their own.
        for set_based in [
            "presence.lastSeen",
            "presence.inSeries",
            "presence.inDuos",
            "presence.watchable",
            "presence.duosBlocked",
            "lobbies.openOfHosts",
        ] {
            assert_eq!(
                five_friends.iter().filter(|method| *method == set_based).count(),
                1,
                "{set_based}: {five_friends:?}"
            );
        }
        // And what it reads is what it read before.
        let status_of = |account: &Account| friend_entry(&listed, &account.id);
        assert_eq!(status_of(&bea)["status"], "online");
        assert_eq!(status_of(&cyd)["status"], "inMatch");
        assert_eq!(status_of(&cyd)["matchId"], json!(uuid(510)));
        assert_eq!(status_of(&cyd)["watchable"], json!(true));
        // R2881000: a 1v1 match carries no `duos` field.
        assert!(status_of(&cyd).get("duos").is_none(), "{}", status_of(&cyd));
        assert_eq!(status_of(&dov)["status"], "inMatch");
        assert!(status_of(&dov)["matchId"].is_null());
        assert_eq!(status_of(&dov)["watchable"], json!(false));
        assert_eq!(status_of(&eli)["status"], "inMatch");
        assert_eq!(status_of(&eli)["matchId"], json!(coop));
        assert_eq!(status_of(&eli)["watchable"], json!(true));
        assert_eq!(status_of(&eli)["duos"], json!(true));
        assert_eq!(status_of(&fay)["status"], "offline");
    }

    #[tokio::test]
    async fn b47_a_heartbeat_from_a_pending_account_or_no_token_is_refused() {
        let app = empty_test_app().await;
        let pending = seeded(&app, 2, "Pen", "pending").await;

        let (status, _) = api(&app, "POST", "/api/presence", &pending.token, Value::Null).await;
        assert_eq!(status, 403);
        let (status, _, _) = call(&app, "POST", "/api/presence", None, Value::Null).await;
        assert_eq!(status, 401);
    }
}

// R4039000 — the notification feed

mod r4039000_friend_feed {
    use super::*;
    use crate::support::store::{feed, feed_kinds};

    /// `who`'s rows as `(kind, actor, subject)`, newest first.
    async fn rows(app: &Arc<App>, who: &Account) -> Vec<(String, String, String)> {
        feed(app, who).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .map(|row| {
                let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
                (
                    text(&row["kind"]),
                    text(&row["actor"]["profileId"]),
                    text(&row["subject"]),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn r4039000_a_request_and_its_accept_each_tell_one_account() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let cy = account(&app, 3, "Cy").await;
        let request_id = requested(&app, &ada, &bea).await;
        assert_eq!(
            rows(&app, &bea).await,
            vec![("friendRequest".to_string(), ada.id.clone(), request_id.clone())]
        );
        assert_eq!(rows(&app, &ada).await, Vec::new(), "the asker is told nothing");

        let (status, body) = accept(&app, &bea, &request_id).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            rows(&app, &ada).await,
            vec![("friendAccepted".to_string(), bea.id.clone(), request_id.clone())]
        );
        assert_eq!(feed_kinds(&feed(&app, &bea).await), vec!["friendRequest"]);
        assert_eq!(feed_kinds(&feed(&app, &cy).await), Vec::<String>::new());

        // A declined request tells the asker nothing.
        let request_id = requested(&app, &cy, &ada).await;
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/friends/requests/{request_id}/decline"),
            &ada.token,
            Value::Null,
        )
        .await;
        assert!((200..300).contains(&status), "{status}: {body}");
        assert_eq!(feed_kinds(&feed(&app, &cy).await), Vec::<String>::new());
    }

    #[tokio::test]
    async fn r4039000_a_mutual_add_tells_the_first_asker() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let request_id = requested(&app, &ada, &bea).await;
        let (status, body) = request(&app, &bea, &ada.name).await;
        assert!((200..300).contains(&status), "{status}: {body}");
        assert_eq!(
            rows(&app, &ada).await,
            vec![("friendAccepted".to_string(), bea.id.clone(), request_id.clone())]
        );
        assert_eq!(
            rows(&app, &bea).await,
            vec![("friendRequest".to_string(), ada.id.clone(), request_id)],
            "the second asker is told only of the first request"
        );
    }

    #[tokio::test]
    async fn r4039000_a_blocked_account_writes_nothing() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let request_id = requested(&app, &ada, &bea).await;
        block(&app, &bea, &ada).await;
        // A block deletes the request's row (R4348000) and refuses its accept; nothing new
        // reaches either feed.
        let (status, _) = accept(&app, &bea, &request_id).await;
        assert_eq!(status, 404);
        let (status, _) = request(&app, &ada, &bea.name).await;
        assert_eq!(status, 404);
        assert_eq!(feed_kinds(&feed(&app, &ada).await), Vec::<String>::new());
        assert_eq!(feed_kinds(&feed(&app, &bea).await), Vec::<String>::new());
    }

    #[tokio::test]
    async fn r4348000_a_block_deletes_the_notifications_between_the_two_and_unblock_restores_nothing() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let cy = account(&app, 3, "Cy").await;
        // Ada's ask back takes Bea's request: Bea is told `friendAccepted`, Ada's
        // `friendRequest` row is marked read; Cy's request tells Ada too.
        requested(&app, &bea, &ada).await;
        let (status, body) = request(&app, &ada, &bea.name).await;
        assert!((200..300).contains(&status), "{status}: {body}");
        requested(&app, &cy, &ada).await;
        assert_eq!(feed(&app, &ada).await["unread"].as_i64().unwrap_or_default(), 1);
        assert_eq!(feed(&app, &bea).await["unread"].as_i64().unwrap_or_default(), 1);

        block(&app, &bea, &ada).await;

        // Neither feed lists a row whose actor is the other; Cy's row stays on Ada's. Bea's
        // unread drops by the row removed; Ada's removed row was already read.
        let adas = rows(&app, &ada).await;
        let beas = rows(&app, &bea).await;
        assert!(!adas.iter().any(|(_, actor, _)| actor == &bea.id), "{adas:?}");
        assert!(!beas.iter().any(|(_, actor, _)| actor == &ada.id), "{beas:?}");
        assert!(
            adas.iter()
                .any(|(kind, actor, _)| kind == "friendRequest" && actor == &cy.id),
            "{adas:?}"
        );
        assert_eq!(feed(&app, &ada).await["unread"].as_i64().unwrap_or_default(), 1);
        assert_eq!(feed(&app, &bea).await["unread"].as_i64().unwrap_or_default(), 0);

        // Unblocking restores nothing; a new request after it arrives as before.
        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/blocks/{}", ada.id),
            &bea.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        let beas = rows(&app, &bea).await;
        assert!(!beas.iter().any(|(_, actor, _)| actor == &ada.id), "{beas:?}");
        assert_eq!(feed(&app, &ada).await["unread"].as_i64().unwrap_or_default(), 1);
        let request_id = requested(&app, &ada, &bea).await;
        assert!(
            rows(&app, &bea)
                .await
                .contains(&("friendRequest".to_string(), ada.id.clone(), request_id)),
            "the request after the unblock tells Bea"
        );
    }
}

mod r4233000_read_on_open {
    //! R4233000 (#4233): answering a friend request marks that sender's `friendRequest` row read;
    //! a row from anyone else is untouched.
    use super::*;
    use crate::support::store::feed;

    /// `who`'s `friendRequest` rows as `(actor, subject, read)`, newest first.
    async fn requests(app: &Arc<App>, who: &Account) -> Vec<(Value, Value, Value)> {
        feed(app, who).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["kind"] == "friendRequest")
            .map(|row| {
                (
                    row["actor"]["profileId"].clone(),
                    row["subject"].clone(),
                    row["read"].clone(),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn r4233000_accepting_or_declining_a_friend_request_marks_only_that_senders_row() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let cy = account(&app, 3, "Cy").await;
        let from_ada = requested(&app, &ada, &bea).await;
        let from_cy = requested(&app, &cy, &bea).await;
        assert_eq!(feed(&app, &bea).await["unread"], 2);

        // Declining Cy's request marks only Cy's row; Ada's stays unread.
        let (status, body) = api(
            &app,
            "POST",
            &format!("/api/friends/requests/{from_cy}/decline"),
            &bea.token,
            Value::Null,
        )
        .await;
        assert!((200..300).contains(&status), "{status}: {body}");
        assert_eq!(
            requests(&app, &bea).await,
            vec![
                (json!(cy.id), json!(from_cy), json!(true)),
                (json!(ada.id), json!(from_ada), json!(false)),
            ]
        );
        assert_eq!(feed(&app, &bea).await["unread"], 1);

        // Accepting Ada's marks it too; both rows stay listed, newest first.
        let (status, body) = accept(&app, &bea, &from_ada).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            requests(&app, &bea).await,
            vec![
                (json!(cy.id), json!(from_cy), json!(true)),
                (json!(ada.id), json!(from_ada), json!(true)),
            ]
        );
        assert_eq!(feed(&app, &bea).await["unread"], 0);
    }

    #[tokio::test]
    async fn r4233000_a_mutual_add_marks_the_first_request_row() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let from_ada = requested(&app, &ada, &bea).await;
        // Bea asks back: the mutual add answers Ada's request, marking Bea's row read.
        let (status, body) = request(&app, &bea, &ada.name).await;
        assert!((200..300).contains(&status), "{status}: {body}");
        assert_eq!(
            requests(&app, &bea).await,
            vec![(json!(ada.id), json!(from_ada), json!(true))]
        );
        assert_eq!(feed(&app, &bea).await["unread"], 0);
    }

    /// `who`'s `notificationsUnread` in the social read.
    async fn social_unread(app: &Arc<App>, who: &Account) -> Value {
        let (status, social) = api(app, "GET", "/api/social", &who.token, Value::Null).await;
        assert_eq!(status, 200, "{social}");
        social["notificationsUnread"].clone()
    }

    /// #4291 (F14), R5535000: a request its sender cancels stops counting, though its row stays
    /// listed unread (no act of its recipient's marks it); a request sent again is a row of its own
    /// that counts until it is answered, and answering it marks only that one.
    #[tokio::test]
    async fn r5535000_a_cancelled_request_stops_counting_beside_a_resent_one() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let bea = account(&app, 2, "Bea").await;
        let first = requested(&app, &ada, &bea).await;
        assert_eq!(feed(&app, &bea).await["unread"], 1);
        assert_eq!(social_unread(&app, &bea).await, json!(1));
        let (status, body) = api(
            &app,
            "DELETE",
            &format!("/api/friends/requests/{first}"),
            &ada.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(
            requests(&app, &bea).await,
            vec![(json!(ada.id), json!(first), json!(false))]
        );
        assert_eq!(feed(&app, &bea).await["unread"], 0);
        assert_eq!(social_unread(&app, &bea).await, json!(0));

        let again = requested(&app, &ada, &bea).await;
        assert_ne!(again, first);
        assert_eq!(feed(&app, &bea).await["unread"], 1);
        assert_eq!(social_unread(&app, &bea).await, json!(1));
        let (status, body) = accept(&app, &bea, &again).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            requests(&app, &bea).await,
            vec![
                (json!(ada.id), json!(again), json!(true)),
                (json!(ada.id), json!(first), json!(false)),
            ]
        );
        assert_eq!(feed(&app, &bea).await["unread"], 0);
        assert_eq!(social_unread(&app, &bea).await, json!(0));
    }

    #[tokio::test]
    async fn friend_request_refuses_nul_username_with_bad_request() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let (status, body) = api(
            &app,
            "POST",
            "/api/friends/requests",
            &ada.token,
            json!({ "username": "a\u{0000}" }),
        )
        .await;
        assert_eq!(status, 400);
        assert_eq!(
            body["error"]["message"],
            "a request value may not contain a NUL character"
        );
    }

    #[tokio::test]
    async fn block_refuses_uppercase_self_block_with_bad_request() {
        let app = empty_test_app().await;
        let ada = account(&app, 1, "Ada").await;
        let (status, body) = api(
            &app,
            "POST",
            "/api/blocks",
            &ada.token,
            json!({ "profileId": ada.id.to_ascii_uppercase() }),
        )
        .await;
        assert_eq!(status, 400);
        assert_eq!(body["error"]["message"], "you cannot block yourself");
    }
}
