//! Agent protocol on the built binary (#6768). The arena's request shape is held to the agent's parser by
//! `decide_request_the_arena_sends_arrives_whole_at_the_agent` in `src/agent.rs`, which sees both structs;
//! this file sends JSON by hand, so it checks the wire answers, plain and verbose (R1489000).

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use jackioh_engine::replay::{ReplayInput, fold};
use jackioh_engine::{ActionBody, PlayerId};
use serde_json::{Value, json};

#[path = "support.rs"]
pub mod support;

use support::BIN;

const HOTSEAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../engine/tests/golden/01-hotseat-full-game.json"
);

const READ_DEADLINE: Duration = Duration::from_secs(60);

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(0);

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
fn agent_verbose_decide_on_the_pinned_position_carries_reason_line_and_sim_panics() {
    let mut session = spawn_agent();
    let mut request = json!({
        "op": "decide",
        "state": pinned_view(),
        "seat": "p2",
        "rngSeed": "agent-cli-test",
        "rngCursor": 0,
    });
    send(&mut session, &request.to_string());
    let plain = recv(&session);
    request["verbose"] = json!(true);
    send(&mut session, &request.to_string());
    let answer = recv(&session);
    assert!(
        answer.get("error").is_none(),
        "a verbose decide is not an error: {answer}"
    );
    assert_eq!(
        answer["action"], plain["action"],
        "the search is deterministic: {answer}"
    );
    assert_eq!(answer["rngCursor"], plain["rngCursor"], "{answer}");
    assert!(
        answer["reason"].is_string(),
        "the answer names a reason: {answer}"
    );
    let line = answer["line"]
        .as_array()
        .unwrap_or_else(|| panic!("the answer carries a line: {answer}"));
    assert!(!line.is_empty(), "the line is not empty: {answer}");
    assert_eq!(
        line[0], answer["action"],
        "the line starts with the action: {answer}"
    );
    for step in line {
        serde_json::from_value::<ActionBody>(step.clone()).expect("each line step is an ActionBody");
    }
    assert!(
        answer["stats"]["simPanics"].is_u64(),
        "the stats carry a u64 simPanics: {answer}"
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

/// R7673000: `miss` answers this build's `skill_miss_action` on the same view and stream, action and cursor
/// alike, and `info` says the build has it.
#[test]
fn r7673000_agent_miss_answers_the_builds_skill_miss() {
    let view = pinned_view();
    let state: jackioh_engine::GameState = serde_json::from_value(view.clone()).expect("the view parses");
    let mut rng = jackioh_engine::Rng::new("agent-miss-test", 3);
    let expected = jackioh_ai::skill_miss_action(&state, PlayerId::P2, &mut rng);
    assert!(expected.is_some(), "the pinned position has a miss to play");

    let mut session = spawn_agent();
    send(&mut session, r#"{"op":"info"}"#);
    assert_eq!(recv(&session)["skillMiss"], json!(true));
    let request = json!({
        "op": "miss", "state": view, "seat": "p2", "rngSeed": "agent-miss-test", "rngCursor": 3,
    });
    send(&mut session, &request.to_string());
    let answer = recv(&session);
    assert_eq!(
        answer,
        json!({ "action": expected, "rngCursor": rng.cursor() }),
        "the agent's miss is this build's"
    );
    send(&mut session, r#"{"op":"miss","seat":"p2","rngSeed":"s"}"#);
    assert_eq!(recv(&session)["error"], json!("agent: miss needs a state"));
    quit(&mut session);
}

/// The duel lines' hashes of `jackioh arena --a self --b <b>` at skill 0 on both seats.
fn zero_skill_hashes(b: &str, out: &std::path::Path) -> Vec<Value> {
    let output = Command::new(BIN)
        .args([
            "arena",
            "--a",
            "self",
            "--b",
            b,
            "--a-skill",
            "0",
            "--b-skill",
            "0",
        ])
        .args(["--seed", "r7673000-alike", "--games", "2", "--out"])
        .arg(out)
        .output()
        .expect("run `jackioh arena`");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lines: Vec<Value> = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line.get("hash").is_some())
        .collect();
    assert_eq!(lines.len(), 2, "{stdout}");
    for line in &lines {
        assert!(line["misses"].as_u64().is_some_and(|misses| misses > 0), "{line}");
    }
    lines.iter().map(|line| line["hash"].clone()).collect()
}

/// R7673000: at skill 0 every decision is a miss, so `self` and a `bin:` of the same build, which plays its
/// own `miss` on the referee's stream, play the same games.
#[test]
fn r7673000_self_and_a_bin_of_the_same_build_play_alike_at_zero_skill() {
    let out = std::env::temp_dir().join(format!("jackioh-r7673000-{}", std::process::id()));
    let bin = format!("bin:{BIN}");
    let with_bin = zero_skill_hashes(&bin, &out.join("bin"));
    let with_self = zero_skill_hashes("self", &out.join("self"));
    let _ = std::fs::remove_dir_all(&out);
    assert_eq!(with_bin, with_self);
}
