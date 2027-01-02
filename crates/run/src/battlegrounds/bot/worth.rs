//! What a bot thinks things are worth, in tenths of a point of Attack or Health, read off the vocabulary the content
//! is written in and never off a card's id. The effects and passives are matched whole: a new one is given a worth.

use jackioh_engine::effects::buff::{candidates_beside, skirmish_pool_keywords};
use jackioh_engine::layers::grants_flexible;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{Keyword, KeywordKind, has_keyword};

use super::super::combat::WarbandPerk;
use super::super::content::{
    BgAugment, BgBackrow, BgBackrowKind, BgCondition, BgEffect, BgFilter, BgKind, BgOnce, BgPassive, BgPick,
    BgRule, BgSelect, BgTiers, BgTribe, BgTrigger, BgUnit, BgWho, copies_to_fuse,
};
use super::super::rules::entry_fits;
use super::super::view::BgCardView;
use super::{Bot, best, id};
use crate::config::*;

/// Whose rule an effect is, and what it is aimed at, as far as either is known.
#[derive(Clone, Copy, Default)]
pub(super) struct Scene<'b> {
    pub(super) this: Option<&'b BgCardView>,
    pub(super) target: Option<&'b BgCardView>,
    pub(super) nested: i32,
}

pub(super) fn percent(worth: i32, percent: i32) -> i32 {
    worth * percent / 100
}

/// What a Unit of `tier` nobody has seen is worth.
pub(super) fn typical(tier: i32) -> i32 {
    BG_BOT_CARD.0 + BG_BOT_CARD.1 * tier.min(BG_TIER_MAX)
}

pub(super) fn keyword_worth(keyword: &Keyword, attack: i32) -> i32 {
    let times = match keyword {
        Keyword::Armor { n } => *n,
        _ => 1,
    };
    BG_BOT_KEYWORDS
        .iter()
        .find(|(kind, ..)| *kind == keyword.kind())
        .map_or(0, |(_, flat, each)| times * flat + each * attack.max(0))
}

impl Bot<'_> {
    /// How this bot misjudges `key` for the whole shop. It is drawn from what the seat sees, never from the
    /// lobby's seed.
    pub(super) fn noise(&self, key: &str) -> i32 {
        let most = self.of(&BG_BOT_NOISE);
        if most == 0 {
            return 0;
        }
        let hero = self.seat.hero.as_deref().unwrap_or_default();
        let seed = format!("bot{}-{}-{hero}-{key}", self.view.seat, self.view.round);
        Rng::new(&seed, 0).int(most + 1)
    }

    /// How much this bot likes `key` for its own sake, up to `most`: the same at every strength, so that the best do
    /// not all choose alike (R9264000).
    pub(super) fn taste(&self, key: &str, most: i32) -> i32 {
        let heroes: Vec<&str> = self
            .view
            .seats
            .iter()
            .filter_map(|seat| seat.hero.as_deref())
            .collect();
        let seed = format!(
            "taste{}-{}-{}-{key}",
            self.view.seat,
            self.view.round,
            heroes.join(" ")
        );
        Rng::new(&seed, 0).int(most + 1)
    }

    fn unit(&self, card: &BgCardView) -> Option<&BgUnit> {
        self.content.units.get(id(card))
    }

    pub(super) fn rules(&self, card: &BgCardView) -> &[BgRule] {
        let unit = self.unit(card).filter(|_| !card.vanilla);
        unit.map_or(&[], |unit| unit.rules_of(card.radiant))
    }

    fn keywords(&self, card: &BgCardView) -> Vec<Keyword> {
        let face = self.unit(card).filter(|_| !card.vanilla).map(|unit| {
            if card.radiant {
                &unit.radiant_keywords
            } else {
                &unit.keywords
            }
        });
        face.into_iter()
            .flatten()
            .chain(&card.keywords)
            .cloned()
            .collect()
    }

    pub(super) fn shows(&self, card: &BgCardView, keyword: KeywordKind) -> bool {
        has_keyword(&self.keywords(card), keyword)
    }

    pub(super) fn fits(&self, card: &BgCardView, filter: &BgFilter) -> bool {
        self.unit(card).is_some_and(|unit| {
            entry_fits(unit, &card.tribes, &self.keywords(card), filter)
                && !(filter.plain && card.radiant)
                && !(filter.text && (card.vanilla || unit.text_of(card.radiant).is_empty()))
                && filter.lane.is_none_or(|lane| {
                    let on_it = self.own.board[lane as usize - 1].as_ref();
                    on_it.is_some_and(|held| held.uid == card.uid)
                })
                && filter.right.is_none_or(|tribe| {
                    self.right_of(card)
                        .is_some_and(|right| right.tribes.contains(&tribe))
                })
                && !(filter.in_shop && self.traded_for(unit.tier).next().is_none())
        })
    }

    /// The row it stands in, and where in it, 0-based.
    fn place(&self, card: &BgCardView) -> Option<(&[Option<BgCardView>], usize)> {
        let on = |held: &Option<BgCardView>| held.as_ref().is_some_and(|held| held.uid == card.uid);
        [&self.own.board, &self.own.backrow]
            .into_iter()
            .find_map(|row| Some((row.as_slice(), row.iter().position(on)?)))
    }

    fn right_of(&self, card: &BgCardView) -> Option<&BgCardView> {
        let (row, at) = self.place(card)?;
        let mut right = row.iter().skip(at + 1).flatten();
        right.find(|card| self.unit(card).is_some())
    }

    fn traded_for(&self, tier: i32) -> impl Iterator<Item = &BgCardView> {
        let up_to = move |card: &&BgCardView| self.unit(card).is_some_and(|unit| unit.tier <= tier);
        self.own.shop.units.iter().filter(up_to)
    }

    pub(super) fn fielded(&self, tribe: BgTribe) -> i32 {
        self.units().filter(|card| card.tribes.contains(&tribe)).count() as i32
    }

    /// The rounds still to come, this one among them.
    fn rounds_left(&self) -> i32 {
        (BG_BOT_GAME - self.view.round).max(BG_BOT_STAY)
    }

    pub(super) fn in_danger(&self) -> bool {
        self.seat.health + self.seat.armor <= BG_BOT_DANGER && self.seat.streak < 0
    }

    pub(super) fn passives(&self) -> Vec<BgPassive> {
        let hero = self
            .seat
            .hero
            .as_ref()
            .and_then(|hero| self.content.heroes.get(hero));
        let mut held = hero.map_or(Vec::new(), |hero| hero.power.passives.clone());
        held.extend(self.augments().flat_map(|(augment, n)| augment.passives_at(n)));
        held
    }

    /// The augments it holds, with their numbers.
    fn augments(&self) -> impl Iterator<Item = (&BgAugment, Option<i32>)> {
        let held = self.own.augments.iter();
        held.filter_map(|id| Some((self.content.augments.get(id)?, self.number(id))))
    }

    fn number(&self, augment: &str) -> Option<i32> {
        self.own.augment_numbers.get(augment).copied()
    }

    // ---- Units ----

    /// A Unit on the board: its stats and tier as anyone sees them, and as far as this bot's care goes what else it
    /// does there.
    pub(super) fn kept(&self, card: &BgCardView) -> i32 {
        let Some(unit) = self.unit(card) else {
            return 0;
        };
        let plain = (card.attack + card.health) * BG_BOT_STAT + unit.tier * BG_BOT_TIER_WORTH;
        let others = self.units().filter(|other| other.uid != card.uid);
        let kin = others
            .filter(|other| other.tribes.iter().any(|tribe| card.tribes.contains(tribe)))
            .count() as i32;
        let mut worth = self.said(card) + kin * BG_BOT_KIN_WORTH;
        // Not played yet, it still has its whole sleep to come.
        let asleep = if card.vanilla || self.place(card).is_some() {
            card.dormant
        } else {
            unit.dormant
        };
        worth -= (plain + worth) * asleep / (asleep + BG_BOT_STAY);
        let liked = if card.tribes.contains(&self.lean) {
            self.liking
        } else {
            0
        };
        plain + liked + percent(worth, self.care()) + self.noise(&format!("{} {}", card.uid, unit.id))
    }

    /// What its keywords and its text do.
    fn said(&self, card: &BgCardView) -> i32 {
        let keywords: i32 = self
            .keywords(card)
            .iter()
            .map(|keyword| self.keyword(keyword, card.attack))
            .sum();
        let Some(unit) = self.unit(card).filter(|_| !card.vanilla) else {
            return keywords;
        };
        let fed = unit.per_spell.map_or(0, |each| each.attack + each.health);
        let growth = self.over(self.rules(card), Some(card), BG_BOT_STAY)
            + fed * BG_BOT_STAT * BG_BOT_STAY * if card.radiant { BG_RADIANT_FACTOR } else { 1 };
        let words = if unit.trick > 0 {
            self.trick(unit.trick)
        } else {
            words(unit, card.radiant)
        };
        let piece = self.shows(card, KeywordKind::StarshipPiece);
        keywords
            + words
            + launched(unit, card.radiant)
            + if piece { self.carries() } else { 0 }
            + growth
            + self.left_behind(unit, card)
    }

    /// A Unit as it is played: what it is on the board, its Cry and a Radiant copy's find.
    pub(super) fn played(&self, card: &BgCardView) -> i32 {
        let find = if card.radiant {
            self.drawn(self.seat.tier + 1)
        } else {
            0
        };
        self.kept(card) + find + percent(self.cry(card, 0), self.care())
    }

    fn cry(&self, card: &BgCardView, nested: i32) -> i32 {
        let scene = Scene {
            this: Some(card),
            target: None,
            nested,
        };
        self.aimed(self.rules(card), BgTrigger::Cry, scene, None).0
    }

    /// What its copies already owned add to one more: a pair is a promise, the last copy a Radiant Unit and its find.
    pub(super) fn matched(&self, card: &BgCardView) -> i32 {
        let Some(unit) = self.unit(card).filter(|_| !card.radiant) else {
            return 0;
        };
        let copies = self
            .own
            .hand
            .iter()
            .chain(self.units())
            .filter(|held| held.id == card.id && held.uid != card.uid && !held.radiant)
            .count();
        let need = copies_to_fuse(&self.passives(), unit.tier);
        if copies == 0 {
            0
        } else if copies + 1 >= need {
            (unit.attack + unit.health) * BG_BOT_STAT + self.drawn(self.seat.tier + 1)
        } else {
            BG_BOT_PAIR_WORTH
        }
    }

    /// The Unit it would miss least of those whose place `played` could have, and how much.
    pub(super) fn weakest(&self, played: &BgCardView) -> Option<(i32, &BgCardView)> {
        let behind = played.flexible || self.steps_back().is_some();
        let front = |card: &BgCardView| self.own.board.iter().flatten().any(|held| held.uid == card.uid);
        self.least_missed(|card| behind || front(card))
    }

    /// The Unit it would miss least of those that `may` go, and how much.
    pub(super) fn least_missed(&self, may: impl Fn(&BgCardView) -> bool) -> Option<(i32, &BgCardView)> {
        best(self.units().filter(|card| may(card)).map(|card| {
            let sold = Scene {
                this: Some(card),
                ..Scene::default()
            };
            let sale = self.aimed(self.rules(card), BgTrigger::Sold, sold, None).0;
            let paid = card.gold * BG_BOT_GOLD + percent(sale, self.care()) + self.sale_heard(card);
            (paid - self.kept(card) - self.matched(card) / 2, card)
        }))
        .map(|(worth, card)| (-worth, card))
    }

    pub(super) fn unit_gain(&self, card: &BgCardView) -> i32 {
        let matched = self.matched(card);
        let played = self.played(card);
        if self.has_room(card) {
            return played + matched + BG_BOT_BODY;
        }
        // It joins a Unit, so none makes way for it.
        if self.shows(card, KeywordKind::Equip) && self.units().any(|host| host.dormant == 0) {
            return played + matched;
        }
        // A backrow card may make way too.
        let set = self.weakest_set().filter(|_| card.flexible);
        let set = set.map(|(worth, ..)| worth - BG_BOT_BODY);
        let weakest = self.weakest(card).map(|(worth, _)| worth);
        let least = weakest.into_iter().chain(set).min();
        let over = least.map_or(0, |worth| played - worth - BG_BOT_REPLACE_MARGIN);
        matched + over.max(if matched > 0 { 0 } else { i32::MIN / 2 })
    }

    /// Any card in a find or a hand, for choosing among them.
    pub(super) fn card_worth(&self, card: &BgCardView) -> i32 {
        if self.is_unit(card) {
            return self.played(card) + self.matched(card);
        }
        if let Some(entry) = self.content.backrow.get(id(card)) {
            return self.backrow_worth(entry);
        }
        let rules = self.content.spells.get(id(card)).map(|spell| &spell.rules);
        rules.map_or(0, |rules| {
            self.aimed(rules, BgTrigger::Cast, Scene::default(), None).0 + self.noise(&card.uid.to_string())
        })
    }

    // ---- Spells, powers and the backrow ----

    /// What casting this does and where to aim it; `None` when it could not be cast now.
    pub(super) fn spell(&self, card: &BgCardView) -> Option<(i32, Option<u32>)> {
        let spell = self.content.spells.get(id(card))?;
        self.usable(&spell.rules, card.targets.as_deref())?;
        let (worth, target) = self.aim(
            &spell.rules,
            BgTrigger::Cast,
            None,
            card.targets.as_deref().unwrap_or_default(),
        );
        Some((worth + self.noise(&format!("{} {}", card.uid, spell.id)), target))
    }

    /// A shop spell too dead to cast, held: half its net worth once a target or slot appears, less
    /// the room it takes. The play path never sees it, so it is bought but never played.
    pub(super) fn hold_worth(&self, card: &BgCardView) -> Option<i32> {
        let spell = self.content.spells.get(id(card))?;
        let generic: i32 = spell
            .rules
            .iter()
            .filter(|rule| rule.on == BgTrigger::Cast)
            .map(|rule| self.effects(&rule.effects, Scene::default()))
            .sum();
        let net = generic + self.stirred(BgTrigger::SpellCast, card) - card.gold * BG_BOT_GOLD;
        let room = (self.own.hand.len() as i32 + 1 - BG_BOT_HAND_FULL as i32).max(0) * BG_BOT_GOLD;
        Some(net / 2 - room + self.noise(&card.uid.to_string()))
    }

    /// The hero power's worth over its price, and its target; `None` when it could not be used now.
    pub(super) fn power(&self) -> Option<(i32, Option<u32>)> {
        if self.own.power_refusal.is_some() {
            return None;
        }
        let power = &self.content.heroes.get(self.seat.hero.as_ref()?)?.power;
        let targets = self.own.power_targets.as_deref();
        self.usable(&power.rules, targets)?;
        let (worth, target) = self.aim(&power.rules, BgTrigger::Power, None, targets.unwrap_or_default());
        Some((worth - power.price? * BG_BOT_GOLD + self.noise("power"), target))
    }

    /// Whether the rules would run: a Unit to aim at if they are aimed, and a slot and a Trap for one they arm.
    fn usable(&self, rules: &[BgRule], targets: Option<&[u32]>) -> Option<()> {
        if targets.is_some_and(<[u32]>::is_empty) {
            return None;
        }
        if !rules.iter().any(|rule| arms(&rule.effects)) {
            return Some(());
        }
        let backrow = &self.own.backrow;
        let slot = backrow.iter().take(self.own.slots as usize).any(Option::is_none);
        // One it cannot see may be any of them.
        let hidden = backrow.iter().flatten().filter(|held| held.id.is_none()).count();
        let unset = self
            .content
            .backrow
            .values()
            .filter(|entry| entry.kind == BgBackrowKind::Trap && entry.tier <= self.seat.tier)
            .filter(|entry| {
                backrow
                    .iter()
                    .flatten()
                    .all(|held| held.id.as_ref() != Some(&entry.id))
            })
            .count();
        (slot && unset > hidden).then_some(())
    }

    /// The worth of the rules for `on` and the target among `targets` that makes the most of them.
    pub(super) fn aim(
        &self,
        rules: &[BgRule],
        on: BgTrigger,
        this: Option<&BgCardView>,
        targets: &[u32],
    ) -> (i32, Option<u32>) {
        let scene = Scene {
            this,
            ..Scene::default()
        };
        self.aimed(rules, on, scene, Some(targets))
    }

    fn aimed(
        &self,
        rules: &[BgRule],
        on: BgTrigger,
        scene: Scene<'_>,
        targets: Option<&[u32]>,
    ) -> (i32, Option<u32>) {
        let rules = || rules.iter().filter(move |rule| rule.on == on);
        let run = |scene: Scene<'_>| -> i32 {
            rules()
                .filter(|rule| rule.target.is_none() || scene.target.is_some())
                .map(|rule| self.effects(&rule.effects, scene))
                .sum()
        };
        let Some((filter, in_shop)) = rules().find_map(|rule| Some((rule.target.as_ref()?, rule.in_shop)))
        else {
            return (run(scene), None);
        };
        let this = scene.this.map(|card| card.uid);
        let may = |card: &BgCardView| match targets {
            Some(targets) => targets.contains(&card.uid),
            None => Some(card.uid) != this && self.fits(card, filter),
        };
        let shown = in_shop.then_some(&self.own.shop.units).into_iter().flatten();
        let board = self.units().filter(|_| !in_shop);
        let scored = board.chain(shown).filter(|card| may(card)).map(|card| {
            let target = Some(card);
            let worth = run(Scene { target, ..scene });
            // Among equals the one that will stay; a clumsy bot is as likely to miss it.
            let stays = percent(self.kept(card), self.care()) / 10;
            let missed = self.noise(&format!("aim {}", card.uid)) / 2;
            (worth + stays + missed, (worth, Some(card.uid)))
        });
        best(scored).map_or_else(|| (run(scene), None), |(_, aimed)| aimed)
    }

    pub(super) fn backrow_worth(&self, entry: &BgBackrow) -> i32 {
        let close = BG_BOT_TRAP + entry.tier * BG_BOT_LANE_STEP;
        let worth = match entry.kind {
            BgBackrowKind::Trap if entry.trick > 0 => self.trick_once(entry.trick, close) + self.trap_heard(),
            BgBackrowKind::Trap if self.is_close() => close + self.trap_heard(),
            BgBackrowKind::Trap => BG_BOT_TRAP / 3 + self.trap_heard(),
            // One with no shop rule works in the fight, as far as there is a warband for it to work on.
            BgBackrowKind::FieldSpell | BgBackrowKind::FieldTrap => {
                let kept = self.over(&entry.rules, None, self.rounds_left() - 1);
                let fight = if entry.rules.is_empty() {
                    entry.price * BG_BOT_GOLD + entry.tier * BG_BOT_TRAP / 2
                } else {
                    0
                };
                let passives: i32 = entry.passives.iter().map(|passive| self.passive(passive)).sum();
                kept + passives * (self.rounds_left() - 1)
                    + fight * self.units().count() as i32 / BG_LANES as i32
            }
        };
        worth + self.noise(&entry.id) / 2
    }

    /// Whether what the table shows of the next opponent says the fight could go either way.
    fn is_close(&self) -> bool {
        self.ahead().abs() <= BG_BOT_CLOSE
    }

    /// How far ahead of the next opponent what the table shows says it is; under 0, behind.
    pub(super) fn ahead(&self) -> i32 {
        let foe = self.view.next.and_then(|foe| self.view.seats.get(foe.seat));
        foe.map_or(0, |foe| {
            let streak = |streak: i32| streak.clamp(-BG_BOT_STAY, BG_BOT_STAY);
            2 * (self.seat.tier - foe.tier) + streak(self.seat.streak) - streak(foe.streak)
        })
    }

    // ---- Heroes and augments, by the round ----

    pub(super) fn hero_worth(&self, id: &str) -> i32 {
        let Some(hero) = self.content.heroes.get(id) else {
            return 0;
        };
        let power = &hero.power;
        let rounds = self.rounds_left();
        let used = power.price.map_or(0, |price| {
            let uses = (rounds / power.every.max(1)).min(power.uses.unwrap_or(rounds));
            // Before there is a warband to aim it at, a power is worth what it would do to some Unit.
            let each: i32 = power
                .rules
                .iter()
                .filter(|rule| rule.on == BgTrigger::Power)
                .map(|rule| self.effects(&rule.effects, Scene::default()))
                .sum();
            uses * (each - price * BG_BOT_GOLD).max(0)
        });
        let passives: i32 = power.passives.iter().map(|passive| self.passive(passive)).sum();
        let total = hero.armor * BG_BOT_HEALTH + used + self.over(&power.rules, None, rounds);
        total / rounds + passives
    }

    pub(super) fn augment_worth(&self, id: &str) -> i32 {
        let Some(augment) = self.content.augments.get(id) else {
            return 0;
        };
        let rounds = self.rounds_left();
        let n = self.number(id);
        let rules = augment.rules_at(n);
        let now = self.aimed(&rules, BgTrigger::Picked, Scene::default(), None).0;
        let passives: i32 = augment
            .passives_at(n)
            .iter()
            .map(|passive| self.passive(passive))
            .sum();
        ((now + self.over(&rules, None, rounds)) / rounds + passives).min(BG_BOT_AUGMENT_MOST)
    }

    /// What it adds to each round.
    fn passive(&self, passive: &BgPassive) -> i32 {
        let fields = |card: &&BgCardView| {
            let entry = self.content.backrow.get(id(card));
            entry.is_some_and(|entry| entry.kind != BgBackrowKind::Trap)
        };
        match passive {
            BgPassive::ShopUnits { n } => n * BG_BOT_GOLD / 2,
            BgPassive::ShopBuff { attack, health } => (attack + health) * BG_BOT_STAT,
            BgPassive::FreeTrap => BG_BOT_TRAP / 2,
            BgPassive::FreeUnit { nth } => BG_UNIT_PRICE * BG_BOT_GOLD / nth.max(&1),
            BgPassive::KeepGold { max } => max * BG_BOT_GOLD / 4,
            BgPassive::TierUpLess { n } => n * BG_BOT_GOLD / 2,
            BgPassive::SharedTribe { less } => BG_BOT_KIN_WORTH + less * BG_BOT_GOLD / 2,
            BgPassive::TierAbove => BG_BOT_CARD.1,
            BgPassive::FuseFrom { copies, .. } => BG_BOT_PAIR_WORTH / (*copies).max(1) as i32,
            BgPassive::SaleByTier { extra } => (self.seat.tier + extra) * BG_BOT_GOLD / 2,
            BgPassive::RadiantFields => {
                self.own.backrow.iter().flatten().filter(fields).count() as i32 * BG_BOT_TRAP / 2
            }
            BgPassive::WinningStreak { refresh_less, .. } => refresh_less * BG_BOT_GOLD / 2,
            BgPassive::Again { on, times } => times * self.again(*on),
            BgPassive::Perk { perk } => self.perk(perk),
            BgPassive::StartDamage { n, from, later } => {
                let n = if self.view.round < *from { n } else { later };
                self.perk(&WarbandPerk::StartDamage { n: *n })
            }
            BgPassive::Starship { .. } => {
                percent(2 * self.seat.tier * BG_BOT_STAT, BG_BOT_PIECE.0) + BG_BOT_BODY / 2
            }
            // One that fights late, as `WarbandPerk::SummonAgain`'s does: half of one that fights from the start.
            BgPassive::Bunk => typical(self.seat.tier) / 2,
            BgPassive::EveryTribe => BG_LANES as i32 * BG_BOT_KIN_WORTH,
        }
    }

    fn perk(&self, perk: &WarbandPerk) -> i32 {
        let attack = (self.seat.tier + 1) * BG_BOT_STAT;
        match perk {
            WarbandPerk::AttackFirst => attack / 2,
            WarbandPerk::StartDamage { n } => n * BG_LANES as i32 * BG_BOT_STAT / 2,
            WarbandPerk::FallSummon { health, .. } => BG_BOT_BODY / 2 + health * BG_BOT_STAT / 2,
            WarbandPerk::FirstStrikes => 2 * keyword_worth(&Keyword::FirstStrike, self.seat.tier + 1),
            WarbandPerk::AttackAgain => attack,
            WarbandPerk::ResetTrap => BG_BOT_TRAP,
            WarbandPerk::SummonAgain => typical(self.seat.tier) / 2,
            WarbandPerk::DeathAgain { times } => *times as i32 * self.seat.tier * BG_BOT_WORDS_WORTH,
        }
    }

    /// What its Units do for `on` in a round.
    fn again(&self, on: BgTrigger) -> i32 {
        let says = |unit: &BgUnit, start: &str| {
            let lines = unit.text.lines().filter(|line| line.starts_with(start)).count();
            lines as i32 * unit.tier * BG_BOT_WORDS_WORTH
        };
        let of = |card| {
            let scene = Scene {
                this: Some(card),
                nested: BG_NESTED_MAX,
                ..Scene::default()
            };
            let shop: i32 = self
                .rules(card)
                .iter()
                .filter(|rule| rule.on == on)
                .map(|rule| self.effects(&rule.effects, scene))
                .sum();
            let fight = self.unit(card).map_or(0, |unit| match on {
                BgTrigger::Combat => says(unit, "Start of combat:"),
                BgTrigger::Death => says(unit, "Death:"),
                _ => 0,
            });
            // A Cry happens once, not each round.
            fight
                + if on == BgTrigger::Cry {
                    shop / BG_BOT_STAY
                } else {
                    shop
                }
        };
        self.units().map(of).sum()
    }

    // ---- Rules and effects ----

    /// What one more card bought and played sets off in what is there to hear it, `on` being what its kind is called.
    pub(super) fn stirred(&self, on: BgTrigger, played: &BgCardView) -> i32 {
        let hero = self.seat.hero.as_ref().and_then(|id| self.content.heroes.get(id));
        let augments: Vec<Vec<BgRule>> = self.augments().map(|(augment, n)| augment.rules_at(n)).collect();
        let held = hero
            .map(|hero| &hero.power.rules[..])
            .into_iter()
            .chain(augments.iter().map(Vec::as_slice))
            .map(|rules| (None, rules))
            .chain(self.units().map(|card| (Some(card), self.rules(card))));
        let heard = |(this, rules): (Option<&BgCardView>, &[BgRule])| -> i32 {
            rules
                .iter()
                .filter(|rule| {
                    rule.when.iter().all(|condition| match condition {
                        BgCondition::Event { filter } => self.fits(played, filter),
                        _ => true,
                    })
                })
                .map(|rule| {
                    let scene = Scene {
                        this,
                        ..Scene::default()
                    };
                    if rule.on == on || rule.on == BgTrigger::Bought {
                        return self.effects(&rule.effects, scene) / rule.every.unwrap_or(1).max(1);
                    }
                    let counted = |effect: &&BgEffect| {
                        matches!(
                            effect,
                            BgEffect::Buff {
                                per_card_played: true,
                                ..
                            }
                        )
                    };
                    let grows = rule.effects.iter().filter(counted);
                    grows
                        .map(|effect| self.effect(effect, scene) / BG_BOT_PLAYS)
                        .sum()
                })
                .sum()
        };
        percent(held.map(heard).sum(), self.care())
    }

    /// What rules set off by the game rather than by the player do over `rounds` rounds.
    fn over(&self, rules: &[BgRule], this: Option<&BgCardView>, rounds: i32) -> i32 {
        rules
            .iter()
            .map(|rule| {
                let often = BG_BOT_TRIGGERS
                    .iter()
                    .find(|(on, _)| *on == rule.on)
                    .map_or(0, |(_, often)| *often);
                if often == 0 {
                    return 0;
                }
                let scene = Scene {
                    this,
                    ..Scene::default()
                };
                let once = self.effects(&rule.effects, scene);
                let times = often * rounds / rule.every.unwrap_or(1).max(1);
                let times = rule.most.map_or(times, |most| times.min(10 * most));
                let times = match rule.once {
                    Some(BgOnce::Game) => times.min(10),
                    Some(BgOnce::Shop) => times.min(10 * rounds),
                    // A fight's buffs are gone after it, so they do not add up.
                    None if rule.on == BgTrigger::Combat => 10 * rounds / BG_BOT_STAY,
                    None => times,
                };
                rule.when
                    .iter()
                    .fold(once * times / 10, |worth, condition| match condition {
                        BgCondition::Rounds { rounds: due } => {
                            let last = self.view.round + rounds;
                            let due = due.iter().filter(|due| **due > self.view.round && **due <= last);
                            worth * due.count() as i32 / rounds
                        }
                        BgCondition::LossesInRow { n } => worth / (n + 1),
                        BgCondition::DiedLast
                        | BgCondition::AttackedLast
                        | BgCondition::UnitLeft
                        | BgCondition::Event { .. } => worth / 2,
                    })
            })
            .sum()
    }

    /// What giving `to` a way into the backrow is worth on top: with every lane taken and a slot open, room for one
    /// more Unit.
    fn freed(&self, keywords: &[Keyword], to: Option<&BgCardView>) -> i32 {
        let gives = keywords.iter().any(|keyword| grants_flexible(keyword.kind()));
        let wanted = self.empty_lanes() == 0 && self.unit_slot().is_some();
        let already = to.is_some_and(|to| to.flexible) || self.steps_back().is_some();
        i32::from(gives && wanted && !already) * BG_BOT_SLOT
    }

    pub(super) fn effects(&self, effects: &[BgEffect], scene: Scene<'_>) -> i32 {
        effects.iter().map(|effect| self.effect(effect, scene)).sum()
    }

    /// The Units an effect is expected to touch.
    fn touched(&self, to: &BgSelect, scene: Scene<'_>) -> i32 {
        let board = self.units().filter(|card| self.fits(card, &to.filter)).count() as i32;
        let all = match to.who {
            BgWho::Target | BgWho::This | BgWho::Event | BgWho::FirstFallen => 1,
            BgWho::Left | BgWho::Right => board.min(1),
            BgWho::Adjacent | BgWho::BesideFallen => board.min(2),
            BgWho::Board => board.max(i32::from(scene.this.is_none())),
            BgWho::Others => {
                let own = |card: &BgCardView| scene.this.is_some_and(|this| this.uid == card.uid);
                let itself = self.units().any(|card| own(card) && self.fits(card, &to.filter));
                board - i32::from(itself)
            }
            BgWho::Behind => self
                .units()
                .filter(|card| {
                    self.place(card)
                        .is_some_and(|(row, _)| std::ptr::eq(row, self.own.backrow.as_slice()))
                })
                .count() as i32,
            BgWho::Hand => 2,
            BgWho::Leftmost => board.clamp(i32::from(scene.this.is_none()), 1),
            BgWho::TargetRight => 1,
        };
        to.random.map_or(all, |n| all.min(n as i32))
    }

    /// The one Unit an effect names, when it is known which.
    fn named<'s>(&'s self, to: &BgSelect, scene: Scene<'s>) -> Option<&'s BgCardView> {
        match to.who {
            BgWho::Target => scene.target,
            BgWho::This => scene.this,
            BgWho::TargetRight => self.right_of(scene.target?),
            BgWho::Leftmost => self.units().find(|card| card.dormant == 0),
            BgWho::Event
            | BgWho::Left
            | BgWho::Right
            | BgWho::Adjacent
            | BgWho::Board
            | BgWho::Others
            | BgWho::Behind
            | BgWho::Hand
            | BgWho::FirstFallen
            | BgWho::BesideFallen => None,
        }
    }

    fn effect(&self, effect: &BgEffect, scene: Scene<'_>) -> i32 {
        let tier = self.seat.tier;
        let face = |to: &BgSelect| self.named(to, scene).and_then(|card| self.unit(card));
        match effect {
            BgEffect::Buff {
                to,
                attack,
                health,
                keywords,
                per_card_played,
            } => {
                let times = if *per_card_played { BG_BOT_PLAYS } else { 1 };
                let gained: i32 = match self.named(to, scene) {
                    Some(card) => {
                        let held = self.keywords(card);
                        let new = keywords.iter().filter(|new| !has_keyword(&held, new.kind()));
                        let more = |keyword: &Keyword| {
                            self.keyword(keyword, card.attack + attack) - self.keyword(keyword, card.attack)
                        };
                        new.map(|new| self.keyword(new, card.attack + attack))
                            .sum::<i32>()
                            + held.iter().map(more).sum::<i32>()
                    }
                    None => keywords.iter().map(|new| self.keyword(new, tier + 1)).sum(),
                };
                self.touched(to, scene) * (times * (attack + health) * BG_BOT_STAT + gained)
                    + self.freed(keywords, self.named(to, scene))
                    + self.enlisted(keywords, self.named(to, scene))
            }
            BgEffect::RandomKeyword { to } => {
                let card = self.named(to, scene);
                let held = card.map(|card| self.keywords(card)).unwrap_or_default();
                let lacking = candidates_beside(skirmish_pool_keywords(), &held);
                let attack = card.map_or(tier + 1, |card| card.attack);
                let all: i32 = lacking.iter().map(|new| self.keyword(new, attack)).sum();
                self.touched(to, scene) * all / (lacking.len() as i32).max(1)
            }
            BgEffect::Remember { to, n, .. } | BgEffect::Flips { to, n } => {
                self.touched(to, scene) * n * BG_BOT_STAT
            }
            BgEffect::Standing {
                tribe,
                attack,
                health,
            } => (attack + health) * BG_BOT_STAT * (self.fielded(*tribe) + 1),
            BgEffect::StandingAs { to, attack, health } => {
                let tribes = self.named(to, scene).map_or(&[][..], |card| &card.tribes);
                self.for_tribes(tribes, attack + health)
            }
            BgEffect::GrowStarship { attack, health } => self.ship_grown(attack + health),
            BgEffect::EatInShop { n } => self.meals(scene, *n),
            BgEffect::NextCombat { effects } => self.effects(effects, scene) / BG_BOT_STAY,
            BgEffect::Gold { n } | BgEffect::GoldNext { n } => n * BG_BOT_GOLD,
            BgEffect::FreeRefreshes { n } => n * BG_BOT_GOLD / 2,
            BgEffect::BackrowLess { n } => (*n).min(BG_UNIT_PRICE) * BG_BOT_GOLD / 3,
            BgEffect::Armor { min, max } => (min + max) * BG_BOT_HEALTH / 2,
            BgEffect::LoseHealth { n } => -n * BG_BOT_HEALTH,
            BgEffect::HalveHealth => -self.seat.health / 2 * BG_BOT_HEALTH,
            BgEffect::TierUp { n } => n * typical(tier),
            BgEffect::Find {
                pick,
                times,
                like_target,
            } => times * (self.pick_worth(pick) + i32::from(*like_target) * BG_BOT_KIN_WORTH),
            BgEffect::Add { card, n } => {
                let stats = |unit: &BgUnit| (unit.attack + unit.health) * BG_BOT_STAT;
                n * (BG_BOT_GOLD + self.content.units.get(card).map_or(0, stats) / 2)
            }
            BgEffect::AddRandom { pick, n, radiant } => {
                n * self.pick_worth(pick) * if *radiant { 5 } else { 2 } / 3
            }
            BgEffect::AddCopy { to } => match self.named(to, scene) {
                Some(card) => {
                    let copy = BgCardView {
                        uid: 0,
                        ..card.clone()
                    };
                    let stats = face(to).map_or(0, |unit| unit.attack + unit.health);
                    stats * BG_BOT_STAT / 2 + self.matched(&copy)
                }
                None => typical(tier.min(BG_BOT_STAY)),
            },
            BgEffect::AddFoeUnit { .. } => typical(tier),
            BgEffect::SummonCopy { to } => {
                // `this` still has its own lane to take.
                let copied = self.named(to, scene);
                let slots = copied
                    .filter(|card| card.flexible)
                    .map_or(0, |_| self.empty_slots().count());
                let room = self.empty_lanes() + slots > usize::from(scene.this.is_some());
                let stats = copied.map_or(0, |card| card.attack + card.health);
                if room {
                    stats * BG_BOT_STAT + BG_BOT_BODY
                } else {
                    0
                }
            }
            BgEffect::MakeRadiant { to } => match face(to) {
                Some(unit) => (unit.attack + unit.health) * BG_BOT_STAT + 2 * words(unit, false),
                None => typical(tier) / 2,
            },
            BgEffect::Transform { to, up } => match face(to) {
                Some(unit) => {
                    typical(unit.tier + up) - (unit.attack + unit.health) * BG_BOT_STAT - words(unit, false)
                }
                None => BG_BOT_CARD.1 * up,
            },
            // The stats stay on the board; what else the Unit did is lost, and its lane is free.
            BgEffect::Fuse { to } => {
                let lane = if self.empty_lanes() == 0 {
                    BG_BOT_BODY
                } else {
                    -BG_BOT_BODY
                };
                lane - face(to).map_or(0, |unit| words(unit, false) + unit.tier * BG_BOT_TIER_WORTH)
            }
            // Two of it come back, later and without what it gained, and until then its lane is free.
            BgEffect::Eat { to } => match self.named(to, scene) {
                Some(card) => {
                    let (attack, health) = self.unit(card).map_or((0, 0), |unit| unit.stats(card.radiant));
                    let gained = card.attack + card.health - attack - health;
                    let lane = if self.empty_lanes() == 0 {
                        BG_BOT_BODY
                    } else {
                        -BG_BOT_BODY
                    };
                    lane - gained * BG_BOT_STAT
                }
                None => 0,
            },
            BgEffect::TriggerCry { to, times } => {
                if scene.nested >= BG_NESTED_MAX {
                    return 0;
                }
                let cry = |card| self.cry(card, scene.nested + 1);
                times
                    * self
                        .named(to, scene)
                        .map_or(self.touched(to, scene) * BG_BOT_BODY, cry)
            }
            BgEffect::CastRandom { n } => n * typical(1),
            BgEffect::ArmTrap => {
                if self.is_close() {
                    BG_BOT_TRAP
                } else {
                    BG_BOT_TRAP / 3
                }
            }
            BgEffect::Letter { word, effects } => self.effects(effects, scene) / word.len().max(1) as i32 / 2,
            BgEffect::Later { effects, .. } => self.effects(effects, scene) * 2 / 3,
            BgEffect::CloseShop { rounds } => -rounds * (BG_UNIT_PRICE * 2) * BG_BOT_GOLD,
            // One each time it dies; a second on the same Unit brings nothing more.
            BgEffect::Will { to, .. } => {
                let has = self.named(to, scene).is_some_and(|card| card.will.is_some());
                i32::from(!has) * self.touched(to, scene) * BG_BOT_GOLD
            }
            // Worth most for a Unit it wants and cannot pay for now.
            BgEffect::Keep { less } => {
                let waits = scene.target.filter(|card| card.gold > self.own.gold);
                let missed = waits.map_or(0, |card| (self.unit_gain(card) - card.gold * BG_BOT_GOLD).max(0));
                less * BG_BOT_GOLD + missed / 2
            }
            // A Spell in one fight, as a Trap is: more than its price only where the fight could go either way.
            BgEffect::Opening { card, .. } => {
                let price = self.content.spells.values().find(|spell| spell.def == *card);
                let worth = price.map_or(0, |spell| spell.price * BG_BOT_GOLD) + BG_BOT_TRAP;
                if let Some(spell) = price.filter(|spell| spell.trick > 0) {
                    return BG_BOT_STAY * self.trick_once(spell.trick, worth);
                }
                BG_BOT_STAY * if self.is_close() { worth } else { worth / 3 }
            }
            BgEffect::Vanilla { to } => match self.named(to, scene) {
                Some(card) => {
                    let bare = BgCardView {
                        vanilla: true,
                        ..card.clone()
                    };
                    self.said(&bare) - self.said(card)
                }
                None => -BG_BOT_BODY,
            },
            BgEffect::Trade { to } => {
                let Some((card, tier)) = self
                    .named(to, scene)
                    .and_then(|card| Some((card, self.unit(card)?.tier)))
                else {
                    return BG_BOT_LOOK / 2;
                };
                let shown = self
                    .traded_for(tier)
                    .map(|other| (self.played(other) + self.matched(other), ()));
                let gain = best(shown).map_or(0, |(worth, ())| worth);
                gain - self.kept(card) - self.matched(card)
            }
            BgEffect::CastOne { cards } => {
                let rules = cards
                    .iter()
                    .filter_map(|id| self.content.spells.get(id))
                    .map(|spell| &spell.rules);
                let cast =
                    rules.map(|rules| (self.aimed(rules, BgTrigger::Cast, Scene::default(), None).0, ()));
                best(cast).map_or(0, |(worth, ())| worth)
            }
        }
    }

    /// A Unit of `tier` for nothing: what gold would buy at the tavern's own tier, and more the higher it is.
    fn drawn(&self, tier: i32) -> i32 {
        let above = tier.min(BG_TIER_MAX) - self.seat.tier;
        BG_UNIT_PRICE * BG_BOT_GOLD + BG_BOT_CARD.0 + BG_BOT_CARD.1 * above
    }

    /// A pick of one of several is an option over them, so never worth less than nothing (R10483000).
    fn pick_worth(&self, pick: &BgPick) -> i32 {
        let tier = match pick.tiers {
            BgTiers::Tavern => self.seat.tier,
            BgTiers::Above(up) => self.seat.tier + up,
            BgTiers::Exactly(tier) => tier,
        };
        let perfect = if pick.perfect { BG_BOT_PAIR_WORTH / 2 } else { 0 };
        match pick.kind {
            BgKind::Unit => self.drawn(tier) + perfect,
            BgKind::Spell | BgKind::Backrow => self.drawn(tier) / 2,
        }
        .max(0)
    }

    /// What `card` gives its neighbor on `side`: the shop's closing gifts, a Taunt's most as it is hit first.
    pub(super) fn gift(&self, card: &BgCardView, neighbor: &BgCardView, side: BgWho) -> i32 {
        let reaches =
            |to: &BgSelect| (to.who == side || to.who == BgWho::Adjacent) && self.fits(neighbor, &to.filter);
        let taunt = i32::from(self.shows(neighbor, KeywordKind::Taunt)) * 2 * BG_BOT_STAT;
        self.rules(card)
            .iter()
            .filter(|rule| BG_BOT_TRIGGERS.iter().any(|(on, _)| *on == rule.on))
            .flat_map(|rule| &rule.effects)
            .map(|effect| match effect {
                BgEffect::Buff {
                    to, attack, health, ..
                } if reaches(to) => (attack + health) * BG_BOT_STAT * 2 + taunt + self.kept(neighbor) / 10,
                BgEffect::TriggerCry { to, times } if reaches(to) => 2 * times * self.cry(neighbor, 1),
                _ => 0,
            })
            .sum()
    }
}

/// What a Unit's text says it does in a fight, which no shop rule holds.
fn words(unit: &BgUnit, radiant: bool) -> i32 {
    let text = if radiant { &unit.radiant_text } else { &unit.text };
    let fights = |line: &&str| {
        line.starts_with("Death:")
            || (line.starts_with("Your ") && line.contains(" have "))
            || (unit.rules.is_empty()
                && line.ends_with('.')
                && !line.starts_with("Sits out")
                && !line.starts_with("Costs"))
    };
    text.lines().filter(fights).count() as i32 * unit.tier * BG_BOT_WORDS_WORTH
}

/// What a Starship Piece does once more in its Starship: that has what the piece came with and nothing it gained
/// (R9253000), and each keyword is the whole ship's.
fn launched(unit: &BgUnit, radiant: bool) -> i32 {
    let keywords = if radiant {
        &unit.radiant_keywords
    } else {
        &unit.keywords
    };
    if !has_keyword(keywords, KeywordKind::StarshipPiece) {
        return 0;
    }
    let (attack, health) = unit.stats(radiant);
    let kept: i32 = keywords
        .iter()
        .map(|keyword| keyword_worth(keyword, attack))
        .sum();
    let (stats, words) = BG_BOT_PIECE;
    percent((attack + health) * BG_BOT_STAT, stats) + percent(kept, words)
}

/// Whether arming a Trap is part of it, the one effect that is refused.
fn arms(effects: &[BgEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        BgEffect::ArmTrap => true,
        BgEffect::NextCombat { effects }
        | BgEffect::Letter { effects, .. }
        | BgEffect::Later { effects, .. } => arms(effects),
        _ => false,
    })
}
