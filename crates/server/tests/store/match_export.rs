//! `jackioh-server match-export` (`src/cli/match_export.rs`, SPEC §9.3, R258, R433, R3049000, R1285000): a
//! stored match is written as the file `cargo jackioh replay` folds, exactly as the server folds it. Every
//! test runs on the fake store; the Postgres side of the three reads is `contract.rs`'s.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::duos::{DuosReplayInput, duos_fold, duos_legal_actions, duos_seats_to_act};
use jackioh_engine::wire::DuosAction;
use jackioh_engine::{ActionBody, PLAYER_IDS, PlayerId, ReplayInput, WinRateRow, WinRateTable};
use jackioh_server::actor::engine::{Pinned, deal_random_deck, fold, hash_state, legal_actions};
use jackioh_server::actor::registry::stored_fold_args;
use jackioh_server::app::{App, now_ms};
use jackioh_server::cli::match_export::{export, parse_args};
use jackioh_server::db::store::{Db, MatchStatus, QueueMode, StartMatchInput, Ticket};
use jackioh_server::duos::engine::{self as duos_engine, TeamBChoices};
use jackioh_server::duos::store::{DuosActionRow, DuosChoice, DuosMatch, action_json};
use jackioh_shared::host::duos::ai_forbidden;

use crate::support::test_app::{TEST_CATALOG_VERSION, test_app};

const P1: &str = "profile-1";
const P2: &str = "profile-2";
const MATCH_ID: &str = "match-export-1";
const SEED: &str = "match-export-seed";
/// Played before the concession: enough that a refused action would show.
const PLAYED_ACTIONS: usize = 14;

fn fake_data(app: &App) -> &Arc<tokio::sync::Mutex<jackioh_server::db::fake::FakeData>> {
    match &app.db {
        Db::Fake(data) => data,
        Db::Pg(..) => panic!("the test app runs on the fake store"),
    }
}

async fn world() -> Arc<App> {
    jackioh_cards::register_all();
    let app = test_app().await;
    {
        let mut data = fake_data(&app).lock().await;
        data.seed_profile(json!({ "id": P1, "rating": 1000 }));
        data.seed_profile(json!({ "id": P2, "rating": 1000 }));
    }
    app
}

/// The two queue tickets a match in `mode` was paired from (§9.5): what tells the registry its mode.
async fn paired_tickets(app: &App, match_id: &str, mode: &str) {
    let mut data = fake_data(app).lock().await;
    for profile_id in [P1, P2] {
        let ticket: Ticket = serde_json::from_value(json!({
            "id": format!("ticket-{match_id}-{profile_id}"),
            "profileId": profile_id,
            "rating": 1000,
            "mode": mode,
            "deck": [],
            "trio": null,
            "catalogVersion": TEST_CATALOG_VERSION,
            "enqueuedAt": 0,
            "status": "matched",
            "matchId": match_id,
        }))
        .expect("a Ticket");
        data.tables.tickets.push(ticket);
    }
}

/// A snapshot that names real cards, so it is not the empty table.
fn snapshot_of(decks: &(Vec<String>, Vec<String>)) -> WinRateTable {
    WinRateTable {
        cards: decks.0.iter().take(3).map(|id| WinRateRow { id: id.clone(), wins: 30, games: 40 }).collect(),
        ..WinRateTable::default()
    }
}

/// An All Random 1v1 match started with a non-empty snapshot, played for `PLAYED_ACTIONS` actions and
/// conceded, so it is finished with its `final_hash`.
async fn finished_all_random_match(app: &Arc<App>) {
    paired_tickets(app, MATCH_ID, "random").await;
    let decks = (
        deal_random_deck(&format!("{SEED}:p1-deck"), None),
        deal_random_deck(&format!("{SEED}:p2-deck"), None),
    );
    let input: StartMatchInput = serde_json::from_value(json!({
        "matchId": MATCH_ID,
        "seed": SEED,
        "catalogVersion": TEST_CATALOG_VERSION,
        "ranked": false,
        "seats": [
            { "profileId": P1, "player": "p1", "deck": decks.0 },
            { "profileId": P2, "player": "p2", "deck": decks.1 },
        ],
        "winRates": snapshot_of(&decks),
    }))
    .expect("a StartMatchInput");
    app.matches.start(app, input).await.expect("the match starts");
    let actor = app.matches.actor_for(app, MATCH_ID).await.expect("the actor");
    let pinned = Pinned::of(TEST_CATALOG_VERSION).expect("this build's catalog");

    for step in 0..PLAYED_ACTIONS {
        let state = actor.engine_state();
        let (seat, body) = PLAYER_IDS
            .into_iter()
            .find_map(|seat| {
                let legal: Vec<ActionBody> = legal_actions(pinned, &state, seat)
                    .into_iter()
                    .filter(|body| !matches!(body, ActionBody::Concede))
                    .collect();
                let chosen =
                    legal.iter().find(|body| !matches!(body, ActionBody::EndTurn)).or(legal.first()).cloned();
                chosen.map(|body| (seat, body))
            })
            .expect("a seat with a legal action");
        let reply = actor.submit(seat, format!("play-{step}"), body).await;
        let reply = serde_json::to_value(&reply).expect("ServerMessage serializes");
        assert_eq!(reply["type"], json!("ack"), "action {step} by {seat}: {reply}");
    }
    let reply = actor.submit(PlayerId::P1, "concede".to_string(), ActionBody::Concede).await;
    assert_eq!(serde_json::to_value(&reply).expect("a reply")["type"], json!("ack"));
    actor.idle().await;
}

async fn row_of(app: &App) -> jackioh_server::db::store::MatchRow {
    let mut tx = app.db.begin(None).await.expect("begin");
    let row = tx.matches_get(MATCH_ID).await.expect("read").expect("a match row");
    tx.commit().await.expect("commit");
    row
}

fn hash_of(file: &Value) -> (String, usize) {
    let input: ReplayInput = serde_json::from_value(file.clone()).expect("the file reads as a ReplayInput");
    let pinned = Pinned::of(file["catalogVersion"].as_str().expect("a catalogVersion")).expect("pinned");
    let folded = fold(pinned, &input);
    (hash_state(&folded.state), folded.errors.len())
}

#[tokio::test(start_paused = true)]
async fn exports_an_all_random_match_that_folds_to_its_final_hash() {
    let app = world().await;
    finished_all_random_match(&app).await;
    let row = row_of(&app).await;
    assert_eq!(row.status, MatchStatus::Finished);
    let final_hash = row.final_hash.clone().expect("a finished match keeps its hash");
    assert!(row.win_rates.as_ref().is_some_and(|table| !table.cards.is_empty()), "a non-empty snapshot");

    let file = export(&app.db, MATCH_ID).await.expect("the export");
    assert_eq!(file["finalHash"], json!(final_hash));
    assert_eq!(file["catalogVersion"], json!(TEST_CATALOG_VERSION));
    assert_eq!(
        jackioh_cards::versions::scheme_of(&file),
        jackioh_engine::config::VERSIONS_SCHEME,
        "R1371000: `cargo jackioh replay` reads an unmarked file's catalogVersion as a pre-retcon name"
    );
    assert_eq!(file["dealt"], json!(["p1", "p2"]), "All Random deals both decks");
    assert!(file["winRates"]["cards"].as_array().is_some_and(|cards| !cards.is_empty()));
    assert_eq!(file["log"].as_array().map(Vec::len), Some(PLAYED_ACTIONS + 1));

    let (hash, refused) = hash_of(&file);
    assert_eq!(refused, 0, "no action refused");
    assert_eq!(hash, final_hash, "the fold the server recorded");
}

#[tokio::test(start_paused = true)]
async fn the_export_without_win_rates_or_dealt_folds_to_another_hash() {
    let app = world().await;
    finished_all_random_match(&app).await;
    let final_hash = row_of(&app).await.final_hash.expect("a hash");
    let file = export(&app.db, MATCH_ID).await.expect("the export");
    assert_eq!(hash_of(&file).0, final_hash);

    for field in ["winRates", "dealt"] {
        let mut without = file.clone();
        without.as_object_mut().expect("an object").remove(field);
        assert_ne!(hash_of(&without).0, final_hash, "the fold without {field} agrees: it would not matter");
    }
}

#[tokio::test(start_paused = true)]
async fn the_rebuild_and_the_export_share_one_helper() {
    let app = world().await;
    finished_all_random_match(&app).await;
    let (row, log) = {
        let mut tx = app.db.begin(None).await.expect("begin");
        let row = tx.matches_get(MATCH_ID).await.expect("read").expect("a row");
        let log = tx.matches_actions(MATCH_ID).await.expect("read");
        tx.commit().await.expect("commit");
        (row, log.into_iter().map(|entry| entry.action).collect::<Vec<_>>())
    };
    let args = stored_fold_args(&row, log, Some(QueueMode::Random));
    let mut file = export(&app.db, MATCH_ID).await.expect("the export");
    for key in ["catalogVersion", "finalHash", "versions"] {
        file.as_object_mut().expect("an object").remove(key);
    }
    assert_eq!(
        file,
        serde_json::to_value(&args).expect("FoldArgs serialize"),
        "the export is the helper's args"
    );
}

#[tokio::test(start_paused = true)]
async fn names_an_unknown_id() {
    let app = world().await;
    let error = export(&app.db, "no-such-match").await.expect_err("nothing to export");
    assert!(error.to_string().contains("no-such-match"), "{error}");
}

#[tokio::test(start_paused = true)]
async fn names_a_purged_log() {
    let app = world().await;
    finished_all_random_match(&app).await;
    fake_data(&app).lock().await.tables.match_actions.clear();
    let error = export(&app.db, MATCH_ID).await.expect_err("the log is gone");
    let text = error.to_string();
    assert!(text.contains(MATCH_ID) && text.contains("purged"), "{text}");
}

#[test]
fn a_missing_a_second_or_an_unknown_argument_is_refused_with_the_usage() {
    let args = |list: &[&str]| list.iter().map(|arg| (*arg).to_string()).collect::<Vec<_>>();
    for bad in [&[][..], &["a", "b"], &["a", "--bogus=1"], &["a", "--out"]] {
        let error = parse_args(&args(bad)).expect_err("refused").to_string();
        assert!(error.contains("Usage: jackioh-server match-export"), "{bad:?}: {error}");
    }
    let parsed = parse_args(&args(&["m-1", "--out=match.json"])).expect("parses");
    assert_eq!(
        (parsed.match_id.as_str(), parsed.out.as_deref()),
        ("m-1", Some(std::path::Path::new("match.json")))
    );
}

/// The binary itself: the subcommand is listed by `--help`, and with `DATABASE_URL` unset it fails with the
/// message every subcommand gives, exit 1.
#[test]
fn the_subcommand_is_listed_and_an_unset_database_url_fails_as_the_others_do() {
    let binary = env!("CARGO_BIN_EXE_jackioh-server");
    let help = std::process::Command::new(binary).arg("--help").output().expect("runs --help");
    assert!(String::from_utf8_lossy(&help.stdout).contains("match-export"), "--help lists it");

    let run = std::process::Command::new(binary)
        .args(["match-export", "some-match"])
        .env_remove("DATABASE_URL")
        .output()
        .expect("runs match-export");
    assert_eq!(run.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("DATABASE_URL is not set"), "{stderr}");
    assert!(run.stdout.is_empty(), "nothing on stdout");
}

/// A co-op match row as a join writes one, with the first `length` legal moves of its game logged.
fn coop_match(length: usize) -> (DuosMatch, Vec<DuosActionRow>) {
    let random = DuosChoice::Random { lean: None };
    let seed = "match-export-coop";
    let options = duos_engine::match_options(
        duos_engine::Pinned::default(),
        jackioh_cards::catalog_version(),
        seed,
        TeamBChoices::Ai(jackioh_engine::config::Difficulty::Easy),
        &random,
        &random,
    );
    let row = DuosMatch {
        id: "coop-export-1".to_string(),
        seed: seed.to_string(),
        a1: P1.to_string(),
        a2: P2.to_string(),
        b1: String::new(),
        b2: String::new(),
        difficulty: jackioh_engine::config::Difficulty::Easy,
        options,
        created_at: now_ms(),
        ended_at: None,
        result: None,
    };
    let pinned = duos_engine::Pinned::default();
    let mut state =
        duos_engine::create_and_begin(pinned, &duos_engine::create_options(&row)).expect("begins");
    let mut rows = Vec::new();
    for seq in 1..=length {
        let seat = *duos_seats_to_act(&state).first().expect("a seat to act");
        let legal: Vec<_> = pinned
            .run(|| duos_legal_actions(&state, seat))
            .into_iter()
            .filter(|body| !ai_forbidden(body))
            .collect();
        let action = DuosAction {
            seat,
            nonce: format!("coop-{seq}"),
            body: legal.first().expect("a legal move").clone(),
            judged: Vec::new(),
        };
        let result = duos_engine::reduce(pinned, &state, &action);
        assert!(result.error.is_none(), "{:?}", result.error);
        state = result.state;
        rows.push(DuosActionRow {
            match_id: row.id.clone(),
            seq: i64::try_from(seq).expect("small"),
            nonce: action.nonce.clone(),
            action: action_json(action.seat, &action.nonce, &action.body).expect("serializes"),
            at: row.created_at,
        });
    }
    (row, rows)
}

#[tokio::test(start_paused = true)]
async fn exports_a_co_op_match_as_options_and_log() {
    let app = world().await;
    let (row, rows) = coop_match(4);
    {
        let mut tx = app.db.begin(None).await.expect("begin");
        tx.duos_matches_create(&row).await.expect("create");
        for action in &rows {
            tx.duos_actions_append(action).await.expect("append");
        }
        tx.commit().await.expect("commit");
    }
    let file = export(&app.db, &row.id).await.expect("the export");
    let keys: Vec<&String> = file.as_object().expect("an object").keys().collect();
    assert_eq!(keys, ["log", "options", "versions"], "{{options, log}} and the R1371000 marker");
    assert_eq!(
        jackioh_cards::versions::scheme_of(&file),
        jackioh_engine::config::VERSIONS_SCHEME,
        "R1371000: the co-op file is marked too"
    );
    assert_eq!(file["options"]["seed"], json!(row.seed), "the seed rides in the options");
    assert_eq!(
        file["options"]["catalogVersion"],
        json!(row.options.catalog_version),
        "`cargo jackioh replay` pins a co-op file by options.catalogVersion"
    );
    assert_eq!(file["log"].as_array().map(Vec::len), Some(4));
    let input: DuosReplayInput = serde_json::from_value(file).expect("reads as a DuosReplayInput");
    let folded = jackioh_server::duos::engine::fold(duos_engine::Pinned::default(), &input);
    assert_eq!(folded.refused_at, None);
    let direct = duos_fold(&input);
    assert_eq!(direct.refused_at, None);
}

#[tokio::test(start_paused = true)]
async fn names_a_co_op_match_whose_log_was_purged() {
    let app = world().await;
    let (row, _) = coop_match(0);
    {
        let mut tx = app.db.begin(None).await.expect("begin");
        tx.duos_matches_create(&row).await.expect("create");
        tx.duos_matches_finish(&row.id, &json!({ "winner": "a" }), now_ms()).await.expect("finish");
        tx.commit().await.expect("commit");
    }
    let text = export(&app.db, &row.id).await.expect_err("purged").to_string();
    assert!(text.contains(&row.id) && text.contains("purged"), "{text}");
}
