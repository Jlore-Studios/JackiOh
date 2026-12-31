//! The retention purge (`crates/server/src/api/retention.rs`): which cutoffs it hands the store
//! (docs/v0.3.0/SURFACE.md §11.2). What the store then deletes is asserted in `tests/store/contract.rs`.

use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::wire::GameRecord;
use jackioh_run::puzzle::Tier;
use jackioh_server::api::retention::{
    BotStepPurged, DevicesPurged, purge_bot_records, purge_device_accounts, purge_expired, purge_puzzle_logs,
    purge_shares, purge_tickets, run_purge, sweep_lobbies,
};
use jackioh_server::app::{App, now_ms};
use jackioh_server::battlegrounds::puzzles::BgAttemptRow;
use jackioh_server::config::{
    CODE_ATTEMPT_RETENTION_DAYS, DEVICE_ACCOUNT_UNUSED_DAYS, GAME_RECORD_RAW_RETENTION_DAYS,
    IDEMPOTENCY_KEY_TTL_HOURS, MATCH_ACTION_RETENTION_DAYS, MS_PER_SECOND, PLAY_TELEMETRY_RETENTION_DAYS,
    PUZZLE_LOG_RETENTION_DAYS, QUEUE_TICKET_CANCELLED_KEEP_SECONDS,
};
use jackioh_server::db::store::{CodeAttempt, MatchActionRow, MatchRow, MatchSignalRow, ReplayShare};
use jackioh_server::device_accounts::store::DeviceAccount;
use jackioh_server::economy::idempotency::sweep_expired;
use jackioh_server::economy::store::IdempotencyRow;
use jackioh_server::lobby::store::Lobby;
use jackioh_server::puzzles::{AttemptMode, AttemptRow};
use jackioh_server::seats::Seat;
use jackioh_shared::bot_conduct::BotStanding;

use crate::api::bot_arena::{Owner, bench, enqueue, set_standing};
use crate::support::bg_puzzles::bg_seed;
use crate::support::common::bot_call;
use crate::support::deps::{call, record_logs, test_app};
use crate::support::puzzles::{line_of, seed};
use crate::support::store::{account, advance, fake_lock, from, q, to_json, uuid};

const DAY_MS: i64 = 86_400_000;
const HOUR_MS: i64 = 3_600_000;
const MINUTE_MS: i64 = 60_000;

fn finished_match(id: &str, finished_at: Option<i64>) -> MatchRow {
    from(json!({
        "id": id,
        "seed": "seed",
        "players": ["p1", "p2"],
        "decks": [[], []],
        "catalogVersion": "test-1",
        "ranked": false,
        "status": if finished_at.is_none() { "live" } else { "finished" },
        "createdAt": 0,
        "finishedAt": finished_at,
        "clocks": { "turnDeadline": null, "promptDeadline": null, "graceDeadline": { "p1": null, "p2": null }, "ceilingAt": 0 },
    }))
}

/// One private lobby row (SPEC §9.5, §13.9, R3730004).
fn lobby(code: &str, host: &str, at: i64, expires_at: i64) -> Lobby {
    from(json!({
        "code": code,
        "host": host,
        "guest": null,
        "settings": { "format": "duel", "mode": "bo1" },
        "hostPick": null,
        "guestPick": null,
        "hostReady": false,
        "guestReady": false,
        "rev": 0,
        "catalogVersion": "test-1",
        "createdAt": at,
        "expiresAt": expires_at,
        "matchId": null,
        "seriesId": null,
        "startedAt": null,
    }))
}

fn action_row(match_id: &str) -> MatchActionRow {
    from(
        json!({ "matchId": match_id, "seq": 1, "action": { "type": "endTurn", "playerId": "p1", "nonce": "n" }, "at": 0 }),
    )
}

fn signals_row(match_id: &str) -> MatchSignalRow {
    from(json!({
        "matchId": match_id,
        "seat": "p1",
        "drawOffers": 0,
        "drawAccepted": false,
        "rematchOffered": false,
        "rematchAccepted": false,
        "timeouts": 0,
        "pilot": "human",
    }))
}

fn game_record(id: &str) -> GameRecord {
    from(json!({
        "id": id,
        "source": "live",
        "mode": "bo1",
        "patch": "v0.1.1",
        "pilots": { "p1": "human", "p2": "human" },
        "game": {
            "first": "p1",
            "winner": "p1",
            "reason": "hero-death",
            "turns": 5,
            "seats": {
                "p1": { "deck": ["a"], "opening": [], "drawn": [], "played": [] },
                "p2": { "deck": ["b"], "opening": [], "drawn": [], "played": [] }
            }
        }
    }))
}

async fn log_attempt(app: &App, ip_hash: &str, at: i64) {
    let attempt: CodeAttempt = from(
        json!({ "profileId": null, "ipHash": ip_hash, "result": "rejected", "reason": "missing", "at": at }),
    );
    let mut t = app.db.begin(None).await.expect("begin");
    t.codes_log_attempt(&attempt).await.expect("codes.logAttempt");
    t.commit().await.expect("commit");
}

async fn holds_ticket(app: &App, ticket_id: &str) -> bool {
    let mut tx = app.db.begin(None).await.expect("begin");
    let held = tx.tickets_get(ticket_id).await.expect("tickets.get").is_some();
    tx.commit().await.expect("commit");
    held
}

/// One stored solve, made at `at`, of a seeded puzzle by a new account.
async fn attempt_made(app: &std::sync::Arc<App>, n: u32, id: &str, at: i64) -> AttemptRow {
    let who = account(app, n, "Solver").await;
    let row = seed(app, id, Tier::Easy, 950.0).await;
    let attempt = AttemptRow {
        id: uuid(n),
        profile_id: who.id,
        puzzle_id: id.to_string(),
        mode: AttemptMode::Infinite,
        rated: true,
        solved: true,
        counted: true,
        solution_seen: false,
        log: line_of(&row.puzzle),
        client_ms: 5_000,
        at,
        rush_run: None,
    };
    assert!(!attempt.log.is_empty());
    fake_lock(app).await.tables.puzzles.attempts.push(attempt.clone());
    attempt
}

mod the_retention_purge {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn asks_the_store_for_the_cutoffs_config_ts_names_counted_back_from_now() {
        // The store has no spy seam, so the cutoffs are pinned from outside: a row exactly at each is kept
        // and one a millisecond older is purged.
        let app = test_app().await;
        let now = now_ms();
        let code_attempts_before = now - CODE_ATTEMPT_RETENTION_DAYS * DAY_MS;
        let match_actions_ended_before = now - MATCH_ACTION_RETENTION_DAYS * DAY_MS;
        let play_telemetry_ended_before = now - PLAY_TELEMETRY_RETENTION_DAYS * DAY_MS;

        log_attempt(&app, "at-cutoff", code_attempts_before).await;
        log_attempt(&app, "past-cutoff", code_attempts_before - 1).await;
        {
            let mut data = fake_lock(&app).await;
            data.tables.matches.push(finished_match("m-at-cutoff", Some(match_actions_ended_before)));
            data.tables.matches.push(finished_match("m-past-cutoff", Some(match_actions_ended_before - 1)));
            for match_id in ["m-at-cutoff", "m-past-cutoff"] {
                data.tables.match_actions.push(action_row(match_id));
            }
            // R1442: the play telemetry's own cutoff, on matches with no log left.
            data.tables.matches.push(finished_match("t-at-cutoff", Some(play_telemetry_ended_before)));
            data.tables.matches.push(finished_match("t-past-cutoff", Some(play_telemetry_ended_before - 1)));
            for match_id in ["t-at-cutoff", "t-past-cutoff"] {
                data.tables.match_signals.push(signals_row(match_id));
            }
        }
        // R1044001: a game record's detail has its own cutoff.
        let game_records_recorded_before = now - GAME_RECORD_RAW_RETENTION_DAYS * DAY_MS;
        for (id, recorded_at) in [
            ("g-at-cutoff", game_records_recorded_before),
            ("g-past-cutoff", game_records_recorded_before - 1),
        ] {
            let mut t = app.db.begin(None).await.expect("begin");
            assert!(t.game_records_insert(&game_record(id)).await.expect("gameRecords.insert"));
            t.commit().await.expect("commit");
            fake_lock(&app).await.tables.game_record_ledger[id].recorded_at = recorded_at;
        }

        let purged = purge_expired(&app).await.expect("purgeExpired");
        assert_eq!(
            to_json(&purged),
            json!({ "codeAttempts": 1, "matchActions": 1, "playTelemetry": 1, "gameRecords": 1 })
        );
        let data = fake_lock(&app).await;
        let attempts: Vec<String> = data.tables.attempts.iter().map(|row| row.ip_hash.clone()).collect();
        assert_eq!(attempts, vec!["at-cutoff".to_string()]);
        let actions: Vec<String> = data.tables.match_actions.iter().map(|row| row.match_id.clone()).collect();
        assert_eq!(actions, vec!["m-at-cutoff".to_string()]);
        let signals: Vec<String> = data.tables.match_signals.iter().map(|row| row.match_id.clone()).collect();
        assert_eq!(signals, vec!["t-at-cutoff".to_string()]);
        let records: Vec<String> = data.tables.game_records.iter().map(|row| row.id.clone()).collect();
        assert_eq!(records, vec!["g-at-cutoff".to_string()]);
        assert!(data.tables.game_record_ledger.contains_key("g-past-cutoff"));
    }

    #[tokio::test(start_paused = true)]
    async fn deletes_old_attempts_and_the_logs_of_long_finished_matches_and_keeps_the_rest() {
        let app = test_app().await;
        let now = now_ms();
        let at = |days: i64| now - days * DAY_MS;
        let code_days = CODE_ATTEMPT_RETENTION_DAYS;
        let match_days = MATCH_ACTION_RETENTION_DAYS;
        for (ip_hash, days) in [("old", code_days + 1), ("recent", code_days - 1)] {
            log_attempt(&app, ip_hash, at(days)).await;
        }
        {
            let mut data = fake_lock(&app).await;
            data.tables.matches.push(finished_match("m-old", Some(at(match_days + 1))));
            data.tables.matches.push(finished_match("m-recent", Some(at(match_days - 1))));
            data.tables.matches.push(finished_match("m-live", None));
            for match_id in ["m-old", "m-recent", "m-live"] {
                data.tables.match_actions.push(action_row(match_id));
            }
        }

        let purged = purge_expired(&app).await.expect("purgeExpired");
        assert_eq!(
            to_json(&purged),
            json!({ "codeAttempts": 1, "matchActions": 1, "playTelemetry": 0, "gameRecords": 0 })
        );
        let data = fake_lock(&app).await;
        let attempts: Vec<String> = data.tables.attempts.iter().map(|row| row.ip_hash.clone()).collect();
        assert_eq!(attempts, vec!["recent".to_string()]);
        let actions: Vec<String> = data.tables.match_actions.iter().map(|row| row.match_id.clone()).collect();
        assert_eq!(actions, vec!["m-recent".to_string(), "m-live".to_string()]);
    }

    #[tokio::test(start_paused = true)]
    async fn r2124000_the_sweep_takes_keys_past_their_ttl_and_keeps_the_rest() {
        let app = test_app().await;
        let cutoff = now_ms() - IDEMPOTENCY_KEY_TTL_HOURS * HOUR_MS;
        let mut t = app.db.begin(None).await.expect("begin");
        for (n, created_at) in [(1, cutoff - 1), (2, cutoff), (3, cutoff + MINUTE_MS)] {
            let row: IdempotencyRow = from(json!({
                "profileId": "p1", "key": format!("00000000-0000-4000-8000-00000212440{n}"),
                "route": "/api/packs/buy", "bodyHash": "ab".repeat(32), "status": 200,
                "body": { "pack": "Core", "jlore": 0, "unopened": n }, "createdAt": created_at,
            }));
            t.economy_idempotency_put(&row).await.expect("economy.idempotencyKeys.put");
        }
        t.commit().await.expect("commit");

        assert_eq!(sweep_expired(&app).await.expect("the sweep"), 1);
        let kept: Vec<i64> =
            fake_lock(&app).await.tables.economy.idempotency_keys.iter().map(|row| row.created_at).collect();
        assert_eq!(kept, vec![cutoff, cutoff + MINUTE_MS]);
        assert_eq!(sweep_expired(&app).await.expect("the sweep again"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn sweep_lobbies_reaps_expired_lobbies_started_or_not_and_keeps_live_ones() {
        let app = test_app().await;
        let now = now_ms();
        let host = account(&app, 41, "Ana").await;
        let guest = account(&app, 42, "Bo").await;
        {
            let mut tx = app.db.begin(None).await.expect("begin");
            tx.lobbies_create(&lobby("LOBBYA", &host.id, now - 900_000, now - 1))
                .await
                .expect("lobbies.create expired");
            tx.lobbies_create(&lobby("LOBBYB", &host.id, now, now + 900_000))
                .await
                .expect("lobbies.create live");
            tx.lobbies_create(&lobby("LOBBCC", &host.id, now - 900_000, now + 900_000))
                .await
                .expect("lobbies.create started");
            // The fake's `lobbies_create` drops `started_at`/`match_id`, so a started row is created live
            // then marked started.
            let mut started = lobby("LOBBCC", &host.id, now - 900_000, now + 900_000);
            started.guest = Some(guest.id.clone());
            started.rev = 1;
            started.started_at = Some(now - 600_000);
            started.expires_at = now - 1;
            started.match_id = Some(uuid(43));
            assert!(tx.lobbies_update(&started, 0).await.expect("lobbies.update started"));
            tx.commit().await.expect("commit");
        }

        assert_eq!(sweep_lobbies(&app).await.expect("the lobby sweep"), 2);
        let mut tx = app.db.begin(None).await.expect("begin");
        assert_eq!(
            tx.lobbies_get("LOBBYA").await.expect("lobbies.get"),
            None,
            "an expired unstarted lobby is gone"
        );
        assert!(
            tx.lobbies_get("LOBBYB").await.expect("lobbies.get").is_some(),
            "an unexpired lobby is untouched"
        );
        assert_eq!(
            tx.lobbies_get("LOBBCC").await.expect("lobbies.get"),
            None,
            "an expired started lobby is gone with the sweep"
        );
        tx.commit().await.expect("commit");
    }

    #[tokio::test(start_paused = true)]
    async fn sweep_lobbies_leaves_a_live_games_current_match_alone() {
        let app = test_app().await;
        let now = now_ms();
        let host = account(&app, 41, "Ana").await;
        {
            let mut tx = app.db.begin(None).await.expect("begin");
            tx.lobbies_create(&lobby("LOBBXD", &host.id, now - 900_000, now - 1))
                .await
                .expect("lobbies.create expired");
            tx.profiles_set_in_match(&host.id, Some("match-1")).await.expect("profiles.setInMatch");
            tx.commit().await.expect("commit");
        }

        assert_eq!(sweep_lobbies(&app).await.expect("the lobby sweep"), 1);
        let mut tx = app.db.begin(None).await.expect("begin");
        assert_eq!(
            tx.lobbies_get("LOBBXD").await.expect("lobbies.get"),
            None,
            "the expired lobby row is gone"
        );
        tx.commit().await.expect("commit");
        let (status, _, body) = call(&app, "GET", "/api/auth/me", Some(&host.token), Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["currentMatchId"],
            json!("match-1"),
            "the reaped lobby's live member still reaches it"
        );
    }

    /// R4390001: the share step deletes a share whose match's log the purge took, and keeps one whose log
    /// is held. It reads no clock.
    #[tokio::test(start_paused = true)]
    async fn r4390001_the_share_step_takes_a_share_whose_log_the_purge_took_and_keeps_one_whose_log_is_held()
    {
        let app = test_app().await;
        let now = now_ms();
        {
            let mut data = fake_lock(&app).await;
            data.tables
                .matches
                .push(finished_match("m-old", Some(now - (MATCH_ACTION_RETENTION_DAYS + 1) * DAY_MS)));
            data.tables.matches.push(finished_match("m-recent", Some(now - DAY_MS)));
            for match_id in ["m-old", "m-recent"] {
                data.tables.match_actions.push(action_row(match_id));
                data.tables.replay_shares.push(from::<ReplayShare>(json!({
                    "matchId": match_id, "sharer": "p1", "friend": "p2", "createdAt": now,
                })));
            }
        }

        assert_eq!(purge_shares(&app).await.expect("the share step"), 0);
        assert_eq!(purge_expired(&app).await.expect("purgeExpired").match_actions, 1);
        assert_eq!(purge_shares(&app).await.expect("the share step"), 1);
        let shared: Vec<String> =
            fake_lock(&app).await.tables.replay_shares.iter().map(|row| row.match_id.clone()).collect();
        assert_eq!(shared, vec!["m-recent".to_string()]);
        assert_eq!(purge_shares(&app).await.expect("the share step"), 0);
    }

    /// R4446000: the ticket step deletes a ticket `DELETE /api/queue` cancelled once it was enqueued more
    /// than `QUEUE_TICKET_CANCELLED_KEEP_SECONDS` ago, and not before.
    #[tokio::test(start_paused = true)]
    async fn r4446000_the_ticket_step_takes_a_ticket_left_by_delete_queue_once_past_its_keep_and_the_account_queues_again()
     {
        let app = test_app().await;
        let ana = account(&app, 61, "Ana").await;
        let body = json!({ "mode": "random" });

        let (status, _, queued) = call(&app, "POST", "/api/queue", Some(&ana.token), body.clone()).await;
        assert_eq!(status, 200);
        assert_eq!(queued["status"], json!("open"));
        let ticket_id = queued["ticketId"].as_str().expect("a ticket id").to_string();
        let (status, _, left) = call(&app, "DELETE", "/api/queue", Some(&ana.token), Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(left["cancelled"], json!(true));

        assert_eq!(purge_tickets(&app).await.expect("the ticket step"), 0);
        assert!(holds_ticket(&app, &ticket_id).await, "a ticket just cancelled stays");

        advance(QUEUE_TICKET_CANCELLED_KEEP_SECONDS * MS_PER_SECOND - MS_PER_SECOND).await;
        assert_eq!(purge_tickets(&app).await.expect("the ticket step"), 0);
        assert!(holds_ticket(&app, &ticket_id).await, "a ticket a second inside its keep stays");

        advance(2 * MS_PER_SECOND).await;
        assert_eq!(purge_tickets(&app).await.expect("the ticket step"), 1);
        assert!(!holds_ticket(&app, &ticket_id).await, "a ticket past its keep is gone");
        assert_eq!(purge_tickets(&app).await.expect("the ticket step"), 0);

        let (status, _, second) = call(&app, "POST", "/api/queue", Some(&ana.token), body.clone()).await;
        assert_eq!(status, 200);
        assert_eq!(second["status"], json!("open"));
        let (status, _, _) = call(&app, "DELETE", "/api/queue", Some(&ana.token), Value::Null).await;
        assert_eq!(status, 200);
        let (status, _, third) = call(&app, "POST", "/api/queue", Some(&ana.token), body).await;
        assert_eq!(status, 200);
        assert_eq!(third["status"], json!("open"));
        assert!(
            holds_ticket(&app, second["ticketId"].as_str().expect("a ticket id")).await,
            "the ticket cancelled just now stays"
        );
        assert!(holds_ticket(&app, third["ticketId"].as_str().expect("a ticket id")).await);
    }

    /// R7865001: the bot step deletes a token's conduct rows past `BOT_CONDUCT_RETENTION_DAYS` and its hour
    /// rows past `BOT_HOUR_COUNTS_RETENTION_DAYS`, keeps the rest while the token's row is held, revoked or
    /// not, and takes the rest at its next pass once the account, and so the token's row, is deleted.
    #[tokio::test(start_paused = true)]
    async fn r7865001_the_bot_step_takes_old_conduct_and_hour_rows_and_the_rest_once_the_account_is_deleted()
    {
        use jackioh_server::bot_api::store::{BotConductRow, BotHourCountsRow, BotRecordsPurged};
        use jackioh_server::config::{BOT_CONDUCT_RETENTION_DAYS, BOT_HOUR_COUNTS_RETENTION_DAYS};

        let (app, owner) = crate::support::common::bot_app().await;
        crate::support::common::mint_bot(&app, &owner, &["account:read"]).await;
        advance(BOT_CONDUCT_RETENTION_DAYS * DAY_MS + DAY_MS).await;
        let now = now_ms();
        let conduct_cutoff = now - BOT_CONDUCT_RETENTION_DAYS * DAY_MS;
        let hour_cutoff = now - BOT_HOUR_COUNTS_RETENTION_DAYS * DAY_MS;
        {
            let mut data = fake_lock(&app).await;
            let token_id = data.tables.bot_tokens[0].id.clone();
            for (match_id, recorded_at) in
                [("c-at-cutoff", conduct_cutoff), ("c-past-cutoff", conduct_cutoff - 1)]
            {
                data.tables.bot_conduct.push(BotConductRow {
                    match_id: match_id.to_string(),
                    seat: jackioh_engine::PlayerId::P1,
                    token_id: token_id.clone(),
                    refused: 0,
                    too_fast: 0,
                    expired: 0,
                    malformed: 0,
                    recorded_at,
                    actions_sent: 1,
                    turns: 1,
                    clock_turns: 0,
                    idle_turns: 0,
                    ending: Some(jackioh_shared::bot_conduct::GameEnding::Loss),
                    ended_turn: Some(1),
                    vs_person: false,
                    objected: false,
                });
            }
            for hour_start in [hour_cutoff, hour_cutoff - 1] {
                data.tables.bot_hour_counts.push(BotHourCountsRow {
                    token_id: token_id.clone(),
                    hour_start,
                    refusals: 1,
                    queue_churn: 0,
                });
            }
        }

        let purged = purge_bot_records(&app).await.expect("the bot step");
        assert_eq!(purged.records, BotRecordsPurged { conduct: 1, hours: 1 });
        {
            let data = fake_lock(&app).await;
            let kept: Vec<&str> = data.tables.bot_conduct.iter().map(|row| row.match_id.as_str()).collect();
            assert_eq!(kept, ["c-at-cutoff"]);
            let hours: Vec<i64> = data.tables.bot_hour_counts.iter().map(|row| row.hour_start).collect();
            assert_eq!(hours, [hour_cutoff]);
        }
        assert_eq!(purge_bot_records(&app).await.expect("the bot step"), BotStepPurged::default());

        crate::support::common::api_expect(204, &app, "DELETE", "/api/account", &owner.token, Value::Null)
            .await;
        assert!(fake_lock(&app).await.tables.bot_tokens.is_empty(), "the token goes with its account");
        let purged = purge_bot_records(&app).await.expect("the bot step");
        assert_eq!(purged.records, BotRecordsPurged { conduct: 1, hours: 1 });
        let data = fake_lock(&app).await;
        assert!(data.tables.bot_conduct.is_empty() && data.tables.bot_hour_counts.is_empty());
    }

    /// A token that queued for the arena and left twice; the two tickets' ids, older first.
    async fn queued_and_left_twice() -> (std::sync::Arc<App>, Owner, [String; 2]) {
        let (app, o) = bench().await;
        set_standing(&app, &o.token_id, BotStanding::Good).await;
        let mut ids = [String::new(), String::new()];
        for held in &mut ids {
            let (status, body) = enqueue(&app, &o).await;
            assert_eq!(status, 200, "{body}");
            *held = body["ticketId"].as_str().expect("a ticket id").to_string();
            let (status, _, body) =
                bot_call(&app, "DELETE", "/api/bot/v1/arena/queue", &o.token, Value::Null, None).await;
            assert_eq!(status, 200, "{body}");
            advance(MS_PER_SECOND).await;
        }
        (app, o, ids)
    }

    /// The arena tickets held, each its id and whether it holds an address hash.
    async fn arena_tickets(app: &App) -> Vec<(String, bool)> {
        let data = fake_lock(app).await;
        data.tables.bot_arena_tickets.iter().map(|row| (row.id.clone(), row.ip_hash.is_some())).collect()
    }

    async fn queue_answer(app: &std::sync::Arc<App>, o: &Owner) -> Value {
        let (status, _, body) =
            bot_call(app, "GET", "/api/bot/v1/arena/queue", &o.token, Value::Null, None).await;
        assert_eq!(status, 200, "{body}");
        body
    }

    /// R8776000: the bot step deletes a closed arena ticket past `QUEUE_TICKET_CANCELLED_KEEP_SECONDS` once
    /// its token has a newer one, keeps the newest without its address hash, and `GET` answers the same.
    #[tokio::test(start_paused = true)]
    async fn r8776000_the_bot_step_deletes_old_arena_tickets_and_the_queue_answers_the_same() {
        let (app, o, [older, newer]) = queued_and_left_twice().await;
        let before = queue_answer(&app, &o).await;

        assert_eq!(purge_bot_records(&app).await.expect("the bot step"), BotStepPurged::default());
        assert_eq!(arena_tickets(&app).await, [(older, true), (newer.clone(), true)]);

        advance(QUEUE_TICKET_CANCELLED_KEEP_SECONDS * MS_PER_SECOND).await;
        let purged = purge_bot_records(&app).await.expect("the bot step");
        assert_eq!((purged.tickets, purged.addresses), (1, 1));
        assert_eq!(arena_tickets(&app).await, [(newer, false)]);
        assert_eq!(queue_answer(&app, &o).await, before);
        assert_eq!(purge_bot_records(&app).await.expect("the bot step"), BotStepPurged::default());
    }

    /// R8776000: the hourly loop logs the tickets and addresses the bot step took beside its rows.
    #[tokio::test(start_paused = true)]
    async fn r8776000_the_purge_loop_logs_the_tickets_and_addresses_it_took() {
        let logs = record_logs();
        let (app, o, _) = queued_and_left_twice().await;
        // An hour row of a token long gone: the step's other counts are not zero either.
        fake_lock(&app).await.tables.bot_hour_counts.push(jackioh_server::bot_api::store::BotHourCountsRow {
            token_id: o.token_id.clone(),
            hour_start: 0,
            refusals: 1,
            queue_churn: 0,
        });
        advance(QUEUE_TICKET_CANCELLED_KEEP_SECONDS * MS_PER_SECOND).await;

        let purge = tokio::spawn(run_purge(app.clone()));
        for _ in 0..500 {
            if !logs.named("bots.purged").is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        purge.abort();

        let purged = logs.named("bots.purged");
        assert_eq!(purged.len(), 1);
        assert_eq!(purged[0].data["data"], json!({ "conduct": 0, "hours": 1, "tickets": 1, "addresses": 1 }));
    }

    /// R9094000: the puzzle step empties the log of an attempt past `PUZZLE_LOG_RETENTION_DAYS`, keeps the
    /// rest of its row, and keeps the log of one inside it.
    #[tokio::test(start_paused = true)]
    async fn r9094000_the_puzzle_step_empties_a_log_past_its_window_and_keeps_one_inside_it() {
        let app = test_app().await;
        let window = PUZZLE_LOG_RETENTION_DAYS * DAY_MS;
        let mut old = attempt_made(&app, 63, "puzzle-old", now_ms() - window - MINUTE_MS).await;
        let kept = attempt_made(&app, 64, "puzzle-kept", now_ms() - window + MINUTE_MS).await;

        assert_eq!(purge_puzzle_logs(&app).await.expect("the puzzle step"), 1);
        old.log.clear();
        assert_eq!(fake_lock(&app).await.tables.puzzles.attempts, [old, kept]);
        assert_eq!(purge_puzzle_logs(&app).await.expect("the puzzle step"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r9094000_the_purge_loop_runs_the_puzzle_step_and_logs_what_it_took() {
        let logs = record_logs();
        let app = test_app().await;
        attempt_made(&app, 65, "puzzle-old", now_ms() - (PUZZLE_LOG_RETENTION_DAYS + 1) * DAY_MS).await;

        let purge = tokio::spawn(run_purge(app.clone()));
        for _ in 0..500 {
            if !logs.named("puzzles.logs.purged").is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        purge.abort();

        let purged = logs.named("puzzles.logs.purged");
        assert_eq!(purged.len(), 1);
        assert_eq!(purged[0].data["data"], json!({ "attempts": 1 }));
        assert!(fake_lock(&app).await.tables.puzzles.attempts[0].log.is_empty());
    }

    /// R9973002: the same step empties a Battlegrounds attempt's log, by the same window.
    #[tokio::test(start_paused = true)]
    async fn r9973002_the_puzzle_step_empties_a_battlegrounds_log_past_its_window_too() {
        let app = test_app().await;
        let who = account(&app, 66, "Solver").await;
        let row = bg_seed(&app, Tier::Easy, 950.0).await;
        let window = PUZZLE_LOG_RETENTION_DAYS * DAY_MS;
        let attempt = |n: u32, at: i64| BgAttemptRow {
            id: uuid(n),
            profile_id: who.id.clone(),
            puzzle_id: row.id.clone(),
            rated: false,
            solved: true,
            counted: false,
            solution_seen: false,
            log: row.solution.clone(),
            client_ms: 5_000,
            at,
        };
        let mut old = attempt(67, now_ms() - window - MINUTE_MS);
        let kept = attempt(68, now_ms() - window + MINUTE_MS);
        assert!(!old.log.is_empty());
        fake_lock(&app).await.tables.battlegrounds.puzzles.attempts.extend([old.clone(), kept.clone()]);

        assert_eq!(purge_puzzle_logs(&app).await.expect("the puzzle step"), 1);
        old.log.clear();
        assert_eq!(fake_lock(&app).await.tables.battlegrounds.puzzles.attempts, [old, kept]);
    }

    /// A device account last used at `at`, its id answered.
    async fn device_used(app: &App, n: u32, at: i64) -> String {
        let row = DeviceAccount {
            profile_id: uuid(n),
            key_hash: format!("{n:064x}"),
            created_at: at,
            last_used_at: at,
        };
        q!(app, device_accounts_create(&row)).id
    }

    #[tokio::test(start_paused = true)]
    async fn r10417004_an_account_unused_for_thirty_days_goes_with_its_rating() {
        let app = test_app().await;
        let cutoff = now_ms() - DEVICE_ACCOUNT_UNUSED_DAYS * DAY_MS;
        let gone = device_used(&app, 801, cutoff - MINUTE_MS).await;
        let playing = device_used(&app, 802, cutoff - MINUTE_MS).await;
        let used = device_used(&app, 803, cutoff + MINUTE_MS).await;
        let person = account(&app, 1, "Player").await;
        q!(app, consent_record_age(&gone, 13, cutoff));
        app.seats
            .reserve(&[playing.as_str()], Seat::Match("a-long-game".to_string()))
            .expect("a free seat")
            .commit();

        let took = purge_device_accounts(&app).await.expect("the device step");
        assert_eq!(took, DevicesPurged { deleted: 1, refused: 0 });
        assert!(q!(app, profiles_get_by_id(&gone)).is_none(), "its rating is on the profile");
        assert_eq!(q!(app, consent_get(&gone)).age_min, None);
        for kept in [&playing, &used, &person.id] {
            assert!(q!(app, profiles_get_by_id(kept)).is_some(), "{kept}");
        }

        app.seats.end_game(&playing, "a-long-game");
        assert_eq!(purge_device_accounts(&app).await.expect("the device step").deleted, 1);
        assert_eq!(purge_device_accounts(&app).await.expect("the device step"), DevicesPurged::default());
        let left: Vec<String> =
            fake_lock(&app).await.tables.device_accounts.iter().map(|row| row.profile_id.clone()).collect();
        assert_eq!(left, [used]);
    }

    /// One used between the pass's list and its delete is kept.
    #[tokio::test(start_paused = true)]
    async fn r10417004_an_account_used_since_the_list_was_read_stays() {
        let app = test_app().await;
        let cutoff = now_ms() - DEVICE_ACCOUNT_UNUSED_DAYS * DAY_MS;
        let id = device_used(&app, 801, cutoff - MINUTE_MS).await;
        assert_eq!(q!(app, device_accounts_unused(cutoff)), std::slice::from_ref(&id));
        assert!(q!(app, device_accounts_touch(&id, now_ms())));
        assert!(!q!(app, device_accounts_delete_unused(&id, cutoff)));
        assert!(q!(app, profiles_get_by_id(&id)).is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn r10417004_the_purge_loop_runs_the_device_step_and_logs_what_it_took() {
        let logs = record_logs();
        let app = test_app().await;
        device_used(&app, 801, now_ms() - (DEVICE_ACCOUNT_UNUSED_DAYS + 1) * DAY_MS).await;
        let purge = tokio::spawn(run_purge(app.clone()));
        for _ in 0..500 {
            if !logs.named("device_accounts.purged").is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        purge.abort();
        let purged = logs.named("device_accounts.purged");
        assert_eq!(purged.len(), 1);
        assert_eq!(purged[0].data["data"], json!({ "accounts": 1, "refused": 0 }));
    }

    #[tokio::test(start_paused = true)]
    async fn r4446000_the_purge_loop_runs_the_ticket_step_and_logs_what_it_took() {
        let logs = record_logs();
        let app = test_app().await;
        let ana = account(&app, 62, "Ana").await;
        let (status, _, queued) =
            call(&app, "POST", "/api/queue", Some(&ana.token), json!({ "mode": "random" })).await;
        assert_eq!(status, 200);
        let ticket_id = queued["ticketId"].as_str().expect("a ticket id").to_string();
        let (status, _, _) = call(&app, "DELETE", "/api/queue", Some(&ana.token), Value::Null).await;
        assert_eq!(status, 200);
        advance(QUEUE_TICKET_CANCELLED_KEEP_SECONDS * MS_PER_SECOND + MS_PER_SECOND).await;

        let purge = tokio::spawn(run_purge(app.clone()));
        for _ in 0..500 {
            if !logs.named("tickets.purged").is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        purge.abort();

        let purged = logs.named("tickets.purged");
        assert_eq!(purged.len(), 1);
        assert_eq!(purged[0].data["data"]["tickets"], json!(1));
        assert!(!holds_ticket(&app, &ticket_id).await);
    }
}
