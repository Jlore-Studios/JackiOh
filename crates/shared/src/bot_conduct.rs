//! A bot token's conduct standing (SPEC §9.14, Conduct, #7860): what tells a working bot from spam, judged
//! from the server's own records of its games and requests, never from anything the bot says.

use serde::{Deserialize, Serialize};

use crate::config::{
    BOT_ABANDON_BREACH_PERMILLE, BOT_ABANDON_WATCH_PERMILLE, BOT_BREACHES_TO_SUSPEND,
    BOT_CLOCK_TURNS_BREACH_PERMILLE, BOT_CLOCK_TURNS_WATCH_PERMILLE, BOT_CONDUCT_MIN_GAMES,
    BOT_CONDUCT_MIN_PERSON_GAMES, BOT_CONDUCT_WINDOW_GAMES, BOT_EARLY_CONCEDE_BREACH_PERMILLE,
    BOT_EARLY_CONCEDE_TURN, BOT_EARLY_CONCEDE_WATCH_PERMILLE, BOT_GAME_MALFORMED_MAX, BOT_GAME_REFUSED_MAX,
    BOT_GAME_TOO_FAST_MAX, BOT_HOUR_QUEUE_CHURN_MAX, BOT_HOUR_REFUSALS_MAX, BOT_IDLE_TURNS_BREACH_PERMILLE,
    BOT_IDLE_TURNS_WATCH_PERMILLE, BOT_OBJECTION_BREACH_PERMILLE, BOT_OBJECTION_WATCH_PERMILLE,
    BOT_REFUSED_BREACH_PERMILLE, BOT_REFUSED_WATCH_PERMILLE, BOT_STRIKES_TO_REVIEW, BOT_SUSPENSION_BASE_MS,
    BOT_THROTTLE_CLEAN_GAMES, BOT_THROTTLED_GAMES_PER_HOUR, BOT_TOO_FAST_BREACH_PERMILLE,
    BOT_TOO_FAST_WATCH_PERMILLE,
};

// R7860013: an hour's hard limit never judges the hour a suspension lapses in.
const _: () = assert!(BOT_SUSPENSION_BASE_MS >= crate::config::BOT_CONDUCT_HOUR_MS);

/// A per mille share's denominator.
const PER_MILLE: u64 = 1000;

/// A bot token's standing (R7860012). Lower-case on the wire and in `bot_tokens.standing`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "lowercase")]
pub enum BotStanding {
    /// Minted, or back from a suspension: only qualifier games until it qualifies (R7861000).
    Probation,
    Good,
    /// A soft signal at its watch level: nothing is refused.
    Watch,
    /// A soft signal breached: no game against a person, few arena games.
    Throttled,
    /// A hard limit, two breaches at once, or a breach while throttled: no play until it ends.
    Suspended,
    /// The review strike: the token is revoked and its account listed for moderation.
    Disabled,
}

impl BotStanding {
    pub const ALL: [BotStanding; 6] = [
        BotStanding::Probation,
        BotStanding::Good,
        BotStanding::Watch,
        BotStanding::Throttled,
        BotStanding::Suspended,
        BotStanding::Disabled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            BotStanding::Probation => "probation",
            BotStanding::Good => "good",
            BotStanding::Watch => "watch",
            BotStanding::Throttled => "throttled",
            BotStanding::Suspended => "suspended",
            BotStanding::Disabled => "disabled",
        }
    }

    pub fn parse(text: &str) -> Option<BotStanding> {
        BotStanding::ALL
            .into_iter()
            .find(|standing| standing.as_str() == text)
    }
}

/// How one game ended for the bot's seat.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameEnding {
    Win,
    /// Lost by the game's rules (a hero's death, the turn cap): never a breach.
    Loss,
    Draw,
    /// Its own concede.
    Concede,
    /// Lost by its own disconnect.
    Abandon,
}

impl GameEnding {
    pub const ALL: [GameEnding; 5] = [
        GameEnding::Win,
        GameEnding::Loss,
        GameEnding::Draw,
        GameEnding::Concede,
        GameEnding::Abandon,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            GameEnding::Win => "win",
            GameEnding::Loss => "loss",
            GameEnding::Draw => "draw",
            GameEnding::Concede => "concede",
            GameEnding::Abandon => "abandon",
        }
    }

    pub fn parse(text: &str) -> Option<GameEnding> {
        GameEnding::ALL.into_iter().find(|ending| ending.as_str() == text)
    }
}

/// One finished game of one token, from the server's match log and the actor's counts (R7860000).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GameConduct {
    pub actions_sent: u32,
    pub refused: u32,
    pub too_fast: u32,
    pub malformed: u32,
    pub turns: u32,
    /// Its turns the turn clock ended.
    pub clock_turns: u32,
    /// Its turns ended with mana unspent and a play legal, having done nothing else.
    pub idle_turns: u32,
    pub ending: GameEnding,
    /// The game's turn when it ended.
    pub ended_turn: u32,
    /// The other seat was a person.
    pub vs_person: bool,
    /// That person blocked the bot's account after the game.
    pub objected: bool,
}

/// One token's counts in the current conduct hour.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HourCounts {
    /// Its requests and upgrades refused: its own budget, a scope, its standing.
    pub refusals: u32,
    /// Queue joins it left before a match.
    pub queue_churn: u32,
}

/// Each signal [`readings`] judges.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum ConductSignal {
    Refused,
    TooFast,
    ClockTurns,
    IdleTurns,
    Abandons,
    EarlyConcedes,
    Objections,
    GameRefused,
    GameTooFast,
    GameMalformed,
    HourRefusals,
    HourQueueChurn,
}

impl ConductSignal {
    /// A hard limit is judged at any standing and any sample; a soft signal only past the minimum sample.
    pub fn is_hard(self) -> bool {
        matches!(
            self,
            ConductSignal::GameRefused
                | ConductSignal::GameTooFast
                | ConductSignal::GameMalformed
                | ConductSignal::HourRefusals
                | ConductSignal::HourQueueChurn
        )
    }
}

/// Where a reading stands against its limits.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "lowercase")]
pub enum ConductLevel {
    Clear,
    Watch,
    Breach,
}

/// One signal's current value against its limits, in figures.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ConductReading {
    pub signal: ConductSignal,
    pub value: u32,
    /// A share's denominator (actions sent, turns, games); `null` for a hard limit.
    pub of: Option<u32>,
    /// A share's watch level in per mille; `null` for a hard limit.
    pub watch: Option<u32>,
    /// A share's breach level in per mille, or a hard limit's most allowed.
    pub limit: u32,
    /// Whether the signal is judged yet (a share needs its minimum sample).
    pub judged: bool,
    /// `clear` whenever it is not judged.
    pub level: ConductLevel,
}

impl ConductReading {
    fn share(signal: ConductSignal, value: u32, of: u32, watch: u32, limit: u32, judged: bool) -> Self {
        let level = if !judged || of == 0 {
            ConductLevel::Clear
        } else if at_share(value, of, limit) {
            ConductLevel::Breach
        } else if at_share(value, of, watch) {
            ConductLevel::Watch
        } else {
            ConductLevel::Clear
        };
        ConductReading {
            signal,
            value,
            of: Some(of),
            watch: Some(watch),
            limit,
            judged,
            level,
        }
    }

    fn hard(signal: ConductSignal, value: u32, max: u32) -> Self {
        ConductReading {
            signal,
            value,
            of: None,
            watch: None,
            limit: max,
            judged: true,
            level: if value > max {
                ConductLevel::Breach
            } else {
                ConductLevel::Clear
            },
        }
    }
}

/// R7860002: `count` is at least `permille` thousandths of `of`, in integers.
pub fn at_share(count: u32, of: u32, permille: u32) -> bool {
    u64::from(count) * PER_MILLE >= u64::from(permille) * u64::from(of)
}

/// The window a judgement reads: the newest `BOT_CONDUCT_WINDOW_GAMES` of `games` (newest first).
fn windowed(games: &[GameConduct]) -> &[GameConduct] {
    &games[..games.len().min(BOT_CONDUCT_WINDOW_GAMES)]
}

fn sum(games: &[GameConduct], count: impl Fn(&GameConduct) -> u32) -> u32 {
    games
        .iter()
        .fold(0u32, |total, game| total.saturating_add(count(game)))
}

fn most(games: &[GameConduct], count: impl Fn(&GameConduct) -> u32) -> u32 {
    games.iter().map(count).max().unwrap_or(0)
}

fn tally(games: &[GameConduct], counts: impl Fn(&GameConduct) -> bool) -> u32 {
    u32::try_from(games.iter().filter(|game| counts(game)).count()).unwrap_or(u32::MAX)
}

fn len(games: &[GameConduct]) -> u32 {
    u32::try_from(games.len()).unwrap_or(u32::MAX)
}

/// Every signal's reading for `window` (newest first) and `hour`, in [`ConductSignal`]'s order.
pub fn readings(window: &[GameConduct], hour: &HourCounts) -> Vec<ConductReading> {
    let games = windowed(window);
    let sampled = games.len() >= BOT_CONDUCT_MIN_GAMES;
    let sent = sum(games, |game| game.actions_sent);
    let turns = sum(games, |game| game.turns);
    let played = len(games);
    let person_games: Vec<GameConduct> = games.iter().copied().filter(|game| game.vs_person).collect();
    vec![
        ConductReading::share(
            ConductSignal::Refused,
            sum(games, |game| game.refused),
            sent,
            BOT_REFUSED_WATCH_PERMILLE,
            BOT_REFUSED_BREACH_PERMILLE,
            sampled,
        ),
        ConductReading::share(
            ConductSignal::TooFast,
            sum(games, |game| game.too_fast),
            sent,
            BOT_TOO_FAST_WATCH_PERMILLE,
            BOT_TOO_FAST_BREACH_PERMILLE,
            sampled,
        ),
        ConductReading::share(
            ConductSignal::ClockTurns,
            sum(games, |game| game.clock_turns),
            turns,
            BOT_CLOCK_TURNS_WATCH_PERMILLE,
            BOT_CLOCK_TURNS_BREACH_PERMILLE,
            sampled,
        ),
        ConductReading::share(
            ConductSignal::IdleTurns,
            sum(games, |game| game.idle_turns),
            turns,
            BOT_IDLE_TURNS_WATCH_PERMILLE,
            BOT_IDLE_TURNS_BREACH_PERMILLE,
            sampled,
        ),
        ConductReading::share(
            ConductSignal::Abandons,
            tally(games, |game| game.ending == GameEnding::Abandon),
            played,
            BOT_ABANDON_WATCH_PERMILLE,
            BOT_ABANDON_BREACH_PERMILLE,
            sampled,
        ),
        ConductReading::share(
            ConductSignal::EarlyConcedes,
            tally(games, |game| {
                game.ending == GameEnding::Concede && game.ended_turn < BOT_EARLY_CONCEDE_TURN
            }),
            played,
            BOT_EARLY_CONCEDE_WATCH_PERMILLE,
            BOT_EARLY_CONCEDE_BREACH_PERMILLE,
            sampled,
        ),
        ConductReading::share(
            ConductSignal::Objections,
            tally(&person_games, |game| game.objected),
            len(&person_games),
            BOT_OBJECTION_WATCH_PERMILLE,
            BOT_OBJECTION_BREACH_PERMILLE,
            sampled && person_games.len() >= BOT_CONDUCT_MIN_PERSON_GAMES,
        ),
        ConductReading::hard(
            ConductSignal::GameRefused,
            most(games, |game| game.refused),
            BOT_GAME_REFUSED_MAX,
        ),
        ConductReading::hard(
            ConductSignal::GameTooFast,
            most(games, |game| game.too_fast),
            BOT_GAME_TOO_FAST_MAX,
        ),
        ConductReading::hard(
            ConductSignal::GameMalformed,
            most(games, |game| game.malformed),
            BOT_GAME_MALFORMED_MAX,
        ),
        ConductReading::hard(ConductSignal::HourRefusals, hour.refusals, BOT_HOUR_REFUSALS_MAX),
        ConductReading::hard(
            ConductSignal::HourQueueChurn,
            hour.queue_churn,
            BOT_HOUR_QUEUE_CHURN_MAX,
        ),
    ]
}

/// What one judgement decided.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub standing: BotStanding,
    pub strikes: u32,
    /// A new suspension's length in ms (the server stamps its end), `None` when none began.
    pub suspension_ms: Option<i64>,
    /// The readings at watch or breach that are judged, in figures.
    pub reasons: Vec<ConductReading>,
}

/// R7860013: how long the suspension of the `strikes`th strike lasts: `BOT_SUSPENSION_BASE_MS` doubled for
/// each strike past the first.
pub fn suspension_ms(strikes: u32) -> i64 {
    let doublings = strikes.saturating_sub(1).min(16);
    BOT_SUSPENSION_BASE_MS.saturating_mul(1i64 << doublings)
}

/// R7860011 to R7860016: the next standing of a token whose standing was `prior` with `strikes` strikes, from
/// `window` (its games since that standing began, newest first) and `hour`.
pub fn standing(window: &[GameConduct], hour: &HourCounts, prior: BotStanding, strikes: u32) -> Decision {
    let all = readings(window, hour);
    let reasons: Vec<ConductReading> = all
        .iter()
        .copied()
        .filter(|reading| reading.judged && reading.level != ConductLevel::Clear)
        .collect();
    let keep = |standing: BotStanding, reasons: Vec<ConductReading>| Decision {
        standing,
        strikes,
        suspension_ms: None,
        reasons,
    };
    if matches!(prior, BotStanding::Disabled | BotStanding::Suspended) {
        return keep(prior, reasons);
    }
    let breached = |hard: bool| {
        reasons
            .iter()
            .filter(|reading| reading.signal.is_hard() == hard && reading.level == ConductLevel::Breach)
            .count()
    };
    let hard = breached(true) > 0;
    let soft = breached(false);
    // R7860012: a hard limit, two breaches at once, or a breach while throttled is a strike.
    if hard || soft >= BOT_BREACHES_TO_SUSPEND || (soft > 0 && prior == BotStanding::Throttled) {
        let strikes = strikes.saturating_add(1);
        return if strikes >= BOT_STRIKES_TO_REVIEW {
            Decision {
                standing: BotStanding::Disabled,
                strikes,
                suspension_ms: None,
                reasons,
            }
        } else {
            Decision {
                standing: BotStanding::Suspended,
                strikes,
                suspension_ms: Some(suspension_ms(strikes)),
                reasons,
            }
        };
    }
    // R7861000: only a strike or qualifying moves probation.
    if prior == BotStanding::Probation {
        return keep(prior, reasons);
    }
    let games = windowed(window).len();
    if games < BOT_CONDUCT_MIN_GAMES {
        return keep(prior, reasons);
    }
    if soft > 0 {
        return keep(BotStanding::Throttled, reasons);
    }
    if prior == BotStanding::Throttled && games < BOT_THROTTLE_CLEAN_GAMES {
        return keep(prior, reasons);
    }
    let watched = reasons.iter().any(|reading| reading.level == ConductLevel::Watch);
    keep(
        if watched {
            BotStanding::Watch
        } else {
            BotStanding::Good
        },
        reasons,
    )
}

/// R7860012: a suspension that ended by `now` returns the token to `Probation`; `None` when nothing lapses (a
/// suspension with no end recorded never does: it fails closed).
pub fn lapse(prior: BotStanding, suspended_until: Option<i64>, now: i64) -> Option<BotStanding> {
    match (prior, suspended_until) {
        (BotStanding::Suspended, Some(until)) if until <= now => Some(BotStanding::Probation),
        _ => None,
    }
}

/// What a bot token wants to play: a game against a person, an arena game (no person in it) or a qualifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotPlayMode {
    Human,
    Arena,
    /// R7861000: a qualifier against the house AI, a probation token's only game.
    Qualifier,
}

/// R7860017, R7861000: whether a token at `standing`, having started `arena_games_last_hour` games with no
/// person in the last hour, may start a game of `mode`; the refusal's text when not.
pub fn admits(
    standing: BotStanding,
    mode: BotPlayMode,
    arena_games_last_hour: u32,
) -> Result<(), &'static str> {
    match (standing, mode) {
        (BotStanding::Probation, BotPlayMode::Qualifier) => Ok(()),
        (BotStanding::Probation, _) => {
            Err("this token is on probation: it plays only qualifier games until it qualifies")
        }
        (BotStanding::Good | BotStanding::Watch | BotStanding::Throttled, BotPlayMode::Qualifier) => {
            Err("this token has qualified: it plays the arena, not the qualifier")
        }
        (BotStanding::Good | BotStanding::Watch, _) => Ok(()),
        (BotStanding::Throttled, BotPlayMode::Human) => {
            Err("this token is throttled: it may not play a person until its conduct improves")
        }
        (BotStanding::Throttled, BotPlayMode::Arena)
            if arena_games_last_hour >= BOT_THROTTLED_GAMES_PER_HOUR =>
        {
            Err("this token is throttled: it has played its arena games for this hour")
        }
        (BotStanding::Throttled, BotPlayMode::Arena) => Ok(()),
        (BotStanding::Suspended, _) => Err("this token is suspended until its suspension ends"),
        (BotStanding::Disabled, _) => Err("this token is disabled"),
    }
}
