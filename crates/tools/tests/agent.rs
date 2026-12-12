//! `cargo jackioh agent` speaks the agent protocol on the built `jackioh` (#6768): it
//! starts the binary's `agent` subcommand with piped stdio, asks for its `info`, answers a
//! malformed and a non-JSON line with an error while the child stays alive, decides once on the
//! pinned hotseat position (the unit test's entry-11 seat-p2 spot, as `tests/think.rs` decides it
//! at the gate budget) and checks the answer names an `action` and the `rngCursor`, then quits
//! and checks the exit is clean. The point is the wiring: unit tests on `agent.rs`'s logic cannot
//! catch a renamed protocol field on the command surface, while the arena only ever spawns release
//! builds in long promotion matches.
//!
//! Every request line and every asserted answer key is hand-typed here, never imported from
//! `agent.rs`'s types (they are private to the binary and would rename along with the code,
//! hiding the break). Known limit: `arena.rs`'s `DecideRequest` is private to the binary too, so
//! a rename of a request field on the arena side alone is not caught here, only a rename on the
//! agent's side or in the answers the arena reads.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use jackioh_engine::replay::{ReplayInput, fold};
use jackioh_engine::{ActionBody, PlayerId};
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// The hotseat game e2e spec 01 recorded, read by the `agent.rs` unit tests.
const HOTSEAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../engine/tests/golden/01-hotseat-full-game.json"
);

/// How long one answer, and the child's exit after `quit`, may take before the test fails
/// instead of hanging the job.
const READ_DEADLINE: Duration = Duration::from_secs(60);

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A running `jackioh agent` child: its stdin, and its stdout lines arriving on a channel (the
/// standard library has no pipe read timeout, so a reader thread forwards each line and every
/// read below applies `READ_DEADLINE`). Dropping it kills and reaps the child, so a failed
/// assertion cannot leak a stray process.
struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    answers: mpsc::Receiver<String>,
    dir: std::path::PathBuf,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Start the built binary as the arena does (`<path> agent`, `arena.rs`'s `BinAgent::spawn`),
/// with its working directory on a fresh temp dir so nothing relies on the repo checkout.
fn spawn_agent() -> Session {
    let dir = std::env::temp_dir().join(format!(
        "jackioh-agent-test-{}-{}",
        std::process::id(),
        SESSION_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("make the agent's temp dir");
    let mut child = Command::new(BIN)
        .arg("agent")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .current_dir(&dir)
        .spawn()
        .expect("start `jackioh agent`");
    let stdin = child.stdin.take().expect("the agent has a stdin");
    let stdout = child.stdout.take().expect("the agent has a stdout");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    Session {
        child,
        stdin: Some(stdin),
        answers: rx,
        dir,
    }
}

fn send(session: &mut Session, line: &str) {
    use std::io::Write as _;
    let stdin = session.stdin.as_mut().expect("the agent's stdin is open");
    writeln!(stdin, "{line}").expect("write a request to the agent");
    stdin.flush().expect("flush the agent's stdin");
}

/// The agent's next answer line, parsed, or a failure naming what went wrong instead of a hang.
fn recv(session: &Session) -> Value {
    match session.answers.recv_timeout(READ_DEADLINE) {
        Ok(line) => serde_json::from_str(&line)
            .unwrap_or_else(|_| panic!("the agent answers a JSON line, got: {line}")),
        Err(RecvTimeoutError::Timeout) => {
            panic!("the agent answers within {} s", READ_DEADLINE.as_secs());
        }
        Err(RecvTimeoutError::Disconnected) => panic!("the agent closed its stdout"),
    }
}

/// Ask the child to quit, close its stdin, and check it exits cleanly with its stdout closed
/// (the agent breaks its loop on `quit` with no answer line).
fn quit(session: &mut Session) {
    send(session, r#"{"op":"quit"}"#);
    session.stdin.take();
    let deadline = Instant::now() + READ_DEADLINE;
    loop {
        match session.child.try_wait().expect("wait on the agent") {
            Some(status) => {
                assert!(status.success(), "the agent exits cleanly after quit: {status}");
                break;
            }
            None if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            None => panic!("the agent exits within {} s after quit", READ_DEADLINE.as_secs()),
        }
    }
    match session.answers.recv_timeout(READ_DEADLINE) {
        Err(RecvTimeoutError::Disconnected) => {}
        Ok(line) => panic!("the agent answers nothing after quit, got: {line}"),
        Err(RecvTimeoutError::Timeout) => panic!("the agent closes its stdout after quit"),
    }
}

/// The pinned position `agent.rs`'s unit tests decide: the hotseat fixture's first 11 entries,
/// redacted for p2, as the referee sends it.
fn pinned_view() -> Value {
    jackioh_cards::register_all();
    let text = std::fs::read_to_string(HOTSEAT).expect("read the hotseat fixture");
    let mut input: ReplayInput = serde_json::from_str(&text).expect("parse the hotseat fixture");
    input.log.truncate(11);
    let state = fold(&input).state;
    let view = jackioh_ai::redact(&state, PlayerId::P2);
    serde_json::to_value(&view).expect("serialize the redacted view")
}

#[test]
fn agent_info_names_generation_lane_and_shadow_ban() {
    let mut session = spawn_agent();
    send(&mut session, r#"{"op":"info"}"#);
    let answer = recv(&session);
    assert!(
        answer.get("generation").and_then(Value::as_i64).is_some(),
        "info names an integer generation: {answer}"
    );
    assert!(
        answer
            .get("lane")
            .and_then(Value::as_str)
            .is_some_and(|lane| !lane.is_empty()),
        "info names a lane: {answer}"
    );
    let mut answered: Vec<String> = answer
        .get("shadowBan")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("info names a shadowBan array: {answer}"))
        .iter()
        .map(|id| {
            id.as_str()
                .unwrap_or_else(|| panic!("shadowBan holds id strings: {answer}"))
                .to_string()
        })
        .collect();
    answered.sort();
    let mut expected: Vec<String> = jackioh_ai::SHADOW_BAN_IDS
        .iter()
        .map(|id| id.to_string())
        .collect();
    expected.sort();
    assert_eq!(answered, expected, "info names this build's shadow ban ids");
    let record_text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../ai/generation.json"))
        .expect("read generation.json");
    let record: Value = serde_json::from_str(&record_text).expect("parse generation.json");
    assert_eq!(answer["generation"], record["generation"], "{answer}");
    assert_eq!(answer["lane"], record["lane"], "{answer}");
    quit(&mut session);
}

#[test]
fn agent_answers_a_malformed_request_with_an_error_and_stays_alive() {
    let mut session = spawn_agent();
    send(&mut session, r#"{"op":"decide"}"#);
    let missing = recv(&session);
    assert!(
        missing
            .get("error")
            .and_then(Value::as_str)
            .is_some_and(|error| error.starts_with("agent:")),
        "a decide with no state is answered with an error: {missing}"
    );
    send(&mut session, "this is not json");
    let garbage = recv(&session);
    assert!(
        garbage
            .get("error")
            .and_then(Value::as_str)
            .is_some_and(|error| error.starts_with("agent:")),
        "a non-JSON line is answered with an error: {garbage}"
    );
    send(&mut session, r#"{"op":"info"}"#);
    let info = recv(&session);
    assert!(
        info.get("generation").and_then(Value::as_i64).is_some(),
        "the agent still answers info after the errors: {info}"
    );
    quit(&mut session);
}

#[test]
fn agent_decide_on_the_pinned_position_names_an_action_and_the_rng_cursor() {
    let mut session = spawn_agent();
    let request = json!({
        "op": "decide",
        "state": pinned_view(),
        "seat": "p2",
        "rngSeed": "agent-cli-test",
        "rngCursor": 0,
    });
    send(&mut session, &request.to_string());
    let answer = recv(&session);
    let object = answer
        .as_object()
        .unwrap_or_else(|| panic!("decide answers an object: {answer}"));
    assert!(
        object.contains_key("action") && object.contains_key("rngCursor"),
        "decide names an action and the rng cursor: {answer}"
    );
    assert_eq!(
        object.len(),
        2,
        "a plain answer is exactly {{action, rngCursor}}: {answer}"
    );
    let action = object["action"].clone();
    assert!(
        action.is_object(),
        "decide names an action on the pinned position: {answer}"
    );
    serde_json::from_value::<Option<ActionBody>>(action).expect("the answer's action is an ActionBody");
    assert!(
        answer["rngCursor"]
            .as_u64()
            .is_some_and(|cursor| cursor > 0 && cursor <= u64::from(u32::MAX)),
        "the search moves the stream, handing a u32 cursor back: {answer}"
    );
    quit(&mut session);
}

#[test]
fn agent_exits_cleanly_after_quit() {
    let mut session = spawn_agent();
    send(&mut session, r#"{"op":"info"}"#);
    let _ = recv(&session);
    quit(&mut session);
}
