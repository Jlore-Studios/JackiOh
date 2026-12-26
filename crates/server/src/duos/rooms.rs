//! Duos co-op rooms (fullsend SPEC S6, B33, B34, B42): `POST /api/duos/rooms`, `GET` and `DELETE`
//! `/api/duos/rooms/:code`, `POST /api/duos/rooms/:code/join` and `GET /api/duos/live`, all
//! `AuthLevel::Active`. A room uses a `ROOM_CODE_LENGTH` code (R79, R104, R149). The host's choice is
//! frozen when made (R253). Players must be free to play (R1065000); join reserves both seats (R1523000),
//! claims the room in one statement (a race's loser is told it is full) and starts the match, host a1,
//! guest a2. Co-op matches are unranked; the result lives on the match row (B40). Blocks (§9.4, §13.9)
//! make rooms appear unknown; a joined room shows only to members. Stale catalogs return `409
//! update_required` (§9.4); matches are pinned to their catalog (R767000). Join refusals are `409` with
//! code `full` or `own_room` (S6), as `social::refused` writes them.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, LazyLock, Mutex};

use indexmap::IndexMap;
use serde_json::{Value, json};

use jackioh_engine::config::Difficulty;

use crate::actor::contracts::one_tx;
use crate::actor::registry::panic_text;
use crate::api::collection::caller_profile;
use crate::api::crypto::{is_well_formed_code, normalize_code, random_code};
use crate::api::decks::{
    FrozenChoice, ModeChoiceInput, assert_free_to_play, freeze_choice, join_refusal, lean_of,
    read_mode_choice,
};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, json as json_response, lock, ok,
};
use crate::api::queue::{forget_e2e_holds, new_seed, new_uuid, seed_override_of};
use crate::app::{App, now_ms};
use crate::config::{DUOS_ROOM_TTL_MS, MAX_OPEN_ROOMS_PER_HOST, ROOM_CODE_LENGTH, ROOM_CODE_MINT_ATTEMPTS};
use crate::duos::engine::{self, Pinned, TeamBChoices};
use crate::duos::live_match_of;
use crate::duos::registry::registry;
use crate::duos::store::{DuosChoice, DuosMatch, DuosRoom, DuosRoomClaimOutcome};
use crate::seats::{Seat, Taken};
use crate::social::{no_content, refused};

// R143: the end-to-end mode's optional seed, held from the create to the join

#[derive(Clone, Debug)]
struct HeldSeed {
    seed: String,
    expires_at: i64,
}

/// SPEC §11 R143, as `actor/rooms.rs` keeps it for a 1v1 room: a seeded end-to-end room's seed waits here,
/// by code, until its join (a room row carries no seed). `seed_override_of` refuses the field outside
/// end-to-end mode, so a production process keeps this map empty.
static E2E_SEED_BY_ROOM: LazyLock<Mutex<IndexMap<String, HeldSeed>>> =
    LazyLock::new(|| Mutex::new(IndexMap::new()));

fn remember_seed(code: &str, seed: &str, expires_at: i64, now: i64) {
    let mut held = lock(&E2E_SEED_BY_ROOM);
    held.retain(|_, entry| entry.expires_at > now);
    held.insert(
        code.to_string(),
        HeldSeed {
            seed: seed.to_string(),
            expires_at,
        },
    );
}

fn take_seed(code: &str, joiner_seed: Option<String>) -> Option<String> {
    match lock(&E2E_SEED_BY_ROOM).shift_remove(code) {
        Some(entry) => Some(entry.seed),
        None => joiner_seed,
    }
}

fn forget_seed(code: &str) {
    lock(&E2E_SEED_BY_ROOM).shift_remove(code);
}

thread_local! {
    static SCRIPTED_CODES: RefCell<Option<ScriptedCodes>> = const { RefCell::new(None) };
}

struct ScriptedCodes {
    codes: Vec<String>,
    minted: usize,
}

pub fn script_room_codes(codes: &[&str]) -> ScriptedRoomCodes {
    let codes = codes.iter().map(|code| (*code).to_string()).collect();
    SCRIPTED_CODES.with(|scripted| *scripted.borrow_mut() = Some(ScriptedCodes { codes, minted: 0 }));
    ScriptedRoomCodes { _private: () }
}

pub struct ScriptedRoomCodes {
    _private: (),
}

impl Drop for ScriptedRoomCodes {
    fn drop(&mut self) {
        SCRIPTED_CODES.with(|scripted| *scripted.borrow_mut() = None);
    }
}

fn mint_code() -> String {
    SCRIPTED_CODES.with(|scripted| {
        let mut scripted = scripted.borrow_mut();
        match scripted.as_mut() {
            Some(script) if !script.codes.is_empty() => {
                let code = script.codes[script.minted.min(script.codes.len() - 1)].clone();
                script.minted += 1;
                code
            }
            _ => random_code(ROOM_CODE_LENGTH),
        }
    })
}

// ---- Reading a request ----

/// S6: `difficulty`, one of §9.9's tiers; a lobby's settings read it too (R3730003).
pub(crate) fn read_difficulty(body: &Value) -> Result<Difficulty, ApiError> {
    body.get("difficulty")
        .and_then(Value::as_str)
        .and_then(|text| text.parse::<Difficulty>().ok())
        .ok_or_else(|| bad_request(r#""difficulty" must be "easy", "medium" or "hard""#))
}

/// S6: exactly one of `deckId` or `random: true` (with lean, R924000, R1372); a lobby's pick too (R3730001).
pub(crate) fn read_choice(body: &Value) -> Result<ModeChoiceInput, ApiError> {
    let deck_id = body.get("deckId").filter(|value| !value.is_null());
    let random = match body.get("random") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(random)) => *random,
        Some(_) => return Err(bad_request(r#""random" must be true or false"#)),
    };
    match (deck_id, random) {
        (Some(deck_id), false) => read_mode_choice(&json!({ "mode": "bo1", "deckId": deck_id })),
        // R6370000: co-op has no All Random mode to pair formats in; its random deck deals from every set.
        (None, true) => Ok(ModeChoiceInput::Random {
            lean: lean_of(body)?,
            format: jackioh_engine::FormatPick::All,
        }),
        _ => Err(bad_request(
            r#"send exactly one of "deckId" (one of your decks) and "random": true"#,
        )),
    }
}

/// R253: the deck is checked legal now, under the running catalog, and frozen with its version.
async fn freeze(app: &App, profile_id: &str, choice: &ModeChoiceInput) -> Result<DuosChoice, ApiError> {
    duos_choice_of(
        freeze_choice(app, profile_id, choice).await?,
        &app.catalog.version,
    )
}

/// A frozen choice as a co-op seat holds it, with the catalog it was checked against (R3730002).
pub(crate) fn duos_choice_of(frozen: FrozenChoice, catalog_version: &str) -> Result<DuosChoice, ApiError> {
    match frozen {
        FrozenChoice::Bo1 { deck } => Ok(DuosChoice::Deck {
            deck,
            catalog_version: catalog_version.to_string(),
        }),
        FrozenChoice::Random { lean, .. } => Ok(DuosChoice::Random { lean }),
        FrozenChoice::Bo3 { .. } => Err(ApiError::internal("a trio reached a co-op room")),
    }
}

pub(crate) fn code_of(req: &Req) -> Option<String> {
    let code = normalize_code(req.params.get("code").map(String::as_str).unwrap_or(""));
    is_well_formed_code(&code, ROOM_CODE_LENGTH).then_some(code)
}

fn not_open() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "that co-op lobby isn't open")
}

/// A room `caller` may read or join: joined, or unjoined and unexpired (B34), and unblocked (§13.9).
async fn room_of(app: &App, req: &Req, caller: &str) -> Result<DuosRoom, ApiError> {
    let Some(code) = code_of(req) else {
        return Err(not_open());
    };
    let (room, blocked) = one_tx!(app.db, |t| {
        let room = t.duos_rooms_get(&code).await?;
        let blocked = match &room {
            Some(room) if room.host != caller => t.blocks_between(&room.host, caller).await?,
            _ => false,
        };
        (room, blocked)
    })?;
    match room {
        Some(room) if !blocked && (room.guest.is_some() || room.expires_at > now_ms()) => Ok(room),
        _ => Err(not_open()),
    }
}

// ---- The routes ----

pub async fn create(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let difficulty = read_difficulty(&req.body)?;
    let choice = read_choice(&req.body)?;
    // R143: read before any work, so a production caller gets its 400 without a room being made.
    let seed = seed_override_of(app, &req.body)?;
    assert_free_to_play(app, &profile.id).await?;
    let host_choice = freeze(app, &profile.id, &choice).await?;

    let now = now_ms();
    let expires_at = now + DUOS_ROOM_TTL_MS;

    // R890000, R1047002: one host holds at most `MAX_OPEN_ROOMS_PER_HOST` unjoined co-op rooms.
    let open = one_tx!(app.db, Some(&profile.id), |t| t
        .duos_rooms_count_open_by_host(&profile.id, now)
        .await?)?;
    if open >= MAX_OPEN_ROOMS_PER_HOST {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "you have too many co-op rooms open; wait for someone to join or let one expire",
        ));
    }

    for _attempt in 0..ROOM_CODE_MINT_ATTEMPTS {
        let code = mint_code();
        let room = DuosRoom {
            code: code.clone(),
            host: profile.id.clone(),
            guest: None,
            difficulty,
            host_choice: host_choice.clone(),
            guest_choice: None,
            match_id: None,
            created_at: now,
            expires_at,
        };
        // R3730006: a code a private lobby or a 1v1 room holds is taken, so a co-op room never shares it.
        let created = one_tx!(app.db, |t| {
            t.lobbies_get(&code).await?.is_none()
                && t.rooms_get(&code).await?.is_none()
                && t.duos_rooms_create(&room).await?
        })?;
        if !created {
            continue;
        }
        if let Some(seed) = seed.as_deref() {
            remember_seed(&code, seed, expires_at, now);
        }
        tracing::info!(event = "duos.room.created", code = %code, hostProfileId = %profile.id, difficulty = %difficulty);
        return Ok(json_response(201, json!({ "code": code })));
    }
    tracing::error!(
        event = "duos.room.code.exhausted",
        attempts = ROOM_CODE_MINT_ATTEMPTS
    );
    Err(ApiError::new(
        ApiErrorCode::Unavailable,
        "we couldn't make a lobby code; try again",
    ))
}

pub async fn get_room(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let found = room_of(app, &req, &profile.id).await;
    // R4008000: the host and the guest reading their own room are not guessing.
    let own = matches!(&found, Ok(room) if room.host == profile.id || room.guest.as_deref() == Some(profile.id.as_str()));
    app.code_guesses.claim(&req, &profile.id, own)?;
    room_view(app, &profile.id, found).await
}

async fn room_view(app: &App, profile_id: &str, found: Result<DuosRoom, ApiError>) -> ApiResult {
    let room = found?;
    // §13.9: a joined room is its two people's; to anyone else it is as gone as an unknown code.
    let member = room.host == profile_id || room.guest.as_deref() == Some(profile_id);
    if room.guest.is_some() && !member {
        return Err(not_open());
    }
    let ids: Vec<String> = std::iter::once(room.host.clone())
        .chain(room.guest.clone())
        .collect();
    let profiles = one_tx!(app.db, |t| t.profiles_get_many(&ids).await?)?;
    // R1436: a player is shown by profile id and username.
    let player = |id: &str| {
        profiles
            .iter()
            .find(|profile| profile.id == id)
            .map(|profile| json!({ "profileId": profile.id, "username": profile.username() }))
            .unwrap_or(Value::Null)
    };
    Ok(ok(json!({
        "code": room.code,
        "difficulty": room.difficulty,
        "host": player(&room.host),
        "guest": room.guest.as_deref().map(&player).unwrap_or(Value::Null),
        "matchId": room.match_id,
    })))
}

/// What a co-op match starts from. Play again (R2092000, `duos::again`) has no room or seed.
pub(crate) struct CoopStart<'a> {
    pub match_id: String,
    pub a1: &'a str,
    pub a2: &'a str,
    pub host_choice: &'a DuosChoice,
    pub guest_choice: &'a DuosChoice,
    pub difficulty: Difficulty,
    pub seed: Option<String>,
    pub claim_room: Option<String>,
    /// R3731002: a 2v2's team B; none for the AI team at `difficulty`.
    pub team_b: Option<CoopTeamB<'a>>,
}

/// R3731002: a 2v2's team B, its two people and their picks.
#[derive(Clone, Copy)]
pub(crate) struct CoopTeamB<'a> {
    pub b1: &'a str,
    pub b2: &'a str,
    pub b1_choice: &'a DuosChoice,
    pub b2_choice: &'a DuosChoice,
}

/// [[R6244000]]: what `run_coop_start` owns on its task: every borrow of `CoopStart` cloned, so the
/// request may go away while the start runs to its end.
pub(crate) struct CoopStartOwned {
    pub match_id: String,
    pub a1: String,
    pub a2: String,
    pub host_choice: DuosChoice,
    pub guest_choice: DuosChoice,
    pub difficulty: Difficulty,
    pub joiner_seed: Option<String>,
    pub claim_room: Option<String>,
    /// R3731002: a 2v2's team B; none for the AI team at `difficulty`.
    pub team_b: Option<CoopTeamBOwned>,
}

/// [[R6244000]]: the owned half of `CoopTeamB` for `CoopStartOwned`.
pub(crate) struct CoopTeamBOwned {
    pub b1: String,
    pub b2: String,
    pub b1_choice: DuosChoice,
    pub b2_choice: DuosChoice,
}

/// What `start_coop_match`'s transaction found. `Blocked` and `Unavailable` are the room claim's.
pub(crate) enum CoopStartOutcome {
    Started,
    Blocked,
    Unavailable,
}

/// Starts one co-op match for `a1` and `a2` (host is a1, §13.9), shared with Play again (R2092000), or a
/// 2v2 with `team_b` (R3731002). [[R6244000]]: from the seat reserve on the start runs on its own task
/// (`app::spawn_start`), so a request cut off midway still ends with the game started or the join undone.
pub(crate) async fn start_coop_match(
    app: &Arc<App>,
    start: CoopStart<'_>,
    busy: impl FnOnce(Taken) -> ApiError + Send + 'static,
) -> Result<CoopStartOutcome, ApiError> {
    let task = CoopStartOwned {
        match_id: start.match_id.clone(),
        a1: start.a1.to_string(),
        a2: start.a2.to_string(),
        host_choice: start.host_choice.clone(),
        guest_choice: start.guest_choice.clone(),
        difficulty: start.difficulty,
        joiner_seed: start.seed.clone(),
        claim_room: start.claim_room.clone(),
        team_b: start.team_b.map(|team_b| CoopTeamBOwned {
            b1: team_b.b1.to_string(),
            b2: team_b.b2.to_string(),
            b1_choice: team_b.b1_choice.clone(),
            b2_choice: team_b.b2_choice.clone(),
        }),
    };
    let task_app = Arc::clone(app);
    crate::app::spawn_start(app, async move { run_coop_start(&task_app, task, busy).await })
        .await
        .map_err(|error| ApiError::internal(format!("the co-op start stopped: {error}")))?
}

/// [[R6244000]]: the co-op start itself, on its own task: pins the running catalog (R767000), deals and
/// begins under `catch_unwind`, reserves every seat (R1523000), and in one transaction claims the room,
/// writes the match row and cancels open tickets. The actor starts after commit.
async fn run_coop_start(
    app: &Arc<App>,
    start: CoopStartOwned,
    busy: impl FnOnce(Taken) -> ApiError,
) -> Result<CoopStartOutcome, ApiError> {
    // Match is pinned to running catalog (R767000) and settled before writing.
    let catalog_version = app.catalog.version.clone();
    let pinned = Pinned::of(&catalog_version).map_err(|reason| {
        ApiError::internal(format!(
            "the running catalog {catalog_version} cannot be played: {reason}"
        ))
    })?;
    // R1523000: every person's seat before writing. A busy seat meets the `busy` refusal (R1065000).
    let mut people = vec![start.a1.as_str(), start.a2.as_str()];
    if let Some(team_b) = &start.team_b {
        people.extend([team_b.b1.as_str(), team_b.b2.as_str()]);
    }
    let lease = app
        .seats
        .reserve(&people, Seat::Duos(start.match_id.clone()))
        .map_err(busy)?;
    // R143: the held end-to-end seed is consumed here, at the same relative point as before (after the
    // request-side checks, before the claim), as the 1v1 join's `take_seed_for_room` runs on-task.
    let seed = match &start.claim_room {
        Some(code) => take_seed(code, start.joiner_seed),
        None => start.joiner_seed,
    }
    .unwrap_or_else(new_seed);
    let team_b = match &start.team_b {
        Some(team_b) => TeamBChoices::People {
            b1: &team_b.b1_choice,
            b2: &team_b.b2_choice,
        },
        None => TeamBChoices::Ai(start.difficulty),
    };
    let options = catch_unwind(AssertUnwindSafe(|| {
        engine::match_options(
            pinned,
            &catalog_version,
            &seed,
            team_b,
            &start.host_choice,
            &start.guest_choice,
        )
    }))
    .map_err(|payload| ApiError::internal(panic_text(payload)))?;
    let now = now_ms();
    let row = DuosMatch {
        id: start.match_id.clone(),
        seed,
        a1: start.a1.clone(),
        a2: start.a2.clone(),
        b1: start
            .team_b
            .as_ref()
            .map(|team_b| team_b.b1.clone())
            .unwrap_or_default(),
        b2: start
            .team_b
            .as_ref()
            .map(|team_b| team_b.b2.clone())
            .unwrap_or_default(),
        difficulty: start.difficulty,
        options,
        created_at: now,
        ended_at: None,
        result: None,
    };
    let state = catch_unwind(AssertUnwindSafe(|| {
        engine::create_and_begin(pinned, &engine::create_options(&row))
    }))
    .map_err(|payload| ApiError::internal(panic_text(payload)))?
    .map_err(ApiError::internal)?;

    // Single claim (B33) and match row in one transaction; fences on epoch (R1523000), cancels open
    // tickets (R1065000).
    let outcome = one_tx!(app.db, |t| {
        t.seats_fence(app.seats.epoch()).await?;
        if let Some(code) = start.claim_room.as_deref() {
            match t
                .duos_rooms_claim(code, &start.a2, &start.guest_choice, &start.match_id, now)
                .await?
            {
                DuosRoomClaimOutcome::Claimed(_) => {}
                // `return` leaves the macro's async block before its commit, so nothing is written; the
                // caller commits the lease only on `Started`.
                DuosRoomClaimOutcome::Blocked => return Ok(CoopStartOutcome::Blocked),
                DuosRoomClaimOutcome::Unavailable => return Ok(CoopStartOutcome::Unavailable),
            }
        }
        t.duos_matches_create(&row).await?;
        for profile_id in &people {
            if let Some(stale) = t.tickets_open_for_profile(profile_id).await? {
                t.tickets_cancel(&stale.id, now).await?;
                forget_e2e_holds(&stale.id);
            }
        }
        CoopStartOutcome::Started
    })?;
    match outcome {
        CoopStartOutcome::Started => {
            // R1523000: the record holds the match now, so the ledger holds both seats until its end.
            lease.commit();
            registry(app).start(app, row, state, pinned).await;
        }
        CoopStartOutcome::Blocked | CoopStartOutcome::Unavailable => {}
    }
    Ok(outcome)
}

/// `POST /api/duos/rooms/:code/join` (B33): claims the room and starts the match, `200 { matchId }`. Joined
/// `409 full`; the host's own room `409 own_room`.
pub async fn join(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let choice = read_choice(&req.body)?;
    let joiner_seed = seed_override_of(app, &req.body)?;
    let room = app
        .code_guesses
        .lookup(
            &req,
            &profile.id,
            room_of(app, &req, &profile.id),
            // R7618000: joining your own room is not a guess.
            |room| room.host == profile.id,
        )
        .await?;
    if room.host == profile.id {
        return refused(
            409,
            "own_room",
            "you made that lobby; wait for your teammate to join",
        );
    }
    if room.guest.is_some() {
        return refused(409, "full", "someone already joined that lobby");
    }
    // §9.4: a stale catalog is refused at every door into a match; the host's deck was checked against the
    // catalog it was frozen under.
    if let DuosChoice::Deck { catalog_version, .. } = &room.host_choice
        && *catalog_version != app.catalog.version
    {
        return Err(ApiError::with_details(
            ApiErrorCode::UpdateRequired,
            "update required",
            json!({ "expected": app.catalog.version, "received": catalog_version }),
        ));
    }
    assert_free_to_play(app, &profile.id).await?;
    let guest_choice = freeze(app, &profile.id, &choice).await?;

    let match_id = new_uuid();
    // [[R6244000]]: the start runs on its own task, so the busy refusal must own what it reads.
    let busy_profile = profile.id.clone();
    let outcome = start_coop_match(
        app,
        CoopStart {
            match_id: match_id.clone(),
            a1: &room.host,
            a2: &profile.id,
            host_choice: &room.host_choice,
            guest_choice: &guest_choice,
            difficulty: room.difficulty,
            seed: joiner_seed,
            claim_room: Some(room.code.clone()),
            team_b: None,
        },
        // R1523000: a guest who holds a game meets `assert_free_to_play`'s refusal, a host the host's
        // (R1065000).
        move |taken| join_refusal(&busy_profile, &taken),
    )
    .await?;
    match outcome {
        CoopStartOutcome::Started => {}
        CoopStartOutcome::Blocked => return Err(not_open()),
        CoopStartOutcome::Unavailable => {
            return refused(409, "full", "someone already joined that lobby");
        }
    }
    tracing::info!(
        event = "duos.room.joined",
        code = %room.code,
        matchId = %match_id,
        guestProfileId = %profile.id,
    );
    Ok(ok(json!({ "matchId": match_id })))
}

/// `DELETE /api/duos/rooms/:code` (B34): the host frees an unjoined room, `204`; joined is `409 full`.
pub async fn cancel(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let Some(code) = code_of(&req) else {
        return Err(not_open());
    };
    let room = one_tx!(app.db, |t| t.duos_rooms_get(&code).await?)?;
    // A lapsed unjoined room reads as missing, as `room_of` reads it.
    let Some(room) =
        room.filter(|room| room.host == profile.id && (room.guest.is_some() || room.expires_at > now_ms()))
    else {
        app.code_guesses.claim(&req, &profile.id, false)?;
        return Err(not_open());
    };
    if room.guest.is_some() {
        return refused(409, "full", "someone already joined that lobby");
    }
    let deleted = one_tx!(app.db, Some(&profile.id), |t| t
        .duos_rooms_delete(&code, &profile.id)
        .await?)?;
    if !deleted {
        // A guest's claim landed between the read and the delete.
        return refused(409, "full", "someone already joined that lobby");
    }
    forget_seed(&code);
    tracing::info!(event = "duos.room.cancelled", code = %code);
    Ok(no_content())
}

/// `GET /api/duos/live` (B42): the caller's live co-op match, so the shell can offer the way back.
pub async fn live(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let match_id = live_match_of(app, &profile.id).await?;
    Ok(ok(json!({ "matchId": match_id })))
}
