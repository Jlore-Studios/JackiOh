//! 1v1 friend challenges (B48–B49, #936, .fullsend/SPEC.md S7).

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{CHALLENGE_TTL_MS, CHALLENGES_PER_HOUR, ROOM_CODE_LENGTH};
use jackioh_server::db::fake::{CallOutcome, FakeTables};
use jackioh_server::db::store::{ChallengeState, StartMatchInput};

use jackioh_server::social::challenges::sweep;

use crate::support::deps::{TEST_CATALOG_VERSION, call, empty_test_app};
use crate::support::engine::{fake_deck, install_test_cards};
use crate::support::store::{Account, account, advance, befriend, fake, q, uuid};

/// A config duration as milliseconds, whichever integer type `config.rs` gives it.
fn millis<T>(value: T) -> u64
where
    u64: TryFrom<T>,
    <u64 as TryFrom<T>>::Error: std::fmt::Debug,
{
    u64::try_from(value).expect("a duration fits a u64")
}

/// An hour, in milliseconds: the challenge allowance's window.
const HOUR_MS: u64 = 3_600_000;

async fn api(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body).await;
    (status, body)
}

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

async fn heartbeat(app: &Arc<App>, who: &Account) {
    let (status, body) = api(app, "POST", "/api/presence", &who.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
}

/// The All Random room body `POST /api/rooms` takes.
fn random_room() -> Value {
    json!({ "mode": "random" })
}

/// `body` plus `friendId`.
fn with_friend(body: Value, friend: &Account) -> Value {
    let mut body = body;
    body["friendId"] = json!(friend.id);
    body
}

async fn challenge(app: &Arc<App>, from: &Account, body: Value) -> (u16, Value) {
    api(app, "POST", "/api/challenges", &from.token, body).await
}

/// `GET /api/challenges` for `who`.
async fn listed(app: &Arc<App>, who: &Account) -> Value {
    let (status, body) = api(app, "GET", "/api/challenges", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

fn len(list: &Value) -> usize {
    list.as_array().map_or(0, Vec::len)
}

async fn join_room(app: &Arc<App>, who: &Account, code: &str, body: Value) -> (u16, Value) {
    api(app, "POST", &format!("/api/rooms/{code}/join"), &who.token, body).await
}

/// Challenger and friend, friends, the friend online and idle.
struct Pair {
    app: Arc<App>,
    challenger: Account,
    friend: Account,
}

async fn pair() -> Pair {
    jackioh_cards::register_all();
    let app = empty_test_app().await;
    let challenger = account(&app, 1, "Cass").await;
    let friend = account(&app, 2, "Finn").await;
    befriend(&app, &challenger, &friend).await;
    heartbeat(&app, &friend).await;
    heartbeat(&app, &challenger).await;
    Pair {
        app,
        challenger,
        friend,
    }
}

impl Pair {
    /// A challenge to the friend for an All Random room: `(challengeId, roomCode)`.
    async fn challenged(&self) -> (String, String) {
        let (status, body) = challenge(
            &self.app,
            &self.challenger,
            with_friend(random_room(), &self.friend),
        )
        .await;
        assert_eq!(status, 201, "{body}");
        (
            body["challengeId"].as_str().expect("a challenge id").to_string(),
            body["roomCode"].as_str().expect("a room code").to_string(),
        )
    }

    /// Whether neither side lists any challenge.
    async fn none_listed(&self) -> bool {
        let mine = listed(&self.app, &self.challenger).await;
        let theirs = listed(&self.app, &self.friend).await;
        len(&mine["incoming"]) + len(&mine["outgoing"]) + len(&theirs["incoming"]) + len(&theirs["outgoing"])
            == 0
    }
}

/// A live 1v1 match holding `p1` and `p2`, on the real registry.
async fn live_match(app: &Arc<App>, match_id: &str, p1: &Account, p2: &Account) {
    install_test_cards();
    let input: StartMatchInput = serde_json::from_value(json!({
        "matchId": match_id,
        "seed": format!("seed-{match_id}"),
        "catalogVersion": TEST_CATALOG_VERSION,
        "ranked": false,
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

// B48 — a challenge makes a room for an online, idle friend

mod b48_a_challenge_to_an_online_idle_friend {
    use super::*;

    #[tokio::test]
    async fn b48_a_challenge_answers_201_with_a_room_code_and_is_listed_incoming_and_outgoing() {
        let p = pair().await;

        let (challenge_id, room_code) = p.challenged().await;

        assert_eq!(room_code.chars().count(), ROOM_CODE_LENGTH);
        let theirs = listed(&p.app, &p.friend).await;
        assert_eq!(len(&theirs["incoming"]), 1, "{theirs}");
        assert_eq!(len(&theirs["outgoing"]), 0, "{theirs}");
        let incoming = &theirs["incoming"][0];
        assert_eq!(incoming["challengeId"], json!(challenge_id));
        assert_eq!(incoming["roomCode"], json!(room_code));
        assert_eq!(incoming["mode"], "random");
        assert_eq!(incoming["from"]["profileId"], json!(p.challenger.id));
        assert_eq!(incoming["from"]["username"], json!(p.challenger.name));
        assert_eq!(incoming["to"]["profileId"], json!(p.friend.id));
        assert_eq!(incoming["to"]["username"], json!(p.friend.name));
        assert!(!incoming["expiresAt"].is_null(), "{incoming}");

        let mine = listed(&p.app, &p.challenger).await;
        assert_eq!(len(&mine["outgoing"]), 1, "{mine}");
        assert_eq!(len(&mine["incoming"]), 0, "{mine}");
        assert_eq!(mine["outgoing"][0]["challengeId"], json!(challenge_id));
    }

    #[tokio::test]
    async fn b48_the_room_keeps_post_api_rooms_mode_rules_so_a_join_in_another_mode_is_refused() {
        let p = pair().await;
        let (_, room_code) = p.challenged().await;

        let (status, body) = join_room(
            &p.app,
            &p.friend,
            &room_code,
            json!({ "mode": "bo1", "deckId": uuid(900) }),
        )
        .await;

        // R264: a room made in one mode refuses a join in another, naming its own.
        assert_eq!(status, 409, "{body}");
        assert_eq!(len(&listed(&p.app, &p.friend).await["incoming"]), 1);
    }

    #[tokio::test]
    async fn b48_a_body_post_api_rooms_refuses_is_refused_alike_and_opens_no_challenge() {
        let p = pair().await;
        let outsider = account(&p.app, 3, "Otto").await;
        for room in [
            json!({ "mode": "bo1", "deckId": uuid(900) }),
            json!({}),
            json!({ "mode": "nonsense" }),
        ] {
            let (room_status, room_body) =
                api(&p.app, "POST", "/api/rooms", &outsider.token, room.clone()).await;
            assert!(room_status >= 400, "POST /api/rooms took {room}: {room_body}");

            let (status, body) = challenge(&p.app, &p.challenger, with_friend(room.clone(), &p.friend)).await;

            assert_eq!(status, room_status, "{room}: {body}");
        }
        assert!(p.none_listed().await);
    }

    #[tokio::test]
    async fn b48_a_challenge_to_a_player_who_is_not_a_friend_is_404() {
        let p = pair().await;
        let stranger = account(&p.app, 3, "Stan").await;
        heartbeat(&p.app, &stranger).await;

        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &stranger)).await;

        assert_eq!(status, 404, "{body}");
        assert_eq!(len(&listed(&p.app, &stranger).await["incoming"]), 0);
        assert_eq!(len(&listed(&p.app, &p.challenger).await["outgoing"]), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn b48_a_challenge_to_an_offline_friend_is_409_offline() {
        let p = pair().await;
        // The heartbeat lapses (B47): the friend is offline.
        advance(millis(jackioh_server::config::PRESENCE_TTL_MS) + 1).await;
        heartbeat(&p.app, &p.challenger).await;

        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &p.friend)).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "offline"), "{body}");
        assert!(p.none_listed().await);
    }

    #[tokio::test]
    async fn b48_a_challenge_to_a_friend_in_a_match_is_409_busy() {
        let p = pair().await;
        let rival = account(&p.app, 3, "Rex").await;
        live_match(&p.app, &uuid(600), &p.friend, &rival).await;
        heartbeat(&p.app, &p.friend).await;

        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &p.friend)).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "busy"), "{body}");
        assert!(p.none_listed().await);
    }

    #[tokio::test]
    async fn b48_a_second_open_challenge_to_the_same_friend_is_409_already_challenged() {
        let p = pair().await;
        let (challenge_id, _) = p.challenged().await;

        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &p.friend)).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "already_challenged"), "{body}");
        let theirs = listed(&p.app, &p.friend).await;
        assert_eq!(len(&theirs["incoming"]), 1, "{theirs}");
        assert_eq!(theirs["incoming"][0]["challengeId"], json!(challenge_id));
    }

    #[tokio::test(start_paused = true)]
    async fn b48_past_challenges_per_hour_a_challenge_answers_429_until_the_hour_has_passed() {
        let p = pair().await;
        for _ in 0..CHALLENGES_PER_HOUR {
            let (challenge_id, _) = p.challenged().await;
            let (status, body) = api(
                &p.app,
                "DELETE",
                &format!("/api/challenges/{challenge_id}"),
                &p.challenger.token,
                Value::Null,
            )
            .await;
            assert_eq!(status, 204, "{body}");
        }

        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &p.friend)).await;

        assert_eq!(status, 429, "{body}");
        assert!(p.none_listed().await, "the refused challenge opened nothing");
        // Another account's allowance is its own.
        let (status, body) = challenge(&p.app, &p.friend, with_friend(random_room(), &p.challenger)).await;
        assert_eq!(status, 201, "{body}");

        advance(HOUR_MS).await;
        heartbeat(&p.app, &p.friend).await;
        heartbeat(&p.app, &p.challenger).await;
        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &p.friend)).await;
        assert_eq!(status, 201, "{body}");
    }

    #[tokio::test]
    async fn b48_b46_a_block_stops_challenges_in_both_directions() {
        let p = pair().await;
        let (status, body) = api(
            &p.app,
            "POST",
            "/api/blocks",
            &p.friend.token,
            json!({ "profileId": p.challenger.id }),
        )
        .await;
        assert_eq!(status, 204, "{body}");

        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &p.friend)).await;
        assert_eq!(status, 404, "{body}");
        let (status, body) = challenge(&p.app, &p.friend, with_friend(random_room(), &p.challenger)).await;
        assert_eq!(status, 404, "{body}");
        assert!(p.none_listed().await);
    }
}

// B49 — accept by joining, decline, cancel, expiry

mod b49_accept_decline_cancel_and_expiry {
    use super::*;

    #[tokio::test]
    async fn b49_joining_the_room_with_its_code_accepts_the_challenge_and_starts_the_match() {
        let p = pair().await;
        let (_, room_code) = p.challenged().await;

        let (status, body) = join_room(&p.app, &p.friend, &room_code, random_room()).await;

        assert_eq!(status, 200, "{body}");
        // Accepted: no longer open, so neither side lists it.
        assert!(p.none_listed().await);
        // The match the room started holds both (B47).
        let (status, friends) = api(&p.app, "GET", "/api/friends", &p.friend.token, Value::Null).await;
        assert_eq!(status, 200, "{friends}");
        let challenger = friends["friends"]
            .as_array()
            .and_then(|list| {
                list.iter()
                    .find(|entry| entry["profileId"] == p.challenger.id.as_str())
            })
            .cloned()
            .expect("the challenger is a friend");
        assert_eq!(challenger["status"], "inMatch", "{challenger}");
    }

    #[tokio::test]
    async fn b49_declining_deletes_the_challenge_and_frees_the_room() {
        let p = pair().await;
        let (challenge_id, room_code) = p.challenged().await;

        let (status, body) = api(
            &p.app,
            "POST",
            &format!("/api/challenges/{challenge_id}/decline"),
            &p.friend.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        assert!(p.none_listed().await);
        let (status, body) = join_room(&p.app, &p.friend, &room_code, random_room()).await;
        assert_eq!(status, 404, "the declined challenge's room is gone: {body}");
    }

    #[tokio::test]
    async fn b49_the_challenger_cancels_which_deletes_the_challenge_and_frees_the_room() {
        let p = pair().await;
        let (challenge_id, room_code) = p.challenged().await;

        let (status, body) = api(
            &p.app,
            "DELETE",
            &format!("/api/challenges/{challenge_id}"),
            &p.challenger.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        assert!(p.none_listed().await);
        let (status, body) = join_room(&p.app, &p.friend, &room_code, random_room()).await;
        assert_eq!(status, 404, "the canceled challenge's room is gone: {body}");
    }

    #[tokio::test(start_paused = true)]
    async fn b49_a_challenge_expires_after_challenge_ttl_and_frees_its_room() {
        let p = pair().await;
        let (challenge_id, room_code) = p.challenged().await;

        advance(millis(CHALLENGE_TTL_MS) - 1).await;
        let theirs = listed(&p.app, &p.friend).await;
        assert_eq!(
            len(&theirs["incoming"]),
            1,
            "still open just before its TTL: {theirs}"
        );
        assert_eq!(theirs["incoming"][0]["challengeId"], json!(challenge_id));

        advance(2).await;
        assert!(p.none_listed().await, "expired challenges are not listed");
        let (status, body) = join_room(&p.app, &p.friend, &room_code, random_room()).await;
        assert_eq!(status, 404, "the expired challenge's room is gone: {body}");
    }

    /// The challenge rows the store holds.
    async fn rows(app: &App) -> usize {
        fake(app).lock().await.tables.social.challenges.len()
    }

    #[tokio::test(start_paused = true)]
    async fn b49_the_sweeper_deletes_every_challenge_row_once_its_ttl_has_passed() {
        let p = pair().await;
        let third = account(&p.app, 3, "Tess").await;
        befriend(&p.app, &p.challenger, &third).await;
        heartbeat(&p.app, &third).await;
        // One declined, one canceled, one never answered, one accepted by joining (last: the match
        // it starts holds the challenger).
        let (declined, _) = p.challenged().await;
        let (status, _) = api(
            &p.app,
            "POST",
            &format!("/api/challenges/{declined}/decline"),
            &p.friend.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204);
        let (canceled, _) = p.challenged().await;
        let (status, _) = api(
            &p.app,
            "DELETE",
            &format!("/api/challenges/{canceled}"),
            &p.challenger.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204);
        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &third)).await;
        assert_eq!(status, 201, "{body}");
        let (_, joined) = p.challenged().await;
        let (status, body) = join_room(&p.app, &p.friend, &joined, random_room()).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(rows(&p.app).await, 4);

        // Within its TTL, a closed challenge's row is kept (answering it again is still 204).
        sweep(&p.app).await.expect("a sweep");
        assert_eq!(rows(&p.app).await, 4);

        advance(millis(CHALLENGE_TTL_MS)).await;
        assert_eq!(sweep(&p.app).await.expect("a sweep"), 4);

        assert_eq!(rows(&p.app).await, 0, "no challenge row outlives its TTL");
        assert!(p.none_listed().await);
        assert_eq!(len(&listed(&p.app, &third).await["incoming"]), 0);
    }

    #[tokio::test]
    async fn b49_after_a_decline_the_challenger_may_challenge_the_same_friend_again() {
        let p = pair().await;
        let (challenge_id, _) = p.challenged().await;
        let (status, body) = api(
            &p.app,
            "POST",
            &format!("/api/challenges/{challenge_id}/decline"),
            &p.friend.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");

        let (_, again) = p.challenged().await;

        assert_eq!(again.chars().count(), ROOM_CODE_LENGTH);
        assert_eq!(len(&listed(&p.app, &p.friend).await["incoming"]), 1);
    }

    #[tokio::test]
    async fn b46_b49_a_block_cancels_an_open_challenge_and_frees_its_room() {
        let p = pair().await;
        let (_, code) = p.challenged().await;
        let (_, unknown) = join_room(&p.app, &p.friend, "ZZZZZZ", random_room()).await;

        let (status, body) = api(
            &p.app,
            "POST",
            "/api/blocks",
            &p.friend.token,
            json!({ "profileId": p.challenger.id }),
        )
        .await;
        assert_eq!(status, 204, "{body}");

        assert!(p.none_listed().await);
        assert!(
            fake(&p.app)
                .lock()
                .await
                .tables
                .social
                .challenges
                .iter()
                .all(|row| row.state == ChallengeState::Canceled)
        );
        let (status, body) = join_room(&p.app, &p.friend, &code, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));
    }

    // #5005 (Q14, unspecified): a join that loses a seat's compare-and-set after its claim (R890000)
    // deletes the claim, its room with it, and answers 409, but the challenge it accepted in the
    // claim's transaction stays accepted with no game: neither side lists it, nothing is pushed
    // (R3214000 pushes an accept once its game has started), the code joins as an unknown one does,
    // and the challenger may challenge the friend again.
    #[tokio::test]
    async fn a_join_that_loses_its_seat_after_the_claim_leaves_no_room_and_its_challenge_accepted() {
        let p = pair().await;
        let (challenge_id, room_code) = p.challenged().await;
        let (_, unknown) = join_room(&p.app, &p.friend, "ZZZZZZ", random_room()).await;

        // The claim and the accept commit; then the host's seat, the first one set, loses.
        fake(&p.app).lock().await.before_call = Some(Arc::new(|method: &str, _tables: &mut FakeTables| {
            if method == "profiles.setInMatch" {
                CallOutcome::Lose
            } else {
                CallOutcome::Proceed
            }
        }));
        let (status, body) = join_room(&p.app, &p.friend, &room_code, random_room()).await;
        fake(&p.app).lock().await.before_call = None;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "conflict"), "{body}");
        {
            let store = fake(&p.app);
            let data = store.lock().await;
            assert!(data.tables.matches.is_empty(), "no game started");
            assert!(
                !data.tables.rooms.iter().any(|room| room.code == room_code),
                "the claim went with its room"
            );
            let row = data
                .tables
                .social
                .challenges
                .iter()
                .find(|row| row.id == challenge_id)
                .expect("the challenge's row");
            assert_eq!(row.state, ChallengeState::Accepted);
        }
        assert!(p.none_listed().await);
        let (status, body) = join_room(&p.app, &p.friend, &room_code, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));
        // The accepted row holds no open challenge's place between the pair.
        p.challenged().await;
    }
}

// R5352000 — a challenge's accept outlives its request

mod r5352000_a_challenge_accept_outlives_its_request {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    use jackioh_server::actor::ws_server::Socket;
    use jackioh_server::app::all_started;
    use jackioh_server::db::store::StoreError;
    use jackioh_server::seats::Seat;

    use super::*;
    use crate::support::store::fake_lock;

    /// How long a test waits on a step that comes at once when the code is right.
    const STUCK: Duration = Duration::from_secs(20);

    /// A challenge whose friend's accept (the room's join) is cut off while its first store call after the
    /// claim is held, which fails when `fail` once the hold lets go. Answers `(challengeId, roomCode)`,
    /// once the join has ended on its own.
    async fn dropped_accept(p: &Pair, fail: bool) -> (String, String) {
        let (challenge_id, room_code) = p.challenged().await;
        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = Mutex::new(release_rx);
        let fences = AtomicUsize::new(0);
        fake_lock(&p.app).await.on_call = Some(Arc::new(move |called: &str| -> Result<(), StoreError> {
            // The claim's own transaction fences first; the next fence is the one after the claim.
            if called == "seats.fence" && fences.fetch_add(1, Ordering::SeqCst) == 1 {
                entered_tx.send(()).ok();
                release_rx
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .recv_timeout(STUCK)
                    .ok();
                if fail {
                    return Err(StoreError::Other("the database hiccuped".to_string()));
                }
            }
            Ok(())
        }));

        let (app, token, path) = (
            Arc::clone(&p.app),
            p.friend.token.clone(),
            format!("/api/rooms/{room_code}/join"),
        );
        let request = tokio::spawn(async move { api(&app, "POST", &path, &token, random_room()).await });
        entered.recv_timeout(STUCK).expect("the accept reached the store");
        // The request is cut off, as a client's timeout or a proxy closing the connection does.
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the accept waits on the test");
        tokio::time::timeout(STUCK, all_started(&p.app))
            .await
            .expect("the accept ran to its end");
        fake_lock(&p.app).await.on_call = None;
        (challenge_id, room_code)
    }

    async fn current_match(p: &Pair, who: &Account) -> Value {
        let (status, body) = api(&p.app, "GET", "/api/auth/me", &who.token, Value::Null).await;
        assert_eq!(status, 200, "{body}");
        body["currentMatchId"].clone()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5352000_a_challenge_accept_whose_request_is_dropped_still_starts_its_game() {
        let p = pair().await;
        dropped_accept(&p, false).await;

        let Some(Seat::Match(id)) = p.app.seats.of(&p.friend.id) else {
            panic!("the friend holds no match seat");
        };
        assert_eq!(p.app.seats.of(&p.challenger.id), Some(Seat::Match(id.clone())));
        for who in [&p.challenger, &p.friend] {
            assert_eq!(current_match(&p, who).await, json!(id));
        }
        let (socket, _frames) = Socket::channel();
        assert!(
            p.app
                .matches
                .attach(&p.app, &id, &p.challenger.id, socket)
                .await
                .is_ok()
        );
        assert!(p.none_listed().await);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5352000_a_challenge_accept_whose_request_is_dropped_and_whose_game_fails_is_put_back() {
        let p = pair().await;
        let (_, unknown) = join_room(&p.app, &p.friend, "ZZZZZZ", random_room()).await;
        let (_, room_code) = dropped_accept(&p, true).await;

        for who in [&p.challenger, &p.friend] {
            assert_eq!(current_match(&p, who).await, Value::Null);
            assert_eq!(p.app.seats.of(&who.id), None);
        }
        {
            let store = fake(&p.app);
            let data = store.lock().await;
            assert!(data.tables.matches.is_empty(), "no game started");
            assert!(
                !data.tables.rooms.iter().any(|room| room.code == room_code),
                "the room went with the join"
            );
        }
        let (status, body) = join_room(&p.app, &p.friend, &room_code, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));
        // The accepted row holds no open challenge's place between the pair.
        p.challenged().await;
    }
}

// R1689000 — a challenge lives only as long as its friendship

mod r1689000_a_challenge_lives_only_as_long_as_its_friendship {
    use super::*;

    /// What a join of a code no room holds answers `who`.
    async fn unknown_code(app: &Arc<App>, who: &Account) -> Value {
        let (status, body) = join_room(app, who, "ZZZZZZ", random_room()).await;
        assert_eq!(status, 404, "{body}");
        body
    }

    /// Whether the store still holds the unjoined room `code`.
    async fn room_open(app: &App, code: &str) -> bool {
        fake(app)
            .lock()
            .await
            .tables
            .rooms
            .iter()
            .any(|room| room.code == code && room.guest_profile_id.is_none())
    }

    #[tokio::test]
    async fn r1689000_removing_a_friend_cancels_the_open_challenges_either_way_and_frees_their_rooms() {
        let p = pair().await;
        let (_, sent) = p.challenged().await;
        let (status, body) = challenge(&p.app, &p.friend, with_friend(random_room(), &p.challenger)).await;
        assert_eq!(status, 201, "{body}");
        let received = body["roomCode"].as_str().expect("a room code").to_string();

        let (status, body) = api(
            &p.app,
            "DELETE",
            &format!("/api/friends/{}", p.friend.id),
            &p.challenger.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");

        assert!(p.none_listed().await);
        assert!(
            fake(&p.app)
                .lock()
                .await
                .tables
                .social
                .challenges
                .iter()
                .all(|row| row.state == ChallengeState::Canceled)
        );
        assert!(!room_open(&p.app, &sent).await);
        assert!(!room_open(&p.app, &received).await);
        let unknown = unknown_code(&p.app, &p.friend).await;
        let (status, body) = join_room(&p.app, &p.friend, &sent, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));
        let (status, body) = join_room(&p.app, &p.challenger, &received, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));
    }

    // #5005 (Q15): an account's deletion ends every friendship it held, so an open challenge to or
    // from it goes (0038's cascade) and its unjoined room is freed, as an unfriend frees it; the room
    // is not left open to anyone with its code.
    #[tokio::test]
    async fn r1689000_a_challenge_whose_friend_deletes_the_account_frees_its_room() {
        let p = pair().await;
        let outsider = account(&p.app, 3, "Otto").await;
        let (_, code) = p.challenged().await;
        let unknown = unknown_code(&p.app, &outsider).await;

        let (status, body) = api(&p.app, "DELETE", "/api/account", &p.friend.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");

        assert!(!room_open(&p.app, &code).await);
        let (status, body) = join_room(&p.app, &outsider, &code, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));
        let mine = listed(&p.app, &p.challenger).await;
        assert_eq!(len(&mine["incoming"]) + len(&mine["outgoing"]), 0, "{mine}");
    }

    #[tokio::test]
    async fn r1689000_a_join_by_anyone_but_a_friend_answers_what_an_unknown_code_does() {
        let p = pair().await;
        let outsider = account(&p.app, 3, "Otto").await;
        let (_, code) = p.challenged().await;
        let unknown = unknown_code(&p.app, &outsider).await;

        // Not the challenged friend: the `to_profile` mismatch.
        let (status, body) = join_room(&p.app, &outsider, &code, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));

        // Friendship removed before join; join verifies friendship validity.
        assert!(q!(p.app, friends_remove(&p.challenger.id, &p.friend.id)));
        let (status, body) = join_room(&p.app, &p.friend, &code, random_room()).await;
        assert_eq!((status, &body), (404, &unknown));
        assert!(room_open(&p.app, &code).await);
    }

    #[tokio::test]
    async fn r1689000_a_join_by_a_friend_either_of_whom_blocks_the_other_answers_what_an_unknown_code_does() {
        let p = pair().await;
        let (_, code) = p.challenged().await;
        let unknown = unknown_code(&p.app, &p.friend).await;

        // A block written around the route leaves the friendship standing, so the check's second
        // read, of the block, is what refuses.
        q!(p.app, blocks_add(&p.friend.id, &p.challenger.id, now_ms()));
        let (status, body) = join_room(&p.app, &p.friend, &code, random_room()).await;

        assert_eq!((status, &body), (404, &unknown));
        assert!(room_open(&p.app, &code).await);
    }

    #[tokio::test]
    async fn r1689000_a_friendship_ending_while_the_challenge_is_made_opens_no_challenge_and_frees_its_room()
    {
        let p = pair().await;

        // Unfriend lands between read and write hooked on rooms.create.
        fake(&p.app).lock().await.before_call = Some(Arc::new(|method: &str, tables: &mut FakeTables| {
            if method == "rooms.create" {
                tables.social.friendships.clear();
            }
            CallOutcome::Proceed
        }));
        let (status, body) = challenge(&p.app, &p.challenger, with_friend(random_room(), &p.friend)).await;
        fake(&p.app).lock().await.before_call = None;

        assert_eq!(status, 404, "{body}");
        assert!(p.none_listed().await);
        let store = fake(&p.app);
        let data = store.lock().await;
        assert!(data.tables.social.challenges.is_empty());
        assert!(data.tables.rooms.is_empty());
    }
}
