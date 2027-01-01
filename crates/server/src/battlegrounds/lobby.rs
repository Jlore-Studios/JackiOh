//! Battlegrounds custom lobbies (SPEC §18.12; BG13; R9258000, R9258003), as `lobby/` holds a friend game's: made,
//! joined, set, readied and started over HTTP, each change told to its people over `/ws/social`. Every write is a
//! compare-and-set on the revision it read, and a member's own refusal is `409 conflict` with `details.reason`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_run::battlegrounds::BgPace;
use jackioh_run::config::{BG_BOT_NOISE, BG_SEATS_MAX, BG_SEATS_MIN};
use jackioh_shared::host::battlegrounds::{BgLobbySeatView, BgLobbyView};

use crate::actor::contracts::one_tx;
use crate::actor::rooms::{CodeScript, ScriptedRoomCodes, mint_room, script_codes_in};
use crate::api::collection::caller_profile;
use crate::api::decks::{assert_free_to_play, seat_refusal};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json as json_response, ok, str};
use crate::app::{App, now_ms};
use crate::battlegrounds::lobby_store::{BgLobby, BgLobbySeat, BgLobbyWrite, NamedLobby};
use crate::battlegrounds::store::BgSeatRow;
use crate::battlegrounds::{Player, bot_names, ensure_open, start_lobby};
use crate::config::{BG_LOBBY_PATH, BG_LOBBY_TTL_MS, LOBBY_READ_ATTEMPTS, ROOM_CODE_MINT_ATTEMPTS};
use crate::db::store::{StoreResult, Tx};
use crate::device_accounts::assert_visitor_agreed;
use crate::duos::rooms::code_of;
use crate::lobby::{changed, conflict, refuse_shut_out};
use crate::seats::Taken;
use crate::social::friends::are_friends;
use crate::social::live::{nudge_battlegrounds_lobby, send_battlegrounds_invite};
use crate::social::presence::{Status, standings};
use crate::social::{PlayerRef, no_content, not_found};

/// Unknown, expired, blocked, and to a member's route not theirs: one answer (§9.4).
fn not_open() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "that lobby isn't open")
}

fn lost_race() -> ApiError {
    conflict("changed", "The lobby changed; try again.")
}

fn started() -> ApiError {
    conflict("started", "This lobby's game has started.")
}

fn in_lobby() -> ApiError {
    conflict("in_lobby", "Leave the lobby you are in first.")
}

fn full() -> ApiError {
    conflict("full", "This lobby is full.")
}

/// `write`'s refusals.
pub(super) fn written(outcome: BgLobbyWrite) -> Result<(), ApiError> {
    match outcome {
        BgLobbyWrite::Done => Ok(()),
        BgLobbyWrite::Changed => Err(lost_race()),
        BgLobbyWrite::InLobby => Err(in_lobby()),
    }
}

fn link_of(code: &str) -> String {
    format!("{BG_LOBBY_PATH}{code}")
}

fn is_strength(strength: usize) -> bool {
    (1..=BG_BOT_NOISE.len()).contains(&strength)
}

/// A whole number of the body, absent and `null` alike none.
fn number(body: &Value, field: &str) -> Result<Option<usize>, ApiError> {
    match body.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .map(Some)
            .ok_or_else(|| bad_request(format!(r#""{field}" must be a whole number"#))),
    }
}

/// `{seats?, pace?}`.
fn read_settings(body: &Value) -> Result<(Option<usize>, Option<BgPace>), ApiError> {
    let seats = number(body, "seats")?;
    if seats.is_some_and(|seats| !(BG_SEATS_MIN..=BG_SEATS_MAX).contains(&seats)) {
        return Err(bad_request(format!(
            r#""seats" must be {BG_SEATS_MIN} to {BG_SEATS_MAX}"#
        )));
    }
    let pace = match body.get("pace") {
        None | Some(Value::Null) => None,
        Some(pace) => Some(
            serde_json::from_value(pace.clone())
                .map_err(|_| bad_request(r#""pace" must be "slow", "normal" or "fast""#))?,
        ),
    };
    Ok((seats, pace))
}

/// The lobby under `code` as `caller` may reach it, whether they are in it or not.
async fn load(app: &App, code: &str, caller: &str) -> Result<BgLobby, ApiError> {
    Ok(load_named(app, code, caller).await?.0)
}

/// `load`, with the names to show it by. After a drop they may hold the dropped one's too.
async fn load_named(app: &App, code: &str, caller: &str) -> Result<NamedLobby, ApiError> {
    let mut attempts = 1;
    loop {
        match load_pass(app, code, caller).await {
            // R6658000: another read dropped them first, or another write left them in.
            Err(error) if changed(&error) && attempts < LOBBY_READ_ATTEMPTS => attempts += 1,
            other => return other,
        }
    }
}

/// The earlier-to-later pairs of `order`, for a `blocks_between_many` read.
fn block_pairs(order: &[&str]) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (at, later) in order.iter().enumerate() {
        pairs.extend(
            order[..at]
                .iter()
                .map(|earlier| (earlier.to_string(), later.to_string())),
        );
    }
    pairs
}

/// R9258000: of the members a block separates, the later to join, while no game runs. Seated members
/// stay while `game_id` is set; a caller only reading or knocking is not seated, so they still go.
fn blocked_drops(lobby: &BgLobby, order: &[&str], blocked: &BTreeSet<(String, String)>) -> Vec<String> {
    let mut kept: Vec<&str> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    for later in order {
        let apart = kept
            .iter()
            .any(|earlier| blocked.contains(&(earlier.to_string(), later.to_string())));
        if apart && (lobby.game_id.is_none() || lobby.seat_of(later).is_none()) {
            dropped.push(later.to_string());
        } else {
            kept.push(later);
        }
    }
    dropped
}

/// R9258000: of two members a block separates, the later to join is dropped here, while no game runs.
async fn load_pass(app: &App, code: &str, caller: &str) -> Result<NamedLobby, ApiError> {
    let now = now_ms();
    let (found, blocked) = one_tx!(app.db, |t| {
        let found = t.bg_lobbies_get_named(code).await?;
        let found = found.filter(|(lobby, _)| lobby.open_at(now));
        let order = found
            .as_ref()
            .map(|(lobby, _)| with(lobby, caller))
            .unwrap_or_default();
        let pairs = block_pairs(&order);
        let blocked: BTreeSet<(String, String)> = if pairs.is_empty() {
            BTreeSet::new()
        } else {
            t.blocks_between_many(&pairs).await?
        };
        (found, blocked)
    })?;
    let (lobby, names) = found.ok_or_else(not_open)?;
    let order = with(&lobby, caller);
    let dropped = blocked_drops(&lobby, &order, &blocked);
    let mut next = lobby.clone();
    for gone in &dropped {
        next.free(gone.as_str());
    }
    let reached = if next.seats == lobby.seats {
        lobby.clone()
    } else {
        tracing::info!(event = "battlegrounds.lobby.dropped", code = %code, reason = "blocked");
        write(app, &lobby, next).await?
    };
    if dropped.iter().any(|gone| gone == caller) {
        return Err(not_open());
    }
    Ok((reached, names))
}

/// Its people, the longest seated first, and then `caller`, unless they are one.
fn with<'a>(lobby: &'a BgLobby, caller: &'a str) -> Vec<&'a str> {
    let mut order = lobby.people();
    if !order.contains(&caller) {
        order.push(caller);
    }
    order
}

/// `load`, for a member's own routes.
async fn load_member(app: &App, req: &Req, caller: &str) -> Result<BgLobby, ApiError> {
    let code = code_of(req).ok_or_else(not_open)?;
    let lobby = load(app, &code, caller).await?;
    if lobby.seat_of(caller).is_none() {
        return Err(not_open());
    }
    if lobby.game_id.is_some() {
        return Err(started());
    }
    Ok(lobby)
}

async fn load_host(app: &App, req: &Req, caller: &str) -> Result<BgLobby, ApiError> {
    let lobby = load_member(app, req, caller).await?;
    if !lobby.is_host(caller) {
        return Err(conflict("not_host", "Only the host can do that."));
    }
    Ok(lobby)
}

/// Writes `next` over `read`, and tells the people of both.
async fn write(app: &App, read: &BgLobby, next: BgLobby) -> Result<BgLobby, ApiError> {
    let next = next.stamped(now_ms());
    let mut tx = app.db.begin(None).await?;
    written(tx.bg_lobbies_write(&next).await?)?;
    tx.commit().await?;
    let mut ids = read.people();
    ids.extend(next.people());
    tell(app, &next.code, ids);
    Ok(next)
}

fn tell(app: &App, code: &str, mut ids: Vec<&str>) {
    ids.sort_unstable();
    ids.dedup();
    nudge_battlegrounds_lobby(app, &ids, code);
}

pub(super) fn tell_all(app: &App, lobby: &BgLobby) {
    tell(app, &lobby.code, lobby.people());
}

/// R9258003: tells the people of a game that ended that their lobby is open again. Called after the commit.
pub(super) async fn tell_reopened(app: &App, seats: &[BgSeatRow]) {
    let people: Vec<String> = seats.iter().filter_map(|seat| seat.profile_id.clone()).collect();
    match one_tx!(app.db, |t| t.bg_lobbies_of(&people).await?) {
        Ok(lobbies) => lobbies
            .iter()
            .filter(|lobby| lobby.game_id.is_none())
            .for_each(|lobby| tell_all(app, lobby)),
        // Their next read finds it open all the same.
        Err(error) => tracing::warn!(event = "battlegrounds.lobby.untold", message = %error),
    }
}

/// Takes `profile_id` out of `lobby`, which goes with its last person. What is left of it, to tell.
async fn leave_in(tx: &mut Tx<'_>, lobby: BgLobby, profile_id: &str) -> StoreResult<Option<BgLobby>> {
    let held = lobby.rev;
    let mut next = lobby.stamped(now_ms());
    next.free(profile_id);
    if next.people().is_empty() {
        tx.bg_lobbies_delete(&next.code, held).await?;
        return Ok(None);
    }
    // Nobody else writes it: `bg_lobbies_lock_of`.
    match tx.bg_lobbies_write(&next).await? {
        BgLobbyWrite::Done => Ok(Some(next)),
        lost => Err(format!("a locked lobby was written: {lost:?}").into()),
    }
}

/// R9258000: an account's deletion, in its own transaction. `tell_all` what it answers after the commit.
pub(crate) async fn leave_for_good(tx: &mut Tx<'_>, profile_id: &str) -> StoreResult<Option<BgLobby>> {
    match tx.bg_lobbies_lock_of(profile_id).await? {
        Some(lobby) => leave_in(tx, lobby, profile_id).await,
        None => Ok(None),
    }
}

pub(crate) fn tell_left(app: &App, left: Option<&BgLobby>) {
    if let Some(lobby) = left {
        tell_all(app, lobby);
    }
}

fn view(lobby: &BgLobby, names: &BTreeMap<String, String>, caller: &str) -> ApiResult {
    let seats = lobby
        .seats
        .iter()
        .map(|seat| match seat {
            None => BgLobbySeatView::default(),
            Some(BgLobbySeat::Bot(strength)) => BgLobbySeatView {
                bot: Some(*strength),
                ..BgLobbySeatView::default()
            },
            Some(BgLobbySeat::Person {
                profile_id, ready, ..
            }) => BgLobbySeatView {
                profile_id: Some(profile_id.clone()),
                username: names.get(profile_id).cloned(),
                ready: *ready,
                bot: None,
            },
        })
        .collect();
    let you = lobby.seat_of(caller);
    let shown = BgLobbyView {
        code: lobby.code.clone(),
        link: link_of(&lobby.code),
        seats,
        pace: lobby.pace,
        host: lobby.people().first().and_then(|host| lobby.seat_of(host)),
        you,
        started: lobby.game_id.is_some(),
        game_id: lobby.game_id.clone().filter(|_| you.is_some()),
        expires_at: lobby.expires_at,
    };
    Ok(ok(
        serde_json::to_value(shown).map_err(|error| ApiError::internal(error.to_string()))?
    ))
}

/// R9258000: refuses whoever is in an open lobby, deleting only their own expired ones first because
/// the store's one-lobby-a-person check does not look at the time. A stranger's expired lobby lingers
/// for the sweep. An open lobby first drops whoever a block separates, the same as reading it does, so
/// a caller a block removed is free without opening the old lobby first.
async fn assert_in_none(app: &App, profile_id: &str) -> Result<(), ApiError> {
    let now = now_ms();
    let held = one_tx!(app.db, |t| t.bg_lobbies_of(&[profile_id.to_string()]).await?)?;
    let mut seated = false;
    for lobby in held.iter().filter(|lobby| lobby.open_at(now)) {
        let order = lobby.people();
        let pairs = block_pairs(&order);
        let blocked: BTreeSet<(String, String)> = if pairs.is_empty() {
            BTreeSet::new()
        } else {
            one_tx!(app.db, |t| t.blocks_between_many(&pairs).await?)?
        };
        let dropped = blocked_drops(lobby, &order, &blocked);
        let current = if dropped.is_empty() {
            lobby.clone()
        } else {
            let mut next = lobby.clone();
            for gone in &dropped {
                next.free(gone.as_str());
            }
            if next.people().is_empty() {
                let deleted = one_tx!(app.db, |t| t.bg_lobbies_delete(&next.code, lobby.rev).await?)?;
                if !deleted {
                    return Err(in_lobby());
                }
                continue;
            }
            match write(app, lobby, next).await {
                // A lost race leaves the membership unknown: refuse, and the next call heals.
                Ok(reached) => reached,
                Err(error) if changed(&error) => return Err(in_lobby()),
                Err(error) => return Err(error),
            }
        };
        if current.open_at(now_ms()) && current.seat_of(profile_id).is_some() {
            seated = true;
        }
    }
    if seated {
        return Err(in_lobby());
    }
    one_tx!(app.db, |t| {
        for lobby in held.iter().filter(|lobby| !lobby.open_at(now)) {
            t.bg_lobbies_delete(&lobby.code, lobby.rev).await?;
        }
    })?;
    Ok(())
}

thread_local! {
    static SCRIPTED_CODES: CodeScript = const { RefCell::new(None) };
}

/// The codes the next Battlegrounds lobbies mint, in tests: `actor/rooms.rs`'s script for 1v1 rooms,
/// as `duos/rooms.rs` keeps one for co-op rooms and `lobby` one for private lobbies.
pub fn script_lobby_codes(codes: &[&str]) -> ScriptedRoomCodes {
    script_codes_in(&SCRIPTED_CODES, codes)
}

/// `POST /api/battlegrounds/lobbies` `{seats?, pace?}`, `201 {code, link}`: `BG_SEATS_MAX` seats and the normal
/// pace unless it says.
pub async fn create(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let (seats, pace) = read_settings(&req.body)?;
    assert_visitor_agreed(app, &profile).await?;
    assert_free_to_play(app, &profile.id).await?;
    assert_in_none(app, &profile.id).await?;
    let now = now_ms();
    let mut lobby = BgLobby {
        code: String::new(),
        seats: vec![None; seats.unwrap_or(BG_SEATS_MAX)],
        pace: pace.unwrap_or_default(),
        rev: 0,
        created_at: now,
        expires_at: now + BG_LOBBY_TTL_MS,
        game_id: None,
    };
    lobby.seats[0] = Some(BgLobbySeat::Person {
        profile_id: profile.id.clone(),
        ready: false,
        joined: 0,
    });
    // Each attempt builds its lobby from the base with the new code, so a taken code leaves the
    // caller's lobby untouched; the block moves only shared references, so the closure stays callable.
    let base = &lobby;
    let minted = mint_room(&SCRIPTED_CODES, |code| async move {
        let mut lobby = base.clone();
        lobby.code = code;
        let mut tx = app.db.begin(None).await?;
        match tx.bg_lobbies_create(&lobby).await? {
            // Taken: the transaction drops, uncommitted.
            BgLobbyWrite::Changed => Ok(None),
            BgLobbyWrite::Done => {
                tx.commit().await?;
                Ok(Some(lobby))
            }
            // A refusal, not a taken code: `written` ends the request, with no retry.
            outcome => {
                written(outcome)?;
                Ok(None)
            }
        }
    })
    .await?;
    let Some(lobby) = minted else {
        tracing::error!(
            event = "battlegrounds.lobby.code.exhausted",
            attempts = ROOM_CODE_MINT_ATTEMPTS
        );
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "we couldn't make a lobby code; try again",
        ));
    };
    tracing::info!(event = "battlegrounds.lobby.created", code = %lobby.code, hostProfileId = %profile.id);
    Ok(json_response(
        201,
        json!({ "code": lobby.code, "link": link_of(&lobby.code) }),
    ))
}

/// `GET /api/battlegrounds/lobbies`: `{lobby}`, the code of the caller's own or null, read as opening it is:
/// a caller a block removed is dropped here and answered null (R9258000). No code is guessed, so none is claimed.
pub async fn mine(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let held = one_tx!(app.db, |t| t
        .bg_lobbies_of(std::slice::from_ref(&profile.id))
        .await?)?;
    let found = held.iter().find(|lobby| lobby.open_at(now_ms()));
    let lobby = match found {
        None => None,
        Some(found) => match load(app, &found.code, &profile.id).await {
            // The host may have removed them since `held` was read.
            Ok(lobby) => Some(lobby).filter(|lobby| lobby.seat_of(&profile.id).is_some()),
            Err(error) if error.code == ApiErrorCode::NotFound => None,
            Err(error) => return Err(error),
        },
    };
    Ok(ok(json!({ "lobby": lobby.map(|lobby| lobby.code) })))
}

/// `GET /api/battlegrounds/lobbies/:code`, for whoever holds the code.
pub async fn get_lobby(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let code = code_of(&req).ok_or_else(not_open)?;
    let loaded = load_named(app, &code, &profile.id).await;
    // R4008000: a member reads their own with the allowance spent, by them or by another at their address.
    let own = matches!(&loaded, Ok((lobby, _)) if lobby.seat_of(&profile.id).is_some());
    app.code_guesses.claim(&req, &profile.id, own)?;
    let (lobby, names) = loaded?;
    view(&lobby, &names, &profile.id)
}

/// `POST /api/battlegrounds/lobbies/:code/join`: the first empty seat, `200 {code}`.
pub async fn join(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let code = code_of(&req).ok_or_else(not_open)?;
    let door = load(app, &code, &profile.id);
    // R7618000
    let own = |lobby: &BgLobby| lobby.seat_of(&profile.id).is_some();
    let lobby = Box::pin(app.code_guesses.lookup(&req, &profile.id, door, own)).await?;
    if lobby.seat_of(&profile.id).is_some() {
        return Ok(ok(json!({ "code": lobby.code })));
    }
    if lobby.game_id.is_some() {
        return Err(started());
    }
    let seat = lobby.empty_seat().ok_or_else(full)?;
    assert_visitor_agreed(app, &profile).await?;
    assert_free_to_play(app, &profile.id).await?;
    assert_in_none(app, &profile.id).await?;
    let mut next = lobby.clone();
    next.seats[seat] = Some(BgLobbySeat::Person {
        profile_id: profile.id.clone(),
        ready: false,
        joined: lobby.rev + 1,
    });
    write(app, &lobby, next).await?;
    tracing::info!(event = "battlegrounds.lobby.joined", code = %lobby.code, profileId = %profile.id);
    Ok(ok(json!({ "code": lobby.code })))
}

/// `POST /api/battlegrounds/lobbies/:code/leave`, while its game runs too, `204`.
pub async fn leave(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let code = code_of(&req).ok_or_else(not_open)?;
    let mut tx = app.db.begin(None).await?;
    let lobby = tx
        .bg_lobbies_lock_of(&profile.id)
        .await?
        .filter(|lobby| lobby.code == code && lobby.open_at(now_ms()))
        .ok_or_else(not_open)?;
    let left = leave_in(&mut tx, lobby, &profile.id).await?;
    tx.commit().await?;
    tell_left(app, left.as_ref());
    // Their own other tabs.
    tell(app, &code, vec![&profile.id]);
    if left.is_none() {
        tracing::info!(event = "battlegrounds.lobby.closed", code = %code);
    }
    Ok(no_content())
}

/// The member the body's `profileId` names.
fn member_of(lobby: &BgLobby, body: &Value) -> Result<(String, usize), ApiError> {
    let id = str(body, "profileId")?.to_ascii_lowercase();
    match lobby.seat_of(&id) {
        Some(seat) => Ok((id, seat)),
        None => Err(not_found("that player isn't in this lobby")),
    }
}

fn seat_in(lobby: &BgLobby, body: &Value) -> Result<usize, ApiError> {
    number(body, "seat")?
        .filter(|seat| *seat < lobby.seats.len())
        .ok_or_else(|| bad_request(r#""seat" must be one of the lobby's"#))
}

/// `POST /api/battlegrounds/lobbies/:code/remove` `{profileId}`, the host's, `204`. They may join again: a block
/// is what keeps someone out.
pub async fn remove(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let lobby = load_host(app, &req, &profile.id).await?;
    let (id, seat) = member_of(&lobby, &req.body)?;
    if id == profile.id {
        return Err(bad_request("leave the lobby instead"));
    }
    let mut next = lobby.clone();
    next.seats[seat] = None;
    write(app, &lobby, next).await?;
    Ok(no_content())
}

/// `POST /api/battlegrounds/lobbies/:code/move` `{profileId, seat}`, the host's, `204`: changes places with
/// whoever sits there.
pub async fn move_member(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let lobby = load_host(app, &req, &profile.id).await?;
    let (_, from) = member_of(&lobby, &req.body)?;
    let to = seat_in(&lobby, &req.body)?;
    if from != to {
        let mut next = lobby.clone();
        next.seats.swap(from, to);
        write(app, &lobby, next).await?;
    }
    Ok(no_content())
}

/// R9258000: `lobby` with `seats` of them. People past the end take an empty seat, else a bot's.
fn resized(lobby: &BgLobby, seats: usize) -> Result<BgLobby, ApiError> {
    let people = lobby.people().len();
    if people > seats {
        return Err(conflict(
            "too_few_seats",
            &format!("There are {people} people in this lobby."),
        ));
    }
    let mut next = lobby.clone();
    let past = next.seats.split_off(seats.min(next.seats.len()));
    next.seats.resize(seats, None);
    for person in past
        .into_iter()
        .filter(|seat| matches!(seat, Some(BgLobbySeat::Person { .. })))
    {
        let bots = |seat: &Option<BgLobbySeat>| matches!(seat, Some(BgLobbySeat::Bot(_)));
        if let Some(seat) = next.empty_seat().or_else(|| next.seats.iter().position(bots)) {
            next.seats[seat] = person;
        }
    }
    Ok(next)
}

/// `POST /api/battlegrounds/lobbies/:code/settings` `{seats?, pace?}`, the host's, `204`. A change takes every
/// Ready off.
pub async fn settings(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let lobby = load_host(app, &req, &profile.id).await?;
    let (seats, pace) = read_settings(&req.body)?;
    let mut next = resized(&lobby, seats.unwrap_or(lobby.seats.len()))?;
    next.pace = pace.unwrap_or(lobby.pace);
    if next != lobby {
        next.unready_all();
        write(app, &lobby, next).await?;
    }
    Ok(no_content())
}

/// `POST /api/battlegrounds/lobbies/:code/bot` `{seat, strength}`, the host's, `204`: a bot of that strength in an
/// empty seat or in another bot's place, or with no strength none. A change takes every Ready off.
pub async fn bot(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let lobby = load_host(app, &req, &profile.id).await?;
    let seat = seat_in(&lobby, &req.body)?;
    let strength = number(&req.body, "strength")?;
    if strength.is_some_and(|strength| !is_strength(strength)) {
        return Err(bad_request(format!(
            r#""strength" must be 1 to {}"#,
            BG_BOT_NOISE.len()
        )));
    }
    if matches!(lobby.seats[seat], Some(BgLobbySeat::Person { .. })) {
        return Err(conflict("taken", "Someone sits there."));
    }
    let mut next = lobby.clone();
    next.seats[seat] = strength.map(BgLobbySeat::Bot);
    if next != lobby {
        next.unready_all();
        write(app, &lobby, next).await?;
    }
    Ok(no_content())
}

/// `POST /api/battlegrounds/lobbies/:code/ready` `{ready}`, `204`.
pub async fn ready(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let Some(wanted) = req.body.get("ready").and_then(Value::as_bool) else {
        return Err(bad_request(r#""ready" must be true or false"#));
    };
    let lobby = load_member(app, &req, &profile.id).await?;
    let mut next = lobby.clone();
    for seat in next.seats.iter_mut().flatten() {
        if let BgLobbySeat::Person {
            profile_id, ready, ..
        } = seat
            && *profile_id == profile.id
        {
            *ready = wanted;
        }
    }
    if next != lobby {
        write(app, &lobby, next).await?;
    }
    Ok(no_content())
}

/// `POST /api/battlegrounds/lobbies/:code/invite` `{profileId}`, any member's to a friend no member is blocked
/// from, `204`: a frame over `/ws/social`, on the challenges' hourly allowance (R3730005). A friend in a
/// game is refused `busy`, one offline `offline`, with a challenge's words (R10542000).
pub async fn invite(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let friend_id = str(&req.body, "profileId")?.to_ascii_lowercase();
    app.social
        .count_challenge(&profile.id, now_ms(), "too many invites; try again later")?;
    let lobby = load_member(app, &req, &profile.id).await?;
    let pairs: Vec<(String, String)> = lobby
        .people()
        .into_iter()
        .map(|member| (member.to_string(), friend_id.clone()))
        .collect();
    let (welcome, status) = one_tx!(app.db, Some(&profile.id), |t| {
        let welcome = are_friends(&mut t, &profile.id, &friend_id).await?
            && t.blocks_between_many(&pairs).await?.is_empty();
        let status = if welcome {
            match t.profiles_get_by_id(&friend_id).await? {
                Some(friend) => standings(&mut t, app, &profile.id, std::slice::from_ref(&friend))
                    .await?
                    .get(&friend_id)
                    .map(|standing| standing.status),
                None => None,
            }
        } else {
            None
        };
        (welcome, status)
    })?;
    if !welcome {
        return Err(not_found("that player isn't your friend"));
    }
    if lobby.seat_of(&friend_id).is_some() {
        return Err(conflict("already_in", "They're already in this lobby."));
    }
    if lobby.empty_seat().is_none() {
        return Err(full());
    }
    match status {
        Some(Status::Online) => {}
        Some(Status::InMatch) => return Err(conflict("busy", "They're playing a game right now.")),
        _ => return Err(conflict("offline", "They're not online.")),
    }
    let from = serde_json::to_value(PlayerRef::of(&profile))
        .map_err(|error| ApiError::internal(error.to_string()))?;
    send_battlegrounds_invite(app, &friend_id, &lobby.code, &from);
    tracing::info!(event = "battlegrounds.lobby.invited", code = %lobby.code);
    Ok(no_content())
}

/// `POST /api/battlegrounds/lobbies/:code/start`, the host's, `200 {gameId}` (R9258003): every seat filled and
/// every person Ready, the host among them.
pub async fn start(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_profile(&req)?;
    let lobby = load_host(app, &req, &profile.id).await?;
    let set = lobby.seats.iter().all(|seat| match seat {
        None => false,
        Some(BgLobbySeat::Bot(_)) => true,
        Some(BgLobbySeat::Person { ready, .. }) => *ready,
    });
    if !set {
        return Err(conflict(
            "not_ready",
            "Every seat must be filled and everyone ready.",
        ));
    }
    let ids: Vec<String> = lobby.people().into_iter().map(str::to_string).collect();
    let profiles = one_tx!(app.db, |t| t.profiles_get_many(&ids).await?)?;
    refuse_shut_out(app, &profiles)?;
    let names: Vec<(String, String)> = profiles
        .iter()
        .map(|profile| (profile.id.clone(), profile.username()))
        .collect();
    let taken: Vec<&str> = names.iter().map(|(_, name)| name.as_str()).collect();
    let mut bots = bot_names(lobby.seats.len() - ids.len(), &taken).into_iter();
    let players: Option<Vec<Player>> = lobby
        .seats
        .iter()
        .flatten()
        .map(|seat| match seat {
            BgLobbySeat::Bot(strength) => bots.next().map(|name| Player::Bot {
                profile_id: None,
                name,
                strength: *strength,
            }),
            BgLobbySeat::Person { profile_id, .. } => {
                names
                    .iter()
                    .find(|(id, _)| id == profile_id)
                    .map(|(id, name)| Player::Person {
                        profile_id: id.clone(),
                        name: name.clone(),
                    })
            }
        })
        .collect();
    // An account gone since the read took its seat with it.
    let players = players.ok_or_else(lost_race)?;
    let host = profile.id.clone();
    let busy = move |taken: Taken| {
        if taken.seat.is_none() {
            return seat_refusal(&taken);
        }
        let message = match names.iter().find(|(id, _)| *id == taken.profile) {
            Some((id, name)) if *id != host => format!("{name} is playing another game right now."),
            _ => "Finish your current game first.".to_string(),
        };
        conflict("busy", &message)
    };
    let id = start_lobby(app, players, lobby, busy).await?;
    Ok(ok(json!({ "gameId": id })))
}
