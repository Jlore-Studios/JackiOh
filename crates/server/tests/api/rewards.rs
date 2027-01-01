//! Finished ladder game Jlore and XP rewards (SPEC §14.8).
//! Rulings: R1302000–R1302005, R1502000 (co-op and rooms), R1483000 (daily cap).

use std::sync::Arc;

use jackioh_engine::wire::{
    DUOS_REASON_CONCEDE, DUOS_REASON_POOL_EMPTIED, DUOS_REASON_VOIDED, DuosOutcome, DuosResult, SHIPPED_SETS,
    SetName, Team, newest_shipped_set,
};
use jackioh_engine::{Action, GameOverReason, PlayerId, Winner};
use serde_json::{Value, json};

use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::actor::protocol::SERVER_NONCE_PREFIX;
use jackioh_server::api::results::{ceiling_draw_input, game_jlore_caps, record_ceiling_draw, record_result};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    JLORE_CONQUEST_LOSS, JLORE_CONQUEST_WIN, JLORE_COOP_LOSS, JLORE_COOP_WIN, JLORE_GAMES_DAILY_CAP,
    JLORE_LADDER_LOSS, JLORE_LADDER_WIN, JLORE_UNRANKED_LOSS, JLORE_UNRANKED_WIN, MATCH_CEILING_MINUTES,
    SET_TRACK_FIRST_LEVEL, SET_TRACK_LEVELS, SET_TRACK_UNLOCK_LEVEL, XP_GAME_CAP,
};
use jackioh_server::db::store::{MatchActionRow, MatchRow, MatchSeat, ProfileStatus, ResultRow, StoreError};
use jackioh_server::duos::store::{DuosActionRow, DuosMatch};
use jackioh_server::duos::{ceiling_draw, duos_game_jlore_caps, finish_match};
use jackioh_server::economy::quests::{QuestGoal, pool, quest_interval_ms};
use jackioh_server::economy::rewards::{self, GameEconomy, GameMode, track_level};
use jackioh_server::economy::store::{
    EconomyLedger, EconomyReason, InventoryEntry, InventoryItem, JloreGrant, JloreReason, QuestChange,
    QuestGrant, SetTrack, TrackGrant,
};
use jackioh_shared::config::VISITOR_GAME_PAYS_FROM_TURN;
use jackioh_shared::economy::fleet::{FleetTrack, fleet_view};
use jackioh_shared::economy::math::total_xp_for_level;
use jackioh_shared::economy::track_rewards::reward_for_level;

use crate::support::common::{api_expect, economy_app, seat_of};
use crate::support::deps::{add_user, call, test_app as built_app};
use crate::support::engine::{fake_deck, install_test_cards};
use crate::support::store::{fake_read, fake_ref, record_calls, store, to_json};

const MINUTE: i64 = 60 * 1000;
/// A minute past the ceiling (R79, R389), whatever it is.
const PAST_CEILING_MS: i64 = (MATCH_CEILING_MINUTES + 1) * MINUTE;
const MATCH_ID: &str = "match-1";
const MATCH_2: &str = "match-2";
const MATCH_3: &str = "match-3";
const A: &str = "profile-a";
const B: &str = "profile-b";

fn game_xp(actions: i64, won: bool) -> i64 {
    jackioh_server::economy::rewards::game_xp(GameMode::Ladder, actions, won)
}

/// The economy on (§14.12), whatever the build's `ECONOMY_LIVE` says (R1310000).
async fn test_app() -> Arc<App> {
    economy_app(true).await
}

/// `test_app()` holds the E2E fixtures (R144), so they go first and tests read only their own rows.
async fn fresh_store(app: &App) {
    fake_ref(app).lock().await.reset();
}

async fn seed_profile(app: &App, input: Value) {
    let _ = fake_ref(app).lock().await.seed_profile(input);
}

fn catalog_version() -> &'static str {
    jackioh_cards::catalog_version()
}

fn seats() -> (MatchSeat, MatchSeat) {
    (seat_of(json!(A), "p1", json!(fake_deck(&[]))), seat_of(json!(B), "p2", json!(fake_deck(&[]))))
}

/// A ranked match between A and B, or a room's when `ranked: false` (R604): the row alone, as a crashed actor
/// leaves it.
async fn scenario_with(match_id: &str, ranked: bool, past_ceiling: bool) -> Arc<App> {
    let app = test_app().await;
    fresh_store(&app).await;
    seed_profile(&app, json!({ "id": A, "rating": 1000.0, "inMatchId": match_id })).await;
    seed_profile(&app, json!({ "id": B, "rating": 1000.0, "inMatchId": match_id })).await;
    create_match(&app, match_id, ranked, past_ceiling).await;
    app
}

async fn create_match(app: &Arc<App>, match_id: &str, ranked: bool, past_ceiling: bool) {
    let (first, second) = seats();
    let started_at = now_ms() - if past_ceiling { PAST_CEILING_MS } else { 0 };
    let row: MatchRow = serde_json::from_value(json!({
        "id": match_id,
        "seed": "seed-1",
        "players": [A, B],
        "decks": [to_json(&first)["deck"], to_json(&second)["deck"]],
        "catalogVersion": catalog_version(),
        "ranked": ranked,
        "status": "live",
        "createdAt": started_at,
        "finishedAt": null,
        "clocks": to_json(&initial_clocks(started_at)),
    }))
    .expect("a MatchRow");
    store!(app, |t| t.matches_create(&row));
}

async fn scenario() -> Arc<App> {
    scenario_with(MATCH_ID, true, false).await
}

async fn record_on(app: &Arc<App>, match_id: &str, outcome: TerminalOutcome) -> ResultRow {
    record_on_at(app, match_id, outcome, now_ms()).await
}

async fn record_on_at(app: &Arc<App>, match_id: &str, outcome: TerminalOutcome, at: i64) -> ResultRow {
    record_result(
        app,
        RecordResultInput {
            match_id: match_id.to_owned(),
            seats: seats(),
            outcome,
            turns: 3,
            at,
            last_boards: None,
            final_hash: None,
            conduct: Vec::new(),
        },
    )
    .await
    .expect("the result is written")
}

/// Runs engine with scripted cards to terminal state, disabling automatic turn end (R345).
fn play(inputs: &[Value]) -> TerminalOutcome {
    let s = jackioh_engine::testkit::scenario(json!({
        "seed": "seed-1",
        "turn": 1,
        "p1": { "hand": ["test-lethal", "test-mutual-lethal"], "mana": 10 },
        "p2": {},
    }));
    let mut state = s.state().clone();
    let mut actions = vec![
        json!({ "type": "setAutoEndTurn", "enabled": false, "playerId": "p1" }),
        json!({ "type": "setAutoEndTurn", "enabled": false, "playerId": "p2" }),
    ];
    actions.extend(inputs.iter().cloned());
    for (n, mut input) in actions.into_iter().enumerate() {
        if let Some(card) = input.get("card").and_then(Value::as_str).map(str::to_owned) {
            let instance_id = s.card(&card).id.clone();
            if let Some(fields) = input.as_object_mut() {
                fields.remove("card");
                fields.insert("instanceId".to_owned(), json!(instance_id));
            }
        }
        input["nonce"] = json!(format!("nonce-{}", n + 1));
        let kind = input["type"].clone();
        let action: Action = serde_json::from_value(input).expect("an Action");
        let result = jackioh_engine::reduce(&state, &action);
        if let Some(error) = result.error {
            panic!("{kind}: {error}");
        }
        state = result.state;
    }
    let Some(result) = state.result else {
        panic!("the scripted game did not end");
    };
    TerminalOutcome { winner: result.winner, reason: result.reason }
}

/// The log rows the hook counts: `inputs` as the actor writes them, nonces `log-<seq>`.
async fn append_log_to(app: &App, match_id: &str, inputs: &[Value]) {
    let rows: Vec<MatchActionRow> = inputs
        .iter()
        .enumerate()
        .map(|(n, input)| {
            let seq = i64::try_from(n).expect("a count") + 1;
            let mut input = input.clone();
            input["nonce"] = json!(format!("log-{seq}"));
            MatchActionRow {
                match_id: match_id.to_owned(),
                seq,
                action: serde_json::from_value(input).expect("an Action"),
                at: now_ms(),
            }
        })
        .collect();
    store!(app, |t| t.matches_append_actions(&rows));
}

fn actions_of(player: &str, n: usize) -> Vec<Value> {
    (0..n).map(|_| json!({ "type": "endTurn", "playerId": player })).collect()
}

async fn jlore_of(app: &App, profile: &str) -> i64 {
    store!(app, |t| t.economy_jlore_get(profile))
}

async fn tracks_of(app: &App, profile: &str) -> Vec<SetTrack> {
    store!(app, |t| t.economy_tracks_get(profile))
}

async fn ledger_of(app: &App, profile: &str) -> EconomyLedger {
    store!(app, |t| t.economy_ledger_get(profile))
}

async fn inventory_of(app: &App, profile: &str) -> Vec<InventoryEntry> {
    store!(app, |t| t.economy_inventory_get(profile))
}

/// What finished games paid this profile (reason `game`), apart from the track levels they reached.
async fn game_jlore_paid(app: &App, profile: &str) -> i64 {
    ledger_of(app, profile)
        .await
        .jlore
        .iter()
        .filter(|grant| grant.reason == JloreReason::Game)
        .map(|grant| grant.delta)
        .sum()
}

fn newest() -> SetName {
    newest_shipped_set()
}

/// The set that unlocks first: the nearest older shipped set to the newest.
fn second_newest() -> SetName {
    SHIPPED_SETS[SHIPPED_SETS.len() - 2]
}

fn track_of(tracks: &[SetTrack], set: SetName) -> Option<SetTrack> {
    tracks.iter().find(|track| track.set_id == set.as_str()).cloned()
}

/// A track row written without the hook (a `dev` setup grant, §14.10), placing the newest track without
/// paying.
async fn grant_track(app: &App, profile: &str, set: SetName, xp: i64, level: i64, claimed: i64) {
    let grant = TrackGrant {
        profile_id: profile.to_string(),
        set_id: set.as_str().to_string(),
        xp,
        levels: level - SET_TRACK_FIRST_LEVEL,
        rewards: claimed,
        reason: EconomyReason::Dev,
        reference: None,
        dev: true,
        at: now_ms(),
    };
    store!(app, |t| t.economy_tracks_grant(&grant));
}

/// Gives `profile` the pool's easiest `goal` quest and keeps the next from falling due mid-game. Answers its
/// id.
async fn hold_quest(app: &App, profile: &str, goal: QuestGoal) -> String {
    store!(app, |t| t.economy_quests_set_next_due(profile, Some(now_ms() + 10 * quest_interval_ms())));
    let quest = pool()
        .iter()
        .filter(|quest| quest.goal == goal)
        .min_by_key(|quest| quest.target)
        .expect("the pool has a quest of the goal");
    let arrived = QuestGrant {
        profile_id: profile.to_owned(),
        quest_id: quest.id.clone(),
        change: QuestChange::Arrived,
        progress: 0,
        reason: EconomyReason::Dev,
        reference: None,
        dev: true,
        at: now_ms(),
    };
    assert!(store!(app, |t| t.economy_quests_change(&arrived)));
    quest.id.clone()
}

async fn quest_progress(app: &App, profile: &str, quest_id: &str) -> i64 {
    store!(app, |t| t.economy_quests_get(profile))
        .held
        .iter()
        .find(|held| held.quest_id == quest_id)
        .map_or(0, |held| held.progress)
}

async fn newest_xp(app: &App, profile: &str) -> i64 {
    track_of(&tracks_of(app, profile).await, newest()).map_or(0, |track| track.xp)
}

// A won and a lost ladder game pay exactly the configured Jlore; XP counts the log's actions
// plus the win bonus, up to the cap.

mod ladder_payout {
    use super::*;

    #[tokio::test]
    async fn won_game_pays_win_jlore_and_actions_plus_bonus_xp() {
        install_test_cards();
        let app = scenario().await;
        let mut log = actions_of("p1", 30);
        log.extend(actions_of("p2", 5));
        append_log_to(&app, MATCH_ID, &log).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        assert_eq!(outcome.winner, Winner::P1);
        let row = to_json(&record_on(&app, MATCH_ID, outcome).await);
        assert_eq!(row["winnerProfileId"], json!(A));

        // Exact configured Jlore; the wallet also holds level 1's track Jlore, which the level tests pin.
        assert_eq!(game_jlore_paid(&app, A).await, i64::from(JLORE_LADDER_WIN));
        assert_eq!(game_jlore_paid(&app, B).await, i64::from(JLORE_LADDER_LOSS));
        assert_eq!(
            track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track").xp,
            game_xp(30, true)
        );
        assert_eq!(
            track_of(&tracks_of(&app, B).await, newest()).expect("B's newest track").xp,
            game_xp(5, false)
        );
    }

    #[tokio::test]
    async fn lost_game_pays_loss_jlore_without_bonus() {
        install_test_cards();
        let app = scenario().await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 12)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p1" })]);
        assert_eq!(outcome.winner, Winner::P2);
        record_on(&app, MATCH_ID, outcome).await;

        assert_eq!(game_jlore_paid(&app, A).await, i64::from(JLORE_LADDER_LOSS));
        assert_eq!(game_jlore_paid(&app, B).await, i64::from(JLORE_LADDER_WIN));
        assert_eq!(
            track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track").xp,
            game_xp(12, false)
        );
    }

    #[tokio::test]
    async fn xp_stops_at_the_cap() {
        install_test_cards();
        let app = scenario().await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 500)).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        assert_eq!(game_xp(500, true), i64::from(XP_GAME_CAP));
        assert_eq!(
            track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track").xp,
            i64::from(XP_GAME_CAP)
        );
    }

    #[tokio::test]
    async fn xp_reaches_every_active_track_in_full() {
        install_test_cards();
        let app = scenario().await;
        // An unlocked older track: some XP, below the unlock level so nothing new unlocks.
        grant_track(&app, A, second_newest(), 10, 1, 0).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 30)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_ID, outcome).await;

        let tracks = tracks_of(&app, A).await;
        assert_eq!(track_of(&tracks, newest()).expect("the newest track").xp, game_xp(30, true));
        assert_eq!(track_of(&tracks, second_newest()).expect("the older track").xp, 10 + game_xp(30, true));
        assert_eq!(tracks.len(), 2, "no third track unlocks: {tracks:?}");
    }
}

// The second track unlocks at the configured level of the newest; below it, nothing unlocks.

mod track_unlock {
    use super::*;

    fn unlock_level() -> u32 {
        SET_TRACK_UNLOCK_LEVEL
    }

    #[tokio::test]
    async fn newest_at_unlock_level_unlocks_the_second_track() {
        install_test_cards();
        let app = scenario().await;
        grant_track(
            &app,
            A,
            newest(),
            total_xp_for_level(unlock_level()),
            i64::from(unlock_level()),
            i64::from(unlock_level()),
        )
        .await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 1)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_ID, outcome).await;

        let tracks = tracks_of(&app, A).await;
        let unlocked = track_of(&tracks, second_newest()).expect("the second track unlocks");
        assert_eq!(unlocked.xp, game_xp(1, true));
        assert_eq!(unlocked.level, track_level(unlocked.xp));
        assert_eq!(unlocked.rewards_claimed, unlocked.level, "its levels reached have paid");
    }

    #[tokio::test]
    async fn below_unlock_level_unlocks_nothing() {
        install_test_cards();
        let app = scenario().await;
        let below = unlock_level() - 1;
        let one_game = game_xp(1, false);
        assert!(
            total_xp_for_level(unlock_level()) - total_xp_for_level(below) > one_game,
            "one action's XP must not cross into the unlock level"
        );
        grant_track(&app, A, newest(), total_xp_for_level(below), i64::from(below), i64::from(below)).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 1)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_ID, outcome).await;

        let tracks = tracks_of(&app, A).await;
        assert_eq!(tracks.len(), 1, "no older track unlocks: {tracks:?}");
    }
}

// R1302000–R1302005: what a draw, a concede, a reaper-resolved game, an unlocking backlog, server rows and a
// track's last level pay.

mod rulings {
    use super::*;

    #[tokio::test]
    async fn r1302000_draw_pays_loss_without_bonus() {
        install_test_cards();
        let app = scenario().await;
        let mut log = actions_of("p1", 20);
        log.extend(actions_of("p2", 20));
        append_log_to(&app, MATCH_ID, &log).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-mutual-lethal", "playerId": "p1" })]);
        assert_eq!(outcome.winner, Winner::Draw);
        let row = to_json(&record_on(&app, MATCH_ID, outcome).await);
        assert!(row["winnerProfileId"].is_null());

        for profile in [A, B] {
            assert_eq!(
                game_jlore_paid(&app, profile).await,
                i64::from(JLORE_LADDER_LOSS),
                "{profile} draws, so both earn the loss rate"
            );
            assert_eq!(
                track_of(&tracks_of(&app, profile).await, newest()).expect("the newest track").xp,
                game_xp(20, false),
                "{profile}'s XP counts actions with no win bonus"
            );
        }
    }

    #[tokio::test]
    async fn r1302001_concede_pays_recorded_result() {
        install_test_cards();
        let app = scenario().await;
        let mut log = actions_of("p1", 7);
        log.extend(actions_of("p2", 9));
        append_log_to(&app, MATCH_ID, &log).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        assert_eq!(outcome.winner, Winner::P1);
        record_on(&app, MATCH_ID, outcome).await;

        assert_eq!(game_jlore_paid(&app, A).await, i64::from(JLORE_LADDER_WIN));
        assert_eq!(game_jlore_paid(&app, B).await, i64::from(JLORE_LADDER_LOSS));
        assert_eq!(
            track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track").xp,
            game_xp(7, true)
        );
        assert_eq!(
            track_of(&tracks_of(&app, B).await, newest()).expect("B's newest track").xp,
            game_xp(9, false)
        );
    }

    #[tokio::test]
    async fn r1302002_reaper_ceiling_draw_pays_loss() {
        install_test_cards();
        let app = scenario_with(MATCH_ID, true, true).await;
        let mut log = actions_of("p1", 11);
        log.extend(actions_of("p2", 4));
        append_log_to(&app, MATCH_ID, &log).await;
        let match_row: MatchRow = store!(app, |t| t.matches_get(MATCH_ID)).expect("the past-ceiling match");
        let row = to_json(
            &record_ceiling_draw(&app, ceiling_draw_input(&match_row, now_ms()))
                .await
                .expect("the ceiling draw is written"),
        );
        assert_eq!(row["reason"], "match-ceiling");
        assert_eq!(row["turns"], json!(0));

        for (profile, actions) in [(A, 11), (B, 4)] {
            assert_eq!(game_jlore_paid(&app, profile).await, i64::from(JLORE_LADDER_LOSS));
            assert_eq!(
                track_of(&tracks_of(&app, profile).await, newest()).expect("the newest track").xp,
                game_xp(actions, false)
            );
        }
    }

    #[tokio::test]
    async fn r1302002_reaper_recovered_real_result_pays_as_that_result() {
        install_test_cards();
        // What the reaper files after folding a finished log (R833000): the actor's write, rated, via
        // `record_result`.
        let app = scenario_with(MATCH_ID, true, true).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 6)).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        assert_eq!(game_jlore_paid(&app, A).await, i64::from(JLORE_LADDER_WIN));
        assert_eq!(
            track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track").xp,
            game_xp(6, true)
        );
    }

    #[tokio::test]
    async fn r1302003_nearest_older_track_unlocks_first() {
        install_test_cards();
        let app = scenario().await;
        grant_track(
            &app,
            A,
            newest(),
            total_xp_for_level(SET_TRACK_UNLOCK_LEVEL),
            i64::from(SET_TRACK_UNLOCK_LEVEL),
            i64::from(SET_TRACK_UNLOCK_LEVEL),
        )
        .await;

        append_log_to(&app, MATCH_ID, &actions_of("p1", 3)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_ID, outcome).await;
        let tracks = tracks_of(&app, A).await;
        let unlocked = track_of(&tracks, second_newest()).expect("the nearest older track");
        assert_eq!(unlocked.xp, game_xp(3, true));
        assert!(
            track_of(&tracks, SHIPPED_SETS[SHIPPED_SETS.len() - 3]).is_none(),
            "only one track unlocks per payout: {tracks:?}"
        );

        create_match(&app, MATCH_2, true, false).await;
        append_log_to(&app, MATCH_2, &actions_of("p1", 3)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_2, outcome).await;
        let tracks = tracks_of(&app, A).await;
        let next = track_of(&tracks, SHIPPED_SETS[SHIPPED_SETS.len() - 3])
            .expect("the next older track unlocks second");
        assert_eq!(next.xp, game_xp(3, true));
    }

    #[tokio::test]
    async fn r1302004_server_rows_and_the_auto_end_setting_earn_no_xp() {
        install_test_cards();
        let app = scenario().await;
        // A takes four moves; server writes auto-end and clock timeout rows.
        let mut log = actions_of("p1", 4);
        log.extend([
            json!({ "type": "setAutoEndTurn", "enabled": false, "playerId": "p1" }),
            json!({ "type": "disconnectExpired", "player": "p1", "playerId": "p1" }),
            json!({ "type": "ceilingReached", "playerId": "p1" }),
        ]);
        log.extend((0..5).map(|_| json!({ "type": "timeout", "playerId": "p2" })));
        append_log_to(&app, MATCH_ID, &log).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_ID, outcome).await;

        assert_eq!(
            track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track").xp,
            game_xp(4, true),
            "only A's four moves count"
        );
        assert_eq!(game_xp(0, false), 0);
        assert_eq!(game_jlore_paid(&app, B).await, i64::from(JLORE_LADDER_LOSS));
        assert!(tracks_of(&app, B).await.is_empty(), "B earns no XP");
    }

    #[tokio::test]
    async fn r1302005_a_track_pays_no_level_past_its_last() {
        install_test_cards();
        let app = scenario().await;
        let last = i64::from(SET_TRACK_LEVELS);
        let newest_packs = |inventory: Vec<InventoryEntry>| -> i64 {
            inventory
                .iter()
                .filter(|entry| entry.item == InventoryItem::SetPack && entry.key == newest().as_str())
                .map(|entry| entry.count)
                .sum()
        };
        let start = total_xp_for_level(SET_TRACK_LEVELS) - 1;
        grant_track(&app, A, newest(), start, last - 1, last - 1).await;

        append_log_to(&app, MATCH_ID, &actions_of("p1", 5)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_ID, outcome).await;
        let track = track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track");
        assert_eq!((track.level, track.rewards_claimed), (last, last));
        let packs = newest_packs(inventory_of(&app, A).await);
        assert_eq!(packs, reward_for_level(last).set_packs);

        // A setup grant carries the track one XP short of where a level past the last would be.
        let short = total_xp_for_level(SET_TRACK_LEVELS + 1) - 1 - track.xp;
        assert!(short > 0, "game one stays short of a level past the last");
        grant_track(&app, A, newest(), short, SET_TRACK_FIRST_LEVEL, 0).await;
        let before = track.xp + short;

        create_match(&app, MATCH_2, true, false).await;
        append_log_to(&app, MATCH_2, &actions_of("p1", 5)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p2" })]);
        record_on(&app, MATCH_2, outcome).await;
        let track = track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track");
        assert_eq!(track.xp, before + game_xp(5, true));
        assert_eq!((track.level, track.rewards_claimed), (last, last));
        assert_eq!(newest_packs(inventory_of(&app, A).await), packs);
        let grants: Vec<_> = ledger_of(&app, A)
            .await
            .tracks
            .into_iter()
            .filter(|grant| grant.set_id == newest().as_str() && grant.reference.as_deref() == Some(MATCH_2))
            .map(|grant| (grant.xp, grant.levels, grant.rewards))
            .collect();
        assert_eq!(grants, vec![(game_xp(5, true), 0, 0)]);
    }
}

// A level pays once: crossing it over two games pays once, and a repeated write pays nothing.

mod level_rewards_once {
    use super::*;

    fn track_jlore_total(ledger: &EconomyLedger) -> i64 {
        ledger.jlore.iter().filter(|grant| grant.reason == JloreReason::Track).map(|grant| grant.delta).sum()
    }

    fn held(inventory: &[InventoryEntry], item: InventoryItem) -> i64 {
        inventory.iter().filter(|entry| entry.item == item).map(|entry| entry.count).sum()
    }

    /// What the track rewards paid so far: Jlore, set packs and card tokens.
    async fn track_paid(app: &App, profile: &str) -> (i64, i64, i64) {
        let inventory = inventory_of(app, profile).await;
        (
            track_jlore_total(&ledger_of(app, profile).await),
            held(&inventory, InventoryItem::SetPack),
            held(&inventory, InventoryItem::CardToken),
        )
    }

    async fn small_loss(app: &Arc<App>, match_id: &str) {
        append_log_to(app, match_id, &actions_of("p1", 1)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p1" })]);
        record_on(app, match_id, outcome).await;
    }

    #[tokio::test]
    async fn each_level_pays_once_and_a_repeated_write_pays_nothing() {
        install_test_cards();
        let app = scenario().await;
        // Newest track sits two small losses below next level; verify payout.
        let one_game = game_xp(1, false);
        let level = i64::from(SET_TRACK_UNLOCK_LEVEL) - 2;
        let next = u32::try_from(level + 1).expect("a level");
        let start = total_xp_for_level(next) - 2 * one_game;
        assert!(one_game > 0 && level >= SET_TRACK_FIRST_LEVEL, "a level under the unlock level");
        assert_eq!(track_level(start), level, "the start stands on the level below");
        assert!(
            total_xp_for_level(next + 1) > start + 3 * one_game,
            "three small losses stay short of the level after next"
        );
        let reward = reward_for_level(i64::from(next));
        let paid = (reward.jlore, reward.set_packs, reward.card_tokens);
        assert_ne!(paid, (0, 0, 0), "the level crossed pays something");
        grant_track(&app, A, newest(), start, level, level).await;

        small_loss(&app, MATCH_ID).await;
        let track = track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track");
        assert_eq!((track.level, track.rewards_claimed), (level, level));
        assert_eq!(track_paid(&app, A).await, (0, 0, 0));

        create_match(&app, MATCH_2, true, false).await;
        small_loss(&app, MATCH_2).await;
        let track = track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track");
        assert_eq!((track.level, track.rewards_claimed), (level + 1, level + 1));
        assert_eq!(track_paid(&app, A).await, paid);

        create_match(&app, MATCH_3, true, false).await;
        small_loss(&app, MATCH_3).await;
        let track = track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track");
        assert_eq!(track.xp, start + 3 * one_game);
        assert_eq!((track.level, track.rewards_claimed), (level + 1, level + 1));
        assert_eq!(track_paid(&app, A).await, paid);

        let before = to_json(&ledger_of(&app, A).await);
        let outcome = play(&[json!({ "type": "concede", "playerId": "p1" })]);
        record_on(&app, MATCH_3, outcome).await;
        assert_eq!(to_json(&ledger_of(&app, A).await), before);
        assert_eq!(game_jlore_paid(&app, A).await, 3 * i64::from(JLORE_LADDER_LOSS));
    }
}

// Conquest series and room games pay their own rates (R1502000); voided matches, bot sides and economy-off
// pay nothing.

mod no_payout {
    use super::*;
    use jackioh_server::actor::contracts::VoidMatchInput;
    use jackioh_server::api::results::void_match;
    use jackioh_server::api::series::{ensure_series_game, start_series};
    use jackioh_server::db::store::SeriesRow;
    use jackioh_shared::series::{NewSeriesInput, pick_deck};

    fn int<T: TryFrom<i64>>(n: i64) -> T
    where
        T::Error: std::fmt::Debug,
    {
        T::try_from(n).expect("a slot the rules' signature can hold")
    }

    fn trio(owner: &str) -> Value {
        let deck = |slot: i64| json!({ "name": format!("{owner} {slot}"), "cards": fake_deck(&[]) });
        json!({ "name": owner, "decks": [deck(0), deck(1), deck(2)] })
    }

    async fn match_row_of(app: &App, id: &str) -> Value {
        to_json(&store!(app, |t| t.matches_get(id)))
    }

    pub(super) async fn started_seats(app: &App, match_id: &str) -> (MatchSeat, MatchSeat) {
        let row = match_row_of(app, match_id).await;
        (
            seat_of(row["players"][0].clone(), "p1", row["decks"][0].clone()),
            seat_of(row["players"][1].clone(), "p2", row["decks"][1].clone()),
        )
    }

    /// A ranked Conquest series whose first game (`MATCH_ID`) is being played.
    pub(super) async fn series_game() -> Arc<App> {
        let app = test_app().await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "rating": 1200.0 })).await;
        seed_profile(&app, json!({ "id": B, "rating": 1000.0 })).await;
        let input: NewSeriesInput = serde_json::from_value(json!({
            "seriesId": "series-1",
            "firstMatchId": MATCH_ID,
            "sides": [
                { "profileId": A, "trio": trio("a") },
                { "profileId": B, "trio": trio("b") },
            ],
            "seedBase": "seed",
            "catalogVersion": catalog_version(),
            "ranked": true,
        }))
        .expect("a NewSeriesInput");
        let mut tx = app.db.begin(None).await.expect("store.tx");
        start_series(&app, input, &mut tx).await.expect("the series starts");
        tx.commit().await.expect("the series commits");
        let mut row: SeriesRow = store!(app, |t| t.series_get("series-1")).expect("the series row");
        for (index, seat) in [PlayerId::P1, PlayerId::P2].into_iter().enumerate() {
            let next = pick_deck(&row, seat, int(index as i64), now_ms(), None).expect("the pick");
            let _ = store!(app, |t| t.series_update(&next));
            row = next;
        }
        ensure_series_game(&app, &row).await.expect("the game starts");
        app
    }

    pub(super) async fn p1_wins_the_series_game(app: &Arc<App>, seats: (MatchSeat, MatchSeat), at: i64) {
        record_result(
            app,
            RecordResultInput {
                match_id: MATCH_ID.to_owned(),
                seats,
                outcome: TerminalOutcome { winner: Winner::P1, reason: GameOverReason::HeroDeath },
                turns: 3,
                at,
                last_boards: None,
                final_hash: None,
                conduct: Vec::new(),
            },
        )
        .await
        .expect("the result is written");
    }

    pub(super) async fn assert_paid_nothing(app: &App) {
        for profile in [A, B] {
            assert_eq!(jlore_of(app, profile).await, 0, "{profile} earns no Jlore");
            assert!(tracks_of(app, profile).await.is_empty(), "{profile} earns no XP");
            assert_eq!(
                to_json(&ledger_of(app, profile).await),
                json!({
                    "jlore": [], "inventory": [], "counters": [],
                    "tracks": [], "quests": [], "cosmetics": [], "fleet": [],
                }),
                "{profile} holds no ledger row"
            );
        }
    }

    #[tokio::test]
    async fn r1502000_a_conquest_series_game_pays_its_result_and_moves_its_quests() {
        install_test_cards();
        let app = series_game().await;
        let seats = started_seats(&app, MATCH_ID).await;
        let (winner, loser) = (seats.0.profile_id.clone(), seats.1.profile_id.clone());
        let quest = hold_quest(&app, &winner, QuestGoal::PlayGames).await;
        append_log_to(&app, MATCH_ID, &actions_of("p2", 4)).await;
        p1_wins_the_series_game(&app, seats, now_ms()).await;
        assert_eq!(game_jlore_paid(&app, &winner).await, i64::from(JLORE_CONQUEST_WIN));
        assert_eq!(game_jlore_paid(&app, &loser).await, i64::from(JLORE_CONQUEST_LOSS));
        assert_eq!(newest_xp(&app, &winner).await, rewards::game_xp(GameMode::Conquest, 0, true));
        assert_eq!(newest_xp(&app, &loser).await, rewards::game_xp(GameMode::Conquest, 4, false));
        assert_eq!(quest_progress(&app, &winner, &quest).await, 1);
        assert_eq!(
            fake_read(&app, |data| to_json(&data.tables.results)).await.as_array().map(Vec::len),
            Some(1)
        );
    }

    #[tokio::test]
    async fn r1502000_a_room_game_pays_unranked_rates_and_moves_its_quests() {
        install_test_cards();
        let app = scenario_with(MATCH_ID, false, false).await;
        let quest = hold_quest(&app, B, QuestGoal::PlayGames).await;
        let mut log = actions_of("p1", 30);
        log.extend(actions_of("p2", 5));
        append_log_to(&app, MATCH_ID, &log).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;
        assert_eq!(game_jlore_paid(&app, A).await, i64::from(JLORE_UNRANKED_WIN));
        assert_eq!(game_jlore_paid(&app, B).await, i64::from(JLORE_UNRANKED_LOSS));
        assert_eq!(newest_xp(&app, A).await, rewards::game_xp(GameMode::Unranked, 30, true));
        assert_eq!(newest_xp(&app, B).await, rewards::game_xp(GameMode::Unranked, 5, false));
        assert_eq!(quest_progress(&app, B, &quest).await, 1);
    }

    #[tokio::test]
    async fn voided_match_pays_nothing() {
        install_test_cards();
        let app = scenario().await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 30)).await;
        void_match(
            &app,
            VoidMatchInput {
                match_id: MATCH_ID.to_owned(),
                players: (A.to_owned(), B.to_owned()),
                at: now_ms(),
            },
        )
        .await
        .expect("the match is voided");
        assert_paid_nothing(&app).await;
        assert_eq!(fake_read(&app, |data| to_json(&data.tables.results)).await, json!([]));
    }

    #[tokio::test]
    async fn r1310000_the_build_turns_the_economy_on() {
        // §14.12: the build switch is on, and the app takes it at boot.
        const { assert!(jackioh_server::config::ECONOMY_LIVE) };
        assert!(built_app().await.economy_live);
    }

    #[tokio::test]
    async fn r1302006_nothing_is_paid_while_the_economy_is_off() {
        install_test_cards();
        // The economy switched off (§14.12), as production ran until launch (R1310000).
        let app = economy_app(false).await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        seed_profile(&app, json!({ "id": B, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        create_match(&app, MATCH_ID, true, false).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 30)).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        assert_paid_nothing(&app).await;
        assert_eq!(
            fake_read(&app, |data| to_json(&data.tables.results)).await.as_array().map(Vec::len),
            Some(1)
        );
    }

    #[tokio::test]
    async fn bot_side_earns_nothing() {
        install_test_cards();
        let app = test_app().await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        seed_profile(&app, json!({ "id": B, "kind": "bot", "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        create_match(&app, MATCH_ID, true, false).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 30)).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        // The bot's side earns nothing (R1454).
        assert_eq!(game_jlore_paid(&app, A).await, i64::from(JLORE_LADDER_WIN));
        assert_eq!(game_jlore_paid(&app, B).await, 0);
        assert!(tracks_of(&app, B).await.is_empty());
        assert_eq!(
            to_json(&ledger_of(&app, B).await),
            json!({
                "jlore": [], "inventory": [], "counters": [],
                "tracks": [], "quests": [], "cosmetics": [], "fleet": [],
            })
        );
    }
}

// The payout commits with the results row: one write leaves row, Jlore and track grants under one match id, a
// failure none.

mod joint_commit {
    use super::*;

    #[tokio::test]
    async fn row_jlore_and_tracks_commit_together() {
        install_test_cards();
        let app = scenario().await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 10)).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        let results = fake_read(&app, |data| to_json(&data.tables.results)).await;
        assert_eq!(results.as_array().map(Vec::len), Some(1));
        assert_eq!(results[0]["matchId"], json!(MATCH_ID));

        let ledger = ledger_of(&app, A).await;
        let game_jlore: Vec<_> =
            ledger.jlore.iter().filter(|grant| grant.reason == JloreReason::Game).collect();
        assert_eq!(game_jlore.len(), 1);
        assert_eq!(game_jlore[0].delta, i64::from(JLORE_LADDER_WIN));
        assert_eq!(game_jlore[0].reference.as_deref(), Some(MATCH_ID));
        assert!(!ledger.tracks.is_empty());
        assert!(
            ledger.tracks.iter().all(|grant| grant.reference.as_deref() == Some(MATCH_ID)),
            "every track grant names its game: {:?}",
            ledger.tracks
        );
    }

    #[tokio::test]
    async fn payout_failure_writes_neither_row_nor_ledger() {
        install_test_cards();
        let app = scenario().await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 10)).await;
        fake_ref(&app).lock().await.on_call = Some(Arc::new(|method: &str| {
            if method == "economy.wallets.grant" {
                Err(StoreError::Other("injected fault".to_string()))
            } else {
                Ok(())
            }
        }));
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        let error = record_result(
            &app,
            RecordResultInput {
                match_id: MATCH_ID.to_owned(),
                seats: seats(),
                outcome,
                turns: 3,
                at: now_ms(),
                last_boards: None,
                final_hash: None,
                conduct: Vec::new(),
            },
        )
        .await
        .expect_err("the injected fault fails the write");
        assert!(format!("{error:?}").contains("injected fault"), "{error:?}");

        assert_eq!(fake_read(&app, |data| to_json(&data.tables.results)).await, json!([]));
        assert_eq!(jlore_of(&app, A).await, 0);
        assert!(tracks_of(&app, A).await.is_empty());
    }
}

// `GET /api/wallet` and `GET /api/tracks` serve balance, levels, XP and next rewards, for the caller alone.

mod reads {
    use super::*;
    use jackioh_shared::economy::math::{level_span_xp, xp_to_next_level};

    async fn authed() -> (Arc<App>, String) {
        let app = test_app().await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "userId": "user-a", "status": "active", "inMatchId": MATCH_ID }))
            .await;
        seed_profile(&app, json!({ "id": B, "userId": "user-b", "status": "active", "inMatchId": MATCH_ID }))
            .await;
        create_match(&app, MATCH_ID, true, false).await;
        let token = add_user(&app, "user-a", "a@example.test", true);
        (app, token)
    }

    #[tokio::test]
    async fn get_wallet_serves_the_balance() {
        install_test_cards();
        let (app, token) = authed().await;
        let (status, _, body) = call(&app, "GET", "/api/wallet", Some(&token), Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(body, json!({ "jlore": 0 }));

        append_log_to(&app, MATCH_ID, &actions_of("p1", 10)).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        let (status, _, body) = call(&app, "GET", "/api/wallet", Some(&token), Value::Null).await;
        assert_eq!(status, 200);
        let levels: i64 =
            (1..=track_level(game_xp(10, true))).map(|level| reward_for_level(level).jlore).sum();
        assert_eq!(body, json!({ "jlore": i64::from(JLORE_LADDER_WIN) + levels }));
    }

    #[tokio::test]
    async fn get_tracks_serves_levels_xp_and_next_rewards() {
        install_test_cards();
        let (app, token) = authed().await;
        let (status, _, body) = call(&app, "GET", "/api/tracks", Some(&token), Value::Null).await;
        assert_eq!(status, 200);
        let virgin: Vec<Value> = SHIPPED_SETS
            .iter()
            .map(|set| {
                json!({
                    "setId": set.as_str(),
                    "level": SET_TRACK_FIRST_LEVEL,
                    "xp": 0,
                    "xpToNext": xp_to_next_level(0),
                    "levelXp": level_span_xp(0),
                    "nextRewards": to_json(&reward_for_level(1)),
                    "rewardsClaimed": 0,
                    "unlocked": *set == newest(),
                })
            })
            .collect();
        // R3335001: and the Fleet track, at level 0, beside them (`tests/api/fleet.rs` holds its figures).
        assert_eq!(body, json!({ "tracks": virgin, "fleet": to_json(&fleet_view(&FleetTrack::default())) }));

        append_log_to(&app, MATCH_ID, &actions_of("p1", 10)).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        let (status, _, body) = call(&app, "GET", "/api/tracks", Some(&token), Value::Null).await;
        assert_eq!(status, 200);
        let one_game = game_xp(10, true);
        let level = track_level(one_game);
        assert!(level < i64::from(SET_TRACK_LEVELS), "one game leaves a next level");
        let tracks = body["tracks"].as_array().expect("five tracks");
        assert_eq!(tracks.len(), SHIPPED_SETS.len());
        assert_eq!(
            tracks[SHIPPED_SETS.len() - 1],
            json!({
                "setId": newest().as_str(),
                "level": level,
                "xp": one_game,
                "xpToNext": xp_to_next_level(one_game),
                "levelXp": level_span_xp(one_game),
                "nextRewards": to_json(&reward_for_level(level + 1)),
                "rewardsClaimed": level,
                "unlocked": true,
            })
        );
        assert!(
            tracks[..SHIPPED_SETS.len() - 1].iter().all(|track| track["unlocked"] == json!(false)),
            "older tracks stay locked: {tracks:?}"
        );
    }

    #[tokio::test]
    async fn r1302005_a_track_on_its_last_level_reads_no_next_level() {
        install_test_cards();
        let (app, token) = authed().await;
        let last = i64::from(SET_TRACK_LEVELS);
        let xp = total_xp_for_level(SET_TRACK_LEVELS + 1);
        grant_track(&app, A, newest(), xp, last, last).await;

        let (status, _, body) = call(&app, "GET", "/api/tracks", Some(&token), Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["tracks"][SHIPPED_SETS.len() - 1],
            json!({
                "setId": newest().as_str(),
                "level": last,
                "xp": xp,
                "xpToNext": null,
                "levelXp": null,
                "nextRewards": null,
                "rewardsClaimed": last,
                "unlocked": true,
            })
        );
    }
}

// R1304001: the same hook moves the quests each side holds, by what the ladder game did.

mod quests {
    use super::*;

    #[tokio::test]
    async fn r1304001_a_ladder_game_moves_its_players_quests() {
        install_test_cards();
        let app = scenario().await;
        store!(app, |t| t.economy_quests_set_next_due(A, Some(now_ms() + 10 * quest_interval_ms())));
        let attack = pool()
            .iter()
            .filter(|quest| quest.goal == QuestGoal::AttackWithUnits)
            .min_by_key(|quest| quest.target)
            .expect("the pool has an attack quest");
        assert!(attack.target > 3, "three attacks leave it held");
        let arrived = QuestGrant {
            profile_id: A.to_owned(),
            quest_id: attack.id.clone(),
            change: QuestChange::Arrived,
            progress: 0,
            reason: EconomyReason::Dev,
            reference: None,
            dev: true,
            at: now_ms(),
        };
        assert!(store!(app, |t| t.economy_quests_change(&arrived)));
        let attack_row = json!({ "type": "attack", "attackerId": "c1", "targetId": "c2", "playerId": "p1" });
        append_log_to(&app, MATCH_ID, &[attack_row.clone(), attack_row.clone(), attack_row]).await;
        let outcome = play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })]);
        record_on(&app, MATCH_ID, outcome).await;

        let book = store!(app, |t| t.economy_quests_get(A));
        assert_eq!(book.held.len(), 1);
        assert_eq!(book.held[0].quest_id, attack.id);
        assert_eq!(book.held[0].progress, 3, "each logged attack of A's seat counts");
        let moved = ledger_of(&app, A).await.quests;
        assert_eq!(
            moved.last().map(|row| (row.change, row.reference.as_deref())),
            Some((QuestChange::Progressed, Some(MATCH_ID)))
        );
    }
}

// R1483000: the day's Jlore cap, over the UTC day a game ended in.

mod daily_cap {
    use super::*;

    pub(super) const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    pub(super) const DAY_ZERO: i64 = 20_000 * DAY;

    pub(super) async fn earlier_game_jlore(app: &App, profile: &str, delta: i64, at: i64) {
        let grant = JloreGrant {
            profile_id: profile.to_string(),
            delta,
            reason: JloreReason::Game,
            reference: Some("earlier-game".to_string()),
            dev: false,
            at,
        };
        store!(app, |t| t.economy_jlore_grant(&grant));
    }

    /// A's seat's one counted action, conceded: A (p1) loses and B wins, ending at `at`.
    async fn a_concedes(app: &Arc<App>, match_id: &str, at: i64) {
        if store!(app, |t| t.matches_get(match_id)).is_none() {
            create_match(app, match_id, true, false).await;
        }
        append_log_to(app, match_id, &actions_of("p1", 1)).await;
        let outcome = play(&[json!({ "type": "concede", "playerId": "p1" })]);
        record_on_at(app, match_id, outcome, at).await;
    }

    async fn paid_by_games(app: &App, profile: &str) -> Vec<(i64, Option<String>)> {
        ledger_of(app, profile)
            .await
            .jlore
            .into_iter()
            .filter(|grant| {
                grant.reason == JloreReason::Game && grant.reference.as_deref() != Some("earlier-game")
            })
            .map(|grant| (grant.delta, grant.reference))
            .collect()
    }

    async fn caps(app: &Arc<App>, match_id: &str) -> (bool, bool) {
        let caps = game_jlore_caps(app, match_id).await.expect("the caps are read");
        (caps.p1, caps.p2)
    }

    #[tokio::test]
    async fn r1483000_ladder_jlore_clamps_then_stops_while_xp_pays_and_resets_next_utc_day() {
        install_test_cards();
        let app = scenario().await;
        let (loss, win) = (i64::from(JLORE_LADDER_LOSS), i64::from(JLORE_LADDER_WIN));
        let left = loss - 3;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP - left, DAY_ZERO + HOUR).await;
        let one_game = game_xp(1, false);

        // The capping game pays what is left and says it was held back; the winner, far from its cap, is paid
        // in full.
        a_concedes(&app, MATCH_ID, DAY_ZERO + 2 * HOUR).await;
        assert_eq!(paid_by_games(&app, A).await, vec![(left, Some(MATCH_ID.to_string()))]);
        assert_eq!(paid_by_games(&app, B).await, vec![(win, Some(MATCH_ID.to_string()))]);
        assert_eq!(caps(&app, MATCH_ID).await, (true, false));

        let before = to_json(&ledger_of(&app, A).await);
        let outcome = play(&[json!({ "type": "concede", "playerId": "p1" })]);
        record_on_at(&app, MATCH_ID, outcome, DAY_ZERO + 5 * HOUR).await;
        assert_eq!(to_json(&ledger_of(&app, A).await), before);
        assert_eq!(caps(&app, MATCH_ID).await, (true, false));

        a_concedes(&app, MATCH_2, DAY_ZERO + 3 * HOUR).await;
        assert_eq!(paid_by_games(&app, A).await, vec![(left, Some(MATCH_ID.to_string()))]);
        assert_eq!(caps(&app, MATCH_2).await, (true, false));
        let track = track_of(&tracks_of(&app, A).await, newest()).expect("A's newest track");
        assert_eq!(track.xp, 2 * one_game, "both capped games paid their XP");
        assert_eq!(paid_by_games(&app, B).await.len(), 2, "B is paid for both");

        a_concedes(&app, MATCH_3, DAY_ZERO + DAY + HOUR).await;
        assert_eq!(
            paid_by_games(&app, A).await,
            vec![(left, Some(MATCH_ID.to_string())), (loss, Some(MATCH_3.to_string()))]
        );
        assert_eq!(caps(&app, MATCH_3).await, (false, false));
    }

    #[tokio::test]
    async fn r1483000_the_day_ends_at_midnight_utc() {
        install_test_cards();
        let app = scenario().await;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP, DAY_ZERO).await;
        // The last millisecond of that day is capped; the first of the next is not.
        a_concedes(&app, MATCH_ID, DAY_ZERO + DAY - 1).await;
        assert_eq!(paid_by_games(&app, A).await, vec![]);
        a_concedes(&app, MATCH_2, DAY_ZERO + DAY).await;
        assert_eq!(
            paid_by_games(&app, A).await,
            vec![(i64::from(JLORE_LADDER_LOSS), Some(MATCH_2.to_string()))]
        );
    }

    #[tokio::test]
    async fn r1483000_an_unpaid_game_is_not_called_capped() {
        install_test_cards();
        // A bot's side is paid nothing, whatever the day's total (R1454), so it is not held back.
        let app = test_app().await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "kind": "bot", "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        seed_profile(&app, json!({ "id": B, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        create_match(&app, MATCH_ID, true, false).await;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP, DAY_ZERO).await;
        a_concedes(&app, MATCH_ID, DAY_ZERO + HOUR).await;
        assert_eq!(caps(&app, MATCH_ID).await, (false, false));
        create_match(&app, MATCH_2, true, false).await;
        assert_eq!(caps(&app, MATCH_2).await, (false, false));
    }

    #[tokio::test]
    async fn r1483000_game_jlore_caps_match_the_loop_with_a_bot_side() {
        install_test_cards();
        let app = test_app().await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "kind": "bot", "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        seed_profile(&app, json!({ "id": B, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        create_match(&app, MATCH_ID, true, false).await;
        for profile in [A, B] {
            earlier_game_jlore(&app, profile, JLORE_GAMES_DAILY_CAP, DAY_ZERO).await;
        }
        a_concedes(&app, MATCH_ID, DAY_ZERO + HOUR).await;

        let calls = record_calls(&app).await;
        assert_eq!(caps(&app, MATCH_ID).await, (false, true));
        let calls = calls.lock().expect("the call log").clone();
        let count = |method: &str| calls.iter().filter(|call| *call == method).count();
        assert_eq!(count("economy.wallets.gameTotalsMany"), 1, "{calls:?}");
        assert_eq!(count("economy.wallets.gameTotals"), 0, "{calls:?}");
    }

    #[tokio::test]
    async fn r1483000_game_jlore_caps_match_the_per_seat_loop_for_two_people() {
        install_test_cards();
        let app = scenario().await;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP - 3, DAY_ZERO + HOUR).await;
        a_concedes(&app, MATCH_ID, DAY_ZERO + 2 * HOUR).await;

        let (from, until) = rewards::utc_day_bounds(DAY_ZERO + 2 * HOUR);
        let mut looped = Vec::new();
        for (profile, rate) in [(A, JLORE_LADDER_LOSS), (B, JLORE_LADDER_WIN)] {
            let totals = store!(app, |t| t.economy_game_jlore_totals(profile, from, until, MATCH_ID));
            looped.push(rewards::jlore_cap_held_back(totals, rate));
        }
        assert_eq!(looped, vec![true, false]);
        assert_eq!(caps(&app, MATCH_ID).await, (looped[0], looped[1]));
    }

    #[tokio::test]
    async fn r1502000_a_room_game_falls_under_the_daily_cap() {
        install_test_cards();
        let app = scenario_with(MATCH_ID, false, false).await;
        let left = i64::from(JLORE_UNRANKED_LOSS) - 3;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP - left, DAY_ZERO + HOUR).await;
        a_concedes(&app, MATCH_ID, DAY_ZERO + 2 * HOUR).await;
        assert_eq!(paid_by_games(&app, A).await, vec![(left, Some(MATCH_ID.to_string()))]);
        assert_eq!(
            paid_by_games(&app, B).await,
            vec![(i64::from(JLORE_UNRANKED_WIN), Some(MATCH_ID.to_string()))]
        );
        assert_eq!(caps(&app, MATCH_ID).await, (true, false));
    }

    #[tokio::test]
    async fn r1502000_a_conquest_series_game_falls_under_the_daily_cap() {
        install_test_cards();
        let app = no_payout::series_game().await;
        let seats = no_payout::started_seats(&app, MATCH_ID).await;
        let winner = seats.0.profile_id.clone();
        earlier_game_jlore(&app, &winner, JLORE_GAMES_DAILY_CAP, DAY_ZERO).await;
        no_payout::p1_wins_the_series_game(&app, seats, DAY_ZERO + HOUR).await;
        assert_eq!(paid_by_games(&app, &winner).await, vec![], "the cap held the game's Jlore");
        // The series has moved on from the game, which is found by the games it holds.
        assert_eq!(caps(&app, MATCH_ID).await, (true, false));
    }

    #[tokio::test]
    async fn r1483000_track_jlore_pays_past_the_game_cap() {
        install_test_cards();
        let app = scenario().await;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP, DAY_ZERO + HOUR).await;
        // A's newest track sits one small loss below a level that pays Jlore, short of the unlock level.
        let one_game = game_xp(1, false);
        let next = (SET_TRACK_FIRST_LEVEL + 1..i64::from(SET_TRACK_UNLOCK_LEVEL))
            .find(|level| reward_for_level(*level).jlore > 0)
            .expect("a level under the unlock level pays Jlore");
        let level = next - 1;
        let start = total_xp_for_level(u32::try_from(next).expect("a level")) - one_game;
        assert_eq!(track_level(start), level, "the start stands on the level below");
        grant_track(&app, A, newest(), start, level, level).await;

        a_concedes(&app, MATCH_ID, DAY_ZERO + 2 * HOUR).await;
        assert_eq!(paid_by_games(&app, A).await, vec![], "the cap held the game's Jlore");
        let track_jlore: i64 = ledger_of(&app, A)
            .await
            .jlore
            .iter()
            .filter(|grant| grant.reason == JloreReason::Track)
            .map(|grant| grant.delta)
            .sum();
        assert_eq!(track_jlore, reward_for_level(next).jlore, "the track's Jlore is paid past it");
        assert_eq!(jlore_of(&app, A).await, JLORE_GAMES_DAILY_CAP + reward_for_level(next).jlore);
    }
}

// R1502000: a co-op game pays each of its two people, in the transaction that writes its result.

mod coop {
    use super::daily_cap::{DAY_ZERO, HOUR, earlier_game_jlore};
    use super::no_payout::assert_paid_nothing;
    use super::*;

    const COOP_ID: &str = "coop-1";

    fn coop_match() -> DuosMatch {
        let rules = to_json(&jackioh_engine::config::DUOS_HUMAN_TEAM);
        serde_json::from_value(json!({
            "id": COOP_ID,
            "seed": "seed-coop",
            "a1": A,
            "a2": B,
            "difficulty": "easy",
            "options": {
                "decks": { "a1": [], "a2": [], "b1": [], "b2": [] },
                "dealt": [],
                "teams": { "a": rules, "b": rules },
                "handicaps": { "a1": null, "a2": null, "b1": null, "b2": null },
            },
            "createdAt": 0,
            "endedAt": null,
            "result": null,
        }))
        .expect("a co-op match row")
    }

    /// A live co-op match whose log holds A1's two attacks and a pass, the server's AI move for A1's seat,
    /// A2's one move and the AI team's.
    async fn coop_game_on(app: Arc<App>) -> Arc<App> {
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "rating": 1000.0 })).await;
        seed_profile(&app, json!({ "id": B, "rating": 1000.0 })).await;
        let row = coop_match();
        store!(app, |t| t.duos_matches_create(&row));
        let attack =
            json!({ "kind": "duel", "body": { "type": "attack", "attackerId": "c1", "targetId": "c2" } });
        let end_turn = json!({ "kind": "duel", "body": { "type": "endTurn" } });
        let ai = |tail: &str| format!("{SERVER_NONCE_PREFIX}{tail}");
        let log = [
            ("a1", "a1-1".to_owned(), attack.clone()),
            ("a1", "a1-2".to_owned(), attack),
            ("a1", "a1-3".to_owned(), json!({ "kind": "pass", "instanceId": "c3" })),
            ("a1", ai("ai-4"), end_turn.clone()),
            ("a2", "a2-5".to_owned(), end_turn.clone()),
            ("b1", ai("ai-6"), end_turn),
        ];
        for (seq, (seat, nonce, body)) in (1..).zip(log) {
            let row = DuosActionRow {
                match_id: COOP_ID.to_owned(),
                seq,
                nonce: nonce.clone(),
                action: json!({ "seat": seat, "nonce": nonce, "body": body }),
                at: seq,
            };
            store!(app, |t| t.duos_actions_append(&row));
        }
        app
    }

    async fn coop_game() -> Arc<App> {
        coop_game_on(test_app().await).await
    }

    /// Ends the match with `result` at `at` in its own transaction, as the actor does; whether this write
    /// landed it.
    async fn finish(app: &App, result: &DuosResult, at: i64) -> bool {
        finish_paying(app, result, at).await.is_some()
    }

    /// `finish`, answering what the write that landed paid each person, by seat (R3731003).
    async fn finish_paying(app: &App, result: &DuosResult, at: i64) -> Option<[Option<GameEconomy>; 4]> {
        finish_at(app, result, VISITOR_GAME_PAYS_FROM_TURN, at).await
    }

    /// `finish_paying`, the game having ended in `round`.
    async fn finish_at(
        app: &App,
        result: &DuosResult,
        round: i64,
        at: i64,
    ) -> Option<[Option<GameEconomy>; 4]> {
        let mut t = app.db.begin(None).await.expect("a store transaction begins");
        let landed =
            finish_match(&mut t, app, &coop_match(), result, round, at).await.expect("the match finishes");
        t.commit().await.expect("the store transaction commits");
        landed
    }

    fn won_by(team: Team) -> DuosResult {
        DuosResult {
            outcome: DuosOutcome::Win,
            winner: Some(team),
            reason: DUOS_REASON_POOL_EMPTIED.to_owned(),
        }
    }

    #[tokio::test]
    async fn r1483000_duos_caps_match_the_loop_with_an_empty_seat() {
        let app = coop_game().await;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP, DAY_ZERO).await;
        let at = DAY_ZERO + HOUR;
        assert!(finish(&app, &won_by(Team::A), at).await);

        let calls = record_calls(&app).await;
        let caps = duos_game_jlore_caps(&app, COOP_ID).await.expect("the caps are read");
        let calls = calls.lock().expect("the call log").clone();
        let count = |method: &str| calls.iter().filter(|call| *call == method).count();
        assert_eq!(count("economy.wallets.gameTotalsMany"), 1, "{calls:?}");
        assert_eq!(count("economy.wallets.gameTotals"), 0, "{calls:?}");

        let (from, until) = rewards::utc_day_bounds(at);
        let mut looped = [false; 4];
        for (slot, profile) in [(0, A), (1, B)] {
            let totals = store!(app, |t| t.economy_game_jlore_totals(profile, from, until, COOP_ID));
            looped[slot] = rewards::jlore_cap_held_back(totals, JLORE_COOP_WIN);
        }
        assert_eq!(looped, [true, false, false, false]);
        assert_eq!(caps, looped);
    }

    #[tokio::test]
    async fn r1502000_a_won_coop_game_pays_each_person_their_own_moves() {
        let app = coop_game().await;
        let quest = hold_quest(&app, A, QuestGoal::AttackWithUnits).await;
        assert!(finish(&app, &won_by(Team::A), now_ms()).await);
        for profile in [A, B] {
            assert_eq!(game_jlore_paid(&app, profile).await, i64::from(JLORE_COOP_WIN), "{profile}");
        }
        assert_eq!(newest_xp(&app, A).await, rewards::game_xp(GameMode::Coop, 3, true));
        assert_eq!(newest_xp(&app, B).await, rewards::game_xp(GameMode::Coop, 1, true));
        assert_eq!(quest_progress(&app, A, &quest).await, 2);
    }

    #[tokio::test]
    async fn a_coop_result_answers_each_person_their_own_pay() {
        let app = coop_game().await;
        let paid = finish_paying(&app, &won_by(Team::A), now_ms()).await.expect("this write landed");
        // A1 sent three moves and A2 one (`coop_game_on`'s log), each answered its own.
        for ((profile, moves), economy) in [(A, 3), (B, 1)].into_iter().zip(paid) {
            let economy = economy.unwrap_or_else(|| panic!("{profile} was paid"));
            let xp = rewards::game_xp(GameMode::Coop, moves, true);
            assert_eq!(
                (economy.jlore, economy.xp, economy.jlore_capped),
                (i64::from(JLORE_COOP_WIN), xp, false),
                "{profile}"
            );
            let tracks: Vec<(String, i64, i64)> = economy
                .tracks
                .iter()
                .map(|gain| (gain.set_id.clone(), gain.before.xp, gain.after.xp))
                .collect();
            assert_eq!(
                tracks,
                vec![(newest().as_str().to_owned(), 0, newest_xp(&app, profile).await)],
                "{profile}"
            );
            assert_eq!(newest_xp(&app, profile).await, xp, "{profile}");
        }

        assert_eq!(finish_paying(&app, &won_by(Team::B), now_ms()).await, None);
        let off = coop_game_on(economy_app(false).await).await;
        assert_eq!(finish_paying(&off, &won_by(Team::A), now_ms()).await, Some([None, None, None, None]));
    }

    #[tokio::test]
    async fn r1502000_a_lost_or_drawn_coop_game_pays_the_loss_rate() {
        for result in [won_by(Team::B), ceiling_draw()] {
            let app = coop_game().await;
            assert!(finish(&app, &result, now_ms()).await);
            for profile in [A, B] {
                assert_eq!(
                    game_jlore_paid(&app, profile).await,
                    i64::from(JLORE_COOP_LOSS),
                    "{profile} after {result:?}"
                );
            }
            assert_eq!(newest_xp(&app, A).await, rewards::game_xp(GameMode::Coop, 3, false));
        }
    }

    #[tokio::test]
    async fn r1502000_a_coop_result_pays_once() {
        let app = coop_game().await;
        assert!(finish(&app, &won_by(Team::A), now_ms()).await);
        let before = (to_json(&ledger_of(&app, A).await), to_json(&ledger_of(&app, B).await));
        assert!(!finish(&app, &won_by(Team::B), now_ms()).await, "the first write stands");
        assert_eq!(before, (to_json(&ledger_of(&app, A).await), to_json(&ledger_of(&app, B).await)));
    }

    #[tokio::test]
    async fn r1502000_a_voided_coop_game_or_the_economy_off_pays_nothing() {
        let voided =
            DuosResult { outcome: DuosOutcome::Draw, winner: None, reason: DUOS_REASON_VOIDED.to_owned() };
        let app = coop_game().await;
        assert!(finish(&app, &voided, now_ms()).await);
        assert_paid_nothing(&app).await;

        let app = coop_game_on(economy_app(false).await).await;
        assert!(finish(&app, &won_by(Team::A), now_ms()).await);
        assert_paid_nothing(&app).await;
    }

    #[tokio::test]
    async fn r1502000_a_coop_game_falls_under_the_daily_cap() {
        let app = coop_game().await;
        earlier_game_jlore(&app, A, JLORE_GAMES_DAILY_CAP, DAY_ZERO).await;
        assert!(finish(&app, &won_by(Team::A), DAY_ZERO + HOUR).await);
        assert_eq!(
            game_jlore_paid(&app, A).await,
            JLORE_GAMES_DAILY_CAP,
            "the cap held the game's Jlore back"
        );
        assert_eq!(game_jlore_paid(&app, B).await, i64::from(JLORE_COOP_WIN), "B's own day is open");
        assert_eq!(newest_xp(&app, A).await, rewards::game_xp(GameMode::Coop, 3, true));
    }

    /// A's account no longer active, so A is a visitor.
    async fn coop_game_with_a_visitor() -> Arc<App> {
        let app = coop_game().await;
        store!(app, |t| t.profiles_set_status(A, ProfileStatus::Pending));
        app
    }

    fn conceded() -> DuosResult {
        DuosResult { reason: DUOS_REASON_CONCEDE.to_owned(), ..won_by(Team::B) }
    }

    #[tokio::test]
    async fn r10637003_a_visitors_seat_is_paid_nothing_and_the_others_at_the_coop_rates() {
        let app = coop_game_with_a_visitor().await;
        let quest = hold_quest(&app, A, QuestGoal::AttackWithUnits).await;
        let paid = finish_at(&app, &won_by(Team::A), 1, now_ms()).await.expect("this write landed");
        assert_eq!(paid.each_ref().map(Option::is_some), [false, true, false, false]);
        assert_eq!(game_jlore_paid(&app, A).await, 0);
        assert_eq!((newest_xp(&app, A).await, quest_progress(&app, A, &quest).await), (0, 0));
        assert_eq!(game_jlore_paid(&app, B).await, i64::from(JLORE_COOP_WIN));
        assert_eq!(newest_xp(&app, B).await, rewards::game_xp(GameMode::Coop, 1, true));
    }

    #[tokio::test]
    async fn r10637003_an_early_concede_with_a_visitor_pays_nobody() {
        let from = VISITOR_GAME_PAYS_FROM_TURN;
        for (round, pays) in [(0, 0), (from - 1, 0), (from, JLORE_COOP_LOSS)] {
            let app = coop_game_with_a_visitor().await;
            assert!(finish_at(&app, &conceded(), round, now_ms()).await.is_some());
            assert_eq!(game_jlore_paid(&app, A).await, 0, "round {round}");
            assert_eq!(game_jlore_paid(&app, B).await, i64::from(pays), "round {round}");
        }
        // Between two people it pays as it always has.
        let app = coop_game().await;
        assert!(finish_at(&app, &conceded(), 0, now_ms()).await.is_some());
        for who in [A, B] {
            assert_eq!(game_jlore_paid(&app, who).await, i64::from(JLORE_COOP_LOSS), "{who}");
        }
    }

    #[tokio::test]
    async fn r10637003_a_seat_a_visitor_left_unpaid_is_never_called_capped() {
        for (result, capped) in [(won_by(Team::A), true), (conceded(), false)] {
            let app = coop_game_with_a_visitor().await;
            for who in [A, B] {
                earlier_game_jlore(&app, who, JLORE_GAMES_DAILY_CAP, DAY_ZERO).await;
            }
            assert!(finish_at(&app, &result, 1, DAY_ZERO + HOUR).await.is_some());
            let caps = duos_game_jlore_caps(&app, COOP_ID).await.expect("the caps are read");
            assert_eq!(caps, [false, capped, false, false], "{result:?}");
        }
    }
}

// R10640000: a person's game against a visitor pays at practice's rates, and nothing when it is left early.

mod against_a_visitor {
    use super::daily_cap::{DAY_ZERO, HOUR, earlier_game_jlore};
    use super::*;
    use jackioh_server::api::results::{Recorded, record_result_with_economy};
    use jackioh_server::config::{JLORE_PRACTICE_LOSS, JLORE_PRACTICE_WIN};
    use jackioh_server::economy::proficiency::counts_proficiency;
    use jackioh_shared::economy::fleet::counts_fleet;
    use jackioh_shared::economy::rewards::visitor_game_mode;

    const LEFT: [GameOverReason; 2] = [GameOverReason::Concede, GameOverReason::Disconnect];
    /// The person's moves (A, p1) and their opponent's (B, p2), odd so that halving the XP would show a rounding.
    const MOVES: (usize, usize) = (7, 5);

    /// Both kinds of visitor: a device account, and a sign-up with no invite code redeemed.
    fn visitors() -> [Value; 2] {
        [json!({ "kind": "device", "status": "pending" }), json!({ "status": "pending" })]
    }

    /// A game between the person A and B, who is `opponent`, its moves logged; A holds a quest that counts games.
    async fn game_against(opponent: &Value, ranked: bool) -> (Arc<App>, String) {
        install_test_cards();
        let app = test_app().await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "inMatchId": MATCH_ID })).await;
        let mut other = opponent.clone();
        other["id"] = json!(B);
        other["inMatchId"] = json!(MATCH_ID);
        seed_profile(&app, other).await;
        create_match(&app, MATCH_ID, ranked, false).await;
        let quest = hold_quest(&app, A, QuestGoal::PlayGames).await;
        let mut log = actions_of("p1", MOVES.0);
        log.extend(actions_of("p2", MOVES.1));
        append_log_to(&app, MATCH_ID, &log).await;
        (app, quest)
    }

    async fn ends_at(
        app: &Arc<App>,
        winner: Winner,
        reason: GameOverReason,
        turns: i64,
        at: i64,
    ) -> Recorded {
        let input = RecordResultInput {
            match_id: MATCH_ID.to_owned(),
            seats: seats(),
            outcome: TerminalOutcome { winner, reason },
            turns: i32::try_from(turns).expect("a turn"),
            at,
            last_boards: None,
            final_hash: None,
            conduct: Vec::new(),
        };
        record_result_with_economy(app, input).await.expect("the result is written")
    }

    async fn ends(app: &Arc<App>, winner: Winner, reason: GameOverReason, turns: i64) -> Recorded {
        ends_at(app, winner, reason, turns, now_ms()).await
    }

    async fn assert_no_books(app: &App, profile: &str) {
        let ledger = to_json(&ledger_of(app, profile).await);
        for (book, rows) in ledger.as_object().expect("the ledger's books") {
            // The quest A holds arrived before the game, by the test's own hand.
            let own = if profile == A && book == "quests" { 1 } else { 0 };
            assert_eq!(rows.as_array().map(Vec::len), Some(own), "{profile}'s {book}: {rows}");
        }
    }

    /// The person was paid practice's rates and a quest step, and the visitor nothing.
    async fn assert_practice_pay(app: &App, quest: &str, recorded: &Recorded, won: bool) {
        let jlore = i64::from(if won { JLORE_PRACTICE_WIN } else { JLORE_PRACTICE_LOSS });
        let xp = rewards::game_xp(GameMode::Practice, MOVES.0 as i64, won);
        assert_eq!(game_jlore_paid(app, A).await, jlore);
        assert_eq!(newest_xp(app, A).await, xp);
        assert_eq!(quest_progress(app, A, quest).await, 1);
        let told = recorded.economy.p1.as_ref().expect("the person is told what they were paid");
        assert_eq!((told.jlore, told.xp, told.jlore_capped), (jlore, xp, false));
        assert_eq!(recorded.economy.p2, None);
        assert_no_books(app, B).await;
    }

    async fn assert_nothing_paid(app: &App, quest: &str, recorded: &Recorded) {
        assert_eq!((&recorded.economy.p1, &recorded.economy.p2), (&None, &None));
        assert_eq!(quest_progress(app, A, quest).await, 0);
        assert_no_books(app, A).await;
        assert_no_books(app, B).await;
    }

    async fn assert_left_early_pays_nothing(reason: GameOverReason) {
        for visitor in visitors() {
            for winner in [Winner::P1, Winner::P2] {
                let (app, quest) = game_against(&visitor, false).await;
                let recorded = ends(&app, winner, reason, VISITOR_GAME_PAYS_FROM_TURN - 1).await;
                assert_eq!(recorded.row.reason, reason);
                assert_nothing_paid(&app, &quest, &recorded).await;
            }
        }
    }

    #[tokio::test]
    async fn r10640000_a_win_and_a_loss_against_a_visitor_pay_practice_rates() {
        for visitor in visitors() {
            for (winner, won) in [(Winner::P1, true), (Winner::P2, false)] {
                let (app, quest) = game_against(&visitor, false).await;
                let recorded =
                    ends(&app, winner, GameOverReason::HeroDeath, VISITOR_GAME_PAYS_FROM_TURN + 7).await;
                assert_practice_pay(&app, &quest, &recorded, won).await;
            }
        }
    }

    #[tokio::test]
    async fn r10640000_an_early_concede_pays_nothing() {
        assert_left_early_pays_nothing(GameOverReason::Concede).await;
    }

    #[tokio::test]
    async fn r10640000_an_early_disconnect_pays_nothing() {
        assert_left_early_pays_nothing(GameOverReason::Disconnect).await;
    }

    #[tokio::test]
    async fn r10640000_a_late_concede_or_disconnect_pays_practice_rates() {
        for visitor in visitors() {
            for reason in LEFT {
                for (winner, won) in [(Winner::P1, true), (Winner::P2, false)] {
                    let (app, quest) = game_against(&visitor, false).await;
                    let recorded = ends(&app, winner, reason, VISITOR_GAME_PAYS_FROM_TURN).await;
                    assert_practice_pay(&app, &quest, &recorded, won).await;
                }
            }
        }
    }

    #[tokio::test]
    async fn r10640000_a_short_game_played_out_pays() {
        for visitor in visitors() {
            let (app, quest) = game_against(&visitor, false).await;
            let turns = VISITOR_GAME_PAYS_FROM_TURN - 1;
            let recorded = ends(&app, Winner::P1, GameOverReason::HeroDeath, turns).await;
            assert_practice_pay(&app, &quest, &recorded, true).await;

            // The reaper's draw records no turns at all (R112).
            let (app, quest) = game_against(&visitor, false).await;
            let recorded = ends(&app, Winner::Draw, GameOverReason::MatchCeiling, 0).await;
            assert_practice_pay(&app, &quest, &recorded, false).await;
        }
    }

    #[test]
    fn r10640000_a_visitors_game_counts_no_proficiency_or_fleet() {
        let turns = VISITOR_GAME_PAYS_FROM_TURN;
        let mode = visitor_game_mode(GameMode::Unranked, GameOverReason::HeroDeath, turns);
        let mode = mode.expect("a game played out pays");
        assert!(!counts_proficiency(mode) && !counts_fleet(mode));
        assert!(counts_proficiency(GameMode::Unranked) && counts_fleet(GameMode::Unranked));
    }

    #[tokio::test]
    async fn r10640000_two_people_an_ai_opponent_and_ranked_pay_as_before() {
        let (person, bot) = (json!({}), json!({ "kind": "bot" }));
        for (opponent, ranked, mode) in [
            (&person, false, GameMode::Unranked),
            (&bot, false, GameMode::Unranked),
            (&person, true, GameMode::Ladder),
            (&bot, true, GameMode::Ladder),
        ] {
            for reason in LEFT {
                let (app, quest) = game_against(opponent, ranked).await;
                ends(&app, Winner::P1, reason, 1).await;
                assert_eq!(game_jlore_paid(&app, A).await, i64::from(rewards::game_jlore(mode, Some(true))));
                assert_eq!(newest_xp(&app, A).await, rewards::game_xp(mode, MOVES.0 as i64, true));
                assert_eq!(quest_progress(&app, A, &quest).await, 1);
                let theirs =
                    if opponent == &bot { 0 } else { i64::from(rewards::game_jlore(mode, Some(false))) };
                assert_eq!(game_jlore_paid(&app, B).await, theirs);
            }
        }
    }

    #[tokio::test]
    async fn r10640000_the_cap_note_reads_practice_rates() {
        let win = i64::from(JLORE_PRACTICE_WIN);
        let late = VISITOR_GAME_PAYS_FROM_TURN;
        for visitor in visitors() {
            // What is left of the day's cap, the turn a concede ends the game on, and what each answers.
            for (left, turns, paid, capped) in [
                (win, late, win, false),
                (win - 1, late, win - 1, true),
                (0, late, 0, true),
                (0, late - 1, 0, false),
            ] {
                let (app, _) = game_against(&visitor, false).await;
                let earlier = JLORE_GAMES_DAILY_CAP - left;
                earlier_game_jlore(&app, A, earlier, DAY_ZERO + HOUR).await;
                ends_at(&app, Winner::P1, GameOverReason::Concede, turns, DAY_ZERO + 2 * HOUR).await;
                assert_eq!(game_jlore_paid(&app, A).await, earlier + paid);
                let caps = game_jlore_caps(&app, MATCH_ID).await.expect("the caps are read");
                assert_eq!((caps.p1, caps.p2), (capped, false), "{left} left, over on turn {turns}");
            }
        }
    }
}

// Finished game answer carries payout per seat: tracks moved, level rewards, completed quests.

mod the_answer_carries_what_it_paid {
    use super::*;
    use jackioh_server::api::results::{Recorded, record_result_with_economy};
    use jackioh_server::economy::quests::quest_xp;

    async fn authed() -> (Arc<App>, [String; 2]) {
        let app = test_app().await;
        fresh_store(&app).await;
        for (id, user) in [(A, "user-a"), (B, "user-b")] {
            seed_profile(
                &app,
                json!({ "id": id, "userId": user, "status": "active", "inMatchId": MATCH_ID }),
            )
            .await;
        }
        create_match(&app, MATCH_ID, true, false).await;
        let tokens = [
            add_user(&app, "user-a", "a@example.test", true),
            add_user(&app, "user-b", "b@example.test", true),
        ];
        (app, tokens)
    }

    /// The newest track as `GET /api/tracks` serves it to `token`, and how many levels have paid.
    async fn newest_point(app: &Arc<App>, token: &str) -> (Value, i64) {
        let body = api_expect(200, app, "GET", "/api/tracks", token, Value::Null).await;
        let track = body["tracks"]
            .as_array()
            .expect("the tracks")
            .iter()
            .find(|track| track["setId"] == newest().as_str())
            .cloned()
            .expect("the newest track");
        let point = json!({
            "level": track["level"],
            "xp": track["xp"],
            "levelXp": track["levelXp"],
            "xpToNext": track["xpToNext"],
        });
        (point, track["rewardsClaimed"].as_i64().expect("a count"))
    }

    fn levels_paid(claimed: i64, now_claimed: i64) -> Value {
        Value::Array(
            (claimed + 1..=now_claimed)
                .map(|level| json!({ "level": level, "rewards": to_json(&reward_for_level(level)) }))
                .collect(),
        )
    }

    async fn record_paying(app: &Arc<App>, outcome: TerminalOutcome) -> Recorded {
        record_result_with_economy(
            app,
            RecordResultInput {
                match_id: MATCH_ID.to_owned(),
                seats: seats(),
                outcome,
                turns: 3,
                at: now_ms(),
                last_boards: None,
                final_hash: None,
                conduct: Vec::new(),
            },
        )
        .await
        .expect("the result is written")
    }

    fn a_wins() -> TerminalOutcome {
        play(&[json!({ "type": "play", "card": "test-lethal", "playerId": "p1" })])
    }

    #[tokio::test]
    async fn a_result_answers_each_seat_its_own_tracks_before_and_after_and_the_levels_reached() {
        install_test_cards();
        let (app, [token_a, token_b]) = authed().await;
        // A's newest track one XP short of its third level, its first two paid; B's untouched.
        grant_track(&app, A, newest(), total_xp_for_level(3) - 1, 2, 2).await;
        let before = [newest_point(&app, &token_a).await, newest_point(&app, &token_b).await];
        let mut log = actions_of("p1", 10);
        log.extend(actions_of("p2", 3));
        append_log_to(&app, MATCH_ID, &log).await;
        let recorded = record_paying(&app, a_wins()).await;
        let after = [newest_point(&app, &token_a).await, newest_point(&app, &token_b).await];

        for (index, (seat, won, actions, jlore)) in
            [(PlayerId::P1, true, 10, JLORE_LADDER_WIN), (PlayerId::P2, false, 3, JLORE_LADDER_LOSS)]
                .into_iter()
                .enumerate()
        {
            let ((was, claimed), (now, now_claimed)) = (&before[index], &after[index]);
            assert!(now_claimed > claimed, "{seat}'s game reached a level");
            let paid = recorded.economy[seat].as_ref().unwrap_or_else(|| panic!("{seat} was paid"));
            assert_eq!(
                to_json(paid),
                json!({
                    "jlore": jlore,
                    "xp": game_xp(actions, won),
                    "jloreCapped": false,
                    "tracks": [{
                        "setId": newest().as_str(),
                        "before": was,
                        "after": now,
                        "levels": levels_paid(*claimed, *now_claimed),
                    }],
                    "quests": [],
                }),
                "{seat}"
            );
        }
        // B's track is new to the payout: its first level paid as its first XP landed.
        assert_eq!(before[1].0["level"], json!(SET_TRACK_FIRST_LEVEL));
        assert_eq!(before[1].0["xp"], json!(0));
    }

    #[tokio::test]
    async fn a_game_that_reaches_no_level_answers_no_levels() {
        install_test_cards();
        let (app, [token_a, _]) = authed().await;
        grant_track(&app, A, newest(), total_xp_for_level(2), 2, 2).await;
        let (was, _) = newest_point(&app, &token_a).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 1)).await;
        let lost = TerminalOutcome { winner: Winner::P2, reason: GameOverReason::Concede };
        let recorded = record_paying(&app, lost).await;
        let (now, _) = newest_point(&app, &token_a).await;
        assert_eq!(now["level"], was["level"], "the game reached no level");

        let paid = recorded.economy[PlayerId::P1].clone().expect("A was paid");
        assert_eq!(
            to_json(&paid.tracks),
            json!([{ "setId": newest().as_str(), "before": was, "after": now, "levels": [] }])
        );
        assert_eq!(paid.tracks[0].after.xp - paid.tracks[0].before.xp, game_xp(1, false));
    }

    #[tokio::test]
    async fn a_quest_the_game_completes_is_listed_and_its_xp_is_in_the_same_track_gain() {
        install_test_cards();
        let (app, [token_a, _]) = authed().await;
        let quest_id = hold_quest(&app, A, QuestGoal::WinGames).await;
        let quest = pool().iter().find(|quest| quest.id == quest_id).expect("the held quest is the pool's");
        assert_eq!(quest.target, 1, "one win completes it");
        let held = api_expect(200, &app, "GET", "/api/quests", &token_a, Value::Null).await;
        let named = &held["quests"][0];
        let (was, claimed) = newest_point(&app, &token_a).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 10)).await;
        let recorded = record_paying(&app, a_wins()).await;
        let (now, now_claimed) = newest_point(&app, &token_a).await;

        let paid = recorded.economy[PlayerId::P1].clone().expect("A was paid");
        assert_eq!(
            to_json(&paid.quests),
            json!([{
                "questId": named["questId"],
                "title": named["title"],
                "jlore": named["jlore"],
                "xp": named["xp"],
            }])
        );
        assert_eq!(named["questId"], json!(quest.id));
        // The game's and the quest's XP land as one gain, every level reached listed once, in order.
        assert_eq!(paid.xp, game_xp(10, true));
        assert_eq!(now["xp"].as_i64(), Some(game_xp(10, true) + quest_xp(quest)));
        assert_eq!(
            to_json(&paid.tracks),
            json!([{
                "setId": newest().as_str(),
                "before": was,
                "after": now,
                "levels": levels_paid(claimed, now_claimed),
            }])
        );
    }

    #[tokio::test]
    async fn a_track_the_payout_unlocked_stood_on_its_first_level_before() {
        install_test_cards();
        let (app, [token_a, _]) = authed().await;
        let unlock = SET_TRACK_UNLOCK_LEVEL;
        grant_track(&app, A, newest(), total_xp_for_level(unlock), i64::from(unlock), i64::from(unlock))
            .await;
        let body = api_expect(200, &app, "GET", "/api/tracks", &token_a, Value::Null).await;
        let locked = body["tracks"]
            .as_array()
            .expect("the tracks")
            .iter()
            .find(|track| track["setId"] == second_newest().as_str())
            .cloned()
            .expect("the second track");
        assert_eq!(locked["unlocked"], json!(false));
        append_log_to(&app, MATCH_ID, &actions_of("p1", 1)).await;
        let recorded = record_paying(&app, a_wins()).await;

        let paid = recorded.economy[PlayerId::P1].clone().expect("A was paid");
        let unlocked = track_of(&tracks_of(&app, A).await, second_newest()).expect("it unlocked");
        let sets: Vec<&str> = paid.tracks.iter().map(|gain| gain.set_id.as_str()).collect();
        assert_eq!(sets, vec![second_newest().as_str(), newest().as_str()]);
        assert_eq!(
            to_json(&paid.tracks[0].before),
            json!({
                "level": locked["level"],
                "xp": locked["xp"],
                "levelXp": locked["levelXp"],
                "xpToNext": locked["xpToNext"],
            })
        );
        assert_eq!(paid.tracks[0].before.level, SET_TRACK_FIRST_LEVEL);
        assert_eq!((paid.tracks[0].after.level, paid.tracks[0].after.xp), (unlocked.level, unlocked.xp));
        assert_eq!(to_json(&paid.tracks[0].levels), levels_paid(0, unlocked.rewards_claimed));
    }

    #[tokio::test]
    async fn a_bot_s_side_and_a_repeated_write_answer_no_economy() {
        install_test_cards();
        let app = test_app().await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        seed_profile(&app, json!({ "id": B, "kind": "bot", "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        create_match(&app, MATCH_ID, true, false).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 3)).await;
        let outcome = a_wins();
        let recorded = record_paying(&app, outcome).await;
        assert!(recorded.economy[PlayerId::P1].is_some(), "the person is paid");
        assert_eq!(
            recorded.economy[PlayerId::P2],
            None,
            "a bot's side is paid nothing (R1454), so it is told nothing"
        );

        let again = record_paying(&app, outcome).await;
        assert_eq!(again.row.match_id, MATCH_ID);
        assert_eq!((again.economy.p1, again.economy.p2), (None, None));
    }

    #[tokio::test]
    async fn nothing_is_answered_while_the_economy_is_off() {
        install_test_cards();
        let app = economy_app(false).await;
        fresh_store(&app).await;
        seed_profile(&app, json!({ "id": A, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        seed_profile(&app, json!({ "id": B, "rating": 1000.0, "inMatchId": MATCH_ID })).await;
        create_match(&app, MATCH_ID, true, false).await;
        append_log_to(&app, MATCH_ID, &actions_of("p1", 3)).await;
        let recorded = record_paying(&app, a_wins()).await;
        assert_eq!((recorded.economy.p1, recorded.economy.p2), (None, None));
    }
}
