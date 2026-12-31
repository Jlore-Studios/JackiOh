//! The shadow-ban sweep (R186, R390, B25, docs/classic-sets.md B4.4, SURFACE §12): forces each card into AI
//! decks against greedy baselines at AI_SWEEP.tiers (Easy, Hard) over two passes (R390), flagging
//! `neverPlayed`, `selfHarm`, `selfKill`, `error` and `timeout`; slow decisions are re-timed against the
//! perf gate (R977000). Each card is swept on its base and Radiant face (#4466), each judged on its own
//! games (R8416000). B25 is in
//! https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md

use std::ops::{Deref, DerefMut};
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::{
    AI_DIFFICULTY, ActionBody, CostOptions, DeckMark, Difficulty, GameEvent, GameState, OffFieldZone,
    PerPlayer, PerPlayerOpt, Phase, PlayerId, Rng, casts_on_draw, create_rng, effective_cost, find_instance,
    identity_of, legal_actions, opponent_of, zone_cards,
};
use serde::{Deserialize, Serialize};

use crate::config::{AI_EVAL, AI_GATE_BUDGET, AI_HELD_UNSUPPORTED, AI_HELD_WHILE_DOOMED, AI_LAST_RESORT};
use crate::deck::{AiDeckBoost, AiDeckOptions, build_ai_deck};
use crate::evaluate::{NextSwing, evaluate};
use crate::gate::subject_seat_of;
use crate::match_::{
    MatchConfig, MatchHooks, MatchRecord, MatchSetup, SeatController, ThrownError, play_match, seated,
};
use crate::shadow_ban::SHADOW_BAN_IDS;
use crate::simulate::panic_message;
use crate::types::SearchBudget;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum SweepFlag {
    Error,
    Timeout,
    NeverPlayed,
    SelfHarm,
    SelfKill,
}

impl SweepFlag {
    pub fn as_str(self) -> &'static str {
        match self {
            SweepFlag::Error => "error",
            SweepFlag::Timeout => "timeout",
            SweepFlag::NeverPlayed => "neverPlayed",
            SweepFlag::SelfHarm => "selfHarm",
            SweepFlag::SelfKill => "selfKill",
        }
    }
}

/// #4466: the face a sweep deals its forced card on (Radiant by a deck mark, R2702000); filler is base.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SweepFace {
    #[default]
    Base,
    Radiant,
}

impl SweepFace {
    /// Every face, in the order a sweep plays them.
    pub const ALL: [SweepFace; 2] = [SweepFace::Base, SweepFace::Radiant];

    pub fn as_str(self) -> &'static str {
        match self {
            SweepFace::Base => "base",
            SweepFace::Radiant => "radiant",
        }
    }

    fn is_base(&self) -> bool {
        *self == SweepFace::Base
    }

    /// R8416000: the card's other face.
    pub fn other(self) -> SweepFace {
        match self {
            SweepFace::Base => SweepFace::Radiant,
            SweepFace::Radiant => SweepFace::Base,
        }
    }
}

impl std::fmt::Display for SweepFace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// `AI_SWEEP`'s shape (SURFACE §4.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiSweep {
    pub tiers: &'static [Difficulty],
    pub seeds_per_card: i32,
    pub decision_ms: i32,
    /// R5248000: a re-timed decision counts only above `decision_ms` × this (the re-timer's spread, 1,756 to
    /// 2,242 ms on one decision, straddles it).
    pub retime_margin: f64,
    pub max_actions: i32,
    /// R2425000: pass 1's neverPlayed needs this many playable turns.
    pub min_affordable_turns: i32,
    pub self_harm_delta: f64,
    /// selfHarm needs this many plays, so one play into a trap bans nothing.
    pub min_harm_plays: i32,
    pub seeds_per_card_at_risk: i32,
    /// R390: pass 2's filler multiplies each at-risk card's weight by this (as AI_DECK.themeBoost); whole,
    /// so `AiDeckOptions.boost.by` reads it as any number type.
    pub at_risk_boost: i32,
    /// R390, R2425000: a neverPlayed ban needs this many playable turns over pass 2, and no play.
    pub ban_affordable_turns: i32,
    /// R8416000: that ban also needs `(1 - p)^n` at or below this, `p` the other face's pass-2 play rate.
    pub never_played_odds: f64,
    pub ban_harm_plays: i32,
    /// R390: selfKill needs this many losing plays; half puts a card at risk.
    pub min_losing_plays: i32,
    /// R390, R601: a selfKill ban needs this many lost games over pass 2.
    pub ban_losing_plays: i32,
}

pub const AI_SWEEP: AiSweep = AiSweep {
    tiers: &[Difficulty::Easy, Difficulty::Hard],
    seeds_per_card: 8,
    decision_ms: 2000,
    retime_margin: 1.25,
    max_actions: 600,
    min_affordable_turns: 3,
    self_harm_delta: -40.0,
    min_harm_plays: 4,
    seeds_per_card_at_risk: 24,
    at_risk_boost: 4,
    ban_affordable_turns: 6,
    never_played_odds: 0.05,
    ban_harm_plays: 8,
    min_losing_plays: 2,
    ban_losing_plays: 4,
};

pub fn retime_limit_ms() -> f64 {
    f64::from(AI_SWEEP.decision_ms) * AI_SWEEP.retime_margin
}

pub fn retimed_over_limit(ms: f64) -> bool {
    ms > retime_limit_ms()
}

/// R5248000: what a finished game adds to the tallies: its errors, and 1 if still running at maxActions
/// (a game a throw ended is already an error). R5679004: only `ai_seat`'s refused actions count; the
/// greedy seat plays on a world it guessed, so its refusals are its guesses, not the card's errors.
pub fn record_counts(record: &MatchRecord, ai_seat: PlayerId) -> (i32, i32) {
    let errors = record.thrown.len() as i32
        + record
            .rejected
            .iter()
            .filter(|refused| refused.seat == ai_seat)
            .count() as i32
        + record.fallbacks
        + record.sim_panics as i32;
    let capped = i32::from(record.result.is_none() && record.thrown.is_empty());
    (errors, capped)
}

/// The first error `record_counts` charged to a game, for a person to replay it (triage only: no flag,
/// threshold or ban reads it, and no run's is compared with another's, for a message can vary with the
/// clock, R5679005): the first thrown error, else `ai_seat`'s first refused action, else the first
/// search panic a decision caught, else the first fallback row's action. It reads only what
/// `record_counts` counts, so the greedy seat's refusals stay out (R5679004). A fallback row with no
/// action names nothing, and an empty or timeout-only record still yields `None`.
pub fn first_error_of(record: &MatchRecord, ai_seat: PlayerId) -> Option<ThrownError> {
    if let Some(thrown) = record.thrown.first() {
        return Some(thrown.clone());
    }
    if let Some(refused) = record.rejected.iter().find(|refused| refused.seat == ai_seat) {
        return Some(ThrownError {
            seat: refused.seat,
            message: format!(
                "refused \"{}\": {}",
                refused.action.action_type().as_str(),
                refused.error
            ),
        });
    }
    if let Some(caught) = record.first_sim_panic.as_ref() {
        return Some(ThrownError {
            seat: caught.seat,
            message: format!("search panic: {}", caught.message),
        });
    }
    record
        .decision_rows
        .iter()
        .filter(|row| row.fallback)
        .filter_map(|row| {
            row.action.as_ref().map(|action| ThrownError {
                seat: row.seat,
                message: format!("fallback \"{}\"", action.action_type().as_str()),
            })
        })
        .next()
}

fn is_zero(count: &i32) -> bool {
    *count == 0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SweepStats {
    pub def_id: String,
    /// #4466: the face dealt; absent on a base line, so an older line reads as base.
    #[serde(default, skip_serializing_if = "SweepFace::is_base")]
    pub face: SweepFace,
    pub games: i32,
    pub drawn_games: i32,
    /// R186: AI turn starts with the card affordable in hand, and its turns played from hand those missed
    /// (R8153000, R8301000).
    pub affordable_turns: i32,
    /// R6622000: 1 per game in which the AI seat drew the card as a cast-on-draw card and its cast resolved,
    /// so a card that never sits in a hand still has evidence. A zero count is left out of the line, so a
    /// line with none reads as it did before.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub draw_cast_games: i32,
    /// R2425000: AI turn starts on which `legal_actions` listed a play of the card from any zone
    /// (R8301000), and turns the AI played it on that their start did not count (R8153000).
    #[serde(default)]
    pub playable_turns: i32,
    pub plays: i32,
    /// R6496000: the AI seat's `Activate` actions on an instance of the card, on any turn. Report only.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub uses: i32,
    /// R6496000: plays whose instance the AI then Activated before that turn ended, once per play.
    /// Report only. A zero count is left out of the line, so a line with none reads as it did before.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub landed_uses: i32,
    pub errors: i32,
    pub timeouts: i32,
    /// R977000: timeouts before the re-timer: every decision the clock found slow, every game past
    /// maxActions.
    #[serde(default)]
    pub raw_timeouts: i32,
    /// R5248000: games still running at maxActions, also counted in `timeouts` and `raw_timeouts`.
    #[serde(default)]
    pub capped_games: i32,
    /// R390: over the plays after which the game went on.
    pub eval_delta_sum: f64,
    pub eval_delta_count: i32,
    /// R390: plays on which the AI lost the game, out of the mean (selfKill's count).
    #[serde(default)]
    pub losing_plays: i32,
    /// R390: plays on which the AI won the game, out of the mean.
    #[serde(default)]
    pub winning_plays: i32,
}

/// The first game of a sweep line that erred or timed out, to replay that one game: the line's first game
/// that erred, else its first that timed out. `error` is that game's first error (`first_error_of`), absent
/// when it has no message (a fallback row with no action names nothing, or a game that only timed
/// out). Triage only: no flag, threshold or ban reads it and no run's is compared with another's, for
/// a message can vary with the clock (R5679005).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SweepFirstFailure {
    pub seed: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ThrownError>,
}

/// A sweep line's first decision counted slow after its re-timing (R977000), in play order: its game, its turn
/// and which of the AI seat's decisions in that game it was, from 1. Triage only, as `SweepFirstFailure`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SweepFirstSlow {
    pub seed: String,
    pub turn: i32,
    pub decision: i32,
}

/// One card at one tier. `unswept` (`never_swept`): never once affordable in hand, draw-cast (R6622000) nor
/// played (R8153000), so its games say nothing about whether the AI can play it (a report, not a ban flag).
/// Derefs to its flattened stats.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SweepResult {
    #[serde(flatten)]
    pub stats: SweepStats,
    pub tier: Difficulty,
    pub flags: Vec<SweepFlag>,
    pub unswept: bool,
    /// The first game that erred or timed out; absent when no game failed, and in an older slice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_failure: Option<SweepFirstFailure>,
    /// Absent when no decision was still slow re-timed, and in an older slice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_slow: Option<SweepFirstSlow>,
}

impl Deref for SweepResult {
    type Target = SweepStats;

    fn deref(&self) -> &SweepStats {
        &self.stats
    }
}

impl DerefMut for SweepResult {
    fn deref_mut(&mut self) -> &mut SweepStats {
        &mut self.stats
    }
}

/// R390: an error or timeout in a pass-2 game, listed against an at-risk card dealt as filler. It bans only
/// the forced card; the suspect is banned only if its own games repeat it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SweepSuspect {
    pub def_id: String,
    pub seed: String,
    pub forced: String,
    pub errors: i32,
    pub timeouts: i32,
    /// The suspect game's first error (its seed is `seed`); absent when the game has none, and in an
    /// older slice. Triage only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_error: Option<ThrownError>,
}

/// R390: one at-risk card's pass 2 at one tier. `cards` holds every at-risk card dealt in these games, the
/// forced one first, each over its own games; only the forced card's entry counts errors and timeouts,
/// which `suspects` lists against the filler.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SweepPass2 {
    pub forced: String,
    pub tier: Difficulty,
    pub games: i32,
    pub cards: Vec<SweepStats>,
    pub suspects: Vec<SweepSuspect>,
    /// The first game that erred or timed out; absent when no game failed, and in an older slice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_failure: Option<SweepFirstFailure>,
    /// Absent when no decision was still slow re-timed, and in an older slice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_slow: Option<SweepFirstSlow>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SweepVerdict {
    pub def_id: String,
    pub flags: Vec<SweepFlag>,
    pub unswept: bool,
    /// The SHADOW_BAN reason, `"<flags>: <tier>: <what it measured>; …"`, or null; a Radiant face's numbers
    /// are named `<tier> (Radiant)` (#4466).
    pub reason: Option<String>,
    /// R390, R600: the SHADOW_WATCH entry (at risk by its own numbers, and not banned), or null.
    pub watch: Option<String>,
}

/// R977000: a decision the sweep's clock found slower than AI_SWEEP.decisionMs: deciding `state` for `seat`
/// at `budget` on a clone of `rng` repeats it.
#[derive(Clone, Copy)]
pub struct SlowDecision<'a> {
    pub state: &'a GameState,
    pub seat: PlayerId,
    pub budget: SearchBudget,
    pub rng: &'a Rng,
}

/// `sweepCard`'s and `sweepAtRisk`'s options, plus `retime` (R977000).
#[derive(Clone, Copy, Default)]
pub struct SweepOptions<'a> {
    pub seeds: Option<i32>,
    pub now: Option<&'a dyn Fn() -> f64>,
    /// R977000: whether a slow decision is timed again (`cargo jackioh sweep`: against the perf gate's
    /// yardstick); absent, every one counts.
    pub retime: Option<&'a dyn Fn(&SlowDecision<'_>) -> bool>,
    pub tier: Option<Difficulty>,
    /// #1113: ids kept out of the AI's deck; absent, `SHADOW_BAN`'s. A seeded test passes
    /// `FIXTURE_BANNED_IDS`, so a shadow-ban change re-deals none of its games.
    pub banned: Option<&'a [&'a str]>,
    pub face: Option<SweepFace>,
    /// The first game's number, which its seed ends in; absent, 1. A test needing a random roll to land one
    /// way reads one game at a time from it (#848).
    pub first: Option<i32>,
}

const FLAG_ORDER: &[SweepFlag] = &[
    SweepFlag::Error,
    SweepFlag::Timeout,
    SweepFlag::NeverPlayed,
    SweepFlag::SelfHarm,
    SweepFlag::SelfKill,
];

fn mean(stats: &SweepStats) -> f64 {
    stats.eval_delta_sum / f64::from(stats.eval_delta_count.max(1))
}

/// JS `x.toFixed(1)`: Rust's `{:.1}` differs at an exact tie (odd multiple of 0.25; JS rounds away from
/// zero, Rust to even) and at negative zero (JS writes it unsigned).
fn to_fixed_1(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return "0.0".to_string();
    }
    let quarters = x.abs() * 4.0;
    if quarters.fract() == 0.0 && quarters % 2.0 == 1.0 {
        let tenths = (x.abs() * 10.0).round() as i64;
        let sign = if x < 0.0 { "-" } else { "" };
        return format!("{sign}{}.{}", tenths / 10, tenths % 10);
    }
    format!("{x:.1}")
}

/// R10405000: the AI keeps this card in hand by a hold list, so going unplayed is never held against it.
fn held_on_purpose(def_id: &str) -> bool {
    let card = identity_of(def_id);
    AI_LAST_RESORT.contains(&card)
        || AI_HELD_WHILE_DOOMED.contains(&card)
        || AI_HELD_UNSUPPORTED.contains(&card)
}

/// In order: error: errors > 0; timeout: timeouts > 0; neverPlayed: playableTurns >= minAffordableTurns
/// && plays === 0 (R2425000), no held card (R10405000); selfHarm: evalDeltaCount >= minHarmPlays && mean
/// evalDelta < selfHarmDelta; selfKill: losingPlays >= minLosingPlays.
pub fn sweep_flags(stats: &SweepStats) -> Vec<SweepFlag> {
    let mut flags = Vec::new();
    if stats.errors > 0 {
        flags.push(SweepFlag::Error);
    }
    if stats.timeouts > 0 {
        flags.push(SweepFlag::Timeout);
    }
    if stats.playable_turns >= AI_SWEEP.min_affordable_turns
        && stats.plays == 0
        && !held_on_purpose(&stats.def_id)
    {
        flags.push(SweepFlag::NeverPlayed);
    }
    if stats.eval_delta_count >= AI_SWEEP.min_harm_plays && mean(stats) < AI_SWEEP.self_harm_delta {
        flags.push(SweepFlag::SelfHarm);
    }
    if stats.losing_plays >= AI_SWEEP.min_losing_plays {
        flags.push(SweepFlag::SelfKill);
    }
    flags
}

/// R390: the flags at half strength, which put a card at risk: `neverPlayed` when playable on
/// minAffordableTurns turns (R2425000) and played at most once (no held card, R10405000),
/// `selfHarm` below half of selfHarmDelta, `selfKill` on one lost game (half minLosingPlays).
pub fn half_flags(stats: &SweepStats) -> Vec<SweepFlag> {
    let mut flags = Vec::new();
    if stats.playable_turns >= AI_SWEEP.min_affordable_turns
        && stats.plays <= 1
        && !held_on_purpose(&stats.def_id)
    {
        flags.push(SweepFlag::NeverPlayed);
    }
    if stats.eval_delta_count > 0 && mean(stats) < AI_SWEEP.self_harm_delta / 2.0 {
        flags.push(SweepFlag::SelfHarm);
    }
    if stats.losing_plays >= (AI_SWEEP.min_losing_plays / 2).max(1) {
        flags.push(SweepFlag::SelfKill);
    }
    flags
}

pub fn ban_flags(reason: &str) -> Vec<SweepFlag> {
    let head: Vec<&str> = reason.split(':').next().unwrap_or("").split(", ").collect();
    FLAG_ORDER
        .iter()
        .copied()
        .filter(|flag| head.contains(&flag.as_str()))
        .collect()
}

/// R390: the at-risk cards, sorted: every card some tier's pass-1 numbers meet at half strength
/// (`half_flags`) and every card on `ban` or `watch` (SHADOW_BAN, SHADOW_WATCH by default).
pub fn at_risk_ids(pass1: &[SweepResult], ban: &[(&str, &str)], watch: &[(&str, &str)]) -> Vec<String> {
    let mut ids: IndexSet<String> = ban
        .iter()
        .chain(watch.iter())
        .map(|(id, _)| (*id).to_string())
        .collect();
    for result in pass1 {
        if !half_flags(result).is_empty() {
            ids.insert(result.def_id.clone());
        }
    }
    let mut sorted: Vec<String> = ids.into_iter().collect();
    sorted.sort();
    sorted
}

/// R390: the cards pass 2's filler never deals (a known bug is never filler): banned for `error` or
/// `timeout`, or so flagged by pass 1. A card banned for `neverPlayed`, `selfHarm` or `selfKill` is at risk
/// and pass 2's filler lifts its ban.
pub fn pass2_keep_out(pass1: &[SweepResult], ban: &[(&str, &str)]) -> Vec<String> {
    let bug = |flags: &[SweepFlag]| -> bool {
        flags.contains(&SweepFlag::Error) || flags.contains(&SweepFlag::Timeout)
    };
    let mut ids: IndexSet<String> = ban
        .iter()
        .filter(|(_, reason)| bug(&ban_flags(reason)))
        .map(|(id, _)| (*id).to_string())
        .collect();
    for result in pass1 {
        if bug(&result.flags) {
            ids.insert(result.def_id.clone());
        }
    }
    let mut sorted: Vec<String> = ids.into_iter().collect();
    sorted.sort();
    sorted
}

#[derive(Clone, Debug, PartialEq)]
struct Filler {
    banned: Vec<String>,
    /// R390's boost in pass 2's filler: these ids' weights times `by`.
    boost: Option<AiDeckBoost>,
}

struct SweepSetup {
    config: MatchConfig,
    ai_seat: PlayerId,
}

/// Game n of a card's sweep at a tier: the AI on the tier's handicap, greedy on Easy's, the forced card
/// on `face`.
fn sweep_config(
    seed: &str,
    def_id: &str,
    n: i32,
    tier: Difficulty,
    filler: &Filler,
    face: SweepFace,
) -> SweepSetup {
    let ai_seat = subject_seat_of(n);
    let greedy_seat = opponent_of(ai_seat);
    let handicap = AI_DIFFICULTY[tier];
    let easy = AI_DIFFICULTY.easy;

    let banned = filler.banned.iter().filter(|id| id.as_str() != def_id);
    let ai_deck = build_ai_deck(
        &mut create_rng(&format!("{seed}:deck:{ai_seat}"), 0),
        handicap.deck_size,
        &AiDeckOptions {
            include: Some(vec![def_id.to_string()]),
            banned: Some(banned.cloned().collect()),
            mana_cap: Some(handicap.mana_cap),
            boost: filler.boost.clone(),
            ..AiDeckOptions::default()
        },
    );
    // The greedy seat stands in for a human: a random deck ignoring the AI's ban and soft gate (R1390).
    let greedy_deck = build_ai_deck(
        &mut create_rng(&format!("{seed}:deck:{greedy_seat}"), 0),
        easy.deck_size,
        &AiDeckOptions {
            banned: Some(Vec::new()),
            gated_sets: Some(Vec::new()),
            mana_cap: Some(easy.mana_cap),
            ..AiDeckOptions::default()
        },
    );

    // #4466: the Radiant face deals the forced card through its seat's deck mark (R2702000); an AI deck
    // holds distinct ids, so the forced id has one index.
    let mut setup = MatchSetup::default();
    if face == SweepFace::Radiant
        && let Some(index) = ai_deck.iter().position(|id| id.as_str() == def_id)
    {
        let mut marks = PerPlayerOpt::default();
        *marks.slot(ai_seat) = Some(vec![DeckMark {
            index,
            radiant: true,
            upgrades: 0,
        }]);
        setup.deck_marks = Some(marks);
    }

    let ai = SeatController::Ai {
        budget: Some(AI_GATE_BUDGET),
        skill: None,
    };
    let greedy = SeatController::Greedy;
    let (p1_handicap, p2_handicap) = seated(ai_seat, handicap, easy);
    let (p1, p2) = seated(ai_seat, ai, greedy);
    SweepSetup {
        ai_seat,
        config: MatchConfig {
            seed: seed.to_string(),
            decks: seated(ai_seat, ai_deck, greedy_deck),
            handicaps: Some(PerPlayerOpt {
                p1: Some(p1_handicap),
                p2: Some(p2_handicap),
            }),
            controllers: PerPlayer::new(p1, p2),
            max_actions: Some(AI_SWEEP.max_actions as _),
            setup,
        },
    }
}

fn empty_face_stats(def_id: &str, face: SweepFace) -> SweepStats {
    SweepStats {
        def_id: def_id.to_string(),
        face,
        games: 0,
        drawn_games: 0,
        affordable_turns: 0,
        draw_cast_games: 0,
        playable_turns: 0,
        plays: 0,
        uses: 0,
        landed_uses: 0,
        errors: 0,
        timeouts: 0,
        raw_timeouts: 0,
        capped_games: 0,
        eval_delta_sum: 0.0,
        eval_delta_count: 0,
        losing_plays: 0,
        winning_plays: 0,
    }
}

/// Game n's seed (`prefix` "sweep" in pass 1, "sweep2" in pass 2); the base face keeps its pre-face seeds,
/// the Radiant face has its own (#4466).
fn sweep_seed(prefix: &str, tier: Difficulty, def_id: &str, face: SweepFace, n: i32) -> String {
    match face {
        SweepFace::Base => format!("{prefix}:{tier}:{def_id}:{n}"),
        SweepFace::Radiant => format!("{prefix}:{tier}:{def_id}:radiant:{n}"),
    }
}

fn face_label(tier: Difficulty, face: SweepFace) -> String {
    match face {
        SweepFace::Base => format!("{tier}"),
        SweepFace::Radiant => format!("{tier} (Radiant)"),
    }
}

fn tiers_of(pass1: &[SweepResult], pass2: &[SweepPass2]) -> IndexSet<Difficulty> {
    pass1
        .iter()
        .map(|result| result.tier)
        .chain(pass2.iter().map(|result| result.tier))
        .collect()
}

fn add_stats(into: &mut SweepStats, from: &SweepStats) {
    into.games += from.games;
    into.drawn_games += from.drawn_games;
    into.affordable_turns += from.affordable_turns;
    into.draw_cast_games += from.draw_cast_games;
    into.playable_turns += from.playable_turns;
    into.plays += from.plays;
    into.uses += from.uses;
    into.landed_uses += from.landed_uses;
    into.errors += from.errors;
    into.timeouts += from.timeouts;
    into.raw_timeouts += from.raw_timeouts;
    into.capped_games += from.capped_games;
    into.eval_delta_sum += from.eval_delta_sum;
    into.eval_delta_count += from.eval_delta_count;
    into.losing_plays += from.losing_plays;
    into.winning_plays += from.winning_plays;
}

fn holds_card(state: &GameState, seat: PlayerId, def_id: &str) -> bool {
    zone_cards(state, seat, OffFieldZone::Hand)
        .iter()
        .any(|card| card.def_id == def_id)
}

struct SweepGame {
    cards: Vec<SweepStats>,
    errors: i32,
    timeouts: i32,
    raw_timeouts: i32,
    capped_games: i32,
    /// The game's first error (`first_error_of`), or the panic that ended it before it was played.
    error: Option<ThrownError>,
    first_slow: Option<SweepFirstSlow>,
}

/// R390: one play of a card by `seat`, counted in `plays`. A play from or into a finished game stays out of
/// the mean evaluation change (`evaluate` scores one ±AI_EVAL.win and would decide it alone); `seat`
/// winning counts in `winning_plays`, losing in `losing_plays`.
pub fn record_sweep_play(stats: &mut SweepStats, before: &GameState, after: &GameState, seat: PlayerId) {
    stats.plays += 1;
    if before.result.is_some() {
        return;
    }
    match after.result.as_ref().map(|result| result.winner.player()) {
        None => {
            stats.eval_delta_sum += evaluate(after, seat, NextSwing::Enemy, &AI_EVAL)
                - evaluate(before, seat, NextSwing::Enemy, &AI_EVAL);
            stats.eval_delta_count += 1;
        }
        Some(Some(winner)) if winner == seat => stats.winning_plays += 1,
        Some(Some(_)) => stats.losing_plays += 1,
        Some(None) => {}
    }
}

/// R6496000, R8153000: one game's marks: each played instance with the turn it landed, and the last turn each
/// card counted affordable and playable, so a card counts each at most once a turn.
#[derive(Default, Clone, Debug)]
pub struct SweepMarks {
    landed: IndexMap<String, i32>,
    affordable: IndexMap<String, i32>,
    playable: IndexMap<String, i32>,
}

impl SweepMarks {
    pub fn is_empty(&self) -> bool {
        self.landed.is_empty() && self.affordable.is_empty() && self.playable.is_empty()
    }
}

/// Adds one to `count` unless `def_id` was already marked on `turn`, then marks it.
fn count_once(marks: &mut IndexMap<String, i32>, def_id: &str, turn: i32, count: &mut i32) {
    if marks.insert(def_id.to_string(), turn) != Some(turn) {
        *count += 1;
    }
}

/// R6496000: what a play and an Activate by the AI seat add to the sweep's counters. A `Play` of a tracked
/// card from any zone (R8301000) counts in `plays` (`record_sweep_play`), notes its instance with the turn it
/// landed, and counts that turn playable, and affordable when played from hand, if its turn start did not
/// (R8153000); an `Activate` of a tracked card's
/// instance counts in `uses`, and in `landed_uses` once when that instance was played this very turn. Any
/// other action, and any action of the other seat, counts nowhere. No flag reads `uses` or `landed_uses`.
pub fn record_sweep_action(
    cards: &mut [SweepStats],
    marks: &mut SweepMarks,
    before: &GameState,
    after: &GameState,
    seat: PlayerId,
    ai_seat: PlayerId,
    action: &ActionBody,
) {
    if seat != ai_seat {
        return;
    }
    match action {
        ActionBody::Play { instance_id, .. } => {
            let played_def = find_instance(before, instance_id).map(|card| card.def_id.clone());
            if let Some(played_def) = played_def
                && let Some(stats) = cards.iter_mut().find(|entry| entry.def_id == played_def)
            {
                record_sweep_play(stats, before, after, ai_seat);
                marks.landed.insert(instance_id.clone(), before.turn);
                if before.players[ai_seat]
                    .hand
                    .iter()
                    .any(|card| card.id == *instance_id)
                {
                    count_once(
                        &mut marks.affordable,
                        &played_def,
                        before.turn,
                        &mut stats.affordable_turns,
                    );
                }
                count_once(
                    &mut marks.playable,
                    &played_def,
                    before.turn,
                    &mut stats.playable_turns,
                );
            }
        }
        ActionBody::Activate { instance_id, .. } => {
            let used_def = find_instance(before, instance_id).map(|card| card.def_id.as_str());
            if let Some(used_def) = used_def
                && let Some(stats) = cards.iter_mut().find(|entry| entry.def_id == used_def)
            {
                stats.uses += 1;
                if marks.landed.shift_remove(instance_id.as_str()) == Some(before.turn) {
                    stats.landed_uses += 1;
                }
            }
        }
        _ => {}
    }
}

/// R2425000: one AI turn start, counted into each of `cards`: an affordable turn when `seat` holds an
/// instance in hand at an `effective_cost` within its mana, a playable turn when `legal_actions` lists a
/// `Play` of one from any zone (R8301000), each marked in `marks`. Runs only when one is in hand or graveyard,
/// the zones `legal_actions` plays from.
pub fn record_sweep_turn(
    cards: &mut [SweepStats],
    marks: &mut SweepMarks,
    state: &GameState,
    seat: PlayerId,
) {
    let side = &state.players[seat];
    let mana = side.mana.current;
    let hand = &side.hand;
    if !cards.iter().any(|stats| {
        hand.iter()
            .chain(side.graveyard.iter())
            .any(|card| card.def_id == stats.def_id)
    }) {
        return;
    }
    let playable: Vec<String> = legal_actions(state, seat)
        .iter()
        .filter_map(|action| match action {
            ActionBody::Play { instance_id, .. } => {
                find_instance(state, instance_id).map(|card| card.def_id.clone())
            }
            _ => None,
        })
        .collect();
    for stats in cards.iter_mut() {
        if hand.iter().any(|card| {
            card.def_id == stats.def_id && effective_cost(state, card, CostOptions::default()) <= mana
        }) {
            count_once(
                &mut marks.affordable,
                &stats.def_id,
                state.turn,
                &mut stats.affordable_turns,
            );
        }
        if playable.contains(&stats.def_id) {
            count_once(
                &mut marks.playable,
                &stats.def_id,
                state.turn,
                &mut stats.playable_turns,
            );
        }
    }
}

/// R186: a card in `seat`'s hand before or after an action was drawn this game, counted once.
pub fn record_sweep_draws(cards: &mut [SweepStats], before: &GameState, after: &GameState, seat: PlayerId) {
    for stats in cards.iter_mut() {
        if stats.drawn_games == 0
            && (holds_card(before, seat, &stats.def_id) || holds_card(after, seat, &stats.def_id))
        {
            stats.drawn_games = 1;
        }
    }
}

/// R6622000: a tracked card the AI seat (`ai_seat`, whoever acted) drew and cast in this action, counted
/// once per game. It counts on the action's `cardResolved` with `onDraw` (R2179002) of an instance that
/// casts on draw (`casts_on_draw`, read before the action, else after it), so a countered cast, a card
/// milled or tutored out of the library, and an ordinary card cast from its deck (R3920001) count nothing.
pub fn record_sweep_draw_casts(
    cards: &mut [SweepStats],
    before: &GameState,
    after: &GameState,
    ai_seat: PlayerId,
) {
    let Some(applied) = after.applied.last() else {
        return;
    };
    for event in &applied.events {
        let GameEvent::CardResolved {
            player,
            instance_id,
            def_id,
            on_draw: Some(true),
            ..
        } = event
        else {
            continue;
        };
        if *player != ai_seat {
            continue;
        }
        let Some(stats) = cards
            .iter_mut()
            .find(|stats| stats.draw_cast_games == 0 && stats.def_id == *def_id)
        else {
            continue;
        };
        let draw_cast = find_instance(before, instance_id)
            .map(|card| casts_on_draw(before, card))
            .or_else(|| find_instance(after, instance_id).map(|card| casts_on_draw(after, card)))
            .unwrap_or(false);
        if draw_cast {
            stats.draw_cast_games = 1;
        }
    }
}

/// R186, R6622000, R8153000: whether these games hold no evidence of the card: never affordable in hand,
/// never draw-cast and never played. The report's Unswept; pass 1's result and the verdict both read it.
pub fn never_swept(stats: &SweepStats) -> bool {
    stats.affordable_turns == 0 && stats.draw_cast_games == 0 && stats.plays == 0
}

/// R2425000: whether `after` is the first main-phase state of a new `seat` turn in a live game, so a
/// turn counts once; `counted_turn`, the last turn counted, then takes `after`'s.
pub fn sweep_turn_starts(counted_turn: &mut Option<i32>, after: &GameState, seat: PlayerId) -> bool {
    let starts = after.result.is_none()
        && after.active == seat
        && after.phase == Phase::Main
        && *counted_turn != Some(after.turn);
    if starts {
        *counted_turn = Some(after.turn);
    }
    starts
}

fn play_sweep_game(
    seed: &str,
    def_id: &str,
    n: i32,
    tier: Difficulty,
    filler: &Filler,
    tracked: &[String],
    options: &SweepOptions,
) -> SweepGame {
    let face = options.face.unwrap_or_default();
    let setup = match catch_unwind(AssertUnwindSafe(|| {
        sweep_config(seed, def_id, n, tier, filler, face)
    })) {
        Ok(setup) => setup,
        // Not deck-legal, or the pool is too small: an error.
        Err(payload) => {
            return SweepGame {
                cards: vec![SweepStats {
                    games: 1,
                    ..empty_face_stats(def_id, face)
                }],
                errors: 1,
                timeouts: 0,
                raw_timeouts: 0,
                capped_games: 0,
                error: Some(ThrownError {
                    seat: subject_seat_of(n),
                    message: format!("dealing the game panicked: {}", panic_message(payload.as_ref())),
                }),
                first_slow: None,
            };
        }
    };
    let SweepSetup { config, ai_seat } = setup;
    let dealt: &Vec<String> = if ai_seat == PlayerId::P1 {
        &config.decks.0
    } else {
        &config.decks.1
    };
    let mut cards: Vec<SweepStats> = tracked
        .iter()
        .filter(|id| dealt.contains(id))
        .map(|id| SweepStats {
            games: 1,
            ..empty_face_stats(
                id,
                if id.as_str() == def_id {
                    face
                } else {
                    SweepFace::Base
                },
            )
        })
        .collect();
    let mut errors = 0;
    let mut timeouts = 0;
    let mut raw_timeouts = 0;
    let mut capped_games = 0;
    let mut counted_turn: Option<i32> = None;
    let mut marks = SweepMarks::default();
    let mut slow_decisions = 0;
    let mut raw_slow_decisions = 0;
    let mut first_slow = None;

    let played = {
        let mut hooks = MatchHooks {
            after_action: Some(Box::new(
                |before: &GameState, after: &GameState, seat: PlayerId, action: &ActionBody| {
                    record_sweep_draws(&mut cards, before, after, ai_seat);
                    record_sweep_draw_casts(&mut cards, before, after, ai_seat);

                    if sweep_turn_starts(&mut counted_turn, after, ai_seat) {
                        record_sweep_turn(&mut cards, &mut marks, after, ai_seat);
                    }

                    record_sweep_action(&mut cards, &mut marks, before, after, seat, ai_seat, action);
                },
            )),
            ..MatchHooks::default()
        };
        if let Some(now) = options.now {
            let retime = options.retime;
            let slow = &mut slow_decisions;
            let raw = &mut raw_slow_decisions;
            let first = &mut first_slow;
            let mut decision = 0;
            hooks.time_decision = Some(Box::new(
                move |state: &GameState, seat: PlayerId, rng: &Rng, run: &mut dyn FnMut()| {
                    let started = now();
                    run();
                    if seat != ai_seat {
                        return;
                    }
                    decision += 1;
                    if now() - started > f64::from(AI_SWEEP.decision_ms) {
                        *raw += 1;
                        let position = SlowDecision {
                            state,
                            seat,
                            budget: AI_GATE_BUDGET,
                            rng,
                        };
                        if retime.is_none_or(|retime| retime(&position)) {
                            *slow += 1;
                            first.get_or_insert_with(|| SweepFirstSlow {
                                seed: seed.to_string(),
                                turn: state.turn,
                                decision,
                            });
                        }
                    }
                },
            ));
        }
        catch_unwind(AssertUnwindSafe(|| play_match(&config, &mut hooks)))
    };
    timeouts += slow_decisions;
    raw_timeouts += raw_slow_decisions;

    let error = match played {
        Ok(record) => {
            let (record_errors, capped) = record_counts(&record, ai_seat);
            errors += record_errors;
            capped_games += capped;
            timeouts += capped;
            raw_timeouts += capped;
            first_error_of(&record, ai_seat)
        }
        Err(payload) => {
            errors += 1;
            Some(ThrownError {
                seat: ai_seat,
                message: format!("the match panicked: {}", panic_message(payload.as_ref())),
            })
        }
    };
    SweepGame {
        cards,
        errors,
        timeouts,
        raw_timeouts,
        capped_games,
        error,
        first_slow,
    }
}

/// The first game of a sweep line that erred, the first that timed out and the first slow decision, in play
/// order.
#[derive(Default)]
struct FirstFailure {
    erred: Option<SweepFirstFailure>,
    slow: Option<SweepFirstFailure>,
    first_slow: Option<SweepFirstSlow>,
}

impl FirstFailure {
    /// Takes one game, in play order: the first that erred and the first that timed out are kept.
    fn note(&mut self, seed: &str, game: &SweepGame) {
        // Before the branch on errors: an erred game can hold the first slow decision.
        if self.first_slow.is_none() {
            self.first_slow.clone_from(&game.first_slow);
        }
        let held = if game.errors > 0 {
            &mut self.erred
        } else if game.timeouts > 0 {
            &mut self.slow
        } else {
            return;
        };
        if held.is_none() {
            *held = Some(SweepFirstFailure {
                seed: seed.to_string(),
                error: game.error.clone(),
            });
        }
    }

    /// The line's first game that erred, else its first that timed out.
    fn into_failure(self) -> Option<SweepFirstFailure> {
        self.erred.or(self.slow)
    }
}

/// R390: the suspects one game of `forced` adds: every other card dealt in it, when it erred or timed out.
fn suspects_of(game: &SweepGame, forced: &str, seed: &str) -> Vec<SweepSuspect> {
    if game.errors + game.timeouts == 0 {
        return Vec::new();
    }
    game.cards
        .iter()
        .filter(|card| card.def_id != forced)
        .map(|card| SweepSuspect {
            def_id: card.def_id.clone(),
            seed: seed.to_string(),
            forced: forced.to_string(),
            errors: game.errors,
            timeouts: game.timeouts,
            first_error: game.error.clone(),
        })
        .collect()
}

/// Pass 1: `seeds` games (default seedsPerCard) of an AI on `tier`'s handicap (default Easy) whose deck
/// holds `defId` on `face` (default base) against greedy on Easy's, at AI_GATE_BUDGET, on seeds
/// `sweep:<tier>:<id>:<n>` (Radiant: `sweep:<tier>:<id>:radiant:<n>`), `n` from `first` (default 1). Other
/// banned cards (`banned`, default `SHADOW_BAN`) stay out of the AI's deck, so none charges its errors here.
pub fn sweep_card(def_id: &str, options: &SweepOptions) -> SweepResult {
    let seeds = options.seeds.unwrap_or(AI_SWEEP.seeds_per_card);
    let tier = options.tier.unwrap_or(Difficulty::Easy);
    let face = options.face.unwrap_or_default();
    let mut stats = empty_face_stats(def_id, face);
    let banned: Vec<&str> = options
        .banned
        .map_or_else(|| SHADOW_BAN_IDS.to_vec(), <[&str]>::to_vec);
    let filler = Filler {
        banned: banned.into_iter().map(str::to_string).collect(),
        boost: None,
    };
    let tracked = [def_id.to_string()];

    let mut failure = FirstFailure::default();
    let first = options.first.unwrap_or(1);
    for n in first..first + seeds {
        let seed = sweep_seed("sweep", tier, def_id, face, n);
        let game = play_sweep_game(&seed, def_id, n, tier, &filler, &tracked, options);
        failure.note(&seed, &game);
        let card = game.cards.into_iter().next().unwrap_or_else(|| SweepStats {
            games: 1,
            ..empty_face_stats(def_id, face)
        });
        add_stats(
            &mut stats,
            &SweepStats {
                errors: game.errors,
                timeouts: game.timeouts,
                raw_timeouts: game.raw_timeouts,
                capped_games: game.capped_games,
                ..card
            },
        );
    }

    let flags = sweep_flags(&stats);
    let unswept = never_swept(&stats);
    SweepResult {
        stats,
        tier,
        flags,
        unswept,
        first_slow: failure.first_slow.take(),
        first_failure: failure.into_failure(),
    }
}

/// R390: pass 2's filler: every at-risk card's weight times `at_risk_boost`, `keep_out` never dealt.
fn pass2_filler(at_risk: &[String], keep_out: &[String]) -> Filler {
    Filler {
        banned: keep_out.to_vec(),
        boost: Some(AiDeckBoost {
            ids: at_risk.to_vec(),
            by: f64::from(AI_SWEEP.at_risk_boost),
        }),
    }
}

fn pass2_seed(def_id: &str, tier: Difficulty, face: SweepFace, n: i32) -> String {
    sweep_seed("sweep2", tier, def_id, face, n)
}

/// Game `n` as `sweep_at_risk` deals it, for a tool that watches its positions (`cargo jackioh declined`),
/// and the AI's seat in it. Panics as that dealing does: a card no deck may hold, or too small a pool.
pub fn pass2_game(
    def_id: &str,
    at_risk: &[String],
    keep_out: &[String],
    tier: Difficulty,
    face: SweepFace,
    n: i32,
) -> (MatchConfig, PlayerId) {
    let seed = pass2_seed(def_id, tier, face, n);
    let filler = pass2_filler(at_risk, keep_out);
    let setup = sweep_config(&seed, def_id, n, tier, &filler, face);
    (setup.config, setup.ai_seat)
}

/// Pass 2 (R390): `seeds` games (default seedsPerCardAtRisk) of `defId`, an `atRisk` card, on `face`
/// (default base), on seeds `sweep2:<tier>:<id>:<n>` (Radiant: `sweep2:<tier>:<id>:radiant:<n>`), `n` from
/// `first` (default 1). Every at-risk card's filler weight is multiplied by atRiskBoost, `keepOut`
/// (`pass2_keep_out`) is never filler, and every at-risk card the AI was dealt is counted.
pub fn sweep_at_risk(
    def_id: &str,
    at_risk: &[String],
    keep_out: &[String],
    options: &SweepOptions,
) -> SweepPass2 {
    let seeds = options.seeds.unwrap_or(AI_SWEEP.seeds_per_card_at_risk);
    let tier = options.tier.unwrap_or(Difficulty::Easy);
    let face = options.face.unwrap_or_default();
    let filler = pass2_filler(at_risk, keep_out);
    let tracked: Vec<String> = std::iter::once(def_id.to_string())
        .chain(at_risk.iter().filter(|id| id.as_str() != def_id).cloned())
        .collect();
    let mut totals: IndexMap<String, SweepStats> = IndexMap::new();
    totals.insert(def_id.to_string(), empty_face_stats(def_id, face));
    let mut suspects: Vec<SweepSuspect> = Vec::new();
    let mut failure = FirstFailure::default();

    let first = options.first.unwrap_or(1);
    for n in first..first + seeds {
        let seed = pass2_seed(def_id, tier, face, n);
        let game = play_sweep_game(&seed, def_id, n, tier, &filler, &tracked, options);
        failure.note(&seed, &game);
        for card in &game.cards {
            let forced = card.def_id == def_id;
            let total = totals
                .entry(card.def_id.clone())
                .or_insert_with(|| empty_face_stats(&card.def_id, card.face));
            add_stats(
                total,
                &SweepStats {
                    errors: if forced { game.errors } else { 0 },
                    timeouts: if forced { game.timeouts } else { 0 },
                    raw_timeouts: if forced { game.raw_timeouts } else { 0 },
                    capped_games: if forced { game.capped_games } else { 0 },
                    ..card.clone()
                },
            );
        }
        suspects.extend(suspects_of(&game, def_id, &seed));
    }

    SweepPass2 {
        forced: def_id.to_string(),
        tier,
        games: seeds,
        cards: totals.into_values().collect(),
        suspects,
        first_slow: failure.first_slow.take(),
        first_failure: failure.into_failure(),
    }
}

pub fn pass2_stats(pass2: &[SweepPass2], def_id: &str, tier: Difficulty, face: SweepFace) -> SweepStats {
    let mut total = empty_face_stats(def_id, face);
    for result in pass2 {
        if result.tier != tier {
            continue;
        }
        for card in &result.cards {
            if card.def_id == def_id && card.face == face {
                add_stats(&mut total, card);
            }
        }
    }
    total
}

fn flag_detail(stats: &SweepStats, flag: SweepFlag, pass2: bool) -> String {
    let over = if pass2 {
        format!(" over {} pass-2 games", stats.games)
    } else {
        String::new()
    };
    match flag {
        SweepFlag::Error => format!(
            "{} engine or search error(s) over {} games",
            stats.errors, stats.games
        ),
        SweepFlag::Timeout => format!(
            "{} decision(s) re-timed over {} ms, {} game(s) past {} actions",
            (stats.timeouts - stats.capped_games).max(0),
            retime_limit_ms(),
            stats.capped_games,
            AI_SWEEP.max_actions
        ),
        SweepFlag::NeverPlayed => format!(
            "affordable in hand on {} turns and playable on {}{over}, never played",
            stats.affordable_turns, stats.playable_turns
        ),
        SweepFlag::SelfHarm => format!(
            "mean evaluate change {} over {} play(s) that did not end the game{over}",
            to_fixed_1(mean(stats)),
            stats.eval_delta_count
        ),
        SweepFlag::SelfKill => format!(
            "lost the game on {} of {} play(s){over}",
            stats.losing_plays, stats.plays
        ),
    }
}

fn numbers_of(stats: &SweepStats) -> String {
    let played = if stats.plays == 0 {
        "never played".to_string()
    } else {
        format!("played {} time(s)", stats.plays)
    };
    let harm = if stats.eval_delta_count == 0 {
        String::new()
    } else {
        format!(", mean evaluate change {}", to_fixed_1(mean(stats)))
    };
    let lost = if stats.losing_plays == 0 {
        String::new()
    } else {
        format!(", lost the game on {} play(s)", stats.losing_plays)
    };
    // R6622000: a card that fires from the deck when drawn has this as its only evidence, so the line names it
    // beside the affordable turns; none, and the line reads as it always did.
    let drawn = if stats.draw_cast_games == 0 {
        String::new()
    } else {
        format!(" (draw-cast in {} games)", stats.draw_cast_games)
    };
    format!(
        "affordable on {} turns{drawn} and playable on {} over {} games, {played}{harm}{lost}",
        stats.affordable_turns, stats.playable_turns, stats.games
    )
}

struct FaceJudgement {
    tier: Difficulty,
    face: SweepFace,
    first: SweepStats,
    second: SweepStats,
    raised: Vec<(SweepFlag, String)>,
    /// R8416000: the odds that spared a face pass 2 never played.
    spared: Option<String>,
}

/// R8416000: the chance of no play on `second`'s playable turns at `other`'s rate, if it gives one.
fn no_play_odds(second: &SweepStats, other: &SweepStats) -> Option<f64> {
    if other.playable_turns < AI_SWEEP.ban_affordable_turns || other.plays == 0 {
        return None;
    }
    let rate = (f64::from(other.plays) / f64::from(other.playable_turns)).min(1.0);
    Some((1.0 - rate).powf(f64::from(second.playable_turns)))
}

/// A card judged at every tier swept, on each face (#4466) over its own games: error and timeout over both
/// passes, neverPlayed, selfHarm and selfKill over pass 2 alone (R390, R2425000, R601, R8416000, R10405000).
fn judge_card(def_id: &str, pass1: &[SweepResult], pass2: &[SweepPass2]) -> Vec<FaceJudgement> {
    let mut judged = Vec::new();
    for tier in tiers_of(pass1, pass2) {
        for face in SweepFace::ALL {
            let mut first = empty_face_stats(def_id, face);
            for result in pass1 {
                if result.tier == tier && result.face == face {
                    add_stats(&mut first, result);
                }
            }
            let second = pass2_stats(pass2, def_id, tier, face);

            let mut both = first.clone();
            add_stats(&mut both, &second);
            let mut raised: Vec<(SweepFlag, String)> = Vec::new();
            for flag in sweep_flags(&SweepStats {
                games: both.games,
                errors: both.errors,
                timeouts: both.timeouts,
                ..empty_face_stats(def_id, face)
            }) {
                raised.push((flag, flag_detail(&both, flag, false)));
            }
            let mut spared = None;
            if second.playable_turns >= AI_SWEEP.ban_affordable_turns
                && second.plays == 0
                && !held_on_purpose(def_id)
            {
                let other = pass2_stats(pass2, def_id, tier, face.other());
                match no_play_odds(&second, &other) {
                    Some(odds) if odds > AI_SWEEP.never_played_odds => {
                        spared = Some(format!(
                            "no play had odds {odds:.2} at its {} face's {} play(s) on {} playable turns, above {}",
                            face.other(),
                            other.plays,
                            other.playable_turns,
                            AI_SWEEP.never_played_odds
                        ));
                    }
                    _ => raised.push((
                        SweepFlag::NeverPlayed,
                        flag_detail(&second, SweepFlag::NeverPlayed, true),
                    )),
                }
            }
            if second.eval_delta_count >= AI_SWEEP.ban_harm_plays && mean(&second) < AI_SWEEP.self_harm_delta
            {
                raised.push((
                    SweepFlag::SelfHarm,
                    flag_detail(&second, SweepFlag::SelfHarm, true),
                ));
            }
            if second.losing_plays >= AI_SWEEP.ban_losing_plays {
                raised.push((
                    SweepFlag::SelfKill,
                    flag_detail(&second, SweepFlag::SelfKill, true),
                ));
            }
            judged.push(FaceJudgement {
                tier,
                face,
                first,
                second,
                raised,
                spared,
            });
        }
    }
    judged
}

pub fn face_flags(
    def_id: &str,
    pass1: &[SweepResult],
    pass2: &[SweepPass2],
    tier: Difficulty,
    face: SweepFace,
) -> Vec<SweepFlag> {
    let raised: IndexSet<SweepFlag> = judge_card(def_id, pass1, pass2)
        .into_iter()
        .filter(|judged| judged.tier == tier && judged.face == face)
        .flat_map(|judged| judged.raised.into_iter().map(|(flag, _)| flag))
        .collect();
    FLAG_ORDER
        .iter()
        .copied()
        .filter(|flag| raised.contains(flag))
        .collect()
}

/// #6771: how a watch clause names pass 2's games that cleared pass 1's alarm; R8631000's AI competence reads
/// it back (`pass_2_cleared_everywhere`), so the two never drift apart.
pub const PASS2_CLEARED: &str = "pass 2 cleared";

pub fn sweep_verdict(pass1: &[SweepResult], pass2: &[SweepPass2]) -> SweepVerdict {
    let def_id = pass1
        .first()
        .map(|result| result.def_id.clone())
        .or_else(|| pass2.first().map(|result| result.forced.clone()))
        .unwrap_or_default();
    let tiers = tiers_of(pass1, pass2);
    let mut flagged: IndexSet<SweepFlag> = IndexSet::new();
    let mut details: Vec<String> = Vec::new();
    let mut watched: Vec<String> = Vec::new();
    let mut evidence = empty_face_stats(&def_id, SweepFace::Base);

    for judged in judge_card(&def_id, pass1, pass2) {
        let FaceJudgement {
            tier,
            face,
            first,
            second,
            raised,
            spared,
        } = judged;
        let label = face_label(tier, face);
        add_stats(&mut evidence, &first);
        add_stats(&mut evidence, &second);
        let mut parts: Vec<String> = Vec::new();
        for (flag, detail) in raised {
            flagged.insert(flag);
            parts.push(detail);
        }
        if !parts.is_empty() {
            details.push(format!("{label}: {}", parts.join(", ")));
        }

        let mut on_track: Vec<String> = Vec::new();
        if !half_flags(&first).is_empty() {
            on_track.push(format!("pass 1 {}", numbers_of(&first)));
        }
        if !half_flags(&second).is_empty() {
            let why = spared.map(|why| format!(", {why}")).unwrap_or_default();
            on_track.push(format!("pass 2 {}{why}", numbers_of(&second)));
        } else if !on_track.is_empty() && second.games > 0 {
            // #6771: pass 1's alarm stays in the row; pass 2's games that cleared it go beside it.
            on_track.push(format!(
                "{PASS2_CLEARED}: {} plays over {} games",
                second.plays, second.games
            ));
        }
        if !on_track.is_empty() {
            watched.push(format!("{label}: {}", on_track.join("; ")));
        }
    }

    let flags: Vec<SweepFlag> = FLAG_ORDER
        .iter()
        .copied()
        .filter(|flag| flagged.contains(flag))
        .collect();
    let reason = if flags.is_empty() {
        None
    } else {
        Some(format!(
            "{}: {}",
            flags
                .iter()
                .map(|flag| flag.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            details.join("; ")
        ))
    };
    let watch = if reason.is_none() && !watched.is_empty() {
        Some(format!("at risk: {}", watched.join("; ")))
    } else {
        None
    };
    SweepVerdict {
        def_id,
        flags,
        unswept: !tiers.is_empty() && never_swept(&evidence),
        reason,
        watch,
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::{CreateGameOptions, begin_game, create_game};

    use super::*;

    const PORTAL: &str = "classicplus-029";

    fn no_filler() -> Filler {
        Filler {
            banned: vec![],
            boost: None,
        }
    }

    /// Game n of PORTAL's Easy sweep on `face`.
    fn portal_config(n: i32, face: SweepFace) -> SweepSetup {
        let seed = sweep_seed("sweep", Difficulty::Easy, PORTAL, SweepFace::Radiant, n);
        sweep_config(&seed, PORTAL, n, Difficulty::Easy, &no_filler(), face)
    }

    fn ai_deck_of(setup: &SweepSetup) -> &Vec<String> {
        if setup.ai_seat == PlayerId::P1 {
            &setup.config.decks.0
        } else {
            &setup.config.decks.1
        }
    }

    fn begun(config: &MatchConfig) -> GameState {
        let created = create_game(&CreateGameOptions {
            seed: config.seed.clone(),
            decks: config.decks.clone(),
            handicaps: config.handicaps.clone(),
            deck_marks: config.setup.deck_marks.clone(),
            ..CreateGameOptions::default()
        });
        begin_game(&created).state
    }

    #[test]
    fn the_radiant_face_deals_the_forced_card_radiant_and_the_base_face_does_not() {
        jackioh_cards::register_all();
        for n in [1, 2] {
            let base = portal_config(n, SweepFace::Base);
            let radiant = portal_config(n, SweepFace::Radiant);
            assert_eq!(base.config.setup.deck_marks, None, "game {n}");
            assert_eq!(radiant.ai_seat, base.ai_seat, "game {n}");
            assert_eq!(radiant.config.decks, base.config.decks, "game {n}");
            let index = ai_deck_of(&radiant)
                .iter()
                .position(|id| id == PORTAL)
                .unwrap_or_else(|| panic!("game {n}: the forced card is dealt"));
            let marks = radiant.config.setup.deck_marks.clone().unwrap_or_default();
            assert_eq!(
                marks.get(radiant.ai_seat),
                Some(&vec![DeckMark {
                    index,
                    radiant: true,
                    upgrades: 0
                }]),
                "game {n}"
            );
            assert_eq!(marks.get(opponent_of(radiant.ai_seat)), None, "game {n}");

            for (setup, radiant_face) in [(&base, false), (&radiant, true)] {
                let state = begun(&setup.config);
                for seat in [PlayerId::P1, PlayerId::P2] {
                    let dealt: Vec<_> = [OffFieldZone::Hand, OffFieldZone::Library]
                        .into_iter()
                        .flat_map(|zone| zone_cards(&state, seat, zone))
                        .collect();
                    let forced = dealt.iter().filter(|card| card.def_id == PORTAL).count();
                    let radiant_cards: Vec<&str> = dealt
                        .iter()
                        .filter(|card| card.radiant)
                        .map(|card| card.def_id.as_str())
                        .collect();
                    if seat == setup.ai_seat {
                        assert_eq!(forced, 1, "game {n}: the AI holds the forced card once");
                        let want: Vec<&str> = if radiant_face { vec![PORTAL] } else { vec![] };
                        assert_eq!(radiant_cards, want, "game {n}, Radiant face {radiant_face}");
                    } else {
                        assert!(
                            radiant_cards.is_empty(),
                            "game {n}: the greedy seat holds no Radiant card"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_radiant_face_plays_on_seeds_of_its_own() {
        let id = "core-011";
        assert_eq!(
            sweep_seed("sweep", Difficulty::Easy, id, SweepFace::Base, 3),
            "sweep:easy:core-011:3"
        );
        assert_eq!(
            sweep_seed("sweep", Difficulty::Easy, id, SweepFace::Radiant, 3),
            "sweep:easy:core-011:radiant:3"
        );
        assert_eq!(
            sweep_seed("sweep2", Difficulty::Hard, id, SweepFace::Radiant, 3),
            "sweep2:hard:core-011:radiant:3"
        );
    }

    #[test]
    fn pass2_game_deals_the_game_sweep_at_risk_names() {
        jackioh_cards::register_all();
        let at_risk = ["core-011".to_string(), "core-012".to_string()];
        // What the AI's deck holds with nothing kept out: kept out next, so the ban is seen to bite.
        let deck = |keep_out: &[String], face: SweepFace, n: i32| {
            let (config, ai_seat) = pass2_game(PORTAL, &at_risk, keep_out, Difficulty::Hard, face, n);
            ai_deck_of(&SweepSetup { config, ai_seat }).clone()
        };
        for (face, seed) in [
            (SweepFace::Base, "sweep2:hard:classicplus-029:2"),
            (SweepFace::Radiant, "sweep2:hard:classicplus-029:radiant:2"),
        ] {
            let mut keep_out = deck(&[], face, 2);
            keep_out.retain(|id| id != PORTAL);
            keep_out.truncate(3);
            assert_eq!(keep_out.len(), 3);
            let (config, ai_seat) = pass2_game(PORTAL, &at_risk, &keep_out, Difficulty::Hard, face, 2);
            assert_eq!(config.seed, seed);
            assert_eq!(ai_seat, subject_seat_of(2));

            let dealt = deck(&keep_out, face, 2);
            assert!(dealt.iter().all(|id| !keep_out.contains(id)), "{face}: {dealt:?}");
            let index = dealt
                .iter()
                .position(|id| id == PORTAL)
                .expect("the forced card is dealt");
            let marks = config.setup.deck_marks.unwrap_or_default();
            assert_eq!(marks.get(opponent_of(ai_seat)), None);
            let radiant = DeckMark {
                index,
                radiant: true,
                upgrades: 0,
            };
            let want = (face == SweepFace::Radiant).then(|| vec![radiant]);
            assert_eq!(marks.get(ai_seat), want.as_ref(), "{face}");

            // The boost and the ban are pass 2's filler, on the seed it names.
            let filler = pass2_filler(&at_risk, &keep_out);
            assert_eq!(filler.banned, keep_out);
            let boost = filler.boost.expect("pass 2 boosts the at-risk cards");
            assert_eq!(
                (boost.ids, boost.by),
                (at_risk.to_vec(), f64::from(AI_SWEEP.at_risk_boost))
            );
        }
    }

    fn game(errors: i32, timeouts: i32, error: Option<ThrownError>) -> SweepGame {
        SweepGame {
            cards: ["core-011", "core-012", "core-013"]
                .iter()
                .map(|id| SweepStats {
                    games: 1,
                    ..empty_face_stats(id, SweepFace::Base)
                })
                .collect(),
            errors,
            timeouts,
            raw_timeouts: timeouts,
            capped_games: 0,
            error,
            first_slow: None,
        }
    }

    fn boom() -> ThrownError {
        ThrownError {
            seat: PlayerId::P1,
            message: "controller ai threw: boom".to_string(),
        }
    }

    #[test]
    fn a_games_suspects_name_its_seed_and_first_error() {
        let erred = suspects_of(&game(1, 0, Some(boom())), "core-011", "sweep2:easy:core-011:3");
        assert_eq!(
            erred
                .iter()
                .map(|suspect| suspect.def_id.as_str())
                .collect::<Vec<_>>(),
            ["core-012", "core-013"]
        );
        for suspect in &erred {
            assert_eq!(suspect.seed, "sweep2:easy:core-011:3");
            assert_eq!(suspect.forced, "core-011");
            assert_eq!((suspect.errors, suspect.timeouts), (1, 0));
            assert_eq!(suspect.first_error, Some(boom()));
        }
        let slow = suspects_of(&game(0, 2, None), "core-011", "sweep2:easy:core-011:4");
        assert_eq!(slow.len(), 2);
        assert!(
            slow.iter()
                .all(|suspect| suspect.first_error.is_none() && suspect.timeouts == 2)
        );
        assert!(suspects_of(&game(0, 0, None), "core-011", "sweep2:easy:core-011:5").is_empty());
    }

    #[test]
    fn a_lines_first_failure_is_its_first_game_that_erred_else_its_first_that_timed_out() {
        let play = |games: &[SweepGame]| {
            let mut failure = FirstFailure::default();
            for (n, played) in games.iter().enumerate() {
                failure.note(&format!("sweep:easy:core-011:{}", n + 1), played);
            }
            failure.into_failure()
        };
        let clean = || game(0, 0, None);
        let found = play(&[
            clean(),
            game(0, 1, None),
            game(1, 0, Some(boom())),
            game(1, 0, None),
        ])
        .expect("a game erred");
        assert_eq!(found.seed, "sweep:easy:core-011:3");
        assert_eq!(found.error, Some(boom()));
        let slow = play(&[clean(), game(0, 1, None), clean()]).expect("a game timed out");
        assert_eq!(slow.seed, "sweep:easy:core-011:2");
        assert_eq!(slow.error, None);
        assert_eq!(play(&[clean(), clean()]), None);
    }

    #[test]
    fn a_lines_first_slow_decision_is_its_first_games_in_play_order_whatever_else_failed() {
        let play = |games: &[SweepGame]| {
            let mut failure = FirstFailure::default();
            for (n, played) in games.iter().enumerate() {
                failure.note(&format!("sweep:easy:core-011:{}", n + 1), played);
            }
            (failure.first_slow.take(), failure.into_failure())
        };
        let slow_in = |n: i32, turn: i32| SweepFirstSlow {
            seed: format!("sweep:easy:core-011:{n}"),
            turn,
            decision: turn * 2,
        };
        // Only past the action cap: a timeout with no slow decision.
        let capped = || SweepGame {
            capped_games: 1,
            ..game(0, 1, None)
        };
        let erred = SweepGame {
            first_slow: Some(slow_in(2, 7)),
            ..game(1, 1, None)
        };
        let slow = SweepGame {
            first_slow: Some(slow_in(3, 4)),
            ..game(0, 1, None)
        };
        let (first_slow, failure) = play(&[capped(), erred, slow]);
        assert_eq!(first_slow, Some(slow_in(2, 7)));
        assert_eq!(
            failure.map(|failure| failure.seed),
            Some("sweep:easy:core-011:2".to_string())
        );
        assert_eq!(play(&[capped(), game(1, 0, Some(boom()))]).0, None);
    }
}
