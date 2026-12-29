//! The 1v1 gate's triage output (R7024000), as the Duos gate's (`duos_gate.rs`): each game's flagged decision
//! rows and slowest subject decision, and each matchup's slowest re-timed through the perf gate's yardstick.
//! The clock lives here, never in `jackioh_ai`: a `MatchHooks` pair only watches, so a timed game is played
//! exactly as an untimed one. No verdict reads any of it.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde::Serialize;

use jackioh_ai::{
    AI_GATE, AI_GATE_BUDGET, GateGame, MatchConfig, MatchDecisionRow, MatchHooks, RejectedAction, SimPanic,
    ThrownError, play_gate_game,
};
use jackioh_engine::rng::Rng;
use jackioh_engine::{GameState, PlayerId, Winner};

use crate::gate::{MS_PER_SECOND, Timing, time_decision};

/// The subject's longest decision so far.
#[derive(Clone, Debug)]
pub(crate) struct SlowDecision {
    state: GameState,
    seat: PlayerId,
    rng: Rng,
    /// `MatchDecisionRow::at`.
    at: usize,
    /// The decision's index among the subject's timed decisions (the first timed one is 0).
    ordinal: usize,
    elapsed: Duration,
}

/// One gate game with its subject's decision timing.
#[derive(Clone, Debug)]
pub(crate) struct TimedGateGame {
    pub(crate) game: GateGame,
    pub(crate) timed_decisions: usize,
    pub(crate) decision_ms_total: f64,
    pub(crate) slowest: Option<SlowDecision>,
    /// R7219000: the slowest decision's row, captured before the row cap takes it, so the game
    /// line carries it even past the cap.
    pub(crate) slowest_row: Option<MatchDecisionRow>,
}

fn ms_of(duration: Duration) -> f64 {
    duration.as_secs_f64() * MS_PER_SECOND
}

/// Plays `config` as `play_gate_game` does, timing each of the subject's decisions on the way.
pub(crate) fn play_timed_game(config: MatchConfig, subject_seat: PlayerId) -> TimedGateGame {
    // The accepted actions so far: `play_match`'s `log.len()`, the number the next decision is made at.
    let accepted = Cell::new(0usize);
    let timed_decisions = Cell::new(0usize);
    let total = Cell::new(Duration::ZERO);
    let slowest: RefCell<Option<SlowDecision>> = RefCell::new(None);
    // R7219000: every row `play_match` builds, kept or cut, keyed by its action number below.
    let rows: RefCell<Vec<MatchDecisionRow>> = RefCell::new(Vec::new());
    let game = {
        let mut hooks = MatchHooks {
            after_action: Some(Box::new(|_, _, _, _| accepted.set(accepted.get() + 1))),
            on_decision_row: Some(Box::new(|row| rows.borrow_mut().push(row.clone()))),
            time_decision: Some(Box::new(|state, seat, rng, run| {
                let started = Instant::now();
                run();
                let elapsed = started.elapsed();
                if seat != subject_seat {
                    return;
                }
                let ordinal = timed_decisions.get();
                timed_decisions.set(ordinal + 1);
                total.set(total.get() + elapsed);
                let mut slowest = slowest.borrow_mut();
                if slowest.as_ref().is_none_or(|held| elapsed > held.elapsed) {
                    *slowest = Some(SlowDecision {
                        state: state.clone(),
                        seat,
                        rng: rng.clone(),
                        at: accepted.get(),
                        ordinal,
                        elapsed,
                    });
                }
            })),
            override_choice: None,
        };
        play_gate_game(config, subject_seat, &mut hooks)
    };
    let slowest = slowest.into_inner();
    // R7219000: the slowest decision's row out of every row built, not only the kept ones, so it
    // survives the row cap; the action number is unique across seats.
    let slowest_row = slowest
        .as_ref()
        .and_then(|slow| rows.borrow().iter().find(|row| row.at == slow.at).cloned());
    TimedGateGame {
        game,
        timed_decisions: timed_decisions.get(),
        decision_ms_total: ms_of(total.get()),
        slowest,
        slowest_row,
    }
}

/// The rows of `game` that fell back or caught a panic, every seat's.
pub(crate) fn flagged_rows(game: &GateGame) -> Vec<&MatchDecisionRow> {
    game.record
        .decision_rows
        .iter()
        .filter(|row| row.fallback || row.sim_panics > 0)
        .collect()
}

fn row_text(row: &MatchDecisionRow) -> String {
    let reason = row
        .reason
        .as_ref()
        .map_or_else(|| "no decision".to_string(), crate::gate::literal);
    let cost = row.stats.map_or_else(String::new, |stats| {
        format!(
            ", {} nodes, {} determinizations, {} lines",
            stats.nodes, stats.determinizations, stats.lines
        )
    });
    let panics = if row.sim_panics > 0 {
        format!(", {} search panics", row.sim_panics)
    } else {
        String::new()
    };
    format!("action {} by {} ({reason}{cost}{panics})", row.at, row.seat)
}

/// ` [action 7 by p1 (fallback, 1200 nodes, …); …]` naming each flagged row of `game`; empty when none.
pub(crate) fn flagged_text(game: &GateGame) -> String {
    let rows = flagged_rows(game);
    if rows.is_empty() {
        return String::new();
    }
    let rows: Vec<String> = rows.into_iter().map(row_text).collect();
    format!(" [{}]", rows.join("; "))
}

/// One game's `[gate <matchup> game]` line.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameLine<'a> {
    seed: &'a str,
    subject_seat: PlayerId,
    won: bool,
    decisions: i32,
    fallbacks: i32,
    sim_panics: usize,
    flagged: Vec<&'a MatchDecisionRow>,
    decision_rows_cut: usize,
    replay_hash: &'a str,
    replay_errors: i32,
    /// Actions `reduce` refused, each replaced by the random policy's.
    rejected: usize,
    /// The first of them, by seat; None when there is none.
    first_rejected: Option<RejectedAction>,
    /// The match's first caught search panic; None when there is none.
    first_sim_panic: Option<SimPanic>,
    /// The match's first thrown error; None when there is none.
    first_thrown: Option<ThrownError>,
    /// Whether the game was drawn.
    drawn: bool,
    /// The result's reason; None when the game never ended.
    reason: Option<String>,
    /// The match's accepted actions, in order.
    actions: usize,
    timed_decisions: usize,
    /// None (never 0) when none was timed.
    slowest_decision_ms: Option<f64>,
    slowest_decision_at: Option<usize>,
    /// The slowest decision's ordinal among the timed decisions; None exactly when nothing was timed.
    slowest_decision_ordinal: Option<usize>,
    slowest_decision: Option<&'a MatchDecisionRow>,
}

impl<'a> GameLine<'a> {
    pub(crate) fn of(timed: &'a TimedGateGame) -> Self {
        let game = &timed.game;
        let record = &game.record;
        let slowest = timed.slowest.as_ref();
        Self {
            seed: &game.seed,
            subject_seat: game.subject_seat,
            won: game.won,
            decisions: record.decisions,
            fallbacks: record.fallbacks,
            sim_panics: record.sim_panics,
            flagged: flagged_rows(game),
            decision_rows_cut: record.decision_rows_cut,
            replay_hash: &game.replay_hash,
            replay_errors: game.replay_errors,
            rejected: record.rejected.len(),
            first_rejected: record.rejected.first().cloned(),
            first_sim_panic: record.first_sim_panic.clone(),
            first_thrown: record.thrown.first().cloned(),
            drawn: record
                .result
                .as_ref()
                .is_some_and(|result| result.winner == Winner::Draw),
            reason: record
                .result
                .as_ref()
                .map(|result| result.reason.as_str().to_string()),
            actions: record.log.len(),
            timed_decisions: timed.timed_decisions,
            slowest_decision_ms: slowest.map(|slow| ms_of(slow.elapsed)),
            slowest_decision_at: slowest.map(|slow| slow.at),
            slowest_decision_ordinal: slowest.map(|slow| slow.ordinal),
            // R7219000: the captured row, kept past the row cap.
            slowest_decision: timed.slowest_row.as_ref(),
        }
    }
}

/// The game of `played` with the longest slowest decision; the first of equal ones.
fn slowest_candidate(played: &[TimedGateGame]) -> Option<&TimedGateGame> {
    played
        .iter()
        .filter(|timed| timed.slowest.is_some())
        .reduce(|held, timed| match (&held.slowest, &timed.slowest) {
            (Some(held_slow), Some(slow)) if slow.elapsed > held_slow.elapsed => timed,
            _ => held,
        })
}

/// One matchup's `[gate <matchup> slowest]` line.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MatchupLine<'a> {
    timed_decisions: usize,
    mean_decision_ms: Option<f64>,
    seed: Option<&'a str>,
    seat: Option<PlayerId>,
    at: Option<usize>,
    slowest_decision_ms: Option<f64>,
    row: Option<&'a MatchDecisionRow>,
    /// The decision run again through the yardstick (`ms` is the development machine's); None when nothing was timed.
    retimed: Option<Timing>,
}

/// The matchup's line, re-timing its slowest decision at the gate's budget; `Err` if the yardstick cannot run.
pub(crate) fn matchup_line(played: &[TimedGateGame]) -> Result<MatchupLine<'_>> {
    let timed_decisions: usize = played.iter().map(|timed| timed.timed_decisions).sum();
    let total: f64 = played.iter().map(|timed| timed.decision_ms_total).sum();
    let mean_decision_ms = (timed_decisions > 0).then_some(total / timed_decisions as f64);
    let Some(timed) = slowest_candidate(played) else {
        return Ok(MatchupLine {
            timed_decisions,
            mean_decision_ms,
            seed: None,
            seat: None,
            at: None,
            slowest_decision_ms: None,
            row: None,
            retimed: None,
        });
    };
    let slow = timed
        .slowest
        .as_ref()
        .expect("a candidate holds its slowest decision");
    let retimed = time_decision(
        &slow.state,
        slow.seat,
        &slow.rng,
        AI_GATE_BUDGET,
        AI_GATE.max_decision_ms,
    )?;
    Ok(MatchupLine {
        timed_decisions,
        mean_decision_ms,
        seed: Some(&timed.game.seed),
        seat: Some(slow.seat),
        at: Some(slow.at),
        slowest_decision_ms: Some(ms_of(slow.elapsed)),
        // R7219000: the captured row, kept past the row cap.
        row: timed.slowest_row.as_ref(),
        retimed: Some(retimed),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use jackioh_ai::{DecisionReason, Matchup, SearchStats, fixture_game_config, subject_seat_of};
    use jackioh_engine::{ActionBody, GameOverReason, GameResult};

    fn row(at: usize, seat: PlayerId, fallback: bool, sim_panics: usize) -> MatchDecisionRow {
        MatchDecisionRow {
            at,
            seat,
            action: Some(ActionBody::EndTurn),
            reason: Some(if fallback {
                DecisionReason::Fallback
            } else {
                DecisionReason::Search
            }),
            stats: Some(SearchStats {
                nodes: 1200,
                determinizations: 3,
                lines: 40,
                sim_panics,
                ..SearchStats::default()
            }),
            fallback,
            sim_panics,
        }
    }

    // Each of the module's three games is played once, in whichever test asks first, and every caller
    // gets its own clone to edit (#8958).

    fn fixture(n: i32) -> (MatchConfig, PlayerId) {
        jackioh_cards::register_all();
        let config = fixture_game_config(Matchup::AiVsRandom, n, AI_GATE_BUDGET, AI_GATE.seed_series);
        (config, subject_seat_of(n))
    }

    fn timed_game(n: i32, held: &OnceLock<TimedGateGame>) -> TimedGateGame {
        held.get_or_init(|| {
            let (config, seat) = fixture(n);
            play_timed_game(config, seat)
        })
        .clone()
    }

    fn timed_first() -> TimedGateGame {
        static GAME: OnceLock<TimedGateGame> = OnceLock::new();
        timed_game(1, &GAME)
    }

    /// Game 4: the second game, for the tests that need one besides game 1.
    fn timed_second() -> TimedGateGame {
        static GAME: OnceLock<TimedGateGame> = OnceLock::new();
        timed_game(4, &GAME)
    }

    /// Game 1 played without the timing hooks, its own play: never filled from [`timed_first`].
    fn plain_first() -> TimedGateGame {
        static GAME: OnceLock<TimedGateGame> = OnceLock::new();
        GAME.get_or_init(|| {
            let (config, seat) = fixture(1);
            TimedGateGame {
                game: play_gate_game(config, seat, &mut MatchHooks::default()),
                timed_decisions: 0,
                decision_ms_total: 0.0,
                slowest: None,
                slowest_row: None,
            }
        })
        .clone()
    }

    #[test]
    fn r7024000_a_timed_game_plays_exactly_as_an_untimed_one() {
        let (timed, plain) = (timed_first(), plain_first());
        assert_eq!(timed.game, plain.game);
    }

    #[test]
    fn r7024000_the_timed_slowest_decision_names_the_action_its_row_was_kept_at() {
        let timed = timed_first();
        let slow = timed.slowest.as_ref().expect("the subject decided");
        assert!(timed.timed_decisions > 0);
        let line = GameLine::of(&timed);
        assert_eq!(line.slowest_decision_at, Some(slow.at));
        let kept = line
            .slowest_decision
            .expect("a normal game is not cut: the slowest decision's row is kept");
        assert_eq!(kept.at, slow.at);
        assert_eq!(kept.seat, timed.game.subject_seat);
        assert!(
            kept.stats
                .is_some_and(|stats| stats.nodes > 0 || kept.reason.is_some())
        );
        assert!(
            line.slowest_decision_ms
                .is_some_and(|ms| ms.is_finite() && ms >= 0.0)
        );
        let logged = &timed.game.record.log[slow.at];
        assert_eq!(Some(&logged.body), kept.action.as_ref());
    }

    #[test]
    fn r7219000_slowest_row_survives_the_row_cap() {
        let mut timed = timed_first();
        let slow = timed.slowest.as_ref().expect("the subject decided").clone();
        let captured = timed
            .slowest_row
            .as_ref()
            .expect("the slowest decision's row is captured")
            .clone();
        assert_eq!(captured.at, slow.at);
        assert_eq!(captured.seat, timed.game.subject_seat);
        assert!(captured.reason.is_some(), "{captured:?}");
        assert!(
            captured.stats.is_some_and(|stats| stats.nodes > 0),
            "{captured:?}"
        );
        // A normal game is not cut: the captured row is the kept one.
        assert_eq!(
            Some(&captured),
            timed.game.subject_rows().find(|row| row.at == slow.at)
        );
        // Past the cap the kept row is gone, as if the cap had cut it.
        timed.game.record.decision_rows.retain(|row| row.at != slow.at);
        assert!(timed.game.subject_rows().all(|row| row.at != slow.at));
        // The game line still carries the row, with its reason and stats.
        let line = serde_json::to_value(GameLine::of(&timed)).expect("a game line serialises");
        assert_eq!(line["slowestDecisionAt"], slow.at, "{line}");
        let past = line["slowestDecision"]
            .as_object()
            .expect("past the cap the slowest row is kept");
        assert_eq!(past["at"], slow.at, "{line}");
        assert!(
            past["reason"].is_string(),
            "the slowest row keeps its reason past the cap: {line}"
        );
        assert!(
            past["stats"]
                .as_object()
                .is_some_and(|stats| stats["nodes"].as_u64().is_some_and(|nodes| nodes > 0)),
            "the slowest row keeps its search stats past the cap: {line}"
        );
        // So does the matchup's slowest line.
        let matchup = matchup_line(std::slice::from_ref(&timed)).expect("the yardstick runs");
        let row = matchup
            .row
            .as_ref()
            .expect("past the cap the matchup keeps the slowest row");
        assert_eq!(row.at, slow.at);
    }

    #[test]
    fn r7024000_a_game_with_no_timed_decision_reports_none_never_zero() {
        let mut plain = plain_first();
        plain.slowest = None;
        let line = GameLine::of(&plain);
        assert_eq!(line.slowest_decision_ms, None);
        assert_eq!(line.slowest_decision_at, None);
        assert!(line.slowest_decision.is_none());
        let matchup = matchup_line(std::slice::from_ref(&plain)).expect("nothing to re-time");
        assert!(matchup.retimed.is_none());
        assert_eq!(matchup.mean_decision_ms, None);
        assert_eq!(matchup.slowest_decision_ms, None);
    }

    #[test]
    fn r7024000_a_flagged_row_is_named_with_its_action_reason_and_node_cost() {
        let mut timed = timed_first();
        let seat = timed.game.subject_seat;
        assert_eq!(flagged_text(&timed.game), "");
        timed.game.record.decision_rows.push(row(17, seat, true, 0));
        timed
            .game
            .record
            .decision_rows
            .push(row(21, seat.opponent(), false, 2));
        let text = flagged_text(&timed.game);
        assert!(
            text.contains(&format!(
                "action 17 by {seat} (fallback, 1200 nodes, 3 determinizations, 40 lines)"
            )),
            "{text}"
        );
        assert!(text.contains("action 21 by"), "{text}");
        assert!(text.contains("2 search panics"), "{text}");
        let line = serde_json::to_value(GameLine::of(&timed)).expect("a game line serialises");
        assert_eq!(line["flagged"].as_array().map(Vec::len), Some(2), "{line}");
        assert_eq!(line["flagged"][0]["at"], 17, "{line}");
    }

    #[test]
    fn r7024000_the_game_line_carries_the_replay_hash_and_error_count() {
        let mut timed = timed_first();
        let line = serde_json::to_value(GameLine::of(&timed)).expect("a game line serialises");
        assert_eq!(
            line["replayHash"].as_str(),
            Some(timed.game.replay_hash.as_str()),
            "{line}"
        );
        assert_eq!(
            line["replayErrors"].as_i64(),
            Some(i64::from(timed.game.replay_errors)),
            "{line}"
        );
        timed.game.replay_hash = "deadbeef".to_string();
        timed.game.replay_errors = 2;
        let dirty = serde_json::to_value(GameLine::of(&timed)).expect("a dirty game serialises");
        assert_eq!(dirty["replayHash"].as_str(), Some("deadbeef"), "{dirty}");
        assert_eq!(dirty["replayErrors"].as_i64(), Some(2), "{dirty}");
    }

    #[test]
    fn r7024000_the_game_line_carries_rejection_panic_thrown_draw_reason_actions_and_ordinal() {
        let mut timed = timed_first();
        let seat = timed.game.subject_seat;
        timed.game.record.rejected.push(RejectedAction {
            seat,
            action: ActionBody::EndTurn,
            error: "illegal endTurn: not your turn".to_string(),
        });
        timed.game.record.thrown.push(ThrownError {
            seat,
            message: "controller ai threw: canned boom".to_string(),
        });
        timed.game.record.first_sim_panic = Some(SimPanic {
            seat,
            message: "index out of bounds: the len is 3".to_string(),
        });
        timed.game.record.result = Some(GameResult {
            winner: Winner::Draw,
            reason: GameOverReason::TurnCap,
        });
        let slow = timed.slowest.as_ref().expect("the subject decided");
        assert!(slow.ordinal < timed.timed_decisions);
        let line = serde_json::to_value(GameLine::of(&timed)).expect("a game line serialises");
        assert_eq!(line["rejected"], 1, "{line}");
        assert_eq!(line["firstRejected"]["seat"], seat.as_str(), "{line}");
        assert_eq!(line["firstRejected"]["action"]["type"], "endTurn", "{line}");
        assert!(
            line["firstRejected"]["error"]
                .as_str()
                .is_some_and(|error| error.contains("illegal")),
            "{line}"
        );
        assert_eq!(line["firstSimPanic"]["seat"], seat.as_str(), "{line}");
        assert_eq!(
            line["firstSimPanic"]["message"], "index out of bounds: the len is 3",
            "{line}"
        );
        assert_eq!(line["firstThrown"]["seat"], seat.as_str(), "{line}");
        assert_eq!(
            line["firstThrown"]["message"], "controller ai threw: canned boom",
            "{line}"
        );
        assert_eq!(line["drawn"], true, "{line}");
        assert_eq!(line["reason"], "turn-cap", "{line}");
        assert_eq!(line["actions"], timed.game.record.log.len(), "{line}");
        assert_eq!(line["slowestDecisionOrdinal"], slow.ordinal, "{line}");

        // A game with nothing refused, thrown or caught reads the old defaults.
        let mut clean = timed_second();
        clean.game.record.rejected.clear();
        clean.game.record.thrown.clear();
        clean.game.record.first_sim_panic = None;
        clean.game.record.result = None;
        let line = serde_json::to_value(GameLine::of(&clean)).expect("a clean game serialises");
        assert_eq!(line["rejected"], 0, "{line}");
        assert!(line["firstRejected"].is_null(), "{line}");
        assert!(line["firstSimPanic"].is_null(), "{line}");
        assert!(line["firstThrown"].is_null(), "{line}");
        assert_eq!(line["drawn"], false, "{line}");
        assert!(line["reason"].is_null(), "{line}");
        assert_eq!(line["actions"], clean.game.record.log.len(), "{line}");
        let ordinal = serde_json::to_value(clean.slowest.as_ref().map(|slow| slow.ordinal))
            .expect("an ordinal serialises");
        assert_eq!(line["slowestDecisionOrdinal"], ordinal, "{line}");
    }

    #[test]
    fn r7024000_the_matchups_slowest_is_the_longest_over_its_games_and_is_retimed() {
        let first = timed_first();
        let mut second = timed_second();
        let mut quicker = first.clone();
        if let Some(slow) = quicker.slowest.as_mut() {
            slow.elapsed = Duration::ZERO;
        }
        if let Some(slow) = second.slowest.as_mut() {
            slow.elapsed = first
                .slowest
                .as_ref()
                .map_or(Duration::ZERO, |held| held.elapsed + Duration::from_millis(1));
        }
        let both = [quicker, second.clone()];
        let line = matchup_line(&both).expect("the yardstick runs");
        assert_eq!(line.seed, Some(second.game.seed.as_str()));
        let retimed = line.retimed.as_ref().expect("the slowest is re-timed");
        assert!(retimed.ms.is_finite() && retimed.raw_ms.is_finite());
        assert_eq!(
            line.timed_decisions,
            both.iter().map(|timed| timed.timed_decisions).sum::<usize>()
        );
        let json = serde_json::to_value(&line).expect("a matchup line serialises");
        assert!(json["retimed"]["nodes"].is_number(), "{json}");
    }
}
