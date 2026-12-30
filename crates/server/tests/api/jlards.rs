//! Jlore Jlards on the server (SPEC §9.5, §9.12, issue #10375): its switch (R10375003), its queue, rooms,
//! lobbies and challenges, and the ladder of its own a game of it moves (R10375000).

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_server::api::queue::try_pair;
use jackioh_server::app::App;
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};

use crate::support::deps::{TestAppOptions, add_user, call, env_with, test_app_with};
use crate::support::store::{Account, account, befriend, fake_lock, q, uuid};

const CONSTANTS: &str = "/api/jlards/constants";

/// An app with `JLARDS` as given, outside end-to-end mode, over `db` when one is handed on.
async fn app_over(switch: &str, db: Option<jackioh_server::db::store::Db>) -> Arc<App> {
    test_app_with(TestAppOptions {
        env: vec![("JLARDS".to_string(), switch.to_string())],
        e2e: false,
        skip_fixtures: true,
        db,
        ..TestAppOptions::default()
    })
    .await
}

async fn app(switch: &str) -> Arc<App> {
    app_over(switch, None).await
}

/// `open`'s store behind a server whose switch is off, as a deploy that closes the mode leaves it, with the
/// same people signed in.
async fn closed_over(open: &Arc<App>, people: &[&Account]) -> Arc<App> {
    let closed = app_over("off", Some(open.db.clone())).await;
    for who in people {
        let n: u32 = who
            .id
            .rsplit('-')
            .next()
            .and_then(|tail| tail.trim_start_matches('0').parse().ok())
            .expect("uuid(n)");
        assert_eq!(who.id, uuid(n), "an account of `account`'s");
        assert_eq!(
            add_user(&closed, &format!("user-{n}"), &format!("user-{n}@example.test"), true),
            who.token
        );
    }
    closed
}

async fn two(app: &Arc<App>) -> (Account, Account) {
    (account(app, 1, "Ana").await, account(app, 2, "Bo").await)
}

async fn post(app: &Arc<App>, who: &Account, path: &str, body: Value) -> (u16, Value) {
    let (status, _, answer) = call(app, "POST", path, Some(&who.token), body).await;
    (status, answer)
}

async fn get(app: &Arc<App>, who: &Account, path: &str) -> Value {
    let (status, _, answer) = call(app, "GET", path, Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{path}: {answer}");
    answer
}

async fn matches_made(app: &App) -> usize {
    fake_lock(app).await.tables.matches.iter().filter(|row| !row.players.1.is_empty()).count()
}

#[test]
fn r10375003_jlards_takes_on_or_off_and_is_off_unset() {
    let on = |extra: &[(&str, &str)]| load_env(&env_with(extra)).expect("a valid environment").jlards;
    assert!(!on(&[]), "off unless it is set");
    assert!(!on(&[("JLARDS", " ")]));
    assert!(!on(&[("JLARDS", "off")]));
    assert!(!on(&[("BATTLEGROUNDS", "on")]), "one mode's switch opens no other");
    assert!(on(&[("JLARDS", "on")]));
    let refused = load_env(&env_with(&[("JLARDS", "yes")])).expect_err("only on or off").to_string();
    assert!(refused.contains("JLARDS") && refused.contains("'on'") && refused.contains("'off'"), "{refused}");
    assert!(SERVER_ONLY_ENV_VARS.contains(&"JLARDS"));
}

#[tokio::test(start_paused = true)]
async fn r10375003_the_client_is_told_whether_the_mode_is_open() {
    for (switch, open) in [("on", true), ("off", false)] {
        let app = app(switch).await;
        let (who, _) = two(&app).await;
        assert_eq!(get(&app, &who, "/api/auth/me").await["jlardsOpen"], json!(open));
        let (status, _, body) = call(&app, "GET", CONSTANTS, None, Value::Null).await;
        let (unknown, _, nothing) = call(&app, "GET", "/api/jlards/nothing", None, Value::Null).await;
        if open {
            assert_eq!((status, body), (200, json!({ "open": true })));
        } else {
            assert_eq!((status, body), (unknown, nothing), "a route that is not there");
        }
    }
}

/// Every body that names a mode, with the mode closed: answered as a mode the server never had.
#[tokio::test(start_paused = true)]
async fn r10375003_no_door_takes_the_mode_while_it_is_closed() {
    let app = app("off").await;
    let (a, b) = two(&app).await;
    befriend(&app, &a, &b).await;
    let of = |mode: &str| {
        [
            ("/api/queue", json!({ "mode": mode })),
            ("/api/rooms", json!({ "mode": mode })),
            ("/api/challenges", json!({ "friendId": b.id, "mode": mode })),
            ("/api/lobbies", json!({ "format": "duel", "mode": mode })),
            ("/api/daily/seeks", json!({ "mode": mode, "perMoveDays": 1 })),
        ]
    };
    for ((path, asked), (_, unknown)) in of("jlards").into_iter().zip(of("jlord")) {
        let refused = post(&app, &a, path, asked).await;
        assert!((400..500).contains(&refused.0), "{path}: {refused:?}");
        assert_eq!(refused, post(&app, &a, path, unknown).await, "{path}");
    }
    let (_, room) = post(&app, &a, "/api/rooms", json!({ "mode": "random" })).await;
    let code = room["code"].as_str().expect("a room").to_string();
    let (status, body) =
        post(&app, &b, &format!("/api/rooms/{code}/join"), json!({ "mode": "jlards" })).await;
    assert_eq!((status, &body["error"]["code"]), (400, &json!("bad_request")), "{body}");
    assert_eq!(matches_made(&app).await, 0);
    // Its ladder reads as one the server does not know, which is Constructed (R2778000).
    assert_eq!(get(&app, &a, "/api/ranked?ladder=jlards").await["ladder"], "constructed");
    assert_eq!(get(&app, &a, "/api/leaderboard?ladder=jlards").await["ladder"], "constructed");
}

/// What a deploy that closes the mode finds: a ticket, a room, a lobby and a finished game of it.
#[tokio::test(start_paused = true)]
async fn r10375003_what_was_opened_before_the_mode_closed_starts_nothing() {
    let open = app("on").await;
    let a = account(&open, 1, "Ana").await;
    let c = account(&open, 3, "Cy").await;
    let d = account(&open, 4, "Di").await;
    let (status, body) = post(&open, &a, "/api/queue", json!({ "mode": "jlards" })).await;
    assert_eq!(status, 200, "{body}");
    let (status, room) = post(&open, &c, "/api/rooms", json!({ "mode": "jlards" })).await;
    assert_eq!((status, &room["mode"]), (200, &json!("jlards")), "{room}");
    let (status, lobby) =
        post(&open, &c, "/api/lobbies", json!({ "format": "duel", "mode": "jlards" })).await;
    assert_eq!(status, 201, "{lobby}");
    let lobby = format!("/api/lobbies/{}", lobby["code"].as_str().expect("a lobby"));
    assert_eq!(post(&open, &d, &format!("{lobby}/enter"), Value::Null).await.0, 200);
    for who in [&c, &d] {
        let (status, body) = post(&open, who, &format!("{lobby}/pick"), json!({ "mode": "jlards" })).await;
        assert_eq!(status, 204, "{body}");
        assert_eq!(post(&open, who, &format!("{lobby}/ready"), json!({ "ready": true })).await.0, 204);
    }

    let closed = closed_over(&open, &[&a, &c, &d]).await;
    assert_eq!(q!(closed, tickets_list_open()).len(), 1, "premise: the ticket outlived the deploy");
    assert_eq!(try_pair(&closed).await.expect("a sweep").made, 0);
    let open_tickets = q!(closed, tickets_list_open());
    assert!(open_tickets.is_empty(), "canceled, so nobody waits for a game that cannot come");
    let code = room["code"].as_str().expect("a room");
    for mode in ["jlards", "random"] {
        let (status, body) =
            post(&closed, &d, &format!("/api/rooms/{code}/join"), json!({ "mode": mode })).await;
        assert!((400..500).contains(&status), "{mode}: {body}");
    }
    let (status, body) = post(&closed, &c, &format!("{lobby}/start"), Value::Null).await;
    assert_eq!(
        (status, &body["error"]["message"]),
        (409, &json!("Jlore Jlards is closed right now.")),
        "{body}"
    );
    assert_eq!(matches_made(&closed).await, 0);
}
