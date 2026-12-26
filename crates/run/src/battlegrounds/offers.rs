//! BG7 and BG8: the heroes and the augments a seat is offered.

use std::collections::BTreeMap;

use super::content::{BgAugment, BgAugmentCategory, BgAugmentTier, BgTrigger};
use super::rules::{Source, Stream, Table, fielded_of};
use super::{BG_TRIBES, BgHeld, BgOffer};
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

    /// One augment to stand beside `others`: unseen, offered on this round, of the round's tier while that has
    /// one, and never making the offer all economy or all tribe.
    fn draw_augment(&mut self, seat: usize, others: &[String]) -> Option<String> {
        let round = self.state.round;
        let slot = BG_AUGMENT_ROUNDS.iter().position(|at| *at == round)?;
        let own = self.seat(seat);
        let alike = |category: BgAugmentCategory| {
            others.len() + 1 == BG_AUGMENT_OPTIONS
                && others.iter().all(|id| {
                    self.content
                        .augments
                        .get(id)
                        .is_some_and(|other| other.category == category)
                })
        };
        let fielded = |augment: &BgAugment| {
            round < BG_AUGMENT_TRIBE_ROUND
                || augment.category != BgAugmentCategory::Tribe
                || BG_TRIBES
                    .iter()
                    .filter(|tribe| augment.tribe.is_none_or(|named| named == **tribe))
                    .any(|tribe| fielded_of(self.content, own, *tribe) > 0)
        };
        let offered = fallbacks(self.state.augment_tiers[slot])
            .into_iter()
            .find_map(|tier| {
                let ids: Vec<&String> = self
                    .content
                    .augments
                    .values()
                    .filter(|augment| augment.tier == tier && augment.rounds.contains(&round))
                    .filter(|augment| !own.seen_augments.contains(&augment.id) && fielded(augment))
                    .filter(|augment| {
                        !matches!(
                            augment.category,
                            BgAugmentCategory::Economy | BgAugmentCategory::Tribe
                        ) || !alike(augment.category)
                    })
                    .map(|augment| &augment.id)
                    .collect();
                (!ids.is_empty()).then_some(ids)
            })?;
        self.rng(Stream::Seat(seat))
            .pick(&offered)
            .map(|id| (*id).clone())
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
        let others: Vec<String> = offer
            .options
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != index)
            .map(|(_, id)| id.clone())
            .collect();
        let id = self
            .draw_augment(seat, &others)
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
