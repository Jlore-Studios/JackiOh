//! BG2 and BG10: a lobby's phases, its pairing, damage and places, and the log it folds from.

use std::collections::BTreeMap;

use jackioh_engine::wire::Winner;

use super::bot::is_strength;
use super::content::{BG_TRIBES, BgBackrowKind, BgContent, BgTribe, BgTrigger};
use super::rules::{Place, Stream, Table, most_fielded, places, standing, tribes_of};
use super::shop::passives;
use super::{
    BgAction, BgAugmentTier, BgEntry, BgFielded, BgFile, BgFindTo, BgFoe, BgOutcome, BgPair, BgPassive,
    BgPhase, BgResult, BgSeat, BgSetup, BgState, BgStep,
};
use crate::config::{
    BG_ACTIONS_MAX, BG_GOLD_MAX, BG_GOLD_START, BG_GOLD_STEP, BG_HAND_MAX, BG_HERO_HEALTH, BG_LANES,
    BG_POOL_COPIES, BG_REMATCH_ROUNDS, BG_ROUNDS_MAX, BG_SEATS_MAX, BG_SEATS_MIN, BG_TIER_COST_STEP,
};

/// A lobby at its start: every seat before the heroes it may pick.
pub fn bg_create(setup: &BgSetup, content: &BgContent) -> Result<BgState, String> {
    if !(BG_SEATS_MIN..=BG_SEATS_MAX).contains(&setup.seats.len()) {
        return Err(format!("A lobby has {BG_SEATS_MIN} to {BG_SEATS_MAX} seats."));
    }
    if let Some(bot) = setup
        .seats
        .iter()
        .filter_map(|seat| seat.bot)
        .find(|bot| !is_strength(*bot))
    {
        return Err(no_strength(bot));
    }
    let pool: BTreeMap<String, i32> = content
        .units
        .values()
        .filter(|unit| !unit.token)
        .map(|unit| (unit.id.clone(), BG_POOL_COPIES[unit.tier as usize - 1]))
        .collect();
    let state = BgState {
        seed: setup.seed.clone(),
        steps: 0,
        round: 0,
        phase: BgPhase::Hero,
        pace: setup.pace,
        seats: setup
            .seats
            .iter()
            .map(|seat| BgSeat {
                name: seat.name.clone(),
                bot: seat.bot,
                says_bot: seat.says_bot && seat.bot.is_some(),
                health: BG_HERO_HEALTH,
                tier: 1,
                board: vec![None; BG_LANES],
                backrow: vec![None; BG_LANES],
                ..BgSeat::default()
            })
            .collect(),
        pool,
        augment_tiers: [BgAugmentTier::Gold; 3],
        order: (0..setup.seats.len()).collect(),
        pairs: Vec::new(),
        fights: Vec::new(),
    };
    let mut table = Table::new(&state, content, 0, "");
    table.state.order = table.rng(Stream::Order).shuffle(&state.order);
    table.state.augment_tiers = table.draw_augment_tiers();
    for seat in 0..setup.seats.len() {
        table.offer_heroes(seat);
    }
    Ok(table.done())
}

/// The lobby after one entry of its log, or a sentence its player can read on why not, the state as it was. A phase
/// ends whatever the content does: only an action or a seat's change is ever refused before the game is over.
pub fn bg_step(state: &BgState, content: &BgContent, entry: &BgEntry) -> Result<BgState, String> {
    if state.phase == BgPhase::Over {
        return Err("The game is over.".into());
    }
    let mut table = Table::new(state, content, state.steps + 1, &entry.salt);
    match &entry.step {
        BgStep::Act { seat, action } => {
            table.act(*seat, action)?;
            let own = table.seat_mut(*seat);
            own.counts.by_person |= state.phase == BgPhase::Shop && own.bot.is_none();
        }
        BgStep::EndPhase => match state.phase {
            BgPhase::Hero => table.end_heroes(),
            BgPhase::Shop => table.end_shop(),
            BgPhase::Combat | BgPhase::Over => table.end_combat(),
        },
        BgStep::Seat { seat, bot } => {
            let own = table.state.seats.get_mut(*seat).ok_or(NO_SEAT)?;
            if let Some(bot) = bot.filter(|bot| !is_strength(*bot)) {
                return Err(no_strength(bot));
            }
            own.bot = *bot;
            own.ready = false;
        }
    }
    Ok(table.done())
}

/// A lobby's file replayed from its start, the error naming the first step refused.
pub fn bg_fold(file: &BgFile, content: &BgContent) -> Result<BgState, String> {
    let mut state = bg_create(&file.setup, content)?;
    for (index, entry) in file.steps.iter().enumerate() {
        state = bg_step(&state, content, entry).map_err(|error| format!("step {index}: {error}"))?;
    }
    Ok(state)
}

/// Whether everyone still playing is ready, so the host may end the phase early.
pub fn bg_all_ready(state: &BgState) -> bool {
    state
        .seats
        .iter()
        .filter(|seat| seat.alive())
        .all(|seat| seat.ready)
}

const NO_SEAT: &str = "There is no such seat.";
const PAST: &str = "That came too late: the game has moved on.";

fn no_strength(bot: usize) -> String {
    format!("There is no bot strength {bot}.")
}

impl Table<'_> {
    fn living(&self) -> Vec<usize> {
        (0..self.state.seats.len())
            .filter(|seat| self.seat(*seat).alive())
            .collect()
    }

    pub(super) fn act(&mut self, seat: usize, action: &BgAction) -> Result<(), String> {
        let own = self.state.seats.get(seat).ok_or(NO_SEAT)?;
        if !own.alive() {
            return Err("You are out of this game.".into());
        }
        match action {
            BgAction::Ready { round, phase } => {
                if (*round, *phase) != (self.state.round, self.state.phase) {
                    return Err(PAST.into());
                }
                self.seat_mut(seat).ready = true;
                return Ok(());
            }
            BgAction::Concede => {
                self.concede(seat);
                return Ok(());
            }
            BgAction::PickHero { id } => {
                if self.state.phase != BgPhase::Hero {
                    return Err("Heroes are picked before the first shop.".into());
                }
                self.pick_hero(seat, id)?;
                let offered = self.seat(seat).hero_offer.clone();
                self.picked(seat, &offered, id);
                self.seat_mut(seat).ready = true;
                return Ok(());
            }
            _ if self.state.phase != BgPhase::Shop => return Err("The shop is closed.".into()),
            BgAction::Refresh { round } | BgAction::HeroPower { round, .. } if *round != self.state.round => {
                return Err(PAST.into());
            }
            _ if own.counts.actions >= BG_ACTIONS_MAX => {
                return Err("You have done all that one shop has time for.".into());
            }
            BgAction::Buy { uid } => self.buy(seat, *uid)?,
            BgAction::Play { uid, lane, target } => self.play(seat, *uid, *lane, *target)?,
            BgAction::Sell { uid } => self.sell(seat, *uid)?,
            BgAction::Move { uid, lane } => self.shift(seat, *uid, *lane)?,
            BgAction::Refresh { .. } => self.refresh(seat)?,
            BgAction::Freeze { on } => self.freeze(seat, *on)?,
            BgAction::TierUp { tier } => self.tier_up(seat, *tier)?,
            BgAction::HeroPower { target, .. } => self.use_power(seat, *target)?,
            BgAction::PickAugment { id } => {
                let offered = own.offer.clone().unwrap_or_default().options;
                self.pick_augment(seat, id)?;
                self.picked(seat, &offered, id);
            }
            BgAction::SwapAugment { id } => {
                self.swap_augment(seat, id)?;
                self.seen(seat, id, |seen| seen.offers += 1);
            }
            BgAction::PickFind { uid } => {
                let find = own.finds.first().filter(|find| find.to == BgFindTo::Shop);
                let traded = find.and_then(|find| find.options.iter().find(|card| card.uid == *uid));
                let traded = traded.map(|card| card.id.clone());
                self.pick_find(seat, *uid)?;
                if let Some(id) = traded {
                    // Shown by the shop, and taken out of it.
                    self.seen(seat, &id, |seen| seen.picks += 1);
                }
            }
        }
        self.fuse_sets(seat);
        let own = self.seat_mut(seat);
        own.ready = false;
        own.counts.actions += 1;
        Ok(())
    }

    /// Heroes are due: whoever picked none has the first it was offered.
    fn end_heroes(&mut self) {
        for seat in self.living() {
            if let Some(first) = self.seat(seat).hero_offer.first().cloned() {
                // Refused to whoever has picked.
                let _refused = self.pick_hero(seat, &first);
            }
        }
        self.start_round();
    }

    fn start_round(&mut self) {
        self.state.round += 1;
        self.state.phase = BgPhase::Shop;
        self.state.fights.clear();
        self.state.pairs = self.draw_pairs();
        let round = self.state.round;
        for seat in self.living() {
            self.forget_shop_counts(seat);
            let own = self.seat_mut(seat);
            own.counts = Default::default();
            own.ready = false;
            own.gold = ((BG_GOLD_START + BG_GOLD_STEP * (round - 1)).min(BG_GOLD_MAX) + own.next_gold).max(0);
            own.next_gold = 0;
            if round > 1 {
                own.tier_up_less += BG_TIER_COST_STEP;
            }
            let (due, later) = std::mem::take(&mut own.later)
                .into_iter()
                .partition(|kept| kept.round <= round);
            own.later = later;
            let due: Vec<super::BgLater> = due;
            for kept in &due {
                self.run_kept(seat, &kept.effects);
            }
            self.fire(seat, BgTrigger::RoundStart, None);
            self.stock(seat);
            for unit in &mut self.seat_mut(seat).shop.units {
                unit.less += unit.kept.take().unwrap_or(0);
            }
            self.offer_augments(seat);
            self.fuse_sets(seat);
        }
    }

    /// Picks left open when the shop closes are the first of each.
    fn settle_picks(&mut self, seat: usize) {
        if let Some(offer) = self.seat(seat).offer.clone() {
            if let Some(first) = offer.options.first() {
                let _refused = self.pick_augment(seat, first);
            }
            self.seat_mut(seat).offer = None;
        }
        while let Some(find) = self.seat(seat).finds.first() {
            let room = find.to == BgFindTo::Cast || self.seat(seat).hand.len() < BG_HAND_MAX;
            let first = find.options.first().filter(|_| room).map(|card| card.uid);
            self.settle_find(seat, first);
            self.fuse_sets(seat);
        }
    }

    /// `seat`'s shop closes and its warband stands as it will fight, in `BgSeat.fielded`.
    pub(super) fn close_shop(&mut self, seat: usize) {
        self.settle_picks(seat);
        self.fire(seat, BgTrigger::ShopEnd, None);
        self.fuse_sets(seat);
        self.settle_picks(seat);
        let kept: i32 = passives(self.content, self.seat(seat))
            .iter()
            .map(|passive| match passive {
                BgPassive::KeepGold { max } => *max,
                _ => 0,
            })
            .sum();
        let own = self.seat_mut(seat);
        own.next_gold += own.gold.min(kept);
        own.gold = 0;
        own.ready = false;
        let fielded = self.field(seat);
        let tribe = fielded_tribe(self.content, self.seat(seat));
        let own = self.seat_mut(seat);
        own.fielded = Some(fielded);
        own.next_combat.clear();
        own.tribe = tribe;
        own.rounds += i32::from(own.counts.by_person);
    }

    fn end_shop(&mut self) {
        for seat in self.living() {
            self.close_shop(seat);
        }
        self.state.fights = self.fight();
        self.state.phase = BgPhase::Combat;
    }

    /// The fights have been watched: their damage lands, the dead are placed, Traps go and the next round starts.
    fn end_combat(&mut self) {
        let fights = std::mem::take(&mut self.state.fights);
        for fight in &fights {
            let BgPair { a, b, ghost } = fight.pair;
            for (side, seat, foe) in [(0, a, b), (1, b, a)] {
                if (side == 1 && ghost) || !self.seat(seat).alive() {
                    continue;
                }
                let outcome = match (fight.result.winner, side) {
                    (Winner::Draw, _) => BgOutcome::Tied,
                    (Winner::P1, 0) | (Winner::P2, 1) => BgOutcome::Won,
                    _ => BgOutcome::Lost,
                };
                let round = self.state.round;
                let theirs = [&fight.input.p2, &fight.input.p1][side];
                let foe_units: Vec<String> = theirs
                    .units
                    .iter()
                    .filter_map(|unit| self.content.unit_of_def(&unit.card))
                    .map(|unit| unit.id.clone())
                    .collect();
                let own = self.seat_mut(seat);
                own.results.push(BgResult {
                    round,
                    foe: BgFoe {
                        seat: foe,
                        ghost: ghost && side == 0,
                    },
                    outcome,
                    damage: fight.damage,
                });
                own.foe_units = foe_units;
                own.streak = match outcome {
                    BgOutcome::Won => own.streak.max(0) + 1,
                    BgOutcome::Lost => own.streak.min(0) - 1,
                    BgOutcome::Tied => 0,
                };
                if outcome == BgOutcome::Lost {
                    let left = own.after(fight.damage);
                    own.armor = left.armor;
                    own.health = left.health;
                }
                for place in places() {
                    if let Some(card) = place.within(own) {
                        let place = place.number();
                        card.died = fight.fell[side].contains(&place);
                        card.attacked = fight.attacked[side].contains(&place);
                    }
                }
                own.fallen = fight.fell[side]
                    .iter()
                    .filter_map(|place| Place::numbered(*place)?.on(own))
                    .map(|card| card.uid)
                    .collect();
            }
        }
        self.place_the_dead();
        for fight in &fights {
            let BgPair { a, b, ghost } = fight.pair;
            for (side, seat) in [(0, a), (1, b)] {
                if (side == 1 && ghost) || !self.seat(seat).alive() {
                    continue;
                }
                self.pay_out(seat, &fight.gains[side]);
                let died: Vec<u32> = standing(self.content, self.seat(seat))
                    .filter(|card| card.died)
                    .map(|card| card.uid)
                    .collect();
                for uid in died {
                    self.last_words(seat, uid);
                }
                match self.seat(seat).results.last().map(|result| result.outcome) {
                    Some(BgOutcome::Won) => self.fire(seat, BgTrigger::Won, None),
                    Some(BgOutcome::Lost) => self.fire(seat, BgTrigger::Lost, None),
                    _ => {}
                }
                for (deaths, on) in [
                    (fight.deaths[side], BgTrigger::FriendDied),
                    (fight.deaths[1 - side], BgTrigger::EnemyDied),
                ] {
                    for _ in 0..deaths {
                        self.fire(seat, on, None);
                    }
                }
            }
        }
        for seat in self.living() {
            self.spend_traps(seat);
            let own = self.seat_mut(seat);
            for card in own.board.iter_mut().chain(&mut own.backrow).flatten() {
                card.dormant = (card.dormant - 1).max(0);
            }
        }
        if self.finish_if_decided() {
            return;
        }
        if self.state.round >= BG_ROUNDS_MAX {
            let ranked = self.ranked(self.living());
            for (place, seat) in ranked.into_iter().enumerate() {
                self.place(seat, place as i32 + 1);
            }
            self.state.phase = BgPhase::Over;
            return;
        }
        self.start_round();
    }

    /// BG5: a Trap is armed for one combat.
    fn spend_traps(&mut self, seat: usize) {
        let content = self.content;
        for slot in &mut self.seat_mut(seat).backrow {
            slot.take_if(|card| {
                content
                    .backrow
                    .get(&card.id)
                    .is_some_and(|entry| entry.kind == BgBackrowKind::Trap)
            });
        }
    }

    /// `seats` from best to worst: by Health, then by the tiers of the Units they fielded, then by the seed.
    fn ranked(&mut self, seats: Vec<usize>) -> Vec<usize> {
        let mut seats = self.rng(Stream::Places).shuffle(&seats);
        seats.sort_by_key(|seat| {
            let own = self.seat(*seat);
            let tiers: i32 = own
                .fielded
                .iter()
                .flat_map(|fielded| &fielded.warband.units)
                .filter_map(|unit| self.content.unit_of_def(&unit.card))
                .map(|unit| unit.tier)
                .sum();
            std::cmp::Reverse((own.health, tiers))
        });
        seats
    }

    fn place_the_dead(&mut self) {
        let living = self.living();
        let dead: Vec<usize> = living
            .iter()
            .copied()
            .filter(|seat| self.seat(*seat).health <= 0)
            .collect();
        if dead.is_empty() {
            return;
        }
        let first = living.len() - dead.len() + 1;
        for (index, seat) in self.ranked(dead).into_iter().enumerate() {
            self.place(seat, (first + index) as i32);
        }
    }

    fn place(&mut self, seat: usize, place: i32) {
        self.clear(seat);
        self.seat_mut(seat).place = Some(place);
    }

    /// One left, or none: the game is over and the last has the 1st place.
    fn finish_if_decided(&mut self) -> bool {
        let living = self.living();
        if living.len() > 1 {
            return false;
        }
        for seat in living {
            self.place(seat, 1);
        }
        self.state.phase = BgPhase::Over;
        true
    }

    /// Out at once, in the lowest place left. Its opponent this round fights the warband it leaves.
    fn concede(&mut self, seat: usize) {
        if self.state.phase == BgPhase::Shop {
            let fielded = self.field(seat);
            let tribe = fielded_tribe(self.content, self.seat(seat));
            let own = self.seat_mut(seat);
            (own.fielded, own.tribe) = (Some(fielded), tribe);
        } else if self.seat(seat).fielded.is_none() {
            self.seat_mut(seat).fielded = Some(BgFielded {
                tier: 1,
                ..BgFielded::default()
            });
        }
        let place = self.living().len() as i32;
        self.place(seat, place);
        if self.finish_if_decided() {
            self.state.fights.clear();
        }
    }

    /// BG10: the round's pairs. While everyone is alive a round robin, so everyone meets everyone before anyone
    /// twice; then the pairing that repeats the fewest recent opponents and ghosts, the seed choosing among equals.
    fn draw_pairs(&mut self) -> Vec<BgPair> {
        let living = self.living();
        if living.len() == self.state.seats.len() {
            return self.round_robin();
        }
        let last_out = self
            .state
            .seats
            .iter()
            .enumerate()
            .filter_map(|(seat, own)| own.place.map(|place| (place, seat)))
            .min()
            .map(|(_, seat)| seat);
        let mut pairings = Vec::new();
        matchings(&living, last_out, &mut Vec::new(), &mut pairings);
        let window = BG_REMATCH_ROUNDS
            .iter()
            .find(|(alive, _)| living.len() >= *alive)
            .map_or(0, |(_, rounds)| *rounds);
        // Each round back a rematch is worth less than all of a round's pairs together, so the latest opponent is
        // the last one met again when some rematch cannot be helped (six alive may split into two threes).
        let cost = |pairs: &Vec<BgPair>| -> usize {
            pairs
                .iter()
                .map(|pair| {
                    let mut back = self.seat(pair.a).results.iter().rev().take(window);
                    let ago = if pair.ghost {
                        back.next().filter(|result| result.foe.ghost).map(|_| 0)
                    } else {
                        back.position(|result| !result.foe.ghost && result.foe.seat == pair.b)
                    };
                    ago.map_or(0, |ago| BG_SEATS_MAX.pow((window - ago) as u32))
                })
                .sum()
        };
        let least = pairings.iter().map(cost).min();
        pairings.retain(|pairs| Some(cost(pairs)) == least);
        self.rng(Stream::Pairs)
            .pick(&pairings)
            .cloned()
            .unwrap_or_default()
    }

    /// The circle method over `BgState.order`. In an odd lobby nobody has left yet, so whoever sits the circle out
    /// fights a copy of a living player's warband: one it has met least lately.
    fn round_robin(&mut self) -> Vec<BgPair> {
        let mut circle: Vec<Option<usize>> = self.state.order.iter().copied().map(Some).collect();
        if circle.len() % 2 == 1 {
            circle.push(None);
        }
        let turns = (self.state.round as usize - 1) % (circle.len() - 1);
        circle[1..].rotate_right(turns);
        let mut pairs = Vec::new();
        for index in 0..circle.len() / 2 {
            match (circle[index], circle[circle.len() - 1 - index]) {
                (Some(a), Some(b)) => pairs.push(BgPair { a, b, ghost: false }),
                (Some(a), None) | (None, Some(a)) => {
                    let met = |other: usize| {
                        self.seat(a)
                            .results
                            .iter()
                            .rposition(|result| !result.foe.ghost && result.foe.seat == other)
                            .map_or(0, |at| at + 1)
                    };
                    let others: Vec<usize> = self.living().into_iter().filter(|other| *other != a).collect();
                    let longest = others.iter().map(|other| met(*other)).min();
                    let due: Vec<usize> = others
                        .into_iter()
                        .filter(|other| Some(met(*other)) == longest)
                        .collect();
                    if let Some(b) = self.rng(Stream::Pairs).pick(&due).copied() {
                        pairs.push(BgPair { a, b, ghost: true });
                    }
                }
                (None, None) => {}
            }
        }
        pairs
    }
}

/// The tribe `own` fielded most of as a shop closes or is conceded: All when every Unit it fields, in either row, is
/// effectively All, else what `most_fielded` says first, never All (R9946000, R9948000).
fn fielded_tribe(content: &BgContent, own: &BgSeat) -> Option<BgTribe> {
    let mut fielded = standing(content, own).peekable();
    let all = fielded.peek().is_some()
        && fielded.all(|card| {
            let tribes = tribes_of(content, own, card);
            BG_TRIBES.iter().all(|tribe| tribes.contains(tribe))
        });
    if all {
        return Some(BgTribe::All);
    }
    most_fielded(content, own).first().copied()
}

/// Every way to pair `seats` off, one of them against `ghost` when they are odd.
fn matchings(seats: &[usize], ghost: Option<usize>, made: &mut Vec<BgPair>, out: &mut Vec<Vec<BgPair>>) {
    let Some((&a, rest)) = seats.split_first() else {
        out.push(made.clone());
        return;
    };
    if seats.len() % 2 == 1
        && let Some(b) = ghost
    {
        made.push(BgPair { a, b, ghost: true });
        matchings(rest, None, made, out);
        made.pop();
    }
    for (index, &b) in rest.iter().enumerate() {
        let left: Vec<usize> = rest
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != index)
            .map(|(_, seat)| *seat)
            .collect();
        made.push(BgPair { a, b, ghost: false });
        matchings(&left, ghost, made, out);
        made.pop();
    }
}
