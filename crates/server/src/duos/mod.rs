//! Duos co-op (#936, #946; fullsend SPEC S6, B33–B42): two people against an AI team or, in a 2v2 from a
//! private lobby, two more people (R3731002), as two 1v1 duels side by side (the engine's `DuosState`),
//! served by its own rooms, socket (`/ws/duos`) and one actor per match. Nothing touches a 1v1 match (S6:
//! unranked). Its result pays every person through the reward hook (`finish_match`, [[R1502000]],
//! R3731003). See `again` (R2092000), `replay` (B41), `ws` (B35), `actor` (B35–B40), `checkpoint` (#4169).

pub mod actor;
pub mod again;
pub mod checkpoint;
pub mod engine;
pub mod protocol;
pub mod registry;
pub mod replay;
pub mod rooms;
pub mod store;
pub mod ws;

use std::sync::Arc;
use std::time::Duration;

use jackioh_engine::wire::{
    DUOS_REASON_CEILING, DUOS_REASON_CONCEDE, DUOS_REASON_VOIDED, DuosActionBody, DuosOutcome, DuosResult,
    DuosSeat,
};
use jackioh_engine::{ActionBody, GameOverReason};
use jackioh_shared::economy::fleet::FleetPlay;
use jackioh_shared::host::duos::slot;

use crate::actor::contracts::one_tx;
use crate::actor::protocol::SERVER_NONCE_PREFIX;
use crate::api::queue::json_list;
use crate::app::{App, now_ms};
use crate::config::{
    DUOS_ROOM_TTL_MS, MATCH_ACTION_RETENTION_DAYS, MATCH_CEILING_MS, MATCH_REAPER_INTERVAL_SECONDS,
    MS_PER_DAY,
};
use crate::db::store::{StoreError, StoreResult, Tx};
use crate::device_accounts::is_visitor;
use crate::duos::store::{DuosActionRow, DuosMatch, action_of};
use crate::economy::quests::GameTally;
use crate::economy::rewards::{
    GameEconomy, GameMode, GameSummary, game_jlore, is_player_action, jlore_cap_held_back, pay_game_rewards,
    utc_day_bounds, visitor_game_mode,
};
use crate::loops::FailingStreak;

pub use registry::{DuosRegistry, registry};

/// When `row`'s match reaches the hard ceiling (§9.5, R79). R1047000: derived, never stored, so a rebuilt
/// actor keeps the match's deadline.
pub fn ceiling_at(row: &DuosMatch) -> i64 {
    row.created_at + MATCH_CEILING_MS
}

/// The live co-op match holding `profile_id`, if any (B42, B47).
pub async fn live_match_of(app: &App, profile_id: &str) -> Result<Option<String>, StoreError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let live = tx.duos_matches_live_for(profile_id).await?;
    tx.commit().await?;
    Ok(live)
}

/// The retention purge's co-op half (`api::retention::run_purge`): a match's log goes
/// `MATCH_ACTION_RETENTION_DAYS` after it ended, as a 1v1's does; the row and result stay, and the replay
/// then answers 410 (`duos::replay`). Opened replays go too. Returns the rows purged.
pub async fn purge_expired_logs(app: &Arc<App>) -> Result<u64, StoreError> {
    let before = now_ms() - MATCH_ACTION_RETENTION_DAYS * MS_PER_DAY;
    let purged = one_tx!(app.db, |t| t.duos_actions_purge(before).await?)?;
    if purged > 0 {
        registry(app).replays.clear();
    }
    Ok(purged)
}

/// R1047000's `ceiling` draw, as R1047001's sweep and R1253000 write it.
pub fn ceiling_draw() -> DuosResult {
    DuosResult {
        outcome: DuosOutcome::Draw,
        winner: None,
        reason: DUOS_REASON_CEILING.to_string(),
    }
}

/// B40, §14.8, [[R1502000]]: writes `result` and `ended_at` once; the write pays every person in the same
/// transaction when `ECONOMY_LIVE` is on ([[R1302006]]), rolling back on failure. Void pays nothing
/// ([[R679]]), and a visitor is paid nothing ([[R10637003]]), `round` being the one the game ended in. Returns each
/// pay by `slot` (#1657, R3731003), or None.
pub async fn finish_match(
    t: &mut Tx<'_>,
    app: &App,
    row: &DuosMatch,
    result: &DuosResult,
    round: i64,
    at: i64,
) -> StoreResult<Option<[Option<GameEconomy>; 4]>> {
    let json = serde_json::to_value(result)?;
    if !t.duos_matches_finish(&row.id, &json, at).await? {
        return Ok(None);
    }
    if app.economy_live && result.reason != DUOS_REASON_VOIDED {
        return Ok(Some(pay_coop(t, row, result, round, at).await?));
    }
    Ok(Some(Default::default()))
}

/// R1483000: whether the daily Jlore cap held back each person's pay for finished match `match_id`, by
/// `slot`: when the `game` row is below `GameMode::Coop`'s rate and the UTC day has reached
/// `JLORE_GAMES_DAILY_CAP`. A game that paid a seat nothing for a visitor in it is no capped one ([[R10637003]]);
/// the row keeps no round, so a conceded one with a visitor answers none.
pub async fn duos_game_jlore_caps(app: &App, match_id: &str) -> StoreResult<[bool; 4]> {
    let none = [false; 4];
    if !app.economy_live {
        return Ok(none);
    }
    let mut tx = app.db.begin(None).await?;
    let row = tx.duos_matches_get(match_id).await?;
    let Some(row) = row else {
        return Ok(none);
    };
    let (Some(ended_at), Some(stored)) = (row.ended_at, row.result.clone()) else {
        return Ok(none);
    };
    let Ok(result) = serde_json::from_value::<DuosResult>(stored) else {
        return Ok(none);
    };
    if result.reason == DUOS_REASON_VOIDED {
        return Ok(none);
    }
    let (from, until) = utc_day_bounds(ended_at);
    let visitors = visitors_of(&mut tx, &row).await?;
    if !visitors.is_empty() && result.reason == DUOS_REASON_CONCEDE {
        return Ok(none);
    }
    let seated: Vec<_> = row
        .people()
        .into_iter()
        .filter(|(_, profile_id)| !profile_id.is_empty() && !visitors.iter().any(|id| id == profile_id))
        .collect();
    let ids: Vec<&str> = seated.iter().map(|(_, profile_id)| *profile_id).collect();
    let totals = tx
        .economy_game_jlore_totals_many(&ids, from, until, match_id)
        .await?;
    let mut capped = none;
    for ((seat, _), totals) in seated.into_iter().zip(totals) {
        let won = result.winner.map(|team| team == seat.team());
        capped[slot(seat)] = jlore_cap_held_back(totals, game_jlore(GameMode::Coop, won));
    }
    tx.commit().await?;
    Ok(capped)
}

/// The people of `row` who are visitors now, by profile id ([[R10637003]]).
async fn visitors_of(t: &mut Tx<'_>, row: &DuosMatch) -> StoreResult<Vec<String>> {
    let ids: Vec<String> = row
        .people()
        .into_iter()
        .filter(|(_, id)| !id.is_empty())
        .map(|(_, id)| id.to_string())
        .collect();
    let profiles = t.profiles_get_many(&ids).await?;
    Ok(profiles
        .into_iter()
        .filter(is_visitor)
        .map(|profile| profile.id)
        .collect())
}

/// [[R1502000]]: each person paid for their own seat at `GameMode::Coop`'s rates, a win when their team
/// won (R3731003: a 2v2's four people alike). The log is not folded, so quests count the result and the
/// seat's attacks alone. [[R10637003]]: a visitor is paid nothing, and nobody is when a game with one in it was
/// conceded before `VISITOR_GAME_PAYS_FROM_TURN`. Returns each pay by `slot`.
async fn pay_coop(
    t: &mut Tx<'_>,
    row: &DuosMatch,
    result: &DuosResult,
    round: i64,
    at: i64,
) -> StoreResult<[Option<GameEconomy>; 4]> {
    let mut paid: [Option<GameEconomy>; 4] = Default::default();
    let visitors = visitors_of(t, row).await?;
    // A disconnect ends no co-op game (§13.8).
    let reason = if result.reason == DUOS_REASON_CONCEDE {
        GameOverReason::Concede
    } else {
        GameOverReason::HeroDeath
    };
    let mode = if visitors.is_empty() {
        Some(GameMode::Coop)
    } else {
        visitor_game_mode(GameMode::Coop, reason, round)
    };
    let Some(mode) = mode else {
        return Ok(paid);
    };
    let people: Vec<_> = row
        .people()
        .into_iter()
        .filter(|(_, profile_id)| !visitors.iter().any(|id| id == profile_id))
        .collect();
    // [[R1301003]]: every economy lock in profile-id order, as a 1v1 result takes its two.
    let mut ordered: Vec<&str> = people.iter().map(|(_, profile_id)| *profile_id).collect();
    ordered.sort_unstable();
    for profile_id in &ordered {
        t.economy_lock_account(profile_id).await?;
    }
    let log = t.duos_actions(&row.id).await?;
    for (seat, profile_id) in people {
        let (actions, attacks) = seat_moves(&log, seat);
        paid[slot(seat)] = Some(
            pay_game_rewards(
                t,
                &GameSummary {
                    mode,
                    profile_id: profile_id.to_string(),
                    // §13.1: team A's people are Player 1 of their own duels, team B's Player 2.
                    player: seat.player(),
                    won: result.winner.map(|team| team == seat.team()),
                    actions,
                    match_id: row.id.clone(),
                    at,
                    bot: false,
                    tally: GameTally {
                        attacks,
                        ..GameTally::default()
                    },
                    // R3013000: the co-op log is not folded, so no play is counted.
                    proficiency: Vec::new(),
                    // R3335001: nor does the Fleet track count anything of it.
                    fleet: FleetPlay::default(),
                },
            )
            .await?,
        );
    }
    Ok(paid)
}

/// [[R1502000]], [[R1302004]]: the moves `seat`'s person sent in `log`, and its attacks. A row under the
/// server's nonce (R270) is no one's; a duel action counts as `is_player_action` says, a pass and the
/// team's concede count. An unreadable row counts as none, so a bad log never stops a result.
fn seat_moves(log: &[DuosActionRow], seat: DuosSeat) -> (i64, i64) {
    let (mut moves, mut attacks) = (0, 0);
    for action in log.iter().filter_map(|row| action_of(&row.action).ok()) {
        if action.seat != seat || action.nonce.starts_with(SERVER_NONCE_PREFIX) {
            continue;
        }
        match &action.body {
            DuosActionBody::Duel { body } => {
                if is_player_action(body) {
                    moves += 1;
                }
                if matches!(body, ActionBody::Attack { .. }) {
                    attacks += 1;
                }
            }
            DuosActionBody::Pass { .. } | DuosActionBody::Concede => moves += 1,
        }
    }
    (moves, attacks)
}

/// R1047001: an abandoned live match past its ceiling (R1047000) ends as the ceiling's draw (§9.5);
/// `duos_matches_finish` writes once, and before the ceiling nothing is written. A store failure is logged
/// and answered (#3826): the match is wedged, and the sweeper counts the pass as failed.
async fn end_abandoned(app: &Arc<App>, match_id: &str, now: i64) -> Result<(), StoreError> {
    let ended = one_tx!(app.db, |t| {
        match t.duos_matches_get(match_id).await? {
            Some(row) if row.ended_at.is_none() && now >= ceiling_at(&row) => {
                if finish_match(&mut t, app, &row, &ceiling_draw(), 0, now)
                    .await?
                    .is_some()
                {
                    Some(
                        row.people()
                            .into_iter()
                            .map(|(_, id)| id.to_string())
                            .collect::<Vec<_>>(),
                    )
                } else {
                    None
                }
            }
            _ => None,
        }
    });
    match ended {
        Ok(Some(people)) => {
            // R1523000: every person leaves the match's seats, as the actor's ending lets them go.
            let seat = crate::seats::Seat::Duos(match_id.to_string());
            for person in &people {
                app.seats.release(person, &seat);
            }
            tracing::warn!(event = "duos.abandoned.ended", matchId = %match_id);
            Ok(())
        }
        Ok(None) => Ok(()),
        Err(error) => {
            tracing::error!(event = "duos.abandoned.failed", matchId = %match_id, message = %error);
            Err(error)
        }
    }
}

/// One sweep: reaps B34's expired rooms, drops finished actors, and folds back live matches with no actor
/// so the AI plays them out (B37). Matches that cannot fold back end past ceiling (R1047000, R1047001).
/// Returns the ids that would not end (#3826).
pub async fn sweep(app: &Arc<App>) -> Result<Vec<String>, StoreError> {
    let now = now_ms();
    let reaped = one_tx!(app.db, |t| t.duos_rooms_reap(now, now - DUOS_ROOM_TTL_MS).await?)?;
    if reaped > 0 {
        tracing::info!(event = "duos.rooms.reaped", count = reaped);
    }
    let held = registry(app);
    held.reap_finished(now).await;
    let live = one_tx!(app.db, |t| t.duos_matches_live().await?)?;
    let mut wedged = Vec::new();
    for match_id in live {
        if held.has(&match_id) {
            continue;
        }
        if let Err(error) = held.actor_for(app, &match_id).await {
            tracing::warn!(event = "duos.resume_failed", matchId = %match_id, message = %error);
            if end_abandoned(app, &match_id, now).await.is_err() {
                wedged.push(match_id);
            }
        }
    }
    Ok(wedged)
}

/// The co-op sweeper, at the 1v1 reaper's pace (`MATCH_REAPER_INTERVAL_SECONDS`), started by `app::serve`
/// through `loops::spawn_supervised`; a failed sweep is retried next tick.
pub async fn run_sweeper(app: Arc<App>) {
    // #3770: a sweep that fails every pass for a while is an alert, not a warning each time.
    let mut sweeping = FailingStreak::new("duos.sweeper");
    loop {
        tokio::time::sleep(Duration::from_secs(
            u64::try_from(MATCH_REAPER_INTERVAL_SECONDS).unwrap_or(0),
        ))
        .await;
        match sweep(&app).await {
            Ok(wedged) if wedged.is_empty() => sweeping.ok(),
            // #3826: a pass in which any match would not end counts as failed, as the 1v1 reaper's does.
            Ok(wedged) => sweeping.failed(&format!(
                "{} co-op matches would not end: {}",
                wedged.len(),
                json_list(&wedged)
            )),
            Err(error) => {
                tracing::warn!(event = "duos.sweep_failed", message = %error);
                sweeping.failed(&error.to_string());
            }
        }
    }
}
