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
