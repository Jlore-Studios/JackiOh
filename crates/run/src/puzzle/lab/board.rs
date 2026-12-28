//! R9689000: the lab's board: what each zone holds, the hand, the library, the Locks and both heroes.

use jackioh_engine::config::{BACKROW_ZONES, UNIT_ZONES};

use super::kit::Kit;

pub(in crate::puzzle) const LANES: usize = UNIT_ZONES as usize;
const _: () = assert!(BACKROW_ZONES as usize == LANES);

/// The solver's side of the lab's arrays, and the enemy's.
pub(in crate::puzzle) const OWN: usize = 0;
pub(in crate::puzzle) const ENEMY: usize = 1;

/// The most cards a lab's hand and library hold together.
pub(in crate::puzzle) const LAB_CARDS: usize = 10;

/// An empty zone's piece.
pub(super) const NONE: u8 = u8::MAX;

/// A side's rows, as `locked` counts them.
pub(super) const UNITS: usize = 0;
pub(super) const BACKROW: usize = 1;

/// A Unit's marks.
pub(super) const RADIANT: u16 = 1;
pub(super) const SHIELD: u16 = 1 << 1;
pub(super) const DEFENSE: u16 = 1 << 2;
pub(super) const ATTACKED: u16 = 1 << 3;
pub(super) const SWITCHED: u16 = 1 << 4;
pub(super) const SICK: u16 = 1 << 5;
pub(super) const RUSH: u16 = 1 << 6;
pub(super) const DOOMED: u16 = 1 << 7;
/// It has come back by Reborn, once.
pub(super) const RETURNED: u16 = 1 << 8;
/// R9983000: it is GIGA, printed or grown: it fills its lane and the next one, both rows.
pub(super) const BIG: u16 = 1 << 9;
/// It was given Flying.
pub(super) const FLYING: u16 = 1 << 10;
/// A Field Spell's own marks beside `RADIANT` and `DOOMED`: its Activate is spent, and a Weighted Coin's
/// next side is tails.
pub(super) const USED: u16 = 1 << 1;
pub(super) const TAILS: u16 = 1 << 2;

/// What a zone holds, a Unit or a Field Spell. Two are equal when a player could not tell them apart.
#[derive(Clone, Copy, Debug, Eq)]
pub(in crate::puzzle) struct Slot {
    pub(super) piece: u8,
    pub(super) marks: u16,
    pub(super) damage: u8,
    pub(super) attack: i16,
    pub(super) health: i16,
    /// Its number in the last move's resolution, so a trigger finds its own card wherever it moved, or none.
    pub(super) stay: u8,
}

pub(super) const EMPTY: Slot = Slot::OPEN;

impl PartialEq for Slot {
    fn eq(&self, other: &Slot) -> bool {
        self.word() == other.word()
    }
}

impl Slot {
    /// An empty zone.
    pub(in crate::puzzle) const OPEN: Slot = Slot {
        piece: NONE,
        marks: 0,
        damage: 0,
        attack: 0,
        health: 0,
        stay: 0,
    };

    pub(in crate::puzzle) fn standing(piece: u8, radiant: bool) -> Slot {
        Slot {
            piece,
            marks: if radiant { RADIANT } else { 0 },
            ..EMPTY
        }
    }

    /// All of it but its number, in one word: a mark on an empty zone is no card's.
    fn word(&self) -> u64 {
        if self.piece == NONE {
            return u64::from(NONE);
        }
        u64::from(self.piece)
            | u64::from(self.marks) << 8
            | u64::from(self.damage) << 24
            | u64::from(self.attack as u16) << 32
            | u64::from(self.health as u16) << 48
    }

    pub(in crate::puzzle) fn piece(&self) -> Option<u8> {
        (self.piece != NONE).then_some(self.piece)
    }

    pub(in crate::puzzle) fn radiant(&self) -> bool {
        self.has(RADIANT)
    }

    pub(in crate::puzzle) fn damage(&self) -> i32 {
        i32::from(self.damage)
    }

    pub(in crate::puzzle) fn wound(&mut self, damage: i32) {
        self.damage = damage.clamp(0, i32::from(u8::MAX)) as u8;
    }

    pub(super) fn grow(&mut self, attack: i32, health: i32) {
        self.attack += attack as i16;
        self.health += health as i16;
    }

    /// Its marks in letters, its damage and its buffs, for a test's failure to show.
    #[cfg(test)]
    pub(super) fn told(&self) -> String {
        let marks: String = [
            (RADIANT, '*'),
            (SHIELD, 'v'),
            (DEFENSE, 'd'),
            (ATTACKED, 'a'),
            (SWITCHED, 's'),
            (SICK, 'z'),
            (RUSH, 'r'),
            (DOOMED, 'x'),
            (RETURNED, 'b'),
            (BIG, 'G'),
            (FLYING, 'f'),
        ]
        .iter()
        .filter(|(mark, _)| self.has(*mark))
        .map(|(_, letter)| *letter)
        .collect();
        format!("{marks}(-{} {:+}/{:+})", self.damage, self.attack, self.health)
    }

    pub(super) fn has(&self, mark: u16) -> bool {
        self.marks & mark != 0
    }

    pub(super) fn mark(&mut self, mark: u16) {
        self.marks |= mark;
    }

    pub(super) fn clear(&mut self, mark: u16) {
        self.marks &= !mark;
    }

    /// The last lane it fills, standing in `lane`.
    pub(super) fn last(&self, lane: usize) -> usize {
        lane + usize::from(self.has(BIG))
    }
}

/// The solver's turn as the lab holds it: every card in the open, the library in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::puzzle) struct Board {
    pub(in crate::puzzle) units: [[Slot; LANES]; 2],
    pub(in crate::puzzle) fields: [[Slot; LANES]; 2],
    /// The zones Locked by side and row, a bit a lane.
    pub(super) locked: [[u8; 2]; 2],
    /// The hand in piece order, `NONE` past its end.
    hand: [u8; LAB_CARDS],
    library: [u8; LAB_CARDS],
    /// How far into the library the solver has drawn, and each side's draws from an empty one: the enemy's holds none.
    pub(super) drawn: u8,
    pub(super) fatigue: [u8; 2],
    /// The side a card's text has won for.
    pub(super) won: Option<u8>,
    pub(in crate::puzzle) mana: i32,
    pub(in crate::puzzle) health: [i32; 2],
}

/// Where a move points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::puzzle) enum Aim {
    Nothing,
    Hero(u8),
    Unit(u8, u8),
    Field(u8, u8),
    /// The solver's own zone the card goes to, a GIGA's first lane.
    Zone(u8),
}

/// A move of the solver's; Submit is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::puzzle) enum Move {
    Attack {
        lane: u8,
        at: Aim,
    },
    Switch {
        lane: u8,
    },
    Activate {
        lane: u8,
        at: Aim,
    },
    /// Radiant Coda Aeterna's Activate: it is Tributed.
    Tribute {
        lane: u8,
    },
    Play {
        piece: u8,
        at: Aim,
    },
}

pub(super) fn other(side: usize) -> usize {
    1 - side
}

impl Board {
    pub(in crate::puzzle) fn empty(mana: i32, health: [i32; 2]) -> Board {
        Board {
            units: [[EMPTY; LANES]; 2],
            fields: [[EMPTY; LANES]; 2],
            locked: [[0; 2]; 2],
            hand: [NONE; LAB_CARDS],
            library: [NONE; LAB_CARDS],
            drawn: 0,
            fatigue: [0; 2],
            won: None,
            mana,
            health,
        }
    }

    pub(in crate::puzzle) fn hand(&self) -> impl Iterator<Item = u8> {
        self.hand.iter().copied().take_while(|piece| *piece != NONE)
    }

    /// The cards still to draw, the next first.
    pub(in crate::puzzle) fn library(&self) -> impl Iterator<Item = u8> {
        self.library
            .iter()
            .copied()
            .skip(usize::from(self.drawn))
            .take_while(|piece| *piece != NONE)
    }

    pub(in crate::puzzle) fn hold(&mut self, piece: u8) {
        let at = self
            .hand
            .iter()
            .position(|held| *held > piece)
            .unwrap_or(LAB_CARDS);
        if self.hand[LAB_CARDS - 1] == NONE && at < LAB_CARDS {
            self.hand[at..].rotate_right(1);
            self.hand[at] = piece;
        }
    }

    pub(super) fn spend(&mut self, piece: u8) {
        if let Some(at) = self.hand.iter().position(|held| *held == piece) {
            self.hand[at..].rotate_left(1);
            self.hand[LAB_CARDS - 1] = NONE;
        }
    }

    /// Its hand and library, dealt anew.
    pub(in crate::puzzle) fn deal(&mut self, hand: &[u8], library: &[u8]) {
        self.hand = [NONE; LAB_CARDS];
        self.library = [NONE; LAB_CARDS];
        hand.iter().for_each(|piece| self.hold(*piece));
        self.stack(library);
    }

    pub(in crate::puzzle) fn stack(&mut self, cards: &[u8]) {
        for (at, piece) in cards.iter().take(LAB_CARDS).enumerate() {
            self.library[at] = *piece;
        }
    }

    pub(in crate::puzzle) fn lock(&mut self, side: usize, row: usize, lane: usize) {
        self.locked[side][row] |= 1 << lane;
    }

    pub(super) fn is_locked(&self, side: usize, row: usize, lane: usize) -> bool {
        self.locked[side][row] & 1 << lane != 0
    }

    pub(super) fn toggle_lock(&mut self, side: usize, row: usize, lane: usize) {
        self.locked[side][row] ^= 1 << lane;
    }

    pub(super) fn unlock(&mut self) {
        self.locked = [[0; 2]; 2];
    }

    /// The Locked zones of both sides.
    pub(in crate::puzzle) fn locks(&self) -> usize {
        self.locked
            .iter()
            .flatten()
            .map(|row| row.count_ones() as usize)
            .sum()
    }

    /// The lane of the GIGA that covers `lane` from the one before it.
    fn cover(&self, side: usize, lane: usize) -> Option<usize> {
        let before = lane.checked_sub(1)?;
        self.units[side].get(before)?.has(BIG).then_some(before)
    }

    /// The lane of the Unit that fills `lane`: its own, or a GIGA's first.
    pub(super) fn unit_at(&self, side: usize, lane: usize) -> Option<usize> {
        let slot = self.units[side].get(lane)?;
        if slot.piece != NONE {
            Some(lane)
        } else {
            self.cover(side, lane)
        }
    }

    /// Whether nothing fills the backrow zone, a GIGA of the unit row included.
    fn clear_behind(&self, side: usize, lane: usize) -> bool {
        self.fields[side][lane].piece == NONE
            && !self.units[side][lane].has(BIG)
            && self.cover(side, lane).is_none()
    }

    /// Whether a Field Spell may be played there.
    pub(in crate::puzzle) fn takes_field(&self, side: usize, lane: usize) -> bool {
        self.clear_behind(side, lane) && !self.is_locked(side, BACKROW, lane)
    }

    /// Whether a Unit fits there, `big` for a GIGA, whatever is Locked.
    pub(in crate::puzzle) fn fits(&self, side: usize, lane: usize, big: bool) -> bool {
        self.lanes(lane, big).is_some_and(|mut lanes| {
            lanes.all(|lane| self.unit_at(side, lane).is_none() && (!big || self.clear_behind(side, lane)))
        })
    }

    /// Whether a Unit may be played there.
    pub(in crate::puzzle) fn takes_unit(&self, side: usize, lane: usize, big: bool) -> bool {
        self.fits(side, lane, big)
            && self.lanes(lane, big).is_some_and(|mut lanes| {
                lanes.all(|lane| {
                    !self.is_locked(side, UNITS, lane) && (!big || !self.is_locked(side, BACKROW, lane))
                })
            })
    }

    /// The lanes a Unit fills from `lane`, or `None` past the row's end.
    fn lanes(&self, lane: usize, big: bool) -> Option<std::ops::RangeInclusive<usize>> {
        let last = lane + usize::from(big);
        (last < LANES).then_some(lane..=last)
    }

    #[cfg(test)]
    pub(super) fn tire(&mut self, side: usize, draws: i32) {
        self.fatigue[side] = draws as u8;
    }

    /// The same board, its library's drawn cards put out of mind.
    #[cfg(test)]
    pub(super) fn squared(mut self) -> Board {
        let library: Vec<u8> = self.library().collect();
        self.library = [NONE; LAB_CARDS];
        self.drawn = 0;
        self.stack(&library);
        self
    }

    /// Every card on the field, in the hand and in the library, by piece.
    pub(super) fn pieces(&self) -> impl Iterator<Item = u8> {
        let stand = self.units.iter().chain(&self.fields).flatten();
        stand
            .filter_map(Slot::piece)
            .chain(self.hand())
            .chain(self.library())
    }

    /// Puts `slot` where nothing stands in its way, in the unit row for a `unit`, or says it does not fit.
    pub(super) fn place(&mut self, side: usize, lane: usize, unit: bool, slot: Slot) -> bool {
        let fits = if unit {
            self.fits(side, lane, slot.has(BIG))
        } else {
            self.clear_behind(side, lane)
        };
        if fits {
            let rows = if unit { &mut self.units } else { &mut self.fields };
            rows[side][lane] = slot;
        }
        fits
    }

    pub(in crate::puzzle) fn count(row: &[Slot; LANES]) -> usize {
        row.iter().filter(|slot| slot.piece != NONE).count()
    }

    /// The Units and backrow cards of both sides.
    pub(in crate::puzzle) fn permanents(&self) -> usize {
        self.units.iter().chain(&self.fields).map(Board::count).sum()
    }

    pub(in crate::puzzle) fn over(&self) -> bool {
        self.won.is_some() || self.health.iter().any(|health| *health <= 0)
    }

    /// A key two boards share when the same moves lead to the same ends from both, and else by a chance of one in 2^64.
    /// The enemy hero's health is a part of it only where `counted`; mana no card left can use never is.
    pub(super) fn key(&self, kit: &Kit, counted: bool) -> u64 {
        let costs: i32 = self
            .hand()
            .chain(self.library())
            .map(|piece| kit.piece(piece).cost)
            .sum();
        let mana = self.mana.min(costs);
        let foe = if counted { self.health[ENEMY] } else { 0 };
        let mut key = Mix(0);
        for rows in [&self.units, &self.fields] {
            for (own, enemy) in rows[OWN].iter().zip(&rows[ENEMY]) {
                key.add(own.word(), enemy.word());
            }
        }
        for held in self.hand.chunks(size_of::<u128>()) {
            let word = held.iter().fold(0, |sum, piece| sum << 8 | u128::from(*piece));
            key.add(word as u64, (word >> 64) as u64);
        }
        key.add(
            self.locked
                .iter()
                .flatten()
                .fold(0, |sum, row| sum << LANES | u64::from(*row))
                | u64::from(self.drawn) << 24
                | u64::from(self.fatigue[OWN]) << 32
                | u64::from(self.fatigue[ENEMY]) << 40
                | (mana as u32 as u64) << 48,
            self.health[OWN] as u32 as u64 | (foe as u32 as u64) << 32,
        );
        key.0
    }
}

/// A 64-bit mixing step (wyhash's folded multiply), two words at a time.
struct Mix(u64);

impl Mix {
    fn add(&mut self, one: u64, two: u64) {
        let left = u128::from(self.0.rotate_left(29) ^ one ^ 0x9e37_79b9_7f4a_7c15);
        let product = left * u128::from(two ^ self.0 ^ 0xe703_7ed1_a0b4_28db);
        self.0 = product as u64 ^ (product >> 64) as u64;
    }
}
