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
use jackioh_server::battlegrounds::records::{Ended, RankedEnd, end_ranked, record_game};
use jackioh_server::battlegrounds::stats_store::{BgHistoryCursor, BgPublished};
use jackioh_server::battlegrounds::store::{BgGameRow, BgSave, BgSeatRow};
use jackioh_server::config::{
    BG_STATS_PUBLISH_GAMES, BG_STATS_PUBLISH_SEATS, JLORE_GAMES_DAILY_CAP, JLORE_LADDER_LOSS,
    JLORE_LADDER_WIN, MS_PER_DAY,
};
use jackioh_server::db::store::{Db, ProfileCreateInput, StoreResult, Tx};
use jackioh_server::economy::rewards::{
    GameMode, GameSummary, game_xp, pay_game_rewards, pay_table_rewards, utc_day_bounds,
};
use jackioh_server::economy::store::{EconomyReason, JloreGrant, JloreReason, Payouts, TrackGrant};
use jackioh_shared::ranked::battlegrounds_stats::{BgCardTotal, BgTally};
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

#[derive(Clone)]
struct Game {
    id: String,
    at: i64,
    seats: Vec<BgSeatRow>,
    records: Vec<BgSeatRecord>,
}

const PATCH: &str = "v0.1.0";

impl Game {
    fn new(at: i64, seats: Vec<BgSeatRow>, records: Vec<BgSeatRecord>) -> Game {
        Game { id: id(), at, seats, records }
    }

    /// Puts it in the store as a live game, whose people are all out already and may be in others.
    async fn deal(self, harness: &StoreHarness) -> Game {
        let row = BgGameRow {
            id: self.id.clone(),
            version: 1,
            content_version: "v".to_string(),
            state: Some("{}".to_string()),
            created_at: self.at,
            saved_at: self.at,
            ended_at: None,
            voided: false,
            ranked: true,
            seats: self.seats.iter().map(|seat| BgSeatRow { over: true, ..seat.clone() }).collect(),
        };
        q!(harness, battlegrounds_create(&row));
        self
    }

    /// Its last save as a server that holds it writes it, in `t`.
    async fn end_in(&self, t: &mut Tx<'_>) -> StoreResult<bool> {
        let placed = self.seats.iter().zip(&self.records).map(|(seat, record)| BgSeatRow {
            place: Some(record.place),
            hero: record.hero.clone(),
            over: true,
            ..seat.clone()
        });
        let save = BgSave {
            id: self.id.clone(),
            held: 1,
            content_version: "v".to_string(),
            state: None,
            at: self.at,
            voided: false,
            seats: placed.collect(),
        };
        let end = RankedEnd { patch: PATCH, pays: true, seats: &self.seats, records: &self.records };
        end_ranked(t, &save, &end).await
    }

    async fn end(&self, db: &Db) -> StoreResult<bool> {
        let mut t = db.begin(None).await?;
        let ended = self.end_in(&mut t).await?;
        t.commit().await?;
        Ok(ended)
    }

    async fn play(self, harness: &StoreHarness) -> Game {
        let game = self.deal(harness).await;
        let ended = game.end(&harness.db).await.unwrap_or_else(|error| panic!("{}: {error}", harness.name));
        assert!(ended, "{}: nobody else had it", harness.name);
        game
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

async fn r9259000_a_game_two_servers_end_at_once_counts_and_pays_once(harness: &StoreHarness) {
    let ids: [String; 8] = accounts(harness).await;
    let game = Game::new(harness.now(), people(&ids), played("once")).deal(harness).await;
    let (one, other) = tokio::join!(game.end(&harness.db), game.end(&harness.db));
    let ended = [one, other].map(|end| end.unwrap_or_else(|error| panic!("{}: {error}", harness.name)));
    assert_eq!(ended.iter().filter(|ended| **ended).count(), 1, "{}: {ended:?}", harness.name);
    assert!(!game.end(&harness.db).await.expect("a retry"));
    // Nor does a write that never asked whose the game is.
    let ended = Ended {
        id: &game.id,
        at: game.at,
        patch: PATCH,
        pays: true,
        seats: &game.seats,
        records: &game.records,
        moved: &[],
    };
    let mut t = harness.db.begin(None).await.expect("begin");
    record_game(&mut t, &ended, &ids).await.expect("a second record");
    t.commit().await.expect("commit");
    for (who, record) in ids.iter().zip(&game.records) {
        let jlore = if record.place <= 4 { JLORE_LADDER_WIN } else { JLORE_LADDER_LOSS };
        assert_eq!(
            paid(harness, who, game.at).await,
            i64::from(jlore),
            "{}: place {}",
            harness.name,
            record.place
        );
        assert_eq!(xp(harness, who).await, game_xp(GameMode::Battlegrounds, record.rounds.into(), true));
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
    let totals = q!(harness, battlegrounds_totals(PATCH));
    let found: Vec<_> =
        totals.iter().map(|row| ((row.kind, row.id.clone()), (row.tally, row.offers, row.picks))).collect();
    assert_eq!(found, wanted.into_iter().collect::<Vec<_>>(), "{}", harness.name);
    let mut t = harness.db.begin(None).await.expect("begin");
    let shown = t.battlegrounds_game_counted(PATCH, &[]).await.expect("a count");
    assert_eq!(shown, BgPublished { counted: 2, ..BgPublished::default() }, "one game before this one");
}

/// Six games end at once, four of their eight people in the next one too, while the ladder pays two of them.
async fn r9259000_games_and_a_ladder_game_that_end_at_once_never_block_each_other(harness: &StoreHarness) {
    const GAMES: usize = 6;
    let records = [played("one"), played("two")];
    let ids: [String; 4 * GAMES] = accounts(harness).await;
    let at = harness.now();
    let mut slowest = std::time::Duration::ZERO;
    for round in 0..5 {
        let mut ends = tokio::task::JoinSet::new();
        for n in 0..GAMES {
            // Half of them sit in the other order, as no lobby is dealt in the order of its accounts.
            let mut seated: Vec<String> =
                (0..8).map(|seat| ids[(4 * n + seat) % ids.len()].clone()).collect();
            if n % 2 == 1 {
                seated.reverse();
            }
            let game = Game::new(at, people(&seated), records[n % 2].clone()).deal(harness).await;
            let db = harness.db.clone();
            ends.spawn(async move {
                let since = std::time::Instant::now();
                game.end(&db).await.map(|ended| (ended, since.elapsed()))
            });
        }
        let mut pair = [ids[0].clone(), ids[5].clone()];
        pair.sort();
        let db = harness.db.clone();
        ends.spawn(async move {
            let since = std::time::Instant::now();
            let mut t = db.begin(None).await?;
            for who in &pair {
                t.economy_lock_account(who).await?;
            }
            for who in &pair {
                pay_game_rewards(&mut t, &ladder(who, at, round)).await?;
            }
            t.commit().await?;
            Ok((true, since.elapsed()))
        });
        for end in ends.join_all().await {
            let (ended, took) = end.unwrap_or_else(|error| panic!("{}: {error}", harness.name));
            assert!(ended);
            slowest = slowest.max(took);
        }
    }
    println!("{}: the slowest of {GAMES} games ending at once took {slowest:?}", harness.name);
    let heroes =
        q!(harness, battlegrounds_totals(PATCH)).into_iter().filter(|row| row.kind == BgStatKind::Hero);
    assert_eq!(heroes.map(|row| row.tally.games).sum::<i64>(), 5 * 8 * GAMES as i64);
    for who in &ids {
        assert_eq!(q!(harness, battlegrounds_history(who, None, 99)).len(), 10);
    }
}

fn ladder(who: &str, at: i64, n: i64) -> GameSummary {
    GameSummary {
        mode: GameMode::Ladder,
        profile_id: who.to_string(),
        player: PlayerId::P1,
        won: Some(true),
        actions: 0,
        match_id: format!("ladder-{n}"),
        at,
        bot: false,
        tally: Default::default(),
        proficiency: Vec::new(),
        fleet: Default::default(),
    }
}

async fn r9259002_the_days_cap_is_the_ladders_too(harness: &StoreHarness) {
    let [who] = accounts(harness).await;
    let at = harness.now();
    let mut records = played("cap");
    records.sort_by_key(|record| record.place);
    let game =
        |place: usize| Game::new(at, people(std::slice::from_ref(&who)), vec![records[place - 1].clone()]);
    let wins = JLORE_GAMES_DAILY_CAP / i64::from(JLORE_LADDER_WIN) - 1;
    let mut t = harness.db.begin(None).await.expect("begin");
    for n in 0..wins {
        pay_game_rewards(&mut t, &ladder(&who, at, n)).await.expect("a ladder win");
    }
    t.commit().await.expect("commit");
    // Half a win is left after a loss, and nothing after the next.
    game(8).play(harness).await;
    assert_eq!(JLORE_GAMES_DAILY_CAP - paid(harness, &who, at).await, i64::from(JLORE_LADDER_LOSS));
    let before = xp(harness, &who).await;
    game(1).play(harness).await;
    assert_eq!(paid(harness, &who, at).await, JLORE_GAMES_DAILY_CAP);
    let earned = game_xp(GameMode::Battlegrounds, records[0].rounds.into(), true);
    assert_eq!(xp(harness, &who).await, before + earned, "XP is paid past the cap");
    let mut t = harness.db.begin(None).await.expect("begin");
    let after = pay_game_rewards(&mut t, &ladder(&who, at, wins)).await.expect("a ladder win");
    t.commit().await.expect("commit");
    assert_eq!((after.jlore, after.jlore_capped), (0, true), "and the ladder's games are held back too");
}

/// Two tables of the same people play the same day, one paid person by person and one at once.
async fn r10009000_a_table_is_paid_as_each_of_it_would_be_alone(harness: &StoreHarness) {
    let (mut alone, mut together): ([String; 4], [String; 4]) =
        (accounts(harness).await, accounts(harness).await);
    alone.sort();
    together.sort();
    let at = harness.now();
    let table = |ids: &[String], n: i64| -> Vec<GameSummary> {
        let seat = |(seat, who): (i64, &String)| GameSummary {
            mode: GameMode::Battlegrounds,
            won: Some((n + seat) % 4 < 2),
            actions: 4 * seat + n % 7,
            ..ladder(who, at, n)
        };
        (0..).zip(ids).map(seat).collect()
    };
    let jlore = |who: &str, delta: i64| JloreGrant {
        profile_id: who.to_string(),
        delta,
        reason: JloreReason::Game,
        reference: None,
        dev: false,
        at,
    };
    // Near enough to the day's cap that these games reach it.
    for who in alone.iter().chain(&together) {
        q!(harness, economy_jlore_grant(&jlore(who, JLORE_GAMES_DAILY_CAP - 301)));
    }
    for n in 0..40 {
        let mut t = harness.db.begin(None).await.expect("begin");
        for summary in table(&alone, n) {
            pay_game_rewards(&mut t, &summary).await.expect("one's pay");
        }
        // The order they come in is no matter.
        let mut seated = table(&together, n);
        seated.reverse();
        pay_table_rewards(&mut t, &seated).await.expect("a table's pay");
        pay_table_rewards(&mut t, &[]).await.expect("nobody's pay");
        t.commit().await.expect("commit");
    }
    for (one, other) in alone.iter().zip(&together) {
        assert_eq!(q!(harness, economy_jlore_get(one)), q!(harness, economy_jlore_get(other)));
        assert_eq!(q!(harness, economy_tracks_get(one)), q!(harness, economy_tracks_get(other)));
        assert_eq!(q!(harness, economy_inventory_get(one)), q!(harness, economy_inventory_get(other)));
        let ledger = q!(harness, economy_ledger_get(one));
        assert!(!ledger.inventory.is_empty(), "premise: levels were reached");
        let games = ledger.jlore.iter().filter(|grant| grant.reason == JloreReason::Game);
        assert_eq!(games.map(|grant| grant.delta).sum::<i64>(), JLORE_GAMES_DAILY_CAP, "premise: the cap");
        let same = serde_json::to_string(&ledger).expect("a ledger").replace(one.as_str(), other);
        let paid = serde_json::to_string(&q!(harness, economy_ledger_get(other))).expect("a ledger");
        assert_eq!(same, paid, "{}: every ledger's rows, in their order", harness.name);
    }

    let who = &alone[0];
    let track = TrackGrant {
        profile_id: who.clone(),
        set_id: newest_shipped_set().as_str().to_string(),
        xp: 1,
        levels: -100,
        rewards: 0,
        reason: EconomyReason::Track,
        reference: None,
        dev: false,
        at,
    };
    let before = q!(harness, economy_ledger_get(who));
    for refused in [
        Payouts { jlore: vec![jlore(who, 5), jlore(who, -1)], ..Payouts::default() },
        Payouts { jlore: vec![jlore(who, 5)], tracks: vec![track], ..Payouts::default() },
    ] {
        let mut t = harness.db.begin(None).await.expect("begin");
        assert!(t.economy_payouts_write(&refused).await.is_err(), "{}: {refused:?}", harness.name);
        drop(t);
        assert_eq!(q!(harness, economy_ledger_get(who)), before, "{}: nothing of it", harness.name);
    }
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
    let game = Game::new(harness.now(), seats, records).deal(harness).await;
    assert!(q!(harness, profiles_remove(&gone)));
    assert!(game.end(&harness.db).await.unwrap_or_else(|error| panic!("{}: {error}", harness.name)));

    let used = game.records[0].counts.iter().map(|count| (count.kind, count.id.clone())).collect::<Vec<_>>();
    let found = q!(harness, battlegrounds_totals(PATCH));
    assert_eq!(found.iter().map(|row| (row.kind, row.id.clone())).collect::<Vec<_>>(), used);
    for (who, record) in [&stayed, &left, &never].into_iter().zip(&game.records) {
        let history = q!(harness, battlegrounds_history(who, None, 9));
        assert_eq!((history.len(), history[0].place), (1, record.place), "in their own history all the same");
    }
    let day = |who| paid(harness, who, game.at);
    assert!(day(&stayed).await > 0 && day(&left).await > 0);
    assert_eq!(
        xp(harness, &left).await,
        game_xp(GameMode::Battlegrounds, 3, false),
        "the rounds they played"
    );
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
        let two = vec![records[n].clone(), records[n + 1].clone()];
        games.push(Game::new(at, people(&[who.clone(), other.clone()]), two).play(harness).await);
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
        assert_eq!((&row.game_id, row.ended_at, row.patch.as_str()), (&game.id, game.at, PATCH));
        assert_eq!((row.place, &row.hero), (game.records[0].place, &game.records[0].hero));
        let seat = q!(harness, battlegrounds_get(&game.id)).expect("the game").seats.remove(0);
        assert_eq!((&row.finish, row.rated), (&game.records[0].finish, seat.rated));
        assert!(row.rated.is_some_and(|(before, after)| before != after));
    }

    let totals = q!(harness, battlegrounds_totals(PATCH));
    assert!(q!(harness, profiles_remove(&who)));
    assert!(q!(harness, battlegrounds_history(&who, None, 9)).is_empty());
    assert!(q!(harness, battlegrounds_player_heroes(&who)).is_empty());
    assert_eq!(q!(harness, battlegrounds_history(&other, None, 9)).len(), 4);
    assert_eq!(q!(harness, battlegrounds_totals(PATCH)), totals, "the totals name nobody");
}

async fn r9259005_the_purge_takes_finished_games_and_leaves_histories(harness: &StoreHarness) {
    let [who] = accounts(harness).await;
    let now = harness.now();
    let mut kept = Vec::new();
    for (days, over) in [(9, true), (6, true), (9, false)] {
        let records = played("purge")[..1].to_vec();
        let game = Game::new(now - days * MS_PER_DAY, people(std::slice::from_ref(&who)), records);
        kept.push(if over { game.play(harness).await.id } else { game.deal(harness).await.id });
    }
    assert_eq!(q!(harness, battlegrounds_games_purge(now - 7 * MS_PER_DAY)), 1);
    let mut left = Vec::new();
    for id in &kept {
        left.push(q!(harness, battlegrounds_get(id)).is_some());
    }
    assert_eq!(left, [false, true, true], "a live one stays however old");
    assert_eq!(q!(harness, battlegrounds_history(&who, None, 9)).len(), 2);
}

/// Plays `lobbies` one at a time, `people_of` each its number of people and the rest bots: what the public route
/// can answer from after each.
async fn answers(
    harness: &StoreHarness,
    lobbies: &[Vec<BgSeatRecord>],
    people_of: impl Fn(usize) -> usize,
) -> Vec<Vec<BgCardTotal>> {
    harness.reset().await;
    let ids: [String; 8] = accounts(harness).await;
    let bots: [String; 8] = accounts(harness).await;
    let mut read = Vec::new();
    for (n, records) in lobbies.iter().enumerate() {
        let seat = |seat: usize| {
            let person = seat < people_of(n);
            BgSeatRow {
                profile_id: person.then(|| ids[seat].clone()),
                bot: !person,
                bot_profile_id: (!person).then(|| bots[seat].clone()),
                ..BgSeatRow::default()
            }
        };
        Game::new(harness.now(), (0..8).map(seat).collect(), records.clone()).play(harness).await;
        let shown = q!(harness, battlegrounds_published(PATCH));
        let patches = q!(harness, battlegrounds_published_patches());
        assert_eq!(patches, if shown.is_empty() { vec![] } else { vec![PATCH.to_string()] });
        read.push(shown);
    }
    read
}

async fn r9259003_the_public_statistics_never_tell_one_game_or_one_seat(harness: &StoreHarness) {
    let step = usize::try_from(BG_STATS_PUBLISH_GAMES).expect("a count");
    let kinds = [played("a"), played("b"), played("c")];
    let lobbies: Vec<_> = (0..3 * step + 5).map(|n| kinds[n % kinds.len()].clone()).collect();
    let alone = |_: usize| 1_usize;
    let whole = |_: usize| 8_usize;
    let mixed = |n: usize| 1 + (5 * n + n / 7) % 8;
    let mut moves = Vec::new();
    for people_of in [&whole as &dyn Fn(usize) -> usize, &mixed, &alone] {
        let read = answers(harness, &lobbies, people_of).await;
        let mut shown: Vec<BgCardTotal> = Vec::new();
        let mut moved = Vec::new();
        for (n, answer) in read.into_iter().enumerate() {
            if answer == shown {
                continue;
            }
            moved.push(n + 1);
            for row in &answer {
                let old = shown.iter().find(|old| (old.kind, &old.id) == (row.kind, &row.id));
                let gained = row.tally.games - old.map_or(0, |old| old.tally.games);
                assert!(
                    old == Some(row) || gained >= BG_STATS_PUBLISH_SEATS,
                    "{}: {row:?} after {old:?}",
                    n + 1
                );
            }
            let kept =
                |old: &BgCardTotal| answer.iter().any(|row| (row.kind, &row.id) == (old.kind, &old.id));
            assert!(shown.iter().all(kept), "a row that was shown stays");
            shown = answer;
        }
        // Nothing that has enough is held back for longer than to the next time.
        for row in q!(harness, battlegrounds_totals(PATCH)) {
            let old = shown.iter().find(|old| (old.kind, &old.id) == (row.kind, &row.id));
            assert!(old.is_some() || row.tally.games < BG_STATS_PUBLISH_SEATS + 5 * 8, "{row:?}");
        }
        assert!(moved.iter().all(|at| at % step == 0), "{}: {moved:?}", harness.name);
        moves.push(moved);
    }
    // When it moves is a matter of games alone: of eight people in each, or of one to eight.
    assert_eq!(moves[0], [step, 2 * step, 3 * step], "{}", harness.name);
    assert_eq!(moves[1], moves[0], "{}", harness.name);
}

both_stores!(
    r9259000_a_game_two_servers_end_at_once_counts_and_pays_once,
    r9259000_games_and_a_ladder_game_that_end_at_once_never_block_each_other,
    r9259001_only_a_seat_its_person_finished_is_in_the_totals,
    r9259003_the_public_statistics_never_tell_one_game_or_one_seat,
    r9259002_the_days_cap_is_the_ladders_too,
    r10009000_a_table_is_paid_as_each_of_it_would_be_alone,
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
    let (mut rounds, mut slowest) = (0, std::time::Duration::ZERO);
    for n in 0..12 {
        let ids: [String; 8] = accounts(&harness).await;
        let records = played(&format!("bytes-{n}"));
        rounds += records.iter().map(|record| record.rounds).sum::<i32>();
        let game = Game::new(harness.now(), people(&ids), records).deal(&harness).await;
        let since = std::time::Instant::now();
        assert!(game.end(&harness.db).await.expect("an end"));
        slowest = slowest.max(since.elapsed());
    }
    println!("the slowest of 12 ends of 8 people, one at a time: {slowest:?}");
    let url = std::env::var("DATABASE_URL").expect("Postgres is on");
    let mut db = sqlx::PgConnection::connect(&url).await.expect("a connection");
    let mut sizes = BTreeMap::new();
    for table in [
        "battlegrounds_histories",
        "battlegrounds_player_heroes",
        "battlegrounds_card_totals",
        "battlegrounds_published_stats",
    ] {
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

/// Whether `task` still runs a while later, as one that waits for a lock does.
async fn waits<T>(task: &tokio::task::JoinHandle<T>) -> bool {
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    !task.is_finished()
}

fn deletion(harness: &StoreHarness, who: &str) -> tokio::task::JoinHandle<StoreResult<bool>> {
    let (db, who) = (harness.db.clone(), who.to_string());
    tokio::spawn(async move {
        let mut t = db.begin(None).await?;
        let gone = t.profiles_remove(&who).await?;
        t.commit().await?;
        Ok(gone)
    })
}

#[tokio::test]
async fn r9259000_a_deletion_waits_for_a_games_end_or_goes_before_it() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(harness) = StoreHarness::postgres().await else {
        return;
    };
    harness.reset().await;
    let ids: [String; 8] = accounts(&harness).await;
    let deal = || Game::new(harness.now(), people(&ids), played("deleted")).deal(&harness);
    let (first, second) = (deal().await, deal().await);
    let histories = async |who: &str| q!(harness, battlegrounds_history(who, None, 9)).len();

    let mut t = harness.db.begin(None).await.expect("begin");
    assert!(first.end_in(&mut t).await.expect("an end"));
    let gone = deletion(&harness, &ids[3]);
    assert!(waits(&gone).await, "the end has the account");
    t.commit().await.expect("commit");
    assert!(gone.await.expect("no panic").expect("no deadlock"));
    assert_eq!((histories(&ids[3]).await, histories(&ids[4]).await), (0, 1));

    let mut t = harness.db.begin(None).await.expect("begin");
    assert!(t.profiles_remove(&ids[4]).await.expect("a deletion"));
    let (db, game) = (harness.db.clone(), second.clone());
    let end = tokio::spawn(async move { game.end(&db).await });
    assert!(waits(&end).await, "the deletion has the account");
    t.commit().await.expect("commit");
    assert!(end.await.expect("no panic").expect("nobody else's is stopped"));
    for (n, who) in ids.iter().enumerate() {
        assert_eq!(histories(who).await, if n == 3 || n == 4 { 0 } else { 2 }, "seat {n}");
    }
    harness.close().await;
}

#[tokio::test]
async fn r9259005_the_purge_and_a_deletion_never_wait_for_each_other_both() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(harness) = StoreHarness::postgres().await else {
        return;
    };
    harness.reset().await;
    let [who, other] = accounts(&harness).await;
    let now = harness.now();
    let old = || {
        let records = played("old")[..2].to_vec();
        Game::new(now - 9 * MS_PER_DAY, people(&[who.clone(), other.clone()]), records).play(&harness)
    };
    let (one, two) = (old().await, old().await);
    let before = now - 7 * MS_PER_DAY;
    let there = async |game: &Game| q!(harness, battlegrounds_get(&game.id)).is_some();

    // A deletion that has got to one of the two games' seats.
    let url = std::env::var("DATABASE_URL").expect("Postgres is on");
    let mut half = sqlx::PgConnection::connect(&url).await.expect("a connection");
    let clear = |game: &Game| {
        let text =
            "update public.battlegrounds_seats set profile_id = null where game_id = $1::uuid and seat = 0";
        sqlx::query::<sqlx::Postgres>(text).bind(game.id.clone())
    };
    sqlx::query("begin").execute(&mut half).await.expect("begin");
    clear(&one).execute(&mut half).await.expect("a seat");
    let mut t = harness.db.begin(None).await.expect("begin");
    let purge = t.battlegrounds_games_purge(before);
    let purged = tokio::time::timeout(std::time::Duration::from_secs(5), purge).await;
    assert_eq!(purged.expect("it waits for nobody").expect("a purge"), 1);
    // It goes on to the other, which the purge has, and is through once that is.
    let rest = clear(&two);
    let rest = tokio::spawn(async move {
        rest.execute(&mut half).await?;
        sqlx::query("commit").execute(&mut half).await
    });
    assert!(waits(&rest).await, "the purge has the seat");
    t.commit().await.expect("commit");
    rest.await.expect("no panic").expect("no deadlock");
    assert_eq!((there(&one).await, there(&two).await), (true, false));

    // A whole one that is not through: the purge leaves its games for the next hour's.
    let mut t = harness.db.begin(None).await.expect("begin");
    assert!(t.profiles_remove(&other).await.expect("a deletion"));
    assert_eq!(q!(harness, battlegrounds_games_purge(before)), 0);
    t.commit().await.expect("commit");
    assert_eq!(q!(harness, battlegrounds_games_purge(before)), 1);
    assert!(!there(&one).await);
    harness.close().await;
}
