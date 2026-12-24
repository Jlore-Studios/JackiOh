//! §17.4, R8445001: Mirror's part of the solver's bound: whether the hits left can still leave each lane's two
//! Units alike, or both dead. A relaxation: it reads no order of play, so what it refuses no line reaches.

use super::hits::{Hit, lands};

#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub(super) attack: i32,
    pub(super) max_health: i32,
    pub(super) damage: i32,
    pub(super) armor: i32,
    pub(super) pierce: bool,
    /// A Divine Shield, or a First Strike that may kill first: a hit on it may do nothing.
    pub(super) shield: bool,
    pub(super) first_strike: bool,
    pub(super) taunt: bool,
}

/// One lane: the solver's Unit, the enemy's, and what the solver's may still do.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lane {
    pub(super) ours: Option<Body>,
    pub(super) theirs: Option<Body>,
    pub(super) strikes: bool,
    pub(super) turns: bool,
    pub(super) turned_armor: Option<i32>,
    pub(super) alike: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Spells {
    pub(super) hits: Vec<Hit>,
    pub(super) gains: Vec<(i32, i32)>,
    pub(super) heals: Vec<i32>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Sums {
    ours: i32,
    theirs: i32,
    eased_ours: i32,
    eased_theirs: i32,
    attacked: bool,
}

struct Search<'l> {
    lanes: &'l [Lane],
    spells: &'l Spells,
    /// Each lane's Attacks its Unit may hit with: with no gain, one or more of its own.
    ours: Vec<Vec<i32>>,
    theirs: Vec<Vec<i32>>,
    level: Vec<bool>,
    past_taunts: bool,
}

/// R8445001: whether some handing-out of the attacks and `spells` balances every lane.
pub(super) fn balances(lanes: &[Lane], spells: &Spells) -> bool {
    given(lanes, spells, &mut Vec::new())
}

fn given(lanes: &[Lane], spells: &Spells, to: &mut Vec<Option<(usize, bool)>>) -> bool {
    if to.len() < spells.gains.len() {
        let units = (0..lanes.len()).flat_map(|at| [(at, true), (at, false)]);
        let held = units.filter(|(at, own)| if *own { lanes[*at].ours } else { lanes[*at].theirs }.is_some());
        let choices: Vec<Option<(usize, bool)>> = std::iter::once(None).chain(held.map(Some)).collect();
        return choices.into_iter().any(|choice| {
            to.push(choice);
            let found = given(lanes, spells, to);
            to.pop();
            found
        });
    }
    let gained = |at: usize, own: bool| {
        to.iter()
            .zip(&spells.gains)
            .filter(move |(unit, _)| **unit == Some((at, own)))
            .map(|(_, gain)| *gain)
            .collect::<Vec<(i32, i32)>>()
    };
    let attacks = |body: Option<Body>, gains: &[(i32, i32)]| {
        let mut all = vec![body.map_or(0, |body| body.attack)];
        for (attack, _) in gains {
            let more: Vec<i32> = all.iter().map(|base| base + attack).collect();
            all.extend(more);
        }
        all.sort_unstable();
        all.dedup();
        all
    };
    let mut search = Search {
        lanes,
        spells,
        ours: Vec::new(),
        theirs: Vec::new(),
        level: Vec::new(),
        past_taunts: false,
    };
    let mut apart = 0;
    for (at, lane) in lanes.iter().enumerate() {
        let (ours, theirs) = (gained(at, true), gained(at, false));
        let sum = |gains: &[(i32, i32)]| gains.iter().fold((0, 0), |(a, h), gain| (a + gain.0, h + gain.1));
        let level = match (lane.ours, lane.theirs) {
            (Some(mine), Some(other)) => {
                let (more, extra) = (sum(&ours), sum(&theirs));
                lane.alike
                    && mine.attack + more.0 == other.attack + extra.0
                    && mine.max_health + more.1 == other.max_health + extra.1
            }
            _ => false,
        };
        apart += usize::from(!level && (lane.ours.is_some() || lane.theirs.is_some()));
        search.ours.push(attacks(lane.ours, &ours));
        search.theirs.push(attacks(lane.theirs, &theirs));
        search.level.push(level);
    }
    let strikers = lanes.iter().filter(|lane| lane.strikes).count();
    // Two Units apart must both die. An attack hits one lane's Unit and is struck back in its own, a spell
    // hits in one.
    if apart > 2 * strikers + spells.hits.len() {
        return false;
    }
    let mut sums = vec![Sums::default(); lanes.len()];
    if search.attack(0, &mut sums) {
        return true;
    }
    if lanes
        .iter()
        .any(|lane| lane.theirs.is_some_and(|unit| unit.taunt))
    {
        search.past_taunts = true;
        return search.attack(0, &mut sums);
    }
    false
}

impl Search<'_> {
    fn attack(&self, from: usize, sums: &mut Vec<Sums>) -> bool {
        let Some(lane) = self.lanes.get(from) else {
            return self.spell(0, sums);
        };
        if !self.reachable(from, sums) {
            return false;
        }
        if self.attack(from + 1, sums) {
            return true;
        }
        let Some(mine) = lane.ours.filter(|_| lane.strikes) else {
            return false;
        };
        let taunted = self
            .lanes
            .iter()
            .any(|lane| lane.theirs.is_some_and(|unit| unit.taunt));
        let before = sums[from];
        for (at, target) in self.lanes.iter().enumerate() {
            let Some(target) = target.theirs else {
                continue;
            };
            if taunted && !self.past_taunts && !target.taunt {
                continue;
            }
            let struck = sums[at].theirs;
            let waste = |shield: bool| std::iter::once(None).filter(move |_| shield);
            let blows = self.ours[from]
                .iter()
                .copied()
                .map(Some)
                .chain(waste(target.shield || target.first_strike));
            for blow in blows {
                let backs = self.theirs[at]
                    .iter()
                    .copied()
                    .map(Some)
                    .chain(waste(mine.shield || mine.first_strike));
                for back in backs {
                    let dealt = |attack: Option<i32>, by: Body, on: Body| {
                        attack.map_or(0, |n| lands(Hit::on_units(n, by.pierce), on.armor))
                    };
                    sums[at].theirs = struck + dealt(blow, mine, target);
                    sums[from].ours = before.ours + dealt(back, target, mine);
                    sums[from].attacked = true;
                    if self.attack(from + 1, sums) {
                        return true;
                    }
                    sums[from].ours = before.ours;
                    sums[from].attacked = before.attacked;
                    sums[at].theirs = struck;
                }
            }
        }
        false
    }

    /// Whether the hits left could balance every lane past the attack of `from`: an attack hits one lane beside its
    /// own, a spell one, and none moves a lane further than the damage it carries.
    fn reachable(&self, from: usize, sums: &[Sums]) -> bool {
        let strikes = |at: &usize| *at >= from && self.lanes[*at].strikes;
        let attacks = || (0..self.lanes.len()).filter(strikes);
        let (mut loose, mut owed) = (0, 0_i32);
        for at in (0..self.lanes.len()).filter(|at| !strikes(at)) {
            if !self.settled(at, sums[at]) {
                loose += 1;
                owed = owed.saturating_add(self.owes(at, sums[at]));
            }
        }
        let count = attacks().count() + self.spells.hits.len() + self.spells.heals.len();
        let carried = attacks()
            .map(|at| self.ours[at].last().copied().unwrap_or(0))
            .chain(self.spells.hits.iter().map(|hit| hit.n))
            .chain(self.spells.heals.iter().copied())
            .fold(0, i32::saturating_add);
        loose <= count && owed <= carried
    }

    /// The least damage or healing that balances the lane: its Units' difference made up, or both killed.
    fn owes(&self, at: usize, sums: Sums) -> i32 {
        let lane = &self.lanes[at];
        let left = |body: Option<Body>, taken: i32| {
            body.map_or(0, |body| (body.max_health - body.damage - taken).max(0))
        };
        let both = left(lane.ours, sums.ours) + left(lane.theirs, sums.theirs);
        match (lane.ours, lane.theirs) {
            (Some(mine), Some(other)) if self.level[at] => {
                let difference = (mine.damage + sums.ours) - (other.damage + sums.theirs);
                both.min(difference.abs())
            }
            _ => both,
        }
    }

    fn settled(&self, at: usize, sums: Sums) -> bool {
        let lane = &self.lanes[at];
        let dead =
            |body: Option<Body>, taken: i32| body.is_none_or(|body| body.damage + taken >= body.max_health);
        if dead(lane.ours, sums.ours) && dead(lane.theirs, sums.theirs) {
            return true;
        }
        let (Some(mine), Some(other)) = (lane.ours, lane.theirs) else {
            return false;
        };
        let apart = (mine.damage + sums.ours) - (other.damage + sums.theirs);
        self.level[at]
            && !(lane.turns && sums.attacked)
            && !(self.past_taunts && other.taunt)
            && (-sums.eased_theirs..=sums.eased_ours).contains(&apart)
    }

    fn spell(&self, from: usize, sums: &mut Vec<Sums>) -> bool {
        let count = self.spells.hits.len() + self.spells.heals.len();
        let loose = (0..self.lanes.len())
            .filter(|at| !self.settled(*at, sums[*at]))
            .count();
        if loose == 0 {
            return true;
        }
        if loose > count - from {
            return false;
        }
        let units = (0..self.lanes.len()).flat_map(|at| [(at, true), (at, false)]);
        for (at, own) in units {
            let lane = &self.lanes[at];
            let Some(body) = (if own { lane.ours } else { lane.theirs }) else {
                continue;
            };
            let before = sums[at];
            let Some(hit) = self.spells.hits.get(from) else {
                let heal = self.spells.heals[from - self.spells.hits.len()];
                if own {
                    sums[at].eased_ours += heal;
                } else {
                    sums[at].eased_theirs += heal;
                }
                let found = self.spell(from + 1, sums);
                sums[at] = before;
                if found {
                    return true;
                }
                continue;
            };
            // The hit may land before or after the Unit switches, and a shield may take it.
            let landed = [
                Some(lands(*hit, body.armor)),
                lane.turned_armor.filter(|_| own).map(|armor| lands(*hit, armor)),
                body.shield.then_some(0),
            ];
            for dealt in landed.into_iter().flatten() {
                if own {
                    sums[at].ours = before.ours + dealt;
                } else {
                    sums[at].theirs = before.theirs + dealt;
                }
                let found = self.spell(from + 1, sums);
                sums[at] = before;
                if found {
                    return true;
                }
            }
        }
        self.spell(from + 1, sums)
    }
}
