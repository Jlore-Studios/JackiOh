//! #10222: `public.jlore_accounts` (`db::jlore`), on the Amplify half alone, where the login's players are.

use jackioh_server::db::Db;
use jackioh_server::db::amplify::{Accounts, SeenAccount};
use jackioh_server::db::store::PlayerStatsListOptions;
use jackioh_server::jlore::{Person, Standing};
use serde_json::json;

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
    accounts.link(&user_id, ID).await.expect("the write");
    accounts.link(&user_id, ID).await.expect("the same again");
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
