//! R9971001: what of a position would be drawn in its shop, found by walking the rules of all it may deal.

use std::collections::BTreeSet;

use super::super::content::{BgContent, BgEffect, BgRule, BgSelect, BgTrigger};
use super::super::rules::name_of;
use super::{BgPuzzlePosition, BgPuzzleShop, BgPuzzleSide};

/// What an effect may do beyond the certain.
enum Leaves<'c> {
    Nothing,
    Luck,
    /// Effects that run in it.
    Effects(&'c [BgEffect]),
    /// Cards that come of it.
    Cards(&'c [String]),
}

/// Every effect is named: a new one has to say which it is.
fn leaves(effect: &BgEffect) -> Leaves<'_> {
    let of = |to: &BgSelect| {
        if to.random.is_some() {
            Leaves::Luck
        } else {
            Leaves::Nothing
        }
    };
    match effect {
        BgEffect::Buff { to, .. }
        | BgEffect::Remember { to, .. }
        | BgEffect::StandingAs { to, .. }
        | BgEffect::AddCopy { to }
        | BgEffect::SummonCopy { to }
        | BgEffect::MakeRadiant { to }
        | BgEffect::Fuse { to }
        | BgEffect::Eat { to }
        | BgEffect::Will { to, .. }
        | BgEffect::Vanilla { to } => of(to),
        BgEffect::RandomKeyword { .. }
        | BgEffect::Flips { .. }
        | BgEffect::Armor { .. }
        | BgEffect::Find { .. }
        | BgEffect::AddRandom { .. }
        | BgEffect::AddFoeUnit { .. }
        | BgEffect::Transform { .. }
        | BgEffect::EatInShop { .. }
        | BgEffect::TriggerCry { .. }
        | BgEffect::CastRandom { .. }
        | BgEffect::ArmTrap
        | BgEffect::Trade { .. } => Leaves::Luck,
        BgEffect::NextCombat { effects } | BgEffect::Letter { effects, .. } => Leaves::Effects(effects),
        BgEffect::Add { card, .. } => Leaves::Cards(std::slice::from_ref(card)),
        BgEffect::CastOne { cards } => Leaves::Cards(cards),
        // A `Later` is a round this turn never sees.
        BgEffect::Later { .. }
        | BgEffect::Standing { .. }
        | BgEffect::GrowStarship { .. }
        | BgEffect::Gold { .. }
        | BgEffect::GoldNext { .. }
        | BgEffect::FreeRefreshes { .. }
        | BgEffect::BackrowLess { .. }
        | BgEffect::LoseHealth { .. }
        | BgEffect::HalveHealth
        | BgEffect::TierUp { .. }
        | BgEffect::CloseShop { .. }
        | BgEffect::Keep { .. }
        | BgEffect::Opening { .. } => Leaves::Nothing,
    }
}

/// Whether a rule for `on` can still run: the turn starts with its shop open and ends with the fight.
fn comes_up(on: BgTrigger, solver: bool) -> bool {
    match on {
        BgTrigger::Combat => true,
        BgTrigger::Cry
        | BgTrigger::Cast
        | BgTrigger::Sold
        | BgTrigger::Power
        | BgTrigger::ShopEnd
        | BgTrigger::Bought
        | BgTrigger::FriendPlayed
        | BgTrigger::SpellCast
        | BgTrigger::TrapSet
        | BgTrigger::FriendSold
        | BgTrigger::Ate
        | BgTrigger::Refreshed
        | BgTrigger::TieredUp => solver,
        BgTrigger::Picked
        | BgTrigger::RoundStart
        | BgTrigger::Won
        | BgTrigger::Lost
        | BgTrigger::FriendDied
        | BgTrigger::EnemyDied
        | BgTrigger::Death => false,
    }
}

struct Walk<'c> {
    content: &'c BgContent,
    solver: bool,
    seen: BTreeSet<&'c str>,
}

impl<'c> Walk<'c> {
    /// The name of what leaves something to luck: `name`, or a card that comes of it.
    fn rules(&mut self, name: &'c str, rules: &'c [BgRule]) -> Option<&'c str> {
        let solver = self.solver;
        let due = rules.iter().filter(|rule| comes_up(rule.on, solver));
        due.into_iter().find_map(|rule| self.effects(name, &rule.effects))
    }

    fn effects(&mut self, name: &'c str, effects: &'c [BgEffect]) -> Option<&'c str> {
        effects.iter().find_map(|effect| match leaves(effect) {
            Leaves::Nothing => None,
            Leaves::Luck => Some(name),
            Leaves::Effects(effects) => self.effects(name, effects),
            Leaves::Cards(cards) => cards.iter().find_map(|card| self.card(card)),
        })
    }

    /// Both faces: a plain copy may fuse in the turn.
    fn card(&mut self, id: &str) -> Option<&'c str> {
        let content = self.content;
        let (id, faces): (&str, [&[BgRule]; 2]) = if let Some(unit) = content.units.get(id) {
            (&unit.id, [unit.rules_of(false), unit.rules_of(true)])
        } else if let Some(entry) = content.backrow.get(id) {
            (&entry.id, [entry.rules_of(false), entry.rules_of(true)])
        } else {
            let spell = content.spells.get(id)?;
            (&spell.id, [&spell.rules, &[]])
        };
        if !self.seen.insert(id) {
            return None;
        }
        let name = name_of(content, id);
        faces.into_iter().find_map(|rules| self.rules(name, rules))
    }

    fn hero(&mut self, id: &str) -> Option<&'c str> {
        let hero = self.content.heroes.get(id)?;
        self.rules(&hero.name, &hero.power.rules)
    }

    fn augment(&mut self, id: &str) -> Option<&'c str> {
        let augment = self.content.augments.get(id)?;
        self.rules(&augment.name, &augment.rules)
    }

    fn side(&mut self, side: &BgPuzzleSide) -> Option<&'c str> {
        let hero = self.hero(&side.hero);
        hero.or_else(|| side.augments.iter().find_map(|id| self.augment(id)))
            .or_else(|| {
                let mut fielded = side.board.iter().chain(&side.backrow).flatten();
                fielded.find_map(|card| self.card(&card.id))
            })
    }

    fn shop(&mut self, shop: &BgPuzzleShop) -> Option<&'c str> {
        let units = shop.units.iter().map(|unit| &unit.id);
        let mut shown = units.chain(&shop.spell).chain(&shop.backrow);
        shown.find_map(|id| self.card(id))
    }
}

/// The name of a card, hero or augment of `position` whose result in its shop would be drawn, if one is.
pub(super) fn left_to_luck<'c>(position: &BgPuzzlePosition, content: &'c BgContent) -> Option<&'c str> {
    let walk = |solver| Walk {
        content,
        solver,
        seen: BTreeSet::new(),
    };
    let mut own = walk(true);
    own.side(&position.solver)
        .or_else(|| position.hand.iter().find_map(|card| own.card(&card.id)))
        .or_else(|| {
            let mut shops = std::iter::once(&position.shop).chain(&position.refreshes);
            shops.find_map(|shop| own.shop(shop))
        })
        .or_else(|| {
            let mut found = position.finds.iter().flat_map(|find| &find.options);
            found.find_map(|id| own.card(id))
        })
        .or_else(|| walk(false).side(&position.enemy))
}

/// Whether the card, hero or augment `id` leaves nothing in the shop to luck by itself, on the solver's side or the
/// enemy's (R9972001).
pub(super) fn is_certain(content: &BgContent, id: &str, solver: bool) -> bool {
    let mut walk = Walk {
        content,
        solver,
        seen: BTreeSet::new(),
    };
    let left = walk.hero(id).or_else(|| walk.augment(id));
    left.or_else(|| walk.card(id)).is_none()
}
