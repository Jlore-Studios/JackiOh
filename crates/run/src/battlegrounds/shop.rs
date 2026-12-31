//! BG3 to BG6: the pool, the shop and what a seat does in it.

use jackioh_engine::wire::{KeywordKind, has_keyword};

use super::content::{
    BgBackrowKind, BgContent, BgFilter, BgKind, BgPassive, BgPick, BgTiers, BgTrigger, copies_to_fuse,
};
use super::grow::held_at;
use super::puzzle::Fixed;
use super::rules::{
    Place, Source, Stream, Table, aim_of, backrow_full, backrow_radiant, card_mut, card_of, fielded_of,
    gain_keyword, is_flexible, keywords_of, place_of, standing, targets_of, traded_for, tribes_of,
};
use super::{BgCard, BgFind, BgFindTo, BgSeat, BgSeen, BgShop, BgState, BgWorn};
use crate::config::{
    BG_BACKROW_SLOTS, BG_BACKROW_UNITS, BG_FIND_OPTIONS, BG_HAND_MAX, BG_POOL_COPIES, BG_RADIANT_FACTOR,
    BG_REFRESH_PRICE, BG_SELL_PRICE, BG_SHOP_UNITS, BG_TIER_COST, BG_TIER_MAX,
};

/// What everything `own` has changes: `lasting`, then its backrow's from the left.
pub(super) fn passives(content: &BgContent, own: &BgSeat) -> Vec<BgPassive> {
    let hero = own.hero.as_ref().and_then(|hero| content.heroes.get(hero));
    let mut held: Vec<BgPassive> = hero.map_or(Vec::new(), |hero| hero.power.passives.clone());
    let augments = (0..own.augments.len()).filter_map(|index| held_at(content, own, index));
    held.extend(augments.flat_map(|(augment, n)| augment.passives_at(n)));
    for card in own.backrow.iter().flatten() {
        if let Some(entry) = content.backrow.get(&card.id) {
            held.extend(
                entry
                    .passives_of(backrow_radiant(content, own, card))
                    .iter()
                    .cloned(),
            );
        }
    }
    held
}

/// What `own`'s hero power and augments change, the hero's first, before their numbers have grown (`passives`).
pub(super) fn held_passives<'c>(
    content: &'c BgContent,
    own: &'c BgSeat,
) -> impl Iterator<Item = &'c BgPassive> {
    let hero = own.hero.as_ref().and_then(|hero| content.heroes.get(hero));
    let augments = own
        .augments
        .iter()
        .filter_map(|held| content.augments.get(&held.id));
    hero.into_iter()
        .flat_map(|hero| &hero.power.passives)
        .chain(augments.flat_map(|augment| &augment.passives))
}

/// A Unit's Attack and Health in the shop: its face, what it gained and what its tribes have.
pub(super) fn stats_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> (i32, i32) {
    let Some(unit) = content.units.get(&card.id) else {
        return (0, 0);
    };
    let (gained_attack, gained_health) = gained_of(content, own, card);
    let (attack, health) = unit.stats(card.radiant);
    (attack + gained_attack, health + gained_health)
}

/// What a Unit has over its face.
pub(super) fn gained_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> (i32, i32) {
    let tribes = tribes_of(content, own, card);
    let unit = content.units.get(&card.id).filter(|_| !card.vanilla);
    let fed = unit.and_then(|unit| unit.per_spell);
    let fed = fed.map_or((0, 0), |each| {
        let times = own.spells_cast * if card.radiant { BG_RADIANT_FACTOR } else { 1 };
        (times * each.attack, times * each.health)
    });
    own.standing
        .iter()
        .filter(|standing| standing.is_for(&tribes))
        .fold(
            (card.attack + fed.0, card.health + fed.1),
            |(attack, health), standing| (attack + standing.attack, health + standing.health),
        )
}

/// How a shop is dealt under some passives.
pub(super) struct Dealt {
    pub(super) units: i32,
    /// What each Unit has more.
    pub(super) attack: i32,
    pub(super) health: i32,
    /// `BgPassive::SharedTribe`.
    pub(super) shared: Option<i32>,
    /// `BgPassive::TierAbove`.
    pub(super) above: bool,
}

pub(super) fn dealt_at(held: &[BgPassive], tier: i32) -> Dealt {
    let mut dealt = Dealt {
        units: BG_SHOP_UNITS[tier as usize - 1],
        attack: 0,
        health: 0,
        shared: None,
        above: false,
    };
    for passive in held {
        match passive {
            BgPassive::ShopUnits { n } => dealt.units += n,
            BgPassive::ShopBuff { attack, health } => {
                dealt.attack += attack;
                dealt.health += health;
            }
            BgPassive::SharedTribe { less } => dealt.shared = Some(*less),
            BgPassive::TierAbove => dealt.above = true,
            _ => {}
        }
    }
    dealt.units = dealt.units.max(1);
    dealt
}

/// What `own` pays for a card of its shop.
pub(super) fn price_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> i32 {
    let held = passives(content, own);
    if let Some(unit) = content.units.get(&card.id) {
        let free = held.iter().any(
            |passive| matches!(passive, BgPassive::FreeUnit { nth } if own.counts.units_bought + 1 == *nth),
        );
        let less = unit.discount.filter(|_| !card.vanilla).map_or(0, |discount| {
            discount.less * fielded_of(content, own, discount.tribe) as i32
        });
        return if free {
            0
        } else {
            (unit.price() - less - card.less).max(0)
        };
    }
    if let Some(entry) = content.backrow.get(&card.id) {
        let free = entry.kind == BgBackrowKind::Trap
            && own.counts.traps_bought == 0
            && held.contains(&BgPassive::FreeTrap);
        return if free {
            0
        } else {
            (entry.price - own.backrow_less).max(0)
        };
    }
    content.spells.get(&card.id).map_or(0, |spell| spell.price)
}

pub(super) fn refresh_price(content: &BgContent, own: &BgSeat) -> i32 {
    if own.counts.free_refreshes > 0 {
        return 0;
    }
    let less: i32 = passives(content, own)
        .iter()
        .map(|passive| match passive {
            BgPassive::WinningStreak {
                from,
                refresh_less,
                refreshes,
            } if own.streak >= *from && own.counts.refreshes < *refreshes => *refresh_less,
            _ => 0,
        })
        .sum();
    (BG_REFRESH_PRICE - less).max(0)
}

/// The next tier's price, `None` at the top tier.
pub(super) fn tier_up_price(content: &BgContent, own: &BgSeat) -> Option<i32> {
    let cost = BG_TIER_COST.get(own.tier as usize - 1)?;
    let less: i32 = passives(content, own)
        .iter()
        .map(|passive| match passive {
            BgPassive::TierUpLess { n } => *n,
            _ => 0,
        })
        .sum();
    Some((cost - own.tier_up_less - less).max(0))
}

/// Whether `card` is a Field Spell, the one backrow kind that sells (R9941000).
fn field_spell(content: &BgContent, card: &BgCard) -> bool {
    matches!(
        content.backrow.get(&card.id).map(|entry| entry.kind),
        Some(BgBackrowKind::FieldSpell)
    )
}

/// Whether the tavern takes `card`: a Unit or a Field Spell (R9941000). What `sell` asks, and what the view tells
/// the screen.
pub(super) fn sells(content: &BgContent, card: &BgCard) -> bool {
    content.units.contains_key(&card.id) || field_spell(content, card)
}

/// What selling a Unit or a Field Spell pays (R9941000): a Unit pays its tier plus `extra` on the first sale
/// while Severance Package holds, else 1; a Field Spell pays a flat 1, outside that machinery.
pub(super) fn sale_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> i32 {
    if !content.units.contains_key(&card.id) && field_spell(content, card) {
        return BG_SELL_PRICE;
    }
    let tier = content.units.get(&card.id).map_or(0, |unit| unit.tier);
    passives(content, own)
        .iter()
        .find_map(|passive| match passive {
            BgPassive::SaleByTier { extra } if own.counts.units_sold == 0 => Some(tier + extra),
            _ => None,
        })
        .unwrap_or(BG_SELL_PRICE)
}

/// The copies `own` holds that a set is made of, the board's first.
fn fusible<'s>(content: &'s BgContent, own: &'s BgSeat) -> Vec<&'s BgCard> {
    standing(content, own)
        .chain(&own.hand)
        .filter(|card| !card.radiant && content.units.contains_key(&card.id))
        .collect()
}

/// R9260000: whether `card`, bought, would be the last copy of a set.
pub(super) fn completes_set(content: &BgContent, own: &BgSeat, card: &BgCard) -> bool {
    let held = fusible(content, own)
        .iter()
        .filter(|held| held.id == card.id)
        .count();
    let tier = content.units.get(&card.id).map_or(0, |unit| unit.tier);
    !card.radiant
        && content.units.contains_key(&card.id)
        && held + 1 >= copies_to_fuse(&passives(content, own), tier)
}

/// The backrow slots open at `tier`.
pub(super) fn slots_at(tier: i32) -> usize {
    BG_BACKROW_SLOTS[tier as usize - 1]
}

/// Whether `own` may put this backrow card on `slot` (0-based), or why not.
pub(super) fn slot_refusal(content: &BgContent, own: &BgSeat, card: &BgCard, slot: usize) -> Option<String> {
    if slot >= slots_at(own.tier) {
        return Some(CLOSED_SLOT.into());
    }
    let on_it = own.backrow[slot].as_ref();
    if on_it.is_some_and(|held| content.units.contains_key(&held.id)) {
        return Some("A Unit stands there: move it first.".into());
    }
    let entry = content.backrow.get(&card.id)?;
    let twin = own.backrow.iter().enumerate().any(|(at, held)| {
        at != slot
            && held
                .as_ref()
                .is_some_and(|held| held.id == card.id && !held.hidden)
    });
    (entry.kind != BgBackrowKind::FieldSpell && twin)
        .then(|| format!("{} is already set: one of each Trap at a time.", entry.name))
}

/// Whether the card's own text says Equip.
pub(super) fn is_equip(content: &BgContent, card: &BgCard) -> bool {
    let unit = content.units.get(&card.id).filter(|_| !card.vanilla);
    unit.is_some_and(|unit| has_keyword(&unit.keywords, KeywordKind::Equip))
}

/// R9252000: the Units a card in hand may join, `None` when it has no Equip.
pub(super) fn hosts_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> Option<Vec<u32>> {
    is_equip(content, card).then(|| {
        standing(content, own)
            .filter(|host| join_refusal(content, card, host).is_none())
            .map(|host| host.uid)
            .collect()
    })
}

/// Why `card` cannot be played onto `host`'s lane.
fn join_refusal(content: &BgContent, card: &BgCard, host: &BgCard) -> Option<&'static str> {
    if !is_equip(content, card) {
        Some("That lane is taken.")
    } else if host.dormant > 0 {
        Some("That Unit is Dormant: equip it once it wakes.")
    } else {
        None
    }
}

const NO_CARD: &str = "That card is not there anymore.";
const NO_LANE: &str = "There is no such lane.";
const CLOSED_SLOT: &str = "That backrow slot opens at a higher tavern tier.";

/// R9948000: why the Unit `card` cannot stand on `to`, whatever is there now but for how many Units stand behind.
pub(super) fn stand_refusal(
    content: &BgContent,
    own: &BgSeat,
    card: &BgCard,
    to: Place,
) -> Option<&'static str> {
    if !to.behind {
        None
    } else if to.at >= slots_at(own.tier) {
        Some(CLOSED_SLOT)
    } else if is_flexible(content, card) {
        None
    } else {
        Some("Only a Unit with Flexible or Flying can stand in the backrow.")
    }
}

/// R9948000: why no other Unit may come to stand behind.
pub(super) fn crowd_refusal(content: &BgContent, own: &BgSeat, to: Place) -> Option<String> {
    let n = BG_BACKROW_UNITS;
    (to.behind && backrow_full(content, own)).then(|| format!("Only {n} Units fit in your backrow."))
}

/// The lane or the slot a backrow card is played or moved to: it is always one of the backrow's.
fn slot_of(lane: i32) -> Option<Place> {
    let behind = |place: Place| Place {
        behind: true,
        ..place
    };
    Place::numbered(lane).filter(|place| !place.behind).map(behind)
}

/// What a player is told of the kind of Unit an aimed card wants, when it is not any.
pub(super) struct Wanted {
    pub(super) pick: String,
    pub(super) none: String,
}

/// R10354000: read off the rule's own filter.
pub(super) fn wanted_of(filter: &BgFilter) -> Option<Wanted> {
    let (pick, none) = match *filter {
        BgFilter { cry: true, .. } => (
            "Pick one of your Units with a Cry.".into(),
            "You have no Unit with a Cry.".into(),
        ),
        BgFilter { text: true, .. } => (
            "Pick one of your Units that has text.".into(),
            "You have no Unit that has text.".into(),
        ),
        BgFilter { tribal: true, .. } => (
            "Pick one of your Units that has a tribe.".into(),
            "You have no Unit that has a tribe.".into(),
        ),
        BgFilter { in_shop: true, .. } => (
            "Pick one of your Units of the tier of a Unit in the shop, or higher.".into(),
            "You have no Unit of the tier of a Unit in the shop, or higher.".into(),
        ),
        BgFilter {
            tribe: Some(tribe),
            right: Some(right),
            ..
        } => (
            format!("Pick one of your {tribe:?} Units with a {right:?} Unit to its right."),
            format!("You have no {tribe:?} Unit with a {right:?} Unit to its right."),
        ),
        BgFilter {
            tribe: Some(tribe), ..
        } => (
            format!("Pick one of your {tribe:?} Units."),
            format!("You have no {tribe:?} Unit."),
        ),
        BgFilter {
            tier_max: Some(tier),
            plain: true,
            ..
        } => (
            format!("Pick one of your Units of Tier {tier} or lower that isn't Radiant."),
            format!("You have no Unit of Tier {tier} or lower that isn't Radiant."),
        ),
        BgFilter {
            tier_max: Some(tier), ..
        } => (
            format!("Pick one of your Units of Tier {tier} or lower."),
            format!("You have no Unit of Tier {tier} or lower."),
        ),
        _ => return None,
    };
    Some(Wanted { pick, none })
}

pub(super) fn poor(price: i32) -> String {
    format!("Not enough gold: this costs {price}.")
}

impl Table<'_> {
    /// `card` with a uid of its own in `seat`, which it never leaves.
    pub(super) fn numbered(&mut self, seat: usize, mut card: BgCard) -> BgCard {
        let own = self.seat_mut(seat);
        own.next_uid += 1;
        card.uid = own.next_uid;
        card
    }

    /// Up to `n` copies out of the pool.
    pub(super) fn take_copies(&mut self, id: &str, n: i32) -> i32 {
        let Some(left) = self.state.pool.get_mut(id) else {
            return 0;
        };
        let taken = n.min(*left);
        *left -= taken;
        taken
    }

    /// A new card of entry `id` for `seat`, a Unit's copy out of the pool while it has one.
    pub(super) fn take(&mut self, seat: usize, id: &str) -> BgCard {
        let copies = self.take_copies(id, 1);
        self.numbered(
            seat,
            BgCard {
                id: id.to_string(),
                copies,
                ..BgCard::default()
            },
        )
    }

    /// `take` for the shop, which counts it as offered.
    pub(super) fn offer(&mut self, seat: usize, id: &str) -> BgCard {
        self.seen(seat, id, |seen| seen.offers += 1);
        self.take(seat, id)
    }

    /// Nothing for a bot, which the statistics leave out (R9259001).
    pub(super) fn seen(&mut self, seat: usize, id: &str, count: impl FnOnce(&mut BgSeen)) {
        let own = self.seat_mut(seat);
        if own.bot.is_none() {
            count(own.seen.entry(id.to_string()).or_default());
        }
    }

    /// A card leaving the game gives its copies back.
    pub(super) fn give_back(&mut self, card: &BgCard) {
        let worn = card.worn.iter().map(|worn| (&worn.id, worn.copies));
        for (id, copies) in std::iter::once((&card.id, card.copies)).chain(worn) {
            if let Some(left) = self.state.pool.get_mut(id) {
                *left += copies;
            }
        }
    }

    /// To the hand; with no room there it is lost.
    pub(super) fn deal(&mut self, seat: usize, card: BgCard) {
        if self.seat(seat).hand.len() < BG_HAND_MAX {
            self.seat_mut(seat).hand.push(card);
        } else {
            self.give_back(&card);
        }
    }

    /// Fills the shop for a new round or a refresh; a frozen one keeps what it holds.
    pub(super) fn stock(&mut self, seat: usize) {
        let kept = std::mem::take(&mut self.seat_mut(seat).shop);
        let mut shop = if kept.frozen {
            kept
        } else {
            // R9254004: what a player keeps stays through every refresh.
            let (units, gone) = kept.units.into_iter().partition(|card| card.kept.is_some());
            let gone: Vec<BgCard> = gone;
            for card in &gone {
                self.give_back(card);
            }
            // What a find took out of it has no shop to go back to.
            for find in &mut self.seat_mut(seat).finds {
                if find.to == BgFindTo::Shop {
                    find.to = BgFindTo::Hand;
                }
            }
            BgShop {
                units,
                ..BgShop::default()
            }
        };
        shop.frozen = false;
        if self.seat(seat).is_closed(self.state.round) {
            for card in &shop.units {
                self.give_back(card);
            }
            return;
        }
        if let Some(offer) = self.fixed.as_mut().and_then(Fixed::refreshed) {
            // Beside what the player keeps.
            self.seat_mut(seat).shop = shop;
            self.show_offer(seat, &offer);
            return;
        }
        let Dealt {
            units: size,
            attack,
            health,
            shared,
            above,
        } = dealt_at(&passives(self.content, self.seat(seat)), self.seat(seat).tier);
        // A kept Unit that a find holds comes back to its place.
        let finds = self.seat(seat).finds.iter().flat_map(|find| &find.options);
        let away = finds.filter(|card| card.kept.is_some()).count();
        let size = (size as usize).saturating_sub(away);
        while shop.units.len() < size {
            let tiers = if above && shop.units.len() + 1 == size {
                BgTiers::Above(1)
            } else {
                BgTiers::Tavern
            };
            let tribe = if shared.is_some() && shop.units.is_empty() {
                self.leftmost_tribe(seat)
            } else {
                None
            };
            let mut pick = BgPick {
                kind: BgKind::Unit,
                tiers,
                filter: BgFilter {
                    tribe,
                    ..BgFilter::default()
                },
                perfect: false,
            };
            let mut id = self.draw(seat, &pick, &[]);
            if id.is_none() && tribe.is_some() {
                pick.filter = BgFilter::default();
                id = self.draw(seat, &pick, &[]);
            }
            let Some(id) = id else {
                break;
            };
            let mut unit = self.offer(seat, &id);
            unit.attack = attack;
            unit.health = health;
            if pick.filter.tribe.is_some() {
                unit.less = shared.unwrap_or(0);
            }
            shop.units.push(unit);
        }
        for (kind, place) in [
            (BgKind::Spell, &mut shop.spell),
            (BgKind::Backrow, &mut shop.backrow),
        ] {
            if place.is_none() {
                let pick = BgPick {
                    kind,
                    tiers: BgTiers::Tavern,
                    filter: BgFilter::default(),
                    perfect: false,
                };
                *place = self.draw(seat, &pick, &[]).map(|id| self.offer(seat, &id));
            }
        }
        self.seat_mut(seat).shop = shop;
    }

    /// One tribe of the leftmost Unit fielded, at random when it has more.
    fn leftmost_tribe(&mut self, seat: usize) -> Option<super::BgTribe> {
        let own = self.seat(seat);
        let tribes = tribes_of(self.content, own, standing(self.content, own).next()?);
        self.rng(Stream::Seat(seat)).pick(&tribes).copied()
    }

    /// BG4: every set of copies `seat` has across hand and board fuses into a Radiant one, in hand. A set whose
    /// Radiant copy the hand has no room for waits.
    pub(super) fn fuse_sets(&mut self, seat: usize) {
        loop {
            let own = self.seat(seat);
            let plain = fusible(self.content, own);
            let held = passives(self.content, own);
            let set = plain.iter().find_map(|card| {
                let tier = self.content.units.get(&card.id).map_or(0, |unit| unit.tier);
                let need = copies_to_fuse(&held, tier);
                let same: Vec<BgCard> = plain
                    .iter()
                    .filter(|other| other.id == card.id)
                    .take(need)
                    .map(|other| (*other).clone())
                    .collect();
                let in_hand = same
                    .iter()
                    .filter(|other| own.hand.iter().any(|card| card.uid == other.uid))
                    .count();
                (same.len() == need && own.hand.len() - in_hand < BG_HAND_MAX).then_some(same)
            });
            let Some(set) = set else {
                return;
            };
            let find_tier = Some((own.tier + 1).min(BG_TIER_MAX));
            let mut fused = BgCard {
                id: set[0].id.clone(),
                radiant: true,
                find_tier,
                ..BgCard::default()
            };
            for card in &set {
                fused.copies += card.copies;
                fused.attack += card.attack;
                fused.health += card.health;
                fused.eaten = fused.eaten.or_else(|| card.eaten.clone());
                fused.will = fused.will.or_else(|| card.will.clone());
                for keyword in &card.keywords {
                    gain_keyword(&mut fused.keywords, keyword);
                }
                for (key, n) in &card.memory {
                    *fused.memory.entry(key.clone()).or_default() += n;
                }
                fused.worn.extend(card.worn.iter().cloned());
                self.remove(seat, card.uid);
            }
            let fused = self.numbered(seat, fused);
            self.seat_mut(seat).hand.push(fused);
        }
    }

    /// Takes a card out of the hand or off the board, its copies still its own.
    pub(super) fn remove(&mut self, seat: usize, uid: u32) -> Option<BgCard> {
        let own = self.seat_mut(seat);
        if let Some(at) = own.hand.iter().position(|card| card.uid == uid) {
            return Some(own.hand.remove(at));
        }
        own.board
            .iter_mut()
            .chain(own.backrow.iter_mut())
            .find(|card| card.as_ref().is_some_and(|card| card.uid == uid))
            .and_then(Option::take)
    }

    pub(super) fn transform(&mut self, seat: usize, uid: u32, up: i32) {
        let Some(old) = card_of(self.seat(seat), uid).cloned() else {
            return;
        };
        let Some(tier) = self.content.units.get(&old.id).map(|unit| unit.tier) else {
            return;
        };
        let pick = BgPick {
            kind: BgKind::Unit,
            tiers: BgTiers::Exactly((tier + up).min(BG_TIER_MAX)),
            filter: BgFilter::default(),
            perfect: false,
        };
        let Some(id) = self.draw(seat, &pick, std::slice::from_ref(&old.id)) else {
            return;
        };
        // What it wears stays on it, as its gains do.
        self.give_back(&BgCard {
            worn: Vec::new(),
            ..old.clone()
        });
        let copies = if old.created {
            0
        } else {
            self.take_copies(&id, old.copies.max(1))
        };
        if let Some(card) = card_mut(self.seat_mut(seat), uid) {
            card.id = id;
            card.copies = copies;
            card.counts.clear();
            card.memory.clear();
            card.eaten = None;
            card.vanilla = false;
        }
    }

    /// `uid` into `into`: its whole stats and keywords, and it is gone.
    pub(super) fn fuse_into(&mut self, seat: usize, uid: u32, into: u32) {
        let own = self.seat(seat);
        let Some(eaten) = card_of(own, uid).filter(|_| uid != into).cloned() else {
            return;
        };
        let (attack, health) = stats_of(self.content, own, &eaten);
        let keywords = keywords_of(self.content, &eaten);
        self.remove(seat, uid);
        self.give_back(&eaten);
        self.change(seat, into, attack, health, &keywords);
        self.leave_will(seat, into, eaten.will);
    }

    /// The will of a card that joined `uid`, which keeps its own if it has one.
    fn leave_will(&mut self, seat: usize, uid: u32, will: Option<String>) {
        if let Some(heir) = card_mut(self.seat_mut(seat), uid) {
            heir.will = heir.will.take().or(will);
        }
    }

    pub(super) fn arm_trap(&mut self, seat: usize) -> Result<(), String> {
        let own = self.seat(seat);
        let slot = own
            .backrow
            .iter()
            .take(slots_at(own.tier))
            .position(Option::is_none)
            .ok_or("Your backrow has no empty slot.")?;
        let traps: Vec<&String> = self
            .content
            .backrow
            .values()
            .filter(|entry| entry.kind == BgBackrowKind::Trap && entry.tier <= own.tier)
            .filter(|entry| own.backrow.iter().flatten().all(|held| held.id != entry.id))
            .map(|entry| &entry.id)
            .collect();
        let id = (*self
            .rng(Stream::Seat(seat))
            .pick(&traps)
            .ok_or("No Trap is left to arm.")?)
        .clone();
        let mut trap = self.take(seat, &id);
        trap.hidden = true;
        self.seat_mut(seat).backrow[slot] = Some(trap);
        Ok(())
    }

    pub(super) fn buy(&mut self, seat: usize, uid: u32) -> Result<(), String> {
        let own = self.seat(seat);
        let card = own
            .shop
            .units
            .iter()
            .chain(&own.shop.spell)
            .chain(&own.shop.backrow)
            .find(|card| card.uid == uid)
            .cloned()
            .ok_or("That card is not in your shop.")?;
        let price = price_of(self.content, own, &card);
        if own.hand.len() >= BG_HAND_MAX {
            return Err("Your hand is full.".into());
        }
        if own.gold < price {
            return Err(poor(price));
        }
        let card = BgCard {
            kept: None,
            less: 0,
            ..card
        };
        let is_unit = self.content.units.contains_key(&card.id);
        let kind = self.content.backrow.get(&card.id).map(|entry| entry.kind);
        let own = self.seat_mut(seat);
        own.gold -= price;
        own.shop.units.retain(|held| held.uid != uid);
        for place in [&mut own.shop.spell, &mut own.shop.backrow] {
            place.take_if(|held| held.uid == uid);
        }
        own.counts.units_bought += i32::from(is_unit);
        if let Some(kind) = kind {
            own.backrow_less = 0;
            own.counts.traps_bought += i32::from(kind == BgBackrowKind::Trap);
        }
        let id = card.id.clone();
        own.hand.push(card);
        self.seen(seat, &id, |seen| seen.picks += 1);
        self.fire(seat, BgTrigger::Bought, Some(uid));
        Ok(())
    }

    /// The target `on` needs, checked: `None` when it needs none, or, for a Cry, when none may be chosen.
    pub(super) fn aimed(
        &self,
        seat: usize,
        source: &Source,
        on: BgTrigger,
        target: Option<u32>,
    ) -> Result<Option<u32>, String> {
        let own = self.seat(seat);
        let aim = aim_of(self.content, own, source, on).zip(targets_of(self.content, own, source, on));
        let Some(((filter, in_shop), targets)) = aim else {
            return Ok(None);
        };
        let wanted = wanted_of(filter);
        match target {
            Some(uid) if targets.contains(&uid) => Ok(Some(uid)),
            None if targets.is_empty() && on == BgTrigger::Cry => Ok(None),
            _ if targets.is_empty() && in_shop => Err("The shop has no Unit to use this on.".into()),
            _ if targets.is_empty() => {
                Err(wanted.map_or_else(|| "You have no Unit to use this on.".into(), |wanted| wanted.none))
            }
            Some(_) => Err(wanted.map_or_else(
                || "That Unit cannot be chosen for this.".into(),
                |wanted| wanted.pick,
            )),
            None => Err(wanted.map_or_else(|| "Choose a Unit first.".into(), |wanted| wanted.pick)),
        }
    }

    pub(super) fn play(
        &mut self,
        seat: usize,
        uid: u32,
        lane: Option<i32>,
        target: Option<u32>,
    ) -> Result<(), String> {
        let card = self
            .seat(seat)
            .hand
            .iter()
            .find(|card| card.uid == uid)
            .cloned()
            .ok_or(NO_CARD)?;
        if let Some(spell) = self.content.spells.get(&card.id) {
            let source = Source::Spell(spell.id.clone());
            let target = self.aimed(seat, &source, BgTrigger::Cast, target)?;
            self.remove(seat, uid);
            let own = self.seat_mut(seat);
            own.counts.played += 1;
            own.spells_cast += 1;
            self.seen(seat, &card.id, |seen| seen.played = true);
            self.run(seat, &source, BgTrigger::Cast, target, None)?;
            self.fire(seat, BgTrigger::SpellCast, None);
            return Ok(());
        }
        let lane = lane.ok_or("Choose a lane.")?;
        if self.content.backrow.contains_key(&card.id) {
            let at = slot_of(lane).ok_or(NO_LANE)?.at;
            if let Some(refusal) = slot_refusal(self.content, self.seat(seat), &card, at) {
                return Err(refusal);
            }
            self.remove(seat, uid);
            self.seen(seat, &card.id, |seen| seen.played = true);
            let trap = self.content.backrow[&card.id].kind == BgBackrowKind::Trap;
            let own = self.seat_mut(seat);
            own.backrow[at] = Some(card);
            own.counts.played += 1;
            if trap {
                self.fire(seat, BgTrigger::TrapSet, Some(uid));
            }
            return Ok(());
        }
        let unit = self.content.units.get(&card.id).ok_or(NO_CARD)?;
        let place = Place::numbered(lane).ok_or(NO_LANE)?;
        // Over a backrow card, as another backrow card is: that one is lost.
        let host = place.on(self.seat(seat));
        let host = host.filter(|host| self.content.units.contains_key(&host.id));
        let refusal = match host {
            Some(host) => join_refusal(self.content, &card, host).map(str::to_string),
            None => stand_refusal(self.content, self.seat(seat), &card, place)
                .map(str::to_string)
                .or_else(|| crowd_refusal(self.content, self.seat(seat), place)),
        };
        if let Some(refusal) = refusal {
            return Err(refusal);
        }
        let host = host.map(|host| host.uid);
        let source = Source::Unit(uid);
        // Checked before it leaves the hand: a refusal changes nothing.
        let target = self.aimed(seat, &source, BgTrigger::Cry, target)?;
        self.remove(seat, uid);
        let find_tier = card.find_tier;
        self.seat_mut(seat).counts.played += 1;
        if let Some(host) = host {
            self.join(seat, &card, host);
        } else {
            *place.within(self.seat_mut(seat)) = Some(BgCard {
                find_tier: None,
                dormant: if card.vanilla { 0 } else { unit.dormant },
                ..card
            });
            // A Cry does what it can: nothing in it takes the play back.
            let _refused = self.run(seat, &source, BgTrigger::Cry, target, None);
        }
        self.fire(seat, BgTrigger::FriendPlayed, Some(uid));
        if let (Some(tier), Some(fixed)) = (find_tier, &mut self.fixed) {
            let options = fixed.found(tier);
            self.show_find(seat, &options);
        } else if let Some(tier) = find_tier {
            let pick = BgPick {
                kind: BgKind::Unit,
                tiers: BgTiers::Exactly(tier),
                filter: BgFilter::default(),
                perfect: false,
            };
            self.find(seat, &pick);
        }
        Ok(())
    }

    /// R9252000: `card`, out of the hand, into `host` for good. A tribe's standing gains are the host's by its
    /// tribes, so they are no part of what the card brings.
    fn join(&mut self, seat: usize, card: &BgCard, host: u32) {
        let Some(unit) = self.content.units.get(&card.id) else {
            return;
        };
        let (attack, health) = unit.stats(card.radiant);
        let mut keywords = keywords_of(self.content, card);
        keywords.retain(|keyword| keyword.kind() != KeywordKind::Equip);
        self.change(seat, host, attack + card.attack, health + card.health, &keywords);
        if let Some(host) = card_mut(self.seat_mut(seat), host) {
            host.worn.push(BgWorn {
                id: card.id.clone(),
                radiant: card.radiant,
                copies: card.copies,
            });
            host.worn.extend(card.worn.iter().cloned());
        }
        self.leave_will(seat, host, card.will.clone());
        self.run_joined(seat, card, host);
    }

    /// R9941000: Units and Field Spells sell, from the hand or wherever they stand; Traps and Field Traps do
    /// not. A Field-Spell sale pays a flat 1 and sets off no Sold rule.
    pub(super) fn sell(&mut self, seat: usize, uid: u32) -> Result<(), String> {
        let own = self.seat(seat);
        let card = card_of(own, uid).ok_or(NO_CARD)?;
        let unit = self.content.units.contains_key(&card.id);
        if !sells(self.content, card) {
            return Err("Only Units and Field Spells can be sold.".into());
        }
        let gold = sale_of(self.content, own, card);
        if unit {
            // Still there, for what hears it to ask its tribe.
            self.fire(seat, BgTrigger::FriendSold, Some(uid));
        }
        let place = place_of(self.seat(seat), uid);
        // Out before its rules run, so what they give has the place it leaves.
        let sold = self.remove(seat, uid).ok_or(NO_CARD)?;
        self.give_back(&sold);
        let own = self.seat_mut(seat);
        own.gold += gold;
        if unit {
            own.counts.units_sold += 1;
            self.run_sold(seat, &sold, place);
        }
        Ok(())
    }

    /// Changes places with what is there. Between the rows both must be Units, and the one going behind one the
    /// backrow takes (R9948000).
    pub(super) fn shift(&mut self, seat: usize, uid: u32, lane: i32) -> Result<(), String> {
        let own = self.seat(seat);
        let from = place_of(own, uid).ok_or(NO_CARD)?;
        let card = from.on(own).ok_or(NO_CARD)?;
        let is_unit = |card: &BgCard| self.content.units.contains_key(&card.id);
        let to = if is_unit(card) {
            Place::numbered(lane)
        } else {
            slot_of(lane)
        };
        let to = to.ok_or(NO_LANE)?;
        if to.behind && to.at >= slots_at(own.tier) {
            return Err(CLOSED_SLOT.into());
        }
        if from.behind != to.behind {
            let there = to.on(own);
            if there.is_some_and(|there| !is_unit(there)) {
                return Err("Only a Unit can move to a lane.".into());
            }
            let back = there.and_then(|there| stand_refusal(self.content, own, there, from));
            if let Some(refusal) = stand_refusal(self.content, own, card, to).or(back) {
                return Err(refusal.into());
            }
            // Two that change places are as many behind as before.
            if let Some(refusal) = crowd_refusal(self.content, own, to).filter(|_| there.is_none()) {
                return Err(refusal);
            }
        }
        if from == to {
            return Ok(());
        }
        let own = self.seat_mut(seat);
        let there = to.within(own).take();
        let card = std::mem::replace(from.within(own), there);
        *to.within(own) = card;
        Ok(())
    }

    fn shop_open(&self, seat: usize) -> Result<(), String> {
        if self.seat(seat).is_closed(self.state.round) {
            return Err("You have no shop this round.".into());
        }
        Ok(())
    }

    pub(super) fn refresh(&mut self, seat: usize) -> Result<(), String> {
        self.shop_open(seat)?;
        if self.fixed.as_ref().is_some_and(Fixed::is_dealt_out) {
            return Err("This puzzle has no other shop to show.".into());
        }
        let price = refresh_price(self.content, self.seat(seat));
        let own = self.seat_mut(seat);
        if own.gold < price {
            return Err(poor(price));
        }
        own.gold -= price;
        own.counts.refreshes += 1;
        own.counts.free_refreshes = (own.counts.free_refreshes - 1).max(0);
        own.shop.frozen = false;
        self.stock(seat);
        self.fire(seat, BgTrigger::Refreshed, None);
        Ok(())
    }

    pub(super) fn freeze(&mut self, seat: usize, on: bool) -> Result<(), String> {
        self.shop_open(seat)?;
        self.seat_mut(seat).shop.frozen = on;
        Ok(())
    }

    pub(super) fn tier_up(&mut self, seat: usize, tier: i32) -> Result<(), String> {
        let price = tier_up_price(self.content, self.seat(seat)).ok_or("Your tavern is at the top tier.")?;
        if tier != self.seat(seat).tier + 1 {
            return Err(format!("Your next tier is {}.", self.seat(seat).tier + 1));
        }
        let own = self.seat_mut(seat);
        if own.gold < price {
            return Err(poor(price));
        }
        own.gold -= price;
        own.tier += 1;
        own.tier_up_less = 0;
        self.fire(seat, BgTrigger::TieredUp, None);
        Ok(())
    }

    /// Why `own` cannot use its hero power now, its target apart.
    pub(super) fn power_refusal(&self, seat: usize) -> Option<String> {
        power_refusal(self.content, self.seat(seat), self.state.round)
    }

    pub(super) fn use_power(&mut self, seat: usize, target: Option<u32>) -> Result<(), String> {
        if let Some(refusal) = self.power_refusal(seat) {
            return Err(refusal);
        }
        let target = self.aimed(seat, &Source::Power, BgTrigger::Power, target)?;
        let round = self.state.round;
        let power = self
            .seat(seat)
            .hero
            .as_ref()
            .and_then(|hero| self.content.heroes.get(hero))
            .map(|hero| &hero.power)
            .ok_or(NO_CARD)?;
        let own = &mut self.state.seats[seat];
        own.gold -= power.price.unwrap_or(0);
        own.power_uses += 1;
        own.power_round = round + power.every;
        self.run(seat, &Source::Power, BgTrigger::Power, target, None)
    }

    /// Everything `seat` holds leaves the game.
    pub(super) fn clear(&mut self, seat: usize) {
        let cards: Vec<BgCard> = self.seat(seat).cards().cloned().collect();
        for card in &cards {
            self.give_back(card);
        }
        let own = self.seat_mut(seat);
        own.shop = BgShop::default();
        own.hand.clear();
        own.finds.clear();
        own.offer = None;
        for row in [&mut own.board, &mut own.backrow] {
            row.fill(None);
        }
    }

    /// The option `uid` of the first find, into the hand.
    pub(super) fn pick_find(&mut self, seat: usize, uid: u32) -> Result<(), String> {
        let own = self.seat(seat);
        let find = own.finds.first().ok_or("You have nothing to pick.")?;
        if find.options.iter().all(|card| card.uid != uid) {
            return Err("That is not one of the options.".into());
        }
        if find.to != BgFindTo::Cast && own.hand.len() >= BG_HAND_MAX {
            return Err("Your hand is full: play or sell a card first.".into());
        }
        self.settle_find(seat, Some(uid));
        Ok(())
    }

    /// Ends the first find, `uid` its pick; without one, all of it goes back.
    pub(super) fn settle_find(&mut self, seat: usize, uid: Option<u32>) {
        let find = self.seat_mut(seat).finds.remove(0);
        for card in find.options {
            let picked = Some(card.uid) == uid;
            match find.to {
                BgFindTo::Cast if picked => {
                    let _refused = self.run(seat, &Source::Spell(card.id), BgTrigger::Cast, None, None);
                }
                _ if picked => self.seat_mut(seat).hand.push(BgCard {
                    kept: None,
                    less: 0,
                    ..card
                }),
                // R9254004: one that is kept is in the shop after it, too.
                _ if find.to == BgFindTo::Shop || card.kept.is_some() => {
                    self.seat_mut(seat).shop.units.push(card);
                }
                _ => self.give_back(&card),
            }
        }
    }

    /// `BgEffect::Trade`.
    pub(super) fn trade(&mut self, seat: usize, uid: u32) {
        let own = self.seat(seat);
        let tier = card_of(own, uid).and_then(|card| self.content.units.get(&card.id));
        let Some(tier) = tier.map(|unit| unit.tier) else {
            return;
        };
        let shown: Vec<u32> = traded_for(self.content, own, tier).map(|card| card.uid).collect();
        let mut offered = self.rng(Stream::Seat(seat)).shuffle(&shown);
        offered.truncate(BG_FIND_OPTIONS);
        if offered.is_empty() {
            return;
        }
        let Some(given) = self.remove(seat, uid) else {
            return;
        };
        self.seen(seat, &given.id, |seen| seen.offers += 1);
        let shop = &mut self.seat_mut(seat).shop;
        let (options, mut kept): (Vec<BgCard>, Vec<BgCard>) = std::mem::take(&mut shop.units)
            .into_iter()
            .partition(|card| offered.contains(&card.uid));
        kept.push(BgCard {
            dormant: 0,
            died: false,
            attacked: false,
            ..given
        });
        shop.units = kept;
        let to = BgFindTo::Shop;
        self.seat_mut(seat).finds.push(BgFind { options, to });
    }
}

/// BG3 (R9249001): why the pool is not whole, `None` when it is. Every copy of every Unit is in the
/// pool or in a card a seat holds, and no more; the walks assert this after every step, and the sim
/// checks it at each game's end.
pub fn bg_pool_fault(state: &BgState, content: &BgContent) -> Option<String> {
    let mut found = state.pool.clone();
    for card in state.seats.iter().flat_map(BgSeat::cards) {
        let worn = card.worn.iter().map(|worn| (&worn.id, worn.copies));
        for (id, held) in std::iter::once((&card.id, card.copies)).chain(worn) {
            if held < 0 {
                return Some(format!("{id} holds {held} copies"));
            }
            match found.get_mut(id) {
                Some(copies) => *copies += held,
                None if held == 0 => {}
                None => return Some(format!("{id} holds copies of no pool")),
            }
        }
    }
    for (id, copies) in found {
        let tier = content.units[&id].tier;
        if copies != BG_POOL_COPIES[tier as usize - 1] {
            return Some(format!(
                "copies of {id} in round {}: {copies} of {}",
                state.round,
                BG_POOL_COPIES[tier as usize - 1]
            ));
        }
    }
    state
        .pool
        .iter()
        .find(|(_, left)| **left < 0)
        .map(|(id, left)| format!("pool of {id} holds {left} in round {}", state.round))
}

/// Why `own` cannot use its hero power on `round`, its target apart.
pub(super) fn power_refusal(content: &BgContent, own: &BgSeat, round: i32) -> Option<String> {
    let power = &content.heroes.get(own.hero.as_ref()?)?.power;
    let Some(price) = power.price else {
        return Some(format!("{} works on its own.", power.name));
    };
    if power.uses.is_some_and(|uses| own.power_uses >= uses) {
        return Some(format!("{} is spent for this game.", power.name));
    }
    if own.power_round > round {
        return Some(if own.power_round == round + 1 {
            "You can use your hero power again next round.".into()
        } else {
            format!("You can use your hero power again on round {}.", own.power_round)
        });
    }
    (own.gold < price).then(|| poor(price))
}
