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
use jackioh_engine::state::{GameState, find_instance};
use jackioh_engine::wire::{
    Action, ActionBody, AttackHealth, CardDef, CardDefs, CardType, PlayerId, SetName,
};
use serde::{Deserialize, Serialize};

use super::judge::{is_solver_move, read_goal, unit_row};
use super::rate::{RatingFeatures, rate};
use super::seed::tier_name;
use super::solve::{ChainReport, OrderShare, solve_chain, trimmed, try_line};
use super::{Goal, Puzzle, PuzzleSolution, SolveReport, Tier, chain, judge, solve, solve_bounded, tight};
use crate::config::{
    ChainSize, EASY_DISTRACTORS, EASY_GOAL_SLACK, EASY_SOLUTION_CARDS, EXTREME_CHAIN_LINKS,
    EXTREME_CHAIN_SIZE, EXTREME_NEAR_MISSES, EXTREME_SEARCH_NODES, EXTREME_SOLUTION_ACTIONS,
    EXTREME_TIER_WORD, GENERATOR_MAX_CANDIDATES, GENERATOR_MAX_NODES, GENERATOR_SEARCH_NODES,
    HARD_CHAIN_LINKS, HARD_CHAIN_SIZE, HARD_MAX_NODES, HARD_NEAR_MISSES, HARD_ORDER_SHARE_MAX,
    HARD_SEARCH_NODES, HARD_SOLUTION_ACTIONS, MEDIUM_DISTRACTORS, MEDIUM_HAND_CARDS, MEDIUM_ORDER_SHARE_MAX,
    MEDIUM_SOLUTION_CARDS, PUZZLE_ANSWERS, PUZZLE_BOX_PERCENT_MEDIUM, PUZZLE_CHAIN_FUSE, PUZZLE_CHAIN_LOOKS,
    PUZZLE_CHAIN_TRIES, PUZZLE_DEAL_HEALTH, PUZZLE_DEAL_TURN, PUZZLE_DEAL_WEIGHT_BASE,
    PUZZLE_DEAL_WEIGHT_SHARED, PUZZLE_DRAW_WORD, PUZZLE_ENEMY_UNITS, PUZZLE_FIELD_PERCENT,
    PUZZLE_GENERATOR_VERSION, PUZZLE_HEAL_WORD, PUZZLE_HEALTH_MAX, PUZZLE_LIBRARY_CARDS,
    PUZZLE_LOG_MAX_ACTIONS, PUZZLE_MANA_MAX, PUZZLE_POOL_EXCLUDED_WORDS, PUZZLE_RNG_WORDS,
    PUZZLE_SURVIVE_ENEMY_UNITS, PUZZLE_SYNERGY_VERBS, PUZZLE_WIN_ON_DEATH_WORD,
    PUZZLE_WIN_SPELL_EXCLUDED_WORDS, PUZZLE_WIN_SPELL_WORD, PUZZLE_WIN_TAGS, PUZZLE_WIN_WORDS,
    SOLVER_NODES_EXTREME, SOLVER_SOLUTION_CAP,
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
    Survive,
    ReachHealth,
    Win,
}

impl GoalFamily {
    pub const ALL: [GoalFamily; 6] = [
        GoalFamily::Lethal,
        GoalFamily::Mirror,
        GoalFamily::ClearBoard,
        GoalFamily::Survive,
        GoalFamily::ReachHealth,
        GoalFamily::Win,
    ];

    /// R9269000: the goals a chain deal is set for, Hard's: none names an end state to copy or a number to reach.
    pub const CHAIN: [GoalFamily; 2] = [GoalFamily::Lethal, GoalFamily::ClearBoard];

    pub fn name(self) -> &'static str {
        match self {
            GoalFamily::Lethal => "lethal",
            GoalFamily::Mirror => "mirror",
            GoalFamily::ClearBoard => "clearBoard",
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
    pub report: SolveReport,
    pub features: RatingFeatures,
    pub candidates: u32,
    pub nodes: u64,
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

#[derive(Clone, Copy, Debug)]
pub(super) struct Profile {
    pub(super) cards: (usize, usize),
    pub(super) distractors: (usize, usize),
    pub(super) unique: bool,
    pub(super) order_share_max: Option<u32>,
    pub(super) rng_free: bool,
    pub(super) actions_min: usize,
    /// R9269000: set for a tier dealt as chains.
    pub(super) chain: Option<ChainChecks>,
    pub(super) hand_max: usize,
    pub(super) field_percent: i32,
    /// R8363005: how many of a hundred deals use a Puzzle Box card.
    pub(super) box_percent: i32,
    /// The nodes one candidate's search walks, and a seed's searches together.
    pub(super) search_nodes: u64,
    pub(super) max_nodes: u64,
}

/// R9269000: what a chain deal holds and what a kept one must have.
#[derive(Clone, Copy, Debug)]
pub(super) struct ChainChecks {
    pub(super) size: ChainSize,
    /// The links the line sets off at least: a volatile Unit destroyed, or a Short Fuse cast.
    pub(super) links: u32,
    /// R9269001: the near misses at least.
    pub(super) near_misses: u32,
}

fn profile(tier: Tier) -> Profile {
    let base = |cards, distractors| Profile {
        cards,
        distractors,
        unique: true,
        order_share_max: None,
        rng_free: true,
        actions_min: 0,
        chain: None,
        hand_max: HAND_CAP as usize,
        field_percent: PERCENT,
        box_percent: 0,
        search_nodes: GENERATOR_SEARCH_NODES,
        max_nodes: GENERATOR_MAX_NODES,
    };
    match tier {
        Tier::Easy => Profile {
            unique: false,
            field_percent: PUZZLE_FIELD_PERCENT,
            ..base(EASY_SOLUTION_CARDS, EASY_DISTRACTORS)
        },
        Tier::Medium => Profile {
            order_share_max: Some(MEDIUM_ORDER_SHARE_MAX),
            hand_max: MEDIUM_HAND_CARDS,
            box_percent: PUZZLE_BOX_PERCENT_MEDIUM,
            ..base(MEDIUM_SOLUTION_CARDS, MEDIUM_DISTRACTORS)
        },
        Tier::Hard => Profile {
            order_share_max: Some(HARD_ORDER_SHARE_MAX),
            actions_min: HARD_SOLUTION_ACTIONS,
            chain: Some(ChainChecks {
                size: HARD_CHAIN_SIZE,
                links: HARD_CHAIN_LINKS,
                near_misses: HARD_NEAR_MISSES,
            }),
            search_nodes: HARD_SEARCH_NODES,
            max_nodes: HARD_MAX_NODES,
            ..base((0, 0), (0, 0))
        },
        Tier::HallOfFame => Profile {
            order_share_max: Some(HARD_ORDER_SHARE_MAX),
            actions_min: EXTREME_SOLUTION_ACTIONS,
            chain: Some(ChainChecks {
                size: EXTREME_CHAIN_SIZE,
                links: EXTREME_CHAIN_LINKS,
                near_misses: EXTREME_NEAR_MISSES,
            }),
            search_nodes: EXTREME_SEARCH_NODES,
            max_nodes: SOLVER_NODES_EXTREME,
            ..base((0, 0), (0, 0))
        },
    }
}

pub(super) struct Card<'a> {
    pub(super) def: &'a CardDef,
    pub(super) words: String,
    pub(super) marks: BTreeSet<String>,
    pub(super) cost: i32,
    pub(super) unit: bool,
    pub(super) wins: bool,
    pub(super) rng_free: bool,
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
        wins: def.tags.iter().any(|tag| PUZZLE_WIN_TAGS.contains(tag))
            || PUZZLE_WIN_WORDS.iter().any(|word| words.contains(word)),
        rng_free: !rolls_dice_or_coins(def)
            && !casts_call_to_chaos(def)
            && !PUZZLE_RNG_WORDS.iter().any(|word| words.contains(word)),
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
    let profile = profile(tier);
    let tier_word = tier_name(tier).unwrap_or(EXTREME_TIER_WORD);
    if profile.chain.is_some() && !GoalFamily::CHAIN.contains(&family) {
        return Err(refuse(format!(
            "a {tier_word} puzzle has no {} goal",
            family.name()
        )));
    }
    let shipped = catalog_at(version).map_err(refuse)?;
    with_shipped(shipped, || {
        // `registered_catalog` ignores the fold.
        let catalog = shipped.map_or_else(registered_catalog, ShippedCatalog::defs);
        let pool: Vec<Card> = puzzle_pool(catalog).into_iter().map(card_of).collect();
        let pieces: Vec<Card> = puzzle_box(catalog).into_iter().map(card_of).collect();
        let stream = format!("{seed}:{tier_word}:{}:{DEAL_STREAM}", family.name());
        let mut rng = Rng::new(&stream, 0);
        let mut spent = Spent {
            nodes: 0,
            search_nodes: profile.search_nodes,
        };
        let mut dropped: Vec<String> = Vec::new();
        let mut dealt = 0;
        while deals_on(dealt, spent.nodes, profile.max_nodes) {
            let k = dealt;
            dealt += 1;
            let candidate_seed = format!("{seed}-{tier_word}-{}-{k}", family.name());
            match candidate(
                (&pool, &pieces),
                profile,
                tier,
                family,
                &mut rng,
                &candidate_seed,
                &mut spent,
            ) {
                Ok((goal, position, report, line, features)) => {
                    let mut puzzle = Puzzle {
                        id: format!("puzzle-{seed}-{tier_word}-{}", family.name()),
                        catalog_version: version.to_string(),
                        generator_version: PUZZLE_GENERATOR_VERSION,
                        policy_version: PuzzlePolicy::V1,
                        tier,
                        goal,
                        position,
                        rating: rate(&features, tier),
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
                                report,
                                features,
                                candidates: k + 1,
                                nodes: spent.nodes,
                            });
                        }
                        _ => dropped.push(format!(
                            "the judge did not solve the stored line: {}",
                            verdict.reason
                        )),
                    }
                }
                Err(why) => dropped.push(why.to_string()),
            }
        }
        Err(Refused {
            reason: format!("no candidate of {dealt} passed its tier's checks"),
            candidates: dealt,
            nodes: spent.nodes,
            dropped,
        })
    })
}

/// R8445003: whether a seed that has dealt `dealt` candidates over `nodes` nodes deals another.
pub(super) fn deals_on(dealt: u32, nodes: u64, max_nodes: u64) -> bool {
    dealt < GENERATOR_MAX_CANDIDATES && nodes < max_nodes
}

struct Spent {
    nodes: u64,
    /// The nodes one search may walk.
    search_nodes: u64,
}

impl Spent {
    fn solve(&mut self, position: &GamePosition, goal: Option<Goal>) -> Result<SolveReport, &'static str> {
        let report = solve(position, goal, PuzzlePolicy::V1, self.search_nodes)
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
        let report = solve_bounded(position, goal, PuzzlePolicy::V1, most, self.search_nodes)
            .map_err(|_| "the dealt position is refused")?;
        if report.outnumbered {
            self.nodes += report.nodes_used;
            return Err(why);
        }
        self.finished(report)
    }

    /// R9269000: a chain deal's walk for its goal, or as a `survey` of the whole turn.
    fn chain(
        &mut self,
        position: &GamePosition,
        goal: Goal,
        survey: bool,
    ) -> Result<ChainReport, &'static str> {
        let found = solve_chain(position, goal, survey, self.search_nodes)
            .map_err(|_| "the dealt position is refused")?;
        self.nodes += found.report.nodes_used;
        if found.report.finished || found.report.outnumbered {
            Ok(found)
        } else {
            Err("the search did not finish")
        }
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
        Goal::Mirror | Goal::ClearBoard | Goal::Win => return None,
    }
    Some((goal, position))
}

type Kept = (Goal, GamePosition, SolveReport, Vec<Action>, RatingFeatures);

/// R8354000, R8354001: one candidate, or why it was dropped.
fn candidate(
    (pool, pieces): (&[Card], &[Card]),
    profile: Profile,
    tier: Tier,
    family: GoalFamily,
    rng: &mut Rng,
    seed: &str,
    spent: &mut Spent,
) -> Result<Kept, &'static str> {
    if let Some(chained) = profile.chain {
        let dealt = chain::deal((pool, pieces), chained.size, family, rng, seed)?;
        return chain_candidate(&dealt, chained, profile, tier, family, rng, spent);
    }
    let (goal, position, report, dealt) = if tier == Tier::Easy {
        let mut dealt = deal(pool, profile, family, rng, seed)?;
        let (goal, position) = set_goal(dealt.position.clone(), family, tier, rng, spent)?;
        let report = spent.solve(&position, Some(goal))?;
        dealt.position = position.clone();
        (goal, position, report, dealt)
    } else {
        let (goal, dealt) = tight::deal((pool, pieces), profile, family, rng, seed)?;
        let position = dealt.position.clone();
        if let Some((goal, position)) = past(goal, &position) {
            spent.bounded(&position, goal, 0, "a line does better than the plan")?;
        }
        let report = spent.bounded(&position, goal, 1, "more than one winning end state")?;
        (goal, position, report, dealt)
    };
    let checked = check(tier, &position, goal, &report).map_err(|failed| failed[0])?;
    let features = RatingFeatures {
        distractors: dealt.distractors,
        ..checked.features
    };
    Ok((goal, position, report, checked.line, features))
}

/// R9269000: a dealt chain board's puzzle: one of its whole turn's lines, with everything it could do without
/// taken away until it is the only answer.
fn chain_candidate(
    dealt: &Dealt,
    chained: ChainChecks,
    profile: Profile,
    tier: Tier,
    family: GoalFamily,
    rng: &mut Rng,
    spent: &mut Spent,
) -> Result<Kept, &'static str> {
    let goal = if family == GoalFamily::Lethal {
        Goal::Lethal
    } else {
        Goal::ClearBoard
    };
    let survey = spent.chain(&dealt.position, goal, true)?;
    let mut why = "no line is worth a puzzle";
    let mut tries = 0;
    for (position, path) in chain::targets(&dealt.position, goal, &survey.outcomes)
        .into_iter()
        .filter(|(_, path)| moves_of(path) >= profile.actions_min)
        .take(PUZZLE_CHAIN_LOOKS)
    {
        // Tight first, so a move the slack made needless is one the line needs.
        let position = chain::tighten(&position, goal, &path, rng);
        let Some(line) = trimmed(&position, goal, &path) else {
            continue;
        };
        if moves_of(&line) < profile.actions_min || line_use(&position, goal, &line)?.links < chained.links {
            continue;
        }
        let position = chain::tighten(&position, goal, &line, rng);
        let order = try_line(&position, goal, &line).ok_or("the line does not fold")?;
        if profile.order_share_max.is_some_and(|max| !within(order, max)) {
            continue;
        }
        tries += 1;
        let made = spent
            .chain(&position, goal, false)
            .and_then(|ChainReport { report, outcomes }| {
                if report.outnumbered {
                    return Err("more than one winning end state");
                }
                if !outcomes.keys().any(|values| values.hero_dead) {
                    return Err("no line loses the solver's hero");
                }
                let checked = check(tier, &position, goal, &report).map_err(|failed| failed[0])?;
                Ok((report, checked))
            });
        match made {
            Ok((report, checked)) => {
                let features = RatingFeatures {
                    distractors: dealt.distractors,
                    ..checked.features
                };
                return Ok((goal, position, report, checked.line, features));
            }
            Err(failed) => why = failed,
        }
        if tries == PUZZLE_CHAIN_TRIES {
            break;
        }
    }
    Err(why)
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
    tier: Tier,
    position: &GamePosition,
    goal: Goal,
    report: &SolveReport,
) -> Result<Checked, Vec<&'static str>> {
    let profile = profile(tier);
    let unfinished = (!report.finished).then_some("the search did not finish");
    let goal_report = report.goal.as_ref().ok_or(vec!["the solver reported no goal"])?;
    let Some(line) = goal_report.line.clone() else {
        return Err(unfinished
            .into_iter()
            .chain(["no line reaches the goal"])
            .collect());
    };
    let used = line_use(position, goal, &line).map_err(|why| vec![why])?;
    let solutions = goal_report.solutions.len() + usize::from(goal_report.more);
    let order = goal_report.order_share;
    let actions = moves_of(&line);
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
            used.cards < profile.cards.0,
            "the line uses too few of the solution's cards",
        ),
        (actions < profile.actions_min, "the line takes too few actions"),
        (
            profile.chain.is_some_and(|chained| used.links < chained.links),
            "the line sets off too few links",
        ),
        (
            profile
                .chain
                .is_some_and(|chained| goal_report.near_misses < chained.near_misses),
            "too few lines miss by a little",
        ),
    ]
    .into_iter()
    .filter_map(|(fails, why)| fails.then_some(why))
    .collect();
    if !failed.is_empty() {
        return Err(failed);
    }
    let features = RatingFeatures {
        solution_actions: actions as u32,
        tree_states: report.tree.states,
        distractors: 0,
        chain_links: if profile.chain.is_some() { used.links } else { 0 },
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

/// A line's actions but Submit.
fn moves_of(line: &[Action]) -> usize {
    line.iter()
        .filter(|action| !matches!(action.body, ActionBody::EndTurn))
        .count()
}

/// Whether at most `max` in a hundred of the orders tried won.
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

    /// A hand Unit needs a free lane to be played into.
    fn hand_takes(&self, card: &Card) -> bool {
        let lanes = self.field.len() + self.hand.iter().filter(|held| held.unit).count();
        self.hand.len() < self.hand_room
            && self.cost + card.cost <= PUZZLE_MANA_MAX
            && (!card.unit || lanes < UNIT_ZONES as usize)
    }

    fn fits(&self, card: &Card) -> bool {
        (card.unit && self.field_room()) || self.hand_takes(card)
    }

    fn place(&mut self, card: &'p Card<'c>, rng: &mut Rng) -> bool {
        if card.unit && self.field_room() && rng.int(PERCENT) < self.field_percent {
            self.field.push(card);
        } else if self.hand_takes(card) {
            self.cost += card.cost;
            self.hand.push(card);
        } else if card.unit && self.field_room() {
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
    profile: Profile,
    family: GoalFamily,
    rng: &mut Rng,
    seed: &str,
) -> Result<Dealt, &'static str> {
    let fair: Vec<&Card> = pool
        .iter()
        .filter(|card| !profile.rng_free || card.rng_free)
        .collect();
    if family == GoalFamily::Win {
        return deal_win(&fair, profile, rng, seed);
    }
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
                    card.unit && card.def.base.attack.unwrap_or(0) > 0 && !card.words.contains(CANT_ATTACK)
                })
                .collect(),
        )
    } else {
        (
            PUZZLE_ENEMY_UNITS,
            fair.iter().copied().filter(|card| card.unit).collect(),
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
    let priced: Vec<&Card> = fair.iter().copied().filter(|card| card.cost > 0).collect();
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

/// R8354000: Win's deal. A Unit that wins on its death once its side holds nothing else (Coda Aeterna) stands
/// alone on the field, ready; the hand holds the rest of the tier's fewest solution cards, damage spells that
/// draw and summon nothing, all to be cast; the mana pays for all of them; the enemy holds a Unit whose Attack
/// kills it.
fn deal_win(fair: &[&Card], profile: Profile, rng: &mut Rng, seed: &str) -> Result<Dealt, &'static str> {
    let winners: Vec<&Card> = fair
        .iter()
        .copied()
        .filter(|card| card.unit && card.wins && card.words.contains(PUZZLE_WIN_ON_DEATH_WORD))
        .collect();
    let winner = *rng
        .pick(&winners)
        .ok_or("the pool holds no Unit that wins on its death")?;
    let toughness = winner.def.base.health.unwrap_or(0);
    let spells: Vec<&Card> = fair
        .iter()
        .copied()
        .filter(|card| {
            !card.unit
                && card.cost > 0
                && card.words.contains(PUZZLE_WIN_SPELL_WORD)
                && !PUZZLE_WIN_SPELL_EXCLUDED_WORDS
                    .iter()
                    .any(|word| card.words.contains(word))
        })
        .collect();
    let mut hand: Vec<&Card> = Vec::new();
    let mut cost = 0;
    let mut marks = winner.marks.clone();
    for _ in 1..profile.cards.0 {
        let fits: Vec<&Card> = spells
            .iter()
            .copied()
            .filter(|card| cost + card.cost <= PUZZLE_MANA_MAX)
            .collect();
        let card = pick_weighted(rng, &fits, &marks).ok_or("no spell fits the solution")?;
        cost += card.cost;
        marks.extend(card.marks.iter().cloned());
        hand.push(card);
    }
    let killers: Vec<&Card> = fair
        .iter()
        .copied()
        .filter(|card| card.unit && card.def.base.attack.unwrap_or(0) >= toughness)
        .collect();
    let units: Vec<&Card> = fair.iter().copied().filter(|card| card.unit).collect();
    let mut enemy = vec![
        *rng.pick(&killers)
            .ok_or("the pool holds no Unit to kill the winner")?,
    ];
    for _ in 1..between(rng, PUZZLE_ENEMY_UNITS) {
        enemy.push(*rng.pick(&units).ok_or("the pool holds no unit")?);
    }
    let lanes: Vec<i32> = (1..=UNIT_ZONES).collect();
    let own_lane = *rng.pick(&lanes).ok_or("no lane")?;
    let enemy_lanes = rng.shuffle(&lanes);
    let position = GamePosition {
        seed: seed.to_string(),
        rng_cursor: None,
        turn: PUZZLE_DEAL_TURN,
        active: SOLVER,
        p1: SideSetup {
            hand: Some(hand.iter().map(|card| name(card)).collect()),
            field: Some(vec![field_entry(&winner.def.id, own_lane)]),
            library: Some(Vec::new()),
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
        distractors: 0,
    })
}

/// R8354001: Easy's slack.
fn slack(tier: Tier, rng: &mut Rng) -> i32 {
    if tier == Tier::Easy {
        rng.int(EASY_GOAL_SLACK + 1)
    } else {
        0
    }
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
    tier: Tier,
    rng: &mut Rng,
    spent: &mut Spent,
) -> Result<(Goal, GamePosition), &'static str> {
    let best = |report: &SolveReport| report.best.ok_or("no line ends");
    match family {
        GoalFamily::Lethal => {
            let mut measure = position.clone();
            measure.p2.health = Some(PUZZLE_HEALTH_MAX);
            let most = best(&spent.solve(&measure, None)?)?.enemy_damage;
            let armor = position.p2.armor.unwrap_or(0);
            if most - armor < 1 {
                return Err("no line damages the enemy hero");
            }
            position.p2.health = Some(in_bounds((most - armor - slack(tier, rng)).max(1))?);
            Ok((Goal::Lethal, position))
        }
        GoalFamily::Survive => {
            let mut measure = position.clone();
            measure.p1.health = Some(PUZZLE_HEALTH_MAX);
            let kept = best(&spent.solve(&measure, Some(Goal::Survive))?)?.health;
            let least = PUZZLE_HEALTH_MAX - kept;
            if least < 1 {
                return Err("some line lets no damage through");
            }
            position.p1.health = Some(in_bounds(least + 1 + slack(tier, rng))?);
            Ok((Goal::Survive, position))
        }
        GoalFamily::ReachHealth => {
            let start = position.p1.health.unwrap_or(PUZZLE_DEAL_HEALTH);
            let most = best(&spent.solve(&position, None)?)?.health;
            if most <= start {
                return Err("no line heals the solver's hero");
            }
            let n = (most - slack(tier, rng)).max(start + 1);
            Ok((Goal::ReachHealth { n }, position))
        }
        GoalFamily::ClearBoard => {
            if position.p2.field.as_ref().is_none_or(Vec::is_empty) {
                return Err("the enemy holds no unit");
            }
            if best(&spent.solve(&position, None)?)?.enemy_units > 0 {
                return Err("no line clears the enemy's unit row");
            }
            Ok((Goal::ClearBoard, position))
        }
        GoalFamily::Mirror => {
            let row = reachable_row(&position, rng)?;
            position.p2.field = Some(row);
            Ok((Goal::Mirror, position))
        }
        GoalFamily::Win => {
            let mut measure = position.clone();
            measure.p2.health = Some(PUZZLE_HEALTH_MAX);
            let values = best(&spent.solve(&measure, None)?)?;
            if !values.won {
                return Err("no line wins another way");
            }
            position.p2.health = Some(in_bounds(values.enemy_damage + 1)?);
            Ok((Goal::Win, position))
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

struct LineUse {
    cards: usize,
    links: u32,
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

/// R8354000: the cards the line uses; R9269000: and the links it sets off.
fn line_use(position: &GamePosition, goal: Goal, line: &[Action]) -> Result<LineUse, &'static str> {
    let mut state: GameState = build_puzzle_game(position, goal.stop(PuzzlePolicy::V1))
        .map_err(|_| "the dealt position is refused")?;
    let mut cards: BTreeSet<String> = BTreeSet::new();
    let mut links = 0;
    for action in line {
        let used = match &action.body {
            ActionBody::Play { instance_id, .. }
            | ActionBody::SwitchPosition { instance_id }
            | ActionBody::Activate { instance_id, .. }
            | ActionBody::ActivatePower { instance_id, .. } => Some(instance_id),
            ActionBody::Attack { attacker_id, .. } => Some(attacker_id),
            _ => None,
        };
        if let Some(id) = used {
            cards.insert(id.clone());
            links +=
                u32::from(find_instance(&state, id).is_some_and(|card| card.def_id == PUZZLE_CHAIN_FUSE));
        }
        let standing = chain::volatile(&state);
        let result = reduce(&state, action);
        if result.error.is_some() {
            return Err("the stored line does not fold");
        }
        state = result.state;
        links += standing.saturating_sub(chain::volatile(&state));
    }
    Ok(LineUse {
        cards: cards.len(),
        links,
    })
}
