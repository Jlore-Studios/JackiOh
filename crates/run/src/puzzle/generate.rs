//! §17.5, R8354000, R8354001: the puzzle generator.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{
    ShippedCatalog, casts_call_to_chaos, catalog_version, deckable, is_x_cost_card, query_cost,
    registered_catalog, rolls_dice_or_coins, with_shipped,
};
use jackioh_engine::config::{HAND_CAP, PERCENT, UNIT_ZONES};
use jackioh_engine::layers::unit_view;
use jackioh_engine::position::{DefRef, FieldEntry, FieldSetup, GamePosition, PileSetup, SideSetup};
use jackioh_engine::puzzle::{PuzzlePolicy, PuzzleStop, build_puzzle_game};
use jackioh_engine::reduce::{legal_actions, reduce};
use jackioh_engine::replay::catalog_for;
use jackioh_engine::rng::Rng;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{
    Action, ActionBody, AttackHealth, CardDef, CardDefs, CardType, PlayerId, SetName,
};
use serde::{Deserialize, Serialize};

use super::judge::{is_solver_move, read_goal, unit_row};
use super::lab::{Dealer, Kit, LabAnswer};
use super::plain::{acts_when_played, acts_where_it_stands};
use super::rate::{RatingFeatures, rate, rate_lab};
use super::seed::tier_name;
use super::solve::OrderShare;
use super::{Goal, Puzzle, PuzzleSolution, SolveReport, Tier, judge, solve, solve_bounded, tight};
use crate::config::{
    EASY_DISTRACTORS, EASY_GOAL_SLACK, EASY_LAB, EASY_SOLUTION_CARDS, EXTREME_LAB, EXTREME_TIER_WORD,
    GENERATOR_MAX_CANDIDATES, GENERATOR_MAX_NODES, GENERATOR_SEARCH_NODES, HARD_LAB, LabProfile,
    MEDIUM_DISTRACTORS, MEDIUM_HAND_CARDS, MEDIUM_LAB, MEDIUM_ORDER_SHARE_MAX, MEDIUM_SOLUTION_CARDS,
    PUZZLE_ANSWERS, PUZZLE_BOX_PERCENT_MEDIUM, PUZZLE_DEAL_HEALTH, PUZZLE_DEAL_TURN, PUZZLE_DEAL_WEIGHT_BASE,
    PUZZLE_DEAL_WEIGHT_SHARED, PUZZLE_DRAW_WORD, PUZZLE_ENEMY_UNITS, PUZZLE_FIELD_PERCENT,
    PUZZLE_GENERATOR_VERSION, PUZZLE_HEAL_WORD, PUZZLE_HEALTH_MAX, PUZZLE_LIBRARY_CARDS,
    PUZZLE_LOG_MAX_ACTIONS, PUZZLE_MANA_MAX, PUZZLE_POOL_EXCLUDED_WORDS, PUZZLE_RNG_WORDS,
    PUZZLE_SURVIVE_ENEMY_UNITS, PUZZLE_SYNERGY_VERBS, SOLVER_SOLUTION_CAP,
};

pub(super) const SOLVER: PlayerId = PlayerId::P1;
const CANT_ATTACK: &str = "can't attack";
const DEAL_STREAM: &str = "puzzle-gen";

/// R8354000: a goal's family: `Goal` without its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GoalFamily {
    Lethal,
    Mirror,
    ClearBoard,
    ClearAll,
    Survive,
    ReachHealth,
    Win,
}

impl GoalFamily {
    pub const ALL: [GoalFamily; 7] = [
        GoalFamily::Lethal,
        GoalFamily::Mirror,
        GoalFamily::ClearBoard,
        GoalFamily::ClearAll,
        GoalFamily::Survive,
        GoalFamily::ReachHealth,
        GoalFamily::Win,
    ];

    /// R9689000: the goals the lab deals, and the only ones Hard and the Hall of Fame have.
    pub const LAB: [GoalFamily; 3] = [GoalFamily::Lethal, GoalFamily::ClearBoard, GoalFamily::ClearAll];

    /// The goals `tier` deals, in the order a day or a pool pass walks them.
    pub fn of_tier(tier: Tier) -> &'static [GoalFamily] {
        match tier {
            Tier::Easy | Tier::Medium => &GoalFamily::ALL,
            Tier::Hard | Tier::HallOfFame => &GoalFamily::LAB,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            GoalFamily::Lethal => "lethal",
            GoalFamily::Mirror => "mirror",
            GoalFamily::ClearBoard => "clearBoard",
            GoalFamily::ClearAll => "clearAll",
            GoalFamily::Survive => "survive",
            GoalFamily::ReachHealth => "reachHealth",
            GoalFamily::Win => "win",
        }
    }

    pub fn of(goal: Goal) -> GoalFamily {
        match goal {
            Goal::Lethal => GoalFamily::Lethal,
            Goal::Mirror => GoalFamily::Mirror,
            Goal::ClearBoard => GoalFamily::ClearBoard,
            Goal::ClearAll => GoalFamily::ClearAll,
            Goal::Survive => GoalFamily::Survive,
            Goal::ReachHealth { .. } => GoalFamily::ReachHealth,
            Goal::Win => GoalFamily::Win,
        }
    }
}

/// R8354000: a kept puzzle and what its seed spent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Generated {
    pub puzzle: Puzzle,
    pub proof: Proof,
    pub candidates: u32,
    pub nodes: u64,
}

/// What shows a kept puzzle is as hard as its tier asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "by")]
pub enum Proof {
    /// R8354000: the solver's whole turn.
    Solver {
        report: Box<SolveReport>,
        features: RatingFeatures,
    },
    /// R9689000: the lab's.
    Lab { answer: LabAnswer },
}

/// R8354000: why a seed made none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    pub reason: String,
    pub candidates: u32,
    pub nodes: u64,
    pub dropped: Vec<String>,
}

/// R8354000: what a tier asks of a puzzle the solver proves.
#[derive(Clone, Copy, Debug)]
pub(super) struct Profile {
    pub(super) cards: (usize, usize),
    pub(super) distractors: (usize, usize),
    pub(super) unique: bool,
    pub(super) order_share_max: Option<u32>,
    pub(super) rng_free: bool,
    pub(super) hand_max: usize,
    pub(super) field_percent: i32,
    /// R8363005: how many of a hundred deals use a Puzzle Box card.
    pub(super) box_percent: i32,
}

pub(super) const EASY: Profile = Profile {
    cards: EASY_SOLUTION_CARDS,
    distractors: EASY_DISTRACTORS,
    unique: false,
    order_share_max: None,
    rng_free: true,
    hand_max: HAND_CAP as usize,
    field_percent: PUZZLE_FIELD_PERCENT,
    box_percent: 0,
};

pub(super) const MEDIUM: Profile = Profile {
    cards: MEDIUM_SOLUTION_CARDS,
    distractors: MEDIUM_DISTRACTORS,
    unique: true,
    order_share_max: Some(MEDIUM_ORDER_SHARE_MAX),
    rng_free: true,
    hand_max: MEDIUM_HAND_CARDS,
    field_percent: PERCENT,
    box_percent: PUZZLE_BOX_PERCENT_MEDIUM,
};

/// How a tier makes a goal's puzzles.
#[derive(Clone, Copy)]
enum Way {
    /// Dealt from the pool at random, its number read off a solve (R8354001).
    Loose(&'static Profile),
    /// Dealt tight, around a plan (R8445002).
    Tight(&'static Profile),
    /// R9689000.
    Lab(&'static LabProfile),
}

fn way(tier: Tier, family: GoalFamily) -> Option<Way> {
    if !GoalFamily::of_tier(tier).contains(&family) {
        return None;
    }
    let lab = GoalFamily::LAB.contains(&family);
    Some(match tier {
        Tier::Easy if lab => Way::Lab(&EASY_LAB),
        // R8364006: a Unit that wins as it dies is the Puzzle Box's.
        Tier::Easy if family == GoalFamily::Win => Way::Tight(&EASY),
        Tier::Easy => Way::Loose(&EASY),
        Tier::Medium if lab => Way::Lab(&MEDIUM_LAB),
        Tier::Medium => Way::Tight(&MEDIUM),
        Tier::Hard => Way::Lab(&HARD_LAB),
        Tier::HallOfFame => Way::Lab(&EXTREME_LAB),
    })
}

pub(super) struct Card<'a> {
    pub(super) def: &'a CardDef,
    pub(super) words: String,
    pub(super) marks: BTreeSet<String>,
    pub(super) cost: i32,
    pub(super) unit: bool,
    pub(super) rng_free: bool,
    /// R9689004: whether a Unit's text does something this turn where it stands, and once played; one with no text
    /// hides nothing.
    pub(super) stands: bool,
    pub(super) plays: bool,
}

fn words_of(def: &CardDef) -> String {
    let mut words = String::new();
    for face in [&def.base, &def.radiant] {
        let mut text = face.text.to_lowercase();
        for param in def.params.iter().flatten() {
            text = text.replace(
                &format!("{{{}}}", param.key.to_lowercase()),
                &param.base.to_string(),
            );
        }
        words.push_str(&text);
        words.push('\n');
        for keyword in &face.keywords {
            words.push_str(&keyword.kind().as_str().to_lowercase());
            words.push('\n');
        }
    }
    words
}

pub(super) fn card_of(def: &CardDef) -> Card<'_> {
    let words = words_of(def);
    let mut marks: BTreeSet<String> = BTreeSet::new();
    for face in [&def.base, &def.radiant] {
        for keyword in &face.keywords {
            marks.insert(format!("k:{}", keyword.kind().as_str()));
        }
    }
    for tag in &def.tags {
        marks.insert(format!("t:{}", tag.as_str()));
    }
    for verb in PUZZLE_SYNERGY_VERBS {
        if words.contains(verb) {
            marks.insert(format!("v:{verb}"));
        }
    }
    Card {
        def,
        cost: query_cost(def),
        unit: def.type_ == CardType::Unit,
        rng_free: !rolls_dice_or_coins(def)
            && !casts_call_to_chaos(def)
            && !PUZZLE_RNG_WORDS.iter().any(|word| words.contains(word)),
        stands: def.type_ == CardType::Unit && acts_where_it_stands(def),
        plays: match def.type_ {
            CardType::Unit => acts_when_played(def),
            CardType::Spell | CardType::FieldSpell => true,
            // The enemy never moves, so no Trap springs.
            CardType::Trap | CardType::FieldTrap => false,
        },
        words,
        marks,
    }
}

/// R8354000: deckable cards but X-cost ones and those opening a craft or a market, in catalog order.
pub fn puzzle_pool(catalog: &CardDefs) -> Vec<&CardDef> {
    catalog
        .values()
        .filter(|def| {
            deckable(def) && !is_x_cost_card(def) && {
                let words = words_of(def);
                !PUZZLE_POOL_EXCLUDED_WORDS.iter().any(|word| words.contains(word))
            }
        })
        .collect()
}

/// R8363000, R8363005: the Puzzle Box set, which no pool deals but by name.
pub(super) fn puzzle_box(catalog: &CardDefs) -> Vec<&CardDef> {
    catalog
        .values()
        .filter(|def| def.set == SetName::PuzzleBox)
        .collect()
}

/// R767000: the catalog `version` generates under.
fn catalog_at(version: &str) -> Result<Option<&'static ShippedCatalog>, String> {
    catalog_for(version, catalog_version())
        .map_err(|refusal| format!("this build cannot generate on catalog version {version} ({refusal})"))
}

/// §17.5: a puzzle from `seed`, or why none.
pub fn generate(seed: &str, tier: Tier, family: GoalFamily, version: &str) -> Result<Generated, Refused> {
    let refuse = |reason: String| Refused {
        reason,
        candidates: 0,
        nodes: 0,
        dropped: Vec::new(),
    };
    let tier_word = tier_name(tier).unwrap_or(EXTREME_TIER_WORD);
    let Some(way) = way(tier, family) else {
        return Err(refuse(format!(
            "a {tier_word} puzzle has no {} goal",
            family.name()
        )));
    };
    let shipped = catalog_at(version).map_err(refuse)?;
    with_shipped(shipped, || {
        // `registered_catalog` ignores the fold.
        let catalog = shipped.map_or_else(registered_catalog, ShippedCatalog::defs);
        let pool: Vec<Card> = puzzle_pool(catalog).into_iter().map(card_of).collect();
        let pieces: Vec<Card> = puzzle_box(catalog).into_iter().map(card_of).collect();
        let lab = match way {
            Way::Lab(lab) => {
                let kit = Kit::new().map_err(|id| refuse(format!("the lab cannot read {id}")))?;
                Some((kit, lab))
            }
            Way::Loose(_) | Way::Tight(_) => None,
        };
        let mut dealer = lab
            .as_ref()
            .map(|(kit, lab)| Dealer::new(kit, lab_goal(family), lab));
        let stream = format!("{seed}:{tier_word}:{}:{DEAL_STREAM}", family.name());
        let mut rng = Rng::new(&stream, 0);
        let mut spent = Spent { nodes: 0 };
        let mut dropped: Vec<String> = Vec::new();
        let mut dealt = 0;
        while dealer
            .as_ref()
            .map_or(deals_on(dealt, spent.nodes), Dealer::deals_on)
        {
            let k = dealt;
            dealt += 1;
            let candidate_seed = format!("{seed}-{tier_word}-{}-{k}", family.name());
            let kept = match &mut dealer {
                Some(dealer) => lab_candidate(dealer, tier, &mut rng, &candidate_seed),
                None => candidate(
                    (&pool, &pieces),
                    way,
                    (tier, family),
                    &mut rng,
                    &candidate_seed,
                    &mut spent,
                ),
            };
            let Kept {
                goal,
                position,
                line,
                rating,
                proof,
            } = match kept {
                Ok(kept) => kept,
                Err(why) => {
                    dropped.push(why.to_string());
                    continue;
                }
            };
            let mut puzzle = Puzzle {
                id: format!("puzzle-{seed}-{tier_word}-{}", family.name()),
                catalog_version: version.to_string(),
                generator_version: PUZZLE_GENERATOR_VERSION,
                policy_version: PuzzlePolicy::V1,
                tier,
                goal,
                position,
                rating,
                solution: None,
            };
            let verdict = judge(&puzzle, &line);
            match (verdict.solved, verdict.final_hash) {
                (true, Some(final_hash)) => {
                    puzzle.solution = Some(PuzzleSolution {
                        log: line,
                        final_hash,
                    });
                    return Ok(Generated {
                        puzzle,
                        proof,
                        candidates: k + 1,
                        nodes: dealer.map_or(spent.nodes, |dealer| dealer.walked as u64),
                    });
                }
                _ => dropped.push(format!(
                    "the judge did not solve the stored line: {}",
                    verdict.reason
                )),
            }
        }
        Err(Refused {
            reason: format!("no candidate of {dealt} passed its tier's checks"),
            candidates: dealt,
            nodes: dealer.map_or(spent.nodes, |dealer| dealer.walked as u64),
            dropped,
        })
    })
}

/// R8445003: whether a seed that has dealt `dealt` candidates over `nodes` nodes deals another.
pub(super) fn deals_on(dealt: u32, nodes: u64) -> bool {
    dealt < GENERATOR_MAX_CANDIDATES && nodes < GENERATOR_MAX_NODES
}

struct Spent {
    nodes: u64,
}

impl Spent {
    fn solve(&mut self, position: &GamePosition, goal: Option<Goal>) -> Result<SolveReport, &'static str> {
        let report = solve(position, goal, PuzzlePolicy::V1, GENERATOR_SEARCH_NODES)
            .map_err(|_| "the dealt position is refused")?;
        self.finished(report)
    }

    /// R8445001: the bounded search of a tight deal, dropped for `why` at its first solution past `most`.
    fn bounded(
        &mut self,
        position: &GamePosition,
        goal: Goal,
        most: usize,
        why: &'static str,
    ) -> Result<SolveReport, &'static str> {
        let report = solve_bounded(position, goal, PuzzlePolicy::V1, most, GENERATOR_SEARCH_NODES)
            .map_err(|_| "the dealt position is refused")?;
        if report.outnumbered {
            self.nodes += report.nodes_used;
            return Err(why);
        }
        self.finished(report)
    }

    fn finished(&mut self, report: SolveReport) -> Result<SolveReport, &'static str> {
        self.nodes += report.nodes_used;
        if report.finished {
            Ok(report)
        } else {
            Err("the search did not finish")
        }
    }
}

/// R8445002: the goal one point past `goal`'s number, with the position that asks for it: no line reaches it
/// while the number is the optimum. `None` for a goal without a number, or one at a position's bound.
pub(super) fn past(goal: Goal, position: &GamePosition) -> Option<(Goal, GamePosition)> {
    let mut position = position.clone();
    match goal {
        Goal::Lethal => position.p2.health = Some(in_bounds(position.p2.health? + 1).ok()?),
        Goal::Survive => position.p1.health = Some(in_bounds(position.p1.health? - 1).ok()?),
        Goal::ReachHealth { n } => return Some((Goal::ReachHealth { n: n + 1 }, position)),
        Goal::Mirror | Goal::ClearBoard | Goal::ClearAll | Goal::Win => return None,
    }
    Some((goal, position))
}

/// The lab's goal of `family`, one of `GoalFamily::LAB`.
fn lab_goal(family: GoalFamily) -> Goal {
    match family {
        GoalFamily::Lethal => Goal::Lethal,
        GoalFamily::ClearAll => Goal::ClearAll,
        _ => Goal::ClearBoard,
    }
}

/// A candidate that is a puzzle.
struct Kept {
    goal: Goal,
    position: GamePosition,
    line: Vec<Action>,
    rating: i32,
    proof: Proof,
}

/// R8354000, R8354001: one candidate the solver proves, or why it was dropped.
fn candidate(
    (pool, pieces): (&[Card], &[Card]),
    way: Way,
    (tier, family): (Tier, GoalFamily),
    rng: &mut Rng,
    seed: &str,
    spent: &mut Spent,
) -> Result<Kept, &'static str> {
    let (profile, goal, position, report, distractors) = match way {
        Way::Loose(profile) => {
            let dealt = deal(pool, profile, family, rng, seed)?;
            let (goal, position) = set_goal(dealt.position, family, rng, spent)?;
            let report = spent.solve(&position, Some(goal))?;
            (profile, goal, position, report, dealt.distractors)
        }
        Way::Tight(profile) => {
            let (goal, dealt) = tight::deal((pool, pieces), profile, family, rng, seed)?;
            let position = dealt.position;
            if let Some((goal, position)) = past(goal, &position) {
                spent.bounded(&position, goal, 0, "a line does better than the plan")?;
            }
            let report = spent.bounded(&position, goal, 1, "more than one winning end state")?;
            (profile, goal, position, report, dealt.distractors)
        }
        Way::Lab(_) => return Err("the lab deals this goal"),
    };
    let checked = check(profile, &position, goal, &report).map_err(|failed| failed[0])?;
    let features = RatingFeatures {
        distractors,
        ..checked.features
    };
    Ok(Kept {
        goal,
        position,
        line: checked.line,
        rating: rate(&features, tier),
        proof: Proof::Solver {
            report: Box::new(report),
            features,
        },
    })
}

/// R9689000: the lab's next candidate as a puzzle, its answer played on the engine.
fn lab_candidate(dealer: &mut Dealer, tier: Tier, rng: &mut Rng, seed: &str) -> Result<Kept, &'static str> {
    let found = dealer.candidate(rng)?;
    let (position, line) = dealer.played(&found, seed)?;
    let answer = found.answer();
    Ok(Kept {
        goal: dealer.goal,
        position,
        line,
        rating: rate_lab(&answer, &dealer.target(), tier),
        proof: Proof::Lab { answer },
    })
}

/// R8354000: what a candidate that passed its tier's checks keeps: the stored line and the rating's features
/// read from the solve (the deal's distractors left at 0).
#[derive(Debug)]
pub(super) struct Checked {
    pub(super) line: Vec<Action>,
    pub(super) features: RatingFeatures,
}

/// R8354000: a tier's checks on a candidate solved for its goal, or every one that failed, in this order.
pub(super) fn check(
    profile: &Profile,
    position: &GamePosition,
    goal: Goal,
    report: &SolveReport,
) -> Result<Checked, Vec<&'static str>> {
    let unfinished = (!report.finished).then_some("the search did not finish");
    let goal_report = report.goal.as_ref().ok_or(vec!["the solver reported no goal"])?;
    let Some(line) = goal_report.line.clone() else {
        return Err(unfinished
            .into_iter()
            .chain(["no line reaches the goal"])
            .collect());
    };
    let used = cards_used(position, goal, &line).map_err(|why| vec![why])?;
    let solutions = goal_report.solutions.len() + usize::from(goal_report.more);
    let order = goal_report.order_share;
    let failed: Vec<&'static str> = [
        (unfinished.is_some(), "the search did not finish"),
        (
            profile.unique && solutions != 1,
            "more than one winning end state",
        ),
        (
            profile.rng_free && goal_report.drew_rng,
            "a winning line draws from the Rng",
        ),
        (
            profile
                .order_share_max
                .zip(order)
                .is_some_and(|(max, order)| !within(order, max)),
            "the line's order share is over its tier's cap",
        ),
        (submit_alone(position, goal)?, "Submit alone reaches the goal"),
        (
            used < profile.cards.0,
            "the line uses too few of the solution's cards",
        ),
    ]
    .into_iter()
    .filter_map(|(fails, why)| fails.then_some(why))
    .collect();
    if !failed.is_empty() {
        return Err(failed);
    }
    let features = RatingFeatures {
        solution_actions: moves_of(&line) as u32,
        tree_states: report.tree.states,
        distractors: 0,
        order_share_percent: order.map_or(0, |order| {
            (order.won * PERCENT.unsigned_abs())
                .checked_div(order.tried)
                .unwrap_or(0)
        }),
        solutions: if goal_report.more {
            SOLVER_SOLUTION_CAP as u32 + 1
        } else {
            goal_report.solutions.len() as u32
        },
    };
    Ok(Checked { line, features })
}

fn moves_of(line: &[Action]) -> usize {
    line.iter()
        .filter(|action| !matches!(action.body, ActionBody::EndTurn))
        .count()
}

fn within(order: OrderShare, max: u32) -> bool {
    order.won * PERCENT.unsigned_abs() <= max * order.tried
}

struct Placed<'p, 'c> {
    hand: Vec<&'p Card<'c>>,
    field: Vec<&'p Card<'c>>,
    cost: i32,
    hand_room: usize,
    field_percent: i32,
}

impl<'p, 'c> Placed<'p, 'c> {
    fn field_room(&self) -> bool {
        self.field.len() < UNIT_ZONES as usize
    }

    /// A hand Unit needs a free lane to be played into, and text that acts once it is, or none.
    fn hand_takes(&self, card: &Card) -> bool {
        let lanes = self.field.len() + self.hand.iter().filter(|held| held.unit).count();
        card.plays
            && self.hand.len() < self.hand_room
            && self.cost + card.cost <= PUZZLE_MANA_MAX
            && (!card.unit || lanes < UNIT_ZONES as usize)
    }

    fn fits(&self, card: &Card) -> bool {
        (card.stands && self.field_room()) || self.hand_takes(card)
    }

    fn place(&mut self, card: &'p Card<'c>, rng: &mut Rng) -> bool {
        let stands = card.stands && self.field_room();
        if stands && rng.int(PERCENT) < self.field_percent {
            self.field.push(card);
        } else if self.hand_takes(card) {
            self.cost += card.cost;
            self.hand.push(card);
        } else if stands {
            self.field.push(card);
        } else {
            return false;
        }
        true
    }
}

pub(super) struct Dealt {
    pub(super) position: GamePosition,
    pub(super) distractors: u32,
}

pub(super) fn between(rng: &mut Rng, (low, high): (usize, usize)) -> usize {
    low + rng.int((high - low + 1) as i32) as usize
}

pub(super) fn pick_weighted<'p, 'c>(
    rng: &mut Rng,
    cards: &[&'p Card<'c>],
    dealt: &BTreeSet<String>,
) -> Option<&'p Card<'c>> {
    let weight = |card: &Card| {
        PUZZLE_DEAL_WEIGHT_BASE + PUZZLE_DEAL_WEIGHT_SHARED * card.marks.intersection(dealt).count() as i32
    };
    let total: i32 = cards.iter().map(|card| weight(card)).sum();
    let mut at = rng.int(total);
    for card in cards {
        at -= weight(card);
        if at < 0 {
            return Some(card);
        }
    }
    None
}

pub(super) fn name(card: &Card) -> PileSetup {
    PileSetup::Name(card.def.id.clone())
}

fn field_entry(def_id: &str, lane: i32) -> FieldSetup {
    FieldSetup::Entry(FieldEntry {
        card: DefRef {
            def: Some(def_id.to_string()),
            def_id: None,
        },
        lane: Some(lane),
        ..FieldEntry::default()
    })
}

/// R8354000: the dealer.
fn deal(
    pool: &[Card],
    profile: &Profile,
    family: GoalFamily,
    rng: &mut Rng,
    seed: &str,
) -> Result<Dealt, &'static str> {
    let fair: Vec<&Card> = pool
        .iter()
        .filter(|card| !profile.rng_free || card.rng_free)
        .collect();
    let count = between(rng, profile.cards).min(UNIT_ZONES as usize + profile.hand_max);
    let distractors = between(rng, profile.distractors);
    let hand_room = (HAND_CAP as usize)
        .saturating_sub(distractors)
        .min(profile.hand_max);
    let mut dealt = Placed {
        hand: Vec::new(),
        field: Vec::new(),
        cost: 0,
        hand_room,
        field_percent: profile.field_percent,
    };
    let mut marks: BTreeSet<String> = BTreeSet::new();
    let mut firsts: Vec<(&'static str, Vec<&Card>)> = Vec::new();
    if family == GoalFamily::ReachHealth {
        let healers = fair
            .iter()
            .copied()
            .filter(|card| card.words.contains(PUZZLE_HEAL_WORD))
            .collect();
        firsts.push(("the pool holds no card that heals", healers));
    }
    for (none, cards) in firsts {
        let fits: Vec<&Card> = cards.into_iter().filter(|card| dealt.fits(card)).collect();
        let card = *rng.pick(&fits).ok_or(none)?;
        if !dealt.place(card, rng) {
            return Err("the first card does not fit");
        }
        marks.extend(card.marks.iter().cloned());
    }
    while dealt.hand.len() + dealt.field.len() < count {
        let fits: Vec<&Card> = fair.iter().copied().filter(|card| dealt.fits(card)).collect();
        let card = pick_weighted(rng, &fits, &marks).ok_or("no pool card fits the solution")?;
        if dealt.place(card, rng) {
            marks.extend(card.marks.iter().cloned());
        }
    }
    let Placed {
        hand, field, cost, ..
    } = dealt;
    let solution: Vec<&Card> = hand.iter().chain(field.iter()).copied().collect();
    let wanted: Vec<_> = PUZZLE_ANSWERS
        .iter()
        .filter(|(word, _)| solution.iter().any(|card| card.words.contains(word)))
        .map(|(_, keyword)| *keyword)
        .collect();
    let (enemy_range, units): ((usize, usize), Vec<&Card>) = if family == GoalFamily::Survive {
        (
            PUZZLE_SURVIVE_ENEMY_UNITS,
            fair.iter()
                .copied()
                .filter(|card| {
                    card.stands && card.def.base.attack.unwrap_or(0) > 0 && !card.words.contains(CANT_ATTACK)
                })
                .collect(),
        )
    } else {
        (
            PUZZLE_ENEMY_UNITS,
            fair.iter().copied().filter(|card| card.stands).collect(),
        )
    };
    let enemy_count = between(rng, enemy_range);
    let mut enemy: Vec<&Card> = Vec::new();
    for at in 0..enemy_count {
        let answering: Vec<&Card> = match wanted.get(at) {
            Some(keyword) => units
                .iter()
                .copied()
                .filter(|card| card.marks.contains(&format!("k:{}", keyword.as_str())))
                .collect(),
            None => Vec::new(),
        };
        let from = if answering.is_empty() { &units } else { &answering };
        enemy.push(*rng.pick(from).ok_or("the pool holds no unit")?);
    }
    let priced: Vec<&Card> = fair
        .iter()
        .copied()
        .filter(|card| card.plays && card.cost > 0)
        .collect();
    let mut extra: Vec<&Card> = Vec::new();
    for at in 0..distractors.min(HAND_CAP as usize - hand.len()) {
        let card = if at % 2 == 0 {
            pick_weighted(rng, &priced, &marks)
        } else {
            rng.pick(&priced).copied()
        };
        extra.push(card.ok_or("the pool holds no distractor")?);
    }
    let draws = solution
        .iter()
        .chain(extra.iter())
        .any(|card| card.words.contains(PUZZLE_DRAW_WORD));
    let mut library: Vec<PileSetup> = Vec::new();
    if draws {
        for _ in 0..PUZZLE_LIBRARY_CARDS {
            library.push(name(rng.pick(&fair).ok_or("the pool is empty")?));
        }
    }
    let lanes: Vec<i32> = (1..=UNIT_ZONES).collect();
    let own_lanes = rng.shuffle(&lanes);
    let enemy_lanes = rng.shuffle(&lanes);
    let mut hand_setup: Vec<PileSetup> = hand.iter().map(|card| name(card)).collect();
    hand_setup.extend(extra.iter().map(|card| name(card)));
    let position = GamePosition {
        seed: seed.to_string(),
        rng_cursor: None,
        turn: PUZZLE_DEAL_TURN,
        active: SOLVER,
        p1: SideSetup {
            hand: Some(hand_setup),
            field: Some(
                field
                    .iter()
                    .zip(own_lanes.iter())
                    .map(|(card, lane)| field_entry(&card.def.id, *lane))
                    .collect(),
            ),
            library: Some(library),
            health: Some(PUZZLE_DEAL_HEALTH),
            mana: Some(cost),
            ..SideSetup::default()
        },
        p2: SideSetup {
            field: Some(
                enemy
                    .iter()
                    .zip(enemy_lanes.iter())
                    .map(|(card, lane)| field_entry(&card.def.id, *lane))
                    .collect(),
            ),
            health: Some(PUZZLE_DEAL_HEALTH),
            ..SideSetup::default()
        },
    };
    Ok(Dealt {
        position,
        distractors: extra.len() as u32,
    })
}

/// R8354001: Easy's slack.
fn slack(rng: &mut Rng) -> i32 {
    rng.int(EASY_GOAL_SLACK + 1)
}

fn in_bounds(health: i32) -> Result<i32, &'static str> {
    if (1..=PUZZLE_HEALTH_MAX).contains(&health) {
        Ok(health)
    } else {
        Err("the goal's number is outside a position's bounds")
    }
}

/// R8354001: the goal set at the optimum.
fn set_goal(
    mut position: GamePosition,
    family: GoalFamily,
    rng: &mut Rng,
    spent: &mut Spent,
) -> Result<(Goal, GamePosition), &'static str> {
    let best = |report: &SolveReport| report.best.ok_or("no line ends");
    match family {
        GoalFamily::Survive => {
            let mut measure = position.clone();
            measure.p1.health = Some(PUZZLE_HEALTH_MAX);
            let kept = best(&spent.solve(&measure, Some(Goal::Survive))?)?.health;
            let least = PUZZLE_HEALTH_MAX - kept;
            if least < 1 {
                return Err("some line lets no damage through");
            }
            position.p1.health = Some(in_bounds(least + 1 + slack(rng))?);
            Ok((Goal::Survive, position))
        }
        GoalFamily::ReachHealth => {
            let start = position.p1.health.unwrap_or(PUZZLE_DEAL_HEALTH);
            let most = best(&spent.solve(&position, None)?)?.health;
            if most <= start {
                return Err("no line heals the solver's hero");
            }
            let n = (most - slack(rng)).max(start + 1);
            Ok((Goal::ReachHealth { n }, position))
        }
        GoalFamily::Mirror => {
            let row = reachable_row(&position, rng)?;
            position.p2.field = Some(row);
            Ok((Goal::Mirror, position))
        }
        GoalFamily::Lethal | GoalFamily::ClearBoard | GoalFamily::ClearAll | GoalFamily::Win => {
            Err("no loose deal has this goal")
        }
    }
}

/// R8354001: Mirror's enemy row, copied from one seeded random line.
fn reachable_row(position: &GamePosition, rng: &mut Rng) -> Result<Vec<FieldSetup>, &'static str> {
    let mut state =
        build_puzzle_game(position, PuzzleStop::AfterSubmit).map_err(|_| "the dealt position is refused")?;
    for at in 0..PUZZLE_LOG_MAX_ACTIONS {
        if state.result.is_some() {
            break;
        }
        let moves: Vec<ActionBody> = legal_actions(&state, SOLVER)
            .into_iter()
            .filter(|body| is_solver_move(body) && !matches!(body, ActionBody::Concede))
            .collect();
        let body = rng.pick(&moves).ok_or("the random line found no move")?.clone();
        let result = reduce(&state, &Action::new(body, SOLVER, format!("mirror-{at}")));
        if result.error.is_none() {
            state = result.state;
        }
    }
    if state.result.is_none() {
        return Err("the random line did not reach Submit");
    }
    let row: Vec<FieldSetup> = unit_row(&state, SOLVER)
        .into_iter()
        .enumerate()
        .filter_map(|(at, card)| {
            let card = card?;
            let view = unit_view(&state, card);
            Some(FieldSetup::Entry(FieldEntry {
                card: DefRef {
                    def: Some(card.def_id.clone()),
                    def_id: None,
                },
                radiant: card.radiant.then_some(true),
                lane: Some(at as i32 + 1),
                position: Some(view.position),
                damage: (card.damage > 0).then_some(card.damage),
                stats_override: Some(AttackHealth {
                    attack: view.attack,
                    health: view.max_health,
                }),
                ..FieldEntry::default()
            }))
        })
        .collect();
    if row.is_empty() {
        return Err("the random line leaves no unit to mirror");
    }
    Ok(row)
}

/// R8367002: whether Submit with no move made reaches the goal.
pub(super) fn submit_alone(position: &GamePosition, goal: Goal) -> Result<bool, Vec<&'static str>> {
    let state = build_puzzle_game(position, goal.stop(PuzzlePolicy::V1))
        .map_err(|_| vec!["the dealt position is refused"])?;
    let result = reduce(
        &state,
        &Action::new(
            ActionBody::EndTurn,
            position.active,
            format!("submit-{}", position.turn),
        ),
    );
    Ok(result.error.is_none() && read_goal(&result.state, position.active, goal).0)
}

/// R8354000: how many cards the line uses.
fn cards_used(position: &GamePosition, goal: Goal, line: &[Action]) -> Result<usize, &'static str> {
    let mut state: GameState = build_puzzle_game(position, goal.stop(PuzzlePolicy::V1))
        .map_err(|_| "the dealt position is refused")?;
    let mut cards: BTreeSet<String> = BTreeSet::new();
    for action in line {
        match &action.body {
            ActionBody::Play { instance_id, .. }
            | ActionBody::SwitchPosition { instance_id }
            | ActionBody::Activate { instance_id, .. }
            | ActionBody::ActivatePower { instance_id, .. }
            | ActionBody::Attack {
                attacker_id: instance_id,
                ..
            } => {
                cards.insert(instance_id.clone());
            }
            _ => {}
        }
        let result = reduce(&state, action);
        if result.error.is_some() {
            return Err("the stored line does not fold");
        }
        state = result.state;
    }
    Ok(cards.len())
}
