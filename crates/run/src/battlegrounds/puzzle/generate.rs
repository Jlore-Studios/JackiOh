//! R9972001: the generator. A position is one seat's shop as it opened in a lobby of bots, against another seat's
//! warband as that shop closed, and the solver says what puzzle there is in it.

use jackioh_engine::rng::Rng;
use serde::{Deserialize, Serialize};

use super::super::bot::bg_bot_step;
use super::super::content::{BgContent, BgFilter, BgKind, BgPick, BgTiers, copies_to_fuse};
use super::super::rules::Table;
use super::super::shop::{gained_of, passives};
use super::super::{
    BgAction, BgCard, BgEntry, BgOutcome, BgPhase, BgSeat, BgSeatSetup, BgSetup, BgState, BgStep, bg_create,
    bg_step,
};
use super::lessons::{BgPuzzleLesson, Trial, bots_turn, closed, told, units_left};
use super::luck::is_certain;
use super::solve::{Bout, Ending, Held, Walk, told_apart};
use super::{
    BgPuzzle, BgPuzzleCard, BgPuzzleFind, BgPuzzleGoal, BgPuzzleOffer, BgPuzzlePosition, BgPuzzleShop,
    BgPuzzleSide, Turn, bg_position_seeds, bg_puzzle_version,
};
use crate::config::{
    BG_BACKROW_UNITS, BG_BOT_NOISE, BG_FIND_OPTIONS, BG_HERO_HEALTH, BG_LANES, BG_PUZZLE_ANSWERS_MOST,
    BG_PUZZLE_CLOSE, BG_PUZZLE_CLOSE_FIGHTS, BG_PUZZLE_DEAL_EASY, BG_PUZZLE_DEAL_HARD, BG_PUZZLE_DEAL_MEDIUM,
    BG_PUZZLE_ENEMY_ROUNDS, BG_PUZZLE_LOBBY_SEATS, BG_PUZZLE_RATING_PER_ANSWER,
    BG_PUZZLE_RATING_PER_DOUBLING, BG_PUZZLE_RATING_PER_MOVE, BG_PUZZLE_UNITS_LEAST, BG_TIER_MAX,
    BgPuzzleDeal,
};
use crate::puzzle::{Tier, band, tier_name};

/// How a puzzle's answer was proven.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgPuzzleProof {
    /// The moves of the shortest answer. Every shorter line was tried.
    pub moves: usize,
    /// The different warbands that answer it in so many, lanes apart.
    pub warbands: usize,
    /// The different states of the turn that deep.
    pub states: usize,
}

/// A puzzle with its answer, for whoever stores it. A client is sent `puzzle` alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgGenerated {
    pub seed: String,
    pub tier: Tier,
    pub rating: i32,
    pub puzzle: BgPuzzle,
    pub solution: Vec<BgAction>,
    /// `solution` in words.
    pub told: Vec<String>,
    pub lessons: Vec<BgPuzzleLesson>,
    /// Why it is a puzzle.
    pub why: String,
    pub proof: BgPuzzleProof,
}

/// Why a seed made no puzzle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgPuzzleRefused {
    pub reason: String,
    pub lobbies: u32,
    pub steps: u64,
    pub fights: u64,
}

/// R9972003: the moves, rounds and budgets of a tier. The Hall of Fame's puzzles are chosen by people.
pub(super) fn deal_of(tier: Tier) -> Option<&'static BgPuzzleDeal> {
    match tier {
        Tier::Easy => Some(&BG_PUZZLE_DEAL_EASY),
        Tier::Medium => Some(&BG_PUZZLE_DEAL_MEDIUM),
        Tier::Hard => Some(&BG_PUZZLE_DEAL_HARD),
        Tier::HallOfFame => None,
    }
}

/// R9972003: the tier's lowest, more for each move past its fewest and each doubling of the states walked, less for
/// each answer past the first, within the tier's band.
pub(super) fn rating(proof: &BgPuzzleProof, tier: Tier) -> i32 {
    let (low, high) = band(tier);
    let fewest = deal_of(tier).map_or(0, |deal| deal.moves.0);
    let past = proof.moves.saturating_sub(fewest) as i32;
    let doublings = proof.states.max(1).ilog2() as i32;
    let extra = proof.warbands.saturating_sub(1) as i32;
    let raw = low + BG_PUZZLE_RATING_PER_MOVE * past + BG_PUZZLE_RATING_PER_DOUBLING * doublings
        - BG_PUZZLE_RATING_PER_ANSWER * extra;
    raw.clamp(low, high)
}

/// One seat of a lobby in the round a puzzle is taken from.
struct Seat {
    /// Its shop as it opened, the enemy still to be written.
    opened: BgPuzzlePosition,
    /// Its warband as that shop closed, and as the next ones did.
    closed: Vec<BgPuzzleSide>,
}

fn is_a_pick(action: &BgAction) -> bool {
    matches!(
        action,
        BgAction::PickAugment { .. } | BgAction::SwapAugment { .. } | BgAction::PickFind { .. }
    )
}

/// The seats of the lobby called `name` in `round`, none when it ends before.
fn seats_of(name: &str, round: i32, deal: &BgPuzzleDeal, content: &BgContent) -> Result<Vec<Seat>, String> {
    let bot = |seat| BgSeatSetup {
        name: format!("P{seat}"),
        bot: Some(BG_BOT_NOISE.len()),
        ..BgSeatSetup::default()
    };
    let setup = BgSetup {
        seed: name.to_string(),
        seats: (0..BG_PUZZLE_LOBBY_SEATS).map(bot).collect(),
        ..BgSetup::default()
    };
    let mut state = bg_create(&setup, content)?;
    let mut opened: Vec<Option<BgPuzzlePosition>> = vec![None; BG_PUZZLE_LOBBY_SEATS];
    let mut closed: Vec<Vec<BgPuzzleSide>> = vec![Vec::new(); BG_PUZZLE_LOBBY_SEATS];
    while let Some(step) = bg_bot_step(&state, content) {
        if state.round >= round && state.phase == BgPhase::Shop {
            match &step {
                // The seats act one after another, so each is looked at before its own first action.
                BgStep::Act { seat, action }
                    if state.round == round && !is_a_pick(action) && opened[*seat].is_none() =>
                {
                    opened[*seat] = Some(opening(&state, *seat, deal, content)?);
                }
                BgStep::EndPhase => {
                    for (seat, closed) in closed.iter_mut().enumerate() {
                        if state.seats[seat].alive() {
                            let mut table = Table::new(&state, content, state.steps + 1, "");
                            table.close_shop(seat);
                            closed.push(side_of(table.seat(seat), false, content));
                        }
                    }
                    if state.round + 1 == round + BG_PUZZLE_ENEMY_ROUNDS {
                        break;
                    }
                }
                _ => {}
            }
        }
        let salt = state.steps.to_string();
        state = bg_step(&state, content, &BgEntry { salt, step })?;
    }
    let seats = opened.into_iter().zip(closed);
    Ok(seats
        .filter_map(|(opened, closed)| {
            Some(Seat {
                opened: opened?,
                closed,
            })
        })
        .collect())
}

/// `card` as a position writes it, if one can. What a tribe's standing gains and the spells cast gave an enemy is
/// written as its own.
fn written(own: &BgSeat, card: &BgCard, solver: bool, content: &BgContent) -> Option<BgPuzzleCard> {
    if card.dormant > 0 || !is_certain(content, &card.id, solver) {
        return None;
    }
    let plain = BgPuzzleCard {
        id: card.id.clone(),
        ..BgPuzzleCard::default()
    };
    if !content.units.contains_key(&card.id) {
        return Some(plain);
    }
    // A position writes the spells its solver cast, which count again there.
    let fed = BgSeat {
        spells_cast: if solver { 0 } else { own.spells_cast },
        ..own.clone()
    };
    let (attack, health) = gained_of(content, &fed, card);
    Some(BgPuzzleCard {
        radiant: card.radiant,
        attack: attack.max(0),
        health: health.max(0),
        keywords: card.keywords.clone(),
        find_tier: card.find_tier,
        ..plain
    })
}

/// A side less what would leave its shop to luck.
fn side_of(own: &BgSeat, solver: bool, content: &BgContent) -> BgPuzzleSide {
    let row = |row: &[Option<BgCard>]| -> Vec<Option<BgPuzzleCard>> {
        row.iter()
            .map(|card| written(own, card.as_ref()?, solver, content))
            .collect()
    };
    let hero = own.hero.clone().filter(|hero| is_certain(content, hero, solver));
    let hero = hero.or_else(|| {
        let mut others = content.heroes.keys();
        others.find(|hero| is_certain(content, hero, solver)).cloned()
    });
    BgPuzzleSide {
        tier: own.tier,
        health: own.health.min(BG_HERO_HEALTH),
        armor: own.armor,
        hero: hero.unwrap_or_default(),
        augments: own
            .augments
            .iter()
            .map(|held| held.id.clone())
            .filter(|id| is_certain(content, id, solver))
            .collect(),
        board: row(&own.board),
        backrow: row(&own.backrow),
    }
}

/// The shop `own` is shown, its first `most` Units.
fn shop_of(own: &BgSeat, most: usize, content: &BgContent) -> BgPuzzleShop {
    let certain = |card: &&BgCard| is_certain(content, &card.id, true);
    let named = |card: &Option<BgCard>| card.as_ref().filter(certain).map(|card| card.id.clone());
    BgPuzzleShop {
        units: own
            .shop
            .units
            .iter()
            .filter(certain)
            .take(most)
            .map(|card| BgPuzzleOffer {
                id: card.id.clone(),
                attack: card.attack,
                health: card.health,
                less: card.less,
            })
            .collect(),
        spell: named(&own.shop.spell),
        backrow: named(&own.shop.backrow),
    }
}

/// `seat`'s shop as it stands, with what its next refreshes and a fused copy's find would have shown.
fn opening(
    state: &BgState,
    seat: usize,
    deal: &BgPuzzleDeal,
    content: &BgContent,
) -> Result<BgPuzzlePosition, String> {
    let own = &state.seats[seat];
    let mut table = Table::new(state, content, state.steps + 1, "");
    let mut refreshes = Vec::new();
    for _ in 0..deal.refreshes {
        table.stock(seat);
        refreshes.push(shop_of(table.seat(seat), deal.shop, content));
    }
    let hand: Vec<BgPuzzleCard> = own
        .hand
        .iter()
        .filter_map(|card| written(own, card, true, content))
        .take(deal.hand)
        .collect();
    let mut position = BgPuzzlePosition {
        round: state.round,
        gold: own.gold,
        solver: side_of(own, true, content),
        enemy: BgPuzzleSide::default(),
        hand,
        shop: shop_of(own, deal.shop, content),
        refreshes,
        finds: Vec::new(),
        tier_up_less: own.tier_up_less,
        free_refreshes: own.counts.free_refreshes,
        streak: own.streak,
        wins: own
            .results
            .iter()
            .filter(|result| result.outcome == BgOutcome::Won)
            .count() as i32,
        spells_cast: own.spells_cast,
    };
    if let Some(tier) = find_due(&position, own, content) {
        let pick = BgPick {
            kind: BgKind::Unit,
            tiers: BgTiers::Exactly(tier),
            filter: BgFilter::default(),
            perfect: false,
        };
        let mut skip: Vec<String> = content
            .units
            .keys()
            .filter(|id| !is_certain(content, id, true))
            .cloned()
            .collect();
        let mut options = Vec::new();
        while options.len() < BG_FIND_OPTIONS {
            let Some(id) = table.draw(seat, &pick, &skip) else {
                break;
            };
            if content.units[&id].tier != tier {
                break;
            }
            skip.push(id.clone());
            options.push(id);
        }
        if !options.is_empty() {
            position.finds.push(BgPuzzleFind { tier, options });
        }
    }
    Ok(position)
}

/// The tier of the find the turn may come to: a fused copy's in hand, or that of a set it could complete.
fn find_due(position: &BgPuzzlePosition, own: &BgSeat, content: &BgContent) -> Option<i32> {
    if let Some(tier) = position.hand.iter().find_map(|card| card.find_tier) {
        return Some(tier);
    }
    let rows = position
        .solver
        .board
        .iter()
        .chain(&position.solver.backrow)
        .flatten();
    let held = rows.chain(&position.hand).filter(|card| !card.radiant);
    let shops = std::iter::once(&position.shop).chain(&position.refreshes);
    let shown = shops.flat_map(|shop| &shop.units).map(|unit| unit.id.as_str());
    let ids: Vec<&str> = held.map(|card| card.id.as_str()).chain(shown).collect();
    let held = passives(content, own);
    let whole = ids.iter().any(|id| {
        let copies = ids.iter().filter(|other| other == &id).count();
        let tier = content.units.get(*id).map(|unit| unit.tier);
        tier.is_some_and(|tier| copies >= copies_to_fuse(&held, tier))
    });
    whole.then(|| (own.tier + 1).min(BG_TIER_MAX))
}

/// The solver's shop against one enemy.
struct Rival<'c> {
    puzzle: BgPuzzle,
    start: Turn<'c>,
    bout: Bout<'c>,
}

/// The warbands that take so many moves, and the states of the turn that deep.
struct Layer {
    endings: Vec<Ending>,
    states: usize,
}

struct Search<'c> {
    content: &'c BgContent,
    seed: String,
    tier: Tier,
    deal: &'static BgPuzzleDeal,
    steps: u64,
    fights: u64,
}

/// A puzzle of `tier`, as a pure function of the seed, the tier, the content and the build. It is judged and rated
/// before it is given, and is never generated again: whoever wants it keeps it.
pub fn bg_puzzle_generate(
    seed: &str,
    tier: Tier,
    content: &BgContent,
) -> Result<BgGenerated, BgPuzzleRefused> {
    let refused = |reason: String, lobbies, steps, fights| BgPuzzleRefused {
        reason,
        lobbies,
        steps,
        fights,
    };
    let Some((deal, tier_name)) = deal_of(tier).zip(tier_name(tier)) else {
        return Err(refused("No Hall of Fame puzzle is generated.".into(), 0, 0, 0));
    };
    let mut search = Search {
        content,
        seed: seed.to_string(),
        tier,
        deal,
        steps: 0,
        fights: 0,
    };
    let mut lobbies = 0;
    while lobbies < deal.lobbies && search.steps < deal.steps && search.fights < deal.fights {
        let name = format!("bg-{tier_name}-{seed}-{lobbies}");
        lobbies += 1;
        match search.lobby(&name) {
            Ok(Some(made)) => return Ok(made),
            Ok(None) => {}
            Err(reason) => return Err(refused(reason, lobbies, search.steps, search.fights)),
        }
    }
    Err(refused(
        "None of its lobbies held a puzzle.".into(),
        lobbies,
        search.steps,
        search.fights,
    ))
}

impl<'c> Search<'c> {
    fn lobby(&mut self, name: &str) -> Result<Option<BgGenerated>, String> {
        let mut rng = Rng::new(name, 0);
        let (first, last) = self.deal.rounds;
        let round = first + rng.int(last - first + 1);
        let seats = seats_of(name, round, self.deal, self.content)?;
        let order: Vec<usize> = rng.shuffle(&(0..seats.len()).collect::<Vec<usize>>());
        for solver in &order {
            let others = order.iter().filter(|seat| *seat != solver);
            let enemies = others.flat_map(|seat| &seats[*seat].closed);
            let rivals: Vec<Rival<'c>> = enemies
                .filter_map(|enemy| self.rival(&seats[*solver].opened, enemy))
                .collect();
            if let Some(made) = self.position(rivals) {
                return Ok(Some(made));
            }
        }
        Ok(None)
    }

    /// The solver's shop against that enemy; none where a warband is too small, a position cannot hold it, or the
    /// strongest bot's own turn hardly ever wins or loses: a search that long needs a fight that can go either way.
    fn rival(&mut self, solver: &BgPuzzlePosition, enemy: &BgPuzzleSide) -> Option<Rival<'c>> {
        let units = |side: &BgPuzzleSide| {
            let fielded = side.board.iter().chain(&side.backrow).flatten();
            fielded
                .filter(|card| self.content.units.contains_key(&card.id))
                .count()
        };
        if units(enemy) < BG_PUZZLE_UNITS_LEAST || units(&solver.solver) == 0 {
            return None;
        }
        let position = BgPuzzlePosition {
            enemy: enemy.clone(),
            ..solver.clone()
        };
        let puzzle = BgPuzzle {
            version: bg_puzzle_version(self.content),
            seeds: bg_position_seeds(&position),
            position,
            goal: BgPuzzleGoal::Win,
        };
        let start = Turn::open(&puzzle, self.content).ok()?;
        let mut bout = Bout::new(self.content, start.fielded().p2, &puzzle.seeds);
        let bots = closed(&start, &bots_turn(&start))?.fielded().p1;
        let won = bout.wins(&bots, BG_PUZZLE_CLOSE_FIGHTS);
        let (least, most) = BG_PUZZLE_CLOSE;
        self.fights += bout.fights;
        if !(least..=most).contains(&won) {
            return None;
        }
        Some(Rival { puzzle, start, bout })
    }

    /// Walks the solver's side once and looks for a puzzle of the tier against each rival.
    fn position(&mut self, rivals: Vec<Rival<'c>>) -> Option<BgGenerated> {
        let mut walk = Walk::new(&rivals.first()?.start, BgPuzzleGoal::Win);
        let steps = self.deal.walk.min(self.deal.steps.saturating_sub(self.steps));
        let mut layers: Vec<Layer> = Vec::new();
        while layers.len() <= self.deal.moves.1 && !walk.is_over() && !walk.outgrows(steps) {
            let endings = walk.deepen(steps);
            if walk.cut {
                break;
            }
            layers.push(Layer {
                endings,
                states: walk.states(),
            });
        }
        self.steps += walk.steps;
        rivals
            .into_iter()
            .find_map(|rival| self.against(rival, &walk, &layers))
    }

    /// The warbands that keep the most Units in every fight among those that take as many moves as the tier asks, if
    /// none that takes fewer keeps as many: the first layer that holds one holds the shortest answers.
    fn against(&mut self, mut rival: Rival<'c>, walk: &Walk<'c>, layers: &[Layer]) -> Option<BgGenerated> {
        let (early, late) = layers.split_at_checked(self.deal.moves.0)?;
        let mut shorter = early.iter().rev().flat_map(|layer| &layer.endings);
        // A goal of fewer Units left has a shorter answer, or too many.
        let mut least = 1;
        let mut found: Vec<&Ending> = Vec::new();
        let mut at = 0;
        for (past, layer) in late.iter().enumerate() {
            let moves = early.len() + past;
            for ending in &layer.endings {
                // Of the best so far, only its first layer's are the shortest.
                let bar = least + usize::from(!found.is_empty() && at != moves);
                let Some(left) = self.left(&mut rival, ending, bar) else {
                    continue;
                };
                if left > least {
                    found.clear();
                    least = left;
                }
                // One that did not keep so many will not keep more, so each is asked until it misses, and no more.
                if let Some(held) = shorter.find_map(|ending| self.left(&mut rival, ending, least)) {
                    found.clear();
                    least = held + 1;
                    continue;
                }
                at = moves;
                found.push(ending);
                if told_apart(found.iter().copied()).len() > BG_PUZZLE_ANSWERS_MOST {
                    found.clear();
                    least += 1;
                }
            }
        }
        let states = layers.get(at).filter(|_| !found.is_empty())?.states;
        self.puzzle(rival, walk, (at, states), least, &found)
    }

    /// The Units a warband keeps at least in every fight, if `bar` at least.
    fn left(&mut self, rival: &mut Rival<'c>, ending: &Ending, bar: usize) -> Option<usize> {
        let before = rival.bout.fights;
        let held = rival.bout.least(&ending.warband, bar, u64::MAX, units_left);
        self.fights += rival.bout.fights - before;
        match held {
            Held::Always(left) => Some(left.min(BG_LANES + BG_BACKROW_UNITS)),
            Held::Missed | Held::Cut => None,
        }
    }

    /// The puzzle to keep `least` Units, if it is a good one (R9972002).
    fn puzzle(
        &mut self,
        mut rival: Rival<'c>,
        walk: &Walk<'c>,
        (moves, states): (usize, usize),
        least: usize,
        answers: &[&Ending],
    ) -> Option<BgGenerated> {
        let apart = told_apart(answers.iter().copied());
        if apart.len() > BG_PUZZLE_ANSWERS_MOST {
            return None;
        }
        let sold = answers.iter().all(|ending| !ending.unsold);
        let logs: Vec<Vec<BgAction>> = apart.iter().map(|(ending, _)| walk.log_of(ending)).collect();
        let bot = self.tier != Tier::Easy;
        let before = rival.bout.fights;
        let mut trial = Trial {
            content: self.content,
            start: &rival.start,
            bout: &mut rival.bout,
            least,
        };
        let lessons = if trial.is_obvious(bot) {
            Vec::new()
        } else {
            trial.lessons(&logs, sold)
        };
        let why = trial.why(bot, &lessons);
        self.fights += rival.bout.fights - before;
        if lessons.is_empty() {
            return None;
        }
        let proof = BgPuzzleProof {
            moves,
            warbands: apart.len(),
            states,
        };
        let goal = if least == 1 {
            BgPuzzleGoal::Win
        } else {
            BgPuzzleGoal::WinWith { units: least }
        };
        Some(BgGenerated {
            seed: self.seed.clone(),
            tier: self.tier,
            rating: rating(&proof, self.tier),
            puzzle: BgPuzzle { goal, ..rival.puzzle },
            told: told(&rival.start, self.content, &logs[0]),
            solution: logs[0].clone(),
            why,
            lessons,
            proof,
        })
    }
}
