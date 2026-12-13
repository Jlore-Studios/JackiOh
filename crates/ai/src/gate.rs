//! The quality gates (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B28–B31, SPEC §9.9): three matchups, each a run of seeded
//! games in which the subject (the AI, or the Hard AI) alternates seats, every game folded back from
//! its log to prove it replays. The gate tests turn a report into a pass or a fail; this module plays,
//! measures and says how many wins a run needs (`gate_needed`). A tuner reruns one losing seed with
//! `game_config(matchup, n, …)`.

use std::ops::Index;

use jackioh_engine::config::AI_DIFFICULTY;
use jackioh_engine::{
    GameOverReason, Handicap, PerPlayer, PerPlayerOpt, PlayerId, Rng, SetName, Winner, fold, hash_state,
};
use serde::{Deserialize, Serialize};

use crate::deck::{AiDeckOptions, build_ai_deck};
use crate::match_::{
    MatchConfig, MatchDecisionRow, MatchHooks, MatchRecord, MatchSetup, SeatController, play_match, seated,
};
use crate::shadow_ban::{FIXTURE_BANNED_IDS, fixture_gated_sets};
use crate::types::SearchBudget;

/// `"ai-vs-random" | "ai-vs-greedy" | "hard-vs-easy"`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Matchup {
    #[serde(rename = "ai-vs-random")]
    AiVsRandom,
    #[serde(rename = "ai-vs-greedy")]
    AiVsGreedy,
    #[serde(rename = "hard-vs-easy")]
    HardVsEasy,
}

impl Matchup {
    pub const ALL: &'static [Matchup] = &[Matchup::AiVsRandom, Matchup::AiVsGreedy, Matchup::HardVsEasy];

    pub fn as_str(self) -> &'static str {
        match self {
            Matchup::AiVsRandom => "ai-vs-random",
            Matchup::AiVsGreedy => "ai-vs-greedy",
            Matchup::HardVsEasy => "hard-vs-easy",
        }
    }
}

/// One value per matchup, serialized `{ "ai-vs-random": …, … }`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ByMatchup<T> {
    #[serde(rename = "ai-vs-random")]
    pub ai_vs_random: T,
    #[serde(rename = "ai-vs-greedy")]
    pub ai_vs_greedy: T,
    #[serde(rename = "hard-vs-easy")]
    pub hard_vs_easy: T,
}

impl<T> Index<Matchup> for ByMatchup<T> {
    type Output = T;

    fn index(&self, matchup: Matchup) -> &T {
        match matchup {
            Matchup::AiVsRandom => &self.ai_vs_random,
            Matchup::AiVsGreedy => &self.ai_vs_greedy,
            Matchup::HardVsEasy => &self.hard_vs_easy,
        }
    }
}

/// `AI_GATE`'s shape.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiGate {
    /// Frozen seed series `${seedSeries}:${matchup}:${n}`. `gate:v3` re-deals decks around R635
    /// (cast on draw shuffled after mulligan, #832).
    pub seed_series: &'static str,
    /// Seeds per matchup in test runs under `gate_needed`.
    pub smoke_seeds: i32,
    /// What `pnpm ai:gate` (JACKIOH_AI_GATE=full) runs.
    pub full_seeds: ByMatchup<i32>,
    /// Win share floors per matchup: the brief's, but Hard against Easy's, which the user lowered from
    /// the brief's 80% (R4132001).
    pub brief_rate: ByMatchup<f64>,
    /// Measured win rate on tuning deals; lowering requires user sign-off (SPEC §9.9).
    pub measured_rate: ByMatchup<f64>,
    /// Max false-alarm probability from deal variance alone (SPEC §9.9).
    pub false_alarm: f64,
    /// SPEC §9.9: max decision time at AI_BUDGET on development machine.
    pub max_decision_ms: f64,
    /// Games replayed by timing gate.
    pub perf_smoke_games: i32,
    pub perf_full_games: i32,
    /// Max repeats per decision; stops at the first run under `max_decision_ms`.
    pub perf_repeats: i32,
    /// Timing gate yardstick games timed alongside decisions to normalize machine speed.
    pub calibration_games: i32,
    /// The yardstick's time on the development machine, alone.
    pub calibration_ref_ms: f64,
    /// #1240: max decision time at AI_BUDGET on pinned positions (`tests/fixtures/pinned-*.json`, #1337).
    pub pinned_decision_ms: f64,
}

pub const AI_GATE: AiGate = AiGate {
    seed_series: "gate:v3",
    smoke_seeds: 20,
    full_seeds: ByMatchup {
        ai_vs_random: 100,
        ai_vs_greedy: 50,
        hard_vs_easy: 50,
    },
    brief_rate: ByMatchup {
        ai_vs_random: 0.95,
        ai_vs_greedy: 0.7,
        // R4132001: 15 of the smoke run's 20 and 38 of the full run's 50, not the brief's 16 and 40.
        hard_vs_easy: 0.75,
    },
    measured_rate: ByMatchup {
        // R4513000: measured on 50 fresh tuning deals per matchup.
        ai_vs_random: 1.0,
        ai_vs_greedy: 0.92,
        hard_vs_easy: 0.94,
    },
    false_alarm: 0.05,
    max_decision_ms: 1500.0,
    perf_smoke_games: 1,
    perf_full_games: 6,
    perf_repeats: 3,
    calibration_games: 2,
    calibration_ref_ms: 72.0,
    pinned_decision_ms: 1000.0,
};

/// The series tuning runs play, so no tuned seed is a gate seed.
pub const AI_TUNING_SERIES: &str = "tune";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GateGame {
    pub seed: String,
    pub subject_seat: PlayerId,
    pub record: MatchRecord,
    pub won: bool,
    pub replay_hash: String,
    pub replay_errors: i32,
}

impl GateGame {
    /// R7024000: the rows of the subject's own decisions, in order.
    pub fn subject_rows(&self) -> impl Iterator<Item = &MatchDecisionRow> {
        self.record
            .decision_rows
            .iter()
            .filter(|row| row.seat == self.subject_seat)
    }
}

/// Matchup gate results evaluated against `gate_needed`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GateReport {
    pub matchup: Matchup,
    pub games: Vec<GateGame>,
    pub wins: i32,
    pub turn_cap_draws: i32,
    pub rate: f64,
}

/// P(X ≥ k) for X ~ Binomial(n, p), summed exactly over the distribution of n trials.
pub fn binomial_tail(n: i32, p: f64, k: i32) -> f64 {
    let mut dist: Vec<f64> = vec![1.0];
    for _trial in 0..n {
        let mut next: Vec<f64> = vec![0.0; dist.len() + 1];
        for (wins, q) in dist.iter().enumerate() {
            next[wins] += q * (1.0 - p);
            next[wins + 1] += q * p;
        }
        dist = next;
    }
    dist.iter().skip(k.max(0) as usize).fold(0.0, |sum, q| sum + q)
}

/// Wins needed for `matchup` given an arbitrary win rate: max k where
/// P(Binomial(games, rate) >= k) >= 1 - false_alarm, capped at ceil(brief_rate * games).
pub fn gate_needed_with_rate(matchup: Matchup, games: i32, rate: f64) -> i32 {
    let mut k = 0;
    while k < games && binomial_tail(games, rate, k + 1) >= 1.0 - AI_GATE.false_alarm {
        k += 1;
    }
    k.min((AI_GATE.brief_rate[matchup] * f64::from(games)).ceil() as i32)
}

/// Wins needed for `matchup`: `gate_needed_with_rate` at its `measured_rate` (SPEC §9.9).
pub fn gate_needed(matchup: Matchup, games: i32) -> i32 {
    gate_needed_with_rate(matchup, games, AI_GATE.measured_rate[matchup])
}

/// Game n (1-based): the subject sits p1 when n is odd and p2 when n is even.
pub fn subject_seat_of(n: i32) -> PlayerId {
    if n % 2 == 1 { PlayerId::P1 } else { PlayerId::P2 }
}

/// The seat the subject plays against, per matchup.
fn opponent_controller(matchup: Matchup, budget: SearchBudget) -> SeatController {
    match matchup {
        Matchup::AiVsRandom => SeatController::Random,
        Matchup::AiVsGreedy => SeatController::Greedy,
        Matchup::HardVsEasy => SeatController::Ai {
            budget: Some(budget),
            skill: None,
        },
    }
}

/// Configures game n of a matchup with alternating seats and handicap decks (shadow ban R186).
pub fn game_config(matchup: Matchup, n: i32, budget: SearchBudget, series: &str) -> MatchConfig {
    game_config_with_banned(matchup, n, budget, series, None, None)
}

/// #1113, R5678004: game n from the frozen fixture pool (`FIXTURE_BANNED_IDS`, `FIXTURE_SETS`).
pub fn fixture_game_config(matchup: Matchup, n: i32, budget: SearchBudget, series: &str) -> MatchConfig {
    game_config_with_banned(
        matchup,
        n,
        budget,
        series,
        Some(FIXTURE_BANNED_IDS.iter().map(|id| id.to_string()).collect()),
        Some(fixture_gated_sets()),
    )
}

/// `game_config` dealing `banned` and `gated`: `None` is the live shadow ban (R186) or gate (R1390),
/// `Some` the list named.
fn game_config_with_banned(
    matchup: Matchup,
    n: i32,
    budget: SearchBudget,
    series: &str,
    banned: Option<Vec<String>>,
    gated: Option<Vec<SetName>>,
) -> MatchConfig {
    let seed = format!("{series}:{}:{n}", matchup.as_str());
    let subject_seat = subject_seat_of(n);
    let other_seat = subject_seat.opponent();

    let subject_handicap = if matchup == Matchup::HardVsEasy {
        AI_DIFFICULTY.hard
    } else {
        AI_DIFFICULTY.easy
    };
    let other_handicap = AI_DIFFICULTY.easy;

    let deck_for = |seat: PlayerId, handicap: &Handicap| -> Vec<String> {
        build_ai_deck(
            &mut Rng::new(&format!("{seed}:deck:{}", seat.as_str()), 0),
            handicap.deck_size,
            &AiDeckOptions {
                mana_cap: Some(handicap.mana_cap),
                banned: banned.clone(),
                gated_sets: gated.clone(),
                ..AiDeckOptions::default()
            },
        )
    };
    let subject_deck = deck_for(subject_seat, &subject_handicap);
    let other_deck = deck_for(other_seat, &other_handicap);

    let subject_controller = SeatController::Ai {
        budget: Some(budget),
        skill: None,
    };
    let (p1, p2) = seated(
        subject_seat,
        subject_controller,
        opponent_controller(matchup, budget),
    );
    let (p1_handicap, p2_handicap) = seated(subject_seat, subject_handicap, other_handicap);

    MatchConfig {
        decks: seated(subject_seat, subject_deck, other_deck),
        handicaps: Some(PerPlayerOpt {
            p1: Some(p1_handicap),
            p2: Some(p2_handicap),
        }),
        controllers: PerPlayer { p1, p2 },
        max_actions: None,
        seed,
        setup: MatchSetup::default(),
    }
}

/// Plays the listed matchup games, folded to record replay hash and errors against `gate_needed`.
pub fn run_gate_games(matchup: Matchup, numbers: &[i32], budget: SearchBudget) -> GateReport {
    run_games(matchup, numbers, budget, AI_GATE.seed_series, game_config)
}

/// Plays the listed matchup games on the tuning series (`AI_TUNING_SERIES`).
pub fn run_tuning_gate_games(matchup: Matchup, numbers: &[i32], budget: SearchBudget) -> GateReport {
    run_games(matchup, numbers, budget, AI_TUNING_SERIES, game_config)
}

/// #1113: `run_gate_games` using the frozen fixture pool.
pub fn run_fixture_gate_games(matchup: Matchup, numbers: &[i32], budget: SearchBudget) -> GateReport {
    run_games(matchup, numbers, budget, AI_GATE.seed_series, fixture_game_config)
}

/// Plays `config` under `hooks` and folds it back from its log. A hook that only watches (R7024000) leaves
/// the game as the plain gate plays it.
pub fn play_gate_game(config: MatchConfig, subject_seat: PlayerId, hooks: &mut MatchHooks) -> GateGame {
    let record = play_match(&config, hooks);
    let replayed = fold(&config.fold_args(record.log.clone()));
    let won = record
        .result
        .is_some_and(|result| result.winner.player() == Some(subject_seat));
    GateGame {
        seed: config.seed,
        subject_seat,
        won,
        replay_hash: hash_state(&replayed.state),
        replay_errors: replayed.errors.len() as i32,
        record,
    }
}

/// The games `config_for` deals, each folded with its handicaps to fill replay_hash/replay_errors.
fn run_games(
    matchup: Matchup,
    numbers: &[i32],
    budget: SearchBudget,
    series: &str,
    config_for: fn(Matchup, i32, SearchBudget, &str) -> MatchConfig,
) -> GateReport {
    let mut games: Vec<GateGame> = Vec::new();
    for &n in numbers {
        let config = config_for(matchup, n, budget, series);
        games.push(play_gate_game(
            config,
            subject_seat_of(n),
            &mut MatchHooks::default(),
        ));
    }

    let wins = games.iter().filter(|game| game.won).count() as i32;
    let turn_cap_draws = games
        .iter()
        .filter(|game| {
            game.record.result.is_some_and(|result| {
                result.winner == Winner::Draw && result.reason == GameOverReason::TurnCap
            })
        })
        .count() as i32;
    let rate = if !games.is_empty() {
        f64::from(wins) / games.len() as f64
    } else {
        0.0
    };
    GateReport {
        matchup,
        games,
        wins,
        turn_cap_draws,
        rate,
    }
}

/// Partitions `total` games into interleaved shards of stride `count`.
pub fn gate_shard_games(total: i32, index: i32, count: i32) -> Vec<i32> {
    let mut numbers: Vec<i32> = Vec::new();
    let mut n = index;
    while n <= total {
        numbers.push(n);
        n += count;
    }
    numbers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        AI_MULLIGAN, AI_MULLIGAN_TRIBUTE_ALLOWANCE, AI_REPLY, AI_SEARCH, AI_WRAP_UP_SHARE,
        DUOS_GATE_GAMES_SMOKE, DUOS_GATE_GREEDY_WIN_FLOOR, DUOS_GATE_WIN_FLOOR,
    };

    /// #6534: the quality gates' sizes and pass bars are SPEC's literals, so a retune or a
    /// refactor that moves a count without updating the spec fails here. SPEC §9.9 states the
    /// three matchups' full runs (100/50/50 games), the smoke run's first 20 of each, and the
    /// six `gate_needed` counts (95/100, 19/20, 35/50, 14/20, 38/50, 15/20); SPEC §13.7 states
    /// the Duos gate's 20 games and its 80%/70% floors. Hard-coded throughout: deriving a floor
    /// from the constants under test would still pass when the floor is lowered.
    #[test]
    fn gate_counts_and_floors_match_spec_9_9_and_13_7() {
        assert_eq!(AI_GATE.smoke_seeds, 20);
        assert_eq!(AI_GATE.full_seeds[Matchup::AiVsRandom], 100);
        assert_eq!(AI_GATE.full_seeds[Matchup::AiVsGreedy], 50);
        assert_eq!(AI_GATE.full_seeds[Matchup::HardVsEasy], 50);

        assert_eq!(gate_needed(Matchup::AiVsRandom, 100), 95);
        assert_eq!(gate_needed(Matchup::AiVsRandom, 20), 19);
        assert_eq!(gate_needed(Matchup::AiVsGreedy, 50), 35);
        assert_eq!(gate_needed(Matchup::AiVsGreedy, 20), 14);
        assert_eq!(gate_needed(Matchup::HardVsEasy, 50), 38);
        assert_eq!(gate_needed(Matchup::HardVsEasy, 20), 15);

        assert_eq!(DUOS_GATE_GAMES_SMOKE, 20);
        assert_eq!(DUOS_GATE_WIN_FLOOR, 0.8);
        assert_eq!(DUOS_GATE_GREEDY_WIN_FLOOR, 0.7);
    }

    /// SPEC §9.9 states the opponent's reply takes at most `AI_REPLY.max_steps` (12) steps, of
    /// which the cards and Activates below take at most `AI_REPLY.play_steps` (6), and a turn
    /// whose steps run out ends in up to `AI_REPLY.close_steps` (3) more steps, trying at most
    /// `AI_REPLY.visible_activations` (4) face-up Activate uses. Hard-coded: reading the
    /// constants would still pass a retune.
    #[test]
    fn ai_reply_steps_match_spec_9_9() {
        assert_eq!(AI_REPLY.max_steps, 12);
        assert_eq!(AI_REPLY.play_steps, 6);
        assert_eq!(AI_REPLY.close_steps, 3);
        assert_eq!(AI_REPLY.visible_activations, 4);
    }

    /// SPEC §9.9 states the wrap-up at `AI_WRAP_UP_SHARE` (60%) of the host's limit, the mulligan
    /// returning cards costing more than 3 (a Tribute card costing the larger of its cost and X
    /// plus one), and the fat-state floors of 150 nodes with 60 of them the lethal solver's.
    /// Hard-coded: deriving a floor from the constant under test would still pass when lowered.
    #[test]
    fn ai_wrap_up_mulligan_and_fat_floors_match_spec_9_9() {
        assert_eq!(AI_WRAP_UP_SHARE, 0.6);
        assert_eq!(AI_MULLIGAN.keep_max_cost, 3);
        assert_eq!(AI_MULLIGAN_TRIBUTE_ALLOWANCE, 1);
        assert_eq!(AI_SEARCH.fat_min_nodes, 150);
        assert_eq!(AI_SEARCH.fat_min_lethal, 60);
    }

    /// SPEC §9.9 states one decision at the browser's budget takes under 1.5 s on the
    /// development machine, held by `AI_GATE.max_decision_ms`. Hard-coded like the gate counts.
    #[test]
    fn ai_gate_max_decision_ms_matches_spec_9_9() {
        assert_eq!(AI_GATE.max_decision_ms, 1500.0);
    }
}
