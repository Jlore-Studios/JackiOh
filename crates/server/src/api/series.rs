//! Conquest series management (SPEC §9.5, R330–R338, R262–R264).
//!
//! Compare-and-set transitions over `SeriesRow` (R263, R331). A ranked series rates once, as one game, on
//! completion (R262, R604, R603). Games start via `app.matches` once both picks land (R331, R263); the
//! sweeper starts the rest after `SERIES_START_GRACE_SECONDS`. Ladder bot sides pick via sweeper delays
//! (R641000) and rate as bots (R610). Surface: docs/v0.3.0/SURFACE.md §11.2.

use std::sync::Arc;
use std::time::Duration;

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use jackioh_engine::{PLAYER_IDS, Winner};

use crate::actor::contracts::{TerminalOutcome, one_tx};
use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, ok, whole_number};
use crate::api::queue::forget_e2e_holds;
use crate::api::ranked::{
    RankedGameInput, RankedPlan, RankedSideInput, RankedToken, commit_ranked_game, plan_ranked_game,
};
use crate::app::{App, now_ms};
use crate::config::{
    MS_PER_SECOND, SERIES_START_GIVE_UP_SECONDS, SERIES_START_GRACE_SECONDS, SERIES_SWEEP_INTERVAL_SECONDS,
    SERIES_WRITE_ATTEMPTS,
};
use crate::db::store::{
    MatchSeat, ProfileKind, RatedGameKind, RatedReason, SeriesRow, SeriesSeat, SeriesStatus, StartMatchInput,
    StoreError, Tx,
};
use crate::loops::FailingStreak;
use crate::ranked::ladder::Ladder;
use crate::seats::Seat;
use jackioh_shared::bots::pick::{bot_pick, pick_is_due};
use jackioh_shared::series::{
    RatingMove, SeriesRefusal, SeriesRefusalReason, abandon_unstarted, already_picked, forfeit_series,
    game_ended, game_seats, new_series, pick_deck, project_series_when, rate_series, seat_of, series_score,
    timeout_picks,
};

pub use jackioh_shared::series::NewSeriesInput;

pub enum SeriesError {
    Refusal(SeriesRefusal),
    Api(ApiError),
    Store(StoreError),
    Other(String),
}

impl std::fmt::Display for SeriesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SeriesError::Refusal(refusal) => f.write_str(&refusal.message),
            SeriesError::Api(error) => f.write_str(&error.message),
            SeriesError::Store(error) => write!(f, "{error}"),
            SeriesError::Other(message) => f.write_str(message),
        }
    }
}

impl std::fmt::Debug for SeriesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

impl From<SeriesRefusal> for SeriesError {
    fn from(refusal: SeriesRefusal) -> SeriesError {
        SeriesError::Refusal(refusal)
    }
}

impl From<ApiError> for SeriesError {
    fn from(error: ApiError) -> SeriesError {
        SeriesError::Api(error)
    }
}

impl From<StoreError> for SeriesError {
    fn from(error: StoreError) -> SeriesError {
        SeriesError::Store(error)
    }
}

fn other(error: impl std::fmt::Display) -> SeriesError {
    SeriesError::Other(error.to_string())
}

fn to_api(error: SeriesError) -> ApiError {
    match error {
        SeriesError::Api(error) => error,
        SeriesError::Refusal(refusal) => refusal_to_api(&refusal),
        other => {
            tracing::warn!(event = "handler.threw", message = %other);
            ApiError::new(ApiErrorCode::Internal, "something went wrong")
        }
    }
}

/// Makes the series in game 1's pick phase (R331, R333, R263) in the caller's transaction `t`. Pairing
/// (`queue.rs`) and a Conquest room's join (`actor/rooms.rs`) call it with the match id they reserved
/// (game 1's). No match starts and no flag is set: `assertNotInSeries` keeps its players out of the queue.
pub async fn start_series(
    _app: &App,
    input: NewSeriesInput,
    t: &mut Tx<'_>,
) -> Result<SeriesRow, StoreError> {
    let now = now_ms();
    let series = new_series(&input, now);
    t.series_create(&series).await?;
    // §9.5: a player in a series is in no queue. A series can end with no game played (R333, R334), so
    // no result would cancel a ticket joined meanwhile. So it goes now.
    let stale = t
        .tickets_open_for_many(&[&series.sides.0.profile_id, &series.sides.1.profile_id])
        .await?;
    let mut cancelled: Vec<String> = Vec::new();
    for stale in stale.into_iter().flatten() {
        if cancelled.contains(&stale.id) {
            continue;
        }
        t.tickets_cancel(&stale.id, now).await?;
        forget_e2e_holds(&stale.id);
        cancelled.push(stale.id);
    }
    tracing::info!(
        event = "series.started",
        seriesId = %series.id,
        players = ?[&series.sides.0.profile_id, &series.sides.1.profile_id],
        matchId = %series.next_match_id,
        pickDeadline = ?series.pick_deadline,
    );
    Ok(series)
}

pub async fn ensure_series_game(app: &Arc<App>, series: &SeriesRow) -> Result<(), SeriesError> {
    start_series_game(app, series).await.map(|_| ())
}

/// Starts the game `series.next_match_id` names when the series is `playing` and that match neither runs
/// nor is stored (R263), answering whether this call started it. Safe from several places at once (the
/// pick, the result whose automatic picks began the game (R332), the sweeper): a start that loses finds
/// the winner's row and stops.
///
/// R5417000: the start runs on its own task (`app::spawn_start`, R5296000's) that this call awaits, so a
/// cut-off pick still ends with the game started and both seats flagged, or undone for the sweeper to
/// retry, and the shutdown drain waits for it. The sockets of earlier games are told its id once it can
/// be opened.
async fn start_series_game(app: &Arc<App>, series: &SeriesRow) -> Result<bool, SeriesError> {
    if !matches!(series.status, SeriesStatus::Playing) {
        return Ok(false);
    }
    let (task_app, task_series) = (Arc::clone(app), series.clone());
    crate::app::spawn_start(app, async move {
        let started = Box::pin(run_series_game(&task_app, &task_series)).await;
        if matches!(started, Ok(true)) {
            tell_series(&task_app, &task_series).await;
        }
        started
    })
    .await
    .map_err(|error| other(format!("the game's start stopped: {error}")))?
}

/// R5417000: the win-rate snapshot (R5351000) is taken before any seat is reserved, so a server still
/// loading statistics holds no seat and names no game.
async fn run_series_game(app: &Arc<App>, series: &SeriesRow) -> Result<bool, SeriesError> {
    if !matches!(series.status, SeriesStatus::Playing) {
        return Ok(false);
    }
    let match_id = series.next_match_id.clone();
    if app.matches.has(&match_id) {
        return Ok(false);
    }
    let win_rates = crate::api::stats::match_win_rates(app).await;

    let seated = game_seats(series)?;
    let (seats, seed) = (seated.seats, seated.seed);
    // R1523000: both sides move to this game, or neither; a side seated elsewhere keeps that seat. A
    // start in flight holds it pending, so this one stops.
    let Ok(lease) = app.seats.reserve(
        &[&seats.0.profile_id, &seats.1.profile_id],
        Seat::Series {
            id: series.id.clone(),
            game: Some(match_id.clone()),
        },
    ) else {
        tracing::info!(
            event = "series.seat_taken",
            seriesId = %series.id,
            matchId = %match_id,
        );
        return Ok(false);
    };
    let existing = one_tx!(app.db, |t| t.matches_get(&match_id).await?)?;
    if let Some(existing) = existing {
        if matches!(existing.status, crate::db::store::MatchStatus::Live) {
            // Started, but the process stopped before the flags were written: only the flags need
            // healing. Reports not started; a later transition retries a seat taken meanwhile (R890000).
            if mark_in_match(app, &seats, &match_id).await? {
                lease.commit();
            } else {
                tracing::info!(
                    event = "series.seat_taken",
                    seriesId = %series.id,
                    matchId = %match_id,
                );
            }
            return Ok(false);
        }
        // The match ended but the series names it as in play: a result never written (`results.rs`
        // advances the series in the result's transaction). Re-read first: our row may be older.
        let fresh = one_tx!(app.db, |t| t.series_get(&series.id).await?)?;
        if let Some(fresh) = fresh
            && matches!(fresh.status, SeriesStatus::Playing)
            && fresh.next_match_id == match_id
        {
            tracing::error!(event = "series.game_unrecorded", seriesId = %series.id, matchId = %match_id);
        }
        return Ok(false);
    }

    // R7862009: a side a token drives is an automated seat in every game.
    let bound = one_tx!(app.db, |t| t.bot_people_seats_of_series(&series.id).await?)?;
    let driven = |profile_id: &str| bound.iter().any(|row| row.profile_id == profile_id);
    let automated = (driven(&seats.0.profile_id), driven(&seats.1.profile_id));
    let started = app
        .matches
        .start(
            app,
            StartMatchInput {
                match_id: match_id.clone(),
                seed: seed.clone(),
                catalog_version: series.catalog_version.clone(),
                ranked: series.ranked.unwrap_or(false),
                seats: seats.clone(),
                mode: None,
                stake: None,
                win_rates: Some(win_rates),
                // R6370000: a Conquest game plays the decks the trio brings.
                format: None,
                automated,
                jlards_complexity: None,
            },
        )
        .await;
    if let Err(error) = started {
        // Another start (a request, the sweeper, a second process) wrote the row first; it sets the flags.
        if one_tx!(app.db, |t| t.matches_get(&match_id).await?)?.is_some() {
            return Ok(false);
        }
        return Err(SeriesError::Api(error));
    }

    // After the start: from game 2 on, only the start writes the match row the in-match flags point at.
    let marked = mark_in_match(app, &seats, &match_id).await;
    if !matches!(marked, Ok(true)) {
        // Anything but both seats flagged undoes this game: a live match nobody is flagged into would
        // block later starts (`app.matches.has`). Erasing it with no result (R679) releases any flag
        // written, and the next transition or sweeper (R263) retries. A compare-and-set refusal is drift
        // (R1523000).
        if matches!(marked, Ok(false)) {
            tracing::error!(event = "seats.drift", source = "compare-and-set", matchId = %match_id);
            tracing::info!(
                event = "series.seat_taken",
                seriesId = %series.id,
                matchId = %match_id,
            );
        }
        app.matches.stop(&match_id).await;
        one_tx!(app.db, |t| t.matches_forget_voided(&match_id).await?)?;
        return marked.map(|_| false);
    }
    lease.commit();
    tracing::info!(
        event = "series.game_started",
        seriesId = %series.id,
        matchId = %match_id,
        gameNo = series.games.len(),
        seed = %seed,
    );
    Ok(true)
}

/// §9.5's in-match state for both players of a series game, in one transaction. Each seat is claimed
/// compare-and-set (R890000): `false` when another match holds it, writing nothing; a flag already equal
/// to `match_id` is success (idempotent retry). Fenced first (R1523000): a newer epoch writes nothing.
async fn mark_in_match(
    app: &App,
    seats: &(MatchSeat, MatchSeat),
    match_id: &str,
) -> Result<bool, SeriesError> {
    let ids = vec![seats.0.profile_id.clone(), seats.1.profile_id.clone()];
    Ok(one_tx!(app.db, |t| {
        t.seats_fence(app.seats.epoch()).await?;
        let profiles = t.profiles_get_many(&ids).await?;
        let mut seated = true;
        for profile in &profiles {
            if profile.in_match_id.as_deref() == Some(match_id) {
                continue;
            }
            if !t.profiles_set_in_match(&profile.id, Some(match_id)).await? {
                seated = false;
                break;
            }
        }
        seated
    })?)
}

/// After a commit that may have left the series `playing`, start its game. A failure is logged and left
/// to the sweeper (R263); the committed write is not reported failed.
pub async fn resume_series(app: &Arc<App>, series: Option<&SeriesRow>) {
    let Some(series) = series else { return };
    if !matches!(series.status, SeriesStatus::Playing) {
        return;
    }
    if let Err(error) = start_series_game(app, series).await {
        tracing::warn!(
            event = "series.start_failed",
            seriesId = %series.id,
            matchId = %series.next_match_id,
            message = %error,
        );
    }
}

/// R5417000: the players whose in-match flag already names the series' game, as the socket checks. Empty
/// for a series not `playing` or a failed read.
pub(crate) async fn joinable(app: &App, series: &SeriesRow) -> Vec<String> {
    if !matches!(series.status, SeriesStatus::Playing) {
        return Vec::new();
    }
    let ids = vec![
        series.sides.0.profile_id.clone(),
        series.sides.1.profile_id.clone(),
    ];
    match one_tx!(app.db, |t| t.profiles_get_many(&ids).await?) {
        Ok(profiles) => profiles
            .into_iter()
            .filter(|profile| profile.in_match_id.as_deref() == Some(series.next_match_id.as_str()))
            .map(|profile| profile.id)
            .collect(),
        Err(error) => {
            tracing::warn!(event = "series.joinable_failed", seriesId = %series.id, message = %error);
            Vec::new()
        }
    }
}

/// R3213000: the series moved on: each game's live actor tells each open seat its view. R5417000: the
/// game it names only to a seat that can open it.
pub(crate) async fn tell_series(app: &App, series: &SeriesRow) {
    let open = joinable(app, series).await;
    for game in &series.games {
        if let Some(actor) = app.matches.get(&game.match_id) {
            actor.push_series(series, &PLAYER_IDS, &open);
        }
    }
}

/// R262, R604: plans a ranked series' one rating move as a game between its two sides, `None` when it
/// moves no rating. A ladder bot side is rated as the bot (R610, R641000), as `results.rs` rates a bot's
/// match.
async fn plan_series_rating(
    t: &mut Tx<'_>,
    app: &App,
    series: &SeriesRow,
) -> Result<Option<RankedPlan>, SeriesError> {
    let score = series_score(series);
    let (Some(score), Some(end_reason), true) = (score, series.end_reason, series.ranked.unwrap_or(false))
    else {
        return Ok(None);
    };
    let (p1, p2) = &series.sides;
    let bots: Vec<String> = t
        .profiles_get_many(&[p1.profile_id.clone(), p2.profile_id.clone()])
        .await?
        .into_iter()
        .filter(|profile| profile.kind == ProfileKind::Bot)
        .map(|profile| profile.id)
        .collect();
    // R7862004: a side a token drove is rated as the token, on its own ladder rows.
    let tokens: Vec<RankedToken> = t
        .bot_people_seats_of_series(&series.id)
        .await?
        .into_iter()
        .filter(|row| row.kind == crate::bot_api::people_store::PeopleSeatKind::Ranked)
        .map(|row| RankedToken {
            token_id: row.token_id,
            owner_id: row.profile_id,
        })
        .collect();
    let side_of = |profile_id: &str| {
        if let Some(token) = tokens.iter().find(|token| token.owner_id == profile_id) {
            RankedSideInput::Player {
                profile_id: token.token_id.clone(),
            }
        } else if bots.iter().any(|bot| bot == profile_id) {
            RankedSideInput::Bot {
                bot_id: profile_id.to_string(),
            }
        } else {
            RankedSideInput::Player {
                profile_id: profile_id.to_string(),
            }
        }
    };
    let input = RankedGameInput {
        id: series.id.clone(),
        kind: RatedGameKind::Series,
        catalog_version: series.catalog_version.clone(),
        sides: (side_of(&p1.profile_id), side_of(&p2.profile_id)),
        winner_side: if score == 0.5 {
            None
        } else if score == 1.0 {
            Some(0)
        } else {
            Some(1)
        },
        reason: RatedReason::Series(end_reason),
        at: series.ended_at.unwrap_or_else(now_ms),
        stake: None,
        // R2778000: a Conquest series moves the Constructed ladder.
        ladder: Ladder::Constructed,
        tokens,
    };
    plan_ranked_game(t, app, &input).await.map(Some).map_err(other)
}

/// Writes `next` over `before` in the caller's transaction, with what an ending owes: R262's rating move
/// and, for a series ending before game 1 was played, the reserved match id released (R263). `None` when
/// the compare-and-set lost, nothing written, so the caller may re-read and retry.
async fn commit_series(
    t: &mut Tx<'_>,
    app: &App,
    before: &SeriesRow,
    next: SeriesRow,
) -> Result<Option<SeriesRow>, SeriesError> {
    let ends = matches!(next.status, SeriesStatus::Over) && !matches!(before.status, SeriesStatus::Over);
    // Planned before the compare-and-set, written only after it wins: a lost write must leave no rating.
    let plan = if ends {
        plan_series_rating(t, app, &next).await?
    } else {
        None
    };
    let row = if ends {
        rate_series(
            &next,
            plan.as_ref().map(|plan| RatingMove {
                before: (plan.row.sides.0.before.rating, plan.row.sides.1.before.rating),
                after: (plan.row.sides.0.after.rating, plan.row.sides.1.after.rating),
            }),
        )
    } else {
        next
    };

    if !t.series_update(&row).await? {
        return Ok(None);
    }
    if !ends {
        return Ok(Some(row));
    }

    if let Some(plan) = &plan {
        commit_ranked_game(t, plan, row.ended_at.unwrap_or_else(now_ms))
            .await
            .map_err(other)?;
    }
    if row.games.is_empty() {
        t.matches_discard_open(&row.next_match_id).await?;
    }

    tracing::info!(
        event = "series.ended",
        seriesId = %row.id,
        winner = ?row.winner,
        endReason = ?row.end_reason,
        games = row.games.len(),
        ratingBefore = ?row.rating_before,
        ratingAfter = ?row.rating_after,
    );
    Ok(Some(row))
}

#[derive(Clone, Debug)]
pub struct Written {
    pub before: SeriesRow,
    pub after: SeriesRow,
}

/// One transition by compare-and-set (R263): read, apply `transition`, write, in one transaction; a lost
/// write is retried on a fresh read. A rules `SeriesRefusal` is answered as is. A series that just began
/// a game gets it started after the commit.
async fn write_transition(
    app: &Arc<App>,
    series_id: &str,
    transition: impl Fn(&SeriesRow) -> Result<SeriesRow, SeriesRefusal>,
) -> Result<Written, SeriesError> {
    let attempts = SERIES_WRITE_ATTEMPTS as i64;
    for _attempt in 1..=attempts {
        let mut t = app.db.begin(None).await?;
        let Some(before) = t.series_get(series_id).await? else {
            return Err(SeriesError::Api(series_not_found()));
        };
        let next = transition(&before)?;
        let after = commit_series(&mut t, app, &before, next).await?;
        t.commit().await?;
        let Some(after) = after else { continue };
        let written = Written { before, after };
        // R1523000: a series this write ended lets both sides go.
        crate::seats::free_series(app, &written.after);
        if !matches!(written.before.status, SeriesStatus::Playing) {
            resume_series(app, Some(&written.after)).await;
        }
        tell_series(app, &written.after).await;
        return Ok(written);
    }
    tracing::warn!(event = "series.write_contended", seriesId = %series_id, attempts = attempts);
    Err(SeriesError::Api(ApiError::new(
        ApiErrorCode::Conflict,
        "This series changed while your request was on its way. Try again.",
    )))
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeriesGameResult {
    pub match_id: String,
    /// The match's seats, `.0` being the match's p1, not necessarily series p1 (R335).
    pub seats: (MatchSeat, MatchSeat),
    pub outcome: TerminalOutcome,
    pub at: i64,
}

fn series_winner_of(series: &SeriesRow, result: &SeriesGameResult) -> Result<Winner, SeriesError> {
    let Some(player) = result.outcome.winner.player() else {
        return Ok(Winner::Draw);
    };
    let seat = [&result.seats.0, &result.seats.1]
        .into_iter()
        .find(|candidate| candidate.player == player);
    let winner: Option<SeriesSeat> = seat.and_then(|seat| seat_of(series, &seat.profile_id));
    match winner {
        Some(winner) => Ok(Winner::from(winner)),
        None => Err(SeriesError::Other(format!(
            "series {}: the winner of {} is not one of its players",
            series.id, result.match_id
        ))),
    }
}

/// R334, R263: records the game `result.match_id` and, when that ends the series, R262's rating move,
/// in `t`, the transaction `results.rs` writes the result in, so they commit together. The next game's
/// match id is minted here.
pub async fn advance_series_in_tx(
    t: &mut Tx<'_>,
    app: &App,
    series: &SeriesRow,
    result: &SeriesGameResult,
) -> Result<SeriesRow, SeriesError> {
    let mut current = series.clone();
    let mut attempt: i64 = 1;
    loop {
        let winner = series_winner_of(&current, result)?;
        let new_match_id = uuid::Uuid::new_v4().to_string();
        let next = game_ended(&current, winner, result.outcome.reason, result.at, &new_match_id)?;
        if let Some(written) = commit_series(t, app, &current, next).await? {
            return Ok(written);
        }

        let reread = t.series_get(&current.id).await?;
        match reread {
            Some(reread)
                if attempt < SERIES_WRITE_ATTEMPTS as i64
                    && matches!(reread.status, SeriesStatus::Playing)
                    && reread.next_match_id == result.match_id =>
            {
                current = reread;
            }
            _ => {
                return Err(SeriesError::Other(format!(
                    "series {}: the result of {} could not be recorded",
                    current.id, result.match_id
                )));
            }
        }
        attempt += 1;
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SeriesSweep {
    pub timed_out: Vec<String>,
    pub started: Vec<String>,
    pub abandoned: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bot_picked: Vec<String>,
}

async fn sweep_one(
    app: &Arc<App>,
    series: &SeriesRow,
    bots: &IndexSet<String>,
    now: i64,
    swept: &mut SeriesSweep,
) -> Result<(), SeriesError> {
    let grace_ms = SERIES_START_GRACE_SECONDS * MS_PER_SECOND;
    let give_up_ms = SERIES_START_GIVE_UP_SECONDS * MS_PER_SECOND;

    if matches!(series.status, SeriesStatus::Picking) {
        // R641000: a bot side picks once its delay has passed; a seated bot is played whatever
        // `LADDER_BOTS` says now.
        for seat in [SeriesSeat::P1, SeriesSeat::P2] {
            let side = if seat == SeriesSeat::P1 {
                &series.sides.0
            } else {
                &series.sides.1
            };
            if !bots.contains(&side.profile_id) || !pick_is_due(series, seat, now) {
                continue;
            }
            let Written { after, .. } =
                write_transition(app, &series.id, |row| bot_pick(row, seat, &app.catalog.defs, now)).await?;
            swept.bot_picked.push(series.id.clone());
            tracing::info!(
                event = "series.bot_picked",
                seriesId = %series.id,
                seat = %seat,
                status = ?after.status,
            );
            return Ok(());
        }
        match series.pick_deadline {
            Some(deadline) if now >= deadline => {}
            _ => return Ok(()),
        }
        let Written { after, .. } = write_transition(app, &series.id, |row| timeout_picks(row, now)).await?;
        swept.timed_out.push(series.id.clone());
        tracing::info!(
            event = "series.pick_timeout",
            seriesId = %series.id,
            outcome = if matches!(after.status, SeriesStatus::Over) { "abandoned" } else { "auto-picked" },
        );
        return Ok(());
    }
    if !matches!(series.status, SeriesStatus::Playing) {
        return Ok(());
    }
    if now - series.updated_at < grace_ms {
        return Ok(());
    }
    if app.matches.has(&series.next_match_id) {
        return Ok(());
    }
    // R263: a game with every chance to start and still no match row cannot start: the series is given up
    // rather than hold both players for ever. A live or finished match row means it started.
    if now - series.updated_at >= give_up_ms
        && one_tx!(app.db, |t| t.matches_get(&series.next_match_id).await?)?.is_none()
    {
        write_transition(app, &series.id, |row| abandon_unstarted(row, now)).await?;
        swept.abandoned.push(series.id.clone());
        tracing::error!(event = "series.game_unstartable", seriesId = %series.id, matchId = %series.next_match_id);
        return Ok(());
    }
    if start_series_game(app, series).await? {
        swept.started.push(series.id.clone());
        tracing::warn!(event = "series.game_recovered", seriesId = %series.id, matchId = %series.next_match_id);
    }
    Ok(())
}

/// One sweep over every unfinished series: a bot side whose pick is due picks (R641000); a pick phase
/// past its deadline is settled (R333); a `playing` series whose match is not running and whose row sat
/// unchanged for `SERIES_START_GRACE_SECONDS` gets it started (R263), the grace keeping the sweeper from
/// racing the starting request; one with no match row `SERIES_START_GIVE_UP_SECONDS` after its picks is
/// abandoned, unrated. A failing series does not stop the sweep.
pub async fn sweep_series(app: &Arc<App>) -> Result<SeriesSweep, StoreError> {
    let now = now_ms();
    let mut swept = SeriesSweep::default();

    let active = one_tx!(app.db, |t| t.series_active().await?)?;
    let picking: Vec<String> = active
        .iter()
        .filter(|series| matches!(series.status, SeriesStatus::Picking))
        .flat_map(|series| {
            [
                series.sides.0.profile_id.clone(),
                series.sides.1.profile_id.clone(),
            ]
        })
        .collect();
    let bots: IndexSet<String> = if picking.is_empty() {
        IndexSet::new()
    } else {
        one_tx!(app.db, |t| t.profiles_get_many(&picking).await?)?
            .into_iter()
            .filter(|profile| profile.kind == ProfileKind::Bot)
            .map(|profile| profile.id)
            .collect()
    };
    for series in &active {
        match sweep_one(app, series, &bots, now, &mut swept).await {
            Ok(()) => {}
            // Another writer moved the series first: nothing to do.
            Err(SeriesError::Refusal(_)) => {}
            Err(error) => {
                tracing::warn!(event = "series.sweep_failed", seriesId = %series.id, message = %error);
            }
        }
    }
    Ok(swept)
}

/// R263: the sweeper, every `SERIES_SWEEP_INTERVAL_SECONDS`, spawned at boot by `app.rs`.
pub async fn run_sweeper(app: Arc<App>) {
    let interval =
        Duration::from_millis(u64::try_from(SERIES_SWEEP_INTERVAL_SECONDS * MS_PER_SECOND).unwrap_or(0));
    let mut sweeping = FailingStreak::new("series.sweeper");
    loop {
        tokio::time::sleep(interval).await;
        if let Err(error) = sweeping.track(sweep_series(&app).await) {
            tracing::warn!(event = "series.sweeper_failed", message = %error);
        }
    }
}

/// One answer for a missing series and one the caller is not in, so an id reveals nothing.
fn series_not_found() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "This series couldn't be found.")
}

fn refusal_to_api(refusal: &SeriesRefusal) -> ApiError {
    if matches!(
        refusal.reason,
        SeriesRefusalReason::SlotOutOfRange | SeriesRefusalReason::SlotWon
    ) {
        return bad_request(&refusal.message);
    }
    ApiError::new(ApiErrorCode::Conflict, &refusal.message)
}

fn param<'a>(req: &'a Req, name: &str) -> &'a str {
    req.params.get(name).map(String::as_str).unwrap_or("")
}

async fn callers_series(req: &Req, app: &App) -> Result<(SeriesRow, SeriesSeat, String), ApiError> {
    let profile = caller_profile(req)?;
    let id = param(req, "id").to_string();
    let series = one_tx!(app.db, |t| t.series_get(&id).await?).map_err(|error| to_api(error.into()))?;
    let seated = series.and_then(|series| seat_of(&series, &profile.id).map(|seat| (series, seat)));
    match seated {
        Some((series, seat)) => Ok((series, seat, profile.id.clone())),
        None => Err(series_not_found()),
    }
}

fn body_field<'a>(body: &'a Value, key: &str) -> Option<&'a Value> {
    body.as_object()
        .and_then(|object: &Map<String, Value>| object.get(key))
}

fn slot_of(body: &Value) -> Result<i32, ApiError> {
    match body_field(body, "slot")
        .and_then(whole_number)
        .and_then(|slot| i32::try_from(slot).ok())
    {
        Some(slot) => Ok(slot),
        None => Err(bad_request("Pick one of the three decks in your trio.")),
    }
}

fn game_no_of(body: &Value) -> Result<Option<i32>, ApiError> {
    let value = match body_field(body, "gameNo") {
        None | Some(Value::Null) => return Ok(None),
        Some(value) => value,
    };
    match whole_number(value).and_then(|game_no| i32::try_from(game_no).ok()) {
        Some(game_no) if game_no >= 1 => Ok(Some(game_no)),
        _ => Err(bad_request(
            r#""gameNo" must be the number of the game the pick is for"#,
        )),
    }
}

async fn player_transition(
    app: &Arc<App>,
    series_id: &str,
    transition: impl Fn(&SeriesRow) -> Result<SeriesRow, SeriesRefusal>,
) -> Result<SeriesRow, ApiError> {
    match write_transition(app, series_id, transition).await {
        Ok(written) => Ok(written.after),
        Err(SeriesError::Refusal(refusal)) => Err(refusal_to_api(&refusal)),
        Err(error) => Err(to_api(error)),
    }
}

async fn view(app: &App, series: &SeriesRow, profile_id: &str) -> Value {
    let open = joinable(app, series).await.iter().any(|id| id == profile_id);
    serde_json::to_value(project_series_when(series, profile_id, now_ms(), open)).unwrap_or(Value::Null)
}

/// `GET /api/series/:id` (active, R336).
pub async fn get_series(app: &Arc<App>, req: Req) -> ApiResult {
    let (series, _seat, profile_id) = callers_series(&req, app).await?;
    Ok(ok(view(app, &series, &profile_id).await))
}

/// `POST /api/series/:id/pick` (active), R331: `{ slot, gameNo? }`. The pick is sealed, shown to the
/// other side only as "picked"; the one completing both starts the game, named in `currentMatchId`. The
/// same slot again gets the current view; a pick naming another game is never applied. 409 for a
/// different slot once a pick is in, another game's pick, a game in play or the pick clock run out
/// (R333); 400 for a slot out of range or whose deck has won (R330).
pub async fn pick(app: &Arc<App>, req: Req) -> ApiResult {
    let slot = slot_of(&req.body)?;
    let game_no = game_no_of(&req.body)?;
    let (series, seat, profile_id) = callers_series(&req, app).await?;
    let now = now_ms();
    match write_transition(app, &series.id, |row| pick_deck(row, seat, slot, now, game_no)).await {
        Ok(Written { after, .. }) => {
            tracing::info!(event = "series.picked", seriesId = %series.id, seat = %seat, status = ?after.status);
            Ok(ok(view(app, &after, &profile_id).await))
        }
        Err(SeriesError::Refusal(refusal)) => {
            if matches!(
                refusal.reason,
                SeriesRefusalReason::PickSealed
                    | SeriesRefusalReason::NotPicking
                    | SeriesRefusalReason::StalePick
            ) {
                let current = one_tx!(app.db, |t| t.series_get(&series.id).await?)
                    .map_err(|error| to_api(error.into()))?;
                if let Some(current) = current
                    && already_picked(&current, seat, slot, game_no)
                {
                    return Ok(ok(view(app, &current, &profile_id).await));
                }
            }
            Err(refusal_to_api(&refusal))
        }
        Err(error) => Err(to_api(error)),
    }
}

/// `POST /api/series/:id/forfeit` (active), R334: leave between games; the other side wins. 409 during
/// a game.
pub async fn forfeit(app: &Arc<App>, req: Req) -> ApiResult {
    let (series, seat, profile_id) = callers_series(&req, app).await?;
    let now = now_ms();
    let after = player_transition(app, &series.id, |row| forfeit_series(row, seat, now)).await?;
    Ok(ok(view(app, &after, &profile_id).await))
}

/// `GET /api/matches/:matchId/series` (active): the series a match was a game of, for the board's
/// banner: `null` when it is no series game or the caller is no player of it.
pub async fn match_series(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let match_id = param(&req, "matchId").to_string();
    let series =
        one_tx!(app.db, |t| t.series_with_game(&match_id).await?).map_err(|error| to_api(error.into()))?;
    let projected = match series {
        Some(series) => {
            let open = joinable(app, &series).await.contains(&profile.id);
            project_series_when(&series, &profile.id, now_ms(), open)
        }
        None => None,
    };
    Ok(ok(json!({ "series": projected })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SLOT_MESSAGE: &str = "Pick one of the three decks in your trio.";
    const GAME_NO_MESSAGE: &str = r#""gameNo" must be the number of the game the pick is for"#;

    #[test]
    fn slot_of_pins_safe_integer_boundary() {
        for slot in [0, 1, 2, 3] {
            assert_eq!(slot_of(&json!({ "slot": slot })).expect("slot parses"), slot);
        }
        // 2^53 − 1 passes the shared helper but cannot narrow to `i32`: the
        // unchanged slot 400, same as the saturating cast's `pick_deck` refusal.
        for refused in [
            json!({}),
            json!({ "slot": null }),
            json!({ "slot": "0" }),
            json!({ "slot": -1 }),
            json!({ "slot": 0.5 }),
            json!({ "slot": 9_007_199_254_740_991_u64 }),
            json!({ "slot": 9_007_199_254_740_992_u64 }),
            json!({ "slot": 1e30 }),
        ] {
            let error = slot_of(&refused).expect_err("slot parses: {refused}");
            assert_eq!(error.code, ApiErrorCode::BadRequest, "{refused}");
            assert_eq!(error.message, SLOT_MESSAGE, "{refused}");
        }
    }

    #[test]
    fn game_no_of_pins_safe_integer_boundary() {
        assert_eq!(game_no_of(&json!({})).expect("missing gameNo"), None);
        assert_eq!(game_no_of(&json!({ "gameNo": null })).expect("null gameNo"), None);
        for game_no in [1, 2, 1_000_000, i32::MAX] {
            assert_eq!(
                game_no_of(&json!({ "gameNo": game_no })).expect("gameNo parses"),
                Some(game_no)
            );
        }
        // Above 2^53 − 1 (or above `i32::MAX`) the parser answers the
        // malformed-number 400 instead of saturating into a stale-pick 409.
        for refused in [
            json!({ "gameNo": 0 }),
            json!({ "gameNo": -1 }),
            json!({ "gameNo": 1.5 }),
            json!({ "gameNo": "2" }),
            json!({ "gameNo": true }),
            json!({ "gameNo": 9_007_199_254_740_991_u64 }),
            json!({ "gameNo": 9_007_199_254_740_992_u64 }),
            json!({ "gameNo": 1e30 }),
        ] {
            let error = game_no_of(&refused).expect_err("gameNo parses: {refused}");
            assert_eq!(error.code, ApiErrorCode::BadRequest, "{refused}");
            assert_eq!(error.message, GAME_NO_MESSAGE, "{refused}");
        }
    }
}
