//! Ranked Battlegrounds' queue (R9257000): its two routes, and the sweep that starts the lobbies, on an enqueue
//! and on the matchmaker's beat (`api::queue::run_matchmaker`). Who meets whom is
//! `jackioh_shared::ranked::battlegrounds`'s.

use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use serde_json::json;

use jackioh_engine::Rng;
use jackioh_run::config::BG_SEATS_MAX;
use jackioh_shared::bots::fallback::{hour_of, on_schedule};
use jackioh_shared::ranked::battlegrounds::{FreeBot, Waiting, choose_bots, company, form_lobby};
use jackioh_shared::ranked::glicko2::START_GLICKO;

use crate::actor::contracts::one_tx;
use crate::api::collection::caller_profile;
use crate::api::crypto::system_ids;
use crate::api::decks::{assert_free_to_play, in_game};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, json};
use crate::api::queue::{JoinSweep, QueueSweeps, SweptQueue, fallback_seconds, sweep_for_join};
use crate::api::ranked::usernames_of;
use crate::app::{App, now_ms};
use crate::battlegrounds::ranked_store::BgTicketRow;
use crate::battlegrounds::registry::registry;
use crate::battlegrounds::{Player, Start, Started, ensure_open, is_open, run_start};
use crate::config::{MS_PER_SECOND, rating_window};
use crate::db::store::{ProfileStatus, StoreError};

/// This queue, its sweeps shared as the card queue's are (R9573000).
pub(crate) struct RankedQueue;

impl SweptQueue for RankedQueue {
    type Report = ();
    const FAILED: &'static str = "battlegrounds.queue_failed";

    fn sweeps(app: &App) -> &QueueSweeps<()> {
        &app.battlegrounds_sweeps
    }

    async fn sweep(app: Arc<App>) -> Result<(), ApiError> {
        sweep(&app).await
    }
}

fn already_queued(ticket_id: &str) -> ApiError {
    ApiError::with_details(
        ApiErrorCode::AlreadyQueued,
        "you're already in the queue",
        json!({ "ticketId": ticket_id }),
    )
}

/// `POST /api/battlegrounds/queue`: `200 { matched, gameId }`. A lobby the ticket completes starts while the
/// request waits, `QUEUE_JOIN_WAIT_MS` at most (R9573000); any other tells its people through `GET /api/auth/me`,
/// whose polls keep a ticket (R897000).
pub async fn post_queue(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    assert_free_to_play(app, &profile.id).await?;
    let held = one_tx!(app.db, |t| {
        if let Some(ticket) = t.tickets_open_for_profile(&profile.id).await? {
            return Ok(Some(ticket.id));
        }
        let rating = t
            .battlegrounds_ratings_of(std::slice::from_ref(&profile.id))
            .await?
            .first()
            .map_or(START_GLICKO.rating, |row| row.glicko.rating);
        let ticket = BgTicketRow {
            id: system_ids.uuid(),
            profile_id: profile.id.clone(),
            rating,
            enqueued_at: now_ms(),
        };
        if t.battlegrounds_ticket_insert(&ticket).await? {
            None
        } else {
            Some(
                t.battlegrounds_ticket_of(&profile.id)
                    .await?
                    .map_or(ticket.id, |held| held.id),
            )
        }
    })?;
    if let Some(ticket_id) = held {
        return Err(already_queued(&ticket_id));
    }
    tracing::info!(event = "battlegrounds.queued", profileId = %profile.id);
    let game_id = match sweep_for_join::<RankedQueue>(app).await {
        JoinSweep::Ended(_) => crate::battlegrounds::live_game_of(app, &profile.id).await?,
        JoinSweep::Running => None,
    };
    Ok(json(
        200,
        json!({ "matched": game_id.is_some(), "gameId": game_id }),
    ))
}

/// `DELETE /api/battlegrounds/queue`: `200 { cancelled }`, idempotent. A lobby that has started stays (R167).
pub async fn delete_queue(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let gone = one_tx!(app.db, |t| t
        .battlegrounds_tickets_drop(std::slice::from_ref(&profile.id))
        .await?)?;
    if gone > 0 {
        app.queue_presence.forget(&profile.id);
        tracing::info!(event = "battlegrounds.left_queue", profileId = %profile.id);
    }
    Ok(json(200, json!({ "cancelled": gone > 0 })))
}

/// A ladder bot that sits in no game, and its strength in a lobby.
pub(super) struct Idle {
    pub bot: FreeBot,
    pub strength: usize,
}

/// The ladder bots in no game, with their Battlegrounds ratings.
pub(super) async fn idle_bots(app: &App, now: i64) -> Result<Vec<Idle>, StoreError> {
    let hour = hour_of(now);
    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    let ids: Vec<String> = bots.iter().map(|bot| bot.profile_id.clone()).collect();
    let mut busy: IndexSet<String> = tx.presence_in_series(&ids).await?.into_iter().collect();
    busy.extend(tx.battlegrounds_playing(&ids).await?);
    let ratings = tx.battlegrounds_ratings_of(&ids).await?;
    tx.commit().await?;
    let ratings: IndexMap<&str, _> = ratings.iter().map(|row| (row.profile_id.as_str(), row)).collect();
    Ok(bots
        .iter()
        .filter(|bot| bot.retired_at.is_none() && bot.in_match_id.is_none())
        .filter(|bot| !busy.contains(&bot.profile_id) && app.seats.of(&bot.profile_id).is_none())
        .map(|bot| {
            let row = ratings.get(bot.profile_id.as_str());
            Idle {
                bot: FreeBot {
                    profile_id: bot.profile_id.clone(),
                    rating: row.map_or(START_GLICKO.rating, |row| row.glicko.rating),
                    on_schedule: on_schedule(bot, hour),
                    last_game_at: row.and_then(|row| row.last_game_at),
                },
                // `bots.strength` is an index, and a lobby's strengths count from 1.
                strength: bot.strength + 1,
            }
        })
        .collect())
}

/// Takes these tickets out of the queue, those `still` holds of just before the write (R9574000), under the seat
/// epoch's fence (R1523000): a server a newer one has fenced leaves them to that one's sweep.
async fn expel(
    app: &App,
    tickets: &[BgTicketRow],
    why: &'static str,
    still: impl Fn(&BgTicketRow) -> bool,
) -> Result<(), StoreError> {
    if tickets.is_empty() {
        return Ok(());
    }
    let dropped = one_tx!(app.db, |t| {
        t.seats_fence(app.seats.epoch()).await?;
        let gone: Vec<&BgTicketRow> = tickets.iter().filter(|ticket| still(ticket)).collect();
        let ids: Vec<String> = gone.iter().map(|ticket| ticket.id.clone()).collect();
        t.battlegrounds_tickets_take(&ids).await?;
        gone
    });
    match dropped {
        Ok(gone) => {
            for ticket in gone {
                app.queue_presence.forget(&ticket.profile_id);
                tracing::info!(event = "battlegrounds.expelled", profileId = %ticket.profile_id, why = why);
            }
            Ok(())
        }
        Err(StoreError::Fenced) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Who waits, and may start now, the oldest first, and their names.
async fn read_queue(app: &App, now: i64) -> Result<(Vec<BgTicketRow>, IndexMap<String, String>), StoreError> {
    let mut tx = app.db.begin(None).await?;
    let queued = tx.battlegrounds_tickets().await?;
    if queued.is_empty() {
        tx.commit().await?;
        return Ok((queued, IndexMap::new()));
    }
    let owners: Vec<String> = queued.iter().map(|ticket| ticket.profile_id.clone()).collect();
    let mut busy: IndexSet<String> = tx.profiles_in_match(&owners).await?.into_iter().collect();
    busy.extend(tx.presence_in_series(&owners).await?);
    busy.extend(tx.presence_in_duos(&owners).await?.into_keys());
    busy.extend(tx.battlegrounds_playing(&owners).await?);
    let names: IndexMap<String, String> = tx
        .profiles_get_many(&owners)
        .await?
        .iter()
        .filter(|profile| profile.status == ProfileStatus::Active)
        .map(|profile| (profile.id.clone(), profile.username()))
        .collect();
    tx.commit().await?;

    // R897000, R9574000, as the card queue has it: nobody unheard of is seated, and none is dropped before this
    // server has listened for a whole window (R8775000).
    let silent = |ticket: &BgTicketRow| {
        app.queue_presence
            .stale(&ticket.profile_id, ticket.enqueued_at, now)
    };
    let (barred, free): (Vec<_>, Vec<_>) = queued
        .into_iter()
        .partition(|ticket| busy.contains(&ticket.profile_id) || !names.contains_key(&ticket.profile_id));
    let (quiet, ready): (Vec<_>, Vec<_>) = free.into_iter().partition(silent);
    expel(app, &barred, "may not play", |_| true).await?;
    if app.queue_presence.expiry_due(now) {
        expel(app, &quiet, "silent", silent).await?;
    }
    Ok((ready, names))
}

/// Starts one lobby of these tickets and bots, their seats shuffled: a view lists the seats in order, so bots
/// always last would be marked (BG1). A start that fails leaves its tickets for the next sweep. Answers whether there
/// is room for more games: false at the cap on live ones (R9258005).
async fn start(app: &Arc<App>, tickets: &[BgTicketRow], people: Vec<Player>, bots: Vec<Player>) -> bool {
    let seats = [people, bots].concat();
    let players = Rng::new(&system_ids.seed(), 0).shuffle(&seats);
    let ids: Vec<String> = tickets.iter().map(|ticket| ticket.id.clone()).collect();
    let input = Start {
        players,
        ranked: true,
        tickets: ids,
        lobby: None,
    };
    match run_start(app, input, |taken| in_game(&taken.seat)).await {
        Ok(Started::ServerFull) => return false,
        Ok(Started::Game(_)) => {
            for ticket in tickets {
                app.queue_presence.forget(&ticket.profile_id);
            }
        }
        // Another sweep started one of them, or its owner left.
        Ok(Started::TicketGone) => {}
        Err(error) => tracing::warn!(event = "battlegrounds.start_failed", message = %error.message),
    }
    true
}

/// Empties the queue of a mode that has closed: no route shows or cancels its tickets then, and one left would
/// hold its owner out of the card queue, or seat them the day the mode opens again.
async fn empty(app: &App) -> Result<(), StoreError> {
    let held = one_tx!(app.db, |t| t.battlegrounds_tickets().await?)?;
    expel(app, &held, "closed", |_| true).await
}

/// One pass over the queue: every lobby of people there is, then, with `LADDER_BOTS` on, one filled with bots for
/// each ticket still there past its fallback time (R1453), the oldest first. While the mode is closed it only
/// empties the queue, and at the cap on live games every ticket waits for a later pass.
pub async fn sweep(app: &Arc<App>) -> Result<(), ApiError> {
    if !is_open(app) {
        return Ok(empty(app).await?);
    }
    let now = now_ms();
    let (mut tickets, names) = read_queue(app, now).await?;
    let waiting = |tickets: &[BgTicketRow]| -> Vec<Waiting> {
        tickets
            .iter()
            .map(|ticket| Waiting {
                rating: ticket.rating,
                reach: rating_window((now - ticket.enqueued_at) as f64 / MS_PER_SECOND as f64),
            })
            .collect()
    };
    let seated = |tickets: &[BgTicketRow]| -> Vec<Player> {
        tickets
            .iter()
            .map(|ticket| Player::Person {
                profile_id: ticket.profile_id.clone(),
                name: names.get(&ticket.profile_id).cloned().unwrap_or_default(),
            })
            .collect()
    };
    // Those who start, or were tried, are out of this pass.
    let take = |tickets: &mut Vec<BgTicketRow>, members: &[usize]| -> Vec<BgTicketRow> {
        let taken: Vec<BgTicketRow> = members.iter().map(|at| tickets[*at].clone()).collect();
        tickets.retain(|ticket| taken.iter().all(|one| one.id != ticket.id));
        taken
    };
    while let Some(members) = form_lobby(&waiting(&tickets)) {
        let lobby = take(&mut tickets, &members);
        if !start(app, &lobby, seated(&lobby), Vec::new()).await {
            return Ok(());
        }
    }

    let told = registry(app).e2e.get().fill_ms;
    let due = |ticket: &BgTicketRow| {
        now - ticket.enqueued_at >= told.unwrap_or(fallback_seconds(&ticket.id) * MS_PER_SECOND)
    };
    if !(app.env.ladder_bots || told.is_some()) || !tickets.iter().any(due) {
        return Ok(());
    }
    let mut idle = idle_bots(app, now).await?;
    let mut at = 0;
    while at < tickets.len() {
        let members = company(&waiting(&tickets), at);
        let rating = members.iter().map(|at| tickets[*at].rating).sum::<f64>() / members.len() as f64;
        let bots: Vec<FreeBot> = idle.iter().map(|idle| idle.bot.clone()).collect();
        let mut rng = Rng::new(&system_ids.seed(), 0);
        let chosen = due(&tickets[at])
            .then(|| choose_bots(&bots, rating, BG_SEATS_MAX - members.len(), &mut rng))
            .flatten();
        // Not its time yet, or too few bots: it waits.
        let Some(chosen) = chosen else {
            at += 1;
            continue;
        };
        let ids: Vec<&str> = chosen.iter().map(|at| bots[*at].profile_id.as_str()).collect();
        let bot_names = one_tx!(app.db, |t| usernames_of(&mut t, ids.iter().copied()).await?)?;
        let fill = chosen
            .iter()
            .map(|at| Player::Bot {
                profile_id: Some(bots[*at].profile_id.clone()),
                name: bot_names.get(&bots[*at].profile_id).cloned().unwrap_or_default(),
                strength: idle[*at].strength,
            })
            .collect();
        let lobby = take(&mut tickets, &members);
        // A member may have stood before this place.
        at = 0;
        if !start(app, &lobby, seated(&lobby), fill).await {
            return Ok(());
        }
        idle.retain(|idle| !ids.contains(&idle.bot.profile_id.as_str()));
    }
    Ok(())
}
