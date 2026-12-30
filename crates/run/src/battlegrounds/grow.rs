//! The augments' numbers that grow (R9949000): an augment with a `scale` is written for a number of 1.

use jackioh_engine::wire::Keyword;

use super::combat::WarbandPerk;
use super::content::{BgAugment, BgContent, BgEffect, BgGrowth, BgPassive, BgRule, BgScale};
use super::{BgOutcome, BgSeat};

impl BgScale {
    fn at(&self, own: &BgSeat) -> i32 {
        let more = match self.with {
            BgGrowth::Tier => own.tier - 1,
            BgGrowth::Wins => {
                let won = |result: &&super::BgResult| result.outcome == BgOutcome::Won;
                own.results.iter().filter(won).count() as i32
            }
            BgGrowth::WinsInRow => own.streak,
            BgGrowth::LossesInRow => -own.streak,
        };
        let at = more.max(0) as usize;
        self.n.get(at).or(self.n.last()).copied().unwrap_or(1)
    }
}

impl BgAugment {
    /// What its number is for `own` now, if it has one.
    pub(super) fn number(&self, own: &BgSeat) -> Option<i32> {
        self.scale.as_ref().map(|scale| scale.at(own))
    }

    pub(super) fn rules_at(&self, n: Option<i32>) -> Vec<BgRule> {
        let mut rules = self.rules.clone();
        for effect in rules.iter_mut().flat_map(|rule| &mut rule.effects) {
            effect.grow(n.unwrap_or(1));
        }
        rules
    }

    pub(super) fn passives_at(&self, n: Option<i32>) -> Vec<BgPassive> {
        let mut passives = self.passives.clone();
        for passive in &mut passives {
            passive.grow(n.unwrap_or(1));
        }
        passives
    }
}

/// The augment `own` holds in place `index`, and its number.
pub(super) fn held_at<'c>(
    content: &'c BgContent,
    own: &BgSeat,
    index: usize,
) -> Option<(&'c BgAugment, Option<i32>)> {
    let augment = content.augments.get(&own.augments.get(index)?.id)?;
    Some((augment, augment.number(own)))
}

impl BgEffect {
    /// Stats, Armor and gold grow; what else an effect says holds for every number.
    fn grow(&mut self, by: i32) {
        match self {
            BgEffect::Buff {
                attack,
                health,
                keywords,
                ..
            } => {
                *attack *= by;
                *health *= by;
                for keyword in keywords {
                    if let Keyword::Armor { n } = keyword {
                        *n *= by;
                    }
                }
            }
            BgEffect::Gold { n } | BgEffect::GoldNext { n } => *n *= by,
            _ => {}
        }
    }
}

impl BgPassive {
    /// As `BgEffect::grow`; the highest tier of `FuseFrom` too.
    fn grow(&mut self, by: i32) {
        match self {
            BgPassive::ShopBuff { attack, health } => {
                *attack *= by;
                *health *= by;
            }
            BgPassive::KeepGold { max: n }
            | BgPassive::FuseFrom { tier_max: n, .. }
            | BgPassive::Perk {
                perk: WarbandPerk::FallSummon { health: n, .. },
            } => *n *= by,
            _ => {}
        }
    }
}
