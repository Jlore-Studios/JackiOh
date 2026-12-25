//! §17.5, R9269000: the chain deals of a Hard puzzle and of the Hall of Fame's candidates. A small board where
//! Deaths go off is dealt at random, its whole turn is walked, and the goal's numbers are set where only the best
//! lines end: the enemy's health at the most any line deals, and the solver's one above what the best of those
//! costs, so a line that sets off one blast too many loses the hero and one too few falls short.

use std::collections::BTreeMap;

use jackioh_engine::catalog::find_def;
use jackioh_engine::config::UNIT_ZONES;
use jackioh_engine::position::{FieldEntry, FieldSetup, GamePosition, SideSetup};
use jackioh_engine::rng::Rng;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{Action, AttackHealth, PlayerId};

use super::generate::{Card, Dealt, SOLVER, between, name};
use super::judge::unit_row;
use super::plain::PlainSpell;
use super::solve::{FamilyValues, line_wins};
use super::tight::{Placed, Stock, blank, stock};
use super::{Goal, GoalFamily};
use crate::config::{
    ChainSize, PUZZLE_CHAIN_ATTACK_MAX, PUZZLE_CHAIN_FUSE, PUZZLE_CHAIN_FUSE_PERCENT, PUZZLE_CHAIN_GROWTH,
    PUZZLE_CHAIN_HEALTH_MAX, PUZZLE_CHAIN_UNIT_PERCENT, PUZZLE_CHAIN_UNITS, PUZZLE_DEAL_HEALTH,
    PUZZLE_DEAL_TURN, PUZZLE_HEALTH_MAX, PUZZLE_MANA_MAX,
};
use jackioh_engine::config::PERCENT;

struct Kit<'p, 'c> {
    volatile: Vec<&'p Card<'c>>,
    fuses: Vec<&'p Card<'c>>,
    stock: Stock<'p, 'c>,
    spells: Vec<&'p Card<'c>>,
}

fn kit<'p, 'c>(state: &GameState, pool: &'p [Card<'c>], pieces: &'p [Card<'c>]) -> Kit<'p, 'c> {
    let small = |card: &&Card| card.def.base.attack.unwrap_or(0) <= PUZZLE_CHAIN_ATTACK_MAX;
    let mut stock = stock(state, pool);
    for row in [&mut stock.fighters, &mut stock.walls, &mut stock.foes] {
        row.retain(small);
    }
    let spells = stock
        .spells
        .iter()
        .filter(|(_, spell)| {
            matches!(
                spell,
                PlainSpell::Damage { lifesteal: false, .. }
                    | PlainSpell::Buff { .. }
                    | PlainSpell::Set { .. }
            )
        })
        .map(|(card, _)| *card)
        .filter(|card| card.cost > 0)
        .collect();
    Kit {
        volatile: pieces
            .iter()
            .filter(|card| PUZZLE_CHAIN_UNITS.contains(&card.def.id.as_str()))
            .collect(),
        fuses: pieces
            .iter()
            .filter(|card| card.def.id == PUZZLE_CHAIN_FUSE)
            .collect(),
        stock,
        spells,
    }
}

/// A row of `count` Units, one of them volatile at least and the next one of `second` when that holds any, each
/// with some of its health gone if it is `hurt`.
fn row<'p, 'c>(
    kit: &Kit<'p, 'c>,
    (plain, second): (&[&'p Card<'c>], &[&'p Card<'c>]),
    count: usize,
    hurt: bool,
    rng: &mut Rng,
) -> Result<Vec<Placed<'p, 'c>>, &'static str> {
    let mut row = Vec::new();
    for at in 0..count {
        let volatile = at == 0 || rng.int(PERCENT) < PUZZLE_CHAIN_UNIT_PERCENT;
        let from = if at == 1 && !second.is_empty() {
            second
        } else if volatile {
            &kit.volatile
        } else {
            plain
        };
        let card = *rng.pick(from).ok_or("the pool holds no unit")?;
        let mut unit = Placed::printed(card);
        // A Unit is dealt wounded rather than resized, so its face still says what it is.
        if hurt || unit.health > PUZZLE_CHAIN_HEALTH_MAX {
            let left = 1 + rng.int(unit.health.min(PUZZLE_CHAIN_HEALTH_MAX));
            unit.damage = unit.health - left;
        }
        row.push(unit);
    }
    Ok(row)
}

/// The volatile Units standing, of both sides.
pub(super) fn volatile(state: &GameState) -> u32 {
    [PlayerId::P1, PlayerId::P2]
        .into_iter()
        .flat_map(|player| unit_row(state, player))
        .flatten()
        .filter(|card| PUZZLE_CHAIN_UNITS.contains(&card.def_id.as_str()))
        .count() as u32
}

/// A board with both heroes at `PUZZLE_HEALTH_MAX`, for its turn to be walked before `numbers` sets them.
pub(super) fn deal(
    (pool, pieces): (&[Card], &[Card]),
    size: ChainSize,
    family: GoalFamily,
    rng: &mut Rng,
    seed: &str,
) -> Result<Dealt, &'static str> {
    let blank = blank()?;
    let kit = kit(&blank, pool, pieces);
    let count = between(rng, size.own);
    let own = row(&kit, (&kit.stock.fighters, &[]), count, true, rng)?;
    // A wall in the way, or every line at the enemy hero is every attack at it.
    let walls: &[&Card] = if family == GoalFamily::Lethal {
        &kit.stock.walls
    } else {
        &[]
    };
    let foes: Vec<&Card> = kit.stock.foes.iter().chain(&kit.stock.walls).copied().collect();
    let enemy = row(&kit, (&foes, walls), between(rng, size.enemy), false, rng)?;
    let mut hand: Vec<&Card> = Vec::new();
    for _ in 0..between(rng, size.moves).saturating_sub(count) {
        let from = if rng.int(PERCENT) < PUZZLE_CHAIN_FUSE_PERCENT {
            &kit.fuses
        } else {
            &kit.spells
        };
        hand.push(*rng.pick(from).ok_or("the pool holds no spell")?);
    }
    let total: i32 = hand.iter().map(|card| card.cost).sum();
    let dearest = hand.iter().map(|card| card.cost).max().unwrap_or(0);
    // One card too many, and nothing says which.
    let mana = if hand.len() == 1 {
        total
    } else {
        total - 1 - rng.int(dearest.max(1))
    };
    if !(1..=PUZZLE_MANA_MAX).contains(&mana) {
        return Err("the hand's cost leaves no mana to deal");
    }
    let lanes: Vec<i32> = (1..=UNIT_ZONES).collect();
    let mut placed = |units: &[Placed]| {
        let lanes = rng.shuffle(&lanes);
        units
            .iter()
            .zip(lanes)
            .map(|(unit, lane)| unit.setup(lane))
            .collect()
    };
    let (own, enemy) = (placed(&own), placed(&enemy));
    Ok(Dealt {
        position: GamePosition {
            seed: seed.to_string(),
            rng_cursor: None,
            turn: PUZZLE_DEAL_TURN,
            active: SOLVER,
            p1: SideSetup {
                hand: Some(hand.into_iter().map(name).collect()),
                field: Some(own),
                library: Some(Vec::new()),
                health: Some(PUZZLE_HEALTH_MAX),
                mana: Some(mana),
                ..SideSetup::default()
            },
            p2: SideSetup {
                field: Some(enemy),
                health: Some(PUZZLE_HEALTH_MAX),
                ..SideSetup::default()
            },
        },
        distractors: 0,
    })
}

/// R9269000: each line of the whole turn that reaches `goal`, and `position` with both heroes' health where that line
/// leaves none to spare: the lines that do the most, or cost the least, first.
pub(super) fn targets(
    position: &GamePosition,
    goal: Goal,
    outcomes: &BTreeMap<FamilyValues, Vec<Vec<Action>>>,
) -> Vec<(GamePosition, Vec<Action>)> {
    let cost = |values: &FamilyValues| PUZZLE_HEALTH_MAX - values.health;
    let mut reached: Vec<_> = outcomes
        .iter()
        .filter(|(values, _)| match goal {
            Goal::Lethal => values.enemy_damage > 0,
            _ => values.enemy_units == 0,
        })
        .collect();
    reached.sort_by_key(|(values, _)| match goal {
        Goal::Lethal => (-values.enemy_damage, cost(values)),
        _ => (0, cost(values)),
    });
    reached
        .into_iter()
        .flat_map(|(values, paths)| paths.iter().map(move |path| (values, path)))
        .map(|(values, path)| {
            let mut position = position.clone();
            position.p1.health = Some(cost(values) + 1);
            position.p2.health = Some(if goal == Goal::Lethal {
                values.enemy_damage
            } else {
                PUZZLE_DEAL_HEALTH
            });
            (position, path.clone())
        })
        .collect()
}

/// Where a tightening takes a point from the solver.
#[derive(Clone, Copy)]
enum Turn {
    OwnHero,
    Own(usize),
    Enemy(usize),
}

/// `position` with one point less to spare at `turn`; `None` where there is none to take.
fn turned(position: &GamePosition, turn: Turn) -> Option<GamePosition> {
    let mut position = position.clone();
    match turn {
        Turn::OwnHero => {
            let health = position.p1.health.as_mut().filter(|health| **health > 1)?;
            *health -= 1;
        }
        Turn::Own(at) => {
            let (unit, health) = standing(position.p1.field.as_mut()?.get_mut(at)?)?;
            let damage = unit.damage.unwrap_or(0) + 1;
            unit.damage = (damage < health).then_some(damage);
            unit.damage?;
        }
        Turn::Enemy(at) => {
            let (unit, health) = standing(position.p2.field.as_mut()?.get_mut(at)?)?;
            match unit.damage {
                Some(damage) => unit.damage = (damage > 1).then_some(damage - 1),
                None => {
                    let printed = &find_def(None, unit.card.def.as_deref()?)?.base;
                    let (attack, first) = (printed.attack?, printed.health?);
                    if health - first >= PUZZLE_CHAIN_GROWTH {
                        return None;
                    }
                    unit.stats_override = Some(AttackHealth {
                        attack: unit.stats_override.map_or(attack, |stats| stats.attack),
                        health: health + 1,
                    });
                }
            }
        }
    }
    Some(position)
}

/// A dealt Unit and the health it has unhurt.
fn standing(field: &mut FieldSetup) -> Option<(&mut FieldEntry, i32)> {
    let FieldSetup::Entry(unit) = field else {
        return None;
    };
    let health = match unit.stats_override {
        Some(stats) => stats.health,
        None => find_def(None, unit.card.def.as_deref()?)?.base.health?,
    };
    Some((unit, health))
}

/// R9269000: takes the slack out of `position` a point at a time, keeping each point `line` still wins without, so
/// as few other lines as can be still do.
pub(super) fn tighten(position: &GamePosition, goal: Goal, line: &[Action], rng: &mut Rng) -> GamePosition {
    let units = |side: &SideSetup| side.field.as_ref().map_or(0, Vec::len);
    let mut position = position.clone();
    let mut turns = vec![Turn::OwnHero];
    turns.extend((0..units(&position.p1)).map(Turn::Own));
    turns.extend((0..units(&position.p2)).map(Turn::Enemy));
    while !turns.is_empty() {
        let at = rng.int(turns.len() as i32) as usize;
        match turned(&position, turns[at]) {
            Some(tighter) if line_wins(&tighter, goal, line) => position = tighter,
            _ => {
                turns.remove(at);
            }
        }
    }
    position
}
