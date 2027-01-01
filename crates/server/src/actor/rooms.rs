//! The room-code challenge (SPEC §9.5, R79) in the queue's modes (R264), under the queue's rules: an
//! active account (§9.4) in no match, unfinished series or live co-op match (R1065000), its deck validated
//! (§9.4, R253) and frozen into the room (§9.5, §9.8). `rooms_claim` is the atomic single-claim: a join
//! race's loser gets a 409, never a second match. A joiner plays the room's mode or is refused with it
//! named; All Random deals both decks (R258), Conquest makes the series (R259). R1075000: `mine` and
//! `cancel`. Surface contract: docs/v0.3.0/SURFACE.md §4.1.

use std::cell::RefCell;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::LocalKey;

use indexmap::IndexMap;
use serde_json::{Value, json};

use jackioh_engine::{Format, FormatPick, LeanPick, PlayerId, pick_portrait_from_seed};
use jackioh_shared::formats::resolve_format;

use crate::actor::engine::deal_random_deck_in;
use crate::api::crypto::{is_well_formed_code, normalize_code, random_code};
use crate::api::decks::{
    FrozenChoice, already_in_match, assert_free_to_play, format_played, freeze_choice, host_busy,
    join_refusal, read_mode_choice,
};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, caller_of, json as json_response};
use crate::api::queue::{new_seed, new_uuid, seat_coin_p1_first, seat_override_of, seed_override_of};
use crate::api::series::start_series;
use crate::bot_api::people_store::{PeopleSeatKind, PeopleSeatRow};
use jackioh_shared::series::{NewSeriesInput, NewSeriesSide};
// The server's one clock (SURFACE §11.3), via tokio's, so a paused test moves every "now" together.
use crate::app::{App, now_ms};
use crate::config::{
    MAX_OPEN_ROOMS_PER_HOST, ROOM_CODE_LENGTH, ROOM_CODE_MINT_ATTEMPTS, ROOM_CODE_TTL_SECONDS,
};
use crate::db::store::{MatchSeat, QueueMode, Room, SeriesRow, StartMatchInput};
use crate::loadout::DeckSlots;
use crate::seats::{Seat, Taken};
use crate::social::live::push_social;
use jackioh_shared::deck::FrozenDeck;

#[derive(Clone, Debug)]
struct HeldSeed {
    seed: String,
    seat: Option<PlayerId>,
    expires_at: i64,
}

/// SPEC §11 R143: the e2e seed, held from create to join: a test-mode field must not enter what
/// `src/db/**` persists. `seed_override_of` refuses it outside e2e, so production keeps this empty.
static E2E_SEED_BY_ROOM: LazyLock<Mutex<IndexMap<String, HeldSeed>>> =
    LazyLock::new(|| Mutex::new(IndexMap::new()));

/// The map above, recovered from a poisoned lock (a panic elsewhere never loses the seeds).
fn seeds() -> std::sync::MutexGuard<'static, IndexMap<String, HeldSeed>> {
    match E2E_SEED_BY_ROOM.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub fn e2e_room_seed_count() -> usize {
    seeds().len()
}

/// A room never joined has no claim to clear its seed, so stale seeds drop as rooms are made.
fn remember_seed(code: &str, seed: &str, seat: Option<PlayerId>, expires_at: i64, now: i64) {
    let mut held = seeds();
    held.retain(|_, entry| entry.expires_at > now);
    held.insert(
        code.to_string(),
        HeldSeed {
            seed: seed.to_string(),
            seat,
            expires_at,
        },
    );
}

/// Consumes the room's seed and pins; the host's seed wins, but a seat-only pin carries none (R143),
/// so the joiner's is honored then (R1989000).
fn take_seed_for_room(
    code: &str,
    joiner_seed: Option<String>,
    joiner_seat: Option<PlayerId>,
) -> (Option<String>, Option<PlayerId>, Option<PlayerId>) {
    let held = seeds().shift_remove(code);
    match held {
        Some(entry) if !entry.seed.is_empty() => (Some(entry.seed), entry.seat, joiner_seat),
        Some(entry) => (joiner_seed, entry.seat, joiner_seat),
        None => (joiner_seed, None, joiner_seat),
    }
}

thread_local! {
    static SCRIPTED_CODES: CodeScript = const { RefCell::new(None) };
}

/// The codes a test has the next rooms mint, one cell per kind of room: a co-op room never takes a 1v1
/// room's.
pub(crate) type CodeScript = RefCell<Option<ScriptedCodes>>;

pub(crate) struct ScriptedCodes {
    codes: Vec<String>,
    minted: usize,
}

pub fn script_room_codes(codes: &[&str]) -> ScriptedRoomCodes {
    script_codes_in(&SCRIPTED_CODES, codes)
}

/// Scripts `cell`'s next codes, the last one repeating, until the guard drops.
pub(crate) fn script_codes_in(cell: &'static LocalKey<CodeScript>, codes: &[&str]) -> ScriptedRoomCodes {
    let codes = codes.iter().map(|code| (*code).to_string()).collect();
    cell.set(Some(ScriptedCodes { codes, minted: 0 }));
    ScriptedRoomCodes { cell }
}

pub struct ScriptedRoomCodes {
    cell: &'static LocalKey<CodeScript>,
}

impl Drop for ScriptedRoomCodes {
    fn drop(&mut self) {
        self.cell.set(None);
    }
}

/// R149: one shared bounded mint behind every door that hands out a room code: it draws `cell`'s
/// next code up to `ROOM_CODE_MINT_ATTEMPTS` times and runs `attempt` on each. `Some` ends it with
/// the attempt's answer, `None` means that code was taken, and an `Err` ends it at once, with no
/// retry. Each door keeps its own taken-check, transaction and refusal inside its `attempt`.
pub(crate) async fn mint_room<T, F: Future<Output = Result<Option<T>, ApiError>>>(
    cell: &'static LocalKey<CodeScript>,
    mut attempt: impl FnMut(String) -> F,
) -> Result<Option<T>, ApiError> {
    for _ in 0..ROOM_CODE_MINT_ATTEMPTS {
        let code = mint_code(cell);
        if let Some(made) = attempt(code).await? {
            return Ok(Some(made));
        }
    }
    Ok(None)
}

/// A room's code: `cell`'s next scripted one, or a random one where no test scripts any.
fn mint_code(cell: &'static LocalKey<CodeScript>) -> String {
    cell.with_borrow_mut(|scripted| match scripted.as_mut() {
        Some(script) if !script.codes.is_empty() => {
            let code = script.codes[script.minted.min(script.codes.len() - 1)].clone();
            script.minted += 1;
            code
        }
        _ => random_code(ROOM_CODE_LENGTH),
    })
}

fn mode_refusal(mode: QueueMode) -> &'static str {
    match mode {
        QueueMode::Bo1 => "This lobby plays Best of 1: pick one of your decks.",
        QueueMode::Bo3 => "This lobby plays Conquest: pick one of your trios.",
        QueueMode::Random => "This lobby plays All random: join it without a deck.",
        QueueMode::Jlards => "This lobby plays Jlore Jlards: join it without a deck.",
    }
}

fn frozen_mode(frozen: &FrozenChoice) -> QueueMode {
    match frozen {
        FrozenChoice::Bo1 { .. } => QueueMode::Bo1,
        FrozenChoice::Bo3 { .. } => QueueMode::Bo3,
        FrozenChoice::Random { .. } => QueueMode::Random,
        FrozenChoice::Jlards { .. } => QueueMode::Jlards,
    }
}

fn wiring_fault(message: String) -> ApiError {
    tracing::warn!(event = "handler.threw", message = %message);
    ApiError::new(ApiErrorCode::Internal, "something went wrong")
}

/// A room the caller may join; missing, malformed and expired are one answer, so a scan cannot tell
/// "wrong" from "too late" (§9.4).
async fn joinable_room(app: &App, typed: &str) -> Result<Room, ApiError> {
    let code = normalize_code(typed);
    let miss = || ApiError::new(ApiErrorCode::NotFound, "that lobby code isn't open");
    if !is_well_formed_code(&code, ROOM_CODE_LENGTH) {
        return Err(miss());
    }

    let mut tx = app.db.begin(None).await?;
    let room = tx.rooms_get(&code).await?;
    tx.commit().await?;
    let Some(room) = room else {
        return Err(miss());
    };
    if room.expires_at <= now_ms() {
        return Err(miss());
    }
    if room.guest_profile_id.is_some() {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "someone already joined that lobby",
        ));
    }
    // R3730006: the room a private lobby's Start opens under its code is that Start's to claim.
    let mut tx = app.db.begin(None).await?;
    let lobby = tx.lobbies_get(&code).await?;
    tx.commit().await?;
    if lobby.is_some() {
        return Err(miss());
    }
    // §9.4: a stale catalog is rejected at every door into a match.
    if room.catalog_version != app.catalog.version {
        return Err(ApiError::new(ApiErrorCode::UpdateRequired, "update required"));
    }
    Ok(room)
}

/// The host's side of a two-seat start, frozen before the joiner came: a room's, or a daily challenge's or
/// seek's (§9.13, which keeps no room).
pub(crate) struct HostSide {
    pub profile_id: String,
    pub mode: QueueMode,
    pub deck: Vec<String>,
    pub portrait: Option<String>,
    pub deck_slots: Option<DeckSlots>,
    pub lean: Option<LeanPick>,
    /// R6370000: the host's format pick, which the game plays whatever the joiner's asks.
    pub format: FormatPick,
    /// R10807001: the host's Jlore Jlards level, likewise; `None` for the whole mode.
    pub complexity: Option<u8>,
}

impl HostSide {
    fn of_room(room: &Room) -> HostSide {
        HostSide {
            profile_id: room.host_profile_id.clone(),
            mode: room.mode,
            deck: room.host_deck.clone(),
            portrait: room.host_portrait.clone().flatten(),
            deck_slots: room.host_deck_slots.clone(),
            lean: room.host_lean,
            format: room.host_format,
            complexity: room.host_complexity,
        }
    }

    pub(crate) fn of_choice(profile_id: &str, choice: &FrozenChoice) -> Option<HostSide> {
        let side = |mode, deck: Option<&FrozenDeck>, lean, format| HostSide {
            profile_id: profile_id.to_string(),
            mode,
            deck: deck.map(|deck| deck.cards.clone()).unwrap_or_default(),
            portrait: deck.and_then(|deck| deck.portrait.clone().flatten()),
            deck_slots: deck.and_then(|deck| deck.slots.clone()),
            lean,
            format,
            complexity: None,
        };
        match choice {
            FrozenChoice::Bo1 { deck } => Some(side(QueueMode::Bo1, Some(deck), None, FormatPick::All)),
            FrozenChoice::Random { lean, format } => Some(side(QueueMode::Random, None, *lean, *format)),
            FrozenChoice::Jlards { complexity } => Some(HostSide {
                complexity: *complexity,
                ..side(QueueMode::Jlards, None, None, FormatPick::All)
            }),
            FrozenChoice::Bo3 { .. } => None,
        }
    }

    /// R6370000: the format the game plays, the host's pick alone resolved on the match seed (a `random`
    /// one draws a format as two would); `None` is every shipped set.
    pub(crate) fn format_on(&self, seed: &str) -> Option<Format> {
        if self.mode != QueueMode::Random {
            return None;
        }
        format_played(resolve_format(self.format, self.format, seed))
    }
}

/// R258, R6370000: both seats of a two-seat start; an All Random pair is dealt in `format`, which the
/// caller resolved on `seed` (`HostSide::format_on`). The joiner's own format pick is not read.
pub(crate) fn seats_of_sides(
    host: &HostSide,
    joiner_id: &str,
    joiner: &FrozenChoice,
    seed: &str,
    host_is_p1: bool,
    format: Option<Format>,
) -> Result<(MatchSeat, MatchSeat), ApiError> {
    let (host_player, joiner_player) = if host_is_p1 {
        (PlayerId::P1, PlayerId::P2)
    } else {
        (PlayerId::P2, PlayerId::P1)
    };
    if host.mode == QueueMode::Random {
        // R258, R642: decks and portraits dealt by seat; R1372, R924000: each leans on its player's set.
        let joiner_lean = match joiner {
            FrozenChoice::Random { lean, .. } => *lean,
            _ => None,
        };
        return Ok((
            MatchSeat {
                profile_id: host.profile_id.clone(),
                player: host_player,
                deck: deal_random_deck_in(
                    &format!("{seed}:{}-deck", host_player.as_str()),
                    host.lean,
                    format,
                ),
                portrait: Some(
                    pick_portrait_from_seed(&format!("{seed}:portrait:{}", host_player.as_str()))
                        .as_str()
                        .to_string(),
                ),
                deck_slots: None,
            },
            MatchSeat {
                profile_id: joiner_id.to_string(),
                player: joiner_player,
                deck: deal_random_deck_in(
                    &format!("{seed}:{}-deck", joiner_player.as_str()),
                    joiner_lean,
                    format,
                ),
                portrait: Some(
                    pick_portrait_from_seed(&format!("{seed}:portrait:{}", joiner_player.as_str()))
                        .as_str()
                        .to_string(),
                ),
                deck_slots: None,
            },
        ));
    }
    if host.mode == QueueMode::Jlards {
        // R10375001: no deck, and R642's dealt portraits.
        let seat = |profile_id: &str, player: PlayerId| MatchSeat {
            profile_id: profile_id.to_string(),
            player,
            deck: Vec::new(),
            portrait: Some(
                pick_portrait_from_seed(&format!("{seed}:portrait:{}", player.as_str()))
                    .as_str()
                    .to_string(),
            ),
            deck_slots: None,
        };
        return Ok((
            seat(&host.profile_id, host_player),
            seat(joiner_id, joiner_player),
        ));
    }
    let FrozenChoice::Bo1 { deck } = joiner else {
        return Err(wiring_fault(format!(
            "a {} choice reached a Best-of-1 room",
            frozen_mode(joiner).as_str()
        )));
    };
    Ok((
        MatchSeat {
            profile_id: host.profile_id.clone(),
            player: host_player,
            deck: host.deck.clone(),
            portrait: host.portrait.clone(),
            deck_slots: host.deck_slots.clone(),
        },
        MatchSeat {
            profile_id: joiner_id.to_string(),
            player: joiner_player,
            deck: deck.cards.clone(),
            portrait: deck.portrait.clone().flatten(),
            deck_slots: deck.slots.clone(),
        },
    ))
}

fn room_row(app: &App, code: &str, host_id: &str, frozen: &FrozenChoice, now: i64, expires_at: i64) -> Room {
    Room {
        code: code.to_string(),
        host_profile_id: host_id.to_string(),
        mode: frozen_mode(frozen),
        host_deck: match frozen {
            FrozenChoice::Bo1 { deck } => deck.cards.clone(),
            _ => Vec::new(),
        },
        host_portrait: match frozen {
            FrozenChoice::Bo1 { deck } => Some(deck.portrait.clone().flatten()),
            _ => Some(None),
        },
        // R1834002: and its slots.
        host_deck_slots: match frozen {
            FrozenChoice::Bo1 { deck } => deck.slots.clone(),
            _ => None,
        },
        host_trio: match frozen {
            FrozenChoice::Bo3 { trio } => Some(trio.as_ref().clone()),
            _ => None,
        },
        host_lean: match frozen {
            FrozenChoice::Random { lean, .. } => *lean,
            _ => None,
        },
        host_format: match frozen {
            FrozenChoice::Random { format, .. } => *format,
            _ => FormatPick::All,
        },
        host_complexity: match frozen {
            FrozenChoice::Jlards { complexity } => *complexity,
            _ => None,
        },
        catalog_version: app.catalog.version.clone(),
        created_at: now,
        expires_at,
        guest_profile_id: None,
        match_id: None,
    }
}

pub async fn create(app: &Arc<App>, req: Req) -> ApiResult {
    let room = open_room(app, &req, ROOM_CODE_TTL_SECONDS * 1000).await?;
    Ok(json_response(
        200,
        with_complexity(
            with_format(
                json!({ "code": room.code, "expiresAt": room.expires_at, "mode": room.mode }),
                room.format,
            ),
            room.complexity,
        ),
    ))
}

/// R6370000: `answer` naming a room's format pick or a game's format, left out when it is `all`, as a
/// stored pick leaves it out (an older client reads the answer it read before).
pub(crate) fn with_format(mut answer: Value, format: FormatPick) -> Value {
    if format != FormatPick::All {
        answer["format"] = json!(format);
    }
    answer
}

/// R10807001: `answer` naming a Jlore Jlards room's level, left out for the whole mode as it is stored.
pub(crate) fn with_complexity(mut answer: Value, complexity: Option<u8>) -> Value {
    if let Some(complexity) = complexity {
        answer["complexity"] = json!(complexity);
    }
    answer
}

pub struct OpenedRoom {
    pub code: String,
    pub expires_at: i64,
    pub mode: QueueMode,
    /// R6370000: the host's format pick, which the room plays.
    pub format: FormatPick,
    /// R10807001: a Jlore Jlards room's level; `None` for the whole mode.
    pub complexity: Option<u8>,
}

/// Opens a room for `ttl_ms` unjoined; a challenge's lapses with it (B48, B49).
pub async fn open_room(app: &App, req: &Req, ttl_ms: i64) -> Result<OpenedRoom, ApiError> {
    let profile_id = caller_of(req)?.profile.id.clone();
    // R257, R264: the queue's choice.
    let choice = read_mode_choice(app, &req.body)?;
    // R143, R1989000: e2e seed and seat, read first so a refused one makes no room.
    let seed = seed_override_of(app, &req.body)?;
    let seat = seat_override_of(app, &req.body)?;
    assert_free_to_play(app, &profile_id).await?;

    let frozen = freeze_choice(app, &profile_id, &choice).await?;
    let mode = frozen_mode(&frozen);

    let now = now_ms();
    let expires_at = now + ttl_ms;

    // R890000: bounded open rooms per host; advisory, as `join`'s seats (R1523000) stop a double seat.
    {
        let mut tx = app.db.begin(None).await?;
        let open = tx.rooms_count_open_by_host(&profile_id, now).await?;
        tx.commit().await?;
        if open >= MAX_OPEN_ROOMS_PER_HOST {
            return Err(ApiError::new(
                ApiErrorCode::Conflict,
                "you have too many lobbies open; wait for someone to join or let one expire",
            ));
        }
    }

    // The attempt's block moves only shared references, so the closure stays callable.
    let host = profile_id.as_str();
    let frozen = &frozen;
    let minted = mint_room(&SCRIPTED_CODES, |code| async move {
        let room = room_row(app, &code, host, frozen, now, expires_at);
        let mut tx = app.db.begin(None).await?;
        // R3730006: a code a private lobby or a co-op room holds is taken, so a room never shares it.
        if tx.lobbies_get(&code).await?.is_some() || tx.duos_rooms_get(&code).await?.is_some() {
            tx.commit().await?;
            return Ok(None);
        }
        let created = tx.rooms_create(&room).await?;
        tx.commit().await?;
        Ok(if created {
            Some((code, room.host_format, room.host_complexity))
        } else {
            None
        })
    })
    .await?;
    let Some((code, format, complexity)) = minted else {
        tracing::error!(event = "room.code.exhausted", attempts = ROOM_CODE_MINT_ATTEMPTS);
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "we couldn't make a lobby code; try again",
        ));
    };
    // R143, R1989000: held only once the create won, else it would never be dropped.
    if let Some(seed) = seed.as_deref() {
        remember_seed(&code, seed, seat, expires_at, now);
    } else if let Some(seat) = seat {
        remember_seed(&code, "", Some(seat), expires_at, now);
    }
    tracing::info!(event = "room.created", code = %code, hostProfileId = %profile_id, mode = mode.as_str());
    Ok(OpenedRoom {
        code,
        expires_at,
        mode,
        format,
        complexity,
    })
}

/// POST /api/rooms/:code/join: claim the room and start the game (§9.5, R264); `&Arc<App>`, not SURFACE
/// §11.2's `&App`, since `Registry::start` takes one. R5352000: from its claim on it runs on its own task
/// (`app::spawn_start`), so a request cut off midway still ends with the game started or the join undone.
pub async fn join(app: &Arc<App>, req: Req) -> ApiResult {
    let profile_id = caller_of(&req)?.profile.id.clone();
    let choice = read_mode_choice(app, &req.body)?;
    let joiner_seed = seed_override_of(app, &req.body)?;
    let joiner_seat = seat_override_of(app, &req.body)?;
    assert_free_to_play(app, &profile_id).await?;

    let typed = req.params.get("code").cloned().unwrap_or_default();
    let room = app
        .code_guesses
        .lookup(
            &req,
            &profile_id,
            joinable_room(app, &typed),
            // R7618000: joining your own room is not a guess.
            |room| room.host_profile_id == profile_id,
        )
        .await?;
    if room.host_profile_id == profile_id {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "you made that lobby; wait for someone to join",
        ));
    }
    // B49: a challenge's room is the challenged friend's to join. R9208000: one its bot token ended closes here.
    crate::social::challenges::admit_join(app, &room.code, &profile_id).await?;
    // R264: mode checked before the deck, so the refusal is the useful one.
    if choice.mode() != room.mode {
        return Err(ApiError::with_details(
            ApiErrorCode::Conflict,
            mode_refusal(room.mode),
            json!({ "mode": room.mode }),
        ));
    }

    let frozen = freeze_choice(app, &profile_id, &choice).await?;
    // R5352000: the join runs on a task of its own (R5296000's) from its claim on.
    let task_app = Arc::clone(app);
    let (task_room, task_profile, task_frozen) = (room.clone(), profile_id.clone(), frozen);
    let started = crate::app::spawn_start(app, async move {
        Box::pin(claim_and_start(
            &task_app,
            &task_room,
            &task_profile,
            &task_frozen,
            joiner_seed,
            joiner_seat,
            |taken| join_refusal(&task_profile, taken),
        ))
        .await
    })
    .await
    .map_err(|error| ApiError::internal(format!("the join stopped: {error}")))??;
    Ok(json_response(
        200,
        with_complexity(
            with_format(
                json!({
                    "matchId": started.match_id,
                    "seriesId": started.series_id,
                    "code": room.code,
                    "seat": if started.host_is_p1 { "p2" } else { "p1" },
                    "mode": room.mode,
                }),
                started.format.map_or(FormatPick::All, FormatPick::Format),
            ),
            room.host_complexity,
        ),
    ))
}

pub(crate) struct RoomStarted {
    pub match_id: Option<String>,
    pub series_id: Option<String>,
    pub host_is_p1: bool,
    /// R6370000: the format the game was dealt in; `None` for every shipped set and for a series.
    pub format: Option<Format>,
}

pub(crate) async fn claim_and_start(
    app: &Arc<App>,
    room: &Room,
    joiner_id: &str,
    frozen: &FrozenChoice,
    joiner_seed: Option<String>,
    joiner_seat: Option<PlayerId>,
    refusal: impl FnOnce(&Taken) -> ApiError,
) -> Result<RoomStarted, ApiError> {
    // R10375003: a room of a mode closed since it was opened starts nothing.
    crate::jlards::ensure_may_start(app, room.mode)?;
    let profile_id = joiner_id.to_string();
    // R5351000: the statistics first (R3049000, R6004001's one row): no seat is held, no room claimed and
    // no flag set while they are read, so the room stays open and nobody is told of a game that does not
    // exist yet.
    let win_rates = if matches!(frozen, FrozenChoice::Bo3 { .. }) {
        None
    } else {
        Some(crate::api::stats::match_win_rates(app).await)
    };
    let match_id = new_uuid();
    let series_id = new_uuid();
    let now = now_ms();

    crate::seats::admit_visitors(app, &[&profile_id, &room.host_profile_id]).await?;
    // R1523000: both seats or neither, before anything is written; a rival that reserved first wins.
    let seat = if matches!(frozen, FrozenChoice::Bo3 { .. }) {
        Seat::Series {
            id: series_id.clone(),
            game: None,
        }
    } else {
        Seat::Match(match_id.clone())
    };
    let lease = app
        .seats
        .reserve(&[&profile_id, &room.host_profile_id], seat)
        .map_err(|taken| refusal(&taken))?;
    // R9575000: held to the game's start, or its undoing, since the in-match flags name the match first.
    let _starting = app
        .matches
        .starting(&match_id, &[&profile_id, &room.host_profile_id]);

    // Atomic single-claim (§9.5, mirroring `tickets_claim_pair`): one winner is the guest. Fenced
    // (R1523000): past a newer epoch nothing is claimed (503).
    let mut tx = app.db.begin(None).await?;
    tx.seats_fence(app.seats.epoch()).await?;
    let claimed = tx.rooms_claim(&room.code, &profile_id, &match_id, now).await?;
    // R7862008: the token a challenge came from, read before it is accepted; read only while the Bot API is.
    let challenger_token = if claimed.is_some() && app.bot_api_live {
        match tx.challenges_open_for_room(&room.code, now).await? {
            Some(challenge) => tx
                .bot_challenges_of(std::slice::from_ref(&challenge.id))
                .await?
                .into_iter()
                .next()
                .map(|row| row.token_id),
            None => None,
        }
    } else {
        None
    };
    // B49: accept challenge in same transaction.
    let accepted = claimed.is_some() && tx.challenges_accept_room(&room.code, &profile_id, now).await?;
    tx.commit().await?;
    let Some(claimed) = claimed else {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "someone already joined that lobby",
        ));
    };
    let (seed_held, host_pin, guest_pin) = take_seed_for_room(&claimed.code, joiner_seed, joiner_seat);
    let seed = seed_held.filter(|held| !held.is_empty()).unwrap_or_else(new_seed);
    let host_is_p1 = match (host_pin, guest_pin) {
        (Some(seat), _) => seat == PlayerId::P1,
        (None, Some(seat)) => seat == PlayerId::P2,
        (None, None) => seat_coin_p1_first(&seed),
    };

    if let FrozenChoice::Bo3 { trio } = frozen {
        // R259, R263: the series opens on its pick phase. R1989000, R335: the coin winner is index 0.
        let Some(host_trio) = claimed.host_trio.clone() else {
            return Err(wiring_fault(format!(
                "Conquest room {} holds no trio",
                claimed.code
            )));
        };
        let (first, second) = if host_is_p1 {
            (
                NewSeriesSide {
                    profile_id: claimed.host_profile_id.clone(),
                    trio: host_trio,
                },
                NewSeriesSide {
                    profile_id: profile_id.clone(),
                    trio: trio.as_ref().clone(),
                },
            )
        } else {
            (
                NewSeriesSide {
                    profile_id: profile_id.clone(),
                    trio: trio.as_ref().clone(),
                },
                NewSeriesSide {
                    profile_id: claimed.host_profile_id.clone(),
                    trio: host_trio,
                },
            )
        };
        let input = NewSeriesInput {
            series_id,
            first_match_id: match_id.clone(),
            sides: (first, second),
            seed_base: seed.clone(),
            catalog_version: app.catalog.version.clone(),
            ranked: false,
        };
        // One transaction, so a half-landed 'picking' row cannot hold both out until R333's deadline.
        let started: Result<SeriesRow, ApiError> = async {
            let mut tx = app.db.begin(None).await?;
            tx.seats_fence(app.seats.epoch()).await?;
            let series = start_series(app, input, &mut tx).await?;
            tx.commit().await?;
            Ok(series)
        }
        .await;
        let series = match started {
            Ok(series) => {
                lease.commit();
                series
            }
            Err(error) => {
                let cleanup: Result<(), ApiError> = async {
                    let mut tx = app.db.begin(None).await?;
                    tx.matches_discard_open(&match_id).await?;
                    tx.commit().await?;
                    Ok(())
                }
                .await;
                if let Err(cleanup_error) = cleanup {
                    tracing::error!(
                        event = "room.series_cleanup_failed",
                        matchId = %match_id,
                        message = %cleanup_error.message,
                    );
                }
                return Err(error);
            }
        };
        tracing::info!(
            event = "room.joined",
            code = %claimed.code,
            mode = claimed.mode.as_str(),
            seriesId = %series.id,
            firstMatchId = %match_id,
            guestProfileId = %profile_id,
        );
        if accepted {
            // R3214000: the challenge is gone from both once the series exists.
            push_social(app, &[&claimed.host_profile_id, &profile_id]);
        }
        return Ok(RoomStarted {
            match_id: None,
            series_id: Some(series.id),
            host_is_p1,
            format: None,
        });
    }

    let host = HostSide::of_room(&claimed);
    let format = host.format_on(&seed);
    let (host_seat, joiner_seat) = seats_of_sides(&host, &profile_id, frozen, &seed, host_is_p1, format)?;
    // The row is seat-ordered (index 0 is p1) whatever the coin gave the host.
    let seats = if host_is_p1 {
        (host_seat, joiner_seat)
    } else {
        (joiner_seat, host_seat)
    };

    // §9.5, R890000: in-match flags set compare-and-set before the start, a second guard behind R1523000's
    // seats, so a refusal is drift.
    {
        let mut tx = app.db.begin(None).await?;
        let fenced = tx.seats_fence(app.seats.epoch()).await;
        let host_seated = fenced.is_ok()
            && tx
                .profiles_set_in_match(&claimed.host_profile_id, Some(&match_id))
                .await?;
        let guest_seated = host_seated && tx.profiles_set_in_match(&profile_id, Some(&match_id)).await?;
        if host_seated && guest_seated {
            // R7862008, R7862009: a token's challenge seats the token on its account's side.
            if let Some(token_id) = &challenger_token {
                tx.bot_people_seats_insert(&PeopleSeatRow {
                    match_id: Some(match_id.clone()),
                    series_id: None,
                    profile_id: claimed.host_profile_id.clone(),
                    token_id: token_id.clone(),
                    kind: PeopleSeatKind::Challenge,
                    created_at: now,
                })
                .await?;
            }
            tx.commit().await?;
        } else {
            // Discard the claim and free the room code; `tx` drops first, as it holds the fake store's lock.
            drop(tx);
            let mut cleanup = app.db.begin(None).await?;
            cleanup.matches_discard_open(&match_id).await?;
            cleanup.commit().await?;
            fenced?;
            tracing::error!(event = "seats.drift", source = "compare-and-set", matchId = %match_id);
            if host_seated {
                return Err(already_in_match());
            }
            return Err(host_busy());
        }
    }
    // R1523000: commit the seat lease once the match row holds both seats.
    lease.commit();
    if let Err(error) = app
        .matches
        .start(
            app,
            StartMatchInput {
                match_id: match_id.clone(),
                seed: seed.clone(),
                catalog_version: app.catalog.version.clone(),
                // R604: a room challenge is unranked.
                ranked: false,
                seats,
                mode: None,
                stake: None,
                win_rates,
                format,
                // R7862008: the host's side is automated when a token's challenge opened the room.
                automated: (
                    challenger_token.is_some() && host_is_p1,
                    challenger_token.is_some() && !host_is_p1,
                ),
                jlards_complexity: host.complexity,
            },
        )
        .await
    {
        // Revert in-match flags (R890000, R1450) and release seats on start failure; a conditional clear
        // never wipes a rival flag.
        let cleanup: Result<(), ApiError> = async {
            let mut tx = app.db.begin(None).await?;
            tx.profiles_clear_in_match(&claimed.host_profile_id, &match_id)
                .await?;
            tx.profiles_clear_in_match(&profile_id, &match_id).await?;
            tx.commit().await?;
            let seat = Seat::Match(match_id.clone());
            for seated in [&claimed.host_profile_id, &profile_id] {
                app.seats.release(seated, &seat);
            }
            let mut cleanup = app.db.begin(None).await?;
            cleanup.matches_discard_open(&match_id).await?;
            cleanup.commit().await?;
            Ok(())
        }
        .await;
        if let Err(cleanup_error) = cleanup {
            tracing::error!(
                event = "room.start_cleanup_failed",
                matchId = %match_id,
                message = %cleanup_error.message,
            );
        }
        return Err(error);
    }

    tracing::info!(
        event = "room.joined",
        code = %claimed.code,
        mode = claimed.mode.as_str(),
        matchId = %match_id,
        guestProfileId = %profile_id,
    );
    if accepted {
        // R3214000: the challenge is gone from both once the game has started.
        push_social(app, &[&claimed.host_profile_id, &profile_id]);
    }
    Ok(RoomStarted {
        match_id: Some(match_id),
        series_id: None,
        host_is_p1,
        format,
    })
}

/// R3730002: a private 1v1 lobby's Start. Opens the host's room under the lobby's `code` and claims it for
/// the guest, as a join would (`claim_and_start`). A room nobody claimed is freed again on a refusal.
/// R6370000: an All Random room plays the format `host` carries, which the lobby set (`lobby::begin_game`).
pub(crate) async fn start_lobby_room(
    app: &Arc<App>,
    code: &str,
    host_id: &str,
    host: &FrozenChoice,
    guest_id: &str,
    guest: &FrozenChoice,
    refusal: impl FnOnce(&Taken) -> ApiError,
) -> Result<RoomStarted, ApiError> {
    let now = now_ms();
    let room = room_row(app, code, host_id, host, now, now + ROOM_CODE_TTL_SECONDS * 1000);
    let mut tx = app.db.begin(Some(host_id)).await?;
    let created = tx.rooms_create(&room).await?;
    tx.commit().await?;
    if !created {
        tracing::error!(event = "lobby.room_code_held", code = %code);
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "we couldn't start the game; try again",
        ));
    }
    let started = claim_and_start(app, &room, guest_id, guest, None, None, refusal).await;
    if started.is_err() {
        // `rooms_release` deletes only an unjoined room: a claimed one went with its discarded match.
        let mut tx = app.db.begin(None).await?;
        release_room(&mut tx, code).await?;
        tx.commit().await?;
    }
    started
}

/// DELETE /api/rooms/:code: the host frees an unjoined room via `release_room` (§9.5, R1075000); one an
/// open challenge holds is 409, as its challenge's cancel frees it (B49). A lapsed unjoined room answers as a
/// missing code does.
pub async fn cancel(app: &Arc<App>, req: Req) -> ApiResult {
    let profile_id = caller_of(&req)?.profile.id.clone();
    let code = normalize_code(&req.params.get("code").cloned().unwrap_or_default());
    let mut tx = app.db.begin(None).await?;
    // A lapsed unjoined room reads as missing, as at `joinable_room` and the host's list.
    let room = tx
        .rooms_get(&code)
        .await?
        .filter(|room| room.guest_profile_id.is_some() || room.expires_at > now_ms());
    let Some(room) = room else {
        tx.commit().await?;
        app.code_guesses.claim(&req, &profile_id, false)?;
        return Ok(json_response(200, json!({ "cancelled": false })));
    };
    if room.host_profile_id != profile_id {
        app.code_guesses.claim(&req, &profile_id, false)?;
        return Err(ApiError::new(
            ApiErrorCode::NotFound,
            "that lobby code isn't open",
        ));
    }
    if tx.challenges_open_for_room(&code, now_ms()).await?.is_some() {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "that room is a challenge to a friend; cancel the challenge instead",
        ));
    }
    // `rooms_release` deletes only an unjoined row: a claim that landed after the read keeps its room.
    let canceled = release_room(&mut tx, &code).await?;
    tx.commit().await?;
    if canceled {
        tracing::info!(event = "room.cancelled", code = %code, hostProfileId = %profile_id);
    }
    Ok(json_response(200, json!({ "cancelled": canceled })))
}

/// GET /api/rooms: the caller's active unjoined rooms (§9.5, R1075000).
pub async fn mine(app: &Arc<App>, req: Req) -> ApiResult {
    let profile_id = caller_of(&req)?.profile.id.clone();
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let open = tx.rooms_open_by_host(&profile_id, now).await?;
    let challenged = tx.challenges_open_of(&profile_id, now).await?;
    tx.commit().await?;
    let rooms: Vec<Value> = open
        .iter()
        .filter(|room| {
            !challenged
                .iter()
                .any(|challenge| challenge.room_code == room.code)
        })
        .map(|room| {
            with_complexity(
                with_format(
                    json!({ "code": room.code, "expiresAt": room.expires_at, "mode": room.mode }),
                    room.host_format,
                ),
                room.host_complexity,
            )
        })
        .collect();
    Ok(json_response(200, json!({ "rooms": rooms })))
}

pub async fn release_room(
    tx: &mut crate::db::store::Tx<'_>,
    code: &str,
) -> Result<bool, crate::db::store::StoreError> {
    let released = tx.rooms_release(code).await?;
    if released {
        seeds().shift_remove(code);
    }
    Ok(released)
}

/// `release_room` over each of `codes`, stopping at the first error (§9.5, R1689000).
pub async fn release_rooms(
    tx: &mut crate::db::store::Tx<'_>,
    codes: Vec<String>,
) -> Result<(), crate::db::store::StoreError> {
    for code in codes {
        release_room(tx, &code).await?;
    }
    Ok(())
}
