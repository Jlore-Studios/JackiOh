//! Bots meeting people on the server (SPEC §9.14, Meeting people and Ranked, #7862): the pure rules are
//! `jackioh_shared::bot_people`; this module reads and writes `people_store`'s rows.
//!
//! - [`post_queue`], [`delete_queue`], [`get_queue`]: a token's ticket in the ranked (`play:ranked`) or
//!   unranked (`play:casual`) queue, behind the entry bar (R7862000). Its ticket is its account's one ticket,
//!   in `public.tickets` with its terms in `queue_ticket_terms`, so the account holds one human-facing game at a
//!   time, its person's included (R7862002); `api::queue::try_pair` pairs it through [`people_tickets`]
//!   (R7862001, R7862003).
//! - [`seat_binding`]: the token that drives an account's seat (R7862009), which the seat check reads.
//! - The token's own ladder (R7862004): [`token_standings`] beside people's, [`get_rank`] its own row.
//! - [`post_challenge`]: a friend's challenge from a token (R7862008).
//! - [`post_report`]: Report bot (R7862007).

use std::sync::Arc;

use indexmap::IndexMap;
use jackioh_shared::bot_api::{BotApiPeopleTicket, BotApiRank, BotBadge};
use jackioh_shared::bot_arena::{ARENA_START, ArenaTicketStatus};
use jackioh_shared::bot_conduct::{BotPlayMode, BotStanding, admits};
use jackioh_shared::bot_people::{
    MATCH_PLAYER_BOTS_GROUP, MATCH_PLAYER_BOTS_KEY, PeopleQueue, PeopleTicket, ReportCase, entry_refusal,
    report_refusal,
};
use jackioh_shared::ranked::board::SeasonStanding;
use jackioh_shared::ranked::board::standings_of;
use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO};
use jackioh_shared::ranked::ladder::{Ladder, jlorious_floor, jlorious_order};
use serde_json::json;

use super::people_store::{BotReportRow, PeopleSeatKind, PeopleSeatRow, PeopleStanding, QueueTerms};
use super::store::BotToken;
use crate::api::decks::TicketChoice;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, caller_of, ok_of, rate_limited};
use crate::app::{App, now_ms};
use crate::db::store::{
    PlayerSettingValue, Profile, ProfileKind, QueueMode, StoreError, Ticket, TicketStatus, Tx, ladder_of_mode,
};
use crate::device_accounts::is_visitor;

/// R7862000: refuses a token below the entry bar with 403 `bot_forbidden` (a refusal its hour counts,
/// R7860010).
pub async fn entry_check(app: &App, token_id: &str) -> Result<(), ApiError> {
    let now = now_ms();
    let Some((standing, _)) = super::conduct::admission(app, token_id, now).await? else {
        return Err(super::token_refused());
    };
    let mut tx = app.db.begin(None).await?;
    let arena = tx.bot_arena_ratings_get(token_id).await?;
    tx.commit().await?;
    let games = arena
        .as_ref()
        .map_or(0, |row| u32::try_from(row.games).unwrap_or(0));
    let rating = arena.map_or(ARENA_START.rating, |row| row.glicko.rating);
    match entry_refusal(standing, games, rating) {
        None => Ok(()),
        Some(reason) => {
            app.bot_tally.note_refusal(token_id, now);
            Err(super::bot_forbidden(reason))
        }
    }
}

/// R7862004: a token's hidden rating on `ladder`; a new player's with no row.
pub async fn token_glicko(tx: &mut Tx<'_>, token_id: &str, ladder: Ladder) -> Result<Glicko, StoreError> {
    Ok(tx
        .bot_people_rating_get(token_id, ladder)
        .await?
        .map_or(START_GLICKO, |row| row.glicko))
}

// ---- The queues ----

fn queue_of(terms: &QueueTerms) -> PeopleQueue {
    if terms.ranked {
        PeopleQueue::Ranked
    } else {
        PeopleQueue::Casual
    }
}

/// What a token's ticket answers: its newest, with the match or series it became.
async fn ticket_view(app: &App, owner_id: &str, token_id: &str) -> Result<BotApiPeopleTicket, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let terms = tx.queue_terms_latest_for_token(token_id).await?;
    let ticket = match &terms {
        Some(terms) => tx.tickets_get(&terms.ticket_id).await?,
        None => None,
    };
    let series_id = match &ticket {
        Some(ticket) if ticket.status == TicketStatus::Matched && ticket.mode == QueueMode::Bo3 => {
            tx.series_active_for(owner_id).await?.map(|series| series.id)
        }
        _ => None,
    };
    tx.commit().await?;
    let status = match ticket.as_ref().map(|ticket| ticket.status) {
        None => ArenaTicketStatus::None,
        Some(TicketStatus::Open) => ArenaTicketStatus::Open,
        Some(TicketStatus::Matched) => ArenaTicketStatus::Matched,
        Some(_) => ArenaTicketStatus::Cancelled,
    };
    Ok(BotApiPeopleTicket {
        ticket_id: ticket.as_ref().map(|ticket| ticket.id.clone()),
        queue: terms.as_ref().map(queue_of),
        status,
        match_id: ticket
            .as_ref()
            .filter(|ticket| ticket.mode != QueueMode::Bo3)
            .and_then(|ticket| ticket.match_id.clone()),
        series_id,
    })
}

/// `POST /api/bot/v1/ranked/queue` (`play:ranked`) and `POST /api/bot/v1/casual/queue` (`play:casual`): the
/// queue's own body (`mode` and its deck, trio or lean, §9.5). R7862000: 403 `bot_forbidden` below the
/// entry bar; R7862002: 409 when its account is in a game or queued, its person's included. The sweep this
/// runs may pair it at once.
pub async fn post_queue(app: &Arc<App>, req: Req, queue: PeopleQueue) -> ApiResult {
    let (owner_id, token_id) = super::token_of(&req)?;
    entry_check(app, &token_id).await?;
    let profile = caller_of(&req)?.profile.clone();
    let choice = TicketChoice::Mode(crate::api::decks::read_mode_choice(app, &req.body)?);
    let terms = crate::api::queue::TicketTerms {
        ranked: queue.ranked(),
        token_id: Some(token_id.clone()),
        ip_hash: Some(req.address.clone()),
    };
    // R9028000: the join is the token's request. Heard before the insert, as a person's request is, so no
    // sweep judges the new ticket by an older entry.
    // R9574000: and in flight until it is answered, however long the sweep it waits for takes.
    app.queue_presence.touch(&token_id, now_ms());
    let _hold = app.queue_presence.hold(&token_id);
    crate::api::queue::enqueue_ticket(app, &profile, &choice, None, None, &terms).await?;
    // R9573000: whatever the sweep did, or still does, the ticket's own row answers.
    crate::api::queue::sweep_for_join::<crate::api::queue::CardQueue>(app).await;
    ok_of(&ticket_view(app, &owner_id, &token_id).await?)
}

/// `GET /api/bot/v1/queue` (`account:read`): the token's newest human-facing ticket, `status` `none` for none.
/// A read keeps an open ticket alive, as a person's account read does (R897000), and only the token's own
/// reads do (R9028000), from the token's lookup until the answer (R9574000).
pub async fn get_queue(app: &Arc<App>, req: Req) -> ApiResult {
    let (owner_id, token_id) = super::token_of(&req)?;
    let hold = app.queue_presence.hold(&token_id);
    let view = ticket_view(app, &owner_id, &token_id).await?;
    if view.status == ArenaTicketStatus::Open {
        drop(hold);
    } else {
        hold.end_unheard();
    }
    ok_of(&view)
}

/// `DELETE /api/bot/v1/ranked/queue` and `.../casual/queue`: leaves that queue. A ticket it cancels counts
/// toward the token's queue churn (R7860010), one a pairing claimed first does not (R9565000); its person's
/// ticket is never touched.
pub async fn delete_queue(app: &Arc<App>, req: Req, queue: PeopleQueue) -> ApiResult {
    let (owner_id, token_id) = super::token_of(&req)?;
    let mut tx = app.db.begin(Some(&owner_id)).await?;
    let open = tx.tickets_open_for_profile(&owner_id).await?;
    let terms = match &open {
        Some(ticket) => tx.queue_terms_of(std::slice::from_ref(&ticket.id)).await?,
        None => Vec::new(),
    };
    let mine = open.filter(|_| {
        terms.first().is_some_and(|terms| {
            terms.token_id.as_deref() == Some(token_id.as_str()) && queue_of(terms) == queue
        })
    });
    let closed = match &mine {
        Some(ticket) => tx.tickets_cancel(&ticket.id, now_ms()).await?,
        None => false,
    };
    tx.commit().await?;
    // R9565000: a ticket a pairing claimed after the read was not closed: its holds and presence stay, and
    // the leave counts no churn.
    if let Some(ticket) = mine.filter(|_| closed) {
        crate::api::queue::forget_e2e_holds(&ticket.id);
        app.queue_presence.forget(&token_id);
        app.bot_tally.note_queue_churn(&token_id, now_ms());
    }
    ok_of(&ticket_view(app, &owner_id, &token_id).await?)
}

/// R7862003: whether a person's settings hold `matchPlayerBots` on.
fn opted_in(settings: Option<&crate::db::store::PlayerSettingsRow>) -> bool {
    settings
        .and_then(|row| row.groups.get(MATCH_PLAYER_BOTS_GROUP))
        .and_then(|group| group.values.get(MATCH_PLAYER_BOTS_KEY))
        .is_some_and(|value| matches!(value, PlayerSettingValue::Bool(true)))
}

/// R8774000, R9208000: whether the seat check would let `token` play a person at `now`: what pairing asks of a
/// queued ticket's token and a join of a challenge's.
pub(crate) fn plays_people(token: &BotToken, now: i64) -> bool {
    token.is_live(now)
        && BotStanding::parse(&token.standing)
            .is_some_and(|standing| admits(standing, BotPlayMode::Human, 0).is_ok())
}

/// R7862001, R7862003: what pairing reads of each open ticket: its queue and token, the addresses that link
/// its account to a token's, and its person's opt-in. `terms` are the sweep's read of the tickets' rows,
/// which may hold some of tickets no longer in `open`. The addresses and opt-ins are read only when a
/// token's ticket is open, and whether a person is a visitor (R10418000) only when theirs is in Casual.
///
/// R8774000: a token's ticket its token can no longer play has no entry, and the sweep cancels it. R10418001:
/// nor has a visitor's while `GUEST_PLAY` is off, when no socket would take them to the game. Every other
/// ticket of `open` has one.
pub async fn people_tickets(
    app: &App,
    open: &[Ticket],
    terms: &[QueueTerms],
) -> Result<IndexMap<String, PeopleTicket>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let any_token = terms
        .iter()
        .any(|terms| terms.token_id.is_some() && open.iter().any(|ticket| ticket.id == terms.ticket_id));
    // One read of every owner's tokens, not one per ticket.
    let mut owners: Vec<String> = Vec::new();
    if any_token {
        for ticket in open {
            if !owners.contains(&ticket.profile_id) {
                owners.push(ticket.profile_id.clone());
            }
        }
    }
    let tokens_of = tx.bot_tokens_list_of(&owners).await?;
    let casual: Vec<String> = open
        .iter()
        .filter(|ticket| {
            terms
                .iter()
                .any(|terms| terms.ticket_id == ticket.id && !terms.ranked && terms.token_id.is_none())
        })
        .map(|ticket| ticket.profile_id.clone())
        .collect();
    let mut visitors: Vec<Profile> = Vec::new();
    if !casual.is_empty() {
        visitors = tx.profiles_get_many(&casual).await?;
        visitors.retain(is_visitor);
        // R10417003: a restarted server has met none of them yet, and the cap counts only those it has.
        app.seats.note_devices(
            visitors
                .iter()
                .filter(|profile| profile.kind == ProfileKind::Device)
                .map(|profile| profile.id.as_str()),
        );
    }
    let now = now_ms();
    let mut tickets = IndexMap::new();
    for ticket in open {
        let held = terms.iter().find(|terms| terms.ticket_id == ticket.id);
        // R8774000: the ticket's own token, never another of its account's.
        if let Some(token_id) = held.and_then(|terms| terms.token_id.as_deref()) {
            let plays = tokens_of
                .get(&ticket.profile_id)
                .into_iter()
                .flatten()
                .any(|token| token.id == token_id && plays_people(token, now));
            if !plays {
                continue;
            }
        }
        let visitor = visitors.iter().any(|profile| profile.id == ticket.profile_id);
        if visitor && !app.env.guest_play {
            continue;
        }
        let ranked = held.is_none_or(|terms| terms.ranked);
        let mut ip_hashes: Vec<String> = Vec::new();
        let mut match_player_bots = false;
        if any_token {
            ip_hashes = tokens_of
                .get(&ticket.profile_id)
                .into_iter()
                .flatten()
                .filter_map(|token| token.last_ip_hash.clone())
                .chain(held.and_then(|terms| terms.ip_hash.clone()))
                .collect();
            ip_hashes.sort();
            ip_hashes.dedup();
            if !ranked && held.is_none_or(|terms| terms.token_id.is_none()) {
                match_player_bots = opted_in(tx.player_settings_get(&ticket.profile_id).await?.as_ref());
            }
        }
        tickets.insert(
            ticket.id.clone(),
            PeopleTicket {
                owner_id: ticket.profile_id.clone(),
                token_id: held.and_then(|terms| terms.token_id.clone()),
                ip_hashes,
                ranked,
                match_player_bots,
                visitor,
            },
        );
    }
    tx.commit().await?;
    Ok(tickets)
}

/// R7862009: binds each token side of a starting match (or series) to its account's seat, in the start's
/// transaction, so the seat check finds it before any socket can.
pub async fn bind_seats(
    tx: &mut Tx<'_>,
    match_id: Option<&str>,
    series_id: Option<&str>,
    sides: &[(&str, Option<&PeopleTicket>)],
    now: i64,
) -> Result<(), StoreError> {
    for (profile_id, people) in sides {
        let Some(people) = people else {
            continue;
        };
        let Some(token_id) = &people.token_id else {
            continue;
        };
        tx.bot_people_seats_insert(&PeopleSeatRow {
            match_id: match_id.map(str::to_string),
            series_id: series_id.map(str::to_string),
            profile_id: profile_id.to_string(),
            token_id: token_id.clone(),
            kind: if people.ranked {
                PeopleSeatKind::Ranked
            } else {
                PeopleSeatKind::Casual
            },
            created_at: now,
        })
        .await?;
    }
    Ok(())
}

/// R7862009: every token binding of `match_id`, its series' when it is a game of one, in play or over
/// (R8983000: an ended series' game still names the token that played it).
pub async fn bindings_of(tx: &mut Tx<'_>, match_id: &str) -> Result<Vec<PeopleSeatRow>, StoreError> {
    let direct = tx.bot_people_seats_of_match(match_id).await?;
    if !direct.is_empty() {
        return Ok(direct);
    }
    match tx.series_with_game(match_id).await? {
        Some(series) => tx.bot_people_seats_of_series(&series.id).await,
        None => Ok(Vec::new()),
    }
}

/// R7862009: the token that drives `profile_id`'s seat in `match_id`, if any.
pub async fn seat_binding(
    app: &App,
    match_id: &str,
    profile_id: &str,
) -> Result<Option<PeopleSeatRow>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let bound = bindings_of(&mut tx, match_id).await?;
    tx.commit().await?;
    Ok(bound.into_iter().find(|row| row.profile_id == profile_id))
}

/// `GET /api/bot/v1/match` (`account:read`): the match (or series) the token's account is in when this token
/// drives its seat, so a bot finds the game a paired ticket or an accepted challenge started.
pub async fn get_match(app: &Arc<App>, req: Req) -> ApiResult {
    let (owner_id, token_id) = super::token_of(&req)?;
    let mut tx = app.db.begin(Some(&owner_id)).await?;
    let profile = tx.profiles_get_by_id(&owner_id).await?;
    let series = tx.series_active_for(&owner_id).await?;
    let match_id = profile.and_then(|profile| profile.in_match_id);
    let mut found = (None, None);
    if let Some(match_id) = &match_id
        && bindings_of(&mut tx, match_id)
            .await?
            .iter()
            .any(|row| row.profile_id == owner_id && row.token_id == token_id)
    {
        found.0 = Some(match_id.clone());
    }
    if let Some(series) = &series
        && tx
            .bot_people_seats_of_series(&series.id)
            .await?
            .iter()
            .any(|row| row.profile_id == owner_id && row.token_id == token_id)
    {
        found.1 = Some(series.id.clone());
    }
    tx.commit().await?;
    ok_of(&json!({ "matchId": found.0, "seriesId": found.1 }))
}

// ---- The token's ladder ----

/// R7862004: every live token's season row on `ladder` as a standing beside people's (`bot` false: a token
/// counts toward the percentiles and Jlorious as a person does; `banned` its owner's ban, R3290000), and the
/// rows behind them. With `minimum`, only the rows at that ladder position or higher.
pub async fn token_standings(
    tx: &mut Tx<'_>,
    season_id: &str,
    ladder: Ladder,
    minimum: Option<i32>,
) -> Result<(Vec<SeasonStanding>, Vec<PeopleStanding>), StoreError> {
    let rows = tx
        .bot_people_standings(season_id, ladder, now_ms(), minimum)
        .await?;
    let standings = rows
        .iter()
        .map(|row| SeasonStanding {
            rank: row.row.rank.clone(),
            rating: row.rating.unwrap_or(START_GLICKO.rating),
            bot: false,
            hand_set: false,
            banned: row.owner_banned,
        })
        .collect();
    Ok((standings, rows))
}

/// R7862005: the badge of each token among `rows`, by token id: its name and its owner's username.
pub async fn badges_of(
    tx: &mut Tx<'_>,
    rows: &[PeopleStanding],
) -> Result<IndexMap<String, BotBadge>, StoreError> {
    if rows.is_empty() {
        return Ok(IndexMap::new());
    }
    let owners: Vec<String> = rows.iter().map(|row| row.row.profile_id.clone()).collect();
    let usernames = crate::api::ranked::usernames_of(tx, owners.iter().map(String::as_str)).await?;
    Ok(rows
        .iter()
        .map(|row| {
            (
                row.row.rank.profile_id.clone(),
                BotBadge {
                    token_name: row.token_name.clone(),
                    owner_username: usernames.get(&row.row.profile_id).cloned().unwrap_or_default(),
                },
            )
        })
        .collect())
}

/// `GET /api/bot/v1/ranked?ladder=` (`account:read`, R7862004): the token's own season row on the ladder asked
/// for (Constructed when none is), never its hidden rating (R612).
pub async fn get_rank(app: &Arc<App>, req: Req) -> ApiResult {
    use crate::api::ranked::{SeasonDeps, build_season_id};
    let (_, token_id) = super::token_of(&req)?;
    let ladder = match req.query.get("ladder").map(String::as_str) {
        None | Some("constructed") => Ladder::Constructed,
        Some("random") => Ladder::Random,
        Some("jlards") if crate::jlards::is_open(app) => Ladder::Jlards,
        Some(_) => {
            return Err(crate::api::http::bad_request(if crate::jlards::is_open(app) {
                "\"ladder\" is constructed, random or jlards"
            } else {
                "\"ladder\" is constructed or random"
            }));
        }
    };
    let season_id = build_season_id(&SeasonDeps::current());
    let mut tx = app.db.begin(None).await?;
    let mut standings = tx
        .ranked_standings_subset(&season_id, ladder, &[], jlorious_floor())
        .await?;
    let (tokens, _) = token_standings(&mut tx, &season_id, ladder, Some(jlorious_floor())).await?;
    standings.extend(tokens);
    let row = tx.bot_people_rank_get(&season_id, ladder, &token_id).await?;
    tx.commit().await?;
    let jlorious = jlorious_order(&standings_of(&standings, app.env.dev_strict));
    let count = |n: i32| u32::try_from(n).unwrap_or(0);
    let rank = row.map(|row| row.rank);
    ok_of(&BotApiRank {
        token_id: token_id.clone(),
        season: season_id,
        ladder,
        ladder_slot: rank.as_ref().and_then(|rank| rank.ladder),
        floor: rank.as_ref().map_or(0, |rank| rank.floor),
        peak_ladder: rank.as_ref().and_then(|rank| rank.peak_ladder),
        peak_jlorious: rank.as_ref().and_then(|rank| rank.peak_jlorious),
        jlorious: jackioh_shared::ranked::game::position_in(&jlorious, &token_id),
        games: rank.as_ref().map_or(0, |rank| count(rank.games)),
        wins: rank.as_ref().map_or(0, |rank| count(rank.wins)),
        losses: rank.as_ref().map_or(0, |rank| count(rank.losses)),
        draws: rank.as_ref().map_or(0, |rank| count(rank.draws)),
    })
}

/// R2778000: the ladder a token's ranked ticket plays for.
pub fn ladder_of(mode: QueueMode) -> Ladder {
    ladder_of_mode(mode)
}

// ---- Route wrappers ----

/// `POST /api/bot/v1/ranked/queue` (`play:ranked`).
pub async fn post_ranked_queue(app: &Arc<App>, req: Req) -> ApiResult {
    post_queue(app, req, PeopleQueue::Ranked).await
}

/// `POST /api/bot/v1/casual/queue` (`play:casual`).
pub async fn post_casual_queue(app: &Arc<App>, req: Req) -> ApiResult {
    post_queue(app, req, PeopleQueue::Casual).await
}

/// `DELETE /api/bot/v1/ranked/queue` (`play:ranked`).
pub async fn delete_ranked_queue(app: &Arc<App>, req: Req) -> ApiResult {
    delete_queue(app, req, PeopleQueue::Ranked).await
}

/// `DELETE /api/bot/v1/casual/queue` (`play:casual`).
pub async fn delete_casual_queue(app: &Arc<App>, req: Req) -> ApiResult {
    delete_queue(app, req, PeopleQueue::Casual).await
}

/// R7862009: 404 unless this token drives its account's side of series `:id`.
async fn series_check(app: &App, req: &Req) -> Result<(), ApiError> {
    let (owner_id, token_id) = super::token_of(req)?;
    let series_id = req.params.get("id").cloned().unwrap_or_default();
    let mut tx = app.db.begin(None).await?;
    let bound = tx.bot_people_seats_of_series(&series_id).await?;
    tx.commit().await?;
    if bound
        .iter()
        .any(|row| row.profile_id == owner_id && row.token_id == token_id)
    {
        Ok(())
    } else {
        Err(ApiError::new(ApiErrorCode::NotFound, "no such series"))
    }
}

/// `GET /api/bot/v1/series/:id` (`play:ranked`): a Conquest series the token plays, as its account sees it.
pub async fn get_series(app: &Arc<App>, req: Req) -> ApiResult {
    series_check(app, &req).await?;
    crate::api::series::get_series(app, req).await
}

/// `POST /api/bot/v1/series/:id/pick` (`play:ranked`): the token's pick, as a person's (R331).
pub async fn post_series_pick(app: &Arc<App>, req: Req) -> ApiResult {
    series_check(app, &req).await?;
    crate::api::series::pick(app, req).await
}

// ---- Friend challenges ----

/// `POST /api/bot/v1/challenges` (`play:casual`, R7862008): a challenge to one of its owner's friends, as a
/// person's (`{ friendId }` and the room's mode choice), behind the entry bar. Counts in its owner's
/// `CHALLENGES_PER_HOUR`. A token's challenge plays one game: Best of 1 or All Random.
pub async fn post_challenge(app: &Arc<App>, req: Req) -> ApiResult {
    let (_, token_id) = super::token_of(&req)?;
    entry_check(app, &token_id).await?;
    if matches!(
        crate::api::decks::read_mode_choice(app, &req.body)?,
        crate::api::decks::ModeChoiceInput::Bo3 { .. }
    ) {
        return Err(crate::api::http::bad_request(
            "a bot token's challenge plays one game: Best of 1 or All Random",
        ));
    }
    crate::social::challenges::create_as(app, req, Some(token_id)).await
}

// ---- Report bot ----

/// `POST /api/matches/:id/report-bot` (a person's session, R7862007): 204. Only the person who played a bot's
/// automated seat, once its match ended, once per match, `BOT_REPORTS_PER_HOUR` an hour per account (429
/// past it). The report marks the token's game objected, as a block does (R7860008), and reassesses it.
pub async fn post_report(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_of(&req)?.profile.id.clone();
    if !app.bot_api_live {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such match"));
    }
    let match_id = req.params.get("matchId").cloned().unwrap_or_default();
    let now = now_ms();
    let key = crate::api::http::account_key(&me);
    if !app.bot_reports.allow(&key, now) {
        return Err(rate_limited(
            "too many bot reports; try again later",
            app.bot_reports.retry_after_ms(&key, now),
        ));
    }
    let mut tx = app.db.begin(None).await?;
    let row = tx.matches_get(&match_id).await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such match"));
    };
    let finished = tx.results_get_by_match(&match_id).await?.is_some();
    let bound = bindings_of(&mut tx, &match_id).await?;
    let seated = row.players.0 == me || row.players.1 == me;
    let own_token = bound.iter().find(|binding| binding.profile_id == me);
    let other = bound.iter().find(|binding| binding.profile_id != me);
    let mut case = ReportCase {
        seated,
        finished,
        other_automated: other.is_some(),
        own_person: own_token.is_none(),
        reported: false,
    };
    if let Some(reason) = report_refusal(case) {
        tx.commit().await?;
        return Err(ApiError::new(ApiErrorCode::Forbidden, reason));
    }
    let token_id = other.map(|binding| binding.token_id.clone()).unwrap_or_default();
    case.reported = !tx
        .bot_reports_insert(&BotReportRow {
            match_id: match_id.clone(),
            reporter_id: me.clone(),
            token_id: token_id.clone(),
            created_at: now,
        })
        .await?;
    if let Some(reason) = report_refusal(case) {
        tx.commit().await?;
        return Err(ApiError::new(ApiErrorCode::Conflict, reason));
    }
    let objected = tx.bot_conduct_object_match(&token_id, &match_id).await?;
    tx.commit().await?;
    if objected {
        super::conduct::reassess(app, &token_id, now).await;
    }
    crate::api::http::log_info(
        "bot.reported",
        json!({ "matchId": match_id, "reporterProfileId": me, "tokenId": token_id }),
    );
    Ok(crate::social::no_content())
}
