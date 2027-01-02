//! Live game records for card statistics (SPEC §9.11, R376, R378, R9988001; SURFACE §11.3).
//! Records filed after result under start patch (R388) without blocking result delivery.

use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use indexmap::IndexMap;

use jackioh_engine::testkit::{clear_overrides, register_shipped};
use jackioh_engine::{PlayerId, ShippedCatalog};
use jackioh_server::actor::ws_server::{Socket, SocketFrame};
use jackioh_server::api::game_records::{fold_pending, refile_live_game};
use jackioh_server::api::results::record_result;
use jackioh_server::api::retention::{refile_unfiled, run_purge};
use jackioh_server::app::App;
use jackioh_server::config::GAME_RECORD_REFILE_GRACE_SECONDS;
use jackioh_server::db::store::{
    FoldedRecords, MatchSeat, StartMatchInput, StoreError, UnreadableGameRecord,
};

use crate::support::common::real_decks;
use crate::support::deps::{TestAppOptions, record_logs, test_app, test_app_with};
use crate::support::store::{fake_lock, from, q, to_json};

const MATCH_ID: &str = "match-records";
const P1: &str = "profile-1";
const P2: &str = "profile-2";
const STARTED_ON: &str = "v-started";

#[derive(Clone, Default)]
struct LogLines(Arc<StdMutex<Vec<u8>>>);

impl std::io::Write for LogLines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log buffer").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for LogLines {
    type Writer = LogLines;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl LogLines {
    fn count(&self, event: &str) -> usize {
        let text = String::from_utf8_lossy(&self.0.lock().expect("log buffer")).into_owned();
        let needle = format!("\"{event}\"");
        text.lines().filter(|line| line.contains(&needle)).count()
    }
}

fn log_lines() -> (LogLines, tracing::subscriber::DefaultGuard) {
    let lines = LogLines::default();
    let subscriber = tracing_subscriber::fmt().json().with_writer(lines.clone()).finish();
    let guard = crate::support::deps::set_log_default(subscriber);
    (lines, guard)
}

// A client on the match protocol

struct Client {
    seat: &'static str,
    socket: Socket,
    frames: mpsc::Receiver<SocketFrame>,
    view: Option<Value>,
    sent: u32,
}

impl Client {
    fn new(seat: &'static str) -> Client {
        let (socket, frames) = Socket::channel();
        Client { seat, socket, frames, view: None, sent: 0 }
    }

    fn absorb(&mut self, text: &str) -> Value {
        let frame: Value = serde_json::from_str(text).expect("every frame is JSON");
        if frame["type"] == "view" {
            self.view = Some(frame["view"].clone());
        }
        frame
    }

    async fn frame(&mut self) -> Value {
        loop {
            match self.frames.recv().await {
                Some(SocketFrame::Text(text)) => return self.absorb(&text),
                Some(SocketFrame::Close { .. }) => {}
                None => panic!("{}'s socket is gone", self.seat),
            }
        }
    }

    async fn current_view(&mut self) -> Value {
        while let Ok(out) = self.frames.try_recv() {
            if let SocketFrame::Text(text) = out {
                self.absorb(&text);
            }
        }
        while self.view.is_none() {
            self.frame().await;
        }
        self.view.clone().unwrap_or(Value::Null)
    }

    async fn act(&mut self, mut action: Value) -> Value {
        self.sent += 1;
        let nonce = format!("{}-n{}", self.seat, self.sent);
        action["nonce"] = json!(nonce);
        self.socket.receive(json!({ "type": "action", "action": action }).to_string());
        loop {
            let frame = self.frame().await;
            let kind = frame["type"].as_str().unwrap_or("");
            if (kind == "ack" || kind == "error") && frame["nonce"] == json!(nonce) {
                return frame;
            }
        }
    }

    /// R265: keep the whole opening hand.
    async fn keep_hand(&mut self) {
        let view = self.current_view().await;
        let keep: Vec<Value> = view["you"]["hand"]
            .as_array()
            .map(|hand| hand.iter().map(|card| card["instanceId"].clone()).collect())
            .unwrap_or_default();
        let answer = self.act(json!({ "type": "mulligan", "keep": keep })).await;
        assert_eq!(answer["type"], "ack", "{}'s mulligan: {answer}", self.seat);
    }
}

struct Harness {
    app: Arc<App>,
    decks: (Vec<String>, Vec<String>),
    p1: Client,
    p2: Client,
}

/// The two queue tickets a match in `mode` was paired from (§9.5).
async fn paired_tickets(app: &App, mode: &str) {
    for profile_id in [P1, P2] {
        q!(
            app,
            tickets_insert(&from(json!({
                "id": format!("ticket-{profile_id}"),
                "profileId": profile_id,
                "rating": 1000,
                "mode": mode,
                "deck": [],
                "trio": null,
                "catalogVersion": app.catalog.version,
                "enqueuedAt": 0,
                "status": "matched",
                "matchId": MATCH_ID,
            })))
        );
    }
}

/// A live match on the real registry and results writer, paired from two `mode` tickets (or, with `None`,
/// from nothing a mode can be read off), both seats' sockets attached.
async fn live_match(mode: Option<&str>) -> Harness {
    live_match_on(mode, None).await
}

async fn live_match_on(mode: Option<&str>, catalog_version: Option<&str>) -> Harness {
    live_match_in(test_app().await, mode, catalog_version).await
}

async fn live_match_in(app: Arc<App>, mode: Option<&str>, catalog_version: Option<&str>) -> Harness {
    live_match_in_format(app, mode, catalog_version, None).await
}

/// `live_match_in`, the match dealt in `format` (R6370000).
async fn live_match_in_format(
    app: Arc<App>,
    mode: Option<&str>,
    catalog_version: Option<&str>,
    format: Option<jackioh_engine::Format>,
) -> Harness {
    {
        let mut data = fake_lock(&app).await;
        data.seed_profile(json!({ "id": P1, "inMatchId": MATCH_ID }));
        data.seed_profile(json!({ "id": P2, "inMatchId": MATCH_ID }));
    }
    if let Some(mode) = mode {
        paired_tickets(&app, mode).await;
    }
    let decks = real_decks();
    app.matches
        .start(
            &app,
            StartMatchInput {
                match_id: MATCH_ID.to_string(),
                seed: "seed-records".to_string(),
                catalog_version: catalog_version.map_or_else(|| app.catalog.version.clone(), str::to_string),
                // R10638000: a short game that is not ranked files nothing.
                ranked: true,
                seats: (
                    MatchSeat {
                        profile_id: P1.to_string(),
                        player: PlayerId::P1,
                        deck: decks.0.clone(),
                        portrait: None,
                        deck_slots: None,
                    },
                    MatchSeat {
                        profile_id: P2.to_string(),
                        player: PlayerId::P2,
                        deck: decks.1.clone(),
                        portrait: None,
                        deck_slots: None,
                    },
                ),
                mode: None,
                stake: None,
                win_rates: None,
                format,
                automated: (false, false),
                jlards_complexity: None,
            },
        )
        .await
        .expect("the match starts");
    let p1 = Client::new("p1");
    let p2 = Client::new("p2");
    app.matches.attach(&app, MATCH_ID, P1, p1.socket.clone()).await.expect("p1 attaches");
    app.matches.attach(&app, MATCH_ID, P2, p2.socket.clone()).await.expect("p2 attaches");
    Harness { app, decks, p1, p2 }
}

/// Lets the actor finish what the last action started: the result, the record and the finish.
async fn wait_finished(app: &App, match_id: &str) {
    for _ in 0..500 {
        let row = q!(app, matches_get(match_id));
        if row.as_ref().map(to_json).is_some_and(|row| row["status"] == "finished") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    panic!("match {match_id} never finished");
}

async fn play_to_concession(h: &mut Harness) {
    h.p1.keep_hand().await;
    h.p2.keep_hand().await;
    let conceded = h.p2.act(json!({ "type": "concede" })).await;
    assert_eq!(conceded["type"], "ack", "the concession: {conceded}");
    wait_finished(&h.app, MATCH_ID).await;
}

async fn results_for(app: &App, match_id: &str) -> usize {
    usize::from(q!(app, results_get_by_match(match_id)).is_some())
}

async fn game_records(app: &App) -> Value {
    to_json(&fake_lock(app).await.tables.game_records)
}

// live game records (§9.11)

mod live_game_records {
    use super::*;

    /// R6370000: a format game's record names its format, and a game of every set's names none. That the
    /// record's fold plays the format is a unit test in `src/api/game_records.rs`.
    #[tokio::test(start_paused = true)]
    async fn r6370000_the_game_record_names_the_format() {
        let mut h =
            live_match_in_format(test_app().await, Some("random"), None, Some(jackioh_engine::Format::Core))
                .await;
        play_to_concession(&mut h).await;
        let records = game_records(&h.app).await;
        let record = &records.as_array().expect("a list")[0];
        assert_eq!(record["format"], "core", "{record}");
        assert_eq!(record["game"]["reason"], "concede");
        // A game of every set files none, as every record before R6370000.
        let mut h = live_match(Some("random")).await;
        play_to_concession(&mut h).await;
        let records = game_records(&h.app).await;
        assert!(records[0].get("format").is_none(), "{records}");
    }

    #[tokio::test(start_paused = true)]
    async fn r376_files_a_finished_match_once_its_result_is_in_its_mode_the_patch_two_human_pilots_and_the_game()
     {
        let (logs, _guard) = log_lines();
        let mut h = live_match(Some("random")).await;
        play_to_concession(&mut h).await;

        assert_eq!(results_for(&h.app, MATCH_ID).await, 1);
        let records = game_records(&h.app).await;
        let records = records.as_array().expect("a list");
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(record["id"], MATCH_ID);
        assert_eq!(record["source"], "live");
        assert_eq!(record["mode"], "random");
        assert_eq!(record["patch"], jackioh_cards::catalog_version());
        assert_eq!(record["pilots"], json!({ "p1": "human", "p2": "human" }));
        let game = &record["game"];
        assert_eq!(game["winner"], "p1");
        assert_eq!(game["reason"], "concede");
        assert!(game["first"] == "p1" || game["first"] == "p2", "first: {}", game["first"]);
        assert!(game["turns"].as_i64().is_some(), "turns: {}", game["turns"]);
        assert_eq!(game["seats"]["p1"]["deck"], json!(h.decks.0));
        assert_eq!(game["seats"]["p2"]["deck"], json!(h.decks.1));
        assert_eq!(game["seats"]["p1"]["played"], json!([]));
        assert_eq!(game["seats"]["p2"]["played"], json!([]));
        assert_eq!(logs.count("game.recorded"), 1);
        // R1367000: a server that knows no deployed commit files no build.
        assert!(record.get("build").is_none(), "build: {}", record["build"]);
    }

    /// R1367000: a deploy files its commit as the build of every game it records; two people played
    /// this one, so the build names no AI generation.
    #[tokio::test(start_paused = true)]
    async fn r1367000_files_the_deployed_commit_as_the_records_build() {
        let app = test_app_with(TestAppOptions {
            env: vec![("DEPLOYED_COMMIT".to_string(), "0123abcdef".to_string())],
            ..TestAppOptions::default()
        })
        .await;
        let mut h = live_match_in(app, Some("random"), None).await;
        play_to_concession(&mut h).await;
        let records = game_records(&h.app).await;
        assert_eq!(records[0]["build"], json!({ "commit": "0123abcdef" }));
    }

    #[tokio::test(start_paused = true)]
    async fn r376_files_a_game_once_however_many_times_its_result_is_written() {
        let mut h = live_match(Some("bo1")).await;
        play_to_concession(&mut h).await;
        let again = record_result(
            &h.app,
            from(json!({
                "matchId": MATCH_ID,
                "seats": [
                    { "profileId": P1, "player": "p1", "deck": h.decks.0 },
                    { "profileId": P2, "player": "p2", "deck": h.decks.1 },
                ],
                "outcome": { "winner": "p1", "reason": "concede" },
                "turns": 3,
                "at": 0,
            })),
        )
        .await;
        assert!(again.is_ok(), "a second write is a no-op, not an error");

        assert_eq!(results_for(&h.app, MATCH_ID).await, 1);
        let records = game_records(&h.app).await;
        assert_eq!(records.as_array().map(Vec::len), Some(1));
        assert_eq!(records[0]["mode"], "bo1");
        assert!(refile_live_game(&h.app, MATCH_ID).await.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn r376_never_costs_a_result_a_failed_record_is_logged_and_the_result_stands() {
        let (logs, _guard) = log_lines();
        let mut h = live_match(Some("bo1")).await;
        fake_lock(&h.app).await.on_call = Some(Arc::new(|method: &str| {
            if method == "gameRecords.insert" {
                return Err(StoreError::Other("the records table is gone".to_string()));
            }
            Ok(())
        }));
        play_to_concession(&mut h).await;

        assert_eq!(results_for(&h.app, MATCH_ID).await, 1);
        let row = q!(h.app, matches_get(MATCH_ID)).map(|row| to_json(&row));
        assert_eq!(row.map(|row| row["status"].clone()), Some(json!("finished")));
        assert_eq!(game_records(&h.app).await, json!([]));
        assert_eq!(logs.count("game.record.failed"), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r376_files_nothing_for_a_match_no_ticket_room_or_series_made() {
        let (logs, _guard) = log_lines();
        let mut h = live_match(None).await;
        play_to_concession(&mut h).await;

        assert_eq!(results_for(&h.app, MATCH_ID).await, 1);
        assert_eq!(game_records(&h.app).await, json!([]));
        assert_eq!(logs.count("game.record.skipped"), 1);
        assert!(refile_live_game(&h.app, "no-such-match").await.is_none());
        assert_eq!(logs.count("game.record.skipped"), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn r376_alerts_on_a_log_that_does_not_reach_the_result_it_ended_with() {
        let (logs, _guard) = log_lines();
        let mut h = live_match(Some("bo1")).await;
        play_to_concession(&mut h).await;
        {
            let mut data = fake_lock(&h.app).await;
            data.tables.game_records.clear();
            // The last action, the one that ended the game, goes missing from the log.
            data.tables.match_actions.pop();
        }

        assert!(refile_live_game(&h.app, MATCH_ID).await.is_none());
        assert_eq!(logs.count("game.record.unfinished"), 1);
        assert_eq!(logs.count("game.record.rules_changed"), 0);
        let reports = h.app.bug_reports.recorded();
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(reports[0].title.contains("(FinishedLog/"), "{}", reports[0].title);
    }

    /// R9985000: rules changed since an earlier version may refuse its log by design, so that is no bug.
    #[tokio::test(start_paused = true)]
    async fn r9985000_an_earlier_versions_log_that_misses_its_result_is_logged_and_files_nothing() {
        let (logs, _guard) = log_lines();
        jackioh_cards::register_all();
        register_shipped(vec![ShippedCatalog::new(
            STARTED_ON,
            jackioh_cards::CATALOG.clone(),
            IndexMap::new(),
        )]);
        let mut h = live_match_on(Some("bo1"), Some(STARTED_ON)).await;
        play_to_concession(&mut h).await;
        let result = q!(h.app, results_get_by_match(MATCH_ID)).map(|result| to_json(&result));
        assert!(result.is_some());
        {
            let mut data = fake_lock(&h.app).await;
            data.tables.game_records.clear();
            // The concession that ended the game becomes an attack the engine refuses.
            let last = data.tables.match_actions.last_mut().expect("the concession's row");
            last.action = from(json!({
                "type": "attack", "attackerId": "no-such-card", "targetId": "hero-p1",
                "playerId": "p2", "nonce": last.action.nonce,
            }));
        }

        assert!(refile_live_game(&h.app, MATCH_ID).await.is_none());
        clear_overrides();
        assert_eq!(game_records(&h.app).await, json!([]));
        assert_eq!(logs.count("game.record.rules_changed"), 1);
        assert_eq!(logs.count("game.record.unfinished"), 0);
        assert!(h.app.bug_reports.recorded().is_empty(), "{:?}", h.app.bug_reports.recorded());
        let after = q!(h.app, results_get_by_match(MATCH_ID)).map(|result| to_json(&result));
        assert_eq!(after, result, "its result stands");
    }

    #[tokio::test(start_paused = true)]
    async fn r376_r388_files_a_game_under_the_patch_it_started_on_not_the_build_that_finished_it() {
        jackioh_cards::register_all();
        register_shipped(vec![ShippedCatalog::new(
            STARTED_ON,
            jackioh_cards::CATALOG.clone(),
            IndexMap::new(),
        )]);
        let mut h = live_match_on(Some("bo1"), Some(STARTED_ON)).await;
        play_to_concession(&mut h).await;

        let records = game_records(&h.app).await;
        let records = records.as_array().expect("a list");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["patch"], json!(STARTED_ON));
        clear_overrides();
    }

    #[tokio::test]
    async fn r376_files_a_live_game_under_the_newest_patch_of_r388s_list() {
        let list: Vec<Value> =
            serde_json::from_str(include_str!("../../../cards/patches/patches.json")).expect("patches.json");
        // The list's order is the order of versions, never a comparison of the strings (R388).
        let newest = list.last().and_then(|entry| entry["version"].as_str()).expect("a newest version");
        assert_eq!(jackioh_cards::catalog_version(), newest);
    }

    async fn past_the_grace() {
        tokio::time::advance(Duration::from_secs(
            u64::try_from(GAME_RECORD_REFILE_GRACE_SECONDS).expect("a grace") + 1,
        ))
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn r1596000_the_retention_pass_files_a_record_whose_first_write_failed() {
        let (logs, _guard) = log_lines();
        let app = test_app_with(TestAppOptions {
            env: vec![("DEPLOYED_COMMIT".into(), "0123abcdef".into())],
            ..TestAppOptions::default()
        })
        .await;
        let mut h = live_match_in(app, Some("bo1"), None).await;
        fake_lock(&h.app).await.on_call = Some(Arc::new(|method: &str| {
            if method == "gameRecords.insert" {
                return Err(StoreError::Other("the records table is gone".to_string()));
            }
            Ok(())
        }));
        play_to_concession(&mut h).await;

        assert_eq!(logs.count("game.record.failed"), 1);
        fake_lock(&h.app).await.on_call = None;
        assert_eq!(game_records(&h.app).await, json!([]));

        assert_eq!(refile_unfiled(&h.app).await.expect("the refile"), 0);
        assert_eq!(game_records(&h.app).await, json!([]));

        past_the_grace().await;
        let purge = tokio::spawn(run_purge(Arc::clone(&h.app)));
        for _ in 0..500 {
            if logs.count("game_records.refiled") == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert_eq!(logs.count("game_records.refiled"), 1);
        purge.abort();

        let records = game_records(&h.app).await;
        let records = records.as_array().expect("a list");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["id"], MATCH_ID);
        assert_eq!(records[0]["mode"], "bo1");
        assert_eq!(records[0]["game"]["reason"], "concede");
        // R1367000: the refile names no build: the filing deploy did not play the game.
        assert!(records[0].get("build").is_none(), "build: {}", records[0]["build"]);
        assert!(fake_lock(&h.app).await.tables.game_record_ledger[MATCH_ID].folded);
        assert_eq!(fake_lock(&h.app).await.tables.stats_totals.records.values().sum::<i64>(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r1596000_the_retention_pass_leaves_a_filed_record_as_it_is() {
        let (logs, _guard) = log_lines();
        let mut h = live_match(Some("bo1")).await;
        play_to_concession(&mut h).await;
        let filed = game_records(&h.app).await;
        assert_eq!(filed.as_array().map(Vec::len), Some(1));

        past_the_grace().await;
        assert_eq!(refile_unfiled(&h.app).await.expect("the refile"), 0);

        assert_eq!(game_records(&h.app).await, filed);
        assert_eq!(logs.count("game.recorded"), 1);
        assert_eq!(fake_lock(&h.app).await.tables.stats_totals.records.values().sum::<i64>(), 1);
    }

    /// R1715000: a record the fold cannot read is alerted once, after its batch committed, and a
    /// later fold meets it no more.
    #[tokio::test]
    async fn r1715000_the_fold_alerts_once_on_each_record_it_sets_aside() {
        let logs = record_logs();
        let app = test_app().await;
        let message = "pilots is not an object";
        {
            let mut data = fake_lock(&app).await;
            data.tables.unreadable_game_records.insert("a-unreadable".to_string(), message.to_string());
        }
        let unreadable =
            UnreadableGameRecord { id: "a-unreadable".to_string(), message: message.to_string() };

        let done = fold_pending(&app.db).await.expect("the fold");
        assert_eq!(done, FoldedRecords { folded: 0, unreadable: vec![unreadable] });
        let alerts = logs.named("game_records.fold_poison");
        assert_eq!(alerts.len(), 1, "{alerts:?}");
        assert_eq!(alerts[0].level, "alert");
        assert_eq!(alerts[0].data["data"], json!({ "recordId": "a-unreadable", "message": message }));
        assert!(fake_lock(&app).await.tables.game_record_ledger["a-unreadable"].folded);

        assert_eq!(fold_pending(&app.db).await.expect("the fold again"), FoldedRecords::default());
        assert_eq!(logs.named("game_records.fold_poison").len(), 1);
    }
}

/// R9988001: The Last Meow (FvH #82) asks for more by each Felinor of its owner's deck they were shown.
mod r9988001_a_dealt_deck_folds_unseen {
    use super::*;
    use jackioh_engine::testkit::*;
    use jackioh_server::db::store::MatchActionRow;

    const ID: &str = "felinorsvshumans-082";
    const DECK_FELINOR: &str = "core-043";

    /// An All Random game's log: p1, dealt a deck with the Meow and one Felinor, plays the Meow for its
    /// printed cost while the Felinor waits unseen in its deck, then concedes. `None`: `seed` deals no such turn.
    fn unseen_meow_game(seed: &str, decks: &(Vec<String>, Vec<String>)) -> Option<Vec<Action>> {
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            dealt: Some(vec![PlayerId::P1, PlayerId::P2]),
            ..CreateGameOptions::default()
        }))
        .state;
        let mut log: Vec<Action> = Vec::new();
        for _ in 0..60 {
            let player = seat_to_act(&state)?;
            let holds = |cards: &[CardInstance], id: &str| cards.iter().any(|card| card.def_id == id);
            let side = &state.players[player];
            let legal = legal_actions(&state, player);
            let meow = legal
                .iter()
                .find(|body| {
                    matches!(body, ActionBody::Play { instance_id, .. }
                    if side.hand.iter().any(|card| card.id == *instance_id && card.def_id == ID))
                })
                .filter(|_| holds(&side.library, DECK_FELINOR))
                .cloned();
            let played = meow.is_some();
            let body = match meow {
                Some(play) => play,
                None if state.mulligan.is_some() => {
                    ActionBody::Mulligan { keep: side.hand.iter().map(|card| card.id.clone()).collect() }
                }
                None => ActionBody::EndTurn,
            };
            for (body, last) in [(body, false), (ActionBody::Concede, true)] {
                if last && !played {
                    break;
                }
                let action = Action::new(body, player, format!("meow-{}", log.len()));
                let result = reduce(&state, &action);
                if result.error.is_some() {
                    return None;
                }
                log.push(action);
                state = result.state;
            }
            if played {
                return Some(log);
            }
        }
        None
    }

    /// `DECK_SIZE` cards for each seat: Core Units, and in p1's the Meow and the Felinor.
    fn meow_decks() -> (Vec<String>, Vec<String>) {
        let size = usize::try_from(DECK_SIZE).expect("a deck size");
        let units: Vec<String> = jackioh_cards::CATALOG
            .values()
            .filter(|def| def.set == SetName::Core && def.type_ == CardType::Unit && !def.token)
            .filter(|def| !def.tags.contains(&Tag::Felinor))
            .map(|def| def.id.clone())
            .take(size)
            .collect();
        let mut p1 = vec![ID.to_string(), DECK_FELINOR.to_string()];
        p1.extend(units.iter().take(size - 2).cloned());
        (p1, units)
    }

    #[tokio::test(start_paused = true)]
    async fn r9988001_an_all_random_games_record_folds_with_its_dealt_seats() {
        jackioh_cards::register_all();
        let decks = meow_decks();
        let (seed, log) = (0..200)
            .map(|n| format!("r9988001-{n}"))
            .find_map(|seed| unseen_meow_game(&seed, &decks).map(|log| (seed, log)))
            .expect("some seed deals the turn");
        let mut h = live_match(Some("random")).await;
        play_to_concession(&mut h).await;
        {
            // The finished match becomes that game.
            let mut data = fake_lock(&h.app).await;
            data.tables.game_records.clear();
            data.tables.game_record_ledger.clear();
            let row = data.tables.matches.iter_mut().find(|row| row.id == MATCH_ID).expect("the match");
            row.seed = seed;
            row.decks = decks;
            row.win_rates = None;
            data.tables.match_actions = log
                .into_iter()
                .zip(1..)
                .map(|(action, seq)| MatchActionRow { match_id: MATCH_ID.to_string(), seq, action, at: 0 })
                .collect();
        }

        let record = refile_live_game(&h.app, MATCH_ID).await.expect("the record");
        assert_eq!(record.game.seats.p1.played, [ID]);
    }
}
