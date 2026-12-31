//! `cargo jackioh sweep` (R186, R390; SURFACE §12): the run that decides the AI's shadow ban, in two
//! passes. Pass 1: for every non-token card of every set and every tier in AI_SWEEP.tiers, `sweepCard`
//! forces the card into AI decks on that tier's handicap against the greedy baseline
//! (AI_SWEEP.seedsPerCard games each, at AI_GATE_BUDGET); `atRiskIds` reads the at-risk cards off it (plus
//! today's SHADOW_BAN and SHADOW_WATCH). Pass 2: `sweepAtRisk` forces each at-risk card into
//! AI_SWEEP.seedsPerCardAtRisk more games per tier, every at-risk card dealt more often as filler. Both
//! passes play each card on its base face, then its Radiant face (dealt Radiant through a deck mark,
//! R2702000; #4466), each its own line. `sweepVerdict` joins a card's tiers, faces and passes. The report
//! ends with the SHADOW_BAN and SHADOW_WATCH entries, the ids it cleared (R1675000) and the header line
//! for `crates/ai/src/shadow_ban.rs`, whose tables are never copied in by hand: `--write` rewrites its
//! header block and both tables from the reports of record (this output, committed under
//! `training/history/`, oldest first), and `--check` (and the
//! `shadow_ban_rs_is_what_its_reports_of_record_dictate` test) fails with a line diff when the file is
//! anything else. Both read a report's section through one parser (`parse_block`).
//!
//! ```text
//! cargo jackioh sweep                              both passes over every card, then the report
//! cargo jackioh sweep core-011 classic-020         only these ids (pass 2: those of them at risk)
//! cargo jackioh sweep --json core-011 …            pass 1 only: one JSON SweepResult per line (a slice)
//! cargo jackioh sweep --pass2 a.jsonl,b.jsonl …    pass 2 from every slice's pass-1 lines: one JSON
//!                                                  SweepPass2 per line, for the at-risk ids listed
//!                                                  after the files (default every at-risk id); slice it too
//! cargo jackioh sweep --report a.jsonl p2.jsonl …  the report from pass-1 and pass-2 lines
//! cargo jackioh sweep --write [reports …]          rewrite shadow_ban.rs's header block and tables from
//!                                                  the reports of record (default: its header's)
//! cargo jackioh sweep --check [reports …]          fail with a diff unless the file is what they dictate
//! cargo jackioh sweep --due [REV]                  the ids a sweep is due over since REV (R1678000)
//! cargo jackioh sweep --replay SEED --from-report REPORT
//!                                                  play the one game SEED names, as the report's sweep
//!                                                  played it: one JSON line, as --pass2 prints it
//! ```
//!
//! The report names each error or timeout flag's first failing game and each suspect's, for `--replay`: triage
//! only, read by no flag or ban. It warns when the checkout is not the report's `Tree:`.
//!
//! Pass 2 needs every slice's pass 1 first (the at-risk list is the whole sweep's); a slice writes each
//! line as it lands, so one cut short keeps what it finished: rerun the rest. Tooling, so it may read the
//! clock (`Instant`) and files; `crates/ai` stays pure and receives the clock as `now`, and R977000's
//! re-timer, which times a slow decision again, as `retime` (`still_slow`).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Component, Path};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use indexmap::IndexSet;
use serde_json::Value;

use jackioh_ai::{
    ACTIVATION_LINE_WAIVED, AI_GATE_BUDGET, AI_SWEEP, SHADOW_BAN, SHADOW_UNBANNED, SHADOW_WATCH,
    SlowDecision, SweepFace, SweepFirstFailure, SweepFirstSlow, SweepFlag, SweepOptions, SweepPass2,
    SweepResult, SweepStats, ThrownError, ai_generation, at_risk_ids, ban_flags, face_flags, pass2_keep_out,
    pass2_stats, retimed_over_limit, sweep_at_risk, sweep_card, sweep_flags, sweep_verdict,
};
use jackioh_engine::catalog::{CatalogQueryArgs, query};
use jackioh_engine::testkit::preview_every_set;
use jackioh_engine::wire::{SET_TABLE, SHIPPED_SETS, SetName, set_row, shadow_ban_ceiling};
use jackioh_engine::{CardInstance, Difficulty, PlayerId, legal_actions};

use crate::arena::utc_date;
use crate::classify::{SETS_PATH, shipped_sets, show};
use crate::gate::{MS_PER_SECOND, literal, time_decision, yardstick_ms};
use crate::patches::repo_root;

/// The AI's generation (R1367000), from the repository root: a push that moves it is due a sweep.
const GENERATION_PATH: &str = "crates/ai/generation.json";

/// The mean evaluate change per play, and each card's seconds, are printed to this many decimals.
const DECIMALS: usize = 1;

/// Enough decimals for the exact expansion of any f64 that can be a rounding tie (`to_fixed`).
const EXACT_DIGITS: usize = 40;

/// The file `--write` rewrites and `--check` holds (R186), from the repository root.
pub(crate) const SHADOW_BAN_RS: &str = "crates/ai/src/shadow_ban.rs";
const SUSPECTS_HEADING: &str = "Suspects";
const SUSPECT_PREFIX: &str = "- suspect: ";
/// R6963000: the heading of a report's section for the cards it never afforded at any tier.
const UNSWEPT_HEADING: &str = "Unswept";
const UNSWEPT_PREFIX: &str = "- ";

/// The heading of a report's section for that file: `block_lines` prints `##`, committed reports `###`.
const BLOCK_HEADING: &str = "For crates/ai/src/shadow_ban.rs";

/// R1675000: the label of the ids a report cleared; a report printed before the list has none.
const CLEARED_LABEL: &str = "Cleared ids:";

/// R1675000: the flags cell of a Pass 2 row for a card this report never judged: it has no verdict, for it was dealt only as filler.
const NOT_JUDGED: &str = "not judged";

/// R1675000: the line under the `## Pass 2` heading that says what `NOT_JUDGED` means.
const PASS_2_NOTE: &str = "A card marked `not judged` was dealt only as filler: this report did not sweep it, so it keeps the row an earlier report gave it (R1675000).";

/// The report's section naming each error or timeout flag's first failing game.
const FIRST_FAILURES_HEADING: &str = "## First failing games (the game and error behind each error or timeout flag: for replay, read by no flag or ban)";

/// What comes before the first re-timed decision's seed in that section; `read_report` finds it by this.
const FIRST_SLOW_PREFIX: &str = "first re-timed at ";

/// The line that opens `shadow_ban.rs`'s header block, the part of it `--write` owns.
const HEADER_BEGIN: &str =
    "// BEGIN `cargo jackioh sweep --write`: the reports of record (R186), oldest first. Never edit by hand.";

/// The line that closes that block.
const HEADER_END: &str = "// END `cargo jackioh sweep --write`";

/// Before each report's header line in the block: the report's path from the repository root.
const REPORT_PREFIX: &str = "// Report of record: ";

/// What a report's header line starts with (the block holds it as it printed).
const SWEEP_PREFIX: &str = "// Sweep of record: ";

/// The line that opens `SHADOW_BAN` in `shadow_ban.rs`.
const BAN_OPEN: &str = "pub const SHADOW_BAN: &[(&str, &str)] = &[";

/// The line that opens `SHADOW_WATCH` in `shadow_ban.rs`.
const WATCH_OPEN: &str = "pub const SHADOW_WATCH: &[(&str, &str)] = &[";

/// The line that closes a table written over several lines.
const TABLE_CLOSE: &str = "];";

/// The line that closes a table of one row, whose tuple rustfmt opens on the table's own line.
const LONE_ROW_CLOSE: &str = ")];";

/// R732000, R1186000, R1885000, R2203000, R3114001: whether the shadow ban holds `set`'s cards, i.e. its
/// set-table row gives it a share (half of each Meditative set's and Training Grounds' non-token cards, a
/// fifth of Stinkyscape's).
fn ban_takes(set: SetName) -> bool {
    set_row(set).shadow_ban_share.is_some()
}

/// R7323000: whether the ban never takes `set` (R732000); `report` watches a flagged card of one.
fn ban_never_takes(set: SetName) -> bool {
    matches!(set, SetName::Core | SetName::Classic | SetName::ClassicPlus)
}

/// The sets whose cards the shadow ban holds (`ban_takes`), in the set table's order.
fn ban_sets() -> Vec<SetName> {
    SET_TABLE
        .iter()
        .map(|row| row.set)
        .filter(|set| ban_takes(*set))
        .collect()
}

/// `cargo jackioh sweep …`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// Pass 1 only: one JSON SweepResult per line, as each lands (a slice of the sweep).
    #[arg(long)]
    pub json: bool,
    /// Pass 2 from every slice's pass-1 lines in these comma-separated files: one JSON SweepPass2 per
    /// line, for the at-risk ids listed (default every at-risk id).
    #[arg(long, value_name = "FILES")]
    pub pass2: Option<String>,
    /// The report from the pass-1 and pass-2 lines in these files.
    #[arg(long, num_args = 1.., value_name = "FILE")]
    pub report: Option<Vec<String>>,
    /// Rewrite crates/ai/src/shadow_ban.rs's header block, SHADOW_BAN and SHADOW_WATCH from these reports
    /// of record (`--report`'s output, oldest first; none: the ones its header block names).
    #[arg(long, num_args = 0.., value_name = "REPORT", conflicts_with = "check")]
    pub write: Option<Vec<String>>,
    /// Fail with a line diff when crates/ai/src/shadow_ban.rs is not what these reports dictate (none:
    /// its header block's).
    #[arg(long, num_args = 0.., value_name = "REPORT")]
    pub check: Option<Vec<String>>,
    /// R1678000: print, as one JSON line, the ids a sweep is due over since the commit REV: the AI's
    /// bans and its watched cards of the sets that may hold bans when its generation moved, and every
    /// non-token card of a set that ships now and did not. No REV: those of the AI as it is.
    #[arg(long, num_args = 0..=1, default_missing_value = "", value_name = "REV")]
    pub due: Option<String>,
    /// Play the one game of this seed (`sweep:<tier>:<id>[:radiant]:<n>` or `sweep2:…`) that the report
    /// `--from-report` names, and print its JSON line, as `--pass2` does.
    #[arg(long, value_name = "SEED", requires = "from_report")]
    pub replay: Option<String>,
    /// The report `--replay` reads (one under `training/history/`, or `--report`'s output).
    #[arg(long, value_name = "REPORT", requires = "replay")]
    pub from_report: Option<String>,
    /// Card ids to sweep (default every non-token card).
    pub ids: Vec<String>,
}

/// `Number.prototype.toFixed(digits)`: `x` rounded to `digits` decimals, an exact tie going to the larger
/// magnitude, where Rust's `{:.N}` rounds an exact tie to even.
pub(crate) fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let exact = format!("{:.*}", EXACT_DIGITS, x.abs());
    let (whole, frac) = exact.split_once('.').unwrap_or((exact.as_str(), ""));
    let tie =
        frac.as_bytes().get(digits) == Some(&b'5') && frac[digits + 1..].bytes().all(|byte| byte == b'0');
    if !tie {
        return format!("{sign}{:.*}", digits, x.abs());
    }
    // Round the kept digits up by one, carrying as far as it goes.
    let mut kept: Vec<u8> = format!("{whole}{}", &frac[..digits]).into_bytes();
    let mut at = kept.len();
    loop {
        if at == 0 {
            kept.insert(0, b'1');
            break;
        }
        at -= 1;
        if kept[at] == b'9' {
            kept[at] = b'0';
        } else {
            kept[at] += 1;
            break;
        }
    }
    let text = String::from_utf8(kept).unwrap_or_default();
    if digits == 0 {
        return format!("{sign}{text}");
    }
    let (int_part, frac_part) = text.split_at(text.len() - digits);
    format!("{sign}{int_part}.{frac_part}")
}

pub(crate) fn name_of(def_id: &str) -> String {
    jackioh_cards::CATALOG
        .get(def_id)
        .map_or_else(|| def_id.to_string(), |def| def.name.clone())
}

/// A thrown error as the report prints it: its seat and message, the message on one line.
fn error_text(error: &ThrownError) -> String {
    format!(
        "{}: {}",
        error.seat.as_str(),
        error.message.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

/// `, first error <seat>: <message>`, or nothing when the game has none.
fn first_error_note(error: Option<&ThrownError>) -> String {
    error.map_or_else(String::new, |error| {
        format!(", first error {}", error_text(error))
    })
}

/// `, first re-timed at <seed> turn <n>, decision <m>`, or nothing when no decision was still slow re-timed.
fn first_slow_note(slow: Option<&SweepFirstSlow>) -> String {
    slow.map_or_else(String::new, |slow| {
        format!(
            ", {FIRST_SLOW_PREFIX}{} turn {}, decision {}",
            slow.seed, slow.turn, slow.decision
        )
    })
}

/// One entry of the first-failing-games section: the error or timeout flags `stats` raises and the game
/// behind them, or nothing when it raises neither. The error's free text comes last.
fn failure_line(
    stats: &SweepStats,
    tier: &str,
    pass: u8,
    failure: &SweepFirstFailure,
    slow: Option<&SweepFirstSlow>,
) -> Option<String> {
    let flags: Vec<SweepFlag> = sweep_flags(stats)
        .into_iter()
        .filter(|flag| matches!(flag, SweepFlag::Error | SweepFlag::Timeout))
        .collect();
    if flags.is_empty() {
        return None;
    }
    Some(format!(
        "- {}: {} {} at {tier}, {} face, pass {pass}: first failing game {}{}{}",
        flag_names(&flags),
        stats.def_id,
        name_of(&stats.def_id),
        stats.face.as_str(),
        failure.seed,
        first_slow_note(slow),
        first_error_note(failure.error.as_ref())
    ))
}

/// The section's entries: pass 1's lines in order, then pass 2's, each by the forced card's own entry.
fn first_failure_lines(first: &[SweepResult], second: &[SweepPass2]) -> Vec<String> {
    let pass1 = first.iter().filter_map(|result| {
        let failure = result.first_failure.as_ref()?;
        failure_line(
            &result.stats,
            result.tier.as_str(),
            1,
            failure,
            result.first_slow.as_ref(),
        )
    });
    let pass2 = second.iter().filter_map(|result| {
        let failure = result.first_failure.as_ref()?;
        failure_line(
            result.cards.first()?,
            result.tier.as_str(),
            2,
            failure,
            result.first_slow.as_ref(),
        )
    });
    pass1.chain(pass2).collect()
}

/// A sweep flag's name (`neverPlayed` …).
fn flag_names(flags: &[SweepFlag]) -> String {
    flags.iter().map(literal).collect::<Vec<_>>().join(", ")
}

fn mean_delta(stats: &SweepStats) -> String {
    if stats.eval_delta_count == 0 {
        return "n/a".to_string();
    }
    to_fixed(stats.eval_delta_sum / f64::from(stats.eval_delta_count), DECIMALS)
}

fn row(stats: &SweepStats, tier: &str, flags: &str) -> String {
    let cells = [
        stats.def_id.clone(),
        name_of(&stats.def_id),
        tier.to_string(),
        stats.face.as_str().to_string(),
        flags.to_string(),
        format!("{}/{}", stats.drawn_games, stats.games),
        stats.affordable_turns.to_string(),
        stats.draw_cast_games.to_string(),
        stats.playable_turns.to_string(),
        stats.plays.to_string(),
        stats.uses.to_string(),
        stats.landed_uses.to_string(),
        stats.errors.to_string(),
        stats.timeouts.to_string(),
        stats.raw_timeouts.to_string(),
        mean_delta(stats),
    ]
    .map(|cell| format!(" {} ", cell.replace('|', "\\|")));
    format!("|{}|", cells.join("|"))
}

const TABLE_HEAD: [&str; 2] = [
    "| id | name | tier | face | flags | drawn/games | affordable turns | draw-cast games | playable turns | plays | uses | landed uses | errors | timeouts | raw timeouts | mean eval delta |",
    "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
];

fn timed<T>(label: &str, run: impl FnOnce() -> T, describe: impl FnOnce(&T) -> String) -> T {
    let started = Instant::now();
    let result = run();
    let seconds = to_fixed(started.elapsed().as_secs_f64(), DECIMALS);
    eprintln!("[ai:sweep] {label}: {} ({seconds}s)", describe(&result));
    result
}

/// The clock `sweepCard` and `sweepAtRisk` time decisions with: milliseconds since `origin`.
fn milliseconds_since(origin: Instant) -> impl Fn() -> f64 {
    move || origin.elapsed().as_secs_f64() * MS_PER_SECOND
}

/// R977000, R5248000: whether a decision the sweep's clock found slow is still slower than
/// AI_SWEEP.decisionMs × AI_SWEEP.retimeMargin timed by the perf gate's method (`gate::time_decision`),
/// which stops at the first run under AI_SWEEP.decisionMs. The yardstick's first run only warms the caches
/// (`warmed`). A yardstick that cannot run keeps the clock's verdict.
fn still_slow(slow: &SlowDecision<'_>, warmed: &Cell<bool>) -> bool {
    let limit = f64::from(AI_SWEEP.decision_ms);
    if !warmed.replace(true)
        && let Err(error) = yardstick_ms()
    {
        eprintln!("[ai:sweep] the yardstick: {error:#}");
        return true;
    }
    match time_decision(slow.state, slow.seat, slow.rng, slow.budget, limit) {
        Ok(timing) => {
            let still = retimed_over_limit(timing.ms);
            let json = serde_json::to_string(&timing).unwrap_or_default();
            eprintln!("[ai:sweep] {}", slow_line(slow, &json, still));
            still
        }
        Err(error) => {
            eprintln!("[ai:sweep] re-timing a slow decision: {error:#}");
            true
        }
    }
}

/// Issue #1675: a decision `still_slow` timed again, as the log shows it: game, turn, seat, legal actions,
/// hand, each field's units then backrow, and the timing.
fn slow_line(slow: &SlowDecision<'_>, timing_json: &str, still: bool) -> String {
    let state = slow.state;
    let ids = |cards: Vec<&CardInstance>| {
        cards
            .iter()
            .map(|card| card.def_id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let field = |seat: PlayerId| {
        let side = &state.players[seat];
        ids(side
            .units
            .iter()
            .flatten()
            .flatten()
            .chain(side.backrow.iter().flatten())
            .collect())
    };
    format!(
        "slow decision: {}, turn {}, {}, {} legal, hand [{}], field p1 [{}] p2 [{}]: {timing_json} ({})",
        state.seed,
        state.turn,
        literal(&slow.seat),
        legal_actions(state, slow.seat).len(),
        ids(state.players[slow.seat].hand.iter().collect()),
        field(PlayerId::P1),
        field(PlayerId::P2),
        if still { "still slow" } else { "fast again" },
    )
}

/// Each result is also handed to `emit` as it lands, so a slice cut short keeps what it finished.
/// The clock and R977000's re-timer.
struct Clocks<'a> {
    now: &'a dyn Fn() -> f64,
    retime: &'a dyn Fn(&SlowDecision<'_>) -> bool,
}

/// One pass-1 line's games: `games` is `(first number, count)`, or `None` for the sweep's own. The sweep and
/// `--replay` both play through this.
fn play_pass1(
    id: &str,
    tier: Difficulty,
    face: SweepFace,
    games: Option<(i32, i32)>,
    clocks: &Clocks<'_>,
) -> SweepResult {
    sweep_card(
        id,
        &SweepOptions {
            seeds: games.map(|(_, count)| count),
            now: Some(clocks.now),
            retime: Some(clocks.retime),
            tier: Some(tier),
            banned: None,
            face: Some(face),
            first: games.map(|(first, _)| first),
        },
    )
}

/// One pass-2 line's games, as `play_pass1` plays pass 1's.
fn play_pass2(
    id: &str,
    at_risk: &[String],
    keep_out: &[String],
    tier: Difficulty,
    face: SweepFace,
    games: Option<(i32, i32)>,
    clocks: &Clocks<'_>,
) -> SweepPass2 {
    sweep_at_risk(
        id,
        at_risk,
        keep_out,
        &SweepOptions {
            seeds: games.map(|(_, count)| count),
            now: Some(clocks.now),
            retime: Some(clocks.retime),
            tier: Some(tier),
            banned: None,
            face: Some(face),
            first: games.map(|(first, _)| first),
        },
    )
}

fn pass1(ids: &[String], mut emit: impl FnMut(&SweepResult)) -> Vec<SweepResult> {
    let now = milliseconds_since(Instant::now());
    let warmed = Cell::new(false);
    let retime = |slow: &SlowDecision<'_>| still_slow(slow, &warmed);
    let clocks = Clocks {
        now: &now,
        retime: &retime,
    };
    let mut results: Vec<SweepResult> = Vec::new();
    for (index, id) in ids.iter().enumerate() {
        for tier in AI_SWEEP.tiers.iter().copied() {
            for face in SweepFace::ALL {
                let result = timed(
                    &format!(
                        "pass 1 {}/{} {id} {} @{tier} {face}",
                        index + 1,
                        ids.len(),
                        name_of(id)
                    ),
                    || play_pass1(id, tier, face, None, &clocks),
                    |r| {
                        if !r.flags.is_empty() {
                            flag_names(&r.flags)
                        } else if r.unswept {
                            "unswept".to_string()
                        } else {
                            "clean".to_string()
                        }
                    },
                );
                emit(&result);
                results.push(result);
            }
        }
    }
    results
}

fn pass2(
    ids: &[String],
    at_risk: &[String],
    keep_out: &[String],
    mut emit: impl FnMut(&SweepPass2),
) -> Vec<SweepPass2> {
    let now = milliseconds_since(Instant::now());
    let warmed = Cell::new(false);
    let retime = |slow: &SlowDecision<'_>| still_slow(slow, &warmed);
    let clocks = Clocks {
        now: &now,
        retime: &retime,
    };
    let mut results: Vec<SweepPass2> = Vec::new();
    for (index, id) in ids.iter().enumerate() {
        for tier in AI_SWEEP.tiers.iter().copied() {
            for face in SweepFace::ALL {
                let result = timed(
                    &format!(
                        "pass 2 {}/{} {id} {} @{tier} {face}",
                        index + 1,
                        ids.len(),
                        name_of(id)
                    ),
                    || play_pass2(id, at_risk, keep_out, tier, face, None, &clocks),
                    |r| {
                        format!(
                            "{} at-risk card(s) dealt, {} suspect line(s)",
                            r.cards.len(),
                            r.suspects.len()
                        )
                    },
                );
                emit(&result);
                results.push(result);
            }
        }
    }
    results
}

/// The ids sorted, each once.
fn sorted_unique(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut unique: Vec<String> = ids.into_iter().collect::<IndexSet<_>>().into_iter().collect();
    unique.sort();
    unique
}

/// The section of a report for `shadow_ban.rs`: the header line, both tables' (id, reason) rows in report
/// order, and the cleared ids.
#[derive(Debug, Clone, PartialEq)]
struct Block {
    header: String,
    ban: Vec<(String, String)>,
    watch: Vec<(String, String)>,
    /// R1675000: the ids the report swept and cleared: not banned, not watched, not unswept.
    cleared: Vec<String>,
}

/// `date` is the run's date for `shadow_ban.rs`'s header.
fn report(first: &[SweepResult], second: &[SweepPass2], elapsed: Option<i64>, date: &str) -> String {
    let ids = sorted_unique(first.iter().map(|result| result.stats.def_id.clone()));
    let at_risk = at_risk_ids(first, SHADOW_BAN, SHADOW_WATCH);
    let forced = sorted_unique(second.iter().map(|result| result.forced.clone()));
    let own_of = |id: &str| -> Vec<SweepResult> {
        first
            .iter()
            .filter(|result| result.stats.def_id == id)
            .cloned()
            .collect()
    };
    let verdicts: Vec<_> = sorted_unique(ids.iter().chain(forced.iter()).cloned())
        .iter()
        .map(|id| sweep_verdict(&own_of(id), second))
        .collect();
    let never_banned = |id: &str| {
        jackioh_cards::CATALOG
            .get(id)
            .is_some_and(|def| ban_never_takes(def.set))
    };
    let banned: Vec<_> = verdicts
        .iter()
        .filter(|verdict| verdict.reason.is_some() && !never_banned(&verdict.def_id))
        .collect();
    let watched: Vec<(String, String)> = verdicts
        .iter()
        .filter_map(|verdict| match (&verdict.reason, &verdict.watch) {
            (Some(reason), _) if never_banned(&verdict.def_id) => {
                Some((verdict.def_id.clone(), reason.clone()))
            }
            (None, Some(watch)) => Some((verdict.def_id.clone(), watch.clone())),
            _ => None,
        })
        .collect();
    let unswept: Vec<_> = verdicts.iter().filter(|verdict| verdict.unswept).collect();
    let suspects: Vec<_> = second.iter().flat_map(|result| result.suspects.iter()).collect();

    let budget = serde_json::to_string(&AI_GATE_BUDGET).unwrap_or_default();
    let tiers = AI_SWEEP
        .tiers
        .iter()
        .map(|tier| tier.as_str())
        .collect::<Vec<_>>()
        .join(" and ");
    // #4466: a sweep that played Radiant faces says so.
    let faces = if first.iter().any(|result| result.face == SweepFace::Radiant) {
        ", each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`)"
    } else {
        ""
    };
    let passes = format!(
        "pass 1 over {} card(s) at {tiers}, {} seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over {} at-risk card(s), {} seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×{}){faces}, budget AI_GATE_BUDGET {budget}",
        ids.len(),
        AI_SWEEP.seeds_per_card,
        forced.len(),
        AI_SWEEP.seeds_per_card_at_risk,
        AI_SWEEP.at_risk_boost,
    );

    let mut out: Vec<String> = Vec::new();
    out.push("# AI shadow-ban sweep".to_string());
    out.push(String::new());
    out.push(format!(
        "Run {date} (UTC): {passes}; {} banned, {} watched, {} unswept, {} suspect line(s){}.",
        banned.len(),
        watched.len(),
        unswept.len(),
        suspects.len(),
        elapsed.map_or_else(String::new, |seconds| format!(", {seconds}s"))
    ));
    out.push(String::new());
    out.push(
        "## Pass 1 flags (a `neverPlayed`, `selfHarm` or `selfKill` here only puts a card at risk)"
            .to_string(),
    );
    out.push(String::new());
    let flagged: Vec<&SweepResult> = first.iter().filter(|result| !result.flags.is_empty()).collect();
    if flagged.is_empty() {
        out.push("No card was flagged at any tier.".to_string());
    } else {
        out.extend(TABLE_HEAD.iter().map(|line| (*line).to_string()));
        out.extend(
            flagged
                .iter()
                .map(|result| row(&result.stats, result.tier.as_str(), &flag_names(&result.flags))),
        );
    }
    out.push(String::new());
    out.push(format!(
        "## At risk ({}): pass 1 at half strength, SHADOW_BAN and SHADOW_WATCH",
        at_risk.len()
    ));
    out.push(String::new());
    out.push(if at_risk.is_empty() {
        "None.".to_string()
    } else {
        at_risk
            .iter()
            .map(|id| format!("{id} {}", name_of(id)))
            .collect::<Vec<_>>()
            .join(", ")
    });
    let missing: Vec<&String> = at_risk
        .iter()
        .filter(|id| ids.contains(id) && !forced.contains(id))
        .collect();
    if !missing.is_empty() {
        out.push(String::new());
        out.push(format!(
            "Not swept in pass 2 (no evidence, no ban for neverPlayed, selfHarm or selfKill): {}",
            missing
                .iter()
                .map(|id| id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out.push(String::new());
    out.push("## Pass 2: every at-risk card over every game it was dealt in, forced or filler".to_string());
    out.push(String::new());
    if second.is_empty() {
        out.push("Pass 2 did not run.".to_string());
    } else {
        out.push(PASS_2_NOTE.to_string());
        out.push(String::new());
        out.extend(TABLE_HEAD.iter().map(|line| (*line).to_string()));
        let dealt = sorted_unique(
            second
                .iter()
                .flat_map(|result| result.cards.iter().map(|card| card.def_id.clone())),
        );
        for id in &dealt {
            let verdict = verdicts.iter().find(|entry| &entry.def_id == id);
            for tier in AI_SWEEP.tiers.iter().copied() {
                for face in SweepFace::ALL {
                    let total = pass2_stats(second, id, tier, face);
                    if total.games > 0 {
                        // #4466: a banned card's row shows its own face's flags, so a face that raised
                        // none reads as cleared; a card with no verdict was only filler: `not judged`.
                        let flags = match verdict {
                            Some(verdict) if verdict.reason.is_some() => {
                                let raised = face_flags(id, &own_of(id), second, tier, face);
                                if raised.is_empty() {
                                    "cleared".to_string()
                                } else {
                                    flag_names(&raised)
                                }
                            }
                            Some(_) => "cleared".to_string(),
                            None => NOT_JUDGED.to_string(),
                        };
                        out.push(row(&total, tier.as_str(), &flags));
                    }
                }
            }
        }
    }
    out.push(String::new());
    out.push(
        "## Suspects (an error or timeout in a pass-2 game that also dealt this at-risk card as filler)"
            .to_string(),
    );
    out.push(String::new());
    out.push(if suspects.is_empty() {
        "None.".to_string()
    } else {
        suspects
            .iter()
            .map(|s| {
                format!(
                    "- suspect: {} {}: {} error(s), {} timeout(s) in {} (forced {} {}){}; banned only if its own games repeat it",
                    s.def_id,
                    name_of(&s.def_id),
                    s.errors,
                    s.timeouts,
                    s.seed,
                    s.forced,
                    name_of(&s.forced),
                    first_error_note(s.first_error.as_ref())
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    out.push(String::new());
    let failures = first_failure_lines(first, second);
    if !failures.is_empty() {
        out.push(FIRST_FAILURES_HEADING.to_string());
        out.push(String::new());
        out.extend(failures);
        out.push(String::new());
    }
    out.push("## Unswept (never affordable at any tier: no evidence either way)".to_string());
    out.push(String::new());
    out.push(if unswept.is_empty() {
        "None.".to_string()
    } else {
        unswept
            .iter()
            .map(|verdict| format!("- {} {}", verdict.def_id, name_of(&verdict.def_id)))
            .collect::<Vec<_>>()
            .join("\n")
    });
    out.push(String::new());
    let block = Block {
        header: format!("{SWEEP_PREFIX}{date} (UTC), `cargo jackioh sweep`, {passes}."),
        ban: banned
            .iter()
            .map(|verdict| (verdict.def_id.clone(), verdict.reason.clone().unwrap_or_default()))
            .collect(),
        watch: watched,
        cleared: verdicts
            .iter()
            .filter(|verdict| verdict.reason.is_none() && verdict.watch.is_none() && !verdict.unswept)
            .map(|verdict| verdict.def_id.clone())
            .collect(),
    };
    out.extend(block_lines(&block));
    format!("{}\n", out.join("\n"))
}

/// `JSON.stringify(text)`: a quoted string with JSON's escapes, which Rust's literals read the same for
/// every character a card id or ban reason holds.
fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// The report's section for `shadow_ban.rs`, as `report` prints it.
fn block_lines(block: &Block) -> Vec<String> {
    let mut out = vec![
        format!("## {BLOCK_HEADING}"),
        String::new(),
        "Header line:".to_string(),
        String::new(),
        block.header.clone(),
    ];
    for (label, rows) in [
        ("SHADOW_BAN entries:", &block.ban),
        ("SHADOW_WATCH entries:", &block.watch),
    ] {
        out.push(String::new());
        out.push(label.to_string());
        out.push(String::new());
        out.push("```rust".to_string());
        out.extend(
            rows.iter()
                .map(|(id, reason)| format!("    ({}, {}),", json_string(id), json_string(reason))),
        );
        out.push("```".to_string());
    }
    out.push(String::new());
    out.push(CLEARED_LABEL.to_string());
    out.push(String::new());
    out.push("```rust".to_string());
    out.extend(block.cleared.iter().map(|id| format!("    {},", json_string(id))));
    out.push("```".to_string());
    out
}

/// Reads only the section `block_lines` writes, never the report's prose (V23): the first heading named
/// `BLOCK_HEADING` at any depth, then the header line, the `SHADOW_BAN` rows, the `SHADOW_WATCH` rows and
/// the cleared ids (none in a report printed before R1675000).
fn parse_block(text: &str) -> Result<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let heading = lines
        .iter()
        .position(|line| line.starts_with('#') && line.trim_start_matches('#').trim() == BLOCK_HEADING)
        .with_context(|| format!("no `{BLOCK_HEADING}` heading"))?;
    let lines = &lines[heading + 1..];
    let label = lines
        .iter()
        .position(|line| *line == "Header line:")
        .context("no `Header line:` after the heading")?;
    let lines = &lines[label + 1..];
    let header = lines
        .iter()
        .find(|line| !line.trim().is_empty())
        .context("no header line after `Header line:`")?;
    if !header.starts_with(SWEEP_PREFIX) {
        bail!("the header line does not start with `{SWEEP_PREFIX}`: {header}");
    }
    let (ban, used) = parse_table(lines, "SHADOW_BAN entries:")?;
    let (watch, more) = parse_table(&lines[used..], "SHADOW_WATCH entries:")?;
    let cleared = parse_cleared(&lines[used + more..])?;
    Ok(Block {
        header: (*header).to_string(),
        ban,
        watch,
        cleared,
    })
}

/// R6852000: the ids of the `- suspect:` lines under the report's `Suspects` heading, in report order (the
/// id is the first word: a name may hold colons).
fn parse_suspects(text: &str) -> Vec<String> {
    let is_heading = |line: &&str| line.starts_with('#');
    let mut lines = text.lines();
    let heading = lines
        .find(|line| is_heading(line) && line.trim_start_matches('#').trim().starts_with(SUSPECTS_HEADING));
    if heading.is_none() {
        return Vec::new();
    }
    lines
        .take_while(|line| !is_heading(line))
        .filter_map(|line| line.strip_prefix(SUSPECT_PREFIX))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

/// R6963000: the ids of the `- <id> <name>` lines under the report's `Unswept` heading, in report order
/// (the id is the first word). Prefix match, like `parse_suspects`: committed reports write `###` where
/// the printer writes `##`. A `- suspect:` line after the heading is triage, not an unswept card.
fn parse_unswept(text: &str) -> Vec<String> {
    let is_heading = |line: &&str| line.starts_with('#');
    let mut lines = text.lines();
    let heading = lines
        .find(|line| is_heading(line) && line.trim_start_matches('#').trim().starts_with(UNSWEPT_HEADING));
    if heading.is_none() {
        return Vec::new();
    }
    lines
        .take_while(|line| !is_heading(line))
        .filter(|line| !line.starts_with(SUSPECT_PREFIX))
        .filter_map(|line| line.strip_prefix(UNSWEPT_PREFIX))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

/// The lines inside the ```rust fence after the line `label`, and how many lines that took.
fn fenced<'a>(lines: &[&'a str], label: &str) -> Result<(Vec<&'a str>, usize)> {
    let at = lines
        .iter()
        .position(|line| *line == label)
        .with_context(|| format!("no `{label}` line"))?;
    let open = lines[at..]
        .iter()
        .position(|line| *line == "```rust")
        .with_context(|| format!("no ```rust fence after `{label}`"))?
        + at
        + 1;
    let close = lines[open..]
        .iter()
        .position(|line| *line == "```")
        .with_context(|| format!("no closing fence after `{label}`"))?
        + open;
    Ok((lines[open..close].to_vec(), close + 1))
}

/// The rows of the table `label` names in `lines`, and how many lines it took.
fn parse_table(lines: &[&str], label: &str) -> Result<(Vec<(String, String)>, usize)> {
    let (fence, used) = fenced(lines, label)?;
    let rows = fence
        .iter()
        .map(|line| parse_row(line))
        .collect::<Result<Vec<_>>>()
        .with_context(|| format!("reading the `{label}` rows"))?;
    Ok((rows, used))
}

/// R1675000: the ids under `CLEARED_LABEL` in `lines`, one `    "<id>",` row each, JSON-escaped; none when a
/// report printed before the list has no such line.
fn parse_cleared(lines: &[&str]) -> Result<Vec<String>> {
    if !lines.contains(&CLEARED_LABEL) {
        return Ok(Vec::new());
    }
    let (fence, _) = fenced(lines, CLEARED_LABEL)?;
    fence
        .iter()
        .map(|line| {
            let id = line
                .strip_prefix("    ")
                .and_then(|rest| rest.strip_suffix(','))
                .with_context(|| format!("not a `    \"<id>\",` row: {line}"))?;
            serde_json::from_str::<String>(id).with_context(|| format!("not an id: {line}"))
        })
        .collect::<Result<Vec<_>>>()
        .with_context(|| format!("reading the `{CLEARED_LABEL}` rows"))
}

/// One `    ("<id>", "<reason>"),` row, its two strings JSON-escaped.
fn parse_row(line: &str) -> Result<(String, String)> {
    let inner = line
        .strip_prefix("    (")
        .and_then(|rest| rest.strip_suffix("),"))
        .with_context(|| format!("not a `    (\"<id>\", \"<reason>\"),` row: {line}"))?;
    serde_json::from_str(&format!("[{inner}]")).with_context(|| format!("not an id and a reason: {line}"))
}

/// What the reports of record dictate for `shadow_ban.rs`: each report's path and header line, oldest
/// first, and both tables' rows.
#[derive(Debug, Clone, PartialEq)]
struct Record {
    reports: Vec<(String, String)>,
    ban: Vec<(String, String)>,
    watch: Vec<(String, String)>,
}

/// The tables the reports of record (path and block, oldest first) dictate. A card takes the row of the
/// latest report that lists it: a ban takes it off `SHADOW_WATCH` and a watch row off `SHADOW_BAN` (R600),
/// and a card a later report cleared has no row in either (R1675000). Each sweep of record covered some
/// cards alone, so each keeps the earlier reports' rows for the rest (R732000, R1186000, R1675000).
/// `SHADOW_BAN` holds `ban_sets`' cards only (R732000), less `unbanned`, the unban lane's removals
/// (R732001). Refuses an unsorted list, a report that both clears and lists a card (R1675000), a ban in
/// the newest report outside `ban_sets`, a set banned past its ceiling (`shadow_ban_ceiling`) and an
/// `unbanned` id no report of record bans.
fn compose(reports: &[(String, Block)], unbanned: &[&str]) -> Result<Record> {
    let Some((newest_path, newest)) = reports.last() else {
        bail!("no report of record");
    };
    for (path, block) in reports {
        ascending(
            block.ban.iter().map(|(id, _)| id.as_str()),
            &format!("{path}'s SHADOW_BAN entries"),
        )?;
        ascending(
            block.watch.iter().map(|(id, _)| id.as_str()),
            &format!("{path}'s SHADOW_WATCH entries"),
        )?;
        ascending(
            block.cleared.iter().map(String::as_str),
            &format!("{path}'s cleared ids"),
        )?;
        let listed = |id: &&String| block.ban.iter().chain(&block.watch).any(|(row, _)| row == *id);
        if let Some(id) = block.cleared.iter().find(listed) {
            bail!("{path} both clears {id} and lists it (R1675000)");
        }
    }
    ascending(unbanned.iter().copied(), "SHADOW_UNBANNED")?;
    for (id, _) in &newest.ban {
        in_ban_sets(id, newest_path)?;
    }
    let mut ban: BTreeMap<String, String> = BTreeMap::new();
    let mut watch: BTreeMap<String, String> = BTreeMap::new();
    for (_, block) in reports {
        // R1675000: a card the report cleared loses the rows an earlier report gave it.
        for id in &block.cleared {
            ban.remove(id);
            watch.remove(id);
        }
        for (id, why) in &block.ban {
            watch.remove(id);
            ban.insert(id.clone(), why.clone());
        }
        for (id, why) in &block.watch {
            ban.remove(id);
            watch.insert(id.clone(), why.clone());
        }
    }
    ban.retain(|id, _| {
        jackioh_cards::CATALOG
            .get(id.as_str())
            .is_some_and(|def| ban_takes(def.set))
    });
    within_ceilings(&ban)?;
    if let Some(id) = unbanned.iter().find(|id| !ban.contains_key(**id)) {
        bail!("SHADOW_UNBANNED names {id}, which no report of record bans");
    }
    Ok(Record {
        reports: reports
            .iter()
            .map(|(path, block)| (path.clone(), block.header.clone()))
            .collect(),
        ban: ban
            .into_iter()
            .filter(|(id, _)| !unbanned.contains(&id.as_str()))
            .collect(),
        watch: watch.into_iter().collect(),
    })
}

/// Fails on the first pair of `ids` that is not in strictly ascending order.
fn ascending<'a>(ids: impl IntoIterator<Item = &'a str>, what: &str) -> Result<()> {
    let ids: Vec<&str> = ids.into_iter().collect();
    match ids.windows(2).find(|pair| pair[0] >= pair[1]) {
        Some(pair) => bail!("{what} are not sorted by id: {} before {}", pair[0], pair[1]),
        None => Ok(()),
    }
}

/// R732000, R1186000, R1885000, R2203000: a card `path` bans is one of `ban_sets`'.
fn in_ban_sets(id: &str, path: &str) -> Result<()> {
    match jackioh_cards::CATALOG.get(id) {
        Some(def) if ban_takes(def.set) => Ok(()),
        other => bail!(
            "{path} bans {id}, {}: the shadow ban holds {} cards only (R732000, R1186000, R1885000, R2203000, R3114001)",
            other.map_or_else(
                || "no catalog card".to_string(),
                |def| format!("a {:?} card", def.set)
            ),
            ban_sets_named()
        ),
    }
}

/// `ban_sets`' names as a sentence: "Meditative, Meditative+, Stinkyscape and Training Grounds".
fn ban_sets_named() -> String {
    let names: Vec<&str> = ban_sets().into_iter().map(SetName::as_str).collect();
    match names.split_last() {
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// R732000, R1186000, R1885000, R2203000, R3114001: `ban` holds no more of each of `ban_sets`' cards than
/// its ceiling, its share of its non-token cards (`shadow_ban_ceiling`).
fn within_ceilings(ban: &BTreeMap<String, String>) -> Result<()> {
    for set in ban_sets() {
        let cards = jackioh_cards::CATALOG
            .values()
            .filter(|def| def.set == set && !def.token)
            .count();
        let banned = ban
            .keys()
            .filter(|id| {
                jackioh_cards::CATALOG
                    .get(id.as_str())
                    .is_some_and(|def| def.set == set)
            })
            .count();
        let most = shadow_ban_ceiling(set, cards).unwrap_or(0);
        if banned > most {
            bail!(
                "the reports of record ban {banned} {set:?} cards of its {cards}, more than its ceiling (R732000, R1186000, R1885000, R2203000, R3114001: at most {most})"
            );
        }
    }
    Ok(())
}

/// The indices of `shadow_ban.rs`'s header block's opening and closing lines.
fn header_span(lines: &[String]) -> Result<(usize, usize)> {
    let begin = lines
        .iter()
        .position(|line| line == HEADER_BEGIN)
        .with_context(|| format!("{SHADOW_BAN_RS} has no `{HEADER_BEGIN}` line"))?;
    let end = lines[begin..]
        .iter()
        .position(|line| line == HEADER_END)
        .map(|offset| offset + begin)
        .with_context(|| format!("{SHADOW_BAN_RS} has no `{HEADER_END}` line after its begin line"))?;
    Ok((begin, end))
}

/// The indices of the first and last line of the table `open` opens: one line when it is empty.
fn table_span(lines: &[String], open: &str) -> Result<(usize, usize)> {
    let from = lines
        .iter()
        .position(|line| line.starts_with(open))
        .with_context(|| format!("{SHADOW_BAN_RS} has no `{open}` line"))?;
    if lines[from] == format!("{open}{TABLE_CLOSE}") {
        return Ok((from, from));
    }
    let to = lines[from..]
        .iter()
        .position(|line| line == TABLE_CLOSE || line == LONE_ROW_CLOSE)
        .map(|offset| offset + from)
        .with_context(|| format!("{SHADOW_BAN_RS}'s `{open}` table is never closed"))?;
    Ok((from, to))
}

/// A table as rustfmt writes it: one row over four lines, an empty table on its opening line, a table of
/// one row as one tuple opened on the table's line and closed on its last.
fn table_lines(open: &str, rows: &[(String, String)]) -> Vec<String> {
    match rows {
        [] => return vec![format!("{open}{TABLE_CLOSE}")],
        [(id, reason)] => {
            return vec![
                format!("{open}("),
                format!("    {},", json_string(id)),
                format!("    {},", json_string(reason)),
                LONE_ROW_CLOSE.to_string(),
            ];
        }
        _ => {}
    }
    let mut out = vec![open.to_string()];
    for (id, reason) in rows {
        out.push("    (".to_string());
        out.push(format!("        {},", json_string(id)));
        out.push(format!("        {},", json_string(reason)));
        out.push("    ),".to_string());
    }
    out.push(TABLE_CLOSE.to_string());
    out
}

/// `file` (`shadow_ban.rs`) with its header block and both tables as `record` dictates, other lines as were.
fn render(file: &str, record: &Record) -> Result<String> {
    let mut lines: Vec<String> = file.split('\n').map(str::to_string).collect();
    let (begin, end) = header_span(&lines)?;
    let header = record
        .reports
        .iter()
        .flat_map(|(path, header)| [format!("{REPORT_PREFIX}{path}"), header.clone()]);
    lines.splice(begin + 1..end, header.collect::<Vec<_>>());
    for (open, rows) in [(BAN_OPEN, &record.ban), (WATCH_OPEN, &record.watch)] {
        let (from, to) = table_span(&lines, open)?;
        lines.splice(from..=to, table_lines(open, rows));
    }
    Ok(lines.join("\n"))
}

/// The paths of the reports of record `file`'s header block names, oldest first.
pub(crate) fn record_paths(file: &str) -> Result<Vec<String>> {
    let lines: Vec<String> = file.split('\n').map(str::to_string).collect();
    let (begin, end) = header_span(&lines)?;
    Ok(lines[begin + 1..end]
        .iter()
        .filter_map(|line| line.strip_prefix(REPORT_PREFIX))
        .map(str::to_string)
        .collect())
}

/// Fails with a line diff unless `file` is what `record` dictates.
fn check_file(file: &str, record: &Record) -> Result<()> {
    let expected = render(file, record)?;
    if expected == file {
        return Ok(());
    }
    let old: Vec<&str> = file.split('\n').collect();
    let new: Vec<&str> = expected.split('\n').collect();
    bail!(
        "{SHADOW_BAN_RS} is not what its reports of record dictate (`-` the file has it, `+` the record dictates it; `cargo jackioh sweep --write` rewrites it):\n{}",
        line_diff(&old, &new).join("\n")
    )
}

/// The lines that differ between `old` and `new` as `-old` and `+new` lines, in file order: shared head and
/// tail dropped, a longest common subsequence between.
fn line_diff(old: &[&str], new: &[&str]) -> Vec<String> {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[head..], &new[head..]);
    let tail = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (old, new) = (&old[..old.len() - tail], &new[..new.len() - tail]);
    let (n, m) = (old.len(), new.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[i] == new[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out: Vec<String> = Vec::new();
    while i < n || j < m {
        if i < n && j < m && old[i] == new[j] {
            i += 1;
            j += 1;
        } else if i < n && (j == m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            out.push(format!("-{}", old[i]));
            i += 1;
        } else {
            out.push(format!("+{}", new[j]));
            j += 1;
        }
    }
    out
}

/// The record `reports` dictate for `file`: the reports named, or those `file`'s header block names.
fn record_of(file: &str, reports: &[String], unbanned: &[&str]) -> Result<Record> {
    let paths = if reports.is_empty() {
        record_paths(file)?
    } else {
        reports.to_vec()
    };
    let mut blocks: Vec<(String, Block)> = Vec::new();
    for path in paths {
        if Path::new(&path)
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            bail!("{path}: name a report of record by its path from the repository root");
        }
        let text =
            std::fs::read_to_string(repo_root().join(&path)).with_context(|| format!("reading {path}"))?;
        let block = parse_block(&text).with_context(|| format!("reading {path}"))?;
        blocks.push((path, block));
    }
    compose(&blocks, unbanned)
}

/// `.github/workflows/sweep.yml:519`'s `sed` parses this line's `N SHADOW_BAN and ...` count: change a fixed word there too.
fn write_summary_line(ban: usize, watch: usize, reports: usize, changed: bool) -> String {
    format!(
        "{SHADOW_BAN_RS}: {ban} SHADOW_BAN and {watch} SHADOW_WATCH entries from {reports} report(s) of record{}",
        if changed { "" } else { ", unchanged" }
    )
}

/// `--write`.
fn run_write(reports: &[String]) -> Result<()> {
    let path = repo_root().join(SHADOW_BAN_RS);
    let file = std::fs::read_to_string(&path).with_context(|| format!("reading {SHADOW_BAN_RS}"))?;
    let record = record_of(&file, reports, SHADOW_UNBANNED)?;
    let written = render(&file, &record)?;
    let changed = written != file;
    if changed {
        std::fs::write(&path, written).with_context(|| format!("writing {SHADOW_BAN_RS}"))?;
    }
    println!(
        "{}",
        write_summary_line(
            record.ban.len(),
            record.watch.len(),
            record.reports.len(),
            changed
        )
    );
    Ok(())
}

/// `--check`.
fn run_check(reports: &[String]) -> Result<()> {
    let file = std::fs::read_to_string(repo_root().join(SHADOW_BAN_RS))
        .with_context(|| format!("reading {SHADOW_BAN_RS}"))?;
    let record = record_of(&file, reports, SHADOW_UNBANNED)?;
    check_file(&file, &record)?;
    println!(
        "{SHADOW_BAN_RS}: as its {} report(s) of record dictate",
        record.reports.len()
    );
    Ok(())
}

/// R1678000: the ids a sweep is due over. When the AI changed (`ai_changed`), every card `ban` holds and
/// every card of `ban_sets` that `watch` holds (the cards a sweep may ban or unban, whose rows the AI that
/// wrote them no longer plays); and every non-token card of each of `new_sets`, the sets that ship now and
/// did not. R6852000: when either holds, also every non-token card of `ban_sets` in `suspects`; suspects alone
/// start no sweep. R6963000: when either holds, also every non-token card of `ban_sets` in `unswept` (the
/// reports' unswept ids no later report judged) and in `unjudged` (the waiver list's unjudged ids), gated to
/// the sets the ban takes from like the suspects: a Classic, Classic+ or Core card can never be banned
/// (R732000); a person sweeps those sets by dispatch (R7323000). Verdict-less cards alone start no sweep
/// either. Sorted, each once.
fn due_ids(
    ai_changed: bool,
    ban: &[(&str, &str)],
    watch: &[(&str, &str)],
    new_sets: &[SetName],
    suspects: &[String],
    unswept: &[String],
    unjudged: &[String],
) -> Vec<String> {
    let in_ban_sets = |id: &str| {
        jackioh_cards::CATALOG
            .get(id)
            .is_some_and(|def| ban_takes(def.set))
    };
    let in_catalog = |id: &String| {
        jackioh_cards::CATALOG
            .get(id.as_str())
            .is_some_and(|def| !def.token)
    };
    let ai = ban
        .iter()
        .chain(watch)
        .map(|(id, _)| *id)
        .filter(|id| ai_changed && in_ban_sets(id))
        .map(str::to_string);
    let sets = jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token && new_sets.contains(&def.set))
        .map(|def| def.id.clone());
    let suspected = suspects
        .iter()
        .filter(|_| ai_changed || !new_sets.is_empty())
        .filter(|id| {
            jackioh_cards::CATALOG
                .get(id.as_str())
                .is_some_and(|def| !def.token && ban_takes(def.set))
        })
        .cloned();
    let verdictless = unswept
        .iter()
        .chain(unjudged)
        .filter(|_| ai_changed || !new_sets.is_empty())
        .filter(|id| in_catalog(id) && in_ban_sets(id))
        .cloned();
    sorted_unique(ai.chain(sets).chain(suspected).chain(verdictless))
}

/// R1678000: what `--due` found since its base.
#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Due {
    /// The commit it read the base from ("" with none).
    base: String,
    /// The base's AI generation (`crates/ai/generation.json`), where it has one.
    base_generation: Option<i64>,
    /// This build's.
    generation: Option<i64>,
    /// The sets this build ships and the base did not.
    new_sets: Vec<String>,
    /// The ids due (`due_ids`).
    ids: Vec<String>,
}

/// R1678000: `--due`'s answer from the base's `generation.json` and `catalog_types.rs` texts (`None` with
/// no base, which counts the AI as changed), against this build's generation, shipped sets, `suspects`,
/// `unswept` and `unjudged`.
fn due_since(
    base: &str,
    base_texts: Option<(Option<&str>, &str)>,
    generation: Option<i64>,
    shipped: &[SetName],
    suspects: &[String],
    unswept: &[String],
    unjudged: &[String],
) -> Result<Due> {
    let (base_generation, base_sets) = match base_texts {
        None => (None, shipped.to_vec()),
        Some((generation_json, sets_source)) => (
            generation_json
                .and_then(|text| serde_json::from_str::<Value>(text).ok())
                .and_then(|record| record.get("generation").and_then(Value::as_i64)),
            shipped_sets(sets_source).context("the base's SHIPPED_SETS")?,
        ),
    };
    let ai_changed = base_texts.is_none() || base_generation != generation;
    let new_sets: Vec<SetName> = shipped
        .iter()
        .filter(|set| !base_sets.contains(set))
        .copied()
        .collect();
    Ok(Due {
        base: base.to_string(),
        base_generation,
        generation,
        new_sets: new_sets.iter().map(|set| set.as_str().to_string()).collect(),
        ids: due_ids(
            ai_changed,
            SHADOW_BAN,
            SHADOW_WATCH,
            &new_sets,
            suspects,
            unswept,
            unjudged,
        ),
    })
}

/// R6852000: the suspect ids of every report `file`'s header block names.
fn record_suspects(file: &str) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for path in record_paths(file)? {
        let text =
            std::fs::read_to_string(repo_root().join(&path)).with_context(|| format!("reading {path}"))?;
        ids.extend(parse_suspects(&text));
    }
    Ok(ids)
}

/// R1186000, R1675000: whether `block` bans, watches or clears `id`.
fn judges(block: &Block, id: &str) -> bool {
    block.ban.iter().any(|(banned, _)| banned == id)
        || block.watch.iter().any(|(watched, _)| watched == id)
        || block.cleared.iter().any(|cleared| cleared == id)
}

/// R6963000: the first `sweep-….md` a waiver reason names.
fn reason_report(reason: &str) -> Option<&str> {
    let from = reason.find("sweep-")?;
    let len = reason[from..].find(".md")? + ".md".len();
    Some(&reason[from..from + len])
}

/// R6963000: the `unjudged` ids of `waived` minus any a report of record after the one its reason names
/// judges (`reports`, oldest first); the named report itself left it unjudged. A reason naming no report
/// of record is an error, so the list cannot rot unseen.
fn unjudged_after(waived: &[(&str, &str)], reports: &[(String, Block)]) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for (id, reason) in waived.iter().filter(|(_, reason)| reason.starts_with("unjudged")) {
        let named = reason_report(reason)
            .with_context(|| format!("the waiver of {id} says `unjudged` but names no `sweep-….md`"))?;
        let at = reports
            .iter()
            .position(|(path, _)| path.rsplit('/').next() == Some(named))
            .with_context(|| format!("the waiver of {id} names {named}, which is no report of record"))?;
        if !reports[at + 1..].iter().any(|(_, block)| judges(block, id)) {
            ids.push((*id).to_string());
        }
    }
    Ok(ids)
}

/// R6963000: the reports of record `file` names, oldest first, with their paths.
fn record_blocks(file: &str) -> Result<Vec<(String, Block)>> {
    record_paths(file)?
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(repo_root().join(&path))
                .with_context(|| format!("reading {path}"))?;
            let block = parse_block(&text).with_context(|| format!("reading {path}"))?;
            Ok((path, block))
        })
        .collect()
}

/// R6963000: `ACTIVATION_LINE_WAIVED`'s unjudged ids against the reports of record of `file`.
fn unjudged_activations(file: &str) -> Result<Vec<String>> {
    unjudged_after(ACTIVATION_LINE_WAIVED, &record_blocks(file)?)
}

/// R6963000: the unswept ids of every report `file`'s header block names, oldest first, minus any card a
/// later report judged (its ban or watch entries, or its cleared ids): the latest row wins (R1186000), so
/// a card a later sweep judged rides no sweep again for having once been unswept.
fn record_unswept(file: &str) -> Result<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for path in record_paths(file)? {
        let text =
            std::fs::read_to_string(repo_root().join(&path)).with_context(|| format!("reading {path}"))?;
        let block = parse_block(&text).with_context(|| format!("reading {path}"))?;
        ids.retain(|id| !judges(&block, id));
        ids.extend(parse_unswept(&text));
    }
    Ok(ids)
}

/// `--due`.
fn run_due(base: &str) -> Result<()> {
    let generation = ai_generation().map(i64::from);
    let file = std::fs::read_to_string(repo_root().join(SHADOW_BAN_RS))
        .with_context(|| format!("reading {SHADOW_BAN_RS}"))?;
    let suspects = record_suspects(&file)?;
    let unswept = record_unswept(&file)?;
    let unjudged = unjudged_activations(&file)?;
    let due = if base.is_empty() {
        due_since(
            base,
            None,
            generation,
            &SHIPPED_SETS,
            &suspects,
            &unswept,
            &unjudged,
        )?
    } else {
        let root = repo_root();
        let sets = show(&root, base, SETS_PATH).with_context(|| format!("{base} has no {SETS_PATH}"))?;
        let record = show(&root, base, GENERATION_PATH);
        due_since(
            base,
            Some((record.as_deref(), &sets)),
            generation,
            &SHIPPED_SETS,
            &suspects,
            &unswept,
            &unjudged,
        )?
    };
    println!("{}", serde_json::to_string(&due)?);
    Ok(())
}

/* replay */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReplayPass {
    One,
    Two,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ReplaySeed {
    text: String,
    pass: ReplayPass,
    tier: Difficulty,
    id: String,
    face: SweepFace,
    n: i32,
}

/// A card id's shape, `<set>-<number>`.
fn is_card_id(text: &str) -> bool {
    text.split_once('-').is_some_and(|(set, number)| {
        !set.is_empty()
            && set.bytes().all(|byte| byte.is_ascii_lowercase())
            && !number.is_empty()
            && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// `text` as a seed `sweep_seed` writes, or why it is not one.
fn parse_replay_seed(text: &str) -> Result<ReplaySeed> {
    let fail = |why: &str| anyhow::anyhow!("replay seed '{text}': {why}");
    let parts: Vec<&str> = text.split(':').collect();
    let (pass, tier, id, face, n) = match parts.as_slice() {
        [pass, tier, id, n] => (*pass, *tier, *id, SweepFace::Base, *n),
        [pass, tier, id, "radiant", n] => (*pass, *tier, *id, SweepFace::Radiant, *n),
        _ => {
            return Err(fail(
                "expected `sweep:<tier>:<id>[:radiant]:<n>` or `sweep2:<tier>:<id>[:radiant]:<n>`",
            ));
        }
    };
    let pass = match pass {
        "sweep" => ReplayPass::One,
        "sweep2" => ReplayPass::Two,
        _ => return Err(fail("it starts with neither `sweep:` nor `sweep2:`")),
    };
    let tier = AI_SWEEP
        .tiers
        .iter()
        .copied()
        .find(|candidate| candidate.as_str() == tier)
        .ok_or_else(|| {
            let known: Vec<&str> = AI_SWEEP.tiers.iter().map(|tier| tier.as_str()).collect();
            fail(&format!(
                "`{tier}` is not a tier the sweep plays ({})",
                known.join(", ")
            ))
        })?;
    if !is_card_id(id) {
        return Err(fail(&format!("`{id}` is not a card id (`<set>-<number>`)")));
    }
    let n: i32 = n
        .parse()
        .ok()
        .filter(|n| *n >= 1)
        .ok_or_else(|| fail(&format!("`{n}` is not a game number (1 or more)")))?;
    Ok(ReplaySeed {
        text: text.to_string(),
        pass,
        tier,
        id: id.to_string(),
        face,
        n,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReportInputs {
    pub(crate) at_risk: Vec<String>,
    /// The Pass 1 flags table's ids flagged `error` or `timeout`.
    pub(crate) pass1_bugs: Vec<String>,
    /// The seeds the report names: first failing games, first re-timed games and suspects' games.
    named: Vec<String>,
    pub(crate) tree: Option<String>,
}

/// The lines under the first heading whose text starts with `title` (any depth: committed reports write `###`).
fn section<'a>(text: &'a str, title: &str) -> Option<Vec<&'a str>> {
    let is_heading = |line: &&str| line.starts_with('#');
    let mut lines = text.lines();
    lines.find(|line| is_heading(line) && line.trim_start_matches('#').trim().starts_with(title))?;
    Some(lines.take_while(|line| !is_heading(line)).collect())
}

fn table_cells(line: &str) -> Vec<String> {
    let mut cells: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut chars = line.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    if !cell.trim().is_empty() {
        cells.push(cell);
    }
    cells
        .into_iter()
        .skip(1)
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn has_flag(list: &str, flag: SweepFlag) -> bool {
    list.split(", ").any(|name| name == flag.as_str())
}

/// The ids of the `<id> <name>, <id> <name>, …` line: an entry begins at a `, ` and a card id, not at every comma.
fn at_risk_entries(line: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut rest = line;
    loop {
        if let Some(id) = rest.split(' ').next().filter(|id| is_card_id(id)) {
            ids.push(id.to_string());
        }
        let next = rest.match_indices(", ").map(|(at, _)| at + 2).find(|at| {
            rest[*at..]
                .split(' ')
                .next()
                .is_some_and(|word| is_card_id(word) && rest[*at..].contains(' '))
        });
        match next {
            Some(at) => rest = &rest[at..],
            None => return ids,
        }
    }
}

/// The seed `text` starts with: a seed holds no space or comma.
fn seed_token(text: &str) -> &str {
    text.split(|c: char| c.is_whitespace() || c == ',')
        .next()
        .unwrap_or("")
}

/// Reads a report's pass-2 inputs. A report without the At risk or Pass 1 flags section fails, rather than
/// replay a game dealt from an empty list.
pub(crate) fn read_report(text: &str) -> Result<ReportInputs> {
    let at_risk_lines = section(text, "At risk (")
        .context("the report has no `At risk (N)` section: is it a sweep report?")?;
    let heading = text
        .lines()
        .find(|line| line.starts_with('#') && line.trim_start_matches('#').trim().starts_with("At risk ("))
        .unwrap_or_default();
    let count: usize = heading
        .split_once("At risk (")
        .and_then(|(_, rest)| rest.split_once(')'))
        .and_then(|(count, _)| count.parse().ok())
        .context("the report's `At risk (N)` heading has no count")?;
    let list = at_risk_lines
        .iter()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or("None.");
    let at_risk = if list == "None." {
        Vec::new()
    } else {
        at_risk_entries(list)
    };
    if at_risk.len() != count {
        bail!(
            "the report's At risk heading says {count} card(s) but its list holds {}",
            at_risk.len()
        );
    }

    let flags_lines = section(text, "Pass 1 flags")
        .context("the report has no `Pass 1 flags` section: is it a sweep report?")?;
    let pass1_bugs = sorted_unique(
        flags_lines
            .iter()
            .filter(|line| line.starts_with('|'))
            .map(|line| table_cells(line))
            .filter(|cells| cells.len() > 4 && is_card_id(&cells[0]))
            .filter(|cells| has_flag(&cells[4], SweepFlag::Error) || has_flag(&cells[4], SweepFlag::Timeout))
            .map(|cells| cells[0].clone()),
    );

    let mut named: Vec<String> = Vec::new();
    for line in section(text, "First failing games").unwrap_or_default() {
        if let Some((_, rest)) = line.split_once("first failing game ") {
            named.push(seed_token(rest).to_string());
            // Never read from the error text, which comes after it.
            let located = rest.split(", first error ").next().unwrap_or(rest);
            if let Some((_, slow)) = located.split_once(FIRST_SLOW_PREFIX) {
                named.push(seed_token(slow).to_string());
            }
        }
    }
    for line in text.lines().filter(|line| line.starts_with(SUSPECT_PREFIX)) {
        if let Some((_, rest)) = line.split_once(" timeout(s) in ") {
            named.push(seed_token(rest).to_string());
        }
    }
    let tree = text
        .lines()
        .find(|line| line.contains("**Tree**:"))
        .and_then(|line| line.split_once(" at `"))
        .map(|(_, rest)| rest.split('`').next().unwrap_or("").to_string())
        .filter(|commit| !commit.is_empty());
    Ok(ReportInputs {
        at_risk,
        pass1_bugs,
        named,
        tree,
    })
}

/// `pass2_keep_out`'s rule over `ban` and a report's pass-1 bug ids (it reads results, which a report lacks);
/// the round-trip test holds the two together.
pub(crate) fn keep_out_of(ban: &[(&str, &str)], pass1_bugs: &[String]) -> Vec<String> {
    let bug = |flags: &[SweepFlag]| flags.contains(&SweepFlag::Error) || flags.contains(&SweepFlag::Timeout);
    sorted_unique(
        ban.iter()
            .filter(|(_, reason)| bug(&ban_flags(reason)))
            .map(|(id, _)| (*id).to_string())
            .chain(pass1_bugs.iter().cloned()),
    )
}

fn short_commit(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// A warning naming both commits when they differ, a note when one is unknown, else nothing.
pub(crate) fn tree_notice(report_tree: Option<&str>, head: Option<&str>) -> Option<String> {
    match (report_tree, head) {
        (Some(tree), Some(head)) if head.starts_with(tree) || tree.starts_with(head) => None,
        (Some(tree), Some(head)) => Some(format!(
            "warning: this checkout is {} but the report ran on {}: a later tree deals and plays differently, so check out {} to replay the report's game",
            short_commit(head),
            short_commit(tree),
            short_commit(tree)
        )),
        (None, _) => Some(
            "the report has no `Tree:` line, so the checkout could not be compared with the tree it ran on"
                .to_string(),
        ),
        (Some(tree), None) => Some(format!(
            "this checkout's commit could not be read, so it could not be compared with {}, the tree the report ran on",
            short_commit(tree)
        )),
    }
}

pub(crate) fn head_commit() -> Option<String> {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(repo_root())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let head = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (!head.is_empty()).then_some(head)
}

#[derive(serde::Serialize)]
#[serde(untagged)]
enum Replayed {
    First(SweepResult),
    Second(SweepPass2),
}

/// Plays the one game `seed` names through the sweep's own call, a pass-2 game dealt as pass 2 dealt it.
fn replay_game(
    seed: &ReplaySeed,
    inputs: &ReportInputs,
    ban: &[(&str, &str)],
    clocks: &Clocks<'_>,
) -> Replayed {
    let games = Some((seed.n, 1));
    match seed.pass {
        ReplayPass::One => Replayed::First(play_pass1(&seed.id, seed.tier, seed.face, games, clocks)),
        ReplayPass::Two => Replayed::Second(play_pass2(
            &seed.id,
            &inputs.at_risk,
            &keep_out_of(ban, &inputs.pass1_bugs),
            seed.tier,
            seed.face,
            games,
            clocks,
        )),
    }
}

/// The game `text` names when it is a seed the report names (whole: `:1` is not `:16`) of a card in `pool`.
fn resolve_replay_seed(text: &str, inputs: &ReportInputs, pool: &[String]) -> Result<ReplaySeed> {
    let seed = parse_replay_seed(text)?;
    if !inputs.named.contains(&seed.text) {
        bail!(
            "replay seed '{text}': the report does not name that game (its first failing and re-timed games and suspects)"
        );
    }
    if !pool.contains(&seed.id) {
        bail!("replay seed '{text}': `{}` is not a non-token card id", seed.id);
    }
    Ok(seed)
}

/// `sweep --replay <seed> --from-report <file>`: prints the game's JSON line as `--pass2` does.
fn run_replay(text: &str, report_path: &str, pool: &[String]) -> Result<()> {
    let report_text =
        std::fs::read_to_string(report_path).with_context(|| format!("reading {report_path}"))?;
    let inputs = read_report(&report_text)?;
    let seed = resolve_replay_seed(text, &inputs, pool)?;
    if let Some(notice) = tree_notice(inputs.tree.as_deref(), head_commit().as_deref()) {
        eprintln!("[ai:sweep] {notice}");
    }
    let now = milliseconds_since(Instant::now());
    let warmed = Cell::new(false);
    let retime = |slow: &SlowDecision<'_>| still_slow(slow, &warmed);
    let clocks = Clocks {
        now: &now,
        retime: &retime,
    };
    let game = timed(
        &format!("replay {}", seed.text),
        || replay_game(&seed, &inputs, SHADOW_BAN, &clocks),
        |_| "played".to_string(),
    );
    emit_line(&game);
    Ok(())
}

fn read_lines(files: &[String]) -> Result<Vec<Value>> {
    let mut lines: Vec<Value> = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file).with_context(|| format!("reading {file}"))?;
        for line in text.split('\n').filter(|line| !line.trim().is_empty()) {
            lines.push(serde_json::from_str(line).with_context(|| format!("parsing a line of {file}"))?);
        }
    }
    Ok(lines)
}

/// A pass-2 line names its forced card (`SweepPass2.forced`); a pass-1 `SweepResult` has no such field (both in `crates/ai/src/sweep.rs`).
fn is_pass2(line: &Value) -> bool {
    line.as_object()
        .is_some_and(|object| object.contains_key("forced"))
}

/// The pass-1 results among `lines`.
fn pass1_lines(lines: &[Value]) -> Result<Vec<SweepResult>> {
    lines
        .iter()
        .filter(|line| !is_pass2(line))
        .map(|line| serde_json::from_value::<SweepResult>(line.clone()).context("reading a pass-1 line"))
        .collect()
}

/// The pass-2 results among `lines`.
fn pass2_lines(lines: &[Value]) -> Result<Vec<SweepPass2>> {
    lines
        .iter()
        .filter(|line| is_pass2(line))
        .map(|line| serde_json::from_value::<SweepPass2>(line.clone()).context("reading a pass-2 line"))
        .collect()
}

/// One result as a JSON line on stdout, flushed, so a slice cut short keeps what it finished.
fn emit_line<T: serde::Serialize>(result: &T) {
    let mut stdout = std::io::stdout().lock();
    let line = serde_json::to_string(result).unwrap_or_default();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
}

/// `cargo jackioh sweep`.
pub fn run(args: Args) -> Result<()> {
    jackioh_cards::register_all();

    if let Some(files) = &args.report {
        let lines = read_lines(files)?;
        print!(
            "{}",
            report(&pass1_lines(&lines)?, &pass2_lines(&lines)?, None, &utc_date())
        );
        return Ok(());
    }
    if let Some(reports) = &args.write {
        return run_write(reports);
    }
    if let Some(reports) = &args.check {
        return run_check(reports);
    }
    if let Some(base) = &args.due {
        return run_due(base);
    }

    // R1420: as `fuzz` does, every set is previewed, so an unshipped set is swept and its cards dealt as
    // filler as they will be once it ships.
    let _preview = preview_every_set();
    let pool: Vec<String> = query(&CatalogQueryArgs::default())
        .iter()
        .map(|def| def.id.clone())
        .collect();
    let pick_ids = |requested: &[String]| -> Vec<String> {
        let unknown: Vec<&str> = requested
            .iter()
            .filter(|id| !pool.contains(id))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            eprintln!(
                "[ai:sweep] not non-token card ids, skipped: {}",
                unknown.join(", ")
            );
        }
        if requested.is_empty() {
            pool.clone()
        } else {
            pool.iter().filter(|id| requested.contains(id)).cloned().collect()
        }
    };

    if let Some(seed) = &args.replay {
        if !args.ids.is_empty() {
            bail!("--replay plays the one game its seed names: it takes no card ids");
        }
        let report_path = args.from_report.as_deref().unwrap_or_default();
        return run_replay(seed, report_path, &pool);
    }

    if let Some(files) = &args.pass2 {
        let files: Vec<String> = files
            .split(',')
            .filter(|file| !file.is_empty())
            .map(str::to_string)
            .collect();
        let first = pass1_lines(&read_lines(&files)?)?;
        let at_risk = at_risk_ids(&first, SHADOW_BAN, SHADOW_WATCH);
        let ids: Vec<String> = pick_ids(&args.ids)
            .into_iter()
            .filter(|id| at_risk.contains(id))
            .collect();
        pass2(
            &ids,
            &at_risk,
            &pass2_keep_out(&first, SHADOW_BAN),
            emit_line::<SweepPass2>,
        );
        return Ok(());
    }

    let ids = pick_ids(&args.ids);
    let started = Instant::now();
    let first = if args.json {
        pass1(&ids, emit_line::<SweepResult>)
    } else {
        pass1(&ids, |_| ())
    };
    if args.json {
        return Ok(());
    }
    let at_risk = at_risk_ids(&first, SHADOW_BAN, SHADOW_WATCH);
    let risky: Vec<String> = ids.iter().filter(|id| at_risk.contains(id)).cloned().collect();
    let second = pass2(&risky, &at_risk, &pass2_keep_out(&first, SHADOW_BAN), |_| ());
    let elapsed = started.elapsed().as_secs_f64().round() as i64;
    print!("{}", report(&first, &second, Some(elapsed), &utc_date()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_fixed_rounds_as_javascript_does() {
        assert_eq!(to_fixed(2.25, 1), "2.3");
        assert_eq!(to_fixed(-2.25, 1), "-2.3");
        assert_eq!(to_fixed(0.75, 1), "0.8");
        assert_eq!(to_fixed(9.95, 1), "9.9");
        assert_eq!(to_fixed(9.75, 1), "9.8");
        assert_eq!(to_fixed(99.95, 0), "100");
        assert_eq!(to_fixed(0.5, 0), "1");
        assert_eq!(to_fixed(-0.04, 1), "-0.0");
        assert_eq!(to_fixed(-0.0, 1), "0.0");
        assert_eq!(to_fixed(12.34, 1), "12.3");
        assert_eq!(to_fixed(-40.0, 1), "-40.0");
        assert_eq!(to_fixed(f64::NAN, 1), "NaN");
    }

    #[test]
    fn the_date_is_iso_shaped() {
        let date = utc_date();
        assert_eq!(date.len(), 10, "{date}");
        assert_eq!(&date[4..5], "-");
        assert_eq!(&date[7..8], "-");
    }

    #[test]
    fn a_slow_decision_line_names_its_turn_hand_field_and_timing() {
        jackioh_cards::register_all();
        let game = jackioh_engine::testkit::scenario(serde_json::json!({
            "seed": "slow-line",
            "active": "p1",
            "turn": 5,
            "p1": { "hand": ["core-055", "core-024"], "mana": 4, "field": ["core-020"] },
            "p2": { "field": ["core-019", { "defId": "core-006", "row": "backrow" }] },
        }));
        let state = game.state();
        let slow = SlowDecision {
            state,
            seat: PlayerId::P1,
            budget: AI_GATE_BUDGET,
            rng: &jackioh_engine::Rng::new("slow-line", 0),
        };
        let legal = legal_actions(state, PlayerId::P1).len();
        assert_eq!(
            slow_line(&slow, r#"{"ms":2400.0}"#, true),
            format!(
                "slow decision: slow-line, turn 5, p1, {legal} legal, hand [core-055, core-024], field p1 [core-020] p2 [core-019, core-006]: {{\"ms\":2400.0}} (still slow)"
            )
        );
        assert!(slow_line(&slow, "{}", false).ends_with("(fast again)"));
    }

    #[test]
    fn a_line_is_pass_2_when_it_names_its_forced_card() {
        assert!(is_pass2(
            &serde_json::json!({ "forced": "core-011", "tier": "easy" })
        ));
        assert!(!is_pass2(&serde_json::json!({ "defId": "core-011" })));
        assert!(!is_pass2(&serde_json::json!([1, 2])));
    }

    #[test]
    fn serialized_pass1_and_pass2_lines_hold_their_forced_card_split() {
        jackioh_cards::register_all();
        let stats: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "core-011", "games": 8, "drawnGames": 5, "affordableTurns": 4, "plays": 0,
            "errors": 0, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        let pass1 = SweepResult {
            stats: stats.clone(),
            tier: jackioh_engine::Difficulty::Easy,
            flags: Vec::new(),
            unswept: false,
            first_failure: None,
            first_slow: None,
        };
        let pass2 = SweepPass2 {
            forced: "core-011".to_string(),
            tier: jackioh_engine::Difficulty::Easy,
            games: 8,
            cards: vec![stats],
            suspects: Vec::new(),
            first_failure: None,
            first_slow: None,
        };
        let pass1_value = serde_json::to_value(&pass1).unwrap();
        let pass2_value = serde_json::to_value(&pass2).unwrap();
        assert!(
            !pass1_value.as_object().unwrap().contains_key("forced"),
            "{pass1_value}"
        );
        assert!(
            pass2_value.as_object().unwrap().contains_key("forced"),
            "{pass2_value}"
        );
        assert!(!is_pass2(&pass1_value));
        assert!(is_pass2(&pass2_value));
        assert_eq!(
            pass1_lines(std::slice::from_ref(&pass1_value)).unwrap(),
            vec![pass1]
        );
        assert!(
            pass2_lines(std::slice::from_ref(&pass1_value))
                .unwrap()
                .is_empty()
        );
        assert!(
            pass1_lines(std::slice::from_ref(&pass2_value))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            pass2_lines(std::slice::from_ref(&pass2_value)).unwrap(),
            vec![pass2]
        );
        assert!(serde_json::from_value::<SweepPass2>(pass1_value).is_err());
        assert!(serde_json::from_value::<SweepResult>(pass2_value).is_err());
    }

    #[test]
    fn a_rows_cells_escape_the_table_bar() {
        jackioh_cards::register_all();
        let stats: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "core-011", "games": 8, "drawnGames": 5, "affordableTurns": 4, "plays": 0,
            "errors": 0, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        let line = row(&stats, "easy", "a|b");
        assert!(line.starts_with("| core-011 | "), "{line}");
        assert!(line.contains(" a\\|b "), "{line}");
        assert!(
            line.ends_with(" | 5/8 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |"),
            "{line}"
        );
    }

    #[test]
    fn r977000_a_row_shows_the_raw_timeouts_beside_the_timeouts() {
        jackioh_cards::register_all();
        let stats: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "core-011", "games": 8, "drawnGames": 5, "affordableTurns": 4, "plays": 2,
            "errors": 0, "timeouts": 1, "rawTimeouts": 3, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        let line = row(&stats, "easy", "timeout");
        assert!(
            line.ends_with(" | 5/8 | 4 | 0 | 0 | 2 | 0 | 0 | 0 | 1 | 3 | n/a |"),
            "{line}"
        );
        assert!(TABLE_HEAD[0].contains("| errors | timeouts | raw timeouts |"));
        let bars = line.matches('|').count();
        assert!(TABLE_HEAD.iter().all(|head| head.matches('|').count() == bars));
    }

    #[test]
    fn r2425000_a_row_shows_the_playable_turns_beside_the_affordable_turns() {
        jackioh_cards::register_all();
        let stats: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "traininggrounds-025", "games": 8, "drawnGames": 4, "affordableTurns": 18,
            "playableTurns": 5, "plays": 0, "errors": 0, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        let line = row(&stats, "easy", "neverPlayed");
        assert!(
            line.ends_with(" | 4/8 | 18 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 0 | n/a |"),
            "{line}"
        );
        assert!(TABLE_HEAD[0].contains("| affordable turns | draw-cast games | playable turns | plays |"));
        let bars = line.matches('|').count();
        assert!(TABLE_HEAD.iter().all(|head| head.matches('|').count() == bars));
    }

    #[test]
    fn r6622000_a_row_shows_the_draw_cast_games_beside_the_affordable_turns() {
        jackioh_cards::register_all();
        let drawn: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "core-011", "games": 8, "drawnGames": 5, "affordableTurns": 0, "drawCastGames": 3,
            "plays": 0, "errors": 0, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        let line = row(&drawn, "easy", "cleared");
        assert!(line.contains(" | 5/8 | 0 | 3 | 0 | 0 | "), "{line}");
        // A slice predating the field reads 0, as the analysis loader does.
        let old: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "core-011", "games": 8, "drawnGames": 5, "affordableTurns": 4, "plays": 2,
            "errors": 0, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        assert!(row(&old, "easy", "cleared").contains(" | 5/8 | 4 | 0 | 0 | 2 | "));
        assert!(TABLE_HEAD[0].contains("| affordable turns | draw-cast games | playable turns |"));
        let bars = line.matches('|').count();
        assert!(TABLE_HEAD.iter().all(|head| head.matches('|').count() == bars));
    }

    #[test]
    fn r6496000_a_row_shows_the_uses_and_the_landed_uses_after_the_plays() {
        jackioh_cards::register_all();
        let stats: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "core-011", "games": 8, "drawnGames": 5, "affordableTurns": 4, "playableTurns": 4,
            "plays": 3, "uses": 2, "landedUses": 1, "errors": 0, "timeouts": 0, "evalDeltaSum": 0,
            "evalDeltaCount": 0
        }))
        .unwrap();
        let line = row(&stats, "easy", "cleared");
        assert!(
            line.ends_with(" | 5/8 | 4 | 0 | 4 | 3 | 2 | 1 | 0 | 0 | 0 | n/a |"),
            "{line}"
        );
        assert!(TABLE_HEAD[0].contains("| plays | uses | landed uses | errors |"));
        let bars = line.matches('|').count();
        assert_eq!(bars, 17);
        assert!(TABLE_HEAD.iter().all(|head| head.matches('|').count() == bars));
    }

    #[test]
    fn a_rows_face_cell_follows_its_tier() {
        jackioh_cards::register_all();
        let radiant: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": "core-011", "face": "radiant", "games": 8, "drawnGames": 5, "affordableTurns": 4,
            "plays": 2, "errors": 1, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        let base = SweepStats {
            face: SweepFace::Base,
            ..radiant.clone()
        };
        let line = row(&radiant, "easy", "error");
        assert!(line.contains(" | easy | radiant | error | "), "{line}");
        let base_line = row(&base, "easy", "cleared");
        assert!(base_line.contains(" | easy | base | "), "{base_line}");
        assert!(TABLE_HEAD[0].contains("| tier | face | flags |"));
        let bars = line.matches('|').count();
        assert!(TABLE_HEAD.iter().all(|head| head.matches('|').count() == bars));
    }

    #[test]
    fn the_report_names_the_radiant_face() {
        jackioh_cards::register_all();
        let lines: Vec<Value> = [
            r#"{"defId":"meditative-011","games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3,"errors":0,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"easy","flags":[],"unswept":false}"#,
            r#"{"defId":"meditative-011","face":"radiant","games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3,"errors":1,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"easy","flags":["error"],"unswept":false}"#,
        ]
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
        let printed = report(&pass1_lines(&lines).unwrap(), &[], None, FIXTURE_DATE);
        assert!(printed.contains("| easy | radiant | error |"), "{printed}");
        // Pass 2's table shows each face's own flags.
        let second: Vec<SweepPass2> = [
            r#"{"forced":"meditative-011","tier":"easy","games":24,"cards":[{"defId":"meditative-011","games":24,"drawnGames":18,"affordableTurns":20,"playableTurns":20,"plays":9,"errors":0,"timeouts":0,"evalDeltaSum":18,"evalDeltaCount":9}],"suspects":[]}"#,
            r#"{"forced":"meditative-011","tier":"easy","games":24,"cards":[{"defId":"meditative-011","face":"radiant","games":24,"drawnGames":18,"affordableTurns":20,"playableTurns":20,"plays":9,"errors":0,"timeouts":0,"evalDeltaSum":18,"evalDeltaCount":9}],"suspects":[]}"#,
        ]
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
        let both = report(&pass1_lines(&lines).unwrap(), &second, None, FIXTURE_DATE);
        let table: Vec<&str> = both
            .lines()
            .skip_while(|line| !line.starts_with("## Pass 2"))
            .filter(|line| line.starts_with("| meditative-011 "))
            .collect();
        assert_eq!(table.len(), 2, "{both}");
        assert!(table[0].contains(" | easy | base | cleared | "), "{both}");
        assert!(table[1].contains(" | easy | radiant | error | "), "{both}");
        let block = parse_block(&printed).unwrap();
        assert_eq!(
            block.ban,
            [pair(
                "meditative-011",
                "error: easy (Radiant): 1 engine or search error(s) over 8 games"
            )]
        );
        assert!(
            block.header.contains("`sweep:<tier>:<id>:radiant:<n>`"),
            "{}",
            block.header
        );
    }

    #[test]
    fn r5248000_a_pass_2_row_shows_a_flag_only_on_the_tier_that_raised_it() {
        jackioh_cards::register_all();
        let lines: Vec<Value> = [
            r#"{"defId":"core-011","games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3,"errors":0,"timeouts":1,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"easy","flags":["timeout"],"unswept":false}"#,
            r#"{"defId":"core-011","games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3,"errors":0,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"hard","flags":[],"unswept":false}"#,
        ]
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
        let second: Vec<SweepPass2> = [
            r#"{"forced":"core-011","tier":"easy","games":24,"cards":[{"defId":"core-011","games":24,"drawnGames":18,"affordableTurns":20,"playableTurns":20,"plays":9,"errors":0,"timeouts":0,"evalDeltaSum":18,"evalDeltaCount":9}],"suspects":[]}"#,
            r#"{"forced":"core-011","tier":"hard","games":24,"cards":[{"defId":"core-011","games":24,"drawnGames":18,"affordableTurns":20,"playableTurns":20,"plays":9,"errors":0,"timeouts":0,"evalDeltaSum":18,"evalDeltaCount":9}],"suspects":[]}"#,
        ]
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
        let printed = report(&pass1_lines(&lines).unwrap(), &second, None, FIXTURE_DATE);
        let table: Vec<&str> = printed
            .lines()
            .skip_while(|line| !line.starts_with("## Pass 2"))
            .filter(|line| line.starts_with("| core-011 "))
            .collect();
        assert_eq!(table.len(), 2, "{printed}");
        assert!(table[0].contains(" | easy | base | timeout | "), "{printed}");
        assert!(table[1].contains(" | hard | base | cleared | "), "{printed}");
    }

    // R7323000: a flagged Core card is watched; a flagged Meditative card is still banned.
    #[test]
    fn r7323000_a_flagged_card_of_an_earlier_set_is_watched_under_its_flags() {
        jackioh_cards::register_all();
        let flagged = |id: &str| {
            format!(
                r#"{{"defId":"{id}","games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3,"errors":0,"timeouts":1,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"easy","flags":["timeout"],"unswept":false}}"#
            )
        };
        let lines: Vec<Value> = [flagged("core-011"), flagged("meditative-011")]
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let ids = |rows: &[(String, String)]| rows.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
        let printed = report(&pass1_lines(&lines).unwrap(), &[], None, FIXTURE_DATE);
        assert!(printed.contains("1 banned, 1 watched"), "{printed}");
        let block = parse_block(&printed).unwrap();
        assert_eq!(ids(&block.ban), ["meditative-011"]);
        assert_eq!(ids(&block.watch), ["core-011"]);
        assert!(
            block.watch[0].1.starts_with("timeout: easy: "),
            "{:?}",
            block.watch
        );
        let record = compose_one(block, &[]).unwrap();
        assert_eq!(ids(&record.watch), ["core-011"]);
        assert!(record.ban.iter().all(|(id, _)| id != "core-011"));
    }

    #[test]
    fn r1675000_a_pass_2_row_of_a_card_dealt_only_as_filler_reads_not_judged() {
        jackioh_cards::register_all();
        let lines: Vec<Value> = [
            r#"{"defId":"core-011","games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3,"errors":0,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"easy","flags":[],"unswept":false}"#,
            r#"{"defId":"core-011","games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3,"errors":0,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"hard","flags":[],"unswept":false}"#,
        ]
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
        let cards = r#"[{"defId":"core-011","games":24,"drawnGames":18,"affordableTurns":20,"playableTurns":20,"plays":9,"errors":0,"timeouts":0,"evalDeltaSum":18,"evalDeltaCount":9},{"defId":"core-012","games":12,"drawnGames":9,"affordableTurns":30,"playableTurns":25,"plays":0,"errors":0,"timeouts":0,"evalDeltaSum":0,"evalDeltaCount":0}]"#;
        let second: Vec<SweepPass2> = ["easy", "hard"]
            .iter()
            .map(|tier| {
                serde_json::from_str(&format!(
                    r#"{{"forced":"core-011","tier":"{tier}","games":24,"cards":{cards},"suspects":[]}}"#
                ))
                .unwrap()
            })
            .collect();
        let printed = report(&pass1_lines(&lines).unwrap(), &second, None, FIXTURE_DATE);
        let section: Vec<&str> = printed
            .lines()
            .skip_while(|line| !line.starts_with("## Pass 2"))
            .take_while(|line| !line.starts_with("## Suspects"))
            .collect();
        let filler: Vec<&&str> = section
            .iter()
            .filter(|line| line.starts_with("| core-012 "))
            .collect();
        assert_eq!(filler.len(), 2, "{printed}");
        for line in &filler {
            assert!(line.contains(" | not judged | "), "{printed}");
            assert!(!line.contains("cleared"), "{printed}");
        }
        let forced: Vec<&&str> = section
            .iter()
            .filter(|line| line.starts_with("| core-011 "))
            .collect();
        assert_eq!(forced.len(), 2, "{printed}");
        assert!(forced[0].contains(" | easy | base | cleared | "), "{printed}");
        assert!(forced[1].contains(" | hard | base | cleared | "), "{printed}");
        assert!(section.contains(&PASS_2_NOTE), "{printed}");
        assert_eq!(section[1], "", "{printed}");
        assert_eq!(section[2], PASS_2_NOTE, "{printed}");
        let block = parse_block(&printed).unwrap();
        assert_eq!(block.cleared, ["core-011"]);
        assert!(!block.cleared.iter().any(|id| id == "core-012"));
        assert!(block.ban.is_empty() && block.watch.is_empty(), "{printed}");
    }

    #[test]
    fn r5248000_the_still_slow_verdict_is_the_margin() {
        assert!(!retimed_over_limit(2242.0));
        assert!(retimed_over_limit(3500.0));
    }

    /// Pass-1 and pass-2 lines as the slices emit them: meditative-011 and -012 time out, core-001 and
    /// meditative-022 are at risk (pass 2 cleared meditative-022's deal but not its watch).
    const FIXTURE_LINES: &str = r#"{"defId":"meditative-011","games":8,"drawnGames":7,"affordableTurns":7,"playableTurns":7,"plays":2,"errors":0,"timeouts":3,"evalDeltaSum":3.6,"evalDeltaCount":2,"tier":"easy","flags":["timeout"],"unswept":false}
{"defId":"meditative-011","games":8,"drawnGames":5,"affordableTurns":9,"playableTurns":9,"plays":2,"errors":0,"timeouts":1,"evalDeltaSum":12.4,"evalDeltaCount":2,"tier":"hard","flags":["timeout"],"unswept":false}
{"defId":"meditative-012","games":8,"drawnGames":5,"affordableTurns":1,"playableTurns":1,"plays":5,"errors":0,"timeouts":11,"evalDeltaSum":80,"evalDeltaCount":5,"tier":"easy","flags":["timeout"],"unswept":false}
{"defId":"meditative-012","games":8,"drawnGames":4,"affordableTurns":2,"playableTurns":2,"plays":3,"errors":0,"timeouts":0,"evalDeltaSum":30,"evalDeltaCount":3,"tier":"hard","flags":[],"unswept":false}
{"defId":"meditative-022","games":8,"drawnGames":6,"affordableTurns":12,"playableTurns":12,"plays":1,"errors":0,"timeouts":0,"evalDeltaSum":-4.8,"evalDeltaCount":1,"tier":"easy","flags":[],"unswept":false}
{"defId":"meditative-022","games":8,"drawnGames":3,"affordableTurns":2,"playableTurns":2,"plays":2,"errors":0,"timeouts":0,"evalDeltaSum":4,"evalDeltaCount":2,"tier":"hard","flags":[],"unswept":false}
{"defId":"core-001","games":8,"drawnGames":6,"affordableTurns":23,"playableTurns":23,"plays":0,"errors":0,"timeouts":0,"evalDeltaSum":0,"evalDeltaCount":0,"tier":"easy","flags":["neverPlayed"],"unswept":false}
{"defId":"core-001","games":8,"drawnGames":2,"affordableTurns":2,"playableTurns":2,"plays":1,"errors":0,"timeouts":0,"evalDeltaSum":1.5,"evalDeltaCount":1,"tier":"hard","flags":[],"unswept":false}
{"forced":"meditative-022","tier":"easy","games":24,"cards":[{"defId":"meditative-022","games":24,"drawnGames":18,"affordableTurns":30,"playableTurns":30,"plays":12,"errors":0,"timeouts":0,"evalDeltaSum":24,"evalDeltaCount":12}],"suspects":[]}
"#;

    const FIXTURE_REPORT: &str = "training/history/sweep-fixture.md";
    const FIXTURE_DATE: &str = "2026-10-18";
    const WATCH_CORE_002: &str = "at risk: hard: pass 1 affordable on 7 turns over 8 games, never played";

    fn pair(id: &str, reason: &str) -> (String, String) {
        (id.to_string(), reason.to_string())
    }

    /// The fixture lines' report, as `report` prints it for `date`.
    fn fixture_report(date: &str) -> String {
        let lines: Vec<Value> = FIXTURE_LINES
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        report(
            &pass1_lines(&lines).unwrap(),
            &pass2_lines(&lines).unwrap(),
            None,
            date,
        )
    }

    const STATS_PREFIX: &str = r#""games":8,"drawnGames":6,"affordableTurns":5,"playableTurns":5,"plays":3"#;

    /// A pass-2 line forced `core-011` at hard, three suspects all in one game; `first_errors` is each
    /// one's `firstError` member (empty for none).
    fn suspect_line(first_errors: [&str; 3]) -> String {
        let suspects: Vec<String> = ["core-012", "core-013", "core-014"]
            .iter()
            .zip(first_errors)
            .map(|(id, first_error)| {
                format!(
                    r#"{{"defId":"{id}","seed":"sweep2:hard:core-011:19","forced":"core-011","errors":1,"timeouts":0{first_error}}}"#
                )
            })
            .collect();
        format!(
            r#"{{"forced":"core-011","tier":"hard","games":24,"cards":[{{"defId":"core-011",{STATS_PREFIX},"errors":1,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3}}],"suspects":[{}]}}"#,
            suspects.join(",")
        )
    }

    #[test]
    fn a_suspect_line_names_the_games_first_error_and_a_game_without_one_reads_as_before() {
        jackioh_cards::register_all();
        let boom = r#","firstError":{"seat":"p1","message":"controller ai threw: boom\nsecond line"}"#;
        let line: Value = serde_json::from_str(&suspect_line([boom, boom, ""])).unwrap();
        let printed = report(&[], &pass2_lines(&[line]).unwrap(), None, FIXTURE_DATE);
        let suspects: Vec<&str> = printed
            .lines()
            .filter(|line| line.starts_with("- suspect:"))
            .collect();
        assert_eq!(suspects.len(), 3, "{printed}");
        for line in &suspects[..2] {
            assert!(
                line.contains(" in sweep2:hard:core-011:19 (forced core-011 "),
                "{line}"
            );
            assert!(
                line.ends_with(
                    ", first error p1: controller ai threw: boom second line; banned only if its own games repeat it"
                ),
                "{line}"
            );
        }
        assert!(
            suspects[2].ends_with("); banned only if its own games repeat it"),
            "{}",
            suspects[2]
        );
        assert!(!suspects[2].contains("first error"), "{}", suspects[2]);
    }

    /// A pass-1 error line, a pass-1 timeout-only line and a pass-2 error line, each naming its first
    /// failing game (`with_text`) or none.
    fn failing_lines(with_text: bool) -> (Vec<SweepResult>, Vec<SweepPass2>) {
        let failure = |value: &str| {
            if with_text {
                value.to_string()
            } else {
                String::new()
            }
        };
        let lines: Vec<Value> = [
            format!(
                r#"{{"defId":"core-011","face":"radiant",{STATS_PREFIX},"errors":1,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"easy","flags":["error"],"unswept":false{}}}"#,
                failure(
                    r#","firstFailure":{"seed":"sweep:easy:core-011:radiant:3","error":{"seat":"p2","message":"controller ai threw: boom"}}"#
                )
            ),
            format!(
                r#"{{"defId":"core-012",{STATS_PREFIX},"errors":0,"timeouts":2,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"hard","flags":["timeout"],"unswept":false{}}}"#,
                failure(r#","firstFailure":{"seed":"sweep:hard:core-012:2"}"#)
            ),
            suspect_line(["", "", ""]),
        ]
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
        let mut second = pass2_lines(&lines).unwrap();
        if with_text {
            second[0].first_failure = Some(SweepFirstFailure {
                seed: "sweep2:hard:core-011:19".to_string(),
                error: Some(ThrownError {
                    seat: PlayerId::P1,
                    message: "search panic: oops".to_string(),
                }),
            });
            second[0].first_slow = Some(SweepFirstSlow {
                seed: "sweep2:hard:core-011:7".to_string(),
                turn: 12,
                decision: 31,
            });
        }
        (pass1_lines(&lines).unwrap(), second)
    }

    #[test]
    fn the_report_names_the_first_failing_game_behind_each_error_or_timeout_flag() {
        jackioh_cards::register_all();
        let (first, second) = failing_lines(true);
        let printed = report(&first, &second, None, FIXTURE_DATE);
        let lines: Vec<&str> = printed
            .lines()
            .skip_while(|line| *line != FIRST_FAILURES_HEADING)
            .skip(2)
            .take_while(|line| line.starts_with("- "))
            .collect();
        assert_eq!(
            lines,
            [
                format!(
                    "- error: core-011 {} at easy, radiant face, pass 1: first failing game sweep:easy:core-011:radiant:3, first error p2: controller ai threw: boom",
                    name_of("core-011")
                ),
                format!(
                    "- timeout: core-012 {} at hard, base face, pass 1: first failing game sweep:hard:core-012:2",
                    name_of("core-012")
                ),
                format!(
                    "- error: core-011 {} at hard, base face, pass 2: first failing game sweep2:hard:core-011:19, first re-timed at sweep2:hard:core-011:7 turn 12, decision 31, first error p1: search panic: oops",
                    name_of("core-011")
                ),
            ],
            "{printed}"
        );
        let at = |needle: &str| {
            printed
                .find(needle)
                .unwrap_or_else(|| panic!("no {needle}: {printed}"))
        };
        assert!(at("## Suspects") < at(FIRST_FAILURES_HEADING));
        assert!(at(FIRST_FAILURES_HEADING) < at("## Unswept"));
    }

    #[test]
    fn the_report_names_the_first_re_timed_decision_and_replay_accepts_its_game() {
        jackioh_cards::register_all();
        let (first, mut second) = failing_lines(true);
        // An error's free text names no game, whatever it says.
        if let Some(error) = second[0].first_failure.as_mut().and_then(|f| f.error.as_mut()) {
            error.message = "boom first re-timed at sweep2:hard:core-011:9 turn 1".to_string();
        }
        let printed = report(&first, &second, None, FIXTURE_DATE);
        assert!(
            printed.contains(
                "pass 2: first failing game sweep2:hard:core-011:19, first re-timed at sweep2:hard:core-011:7 turn 12, decision 31, first error p1: boom first"
            ),
            "{printed}"
        );
        let inputs = read_report(&printed).unwrap();
        let pool = vec!["core-011".to_string()];
        for seed in ["sweep2:hard:core-011:19", "sweep2:hard:core-011:7"] {
            assert!(inputs.named.contains(&seed.to_string()), "{:?}", inputs.named);
            assert_eq!(resolve_replay_seed(seed, &inputs, &pool).unwrap().text, seed);
        }
        second[0].first_slow = None;
        let inputs = read_report(&report(&first, &second, None, FIXTURE_DATE)).unwrap();
        assert!(resolve_replay_seed("sweep2:hard:core-011:9", &inputs, &pool).is_err());
    }

    #[test]
    fn a_report_with_no_failure_text_prints_no_section_and_the_text_changes_no_ban() {
        jackioh_cards::register_all();
        assert!(!fixture_report(FIXTURE_DATE).contains(FIRST_FAILURES_HEADING));
        let (first, second) = failing_lines(true);
        let (bare_first, bare_second) = failing_lines(false);
        let with_text = report(&first, &second, None, FIXTURE_DATE);
        let without = report(&bare_first, &bare_second, None, FIXTURE_DATE);
        assert!(!without.contains(FIRST_FAILURES_HEADING), "{without}");
        assert_eq!(parse_block(&with_text).unwrap(), parse_block(&without).unwrap());
    }

    /// That report's `shadow_ban.rs` section, traced by hand through `sweep_verdict`.
    fn fixture_block() -> Block {
        let budget = serde_json::to_string(&AI_GATE_BUDGET).unwrap();
        Block {
            header: format!(
                "// Sweep of record: {FIXTURE_DATE} (UTC), `cargo jackioh sweep`, pass 1 over 4 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 1 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {budget}."
            ),
            ban: vec![
                pair(
                    "meditative-011",
                    "timeout: easy: 3 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions; hard: 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
                ),
                pair(
                    "meditative-012",
                    "timeout: easy: 11 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
                ),
            ],
            watch: vec![
                pair(
                    "core-001",
                    "at risk: easy: pass 1 affordable on 23 turns and playable on 23 over 8 games, never played",
                ),
                pair(
                    "meditative-022",
                    "at risk: easy: pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change -4.8; pass 2 cleared: 12 plays over 24 games",
                ),
            ],
            cleared: Vec::new(),
        }
    }

    /// A `shadow_ban.rs` with the header block and both tables, and a row of its own.
    fn fixture_file() -> String {
        format!(
            "//! The fixture's module doc.\n\n{HEADER_BEGIN}\n{HEADER_END}\n\n/// The ban.\n{BAN_OPEN}];\n\n/// The watch.\n{WATCH_OPEN}\n    (\n        \"core-002\",\n        \"{WATCH_CORE_002}\",\n    ),\n];\n"
        )
    }

    /// What `--write` makes of `fixture_file` from `fixture_block`.
    fn fixture_written() -> String {
        let block = fixture_block();
        let mut rows = String::new();
        for (open, table) in [(BAN_OPEN, &block.ban), (WATCH_OPEN, &block.watch)] {
            rows.push_str(&format!("{open}\n"));
            for (id, reason) in table {
                rows.push_str(&format!(
                    "    (\n        \"{id}\",\n        \"{reason}\",\n    ),\n"
                ));
            }
            rows.push_str("];\n");
            if open == BAN_OPEN {
                rows.push_str("\n/// The watch.\n");
            }
        }
        format!(
            "//! The fixture's module doc.\n\n{HEADER_BEGIN}\n// Report of record: {FIXTURE_REPORT}\n{}\n{HEADER_END}\n\n/// The ban.\n{rows}",
            block.header
        )
    }

    fn fixture_record() -> Record {
        compose(&[(FIXTURE_REPORT.to_string(), fixture_block())], &[]).unwrap()
    }

    fn block_of(ban: &[String], watch: &[&str]) -> Block {
        Block {
            header: format!("{SWEEP_PREFIX}{FIXTURE_DATE} (UTC), fixture."),
            ban: ban.iter().map(|id| pair(id, "timeout: easy: fixture")).collect(),
            watch: watch.iter().map(|id| pair(id, "at risk: fixture")).collect(),
            cleared: Vec::new(),
        }
    }

    fn meditative_ids(first: usize, last: usize) -> Vec<String> {
        (first..=last).map(|n| format!("meditative-{n:03}")).collect()
    }

    fn compose_one(block: Block, unbanned: &[&str]) -> Result<Record> {
        compose(&[(FIXTURE_REPORT.to_string(), block)], unbanned)
    }

    #[test]
    fn the_report_block_reads_back_as_it_was_printed() {
        jackioh_cards::register_all();
        let printed = fixture_report(FIXTURE_DATE);
        assert_eq!(parse_block(&printed).unwrap(), fixture_block());
        let committed = printed.replace("## For crates", "### For crates");
        assert_ne!(committed, printed);
        assert_eq!(parse_block(&committed).unwrap(), fixture_block());
    }

    #[test]
    fn the_report_block_is_the_text_the_report_always_printed() {
        let block = fixture_block();
        let lines = block_lines(&block);
        assert_eq!(lines[0], "## For crates/ai/src/shadow_ban.rs");
        assert_eq!(lines[2], "Header line:");
        assert_eq!(lines[4], block.header);
        assert!(lines.iter().any(|line| line == "SHADOW_BAN entries:"));
        assert!(lines.iter().any(|line| line == "SHADOW_WATCH entries:"));
        assert!(lines.iter().any(|line| line == CLEARED_LABEL));
        assert_eq!(lines.last().map(String::as_str), Some("```"));
        assert!(parse_block("# Report\n\nNo section.\n").is_err());
        assert!(parse_block("## For crates/ai/src/shadow_ban.rs\n\nHeader line:\n\n// nope\n").is_err());
    }

    #[test]
    fn a_fixture_sweep_through_write_gives_the_expected_tables_and_header_byte_for_byte() {
        jackioh_cards::register_all();
        let record = fixture_record();
        let written = render(&fixture_file(), &record).unwrap();
        assert_eq!(written, fixture_written());
        assert!(written.contains("        \"meditative-011\",\n"));
        assert!(!written.contains("core-002"), "the stale row is gone");
        assert_eq!(render(&written, &record).unwrap(), written);
        check_file(&written, &record).unwrap();
        assert!(check_file(&fixture_file(), &record).is_err());
    }

    #[test]
    fn a_table_of_one_row_is_written_as_rustfmt_writes_it() {
        jackioh_cards::register_all();
        // #1675's sweep left `SHADOW_BAN` one row, written as one tuple.
        let lone = compose_one(
            block_of(&["meditative-011".to_string()], &["meditative-022"]),
            &[],
        )
        .unwrap();
        let written = render(&fixture_file(), &lone).unwrap();
        for (open, id, reason) in [
            (BAN_OPEN, "meditative-011", "timeout: easy: fixture"),
            (WATCH_OPEN, "meditative-022", "at risk: fixture"),
        ] {
            let table = format!("{open}(\n    \"{id}\",\n    \"{reason}\",\n)];\n");
            assert!(written.contains(&table), "{written}");
        }
        assert_eq!(render(&written, &lone).unwrap(), written);
        check_file(&written, &lone).unwrap();
        let record = fixture_record();
        assert_eq!(render(&written, &record).unwrap(), fixture_written());
        let empty = compose_one(block_of(&[], &[]), &[]).unwrap();
        let emptied = render(&written, &empty).unwrap();
        assert!(emptied.contains(&format!("{BAN_OPEN}];\n")), "{emptied}");
        assert!(emptied.contains(&format!("{WATCH_OPEN}];\n")), "{emptied}");
    }

    #[test]
    fn write_leaves_the_unban_lanes_removals_out_of_shadow_ban() {
        jackioh_cards::register_all();
        let record = compose_one(fixture_block(), &["meditative-012"]).unwrap();
        assert_eq!(
            record.ban.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
            ["meditative-011"]
        );
        assert_eq!(record.watch.len(), 2);
        let error = compose_one(fixture_block(), &["meditative-099"]).unwrap_err();
        assert!(error.to_string().contains("SHADOW_UNBANNED"), "{error}");
    }

    #[test]
    fn check_fails_with_a_diff_when_a_row_is_added_removed_or_reordered_by_hand_or_the_header_is_stale() {
        jackioh_cards::register_all();
        let record = fixture_record();
        let good = fixture_written();
        let core_001 = "    (\n        \"core-001\",\n        \"at risk: easy: pass 1 affordable on 23 turns and playable on 23 over 8 games, never played\",\n    ),\n";
        let meditative_022 = "    (\n        \"meditative-022\",\n        \"at risk: easy: pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change -4.8; pass 2 cleared: 12 plays over 24 games\",\n    ),\n";
        assert!(good.contains(core_001) && good.contains(meditative_022));
        let diff = |file: &str| check_file(file, &record).unwrap_err().to_string();

        let added = good.replace(
            core_001,
            &format!("    (\n        \"core-005\",\n        \"{WATCH_CORE_002}\",\n    ),\n{core_001}"),
        );
        let error = diff(&added);
        assert!(error.contains("-        \"core-005\","), "{error}");
        assert!(error.contains("cargo jackioh sweep --write"), "{error}");

        let removed = good.replace(core_001, "");
        let error = diff(&removed);
        assert!(error.contains("+        \"core-001\","), "{error}");

        let reordered = good
            .replace(core_001, "@@")
            .replace(meditative_022, core_001)
            .replace("@@", meditative_022);
        let error = diff(&reordered);
        let names_a_row = |sign: char| {
            error.lines().any(|line| {
                line.starts_with(sign)
                    && (line.contains("\"core-001\"") || line.contains("\"meditative-022\""))
            })
        };
        assert!(names_a_row('-') && names_a_row('+'), "{error}");

        let stale = good.replace("// Sweep of record: 2026-10-18", "// Sweep of record: 2026-10-11");
        let error = diff(&stale);
        assert!(error.contains("\n-// Sweep of record: 2026-10-11"), "{error}");
        assert!(error.contains("\n+// Sweep of record: 2026-10-18"), "{error}");
    }

    #[test]
    fn write_refuses_a_pre_meditative_ban_and_more_than_half_the_meditative_set() {
        jackioh_cards::register_all();
        let error = compose_one(block_of(&["core-001".to_string()], &[]), &[]).unwrap_err();
        assert!(error.to_string().contains("R732000"), "{error}");
        let error = compose_one(block_of(&["nonesuch-001".to_string()], &[]), &[]).unwrap_err();
        assert!(error.to_string().contains("no catalog card"), "{error}");
        let error = compose_one(block_of(&meditative_ids(1, 52), &[]), &[]).unwrap_err();
        assert!(error.to_string().contains("more than its ceiling"), "{error}");
        assert!(compose_one(block_of(&meditative_ids(1, 51), &[]), &[]).is_ok());
        // Only the newest report's bans are held to it: an older sweep banned the earlier sets.
        let older = block_of(&["core-001".to_string()], &[]);
        let newest = block_of(&meditative_ids(1, 3), &[]);
        let both = [("a.md".to_string(), older), ("b.md".to_string(), newest)];
        assert_eq!(
            compose(&both, &[]).unwrap().ban,
            block_of(&meditative_ids(1, 3), &[]).ban
        );
    }

    /// The non-token Meditative+ ids, in catalog order.
    fn meditative_plus_ids() -> Vec<String> {
        jackioh_cards::CATALOG
            .values()
            .filter(|def| def.set == SetName::MeditativePlus && !def.token)
            .map(|def| def.id.clone())
            .collect()
    }

    #[test]
    fn r1186000_write_holds_meditative_plus_to_half_of_its_own_set() {
        jackioh_cards::register_all();
        let ids = meditative_plus_ids();
        let most = shadow_ban_ceiling(SetName::MeditativePlus, ids.len()).expect("Meditative+ takes bans");
        let mut over = ids[..=most].to_vec();
        over.sort();
        let error = compose_one(block_of(&over, &[]), &[]).unwrap_err();
        assert!(error.to_string().contains("more than its ceiling"), "{error}");
        assert!(error.to_string().contains("R1186000"), "{error}");
        let mut half = ids[..most].to_vec();
        half.sort();
        assert!(compose_one(block_of(&half, &[]), &[]).is_ok());
        // Each set is held to its own half.
        let both = [
            ("a.md".to_string(), block_of(&meditative_ids(1, 51), &[])),
            ("b.md".to_string(), block_of(&half, &[])),
        ];
        assert_eq!(compose(&both, &[]).unwrap().ban.len(), 51 + most);
    }

    #[test]
    fn r1186000_a_meditative_plus_sweep_keeps_the_meditative_bans_and_a_later_watch_row_lifts_a_ban() {
        jackioh_cards::register_all();
        let meditative = block_of(&meditative_ids(11, 13), &["meditative-022"]);
        let plus = meditative_plus_ids()[0].clone();
        let newest = block_of(std::slice::from_ref(&plus), &["meditative-012"]);
        let reports = [("a.md".to_string(), meditative), ("b.md".to_string(), newest)];
        let record = compose(&reports, &["meditative-013"]).unwrap();
        assert_eq!(
            record.ban.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
            ["meditative-011", plus.as_str()]
        );
        assert_eq!(
            record.watch.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
            ["meditative-012", "meditative-022"]
        );
        let error = compose(&reports, &["meditative-014"]).unwrap_err();
        assert!(error.to_string().contains("no report of record bans"), "{error}");
    }

    /// The non-token Stinkyscape ids, in catalog order.
    fn stinkyscape_ids() -> Vec<String> {
        jackioh_cards::CATALOG
            .values()
            .filter(|def| def.set == SetName::Stinkyscape && !def.token)
            .map(|def| def.id.clone())
            .collect()
    }

    #[test]
    fn r1885000_write_admits_stinkyscape_bans_up_to_its_ceiling() {
        jackioh_cards::register_all();
        let ids = stinkyscape_ids();
        let ceiling = shadow_ban_ceiling(SetName::Stinkyscape, ids.len()).expect("Stinkyscape takes bans");
        assert!(ids.len() > ceiling * 4, "{} cards", ids.len());
        let mut over = ids[..=ceiling].to_vec();
        over.sort();
        let error = compose_one(block_of(&over, &[]), &[]).unwrap_err();
        assert!(error.to_string().contains("more than its ceiling"), "{error}");
        assert!(error.to_string().contains("R1885000"), "{error}");
        let mut most = ids[..ceiling].to_vec();
        most.sort();
        assert_eq!(compose_one(block_of(&most, &[]), &[]).unwrap().ban.len(), ceiling);
        // A Stinkyscape sweep keeps the earlier sets' bans, each set to its own ceiling.
        let both = [
            ("a.md".to_string(), block_of(&meditative_ids(1, 51), &[])),
            ("b.md".to_string(), block_of(&most, &[])),
        ];
        assert_eq!(compose(&both, &[]).unwrap().ban.len(), 51 + ceiling);
    }

    // R3114001: the shadow ban takes the sets whose set-table row gives them a share, and holds each to
    // that share of its non-token cards; a refusal names the sets and the ruling.
    #[test]
    fn r3114001_the_ban_sets_are_the_rows_with_a_share_and_each_is_held_to_it() {
        jackioh_cards::register_all();
        assert_eq!(
            ban_sets(),
            [
                SetName::Meditative,
                SetName::MeditativePlus,
                SetName::Stinkyscape,
                SetName::TrainingGrounds,
                SetName::StinkyscapePlus,
                SetName::FelinorsVsHumans,
                // R5680000: held, its row's share set from the day it lands.
                SetName::StinkyscapePlusPlus,
                // R5865100: its row's share set while held; shipped since #8144 (R8144000).
                SetName::Vainglorious,
                // R9663000.
                SetName::VaingloriousPlus
            ]
        );
        assert_eq!(
            ban_sets_named(),
            "Meditative, Meditative+, Stinkyscape, Training Grounds, Stinkyscape+, Felinors vs Humans, Stinkyscape++, Vainglorious and Vainglorious+"
        );
        let ids = stinkyscape_ids();
        let fifth = ids.len() / 5;
        let mut over = ids[..=fifth].to_vec();
        over.sort();
        let error = compose_one(block_of(&over, &[]), &[]).unwrap_err().to_string();
        assert!(error.contains("R3114001"), "{error}");
        assert!(error.contains(&format!("at most {fifth})")), "{error}");
        let error = compose_one(block_of(&["core-002".to_string()], &[]), &[])
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(
                "holds Meditative, Meditative+, Stinkyscape, Training Grounds, Stinkyscape+, Felinors vs Humans, Stinkyscape++, Vainglorious and Vainglorious+ cards only"
            ),
            "{error}"
        );
    }

    #[test]
    fn r2203000_write_admits_training_grounds_bans_up_to_half_the_set() {
        jackioh_cards::register_all();
        let mut ids: Vec<String> = jackioh_cards::CATALOG
            .values()
            .filter(|def| def.set == SetName::TrainingGrounds && !def.token)
            .map(|def| def.id.clone())
            .collect();
        ids.sort();
        let half =
            shadow_ban_ceiling(SetName::TrainingGrounds, ids.len()).expect("Training Grounds takes bans");
        assert!(half > 0, "{} cards", ids.len());
        let error = compose_one(block_of(&ids[..=half], &[]), &[]).unwrap_err();
        assert!(error.to_string().contains("more than its ceiling"), "{error}");
        assert!(error.to_string().contains("R2203000"), "{error}");
        assert_eq!(
            compose_one(block_of(&ids[..half], &[]), &[]).unwrap().ban.len(),
            half
        );
    }

    #[test]
    fn write_refuses_unsorted_rows() {
        jackioh_cards::register_all();
        let unsorted_watch = block_of(&[], &["meditative-022", "core-001"]);
        let twice = block_of(&["meditative-011".to_string(), "meditative-011".to_string()], &[]);
        for (block, unbanned) in [
            (unsorted_watch, vec![]),
            (twice, vec![]),
            (
                block_of(&meditative_ids(11, 12), &[]),
                vec!["meditative-012", "meditative-011"],
            ),
        ] {
            let error = compose_one(block, &unbanned).unwrap_err();
            assert!(error.to_string().contains("not sorted"), "{error}");
        }
    }

    #[test]
    fn a_later_report_wins_a_watch_row_and_a_ban_takes_a_card_off_the_watch() {
        jackioh_cards::register_all();
        let mut older = block_of(&[], &["core-001", "core-002", "meditative-011"]);
        older.watch[0].1 = "at risk: older".to_string();
        let mut newest = block_of(&["meditative-011".to_string()], &["core-002", "meditative-022"]);
        newest.watch[0].1 = "at risk: newer".to_string();
        let record = compose(&[("a.md".to_string(), older), ("b.md".to_string(), newest)], &[]).unwrap();
        assert_eq!(
            record.watch,
            [
                pair("core-001", "at risk: older"),
                pair("core-002", "at risk: newer"),
                pair("meditative-022", "at risk: fixture"),
            ]
        );
        assert_eq!(compose(&[], &[]).unwrap_err().to_string(), "no report of record");
    }

    #[test]
    fn an_empty_table_renders_on_one_line_and_reads_back() {
        jackioh_cards::register_all();
        let mut block = fixture_block();
        block.ban.clear();
        let record = compose_one(block, &[]).unwrap();
        let written = render(&fixture_written(), &record).unwrap();
        assert!(
            written.contains("\npub const SHADOW_BAN: &[(&str, &str)] = &[];\n"),
            "{written}"
        );
        assert_eq!(render(&written, &record).unwrap(), written);
        // A table that had rows grows back from the one line.
        assert_eq!(render(&written, &fixture_record()).unwrap(), fixture_written());
        // An empty table prints as an empty fence, which reads back empty.
        let printed = block_lines(&Block {
            ban: Vec::new(),
            ..fixture_block()
        })
        .join("\n");
        assert!(parse_block(&printed).unwrap().ban.is_empty());
    }

    #[test]
    fn r1675000_the_report_lists_the_cards_it_cleared_and_reads_them_back() {
        jackioh_cards::register_all();
        // meditative-013 is swept and clean at both tiers; meditative-014 is never affordable.
        let more = [
            r#"{"defId":"meditative-013","games":8,"drawnGames":6,"affordableTurns":4,"plays":3,"errors":0,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"easy","flags":[],"unswept":false}"#,
            r#"{"defId":"meditative-013","games":8,"drawnGames":5,"affordableTurns":4,"plays":3,"errors":0,"timeouts":0,"evalDeltaSum":6,"evalDeltaCount":3,"tier":"hard","flags":[],"unswept":false}"#,
            r#"{"defId":"meditative-014","games":8,"drawnGames":3,"affordableTurns":0,"plays":0,"errors":0,"timeouts":0,"evalDeltaSum":0,"evalDeltaCount":0,"tier":"easy","flags":[],"unswept":true}"#,
            r#"{"defId":"meditative-014","games":8,"drawnGames":2,"affordableTurns":0,"plays":0,"errors":0,"timeouts":0,"evalDeltaSum":0,"evalDeltaCount":0,"tier":"hard","flags":[],"unswept":true}"#,
        ];
        let lines: Vec<Value> = FIXTURE_LINES
            .lines()
            .chain(more)
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let printed = report(
            &pass1_lines(&lines).unwrap(),
            &pass2_lines(&lines).unwrap(),
            None,
            FIXTURE_DATE,
        );
        assert!(
            printed.ends_with("\nCleared ids:\n\n```rust\n    \"meditative-013\",\n```\n"),
            "{printed}"
        );
        let block = parse_block(&printed).unwrap();
        assert_eq!(block.cleared, ["meditative-013"]);
        // The unswept card is neither cleared nor listed: no evidence either way (R186).
        assert!(printed.contains("\n- meditative-014 "), "{printed}");
        assert_eq!(
            (block.ban, block.watch),
            (fixture_block().ban, fixture_block().watch)
        );
        let malformed = printed.replace("    \"meditative-013\",", "    meditative-013");
        let error = format!("{:#}", parse_block(&malformed).unwrap_err());
        assert!(error.contains("not a `    \"<id>\",` row"), "{error}");
    }

    #[test]
    fn r1675000_a_report_printed_before_the_list_clears_nothing() {
        jackioh_cards::register_all();
        let printed = fixture_report(FIXTURE_DATE);
        let (before, _) = printed
            .split_once("\nCleared ids:")
            .expect("the report lists its cleared ids");
        let older = format!("{before}\n");
        assert!(!older.contains(CLEARED_LABEL));
        assert_eq!(parse_block(&older).unwrap(), fixture_block());
    }

    #[test]
    fn r1675000_a_later_report_that_cleared_a_card_takes_its_rows_off_both_tables() {
        jackioh_cards::register_all();
        let older = block_of(&meditative_ids(11, 13), &["meditative-022", "meditative-026"]);
        let newer = Block {
            cleared: vec!["meditative-012".into(), "meditative-022".into()],
            ..block_of(&[], &[])
        };
        let ids = |rows: &[(String, String)]| rows.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
        let mut reports = vec![("a.md".to_string(), older), ("b.md".to_string(), newer)];
        let record = compose(&reports, &[]).unwrap();
        assert_eq!(ids(&record.ban), ["meditative-011", "meditative-013"]);
        assert_eq!(ids(&record.watch), ["meditative-026"]);
        // No report bans a cleared card any more, so SHADOW_UNBANNED may not name it.
        let error = compose(&reports, &["meditative-012"]).unwrap_err();
        assert!(error.to_string().contains("no report of record bans"), "{error}");
        reports.push(("c.md".to_string(), block_of(&["meditative-012".to_string()], &[])));
        assert_eq!(ids(&compose(&reports, &[]).unwrap().ban), meditative_ids(11, 13));
    }

    #[test]
    fn r1675000_a_report_that_both_clears_and_lists_a_card_or_lists_them_unsorted_is_refused() {
        jackioh_cards::register_all();
        let banned = Block {
            cleared: vec!["meditative-011".into()],
            ..block_of(&meditative_ids(11, 11), &[])
        };
        let watched = Block {
            cleared: vec!["meditative-022".into()],
            ..block_of(&[], &["meditative-022"])
        };
        for block in [banned, watched] {
            let error = compose_one(block, &[]).unwrap_err();
            assert!(error.to_string().contains("R1675000"), "{error}");
        }
        let unsorted = Block {
            cleared: vec!["meditative-013".into(), "meditative-012".into()],
            ..block_of(&[], &[])
        };
        let error = compose_one(unsorted, &[]).unwrap_err();
        assert!(error.to_string().contains("not sorted"), "{error}");
    }

    #[test]
    fn write_and_check_take_reports_from_the_command_line_or_the_header() {
        use clap::Parser;
        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }
        let parse =
            |words: &[&str]| Cli::try_parse_from(std::iter::once("sweep").chain(words.iter().copied()));
        assert_eq!(parse(&["--write"]).unwrap().args.write, Some(Vec::new()));
        assert_eq!(
            parse(&["--write", "a.md", "b.md"]).unwrap().args.write,
            Some(vec!["a.md".to_string(), "b.md".to_string()])
        );
        assert_eq!(parse(&["--check"]).unwrap().args.check, Some(Vec::new()));
        assert!(parse(&["--write", "--check"]).is_err());
        assert!(parse(&[]).unwrap().args.write.is_none());

        assert_eq!(record_paths(&fixture_written()).unwrap(), [FIXTURE_REPORT]);
        assert!(record_paths("no block here\n").is_err());
        for path in ["../x.md", "/x.md", "./x.md"] {
            let error = record_of("", &[path.to_string()], &[]).unwrap_err();
            assert!(
                error.to_string().contains("path from the repository root"),
                "{error}"
            );
        }
    }

    #[test]
    fn write_summary_line_matches_the_workflow_sed_reader() {
        assert_eq!(
            write_summary_line(12, 34, 5, true),
            "crates/ai/src/shadow_ban.rs: 12 SHADOW_BAN and 34 SHADOW_WATCH entries from 5 report(s) of record"
        );
        assert_eq!(
            write_summary_line(12, 34, 5, false),
            "crates/ai/src/shadow_ban.rs: 12 SHADOW_BAN and 34 SHADOW_WATCH entries from 5 report(s) of record, unchanged"
        );
    }

    /// `.github/workflows/sweep.yml`'s three `sed` readers parse the `Run …` header `report`
    /// prints: the `/^Run /p` step summary keeps the line, the `s/^Run \([0-9-]*\) (UTC).*/\1/p`
    /// date names `training/history/sweep-<date>.md`, and the `s/^Run [0-9-]* (UTC): .*;
    /// \([0-9]* banned, [0-9]* watched, [0-9]* unswept\).*/\1/p` counts fill the pull request
    /// summary. Pin only those fixed fragments (R1678000, read-only): the `passes` middle, the
    /// suspect count and the elapsed suffix stay free to change with sweep tuning.
    #[test]
    fn report_run_line_matches_the_workflow_sed_readers() {
        jackioh_cards::register_all();
        let printed = fixture_report(FIXTURE_DATE);
        let line = printed
            .lines()
            .find(|line| line.starts_with("Run "))
            .unwrap_or_else(|| panic!("no `Run ` header line: {printed}"));
        assert!(line.starts_with(&format!("Run {FIXTURE_DATE} (UTC):")), "{line}");
        // The fixture's true `sweep_verdict` counts: 2 banned, 2 watched, 0 unswept.
        let counts = "2 banned, 2 watched, 0 unswept";
        assert!(line.contains(&format!("; {counts}")), "{line}");
        // Reader 1 (`/^Run /p`) keeps the line; reader 2 takes the date between
        // `Run ` and ` (UTC)`.
        let after_run = line
            .strip_prefix("Run ")
            .unwrap_or_else(|| panic!("header lost its `Run ` prefix: {line}"));
        let (date, _) = after_run
            .split_once(" (UTC)")
            .unwrap_or_else(|| panic!("header lost its ` (UTC)`: {line}"));
        assert_eq!(date, FIXTURE_DATE, "{line}");
        // Reader 3 takes the counts between `; ` and the end of ` unswept`.
        let (_, after_semi) = line
            .split_once("; ")
            .unwrap_or_else(|| panic!("header lost its `; ` before the counts: {line}"));
        let end = after_semi
            .find(" unswept")
            .unwrap_or_else(|| panic!("header lost its ` unswept`: {line}"));
        let captured = &after_semi[..end + " unswept".len()];
        assert_eq!(captured, counts, "{line}");
    }

    #[test]
    fn the_line_diff_names_each_changed_line_once_in_file_order() {
        let old = ["a", "b", "c", "d", "e"];
        let new = ["a", "c", "b", "d", "e"];
        assert_eq!(line_diff(&old, &new), ["-b", "+b"].map(String::from));
        assert!(line_diff(&old, &old).is_empty());
        assert_eq!(line_diff(&[], &["x"]), ["+x"].map(String::from));
        assert_eq!(line_diff(&["x"], &[]), ["-x"].map(String::from));
    }

    #[test]
    fn shadow_ban_rs_is_what_its_reports_of_record_dictate() {
        jackioh_cards::register_all();
        let file = std::fs::read_to_string(repo_root().join(SHADOW_BAN_RS)).unwrap();
        let record = record_of(&file, &[], SHADOW_UNBANNED).unwrap_or_else(|error| panic!("{error:#}"));
        if let Err(error) = check_file(&file, &record) {
            panic!("{error:#}");
        }
        let owned = |rows: &[(&str, &str)]| rows.iter().map(|(id, why)| pair(id, why)).collect::<Vec<_>>();
        assert_eq!(record.ban, owned(SHADOW_BAN));
        assert_eq!(record.watch, owned(SHADOW_WATCH));
    }

    #[test]
    fn r1678000_an_ai_change_is_due_its_bans_and_its_watched_cards_of_the_sets_that_may_hold_bans() {
        jackioh_cards::register_all();
        let ban = [("meditative-069", "timeout: hard: fixture")];
        let watch = [
            ("classic-006", "at risk: hard: fixture"),
            ("meditative-011", "at risk: easy: fixture"),
            ("meditativeplus-008", "at risk: hard: fixture"),
        ];
        // Classic's row is watched but can never be banned (R732000), so it is not due.
        assert_eq!(
            due_ids(true, &ban, &watch, &[], &[], &[], &[]),
            ["meditative-011", "meditative-069", "meditativeplus-008"].map(String::from)
        );
        assert!(due_ids(false, &ban, &watch, &[], &[], &[], &[]).is_empty());
        // The live tables: every ban is due, and every due id is one a sweep may ban.
        let due = due_ids(true, SHADOW_BAN, SHADOW_WATCH, &[], &[], &[], &[]);
        for (id, _) in SHADOW_BAN {
            assert!(due.contains(&id.to_string()), "{id}");
        }
        for id in &due {
            let set = jackioh_cards::CATALOG[id.as_str()].set;
            assert!(ban_takes(set), "{id}: {set:?}");
        }
        assert!(due.windows(2).all(|pair| pair[0] < pair[1]), "{due:?}");
    }

    #[test]
    fn r1678000_a_set_that_ships_is_due_every_one_of_its_non_token_cards() {
        jackioh_cards::register_all();
        let due = due_ids(false, &[], &[], &[SetName::MeditativePlus], &[], &[], &[]);
        let cards: Vec<String> = jackioh_cards::CATALOG
            .values()
            .filter(|def| def.set == SetName::MeditativePlus && !def.token)
            .map(|def| def.id.clone())
            .collect();
        assert_eq!(due.len(), cards.len());
        assert!(!due.is_empty());
        for id in &due {
            let def = &jackioh_cards::CATALOG[id.as_str()];
            assert!(def.set == SetName::MeditativePlus && !def.token, "{id}");
        }
        // With the AI changed too, the two lists join, each id once.
        let both = due_ids(
            true,
            &[("meditativeplus-008", "timeout: hard: fixture")],
            &[],
            &[SetName::MeditativePlus],
            &[],
            &[],
            &[],
        );
        assert_eq!(both, due);
    }

    /// A report with `body` under its suspects heading.
    fn suspect_report(body: &str) -> String {
        format!(
            "## AI shadow-ban sweep\n\n### At risk (0)\n\n- suspect: core-099 not a suspect section line\n\n\
             ### Suspects (an error or timeout in a pass-2 game that also dealt this at-risk card as filler)\n\n\
             {body}\n### Unswept (never affordable)\n\n- suspect: core-098 after the section\n"
        )
    }

    #[test]
    fn r6852000_parse_suspects_lists_suspect_ids_and_empty_without_them() {
        let line = |id_and_name: &str| {
            format!(
                "- suspect: {id_and_name}: 1 error(s), 0 timeout(s) in sweep2:hard:core-011:19 (forced core-011 X); banned only if its own games repeat it\n"
            )
        };
        let body = format!(
            "{}{}{}",
            line("core-022 Carnivorous Cube"),
            line("felinorsvshumans-128 Plagiarized: Moore's Law"),
            line("stinkyscape-010 Otherworldly Endurance")
        );
        assert_eq!(
            parse_suspects(&suspect_report(&body)),
            ["core-022", "felinorsvshumans-128", "stinkyscape-010"].map(String::from)
        );
        assert!(parse_suspects(&suspect_report("None.\n")).is_empty());
        assert!(parse_suspects("## AI shadow-ban sweep\n\n- suspect: core-022 Cube: stray\n").is_empty());
        let live = std::fs::read_to_string(repo_root().join("training/history/sweep-2026-12-08.md")).unwrap();
        let ids = parse_suspects(&live);
        assert_eq!(ids.len(), 13, "{ids:?}");
        assert_eq!(ids[0], "core-022");
        assert!(
            ids.iter().all(|id| !id.is_empty() && !id.contains(':')),
            "{ids:?}"
        );
    }

    #[test]
    fn r6852000_due_includes_suspects_when_a_sweep_is_due_and_never_starts_one() {
        jackioh_cards::register_all();
        let suspects = [
            "stinkyscape-010",
            "core-022",
            "classic-001",
            "stinkyscape-010",
            "no-such-card",
        ]
        .map(String::from);
        let plain = due_ids(true, &[], &[], &[], &[], &[], &[]);
        // Unknown ids and cards of a set the ban never holds are left out.
        let moved = due_ids(true, &[], &[], &[], &suspects, &[], &[]);
        assert_eq!(moved, ["stinkyscape-010"].map(String::from));
        assert!(plain.is_empty());
        let set = due_ids(false, &[], &[], &[SetName::Stinkyscape], &[], &[], &[]);
        let shipped = due_ids(false, &[], &[], &[SetName::Stinkyscape], &suspects, &[], &[]);
        assert_eq!(shipped, set, "stinkyscape-010 is already in the set's list");
        assert!(set.contains(&"stinkyscape-010".to_string()));
        let other = due_ids(false, &[], &[], &[SetName::Meditative], &suspects, &[], &[]);
        assert!(other.contains(&"stinkyscape-010".to_string()));
        assert!(!other.contains(&"core-022".to_string()));
        assert!(other.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(due_ids(false, &[], &[], &[], &suspects, &[], &[]).is_empty());
        let sets = "pub const SHIPPED_SETS: [SetName; 1] = [SetName::Core];\n";
        let shipped_sets = [SetName::Core];
        let json = |n: i64| format!("{{\"generation\": {n}}}");
        let same = due_since(
            "abc",
            Some((Some(&json(13)), sets)),
            Some(13),
            &shipped_sets,
            &suspects,
            &[],
            &[],
        )
        .unwrap();
        assert!(same.ids.is_empty(), "{same:?}");
        let moved = due_since(
            "abc",
            Some((Some(&json(12)), sets)),
            Some(13),
            &shipped_sets,
            &suspects,
            &[],
            &[],
        )
        .unwrap();
        let without = due_since(
            "abc",
            Some((Some(&json(12)), sets)),
            Some(13),
            &shipped_sets,
            &[],
            &[],
            &[],
        )
        .unwrap();
        assert!(moved.ids.contains(&"stinkyscape-010".to_string()), "{moved:?}");
        assert!(!moved.ids.contains(&"core-022".to_string()), "{moved:?}");
        assert!(moved.ids.len() >= without.ids.len());
        for id in &without.ids {
            assert!(moved.ids.contains(id), "{id}");
        }
    }

    /// A report with `body` under its unswept heading, and a suspect line after it (the trap: triage,
    /// not an unswept card).
    fn unswept_report(body: &str) -> String {
        format!(
            "## AI shadow-ban sweep\n\n### At risk (0)\n\nNone.\n\n\
             ### Unswept (never affordable at any tier: no evidence either way)\n\n\
             {body}- suspect: core-022 after the section\n"
        )
    }

    #[test]
    fn r6963000_parse_unswept_lists_ids_and_empty_without_them() {
        let body = "- stinkyscapeplusplus-041 Coercive Compute Build Out\n- core-021 Hinder\n";
        assert_eq!(
            parse_unswept(&unswept_report(body)),
            ["stinkyscapeplusplus-041", "core-021"].map(String::from)
        );
        assert!(parse_unswept(&unswept_report("None.\n")).is_empty());
        assert!(parse_unswept("## AI shadow-ban sweep\n\n- core-021 Hinder: stray\n").is_empty());
        let live = std::fs::read_to_string(repo_root().join("training/history/sweep-2026-12-08.md")).unwrap();
        assert_eq!(
            parse_unswept(&live),
            ["stinkyscapeplusplus-041"].map(String::from)
        );
        let rerun =
            std::fs::read_to_string(repo_root().join("training/history/sweep-2026-12-08-2.md")).unwrap();
        assert!(parse_unswept(&rerun).is_empty(), "{:?}", parse_unswept(&rerun));
    }

    #[test]
    fn r6963000_due_includes_verdictless_when_a_sweep_is_due_and_never_starts_one() {
        jackioh_cards::register_all();
        let file = std::fs::read_to_string(repo_root().join(SHADOW_BAN_RS)).unwrap();
        let unjudged = unjudged_activations(&file).unwrap();
        for id in &unjudged {
            let reason = ACTIVATION_LINE_WAIVED
                .iter()
                .find(|(waived, _)| *waived == id)
                .map(|(_, reason)| *reason)
                .unwrap_or_default();
            assert!(reason.starts_with("unjudged"), "{id}: {reason}");
        }
        assert!(unjudged.contains(&"classic-064".to_string()), "{unjudged:?}");
        let unswept = record_unswept(&file).unwrap();
        // The 2026-12-08 report left S++ #41 unswept and the 2026-12-19 one judged it (R8388000), so the
        // latest row wins (R1186000) and it rides no sweep again for having once been unswept.
        let earlier =
            std::fs::read_to_string(repo_root().join("training/history/sweep-2026-12-08.md")).unwrap();
        assert!(
            parse_unswept(&earlier).contains(&"stinkyscapeplusplus-041".to_string()),
            "{:?}",
            parse_unswept(&earlier)
        );
        assert!(
            !unswept.contains(&"stinkyscapeplusplus-041".to_string()),
            "{unswept:?}"
        );
        // Unknown ids and Classic ones (R732000) are left out; each id once, sorted.
        let retry = [
            "stinkyscapeplusplus-041",
            "classic-064",
            "stinkyscapeplusplus-041",
            "no-such-card",
        ]
        .map(String::from);
        let moved = due_ids(true, &[], &[], &[], &[], &retry, &unjudged);
        assert!(
            moved.contains(&"stinkyscapeplusplus-041".to_string()),
            "{moved:?}"
        );
        assert!(!moved.contains(&"classic-064".to_string()), "{moved:?}");
        assert!(!moved.contains(&"no-such-card".to_string()), "{moved:?}");
        assert_eq!(
            moved.iter().filter(|id| *id == "stinkyscapeplusplus-041").count(),
            1,
            "{moved:?}"
        );
        assert!(moved.windows(2).all(|pair| pair[0] < pair[1]), "{moved:?}");
        let live = due_ids(true, &[], &[], &[], &[], &unswept, &unjudged);
        for id in &live {
            let def = jackioh_cards::CATALOG.get(id.as_str()).unwrap();
            assert!(ban_takes(def.set), "{id} is outside the ban's sets");
        }
        let shipped = due_ids(false, &[], &[], &[SetName::Meditative], &[], &retry, &unjudged);
        assert!(
            shipped.contains(&"stinkyscapeplusplus-041".to_string()),
            "{shipped:?}"
        );
        assert!(due_ids(false, &[], &[], &[], &[], &retry, &unjudged).is_empty());
        // Through `due_since`: a moved generation sweeps them, the same one sweeps nothing.
        let sets = "pub const SHIPPED_SETS: [SetName; 1] = [SetName::Core];\n";
        let shipped_sets = [SetName::Core];
        let json = |n: i64| format!("{{\"generation\": {n}}}");
        let due = due_since(
            "abc",
            Some((Some(&json(12)), sets)),
            Some(13),
            &shipped_sets,
            &[],
            &retry,
            &unjudged,
        )
        .unwrap();
        assert!(
            due.ids.contains(&"stinkyscapeplusplus-041".to_string()),
            "{due:?}"
        );
        let same = due_since(
            "abc",
            Some((Some(&json(13)), sets)),
            Some(13),
            &shipped_sets,
            &[],
            &retry,
            &unjudged,
        )
        .unwrap();
        assert!(same.ids.is_empty(), "{same:?}");
    }

    #[test]
    fn r6963000_a_non_ban_set_verdictless_card_is_never_due() {
        jackioh_cards::register_all();
        let ids = ["classic-064", "core-021", "meditative-001"].map(String::from);
        for (ai_changed, new_sets) in [(true, vec![]), (false, vec![SetName::Meditative])] {
            let due = due_ids(ai_changed, &[], &[], &new_sets, &[], &ids, &ids);
            assert!(due.contains(&"meditative-001".to_string()), "{due:?}");
            assert!(!due.contains(&"classic-064".to_string()), "{due:?}");
            assert!(!due.contains(&"core-021".to_string()), "{due:?}");
        }
    }

    fn judged_block(ban: &[&str], watch: &[&str], cleared: &[&str]) -> Block {
        let row = |id: &&str| ((*id).to_string(), "reason".to_string());
        Block {
            header: String::new(),
            ban: ban.iter().map(row).collect(),
            watch: watch.iter().map(row).collect(),
            cleared: cleared.iter().map(|id| (*id).to_string()).collect(),
        }
    }

    #[test]
    fn r6963000_an_unjudged_waiver_resolves_once_a_later_report_judges_the_card() {
        let waived = [
            (
                "a-1",
                "unjudged: its Activate came after its last sweep (sweep-2026-10-07.md), so",
            ),
            (
                "a-2",
                "unjudged: its Activate came after its last sweep (sweep-2026-10-07.md), so",
            ),
            (
                "a-3",
                "unjudged: its Activate came after its last sweep (sweep-2026-10-07.md), so",
            ),
            (
                "a-4",
                "unjudged: its Activate came after its last sweep (sweep-2026-10-07.md), so",
            ),
            (
                "a-5",
                "unjudged: its Activate came after its last sweep (sweep-2026-10-12.md), so",
            ),
            (
                "a-6",
                "Hard plays it: a sweep of record saw it (sweep-2026-10-07.md)",
            ),
        ];
        let reports = |later: Block| {
            vec![
                (
                    "training/history/sweep-2026-10-07.md".to_string(),
                    judged_block(&["a-1"], &[], &["a-5"]),
                ),
                ("training/history/sweep-2026-10-12.md".to_string(), later),
            ]
        };
        let kept = |later: Block| unjudged_after(&waived, &reports(later)).unwrap();
        assert_eq!(
            kept(judged_block(&[], &[], &[])),
            ["a-1", "a-2", "a-3", "a-4", "a-5"]
        );
        assert_eq!(
            kept(judged_block(&["a-1"], &[], &[])),
            ["a-2", "a-3", "a-4", "a-5"]
        );
        assert_eq!(
            kept(judged_block(&[], &["a-2"], &[])),
            ["a-1", "a-3", "a-4", "a-5"]
        );
        assert_eq!(
            kept(judged_block(&[], &[], &["a-3"])),
            ["a-1", "a-2", "a-4", "a-5"]
        );
        assert_eq!(
            kept(judged_block(&[], &[], &["a-5"])),
            ["a-1", "a-2", "a-3", "a-4", "a-5"]
        );
        let gone = [("a-1", "unjudged: after its last sweep (sweep-2026-01-01.md)")];
        let error = unjudged_after(&gone, &reports(judged_block(&[], &[], &[]))).unwrap_err();
        assert!(format!("{error:#}").contains("no report of record"), "{error:#}");
        let none = [("a-1", "unjudged: after its last sweep")];
        let error = unjudged_after(&none, &reports(judged_block(&[], &[], &[]))).unwrap_err();
        assert!(format!("{error:#}").contains("names no"), "{error:#}");
    }

    #[test]
    fn r6963000_every_live_unjudged_waiver_names_a_report_of_record() {
        let file = std::fs::read_to_string(repo_root().join(SHADOW_BAN_RS)).unwrap();
        let blocks = record_blocks(&file).unwrap();
        assert!(!blocks.is_empty());
        let due = unjudged_after(ACTIVATION_LINE_WAIVED, &blocks).unwrap();
        let all: Vec<&str> = ACTIVATION_LINE_WAIVED
            .iter()
            .filter(|(_, reason)| reason.starts_with("unjudged"))
            .map(|(id, _)| *id)
            .collect();
        assert!(!all.is_empty());
        for id in &due {
            assert!(all.contains(&id.as_str()), "{id}");
            let reason = ACTIVATION_LINE_WAIVED.iter().find(|(w, _)| w == id).unwrap().1;
            let named = reason_report(reason).unwrap();
            let at = blocks.iter().position(|(path, _)| path.ends_with(named)).unwrap();
            assert!(
                blocks[at + 1..].iter().all(|(_, block)| !judges(block, id)),
                "{id} was judged after {named}"
            );
        }
    }

    #[test]
    fn r1678000_the_base_says_whether_the_ai_moved_and_which_sets_ship_now_that_did_not() {
        jackioh_cards::register_all();
        let sets = |names: &str| format!("pub const SHIPPED_SETS: [SetName; 2] = [\n{names}];\n");
        let base_sets = sets("    SetName::Core,\n    SetName::Meditative,\n");
        let shipped = [SetName::Core, SetName::Meditative, SetName::MeditativePlus];
        let generation = |n: i64| format!("{{\"generation\": {n}, \"lane\": \"learn\"}}");

        // The AI moved and a set shipped: both lists.
        let moved = due_since(
            "abc",
            Some((Some(&generation(12)), &base_sets)),
            Some(13),
            &shipped,
            &[],
            &[],
            &[],
        )
        .unwrap();
        assert_eq!((moved.base_generation, moved.generation), (Some(12), Some(13)));
        assert_eq!(moved.new_sets, ["Meditative+"]);
        assert_eq!(
            moved.ids,
            due_ids(
                true,
                SHADOW_BAN,
                SHADOW_WATCH,
                &[SetName::MeditativePlus],
                &[],
                &[],
                &[]
            )
        );

        // The same generation and sets: nothing is due (the sweep's own pull request changes `shadowBan`,
        // never `generation`).
        let same = due_since(
            "abc",
            Some((
                Some(&generation(13)),
                &sets("SetName::Core, SetName::Meditative, SetName::MeditativePlus"),
            )),
            Some(13),
            &shipped,
            &[],
            &[],
            &[],
        )
        .unwrap();
        assert!(same.ids.is_empty() && same.new_sets.is_empty(), "{same:?}");

        // A base without generation.json counts as a change; no base at all is the AI as it is.
        let unread = due_since(
            "abc",
            Some((None, &base_sets)),
            Some(13),
            &[SetName::Core],
            &[],
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(
            unread.ids,
            due_ids(true, SHADOW_BAN, SHADOW_WATCH, &[], &[], &[], &[])
        );
        let none = due_since("", None, Some(13), &shipped, &[], &[], &[]).unwrap();
        assert_eq!((none.base_generation, none.new_sets.len()), (None, 0));
        assert_eq!(
            none.ids,
            due_ids(true, SHADOW_BAN, SHADOW_WATCH, &[], &[], &[], &[])
        );

        assert!(due_since("abc", Some((None, "no list")), Some(13), &shipped, &[], &[], &[]).is_err());
        let line = serde_json::to_string(&moved).unwrap();
        assert!(line.starts_with("{\"base\":\"abc\",\"baseGeneration\":12,\"generation\":13,\"newSets\":[\"Meditative+\"],\"ids\":["), "{line}");
    }

    #[test]
    fn r1678000_due_takes_a_base_or_none() {
        use clap::Parser;
        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }
        let parse =
            |words: &[&str]| Cli::try_parse_from(std::iter::once("sweep").chain(words.iter().copied()));
        assert_eq!(parse(&["--due"]).unwrap().args.due, Some(String::new()));
        assert_eq!(
            parse(&["--due", "abc123"]).unwrap().args.due,
            Some("abc123".to_string())
        );
        assert!(parse(&[]).unwrap().args.due.is_none());
    }

    /// A pass-1 line of `id` with the flags its numbers raise.
    fn flagged_line(
        id: &str,
        tier: &str,
        playable: i32,
        plays: i32,
        errors: i32,
        timeouts: i32,
    ) -> SweepResult {
        let stats: SweepStats = serde_json::from_value(serde_json::json!({
            "defId": id, "games": 8, "drawnGames": 6, "affordableTurns": playable, "playableTurns": playable,
            "plays": plays, "errors": errors, "timeouts": timeouts, "evalDeltaSum": 0, "evalDeltaCount": 0
        }))
        .unwrap();
        SweepResult {
            flags: sweep_flags(&stats),
            stats,
            tier: AI_SWEEP
                .tiers
                .iter()
                .copied()
                .find(|t| t.as_str() == tier)
                .unwrap(),
            unswept: false,
            first_failure: None,
            first_slow: None,
        }
    }

    /// An error, a timeout, a card half-flagged only, one whose name holds a comma and a clean one.
    fn replay_fixture() -> Vec<SweepResult> {
        vec![
            flagged_line("core-011", "hard", 5, 3, 1, 0),
            flagged_line("core-012", "easy", 5, 3, 0, 2),
            flagged_line("core-013", "easy", 5, 1, 0, 0),
            flagged_line("felinorsvshumans-107", "easy", 5, 0, 0, 0),
            flagged_line("core-014", "easy", 5, 3, 0, 0),
        ]
    }

    #[test]
    fn the_report_reads_back_to_the_at_risk_and_keep_out_lists() {
        jackioh_cards::register_all();
        assert_eq!(
            name_of("felinorsvshumans-107"),
            "KY, Himself",
            "the comma-named card"
        );
        let first = replay_fixture();
        assert!(
            jackioh_ai::half_flags(&first[2].stats).contains(&SweepFlag::NeverPlayed)
                && first[2].flags.is_empty(),
            "core-013 is half-flagged only"
        );
        let printed = report(&first, &[], None, FIXTURE_DATE);
        let read = read_report(&printed).unwrap();
        let at_risk = at_risk_ids(&first, SHADOW_BAN, SHADOW_WATCH);
        assert_eq!(read.at_risk, at_risk);
        assert!(read.at_risk.contains(&"felinorsvshumans-107".to_string()));
        assert!(read.at_risk.contains(&"core-013".to_string()), "half-flagged");
        assert!(!read.at_risk.contains(&"core-014".to_string()), "clean");
        assert_eq!(
            keep_out_of(SHADOW_BAN, &read.pass1_bugs),
            pass2_keep_out(&first, SHADOW_BAN)
        );
        assert_eq!(read.pass1_bugs, ["core-011", "core-012"]);
        assert!(
            keep_out_of(&[("core-015", "timeout: easy: 1 decision(s)")], &[])
                .contains(&"core-015".to_string()),
            "a SHADOW_BAN row with a timeout reason keeps out"
        );
        assert_eq!(read.tree, None, "report() prints no tree line");

        let empty = "# AI shadow-ban sweep\n\n## Pass 1 flags (x)\n\nNo card was flagged at any tier.\n\n## At risk (0): y\n\nNone.\n\n## Pass 2: z\n";
        assert_eq!(read_report(empty).unwrap(), ReportInputs::default());
        assert!(read_report("# not a sweep\n").is_err());
        assert!(
            read_report(&empty.replace("At risk (0)", "At risk (2)")).is_err(),
            "a heading's count must match its list"
        );
    }

    #[test]
    fn a_names_comma_does_not_split_the_at_risk_list() {
        let line = "core-001 Big D-fender, felinorsvshumans-107 KY, Himself, core-099 Craft a Card, core-100 Plagiarized: A";
        assert_eq!(
            at_risk_entries(line),
            ["core-001", "felinorsvshumans-107", "core-099", "core-100"]
        );
        assert_eq!(
            table_cells("| a-001 | Pipe \\| Name | easy | base | error, timeout | 1/2 |"),
            ["a-001", "Pipe | Name", "easy", "base", "error, timeout", "1/2"]
        );
    }

    #[test]
    fn the_committed_2026_12_15_report_parses() {
        let path = repo_root().join("training/history/sweep-2026-12-15.md");
        let read = read_report(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(read.at_risk.len(), 390);
        assert!(read.at_risk.contains(&"felinorsvshumans-107".to_string()));
        assert_eq!(read.tree.as_deref(), Some("6de93df"));
        assert!(read.named.contains(&"sweep2:easy:stinkyscape-022:2".to_string()));
        assert!(
            read.named
                .contains(&"sweep:hard:felinorsvshumans-173:radiant:6".to_string())
        );
        assert!(
            read.named.contains(&"sweep2:easy:classicplus-022:16".to_string()),
            "a suspect's game"
        );
        assert!(read.pass1_bugs.contains(&"stinkyscape-150".to_string()));
        assert!(
            !read.pass1_bugs.contains(&"classic-037".to_string()),
            "neverPlayed only"
        );
    }

    #[test]
    fn a_pass_2_replay_plays_the_line_pass_2_plays() {
        jackioh_cards::register_all();
        let _preview = preview_every_set();
        let first = vec![flagged_line("core-020", "easy", 5, 3, 1, 0)];
        let printed = report(&first, &[], None, FIXTURE_DATE);
        let inputs = read_report(&printed).unwrap();
        let seed = parse_replay_seed("sweep2:easy:core-011:2").unwrap();
        let now = || 0.0;
        let retime = |_: &SlowDecision<'_>| true;
        let clocks = Clocks {
            now: &now,
            retime: &retime,
        };
        let replayed = replay_game(&seed, &inputs, SHADOW_BAN, &clocks);
        // The same game as pass 2 plays it from the results the report was written from.
        let at_risk = at_risk_ids(&first, SHADOW_BAN, SHADOW_WATCH);
        let keep_out = pass2_keep_out(&first, SHADOW_BAN);
        assert!(keep_out.contains(&"core-020".to_string()));
        let direct = sweep_at_risk(
            "core-011",
            &at_risk,
            &keep_out,
            &SweepOptions {
                seeds: Some(1),
                first: Some(2),
                tier: Some(Difficulty::Easy),
                face: Some(SweepFace::Base),
                ..SweepOptions::default()
            },
        );
        assert_eq!(direct.games, 1);
        assert_eq!(
            serde_json::to_string(&replayed).unwrap(),
            serde_json::to_string(&direct).unwrap()
        );
        assert!(matches!(replayed, Replayed::Second(_)));
    }

    #[test]
    fn a_pass_1_replay_plays_the_line_pass_1_plays() {
        jackioh_cards::register_all();
        let _preview = preview_every_set();
        let seed = parse_replay_seed("sweep:hard:core-011:radiant:3").unwrap();
        let now = || 0.0;
        let retime = |_: &SlowDecision<'_>| true;
        let clocks = Clocks {
            now: &now,
            retime: &retime,
        };
        let replayed = replay_game(&seed, &ReportInputs::default(), SHADOW_BAN, &clocks);
        let direct = sweep_card(
            "core-011",
            &SweepOptions {
                seeds: Some(1),
                first: Some(3),
                tier: Some(Difficulty::Hard),
                face: Some(SweepFace::Radiant),
                ..SweepOptions::default()
            },
        );
        assert_eq!(direct.stats.games, 1);
        assert_eq!(
            serde_json::to_string(&replayed).unwrap(),
            serde_json::to_string(&direct).unwrap()
        );
    }

    #[test]
    fn a_seed_that_is_malformed_or_unnamed_fails_naming_it() {
        let inputs = ReportInputs {
            named: [
                "sweep2:easy:core-011:16",
                "sweep:hard:core-011:radiant:2",
                "sweep:easy:zzz-001:1",
            ]
            .map(str::to_string)
            .to_vec(),
            ..ReportInputs::default()
        };
        let pool = vec!["core-011".to_string()];
        let ok = resolve_replay_seed("sweep:hard:core-011:radiant:2", &inputs, &pool).unwrap();
        assert_eq!(
            (ok.pass, ok.tier, ok.id.as_str(), ok.face, ok.n),
            (
                ReplayPass::One,
                Difficulty::Hard,
                "core-011",
                SweepFace::Radiant,
                2
            )
        );
        let two = resolve_replay_seed("sweep2:easy:core-011:16", &inputs, &pool).unwrap();
        assert_eq!(
            (two.pass, two.face, two.n),
            (ReplayPass::Two, SweepFace::Base, 16)
        );
        for bad in [
            "",
            "nonsense",
            "sweep3:easy:core-011:1",
            "sweep:medium:core-011:1",
            "sweep:easy:core-011",
            "sweep:easy:core-011:0",
            "sweep:easy:core-011:-1",
            "sweep:easy:core-011:one",
            "sweep:easy:core-011:radiant",
            "sweep:easy:radiant:core-011:1",
            "sweep:easy:core-011:radiant:radiant:1",
            "sweep:easy:core-011:Radiant:1",
            "sweep:easy:Core-011:1",
            "sweep:easy:core:1",
            "sweep:easy:core-011:1:",
            // Well formed, but the report does not name it (a prefix of a named game is not it).
            "sweep2:easy:core-011:1",
            "sweep2:easy:core-011:160",
            "sweep:easy:core-011:2",
            "sweep2:hard:core-011:16",
            // Named, but no card of the pool.
            "sweep:easy:zzz-001:1",
        ] {
            let error = resolve_replay_seed(bad, &inputs, &pool).unwrap_err().to_string();
            assert!(error.contains(&format!("'{bad}'")), "{bad:?}: {error}");
        }
    }

    #[test]
    fn a_replay_on_another_tree_warns_naming_both_commits() {
        let head = "1234567890abcdef1234567890abcdef12345678";
        let other = tree_notice(Some("6de93df"), Some(head)).unwrap();
        assert!(other.contains("6de93df") && other.contains("1234567"), "{other}");
        assert!(other.starts_with("warning"), "{other}");
        assert_eq!(tree_notice(Some("1234567"), Some(head)), None);
        assert!(tree_notice(None, Some(head)).unwrap().contains("no `Tree:` line"));
        assert!(
            tree_notice(Some("6de93df"), None)
                .unwrap()
                .contains("could not be read")
        );
    }
}
