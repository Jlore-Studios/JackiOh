//! Matchmaking (BUILD M7-T3, SPEC §9.5) in three modes (R257): Best of 1, Conquest (a trio played as a
//! series, R330, `series.rs`) and All Random (R258); a ticket pairs only within its mode. Pairing runs on
//! enqueue plus a sweeper, one sweep at a time (R9573000), the window widening every 10 s up to `MAX_FAIR_GAP`
//! (R640001), in R166's order.
//! R1453: with `LADDER_BOTS=on`, a ticket past its fallback time with no person to pair with gets a
//! ladder bot (for Conquest a series, R641000); R1555000: a queue with no ticket kicks off one match
//! between two grinding bots.
//!
//! Two invariants. The deck is frozen at enqueue (§9.4), so an edit while queued cannot change the game
//! (§9.8). Both tickets are claimed in one atomic statement, `tickets_claim_pair`, before a match or
//! series is made, so racing matchers cannot pair a ticket twice. Routes (SURFACE §11.2): `POST`/`DELETE
//! /api/queue` and `GET /api/queue/population` (R640002).

use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use jackioh_engine::{Format, FormatPick, LeanPick, WinRateTable};
use jackioh_shared::formats::{formats_pair, resolve_format};

use crate::actor::contracts::one_tx;
use crate::api::collection::caller_profile;
use crate::api::crypto::SystemIds;
use crate::api::decks::{
    FrozenChoice, ModeChoiceInput, TicketChoice, already_in_match, assert_free_to_play, format_played,
    freeze_ticket, pair_refusal, read_ticket_choice,
};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json, lock};
use crate::api::series::start_series;
use crate::app::{App, now_ms};
use crate::bot_api::people_store::QueueTerms;
use crate::config::{
    API_REQUEST_TIMEOUT_SECONDS, BOT_RECENT_OPPONENTS, BOT_VS_BOT_MAX_LIVE,
    MATCHMAKER_SWEEP_INTERVAL_SECONDS, MS_PER_SECOND, QUEUE_JOIN_WAIT_MS, QUEUE_READOUT_CACHE_TTL_SECONDS,
    QUEUE_READOUT_WINDOW_SECONDS, QUEUE_TICKET_STALE_MS, QUEUE_WAIT_MIN_SAMPLES, QUEUE_WAIT_QUANTILE,
    QUEUE_WAIT_STEP_SECONDS, SEAT_COIN_LABEL, rating_window,
};
use crate::db::store::{
    BotRow, FrozenTrio, MatchSeat, PerMode, Profile, QueueMode, SeriesRow, StartMatchInput, StoreError,
    Ticket, TicketStatus, ladder_of_mode,
};
use crate::device_accounts::{assert_visitor_agreed, is_visitor, visitor_refused};
use crate::loops::FailingStreak;
use crate::seats::{Lease, Seat};
use jackioh_shared::bot_people::PeopleTicket;
use jackioh_shared::bots::fallback::{
    bot_match_gap_passed, bot_match_gap_since, bot_matches, choose_bot, choose_bot_pair, choose_easiest_bot,
    fallback_due_keyed, fallback_seconds_keyed, hour_of,
};
use jackioh_shared::series::{NewSeriesInput, NewSeriesSide};

pub(crate) fn new_uuid() -> String {
    SystemIds.uuid()
}

/// The engine is seeded only from this (SPEC §9.3).
pub(crate) fn new_seed() -> String {
    SystemIds.seed()
}

/// R1453: the key every fallback time is drawn with, sent to no one (`jackioh_shared::bots::fallback`).
static FALLBACK_KEY: std::sync::LazyLock<String> = std::sync::LazyLock::new(new_seed);

pub fn fallback_seconds(ticket_id: &str) -> i64 {
    fallback_seconds_keyed(&FALLBACK_KEY, ticket_id)
}

/// R1453, R641000: whether the ticket has waited its fallback time. The server's bots pass for people
/// (R1452), so they wait it out.
pub fn fallback_due(ticket: &Ticket, now: i64) -> bool {
    fallback_due_keyed(&FALLBACK_KEY, ticket, now, true)
}

pub(crate) fn json_list<T: serde::Serialize>(items: &[T]) -> String {
    serde_json::to_string(items).unwrap_or_default()
}

/// SPEC §11 R143: a client never supplies a seed, except in end-to-end mode; elsewhere it is rejected, not
/// ignored. Public so `actor/rooms.rs` shares the rule.
pub fn seed_override_of(app: &App, body: &Value) -> Result<Option<String>, ApiError> {
    let Some(value) = body.get("seed") else {
        return Ok(None);
    };
    if !app.env.e2e {
        return Err(bad_request(
            "\"seed\" is only accepted by an end-to-end test server; the server mints it",
        ));
    }
    match value.as_str() {
        Some(seed) if !seed.is_empty() => Ok(Some(seed.to_string())),
        _ => Err(bad_request("\"seed\" must be a non-empty string")),
    }
}

/// Ticket id -> the seed its enqueue asked for (R143). Module state because the sweeper runs `try_pair`
/// too; kept off `Ticket`, whose shape `db/**` persists.
static E2E_SEED_BY_TICKET: LazyLock<Mutex<IndexMap<String, String>>> =
    LazyLock::new(|| Mutex::new(IndexMap::new()));

fn seeds() -> std::sync::MutexGuard<'static, IndexMap<String, String>> {
    E2E_SEED_BY_TICKET
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn e2e_seed_count() -> usize {
    seeds().len()
}

fn forget_seed(ticket_id: &str) {
    seeds().shift_remove(ticket_id);
}

/// R1989000: a networked spec pins its seats as it pins the seed (R143), `seat: "p1"` or `"p2"`, refused
/// outside end-to-end mode. A honored pin skips the seed's coin.
pub fn seat_override_of(app: &App, body: &Value) -> Result<Option<jackioh_engine::PlayerId>, ApiError> {
    use jackioh_engine::PlayerId;
    let Some(value) = body.get("seat") else {
        return Ok(None);
    };
    if !app.env.e2e {
        return Err(bad_request(
            "\"seat\" is only accepted by an end-to-end test server; the seats come from the match seed",
        ));
    }
    match value.as_str() {
        Some("p1") => Ok(Some(PlayerId::P1)),
        Some("p2") => Ok(Some(PlayerId::P2)),
        _ => Err(bad_request("\"seat\" must be \"p1\" or \"p2\"")),
    }
}

/// Ticket id -> the seat its enqueue asked for (R1989000), kept off `Ticket` like the seed.
static E2E_SEAT_BY_TICKET: LazyLock<Mutex<IndexMap<String, jackioh_engine::PlayerId>>> =
    LazyLock::new(|| Mutex::new(IndexMap::new()));

fn seat_pins() -> std::sync::MutexGuard<'static, IndexMap<String, jackioh_engine::PlayerId>> {
    E2E_SEAT_BY_TICKET
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn e2e_seat_count() -> usize {
    seat_pins().len()
}

fn forget_seat(ticket_id: &str) {
    seat_pins().shift_remove(ticket_id);
}

/// Drops both end-to-end holds for a cancelled ticket (R143, R1989000). Every cancel calls it next to its
/// `tickets_cancel`: this module's catalog-version sweep, stale-ticket sweep and explicit cancel, and the
/// ones in `series.rs`, `results.rs`, `duos/rooms.rs` and `rematch.rs`. A pair takes the entries instead
/// (`take_seed_for_pair`, `take_seat_pin_for_pair`). A missing entry is a no-op, so a double drop is safe.
pub(crate) fn forget_e2e_holds(ticket_id: &str) {
    forget_seed(ticket_id);
    forget_seat(ticket_id);
}

/// R1989000: one draw of the seed on `{seed}:seats` at cursor 0; true seats the precedence-first side
/// (older ticket, host, the person a bot pairs with) as Player 1. Only the seed goes in, so a replay folds
/// unchanged.
pub fn seat_coin_p1_first(seed: &str) -> bool {
    jackioh_engine::Rng::new(&format!("{seed}:{SEAT_COIN_LABEL}"), 0).int(2) == 0
}

fn take_seat_pin_for_pair(a: &Ticket, b: &Ticket) -> Option<bool> {
    use jackioh_engine::PlayerId;
    let (older, younger) = older_first(a, b);
    let mut map = seat_pins();
    let older_pin = map.get(&older.id).copied();
    let pin = older_pin.or_else(|| map.get(&younger.id).copied());
    map.shift_remove(&a.id);
    map.shift_remove(&b.id);
    pin.map(|seat| {
        if older_pin.is_some() {
            seat == PlayerId::P1
        } else {
            seat == PlayerId::P2
        }
    })
}

/// R897000, R9028000: when each player of an open ticket was last heard from (epoch ms), under
/// [`presence_key`]. Every signed-in request refreshes its caller's profile, and a token's queue requests
/// its own id, so a silent player's ticket expires before it can seat anyone. R9574000: a request the server
/// has not answered yet holds its key, however long it takes. One per `App`.
pub struct QueuePresence {
    born: i64,
    seen: Mutex<Seen>,
}

/// One lock over both halves, so no sweep reads a key between its hold's end and the touch that ends it.
#[derive(Default)]
struct Seen {
    heard: IndexMap<String, i64>,
    held: IndexMap<String, Held>,
}

/// One key's requests in flight, and when the newest of them began (epoch ms).
struct Held {
    requests: usize,
    newest: i64,
}

impl Seen {
    /// R9574000: a hold counts until the client itself has given the request up, so a connection that died
    /// midway keeps no ticket for good.
    fn holds(&self, key: &str, now: i64) -> bool {
        self.held
            .get(key)
            .is_some_and(|held| now - held.newest <= API_REQUEST_TIMEOUT_SECONDS * MS_PER_SECOND)
    }
}

impl QueuePresence {
    pub fn new() -> QueuePresence {
        QueuePresence {
            born: now_ms(),
            seen: Mutex::new(Seen::default()),
        }
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn touch(&self, key: &str, now: i64) {
        self.seen().heard.insert(key.to_string(), now);
    }

    /// R9574000: `key`'s request is in flight until the guard drops, which touches it.
    pub fn hold(&self, key: &str) -> PresenceHold<'_> {
        let now = now_ms();
        self.seen()
            .held
            .entry(key.to_string())
            .and_modify(|held| {
                held.requests += 1;
                held.newest = now;
            })
            .or_insert(Held {
                requests: 1,
                newest: now,
            });
        PresenceHold {
            presence: self,
            key: key.to_string(),
            heard: true,
        }
    }

    /// Forgets when `key` was heard from; a request it has in flight still holds it.
    pub fn forget(&self, key: &str) {
        self.seen().heard.shift_remove(key);
    }

    /// Forgets every entry silent for a window, but those `open` tickets are judged by.
    pub fn sweep(&self, now: i64, open: &IndexSet<&str>) {
        self.seen()
            .heard
            .retain(|key, heard| now - *heard <= QUEUE_TICKET_STALE_MS || open.contains(key.as_str()));
    }

    pub fn expiry_due(&self, now: i64) -> bool {
        now - self.born >= QUEUE_TICKET_STALE_MS
    }

    pub fn last_heard(&self, key: &str) -> Option<i64> {
        self.seen().heard.get(key).copied()
    }

    /// R897000, R9574000: whether `key`, whose ticket was enqueued at `enqueued_at`, has no request in flight
    /// and has been silent for longer than `QUEUE_TICKET_STALE_MS`. One never heard from gets `enqueued_at`'s
    /// grace.
    pub(crate) fn stale(&self, key: &str, enqueued_at: i64, now: i64) -> bool {
        let seen = self.seen();
        let heard = seen.heard.get(key).copied().unwrap_or(enqueued_at);
        !seen.holds(key, now) && now - heard > QUEUE_TICKET_STALE_MS
    }
}

/// R9574000: one request in flight ([`QueuePresence::hold`]). It ends on drop, so an answer, an early error
/// and a request cut off midway all count as heard from then.
#[must_use = "the hold ends as soon as it is dropped"]
pub struct PresenceHold<'a> {
    presence: &'a QueuePresence,
    key: String,
    heard: bool,
}

impl PresenceHold<'_> {
    /// Ends the hold without a touch: the request was refused, and a refused request keeps no ticket.
    pub fn end_unheard(mut self) {
        self.heard = false;
    }
}

impl Drop for PresenceHold<'_> {
    fn drop(&mut self) {
        let mut seen = self.presence.seen();
        if self.heard {
            seen.heard.insert(self.key.clone(), now_ms());
        }
        if let Some(held) = seen.held.get_mut(&self.key) {
            held.requests -= 1;
            if held.requests == 0 {
                seen.held.shift_remove(&self.key);
            }
        }
    }
}

impl Default for QueuePresence {
    fn default() -> QueuePresence {
        QueuePresence::new()
    }
}

/// R1996000: the readout last counted, kept `QUEUE_READOUT_CACHE_TTL_SECONDS` so every waiting client's
/// polls share one count (it names nobody, R640002). Readouts that miss together each count; the last to
/// finish is kept. One per `App`.
#[derive(Default)]
pub struct KeptReadout {
    kept: Mutex<Option<(i64, Value)>>,
}

impl KeptReadout {
    fn fresh(&self, now: i64) -> Option<Value> {
        let ttl_ms = QUEUE_READOUT_CACHE_TTL_SECONDS * MS_PER_SECOND;
        self.kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .filter(|(counted_at, _)| now - counted_at < ttl_ms)
            .map(|(_, body)| body.clone())
    }

    fn keep(&self, now: i64, body: Value) {
        *self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((now, body));
    }
}

/// R9028000: the id whose requests keep `ticket` queued, its key in [`QueuePresence`]: the token's that
/// plays it, else its person's. `terms` holds the ticket's, if it has any.
fn presence_key<'a>(ticket: &'a Ticket, terms: &'a [QueueTerms]) -> &'a str {
    terms
        .iter()
        .find(|terms| terms.ticket_id == ticket.id)
        .and_then(|terms| terms.token_id.as_deref())
        .unwrap_or(&ticket.profile_id)
}

fn older_first<'a>(a: &'a Ticket, b: &'a Ticket) -> (&'a Ticket, &'a Ticket) {
    let a_first = a.enqueued_at < b.enqueued_at || (a.enqueued_at == b.enqueued_at && a.id <= b.id);
    if a_first { (a, b) } else { (b, a) }
}

/// One pair of a sweep whose claim or start failed, and the error its caller answers with. A lost claim
/// race is no failure.
pub struct FailedStart {
    pub ticket_ids: Vec<String>,
    pub error: ApiError,
}

pub struct SweepReport {
    pub made: usize,
    pub failed: Vec<FailedStart>,
}

fn take_seed_for_pair(a: &Ticket, b: &Ticket) -> Option<String> {
    let (older, younger) = older_first(a, b);
    let mut map = seeds();
    let seed = map.get(&older.id).or_else(|| map.get(&younger.id)).cloned();
    map.shift_remove(&a.id);
    map.shift_remove(&b.id);
    seed
}

// ---- Enqueue ----

/// A ticket's terms beyond a person's ranked one (`queue_ticket_terms`): the unranked queue (R7862003), and the
/// token that plays it with its request's IP hash (R7862000, R7862001).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketTerms {
    pub ranked: bool,
    pub token_id: Option<String>,
    pub ip_hash: Option<String>,
}

impl TicketTerms {
    /// A person's ticket.
    pub fn person(ranked: bool) -> TicketTerms {
        TicketTerms {
            ranked,
            token_id: None,
            ip_hash: None,
        }
    }

    /// A person's ranked ticket has no row.
    fn stored(&self) -> bool {
        !self.ranked || self.token_id.is_some()
    }
}

/// 409 `already_queued`, naming the ticket held, in this queue or Battlegrounds' (R9257000).
pub(crate) fn already_queued(ticket_id: &str) -> ApiError {
    ApiError::with_details(
        ApiErrorCode::AlreadyQueued,
        "you're already in the queue",
        json!({ "ticketId": ticket_id }),
    )
}

/// §9.5's enqueue, its checks in §9.5's order: a player already in a match (or a series, R264) or queued
/// is told so before their deck is validated. `seed` (R143) and `seat` (R1989000) are end-to-end only.
/// R7862002: a token's ticket is its account's one ticket, so the account (its person and its tokens) holds
/// one human-facing game or ticket at a time; it queues at the token's own rating (R7862004).
pub(crate) async fn enqueue_ticket(
    app: &App,
    profile: &Profile,
    choice: &TicketChoice,
    seed: Option<String>,
    seat: Option<jackioh_engine::PlayerId>,
    terms: &TicketTerms,
) -> Result<Ticket, ApiError> {
    // §9.5's "not in a match or a series": a 1v1 match, a series not over (R264) or a live co-op match
    // (R1065000). `AuthLevel::Active` did the account half (§9.4's gate).
    assert_free_to_play(app, &profile.id).await?;
    let (open, elsewhere) = one_tx!(app.db, Some(&profile.id), |t| {
        let open = t.tickets_open_for_profile(&profile.id).await?;
        // R9257000: one ticket across both queues.
        (open, t.battlegrounds_ticket_of(&profile.id).await?)
    })?;
    if let Some(ticket_id) = open.map(|open| open.id).or(elsewhere.map(|held| held.id)) {
        return Err(already_queued(&ticket_id));
    }

    // §9.4: "checked by one validator module shared by client and server, at save and again at queue".
    // R253: a Best-of-1 deck on L2, L3, L5, L6 and a trio on L1–L6; All Random needs no deck (R258).
    let frozen = freeze_ticket(app, &profile.id, choice).await?;

    let (mode, deck, portrait, deck_slots, trio, lean, format) = match frozen {
        // §9.4, §9.5: frozen; the saved deck is never read again. R642: the portrait freezes with it, and
        // R1834002 its slots.
        FrozenChoice::Bo1 { deck } => (
            QueueMode::Bo1,
            deck.cards.clone(),
            deck.portrait.clone(),
            deck.slots.clone(),
            None,
            None,
            FormatPick::All,
        ),
        FrozenChoice::Bo3 { trio } => (
            QueueMode::Bo3,
            Vec::new(),
            None,
            None,
            Some(*trio),
            None,
            FormatPick::All,
        ),
        FrozenChoice::Random { lean, format } => {
            (QueueMode::Random, Vec::new(), None, None, None, lean, format)
        }
        FrozenChoice::Jlards { .. } => (
            QueueMode::Jlards,
            Vec::new(),
            None,
            None,
            None,
            None,
            FormatPick::All,
        ),
    };
    // R2778000: the mode's ladder; R7862004: a token's own rating on it.
    let rating = match &terms.token_id {
        Some(token_id) => {
            one_tx!(app.db, |t| {
                crate::bot_api::people::token_glicko(&mut t, token_id, ladder_of_mode(mode)).await?
            })?
            .rating
        }
        None => profile.glicko(ladder_of_mode(mode)).rating,
    };
    let ticket = Ticket {
        id: new_uuid(),
        profile_id: profile.id.clone(),
        rating,
        mode,
        deck,
        portrait,
        deck_slots,
        trio,
        lean,
        format,
        catalog_version: app.catalog.version.clone(),
        enqueued_at: now_ms(),
        status: TicketStatus::Open,
        match_id: None,
    };

    let inserted: Result<Option<String>, StoreError> = async {
        let mut tx = app.db.begin(Some(&ticket.profile_id)).await?;
        // R9257000: each queue's unique key covers its own table, so a join of the other one since the read
        // above is looked for again, under the lock both take.
        tx.queue_lock_account(&ticket.profile_id).await?;
        if let Some(held) = tx.battlegrounds_ticket_of(&ticket.profile_id).await? {
            return Ok(Some(held.id));
        }
        tx.tickets_insert(&ticket).await?;
        if terms.stored() {
            tx.queue_terms_insert(&QueueTerms {
                ticket_id: ticket.id.clone(),
                ranked: terms.ranked,
                token_id: terms.token_id.clone(),
                ip_hash: terms.ip_hash.clone(),
            })
            .await?;
        }
        tx.commit().await.map(|()| None)
    }
    .await;
    match inserted {
        Ok(None) => {}
        Ok(Some(ticket_id)) => return Err(already_queued(&ticket_id)),
        Err(error) => {
            // `tickets_profile_queued_key` (migration 0004) is the race-proof half of "not already queued":
            // two simultaneous enqueues both pass the read above and one loses here.
            let existing = one_tx!(app.db, Some(&profile.id), |t| t
                .tickets_open_for_profile(&profile.id)
                .await?)?;
            return Err(match existing {
                Some(existing) => already_queued(&existing.id),
                None => ApiError::internal(error.to_string()),
            });
        }
    }

    // R143, after the insert won: a seed kept for a ticket that does not exist would never be dropped.
    if let Some(seed) = seed {
        seeds().insert(ticket.id.clone(), seed);
    }
    if let Some(seat) = seat {
        seat_pins().insert(ticket.id.clone(), seat);
    }

    tracing::info!(
        event = "queue.enqueued",
        profileId = %profile.id,
        ticketId = %ticket.id,
        mode = ticket.mode.as_str(),
    );
    Ok(ticket)
}

// ---- Pairing ----

/// §9.5's widening window for one ticket. It stops at `MAX_FAIR_GAP` (R640001), so two people further
/// apart never pair.
fn window_for(ticket: &Ticket, now: i64) -> f64 {
    let waited_seconds = (now - ticket.enqueued_at).max(0) as f64 / MS_PER_SECOND as f64;
    rating_window(waited_seconds)
}

/// §9.5: the gap has to sit inside *both* windows, so the longer waiter cannot drag a fresh opponent into
/// a match their own window would refuse. R257: and the two are of one mode. R6370000: and their format
/// picks pair (`formats_pair`). R10418001: Casual asks no rating, so its `casual` tickets have no window.
fn qualifies(a: &Ticket, b: &Ticket, now: i64, casual: bool) -> bool {
    if a.profile_id == b.profile_id {
        return false;
    }
    if a.mode != b.mode {
        return false;
    }
    if !formats_pair(a.format, b.format) {
        return false;
    }
    if casual {
        return true;
    }
    let gap = (a.rating - b.rating).abs();
    gap <= window_for(a, now) && gap <= window_for(b, now)
}

/// A Conquest ticket's frozen trio; one without is a store that lost a column.
fn trio_of(ticket: &Ticket) -> Result<FrozenTrio, ApiError> {
    match &ticket.trio {
        Some(trio) => Ok(trio.clone()),
        None => Err(ApiError::internal(format!(
            "Conquest ticket {} holds no trio",
            ticket.id
        ))),
    }
}

/// R890000: undoes a pair's start by letting go only the seats that point at this match, then the `open`
/// skeleton; a rival match's flag stays, as do the tickets' claims. R1523000: the ledger lets go once the
/// clears landed; failed clears leave both held until the reaper frees them (R1450).
async fn cleanup_pair_start(app: &App, a_profile_id: &str, b_profile_id: &str, match_id: &str) {
    let cleanup = async {
        let mut tx = app.db.begin(None).await?;
        tx.profiles_clear_in_match(a_profile_id, match_id).await?;
        tx.profiles_clear_in_match(b_profile_id, match_id).await?;
        tx.commit().await?;
        let seat = Seat::Match(match_id.to_string());
        for profile_id in [a_profile_id, b_profile_id] {
            app.seats.release(profile_id, &seat);
        }
        discard_open(app, match_id).await
    }
    .await;
    if let Err(cleanup) = cleanup {
        tracing::error!(event = "queue.pair_cleanup_failed", matchId = %match_id, message = %cleanup.message);
    }
}

/// R263: forget the `open` skeleton `tickets_claim_pair` wrote.
pub(crate) async fn discard_open(app: &App, match_id: &str) -> Result<(), ApiError> {
    one_tx!(app.db, |t| t.matches_discard_open(match_id).await?)?;
    Ok(())
}

/// R259: a Conquest pair becomes a series, its first game's id the one `tickets_claim_pair` reserved
/// (R263); nobody is put in a match until both have picked a deck (`series.rs`). Series p1 is R1989000's
/// coin winner.
async fn start_paired_series(
    app: &App,
    a: &Ticket,
    b: &Ticket,
    match_id: &str,
    people: (Option<&PeopleTicket>, Option<&PeopleTicket>),
) -> Result<(), ApiError> {
    let ranked = people.0.is_none_or(|side| side.ranked);
    let (older, younger) = older_first(a, b);
    // R1523000: both seats, or neither, before anything is written: a side that took another game since
    // the sweep's read fails the start as a lost seat does.
    let series_id = new_uuid();
    let lease = match app.seats.reserve(
        &[&older.profile_id, &younger.profile_id],
        Seat::Series {
            id: series_id.clone(),
            game: None,
        },
    ) {
        Ok(lease) => lease,
        Err(taken) => {
            tracing::info!(event = "queue.seat_taken", matchId = %match_id, profileId = %taken.profile);
            if let Err(cleanup) = discard_open(app, match_id).await {
                tracing::error!(event = "queue.pair_cleanup_failed", matchId = %match_id, message = %cleanup.message);
            }
            return Err(pair_refusal(&taken));
        }
    };
    // R143, R259: the server mints the series seed (each game's is `{seed_base}:{n}`) unless an end-to-end
    // enqueue supplied one. R1989000: sides index 0 is the coin winner; R335 alternates.
    let seed_base = take_seed_for_pair(a, b).unwrap_or_else(new_seed);
    let older_is_p1 = take_seat_pin_for_pair(a, b).unwrap_or_else(|| seat_coin_p1_first(&seed_base));
    let (p1, p2) = if older_is_p1 {
        (older, younger)
    } else {
        (younger, older)
    };
    let made = async {
        let input = NewSeriesInput {
            series_id: series_id.clone(),
            first_match_id: match_id.to_string(),
            sides: (
                NewSeriesSide {
                    profile_id: p1.profile_id.clone(),
                    trio: trio_of(p1)?,
                },
                NewSeriesSide {
                    profile_id: p2.profile_id.clone(),
                    trio: trio_of(p2)?,
                },
            ),
            seed_base,
            catalog_version: app.catalog.version.clone(),
            ranked,
        };
        // One transaction, so the series row and `start_series`'s stale-ticket cancels land together: a
        // half-landed 'picking' row would hold both players out of the queue until the deadline (R333).
        let mut tx = app.db.begin(None).await?;
        // R1523000: a newer server holds the seats once the epoch moved on; nothing is written.
        tx.seats_fence(app.seats.epoch()).await?;
        let series = start_series(app, input, &mut tx).await?;
        // R7862009: each token side drives every game of the series.
        crate::bot_api::people::bind_seats(
            &mut tx,
            None,
            Some(&series.id),
            &[
                (a.profile_id.as_str(), people.0),
                (b.profile_id.as_str(), people.1),
            ],
            now_ms(),
        )
        .await?;
        tx.commit().await?;
        Ok::<SeriesRow, ApiError>(series)
    }
    .await;
    let series = match made {
        Ok(series) => {
            lease.commit();
            series
        }
        Err(error) => {
            // As `start_paired_match`'s cleanup: delete the skeleton now, not at the reaper's sweep (R1450).
            if let Err(cleanup) = discard_open(app, match_id).await {
                tracing::error!(event = "queue.pair_cleanup_failed", matchId = %match_id, message = %cleanup.message);
            }
            return Err(error);
        }
    };
    tracing::info!(
        event = "queue.paired",
        mode = "bo3",
        seriesId = %series.id,
        firstMatchId = %match_id,
        tickets = %json_list(&[older.id.clone(), younger.id.clone()]),
        ratings = %json_list(&[older.rating, younger.rating]),
    );
    Ok(())
}

/// The All Random deck R258 deals one seat from the match seed, leaning on the set that seat's ticket
/// picked (R1372, R924000), in the format the pair plays (R6370000).
fn dealt_deck(seed: &str, seat: &str, lean: Option<LeanPick>, format: Option<Format>) -> Vec<String> {
    crate::actor::engine::deal_random_deck_in(&format!("{seed}:{seat}-deck"), lean, format)
}

/// All Random's portrait for one seat (R642), dealt from the seed.
fn dealt_portrait(seed: &str, seat: &str) -> Option<String> {
    Some(jackioh_engine::wire::pick_portrait_from_seed(&format!("{seed}:portrait:{seat}")).to_string())
}

/// R5351000: the win-rate snapshot (R3049000), taken once per sweep, before the first claim needing it.
async fn held_win_rates(app: &App, held: &mut Option<WinRateTable>) -> WinRateTable {
    if let Some(table) = held {
        return table.clone();
    }
    held.insert(crate::api::stats::match_win_rates(app).await).clone()
}

/// Creates the paired match, or for Conquest the series, from two claimed tickets. Best of 1 plays the
/// frozen decks and portraits (R642), Jlore Jlards no deck and dealt portraits (R10375001); All Random (R258)
/// deals both from the seed and each ticket's lean (R1372, R924000), so `(seed, decks, log)` replays it.
async fn start_paired_match(
    app: &Arc<App>,
    a: &Ticket,
    b: &Ticket,
    match_id: &str,
    win_rates: Option<WinRateTable>,
    people: (Option<&PeopleTicket>, Option<&PeopleTicket>),
) -> Result<(), ApiError> {
    if a.mode == QueueMode::Bo3 {
        return start_paired_series(app, a, b, match_id, people).await;
    }
    // R7862003: the unranked queue's match is unranked; R7862009: a token's side is an automated seat.
    let ranked = people.0.is_none_or(|side| side.ranked);
    let automated_of = |ticket: &Ticket| {
        let side = if ticket.id == a.id { people.0 } else { people.1 };
        side.is_some_and(PeopleTicket::automated)
    };
    // R1523000: both seats, or neither, before anything is written, as in `start_paired_series`.
    let lease = match app
        .seats
        .reserve(&[&a.profile_id, &b.profile_id], Seat::Match(match_id.to_string()))
    {
        Ok(lease) => lease,
        Err(taken) => {
            tracing::info!(event = "queue.seat_taken", matchId = %match_id, profileId = %taken.profile);
            cleanup_pair_start(app, &a.profile_id, &b.profile_id, match_id).await;
            return Err(pair_refusal(&taken));
        }
    };
    let seed = take_seed_for_pair(a, b).unwrap_or_else(new_seed);
    let (older, younger) = older_first(a, b);
    let older_is_p1 = take_seat_pin_for_pair(a, b).unwrap_or_else(|| seat_coin_p1_first(&seed));
    let (p1, p2) = if older_is_p1 {
        (older, younger)
    } else {
        (younger, older)
    };
    let random = a.mode == QueueMode::Random;
    // R10375000: a Jlore Jlards seat brings no deck either, and is dealt none: its ticket's is empty.
    let deckless = a.mode.deckless();
    let format = format_played(resolve_format(a.format, b.format, &seed));
    let seats = (
        MatchSeat {
            profile_id: p1.profile_id.clone(),
            player: jackioh_engine::PlayerId::P1,
            deck: if random {
                dealt_deck(&seed, "p1", p1.lean, format)
            } else {
                p1.deck.clone()
            },
            portrait: if deckless {
                dealt_portrait(&seed, "p1")
            } else {
                p1.portrait.clone().flatten()
            },
            // R1834002: a seat of a deckless mode plays no deck, so it wears the account's slots.
            deck_slots: if deckless { None } else { p1.deck_slots.clone() },
        },
        MatchSeat {
            profile_id: p2.profile_id.clone(),
            player: jackioh_engine::PlayerId::P2,
            deck: if random {
                dealt_deck(&seed, "p2", p2.lean, format)
            } else {
                p2.deck.clone()
            },
            portrait: if deckless {
                dealt_portrait(&seed, "p2")
            } else {
                p2.portrait.clone().flatten()
            },
            deck_slots: if deckless { None } else { p2.deck_slots.clone() },
        },
    );

    // `Registry::start` creates the row (R79's clocks), promoting the `open` skeleton to `live`; the
    // skeleton satisfies `profiles.current_match_id`'s foreign key for the earlier `set_in_match` writes.
    {
        let mut tx = app.db.begin(None).await?;
        if let Err(error) = tx.seats_fence(app.seats.epoch()).await {
            drop(tx);
            cleanup_pair_start(app, &a.profile_id, &b.profile_id, match_id).await;
            return Err(ApiError::from(error));
        }
        // §9.5: in-match state is set here and cleared by `results.rs` at every ending. Both seats are
        // claimed compare-and-set (R890000): a refusal is drift, and dropping `tx` rolls both back.
        let a_seated = tx.profiles_set_in_match(&a.profile_id, Some(match_id)).await?;
        let b_seated = tx.profiles_set_in_match(&b.profile_id, Some(match_id)).await?;
        // R7862009: each token side's binding, with the flags, before any socket can ask for it.
        crate::bot_api::people::bind_seats(
            &mut tx,
            Some(match_id),
            None,
            &[
                (a.profile_id.as_str(), people.0),
                (b.profile_id.as_str(), people.1),
            ],
            now_ms(),
        )
        .await?;
        if !a_seated || !b_seated {
            tracing::error!(event = "seats.drift", source = "compare-and-set", matchId = %match_id);
            // Dropped first: the fake store's lock is held by this transaction, and the cleanup begins
            // its own.
            drop(tx);
            cleanup_pair_start(app, &a.profile_id, &b.profile_id, match_id).await;
            return Err(already_in_match());
        }
        tx.commit().await?;
    }
    // R1523000: the record holds both seats now, so the ledger does; a failed start from here lets go of
    // them through its cleanup.
    lease.commit();

    let started = app
        .matches
        .start(
            app,
            StartMatchInput {
                match_id: match_id.to_string(),
                seed,
                catalog_version: app.catalog.version.clone(),
                ranked,
                seats,
                mode: None,
                stake: None,
                win_rates,
                format,
                automated: (automated_of(p1), automated_of(p2)),
                jlards_complexity: None,
            },
        )
        .await;
    if let Err(error) = started {
        // The flags have committed: a failed start would lock both players out until the reaper's sweep
        // (R1450), so undo it now (the tickets stay claimed).
        cleanup_pair_start(app, &a.profile_id, &b.profile_id, match_id).await;
        return Err(error);
    }
    tracing::info!(
        event = "queue.paired",
        mode = a.mode.as_str(),
        matchId = %match_id,
        tickets = %json_list(&[a.id.clone(), b.id.clone()]),
        ratings = %json_list(&[a.rating, b.rating]),
    );
    Ok(())
}

/// Cancels one open ticket in its own transaction under the seat epoch's fence (R1523000). Answers whether
/// it did: `false` when a newer server holds the seats, which leaves the ticket to that server.
async fn cancel_fenced(app: &Arc<App>, ticket: &Ticket, now: i64) -> Result<bool, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let canceled: Result<(), StoreError> = async {
        tx.seats_fence(app.seats.epoch()).await?;
        tx.tickets_cancel(&ticket.id, now).await?;
        Ok(())
    }
    .await;
    match canceled {
        Ok(()) => tx.commit().await.map(|()| true),
        Err(StoreError::Fenced) => Ok(false),
        Err(error) => Err(error),
    }
}

/// One pairing sweep. R166: the oldest ticket is paired first, against the oldest opponent its window
/// admits, not the closest in rating; ties break on ticket id. A failed claim or start is logged
/// (`queue.start_failed`) and the sweep moves on; only its opening reads, its cancels and the bots' roster read
/// can make it `Err`.
/// R5159000: an open ticket of another catalog version is canceled first. R8774000: so, before any pair, is
/// a token's ticket its token can no longer play. Only [`shared_sweep`]'s runner calls it (R9573000), so a
/// process runs one at a time; tests call it directly.
pub async fn try_pair(app: &Arc<App>) -> Result<SweepReport, ApiError> {
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let mut open: Vec<Ticket> = tx.tickets_list_open().await?;
    open.sort_by(|x, y| x.enqueued_at.cmp(&y.enqueued_at).then_with(|| x.id.cmp(&y.id)));
    // Every ticket's terms, read once: which token plays it decides whose requests keep it (R9028000), and
    // pairing reads them below. An empty queue reads none.
    let terms = if open.is_empty() {
        Vec::new()
    } else {
        let ids: Vec<String> = open.iter().map(|ticket| ticket.id.clone()).collect();
        tx.queue_terms_of(&ids).await?
    };
    // R897000: a key with no open ticket is never judged, so one silent for a window is forgotten here,
    // before an empty queue returns.
    let keys: IndexSet<&str> = open.iter().map(|ticket| presence_key(ticket, &terms)).collect();
    app.queue_presence.sweep(now, &keys);
    if open.is_empty() {
        tx.commit().await?;
        return Ok(SweepReport {
            made: 0,
            failed: Vec::new(),
        });
    }

    // R5159000: a ticket enqueued under another catalog version waited through a card patch, its frozen
    // deck checked against cards no longer played: canceled before any pair or bot start. The cancel takes
    // the claims' fence (R1523000): a draining older server must not cancel the newer server's tickets.
    // R10375003: so is a ticket for a mode closed since, which nothing may start.
    let (current, outdated): (Vec<Ticket>, Vec<Ticket>) = open.into_iter().partition(|ticket| {
        ticket.catalog_version == app.catalog.version && crate::jlards::may_start(app, ticket.mode)
    });
    open = current;
    if !outdated.is_empty() {
        // The listing read commits first: each cancel is its own transaction.
        tx.commit().await?;
        for ticket in &outdated {
            // A newer server holds the seats when the cancel is fenced: its sweep judges this ticket.
            if cancel_fenced(app, ticket, now).await? {
                forget_e2e_holds(&ticket.id);
                app.queue_presence.forget(presence_key(ticket, &terms));
                tracing::info!(
                    event = "queue.catalog_changed",
                    profileId = %ticket.profile_id,
                    ticketId = %ticket.id,
                    catalogVersion = %ticket.catalog_version,
                    mode = ticket.mode.as_str(),
                );
            }
        }
        if open.is_empty() {
            return Ok(SweepReport {
                made: 0,
                failed: Vec::new(),
            });
        }
        tx = app.db.begin(None).await?;
    }

    // R897000: a ticket unheard from for over `QUEUE_TICKET_STALE_MS` leaves the sweep before pairing, so an
    // absent player is never seated nor takes a phantom ranked loss. A player never heard from gets
    // `enqueued_at`'s grace. R9028000: a token's ticket is judged by its token's requests alone. R9574000: a
    // player whose request is in flight is not absent.
    let gone = |ticket: &Ticket| {
        app.queue_presence
            .stale(presence_key(ticket, &terms), ticket.enqueued_at, now)
    };
    let (stale, live): (Vec<Ticket>, Vec<Ticket>) = open.into_iter().partition(gone);
    open = live;
    // R8775000: a restarted server cancels nothing until it has listened one window; until then a stale
    // ticket stays open and only sits this sweep out. A claim landed since stands (`tickets_cancel` closes
    // only an open ticket). The cancel takes the claims' fence (R1523000, R6313000), as the catalog cancel
    // does: a draining older server hears nothing once the players' requests reach the newer one, and must
    // not end the newer server's tickets.
    if !stale.is_empty() && app.queue_presence.expiry_due(now) {
        tx.commit().await?;
        for ticket in &stale {
            // R9574000: the cancels before this one took time, so a ticket heard from since stays open and
            // sits this sweep out.
            if !gone(ticket) {
                continue;
            }
            // Fenced (R6313000): a newer server holds the seats, and its sweep judges this ticket.
            if cancel_fenced(app, ticket, now).await? {
                forget_e2e_holds(&ticket.id);
                app.queue_presence.forget(presence_key(ticket, &terms));
                tracing::info!(
                    event = "queue.expired",
                    profileId = %ticket.profile_id,
                    ticketId = %ticket.id,
                );
            }
        }
        tx = app.db.begin(None).await?;
    }
    if open.is_empty() {
        tx.commit().await?;
        return Ok(SweepReport {
            made: 0,
            failed: Vec::new(),
        });
    }

    // §9.5's "not in a match" holds at pairing too: a ticket whose owner joined a room match, a series
    // (R264) or a live co-op match (R1065000) must not become a second match.
    let owners: Vec<String> = open.iter().map(|ticket| ticket.profile_id.clone()).collect();
    // Scoped to the owners (R264).
    let mut busy: IndexSet<String> = tx.profiles_in_match(&owners).await?.into_iter().collect();
    // R641000, scoped to the owners.
    let in_series: IndexSet<String> = tx.presence_in_series(&owners).await?.into_iter().collect();
    busy.extend(in_series.iter().cloned());
    // R1065000: a live co-op match sets no in-match flag, so it is read apart.
    let in_duos = tx.presence_in_duos(&owners).await?;
    busy.extend(in_duos.into_keys());
    // R9256005.
    busy.extend(tx.battlegrounds_playing(&owners).await?);
    tx.commit().await?;
    let mut taken: IndexSet<String> = open
        .iter()
        .filter(|ticket| busy.contains(&ticket.profile_id))
        .map(|ticket| ticket.id.clone())
        .collect();
    let mut report = SweepReport {
        made: 0,
        failed: Vec::new(),
    };
    let mut win_rates: Option<WinRateTable> = None;
    // R7862001, R7862003: each ticket's queue, token, linked addresses and opt-in.
    let people = crate::bot_api::people::people_tickets(app, &open, &terms).await?;
    // R8774000, R10418001: a ticket `people_tickets` left out is a token's or a visitor's whose seat would
    // refuse it. It is out of this sweep whether or not its cancel lands, so a fenced server tries no claim for it (R1523000).
    for ticket in open.iter().filter(|ticket| !people.contains_key(&ticket.id)) {
        taken.insert(ticket.id.clone());
        if cancel_fenced(app, ticket, now).await? {
            forget_e2e_holds(&ticket.id);
            app.queue_presence.forget(presence_key(ticket, &terms));
            let token = terms
                .iter()
                .any(|terms| terms.ticket_id == ticket.id && terms.token_id.is_some());
            tracing::info!(
                event = if token { "queue.token_refused" } else { "queue.visitor_refused" },
                profileId = %ticket.profile_id,
                ticketId = %ticket.id,
            );
        }
    }
    let meet = |a: &Ticket, b: &Ticket| match (people.get(&a.id), people.get(&b.id)) {
        (Some(a), Some(b)) => jackioh_shared::bot_people::may_meet(a, b),
        _ => false,
    };

    for a in &open {
        if taken.contains(&a.id) {
            continue;
        }
        let casual = people.get(&a.id).is_some_and(|side| !side.ranked);
        for b in &open {
            if b.id == a.id || taken.contains(&b.id) {
                continue;
            }
            if !qualifies(a, b, now, casual) || !meet(a, b) {
                continue;
            }
            // R10418001: past a cap on visitors in games (R10639000) the start would fail after the claim, and
            // cost the other side their ticket. Both wait instead.
            if !app.seats.have_room_for(&[&a.profile_id, &b.profile_id]) {
                continue;
            }

            // R5351000: before the claim, so a ticket stays open (and /api/me says queued) while the
            // statistics load.
            let table = if a.mode == QueueMode::Bo3 {
                None
            } else {
                Some(held_win_rates(app, &mut win_rates).await)
            };
            let match_id = new_uuid();
            // R9575000: before the claim, whose ticket already names the match to a join being answered.
            let _starting = app.matches.starting(&match_id, &[&a.profile_id, &b.profile_id]);
            // §9.5: "both tickets are claimed in one atomic statement". Everything before this is a
            // guess; only a `true` here gives this process the right to create a match.
            let claimed: Result<bool, ApiError> = async {
                // R10639000: before the claim, so a failure leaves both tickets open.
                if [a, b].iter().any(|ticket| people.get(&ticket.id).is_some_and(|side| side.visitor)) {
                    crate::seats::admit_visitors(app, &[&a.profile_id, &b.profile_id]).await?;
                }
                let mut tx = app.db.begin(None).await?;
                // R1523000: a server a newer one has fenced claims nothing; both stay open for its sweep.
                tx.seats_fence(app.seats.epoch()).await?;
                let won = match tx.tickets_claim_pair(&a.id, &b.id, &match_id, now).await {
                    Ok(won) => won,
                    // R9573000: a claim that lost to another server's by a deadlock wrote nothing.
                    Err(StoreError::Deadlock) => {
                        tracing::info!(event = "queue.claim_deadlocked", tickets = %json_list(&[a.id.clone(), b.id.clone()]));
                        return Ok(false);
                    }
                    Err(error) => return Err(error.into()),
                };
                tx.commit().await?;
                Ok(won)
            }
            .await;
            let won = match claimed {
                Ok(won) => won,
                // A failed claim ends that pair, not the sweep: both tickets are marked taken so no later
                // iteration retries them.
                Err(error) => {
                    tracing::warn!(event = "queue.start_failed", matchId = %match_id, tickets = %json_list(&[a.id.clone(), b.id.clone()]), message = %error.message);
                    report.failed.push(FailedStart {
                        ticket_ids: vec![a.id.clone(), b.id.clone()],
                        error,
                    });
                    taken.insert(a.id.clone());
                    taken.insert(b.id.clone());
                    break;
                }
            };
            if !won {
                // Another matcher took one: never create a match for a ticket we did not claim.
                let still: Result<Option<Ticket>, StoreError> =
                    async { one_tx!(app.db, |t| t.tickets_get(&a.id).await?) }.await;
                let open = match still {
                    Ok(still) => still.is_some_and(|ticket| ticket.status == TicketStatus::Open),
                    Err(error) => {
                        tracing::warn!(event = "queue.reread_failed", ticketId = %a.id, message = %error);
                        false
                    }
                };
                if !open {
                    taken.insert(a.id.clone());
                    break;
                }
                taken.insert(b.id.clone());
                continue;
            }

            // R897000: both tickets left `open`, paired or claimed; their presence goes with them, whatever
            // the start that follows.
            taken.insert(a.id.clone());
            taken.insert(b.id.clone());
            app.queue_presence.forget(presence_key(a, &terms));
            app.queue_presence.forget(presence_key(b, &terms));
            let sides = (people.get(&a.id), people.get(&b.id));
            match start_paired_match(app, a, b, &match_id, table, sides).await {
                Ok(()) => {
                    report.made += 1;
                    break;
                }
                Err(error) => {
                    tracing::warn!(event = "queue.start_failed", matchId = %match_id, tickets = %json_list(&[a.id.clone(), b.id.clone()]), message = %error.message);
                    report.failed.push(FailedStart {
                        ticket_ids: vec![a.id.clone(), b.id.clone()],
                        error,
                    });
                    break;
                }
            }
        }
    }

    // R1453: only after every pair of people this sweep could make, so a person always precedes a bot.
    // R7862004: never a token's ticket, which waits for one of its own queue. R7862003, R10418001: a Casual
    // ticket gets one only while `GUEST_PLAY` is on.
    if app.env.ladder_bots {
        let open: Vec<Ticket> = open
            .into_iter()
            .filter(|ticket| {
                people
                    .get(&ticket.id)
                    .is_some_and(|people| (people.ranked || app.env.guest_play) && !people.automated())
            })
            .collect();
        let bot_made = pair_with_bots(
            app,
            &open,
            &people,
            &mut taken,
            now,
            &mut report.failed,
            &mut win_rates,
        )
        .await?;
        report.made += bot_made;
    }

    Ok(report)
}

/// R1453, R10418001: the bot a ticket plays: near a person's own rating, the easiest for a visitor.
fn opponent_for<'a>(
    ticket: &Ticket,
    visitor: bool,
    bots: &'a [BotRow],
    recent: &[String],
    busy: &IndexSet<String>,
    hour: i32,
    catalog_version: &str,
) -> Option<&'a BotRow> {
    if visitor {
        choose_easiest_bot(ticket, bots, recent, busy, hour, catalog_version)
    } else {
        choose_bot(ticket, bots, recent, busy, hour, catalog_version)
    }
}

/// R1453: pairs each ticket still open and past its fallback time, oldest first, with the bot
/// [`opponent_for`] names, in a game of the ticket's own queue, claimed in one statement (`tickets_claim_for_bot`; a Conquest ticket's in
/// `start_bot_series`, R641000). A lost claim waits for the next sweep; failures go in `failed`; only the
/// opening roster read can make it `Err`.
async fn pair_with_bots(
    app: &Arc<App>,
    open: &[Ticket],
    people: &IndexMap<String, PeopleTicket>,
    taken: &mut IndexSet<String>,
    now: i64,
    failed: &mut Vec<FailedStart>,
    win_rates: &mut Option<WinRateTable>,
) -> Result<usize, ApiError> {
    let due: Vec<&Ticket> = open
        .iter()
        .filter(|ticket| !taken.contains(&ticket.id) && fallback_due(ticket, now))
        .collect();
    if due.is_empty() {
        return Ok(0);
    }
    // R641000, scoped to the roster.
    let (bots, bot_busy): (Vec<BotRow>, Vec<String>) = one_tx!(app.db, |t| {
        let bots = t.bots_list().await?;
        let ids: Vec<String> = bots.iter().map(|bot| bot.profile_id.clone()).collect();
        let mut busy = t.presence_in_series(&ids).await?;
        // R9257000: a bot in a lobby would be chosen again every sweep, and its seat refused every time.
        busy.extend(t.battlegrounds_playing(&ids).await?);
        (bots, busy)
    })?;
    let hour = hour_of(now);
    let visits = |ticket: &Ticket| people.get(&ticket.id).is_some_and(|side| side.visitor);
    let mut busy: IndexSet<String> = bot_busy.into_iter().collect();
    // R9573000: the recent opponents only narrow the choice, so with no bot free for this ticket they are
    // not read. Only the pre-check survivors enter the one batched read below.
    let candidates: Vec<&Ticket> = due
        .into_iter()
        .filter(|ticket| {
            let version = &app.catalog.version;
            opponent_for(ticket, visits(ticket), &bots, &[], &busy, hour, version).is_some()
        })
        .collect();
    if candidates.is_empty() {
        return Ok(0);
    }
    let ids: Vec<&str> = candidates
        .iter()
        .map(|ticket| ticket.profile_id.as_str())
        .collect();
    let recents = one_tx!(app.db, |t| {
        t.results_recent_opponents_many(&ids, BOT_RECENT_OPPONENTS)
            .await?
    })?;
    let mut made = 0;
    for (ticket, recent) in candidates.into_iter().zip(recents) {
        let visitor = visits(ticket);
        let Some(bot) = opponent_for(ticket, visitor, &bots, &recent, &busy, hour, &app.catalog.version)
        else {
            continue;
        };
        let ranked = people.get(&ticket.id).is_none_or(|side| side.ranked);
        let match_id = new_uuid();
        if ticket.mode == QueueMode::Bo3 {
            match start_bot_series(app, ticket, bot, &match_id, now, ranked).await {
                Ok(true) => {
                    app.queue_presence.forget(&ticket.profile_id);
                }
                Ok(false) => continue,
                Err(error) => {
                    tracing::warn!(event = "queue.start_failed", matchId = %match_id, tickets = %json_list(std::slice::from_ref(&ticket.id)), message = %error.message);
                    failed.push(FailedStart {
                        ticket_ids: vec![ticket.id.clone()],
                        error,
                    });
                    taken.insert(ticket.id.clone());
                    continue;
                }
            }
            taken.insert(ticket.id.clone());
            busy.insert(bot.profile_id.clone());
            made += 1;
            continue;
        }
        // R5351000: the statistics before any seat or claim, so the ticket stays open while they load.
        let table = held_win_rates(app, win_rates).await;
        // R1523000: both seats, or neither, before the claim; one taken since the sweep's read leaves the
        // ticket for the next sweep.
        let Ok(lease) = app.seats.reserve(
            &[&ticket.profile_id, &bot.profile_id],
            Seat::Match(match_id.clone()),
        ) else {
            continue;
        };
        // R9575000: as for a pair.
        let _starting = app
            .matches
            .starting(&match_id, &[&ticket.profile_id, &bot.profile_id]);
        let claimed: Result<bool, ApiError> = async {
            // R10639000, as for a pair.
            if visitor {
                crate::seats::admit_visitors(app, &[&ticket.profile_id]).await?;
            }
            let mut tx = app.db.begin(None).await?;
            tx.seats_fence(app.seats.epoch()).await?;
            let won = tx
                .tickets_claim_for_bot(&ticket.id, &bot.profile_id, &match_id, now)
                .await?;
            tx.commit().await?;
            Ok(won)
        }
        .await;
        let won = match claimed {
            Ok(won) => won,
            Err(error) => {
                tracing::warn!(event = "queue.start_failed", matchId = %match_id, tickets = %json_list(std::slice::from_ref(&ticket.id)), message = %error.message);
                failed.push(FailedStart {
                    ticket_ids: vec![ticket.id.clone()],
                    error,
                });
                taken.insert(ticket.id.clone());
                continue;
            }
        };
        if !won {
            continue;
        }
        taken.insert(ticket.id.clone());
        busy.insert(bot.profile_id.clone());
        app.queue_presence.forget(&ticket.profile_id);
        if let Err(error) = start_bot_match(app, ticket, bot, &match_id, lease, table, ranked).await {
            tracing::warn!(event = "queue.start_failed", matchId = %match_id, tickets = %json_list(std::slice::from_ref(&ticket.id)), message = %error.message);
            failed.push(FailedStart {
                ticket_ids: vec![ticket.id.clone()],
                error,
            });
            continue;
        }
        made += 1;
    }
    Ok(made)
}

/// R641000: the series, `ranked` as the ticket is (R604, R10418001), a Conquest ticket and its bot play, the claim and the series row in
/// one transaction; between games the series alone holds the bot. Series p1 is R1989000's coin winner
/// (R335). False when the bot has no trio or the claim lost.
async fn start_bot_series(
    app: &Arc<App>,
    ticket: &Ticket,
    bot: &BotRow,
    match_id: &str,
    now: i64,
    ranked: bool,
) -> Result<bool, ApiError> {
    let person_trio = trio_of(ticket)?;
    let Some(bot_trio) = bot.trio.clone() else {
        return Ok(false);
    };
    // R1523000: both sides' seats in the series, or neither, before the claim.
    let series_id = new_uuid();
    let Ok(lease) = app.seats.reserve(
        &[&ticket.profile_id, &bot.profile_id],
        Seat::Series {
            id: series_id.clone(),
            game: None,
        },
    ) else {
        return Ok(false);
    };
    let mut tx = app.db.begin(None).await?;
    tx.seats_fence(app.seats.epoch()).await?;
    let won = tx
        .tickets_claim_for_bot_series(&ticket.id, &bot.profile_id, match_id, now)
        .await?;
    if !won {
        return Ok(false);
    }
    let seed_base = seeds().shift_remove(&ticket.id).unwrap_or_else(new_seed);
    let pin = seat_pins().shift_remove(&ticket.id);
    let person_is_p1 = pin
        .map(|seat| seat == jackioh_engine::PlayerId::P1)
        .unwrap_or_else(|| seat_coin_p1_first(&seed_base));
    let (first, second) = if person_is_p1 {
        (
            NewSeriesSide {
                profile_id: ticket.profile_id.clone(),
                trio: person_trio,
            },
            NewSeriesSide {
                profile_id: bot.profile_id.clone(),
                trio: bot_trio,
            },
        )
    } else {
        (
            NewSeriesSide {
                profile_id: bot.profile_id.clone(),
                trio: bot_trio,
            },
            NewSeriesSide {
                profile_id: ticket.profile_id.clone(),
                trio: person_trio,
            },
        )
    };
    let input = NewSeriesInput {
        series_id,
        first_match_id: match_id.to_string(),
        sides: (first, second),
        seed_base,
        catalog_version: app.catalog.version.clone(),
        ranked,
    };
    let series = start_series(app, input, &mut tx).await?;
    tx.commit().await?;
    lease.commit();
    tracing::info!(
        event = "queue.paired_bot",
        mode = "bo3",
        seriesId = %series.id,
        firstMatchId = %match_id,
        ticket = %ticket.id,
        botId = %bot.profile_id,
        ratings = %json_list(&[ticket.rating, bot.rating]),
    );
    Ok(true)
}

/// R1453: the match, `ranked` as the ticket is (R604, R10418001), a ticket and its claimed bot play, seated by the seed's coin (R1989000).
/// Best of 1 plays the frozen deck against a bot deck from the seed (`{seed}:bot-deck`); All Random deals
/// both seats (R258, R642), the bot's with no lean. `lease` holds both seats in the ledger (R1523000)
/// until the record holds them too.
async fn start_bot_match(
    app: &Arc<App>,
    ticket: &Ticket,
    bot: &BotRow,
    match_id: &str,
    lease: Lease<'_>,
    win_rates: WinRateTable,
    ranked: bool,
) -> Result<(), ApiError> {
    let seed = seeds().shift_remove(&ticket.id).unwrap_or_else(new_seed);
    let pin = seat_pins().shift_remove(&ticket.id);
    let person_is_p1 = pin
        .map(|seat| seat == jackioh_engine::PlayerId::P1)
        .unwrap_or_else(|| seat_coin_p1_first(&seed));
    let (human_player, bot_player) = if person_is_p1 {
        (jackioh_engine::PlayerId::P1, jackioh_engine::PlayerId::P2)
    } else {
        (jackioh_engine::PlayerId::P2, jackioh_engine::PlayerId::P1)
    };
    let random = ticket.mode == QueueMode::Random;
    let deckless = ticket.mode.deckless();
    // R1452, R6370000: the ticket's pick alone, on the seed: a `random` one draws a format as two would.
    let format = format_played(resolve_format(ticket.format, ticket.format, &seed));
    let human = MatchSeat {
        profile_id: ticket.profile_id.clone(),
        player: human_player,
        deck: if random {
            dealt_deck(&seed, human_player.as_str(), ticket.lean, format)
        } else {
            ticket.deck.clone()
        },
        portrait: if deckless {
            dealt_portrait(&seed, human_player.as_str())
        } else {
            ticket.portrait.clone().flatten()
        },
        deck_slots: if deckless { None } else { ticket.deck_slots.clone() },
    };
    // Everything after the claim lets both go if it fails, as the claim already seated the bot; else only
    // the stale-start release (R1454) or the open-row sweep (R1450) would. The player's seat is
    // compare-and-set (R890000): a room join that seated them since loses it. The transaction ends before
    // the cleanup begins its own (the fake store's lock).
    let seated: Result<bool, ApiError> = async {
        let mut tx = app.db.begin(None).await?;
        tx.seats_fence(app.seats.epoch()).await?;
        let won = tx
            .profiles_set_in_match(&ticket.profile_id, Some(match_id))
            .await?;
        if won {
            tx.commit().await?;
        }
        Ok(won)
    }
    .await;
    match seated {
        // R1523000: the record holds both seats now (the claim seated the bot), so the ledger does.
        Ok(true) => lease.commit(),
        Ok(false) => {
            tracing::error!(event = "seats.drift", source = "compare-and-set", matchId = %match_id);
            cleanup_pair_start(app, &ticket.profile_id, &bot.profile_id, match_id).await;
            return Err(already_in_match());
        }
        Err(error) => {
            cleanup_pair_start(app, &ticket.profile_id, &bot.profile_id, match_id).await;
            return Err(error);
        }
    }

    let started = async {
        let bot_seat = if deckless {
            MatchSeat {
                profile_id: bot.profile_id.clone(),
                player: bot_player,
                deck: if random {
                    dealt_deck(&seed, bot_player.as_str(), None, format)
                } else {
                    Vec::new()
                },
                portrait: dealt_portrait(&seed, bot_player.as_str()),
                deck_slots: None,
            }
        } else {
            let picked = jackioh_engine::Rng::new(&format!("{seed}:bot-deck"), 0)
                .pick(&bot.decks)
                .cloned()
                .ok_or_else(|| ApiError::internal(format!("bot {} holds no deck", bot.profile_id)))?;
            // R1834005: the bot's deck carries the slots it drew for it.
            MatchSeat {
                profile_id: bot.profile_id.clone(),
                player: bot_player,
                deck: picked.cards,
                portrait: Some(picked.portrait),
                deck_slots: picked.slots,
            }
        };
        let seats = if person_is_p1 {
            (human, bot_seat)
        } else {
            (bot_seat, human)
        };

        app.matches
            .start(
                app,
                StartMatchInput {
                    match_id: match_id.to_string(),
                    seed: seed.clone(),
                    catalog_version: app.catalog.version.clone(),
                    ranked,
                    seats,
                    mode: None,
                    stake: None,
                    win_rates: Some(win_rates),
                    format,
                    automated: (false, false),
                    jlards_complexity: None,
                },
            )
            .await
    }
    .await;
    if let Err(error) = started {
        // As `start_paired_match`'s. The clears are conditional (R890000), which also releases the bot
        // `tickets_claim_for_bot` seated.
        cleanup_pair_start(app, &ticket.profile_id, &bot.profile_id, match_id).await;
        return Err(error);
    }
    tracing::info!(
        event = "queue.paired_bot",
        mode = ticket.mode.as_str(),
        matchId = %match_id,
        ticket = %ticket.id,
        botId = %bot.profile_id,
        ratings = %json_list(&[ticket.rating, bot.rating]),
    );
    Ok(())
}

/// R1555000: kicks off a ranked (R604) Best-of-1 match between two bots when fewer than
/// `BOT_VS_BOT_MAX_LIVE` are live, no ticket is open, a bot is grinding, none ended in the last
/// `BOT_VS_BOT_MIN_GAP_SECONDS`, and `choose_bot_pair` names a pair, claimed in one statement
/// (`bots_claim_pair`). R1989000: the seed's coin seats them; rated as any bot game (R610, R611, R640000).
/// A bot match a restart cut off is folded back first (§9.5).
pub async fn kick_off_bot_match(app: &Arc<App>, now: i64) -> Result<Option<String>, ApiError> {
    let (states, queued) = {
        let mut tx = app.db.begin(None).await?;
        let states = tx.bots_states().await?;
        let queued = tx.tickets_count_open().await?;
        tx.commit().await?;
        (states, queued)
    };
    let live = bot_matches(states.iter().map(|bot| bot.in_match_id.as_deref()));
    for match_id in live.iter().filter(|match_id| !app.matches.has(match_id)) {
        if let Err(error) = app.matches.actor_for(app, match_id).await {
            tracing::warn!(event = "bots.match.resume_failed", matchId = %match_id, message = %error);
        }
    }
    if queued > 0
        || live.len() >= BOT_VS_BOT_MAX_LIVE
        || !states.iter().any(|bot| bot.grinding && bot.retired_at.is_none())
    {
        return Ok(None);
    }
    let games = one_tx!(app.db, |t| {
        t.ranked_bot_games_since(bot_match_gap_since(now)).await?
    })?;
    if !bot_match_gap_passed(&games, now) {
        return Ok(None);
    }
    let (bots, busy) = {
        let mut tx = app.db.begin(None).await?;
        let bots = tx.bots_list().await?;
        // R641000, scoped to the roster.
        let ids: Vec<String> = bots.iter().map(|bot| bot.profile_id.clone()).collect();
        let mut busy: IndexSet<String> = tx.presence_in_series(&ids).await?.into_iter().collect();
        // R9257000, as `pair_with_bots`.
        busy.extend(tx.battlegrounds_playing(&ids).await?);
        tx.commit().await?;
        (bots, busy)
    };
    let grinders: Vec<&str> = bots
        .iter()
        .filter(|bot| bot.grinding && bot.retired_at.is_none())
        .map(|bot| bot.profile_id.as_str())
        .collect();
    let faced = if grinders.is_empty() {
        Vec::new()
    } else {
        one_tx!(app.db, |t| {
            t.results_recent_opponents_many(&grinders, BOT_RECENT_OPPONENTS)
                .await?
        })?
    };
    let recent: IndexMap<String, Vec<String>> = grinders.into_iter().map(str::to_string).zip(faced).collect();
    let Some((grinder, opponent)) =
        choose_bot_pair(&bots, &recent, &busy, hour_of(now), &app.catalog.version)
    else {
        return Ok(None);
    };
    let match_id = new_uuid();
    let players = (grinder.profile_id.clone(), opponent.profile_id.clone());
    // R1523000: both bots' seats, or neither, before the claim; a bot another door took since the read
    // (a rematch, a person's fallback) is a claim that loses.
    let Ok(lease) = app
        .seats
        .reserve(&[&players.0, &players.1], Seat::Match(match_id.clone()))
    else {
        return Ok(None);
    };
    let mut tx = app.db.begin(None).await?;
    tx.seats_fence(app.seats.epoch()).await?;
    if !tx
        .bots_claim_pair(&players, &match_id, &app.catalog.version, now)
        .await?
    {
        return Ok(None);
    }
    tx.commit().await?;
    lease.commit();

    let seed = new_seed();
    let grinder_is_p1 = seat_coin_p1_first(&seed);
    let (grinder_player, opponent_player) = if grinder_is_p1 {
        (jackioh_engine::PlayerId::P1, jackioh_engine::PlayerId::P2)
    } else {
        (jackioh_engine::PlayerId::P2, jackioh_engine::PlayerId::P1)
    };
    let seat = |bot: &BotRow, player: jackioh_engine::PlayerId| -> Result<MatchSeat, ApiError> {
        let picked = jackioh_engine::Rng::new(&format!("{seed}:bot-deck:{}", player.as_str()), 0)
            .pick(&bot.decks)
            .cloned()
            .ok_or_else(|| ApiError::internal(format!("bot {} holds no deck", bot.profile_id)))?;
        Ok(MatchSeat {
            profile_id: bot.profile_id.clone(),
            player,
            deck: picked.cards,
            portrait: Some(picked.portrait),
            deck_slots: picked.slots,
        })
    };
    let started = async {
        let grinder_seat = seat(grinder, grinder_player)?;
        let opponent_seat = seat(opponent, opponent_player)?;
        let seats = if grinder_is_p1 {
            (grinder_seat, opponent_seat)
        } else {
            (opponent_seat, grinder_seat)
        };
        app.matches
            .start(
                app,
                StartMatchInput {
                    match_id: match_id.clone(),
                    seed: seed.clone(),
                    catalog_version: app.catalog.version.clone(),
                    ranked: true,
                    seats,
                    mode: Some(QueueMode::Bo1),
                    stake: None,
                    win_rates: None,
                    format: None,
                    automated: (false, false),
                    jlards_complexity: None,
                },
            )
            .await
    }
    .await;
    if let Err(error) = started {
        cleanup_pair_start(app, &players.0, &players.1, &match_id).await;
        return Err(error);
    }
    tracing::info!(
        event = "queue.paired_bots",
        matchId = %match_id,
        botIds = %json_list(&[players.0.clone(), players.1.clone()]),
        ratings = %json_list(&[grinder.rating, opponent.rating]),
    );
    Ok(Some(match_id))
}

/// What a sweep answers everyone who asked for it (R9573000).
type SweepAnswer<R> = Result<Arc<R>, ApiError>;

/// R9573000: the process's sweeps of one queue, one at a time. One a queue per `App`.
pub struct QueueSweeps<R = SweepReport> {
    state: Mutex<SweepState<R>>,
}

struct SweepState<R> {
    /// A runner ([`run_sweeps`]) is at work, so it takes whoever asks next.
    running: bool,
    /// Who asked since the last sweep began.
    asked: Vec<oneshot::Sender<SweepAnswer<R>>>,
}

impl<R> Default for QueueSweeps<R> {
    fn default() -> QueueSweeps<R> {
        QueueSweeps {
            state: Mutex::new(SweepState {
                running: false,
                asked: Vec::new(),
            }),
        }
    }
}

/// A queue whose joins and beat share its sweeps (R9573000).
pub(crate) trait SweptQueue: 'static {
    type Report: Send + Sync + 'static;
    /// The event a failed sweep is logged as.
    const FAILED: &'static str;
    fn sweeps(app: &App) -> &QueueSweeps<Self::Report>;
    fn sweep(app: Arc<App>) -> impl Future<Output = Result<Self::Report, ApiError>> + Send;
}

/// The card game's queue.
pub(crate) struct CardQueue;

impl SweptQueue for CardQueue {
    type Report = SweepReport;
    const FAILED: &'static str = "queue.sweep_failed";

    fn sweeps(app: &App) -> &QueueSweeps {
        &app.queue_sweeps
    }

    async fn sweep(app: Arc<App>) -> Result<SweepReport, ApiError> {
        Box::pin(try_pair(&app)).await
    }
}

/// R9573000: asks for a sweep that begins after this call, so one that reads every ticket already inserted. A
/// sweep already running may have read the queue before, so it does not answer; whoever asks while it runs
/// shares the next. R5418000: the sweeps run on a task of their own, so they go on when nobody waits any more
/// (a request cut off, the loop aborted) and the shutdown drain waits for them.
fn ask_sweep<Q: SweptQueue>(app: &Arc<App>) -> oneshot::Receiver<SweepAnswer<Q::Report>> {
    let (asked, answer) = oneshot::channel();
    let start = {
        let mut state = lock(&Q::sweeps(app).state);
        state.asked.push(asked);
        !std::mem::replace(&mut state.running, true)
    };
    if start {
        crate::app::spawn_start(app, run_sweeps::<Q>(Arc::clone(app)));
    }
    answer
}

/// Sweeps until nobody has asked for another.
async fn run_sweeps<Q: SweptQueue>(app: Arc<App>) {
    loop {
        let asked = {
            let mut state = lock(&Q::sweeps(&app).state);
            if state.asked.is_empty() {
                state.running = false;
                return;
            }
            std::mem::take(&mut state.asked)
        };
        // Its own task: a panic ends this sweep alone, and whoever waits is answered.
        let answer = match tokio::spawn(Q::sweep(Arc::clone(&app))).await {
            Ok(swept) => swept.map(Arc::new),
            Err(error) => Err(ApiError::internal(format!("the sweep stopped: {error}"))),
        };
        if let Err(error) = &answer {
            tracing::warn!(event = Q::FAILED, message = %error.message);
        }
        for waiting in asked {
            // One cut off has stopped listening.
            let _ = waiting.send(answer.clone());
        }
    }
}

/// R9573000: [`ask_sweep`], awaited to its end.
async fn shared_sweep<Q: SweptQueue>(app: &Arc<App>) -> SweepAnswer<Q::Report> {
    ask_sweep::<Q>(app)
        .await
        .unwrap_or_else(|_| Err(ApiError::internal("the sweep stopped")))
}

/// What a join learned of its sweep.
pub(crate) enum JoinSweep<R> {
    /// It ended; its report, or none when it failed.
    Ended(Option<Arc<R>>),
    /// It still runs, `QUEUE_JOIN_WAIT_MS` on.
    Running,
}

/// R9573000: the sweep a join runs, waited for at most `QUEUE_JOIN_WAIT_MS`. A sweep that failed is logged by
/// its runner and is not the join's failure: the ticket is queued.
pub(crate) async fn sweep_for_join<Q: SweptQueue>(app: &Arc<App>) -> JoinSweep<Q::Report> {
    let wait = Duration::from_millis(QUEUE_JOIN_WAIT_MS as u64);
    match tokio::time::timeout(wait, shared_sweep::<Q>(app)).await {
        Ok(answer) => JoinSweep::Ended(answer.ok()),
        Err(_) => JoinSweep::Running,
    }
}

/// §9.5: "Pairing runs on enqueue plus a sweeper every few seconds" (R108,
/// `MATCHMAKER_SWEEP_INTERVAL_SECONDS`); `app.rs` spawns it (SURFACE §11.2). A sweep starts one interval
/// after the last, on tokio's clock, so a test drives it with `tokio::time::advance`.
pub async fn run_matchmaker(app: Arc<App>) {
    let mut failing = FailingStreak::new("matchmaker");
    // Its own streak: a healthy card queue must not reset it.
    let mut failing_battlegrounds = FailingStreak::new("battlegrounds.queue");
    loop {
        tokio::time::sleep(Duration::from_secs(MATCHMAKER_SWEEP_INTERVAL_SECONDS as u64)).await;
        // R1454: a bot (and its player) a cut-off start still holds is let go before the sweep, whatever
        // `LADDER_BOTS` says now.
        if let Err(error) = crate::bots::pool::release_stale_starts(&app, now_ms()).await {
            tracing::warn!(event = "bots.start.release_failed", message = %error);
        }
        if let Err(error) = failing.track(shared_sweep::<CardQueue>(&app).await) {
            tracing::warn!(event = "matchmaker.sweep_failed", message = %error.message);
        }
        // R7861005: the arena's queue, paired or filled by a house bot on the same beat.
        if app.bot_api_live
            && let Err(error) = Box::pin(crate::bot_api::arena::sweep(&app, now_ms())).await
        {
            tracing::warn!(event = "arena.sweep_failed", message = %error.message);
        }
        // R9257000: Battlegrounds' queue, emptied while the mode is closed, and then its bots' own games (R9257002).
        // Its runner logs a failed sweep; the beat only counts the run of them.
        let _ =
            failing_battlegrounds.track(shared_sweep::<crate::battlegrounds::queue::RankedQueue>(&app).await);
        crate::battlegrounds::careers::kick_off(&app);
        // R1555000: after the sweep, so a ticket it could pair is never left for a bot match, and only
        // with the queue empty.
        if app.env.ladder_bots
            && let Err(error) = kick_off_bot_match(&app, now_ms()).await
        {
            tracing::warn!(event = "bots.match.failed", message = %error.message);
        }
    }
}

// ---- Routes ----

/// `POST /api/queue` (active, §9.4's gate, which lets a visitor by while `GUEST_PLAY` is on): §9.5's enqueue,
/// pairing in the request so a player who pairs at once learns it from the response; the sweep is shared and
/// waited for at most `QUEUE_JOIN_WAIT_MS` (R5418000, R9573000). Takes `&Arc<App>` where SURFACE §11.2 writes `&App`, as
/// `Registry::start` does.
pub async fn enqueue(app: &Arc<App>, req: Req) -> ApiResult {
    enqueue_route(app, req).await
}

/// R7862003, R10418000: Casual is open while the Bot API is live or `GUEST_PLAY` is on.
fn casual_open(app: &App) -> bool {
    app.bot_api_live || app.env.guest_play
}

/// R10418000, R10419000: whether a visitor may bring what a Casual or a 1v1 lobby pick's body asks: not Conquest,
/// nor a saved deck.
pub(crate) fn open_to_visitors(body: &Value) -> bool {
    let mode = body.get("mode").and_then(Value::as_str);
    let saved = body.get("deckId").is_some_and(|id| !id.is_null());
    mode != Some("bo3") && !(mode == Some("bo1") && saved)
}

async fn enqueue_route(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    // R7862003: `ranked: false` is Casual, the unranked queue.
    let ranked = match req.body.get("ranked") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(ranked)) => *ranked,
        Some(_) => return Err(bad_request("\"ranked\" must be true or false")),
    };
    // R10418000: before anything about the deck.
    if is_visitor(&profile) {
        if ranked || !open_to_visitors(&req.body) {
            return Err(visitor_refused(&profile));
        }
        assert_visitor_agreed(app, &profile).await?;
    }
    let choice = read_ticket_choice(app, &req.body, ranked)?;
    // R10807001: a queue pairs strangers, so it plays the one game, the whole mode.
    if matches!(
        choice,
        TicketChoice::Mode(ModeChoiceInput::Jlards { complexity: Some(_) })
    ) {
        return Err(bad_request(
            "the queue plays the whole of Jlore Jlards: a lower \"complexity\" is for a lobby or a challenge",
        ));
    }
    let seed = seed_override_of(app, &req.body)?;
    let seat = seat_override_of(app, &req.body)?;
    if !ranked && !casual_open(app) {
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "the unranked queue is not open",
        ));
    }
    let ticket = enqueue_ticket(app, &profile, &choice, seed, seat, &TicketTerms::person(ranked)).await?;
    // R640002: no count of open tickets, which would tell a lone queuer that a bot came.
    let answer = |status: TicketStatus, match_id: Option<String>, series_id: Option<String>| {
        json(
            200,
            json!({
                "ticketId": ticket.id,
                "status": status,
                "matchId": match_id,
                "seriesId": series_id,
                "mode": ticket.mode,
            }),
        )
    };
    let report = match sweep_for_join::<CardQueue>(app).await {
        JoinSweep::Ended(report) => report,
        // R9573000: `open` unread. A ticket claimed by now may name a game that is not live yet (R5351000); the
        // waiting client's poll finds it once it is.
        JoinSweep::Running => return Ok(answer(TicketStatus::Open, None, None)),
    };
    if let Some(own) = report
        .iter()
        .flat_map(|report| &report.failed)
        .find(|failure| failure.ticket_ids.iter().any(|id| id == &ticket.id))
    {
        return Err(own.error.clone());
    }

    let mut tx = app.db.begin(None).await?;
    let current = tx.tickets_get(&ticket.id).await?;
    let status = current
        .as_ref()
        .map(|current| current.status)
        .unwrap_or(ticket.status);
    let paired = status == TicketStatus::Matched;
    let series_id = if paired && ticket.mode == QueueMode::Bo3 {
        tx.series_active_for(&profile.id).await?.map(|series| series.id)
    } else {
        None
    };
    let match_id = if paired && ticket.mode != QueueMode::Bo3 {
        current.as_ref().and_then(|current| current.match_id.clone())
    } else {
        None
    };
    tx.commit().await?;
    Ok(answer(status, match_id, series_id))
}

/// `DELETE /api/queue` (active): leaving the queue, idempotent. R167: the sweeper (R108) can pair a
/// ticket before the request arrives; cancel never unmakes a pairing, it only closes an open ticket.
pub async fn dequeue(app: &Arc<App>, req: Req) -> ApiResult {
    dequeue_route(app, req).await
}

async fn dequeue_route(app: &App, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let Some(ticket) = tx.tickets_open_for_profile(&profile.id).await? else {
        tx.commit().await?;
        return Ok(json(200, json!({ "cancelled": false })));
    };
    // R9028000: the account's one ticket may be its token's, whose entry is under the token.
    let terms = tx.queue_terms_of(std::slice::from_ref(&ticket.id)).await?;
    let canceled = tx.tickets_cancel(&ticket.id, now_ms()).await?;
    tx.commit().await?;
    if !canceled {
        // R9565000: a pairing claimed the ticket after the read. Its start still reads the holds and the
        // player is in that match (R167), so nothing of the ticket's is dropped.
        return Ok(json(200, json!({ "cancelled": false })));
    }
    forget_e2e_holds(&ticket.id);
    app.queue_presence.forget(presence_key(&ticket, &terms));
    tracing::info!(event = "queue.cancelled", profileId = %profile.id, ticketId = %ticket.id);
    Ok(json(200, json!({ "cancelled": true, "ticketId": ticket.id })))
}

/// R640002: the expected wait in seconds of `waits_ms` (each a claimed ticket's wait): the
/// `QUEUE_WAIT_QUANTILE` of them, rounded up to the next whole `QUEUE_WAIT_STEP_SECONDS` (a wait on a
/// step goes to the next, so "under" holds). `None` below `QUEUE_WAIT_MIN_SAMPLES`.
pub fn expected_wait_seconds(waits_ms: &[i64]) -> Option<i64> {
    if waits_ms.len() < QUEUE_WAIT_MIN_SAMPLES {
        return None;
    }
    let mut sorted = waits_ms.to_vec();
    sorted.sort_unstable();
    let rank = ((QUEUE_WAIT_QUANTILE * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    let step_ms = QUEUE_WAIT_STEP_SECONDS * MS_PER_SECOND;
    Some((sorted[rank - 1].max(0) / step_ms + 1) * QUEUE_WAIT_STEP_SECONDS)
}

/// `GET /api/queue/population` (user, §9.5): the readout instead of an endless spinner. `AuthLevel::User`
/// because it holds aggregates naming nobody (§9.4's "no queue" is about joining); `None` would give an
/// anonymous caller a live-traffic feed. R640002: per mode (R257), the expected wait of tickets claimed in
/// the last `QUEUE_READOUT_WINDOW_SECONDS` (null when too few) and the games that ended in it, bot ones
/// included; no open-ticket count. R1996000: counted at most once per `QUEUE_READOUT_CACHE_TTL_SECONDS`.
pub async fn population(app: &Arc<App>, _req: Req) -> ApiResult {
    population_route(app).await
}

async fn population_route(app: &App) -> ApiResult {
    let now = now_ms();
    if let Some(body) = app.queue_readout.fresh(now) {
        return Ok(json(200, body));
    }
    let since = now - QUEUE_READOUT_WINDOW_SECONDS * MS_PER_SECOND;
    let mut tx = app.db.begin(None).await?;
    // R640002: both figures in one round trip; the bucketing below is untouched.
    let readout = tx.queue_readout_counts(since).await?;
    tx.commit().await?;
    let mut by_mode: PerMode<Vec<i64>> = PerMode::default();
    for wait in &readout.waits {
        by_mode[wait.mode].push(wait.waited_ms);
    }
    let expected = PerMode {
        bo1: expected_wait_seconds(&by_mode.bo1),
        bo3: expected_wait_seconds(&by_mode.bo3),
        random: expected_wait_seconds(&by_mode.random),
        jlards: expected_wait_seconds(&by_mode.jlards),
    };
    let body = json!({ "gamesLastHour": readout.games, "expectedWaitSeconds": expected });
    app.queue_readout.keep(now, body.clone());
    Ok(json(200, body))
}
