//! BG7 and BG8: the heroes and the augments a seat is offered.

use std::collections::BTreeMap;

use super::content::{BgAugment, BgAugmentCategory, BgAugmentTier, BgContent, BgTrigger};
use super::rules::{Source, Stream, Table, fielded_of};
use super::{BG_TRIBES, BgHeld, BgOffer, BgSeat, BgState};
use crate::config::{
    BG_AUGMENT_OPTIONS, BG_AUGMENT_ROUNDS, BG_AUGMENT_TIER_WEIGHTS, BG_AUGMENT_TRIBE_ROUND, BG_HERO_OPTIONS,
};

impl Table<'_> {
    /// The lobby's augment tier for each of `BG_AUGMENT_ROUNDS`.
    pub(super) fn draw_augment_tiers(&mut self) -> [BgAugmentTier; 3] {
        let total: i32 = BG_AUGMENT_TIER_WEIGHTS.iter().map(|(_, weight)| weight).sum();
        let mut at = self.rng(Stream::AugmentTiers).int(total);
        BG_AUGMENT_TIER_WEIGHTS
            .into_iter()
            .find_map(|(tiers, weight)| {
                at -= weight;
                (at < 0).then_some(tiers)
            })
            .unwrap_or(BG_AUGMENT_TIER_WEIGHTS[0].0)
    }

    pub(super) fn offer_heroes(&mut self, seat: usize) {
        let ids: Vec<String> = self.content.heroes.keys().cloned().collect();
        let shuffled = self.rng(Stream::Seat(seat)).shuffle(&ids);
        self.seat_mut(seat).hero_offer = shuffled.into_iter().take(BG_HERO_OPTIONS).collect();
    }

    pub(super) fn pick_hero(&mut self, seat: usize, id: &str) -> Result<(), String> {
        let own = self.seat(seat);
        if own.hero.is_some() {
            return Err("You have picked your hero.".into());
        }
        if own.hero_offer.iter().all(|option| option != id) {
            return Err("That is not one of the options.".into());
        }
        let armor = self.content.heroes.get(id).map_or(0, |hero| hero.armor);
        let own = self.seat_mut(seat);
        own.armor = armor;
        own.hero = Some(id.to_string());
        Ok(())
    }

    /// Counts what a seat took of an offer: nothing when the clock settles one.
    pub(super) fn picked(&mut self, seat: usize, offered: &[String], id: &str) {
        for option in offered {
            self.seen(seat, option, |seen| {
                seen.offers += 1;
                seen.picks += i32::from(option == id);
            });
        }
    }

    /// The augment offer of this round, if it has one.
    pub(super) fn offer_augments(&mut self, seat: usize) {
        if !BG_AUGMENT_ROUNDS.contains(&self.state.round) {
            return;
        }
        let mut offer = BgOffer::default();
        while offer.options.len() < BG_AUGMENT_OPTIONS {
            let Some(id) = self.draw_augment(seat, &offer, offer.options.len()) else {
                break;
            };
            offer.options.push(id);
            offer.swapped.push(false);
        }
        if !offer.options.is_empty() {
            self.seat_mut(seat).offer = Some(offer);
        }
    }

    /// An augment for place `index` of `offer`, which the seat has now seen.
    fn draw_augment(&mut self, seat: usize, offer: &BgOffer, index: usize) -> Option<String> {
        let left = augments_left(&self.state, self.content, self.seat(seat), offer, index);
        let total: i32 = left.iter().map(|(_, weight)| weight).sum();
        if total == 0 {
            return None;
        }
        let mut at = self.rng(Stream::Seat(seat)).int(total);
        let (id, _) = left.into_iter().find(|(_, weight)| {
            at -= weight;
            at < 0
        })?;
        self.seat_mut(seat).seen_augments.push(id.clone());
        Some(id)
    }

    pub(super) fn swap_augment(&mut self, seat: usize, id: &str) -> Result<(), String> {
        let offer = self
            .seat(seat)
            .offer
            .clone()
            .ok_or("You have no augment to pick.")?;
        let index = offer
            .options
            .iter()
            .position(|option| option == id)
            .ok_or("That is not one of the options.")?;
        if offer.swapped[index] {
            return Err("You have swapped that one already.".into());
        }
        let id = self
            .draw_augment(seat, &offer, index)
            .ok_or("There is no other augment left to swap to.")?;
        if let Some(offer) = &mut self.seat_mut(seat).offer {
            offer.options[index] = id;
            offer.swapped[index] = true;
        }
        Ok(())
    }

    pub(super) fn pick_augment(&mut self, seat: usize, id: &str) -> Result<(), String> {
        let offer = self
            .seat(seat)
            .offer
            .as_ref()
            .ok_or("You have no augment to pick.")?;
        if offer.options.iter().all(|option| option != id) {
            return Err("That is not one of the options.".into());
        }
        let own = self.seat_mut(seat);
        own.offer = None;
        own.augments.push(BgHeld {
            id: id.to_string(),
            counts: BTreeMap::new(),
        });
        let source = Source::Augment(self.seat(seat).augments.len() - 1);
        // The pick stands whatever one of its effects cannot do: a Trap with no open slot is not armed.
        let _refused = self.run(seat, &source, BgTrigger::Picked, None, None);
        Ok(())
    }
}

/// The augments place `index` of `offer` is drawn from, or a new place at its end: of the round's tier, always, and
/// the first of these that has any (R9249008): one the seat has not seen, one seen in an earlier round, one swapped
/// away in this offer; and of each, first one that keeps both guards, then one that makes a category stand twice, then
/// any. Each comes with its weight.
pub(super) fn augments_left(
    state: &BgState,
    content: &BgContent,
    own: &BgSeat,
    offer: &BgOffer,
    index: usize,
) -> Vec<(String, i32)> {
    let Some(tier) = tier_now(state) else {
        return Vec::new();
    };
    let swaps = offer.swapped.iter().filter(|swapped| **swapped).count();
    let now = own
        .seen_augments
        .len()
        .saturating_sub(offer.options.len() + swaps);
    let (earlier, now) = own.seen_augments.split_at(now);
    let beside = |augment: &BgAugment| {
        let others = offer.options.iter().enumerate();
        others
            .filter(|(at, _)| *at != index)
            .filter_map(|(_, id)| content.augments.get(id))
            .map(|other| Broken::by(augment.category, other.category))
            .max()
            .unwrap_or(Broken::Nothing)
    };
    let mut best = None;
    let mut left = Vec::new();
    for augment in content.augments.values() {
        let id = &augment.id;
        let had = offer.options.contains(id) || own.augments.iter().any(|held| held.id == *id);
        if had || augment.tier != tier || !offered_now(state, content, own, augment) {
            continue;
        }
        let rank = (now.contains(id), earlier.contains(id), beside(augment));
        if best.is_none_or(|best| rank < best) {
            best = Some(rank);
            left.clear();
        }
        if best == Some(rank) {
            left.push((id.clone(), augment.weight));
        }
    }
    left
}

/// The tier of the round's offers, if it has any.
fn tier_now(state: &BgState) -> Option<BgAugmentTier> {
    let slot = BG_AUGMENT_ROUNDS.iter().position(|at| *at == state.round)?;
    Some(state.augment_tiers[slot])
}

/// Whether the round allows `augment`, and from `BG_AUGMENT_TRIBE_ROUND` a tribe one only for a tribe that is fielded.
fn offered_now(state: &BgState, content: &BgContent, own: &BgSeat, augment: &BgAugment) -> bool {
    let of_no_tribe = state.round < BG_AUGMENT_TRIBE_ROUND || augment.category != BgAugmentCategory::Tribe;
    let fielded = || {
        BG_TRIBES
            .iter()
            .filter(|tribe| augment.tribe.is_none_or(|named| named == **tribe))
            .any(|tribe| fielded_of(content, own, *tribe) > 0)
    };
    augment.rounds.contains(&state.round) && (of_no_tribe || fielded())
}

/// Which of BG8's guards two options of one offer break (R9249008), the one that gives way first before the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Broken {
    Nothing,
    CategoryTwice,
    EconomyBesideStreak,
}

impl Broken {
    fn by(one: BgAugmentCategory, other: BgAugmentCategory) -> Broken {
        use BgAugmentCategory::{Economy, Streak};
        match (one, other) {
            (Economy, Streak) | (Streak, Economy) => Broken::EconomyBesideStreak,
            _ if one == other => Broken::CategoryTwice,
            _ => Broken::Nothing,
        }
    }
}

/// Whether every one of `options` is of the tier the lobby offers this round.
pub fn bg_offer_of_tier(state: &BgState, content: &BgContent, options: &[String]) -> bool {
    let tier = |id| content.augments.get(id).map(|augment| augment.tier);
    tier_now(state).is_some_and(|now| options.iter().all(|id| tier(id) == Some(now)))
}

/// Whether `options` keep both guards of an offer.
pub fn bg_offer_stands(content: &BgContent, options: &[String]) -> bool {
    let augments: Vec<&BgAugment> = options.iter().filter_map(|id| content.augments.get(id)).collect();
    let pairs = augments.iter().enumerate();
    pairs
        .flat_map(|(at, one)| augments[at + 1..].iter().map(move |other| (one, other)))
        .all(|(one, other)| Broken::by(one.category, other.category) == Broken::Nothing)
}
