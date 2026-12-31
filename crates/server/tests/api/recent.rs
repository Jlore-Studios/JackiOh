//! Recently played (R3732000, issue #3732): `GET /api/friends/recent` lists the opponents of a
//! player's unranked games, a ladder bot met in Casual among them, and never one the ranked queue paired, so
//! a ladder bot stays indistinguishable from a person (R1452), nor anyone for a game a bot token drove a seat of (R8805000).
//! Games the arena, the qualifier, the unranked queue and a challenge really start are `bot_arena.rs`'s and
//! `bot_people.rs`'s.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::{Action, ActionBody, PlayerId};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::app::App;
use jackioh_server::config::{
    BOT_ARENA_GAMES_PER_DAY, RECENT_OPPONENTS_MAX, RECENT_OPPONENTS_MAX_PAGES, RECENT_OPPONENTS_SCAN,
};
use jackioh_server::db::store::{MatchActionRow, MatchRow, ProfileKind, ResultRow};
use jackioh_server::loadout::Loadout;

use crate::support::common::{app_with_accounts, block, record_store_calls};
use crate::support::deps::call;
use crate::support::store::{Account, account, befriend, fake, from, q, to_json};

/// Unit conversion, not configuration.
const MINUTE_MS: i64 = 60_000;
/// When the first seeded game ended, epoch ms; each later one ends a minute after the one before.
const FIRST_ENDED_AT: i64 = 1_760_000_000_000;

/// A finished game between `p1` and `p2` that ended `minutes` after `FIRST_ENDED_AT`: `ranked` is the
/// queue's mark (R604), absent on a room, lobby, challenge or daily game.
async fn finished(app: &Arc<App>, id: &str, p1: &Account, p2: &Account, ranked: bool, minutes: i64) {
    seeded(app, id, p1, p2, ranked, None, minutes).await;
}

/// An unranked game as `finished`'s, its loadouts frozen with the seats a bot token drove marked (R7859002),
/// p1's then p2's.
async fn driven(app: &Arc<App>, id: &str, p1: &Account, p2: &Account, automated: (bool, bool), minutes: i64) {
    seeded(app, id, p1, p2, false, Some(automated), minutes).await;
}

async fn seeded(
    app: &Arc<App>,
    id: &str,
    p1: &Account,
    p2: &Account,
    ranked: bool,
    automated: Option<(bool, bool)>,
    minutes: i64,
) {
    let ended_at = FIRST_ENDED_AT + minutes * MINUTE_MS;
    let created_at = ended_at - MINUTE_MS / 2;
    let mut row = json!({
        "id": id,
        "seed": format!("seed-{id}"),
        "players": [p1.id, p2.id],
        "decks": [[], []],
        "catalogVersion": jackioh_cards::catalog_version(),
        "status": "live",
        "createdAt": created_at,
        "finishedAt": null,
        "clocks": to_json(&initial_clocks(created_at)),
    });
    if ranked {
        row["ranked"] = json!(true);
    }
    if let Some((first, second)) = automated {
        let seat = |automated| Loadout { automated, ..Loadout::defaults() };
        row["loadouts"] = to_json(&(seat(first), seat(second)));
    }
    let row: MatchRow = from(row);
    q!(app, matches_create(&row));
    let action = MatchActionRow {
        match_id: id.to_string(),
        seq: 1,
        action: Action::new(ActionBody::Concede, PlayerId::P1, format!("nonce-{id}")),
        at: created_at,
    };
    q!(app, matches_append_actions(&[action]));
    let result: ResultRow = from(json!({
        "matchId": id,
        "players": [p1.id, p2.id],
        "winnerProfileId": p2.id,
        "reason": "concede",
        "turns": 3,
        "endedAt": ended_at,
        "ratingBefore": [1000, 1000],
        "ratingAfter": [1000, 1000],
    }));
    q!(app, results_insert(&result));
    q!(app, matches_finish(id, ended_at));
}

/// Makes each of `who` a profile of `kind`: a ladder bot (R1451) or a device account (R10417000).
async fn make(app: &Arc<App>, kind: ProfileKind, who: &[&Account]) {
    let data = fake(app);
    let mut data = data.lock().await;
    for profile in
        data.tables.profiles.iter_mut().filter(|profile| who.iter().any(|bot| bot.id == profile.id))
    {
        profile.kind = kind;
    }
}

/// `GET /api/friends/recent` for `who`: its `recent` list.
async fn recent(app: &Arc<App>, who: &Account) -> Vec<Value> {
    let (status, _headers, body) =
        call(app, "GET", "/api/friends/recent", Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body.as_object().map(|fields| fields.len()), Some(1), "{body}");
    body["recent"].as_array().expect("a recent list").clone()
}

/// The `profileId`s of a recent list, in its order.
fn ids(list: &[Value]) -> Vec<String> {
    list.iter().map(|entry| entry["profileId"].as_str().expect("a profile id").to_string()).collect()
}

#[tokio::test]
async fn r3732000_lists_room_lobby_and_daily_opponents_and_never_a_queue_one() {
    let (app, [ada, room, lobby, queue, daily]) =
        app_with_accounts(["Ada", "Room", "Lobby", "Queue", "Daily"]).await;

    finished(&app, "m-room", &ada, &room, false, 1).await;
    // A seat the other way round: the list reads the seat Ada did not begin in.
    finished(&app, "m-lobby", &lobby, &ada, false, 2).await;
    finished(&app, "m-queue", &ada, &queue, true, 3).await;
    finished(&app, "m-daily", &ada, &daily, false, 4).await;

    let list = recent(&app, &ada).await;

    assert_eq!(ids(&list), vec![daily.id.clone(), lobby.id.clone(), room.id.clone()], "{list:?}");
    assert_eq!(list[0]["username"], json!(daily.name));
    assert!(list[0]["playedAt"].is_string(), "{:?}", list[0]);
    assert_eq!(
        list[0].as_object().map(|fields| fields.len()),
        Some(3),
        "a profile id, a name and a time, and nothing of the game: {:?}",
        list[0]
    );
    assert!(!ids(&list).contains(&queue.id));
    assert!(recent(&app, &queue).await.is_empty());
}

#[tokio::test]
async fn r3732000_leaves_out_self_friends_and_blocks() {
    let (app, [ada, friend, blocked, blocker, stranger]) =
        app_with_accounts(["Ada", "Fay", "Blo", "Bla", "Sam"]).await;

    finished(&app, "m-friend", &ada, &friend, false, 1).await;
    finished(&app, "m-blocked", &ada, &blocked, false, 2).await;
    finished(&app, "m-blocker", &blocker, &ada, false, 3).await;
    finished(&app, "m-stranger", &ada, &stranger, false, 4).await;
    finished(&app, "m-self", &ada, &ada, false, 5).await;
    befriend(&app, &ada, &friend).await;
    for (who, whom) in [(&ada, &blocked), (&blocker, &ada)] {
        let (status, _headers, body) =
            call(&app, "POST", "/api/blocks", Some(&who.token), json!({ "profileId": whom.id })).await;
        assert_eq!(status, 204, "{body}");
    }

    assert_eq!(ids(&recent(&app, &ada).await), vec![stranger.id.clone()]);
}

#[tokio::test]
async fn r3732000_lists_each_opponent_once_at_their_newest_game() {
    let (app, [ada, bea, cy]) = app_with_accounts(["Ada", "Bea", "Cy"]).await;

    finished(&app, "m-1", &ada, &bea, false, 1).await;
    finished(&app, "m-2", &ada, &cy, false, 2).await;
    finished(&app, "m-3", &bea, &ada, false, 3).await;

    let list = recent(&app, &ada).await;

    assert_eq!(ids(&list), vec![bea.id.clone(), cy.id.clone()], "{list:?}");
    assert_eq!(
        list[0]["playedAt"],
        json!(jackioh_server::social::iso(FIRST_ENDED_AT + 3 * MINUTE_MS)),
        "Bea's newest game ended at minute 3"
    );
}

#[tokio::test]
async fn r3732000_caps_the_list_newest_first() {
    let (app, [ada]) = app_with_accounts(["Ada"]).await;
    let games = RECENT_OPPONENTS_MAX + 5;
    assert!(
        i64::try_from(games).expect("a small count") <= RECENT_OPPONENTS_SCAN,
        "premise: every game is inside the scan"
    );
    let mut opponents: Vec<Account> = Vec::new();
    for n in 0..games {
        let opponent = account(&app, u32::try_from(n + 2).expect("a small id"), &format!("Opp{n}")).await;
        finished(&app, &format!("m-{n}"), &ada, &opponent, false, i64::try_from(n).expect("a small n")).await;
        opponents.push(opponent);
    }

    let list = recent(&app, &ada).await;

    let newest: Vec<String> =
        opponents.iter().rev().take(RECENT_OPPONENTS_MAX).map(|opponent| opponent.id.clone()).collect();
    assert_eq!(ids(&list), newest);
}

#[tokio::test]
async fn r3732000_asks_for_the_blocks_once_and_a_blocked_opponent_takes_no_place_in_the_cap() {
    let (app, [ada]) = app_with_accounts(["Ada"]).await;
    let games = RECENT_OPPONENTS_MAX + 5;
    assert!(
        i64::try_from(games).expect("a small count") <= RECENT_OPPONENTS_SCAN,
        "premise: every game is inside the scan"
    );
    let mut opponents: Vec<Account> = Vec::new();
    for n in 0..games {
        let opponent = account(&app, u32::try_from(n + 2).expect("a small id"), &format!("Opp{n}")).await;
        finished(&app, &format!("m-{n}"), &ada, &opponent, false, i64::try_from(n).expect("a small n")).await;
        opponents.push(opponent);
    }
    // The newest two are blocked, one each way: the list still holds the cap's worth.
    for (who, whom) in [(&ada, &opponents[games - 1]), (&opponents[games - 2], &ada)] {
        let (status, _headers, body) =
            call(&app, "POST", "/api/blocks", Some(&who.token), json!({ "profileId": whom.id })).await;
        assert_eq!(status, 204, "{body}");
    }
    let calls = record_store_calls(&app).await;

    let list = recent(&app, &ada).await;

    fake(&app).lock().await.on_call = None;
    let asked = calls.lock().expect("the call log").clone();
    assert_eq!(asked.iter().filter(|method| *method == "blocks.with").count(), 1, "{asked:?}");
    assert!(!asked.iter().any(|method| method == "blocks.between"), "{asked:?}");
    let expected: Vec<String> = opponents
        .iter()
        .rev()
        .skip(2)
        .take(RECENT_OPPONENTS_MAX)
        .map(|opponent| opponent.id.clone())
        .collect();
    assert_eq!(expected.len(), RECENT_OPPONENTS_MAX);
    assert_eq!(ids(&list), expected);
}

#[tokio::test]
async fn r3732000_pages_past_ranked_games_to_older_unranked_opponents() {
    let (app, [ada, older, friend, blocked, oldest, queue]) =
        app_with_accounts(["Ada", "Old", "Fay", "Blo", "Eld", "Que"]).await;
    finished(&app, "m-oldest", &ada, &oldest, false, 0).await;
    finished(&app, "m-blocked", &ada, &blocked, false, 1).await;
    finished(&app, "m-friend", &ada, &friend, false, 2).await;
    finished(&app, "m-older-1", &older, &ada, false, 3).await;
    finished(&app, "m-older-2", &ada, &older, false, 4).await;
    // A whole page of ranked games, all newer than every unranked one.
    let ranked = RECENT_OPPONENTS_SCAN;
    for n in 0..ranked {
        finished(&app, &format!("m-queue-{n}"), &ada, &queue, true, 10 + n).await;
    }
    befriend(&app, &ada, &friend).await;
    block(&app, &ada, &blocked).await;

    let list = recent(&app, &ada).await;

    assert_eq!(ids(&list), vec![older.id.clone(), oldest.id.clone()], "{list:?}");
    assert_eq!(
        list[0]["playedAt"],
        json!(jackioh_server::social::iso(FIRST_ENDED_AT + 4 * MINUTE_MS)),
        "Old's newest game ended at minute 4"
    );
}

#[tokio::test]
async fn r3732000_listing_reads_are_bounded_by_the_page_cap() {
    let (app, [ada, friend, unreached]) = app_with_accounts(["Ada", "Fay", "Unr"]).await;
    let pages = i64::try_from(RECENT_OPPONENTS_MAX_PAGES).expect("a small count");
    // A game older than every page the cap lets the read reach: the newer ones fill them, all against a friend.
    finished(&app, "m-unreached", &ada, &unreached, false, 0).await;
    for n in 0..pages * RECENT_OPPONENTS_SCAN {
        finished(&app, &format!("m-friend-{n}"), &ada, &friend, false, 1 + n).await;
    }
    befriend(&app, &ada, &friend).await;
    let calls = record_store_calls(&app).await;

    let list = recent(&app, &ada).await;

    fake(&app).lock().await.on_call = None;
    let asked = calls.lock().expect("the call log").clone();
    assert_eq!(
        asked.iter().filter(|method| *method == "replays.recentPeople").count(),
        RECENT_OPPONENTS_MAX_PAGES,
        "{asked:?}"
    );
    assert!(list.is_empty(), "{list:?}");
}

#[tokio::test]
async fn r3732000_an_ai_opponent_is_listed_and_a_device_account_takes_no_place() {
    let (app, [ada]) = app_with_accounts(["Ada"]).await;
    let games = RECENT_OPPONENTS_MAX + 5;
    assert!(
        i64::try_from(games).expect("a small count") <= RECENT_OPPONENTS_SCAN,
        "premise: every game is inside the scan"
    );
    let mut opponents: Vec<Account> = Vec::new();
    for n in 0..games {
        let opponent = account(&app, u32::try_from(n + 2).expect("a small id"), &format!("Opp{n}")).await;
        finished(&app, &format!("m-{n}"), &ada, &opponent, false, i64::try_from(n).expect("a small n")).await;
        opponents.push(opponent);
    }
    // The newest three were device accounts: the list still holds the cap's worth of the others. The next was a
    // ladder bot, met in Casual, and its absence would tell (R1452).
    let devices = 3;
    let newest: Vec<&Account> = opponents.iter().rev().take(devices + 1).collect();
    make(&app, ProfileKind::Device, &newest[..devices]).await;
    make(&app, ProfileKind::Bot, &newest[devices..]).await;

    let list = recent(&app, &ada).await;

    let expected: Vec<String> = opponents
        .iter()
        .rev()
        .skip(devices)
        .take(RECENT_OPPONENTS_MAX)
        .map(|opponent| opponent.id.clone())
        .collect();
    assert_eq!(expected.len(), RECENT_OPPONENTS_MAX);
    assert_eq!(ids(&list), expected);
}

#[tokio::test]
async fn r3732000_pages_past_a_page_of_device_accounts_and_ends_at_the_last_page_short_of_the_cap() {
    let (app, [ada, older, oldest]) = app_with_accounts(["Ada", "Old", "Eld"]).await;
    finished(&app, "m-oldest", &ada, &oldest, false, 0).await;
    finished(&app, "m-older", &older, &ada, false, 1).await;
    // A whole page of unranked games, all newer than the people's, against more device accounts than the cap.
    let mut devices: Vec<Account> = Vec::new();
    for n in 0..=RECENT_OPPONENTS_MAX {
        let device = account(&app, u32::try_from(n + 10).expect("a small id"), &format!("Dev{n}")).await;
        devices.push(device);
    }
    for n in 0..RECENT_OPPONENTS_SCAN {
        let device = &devices[usize::try_from(n).expect("a small n") % devices.len()];
        finished(&app, &format!("m-device-{n}"), &ada, device, false, 10 + n).await;
    }
    let device_refs: Vec<&Account> = devices.iter().collect();
    make(&app, ProfileKind::Device, &device_refs).await;

    let list = recent(&app, &ada).await;

    assert_eq!(ids(&list), vec![older.id.clone(), oldest.id.clone()], "{list:?}");
}

#[tokio::test]
async fn r8805000_a_room_opponent_is_listed_under_a_day_of_arena_games() {
    let (app, [ada, room, one, two]) = app_with_accounts(["Ada", "Room", "Uno", "Dos"]).await;
    finished(&app, "m-room", &ada, &room, false, 0).await;
    // A day of Ada's bot in the arena, in both seats, against two other owners' bots.
    for n in 0..i64::from(BOT_ARENA_GAMES_PER_DAY) {
        let owner = if n % 4 < 2 { &one } else { &two };
        let (p1, p2) = if n % 2 == 0 { (&ada, owner) } else { (owner, &ada) };
        driven(&app, &format!("m-arena-{n}"), p1, p2, (true, true), 1 + n).await;
    }
    let calls = record_store_calls(&app).await;

    let list = recent(&app, &ada).await;

    fake(&app).lock().await.on_call = None;
    let asked = calls.lock().expect("the call log").clone();
    assert_eq!(ids(&list), vec![room.id.clone()], "{list:?}");
    assert_eq!(
        asked.iter().filter(|method| *method == "replays.recentPeople").count(),
        1,
        "a bot's games use up no page: {asked:?}"
    );
    assert!(recent(&app, &one).await.is_empty());
}

#[tokio::test]
async fn r8805000_a_game_a_token_drove_lists_neither_side() {
    let (app, [ada, theirs, mine, both, neither]) =
        app_with_accounts(["Ada", "The", "Min", "Bot", "Nei"]).await;
    driven(&app, "m-theirs", &ada, &theirs, (false, true), 1).await;
    driven(&app, "m-mine", &ada, &mine, (true, false), 2).await;
    driven(&app, "m-both", &both, &ada, (true, true), 3).await;
    // Loadouts frozen with no token at either seat: a game between people.
    driven(&app, "m-neither", &neither, &ada, (false, false), 4).await;

    assert_eq!(ids(&recent(&app, &ada).await), vec![neither.id.clone()]);
    for owner in [&theirs, &mine, &both] {
        assert!(recent(&app, owner).await.is_empty(), "{}", owner.name);
    }
}

#[tokio::test]
async fn r8805000_a_person_met_by_a_bot_and_in_a_room_is_listed_for_the_room_game() {
    let (app, [ada, bea]) = app_with_accounts(["Ada", "Bea"]).await;
    finished(&app, "m-room", &ada, &bea, false, 1).await;
    driven(&app, "m-bot", &bea, &ada, (true, false), 2).await;

    let list = recent(&app, &ada).await;

    assert_eq!(ids(&list), vec![bea.id.clone()], "{list:?}");
    assert_eq!(list[0]["playedAt"], json!(jackioh_server::social::iso(FIRST_ENDED_AT + MINUTE_MS)));
}
