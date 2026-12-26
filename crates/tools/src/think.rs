//! `cargo jackioh think [--file F] [--at K] [--seat p1|p2] [--budget gate|full] [--json]` (#834): one
//! saved game position through the AI's eyes. It reads a `ReplayInput` (what e2e spec 13's
//! `PracticeDebug` dumps) from `--file` or stdin, folds `log[..K]` (default the whole log, rejects
//! included), and prints what `seat` (default `seat_to_act`) sees: the board and its own hand as `redact`
//! leaves them, the legal-action count, the `evaluate` score and `decide`'s answer. Nothing the seat
//! cannot see is printed, the match seed included (R185), so the output can go into an issue.
//!
//! The decision is the AI's at the gates' budget, from the stream a gate match starts the seat's AI on
//! (`{seed}:ctl:{seat}` at cursor 0), so a position gives the same answer on every run (one inside a
//! game may differ in its determinizations). There is no `--tier`: a tier is the handicaps the input
//! carries (R180), and the budget is the same at every tier (§9.9).
//!
//! With `--duos` the input is a co-op game (`DuosReplayInput`: `{options, log}`) and the report covers
//! the AI team's seats to act (team B, SPEC §13.7): each seat's redacted duel, legal-action count,
//! `duos_pool_loss`, offered passes, `evaluate` and `duos_decision`'s answer at `DUOS_GATE_BUDGET` from
//! the gate's ctl stream, in the same layout per seat.

use std::io::Read as _;
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use jackioh_ai::{
    AI_BUDGET, AI_EVAL, AI_GATE_BUDGET, AiOptions, DUOS_GATE_BUDGET, Decision, DecisionReason, NextSwing,
    SearchStats, decide, duos_decision, duos_passes, duos_pool_loss, evaluate, redact,
};
use jackioh_engine::replay::{ReplayInput, fold, hash_state};
use jackioh_engine::state::find_instance;
use jackioh_engine::{
    ActionBody, DuosActionBody, DuosReplayInput, DuosResult, DuosSeat, GameResult, GameState, PLAYER_IDS,
    PlayerId, Rng, Team, duos_fold, duos_legal_actions, duos_seats_to_act, legal_actions, seat_to_act,
    with_shipped,
};

use crate::board::{EVAL_DECIMALS, board, describe, hand_names, name_of};
use crate::sweep::to_fixed;

/// `cargo jackioh think …`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// The position's file (`{seed, decks, log, …}`); default stdin.
    #[arg(long, value_name = "FILE")]
    pub file: Option<PathBuf>,
    /// Fold this many log entries; default the whole log.
    #[arg(long, value_name = "K")]
    pub at: Option<usize>,
    /// The seat whose eyes to use, p1 or p2 (with `--duos` one of a1|a2|b1|b2); default the seat the
    /// game waits on (with `--duos` the AI team's seats to act).
    #[arg(long, value_name = "SEAT", value_parser = ["p1", "p2", "a1", "a2", "b1", "b2"])]
    pub seat: Option<String>,
    /// `full` decides at AI_BUDGET, `gate` (the default) at AI_GATE_BUDGET. With `--duos` only `gate`:
    /// a Duos seat always decides at DUOS_GATE_BUDGET (R6467000).
    #[arg(long, value_parser = ["gate", "full"], default_value = "gate")]
    pub budget: String,
    /// Read a co-op game (`DuosReplayInput`: `{options, log}`) and print what each AI-team seat to act
    /// saw and answered, in the 1v1 layout per seat.
    #[arg(long)]
    pub duos: bool,
    /// Print one JSON object instead of text.
    #[arg(long)]
    pub json: bool,
}

/// One position and the AI's answer, from `seat`'s view; `reason`, `action`, `line` and `stats` are
/// `Decision`'s, absent when the seat owes no action.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Inspection {
    at: usize,
    log_len: usize,
    turn: i32,
    active: PlayerId,
    hash: String,
    result: Option<GameResult>,
    seat: PlayerId,
    seat_to_act: Option<PlayerId>,
    legal_count: usize,
    /// `evaluate` of the seat's redacted state, the opponent to swing next.
    eval: f64,
    board: [String; 2],
    hand: Vec<String>,
    reason: Option<DecisionReason>,
    action: Option<ActionBody>,
    action_described: Option<String>,
    line: Vec<ActionBody>,
    line_described: Vec<String>,
    stats: Option<SearchStats>,
    /// R3498000: `Decision::fell_short`: finalists left unscored on a sampled world.
    fell_short: bool,
    fold_errors: Vec<String>,
}

fn in_words(state: &GameState, seat: PlayerId, action: &ActionBody) -> String {
    describe(state, seat, action).trim_end().to_string()
}

fn decision_rng(seed: &str, seat: PlayerId) -> Rng {
    Rng::new(&format!("{seed}:ctl:{seat}"), 0)
}

fn fold_at(input: &ReplayInput, at: usize) -> Result<(GameState, Vec<String>)> {
    if at > input.log.len() {
        bail!(
            "--at {at} is past the end of the log ({} entries)",
            input.log.len()
        );
    }
    let mut cut = input.clone();
    cut.log.truncate(at);
    let folded = fold(&cut);
    let nonces = folded.errors.into_iter().map(|error| error.nonce).collect();
    Ok((folded.state, nonces))
}

fn inspect(
    input: &ReplayInput,
    at: Option<usize>,
    seat: Option<PlayerId>,
    full_budget: bool,
) -> Result<Inspection> {
    let at = at.unwrap_or(input.log.len());
    let (state, fold_errors) = fold_at(input, at)?;
    let seat = seat.or_else(|| seat_to_act(&state)).unwrap_or(state.active);
    let budget = if full_budget { AI_BUDGET } else { AI_GATE_BUDGET };
    let view = redact(&state, seat);
    let eval = evaluate(&view, seat, NextSwing::Enemy, &AI_EVAL);
    let mut options = AiOptions {
        rng: decision_rng(&input.seed, seat),
        budget,
        should_stop: None,
        wrap_up: None,
    };
    let decision = decide(&state, seat, &mut options);
    let fell_short = decision.as_ref().is_some_and(Decision::fell_short);
    let (reason, action, line, stats) = match decision {
        Some(decision) => (
            Some(decision.reason),
            Some(decision.action),
            decision.line,
            Some(decision.stats),
        ),
        None => (None, None, Vec::new(), None),
    };
    Ok(Inspection {
        at,
        log_len: input.log.len(),
        turn: state.turn,
        active: state.active,
        hash: hash_state(&state),
        result: state.result,
        seat,
        seat_to_act: if state.result.is_some() {
            None
        } else {
            seat_to_act(&state)
        },
        legal_count: legal_actions(&state, seat).len(),
        eval,
        board: PLAYER_IDS.map(|p| board(&view, p)),
        hand: hand_names(&view, seat),
        reason,
        action_described: action.as_ref().map(|action| in_words(&view, seat, action)),
        action,
        line_described: line.iter().map(|action| in_words(&view, seat, action)).collect(),
        line,
        stats,
        fell_short,
        fold_errors,
    })
}

/// R767000: `inspect` of a game's JSON under its `catalogVersion`'s catalog; an uncarried one is refused.
fn inspect_game(
    game: Value,
    at: Option<usize>,
    seat: Option<PlayerId>,
    full_budget: bool,
) -> Result<Inspection> {
    let shipped = crate::replay::pinned_catalog(&game, jackioh_cards::versions::scheme_of(&game))?;
    let input: ReplayInput =
        serde_json::from_value(game).context("the input is not {seed, decks, log, …}")?;
    with_shipped(shipped, || inspect(&input, at, seat, full_budget))
}

fn render(found: &Inspection) -> String {
    let mut out = format!(
        "at {}/{} turn {} active {} seat {} hash {}\n",
        found.at, found.log_len, found.turn, found.active, found.seat, found.hash
    );
    for side in &found.board {
        out.push_str(&format!("   {side}\n"));
    }
    out.push_str(&format!("   hand({}): {}\n", found.seat, found.hand.join(", ")));
    if let Some(result) = &found.result {
        out.push_str(&format!(
            "result {}\n",
            serde_json::to_string(result).unwrap_or_default()
        ));
    }
    let to_act = found
        .seat_to_act
        .map_or_else(|| "none".to_string(), |p| p.to_string());
    out.push_str(&format!(
        "seatToAct {to_act} legal {} eval {}\n",
        found.legal_count,
        to_fixed(found.eval, EVAL_DECIMALS)
    ));
    match (&found.reason, &found.action_described, &found.stats) {
        (Some(reason), Some(action), Some(stats)) => {
            out.push_str(&format!("decision {}: {action}\n", reason_text(*reason)));
            out.push_str(&format!("   line: {}\n", found.line_described.join(" | ")));
            out.push_str(&format!(
                "   stats nodes {} determinizations {} lines {} simErrors {} simPanics {} stoppedBy {} \
                 replied {} worldsScored {} replaysCut {} score {}\n",
                stats.nodes,
                stats.determinizations,
                stats.lines,
                stats.sim_errors,
                stats.sim_panics,
                stats.stopped_by.as_str(),
                stats.replied,
                stats.worlds_scored,
                stats.replays_cut,
                to_fixed(stats.score, EVAL_DECIMALS)
            ));
            if found.fell_short {
                out.push_str("   fell short: a finalist went unscored on a sampled world\n");
            }
        }
        _ => out.push_str(&format!("decision none: {} owes no action\n", found.seat)),
    }
    if !found.fold_errors.is_empty() {
        out.push_str(&format!(
            "foldErrors {}: {}\n",
            found.fold_errors.len(),
            found.fold_errors.join(", ")
        ));
    }
    out
}

fn reason_text(reason: DecisionReason) -> String {
    serde_json::to_value(reason)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// One Duos position and each inspected AI-team seat's answer, the `--duos` path's report; per-seat
/// fields mirror `Inspection`'s (`reason`, `action`, `line` and `stats` are the inner 1v1 `Decision`'s,
/// absent when the seat's decider answered nothing), with the two Duos-only inputs to the answer beside
/// them: `pool_loss` (`duos_pool_loss`, R4188000) and `passes` (`duos_passes`).
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DuosInspection {
    at: usize,
    log_len: usize,
    round: i32,
    hash: String,
    /// The index `duos_fold` stopped at, when the prefix was refused.
    refused_at: Option<usize>,
    result: Option<DuosResult>,
    /// The AI team's seats with something to send; empty on a finished game, naming no seat to act.
    seats_to_act: Vec<DuosSeat>,
    seats: Vec<DuosSeatInspection>,
}

/// One AI-team seat's view and answer.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DuosSeatInspection {
    seat: DuosSeat,
    duel: usize,
    /// The seat's duel's turn.
    turn: i32,
    legal_count: usize,
    pool_loss: i32,
    /// `evaluate` of the seat's redacted duel, the opponent to swing next, as 1v1 prints it.
    eval: f64,
    board: [String; 2],
    hand: Vec<String>,
    /// The offered passes' card names, best first.
    passes: Vec<String>,
    reason: Option<DecisionReason>,
    action: Option<DuosActionBody>,
    action_described: Option<String>,
    line: Vec<ActionBody>,
    line_described: Vec<String>,
    stats: Option<SearchStats>,
    /// R3498000: the inner `Decision`'s `fell_short`.
    fell_short: bool,
    /// `duos_decision`'s answer came off a fallback path (#1385); any fails the gate (§13.7).
    fallback: bool,
    /// Panics `decide`'s search caught (#1429); any fails the gate (§13.7).
    sim_panics: usize,
    /// The first one's message.
    first_sim_panic: Option<String>,
}

/// The gate's stream for an AI-team seat: `${seed}:ctl:${seat}` at cursor 0 (`duos.rs`'s
/// `duos_gate_game`), so a position answers the same on every run.
fn duos_decision_rng(seed: &str, seat: DuosSeat) -> Rng {
    Rng::new(&format!("{seed}:ctl:{seat}"), 0)
}

/// A pass's card name off the seat's redacted duel, as `hand_names` prints it; the id itself when the
/// card left while describing (never hidden: a pass names a card of the seat's own hand).
fn pass_name(view: &GameState, instance_id: &str) -> String {
    find_instance(view, instance_id)
        .map_or_else(|| instance_id.to_string(), |card| name_of(view, &card.def_id))
}

fn describe_duos_body(view: &GameState, seat: PlayerId, body: &DuosActionBody) -> String {
    match body {
        DuosActionBody::Duel { body } => describe(view, seat, body).trim_end().to_string(),
        DuosActionBody::Pass { instance_id } => format!("pass {}", pass_name(view, instance_id)),
        DuosActionBody::Concede => "concede".to_string(),
    }
}

fn inspect_duos_seat(state: &jackioh_engine::DuosState, seed: &str, seat: DuosSeat) -> DuosSeatInspection {
    let duel = &state.duels[seat.duel()];
    // R185, §13.6: the seat's own duel redacted for its player.
    let view = redact(duel, seat.player());
    let eval = evaluate(&view, seat.player(), NextSwing::Enemy, &AI_EVAL);
    let pool_loss = duos_pool_loss(state, seat);
    let passes = duos_passes(state, seat)
        .iter()
        .map(|id| pass_name(&view, id))
        .collect::<Vec<_>>();
    let mut options = AiOptions {
        rng: duos_decision_rng(seed, seat),
        budget: DUOS_GATE_BUDGET,
        should_stop: None,
        wrap_up: None,
    };
    let decided = duos_decision(state, seat, &mut options);
    let (reason, action, line, stats, fell_short, fallback, sim_panics, first_sim_panic) = match decided {
        Some(decided) => {
            let inner = decided.decision;
            let fell_short = inner.as_ref().is_some_and(Decision::fell_short);
            let (reason, line, stats) = match &inner {
                Some(inner) => (Some(inner.reason), inner.line.clone(), Some(inner.stats)),
                None => (None, Vec::new(), None),
            };
            (
                reason,
                Some(decided.body),
                line,
                stats,
                fell_short,
                decided.fallback,
                decided.sim_panics,
                decided.first_sim_panic,
            )
        }
        None => (None, None, Vec::new(), None, false, false, 0, None),
    };
    DuosSeatInspection {
        seat,
        duel: seat.duel(),
        turn: duel.turn,
        legal_count: duos_legal_actions(state, seat).len(),
        pool_loss,
        eval,
        board: PLAYER_IDS.map(|p| board(&view, p)),
        hand: hand_names(&view, seat.player()),
        passes,
        action_described: action
            .as_ref()
            .map(|body| describe_duos_body(&view, seat.player(), body)),
        action,
        line_described: line
            .iter()
            .map(|action| in_words(&view, seat.player(), action))
            .collect(),
        line,
        stats,
        fell_short,
        fallback,
        sim_panics,
        first_sim_panic,
        reason,
    }
}

fn inspect_duos(
    input: &DuosReplayInput,
    at: Option<usize>,
    seat: Option<DuosSeat>,
) -> Result<DuosInspection> {
    let at = at.unwrap_or(input.log.len());
    if at > input.log.len() {
        bail!(
            "--at {at} is past the end of the log ({} entries)",
            input.log.len()
        );
    }
    let mut cut = input.clone();
    cut.log.truncate(at);
    // `duos_fold` stops at the first refused action: the state and hash shown are the accepted prefix's,
    // and `refusedAt` names where the fold stopped.
    let folded = duos_fold(&cut);
    let state = &folded.state;
    // SPEC §13.1 table, §13.7: the AI plays both seats of team B.
    let to_act: Vec<DuosSeat> = duos_seats_to_act(state)
        .into_iter()
        .filter(|seat| seat.team() == Team::B)
        .collect();
    let seats = match seat {
        Some(seat) => vec![seat],
        // A finished game names no seat to act: show both AI-team seats, each owing nothing.
        None if to_act.is_empty() => Team::B.seats().to_vec(),
        None => to_act.clone(),
    };
    Ok(DuosInspection {
        at,
        log_len: input.log.len(),
        round: state.round,
        hash: folded.hash,
        refused_at: folded.refused_at,
        result: state.result.clone(),
        seats_to_act: to_act,
        seats: seats
            .iter()
            .map(|seat| inspect_duos_seat(state, &input.options.seed, *seat))
            .collect(),
    })
}

/// R767000: `inspect_duos` of a co-op game's JSON under its `options.catalogVersion`'s catalog, pinned
/// as `replay`'s `duos_json` pins it: `game["options"]` with `scheme_of` on the whole game.
fn inspect_duos_game(game: Value, at: Option<usize>, seat: Option<DuosSeat>) -> Result<DuosInspection> {
    let shipped = crate::replay::pinned_catalog(&game["options"], jackioh_cards::versions::scheme_of(&game))?;
    let input: DuosReplayInput =
        serde_json::from_value(game).context("the input is not a co-op game {options, log}")?;
    with_shipped(shipped, || inspect_duos(&input, at, seat))
}

fn render_duos(found: &DuosInspection) -> String {
    let mut out = format!(
        "at {}/{} round {} hash {}\n",
        found.at, found.log_len, found.round, found.hash
    );
    if let Some(refused) = found.refused_at {
        out.push_str(&format!("refusedAt {refused}\n"));
    }
    if let Some(result) = &found.result {
        out.push_str(&format!(
            "result {}\n",
            serde_json::to_string(result).unwrap_or_default()
        ));
    }
    if found.seats_to_act.is_empty() {
        out.push_str("seatToAct none\n");
    } else {
        let seats = found
            .seats_to_act
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("seatToAct {seats}\n"));
    }
    for seat in &found.seats {
        out.push_str(&format!(
            "--- {} duel {} turn {} ---\n",
            seat.seat, seat.duel, seat.turn
        ));
        for side in &seat.board {
            out.push_str(&format!("   {side}\n"));
        }
        out.push_str(&format!("   hand({}): {}\n", seat.seat, seat.hand.join(", ")));
        out.push_str(&format!(
            "legal {} poolLoss {} eval {}\n",
            seat.legal_count,
            seat.pool_loss,
            to_fixed(seat.eval, EVAL_DECIMALS)
        ));
        if seat.passes.is_empty() {
            out.push_str("passes: none\n");
        } else {
            out.push_str(&format!("passes: {}\n", seat.passes.join(", ")));
        }
        match (&seat.reason, &seat.action_described, &seat.stats) {
            (Some(reason), Some(action), Some(stats)) => {
                out.push_str(&format!("decision {}: {action}\n", reason_text(*reason)));
                out.push_str(&format!("   line: {}\n", seat.line_described.join(" | ")));
                out.push_str(&format!(
                    "   stats nodes {} determinizations {} lines {} simErrors {} simPanics {} stoppedBy {} \
                     replied {} worldsScored {} replaysCut {} score {}\n",
                    stats.nodes,
                    stats.determinizations,
                    stats.lines,
                    stats.sim_errors,
                    stats.sim_panics,
                    stats.stopped_by.as_str(),
                    stats.replied,
                    stats.worlds_scored,
                    stats.replays_cut,
                    to_fixed(stats.score, EVAL_DECIMALS)
                ));
                if seat.fallback {
                    out.push_str("   fallback: the answer came off a fallback path\n");
                }
                if let Some(panic) = &seat.first_sim_panic {
                    out.push_str(&format!("   firstSimPanic: {panic}\n"));
                }
                if seat.fell_short {
                    out.push_str("   fell short: a finalist went unscored on a sampled world\n");
                }
            }
            // A `None` inner decision prints as owing no action.
            _ => out.push_str(&format!("decision none: {} owes no action\n", seat.seat)),
        }
    }
    out
}

pub fn run(args: Args) -> Result<()> {
    jackioh_cards::register_all();
    let text = match &args.file {
        Some(path) => std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?,
        None => {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .context("reading stdin")?;
            text
        }
    };
    let game: Value = serde_json::from_str(&text).context("the input is not JSON")?;
    if args.duos {
        if args.budget == "full" {
            bail!(
                "--budget full is for 1v1 think only: a Duos seat always decides at the gate budget (R6467000)"
            );
        }
        let seat = match args.seat.as_deref() {
            Some(seat) => Some(seat.parse::<DuosSeat>().map_err(|_| {
                anyhow!("--seat {seat:?} is not a Duos seat with --duos: name one of a1, a2, b1 or b2")
            })?),
            None => None,
        };
        let found = inspect_duos_game(game, args.at, seat)?;
        if args.json {
            println!("{}", serde_json::to_string(&found)?);
        } else {
            print!("{}", render_duos(&found));
        }
        return Ok(());
    }
    let seat = match args.seat.as_deref() {
        Some(seat) => Some(
            serde_json::from_value::<PlayerId>(serde_json::Value::String(seat.to_string()))
                .with_context(|| format!("--seat {seat:?} is not p1 or p2"))?,
        ),
        None => None,
    };
    let found = inspect_game(game, args.at, seat, args.budget == "full")?;
    if args.json {
        println!("{}", serde_json::to_string(&found)?);
    } else {
        print!("{}", render(&found));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_ai::{HIDDEN_DEF_ID, StoppedBy};
    use jackioh_engine::testkit::{clear_overrides, preview_every_set};
    use jackioh_engine::zones::active_units_of;
    use serde_json::{Value, json};

    /// The hotseat game e2e spec 01 recorded (SURFACE §13).
    const HOTSEAT: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../engine/tests/golden/01-hotseat-full-game.json"
    );
    /// Turn 4, p2 to act.
    const MID_GAME: usize = 11;

    fn hotseat() -> ReplayInput {
        jackioh_cards::register_all();
        serde_json::from_str(&std::fs::read_to_string(HOTSEAT).unwrap()).unwrap()
    }

    fn mentions(text: &str, word: &str) -> bool {
        text.match_indices(word).any(|(start, _)| {
            let before = text[..start].chars().next_back();
            let after = text[start + word.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    }

    #[test]
    fn think_is_deterministic_mid_game() {
        let input = hotseat();
        let first = inspect(&input, Some(MID_GAME), None, false).unwrap();
        let second = inspect(&input, Some(MID_GAME), None, false).unwrap();
        assert_eq!(first, second);
        assert_eq!(
            serde_json::to_string(&first).unwrap(),
            serde_json::to_string(&second).unwrap()
        );
        assert_eq!(first.at, MID_GAME);
        assert!(first.turn >= 1, "turn {}", first.turn);
        assert_eq!(first.seat, PlayerId::P2);
        assert_eq!(first.reason, Some(DecisionReason::Search));
        let stats = first.stats.expect("a search has stats");
        assert!(stats.nodes > 0);
        assert_ne!(
            stats.stopped_by,
            StoppedBy::Clock,
            "think passes no clock (should_stop: None, wrap_up: None), so a Clock stop \
             would mean the answer may differ from run to run"
        );
        assert!(!first.line.is_empty());
        assert_eq!(first.line.len(), first.line_described.len());
        assert_eq!(first.action.as_ref(), first.line.first());
        assert!(first.legal_count > 0);
        assert!(first.fold_errors.is_empty());
    }

    #[test]
    fn think_hides_what_the_seat_cannot_see() {
        let input = hotseat();
        let names = |state: &GameState, p: PlayerId, library: bool| -> Vec<(String, String)> {
            let side = &state.players[p];
            let library = if library { side.library.as_slice() } else { &[] };
            let cards = side
                .hand
                .iter()
                .chain(library)
                .chain(side.backrow.iter().flatten())
                .chain(active_units_of(state, p));
            cards
                .map(|card| (card.def_id.clone(), crate::board::name_of(state, &card.def_id)))
                .collect()
        };
        for (at, seat) in [
            (MID_GAME, PlayerId::P1),
            (MID_GAME, PlayerId::P2),
            (24, PlayerId::P1),
        ] {
            let (state, _) = fold_at(&input, at).unwrap();
            let view = redact(&state, seat);
            let known: Vec<String> = PLAYER_IDS
                .iter()
                .flat_map(|p| names(&view, *p, false))
                .filter(|(def_id, _)| def_id != HIDDEN_DEF_ID)
                .map(|(_, name)| name)
                .collect();
            let hidden: Vec<(String, String)> = names(&state, seat.opponent(), true)
                .into_iter()
                .filter(|(_, name)| !known.contains(name))
                .collect();
            assert!(!hidden.is_empty(), "nothing hidden at {at} for {seat}");

            let found = inspect(&input, Some(at), Some(seat), false).unwrap();
            let outputs = [render(&found), serde_json::to_string(&found).unwrap()];
            for output in &outputs {
                for (def_id, name) in &hidden {
                    assert!(
                        !mentions(output, name),
                        "{name} shown to {seat} at {at}:\n{output}"
                    );
                    assert!(
                        !mentions(output, def_id),
                        "{def_id} shown to {seat} at {at}:\n{output}"
                    );
                }
                assert!(
                    found.hand.iter().all(|name| mentions(output, name)),
                    "{:?} missing from:\n{output}",
                    found.hand
                );
            }
            assert!(!found.hand.is_empty());
        }
    }

    #[test]
    fn think_at_zero_is_the_opening_and_past_the_end_is_an_error() {
        let input = hotseat();
        let opening = inspect(&input, Some(0), None, false).unwrap();
        assert_eq!(opening.at, 0);
        assert_eq!(opening.log_len, input.log.len());
        assert_eq!(opening.turn, 0);
        assert_eq!(opening.reason, Some(DecisionReason::Mulligan));

        let whole = inspect(&input, None, None, false).unwrap();
        assert_eq!(whole.at, input.log.len());
        assert_eq!(whole.hash, "a05ca2c7");
        assert!(whole.result.is_some());
        assert_eq!(whole.reason, None);
        assert_eq!(whole.seat_to_act, None);
        assert!(render(&whole).contains("seatToAct none"));
        assert!(
            serde_json::to_string(&whole)
                .unwrap()
                .contains("\"seatToAct\":null")
        );
        assert!(render(&whole).contains("decision none"));

        let error = inspect(&input, Some(input.log.len() + 1), None, false).unwrap_err();
        assert!(format!("{error}").contains("past the end"), "{error}");
    }

    #[test]
    fn think_text_names_the_position_the_legal_count_the_score_and_the_decision() {
        let found = inspect(&hotseat(), Some(MID_GAME), None, false).unwrap();
        let text = render(&found);
        for needle in [
            "at 11/36 turn 4 active p2 seat p2",
            "hand(p2): ",
            "seatToAct p2 legal ",
            " eval ",
            "decision search: ",
            "   line: ",
            "stats nodes ",
            " simPanics ",
            "stoppedBy ",
            " replied ",
            " worldsScored ",
            " replaysCut ",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        assert!(!text.contains("foldErrors"));
        assert!(!found.fell_short);
        assert!(!text.contains("fell short"));
        // R185: the match seed rebuilds the libraries' order, so it is never printed.
        let seed = hotseat().seed;
        assert!(!text.contains(&seed));
        assert!(!serde_json::to_string(&found).unwrap().contains(&seed));
        assert_eq!(text.lines().filter(|line| line.starts_with("   p")).count(), 2);
    }

    #[test]
    fn think_json_mirrors_text() {
        let input = hotseat();
        let found = inspect(&input, Some(MID_GAME), None, false).unwrap();
        let text = render(&found);
        let json = serde_json::to_value(&found).unwrap();
        // Every `Inspection` field is in the JSON: renaming or dropping one fails here.
        for field in [
            "at",
            "logLen",
            "turn",
            "active",
            "hash",
            "result",
            "seat",
            "seatToAct",
            "legalCount",
            "eval",
            "board",
            "hand",
            "reason",
            "action",
            "actionDescribed",
            "line",
            "lineDescribed",
            "stats",
            "fellShort",
            "foldErrors",
        ] {
            assert!(json.get(field).is_some(), "{field} missing from {json}");
        }
        assert_eq!(json["at"], MID_GAME);
        assert_eq!(json["logLen"], input.log.len());
        assert_eq!(json["turn"], found.turn);
        assert_eq!(json["active"], found.active.to_string());
        assert_eq!(json["hash"], found.hash);
        assert!(json["result"].is_null());
        assert_eq!(json["seat"], found.seat.to_string());
        let to_act = found.seat_to_act.expect("mid-game names a seat to act");
        assert_eq!(json["seatToAct"], to_act.to_string());
        assert_eq!(json["legalCount"], found.legal_count);
        assert_eq!(json["eval"].as_f64(), Some(found.eval));
        assert_eq!(json["board"].as_array().unwrap().len(), found.board.len());
        assert_eq!(json["hand"].as_array().unwrap().len(), found.hand.len());
        assert_eq!(json["fellShort"].as_bool(), Some(found.fell_short));
        assert_eq!(
            json["foldErrors"].as_array().unwrap().len(),
            found.fold_errors.len()
        );
        // The text names the position, the boards and the hand.
        assert!(
            text.contains(&format!(
                "at {}/{} turn {} active {} seat {} hash {}",
                found.at, found.log_len, found.turn, found.active, found.seat, found.hash
            )),
            "position missing from:\n{text}"
        );
        for side in &found.board {
            assert!(text.contains(side), "board missing from:\n{text}");
        }
        assert!(text.contains(&format!("hand({}): ", found.seat)));
        for name in &found.hand {
            assert!(text.contains(name), "{name} missing from:\n{text}");
        }
        // The text names the legal count, the score and the decision with its line and stats.
        assert!(text.contains(&format!("seatToAct {to_act} legal {}", found.legal_count)));
        assert!(text.contains(&format!("eval {}", to_fixed(found.eval, EVAL_DECIMALS))));
        let reason = found.reason.expect("mid-game decides");
        let action = found.action_described.as_ref().expect("mid-game acts");
        let stats = found.stats.as_ref().expect("a search has stats");
        assert!(text.contains(&format!("decision {}: {action}", reason_text(reason))));
        assert!(text.contains("   line: "));
        for step in &found.line_described {
            assert!(text.contains(step), "{step} missing from:\n{text}");
        }
        assert!(!found.line.is_empty());
        assert!(text.contains(&format!("stats nodes {}", stats.nodes)));
        assert!(text.contains(stats.stopped_by.as_str()));
        assert!(text.contains(&to_fixed(stats.score, EVAL_DECIMALS)));
        assert!(!text.contains("fell short"));
        assert!(!text.contains("foldErrors"));
        // R185: the match seed rebuilds the libraries' order, so it is never printed.
        assert!(!text.contains(&input.seed));
        assert!(!serde_json::to_string(&found).unwrap().contains(&input.seed));
        // The JSON parses back to the same inspection.
        let reparsed: Inspection = serde_json::from_value(json).unwrap();
        assert_eq!(reparsed, found);
    }

    #[test]
    fn think_lists_a_refused_entry_by_its_nonce_alone() {
        jackioh_cards::register_all();
        let mut value: Value = serde_json::from_str(&std::fs::read_to_string(HOTSEAT).unwrap()).unwrap();
        value["log"].as_array_mut().unwrap().push(json!({
            "type": "attack", "attackerId": "no-such-card", "targetId": "hero-p2", "playerId": "p1", "nonce": "refused-1"
        }));
        let input: ReplayInput = serde_json::from_value(value).unwrap();
        let found = inspect(&input, None, None, false).unwrap();
        assert_eq!(found.fold_errors, vec!["refused-1".to_string()]);
        assert_eq!(found.hash, "a05ca2c7");
        assert!(render(&found).contains("foldErrors 1: refused-1"));
    }

    #[test]
    fn think_runs_on_a_file_and_refuses_a_seat_that_is_not_one() {
        let args = |seat: Option<&str>| Args {
            file: Some(PathBuf::from(HOTSEAT)),
            at: Some(MID_GAME),
            seat: seat.map(str::to_string),
            budget: "gate".to_string(),
            duos: false,
            json: true,
        };
        run(args(Some("p1"))).unwrap();
        assert!(run(args(Some("p3"))).is_err());
    }

    /// The pinned co-op game (`DuosReplayInput`): a finished Duos game team A won by pool, whose log
    /// at `DUOS_PASS_AT` offers a pass to each AI-team seat to act.
    const DUOS_GAME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/duos-think-pass.json");
    /// Round 4, both AI-team seats to act, each offered a pass.
    const DUOS_PASS_AT: usize = 16;

    fn duos_game() -> DuosReplayInput {
        jackioh_cards::register_all();
        serde_json::from_str(&std::fs::read_to_string(DUOS_GAME).unwrap()).unwrap()
    }

    /// The pinned game cut at `DUOS_PASS_AT`, which rolls no pool (R380), then `appended`.
    fn duos_game_cut_then(appended: &[Value]) -> DuosReplayInput {
        jackioh_cards::register_all();
        let mut value: Value = serde_json::from_str(&std::fs::read_to_string(DUOS_GAME).unwrap()).unwrap();
        let log = value["log"].as_array_mut().unwrap();
        log.truncate(DUOS_PASS_AT);
        log.extend(appended.iter().cloned());
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn duos_think_lists_passes_and_the_seat_answer() {
        let input = duos_game();
        let first = inspect_duos(&input, Some(DUOS_PASS_AT), None).unwrap();
        let second = inspect_duos(&input, Some(DUOS_PASS_AT), None).unwrap();
        assert_eq!(first, second);
        assert_eq!(
            serde_json::to_string(&first).unwrap(),
            serde_json::to_string(&second).unwrap()
        );
        assert_eq!(first.at, DUOS_PASS_AT);
        assert_eq!(first.log_len, input.log.len());
        assert_eq!(first.hash, "2f5301c4");
        assert_eq!(first.round, 4);
        assert_eq!(first.refused_at, None);
        assert!(first.result.is_none());
        assert_eq!(first.seats_to_act, vec![DuosSeat::B1, DuosSeat::B2]);
        assert_eq!(first.seats.len(), 2);

        let b1 = first.seats.iter().find(|seat| seat.seat == DuosSeat::B1).unwrap();
        assert_eq!(b1.passes, vec!["Feng Shui".to_string()]);
        assert_eq!(b1.reason, Some(DecisionReason::Search));
        let b1_stats = b1.stats.expect("a search has stats");
        assert!(b1_stats.nodes > 0);
        assert!(!b1.fallback);
        assert!(b1.legal_count > 0);

        let b2 = first.seats.iter().find(|seat| seat.seat == DuosSeat::B2).unwrap();
        assert_eq!(b2.duel, 1);
        // #9280: with nothing it can pay for but The Coin, b2 passes a card it was offered.
        let passed = "Plagiarized: Doppelganger Protocol";
        assert_eq!(b2.passes, vec![passed.to_string()]);
        assert!(matches!(b2.action, Some(DuosActionBody::Pass { .. })));
        assert_eq!(b2.action_described, Some(format!("pass {passed}")));
        let mut cut = input.clone();
        cut.log.truncate(DUOS_PASS_AT);
        let duel = &duos_fold(&cut).state.duels[DuosSeat::B2.duel()];
        let view = redact(duel, DuosSeat::B2.player());
        let protocol = view.players[DuosSeat::B2.player()]
            .hand
            .iter()
            .find(|card| name_of(&view, &card.def_id) == passed)
            .unwrap();
        let pass = DuosActionBody::Pass {
            instance_id: protocol.id.clone(),
        };
        assert_eq!(
            describe_duos_body(&view, DuosSeat::B2.player(), &pass),
            "pass Plagiarized: Doppelganger Protocol"
        );
        assert_eq!(b2.reason, Some(DecisionReason::Search));
        let stats = b2.stats.expect("a search has stats");
        assert!(stats.nodes > 0);
        assert_ne!(
            stats.stopped_by,
            StoppedBy::Clock,
            "think passes no clock (should_stop: None, wrap_up: None), so a Clock stop \
             would mean the answer may differ from run to run"
        );
        assert!(!b2.line.is_empty());
        assert_eq!(b2.line.len(), b2.line_described.len());
        assert!(!b2.fallback);
        assert_eq!(b2.sim_panics, 0);
        assert!(b2.legal_count > 0);

        let text = render_duos(&first);
        for needle in [
            "at 16/95 round 4 hash 2f5301c4",
            "seatToAct b1, b2",
            "--- b1 duel 0 turn 4 ---",
            "--- b2 duel 1 turn 4 ---",
            "hand(b1): ",
            "hand(b2): ",
            "legal 11 poolLoss 0 eval ",
            "legal 12 poolLoss 0 eval ",
            "passes: Feng Shui",
            "passes: Plagiarized: Doppelganger Protocol",
            "decision search: play The Coin",
            "decision search: pass Plagiarized: Doppelganger Protocol",
            "   line: ",
            "stats nodes ",
            " simPanics ",
            "stoppedBy ",
            " replied ",
            " worldsScored ",
            " replaysCut ",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        // One action earlier b2 is offered no pass, and ends its turn.
        let before = inspect_duos(&input, Some(DUOS_PASS_AT - 1), Some(DuosSeat::B2)).unwrap();
        assert!(before.seats[0].passes.is_empty());
        assert!(matches!(
            before.seats[0].action,
            Some(DuosActionBody::Duel { .. })
        ));
        let earlier = render_duos(&before);
        for needle in ["passes: none", r#"decision search: {"type":"endTurn"}"#] {
            assert!(earlier.contains(needle), "{needle:?} missing from:\n{earlier}");
        }
        assert!(!text.contains("refusedAt"));
        assert!(!text.contains("fell short"));
        // R185: the match seed rebuilds the libraries' order, so it is never printed.
        let seed = input.options.seed.clone();
        assert!(!text.contains(&seed));
        assert!(!serde_json::to_string(&first).unwrap().contains(&seed));
    }

    #[test]
    fn duos_think_finished_game_names_no_seat_to_act() {
        // B11: both team-A seats concede.
        let input = duos_game_cut_then(&[
            json!({ "seat": "a1", "nonce": "concede-a1", "body": { "kind": "concede" } }),
            json!({ "seat": "a2", "nonce": "concede-a2", "body": { "kind": "concede" } }),
        ]);
        let found = inspect_duos(&input, None, None).unwrap();
        assert_eq!(found.at, input.log.len());
        assert_eq!(found.at, DUOS_PASS_AT + 2);
        assert_eq!(found.hash, "7f23fef0");
        assert!(found.result.is_some());
        assert!(found.seats_to_act.is_empty());
        assert_eq!(found.refused_at, None);
        for seat in &found.seats {
            assert_eq!(seat.reason, None);
            assert_eq!(seat.action, None);
            assert_eq!(seat.stats, None);
            assert!(seat.passes.is_empty());
        }
        let text = render_duos(&found);
        assert!(text.contains("seatToAct none"), "missing from:\n{text}");
        assert!(text.contains("result "), "missing from:\n{text}");
        assert_eq!(text.match_indices("decision none").count(), found.seats.len());
        let json = serde_json::to_string(&found).unwrap();
        assert!(json.contains("\"seatsToAct\":[]"), "{json}");

        // A named seat is still inspected on its own, owing nothing.
        let one = inspect_duos(&input, None, Some(DuosSeat::B1)).unwrap();
        assert_eq!(one.seats.len(), 1);
        assert!(one.seats_to_act.is_empty());
        assert!(
            render_duos(&one).contains("decision none: b1 owes no action"),
            "missing from:\n{}",
            render_duos(&one)
        );

        let error = inspect_duos(&input, Some(input.log.len() + 1), None).unwrap_err();
        assert!(format!("{error}").contains("past the end"), "{error}");
    }

    #[test]
    fn duos_think_json_mirrors_text() {
        let input = duos_game();
        let found = inspect_duos(&input, Some(DUOS_PASS_AT), None).unwrap();
        let text = render_duos(&found);
        let json = serde_json::to_value(&found).unwrap();
        assert_eq!(json["at"], DUOS_PASS_AT);
        assert_eq!(json["logLen"], input.log.len());
        assert_eq!(json["round"], found.round);
        assert_eq!(json["hash"], found.hash);
        assert!(json["refusedAt"].is_null());
        assert!(json["result"].is_null());
        assert_eq!(json["seatsToAct"], json!(["b1", "b2"]));
        assert_eq!(json["seats"].as_array().unwrap().len(), found.seats.len());
        for (seat, printed) in found.seats.iter().zip(json["seats"].as_array().unwrap()) {
            for field in [
                "seat",
                "duel",
                "turn",
                "legalCount",
                "poolLoss",
                "eval",
                "board",
                "hand",
                "passes",
                "reason",
                "action",
                "actionDescribed",
                "line",
                "lineDescribed",
                "stats",
                "fellShort",
                "fallback",
                "simPanics",
                "firstSimPanic",
            ] {
                assert!(printed.get(field).is_some(), "{field} missing from {printed}");
            }
            assert_eq!(printed["seat"], seat.seat.to_string());
            assert!(text.contains(&format!(
                "--- {} duel {} turn {} ---",
                seat.seat, seat.duel, seat.turn
            )));
            assert!(
                text.contains(&format!(
                    "legal {} poolLoss {} eval ",
                    seat.legal_count, seat.pool_loss
                )),
                "missing from:\n{text}"
            );
            for name in seat.hand.iter().chain(seat.passes.iter()) {
                assert!(text.contains(name), "{name} missing from:\n{text}");
            }
            if let Some(action) = &seat.action_described {
                assert!(text.contains(action), "{action} missing from:\n{text}");
            }
        }
        // The text parses back to the same object the inspection serializes to.
        let reparsed: DuosInspection = serde_json::from_value(json).unwrap();
        assert_eq!(reparsed, found);
    }

    #[test]
    fn duos_think_hides_what_the_seats_cannot_see() {
        let input = duos_game();
        let names = |duel: &GameState, p: PlayerId, library: bool| -> Vec<(String, String)> {
            let side = &duel.players[p];
            let library = if library { side.library.as_slice() } else { &[] };
            let cards = side
                .hand
                .iter()
                .chain(library)
                .chain(side.backrow.iter().flatten())
                .chain(active_units_of(duel, p));
            cards
                .map(|card| (card.def_id.clone(), crate::board::name_of(duel, &card.def_id)))
                .collect()
        };
        for (at, seat) in [(DUOS_PASS_AT, DuosSeat::B1), (DUOS_PASS_AT, DuosSeat::B2)] {
            let mut cut = input.clone();
            cut.log.truncate(at);
            let state = &duos_fold(&cut).state;
            let duel = &state.duels[seat.duel()];
            let view = redact(duel, seat.player());
            let known: Vec<String> = PLAYER_IDS
                .iter()
                .flat_map(|p| names(&view, *p, false))
                .filter(|(def_id, _)| def_id != HIDDEN_DEF_ID)
                .map(|(_, name)| name)
                .collect();
            let hidden: Vec<(String, String)> = names(duel, seat.player().opponent(), true)
                .into_iter()
                .filter(|(_, name)| !known.contains(name))
                .collect();
            assert!(!hidden.is_empty(), "nothing hidden at {at} for {seat}");

            let found = inspect_duos(&input, Some(at), Some(seat)).unwrap();
            assert_eq!(found.seats.len(), 1);
            let outputs = [render_duos(&found), serde_json::to_string(&found).unwrap()];
            for output in &outputs {
                for (def_id, name) in &hidden {
                    assert!(
                        !mentions(output, name),
                        "{name} shown to {seat} at {at}:\n{output}"
                    );
                    assert!(
                        !mentions(output, def_id),
                        "{def_id} shown to {seat} at {at}:\n{output}"
                    );
                }
                assert!(
                    found.seats[0].hand.iter().all(|name| mentions(output, name)),
                    "{:?} missing from:\n{output}",
                    found.seats[0].hand
                );
            }
            assert!(!found.seats[0].hand.is_empty());
        }
    }

    #[test]
    fn duos_think_lists_a_refused_prefix_by_its_index() {
        let input = duos_game_cut_then(&[json!({
            "seat": "a1", "nonce": "refused-1", "body": { "kind": "pass", "instanceId": "no-such-card" }
        })]);
        let found = inspect_duos(&input, None, None).unwrap();
        assert_eq!(found.refused_at, Some(DUOS_PASS_AT));
        assert!(render_duos(&found).contains(&format!("refusedAt {DUOS_PASS_AT}")));
    }

    #[test]
    fn duos_think_runs_on_a_file_and_refuses_a_wrong_seat_a_wrong_budget_and_a_1v1_seat() {
        let args = |seat: Option<&str>, budget: &str, duos: bool| Args {
            file: Some(PathBuf::from(DUOS_GAME)),
            at: Some(DUOS_PASS_AT),
            seat: seat.map(str::to_string),
            budget: budget.to_string(),
            duos,
            json: true,
        };
        run(args(Some("b2"), "gate", true)).unwrap();
        run(args(None, "gate", true)).unwrap();
        assert!(run(args(Some("p1"), "gate", true)).is_err());
        assert!(run(args(Some("b1"), "full", true)).is_err());
        assert!(run(args(Some("b1"), "gate", false)).is_err());
    }

    /// R767000: a game naming its `catalogVersion` is inspected under that catalog; an uncarried one is
    /// refused as `earlier_patch`.
    #[test]
    fn r767000_think_folds_a_game_under_the_catalog_it_names() {
        let _preview = preview_every_set();
        let (game, live) = crate::replay::game_on_a_shipped_catalog();
        let found = inspect_game(game.clone(), None, Some(PlayerId::P1), false).unwrap();
        assert_eq!(found.hash, live);
        assert!(found.fold_errors.is_empty(), "{:?}", found.fold_errors);

        let mut gone = game.clone();
        gone["catalogVersion"] = json!("v-gone");
        let error = inspect_game(gone, None, Some(PlayerId::P1), false).unwrap_err();
        assert!(format!("{error:#}").contains("earlier_patch"), "{error:#}");

        let path = std::env::temp_dir().join(format!("jackioh-think-r767000-{}.json", std::process::id()));
        std::fs::write(&path, game.to_string()).unwrap();
        let ran = run(Args {
            file: Some(path.clone()),
            at: None,
            seat: Some("p1".to_string()),
            budget: "gate".to_string(),
            duos: false,
            json: true,
        });
        std::fs::remove_file(&path).unwrap();
        ran.unwrap();
        clear_overrides();
    }
}
