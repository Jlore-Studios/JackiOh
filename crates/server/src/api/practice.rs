//! Practice earning (SPEC §14.8, §9.9): a practice game pays half rates once the server has checked it,
//! on a seed the server issued. Each function's doc says its rule:
//!
//! - **Issue**: refuses an unplayable deck ([[R4317000]]); keeps the seed, setup and last board
//!   ([[R1303003]]); prunes lapsed seeds ([[R1303001]], [[R4317001]]); caps open seeds under the economy
//!   lock ([[R1483000]], [[R3500001]]).
//! - **Release** ([[R2379000]]). **Claim**: burns the seed first ([[R1303001]]), checks off the runtime
//!   ([[R2560000]]), pays and moves quests ([[R1304001]]) in a task, retried ([[R1688000]]).
//! - **Answer again** ([[R9566000]]): a claim sent again answers what its first send did.
//! - **Settle once** ([[R2422000]], [[R3500001]]), and **count** each outcome in its day's `ClaimBucket`.
//!
//! Issue and claim answer only while the economy is on ([[R1302006]], [[R1303000]]).

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use jackioh_engine::{Action, Difficulty, LastBoardEntry, PlayerId};
use jackioh_shared::economy::fleet::FleetPlay;

use crate::actor::engine::{self, Pinned};
use crate::api::collection::caller_profile;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, json as json_response, lock, log_info, log_warn,
};
use crate::app::{App, now_ms};
use crate::config::{
    MS_PER_SECOND, PRACTICE_PAY_ATTEMPTS, PRACTICE_PAY_BACKOFF_MS, PRACTICE_SEED_TTL_SECONDS,
    PRACTICE_SEEDS_OPEN_MAX, PRACTICE_SETTLE_GRACE_SECONDS,
};
use crate::db::store::{LastBoardKind, StoreResult, Tx};
use crate::economy::practice::{ClaimBucket, ClaimRefusal, ClaimedResult, Verified, deal_refusal, verify};
use crate::economy::quests::tally_seat;
use crate::economy::rewards::{GameEconomy, GameMode, GameSummary, pay_game_rewards};
use crate::economy::store::{PracticeClaim, PracticeDeck, PracticeOutcome, PracticeSeed, PracticeSetup};

/// An issue's status: the seed is a new resource.
const CREATED: u16 = 201;

const SEED_TTL_MS: i64 = PRACTICE_SEED_TTL_SECONDS * MS_PER_SECOND;

const SETTLE_GRACE_MS: i64 = PRACTICE_SETTLE_GRACE_SECONDS * MS_PER_SECOND;

/// An issue's body.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedRequest {
    difficulty: Difficulty,
    human_seat: PlayerId,
    deck: PracticeDeck,
    catalog: String,
}

#[derive(Deserialize)]
struct ClaimRequest {
    seed: String,
    result: ClaimedResult,
    log: Vec<Action>,
}

/// A body read as `T`: a field missing or of the wrong shape is a 400 naming it.
fn body_of<T: for<'de> Deserialize<'de>>(body: &Value, what: &str) -> Result<T, ApiError> {
    serde_json::from_value(body.clone()).map_err(|error| bad_request(format!("that is not {what}: {error}")))
}

/// What a refused claim answers, and its seed keeps once its check refused it ([[R9566000]]).
fn refusal_answer(reason: ClaimRefusal) -> Value {
    json!({ "paid": false, "reason": reason })
}

fn refused(reason: ClaimRefusal) -> ApiResult {
    Ok(json_response(200, refusal_answer(reason)))
}

/// One line per refusal, for looking a claim up: its seed and reason, no account.
fn log_refused(seed: &str, reason: ClaimRefusal) {
    log_info(
        "practice.claim.refused",
        json!({ "seed": seed, "reason": reason }),
    );
}

/// A refusal before the burn, counted in `tx` (which wrote nothing else) and committed, then logged
/// and answered. A failed count is only logged: the answer stands.
async fn refuse_unburned(tx: StoreResult<Tx<'_>>, seed: &str, reason: ClaimRefusal) -> ApiResult {
    let counted: StoreResult<()> = async move {
        let mut tx = tx?;
        tx.economy_practice_claim_count(ClaimBucket::Refused(reason), now_ms())
            .await?;
        tx.commit().await
    }
    .await;
    if let Err(error) = counted {
        log_warn(
            "practice.claim.countFailed",
            json!({ "seed": seed, "reason": reason, "message": error.to_string() }),
        );
    }
    log_refused(seed, reason);
    refused(reason)
}

/// `POST /api/practice/seeds` with `{ difficulty, humanSeat, deck, catalog }` (`AuthLevel::Active`).
/// 201 `{ seed, lastBoard, expiresAt }`; a 409 while the economy is off, for a catalog version this
/// build cannot fold (R767000), or at `PRACTICE_SEEDS_OPEN_MAX` open seeds (R1483000, R3500001); a 400
/// for a deck its claim's deal would refuse, before anything is written (R4317000). It runs in the
/// account's economy turn; past the requests waiting theirs it is 429 `rate_limited` (R2378000).
pub async fn post_seed(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let request: SeedRequest = body_of(&req.body, "a practice game's setup")?;
    if !app.economy_live {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "Practice games earn nothing yet.",
        ));
    }
    // R10376000: only where the mode is open, which until its switch (#10375) is end-to-end mode alone.
    if request.deck == PracticeDeck::Jlards && !app.env.e2e {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "Jlore Jlards is closed right now.",
        ));
    }
    let Ok(pinned) = Pinned::of(&request.catalog) else {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "This game's cards are from a version the server can't check; reload the page.",
        ));
    };
    // R2378000: the account's turn first, so a burst waits here holding no database connection, not
    // on the economy lock below.
    let _turn = app.spends.claim(&profile.id).await?;
    let now = now_ms();
    let seed = crate::api::queue::new_seed();
    // R4317000: dealt before a connection, the lock or a count, so an unplayable deck holds no place.
    let mut setup = PracticeSetup {
        difficulty: request.difficulty,
        human_seat: request.human_seat,
        deck: request.deck,
        last_board: Vec::new(),
        catalog_version: request.catalog,
    };
    refuse_undealable(app, pinned, &seed, &setup).await?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // R1483000: the account's lock before the count, so two requests at once see each other's seed.
    tx.economy_lock_account(&profile.id).await?;
    tx.economy_practice_seeds_prune(&profile.id, now - SEED_TTL_MS)
        .await?;
    if tx
        .economy_practice_seeds_open(&profile.id, now - SEED_TTL_MS)
        .await?
        >= PRACTICE_SEEDS_OPEN_MAX
    {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "Claim one of your open practice games before starting another.",
        ));
    }
    // R10376000: Jlore Jlards brings none.
    let last_board = if setup.deck == PracticeDeck::Jlards {
        Vec::new()
    } else {
        tx.last_boards_get(&profile.id, LastBoardKind::Practice)
            .await?
            .unwrap_or_default()
    };
    setup.last_board = last_board.clone();
    tx.economy_practice_seed_insert(&PracticeSeed {
        seed: seed.clone(),
        profile_id: profile.id.clone(),
        setup,
        issued_at: now,
        claimed_at: None,
        claim: None,
        settled: None,
    })
    .await?;
    tx.commit().await?;
    Ok(json_response(
        CREATED,
        json!({ "seed": seed, "lastBoard": last_board, "expiresAt": now + SEED_TTL_MS }),
    ))
}

/// R4317000: `Ok` when the game `setup` asks for can be dealt on `seed`, else a 400 naming the engine's
/// reason. Off the runtime, as the claim's check is. A panic (a setup the engine cannot create) is
/// logged `practice.seed.panicked` and refused too, as the claim refuses it `does_not_fold`.
async fn refuse_undealable(
    app: &Arc<App>,
    pinned: Pinned,
    seed: &str,
    setup: &PracticeSetup,
) -> Result<(), ApiError> {
    let (seed, setup) = (seed.to_string(), setup.clone());
    let refusal = engine::off_runtime(app.engine_thread, move || deal_refusal(pinned, &seed, &setup))
        .await
        .unwrap_or_else(|panic| {
            log_warn("practice.seed.panicked", json!({ "panic": panic }));
            Some("the engine could not create that game".to_string())
        });
    match refusal {
        Some(reason) => Err(bad_request(format!("That deck cannot be played: {reason}"))),
        None => Ok(()),
    }
}

/// `DELETE /api/practice/seeds/:seed` (`AuthLevel::Active`, [[R2379000]]): the caller's unclaimed seed
/// deleted under the account's economy lock (R1483000's count takes it too), freeing its place. 200
/// `{ released: true }`; a 404, changing nothing, for a seed that is not the caller's, was claimed or
/// was never issued. In the account's economy turn, as `post_seed` (R2378000).
pub async fn delete_seed(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let seed = req.params.get("seed").cloned().unwrap_or_default();
    // The turn first, as in `post_seed`.
    let _turn = app.spends.claim(&profile.id).await?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    tx.economy_lock_account(&profile.id).await?;
    if !tx.economy_practice_seed_release(&profile.id, &seed).await? {
        return Err(ApiError::new(
            ApiErrorCode::NotFound,
            "There is no such open practice game.",
        ));
    }
    tx.commit().await?;
    Ok(json_response(200, json!({ "released": true })))
}

/// `POST /api/practice/claims` with `{ seed, result, log }` (`AuthLevel::Active`). 200
/// `{ paid: true, jlore, xp, jloreCapped, tracks, quests }` for a pass: the game's own pay, its Jlore
/// short of the game's rate when the day's cap held some back (R1483000), each track it moved and
/// quest it completed (`economy::rewards::GameEconomy`); 200 `{ paid: false, reason }` for every
/// refusal; a seed claimed before answers as its claim settled ([`answer_claimed`], R9566000); a 500 when every try at the pay fails, the seed burned all the same (R1688000) and its
/// claim kept for the sweep, or the claim sent again, to pay.
pub async fn post_claim(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let claim: ClaimRequest = body_of(&req.body, "a practice game's claim")?;
    if !app.economy_live {
        return refuse_unburned(app.db.begin(None).await, &claim.seed, ClaimRefusal::EconomyOff).await;
    }

    // The seed, burned before the check, so a claim pays once whatever happens after; the claim kept
    // with it until it settles, so one whose server goes away is settled later (R2422000).
    let now = now_ms();
    let claimed = PracticeClaim {
        result: claim.result,
        log: claim.log,
    };
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let Some(held) = tx.economy_practice_seed_get(&profile.id, &claim.seed).await? else {
        return refuse_unburned(Ok(tx), &claim.seed, ClaimRefusal::UnknownSeed).await;
    };
    if held.claimed_at.is_some() {
        drop(tx);
        return answer_claimed(app, &profile.id, &claim.seed, true).await;
    }
    if now - held.issued_at > SEED_TTL_MS {
        return refuse_unburned(Ok(tx), &claim.seed, ClaimRefusal::Expired).await;
    }
    if !tx
        .economy_practice_seed_claim(&profile.id, &claim.seed, now, &claimed)
        .await?
    {
        drop(tx);
        return answer_claimed(app, &profile.id, &claim.seed, true).await;
    }
    tx.commit().await?;

    // [[R3500001]]: counted settling before the sweep can see the claim. The seed was unclaimed a
    // moment ago, so a settle that holds it is a resend's or the sweep's, which settles it.
    let Some(settling) = Settling::enter(app, &held.seed) else {
        return answer_claimed(app, &profile.id, &claim.seed, false).await;
    };
    match settled_answer(app, settling, held, claimed, now, true).await? {
        Some(answer) => Ok(json_response(200, answer)),
        // The settle that marked the seed first counted the claim.
        None => answer_claimed(app, &profile.id, &claim.seed, false).await,
    }
}

/// What a paid claim answers, and its seed keeps ([[R9566000]]).
fn paid_answer(paid: &GameEconomy) -> Value {
    json!({
        "paid": true,
        "jlore": paid.jlore,
        "xp": paid.xp,
        "jloreCapped": paid.jlore_capped,
        "tracks": paid.tracks,
        "quests": paid.quests,
    })
}

/// [`spawn_settle`] waited for, as the claim's answer; `None` when another settle marked the seed first.
/// Its task outlives a caller that stops waiting (a timeout, a closed tab).
async fn settled_answer(
    app: &Arc<App>,
    settling: Settling,
    held: PracticeSeed,
    claim: PracticeClaim,
    at: i64,
    live: bool,
) -> Result<Option<Value>, ApiError> {
    let settled = spawn_settle(app, settling, held, claim, at, live)
        .await
        .map_err(|error| ApiError::internal(format!("the practice claim's check failed: {error}")))??;
    Ok(match settled {
        Settlement::Paid(paid) => Some(paid_answer(&paid)),
        Settlement::Refused(reason) => Some(refusal_answer(reason)),
        Settlement::Already => None,
    })
}

/// [[R9566000]]: the answer to a claim of a seed claimed before: the one its settle kept. An unsettled
/// claim is waited for while this process settles it, and otherwise settled now from the claim kept with
/// the seed, never the one resent, as the sweep would settle it. A seed settled with no answer kept, or
/// claimed before its claim was kept, is `already_claimed`, `counted` or only logged. No transaction is
/// open through a wait or a settle.
async fn answer_claimed(app: &Arc<App>, profile_id: &str, seed: &str, mut counted: bool) -> ApiResult {
    loop {
        let mut tx = app.db.begin(Some(profile_id)).await?;
        let Some(mut held) = tx.economy_practice_seed_get(profile_id, seed).await? else {
            return refuse_unburned(Ok(tx), seed, ClaimRefusal::UnknownSeed).await;
        };
        if let Some(answer) = held.settled.take().and_then(|settled| settled.answer) {
            log_info("practice.claim.replayed", json!({ "seed": seed }));
            return Ok(json_response(200, answer));
        }
        // The settle clears the claim it settled.
        let Some(kept) = held.claim.take() else {
            if counted {
                return refuse_unburned(Ok(tx), seed, ClaimRefusal::AlreadyClaimed).await;
            }
            log_refused(seed, ClaimRefusal::AlreadyClaimed);
            return refused(ClaimRefusal::AlreadyClaimed);
        };
        tx.commit().await?;
        let Some(settling) = Settling::enter(app, seed) else {
            settle_ended(app, seed).await;
            continue;
        };
        if let Some(answer) = settled_answer(app, settling, held, kept, now_ms(), false).await? {
            return Ok(json_response(200, answer));
        }
        counted = false;
    }
}

/// Resolves once no settle of `seed` runs in this process ([`Settling`]).
async fn settle_ended(app: &App, seed: &str) {
    let mut running = app.practice_settles.subscribe();
    let _ = running
        .wait_for(|_| !lock(&app.practice_settling).contains(seed))
        .await;
}

/// [[R2422000]]: one settle running, counted on `App::practice_settles` from before its task is
/// spawned until the task ends, so the shutdown drain waits for it ([`all_settled`]). [[R3500001]]:
/// its seed is in `App::practice_settling` for as long, so the sweep skips it.
struct Settling(Arc<App>, String);

impl Settling {
    /// `None`, counting nothing, when a settle of `seed` runs already in this process.
    fn enter(app: &Arc<App>, seed: &str) -> Option<Settling> {
        if !lock(&app.practice_settling).insert(seed.to_string()) {
            return None;
        }
        app.practice_settles.send_modify(|running| *running += 1);
        Some(Settling(Arc::clone(app), seed.to_string()))
    }
}

impl Drop for Settling {
    fn drop(&mut self) {
        lock(&self.0.practice_settling).remove(&self.1);
        self.0
            .practice_settles
            .send_modify(|running| *running = running.saturating_sub(1));
    }
}

/// [[R2422000]]: resolves once no settle is running, the live claims' whose callers have gone
/// included. The shutdown drain awaits it before it closes the store (`app::serve_until`).
pub async fn all_settled(app: &App) {
    let mut running = app.practice_settles.subscribe();
    let _ = running.wait_for(|running| *running == 0).await;
}

/// How a settle of a claim ended.
enum Settlement {
    /// It passed and was paid: the game's own pay.
    Paid(GameEconomy),
    /// Its check refused it, and its seed is marked so.
    Refused(ClaimRefusal),
    /// It passed, but another settle of the claim marked the seed first, so it paid nothing.
    Already,
}

/// [`settle`] as its own task, counted ([`Settling`]) from before it is spawned.
fn spawn_settle(
    app: &Arc<App>,
    settling: Settling,
    held: PracticeSeed,
    claim: PracticeClaim,
    at: i64,
    live: bool,
) -> JoinHandle<Result<Settlement, ApiError>> {
    let app = Arc::clone(app);
    tokio::spawn(async move {
        let _settling = settling;
        settle(&app, held, claim, at, live).await
    })
}

/// A burned seed's claim checked, then marked refused, or paid at `at` and, for a `live` claim, its
/// board kept ([[R1303003]]). A swept claim keeps no board: the account may have played a newer game
/// since, whose board it would replace ([[R2422000]]).
async fn settle(
    app: &Arc<App>,
    held: PracticeSeed,
    claim: PracticeClaim,
    at: i64,
    live: bool,
) -> Result<Settlement, ApiError> {
    let (seed, profile_id) = (held.seed.clone(), held.profile_id.clone());
    // R10376000: a game of Jlore Jlards leaves the account's last board as it was.
    let leaves_board = held.setup.deck != PracticeDeck::Jlards;
    let verified = match check(app, held, claim.result, claim.log).await? {
        Ok(verified) => verified,
        Err(reason) => {
            log_refused(&seed, reason);
            mark_refused(app, &profile_id, &seed, reason).await;
            return Ok(Settlement::Refused(reason));
        }
    };

    let summary = GameSummary {
        mode: GameMode::Practice,
        profile_id,
        player: verified.player,
        won: verified.won,
        actions: verified.actions,
        match_id: format!("practice:{seed}"),
        at,
        bot: false,
        tally: tally_seat(verified.seat.as_ref(), verified.attacks, &app.catalog.defs),
        // R3013000: a game against the AI counts no proficiency.
        proficiency: Vec::new(),
        // R3335001: nor any Fleet XP: the browser ran it.
        fleet: FleetPlay::default(),
    };
    let board = (live && leaves_board).then_some(verified.last_board.as_slice());
    Ok(match pay_with_retries(app, &seed, &summary, board).await? {
        Some(paid) => Settlement::Paid(paid),
        None => Settlement::Already,
    })
}

/// [[R2422000]]: a refused claim's seed marked `refused` in its own transaction, and counted under
/// `reason` only when this marked it. A failure is only logged: the claim stays for the sweep.
async fn mark_refused(app: &App, profile_id: &str, seed: &str, reason: ClaimRefusal) {
    let marked: StoreResult<()> = async {
        let mut tx = app.db.begin(Some(profile_id)).await?;
        let at = now_ms();
        if tx
            .economy_practice_seed_settle(profile_id, seed, PracticeOutcome::Refused, at)
            .await?
        {
            tx.economy_practice_seed_answer(profile_id, seed, &refusal_answer(reason))
                .await?;
            tx.economy_practice_claim_count(ClaimBucket::Refused(reason), at)
                .await?;
        }
        tx.commit().await
    }
    .await;
    if let Err(error) = marked {
        log_warn(
            "practice.claim.markFailed",
            json!({ "seed": seed, "message": error.to_string() }),
        );
    }
}

/// One try at a passed claim's pay ([[R1688000]]): the seed marked `paid` ([[R2422000]]), its rewards
/// and, given `board`, its board, in one transaction, which a failure rolls back whole, the mark with
/// it, so the next try pays once. `None`, paying nothing, when another settle paid or refused it first.
async fn pay(
    app: &Arc<App>,
    seed: &str,
    summary: &GameSummary,
    board: Option<&[LastBoardEntry]>,
) -> StoreResult<Option<GameEconomy>> {
    let mut tx = app.db.begin(Some(&summary.profile_id)).await?;
    let at = now_ms();
    // R2422000: the mark first, and only where there is none, so a pay lands once whoever runs it.
    if !tx
        .economy_practice_seed_settle(&summary.profile_id, seed, PracticeOutcome::Paid, at)
        .await?
    {
        tx.commit().await?;
        return Ok(None);
    }
    let paid = pay_game_rewards(&mut tx, summary).await?;
    if let Some(board) = board {
        tx.last_boards_put(&summary.profile_id, LastBoardKind::Practice, board, summary.at)
            .await?;
    }
    // R9566000: with the pay it answers for, so a resend is told what was paid.
    tx.economy_practice_seed_answer(&summary.profile_id, seed, &paid_answer(&paid))
        .await?;
    // The count last, so the day's row, which every claim shares, is taken after the account's lock
    // and held only until the commit.
    tx.economy_practice_claim_count(ClaimBucket::Paid, at).await?;
    tx.commit().await?;
    Ok(Some(paid))
}

/// [[R1688000]]: [`pay`], tried up to `PRACTICE_PAY_ATTEMPTS` times, the first wait
/// `PRACTICE_PAY_BACKOFF_MS` and each next twice the last, as the match actor tries a result
/// ([[R1437]]). Answers the last try's error when none lands; the seed stays burned, its claim kept
/// for the sweep ([[R2422000]]).
async fn pay_with_retries(
    app: &Arc<App>,
    seed: &str,
    summary: &GameSummary,
    board: Option<&[LastBoardEntry]>,
) -> StoreResult<Option<GameEconomy>> {
    let mut wait_ms = PRACTICE_PAY_BACKOFF_MS;
    let mut attempt = 1;
    loop {
        let error = match pay(app, seed, summary, board).await {
            Ok(paid) => return Ok(paid),
            Err(error) => error,
        };
        log_warn(
            "practice.claim.payFailed",
            json!({ "matchId": summary.match_id, "attempt": attempt, "message": error.to_string() }),
        );
        if attempt >= PRACTICE_PAY_ATTEMPTS {
            return Err(error);
        }
        tokio::time::sleep(Duration::from_millis(u64::try_from(wait_ms).unwrap_or(0))).await;
        wait_ms *= 2;
        attempt += 1;
    }
}

/// What one sweep of the unsettled claims settled ([[R2422000]]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub paid: usize,
    pub refused: usize,
}

/// [[R2422000]]: settles every claim unsettled `PRACTICE_SETTLE_GRACE_SECONDS` after its burn, oldest
/// first, each as a counted task: checked again, then paid with no board or marked refused. One a
/// settle of this process still runs is skipped ([[R3500001]]): waiting for a verification permit is
/// not lapsing. Nothing while the economy is off ([[R1302006]]); a failed or skipped settle waits for
/// the next sweep. Run by the retention loop (`api::retention::run_purge`).
pub async fn sweep_unsettled(app: &Arc<App>) -> StoreResult<Swept> {
    let mut swept = Swept::default();
    if !app.economy_live {
        return Ok(swept);
    }
    let mut tx = app.db.begin(None).await?;
    let unsettled = tx
        .economy_practice_seeds_unsettled(now_ms() - SETTLE_GRACE_MS)
        .await?;
    tx.commit().await?;
    for mut held in unsettled {
        let Some(claim) = held.claim.take() else {
            continue;
        };
        let seed = held.seed.clone();
        let Some(settling) = Settling::enter(app, &seed) else {
            continue;
        };
        let message = match spawn_settle(app, settling, held, claim, now_ms(), false).await {
            Ok(Ok(Settlement::Paid(_))) => {
                swept.paid += 1;
                continue;
            }
            Ok(Ok(Settlement::Refused(_))) => {
                swept.refused += 1;
                continue;
            }
            Ok(Ok(Settlement::Already)) => continue,
            Ok(Err(error)) => error.to_string(),
            Err(error) => error.to_string(),
        };
        log_warn(
            "practice.sweep.settleFailed",
            json!({ "seed": seed, "message": message }),
        );
    }
    Ok(swept)
}

/// [[R4317001]]: deletes every account's seeds issued over `PRACTICE_SEED_TTL_SECONDS` ago that are
/// unclaimed or settled, not only those of an account asking for another seed ([[R1303001]]); an
/// unsettled claim stays for `sweep_unsettled` ([[R2422000]]). Answers how many. Run by the retention
/// loop every pass, the economy on or off: deleting a lapsed row pays nothing.
pub async fn purge_lapsed(app: &App) -> StoreResult<u64> {
    let mut tx = app.db.begin(None).await?;
    let purged = tx.economy_practice_seeds_purge(now_ms() - SEED_TTL_MS).await?;
    tx.commit().await?;
    Ok(purged)
}

/// `verify` on the blocking pool under a permit, timed and logged. A panic (a setup the engine
/// cannot create) and a catalog this build no longer folds are `DoesNotFold`.
async fn check(
    app: &Arc<App>,
    held: PracticeSeed,
    claimed: ClaimedResult,
    log: Vec<Action>,
) -> Result<Result<Verified, ClaimRefusal>, ApiError> {
    let _permit = app
        .practice_verifications
        .acquire()
        .await
        .map_err(|_| ApiError::internal("the practice verifications' permits are closed"))?;
    let started = Instant::now();
    let seed = held.seed.clone();
    let ran = engine::off_runtime(app.engine_thread, move || {
        let pinned = Pinned::of(&held.setup.catalog_version).map_err(|_| ClaimRefusal::DoesNotFold)?;
        verify(pinned, &held.seed, &held.setup, claimed, &log)
    })
    .await;
    let ms = started.elapsed().as_millis();
    let checked = ran.unwrap_or_else(|panic| {
        log_warn("practice.claim.panicked", json!({ "seed": seed, "panic": panic }));
        Err(ClaimRefusal::DoesNotFold)
    });
    log_info(
        "practice.claim.verified",
        json!({
            "seed": seed,
            "ms": ms,
            "actions": checked.as_ref().map(|verified| verified.actions).ok(),
            "aiMoves": checked.as_ref().map(|verified| verified.ai_moves).ok(),
            "outcome": checked.as_ref().err(),
        }),
    );
    Ok(checked)
}
