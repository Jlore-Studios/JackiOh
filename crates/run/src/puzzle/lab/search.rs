//! R9689000: the walk of a lab board's whole turn: the fewest moves that reach the goal, the fewest of them that
//! show no progress, and how often a player who moves at random gets there.

use super::super::Goal;
use super::kit::Kit;
use super::step::{Bench, Board, ENEMY, Move, OWN, Scratch};

/// A certain win, as `Entry::chance` counts one.
pub(in crate::puzzle) const SURE: u64 = 1 << 56;

/// What a position still offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::puzzle) struct Entry {
    /// How often random moves reach the goal, of `SURE`; 0 when none do.
    pub(in crate::puzzle) chance: u64,
    /// A survey's goal: the most damage any line still does to the enemy hero.
    pub(in crate::puzzle) most: i32,
    /// The fewest moves of a line that reaches it.
    pub(in crate::puzzle) moves: u8,
    /// The fewest moves without progress of any line that reaches it, that line or another.
    pub(in crate::puzzle) quiet: u8,
}

impl Entry {
    pub(in crate::puzzle) fn wins(&self) -> bool {
        self.chance > 0
    }
}

/// An open-addressed table: keys are already mixed, and nothing is ever taken out.
struct Memo {
    slots: Vec<(u64, Entry)>,
    held: usize,
}

const MEMO_START: usize = 1 << 12;

impl Memo {
    fn new() -> Memo {
        Memo {
            slots: vec![(0, Entry::default()); MEMO_START],
            held: 0,
        }
    }

    /// The slot that holds `key`, or the open one it would take.
    fn at(slots: &[(u64, Entry)], key: u64) -> usize {
        let mask = slots.len() - 1;
        let mut at = key as usize & mask;
        while slots[at].0 != 0 && slots[at].0 != key {
            at = (at + 1) & mask;
        }
        at
    }

    fn get(&self, key: u64) -> Option<Entry> {
        let (held, entry) = self.slots[Memo::at(&self.slots, key)];
        (held == key).then_some(entry)
    }

    fn put(&mut self, key: u64, entry: Entry) {
        if (self.held + 1) * 2 > self.slots.len() {
            let mut wider = vec![(0, Entry::default()); self.slots.len() * 2];
            for (held, entry) in self.slots.iter().filter(|(held, _)| *held != 0) {
                let at = Memo::at(&wider, *held);
                wider[at] = (*held, *entry);
            }
            self.slots = wider;
        }
        let at = Memo::at(&self.slots, key);
        self.held += usize::from(self.slots[at].0 == 0);
        self.slots[at] = (key, entry);
    }
}

/// Whether `board` stands where `goal` asks.
pub(in crate::puzzle) fn reached(goal: Goal, board: &Board) -> bool {
    if board.health[OWN] <= 0 {
        return false;
    }
    let felled = board.health[ENEMY] <= 0;
    match goal {
        Goal::Lethal | Goal::Win => felled,
        // A fallen enemy hero ends the game before Submit.
        _ if felled => false,
        Goal::ClearBoard => Board::count(&board.units[ENEMY]) == 0,
        Goal::ClearAll => board.permanents() == 0,
        Goal::Mirror | Goal::Survive | Goal::ReachHealth { .. } => false,
    }
}

/// How far `board` still is from `goal`, in the count a player watches.
fn left(goal: Goal, board: &Board) -> i32 {
    match goal {
        Goal::ClearBoard => Board::count(&board.units[ENEMY]) as i32,
        Goal::ClearAll => board.permanents() as i32,
        _ => board.health[ENEMY],
    }
}

/// Why a walk stopped before its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::puzzle) enum Stopped {
    /// It holds as many positions as it may.
    Wide,
    /// A line reaches the goal in fewer moves than asked.
    Short,
}

/// A walk of one board.
pub(in crate::puzzle) struct Walk<'a> {
    kit: &'a Kit,
    goal: Goal,
    /// Whether it asks for the most damage to the enemy hero, whatever that is, in place of the goal.
    survey: bool,
    /// The most positions it looks at.
    most: usize,
    /// The fewest moves an answer may take before the walk gives the board up.
    floor: usize,
    memo: Memo,
    scratch: Scratch,
    /// The move lists of the line it stands on, one after another.
    moves: Vec<Move>,
}

impl<'a> Walk<'a> {
    pub(in crate::puzzle) fn new(kit: &'a Kit, goal: Goal, most: usize) -> Walk<'a> {
        Walk {
            kit,
            goal,
            survey: false,
            most,
            floor: 0,
            memo: Memo::new(),
            scratch: Scratch::default(),
            moves: Vec::new(),
        }
    }

    /// The walk for the most damage a line does to the enemy hero and lives.
    pub(in crate::puzzle) fn survey(kit: &'a Kit, most: usize) -> Walk<'a> {
        Walk {
            survey: true,
            ..Walk::new(kit, Goal::Lethal, most)
        }
    }

    /// The walk, given up as soon as an answer of fewer than `floor` moves shows.
    pub(in crate::puzzle) fn past(self, floor: usize) -> Walk<'a> {
        Walk { floor, ..self }
    }

    pub(in crate::puzzle) fn states(&self) -> usize {
        self.memo.held
    }

    /// What `board` offers.
    pub(in crate::puzzle) fn look(&mut self, board: &Board) -> Result<Entry, Stopped> {
        self.look_from(board, 0)
    }

    fn look_from(&mut self, board: &Board, depth: usize) -> Result<Entry, Stopped> {
        if !self.survey && reached(self.goal, board) {
            return if depth < self.floor {
                Err(Stopped::Short)
            } else {
                Ok(Entry {
                    chance: SURE,
                    ..Entry::default()
                })
            };
        }
        if board.over() {
            return Ok(Entry::default());
        }
        let key = board
            .key(self.kit, self.goal == Goal::Lethal && !self.survey)
            .max(1);
        if let Some(entry) = self.memo.get(key) {
            return if entry.wins() && depth + usize::from(entry.moves) < self.floor {
                Err(Stopped::Short)
            } else {
                Ok(entry)
            };
        }
        if self.memo.held >= self.most {
            return Err(Stopped::Wide);
        }
        let from = self.moves.len();
        let mut here = *board;
        Bench {
            kit: self.kit,
            board: &mut here,
            scratch: &mut self.scratch,
        }
        .moves(&mut self.moves);
        let count = self.moves.len() - from;
        let standing = left(self.goal, board);
        let mut found = Entry {
            chance: 0,
            most: 0,
            moves: u8::MAX,
            quiet: u8::MAX,
        };
        for at in from..from + count {
            let mut next = *board;
            Bench {
                kit: self.kit,
                board: &mut next,
                scratch: &mut self.scratch,
            }
            .make(self.moves[at]);
            let after = self.look_from(&next, depth + 1)?;
            if !after.wins() {
                continue;
            }
            let gone = if self.survey {
                standing - next.health[ENEMY]
            } else {
                0
            };
            let most = after.most + gone;
            if most < found.most {
                continue;
            }
            if most > found.most {
                found = Entry {
                    chance: 0,
                    most,
                    moves: u8::MAX,
                    quiet: u8::MAX,
                };
            }
            found.chance += after.chance / count as u64;
            found.moves = found.moves.min(after.moves + 1);
            let quiet = u8::from(left(self.goal, &next) >= standing);
            found.quiet = found.quiet.min(after.quiet + quiet);
        }
        self.moves.truncate(from);
        if self.survey && found.most == 0 {
            // No damage is left to do: the line has done its most.
            found = Entry {
                chance: SURE,
                ..Entry::default()
            };
        } else if found.moves == u8::MAX {
            found = Entry::default();
        } else {
            // A win is never rounded away.
            found.chance = found.chance.max(1);
        }
        self.memo.put(key, found);
        Ok(found)
    }

    /// The moves from `board`, each with the board it leaves and what that offers.
    pub(in crate::puzzle) fn nexts(&mut self, board: &Board) -> Vec<(Move, Board, Entry)> {
        let mut moves = Vec::new();
        let mut here = *board;
        Bench {
            kit: self.kit,
            board: &mut here,
            scratch: &mut self.scratch,
        }
        .moves(&mut moves);
        moves
            .into_iter()
            .filter_map(|played| {
                let mut next = *board;
                Bench {
                    kit: self.kit,
                    board: &mut next,
                    scratch: &mut self.scratch,
                }
                .make(played);
                let entry = self.look(&next).ok()?;
                Some((played, next, entry))
            })
            .collect()
    }

    /// Whether the walk's goal is reached at `board`: a survey's, once no more damage is to be done.
    fn ended(&mut self, board: &Board) -> bool {
        if self.survey {
            self.look(board).is_ok_and(|entry| entry.most == 0)
        } else {
            reached(self.goal, board)
        }
    }

    /// Whether the move from `here` to `next` keeps a survey's most damage in reach.
    fn on_course(&mut self, here: &Board, next: &Board, entry: &Entry) -> bool {
        !self.survey
            || self
                .look(here)
                .is_ok_and(|all| here.health[ENEMY] - next.health[ENEMY] + entry.most == all.most)
    }

    /// The Deaths a shortest line from `board` sets off, and the cards it draws.
    pub(in crate::puzzle) fn links(&mut self, board: &Board) -> (usize, usize) {
        let line = self.line(board);
        let mut here = *board;
        self.scratch.links = 0;
        for played in line {
            Bench {
                kit: self.kit,
                board: &mut here,
                scratch: &mut self.scratch,
            }
            .make(played);
        }
        let drawn = board.library().count() - here.library().count();
        (self.scratch.links, drawn)
    }

    /// A shortest line from `board`, whose `look` won.
    pub(in crate::puzzle) fn line(&mut self, board: &Board) -> Vec<Move> {
        self.floor = 0;
        let mut line = Vec::new();
        let mut here = *board;
        while !self.ended(&here) {
            let Some((played, next, _)) = self
                .nexts(&here)
                .into_iter()
                .filter(|(_, next, entry)| entry.wins() && self.on_course(&here, next, entry))
                .min_by_key(|(_, _, entry)| (entry.moves, entry.chance))
            else {
                break;
            };
            line.push(played);
            here = next;
        }
        line
    }
}
