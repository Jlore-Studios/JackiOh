//! Replay sharing with friends (B52, #936): share, access, unshare, unfriend, and block behavior.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::{Action, ActionBody, GameState, PlayerId, Winner, legal_actions, reduce, seat_to_act};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::engine::{hash_state, seat_played_by};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{REPLAY_SHARES_PER_HOUR, SHARED_REPLAYS_LIST_MAX};
use jackioh_server::db::store::{MatchActionRow, MatchRow, ReplayShare, ResultRow, StoreError};

use crate::support::deps::{call, empty_test_app};
use crate::support::engine::{begun_game, decks_that_open_on_the_mulligans, install_test_cards, real_pool};
use crate::support::store::{Account, account, befriend, fake, from, q, to_json, uuid};

/// How many log actions a game runs before its seat to act concedes: one page of steps.
const PLAYED_ACTIONS: usize = 8;
/// An hour, in milliseconds: how long before its end a seeded match began.
const HOUR_MS: i64 = 3_600_000;

// Plumbing

async fn api(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body).await;
    (status, body)
}

// A finished match (as `tests/api/replays.rs` writes one)

struct Played {
    seed: String,
    decks: (Vec<String>, Vec<String>),
    log: Vec<Action>,
    last: GameState,
}

fn act(state: &GameState, log: &mut Vec<Action>, seat: PlayerId, body: ActionBody) -> GameState {
    let action = Action::new(body, seat, format!("logged-action-{}", log.len() + 1));
    let result = reduce(state, &action);
    if let Some(error) = result.error {
        panic!("{action:?} was refused: {error}");
    }
    log.push(action);
    result.state
}

/// The seat to act ends its turn when it may and otherwise takes its first legal action, until the
/// game ends or the log holds `max` actions; then the seat to act concedes.
fn played_game(seed: &str, max: usize) -> Played {
    install_test_cards();
    let decks = decks_that_open_on_the_mulligans(&real_pool(), seed);
    let mut state = begun_game(seed, decks.clone());
    let mut log = Vec::new();
    while state.result.is_none() && log.len() < max {
        let seat = seat_to_act(&state).expect("a seat to act");
        let legal = legal_actions(&state, seat);
        let body = if legal.iter().any(|body| matches!(body, ActionBody::EndTurn)) {
            ActionBody::EndTurn
        } else {
            legal.first().cloned().expect("a legal action")
        };
        state = act(&state, &mut log, seat, body);
    }
    if state.result.is_none() {
        let seat = seat_to_act(&state).expect("a seat to act");
        state = act(&state, &mut log, seat, ActionBody::Concede);
    }
    Played {
        seed: seed.to_string(),
        decks,
        log,
        last: state,
    }
}

/// A finished match between `players` (p1, p2), written as the actor and the results writer leave
/// one.
async fn seed_finished(app: &Arc<App>, id: &str, players: (&str, &str), played: &Played) {
    let ended_at = now_ms();
    let created_at = ended_at - HOUR_MS;
    let row: MatchRow = from(json!({
        "id": id,
        "seed": played.seed,
        "players": [players.0, players.1],
        "decks": [played.decks.0, played.decks.1],
        "catalogVersion": jackioh_cards::catalog_version(),
        "status": "live",
        "createdAt": created_at,
        "finishedAt": null,
        "clocks": to_json(&initial_clocks(created_at)),
    }));
    q!(app, matches_create(&row));
    let rows: Vec<MatchActionRow> = played
        .log
        .iter()
        .enumerate()
        .map(|(n, action)| MatchActionRow {
            match_id: id.to_string(),
            seq: i64::try_from(n + 1).expect("a small seq"),
            action: action.clone(),
            at: created_at,
        })
        .collect();
    q!(app, matches_append_actions(&rows));
    // The results row names the seats as the game ended (a Glitch's swap crosses them, R677).
    let (first, second) = if seat_played_by(&played.last, PlayerId::P1) == PlayerId::P1 {
        players
    } else {
        (players.1, players.0)
    };
    let ended = played.last.result.as_ref().expect("a finished game");
    let winner = match ended.winner {
        Winner::P1 => json!(first),
        Winner::P2 => json!(second),
        Winner::Draw => Value::Null,
    };
    let result: ResultRow = from(json!({
        "matchId": id,
        "players": [first, second],
        "winnerProfileId": winner,
        "reason": to_json(&ended.reason),
        "turns": played.last.turn,
        "endedAt": ended_at,
        "ratingBefore": [1000, 1000],
        "ratingAfter": [1000, 1000],
    }));
    q!(app, results_insert(&result));
    q!(app, matches_finish(id, ended_at));
    q!(app, matches_record_final_hash(id, &hash_state(&played.last)));
}

/// A, B seated in a finished match; C friends with both; D a stranger.
struct World {
    app: Arc<App>,
    match_id: String,
    a: Account,
    b: Account,
    c: Account,
    d: Account,
}

async fn world(seed: &str) -> World {
    let app = empty_test_app().await;
    let a = account(&app, 1, "Ada").await;
    let b = account(&app, 2, "Bea").await;
    let c = account(&app, 3, "Cy").await;
    let d = account(&app, 4, "Dee").await;
    befriend(&app, &a, &c).await;
    befriend(&app, &b, &c).await;
    let played = played_game(seed, PLAYED_ACTIONS);
    let match_id = uuid(700);
    seed_finished(&app, &match_id, (a.id.as_str(), b.id.as_str()), &played).await;
    World {
        app,
        match_id,
        a,
        b,
        c,
        d,
    }
}

impl World {
    async fn share(&self, sharer: &Account, friend: &Account) -> (u16, Value) {
        self.share_match(&self.match_id, sharer, friend).await
    }

    async fn share_match(&self, match_id: &str, sharer: &Account, friend: &Account) -> (u16, Value) {
        api(
            &self.app,
            "POST",
            &format!("/api/replays/{match_id}/shares"),
            &sharer.token,
            json!({ "friendId": friend.id }),
        )
        .await
    }

    /// The first page of `who`'s `GET /api/replays/:matchId`.
    async fn replay(&self, who: &Account) -> (u16, Value) {
        api(
            &self.app,
            "GET",
            &format!("/api/replays/{}", self.match_id),
            &who.token,
            Value::Null,
        )
        .await
    }

    /// What `who` gets for a match id nobody ever played.
    async fn unknown(&self, who: &Account) -> (u16, Value) {
        api(
            &self.app,
            "GET",
            &format!("/api/replays/{}", uuid(799)),
            &who.token,
            Value::Null,
        )
        .await
    }

    async fn shared_with(&self, who: &Account) -> Vec<Value> {
        let (status, body) = api(&self.app, "GET", "/api/replays/shared", &who.token, Value::Null).await;
        assert_eq!(status, 200, "{body}");
        body["shared"].as_array().expect("a shared list").clone()
    }

    /// `who` gets exactly what an unknown id gets.
    async fn assert_unknown_to(&self, who: &Account) {
        let held = self.replay(who).await;
        let unknown = self.unknown(who).await;
        assert_eq!(unknown.0, 404, "{}", unknown.1);
        assert_eq!(held, unknown);
    }
}

// B52

mod b52_sharing_a_replay {
    use super::*;

    #[tokio::test]
    async fn b52_a_seat_holder_shares_and_the_friend_reads_the_sharers_seat() {
        let w = world("share-1").await;
        w.assert_unknown_to(&w.c).await;

        let (status, body) = w.share(&w.a, &w.c).await;

        assert_eq!(status, 204, "{body}");
        let sharers = w.replay(&w.a).await;
        assert_eq!(sharers.0, 200, "{}", sharers.1);
        let friends = w.replay(&w.c).await;
        assert_eq!(friends, sharers, "the friend reads exactly the sharer's seat");
        assert_eq!(friends.1["steps"][0]["view"]["viewer"], "p1");

        let shared = w.shared_with(&w.c).await;
        assert_eq!(shared.len(), 1, "{shared:?}");
        assert_eq!(shared[0]["matchId"], json!(w.match_id));
        assert_eq!(shared[0]["sharer"]["profileId"], json!(w.a.id));
        assert_eq!(shared[0]["sharer"]["username"], json!(w.a.name));
        assert!(shared[0]["createdAt"].is_string(), "{}", shared[0]);
        assert!(
            shared[0]["endedAt"].is_string(),
            "a finished match has ended: {}",
            shared[0]
        );
        assert!(
            w.shared_with(&w.a).await.is_empty(),
            "the sharer is not shared with"
        );
    }

    #[tokio::test]
    async fn b52_the_other_seat_shares_and_the_friend_reads_that_seat() {
        let w = world("share-2").await;

        let (status, body) = w.share(&w.b, &w.c).await;

        assert_eq!(status, 204, "{body}");
        let sharers = w.replay(&w.b).await;
        assert_eq!(sharers.0, 200, "{}", sharers.1);
        assert_eq!(w.replay(&w.c).await, sharers);
        assert_ne!(w.replay(&w.c).await, w.replay(&w.a).await);
    }

    #[tokio::test]
    async fn b52_anyone_the_replay_was_not_shared_with_still_gets_the_unknown_id_answer() {
        let w = world("share-3").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);

        w.assert_unknown_to(&w.d).await;
        assert!(w.shared_with(&w.d).await.is_empty());
    }

    #[tokio::test]
    async fn b52_unsharing_ends_the_friends_access() {
        let w = world("share-4").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);

        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/replays/{}/shares/{}", w.match_id, w.c.id),
            &w.a.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        w.assert_unknown_to(&w.c).await;
        assert!(w.shared_with(&w.c).await.is_empty());
        // The sharer still reads their own seat.
        assert_eq!(w.replay(&w.a).await.0, 200);
    }

    #[tokio::test]
    async fn b52_unfriending_ends_the_friends_access() {
        let w = world("share-5").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);

        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/friends/{}", w.c.id),
            &w.a.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        w.assert_unknown_to(&w.c).await;
        assert!(w.shared_with(&w.c).await.is_empty());
    }

    #[tokio::test]
    async fn b52_b46_a_block_ends_the_friends_access_and_stops_new_shares() {
        let w = world("share-6").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);

        let (status, body) = api(
            &w.app,
            "POST",
            "/api/blocks",
            &w.c.token,
            json!({ "profileId": w.a.id }),
        )
        .await;

        assert_eq!(status, 204, "{body}");
        w.assert_unknown_to(&w.c).await;
        assert!(w.shared_with(&w.c).await.is_empty());
        assert_eq!(w.share(&w.a, &w.c).await.0, 404);
        w.assert_unknown_to(&w.c).await;
    }

    /// A second finished match, between C and D, which C shares with A: a share the other way.
    async fn shared_back(w: &World) -> String {
        let played = played_game("share-back", PLAYED_ACTIONS);
        let match_id = uuid(701);
        seed_finished(&w.app, &match_id, (w.c.id.as_str(), w.d.id.as_str()), &played).await;
        let (status, body) = w.share_match(&match_id, &w.c, &w.a).await;
        assert_eq!(status, 204, "{body}");
        match_id
    }

    /// No share left between A and C, either way: their rows are gone, not merely unread.
    async fn assert_no_share_between_a_and_c(w: &World, back: &str) {
        let left: Vec<Value> = fake(&w.app)
            .lock()
            .await
            .tables
            .replay_shares
            .iter()
            .filter(|row| {
                (row.sharer == w.a.id && row.friend == w.c.id)
                    || (row.sharer == w.c.id && row.friend == w.a.id)
            })
            .map(to_json)
            .collect();
        assert!(left.is_empty(), "{left:?}");
        w.assert_unknown_to(&w.c).await;
        assert!(w.shared_with(&w.c).await.is_empty());
        assert!(w.shared_with(&w.a).await.is_empty());
        let (status, body) = api(
            &w.app,
            "GET",
            &format!("/api/replays/{back}"),
            &w.a.token,
            Value::Null,
        )
        .await;
        assert_eq!((status, body), w.unknown(&w.a).await);
    }

    #[tokio::test]
    async fn b52_b45_an_unfriend_either_way_deletes_the_shares_so_friends_again_read_none() {
        for sharer_removes in [true, false] {
            let w = world("share-10").await;
            assert_eq!(w.share(&w.a, &w.c).await.0, 204);
            let back = shared_back(&w).await;
            assert_eq!(w.shared_with(&w.a).await.len(), 1);
            let (who, whom) = if sharer_removes {
                (&w.a, &w.c)
            } else {
                (&w.c, &w.a)
            };

            let (status, body) = api(
                &w.app,
                "DELETE",
                &format!("/api/friends/{}", whom.id),
                &who.token,
                Value::Null,
            )
            .await;
            assert_eq!(status, 204, "{body}");
            befriend(&w.app, &w.c, &w.a).await;

            assert_no_share_between_a_and_c(&w, &back).await;
        }
    }

    #[tokio::test]
    async fn b52_b46_a_block_either_way_deletes_the_shares_so_unblocked_friends_read_none() {
        for sharer_blocks in [true, false] {
            let w = world("share-11").await;
            assert_eq!(w.share(&w.a, &w.c).await.0, 204);
            let back = shared_back(&w).await;
            let (who, whom) = if sharer_blocks { (&w.a, &w.c) } else { (&w.c, &w.a) };

            let (status, body) = api(
                &w.app,
                "POST",
                "/api/blocks",
                &who.token,
                json!({ "profileId": whom.id }),
            )
            .await;
            assert_eq!(status, 204, "{body}");
            let (status, body) = api(
                &w.app,
                "DELETE",
                &format!("/api/blocks/{}", whom.id),
                &who.token,
                Value::Null,
            )
            .await;
            assert_eq!(status, 204, "{body}");
            befriend(&w.app, &w.a, &w.c).await;

            assert_no_share_between_a_and_c(&w, &back).await;
        }
    }

    #[tokio::test]
    async fn b52_an_unfriend_leaves_the_shares_with_other_friends() {
        let w = world("share-12").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);
        befriend(&w.app, &w.a, &w.d).await;
        assert_eq!(w.share(&w.a, &w.d).await.0, 204);

        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/friends/{}", w.c.id),
            &w.a.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");

        assert_eq!(w.shared_with(&w.d).await.len(), 1);
        assert_eq!(w.replay(&w.d).await, w.replay(&w.a).await);
    }

    #[tokio::test]
    async fn b52_sharing_with_a_player_who_is_not_a_friend_is_404() {
        let w = world("share-7").await;

        let (status, body) = w.share(&w.a, &w.d).await;

        assert_eq!(status, 404, "{body}");
        w.assert_unknown_to(&w.d).await;
        assert!(w.shared_with(&w.d).await.is_empty());
    }

    #[tokio::test]
    async fn b52_sharing_a_match_the_caller_held_no_seat_in_is_404() {
        let w = world("share-8").await;

        // C is A's friend but held no seat.
        let (status, body) = w.share(&w.c, &w.a).await;

        assert_eq!(status, 404, "{body}");
        assert!(w.shared_with(&w.a).await.is_empty());
    }

    #[tokio::test]
    async fn b52_sharing_an_unknown_match_is_404() {
        let w = world("share-9").await;

        let (status, body) = w.share_match(&uuid(798), &w.a, &w.c).await;

        assert_eq!(status, 404, "{body}");
        assert!(w.shared_with(&w.c).await.is_empty());
    }

    #[tokio::test]
    async fn b52_sharing_a_match_whose_log_the_purge_took_is_404_and_lists_nothing() {
        let w = world("share-purged").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);
        assert_eq!(w.shared_with(&w.c).await.len(), 1);

        // The retention purge takes the log; the share row itself stays.
        fake(&w.app)
            .lock()
            .await
            .tables
            .match_actions
            .retain(|row| row.match_id != w.match_id);

        // Sharing again answers what a match the caller held no seat in answers.
        let (status, body) = w.share(&w.a, &w.c).await;
        let (_, unknown_body) = w.share_match(&uuid(798), &w.a, &w.c).await;
        assert_eq!(status, 404, "{body}");
        assert_eq!(body, unknown_body);
        // The friend's list leaves the match out, and its replay route answers what an
        // unknown id answers, while the seat holder's own replay is gone (410), as before.
        assert!(w.shared_with(&w.c).await.is_empty());
        w.assert_unknown_to(&w.c).await;
        let (status, body) = w.replay(&w.a).await;
        assert_eq!(status, 410, "{body}");
    }

    #[tokio::test]
    async fn b52_sharing_reads_no_action_log() {
        let w = world("share-no-log").await;
        // The emptiness check is asked of the store without reading the log (#1825).
        fake(&w.app).lock().await.on_call = Some(Arc::new(|called: &str| {
            if called == "matches.actions" {
                Err(StoreError::Other("sharing read a log".to_string()))
            } else {
                Ok(())
            }
        }));

        assert_eq!(w.share(&w.a, &w.c).await.0, 204);

        fake(&w.app).lock().await.on_call = None;
        assert_eq!(w.shared_with(&w.c).await.len(), 1);
    }

    #[tokio::test]
    async fn b52_the_shared_list_holds_the_newest_shared_replays_list_max() {
        let w = world("share-cap").await;
        let played = played_game("share-cap", PLAYED_ACTIONS);
        let now = now_ms();
        for n in 0..=SHARED_REPLAYS_LIST_MAX {
            let match_id = uuid(800 + n);
            seed_finished(&w.app, &match_id, (w.a.id.as_str(), w.b.id.as_str()), &played).await;
            q!(
                w.app,
                shares_put(&ReplayShare {
                    match_id,
                    sharer: w.a.id.clone(),
                    friend: w.c.id.clone(),
                    created_at: now + n,
                })
            );
        }

        let listed = w.shared_with(&w.c).await;

        assert_eq!(listed.len(), SHARED_REPLAYS_LIST_MAX as usize);
        assert_eq!(listed[0]["matchId"], json!(uuid(800 + SHARED_REPLAYS_LIST_MAX)));
        assert!(
            listed.iter().all(|entry| entry["matchId"] != json!(uuid(800))),
            "the oldest share fell off the list"
        );
    }
}

// R1435000: the sharer reads back who it shared a replay with

mod r1435000_the_sharer_reads_its_shares {
    use super::*;

    /// `who`'s `GET /api/replays/:matchId/shares`.
    async fn shares_of(w: &World, match_id: &str, who: &Account) -> (u16, Value) {
        api(
            &w.app,
            "GET",
            &format!("/api/replays/{match_id}/shares"),
            &who.token,
            Value::Null,
        )
        .await
    }

    async fn friend_ids(w: &World, who: &Account) -> Value {
        let (status, body) = shares_of(w, &w.match_id, who).await;
        assert_eq!(status, 200, "{body}");
        body["friendIds"].clone()
    }

    #[tokio::test]
    async fn r1435000_the_sharer_reads_the_friends_it_shared_with_until_it_takes_one_back() {
        let w = world("share-mine-1").await;
        assert_eq!(friend_ids(&w, &w.a).await, json!([]));

        assert_eq!(w.share(&w.a, &w.c).await.0, 204);
        // The other seat's share with the same friend is that seat's, not this one's.
        assert_eq!(w.share(&w.b, &w.c).await.0, 204);

        assert_eq!(friend_ids(&w, &w.a).await, json!([w.c.id]));
        assert_eq!(friend_ids(&w, &w.b).await, json!([w.c.id]));

        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/replays/{}/shares/{}", w.match_id, w.c.id),
            &w.a.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(friend_ids(&w, &w.a).await, json!([]));
        assert_eq!(friend_ids(&w, &w.b).await, json!([w.c.id]));
    }

    #[tokio::test]
    async fn r1435000_a_share_the_friend_can_no_longer_read_is_not_listed() {
        let w = world("share-mine-2").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);

        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/friends/{}", w.c.id),
            &w.a.token,
            Value::Null,
        )
        .await;

        assert_eq!(status, 204, "{body}");
        assert_eq!(friend_ids(&w, &w.a).await, json!([]));
    }

    #[tokio::test]
    async fn r1435000_anyone_who_held_no_seat_gets_what_an_unknown_match_gets() {
        let w = world("share-mine-3").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);

        let unknown = shares_of(&w, &uuid(797), &w.a).await;
        assert_eq!(unknown.0, 404, "{}", unknown.1);
        // The friend it was shared with and a stranger held no seat: neither learns anything.
        assert_eq!(shares_of(&w, &w.match_id, &w.c).await, unknown);
        assert_eq!(shares_of(&w, &w.match_id, &w.d).await, unknown);
        // And a seat holder's answer for a match id that is no UUID is the same.
        assert_eq!(shares_of(&w, "not-a-match", &w.a).await, unknown);
    }
}

// R4039000: a share tells the friend in its notification feed

mod r4039000_the_share_feed {
    use super::*;
    use crate::support::store::feed;

    /// `who`'s `replayShared` rows as `(actor, subject)`, newest first.
    async fn shares_told(w: &World, who: &Account) -> Vec<(Value, Value)> {
        feed(&w.app, who).await["notifications"]
            .as_array()
            .expect("a page of rows")
            .iter()
            .filter(|row| row["kind"] == "replayShared")
            .map(|row| (row["actor"]["profileId"].clone(), row["subject"].clone()))
            .collect()
    }

    #[tokio::test]
    async fn r4039000_a_share_tells_the_friend() {
        let w = world("share-feed").await;
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(
            shares_told(&w, &w.c).await,
            vec![(json!(w.a.id), json!(w.match_id))]
        );
        for who in [&w.a, &w.b, &w.d] {
            assert_eq!(shares_told(&w, who).await, Vec::new(), "{}", who.name);
        }
        // A share refused (a stranger) tells nobody.
        let (status, _) = w.share(&w.a, &w.d).await;
        assert_eq!(status, 404);
        assert_eq!(shares_told(&w, &w.d).await, Vec::new());
    }
}

mod r4233000_read_on_open {
    //! R4233000 (#4233): a friend's read of a replay shared with them marks its `replayShared`
    //! row read.
    use super::*;
    use crate::support::store::feed;

    #[tokio::test]
    async fn r4233000_a_friends_read_of_a_shared_replay_marks_its_row() {
        let w = world("share-read").await;
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 204, "{body}");
        let rows = feed(&w.app, &w.c).await;
        assert_eq!(rows["unread"], 1, "{rows}");
        assert_eq!(rows["notifications"][0]["kind"], "replayShared", "{rows}");
        assert_eq!(rows["notifications"][0]["read"], false, "{rows}");

        // Opening the shared replay marks its row read; the row stays listed.
        let (status, body) = w.replay(&w.c).await;
        assert_eq!(status, 200, "{body}");
        let rows = feed(&w.app, &w.c).await;
        assert_eq!(rows["unread"], 0, "{rows}");
        assert_eq!(rows["notifications"][0]["kind"], "replayShared", "{rows}");
        assert_eq!(rows["notifications"][0]["read"], true, "{rows}");

        // The sharer's own opens mark nothing: their count stands as it was.
        let before = feed(&w.app, &w.a).await["unread"].clone();
        let (status, _) = w.replay(&w.a).await;
        assert_eq!(status, 200);
        assert_eq!(feed(&w.app, &w.a).await["unread"], before);
    }

    /// #4291 (F10): a seat may share the match with the other seat, a friend of theirs; that friend's
    /// read is a read of a replay shared with them too, though they read it as their own seat.
    #[tokio::test]
    async fn r4233000_a_seated_friends_read_of_a_replay_shared_with_them_marks_its_row() {
        let w = world("share-read-seated").await;
        befriend(&w.app, &w.a, &w.b).await;
        let before = feed(&w.app, &w.b).await["unread"].as_i64().expect("unread");
        let (status, body) = w.share(&w.a, &w.b).await;
        assert_eq!(status, 204, "{body}");
        let rows = feed(&w.app, &w.b).await;
        assert_eq!(rows["unread"], before + 1, "{rows}");
        assert_eq!(rows["notifications"][0]["kind"], "replayShared", "{rows}");
        assert_eq!(rows["notifications"][0]["read"], false, "{rows}");

        let (status, body) = w.replay(&w.b).await;
        assert_eq!(status, 200, "{body}");
        let rows = feed(&w.app, &w.b).await;
        assert_eq!(rows["unread"], before, "{rows}");
        assert_eq!(rows["notifications"][0]["kind"], "replayShared", "{rows}");
        assert_eq!(rows["notifications"][0]["read"], true, "{rows}");
    }

    /// #4291 (F11): both seats share the match with one friend, two rows on one subject; the friend's
    /// one read marks both.
    #[tokio::test]
    async fn r4233000_one_read_marks_every_sharers_row_for_the_match() {
        let w = world("share-read-twice").await;
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 204, "{body}");
        let (status, body) = w.share(&w.b, &w.c).await;
        assert_eq!(status, 204, "{body}");
        let shared = |rows: &Value| -> Vec<(Value, Value)> {
            rows["notifications"]
                .as_array()
                .expect("notifications")
                .iter()
                .filter(|row| row["kind"] == "replayShared")
                .map(|row| (row["actor"]["profileId"].clone(), row["read"].clone()))
                .collect()
        };
        let rows = feed(&w.app, &w.c).await;
        assert_eq!(
            shared(&rows),
            vec![(json!(w.b.id), json!(false)), (json!(w.a.id), json!(false))],
            "{rows}"
        );
        let before = rows["unread"].as_i64().expect("unread");

        let (status, body) = w.replay(&w.c).await;
        assert_eq!(status, 200, "{body}");
        let rows = feed(&w.app, &w.c).await;
        assert_eq!(rows["unread"], before - 2, "{rows}");
        assert_eq!(
            shared(&rows),
            vec![(json!(w.b.id), json!(true)), (json!(w.a.id), json!(true))],
            "{rows}"
        );
    }
}

mod r4391000_share_limits {
    //! R4391000 (#4391): a share already held tells the friend nothing again, and an account's
    //! shares count against an hourly limit.
    use super::*;
    use crate::support::store::{advance, feed};

    async fn unshare(w: &World, sharer: &Account, friend: &Account) {
        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/replays/{}/shares/{}", w.match_id, friend.id),
            &sharer.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
    }

    #[tokio::test]
    async fn r4391000_a_share_already_held_answers_204_and_tells_the_friend_nothing_again() {
        let w = world("share-quiet").await;
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 204, "{body}");
        let first = feed(&w.app, &w.c).await;
        assert_eq!(first["unread"], 1, "{first}");
        assert_eq!(first["notifications"][0]["kind"], "replayShared", "{first}");
        // The friend reads it.
        let (status, body) = w.replay(&w.c).await;
        assert_eq!(status, 200, "{body}");
        let read = feed(&w.app, &w.c).await;
        assert_eq!(read["unread"], 0, "{read}");
        assert_eq!(read["notifications"][0]["read"], true, "{read}");

        // Sharing it again answers 204 and changes nothing.
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 204, "{body}");
        let again = feed(&w.app, &w.c).await;
        assert_eq!(again["unread"], 0, "{again}");
        assert_eq!(again["notifications"], read["notifications"], "{again}");
        assert_eq!(w.shared_with(&w.c).await.len(), 1);

        // Unsharing, then sharing, writes a fresh row and tells again.
        unshare(&w, &w.a, &w.c).await;
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 204, "{body}");
        let fresh = feed(&w.app, &w.c).await;
        assert_eq!(fresh["unread"], 1, "{fresh}");
    }

    #[tokio::test(start_paused = true)]
    async fn r4391000_past_replay_shares_per_hour_a_share_answers_429_until_the_hour_has_passed() {
        let w = world("share-limit").await;
        for n in 0..REPLAY_SHARES_PER_HOUR {
            let (status, body) = w.share(&w.a, &w.c).await;
            assert_eq!(status, 204, "share {n}: {body}");
        }
        unshare(&w, &w.a, &w.c).await;
        let before = feed(&w.app, &w.c).await;

        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 429, "{body}");
        assert_eq!(body["error"]["code"], "rate_limited", "{body}");
        assert!(
            body["error"]["details"]["retryAfterMs"].as_i64().unwrap_or(0) > 0,
            "{body}"
        );
        assert!(
            w.shared_with(&w.c).await.is_empty(),
            "the refused share wrote nothing"
        );
        assert_eq!(feed(&w.app, &w.c).await["unread"], before["unread"]);

        // Another account's allowance is its own.
        let (status, body) = w.share(&w.b, &w.c).await;
        assert_eq!(status, 204, "{body}");

        advance(3_600_001_u64).await;
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(w.shared_with(&w.c).await.len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn r4391000_a_refused_share_still_counts_against_the_limit() {
        let w = world("share-refused-counts").await;
        for n in 0..REPLAY_SHARES_PER_HOUR {
            let (status, body) = w.share(&w.a, &w.d).await;
            assert_eq!(status, 404, "attempt {n}: {body}");
        }
        let (status, body) = w.share(&w.a, &w.c).await;
        assert_eq!(status, 429, "{body}");
    }
}

mod r5604000_take_back {
    //! R5604000 (#5604): a share taken back, or ended by an unfriending, stops counting toward
    //! the friend's unread bell, while its row stays listed under Recent, unread; sharing again
    //! writes a fresh row that counts.
    use super::*;
    use crate::support::store::feed;

    /// C's `replayShared` rows, newest first (the feed also holds the befriending rows).
    fn shared_rows(body: &Value) -> Vec<Value> {
        body["notifications"]
            .as_array()
            .expect("rows")
            .iter()
            .filter(|row| row["kind"] == "replayShared")
            .cloned()
            .collect()
    }

    /// The sharer's take-back of a share with a friend: 204.
    async fn unshare(w: &World, sharer: &Account, friend: &Account) {
        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/replays/{}/shares/{}", w.match_id, friend.id),
            &sharer.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
    }

    #[tokio::test]
    async fn r5604000_a_share_taken_back_stops_counting_and_stays_listed_until_reshared() {
        let w = world("share-gone-1").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);
        let first = feed(&w.app, &w.c).await;
        assert_eq!(first["unread"], 1, "{first}");
        assert_eq!(shared_rows(&first).len(), 1, "{first}");
        assert_eq!(shared_rows(&first)[0]["read"], false, "{first}");

        unshare(&w, &w.a, &w.c).await;
        let gone = feed(&w.app, &w.c).await;
        assert_eq!(gone["unread"], 0, "{gone}");
        assert_eq!(shared_rows(&gone).len(), 1, "{gone}");
        assert_eq!(shared_rows(&gone)[0]["read"], false, "{gone}");
        assert!(w.shared_with(&w.c).await.is_empty());

        // Sharing again writes a fresh row that counts.
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);
        let fresh = feed(&w.app, &w.c).await;
        assert_eq!(fresh["unread"], 1, "{fresh}");
        assert_eq!(shared_rows(&fresh).len(), 1, "{fresh}");
    }

    #[tokio::test]
    async fn r5604000_one_seats_take_back_leaves_the_other_seats_row_counting() {
        let w = world("share-gone-2").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);
        assert_eq!(w.share(&w.b, &w.c).await.0, 204);
        assert_eq!(feed(&w.app, &w.c).await["unread"], 2);

        unshare(&w, &w.a, &w.c).await;
        let rows = feed(&w.app, &w.c).await;
        assert_eq!(rows["unread"], 1, "{rows}");
        assert_eq!(shared_rows(&rows).len(), 2, "{rows}");
        assert!(
            w.shared_with(&w.c)
                .await
                .iter()
                .all(|entry| entry["sharer"]["profileId"] == json!(w.b.id))
        );
    }

    #[tokio::test]
    async fn r5604000_an_unfriending_stops_counting_a_share() {
        let w = world("share-gone-3").await;
        assert_eq!(w.share(&w.a, &w.c).await.0, 204);
        assert_eq!(feed(&w.app, &w.c).await["unread"], 1);

        let (status, body) = api(
            &w.app,
            "DELETE",
            &format!("/api/friends/{}", w.c.id),
            &w.a.token,
            Value::Null,
        )
        .await;
        assert_eq!(status, 204, "{body}");
        let rows = feed(&w.app, &w.c).await;
        assert_eq!(rows["unread"], 0, "{rows}");
        assert_eq!(rows["notifications"][0]["kind"], "replayShared", "{rows}");
        assert_eq!(rows["notifications"][0]["read"], false, "{rows}");
    }
}
