//! What a bot thinks of the rules that hold a tribe together (#9965).

use jackioh_engine::config::SKIRMISH_PIECES_LEAST;
use jackioh_engine::wire::{AttackHealth, Keyword, KeywordKind, has_keyword};

use super::super::content::{
    BgBackrowKind, BgCondition, BgEffect, BgOnce, BgPassive, BgTribe, BgTrigger, BgUnit,
};
use super::super::view::BgCardView;
use super::worth::{Scene, percent, typical};
use super::{Bot, id};
use crate::config::{BG_BOT_PIECE, BG_BOT_STAT, BG_BOT_STAY, BG_NESTED_MAX, BG_RADIANT_FACTOR};

impl Bot<'_> {
    /// What its Units do on hearing `on`, `event` being the card it is about.
    pub(super) fn overheard(&self, on: BgTrigger, event: Option<&BgCardView>, nested: i32) -> i32 {
        let heard = |this: &BgCardView| -> i32 {
            let rules = self.rules(this).iter().filter(|rule| rule.on == on);
            let due = rules.filter(|rule| {
                rule.when.iter().all(|condition| match condition {
                    BgCondition::Event { filter } => event.is_some_and(|event| self.fits(event, filter)),
                    _ => true,
                })
            });
            let scene = Scene {
                this: Some(this),
                target: None,
                nested,
            };
            due.map(|rule| self.effects(&rule.effects, scene)).sum()
        };
        let hears =
            |this: &&BgCardView| on == BgTrigger::Ate || event.is_none_or(|event| event.uid != this.uid);
        percent(self.units().filter(hears).map(heard).sum(), self.care())
    }

    /// What setting a Trap does beside the Trap: a rule for the first of a shop is spent while one is set, since
    /// each goes with its fight.
    pub(super) fn trap_heard(&self) -> i32 {
        let is_trap = |card: &BgCardView| {
            let entry = self.content.backrow.get(id(card));
            entry.is_none_or(|entry| entry.kind == BgBackrowKind::Trap) && !self.is_unit(card)
        };
        if self.own.backrow.iter().flatten().any(is_trap) {
            0
        } else {
            self.overheard(BgTrigger::TrapSet, None, 0)
        }
    }

    /// What selling `card` does beside its gold. Whether the shop's first is still to come is not shown.
    pub(super) fn sale_heard(&self, card: &BgCardView) -> i32 {
        let once = |card: &BgCardView| {
            let mut rules = self
                .rules(card)
                .iter()
                .filter(|rule| rule.on == BgTrigger::FriendSold);
            rules.all(|rule| rule.once == Some(BgOnce::Shop))
        };
        let heard = self.overheard(BgTrigger::FriendSold, Some(card), 0);
        if self.units().all(once) { heard / 2 } else { heard }
    }

    /// Eating `n` of the Units the shop shows.
    pub(super) fn meals(&self, scene: Scene<'_>, n: i32) -> i32 {
        if scene.nested >= BG_NESTED_MAX {
            return 0;
        }
        let eater = scene.this.or(scene.target);
        let heard = |eater| self.overheard(BgTrigger::Ate, Some(eater), scene.nested + 1);
        let shown: Vec<i32> = self
            .own
            .shop
            .units
            .iter()
            .filter(|card| !card.kept)
            .map(|card| (card.attack + card.health) * BG_BOT_STAT)
            .collect();
        let each = match shown.len() as i32 {
            0 => typical(self.seat.tier) / 2,
            count => shown.iter().sum::<i32>() / count,
        };
        n * (each + eater.map_or(0, heard))
    }

    /// Stats for each Unit it has of one of these tribes, and the next.
    pub(super) fn for_tribes(&self, tribes: &[BgTribe], stats: i32) -> i32 {
        let of = |card: &&BgCardView| card.tribes.iter().any(|tribe| tribes.contains(tribe));
        stats * BG_BOT_STAT * (self.units().filter(of).count() as i32 + 1)
    }

    /// The part of a Starship it has, in percent.
    fn moored(&self) -> i32 {
        if self
            .passives()
            .iter()
            .any(|passive| matches!(passive, BgPassive::Starship { .. }))
        {
            return 100;
        }
        let pieces = self
            .units()
            .filter(|card| self.shows(card, KeywordKind::StarshipPiece));
        (100 * pieces.count() as i32 / SKIRMISH_PIECES_LEAST as i32).min(100)
    }

    pub(super) fn ship_grown(&self, stats: i32) -> i32 {
        percent(stats * BG_BOT_STAT, self.moored())
    }

    /// What one more Starship Piece makes of what the Starship has gained.
    pub(super) fn carries(&self) -> i32 {
        let AttackHealth { attack, health } = self.own.starship;
        (attack + health) * BG_BOT_STAT / SKIRMISH_PIECES_LEAST as i32
    }

    /// What `keywords` add to `to` beyond themselves: a Unit made a Starship Piece fights again in the ship.
    pub(super) fn enlisted(&self, keywords: &[Keyword], to: Option<&BgCardView>) -> i32 {
        let gives = has_keyword(keywords, KeywordKind::StarshipPiece);
        let new = to.filter(|card| gives && !self.shows(card, KeywordKind::StarshipPiece));
        new.map_or(0, |card| {
            let face = self
                .content
                .units
                .get(id(card))
                .map_or((0, 0), |unit| unit.stats(card.radiant));
            percent((face.0 + face.1) * BG_BOT_STAT, BG_BOT_PIECE.0) + self.carries()
        })
    }

    /// `BgUnit::leaves`, over the rounds it is expected to stay.
    pub(super) fn left_behind(&self, unit: &BgUnit, card: &BgCardView) -> i32 {
        let scene = Scene {
            this: Some(card),
            ..Scene::default()
        };
        let times = BG_BOT_STAY * if card.radiant { BG_RADIANT_FACTOR } else { 1 };
        let effects: &[BgEffect] = &unit.leaves;
        times * self.effects(effects, scene)
    }
}
