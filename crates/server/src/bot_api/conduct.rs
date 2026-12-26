//! A bot token's conduct standing on the server (SPEC §9.14, Conduct, #7860): the pure judgement is
//! `jackioh_shared::bot_conduct`; this module feeds it the token's rows and applies what it decides.
//!
//! - [`reassess`]: after a result commits (R7860001), an hour count past a hard limit (R7860010) or a block
//!   (R7860008), one transaction locks the token, lapses an ended suspension (clearing its hour, R7860022),
//!   judges the games since its standing began and writes the outcome, a standing throttle's or suspension's
//!   reasons kept (R9412000). A change of standing or a new strike is a feed row for the owner (R7860019);
//!   `Disabled` revokes the token and raises `bot.disabled` (R7860018).
//! - [`admission`] and [`admit`]: what a token's standing lets it play now (R7860017), for the socket's seat
//!   check and for part 5's queues.
//! - [`HourTally`]: a token's refused requests and queue churn, counted in memory and flushed with the token's
//!   once-a-minute touch, so a flooding bot never turns each refusal into a write (R7860010).
//! - [`get_standing`]: `GET /api/bot/v1/standing` (R7860020); [`moderation`]: the dashboard's list.
//! - [`no_show`]: the row of a token's seat that never connected, which no actor counted (R9413000).

use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use jackioh_engine::{GameOverReason, PlayerId};
use jackioh_shared::bot_api::BotApiStanding;
use jackioh_shared::bot_arena::ArenaKind;
use jackioh_shared::bot_conduct::{
    BotPlayMode, BotStanding, ConductReading, GameConduct, GameEnding, HourCounts, admits, lapse, readings,
    standing,
};
use serde::Serialize;
use serde_json::json;

use super::arena_store::ArenaMatchRow;
use super::store::{BotConductRow, BotHourCountsRow, BotStandingRow, BotStandingUpdate};
use crate::actor::contracts::RecordResultInput;
use crate::actor::protocol::automated_of;
use crate::api::http::{ApiError, ApiResult, Req, assert_active, lock, log_alert, now_ms, ok_of};
use crate::app::App;
use crate::config::{
    BOT_CONDUCT_HOUR_MS, BOT_CONDUCT_WINDOW_GAMES, BOT_HOUR_QUEUE_CHURN_MAX, BOT_HOUR_REFUSALS_MAX,
    BOT_OBJECTION_WINDOW_MS,
};
use crate::db::store::{MatchRow, Profile, ProfileKind, StoreError, Tx};
use crate::notifications::store::NotificationKind;
use crate::notifications::{Notice, notify};

/// The start of the conduct hour holding `at`.
pub fn hour_start(at: i64) -> i64 {
    at - at.rem_euclid(BOT_CONDUCT_HOUR_MS)
}

/// R7860012: whether moving to `next` starts a new window: a throttle, a suspension and a return to
/// probation are judged on the games after them only, and a disable stamps when it began, which the
/// moderation list reports (R7860018).
fn starts_window(next: BotStanding) -> bool {
    matches!(
        next,
        BotStanding::Throttled | BotStanding::Suspended | BotStanding::Probation | BotStanding::Disabled
    )
}

fn counts(row: &BotHourCountsRow) -> HourCounts {
    HourCounts {
        refusals: u32::try_from(row.refusals).unwrap_or(0),
        queue_churn: u32::try_from(row.queue_churn).unwrap_or(0),
    }
}

/// The games since the standing began and this hour's counts, as `standing` reads them.
async fn evidence(
    tx: &mut Tx<'_>,
    token_id: &str,
    since: i64,
    now: i64,
) -> Result<(Vec<GameConduct>, HourCounts), StoreError> {
    let limit = i64::try_from(BOT_CONDUCT_WINDOW_GAMES).unwrap_or(i64::MAX);
    let window: Vec<GameConduct> = tx
        .bot_conduct_window(token_id, since, limit)
        .await?
        .iter()
        .filter_map(|row| row.game())
        .collect();
    let hour = tx.bot_hour_counts_get(token_id, hour_start(now)).await?;
    Ok((window, counts(&hour)))
}

/// A change of standing one reassessment made, announced after its commit.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub token_id: String,
    pub profile_id: String,
    pub token_name: String,
    pub from: BotStanding,
    pub to: BotStanding,
    pub strikes: u32,
    pub suspended_until: Option<i64>,
    pub reasons: Vec<ConductReading>,
}

/// R7860012: reassesses `token_id` at `now` and applies the outcome. Never fails its caller: a failure is
/// logged, and the rows stay the source of truth, so the next game heals it.
pub async fn reassess(app: &App, token_id: &str, now: i64) -> Option<Change> {
    match reassess_in_tx(app, token_id, now).await {
        Ok(Some(change)) => {
            announce(app, &change).await;
            Some(change)
        }
        Ok(None) => None,
        Err(error) => {
            tracing::warn!(event = "bot.standing.failed", tokenId = %token_id, message = %error);
            None
        }
    }
}

async fn reassess_in_tx(app: &App, token_id: &str, now: i64) -> Result<Option<Change>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let Some(row) = tx.bot_standing_get(token_id).await? else {
        tx.commit().await?;
        return Ok(None);
    };
    // A token its owner revoked plays no more; a disabled one was revoked by its standing and stays.
    if row.revoked_at.is_some() {
        tx.commit().await?;
        return Ok(None);
    }
    let (prior, since, until) = match lapse(row.standing, row.suspended_until, now) {
        Some(back) => {
            // R7860022: the hour a suspension lapses in is judged on what comes after the lapse only, so the
            // refusals the suspension itself drew (its refused seats, a retrying bot's budget) strike nothing.
            tx.bot_hour_counts_clear(token_id, hour_start(now)).await?;
            app.bot_tally.take(token_id);
            (back, now, None)
        }
        None => (row.standing, row.standing_since, row.suspended_until),
    };
    let (window, hour) = evidence(&mut tx, token_id, since, now).await?;
    let decision = standing(&window, &hour, prior, row.strikes);
    // R7861000, R7861001: probation holds until the token qualifies, which its qualifier games since the
    // probation began decide; a qualified token is Good, its window still the one probation began.
    let next = if prior == BotStanding::Probation
        && decision.standing == BotStanding::Probation
        && super::arena::judge_qualifier(&mut tx, token_id, since).await?
    {
        BotStanding::Good
    } else {
        decision.standing
    };
    // R9412000: while a throttle or suspension stands, the reasons that set it do too. The window after it
    // judges nothing, or something else. `prior` is past `lapse`, so a strike in the pass that ends a
    // suspension is a new one and writes its own.
    let kept = next == prior && matches!(next, BotStanding::Throttled | BotStanding::Suspended);
    let update = BotStandingUpdate {
        standing: next,
        strikes: decision.strikes,
        suspended_until: match decision.suspension_ms {
            Some(ms) => Some(now.saturating_add(ms)),
            None if next == BotStanding::Suspended => until,
            None => None,
        },
        standing_since: if next != prior && starts_window(next) {
            now
        } else {
            since
        },
        reasons: if kept {
            row.reasons.clone()
        } else {
            decision.reasons
        },
    };
    let held = BotStandingUpdate {
        standing: row.standing,
        strikes: row.strikes,
        suspended_until: row.suspended_until,
        standing_since: row.standing_since,
        reasons: row.reasons.clone(),
    };
    if update != held {
        tx.bot_standing_set(token_id, &update).await?;
    }
    // R7860018: the review strike revokes the token.
    if next == BotStanding::Disabled && row.standing != BotStanding::Disabled {
        tx.bot_tokens_revoke(&row.profile_id, token_id, now).await?;
    }
    tx.commit().await?;
    Ok(is_change(&row, &update).then_some(Change {
        token_id: row.token_id,
        profile_id: row.profile_id,
        token_name: row.name,
        from: row.standing,
        to: next,
        strikes: update.strikes,
        suspended_until: update.suspended_until,
        reasons: update.reasons,
    }))
}

/// R7860019: whether `update` is a change the owner hears of: a new standing, or a new strike that kept it
/// (a suspension struck again is longer).
fn is_change(row: &BotStandingRow, update: &BotStandingUpdate) -> bool {
    update.standing != row.standing || update.strikes != row.strikes
}

/// R7860019, R7860018: the owner's feed row for `change` and, for `Disabled`, the alert.
async fn announce(app: &App, change: &Change) {
    tracing::info!(
        event = "bot.standing.changed",
        tokenId = %change.token_id,
        from = change.from.as_str(),
        to = change.to.as_str(),
        strikes = change.strikes,
    );
    let payload = json!({
        "tokenId": change.token_id,
        "tokenName": change.token_name,
        "standing": change.to,
        "strikes": change.strikes,
        "suspendedUntil": change.suspended_until,
        "reasons": change.reasons,
    });
    notify(
        app,
        vec![
            Notice::from_server(
                NotificationKind::BotStanding,
                &change.profile_id,
                &change.token_id,
            )
            .with(payload),
        ],
    )
    .await;
    if change.to == BotStanding::Disabled {
        log_alert(
            "bot.disabled",
            json!({
                "tokenId": change.token_id,
                "profileId": change.profile_id,
                "tokenName": change.token_name,
                "strikes": change.strikes,
                "reasons": change.reasons,
            }),
        );
    }
}

/// R7860017: `token_id`'s standing now (an ended suspension lapsed first) and its arena games in the last
/// hour; `None` for no such token.
pub async fn admission(
    app: &App,
    token_id: &str,
    now: i64,
) -> Result<Option<(BotStanding, u32)>, StoreError> {
    let Some((row, arena)) = read_admission(app, token_id, now).await? else {
        return Ok(None);
    };
    if lapse(row.standing, row.suspended_until, now).is_some() {
        reassess(app, token_id, now).await;
        return Ok(read_admission(app, token_id, now)
            .await?
            .map(|(row, arena)| (row.standing, arena)));
    }
    Ok(Some((row.standing, arena)))
}

async fn read_admission(
    app: &App,
    token_id: &str,
    now: i64,
) -> Result<Option<(BotStandingRow, u32)>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let row = tx.bot_standing_get(token_id).await?;
    let arena = tx
        .bot_conduct_arena_since(token_id, now - BOT_CONDUCT_HOUR_MS)
        .await?;
    tx.commit().await?;
    Ok(row.map(|row| (row, u32::try_from(arena).unwrap_or(u32::MAX))))
}

/// R7860017: whether `token_id` may start a game of `mode` now; a refusal is 403 `bot_forbidden`, counted
/// in the token's hour. The gate part 5's queues and any arena call.
pub async fn admit(app: &App, token_id: &str, mode: BotPlayMode) -> Result<(), ApiError> {
    let now = now_ms();
    let Some((standing, arena)) = admission(app, token_id, now).await? else {
        return Err(super::token_refused());
    };
    admits(standing, mode, arena).map_err(|reason| {
        app.bot_tally.note_refusal(token_id, now);
        super::bot_forbidden(reason)
    })
}

/// R7860010: each token's refused requests and queue churn not yet flushed, by token and hour.
#[derive(Debug, Default)]
pub struct HourTally {
    pending: Mutex<IndexMap<(String, i64), (i32, i32)>>,
}

impl HourTally {
    fn add(&self, token_id: &str, now: i64, refusals: i32, churn: i32) {
        let hour = hour_start(now);
        let mut pending = lock(&self.pending);
        // A past hour's counts judge nothing any more (R7860010), so a token that never comes back to flush
        // them holds no memory past its hour.
        pending.retain(|(_, held_hour), _| *held_hour >= hour);
        let held = pending.entry((token_id.to_string(), hour)).or_insert((0, 0));
        held.0 = held.0.saturating_add(refusals);
        held.1 = held.1.saturating_add(churn);
    }

    /// One refused request or upgrade of `token_id`: its own budget, a scope, its standing.
    pub fn note_refusal(&self, token_id: &str, now: i64) {
        self.add(token_id, now, 1, 0);
    }

    /// One queue join `token_id` left before a match (part 5's queue calls it).
    pub fn note_queue_churn(&self, token_id: &str, now: i64) {
        self.add(token_id, now, 0, 1);
    }

    /// Takes every pending count of `token_id`, one row per hour.
    pub fn take(&self, token_id: &str) -> Vec<BotHourCountsRow> {
        let mut pending = lock(&self.pending);
        let mine: Vec<(String, i64)> = pending
            .keys()
            .filter(|(token, _)| token == token_id)
            .cloned()
            .collect();
        mine.into_iter()
            .filter_map(|key| {
                pending
                    .shift_remove(&key)
                    .map(|(refusals, queue_churn)| BotHourCountsRow {
                        token_id: key.0,
                        hour_start: key.1,
                        refusals,
                        queue_churn,
                    })
            })
            .collect()
    }
}

/// R7860010: writes `token_id`'s pending hour counts in `tx`; whether this hour's now passes a hard limit,
/// so the caller reassesses after its commit.
pub async fn flush_hour(app: &App, tx: &mut Tx<'_>, token_id: &str, now: i64) -> Result<bool, StoreError> {
    let rows = app.bot_tally.take(token_id);
    if rows.is_empty() {
        return Ok(false);
    }
    for row in &rows {
        tx.bot_hour_counts_add(row).await?;
    }
    let hour = tx.bot_hour_counts_get(token_id, hour_start(now)).await?;
    let counts = counts(&hour);
    Ok(counts.refusals > BOT_HOUR_REFUSALS_MAX || counts.queue_churn > BOT_HOUR_QUEUE_CHURN_MAX)
}

/// R7860008: after `blocker` blocked `blocked`, marks the newest game of a token of `blocked` against
/// `blocker` in the last `BOT_OBJECTION_WINDOW_MS` objected and reassesses its token. Never the block's
/// failure.
pub async fn note_block(app: &App, blocker: &str, blocked: &str) {
    let now = now_ms();
    let marked = async {
        let mut tx = app.db.begin(None).await?;
        let token = tx
            .bot_conduct_object(blocked, blocker, now - BOT_OBJECTION_WINDOW_MS)
            .await?;
        tx.commit().await?;
        Ok::<_, StoreError>(token)
    }
    .await;
    match marked {
        Ok(Some(token_id)) => {
            reassess(app, &token_id, now).await;
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(event = "bot.objection.failed", message = %error);
        }
    }
}

/// R7860012, R7863000: `row` as it reads at `now`: an ended suspension as its lapse would leave it. Writes
/// nothing, so it serves a token whose lapse nothing stores: a revoked one is never reassessed.
pub fn as_of(row: BotStandingRow, now: i64) -> BotStandingRow {
    match lapse(row.standing, row.suspended_until, now) {
        Some(standing) => BotStandingRow {
            standing,
            suspended_until: None,
            standing_since: now,
            reasons: Vec::new(),
            ..row
        },
        None => row,
    }
}

/// R9413000: the row a token's seat that never connected gets from its disconnect, for the result's write to
/// record; `None` when there is none to add. An actor starts a seat's row as its socket attaches (R7859005),
/// so a no-show has none in `input`. A qualifier counts none (R7861001), and neither does a seat the server
/// would have refused the token: throttled, suspended, disabled, revoked or expired since it was paired, or an
/// account that may not play.
pub(crate) async fn no_show(
    tx: &mut Tx<'_>,
    input: &RecordResultInput,
    match_row: &MatchRow,
    arena: Option<&ArenaMatchRow>,
    profiles: &IndexMap<String, Profile>,
) -> Result<Option<BotConductRow>, StoreError> {
    if input.outcome.reason != GameOverReason::Disconnect {
        return Ok(None);
    }
    let Some(winner) = input.outcome.winner.player() else {
        return Ok(None);
    };
    // R677: `input.seats` credits whoever plays each seat now, while a binding, an arena seat and a conduct row
    // go by the seat the account began in, which `match_row` lists.
    let (first, second) = &input.seats;
    let loser = &if first.player == winner { second } else { first }.profile_id;
    let (home, other) = match &match_row.players {
        (p1, p2) if p1 == loser => (PlayerId::P1, p2),
        (p1, p2) if p2 == loser => (PlayerId::P2, p1),
        _ => return Ok(None),
    };
    let token_id = match arena {
        Some(arena) if arena.kind == ArenaKind::Qualifier => None,
        Some(arena) => arena.seat(home).map(|seat| seat.token_id.clone()),
        // A Conquest game's binding is its series' (R7862009).
        None => super::people::bindings_of(tx, &input.match_id)
            .await?
            .into_iter()
            .find(|binding| &binding.profile_id == loser)
            .map(|binding| binding.token_id),
    };
    let Some(token_id) = token_id else {
        return Ok(None);
    };
    if input.conduct.iter().any(|row| row.token_id == token_id) {
        return Ok(None);
    }
    // What the seat check would have answered (`seat_refusal`), read without locking the token's row: this
    // transaction goes on to lock seasons, economy accounts and profiles.
    let automated = match_row.loadouts.as_ref().map(automated_of);
    let vs_person = !automated.is_some_and(|automated| automated[home.opponent()])
        && profiles
            .get(other)
            .is_none_or(|profile| profile.kind != ProfileKind::Bot);
    let owners = tx.bot_tokens_list_of(std::slice::from_ref(loser)).await?;
    let standing = owners
        .get(loser)
        .into_iter()
        .flatten()
        .find(|token| token.id == token_id && token.is_live(input.at))
        .and_then(|token| BotStanding::parse(&token.standing));
    let Some(standing) = standing else {
        return Ok(None);
    };
    let hour = tx
        .bot_conduct_arena_since(&token_id, input.at - BOT_CONDUCT_HOUR_MS)
        .await?;
    let mode = if vs_person {
        BotPlayMode::Human
    } else {
        BotPlayMode::Arena
    };
    let account_plays = profiles
        .get(loser)
        .is_some_and(|profile| assert_active(profile).is_ok());
    if !account_plays || admits(standing, mode, u32::try_from(hour).unwrap_or(u32::MAX)).is_err() {
        return Ok(None);
    }
    Ok(Some(BotConductRow {
        match_id: input.match_id.clone(),
        seat: home,
        token_id,
        refused: 0,
        too_fast: 0,
        expired: 0,
        malformed: 0,
        recorded_at: input.at,
        actions_sent: 0,
        turns: 0,
        clock_turns: 0,
        idle_turns: 0,
        ending: Some(GameEnding::Abandon),
        ended_turn: Some(input.turns.max(0)),
        vs_person,
        objected: false,
    }))
}

/// R7860020: what the route answers for `row` at `now`.
pub async fn standing_view(app: &App, row: &BotStandingRow, now: i64) -> Result<BotApiStanding, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let (window, hour) = evidence(&mut tx, &row.token_id, row.standing_since, now).await?;
    tx.commit().await?;
    Ok(BotApiStanding {
        token_id: row.token_id.clone(),
        standing: row.standing,
        strikes: row.strikes,
        suspended_until: row.suspended_until,
        reasons: row.reasons.clone(),
        signals: readings(&window, &hour),
    })
}

/// `GET /api/bot/v1/standing` (`account:read`, R7860020): the token's standing, its reasons, each signal's
/// value against its limits and when a suspension ends.
pub async fn get_standing(app: &Arc<App>, req: Req) -> ApiResult {
    let (_, token_id) = super::token_of(&req)?;
    let now = now_ms();
    // An ended suspension reads as ended.
    admission(app, &token_id, now).await?;
    let row = {
        let mut tx = app.db.begin(None).await?;
        let row = tx.bot_standing_get(&token_id).await?;
        tx.commit().await?;
        row.ok_or_else(super::token_refused)?
    };
    ok_of(&standing_view(app, &row, now).await?)
}

/// R7860018: one disabled token on the dashboard's moderation list.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModerationEntry {
    pub profile_id: String,
    pub username: String,
    pub token_id: String,
    pub token_name: String,
    pub strikes: u32,
    pub disabled_at: i64,
    pub reasons: Vec<ConductReading>,
}

/// R7860018: the accounts whose tokens were disabled, newest first, at most `limit`.
pub async fn moderation(tx: &mut Tx<'_>, limit: i64) -> Result<Vec<ModerationEntry>, StoreError> {
    let rows = tx.bot_standing_disabled(limit).await?;
    let ids: Vec<String> = rows.iter().map(|row| row.profile_id.clone()).collect();
    let profiles = tx.profiles_get_many(&ids).await?;
    Ok(rows
        .into_iter()
        .map(|row| ModerationEntry {
            username: profiles
                .iter()
                .find(|profile| profile.id == row.profile_id)
                .map(|profile| profile.username())
                .unwrap_or_default(),
            profile_id: row.profile_id,
            token_id: row.token_id,
            token_name: row.name,
            strikes: row.strikes,
            disabled_at: row.standing_since,
            reasons: row.reasons,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r7860010_the_tally_counts_by_token_and_hour_and_forgets_a_past_hour() {
        let tally = HourTally::default();
        let hour = BOT_CONDUCT_HOUR_MS;
        tally.note_refusal("a", hour);
        tally.note_refusal("a", hour + 1);
        tally.note_queue_churn("a", hour + 2);
        tally.note_refusal("b", hour);
        let a = tally.take("a");
        assert_eq!(
            a,
            vec![BotHourCountsRow {
                token_id: "a".to_string(),
                hour_start: hour,
                refusals: 2,
                queue_churn: 1,
            }]
        );
        assert!(tally.take("a").is_empty(), "taken once");
        // The next hour's first count drops b's unflushed count of the hour before.
        tally.note_refusal("a", 2 * hour);
        assert!(tally.take("b").is_empty());
        assert_eq!(tally.take("a")[0].hour_start, 2 * hour);
    }

    #[test]
    fn r7860019_a_new_strike_that_keeps_the_standing_is_still_a_change() {
        let row = BotStandingRow {
            token_id: "t".to_string(),
            profile_id: "p".to_string(),
            name: "runner".to_string(),
            standing: BotStanding::Suspended,
            strikes: 1,
            suspended_until: Some(10),
            standing_since: 0,
            reasons: Vec::new(),
            revoked_at: None,
        };
        let update = |standing, strikes, suspended_until| BotStandingUpdate {
            standing,
            strikes,
            suspended_until,
            standing_since: 5,
            reasons: Vec::new(),
        };
        assert!(
            !is_change(&row, &update(BotStanding::Suspended, 1, Some(10))),
            "held"
        );
        assert!(
            is_change(&row, &update(BotStanding::Suspended, 2, Some(20))),
            "struck again"
        );
        assert!(
            is_change(&row, &update(BotStanding::Probation, 1, None)),
            "lapsed"
        );
    }
}
