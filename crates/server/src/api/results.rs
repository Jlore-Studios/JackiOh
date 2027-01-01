//! Results and rating (BUILD M7-T2, SPEC §2.5, §9.5, §9.12, R79, R112, R603).
//!
//! `record_result` processes terminal match outcomes (§2.5): it writes the `results` row, rates if ranked
//! (R604), clears in-match flags and stores final replay hashes (R768). Idempotent, for the concurrent
//! actor and reaper (§9.5). Unranked matches record unchanged ratings and unranked pay rates (R604,
//! R1502000). Conquest games commit progress in `advance_series_in_tx`, rating once at series end (R262,
//! R263, R332).

use std::sync::Arc;
use std::time::Duration;

use indexmap::IndexMap;
use jackioh_engine::{ActionBody, GameOverReason, PerPlayer, PlayerId, Winner};
use jackioh_shared::economy::fleet::fleet_play;

use crate::actor::contracts::{RecordResultInput, TerminalOutcome, VoidMatchInput};
use crate::actor::protocol::automated_of;
use crate::actor::{engine, registry};
use crate::api::game_records::{Finished, Folded, read_finished, record_finished_game};
use crate::api::http::{ApiError, ApiErrorCode};
use crate::api::queue::{forget_e2e_holds, json_list};
use crate::api::ranked::{
    RankedGameInput, RankedSideInput, RankedToken, SeasonDeps, hold_season, rate_in_season,
};
use crate::api::rematch::sweep_rematch_offers;
use crate::api::series::{SeriesGameResult, advance_series_in_tx, resume_series};
use crate::app::{App, now_ms};
use crate::bot_api::people_store::PeopleSeatKind;
use crate::bug_reports::{Finding, FoundIn, refused_rows};
use crate::config::{
    MATCH_REAPER_INTERVAL_SECONDS, OPEN_MATCH_REAP_GRACE_MS, RATING_START, RESULT_WRITE_ATTEMPTS,
    VISITOR_NETWORK_KEEP_MS,
};
use crate::db::store::{
    LastBoardKind, MatchActionRow, MatchRow, MatchSeat, Profile, ProfileKind, RatedGameKind, RatedReason,
    ResultRow, SeriesRow, SeriesStatus, StoreError, Tx, ladder_of_mode,
};
use crate::device_accounts::is_visitor;
use crate::duos::again::sweep_duos_again_offers;
use crate::economy::game_packs::grant_game_packs;
use crate::economy::proficiency::proficiency_plays;
use crate::economy::quests::tally_seat;
use crate::economy::rewards::{
    GameEconomy, GameMode, GameSummary, game_jlore, is_player_action, jlore_cap_held_back, pay_game_rewards,
    utc_day_bounds, visitor_game_mode,
};
use crate::loops::FailingStreak;
use crate::ranked::ladder::Ladder;

fn failure(error: impl std::fmt::Display) -> ApiError {
    ApiError {
        code: ApiErrorCode::Internal,
        message: error.to_string(),
        details: None,
        retry_after_ms: None,
    }
}

fn series_status_name(status: SeriesStatus) -> &'static str {
    match status {
        SeriesStatus::Picking => "picking",
        SeriesStatus::Playing => "playing",
        SeriesStatus::Over => "over",
    }
}

fn winner_side_of(outcome: &TerminalOutcome, seats: &(MatchSeat, MatchSeat)) -> Option<usize> {
    let winner = outcome.winner.player()?;
    Some(if winner == seats.0.player { 0 } else { 1 })
}

/// Whether `player`'s seat won, lost or drew (`None`), as the reward hook reads it. R1843004: the other
/// player's `fled` is a draw for this seat.
fn won_by(outcome: &TerminalOutcome, player: PlayerId) -> Option<bool> {
    match jackioh_engine::seat_outcome(outcome.winner, outcome.reason, player) {
        jackioh_engine::SeatOutcome::Win => Some(true),
        jackioh_engine::SeatOutcome::Loss => Some(false),
        jackioh_engine::SeatOutcome::Draw => None,
    }
}

/// §14.8, R1502000: the rates a finished match pays at: a Conquest series game as a Conquest game; a
/// ranked match outside one as a ladder game; any other (a room challenge and its rematches, R604) as
/// unranked.
fn game_mode_of(in_series: bool, ranked: bool) -> GameMode {
    match (in_series, ranked) {
        (true, _) => GameMode::Conquest,
        (false, true) => GameMode::Ladder,
        (false, false) => GameMode::Unranked,
    }
}

/// R10640000: the mode `profile_id`'s own seat pays at in a game of `mode` between `profiles`, or `None` when it
/// pays that seat nothing: a visitor's seat (R10418002), and a person's in a game against one that was left early.
fn seat_mode<'a>(
    mode: GameMode,
    profile_id: &str,
    profiles: impl IntoIterator<Item = &'a Profile>,
    reason: GameOverReason,
    turns: i64,
) -> Option<GameMode> {
    let mut against_visitor = false;
    for visitor in profiles.into_iter().filter(|profile| is_visitor(profile)) {
        if visitor.id == profile_id {
            return None;
        }
        against_visitor = true;
    }
    if against_visitor {
        visitor_game_mode(mode, reason, turns)
    } else {
        Some(mode)
    }
}

/// R8924000, R7769025: whether a bot token drove `profile_id`'s seat, by the mark frozen on the match's loadouts
/// (R7859002). Read by account: the row lists seats as they began, a result's as they ended (R677). No row,
/// or a row from before loadouts were frozen, has no token's seat.
fn token_drove(match_row: Option<&MatchRow>, profile_id: &str) -> bool {
    let Some(row) = match_row else {
        return false;
    };
    let Some(loadouts) = &row.loadouts else {
        return false;
    };
    let automated = automated_of(loadouts);
    (row.players.0 == profile_id && automated.p1) || (row.players.1 == profile_id && automated.p2)
}

/// R112: a reaper-resolved ceiling draw "records `turns = 0` and leaves both ratings unchanged", while a
/// live actor's records the real turn count and the ordinary rating move: a parameter of the write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RatingPolicy {
    Rated,
    Unchanged,
}

impl RatingPolicy {
    fn as_str(self) -> &'static str {
        match self {
            RatingPolicy::Rated => "rated",
            RatingPolicy::Unchanged => "unchanged",
        }
    }
}

struct Written {
    row: ResultRow,
    series: Option<SeriesRow>,
    /// What the reward hook paid each seat, by engine seat: `None` for an unpaid seat (a bot's side, a visitor's, a
    /// game left early against one, no row, economy off) and for both on a repeat.
    economy: PerPlayer<Option<GameEconomy>>,
    /// R9413000: the token whose seat never connected, given its row by this write.
    no_show: Option<String>,
}

enum WriteError {
    Duplicate(String),
    Failed(String),
}

impl WriteError {
    fn message(self) -> String {
        match self {
            WriteError::Duplicate(message) | WriteError::Failed(message) => message,
        }
    }
}

fn failed(error: impl std::fmt::Display) -> WriteError {
    WriteError::Failed(error.to_string())
}

fn insert_error(error: StoreError) -> WriteError {
    if matches!(error, StoreError::Duplicate(_)) {
        WriteError::Duplicate(error.to_string())
    } else {
        WriteError::Failed(error.to_string())
    }
}

/// The one write, retried on the collision below, in one transaction: the row, both ratings, both flags
/// and the `finished` state land or none do. The log is folded once before it, so no fold runs under the
/// season or economy locks and a retry reuses it.
async fn write_result(
    app: &App,
    input: &RecordResultInput,
    rating_policy: RatingPolicy,
) -> Result<(Written, Option<Finished>), ApiError> {
    let finished = read_finished(app, &input.match_id).await.map_err(failure)?;
    let mut attempt: u32 = 1;
    loop {
        let outcome = async {
            let mut tx = app.db.begin(None).await.map_err(failed)?;
            let written = write_once(app, &mut tx, input, rating_policy, finished.as_ref()).await?;
            tx.commit().await.map_err(failed)?;
            Ok::<Written, WriteError>(written)
        }
        .await;
        match outcome {
            Ok(written) => {
                // R1523000: once the flags' clear has landed, both seats leave the match (a series game's
                // back to between games) and a series the game ended lets both sides go.
                for seat in [&input.seats.0, &input.seats.1] {
                    app.seats.end_game(&seat.profile_id, &input.match_id);
                }
                if let Some(series) = &written.series {
                    crate::seats::free_series(app, series);
                    // R3213000: the result moved the series on: its games' seats are told.
                    crate::api::series::tell_series(app, series).await;
                }
                // R7860012: each token that drove a seat is judged on its games once they have landed.
                let mut judged: Vec<&str> = Vec::new();
                let driven = input.conduct.iter().map(|row| row.token_id.as_str());
                for token_id in driven.chain(written.no_show.as_deref()) {
                    if !judged.contains(&token_id) {
                        judged.push(token_id);
                        crate::bot_api::conduct::reassess(app, token_id, now_ms()).await;
                    }
                }
                return Ok((written, finished));
            }
            // `results_get_by_match` cannot see a concurrent first writer's uncommitted row, so two writers
            // resolving one match both pass the read and one loses on `results_pkey`. The winner's row has
            // committed by the loser's next read, or if it rolled back the rerun lands this write. Anything
            // but the duplicate is a failure.
            Err(WriteError::Duplicate(_)) if (attempt as u64) < RESULT_WRITE_ATTEMPTS as u64 => {
                attempt += 1;
            }
            Err(error) => return Err(failure(error.message())),
        }
    }
}

async fn write_once(
    app: &App,
    tx: &mut Tx<'_>,
    input: &RecordResultInput,
    input_policy: RatingPolicy,
    finished: Option<&Finished>,
) -> Result<Written, WriteError> {
    // §9.5 idempotency: one row per match, so a repeat is a clean no-op. This read sees only committed
    // rows, so two first writers can both pass it: the retry above is for the loser.
    if let Some(already) = tx.results_get_by_match(&input.match_id).await.map_err(failed)? {
        return Ok(Written {
            row: already,
            series: None,
            economy: PerPlayer::new(None, None),
            no_show: None,
        });
    }
    // R7860001: each bot token's conduct lands with the result, and a repeat (above) writes none.
    if !input.conduct.is_empty() {
        tx.bot_conduct_record(&input.conduct).await.map_err(failed)?;
    }

    // R262: a Conquest series game is recorded but not rated: the series moves the rating once, when it
    // ends. R604: a match the queue did not pair (a room challenge), or whose row is gone, is never rated.
    let series = tx.series_by_match(&input.match_id).await.map_err(failed)?;
    let match_row: Option<MatchRow> = tx.matches_get(&input.match_id).await.map_err(failed)?;
    let ranked_match = match_row.as_ref().is_some_and(|row| row.ranked == Some(true));
    // R7861007, R7861008: a qualifier or arena match (`bot_arena_matches`), read only while the Bot API is.
    let arena = if app.bot_api_live {
        tx.bot_arena_matches_get(&input.match_id).await.map_err(failed)?
    } else {
        None
    };
    let rating_policy = if series.is_none() && ranked_match {
        input_policy
    } else {
        RatingPolicy::Unchanged
    };

    // R1502000: the mode the game pays at; none pays nothing. R7861008: a qualifier pays nothing; an arena
    // game pays as an unranked one, under the account's cap.
    let paid_mode = match_row
        .as_ref()
        .filter(|_| app.economy_live && crate::bot_api::arena::pays(arena.as_ref()))
        .map(|row| game_mode_of(series.is_some(), row.ranked == Some(true)));

    // R9579000: every lock a ranked write waits for, in one order: the season, the seats' economies, their
    // profile rows. A ranked series rates in `advance_series_in_tx`, after this write has updated its seats'
    // profiles, so it takes them all here; the later takes are re-entrant.
    let ranked_series = series.as_ref().is_some_and(|series| series.ranked == Some(true));
    let season = if ranked_series || rating_policy == RatingPolicy::Rated {
        Some(hold_season(tx, &SeasonDeps::current()).await.map_err(failed)?)
    } else {
        None
    };
    let seat_ids = [input.seats.0.profile_id.clone(), input.seats.1.profile_id.clone()];
    if paid_mode.is_some() {
        // R1301003: both seats' economy locks, in profile-id order, so two payouts of one account run one
        // after the other and two ladder results sharing a player never wait on each other in opposite
        // orders. The advisory lock is re-entrant.
        let mut ordered = seat_ids.clone();
        ordered.sort();
        for profile_id in &ordered {
            tx.economy_lock_account(profile_id).await.map_err(failed)?;
        }
    }
    if ranked_series {
        tx.profiles_lock_many(&seat_ids).await.map_err(failed)?;
    }

    // R2778000: the ladder a ranked match moves, its mode's; no mode reads Constructed.
    let ladder = tx
        .matches_mode_of(&input.match_id)
        .await
        .map_err(failed)?
        .map_or(Ladder::Constructed, ladder_of_mode);
    let (seat_a, seat_b) = &input.seats;
    let profiles: Vec<Profile> = tx
        .profiles_get_many(&[seat_a.profile_id.clone(), seat_b.profile_id.clone()])
        .await
        .map_err(failed)?;
    let by_id: IndexMap<String, Profile> = profiles
        .into_iter()
        .map(|profile| (profile.id.clone(), profile))
        .collect();
    // R9413000: a token's seat that never connected has no row of its actor's, so its disconnect writes one.
    let mut no_show = None;
    if app.bot_api_live
        && let Some(match_row) = &match_row
        && let Some(row) = crate::bot_api::conduct::no_show(tx, input, match_row, arena.as_ref(), &by_id)
            .await
            .map_err(failed)?
    {
        tx.bot_conduct_record(std::slice::from_ref(&row))
            .await
            .map_err(failed)?;
        no_show = Some(row.token_id);
    }
    let rating_of = |seat: &MatchSeat| -> f64 {
        if let Some(profile) = by_id.get(&seat.profile_id) {
            return profile.glicko(ladder).rating;
        }
        tracing::error!(
            event = "results.profile_missing",
            matchId = %input.match_id,
            profileId = %seat.profile_id,
        );
        RATING_START
    };

    // R7862004: a seat a bot token played in ranked is rated as the token, on its own rows, never its
    // owner's; read only while the Bot API is. A rated match is no series' game, so its own bindings are all.
    let tokens: Vec<RankedToken> = if app.bot_api_live && rating_policy == RatingPolicy::Rated {
        // Only a match outside a series is rated here, so its own bindings are all there are.
        tx.bot_people_seats_of_match(&input.match_id)
            .await
            .map_err(failed)?
            .into_iter()
            .filter(|binding| binding.kind == PeopleSeatKind::Ranked)
            .map(|binding| RankedToken {
                token_id: binding.token_id,
                owner_id: binding.profile_id,
            })
            .collect()
    } else {
        Vec::new()
    };

    // R610, R611, R1452: a ladder bot's side is rated as the bot, on its own `bot_ratings` row.
    let side_of = |seat: &MatchSeat| -> RankedSideInput {
        let profile_id = seat.profile_id.clone();
        if let Some(token) = tokens.iter().find(|token| token.owner_id == profile_id) {
            return RankedSideInput::Player {
                profile_id: token.token_id.clone(),
            };
        }
        match by_id.get(&seat.profile_id).map(|profile| profile.kind) {
            Some(ProfileKind::Bot) => RankedSideInput::Bot { bot_id: profile_id },
            _ => RankedSideInput::Player { profile_id },
        }
    };

    let mut before: (f64, f64) = (rating_of(seat_a), rating_of(seat_b));
    let mut after: (f64, f64) = (before.0, before.1);
    if rating_policy == RatingPolicy::Rated
        && let (Some(match_row), Some(season)) = (&match_row, season)
    {
        let rated = rate_in_season(
            tx,
            app,
            &RankedGameInput {
                id: input.match_id.clone(),
                kind: RatedGameKind::Match,
                catalog_version: match_row.catalog_version.clone(),
                sides: (side_of(seat_a), side_of(seat_b)),
                winner_side: winner_side_of(&input.outcome, &input.seats),
                reason: RatedReason::Game(input.outcome.reason),
                at: input.at,
                // R672: a double-or-nothing rematch's stakes ride on its row.
                stake: if match_row.stake == Some(2) { Some(2) } else { None },
                ladder,
                tokens: tokens.clone(),
            },
            season,
        )
        .await
        .map_err(failed)?;
        before = (rated.sides.0.before.rating, rated.sides.1.before.rating);
        after = (rated.sides.0.after.rating, rated.sides.1.after.rating);
    }

    let winner_profile_id = input.outcome.winner.player().map(|winner| {
        (if winner == seat_a.player { seat_a } else { seat_b })
            .profile_id
            .clone()
    });
    let row = ResultRow {
        match_id: input.match_id.clone(),
        players: (seat_a.profile_id.clone(), seat_b.profile_id.clone()),
        winner_profile_id,
        reason: input.outcome.reason,
        turns: i64::from(input.turns),
        ended_at: input.at,
        rating_before: before,
        rating_after: after,
    };
    tx.results_insert(&row).await.map_err(insert_error)?;

    // §14.8: every finished match pays Jlore and XP through the one reward hook at its mode's rates
    // (R1502000: `game_mode_of`), in this transaction, so a payout failure rolls the row back. A Conquest
    // game pays as its own result (R262); not gated on `rating_policy`, as a reaper ceiling draw is
    // unrated yet pays (R1302002); a missing row, a voided match, a bot's side (R1454) and a visitor's
    // (R10418002) pay nothing, and a person's against a visitor pays by R10640000.
    // Each seat's actions count from its own log (R1302004); nothing pays while `ECONOMY_LIVE` is off
    // (§14.12, R1302006). The hook also moves quests (§14.9, R1304001).
    let mut economy = PerPlayer::new(None, None);
    if let Some(mode) = paid_mode {
        // The log was read and folded before this transaction: it is append-only and a finished game
        // takes no action, so this one could read no row that read did not.
        let log: &[MatchActionRow] = match finished {
            Some(finished) => &finished.log,
            None => &[],
        };
        let game = finished.and_then(|finished| quests_game(&input.match_id, &finished.folded));
        for seat in [seat_a, seat_b] {
            // R10418002, R10640000: a seat paid nothing skips the hook, which would still move its quests.
            let Some(mode) = seat_mode(mode, &seat.profile_id, by_id.values(), row.reason, row.turns) else {
                continue;
            };
            let taken = |keep: fn(&ActionBody) -> bool| {
                let count = log
                    .iter()
                    .filter(|logged| logged.action.player_id == seat.player && keep(&logged.action.body))
                    .count();
                i64::try_from(count).unwrap_or(i64::MAX)
            };
            let actions = taken(is_player_action);
            let attacks = taken(|body| matches!(body, ActionBody::Attack { .. }));
            let bot = matches!(
                by_id.get(&seat.profile_id).map(|profile| profile.kind),
                Some(ProfileKind::Bot)
            );
            let paid = pay_game_rewards(
                tx,
                &GameSummary {
                    mode,
                    profile_id: seat.profile_id.clone(),
                    player: seat.player,
                    won: won_by(&input.outcome, seat.player),
                    actions,
                    match_id: input.match_id.clone(),
                    at: input.at,
                    bot,
                    tally: tally_seat(
                        game.map(|game| &game.seats[seat.player]),
                        attacks,
                        &app.catalog.defs,
                    ),
                    // R3013000: the seat's own plays from hand, for its proficiency.
                    proficiency: proficiency_plays(
                        game.map(|game| &game.seats[seat.player]),
                        &app.catalog.defs,
                    ),
                    // R3335001: what the seat did with Stinkyscape, which the Fleet track pays for.
                    fleet: fleet_play(game.map(|game| &game.seats[seat.player]), &app.catalog.defs),
                },
            )
            .await
            .map_err(failed)?;
            economy[seat.player] = (!bot).then_some(paid);
        }
        // R7769025 (VG #98 ICE): in a ranked game between two people, the winner keeps the cards of the packs
        // they opened in it, as a pack opening grants them, in this transaction; the loser's go nowhere. A bot
        // in either seat, a ladder bot or a token that drove it (R7859002), and nobody keeps any.
        let people = [seat_a, seat_b].iter().all(|seat| {
            !matches!(
                by_id.get(&seat.profile_id).map(|profile| profile.kind),
                Some(ProfileKind::Bot)
            ) && !token_drove(match_row.as_ref(), &seat.profile_id)
        });
        if ranked_match && people {
            for seat in [seat_a, seat_b] {
                if won_by(&input.outcome, seat.player) != Some(true) {
                    continue;
                }
                let packs = game
                    .and_then(|game| game.seats[seat.player].opened_packs.as_deref())
                    .unwrap_or(&[]);
                grant_game_packs(tx, &seat.profile_id, &input.match_id, packs, input.at)
                    .await
                    .map_err(failed)?;
            }
        }
    }

    // R417, R565: each seat's board as this game ended becomes its last server board, with the result or
    // not at all. The reaper's ceiling draw reads no state, so it writes none. R8924000: a seat a bot token
    // drove writes none either, so its account's board stays. R10375001: nor does a Jlore Jlards game, whose
    // cards no other mode may see.
    let of_jlards = match_row.as_ref().is_some_and(|row| row.jlards_edition.is_some());
    if let Some(last_boards) = input.last_boards.as_ref().filter(|_| !of_jlards) {
        let boards = [&last_boards.0, &last_boards.1];
        for (at, seat) in [seat_a, seat_b].into_iter().enumerate() {
            if token_drove(match_row.as_ref(), &seat.profile_id) {
                continue;
            }
            tx.last_boards_put(&seat.profile_id, LastBoardKind::Server, boards[at], input.at)
                .await
                .map_err(failed)?;
        }
    }

    // R7861007: an arena result moves the arena's own ladder, never a person's (the match is unranked).
    if let Some(arena) = &arena {
        if input_policy == RatingPolicy::Rated {
            crate::bot_api::arena::rate_result(tx, arena, row.winner_profile_id.as_deref(), input.at)
                .await
                .map_err(failed)?;
        }
        tx.bot_arena_matches_finish(&input.match_id, input.at)
            .await
            .map_err(failed)?;
    }

    // R3727004: a daily game holds no seat and sets no flag, so a player may be queued for a live game
    // meanwhile; its ending leaves their ticket alone. R7861010: nor does a qualifier or arena game.
    let daily = arena.is_some()
        || tx
            .daily_games_get(&input.match_id)
            .await
            .map_err(failed)?
            .is_some();
    for seat in [seat_a, seat_b] {
        // §9.5: "Every ending records a result and clears both players' in-match state" (M7-T1). R1896000:
        // only a flag that still names this match is cleared, so a late result leaves a newer one alone.
        tx.profiles_clear_in_match(&seat.profile_id, &input.match_id)
            .await
            .map_err(failed)?;
        // A profile can be queued *and* in a match (it accepted a room challenge while waiting); an open
        // ticket would block the re-queue M7-T1 promises, so the ending clears it too (`app.end_match`).
        if daily {
            continue;
        }
        if let Some(ticket) = tx
            .tickets_open_for_profile(&seat.profile_id)
            .await
            .map_err(failed)?
        {
            tx.tickets_cancel(&ticket.id, input.at).await.map_err(failed)?;
            forget_e2e_holds(&ticket.id);
        }
    }

    if match_row.is_some() {
        tx.matches_finish(&input.match_id, input.at)
            .await
            .map_err(failed)?;
        if let Some(final_hash) = &input.final_hash {
            tx.matches_record_final_hash(&input.match_id, final_hash)
                .await
                .map_err(failed)?;
        }
    }

    // R263: the series' record of this game, and R262's rating move if it ends the series, in the same
    // transaction, so the two cannot disagree.
    let advanced = match series {
        None => None,
        Some(series) => Some(
            advance_series_in_tx(
                tx,
                app,
                &series,
                &SeriesGameResult {
                    match_id: input.match_id.clone(),
                    seats: input.seats.clone(),
                    outcome: input.outcome,
                    at: input.at,
                },
            )
            .await
            .map_err(failed)?,
        ),
    };

    tracing::info!(
        event = "match.ended",
        matchId = %input.match_id,
        reason = %row.reason,
        winner = row.winner_profile_id.as_deref(),
        turns = row.turns,
        ratingPolicy = rating_policy.as_str(),
        seriesId = advanced.as_ref().map(|series| series.id.as_str()),
        seriesStatus = advanced.as_ref().map(|series| series_status_name(series.status)),
    );
    Ok(Written {
        row,
        series: advanced,
        economy,
        no_show,
    })
}

/// §14.9: the finished game a ladder result's quests read (`economy::quests::tally_seat`), folded under
/// the match's catalog (R767000). `None`, logged, when the log cannot be read: quests count attacks alone.
fn quests_game<'a>(
    match_id: &str,
    folded: &'a Result<Folded, String>,
) -> Option<&'a jackioh_engine::GameSummary> {
    match folded {
        Ok(Folded { game: Some(game), .. }) => Some(game),
        Ok(Folded { game: None, .. }) => {
            tracing::warn!(event = "quests.game.unread", matchId = %match_id, message = "the log reaches no result");
            None
        }
        Err(message) => {
            tracing::warn!(event = "quests.game.unread", matchId = %match_id, message = %message);
            None
        }
    }
}

pub async fn record_result(app: &Arc<App>, input: RecordResultInput) -> Result<ResultRow, ApiError> {
    Ok(Box::pin(record_result_with_economy(app, input)).await?.row)
}

/// What [`record_result_with_economy`] answers: the row, and what its write paid each seat, keyed by the
/// engine seat. `None` for an unpaid seat and for every seat on a repeat.
pub struct Recorded {
    pub row: ResultRow,
    pub economy: PerPlayer<Option<GameEconomy>>,
}

pub async fn record_result_with_economy(
    app: &Arc<App>,
    input: RecordResultInput,
) -> Result<Recorded, ApiError> {
    // R10638001: read while both hold their seats, which the write frees.
    let one_network = app
        .networks
        .shared(&input.seats.0.profile_id, &input.seats.1.profile_id);
    let (written, finished) = Box::pin(write_result(app, &input, RatingPolicy::Rated)).await?;
    // After the commit: a series whose next game began (R332) gets its match; a failure to start it is
    // the sweeper's to heal (R263), never this result's.
    resume_series(app, written.series.as_ref()).await;
    // R376: after the commit too, never at the result's expense: it logs and swallows its own failures, a
    // second write files nothing, and a failed one is filed again by the retention loop (R1596000).
    let filed = record_finished_game(
        app,
        &input.match_id,
        finished,
        &input.seats,
        input.at,
        one_network,
    );
    Box::pin(filed).await;
    Ok(Recorded {
        row: written.row,
        economy: written.economy,
    })
}

/// R1253000: `ceiling_draw_input`'s draw, written as the reaper writes it (ratings unchanged, no game
/// record), then the series' next game (R332, R334).
pub async fn record_ceiling_draw(app: &Arc<App>, input: RecordResultInput) -> Result<ResultRow, ApiError> {
    let (written, _) = Box::pin(write_result(app, &input, RatingPolicy::Unchanged)).await?;
    resume_series(app, written.series.as_ref()).await;
    Ok(written.row)
}

/// R1483000: whether the daily Jlore cap held back each account's pay for `match_id`, by starting seat.
/// Read off the ledger after the write, so a fresh result, a repeat and a rebuilt actor answer alike:
/// held back when its `game` row is below its mode's rate and its UTC day has reached
/// `JLORE_GAMES_DAILY_CAP`. A bot's side, a seat a visitor's game pays nothing (R10418002,
/// R10640000) and economy off hold nothing.
pub async fn game_jlore_caps(app: &App, match_id: &str) -> Result<PerPlayer<bool>, ApiError> {
    let none = PerPlayer::new(false, false);
    if !app.economy_live {
        return Ok(none);
    }
    let mut tx = app.db.begin(None).await.map_err(failure)?;
    let result = tx.results_get_by_match(match_id).await.map_err(failure)?;
    let match_row = tx.matches_get(match_id).await.map_err(failure)?;
    // By the games it holds: the series' game in play (`series_by_match`) has moved on since the write.
    let series = tx.series_with_game(match_id).await.map_err(failure)?;
    let (Some(result), Some(match_row)) = (result, match_row) else {
        return Ok(none);
    };
    let mode = game_mode_of(series.is_some(), match_row.ranked == Some(true));
    let (first, second) = match_row.players;
    let profiles = tx
        .profiles_get_many(&[first.clone(), second.clone()])
        .await
        .map_err(failure)?;
    let (from, until) = utc_day_bounds(result.ended_at);
    let paid: Vec<(usize, &String, GameMode)> = [&first, &second]
        .into_iter()
        .enumerate()
        .filter(|(_, profile_id)| {
            !profiles
                .iter()
                .any(|profile| profile.id == **profile_id && profile.kind == ProfileKind::Bot)
        })
        .filter_map(|(index, profile_id)| {
            let mode = seat_mode(mode, profile_id, &profiles, result.reason, result.turns)?;
            Some((index, profile_id, mode))
        })
        .collect();
    let ids: Vec<&str> = paid.iter().map(|(_, id, _)| id.as_str()).collect();
    let totals = tx
        .economy_game_jlore_totals_many(&ids, from, until, match_id)
        .await
        .map_err(failure)?;
    let mut capped = [false, false];
    for ((index, profile_id, mode), totals) in paid.into_iter().zip(totals) {
        let won = result
            .winner_profile_id
            .as_ref()
            .map(|winner| winner == profile_id);
        capped[index] = jlore_cap_held_back(totals, game_jlore(mode, won));
    }
    tx.commit().await.map_err(failure)?;
    Ok(PerPlayer::new(capped[0], capped[1]))
}

/// R679: what a Glitch's void outcome does instead of `record_result`. The match never happened: no
/// `results` row, rating move, last board or game record; the store forgets the row and its log
/// (`matches_forget_voided`), and one log line names the match and both profiles, for abuse checks. A
/// voided Conquest game counts as never started: the series starts it again at once (`resume_series`).
pub async fn void_match(app: &Arc<App>, input: VoidMatchInput) -> Result<(), ApiError> {
    let mut tx = app.db.begin(None).await.map_err(failure)?;
    let series = tx.series_by_match(&input.match_id).await.map_err(failure)?;
    tx.matches_forget_voided(&input.match_id).await.map_err(failure)?;
    tx.commit().await.map_err(failure)?;
    // R1523000: after the commit both leave the forgotten match; a series game's back to between games,
    // which admits the same game started again below.
    for profile_id in [&input.players.0, &input.players.1] {
        app.seats.end_game(profile_id, &input.match_id);
    }
    let players = [input.players.0.clone(), input.players.1.clone()];
    tracing::warn!(
        event = "match.voided",
        matchId = %input.match_id,
        players = %json_list(&players),
        at = input.at,
        seriesId = series.as_ref().map(|series| series.id.as_str()),
    );
    resume_series(app, series.as_ref()).await;
    Ok(())
}

const REAPER_TURNS: i32 = 0;

pub fn ceiling_draw_input(match_row: &MatchRow, at: i64) -> RecordResultInput {
    RecordResultInput {
        match_id: match_row.id.clone(),
        seats: seats_of(match_row),
        outcome: TerminalOutcome {
            winner: Winner::Draw,
            reason: GameOverReason::MatchCeiling,
        },
        turns: REAPER_TURNS,
        at,
        last_boards: None,
        final_hash: None,
        conduct: Vec::new(),
    }
}

struct ReapReport {
    resolved: Vec<String>,
    failed: Vec<String>,
}

/// Reaps each `live` match past its `clocks.ceiling_at` (§9.5, §2.5, R79). R833000: a log that already
/// ends (R1437) records its real result; any other is a `match-ceiling` draw with `turns = 0` and both
/// ratings unchanged (R112). Safe beside a live actor: both go through the same idempotent write.
pub async fn reap_stuck_matches(app: &Arc<App>) -> Result<Vec<String>, ApiError> {
    Ok(Box::pin(reap_pass(app)).await?.resolved)
}

async fn reap_pass(app: &Arc<App>) -> Result<ReapReport, ApiError> {
    let now = now_ms();
    let due = {
        let mut tx = app.db.begin(None).await.map_err(failure)?;
        let due = tx.matches_past_ceiling(now).await.map_err(failure)?;
        tx.commit().await.map_err(failure)?;
        due
    };
    let mut resolved: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();

    for match_row in due {
        if let Some(recovered) = fold_terminal_input(app, &match_row, now).await {
            match Box::pin(record_result(app, recovered)).await {
                Ok(_) => {
                    resolved.push(match_row.id.clone());
                    if app.matches.has(&match_row.id) {
                        app.matches.stop(&match_row.id).await;
                    }
                    tracing::info!(event = "reaper.recovered", matchId = %match_row.id);
                    continue;
                }
                Err(error) => {
                    tracing::error!(event = "reaper.recovery.failed", matchId = %match_row.id, message = %error.message);
                }
            }
        }
        let input = ceiling_draw_input(&match_row, now);
        let advanced = match Box::pin(write_result(app, &input, RatingPolicy::Unchanged)).await {
            Ok((written, _)) => written.series,
            Err(error) => {
                tracing::error!(event = "reaper.failed", matchId = %match_row.id, message = %error.message);
                failed.push(match_row.id.clone());
                continue;
            }
        };
        resolved.push(match_row.id.clone());
        if app.matches.has(&match_row.id) {
            app.matches.stop(&match_row.id).await;
        }
        resume_series(app, advanced.as_ref()).await;
    }

    if !resolved.is_empty() {
        tracing::warn!(event = "reaper.resolved", matches = %json_list(&resolved));
    }
    Ok(ReapReport { resolved, failed })
}

/// R833000: the result a reap-bound match's log already holds, folded as a rebuild folds it (§9.5).
/// `None` leaves it to R112's ceiling draw: a log that does not end or read, a fold that panics or
/// refuses an action (§9.3: no permanent result from a game that does not reconstruct), or an ending
/// void (R679: only the void path forgets a match).
async fn fold_terminal_input(app: &Arc<App>, match_row: &MatchRow, now: i64) -> Option<RecordResultInput> {
    let read = async {
        let mut tx = app.db.begin(None).await?;
        let log = tx.matches_actions(&match_row.id).await?;
        let mode = tx.matches_mode_of(&match_row.id).await?;
        tx.commit().await?;
        Ok::<_, StoreError>((log, mode))
    };
    let (log, mode) = match read.await {
        Ok(read) => read,
        Err(error) => {
            tracing::error!(event = "reaper.fold.unread", matchId = %match_row.id, message = %error);
            return None;
        }
    };

    let args = registry::stored_fold_args(
        match_row,
        log.iter().map(|row| row.action.clone()).collect(),
        mode,
    );
    // Off the runtime, as a rebuild folds, under the catalog the match started on (R388, R767000).
    let pinned = registry::pinned_for(match_row);
    let folded = match engine::off_runtime(app.engine_thread, move || engine::fold(pinned, &args)).await {
        Ok(folded) => folded,
        Err(message) => {
            tracing::error!(event = "reaper.fold.panicked", matchId = %match_row.id, message = %message);
            return None;
        }
    };
    if !folded.errors.is_empty() {
        tracing::error!(event = "reaper.fold.errors", matchId = %match_row.id, errors = ?folded.errors);
        app.bug_reports.file(
            app.env.deployed_commit.as_deref(),
            Finding {
                match_id: match_row.id.clone(),
                found_in: FoundIn::Reaper,
                catalog_version: match_row.catalog_version.clone(),
                actions: log.len(),
                refused: refused_rows(&log, &folded.errors),
            },
        );
        return None;
    }
    let snapshot = engine::snapshot(&folded.state);
    let result = snapshot.result?;
    if result.reason == GameOverReason::Voided {
        return None;
    }

    // R677: credited by who plays each seat now, as the actor's `credited_seats` does.
    let mut seats = seats_of(match_row);
    if snapshot.seats_swapped {
        std::mem::swap(&mut seats.0.profile_id, &mut seats.1.profile_id);
    }
    Some(RecordResultInput {
        match_id: match_row.id.clone(),
        seats,
        outcome: result,
        turns: snapshot.turn,
        at: now,
        last_boards: Some(engine::last_boards(&folded.state)),
        final_hash: Some(engine::hash_state(&folded.state)),
        conduct: Vec::new(),
    })
}

/// R1450: the reaper's second sweep deletes every `open` row more than `OPEN_MATCH_REAP_GRACE_SECONDS`
/// past its `ceiling_at` (a room nobody joined, a start that never happened), freeing its room code and
/// both players; the grace outlasts any start in flight.
pub async fn reap_open_matches(app: &App) -> Result<u64, ApiError> {
    let before = now_ms() - OPEN_MATCH_REAP_GRACE_MS;
    let mut tx = app.db.begin(None).await.map_err(failure)?;
    let reaped = tx.matches_reap_open(before).await.map_err(failure)?;
    tx.commit().await.map_err(failure)?;
    if reaped > 0 {
        tracing::warn!(event = "reaper.open_released", rows = reaped);
        // R1523000: and from the seat ledger, which a start whose cleanup failed left holding them.
        crate::seats::reconcile(app).await;
    }
    Ok(reaped)
}

pub(crate) fn seats_of(match_row: &MatchRow) -> (MatchSeat, MatchSeat) {
    (
        MatchSeat {
            profile_id: match_row.players.0.clone(),
            player: PlayerId::P1,
            deck: match_row.decks.0.clone(),
            portrait: None,
            deck_slots: None,
        },
        MatchSeat {
            profile_id: match_row.players.1.clone(),
            player: PlayerId::P2,
            deck: match_row.decks.1.clone(),
            portrait: None,
            deck_slots: None,
        },
    )
}

/// Background loop running reaper sweeps every `MATCH_REAPER_INTERVAL_SECONDS` (SURFACE §11.2, R1450,
/// R1523000).
pub async fn run_reaper(app: Arc<App>) {
    let mut reaping = FailingStreak::new("matches.reaper");
    let mut reconciling = FailingStreak::new("seats.reconcile");
    let mut opening = FailingStreak::new("matches.open_reaper");
    loop {
        tokio::time::sleep(Duration::from_secs(MATCH_REAPER_INTERVAL_SECONDS as u64)).await;
        match Box::pin(reap_pass(&app)).await {
            Ok(report) => {
                if !report.resolved.is_empty() {
                    tracing::warn!(event = "matches.reaped", ids = %json_list(&report.resolved));
                }
                if report.failed.is_empty() {
                    reaping.ok();
                } else {
                    reaping.failed(&format!(
                        "{} stuck matches would not reap: {}",
                        report.failed.len(),
                        json_list(&report.failed)
                    ));
                }
            }
            Err(error) => {
                tracing::warn!(event = "matches.reaper_failed", message = %error.message);
                reaping.failed(&error.message);
            }
        }
        match reap_open_matches(&app).await {
            Ok(_) => opening.ok(),
            Err(error) => {
                tracing::warn!(event = "matches.open_reaper_failed", message = %error.message);
                opening.failed(&error.message);
            }
        }
        let _ = reconciling.track(crate::seats::try_reconcile(&app).await);
        app.matches.reap_finished(now_ms()).await;
        // R10638001.
        app.networks
            .forget_idle(now_ms() - VISITOR_NETWORK_KEEP_MS, |profile| {
                app.seats.of(profile).is_some()
            });
        sweep_rematch_offers(&app, now_ms());
        sweep_duos_again_offers(&app, now_ms());
    }
}
