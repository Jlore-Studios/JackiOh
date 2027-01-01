//! Play again after a finished co-op match (SPEC §13.9, R2092000), modeled on 1v1 rematch (R672).
//! `POST /api/duos/matches/:matchId/again` records offers; `GET` checks status (CLAUDE.md rule 7). The new
//! match keeps `a1`/`a2`, `difficulty`, AI team rules/handicaps (§13.7) and catalog version (R767000);
//! saved decks replay, dealt decks re-deal with lean (R924000, R2031000). Only seats of finished matches
//! offer. Deleted accounts (R1497000) and other catalog versions (R1638000) are refused. Offers live in
//! memory and lapse after `REMATCH_OFFER_TTL_MS` (§13.9, R1398000). Players already in matches (R1065000,
//! R1523000) refuse creation. The rules are `jackioh_shared::host::again`'s (#3101); this file is the
//! request, the store reads, the start and the wake-up of waiting offers.

use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use indexmap::IndexMap;
use jackioh_engine::LeanPick;
use jackioh_engine::wire::DuosSeat;
use jackioh_shared::host::again::{AgainBook, AgainClaim, in_again_window};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use tokio::sync::futures::OwnedNotified;

use crate::actor::contracts::one_tx;
use crate::api::collection::caller_profile;
use crate::api::decks::{already_in_match, assert_free_to_play, lean_of, pair_refusal};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, json};
use crate::api::queue::new_uuid;
use crate::api::rematch::cards_changed;
use crate::app::{App, now_ms};
use crate::db::store::{FrozenDeck, Profile};
use crate::device_accounts::assert_visitor_agreed;
use crate::duos::actor::HUMAN_SEATS;
use crate::duos::registry::registry;
use crate::duos::rooms::{CoopStart, CoopStartOutcome, start_coop_match};
use crate::duos::store::{DuosChoice, DuosMatch};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgainOfferBody {
    pub match_id: Option<String>,
}

/// `GET /api/duos/matches/:matchId/again`: what each seat offered, teammate presence, and the created game.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgainStatusBody {
    pub you_offered: bool,
    pub teammate_offered: bool,
    pub teammate_here: bool,
    pub match_id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unavailable: bool,
}

/// R2092000's offers, by the finished match's id: rendezvous state for two sockets, not rows. One per `App`
/// (`App::duos_again_offers`), so parallel tests never share offers. This adds the wake-up of the create
/// in flight to the book.
#[derive(Default)]
pub struct DuosAgainOffers(Mutex<Offers>);

#[derive(Default)]
struct Offers {
    book: AgainBook,
    wakers: IndexMap<String, (u32, Arc<Notify>)>,
}

/// What an offer does next, decided under the offers' lock (`DuosAgainOffers::claim`).
enum Claim {
    Done(Option<String>),
    /// This offer makes the game, holding the claim while it does.
    Make {
        creating: Creating,
        leans: (Option<LeanPick>, Option<LeanPick>),
    },
    Wait(Pin<Box<OwnedNotified>>),
}

/// Holds the right to make the game both seats offered. Dropping it (publish, refusal, cancel) frees the
/// claim and wakes waiters. It holds the offers behind `Arc`, not a borrow, so the create that publishes it
/// runs on its own task (`app::spawn_start`, [[R6244000]]), as 1v1 rematch's claim does (R5296000).
struct Creating {
    offers: Arc<DuosAgainOffers>,
    finished: String,
    number: u32,
}

impl Drop for Creating {
    fn drop(&mut self) {
        let mut offers = self.offers.lock();
        offers.book.release(&self.finished, self.number);
        let mine = match offers.wakers.get(&self.finished) {
            Some((number, _)) if *number == self.number => offers.wakers.shift_remove(&self.finished),
            _ => None,
        };
        drop(offers);
        if let Some((_, notify)) = mine {
            notify.notify_waiters();
        }
    }
}

impl Creating {
    fn made(self, id: &str, now: i64) {
        self.offers.lock().book.made(&self.finished, self.number, id, now);
    }
}

impl DuosAgainOffers {
    fn lock(&self) -> MutexGuard<'_, Offers> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Records `seat`'s offer and decides the next action; check and claim run under one lock.
    /// Takes `Arc` so the returned claim owns the offers and moves onto the create's task.
    fn claim(self: &Arc<Self>, finished: &str, seat: DuosSeat, lean: Option<LeanPick>, now: i64) -> Claim {
        let mut offers = self.lock();
        match offers.book.claim(finished, seat, lean, now) {
            AgainClaim::Done { answered } => Claim::Done(answered),
            AgainClaim::Make { creating, leans } => {
                offers
                    .wakers
                    .insert(finished.to_string(), (creating, Arc::new(Notify::new())));
                Claim::Make {
                    creating: Creating {
                        offers: Arc::clone(self),
                        finished: finished.to_string(),
                        number: creating,
                    },
                    leans,
                }
            }
            AgainClaim::Wait { creating } => {
                let inflight = offers
                    .wakers
                    .get(finished)
                    .filter(|(number, _)| *number == creating)
                    .map(|(_, notify)| Arc::clone(notify));
                let Some(inflight) = inflight else {
                    return Claim::Done(None);
                };
                // Registered under the lock, which `Creating::drop` takes before waking anyone, so a create
                // that ends in between cannot be missed.
                let mut wait = Box::pin(inflight.notified_owned());
                wait.as_mut().enable();
                Claim::Wait(wait)
            }
        }
    }
}

fn offers(app: &App) -> MutexGuard<'_, Offers> {
    app.duos_again_offers.lock()
}

/// Drops offer entries older than `REMATCH_OFFER_TTL_MS` with no active actor in the registry. The caller read
/// `now` before this takes the lock, so the clock is read again under it: no recorded offer is newer than that.
pub fn sweep_duos_again_offers(app: &Arc<App>, now: i64) -> usize {
    let mut offers = offers(app);
    let now = now.max(now_ms());
    offers.book.sweep(now, |match_id| registry(app).has(match_id))
}

// Small private copies (fullsend rule 5): the error shapes
fn no_such_match() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "no such co-op match")
}

fn not_finished() -> ApiError {
    ApiError::new(ApiErrorCode::Conflict, "this co-op match hasn't finished")
}

fn not_open() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "that co-op lobby isn't open")
}

/// The match a `:matchId` route names and the caller's seat in it, or the 404 anyone else gets (§13.9).
async fn callers_match(app: &App, req: &Req, profile: &Profile) -> Result<(DuosMatch, DuosSeat), ApiError> {
    let match_id = req.params.get("matchId").map(String::as_str).unwrap_or("");
    let found = one_tx!(app.db, |t| t.duos_matches_get(match_id).await?)?;
    let Some(match_row) = found else {
        return Err(no_such_match());
    };
    let Some(seat) = match_row.seat_of(&profile.id) else {
        return Err(no_such_match());
    };
    Ok((match_row, seat))
}

/// Records the offer and makes the new match once both offer; a failed create releases the claim.
async fn offer_as(
    app: &Arc<App>,
    match_row: &DuosMatch,
    seat: DuosSeat,
    lean: Option<LeanPick>,
) -> Result<Option<String>, ApiError> {
    loop {
        match app.duos_again_offers.claim(&match_row.id, seat, lean, now_ms()) {
            Claim::Done(created) => return Ok(created),
            Claim::Wait(wait) => wait.await,
            Claim::Make { creating, leans } => {
                let id = new_uuid();
                // [[R6244000]]: the create and its publish outlive this request on their own task, so a
                // cut-off create still ends with the new game made, or undone with its claim given back.
                // A refusal returns here, and the dropped claim lets the seats re-offer.
                crate::app::spawn_start(
                    app,
                    make_game(Arc::clone(app), match_row.clone(), leans, id.clone(), creating),
                )
                .await
                .map_err(|error| ApiError::internal(format!("the play again create stopped: {error}")))??;
                return Ok(Some(id));
            }
        }
    }
}

/// [[R6244000]]: the Play again create `claim` holds, on its own task (`app::spawn_start`), so a cut-off
/// request still ends made, or undone with its claim given back. The id is published once the match starts,
/// as 1v1 rematch's `make_game` publishes its (R5296000).
async fn make_game(
    app: Arc<App>,
    finished: DuosMatch,
    leans: (Option<LeanPick>, Option<LeanPick>),
    new_id: String,
    claim: Creating,
) -> Result<(), ApiError> {
    create_again(&app, &finished, leans, &new_id).await?;
    claim.made(&new_id, now_ms());
    Ok(())
}

async fn create_again(
    app: &Arc<App>,
    finished: &DuosMatch,
    leans: (Option<LeanPick>, Option<LeanPick>),
    match_id: &str,
) -> Result<(), ApiError> {
    // R1523000, R1065000: refuse without details if either player is already in a match.
    assert_free_to_play(app, &finished.a1)
        .await
        .map_err(|_| already_in_match())?;
    assert_free_to_play(app, &finished.a2)
        .await
        .map_err(|_| already_in_match())?;

    // §13.9: to a pair with a block either way the game is over, as a room answers an unknown code.
    let blocked = one_tx!(app.db, Some(&finished.a1), |t| t
        .blocks_between(&finished.a1, &finished.a2)
        .await?)?;
    if blocked {
        return Err(not_open());
    }

    // Dealt seats re-deal with latest lean (R924000, R2031000); saved decks replay the frozen deck.
    let choice_of = |seat: DuosSeat, lean: Option<LeanPick>, cards: &[String]| {
        if finished.options.dealt.contains(&seat) {
            DuosChoice::Random { lean }
        } else {
            DuosChoice::Deck {
                deck: FrozenDeck {
                    name: String::new(),
                    cards: cards.to_vec(),
                    portrait: None,
                    slots: None,
                },
                catalog_version: finished.options.catalog_version.clone(),
            }
        }
    };
    let host_choice = choice_of(DuosSeat::A1, leans.0, &finished.options.decks.a1);
    let guest_choice = choice_of(DuosSeat::A2, leans.1, &finished.options.decks.a2);

    // Starts through seat ledger (R1523000), writing match row and starting actor.
    let outcome = start_coop_match(
        app,
        CoopStart {
            match_id: match_id.to_string(),
            a1: &finished.a1,
            a2: &finished.a2,
            host_choice: &host_choice,
            guest_choice: &guest_choice,
            difficulty: finished.difficulty,
            seed: None,
            claim_room: None,
            team_b: None,
        },
        |taken| pair_refusal(&taken),
    )
    .await?;
    match outcome {
        CoopStartOutcome::Started => Ok(()),
        // No room is ever claimed, so neither answer can come back; an internal error says so loudly.
        CoopStartOutcome::Blocked | CoopStartOutcome::Unavailable => {
            Err(ApiError::internal("a play again start claimed a room"))
        }
    }
}

// ---- Routes ----

/// `POST /api/duos/matches/:matchId/again`: offer to play again (§9.4, §13.9).
pub async fn offer_again(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    // R924000: absent is no lean, so a client from before the picker makes a plain offer.
    let lean = lean_of(&req.body)?;
    let (match_row, seat) = callers_match(app, &req, &profile).await?;
    if match_row.ended_at.is_none() {
        return Err(not_finished());
    }
    // R10637002: as before any game of a visitor's.
    assert_visitor_agreed(app, &profile).await?;
    // R3731003: a 2v2 is made in a lobby, where four people pick again; nothing is offered or made.
    if !match_row.team_b().is_ai() {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "a 2v2 game cannot be played again",
        ));
    }
    // R1497000: a seat emptied by a deleted account cannot be played again.
    if match_row.a1.is_empty() || match_row.a2.is_empty() {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "that co-op game can't be played again",
        ));
    }
    // R1638000: a match on another catalog version offers no Play again, as the co-op room's join refuses a
    // stale catalog (§13.9): a new game would deal today's cards under the old rules. `409
    // update_required`, before the offer is recorded.
    if match_row.options.catalog_version != app.catalog.version {
        return Err(cards_changed(app, &match_row.options.catalog_version));
    }
    let Some(ended_at) = match_row.ended_at else {
        return Err(not_finished());
    };
    let now = now_ms();
    if !in_again_window(ended_at, now) {
        // R1398000: an offer lapses silently past the reopen window; the match id is kept if created.
        let answered = offers(app).book.lapse(&match_row.id);
        let created = AgainOfferBody { match_id: answered };
        return Ok(json(
            200,
            serde_json::to_value(created).map_err(|error| ApiError::internal(error.to_string()))?,
        ));
    }
    let match_id = offer_as(app, &match_row, seat, lean).await?;
    let created = AgainOfferBody { match_id };
    Ok(json(
        200,
        serde_json::to_value(created).map_err(|error| ApiError::internal(error.to_string()))?,
    ))
}

pub async fn again_status(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let (match_row, seat) = callers_match(app, &req, &profile).await?;
    if match_row.ended_at.is_none() {
        return Err(not_finished());
    }
    // R3731003: a 2v2 offers no Play again, which the result panel reads.
    if !match_row.team_b().is_ai() {
        let status = AgainStatusBody {
            you_offered: false,
            teammate_offered: false,
            teammate_here: false,
            match_id: None,
            unavailable: true,
        };
        return Ok(json(
            200,
            serde_json::to_value(status).map_err(|error| ApiError::internal(error.to_string()))?,
        ));
    }

    // R1497000: a seat emptied by a deleted account cannot be played again, as the offer is refused.
    if match_row.a1.is_empty() || match_row.a2.is_empty() {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "that co-op game can't be played again",
        ));
    }
    // R1638000: a match played on a catalog version other than the server's offers no Play again, as
    // the offer is refused before anything is recorded.
    if match_row.options.catalog_version != app.catalog.version {
        return Err(cards_changed(app, &match_row.options.catalog_version));
    }

    let seen = offers(app).book.seen(&match_row.id, seat, now_ms());
    // Never rebuilt: presence is who is here now.
    let teammate_here = registry(app)
        .get(&match_row.id)
        .map(|actor| {
            let presence = actor.presence();
            HUMAN_SEATS
                .iter()
                .position(|&held| held == seat.teammate())
                .is_some_and(|index| presence[index])
        })
        .unwrap_or(false);
    let status = AgainStatusBody {
        you_offered: seen.you_offered,
        teammate_offered: seen.teammate_offered,
        teammate_here,
        match_id: seen.match_id,
        unavailable: false,
    };
    Ok(json(
        200,
        serde_json::to_value(status).map_err(|error| ApiError::internal(error.to_string()))?,
    ))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FINISHED: &str = "finished-match";

    /// `a2`'s offer completes the pair and claims the create; `a1`'s re-offer meanwhile waits on it.
    fn claimed(offers: &Arc<DuosAgainOffers>) -> (Creating, Pin<Box<OwnedNotified>>) {
        assert!(matches!(
            offers.claim(FINISHED, DuosSeat::A1, None, 0),
            Claim::Done(None)
        ));
        let Claim::Make { creating, .. } = offers.claim(FINISHED, DuosSeat::A2, None, 0) else {
            panic!("the offer that completes the pair makes the game");
        };
        let Claim::Wait(wait) = offers.claim(FINISHED, DuosSeat::A1, None, 0) else {
            panic!("an offer landing mid-create waits on it");
        };
        (creating, wait)
    }

    #[tokio::test(start_paused = true)]
    async fn a_create_whose_request_is_dropped_lets_its_claim_go_and_wakes_its_waiters() {
        let offers = Arc::new(DuosAgainOffers::default());
        let (creating, wait) = claimed(&offers);
        // The request making the game is dropped mid-create (client hung up): so is its claim.
        drop(creating);
        tokio::time::timeout(Duration::from_secs(1), wait)
            .await
            .expect("the waiting offer wakes");
        assert!(matches!(
            offers.claim(FINISHED, DuosSeat::A1, None, 0),
            Claim::Make { .. }
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn a_waiting_offer_reads_the_game_the_create_made() {
        let offers = Arc::new(DuosAgainOffers::default());
        let (creating, wait) = claimed(&offers);
        creating.made("new-match", 0);
        tokio::time::timeout(Duration::from_secs(1), wait)
            .await
            .expect("the waiting offer wakes");
        assert!(matches!(
            offers.claim(FINISHED, DuosSeat::A1, None, 0),
            Claim::Done(Some(id)) if id == "new-match"
        ));
    }
}
