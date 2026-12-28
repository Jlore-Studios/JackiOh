//! BG7 and BG8: the heroes and the augments a seat is offered.

use std::collections::BTreeMap;

use super::content::{BgAugment, BgAugmentCategory, BgAugmentTier, BgContent, BgTrigger};
use super::rules::{Source, Stream, Table, fielded_of};
use super::{BG_TRIBES, BgHeld, BgOffer, BgSeat, BgState};
use crate::config::{
    BG_AUGMENT_OPTIONS, BG_AUGMENT_ROUNDS, BG_AUGMENT_TIER_WEIGHTS, BG_AUGMENT_TRIBE_ROUND, BG_HERO_OPTIONS,
};

/// The other tiers an offer falls back to, in order, once a tier has nothing unseen left: the weaker first, so
/// running out is never a prize.
fn fallbacks(tier: BgAugmentTier) -> [BgAugmentTier; 3] {
    use BgAugmentTier::{Gold, Prismatic, Silver};
    match tier {
        Silver => [Silver, Gold, Prismatic],
        Gold => [Gold, Silver, Prismatic],
        Prismatic => [Prismatic, Gold, Silver],
    }
}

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
        let mut options: Vec<String> = Vec::new();
        while options.len() < BG_AUGMENT_OPTIONS {
            let Some(id) = self.draw_augment(seat, &options) else {
                break;
            };
            self.seat_mut(seat).seen_augments.push(id.clone());
            options.push(id);
        }
        if options.is_empty() {
            return;
        }
        let swapped = vec![false; options.len()];
        self.seat_mut(seat).offer = Some(BgOffer { options, swapped });
    }

    fn draw_augment(&mut self, seat: usize, others: &[String]) -> Option<String> {
        let left = augments_left(&self.state, self.content, self.seat(seat), others);
        self.rng(Stream::Seat(seat)).pick(&left).cloned()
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
            .draw_augment(seat, &offer.beside(index))
            .ok_or("There is no other augment left to swap to.")?;
        let own = self.seat_mut(seat);
        own.seen_augments.push(id.clone());
        if let Some(offer) = &mut own.offer {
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

impl BgOffer {
    /// The options but the one at `index`.
    pub(super) fn beside(&self, index: usize) -> Vec<String> {
        let mut others = self.options.clone();
        others.remove(index);
        others
    }
}

/// The augments one drawn to stand beside `others` is drawn from: unseen, offered on this round, of the round's tier
/// while that has one, and beside them by the guard (`may_stand_beside`).
pub(super) fn augments_left(
    state: &BgState,
    content: &BgContent,
    own: &BgSeat,
    others: &[String],
) -> Vec<String> {
    let round = state.round;
    let Some(slot) = BG_AUGMENT_ROUNDS.iter().position(|at| *at == round) else {
        return Vec::new();
    };
    let beside = |augment: &BgAugment| {
        let mut others = others.iter().filter_map(|id| content.augments.get(id));
        others.all(|other| may_stand_beside(augment.category, other.category))
    };
    let fielded = |augment: &BgAugment| {
        round < BG_AUGMENT_TRIBE_ROUND
            || augment.category != BgAugmentCategory::Tribe
            || BG_TRIBES
                .iter()
                .filter(|tribe| augment.tribe.is_none_or(|named| named == **tribe))
                .any(|tribe| fielded_of(content, own, *tribe) > 0)
    };
    fallbacks(state.augment_tiers[slot])
        .into_iter()
        .map(|tier| {
            content
                .augments
                .values()
                .filter(|augment| augment.tier == tier && augment.rounds.contains(&round))
                .filter(|augment| !own.seen_augments.contains(&augment.id) && fielded(augment))
                .filter(|augment| beside(augment))
                .map(|augment| augment.id.clone())
                .collect::<Vec<String>>()
        })
        .find(|ids| !ids.is_empty())
        .unwrap_or_default()
}

/// BG8's guard (R9249008): an offer has no category twice, and no economy beside a streak.
fn may_stand_beside(one: BgAugmentCategory, other: BgAugmentCategory) -> bool {
    use BgAugmentCategory::{Economy, Streak};
    one != other && !matches!((one, other), (Economy, Streak) | (Streak, Economy))
}

/// Whether `options` may stand in one offer.
pub fn bg_offer_stands(content: &BgContent, options: &[String]) -> bool {
    let augments: Vec<&BgAugment> = options.iter().filter_map(|id| content.augments.get(id)).collect();
    let pairs = augments.iter().enumerate();
    pairs
        .flat_map(|(at, one)| augments[at + 1..].iter().map(move |other| (one, other)))
        .all(|(one, other)| may_stand_beside(one.category, other.category))
}
