//! R6026000: a week of games, accounts, practice, runs and ledger rows, written through the store, yields
//! each day's figures (`src/admin/daily.rs`), in the in-memory store and in Postgres alike; a build keeps
//! the groups it does not build.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use jackioh_engine::{DECK_SIZE, PerPlayer, PlayerId};
use jackioh_server::admin::accounts::ListedAccount;
use jackioh_server::admin::daily::{build_day, day_of, parse_day};
use jackioh_server::bot_api::arena_store::{ArenaMatchRow, ArenaSeat};
use jackioh_server::bot_api::people_store::QueueTerms;
use jackioh_server::bot_api::store::BotToken;
use jackioh_server::bot_api::{mint_token, token_hash};
use jackioh_server::config::{ADMIN_DAILY_HIGH_PERCENT, ADMIN_DAILY_MEDIAN_PERCENT, MS_PER_DAY};
use jackioh_server::db::store::{DailyGameRow, ProfileCreateInput, QueueMode};
use jackioh_server::economy::practice::{ClaimBucket, ClaimRefusal};
use jackioh_server::loadout::Loadout;
use jackioh_server::runs::{RunFinish, RunMode};
use jackioh_shared::bot_api::BotScope;
use jackioh_shared::bot_arena::ArenaKind;
use jackioh_shared::host::daily::{DailyBoard, DailyClock, DailyHold};

use super::contract::{BOARD_COSMETIC, FOIL_COSMETIC, PG_SERIAL, StoreHarness};

const HOUR: i64 = MS_PER_DAY / 24;
const MINUTE: i64 = HOUR / 60;
const SECOND: i64 = MINUTE / 60;

macro_rules! q {
    ($h:expr, $method:ident($($arg:expr),* $(,)?)) => {{
        let mut t = $h.db.begin(None).await.unwrap_or_else(|error| panic!("{}: begin: {error}", $h.name));
        let out = t
            .$method($($arg),*)
            .await
            .unwrap_or_else(|error| panic!("{}: {}: {error}", $h.name, stringify!($method)));
        t.commit().await.unwrap_or_else(|error| panic!("{}: commit: {error}", $h.name));
        out
    }};
}

fn from<T: DeserializeOwned>(value: Value) -> T {
    let shown = value.to_string();
    serde_json::from_value(value).unwrap_or_else(|error| panic!("{shown}: {error}"))
}

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn deck(harness: &StoreHarness, slot: usize) -> Vec<String> {
    let size = usize::try_from(DECK_SIZE).expect("a deck size");
    harness.playable_ids[slot * size..(slot + 1) * size].to_vec()
}

/// The week's first day; every account and row is written at a time in it or before it.
fn first_day() -> i64 {
    parse_day("2026-11-02").expect("a day")
}

fn on(day: i64, at: i64) -> i64 {
    first_day() + day * MS_PER_DAY + at
}

async fn person(harness: &StoreHarness, created_at: i64) -> String {
    let email = format!("{}@example.test", id());
    let user_id = harness.new_user_id(&email).await;
    let input = ProfileCreateInput { user_id, email, rating: 1000.0, at: created_at };
    q!(harness, profiles_create(&input)).id
}

async fn bot(harness: &StoreHarness) -> String {
    let bot = from(json!({
        "profileId": id(), "strength": 2, "speed": 1.0, "persona": "polite", "activeFromHour": 0,
        "activeHours": 24, "decks": [], "decksCatalogVersion": null, "createdAt": on(-60, 0),
        "seedRating": 1000.0,
    }));
    q!(harness, bots_create(&bot));
    bot.profile_id
}

/// A match between `p1` and `p2` started at `start`, its own `mode` when it states one (a rematch's).
async fn start_match(harness: &StoreHarness, id: &str, seats: [&str; 2], start: i64, extra: Value) {
    let mut row = json!({
        "id": id, "seed": "seed-1", "players": seats, "decks": [deck(harness, 0), deck(harness, 1)],
        "catalogVersion": harness.catalog_version, "status": "live", "createdAt": start, "finishedAt": null,
        "clocks": { "turnDeadline": null, "promptDeadline": null,
                    "graceDeadline": { "p1": null, "p2": null }, "ceilingAt": start + MS_PER_DAY },
    });
    if let (Some(row), Value::Object(extra)) = (row.as_object_mut(), extra) {
        row.extend(extra);
    }
    q!(harness, matches_create(&from(row)));
}

/// The match over at `end`, with its result.
async fn end_match(harness: &StoreHarness, id: &str, seats: [&str; 2], end: i64, reason: &str, turns: i64) {
    q!(harness, matches_finish(id, end));
    let result = from(json!({
        "matchId": id, "players": seats, "winnerProfileId": seats[0], "reason": reason, "turns": turns,
        "endedAt": end, "ratingBefore": [1000, 1000], "ratingAfter": [1000, 1000],
    }));
    q!(harness, results_insert(&result));
}

async fn timings(harness: &StoreHarness, match_id: &str, rows: &[(&str, i64, i64, &str)]) {
    let timings: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(seq, (seat, turn, think, pilot))| {
            json!({
                "matchId": match_id, "seat": seat, "seq": seq + 1, "actionKind": "endTurn", "legalCount": 2,
                "turn": turn, "thinkMs": think, "firstInTurn": seq == 0, "pilot": pilot,
            })
        })
        .collect();
    let telemetry = from(json!({ "actionTimings": timings, "emoteEvents": [], "matchSignals": [] }));
    q!(harness, play_telemetry_insert(&telemetry));
}

async fn tickets(harness: &StoreHarness, owners: [&str; 2], enqueued: i64, claimed: i64) -> String {
    let ids: Vec<String> = owners.iter().map(|_| id()).collect();
    for (ticket, owner) in ids.iter().zip(owners) {
        let row = from(json!({
            "id": ticket, "profileId": owner, "rating": 1000, "mode": "bo1", "deck": deck(harness, 0),
            "trio": null, "catalogVersion": harness.catalog_version, "enqueuedAt": enqueued,
            "status": "open", "matchId": null,
        }));
        q!(harness, tickets_insert(&row));
    }
    let match_id = id();
    assert!(q!(harness, tickets_claim_pair(&ids[0], &ids[1], &match_id, claimed)));
    match_id
}

fn ledger(profile_id: &str, delta: i64, reason: &str, dev: bool, at: i64, extra: Value) -> Value {
    let mut row = json!({
        "profileId": profile_id, "delta": delta, "reason": reason, "reference": null, "dev": dev, "at": at,
    });
    if let (Some(row), Value::Object(extra)) = (row.as_object_mut(), extra) {
        row.extend(extra);
    }
    row
}

/// The game ids, by what each is, for `matches_mode_of`.
struct Week {
    modes: Vec<(String, Option<&'static str>)>,
}

/// The week (each day's line in `expected` says what it holds).
async fn write_week(harness: &StoreHarness) -> Week {
    let a = person(harness, on(-30, HOUR)).await;
    let b = person(harness, on(-7, HOUR)).await;
    let c = person(harness, on(-1, HOUR)).await;
    let d = person(harness, on(0, HOUR / 2)).await;
    let e = person(harness, on(3, HOUR)).await;
    let (bot1, bot2) = (bot(harness).await, bot(harness).await);
    let mut modes = Vec::new();

    // Day 0. A ranked queue game, tickets waiting 30 s; human turns of 3 s and 4 s, an AI's left out.
    let queued = tickets(harness, [&a, &b], on(0, HOUR), on(0, HOUR + 30 * SECOND)).await;
    let start = on(0, HOUR + 30 * SECOND);
    start_match(harness, &queued, [&a, &b], start, json!({ "ranked": true })).await;
    timings(
        harness,
        &queued,
        &[("p1", 1, 2_000, "human"), ("p1", 1, 1_000, "human"), ("p2", 1, 4_000, "human")],
    )
    .await;
    end_match(harness, &queued, [&a, &b], start + 10 * MINUTE, "hero-death", 12).await;
    modes.push((queued, Some("bo1")));
    // A room's All Random game.
    let room: jackioh_server::db::store::Room = from(json!({
        "code": "ABC234", "hostProfileId": c, "mode": "random", "hostDeck": [], "hostTrio": null,
        "catalogVersion": harness.catalog_version, "createdAt": on(0, 2 * HOUR),
        "expiresAt": on(0, 3 * HOUR), "guestProfileId": null, "matchId": null,
    }));
    q!(harness, rooms_create(&room));
    let roomed = id();
    assert!(q!(harness, rooms_claim("ABC234", &d, &roomed, on(0, 2 * HOUR))).is_some());
    start_match(harness, &roomed, [&c, &d], on(0, 2 * HOUR), json!({})).await;
    end_match(harness, &roomed, [&c, &d], on(0, 2 * HOUR + 20 * MINUTE), "concede", 20).await;
    modes.push((roomed, Some("random")));
    // A Conquest game against a bot, abandoned.
    let series_game = id();
    let trio = |name: &str| {
        json!({ "name": name, "decks": [
            { "name": "One", "cards": deck(harness, 0) }, { "name": "Two", "cards": deck(harness, 1) },
            { "name": "Three", "cards": deck(harness, 2) },
        ] })
    };
    let series = from(json!({
        "id": id(),
        "sides": [
            { "profileId": a, "trio": trio("Mine"), "wins": 0, "pick": null },
            { "profileId": bot1, "trio": trio("Theirs"), "wins": 0, "pick": null },
        ],
        "catalogVersion": harness.catalog_version, "seedBase": "series-seed", "status": "playing",
        "games": [{ "gameNo": 2, "matchId": series_game, "slots": [0, 1], "first": "p2", "winner": null, "reason": null }],
        "nextMatchId": series_game, "pickDeadline": null, "winner": null, "endReason": null,
        "ratingBefore": null, "ratingAfter": null, "createdAt": on(0, 3 * HOUR), "updatedAt": on(0, 3 * HOUR),
        "endedAt": null, "version": 1,
    }));
    q!(harness, series_create(&series));
    start_match(harness, &series_game, [&a, &bot1], on(0, 3 * HOUR), json!({})).await;
    timings(harness, &series_game, &[("p2", 1, 9_000, "ai")]).await;
    end_match(harness, &series_game, [&a, &bot1], on(0, 3 * HOUR + 5 * MINUTE), "disconnect", 8).await;
    modes.push((series_game, Some("bo3")));
    // Two bots' rematch, its own mode: no time figure counts it.
    let bots_game = id();
    start_match(harness, &bots_game, [&bot1, &bot2], on(0, 4 * HOUR), json!({ "mode": "random" })).await;
    end_match(harness, &bots_game, [&bot1, &bot2], on(0, 4 * HOUR + 2 * MINUTE), "hero-death", 6).await;
    modes.push((bots_game, Some("random")));
    // A daily game begun on day 0, lost on time on day 1; its turns count for no time figure.
    let daily = id();
    start_match(harness, &daily, [&a, &b], on(0, 5 * HOUR), json!({})).await;
    let game = DailyGameRow {
        match_id: daily.clone(),
        players: (a.clone(), b.clone()),
        mode: QueueMode::Bo1,
        per_move_days: 1,
        clock: DailyClock {
            per_move_days: 1,
            holds: vec![DailyHold {
                player: PlayerId::P1,
                key: "1:p1".to_string(),
                since: on(0, 5 * HOUR),
                deadline: on(1, 5 * HOUR),
            }],
        },
        board: DailyBoard { turn: 1, life: PerPlayer::new(30, 30), seats_swapped: false, result: None },
        next_deadline_at: Some(on(1, 5 * HOUR)),
        seq: 0,
        created_at: on(0, 5 * HOUR),
        ended_at: None,
    };
    q!(harness, daily_games_create(&game));
    timings(harness, &daily, &[("p1", 1, 5_000, "human")]).await;
    end_match(harness, &daily, [&b, &a], on(1, 6 * HOUR), "disconnect", 2).await;

    // Day 1. A rematch stating Best-of-1.
    let rematch = id();
    start_match(harness, &rematch, [&b, &c], on(1, HOUR), json!({ "mode": "bo1" })).await;
    end_match(harness, &rematch, [&b, &c], on(1, HOUR + 15 * MINUTE), "hero-death", 10).await;
    modes.push((rematch, Some("bo1")));

    // Day 2. Practice claims.
    for bucket in [ClaimBucket::Paid, ClaimBucket::Paid, ClaimBucket::Refused(ClaimRefusal::Expired)] {
        q!(harness, economy_practice_claim_count(bucket, on(2, HOUR)));
    }

    // Day 3. Runs.
    for (mode, floor, won) in
        [(RunMode::Dungeon, 3, true), (RunMode::Dungeon, 1, false), (RunMode::Assault, 2, false)]
    {
        let finish = RunFinish { mode, floor, won, catalog: harness.catalog_version.clone() };
        q!(harness, runs_daily_count(&finish, on(3, 2 * HOUR)));
    }

    // Day 4. A game no ticket, room, series or rematch made; its newcomer played the day after joining.
    let other = id();
    start_match(harness, &other, [&e, &a], on(4, HOUR), json!({})).await;
    end_match(harness, &other, [&e, &a], on(4, HOUR + 5 * MINUTE), "hero-death", 4).await;
    modes.push((other, None));

    // Day 5. The ledgers: a's and c's rows count, b's dev rows do not.
    let card = harness.playable_ids[0].clone();
    for row in [
        ledger(&a, 100, "game", false, on(5, HOUR), json!({})),
        ledger(&a, -30, "pack_purchase", false, on(5, 2 * HOUR), json!({})),
        ledger(&c, 20, "quest", false, on(5, 4 * HOUR), json!({})),
        ledger(&b, 500, "dev", true, on(5, HOUR), json!({})),
    ] {
        assert!(q!(harness, economy_jlore_grant(&from(row))).is_some());
    }
    for (who, dev) in [(&a, false), (&b, true)] {
        let pack = json!({ "item": "global_pack", "key": "" });
        let bought = ledger(who, 1, "pack_purchase", dev, on(5, 2 * HOUR), pack.clone());
        let opened = ledger(who, -1, "pack_open", dev, on(5, 3 * HOUR), pack);
        assert!(q!(harness, economy_inventory_grant(&from(bought))).is_some());
        assert!(q!(harness, economy_inventory_grant(&from(opened))).is_some());
    }
    for (who, card_id, cosmetic, dev) in [
        (&a, Some(&card), FOIL_COSMETIC, false),
        (&a, None, BOARD_COSMETIC, false),
        (&b, None, BOARD_COSMETIC, true),
    ] {
        let row = ledger(
            who,
            1,
            "pack_open",
            dev,
            on(5, 3 * HOUR),
            json!({ "cardId": card_id, "cosmeticId": cosmetic }),
        );
        assert!(q!(harness, economy_cosmetics_grant(&from(row))));
    }

    // Day 6. Two people wait 90 s; a cancelled ticket waits for nothing.
    tickets(harness, [&b, &c], on(6, HOUR), on(6, HOUR + 90 * SECOND)).await;
    let cancelled = from(json!({
        "id": id(), "profileId": d, "rating": 1000, "mode": "bo1", "deck": deck(harness, 0), "trio": null,
        "catalogVersion": harness.catalog_version, "enqueuedAt": on(6, HOUR), "status": "open", "matchId": null,
    }));
    q!(harness, tickets_insert(&cancelled));
    q!(harness, tickets_cancel(&cancelled.id, on(6, 2 * HOUR)));

    Week { modes }
}

fn spread(count: i64, median: Value, high: Value) -> Value {
    json!({ "count": count, "median": median, "high": high })
}

/// A day with nothing in it; `expected` sets what each day holds.
fn quiet() -> Value {
    let none = spread(0, Value::Null, Value::Null);
    json!({
        "games": {
            "total": 0, "ranked": 0,
            "byMode": { "bo1": 0, "bo3": 0, "random": 0, "jlards": 0, "daily": 0, "other": 0 },
            "bySeats": { "personVsPerson": 0, "personVsAi": 0, "botVsBot": 0 },
            "abandoned": 0, "lostOnTime": 0,
        },
        "players": {
            "active": 0, "new": 0,
            "cohorts": [
                { "days": 1, "created": 0, "played": 0 },
                { "days": 7, "created": 0, "played": 0 },
                { "days": 30, "created": 0, "played": 0 },
            ],
        },
        "times": {
            "percents": { "median": ADMIN_DAILY_MEDIAN_PERCENT, "high": ADMIN_DAILY_HIGH_PERCENT },
            "gameSeconds": none, "gameTurns": none, "queueWaitSeconds": none, "turnSeconds": none,
        },
        "practice": { "claims": 0, "byOutcome": {} },
        "runs": { "dungeon": { "finished": 0, "won": 0 }, "assault": { "finished": 0, "won": 0 } },
        "economy": {
            "jloreGranted": 0, "jloreSpent": 0, "jloreGrantedByReason": {}, "packsOpened": 0,
            "cosmeticsGranted": 0,
        },
    })
}

fn set(figures: &mut Value, changes: &[(&str, Value)]) {
    for (pointer, value) in changes {
        *figures.pointer_mut(pointer).unwrap_or_else(|| panic!("no {pointer}")) = value.clone();
    }
}

fn expected(day: i64) -> Value {
    let mut figures = quiet();
    let changes: Vec<(&str, Value)> = match day {
        // The queue (30 s wait, ranked), the room, the Conquest game (abandoned) and the bots' rematch.
        0 => vec![
            ("/games/total", json!(4)),
            ("/games/ranked", json!(1)),
            ("/games/byMode/bo1", json!(1)),
            ("/games/byMode/bo3", json!(1)),
            ("/games/byMode/random", json!(2)),
            ("/games/bySeats", json!({ "personVsPerson": 2, "personVsAi": 1, "botVsBot": 1 })),
            ("/games/abandoned", json!(1)),
            ("/players/active", json!(4)),
            ("/players/new", json!(1)),
            (
                "/players/cohorts",
                json!([
                    { "days": 1, "created": 1, "played": 1 },
                    { "days": 7, "created": 1, "played": 1 },
                    { "days": 30, "created": 1, "played": 1 },
                ]),
            ),
            ("/times/gameSeconds", spread(3, json!(600), json!(1200))),
            ("/times/gameTurns", spread(3, json!(12), json!(20))),
            ("/times/queueWaitSeconds", spread(2, json!(30), json!(30))),
            ("/times/turnSeconds", spread(2, json!(3), json!(4))),
        ],
        // The daily game lost on time and the rematch; day 0's newcomer did not come back.
        1 => vec![
            ("/games/total", json!(2)),
            ("/games/byMode/bo1", json!(1)),
            ("/games/byMode/daily", json!(1)),
            ("/games/bySeats/personVsPerson", json!(2)),
            ("/games/lostOnTime", json!(1)),
            ("/players/active", json!(3)),
            ("/players/cohorts/0/created", json!(1)),
            ("/times/gameSeconds", spread(1, json!(900), json!(900))),
            ("/times/gameTurns", spread(1, json!(10), json!(10))),
        ],
        2 => vec![("/practice", json!({ "claims": 3, "byOutcome": { "paid": 2, "expired": 1 } }))],
        3 => vec![
            ("/players/new", json!(1)),
            (
                "/runs",
                json!({ "dungeon": { "finished": 2, "won": 1 }, "assault": { "finished": 1, "won": 0 } }),
            ),
        ],
        4 => vec![
            ("/games/total", json!(1)),
            ("/games/byMode/other", json!(1)),
            ("/games/bySeats/personVsPerson", json!(1)),
            ("/players/active", json!(2)),
            ("/players/cohorts/0", json!({ "days": 1, "created": 1, "played": 1 })),
            ("/times/gameSeconds", spread(1, json!(300), json!(300))),
            ("/times/gameTurns", spread(1, json!(4), json!(4))),
        ],
        5 => vec![(
            "/economy",
            json!({
                "jloreGranted": 120, "jloreSpent": 30, "jloreGrantedByReason": { "game": 100, "quest": 20 },
                "packsOpened": 1, "cosmeticsGranted": 2,
            }),
        )],
        // The day before the week: the account that joined it.
        -1 => vec![("/players/new", json!(1))],
        // Day -1's newcomer, a week on, waited in the queue and played no game.
        6 => vec![
            ("/players/cohorts/1/created", json!(1)),
            ("/times/queueWaitSeconds", spread(2, json!(90), json!(90))),
        ],
        // Day 0's newcomer, a week on.
        7 => vec![("/players/cohorts/1/created", json!(1))],
        _ => vec![],
    };
    set(&mut figures, &changes);
    figures
}

async fn build(harness: &StoreHarness, start: i64, at: i64) -> Value {
    let mut tx = harness.db.begin(None).await.expect("begin");
    let (_, row) = build_day(&mut tx, start, at).await.expect("a build");
    tx.commit().await.expect("commit");
    assert_eq!(row.day, day_of(start));
    assert_eq!(row.built_at, at);
    row.figures
}

async fn r6026000_a_week_of_games_yields_each_days_figures(harness: &StoreHarness) {
    let week = write_week(harness).await;
    for (match_id, mode) in &week.modes {
        let held = q!(harness, matches_mode_of(match_id)).map(|mode| mode.as_str());
        assert_eq!(held, *mode, "{}: matches_mode_of({match_id})", harness.name);
    }
    for day in -1..=7 {
        let figures = build(harness, on(day, 0), on(7, HOUR)).await;
        assert_eq!(figures, expected(day), "{}: day {day}, {}", harness.name, day_of(on(day, 0)));
    }
    let rows = q!(harness, admin_daily_range(&day_of(on(0, 0)), &day_of(on(6, 0))));
    let days: Vec<String> = rows.iter().map(|row| row.day.clone()).collect();
    assert_eq!(days, (0..=6).map(|day| day_of(on(day, 0))).collect::<Vec<_>>(), "{}", harness.name);
}

async fn r6026000_a_rebuild_keeps_keys_it_does_not_build(harness: &StoreHarness) {
    let day = day_of(on(0, 0));
    let planted = json!({ "peaks": { "online": 7 }, "games": { "total": 99 } });
    let first = q!(harness, admin_daily_put(&day, &planted, on(0, HOUR)));
    assert_eq!(first.figures, planted, "{}", harness.name);
    let figures = build(harness, on(0, 0), on(1, HOUR)).await;
    assert_eq!(figures["peaks"], json!({ "online": 7 }), "{}", harness.name);
    assert_eq!(figures["games"], quiet()["games"], "{}: a built group is replaced whole", harness.name);
    let held = q!(harness, admin_daily_get(&day)).expect("the row");
    assert_eq!((held.figures, held.built_at), (figures, on(1, HOUR)), "{}", harness.name);
    assert!(q!(harness, admin_daily_get(&day_of(on(1, 0)))).is_none(), "{}", harness.name);
}

/// The loadouts a match froze, `automated` by seat (R7859002).
fn token_loadouts(automated: (bool, bool)) -> Value {
    let seat = |automated| Loadout { automated, ..Loadout::defaults() };
    json!({ "loadouts": [seat(automated.0), seat(automated.1)] })
}

async fn token(harness: &StoreHarness, owner_id: &str) -> String {
    let token = BotToken {
        id: id(),
        profile_id: owner_id.to_string(),
        name: "bot".to_string(),
        token_hash: token_hash(&mint_token()),
        scopes: vec![BotScope::PlayRanked, BotScope::PlayArena],
        created_at: on(-30, 0),
        expires_at: on(400, 0),
        revoked_at: None,
        last_used_at: None,
        last_ip_hash: None,
        standing: "good".to_string(),
    };
    q!(harness, bot_tokens_insert(&token));
    token.id
}

/// R8984000: a token's seat is a bot's in a day's figures, and its owner is not active for it.
async fn r8984000_a_day_counts_a_tokens_seat_as_a_bots(harness: &StoreHarness) {
    let owner = person(harness, on(-1, HOUR)).await;
    let other = person(harness, on(-1, HOUR)).await;
    let met = person(harness, on(-7, HOUR)).await;
    let (mine, theirs) = (token(harness, &owner).await, token(harness, &other).await);

    // An arena game between two tokens.
    let arena = id();
    let seat = |token_id: &str, owner_id: &str| {
        Some(ArenaSeat { token_id: token_id.to_string(), owner_id: owner_id.to_string() })
    };
    let row = ArenaMatchRow {
        match_id: arena.clone(),
        kind: ArenaKind::Arena,
        seats: (seat(&mine, &owner), seat(&theirs, &other)),
        house_bot_id: None,
        created_at: on(0, HOUR),
        finished_at: None,
    };
    q!(harness, bot_arena_matches_insert(&row, &(owner.clone(), other.clone()), &harness.catalog_version));
    start_match(harness, &arena, [&owner, &other], on(0, HOUR), token_loadouts((true, true))).await;
    end_match(harness, &arena, [&owner, &other], on(0, HOUR + 5 * MINUTE), "hero-death", 7).await;

    // A ranked queue game the token began in seat p1 and a Glitch's swap ended in seat p2 (R677).
    let ids = [id(), id()];
    for (ticket, profile) in ids.iter().zip([&owner, &met]) {
        let row = from(json!({
            "id": ticket, "profileId": profile, "rating": 1000, "mode": "bo1", "deck": deck(harness, 0),
            "trio": null, "catalogVersion": harness.catalog_version, "enqueuedAt": on(0, 2 * HOUR),
            "status": "open", "matchId": null,
        }));
        q!(harness, tickets_insert(&row));
    }
    let terms =
        QueueTerms { ticket_id: ids[0].clone(), ranked: true, token_id: Some(mine.clone()), ip_hash: None };
    q!(harness, queue_terms_insert(&terms));
    let queued = id();
    assert!(q!(harness, tickets_claim_pair(&ids[0], &ids[1], &queued, on(0, 2 * HOUR + 30 * SECOND))));
    start_match(harness, &queued, [&owner, &met], on(0, 3 * HOUR), token_loadouts((true, false))).await;
    end_match(harness, &queued, [&met, &owner], on(0, 3 * HOUR + 10 * MINUTE), "hero-death", 9).await;

    let figures = build(harness, on(0, 0), on(1, HOUR)).await;
    let held = |pointer: &str| figures.pointer(pointer).cloned().unwrap_or_else(|| panic!("no {pointer}"));
    assert_eq!(held("/games/total"), json!(2), "{}", harness.name);
    assert_eq!(
        held("/games/bySeats"),
        json!({ "personVsPerson": 0, "personVsAi": 1, "botVsBot": 1 }),
        "{}",
        harness.name
    );
    assert_eq!(held("/players/active"), json!(1), "{}: only the person met", harness.name);
    assert_eq!(
        held("/players/cohorts/0"),
        json!({ "days": 1, "created": 2, "played": 0 }),
        "{}: the owners played nothing",
        harness.name
    );
    assert_eq!(
        held("/players/cohorts/1"),
        json!({ "days": 7, "created": 1, "played": 1 }),
        "{}",
        harness.name
    );
    assert_eq!(held("/times/queueWaitSeconds/count"), json!(1), "{}: the person's wait only", harness.name);
    assert_eq!(held("/times/gameSeconds/count"), json!(1), "{}", harness.name);
}

async fn r9833000_the_account_counts_are_people_by_when_last_seen(harness: &StoreHarness) {
    let now = on(40, 0);
    for seen_days_ago in [Some(0), Some(3), Some(20), Some(35), None] {
        let profile_id = person(harness, on(0, 0)).await;
        if let Some(days) = seen_days_ago {
            q!(harness, presence_touch(&profile_id, now - days * MS_PER_DAY));
        }
    }
    let counts = q!(harness, account_counts(now));
    let seen: Vec<(i64, i64)> = counts.seen.iter().map(|seen| (seen.days, seen.people)).collect();
    assert_eq!(counts.people, 5, "{}", harness.name);
    assert_eq!(seen, [(1, 1), (7, 2), (30, 3)], "{}", harness.name);
}

async fn r9898000_the_newest_accounts_are_people_by_when_they_joined_or_were_seen(harness: &StoreHarness) {
    let early = person(harness, on(0, 0)).await;
    let seen = person(harness, on(1, 0)).await;
    let late = person(harness, on(20, 0)).await;
    bot(harness).await;
    q!(harness, presence_touch(&seen, on(30, 0)));
    let listed = q!(harness, accounts_newest(10));
    let ids: Vec<&str> = listed.iter().map(|one| one.profile_id.as_str()).collect();
    assert_eq!(ids, [&seen, &late, &early], "{}: the newest first, no bot", harness.name);
    assert_eq!(
        (listed[0].created_at, listed[0].last_seen_at),
        (on(1, 0), Some(on(30, 0))),
        "{}",
        harness.name
    );
    assert_eq!((listed[1].last_seen_at, listed[1].games, listed[1].synthetic), (None, 0, false));
    assert_eq!(listed[0].username, q!(harness, profiles_get_by_id(&seen)).expect("the profile").username());
    assert_eq!(q!(harness, accounts_newest(1)).len(), 1, "{}: no more than asked", harness.name);

    assert_eq!(q!(harness, profiles_set_synthetic(&late, true)), Some(false), "{}", harness.name);
    assert_eq!(q!(harness, profiles_set_synthetic(&late, true)), Some(true), "{}", harness.name);
    let marked = |all: Vec<ListedAccount>| -> Vec<String> {
        all.into_iter().filter(|one| one.synthetic).map(|one| one.profile_id).collect()
    };
    assert_eq!(marked(q!(harness, accounts_newest(10))), std::slice::from_ref(&late), "{}", harness.name);
    assert_eq!(q!(harness, profiles_set_synthetic(&late, false)), Some(true), "{}", harness.name);
    assert_eq!(marked(q!(harness, accounts_newest(10))), Vec::<String>::new(), "{}", harness.name);
    assert_eq!(q!(harness, profiles_set_synthetic(&id(), true)), None, "{}: no such profile", harness.name);
}

macro_rules! both {
    ($($case:ident),+ $(,)?) => {
        mod memory {
            $(
                #[tokio::test]
                async fn $case() {
                    let harness = $crate::store::contract::StoreHarness::memory();
                    harness.reset().await;
                    super::$case(&harness).await;
                    harness.close().await;
                }
            )+
        }

        /// Real Postgres, one test at a time on shared tables; skipped without `DATABASE_URL`.
        mod postgres {
            $(
                #[tokio::test]
                async fn $case() {
                    let _one_at_a_time = super::PG_SERIAL.lock().await;
                    let Some(harness) = $crate::store::contract::StoreHarness::postgres().await else {
                        return;
                    };
                    harness.reset().await;
                    super::$case(&harness).await;
                    harness.close().await;
                }
            )+
        }
    };
}

both!(
    r6026000_a_week_of_games_yields_each_days_figures,
    r6026000_a_rebuild_keeps_keys_it_does_not_build,
    r8984000_a_day_counts_a_tokens_seat_as_a_bots,
    r9833000_the_account_counts_are_people_by_when_last_seen,
    r9898000_the_newest_accounts_are_people_by_when_they_joined_or_were_seen
);
