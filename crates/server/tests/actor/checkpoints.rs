//! #1169: live match checkpoints (SPEC §9.3, §9.5, R768, §10.7): a rebuild resumes from the checkpoint
//! and folds the remaining rows to the same state as a full-log fold.

use serde_json::{Value, json};

use jackioh_engine::config::JLARDS_EDITION;
use jackioh_engine::subsystems::ai_policy::choose_action;
use jackioh_engine::{Action, ActionBody, PerPlayer, PlayerId, Rng, fnv1a32_utf16, reduce, seat_to_act};
use jackioh_server::actor::checkpoint::{
    CheckpointBody, RULES_FINGERPRINT, Refusal, checkpoint_row, verify, verify_other_rules,
};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::engine::{EngineState, Pinned, create_game_args, fold, fold_args, hash_state};
use jackioh_server::actor::match_actor::{MatchActor, opening_state};
use jackioh_server::actor::protocol::SERVER_NONCE_PREFIX;
use jackioh_server::actor::registry::{AttachError, stored_fold_args};
use jackioh_server::actor::telemetry::{
    LIVE_PILOTS, Recorder, replay, replay_from, replay_from_with_bots, replay_with_bots,
};
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{MATCH_CHECKPOINT_MIN_ACTIONS, MATCH_CHECKPOINT_VERSION};
use jackioh_server::db::store::{MatchActionRow, MatchCheckpointRow, MatchRow};

use crate::support::deps::{RecordingLogger, add_user, call, empty_test_app, record_logs};
use crate::support::engine::{begun_game, decks_the_engine_accepts, install_test_cards, real_pool};
use crate::support::store::{fake_ref, from, q, to_json};

const MATCH_ID: &str = "match-checkpoints";
const LOGGED: usize = 40;
const TAIL: usize = 6;
const SEED_SEARCH: usize = 200;
const WHOLE_GAMES: usize = 3;
const WHOLE_GAME_CAP: usize = 400;

type Decks = (Vec<String>, Vec<String>);

fn live_row(seed: &str, decks: &Decks) -> MatchRow {
    let created_at = now_ms();
    from(json!({
        "id": MATCH_ID,
        "seed": seed,
        "players": ["profile-1", "profile-2"],
        "decks": [decks.0, decks.1],
        "catalogVersion": jackioh_cards::catalog_version(),
        "status": "live",
        "createdAt": created_at,
        "finishedAt": null,
        "clocks": serde_json::to_value(initial_clocks(created_at)).expect("serializes"),
    }))
}

fn policy_log(seed: &str, decks: &Decks, length: usize) -> Option<Vec<Action>> {
    let mut state = begun_game(seed, decks.clone());
    let mut policy = Rng::new(&format!("{seed}:policy"), 0);
    let mut log: Vec<Action> = Vec::new();
    while log.len() < length {
        if state.result.is_some() {
            return None;
        }
        let seat = seat_to_act(&state).unwrap_or(state.active);
        let body = choose_action(&state, seat, &mut policy)?;
        let action = Action::new(body, seat, format!("cp-{}", log.len() + 1));
        let result = reduce(&state, &action);
        if let Some(error) = result.error {
            panic!("the policy's move was refused under {seed}: {error}");
        }
        state = result.state;
        log.push(action);
    }
    state.result.is_none().then_some(log)
}

fn game(length: usize) -> (String, Decks, Vec<Action>) {
    let decks = decks_the_engine_accepts(&real_pool(), "checkpoints").1;
    (0..SEED_SEARCH)
        .map(|k| format!("checkpoints-{k}"))
        .find_map(|seed| policy_log(&seed, &decks, length).map(|log| (seed, decks.clone(), log)))
        .expect("a seed whose game outlasts the log")
}

fn rows_of(row: &MatchRow, first: usize, actions: &[Action]) -> Vec<MatchActionRow> {
    actions
        .iter()
        .enumerate()
        .map(|(n, action)| MatchActionRow {
            match_id: row.id.clone(),
            seq: i64::try_from(first + n).expect("a small seq"),
            action: action.clone(),
            at: row.created_at,
        })
        .collect()
}

async fn write_match(app: &App, row: &MatchRow) {
    for n in [1, 2] {
        fake_ref(app).lock().await.seed_profile(json!({
            "id": format!("profile-{n}"),
            "userId": format!("user-{n}"),
            "status": "active",
            "username": format!("P{n}"),
            "rating": 1000,
        }));
    }
    q!(app, matches_create(row));
}

async fn append(app: &App, rows: &[MatchActionRow]) {
    q!(app, matches_append_actions(rows));
}

async fn checkpoints(app: &App) -> Vec<MatchCheckpointRow> {
    fake_ref(app).lock().await.tables.match_checkpoints.clone()
}

async fn set_checkpoint(app: &App, checkpoint: Option<MatchCheckpointRow>) {
    fake_ref(app).lock().await.tables.match_checkpoints = checkpoint.into_iter().collect();
}

async fn logged(app: &App) -> Vec<MatchActionRow> {
    q!(app, matches_actions(MATCH_ID))
}

async fn actor_of(app: &std::sync::Arc<App>) -> MatchActor {
    app.matches.actor_for(app, MATCH_ID).await.expect("the rebuilt actor")
}

fn from_seq(logs: &RecordingLogger) -> Value {
    logs.named("match.rebuilt").last().expect("a rebuild").data["fromSeq"].clone()
}

#[derive(Debug, PartialEq)]
struct Seen {
    state: Value,
    hash: String,
    views: (Value, Value),
    clocks: Value,
    telemetry: Value,
}

/// Telemetry minus live clock readings: `clockLeftMs` is read as each action lands and a fold has no clock,
/// so a played checkpoint differs from a whole-log fold in that field alone.
fn telemetry_without_clocks(actor: &MatchActor) -> Value {
    let mut value = to_json(&actor.telemetry());
    for timing in value.get_mut("actionTimings").and_then(Value::as_array_mut).expect("action timings") {
        timing.as_object_mut().expect("an object").remove("clockLeftMs");
    }
    value
}

async fn seen(actor: &MatchActor) -> Seen {
    actor.idle().await;
    let state = actor.engine_state();
    Seen {
        state: to_json(&state),
        hash: hash_state(&state),
        views: (to_json(&actor.view_for(PlayerId::P1)), to_json(&actor.view_for(PlayerId::P2))),
        clocks: to_json(&actor.clocks()),
        telemetry: to_json(&actor.telemetry()),
    }
}

fn folded(row: &MatchRow, actions: &[Action]) -> EngineState {
    fold(
        Pinned::default(),
        &fold_args(
            create_game_args(&row.seed, &row.decks, None, None, None, row.win_rates.clone(), row.format),
            actions.to_vec(),
        ),
    )
    .state
}

async fn drained(app: &std::sync::Arc<App>) -> (MatchRow, Vec<Action>) {
    let (seed, decks, actions) = game(LOGGED + TAIL + 1);
    let row = live_row(&seed, &decks);
    write_match(app, &row).await;
    append(app, &rows_of(&row, 1, &actions[..LOGGED])).await;
    actor_of(app).await;
    assert_eq!(app.matches.stop_all().await, 1);
    (row, actions)
}

/// R10375001: a Jlards row: nobody's deck, and the edition of the running build, as the queue froze it.
fn jlards_row(seed: &str) -> MatchRow {
    let mut row = live_row(seed, &(Vec::new(), Vec::new()));
    row.jlards_edition = Some(JLARDS_EDITION);
    row
}

/// A Jlards log off its row's opening state, or `None` when the game ends before `length`.
fn jlards_policy_log(seed: &str, row: &MatchRow, length: usize) -> Option<Vec<Action>> {
    let mut state = opening_state(Pinned::default(), row, None);
    let mut policy = Rng::new(&format!("{seed}:jlards-policy"), 0);
    let mut log: Vec<Action> = Vec::new();
    while log.len() < length {
        if state.result.is_some() {
            return None;
        }
        let seat = seat_to_act(&state).unwrap_or(state.active);
        let body = choose_action(&state, seat, &mut policy)?;
        let action = Action::new(body, seat, format!("jl-{seed}-{}", log.len() + 1));
        let result = reduce(&state, &action);
        if let Some(error) = result.error {
            panic!("the policy's move was refused under {seed}: {error}");
        }
        state = result.state;
        log.push(action);
    }
    state.result.is_none().then_some(log)
}

fn jlards_game(length: usize) -> (String, MatchRow, Vec<Action>) {
    (0..SEED_SEARCH)
        .map(|k| format!("checkpoints-jlards-{k}"))
        .find_map(|seed| {
            let row = jlards_row(&seed);
            jlards_policy_log(&seed, &row, length).map(|log| (seed, row, log))
        })
        .expect("a seed whose jlards game outlasts the log")
}

/// The reference fold a Jlards rebuild folds, as `Registry::rebuild` folds it.
fn folded_jlards(row: &MatchRow, actions: &[Action]) -> EngineState {
    fold(Pinned::default(), &stored_fold_args(row, actions.to_vec(), None)).state
}

async fn drained_jlards(app: &std::sync::Arc<App>) -> (MatchRow, Vec<Action>) {
    let (_seed, row, actions) = jlards_game(LOGGED + TAIL + 1);
    write_match(app, &row).await;
    append(app, &rows_of(&row, 1, &actions[..LOGGED])).await;
    actor_of(app).await;
    assert_eq!(app.matches.stop_all().await, 1);
    (row, actions)
}

#[tokio::test(start_paused = true)]
async fn a_drained_match_rebuilds_from_its_checkpoint_as_a_full_fold_rebuilds_it() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, actions) = drained(&app).await;

    let stored = checkpoints(&app).await;
    assert_eq!(stored.len(), 1, "one checkpoint for the drained match");
    let checkpoint = &stored[0];
    assert_eq!(checkpoint.match_id, MATCH_ID);
    assert_eq!(checkpoint.seq, LOGGED as i64);
    assert_eq!(checkpoint.nonce, format!("cp-{LOGGED}"));
    assert_eq!(checkpoint.catalog_version, jackioh_cards::catalog_version());
    assert_eq!(checkpoint.rules, RULES_FINGERPRINT);
    assert_eq!(checkpoint.checkpoint_version, MATCH_CHECKPOINT_VERSION);
    assert_eq!(checkpoint.body_hash, fnv1a32_utf16(&checkpoint.body));
    assert_eq!(logs.named("match.checkpoint.written").len(), 1);

    append(&app, &rows_of(&row, LOGGED + 1, &actions[LOGGED..LOGGED + TAIL])).await;
    let resumed = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(LOGGED));
    let from_checkpoint = seen(&resumed).await;

    app.matches.stop(MATCH_ID).await;
    set_checkpoint(&app, None).await;
    let whole = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    let from_the_log = seen(&whole).await;

    assert_eq!(from_checkpoint, from_the_log);
    assert_eq!(from_checkpoint.hash, hash_state(&folded(&row, &actions[..LOGGED + TAIL])));
    assert!(logs.named("match.checkpoint.refused").is_empty());
    assert!(logs.named("match.fold.errors").is_empty());
    // Each nonce again by its own seat (R4013000: another seat's copy is taken).
    for actor in [&resumed, &whole] {
        for seq in [1, LOGGED + TAIL] {
            let action = &actions[seq - 1];
            assert_eq!(
                to_json(&actor.submit(action.player_id, action.nonce.clone(), ActionBody::EndTurn).await),
                json!({ "type": "ack", "nonce": action.nonce, "seq": seq })
            );
        }
    }
    assert_eq!(logged(&app).await.len(), LOGGED + TAIL);
}

/// #4224: a live match checkpoints every `MATCH_CHECKPOINT_MIN_ACTIONS` rows as it is played, and a
/// crash rebuild resumes from the last periodic one, as a co-op match's does.
#[tokio::test(start_paused = true)]
async fn a_live_match_checkpoints_every_min_actions_rows_as_it_is_played_and_a_crash_resumes_there() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (seed, decks, actions) = game(LOGGED + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    let actor = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));

    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    for (n, action) in actions[..LOGGED].iter().enumerate() {
        let seq = n + 1;
        assert_eq!(
            to_json(&actor.submit(action.player_id, action.nonce.clone(), action.body.clone()).await),
            json!({ "type": "ack", "nonce": action.nonce, "seq": seq }),
            "at seq {seq}"
        );
        if seq == every - 1 {
            actor.idle().await;
            assert!(checkpoints(&app).await.is_empty(), "none before the interval");
        }
        if seq == every {
            actor.idle().await;
            let stored = checkpoints(&app).await;
            assert_eq!(stored.len(), 1);
            assert_eq!(stored[0].seq, MATCH_CHECKPOINT_MIN_ACTIONS);
            assert_eq!(stored[0].nonce, format!("cp-{every}"));
        }
    }
    actor.idle().await;
    let stored = checkpoints(&app).await;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].seq, MATCH_CHECKPOINT_MIN_ACTIONS, "the next is due at twice the interval");
    assert_eq!(logs.named("match.checkpoint.written").len(), 1);

    app.matches.stop(MATCH_ID).await;
    let rebuilt = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(MATCH_CHECKPOINT_MIN_ACTIONS));
    let resumed = seen(&rebuilt).await;

    app.matches.stop(MATCH_ID).await;
    set_checkpoint(&app, None).await;
    let whole = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    let from_the_log = seen(&whole).await;

    assert_eq!(resumed.hash, from_the_log.hash, "state hash");
    assert_eq!(resumed.state, from_the_log.state, "state");
    assert_eq!(resumed.views, from_the_log.views, "views");
    assert_eq!(resumed.clocks, from_the_log.clocks, "clocks");
    assert_eq!(telemetry_without_clocks(&rebuilt), telemetry_without_clocks(&whole), "telemetry");
    assert_eq!(resumed.hash, hash_state(&folded(&row, &actions[..LOGGED])));
    assert!(logs.named("match.checkpoint.refused").is_empty());
    assert!(logs.named("match.fold.errors").is_empty());
    assert!(logs.named("bot.turns.replay_failed").is_empty());
    // §9.3: the nonce map and seq counter are the whole log's on both: a nonce sent again by its own
    // seat gets its original ack (R4013000: another seat's copy is taken).
    for actor in [&rebuilt, &whole] {
        for seq in [1, LOGGED] {
            let action = &actions[seq - 1];
            assert_eq!(
                to_json(&actor.submit(action.player_id, action.nonce.clone(), ActionBody::EndTurn).await),
                json!({ "type": "ack", "nonce": action.nonce, "seq": seq })
            );
        }
    }
    let next = &actions[LOGGED];
    assert_eq!(
        to_json(&rebuilt.submit(next.player_id, next.nonce.clone(), next.body.clone()).await),
        json!({ "type": "ack", "nonce": next.nonce, "seq": LOGGED + 1 })
    );
    assert_eq!(logged(&app).await.len(), LOGGED + 1);

    let seat = seat_to_act(&rebuilt.engine_state()).expect("a seat to act");
    let conceded = rebuilt.submit(seat, "cp-concede".to_string(), ActionBody::Concede).await;
    assert_eq!(to_json(&conceded), json!({ "type": "ack", "nonce": "cp-concede", "seq": LOGGED + 2 }));
    rebuilt.idle().await;
    assert!(rebuilt.engine_state().result.is_some());
    assert!(checkpoints(&app).await.is_empty(), "the ending drops it");
    rebuilt.checkpoint().await;
    assert!(checkpoints(&app).await.is_empty(), "a finished match writes none");
}

async fn play(actor: &MatchActor, first: usize, actions: &[Action]) {
    for (n, action) in actions.iter().enumerate() {
        let seq = first + n;
        assert_eq!(
            to_json(&actor.submit(action.player_id, action.nonce.clone(), action.body.clone()).await),
            json!({ "type": "ack", "nonce": action.nonce, "seq": seq }),
            "at seq {seq}"
        );
    }
    actor.idle().await;
}

fn checkpoint_lines(logs: &RecordingLogger) -> Vec<String> {
    logs.entries()
        .into_iter()
        .map(|entry| entry.event)
        .filter(|event| event.starts_with("match.checkpoint."))
        .collect()
}

/// #4291 (`docs/implicit-states.md`, C3): a periodic checkpoint replaces the drain's older one, and
/// a crash resumes from it.
#[tokio::test(start_paused = true)]
async fn a_periodic_checkpoint_replaces_an_older_one_and_a_crash_resumes_from_it() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    let head = 2 * every;
    let (seed, decks, actions) = game(head + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    append(&app, &rows_of(&row, 1, &actions[..LOGGED])).await;
    actor_of(&app).await;
    assert_eq!(app.matches.stop_all().await, 1);
    assert_eq!(checkpoints(&app).await[0].seq, LOGGED as i64);

    let actor = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(LOGGED));
    play(&actor, LOGGED + 1, &actions[LOGGED..head]).await;
    let stored = checkpoints(&app).await;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].seq, head as i64, "the periodic one replaced the drain's");

    app.matches.stop(MATCH_ID).await;
    let rebuilt = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(head));
    assert_eq!(hash_state(&rebuilt.engine_state()), hash_state(&folded(&row, &actions[..head])));
    assert!(logs.named("match.checkpoint.refused").is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_drain_right_after_a_periodic_checkpoint_keeps_it() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    let (seed, decks, actions) = game(every + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    let actor = actor_of(&app).await;
    play(&actor, 1, &actions[..every]).await;
    let periodic = checkpoints(&app).await;
    assert_eq!(periodic.len(), 1);

    assert_eq!(app.matches.stop_all().await, 1);
    assert_eq!(checkpoints(&app).await, periodic, "the row is unchanged");
    assert_eq!(logs.named("match.checkpoint.written").len(), 1);
    assert_eq!(logs.named("match.checkpoint.kept").len(), 1);
}

/// #4291 (C8): the row that makes a checkpoint due and a concession queued behind it: the queued
/// checkpoint finds the match finished and writes nothing, not even a line.
#[tokio::test(start_paused = true)]
async fn a_match_finishing_while_its_periodic_checkpoint_is_queued_writes_none() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    let (seed, decks, actions) = game(every + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    let actor = actor_of(&app).await;
    play(&actor, 1, &actions[..every - 1]).await;

    let due = &actions[every - 1];
    let seat = due.player_id;
    let (acked, conceded) = tokio::join!(
        actor.submit(due.player_id, due.nonce.clone(), due.body.clone()),
        actor.submit(seat, "cp-concede".to_string(), ActionBody::Concede),
    );
    assert_eq!(to_json(&acked), json!({ "type": "ack", "nonce": due.nonce, "seq": every }));
    assert_eq!(to_json(&conceded), json!({ "type": "ack", "nonce": "cp-concede", "seq": every + 1 }));
    actor.idle().await;
    assert!(actor.engine_state().result.is_some());
    assert!(checkpoints(&app).await.is_empty());
    assert_eq!(checkpoint_lines(&logs), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_checkpoint_of_a_match_another_writer_finished_is_kept_out() {
    use jackioh_server::db::fake::{CallOutcome, FakeTables};
    use jackioh_server::db::store::MatchStatus;

    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    let (seed, decks, actions) = game(every + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    let actor = actor_of(&app).await;
    play(&actor, 1, &actions[..every - 1]).await;
    fake_ref(&app).lock().await.before_call =
        Some(std::sync::Arc::new(|method: &str, tables: &mut FakeTables| {
            if method == "matches.putCheckpoint"
                && let Some(row) = tables.matches.iter_mut().find(|row| row.id == MATCH_ID)
            {
                row.status = MatchStatus::Finished;
            }
            CallOutcome::Proceed
        }));
    play(&actor, every, &actions[every - 1..every]).await;
    fake_ref(&app).lock().await.before_call = None;
    assert!(checkpoints(&app).await.is_empty());
    assert_eq!(logs.named("match.checkpoint.kept").len(), 1);
    assert!(logs.named("match.checkpoint.written").is_empty());
}

/// #4291 (C14): a checkpoint the store fails costs only the shortcut: every row is acked, one warn
/// line says so, and a later rebuild folds the whole log.
#[tokio::test(start_paused = true)]
async fn a_checkpoint_the_store_fails_is_logged_and_the_rebuild_folds_from_the_last_one_stored() {
    use crate::support::store::{fail_on, stop_failing};

    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    let (seed, decks, actions) = game(LOGGED + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    let actor = actor_of(&app).await;
    fail_on(&app, "matches.putCheckpoint", "down").await;
    play(&actor, 1, &actions[..every]).await;
    stop_failing(&app).await;
    let failed = logs.named("match.checkpoint.failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].level, "warn");
    assert!(checkpoints(&app).await.is_empty());

    play(&actor, every + 1, &actions[every..LOGGED]).await;
    app.matches.stop(MATCH_ID).await;
    let rebuilt = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    assert_eq!(hash_state(&rebuilt.engine_state()), hash_state(&folded(&row, &actions[..LOGGED])));
}

async fn yield_a_while() {
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
}

/// #4291 (C10): `stop` lands while the due row waits on the store, so the queued checkpoint finds the host
/// stopped and writes nothing; the next rebuild folds the whole log.
#[tokio::test(start_paused = true)]
async fn a_periodic_checkpoint_queued_when_the_actor_is_stopped_writes_none() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    let (seed, decks, actions) = game(every + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    let actor = actor_of(&app).await;
    play(&actor, 1, &actions[..every - 1]).await;

    let guard = fake_ref(&app).lock().await;
    let due = actions[every - 1].clone();
    let submitting = {
        let actor = actor.clone();
        tokio::spawn(async move { actor.submit(due.player_id, due.nonce, due.body).await })
    };
    yield_a_while().await;
    let stopping = {
        let app = std::sync::Arc::clone(&app);
        tokio::spawn(async move { app.matches.stop(MATCH_ID).await })
    };
    yield_a_while().await;
    assert_eq!(app.matches.live(), Vec::<String>::new());
    drop(guard);
    submitting.await.expect("the submit ran");
    stopping.await.expect("the stop ran");

    assert_eq!(logged(&app).await.len(), every, "the due row was written");
    assert!(checkpoints(&app).await.is_empty());
    assert_eq!(checkpoint_lines(&logs), Vec::<String>::new());
    let rebuilt = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    assert_eq!(hash_state(&rebuilt.engine_state()), hash_state(&folded(&row, &actions[..every])));
}

/// #4291 (C10′, unspecified): `stop` lands once the checkpoint passed its check and its put waits on the
/// store. It is still written at the log's head and the next rebuild resumes from it.
#[tokio::test(start_paused = true)]
async fn a_periodic_checkpoint_in_flight_when_the_actor_is_stopped_is_written() {
    use jackioh_server::db::fake::{CallOutcome, FakeTables};

    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let every = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS).expect("a small count");
    let (seed, decks, actions) = game(every + 1);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    let actor = actor_of(&app).await;
    play(&actor, 1, &actions[..every - 1]).await;

    let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let guard = {
        let mut guard = fake_ref(&app).lock().await;
        let calls = std::sync::Arc::clone(&calls);
        guard.before_call = Some(std::sync::Arc::new(move |method: &str, _: &mut FakeTables| {
            calls.lock().expect("the calls").push(method.to_string());
            CallOutcome::Proceed
        }));
        guard
    };
    let due = actions[every - 1].clone();
    let nonce = due.nonce.clone();
    let submitting = {
        let actor = actor.clone();
        tokio::spawn(async move { actor.submit(due.player_id, due.nonce, due.body).await })
    };
    yield_a_while().await;
    // The store's lock is fair: the holder queued behind the row's write takes it next, so the
    // checkpoint's put, built once the row is acked, waits behind the holder.
    let (held, holding) = tokio::sync::oneshot::channel::<()>();
    let (release, released) = tokio::sync::oneshot::channel::<()>();
    let holder = {
        let app = std::sync::Arc::clone(&app);
        tokio::spawn(async move {
            let _guard = fake_ref(&app).lock().await;
            let _ = held.send(());
            let _ = released.await;
        })
    };
    yield_a_while().await;
    drop(guard);
    holding.await.expect("the holder took the store");
    assert_eq!(
        to_json(&submitting.await.expect("the submit ran")),
        json!({ "type": "ack", "nonce": nonce, "seq": every })
    );
    yield_a_while().await;

    let stopping = {
        let app = std::sync::Arc::clone(&app);
        tokio::spawn(async move { app.matches.stop(MATCH_ID).await })
    };
    yield_a_while().await;
    assert_eq!(app.matches.live(), Vec::<String>::new());
    assert!(!stopping.is_finished(), "the stop waits for the put");
    release.send(()).expect("the holder waits");
    holder.await.expect("the holder ran");
    stopping.await.expect("the stop ran");
    fake_ref(&app).lock().await.before_call = None;

    let calls = calls.lock().expect("the calls").clone();
    let appended =
        calls.iter().rposition(|method| method == "matches.appendActions").expect("the due row's write");
    assert_eq!(calls[appended + 1..], ["matches.putCheckpoint".to_string()]);
    let stored = checkpoints(&app).await;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].seq, every as i64);
    assert_eq!(checkpoint_lines(&logs), vec!["match.checkpoint.written".to_string()]);
    let rebuilt = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(every));
    assert_eq!(hash_state(&rebuilt.engine_state()), hash_state(&folded(&row, &actions[..every])));
}

/// #4291 (C16, unspecified): a refused checkpoint at the log's head is not replaced by the drain's of the
/// same seq (only a later seq replaces), so the next rebuild refuses it again and folds the whole log.
#[tokio::test(start_paused = true)]
async fn a_refused_checkpoint_at_the_logs_head_outlasts_the_drains_good_one() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (_row, _actions) = drained(&app).await;
    let good = checkpoints(&app).await.pop().expect("the drained checkpoint");
    let poison = MatchCheckpointRow { rules: "0000000000000000".to_string(), ..good.clone() };
    set_checkpoint(&app, Some(poison.clone())).await;

    actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    assert_eq!(logs.named("match.checkpoint.refused").len(), 1);
    let kept = logs.named("match.checkpoint.kept").len();
    assert_eq!(app.matches.stop_all().await, 1);
    assert_eq!(logs.named("match.checkpoint.kept").len(), kept + 1);
    assert_eq!(checkpoints(&app).await, vec![poison]);

    actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    assert_eq!(logs.named("match.checkpoint.refused").len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_rebuilt_match_carries_its_sequence_on_and_the_next_drain_moves_its_checkpoint_up() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, actions) = drained(&app).await;
    append(&app, &rows_of(&row, LOGGED + 1, &actions[LOGGED..LOGGED + TAIL])).await;
    let resumed = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(LOGGED));

    let next = &actions[LOGGED + TAIL];
    let seq = LOGGED + TAIL + 1;
    assert_eq!(
        to_json(&resumed.submit(next.player_id, next.nonce.clone(), next.body.clone()).await),
        json!({ "type": "ack", "nonce": next.nonce, "seq": seq })
    );
    assert_eq!(app.matches.stop_all().await, 1);
    let stored = checkpoints(&app).await;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].seq, seq as i64);
    assert_eq!(stored[0].nonce, next.nonce);

    let again = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(seq));
    assert_eq!(hash_state(&again.engine_state()), hash_state(&folded(&row, &actions[..seq])));
}

#[tokio::test(start_paused = true)]
async fn a_checkpoint_that_fails_a_check_is_refused_and_the_whole_log_is_folded() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (_row, _actions) = drained(&app).await;
    let good = checkpoints(&app).await.pop().expect("the drained checkpoint");

    set_checkpoint(&app, None).await;
    let reference = seen(&actor_of(&app).await).await;
    assert_eq!(from_seq(&logs), json!(0));

    let rehashed =
        |body: String| MatchCheckpointRow { body_hash: fnv1a32_utf16(&body), body, ..good.clone() };
    let poisons: Vec<(&str, MatchCheckpointRow)> = vec![
        ("version", MatchCheckpointRow { checkpoint_version: MATCH_CHECKPOINT_VERSION + 1, ..good.clone() }),
        ("rules", MatchCheckpointRow { rules: "0000000000000000".to_string(), ..good.clone() }),
        ("catalog", MatchCheckpointRow { catalog_version: "v0.0.1-old".to_string(), ..good.clone() }),
        ("seq", MatchCheckpointRow { seq: LOGGED as i64 + 5, ..good.clone() }),
        ("nonce", MatchCheckpointRow { nonce: "not-logged".to_string(), ..good.clone() }),
        ("hash", MatchCheckpointRow { body_hash: "00000000".to_string(), ..good.clone() }),
        ("body", rehashed("{".to_string())),
        ("shape", rehashed(good.body.replacen('{', "{\"stale\":1,", 1))),
    ];
    for (n, (reason, poison)) in poisons.into_iter().enumerate() {
        app.matches.stop(MATCH_ID).await;
        let seq = poison.seq;
        set_checkpoint(&app, Some(poison)).await;
        let rebuilt = seen(&actor_of(&app).await).await;
        assert_eq!(rebuilt, reference, "a checkpoint refused for its {reason}");
        assert_eq!(from_seq(&logs), json!(0), "{reason}");
        let refused = logs.named("match.checkpoint.refused");
        assert_eq!(refused.len(), n + 1, "{reason}");
        let entry = refused.last().expect("the refusal");
        assert_eq!(entry.level, "warn");
        assert_eq!(
            entry.data,
            json!({ "matchId": MATCH_ID, "seq": seq, "reason": reason }),
            "only the reason, never the body"
        );
    }
}

/// R10375001: a checkpoint of another edition than its row's is refused, under both 1v1 checks.
/// The matching pairs pass: a Jlards body with its row's edition, a duel body with a row of none.
#[tokio::test(start_paused = true)]
async fn r10375001_a_checkpoint_of_another_edition_than_its_rows_is_refused() {
    install_test_cards();
    let japp = empty_test_app().await;
    let (jrow, _jactions) = drained_jlards(&japp).await;
    let jgood = checkpoints(&japp).await.pop().expect("the drained jlards checkpoint");
    let jlog = logged(&japp).await;
    let dapp = empty_test_app().await;
    let (drow, _dactions) = drained(&dapp).await;
    let dgood = checkpoints(&dapp).await.pop().expect("the drained duel checkpoint");
    let dlog = logged(&dapp).await;

    assert!(verify(&jgood, &jrow, &jlog).is_ok());
    assert!(verify_other_rules(&jgood, &jrow, &jlog).is_ok());
    assert!(verify(&dgood, &drow, &dlog).is_ok());
    assert!(verify_other_rules(&dgood, &drow, &dlog).is_ok());

    let jrow_other = MatchRow { jlards_edition: Some(JLARDS_EDITION + 1), ..jrow.clone() };
    let jrow_none = MatchRow { jlards_edition: None, ..jrow.clone() };
    let drow_some = MatchRow { jlards_edition: Some(JLARDS_EDITION), ..drow.clone() };
    for (checkpoint, row, log) in
        [(&jgood, &jrow_other, &jlog), (&jgood, &jrow_none, &jlog), (&dgood, &drow_some, &dlog)]
    {
        assert_eq!(verify(checkpoint, row, log).err(), Some(Refusal::Edition));
        assert_eq!(verify_other_rules(checkpoint, row, log).err(), Some(Refusal::Edition));
    }
}

/// R10375001: a drained Jlards match on the running edition rebuilds from its checkpoint to the same
/// state as a whole-log fold, as a duel match's does.
#[tokio::test(start_paused = true)]
async fn r10375001_a_jlards_match_rebuilds_from_its_checkpoint_as_a_full_fold_rebuilds_it() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, actions) = drained_jlards(&app).await;

    let stored = checkpoints(&app).await;
    assert_eq!(stored.len(), 1, "one checkpoint for the drained jlards match");
    assert_eq!(stored[0].seq, LOGGED as i64);
    assert_eq!(row.jlards_edition, Some(JLARDS_EDITION));

    append(&app, &rows_of(&row, LOGGED + 1, &actions[LOGGED..LOGGED + TAIL])).await;
    let resumed = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(LOGGED));
    let from_checkpoint = seen(&resumed).await;

    app.matches.stop(MATCH_ID).await;
    set_checkpoint(&app, None).await;
    let whole = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    let from_the_log = seen(&whole).await;

    assert_eq!(from_checkpoint, from_the_log);
    assert_eq!(from_checkpoint.hash, hash_state(&folded_jlards(&row, &actions[..LOGGED + TAIL])));
    assert!(logs.named("match.checkpoint.refused").is_empty());
    assert!(logs.named("match.fold.errors").is_empty());
    // Each nonce again by its own seat (R4013000: another seat's copy is taken).
    for actor in [&resumed, &whole] {
        for seq in [1, LOGGED + TAIL] {
            let action = &actions[seq - 1];
            assert_eq!(
                to_json(&actor.submit(action.player_id, action.nonce.clone(), ActionBody::EndTurn).await),
                json!({ "type": "ack", "nonce": action.nonce, "seq": seq })
            );
        }
    }
    assert_eq!(logged(&app).await.len(), LOGGED + TAIL);
}

/// R10807001: a game rebuilt after a restart, from its checkpoint or from its whole log, is at the level of its row.
#[tokio::test(start_paused = true)]
async fn r10807001_a_restart_keeps_the_level() {
    install_test_cards();
    for complexity in [1, 2, 3] {
        let app = empty_test_app().await;
        let seed = format!("checkpoints-level-{complexity}");
        let row = MatchRow { jlards_complexity: Some(complexity), ..jlards_row(&seed) };
        let actions = jlards_policy_log(&seed, &row, LOGGED).expect("a game longer than the log");
        write_match(&app, &row).await;
        append(&app, &rows_of(&row, 1, &actions)).await;
        let level = |actor: &MatchActor| actor.engine_state().jlards.expect("a game of the mode").complexity;
        let whole = actor_of(&app).await;
        assert_eq!(level(&whole), complexity);
        let hash = seen(&whole).await.hash;
        assert_eq!(app.matches.stop_all().await, 1);
        assert_eq!(checkpoints(&app).await.len(), 1);
        let resumed = actor_of(&app).await;
        assert_eq!((level(&resumed), seen(&resumed).await.hash), (complexity, hash));
    }
}

/// R10375001: the row on the running edition and a rehashed body on another: the rebuild refuses the
/// checkpoint for its edition and folds the whole log.
#[tokio::test(start_paused = true)]
async fn r10375001_a_rebuild_refuses_a_checkpoint_of_another_edition_and_folds_the_whole_log() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, actions) = drained_jlards(&app).await;
    let good = checkpoints(&app).await.pop().expect("the drained jlards checkpoint");
    let mut body: CheckpointBody = serde_json::from_str(&good.body).expect("the stored body reads back");
    body.state.jlards.as_mut().expect("a jlards body").edition = JLARDS_EDITION + 1;
    let poison = checkpoint_row(&row, good.seq, &good.nonce, &body, good.at).expect("a body serializes");
    set_checkpoint(&app, Some(poison)).await;

    let rebuilt = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    let refused = logs.named("match.checkpoint.refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(
        refused[0].data,
        json!({ "matchId": MATCH_ID, "seq": LOGGED, "reason": "edition" }),
        "only the reason, never the body"
    );
    let refused_state = seen(&rebuilt).await;

    app.matches.stop(MATCH_ID).await;
    set_checkpoint(&app, None).await;
    let whole = seen(&actor_of(&app).await).await;
    assert_eq!(refused_state, whole);
    assert_eq!(refused_state.hash, hash_state(&folded_jlards(&row, &actions[..LOGGED])));
}

/// A live match as a deploy that raises `JLARDS_EDITION` finds it: the fold refuses its setup before C20's way is tried.
#[tokio::test(start_paused = true)]
async fn a_live_jlards_match_of_another_edition_rebuilds_into_no_actor() {
    install_test_cards();
    let app = empty_test_app().await;
    let (row, _actions) = drained_jlards(&app).await;
    let good = checkpoints(&app).await.pop().expect("the drained jlards checkpoint");
    let other_edition = JLARDS_EDITION + 1;
    let mut body: CheckpointBody = serde_json::from_str(&good.body).expect("the stored body reads back");
    body.state.jlards.as_mut().expect("a jlards body").edition = other_edition;
    let row = MatchRow { jlards_edition: Some(other_edition), ..row };
    let stored = checkpoint_row(&row, good.seq, &good.nonce, &body, good.at).expect("a body serializes");
    set_checkpoint(&app, Some(MatchCheckpointRow { rules: OTHER_RULES.to_string(), ..stored })).await;
    {
        let mut fake = fake_ref(&app).lock().await;
        let held = fake.tables.matches.iter_mut().find(|held| held.id == MATCH_ID).expect("the match");
        held.jlards_edition = Some(other_edition);
    }

    for _ in 0..2 {
        match app.matches.actor_for(&app, MATCH_ID).await {
            Err(AttachError::Internal(message)) => assert!(message.contains("edition"), "{message}"),
            Err(other) => panic!("an internal error was expected, not {other}"),
            Ok(_) => panic!("the match was rebuilt"),
        }
    }
    assert!(app.matches.live().is_empty());
    assert_eq!(logged(&app).await.len(), LOGGED);
}

/// R8433000: rewrites the logged row `seq` as an attack by no unit under its own nonce, so the log's fold
/// refuses it, as a build whose rules changed refuses a row the match was played with.
async fn plant_refused_row(app: &App, seq: i64) {
    let mut fake = fake_ref(app).lock().await;
    let row = fake
        .tables
        .match_actions
        .iter_mut()
        .find(|row| row.match_id == MATCH_ID && row.seq == seq)
        .expect("the logged row");
    row.action = from(json!({
        "type": "attack", "attackerId": "no-such-card", "targetId": "hero-p2",
        "playerId": "p1", "nonce": row.action.nonce,
    }));
}

const OTHER_RULES: &str = "0000000000000000";
const PLANTED: i64 = 3;

/// R8433000: the drained match, its checkpoint stamped with another rules build.
async fn drained_under_other_rules(app: &std::sync::Arc<App>) -> (MatchRow, Vec<Action>, MatchCheckpointRow) {
    let (row, actions) = drained(app).await;
    let good = checkpoints(app).await.pop().expect("the drained checkpoint");
    let other = MatchCheckpointRow { rules: OTHER_RULES.to_string(), ..good };
    set_checkpoint(app, Some(other.clone())).await;
    (row, actions, other)
}

#[tokio::test(start_paused = true)]
async fn r8433000_a_rebuild_whose_whole_fold_refuses_resumes_from_a_checkpoint_of_other_rules() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, actions, _other) = drained_under_other_rules(&app).await;
    plant_refused_row(&app, PLANTED).await;

    let rebuilt = actor_of(&app).await;
    assert_eq!(
        hash_state(&rebuilt.engine_state()),
        hash_state(&folded(&row, &actions[..LOGGED])),
        "the state the drain stored, as its players saw it"
    );
    assert_eq!(from_seq(&logs), json!(LOGGED));
    assert!(logs.named("match.checkpoint.refused").is_empty());
    let resumed = logs.named("match.checkpoint.resumed");
    assert_eq!(resumed.len(), 1);
    assert_eq!(
        resumed[0].data,
        json!({ "matchId": MATCH_ID, "seq": LOGGED, "reason": "rules" }),
        "only the seq and the reason, never the body"
    );
    let reports = app.bug_reports.recorded();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].title.contains("(Rebuild/"), "{}", reports[0].title);
    assert!(reports[0].body.contains(&format!("| {PLANTED} | p1 | `attack` |")), "{}", reports[0].body);
    assert!(!reports[0].body.contains("no-such-card"), "{}", reports[0].body);

    // The match plays on from it: the next logged row lands after the log's head.
    let next = &actions[LOGGED];
    assert_eq!(
        to_json(&rebuilt.submit(next.player_id, next.nonce.clone(), next.body.clone()).await),
        json!({ "type": "ack", "nonce": next.nonce, "seq": LOGGED + 1 })
    );
    assert_eq!(hash_state(&rebuilt.engine_state()), hash_state(&folded(&row, &actions[..=LOGGED])));
}

#[tokio::test(start_paused = true)]
async fn r8433000_a_rebuild_whose_whole_fold_is_clean_folds_it_over_a_checkpoint_of_other_rules() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, actions, other) = drained_under_other_rules(&app).await;

    let rebuilt = actor_of(&app).await;
    assert_eq!(hash_state(&rebuilt.engine_state()), hash_state(&folded(&row, &actions[..LOGGED])));
    assert_eq!(from_seq(&logs), json!(0), "#1169: the whole log, folded under this build");
    let refused = logs.named("match.checkpoint.refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].data, json!({ "matchId": MATCH_ID, "seq": other.seq, "reason": "rules" }));
    assert!(logs.named("match.checkpoint.resumed").is_empty());
    assert!(app.bug_reports.recorded().is_empty());
}

#[tokio::test(start_paused = true)]
async fn r8433000_a_checkpoint_failing_a_check_besides_the_rules_is_never_resumed() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (_row, _actions, other) = drained_under_other_rules(&app).await;
    set_checkpoint(&app, Some(MatchCheckpointRow { body_hash: "00000000".to_string(), ..other })).await;
    plant_refused_row(&app, PLANTED).await;

    actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    assert_eq!(logs.named("match.checkpoint.refused").len(), 1);
    assert!(logs.named("match.checkpoint.resumed").is_empty());
    let reports = app.bug_reports.recorded();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].body.contains(&format!("| {PLANTED} | p1 | `attack` |")), "{}", reports[0].body);
}

/// R8433000: a checkpoint of other rules on another edition than its row's fails another check too,
/// so a whole fold that refuses a row never resumes from it and folds the whole log.
#[tokio::test(start_paused = true)]
async fn r8433000_a_checkpoint_of_other_rules_and_another_edition_is_never_resumed() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, _actions) = drained_jlards(&app).await;
    let good = checkpoints(&app).await.pop().expect("the drained jlards checkpoint");
    let mut body: CheckpointBody = serde_json::from_str(&good.body).expect("the stored body reads back");
    body.state.jlards.as_mut().expect("a jlards body").edition = JLARDS_EDITION + 1;
    let other = MatchCheckpointRow {
        rules: OTHER_RULES.to_string(),
        ..checkpoint_row(&row, good.seq, &good.nonce, &body, good.at).expect("a body serializes")
    };
    set_checkpoint(&app, Some(other.clone())).await;
    plant_refused_row(&app, PLANTED).await;
    assert_eq!(
        verify_other_rules(&other, &row, &logged(&app).await).err(),
        Some(Refusal::Edition),
        "the resume path refuses the edition too"
    );

    actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(0));
    // `verify` refuses the rules build first, as ever; the edition check in `verify_other_rules` is
    // what keeps the resume from happening.
    let refused = logs.named("match.checkpoint.refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].data, json!({ "matchId": MATCH_ID, "seq": other.seq, "reason": "rules" }));
    assert!(logs.named("match.checkpoint.resumed").is_empty());
    let reports = app.bug_reports.recorded();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].body.contains(&format!("| {PLANTED} | p1 | `attack` |")), "{}", reports[0].body);
}

#[tokio::test(start_paused = true)]
async fn a_short_match_writes_no_checkpoint() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let short = usize::try_from(MATCH_CHECKPOINT_MIN_ACTIONS - 1).expect("a small count");
    let (seed, decks, actions) = game(short);
    let row = live_row(&seed, &decks);
    write_match(&app, &row).await;
    append(&app, &rows_of(&row, 1, &actions)).await;
    actor_of(&app).await;
    assert_eq!(app.matches.stop_all().await, 1);
    assert!(checkpoints(&app).await.is_empty());
    assert!(logs.named("match.checkpoint.written").is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_match_ending_after_a_checkpoint_rebuild_drops_it_and_its_replay_folds_the_whole_log() {
    install_test_cards();
    let logs = record_logs();
    let app = empty_test_app().await;
    let (row, actions) = drained(&app).await;
    append(&app, &rows_of(&row, LOGGED + 1, &actions[LOGGED..LOGGED + TAIL])).await;
    let resumed = actor_of(&app).await;
    assert_eq!(from_seq(&logs), json!(LOGGED));

    let seat = seat_to_act(&resumed.engine_state()).expect("a seat to act");
    let conceded = resumed.submit(seat, "cp-concede".to_string(), ActionBody::Concede).await;
    assert_eq!(to_json(&conceded), json!({ "type": "ack", "nonce": "cp-concede", "seq": LOGGED + TAIL + 1 }));
    resumed.idle().await;
    assert!(resumed.engine_state().result.is_some());
    assert!(checkpoints(&app).await.is_empty(), "the ending drops it");
    let seqs: Vec<i64> = logged(&app).await.iter().map(|row| row.seq).collect();
    assert_eq!(seqs, (1..=(LOGGED + TAIL + 1) as i64).collect::<Vec<i64>>());

    let token = add_user(&app, "user-1", "user-1@example.test", true);
    let (status, _headers, body) =
        call(&app, "GET", &format!("/api/replays/{MATCH_ID}"), Some(&token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total"], json!(LOGGED + TAIL + 2), "{body}");
}

#[tokio::test(start_paused = true)]
async fn a_recorder_read_back_from_a_checkpoint_carries_on_as_replaying_the_whole_log() {
    install_test_cards();
    let _logs = record_logs();
    let (seed, decks, actions) = game(LOGGED);
    let row = live_row(&seed, &decks);
    let rows = rows_of(&row, 1, &actions);
    let at = 20;

    let saved: Recorder = serde_json::from_str(
        &serde_json::to_string(&replay(Pinned::default(), &row, &rows[..at], None).0).expect("serializes"),
    )
    .expect("reads back");
    let resumed = replay_from(Pinned::default(), saved, folded(&row, &actions[..at]), &rows[at..]);
    let whole = replay(Pinned::default(), &row, &rows, None);
    assert_eq!(resumed.1, 0);
    assert_eq!(whole.1, 0);
    assert_eq!(resumed.0.finish(&LIVE_PILOTS, None), whole.0.finish(&LIVE_PILOTS, None));
    assert!(!whole.0.finish(&LIVE_PILOTS, None).action_timings.is_empty());
}

#[tokio::test(start_paused = true)]
async fn bot_turns_carried_on_from_a_checkpoint_equal_the_whole_logs() {
    install_test_cards();
    let _logs = record_logs();
    let (seed, decks, actions) = game(LOGGED);
    let row = live_row(&seed, &decks);
    // R1452: p2 is a bot; its moves are `srv-bot-…` actions.
    let actions: Vec<Action> = actions
        .into_iter()
        .enumerate()
        .map(|(n, action)| match action.player_id {
            PlayerId::P2 => Action { nonce: format!("{SERVER_NONCE_PREFIX}bot-{}", n + 1), ..action },
            PlayerId::P1 => action,
        })
        .collect();
    let mut rows = rows_of(&row, 1, &actions);
    let at = 20;
    // A refused row inserted in the tail: an attack by no unit, which `reduce` refuses. Inserting
    // rather than replacing keeps every later row applying as generated, so exactly one row refuses.
    rows.insert(
        at + 2,
        MatchActionRow {
            match_id: row.id.clone(),
            seq: 0,
            action: from(json!({
                "type": "attack", "attackerId": "no-such-card", "targetId": "hero-p2",
                "playerId": "p1", "nonce": "cp-refused",
            })),
            at: row.created_at,
        },
    );
    for (n, row) in rows.iter_mut().enumerate() {
        row.seq = i64::try_from(n + 1).expect("a small seq");
    }

    let (saved_recorder, saved_moved, saved_refused) =
        replay_with_bots(Pinned::default(), &row, &rows[..at], None);
    let whole = replay_with_bots(Pinned::default(), &row, &rows, None);
    let resumed = replay_from_with_bots(
        Pinned::default(),
        saved_recorder,
        folded(&row, &actions[..at]),
        &rows[at..],
        saved_moved,
    );
    assert_eq!(saved_refused, 0, "the prefix is clean");
    assert_eq!(whole.2, 1, "the tail's refused row");
    assert_eq!(resumed.2, whole.2, "refused count");
    assert_eq!(resumed.1, whole.1, "per-seat bot-move turns");
    assert!(whole.1.p2.is_some(), "the bot moved");
    assert_eq!(resumed.0.finish(&LIVE_PILOTS, None), whole.0.finish(&LIVE_PILOTS, None), "recorder");
    assert!(!whole.0.finish(&LIVE_PILOTS, None).action_timings.is_empty());

    // R677: after a seat swap the bot's moves land on the other home.
    let mut swapped = folded(&row, &actions[..at]);
    swapped.seat_swaps = Some(1);
    let opening = replay(Pinned::default(), &row, &[], None).0;
    let (_, moved, _) =
        replay_from_with_bots(Pinned::default(), opening, swapped, &rows[at..], PerPlayer::new(None, None));
    assert_eq!(moved.p1, whole.1.p2, "the bot's turn reads on the swapped home");
    assert_eq!(moved.p2, whole.1.p1, "nothing reads on the bot's old home");
}

#[tokio::test(start_paused = true)]
async fn every_state_of_a_whole_game_checkpoints_and_passes_its_checks() {
    install_test_cards();
    let _logs = record_logs();
    let decks = decks_the_engine_accepts(&real_pool(), "checkpoints").1;
    for k in 0..WHOLE_GAMES {
        let seed = format!("checkpoints-whole-{k}");
        let row = live_row(&seed, &decks);
        let mut state = begun_game(&seed, decks.clone());
        let mut policy = Rng::new(&format!("{seed}:policy"), 0);
        let mut recorder = replay(Pinned::default(), &row, &[], None).0;
        let mut rows: Vec<MatchActionRow> = Vec::new();
        while state.result.is_none() && rows.len() < WHOLE_GAME_CAP {
            let seat = seat_to_act(&state).unwrap_or(state.active);
            let body = choose_action(&state, seat, &mut policy).expect("a move");
            let seq = rows.len() + 1;
            let action = Action::new(body, seat, format!("cp-{seq}"));
            rows.extend(rows_of(&row, seq, std::slice::from_ref(&action)));
            recorder = replay_from(Pinned::default(), recorder, state.clone(), &rows[seq - 1..]).0;
            let result = reduce(&state, &action);
            assert!(result.error.is_none(), "{seed} at seq {seq}: {:?}", result.error);
            state = result.state;

            let body = CheckpointBody {
                state: state.clone(),
                telemetry: recorder.clone(),
                bot_moved_turn: PerPlayer::new(None, Some(state.turn)),
            };
            let checkpoint = checkpoint_row(&row, seq as i64, &action.nonce, &body, row.created_at)
                .expect("a checkpoint serializes");
            let read = verify(&checkpoint, &row, &rows).unwrap_or_else(|refusal| {
                panic!("{seed} at seq {seq}: refused for its {}", refusal.as_str())
            });
            assert_eq!(hash_state(&read.state), hash_state(&state), "{seed} at seq {seq}");
        }
    }
}

/// Every root `build.rs` hashes into `RULES_FINGERPRINT` exists. Cargo reads a missing `rerun-if-changed`
/// path as changed, so one dead root recompiled this crate on every `cargo` call (#3436).
#[test]
fn the_rules_fingerprints_roots_all_exist() {
    let build = include_str!("../../build.rs");
    let list = build
        .split_once("const RULES: &[&str] = &[")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| list)
        .expect("build.rs declares RULES");
    let roots: Vec<&str> =
        list.lines().filter_map(|line| line.trim().strip_prefix('"')?.split('"').next()).collect();
    assert!(roots.contains(&"../engine/src"), "the scan found no root: {roots:?}");
    let missing: Vec<&str> = roots
        .iter()
        .copied()
        .filter(|root| !std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(root).exists())
        .collect();
    assert!(
        missing.is_empty(),
        "build.rs hashes roots that do not exist, so Cargo recompiles the crate on every call: {missing:?}"
    );
}
