//! What a ranked game's end leaves its people beside their ratings (R9259000): the game in their own history, its
//! pay, and its counts in the public totals.

use std::collections::BTreeMap;

use jackioh_engine::PlayerId;
use jackioh_run::battlegrounds::{BgSeatRecord, BgStatKind};
use jackioh_run::config::BG_TOP_PLACES;
use jackioh_shared::economy::fleet::FleetPlay;
use jackioh_shared::economy::quests::GameTally;
use jackioh_shared::ranked::battlegrounds_stats::{BgCardTotal, BgTally, publish, publish_due};

use crate::battlegrounds::ratings::rate_game;
use crate::battlegrounds::stats_store::BgHistoryRow;
use crate::battlegrounds::store::{BgSave, BgSeatRow};
use crate::config::{BG_STATS_PUBLISH_GAMES, BG_STATS_PUBLISH_SEATS};
use crate::db::store::{StoreResult, Tx};
use crate::economy::rewards::{GameMode, GameSummary, pay_table_rewards};

/// What the end of a ranked game needs beside its save.
pub struct RankedEnd<'a> {
    /// The patch its statistics count in (R9259003).
    pub patch: &'a str,
    /// Whether the economy is live.
    pub pays: bool,
    /// Its seats as they were dealt, and what each left.
    pub seats: &'a [BgSeatRow],
    pub records: &'a [BgSeatRecord],
}

/// R9259000: writes `save`, a ranked game's end, and all it leaves, in the caller's transaction. False, with nothing
/// written, when another server has the game.
pub async fn end_ranked(t: &mut Tx<'_>, save: &BgSave, end: &RankedEnd<'_>) -> StoreResult<bool> {
    let people: Vec<String> = end
        .seats
        .iter()
        .filter_map(|seat| seat.profile_id.clone())
        .collect();
    let accounts = t.battlegrounds_accounts_hold(&people).await?;
    if !t.battlegrounds_save_ranked(save).await? {
        return Ok(false);
    }
    let moved = rate_game(t, end.seats, save).await?;
    let ended = Ended {
        id: &save.id,
        at: save.at,
        patch: end.patch,
        pays: end.pays,
        seats: end.seats,
        records: end.records,
        moved: &moved,
    };
    record_game(t, &ended, &accounts).await?;
    Ok(true)
}

/// A finished ranked game.
pub struct Ended<'a> {
    pub id: &'a str,
    pub at: i64,
    pub patch: &'a str,
    pub pays: bool,
    pub seats: &'a [BgSeatRow],
    pub records: &'a [BgSeatRecord],
    /// What `rate_game` answered.
    pub moved: &'a [(usize, f64, f64)],
}

struct Finisher<'a> {
    profile_id: &'a str,
    record: &'a BgSeatRecord,
    rated: Option<(f64, f64)>,
}

/// The seats dealt to `accounts`, in their order.
fn finishers<'a>(game: &Ended<'a>, accounts: &'a [String]) -> Vec<Finisher<'a>> {
    let finisher = |profile_id: &'a String| {
        let dealt = |seat: &BgSeatRow| seat.profile_id.as_ref() == Some(profile_id);
        let seat = game.seats.iter().position(dealt)?;
        let moved = game.moved.iter().find(|(moved, ..)| *moved == seat);
        Some(Finisher {
            profile_id,
            record: game.records.get(seat)?,
            rated: moved.map(|(_, before, after)| (*before, *after)),
        })
    };
    accounts.iter().filter_map(finisher).collect()
}

/// Records `game` in the transaction that ends it, for those of its people `battlegrounds_accounts_hold` answered.
/// One in a history already is recorded for nothing more, so a game counts and pays once (R9259000).
pub async fn record_game(t: &mut Tx<'_>, game: &Ended<'_>, accounts: &[String]) -> StoreResult<()> {
    let people = finishers(game, accounts);
    let rows: Vec<BgHistoryRow> = people
        .iter()
        .map(|person| BgHistoryRow {
            profile_id: person.profile_id.to_string(),
            game_id: game.id.to_string(),
            ended_at: game.at,
            patch: game.patch.to_string(),
            place: person.record.place,
            hero: person.record.hero.clone(),
            finish: person.record.finish.clone(),
            rated: person.rated,
        })
        .collect();
    let added = t.battlegrounds_histories_add(&rows).await?;
    let new = |person: &&Finisher<'_>| added.iter().any(|id| id == person.profile_id);
    if game.pays {
        // R9259002: nothing for a seat its person never played a round of.
        let played = people
            .iter()
            .filter(new)
            .filter(|person| person.record.rounds > 0);
        let paid: Vec<GameSummary> = played.map(|person| summary_of(game, person)).collect();
        pay_table_rewards(t, &paid).await?;
    }
    if added.is_empty() {
        return Ok(());
    }
    let public = people
        .iter()
        .filter(new)
        .map(|person| person.record)
        .filter(|record| record.is_public());
    let totals = totals_of(public);
    // Last: every game that ends takes the patch's row, then adds to its totals. The game counts whoever finished
    // it, so when the statistics move says nothing of its bots (R9259003).
    let shown = t.battlegrounds_game_counted(game.patch, &totals).await?;
    if publish_due(shown.counted, shown.published, BG_STATS_PUBLISH_GAMES) {
        let live = t.battlegrounds_totals(game.patch).await?;
        let rows = publish(&shown.rows, live, BG_STATS_PUBLISH_SEATS);
        t.battlegrounds_publish(game.patch, &rows).await?;
    }
    Ok(())
}

fn summary_of(game: &Ended<'_>, person: &Finisher<'_>) -> GameSummary {
    GameSummary {
        mode: GameMode::Battlegrounds,
        profile_id: person.profile_id.to_string(),
        player: PlayerId::P1,
        won: Some(person.record.place <= BG_TOP_PLACES),
        actions: person.record.rounds.into(),
        match_id: game.id.to_string(),
        at: game.at,
        bot: false,
        tally: GameTally::default(),
        proficiency: Vec::new(),
        fleet: FleetPlay::default(),
    }
}

/// These seats' counts added up (R9259001), by kind and id.
fn totals_of<'a>(records: impl Iterator<Item = &'a BgSeatRecord>) -> Vec<BgCardTotal> {
    let mut totals: BTreeMap<(BgStatKind, &str), BgCardTotal> = BTreeMap::new();
    for record in records {
        for count in &record.counts {
            let total = totals
                .entry((count.kind, &count.id))
                .or_insert_with(|| BgCardTotal {
                    kind: count.kind,
                    id: count.id.clone(),
                    tally: BgTally::default(),
                    offers: 0,
                    picks: 0,
                });
            if count.used {
                total.tally.add(BgTally::of(record.place));
            }
            total.offers += i64::from(count.offers);
            total.picks += i64::from(count.picks);
        }
    }
    totals.into_values().collect()
}
