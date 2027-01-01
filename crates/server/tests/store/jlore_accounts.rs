//! #10222: `public.jlore_accounts` (`db::jlore`), on the Amplify half alone, where the login's players are.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use jackioh_server::auth::AuthError;
use jackioh_server::auth::amplify::{Admin, AmplifyAuth, AmplifyAuthInput, Backend};
use jackioh_server::aws::{AwsKey, Signer};
use jackioh_server::db::Db;
use jackioh_server::db::amplify::{Accounts, SeenAccount};
use jackioh_server::db::store::PlayerStatsListOptions;
use jackioh_server::jlore::moving::{Moved, ask_login, move_players, no_way_in};
use jackioh_server::jlore::{Login, Person, Standing};
use serde_json::{Value, json};

use super::amplify_accounts::{emptied, in_amplify, not_in_amplify};
use super::contract::{PG_SERIAL, database_url};

const ID: &str = "abcdefghijklmnopqrstuvwx27";

fn person(standing: Standing, version: i64) -> Person {
    Person {
        jlore_id: ID.to_string(),
        standing,
        version,
        handle: "alice".to_string(),
        display_name: "Alice".to_string(),
        signed_out_at: 1_800_000_000_500,
    }
}

#[tokio::test]
async fn r10222002_the_row_keeps_the_newest_word_and_goes_with_the_account() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let auth_id = "zJlore00000000000000000000000000";
    not_in_amplify(&url, auth_id).await;
    let pool = emptied(&url).await;
    in_amplify(&url, auth_id).await;
    let accounts = Accounts::Pg(pool.clone());
    let seen = SeenAccount { auth_id: auth_id.to_string(), email: None, email_verified: false };
    let user_id = accounts.seen(&seen).await.expect("the write").expect("a live account");

    assert_eq!(
        accounts.heard(&person(Standing::Active, 1)).await.expect("the write"),
        None,
        "nobody we know"
    );
    assert!(accounts.is_from_before(auth_id).await.expect("the read"));
    accounts.link(&user_id, ID).await.expect("the write");
    accounts.link(&user_id, ID).await.expect("the same again");
    assert!(!accounts.is_from_before(auth_id).await.expect("the read"), "R10222008");
    assert!(!accounts.is_from_before("zNobody").await.expect("the read"), "R10222008");
    assert_eq!(accounts.linked(ID).await.expect("the read"), None, "the login has not answered yet");
    assert_eq!(accounts.player_of(ID).await.expect("the read").as_deref(), Some(user_id.as_str()));
    assert_eq!(accounts.jlore_id_of(&user_id).await.expect("the read").as_deref(), Some(ID));
    let age: i16 = sqlx::query_scalar("select min_age from public.age_checks where profile_id = $1::uuid")
        .bind(&user_id)
        .fetch_one(&pool)
        .await
        .expect("R10222001: the login asked for an age");
    assert_eq!(age, 13);

    let hear = async |standing, version| accounts.heard(&person(standing, version)).await.expect("the write");
    assert_eq!(hear(Standing::Active, 2).await.as_deref(), Some(user_id.as_str()));
    accounts.has_address(ID).await.expect("the write");
    let held = accounts.linked(ID).await.expect("the read").expect("a row");
    assert_eq!(
        (held.standing, held.signed_out_at, held.has_address),
        (Standing::Active, 1_800_000_000_500, true)
    );
    for old in [1, 2] {
        assert_eq!(hear(Standing::Banned, old).await, None, "version {old}");
    }

    // On the public list of players while the account stands, and only then.
    sqlx::query("insert into public.player_stats (profile_id, stats) values ($1::uuid, '{\"games\": 1}')")
        .bind(&user_id)
        .execute(&pool)
        .await
        .expect("a player with a game");
    let db = Db::Pg(pool.clone(), super::test_only_engine_keys());
    let options: PlayerStatsListOptions =
        serde_json::from_value(json!({ "limit": 10, "offset": 0 })).expect("options");
    let mut version = 2;
    for (standing, listed) in [
        (Standing::Active, 1),
        (Standing::Closed, 0),
        (Standing::Active, 1),
        (Standing::Locked, 1),
        (Standing::Banned, 0),
    ] {
        version += 1;
        assert!(hear(standing, version).await.is_some());
        let mut tx = db.begin(None).await.expect("a transaction");
        let people = tx.player_stats_list_public(&options).await.expect("the list");
        tx.commit().await.expect("the commit");
        assert_eq!(people.len(), listed, "{standing:?}");
    }

    // A deletion that stopped after the profile still finds the account.
    sqlx::query("delete from public.profiles where id = $1::uuid")
        .bind(&user_id)
        .execute(&pool)
        .await
        .expect("gone");
    assert!(accounts.player_of(ID).await.expect("the read").is_some());
    not_in_amplify(&url, auth_id).await;
    assert_eq!(accounts.player_of(ID).await.expect("the read"), None);
    pool.close().await;
}

#[tokio::test]
async fn r10222006_a_player_goes_by_the_name_the_login_last_gave() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let ids = ["abcdefghijklmnopqrstuvwx22", "abcdefghijklmnopqrstuvwx33"];
    let auth_ids = ["zJloreName0000000000000000000001", "zJloreName0000000000000000000002"];
    for auth_id in auth_ids {
        not_in_amplify(&url, auth_id).await;
    }
    let pool = emptied(&url).await;
    let accounts = Accounts::Pg(pool.clone());
    let mut players = Vec::new();
    for (auth_id, id) in auth_ids.into_iter().zip(ids) {
        in_amplify(&url, auth_id).await;
        let seen = SeenAccount { auth_id: auth_id.to_string(), email: None, email_verified: false };
        let player = accounts.seen(&seen).await.expect("the write").expect("a live account");
        accounts.link(&player, id).await.expect("the write");
        players.push(player);
    }
    let hear = async |who: usize, version, standing, display_name: &str, handle: &str| {
        let person = Person {
            jlore_id: ids[who].to_string(),
            standing,
            version,
            handle: handle.to_string(),
            display_name: display_name.to_string(),
            signed_out_at: 0,
        };
        assert!(accounts.heard(&person).await.expect("the write").is_some());
    };
    let db = Db::Pg(pool.clone(), super::test_only_engine_keys());
    let names = async || {
        let mut names = Vec::new();
        let mut tx = db.begin(None).await.expect("a transaction");
        for player in &players {
            let profile = tx.profiles_get_by_id(player).await.expect("the read").expect("a profile");
            assert!(profile.username_prompted, "asked for no name here");
            names.push(profile.username());
        }
        tx.commit().await.expect("the commit");
        names
    };

    hear(0, 1, Standing::Active, "Max", "max_g").await;
    hear(1, 1, Standing::Active, "Max", "Maxine").await;
    assert_eq!(names().await, ["Max @max_g", "Max @Maxine"], "one display name, two players");

    // The second takes the handle the first gave up, and that news comes first.
    hear(1, 2, Standing::Active, "Max", "Max_G").await;
    assert_eq!(names().await, ["Player", "Max @Max_G"]);
    hear(0, 2, Standing::Active, "Max", "max_h").await;
    assert_eq!(names().await, ["Max @max_h", "Max @Max_G"]);

    hear(0, 3, Standing::Closed, "Max", "max_h").await;
    hear(1, 3, Standing::Closed, "Max", "Max_G").await;
    assert_eq!(names().await, ["Player", "Player"], "neither shows who left");
    hear(0, 4, Standing::Active, "Max", "max_h").await;
    hear(1, 4, Standing::Banned, "Max", "Max_G").await;
    assert_eq!(names().await, ["Max @max_h", "Max @Max_G"]);

    for auth_id in auth_ids {
        not_in_amplify(&url, auth_id).await;
    }
    pool.close().await;
}

const DOMAIN: &str = "id.example.test";

/// The login and Amplify's admin API at once: each path is only one of them.
#[derive(Clone)]
struct Elsewhere {
    /// The database's address, whose superuser writes Amplify's tables.
    database: String,
    /// What the login was asked to bring over, in order.
    asked: Arc<Mutex<Vec<Value>>>,
    amplify_answers: Arc<Mutex<bool>>,
    /// The stand-in addresses that accounts made during the move hold.
    stand_ins: Arc<Mutex<Vec<String>>>,
    /// Whether `LATE` has signed in.
    late: Arc<Mutex<bool>>,
    /// Whose password was replaced, and with what.
    passwords: Arc<Mutex<Vec<(String, String)>>>,
    /// Whose sessions were to end.
    signed_out: Arc<Mutex<Vec<String>>>,
}

/// The last letter of a Jlore ID here says whose it is.
fn jlore_id(whose: char) -> String {
    format!("{}{whose}", "a".repeat(25))
}

fn stand_in(whose: char) -> String {
    format!("{}@{DOMAIN}", jlore_id(whose))
}

/// Amplify's account of somebody who signed in through the login before they were moved, and has no player.
const EARLY: &str = "zMoveEarly";
/// The same, of somebody who does so just before their address is set.
const LATE: &str = "zMoveLate";

async fn signs_in_early(there: &Elsewhere, auth_id: &str, whose: char) {
    in_amplify(&there.database, auth_id).await;
    let address = stand_in(whose);
    let holds = format!(r#"update auth."user" set email = '{address}' where id = '{auth_id}'"#);
    super::as_superuser(&there.database, holds).await;
    there.stand_ins.lock().expect("the holders").push(address);
}

async fn login(State(there): State<Elsewhere>, Json(asked): Json<Value>) -> (StatusCode, Json<Value>) {
    if asked["action"] == "person.get" {
        let sub = asked["sub"].as_str().expect("an id");
        return (
            StatusCode::OK,
            Json(json!({ "person": {
                "sub": sub, "status": "active", "handle": format!("h_{}", &sub[25..]),
                "display_name": "Named", "signed_out_at": 0, "version": 1,
            } })),
        );
    }
    let finding = asked["action"] == "person.find";
    assert!(finding || asked["action"] == "person.import");
    if finding && asked["roblox"] == "12345" {
        return (StatusCode::OK, Json(json!({ "sub": null })));
    }
    let whose = match (asked["email"].as_str(), asked["roblox"].as_str()) {
        (Some("alice@example.test"), None) => 'b',
        (None, Some("12345")) => 'c',
        // Somebody at the login holds both this address and Alice's.
        (Some("alice2@example.test"), None) => 'b',
        (Some("dan@example.test"), None) => 'd',
        (Some("two@example.test"), None) => {
            return (StatusCode::CONFLICT, Json(json!({ "error": "two_accounts" })));
        }
        (Some("žofie@example.test"), None) => {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": "no_way_to_sign_in" })));
        }
        other => panic!("{other:?}"),
    };
    if !finding {
        there.asked.lock().expect("the questions").push(asked);
    }
    (StatusCode::OK, Json(json!({ "sub": jlore_id(whose) })))
}

/// The session cookie names the account it is of.
async fn session(headers: axum::http::HeaderMap) -> Json<Value> {
    let cookie = headers["x-amplifygen3-session"].to_str().expect("a cookie");
    let (_, id) = cookie.split_once('=').expect("a token");
    let whose = match id.strip_prefix("zMove").expect("one of these").trim_start_matches('0') {
        "2" => 'c',
        "9" => 'd',
        _ => 'b',
    };
    Json(json!({
        "session": { "id": "s", "userId": id },
        "user": { "id": id, "email": stand_in(whose), "emailVerified": true },
    }))
}

async fn update_user(State(there): State<Elsewhere>, Json(asked): Json<Value>) -> (StatusCode, Json<Value>) {
    if !*there.amplify_answers.lock().expect("the switch") {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "code": "DOWN" })));
    }
    assert_eq!(asked["data"]["emailVerified"], true);
    let ended = there.signed_out.lock().expect("the sessions").iter().any(|ended| asked["userId"] == **ended);
    assert!(ended, "the old sessions end before the account holds the stand-in address");
    let (id, email) = (asked["userId"].as_str().expect("an id"), asked["data"]["email"].as_str());
    let email = email.expect("an address");
    if email == stand_in('c') && !std::mem::replace(&mut *there.late.lock().expect("the switch"), true) {
        signs_in_early(&there, LATE, 'c').await;
    }
    if there.stand_ins.lock().expect("the holders").iter().any(|held| held == email) {
        let code = "USER_ALREADY_EXISTS_USE_ANOTHER_EMAIL";
        return (StatusCode::BAD_REQUEST, Json(json!({ "code": code })));
    }
    super::as_superuser(
        &there.database,
        format!(r#"update auth."user" set email = '{email}', "emailVerified" = true where id = '{id}'"#),
    )
    .await;
    (StatusCode::OK, Json(json!({ "user": { "id": id } })))
}

async fn remove_user(State(there): State<Elsewhere>, Json(asked): Json<Value>) -> (StatusCode, Json<Value>) {
    if !*there.amplify_answers.lock().expect("the switch") {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "code": "DOWN" })));
    }
    let whose = match asked["userId"].as_str() {
        Some(EARLY) => 'b',
        Some(LATE) => 'c',
        other => panic!("nobody else's account goes: {other:?}"),
    };
    not_in_amplify(&there.database, asked["userId"].as_str().expect("an id")).await;
    there.stand_ins.lock().expect("the holders").retain(|held| *held != stand_in(whose));
    (StatusCode::OK, Json(json!({ "success": true })))
}

async fn set_password(State(there): State<Elsewhere>, Json(asked): Json<Value>) -> Json<Value> {
    let text = |name: &str| asked[name].as_str().expect("a text").to_string();
    there.passwords.lock().expect("the passwords").push((text("userId"), text("newPassword")));
    Json(json!({ "status": true }))
}

/// Ends everybody's sessions but Roblox's player's, whose stay as when Amplify refuses. It is busy at first.
async fn end_sessions(State(there): State<Elsewhere>, Json(asked): Json<Value>) -> (StatusCode, Json<Value>) {
    let id = asked["userId"].as_str().expect("an id").to_string();
    let refused = id.ends_with('2');
    let mut signed_out = there.signed_out.lock().expect("the sessions");
    signed_out.push(id);
    if signed_out.len() == 1 {
        return (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "code": "BUSY" })));
    }
    if refused {
        return (StatusCode::FORBIDDEN, Json(json!({ "code": "FORBIDDEN" })));
    }
    (StatusCode::OK, Json(json!({ "success": true })))
}

/// As Amplify, which takes this question as a GET alone.
async fn list_sessions(
    State(there): State<Elsewhere>,
    Query(asked): Query<HashMap<String, String>>,
) -> Json<Value> {
    let id = &asked["userId"];
    assert!(there.signed_out.lock().expect("the sessions").iter().any(|ended| ended == id), "counted after");
    Json(json!({ "sessions": [] }))
}

#[tokio::test]
async fn r10222007_r10222008_everybody_with_a_way_in_moves_once_and_a_stopped_move_goes_on() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    not_in_amplify(&url, "zMove%").await;
    let pool = emptied(&url).await;
    let accounts = Accounts::Pg(pool.clone());
    // `ENGINE_SECRET_KEY` is `a key`.
    let roblox = "12345.918ae45de9effd0bd82bb6ab33f19bf9@roblox.jackioh.invalid";
    let forged = "67890.918ae45de9effd0bd82bb6ab33f19bf9@roblox.jackioh.invalid";
    let mut players = Vec::new();
    for (n, email, verified) in [
        (1, "alice@example.test", true),
        (2, roblox, false),
        (3, "typed@example.test", false),
        (4, forged, false),
        (5, "two@example.test", true),
        (6, "žofie@example.test", true),
        (7, "alice2@example.test", true),
        (8, "dan@example.test", true),
        // Dan signed in through the login before he was moved, and was let in here.
        (9, &stand_in('d'), true),
    ] {
        let auth_id = format!("zMove{n:027}");
        in_amplify(&url, &auth_id).await;
        super::as_superuser(
            &url,
            format!(
                r#"update auth."user" set email = '{email}', "emailVerified" = {verified}, name = 'Builder' where id = '{auth_id}'"#
            ),
        )
        .await;
        let seen = SeenAccount { auth_id, email: Some(email.to_string()), email_verified: verified };
        players.push(accounts.seen(&seen).await.expect("the write").expect("a live account"));
    }
    sqlx::query("update public.profiles set username_base = 'Alice', username_key = 'alice', username_tag = null where id = $1::uuid")
        .bind(&players[0])
        .execute(&pool)
        .await
        .expect("a name");
    sqlx::query("insert into public.age_checks (profile_id, min_age) values ($1::uuid, 13)")
        .bind(&players[0])
        .execute(&pool)
        .await
        .expect("an age");

    let there = Elsewhere {
        database: url.clone(),
        stand_ins: Arc::default(),
        late: Arc::default(),
        asked: Arc::default(),
        amplify_answers: Arc::new(Mutex::new(false)),
        passwords: Arc::default(),
        signed_out: Arc::default(),
    };
    signs_in_early(&there, EARLY, 'b').await;
    let routes = axum::Router::new()
        .route("/api/site/jackioh", axum::routing::post(login))
        .route("/auth/get-session", axum::routing::get(session))
        .route("/auth/admin/update-user", axum::routing::post(update_user))
        .route("/auth/admin/remove-user", axum::routing::post(remove_user))
        .route("/auth/admin/set-user-password", axum::routing::post(set_password))
        .route("/auth/admin/revoke-user-sessions", axum::routing::post(end_sessions))
        .route("/auth/admin/list-user-sessions", axum::routing::get(list_sessions))
        .with_state(there.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("the address"));
    tokio::spawn(async move { axum::serve(listener, routes).await });
    let key = AwsKey { id: "AKID".to_string(), secret: "secret".to_string(), session: None };
    let signer = Signer::new("us-east-2", key);
    let admin = Admin::new(&address, signer.clone());
    let login = Login::new(&address, DOMAIN, vec![7; 32]);
    let go = async || move_players(&pool, &login, &admin, &["a key"]).await;

    // The server on the day before, which does not use the login yet.
    let without_login = || {
        AmplifyAuth::new(AmplifyAuthInput {
            backend: Backend { url: address.clone(), publishable_key: "hpk".to_string() },
            signer: signer.clone(),
            accounts: Accounts::Pg(pool.clone()),
            keys: super::test_only_engine_keys().as_ref().clone(),
            login: None,
            login_domain: DOMAIN.to_string(),
            now: None,
        })
    };
    let before = without_login();
    assert!(
        matches!(before.verify(EARLY).await, Err(AuthError::Invalid)),
        "no player for an account of the login's"
    );
    let let_in = before.verify(&format!("zMove{:027}", 9)).await.expect("let in before");
    assert_eq!(let_in.user_id, players[8]);

    let nowhere = [players[2].clone(), players[3].clone()];
    assert_eq!(no_way_in(&pool, None, &["a key"]).await.expect("the list"), nowhere, "before anybody moves");
    let listed = async || {
        let mut stay = Vec::new();
        let say = |player: &str, why: &str| stay.push((player.to_string(), why.to_string()));
        let asked = ask_login(&pool, &login, &["a key"], say).await.expect("the list");
        (asked, stay)
    };
    let two = "two accounts at the login";
    let staying = [(4, two), (5, "no way in at the login"), (6, two), (7, two)];
    let staying = staying.map(|(player, why)| (players[player].clone(), why.to_string())).to_vec();
    assert_eq!(listed().await, (6, staying.clone()), "as the move finds them");
    assert_eq!(there.asked.lock().expect("the questions").len(), 0, "and nobody was brought over");
    let stopped = go().await.expect_err("Amplify is down").to_string();
    assert!(stopped.contains(&players[0]) && !stopped.contains("alice"), "names no address: {stopped}");
    *there.amplify_answers.lock().expect("the switch") = true;
    let first = go().await.expect("the move");
    let stay = |moved| Moved {
        moved,
        no_way_in: [2, 3, 5].map(|player| players[player].clone()).to_vec(),
        two_accounts: [4, 6, 7].map(|player| players[player].clone()).to_vec(),
        still_signed_in: Vec::new(),
    };
    assert_eq!(
        first,
        Moved { still_signed_in: vec![players[1].clone()], ..stay(2) },
        "a refusal stops nobody's move"
    );
    let signed_out = std::mem::take(&mut *there.signed_out.lock().expect("the sessions"));
    let whose = [1, 1, 1, 2, 3, 4, 5, 6, 7, 8].map(|n| format!("zMove{n:027}"));
    assert_eq!(
        signed_out, whose,
        "Alice's again for the busy answer and for the stop, then everybody's who stays behind"
    );
    // R10222008. Alice's twice, since the first try stopped at her address.
    let passwords = std::mem::take(&mut *there.passwords.lock().expect("the passwords"));
    let whose: Vec<&str> = passwords.iter().map(|(id, _)| &id[id.len() - 1..]).collect();
    assert_eq!(whose, ["1", "1", "2"], "nobody's who stays behind");
    let mut fresh: Vec<&String> = passwords.iter().map(|(_, password)| password).collect();
    fresh.sort();
    fresh.dedup();
    assert_eq!(fresh.len(), 3, "a new one each time");
    assert!(fresh.iter().all(|password| password.len() == 72), "as long as Amplify takes");
    let asked = std::mem::take(&mut *there.asked.lock().expect("the questions"));
    let brought = |email: Value, roblox: Value, roblox_name: Value, handle: Value, name: &str, age: bool| {
        json!({
            "action": "person.import", "email": email, "roblox": roblox, "roblox_name": roblox_name,
            "handle": handle, "display_name": name, "age_passed": age,
        })
    };
    let alice = brought(json!("alice@example.test"), json!(null), json!(null), json!("Alice"), "Alice", true);
    assert_eq!(asked[0], alice);
    assert_eq!(asked[1]["email"], alice["email"], "asked for again after the stop");
    assert_eq!(
        asked[2],
        brought(json!(null), json!("12345"), json!("Builder"), json!(null), "Player", false),
        "a tag is no handle"
    );

    for (player, whose, has_address) in [(0, 'b', true), (1, 'c', false)] {
        let id = jlore_id(whose);
        assert_eq!(accounts.player_of(&id).await.expect("the read").as_ref(), Some(&players[player]));
        let held = accounts.linked(&id).await.expect("the read").expect("the login's word");
        assert_eq!(held.has_address, has_address);
        let address: String = sqlx::query_scalar("select email from app.auth_users where id::text = $1")
            .bind(&players[player])
            .fetch_one(&pool)
            .await
            .expect("the row");
        assert_eq!(address, format!("{id}@{DOMAIN}"), "their own is not kept here");
    }
    let names: Vec<String> =
        sqlx::query_scalar("select username_base from public.profiles order by created_at, id limit 2")
            .fetch_all(&pool)
            .await
            .expect("the names");
    assert_eq!(names, ["Named @h_b", "Named @h_c"]);

    // A site put back to the server from before the switch.
    for (n, player, has_address) in [(1, 0, true), (2, 1, false)] {
        let user = before.verify(&format!("zMove{n:027}")).await.expect("a moved player plays on");
        assert_eq!((user.user_id.as_str(), user.email), (players[player].as_str(), None));
        assert_eq!(user.email_verified, has_address, "a stand-in is nobody's confirmed address");
    }

    assert_eq!(go().await.expect("again"), stay(0));
    assert_eq!(no_way_in(&pool, Some(&login), &["a key"]).await.expect("the list"), nowhere);
    assert_eq!(listed().await, (4, staying), "still, now that Alice has moved");

    // What the login said of them holds there too. Amplify gives this session no time, so it began at 0.
    let moved = format!("zMove{:027}", 1);
    for (version, (standing, signed_out_at, plays)) in (2..).zip([
        (Standing::Locked, 0, false),
        (Standing::Closed, 0, false),
        (Standing::Banned, 0, false),
        (Standing::Active, 0, true),
        (Standing::Active, 1, false),
    ]) {
        let said = Person { jlore_id: jlore_id('b'), signed_out_at, ..person(standing, version) };
        accounts.heard(&said).await.expect("the write").expect("a player");
        let let_in = without_login().verify(&moved).await;
        let as_said = if plays { let_in.is_ok() } else { matches!(let_in, Err(AuthError::Invalid)) };
        assert!(as_said, "{standing:?}, signed out everywhere at {signed_out_at}");
    }
    not_in_amplify(&url, "zMove%").await;
    pool.close().await;
}

/// R10222009, in the database. `api/jlore.rs` has who is asked and when.
#[tokio::test]
async fn r10222009_a_kept_ban_finds_a_pending_player_until_its_time_is_up() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let auth_id = "zKeptBan0000000000000000000000000";
    not_in_amplify(&url, auth_id).await;
    let pool = emptied(&url).await;
    sqlx::query("delete from public.kept_bans").execute(&pool).await.expect("none left");
    in_amplify(&url, auth_id).await;
    let accounts = Accounts::Pg(pool.clone());
    let seen = SeenAccount { auth_id: auth_id.to_string(), email: None, email_verified: false };
    let player = accounts.seen(&seen).await.expect("the write").expect("a live account");
    let status = async || {
        sqlx::query_scalar::<_, String>("select status from public.profiles where id = $1::uuid")
            .bind(&player)
            .fetch_one(&pool)
            .await
            .expect("the profile")
    };
    let becomes = async |status: &str| {
        sqlx::query("update public.profiles set status = $2 where id = $1::uuid")
            .bind(&player)
            .bind(status)
            .execute(&pool)
            .await
            .expect("the write");
    };
    let mark = |of: char| of.to_string().repeat(64);
    let recall = async |of: &[char], now| {
        let marks: Vec<String> = of.iter().copied().map(mark).collect();
        accounts.recall_ban(&player, &marks, now).await.expect("the write")
    };
    let rows = async || {
        sqlx::query_scalar::<_, i64>("select count(*) from public.kept_bans")
            .fetch_one(&pool)
            .await
            .expect("a count")
    };

    let whose = async |of: char| {
        sqlx::query_scalar::<_, Option<String>>(
            "select profile_id::text from public.kept_bans where mark = $1",
        )
        .bind(mark(of))
        .fetch_one(&pool)
        .await
        .expect("a kept ban")
    };
    let back = async || {
        sqlx::query("delete from public.profiles where id = $1::uuid").bind(&player).execute(&pool).await?;
        sqlx::query("insert into public.profiles (id) values ($1::uuid)").bind(&player).execute(&pool).await
    };

    accounts.keep_ban(&player, &[mark('a'), mark('b')], 5_000).await.expect("the write");
    accounts.keep_ban(&player, &[mark('d')], 5_000).await.expect("another ban");
    assert_eq!(whose('a').await.as_ref(), Some(&player));
    back().await.expect("the same person, new here");
    assert_eq!(whose('a').await, None, "nobody's while they have no account");
    assert!(!recall(&['c'], 1_000).await, "nobody we know");
    assert!(!recall(&['a'], 5_000).await, "its time is up");
    assert_eq!(status().await, "pending");

    assert!(recall(&['c', 'b'], 4_999).await, "found by one mark of two");
    assert_eq!(status().await, "banned");
    assert_eq!(rows().await, 4, "and known by the other from now on");
    assert_eq!((whose('a').await, whose('d').await), (Some(player.clone()), None));
    back().await.expect("gone again");
    assert!(recall(&['c'], 4_999).await);

    becomes("pending").await;
    assert_eq!(rows().await, 1, "a person's unban forgets the whole ban, and nobody else's");
    assert!(!recall(&['a', 'b', 'c'], 1_000).await);
    becomes("active").await;
    assert!(!recall(&['d'], 1_000).await, "one who plays is not banned by a mark");
    assert_eq!(status().await, "active");

    accounts.keep_ban(&player, &[mark('d'), mark('e')], 9_000).await.expect("banned and gone again");
    assert_eq!(accounts.purge_bans(5_000).await.expect("the purge"), 0, "d counts anew");
    assert_eq!(accounts.purge_bans(9_000).await.expect("the purge"), 2);
    not_in_amplify(&url, auth_id).await;
    pool.close().await;
}

/// Every list that leaves out a banned player leaves out one the login hides.
#[test]
fn r10222002_no_list_hides_the_banned_and_shows_who_left() {
    let mut lists = 0;
    for (file, text) in [
        ("db/pg.rs", include_str!("../../src/db/pg.rs")),
        ("puzzles/boards.rs", include_str!("../../src/puzzles/boards.rs")),
        ("battlegrounds/ranked_store.rs", include_str!("../../src/battlegrounds/ranked_store.rs")),
        ("bot_api/arena_store.rs", include_str!("../../src/bot_api/arena_store.rs")),
        ("bot_api/people_store.rs", include_str!("../../src/bot_api/people_store.rs")),
    ] {
        for line in text.lines().filter(|line| line.contains(".status") && line.contains("'banned'")) {
            lists += 1;
            assert!(line.contains(".away"), "{file}: {line}");
        }
    }
    assert_eq!(lists, 8, "the lists this reads");
}
