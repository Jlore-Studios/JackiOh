//! R9689000: the lab's dealer. It draws a board of the kit's cards at random, then changes it one card at a time,
//! keeping what makes its shortest answer longer, less direct and harder to come upon.

use jackioh_engine::config::PERCENT;
use jackioh_engine::position::{DefRef, FieldEntry, FieldSetup, GamePosition, PileSetup, SideSetup};
use jackioh_engine::puzzle::{PuzzlePolicy, build_puzzle_game};
use jackioh_engine::reduce::reduce;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{Action, ActionBody, Row};
use serde::{Deserialize, Serialize};

use super::super::Goal;
use super::super::generate::{SOLVER, between};
use super::board::{BACKROW, Board, ENEMY, LANES, OWN, Slot, UNITS};
use super::kit::Kit;
use super::search::{Entry, SURE, Walk};
use super::table;
use super::theme::{Shelf, Theme};
use crate::config::{
    LabProfile, LabSize, LabTarget, PUZZLE_DEAL_TURN, PUZZLE_LAB_DAMAGED_PERCENT, PUZZLE_LAB_DEATH_PERCENT,
    PUZZLE_LAB_DRAW_PERCENT, PUZZLE_LAB_LOCKS, PUZZLE_LAB_PLENTY, PUZZLE_LAB_RADIANT_PERCENT,
    PUZZLE_LAB_SCORE, PUZZLE_LAB_SHELVES, PUZZLE_LAB_STALE, PUZZLE_LAB_START, PUZZLE_LAB_TWICE_PERCENT,
};

/// R9689000: how hard a lab puzzle is, proven by a finished walk of its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabAnswer {
    /// The fewest moves of any answer, Submit left out.
    pub moves: u32,
    /// The fewest moves of any answer that show no progress toward the goal.
    pub quiet: u32,
    /// How many times a random player's chance halves before it is that of an answer.
    pub rarity: u32,
    /// The Deaths its shortest answer sets off.
    pub links: u32,
    /// The cards that answer draws.
    pub drawn: u32,
    /// The positions the turn holds.
    pub positions: u64,
}

/// A board and what its walk found.
#[derive(Clone, Copy, Debug)]
pub(in crate::puzzle) struct Found {
    pub(super) board: Board,
    pub(super) entry: Entry,
    pub(super) states: usize,
    pub(super) links: usize,
    pub(super) drawn: usize,
}

impl Found {
    pub(super) fn rarity(&self) -> u32 {
        (SURE / self.entry.chance.max(1)).ilog2()
    }

    pub(in crate::puzzle) fn answer(&self) -> LabAnswer {
        LabAnswer {
            moves: self.entry.moves.into(),
            quiet: self.entry.quiet.into(),
            rarity: self.rarity(),
            links: self.links as u32,
            drawn: self.drawn as u32,
            positions: self.states as u64,
        }
    }

    /// What the climb betters.
    fn score(&self) -> i64 {
        let shown = self.board.permanents() + self.board.hand().count() + self.board.library().count();
        let per = PUZZLE_LAB_SCORE;
        i64::from(self.entry.moves) * per.moves
            + i64::from(self.entry.quiet) * per.quiet
            + i64::from(self.rarity()) * per.rarity
            + self.links as i64 * per.links
            + self.drawn as i64 * per.drawn
            - shown as i64 * per.shown
    }

    pub(super) fn meets(&self, target: &LabTarget) -> bool {
        usize::from(self.entry.moves) >= target.moves
            && usize::from(self.entry.quiet) >= target.quiet
            && self.rarity() >= target.rarity
            && self.links >= target.links
    }
}

pub(super) fn pick(rng: &mut Rng, from: &[u8]) -> u8 {
    from[rng.int(from.len() as i32) as usize]
}

pub(super) fn odds(rng: &mut Rng, percent: i32) -> bool {
    rng.int(PERCENT) < percent
}

/// A dealer of one goal's boards.
pub(in crate::puzzle) struct Dealer<'a> {
    kit: &'a Kit,
    pub(in crate::puzzle) goal: Goal,
    profile: &'a LabProfile,
    /// What it deals about and from which cards, and the positions past which it picks others.
    about: Option<(Theme, Shelf<'a>, usize)>,
    /// Every position its walks looked at.
    pub(in crate::puzzle) walked: usize,
}

impl<'a> Dealer<'a> {
    pub(in crate::puzzle) fn new(kit: &'a Kit, goal: Goal, profile: &'a LabProfile) -> Dealer<'a> {
        Dealer {
            kit,
            goal,
            profile,
            about: None,
            walked: 0,
        }
    }

    /// Whether it has positions left to deal another candidate from.
    pub(in crate::puzzle) fn deals_on(&self) -> bool {
        self.walked < self.profile.positions
    }

    /// What its goal's answers must be at least.
    pub(in crate::puzzle) fn target(&self) -> &'a LabTarget {
        if matches!(self.goal, Goal::ClearAll | Goal::Win) {
            &self.profile.clear_all
        } else {
            &self.profile.target
        }
    }

    fn unit(&self, shelf: &Shelf, rng: &mut Rng) -> Slot {
        let from = if odds(rng, PUZZLE_LAB_DEATH_PERCENT) {
            &shelf.deaths
        } else {
            &shelf.plain
        };
        let piece = pick(rng, from);
        let radiant = odds(rng, PUZZLE_LAB_RADIANT_PERCENT);
        let mut slot = self.kit.standing(piece, radiant);
        let health = self.kit.piece(piece).face(radiant).health;
        if health > 1 && odds(rng, PUZZLE_LAB_DAMAGED_PERCENT) {
            slot.wound(1 + rng.int(health - 1));
        }
        slot
    }

    fn field(&self, shelf: &Shelf, rng: &mut Rng, side: usize) -> Slot {
        let piece = pick(rng, &shelf.fields[side]);
        self.kit.standing(piece, odds(rng, PUZZLE_LAB_RADIANT_PERCENT))
    }

    /// The sizes a deal about `theme` keeps to.
    fn size(&self, theme: Theme) -> LabSize {
        theme.size(&self.profile.size)
    }

    /// A board to climb from, of the fewest cards the size allows: a crowded one seldom has an answer at all.
    fn random(&self, theme: Theme, shelf: &Shelf, rng: &mut Rng) -> Board {
        let size = &self.size(theme);
        let mut board = Board::empty(
            between(rng, size.mana) as i32,
            [between(rng, size.health) as i32, PUZZLE_LAB_PLENTY],
        );
        theme.set(shelf, &mut board, size, rng);
        for (side, (units, fields)) in [(size.own, size.own_fields), (size.enemy, size.enemy_fields)]
            .into_iter()
            .enumerate()
        {
            for (unit, wanted) in [(true, units.0), (false, fields.0)] {
                let rows = if unit { &board.units } else { &board.fields };
                for _ in Board::count(&rows[side])..wanted {
                    let slot = if unit {
                        self.unit(shelf, rng)
                    } else {
                        self.field(shelf, rng, side)
                    };
                    // A GIGA with no room left stays out.
                    let from = rng.int(LANES as i32) as usize;
                    let _ = (0..LANES).any(|lane| board.place(side, (from + lane) % LANES, unit, slot));
                }
            }
        }
        if self.goal == Goal::ClearAll && board.fields.iter().any(|row| Board::count(row) > 0) {
            shelf.put(pick(rng, &shelf.breaks), &mut board, size, rng);
        }
        if !shelf.draws.is_empty() && odds(rng, PUZZLE_LAB_DRAW_PERCENT) {
            board.hold(pick(rng, &shelf.draws));
        }
        while board.hand().count() < size.hand.0 {
            board.hold(pick(rng, &shelf.hand));
        }
        let library: Vec<u8> = (0..between(rng, size.library))
            .map(|_| pick(rng, &shelf.hand))
            .collect();
        board.stack(&library);
        board
    }

    /// `board` with one thing about it changed, or `None` for a change its size or its theme rules out.
    fn changed(&self, theme: Theme, shelf: &Shelf, board: &Board, rng: &mut Rng) -> Option<Board> {
        let size = &self.size(theme);
        let mut next = *board;
        let side = rng.int(2) as usize;
        let lane = rng.int(LANES as i32) as usize;
        let (units, fields) = [(size.own, size.own_fields), (size.enemy, size.enemy_fields)][side];
        match rng.int(if theme == Theme::Locks { 14 } else { 12 }) {
            0..=2 => {
                next.units[side][lane] = Slot::OPEN;
                next.place(side, lane, true, self.unit(shelf, rng))
                    .then_some(())?;
            }
            3 => next.units[side][lane] = Slot::OPEN,
            4 => {
                let other = rng.int(LANES as i32) as usize;
                let (here, there) = (next.units[side][lane], next.units[side][other]);
                next.units[side][lane] = Slot::OPEN;
                next.units[side][other] = Slot::OPEN;
                for (lane, slot) in [(other, here), (lane, there)] {
                    if slot.piece().is_some() {
                        next.place(side, lane, true, slot).then_some(())?;
                    }
                }
            }
            5 => {
                let slot = next.units[side][lane];
                let piece = slot.piece()?;
                let mut turned = self.kit.standing(piece, !slot.radiant());
                turned.wound(
                    slot.damage()
                        .min(self.kit.piece(piece).face(!slot.radiant()).health - 1),
                );
                next.units[side][lane] = turned;
            }
            6 => {
                let slot = &mut next.units[side][lane];
                let health = self.kit.piece(slot.piece()?).face(slot.radiant()).health;
                slot.wound(rng.int(health));
            }
            7 => {
                next.fields[side][lane] = Slot::OPEN;
                next.place(side, lane, false, self.field(shelf, rng, side))
                    .then_some(())?;
            }
            8 => next.fields[side][lane] = Slot::OPEN,
            9 | 10 => {
                let mut hand: Vec<u8> = board.hand().collect();
                let mut library: Vec<u8> = board.library().collect();
                let pile = if odds(rng, PUZZLE_LAB_DRAW_PERCENT) {
                    &mut library
                } else {
                    &mut hand
                };
                let at = rng.int(pile.len() as i32 + 1) as usize;
                match rng.int(4) {
                    0 if at < pile.len() => {
                        pile.remove(at);
                    }
                    1 => pile.insert(at, pick(rng, &shelf.hand)),
                    _ => *pile.get_mut(at)? = pick(rng, &shelf.hand),
                }
                next.deal(&hand, &library);
            }
            11 => {
                if rng.int(2) == 0 {
                    next.mana += if rng.int(2) == 0 { 1 } else { -1 };
                } else {
                    next.health[OWN] += if rng.int(2) == 0 { 1 } else { -1 };
                }
            }
            _ => next.toggle_lock(side, rng.int(2) as usize, lane),
        }
        let within = |(low, high): (usize, usize), count: usize| (low..=high).contains(&count);
        let fits = within(units, Board::count(&next.units[side]))
            && within(fields, Board::count(&next.fields[side]))
            && within(size.hand, next.hand().count())
            && within(size.library, next.library().count())
            && within(size.mana, next.mana.max(0) as usize)
            && within(size.health, next.health[OWN].max(0) as usize)
            && next.locks() <= PUZZLE_LAB_LOCKS.1
            && theme.stands(self.kit, &next);
        (fits && next != *board).then_some(next)
    }

    /// What `board`'s walk finds, or `None` when no line of `floor` moves or more is its shortest answer or the turn is
    /// too wide to walk. A Lethal's enemy hero gets the health only the best lines take.
    fn weigh(&mut self, board: &Board, floor: usize) -> Option<Found> {
        let mut board = *board;
        board.health[ENEMY] = PUZZLE_LAB_PLENTY;
        let lethal = self.goal == Goal::Lethal;
        let mut walk = if lethal {
            Walk::survey(self.kit, self.profile.size.states)
        } else {
            Walk::new(self.kit, self.goal, self.profile.size.states).past(floor)
        };
        let looked = walk.look(&board);
        self.walked += walk.states();
        let entry = looked
            .ok()
            .filter(|entry| entry.wins() && usize::from(entry.moves) >= floor)?;
        let (links, drawn) = walk.links(&board);
        if lethal {
            board.health[ENEMY] = entry.most;
        }
        Some(Found {
            board,
            entry,
            states: walk.states(),
            links,
            drawn,
        })
    }

    /// `board` walked to its end as the game plays it: a survey does not see a blow that fells the enemy hero cut a
    /// move short.
    fn walk(&mut self, board: Board) -> Option<Found> {
        let mut walk = Walk::proof(self.kit, self.goal, self.profile.size.proof);
        let found = found(&mut walk, board);
        self.walked += walk.states();
        found
    }

    /// `found` walked to its end, without its deck where no line cares for it.
    pub(super) fn proven(&mut self, found: Found) -> Option<Found> {
        let found = self.walk(found.board)?;
        let mut bare = found.board;
        bare.stack(&[]);
        let bare = self.walk(bare).filter(|bare| bare.entry == found.entry);
        Some(bare.unwrap_or(found))
    }

    /// R9983013: whether the theme is in the answer: with its cards gone, or its Locks open, no line reaches the goal,
    /// or the fewest moves of one are others.
    pub(super) fn matters(&mut self, theme: Theme, found: &Found) -> bool {
        let Some(mut bare) = theme.stripped(self.kit, &found.board) else {
            return true;
        };
        // The health a Lethal asks for stays.
        bare.health = found.board.health;
        let mut walk = Walk::proof(self.kit, self.goal, self.profile.size.proof);
        let looked = walk.look(&bare);
        self.walked += walk.states();
        looked.is_ok_and(|entry| !entry.wins() || entry.moves != found.entry.moves)
    }

    /// Whether the proof will find what the climb did, and the answer turns on the theme.
    pub(super) fn holds(&mut self, theme: Theme, found: &Found) -> bool {
        self.walk(found.board)
            .is_some_and(|proof| proof.meets(self.target()))
            && self.matters(theme, found)
    }

    /// One board about `theme`, bettered a change at a time until it meets the target or `PUZZLE_LAB_STALE` changes in
    /// a row better nothing.
    pub(super) fn climb(&mut self, theme: Theme, shelf: &Shelf, rng: &mut Rng) -> Option<Found> {
        let start = self.random(theme, shelf, rng);
        if !theme.stands(self.kit, &start) {
            return None;
        }
        let mut best = self.weigh(&start, PUZZLE_LAB_START)?;
        let target = self.target();
        let mut stale = 0;
        let mut done = best.meets(target) && self.holds(theme, &best);
        while stale < PUZZLE_LAB_STALE && !done {
            stale += 1;
            let mut next = self.changed(theme, shelf, &best.board, rng);
            if rng.int(PERCENT) < PUZZLE_LAB_TWICE_PERCENT {
                next = next.and_then(|next| self.changed(theme, shelf, &next, rng));
            }
            let Some(next) = next else {
                continue;
            };
            if let Some(found) = self.weigh(&next, usize::from(best.entry.moves))
                && found.score() >= best.score()
            {
                if found.score() > best.score() {
                    stale = 0;
                }
                best = found;
                done = best.meets(target) && self.holds(theme, &best);
            }
        }
        Some(best)
    }

    /// The next board drawn that has an answer, bettered and proven, or why it is no puzzle.
    pub(in crate::puzzle) fn candidate(&mut self, rng: &mut Rng) -> Result<Found, &'static str> {
        let target = self.target();
        let (theme, shelf, until) = self
            .about
            .take()
            .filter(|(_, _, until)| self.walked < *until)
            .unwrap_or_else(|| {
                let theme = Theme::drawn(rng, self.goal);
                let until = self.walked + self.profile.positions / PUZZLE_LAB_SHELVES;
                (theme, Shelf::new(self.kit, self.goal, theme, rng), until)
            });
        let climbed = loop {
            if let Some(found) = self.climb(theme, &shelf, rng) {
                break Some(found);
            }
            if self.walked >= until {
                break None;
            }
        };
        self.about = Some((theme, shelf, until));
        let found = climbed.ok_or("no board drawn has an answer")?;
        if !found.meets(target) {
            return Err("no change makes the board hard enough");
        }
        let found = self.proven(found).ok_or("the turn is too wide to prove")?;
        if !found.meets(target) {
            return Err("the proof finds an easier answer");
        }
        if !self.matters(theme, &found) {
            return Err("the answer does not turn on what the puzzle is about");
        }
        Ok(found)
    }

    /// `found` as a game position, and its shortest answer as the engine's actions, Submit included.
    pub(in crate::puzzle) fn played(
        &self,
        found: &Found,
        seed: &str,
    ) -> Result<(GamePosition, Vec<Action>), &'static str> {
        let position = position(self.kit, &found.board, seed);
        let mut walk = Walk::proof(self.kit, self.goal, self.profile.size.proof);
        walk.look(&found.board)
            .map_err(|_| "the turn is too wide to prove")?;
        let mut state = build_puzzle_game(&position, self.goal.stop(PuzzlePolicy::V1))
            .map_err(|_| "the dealt position is refused")?;
        let mut line = Vec::new();
        for wanted in walk.line(&found.board) {
            let body = table::body_of(self.kit, &state, SOLVER, wanted)
                .ok_or("the engine does not list the move")?;
            let action = Action::new(body, SOLVER, format!("solve-{}", line.len()));
            let result = reduce(&state, &action);
            if result.error.is_some() {
                return Err("the engine refuses the move");
            }
            line.push(action);
            state = result.state;
        }
        if state.result.is_none() {
            line.push(Action::new(
                ActionBody::EndTurn,
                SOLVER,
                format!("solve-{}", line.len()),
            ));
        }
        Ok((position, line))
    }
}

/// What `walk` finds of `board`, which it holds to its end.
fn found(walk: &mut Walk, board: Board) -> Option<Found> {
    let entry = walk.look(&board).ok().filter(Entry::wins)?;
    let (links, drawn) = walk.links(&board);
    Some(Found {
        board,
        entry,
        links,
        drawn,
        states: walk.states(),
    })
}

#[cfg(test)]
pub(super) fn answer(kit: &Kit, board: Board, goal: Goal, most: usize) -> Option<LabAnswer> {
    found(&mut Walk::proof(kit, goal, most), board).map(|found| found.answer())
}

/// The dealt board as a game position.
pub(super) fn position(kit: &Kit, board: &Board, seed: &str) -> GamePosition {
    let row = |slots: &[Slot; LANES], row: Row| -> Vec<FieldSetup> {
        slots
            .iter()
            .enumerate()
            .filter_map(|(lane, slot)| {
                Some(FieldSetup::Entry(FieldEntry {
                    card: DefRef {
                        def: Some(kit.piece(slot.piece()?).id.to_string()),
                        def_id: None,
                    },
                    row: Some(row),
                    lane: Some(lane as i32 + 1),
                    radiant: slot.radiant().then_some(true),
                    damage: (slot.damage() > 0).then_some(slot.damage()),
                    ..FieldEntry::default()
                }))
            })
            .collect()
    };
    let pile = |cards: Vec<u8>| -> Vec<PileSetup> {
        cards
            .into_iter()
            .map(|piece| PileSetup::Name(kit.piece(piece).id.to_string()))
            .collect()
    };
    let locked = |at: usize, row: usize| -> Option<Vec<i32>> {
        let lanes: Vec<i32> = (0..LANES)
            .filter(|lane| board.is_locked(at, row, *lane))
            .map(|lane| lane as i32 + 1)
            .collect();
        (!lanes.is_empty()).then_some(lanes)
    };
    let side = |at: usize| SideSetup {
        field: Some(row(&board.units[at], Row::Units)),
        backrow: Some(row(&board.fields[at], Row::Backrow)),
        health: Some(board.health[at]),
        locked_units: locked(at, UNITS),
        locked_backrow: locked(at, BACKROW),
        ..SideSetup::default()
    };
    GamePosition {
        seed: seed.to_string(),
        rng_cursor: None,
        turn: PUZZLE_DEAL_TURN,
        active: SOLVER,
        p1: SideSetup {
            hand: Some(pile(board.hand().collect())),
            library: Some(pile(board.library().collect())),
            mana: Some(board.mana),
            ..side(OWN)
        },
        p2: side(ENEMY),
    }
}
