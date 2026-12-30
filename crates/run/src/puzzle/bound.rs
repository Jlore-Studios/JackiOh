//! §17.4, R8445000, R8445001: which positions are plain, and what a plain position can still reach this turn.
//! Every estimate errs toward reach, so a state it rules out reaches the goal by no line.

use std::collections::BTreeMap;

use jackioh_engine::catalog::{find_def, identity_of, query_cost};
use jackioh_engine::combat::{ExertionKind, has_exertion, is_sick};
use jackioh_engine::config::FATIGUE_DAMAGE;
use jackioh_engine::layers::{UnitView, unit_view};
use jackioh_engine::position::{CostSetup, FieldSetup, GamePosition, PileSetup, SideSetup};
use jackioh_engine::state::{CardInstance, GameState};
use jackioh_engine::wire::{KeywordKind, PlayerId, Position, armor_of, opponent_of};

use super::Goal;
use super::balance::{Body, Lane, Spells, balances};
use super::hits::{FELLS, Hit, Mark, drains, lands, ways};
use super::judge::unit_row;
use super::plain::{PlainSpell, Seat, never_played, plain_play, plain_spell, plain_unit, wins_dying};
use crate::config::DEFENSE_ARMOR;

#[derive(Clone, Copy, Debug)]
enum Play {
    Spell(PlainSpell),
    Unit {
        blow: Blow,
        strikes: bool,
        wall: Wall,
        /// The enemy's row holds the same card, so the two could mirror.
        twin: bool,
    },
}

#[derive(Clone, Copy, Debug)]
struct Blow {
    attack: i32,
    face: bool,
    lifesteal: bool,
    cleave: bool,
    pierce: bool,
}

impl Blow {
    fn hit(self) -> Hit {
        Hit {
            n: self.attack,
            hero: self.face,
            pierce: self.pierce,
            drains: self.lifesteal,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Wall {
    attack: i32,
    health: i32,
    armor: i32,
    shield: bool,
    first_strike: bool,
}

#[derive(Clone, Copy, Debug)]
struct Mine {
    blow: Option<Blow>,
    taunt: bool,
    defends: bool,
    wall: Wall,
}

#[derive(Clone, Copy, Debug)]
struct Theirs {
    lane: usize,
    attack: i32,
    health: i32,
    armor: i32,
    shield: bool,
    taunt: bool,
    attacks: bool,
    frenzy: bool,
}

#[derive(Clone, Debug, Default)]
struct Pool {
    blows: Vec<Blow>,
    walls: Vec<Wall>,
    any: i32,
    units_only: i32,
    spells: Vec<Hit>,
    drained: i32,
    healed: i32,
    destroys: usize,
    sets: usize,
    set_attack: i32,
    set_health: i32,
    buffs: usize,
    buffed_attack: i32,
    buffed_health: i32,
    doubles: u32,
    gains: Vec<(i32, i32)>,
    heals: Vec<i32>,
    /// A played Unit could hit, or stand across from its own card.
    joins: bool,
}

/// The most Units one Cleave hits: its target and the Units beside it, as the lanes stand.
fn swept(theirs: &[Theirs]) -> i32 {
    let beside = |target: &Theirs| {
        theirs
            .iter()
            .filter(|unit| unit.lane.abs_diff(target.lane) <= 1)
            .count()
    };
    theirs.iter().map(beside).max().unwrap_or(1) as i32
}

impl Pool {
    fn add(&mut self, play: Play) {
        match play {
            Play::Spell(PlainSpell::Damage {
                n,
                hero,
                pierce,
                lifesteal,
            }) => {
                self.spells.push(Hit {
                    n,
                    hero,
                    pierce,
                    drains: lifesteal,
                });
                if hero {
                    self.any += n;
                } else {
                    self.units_only += n;
                }
                if lifesteal {
                    self.drained += n;
                }
            }
            Play::Spell(PlainSpell::Destroy) => self.destroys += 1,
            Play::Spell(PlainSpell::Buff { attack, health }) => {
                self.buffs += 1;
                self.buffed_attack += attack;
                self.buffed_health += health;
                self.gains.push((attack, health));
            }
            Play::Spell(PlainSpell::Set { attack, health }) => {
                self.sets += 1;
                self.set_attack = self.set_attack.max(attack);
                self.set_health = self.set_health.max(health);
            }
            Play::Spell(PlainSpell::Double) => self.doubles += 1,
            // Counted into the mana before the hand is chosen (`pools`).
            Play::Spell(PlainSpell::Mana { .. }) => {}
            Play::Spell(PlainSpell::Heal { n }) => {
                self.healed += n;
                self.heals.push(n);
            }
            Play::Unit {
                blow,
                strikes,
                wall,
                twin,
            } => {
                self.joins |= strikes || twin;
                if strikes {
                    self.blows.push(blow);
                }
                self.walls.push(wall);
            }
        }
    }

    /// The most Attack the buffs add to attackers whose highest is `highest`: each buff once, each set at most
    /// its whole number, the doubles at most the highest Attack any of them can make.
    fn attack_gain(&self, highest: i32) -> i32 {
        let peak = highest.max(if self.sets > 0 { self.set_attack } else { 0 }) + self.buffed_attack;
        let doubled = peak.saturating_mul(2_i32.saturating_pow(self.doubles) - 1);
        self.buffed_attack + self.sets as i32 * self.set_attack + doubled
    }

    fn dealt(&self, cleaved: i32, wanted: impl Fn(&Blow) -> bool) -> i32 {
        let blows: Vec<&Blow> = self.blows.iter().filter(|blow| wanted(blow)).collect();
        let Some(highest) = blows.iter().map(|blow| blow.attack).max() else {
            return 0;
        };
        let times = |blow: &Blow| if blow.cleave { cleaved } else { 1 };
        let most = blows.iter().map(|blow| times(blow)).max().unwrap_or(1);
        blows.iter().map(|blow| blow.attack * times(blow)).sum::<i32>() + self.attack_gain(highest) * most
    }

    /// Every hit the pool holds, `blows` its attacks, or `None` where a Cleave over `cleaved` Units, a set, a buff
    /// or a double would make more of one.
    fn hits(&self, blows: impl Iterator<Item = Blow>, cleaved: i32) -> Option<Vec<Hit>> {
        let changed = self.sets > 0 || self.buffs > 0 || self.doubles > 0;
        if changed || (cleaved > 1 && self.blows.iter().any(|blow| blow.cleave)) {
            return None;
        }
        let fells = Hit::on_units(FELLS, true);
        let mut hits: Vec<Hit> = blows
            .map(Blow::hit)
            .chain(self.spells.iter().copied())
            .chain(std::iter::repeat_n(fells, self.destroys))
            .collect();
        hits.sort_unstable_by_key(|hit| std::cmp::Reverse(hit.n));
        Some(hits)
    }

    fn on_units(&self, theirs: &[Theirs]) -> i32 {
        self.any + self.units_only + self.dealt(swept(theirs), |_| true)
    }
}

/// R8445001: a plain position's hand, by card, and the goal it is searched for.
pub(super) struct Bound {
    solver: PlayerId,
    goal: Goal,
    plays: BTreeMap<String, (i32, Play)>,
}

/// R8445000: a side whose field is plain Units given a lane, a position, damage, stats and readiness only, and
/// whose other zones are empty.
fn plain_side(state: &GameState, side: &SideSetup, seat: Seat, goal: Goal) -> bool {
    let empty_field = |setup: &Option<Vec<FieldSetup>>| setup.as_ref().is_none_or(Vec::is_empty);
    let empty_pile = |setup: &Option<Vec<PileSetup>>| setup.as_ref().is_none_or(Vec::is_empty);
    empty_field(&side.backrow)
        && empty_pile(&side.library)
        && empty_pile(&side.graveyard)
        && empty_pile(&side.exile)
        && side.armor.unwrap_or(0) == 0
        && side.field.iter().flatten().all(|setup| {
            let id = match setup {
                FieldSetup::Name(id) => Some(id),
                FieldSetup::Entry(entry) => {
                    let bare = entry.radiant.is_none()
                        && entry.row.is_none()
                        && entry.stack.is_none()
                        && entry.counters.is_none()
                        && entry.face_up.is_none()
                        && entry.created.is_none()
                        && entry.slumber.is_none()
                        && entry.cost == CostSetup::default();
                    entry
                        .card
                        .def
                        .as_ref()
                        .or(entry.card.def_id.as_ref())
                        .filter(|_| bare)
                }
            };
            id.and_then(|id| find_def(Some(state), id)).is_some_and(|def| {
                plain_unit(state, def, seat) || (goal == Goal::Win && seat == Seat::Solver && wins_dying(def))
            })
        })
}

impl Bound {
    /// R8445000: the bound for `goal` in `position`, built as `root`, or `None` where the position is not plain
    /// or the goal has none: a Win no Unit of the solver's gives by dying (R8364006).
    pub(super) fn of(position: &GamePosition, root: &GameState, goal: Goal) -> Option<Bound> {
        let solver = position.active;
        if goal == Goal::Win && prizes(root, solver).next().is_none() {
            return None;
        }
        let (own, enemy) = match solver {
            PlayerId::P1 => (&position.p1, &position.p2),
            PlayerId::P2 => (&position.p2, &position.p1),
        };
        if !plain_side(root, own, Seat::Solver, goal)
            || !plain_side(root, enemy, Seat::Enemy, goal)
            || enemy.hand.iter().flatten().next().is_some()
        {
            return None;
        }
        let gained: i32 = own
            .hand
            .iter()
            .flatten()
            .filter_map(|setup| match setup {
                PileSetup::Name(id) => find_def(Some(root), id),
                PileSetup::Entry(_) => None,
            })
            .filter_map(|def| plain_spell(root, def))
            .map(mana_of)
            .sum();
        let mana = root.players[solver].mana.current + gained;
        let mut plays = BTreeMap::new();
        for setup in own.hand.iter().flatten() {
            let PileSetup::Name(id) = setup else {
                return None;
            };
            let def = find_def(Some(root), id)?;
            if let Some(spell) = plain_spell(root, def) {
                plays.insert(id.clone(), (query_cost(def), Play::Spell(spell)));
            } else if plain_play(root, def) {
                let has = |kind: KeywordKind| def.base.keywords.iter().any(|keyword| keyword.kind() == kind);
                let (attack, health) = (def.base.attack?, def.base.health?);
                let play = Play::Unit {
                    blow: Blow {
                        attack,
                        face: has(KeywordKind::Charge),
                        lifesteal: has(KeywordKind::Lifesteal),
                        cleave: has(KeywordKind::Cleave),
                        pierce: has(KeywordKind::Pierce),
                    },
                    strikes: has(KeywordKind::Rush) || has(KeywordKind::Charge),
                    wall: Wall {
                        attack,
                        health,
                        armor: DEFENSE_ARMOR + armor_of(&def.base.keywords),
                        shield: has(KeywordKind::DivineShield),
                        first_strike: has(KeywordKind::FirstStrike),
                    },
                    twin: unit_row(root, opponent_of(solver))
                        .into_iter()
                        .flatten()
                        .any(|unit| identity_of(&unit.def_id) == *id),
                };
                plays.insert(id.clone(), (query_cost(def), play));
            } else if !never_played(root, def, mana) {
                return None;
            }
        }
        // A Unit with Lifesteal heals its hero in the enemy's turn too, which the bound does not read.
        let drains = unit_row(root, solver).into_iter().flatten().any(|unit| {
            unit_view(root, unit)
                .keywords
                .iter()
                .any(|keyword| keyword.kind() == KeywordKind::Lifesteal)
        }) || plays
            .values()
            .any(|(_, play)| matches!(play, Play::Unit { blow, .. } if blow.lifesteal));
        if goal == Goal::Survive && drains {
            return None;
        }
        Some(Bound { solver, goal, plays })
    }

    /// R8445001: whether some line from `state` may still reach the goal.
    pub(super) fn reaches(&self, state: &GameState) -> bool {
        if state.pending.is_some() || state.active != self.solver {
            return true;
        }
        let (mine, theirs) = self.units(state);
        self.pools(state, &mine)
            .iter()
            .any(|pool| self.pays(state, pool, &mine, &theirs, true))
    }

    fn units(&self, state: &GameState) -> (Vec<Mine>, Vec<Theirs>) {
        let enemy = opponent_of(self.solver);
        let theirs: Vec<Theirs> = unit_row(state, enemy)
            .into_iter()
            .enumerate()
            .filter_map(|(lane, unit)| unit.map(|unit| their_unit(state, unit, lane)))
            .collect();
        let mine: Vec<Mine> = unit_row(state, self.solver)
            .into_iter()
            .flatten()
            .map(|unit| my_unit(state, unit))
            .collect();
        (mine, theirs)
    }

    /// R8445001: whether Submit from `state` may reach the goal: the same, with no hand and no move left.
    pub(super) fn submits(&self, state: &GameState) -> bool {
        if state.pending.is_some() || state.active != self.solver {
            return true;
        }
        let (mut mine, theirs) = self.units(state);
        for unit in &mut mine {
            unit.blow = None;
            unit.defends = false;
        }
        self.pays(state, &Pool::default(), &mine, &theirs, false)
    }

    fn pays(&self, state: &GameState, pool: &Pool, mine: &[Mine], theirs: &[Theirs], moves: bool) -> bool {
        let enemy = opponent_of(self.solver);
        let own_health = state.players[self.solver].hero.health;
        let enemy_health = state.players[enemy].hero.health;
        match self.goal {
            Goal::Lethal => {
                most_damage(pool, theirs) >= enemy_health && strikes_down(pool, theirs, enemy_health)
            }
            Goal::ReachHealth { n } => heals(pool, theirs, n - own_health),
            // R9689001: the enemy's Units are among the permanents to clear.
            Goal::ClearBoard | Goal::ClearAll => clears(pool, theirs),
            Goal::Mirror => self.mirrors(state, pool, moves),
            Goal::Survive => {
                // The solver also survives by winning, on this turn or by the enemy's empty-library draw.
                let fatigue = FATIGUE_DAMAGE(state.players[enemy].fatigue_count + 1);
                let healthiest = own_health + pool.healed + pool.drained;
                lives(pool, mine, theirs, healthiest) || most_damage(pool, theirs) + fatigue >= enemy_health
            }
            // Only a spell reaches the solver's own Unit.
            Goal::Win => {
                pool.destroys > 0
                    || pool.sets > 0
                    || prizes(state, self.solver).any(|health| pool.any + pool.units_only >= health)
                    || most_damage(pool, theirs) >= enemy_health
            }
        }
    }

    /// One pool for each part of the hand the mana pays for that no larger one holds.
    fn pools(&self, state: &GameState, mine: &[Mine]) -> Vec<Pool> {
        let side = &state.players[self.solver];
        let hand: Vec<(i32, Play)> = side
            .hand
            .iter()
            .filter_map(|card| self.plays.get(&card.def_id).copied())
            .collect();
        // R8363005: every mana gain the hand holds is spent first, whatever it costs to play.
        let gained: i32 = hand
            .iter()
            .map(|(_, play)| match play {
                Play::Spell(spell) => mana_of(*spell),
                Play::Unit { .. } => 0,
            })
            .sum();
        let mut chosen: Vec<Vec<Play>> = Vec::new();
        choose(
            &hand,
            side.mana.current + gained,
            &mut Vec::new(),
            i32::MAX,
            &mut chosen,
        );
        chosen
            .into_iter()
            .map(|plays| {
                let mut pool = Pool {
                    blows: mine.iter().filter_map(|unit| unit.blow).collect(),
                    ..Pool::default()
                };
                for play in plays {
                    pool.add(play);
                }
                pool
            })
            .collect()
    }

    /// R8352005's rows: whether the lanes' differences can still be made up.
    fn mirrors(&self, state: &GameState, pool: &Pool, moves: bool) -> bool {
        // A set or a double is read as making up anything, and so is a played Unit that hits or has a twin.
        // Any other played Unit stands across from no card of its own, so it is no part of a mirrored row.
        if pool.sets > 0 || pool.doubles > 0 || pool.joins {
            return true;
        }
        let theirs = unit_row(state, opponent_of(self.solver));
        let lanes: Vec<Lane> = unit_row(state, self.solver)
            .into_iter()
            .zip(theirs)
            .map(|(ours, theirs)| self.lane(state, ours, theirs, moves))
            .collect();
        let sweeps = |unit: &CardInstance| holds(&unit_view(state, unit), KeywordKind::Cleave);
        if moves && unit_row(state, self.solver).into_iter().flatten().any(sweeps) {
            return true;
        }
        let fells = Hit::on_units(FELLS, true);
        let hits = pool
            .spells
            .iter()
            .copied()
            .chain(std::iter::repeat_n(fells, pool.destroys));
        balances(
            &lanes,
            &Spells {
                hits: hits.collect(),
                gains: pool.gains.clone(),
                heals: pool.heals.clone(),
            },
        )
    }

    fn lane(
        &self,
        state: &GameState,
        ours: Option<&CardInstance>,
        theirs: Option<&CardInstance>,
        moves: bool,
    ) -> Lane {
        let mine = ours.map(|unit| (unit, unit_view(state, unit)));
        let other = theirs.map(|unit| (unit, unit_view(state, unit)));
        let turned = matches!((&mine, &other), (Some((_, a)), Some((_, b))) if a.position != b.position);
        let switches = moves
            && mine
                .as_ref()
                .is_some_and(|(unit, _)| has_exertion(state, unit, ExertionKind::Switch));
        let turns = turned && switches;
        let turned_armor = mine.as_ref().filter(|_| switches).map(|(_, view)| {
            if view.position == Position::Def {
                view.armor - DEFENSE_ARMOR
            } else {
                view.armor + DEFENSE_ARMOR
            }
        });
        Lane {
            strikes: moves
                && mine
                    .as_ref()
                    .is_some_and(|(unit, view)| strikes(state, unit, view)),
            turns,
            turned_armor,
            alike: (!turned || turns)
                && matches!((&mine, &other), (Some((a, _)), Some((b, _))) if a.def_id == b.def_id),
            ours: mine.map(|(unit, view)| body(unit, &view)),
            theirs: other.map(|(unit, view)| body(unit, &view)),
        }
    }
}

fn body(unit: &CardInstance, view: &UnitView) -> Body {
    Body {
        attack: view.attack.max(0),
        max_health: view.max_health,
        damage: unit.damage,
        armor: view.armor,
        pierce: holds(view, KeywordKind::Pierce),
        shield: holds(view, KeywordKind::DivineShield),
        first_strike: holds(view, KeywordKind::FirstStrike),
        taunt: holds(view, KeywordKind::Taunt),
    }
}

/// R8364006: the health of each of `solver`'s Units that wins as it dies.
fn prizes(state: &GameState, solver: PlayerId) -> impl Iterator<Item = i32> {
    unit_row(state, solver)
        .into_iter()
        .flatten()
        .filter(|unit| find_def(Some(state), &unit.def_id).is_some_and(wins_dying))
        .map(|unit| unit_view(state, unit).health)
}

fn mana_of(spell: PlainSpell) -> i32 {
    match spell {
        PlainSpell::Mana { n } => n,
        _ => 0,
    }
}

fn choose(hand: &[(i32, Play)], mana: i32, picked: &mut Vec<Play>, skipped: i32, out: &mut Vec<Vec<Play>>) {
    let Some(((cost, play), rest)) = hand.split_first() else {
        // The mana left would pay for a card skipped: a larger part holds this one.
        if skipped > mana {
            out.push(picked.clone());
        }
        return;
    };
    if *cost <= mana {
        picked.push(*play);
        choose(rest, mana - cost, picked, skipped, out);
        picked.pop();
    }
    choose(rest, mana, picked, skipped.min(*cost), out);
}

fn holds(view: &UnitView, kind: KeywordKind) -> bool {
    view.keywords.iter().any(|keyword| keyword.kind() == kind)
}

fn strikes(state: &GameState, unit: &CardInstance, view: &UnitView) -> bool {
    view.position == Position::Atk
        && !holds(view, KeywordKind::CantAttack)
        && has_exertion(state, unit, ExertionKind::Attack)
        && (!is_sick(state, unit) || holds(view, KeywordKind::Rush) || holds(view, KeywordKind::Charge))
}

fn my_unit(state: &GameState, unit: &CardInstance) -> Mine {
    let view = unit_view(state, unit);
    let attacking = view.position == Position::Atk;
    let attack = view.attack.max(0);
    Mine {
        blow: strikes(state, unit, &view).then_some(Blow {
            attack,
            face: !is_sick(state, unit) || holds(&view, KeywordKind::Charge),
            lifesteal: holds(&view, KeywordKind::Lifesteal),
            cleave: holds(&view, KeywordKind::Cleave),
            pierce: holds(&view, KeywordKind::Pierce),
        }),
        taunt: holds(&view, KeywordKind::Taunt) || !attacking,
        defends: attacking
            && !holds(&view, KeywordKind::CantDefend)
            && !holds(&view, KeywordKind::Wide)
            && has_exertion(state, unit, ExertionKind::Switch),
        wall: Wall {
            attack,
            health: view.health,
            // Defense Position's Armor (§4.1), whether the Unit stands in it yet or not.
            armor: view.armor + DEFENSE_ARMOR,
            shield: holds(&view, KeywordKind::DivineShield),
            first_strike: holds(&view, KeywordKind::FirstStrike),
        },
    }
}

fn their_unit(state: &GameState, unit: &CardInstance, lane: usize) -> Theirs {
    let view = unit_view(state, unit);
    Theirs {
        lane,
        attack: view.attack.max(0),
        health: view.health.max(0),
        armor: view.armor,
        shield: holds(&view, KeywordKind::DivineShield),
        taunt: holds(&view, KeywordKind::Taunt),
        attacks: view.position == Position::Atk && view.attack > 0 && !holds(&view, KeywordKind::CantAttack),
        frenzy: holds(&view, KeywordKind::Frenzy),
    }
}

/// The least health `units` hold together once `pool`'s destroys take the healthiest and its sets lower others.
fn health_left(pool: &Pool, units: impl Iterator<Item = Theirs>) -> i32 {
    let mut healths: Vec<i32> = units.map(|unit| unit.health).collect();
    healths.sort_unstable_by(|a, b| b.cmp(a));
    healths
        .into_iter()
        .skip(pool.destroys)
        .enumerate()
        .map(|(at, health)| {
            if at < pool.sets {
                health.min(pool.set_health)
            } else {
                health
            }
        })
        .sum()
}

/// Lethal: the most a hero can still lose. While a Taunt stands no attack reaches the hero, so either no attack
/// does, or the Taunts take their health out of what is dealt, Unit-only damage first.
fn most_damage(pool: &Pool, theirs: &[Theirs]) -> i32 {
    let walls = health_left(pool, theirs.iter().copied().filter(|unit| unit.taunt));
    let cleaves = swept(theirs) > 1 && pool.blows.iter().any(|blow| blow.cleave);
    let hero = pool.dealt(1, |blow| blow.face) + pool.any;
    if cleaves {
        return hero;
    }
    let units_only = pool.units_only + pool.dealt(1, |blow| !blow.face);
    let through = hero - (walls - units_only).max(0);
    pool.any.max(through)
}

fn marks<'t>(units: impl Iterator<Item = &'t Theirs>) -> Vec<Mark> {
    units
        .map(|unit| Mark::new(unit.health, unit.armor, unit.shield))
        .collect()
}

/// Lethal: whether the hits split into the Taunts' healths and the hero's, or the spells alone deal the hero's.
fn strikes_down(pool: &Pool, theirs: &[Theirs], health: i32) -> bool {
    pool.any >= health
        || pool
            .hits(pool.blows.iter().copied(), swept(theirs))
            .is_none_or(|hits| {
                let mut walls = marks(theirs.iter().filter(|unit| unit.taunt));
                ways(&hits, &mut walls, health, 1) > 0
            })
}

/// Reach health: whether the solver's hero can still heal `owed`. A Lifesteal hit heals what it deals, so it
/// loses what Armor and shields take: each attack does while a Taunt stands, and felling the Taunts takes hits.
fn heals(pool: &Pool, theirs: &[Theirs], owed: i32) -> bool {
    let cleaved = swept(theirs);
    let most = pool.healed + pool.drained + pool.dealt(cleaved, |blow| blow.lifesteal);
    if most < owed {
        return false;
    }
    let taunts = || theirs.iter().filter(|unit| unit.taunt);
    let Some(least) = taunts().map(|unit| unit.armor).min() else {
        return true;
    };
    pool.hits(pool.blows.iter().copied(), cleaved).is_none_or(|hits| {
        let soaked: i32 = pool
            .blows
            .iter()
            .filter(|blow| blow.lifesteal)
            .map(|blow| blow.attack - lands(blow.hit(), least))
            .sum();
        most - soaked >= owed || drains(&hits, &mut marks(taunts()), most - owed)
    })
}

fn clears(pool: &Pool, theirs: &[Theirs]) -> bool {
    let cleaved = swept(theirs) as usize;
    let struck: usize = pool
        .blows
        .iter()
        .map(|blow| if blow.cleave { cleaved } else { 1 })
        .sum();
    struck + pool.spells.len() + pool.destroys >= theirs.len()
        && health_left(pool, theirs.iter().copied()) <= pool.on_units(theirs)
        && pool
            .hits(pool.blows.iter().copied(), swept(theirs))
            .is_none_or(|hits| ways(&hits, &mut marks(theirs.iter()), 0, 1) > 0)
}

/// Survive: whether the enemy's attacks can still deal the solver's hero less than `health`. Each of the solver's Units attacks
/// or defends, and what is dealt kills some of the attackers; the rest attack by lane, each stopped by a Unit
/// that defends, or, with Frenzy, only by one that outlasts its hit or by its own death.
fn lives(pool: &Pool, mine: &[Mine], theirs: &[Theirs], health: i32) -> bool {
    let attackers: Vec<Theirs> = theirs.iter().copied().filter(|unit| unit.attacks).collect();
    let choosing: Vec<&Mine> = mine.iter().filter(|unit| !unit.taunt && unit.defends).collect();
    let walls = mine.iter().map(|unit| &unit.wall).chain(&pool.walls);
    let gain = pool.attack_gain(walls.map(|wall| wall.attack).max().unwrap_or(0));
    let fielded = mine.iter().filter(|unit| unit.blow.is_some()).count();
    let played: i32 = pool.blows.iter().skip(fielded).map(|blow| blow.attack).sum();
    let cleaved = if pool.blows.iter().any(|blow| blow.cleave) {
        swept(theirs)
    } else {
        1
    };
    for split in 0..(1_u32 << choosing.len()) {
        let mut walls: Vec<Wall> = pool.walls.clone();
        let mut struck = played;
        let mut blows: Vec<Blow> = pool.blows.iter().skip(fielded).copied().collect();
        for unit in mine {
            let turns = choosing
                .iter()
                .position(|chosen| std::ptr::eq(*chosen, unit))
                .is_some_and(|at| split & (1 << at) != 0);
            if unit.taunt || turns {
                walls.push(unit.wall);
            }
            if !turns {
                struck += unit.blow.map_or(0, |blow| blow.attack);
                blows.extend(unit.blow);
            }
        }
        let damage = pool.any + pool.units_only + (struck + gain) * cleaved;
        let hits = pool.hits(blows.into_iter(), cleaved);
        for dead in 0..(1_u32 << attackers.len()) {
            let mut healths: Vec<i32> = attackers
                .iter()
                .enumerate()
                .filter(|(at, _)| dead & (1 << at) != 0)
                .map(|(_, unit)| unit.health)
                .collect();
            healths.sort_unstable_by(|a, b| b.cmp(a));
            // A set may lower a health to nearly nothing, so it is read as a destroy.
            let spare = damage - healths.iter().skip(pool.destroys + pool.sets).sum::<i32>();
            if spare < 0 {
                continue;
            }
            let standing = attackers
                .iter()
                .enumerate()
                .filter(|(at, _)| dead & (1 << at) == 0)
                .map(|(_, unit)| *unit);
            if let_through(pool, gain, spare, &walls, standing) >= health {
                continue;
            }
            let dying = attackers
                .iter()
                .enumerate()
                .filter(|(at, _)| dead & (1 << at) != 0)
                .map(|(_, unit)| unit);
            if hits
                .as_ref()
                .is_none_or(|hits| ways(hits, &mut marks(dying), 0, 1) > 0)
            {
                return true;
            }
        }
    }
    false
}

/// What `standing` deals a hero behind `walls`, `spare` damage already dealt among it.
fn let_through(
    pool: &Pool,
    gain: i32,
    spare: i32,
    walls: &[Wall],
    standing: impl Iterator<Item = Theirs>,
) -> i32 {
    let health = |wall: &Wall| {
        (wall.health + pool.healed + pool.buffed_health + pool.sets as i32 * pool.set_health)
            .saturating_mul(2_i32.saturating_pow(pool.doubles))
    };
    // A First Strike saves a wall only where it fells the attacker.
    let outlasts = |wall: &Wall, unit: &Theirs| {
        wall.shield
            || (wall.first_strike && wall.attack + gain + spare >= unit.health)
            || health(wall) > unit.attack - wall.armor
    };
    let mut up = !walls.is_empty();
    let mut struck_back = walls.iter().map(|wall| wall.attack).sum::<i32>() + gain;
    let mut hits = walls.len();
    let mut through = 0;
    for unit in standing {
        let lasts = up && walls.iter().any(|wall| outlasts(wall, &unit));
        let falls = up && struck_back + spare >= unit.health;
        if lasts {
            continue;
        }
        if !unit.frenzy && up {
            hits -= 1;
            up = hits > 0;
        } else if falls {
            struck_back -= (unit.health - spare).max(0);
        } else {
            through += unit.attack;
            up = false;
        }
    }
    through
}
