//! Battlegrounds' two queues, ranked (R9257000) and unranked (R10421000): their two routes, and the sweep that starts
//! the lobbies, on an enqueue and on the matchmaker's beat (`api::queue::run_matchmaker`). Who meets whom is
//! `jackioh_shared::ranked::battlegrounds`'s.

use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};

use jackioh_engine::Rng;
use jackioh_run::config::BG_SEATS_MAX;
use jackioh_shared::bots::fallback::{hour_of, on_schedule};
use jackioh_shared::ranked::battlegrounds::{
    FreeBot, Waiting, choose_bots, company, form_lobby, longest_waits,
};
use jackioh_shared::ranked::glicko2::START_GLICKO;

use crate::actor::contracts::one_tx;
use crate::api::collection::caller_profile;
use crate::api::crypto::system_ids;
use crate::api::decks::{assert_free_to_play, seat_refusal};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json};
use crate::api::queue::{
    JoinSweep, QueueSweeps, SweptQueue, already_queued, fallback_seconds, sweep_for_join,
};
use crate::api::ranked::usernames_of;
use crate::app::{App, now_ms};
use crate::battlegrounds::careers::career_bots_in_game;
use crate::battlegrounds::ranked_store::BgTicketRow;
use crate::battlegrounds::registry::registry;
use crate::battlegrounds::{Player, Start, Started, ensure_open, is_open, run_start};
use crate::config::{MS_PER_SECOND, rating_window};
use crate::db::store::{ProfileStatus, StoreError};
use crate::device_accounts::{assert_visitor_agreed, is_visitor, passes_pending, visitor_refused};
use crate::social::profiles_by_id;

/// Both queues, their sweeps shared as the card queue's are (R9573000).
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

/// `POST /api/battlegrounds/queue` `{ranked?}`, ranked unless it says false: `200 { matched, gameId }`. A lobby the
/// ticket completes starts while the request waits, `QUEUE_JOIN_WAIT_MS` at most (R9573000); any other tells its
/// people through `GET /api/auth/me`, whose polls keep a ticket (R897000).
pub async fn post_queue(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let ranked = match req.body.get("ranked") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(ranked)) => *ranked,
        Some(_) => return Err(bad_request("\"ranked\" must be true or false")),
    };
    if ranked && is_visitor(&profile) {
        return Err(visitor_refused(&profile));
    }
    if !ranked && !app.env.guest_play {
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "the unranked queue is not open",
        ));
    }
    assert_visitor_agreed(app, &profile).await?;
    assert_free_to_play(app, &profile.id).await?;
    let held = one_tx!(app.db, |t| {
        t.queue_lock_account(&profile.id).await?;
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
            ranked,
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
    tracing::info!(event = "battlegrounds.queued", profileId = %profile.id, ranked = ranked);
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

/// The ladder bots in no game, with their Battlegrounds ratings, and by profile id their names when they can fill
/// `seats`: a pass that seats nobody reads none.
/// One transaction on purpose, as [`read_queue`]'s is: each more costs three round trips (#10903).
pub(super) async fn idle_bots(
    app: &App,
    now: i64,
    seats: Option<usize>,
) -> Result<(Vec<Idle>, Option<IndexMap<String, String>>), StoreError> {
    let hour = hour_of(now);
    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    let ids: Vec<String> = bots.iter().map(|bot| bot.profile_id.clone()).collect();
    let mut busy: IndexSet<String> = tx.presence_in_series(&ids).await?.into_iter().collect();
    busy.extend(tx.battlegrounds_playing(&ids).await?);
    let ratings = tx.battlegrounds_ratings_of(&ids).await?;
    let ratings: IndexMap<&str, _> = ratings.iter().map(|row| (row.profile_id.as_str(), row)).collect();
    let in_career = career_bots_in_game(app);
    let idle: Vec<Idle> = bots
        .iter()
        .filter(|bot| bot.retired_at.is_none() && bot.in_match_id.is_none())
        .filter(|bot| !busy.contains(&bot.profile_id) && app.seats.of(&bot.profile_id).is_none())
        // R9257002: a bot mid career game sits in no other lobby.
        .filter(|bot| !in_career.contains(bot.profile_id.as_str()))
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
        .collect();
    let names = match seats {
        Some(seats) if idle.len() >= seats => {
            let all = idle.iter().map(|idle| idle.bot.profile_id.as_str());
            Some(usernames_of(&mut tx, all).await?)
        }
        _ => None,
    };
    tx.commit().await?;
    Ok((idle, names))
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

/// Who waits, and may start now, and what a lobby of them needs to know.
#[derive(Default)]
struct Queued {
    /// The oldest first.
    tickets: Vec<BgTicketRow>,
    names: IndexMap<String, String>,
    /// Those of their owners who are visitors (R10418000).
    visitors: IndexSet<String>,
}

impl Queued {
    fn people(&self, tickets: &[BgTicketRow]) -> Vec<Player> {
        tickets
            .iter()
            .map(|ticket| Player::Person {
                profile_id: ticket.profile_id.clone(),
                name: self.names.get(&ticket.profile_id).cloned().unwrap_or_default(),
            })
            .collect()
    }
}

/// One transaction on purpose, not one a read: each more costs three round trips (#10903).
async fn read_queue(app: &App, now: i64) -> Result<Queued, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let queued = tx.battlegrounds_tickets().await?;
    if queued.is_empty() {
        tx.commit().await?;
        return Ok(Queued::default());
    }
    let owners: Vec<String> = queued.iter().map(|ticket| ticket.profile_id.clone()).collect();
    let mut busy: IndexSet<String> = tx.profiles_in_match(&owners).await?.into_iter().collect();
    busy.extend(tx.presence_in_series(&owners).await?);
    busy.extend(tx.presence_in_duos(&owners).await?.into_keys());
    busy.extend(tx.battlegrounds_playing(&owners).await?);
    let profiles = profiles_by_id(&mut tx, &owners).await?;
    tx.commit().await?;

    // R10421000: an unranked ticket is a visitor's too, and nobody's once guest play is off.
    let guests = app.env.guest_play;
    let may_play = |ticket: &BgTicketRow| {
        let owner = profiles.get(&ticket.profile_id);
        (ticket.ranked || guests)
            && !busy.contains(&ticket.profile_id)
            && owner.is_some_and(|owner| {
                owner.status == ProfileStatus::Active || passes_pending(guests, !ticket.ranked, owner.status)
            })
    };
    // R897000, R9574000, as the card queue has it: nobody unheard of is seated, and none is dropped before this
    // server has listened for a whole window (R8775000).
    let silent = |ticket: &BgTicketRow| {
        app.queue_presence
            .stale(&ticket.profile_id, ticket.enqueued_at, now)
    };
    let (free, barred): (Vec<_>, Vec<_>) = queued.into_iter().partition(may_play);
    let (quiet, tickets): (Vec<_>, Vec<_>) = free.into_iter().partition(silent);
    expel(app, &barred, "may not play", |_| true).await?;
    if app.queue_presence.expiry_due(now) {
        expel(app, &quiet, "silent", silent).await?;
    }
    let visitors: IndexSet<String> = profiles
        .values()
        .filter(|profile| is_visitor(profile))
        .map(|profile| profile.id.clone())
        .collect();
    // R10417003: a restarted server has met none of them yet, and the caps count only those it has.
    for visitor in &visitors {
        app.seats.know_visitor(visitor, None);
    }
    Ok(Queued {
        tickets,
        names: profiles
            .values()
            .map(|profile| (profile.id.clone(), profile.username()))
            .collect(),
        visitors,
    })
}

/// Starts one lobby of these tickets and bots, their seats shuffled: a view lists the seats in order, so bots
/// always last would be marked (BG1). A start that fails leaves its tickets for the next sweep. Answers whether there
/// is room for more games: false at the cap on live ones (R9258005).
async fn start(
    app: &Arc<App>,
    ranked: bool,
    tickets: &[BgTicketRow],
    people: Vec<Player>,
    bots: Vec<Player>,
) -> bool {
    let seats = [people, bots].concat();
    let players = Rng::new(&system_ids.seed(), 0).shuffle(&seats);
    let ids: Vec<String> = tickets.iter().map(|ticket| ticket.id.clone()).collect();
    let input = Start {
        players,
        ranked,
        tickets: ids,
        lobby: None,
    };
    match run_start(app, input, |taken| seat_refusal(&taken)).await {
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

/// Empties the queues of a mode that has closed: no route shows or cancels its tickets then, and one left would
/// hold its owner out of the card queue, or seat them the day the mode opens again.
async fn empty(app: &App) -> Result<(), StoreError> {
    let held = one_tx!(app.db, |t| t.battlegrounds_tickets().await?)?;
    expel(app, &held, "closed", |_| true).await
}

/// The ladder bots a pass may still seat, read when it first needs one, their names, and when a ticket is due them.
struct Fill {
    /// Whether bots fill lobbies at all.
    on: bool,
    /// An end-to-end server's own fallback time.
    after_ms: Option<i64>,
    now: i64,
    /// By ticket id, each fallback time drawn this pass.
    fallbacks: IndexMap<String, i64>,
    idle: Option<Vec<Idle>>,
    /// By profile id, of every bot that was idle when first read: one read for all the pass's lobbies.
    names: Option<IndexMap<String, String>>,
}

impl Fill {
    fn new(app: &Arc<App>, now: i64) -> Fill {
        let after_ms = registry(app).e2e.get().fill_ms;
        Fill {
            on: app.env.ladder_bots || after_ms.is_some(),
            after_ms,
            now,
            fallbacks: IndexMap::new(),
            idle: None,
            names: None,
        }
    }

    /// Whether the ticket has waited its fallback time (R1453).
    fn due(&mut self, ticket: &BgTicketRow) -> bool {
        let fallbacks = &mut self.fallbacks;
        let fallback = || {
            *fallbacks
                .entry(ticket.id.clone())
                .or_insert_with(|| fallback_seconds(&ticket.id) * MS_PER_SECOND)
        };
        self.on && self.now - ticket.enqueued_at >= self.after_ms.unwrap_or_else(fallback)
    }

    /// `count` bots about `rating`, or about the lowest rated one free for none; not chosen again this pass. None
    /// when too few are free.
    async fn take(
        &mut self,
        app: &App,
        rating: Option<f64>,
        count: usize,
    ) -> Result<Option<Vec<Player>>, ApiError> {
        if self.idle.is_none() {
            let (idle, names) = idle_bots(app, self.now, Some(count)).await?;
            (self.idle, self.names) = (Some(idle), names);
        }
        let idle = self.idle.get_or_insert_default();
        let bots: Vec<FreeBot> = idle.iter().map(|idle| idle.bot.clone()).collect();
        let lowest = || bots.iter().map(|bot| bot.rating).fold(f64::INFINITY, f64::min);
        let mut rng = Rng::new(&system_ids.seed(), 0);
        let Some(chosen) = choose_bots(&bots, rating.unwrap_or_else(lowest), count, &mut rng) else {
            return Ok(None);
        };
        let ids: Vec<&str> = chosen.iter().map(|at| bots[*at].profile_id.as_str()).collect();
        let names = match &mut self.names {
            Some(names) => names,
            // The first lobby asked for more than were idle, and this one asks for fewer.
            unread => {
                let all = bots.iter().map(|bot| bot.profile_id.as_str());
                unread.insert(one_tx!(app.db, |t| usernames_of(&mut t, all).await?)?)
            }
        };
        let players = chosen
            .iter()
            .map(|at| Player::Bot {
                profile_id: Some(bots[*at].profile_id.clone()),
                name: names.get(&bots[*at].profile_id).cloned().unwrap_or_default(),
                strength: idle[*at].strength,
            })
            .collect();
        idle.retain(|idle| !ids.contains(&idle.bot.profile_id.as_str()));
        Ok(Some(players))
    }
}

/// Takes the tickets at `members` out of the pass: those who start, or were tried.
fn take(tickets: &mut Vec<BgTicketRow>, members: &[usize]) -> Vec<BgTicketRow> {
    let taken: Vec<BgTicketRow> = members.iter().map(|at| tickets[*at].clone()).collect();
    tickets.retain(|ticket| taken.iter().all(|one| one.id != ticket.id));
    taken
}

/// One pass over both queues, the ranked one first: every lobby of people there is, then, with `LADDER_BOTS` on, one
/// filled with bots for each ticket still there past its fallback time (R1453), the oldest first. While the mode is
/// closed it only empties the queues, and at the cap on live games every ticket waits for a later pass.
pub async fn sweep(app: &Arc<App>) -> Result<(), ApiError> {
    if !is_open(app) {
        return Ok(empty(app).await?);
    }
    let now = now_ms();
    let mut queued = read_queue(app, now).await?;
    let (ranked, unranked) = std::mem::take(&mut queued.tickets)
        .into_iter()
        .partition(|ticket| ticket.ranked);
    let mut fill = Fill::new(app, now);
    if sweep_ranked(app, &queued, ranked, &mut fill).await? {
        sweep_unranked(app, &queued, unranked, &mut fill).await?;
    }
    Ok(())
}

/// R9257000. Answers whether there is room for more games, as [`start`] does.
async fn sweep_ranked(
    app: &Arc<App>,
    queued: &Queued,
    mut tickets: Vec<BgTicketRow>,
    fill: &mut Fill,
) -> Result<bool, ApiError> {
    let now = fill.now;
    let waiting = |tickets: &[BgTicketRow]| -> Vec<Waiting> {
        tickets
            .iter()
            .map(|ticket| Waiting {
                rating: ticket.rating,
                reach: rating_window((now - ticket.enqueued_at) as f64 / MS_PER_SECOND as f64),
            })
            .collect()
    };
    while let Some(members) = form_lobby(&waiting(&tickets)) {
        let lobby = take(&mut tickets, &members);
        if !start(app, true, &lobby, queued.people(&lobby), Vec::new()).await {
            return Ok(false);
        }
    }

    let mut at = 0;
    while at < tickets.len() {
        // Not its time yet, or too few bots: it waits.
        if !fill.due(&tickets[at]) {
            at += 1;
            continue;
        }
        let members = company(&waiting(&tickets), at);
        let rating = members.iter().map(|at| tickets[*at].rating).sum::<f64>() / members.len() as f64;
        let Some(bots) = fill.take(app, Some(rating), BG_SEATS_MAX - members.len()).await? else {
            at += 1;
            continue;
        };
        let lobby = take(&mut tickets, &members);
        // A member may have stood before this place.
        at = 0;
        if !start(app, true, &lobby, queued.people(&lobby), bots).await {
            return Ok(false);
        }
    }
    Ok(true)
}

/// R10421001: the longest waits first, whatever the ratings. A visitor with no guest place free (R10639000) is passed
/// over, or the start would be refused to everyone chosen with them.
async fn sweep_unranked(
    app: &Arc<App>,
    queued: &Queued,
    mut tickets: Vec<BgTicketRow>,
    fill: &mut Fill,
) -> Result<(), ApiError> {
    loop {
        let members = longest_waits(tickets.len(), |members| {
            let ids: Vec<&str> = members
                .iter()
                .map(|at| tickets[*at].profile_id.as_str())
                .collect();
            app.seats.have_room_for(&ids)
        });
        let mut bots = Vec::new();
        if members.len() < BG_SEATS_MAX {
            if !members.iter().any(|at| fill.due(&tickets[*at])) {
                return Ok(());
            }
            // A visitor has no rating to be near.
            let rated: Vec<f64> = members
                .iter()
                .map(|at| &tickets[*at])
                .filter(|ticket| !queued.visitors.contains(&ticket.profile_id))
                .map(|ticket| ticket.rating)
                .collect();
            let rating = (!rated.is_empty()).then(|| rated.iter().sum::<f64>() / rated.len() as f64);
            match fill.take(app, rating, BG_SEATS_MAX - members.len()).await? {
                Some(chosen) => bots = chosen,
                None => return Ok(()),
            }
        }
        let lobby = take(&mut tickets, &members);
        if !start(app, false, &lobby, queued.people(&lobby), bots).await {
            return Ok(());
        }
    }
}
