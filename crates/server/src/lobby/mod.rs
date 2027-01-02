//! Private lobbies (SPEC §9.5, §13.9; R3730000 to R3730006, R3731000 to R3731003, R4072000; issues #3730,
//! #3731, #4072): a friend game's pre-game stage, 1v1 in a room mode, co-op against the AI team, or a 2v2,
//! every route `AuthLevel::Active`: `POST /api/lobbies`, `GET /api/lobbies`, `GET /api/lobbies/:code` (or a
//! classic room joinable under the code, R3730006), `POST /api/lobbies/:code/{enter,leave,remove,
//! settings,pick,ready,invite,start}`, and a 2v2's `team` and `move` (R3731000).
//!
//! A lobby is a row of `public.lobbies` (migrations 0090, 0091). A member holds no seat of the ledger until
//! the Start (R1523000, R3730000), which reserves them all and starts the game as a room's join does: a 1v1
//! Start claims a room under the lobby's code (`actor::rooms::start_lobby_room`), a co-op Start starts the
//! co-op match (host a1), a 2v2's a Duos match whose team A the seed's coin picks (R3731001)
//! (`duos::rooms::start_coop_match`). Every write is a compare-and-set on the revision it read
//! (`lobbies_update`), runs the TTL from now (R3730004) and tells every member over `/ws/social`
//! (`nudge_lobby`). Blocks (§9.4, R1689000) make a lobby read as unknown, and a guest a block now separates
//! from the host (in a 2v2, from any earlier member, R3731000) is dropped as the lobby is read. A read may
//! also write: an unstarted lobby under an older catalog moves onto the running one (R4072000). A member's
//! own refusal is `409 conflict` with `details.reason`. A visitor (R10419000, R10637001) opens, enters and plays
//! any lobby but a Conquest one, which needs an account.

pub mod store;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::actor::contracts::one_tx;
use crate::actor::rooms::{
    CodeScript, ScriptedRoomCodes, mint_room, script_codes_in, start_lobby_room, with_complexity, with_format,
};
use crate::api::collection::caller_profile;
use crate::api::decks::{
    FrozenChoice, TicketChoice, already_in_match, assert_free_to_play, complexity_of, format_at,
    freeze_ticket, read_ticket_choice, refuse_complexity, seat_refusal,
};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json as json_response, ok, str};
use crate::api::queue::{new_seed, new_uuid, open_to_visitors, seat_coin_p1_first, seed_override_of};
use crate::app::{App, now_ms};
use crate::config::{
    DUOS_ROOM_TTL_MS, LOBBY_READ_ATTEMPTS, MAX_OPEN_ROOMS_PER_HOST, ROOM_CODE_MINT_ATTEMPTS,
    ROOM_CODE_TTL_SECONDS,
};
use crate::db::store::{Profile, QueueMode};
use crate::device_accounts::{assert_visitor_agreed, is_visitor, visitor_refused};
use crate::duos::rooms::{
    CoopStart, CoopStartOutcome, CoopTeamB, code_of, duos_choice_of, read_choice, read_difficulty,
    start_coop_match,
};
use crate::notifications::store::NotificationKind;
use crate::notifications::{Notice, mark_subject, notify};
use crate::seats::Taken;
use crate::social::friends::are_friends;
use crate::social::live::{nudge_lobby, push_social, send_lobby_invite, send_lobby_invite_gone};
use crate::social::presence::{Standing, standings};
use crate::social::{PlayerRef, no_content, not_found};
use jackioh_engine::FormatPick;
use jackioh_engine::config::Difficulty;
use store::{Lobby, LobbyMember, LobbyPick, LobbySettings};

// ---- Reading a request and a lobby ----

/// Missing, expired, blocked and (to anyone not in it) started or full are one answer (§9.4).
fn not_open() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "that lobby isn't open")
}

pub(crate) fn conflict(reason: &str, message: &str) -> ApiError {
    ApiError::with_details(ApiErrorCode::Conflict, message, json!({ "reason": reason }))
}

fn started() -> ApiError {
    conflict("started", "This lobby's game has started.")
}

/// R3730004: how long a lobby stays open after its last change: a room's TTL by format (R3731000 too).
fn ttl_of(settings: &LobbySettings) -> i64 {
    match settings {
        LobbySettings::Duel { .. } => ROOM_CODE_TTL_SECONDS * 1000,
        LobbySettings::Coop { .. } | LobbySettings::TwoVTwo => DUOS_ROOM_TTL_MS,
    }
}

// ---- A lobby's seats ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Host,
    Guest,
    Other(usize),
}

const TWO_SEATS: [Place; 2] = [Place::Host, Place::Guest];
const FOUR_SEATS: [Place; 4] = [Place::Host, Place::Guest, Place::Other(0), Place::Other(1)];

fn two_v_two(lobby: &Lobby) -> bool {
    lobby.settings == LobbySettings::TwoVTwo
}

fn places(lobby: &Lobby) -> &'static [Place] {
    if two_v_two(lobby) { &FOUR_SEATS } else { &TWO_SEATS }
}

fn profile_at(lobby: &Lobby, place: Place) -> Option<&str> {
    match place {
        Place::Host => Some(lobby.host.as_str()),
        Place::Guest => lobby.guest.as_deref(),
        Place::Other(index) => lobby.others[index].profile.as_deref(),
    }
}

fn place_of(lobby: &Lobby, id: &str) -> Option<Place> {
    places(lobby)
        .iter()
        .copied()
        .find(|place| profile_at(lobby, *place) == Some(id))
}

fn pick_at(lobby: &Lobby, place: Place) -> Option<&LobbyPick> {
    match place {
        Place::Host => lobby.host_pick.as_ref(),
        Place::Guest => lobby.guest_pick.as_ref(),
        Place::Other(index) => lobby.others[index].pick.as_ref(),
    }
}

fn ready_at(lobby: &Lobby, place: Place) -> bool {
    match place {
        Place::Host => lobby.host_ready,
        Place::Guest => lobby.guest_ready,
        Place::Other(index) => lobby.others[index].ready,
    }
}

fn member_at(lobby: &Lobby, place: Place) -> LobbyMember {
    LobbyMember {
        profile: profile_at(lobby, place).map(str::to_string),
        pick: pick_at(lobby, place).cloned(),
        ready: ready_at(lobby, place),
    }
}

/// Seats `member` at `place`; the host's seat keeps its host, whose pick and Ready alone change.
fn set_at(lobby: &mut Lobby, place: Place, member: LobbyMember) {
    match place {
        Place::Host => {
            lobby.host_pick = member.pick;
            lobby.host_ready = member.ready;
        }
        Place::Guest => {
            lobby.guest = member.profile;
            lobby.guest_pick = member.pick;
            lobby.guest_ready = member.ready;
        }
        Place::Other(index) => lobby.others[index] = member,
    }
}

fn role(place: Place) -> &'static str {
    match place {
        Place::Host => "host",
        Place::Guest => "guest",
        Place::Other(0) => "guest2",
        Place::Other(_) => "guest3",
    }
}

/// R3731000: a 2v2's teams, the host's (0) and the other.
fn team(place: Place) -> usize {
    match place {
        Place::Host | Place::Guest => 0,
        Place::Other(_) => 1,
    }
}

/// R3731000: the first empty seat, which an entrant takes.
fn empty_place(lobby: &Lobby) -> Option<Place> {
    places(lobby)
        .iter()
        .copied()
        .find(|place| profile_at(lobby, *place).is_none())
}

/// R3731000: every member's Ready off, as a change of teams takes it.
fn unready_all(lobby: &mut Lobby) {
    lobby.host_ready = false;
    lobby.guest_ready = false;
    for member in &mut lobby.others {
        member.ready = false;
    }
}

fn members(lobby: &Lobby) -> Vec<&str> {
    places(lobby)
        .iter()
        .filter_map(|place| profile_at(lobby, *place))
        .collect()
}

fn is_member(lobby: &Lobby, id: &str) -> bool {
    place_of(lobby, id).is_some()
}

/// The settings a create's body asks for: `{format: "duel", mode, cardFormat?}`, `{format: "coop",
/// difficulty}` or `{format: "2v2"}` (R3731000).
fn read_settings(app: &App, body: &Value) -> Result<LobbySettings, ApiError> {
    match body.get("format").and_then(Value::as_str) {
        Some("duel") => read_duel(app, body),
        Some("coop") => {
            no_card_format(body)?;
            Ok(LobbySettings::Coop {
                difficulty: read_difficulty(body)?,
            })
        }
        Some(store::FORMAT_TWO_V_TWO) => {
            no_card_format(body)?;
            Ok(LobbySettings::TwoVTwo)
        }
        _ => Err(bad_request(r#""format" must be "duel", "coop" or "2v2""#)),
    }
}

/// R3730003, R6370000: a 1v1 lobby's `{mode, cardFormat?}`: the card format is All Random's (absent or
/// `null` is `"all"`), so one on another mode is a 400, even `"all"`. R10807001: `complexity?` is Jlore Jlards'
/// in the same way.
fn read_duel(app: &App, body: &Value) -> Result<LobbySettings, ApiError> {
    let mode = read_mode(app, body)?;
    if mode != QueueMode::Random {
        no_card_format(body)?;
    }
    let complexity = if mode == QueueMode::Jlards {
        complexity_of(body)?
    } else {
        refuse_complexity(app, body)?;
        None
    };
    Ok(LobbySettings::Duel {
        mode,
        card_format: format_at(body, "cardFormat")?,
        complexity,
    })
}

/// R6370000: `cardFormat` is only an All Random 1v1's.
fn no_card_format(body: &Value) -> Result<(), ApiError> {
    match body.get("cardFormat") {
        None | Some(Value::Null) => Ok(()),
        Some(_) => Err(bad_request(
            r#""cardFormat" is an All random 1v1 lobby's; this lobby plays the decks its players bring"#,
        )),
    }
}

fn read_mode(app: &App, body: &Value) -> Result<QueueMode, ApiError> {
    match body.get("mode").and_then(Value::as_str) {
        Some("bo1") => Ok(QueueMode::Bo1),
        Some("bo3") => Ok(QueueMode::Bo3),
        Some("random") => Ok(QueueMode::Random),
        Some("jlards") if crate::jlards::is_open(app) => Ok(QueueMode::Jlards),
        _ => Err(crate::jlards::unknown_mode(crate::jlards::is_open(app))),
    }
}

/// R10419000: a visitor's lobby is of any kind but Conquest, which takes a saved trio.
fn assert_open_to(profile: &Profile, settings: &LobbySettings) -> Result<(), ApiError> {
    let conquest = matches!(
        settings,
        LobbySettings::Duel {
            mode: QueueMode::Bo3,
            ..
        }
    );
    if conquest && is_visitor(profile) {
        Err(visitor_refused(profile))
    } else {
        Ok(())
    }
}

/// R10637001: a co-op or a 2v2 lobby's pick: exactly one of a co-op room's `deckId` or `random: true`, and
/// `readyDeck`, which plays as a Best of 1 lobby's does.
fn read_team_choice(app: &App, body: &Value) -> Result<TicketChoice, ApiError> {
    let named = |key: &str| body.get(key).filter(|value| !value.is_null());
    let Some(ready) = named("readyDeck") else {
        return Ok(TicketChoice::Mode(read_choice(app, body)?));
    };
    if named("deckId").is_some() || named("random").is_some_and(|random| *random != json!(false)) {
        return Err(bad_request(
            r#"send exactly one of "deckId", "readyDeck" and "random": true"#,
        ));
    }
    read_ticket_choice(app, &json!({ "mode": "bo1", "readyDeck": ready }), false)
}

/// R264: a pick in another mode than the lobby's is refused, naming the lobby's in `details.mode`.
fn mode_refusal(mode: QueueMode) -> ApiError {
    let message = match mode {
        QueueMode::Bo1 => "This lobby plays Best of 1: pick one of your decks.",
        QueueMode::Bo3 => "This lobby plays Conquest: pick one of your trios.",
        QueueMode::Random => "This lobby plays All random: take a random deck.",
        QueueMode::Jlards => "This lobby plays Jlore Jlards: nobody brings a deck.",
    };
    ApiError::with_details(
        ApiErrorCode::Conflict,
        message,
        json!({ "mode": mode, "reason": "mode" }),
    )
}

/// The lobby under `code` as `caller` may reach it: missing, expired or blocked from its host (in a 2v2,
/// any member, R3731000) is 404 unless the caller is in it. A guest a block now separates from the host is
/// dropped from the seat first (R3730000), in a 2v2 in seat order (R3731000).
async fn load(app: &App, code: &str, caller: &str) -> Result<Lobby, ApiError> {
    // R6658000: when two members' reads race the read-time drop, the loser of the drop write's
    // compare-and-set runs the pass again on the fresh row rather than answering `changed`. A plain
    // re-read would not be enough: the winning write may have been another action that left the blocked
    // guest seated, so the next pass re-runs the block judging. The catalog move below keeps its own
    // single re-read, so only the drop write's loss repeats the pass; the last loss answers `changed`.
    let mut attempts = 0;
    loop {
        attempts += 1;
        match load_pass(app, code, caller).await {
            Err(error) if changed(&error) && attempts < LOBBY_READ_ATTEMPTS => continue,
            other => return other,
        }
    }
}

/// One of `load`'s passes: the read, the block judging, the drop write and the catalog move.
async fn load_pass(app: &App, code: &str, caller: &str) -> Result<Lobby, ApiError> {
    let (lobby, dropped, caller_blocked) = one_tx!(app.db, |t| {
        let lobby = t.lobbies_get(code).await?;
        let mut dropped: Vec<Place> = Vec::new();
        let mut caller_blocked = false;
        if let Some(lobby) = &lobby {
            // One read for every pair the loops below judge (R3730000, R3731000): each seated
            // member against each earlier one, and — when the caller is not a member — each seated
            // member against the caller.
            let seated: Vec<&str> = places(lobby)
                .iter()
                .filter_map(|place| profile_at(lobby, *place))
                .collect();
            let mut pairs: Vec<(String, String)> = Vec::new();
            for (index, member) in seated.iter().enumerate() {
                for earlier in &seated[..index] {
                    pairs.push((earlier.to_string(), member.to_string()));
                }
            }
            let caller_member = is_member(lobby, caller);
            if !caller_member {
                for member in &seated {
                    pairs.push((member.to_string(), caller.to_string()));
                }
            }
            let blocked: BTreeSet<(String, String)> = if pairs.is_empty() {
                BTreeSet::new()
            } else {
                t.blocks_between_many(&pairs).await?
            };
            let mut kept: Vec<&str> = vec![lobby.host.as_str()];
            for place in places(lobby).iter().skip(1) {
                let Some(member) = profile_at(lobby, *place) else {
                    continue;
                };
                let mut is_blocked = false;
                for earlier in &kept {
                    if blocked.contains(&(earlier.to_string(), member.to_string())) {
                        is_blocked = true;
                        break;
                    }
                }
                if is_blocked {
                    dropped.push(*place);
                } else {
                    kept.push(member);
                }
            }
            if !caller_member {
                let guarded = if two_v_two(lobby) { kept.len() } else { 1 };
                for member in &kept[..guarded] {
                    if blocked.contains(&(member.to_string(), caller.to_string())) {
                        caller_blocked = true;
                        break;
                    }
                }
            }
        }
        (lobby, dropped, caller_blocked)
    })?;
    let Some(mut lobby) = lobby.filter(|lobby| lobby.expires_at > now_ms()) else {
        return Err(not_open());
    };
    if !dropped.is_empty() && lobby.started_at.is_none() {
        let gone: Vec<String> = dropped
            .iter()
            .filter_map(|place| profile_at(&lobby, *place).map(str::to_string))
            .collect();
        let mut next = lobby.clone();
        for place in &dropped {
            set_at(&mut next, *place, LobbyMember::default());
        }
        let also: Vec<&str> = gone.iter().map(String::as_str).collect();
        // R6658000: a lost race answers `changed`, and `load` runs the pass again on the fresh row.
        lobby = write(app, &lobby, next, &also).await?;
        tracing::info!(event = "lobby.guest_dropped", code = %code, reason = "blocked", dropped = gone.len());
        if gone.iter().any(|id| id == caller) {
            return Err(not_open());
        }
    }
    if caller_blocked {
        return Err(not_open());
    }
    // R4072000: an unstarted lobby under an older catalog moves onto the running one when anyone first
    // touches it: picks removed, Readys off (each was frozen under the old cards). A started lobby is left
    // alone: its game pinned its catalog (R767000).
    if lobby.started_at.is_none() && lobby.catalog_version != app.catalog.version {
        let from = lobby.catalog_version.clone();
        let mut next = lobby.clone();
        next.catalog_version = app.catalog.version.clone();
        next.host_pick = None;
        next.guest_pick = None;
        next.host_ready = false;
        next.guest_ready = false;
        for member in &mut next.others {
            member.pick = None;
            member.ready = false;
        }
        match write(app, &lobby, next, &[]).await {
            Ok(moved) => {
                tracing::info!(event = "lobby.catalog_moved", code = %code, from = %from, to = %app.catalog.version);
                lobby = moved;
            }
            Err(error) if changed(&error) => {
                // Another member's read moved it first: read again rather than answer `409 changed`.
                let reread = one_tx!(app.db, |t| t.lobbies_get(code).await?)?;
                let Some(reread) = reread.filter(|reread| reread.expires_at > now_ms()) else {
                    return Err(not_open());
                };
                lobby = reread;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(lobby)
}

/// Whether `error` is `write`'s compare-and-set refusal: another write landed first.
pub(crate) fn changed(error: &ApiError) -> bool {
    error.code == ApiErrorCode::Conflict
        && error
            .details
            .as_ref()
            .and_then(|details| details.get("reason"))
            .and_then(|reason| reason.as_str())
            == Some("changed")
}

/// `load`, for a member only: anyone else meets the 404 an unknown code does.
async fn load_member(app: &App, req: &Req, caller: &str) -> Result<Lobby, ApiError> {
    let Some(code) = code_of(req) else {
        return Err(not_open());
    };
    let lobby = load(app, &code, caller).await?;
    if !is_member(&lobby, caller) {
        return Err(not_open());
    }
    Ok(lobby)
}

async fn load_open(app: &App, req: &Req, caller: &str) -> Result<Lobby, ApiError> {
    let lobby = load_member(app, req, caller).await?;
    if lobby.started_at.is_some() {
        return Err(started());
    }
    Ok(lobby)
}

/// Writes `next` over `read` (R3730000): one revision on, TTL from now (R3730004), only if nothing else
/// wrote since `read` (else `409 changed`). Then every member of either, and `also`, is told.
async fn write(app: &App, read: &Lobby, next: Lobby, also: &[&str]) -> Result<Lobby, ApiError> {
    let next = Lobby {
        rev: read.rev + 1,
        expires_at: now_ms() + ttl_of(&next.settings),
        ..next
    };
    let written = one_tx!(app.db, Some(&next.host), |t| t
        .lobbies_update(&next, read.rev)
        .await?)?;
    if !written {
        return Err(refuse_changed());
    }
    tell(app, &[read, &next], also);
    Ok(next)
}

/// R5476000: every profile whose feed holds a `lobbyInvite` for `code` and is not in `members` is told the
/// invite is gone, with their social frame after it so the bell's dot follows. Runs on the success path
/// after the lobby closed, started or expired (R7642000); a failure is logged, never fails the caller.
async fn tell_invite_gone(app: &App, code: &str, members: &[&str]) {
    let invitees = match one_tx!(app.db, |t| t.notifications_invitees(code).await?) {
        Ok(invitees) => invitees,
        Err(error) => {
            tracing::warn!(event = "lobby.invite_gone_failed", code = %code, message = %error);
            return;
        }
    };
    let ids: Vec<&str> = invitees
        .iter()
        .map(String::as_str)
        .filter(|id| !members.contains(id))
        .collect();
    if ids.is_empty() {
        return;
    }
    for id in &ids {
        send_lobby_invite_gone(app, id, code);
    }
    push_social(app, &ids);
}

/// R7642000: an expired lobby is closed for its invitations (R3730004, R5476000), so each reaped lobby that
/// never started has its invites retracted; a started one's went at its start. Runs once the reap committed.
pub(crate) async fn retract_expired(app: &App, reaped: &[Lobby]) {
    for lobby in reaped.iter().filter(|lobby| lobby.started_at.is_none()) {
        tell_invite_gone(app, &lobby.code, &members(lobby)).await;
    }
}

pub(crate) fn tell(app: &App, lobbies: &[&Lobby], also: &[&str]) {
    let mut ids: Vec<&str> = lobbies.iter().flat_map(|lobby| members(lobby)).collect();
    ids.extend_from_slice(also);
    ids.sort_unstable();
    ids.dedup();
    if let Some(lobby) = lobbies.first() {
        nudge_lobby(app, &ids, &lobby.code);
    }
}

// ---- What a reader is shown ----

fn deck_state(pick: Option<&LobbyPick>, ready: bool) -> &'static str {
    match (pick, ready) {
        (None, _) => "choosing",
        (Some(_), false) => "chosen",
        (Some(_), true) => "ready",
    }
}

fn pick_name(pick: &LobbyPick) -> Option<&str> {
    match &pick.frozen {
        FrozenChoice::Bo1 { deck } => Some(deck.name.as_str()),
        FrozenChoice::Bo3 { trio } => Some(trio.name.as_str()),
        FrozenChoice::Random { .. } | FrozenChoice::Jlards { .. } => None,
    }
}

/// The lobby as `caller` reads it (R3730000). Rule 7: a 1v1 opponent's deck shows only as its state, never
/// by name, as the queue never names it; a 2v2's other team's likewise, a teammate's by name (R3731000).
async fn view(app: &App, lobby: &Lobby, caller: &str) -> Result<Value, ApiError> {
    let ids: Vec<String> = members(lobby).into_iter().map(str::to_string).collect();
    let (profiles, standing) = one_tx!(app.db, |t| {
        let profiles = t.profiles_get_many(&ids).await?;
        let standing = standings(&mut t, app, caller, &profiles).await?;
        (profiles, standing)
    })?;
    let yours = place_of(lobby, caller);
    // Whose decks the caller sees by name: their own; in co-op everyone's; in a 2v2 their team's.
    let shown_at = |place: Place| match lobby.settings {
        LobbySettings::Duel { .. } => yours == Some(place),
        LobbySettings::Coop { .. } => true,
        LobbySettings::TwoVTwo => yours.is_some_and(|yours| team(yours) == team(place)),
    };
    let player = |id: &str| {
        profiles
            .iter()
            .find(|profile| profile.id == id)
            .map(|profile| {
                let status = standing.get(id).unwrap_or(&Standing::OFFLINE).status;
                json!({ "profileId": profile.id, "username": profile.username(), "status": status })
            })
            .unwrap_or(Value::Null)
    };
    let seat = |place: Place| {
        let pick = pick_at(lobby, place);
        let shown = pick.filter(|_| shown_at(place));
        json!({
            "role": role(place),
            "player": profile_at(lobby, place).map(player).unwrap_or(Value::Null),
            "state": deck_state(pick, ready_at(lobby, place)),
            "deck": shown.and_then(pick_name),
            "random": shown.is_some_and(|pick| matches!(pick.frozen, FrozenChoice::Random { .. })),
        })
    };
    let seats: Vec<Value> = places(lobby).iter().map(|place| seat(*place)).collect();
    let your_pick = yours.and_then(|place| pick_at(lobby, place));
    Ok(json!({
        "kind": "lobby",
        "code": lobby.code,
        "settings": lobby.settings,
        "expiresAt": lobby.expires_at,
        "you": yours.map(role),
        "yourPick": your_pick.map(|pick| &pick.choice),
        "seats": seats,
        "startedAt": lobby.started_at,
        "matchId": lobby.match_id,
        "seriesId": lobby.series_id,
    }))
}

/// R3730006: with no lobby under `code`, a classic room still open under it: a 1v1 room the caller may
/// join (a challenge's is its friend's alone, R1689000) or an unjoined co-op room; else 404.
async fn classic_room(app: &App, code: &str, caller: &str) -> Result<Value, ApiError> {
    let now = now_ms();
    let (room, coop) = one_tx!(app.db, |t| {
        let room = t.rooms_get(code).await?;
        let coop = t.duos_rooms_get(code).await?;
        (room, coop)
    })?;
    if let Some(room) = room.filter(|room| room.guest_profile_id.is_none() && room.expires_at > now) {
        crate::social::challenges::assert_may_join(app, code, caller)
            .await
            .map_err(|_| not_open())?;
        if let Some(host) = host_ref(app, &room.host_profile_id, caller).await? {
            return Ok(with_complexity(
                with_format(
                    json!({ "kind": "room", "code": room.code, "mode": room.mode, "host": host }),
                    room.host_format,
                ),
                room.host_complexity,
            ));
        }
    }
    if let Some(room) = coop.filter(|room| room.guest.is_none() && room.expires_at > now)
        && let Some(host) = host_ref(app, &room.host, caller).await?
    {
        return Ok(json!({
            "kind": "coopRoom",
            "code": room.code,
            "difficulty": room.difficulty,
            "host": host,
        }));
    }
    Err(not_open())
}

/// A room host as `caller` is shown them, or none when a block stands between them.
async fn host_ref(app: &App, host: &str, caller: &str) -> Result<Option<PlayerRef>, ApiError> {
    Ok(one_tx!(app.db, Some(host), |t| {
        if host != caller && t.blocks_between(host, caller).await? {
            None
        } else {
            t.profiles_get_by_id(host).await?.as_ref().map(PlayerRef::of)
        }
    })?)
}

// ---- The routes ----

thread_local! {
    static SCRIPTED_CODES: CodeScript = const { RefCell::new(None) };
}

/// The codes the next private lobbies mint, in tests: `actor/rooms.rs`'s script for 1v1 rooms, as
/// `duos/rooms.rs` keeps one for co-op rooms.
pub fn script_lobby_codes(codes: &[&str]) -> ScriptedRoomCodes {
    script_codes_in(&SCRIPTED_CODES, codes)
}

/// `POST /api/lobbies` (R3730000), `201 {code}`. R890000, R3730004: at most `MAX_OPEN_ROOMS_PER_HOST`
/// unstarted lobbies of each format, counted apart from rooms.
pub async fn create(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let settings = read_settings(app, &req.body)?;
    assert_open_to(&profile, &settings)?;
    assert_visitor_agreed(app, &profile).await?;
    assert_free_to_play(app, &profile.id).await?;
    let now = now_ms();
    let open = one_tx!(app.db, |t| {
        t.lobbies_count_open_by_host(&profile.id, settings.format(), now)
            .await?
    })?;
    if open >= MAX_OPEN_ROOMS_PER_HOST {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "you have too many lobbies open; close one or let one expire",
        ));
    }
    // The attempt's block moves only shared references, so the closure stays callable.
    let profile = &profile;
    let minted = mint_room(&SCRIPTED_CODES, |code| async move {
        let lobby = Lobby {
            code: code.clone(),
            host: profile.id.clone(),
            guest: None,
            settings,
            host_pick: None,
            guest_pick: None,
            host_ready: false,
            guest_ready: false,
            others: Default::default(),
            rev: 0,
            catalog_version: app.catalog.version.clone(),
            created_at: now,
            expires_at: now + ttl_of(&settings),
            match_id: None,
            series_id: None,
            started_at: None,
        };
        // R3730006: a code a room holds stays the room's, so an old link never meets a lobby.
        let created = one_tx!(app.db, |t| {
            t.rooms_get(&code).await?.is_none()
                && t.duos_rooms_get(&code).await?.is_none()
                && t.lobbies_create(&lobby).await?
        })?;
        Ok(if created { Some(code) } else { None })
    })
    .await?;
    let Some(code) = minted else {
        tracing::error!(event = "lobby.code.exhausted", attempts = ROOM_CODE_MINT_ATTEMPTS);
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "we couldn't make a lobby code; try again",
        ));
    };
    tracing::info!(event = "lobby.created", code = %code, hostProfileId = %profile.id, format = settings.format());
    Ok(json_response(201, json!({ "code": code })))
}

/// `GET /api/lobbies` (R3730004): the caller's unstarted lobbies, newest first (R1075000).
pub async fn mine(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let held = one_tx!(app.db, Some(&profile.id), |t| t
        .lobbies_of_member(&profile.id, now_ms())
        .await?)?;
    let lobbies: Vec<Value> = held
        .iter()
        .filter(|lobby| lobby.started_at.is_none())
        .filter_map(|lobby| {
            let place = place_of(lobby, &profile.id)?;
            Some(json!({
                "code": lobby.code,
                "settings": lobby.settings,
                "you": role(place),
                "expiresAt": lobby.expires_at,
            }))
        })
        .collect();
    Ok(ok(json!({ "lobbies": lobbies })))
}

/// `GET /api/lobbies/:code` (R3730000, R3730006): as a member or a visitor holding its code sees it (none
/// once full or started), else a classic room under the code.
pub async fn get_lobby(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let Some(code) = code_of(&req) else {
        return Err(not_open());
    };
    let loaded = load(app, &code, &profile.id).await;
    // R4008000: a member reading their own lobby is not guessing.
    let own = matches!(&loaded, Ok(lobby) if is_member(lobby, &profile.id));
    app.code_guesses.claim(&req, &profile.id, own)?;
    read_lobby(app, &profile, &code, loaded).await
}

async fn read_lobby(app: &App, profile: &Profile, code: &str, loaded: Result<Lobby, ApiError>) -> ApiResult {
    let profile_id = profile.id.as_str();
    match loaded {
        Ok(lobby) => {
            if !is_member(&lobby, profile_id) {
                if empty_place(&lobby).is_none() || lobby.started_at.is_some() {
                    return Err(not_open());
                }
                assert_open_to(profile, &lobby.settings)?;
            }
            Ok(ok(view(app, &lobby, profile_id).await?))
        }
        Err(error) if error.code == ApiErrorCode::NotFound => {
            let exists = one_tx!(app.db, |t| t.lobbies_get(code).await?.is_some())?;
            if exists {
                // A lobby the caller may not reach is never a room's code either.
                return Err(error);
            }
            let room = classic_room(app, code, profile_id).await?;
            // R10419000: a visitor joins no room.
            if is_visitor(profile) {
                return Err(visitor_refused(profile));
            }
            Ok(ok(room))
        }
        Err(error) => Err(error),
    }
}

/// `POST /api/lobbies/:code/enter` (R3730000): the caller takes the empty seat (a 2v2's first, R3731000).
pub async fn enter(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let Some(code) = code_of(&req) else {
        return Err(not_open());
    };
    let lobby = Box::pin(app.code_guesses.lookup(
        &req,
        &profile.id,
        load(app, &code, &profile.id),
        // R7618000: entering your own lobby is not a guess.
        |lobby| is_member(lobby, &profile.id),
    ))
    .await?;
    if lobby.host == profile.id {
        if lobby.started_at.is_some() {
            return Err(not_open());
        }
        return Err(conflict("own_lobby", "This is your lobby."));
    }
    if is_member(&lobby, &profile.id) {
        return Ok(ok(json!({ "code": lobby.code })));
    }
    if lobby.started_at.is_some() {
        return Err(not_open());
    }
    let Some(place) = empty_place(&lobby) else {
        return Err(refuse_full());
    };
    assert_open_to(&profile, &lobby.settings)?;
    assert_visitor_agreed(app, &profile).await?;
    assert_free_to_play(app, &profile.id).await?;
    // §9.4: a stale catalog is refused at every door into a match.
    if lobby.catalog_version != app.catalog.version {
        return Err(ApiError::new(ApiErrorCode::UpdateRequired, "update required"));
    }
    let mut next = lobby.clone();
    set_at(
        &mut next,
        place,
        LobbyMember {
            profile: Some(profile.id.clone()),
            ..LobbyMember::default()
        },
    );
    write(app, &lobby, next, &[]).await?;
    tracing::info!(event = "lobby.entered", code = %code, guestProfileId = %profile.id, seat = role(place));
    // R4233000: entering from the invite answers it, marking its row read, after the enter landed.
    mark_subject(app, &profile.id, &[NotificationKind::LobbyInvite], &code, None).await;
    Ok(ok(json!({ "code": lobby.code })))
}

/// `POST /api/lobbies/:code/leave` (R3730004): a guest frees their seat; the host leaving closes the lobby
/// (R110, R1075000). A started lobby is left to its TTL, so a Leave then would strand the others.
pub async fn leave(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let lobby = load_open(app, &req, &profile.id).await?;
    if lobby.host == profile.id {
        let deleted = one_tx!(app.db, |t| t.lobbies_delete(&lobby.code).await?)?;
        if deleted {
            tell(app, &[&lobby], &[]);
            tell_invite_gone(app, &lobby.code, &members(&lobby)).await;
            tracing::info!(event = "lobby.closed", code = %lobby.code, reason = "host_left");
        }
        return Ok(no_content());
    }
    let Some(place) = place_of(&lobby, &profile.id) else {
        return Err(not_open());
    };
    let mut next = lobby.clone();
    set_at(&mut next, place, LobbyMember::default());
    write(app, &lobby, next, &[]).await?;
    Ok(no_content())
}

/// `POST /api/lobbies/:code/remove` `{profileId}` (R3730004): the host frees a guest's seat, `204`.
pub async fn remove(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let removed = str(&req.body, "profileId")?.to_ascii_lowercase();
    let lobby = load_open(app, &req, &profile.id).await?;
    if lobby.host != profile.id {
        return Err(refuse_not_host());
    }
    let Some(place) = place_of(&lobby, &removed).filter(|place| *place != Place::Host) else {
        return Err(not_found("that player isn't in this lobby"));
    };
    let mut next = lobby.clone();
    set_at(&mut next, place, LobbyMember::default());
    write(app, &lobby, next, &[]).await?;
    tracing::info!(event = "lobby.removed", code = %lobby.code);
    Ok(no_content())
}

/// `POST /api/lobbies/:code/settings` (R3730003): the host's `{mode, cardFormat?, complexity?}` or `{difficulty}`. A
/// change takes every Ready off; a new mode takes the picks off too, a new card format or level only the
/// Readies (R6370000, R10807001). A 2v2 has nothing to set (R3731000).
pub async fn settings(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let lobby = load_open(app, &req, &profile.id).await?;
    if lobby.host != profile.id {
        return Err(refuse_not_host());
    }
    let next = match lobby.settings {
        LobbySettings::Duel { mode, .. } => {
            let asked = read_duel(app, &req.body)?;
            assert_open_to(&profile, &asked)?;
            if asked == lobby.settings {
                return Ok(no_content());
            }
            let LobbySettings::Duel { mode: asked_mode, .. } = asked else {
                return Err(ApiError::internal("a 1v1 lobby's settings read as another kind"));
            };
            let new_mode = asked_mode != mode;
            Lobby {
                settings: asked,
                host_pick: if new_mode { None } else { lobby.host_pick.clone() },
                guest_pick: if new_mode { None } else { lobby.guest_pick.clone() },
                host_ready: false,
                guest_ready: false,
                ..lobby.clone()
            }
        }
        LobbySettings::Coop { difficulty } => {
            no_card_format(&req.body)?;
            let asked = read_difficulty(&req.body)?;
            if asked == difficulty {
                return Ok(no_content());
            }
            Lobby {
                settings: LobbySettings::Coop { difficulty: asked },
                host_ready: false,
                guest_ready: false,
                ..lobby.clone()
            }
        }
        LobbySettings::TwoVTwo => return Err(bad_request("a 2v2 lobby has no settings")),
    };
    write(app, &lobby, next, &[]).await?;
    Ok(no_content())
}

/// `POST /api/lobbies/:code/pick` (R3730001): the caller's deck, trio or random deck, checked legal and
/// frozen now (R253): a 1v1 lobby takes Casual's body in its mode (R264, R10419000), others a co-op room's or a
/// ready-made deck (R10637001). A new pick takes the caller's Ready off.
pub async fn pick(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let lobby = load_open(app, &req, &profile.id).await?;
    let choice = match lobby.settings {
        LobbySettings::Duel { mode, .. } => {
            // R10419000: before anything about the deck, as Casual has it.
            if is_visitor(&profile) && !open_to_visitors(&req.body) {
                return Err(visitor_refused(&profile));
            }
            let choice = read_ticket_choice(app, &req.body, false)?;
            if choice.mode() != mode {
                return Err(mode_refusal(mode));
            }
            choice
        }
        LobbySettings::Coop { .. } | LobbySettings::TwoVTwo => {
            let saved = req.body.get("deckId").is_some_and(|id| !id.is_null());
            if saved && is_visitor(&profile) {
                return Err(visitor_refused(&profile));
            }
            read_team_choice(app, &req.body)?
        }
    };
    let frozen = freeze_ticket(app, &profile.id, &choice).await?;
    let Some(place) = place_of(&lobby, &profile.id) else {
        return Err(not_open());
    };
    let mut next = lobby.clone();
    set_at(
        &mut next,
        place,
        LobbyMember {
            profile: Some(profile.id.clone()),
            pick: Some(LobbyPick { choice, frozen }),
            ready: false,
        },
    );
    write(app, &lobby, next, &[]).await?;
    Ok(no_content())
}

/// `POST /api/lobbies/:code/ready` `{ready}` (R3730001): on only over a pick (`no_pick`). `204`.
pub async fn ready(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let wanted = match req.body.get("ready") {
        Some(Value::Bool(ready)) => *ready,
        _ => return Err(bad_request(r#""ready" must be true or false"#)),
    };
    let lobby = load_open(app, &req, &profile.id).await?;
    let Some(place) = place_of(&lobby, &profile.id) else {
        return Err(not_open());
    };
    if wanted && pick_at(&lobby, place).is_none() {
        return Err(conflict("no_pick", "Pick a deck first."));
    }
    let mut next = lobby.clone();
    let member = member_at(&lobby, place);
    set_at(
        &mut next,
        place,
        LobbyMember {
            ready: wanted,
            ..member
        },
    );
    write(app, &lobby, next, &[]).await?;
    Ok(no_content())
}

/// `POST /api/lobbies/:code/team` (R3731000): a 2v2 member, the host aside, moves to the other team's first
/// empty seat keeping their pick; every Ready goes off. Else `400`, `host_stays` or `team_full`.
pub async fn team_switch(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let lobby = load_open(app, &req, &profile.id).await?;
    if !two_v_two(&lobby) {
        return Err(bad_request("only a 2v2 lobby has teams"));
    }
    let Some(from) = place_of(&lobby, &profile.id) else {
        return Err(not_open());
    };
    if from == Place::Host {
        return Err(conflict("host_stays", "The host stays on their own team."));
    }
    let Some(to) = places(&lobby)
        .iter()
        .copied()
        .find(|place| team(*place) != team(from) && profile_at(&lobby, *place).is_none())
    else {
        return Err(conflict("team_full", "The other team is full."));
    };
    let mut next = lobby.clone();
    set_at(&mut next, to, member_at(&lobby, from));
    set_at(&mut next, from, LobbyMember::default());
    unready_all(&mut next);
    write(app, &lobby, next, &[]).await?;
    tracing::info!(event = "lobby.team_switched", code = %lobby.code, seat = role(to));
    Ok(no_content())
}

/// `POST /api/lobbies/:code/move` `{profileId, seat}` (R3731000): the host seats a member at `seat`
/// (`guest`, `guest2` or `guest3`), swapping with whoever sits there; every Ready goes off.
pub async fn move_member(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let moved = str(&req.body, "profileId")?.to_ascii_lowercase();
    let seat = str(&req.body, "seat")?;
    let lobby = load_open(app, &req, &profile.id).await?;
    if lobby.host != profile.id {
        return Err(refuse_not_host());
    }
    if !two_v_two(&lobby) {
        return Err(bad_request("only a 2v2 lobby has teams"));
    }
    let Some(to) = FOUR_SEATS
        .into_iter()
        .find(|place| *place != Place::Host && role(*place) == seat)
    else {
        return Err(bad_request(r#""seat" must be "guest", "guest2" or "guest3""#));
    };
    let Some(from) = place_of(&lobby, &moved).filter(|place| *place != Place::Host) else {
        return Err(not_found("that player isn't in this lobby"));
    };
    if from == to {
        return Ok(no_content());
    }
    let mut next = lobby.clone();
    set_at(&mut next, to, member_at(&lobby, from));
    set_at(&mut next, from, member_at(&lobby, to));
    unready_all(&mut next);
    write(app, &lobby, next, &[]).await?;
    tracing::info!(event = "lobby.member_moved", code = %lobby.code, seat = role(to));
    Ok(no_content())
}

/// `POST /api/lobbies/:code/invite` `{profileId}` (R3730005): a member invites a friend neither blocked
/// (in a 2v2, no member blocked, R3731000) into an empty seat, a toast over `/ws/social`, counted against
/// the challenges' `CHALLENGES_PER_HOUR`.
pub async fn invite(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let friend_id = str(&req.body, "profileId")?.to_ascii_lowercase();
    let now = now_ms();
    app.social
        .count_challenge(&profile.id, now, INVITE_ALLOWANCE_REFUSAL)?;
    let lobby = load_open(app, &req, &profile.id).await?;
    // A block with the friend refuses the invite for the host, or in a 2v2 any member; the inviter's own
    // friendship already says theirs.
    let guarded: Vec<&str> = if two_v_two(&lobby) {
        members(&lobby)
    } else {
        vec![lobby.host.as_str()]
    };
    let friends = one_tx!(app.db, Some(&profile.id), |t| {
        let mut unblocked = are_friends(&mut t, &profile.id, &friend_id).await?;
        // One read for every pair the loop below judges: each guarded member but the inviter
        // against the friend.
        let mut pairs: Vec<(String, String)> = Vec::new();
        for member in &guarded {
            if *member == profile.id {
                continue;
            }
            pairs.push((member.to_string(), friend_id.clone()));
        }
        let blocked: BTreeSet<(String, String)> = if pairs.is_empty() {
            BTreeSet::new()
        } else {
            t.blocks_between_many(&pairs).await?
        };
        for member in &guarded {
            if !unblocked || *member == profile.id {
                continue;
            }
            unblocked = !blocked.contains(&(member.to_string(), friend_id.clone()));
        }
        unblocked
    })?;
    if !friends {
        return Err(not_found("that player isn't your friend"));
    }
    if is_member(&lobby, &friend_id) {
        return Err(refuse_already_in());
    }
    if empty_place(&lobby).is_none() {
        return Err(refuse_full());
    }
    let from = serde_json::to_value(PlayerRef::of(&profile))
        .map_err(|error| ApiError::internal(error.to_string()))?;
    send_lobby_invite(app, &friend_id, &lobby.code, lobby.settings.format(), &from);
    tracing::info!(event = "lobby.invited", code = %lobby.code);
    // R4039000: kept in the friend's feed while the lobby stays open and unstarted.
    notify(
        app,
        vec![
            Notice::new(
                NotificationKind::LobbyInvite,
                &friend_id,
                &profile.id,
                &lobby.code,
            )
            .with(json!({ "format": lobby.settings.format() })),
        ],
    )
    .await;
    Ok(no_content())
}

/// R3731001: a 2v2's teams as the Duos match seats them, team A then B: the seed's coin
/// (`seat_coin_p1_first`, R1989000) puts the host's team first when it lands true. Only the seed goes in.
pub(crate) fn lineup<'a>(
    seed: &str,
    host_team: [&'a str; 2],
    other_team: [&'a str; 2],
) -> ([&'a str; 2], [&'a str; 2]) {
    if seat_coin_p1_first(seed) {
        (host_team, other_team)
    } else {
        (other_team, host_team)
    }
}

/// `POST /api/lobbies/:code/start` (R3730002): the host starts the game once every seat is filled and every
/// member ready (`not_ready`), `200 {matchId, seriesId}`. The Start is written first, compare-and-set, so
/// one Start wins and nothing changes the lobby under it; then every seat is reserved and the game starts
/// as a room's does (unranked, R604), the catalog, games and ledger checked again. A refusal takes the
/// Start back off. A 2v2's takes an end-to-end server's `seed` (R143). R5296000: everything after the
/// Start's write runs on its own task (`begin_game`), which outlives the request.
pub async fn start(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let lobby = load_open(app, &req, &profile.id).await?;
    if lobby.host != profile.id {
        return Err(refuse_not_host());
    }
    let seated: Option<Vec<(String, LobbyPick)>> = places(&lobby)
        .iter()
        .map(|place| {
            let id = profile_at(&lobby, *place)?;
            let pick = pick_at(&lobby, *place)?;
            ready_at(&lobby, *place).then(|| (id.to_string(), pick.clone()))
        })
        .collect();
    let Some(seated) = seated else {
        return Err(refuse_not_ready());
    };
    let seed = if two_v_two(&lobby) {
        Some(seed_override_of(app, &req.body)?.unwrap_or_else(new_seed))
    } else {
        None
    };
    // §9.4: a stale catalog is refused at every door into a match.
    if lobby.catalog_version != app.catalog.version {
        return Err(ApiError::new(ApiErrorCode::UpdateRequired, "update required"));
    }
    assert_free_to_play(app, &profile.id).await?;
    assert_no_visitor_shut_out(app, &seated).await?;

    let starting = write(
        app,
        &lobby,
        Lobby {
            started_at: Some(now_ms()),
            ..lobby.clone()
        },
        &[],
    )
    .await?;
    // R5296000: from the Start's write on, the start runs on its own task, so a cut-off request still ends
    // with the lobby holding its game or back to not started.
    let (match_id, series_id) = crate::app::spawn_start(
        app,
        begin_game(Arc::clone(app), lobby, starting, seated, seed, profile.id.clone()),
    )
    .await
    .map_err(|error| ApiError::internal(format!("the lobby's start stopped: {error}")))??;
    Ok(ok(json!({ "matchId": match_id, "seriesId": series_id })))
}

/// R10419000: once `GUEST_PLAY` is off no socket takes a visitor's key, so no Start seats one.
async fn assert_no_visitor_shut_out(app: &App, seated: &[(String, LobbyPick)]) -> Result<(), ApiError> {
    if app.env.guest_play {
        return Ok(());
    }
    let ids: Vec<String> = seated.iter().map(|(id, _)| id.clone()).collect();
    let profiles = one_tx!(app.db, |t| t.profiles_get_many(&ids).await?)?;
    refuse_shut_out(app, &profiles)
}

/// `assert_no_visitor_shut_out`, of profiles read already.
pub(crate) fn refuse_shut_out(app: &App, seated: &[Profile]) -> Result<(), ApiError> {
    if !app.env.guest_play && seated.iter().any(is_visitor) {
        return Err(conflict("guest_play_off", "That guest can't play right now."));
    }
    Ok(())
}

/// The refusals both the private and the Battlegrounds lobbies answer (SPEC §9.5, §18.12): one
/// copy of each sentence, so a wording fix lands once. Battlegrounds-local refusals (`in_lobby`,
/// `busy`, `offline`, `not_open`, `started`) stay where they are.
pub(crate) const INVITE_ALLOWANCE_REFUSAL: &str = "too many invites; try again later";

pub(crate) fn refuse_changed() -> ApiError {
    conflict("changed", "The lobby changed; try again.")
}

pub(crate) fn refuse_full() -> ApiError {
    conflict("full", "This lobby is full.")
}

pub(crate) fn refuse_already_in() -> ApiError {
    conflict("already_in", "They're already in this lobby.")
}

pub(crate) fn refuse_not_ready() -> ApiError {
    conflict("not_ready", "Every seat must be filled and ready.")
}

pub(crate) fn refuse_not_host() -> ApiError {
    conflict("not_host", "Only the host can do that.")
}

/// R6370000, R10807001: the host's pick with the lobby's card format, or its Jlore Jlards level, in place of its
/// own; another mode's pick as it is.
fn as_set(frozen: &FrozenChoice, card_format: FormatPick, complexity: Option<u8>) -> FrozenChoice {
    match frozen {
        FrozenChoice::Jlards { .. } => FrozenChoice::Jlards { complexity },
        FrozenChoice::Random { lean, .. } => FrozenChoice::Random {
            lean: *lean,
            format: card_format,
        },
        other => other.clone(),
    }
}

/// R3730002: the game a lobby's Start begins, from its `starting` write on; the Start is taken back off on
/// a refusal. R5296000: runs on its own task (`app::spawn_start`), so a cut-off request still ends with the
/// lobby holding its game or not started.
async fn begin_game(
    app: Arc<App>,
    lobby: Lobby,
    starting: Lobby,
    seated: Vec<(String, LobbyPick)>,
    seed: Option<String>,
    host_id: String,
) -> Result<(Option<String>, Option<String>), ApiError> {
    let app = &app;
    // The sentence a refusal for someone other than the host reads: a duel's other seat is the opponent, a co-op guest the teammate, a 2v2's others a player (R3730002, R3731000).
    let others_word = match lobby.settings {
        LobbySettings::Duel { .. } => "Your opponent is playing another game right now.",
        LobbySettings::Coop { .. } => "Your teammate is playing another game right now.",
        LobbySettings::TwoVTwo => "A player is playing another game right now.",
    };
    // [[R6244000]]: `start_coop_match` runs on its own task, so its busy refusal must own what it
    // reads; each door below moves its own copy.
    let refusal_host = host_id.clone();
    let refusal = move |taken: &Taken| {
        if taken.profile == refusal_host || taken.seat.is_none() {
            seat_refusal(taken)
        } else {
            conflict("busy", others_word)
        }
    };
    let began: Result<(Option<String>, Option<String>), ApiError> = match lobby.settings {
        LobbySettings::Duel {
            card_format,
            complexity,
            ..
        } => Box::pin(start_lobby_room(
            app,
            &lobby.code,
            &seated[0].0,
            &as_set(&seated[0].1.frozen, card_format, complexity),
            &seated[1].0,
            &seated[1].1.frozen,
            refusal,
        ))
        .await
        .map(|started| (started.match_id, started.series_id)),
        LobbySettings::Coop { .. } | LobbySettings::TwoVTwo => {
            async {
                let choices = seated
                    .iter()
                    .map(|(_, pick)| duos_choice_of(pick.frozen.clone(), &lobby.catalog_version))
                    .collect::<Result<Vec<_>, ApiError>>()?;
                let match_id = new_uuid();
                // The host a1 against the AI team, or a 2v2's teams as its coin lines them up (R3731001).
                let at = |id: &str| seated.iter().position(|(held, _)| held == id).unwrap_or(0);
                let ids: Vec<&str> = seated.iter().map(|(id, _)| id.as_str()).collect();
                let (team_a, team_b) = match (&lobby.settings, &seed) {
                    (LobbySettings::TwoVTwo, Some(seed)) => {
                        let (a, b) = lineup(seed, [ids[0], ids[1]], [ids[2], ids[3]]);
                        (a, Some(b))
                    }
                    _ => ([ids[0], ids[1]], None),
                };
                let difficulty = match lobby.settings {
                    LobbySettings::Coop { difficulty } => difficulty,
                    // R3731002: a 2v2 has no AI team; its row stores the lowest tier, never read.
                    _ => Difficulty::Easy,
                };
                let outcome = start_coop_match(
                    app,
                    CoopStart {
                        match_id: match_id.clone(),
                        a1: team_a[0],
                        a2: team_a[1],
                        host_choice: &choices[at(team_a[0])],
                        guest_choice: &choices[at(team_a[1])],
                        difficulty,
                        seed: seed.clone(),
                        claim_room: None,
                        team_b: team_b.map(|b| CoopTeamB {
                            b1: b[0],
                            b2: b[1],
                            b1_choice: &choices[at(b[0])],
                            b2_choice: &choices[at(b[1])],
                        }),
                    },
                    move |taken| refusal(&taken),
                )
                .await?;
                match outcome {
                    CoopStartOutcome::Started => Ok((Some(match_id), None)),
                    // No room is claimed, so neither is ever answered; read as a seat taken.
                    CoopStartOutcome::Blocked | CoopStartOutcome::Unavailable => Err(already_in_match()),
                }
            }
            .await
        }
    };
    let (match_id, series_id) = match began {
        Ok(began) => began,
        Err(error) => {
            let back = Lobby {
                started_at: None,
                ..starting.clone()
            };
            if let Err(revert) = write(app, &starting, back, &[]).await {
                tracing::error!(event = "lobby.start_revert_failed", code = %lobby.code, message = %revert.message);
            }
            return Err(error);
        }
    };
    let begun = Lobby {
        match_id: match_id.clone(),
        series_id: series_id.clone(),
        ..starting.clone()
    };
    if let Err(error) = write(app, &starting, begun, &[]).await {
        // The game has started; a guest's next read of the lobby misses only where it is.
        tracing::error!(event = "lobby.start_record_failed", code = %lobby.code, message = %error.message);
    }
    // R5476000: the game is recorded, so every invited friend not seated hears the invite is gone. A
    // refused Start returned above, with the lobby given back (R3730002).
    let seated_ids: Vec<&str> = seated.iter().map(|(id, _)| id.as_str()).collect();
    tell_invite_gone(app, &lobby.code, &seated_ids).await;
    tracing::info!(
        event = "lobby.started",
        code = %lobby.code,
        matchId = ?match_id,
        seriesId = ?series_id,
    );
    Ok((match_id, series_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reason_of(error: &ApiError) -> &str {
        error
            .details
            .as_ref()
            .and_then(|details| details.get("reason"))
            .and_then(|reason| reason.as_str())
            .expect("a shared lobby refusal carries a reason")
    }

    /// The drift guard for the six sentences both lobbies share (SPEC §9.5, §18.12): there is one
    /// copy of each, so a one-lobby edit fails here rather than shipping two versions of one rule.
    #[test]
    fn shared_lobby_refusals_match_both_lobbies() {
        let cases = [
            (refuse_changed(), "changed", "The lobby changed; try again."),
            (refuse_full(), "full", "This lobby is full."),
            (
                refuse_already_in(),
                "already_in",
                "They're already in this lobby.",
            ),
            (
                refuse_not_ready(),
                "not_ready",
                "Every seat must be filled and ready.",
            ),
            (refuse_not_host(), "not_host", "Only the host can do that."),
        ];
        for (error, reason, message) in cases {
            assert_eq!(reason_of(&error), reason);
            assert_eq!(error.message, message);
        }
        assert_eq!(INVITE_ALLOWANCE_REFUSAL, "too many invites; try again later");
    }
}
