//! `cargo jackioh fuzz --duos [--seeds N] [--from S]` (#936 S5, B25): random-policy Duos games, each held
//! to the gate's assertions as a Duos game can meet them:
//!
//!   1. NO THROW: nothing raises, and `duos_reduce` accepts every action `duos_legal_actions` offered.
//!   2. TERMINATION: the game ends (a pool emptied, a duel's own ending, or R2's turn cap) inside a
//!      bounded number of actions. The policy never concedes (R84); the endings channel does.
//!   3. REPLAY EQUALITY: `duos_fold` of `(options, log)` refuses nothing and reaches the live hash. A game's end is
//!      played once, from the restored checkpoint (#9389).
//!   4. PROBES (#1386): every `PROBE_GATE_STRIDE`-th state, unlogged forged actions, each owed a refusal
//!      with no events and the state as it was: a round nonce a duel applied (§13.3), a wrong seat, a
//!      malformed answer (#1574), a blocked action on an open prompt (#2829), an impossible choice
//!      (#1694) and a wrapper-refused body (#1695). A seat's own nonces dedupe (§9.3, §13.9).
//!   5. LISTED (I14, R7358000): at setup and every `I14_GATE_STRIDE`-th state, each seat's listed actions (up
//!      to `I14_ACTION_CAP`) reduced on a copy, never logged, each owed acceptance and a branch the
//!      invariants hold (`DuosInvariantMonitor::listed`), as the 1v1 waves hold theirs.
//!   6. UNLISTED (I8, §10.7): at setup and every `I8_GATE_STRIDE`-th state, each seat's forged `Duel`
//!      bodies reduced on a copy, each owed a refusal unless listed (`DuosInvariantMonitor::unlisted`).
//!
//! A seed fixes the game: its setup rotates as a co-op match is made (§13.7, #1573), some seats on a dealt
//! deck (R433), the four decks one seeded shuffle of `FUZZ_POOL` at each seat's size (R184), the policy's
//! draws from streams outside the state. On `ENDINGS_SHARE` of seeds a game also takes the endings channel
//! (#1572, `duos_endings_action`).
//!
//! # Forced cards (#4369)
//!
//! `--cards` deals the named cards into all four seats' decks of every seed, through `golden.rs` as the 1v1
//! waves force (`Forcing::deal_duos`); a wave without it deals the decks it always dealt. The pull
//! request's gate plays a bounded changed-Duos rotation after the 1v1 changed-cards wave, with its own
//! summary and coverage lines.

use std::panic::{self, AssertUnwindSafe};
use std::time::Instant;

use anyhow::bail;
use indexmap::{IndexMap, IndexSet};
use jackioh_cards::register_all;
use jackioh_engine::subsystems::AI_SKIPPED_ACTIONS;
#[cfg(test)]
use jackioh_engine::testkit::I14_GATE_STRIDE;
use jackioh_engine::testkit::{
    DuosInvariantMonitor, create_duos_invariant_monitor, malformed_actions, malformed_answers,
    preview_every_set, prompt_blocked_action,
};
use jackioh_engine::{
    AI_DIFFICULTY, AI_END_TURN_PROBABILITY, AI_PLAYOUT_STEP_CAP, ActionBody, DECK_SIZE, DUOS_DUELS,
    DUOS_HUMAN_TEAM, DUOS_NONCE_PREFIX, DUOS_REASON_CEILING, DUOS_REASON_CONCEDE, DUOS_REASON_DUEL_RESULT,
    DUOS_REASON_POOL_EMPTIED, DUOS_REASON_TURN_CAP, DUOS_REASON_VOIDED, DUOS_SEATS, Difficulty, DuosAction,
    DuosActionBody, DuosCreateOptions, DuosDecks, DuosEvent, DuosHandicaps, DuosReduceResult,
    DuosReplayInput, DuosSeat, DuosState, GameEvent, HUMAN_HANDICAP, PerTeam, Rng, TURN_CAP_PLAYER_TURNS,
    duos_ai_team, duos_begin, duos_create, duos_fold, duos_hash, duos_legal_actions, duos_reduce,
    duos_seats_to_act,
};

use crate::agent::panic_message;
use crate::fuzz::StepTrace;
use crate::fuzz::{
    CHECKPOINT_TIME_BOUND_MS, COVERAGE_SHOWN, CheckpointStart, DUOS_GROWTH_EVENTS_BOUND,
    DUOS_GROWTH_INSTANCES_BOUND, DUOS_GROWTH_NUMBER_BOUND, ENDINGS_ACT_CHANCE, ENDINGS_ANSWER_CHANCE,
    ENDINGS_SHARE, FUZZ_POOL, Forcing, Heaviest, Heavy, MALFORMED_ACTION_PROBE, MALFORMED_ANSWER_PROBE,
    MEASURES, PROMPT_OPEN_PROBE, REUSED_NONCE_PROBE, Strides, WRONG_SEAT_PROBE, blank_message,
    checkpoint_step, duos_acting_card, duos_growth_breach, duos_heaviest_lines, join_state_diff, round_trip,
    state_paused, verify_round_trip, weigh_duos,
};

/// B25: the seeds `cargo jackioh fuzz --duos` plays when `--seeds` is not given.
pub const DUOS_WAVE_SEEDS: u32 = 200;

/// The seeds this crate's own test plays.
pub const DUOS_SWEEP_SEEDS: u32 = 3;

/// The endings a random-policy Duos game can reach (the policy never concedes, R84), a Glitch that voids
/// the game (R679) among them.
const DUOS_TERMINAL_REASONS: &[&str] = &[
    DUOS_REASON_POOL_EMPTIED,
    DUOS_REASON_DUEL_RESULT,
    DUOS_REASON_TURN_CAP,
    DUOS_REASON_VOIDED,
];

/// The endings only the endings channel reaches (#1572): a team's concede (B11) and the server's
/// ceiling (R79).
const DUOS_ENDINGS_REASONS: &[&str] = &[DUOS_REASON_CONCEDE, DUOS_REASON_CEILING];

/// Per step, in a game that takes the endings channel: the chance a seat concedes (B11).
pub const DUOS_ENDINGS_CONCEDE_CHANCE: f64 = 0.004;

/// Per step, in a game that takes the endings channel: the chance the server's ceiling ends it (R79).
pub const DUOS_ENDINGS_CEILING_CHANCE: f64 = 0.0015;

/// Plays the Duos wave from seed `from` and prints its numbers; fails (exit 1) when a seed failed.
pub fn run(from: u32, seeds: Option<u32>, json: bool, forcing: &Forcing) -> anyhow::Result<()> {
    let ran = duos_wave_size(seeds);
    let outcomes = play_duos_wave(from, ran, forcing);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&wave_json(from, ran, &outcomes, forcing))?
        );
    } else {
        println!("{}", summary(from, ran, &outcomes, forcing));
    }
    let failures = failure_lines(&outcomes, forcing);
    if !failures.is_empty() {
        if !json {
            println!("{}", failures.join("\n"));
        }
        bail!("fuzz-duos: {} of {ran} seed(s) failed", failures.len());
    }
    Ok(())
}

/// `--seeds N`, else DUOS_WAVE_SEEDS (DUOS_SWEEP_SEEDS under `cargo test`).
fn duos_wave_size(raw: Option<u32>) -> u32 {
    match raw {
        Some(parsed) if parsed >= 1 => parsed,
        _ => {
            if cfg!(test) {
                DUOS_SWEEP_SEEDS
            } else {
                DUOS_WAVE_SEEDS
            }
        }
    }
}

/// `duos_decks_for_handicaps` with no handicap: the decks `cargo test`'s co-op games deal.
#[cfg(test)]
pub fn duos_decks_for_seed(seed: u32) -> DuosDecks {
    duos_decks_for_handicaps(seed, &DuosHandicaps::default())
}

/// Who plays team B in a seed's game: the AI team at a tier, as a co-op match sets it up (§13.7), its rules
/// `duos_ai_team(tier)` and each seat's handicap `AI_DIFFICULTY[tier]` (Easy is the humans' rules and
/// resources); or (R3731002) a 2v2's two people, on `DUOS_HUMAN_TEAM` with no handicap. The fuzz plays
/// every seat by the random policy either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DuosTeamBSetup {
    Ai(Difficulty),
    People,
}

/// What the seeds rotate team B through (#1573, R3731002): the AI team at each tier, then people.
const DUOS_FUZZ_TEAM_B: [DuosTeamBSetup; 4] = [
    DuosTeamBSetup::Ai(Difficulty::Easy),
    DuosTeamBSetup::Ai(Difficulty::Medium),
    DuosTeamBSetup::Ai(Difficulty::Hard),
    DuosTeamBSetup::People,
];

/// The seats whose deck a seed deals rather than builds (R433), rotating (#1573): none; A1's; A2's and
/// B1's (a seat of each duel and team, so `create_duel` maps a team B seat to its duel's `p2`); both human
/// seats', as a match of two All Random players has it.
const DUOS_DEALT_SEATS: [&[DuosSeat]; 4] = [
    &[],
    &[DuosSeat::A1],
    &[DuosSeat::A2, DuosSeat::B1],
    &[DuosSeat::A1, DuosSeat::A2],
];

/// One seed's setup beyond its decks (#1573): who plays team B and the seats dealt their deck. Team A
/// always plays `DUOS_HUMAN_TEAM` with no handicap (§13.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DuosSetup {
    team_b: DuosTeamBSetup,
    dealt: &'static [DuosSeat],
}

impl DuosSetup {
    /// Each seat's handicap: the AI team's `AI_DIFFICULTY[tier]`, none at Easy (a co-op match stores none
    /// either), none for team A and a 2v2's people.
    fn handicaps(self) -> DuosHandicaps {
        let ai = match self.team_b {
            DuosTeamBSetup::Ai(tier) => {
                let handicap = AI_DIFFICULTY[tier];
                (handicap != HUMAN_HANDICAP).then_some(handicap)
            }
            DuosTeamBSetup::People => None,
        };
        DuosHandicaps {
            a1: None,
            a2: None,
            b1: ai,
            b2: ai,
        }
    }

    /// Team B's rules: the AI team's at its tier, or the humans' for a 2v2's people (R3731002).
    fn teams(self) -> PerTeam<jackioh_engine::wire::DuosTeamRules> {
        match self.team_b {
            DuosTeamBSetup::Ai(tier) => PerTeam::new(DUOS_HUMAN_TEAM, duos_ai_team(tier)),
            DuosTeamBSetup::People => PerTeam::new(DUOS_HUMAN_TEAM, DUOS_HUMAN_TEAM),
        }
    }

    fn label(self) -> String {
        let dealt: Vec<&str> = self.dealt.iter().map(|seat| seat.as_str()).collect();
        let dealt = if dealt.is_empty() {
            "none".to_string()
        } else {
            dealt.join(", ")
        };
        let team_b = match self.team_b {
            DuosTeamBSetup::Ai(tier) => format!("AI team {tier}"),
            DuosTeamBSetup::People => "team B people".to_string(),
        };
        format!("{team_b}, dealt {dealt}")
    }
}

/// The seed's setup (#1573), rotating as `handicap_for_seed` does: team B by the seed modulo its setups,
/// the dealt seats by the quotient, so every 16 consecutive seeds play each pairing once.
fn duos_setup_for_seed(seed: u32) -> DuosSetup {
    let at = usize::try_from(seed).unwrap_or(0);
    let setups = DUOS_FUZZ_TEAM_B.len();
    DuosSetup {
        team_b: DUOS_FUZZ_TEAM_B[at % setups],
        dealt: DUOS_DEALT_SEATS[(at / setups) % DUOS_DEALT_SEATS.len()],
    }
}

/// `duos_decks_for_seed` dealt from `pool` instead of `FUZZ_POOL`: `perf`'s corpus deals the shipped sets
/// (`SHIPPED_FUZZ_POOL`, R1420), so a held set's cards never reach a game it creates unpreviewed (R4577000).
pub fn duos_decks_for_seed_from(seed: u32, pool: &[String]) -> DuosDecks {
    duos_decks_from(seed, &DuosHandicaps::default(), pool)
}

/// One seeded shuffle of the pool dealt in seat order (A1, A2, B1, B2), each seat its handicap's deck
/// size (R184) or DECK_SIZE, so no card is in two decks.
fn duos_decks_for_handicaps(seed: u32, handicaps: &DuosHandicaps) -> DuosDecks {
    duos_decks_from(seed, handicaps, FUZZ_POOL.as_slice())
}

/// `duos_decks_for_handicaps` over `pool`.
fn duos_decks_from(seed: u32, handicaps: &DuosHandicaps, pool: &[String]) -> DuosDecks {
    let mut rng = Rng::new(&duos_stream("decks-", seed), 0);
    let mut rest = rng.shuffle(pool).into_iter();
    let mut deal = |seat: DuosSeat| -> Vec<String> {
        let size = handicaps
            .get(seat)
            .map_or(DECK_SIZE, |handicap| handicap.deck_size);
        crate::fuzz::deal_deck(&mut rest, usize::try_from(size).unwrap_or(0))
    };
    DuosDecks {
        a1: deal(DuosSeat::A1),
        a2: deal(DuosSeat::A2),
        b1: deal(DuosSeat::B1),
        b2: deal(DuosSeat::B2),
    }
}

/// What seed `seed`'s game is created, folded and checkpointed with (#1573): its stream, setup's team
/// rules, handicaps and dealt seats, and decks sized to the handicaps. Tests use this; the waves use
/// `duos_options_for_seed_forced`.
#[cfg(test)]
fn duos_options_for_seed(seed: u32) -> DuosCreateOptions {
    duos_options_for_seed_forced(seed, &Forcing::default())
}

/// `duos_options_for_seed` with `forcing`'s cards in all four seats' decks (#4369).
fn duos_options_for_seed_forced(seed: u32, forcing: &Forcing) -> DuosCreateOptions {
    duos_options_dealt(seed, |handicaps| {
        forcing.deal_duos(seed, duos_decks_for_handicaps(seed, handicaps))
    })
}

/// The stream named `kind` for seed `seed`'s game (`""` for the game's own, `decks-`, `policy-`, `order-`,
/// `endings-`, `endings-steps-`): `jackioh-duos-fuzz-<kind><seed>`.
pub(crate) fn duos_stream(kind: &str, seed: u32) -> String {
    format!("jackioh-duos-fuzz-{kind}{seed}")
}

/// Seed `seed`'s setup (#1573: its stream, team rules, handicaps and dealt seats) with the decks `deal`
/// gives for its handicaps: the wave's own deal, or (`golden record --duos-seed`) Core cards alone.
pub(crate) fn duos_options_dealt(
    seed: u32,
    deal: impl FnOnce(&DuosHandicaps) -> DuosDecks,
) -> DuosCreateOptions {
    let setup = duos_setup_for_seed(seed);
    let handicaps = setup.handicaps();
    DuosCreateOptions {
        seed: duos_stream("", seed),
        decks: deal(&handicaps),
        teams: Some(setup.teams()),
        handicaps: Some(handicaps),
        dealt: (!setup.dealt.is_empty()).then(|| setup.dealt.to_vec()),
        ..DuosCreateOptions::default()
    }
}

/// Actions one Duos game may take before it is non-terminating: the 1v1 gate's bound for each duel (R2's
/// cap times a turn's playout cap), so it fires only on a genuine loop.
pub(crate) fn max_duos_actions() -> usize {
    usize::try_from(TURN_CAP_PLAYER_TURNS).unwrap_or(0) * AI_PLAYOUT_STEP_CAP * DUOS_DUELS
}

/// Adds to `played` the def id of every card `events` show played, set, fired or announced (#4369, #2426).
fn note_duos_played(played: &mut IndexSet<String>, events: &[DuosEvent]) {
    for event in events {
        if let DuosEvent::Duel { event, .. } = event
            && let GameEvent::CardPlayed { def_id, .. }
            | GameEvent::TrapFired { def_id, .. }
            | GameEvent::CardAnnounced { def_id, .. } = event
        {
            played.insert(def_id.clone());
        }
    }
}

/// An event's type name in `by_type`: a duel's own type under its duel, the wrapper's events by name.
fn duos_event_type(event: &DuosEvent) -> String {
    match event {
        DuosEvent::Duel { duel, event } => format!("duel{duel}:{}", event.event_type().as_str()),
        DuosEvent::Passed { .. } => "passed".to_string(),
        DuosEvent::RoundStarted { .. } => "roundStarted".to_string(),
        DuosEvent::Ended { .. } => "ended".to_string(),
    }
}

/// The step a failing Duos seed stopped at, printed at the end of its report and carried by `--duos --json`
/// as `trace` (#7331): the 1v1 waves' `StepTrace` over a Duos log and `DuosEvent`s. Built only on a failure.
fn duos_trace_setup(events: &[DuosEvent]) -> StepTrace {
    StepTrace::new(
        "setup".to_string(),
        None,
        &[] as &[DuosAction],
        "setup".to_string(),
        events,
        duos_event_type,
    )
}

/// The game after the last action of `log`; `what` names the check that failed there (`None`: the step
/// itself did). With an empty log it is the setup.
fn duos_trace_after_step(log: &[DuosAction], events: &[DuosEvent], what: Option<&str>) -> StepTrace {
    let step = log.len();
    if step == 0 {
        return duos_trace_setup(events);
    }
    StepTrace::new(
        match what {
            Some(what) => format!("{what} after step {step}"),
            None => format!("step {step}"),
        },
        log.last(),
        &log[..step - 1],
        format!("step {step}"),
        events,
        duos_event_type,
    )
}

fn duos_trace_before_step(
    log: &[DuosAction],
    acting: &DuosAction,
    last_events: &[DuosEvent],
    refused: bool,
) -> StepTrace {
    let step = log.len() + 1;
    StepTrace::new(
        if refused {
            format!("step {step} (refused)")
        } else {
            format!("before step {step}")
        },
        Some(acting),
        log,
        if log.is_empty() {
            "setup".to_string()
        } else {
            format!("step {} (the previous step)", log.len())
        },
        last_events,
        duos_event_type,
    )
}

/// Where a failed Duos seed stopped (#7331): the actions applied, the team-round and the step's trace.
/// Outside `duos_signature`, as the 1v1 `FuzzFailure`'s trace is outside `signature_of`.
#[derive(Clone, Debug)]
pub(crate) struct DuosFailureAt {
    /// Actions applied when it failed, as the 1v1 waves' `step`.
    step: usize,
    /// The game's team-round (`DuosState::round`) when it failed.
    round: i32,
    trace: Box<StepTrace>,
}

/// A Duos seed's failure: its message, which the signature reads, and where it stopped.
#[derive(Debug)]
struct DuosFailure {
    message: String,
    at: DuosFailureAt,
}

impl DuosFailure {
    fn new(message: String, state: &DuosState, step: usize, trace: StepTrace) -> DuosFailure {
        DuosFailure {
            message,
            at: DuosFailureAt {
                step,
                round: state.round,
                trace: Box::new(trace),
            },
        }
    }
}

impl std::fmt::Display for DuosFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Clone)]
struct DuosRun {
    options: DuosCreateOptions,
    log: Vec<DuosAction>,
    state: DuosState,
    heaviest: Heaviest,
    /// The def ids either duel played, set, fired or announced (#4369, #2426), setup's included.
    played: IndexSet<String>,
    /// The prefix lengths whose end state held paused work in some duel (#1387); step 0 is the setup.
    paused: Vec<usize>,
    /// Whether the game took the endings channel (#1572), which lets it end by `DUOS_ENDINGS_REASONS`.
    endings: bool,
    /// The last step's events (setup's for an empty log), for a failing check's trace (#7331).
    last_events: Vec<DuosEvent>,
}

/// Whether some duel holds paused work (SPEC §10.1).
fn duos_paused(state: &DuosState) -> bool {
    state.duels.iter().any(state_paused)
}

/// A `DuosActionBody`'s wire name: a duel action's `ActionType`, or the pass/concede itself.
fn duos_action_name(body: &DuosActionBody) -> String {
    match body {
        DuosActionBody::Duel { body } => body.action_type().as_str().to_string(),
        DuosActionBody::Pass { .. } => "pass".to_string(),
        DuosActionBody::Concede => "concede".to_string(),
    }
}

/// §10.7's policy over one seat's Duos actions: never a concede or an emote; End turn when nothing else is
/// on offer or with AI_END_TURN_PROBABILITY; otherwise one of the rest, uniformly.
fn choose(state: &DuosState, seat: DuosSeat, rng: &mut Rng) -> Option<DuosActionBody> {
    let is_end = |action: &DuosActionBody| {
        matches!(
            action,
            DuosActionBody::Duel {
                body: ActionBody::EndTurn
            }
        )
    };
    let actions: Vec<DuosActionBody> = duos_legal_actions(state, seat)
        .into_iter()
        .filter(|action| match action {
            DuosActionBody::Concede => false,
            DuosActionBody::Duel { body } => !AI_SKIPPED_ACTIONS.contains(&body.action_type()),
            DuosActionBody::Pass { .. } => true,
        })
        .collect();
    let end = actions.iter().find(|action| is_end(action)).cloned();
    let others: Vec<DuosActionBody> = actions.into_iter().filter(|action| !is_end(action)).collect();
    if others.is_empty() {
        return end;
    }
    if end.is_some() && rng.chance(AI_END_TURN_PROBABILITY) {
        return end;
    }
    rng.pick(&others).cloned()
}

/// Whether the game for `seed` takes the endings channel (#1572): `ENDINGS_SHARE` of seeds.
fn duos_takes_endings(seed: u32) -> bool {
    Rng::new(&duos_stream("endings-", seed), 0).chance(ENDINGS_SHARE)
}

/// What the endings channel sends at `state` in the policy's place, and from which seat, or `None` when the
/// policy acts (#1572). Duos refuses draws, timeouts, expired disconnects and the R82 setting (B9, B10,
/// B37, B38), so it sends only the server's ceiling, a seat's concede and, while a seat the game waits on
/// has its duel list an emote, that emote (R1127, #1695).
pub(crate) fn duos_endings_action(
    state: &DuosState,
    seats: &[DuosSeat],
    rng: &mut Rng,
) -> Option<(DuosSeat, DuosActionBody)> {
    if rng.chance(DUOS_ENDINGS_CEILING_CHANCE) {
        let seat = *rng.pick(&DUOS_SEATS)?;
        return Some((
            seat,
            DuosActionBody::Duel {
                body: ActionBody::CeilingReached,
            },
        ));
    }
    // B11: a seat whose teammate's concede offer stands may concede too; an unanswered offer lapses at
    // round end.
    if let Some(&seat) = DUOS_SEATS
        .iter()
        .find(|seat| state.concede_offer[seat.team()] == Some(seat.teammate()))
        && rng.chance(ENDINGS_ANSWER_CHANCE)
    {
        return Some((seat, DuosActionBody::Concede));
    }
    // R1127: a seat emotes only while its duel lists an emote, the stream drawn only then, so a game no
    // card hears plays as before.
    let emotes: Vec<(DuosSeat, DuosActionBody)> = seats
        .iter()
        .flat_map(|&seat| {
            duos_legal_actions(state, seat)
                .into_iter()
                .filter(|action| {
                    matches!(
                        action,
                        DuosActionBody::Duel {
                            body: ActionBody::Emote { .. }
                        }
                    )
                })
                .map(move |action| (seat, action))
        })
        .collect();
    if !emotes.is_empty() && rng.chance(ENDINGS_ACT_CHANCE) {
        return rng.pick(&emotes).cloned();
    }
    if !rng.chance(DUOS_ENDINGS_CONCEDE_CHANCE) {
        return None;
    }
    let conceding: Vec<DuosSeat> = DUOS_SEATS
        .into_iter()
        .filter(|seat| duos_legal_actions(state, *seat).contains(&DuosActionBody::Concede))
        .collect();
    rng.pick(&conceding).map(|seat| (*seat, DuosActionBody::Concede))
}

/// Seed `seed`'s game from `options`, played as `play_duos_game_from` plays it (the same streams, seat order,
/// endings channel and policy, in that order each step) with none of its checks: the log, its nonces
/// `{nonce_prefix}{n}`, or why it stopped (a refusal, a stall, no ending within `max_duos_actions`).
/// `golden record --duos-seed` records with it.
pub(crate) fn play_duos_policy(
    seed: u32,
    options: &DuosCreateOptions,
    nonce_prefix: &str,
) -> Result<Vec<DuosAction>, String> {
    let mut state = duos_begin(&duos_create(options)).state;
    let mut policy = Rng::new(&duos_stream("policy-", seed), 0);
    let mut order = Rng::new(&duos_stream("order-", seed), 0);
    let mut endings = duos_takes_endings(seed).then(|| Rng::new(&duos_stream("endings-steps-", seed), 0));
    let max_actions = max_duos_actions();
    let mut log: Vec<DuosAction> = Vec::new();
    while state.result.is_none() {
        if log.len() >= max_actions {
            return Err(format!(
                "no ending within {max_actions} actions (round {})",
                state.round
            ));
        }
        let seats = duos_seats_to_act(&state);
        let Some(&seat) = order.pick(&seats) else {
            return Err(format!(
                "no seat may act in round {} while the game is live: a stall",
                state.round
            ));
        };
        let sent = endings
            .as_mut()
            .and_then(|rng| duos_endings_action(&state, &seats, rng));
        let (seat, body) = match sent {
            Some(sent) => sent,
            None => {
                let body = choose(&state, seat, &mut policy).ok_or_else(|| {
                    format!("{seat} was waited on but chose nothing in round {}", state.round)
                })?;
                (seat, body)
            }
        };
        let action = DuosAction {
            seat,
            nonce: format!("{nonce_prefix}{}", log.len()),
            body,
            judged: Vec::new(),
        };
        let result = duos_reduce(&state, &action);
        if let Some(error) = result.error {
            return Err(format!(
                "step {}: {} was refused: {error}",
                log.len(),
                duos_action_name(&action.body)
            ));
        }
        state = result.state;
        log.push(jackioh_engine::subsystems::recorded_duos(action, &state));
    }
    Ok(log)
}

/// What a probe's forged action, I14's listed branch (R7358000) or a checkpoint's continuation (#3712) goes
/// through: `duos_reduce`, or a test's broken (#1386, R7358000) or slow one.
type DuosReducer = fn(&DuosState, &DuosAction) -> DuosReduceResult;

/// What a probe's `result` did wrong: it owed a refusal with no events and `state` exactly.
fn judge_duos_refusal(state: &DuosState, result: &DuosReduceResult) -> Option<String> {
    let mut wrong: Vec<String> = Vec::new();
    if result.error.is_none() {
        wrong.push("was accepted".to_string());
    }
    if !result.events.is_empty() {
        wrong.push(format!("emitted {} event(s)", result.events.len()));
    }
    if result.state != *state {
        wrong.push(format!(
            "moved the state (hash {} became {})",
            duos_hash(state),
            duos_hash(&result.state)
        ));
    }
    (!wrong.is_empty()).then(|| wrong.join(" and "))
}

/// A probe failure's name: a duel body the Duos wrapper refuses whoever sends it (#1695).
const WRAPPER_REFUSED_PROBE: &str = "wrapper-refused";

/// The duel bodies Duos refuses before any duel sees them (`why_duel_refused`; B9, B10, B11, B37, B38), as
/// `seat` would send them: a concede, a draw offer, a draw answer, R82's setting on, a timeout and an
/// expired disconnect.
fn wrapper_refused_bodies(seat: DuosSeat) -> Vec<ActionBody> {
    vec![
        ActionBody::Concede,
        ActionBody::OfferDraw,
        ActionBody::AnswerDraw { accept: true },
        ActionBody::SetAutoEndTurn { enabled: true },
        ActionBody::Timeout,
        ActionBody::DisconnectExpired {
            player: seat.player(),
        },
    ]
}

/// The wrapper-refused body the probe after step `step` sends, at one probe every `stride` steps:
/// `wrapper_refused_bodies` in turn.
fn wrapper_refused_body(seat: DuosSeat, step: usize, stride: usize) -> ActionBody {
    let bodies = wrapper_refused_bodies(seat);
    bodies[(step / stride) % bodies.len()].clone()
}

/// The probes on one Duos state (#1386), never logged, each owed a refusal: a reused round nonce
/// (§13.3); a wrong seat; a malformed answer (#1574); a blocked action on an open prompt (#2829); an
/// impossible choice (#1694); a wrapper-refused body from the seat that acted (#1695).
fn probe_duos_state(
    state: &DuosState,
    action: &DuosAction,
    seats: &[DuosSeat],
    step: usize,
    stride: usize,
    probe: DuosReducer,
) -> Option<String> {
    let used = state
        .duels
        .iter()
        .flat_map(|game| game.applied.iter())
        .find(|entry| entry.nonce.starts_with(DUOS_NONCE_PREFIX));
    if let Some(entry) = used {
        let forged = DuosAction {
            nonce: entry.nonce.clone(),
            ..action.clone()
        };
        if let Some(wrong) = judge_duos_refusal(state, &probe(state, &forged)) {
            return Some(format!(
                "{REUSED_NONCE_PROBE} probe after step {step}: {} sent {} under the round's nonce \"{}\", and it {wrong}",
                action.seat,
                duos_action_name(&action.body),
                entry.nonce
            ));
        }
    }
    let idle: Vec<DuosSeat> = DUOS_SEATS
        .into_iter()
        .filter(|seat| !seats.contains(seat))
        .collect();
    if let Some(&other) = idle.get((step / stride) % idle.len().max(1)) {
        let forged = DuosAction {
            seat: other,
            nonce: format!("duos-fuzz-probe-{step}"),
            body: action.body.clone(),
            judged: Vec::new(),
        };
        if let Some(wrong) = judge_duos_refusal(state, &probe(state, &forged)) {
            return Some(format!(
                "{WRONG_SEAT_PROBE} probe after step {step}: {other} sent {} while it may not act, and it {wrong}",
                duos_action_name(&action.body)
            ));
        }
    }
    // #1574: the policy's prompt answer made malformed, each variant from its seat.
    if let DuosActionBody::Duel { body } = &action.body {
        let duel = action.seat.duel();
        for (variant, player, malformed) in malformed_answers(&state.duels[duel], body) {
            let seat = DuosSeat::of(duel, player);
            let forged = DuosAction {
                seat,
                nonce: format!("duos-fuzz-probe-{step}"),
                body: DuosActionBody::Duel { body: malformed },
                judged: Vec::new(),
            };
            if let Some(wrong) = judge_duos_refusal(state, &probe(state, &forged)) {
                return Some(format!(
                    "{MALFORMED_ANSWER_PROBE} probe after step {step}: {seat} sent the {variant} answer to duel {duel}'s open prompt, and it {wrong}"
                ));
            }
        }
    }
    // #7578: on a Duel body, the 1v1 blocked-action (#2829) and impossible-choice (#1694)
    // families, forged from the seat each helper names; mulligan handling stays 1v1's.
    if let DuosActionBody::Duel { body } = &action.body {
        let duel = action.seat.duel();
        let player = action.seat.player();
        if let Some((variant, holder, blocked)) = prompt_blocked_action(&state.duels[duel], player) {
            let seat = DuosSeat::of(duel, holder);
            let forged = DuosAction {
                seat,
                nonce: format!("duos-fuzz-probe-{step}"),
                body: DuosActionBody::Duel { body: blocked },
                judged: Vec::new(),
            };
            if let Some(wrong) = judge_duos_refusal(state, &probe(state, &forged)) {
                return Some(format!(
                    "{PROMPT_OPEN_PROBE} probe after step {step}: {seat} sent the {variant} to duel {duel} while a prompt was open, and it {wrong}"
                ));
            }
        }
        for (variant, holder, malformed) in malformed_actions(&state.duels[duel], player, body) {
            let sent = malformed.action_type();
            let seat = DuosSeat::of(duel, holder);
            let forged = DuosAction {
                seat,
                nonce: format!("duos-fuzz-probe-{step}"),
                body: DuosActionBody::Duel { body: malformed },
                judged: Vec::new(),
            };
            if let Some(wrong) = judge_duos_refusal(state, &probe(state, &forged)) {
                return Some(format!(
                    "{MALFORMED_ACTION_PROBE} probe after step {step}: {seat} sent the {variant} \"{}\" to duel {duel}, and it {wrong}",
                    sent.as_str()
                ));
            }
        }
    }
    // #1695: a wrapper-refused duel body, from the seat that acted.
    let body = wrapper_refused_body(action.seat, step, stride);
    let forged = DuosAction {
        seat: action.seat,
        nonce: format!("duos-fuzz-probe-{step}"),
        body: DuosActionBody::Duel { body: body.clone() },
        judged: Vec::new(),
    };
    judge_duos_refusal(state, &probe(state, &forged)).map(|wrong| {
        format!(
            "{WRAPPER_REFUSED_PROBE} probe after step {step}: {} sent {} inside its duel, and it {wrong}",
            action.seat,
            body.action_type().as_str()
        )
    })
}

#[cfg(test)]
fn play_duos_game(seed: u32) -> Result<DuosRun, DuosFailure> {
    play_duos_game_inner(seed, duos_reduce, |_, _, _, _| {})
}

/// `play_duos_game` with `forcing`'s cards for the seed in all four seats' decks (#4369).
fn play_duos_game_forced(seed: u32, forcing: &Forcing) -> Result<DuosRun, DuosFailure> {
    play_duos_game_from(
        seed,
        duos_options_for_seed_forced(seed, forcing),
        duos_reduce,
        |_, _, _, _| {},
    )
}

#[cfg(test)]
fn play_duos_game_inner<F>(seed: u32, probe: DuosReducer, tamper: F) -> Result<DuosRun, DuosFailure>
where
    F: FnMut(usize, &mut DuosState, &mut DuosAction, &mut DuosInvariantMonitor),
{
    play_duos_game_from(seed, duos_options_for_seed(seed), probe, tamper)
}

/// `play_duos_game_inner` from `options` rather than the seed's own: a test plants a card in its decks.
fn play_duos_game_from<F>(
    seed: u32,
    options: DuosCreateOptions,
    probe: DuosReducer,
    tamper: F,
) -> Result<DuosRun, DuosFailure>
where
    F: FnMut(usize, &mut DuosState, &mut DuosAction, &mut DuosInvariantMonitor),
{
    play_duos_game_at(Strides::FUZZ, seed, options, probe, tamper)
}

/// A Duos test's every state: `Strides::EVERY_STATE`, but I8 keeps I14's stride, as stride 1 took seed 7
/// from 22 s to 117 s.
#[cfg(test)]
const DUOS_EVERY_STATE: Strides = Strides {
    unlisted: I14_GATE_STRIDE,
    ..Strides::EVERY_STATE
};

fn play_duos_game_at<F>(
    strides: Strides,
    seed: u32,
    options: DuosCreateOptions,
    probe: DuosReducer,
    mut tamper: F,
) -> Result<DuosRun, DuosFailure>
where
    F: FnMut(usize, &mut DuosState, &mut DuosAction, &mut DuosInvariantMonitor),
{
    register_all();
    let begun = duos_begin(&duos_create(&options));
    let mut state = begun.state;
    // #4369: the cards the game played, from setup's events on.
    let mut played: IndexSet<String> = IndexSet::new();
    note_duos_played(&mut played, &begun.events);
    let mut last_events: Vec<DuosEvent> = begun.events.clone();
    let mut monitor = create_duos_invariant_monitor(&state);
    let Strides {
        hidden: stride,
        unlisted: unlisted_stride,
        listed: listed_stride,
        probes: probe_stride,
    } = strides;
    let mut setup = monitor.after(&begun.events, &state);
    setup.extend(monitor.hidden(&state));
    setup.extend(monitor.unlisted(&state, probe));
    // I14 (R7358000) after the step's own checks: its branches' run records would close the step's.
    setup.extend(monitor.listed(&state, probe));
    if let Some(first) = setup.first() {
        return Err(DuosFailure::new(
            format!("at step 0: {first}"),
            &state,
            0,
            duos_trace_setup(&last_events),
        ));
    }
    // #1387: the checkpoint prefers a state with paused work.
    let mut paused_steps: Vec<usize> = Vec::new();
    if duos_paused(&state) {
        paused_steps.push(0);
    }

    let mut policy = Rng::new(&duos_stream("policy-", seed), 0);
    let mut order = Rng::new(&duos_stream("order-", seed), 0);
    // #1572: the endings channel's own stream.
    let takes_endings = duos_takes_endings(seed);
    let mut endings = takes_endings.then(|| Rng::new(&duos_stream("endings-steps-", seed), 0));
    let mut log: Vec<DuosAction> = Vec::new();
    let mut heaviest = Heaviest::default();
    let max_actions = max_duos_actions();

    while state.result.is_none() {
        if log.len() >= max_actions {
            return Err(DuosFailure::new(
                format!("no ending within {max_actions} actions (round {})", state.round),
                &state,
                log.len(),
                duos_trace_after_step(&log, &last_events, Some("no ending")),
            ));
        }
        let seats = duos_seats_to_act(&state);
        let Some(&seat) = order.pick(&seats) else {
            return Err(DuosFailure::new(
                format!(
                    "no seat may act in round {} while the game is live: a stall",
                    state.round
                ),
                &state,
                log.len(),
                duos_trace_after_step(&log, &last_events, Some("stall")),
            ));
        };
        // #1572: in an endings game the channel may send this step's action.
        let sent = endings
            .as_mut()
            .and_then(|rng| duos_endings_action(&state, &seats, rng));
        let from_channel = sent.is_some();
        let (seat, body) = if let Some(sent) = sent {
            sent
        } else {
            let Some(body) = choose(&state, seat, &mut policy) else {
                return Err(DuosFailure::new(
                    format!("{seat} was waited on but chose nothing in round {}", state.round),
                    &state,
                    log.len(),
                    duos_trace_after_step(&log, &last_events, Some("no choice")),
                ));
            };
            (seat, body)
        };
        let mut action = DuosAction {
            seat,
            nonce: format!("duos-fuzz-{}", log.len()),
            body,
            judged: Vec::new(),
        };

        tamper(log.len(), &mut state, &mut action, &mut monitor);

        let unsound = monitor.before(&state, action.seat, &action.body);
        if let Some(first) = unsound.first() {
            return Err(DuosFailure::new(
                format!("at step {}: {first}", log.len()),
                &state,
                log.len(),
                duos_trace_before_step(&log, &action, &last_events, false),
            ));
        }

        // #1386: forged actions against this state, never logged; a channel action is skipped (a seat the
        // game is not waiting on may send a concede or the ceiling too).
        if !from_channel
            && log.len().is_multiple_of(probe_stride)
            && let Some(message) = probe_duos_state(&state, &action, &seats, log.len(), probe_stride, probe)
        {
            return Err(DuosFailure::new(
                message,
                &state,
                log.len(),
                duos_trace_before_step(&log, &action, &last_events, false),
            ));
        }

        let result = duos_reduce(&state, &action);
        if let Some(error) = result.error {
            return Err(DuosFailure::new(
                format!(
                    "{} {} {:?} but duos_reduce refused it: {error}",
                    if from_channel {
                        "the endings channel sent"
                    } else {
                        "duos_legal_actions offered"
                    },
                    seat,
                    action.body
                ),
                &state,
                log.len(),
                duos_trace_before_step(&log, &action, &last_events, true),
            ));
        }
        let action_type = duos_action_name(&action.body);
        let card = duos_acting_card(&state, action.seat, &action.body);
        log.push(jackioh_engine::subsystems::recorded_duos(action, &result.state));
        state = result.state;
        if duos_paused(&state) {
            paused_steps.push(log.len());
        }

        let mut broken = monitor.after(&result.events, &state);
        if log.len().is_multiple_of(stride) || state.result.is_some() {
            broken.extend(monitor.hidden(&state));
        }
        if log.len().is_multiple_of(unlisted_stride) {
            broken.extend(monitor.unlisted(&state, probe));
        }
        if log.len().is_multiple_of(listed_stride) {
            broken.extend(monitor.listed(&state, probe));
        }
        if let Some(first) = broken.first() {
            return Err(DuosFailure::new(
                format!("at step {}: {first}", log.len()),
                &state,
                log.len(),
                duos_trace_after_step(&log, &result.events, None),
            ));
        }

        // #1364: weigh the action; one past a growth bound fails the seed here.
        let step = log.len();
        let weights = weigh_duos(&result.events, &state);
        for (measure, value) in MEASURES.into_iter().zip(weights) {
            if heaviest.list(measure).first().is_none_or(|top| value > top.value) {
                let heavy = Heavy {
                    seed,
                    step,
                    action: action_type.clone(),
                    card: card.clone(),
                    value,
                    depth: None,
                };
                heaviest.keep(measure, heavy, 1);
            }
        }
        if let Some(message) = duos_growth_breach(&weights, &state, step, &action_type, card.as_deref()) {
            return Err(DuosFailure::new(
                format!("growth: {message}"),
                &state,
                step,
                duos_trace_after_step(&log, &result.events, None),
            ));
        }
        note_duos_played(&mut played, &result.events);
        last_events = result.events;
    }
    Ok(DuosRun {
        options,
        log,
        state,
        heaviest,
        played,
        paused: paused_steps,
        endings: takes_endings,
        last_events,
    })
}

fn duos_checkpoint_stream(seed: u32) -> String {
    format!("jackioh-duos-fuzz-checkpoint-{seed}")
}

fn duos_run_failure(run: &DuosRun, message: String) -> DuosFailure {
    DuosFailure::new(
        message,
        &run.state,
        run.log.len(),
        duos_trace_after_step(&run.log, &run.last_events, Some("run check")),
    )
}

fn duos_refusal(run: &DuosRun, at: usize) -> DuosFailure {
    duos_run_failure(
        run,
        format!(
            "the fold refused action {at} of {} ({:?})",
            run.log.len(),
            run.log.get(at).map(|action| &action.body)
        ),
    )
}

/// `log[step..]` up to a refusal: the state reached and the refused index.
fn duos_fold_tail(
    state: &DuosState,
    log: &[DuosAction],
    step: usize,
    continue_with: DuosReducer,
) -> (DuosState, Option<usize>) {
    let mut state = state.clone();
    for (at, action) in log.iter().enumerate().skip(step) {
        let result = continue_with(&state, action);
        if result.error.is_some() {
            return (state, Some(at));
        }
        state = result.state;
    }
    (state, None)
}

/// Assertion 3: where a fold of the whole log ended is the live game.
fn judge_duos_fold(run: &DuosRun, state: &DuosState, refused_at: Option<usize>) -> Result<(), DuosFailure> {
    let fail = |message: String| duos_run_failure(run, message);
    if let Some(at) = refused_at {
        return Err(duos_refusal(run, at));
    }
    let (live, again) = (duos_hash(&run.state), duos_hash(state));
    if again != live {
        return Err(fail(format!(
            "fold hash {again} != live hash {live} after {} actions",
            run.log.len()
        )));
    }
    if state.result != run.state.result {
        return Err(fail("the fold reached a different ending".to_string()));
    }
    // `duos_hash` covers the whole state: a guard that the fold reaches the live state whole (§9.3).
    if *state != run.state {
        return Err(fail(format!(
            "the fold reached a different state: {}",
            join_state_diff(&run.state, state)
        )));
    }
    Ok(())
}

/// Assertion 2, and assertion 3 up to the checkpoint. Returns the ending and where the restart starts.
fn check_duos_run(seed: u32, run: &DuosRun) -> Result<(String, CheckpointStart<DuosState>), DuosFailure> {
    let fail = |message: String| duos_run_failure(run, message);
    let Some(result) = &run.state.result else {
        return Err(fail("the game loop exited with no result".to_string()));
    };
    // #1572: an endings game may also end by one of its endings.
    let channel = run.endings && DUOS_ENDINGS_REASONS.contains(&result.reason.as_str());
    if !DUOS_TERMINAL_REASONS.contains(&result.reason.as_str()) && !channel {
        return Err(fail(format!(
            "ended with reason \"{}\"; the policy never concedes (R84), so only {} can occur",
            result.reason,
            DUOS_TERMINAL_REASONS.join(", ")
        )));
    }
    if let Some(game) = run
        .state
        .duels
        .iter()
        .find(|game| game.turn > TURN_CAP_PLAYER_TURNS)
    {
        return Err(fail(format!(
            "a duel reached turn {}, past the R2 cap of {TURN_CAP_PLAYER_TURNS}",
            game.turn
        )));
    }
    let (step, paused) = checkpoint_step(&duos_checkpoint_stream(seed), &run.paused, run.log.len());
    let prefix = duos_fold(&DuosReplayInput {
        options: run.options.clone(),
        log: run.log[..step].to_vec(),
    });
    if let Some(at) = prefix.refused_at {
        return Err(duos_refusal(run, at));
    }
    let start = CheckpointStart {
        step,
        paused,
        state: prefix.state,
    };
    Ok((result.reason.clone(), start))
}

/// `check_replay_and_restart` for Duos (#9389). Returns the ending, whether the checkpoint held paused
/// work, and the restart's cost.
fn check_duos_run_and_restart(
    seed: u32,
    run: &DuosRun,
    continue_with: DuosReducer,
) -> Result<(String, bool, u128), DuosFailure> {
    let (reason, from) = check_duos_run(seed, run)?;
    match check_seed_checkpoint(seed, run, Some(&from), continue_with) {
        Ok((paused, ms)) => Ok((reason, paused, ms)),
        Err(restart) => {
            let (state, refused_at) = duos_fold_tail(&from.state, &run.log, from.step, continue_with);
            judge_duos_fold(run, &state, refused_at)?;
            Err(restart)
        }
    }
}

// The serialization checkpoint (#1387)

#[cfg(test)]
fn check_duos_serial_restart(
    options: &DuosCreateOptions,
    log: &[DuosAction],
    live: &DuosState,
    stream: &str,
    paused: &[usize],
    from: Option<CheckpointStart<DuosState>>,
) -> Result<(usize, bool, u128), String> {
    check_duos_serial_restart_with(options, log, live, stream, paused, from.as_ref(), duos_reduce)
}

/// The Duos game survives a serialized restart: fold to the seed-drawn checkpoint step (paused work
/// preferred), round-trip that state through JSON for the identical hash, apply the rest of the log through
/// `continue_with` (`duos_reduce`; a test plants a slow or broken one, #3712) and require the live hash and
/// ending. Failures carry the `checkpoint:` prefix. Returns the step, whether it held paused work, and the
/// round trip's cost in ms (#3712). Without `from` it folds the prefix itself.
fn check_duos_serial_restart_with(
    options: &DuosCreateOptions,
    log: &[DuosAction],
    live: &DuosState,
    stream: &str,
    paused: &[usize],
    from: Option<&CheckpointStart<DuosState>>,
    continue_with: DuosReducer,
) -> Result<(usize, bool, u128), String> {
    let folded;
    let from = if let Some(from) = from {
        from
    } else {
        let (step, paused) = checkpoint_step(stream, paused, log.len());
        let prefix = duos_fold(&DuosReplayInput {
            options: options.clone(),
            log: log[..step].to_vec(),
        });
        if let Some(at) = prefix.refused_at {
            return Err(format!(
                "checkpoint: the prefix fold refused action {at} of {} ({:?})",
                log.len(),
                log.get(at).map(|action| &action.body)
            ));
        }
        folded = CheckpointStart {
            step,
            paused,
            state: prefix.state,
        };
        &folded
    };
    let started_at = Instant::now();
    let mut state = verify_round_trip(&from.state, duos_hash, round_trip)
        .map_err(|error| format!("checkpoint: {error}"))?;
    // #3712: the restart's cost ends here; the continuation is checked but not timed.
    let ms = started_at.elapsed().as_millis();
    // From the restored state: only that shows `fused_scripts`, skipped by JSON and equality, is rebuilt (R179).
    for action in &log[from.step..] {
        let result = continue_with(&state, action);
        if let Some(error) = result.error {
            return Err(format!(
                "checkpoint: the continuation refused action {:?} of {}: {error}",
                action.body,
                log.len()
            ));
        }
        state = result.state;
    }
    let live_hash = duos_hash(live);
    if duos_hash(&state) != live_hash {
        return Err(format!(
            "checkpoint: fold hash {} != live hash {live_hash} after {} actions",
            duos_hash(&state),
            log.len()
        ));
    }
    if state.result != live.result {
        return Err("checkpoint: the restored game reached a different ending".to_string());
    }
    // `duos_hash` covers the whole state: the continued game must equal the live one.
    if state != *live {
        return Err(format!(
            "checkpoint: the restored game reached a different state: {}",
            join_state_diff(live, &state)
        ));
    }
    if ms > CHECKPOINT_TIME_BOUND_MS {
        return Err(format!(
            "checkpoint: the restart's round trip took {ms}ms, past CHECKPOINT_TIME_BOUND_MS ({CHECKPOINT_TIME_BOUND_MS}ms)"
        ));
    }
    Ok((from.step, from.paused, ms))
}

#[derive(Clone, Debug)]
pub(crate) struct DuosSeedOutcome {
    seed: u32,
    reason: Option<String>,
    error: Option<String>,
    /// The passing game's heaviest action by each measure (#1364); none for a failed seed.
    heaviest: Heaviest,
    /// Whether the checkpoint restarted from paused work (#1387); false when it failed.
    checkpoint_paused: bool,
    /// The checkpoint round trip's cost in ms (#1387, #3712); zero when it failed.
    checkpoint_ms: u128,
    /// The def ids the passing game played, set, fired or announced (#4369, #2426); empty on failure.
    played: IndexSet<String>,
    /// Where the failure stopped and its step's trace (#7331); none for a pass and for a panic.
    at: Option<DuosFailureAt>,
}

/// A passing Duos seed's game: its ending, heaviest actions, checkpoint report and played cards.
struct DuosPassed {
    reason: String,
    heaviest: Heaviest,
    checkpoint_paused: bool,
    checkpoint_ms: u128,
    played: IndexSet<String>,
}

/// The outcome `catch_unwind`'s result carries for `seed`: a pass, a named failure, or the panic.
fn outcome_of(
    seed: u32,
    caught: Result<Result<DuosPassed, DuosFailure>, Box<dyn std::any::Any + Send>>,
) -> DuosSeedOutcome {
    match caught {
        Ok(Ok(passed)) => DuosSeedOutcome {
            seed,
            reason: Some(passed.reason),
            error: None,
            heaviest: passed.heaviest,
            checkpoint_paused: passed.checkpoint_paused,
            checkpoint_ms: passed.checkpoint_ms,
            played: passed.played,
            at: None,
        },
        Ok(Err(failure)) => DuosSeedOutcome {
            seed,
            reason: None,
            error: Some(failure.message),
            heaviest: Heaviest::default(),
            checkpoint_paused: false,
            checkpoint_ms: 0,
            played: IndexSet::new(),
            at: Some(failure.at),
        },
        Err(payload) => DuosSeedOutcome {
            seed,
            reason: None,
            error: Some(format!("panic: {}", panic_message(&*payload))),
            heaviest: Heaviest::default(),
            checkpoint_paused: false,
            checkpoint_ms: 0,
            played: IndexSet::new(),
            at: None,
        },
    }
}

/// The checkpoint a seed crossed, after its run passed: whether it held paused work and its cost.
fn check_seed_checkpoint(
    seed: u32,
    run: &DuosRun,
    from: Option<&CheckpointStart<DuosState>>,
    continue_with: DuosReducer,
) -> Result<(bool, u128), DuosFailure> {
    check_duos_serial_restart_with(
        &run.options,
        &run.log,
        &run.state,
        &duos_checkpoint_stream(seed),
        &run.paused,
        from,
        continue_with,
    )
    .map(|(_, paused, ms)| (paused, ms))
    .map_err(|message| {
        DuosFailure::new(
            message,
            &run.state,
            run.log.len(),
            duos_trace_after_step(&run.log, &run.last_events, Some("checkpoint")),
        )
    })
}

#[cfg(test)]
fn fuzz_duos_seed(seed: u32) -> DuosSeedOutcome {
    fuzz_duos_seed_forced(seed, &Forcing::default())
}

/// `fuzz_duos_seed` with `forcing`'s cards for the seed in all four seats' decks (#4369).
fn fuzz_duos_seed_forced(seed: u32, forcing: &Forcing) -> DuosSeedOutcome {
    outcome_of_game(seed, || play_duos_game_forced(seed, forcing))
}

/// The game `play` makes, held to the run's checks and then the serialized restart.
fn outcome_of_game(seed: u32, play: impl FnOnce() -> Result<DuosRun, DuosFailure>) -> DuosSeedOutcome {
    // R1420: the pool is the whole catalog, so this thread previews every set.
    let _preview = preview_every_set();
    outcome_of(
        seed,
        panic::catch_unwind(AssertUnwindSafe(|| -> Result<DuosPassed, DuosFailure> {
            let run = play()?;
            let (reason, paused, ms) = check_duos_run_and_restart(seed, &run, duos_reduce)?;
            Ok(DuosPassed {
                reason,
                heaviest: run.heaviest,
                checkpoint_paused: paused,
                checkpoint_ms: ms,
                played: run.played,
            })
        })),
    )
}

/// For a test of a sampled check: the fuzz's strides may miss its fault.
#[cfg(test)]
fn fuzz_duos_seed_every_state<F>(seed: u32, probe: DuosReducer, tamper: F) -> DuosSeedOutcome
where
    F: FnMut(usize, &mut DuosState, &mut DuosAction, &mut DuosInvariantMonitor),
{
    outcome_of_game(seed, || {
        let options = duos_options_for_seed_forced(seed, &Forcing::default());
        play_duos_game_at(DUOS_EVERY_STATE, seed, options, probe, tamper)
    })
}

#[cfg(test)]
fn fuzz_duos_seed_with<F>(seed: u32, probe: DuosReducer, tamper: F) -> DuosSeedOutcome
where
    F: FnMut(usize, &mut DuosState, &mut DuosAction, &mut DuosInvariantMonitor),
{
    fuzz_duos_seed_with_forced(seed, &Forcing::default(), probe, tamper)
}

/// `fuzz_duos_seed_with` with `forcing`'s cards (#4369): a test plants a failure in a forced game.
#[cfg(test)]
fn fuzz_duos_seed_with_forced<F>(
    seed: u32,
    forcing: &Forcing,
    probe: DuosReducer,
    mut tamper: F,
) -> DuosSeedOutcome
where
    F: FnMut(usize, &mut DuosState, &mut DuosAction, &mut DuosInvariantMonitor),
{
    outcome_of_game(seed, || {
        play_duos_game_from(
            seed,
            duos_options_for_seed_forced(seed, forcing),
            probe,
            &mut tamper,
        )
    })
}

pub(crate) fn play_duos_wave(from: u32, ran: u32, forcing: &Forcing) -> Vec<DuosSeedOutcome> {
    register_all();
    let owned = forcing.clone();
    let outcome = crate::seed_watch::watched(
        "fuzz-duos",
        from,
        ran,
        |seed| duos_reproduce_command(seed, forcing),
        move |seed| fuzz_duos_seed_forced(seed, &owned),
    );
    // #7192: a seed past the bound is a stall; one the stall stopped short of it has no outcome (`not_run`).
    outcome
        .results
        .into_iter()
        .zip(from..)
        .filter_map(|(result, seed)| match result {
            Some(result) => Some(result),
            None if outcome.stalled.contains(&seed) => Some(DuosSeedOutcome {
                seed,
                reason: None,
                error: Some(crate::fuzz::stall_message(
                    seed,
                    &duos_reproduce_command(seed, forcing),
                )),
                heaviest: Heaviest::default(),
                checkpoint_paused: false,
                checkpoint_ms: 0,
                played: IndexSet::new(),
                at: None,
            }),
            None => None,
        })
        .collect()
}

/// #7192: the seeds of `from..from + ran` with no outcome, which a stall stopped before they finished.
fn not_run(from: u32, ran: u32, outcomes: &[DuosSeedOutcome]) -> Vec<u32> {
    (from..from + ran)
        .filter(|seed| !outcomes.iter().any(|outcome| outcome.seed == *seed))
        .collect()
}

/// The command that plays Duos seed `seed` alone, with the wave's forced cards (#4369), as a stalled seed's
/// report and a failure's `reproduce:` line give it.
fn duos_reproduce_command(seed: u32, forcing: &Forcing) -> String {
    let forced = forcing.for_seed(seed);
    format!(
        "cargo jackioh fuzz --duos --from {seed} --seeds 1{}",
        if forced.is_empty() {
            String::new()
        } else {
            format!(" --cards {}", forced.join(","))
        }
    )
}

pub(crate) fn failure_lines(outcomes: &[DuosSeedOutcome], forcing: &Forcing) -> Vec<String> {
    outcomes
        .iter()
        .filter_map(|outcome| {
            outcome
                .error
                .as_ref()
                .map(|error| failure_report(outcome.seed, error, outcome.at.as_ref(), forcing))
        })
        .collect()
}

/// One failed seed's report (#1573): `seed N: <error>`, then its game's creation (setup, the fold's other
/// options, each seat's deck). A forced seed also names its forced cards and the `reproduce:` line (#4369).
/// The step's trace ends it (#7331), as the 1v1 report's does; a panic has none.
fn failure_report(seed: u32, error: &str, at: Option<&DuosFailureAt>, forcing: &Forcing) -> String {
    let options = duos_options_for_seed_forced(seed, forcing);
    let mut lines = vec![
        format!("seed {seed}: {error}"),
        format!("  setup: {}", duos_setup_for_seed(seed).label()),
        format!("  options: {}", setup_options_json(&options)),
    ];
    let forced = forcing.for_seed(seed);
    if !forced.is_empty() {
        lines.push(format!("  forced: {}", forced.join(", ")));
        lines.push(format!("  reproduce: {}", duos_reproduce_command(seed, forcing)));
    }
    for seat in DUOS_SEATS {
        lines.push(format!(
            "  seed {seed} {seat} deck: {}",
            options.decks.of(seat).join(", ")
        ));
    }
    if let Some(at) = at {
        lines.extend(at.trace.lines());
    }
    lines.join("\n")
}

/// The options a seed's game was created with besides its seed and decks (#1573), as one JSON object.
fn setup_options_json(options: &DuosCreateOptions) -> serde_json::Value {
    serde_json::json!({
        "teams": options.teams,
        "handicaps": options.handicaps,
        "dealt": options.dealt,
    })
}

/// The heaviest actions of the games that passed, one per game (#1364); a failed seed adds nothing.
fn passed_heaviest(outcomes: &[DuosSeedOutcome]) -> Heaviest {
    let mut heaviest = Heaviest::default();
    for outcome in outcomes.iter().filter(|outcome| outcome.error.is_none()) {
        heaviest.merge(&outcome.heaviest);
    }
    heaviest
}

/// How many of `outcomes`' seeds took the endings channel (#1572).
fn channel_seeds(outcomes: &[DuosSeedOutcome]) -> usize {
    outcomes
        .iter()
        .filter(|outcome| duos_takes_endings(outcome.seed))
        .count()
}

pub(crate) fn summary(from: u32, ran: u32, outcomes: &[DuosSeedOutcome], forcing: &Forcing) -> String {
    let failed = outcomes.iter().filter(|outcome| outcome.error.is_some()).count();
    let mut endings: IndexMap<String, usize> = IndexMap::new();
    for outcome in outcomes {
        if let Some(reason) = &outcome.reason {
            *endings.entry(reason.clone()).or_insert(0) += 1;
        }
    }
    let passed = outcomes.iter().filter(|outcome| outcome.error.is_none());
    let paused = passed.clone().filter(|outcome| outcome.checkpoint_paused).count();
    let slowest_ms = outcomes
        .iter()
        .filter(|outcome| outcome.error.is_none())
        .map(|outcome| outcome.checkpoint_ms)
        .max()
        .unwrap_or(0);
    let mut text = format!(
        "[fuzz-duos] {ran} seed(s) from {from}: {failed} failed; endings {}\n  checkpoints: {paused} paused, {} mid-game fallback; slowest {slowest_ms}ms of {CHECKPOINT_TIME_BOUND_MS}ms\n  endings channel: {} seed(s)\n{}",
        serde_json::to_string(&endings).unwrap_or_default(),
        outcomes.len() - failed - paused,
        channel_seeds(outcomes),
        duos_heaviest_lines(&passed_heaviest(outcomes)),
    );
    let stopped = not_run(from, ran, outcomes);
    if !stopped.is_empty() {
        text.push_str(&crate::fuzz::not_run_line(&stopped));
    }
    // Without `--cards` the summary is as it always was.
    if let Some(line) = forcing.summary_line_duos() {
        text.push_str(&line);
        text.push_str(&duos_coverage_line(outcomes, forcing));
    }
    text
}

/// The summary's pool-coverage line (#4369, #2426): over the passing games, the dealt ids no `CardPlayed`,
/// `TrapFired` or `CardAnnounced` event named, first `COVERAGE_SHOWN`. It never fails a seed.
pub(crate) fn duos_coverage_line(outcomes: &[DuosSeedOutcome], forcing: &Forcing) -> String {
    let mut dealt: IndexSet<String> = IndexSet::new();
    let mut played: IndexSet<String> = IndexSet::new();
    for outcome in outcomes.iter().filter(|outcome| outcome.error.is_none()) {
        // The decks are recomputed from the seed alone (the options are deterministic).
        let options = duos_options_for_seed_forced(outcome.seed, forcing);
        for seat in DUOS_SEATS {
            dealt.extend(options.decks.of(seat).iter().cloned());
        }
        played.extend(outcome.played.iter().cloned());
    }
    let mut never: Vec<&str> = dealt
        .iter()
        .filter(|id| !played.contains(*id))
        .map(String::as_str)
        .collect();
    never.sort_unstable();
    let shown = if never.is_empty() {
        "none".to_string()
    } else if never.len() > COVERAGE_SHOWN {
        format!(
            "{}, … (+{} more)",
            never[..COVERAGE_SHOWN].join(", "),
            never.len() - COVERAGE_SHOWN
        )
    } else {
        never.join(", ")
    };
    format!(
        "  coverage: {} of {} dealt pool cards never played: {shown}\n",
        never.len(),
        dealt.len(),
    )
}

fn duos_stage(message: &str) -> &'static str {
    let invariant = message.strip_prefix("at step ").is_some_and(|rest| {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with(": ")
    });
    if message.contains("SEED_STALL_BOUND_SECS") {
        "stall"
    } else if message.starts_with("panic: ") {
        "panic"
    } else if message.starts_with("growth: ") {
        "growth"
    } else if message.starts_with("checkpoint: ") {
        "checkpoint"
    } else if invariant {
        "invariant"
    } else if message.starts_with("the fold ") || message.starts_with("fold hash ") {
        "replay"
    } else if message.contains(" probe after step ") {
        "probe"
    } else {
        "duos"
    }
}

/// A Duos failure's signature, blanked as the 1v1 waves' are (#6342); never empty.
fn duos_signature(message: &str) -> String {
    format!("[{}] {}", duos_stage(message), blank_message(message))
}

/// `--duos --json`: the wave's failures, each measure's heaviest actions and the growth bounds (#1364).
/// Failures carry the seed, the message, the create options (#1573), a `signature` (#6342) and, as the 1v1
/// waves' do, the `stage`, the `step` (actions applied), the `turn` (the team-round) and the step's `trace`
/// (#7331); a panic has no step, so those three are null.
fn wave_json(from: u32, ran: u32, outcomes: &[DuosSeedOutcome], forcing: &Forcing) -> serde_json::Value {
    let passed: Vec<&DuosSeedOutcome> = outcomes
        .iter()
        .filter(|outcome| outcome.error.is_none())
        .collect();
    let paused = passed.iter().filter(|outcome| outcome.checkpoint_paused).count();
    let slowest_ms = passed
        .iter()
        .map(|outcome| outcome.checkpoint_ms)
        .max()
        .unwrap_or(0);
    let mut json = serde_json::json!({
        "from": from,
        "ran": ran,
        "passed": passed.len(),
        "failures": outcomes.iter().filter_map(|outcome| outcome.error.as_ref().map(|error| serde_json::json!({
            "seed": outcome.seed,
            "message": error,
            "signature": duos_signature(error),
            "stage": duos_stage(error),
            "step": outcome.at.as_ref().map(|at| at.step),
            "turn": outcome.at.as_ref().map(|at| at.round),
            "trace": outcome.at.as_ref().map(|at| at.trace.json()),
            "options": duos_options_for_seed_forced(outcome.seed, forcing),
            "forced": forcing.for_seed(outcome.seed),
        }))).collect::<Vec<_>>(),
        "heaviest": passed_heaviest(outcomes),
        "endingsChannel": channel_seeds(outcomes),
        "forced": forcing.json(),
        "bounds": {
            "events": DUOS_GROWTH_EVENTS_BOUND,
            "largest": DUOS_GROWTH_NUMBER_BOUND,
            "instances": DUOS_GROWTH_INSTANCES_BOUND,
        },
        "checkpoint": {
            "paused": paused,
            "midGame": passed.len() - paused,
            "slowestMs": u64::try_from(slowest_ms).unwrap_or(u64::MAX),
            "boundMs": u64::try_from(CHECKPOINT_TIME_BOUND_MS).unwrap_or(u64::MAX),
        },
    });
    // Only when a stall stopped the wave, so every other wave's object is as it was.
    let stopped = not_run(from, ran, outcomes);
    if !stopped.is_empty() {
        json["notRun"] = serde_json::json!(stopped);
    }
    json
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex, OnceLock, PoisonError};

    use super::*;
    use crate::fuzz::{TRACE_EARLIER_ACTIONS, TRACE_EVENTS_SHOWN};

    /// A seed's honest game: its run, `None` when it did not play out, and the wave's outcome.
    #[derive(Clone)]
    struct HonestGame {
        run: Option<DuosRun>,
        outcome: DuosSeedOutcome,
    }

    /// Seed `seed`'s honest game, played once under its own preview; each caller gets a copy (#9026).
    fn honest_game(seed: u32) -> HonestGame {
        static GAMES: Mutex<BTreeMap<u32, Arc<OnceLock<HonestGame>>>> = Mutex::new(BTreeMap::new());
        // The map's lock ends here, so two seeds play at once.
        let cell = Arc::clone(
            GAMES
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(seed)
                .or_default(),
        );
        cell.get_or_init(|| {
            let mut kept = None;
            let outcome = outcome_of_game(seed, || {
                let run = play_duos_game(seed)?;
                kept = Some(run.clone());
                Ok(run)
            });
            HonestGame { run: kept, outcome }
        })
        .clone()
    }

    fn honest_run(seed: u32) -> DuosRun {
        let game = honest_game(seed);
        game.run
            .unwrap_or_else(|| panic!("seed {seed}: {:?}", game.outcome.error))
    }

    /// `scripts/failures.py` reads the co-op wave's failures by `DUOS_SEED`: a report's first line leads with the
    /// seed and the error after it. The pattern is read live out of that file and matched against the lines
    /// `failure_report` builds, the way `merge_report_line_matches_gate_wins_reader` pins the gate's merge line
    /// (#6850): whoever rewords the line updates the parser or this pin in the same pull request.
    #[test]
    fn duos_failure_report_first_line_matches_failures_py_reader() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let triage =
            std::fs::read_to_string(root.join("scripts/failures.py")).expect("scripts/failures.py reads");
        let line = triage
            .lines()
            .find(|line| line.starts_with("DUOS_SEED = "))
            .expect("DUOS_SEED is in scripts/failures.py");
        let pattern = line
            .strip_prefix("DUOS_SEED = re.compile(r\"")
            .and_then(|rest| rest.strip_suffix("\")"))
            .expect("DUOS_SEED in scripts/failures.py is one raw pattern");
        let reader = regex::Regex::new(pattern).expect("DUOS_SEED in scripts/failures.py compiles");

        let plain = failure_report(7, "A1 planted", None, &Forcing::default());
        assert_eq!(plain.lines().next(), Some("seed 7: A1 planted"), "{plain}");

        let forcing = Forcing::from_cards(&["core-090".to_string()]).expect("--cards core-090 forces");
        let forced = failure_report(7, "A1 planted", None, &forcing);
        assert_eq!(forced.lines().next(), Some("seed 7: A1 planted"), "{forced}");

        for report in [&plain, &forced] {
            let first = report.lines().next().expect("a first line");
            let captures = reader
                .captures(first)
                .unwrap_or_else(|| panic!("DUOS_SEED rejects the report's first line: {first}"));
            assert_eq!(&captures[1], "7", "{first}");
            assert_eq!(&captures[2], "A1 planted", "{first}");
        }
        for wrong in [
            "seed: A1 planted",
            "seed 7 A1 planted",
            " seed 7: A1 planted",
            "seed x: A1 planted",
        ] {
            assert!(!reader.is_match(wrong), "DUOS_SEED takes {wrong}");
        }
    }

    /// #8815: the changed cards' Duos rotation is read out of the plain log by its `reproduce:` line, and its
    /// key by `DUOS_INVARIANT`.
    #[test]
    fn a_forced_duos_report_matches_failures_py_reader() {
        let forcing = Forcing::from_cards(&["core-090".to_string()]).expect("--cards core-090 forces");
        let invariant = crate::fuzz::tests::failures_py_pattern("DUOS_INVARIANT");
        let first = crate::fuzz::tests::failures_py_pattern("DUOS_SEED");
        for (error, id) in [
            ("at step 4: duel 0: I1 sick attack by c1", "I1"),
            ("at step 0: duel 1 (seat B1): I9 wrong mana", "I9"),
            ("at step 0: I6 duos leak: enemy ended leaked [true] to A1", "I6"),
        ] {
            let report = failure_report(7, error, None, &forcing);
            let line = report.lines().next().expect("a first line");
            let caught = first.captures(line).expect("DUOS_SEED reads the first line");
            assert_eq!((&caught[1], &caught[2]), ("7", error), "{report}");
            assert_eq!(&invariant.captures(&caught[2]).expect(error)[1], id);
            let replay = "  reproduce: cargo jackioh fuzz --duos --from 7 --seeds 1 --cards core-090";
            assert!(report.lines().any(|line| line == replay), "{report}");
        }
        assert!(!invariant.is_match("panic: at step 4: I1"));
    }

    /// #6342: ids and numbers blank away; the stage keeps a panic apart from a growth failure.
    #[test]
    fn a_duos_failure_signature_blanks_ids_and_numbers_and_tells_a_panic_from_growth() {
        let shape = |step: u32, id: &str, hash: &str| {
            format!(
                "duos_reduce refused it: A1 sent {id} core-0{step} \"duos-fuzz-{step}\" at round {step}, fold hash {hash} != live hash {hash}"
            )
        };
        let one = duos_signature(&format!("panic: {}", shape(4, "c12", "a798906b")));
        let two = duos_signature(&format!("panic: {}", shape(97, "c3045", "0badf00d")));
        assert_eq!(one, two);
        assert!(one.starts_with("[panic] "), "{one}");
        assert!(!one.contains("a798906b") && !one.contains("core-04"), "{one}");

        let panic = duos_signature("panic: the same remainder at step 3");
        let growth = duos_signature("growth: the same remainder at step 3");
        assert_ne!(panic, growth);
        assert!(growth.starts_with("[growth] "), "{growth}");
        assert_ne!(
            duos_signature("panic: index out of bounds"),
            duos_signature("panic: attempt to subtract with overflow")
        );

        let stage = duos_stage;
        assert_eq!(stage("at step 4: duel 0: I1 sick attack by c1"), "invariant");
        assert_eq!(
            stage("at step 0: I6 duos leak: enemy ended leaked [true] to A1"),
            "invariant"
        );
        assert_eq!(
            stage("checkpoint: the restored game reached a different ending"),
            "checkpoint"
        );
        assert_eq!(
            stage("fold hash 0badf00d != live hash a798906b after 12 actions"),
            "replay"
        );
        assert_eq!(stage("the fold refused action 3 of 9 (None)"), "replay");
        assert_eq!(
            stage(&format!(
                "{WRONG_SEAT_PROBE} probe after step 2: B1 sent x while it may not act, and it was accepted"
            )),
            "probe"
        );
        assert_eq!(stage("no ending within 900 actions (round 4)"), "duos");
        assert_eq!(stage("A1 was waited on but chose nothing in round 2"), "duos");
        assert_eq!(stage("at step soon: I1"), "duos");
        assert_eq!(stage(""), "duos");
        assert!(duos_signature("").starts_with("[duos]"));
    }

    /// #7192: a stall files only its own seed; the wave's seeds with no outcome are `notRun`, neither passed
    /// nor failed, and a wave with none lists no `notRun`.
    #[test]
    fn the_seeds_a_stall_stopped_are_not_run_in_the_wave_json() {
        let forcing = Forcing::default();
        let stalled = DuosSeedOutcome {
            seed: 2,
            reason: None,
            error: Some(crate::fuzz::stall_message(
                2,
                &duos_reproduce_command(2, &forcing),
            )),
            heaviest: Heaviest::default(),
            checkpoint_paused: false,
            checkpoint_ms: 0,
            played: IndexSet::new(),
            at: None,
        };
        let json = wave_json(1, 3, std::slice::from_ref(&stalled), &forcing);
        assert_eq!(json["notRun"], serde_json::json!([1, 3]), "{json}");
        assert_eq!(json["passed"], 0, "{json}");
        assert_eq!(json["failures"][0]["seed"], 2, "{json}");
        let text = summary(1, 3, std::slice::from_ref(&stalled), &forcing);
        assert!(
            text.contains("not run (the wave stopped at a stall): 2 seed(s): 1, 3"),
            "{text}"
        );
        let whole = wave_json(2, 1, &[stalled], &forcing);
        assert!(whole.get("notRun").is_none(), "{whole}");
    }

    #[test]
    fn a_stalled_seed_is_a_stall_failure_in_the_wave_json() {
        let forcing = Forcing::default();
        let error = crate::fuzz::stall_message(9, &duos_reproduce_command(9, &forcing));
        assert_eq!(duos_stage(&error), "stall");
        let stalled = DuosSeedOutcome {
            seed: 9,
            reason: None,
            error: Some(error),
            heaviest: Heaviest::default(),
            checkpoint_paused: false,
            checkpoint_ms: 0,
            played: IndexSet::new(),
            at: None,
        };
        let json = wave_json(1, 1, &[stalled], &forcing);
        let failures = json["failures"].as_array().expect("failures is a list");
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0]["seed"], 9);
        assert!(
            failures[0]["message"]
                .as_str()
                .is_some_and(|message| message.contains("SEED_STALL_BOUND_SECS")),
            "{}",
            failures[0]
        );
        assert!(
            failures[0]["signature"]
                .as_str()
                .is_some_and(|signature| signature.starts_with("[stall] ")),
            "{}",
            failures[0]
        );
    }

    /// #6342: every failure lists a non-empty signature.
    #[test]
    fn duos_wave_json_writes_a_non_empty_signature_for_every_failure() {
        register_all();
        let forcing = Forcing::default();
        let growth = fuzz_duos_seed_with(1, duos_reduce, |step, state, _, _| {
            if step == 0 {
                state.duels[0].players[jackioh_engine::PlayerId::P1].library[0]
                    .buffs
                    .attack = i32::try_from(DUOS_GROWTH_NUMBER_BOUND + 1).unwrap_or(i32::MAX);
            }
        });
        let failed = |seed: u32, error: &str| DuosSeedOutcome {
            seed,
            reason: None,
            error: Some(error.to_string()),
            heaviest: Heaviest::default(),
            checkpoint_paused: false,
            checkpoint_ms: 0,
            played: IndexSet::new(),
            at: None,
        };
        let outcomes = vec![
            growth,
            failed(2, "panic: boom at step 5"),
            failed(3, "at step 7: duel 1: I9 wrong mana: 4 != 3"),
            failed(4, ""),
        ];
        let json = wave_json(1, 4, &outcomes, &forcing);
        let failures = json["failures"].as_array().expect("failures is a list");
        assert_eq!(failures.len(), 4);
        for (failure, outcome) in failures.iter().zip(&outcomes) {
            let message = outcome.error.as_deref().expect("every outcome here failed");
            let signature = failure["signature"].as_str().expect("signature is a string");
            assert!(!signature.is_empty(), "{failure}");
            assert_eq!(signature, duos_signature(message));
        }
        assert!(
            failures[0]["signature"]
                .as_str()
                .is_some_and(|sig| sig.starts_with("[growth] "))
        );
        assert_eq!(failures[1]["signature"], "[panic] panic: boom at step N");
        assert!(
            failures[2]["signature"]
                .as_str()
                .is_some_and(|sig| sig.starts_with("[invariant] "))
        );
        assert_eq!(failures[3]["signature"], "[duos] ");
    }

    /// #7225, #7331: pins the Duos `wave_json` failure-object keys the queue reads.
    #[test]
    fn duos_json_failure_object_has_exactly_the_keys_the_queue_reads() {
        const FAILURE_KEYS: [&str; 9] = [
            "forced",
            "message",
            "options",
            "seed",
            "signature",
            "stage",
            "step",
            "trace",
            "turn",
        ];
        register_all();
        let forcing = Forcing::default();
        let failed = |seed: u32, error: &str, at: Option<DuosFailureAt>| DuosSeedOutcome {
            seed,
            reason: None,
            error: Some(error.to_string()),
            heaviest: Heaviest::default(),
            checkpoint_paused: false,
            checkpoint_ms: 0,
            played: IndexSet::new(),
            at,
        };
        let at = DuosFailureAt {
            step: 5,
            round: 2,
            trace: Box::new(duos_trace_setup(&[DuosEvent::RoundStarted { round: 1 }])),
        };
        let outcomes = vec![
            failed(1, "panic: boom at step 5", None),
            failed(2, "", None),
            failed(3, "at step 5: I1 broke", Some(at)),
        ];
        let json = wave_json(1, 3, &outcomes, &forcing);
        let failures = json["failures"].as_array().expect("failures is a list");
        assert_eq!(failures.len(), 3, "{json}");
        for (failure, outcome) in failures.iter().zip(&outcomes) {
            let mut keys: Vec<&str> = failure
                .as_object()
                .expect("a failure is an object")
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(keys, FAILURE_KEYS, "{failure}");
            let message = outcome.error.as_deref().expect("every outcome here failed");
            assert_eq!(failure["seed"], serde_json::json!(outcome.seed), "{failure}");
            assert_eq!(failure["message"], serde_json::json!(message), "{failure}");
            let signature = failure["signature"].as_str().expect("signature is a string");
            assert!(
                !signature.is_empty(),
                "a null signature is the same silent downgrade: {failure}"
            );
            assert_eq!(signature, duos_signature(message), "{failure}");
            assert_eq!(
                failure["stage"],
                serde_json::json!(duos_stage(message)),
                "{failure}"
            );
        }
        // A panic leaves no step to read; a failure the loop caught carries all of them.
        for panicked in &failures[..2] {
            for key in ["step", "turn", "trace"] {
                assert!(panicked[key].is_null(), "{key} of a panic: {panicked}");
            }
        }
        assert_eq!(failures[2]["step"], serde_json::json!(5), "{}", failures[2]);
        assert_eq!(failures[2]["turn"], serde_json::json!(2), "{}", failures[2]);
        assert_eq!(
            failures[2]["trace"]["label"],
            serde_json::json!("setup"),
            "{}",
            failures[2]
        );
    }

    /// #7331: a planted failure's JSON carries the trace with its label and events, the stage, step and turn,
    /// and the signature is the one the message alone gives.
    #[test]
    fn a_planted_duos_failure_s_json_carries_its_trace_stage_step_and_turn() {
        let outcome = planted_sick_attack();
        let message = outcome.error.clone().expect("the planted attack fails");
        let json = wave_json(7, 1, std::slice::from_ref(&outcome), &Forcing::default());
        let failure = &json["failures"][0];
        assert_eq!(failure["stage"], serde_json::json!("invariant"), "{failure}");
        assert_eq!(failure["step"], serde_json::json!(4), "{failure}");
        assert!(
            failure["turn"].as_i64().is_some_and(|round| round >= 1),
            "{failure}"
        );
        let trace = &failure["trace"];
        assert_eq!(trace["label"], serde_json::json!("before step 5"), "{failure}");
        assert_eq!(
            trace["eventsOf"],
            serde_json::json!("step 4 (the previous step)"),
            "{failure}"
        );
        assert!(
            trace["action"].as_str().is_some_and(|a| a.contains("attack")),
            "{failure}"
        );
        assert_eq!(trace["earlier"].as_array().map(Vec::len), Some(4), "{failure}");
        let events = trace["events"].as_array().expect("events is a list");
        assert!(!events.is_empty(), "{failure}");
        assert_eq!(trace["eventCount"], serde_json::json!(events.len()), "{failure}");
        assert_eq!(
            failure["signature"],
            serde_json::json!(duos_signature(&message)),
            "{failure}"
        );
    }

    /// #7331: a failure's report ends with the trace lines: the step, the actions before it and its events.
    #[test]
    fn duos_planted_failure_report_ends_with_trace_lines() {
        let outcome = planted_sick_attack();
        let at = outcome.at.clone().expect("the loop caught the planted failure");
        let report = failure_lines(std::slice::from_ref(&outcome), &Forcing::default()).join("\n");
        let trace = at.trace.lines();
        assert!(report.ends_with(&trace.join("\n")), "{report}");
        assert_eq!(trace[0], "  trace: before step 5", "{report}");
        assert!(
            trace.iter().any(|line| line.starts_with("    action: ")),
            "{report}"
        );
        assert!(trace.contains(&"    earlier actions:".to_string()), "{report}");
        assert!(
            trace.iter().any(|line| line.starts_with("      step 4 ")),
            "{report}"
        );
        assert!(
            trace
                .iter()
                .any(|line| line.starts_with("    events of step 4 (the previous step): ")),
            "{report}"
        );
        // The deck lines still come before the trace, and the first line is the failures reader's.
        let first_trace = report.find("  trace: ").expect("a trace line");
        assert!(report[..first_trace].contains(" deck: "), "{report}");
        assert!(report.starts_with("seed 7: at step 4: "), "{report}");
    }

    /// #7331: an after-step failure names the step it just applied and that step's events.
    #[test]
    fn a_duos_after_step_failure_traces_the_applied_step_and_its_events() {
        let outcome = fuzz_duos_seed_every_state(7, duos_reduce, |step, _state, _action, monitor| {
            if step == 1 {
                monitor.view_tamper = Some(std::sync::Arc::new(|view| {
                    if view.seat == DuosSeat::A1 {
                        view.enemy.ended = vec![true, false];
                    }
                }));
            }
        });
        let at = outcome.at.expect("the loop caught the leak");
        assert_eq!(at.step, 2);
        assert_eq!(at.trace.label, "step 2");
        assert_eq!(at.trace.events_of, "step 2");
        assert_eq!(at.trace.earlier.len(), 1, "{:?}", at.trace);
        assert!(at.trace.action.is_some());
    }

    /// #7331: the run's own checks and the checkpoint trace the game as it ended.
    #[test]
    fn a_failing_run_check_or_checkpoint_traces_the_last_step() {
        register_all();
        let _preview = preview_every_set();
        let mut run = honest_run(3);
        let steps = run.log.len();
        run.state.duels[0].turn = TURN_CAP_PLAYER_TURNS + 1;
        let Err(failure) = check_duos_run(3, &run) else {
            panic!("a duel past the turn cap fails");
        };
        assert!(failure.message.contains("past the R2 cap"), "{failure}");
        assert_eq!(failure.at.step, steps);
        assert_eq!(failure.at.round, run.state.round);
        assert_eq!(failure.at.trace.label, format!("run check after step {steps}"));
        assert_eq!(failure.at.trace.events_of, format!("step {steps}"));
        assert_eq!(failure.at.trace.total, run.last_events.len());
        let failure = check_seed_checkpoint(3, &run, None, duos_reduce)
            .expect_err("a state the log does not reach fails");
        assert!(failure.message.starts_with("checkpoint: "), "{failure}");
        assert_eq!(failure.at.trace.label, format!("checkpoint after step {steps}"));
    }

    /// #7331: a trace caps its events and its earlier actions as the 1v1 trace does, and a setup trace has
    /// no action.
    #[test]
    fn a_duos_trace_caps_its_events_and_earlier_actions() {
        let action = |n: usize| DuosAction {
            seat: DuosSeat::A1,
            nonce: format!("duos-fuzz-{n}"),
            body: DuosActionBody::Concede,
            judged: Vec::new(),
        };
        let log: Vec<DuosAction> = (0..9).map(action).collect();
        let events: Vec<DuosEvent> = (0..500).map(|round| DuosEvent::RoundStarted { round }).collect();
        let trace = duos_trace_after_step(&log, &events, None);
        assert_eq!(trace.label, "step 9");
        assert_eq!(trace.earlier.len(), TRACE_EARLIER_ACTIONS);
        assert!(
            trace.earlier[TRACE_EARLIER_ACTIONS - 1].starts_with("step 8 "),
            "{trace:?}"
        );
        assert_eq!(trace.total, 500);
        assert_eq!(trace.head.len() + trace.tail.len(), TRACE_EVENTS_SHOWN);
        assert_eq!(trace.elided(), 500 - TRACE_EVENTS_SHOWN);
        assert_eq!(trace.by_type, vec![("roundStarted".to_string(), 500)]);
        let lines = trace.lines();
        assert!(
            lines.contains(&format!("      … {} more", 500 - TRACE_EVENTS_SHOWN)),
            "{lines:?}"
        );
        assert_eq!(
            trace.json()["elided"],
            serde_json::json!(500 - TRACE_EVENTS_SHOWN)
        );
        let empty = duos_trace_after_step(&[], &[], Some("anything"));
        assert_eq!(empty, duos_trace_setup(&[]));
        assert_eq!(empty.action, None);
        assert!(
            empty
                .lines()
                .contains(&"    events of setup: 0 in all; by type: none".to_string())
        );
        let before = duos_trace_before_step(&[], &action(0), &[], true);
        assert_eq!(before.label, "step 1 (refused)");
        assert_eq!(before.events_of, "setup");
    }

    /// The sick-attack plant `a_planted_sick_attack_fails_duos_fuzz_naming_seed_duel_and_step` makes.
    fn planted_sick_attack() -> DuosSeedOutcome {
        use jackioh_engine::{Phase, PlayerId, Row, Zone};
        fuzz_duos_seed_with(7, duos_reduce, |step, state, action, monitor| {
            if state.round >= 1 && state.duels[0].phase == Phase::Main && step == 4 {
                let mut card = state.duels[0].players[PlayerId::P1].hand.remove(0);
                card.def_id = "core-001".to_string();
                card.granted_keywords.clear();
                card.zone = Zone::Field {
                    player: PlayerId::P1,
                    row: Row::Units,
                    lane: 1,
                };
                card.summoned_turn = Some(state.duels[0].turn);
                let attacker_id = card.id.clone();
                state.duels[0].players[PlayerId::P1].units[0] = Some(vec![card]);
                monitor.duel_monitor_mut(0).enter(&attacker_id);
                action.seat = DuosSeat::A1;
                action.body = DuosActionBody::Duel {
                    body: ActionBody::Attack {
                        attacker_id,
                        target_id: "hero-p2".to_string(),
                    },
                };
            }
        })
    }

    #[test]
    fn the_four_decks_come_from_the_seed_alone_and_share_no_card() {
        let decks = duos_decks_for_seed(7);
        assert_eq!(decks, duos_decks_for_seed(7));
        let size = usize::try_from(DECK_SIZE).unwrap_or(0);
        let mut all: Vec<&String> = Vec::new();
        for seat in DUOS_SEATS {
            assert_eq!(decks.of(seat).len(), size);
            all.extend(decks.of(seat).iter());
        }
        let distinct: indexmap::IndexSet<&String> = all.iter().copied().collect();
        assert_eq!(distinct.len(), size * DUOS_SEATS.len());
        assert_ne!(duos_decks_for_seed(1), duos_decks_for_seed(2));
    }

    #[test]
    fn the_setup_rotates_by_seed_through_every_tier_and_dealt_seats() {
        use DuosTeamBSetup::{Ai, People};
        assert_eq!(
            duos_setup_for_seed(1),
            DuosSetup {
                team_b: Ai(Difficulty::Medium),
                dealt: &[],
            }
        );
        assert_eq!(
            duos_setup_for_seed(2),
            DuosSetup {
                team_b: Ai(Difficulty::Hard),
                dealt: &[],
            }
        );
        assert_eq!(
            duos_setup_for_seed(4),
            DuosSetup {
                team_b: Ai(Difficulty::Easy),
                dealt: &[DuosSeat::A1],
            }
        );
        assert_eq!(
            duos_setup_for_seed(9),
            DuosSetup {
                team_b: Ai(Difficulty::Medium),
                dealt: &[DuosSeat::A2, DuosSeat::B1],
            }
        );
        assert_eq!(
            duos_setup_for_seed(15),
            DuosSetup {
                team_b: People,
                dealt: &[DuosSeat::A1, DuosSeat::A2],
            }
        );
        let seen: Vec<DuosSetup> = (1..=16).map(duos_setup_for_seed).collect();
        for team_b in DUOS_FUZZ_TEAM_B {
            for dealt in DUOS_DEALT_SEATS {
                assert!(
                    seen.contains(&DuosSetup { team_b, dealt }),
                    "{team_b:?} {dealt:?}"
                );
            }
        }
    }

    #[test]
    fn r3731002_every_fourth_seed_plays_team_b_as_people() {
        for seed in (3..=63).step_by(4) {
            let setup = duos_setup_for_seed(seed);
            assert_eq!(setup.team_b, DuosTeamBSetup::People, "{seed}");
            assert!(setup.label().starts_with("team B people"), "{}", setup.label());
            // Both teams on the humans' rules, no handicap: decks of DECK_SIZE each.
            let options = duos_options_for_seed(seed);
            assert_eq!(
                options.teams,
                Some(PerTeam::new(DUOS_HUMAN_TEAM, DUOS_HUMAN_TEAM))
            );
            assert_eq!(options.handicaps, Some(DuosHandicaps::default()), "{seed}");
            for seat in DUOS_SEATS {
                assert_eq!(
                    options.decks.of(seat).len(),
                    usize::try_from(DECK_SIZE).unwrap_or(0)
                );
            }
        }
        // Every other seed's team B is the AI team.
        assert!(
            (1..=63)
                .filter(|seed| seed % 4 != 3)
                .all(|seed| { matches!(duos_setup_for_seed(seed).team_b, DuosTeamBSetup::Ai(_)) })
        );
        // A people seed's game plays to an end the fold reaches again.
        let run = honest_run(3);
        assert!(run.state.result.is_some(), "seed 3 ended with no result");
    }

    #[test]
    fn two_seeds_create_different_options_and_a_seed_always_the_same() {
        assert_eq!(duos_options_for_seed(7), duos_options_for_seed(7));
        let medium = duos_options_for_seed(1);
        let hard = duos_options_for_seed(2);
        assert_ne!(medium.teams, hard.teams);
        assert_ne!(medium.handicaps, hard.handicaps);
        assert_ne!(duos_options_for_seed(1).dealt, duos_options_for_seed(4).dealt);
    }

    #[test]
    fn a_seed_s_options_are_a_co_op_match_s_at_its_tier() {
        for seed in [1, 2, 4] {
            let DuosTeamBSetup::Ai(tier) = duos_setup_for_seed(seed).team_b else {
                panic!("seed {seed}'s team B is the AI team");
            };
            let options = duos_options_for_seed(seed);
            assert_eq!(
                options.teams,
                Some(PerTeam::new(DUOS_HUMAN_TEAM, duos_ai_team(tier)))
            );
            let handicaps = options
                .handicaps
                .clone()
                .expect("a seed names its seats' handicaps");
            assert_eq!((handicaps.a1, handicaps.a2), (None, None));
            let ai = (tier != Difficulty::Easy).then_some(AI_DIFFICULTY[tier]);
            assert_eq!((handicaps.b1, handicaps.b2), (ai, ai));
            for seat in DUOS_SEATS {
                assert_eq!(
                    options.decks.of(seat).len(),
                    usize::try_from(handicaps.get(seat).map_or(DECK_SIZE, |h| h.deck_size)).unwrap_or(0)
                );
            }
            let all: Vec<&String> = DUOS_SEATS
                .into_iter()
                .flat_map(|seat| options.decks.of(seat).iter())
                .collect();
            let distinct: indexmap::IndexSet<&String> = all.iter().copied().collect();
            assert_eq!(distinct.len(), all.len());
            assert_eq!(options.decks.a1, duos_decks_for_seed(seed).a1);
            assert_eq!(options.decks.a2, duos_decks_for_seed(seed).a2);
        }
    }

    #[test]
    fn a_dealt_seat_is_dealt_in_its_own_duel_and_seat_only() {
        use jackioh_engine::PlayerId;
        register_all();
        let _preview = preview_every_set();
        let dealt = |seed: u32| {
            duos_create(&duos_options_for_seed(seed))
                .duels
                .into_iter()
                .map(|duel| duel.opening.as_ref().and_then(|opening| opening.dealt.clone()))
                .collect::<Vec<Option<Vec<PlayerId>>>>()
        };
        assert_eq!(dealt(9), vec![Some(vec![PlayerId::P2]), Some(vec![PlayerId::P1])]);
        assert_eq!(dealt(5), vec![Some(vec![PlayerId::P1]), None]);
        assert_eq!(dealt(1), vec![None, None]);
    }

    #[test]
    fn a_failure_names_its_setup_options_and_four_decks() {
        let outcome = DuosSeedOutcome {
            seed: 9,
            reason: None,
            error: Some("planted".to_string()),
            heaviest: Heaviest::default(),
            checkpoint_paused: false,
            checkpoint_ms: 0,
            played: IndexSet::new(),
            at: None,
        };
        let forcing = Forcing::default();
        let lines = failure_lines(std::slice::from_ref(&outcome), &forcing);
        assert_eq!(lines.len(), 1);
        assert!(
            lines[0].starts_with("seed 9: planted\n  setup: AI team medium, dealt a2, b1\n"),
            "unexpected report: {}",
            lines[0]
        );
        let options = duos_options_for_seed(9);
        assert!(
            lines[0].contains(&format!("\n  options: {}\n", setup_options_json(&options))),
            "unexpected report: {}",
            lines[0]
        );
        assert!(
            lines[0].contains("\"dealt\":[\"a2\",\"b1\"]"),
            "unexpected report: {}",
            lines[0]
        );
        for seat in DUOS_SEATS {
            assert!(
                lines[0].contains(&format!(
                    "\n  seed 9 {seat} deck: {}",
                    options.decks.of(seat).join(", ")
                )),
                "unexpected report: {}",
                lines[0]
            );
        }
        let json = wave_json(9, 1, &[outcome], &forcing);
        assert_eq!(json["failures"][0]["seed"], serde_json::json!(9));
        assert_eq!(
            json["failures"][0]["options"],
            serde_json::to_value(&options).expect("options serialize")
        );
    }

    #[test]
    fn a_duos_smoke_wave_ends_every_game_and_folds_it_back() {
        let forcing = Forcing::default();
        let outcomes = play_duos_wave(1, duos_wave_size(None), &forcing);
        assert_eq!(failure_lines(&outcomes, &forcing), Vec::<String>::new());
    }

    /// #4369: a forced card goes first into all four decks, each keeping its size and its other cards;
    /// default forcing deals today's decks.
    #[test]
    fn forced_cards_go_into_all_four_seats_decks_and_default_forcing_deals_todays() {
        register_all();
        let _preview = preview_every_set();
        let forcing = Forcing::from_cards(&["core-090".to_string()]).expect("--cards core-090 forces");
        assert_eq!(forcing.for_seed(1), ["core-090".to_string()]);
        let plain = duos_options_for_seed(1);
        let forced = duos_options_for_seed_forced(1, &forcing);
        for seat in DUOS_SEATS {
            let deck = forced.decks.of(seat);
            let today = plain.decks.of(seat);
            assert_eq!(deck.len(), today.len(), "{seat}");
            assert_eq!(deck.first(), Some(&"core-090".to_string()), "{seat}: {deck:?}");
            assert!(
                deck.iter().skip(1).all(|id| today.contains(id)),
                "{seat}: {deck:?}"
            );
        }
        assert_eq!(
            duos_options_for_seed_forced(1, &Forcing::default()),
            duos_options_for_seed(1)
        );
    }

    /// #4369: a forced seed's failure names the seed, the setup and a `reproduce:` line; the wave's JSON
    /// carries the forced ids.
    #[test]
    fn a_forced_failure_names_its_cards_and_its_reproduce_line_replays_it() {
        use jackioh_engine::PlayerId;

        use crate::fuzz::DUOS_GROWTH_NUMBER_BOUND;

        register_all();
        let forcing = Forcing::from_cards(&["core-090".to_string()]).expect("--cards core-090 forces");
        let outcome = fuzz_duos_seed_with_forced(7, &forcing, duos_reduce, |step, state, _, _| {
            if step == 0 {
                // Library, never hand: legal actions and monitors are undisturbed, but every weighed action
                // afterwards sees the planted number.
                state.duels[0].players[PlayerId::P1].library[0].buffs.attack =
                    i32::try_from(DUOS_GROWTH_NUMBER_BOUND + 1).unwrap_or(i32::MAX);
            }
        });
        let error = outcome
            .error
            .clone()
            .expect("the planted growth must fail the seed");
        assert!(error.contains("growth"), "{error}");
        let lines = failure_lines(std::slice::from_ref(&outcome), &forcing);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("seed 7: growth"),
            "unexpected report: {}",
            lines[0]
        );
        assert!(
            lines[0].contains("\n  setup: "),
            "unexpected report: {}",
            lines[0]
        );
        assert!(
            lines[0].contains("\n  forced: core-090\n"),
            "unexpected report: {}",
            lines[0]
        );
        assert!(
            lines[0]
                .contains("\n  reproduce: cargo jackioh fuzz --duos --from 7 --seeds 1 --cards core-090\n"),
            "unexpected report: {}",
            lines[0]
        );
        let options = duos_options_for_seed_forced(7, &forcing);
        for seat in DUOS_SEATS {
            assert!(
                options.decks.of(seat).contains(&"core-090".to_string()),
                "{seat}: {:?}",
                options.decks.of(seat)
            );
            assert!(
                lines[0].contains(&format!(
                    "\n  seed 7 {seat} deck: {}",
                    options.decks.of(seat).join(", ")
                )),
                "unexpected report: {}",
                lines[0]
            );
        }
        let json = wave_json(7, 1, std::slice::from_ref(&outcome), &forcing);
        assert_eq!(json["failures"][0]["forced"], serde_json::json!(["core-090"]));
        assert_eq!(
            json["failures"][0]["options"],
            serde_json::to_value(&options).expect("options serialize")
        );
    }

    /// #4369: a one-seed forced wave passes, and its summary names the forced card and its coverage.
    #[test]
    fn a_one_seed_forced_wave_passes_and_names_its_forced_card() {
        /// Picked for a short game.
        const SEED: u32 = 4;
        register_all();
        assert!(!duos_takes_endings(SEED), "seed {SEED} takes the endings channel");
        let forcing = Forcing::from_cards(&["core-090".to_string()]).expect("--cards core-090 forces");
        let outcomes = play_duos_wave(SEED, 1, &forcing);
        assert_eq!(failure_lines(&outcomes, &forcing), Vec::<String>::new());
        let text = summary(SEED, 1, &outcomes, &forcing);
        assert!(
            text.contains("  forced (--cards core-090): core-090 into all four seats' decks of every seed\n"),
            "{text}"
        );
        assert!(text.contains("\n  coverage: "), "{text}");
    }

    #[test]
    fn r679_duos_seed_1427_whose_glitch_voids_the_game_passes() {
        assert_eq!(
            failure_lines(&[fuzz_duos_seed(1427)], &Forcing::default()),
            Vec::<String>::new()
        );
    }

    #[test]
    #[ignore = "daily: walks up to 200 seeds for both endings; the_first_duos_channel_seed_plays_clean_and_is_counted plays one per pull request"]
    fn a_duos_channel_game_concedes_as_a_team_and_one_reaches_the_ceiling_and_each_folds_back() {
        // #1572: `fuzz_duos_seed` folds and checkpoints each game, so an empty failure list means both
        // endings fold back to the live hash.
        let mut seen: Vec<String> = Vec::new();
        for seed in (1..=200).filter(|seed| duos_takes_endings(*seed)) {
            let outcome = fuzz_duos_seed(seed);
            assert_eq!(
                failure_lines(std::slice::from_ref(&outcome), &Forcing::default()),
                Vec::<String>::new()
            );
            seen.extend(outcome.reason);
            if DUOS_ENDINGS_REASONS
                .iter()
                .all(|reason| seen.iter().any(|seen| seen == reason))
            {
                break;
            }
        }
        for reason in DUOS_ENDINGS_REASONS {
            assert!(
                seen.iter().any(|seen| seen == reason),
                "no channel game of seeds 1..=200 ended by \"{reason}\"; endings seen: {seen:?}"
            );
        }
    }

    #[test]
    fn the_first_duos_channel_seed_plays_clean_and_is_counted() {
        let seed = (1..=200)
            .find(|seed| duos_takes_endings(*seed))
            .expect("some seed of 1..=200 takes the channel");
        let outcomes = [honest_game(seed).outcome];
        assert_eq!(
            failure_lines(&outcomes, &Forcing::default()),
            Vec::<String>::new()
        );
        let text = summary(seed, 1, &outcomes, &Forcing::default());
        assert!(text.contains("\n  endings channel: 1 seed(s)\n"), "{text}");
        let json = wave_json(seed, 1, &outcomes, &Forcing::default());
        assert_eq!(json["endingsChannel"], serde_json::json!(1));
    }

    #[test]
    fn a_planted_sick_attack_fails_duos_fuzz_naming_seed_duel_and_step() {
        use jackioh_engine::{Phase, PlayerId, Row, Zone};
        let outcome = fuzz_duos_seed_with(7, duos_reduce, |step, state, action, monitor| {
            if state.round >= 1 && state.duels[0].phase == Phase::Main && step == 4 {
                // Moved, not copied: a copy left in hand shares the id, and the monitor and reducer would
                // find that copy first.
                let mut card = state.duels[0].players[PlayerId::P1].hand.remove(0);
                card.def_id = "core-001".to_string();
                card.granted_keywords.clear();
                card.zone = Zone::Field {
                    player: PlayerId::P1,
                    row: Row::Units,
                    lane: 1,
                };
                card.summoned_turn = Some(state.duels[0].turn);
                let attacker_id = card.id.clone();
                state.duels[0].players[PlayerId::P1].units[0] = Some(vec![card]);
                monitor.duel_monitor_mut(0).enter(&attacker_id);
                action.seat = DuosSeat::A1;
                action.body = DuosActionBody::Duel {
                    body: ActionBody::Attack {
                        attacker_id,
                        target_id: "hero-p2".to_string(),
                    },
                };
            }
        });
        assert!(outcome.error.is_some(), "outcome should have failed");
        let line = format!("seed {}: {}", outcome.seed, outcome.error.unwrap());
        assert!(line.contains("seed 7"), "should name seed 7: {line}");
        assert!(line.contains("duel 0"), "should name duel 0: {line}");
        assert!(line.contains("step 4"), "should name step 4: {line}");
        assert!(
            line.contains("I1 sick attack"),
            "should cite I1 sick attack: {line}"
        );
    }

    mod duos_growth_stage {
        use std::cell::RefCell;
        use std::rc::Rc;

        use jackioh_engine::PlayerId;

        use super::*;
        use crate::fuzz::DUOS_GROWTH_NUMBER_BOUND;

        #[test]
        fn a_planted_growing_number_fails_duos_fuzz_in_the_growth_stage() {
            let seen: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
            let seen_in = Rc::clone(&seen);
            let outcome = fuzz_duos_seed_with(1, duos_reduce, move |step, state, action, _monitor| {
                if step == 0 {
                    // Library, never hand: legal actions and monitors are undisturbed, but every weighed
                    // action afterwards sees the planted number.
                    state.duels[0].players[PlayerId::P1].library[0].buffs.attack =
                        i32::try_from(DUOS_GROWTH_NUMBER_BOUND + 1).unwrap_or(i32::MAX);
                    *seen_in.borrow_mut() = Some(duos_action_name(&action.body));
                }
            });
            let at = outcome.at.expect("the growth failure carries its step");
            assert_eq!((at.step, at.trace.label.as_str()), (1, "step 1"));
            assert!(at.trace.action.is_some() && at.trace.total > 0, "{at:?}");
            let error = outcome.error.expect("the planted growth must fail the seed");
            let action = seen.borrow().clone().expect("step 0 must record its action");
            assert!(error.contains("growth"), "{error}");
            assert!(error.contains(&action), "{error}");
            assert!(error.contains("largest"), "{error}");
            assert!(error.contains("DUOS_GROWTH_NUMBER_BOUND"), "{error}");
        }

        #[test]
        fn the_same_seed_passes_once_the_growth_is_removed() {
            let outcome = honest_game(1).outcome;
            assert_eq!(outcome.error, None);
        }

        #[test]
        fn the_summary_and_json_list_each_measure_s_heaviest_actions() {
            let heavy = |seed: u32, value: i64| Heavy {
                seed,
                step: 3,
                action: "pass".to_string(),
                card: None,
                value,
                depth: None,
            };
            let mut game = Heaviest::default();
            for (measure, value) in MEASURES.into_iter().zip([10, 20, 30]) {
                game.keep(measure, heavy(1, value), 1);
            }
            let outcomes = vec![DuosSeedOutcome {
                seed: 1,
                reason: Some(DUOS_REASON_POOL_EMPTIED.to_string()),
                error: None,
                heaviest: game,
                checkpoint_paused: true,
                checkpoint_ms: 2,
                played: IndexSet::new(),
                at: None,
            }];
            let forcing = Forcing::default();
            let summary = summary(1, 1, &outcomes, &forcing);
            assert!(summary.contains("1/3 pass -: 10"), "{summary}");
            assert!(summary.contains("1/3 pass -: 20"), "{summary}");
            assert!(summary.contains("1/3 pass -: 30"), "{summary}");
            assert!(summary.contains("1 paused, 0 mid-game fallback"), "{summary}");
            let json = wave_json(1, 1, &outcomes, &forcing);
            assert_eq!(json["heaviest"]["events"][0]["value"], serde_json::json!(10));
            assert_eq!(json["checkpoint"]["paused"], serde_json::json!(1));
            assert_eq!(json["checkpoint"]["midGame"], serde_json::json!(0));
            assert_eq!(
                json["bounds"]["largest"],
                serde_json::json!(DUOS_GROWTH_NUMBER_BOUND)
            );
            assert_eq!(json["passed"], serde_json::json!(1));
        }
    }

    mod duos_checkpoint_stage {
        use jackioh_engine::PlayerId;

        use super::*;

        const STREAM: &str = "jackioh-duos-fuzz-checkpoint-1";

        /// How long the planted continuation sleeps first: far over seed 1's round trip, so a clock that
        /// counted it would report at least this much.
        const PLANTED_CONTINUATION_MS: u64 = 300;

        thread_local! {
            /// Whether the planted continuation has slept yet on this thread.
            static PLANTED_SLEPT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }

        /// `duos_reduce`, after sleeping `PLANTED_CONTINUATION_MS` before the first action on this thread.
        fn slow_continuation(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if !PLANTED_SLEPT.with(|slept| slept.replace(true)) {
                std::thread::sleep(std::time::Duration::from_millis(PLANTED_CONTINUATION_MS));
            }
            duos_reduce(state, action)
        }

        /// A planted lossy restore: the JSON round trip, then one hero health point added.
        fn lossy(state: &DuosState) -> Result<DuosState, String> {
            let mut restored = round_trip(state)?;
            restored.duels[0].players[PlayerId::P1].hero.health += 1;
            Ok(restored)
        }

        fn seed_one() -> DuosRun {
            honest_run(1)
        }

        fn checked(run: &DuosRun) -> CheckpointStart<DuosState> {
            let Ok((_, from)) = check_duos_run(1, run) else {
                panic!("seed 1's run passes its checks");
            };
            from
        }

        #[test]
        fn the_duos_run_check_hands_over_the_state_a_fresh_fold_of_the_prefix_reaches() {
            let _preview = preview_every_set();
            let run = seed_one();
            let from = checked(&run);
            assert_eq!(
                (from.step, from.paused),
                checkpoint_step(STREAM, &run.paused, run.log.len())
            );
            let fresh = duos_fold(&DuosReplayInput {
                options: run.options.clone(),
                log: run.log[..from.step].to_vec(),
            });
            assert!(
                from.state == fresh.state,
                "{}",
                join_state_diff(&fresh.state, &from.state)
            );
        }

        /// A refusal ends the Duos fold where it happens, so each is reported at its own index.
        #[test]
        fn a_duos_refusal_is_reported_at_its_own_index_on_either_side_of_the_checkpoint() {
            let _preview = preview_every_set();
            let run = seed_one();
            let step = checked(&run).step;
            assert!(step > 0 && step < run.log.len(), "seed 1's checkpoint at {step}");
            let mut late = run.log.last().cloned().expect("seed 1 played an action");
            late.nonce = "planted-late".to_string();
            let early = DuosAction {
                seat: DuosSeat::A1,
                nonce: "planted-early".to_string(),
                body: DuosActionBody::Duel {
                    body: ActionBody::Answer {
                        choice_id: "planted-no-such-prompt".to_string(),
                        selection: Vec::new(),
                    },
                },
                judged: Vec::new(),
            };
            let planted = |first: bool, last: bool| {
                let mut run = seed_one();
                if first {
                    run.log.insert(0, early.clone());
                }
                if last {
                    run.log.push(late.clone());
                }
                let at = duos_fold(&DuosReplayInput {
                    options: run.options.clone(),
                    log: run.log.clone(),
                })
                .refused_at
                .expect("the planted action is refused");
                let Err(failure) = check_duos_run_and_restart(1, &run, duos_reduce) else {
                    panic!("a refused action fails the run check");
                };
                assert_eq!(
                    failure.message,
                    format!(
                        "the fold refused action {at} of {} ({:?})",
                        run.log.len(),
                        run.log.get(at).map(|action| &action.body)
                    )
                );
                at
            };
            assert_eq!(planted(true, false), 0);
            assert_eq!(planted(false, true), run.log.len());
            assert_eq!(planted(true, true), 0);
        }

        /// The handed state is used as it is: the prefix is not folded a second time.
        #[test]
        fn the_duos_restart_check_starts_from_the_state_it_is_handed() {
            let _preview = preview_every_set();
            let run = seed_one();
            let restart =
                |from: CheckpointStart<DuosState>| check_seed_checkpoint(1, &run, Some(&from), duos_reduce);
            restart(checked(&run)).unwrap_or_else(|failure| panic!("{failure}"));
            let mut tampered = checked(&run);
            // Play never rewrites the seed; a health point it can erase (#9332).
            tampered.state.seed.push_str("-tampered");
            let failure = restart(tampered).expect_err("a restart from a tampered state must fail");
            assert!(failure.message.starts_with("checkpoint: "), "{failure}");
        }

        thread_local! {
            static CONTINUED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }

        fn counted_continuation(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            CONTINUED.with(|count| count.set(count.get() + 1));
            duos_reduce(state, action)
        }

        /// Fails only the pass that runs first.
        fn refuses_once(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if CONTINUED.with(|count| count.replace(count.get() + 1)) == 0 {
                return DuosReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: Some(jackioh_engine::EngineError::new("planted refusal")),
                };
            }
            duos_reduce(state, action)
        }

        #[test]
        fn a_passing_duos_seed_applies_each_action_after_the_checkpoint_once() {
            let _preview = preview_every_set();
            let run = seed_one();
            let (step, _) = checkpoint_step(STREAM, &run.paused, run.log.len());
            CONTINUED.with(|count| count.set(0));
            check_duos_run_and_restart(1, &run, counted_continuation)
                .unwrap_or_else(|failure| panic!("{failure}"));
            assert!(
                step < run.log.len(),
                "seed 1's checkpoint at {step} leaves no tail"
            );
            assert_eq!(CONTINUED.with(std::cell::Cell::get), run.log.len() - step);
        }

        #[test]
        fn the_duos_run_check_leaves_the_tail_to_the_restart() {
            let _preview = preview_every_set();
            let mut run = seed_one();
            let mut after = run.log.last().cloned().expect("seed 1 played an action");
            after.nonce = "planted-after-the-ending".to_string();
            run.log.push(after);
            let from = checked(&run);
            assert_eq!(
                (from.step, from.paused),
                checkpoint_step(STREAM, &run.paused, run.log.len())
            );
            let failure = check_duos_run_and_restart(1, &run, duos_reduce)
                .expect_err("an action after the ending must fail the seed");
            let refused = format!(
                "the fold refused action {} of {}",
                run.log.len() - 1,
                run.log.len()
            );
            assert!(failure.message.starts_with(&refused), "{failure}");
        }

        #[test]
        fn a_duos_mismatch_that_fails_without_the_restore_too_is_reported_in_the_replay_stage() {
            let _preview = preview_every_set();
            let mut run = seed_one();
            run.state.duels[0].players[PlayerId::P1].hero.health += 1;
            let failure = check_duos_run_and_restart(1, &run, duos_reduce)
                .expect_err("a live state the log never reaches must fail the seed");
            assert!(failure.message.starts_with("fold hash"), "{failure}");
            assert_eq!(duos_stage(&failure.message), "replay");
            assert_eq!(
                failure.at.trace.label,
                format!("run check after step {}", run.log.len())
            );
        }

        #[test]
        fn a_duos_failure_only_the_restored_game_meets_stays_in_the_checkpoint_stage() {
            let _preview = preview_every_set();
            let run = seed_one();
            CONTINUED.with(|count| count.set(0));
            let failure = check_duos_run_and_restart(1, &run, refuses_once)
                .expect_err("a refusal in the restored game must fail the seed");
            assert_eq!(duos_stage(&failure.message), "checkpoint", "{failure}");
            assert!(failure.message.contains("planted refusal"), "{failure}");
            assert_eq!(
                failure.at.trace.label,
                format!("checkpoint after step {}", run.log.len())
            );
        }

        #[test]
        fn a_mid_game_state_survives_a_serialized_restart() {
            let _preview = preview_every_set();
            let run = seed_one();
            let (step, paused, ms) =
                check_duos_serial_restart(&run.options, &run.log, &run.state, STREAM, &run.paused, None)
                    .expect("seed 1 crosses its checkpoint");
            assert!(step <= run.log.len(), "step {step}");
            assert_eq!(paused, !run.paused.is_empty());
            assert!(ms <= CHECKPOINT_TIME_BOUND_MS);
            // The wave records the same checkpoint.
            let outcome = honest_game(1).outcome;
            assert_eq!(outcome.error, None);
            assert_eq!(outcome.checkpoint_paused, paused);
            assert!(outcome.checkpoint_ms <= CHECKPOINT_TIME_BOUND_MS);
        }

        /// #3712: the bound times the restart and its hashes, never the continuation's own `duos_reduce`: a
        /// planted slow one still passes, and the result carries the round trip's cost.
        #[test]
        fn the_checkpoint_clock_times_the_round_trip_and_not_the_continuation() {
            let _preview = preview_every_set();
            let run = seed_one();
            PLANTED_SLEPT.with(|slept| slept.set(false));
            let (step, _, ms) = check_duos_serial_restart_with(
                &run.options,
                &run.log,
                &run.state,
                STREAM,
                &run.paused,
                None,
                slow_continuation,
            )
            .expect("seed 1 crosses its checkpoint through the planted continuation");
            assert!(
                step < run.log.len(),
                "seed 1's checkpoint at {step} of {} leaves nothing to continue",
                run.log.len()
            );
            assert!(
                PLANTED_SLEPT.with(std::cell::Cell::get),
                "the continuation went through the planted reducer"
            );
            assert!(
                ms < u128::from(PLANTED_CONTINUATION_MS),
                "the checkpoint's clock counted the continuation: {ms}ms"
            );
        }

        #[test]
        fn a_planted_lossy_round_trip_fails_its_verification() {
            let _preview = preview_every_set();
            let run = seed_one();
            let restored =
                verify_round_trip(&run.state, duos_hash, round_trip).expect("the honest round trip passes");
            assert_eq!(duos_hash(&restored), duos_hash(&run.state));
            let error = verify_round_trip(&run.state, duos_hash, lossy)
                .expect_err("one health point lost in the round trip must fail it");
            assert!(error.contains("the round trip changed the state"), "{error}");
        }

        #[test]
        fn a_restored_game_that_misses_the_live_hash_fails_with_a_checkpoint_error() {
            let _preview = preview_every_set();
            let run = seed_one();
            let mut live = run.state.clone();
            live.duels[0].players[PlayerId::P1].hero.health += 1;
            let error = check_duos_serial_restart(&run.options, &run.log, &live, STREAM, &run.paused, None)
                .expect_err("a live state the restored game never reaches must fail the checkpoint");
            assert!(error.starts_with("checkpoint: fold hash"), "{error}");
        }

        #[test]
        fn a_continuation_the_restored_game_refuses_fails_with_a_checkpoint_error() {
            let _preview = preview_every_set();
            let run = seed_one();
            let mut log = run.log.clone();
            // A fresh nonce: a repeated one is answered as before, never refused (§9.3).
            let mut after = log.last().cloned().expect("seed 1 played an action");
            after.nonce = "planted-after-the-ending".to_string();
            log.push(after);
            let error = check_duos_serial_restart(&run.options, &log, &run.state, STREAM, &run.paused, None)
                .expect_err("an action after the ending must fail the checkpoint");
            assert!(
                error.starts_with("checkpoint: the continuation refused"),
                "{error}"
            );
            assert!(error.contains("the game is over"), "{error}");
        }
    }

    #[test]
    fn duos_seats_to_act_answers_as_the_full_lists_on_every_state() {
        let channel = (1..=200)
            .find(|seed| duos_takes_endings(*seed))
            .expect("some seed of 1..=200 takes the channel");
        let (mut mulligans, mut prompts, mut ended, mut finished) = (0, 0, 0, 0);
        for seed in [1, 3, channel] {
            let run = honest_run(seed);
            let _preview = preview_every_set();
            let mut state = duos_begin(&duos_create(&run.options)).state;
            for step in 0..=run.log.len() {
                let listed: Vec<DuosSeat> = DUOS_SEATS
                    .into_iter()
                    .filter(|seat| {
                        duos_legal_actions(&state, *seat)
                            .iter()
                            .any(|action| *action != DuosActionBody::Concede)
                    })
                    .collect();
                assert_eq!(duos_seats_to_act(&state), listed, "seed {seed} step {step}");
                mulligans += usize::from(state.duels.iter().any(|duel| duel.mulligan.is_some()));
                prompts += usize::from(state.duels.iter().any(|duel| duel.pending.is_some()));
                ended += usize::from(state.ended.contains(&true));
                finished += usize::from(state.result.is_some());
                if let Some(action) = run.log.get(step) {
                    let result = duos_reduce(&state, action);
                    assert!(
                        result.error.is_none(),
                        "seed {seed} step {step}: {:?}",
                        result.error
                    );
                    state = result.state;
                }
            }
        }
        assert!(
            [mulligans, prompts, ended, finished].iter().all(|met| *met > 0),
            "mulligans {mulligans}, prompts {prompts}, ended seats {ended}, finished games {finished}"
        );
    }

    #[test]
    fn a_planted_view_leak_fails_duos_fuzz_naming_seed_duel_and_step() {
        let outcome = fuzz_duos_seed_every_state(7, duos_reduce, |step, _state, _action, monitor| {
            if step == 1 {
                monitor.view_tamper = Some(std::sync::Arc::new(|view| {
                    if view.seat == DuosSeat::A1 {
                        view.enemy.ended = vec![true, false];
                    }
                }));
            }
        });
        assert!(outcome.error.is_some(), "outcome should have failed");
        let line = format!("seed {}: {}", outcome.seed, outcome.error.unwrap());
        assert!(line.contains("seed 7"), "should name seed 7: {line}");
        assert!(line.contains("duel 0"), "should name duel 0: {line}");
        assert!(line.contains("step 2"), "should name step 2: {line}");
        assert!(line.contains("I6 duos leak"), "should cite I6 duos leak: {line}");
    }

    mod duos_probe_stage {
        use super::*;

        /// A reducer that takes the action from whichever seat the game waits on, whoever sent it.
        fn any_seat(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            for seat in duos_seats_to_act(state) {
                let result = duos_reduce(
                    state,
                    &DuosAction {
                        seat,
                        ..action.clone()
                    },
                );
                if result.error.is_none() {
                    return result;
                }
            }
            duos_reduce(state, action)
        }

        /// A reducer that lets the round's own nonces through as a seat's.
        fn unguarded(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            let nonce = action.nonce.replacen(DUOS_NONCE_PREFIX, "seat:", 1);
            duos_reduce(
                state,
                &DuosAction {
                    nonce,
                    ..action.clone()
                },
            )
        }

        /// `probe` fails seed 7 naming the probe called `name`, the seed and a step.
        fn assert_caught(probe: DuosReducer, name: &str) {
            let outcome = fuzz_duos_seed_with(7, probe, |_, _, _, _| {});
            let lines = failure_lines(&[outcome], &Forcing::default());
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(
                lines[0].starts_with(&format!("seed 7: {name} probe after step ")),
                "{}",
                lines[0]
            );
            // #7331: the forged action's step, before it is applied, ends the report.
            assert!(lines[0].contains("\n  trace: before step "), "{}", lines[0]);
        }

        #[test]
        fn a_reducer_that_takes_any_seat_s_action_fails_the_wrong_seat_probe_naming_seed_and_step() {
            assert_caught(any_seat, WRONG_SEAT_PROBE);
        }

        #[test]
        fn a_reducer_that_lets_the_round_s_nonces_through_fails_the_reused_nonce_probe_naming_seed_and_step()
        {
            assert_caught(unguarded, REUSED_NONCE_PROBE);
        }

        /// A reducer that takes any answer from the prompt's holder as the first listed answer.
        fn lenient(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if let DuosActionBody::Duel {
                body: ActionBody::Answer { .. },
            } = &action.body
                && let Some(pending) = &state.duels[action.seat.duel()].pending
                && pending.player_id == action.seat.player()
                && let Some(first) = jackioh_engine::prompt_answers(pending).into_iter().next()
            {
                return duos_reduce(
                    state,
                    &DuosAction {
                        body: DuosActionBody::Duel { body: first },
                        ..action.clone()
                    },
                );
            }
            duos_reduce(state, action)
        }

        /// A reducer that takes the bodies the wrapper refuses, changing and refusing nothing.
        fn wrapperless(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if let DuosActionBody::Duel { body } = &action.body
                && wrapper_refused_bodies(action.seat).contains(body)
            {
                return DuosReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: None,
                };
            }
            duos_reduce(state, action)
        }

        /// The seeds `assert_caught_in_some_seed` searches: a prompt opens in some game among them.
        const PROMPT_SEEDS: u32 = 12;

        /// `probe` fails the first seed of 1..=PROMPT_SEEDS that fails at all, naming the probe `name`, the
        /// seed and a step: a prompt has to open for the probe to forge an answer.
        fn assert_caught_in_some_seed(probe: DuosReducer, name: &str) {
            for seed in 1..=PROMPT_SEEDS {
                let lines = failure_lines(
                    &[fuzz_duos_seed_with(seed, probe, |_, _, _, _| {})],
                    &Forcing::default(),
                );
                if let Some(line) = lines.first() {
                    assert!(
                        line.starts_with(&format!("seed {seed}: {name} probe after step ")),
                        "{line}"
                    );
                    return;
                }
            }
            panic!("no seed of 1..={PROMPT_SEEDS} failed the {name} probe");
        }

        #[test]
        fn a_reducer_that_takes_a_malformed_answer_fails_the_malformed_answer_probe_naming_seed_and_step() {
            assert_caught_in_some_seed(lenient, MALFORMED_ANSWER_PROBE);
        }

        /// A reducer that accepts the prompt-open probe's forged Duel plays and end turns (§9.3, R79);
        /// the rest go through `duos_reduce`, so the earlier probes still refuse.
        fn takes_prompt_open_duos_plays(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if let DuosActionBody::Duel {
                body: ActionBody::Play { .. } | ActionBody::EndTurn,
            } = &action.body
                && action.nonce.starts_with("duos-fuzz-probe-")
                && state.duels[action.seat.duel()]
                    .pending
                    .as_ref()
                    .is_some_and(|pending| {
                        pending.kind != jackioh_engine::PromptKind::Mulligan
                            // So the wrong-seat probe is still refused.
                            && pending.player_id == action.seat.player()
                    })
            {
                return DuosReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: None,
                };
            }
            duos_reduce(state, action)
        }

        #[test]
        fn a_reducer_that_accepts_a_play_while_a_duos_prompt_is_open_fails_the_prompt_open_probe() {
            for seed in 1..=PROMPT_SEEDS {
                let lines = failure_lines(
                    &[fuzz_duos_seed_with(
                        seed,
                        takes_prompt_open_duos_plays,
                        |_, _, _, _| {},
                    )],
                    &Forcing::default(),
                );
                if let Some(line) = lines.first() {
                    assert!(
                        line.starts_with(&format!("seed {seed}: {PROMPT_OPEN_PROBE} probe after step ")),
                        "{line}"
                    );
                    assert!(line.contains("sent the prompt-open-"), "{line}");
                    assert!(line.contains("to duel "), "{line}");
                    assert!(line.contains("while a prompt was open"), "{line}");
                    // #7331: the forged action's step, before it is applied, ends the report.
                    assert!(line.contains("\n  trace: before step "), "{line}");
                    return;
                }
            }
            panic!("no seed of 1..={PROMPT_SEEDS} failed the {PROMPT_OPEN_PROBE} probe");
        }

        /// A reducer that swaps a forged unlisted Duel play for the first listed one (§10.5 step 1);
        /// the rest go through `duos_reduce`, so the earlier probes still refuse.
        fn forgiving_duos(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if let DuosActionBody::Duel {
                body: ActionBody::Play { .. },
            } = &action.body
                && action.nonce.starts_with("duos-fuzz-probe-")
            {
                let listed = duos_legal_actions(state, action.seat);
                if !listed.contains(&action.body)
                    && let Some(first) = listed.into_iter().find(|body| {
                        matches!(
                            body,
                            DuosActionBody::Duel {
                                body: ActionBody::Play { .. }
                            }
                        )
                    })
                {
                    return duos_reduce(
                        state,
                        &DuosAction {
                            body: first,
                            ..action.clone()
                        },
                    );
                }
            }
            duos_reduce(state, action)
        }

        #[test]
        fn a_reducer_that_forgives_a_malformed_duos_play_fails_the_malformed_action_probe() {
            for seed in 1..=PROMPT_SEEDS {
                let lines = failure_lines(
                    &[fuzz_duos_seed_with(seed, forgiving_duos, |_, _, _, _| {})],
                    &Forcing::default(),
                );
                if let Some(line) = lines.first() {
                    assert!(
                        line.starts_with(&format!(
                            "seed {seed}: {MALFORMED_ACTION_PROBE} probe after step "
                        )),
                        "{line}"
                    );
                    assert!(line.contains("to duel "), "{line}");
                    // #7331: the forged action's step, before it is applied, ends the report.
                    assert!(line.contains("\n  trace: before step "), "{line}");
                    return;
                }
            }
            panic!("no seed of 1..={PROMPT_SEEDS} failed the {MALFORMED_ACTION_PROBE} probe");
        }

        #[test]
        fn a_healthy_duos_duel_passes_both_new_probes() {
            for seed in 7..=9 {
                let lines = failure_lines(&[honest_game(seed).outcome], &Forcing::default());
                assert_eq!(lines, Vec::<String>::new(), "seed {seed}");
            }
        }

        #[test]
        fn a_reducer_that_takes_a_wrapper_refused_body_fails_the_wrapper_refused_probe_naming_seed_and_step()
        {
            assert_caught(wrapperless, WRAPPER_REFUSED_PROBE);
        }

        #[test]
        fn every_wrapper_refused_body_is_refused_from_every_seat_with_the_state_kept() {
            register_all();
            let _preview = preview_every_set();
            let mulligans = duos_begin(&duos_create(&duos_options_for_seed(1))).state;
            let round_one =
                jackioh_engine::testkit::duos_scenario("wrapper-refused", duos_decks_for_seed(1), None);
            for state in [mulligans, round_one] {
                for seat in DUOS_SEATS {
                    for body in wrapper_refused_bodies(seat) {
                        let forged = DuosAction {
                            seat,
                            nonce: "wrapper-refused-test".to_string(),
                            body: DuosActionBody::Duel { body: body.clone() },
                            judged: Vec::new(),
                        };
                        assert_eq!(
                            judge_duos_refusal(&state, &duos_reduce(&state, &forged)),
                            None,
                            "{seat} sent {body:?} in round {}",
                            state.round
                        );
                    }
                }
            }
        }

        #[test]
        fn the_wrapper_refused_probe_sends_every_body_in_turn() {
            let bodies = wrapper_refused_bodies(DuosSeat::B2);
            let sent: Vec<ActionBody> = (0..bodies.len())
                .map(|probe| {
                    let stride = Strides::FUZZ.probes;
                    wrapper_refused_body(DuosSeat::B2, probe * stride, stride)
                })
                .collect();
            assert_eq!(sent, bodies);
        }
    }

    mod duos_listed_stage {
        use jackioh_engine::EngineError;
        use jackioh_engine::testkit::I14_NONCE;

        use super::*;

        /// A reducer that refuses I14's branch of a listed concede (R7358000) and plays the rest as
        /// `duos_reduce` does.
        fn refuses_probed_concede(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if action.nonce == I14_NONCE && action.body == DuosActionBody::Concede {
                return DuosReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: Some(EngineError::new("planted refusal")),
                };
            }
            duos_reduce(state, action)
        }

        #[test]
        fn r7358000_a_duos_seed_whose_listed_concede_is_refused_fails_naming_seat_and_action() {
            let outcome = fuzz_duos_seed_with(7, refuses_probed_concede, |_, _, _, _| {});
            // The `invariant` stage, as the 1v1 waves file an I14 finding.
            let error = outcome.error.clone().expect("seed 7 fails");
            assert!(duos_signature(&error).starts_with("[invariant] "), "{error}");
            let lines = failure_lines(&[outcome], &Forcing::default());
            assert_eq!(lines.len(), 1, "{lines:?}");
            let line = &lines[0];
            assert!(line.starts_with("seed 7: at step 0: duel "), "{line}");
            assert!(line.contains("I14 listed action refused: "), "{line}");
            assert!(line.contains(r#"sent {"kind":"concede"}"#), "{line}");
            assert!(line.contains("planted refusal"), "{line}");
            // Setup lists a concede to every seat; the first refused is a1's, in duel 0.
            assert!(
                line.starts_with("seed 7: at step 0: duel 0: I14 listed action refused: a1 sent"),
                "{line}"
            );
        }

        /// A reducer that drops the last cause each duel of an I14 branch recorded (I34, R8517000).
        fn drops_a_branch_cause(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            let mut result = duos_reduce(state, action);
            if action.nonce == I14_NONCE {
                for duel in &mut result.state.duels {
                    if let Some(entry) = duel.applied.last_mut() {
                        entry.causes.pop();
                    }
                }
            }
            result
        }

        #[test]
        fn a_duos_seed_whose_branch_drops_a_cause_fails_naming_seed_step_and_duel() {
            let outcome = fuzz_duos_seed_with(7, drops_a_branch_cause, |_, _, _, _| {});
            let error = outcome.error.clone().expect("seed 7 fails");
            assert!(duos_signature(&error).starts_with("[invariant] "), "{error}");
            let lines = failure_lines(&[outcome], &Forcing::default());
            assert_eq!(lines.len(), 1, "{lines:?}");
            let line = &lines[0];
            assert!(line.starts_with("seed 7: at step "), "{line}");
            assert!(line.contains(": duel "), "{line}");
            assert!(line.contains("I14 branch: "), "{line}");
            assert!(line.contains("I34 cause count"), "{line}");
        }

        #[test]
        fn r7358000_a_duos_seed_played_through_duos_reduce_passes_the_listed_check() {
            let outcome = honest_game(7).outcome;
            assert_eq!(
                failure_lines(&[outcome], &Forcing::default()),
                Vec::<String>::new()
            );
        }
    }

    mod duos_unlisted_stage {
        use jackioh_engine::testkit::I8_NONCE;

        use super::*;

        /// Accepts I8's forged attack; the rest is `duos_reduce`.
        fn accepts_forged_attack(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
            if action.nonce == I8_NONCE
                && matches!(
                    &action.body,
                    DuosActionBody::Duel {
                        body: ActionBody::Attack { .. }
                    }
                )
            {
                return DuosReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: None,
                };
            }
            duos_reduce(state, action)
        }

        #[test]
        fn i8_a_duos_seed_whose_unlisted_duel_attack_is_accepted_fails_naming_duel_seat_and_action() {
            // At the fuzz's I8 stride, seed 7's cards may leave no sampled attack to forge.
            let outcome = fuzz_duos_seed_every_state(7, accepts_forged_attack, |_, _, _, _| {});
            let error = outcome.error.clone().expect("seed 7 fails");
            assert!(duos_signature(&error).starts_with("[invariant] "), "{error}");
            let lines = failure_lines(&[outcome], &Forcing::default());
            assert_eq!(lines.len(), 1, "{lines:?}");
            let line = &lines[0];
            assert!(line.starts_with("seed 7: at step "), "{line}");
            assert!(line.contains(": duel "), "{line}");
            assert!(line.contains("I8 unlisted attack accepted: "), "{line}");
            assert!(
                DUOS_SEATS
                    .into_iter()
                    .any(|seat| line.contains(&format!("accepted: {seat} may attack "))),
                "{line}"
            );
            assert!(
                line.contains("though duos_legal_actions does not list it"),
                "{line}"
            );
        }

        #[test]
        fn i8_a_duos_seed_played_through_duos_reduce_passes_the_unlisted_check() {
            let outcome = fuzz_duos_seed_every_state(7, duos_reduce, |_, _, _, _| {});
            assert_eq!(
                failure_lines(&[outcome], &Forcing::default()),
                Vec::<String>::new()
            );
        }
    }

    mod duos_endings_emote {
        use jackioh_engine::duos_view_for;
        use jackioh_engine::testkit::{check_duos_view_redaction, clear_overrides};

        use super::*;
        use crate::fuzz::tests::fuzz_endings_channel::{LISTENER, install_listener};

        /// The seeds the search plays: the 1v1 channel tests' width.
        const EMOTE_SEEDS: u32 = 400;

        #[test]
        fn a_planted_listener_s_opponent_emotes_through_the_duos_channel_and_all_four_views_hold() {
            install_listener();
            let _preview = preview_every_set();
            // The overrides are this thread's, so the seeds run here, not under rayon.
            let emoted = (1..=EMOTE_SEEDS)
                .filter(|seed| duos_takes_endings(*seed))
                .find(|&seed| {
                    let mut options = duos_options_for_seed(seed);
                    // Decks hold no duplicates (§2.6 L3): one listener to a deck.
                    for deck in [
                        &mut options.decks.a1,
                        &mut options.decks.a2,
                        &mut options.decks.b1,
                        &mut options.decks.b2,
                    ] {
                        deck[0] = LISTENER.to_string();
                    }
                    let run = play_duos_game_from(seed, options, duos_reduce, |_, _, _, _| {})
                        .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
                    check_duos_run_and_restart(seed, &run, duos_reduce)
                        .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
                    let Some(at) = run.log.iter().position(|action| {
                        matches!(
                            action.body,
                            DuosActionBody::Duel {
                                body: ActionBody::Emote { .. }
                            }
                        )
                    }) else {
                        return false;
                    };
                    let folded = duos_fold(&DuosReplayInput {
                        options: run.options.clone(),
                        log: run.log[..=at].to_vec(),
                    });
                    assert_eq!(folded.refused_at, None, "seed {seed}");
                    let after = folded.state;
                    for seat in DUOS_SEATS {
                        assert_eq!(
                            check_duos_view_redaction(&duos_view_for(&after, seat)),
                            Vec::<String>::new(),
                            "seed {seed}: {seat}'s view after the emote at step {at}"
                        );
                    }
                    // R1127: the sender's duel hears emotes, and its teammate's view says so too.
                    let sender = run.log[at].seat;
                    assert_eq!(duos_view_for(&after, sender).own.emotes_heard, Some(true));
                    assert_eq!(
                        duos_view_for(&after, sender.teammate()).teammate.emotes_heard,
                        Some(true)
                    );
                    true
                });
            clear_overrides();
            assert!(
                emoted.is_some(),
                "no planted channel game of seeds 1..={EMOTE_SEEDS} logged an emote"
            );
        }
    }
}
