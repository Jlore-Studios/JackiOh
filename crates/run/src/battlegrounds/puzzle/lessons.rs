//! R9972002: what makes a puzzle one. The plays a player tries first miss, and the answer needs something worth
//! learning, which is proven by taking it away from the warband it ends in.

use std::collections::BTreeSet;

use jackioh_engine::config::PERCENT;
use jackioh_engine::wire::{KeywordKind, Winner, has_keyword};
use serde::{Deserialize, Serialize};

use super::super::bot::chosen;
use super::super::combat::{CombatResult, Warband};
use super::super::content::{BgContent, keyword_named};
use super::super::rules::{Place, card_of, keywords_of, name_of, place_of, standing};
use super::super::shop::{price_of, sale_of, stats_of};
use super::super::{BgAction, BgCard, BgSeat, BgUnit, bg_view};
use super::solve::{Bout, Held, plays};
use super::{BgPuzzle, SOLVER, Turn, judged_under};
use crate::config::{
    BG_BOT_NOISE, BG_BOT_SHOP_BUDGET, BG_BOT_TASTE_TRIBE, BG_LANES, BG_PUZZLE_LANES_PERCENT,
};

/// What an answer cannot do without.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BgLessonKind {
    /// The same actions with two of them changed round.
    Order,
    /// The same warband with two of its Units changed round.
    Lanes,
    Triple,
    Sale,
    Taunt,
    Backrow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgPuzzleLesson {
    pub kind: BgLessonKind,
    /// A sentence that is true of this puzzle.
    pub why: String,
}

/// The Units left of a fight won, 0 of any other.
pub(super) fn units_left(result: &CombatResult) -> usize {
    if result.winner == Winner::P1 {
        result.survivors.p1.len()
    } else {
        0
    }
}

/// A puzzle to be won with `least` Units left or more, as its candidates are tried.
pub(super) struct Trial<'t, 'c> {
    pub(super) content: &'c BgContent,
    /// The position as it opens.
    pub(super) start: &'t Turn<'c>,
    pub(super) bout: &'t mut Bout<'c>,
    pub(super) least: usize,
}

impl<'c> Trial<'_, 'c> {
    fn closed(&self, log: &[BgAction]) -> Option<Turn<'c>> {
        closed(self.start, log)
    }

    /// Whether `ours` misses the goal.
    fn misses(&mut self, ours: &Warband) -> bool {
        self.bout.least(ours, self.least, u64::MAX, units_left) == Held::Missed
    }

    /// Whether `log` meets the goal, or might.
    fn may_solve(&mut self, log: &[BgAction]) -> bool {
        self.closed(log)
            .is_some_and(|turn| !self.misses(&turn.fielded().p1))
    }

    /// The strongest Units of the shop that `gold` buys, every one of a tie.
    fn strongest(&self, gold: i32) -> Vec<&BgCard> {
        let own = &self.start.state.seats[SOLVER];
        let bought = own.shop.units.iter();
        let bought: Vec<&BgCard> = bought
            .filter(|card| price_of(self.content, own, card) <= gold)
            .collect();
        let most = bought.iter().map(|card| self.strength(card)).max();
        bought
            .into_iter()
            .filter(|card| Some(self.strength(card)) == most)
            .collect()
    }

    fn strength(&self, card: &BgCard) -> i32 {
        let (attack, health) = stats_of(self.content, &self.start.state.seats[SOLVER], card);
        attack + health
    }

    /// Buying the strongest Unit and playing it wherever it goes, the weakest sold first when every lane is taken.
    pub(super) fn strongest_bought(&self) -> Vec<Vec<BgAction>> {
        let own = &self.start.state.seats[SOLVER];
        let mut gold = own.gold;
        let mut before = Vec::new();
        if own.board.iter().all(Option::is_some) {
            let weakest = own.board.iter().flatten().min_by_key(|card| self.strength(card));
            before.extend(weakest.map(|card| BgAction::Sell { uid: card.uid }));
            gold += weakest.map_or(0, |card| sale_of(self.content, own, card));
        }
        let mut logs = Vec::new();
        for card in self.strongest(gold) {
            let mut log = before.clone();
            log.push(BgAction::Buy { uid: card.uid });
            let mut turn = self.start.clone();
            if turn.play(&log).is_err() {
                continue;
            }
            let own = &turn.state.seats[SOLVER];
            // A copy that completes a set has become another card.
            let bought = |held: &&BgCard| held.uid == card.uid || held.find_tier.is_some();
            for card in own.hand.iter().filter(bought) {
                let plays = plays(self.content, own, card).into_iter();
                logs.extend(plays.map(|play| log.iter().cloned().chain([play]).collect()));
            }
            logs.push(log);
        }
        logs
    }

    /// Whether a play that a player tries first meets the goal: no move at all, the strongest Unit bought, and with
    /// `bot` the strongest bot's own turn.
    pub(super) fn is_obvious(&mut self, bot: bool) -> bool {
        let mut plays = vec![Vec::new()];
        plays.extend(self.strongest_bought());
        if bot {
            plays.push(bots_turn(self.start));
        }
        plays.iter().any(|log| self.may_solve(log))
    }

    /// What the answers `logs`, one for each warband, all teach, told of the first. `sold`: no answer as short does
    /// without a sale.
    pub(super) fn lessons(&mut self, logs: &[Vec<BgAction>], sold: bool) -> Vec<BgPuzzleLesson> {
        let mut taught: Vec<BgPuzzleLesson> = Vec::new();
        for (at, log) in logs.iter().enumerate() {
            let of_it = self.lessons_of(log, sold);
            if at == 0 {
                taught = of_it;
            } else {
                taught.retain(|lesson| of_it.iter().any(|other| other.kind == lesson.kind));
            }
            if taught.is_empty() {
                break;
            }
        }
        taught
    }

    fn lessons_of(&mut self, log: &[BgAction], sold: bool) -> Vec<BgPuzzleLesson> {
        let Some(end) = self.closed(log) else {
            return Vec::new();
        };
        let found = [
            (BgLessonKind::Order, self.order(log, &end)),
            (BgLessonKind::Lanes, self.lanes(&end)),
            (BgLessonKind::Triple, self.triple(log, &end)),
            (BgLessonKind::Sale, self.sale(log).filter(|_| sold)),
            (BgLessonKind::Taunt, self.taunt(&end)),
            (BgLessonKind::Backrow, self.backrow(&end)),
        ];
        let told = found.into_iter();
        told.filter_map(|(kind, why)| Some(BgPuzzleLesson { kind, why: why? }))
            .collect()
    }

    /// Two actions that, changed round, field the same cards in the same places and miss.
    fn order(&mut self, log: &[BgAction], end: &Turn<'c>) -> Option<String> {
        let cards = |own: &BgSeat| -> Vec<Option<(String, bool)>> {
            let rows = own.board.iter().chain(&own.backrow);
            rows.map(|card| card.as_ref().map(|card| (card.id.clone(), card.radiant)))
                .collect()
        };
        let stands = cards(&end.state.seats[SOLVER]);
        for first in 0..log.len() {
            for then in first + 1..log.len() {
                let mut other = log.to_vec();
                other.swap(first, then);
                let Some(turn) = self.closed(&other) else {
                    continue;
                };
                if cards(&turn.state.seats[SOLVER]) == stands && self.misses(&turn.fielded().p1) {
                    let told = told(self.start, self.content, log);
                    return Some(format!(
                        "Order: \"{}\" comes before \"{}\". With those two swapped the same cards miss.",
                        told[first], told[then]
                    ));
                }
            }
        }
        None
    }

    /// Two Units that must not change places, when most pairs may not.
    fn lanes(&mut self, end: &Turn<'c>) -> Option<String> {
        let own = &end.state.seats[SOLVER];
        let units: Vec<u32> = standing(self.content, own).map(|card| card.uid).collect();
        let ours = end.fielded().p1;
        let (mut tried, mut missed) = (0, Vec::new());
        for (at, one) in units.iter().enumerate() {
            for other in &units[at + 1..] {
                let (Some(here), Some(there)) = (place_of(own, *one), place_of(own, *other)) else {
                    continue;
                };
                if here.behind != there.behind {
                    continue;
                }
                let mut turn = end.clone();
                let swapped = turn.step(|table| {
                    let own = table.seat_mut(SOLVER);
                    let card = here.within(own).take();
                    let card = std::mem::replace(there.within(own), card);
                    *here.within(own) = card;
                    let fielded = table.field(SOLVER);
                    table.seat_mut(SOLVER).fielded = Some(fielded);
                    Ok(())
                });
                let theirs = turn.fielded().p1;
                if swapped.is_err() || theirs == ours {
                    continue;
                }
                tried += 1;
                if self.misses(&theirs) {
                    missed.push((*one, *other));
                }
            }
        }
        let (one, other) = missed.first()?;
        let most = missed.len() * PERCENT as usize >= tried * BG_PUZZLE_LANES_PERCENT;
        most.then(|| {
            let ways = if tried == 1 {
                String::new()
            } else {
                format!(" So do {} of the {tried} such swaps.", missed.len())
            };
            format!(
                "Lanes: with {} and {} swapped the same warband misses.{ways}",
                self.named(own, *one),
                self.named(own, *other)
            )
        })
    }

    fn named(&self, own: &BgSeat, uid: u32) -> String {
        card_of(own, uid).map_or(String::new(), |card| pointed(self.content, own, card))
    }

    /// A Radiant copy fused and fielded in this turn. The warband has it, so every line to the warband does.
    fn triple(&self, log: &[BgAction], end: &Turn<'c>) -> Option<String> {
        let mut turn = self.start.clone();
        let before: BTreeSet<u32> = turn.state.seats[SOLVER].cards().map(|card| card.uid).collect();
        let mut fused = Vec::new();
        for action in log {
            turn.play(std::slice::from_ref(action)).ok()?;
            let hand = &turn.state.seats[SOLVER].hand;
            let new = hand
                .iter()
                .filter(|card| card.find_tier.is_some() && !before.contains(&card.uid));
            fused.extend(new.map(|card| card.uid));
        }
        let own = &end.state.seats[SOLVER];
        let made = fused.into_iter().find(|uid| place_of(own, *uid).is_some())?;
        let name = name_of(self.content, &card_of(own, made)?.id);
        Some(format!(
            "Triple: the answer fuses copies of {name} and fields the Radiant one."
        ))
    }

    /// The first Unit the answer sells.
    fn sale(&self, log: &[BgAction]) -> Option<String> {
        let mut turn = self.start.clone();
        for action in log {
            if let BgAction::Sell { uid } = action {
                let own = &turn.state.seats[SOLVER];
                let card = card_of(own, *uid)?;
                if self.content.units.contains_key(&card.id) {
                    let name = pointed(self.content, own, card);
                    return Some(format!(
                        "Sale: no answer as short does without selling a Unit, here {name}."
                    ));
                }
            }
            turn.play(std::slice::from_ref(action)).ok()?;
        }
        None
    }

    /// A Unit that came with its Taunt in this turn, and is not enough without it.
    fn taunt(&mut self, end: &Turn<'c>) -> Option<String> {
        let own = &end.state.seats[SOLVER];
        let before = &self.start.state.seats[SOLVER];
        let taunts = |card: &BgCard| has_keyword(&keywords_of(self.content, card), KeywordKind::Taunt);
        let had: Vec<u32> = standing(self.content, before)
            .filter(|card| taunts(card))
            .map(|card| card.uid)
            .collect();
        let new: Vec<BgCard> = standing(self.content, own)
            .filter(|card| taunts(card) && !had.contains(&card.uid))
            .cloned()
            .collect();
        for card in new {
            let place = place_of(own, card.uid)?;
            let unit = &self.content.units[&card.id];
            let printed = has_keyword(&unit.keywords, KeywordKind::Taunt)
                || has_keyword(&unit.radiant_keywords, KeywordKind::Taunt);
            if printed && !card.vanilla && !is_all_keywords(unit, card.radiant) {
                // To take its Taunt would take the rest of its text too.
                continue;
            }
            let mut ours = end.fielded().p1;
            let mut lane = ours.units.iter_mut();
            let Some(stood) = lane.find(|unit| {
                unit.backrow == place.behind && unit.lane as usize == place.at + 1 && !unit.stack
            }) else {
                continue;
            };
            if printed && !card.vanilla {
                stood.vanilla = true;
                stood.keywords = keywords_of(self.content, &card);
            }
            stood
                .keywords
                .retain(|keyword| keyword.kind() != KeywordKind::Taunt);
            if self.misses(&ours) {
                return Some(format!(
                    "Taunt: {} without its Taunt misses.",
                    pointed(self.content, own, &card)
                ));
            }
        }
        None
    }

    /// A backrow card set in this turn that the warband is not enough without.
    fn backrow(&mut self, end: &Turn<'c>) -> Option<String> {
        let own = &end.state.seats[SOLVER];
        let before = &self.start.state.seats[SOLVER];
        for at in 0..BG_LANES {
            let place = Place { behind: true, at };
            let Some(card) = place
                .on(own)
                .filter(|card| self.content.backrow.contains_key(&card.id))
            else {
                continue;
            };
            if place_of(before, card.uid).is_some() {
                continue;
            }
            let mut ours = end.fielded().p1;
            ours.backrow.retain(|set| set.lane as usize != at + 1);
            if self.misses(&ours) {
                return Some(format!(
                    "Backrow: without {} the same warband misses.",
                    title(self.content, card)
                ));
            }
        }
        None
    }

    /// Why this is a puzzle, in sentences: what misses, then what it teaches.
    pub(super) fn why(&self, bot: bool, lessons: &[BgPuzzleLesson]) -> String {
        let own = &self.start.state.seats[SOLVER];
        let mut names: Vec<String> = Vec::new();
        for card in self.strongest(own.gold) {
            let name = title(self.content, card);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let gold = own.gold;
        let mut told = match names.as_slice() {
            [] => vec![format!("The {gold} gold buys no Unit as the shop opens.")],
            [one] => vec![format!(
                "The strongest Unit {gold} gold buys is {one}, and buying it alone misses."
            )],
            _ => vec![format!(
                "The strongest Units {gold} gold buys are {}, and buying any one of them alone misses.",
                names.join(" and ")
            )],
        };
        if bot {
            told.push("The strongest bot's turn misses too.".into());
        }
        told.extend(lessons.iter().map(|lesson| lesson.why.clone()));
        told.join(" ")
    }
}

/// The turn after `log`, its shop closed; `None` when the rules refuse it.
pub(super) fn closed<'c>(start: &Turn<'c>, log: &[BgAction]) -> Option<Turn<'c>> {
    let mut turn = start.clone();
    turn.play(log).ok()?;
    turn.step(|table| {
        table.close_shop(SOLVER);
        Ok(())
    })
    .ok()?;
    Some(turn)
}

/// What the strongest bot does with the turn.
pub(super) fn bots_turn(start: &Turn<'_>) -> Vec<BgAction> {
    let mut turn = start.clone();
    let mut log = Vec::new();
    while log.len() < BG_BOT_SHOP_BUDGET as usize {
        let view = bg_view(&turn.state, turn.content, SOLVER);
        let action = chosen(&view, turn.content, BG_BOT_NOISE.len(), BG_BOT_TASTE_TRIBE);
        let Some(action) = action.filter(super::is_a_move) else {
            break;
        };
        if turn.step(|table| table.act(SOLVER, &action)).is_err() {
            break;
        }
        log.push(action);
    }
    log
}

/// Whether the words of `unit`'s face are keywords and no more.
fn is_all_keywords(unit: &BgUnit, radiant: bool) -> bool {
    let mut parts = unit.text_of(radiant).lines().flat_map(|line| line.split(", "));
    parts.all(|part| keyword_named(part).is_some())
}

/// A card's name, a Radiant one told apart.
fn title(content: &BgContent, card: &BgCard) -> String {
    let name = name_of(content, &card.id);
    if card.radiant {
        format!("Radiant {name}")
    } else {
        name.to_string()
    }
}

/// The title of `card` of `own`, with its place when a card beside it on the table has the same one.
fn pointed(content: &BgContent, own: &BgSeat, card: &BgCard) -> String {
    let name = title(content, card);
    let mut fielded = own.board.iter().chain(&own.backrow).flatten();
    let twin = fielded.any(|other| other.uid != card.uid && title(content, other) == name);
    match place_of(own, card.uid).filter(|_| twin) {
        Some(place) if place.behind => format!("{name} in backrow slot {}", place.at + 1),
        Some(place) => format!("{name} in lane {}", place.at + 1),
        None => name,
    }
}

/// Each action of `log` in words. One the rules refuse, and all after it, are left out.
pub(super) fn told(start: &Turn<'_>, content: &BgContent, log: &[BgAction]) -> Vec<String> {
    let mut turn = start.clone();
    let mut out = Vec::new();
    for action in log {
        let own = &turn.state.seats[SOLVER];
        let named = |uid: &u32| {
            own.cards()
                .find(|card| card.uid == *uid)
                .map(|card| pointed(content, own, card))
        };
        let named = |uid: &u32| named(uid).unwrap_or_default();
        let onto =
            |target: &Option<u32>| target.map_or(String::new(), |uid| format!(", aimed at {}", named(&uid)));
        let is_unit = |uid: &u32| {
            let mut cards = own.cards();
            cards.any(|card| card.uid == *uid && content.units.contains_key(&card.id))
        };
        let lane_of = |uid: &u32, lane: i32| match Place::numbered(lane) {
            Some(place) if place.behind => format!("backrow slot {}", place.at + 1),
            _ if !is_unit(uid) => format!("backrow slot {lane}"),
            _ => format!("lane {lane}"),
        };
        let words = match action {
            BgAction::Buy { uid } => format!("Buy {}", named(uid)),
            BgAction::Play { uid, lane, target } => match lane {
                Some(lane) => format!("Play {} on {}{}", named(uid), lane_of(uid, *lane), onto(target)),
                None => format!("Cast {}{}", named(uid), onto(target)),
            },
            BgAction::Sell { uid } => format!("Sell {}", named(uid)),
            BgAction::Move { uid, lane } => format!("Move {} to {}", named(uid), lane_of(uid, *lane)),
            BgAction::Refresh { .. } => "Refresh".into(),
            BgAction::TierUp { tier } => format!("Go up to Tier {tier}"),
            BgAction::HeroPower { target, .. } => {
                let hero = own.hero.as_ref().and_then(|hero| content.heroes.get(hero));
                let power = hero.map_or("the hero power", |hero| hero.power.name.as_str());
                format!("Use {power}{}", onto(target))
            }
            BgAction::PickFind { uid } => format!("Pick {}", named(uid)),
            _ => String::new(),
        };
        if turn.play(std::slice::from_ref(action)).is_err() {
            break;
        }
        out.push(words);
    }
    out
}

/// `log` in words, an action each, or why `puzzle` does not take it.
pub fn bg_puzzle_told(
    puzzle: &BgPuzzle,
    log: &[BgAction],
    content: &BgContent,
) -> Result<Vec<String>, String> {
    judged_under(puzzle, content, || {
        let start = Turn::open(puzzle, content)?;
        start.clone().play(log)?;
        Ok(told(&start, content, log))
    })
}
