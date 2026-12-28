//! A bot token's conduct standing on the server (SPEC §9.14, Conduct; #7860): reassessing after a game
//! (R7860012), what each standing admits (R7860017), a lapse's hour (R7860022), the review strike (R7860018,
//! its moderation list in `api/admin.rs`), the owner's feed (R7860019), the standing route (R7860020) and a
//! block's objection (R7860008), and which rate-limit refusals a token's hour counts (R9757000). The socket's
//! refusals are `actor/bot_token_seat.rs`'s.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::PlayerId;
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::app::{App, now_ms};
use jackioh_server::bot_api::conduct::{Change, admit, hour_start, reassess};
use jackioh_server::bot_api::store::{BotConductRow, BotHourCountsRow, BotStandingRow, BotStandingUpdate};
use jackioh_server::bot_api::token_hash;
use jackioh_server::config::{
    API_REQUESTS_PER_MINUTE, BOT_CLOCK_TURNS_BREACH_PERMILLE, BOT_CONDUCT_HOUR_MS, BOT_CONDUCT_MIN_GAMES,
    BOT_GAME_MALFORMED_MAX, BOT_GAME_REFUSED_MAX, BOT_HOUR_REFUSALS_MAX, BOT_REQUESTS_PER_MINUTE,
    BOT_STRIKES_TO_REVIEW, BOT_SUSPENSION_BASE_MS, BOT_THROTTLE_CLEAN_GAMES, BOT_THROTTLED_GAMES_PER_HOUR,
};
use jackioh_server::db::store::MatchRow;
use jackioh_server::notifications::store::NotificationKind;
use jackioh_shared::bot_conduct::{BotPlayMode, BotStanding, ConductReading, ConductSignal, GameEnding};

use crate::support::common::{api, api_expect, bot_app, bot_call, mint_bot};
use crate::support::deps::{TEST_CATALOG_VERSION, record_logs};
use crate::support::engine::fake_deck;
use crate::support::store::{Account, account, fake_lock, from, q};
use crate::support::test_app::API_RATE_WINDOW_MS;

const PLAY: &[&str] = &["play:ranked", "account:read"];

/// An owner with a token, and a person its bot plays.
pub(crate) struct Bench {
    pub app: Arc<App>,
    pub owner: Account,
    pub rival: Account,
    pub token: String,
    pub token_id: String,
}

pub(crate) async fn bench() -> Bench {
    let (app, owner) = bot_app().await;
    let rival = account(&app, 2, "Rival").await;
    let token = mint_bot(&app, &owner, PLAY).await;
    let token_id = q!(app, bot_tokens_list(&owner.id))[0].id.clone();
    Bench { app, owner, rival, token, token_id }
}

/// A clean game against the rival: legal, in time, won late.
pub(crate) fn clean(match_id: &str, token_id: &str, at: i64) -> BotConductRow {
    BotConductRow {
        match_id: match_id.to_string(),
        seat: PlayerId::P1,
        token_id: token_id.to_string(),
        refused: 0,
        too_fast: 0,
        expired: 0,
        malformed: 0,
        recorded_at: at,
        actions_sent: 40,
        turns: 10,
        clock_turns: 0,
        idle_turns: 0,
        ending: Some(GameEnding::Win),
        ended_turn: Some(20),
        vs_person: true,
        objected: false,
    }
}

/// Records `n` finished games of the bench's token against its rival, game `i` changed by `change` and
/// recorded at `at + i + 1`, each with its match row.
pub(crate) async fn played(b: &Bench, n: usize, at: i64, change: impl Fn(usize, &mut BotConductRow)) {
    let mut data = fake_lock(&b.app).await;
    for i in 0..n {
        let match_id = format!("c0000000-0000-4000-8000-{:012}", data.tables.matches.len() + 1);
        let started = at + i64::try_from(i).expect("a count");
        let row: MatchRow = from(json!({
            "id": match_id,
            "seed": "seed-conduct",
            "players": [b.owner.id, b.rival.id],
            "decks": [fake_deck(&[]), fake_deck(&[])],
            "catalogVersion": TEST_CATALOG_VERSION,
            "status": "finished",
            "createdAt": started,
            "finishedAt": started,
            "clocks": initial_clocks(started),
        }));
        data.tables.matches.push(row);
        let mut game = clean(&match_id, &b.token_id, started + 1);
        change(i, &mut game);
        data.tables.bot_conduct.push(game);
    }
}

async fn standing_of(b: &Bench) -> BotStanding {
    q!(b.app, bot_standing_get(&b.token_id)).expect("the token's standing").standing
}

async fn set(b: &Bench, standing: BotStanding, strikes: u32, suspended_until: Option<i64>) {
    let update =
        BotStandingUpdate { standing, strikes, suspended_until, standing_since: 0, reasons: Vec::new() };
    q!(b.app, bot_standing_set(&b.token_id, &update));
}

fn stalling(_: usize, game: &mut BotConductRow) {
    game.clock_turns = 5;
}

fn flooding(_: usize, game: &mut BotConductRow) {
    game.actions_sent = 200;
    game.refused = i32::try_from(BOT_GAME_REFUSED_MAX).expect("a max") + 1;
}

#[tokio::test]
async fn r7860017_a_throttled_token_is_refused_the_human_seat_and_admission() {
    let b = bench().await;
    // R7861000: a qualified token; probation holds until the qualifier.
    set(&b, BotStanding::Good, 0, None).await;
    let games = BOT_CONDUCT_MIN_GAMES;
    played(&b, games, now_ms(), stalling).await;
    let change = reassess(&b.app, &b.token_id, now_ms()).await.expect("a change");
    assert_eq!((change.from, change.to), (BotStanding::Good, BotStanding::Throttled));
    assert_eq!(standing_of(&b).await, BotStanding::Throttled);
    let refused = admit(&b.app, &b.token_id, BotPlayMode::Human).await.expect_err("no person");
    assert!(refused.message.contains("throttled"), "{}", refused.message);
    // R7860010: a throttled token's refusal counts in its hour.
    let counted = b.app.bot_tally.take(&b.token_id);
    assert_eq!(counted.iter().map(|row| row.refusals).sum::<i32>(), 1, "{counted:?}");
    // Arena games, under the hour's cap; the stalling games were all against a person.
    admit(&b.app, &b.token_id, BotPlayMode::Arena).await.expect("an arena game");
    played(&b, BOT_THROTTLED_GAMES_PER_HOUR as usize, now_ms(), |_, game| game.vs_person = false).await;
    assert!(
        admit(&b.app, &b.token_id, BotPlayMode::Arena).await.is_err(),
        "the hour's arena games are spent"
    );
}

#[tokio::test(start_paused = true)]
async fn r7860017_a_suspended_token_is_refused_admission_and_returns_as_probation() {
    let b = bench().await;
    played(&b, 1, now_ms(), flooding).await;
    let change = reassess(&b.app, &b.token_id, now_ms()).await.expect("a change");
    assert_eq!(change.to, BotStanding::Suspended);
    assert_eq!(change.strikes, 1);
    assert_eq!(change.suspended_until, Some(now_ms() + BOT_SUSPENSION_BASE_MS));
    for mode in [BotPlayMode::Human, BotPlayMode::Arena] {
        assert!(admit(&b.app, &b.token_id, mode).await.is_err(), "{mode:?}");
    }
    // A game reassessed meanwhile keeps the suspension.
    assert_eq!(reassess(&b.app, &b.token_id, now_ms()).await, None);
    tokio::time::advance(std::time::Duration::from_millis(
        u64::try_from(BOT_SUSPENSION_BASE_MS).expect("a length"),
    ))
    .await;
    // R7861000: back on probation, it plays the qualifier again before anything else.
    admit(&b.app, &b.token_id, BotPlayMode::Qualifier).await.expect("back on probation");
    assert!(admit(&b.app, &b.token_id, BotPlayMode::Human).await.is_err(), "only the qualifier");
    let back = q!(b.app, bot_standing_get(&b.token_id)).expect("the standing");
    assert_eq!((back.standing, back.strikes, back.suspended_until), (BotStanding::Probation, 1, None));
    // The flooding game is before the new standing, so it judges nothing now.
    assert_eq!(reassess(&b.app, &b.token_id, now_ms()).await, None);
    assert_eq!(standing_of(&b).await, BotStanding::Probation);
}

#[tokio::test(start_paused = true)]
async fn r7860022_the_refusals_a_suspension_drew_strike_nothing_when_it_lapses() {
    let b = bench().await;
    played(&b, 1, now_ms(), flooding).await;
    reassess(&b.app, &b.token_id, now_ms()).await.expect("suspended");
    tokio::time::advance(std::time::Duration::from_millis(
        u64::try_from(BOT_SUSPENSION_BASE_MS).expect("a length"),
    ))
    .await;
    // A bot that kept retrying its refused seat: past the hour's limit in the hour it lapses in, flushed and
    // still in memory.
    let over = i32::try_from(BOT_HOUR_REFUSALS_MAX).expect("a max") + 1;
    let hour = hour_start(now_ms());
    let row =
        BotHourCountsRow { token_id: b.token_id.clone(), hour_start: hour, refusals: over, queue_churn: 0 };
    q!(b.app, bot_hour_counts_add(&row));
    for _ in 0..over {
        b.app.bot_tally.note_refusal(&b.token_id, now_ms());
    }
    // R7861000: back on probation, it may seat a qualifier.
    admit(&b.app, &b.token_id, BotPlayMode::Qualifier).await.expect("back on probation, not struck again");
    let back = q!(b.app, bot_standing_get(&b.token_id)).expect("the standing");
    assert_eq!((back.standing, back.strikes, back.suspended_until), (BotStanding::Probation, 1, None));
    assert_eq!(q!(b.app, bot_hour_counts_get(&b.token_id, hour)).refusals, 0);
    assert!(b.app.bot_tally.take(&b.token_id).is_empty(), "the unflushed ones went with them");
    // What comes after the lapse is judged as ever.
    q!(b.app, bot_hour_counts_add(&row));
    let change = reassess(&b.app, &b.token_id, now_ms()).await.expect("struck");
    assert_eq!((change.from, change.to, change.strikes), (BotStanding::Probation, BotStanding::Suspended, 2));
    let rows = q!(b.app, notifications_page(&b.owner.id, None, 50));
    let feed: Vec<&str> = rows
        .iter()
        .filter(|row| row.kind == NotificationKind::BotStanding)
        .filter_map(|row| row.payload["standing"].as_str())
        .collect();
    assert_eq!(feed, vec!["suspended", "probation", "suspended"], "one row per change, newest first");
}

#[tokio::test]
async fn r7860018_a_disabled_token_is_revoked_and_raises_the_alert() {
    let log = record_logs();
    let b = bench().await;
    set(&b, BotStanding::Good, BOT_STRIKES_TO_REVIEW - 1, None).await;
    played(&b, 1, now_ms(), flooding).await;
    let change = reassess(&b.app, &b.token_id, now_ms()).await.expect("a change");
    assert_eq!((change.to, change.strikes), (BotStanding::Disabled, BOT_STRIKES_TO_REVIEW));
    let token = q!(b.app, bot_tokens_list(&b.owner.id)).remove(0);
    assert!(token.revoked_at.is_some(), "{token:?}");
    let alerts = log.named("bot.disabled");
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0].level, "alert");
    // A revoked token is answered as any refused one.
    let (status, _, _) = bot_call(&b.app, "GET", "/api/bot/v1/standing", &b.token, json!(null), None).await;
    assert_eq!(status, 401);
    // Nothing judges it again.
    assert_eq!(reassess(&b.app, &b.token_id, now_ms()).await, None);
    assert_eq!(log.named("bot.disabled").len(), 1);
}

#[tokio::test]
async fn r7860019_the_owner_gets_one_feed_row_per_change() {
    let b = bench().await;
    // R7861000: a qualified token; probation holds until the qualifier.
    set(&b, BotStanding::Good, 0, None).await;
    let start = now_ms();
    played(&b, BOT_CONDUCT_MIN_GAMES, start, stalling).await;
    reassess(&b.app, &b.token_id, start + 1_000).await.expect("throttled");
    // No change, no row; the games before the throttle judge it no more.
    assert_eq!(reassess(&b.app, &b.token_id, start + 1_500).await, None);
    played(&b, BOT_CONDUCT_MIN_GAMES, start + 2_000, stalling).await;
    reassess(&b.app, &b.token_id, start + 3_000).await.expect("suspended");
    let rows = q!(b.app, notifications_page(&b.owner.id, None, 50));
    let standings: Vec<(String, String)> = rows
        .iter()
        .filter(|row| row.kind == NotificationKind::BotStanding)
        .map(|row| {
            assert_eq!(row.actor_id, None, "the server's, no account's");
            assert_eq!(row.subject.as_deref(), Some(b.token_id.as_str()));
            assert_eq!(row.payload["tokenName"], "runner");
            assert!(row.payload["reasons"].as_array().is_some_and(|reasons| !reasons.is_empty()));
            (
                row.payload["standing"].as_str().expect("a standing").to_string(),
                row.read_at.map_or("unread", |_| "read").to_string(),
            )
        })
        .collect();
    assert_eq!(
        standings,
        vec![
            ("suspended".to_string(), "unread".to_string()),
            ("throttled".to_string(), "unread".to_string()),
        ],
        "two changes, two unread rows, newest first"
    );
}

#[tokio::test]
async fn r7860020_the_standing_route_answers_signals_against_limits() {
    let b = bench().await;
    played(&b, BOT_CONDUCT_MIN_GAMES, now_ms(), |i, game| game.clock_turns = i32::from(i < 3)).await;
    // R7861000: clean games keep probation until the qualifier; a qualified token stays good on them.
    assert_eq!(reassess(&b.app, &b.token_id, now_ms()).await, None);
    assert_eq!(standing_of(&b).await, BotStanding::Probation);
    set(&b, BotStanding::Good, 0, None).await;
    assert_eq!(reassess(&b.app, &b.token_id, now_ms()).await, None, "judged, and good stays");
    let (status, _, body) =
        bot_call(&b.app, "GET", "/api/bot/v1/standing", &b.token, json!(null), None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["tokenId"], b.token_id);
    assert_eq!(body["standing"], "good");
    assert_eq!(body["strikes"], 0);
    assert_eq!(body["suspendedUntil"], json!(null));
    let signals = body["signals"].as_array().expect("signals");
    assert_eq!(signals.len(), 12, "{body}");
    let clock = signals.iter().find(|reading| reading["signal"] == "clockTurns").expect("the clock reading");
    assert_eq!(
        (&clock["value"], &clock["of"], &clock["limit"], &clock["judged"], &clock["level"]),
        (&json!(3), &json!(100), &json!(BOT_CLOCK_TURNS_BREACH_PERMILLE), &json!(true), &json!("clear")),
        "{clock}"
    );
    let hard = signals.iter().find(|reading| reading["signal"] == "gameRefused").expect("a hard limit");
    assert_eq!((&hard["of"], &hard["limit"]), (&json!(null), &json!(BOT_GAME_REFUSED_MAX)));
    // A person's session is no token: the route is a token's.
    let refused = api_expect(401, &b.app, "GET", "/api/bot/v1/standing", &b.owner.token, json!(null)).await;
    assert_eq!(refused["error"]["code"], "unauthorized");
}

#[tokio::test]
async fn r7860008_a_block_after_a_game_marks_the_objection() {
    let b = bench().await;
    played(&b, 2, now_ms(), |_, _| {}).await;
    let body = json!({ "profileId": b.owner.id });
    api_expect(204, &b.app, "POST", "/api/blocks", &b.rival.token, body).await;
    let rows = q!(b.app, bot_conduct_for_token(&b.token_id));
    let objected: Vec<bool> = rows.iter().map(|row| row.objected).collect();
    assert_eq!(objected, vec![true, false], "the newest game against the blocker only");
    // A block by someone the bot never played marks nothing.
    let stranger = account(&b.app, 3, "Stranger").await;
    let body = json!({ "profileId": b.owner.id });
    api_expect(204, &b.app, "POST", "/api/blocks", &stranger.token, body).await;
    let rows = q!(b.app, bot_conduct_for_token(&b.token_id));
    assert_eq!(rows.iter().filter(|row| row.objected).count(), 1);
    let readings = q!(b.app, bot_standing_get(&b.token_id)).expect("a standing");
    assert!(
        readings.reasons.iter().all(|reading| reading.signal != ConductSignal::Objections),
        "under the minimum sample nothing is judged yet"
    );
}

// #8441, docs/implicit-states.md state 38 (BC5): `/me` reads the standing as `/standing` and `/qualify` do,
// an ended suspension lapsed first, so the token "returns to probation" when its suspension ends
// (R7860012), whichever route its bot asks.
#[tokio::test(start_paused = true)]
async fn r7860012_me_reads_an_ended_suspension_as_probation() {
    let b = bench().await;
    played(&b, 1, now_ms(), flooding).await;
    reassess(&b.app, &b.token_id, now_ms()).await.expect("suspended");
    let (status, _, body) = bot_call(&b.app, "GET", "/api/bot/v1/me", &b.token, json!(null), None).await;
    assert_eq!((status, &body["standing"]), (200, &json!("suspended")), "{body}");
    tokio::time::advance(std::time::Duration::from_millis(
        u64::try_from(BOT_SUSPENSION_BASE_MS).expect("a length"),
    ))
    .await;
    let (status, _, body) = bot_call(&b.app, "GET", "/api/bot/v1/me", &b.token, json!(null), None).await;
    assert_eq!((status, &body["standing"]), (200, &json!("probation")), "{body}");
    let (_, _, standing) = bot_call(&b.app, "GET", "/api/bot/v1/standing", &b.token, json!(null), None).await;
    assert_eq!(standing["standing"], body["standing"], "both routes read one standing");
}

// #8441, state 38 (BC8): counts held in memory for an hour that has passed judge nothing (R7860010 judges
// the current hour), and the next count drops them, so a token that never flushes them holds no memory.
#[tokio::test]
async fn r7860010_a_past_hours_unflushed_counts_go_with_the_next_count() {
    let b = bench().await;
    let first = hour_start(now_ms());
    b.app.bot_tally.note_refusal(&b.token_id, first);
    b.app.bot_tally.note_queue_churn(&b.token_id, first + 1);
    let next = first + BOT_CONDUCT_HOUR_MS;
    b.app.bot_tally.note_refusal(&b.token_id, next);
    let held = b.app.bot_tally.take(&b.token_id);
    let hours: Vec<(i64, i32, i32)> =
        held.iter().map(|row| (row.hour_start, row.refusals, row.queue_churn)).collect();
    assert_eq!(hours, vec![(next, 1, 0)], "only the current hour's count is held");
    assert!(b.app.bot_tally.take(&b.token_id).is_empty(), "taken once");
}

// #8441, state 38 (BC10): a token its owner revoked is judged no more ("a token its owner revoked plays no
// more", `reassess_in_tx`): a game recorded after the revoke strikes nothing and tells nobody.
#[tokio::test]
async fn r7860012_a_token_its_owner_revoked_is_never_judged_again() {
    let b = bench().await;
    set(&b, BotStanding::Good, 0, None).await;
    let path = format!("/api/account/bots/{}", b.token_id);
    api_expect(200, &b.app, "DELETE", &path, &b.owner.token, json!({})).await;
    played(&b, 1, now_ms(), flooding).await;
    assert_eq!(reassess(&b.app, &b.token_id, now_ms()).await, None);
    let kept = q!(b.app, bot_standing_get(&b.token_id)).expect("the standing");
    assert_eq!((kept.standing, kept.strikes, kept.suspended_until), (BotStanding::Good, 0, None));
    assert!(kept.revoked_at.is_some(), "{kept:?}");
    let rows = q!(b.app, notifications_page(&b.owner.id, None, 50));
    assert!(rows.iter().all(|row| row.kind != NotificationKind::BotStanding), "no feed row");
}

/// `b`'s token suspended by a flooded game.
async fn suspend(b: &Bench) {
    played(b, 1, now_ms(), flooding).await;
    let change = reassess(&b.app, &b.token_id, now_ms()).await.expect("a change");
    assert_eq!(change.to, BotStanding::Suspended);
}

async fn the_suspension_ends() {
    let length = u64::try_from(BOT_SUSPENSION_BASE_MS).expect("a length");
    tokio::time::advance(std::time::Duration::from_millis(length)).await;
}

// #8870, state 38 (BC12): a revoked token is never reassessed, so its stored suspension never lapses.
#[tokio::test(start_paused = true)]
async fn r7863000_a_revoked_tokens_ended_suspension_reads_as_ended() {
    let b = bench().await;
    suspend(&b).await;
    let path = format!("/api/account/bots/{}", b.token_id);
    api_expect(200, &b.app, "DELETE", &path, &b.owner.token, json!({})).await;
    let health = format!("{path}/standing");
    let during = api_expect(200, &b.app, "GET", &health, &b.owner.token, json!(null)).await;
    assert_eq!(during["standing"]["standing"], json!("suspended"), "{during}");
    let stored = q!(b.app, bot_standing_get(&b.token_id)).expect("the standing");

    the_suspension_ends().await;
    let after = api_expect(200, &b.app, "GET", &health, &b.owner.token, json!(null)).await;
    let standing = &after["standing"];
    assert_eq!(
        (&standing["standing"], &standing["suspendedUntil"], &standing["reasons"]),
        (&json!("probation"), &json!(null), &json!([])),
        "{after}"
    );
    assert_eq!(standing["strikes"], json!(1), "a strike is never forgiven: {after}");
    assert_eq!(q!(b.app, bot_standing_get(&b.token_id)).expect("the standing"), stored, "nothing is written");
}

// #8870, state 38 (BC5, BC12): live or revoked, and the read writes nothing.
#[tokio::test(start_paused = true)]
async fn r7860012_the_owners_list_reads_an_ended_suspension_as_probation() {
    let b = bench().await;
    suspend(&b).await;
    let listed = || async {
        let body = api_expect(200, &b.app, "GET", "/api/account/bots", &b.owner.token, json!(null)).await;
        body["bots"][0]["standing"].clone()
    };
    assert_eq!(listed().await, json!("suspended"));
    the_suspension_ends().await;
    assert_eq!(listed().await, json!("probation"));
    assert_eq!(standing_of(&b).await, BotStanding::Suspended, "the lapse itself is the next request's");
    let path = format!("/api/account/bots/{}", b.token_id);
    api_expect(200, &b.app, "DELETE", &path, &b.owner.token, json!({})).await;
    assert_eq!(listed().await, json!("probation"));
}

/// A standing token's reasons, as its own route and its owner's health read both answer them.
async fn reasons_of(b: &Bench) -> Value {
    let (status, _, own) = bot_call(&b.app, "GET", "/api/bot/v1/standing", &b.token, json!(null), None).await;
    assert_eq!(status, 200, "{own}");
    let path = format!("/api/account/bots/{}/standing", b.token_id);
    let health = api_expect(200, &b.app, "GET", &path, &b.owner.token, json!(null)).await;
    assert_eq!(health["standing"]["reasons"], own["reasons"], "one standing, two reads");
    own["reasons"].clone()
}

fn signals(reasons: &[ConductReading]) -> Vec<ConductSignal> {
    reasons.iter().map(|reading| reading.signal).collect()
}

/// The stored standing row.
async fn row_of(b: &Bench) -> BotStandingRow {
    q!(b.app, bot_standing_get(&b.token_id)).expect("the token's standing")
}

/// `b`'s token, qualified, throttled for running out its clock at `at + 1_000`.
async fn throttle(b: &Bench, at: i64) -> Change {
    set(b, BotStanding::Good, 0, None).await;
    played(b, BOT_CONDUCT_MIN_GAMES, at, stalling).await;
    let change = reassess(&b.app, &b.token_id, at + 1_000).await.expect("a change");
    assert_eq!(change.to, BotStanding::Throttled);
    assert_eq!(signals(&change.reasons), vec![ConductSignal::ClockTurns]);
    change
}

#[tokio::test]
async fn r9412000_a_throttled_token_keeps_its_reasons_after_a_clean_game() {
    let b = bench().await;
    let start = now_ms();
    let change = throttle(&b, start).await;
    let told = reasons_of(&b).await;
    assert_eq!(told, json!(change.reasons), "figures included");
    played(&b, 1, start + 2_000, |_, _| {}).await;
    assert_eq!(reassess(&b.app, &b.token_id, start + 3_000).await, None, "no change of standing");
    assert_eq!(standing_of(&b).await, BotStanding::Throttled);
    assert_eq!(reasons_of(&b).await, told);
}

#[tokio::test]
async fn r9412000_a_suspended_token_keeps_its_reasons_when_another_game_ends() {
    let b = bench().await;
    let start = now_ms();
    played(&b, 1, start, |_, game| {
        game.refused = i32::try_from(BOT_GAME_REFUSED_MAX).expect("a max") + 1;
    })
    .await;
    let change = reassess(&b.app, &b.token_id, start + 1_000).await.expect("a change");
    assert_eq!(change.to, BotStanding::Suspended);
    assert_eq!(signals(&change.reasons), vec![ConductSignal::GameRefused]);
    let held = row_of(&b).await;
    // A clean game that was still running, then one past a different hard limit.
    played(&b, 1, start + 2_000, |_, _| {}).await;
    assert_eq!(reassess(&b.app, &b.token_id, start + 3_000).await, None);
    assert_eq!(row_of(&b).await, held);
    played(&b, 1, start + 4_000, |_, game| {
        game.malformed = i32::try_from(BOT_GAME_MALFORMED_MAX).expect("a max") + 1;
    })
    .await;
    assert_eq!(reassess(&b.app, &b.token_id, start + 5_000).await, None);
    assert_eq!(row_of(&b).await, held, "its reasons, strikes and end");
}

#[tokio::test]
async fn r9412000_a_new_decision_replaces_the_reasons() {
    // Recovered: clean games lift the throttle, and its reasons go with it.
    let b = bench().await;
    let start = now_ms();
    throttle(&b, start).await;
    played(&b, BOT_THROTTLE_CLEAN_GAMES, start + 2_000, |_, _| {}).await;
    let change = reassess(&b.app, &b.token_id, start + 3_000).await.expect("lifted");
    assert_eq!((change.to, change.reasons), (BotStanding::Good, Vec::new()));
    assert_eq!(reasons_of(&b).await, json!([]));

    // Struck: the suspension says why it, not the throttle, began.
    let b = bench().await;
    let start = now_ms();
    throttle(&b, start).await;
    played(&b, 1, start + 2_000, flooding).await;
    let change = reassess(&b.app, &b.token_id, start + 3_000).await.expect("struck");
    assert_eq!(change.to, BotStanding::Suspended);
    assert_eq!(signals(&change.reasons), vec![ConductSignal::GameRefused]);
    assert_eq!(reasons_of(&b).await, json!(change.reasons));
}

#[tokio::test]
async fn r9412000_a_strike_in_the_pass_that_lapses_a_suspension_writes_its_own_reasons() {
    let b = bench().await;
    let start = now_ms();
    played(&b, 1, start, flooding).await;
    let first = reassess(&b.app, &b.token_id, start + 1_000).await.expect("suspended");
    assert_eq!(signals(&first.reasons), vec![ConductSignal::GameRefused]);
    let ends = first.suspended_until.expect("an end");
    played(&b, 1, ends, |_, game| {
        game.malformed = i32::try_from(BOT_GAME_MALFORMED_MAX).expect("a max") + 1;
    })
    .await;
    // Suspended before and after, but a new suspension.
    let again = reassess(&b.app, &b.token_id, ends).await.expect("struck again");
    assert_eq!((again.from, again.to, again.strikes), (BotStanding::Suspended, BotStanding::Suspended, 2));
    assert_eq!(signals(&again.reasons), vec![ConductSignal::GameMalformed]);
    assert_eq!(row_of(&b).await.reasons, again.reasons);
}

// ---- R9757000: which rate-limit refusals a token's hour counts ----

/// Another of the owner's tokens, with `scopes`, and its id.
pub(crate) async fn another_token(b: &Bench, scopes: &[&str]) -> (String, String) {
    let token = mint_bot(&b.app, &b.owner, scopes).await;
    let id = q!(b.app, bot_tokens_by_hash(&token_hash(&token))).expect("the minted token").id;
    (token, id)
}

/// One request of `token`'s: its status.
async fn ask(b: &Bench, token: &str) -> u16 {
    bot_call(&b.app, "GET", "/api/bot/v1/me", token, json!(null), None).await.0
}

/// The refusals `token_id` has counted and not yet flushed, taken.
pub(crate) fn refused(b: &Bench, token_id: &str) -> usize {
    let rows = b.app.bot_tally.take(token_id);
    usize::try_from(rows.iter().map(|row| row.refusals).sum::<i32>()).expect("a count")
}

/// The owner's browser spends what is left of the account's budget.
pub(crate) async fn owner_spends_the_account(b: &Bench) {
    for _ in 0..=API_REQUESTS_PER_MINUTE {
        let (status, body) = api(&b.app, "GET", "/api/account/bots", &b.owner.token, json!(null)).await;
        if status == 429 {
            return;
        }
        assert_eq!(status, 200, "{body}");
    }
    panic!("the account's budget never ran out");
}

#[tokio::test(start_paused = true)]
async fn r9757000_an_account_refusal_inside_the_tokens_allowance_is_not_counted() {
    let b = bench().await;
    let (busy, _) = another_token(&b, PLAY).await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        assert_eq!(ask(&b, &busy).await, 200);
    }
    owner_spends_the_account(&b).await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        assert_eq!(ask(&b, &b.token).await, 429);
    }
    assert_eq!(refused(&b, &b.token_id), 0);
    // One past its own allowance is its own, though the account's limit answers it.
    assert_eq!(ask(&b, &b.token).await, 429);
    assert_eq!(refused(&b, &b.token_id), 1);
}

#[tokio::test(start_paused = true)]
async fn r9757000_a_token_past_its_own_allowance_has_each_refusal_counted() {
    let b = bench().await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        assert_eq!(ask(&b, &b.token).await, 200);
    }
    for _ in 0..5 {
        assert_eq!(ask(&b, &b.token).await, 429);
    }
    assert_eq!(refused(&b, &b.token_id), 5);
}

#[tokio::test(start_paused = true)]
async fn r9757000_the_tokens_own_limiter_always_counts() {
    let half = Duration::from_millis(u64::try_from(API_RATE_WINDOW_MS).expect("a window") / 2);
    let past_half = half + Duration::from_millis(1);
    let b = bench().await;
    owner_spends_the_account(&b).await;
    tokio::time::advance(half).await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        assert_eq!(ask(&b, &b.token).await, 429);
    }
    assert_eq!(refused(&b, &b.token_id), 0);
    // The account has room again. The window of what the token asked is still full of the refused requests,
    // so these granted ones are not recorded in it.
    tokio::time::advance(past_half).await;
    for _ in 0..BOT_REQUESTS_PER_MINUTE {
        assert_eq!(ask(&b, &b.token).await, 200);
    }
    // That window is empty now, and the token's own budget is still spent.
    tokio::time::advance(past_half).await;
    assert_eq!(ask(&b, &b.token).await, 429);
    assert_eq!(refused(&b, &b.token_id), 1);
}

#[tokio::test(start_paused = true)]
async fn r9757000_three_tokens_flooding_together_are_each_counted() {
    let b = bench().await;
    let tokens =
        [(b.token.clone(), b.token_id.clone()), another_token(&b, PLAY).await, another_token(&b, PLAY).await];
    let over = usize::try_from(BOT_HOUR_REFUSALS_MAX).expect("a max");
    let mut granted = [0_usize; 3];
    for _ in 0..BOT_REQUESTS_PER_MINUTE + over + 1 {
        for (granted, (token, _)) in granted.iter_mut().zip(&tokens) {
            if ask(&b, token).await == 200 {
                *granted += 1;
            }
        }
    }
    for (granted, (_, token_id)) in granted.into_iter().zip(&tokens) {
        assert!(granted < BOT_REQUESTS_PER_MINUTE, "the account's limit, not its own, refused it: {granted}");
        let counted = refused(&b, token_id);
        assert!(counted > over, "past the hour's limit: {counted}");
    }
}

#[tokio::test(start_paused = true)]
async fn r9757000_a_missing_scope_still_counts_once() {
    let b = bench().await;
    let (token, token_id) = another_token(&b, &["play:ranked"]).await;
    assert_eq!(ask(&b, &token).await, 403);
    assert_eq!(refused(&b, &token_id), 1);
}
