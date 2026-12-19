//! §17.5, R8354000, R8354001: the puzzle generator.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{
    ShippedCatalog, casts_call_to_chaos, catalog_version, deckable, find_def, is_x_cost_card, query_cost,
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
use jackioh_engine::wire::{Action, ActionBody, AttackHealth, CardDef, CardDefs, CardType, PlayerId};
use serde::{Deserialize, Serialize};

use super::judge::{is_solver_move, unit_row};
use super::rate::{RatingFeatures, rate};
use super::seed::tier_name;
use super::{Goal, Puzzle, PuzzleSolution, SolveReport, Tier, budget_for, judge, solve};
use crate::config::{
    EASY_DISTRACTORS, EASY_GOAL_SLACK, EASY_SOLUTION_CARDS, GENERATOR_MAX_CANDIDATES, HARD_DISTRACTORS,
    HARD_ORDER_SHARE_MAX, HARD_SOLUTION_ACTIONS, HARD_SOLUTION_CARDS, MEDIUM_DISTRACTORS,
    MEDIUM_ORDER_SHARE_MAX, MEDIUM_SOLUTION_CARDS, PUZZLE_ANSWERS, PUZZLE_DEAL_HEALTH, PUZZLE_DEAL_TURN,
    PUZZLE_DEAL_WEIGHT_BASE, PUZZLE_DEAL_WEIGHT_SHARED, PUZZLE_DRAW_WORD, PUZZLE_ENEMY_UNITS,
    PUZZLE_FIELD_PERCENT, PUZZLE_GENERATOR_VERSION, PUZZLE_HEALTH_MAX, PUZZLE_LIBRARY_CARDS,
    PUZZLE_LOG_MAX_ACTIONS, PUZZLE_MANA_MAX, PUZZLE_NICHE_CARDS, PUZZLE_NICHE_KEYWORDS, PUZZLE_NICHE_TAGS,
    PUZZLE_POOL_EXCLUDED_WORDS, PUZZLE_RNG_WORDS, PUZZLE_SURVIVE_ENEMY_UNITS, PUZZLE_SYNERGY_VERBS,
    PUZZLE_WIN_WORDS, SOLVER_SOLUTION_CAP,
};

const SOLVER: PlayerId = PlayerId::P1;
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
struct Profile {
    cards: (usize, usize),
    distractors: (usize, usize),
    unique: bool,
    order_share_max: Option<u32>,
    rng_free: bool,
    niche: bool,
    actions_min: usize,
    used_min: usize,
    budget: u64,
}

fn profile(tier: Tier) -> Option<Profile> {
    let base = |cards, distractors| Profile {
        cards,
        distractors,
        unique: true,
        order_share_max: None,
        rng_free: true,
        niche: false,
        actions_min: 0,
        used_min: usize::MAX,
        budget: budget_for(tier),
    };
    match tier {
        Tier::Easy => Some(Profile {
            unique: false,
            ..base(EASY_SOLUTION_CARDS, EASY_DISTRACTORS)
        }),
        Tier::Medium => Some(Profile {
            order_share_max: Some(MEDIUM_ORDER_SHARE_MAX),
            ..base(MEDIUM_SOLUTION_CARDS, MEDIUM_DISTRACTORS)
        }),
        Tier::Hard => Some(Profile {
            order_share_max: Some(HARD_ORDER_SHARE_MAX),
            rng_free: false,
            niche: true,
            actions_min: HARD_SOLUTION_ACTIONS,
            ..base(HARD_SOLUTION_CARDS, HARD_DISTRACTORS)
        }),
        Tier::HallOfFame => None,
    }
}

struct Card<'a> {
    def: &'a CardDef,
    words: String,
    marks: BTreeSet<String>,
    cost: i32,
    unit: bool,
    niche: bool,
    wins: bool,
    rng_free: bool,
}

/// R8354000: whether `def` is one of Hard's niche cards (by id, tag or keyword).
pub fn is_niche(def: &CardDef) -> bool {
    PUZZLE_NICHE_CARDS.contains(&def.id.as_str())
        || def.tags.iter().any(|tag| PUZZLE_NICHE_TAGS.contains(tag))
        || [&def.base, &def.radiant].into_iter().any(|face| {
            face.keywords
                .iter()
                .any(|keyword| PUZZLE_NICHE_KEYWORDS.contains(&keyword.kind()))
        })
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

fn card_of(def: &CardDef) -> Card<'_> {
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
        niche: is_niche(def),
        wins: def.tags.iter().any(|tag| PUZZLE_NICHE_TAGS.contains(tag))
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
    let (Some(profile), Some(tier_word)) = (profile(tier), tier_name(tier)) else {
        return Err(refuse(
            "the Hall of Fame's puzzles are chosen, not generated".to_string(),
        ));
    };
    let shipped = catalog_at(version).map_err(refuse)?;
    with_shipped(shipped, || {
        // `registered_catalog` ignores the fold.
        let catalog = shipped.map_or_else(registered_catalog, ShippedCatalog::defs);
        let pool: Vec<Card> = puzzle_pool(catalog).into_iter().map(card_of).collect();
        let stream = format!("{seed}:{tier_word}:{}:{DEAL_STREAM}", family.name());
        let mut rng = Rng::new(&stream, 0);
        let mut spent = Spent::default();
        let mut dropped: Vec<String> = Vec::new();
        for k in 0..GENERATOR_MAX_CANDIDATES {
            let candidate_seed = format!("{seed}-{tier_word}-{}-{k}", family.name());
            match candidate(
                &pool,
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
                        catalog_version: catalog_version().to_string(),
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
            reason: format!("no candidate of {GENERATOR_MAX_CANDIDATES} passed its tier's checks"),
            candidates: GENERATOR_MAX_CANDIDATES,
            nodes: spent.nodes,
            dropped,
        })
    })
}

#[derive(Default)]
struct Spent {
    nodes: u64,
}

impl Spent {
    fn solve(
        &mut self,
        position: &GamePosition,
        goal: Option<Goal>,
        budget: u64,
    ) -> Result<SolveReport, &'static str> {
        let report =
            solve(position, goal, PuzzlePolicy::V1, budget).map_err(|_| "the dealt position is refused")?;
        self.nodes += report.nodes_used;
        if report.finished {
            Ok(report)
        } else {
            Err("the search did not finish")
        }
    }
}

type Kept = (Goal, GamePosition, SolveReport, Vec<Action>, RatingFeatures);

/// R8354000, R8354001: one candidate, or why it was dropped.
fn candidate(
    pool: &[Card],
    profile: Profile,
    tier: Tier,
    family: GoalFamily,
    rng: &mut Rng,
    seed: &str,
    spent: &mut Spent,
) -> Result<Kept, &'static str> {
    let dealt = deal(pool, profile, family, rng, seed)?;
    let (goal, position) = set_goal(dealt.position, family, tier, rng, profile.budget, spent)?;
    let report = spent.solve(&position, Some(goal), profile.budget)?;
    let goal_report = report.goal.as_ref().ok_or("the solver reported no goal")?;
    let line = goal_report.line.clone().ok_or("no line reaches the goal")?;
    let solutions = goal_report.solutions.len() + usize::from(goal_report.more);
    if profile.unique && solutions != 1 {
        return Err("more than one winning end state");
    }
    if profile.rng_free && goal_report.drew_rng {
        return Err("a winning line draws from the Rng");
    }
    let share = goal_report.order_share.map_or(0, |share| {
        if share.tried == 0 {
            0
        } else {
            share.won * PERCENT.unsigned_abs() / share.tried
        }
    });
    if let (Some(max), Some(order)) = (profile.order_share_max, goal_report.order_share)
        && order.won * PERCENT.unsigned_abs() > max * order.tried
    {
        return Err("the line's order share is over its tier's cap");
    }
    let used = line_use(&position, goal, &line)?;
    let actions = line
        .iter()
        .filter(|action| !matches!(action.body, ActionBody::EndTurn))
        .count();
    if actions < profile.actions_min {
        return Err("the line takes too few actions");
    }
    if used.cards < profile.cards.0.min(profile.used_min) {
        return Err("the line uses too few of the solution's cards");
    }
    if profile.niche && used.niche == 0 {
        return Err("the line plays no niche card");
    }
    let features = RatingFeatures {
        solution_actions: actions as u32,
        tree_states: report.tree.states,
        distractors: dealt.distractors,
        niche_cards: dealt.niche,
        order_share_percent: share,
        solutions: if goal_report.more {
            SOLVER_SOLUTION_CAP as u32 + 1
        } else {
            goal_report.solutions.len() as u32
        },
    };
    Ok((goal, position, report, line, features))
}

struct Placed<'p, 'c> {
    hand: Vec<&'p Card<'c>>,
    field: Vec<&'p Card<'c>>,
    cost: i32,
    hand_room: usize,
}

impl<'p, 'c> Placed<'p, 'c> {
    fn field_room(&self) -> bool {
        self.field.len() < UNIT_ZONES as usize
    }

    fn hand_takes(&self, card: &Card) -> bool {
        self.hand.len() < self.hand_room && self.cost + card.cost <= PUZZLE_MANA_MAX
    }

    fn fits(&self, card: &Card) -> bool {
        (card.unit && self.field_room()) || self.hand_takes(card)
    }

    fn place(&mut self, card: &'p Card<'c>, rng: &mut Rng) -> bool {
        if card.unit && self.field_room() && rng.int(PERCENT) < PUZZLE_FIELD_PERCENT {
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

struct Dealt {
    position: GamePosition,
    distractors: u32,
    niche: u32,
}

fn between(rng: &mut Rng, (low, high): (usize, usize)) -> usize {
    low + rng.int((high - low + 1) as i32) as usize
}

fn pick_weighted<'p, 'c>(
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

fn name(card: &Card) -> PileSetup {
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
    let count = between(rng, profile.cards);
    let distractors = between(rng, profile.distractors);
    let hand_room = (HAND_CAP as usize).saturating_sub(distractors);
    let mut dealt = Placed {
        hand: Vec::new(),
        field: Vec::new(),
        cost: 0,
        hand_room,
    };
    let mut marks: BTreeSet<String> = BTreeSet::new();
    let first: Option<&Card> = match family {
        GoalFamily::Win => {
            let winners: Vec<&Card> = fair.iter().copied().filter(|card| card.wins).collect();
            Some(
                *rng.pick(&winners)
                    .ok_or("the pool holds no card that wins another way")?,
            )
        }
        _ if profile.niche => {
            let niche: Vec<&Card> = fair.iter().copied().filter(|card| card.niche).collect();
            Some(*rng.pick(&niche).ok_or("the pool holds no niche card")?)
        }
        _ => None,
    };
    if let Some(card) = first {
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
        niche: solution.iter().filter(|card| card.niche).count() as u32,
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
    budget: u64,
    spent: &mut Spent,
) -> Result<(Goal, GamePosition), &'static str> {
    let best = |report: &SolveReport| report.best.ok_or("no line ends");
    match family {
        GoalFamily::Lethal => {
            let mut measure = position.clone();
            measure.p2.health = Some(PUZZLE_HEALTH_MAX);
            let most = best(&spent.solve(&measure, None, budget)?)?.enemy_damage;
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
            let kept = best(&spent.solve(&measure, Some(Goal::Survive), budget)?)?.health;
            let least = PUZZLE_HEALTH_MAX - kept;
            if least < 1 {
                return Err("some line lets no damage through");
            }
            position.p1.health = Some(in_bounds(least + 1 + slack(tier, rng))?);
            Ok((Goal::Survive, position))
        }
        GoalFamily::ReachHealth => {
            let start = position.p1.health.unwrap_or(PUZZLE_DEAL_HEALTH);
            let most = best(&spent.solve(&position, None, budget)?)?.health;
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
            if best(&spent.solve(&position, None, budget)?)?.enemy_units > 0 {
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
            let values = best(&spent.solve(&measure, None, budget)?)?;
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
    niche: u32,
}

/// R8354000: the cards the line uses, and its niche ones.
fn line_use(position: &GamePosition, goal: Goal, line: &[Action]) -> Result<LineUse, &'static str> {
    let mut state: GameState = build_puzzle_game(position, goal.stop(PuzzlePolicy::V1))
        .map_err(|_| "the dealt position is refused")?;
    let mut niche: BTreeSet<String> = BTreeSet::new();
    let mut cards: BTreeSet<String> = BTreeSet::new();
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
        }
        if let Some(id) = used
            && let Some(card) = find_instance(&state, id)
            && find_def(Some(&state), &card.def_id).is_some_and(is_niche)
        {
            niche.insert(id.clone());
        }
        let result = reduce(&state, action);
        if result.error.is_some() {
            return Err("the stored line does not fold");
        }
        state = result.state;
    }
    Ok(LineUse {
        cards: cards.len(),
        niche: niche.len() as u32,
    })
}
