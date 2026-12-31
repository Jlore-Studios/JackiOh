//! The empty-queue fallback (SPEC §9.5, R1453, R641000): which waiting ticket may be paired with a
//! ladder bot, and with which bot, over plain records (`BotRecord`, `TicketRecord`, `RatedGameRecord`) that
//! a host's store rows implement or stand as (`pool::BotFacts`), so every host asks the same code.
//!
//! What waits a fallback time only so that a bot passes for a person (R1453) is the hidden switch's
//! (`BotSeat.hidden`): a host that labels its bots pairs a ticket with one at once.
//!
//! A ticket of any mode that has waited past its fallback time pairs with the free bot on
//! schedule closest in rating, never faced in the last `BOT_RECENT_OPPONENTS` games. Above every bot,
//! only a grinder within `MAX_FAIR_GAP` pairs (R1555000). A Conquest bot must hold a trio for this
//! catalog (R641000). A visitor's ticket, which has no rating to be near, gets the lowest-rated bot
//! instead (`choose_easiest_bot`, R10418001). While top bots grind and the queue is empty, the sweep kicks off a match
//! between two bots (`choose_bot_pair`, `bot_matches`, `bot_match_gap_passed`).

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::{DECK_SIZE, Rng};
use serde::{Deserialize, Serialize};

use crate::bots::pool::{BotLadder, BotRecord};
use crate::config::{
    BOT_FALLBACK_MAX_SECONDS, BOT_FALLBACK_MIN_SECONDS, BOT_GRIND_ACTIVE_HOURS, BOT_HOURS_PER_DAY,
    BOT_VS_BOT_MIN_GAP_SECONDS, MAX_FAIR_GAP, MS_PER_HOUR, MS_PER_SECOND,
};
use crate::deck::FrozenTrio;

/// R257: the mode a ticket queued for, which a bot's ladder follows (R2778000).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BotMode {
    Bo1,
    Bo3,
    Random,
    Jlards,
}

impl BotMode {
    pub fn ladder(self) -> BotLadder {
        match self {
            BotMode::Bo1 | BotMode::Bo3 => BotLadder::Constructed,
            BotMode::Random => BotLadder::Random,
            BotMode::Jlards => BotLadder::Jlards,
        }
    }
}

pub trait TicketRecord {
    fn id(&self) -> &str;
    fn rating(&self) -> f64;
    fn mode(&self) -> BotMode;
    /// Epoch ms it was queued.
    fn enqueued_at(&self) -> i64;
}

pub trait RatedGameRecord {
    fn between_bots(&self) -> bool;
    /// Epoch ms it ended.
    fn ended_at(&self) -> i64;
}

/// R1453: the fallback time `key` draws for the ticket, uniformly from `BOT_FALLBACK_MIN_SECONDS` to
/// `BOT_FALLBACK_MAX_SECONDS`. `key` is the host's secret, sent to no one: a ticket's id reaches its player
/// and the engine's `Rng` runs in their browser, so a time drawn from the id alone is one they could work
/// out, and a pairing at that moment would tell them it was a bot.
pub fn fallback_seconds_keyed(key: &str, ticket_id: &str) -> i64 {
    let span = BOT_FALLBACK_MAX_SECONDS - BOT_FALLBACK_MIN_SECONDS + 1;
    BOT_FALLBACK_MIN_SECONDS
        + i64::from(
            Rng::new(&format!("{key}:{ticket_id}:bot-fallback"), 0).int(i32::try_from(span).unwrap_or(1)),
        )
}

/// R1453, R641000: whether the ticket may pair with a bot at `now` (epoch ms): it has waited its fallback
/// time under `key`. A host whose bots are not hidden (`BotSeat.hidden`) pairs every ticket at once.
pub fn fallback_due_keyed(key: &str, ticket: &impl TicketRecord, now: i64, hidden: bool) -> bool {
    !hidden || now - ticket.enqueued_at() >= fallback_seconds_keyed(key, ticket.id()) * MS_PER_SECOND
}

pub fn hour_of(now: i64) -> i32 {
    i32::try_from(
        now.div_euclid(MS_PER_HOUR)
            .rem_euclid(i64::from(BOT_HOURS_PER_DAY)),
    )
    .unwrap_or(0)
}

/// R1454, R1555000: the hours a day the bot is on: its own `active_hours`, widened to
/// `BOT_GRIND_ACTIVE_HOURS` while it grinds.
pub fn scheduled_hours(bot: &impl BotRecord) -> i32 {
    if bot.grinding() {
        bot.active_hours().max(BOT_GRIND_ACTIVE_HOURS)
    } else {
        bot.active_hours()
    }
}

pub fn holds_deck_size(cards: &[String]) -> bool {
    usize::try_from(DECK_SIZE).is_ok_and(|size| cards.len() == size)
}

pub fn holds_decks(bot: &impl BotRecord, catalog_version: &str) -> bool {
    !bot.decks().is_empty()
        && bot.decks_catalog_version() == Some(catalog_version)
        && bot.decks().iter().all(|deck| holds_deck_size(&deck.cards))
}

pub fn holds_trio(bot: &impl BotRecord, catalog_version: &str) -> bool {
    bot.trio_catalog_version() == Some(catalog_version)
        && bot.trio().is_some_and(|FrozenTrio { decks: (a, b, c), .. }| {
            [a, b, c].iter().all(|deck| holds_deck_size(&deck.cards))
        })
}

pub fn on_schedule(bot: &impl BotRecord, hour: i32) -> bool {
    (hour - bot.active_from_hour()).rem_euclid(BOT_HOURS_PER_DAY) < scheduled_hours(bot)
}

/// R1453: whether `bot` may be a `mode` ticket's opponent, its rating aside: in the pool, on schedule, free, not
/// recent, and holding what the mode plays for `catalog_version` (R1454, R641000, R1705001).
fn may_oppose(
    bot: &impl BotRecord,
    mode: BotMode,
    recent: &[String],
    busy: &IndexSet<String>,
    hour: i32,
    catalog_version: &str,
) -> bool {
    bot.retired_at().is_none()
        && on_schedule(bot, hour)
        && bot.in_match_id().is_none()
        && !busy.contains(bot.profile_id())
        && !recent.iter().any(|id| id == bot.profile_id())
        && match mode {
            BotMode::Bo1 => holds_decks(bot, catalog_version),
            BotMode::Bo3 => holds_trio(bot, catalog_version),
            // Neither mode brings a deck.
            BotMode::Random | BotMode::Jlards => true,
        }
}

/// R1453: the bot the ticket pairs with, or none: of those that [`may_oppose`] it, the closest in rating. Above
/// every bot, only a grinder within `MAX_FAIR_GAP` pairs (R1555000). R2778000: ratings are the ticket's ladder's.
pub fn choose_bot<'a, B: BotRecord>(
    ticket: &impl TicketRecord,
    bots: &'a [B],
    recent: &[String],
    busy: &IndexSet<String>,
    hour: i32,
    catalog_version: &str,
) -> Option<&'a B> {
    let ladder = ticket.mode().ladder();
    let above_every_bot = bots
        .iter()
        .filter(|bot| bot.retired_at().is_none())
        .all(|bot| ticket.rating() > bot.rating_for(ladder));
    bots.iter()
        .filter(|bot| {
            !above_every_bot
                || (bot.grinding() && ticket.rating() - bot.rating_for(ladder) <= MAX_FAIR_GAP as f64)
        })
        .filter(|bot| may_oppose(*bot, ticket.mode(), recent, busy, hour, catalog_version))
        .min_by(|a, b| {
            let gap_a = (a.rating_for(ladder) - ticket.rating()).abs();
            let gap_b = (b.rating_for(ladder) - ticket.rating()).abs();
            gap_a
                .partial_cmp(&gap_b)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.profile_id().cmp(b.profile_id()))
        })
}

/// R10418001: the bot a visitor's ticket pairs with, or none: of those that [`may_oppose`] it, the lowest rated on
/// the mode's ladder. The ticket's own rating is never read.
pub fn choose_easiest_bot<'a, B: BotRecord>(
    ticket: &impl TicketRecord,
    bots: &'a [B],
    recent: &[String],
    busy: &IndexSet<String>,
    hour: i32,
    catalog_version: &str,
) -> Option<&'a B> {
    let ladder = ticket.mode().ladder();
    bots.iter()
        .filter(|bot| may_oppose(*bot, ticket.mode(), recent, busy, hour, catalog_version))
        .min_by(|a, b| {
            a.rating_for(ladder)
                .total_cmp(&b.rating_for(ladder))
                .then_with(|| a.profile_id().cmp(b.profile_id()))
        })
}

/// R1555000: the matches two or more of the bots are in, each once, in the list's order.
pub fn bot_matches<'a>(in_match: impl IntoIterator<Item = Option<&'a str>>) -> Vec<String> {
    let mut held: IndexMap<&str, usize> = IndexMap::new();
    for match_id in in_match.into_iter().flatten() {
        *held.entry(match_id).or_insert(0) += 1;
    }
    held.into_iter()
        .filter(|(_, bots)| *bots >= 2)
        .map(|(match_id, _)| match_id.to_string())
        .collect()
}

/// R1555000: the earliest end (epoch ms) a game between two bots may have had for another to be kicked off
/// at `now`.
pub fn bot_match_gap_since(now: i64) -> i64 {
    now - BOT_VS_BOT_MIN_GAP_SECONDS * MS_PER_SECOND
}

/// R1555000: whether `BOT_VS_BOT_MIN_GAP_SECONDS` have passed at `now` since every game between two bots in
/// `games` ended.
pub fn bot_match_gap_passed(games: &[impl RatedGameRecord], now: i64) -> bool {
    let since = bot_match_gap_since(now);
    !games
        .iter()
        .any(|game| game.between_bots() && game.ended_at() > since)
}

/// R1555000: the two bots a match between two bots seats, or none: ready, on schedule, free, with legal Bo1
/// decks (R1454, R641000, R1705001); the lowest-rated ready grinder with its closest ready opponent not in
/// its recent opponents.
pub fn choose_bot_pair<'a, B: BotRecord>(
    bots: &'a [B],
    recent: &IndexMap<String, Vec<String>>,
    busy: &IndexSet<String>,
    hour: i32,
    catalog_version: &str,
) -> Option<(&'a B, &'a B)> {
    let ready = |bot: &&B| {
        bot.retired_at().is_none()
            && on_schedule(*bot, hour)
            && bot.in_match_id().is_none()
            && !busy.contains(bot.profile_id())
            && holds_decks(*bot, catalog_version)
    };
    let mut grinders: Vec<&B> = bots.iter().filter(ready).filter(|bot| bot.grinding()).collect();
    grinders.sort_by(|a, b| {
        a.rating_for(BotLadder::Constructed)
            .total_cmp(&b.rating_for(BotLadder::Constructed))
            .then_with(|| a.profile_id().cmp(b.profile_id()))
    });
    grinders.into_iter().find_map(|grinder| {
        let faced = recent.get(grinder.profile_id()).map_or(&[][..], Vec::as_slice);
        bots.iter()
            .filter(ready)
            .filter(|bot| {
                bot.profile_id() != grinder.profile_id() && !faced.iter().any(|id| id == bot.profile_id())
            })
            .min_by(|a, b| {
                (a.rating_for(BotLadder::Constructed) - grinder.rating_for(BotLadder::Constructed))
                    .abs()
                    .total_cmp(
                        &(b.rating_for(BotLadder::Constructed) - grinder.rating_for(BotLadder::Constructed))
                            .abs(),
                    )
                    .then_with(|| a.profile_id().cmp(b.profile_id()))
            })
            .map(|opponent| (grinder, opponent))
    })
}
