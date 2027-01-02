//! The qualifier and the Bot Arena on the server (SPEC §9.14, #7861): the pure rules are
//! `jackioh_shared::bot_arena`; this module reads and writes `arena_store`'s rows and starts the matches.
//!
//! - [`post_qualify`]: a token on probation plays a server-hosted Best-of-1 qualifier against a house bot at
//!   `BOT_QUALIFY_STRENGTH` (R7861003); [`judge_qualifier`] moves it to Good once its window qualifies
//!   (R7861001, R7861002).
//! - [`post_queue`] and [`delete_queue`]: a qualified token's arena ticket; [`sweep`] pairs tickets
//!   (R7861004, R7861005) or fills a seat with a house bot after `BOT_ARENA_WAIT_MS`, once it has cancelled
//!   each ticket of another catalog version (R8555000).
//! - [`rate_result`]: an arena result moves the tokens' arena ratings only (R7861007), in the result's
//!   transaction; [`pays`] says what the result's pay hook does (R7861008).
//! - [`get_leaderboard`]: the public top `ARENA_LEADERBOARD_SIZE` (R7861009).
//!
//! An arena or qualifier game holds no seat of the owner's account and sets no in-match flag (R7861010): its
//! seats are the token's, bound to it by `bot_arena_matches`, so a person may play while their tokens do.

use std::sync::Arc;

use indexmap::IndexMap;
use jackioh_engine::wire::PlayerId;
use jackioh_shared::bot_api::{
    ArenaLeaderboard, ArenaLeaderboardEntry, BotApiArenaRating, BotApiArenaTicket, BotApiQualifier,
    BotApiQualifierMatch,
};
use jackioh_shared::bot_arena::{
    ARENA_START, ArenaKind, ArenaTicket, ArenaTicketStatus, HouseBot, QualifierProgress, cap_refusal,
    choose_house, day_start, house_glicko, plan_arena, progress_at, qualifier_progress, rate_arena_game,
    shown,
};
use jackioh_shared::bot_conduct::{BotPlayMode, BotStanding, GameConduct, admits};
use jackioh_shared::deck::FrozenDeck;
use jackioh_shared::ranked::glicko2::Glicko;
use serde_json::{Value, json};

use super::arena_store::{ArenaMatchRow, ArenaRatingRow, ArenaSeat, ArenaTicketRow};
use crate::api::decks::{FrozenChoice, ModeChoiceInput, freeze_choice};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, ok_of, rate_limited};
use crate::api::queue::{discard_open, new_seed, new_uuid, seat_coin_p1_first};
use crate::app::{App, now_ms};
use crate::config::{
    ARENA_LEADERBOARD_SIZE, BOT_ARENA_DAY_MS, BOT_CONDUCT_HOUR_MS, BOT_QUALIFY_GAMES, BOT_QUALIFY_STRENGTH,
};
use crate::db::store::{BotRow, MatchSeat, QueueMode, StartMatchInput, StoreError, Tx};
use crate::seats::Seat;

/// The saved deck a qualifier or ticket plays, `{ deckId }`, frozen and checked as a Best-of-1 ticket's is
/// (§9.4, R253).
async fn frozen_deck(app: &App, profile_id: &str, body: &Value) -> Result<FrozenDeck, ApiError> {
    let Some(deck_id) = body.get("deckId").and_then(Value::as_str) else {
        return Err(bad_request(
            "this route needs \"deckId\", the id of one of your decks",
        ));
    };
    let choice = ModeChoiceInput::Bo1 {
        deck_id: deck_id.to_string(),
    };
    match freeze_choice(app, profile_id, &choice).await? {
        FrozenChoice::Bo1 { deck } => Ok(deck),
        _ => Err(ApiError::internal("a Best-of-1 choice froze no deck")),
    }
}

/// R7861006: refuses a new qualifier or arena game for `owner_id` past its concurrency cap (409) or its
/// daily cap (429, until the next UTC day). Run in the account's turn, so two calls cannot both pass.
async fn check_caps(app: &App, owner_id: &str, now: i64) -> Result<(), ApiError> {
    let today = day_start(now);
    let mut tx = app.db.begin(None).await?;
    let held = tx.bot_arena_held(owner_id).await?;
    let started = tx.bot_arena_started_since(owner_id, today).await?;
    tx.commit().await?;
    let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
    match cap_refusal(count(held), count(started)) {
        None => Ok(()),
        Some(reason) if count(held) >= crate::config::BOT_ARENA_CONCURRENT_MAX => {
            Err(ApiError::new(ApiErrorCode::Conflict, reason))
        }
        Some(reason) => Err(rate_limited(reason, today + BOT_ARENA_DAY_MS - now)),
    }
}

/// The house bots free to sit now: in the pool, not retired, in no match, dealt decks for this catalog.
/// The claim checks again, under its lock.
async fn free_house_bots(app: &App) -> Result<Vec<BotRow>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    tx.commit().await?;
    Ok(bots
        .into_iter()
        .filter(|bot| {
            bot.retired_at.is_none()
                && bot.in_match_id.is_none()
                && !bot.decks.is_empty()
                && bot.decks_catalog_version.as_deref() == Some(app.catalog.version.as_str())
        })
        .collect())
}

/// One token's side of a game it is about to start.
#[derive(Clone, Debug)]
struct TokenSide {
    seat: ArenaSeat,
    deck: FrozenDeck,
}

impl TokenSide {
    fn match_seat(&self, player: PlayerId) -> MatchSeat {
        MatchSeat {
            profile_id: self.seat.owner_id.clone(),
            player,
            deck: self.deck.cards.clone(),
            portrait: self.deck.portrait.clone().flatten(),
            deck_slots: self.deck.slots.clone(),
        }
    }
}

/// R7861003, R7861005: starts `kind`'s Best-of-1 between `side` and the house bot `bot`, seated by the
/// seed's coin (R1989000), the bot's deck drawn as a ladder bot's is (`{seed}:bot-deck`). The bot is claimed
/// in one step with the arena row (and `ticket`, if any); `None` when the bot or the ticket was taken
/// meanwhile, so the caller tries the next. A start that fails lets the bot go.
async fn start_house_game(
    app: &Arc<App>,
    kind: ArenaKind,
    side: &TokenSide,
    bot: &BotRow,
    ticket: Option<&str>,
    now: i64,
) -> Result<Option<String>, ApiError> {
    let match_id = new_uuid();
    let seed = new_seed();
    let token_p1 = seat_coin_p1_first(&seed);
    let (token_player, bot_player) = if token_p1 {
        (PlayerId::P1, PlayerId::P2)
    } else {
        (PlayerId::P2, PlayerId::P1)
    };
    let players = if token_p1 {
        (side.seat.owner_id.clone(), bot.profile_id.clone())
    } else {
        (bot.profile_id.clone(), side.seat.owner_id.clone())
    };
    let picked = jackioh_engine::Rng::new(&format!("{seed}:bot-deck"), 0)
        .pick(&bot.decks)
        .cloned()
        .ok_or_else(|| ApiError::internal(format!("bot {} holds no deck", bot.profile_id)))?;
    // R1523000: the house bot's seat, in the ledger before the record; the token's account holds none.
    let Ok(lease) = app
        .seats
        .reserve(&[&bot.profile_id], Seat::Match(match_id.clone()))
    else {
        return Ok(None);
    };
    let row = ArenaMatchRow {
        match_id: match_id.clone(),
        kind,
        seats: if token_p1 {
            (Some(side.seat.clone()), None)
        } else {
            (None, Some(side.seat.clone()))
        },
        house_bot_id: Some(bot.profile_id.clone()),
        created_at: now,
        finished_at: None,
    };
    // R9575000: the claimed arena row names the match to its token before the game starts.
    let _starting = app.matches.starting(&match_id, &[&players.0, &players.1]);
    {
        let mut tx = app.db.begin(None).await?;
        tx.seats_fence(app.seats.epoch()).await?;
        let claimed = tx
            .bots_claim_for_rematch(&bot.profile_id, &players, &match_id, &app.catalog.version, now)
            .await?;
        if !claimed {
            return Ok(None);
        }
        if let Some(ticket) = ticket
            && !tx
                .bot_arena_tickets_claim(&[ticket.to_string()], &match_id, now)
                .await?
        {
            return Ok(None);
        }
        tx.bot_arena_matches_insert(&row, &players, &app.catalog.version)
            .await?;
        tx.commit().await?;
    }
    let token_seat = side.match_seat(token_player);
    let bot_seat = MatchSeat {
        profile_id: bot.profile_id.clone(),
        player: bot_player,
        deck: picked.cards,
        portrait: Some(picked.portrait),
        deck_slots: picked.slots,
    };
    let seats = if token_p1 {
        (token_seat, bot_seat)
    } else {
        (bot_seat, token_seat)
    };
    let started = start(app, &match_id, &seed, seats, (token_p1, !token_p1)).await;
    if let Err(error) = started {
        let cleanup = async {
            let mut tx = app.db.begin(None).await?;
            tx.profiles_clear_in_match(&bot.profile_id, &match_id).await?;
            tx.commit().await?;
            app.seats.release(&bot.profile_id, &Seat::Match(match_id.clone()));
            discard_open(app, &match_id).await
        }
        .await;
        if let Err(cleanup) = cleanup {
            tracing::error!(event = "arena.start_cleanup_failed", matchId = %match_id, message = %cleanup.message);
        }
        return Err(error);
    }
    lease.commit();
    tracing::info!(
        event = "arena.started",
        kind = kind.as_str(),
        matchId = %match_id,
        tokenId = %side.seat.token_id,
        houseBotId = %bot.profile_id,
    );
    Ok(Some(match_id))
}

/// R7861003: every qualifier and arena game is unranked (R604) Best of 1 with no stake, a token driving
/// each `automated` seat (R7859002).
async fn start(
    app: &Arc<App>,
    match_id: &str,
    seed: &str,
    seats: (MatchSeat, MatchSeat),
    automated: (bool, bool),
) -> Result<(), ApiError> {
    app.matches
        .start(
            app,
            StartMatchInput {
                match_id: match_id.to_string(),
                seed: seed.to_string(),
                catalog_version: app.catalog.version.clone(),
                ranked: false,
                seats,
                mode: Some(QueueMode::Bo1),
                stake: None,
                win_rates: None,
                format: None,
                automated,
                jlards_complexity: None,
            },
        )
        .await
}

// ---- The qualifier ----

/// R7861001, R7861002: `token_id`'s qualifier window, its newest `BOT_QUALIFY_GAMES` qualifier games since
/// `since` (its probation's start), newest first.
async fn qualifier_window(
    tx: &mut Tx<'_>,
    token_id: &str,
    since: i64,
) -> Result<Vec<GameConduct>, StoreError> {
    let limit = i64::try_from(BOT_QUALIFY_GAMES).unwrap_or(i64::MAX);
    Ok(tx
        .bot_arena_qualifier_window(token_id, since, limit)
        .await?
        .iter()
        .filter_map(|row| row.game())
        .collect())
}

/// R7861000, R7861001: whether a token on probation since `since` has qualified, judged in the
/// reassessment's transaction.
pub async fn judge_qualifier(tx: &mut Tx<'_>, token_id: &str, since: i64) -> Result<bool, StoreError> {
    Ok(qualifier_progress(&qualifier_window(tx, token_id, since).await?).qualified)
}

/// `POST /api/bot/v1/qualify` (`play:arena`, R7861003): `{ deckId }`. Starts a qualifier against a house bot
/// at `BOT_QUALIFY_STRENGTH`, answering `{ matchId }` to join on `/ws/match`. 403 `bot_forbidden` for a token
/// not on probation, 409 or 429 past the caps (R7861006), 503 with no house bot free.
pub async fn post_qualify(app: &Arc<App>, req: Req) -> ApiResult {
    let (owner_id, token_id) = super::token_of(&req)?;
    super::conduct::admit(app, &token_id, BotPlayMode::Qualifier).await?;
    let deck = frozen_deck(app, &owner_id, &req.body).await?;
    let _turn = app.spends.claim(&owner_id).await?;
    let now = now_ms();
    check_caps(app, &owner_id, now).await?;
    let side = TokenSide {
        seat: ArenaSeat {
            token_id: token_id.clone(),
            owner_id: owner_id.clone(),
        },
        deck,
    };
    // R7861003: the weakest free bot first; its strength in the game is `BOT_QUALIFY_STRENGTH` whatever it is.
    let mut bots = free_house_bots(app).await?;
    bots.sort_by(|a, b| {
        a.strength
            .cmp(&b.strength)
            .then_with(|| a.profile_id.cmp(&b.profile_id))
    });
    for bot in &bots {
        if let Some(match_id) = start_house_game(app, ArenaKind::Qualifier, &side, bot, None, now).await? {
            return ok_of(&BotApiQualifierMatch { match_id });
        }
    }
    Err(ApiError::new(
        ApiErrorCode::Unavailable,
        "no house bot is free for a qualifier; try again shortly",
    ))
}

/// `GET /api/bot/v1/qualify` (`account:read`, R7861001): the token's standing and its qualifier window.
pub async fn get_qualify(app: &Arc<App>, req: Req) -> ApiResult {
    let (_, token_id) = super::token_of(&req)?;
    let now = now_ms();
    super::conduct::admission(app, &token_id, now).await?;
    let mut tx = app.db.begin(None).await?;
    let row = tx
        .bot_standing_get(&token_id)
        .await?
        .ok_or_else(super::token_refused)?;
    let progress = progress_since(&mut tx, &token_id, row.standing, row.standing_since).await?;
    tx.commit().await?;
    ok_of(&BotApiQualifier {
        token_id,
        standing: row.standing,
        progress,
    })
}

/// R7861001, R9412001: `token_id`'s qualifier progress at `standing` over its window since `since` (that
/// standing's start), as `GET /api/bot/v1/qualify` and its person's bots page (R7863000) read it.
pub(crate) async fn progress_since(
    tx: &mut Tx<'_>,
    token_id: &str,
    standing: BotStanding,
    since: i64,
) -> Result<QualifierProgress, StoreError> {
    Ok(progress_at(
        standing,
        &qualifier_window(tx, token_id, since).await?,
    ))
}

/// R7861000: the strength a house bot plays at in `match_id`: `BOT_QUALIFY_STRENGTH` in a qualifier, else
/// its own (`None`). Read by `bots_of`, so a rebuilt actor plays the same bot.
pub async fn house_strength(tx: &mut Tx<'_>, match_id: &str) -> Result<Option<usize>, StoreError> {
    Ok(tx
        .bot_arena_matches_get(match_id)
        .await?
        .filter(|row| row.kind == ArenaKind::Qualifier)
        .map(|_| BOT_QUALIFY_STRENGTH))
}

// ---- The arena queue ----

fn ticket_view(ticket: Option<&ArenaTicketRow>) -> BotApiArenaTicket {
    BotApiArenaTicket {
        ticket_id: ticket.map(|ticket| ticket.id.clone()),
        status: ticket.map_or(ArenaTicketStatus::None, |ticket| ticket.status),
        match_id: ticket.and_then(|ticket| ticket.match_id.clone()),
    }
}

async fn latest_ticket(app: &App, token_id: &str) -> Result<Option<ArenaTicketRow>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let ticket = tx.bot_arena_tickets_latest(token_id).await?;
    tx.commit().await?;
    Ok(ticket)
}

/// R7861004's 409: the token is already queued, and `ticket_id` is the open ticket that holds its place.
fn already_queued(ticket_id: &str) -> ApiError {
    ApiError::with_details(
        ApiErrorCode::AlreadyQueued,
        "this token is already in the arena queue",
        json!({ "ticketId": ticket_id }),
    )
}

/// `POST /api/bot/v1/arena/queue` (`play:arena`, R7861004): `{ deckId }`. Queues the token at its arena
/// rating; the sweep this runs may pair it at once. 403 `bot_forbidden` unless its standing admits the
/// arena (Good or Watch, or Throttled under its hourly cap), 409 `already_queued` with an open ticket, 409 or
/// 429 past the caps (R7861006).
pub async fn post_queue(app: &Arc<App>, req: Req) -> ApiResult {
    let (owner_id, token_id) = super::token_of(&req)?;
    super::conduct::admit(app, &token_id, BotPlayMode::Arena).await?;
    let deck = frozen_deck(app, &owner_id, &req.body).await?;
    let ticket_id = {
        let _turn = app.spends.claim(&owner_id).await?;
        let now = now_ms();
        if let Some(open) = latest_ticket(app, &token_id)
            .await?
            .filter(|ticket| ticket.status == ArenaTicketStatus::Open)
        {
            return Err(already_queued(&open.id));
        }
        check_caps(app, &owner_id, now).await?;
        // `bot_arena_tickets_open_key` is the race-proof half of "not already queued": two overlapping
        // enqueues both pass the read above and one loses the insert here. The transaction is scoped to
        // the insert, so the re-read below runs on a fresh one (a failed Postgres statement aborts its
        // own, and the fake's lock is held per transaction).
        let inserted: Result<String, StoreError> = async {
            let mut tx = app.db.begin(None).await?;
            let rating = tx
                .bot_arena_ratings_get(&token_id)
                .await?
                .map_or(ARENA_START.rating, |row| row.glicko.rating);
            let ticket = ArenaTicketRow {
                id: new_uuid(),
                token_id: token_id.clone(),
                profile_id: owner_id.clone(),
                rating,
                deck,
                catalog_version: app.catalog.version.clone(),
                ip_hash: Some(req.address.clone()),
                enqueued_at: now,
                status: ArenaTicketStatus::Open,
                match_id: None,
                closed_at: None,
            };
            tx.bot_arena_tickets_insert(&ticket).await?;
            tx.commit().await?;
            Ok(ticket.id)
        }
        .await;
        match inserted {
            Ok(ticket_id) => ticket_id,
            Err(error) => {
                // As the person's queue: the loser re-reads, and an open ticket answers the documented
                // 409 with the winner's id; only a genuinely missing ticket is a 500 (R7861004).
                if let Some(open) = latest_ticket(app, &token_id)
                    .await?
                    .filter(|ticket| ticket.status == ArenaTicketStatus::Open)
                {
                    return Err(already_queued(&open.id));
                }
                return Err(ApiError::internal(error.to_string()));
            }
        }
    };
    // As the person's queue (R5418000): the sweep runs on a task of its own, so a cut-off request still
    // leaves each claimed pair started or undone.
    let sweep_app = Arc::clone(app);
    crate::app::spawn_start(app, async move { Box::pin(sweep(&sweep_app, now_ms())).await })
        .await
        .map_err(|error| ApiError::internal(format!("the arena sweep stopped: {error}")))??;
    let ticket = latest_ticket(app, &token_id)
        .await?
        .filter(|ticket| ticket.id == ticket_id);
    ok_of(&ticket_view(ticket.as_ref()))
}

/// `GET /api/bot/v1/arena/queue` (`account:read`): the token's newest ticket, `status` `none` for none.
pub async fn get_queue(app: &Arc<App>, req: Req) -> ApiResult {
    let (_, token_id) = super::token_of(&req)?;
    ok_of(&ticket_view(latest_ticket(app, &token_id).await?.as_ref()))
}

/// `DELETE /api/bot/v1/arena/queue` (`play:arena`, R7861010): leaves the queue. Each ticket it cancels counts
/// one toward the token's queue churn (R7860010); a ticket already matched, or none, is answered as it is.
pub async fn delete_queue(app: &Arc<App>, req: Req) -> ApiResult {
    let (_, token_id) = super::token_of(&req)?;
    let now = now_ms();
    let latest = latest_ticket(app, &token_id).await?;
    if let Some(open) = latest
        .as_ref()
        .filter(|ticket| ticket.status == ArenaTicketStatus::Open)
    {
        let mut tx = app.db.begin(None).await?;
        let cancelled = tx.bot_arena_tickets_cancel(&open.id, now).await?;
        tx.commit().await?;
        if cancelled {
            app.bot_tally.note_queue_churn(&token_id, now);
        }
    }
    ok_of(&ticket_view(latest_ticket(app, &token_id).await?.as_ref()))
}

/// What one sweep did: the matches it started and the tickets it let go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArenaSweep {
    pub started: Vec<String>,
    pub cancelled: Vec<String>,
}

/// R7861004, R7861005: pairs the open tickets at `now` (`plan_arena`), and fills with a house bot each that
/// waited `BOT_ARENA_WAIT_MS` unpaired. A ticket whose token can no longer play the arena (revoked, expired,
/// or a standing that refuses it) is cancelled first. The claims are single-shot, so sweeps may overlap.
/// R8555000: a ticket taken under another catalog version is cancelled before either, under the seat fence.
pub async fn sweep(app: &Arc<App>, now: i64) -> Result<ArenaSweep, ApiError> {
    let mut report = ArenaSweep::default();
    if !app.bot_api_live {
        return Ok(report);
    }
    let mut tx = app.db.begin(None).await?;
    let listed = tx.bot_arena_tickets_open().await?;
    // R8555000: a ticket that waited through a card patch never pairs here, even when its cancel is fenced.
    let (open, outdated): (Vec<ArenaTicketRow>, Vec<ArenaTicketRow>) = listed
        .into_iter()
        .partition(|ticket| ticket.catalog_version == app.catalog.version);
    // R7861004: each owner's tokens' last addresses, which link two owners' tickets as one cluster.
    let mut owner_ids: Vec<String> = Vec::new();
    for ticket in &open {
        if !owner_ids.contains(&ticket.profile_id) {
            owner_ids.push(ticket.profile_id.clone());
        }
    }
    let owners = tx.bot_tokens_list_of(&owner_ids).await?;
    // R7860017: a throttled token's hour may have filled since it queued; no other standing counts its games.
    let mut hour_games: IndexMap<String, u32> = IndexMap::new();
    for ticket in &open {
        let throttled = owners.get(&ticket.profile_id).into_iter().flatten().any(|token| {
            token.id == ticket.token_id && BotStanding::parse(&token.standing) == Some(BotStanding::Throttled)
        });
        if throttled {
            let games = tx
                .bot_conduct_arena_since(&ticket.token_id, now - BOT_CONDUCT_HOUR_MS)
                .await?;
            hour_games.insert(ticket.token_id.clone(), u32::try_from(games).unwrap_or(u32::MAX));
        }
    }
    tx.commit().await?;
    for ticket in &outdated {
        if cancel_outdated(app, ticket, now).await? {
            report.cancelled.push(ticket.id.clone());
        }
    }
    let tokens_of = |owner: &str| owners.get(owner).map(Vec::as_slice).unwrap_or(&[]);
    let mut tickets: Vec<ArenaTicket> = Vec::new();
    for ticket in &open {
        let token = tokens_of(&ticket.profile_id)
            .iter()
            .find(|token| token.id == ticket.token_id);
        let games = hour_games.get(&ticket.token_id).copied().unwrap_or(0);
        let plays = token.is_some_and(|token| {
            token.is_live(now)
                && BotStanding::parse(&token.standing)
                    .is_some_and(|standing| admits(standing, BotPlayMode::Arena, games).is_ok())
        });
        if !plays {
            let mut tx = app.db.begin(None).await?;
            if tx.bot_arena_tickets_cancel(&ticket.id, now).await? {
                report.cancelled.push(ticket.id.clone());
            }
            tx.commit().await?;
            continue;
        }
        let mut ip_hashes: Vec<String> = tokens_of(&ticket.profile_id)
            .iter()
            .filter_map(|token| token.last_ip_hash.clone())
            .chain(ticket.ip_hash.clone())
            .collect();
        ip_hashes.sort();
        ip_hashes.dedup();
        tickets.push(ArenaTicket {
            id: ticket.id.clone(),
            token_id: ticket.token_id.clone(),
            owner_id: ticket.profile_id.clone(),
            ip_hashes,
            rating: ticket.rating,
            enqueued_at: ticket.enqueued_at,
        });
    }
    let plan = plan_arena(&tickets, now);
    let row_of = |id: &str| open.iter().find(|ticket| ticket.id == id);
    let side_of = |ticket: &ArenaTicketRow| TokenSide {
        seat: ArenaSeat {
            token_id: ticket.token_id.clone(),
            owner_id: ticket.profile_id.clone(),
        },
        deck: ticket.deck.clone(),
    };
    for (older, younger) in &plan.pairs {
        let (Some(older), Some(younger)) = (row_of(older), row_of(younger)) else {
            continue;
        };
        match start_pair(
            app,
            (&side_of(older), &older.id),
            (&side_of(younger), &younger.id),
            now,
        )
        .await
        {
            Ok(Some(match_id)) => report.started.push(match_id),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(event = "arena.pair_failed", message = %error.message);
            }
        }
    }
    if plan.house.is_empty() {
        return Ok(report);
    }
    let mut free = free_house_bots(app).await?;
    for id in &plan.house {
        let Some(ticket) = row_of(id) else {
            continue;
        };
        let side = side_of(ticket);
        // R7861005: the free house bot rated nearest the ticket; one taken meanwhile gives way to the next.
        while !free.is_empty() {
            let candidates: Vec<HouseBot> = free
                .iter()
                .map(|bot| HouseBot {
                    id: bot.profile_id.clone(),
                    strength: bot.strength,
                })
                .collect();
            let Some(chosen) = choose_house(&candidates, ticket.rating).map(|bot| bot.id.clone()) else {
                break;
            };
            let at = free
                .iter()
                .position(|bot| bot.profile_id == chosen)
                .unwrap_or_default();
            let bot = free.remove(at);
            match start_house_game(app, ArenaKind::Arena, &side, &bot, Some(&ticket.id), now).await {
                Ok(Some(match_id)) => {
                    report.started.push(match_id);
                    break;
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(event = "arena.house_failed", ticket = %ticket.id, message = %error.message);
                    break;
                }
            }
        }
    }
    Ok(report)
}

/// R8555000: cancels `ticket`, taken under another catalog version, under the seat epoch's fence (R1523000), as
/// the player queue's catalog cancel is (R5159000, R6313000): a draining older server cancels nothing and
/// leaves the ticket to the newer one's sweep (`false`). Counted as no churn, so the token is not charged.
async fn cancel_outdated(app: &App, ticket: &ArenaTicketRow, now: i64) -> Result<bool, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let cancelled: Result<bool, StoreError> = async {
        tx.seats_fence(app.seats.epoch()).await?;
        tx.bot_arena_tickets_cancel(&ticket.id, now).await
    }
    .await;
    match cancelled {
        Ok(cancelled) => {
            tx.commit().await?;
            if cancelled {
                tracing::info!(
                    event = "arena.catalog_changed",
                    ticketId = %ticket.id,
                    tokenId = %ticket.token_id,
                    catalogVersion = %ticket.catalog_version,
                );
            }
            Ok(cancelled)
        }
        Err(StoreError::Fenced) => Ok(false),
        Err(error) => Err(error),
    }
}

/// R7861004: starts the arena game of two tickets the plan paired, the older side seated by the seed's coin
/// (R1989000). Both tickets are claimed with the arena row in one step; `None` when either was taken.
async fn start_pair(
    app: &Arc<App>,
    older: (&TokenSide, &str),
    younger: (&TokenSide, &str),
    now: i64,
) -> Result<Option<String>, ApiError> {
    let match_id = new_uuid();
    let seed = new_seed();
    let (p1, p2) = if seat_coin_p1_first(&seed) {
        (older.0, younger.0)
    } else {
        (younger.0, older.0)
    };
    let players = (p1.seat.owner_id.clone(), p2.seat.owner_id.clone());
    let row = ArenaMatchRow {
        match_id: match_id.clone(),
        kind: ArenaKind::Arena,
        seats: (Some(p1.seat.clone()), Some(p2.seat.clone())),
        house_bot_id: None,
        created_at: now,
        finished_at: None,
    };
    // R9575000: the claimed arena row names the match to its token before the game starts.
    let _starting = app.matches.starting(&match_id, &[&players.0, &players.1]);
    {
        let mut tx = app.db.begin(None).await?;
        let ids = [older.1.to_string(), younger.1.to_string()];
        if !tx.bot_arena_tickets_claim(&ids, &match_id, now).await? {
            return Ok(None);
        }
        tx.bot_arena_matches_insert(&row, &players, &app.catalog.version)
            .await?;
        tx.commit().await?;
    }
    let seats = (p1.match_seat(PlayerId::P1), p2.match_seat(PlayerId::P2));
    if let Err(error) = start(app, &match_id, &seed, seats, (true, true)).await {
        if let Err(cleanup) = discard_open(app, &match_id).await {
            tracing::error!(event = "arena.start_cleanup_failed", matchId = %match_id, message = %cleanup.message);
        }
        return Err(error);
    }
    tracing::info!(
        event = "arena.started",
        kind = "arena",
        matchId = %match_id,
        tokens = ?[&p1.seat.token_id, &p2.seat.token_id],
    );
    Ok(Some(match_id))
}

// ---- Results ----

/// R7861008: whether an arena or qualifier result pays: a qualifier pays nothing, an arena game pays its
/// token's account at the unranked rate, under the account's one daily cap (`JLORE_GAMES_DAILY_CAP`).
pub fn pays(arena: Option<&ArenaMatchRow>) -> bool {
    arena.is_none_or(|row| row.kind == ArenaKind::Arena)
}

fn record(row: &mut ArenaRatingRow, glicko: Glicko, won: Option<bool>, at: i64) {
    row.glicko = glicko;
    row.games = row.games.saturating_add(1);
    match won {
        Some(true) => row.wins = row.wins.saturating_add(1),
        Some(false) => row.losses = row.losses.saturating_add(1),
        None => row.draws = row.draws.saturating_add(1),
    }
    row.updated_at = at;
}

/// R7861007: rates an arena result on the arena's own ladder, in the result's transaction: each token side
/// against the other's rating from before the game, a house side at its fixed `house_glicko`, which no game
/// writes. `winner` is the winning account (`None` for a draw). A qualifier, or a result the server
/// recorded unrated (the reaper's ceiling draw), moves nothing. No human rating is read or written.
pub async fn rate_result(
    tx: &mut Tx<'_>,
    arena: &ArenaMatchRow,
    winner: Option<&str>,
    at: i64,
) -> Result<(), StoreError> {
    if arena.kind != ArenaKind::Arena {
        return Ok(());
    }
    let house = match &arena.house_bot_id {
        Some(bot_id) => tx
            .bots_get_many(std::slice::from_ref(bot_id))
            .await?
            .first()
            .map(|bot| house_glicko(bot.strength)),
        None => None,
    };
    let mut rows: Vec<Option<ArenaRatingRow>> = Vec::new();
    for seat in [&arena.seats.0, &arena.seats.1] {
        rows.push(match seat {
            Some(seat) => Some(
                tx.bot_arena_ratings_get(&seat.token_id)
                    .await?
                    .unwrap_or(ArenaRatingRow {
                        token_id: seat.token_id.clone(),
                        profile_id: seat.owner_id.clone(),
                        glicko: ARENA_START,
                        games: 0,
                        wins: 0,
                        losses: 0,
                        draws: 0,
                        updated_at: at,
                    }),
            ),
            None => None,
        });
    }
    let glicko_of = |row: &Option<ArenaRatingRow>| {
        row.as_ref()
            .map(|row| row.glicko)
            .or(house)
            .unwrap_or(ARENA_START)
    };
    let (a, b) = (glicko_of(&rows[0]), glicko_of(&rows[1]));
    let owner_of = |at: usize| {
        [&arena.seats.0, &arena.seats.1][at]
            .as_ref()
            .map(|seat| seat.owner_id.as_str())
            .or(arena.house_bot_id.as_deref())
    };
    let winner_side = winner.and_then(|winner| (0..2).find(|&side| owner_of(side) == Some(winner)));
    let rated = rate_arena_game(&a, &b, winner_side);
    for (side, glicko) in [(0, rated.0), (1, rated.1)] {
        if let Some(row) = rows[side].as_mut() {
            record(row, glicko, winner_side.map(|won| won == side), at);
            tx.bot_arena_ratings_put(row).await?;
        }
    }
    Ok(())
}

// ---- The arena ladder ----

/// `GET /api/bot/v1/arena/rating` (`account:read`, R7861007): the token's arena rating and record; a token
/// that has played no arena game reads at `ARENA_START`.
pub async fn get_rating(app: &Arc<App>, req: Req) -> ApiResult {
    let (_, token_id) = super::token_of(&req)?;
    ok_of(&rating_of(app, &token_id).await?)
}

/// R7861007: `token_id`'s arena rating, rounded, and its record; the arena's start before its first game.
/// `GET /api/bot/v1/arena/rating` and its person's bots page (R7863000) read it.
pub(crate) async fn rating_of(app: &App, token_id: &str) -> Result<BotApiArenaRating, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let row = tx.bot_arena_ratings_get(token_id).await?;
    tx.commit().await?;
    let count = |n: i32| u32::try_from(n).unwrap_or(0);
    let glicko = row.as_ref().map_or(ARENA_START, |row| row.glicko);
    Ok(BotApiArenaRating {
        token_id: token_id.to_string(),
        rating: shown(glicko.rating),
        deviation: shown(glicko.deviation),
        games: row.as_ref().map_or(0, |row| count(row.games)),
        wins: row.as_ref().map_or(0, |row| count(row.wins)),
        losses: row.as_ref().map_or(0, |row| count(row.losses)),
        draws: row.as_ref().map_or(0, |row| count(row.draws)),
    })
}

/// `GET /api/arena/leaderboard` (public, R7861009): the best `ARENA_LEADERBOARD_SIZE` live tokens that have
/// played, each only its name, its owner's username and its rating. 404 while the Bot API is not live.
pub async fn get_leaderboard(app: &Arc<App>, _req: Req) -> ApiResult {
    if !app.bot_api_live {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such route"));
    }
    let limit = i64::try_from(ARENA_LEADERBOARD_SIZE).unwrap_or(i64::MAX);
    let mut tx = app.db.begin(None).await?;
    let rows = tx.bot_arena_leaderboard(now_ms(), limit).await?;
    let mut owners: Vec<String> = rows.iter().map(|row| row.rating.profile_id.clone()).collect();
    owners.sort();
    owners.dedup();
    let profiles = tx.profiles_get_many(&owners).await?;
    tx.commit().await?;
    ok_of(&ArenaLeaderboard {
        entries: rows
            .into_iter()
            .map(|row| ArenaLeaderboardEntry {
                owner_username: profiles
                    .iter()
                    .find(|profile| profile.id == row.rating.profile_id)
                    .map(|profile| profile.username())
                    .unwrap_or_default(),
                bot_name: row.token_name,
                rating: shown(row.rating.glicko.rating),
            })
            .collect(),
    })
}
