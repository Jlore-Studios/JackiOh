//! SPEC §18.14, against both stores: what a ranked Battlegrounds game's end writes for its people, once however often
//! or by however many it is written (R9259000), and what a purge and an account's deletion take (R9259004,
//! R9259005). `r9259001_what_a_game_writes_is_bounded` measures it on Postgres.

use std::collections::BTreeMap;

use jackioh_engine::PlayerId;
use jackioh_engine::wire::newest_shipped_set;
use jackioh_run::battlegrounds::{
    BgEntry, BgPhase, BgSeatRecord, BgSeatSetup, BgSetup, BgStatKind, BgStep, bg_bot_action, bg_content,
    bg_create, bg_record, bg_step,
};
use jackioh_run::config::BG_SEATS_MAX;
use jackioh_server::battlegrounds::records::{Ended, record_game};
use jackioh_server::battlegrounds::stats_store::BgHistoryCursor;
use jackioh_server::battlegrounds::store::{BgGameRow, BgSave, BgSeatRow};
use jackioh_server::config::{
    JLORE_GAMES_DAILY_CAP, JLORE_LADDER_LOSS, JLORE_LADDER_WIN, MS_PER_DAY, XP_GAME_CAP,
};
use jackioh_server::db::store::{Db, ProfileCreateInput, StoreResult};
use jackioh_server::economy::rewards::{GameMode, GameSummary, game_xp, pay_game_rewards, utc_day_bounds};
use jackioh_shared::ranked::battlegrounds_stats::BgTally;
use sqlx::Connection;

use super::contract::{PG_SERIAL, StoreHarness};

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

macro_rules! both_stores {
    ($($case:ident),+ $(,)?) => {
        mod memory {
            $(
                #[tokio::test]
                async fn $case() {
                    let harness = super::StoreHarness::memory();
                    harness.reset().await;
                    super::$case(&harness).await;
                    harness.close().await;
                }
            )+
        }

        mod postgres {
            $(
                #[tokio::test]
                async fn $case() {
                    let _one_at_a_time = super::PG_SERIAL.lock().await;
                    let Some(harness) = super::StoreHarness::postgres().await else {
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

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

async fn account(harness: &StoreHarness) -> String {
    let email = format!("bg-stats-{}@example.test", id());
    let user_id = harness.new_user_id(&email).await;
    let new = ProfileCreateInput { user_id, email, rating: 1000.0, at: harness.now() };
    q!(harness, profiles_create(&new)).id
}

async fn accounts<const N: usize>(harness: &StoreHarness) -> [String; N] {
    let mut ids = Vec::new();
    for _ in 0..N {
        ids.push(account(harness).await);
    }
    ids.try_into().expect("as many as asked")
}

/// What each seat of a whole lobby of eight people left, each playing as a bot of its strength would.
fn played(seed: &str) -> Vec<BgSeatRecord> {
    jackioh_cards::register_all();
    let content = bg_content();
    let seat = |n: usize| BgSeatSetup { name: format!("P{n}"), ..BgSeatSetup::default() };
    let setup =
        BgSetup { seed: seed.into(), seats: (0..BG_SEATS_MAX).map(seat).collect(), ..BgSetup::default() };
    let mut state = bg_create(&setup, &content).expect("a lobby");
    while state.phase != BgPhase::Over {
        let act = |seat| {
            let action = bg_bot_action(&state, &content, seat, seat % 5 + 1)?;
            Some(BgStep::Act { seat, action })
        };
        let step = (0..BG_SEATS_MAX).find_map(act).unwrap_or(BgStep::EndPhase);
        let entry = BgEntry { salt: format!("{seed}-{}", state.steps), step };
        state = bg_step(&state, &content, &entry).expect("a legal step");
    }
    (0..BG_SEATS_MAX).map(|seat| bg_record(&state, &content, seat).expect("a placed seat")).collect()
}

fn people(ids: &[String]) -> Vec<BgSeatRow> {
    ids.iter().map(|id| BgSeatRow { profile_id: Some(id.clone()), ..BgSeatRow::default() }).collect()
}

struct Game {
    id: String,
    at: i64,
    seats: Vec<BgSeatRow>,
    records: Vec<BgSeatRecord>,
}

impl Game {
    /// As the end of a game writes it, in a transaction of its own.
    async fn record(&self, db: &Db) -> StoreResult<()> {
        let ids: Vec<String> = self.seats.iter().filter_map(|seat| seat.profile_id.clone()).collect();
        let mut t = db.begin(None).await?;
        let accounts = t.battlegrounds_accounts_hold(&ids).await?;
        let ended = Ended {
            id: &self.id,
            at: self.at,
            patch: "v0.1.0",
            pays: true,
            seats: &self.seats,
            records: &self.records,
            moved: &[(0, 1000.0, 1012.25)],
        };
        record_game(&mut t, &ended, &accounts).await?;
        t.commit().await
    }
}

/// What an account's games paid it on `at`'s day.
async fn paid(harness: &StoreHarness, who: &str, at: i64) -> i64 {
    let (from, until) = utc_day_bounds(at);
    q!(harness, economy_game_jlore_totals(who, from, until, "")).day
}

async fn xp(harness: &StoreHarness, who: &str) -> i64 {
    let newest = newest_shipped_set();
    let tracks = q!(harness, economy_tracks_get(who));
    tracks.iter().find(|track| track.set_id == newest.as_str()).map_or(0, |track| track.xp)
}

async fn r9259000_a_game_written_by_two_at_once_counts_and_pays_once(harness: &StoreHarness) {
    let ids: [String; 8] = accounts(harness).await;
    let game = Game { id: id(), at: harness.now(), seats: people(&ids), records: played("once") };
    let (one, other) = tokio::join!(game.record(&harness.db), game.record(&harness.db));
    one.and(other).unwrap_or_else(|error| panic!("{}: {error}", harness.name));
    game.record(&harness.db).await.expect("a retry");
    for (who, record) in ids.iter().zip(&game.records) {
        let jlore = if record.place <= 4 { JLORE_LADDER_WIN } else { JLORE_LADDER_LOSS };
        assert_eq!(
            paid(harness, who, game.at).await,
            i64::from(jlore),
            "{}: place {}",
            harness.name,
            record.place
        );
        assert_eq!(xp(harness, who).await, (100 * i64::from(record.rounds)).min(XP_GAME_CAP.into()));
        assert_eq!(q!(harness, battlegrounds_history(who, None, 9)).len(), 1);
        let heroes = q!(harness, battlegrounds_player_heroes(who));
        assert_eq!((heroes.len(), heroes[0].tally), (1, BgTally::of(record.place)));
    }

    // The totals equal a count by hand.
    let mut wanted: BTreeMap<(BgStatKind, String), (BgTally, i64, i64)> = BTreeMap::new();
    for record in &game.records {
        for count in &record.counts {
            let row = wanted.entry((count.kind, count.id.clone())).or_default();
            if count.used {
                row.0.add(BgTally::of(record.place));
            }
            row.1 += i64::from(count.offers);
            row.2 += i64::from(count.picks);
        }
    }
    let totals = q!(harness, battlegrounds_totals("v0.1.0"));
    let found: Vec<_> =
        totals.iter().map(|row| ((row.kind, row.id.clone()), (row.tally, row.offers, row.picks))).collect();
    assert_eq!(found, wanted.into_iter().collect::<Vec<_>>(), "{}", harness.name);
    let patches = q!(harness, battlegrounds_totals_patches());
    assert_eq!(
        patches.iter().map(|one| (one.patch.as_str(), one.games)).collect::<Vec<_>>(),
        [("v0.1.0", 8)]
    );
}

async fn r9259000_games_that_end_at_once_never_block_each_other(harness: &StoreHarness) {
    let records = [played("one"), played("two")];
    let mut games = Vec::new();
    for n in 0..6 {
        let ids: [String; 8] = accounts(harness).await;
        let records = records[n % 2].clone();
        games.push(Game { id: id(), at: harness.now(), seats: people(&ids), records });
    }
    let mut ends = tokio::task::JoinSet::new();
    for game in games {
        let db = harness.db.clone();
        ends.spawn(async move { game.record(&db).await });
    }
    for end in ends.join_all().await {
        end.unwrap_or_else(|error| panic!("{}: {error}", harness.name));
    }
    assert_eq!(q!(harness, battlegrounds_totals_patches())[0].games, 48);
}

async fn r9259002_the_days_cap_is_the_ladders_too(harness: &StoreHarness) {
    let [who] = accounts(harness).await;
    let at = harness.now();
    let mut records = played("cap");
    records.sort_by_key(|record| record.place);
    let game = |place: usize| Game {
        id: id(),
        at,
        seats: people(std::slice::from_ref(&who)),
        records: vec![records[place - 1].clone()],
    };
    let ladder = |n: i64| GameSummary {
        mode: GameMode::Ladder,
        profile_id: who.clone(),
        player: PlayerId::P1,
        won: Some(true),
        actions: 0,
        match_id: format!("ladder-{n}"),
        at,
        bot: false,
        tally: Default::default(),
        proficiency: Vec::new(),
        fleet: Default::default(),
    };
    let wins = JLORE_GAMES_DAILY_CAP / i64::from(JLORE_LADDER_WIN) - 1;
    let mut t = harness.db.begin(None).await.expect("begin");
    for n in 0..wins {
        pay_game_rewards(&mut t, &ladder(n)).await.expect("a ladder win");
    }
    t.commit().await.expect("commit");
    // Half a win is left after a loss, and nothing after the next.
    game(8).record(&harness.db).await.expect("a loss");
    assert_eq!(JLORE_GAMES_DAILY_CAP - paid(harness, &who, at).await, i64::from(JLORE_LADDER_LOSS));
    let before = xp(harness, &who).await;
    game(1).record(&harness.db).await.expect("a win");
    assert_eq!(paid(harness, &who, at).await, JLORE_GAMES_DAILY_CAP);
    let earned = game_xp(GameMode::Battlegrounds, records[0].rounds.into(), true);
    assert_eq!(xp(harness, &who).await, before + earned, "XP is paid past the cap");
    let mut t = harness.db.begin(None).await.expect("begin");
    let after = pay_game_rewards(&mut t, &ladder(wins)).await.expect("a ladder win");
    t.commit().await.expect("commit");
    assert_eq!((after.jlore, after.jlore_capped), (0, true), "and the ladder's games are held back too");
}

async fn r9259001_only_a_seat_its_person_finished_is_in_the_totals(harness: &StoreHarness) {
    let [stayed, left, never, gone] = accounts(harness).await;
    let mut records = played("public")[..4].to_vec();
    (records[1].by_bot, records[1].rounds) = (true, 3);
    (records[2].by_bot, records[2].rounds) = (true, 0);
    records[0].hero = Some("a-hero".to_string());
    let mut seats = people(&[stayed.clone(), left.clone(), never.clone(), gone.clone()]);
    // Dealt to a ladder bot, whose account is one like any other.
    let bot = account(harness).await;
    seats.push(BgSeatRow { bot: true, bot_profile_id: Some(bot.clone()), ..BgSeatRow::default() });
    records.push(records[0].clone());
    assert!(q!(harness, profiles_remove(&gone)));
    let game = Game { id: id(), at: harness.now(), seats, records };
    game.record(&harness.db).await.unwrap_or_else(|error| panic!("{}: {error}", harness.name));

    assert_eq!(q!(harness, battlegrounds_totals_patches())[0].games, 1);
    let used = game.records[0].counts.iter().map(|count| (count.kind, count.id.clone())).collect::<Vec<_>>();
    let found = q!(harness, battlegrounds_totals("v0.1.0"));
    assert_eq!(found.iter().map(|row| (row.kind, row.id.clone())).collect::<Vec<_>>(), used);
    for (who, record) in [&stayed, &left, &never].into_iter().zip(&game.records) {
        let history = q!(harness, battlegrounds_history(who, None, 9));
        assert_eq!((history.len(), history[0].place), (1, record.place), "in their own history all the same");
    }
    let day = |who| paid(harness, who, game.at);
    assert!(day(&stayed).await > 0 && day(&left).await > 0);
    assert_eq!(xp(harness, &left).await, 300, "the rounds they played");
    assert_eq!((day(&never).await, xp(harness, &never).await), (0, 0), "nothing for no round");
    assert_eq!((day(&bot).await, q!(harness, battlegrounds_history(&bot, None, 9)).len()), (0, 0));
}

async fn r9259004_a_history_pages_and_goes_with_its_account_alone(harness: &StoreHarness) {
    let [who, other] = accounts(harness).await;
    let now = harness.now();
    let records = played("pages");
    let mut games = Vec::new();
    // Two of them end together, so the page's edge falls between equal times.
    for (n, at) in [now - 3_000, now - 2_000, now - 2_000, now - 1_000].into_iter().enumerate() {
        let game = Game {
            id: id(),
            at,
            seats: people(&[who.clone(), other.clone()]),
            records: vec![records[n].clone(), records[n + 1].clone()],
        };
        game.record(&harness.db).await.expect("a game");
        games.push(game);
    }
    games.sort_by(|a, b| (b.at, &b.id).cmp(&(a.at, &a.id)));
    let mut read = Vec::new();
    let mut after = None;
    loop {
        let page = q!(harness, battlegrounds_history(&who, after.as_ref(), 1));
        let Some(row) = page.into_iter().next() else { break };
        after = Some(BgHistoryCursor { ended_at: row.ended_at, game_id: row.game_id.clone() });
        read.push(row);
    }
    assert_eq!(read.len(), games.len());
    for (row, game) in read.iter().zip(&games) {
        assert_eq!((&row.game_id, row.ended_at, row.patch.as_str()), (&game.id, game.at, "v0.1.0"));
        assert_eq!((row.place, &row.hero), (game.records[0].place, &game.records[0].hero));
        assert_eq!((&row.finish, row.rated), (&game.records[0].finish, Some((1000.0, 1012.25))));
    }
    assert!(q!(harness, battlegrounds_history(&other, None, 9)).iter().all(|row| row.rated.is_none()));

    let totals = q!(harness, battlegrounds_totals("v0.1.0"));
    assert!(q!(harness, profiles_remove(&who)));
    assert!(q!(harness, battlegrounds_history(&who, None, 9)).is_empty());
    assert!(q!(harness, battlegrounds_player_heroes(&who)).is_empty());
    assert_eq!(q!(harness, battlegrounds_history(&other, None, 9)).len(), 4);
    assert_eq!(q!(harness, battlegrounds_totals("v0.1.0")), totals, "the totals name nobody");
}

async fn r9259005_the_purge_takes_finished_games_and_leaves_histories(harness: &StoreHarness) {
    let [who] = accounts(harness).await;
    let now = harness.now();
    let mut kept = Vec::new();
    for (days, over) in [(9, true), (6, true), (9, false)] {
        let at = now - days * MS_PER_DAY;
        let mut row = BgGameRow {
            id: id(),
            version: 1,
            content_version: "v".to_string(),
            state: Some("{}".to_string()),
            created_at: at,
            saved_at: at,
            ended_at: None,
            voided: false,
            ranked: true,
            seats: people(std::slice::from_ref(&who)),
        };
        q!(harness, battlegrounds_create(&row));
        if over {
            (row.seats[0].place, row.seats[0].over) = (Some(1), true);
            let end = BgSave {
                id: row.id.clone(),
                held: 1,
                content_version: "v".to_string(),
                state: None,
                at,
                voided: false,
                seats: row.seats.clone(),
            };
            assert!(q!(harness, battlegrounds_save(&end)));
            let records = played("purge")[..1].to_vec();
            Game { id: row.id.clone(), at, seats: row.seats, records }
                .record(&harness.db)
                .await
                .expect("a game");
        }
        kept.push(row.id);
    }
    assert_eq!(q!(harness, battlegrounds_games_purge(now - 7 * MS_PER_DAY)), 1);
    let mut left = Vec::new();
    for id in &kept {
        left.push(q!(harness, battlegrounds_get(id)).is_some());
    }
    assert_eq!(left, [false, true, true], "a live one stays however old");
    assert_eq!(q!(harness, battlegrounds_history(&who, None, 9)).len(), 2);
}

both_stores!(
    r9259000_a_game_written_by_two_at_once_counts_and_pays_once,
    r9259000_games_that_end_at_once_never_block_each_other,
    r9259001_only_a_seat_its_person_finished_is_in_the_totals,
    r9259002_the_days_cap_is_the_ladders_too,
    r9259004_a_history_pages_and_goes_with_its_account_alone,
    r9259005_the_purge_takes_finished_games_and_leaves_histories,
);

/// The most a game may add to a person's history, and the most a patch's totals may come to, both with their
/// indexes' keys apart.
const HISTORY_BYTES_MAX: i64 = 2_500;
const PATCH_BYTES_MAX: i64 = 40_000;

#[tokio::test]
async fn r9259001_what_a_game_writes_is_bounded() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(harness) = StoreHarness::postgres().await else {
        return;
    };
    harness.reset().await;
    let mut rounds = 0;
    for n in 0..12 {
        let ids: [String; 8] = accounts(&harness).await;
        let records = played(&format!("bytes-{n}"));
        rounds += records.iter().map(|record| record.rounds).sum::<i32>();
        let game = Game { id: id(), at: harness.now(), seats: people(&ids), records };
        game.record(&harness.db).await.expect("a game");
    }
    let url = std::env::var("DATABASE_URL").expect("Postgres is on");
    let mut db = sqlx::PgConnection::connect(&url).await.expect("a connection");
    let mut sizes = BTreeMap::new();
    for table in ["battlegrounds_histories", "battlegrounds_player_heroes", "battlegrounds_card_totals"] {
        let statement = format!(
            "select count(*), coalesce(sum(pg_column_size(t.*)), 0)::bigint, coalesce(max(pg_column_size(t.*)), 0)::bigint
               from public.{table} t"
        );
        let (rows, bytes, most): (i64, i64, i64) =
            sqlx::query_as(sqlx::AssertSqlSafe(statement)).fetch_one(&mut db).await.expect("a size");
        println!("{table}: {rows} rows, {bytes} bytes, the largest {most}");
        sizes.insert(table, (rows, bytes, most));
    }
    let content = bg_content();
    let entries = content.heroes.len()
        + content.units.len()
        + content.backrow.len()
        + content.spells.len()
        + content.augments.len()
        + jackioh_run::battlegrounds::BG_TRIBES.len();
    println!("a patch's totals: {entries} rows at most; {rounds} rounds lived by 96 seats");
    let (rows, bytes, _) = sizes["battlegrounds_card_totals"];
    assert!(rows <= entries as i64, "one row an entry: {rows} of {entries}");
    assert!(bytes <= PATCH_BYTES_MAX, "{bytes}");
    assert_eq!(sizes["battlegrounds_histories"].0, 96);
    assert!(sizes["battlegrounds_histories"].2 <= HISTORY_BYTES_MAX, "{sizes:?}");
    harness.close().await;
}
