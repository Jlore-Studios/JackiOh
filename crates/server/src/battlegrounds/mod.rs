//! Battlegrounds (SPEC §18, `docs/battlegrounds.md`), as `duos/` serves a co-op match: `actor` plays one lobby,
//! `registry` keeps the live ones, `store` their rows, `ws` and `protocol` the socket, `spectate` the friends who watch. Ranked (§18.13) is `queue`,
//! `ratings`, `careers` and `board`, over `ranked_store`'s tables; its statistics and pay (§18.14) are `records` and
//! `stats`, over `stats_store`'s; its puzzles (§18.15) are `puzzles`. R9249050: each handler starts with [`ensure_open`].

pub mod actor;
pub mod board;
pub mod careers;
pub mod e2e;
pub mod lobby;
pub mod lobby_store;
pub mod protocol;
pub mod puzzles;
pub mod queue;
pub mod ranked_store;
pub mod ratings;
pub mod records;
pub mod registry;
mod spectate;
pub mod stats;
pub mod stats_store;
pub mod store;
pub mod ws;

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use serde_json::json;

use jackioh_engine::Rng;
use jackioh_run::battlegrounds::{
    BgContent, BgPace, BgSeatSetup, BgSetup, bg_content, bg_content_version, bg_create,
};
use jackioh_run::config::BG_SEATS_MAX;
use jackioh_shared::battlegrounds_loadout::cards_to_freeze;
use jackioh_shared::bots::names::draw_username;

use crate::actor::contracts::one_tx;
use crate::api::collection::caller_profile;
use crate::api::crypto::system_ids;
use crate::api::decks::{assert_free_to_play, seat_refusal};
use crate::api::dev::dev_caller;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, json};
use crate::api::queue::{forget_e2e_holds, json_list};
use crate::app::{App, now_ms};
use crate::battlegrounds::lobby_store::BgLobby;
use crate::battlegrounds::registry::{BgAttachError, registry};
use crate::battlegrounds::store::{BgGameRow, BgSeatRow};
use crate::config::{
    BG_LIVE_GAMES_MAX, BG_RESUME_AFTER_MS, BG_TAKEOVER_STRENGTH, MATCH_REAPER_INTERVAL_SECONDS,
};
use crate::db::store::StoreError;
use crate::loadout::freeze_lobby;
use crate::lobby::conflict;
use crate::loops::FailingStreak;
use crate::seats::{Seat, Taken};

/// R9249050.
pub fn is_open(app: &App) -> bool {
    app.env.battlegrounds || app.env.e2e
}

/// R9249050: the router's own answer to a path it does not know.
pub fn ensure_open(app: &App) -> Result<(), ApiError> {
    if is_open(app) {
        Ok(())
    } else {
        Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"))
    }
}

/// R9249051.
pub async fn get_constants(app: &Arc<App>, _req: Req) -> ApiResult {
    ensure_open(app)?;
    Ok(json(200, json!({ "open": true })))
}

static CONTENT: LazyLock<BgContent> = LazyLock::new(|| {
    jackioh_cards::register_all();
    bg_content()
});

pub fn content() -> &'static BgContent {
    &CONTENT
}

/// The game `profile_id` still plays in (R9256005).
pub async fn live_game_of(app: &App, profile_id: &str) -> Result<Option<String>, StoreError> {
    one_tx!(app.db, Some(profile_id), |t| t
        .battlegrounds_live_for(profile_id)
        .await?)
}

/// R9256005, R9257000: frees the people and the ladder bots of the seats `over` names.
fn release(app: &App, id: &str, seats: &[BgSeatRow], over: impl Fn(usize) -> bool) {
    let held = Seat::Battlegrounds(id.to_string());
    for (seat, row) in seats.iter().enumerate() {
        if let Some(owner) = row.owner().filter(|_| over(seat)) {
            app.seats.release(owner, &held);
        }
    }
}

/// One seat of a game to start.
#[derive(Clone, Debug)]
pub enum Player {
    Person {
        profile_id: String,
        name: String,
    },
    /// Nothing a player is sent says it is one (BG1), a custom lobby's apart (R9258002).
    Bot {
        /// The ladder bot it is, which holds a seat as a person does (R9257000); none for a bot of this game's own.
        profile_id: Option<String>,
        name: String,
        strength: usize,
    },
}

/// A game to start.
#[derive(Default)]
struct Start {
    players: Vec<Player>,
    /// The custom lobby it is of, as read: its pace, and its bots say so.
    lobby: Option<BgLobby>,
    /// R9257001: whether its end rates its seats.
    ranked: bool,
    /// R9257000: the queue's tickets it takes.
    tickets: Vec<String>,
}

/// What came of a start. Only the first wrote anything.
enum Started {
    Game(String),
    /// One of its tickets is no longer in the queue.
    TicketGone,
    /// R9258005.
    ServerFull,
}

/// Starts a game and answers its id. It runs on its own task, so a request cut off midway leaves the game
/// started or nothing. `busy` answers for a person who is in another game.
pub async fn start_game(
    app: &Arc<App>,
    players: Vec<Player>,
    busy: impl FnOnce(Taken) -> ApiError + Send + 'static,
) -> Result<String, ApiError> {
    let start = Start {
        players,
        ..Start::default()
    };
    spawn_run(app, start, busy).await
}

/// R9258003: `start_game` of a custom lobby, which holds the game from the transaction that makes it: one changed
/// since it was read starts nothing.
async fn start_lobby(
    app: &Arc<App>,
    players: Vec<Player>,
    lobby: BgLobby,
    busy: impl FnOnce(Taken) -> ApiError + Send + 'static,
) -> Result<String, ApiError> {
    let start = Start {
        players,
        lobby: Some(lobby),
        ..Start::default()
    };
    spawn_run(app, start, busy).await
}

async fn spawn_run(
    app: &Arc<App>,
    start: Start,
    busy: impl FnOnce(Taken) -> ApiError + Send + 'static,
) -> Result<String, ApiError> {
    let task_app = Arc::clone(app);
    let started = crate::app::spawn_start(app, async move { run_start(&task_app, start, busy).await })
        .await
        .map_err(|error| ApiError::internal(format!("the Battlegrounds start stopped: {error}")))??;
    match started {
        Started::Game(id) => Ok(id),
        Started::ServerFull => Err(conflict(
            "server_full",
            "Too many Battlegrounds games are running; try again in a few minutes.",
        )),
        Started::TicketGone => Err(ApiError::internal("a start without tickets lost one")),
    }
}

async fn run_start(
    app: &Arc<App>,
    start: Start,
    busy: impl FnOnce(Taken) -> ApiError,
) -> Result<Started, ApiError> {
    let Start {
        players,
        lobby,
        ranked,
        tickets,
    } = start;
    let id = system_ids.uuid();
    let (mut setups, mut seats) = (Vec::new(), Vec::new());
    for player in players {
        let (name, bot, profile_id, bot_profile_id) = match player {
            Player::Person { profile_id, name } => (name, None, Some(profile_id), None),
            Player::Bot {
                profile_id,
                name,
                strength,
            } => (name, Some(strength), None, profile_id),
        };
        setups.push(BgSeatSetup {
            name,
            bot,
            says_bot: lobby.is_some() && bot.is_some(),
        });
        seats.push(BgSeatRow {
            profile_id,
            bot: bot.is_some(),
            bot_profile_id,
            ..BgSeatRow::default()
        });
    }
    let people: Vec<String> = seats.iter().filter_map(|seat| seat.profile_id.clone()).collect();
    let owners: Vec<&str> = seats.iter().filter_map(BgSeatRow::owner).collect();
    let visiting: Vec<&str> = people.iter().map(String::as_str).collect();
    crate::seats::admit_visitors(app, &visiting).await?;
    let lease = app
        .seats
        .reserve(&owners, Seat::Battlegrounds(id.clone()))
        .map_err(busy)?;
    let setup = BgSetup {
        seed: system_ids.seed(),
        seats: setups,
        pace: lobby.as_ref().map_or(BgPace::Normal, |lobby| lobby.pace),
    };
    let state = bg_create(&setup, content()).map_err(ApiError::internal)?;
    let now = now_ms();
    let saved = serde_json::to_string(&state).map_err(|error| ApiError::internal(error.to_string()))?;
    // Read before the transaction below, whose fence a deploy waits on.
    let bots: Vec<String> = seats
        .iter()
        .filter_map(|seat| seat.bot_profile_id.clone())
        .collect();
    let mut worn = one_tx!(app.db, |t| {
        freeze_lobby(&mut t, &people, &bots, &cards_to_freeze(content()), &setup.seed).await?
    })?;
    for seat in &mut seats {
        seat.loadout = seat.owner().and_then(|id| worn.remove(id));
    }
    let row = BgGameRow {
        id: id.clone(),
        version: 1,
        content_version: bg_content_version(content()),
        state: Some(saved),
        created_at: now,
        saved_at: now,
        ended_at: None,
        voided: false,
        ranked,
        seats: seats.clone(),
    };
    let held = lobby.map(|lobby| BgLobby {
        game_id: Some(id.clone()),
        ..lobby.stamped(now)
    });
    // Dropped on a refusal, it writes nothing: the tickets it took are back in the queue.
    let mut tx = app.db.begin(None).await?;
    tx.seats_fence(app.seats.epoch()).await?;
    if tx.battlegrounds_live_count().await? >= BG_LIVE_GAMES_MAX {
        tracing::warn!(event = "battlegrounds.server_full", live = BG_LIVE_GAMES_MAX);
        return Ok(Started::ServerFull);
    }
    let taken = tx.battlegrounds_tickets_take(&tickets).await?;
    if usize::try_from(taken).ok() != Some(tickets.len()) {
        return Ok(Started::TicketGone);
    }
    tx.battlegrounds_create(&row).await?;
    if let Some(held) = &held {
        lobby::written(tx.bg_lobbies_write(held).await?)?;
    }
    let waiting: Vec<&str> = people.iter().map(String::as_str).collect();
    for stale in tx.tickets_open_for_many(&waiting).await?.into_iter().flatten() {
        tx.tickets_cancel(&stale.id, now).await?;
        forget_e2e_holds(&stale.id);
    }
    tx.battlegrounds_tickets_drop(&people).await?;
    tx.commit().await?;
    lease.commit();
    tracing::info!(event = "battlegrounds.started", gameId = %id, ranked = ranked, people = people.len(), seats = seats.len());
    registry(app).start(app, &row, state).await;
    if let Some(held) = &held {
        lobby::tell_all(app, held);
    }
    Ok(Started::Game(id))
}

/// `count` names no two alike and none of `taken`, as the ladder's bots are named (R1454).
fn bot_names(count: usize, taken: &[&str]) -> Vec<String> {
    let mut rng = Rng::new(&system_ids.seed(), 0);
    let mut names: Vec<String> = taken.iter().map(|name| name.to_string()).collect();
    while names.len() < taken.len() + count {
        let drawn = draw_username(&mut rng, &mut |name| {
            (!names.iter().any(|held| held == name)).then(|| name.to_string())
        });
        let number = names.len();
        names.push(drawn.unwrap_or_else(|| format!("Player#{number}")));
    }
    names.split_off(taken.len())
}

/// `POST /api/battlegrounds/dev/games`, a dev account's or end-to-end mode's: a game of the caller and seven
/// bots, `201 { gameId }`.
pub async fn post_dev_game(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = if app.env.e2e {
        caller_profile(&req)?
    } else {
        dev_caller(app, &req)?
    };
    assert_free_to_play(app, &profile.id).await?;
    let name = profile.username();
    let mut players: Vec<Player> = bot_names(BG_SEATS_MAX - 1, &[&name])
        .into_iter()
        .map(|name| Player::Bot {
            profile_id: None,
            name,
            strength: BG_TAKEOVER_STRENGTH,
        })
        .collect();
    players.insert(
        0,
        Player::Person {
            profile_id: profile.id.clone(),
            name,
        },
    );
    let id = start_game(app, players, |taken| seat_refusal(&taken)).await?;
    Ok(json(201, json!({ "gameId": id })))
}

/// R9256002: drops finished actors and lobbies whose time is out (R9258000), and resumes, or calls off, each live game no server has saved for longer
/// than a phase lasts. Answers those that would do neither.
pub async fn sweep(app: &Arc<App>) -> Result<Vec<String>, StoreError> {
    let now = now_ms();
    let held = registry(app);
    held.reap_finished(now).await;
    let stale = one_tx!(app.db, |t| {
        t.bg_lobbies_reap(now).await?;
        t.battlegrounds_stale(now - BG_RESUME_AFTER_MS).await?
    })?;
    let mut wedged = Vec::new();
    for id in stale {
        if let Err(BgAttachError::Internal(message)) = held.actor_for(app, &id).await {
            tracing::warn!(event = "battlegrounds.resume_failed", gameId = %id, message = %message);
            wedged.push(id);
        }
    }
    Ok(wedged)
}

/// At the 1v1 reaper's pace.
pub async fn run_sweeper(app: Arc<App>) {
    let mut sweeping = FailingStreak::new("battlegrounds.sweeper");
    let pace = Duration::from_secs(u64::try_from(MATCH_REAPER_INTERVAL_SECONDS).unwrap_or(0));
    loop {
        tokio::time::sleep(pace).await;
        match sweep(&app).await {
            Ok(wedged) if wedged.is_empty() => sweeping.ok(),
            Ok(wedged) => sweeping.failed(&format!(
                "{} Battlegrounds games would not resume: {}",
                wedged.len(),
                json_list(&wedged)
            )),
            Err(error) => sweeping.failed(&error.to_string()),
        }
    }
}
