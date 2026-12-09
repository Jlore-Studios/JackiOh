//! Conquest series pure transitions over `SeriesRow` (SPEC §9.5, R330–R337, R262–R264).
//!
//! Winning with each of three decks locks them (R330). Picks are sealed and simultaneous (R331); a lone
//! remaining deck is auto-picked (R332). Each change advances `version` for CAS updates (R263); deck wins
//! are derived from `games` (R259, R337). The server stores the rows and calls the transitions; a client
//! reaches them through [`SeriesCall`] and [`SeriesAnswer`] (README.md, the host contract).

use indexmap::IndexSet;
use jackioh_engine::{GameOverReason, PlayerId, Winner};
use serde::{Deserialize, Serialize};

use crate::config::{MS_PER_SECOND, SERIES_MAX_GAMES, SERIES_PICK_SECONDS, SERIES_WINS_NEEDED};
use crate::deck::{FrozenDeck, FrozenTrio, MatchSeat};

/// A series seat; index 0 of `SeriesRow.sides` is `p1`, not necessarily the match's seat.
pub type SeriesSeat = PlayerId;

/// `picking` — both players are choosing the next game's deck (R331, R333);
/// `playing` — the game `next_match_id` names is being played (or about to be started);
/// `over` — decided, played out, forfeited or abandoned (R334).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub enum SeriesStatus {
    #[serde(rename = "picking")]
    Picking,
    #[serde(rename = "playing")]
    Playing,
    #[serde(rename = "over")]
    Over,
}

/// Why a series ended (R334): `decided` (`SERIES_WINS_NEEDED` wins, R330); `exhausted` (`SERIES_MAX_GAMES`
/// played without that); `forfeit` (a side left between games); `abandoned` (no pick before the clock ran
/// out, or a game could not start; unrated, R333, R263).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub enum SeriesEnd {
    #[serde(rename = "decided")]
    Decided,
    #[serde(rename = "exhausted")]
    Exhausted,
    #[serde(rename = "forfeit")]
    Forfeit,
    #[serde(rename = "abandoned")]
    Abandoned,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesGame {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub game_no: i64,
    pub match_id: String,
    #[cfg_attr(feature = "ts", ts(type = "[number, number]"))]
    pub slots: (i64, i64),
    /// The side that was the match's `p1` (R335).
    pub first: SeriesSeat,
    pub winner: Option<Winner>,
    pub reason: Option<GameOverReason>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesSide {
    pub profile_id: String,
    pub trio: FrozenTrio,
    /// Games won; each win locks its deck (R330).
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub wins: i64,
    /// Trio slot picked for the next game, or null. Sealed and final (R331): only its owner's projection
    /// carries it. Set by the server when one deck is left (R332).
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub pick: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesRow {
    pub id: String,
    pub sides: (SeriesSide, SeriesSide),
    pub catalog_version: String,
    /// R604: queue-paired series are ranked; a room's is not. Stored in `series.ranked` (migration 0022).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ranked: Option<bool>,
    /// Each game's seed is `{seed_base}:{game_no}` (R335); the server mints it, R143's e2e override feeds it.
    pub seed_base: String,
    pub status: SeriesStatus,
    pub games: Vec<SeriesGame>,
    /// Match id of the game being picked for or played, minted when its pick phase opens (R263).
    pub next_match_id: String,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub pick_deadline: Option<i64>,
    pub winner: Option<Winner>,
    pub end_reason: Option<SeriesEnd>,
    /// R262: the one rating move, recorded at the end; null until then, if abandoned or unranked (R604).
    pub rating_before: Option<(f64, f64)>,
    pub rating_after: Option<(f64, f64)>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_at: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_at: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ended_at: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub version: i64,
}

const FIRST_GAME: i32 = 1;

const SEATS: [SeriesSeat; 2] = [SeriesSeat::P1, SeriesSeat::P2];

/// `GET /api/series/:id`'s answer: a series on the wire.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesView {
    pub id: String,
    pub status: SeriesStatus,
    pub game_no: i32,
    pub wins_needed: i32,
    pub max_games: i32,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub pick_deadline: Option<i64>,
    /// The server's clock at the answer, so a countdown does not use the device's.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub now: i64,
    pub current_match_id: Option<String>,
    /// R604: queue-paired, so rated; known from the start.
    pub ranked: bool,
    pub you: SeriesViewYou,
    pub opponent: SeriesViewOpponent,
    pub games: Vec<SeriesViewGame>,
    /// Null until over. `ranked`: the series moved your rank (R604); the rating is never sent (R612).
    pub result: Option<SeriesViewResult>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesViewYou {
    pub seat: SeriesSeat,
    pub wins: i32,
    pub trio_name: String,
    /// `won`: the deck has won a game in this series and is locked (R330). `games`: games it played.
    pub decks: Vec<SeriesViewDeck>,
    pub pick: Option<usize>,
    /// R332: your pick was made for you (one unwon deck left).
    pub auto_pick: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesViewDeck {
    pub slot: usize,
    pub name: String,
    pub cards: Vec<String>,
    pub won: bool,
    pub games: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesViewOpponent {
    pub wins: i32,
    /// Only which slots have won: names, cards and picks stay hidden (R336).
    pub decks: Vec<SeriesViewOpponentDeck>,
    pub picked: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesViewOpponentDeck {
    pub slot: usize,
    pub won: bool,
}

/// `"win" | "loss" | "draw"`: one game's result as the viewer reads it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum GameOutcome {
    Win,
    Loss,
    Draw,
}

/// `"win" | "loss" | "draw" | "abandoned"`: the series' outcome as the viewer reads it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum SeriesOutcome {
    Win,
    Loss,
    Draw,
    Abandoned,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesViewGame {
    pub game_no: i32,
    pub match_id: String,
    pub your_slot: usize,
    pub opponent_slot: usize,
    pub you_went_first: bool,
    pub result: Option<GameOutcome>,
    pub reason: Option<GameOverReason>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeriesViewResult {
    pub outcome: SeriesOutcome,
    pub end_reason: SeriesEnd,
    pub ranked: bool,
}

/// Why a transition did not apply. The first five reach a player (the server's `api/series.rs` maps them to
/// 409 or 400); the rest are out-of-turn calls (a CAS retry on a moved row): "nothing to do".
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum SeriesRefusalReason {
    NotPicking,
    Over,
    /// The clock has run out; the sweeper settles the picks (R333).
    PickClosed,
    SlotOutOfRange,
    SlotWon,
    PickSealed,
    /// A late duplicate for another game (R331).
    StalePick,
    PickOpen,
    NotPlaying,
    PicksMissing,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub struct SeriesRefusal {
    pub reason: SeriesRefusalReason,
    pub message: String,
}

impl SeriesRefusal {
    pub fn new(reason: SeriesRefusalReason, message: impl Into<String>) -> SeriesRefusal {
        SeriesRefusal {
            reason,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for SeriesRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SeriesRefusal {}

fn refuse<T>(reason: SeriesRefusalReason, message: impl Into<String>) -> Result<T, SeriesRefusal> {
    Err(SeriesRefusal::new(reason, message))
}

const OVER_MESSAGE: &str = "This series is over.";

pub fn seat_index(seat: SeriesSeat) -> usize {
    if seat == SeriesSeat::P1 { 0 } else { 1 }
}

pub fn other_seat(seat: SeriesSeat) -> SeriesSeat {
    if seat == SeriesSeat::P1 {
        SeriesSeat::P2
    } else {
        SeriesSeat::P1
    }
}

fn winner_of_seat(seat: SeriesSeat) -> Winner {
    if seat == SeriesSeat::P1 {
        Winner::P1
    } else {
        Winner::P2
    }
}

pub fn seat_of(series: &SeriesRow, profile_id: &str) -> Option<SeriesSeat> {
    if series.sides.0.profile_id == profile_id {
        return Some(SEATS[0]);
    }
    if series.sides.1.profile_id == profile_id {
        return Some(SEATS[1]);
    }
    None
}

/// `series.sides[index]` (a pair, SURFACE §4.3); `slot_at` likewise.
fn side_at(series: &SeriesRow, index: usize) -> &SeriesSide {
    if index == 0 {
        &series.sides.0
    } else {
        &series.sides.1
    }
}

fn side_at_mut(series: &mut SeriesRow, index: usize) -> &mut SeriesSide {
    if index == 0 {
        &mut series.sides.0
    } else {
        &mut series.sides.1
    }
}

fn side_of(series: &SeriesRow, seat: SeriesSeat) -> &SeriesSide {
    side_at(series, seat_index(seat))
}

fn side_of_mut(series: &mut SeriesRow, seat: SeriesSeat) -> &mut SeriesSide {
    side_at_mut(series, seat_index(seat))
}

fn slot_at(game: &SeriesGame, index: usize) -> usize {
    (if index == 0 { game.slots.0 } else { game.slots.1 }) as usize
}

fn trio_decks(trio: &FrozenTrio) -> [&FrozenDeck; 3] {
    [&trio.decks.0, &trio.decks.1, &trio.decks.2]
}

pub fn trio_deck(trio: &FrozenTrio, slot: usize) -> Option<&FrozenDeck> {
    trio_decks(trio).get(slot).copied()
}

fn slot_count(series: &SeriesRow, seat: SeriesSeat) -> usize {
    trio_decks(&side_of(series, seat).trio).len()
}

pub fn won_slots(seat: SeriesSeat, games: &[SeriesGame]) -> IndexSet<usize> {
    let index = seat_index(seat);
    let won = Some(winner_of_seat(seat));
    games
        .iter()
        .filter(|game| game.winner == won)
        .map(|game| slot_at(game, index))
        .collect()
}

pub fn unwon_slots(series: &SeriesRow, seat: SeriesSeat, games: &[SeriesGame]) -> Vec<usize> {
    let won = won_slots(seat, games);
    let mut open = Vec::new();
    for slot in 0..slot_count(series, seat) {
        if !won.contains(&slot) {
            open.push(slot);
        }
    }
    open
}

/// R333: a non-picker's deck: their first unwon deck, or null when every deck has won.
pub fn first_unwon(series: &SeriesRow, seat: SeriesSeat, games: &[SeriesGame]) -> Option<usize> {
    unwon_slots(series, seat, games).first().copied()
}

pub fn both_picked(series: &SeriesRow) -> bool {
    series.sides.0.pick.is_some() && series.sides.1.pick.is_some()
}

/// R335: series `p1` goes first in odd games, `p2` in even ones, drawn games counted.
pub fn first_seat_of(game_no: i32) -> SeriesSeat {
    if game_no % 2 == 1 {
        SeriesSeat::P1
    } else {
        SeriesSeat::P2
    }
}

fn game_in_play(series: &SeriesRow) -> Option<&SeriesGame> {
    let last = series.games.last()?;
    if series.status == SeriesStatus::Playing && last.winner.is_none() {
        Some(last)
    } else {
        None
    }
}

fn automatic_pick(series: &SeriesRow, seat: SeriesSeat) -> Option<usize> {
    let open = unwon_slots(series, seat, &series.games);
    if open.len() == 1 {
        open.first().copied()
    } else {
        None
    }
}

/// R262: series `p1`'s score once over (1 win, 0 loss, 0.5 draw); null while not over or abandoned.
pub fn series_score(series: &SeriesRow) -> Option<f64> {
    if series.status != SeriesStatus::Over {
        return None;
    }
    match series.winner {
        None => None,
        Some(Winner::Draw) => Some(0.5),
        Some(Winner::P1) => Some(1.0),
        Some(Winner::P2) => Some(0.0),
    }
}

fn copy(series: &SeriesRow) -> SeriesRow {
    series.clone()
}

fn stamp(mut next: SeriesRow, from: &SeriesRow, now: i64) -> SeriesRow {
    next.version = from.version + 1;
    next.updated_at = now;
    next
}

fn pick_deadline_from(now: i64) -> i64 {
    now + SERIES_PICK_SECONDS * MS_PER_SECOND
}

/// Records the next game from both picks and starts it (R331, R335).
fn begin(series: &mut SeriesRow) -> Result<(), SeriesRefusal> {
    let (Some(a_pick), Some(b_pick)) = (series.sides.0.pick, series.sides.1.pick) else {
        return refuse(
            SeriesRefusalReason::PicksMissing,
            "A game cannot start before both players have picked.",
        );
    };
    for seat in SEATS {
        let pick = side_of(series, seat).pick;
        if let Some(pick) = pick
            && won_slots(seat, &series.games).contains(&(pick as usize))
        {
            return refuse(
                SeriesRefusalReason::SlotWon,
                "That deck has already won a game in this series, so it is locked.",
            );
        }
    }
    let game_no = series.games.len() as i32 + FIRST_GAME;
    let match_id = series.next_match_id.clone();
    series.games.push(SeriesGame {
        game_no: i64::from(game_no),
        match_id,
        slots: (a_pick, b_pick),
        first: first_seat_of(game_no),
        winner: None,
        reason: None,
    });
    series.sides.0.pick = None;
    series.sides.1.pick = None;
    series.status = SeriesStatus::Playing;
    series.pick_deadline = None;
    Ok(())
}

/// Opens the next pick phase under a fresh match id (R263), clock from `now` (R333); lone unwon decks are
/// picked (R332), and when both are the game begins at once.
fn open_picks(series: &mut SeriesRow, match_id: &str, now: i64) -> Result<(), SeriesRefusal> {
    series.status = SeriesStatus::Picking;
    series.next_match_id = match_id.to_string();
    series.pick_deadline = Some(pick_deadline_from(now));
    for seat in SEATS {
        let pick = automatic_pick(series, seat);
        side_of_mut(series, seat).pick = pick.map(|slot| slot as i64);
    }
    if both_picked(series) {
        begin(series)?;
    }
    Ok(())
}

/// Ends the series; `winner` null is abandoned (R333, R263).
fn end(series: &mut SeriesRow, winner: Option<Winner>, reason: SeriesEnd, now: i64) {
    series.status = SeriesStatus::Over;
    series.winner = winner;
    series.end_reason = Some(reason);
    series.pick_deadline = None;
    series.ended_at = Some(now);
    series.sides.0.pick = None;
    series.sides.1.pick = None;
}

fn assert_picking(series: &SeriesRow, not_picking_message: &str) -> Result<(), SeriesRefusal> {
    if series.status == SeriesStatus::Over {
        return refuse(SeriesRefusalReason::Over, OVER_MESSAGE);
    }
    if series.status != SeriesStatus::Picking {
        return refuse(SeriesRefusalReason::NotPicking, not_picking_message);
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct NewSeriesSide {
    pub profile_id: String,
    pub trio: FrozenTrio,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct NewSeriesInput {
    pub series_id: String,
    pub first_match_id: String,
    /// Index 0 is series p1: R1989000's coin winner on the seed base, first in odd games (R335).
    pub sides: (NewSeriesSide, NewSeriesSide),
    pub seed_base: String,
    pub catalog_version: String,
    pub ranked: bool,
}

pub fn new_series(input: &NewSeriesInput, now: i64) -> SeriesRow {
    let side = |entry: &NewSeriesSide| SeriesSide {
        profile_id: entry.profile_id.clone(),
        trio: entry.trio.clone(),
        wins: 0,
        pick: None,
    };
    SeriesRow {
        id: input.series_id.clone(),
        sides: (side(&input.sides.0), side(&input.sides.1)),
        catalog_version: input.catalog_version.clone(),
        ranked: Some(input.ranked),
        seed_base: input.seed_base.clone(),
        status: SeriesStatus::Picking,
        games: Vec::new(),
        next_match_id: input.first_match_id.clone(),
        pick_deadline: Some(pick_deadline_from(now)),
        winner: None,
        end_reason: None,
        rating_before: None,
        rating_after: None,
        created_at: now,
        updated_at: now,
        ended_at: None,
        version: 1,
    }
}

/// R331: `seat` picks trio slot `slot`. A pick is final (`pick_sealed`, checked first; the server's
/// `api/series.rs` answers a repeat as a success); the other side learns only that it is in. Another
/// `game_no` is `stale_pick`. The pick completing both begins the game. Refused after the clock (R333), for
/// a slot the trio lacks and for a won deck (R330).
pub fn pick_deck(
    series: &SeriesRow,
    seat: SeriesSeat,
    slot: i32,
    now: i64,
    game_no: Option<i32>,
) -> Result<SeriesRow, SeriesRefusal> {
    assert_picking(
        series,
        "A game of this series is being played; pick your next deck when it ends.",
    )?;
    let picking_for = series.games.len() as i32 + FIRST_GAME;
    if let Some(game_no) = game_no
        && game_no != picking_for
    {
        return refuse(
            SeriesRefusalReason::StalePick,
            format!("That pick was for game {game_no}; this is game {picking_for}'s pick."),
        );
    }
    let side = side_of(series, seat);
    if side.pick.is_some() {
        return refuse(
            SeriesRefusalReason::PickSealed,
            "Your pick for this game is already in, and it is final.",
        );
    }
    if let Some(deadline) = series.pick_deadline
        && now >= deadline
    {
        return refuse(
            SeriesRefusalReason::PickClosed,
            "The pick clock has run out for this game.",
        );
    }
    if slot < 0 || slot as usize >= trio_decks(&side.trio).len() {
        return refuse(
            SeriesRefusalReason::SlotOutOfRange,
            "Pick one of the three decks in your trio.",
        );
    }
    let slot = slot as usize;
    if won_slots(seat, &series.games).contains(&slot) {
        return refuse(
            SeriesRefusalReason::SlotWon,
            "That deck has already won a game in this series, so it is locked; pick another.",
        );
    }

    let mut next = copy(series);
    side_of_mut(&mut next, seat).pick = Some(slot as i64);
    if both_picked(&next) {
        begin(&mut next)?;
    }
    Ok(stamp(next, series, now))
}

pub fn begin_game(series: &SeriesRow, now: i64) -> Result<SeriesRow, SeriesRefusal> {
    assert_picking(series, "This game has already begun.")?;
    let mut next = copy(series);
    begin(&mut next)?;
    Ok(stamp(next, series, now))
}

/// R330, R334: the game in play ended; `winner`'s deck is locked (`Draw` locks nothing). `SERIES_WINS_NEEDED`
/// wins takes the series (`decided`); after `SERIES_MAX_GAMES` games more wins takes it, equal is a draw
/// (`exhausted`). Else the next pick phase opens under `new_match_id` (R263, R332).
pub fn game_ended(
    series: &SeriesRow,
    winner: Winner,
    reason: GameOverReason,
    now: i64,
    new_match_id: &str,
) -> Result<SeriesRow, SeriesRefusal> {
    if series.status == SeriesStatus::Over {
        return refuse(SeriesRefusalReason::Over, OVER_MESSAGE);
    }
    if game_in_play(series).is_none() {
        return refuse(
            SeriesRefusalReason::NotPlaying,
            "No game of this series is being played.",
        );
    }

    let mut next = copy(series);
    let Some(game) = next.games.last_mut() else {
        return refuse(
            SeriesRefusalReason::NotPlaying,
            "No game of this series is being played.",
        );
    };
    game.winner = Some(winner);
    game.reason = Some(reason);
    if let Some(player) = winner.player() {
        let seat = if player == PlayerId::P1 {
            SeriesSeat::P1
        } else {
            SeriesSeat::P2
        };
        side_of_mut(&mut next, seat).wins += 1;
    }

    let wins_needed = SERIES_WINS_NEEDED as i64;
    let p1_wins = next.sides.0.wins;
    let p2_wins = next.sides.1.wins;
    if p1_wins >= wins_needed || p2_wins >= wins_needed {
        let taker = if p1_wins >= wins_needed {
            Winner::P1
        } else {
            Winner::P2
        };
        end(&mut next, Some(taker), SeriesEnd::Decided, now);
    } else if next.games.len() >= SERIES_MAX_GAMES as usize {
        let taker = if p1_wins > p2_wins {
            Winner::P1
        } else if p2_wins > p1_wins {
            Winner::P2
        } else {
            Winner::Draw
        };
        end(&mut next, Some(taker), SeriesEnd::Exhausted, now);
    } else {
        open_picks(&mut next, new_match_id, now)?;
    }
    Ok(stamp(next, series, now))
}

/// R333: the pick clock ran out. A non-picker gets their first unwon deck and the game begins; if neither
/// has picked, the series is abandoned, unrated. Refused before the deadline, so a stale sweep cannot close
/// a later pick phase.
pub fn timeout_picks(series: &SeriesRow, now: i64) -> Result<SeriesRow, SeriesRefusal> {
    assert_picking(series, "A game of this series is being played.")?;
    match series.pick_deadline {
        Some(deadline) if now >= deadline => {}
        _ => return refuse(SeriesRefusalReason::PickOpen, "The pick clock is still running."),
    }

    let mut next = copy(series);
    if next.sides.0.pick.is_none() && next.sides.1.pick.is_none() {
        end(&mut next, None, SeriesEnd::Abandoned, now);
        return Ok(stamp(next, series, now));
    }
    for seat in SEATS {
        if side_of(&next, seat).pick.is_some() {
            continue;
        }
        let Some(slot) = first_unwon(&next, seat, &next.games) else {
            return refuse(
                SeriesRefusalReason::PicksMissing,
                "Every deck of this trio has already won.",
            );
        };
        side_of_mut(&mut next, seat).pick = Some(slot as i64);
    }
    begin(&mut next)?;
    Ok(stamp(next, series, now))
}

/// R263: a game whose picks are in but whose match could not start for `SERIES_START_GIVE_UP_SECONDS` ends
/// the series abandoned, unrated (R262), and is taken off the record. The sweeper decides when.
pub fn abandon_unstarted(series: &SeriesRow, now: i64) -> Result<SeriesRow, SeriesRefusal> {
    if series.status == SeriesStatus::Over {
        return refuse(SeriesRefusalReason::Over, OVER_MESSAGE);
    }
    if series.status != SeriesStatus::Playing {
        return refuse(
            SeriesRefusalReason::NotPlaying,
            "No game of this series is waiting to start.",
        );
    }
    let waiting = match series.games.last() {
        Some(current) => current.match_id == series.next_match_id && current.winner.is_none(),
        None => false,
    };
    if !waiting {
        return refuse(
            SeriesRefusalReason::NotPlaying,
            "No game of this series is waiting to start.",
        );
    }
    let mut next = copy(series);
    next.games.pop();
    end(&mut next, None, SeriesEnd::Abandoned, now);
    Ok(stamp(next, series, now))
}

/// R334: `seat` leaves between games and the other side wins (`forfeit`); during a game one concedes it.
pub fn forfeit_series(series: &SeriesRow, seat: SeriesSeat, now: i64) -> Result<SeriesRow, SeriesRefusal> {
    assert_picking(
        series,
        "A game is being played: concede the game instead. You can forfeit the series between games.",
    )?;
    let mut next = copy(series);
    end(
        &mut next,
        Some(winner_of_seat(other_seat(seat))),
        SeriesEnd::Forfeit,
        now,
    );
    Ok(stamp(next, series, now))
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RatingMove {
    pub before: (f64, f64),
    pub after: (f64, f64),
}

/// R262: records the one rating move on a just-ended row (the server's `api/series.rs` rates it, R603), on
/// the ending's write: version untouched. Abandoned or unranked: null.
pub fn rate_series(series: &SeriesRow, rating_move: Option<RatingMove>) -> SeriesRow {
    let mut next = copy(series);
    let rating_move = match rating_move {
        Some(rating_move) if series_score(series).is_some() => rating_move,
        _ => {
            next.rating_before = None;
            next.rating_after = None;
            return next;
        }
    };
    next.rating_before = Some((rating_move.before.0, rating_move.before.1));
    next.rating_after = Some((rating_move.after.0, rating_move.after.1));
    next
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameSeats {
    pub seats: (MatchSeat, MatchSeat),
    pub seed: String,
}

/// R335: seats and seed of the game in play: the match's `p1` goes first (series `p1` in odd games), each
/// with their picked slot; the seed is `{seed_base}:{game_no}`.
pub fn game_seats(series: &SeriesRow) -> Result<GameSeats, SeriesRefusal> {
    let Some(game) = game_in_play(series) else {
        return refuse(
            SeriesRefusalReason::NotPlaying,
            "No game of this series is being played.",
        );
    };
    let first_index = seat_index(game.first);
    let second_index = seat_index(other_seat(game.first));
    let seat_for = |index: usize, player: PlayerId| -> MatchSeat {
        let side = side_at(series, index);
        let slot = slot_at(game, index);
        let Some(deck) = trio_deck(&side.trio, slot) else {
            panic!("series {}: slot {} is not a deck", series.id, slot);
        };
        // R642: a Conquest game plays the picked deck's portrait, frozen into the trio with it, and
        // R1834002 its slots.
        MatchSeat {
            profile_id: side.profile_id.clone(),
            player,
            deck: deck.cards.clone(),
            portrait: deck.portrait.clone().flatten(),
            deck_slots: deck.slots.clone(),
        }
    };
    Ok(GameSeats {
        seats: (
            seat_for(first_index, PlayerId::P1),
            seat_for(second_index, PlayerId::P2),
        ),
        seed: format!("{}:{}", series.seed_base, game.game_no),
    })
}

/// R331: whether `slot` is the pick `seat` already made (for `game_no`, else the current game): what a
/// retried pick finds; the server's `api/series.rs` answers it as the success it was.
pub fn already_picked(series: &SeriesRow, seat: SeriesSeat, slot: i32, game_no: Option<i32>) -> bool {
    let wanted = if slot < 0 { None } else { Some(slot as usize) };
    if let Some(game_no) = game_no {
        if let Some(begun) = series
            .games
            .iter()
            .find(|game| game.game_no == i64::from(game_no))
        {
            return wanted == Some(slot_at(begun, seat_index(seat)));
        }
        return series.status == SeriesStatus::Picking
            && game_no == series.games.len() as i32 + FIRST_GAME
            && wanted.is_some()
            && side_of(series, seat).pick.map(|pick| pick as usize) == wanted;
    }
    if series.status == SeriesStatus::Picking {
        return wanted.is_some() && side_of(series, seat).pick.map(|pick| pick as usize) == wanted;
    }
    match game_in_play(series) {
        Some(game) => wanted == Some(slot_at(game, seat_index(seat))),
        None => false,
    }
}

/// What one player may see (R336): their own trio; of the opponent's only which slots have won and whether
/// a pick is in, never its slot before both pick, a deck name or a card. Null for non-players.
pub fn project_series(series: &SeriesRow, viewer_profile_id: &str, now: i64) -> Option<SeriesView> {
    project_series_when(series, viewer_profile_id, now, true)
}

/// `project_series` with R5417000's gate: a `playing` series names its game only to a viewer who can open it
/// (`joinable`); until then `currentMatchId` is null.
pub fn project_series_when(
    series: &SeriesRow,
    viewer_profile_id: &str,
    now: i64,
    joinable: bool,
) -> Option<SeriesView> {
    let seat = seat_of(series, viewer_profile_id)?;
    let mine = seat_index(seat);
    let theirs = seat_index(other_seat(seat));
    let you = side_at(series, mine);
    let opponent = side_at(series, theirs);
    let my_won = won_slots(seat, &series.games);
    let their_won = won_slots(other_seat(seat), &series.games);
    let picking = series.status == SeriesStatus::Picking;

    let outcome_of = |winner: Winner| -> GameOutcome {
        if winner == Winner::Draw {
            GameOutcome::Draw
        } else if winner == winner_of_seat(seat) {
            GameOutcome::Win
        } else {
            GameOutcome::Loss
        }
    };

    let game_no = if picking {
        series.games.len() as i32 + FIRST_GAME
    } else {
        (series.games.len() as i32).max(FIRST_GAME)
    };
    let ranked = series.ranked.unwrap_or(false);

    Some(SeriesView {
        id: series.id.clone(),
        status: series.status,
        game_no,
        wins_needed: SERIES_WINS_NEEDED,
        max_games: SERIES_MAX_GAMES,
        pick_deadline: if picking { series.pick_deadline } else { None },
        now,
        current_match_id: if series.status == SeriesStatus::Playing && joinable {
            Some(series.next_match_id.clone())
        } else {
            None
        },
        ranked,
        you: SeriesViewYou {
            seat,
            wins: you.wins as i32,
            trio_name: you.trio.name.clone(),
            decks: trio_decks(&you.trio)
                .iter()
                .enumerate()
                .map(|(slot, deck)| SeriesViewDeck {
                    slot,
                    name: deck.name.clone(),
                    cards: deck.cards.clone(),
                    won: my_won.contains(&slot),
                    games: series
                        .games
                        .iter()
                        .filter(|game| slot_at(game, mine) == slot)
                        .count(),
                })
                .collect(),
            pick: if picking {
                you.pick.map(|pick| pick as usize)
            } else {
                None
            },
            auto_pick: picking
                && you.pick.is_some()
                && automatic_pick(series, seat) == you.pick.map(|pick| pick as usize),
        },
        opponent: SeriesViewOpponent {
            wins: opponent.wins as i32,
            decks: trio_decks(&opponent.trio)
                .iter()
                .enumerate()
                .map(|(slot, _deck)| SeriesViewOpponentDeck {
                    slot,
                    won: their_won.contains(&slot),
                })
                .collect(),
            picked: picking && opponent.pick.is_some(),
        },
        games: series
            .games
            .iter()
            .map(|game| SeriesViewGame {
                game_no: game.game_no as i32,
                match_id: game.match_id.clone(),
                your_slot: slot_at(game, mine),
                opponent_slot: slot_at(game, theirs),
                you_went_first: game.first == seat,
                result: game.winner.map(outcome_of),
                reason: game.reason,
            })
            .collect(),
        result: match (series.status, series.end_reason) {
            (SeriesStatus::Over, Some(end_reason)) => Some(SeriesViewResult {
                outcome: if end_reason == SeriesEnd::Abandoned {
                    SeriesOutcome::Abandoned
                } else {
                    match series.winner {
                        None => SeriesOutcome::Abandoned,
                        Some(winner) => match outcome_of(winner) {
                            GameOutcome::Win => SeriesOutcome::Win,
                            GameOutcome::Loss => SeriesOutcome::Loss,
                            GameOutcome::Draw => SeriesOutcome::Draw,
                        },
                    }
                },
                end_reason,
                ranked: ranked && series.rating_after.is_some(),
            }),
            _ => None,
        },
    })
}

/// One call as a host makes it through `jackioh-wasm-core`'s `series` body, as one JSON object:
/// `{ "call": "pickDeck", "series": …, "seat": "p1", … }`. The host holds the [`SeriesRow`], hands it back
/// each call (README.md, the host contract) and passes `now` (epoch ms).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "call", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SeriesCall {
    NewSeries {
        input: NewSeriesInput,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
    },
    PickDeck {
        series: SeriesRow,
        seat: SeriesSeat,
        slot: i32,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        game_no: Option<i32>,
    },
    BeginGame {
        series: SeriesRow,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
    },
    GameEnded {
        series: SeriesRow,
        winner: Winner,
        reason: GameOverReason,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
        new_match_id: String,
    },
    TimeoutPicks {
        series: SeriesRow,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
    },
    AbandonUnstarted {
        series: SeriesRow,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
    },
    ForfeitSeries {
        series: SeriesRow,
        seat: SeriesSeat,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
    },
    RateSeries {
        series: SeriesRow,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        rating_move: Option<RatingMove>,
    },
    /// [`game_seats`].
    GameSeats { series: SeriesRow },
    AlreadyPicked {
        series: SeriesRow,
        seat: SeriesSeat,
        slot: i32,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        game_no: Option<i32>,
    },
    ProjectSeries {
        series: SeriesRow,
        viewer_profile_id: String,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        now: i64,
    },
    /// [`series_score`].
    SeriesScore { series: SeriesRow },
}

/// A [`SeriesCall`]'s answer, one JSON object with one key: a `row` to write back (R263), the `refused`
/// sentence, or a read.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum SeriesAnswer {
    Row(Box<SeriesRow>),
    Refused(SeriesRefusal),
    Seats(GameSeats),
    Picked(bool),
    /// `projectSeries`: null for non-players.
    View(Option<SeriesView>),
    /// `seriesScore`: null while not over or abandoned.
    Score(Option<f64>),
}

fn transition(result: Result<SeriesRow, SeriesRefusal>) -> SeriesAnswer {
    match result {
        Ok(row) => SeriesAnswer::Row(Box::new(row)),
        Err(refusal) => SeriesAnswer::Refused(refusal),
    }
}

/// Makes `call`: the function it names, over its arguments, answered as data. Nothing is read but the
/// call, and nothing is kept: the next call carries the row this one answered.
pub fn apply(call: &SeriesCall) -> SeriesAnswer {
    match call {
        SeriesCall::NewSeries { input, now } => SeriesAnswer::Row(Box::new(new_series(input, *now))),
        SeriesCall::PickDeck {
            series,
            seat,
            slot,
            now,
            game_no,
        } => transition(pick_deck(series, *seat, *slot, *now, *game_no)),
        SeriesCall::BeginGame { series, now } => transition(begin_game(series, *now)),
        SeriesCall::GameEnded {
            series,
            winner,
            reason,
            now,
            new_match_id,
        } => transition(game_ended(series, *winner, *reason, *now, new_match_id)),
        SeriesCall::TimeoutPicks { series, now } => transition(timeout_picks(series, *now)),
        SeriesCall::AbandonUnstarted { series, now } => transition(abandon_unstarted(series, *now)),
        SeriesCall::ForfeitSeries { series, seat, now } => transition(forfeit_series(series, *seat, *now)),
        SeriesCall::RateSeries { series, rating_move } => {
            SeriesAnswer::Row(Box::new(rate_series(series, *rating_move)))
        }
        SeriesCall::GameSeats { series } => match game_seats(series) {
            Ok(seats) => SeriesAnswer::Seats(seats),
            Err(refusal) => SeriesAnswer::Refused(refusal),
        },
        SeriesCall::AlreadyPicked {
            series,
            seat,
            slot,
            game_no,
        } => SeriesAnswer::Picked(already_picked(series, *seat, *slot, *game_no)),
        SeriesCall::ProjectSeries {
            series,
            viewer_profile_id,
            now,
        } => SeriesAnswer::View(project_series(series, viewer_profile_id, *now)),
        SeriesCall::SeriesScore { series } => SeriesAnswer::Score(series_score(series)),
    }
}
