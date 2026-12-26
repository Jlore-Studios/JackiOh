//! The qualifier and the Bot Arena (SPEC §9.14, #7861).

use serde::{Deserialize, Serialize};

use crate::bot_conduct::{BotStanding, GameConduct, GameEnding, at_share};
use crate::config::{
    BOT_ARENA_CONCURRENT_MAX, BOT_ARENA_DAY_MS, BOT_ARENA_GAMES_PER_DAY, BOT_ARENA_HOUSE_DEVIATION,
    BOT_ARENA_PAIR_GAP, BOT_ARENA_WAIT_MS, BOT_CLOCK_TURNS_BREACH_PERMILLE, BOT_EARLY_CONCEDE_TURN,
    BOT_GAME_MALFORMED_MAX, BOT_GAME_REFUSED_MAX, BOT_GAME_TOO_FAST_MAX, BOT_IDLE_TURNS_BREACH_PERMILLE,
    BOT_QUALIFY_GAMES, BOT_QUALIFY_MIN_WINS, BOT_REFUSED_BREACH_PERMILLE, BOT_STRENGTHS,
    BOT_TOO_FAST_BREACH_PERMILLE, RATING_VOLATILITY_START,
};
use crate::ranked::glicko2::{Glicko, START_GLICKO, rate_game_scored};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ArenaKind {
    Qualifier,
    Arena,
}

impl ArenaKind {
    pub const ALL: [ArenaKind; 2] = [ArenaKind::Qualifier, ArenaKind::Arena];

    pub fn as_str(self) -> &'static str {
        match self {
            ArenaKind::Qualifier => "qualifier",
            ArenaKind::Arena => "arena",
        }
    }

    pub fn parse(text: &str) -> Option<ArenaKind> {
        ArenaKind::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// R7861002: whether one qualifier game, read alone, crosses a breach level.
pub fn game_breached(game: &GameConduct) -> bool {
    let share = |count: u32, of: u32, permille: u32| of > 0 && at_share(count, of, permille);
    game.refused > BOT_GAME_REFUSED_MAX
        || game.too_fast > BOT_GAME_TOO_FAST_MAX
        || game.malformed > BOT_GAME_MALFORMED_MAX
        || game.ending == GameEnding::Abandon
        || (game.ending == GameEnding::Concede && game.ended_turn < BOT_EARLY_CONCEDE_TURN)
        || share(game.refused, game.actions_sent, BOT_REFUSED_BREACH_PERMILLE)
        || share(game.too_fast, game.actions_sent, BOT_TOO_FAST_BREACH_PERMILLE)
        || share(game.clock_turns, game.turns, BOT_CLOCK_TURNS_BREACH_PERMILLE)
        || share(game.idle_turns, game.turns, BOT_IDLE_TURNS_BREACH_PERMILLE)
}

/// R7861001: where a token stands against the bar, over the newest `BOT_QUALIFY_GAMES` qualifier games since
/// its standing began.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QualifierProgress {
    /// The qualifier games the bar reads, at most `window`.
    pub games: u32,
    pub wins: u32,
    /// Those games that crossed a breach level (R7861002).
    pub breached: u32,
    /// `BOT_QUALIFY_MIN_WINS`.
    pub wins_needed: u32,
    /// `BOT_QUALIFY_GAMES`.
    pub window: u32,
    /// At the bar with no breach among them, which moves a token on probation to `good`; a `good`, `watch` or
    /// `throttled` token has qualified, whatever its window holds.
    pub qualified: bool,
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// R7861001: the bar over a token's qualifier games, newest first.
pub fn qualifier_progress(games: &[GameConduct]) -> QualifierProgress {
    let window = &games[..games.len().min(BOT_QUALIFY_GAMES)];
    let wins = count(
        window
            .iter()
            .filter(|game| game.ending == GameEnding::Win)
            .count(),
    );
    let breached = count(window.iter().filter(|game| game_breached(game)).count());
    QualifierProgress {
        games: count(window.len()),
        wins,
        breached,
        wins_needed: BOT_QUALIFY_MIN_WINS,
        window: count(BOT_QUALIFY_GAMES),
        qualified: wins >= BOT_QUALIFY_MIN_WINS && breached == 0,
    }
}

/// R9412001: the progress a token at `standing` reads, over `games` (as [`qualifier_progress`] takes them).
/// Past probation it has qualified, though a new window may hold none of the games that did it; the counts
/// are the window's all the same.
pub fn progress_at(standing: BotStanding, games: &[GameConduct]) -> QualifierProgress {
    let progress = qualifier_progress(games);
    let qualified = match standing {
        BotStanding::Good | BotStanding::Watch | BotStanding::Throttled => true,
        BotStanding::Probation | BotStanding::Suspended | BotStanding::Disabled => progress.qualified,
    };
    QualifierProgress {
        qualified,
        ..progress
    }
}

/// R7861006: why an account may start no more qualifier or arena games.
pub fn cap_refusal(held: u32, today: u32) -> Option<&'static str> {
    if held >= BOT_ARENA_CONCURRENT_MAX {
        Some("this account already holds its most arena and qualifier games at once")
    } else if today >= BOT_ARENA_GAMES_PER_DAY {
        Some("this account has played its arena and qualifier games for this UTC day")
    } else {
        None
    }
}

/// The start of the UTC day holding `now`.
pub fn day_start(now: i64) -> i64 {
    now - now.rem_euclid(BOT_ARENA_DAY_MS)
}

/// An arena ticket's status on the wire.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "lowercase")]
pub enum ArenaTicketStatus {
    /// No ticket: never queued, or the last one ended.
    None,
    Open,
    Matched,
    Cancelled,
}

impl ArenaTicketStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ArenaTicketStatus::None => "none",
            ArenaTicketStatus::Open => "open",
            ArenaTicketStatus::Matched => "matched",
            ArenaTicketStatus::Cancelled => "cancelled",
        }
    }

    pub fn parse(text: &str) -> Option<ArenaTicketStatus> {
        [
            ArenaTicketStatus::None,
            ArenaTicketStatus::Open,
            ArenaTicketStatus::Matched,
            ArenaTicketStatus::Cancelled,
        ]
        .into_iter()
        .find(|status| status.as_str() == text)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArenaTicket {
    pub id: String,
    pub token_id: String,
    pub owner_id: String,
    /// R7861004: the owner's tokens' and the request's IP hashes.
    pub ip_hashes: Vec<String>,
    pub rating: f64,
    pub enqueued_at: i64,
}

/// R7861004: two tickets of one owner, or of owners an IP hash links, never meet.
pub fn linked(a: &ArenaTicket, b: &ArenaTicket) -> bool {
    a.owner_id == b.owner_id || a.ip_hashes.iter().any(|hash| b.ip_hashes.contains(hash))
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArenaPlan {
    pub pairs: Vec<(String, String)>,
    pub house: Vec<String>,
}

/// R7861004, R7861005: oldest first, each against the oldest unlinked ticket within the gap.
pub fn plan_arena(tickets: &[ArenaTicket], now: i64) -> ArenaPlan {
    let mut order: Vec<&ArenaTicket> = tickets.iter().collect();
    order.sort_by(|a, b| a.enqueued_at.cmp(&b.enqueued_at).then_with(|| a.id.cmp(&b.id)));
    let mut taken = vec![false; order.len()];
    let mut plan = ArenaPlan::default();
    for at in 0..order.len() {
        if taken[at] {
            continue;
        }
        let ticket = order[at];
        let partner = (at + 1..order.len()).find(|&other| {
            !taken[other]
                && !linked(ticket, order[other])
                && (ticket.rating - order[other].rating).abs() <= BOT_ARENA_PAIR_GAP
        });
        match partner {
            Some(other) => {
                taken[at] = true;
                taken[other] = true;
                plan.pairs.push((ticket.id.clone(), order[other].id.clone()));
            }
            None if now - ticket.enqueued_at >= BOT_ARENA_WAIT_MS => {
                taken[at] = true;
                plan.house.push(ticket.id.clone());
            }
            None => {}
        }
    }
    plan
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HouseBot {
    pub id: String,
    pub strength: usize,
}

/// R7861007: a house bot's fixed arena rating.
pub fn house_glicko(strength: usize) -> Glicko {
    let at = strength.min(BOT_STRENGTHS.len().saturating_sub(1));
    Glicko {
        rating: BOT_STRENGTHS[at].seed_rating,
        deviation: BOT_ARENA_HOUSE_DEVIATION,
        volatility: RATING_VOLATILITY_START,
    }
}

/// R7861005: the free house bot rated nearest `rating`; ties to the weaker.
pub fn choose_house(bots: &[HouseBot], rating: f64) -> Option<&HouseBot> {
    bots.iter()
        .filter(|bot| bot.strength < BOT_STRENGTHS.len())
        .min_by(|a, b| {
            let gap = |bot: &HouseBot| (house_glicko(bot.strength).rating - rating).abs();
            gap(a)
                .total_cmp(&gap(b))
                .then_with(|| a.strength.cmp(&b.strength))
                .then_with(|| a.id.cmp(&b.id))
        })
}

/// R7861007: a new token's arena rating.
pub const ARENA_START: Glicko = START_GLICKO;

/// R7861007: one arena game, `winner` `0` (a), `1` (b) or `None` (a draw), rated as a ranked game is.
pub fn rate_arena_game(a: &Glicko, b: &Glicko, winner: Option<usize>) -> (Glicko, Glicko) {
    let (score_a, score_b) = match winner {
        Some(0) => (1.0, 0.0),
        Some(_) => (0.0, 1.0),
        None => (0.5, 0.5),
    };
    let rated = rate_game_scored(a, b, score_a, score_b);
    (rated.a, rated.b)
}

/// R7861009: a rating in whole points.
pub fn shown(value: f64) -> i32 {
    value.round() as i32
}
