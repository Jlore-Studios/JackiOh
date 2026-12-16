//! `cargo jackioh agent`: this build's AI as an arena agent, on JSON lines (SURFACE §14.1;
//! training/README.md). The arena's referee (`arena.rs`) spawns `<path> agent` for a `bin:<path>` seat,
//! so a promotion run plays the AI on `main` against the lane's candidate. One request per stdin line,
//! one answer per stdout line:
//!
//! ```text
//! → {"op":"info"}
//! ← {"generation":7,"lane":"improve","shadowBan":["core-042", …],"skillMiss":true}
//! → {"op":"decide","state":<redact(state, seat) JSON>,"seat":"p1","rngSeed":"…","rngCursor":0}
//! ← {"action":<ActionBody JSON>,"rngCursor":3}
//! → {"op":"decide", …, "verbose":true}
//! ← {"action":<ActionBody JSON>,"rngCursor":3,"reason":"search","line":[<ActionBody JSON>, …],"stats":{…}}
//! → {"op":"miss","state":<redact(state, seat) JSON>,"seat":"p1","rngSeed":"…","rngCursor":2}
//! ← {"action":<ActionBody JSON>,"rngCursor":4}   (+ "stats":{"simPanics":n},"firstSimPanic":"…" if n > 0)
//! → {"op":"quit"}
//! ```
//!
//! The agent never sees the true state: the referee sends `redact(state, seat)` (R185) and keeps the AI's
//! stream: a request names the seed and cursor to resume at and the answer hands the cursor back, so the
//! referee can fall back to the random policy on the same stream when the AI has no move
//! (`{"action":null,…}`). `"verbose":true` (default false) adds the `Decision`'s other fields (`reason`,
//! `stats.simPanics`, R1489000), which the referee counts. An unreadable request or a panicked decision is
//! answered `{"error":"…"}`, recorded as a thrown controller. R7673000: `miss` is this build's
//! `skill_miss_action`, asked when the referee's roll misses; `info`'s `skillMiss` says the build has it.

use std::io::{BufRead, Write};

use anyhow::Context;
use jackioh_ai::{
    AI_GATE_BUDGET, AiOptions, Decision, DecisionReason, NodeCounter, SHADOW_BAN_IDS, SearchBudget,
    SearchStats, create_tally_counter, decide, skill_miss_action_counted,
};
use jackioh_engine::{ActionBody, GameState, PlayerId, Rng};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// This build's generation record (SURFACE §14.3), compiled in: the binary is the AI.
const GENERATION_JSON: &str = include_str!("../../ai/generation.json");

/// `cargo jackioh agent` takes no flags: everything it needs arrives on stdin.
#[derive(clap::Args)]
pub struct Args {}

/// `info`'s answer; the shadow ban (R186) its decks are built without.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentInfo {
    pub generation: i64,
    pub lane: String,
    pub shadow_ban: Vec<String>,
}

/// `info`'s whole answer: R7673000, `skillMiss` says the build answers `miss` (an older one reads false).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InfoAnswer {
    #[serde(flatten)]
    pub info: AgentInfo,
    #[serde(default)]
    pub skill_miss: bool,
}

/// One request line. Only `op` is always present; unknown keys are ignored.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Request {
    op: String,
    #[serde(default)]
    state: Option<GameState>,
    #[serde(default)]
    seat: Option<PlayerId>,
    #[serde(default)]
    rng_seed: Option<String>,
    #[serde(default)]
    rng_cursor: Option<u32>,
    #[serde(default)]
    verbose: bool,
}

/// `decide`'s answer; `action` is `null` when the AI had no move.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct DecideAnswer {
    action: Option<ActionBody>,
    rng_cursor: u32,
    #[serde(flatten)]
    detail: Option<DecisionDetail>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct DecisionDetail {
    reason: DecisionReason,
    line: Vec<ActionBody>,
    stats: SearchStats,
}

pub fn run(_args: Args) -> anyhow::Result<()> {
    jackioh_cards::register_all();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.context("agent: reading stdin")?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Request = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(error) => {
                reply(
                    &mut stdout,
                    &json!({ "error": format!("agent: not a request: {error}") }),
                )?;
                continue;
            }
        };
        match request.op.as_str() {
            "info" => reply(
                &mut stdout,
                &serde_json::to_value(InfoAnswer {
                    info: own_info(),
                    skill_miss: true,
                })?,
            )?,
            "decide" => reply(&mut stdout, &answer_decide(request))?,
            "miss" => reply(&mut stdout, &answer_miss(request))?,
            "quit" => break,
            other => reply(
                &mut stdout,
                &json!({ "error": format!("agent: unknown op \"{other}\"") }),
            )?,
        }
    }
    Ok(())
}

fn reply(out: &mut impl Write, answer: &Value) -> anyhow::Result<()> {
    serde_json::to_writer(&mut *out, answer).context("agent: writing stdout")?;
    out.write_all(b"\n").context("agent: writing stdout")?;
    out.flush().context("agent: flushing stdout")?;
    Ok(())
}

/// A `decide` or `miss` request's state, seat and stream, or the error that answers it.
fn position_of(request: &mut Request) -> Result<(GameState, PlayerId, Rng), Value> {
    let op = &request.op;
    let Some(state) = request.state.take() else {
        return Err(json!({ "error": format!("agent: {op} needs a state") }));
    };
    let Some(seat) = request.seat else {
        return Err(json!({ "error": format!("agent: {op} needs a seat p1|p2") }));
    };
    let Some(rng_seed) = &request.rng_seed else {
        return Err(json!({ "error": format!("agent: {op} needs an rngSeed") }));
    };
    Ok((state, seat, Rng::new(rng_seed, request.rng_cursor.unwrap_or(0))))
}

/// R7673000: this build's skill miss on the request's view and stream, and the cursor after it.
fn answer_miss(mut request: Request) -> Value {
    let (state, seat, mut rng) = match position_of(&mut request) {
        Ok(position) => position,
        Err(error) => return error,
    };
    let tally = create_tally_counter();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        skill_miss_action_counted(&state, seat, &mut rng, &tally)
    })) {
        Ok(action) => {
            let answer = serde_json::to_value(DecideAnswer {
                action,
                rng_cursor: rng.cursor(),
                detail: None,
            });
            let mut answer = answer.unwrap_or_else(
                |error| json!({ "error": format!("agent: answer did not serialize: {error}") }),
            );
            // R7672000: its probes' panics, for the referee to count on the seat.
            if let (1.., Some(fields)) = (tally.sim_panics(), answer.as_object_mut()) {
                fields.insert("stats".into(), json!({ "simPanics": tally.sim_panics() }));
                fields.insert("firstSimPanic".into(), json!(tally.first_sim_panic()));
            }
            answer
        }
        Err(panic) => json!({ "error": format!("agent: miss panicked: {}", panic_message(&*panic)) }),
    }
}

fn answer_decide(mut request: Request) -> Value {
    let (state, seat, rng) = match position_of(&mut request) {
        Ok(position) => position,
        Err(error) => return error,
    };
    let decided = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        decide_full(&state, seat, rng, AI_GATE_BUDGET)
    }));
    match decided {
        Ok((decision, rng)) => {
            let detail = decision
                .as_ref()
                .filter(|_| request.verbose)
                .map(|decision| DecisionDetail {
                    reason: decision.reason,
                    line: decision.line.clone(),
                    stats: decision.stats,
                });
            serde_json::to_value(DecideAnswer {
                action: decision.map(|decision| decision.action),
                rng_cursor: rng.cursor(),
                detail,
            })
            .unwrap_or_else(|error| json!({ "error": format!("agent: answer did not serialize: {error}") }))
        }
        Err(panic) => json!({ "error": format!("agent: decide panicked: {}", panic_message(&*panic)) }),
    }
}

/// The AI's whole decision for `seat` on `state` at `budget`, and the stream after it. `answer_decide` and
/// the arena's `self` seat pass `AI_GATE_BUDGET` unless a test starves it (`ArenaGame::self_budget`,
/// R1489000).
pub(crate) fn decide_full(
    state: &GameState,
    seat: PlayerId,
    rng: Rng,
    budget: SearchBudget,
) -> (Option<Decision>, Rng) {
    let mut options = AiOptions {
        rng,
        budget,
        should_stop: None,
        wrap_up: None,
    };
    let decision = decide(state, seat, &mut options);
    (decision, options.rng)
}

/// This build's `info`: its generation and lane, and its shadow ban's ids, sorted.
pub(crate) fn own_info() -> AgentInfo {
    let record: Value = serde_json::from_str(GENERATION_JSON).expect("crates/ai/generation.json is not JSON");
    let generation = record
        .get("generation")
        .and_then(Value::as_i64)
        .expect("crates/ai/generation.json has no integer \"generation\"");
    let lane = record
        .get("lane")
        .and_then(Value::as_str)
        .expect("crates/ai/generation.json has no string \"lane\"")
        .to_string();
    AgentInfo {
        generation,
        lane,
        shadow_ban: SHADOW_BAN_IDS.iter().map(|id| id.to_string()).collect(),
    }
}

pub(crate) use jackioh_ai::panic_message;

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_ai::SHADOW_BAN;
    use std::any::Any;

    #[test]
    fn info_reports_the_compiled_generation_and_the_sorted_shadow_ban() {
        let info = own_info();
        let record: Value = serde_json::from_str(GENERATION_JSON).unwrap();
        assert_eq!(Some(info.generation), record["generation"].as_i64());
        assert_eq!(Some(info.lane.as_str()), record["lane"].as_str());
        assert_eq!(info.shadow_ban.len(), SHADOW_BAN.len());
        let mut sorted = info.shadow_ban.clone();
        sorted.sort();
        assert_eq!(info.shadow_ban, sorted);
        let text = serde_json::to_string(&info).unwrap();
        assert!(text.starts_with("{\"generation\":"));
        assert!(text.contains("\"shadowBan\":["));
    }

    #[test]
    fn a_decide_without_a_state_is_answered_with_an_error() {
        let request: Request =
            serde_json::from_str(r#"{"op":"decide","seat":"p1","rngSeed":"s","rngCursor":0}"#).unwrap();
        let answer = answer_decide(request);
        assert_eq!(answer["error"], json!("agent: decide needs a state"));
    }

    /// p2's redacted view at the hotseat fixture's entry 11 (turn 4, a search).
    fn pinned_view() -> GameState {
        use jackioh_engine::replay::{ReplayInput, fold};
        jackioh_cards::register_all();
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../engine/tests/golden/01-hotseat-full-game.json"
        ))
        .unwrap();
        let mut input: ReplayInput = serde_json::from_str(&text).unwrap();
        input.log.truncate(11);
        jackioh_ai::redact(&fold(&input).state, PlayerId::P2)
    }

    /// A `decide` for p2 at the hotseat fixture's entry 11 (turn 4, a search), as the referee sends it.
    fn mid_game_request(verbose: bool) -> Request {
        let state = pinned_view();
        let mut request = json!({
            "op": "decide", "state": state, "seat": "p2", "rngSeed": "think-test", "rngCursor": 0,
        });
        if verbose {
            request["verbose"] = json!(true);
        }
        serde_json::from_value(request).unwrap()
    }

    /// The arena's request (`DecideRequest::new`, the one `BinAgent::decide` sends, R1489000) parses as the
    /// agent's `Request` with every field received, in SURFACE §14.1's key order. `Request` ignores unknown
    /// keys, so a renamed sender field would otherwise land silently as a default.
    #[test]
    fn decide_request_the_arena_sends_arrives_whole_at_the_agent() {
        use crate::arena::DecideRequest;
        let view = pinned_view();
        let sent = DecideRequest::new(&view, PlayerId::P2, "round-trip-seed", 7);
        let text = serde_json::to_string(&sent).unwrap();
        let received: Request = serde_json::from_str(&text).unwrap();
        assert_eq!(received.op, "decide");
        assert_eq!(received.seat, Some(PlayerId::P2));
        assert_eq!(received.rng_seed.as_deref(), Some("round-trip-seed"));
        assert_eq!(received.rng_cursor, Some(7));
        assert!(received.verbose, "the arena always asks for a verbose answer");
        let state = received.state.expect("the state arrives");
        assert_eq!(
            serde_json::to_value(&state).unwrap(),
            serde_json::to_value(&view).unwrap(),
            "the state arrives as sent"
        );
        // The state holds keys of the same names, so the order is read at the request's two ends.
        assert!(text.starts_with(r#"{"op":"decide","state":{"#), "{text}");
        assert!(
            text.ends_with(r#","seat":"p2","rngSeed":"round-trip-seed","rngCursor":7,"verbose":true}"#),
            "the request's keys follow SURFACE §14.1's order: {}",
            &text[text.len() - 100..]
        );
    }

    #[test]
    fn verbose_decide_carries_reason_line_stats() {
        let plain = answer_decide(mid_game_request(false));
        let object = plain.as_object().unwrap();
        assert!(
            object.contains_key("action") && object.contains_key("rngCursor"),
            "{plain}"
        );
        assert_eq!(
            object.len(),
            2,
            "a plain answer is exactly {{action, rngCursor}}: {plain}"
        );

        let verbose = answer_decide(mid_game_request(true));
        assert_eq!(verbose["action"], plain["action"]);
        assert_eq!(verbose["rngCursor"], plain["rngCursor"]);
        assert_eq!(verbose["reason"], json!("search"));
        assert_eq!(verbose["line"][0], verbose["action"]);
        assert!(
            verbose["stats"]["nodes"].as_u64().is_some_and(|nodes| nodes > 0),
            "{verbose}"
        );
        assert!(verbose["stats"]["stoppedBy"].is_string(), "{verbose}");
        assert!(verbose["stats"]["simPanics"].is_u64(), "{verbose}");
    }

    #[test]
    fn panic_messages_read_both_payload_kinds() {
        let text: Box<dyn Any + Send> = Box::new("static text");
        assert_eq!(panic_message(&*text), "static text");
        let owned: Box<dyn Any + Send> = Box::new(String::from("owned text"));
        assert_eq!(panic_message(&*owned), "owned text");
    }
}
