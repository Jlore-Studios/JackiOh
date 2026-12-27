//! R9259001: what a placed seat leaves its host to keep: its place, its final warband, and what its game counts for
//! each hero, card, augment and tribe.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::content::{BgContent, BgTribe};
use super::view::{BgFinish, finish_of};
use super::{BgSeat, BgSeen, BgState};

/// What the statistics count, each by its own ids: a tribe's is its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgStatKind {
    Hero,
    Unit,
    Backrow,
    Spell,
    Augment,
    Tribe,
}

impl BgStatKind {
    pub const ALL: [BgStatKind; 6] = [
        BgStatKind::Hero,
        BgStatKind::Unit,
        BgStatKind::Backrow,
        BgStatKind::Spell,
        BgStatKind::Augment,
        BgStatKind::Tribe,
    ];

    /// Its name in JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            BgStatKind::Hero => "hero",
            BgStatKind::Unit => "unit",
            BgStatKind::Backrow => "backrow",
            BgStatKind::Spell => "spell",
            BgStatKind::Augment => "augment",
            BgStatKind::Tribe => "tribe",
        }
    }
}

/// What one seat's game counts for one id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BgCardCount {
    pub kind: BgStatKind,
    pub id: String,
    /// Whether the seat's place counts for it: its hero, an augment it held, a Unit of its final warband (no token),
    /// a tavern spell it cast, a backrow card it set, the tribe it fielded most of at the end.
    pub used: bool,
    pub offers: i32,
    /// Never more than `offers`.
    pub picks: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BgSeatRecord {
    pub place: i32,
    /// `BgSeat::rounds`.
    pub rounds: i32,
    /// A bot had the seat as it was placed.
    pub by_bot: bool,
    pub hero: Option<String>,
    pub finish: BgFinish,
    /// One a kind and id, in their order.
    pub counts: Vec<BgCardCount>,
}

impl BgSeatRecord {
    /// R9259001: whether the public totals count it, for a seat dealt to a person.
    pub fn is_public(&self) -> bool {
        !self.by_bot && self.rounds > 0
    }
}

/// None until the seat is placed.
pub fn bg_record(state: &BgState, content: &BgContent, seat: usize) -> Option<BgSeatRecord> {
    let own = state.seats.get(seat)?;
    let finish = finish_of(content, own);
    Some(BgSeatRecord {
        place: own.place?,
        rounds: own.rounds,
        by_bot: own.bot.is_some(),
        hero: own.hero.clone(),
        counts: counts_of(content, own, &finish),
        finish,
    })
}

fn counts_of(content: &BgContent, own: &BgSeat, finish: &BgFinish) -> Vec<BgCardCount> {
    let mut found: BTreeMap<(BgStatKind, &str), (bool, BgSeen)> = BTreeMap::new();
    let mut offer = |kind, id, offers| found.entry((kind, id)).or_default().1.offers += offers;
    // What this build has no more, in a game an older one began, is left out.
    for id in own
        .hero_offer
        .iter()
        .filter(|id| content.heroes.contains_key(*id))
    {
        offer(BgStatKind::Hero, id, 1);
    }
    for id in own
        .seen_augments
        .iter()
        .filter(|id| content.augments.contains_key(*id))
    {
        offer(BgStatKind::Augment, id, 1);
    }
    for (kind, id) in own
        .hero
        .iter()
        .map(|id| (BgStatKind::Hero, id))
        .chain(own.augments.iter().map(|held| (BgStatKind::Augment, &held.id)))
    {
        let (used, seen) = found.entry((kind, id)).or_default();
        *used = true;
        seen.picks += 1;
    }
    for (id, seen) in &own.seen {
        let kind = if content.units.contains_key(id) {
            BgStatKind::Unit
        } else if content.backrow.contains_key(id) {
            BgStatKind::Backrow
        } else if content.spells.contains_key(id) {
            BgStatKind::Spell
        } else {
            continue;
        };
        found.insert((kind, id), (seen.played, *seen));
    }
    for unit in &finish.units {
        if content.units.get(&unit.id).is_some_and(|entry| !entry.token) {
            found.entry((BgStatKind::Unit, &unit.id)).or_default().0 = true;
        }
    }
    if let Some(tribe) = own.tribe {
        found.entry((BgStatKind::Tribe, tribe_id(tribe))).or_default().0 = true;
    }
    found
        .into_iter()
        .map(|((kind, id), (used, seen))| BgCardCount {
            kind,
            id: id.to_string(),
            used,
            // Bought from a shop a bot was dealt, or in a game an older build began.
            offers: seen.offers.max(seen.picks),
            picks: seen.picks,
        })
        .collect()
}

/// Its name in JSON.
fn tribe_id(tribe: BgTribe) -> &'static str {
    match tribe {
        BgTribe::Human => "Human",
        BgTribe::Felinor => "Felinor",
        BgTribe::Plagiarized => "Plagiarized",
        BgTribe::Fleet => "Fleet",
        BgTribe::Beast => "Beast",
    }
}
