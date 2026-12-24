//! §17.5, R8445002: the tight deals of a Medium or Hard puzzle. A plan is dealt first (which card hits what),
//! from plain cards alone (R8445000), and the enemy's numbers are set so the plan spends every point it deals;
//! whether another line reaches the goal is the solver's to say.

use std::collections::BTreeSet;

use jackioh_engine::position::{DefRef, FieldEntry, FieldSetup, GamePosition, PileSetup, SideSetup};
use jackioh_engine::puzzle::{PuzzleStop, build_puzzle_game};
use jackioh_engine::rng::Rng;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{AttackHealth, KeywordKind, Position, armor_of};

use super::generate::{Card, Dealt, Profile, SOLVER, between, name, pick_weighted};
use super::hits::{FELLS, Hit, Mark, lands, ways};
use super::plain::{PlainSpell, Seat, plain_play, plain_spell, plain_unit, wins_dying};
use super::{Goal, GoalFamily};
use crate::config::{
    DEFENSE_ARMOR, PUZZLE_DEAL_HEALTH, PUZZLE_DEAL_TURN, PUZZLE_ENEMY_UNITS, PUZZLE_HEALTH_MAX,
    PUZZLE_MANA_MAX, PUZZLE_TIGHT_DAMAGE, PUZZLE_TIGHT_DRAIN_ATTACK, PUZZLE_TIGHT_DRAINERS,
    PUZZLE_TIGHT_GROUPS, PUZZLE_TIGHT_SPARE_HEALTH, PUZZLE_TIGHT_TRIES,
};
use jackioh_engine::config::{PERCENT, UNIT_ZONES};

#[derive(Clone)]
struct Placed<'p, 'c> {
    card: &'p Card<'c>,
    attack: i32,
    health: i32,
    damage: i32,
    position: Position,
}

impl<'p, 'c> Placed<'p, 'c> {
    fn printed(card: &'p Card<'c>) -> Placed<'p, 'c> {
        Placed {
            card,
            attack: card.def.base.attack.unwrap_or(0),
            health: card.def.base.health.unwrap_or(0),
            damage: 0,
            position: Position::Atk,
        }
    }

    fn setup(&self, lane: i32) -> FieldSetup {
        let printed = (self.card.def.base.attack, self.card.def.base.health);
        FieldSetup::Entry(FieldEntry {
            card: DefRef {
                def: Some(self.card.def.id.clone()),
                def_id: None,
            },
            lane: Some(lane),
            position: (self.position != Position::Atk).then_some(self.position),
            damage: (self.damage > 0).then_some(self.damage),
            stats_override: (printed != (Some(self.attack), Some(self.health))).then_some(AttackHealth {
                attack: self.attack,
                health: self.health,
            }),
            ..FieldEntry::default()
        })
    }
}

struct Stock<'p, 'c> {
    fighters: Vec<&'p Card<'c>>,
    drainers: Vec<&'p Card<'c>>,
    walls: Vec<&'p Card<'c>>,
    foes: Vec<&'p Card<'c>>,
    raiders: Vec<&'p Card<'c>>,
    spells: Vec<(&'p Card<'c>, PlainSpell)>,
    recruits: Vec<&'p Card<'c>>,
}

/// R8363005: the Puzzle Box cards a tight deal can use, those the bound reads.
struct Pieces<'p, 'c> {
    /// Each with the mana it gains.
    keys: Vec<(&'p Card<'c>, i32)>,
    /// Units that never attack and guard nothing: only a group's hits remove one.
    idlers: Vec<&'p Card<'c>>,
    /// R8364006: Units that win as they die.
    prizes: Vec<&'p Card<'c>>,
}

/// R8363005: what a deal that uses a Puzzle Box card uses it for.
#[derive(Clone, Copy)]
enum Piece<'p, 'c> {
    Key(&'p Card<'c>, i32),
    Idler(&'p Card<'c>),
}

impl<'p, 'c> Pieces<'p, 'c> {
    fn of(state: &GameState, cards: &'p [Card<'c>]) -> Pieces<'p, 'c> {
        Pieces {
            keys: cards
                .iter()
                .filter_map(|card| match plain_spell(state, card.def) {
                    Some(PlainSpell::Mana { n }) => Some((card, n - card.cost)),
                    _ => None,
                })
                .collect(),
            idlers: cards
                .iter()
                .filter(|card| {
                    plain_unit(state, card.def, Seat::Enemy)
                        && has(card, KeywordKind::CantAttack)
                        && !has(card, KeywordKind::Taunt)
                })
                .collect(),
            prizes: cards.iter().filter(|card| wins_dying(card.def)).collect(),
        }
    }

    /// One piece a plan that costs `cost` can use; an idler only where a Unit without Taunt is a group.
    fn pick(&self, cost: i32, idles: bool, rng: &mut Rng) -> Option<Piece<'p, 'c>> {
        let keys = self
            .keys
            .iter()
            .filter(|(_, n)| (1..=cost).contains(n))
            .map(|(card, n)| Piece::Key(card, *n));
        let idlers = self
            .idlers
            .iter()
            .filter(|_| idles)
            .map(|card| Piece::Idler(card));
        rng.pick(&keys.chain(idlers).collect::<Vec<_>>()).copied()
    }
}

fn armor(card: &Card) -> i32 {
    armor_of(&card.def.base.keywords)
}

fn has(card: &Card, kind: KeywordKind) -> bool {
    card.def
        .base
        .keywords
        .iter()
        .any(|keyword| keyword.kind() == kind)
}

fn blank() -> Result<GameState, &'static str> {
    let blank = GamePosition {
        seed: String::new(),
        rng_cursor: None,
        turn: PUZZLE_DEAL_TURN,
        active: SOLVER,
        p1: SideSetup::default(),
        p2: SideSetup::default(),
    };
    build_puzzle_game(&blank, PuzzleStop::AfterSubmit).map_err(|_| "no blank board")
}

fn stock<'p, 'c>(state: &GameState, pool: &'p [Card<'c>]) -> Stock<'p, 'c> {
    let units = |seat: Seat| {
        pool.iter()
            .filter(|card| plain_unit(state, card.def, seat))
            .collect::<Vec<_>>()
    };
    let odd = [
        KeywordKind::FirstStrike,
        KeywordKind::DivineShield,
        KeywordKind::Taunt,
        KeywordKind::CantAttack,
    ];
    let even =
        |card: &&Card| card.def.base.attack.unwrap_or(0) > 0 && !odd.iter().any(|kind| has(card, *kind));
    let (drainers, fighters) = units(Seat::Solver)
        .into_iter()
        .filter(even)
        // A Cleave's hits depend on which Units stand beside its target, which the plan does not read.
        .filter(|card| has(card, KeywordKind::Lifesteal) || !has(card, KeywordKind::Cleave))
        .partition(|card| has(card, KeywordKind::Lifesteal));
    let enemies = units(Seat::Enemy);
    Stock {
        fighters,
        drainers,
        walls: enemies
            .iter()
            .copied()
            .filter(|card| has(card, KeywordKind::Taunt))
            .collect(),
        foes: enemies
            .iter()
            .copied()
            .filter(even)
            .filter(|card| !has(card, KeywordKind::Lifesteal))
            .collect(),
        raiders: enemies
            .iter()
            .copied()
            .filter(even)
            .filter(|card| has(card, KeywordKind::Frenzy))
            .collect(),
        spells: pool
            .iter()
            .filter_map(|card| plain_spell(state, card.def).map(|spell| (card, spell)))
            .collect(),
        recruits: pool
            .iter()
            .filter(|card| card.cost > 0 && !has(card, KeywordKind::Cleave) && plain_play(state, card.def))
            .collect(),
    }
}

fn hit_of(card: &Card, spell: Option<PlainSpell>) -> Option<Hit> {
    let pierce = has(card, KeywordKind::Pierce);
    match spell {
        Some(PlainSpell::Damage {
            n, hero, lifesteal, ..
        }) => Some(Hit {
            n,
            hero,
            pierce,
            drains: lifesteal,
        }),
        Some(PlainSpell::Destroy) => Some(Hit::on_units(FELLS, true)),
        Some(_) => None,
        None => (has(card, KeywordKind::Rush) || has(card, KeywordKind::Charge)).then(|| Hit {
            n: card.def.base.attack.unwrap_or(0),
            hero: has(card, KeywordKind::Charge),
            pierce,
            drains: has(card, KeywordKind::Lifesteal),
        }),
    }
}

const MORE: u32 = 2;

/// How many ways any part of the hand `mana` pays for does it, one card's copies counted once.
fn answers(field: &[Hit], hand: &[(&str, i32, Hit)], mana: i32, marks: &[Mark], face: i32) -> u32 {
    let mut seen: BTreeSet<Vec<&str>> = BTreeSet::new();
    let mut found = 0;
    for part in 0..(1_u32 << hand.len()) {
        let taken = || {
            hand.iter()
                .enumerate()
                .filter(|(at, _)| part & (1 << at) != 0)
                .map(|(_, card)| card)
        };
        let mut ids: Vec<&str> = taken().map(|(id, ..)| *id).collect();
        ids.sort_unstable();
        if taken().map(|(_, cost, _)| cost).sum::<i32>() > mana || !seen.insert(ids) {
            continue;
        }
        let hits: Vec<Hit> = field
            .iter()
            .copied()
            .chain(taken().map(|(.., hit)| *hit))
            .collect();
        // A part that leaves a hit out is counted as its own.
        found += ways(&hits, &mut marks.to_vec(), face, MORE);
        if found >= MORE {
            break;
        }
    }
    found
}

struct Cards<'p, 'c> {
    field: Vec<&'p Card<'c>>,
    hand: Vec<(&'p Card<'c>, PlainSpell)>,
    cost: i32,
    marks: BTreeSet<String>,
}

fn weighted<'p, 'c>(
    rng: &mut Rng,
    cards: &[&'p Card<'c>],
    marks: &mut BTreeSet<String>,
) -> Result<&'p Card<'c>, &'static str> {
    let card = pick_weighted(rng, cards, marks).ok_or("no pool card fits the solution")?;
    marks.extend(card.marks.iter().cloned());
    Ok(card)
}

/// Five ready Units, `drainers` of them with Lifesteal, and the spells the mana pays for. Each card is one
/// action, so a deal holds the tier's fewest actions; the hand's first spell is one of `opener` where given.
fn cards<'p, 'c>(
    stock: &Stock<'p, 'c>,
    profile: Profile,
    rng: &mut Rng,
    drainers: usize,
    opener: Option<fn(PlainSpell) -> bool>,
    wanted: impl Fn(PlainSpell) -> bool,
) -> Result<Cards<'p, 'c>, &'static str> {
    let field_count = UNIT_ZONES as usize;
    let count = between(rng, profile.cards)
        .max(profile.actions_min)
        .min(field_count + profile.hand_max);
    let mut marks: BTreeSet<String> = BTreeSet::new();
    let mut field: Vec<&Card> = Vec::new();
    for _ in 0..drainers {
        field.push(weighted(rng, &stock.drainers, &mut marks)?);
    }
    let niche: Vec<&Card> = stock.fighters.iter().copied().filter(|card| card.niche).collect();
    for _ in 0..profile.niche {
        field.push(weighted(rng, &niche, &mut marks)?);
    }
    while field.len() < field_count {
        field.push(weighted(rng, &stock.fighters, &mut marks)?);
    }
    let mut hand: Vec<(&Card, PlainSpell)> = Vec::new();
    let mut cost = 0;
    while field.len() + hand.len() < count {
        let opens = opener.filter(|_| hand.is_empty());
        let fits: Vec<&Card> = stock
            .spells
            .iter()
            .filter(|(_, spell)| opens.is_none_or(|opens| opens(*spell)))
            .filter(|(card, spell)| wanted(*spell) && cost + card.cost <= PUZZLE_MANA_MAX)
            .map(|(card, _)| *card)
            .collect();
        let card = weighted(rng, &fits, &mut marks)?;
        let spell = stock
            .spells
            .iter()
            .find(|(held, _)| std::ptr::eq(*held, card))
            .map(|(_, spell)| *spell)
            .ok_or("no such spell")?;
        cost += card.cost;
        hand.push((card, spell));
    }
    Ok(Cards {
        field,
        hand,
        cost,
        marks,
    })
}

/// The distractors: plain cards that cost mana, so the solution's is spent on them.
fn extras<'p, 'c>(
    stock: &Stock<'p, 'c>,
    profile: Profile,
    rng: &mut Rng,
    dealt: &Cards<'p, 'c>,
    wanted: impl Fn(PlainSpell) -> bool,
    recruited: impl Fn(&Card) -> bool,
) -> Result<Vec<&'p Card<'c>>, &'static str> {
    let priced: Vec<&Card> = stock
        .spells
        .iter()
        .filter(|(card, spell)| card.cost > 0 && wanted(*spell))
        .map(|(card, _)| *card)
        .chain(stock.recruits.iter().copied().filter(|card| recruited(card)))
        // A second copy of a card the plan plays would be a second answer.
        .filter(|card| dealt.hand.iter().all(|(held, _)| held.def.id != card.def.id))
        .collect();
    (0..between(rng, profile.distractors))
        .map(|_| pick_weighted(rng, &priced, &dealt.marks).ok_or("the pool holds no distractor"))
        .collect()
}

struct Board<'p, 'c> {
    own: Vec<Placed<'p, 'c>>,
    enemy: Vec<Option<Placed<'p, 'c>>>,
    hand: Vec<&'p Card<'c>>,
    extras: Vec<&'p Card<'c>>,
    cost: i32,
    health: i32,
    enemy_health: i32,
}

/// The plan's hand and the mana it is dealt: a key joins the hand and stands in for the mana it gains.
fn paid<'p, 'c>(dealt: &Cards<'p, 'c>, piece: Option<Piece<'p, 'c>>) -> (Vec<&'p Card<'c>>, i32) {
    let mut hand: Vec<&Card> = dealt.hand.iter().map(|(card, _)| *card).collect();
    match piece {
        Some(Piece::Key(card, n)) => {
            hand.push(card);
            (hand, dealt.cost - n)
        }
        _ => (hand, dealt.cost),
    }
}

fn dealt(board: Board, rng: &mut Rng, seed: &str) -> Dealt {
    let held: Vec<&Card> = board.hand.iter().chain(&board.extras).copied().collect();
    let hand = rng.shuffle(&held);
    let niche = board
        .own
        .iter()
        .map(|unit| unit.card)
        .chain(board.hand.iter().copied())
        .filter(|card| card.niche)
        .count();
    let own = board
        .own
        .iter()
        .zip(1..)
        .map(|(unit, lane)| unit.setup(lane))
        .collect();
    let enemy = board
        .enemy
        .iter()
        .zip(1..)
        .filter_map(|(unit, lane)| unit.as_ref().map(|unit| unit.setup(lane)))
        .collect();
    Dealt {
        position: GamePosition {
            seed: seed.to_string(),
            rng_cursor: None,
            turn: PUZZLE_DEAL_TURN,
            active: SOLVER,
            p1: SideSetup {
                hand: Some(hand.into_iter().map(name).collect::<Vec<PileSetup>>()),
                field: Some(own),
                library: Some(Vec::new()),
                health: Some(board.health),
                mana: Some(board.cost),
                ..SideSetup::default()
            },
            p2: SideSetup {
                field: Some(enemy),
                health: Some(board.enemy_health),
                ..SideSetup::default()
            },
        },
        distractors: board.extras.len() as u32,
        niche: niche as u32,
    }
}

fn scattered<'p, 'c>(units: Vec<Placed<'p, 'c>>, step: usize, rng: &mut Rng) -> Vec<Option<Placed<'p, 'c>>> {
    let lanes: Vec<usize> = (0..UNIT_ZONES as usize).step_by(step).collect();
    let lanes = rng.shuffle(&lanes);
    let mut row: Vec<Option<Placed>> = (0..UNIT_ZONES).map(|_| None).collect();
    for (unit, lane) in units.into_iter().zip(lanes) {
        row[lane] = Some(unit);
    }
    row
}

pub(super) fn deal(
    (pool, pieces): (&[Card], &[Card]),
    profile: Profile,
    family: GoalFamily,
    rng: &mut Rng,
    seed: &str,
) -> Result<(Goal, Dealt), &'static str> {
    let blank = blank()?;
    let stock = stock(&blank, pool);
    let all = Pieces::of(&blank, pieces);
    let pieces = (rng.int(PERCENT) < profile.box_percent).then_some(&all);
    match family {
        GoalFamily::Mirror => mirror(&stock, pieces, profile, rng, seed),
        GoalFamily::Win => {
            for _ in 0..PUZZLE_TIGHT_TRIES {
                if let Some(found) = breaks(&stock, &all, profile, rng, seed)? {
                    return Ok(found);
                }
            }
            Err("no plan has one answer")
        }
        _ => {
            for _ in 0..PUZZLE_TIGHT_TRIES {
                if let Some(found) = kills(&stock, pieces, profile, family, rng, seed)? {
                    return Ok(found);
                }
            }
            Err("no plan has one answer")
        }
    }
}

/// Every goal but Mirror: the hits are split into groups, each a Unit's whole health or, for Lethal, the hero's.
/// Taunts among them make the order matter. Reach health's Units with Lifesteal heal in full only at the hero,
/// so the other hits fell Taunts whose Armor would soak theirs. `None` when the numbers have another answer.
fn kills(
    stock: &Stock,
    pieces: Option<&Pieces>,
    profile: Profile,
    family: GoalFamily,
    rng: &mut Rng,
    seed: &str,
) -> Result<Option<(Goal, Dealt)>, &'static str> {
    let lethal = family == GoalFamily::Lethal;
    let heals = family == GoalFamily::ReachHealth;
    // A heal would answer either of these by itself.
    let saves = heals || family == GoalFamily::Survive;
    let fair = |spell: PlainSpell| match spell {
        PlainSpell::Damage { lifesteal, .. } => !(saves && lifesteal),
        PlainSpell::Heal { .. } => !saves,
        PlainSpell::Destroy => !lethal && !heals,
        PlainSpell::Buff { .. } | PlainSpell::Set { .. } | PlainSpell::Double | PlainSpell::Mana { .. } => {
            false
        }
    };
    let drainers = if heals {
        between(rng, PUZZLE_TIGHT_DRAINERS)
    } else {
        0
    };
    let dealt_cards = cards(stock, profile, rng, drainers, None, |spell| {
        fair(spell) && !matches!(spell, PlainSpell::Heal { .. })
    })?;
    let mut own: Vec<Placed> = dealt_cards
        .field
        .iter()
        .map(|card| Placed::printed(card))
        .collect();
    for unit in own.iter_mut().take(drainers) {
        unit.attack = between(rng, PUZZLE_TIGHT_DRAIN_ATTACK) as i32;
    }
    let drained: i32 = own.iter().take(drainers).map(|unit| unit.attack).sum();
    let field: Vec<Hit> = own
        .iter()
        .skip(drainers)
        .map(|unit| Hit {
            n: unit.attack,
            hero: true,
            pierce: has(unit.card, KeywordKind::Pierce),
            drains: false,
        })
        .collect();
    let hits: Vec<Hit> = field
        .iter()
        .copied()
        .chain(
            dealt_cards
                .hand
                .iter()
                .filter_map(|(card, spell)| hit_of(card, Some(*spell))),
        )
        .collect();
    let faces = usize::from(lethal);
    // The hero is one of Reach health's groups, its hits those with Lifesteal.
    let groups = between(rng, PUZZLE_TIGHT_GROUPS) - usize::from(heals);
    let mut split: Vec<Vec<Hit>> = vec![Vec::new(); groups];
    for hit in &hits {
        let to = rng.int((groups - if hit.hero { 0 } else { faces }) as i32) as usize;
        split[to].push(*hit);
    }
    if split.iter().any(Vec::is_empty) {
        return Ok(None);
    }
    let taunts = match family {
        GoalFamily::Lethal => groups - 1,
        GoalFamily::ReachHealth => groups,
        _ => between(rng, (1, groups - 1)),
    };
    let piece = match pieces {
        Some(pieces) => {
            let idles = heals || taunts < groups - faces;
            let Some(piece) = pieces.pick(dealt_cards.cost, idles, rng) else {
                return Ok(None);
            };
            Some(piece)
        }
        None => None,
    };
    let mut enemy: Vec<Placed> = Vec::new();
    let mut marks: Vec<Mark> = Vec::new();
    for (at, group) in split.iter().enumerate().take(groups - faces) {
        let from = if at < taunts { &stock.walls } else { &stock.foes };
        let bare: Vec<&Card> = from
            .iter()
            .chain(if heals { stock.foes.as_slice() } else { &[] })
            .copied()
            .filter(|card| !has(card, KeywordKind::DivineShield))
            .collect();
        let mut foe = match piece {
            // The last group is one a Unit without Taunt may be.
            Some(Piece::Idler(card)) if at + 1 == groups - faces => Placed::printed(card),
            _ => Placed::printed(rng.pick(&bare).copied().ok_or("the pool holds no unit")?),
        };
        let mut soaks = armor(foe.card);
        if heals && (soaks == 0 || !has(foe.card, KeywordKind::Taunt)) {
            foe.position = Position::Def;
            soaks += DEFENSE_ARMOR;
        }
        foe.health = if group.iter().any(|hit| hit.n == FELLS) {
            if group.len() > 1 {
                return Ok(None);
            }
            foe.health
                + hits
                    .iter()
                    .map(|hit| hit.n)
                    .filter(|n| *n != FELLS)
                    .max()
                    .unwrap_or(0)
        } else {
            group.iter().map(|hit| lands(*hit, soaks)).sum()
        };
        if group.iter().any(|hit| lands(*hit, soaks) == 0) || foe.health > PUZZLE_HEALTH_MAX {
            return Ok(None);
        }
        marks.push(Mark::new(foe.health, soaks, false));
        enemy.push(foe);
    }
    let face = if lethal {
        split[groups - 1].iter().map(|hit| hit.n).sum()
    } else {
        0
    };
    let shielded = |card: &Card| has(card, KeywordKind::DivineShield);
    let extras = extras(stock, profile, rng, &dealt_cards, fair, |card| {
        !(saves && (shielded(card) || has(card, KeywordKind::Lifesteal)))
    })?;
    let held: Vec<(&str, i32, Hit)> = dealt_cards
        .hand
        .iter()
        .map(|(card, _)| *card)
        .chain(extras.iter().copied())
        .filter_map(|card| {
            let spell = stock
                .spells
                .iter()
                .find(|(held, _)| std::ptr::eq(*held, card))
                .map(|(_, spell)| *spell);
            hit_of(card, spell).map(|hit| (card.def.id.as_str(), card.cost, hit))
        })
        .collect();
    let spells: i32 = held
        .iter()
        .map(|(.., hit)| hit)
        .filter(|hit| hit.hero)
        .map(|hit| hit.n)
        .sum();
    if lethal && face <= spells {
        return Ok(None);
    }
    if answers(&field, &held, dealt_cards.cost, &marks, face) != 1 {
        return Ok(None);
    }
    let total: i32 = hits.iter().map(|hit| hit.n).filter(|n| *n != FELLS).sum();
    let mut health = PUZZLE_DEAL_HEALTH;
    let mut enemy_health = PUZZLE_DEAL_HEALTH;
    let (goal, enemy) = match family {
        GoalFamily::Lethal => {
            enemy_health = face;
            (Goal::Lethal, scattered(enemy, 1, rng))
        }
        GoalFamily::ReachHealth => {
            let most: i32 = held.iter().map(|(.., hit)| hit.n).filter(|n| *n != FELLS).sum();
            enemy_health = total + drained + most + 1;
            // A Cleave across two Taunts would heal for both, so no two stand together.
            let goal = Goal::ReachHealth {
                n: PUZZLE_DEAL_HEALTH + drained,
            };
            own = rng.shuffle(&own);
            (goal, scattered(enemy, 2, rng))
        }
        GoalFamily::Survive => {
            // One Frenzy Unit no plan kills goes first, through any Unit that defends, and its hit is taken.
            let mut raider = Placed::printed(
                rng.pick(&stock.raiders)
                    .copied()
                    .ok_or("the pool holds no Frenzy unit")?,
            );
            let sturdiest = own
                .iter()
                .map(|unit| unit.health + armor(unit.card))
                .max()
                .unwrap_or(0);
            raider.attack = raider
                .attack
                .max(sturdiest + 1 + rng.int(PUZZLE_TIGHT_SPARE_HEALTH));
            raider.health = total + 1 + rng.int(PUZZLE_TIGHT_SPARE_HEALTH);
            health = raider.attack + 1;
            enemy_health = PUZZLE_DEAL_HEALTH.max(total + 1 + rng.int(PUZZLE_TIGHT_SPARE_HEALTH));
            let mut row = vec![Some(raider)];
            let mut rest: Vec<Option<Placed>> = enemy.into_iter().map(Some).collect();
            rest.resize_with(UNIT_ZONES as usize - 1, || None);
            let order: Vec<usize> = rng.shuffle(&(0..rest.len()).collect::<Vec<_>>());
            row.extend(order.into_iter().map(|at| rest[at].take()));
            (Goal::Survive, row)
        }
        _ => (Goal::ClearBoard, scattered(enemy, 1, rng)),
    };
    if [health, enemy_health]
        .iter()
        .any(|n| !(1..=PUZZLE_HEALTH_MAX).contains(n))
    {
        return Ok(None);
    }
    let (hand, cost) = paid(&dealt_cards, piece);
    let board = Board {
        own,
        enemy,
        hand,
        extras,
        cost,
        health,
        enemy_health,
    };
    Ok(Some((goal, dealt(board, rng, seed))))
}

/// R8364006, Win: a Unit that wins as it dies stands alone on the solver's side, its health what the hand's
/// damage spells deal together, and one mana gain pays for the last of them. `None` when another part of the
/// hand would break it too.
fn breaks(
    stock: &Stock,
    pieces: &Pieces,
    profile: Profile,
    rng: &mut Rng,
    seed: &str,
) -> Result<Option<(Goal, Dealt)>, &'static str> {
    let deals = |spell: PlainSpell| matches!(spell, PlainSpell::Damage { .. });
    let prize = *rng.pick(&pieces.prizes).ok_or("no Unit wins as it dies")?;
    let mut plan = Cards {
        field: Vec::new(),
        hand: Vec::new(),
        cost: 0,
        marks: prize.marks.clone(),
    };
    // The mana gain is the line's last card.
    while plan.hand.len() + 1 < profile.cards.0 {
        let fits: Vec<(&Card, PlainSpell)> = stock
            .spells
            .iter()
            .copied()
            .filter(|(card, spell)| {
                deals(*spell) && card.cost > 0 && plan.cost + card.cost <= PUZZLE_MANA_MAX
            })
            .collect();
        let of: Vec<&Card> = fits.iter().map(|(card, _)| *card).collect();
        if of.is_empty() {
            return Ok(None);
        }
        let card = weighted(rng, &of, &mut plan.marks)?;
        let spell = fits
            .iter()
            .find(|(held, _)| std::ptr::eq(*held, card))
            .map(|(_, spell)| *spell)
            .ok_or("no such spell")?;
        plan.cost += card.cost;
        plan.hand.push((card, spell));
    }
    let Some(piece @ Piece::Key(..)) = pieces.pick(plan.cost, false, rng) else {
        return Ok(None);
    };
    let extras = extras(stock, profile, rng, &plan, deals, |_| true)?;
    let held: Vec<(&str, i32, Hit)> = plan
        .hand
        .iter()
        .map(|(card, _)| *card)
        .chain(extras.iter().copied())
        .filter_map(|card| {
            let (_, spell) = stock.spells.iter().find(|(held, _)| std::ptr::eq(*held, card))?;
            hit_of(card, Some(*spell)).map(|hit| (card.def.id.as_str(), card.cost, hit))
        })
        .collect();
    let mut own = Placed::printed(prize);
    own.health = plan
        .hand
        .iter()
        .filter_map(|(card, spell)| hit_of(card, Some(*spell)))
        .map(|hit| hit.n)
        .sum();
    let most: i32 = held.iter().map(|(.., hit)| hit.n).sum();
    let enemy_health = PUZZLE_DEAL_HEALTH.max(most + 1);
    if own.health.max(enemy_health) > PUZZLE_HEALTH_MAX
        || answers(&[], &held, plan.cost, &[Mark::new(own.health, 0, false)], 0) != 1
    {
        return Ok(None);
    }
    let foes: Vec<&Card> = stock.walls.iter().chain(&stock.foes).copied().collect();
    let enemy = (0..between(rng, PUZZLE_ENEMY_UNITS))
        .map(|_| {
            rng.pick(&foes)
                .map(|card| Placed::printed(card))
                .ok_or("the pool holds no unit")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (hand, cost) = paid(&plan, Some(piece));
    let board = Board {
        own: vec![own],
        enemy: scattered(enemy, 1, rng),
        hand,
        extras,
        cost,
        health: PUZZLE_DEAL_HEALTH,
        enemy_health,
    };
    Ok(Some((Goal::Win, dealt(board, rng, seed))))
}

/// Mirror: the enemy's row is the solver's own as the plan leaves it. Some lanes turn to Defense, whose Taunt
/// draws the other lanes' attacks; each spell hits or buffs one Unit.
fn mirror(
    stock: &Stock,
    pieces: Option<&Pieces>,
    profile: Profile,
    rng: &mut Rng,
    seed: &str,
) -> Result<(Goal, Dealt), &'static str> {
    let buffs = |spell: PlainSpell| matches!(spell, PlainSpell::Buff { .. });
    // A buff before or after its Unit's attack leaves two different rows, so the order matters.
    let dealt_cards = cards(stock, profile, rng, 0, Some(buffs), |spell| {
        buffs(spell) || matches!(spell, PlainSpell::Damage { .. })
    })?;
    let piece = match pieces {
        Some(pieces) => Some(
            pieces
                .pick(dealt_cards.cost, false, rng)
                .ok_or("no Puzzle Box card fits the plan")?,
        ),
        None => None,
    };
    let field = rng.shuffle(&dealt_cards.field);
    let turned = between(rng, (1, 2));
    let lanes: Vec<usize> = rng.shuffle(&(0..field.len()).collect::<Vec<_>>());
    let (walls, strikers) = lanes.split_at(turned);
    let mut own: Vec<Placed> = field.iter().map(|card| Placed::printed(card)).collect();
    let mut taken = vec![0; own.len()];
    let mut given = vec![0; own.len()];
    for (card, spell) in &dealt_cards.hand {
        match spell {
            PlainSpell::Buff { attack, health } => {
                let to = *rng.pick(strikers).ok_or("no attacker")?;
                own[to].attack += attack;
                own[to].health += health;
            }
            PlainSpell::Damage { n, .. } => {
                let to = *rng.pick(&lanes).ok_or("no lane")?;
                if walls.contains(&to) {
                    given[to] += lands(
                        Hit::on_units(*n, has(card, KeywordKind::Pierce)),
                        armor(own[to].card) + DEFENSE_ARMOR,
                    );
                } else if rng.int(2) == 0 {
                    given[to] += n;
                } else {
                    taken[to] += n;
                }
            }
            _ => {}
        }
    }
    for at in strikers {
        let wall = *rng.pick(walls).ok_or("no wall")?;
        let pierce = has(own[*at].card, KeywordKind::Pierce);
        given[wall] += lands(
            Hit::on_units(own[*at].attack, pierce),
            armor(own[wall].card) + DEFENSE_ARMOR,
        );
        taken[*at] += own[wall].attack;
    }
    let mut enemy: Vec<Option<Placed>> = Vec::new();
    let buffed: Vec<(i32, i32)> = own.iter().map(|unit| (unit.attack, unit.health)).collect();
    let dealing: Vec<i32> = dealt_cards
        .hand
        .iter()
        .filter_map(|(card, spell)| hit_of(card, Some(*spell)).map(|hit| hit.n))
        .collect();
    // Each Unit ends sturdier than one more hit, or a lane whose two Units both die would answer it too.
    let hardest = buffed
        .iter()
        .map(|(attack, _)| *attack)
        .chain(dealing.iter().copied())
        .max()
        .unwrap_or(0);
    for (at, unit) in own.iter_mut().enumerate() {
        let spare = rng.int(PUZZLE_TIGHT_DAMAGE);
        let end = taken[at].max(given[at]) + spare;
        let more = (end + hardest + 1 + rng.int(PUZZLE_TIGHT_SPARE_HEALTH) - unit.health).max(0);
        let printed = Placed::printed(unit.card);
        let (attack, health) = buffed[at];
        enemy.push(Some(Placed {
            card: unit.card,
            attack,
            health: health + more,
            damage: end - given[at],
            position: if walls.contains(&at) {
                Position::Def
            } else {
                Position::Atk
            },
        }));
        unit.attack = printed.attack;
        unit.health = printed.health + more;
        unit.damage = end - taken[at];
        if unit.damage >= unit.health {
            return Err("a Unit is dealt dead");
        }
    }
    // A distractor that kills outright, changes numbers or deals what a card of the plan deals answers for it.
    let answers = |spell: PlainSpell| match spell {
        PlainSpell::Damage { n, .. } => dealing.contains(&n),
        PlainSpell::Heal { .. } => false,
        PlainSpell::Destroy
        | PlainSpell::Buff { .. }
        | PlainSpell::Set { .. }
        | PlainSpell::Double
        | PlainSpell::Mana { .. } => true,
    };
    // A played Unit that hits, or that the enemy's row holds, could answer the row by itself.
    let joins = |card: &Card| {
        has(card, KeywordKind::Rush)
            || has(card, KeywordKind::Charge)
            || own.iter().any(|unit| unit.card.def.id == card.def.id)
    };
    let extras = extras(
        stock,
        profile,
        rng,
        &dealt_cards,
        |spell| !answers(spell),
        |card| !joins(card),
    )?;
    let (hand, cost) = paid(&dealt_cards, piece);
    let board = Board {
        own,
        enemy,
        hand,
        extras,
        cost,
        health: PUZZLE_DEAL_HEALTH,
        enemy_health: PUZZLE_DEAL_HEALTH,
    };
    Ok((Goal::Mirror, dealt(board, rng, seed)))
}
