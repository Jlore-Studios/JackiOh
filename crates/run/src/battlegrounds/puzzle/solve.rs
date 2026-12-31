//! R9972000: the solver. It walks a position's shop turn in layers, one action each, and fights the enemy with every
//! warband a layer ends in, so the first layer that holds an answer is the shortest there is.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_engine::wire::Winner;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::super::combat::{CombatInput, CombatResult, Warband, run_combat};
use super::super::content::{BgContent, BgPassive, BgTrigger};
use super::super::fights::numbers_of;
use super::super::rules::{Place, Source, Table, place_of, places, targets_of};
use super::super::shop::{passives, power_refusal, price_of, refresh_price, sells, slots_at, tier_up_price};
use super::super::{BgAction, BgCard, BgSeat};
use super::judge::{Stakes, broken};
use super::{BgPuzzle, BgPuzzleGoal, SOLVER, Turn, judged_under};
use crate::config::{
    BG_HAND_MAX, BG_LANES, BG_PUZZLE_ANSWERS_SHOWN, BG_PUZZLE_SOLVE_FIGHTS, BG_PUZZLE_SOLVE_MOVES,
    BG_PUZZLE_SOLVE_STEPS,
};

/// What a search may take: counts, never a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgSolveBudget {
    /// The longest answer looked for.
    pub moves: usize,
    /// Actions tried.
    pub steps: u64,
    pub fights: u64,
}

impl Default for BgSolveBudget {
    fn default() -> BgSolveBudget {
        BgSolveBudget {
            moves: BG_PUZZLE_SOLVE_MOVES,
            steps: BG_PUZZLE_SOLVE_STEPS,
            fights: BG_PUZZLE_SOLVE_FIGHTS,
        }
    }
}

/// What ended a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BgSolveEnd {
    /// It found the shortest answers, all of them.
    Solved,
    /// It walked the whole turn: there is no answer.
    NoAnswer,
    /// Every line of `BgSolveBudget::moves` was tried, and the turn was not all walked.
    Moves,
    Steps,
    Fights,
}

/// One warband that answers a puzzle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgSolveAnswer {
    pub log: Vec<BgAction>,
    /// The arrangements of it over the lanes, this one among them, that answer it as soon.
    pub arrangements: usize,
}

/// What a search found, and no more than it walked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgSolveReport {
    pub goal: BgPuzzleGoal,
    pub end: BgSolveEnd,
    /// Every line of so many moves was tried, and its warband fought.
    pub walked: usize,
    /// The answers' moves: none shorter exists.
    pub moves: Option<usize>,
    /// The different warbands that answer it in so many moves, all of them once `end` is `Solved`.
    pub warbands: usize,
    /// The first `BG_PUZZLE_ANSWERS_SHOWN` of them.
    pub answers: Vec<BgSolveAnswer>,
    pub states: usize,
    pub steps: u64,
    pub fights: u64,
}

/// A warband the turn can end in.
pub(super) struct Ending {
    pub(super) warband: Warband,
    /// It did what the goal forbids.
    broken: bool,
    /// The hero as the fight finds it.
    hero: BgSeat,
    /// Some line of so many moves comes to it without selling a Unit.
    pub(super) unsold: bool,
    node: usize,
}

struct Node {
    before: usize,
    action: BgAction,
}

/// The solver's side of a position, layer by layer. It never asks who the enemy is, so one walk serves them all.
pub(super) struct Walk<'c> {
    content: &'c BgContent,
    goal: BgPuzzleGoal,
    tier: i32,
    /// One for each state but the first, which is 0.
    nodes: Vec<Node>,
    frontier: Vec<(usize, Turn<'c>)>,
    /// The states met, and by each ending met its place among all; without it every line is walked by itself.
    met: Option<(BTreeSet<String>, BTreeMap<String, usize>)>,
    /// The endings of the layers before.
    ended: usize,
    pub(super) steps: u64,
    /// The steps ran out within the last layer.
    pub(super) cut: bool,
    begun: bool,
}

impl<'c> Walk<'c> {
    pub(super) fn new(turn: &Turn<'c>, goal: BgPuzzleGoal) -> Walk<'c> {
        Walk {
            content: turn.content,
            goal,
            tier: turn.state.seats[SOLVER].tier,
            nodes: Vec::new(),
            frontier: vec![(0, turn.alone())],
            met: Some((BTreeSet::new(), BTreeMap::new())),
            ended: 0,
            steps: 0,
            cut: false,
            begun: false,
        }
    }

    /// A walk that merges nothing, which the key is held against.
    #[cfg(test)]
    pub(super) fn unmerged(turn: &Turn<'c>, goal: BgPuzzleGoal) -> Walk<'c> {
        Walk {
            met: None,
            ..Walk::new(turn, goal)
        }
    }

    pub(super) fn is_over(&self) -> bool {
        self.frontier.is_empty()
    }

    /// Whether the next layer would likely take the steps past `most`, by what a state has taken so far.
    pub(super) fn outgrows(&self, most: u64) -> bool {
        let walked = (self.states() - self.frontier.len()).max(1) as u64;
        self.steps + self.frontier.len() as u64 * self.steps / walked > most
    }

    pub(super) fn states(&self) -> usize {
        self.nodes.len() + 1
    }

    /// The next layer's endings, the ones no layer before had. The first call gives the turn's end as it stands.
    pub(super) fn deepen(&mut self, most: u64) -> Vec<Ending> {
        let mut endings = Vec::new();
        if !self.begun {
            self.begun = true;
            let (node, start) = &self.frontier[0];
            if let Some((states, _)) = &mut self.met {
                states.insert(key_of(self.content, start));
            }
            let ending = self.ending(*node, start);
            self.end_in(ending, &mut endings);
            self.ended = endings.len();
            return endings;
        }
        let mut next = Vec::new();
        for (node, turn) in std::mem::take(&mut self.frontier) {
            for action in moves(self.content, &turn) {
                if self.steps >= most {
                    self.cut = true;
                    return endings;
                }
                self.steps += 1;
                let Ok((_, after)) = turn.after(|table| table.act(SOLVER, &action)) else {
                    continue;
                };
                if let Some((states, _)) = &mut self.met
                    && !states.insert(key_of(self.content, &after))
                {
                    continue;
                }
                self.nodes.push(Node { before: node, action });
                let node = self.nodes.len();
                let ending = self.ending(node, &after);
                self.end_in(ending, &mut endings);
                next.push((node, after));
            }
        }
        self.frontier = next;
        self.ended += endings.len();
        endings
    }

    fn ending(&self, node: usize, turn: &Turn<'c>) -> Option<Ending> {
        let close = |table: &mut Table<'_>| {
            table.close_shop(SOLVER);
            Ok(())
        };
        let (_, mut closed) = turn.after(close).ok()?;
        let own = &mut closed.state.seats[SOLVER];
        let warband = own.fielded.take().unwrap_or_default().warband;
        Some(Ending {
            warband,
            broken: broken(self.goal, self.tier, own).is_some(),
            hero: BgSeat {
                health: own.health,
                armor: own.armor,
                ..BgSeat::default()
            },
            unsold: own.counts.units_sold == 0,
            node,
        })
    }

    /// Adds `ending` to its layer's `endings`, once whatever leads to it.
    fn end_in(&mut self, ending: Option<Ending>, endings: &mut Vec<Ending>) {
        let Some(ending) = ending else {
            return;
        };
        if let Some((_, met)) = &mut self.met {
            let survives = matches!(self.goal, BgPuzzleGoal::Survive);
            let hero = survives.then_some((ending.hero.health, ending.hero.armor));
            let key = json!([ending.warband, ending.broken, hero]).to_string();
            let place = *met.entry(key).or_insert(self.ended + endings.len());
            if place < self.ended {
                return;
            }
            if let Some(same) = endings.get_mut(place - self.ended) {
                same.unsold |= ending.unsold;
                return;
            }
        }
        endings.push(ending);
    }

    pub(super) fn log_of(&self, ending: &Ending) -> Vec<BgAction> {
        let mut log = Vec::new();
        let mut at = ending.node;
        while at > 0 {
            let node = &self.nodes[at - 1];
            log.push(node.action.clone());
            at = node.before;
        }
        log.reverse();
        log
    }
}

/// What the rules read of a turn, and nothing else: not which copy a card is, nor what a statistic counts.
fn key_of(content: &BgContent, turn: &Turn<'_>) -> String {
    let mut own = turn.state.seats[SOLVER].clone();
    own.next_uid = 0;
    own.seen.clear();
    own.counts.actions = 0;
    let finds = own.finds.iter_mut().flat_map(|find| &mut find.options);
    let shown = own.shop.units.iter_mut().chain(&mut own.shop.spell);
    let rows = own.board.iter_mut().chain(&mut own.backrow).flatten();
    let cards = finds.chain(shown).chain(&mut own.shop.backrow).chain(rows);
    for card in cards.chain(&mut own.hand) {
        card.uid = 0;
    }
    if !passives(content, &own).contains(&BgPassive::Bunk) {
        // Nothing else reads the hand's order but among copies of one Unit, which this keeps.
        own.hand.sort_by(|a, b| a.id.cmp(&b.id));
    }
    let finds: Vec<i32> = turn.fixed.finds.iter().map(|find| find.tier).collect();
    json!([own, turn.fixed.refreshes.len(), finds]).to_string()
}

/// Every move the turn may have now, some the rules refuse among them.
pub(super) fn moves(content: &BgContent, turn: &Turn<'_>) -> Vec<BgAction> {
    let own = &turn.state.seats[SOLVER];
    let round = turn.state.round;
    let mut out = Vec::new();
    if let Some(find) = own.finds.first() {
        out.extend(
            find.options
                .iter()
                .map(|card| BgAction::PickFind { uid: card.uid }),
        );
    }
    if own.hand.len() < BG_HAND_MAX {
        let shown = own
            .shop
            .units
            .iter()
            .chain(&own.shop.spell)
            .chain(&own.shop.backrow);
        let priced = shown.filter(|card| price_of(content, own, card) <= own.gold);
        out.extend(priced.map(|card| BgAction::Buy { uid: card.uid }));
    }
    out.extend(own.hand.iter().flat_map(|card| plays(content, own, card)));
    let fielded = || places().filter_map(|place| place.on(own));
    let held = own.hand.iter().chain(fielded());
    out.extend(
        held.filter(|card| sells(content, card))
            .map(|card| BgAction::Sell { uid: card.uid }),
    );
    for card in fielded() {
        out.extend(shifts(content, own, card));
    }
    if turn.fixed.refreshes.front().is_some() && refresh_price(content, own) <= own.gold {
        out.push(BgAction::Refresh { round });
    }
    if tier_up_price(content, own).is_some_and(|price| price <= own.gold) {
        out.push(BgAction::TierUp { tier: own.tier + 1 });
    }
    if power_refusal(content, own, round).is_none() {
        let aims = aims(targets_of(content, own, &Source::Power, BgTrigger::Power));
        out.extend(
            aims.into_iter()
                .map(|target| BgAction::HeroPower { round, target }),
        );
    }
    out
}

fn aims(targets: Option<Vec<u32>>) -> Vec<Option<u32>> {
    match targets {
        Some(targets) if !targets.is_empty() => targets.into_iter().map(Some).collect(),
        _ => vec![None],
    }
}

/// Every way to play a card of the hand.
pub(super) fn plays(content: &BgContent, own: &BgSeat, card: &BgCard) -> Vec<BgAction> {
    let uid = card.uid;
    if content.spells.contains_key(&card.id) {
        let source = Source::Spell(card.id.clone());
        let aims = aims(targets_of(content, own, &source, BgTrigger::Cast));
        let cast = |target| BgAction::Play {
            uid,
            lane: None,
            target,
        };
        return aims.into_iter().map(cast).collect();
    }
    let aims = if content.units.contains_key(&card.id) {
        aims(targets_of(content, own, &Source::Unit(uid), BgTrigger::Cry))
    } else {
        vec![None]
    };
    let lanes = (1..=lanes_of(content, own, card)).map(Some);
    lanes
        .flat_map(|lane| aims.iter().map(move |target| (lane, *target)))
        .map(|(lane, target)| BgAction::Play { uid, lane, target })
        .collect()
}

/// The last lane `card` could be put on: `BgAction` numbers a Unit's backrow slots after the lanes.
fn lanes_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> i32 {
    let open = slots_at(own.tier);
    let last = if content.units.contains_key(&card.id) {
        BG_LANES + open
    } else {
        open
    };
    last as i32
}

/// The moves of a fielded card: two that change places are one move.
fn shifts(content: &BgContent, own: &BgSeat, card: &BgCard) -> Vec<BgAction> {
    let is_unit = content.units.contains_key(&card.id);
    let Some(from) = place_of(own, card.uid) else {
        return Vec::new();
    };
    (1..=lanes_of(content, own, card))
        .filter(|lane| {
            let to = Place::numbered(*lane).map(|to| Place {
                behind: to.behind || !is_unit,
                ..to
            });
            to.is_some_and(|to| {
                to != from
                    && to.on(own).is_none_or(|there| {
                        there.uid > card.uid || content.units.contains_key(&there.id) != is_unit
                    })
            })
        })
        .map(|lane| BgAction::Move { uid: card.uid, lane })
        .collect()
}

/// What a warband came to over the seeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Held {
    /// It reached the bar in every fight, and so much at least in each.
    Always(usize),
    Missed,
    /// The fights ran out.
    Cut,
}

/// One enemy, and the fights with it.
pub(super) struct Bout<'c> {
    content: &'c BgContent,
    theirs: Warband,
    seeds: Vec<String>,
    /// The seed that last turned a warband down, which likely turns down the next.
    first: usize,
    pub(super) fights: u64,
}

impl<'c> Bout<'c> {
    pub(super) fn new(content: &'c BgContent, theirs: Warband, seeds: &[String]) -> Bout<'c> {
        Bout {
            content,
            theirs,
            seeds: seeds.to_vec(),
            first: 0,
            fights: 0,
        }
    }

    fn against(&self, ours: &Warband) -> CombatInput {
        CombatInput {
            seed: String::new(),
            numbers: numbers_of(self.content, [ours, &self.theirs]),
            p1: ours.clone(),
            p2: self.theirs.clone(),
        }
    }

    /// The fights `ours` wins of the first `of`.
    pub(super) fn wins(&mut self, ours: &Warband, of: usize) -> usize {
        let mut input = self.against(ours);
        let seeds = self.seeds.iter().take(of);
        let won = seeds.filter(|seed| {
            self.fights += 1;
            input.seed.clone_from(seed);
            run_combat(&input).is_ok_and(|result| result.winner == Winner::P1)
        });
        won.count()
    }

    /// The least `score` of `ours` over the seeds, looked at no further than the first below `bar`.
    pub(super) fn least(
        &mut self,
        ours: &Warband,
        bar: usize,
        most: u64,
        score: impl Fn(&CombatResult) -> usize,
    ) -> Held {
        let mut input = self.against(ours);
        let others = (0..self.seeds.len()).filter(|at| *at != self.first);
        let order: Vec<usize> = std::iter::once(self.first).chain(others).collect();
        let mut least = usize::MAX;
        for at in order {
            if self.fights >= most {
                return Held::Cut;
            }
            self.fights += 1;
            input.seed.clone_from(&self.seeds[at]);
            // A warband the engine will not start gets no verdict, so it is no answer.
            let reached = run_combat(&input).map_or(0, |result| score(&result));
            if reached < bar {
                self.first = at;
                return Held::Missed;
            }
            least = least.min(reached);
        }
        Held::Always(least)
    }
}

/// A warband whatever lanes its cards stand on.
pub(super) fn apart_from_lanes(warband: &Warband) -> String {
    let mut warband = warband.clone();
    for unit in &mut warband.units {
        unit.lane = 0;
    }
    for card in &mut warband.backrow {
        card.lane = 0;
    }
    let sorted = |mut cards: Vec<String>| {
        cards.sort();
        cards
    };
    let units = sorted(warband.units.iter().map(|unit| json!(unit).to_string()).collect());
    let backrow = sorted(
        warband
            .backrow
            .iter()
            .map(|card| json!(card).to_string())
            .collect(),
    );
    warband.units.clear();
    warband.backrow.clear();
    json!([units, backrow, warband]).to_string()
}

/// The different warbands among `found`, the first of each with how many arrangements of it there are.
pub(super) fn told_apart<'e>(found: impl Iterator<Item = &'e Ending>) -> Vec<(&'e Ending, usize)> {
    let mut names: Vec<String> = Vec::new();
    let mut apart: Vec<(&Ending, usize)> = Vec::new();
    for ending in found {
        let name = apart_from_lanes(&ending.warband);
        if let Some(at) = names.iter().position(|held| *held == name) {
            apart[at].1 += 1;
        } else {
            names.push(name);
            apart.push((ending, 1));
        }
    }
    apart
}

/// The shortest answers to `puzzle`, or how far the turn was searched without one (R9972000). It takes any puzzle the
/// judge does, and refuses the ones that does.
pub fn bg_puzzle_solve(
    puzzle: &BgPuzzle,
    content: &BgContent,
    budget: BgSolveBudget,
) -> Result<BgSolveReport, String> {
    judged_under(puzzle, content, || {
        let turn = Turn::open(puzzle, content)?;
        let stakes = Stakes::of(puzzle, &turn);
        let mut bout = Bout::new(content, turn.fielded().p2, &puzzle.seeds);
        let mut walk = Walk::new(&turn, puzzle.goal);
        let mut report = BgSolveReport {
            goal: puzzle.goal,
            end: BgSolveEnd::NoAnswer,
            walked: 0,
            moves: None,
            warbands: 0,
            answers: Vec::new(),
            states: 1,
            steps: 0,
            fights: 0,
        };
        for depth in 0.. {
            if depth > 0 && walk.is_over() {
                break;
            }
            if depth > budget.moves {
                report.end = BgSolveEnd::Moves;
                break;
            }
            let endings = walk.deepen(budget.steps);
            let mut found = Vec::new();
            let mut cut = false;
            for ending in endings.iter().filter(|ending| !ending.broken) {
                let score = |result: &CombatResult| usize::from(stakes.meets(content, &ending.hero, result));
                match bout.least(&ending.warband, 1, budget.fights, score) {
                    Held::Always(_) => found.push(ending),
                    Held::Missed => {}
                    Held::Cut => {
                        cut = true;
                        break;
                    }
                }
            }
            let apart = told_apart(found.into_iter());
            if !apart.is_empty() {
                report.moves = Some(depth);
                report.warbands = apart.len();
                let shown = apart.into_iter().take(BG_PUZZLE_ANSWERS_SHOWN);
                report.answers = shown
                    .map(|(ending, arrangements)| BgSolveAnswer {
                        log: walk.log_of(ending),
                        arrangements,
                    })
                    .collect();
            }
            if cut || walk.cut {
                report.end = if cut {
                    BgSolveEnd::Fights
                } else {
                    BgSolveEnd::Steps
                };
                break;
            }
            report.walked = depth;
            if report.moves.is_some() {
                report.end = BgSolveEnd::Solved;
                break;
            }
        }
        report.states = walk.states();
        report.steps = walk.steps;
        report.fights = bout.fights;
        Ok(report)
    })
}
