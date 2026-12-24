//! `cargo jackioh arena --forks`: the fork screen (R4397000). Where the deal screen plays the candidate
//! against the control and reads whole games, the fork screen measures a change at the moves it
//! changes, each played out both ways from where it was made.
//!
//! The trunk plays each deal once with the control on both seats. At each trunk decision the candidate
//! gets the control's request (the same `redact(state, seat)`, seat, stream seed and cursor; CLAUDE.md
//! rule 7: never the true state), and when its action differs (`fork_key`) that decision is a fork.
//! The trunk plays on with the control's action; a game keeps its first `FORK_MAX_PER_GAME` forks.
//!
//! Each fork plays `FORK_ROLLOUTS` pairs from its state: pair r plays once after the candidate's action
//! and once after the control's, each through the referee's `accept` (a refused action is replaced as
//! today; a `None` first action is a fault), then both arms play on with the control on both seats, on
//! the streams `<deal>:fork:<k>:<r>:ctl:<seat>`. A fork's edge is the forking seat's wins after the
//! candidate's action less its wins after the control's, over `FORK_ROLLOUTS`. The control plays both
//! arms on, so a fork measures the changed move alone: a change whose gain compounds reads low, never
//! high. Rejected: playing the candidate's arm on with the candidate (the read becomes the deal
//! screen's again), and forcing the knob's cards into the deals (#4246's change diverged in 21 deals
//! unaided).
//!
//! Every rollout arm that throws, falls back, catches a search panic or aborts (R1489000) contributes
//! no win and is counted and named by its deal, fork and pair. Arms assemble in `(deal, fork, pair,
//! arm)` order, so the tally is byte-identical whatever the thread count.

use std::collections::BTreeMap;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, bail};
use jackioh_ai::{AI_GATE_BUDGET, AI_SKILL_MAX, SearchBudget};
use jackioh_engine::{
    Action, ActionBody, Format, GameRecord, GameState, PerPlayer, PlayerId, ReplayInput, Rng, fold,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::agent::AgentInfo;
use crate::arena::{
    AgentSpec, ArenaGame, ArenaOutcome, Entrant, FinishCtx, Live, SCREEN_EXTEND_DEALS, SCREEN_MAX_GAMES,
    SCREEN_MIN_DECIDED, accept, choose_for, duel_line, entrant_at, finish_from, game_setup, paired_interval,
    play_game_probed, replays, round_share, screen_done, won_by, write_duel_output,
};

pub(crate) const FORK_MAX_PER_GAME: usize = 2;

pub(crate) const FORK_ROLLOUTS: usize = 8;

/// R4397000: the trunk deals the fork screen plays by default, once each: the dev set's deals.
pub(crate) const FORK_TRUNK_DEALS: i32 = 200;

/// R4607000: the save file's format version, in its header; another version's save is refused.
/// Both screens share the file and its version: the header's `screen` says which wrote it.
pub(crate) const FORK_SAVE_VERSION: u32 = 1;

/// R4607000: which screen a save file holds. Fork saves written before the deal screen took `--save`
/// name none and read as `"fork"`.
fn default_screen() -> String {
    "fork".to_string()
}

/// R4607000: a header's default skill: the fork screen probes the candidate at full skill, and older
/// saves screened both seats at it.
fn default_skill() -> f64 {
    AI_SKILL_MAX
}

/// R4607000: the save file's first line: what its run screened, so a mismatching rerun is refused.
/// The fork screen fills the fork fields and leaves the deal screen's own at their defaults, and the
/// deal screen the other way round; a rerun compares the screen kind first, then every field.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveHeader {
    pub v: u32,
    #[serde(default = "default_screen")]
    pub screen: String,
    pub set: String,
    /// The `--seed` base; empty on a seed set's screen.
    #[serde(default)]
    pub seed: String,
    pub games: i32,
    pub extend: bool,
    /// Whether each deal played twice with the seats swapped; the fork screen plays each deal once.
    #[serde(default)]
    pub paired: bool,
    #[serde(default = "default_skill")]
    pub a_skill: f64,
    #[serde(default = "default_skill")]
    pub b_skill: f64,
    /// The `--format` the decks were dealt from; absent, every shipped set.
    #[serde(default)]
    pub format: Option<Format>,
    pub budget: SearchBudget,
    pub fork_rollouts: usize,
    pub fork_max_per_game: usize,
    pub catalog: String,
    pub a_label: String,
    pub b_label: String,
    pub a_info: Option<AgentInfo>,
    pub b_info: Option<AgentInfo>,
}

/// R4607000: one saved fork: where the candidate differed and the two actions played both ways.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedFork {
    pub seat: PlayerId,
    pub at_move: usize,
    pub candidate: Option<ActionBody>,
    pub control: Option<ActionBody>,
}

/// R4607000: what one rollout arm came to, in `(pair, arm)` slot order; a faulted arm wins nothing.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedArm {
    pub won: bool,
    pub fault: Option<String>,
}

/// R4607000: one finished deal as the save file holds it; its duel line carries the decision times, so
/// it is replayed, never recomputed. `rollouts` counts the arms that played (faulted included).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DealLine {
    pub deal: i32,
    pub duel: String,
    pub record: Option<GameRecord>,
    pub hash: String,
    pub forks: Vec<SavedFork>,
    pub probe_faults: Vec<String>,
    pub arms: Vec<SavedArm>,
    pub rollouts: usize,
}

/// R4607000: what resuming a save read back: the tally and the duel lines in deal order.
#[derive(Debug)]
pub(crate) struct SaveReport {
    pub tally: String,
    pub duels: Vec<String>,
}

type ScriptedAnswer = fn(i32, usize, &ActionBody) -> Option<ActionBody>;

type TrunkPlayed = (ArenaOutcome, Vec<ForkPoint>, Vec<String>);

/// The action's identity for the fork comparison: its canonical JSON, `"none"` for no move.
pub(crate) fn fork_key(action: &Option<ActionBody>) -> String {
    match action {
        None => "none".to_string(),
        Some(body) => jackioh_ai::action_key(body),
    }
}

/// Where the candidate would have moved differently, with both final played bodies.
#[derive(Clone, Debug)]
pub(crate) struct ForkPoint {
    pub deal: i32,
    pub fork_no: usize,
    pub seat: PlayerId,
    pub at_move: usize,
    pub candidate: Option<ActionBody>,
    pub control: Option<ActionBody>,
}

pub(crate) struct Probe {
    live: Option<Live>,
    scripted: Option<ScriptedAnswer>,
    budget: SearchBudget,
    deal: i32,
    forks_this_game: usize,
    pub points: Vec<ForkPoint>,
    pub faults: Vec<String>,
}

impl Probe {
    /// Finishes the candidate agent at the trunk game's end, as `Live::finish` does (R4397000).
    pub(crate) fn finish(mut self) -> (Vec<ForkPoint>, Vec<String>) {
        if let Some(live) = self.live.take() {
            live.finish();
        }
        (self.points, self.faults)
    }

    /// A probe of `candidate` for trunk deal `deal`; a `bin:` candidate that cannot start fails the run.
    pub(crate) fn for_game(candidate: &AgentSpec, budget: SearchBudget, deal: i32) -> anyhow::Result<Probe> {
        Ok(Probe {
            live: Some(Live::start(candidate)?),
            scripted: None,
            budget,
            deal,
            forks_this_game: 0,
            points: Vec::new(),
            faults: Vec::new(),
        })
    }

    /// A probe answering `f` of the deal, move and control's final played body, for the tests.
    #[cfg(test)]
    pub(crate) fn scripted(deal: i32, answered: ScriptedAnswer) -> Probe {
        Probe {
            live: None,
            scripted: Some(answered),
            budget: jackioh_ai::AI_GATE_BUDGET,
            deal,
            forks_this_game: 0,
            points: Vec::new(),
            faults: Vec::new(),
        }
    }

    /// Asks the candidate the control's request (same redacted view, seat, seed and cursor) and records a
    /// fork when its action differs from the control's final played body; a failing query yields no fork.
    pub(crate) fn check(
        &mut self,
        state: &GameState,
        seat: PlayerId,
        ctl_seed: &str,
        rng: &Rng,
        control: &ActionBody,
        at_move: usize,
    ) {
        if self.forks_this_game >= FORK_MAX_PER_GAME {
            return;
        }
        let candidate = match (self.live.as_mut(), self.scripted) {
            (_, Some(answered)) => answered(self.deal, at_move, control),
            (Some(live), None) => {
                let mut moved = rng.clone();
                // At full skill (CLAUDE.md rule 9's `AI_SKILL_MAX`), as `choose_for` asks a seated agent.
                match choose_for(live, AI_SKILL_MAX, state, seat, ctl_seed, &mut moved, self.budget) {
                    Ok(choice) => choice.action,
                    Err(fault) => {
                        self.faults.push(format!(
                            "deal {} move {at_move}: candidate probe: {fault}",
                            self.deal
                        ));
                        return;
                    }
                }
            }
            (None, None) => return,
        };
        if fork_key(&candidate) != fork_key(&Some(control.clone())) {
            self.forks_this_game += 1;
            self.points.push(ForkPoint {
                deal: self.deal,
                fork_no: self.forks_this_game,
                seat,
                at_move,
                candidate,
                control: Some(control.clone()),
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Arm {
    Cand,
    Ctl,
}

impl Arm {
    fn as_str(self) -> &'static str {
        match self {
            Arm::Cand => "cand",
            Arm::Ctl => "ctl",
        }
    }
}

/// What one rollout arm came to; a faulted arm wins nothing, its fault names its arm (R1489000).
pub(crate) struct ArmOutcome {
    /// The arm's final hash and log, for the tests that rerun a pair.
    #[cfg(test)]
    pub hash: String,
    #[cfg(test)]
    pub log: Vec<Action>,
    pub won: bool,
    pub fault: Option<String>,
}

fn refold(game: &ArenaGame, log: &[Action]) -> jackioh_engine::ReplayResult {
    let input = ReplayInput {
        seed: game.seed.clone(),
        decks: game.decks.clone(),
        log: log.to_vec(),
        ..Default::default()
    };
    fold(&input)
}

struct ArmJob {
    game: ArenaGame,
    deal: i32,
    fork_no: usize,
    pair: usize,
    arm: Arm,
    seat: PlayerId,
    log: Vec<Action>,
    state: GameState,
}

/// A slot of a fork's pair: an arm to play, or the fault it faulted with. The job is boxed (large).
enum ArmSlot {
    Play(Box<ArmJob>),
    Fault(String),
}

fn arm_streams(seed: &str, fork_no: usize, pair: usize) -> (String, String) {
    (
        format!("{seed}:fork:{fork_no}:{pair}:ctl:p1"),
        format!("{seed}:fork:{fork_no}:{pair}:ctl:p2"),
    )
}

/// Builds a fork's slots: one refold for the shared state, each arm's first action through the referee's
/// `accept` with the trunk's nonce (R4397000). A refold error faults every arm of every pair, so each pair
/// still holds its two slots; a `None` action or one with no legal replacement faults its arm.
fn fork_slots(outcome: &ArenaOutcome, fork: &ForkPoint) -> Vec<ArmSlot> {
    let prefix = &outcome.log[..fork.at_move.min(outcome.log.len())];
    let refolded = refold(&outcome.game, prefix);
    if let Some(first) = refolded.errors.first() {
        let mut slots = Vec::with_capacity(FORK_ROLLOUTS * 2);
        for pair in 1..=FORK_ROLLOUTS {
            for arm in [Arm::Cand, Arm::Ctl] {
                slots.push(ArmSlot::Fault(format!(
                    "deal {} fork {} pair {pair} {}: refold: {}: {}",
                    fork.deal,
                    fork.fork_no,
                    arm.as_str(),
                    first.nonce,
                    first.error
                )));
            }
        }
        return slots;
    }
    let mut slots = Vec::with_capacity(FORK_ROLLOUTS * 2);
    for pair in 1..=FORK_ROLLOUTS {
        for (arm, first) in [(Arm::Cand, &fork.candidate), (Arm::Ctl, &fork.control)] {
            let name = || {
                format!(
                    "deal {} fork {} pair {pair} {}",
                    fork.deal,
                    fork.fork_no,
                    arm.as_str()
                )
            };
            let Some(action) = first else {
                slots.push(ArmSlot::Fault(format!("{}: no move", name())));
                continue;
            };
            let nonce = format!("m{}", prefix.len());
            let mut rejected = Vec::new();
            let accepted = catch_unwind(AssertUnwindSafe(|| {
                accept(&refolded.state, fork.seat, action, &nonce, &mut rejected)
            }));
            match accepted {
                Ok(Some((played, state))) => {
                    let mut log = prefix.to_vec();
                    log.push(played);
                    slots.push(ArmSlot::Play(Box::new(ArmJob {
                        game: outcome.game.clone(),
                        deal: fork.deal,
                        fork_no: fork.fork_no,
                        pair,
                        arm,
                        seat: fork.seat,
                        log,
                        state,
                    })));
                }
                Ok(None) => slots.push(ArmSlot::Fault(format!(
                    "{}: no legal replacement for a refused \"{}\"",
                    name(),
                    action.action_type().as_str()
                ))),
                Err(panic) => slots.push(ArmSlot::Fault(format!(
                    "{}: reduce threw on \"{}\": {}",
                    name(),
                    action.action_type().as_str(),
                    jackioh_ai::panic_message(&*panic)
                ))),
            }
        }
    }
    slots
}

/// Plays one arm to the end with the control on both seats (R4397000): the trunk's skills, budget and
/// unsettled handling, fresh fork streams.
fn play_arm(job: ArmJob) -> anyhow::Result<ArmOutcome> {
    let (p1, p2) = arm_streams(&job.game.seed, job.fork_no, job.pair);
    let ctl = PerPlayer::new(p1, p2);
    let ctx = FinishCtx {
        rngs: PerPlayer::new(Rng::new(&ctl.p1, 0), Rng::new(&ctl.p2, 0)),
        ctl,
        live: PerPlayer::new(Live::start(&job.game.seats.p1)?, Live::start(&job.game.seats.p2)?),
        skills: PerPlayer::new(job.game.skills[PlayerId::P1], job.game.skills[PlayerId::P2]),
        budget: job.game.self_budget,
        turn_actions: job.game.turn_actions,
        stop_unsettled: job.game.stop_unsettled,
        log: job.log,
        rejected: Vec::new(),
        thrown: Vec::new(),
        fallbacks: PerPlayer::new(0, 0),
        sim_panics: PerPlayer::new(0, 0),
        first_sim_panic: None,
        misses: PerPlayer::new(0, 0),
        times: PerPlayer::new(Vec::new(), Vec::new()),
        turn: job.state.turn,
        this_turn: 0,
        probe: None,
    };
    let tail = finish_from(job.state, ctx);
    let name = format!(
        "deal {} fork {} pair {} {}",
        job.deal,
        job.fork_no,
        job.pair,
        job.arm.as_str()
    );
    let mut reasons: Vec<String> = tail.thrown.clone();
    let fallbacks = tail.fallbacks.p1 + tail.fallbacks.p2;
    if fallbacks > 0 {
        reasons.push(format!("{fallbacks} fallbacks"));
    }
    let sim_panics = tail.sim_panics.p1 + tail.sim_panics.p2;
    if sim_panics > 0 {
        reasons.push(format!("{sim_panics} search panics"));
    }
    if tail.result.is_none() && tail.thrown.is_empty() {
        reasons.push(format!("no result after {} actions", tail.log.len()));
    }
    let fault = (!reasons.is_empty()).then(|| format!("{}: {}", name, reasons.join("; ")));
    Ok(ArmOutcome {
        #[cfg(test)]
        hash: tail.hash,
        #[cfg(test)]
        log: tail.log,
        won: fault.is_none() && won_by(tail.result, job.seat),
        fault,
    })
}

pub(crate) struct ForkEdge {
    pub deal: i32,
    pub edge: f64,
}

#[cfg(test)]
pub(crate) fn play_pair(
    outcome: &ArenaOutcome,
    fork: &ForkPoint,
    pair: usize,
) -> anyhow::Result<(ArmOutcome, ArmOutcome)> {
    assert!(
        (1..=FORK_ROLLOUTS).contains(&pair),
        "pair {pair} is not in 1..={FORK_ROLLOUTS}"
    );
    let mut slots = fork_slots(outcome, fork).into_iter().skip((pair - 1) * 2).take(2);
    let mut arms = Vec::with_capacity(2);
    for slot in slots.by_ref() {
        match slot {
            ArmSlot::Play(job) => arms.push(play_arm(*job)?),
            ArmSlot::Fault(fault) => arms.push(ArmOutcome {
                hash: String::new(),
                log: Vec::new(),
                won: false,
                fault: Some(fault),
            }),
        }
    }
    assert_eq!(
        arms.len(),
        2,
        "pair {pair} of deal {} fork {}",
        fork.deal,
        fork.fork_no
    );
    let mut arms = arms.into_iter();
    Ok((arms.next().unwrap(), arms.next().unwrap()))
}

/// R4607000: what one rollout slot came to: whether its arm won, faulted and played. A slot that faulted
/// before it could play is a fault but no rollout.
struct SlotDone {
    won: bool,
    fault: Option<String>,
    played: bool,
}

/// Plays every fork's pairs and reads each fork's edge (R4397000). Arms play on rayon's pool but
/// assemble in `(deal, fork, pair, arm)` order. Returns the edges, the faults in slot order, and the arms
/// that played. A control agent that cannot start fails the run before anything is counted.
pub(crate) fn play_forks(
    jobs: &[(&ArenaOutcome, &ForkPoint)],
) -> anyhow::Result<(Vec<ForkEdge>, Vec<String>, usize)> {
    let grid = play_arm_grid(jobs)?;
    let mut edges = Vec::with_capacity(jobs.len());
    let mut faults = Vec::new();
    let mut rollouts = 0usize;
    for (index, row) in grid.iter().enumerate() {
        let (_, fork) = jobs[index];
        edges.push(ForkEdge {
            deal: fork.deal,
            edge: edge_of_slots(&row.iter().map(|slot| slot.won).collect::<Vec<_>>()),
        });
        for slot in row {
            if let Some(fault) = &slot.fault {
                faults.push(fault.clone());
            }
            rollouts += usize::from(slot.played);
        }
    }
    Ok((edges, faults, rollouts))
}

/// R4607000: one fork's edge from its arms' wins in slot order (even slots the candidate's), over
/// `FORK_ROLLOUTS` (-1 to 1); shared by the live and saved tallies.
fn edge_of_slots(won: &[bool]) -> f64 {
    let (mut cand_wins, mut ctl_wins) = (0i32, 0i32);
    for (slot, win) in won.iter().enumerate() {
        if *win {
            if slot % 2 == 0 {
                cand_wins += 1;
            } else {
                ctl_wins += 1;
            }
        }
    }
    f64::from(cand_wins - ctl_wins) / FORK_ROLLOUTS as f64
}

/// Plays every fork's pairs into their slots, in fork order. R4607000: the save path plays one deal's
/// forks through this, so a saved arm is the arm the live tally read.
fn play_arm_grid(jobs: &[(&ArenaOutcome, &ForkPoint)]) -> anyhow::Result<Vec<Vec<SlotDone>>> {
    let mut slots: Vec<Vec<ArmSlot>> = jobs
        .iter()
        .map(|(outcome, fork)| fork_slots(outcome, fork))
        .collect();
    let mut runs: Vec<(usize, usize, Box<ArmJob>)> = Vec::new();
    for (fork, arms) in slots.iter_mut().enumerate() {
        for (slot, arm) in arms.iter_mut().enumerate() {
            let taken = std::mem::replace(arm, ArmSlot::Fault(String::new()));
            match taken {
                ArmSlot::Play(job) => runs.push((fork, slot, job)),
                fault => *arm = fault,
            }
        }
    }
    let mut grid: Vec<Vec<Option<ArmOutcome>>> = slots
        .iter()
        .map(|arms| arms.iter().map(|_| None).collect())
        .collect();
    let outcomes: Vec<(usize, usize, ArmOutcome)> = runs
        .into_par_iter()
        .map(|(fork, slot, job)| play_arm(*job).map(|done| (fork, slot, done)))
        .collect::<anyhow::Result<Vec<_>>>()?;
    for (fork, slot, done) in outcomes {
        grid[fork][slot] = Some(done);
    }
    let mut out = Vec::with_capacity(jobs.len());
    for (arms, row) in slots.iter().zip(grid.iter()) {
        let mut fork_done = Vec::with_capacity(arms.len());
        for (arm, done) in arms.iter().zip(row.iter()) {
            match (arm, done) {
                (_, Some(done)) => fork_done.push(SlotDone {
                    won: done.won,
                    fault: done.fault.clone(),
                    played: true,
                }),
                (ArmSlot::Fault(fault), None) if !fault.is_empty() => fork_done.push(SlotDone {
                    won: false,
                    fault: Some(fault.clone()),
                    played: false,
                }),
                // No playable arm and no fault: an empty placeholder must not read as a played arm.
                _ => fork_done.push(SlotDone {
                    won: false,
                    fault: None,
                    played: false,
                }),
            }
        }
        out.push(fork_done);
    }
    Ok(out)
}

/// The fork screen's tally, closing its trunk duel lines: trunk games and forks, live forks (edge not
/// 0), forks per game, rollout arms played (faulted included), and the fork edge: the mean over forked
/// deals of the deal's forks' mean edge, with its 95% interval over the forked deals (a deal's forks
/// are not independent). `faults` holds probe faults in trunk order, then rollout faults in slot order.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ForkTally {
    pub a: String,
    pub b: String,
    pub trunk_games: usize,
    pub forks: usize,
    pub live_forks: usize,
    pub forks_per_game: f64,
    pub rollouts: usize,
    pub fork_edge: f64,
    pub fork_edge_low: f64,
    pub fork_edge_high: f64,
    pub faults: Vec<String>,
    /// On a screen with fewer than `SCREEN_MIN_DECIDED` live forks; absent otherwise (R4319000).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inconclusive: Option<bool>,
}

pub(crate) fn fork_tally(
    a: &str,
    b: &str,
    trunk_games: usize,
    edges: &[ForkEdge],
    rollouts: usize,
    faults: Vec<String>,
) -> ForkTally {
    let forks = edges.len();
    let live_forks = edges.iter().filter(|edge| edge.edge != 0.0).count();
    let mut deals: Vec<(i32, f64, usize)> = Vec::new();
    for edge in edges {
        match deals.last_mut() {
            Some(last) if last.0 == edge.deal => {
                last.1 += edge.edge;
                last.2 += 1;
            }
            _ => deals.push((edge.deal, edge.edge, 1)),
        }
    }
    for (_, sum, count) in &mut deals {
        *sum /= *count as f64;
    }
    let means: Vec<f64> = deals.iter().map(|(_, mean, _)| *mean).collect();
    let (edge, edge_low, edge_high) = paired_interval(&means);
    ForkTally {
        a: a.to_string(),
        b: b.to_string(),
        trunk_games,
        forks,
        live_forks,
        forks_per_game: round_share(if trunk_games == 0 {
            0.0
        } else {
            forks as f64 / trunk_games as f64
        }),
        rollouts,
        fork_edge: round_share(edge),
        fork_edge_low: round_share(edge_low),
        fork_edge_high: round_share(edge_high),
        faults,
        inconclusive: (live_forks < SCREEN_MIN_DECIDED).then_some(true),
    }
}

/// R4607000: plays one deal as a unit: its trunk game, then its forks' arms; returns its save line.
pub(crate) fn play_deal(game: &ArenaGame, mut probe: Probe) -> anyhow::Result<DealLine> {
    probe.deal = game.n;
    let (outcome, points, probe_faults) = play_game_probed(game, Some(probe))?;
    let jobs: Vec<(&ArenaOutcome, &ForkPoint)> = points.iter().map(|point| (&outcome, point)).collect();
    let grid = play_arm_grid(&jobs)?;
    let mut arms = Vec::new();
    let mut rollouts = 0usize;
    for row in &grid {
        for slot in row {
            arms.push(SavedArm {
                won: slot.won,
                fault: slot.fault.clone(),
            });
            rollouts += usize::from(slot.played);
        }
    }
    Ok(DealLine {
        deal: game.n,
        duel: duel_line(&outcome, replays(&outcome)?)?,
        record: crate::arena::game_record(&outcome)?,
        hash: outcome.hash.clone(),
        forks: points
            .iter()
            .map(|point| SavedFork {
                seat: point.seat,
                at_move: point.at_move,
                candidate: point.candidate.clone(),
                control: point.control.clone(),
            })
            .collect(),
        probe_faults,
        arms,
        rollouts,
    })
}

/// R4607000: appends one finished deal's line to the save file and flushes it, one `writeln` at a
/// time, so deals played in parallel land one line at a time.
pub(crate) fn append_save_line<T: Serialize>(path: &Path, line: &T) -> anyhow::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("arena: cannot open {}", path.display()))?;
    writeln!(file, "{}", serde_json::to_string(line)?)?;
    file.flush()
        .with_context(|| format!("arena: cannot write {}", path.display()))?;
    Ok(())
}

/// R4607000: splits a save file into its header line and its raw deal lines: both screens share the
/// header, and each parses its own lines after the header check, so a foreign screen is refused by
/// field name rather than by a line that does not parse.
pub(crate) fn split_save(path: &Path) -> anyhow::Result<(SaveHeader, Vec<String>)> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("arena: cannot read {}", path.display()))?;
    let mut lines = text.lines();
    let header = lines
        .next()
        .ok_or_else(|| anyhow::anyhow!("arena: save {} is empty", path.display()))?;
    let header: SaveHeader = serde_json::from_str(header)
        .with_context(|| format!("arena: save {}'s header does not parse", path.display()))?;
    Ok((header, lines.map(str::to_string).collect()))
}

/// R4607000: parses raw deal lines into their lines by deal number. A last line that does not parse
/// is a killed run's torn tail, dropped with a warning and healed on resume; a failing earlier line
/// or a repeated deal is an error naming the line.
pub(crate) fn parse_save_lines<T>(
    path: &Path,
    lines: &[String],
    deal_no: impl Fn(&T) -> i32,
) -> anyhow::Result<(BTreeMap<i32, T>, bool)>
where
    T: for<'de> Deserialize<'de>,
{
    let mut map = BTreeMap::new();
    let mut torn = false;
    for (index, line) in lines.iter().enumerate() {
        let at = index + 2;
        let is_last = index + 1 == lines.len();
        match serde_json::from_str::<T>(line) {
            Ok(deal) => {
                if map.insert(deal_no(&deal), deal).is_some() {
                    bail!("arena: save {} repeats a deal on line {at}", path.display());
                }
            }
            Err(_) if is_last => {
                eprintln!(
                    "arena: save {}'s last line is torn and is played again",
                    path.display()
                );
                torn = true;
            }
            Err(error) => {
                bail!(
                    "arena: save {}'s line {at} does not parse: {error}",
                    path.display()
                );
            }
        }
    }
    Ok((map, torn))
}

/// R4607000: writes a fresh save file holding only `header`, making its directory first.
pub(crate) fn create_save(path: &Path, header: &SaveHeader) -> anyhow::Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir).with_context(|| format!("arena: cannot create {}", dir.display()))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .with_context(|| format!("arena: cannot open {}", path.display()))?;
    writeln!(file, "{}", serde_json::to_string(header)?)?;
    file.flush()
        .with_context(|| format!("arena: cannot write {}", path.display()))?;
    Ok(())
}

/// R4607000: heals a save file after its torn tail was dropped: the header and the kept lines in deal
/// order.
pub(crate) fn heal_save<T: Serialize>(
    path: &Path,
    header: &SaveHeader,
    map: &BTreeMap<i32, T>,
) -> anyhow::Result<()> {
    let mut healed = serde_json::to_string(header)?;
    healed.push('\n');
    for line in map.values() {
        healed.push_str(&serde_json::to_string(line)?);
        healed.push('\n');
    }
    std::fs::write(path, healed).with_context(|| format!("arena: cannot write {}", path.display()))?;
    Ok(())
}

/// R4607000: reads a fork save file's deal lines by deal number, each holding
/// `FORK_ROLLOUTS * 2` arms a fork.
fn load_save(path: &Path, lines: &[String]) -> anyhow::Result<(BTreeMap<i32, DealLine>, bool)> {
    let (map, torn) = parse_save_lines(path, lines, |line: &DealLine| line.deal)?;
    for (deal, line) in &map {
        if line.arms.len() != line.forks.len() * FORK_ROLLOUTS * 2 {
            bail!(
                "arena: save {}'s deal {deal} holds {} arms for {} forks",
                path.display(),
                line.arms.len(),
                line.forks.len()
            );
        }
    }
    Ok((map, torn))
}

/// R4607000: refuses a save that is not this run's, naming the first differing field, before any game.
pub(crate) fn check_header(saved: &SaveHeader, expected: &SaveHeader, path: &Path) -> anyhow::Result<()> {
    let at = path.display();
    if saved.screen != expected.screen {
        bail!(
            "arena: save {at} holds a {} screen, not a {} one",
            saved.screen,
            expected.screen
        );
    }
    if saved.v != expected.v {
        bail!("arena: save {at} is version {}, not {}", saved.v, expected.v);
    }
    if saved.set != expected.set {
        bail!("arena: save {at} is for set {}, not {}", saved.set, expected.set);
    }
    if saved.seed != expected.seed {
        bail!(
            "arena: save {at} is for seed {}, not {}",
            saved.seed,
            expected.seed
        );
    }
    if saved.games != expected.games {
        bail!(
            "arena: save {at} is for --games {}, not {}",
            saved.games,
            expected.games
        );
    }
    if saved.extend != expected.extend {
        bail!(
            "arena: save {at} is for --extend {}, not {}",
            saved.extend,
            expected.extend
        );
    }
    if saved.paired != expected.paired {
        bail!(
            "arena: save {at} is for --paired {}, not {}",
            saved.paired,
            expected.paired
        );
    }
    if saved.a_skill != expected.a_skill {
        bail!(
            "arena: save {at} is for --a-skill {}, not {}",
            saved.a_skill,
            expected.a_skill
        );
    }
    if saved.b_skill != expected.b_skill {
        bail!(
            "arena: save {at} is for --b-skill {}, not {}",
            saved.b_skill,
            expected.b_skill
        );
    }
    if saved.format != expected.format {
        bail!(
            "arena: save {at} is for format {:?}, not {:?}",
            saved.format,
            expected.format
        );
    }
    if saved.budget != expected.budget {
        bail!(
            "arena: save {at} is for budget {:?}, not {:?}",
            saved.budget,
            expected.budget
        );
    }
    if saved.fork_rollouts != expected.fork_rollouts {
        bail!(
            "arena: save {at} is for FORK_ROLLOUTS {}, not {}",
            saved.fork_rollouts,
            expected.fork_rollouts
        );
    }
    if saved.fork_max_per_game != expected.fork_max_per_game {
        bail!(
            "arena: save {at} is for FORK_MAX_PER_GAME {}, not {}",
            saved.fork_max_per_game,
            expected.fork_max_per_game
        );
    }
    if saved.catalog != expected.catalog {
        bail!(
            "arena: save {at} is for catalog {}, not {}",
            saved.catalog,
            expected.catalog
        );
    }
    if saved.a_label != expected.a_label {
        bail!(
            "arena: save {at} is for candidate {}, not {}",
            saved.a_label,
            expected.a_label
        );
    }
    if saved.b_label != expected.b_label {
        bail!(
            "arena: save {at} is for control {}, not {}",
            saved.b_label,
            expected.b_label
        );
    }
    if saved.a_info != expected.a_info {
        bail!("arena: save {at} is for another candidate's info, not this one's");
    }
    if saved.b_info != expected.b_info {
        bail!("arena: save {at} is for another control's info, not this one's");
    }
    Ok(())
}

/// R4607000: the identity check: plays the first saved deal's trunk again and refuses the file unless
/// its hash and forks match; one game catches a rebuilt binary of another AI behind the same labels.
fn identity_check(game: &ArenaGame, probe: Probe, saved: &DealLine) -> anyhow::Result<()> {
    let (outcome, points, _) = play_game_probed(game, Some(probe))?;
    if outcome.hash != saved.hash {
        bail!(
            "arena: save: deal {}'s trunk hash is {}, not the saved {}",
            saved.deal,
            outcome.hash,
            saved.hash
        );
    }
    let same = points.len() == saved.forks.len()
        && points.iter().zip(saved.forks.iter()).all(|(point, fork)| {
            point.seat == fork.seat
                && point.at_move == fork.at_move
                && fork_key(&point.candidate) == fork_key(&fork.candidate)
                && fork_key(&point.control) == fork_key(&fork.control)
        });
    if !same {
        bail!(
            "arena: save: deal {}'s forks differ from the saved ones",
            saved.deal
        );
    }
    Ok(())
}

/// R4607000: the saved deals' edges in deal order, from the saved arms through `edge_of_slots`.
fn edges_of(lines: &[&DealLine]) -> Vec<ForkEdge> {
    let mut edges = Vec::new();
    for line in lines {
        for fork in 0..line.forks.len() {
            let arms = &line.arms[fork * FORK_ROLLOUTS * 2..(fork + 1) * FORK_ROLLOUTS * 2];
            edges.push(ForkEdge {
                deal: line.deal,
                edge: edge_of_slots(&arms.iter().map(|arm| arm.won).collect::<Vec<_>>()),
            });
        }
    }
    edges
}

/// R4607000: the tally and duel lines from the saved deals in deal order, as one uninterrupted run prints
/// them; the duel lines are the saved strings.
fn tally_from_lines(header: &SaveHeader, lines: &[&DealLine]) -> anyhow::Result<(String, Vec<String>)> {
    let edges = edges_of(lines);
    let rollouts = lines.iter().map(|line| line.rollouts).sum();
    let mut faults = Vec::new();
    for line in lines {
        faults.extend(line.probe_faults.iter().cloned());
    }
    for line in lines {
        for arm in &line.arms {
            if let Some(fault) = &arm.fault {
                faults.push(fault.clone());
            }
        }
    }
    let tally = fork_tally(
        &header.a_label,
        &header.b_label,
        lines.len(),
        &edges,
        rollouts,
        faults,
    );
    Ok((
        serde_json::to_string(&tally)?,
        lines.iter().map(|line| line.duel.clone()).collect(),
    ))
}

fn live_forks(line: &DealLine) -> usize {
    edges_of(&[line]).iter().filter(|edge| edge.edge != 0.0).count()
}

/// R4607000: the next save batch after `deals_done` deals with `decided` decided among them, as the
/// live screen stops: the first plays `initial_deals`, later ones only with `--extend`, none once
/// decided or capped. A deal holds `games_per_deal` games (one on the fork screen, two on a paired
/// deal screen). Returns the first deal and the deal count.
pub(crate) fn next_save_batch(
    deals_done: i32,
    decided: usize,
    extend: bool,
    initial_deals: i32,
    games_per_deal: i32,
) -> Option<(i32, i32)> {
    if deals_done == 0 {
        return Some((1, initial_deals));
    }
    if !extend {
        return None;
    }
    if screen_done(decided, deals_done * games_per_deal) {
        return None;
    }
    let len = ((SCREEN_MAX_GAMES - deals_done * games_per_deal) / games_per_deal).min(SCREEN_EXTEND_DEALS);
    if len <= 0 {
        return None;
    }
    Some((deals_done + 1, len))
}

/// R4607000: which deals a fork rerun plays next, as the uncut run decides.
fn save_plan(map: &BTreeMap<i32, DealLine>, extend: bool, initial_deals: i32) -> Option<i32> {
    plan_missing(
        |deal| map.contains_key(&deal),
        |upto| map.range(..=upto).map(|(_, line)| live_forks(line)).sum(),
        extend,
        initial_deals,
        1,
    )
}

/// R4607000: which deals a rerun plays next, as the uncut run decides: walks the batches, counting at
/// each boundary only the decided deals up to it. `Some(target)` is the first incomplete batch's
/// boundary; `None` a finished save.
pub(crate) fn plan_missing(
    mut contains: impl FnMut(i32) -> bool,
    mut decided_upto: impl FnMut(i32) -> usize,
    extend: bool,
    initial_deals: i32,
    games_per_deal: i32,
) -> Option<i32> {
    let mut target = initial_deals;
    loop {
        if !(1..=target).all(&mut contains) {
            return Some(target);
        }
        let (_, len) = next_save_batch(
            target,
            decided_upto(target),
            extend,
            initial_deals,
            games_per_deal,
        )?;
        target += len;
    }
}

/// R4607000: resumes a save file: refuses a foreign file by field name, replays nothing when it is
/// finished (R850001), else plays the first saved deal's trunk as an identity check and then only the
/// missing deals, in the batches the live screen would stop at.
pub(crate) fn resume_save(
    path: &Path,
    expected: &SaveHeader,
    base: &str,
    b: &Entrant,
    initial_deals: i32,
    extend: bool,
    make_probe: &(dyn Fn(&ArenaGame) -> anyhow::Result<Probe> + Sync),
) -> anyhow::Result<SaveReport> {
    let mut map: BTreeMap<i32, DealLine> = if path.exists() {
        let (header, lines) = split_save(path)?;
        check_header(&header, expected, path)?;
        let (map, torn) = load_save(path, &lines)?;
        if torn {
            heal_save(path, &header, &map)?;
        }
        map
    } else {
        create_save(path, expected)?;
        BTreeMap::new()
    };
    // R4607000: where the uncut run stands; a finished save plays nothing, not even the identity game.
    let Some(mut target) = save_plan(&map, extend, initial_deals) else {
        let (tally, duels) = tally_from_lines(expected, &map.values().collect::<Vec<_>>())?;
        return Ok(SaveReport { tally, duels });
    };
    if let Some(first) = map.keys().next().copied() {
        let mut game = trunk_setups(b, base, first, 1)?
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("arena: save: deal {first} has no setup"))?;
        game.self_budget = expected.budget;
        let saved = map[&first].clone();
        identity_check(&game, make_probe(&game)?, &saved)?;
    }
    loop {
        let missing: Vec<i32> = (1..=target).filter(|deal| !map.contains_key(deal)).collect();
        if !missing.is_empty() {
            // Each finished deal reaches the file at once, one writer at a time.
            let append = Mutex::new(());
            let played: Vec<(i32, DealLine)> = missing
                .par_iter()
                .map(|&deal| {
                    let mut game = trunk_setups(b, base, deal, 1)?
                        .into_iter()
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("arena: save: deal {deal} has no setup"))?;
                    game.self_budget = expected.budget;
                    let line = play_deal(&game, make_probe(&game)?)?;
                    let _guard = append
                        .lock()
                        .map_err(|_| anyhow::anyhow!("arena: save: the save writer is poisoned"))?;
                    append_save_line(path, &line)?;
                    Ok((deal, line))
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            for (deal, line) in played {
                map.insert(deal, line);
            }
        }
        match save_plan(&map, extend, initial_deals) {
            None => break,
            Some(next) => target = next,
        }
    }
    let (tally, duels) = tally_from_lines(expected, &map.values().collect::<Vec<_>>())?;
    Ok(SaveReport { tally, duels })
}

/// Trunk deal games `first..first+batch`, each once with the control on both seats and both record
/// labels the control's (R4397000).
fn trunk_setups(b: &Entrant, base: &str, first: i32, batch: i32) -> anyhow::Result<Vec<ArenaGame>> {
    (0..batch)
        .map(|i| {
            let n = first + i;
            game_setup(format!("{base}:{n}"), n, false, b, b, None)
        })
        .collect()
}

pub(crate) fn info_of(entrant: &Entrant) -> Option<AgentInfo> {
    Some(AgentInfo {
        generation: entrant.generation?,
        lane: entrant.lane.clone()?,
        shadow_ban: entrant.shadow_ban.clone(),
    })
}

/// Plays the trunk games in parallel, each with its own probe (R4397000); a candidate that cannot start
/// fails the run.
fn play_trunk(games: &[ArenaGame], candidate: &AgentSpec) -> anyhow::Result<Vec<TrunkPlayed>> {
    games
        .par_iter()
        .map(|game| {
            let probe = Probe::for_game(candidate, game.self_budget, game.n)?;
            play_game_probed(game, Some(probe))
        })
        .collect()
}

/// Runs the fork screen: the trunk, each fork's rollout pairs, and the tally closing the trunk duel
/// lines (R4397000). `--extend` plays on in 100-deal batches until `SCREEN_MIN_DECIDED` forks are live
/// or `SCREEN_MAX_GAMES` games are played; the stop counts live forks, never which way they went.
pub fn run(args: crate::arena::Args) -> anyhow::Result<()> {
    jackioh_cards::register_all();
    let Some(set) = args.set else {
        bail!("arena: --forks screens a seed set, so it needs --set improve-dev");
    };
    if args.paired {
        bail!("arena: --forks plays each deal once, so it takes no --paired");
    }
    if args.a_skill != AI_SKILL_MAX {
        bail!("arena: --forks probes the candidate's AI at full skill, so --a-skill stays 1");
    }
    let deals = args.games.unwrap_or(FORK_TRUNK_DEALS);
    if deals < 1 {
        bail!("arena: --games must be at least 1, not {deals}");
    }
    let base = set.base().to_string();
    let a = entrant_at(&args.a, args.a_skill)?;
    let b = entrant_at(&args.b, args.b_skill)?;
    // R4607000: with `--save` each finished deal is appended as it finishes and a rerun plays only the
    // missing deals. `--out` names no records file here: the save file is the record store.
    if let Some(save) = args.save.as_deref() {
        let expected = SaveHeader {
            v: FORK_SAVE_VERSION,
            screen: "fork".to_string(),
            set: set.base().to_string(),
            seed: String::new(),
            games: deals,
            extend: args.extend,
            paired: false,
            a_skill: args.a_skill,
            b_skill: args.b_skill,
            format: None,
            budget: AI_GATE_BUDGET,
            fork_rollouts: FORK_ROLLOUTS,
            fork_max_per_game: FORK_MAX_PER_GAME,
            catalog: jackioh_cards::catalog_version().to_string(),
            a_label: a.label.clone(),
            b_label: b.label.clone(),
            a_info: info_of(&a),
            b_info: info_of(&b),
        };
        let report = resume_save(save, &expected, &base, &b, deals, args.extend, &|game| {
            Probe::for_game(&args.a, game.self_budget, game.n)
        })?;
        let mut stdout = std::io::stdout().lock();
        for line in &report.duels {
            writeln!(stdout, "{line}")?;
        }
        writeln!(stdout, "{}", report.tally)?;
        writeln!(stdout, "{} deals in {}", report.duels.len(), save.display())?;
        return Ok(());
    }
    let mut trunk: Vec<ArenaOutcome> = Vec::new();
    let mut forks: Vec<(usize, ForkPoint)> = Vec::new();
    let mut faults: Vec<String> = Vec::new();
    let mut edges: Vec<ForkEdge> = Vec::new();
    let mut rollouts = 0usize;
    let mut games_done = 0i32;
    loop {
        let batch = if games_done == 0 {
            deals
        } else {
            (SCREEN_MAX_GAMES - games_done).min(SCREEN_EXTEND_DEALS)
        };
        if batch <= 0 {
            break;
        }
        let games = trunk_setups(&b, &base, games_done + 1, batch)?;
        let played = play_trunk(&games, &args.a)?;
        let batch_from = forks.len();
        for (outcome, points, probe_faults) in played {
            let index = trunk.len();
            trunk.push(outcome);
            faults.extend(probe_faults);
            for point in points {
                forks.push((index, point));
            }
        }
        let batch_jobs: Vec<(&ArenaOutcome, &ForkPoint)> = forks[batch_from..]
            .iter()
            .map(|(index, point)| (&trunk[*index], point))
            .collect();
        let (batch_edges, batch_faults, batch_rollouts) = play_forks(&batch_jobs)?;
        edges.extend(batch_edges);
        faults.extend(batch_faults);
        rollouts += batch_rollouts;
        games_done += batch;
        if !args.extend {
            break;
        }
        if screen_done(edges.iter().filter(|edge| edge.edge != 0.0).count(), games_done) {
            break;
        }
    }
    let tally = fork_tally(&a.label, &b.label, trunk.len(), &edges, rollouts, faults);
    write_duel_output(args.out.as_deref(), &trunk, &tally)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::{TEST_BUDGET, entrant};
    use jackioh_ai::AI_GATE_BUDGET;

    fn tally_of(jobs: &[(&ArenaOutcome, &ForkPoint)], games: usize) -> String {
        let (edges, faults, rollouts) = play_forks(jobs).unwrap();
        serde_json::to_string(&fork_tally("flip", "self", games, &edges, rollouts, faults)).unwrap()
    }

    fn trunk_game(seed: &str, n: i32) -> ArenaGame {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::SelfAi).unwrap();
        let mut game = game_setup(seed.to_string(), n, false, &control, &control, None).unwrap();
        game.self_budget = TEST_BUDGET;
        game
    }

    /// A trunk game whose control plays the random policy, for tests that read counts, not play.
    fn random_trunk_game(seed: &str, n: i32) -> ArenaGame {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::Random).unwrap();
        let mut game = game_setup(seed.to_string(), n, false, &control, &control, None).unwrap();
        game.self_budget = TEST_BUDGET;
        game
    }

    fn flip(_deal: i32, _at_move: usize, control: &ActionBody) -> Option<ActionBody> {
        Some(match control {
            ActionBody::EndTurn => ActionBody::Mulligan { keep: Vec::new() },
            _ => ActionBody::EndTurn,
        })
    }

    fn echo(_deal: i32, _at_move: usize, control: &ActionBody) -> Option<ActionBody> {
        Some(control.clone())
    }

    #[test]
    fn r4397000_self_against_self_finds_no_fork_and_reads_inconclusive() {
        let games = vec![trunk_game("r4397000-self:1", 1)];
        let played = play_trunk(&games, &AgentSpec::SelfAi).unwrap();
        assert_eq!(played.len(), 1);
        for (outcome, points, probe_faults) in &played {
            assert!(outcome.result.is_some(), "deal {}", outcome.game.n);
            assert!(points.is_empty(), "deal {}: {points:?}", outcome.game.n);
            assert!(probe_faults.is_empty(), "{probe_faults:?}");
        }
        let (edges, faults, rollouts) = play_forks(&[]).unwrap();
        assert!(edges.is_empty() && faults.is_empty() && rollouts == 0);
        let tally = fork_tally("self", "self", played.len(), &edges, rollouts, faults);
        assert_eq!(tally.forks, 0);
        assert_eq!(tally.live_forks, 0);
        assert_eq!(tally.inconclusive, Some(true));
        let json = serde_json::to_string(&tally).unwrap();
        assert!(json.contains("\"inconclusive\":true"), "{json}");
        assert!(json.contains("\"forks\":0"), "{json}");
    }

    #[test]
    fn r4397000_an_always_differing_candidate_forks_every_game_at_the_cap() {
        let games = vec![
            random_trunk_game("r4397000-cap:1", 1),
            random_trunk_game("r4397000-cap:2", 2),
        ];
        let played: Vec<(ArenaOutcome, Vec<ForkPoint>, Vec<String>)> = games
            .par_iter()
            .map(|game| {
                let probe = Probe::scripted(game.n, flip);
                play_game_probed(game, Some(probe)).unwrap()
            })
            .collect();
        let mut forks: Vec<(usize, ForkPoint)> = Vec::new();
        for (index, (outcome, points, probe_faults)) in played.iter().enumerate() {
            assert!(probe_faults.is_empty(), "{probe_faults:?}");
            assert_eq!(points.len(), FORK_MAX_PER_GAME, "deal {}", outcome.game.n);
            for (fork_no, point) in points.iter().enumerate() {
                assert_eq!((point.deal, point.fork_no), (outcome.game.n, fork_no + 1));
                assert_eq!(point.at_move, fork_no, "deal {}", point.deal);
            }
            for point in points {
                forks.push((index, point.clone()));
            }
        }
        assert_eq!(forks.len(), games.len() * FORK_MAX_PER_GAME);

        // The second fork: the first sits at move 0, with no prefix.
        let (index, fork) = &forks[1];
        assert!(
            fork.at_move >= 1,
            "the prefix check must compare a non-empty prefix"
        );
        let outcome = &played[*index].0;
        let (cand, ctl) = play_pair(outcome, fork, 1).unwrap();
        let (cand_again, ctl_again) = play_pair(outcome, fork, 1).unwrap();
        assert_eq!(cand.hash, cand_again.hash);
        assert_eq!(ctl.hash, ctl_again.hash);
        let prefix = &outcome.log[..fork.at_move];
        for arm in [&cand, &ctl] {
            assert_eq!(arm.log[..fork.at_move], prefix[..]);
            assert_eq!(arm.log[fork.at_move].nonce, format!("m{}", fork.at_move));
        }
        // A refused flip reads back as the trunk's replacement.
        assert_eq!(ctl.log[fork.at_move].body, fork.control.clone().unwrap());
        assert_ne!(fork_key(&fork.candidate), fork_key(&fork.control));
    }

    /// R4397000's one-fork tally matches on one and four threads; the control is random (#4462).
    #[test]
    fn r4397000_fork_tally_is_byte_identical_on_one_thread_and_on_four() {
        let games = vec![random_trunk_game("r4397000-tally:1", 1)];
        let played: Vec<(ArenaOutcome, Vec<ForkPoint>, Vec<String>)> = games
            .par_iter()
            .map(|game| {
                let probe = Probe::scripted(game.n, flip);
                play_game_probed(game, Some(probe)).unwrap()
            })
            .collect();
        let mut forks: Vec<(usize, ForkPoint)> = Vec::new();
        for (index, (outcome, points, probe_faults)) in played.iter().enumerate() {
            assert!(probe_faults.is_empty(), "{probe_faults:?}");
            assert_eq!(points.len(), FORK_MAX_PER_GAME, "deal {}", outcome.game.n);
            for point in points {
                forks.push((index, point.clone()));
            }
        }
        assert_eq!(forks.len(), games.len() * FORK_MAX_PER_GAME);

        // One fork shows the order does not follow completion (all four took 8 minutes, #4441).
        let (index, last) = &forks[FORK_MAX_PER_GAME - 1];
        let jobs: Vec<(&ArenaOutcome, &ForkPoint)> = vec![(&played[*index].0, last)];
        let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let expected = one.install(|| tally_of(&jobs, games.len()));
        assert!(!expected.is_empty());
        let played_rollouts = format!("\"rollouts\":{}", jobs.len() * FORK_ROLLOUTS * 2);
        assert!(expected.contains(&played_rollouts), "{expected}");
        assert_eq!(four.install(|| tally_of(&jobs, games.len())), expected);
    }

    #[test]
    fn r4397000_a_candidate_differing_once_finds_exactly_that_fork() {
        fn once(deal: i32, at_move: usize, control: &ActionBody) -> Option<ActionBody> {
            if (deal, at_move) == (1, 0) {
                flip(deal, at_move, control)
            } else {
                echo(deal, at_move, control)
            }
        }
        let games = vec![
            random_trunk_game("r4397000-once:1", 1),
            random_trunk_game("r4397000-once:2", 2),
        ];
        let mut found = Vec::new();
        for game in &games {
            let probe = Probe::scripted(game.n, once);
            let (outcome, points, probe_faults) = play_game_probed(game, Some(probe)).unwrap();
            assert!(probe_faults.is_empty(), "{probe_faults:?}");
            for point in points {
                found.push((outcome.log[0].player_id, point));
            }
        }
        assert_eq!(found.len(), 1, "{found:?}");
        let (first_seat, fork) = &found[0];
        assert_eq!((fork.deal, fork.at_move), (1, 0));
        assert_eq!(fork.seat, *first_seat);
        assert_eq!(fork.fork_no, 1);
        assert_ne!(fork_key(&fork.candidate), fork_key(&fork.control));
    }

    #[test]
    fn r4397000_a_rollout_fallback_is_counted_and_named() {
        fn once(deal: i32, at_move: usize, control: &ActionBody) -> Option<ActionBody> {
            if (deal, at_move) == (1, 0) {
                flip(deal, at_move, control)
            } else {
                echo(deal, at_move, control)
            }
        }
        let game = trunk_game("r4397000-starved:1", 1);
        let probe = Probe::scripted(game.n, once);
        let (mut outcome, points, _) = play_game_probed(&game, Some(probe)).unwrap();
        assert_eq!(points.len(), 1);
        let fork = points.into_iter().next().unwrap();
        // Starved as `r1489000_a_self_seat_starved_of_budget_counts_its_fallbacks_in_the_outcome` does:
        // both arms fault, neither wins.
        outcome.game.self_budget = SearchBudget {
            nodes: 0,
            lethal_nodes: 0,
            ..AI_GATE_BUDGET
        };
        let (cand, ctl) = play_pair(&outcome, &fork, 1).unwrap();
        for (arm, done) in [("cand", &cand), ("ctl", &ctl)] {
            let fault = done
                .fault
                .as_ref()
                .unwrap_or_else(|| panic!("{arm} has no fault"));
            assert!(
                fault.starts_with(&format!("deal 1 fork 1 pair 1 {arm}: ")),
                "{fault}"
            );
            assert!(!done.won, "{arm} won despite its fault");
        }
    }

    #[test]
    fn r4397000_fork_edge_averages_a_deals_forks_first() {
        // Each deal is meaned first (not +0.625).
        let edges = vec![
            ForkEdge { deal: 1, edge: 1.0 },
            ForkEdge { deal: 1, edge: 1.0 },
            ForkEdge { deal: 2, edge: 0.5 },
            ForkEdge { deal: 3, edge: 0.0 },
        ];
        let tally = fork_tally("flip", "self", 2, &edges, 64, Vec::new());
        assert_eq!((tally.forks, tally.live_forks), (4, 3));
        assert_eq!(tally.forks_per_game, 2.0);
        assert_eq!(tally.rollouts, 64);
        assert_eq!(tally.fork_edge, 0.5);
        assert_eq!(tally.inconclusive, Some(true));
        let (edge, low, high) = paired_interval(&[1.0, 0.5, 0.0]);
        assert_eq!(
            (tally.fork_edge_low, tally.fork_edge_high),
            (round_share(low), round_share(high))
        );
        assert_eq!(edge, 0.5);
    }

    #[test]
    fn r4397000_extend_plays_on_until_live_forks() {
        assert!(screen_done(SCREEN_MIN_DECIDED, FORK_TRUNK_DEALS));
        assert!(!screen_done(SCREEN_MIN_DECIDED - 1, FORK_TRUNK_DEALS));
        assert!(screen_done(0, SCREEN_MAX_GAMES));
        assert!(!screen_done(0, SCREEN_MAX_GAMES - 2));
    }

    fn save_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("jackioh-fork-save-{}-{name}.jsonl", std::process::id()))
    }

    fn late_fork(deal: i32, at_move: usize, control: &ActionBody) -> Option<ActionBody> {
        if (deal, at_move) == (deal, 1) {
            flip(deal, at_move, control)
        } else {
            Some(control.clone())
        }
    }

    fn other_fork(deal: i32, at_move: usize, control: &ActionBody) -> Option<ActionBody> {
        if at_move == 0 {
            flip(deal, at_move, control)
        } else {
            Some(control.clone())
        }
    }

    fn test_header(games: i32) -> SaveHeader {
        let own = crate::agent::own_info();
        SaveHeader {
            v: FORK_SAVE_VERSION,
            screen: "fork".to_string(),
            set: "r4607000-dev".to_string(),
            seed: String::new(),
            games,
            extend: false,
            paired: false,
            a_skill: AI_SKILL_MAX,
            b_skill: AI_SKILL_MAX,
            format: None,
            budget: TEST_BUDGET,
            fork_rollouts: FORK_ROLLOUTS,
            fork_max_per_game: FORK_MAX_PER_GAME,
            catalog: jackioh_cards::catalog_version().to_string(),
            a_label: "self".to_string(),
            b_label: "self".to_string(),
            a_info: Some(own.clone()),
            b_info: Some(own),
        }
    }

    fn write_save(path: &std::path::Path, header: &SaveHeader, lines: &[DealLine]) {
        let mut text = serde_json::to_string(header).unwrap();
        text.push('\n');
        for line in lines {
            text.push_str(&serde_json::to_string(line).unwrap());
            text.push('\n');
        }
        std::fs::write(path, text).unwrap();
    }

    fn read_lines(path: &std::path::Path) -> Vec<DealLine> {
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .skip(1)
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn scripted_factory(
        calls: &std::sync::atomic::AtomicUsize,
        answered: ScriptedAnswer,
    ) -> impl Fn(&ArenaGame) -> anyhow::Result<Probe> + Sync + '_ {
        move |game: &ArenaGame| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(Probe::scripted(game.n, answered))
        }
    }

    fn line_without_duel(line: &DealLine) -> serde_json::Value {
        let mut value = serde_json::to_value(line).unwrap();
        value.as_object_mut().unwrap().remove("duel");
        value
    }

    /// A finished deal line without playing: one fork with `cand` candidate-arm and `ctl` control-arm
    /// wins; opaque duel line and hash.
    fn hand_line(deal: i32, cand: usize, ctl: usize) -> DealLine {
        let mut arms = Vec::with_capacity(FORK_ROLLOUTS * 2);
        for pair in 0..FORK_ROLLOUTS {
            arms.push(SavedArm {
                won: pair < cand,
                fault: None,
            });
            arms.push(SavedArm {
                won: pair < ctl,
                fault: None,
            });
        }
        DealLine {
            deal,
            duel: format!("duel {deal}"),
            record: None,
            hash: format!("hash{deal}"),
            forks: vec![SavedFork {
                seat: PlayerId::P1,
                at_move: 1,
                candidate: None,
                control: None,
            }],
            probe_faults: Vec::new(),
            arms,
            rollouts: FORK_ROLLOUTS * 2,
        }
    }

    /// R4607000: a deal line from the trunk game alone, each fork holding `FORK_ROLLOUTS * 2` placeholder
    /// arms (the count `load_save` checks).
    fn trunk_only_line(game: &ArenaGame, answered: ScriptedAnswer) -> DealLine {
        let (outcome, points, probe_faults) =
            play_game_probed(game, Some(Probe::scripted(game.n, answered))).unwrap();
        DealLine {
            deal: game.n,
            duel: format!("duel {}", game.n),
            record: None,
            hash: outcome.hash.clone(),
            forks: points
                .iter()
                .map(|point| SavedFork {
                    seat: point.seat,
                    at_move: point.at_move,
                    candidate: point.candidate.clone(),
                    control: point.control.clone(),
                })
                .collect(),
            probe_faults,
            arms: vec![
                SavedArm {
                    won: false,
                    fault: None
                };
                points.len() * FORK_ROLLOUTS * 2
            ],
            rollouts: 0,
        }
    }

    /// R4607000's saved-lines tally matches the live tally; no game is played here.
    #[test]
    fn r4607000_a_hand_written_save_reprints_its_tally_without_playing() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::SelfAi).unwrap();
        let header = test_header(2);
        let base = "r4607000-hand";
        let path = save_path("hand");
        let _ = std::fs::remove_file(&path);

        let lines = vec![hand_line(1, 6, 2), hand_line(2, 0, 0)];
        write_save(&path, &header, &lines);
        let file = std::fs::read(&path).unwrap();

        let calls = std::sync::atomic::AtomicUsize::new(0);
        let report = resume_save(
            &path,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&calls, late_fork),
        )
        .unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(report.duels, vec!["duel 1".to_string(), "duel 2".to_string()]);
        let refs: Vec<&DealLine> = lines.iter().collect();
        let expected = serde_json::to_string(&fork_tally(
            "self",
            "self",
            2,
            &edges_of(&refs),
            lines.iter().map(|line| line.rollouts).sum(),
            Vec::new(),
        ))
        .unwrap();
        assert_eq!(report.tally, expected);
        assert!(report.tally.contains("\"forks\":2"), "{}", report.tally);
        assert!(report.tally.contains("\"forkEdge\":0.25"), "{}", report.tally);
        assert!(report.tally.contains("\"rollouts\":32"), "{}", report.tally);
        assert_eq!(std::fs::read(&path).unwrap(), file);

        let _ = std::fs::remove_file(&path);
    }

    /// R4607000: a fork save written before the deal screen took `--save` names no screen and
    /// still reads as a fork screen's, the deal fields at their defaults; no fixture changes.
    #[test]
    fn r4607000_a_header_without_a_screen_reads_as_fork() {
        let header = test_header(2);
        let mut old = serde_json::to_value(&header).unwrap();
        for field in ["screen", "seed", "paired", "aSkill", "bSkill", "format"] {
            old.as_object_mut().unwrap().remove(field);
        }
        let read: SaveHeader = serde_json::from_value(old).unwrap();
        assert_eq!(read, header);
    }

    /// A base with short rollouts whose deals each fork once (#9026).
    const SHORT_ROLLOUT_BASE: &str = "r4607000-cut-51";

    /// R4607000's tally over a cut file resumed; the control is random (#4690).
    #[test]
    fn r4607000_resume_after_cut_prints_the_same_tally() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::Random).unwrap();
        let header = test_header(2);
        let base = SHORT_ROLLOUT_BASE;
        let full = save_path("cut-full");
        let cut = save_path("cut-cut");
        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&cut);

        let fresh_calls = std::sync::atomic::AtomicUsize::new(0);
        let report = resume_save(
            &full,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&fresh_calls, late_fork),
        )
        .unwrap();
        assert_eq!(fresh_calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        let full_lines = read_lines(&full);
        assert_eq!(full_lines.len(), 2);
        for line in &full_lines {
            assert_eq!(line.forks.len(), 1, "deal {}", line.deal);
        }

        let text = std::fs::read_to_string(&full).unwrap();
        let mut kept = text.lines().take(2).collect::<Vec<_>>().join("\n");
        kept.push('\n');
        std::fs::write(&cut, &kept).unwrap();
        let resume_calls = std::sync::atomic::AtomicUsize::new(0);
        let resumed = resume_save(
            &cut,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&resume_calls, late_fork),
        )
        .unwrap();
        assert_eq!(resume_calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(resumed.tally, report.tally);
        let cut_lines = read_lines(&cut);
        assert_eq!(cut_lines.len(), 2);
        for (cut_line, full_line) in cut_lines.iter().zip(full_lines.iter()) {
            assert_eq!(cut_line.deal, full_line.deal);
            assert_eq!(line_without_duel(cut_line), line_without_duel(full_line));
        }

        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&cut);
    }

    /// R4607000 drops a torn tail and heals the file; no game is played here.
    #[test]
    fn r4607000_a_hand_written_torn_tail_is_dropped_and_reprinted() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::SelfAi).unwrap();
        let header = test_header(1);
        let base = "r4607000-hand-torn";
        let path = save_path("hand-torn");
        let _ = std::fs::remove_file(&path);

        write_save(&path, &header, &[hand_line(1, 6, 2)]);
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str("{\"deal\":1,\"duel\":\"torn");
        std::fs::write(&path, &text).unwrap();

        let calls = std::sync::atomic::AtomicUsize::new(0);
        let report = resume_save(
            &path,
            &header,
            base,
            &control,
            1,
            false,
            &scripted_factory(&calls, late_fork),
        )
        .unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(report.duels, vec!["duel 1".to_string()]);
        assert!(report.tally.contains("\"forks\":1"), "{}", report.tally);
        assert!(report.tally.contains("\"forkEdge\":0.5"), "{}", report.tally);
        let healed = read_lines(&path);
        assert_eq!(healed.len(), 1);
        assert_eq!(
            line_without_duel(&healed[0]),
            line_without_duel(&hand_line(1, 6, 2))
        );

        let _ = std::fs::remove_file(&path);
    }

    /// R4607000's torn tail replayed; the control is random (#4690).
    #[test]
    fn r4607000_a_torn_last_line_is_played_again() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::Random).unwrap();
        let header = test_header(2);
        let base = SHORT_ROLLOUT_BASE;
        let full = save_path("torn-full");
        let torn = save_path("torn-torn");
        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&torn);

        let fresh_calls = std::sync::atomic::AtomicUsize::new(0);
        let report = resume_save(
            &full,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&fresh_calls, late_fork),
        )
        .unwrap();
        let text = std::fs::read_to_string(&full).unwrap();
        let kept: Vec<&str> = text.lines().collect();
        assert_eq!(kept.len(), 3);
        let mut torn_text = kept[..2].join("\n");
        torn_text.push('\n');
        torn_text.push_str(&kept[2][..kept[2].len().min(20)]);
        std::fs::write(&torn, &torn_text).unwrap();

        let resume_calls = std::sync::atomic::AtomicUsize::new(0);
        let resumed = resume_save(
            &torn,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&resume_calls, late_fork),
        )
        .unwrap();
        assert_eq!(resume_calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(resumed.tally, report.tally);
        let torn_lines = read_lines(&torn);
        assert_eq!(torn_lines.len(), 2);
        for (torn_line, full_line) in torn_lines.iter().zip(read_lines(&full).iter()) {
            assert_eq!(torn_line.deal, full_line.deal);
            assert_eq!(line_without_duel(torn_line), line_without_duel(full_line));
        }

        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&torn);
    }

    /// R4607000: how long deal 2 waits for deal 1's line before calling the save broken (deal 1 takes
    /// about a minute on a small runner).
    const PARTIAL_DEAL_BOUND_SECS: u64 = 1200;

    #[test]
    fn r4607000_a_deal_finished_before_a_batch_error_stays_in_the_file() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::SelfAi).unwrap();
        let header = test_header(2);
        let base = "r4607000-partial";
        let path = save_path("partial");
        let _ = std::fs::remove_file(&path);

        // Deal 2's probe fails once deal 1's line is in the file. The batch runs on its own pool: on
        // rayon's global pool deal 1 could sit unstarted until the bound (staging's super run 45477694511).
        let deals = rayon::ThreadPoolBuilder::new().num_threads(2).build().unwrap();
        let refused = deals.install(|| {
            resume_save(&path, &header, base, &control, 2, false, &|game: &ArenaGame| {
                if game.n == 2 {
                    let deadline =
                        std::time::Instant::now() + std::time::Duration::from_secs(PARTIAL_DEAL_BOUND_SECS);
                    loop {
                        let text = std::fs::read_to_string(&path).unwrap_or_default();
                        if text.lines().count() >= 2 {
                            break;
                        }
                        assert!(
                            std::time::Instant::now() < deadline,
                            "deal 1 never reached the file"
                        );
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    anyhow::bail!("r4607000-partial: deal 2 fails");
                }
                Ok(Probe::scripted(game.n, echo))
            })
            .unwrap_err()
        });
        assert!(refused.to_string().contains("deal 2 fails"), "{refused}");
        let lines = read_lines(&path);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].deal, 1);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r4607000_resume_refuses_a_changed_header_before_any_game() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::SelfAi).unwrap();
        let header = test_header(1);
        let base = "r4607000-refuse";
        let path = save_path("refuse");
        let _ = std::fs::remove_file(&path);

        write_save(&path, &header, &[hand_line(1, 6, 2)]);
        let file = std::fs::read(&path).unwrap();
        assert_eq!(read_lines(&path).len(), 1);

        let own = crate::agent::own_info();
        let mut other_info = own.clone();
        other_info.generation += 1;
        let mut mutated: Vec<(SaveHeader, &str)> = Vec::new();
        let mut header = header.clone();
        header.screen = "deal".to_string();
        mutated.push((header.clone(), "screen"));
        header = test_header(1);
        header.v += 1;
        mutated.push((header.clone(), "version"));
        header = test_header(1);
        header.set = "other-set".to_string();
        mutated.push((header.clone(), "set"));
        header = test_header(1);
        header.seed = "other-seed".to_string();
        mutated.push((header.clone(), "seed"));
        header = test_header(1);
        header.games = 99;
        mutated.push((header.clone(), "--games"));
        header = test_header(1);
        header.extend = true;
        mutated.push((header.clone(), "--extend"));
        header = test_header(1);
        header.paired = true;
        mutated.push((header.clone(), "--paired"));
        header = test_header(1);
        header.a_skill = 0.5;
        mutated.push((header.clone(), "--a-skill"));
        header = test_header(1);
        header.b_skill = 0.5;
        mutated.push((header.clone(), "--b-skill"));
        header = test_header(1);
        header.format = Format::ALL.first().copied();
        mutated.push((header.clone(), "format"));
        header = test_header(1);
        header.budget = SearchBudget {
            nodes: TEST_BUDGET.nodes + 1,
            ..TEST_BUDGET
        };
        mutated.push((header.clone(), "budget"));
        header = test_header(1);
        header.fork_rollouts = FORK_ROLLOUTS + 1;
        mutated.push((header.clone(), "FORK_ROLLOUTS"));
        header = test_header(1);
        header.fork_max_per_game = FORK_MAX_PER_GAME + 1;
        mutated.push((header.clone(), "FORK_MAX_PER_GAME"));
        header = test_header(1);
        header.catalog = "0.0.0-test".to_string();
        mutated.push((header.clone(), "catalog"));
        header = test_header(1);
        header.a_label = "other".to_string();
        mutated.push((header.clone(), "candidate"));
        header = test_header(1);
        header.b_label = "other".to_string();
        mutated.push((header.clone(), "control"));
        header = test_header(1);
        header.a_info = Some(other_info.clone());
        mutated.push((header.clone(), "candidate"));
        header = test_header(1);
        header.b_info = Some(other_info.clone());
        mutated.push((header.clone(), "control"));
        for (saved, field) in mutated {
            write_save(&path, &saved, &read_lines(&path));
            let before = std::fs::read(&path).unwrap();
            let calls = std::sync::atomic::AtomicUsize::new(0);
            let refused = resume_save(
                &path,
                &test_header(1),
                base,
                &control,
                1,
                false,
                &scripted_factory(&calls, late_fork),
            )
            .unwrap_err();
            assert!(refused.to_string().contains(field), "{field}: {refused}");
            assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
            assert_eq!(std::fs::read(&path).unwrap(), before);
            write_save(&path, &test_header(1), &read_lines(&path));
        }
        assert_eq!(std::fs::read(&path).unwrap(), file);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r4607000_a_different_candidate_fails_the_identity_game() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::Random).unwrap();
        // Two deals, only the first saved: not finished, so the resume runs the identity game.
        let header = test_header(2);
        let base = "r4607000-identity";
        let path = save_path("identity");
        let _ = std::fs::remove_file(&path);

        let game = random_trunk_game(&format!("{base}:1"), 1);
        let line = trunk_only_line(&game, late_fork);
        assert_eq!(line.forks.len(), 1, "deal {}", line.deal);
        write_save(&path, &header, &[line]);

        // Another candidate move: one trunk game, then the file is refused for its forks.
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let refused = resume_save(
            &path,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&calls, other_fork),
        )
        .unwrap_err();
        assert!(refused.to_string().contains("forks"), "{refused}");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r4607000_a_rebuilt_trunk_fails_the_identity_game() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::Random).unwrap();
        // Two deals, only the first saved: not finished, so the resume runs the identity game.
        let header = test_header(2);
        let base = "r4607000-rebuilt";
        let path = save_path("rebuilt");
        let _ = std::fs::remove_file(&path);

        let game = random_trunk_game(&format!("{base}:1"), 1);
        let line = trunk_only_line(&game, late_fork);
        assert_eq!(line.forks.len(), 1, "deal {}", line.deal);
        write_save(&path, &header, &[line]);

        // Another seed base: one trunk game, then the file is refused for its trunk hash.
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let refused = resume_save(
            &path,
            &header,
            "r4607000-rebuilt-elsewhere",
            &control,
            2,
            false,
            &scripted_factory(&calls, late_fork),
        )
        .unwrap_err();
        assert!(refused.to_string().contains("trunk hash"), "{refused}");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r4607000_a_finished_save_plays_nothing_and_reprints_its_tally() {
        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::Random).unwrap();
        let header = test_header(2);
        let base = "r4607000-finished";
        let path = save_path("finished");
        let _ = std::fs::remove_file(&path);

        let fresh_calls = std::sync::atomic::AtomicUsize::new(0);
        let report = resume_save(
            &path,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&fresh_calls, echo),
        )
        .unwrap();
        let file = std::fs::read(&path).unwrap();
        let lines = read_lines(&path);
        assert_eq!(lines.len(), 2);
        assert!(
            lines
                .iter()
                .all(|line| line.forks.is_empty() && line.arms.is_empty()),
            "{lines:?}"
        );

        let calls = std::sync::atomic::AtomicUsize::new(0);
        let again = resume_save(
            &path,
            &header,
            base,
            &control,
            2,
            false,
            &scripted_factory(&calls, echo),
        )
        .unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(again.tally, report.tally);
        assert_eq!(again.duels, report.duels);
        assert_eq!(std::fs::read(&path).unwrap(), file);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r4607000_extend_counts_saved_and_new_live_forks_together() {
        // The fork screen's deal is one trunk game.
        assert_eq!(next_save_batch(0, 0, false, 200, 1), Some((1, 200)));
        assert_eq!(next_save_batch(200, 19, true, 200, 1), Some((201, 100)));
        assert_eq!(next_save_batch(200, 20, true, 200, 1), None);
        assert_eq!(next_save_batch(200, 0, false, 200, 1), None);
        assert_eq!(next_save_batch(1990, 0, true, 200, 1), Some((1991, 10)));
        assert_eq!(next_save_batch(2000, 0, true, 200, 1), None);
    }

    fn hand_map(deals: impl IntoIterator<Item = i32>, live: impl Fn(i32) -> bool) -> BTreeMap<i32, DealLine> {
        deals
            .into_iter()
            .map(|deal| (deal, hand_line(deal, usize::from(live(deal)), 0)))
            .collect()
    }

    #[test]
    fn r4607000_a_cut_inside_an_extended_batch_plays_the_rest_of_it() {
        // Deals 1-200 hold 18 live forks, so the screen extends; the cut batch's 15 deals hold 2 more.
        let mut map = hand_map(1..=215, |deal| deal <= 18 || deal == 201 || deal == 202);
        assert_eq!(save_plan(&map, true, 200), Some(300));
        map.extend(hand_map(216..=300, |_| false));
        assert_eq!(save_plan(&map, true, 200), None);
        let cut = hand_map(1..=215, |deal| deal <= 18 || deal == 201 || deal == 202);
        assert_eq!(save_plan(&cut, false, 200), None);
    }

    #[test]
    fn r4607000_a_cut_batch_without_live_forks_plans_as_before() {
        let mut map = hand_map(1..=215, |deal| deal <= 18);
        assert_eq!(save_plan(&map, true, 200), Some(300));
        map.extend(hand_map(216..=300, |_| false));
        assert_eq!(save_plan(&map, true, 200), Some(400));
        assert_eq!(save_plan(&BTreeMap::new(), true, 200), Some(200));
        assert_eq!(save_plan(&hand_map(1..=199, |_| false), true, 200), Some(200));
        assert_eq!(save_plan(&hand_map(1..=200, |deal| deal <= 20), true, 200), None);
        assert_eq!(save_plan(&hand_map(1..=200, |_| false), false, 200), None);
        assert_eq!(save_plan(&hand_map(1..=150, |_| false), false, 200), Some(200));
    }

    #[test]
    fn r4607000_a_save_stopped_at_the_cap_plays_no_game() {
        assert_eq!(save_plan(&hand_map(1..=1999, |_| false), true, 200), Some(2000));
        assert_eq!(save_plan(&hand_map(1..=2000, |_| false), true, 200), None);

        jackioh_cards::register_all();
        let control = entrant(&AgentSpec::SelfAi).unwrap();
        let mut header = test_header(200);
        header.extend = true;
        let base = "r4607000-capped";
        let path = save_path("capped");
        let _ = std::fs::remove_file(&path);
        let lines: Vec<DealLine> = (1..=2000).map(|deal| hand_line(deal, 0, 0)).collect();
        write_save(&path, &header, &lines);
        let file = std::fs::read(&path).unwrap();

        let calls = std::sync::atomic::AtomicUsize::new(0);
        let report = resume_save(
            &path,
            &header,
            base,
            &control,
            200,
            true,
            &scripted_factory(&calls, late_fork),
        )
        .unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(report.duels.len(), 2000);
        assert!(report.tally.contains("\"forks\":2000"), "{}", report.tally);
        assert_eq!(std::fs::read(&path).unwrap(), file);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r4397000_forks_needs_a_seed_set_full_skill_and_no_paired() {
        let args = |set: Option<crate::arena::SeedSet>, paired: bool, skill: f64| crate::arena::Args {
            a: AgentSpec::SelfAi,
            b: AgentSpec::Random,
            games: None,
            seed: None,
            set,
            format: None,
            paired,
            extend: false,
            forks: true,
            save: None,
            out: None,
            a_skill: skill,
            b_skill: AI_SKILL_MAX,
        };
        let refused = run(args(None, false, AI_SKILL_MAX)).unwrap_err();
        assert!(refused.to_string().contains("--set improve-dev"), "{refused}");
        let set = Some(crate::arena::SeedSet::ImproveDev);
        let refused = run(args(set, true, AI_SKILL_MAX)).unwrap_err();
        assert!(refused.to_string().contains("--paired"), "{refused}");
        let refused = run(args(set, false, 0.5)).unwrap_err();
        assert!(refused.to_string().contains("--a-skill"), "{refused}");
    }
}
