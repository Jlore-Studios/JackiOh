//! Ranked Battlegrounds (SPEC §18.13, #9257), pure: what a game does to its seats' ratings ([`rate_lobby`],
//! R9257001), which waiting people start one and who fills it ([`form_lobby`], [`company`], [`choose_bots`],
//! R9257000), who starts an unranked one ([`longest_waits`], R10421001), and which bots play one of their own
//! ([`choose_career`], R9257002).

use jackioh_engine::Rng;
use jackioh_run::config::BG_SEATS_MAX;

use super::glicko2::{Glicko, RatedOpponent, glicko2_period};
use crate::config::{
    BG_BOT_DRAW_FACTOR, BG_BOT_REST_SECONDS, BG_RATING_VOLATILITY_MAX, GLICKO_TAU, MS_PER_SECOND,
};

/// A seat of a finished game, with its rating from before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub glicko: Glicko,
    pub place: i32,
}

/// R9257001: each seat's rating after the game, in the order given: one rating period in which it beat every
/// seat placed below it and lost to every seat above, all at their ratings from before.
pub fn rate_lobby(seats: &[Placed]) -> Vec<Glicko> {
    seats
        .iter()
        .enumerate()
        .map(|(own, seat)| {
            let games: Vec<RatedOpponent> = seats
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != own)
                .map(|(_, other)| RatedOpponent {
                    opponent: other.glicko,
                    score: if seat.place < other.place { 1.0 } else { 0.0 },
                })
                .collect();
            let after = glicko2_period(&seat.glicko, &games, GLICKO_TAU);
            Glicko {
                volatility: after.volatility.min(BG_RATING_VOLATILITY_MAX),
                ..after
            }
        })
        .collect()
}

/// A waiting ticket, as the forming reads it: its rating, and how far from it its window reaches now (R640001).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waiting {
    pub rating: f64,
    pub reach: f64,
}

/// Whether all of `members` are in each other's windows.
fn fits(waiting: &[Waiting], members: &[usize]) -> bool {
    let of = |pick: fn(&Waiting) -> f64| members.iter().map(move |at| pick(&waiting[*at]));
    let lowest = of(|one| one.rating).fold(f64::INFINITY, f64::min);
    let highest = of(|one| one.rating).fold(f64::NEG_INFINITY, f64::max);
    members.iter().all(|at| {
        let one = &waiting[*at];
        highest - one.rating <= one.reach && one.rating - lowest <= one.reach
    })
}

/// R9257000: a full lobby of people, as places in `waiting` (the oldest ticket first), or none. The oldest ticket
/// that can have one gets it (R166): of the runs of `BG_SEATS_MAX` in rating order that hold it and fit every
/// member's window, the tightest.
pub fn form_lobby(waiting: &[Waiting]) -> Option<Vec<usize>> {
    (0..waiting.len()).find_map(|anchor| {
        let mut near: Vec<usize> = (0..waiting.len())
            .filter(|other| fits(waiting, &[anchor, *other]))
            .collect();
        near.sort_by(|a, b| waiting[*a].rating.total_cmp(&waiting[*b].rating).then(a.cmp(b)));
        let spread = |run: &[usize]| match (run.first(), run.last()) {
            (Some(low), Some(high)) => waiting[*high].rating - waiting[*low].rating,
            _ => f64::INFINITY,
        };
        near.windows(BG_SEATS_MAX)
            .filter(|run| run.contains(&anchor) && fits(waiting, run))
            .min_by(|a, b| spread(a).total_cmp(&spread(b)))
            .map(<[usize]>::to_vec)
    })
}

/// R9257000: who starts with `anchor`, whose fallback time is up: itself, then the people nearest it, each taken
/// only while everyone stays inside everyone's window.
pub fn company(waiting: &[Waiting], anchor: usize) -> Vec<usize> {
    let gap = |at: usize| (waiting[at].rating - waiting[anchor].rating).abs();
    let mut others: Vec<usize> = (0..waiting.len()).filter(|other| *other != anchor).collect();
    others.sort_by(|a, b| gap(*a).total_cmp(&gap(*b)).then(a.cmp(b)));
    let mut members = vec![anchor];
    for other in others {
        if members.len() == BG_SEATS_MAX {
            break;
        }
        members.push(other);
        if !fits(waiting, &members) {
            members.pop();
        }
    }
    members
}

/// R10421001: who starts an unranked lobby of `waiting` tickets, the oldest first: the longest waits, up to
/// `BG_SEATS_MAX`, passing over each one `fits` refuses beside those taken before it.
pub fn longest_waits(waiting: usize, fits: impl Fn(&[usize]) -> bool) -> Vec<usize> {
    let mut members = Vec::new();
    for at in 0..waiting {
        if members.len() == BG_SEATS_MAX {
            break;
        }
        members.push(at);
        if !fits(&members) {
            members.pop();
        }
    }
    members
}

/// A free ladder bot.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeBot {
    pub profile_id: String,
    pub rating: f64,
    /// R1454: whether its hours are now.
    pub on_schedule: bool,
    /// Epoch ms.
    pub last_game_at: Option<i64>,
}

/// The places of `bots` in `among`, the nearest to `rating` first.
fn nearest(bots: &[FreeBot], rating: f64, among: impl Fn(&FreeBot) -> bool) -> Vec<usize> {
    let mut found: Vec<usize> = (0..bots.len()).filter(|at| among(&bots[*at])).collect();
    let gap = |at: usize| (bots[at].rating - rating).abs();
    found.sort_by(|a, b| {
        gap(*a)
            .total_cmp(&gap(*b))
            .then_with(|| bots[*a].profile_id.cmp(&bots[*b].profile_id))
    });
    found
}

fn drawn(sorted: &[usize], count: usize, rng: &mut Rng) -> Vec<usize> {
    let wide = sorted.len().min(count * BG_BOT_DRAW_FACTOR);
    let mut drawn = rng.shuffle(&sorted[..wide]);
    drawn.truncate(count);
    drawn
}

/// R9257000: the `count` bots that fill a lobby of people about `rating`, as places in `bots`: drawn from the
/// nearest on schedule, and from the nearest off it only for the seats those leave. None when there are too few.
pub fn choose_bots(bots: &[FreeBot], rating: f64, count: usize, rng: &mut Rng) -> Option<Vec<usize>> {
    if bots.len() < count {
        return None;
    }
    let mut chosen = drawn(&nearest(bots, rating, |bot| bot.on_schedule), count, rng);
    let left = count - chosen.len();
    chosen.extend(drawn(&nearest(bots, rating, |bot| !bot.on_schedule), left, rng));
    Some(chosen)
}

/// R9257002: the bots that play a game of their own at `now`, as places in `bots`: of those on schedule and
/// rested, the one that has waited longest and the nearest to it. None when they do not fill a lobby.
pub fn choose_career(bots: &[FreeBot], now: i64) -> Option<Vec<usize>> {
    let since = now - BG_BOT_REST_SECONDS * MS_PER_SECOND;
    let ready = |bot: &FreeBot| bot.on_schedule && bot.last_game_at.is_none_or(|at| at <= since);
    let first = bots
        .iter()
        .filter(|bot| ready(bot))
        .min_by(|a, b| (a.last_game_at, &a.profile_id).cmp(&(b.last_game_at, &b.profile_id)))?;
    let mut chosen = vec![bots.iter().position(|bot| bot.profile_id == first.profile_id)?];
    chosen.extend(
        nearest(bots, first.rating, |bot| {
            ready(bot) && bot.profile_id != first.profile_id
        })
        .into_iter()
        .take(BG_SEATS_MAX - 1),
    );
    (chosen.len() == BG_SEATS_MAX).then_some(chosen)
}
