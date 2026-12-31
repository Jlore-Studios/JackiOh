//! R9971000: a position as the mode's own state, or why the mode could not hold it. Every place is given by the
//! functions a play is refused by.

use std::collections::BTreeMap;

use jackioh_engine::effects::buff::skirmish_pool_keywords;
use jackioh_engine::wire::{Keyword, KeywordKind, has_keyword};

use super::super::combat::board_of;
use super::super::content::{BgContent, copies_to_fuse};
use super::super::rules::{Place, Table, gain_keyword, name_of};
use super::super::shop::{crowd_refusal, dealt_at, passives, slot_refusal, stand_refusal};
use super::super::{
    BgCard, BgFoe, BgHeld, BgOutcome, BgPair, BgPhase, BgResult, BgSeat, BgShopCounts, BgState,
};
use super::luck::left_to_luck;
use super::{
    BgPuzzleCard, BgPuzzleFind, BgPuzzlePosition, BgPuzzleShop, BgPuzzleSide, ENEMY, Fixed, SOLVER, Turn,
};
use crate::config::{
    BG_AUGMENT_ROUNDS, BG_FIND_OPTIONS, BG_HAND_MAX, BG_HERO_HEALTH, BG_LANES, BG_POOL_COPIES,
    BG_PUZZLE_NUMBER_MAX, BG_ROUNDS_MAX, BG_TIER_COST_STEP, BG_TIER_MAX,
};

/// `position` in the mode's shop phase: the solver in seat 0, the enemy in seat 1 with its warband fielded.
pub(super) fn state_of(position: &BgPuzzlePosition, content: &BgContent) -> Result<BgState, String> {
    check_numbers(position)?;
    let solver = seat_of(&position.solver, position.round, content)?;
    let enemy = seat_of(&position.enemy, position.round, content)?;
    let solver = BgSeat {
        gold: position.gold,
        tier_up_less: position.tier_up_less,
        counts: BgShopCounts {
            free_refreshes: position.free_refreshes,
            ..BgShopCounts::default()
        },
        streak: position.streak,
        spells_cast: position.spells_cast,
        results: results_of(position).ok_or("No rounds before this one leave those wins and that streak.")?,
        ..solver
    };
    let state = BgState {
        round: position.round,
        phase: BgPhase::Shop,
        seats: vec![solver, enemy],
        pool: whole_pool(content),
        order: vec![SOLVER, ENEMY],
        pairs: vec![BgPair {
            a: SOLVER,
            b: ENEMY,
            ghost: false,
        }],
        ..BgState::default()
    };
    let mut table = Table::new(&state, content, 0, "");
    for (seat, side) in [(SOLVER, &position.solver), (ENEMY, &position.enemy)] {
        table.set_up(seat, side)?;
    }
    if position.hand.len() > BG_HAND_MAX {
        return Err(format!("A hand holds {BG_HAND_MAX} cards at most."));
    }
    for card in &position.hand {
        let laid = table.lay(SOLVER, card)?;
        table.seat_mut(SOLVER).hand.push(laid);
    }
    for shop in std::iter::once(&position.shop).chain(&position.refreshes) {
        check_shop(content, table.seat(SOLVER), shop)?;
    }
    for find in &position.finds {
        check_find(content, find)?;
    }
    check_copies(position, content, table.seat(SOLVER), table.seat(ENEMY))?;
    if let Some(name) = left_to_luck(position, content) {
        return Err(format!(
            "{name} leaves something in the shop to luck, which no puzzle does."
        ));
    }
    table.show_offer(SOLVER, &position.shop);
    for seat in [SOLVER, ENEMY] {
        if let Some(name) = table.unfused(seat) {
            return Err(format!(
                "A side has every copy of {name} that fuse: write the Radiant one."
            ));
        }
        let fielded = table.field(seat);
        table.seat_mut(seat).fielded = Some(fielded);
    }
    let turn = Turn {
        content,
        state: table.done(),
        fixed: Fixed::default(),
    };
    board_of(&turn.fielded()).map_err(|error| format!("These warbands cannot fight: {error}."))?;
    let mut state = turn.state;
    state.seats[SOLVER].fielded = None;
    Ok(state)
}

fn whole_pool(content: &BgContent) -> BTreeMap<String, i32> {
    let units = content.units.values().filter(|unit| !unit.token);
    units
        .map(|unit| (unit.id.clone(), BG_POOL_COPIES[unit.tier as usize - 1]))
        .collect()
}

fn within(what: &str, n: i32, least: i32, most: i32) -> Result<(), String> {
    if (least..=most).contains(&n) {
        Ok(())
    } else {
        Err(format!("{what} is {n}: it goes from {least} to {most}."))
    }
}

fn check_numbers(position: &BgPuzzlePosition) -> Result<(), String> {
    within("The round", position.round, 1, BG_ROUNDS_MAX)?;
    within("The gold", position.gold, 0, BG_PUZZLE_NUMBER_MAX)?;
    within(
        "The number of spells cast",
        position.spells_cast,
        0,
        BG_PUZZLE_NUMBER_MAX,
    )?;
    within(
        "The number of free refreshes",
        position.free_refreshes,
        0,
        BG_PUZZLE_NUMBER_MAX,
    )?;
    let waited = BG_TIER_COST_STEP * (position.round - 1);
    within("What the next tier costs less", position.tier_up_less, 0, waited)?;
    for side in [&position.solver, &position.enemy] {
        within("A tavern tier", side.tier, 1, BG_TIER_MAX)?;
        within("A hero's Health", side.health, 1, BG_HERO_HEALTH)?;
        within("A hero's Armor", side.armor, 0, BG_PUZZLE_NUMBER_MAX)?;
    }
    Ok(())
}

/// The combats that leave the solver's wins and streak, or none if none do: the streak last, and before it nothing
/// that would have made it longer.
fn results_of(position: &BgPuzzlePosition) -> Option<Vec<BgResult>> {
    let played = position.round - 1;
    if !(-played..=played).contains(&position.streak) || !(0..=played).contains(&position.wins) {
        return None;
    }
    let row = position.streak.abs();
    let before = played - row;
    let won = position.wins - position.streak.max(0);
    let longer = position.streak >= 0 && before > 0 && won == before;
    if !(0..=before).contains(&won) || longer {
        return None;
    }
    let last = if position.streak > 0 {
        BgOutcome::Won
    } else {
        BgOutcome::Lost
    };
    let outcomes = [
        (won, BgOutcome::Won),
        (before - won, BgOutcome::Tied),
        (row, last),
    ];
    let outcomes = outcomes
        .into_iter()
        .flat_map(|(n, outcome)| std::iter::repeat_n(outcome, n as usize));
    let result = |(round, outcome)| BgResult {
        round,
        foe: BgFoe {
            seat: ENEMY,
            ghost: false,
        },
        outcome,
        damage: 0,
    };
    Some((1..).zip(outcomes).map(result).collect())
}

/// A side with no card on it yet.
fn seat_of(side: &BgPuzzleSide, round: i32, content: &BgContent) -> Result<BgSeat, String> {
    if !content.heroes.contains_key(&side.hero) {
        return Err(format!("No hero is {}.", side.hero));
    }
    // Each was picked on a later round than the one before it.
    let mut rounds = BG_AUGMENT_ROUNDS.into_iter().filter(|at| *at <= round);
    for (at, id) in side.augments.iter().enumerate() {
        let Some(augment) = content.augments.get(id) else {
            return Err(format!("No augment is {id}."));
        };
        if side.augments[..at].contains(id) {
            return Err(format!("{} is held twice.", augment.name));
        }
        if !rounds.any(|round| augment.rounds.contains(&round)) {
            return Err(format!(
                "By round {round} nobody can have picked {} in that place.",
                augment.name
            ));
        }
    }
    if side.board.len() != BG_LANES || side.backrow.len() != BG_LANES {
        return Err(format!("A board and a backrow have {BG_LANES} places each."));
    }
    Ok(BgSeat {
        hero: Some(side.hero.clone()),
        health: side.health,
        armor: side.armor,
        tier: side.tier,
        augments: side
            .augments
            .iter()
            .map(|id| BgHeld {
                id: id.clone(),
                ..BgHeld::default()
            })
            .collect(),
        board: vec![None; BG_LANES],
        backrow: vec![None; BG_LANES],
        ..BgSeat::default()
    })
}

/// Whether some Unit of the mode has the keyword, or a shop's rules give it.
fn is_the_modes(content: &BgContent, kind: KeywordKind) -> bool {
    let mut faces = content
        .units
        .values()
        .flat_map(|unit| [&unit.keywords, &unit.radiant_keywords]);
    has_keyword(&skirmish_pool_keywords(), kind) || faces.any(|keywords| has_keyword(keywords, kind))
}

fn check_keyword(content: &BgContent, keyword: &Keyword) -> Result<(), String> {
    let kind = keyword.kind();
    if !is_the_modes(content, kind) {
        return Err(format!("Battlegrounds has no {}.", kind.as_str()));
    }
    match keyword {
        Keyword::Armor { n }
        | Keyword::Lucky { n }
        | Keyword::SpellDamage { n }
        | Keyword::Burn { n }
        | Keyword::Toxic { n }
        | Keyword::Woozy { n }
        | Keyword::Durability { n }
        | Keyword::Unlucky { n }
        | Keyword::Crit { n } => within(kind.as_str(), *n, 1, BG_PUZZLE_NUMBER_MAX),
        _ => Ok(()),
    }
}

/// Whether the shop may show the tier `tier` at a tavern of `tavern`.
fn check_shown(content: &BgContent, id: &str, tier: Option<(i32, bool)>, tavern: i32) -> Result<(), String> {
    match tier {
        Some((_, true)) => Err(format!(
            "{} is a Token, which no shop shows.",
            name_of(content, id)
        )),
        Some((tier, false)) if tier > tavern => Err(format!(
            "{} is of Tier {tier}, above what this shop shows.",
            name_of(content, id)
        )),
        Some(_) => Ok(()),
        None => Err(format!("No shop shows {id} there.")),
    }
}

/// By the tavern the turn starts with, for a refresh too: it shows the same whether the tavern has gone up or not.
fn check_shop(content: &BgContent, own: &BgSeat, shop: &BgPuzzleShop) -> Result<(), String> {
    let dealt = dealt_at(&passives(content, own), own.tier);
    // What a buff may have grown to by the last refresh.
    let top = BgSeat {
        tier: BG_TIER_MAX,
        ..own.clone()
    };
    let grown = dealt_at(&passives(content, &top), BG_TIER_MAX);
    if shop.units.len() > dealt.units as usize {
        return Err(format!("This shop shows {} Units at most.", dealt.units));
    }
    let mut above = i32::from(dealt.above);
    for (at, shown) in shop.units.iter().enumerate() {
        let entry = content.units.get(&shown.id).map(|unit| (unit.tier, unit.token));
        let higher = entry.is_some_and(|(tier, _)| tier == own.tier + 1) && above > 0;
        above -= i32::from(higher);
        check_shown(content, &shown.id, entry, own.tier + i32::from(higher))?;
        within("The Attack a shop's Unit gained", shown.attack, 0, grown.attack)?;
        within("The Health a shop's Unit gained", shown.health, 0, grown.health)?;
        let less = dealt.shared.filter(|_| at == 0).unwrap_or(0);
        within("What a shop's Unit costs less", shown.less, 0, less)?;
    }
    if let Some(id) = &shop.spell {
        let entry = content.spells.get(id).map(|spell| (spell.tier, spell.token));
        check_shown(content, id, entry, own.tier)?;
    }
    if let Some(id) = &shop.backrow {
        let entry = content.backrow.get(id).map(|card| (card.tier, false));
        check_shown(content, id, entry, own.tier)?;
    }
    Ok(())
}

fn check_find(content: &BgContent, find: &BgPuzzleFind) -> Result<(), String> {
    let BgPuzzleFind { tier, options } = find;
    if !(1..=BG_FIND_OPTIONS).contains(&options.len()) {
        return Err(format!("A find offers 1 to {BG_FIND_OPTIONS} Units."));
    }
    for (at, id) in options.iter().enumerate() {
        let unit = content
            .units
            .get(id)
            .filter(|unit| !unit.token && unit.tier == *tier);
        if unit.is_none() || options[..at].contains(id) {
            return Err(format!(
                "A find of Tier {tier} offers different Units of it, not {id}."
            ));
        }
    }
    Ok(())
}

/// Every copy held and every one the turn may still deal, against what the pool has: whatever is bought of it, the
/// next shop can show what is written.
fn check_copies(
    position: &BgPuzzlePosition,
    content: &BgContent,
    solver: &BgSeat,
    enemy: &BgSeat,
) -> Result<(), String> {
    let mut held: BTreeMap<&str, i32> = BTreeMap::new();
    for own in [solver, enemy] {
        for card in own.cards() {
            *held.entry(&card.id).or_default() += copies_of(content, own, &card.id, card.radiant);
        }
    }
    let shops = std::iter::once(&position.shop).chain(&position.refreshes);
    let shown = shops.flat_map(|shop| shop.units.iter().map(|unit| &unit.id));
    for id in shown.chain(position.finds.iter().flat_map(|find| &find.options)) {
        *held.entry(id).or_default() += 1;
    }
    for (id, copies) in held {
        let Some(unit) = content.units.get(id).filter(|unit| !unit.token) else {
            continue;
        };
        let most = BG_POOL_COPIES[unit.tier as usize - 1];
        if copies > most {
            return Err(format!(
                "This takes {copies} copies of {}, and the pool has {most}.",
                unit.name
            ));
        }
    }
    Ok(())
}

/// The copies a Unit takes from the pool: a Radiant one, the set it was made of.
fn copies_of(content: &BgContent, own: &BgSeat, id: &str, radiant: bool) -> i32 {
    match content.units.get(id) {
        Some(unit) if radiant => copies_to_fuse(&passives(content, own), unit.tier) as i32,
        _ => 1,
    }
}

impl Table<'_> {
    /// Puts `side`'s cards where it says, each refused as the mode would refuse it there.
    fn set_up(&mut self, seat: usize, side: &BgPuzzleSide) -> Result<(), String> {
        for (behind, row) in [(false, &side.board), (true, &side.backrow)] {
            for (at, card) in row.iter().enumerate() {
                let Some(card) = card else {
                    continue;
                };
                if card.find_tier.is_some() {
                    return Err("Only a copy still in hand has a find to give.".into());
                }
                let place = Place { behind, at };
                let laid = self.lay(seat, card)?;
                let refusal = if self.content.units.contains_key(&laid.id) {
                    stand_refusal(self.content, self.seat(seat), &laid, place)
                        .map(str::to_string)
                        .or_else(|| crowd_refusal(self.content, self.seat(seat), place))
                } else if behind && self.content.backrow.contains_key(&laid.id) {
                    slot_refusal(self.content, self.seat(seat), &laid, at)
                } else {
                    Some("It does not go there.".into())
                };
                if let Some(refusal) = refusal {
                    return Err(format!("{}: {refusal}", name_of(self.content, &card.id)));
                }
                *place.within(self.seat_mut(seat)) = Some(laid);
            }
        }
        Ok(())
    }

    /// `card` as the mode holds it, its copies out of the pool.
    fn lay(&mut self, seat: usize, card: &BgPuzzleCard) -> Result<BgCard, String> {
        let name = name_of(self.content, &card.id);
        if name.is_empty() {
            return Err(format!("No card is {}.", card.id));
        }
        let plain = BgPuzzleCard {
            id: card.id.clone(),
            ..BgPuzzleCard::default()
        };
        if !self.content.units.contains_key(&card.id) && *card != plain {
            return Err(format!("{name}: only a Unit is Radiant or gains anything."));
        }
        within("The Attack a Unit gained", card.attack, 0, BG_PUZZLE_NUMBER_MAX)?;
        within("The Health a Unit gained", card.health, 0, BG_PUZZLE_NUMBER_MAX)?;
        if let Some(tier) = card.find_tier {
            // Made at this tavern or a lower one.
            let most = (self.seat(seat).tier + 1).min(BG_TIER_MAX);
            within("The tier of a copy's find", tier, 2, most)?;
            if !card.radiant {
                return Err(format!("{name}: only a Radiant copy has a find to give."));
            }
        }
        let mut keywords = Vec::new();
        for keyword in &card.keywords {
            check_keyword(self.content, keyword)?;
            gain_keyword(&mut keywords, keyword);
        }
        let more = copies_of(self.content, self.seat(seat), &card.id, card.radiant) - 1;
        let taken = self.take(seat, &card.id);
        Ok(BgCard {
            copies: taken.copies + self.take_copies(&card.id, more),
            radiant: card.radiant,
            attack: card.attack,
            health: card.health,
            keywords,
            find_tier: card.find_tier,
            ..taken
        })
    }

    /// `offer` in `seat`'s shop, beside the Units there.
    pub(in super::super) fn show_offer(&mut self, seat: usize, offer: &BgPuzzleShop) {
        for shown in &offer.units {
            let unit = BgCard {
                attack: shown.attack,
                health: shown.health,
                less: shown.less,
                ..self.offer(seat, &shown.id)
            };
            self.seat_mut(seat).shop.units.push(unit);
        }
        let spell = offer.spell.as_ref().map(|id| self.offer(seat, id));
        let backrow = offer.backrow.as_ref().map(|id| self.offer(seat, id));
        let shop = &mut self.seat_mut(seat).shop;
        (shop.spell, shop.backrow) = (spell, backrow);
    }

    /// The name of a Unit `seat` has a whole set of, that the mode would have fused by now.
    fn unfused(&self, seat: usize) -> Option<&str> {
        let mut after = Table::new(&self.state, self.content, 0, "");
        after.fuse_sets(seat);
        let made = after.seat(seat).hand.last()?;
        let is_new = made.uid > self.seat(seat).next_uid;
        is_new.then(|| name_of(self.content, &made.id))
    }
}
