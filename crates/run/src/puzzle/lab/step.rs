//! R9689000: the lab's rules: the solver's moves and what each does, for the kit's cards alone. It follows §4 and
//! §10.3 as the engine does: an effect's hits land together, a check collects the dead and runs their Deaths in
//! R68's order, and only then do the triggers those events woke run, one at a time.

use jackioh_engine::config::{BACKROW_ZONES, UNIT_ZONES};
use jackioh_engine::wire::CardType;

use super::kit::{Kit, Text};
use crate::config::PUZZLE_LAB_DEFENSE_ARMOR;

pub(in crate::puzzle) const LANES: usize = UNIT_ZONES as usize;
const _: () = assert!(BACKROW_ZONES as usize == LANES);

/// The solver's side of the lab's arrays, and the enemy's.
pub(in crate::puzzle) const OWN: usize = 0;
pub(in crate::puzzle) const ENEMY: usize = 1;

/// The most cards a lab's hand and library hold together.
pub(in crate::puzzle) const LAB_CARDS: usize = 10;

/// An empty zone's piece.
const NONE: u8 = u8::MAX;

/// A Unit's marks.
const RADIANT: u16 = 1;
pub(super) const SHIELD: u16 = 1 << 1;
pub(super) const DEFENSE: u16 = 1 << 2;
pub(super) const ATTACKED: u16 = 1 << 3;
pub(super) const SWITCHED: u16 = 1 << 4;
pub(super) const SICK: u16 = 1 << 5;
pub(super) const RUSH: u16 = 1 << 6;
const DOOMED: u16 = 1 << 7;
/// It has come back by Reborn, once.
pub(super) const RETURNED: u16 = 1 << 8;
/// A Field Spell's own mark beside `RADIANT` and `DOOMED`: its Activate is spent.
pub(super) const USED: u16 = 1 << 1;

/// What a zone holds, a Unit or a Field Spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::puzzle) struct Slot {
    piece: u8,
    marks: u16,
    damage: u8,
    attack: i8,
    health: i8,
    /// Which arrival of this resolution holds the zone, so a trigger finds its own card or none.
    stay: u8,
}

const EMPTY: Slot = Slot::OPEN;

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
        self.attack += attack as i8;
        self.health += health as i8;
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
        ]
        .iter()
        .filter(|(mark, _)| self.has(*mark))
        .map(|(_, letter)| *letter)
        .collect();
        format!("{marks}(-{} {:+}/{:+})", self.damage, self.attack, self.health)
    }

    fn has(&self, mark: u16) -> bool {
        self.marks & mark != 0
    }

    pub(super) fn mark(&mut self, mark: u16) {
        self.marks |= mark;
    }

    fn clear(&mut self, mark: u16) {
        self.marks &= !mark;
    }
}

/// The solver's turn as the lab holds it: every card in the open, the library in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::puzzle) struct Board {
    pub(in crate::puzzle) units: [[Slot; LANES]; 2],
    pub(in crate::puzzle) fields: [[Slot; LANES]; 2],
    /// The backrow zones Locked, a bit a lane.
    locked: [u8; 2],
    /// The hand in piece order, `NONE` past its end.
    hand: [u8; LAB_CARDS],
    library: [u8; LAB_CARDS],
    /// How far into the library the solver has drawn, and each side's draws from an empty one: the enemy's holds none.
    drawn: u8,
    fatigue: [u8; 2],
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
    /// The solver's own zone the card goes to.
    Zone(u8),
}

/// A move of the solver's; Submit is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::puzzle) enum Move {
    Attack { lane: u8, at: Aim },
    Switch { lane: u8 },
    Activate { lane: u8, at: Aim },
    Play { piece: u8, at: Aim },
}

/// An event the kit's triggers answer.
#[derive(Clone, Copy, Debug)]
enum Event {
    Hurt { side: usize, lane: usize, stay: u8 },
    Died { side: usize, token: bool },
}

/// A trigger waiting its turn: the card's place and which arrival it was.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    side: usize,
    lane: usize,
    stay: u8,
    field: bool,
}

/// The lists a resolution fills, kept between moves so none allocates.
#[derive(Debug, Default)]
pub(in crate::puzzle) struct Scratch {
    events: Vec<Event>,
    waiting: Vec<Waiting>,
    dead: Vec<(usize, usize, Slot)>,
    /// The Deaths with a text that ran since it was last cleared.
    pub(super) links: usize,
}

fn other(side: usize) -> usize {
    1 - side
}

impl Board {
    pub(in crate::puzzle) fn empty(mana: i32, health: [i32; 2]) -> Board {
        Board {
            units: [[EMPTY; LANES]; 2],
            fields: [[EMPTY; LANES]; 2],
            locked: [0; 2],
            hand: [NONE; LAB_CARDS],
            library: [NONE; LAB_CARDS],
            drawn: 0,
            fatigue: [0; 2],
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

    fn spend(&mut self, piece: u8) {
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

    pub(super) fn lock(&mut self, side: usize, lane: usize) {
        self.locked[side] |= 1 << lane;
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

    pub(in crate::puzzle) fn count(row: &[Slot; LANES]) -> usize {
        row.iter().filter(|slot| slot.piece != NONE).count()
    }

    /// The Units and backrow cards of both sides.
    pub(in crate::puzzle) fn permanents(&self) -> usize {
        self.units.iter().chain(&self.fields).map(Board::count).sum()
    }

    pub(in crate::puzzle) fn over(&self) -> bool {
        self.health.iter().any(|health| *health <= 0)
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
        for slot in self.units.iter().chain(&self.fields).flatten() {
            key.add(
                u64::from(slot.piece)
                    | u64::from(slot.marks) << 8
                    | u64::from(slot.damage) << 24
                    | u64::from(slot.attack as u8) << 32
                    | u64::from(slot.health as u8) << 40,
            );
        }
        for held in self.hand.chunks(LAB_CARDS / 2) {
            key.add(held.iter().fold(0, |sum, piece| sum << 8 | u64::from(*piece)));
        }
        key.add(
            u64::from(self.locked[OWN])
                | u64::from(self.locked[ENEMY]) << 8
                | u64::from(self.drawn) << 16
                | u64::from(self.fatigue[OWN]) << 24
                | u64::from(self.fatigue[ENEMY]) << 32
                | (mana as u32 as u64) << 40,
        );
        key.add(self.health[OWN] as u32 as u64 | (foe as u32 as u64) << 32);
        key.0
    }
}

/// A 64-bit mixing step (the finalizer of MurmurHash3), one word at a time.
struct Mix(u64);

impl Mix {
    fn add(&mut self, word: u64) {
        let mut mixed = (self.0 ^ word).wrapping_mul(0xff51_afd7_ed55_8ccd);
        mixed ^= mixed >> 33;
        mixed = mixed.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        self.0 = mixed ^ mixed >> 29;
    }
}

/// A board being played: the kit, the board and the resolution's lists.
pub(in crate::puzzle) struct Bench<'a> {
    pub(in crate::puzzle) kit: &'a Kit,
    pub(in crate::puzzle) board: &'a mut Board,
    pub(in crate::puzzle) scratch: &'a mut Scratch,
}

impl Bench<'_> {
    fn text(&self, slot: &Slot) -> Text {
        self.kit.piece(slot.piece).text
    }

    /// Weapons' Attack for `side`'s Units, and whether one stands.
    fn arms(&self, side: usize) -> Option<i32> {
        self.board.fields[side]
            .iter()
            .filter(|slot| slot.piece != NONE && self.text(slot) == Text::Arm)
            .map(|slot| self.kit.piece(slot.piece).face(slot.radiant()).amount)
            .reduce(|sum, more| sum + more)
    }

    fn attack_of(&self, side: usize, slot: &Slot) -> i32 {
        let face = self.kit.piece(slot.piece).face(slot.radiant());
        (face.attack + i32::from(slot.attack) + self.arms(side).unwrap_or(0)).max(0)
    }

    fn health_of(&self, slot: &Slot) -> i32 {
        let face = self.kit.piece(slot.piece).face(slot.radiant());
        face.health + i32::from(slot.health) - i32::from(slot.damage)
    }

    fn fallen(&self, slot: &Slot) -> bool {
        slot.has(DOOMED) || self.health_of(slot) <= 0
    }

    fn guards(&self, slot: &Slot) -> bool {
        slot.has(DEFENSE) || self.kit.piece(slot.piece).face(slot.radiant()).taunt
    }

    /// Every move the solver may make, each once: two copies of a card are one, and so are two backrow zones with
    /// the same cards either side.
    pub(in crate::puzzle) fn moves(&self, out: &mut Vec<Move>) {
        if self.board.over() {
            return;
        }
        let armed = self.arms(OWN).is_some();
        let bound = self.board.units[ENEMY]
            .iter()
            .any(|slot| slot.piece != NONE && self.guards(slot));
        for (at, slot) in self.board.units[OWN].iter().enumerate() {
            if slot.piece == NONE || slot.has(ATTACKED) || slot.has(SWITCHED) {
                continue;
            }
            let lane = at as u8;
            let face = self.kit.piece(slot.piece).face(slot.radiant());
            let rush = armed || slot.has(RUSH) || face.rush;
            let ready = !slot.has(DEFENSE) && !face.idle && (!slot.has(SICK) || rush);
            if ready && self.attack_of(OWN, slot) > 0 {
                for (foe, target) in self.board.units[ENEMY].iter().enumerate() {
                    if target.piece != NONE && (!bound || self.guards(target)) {
                        out.push(Move::Attack {
                            lane,
                            at: Aim::Unit(ENEMY as u8, foe as u8),
                        });
                    }
                }
                if !bound && !slot.has(SICK) {
                    out.push(Move::Attack {
                        lane,
                        at: Aim::Hero(ENEMY as u8),
                    });
                }
            }
            out.push(Move::Switch { lane });
        }
        for (at, slot) in self.board.fields[OWN].iter().enumerate() {
            if slot.piece != NONE && !slot.has(USED) && self.text(slot) == Text::Blade {
                let sides = if slot.radiant() { OWN..=ENEMY } else { OWN..=OWN };
                for at_side in sides {
                    self.each_unit(at_side, |aim| {
                        out.push(Move::Activate {
                            lane: at as u8,
                            at: aim,
                        })
                    });
                }
            }
        }
        let mut last = NONE;
        for piece in self.board.hand() {
            if piece != last && self.kit.piece(piece).cost <= self.board.mana {
                self.plays(piece, out);
            }
            last = piece;
        }
    }

    fn each_unit(&self, side: usize, mut each: impl FnMut(Aim)) {
        for (lane, slot) in self.board.units[side].iter().enumerate() {
            if slot.piece != NONE {
                each(Aim::Unit(side as u8, lane as u8));
            }
        }
    }

    fn plays(&self, piece: u8, out: &mut Vec<Move>) {
        let card = self.kit.piece(piece);
        let mut add = |at| out.push(Move::Play { piece, at });
        match card.kind {
            CardType::Unit => {
                for (lane, slot) in self.board.units[OWN].iter().enumerate() {
                    if slot.piece == NONE {
                        add(Aim::Zone(lane as u8));
                    }
                }
            }
            CardType::FieldSpell => {
                let mut fresh = true;
                for (lane, slot) in self.board.fields[OWN].iter().enumerate() {
                    if slot.piece != NONE {
                        fresh = true;
                    } else if self.board.locked[OWN] & 1 << lane == 0 && fresh {
                        add(Aim::Zone(lane as u8));
                        fresh = false;
                    }
                }
            }
            _ => match card.text {
                Text::Strike => {
                    add(Aim::Hero(OWN as u8));
                    add(Aim::Hero(ENEMY as u8));
                    self.each_unit(OWN, &mut add);
                    self.each_unit(ENEMY, &mut add);
                }
                Text::Grow | Text::Kill => {
                    self.each_unit(OWN, &mut add);
                    self.each_unit(ENEMY, &mut add);
                }
                Text::Fuse => {
                    for (side, row) in self.board.units.iter().enumerate() {
                        for (lane, slot) in row.iter().enumerate() {
                            if slot.piece != NONE && self.kit.piece(slot.piece).dies_loud() {
                                add(Aim::Unit(side as u8, lane as u8));
                            }
                        }
                    }
                }
                Text::Jam => {
                    for (side, row) in self.board.fields.iter().enumerate() {
                        for (lane, slot) in row.iter().enumerate() {
                            if slot.piece != NONE {
                                add(Aim::Field(side as u8, lane as u8));
                            }
                        }
                    }
                }
                _ => add(Aim::Nothing),
            },
        }
    }

    /// Makes `played`, a move `moves` listed, and settles the board.
    pub(in crate::puzzle) fn make(&mut self, played: Move) {
        self.scratch.events.clear();
        self.scratch.waiting.clear();
        match played {
            Move::Attack { lane, at } => self.fight(usize::from(lane), at),
            Move::Switch { lane } => {
                let slot = &mut self.board.units[OWN][usize::from(lane)];
                slot.marks ^= DEFENSE;
                slot.mark(SWITCHED);
            }
            Move::Activate { lane, at } => {
                self.board.fields[OWN][usize::from(lane)].mark(USED);
                self.doom(at);
            }
            Move::Play { piece, at } => self.play(piece, at),
        }
        self.settle();
        for slot in self
            .board
            .units
            .iter_mut()
            .chain(&mut self.board.fields)
            .flatten()
        {
            slot.stay = 0;
        }
    }

    fn play(&mut self, piece: u8, at: Aim) {
        let card = *self.kit.piece(piece);
        self.board.spend(piece);
        self.board.mana -= card.cost;
        let face = *card.face(false);
        match (card.kind, at) {
            (CardType::Unit, Aim::Zone(lane)) => {
                self.board.units[OWN][usize::from(lane)] = self.arrival(OWN, piece, false, 0);
            }
            (CardType::FieldSpell, Aim::Zone(lane)) => {
                self.board.fields[OWN][usize::from(lane)] = Slot::standing(piece, false);
            }
            _ => match card.text {
                Text::Strike => match at {
                    Aim::Hero(side) => self.hit_hero(usize::from(side), face.amount),
                    Aim::Unit(side, lane) => {
                        self.hit(usize::from(side), usize::from(lane), face.amount, face.pierce);
                    }
                    _ => {}
                },
                Text::Whirl => {
                    self.hit_row(OWN, face.amount, face.pierce, None);
                    self.hit_row(ENEMY, face.amount, face.pierce, None);
                }
                Text::Study => self.draw(OWN, face.amount),
                Text::Key => self.board.mana += face.amount,
                Text::Kill => self.doom(at),
                Text::Jam => {
                    if let Aim::Field(side, lane) = at {
                        self.board.lock(usize::from(side), usize::from(lane));
                    }
                    self.doom(at);
                }
                Text::Grow => {
                    if let Aim::Unit(side, lane) = at {
                        self.board.units[usize::from(side)][usize::from(lane)].grow(face.amount, face.amount);
                    }
                }
                Text::Fuse => {
                    if let Aim::Unit(side, lane) = at {
                        for _ in 0..face.amount {
                            self.death(usize::from(side), usize::from(lane), None);
                        }
                    }
                }
                _ => {}
            },
        }
    }

    /// A Unit that has just come to the field.
    fn arrival(&self, side: usize, piece: u8, radiant: bool, stay: u8) -> Slot {
        let mut slot = Slot::standing(piece, radiant);
        // The enemy's Units never act in the solver's turn, so only the solver's hold a mark of it.
        if side == OWN {
            slot.mark(SICK);
        }
        if self.kit.piece(piece).face(radiant).shield {
            slot.mark(SHIELD);
        }
        slot.stay = stay;
        slot
    }

    fn doom(&mut self, at: Aim) {
        match at {
            Aim::Unit(side, lane) => self.board.units[usize::from(side)][usize::from(lane)].mark(DOOMED),
            Aim::Field(side, lane) => self.board.fields[usize::from(side)][usize::from(lane)].mark(DOOMED),
            _ => {}
        }
    }

    fn draw(&mut self, side: usize, count: i32) {
        for _ in 0..count {
            let top = if side == OWN {
                self.board.library().next()
            } else {
                None
            };
            match top {
                Some(piece) => {
                    self.board.drawn += 1;
                    self.board.hold(piece);
                }
                None => {
                    self.board.fatigue[side] += 1;
                    self.hit_hero(side, i32::from(self.board.fatigue[side]));
                }
            }
        }
    }

    fn hit_hero(&mut self, side: usize, amount: i32) {
        self.board.health[side] -= amount.max(0);
    }

    /// One hit on a Unit (§4.4): Divine Shield, Armor, then the damage.
    fn hit(&mut self, side: usize, lane: usize, amount: i32, pierce: bool) {
        let slot = self.board.units[side][lane];
        if amount <= 0 || slot.piece == NONE {
            return;
        }
        if slot.has(SHIELD) {
            self.board.units[side][lane].clear(SHIELD);
            return;
        }
        let card = self.kit.piece(slot.piece);
        let face = card.face(slot.radiant());
        let stance = if slot.has(DEFENSE) {
            PUZZLE_LAB_DEFENSE_ARMOR
        } else {
            0
        };
        let left = if pierce {
            amount
        } else {
            amount - face.armor - stance
        };
        if left <= 0 {
            return;
        }
        let struck = &mut self.board.units[side][lane];
        struck.damage = struck.damage.saturating_add(left as u8);
        if face.fragile {
            struck.mark(DOOMED);
        }
        if card.text == Text::Pulse {
            self.scratch.events.push(Event::Hurt {
                side,
                lane,
                stay: slot.stay,
            });
        }
    }

    fn hit_row(&mut self, side: usize, amount: i32, pierce: bool, but: Option<(usize, usize)>) {
        for lane in 0..LANES {
            if but != Some((side, lane)) {
                self.hit(side, lane, amount, pierce);
            }
        }
    }

    /// Runs a Death at its place: `gone`'s, off the Unit as it died, or the standing Unit's.
    fn death(&mut self, side: usize, lane: usize, gone: Option<Slot>) {
        let slot = gone.unwrap_or(self.board.units[side][lane]);
        if slot.piece == NONE {
            return;
        }
        let radiant = slot.radiant();
        let card = self.kit.piece(slot.piece);
        let amount = card.face(radiant).amount;
        let enemy = other(side);
        self.scratch.links += usize::from(card.dies_loud());
        match card.text {
            Text::HitEnemyHero => self.hit_hero(enemy, amount),
            Text::HitHero => self.hit_hero(if radiant { enemy } else { side }, amount),
            Text::FallRight => {
                for next in (lane + 1..LANES).take(amount as usize) {
                    self.board.units[side][next].mark(DOOMED);
                }
            }
            Text::Blast => self.hit_row(if radiant { enemy } else { side }, amount, false, None),
            Text::Vent => {
                self.hit_hero(enemy, amount);
                if !radiant {
                    self.hit_hero(side, amount);
                    self.hit_row(OWN, amount, false, None);
                    self.hit_row(ENEMY, amount, false, None);
                } else {
                    self.hit_row(enemy, amount, false, None);
                }
            }
            Text::HitEnemies => self.hit_row(enemy, amount, false, None),
            Text::Shield => {
                for unit in self.board.units[side]
                    .iter_mut()
                    .filter(|unit| unit.piece != NONE)
                {
                    unit.mark(SHIELD);
                }
            }
            Text::Radiate => {
                for (at, unit) in self.board.units[side].iter_mut().enumerate() {
                    if unit.piece != NONE && (gone.is_some() || at != lane) {
                        unit.mark(RADIANT);
                    }
                }
            }
            Text::Draw => self.draw(side, amount),
            Text::BreakBackrows => {
                for (at, row) in self.board.fields.iter_mut().enumerate() {
                    if !radiant || at == enemy {
                        row.iter_mut()
                            .filter(|card| card.piece != NONE)
                            .for_each(|card| card.mark(DOOMED));
                    }
                }
            }
            Text::SparkRight => {
                if lane + 1 < LANES {
                    for _ in 0..amount {
                        self.death(side, lane + 1, None);
                    }
                }
            }
            Text::DropAcross => {
                let reach = usize::from(radiant);
                for across in lane.saturating_sub(reach)..=(lane + reach).min(LANES - 1) {
                    self.board.units[enemy][across].mark(DOOMED);
                }
            }
            Text::Rally => {
                for unit in self.board.units[side]
                    .iter_mut()
                    .filter(|unit| unit.piece != NONE)
                {
                    unit.clear(ATTACKED | SWITCHED);
                    if radiant && side == OWN {
                        unit.mark(RUSH);
                    }
                }
            }
            _ => {}
        }
    }

    /// §4.3: the solver's Unit in `lane` attacks.
    fn fight(&mut self, lane: usize, at: Aim) {
        self.board.units[OWN][lane].mark(ATTACKED);
        let striker = self.board.units[OWN][lane];
        let power = self.attack_of(OWN, &striker);
        let face = *self.kit.piece(striker.piece).face(striker.radiant());
        let Aim::Unit(_, foe) = at else {
            self.hit_hero(ENEMY, power);
            self.check();
            self.level_up(lane, striker.stay, false);
            return;
        };
        let foe = usize::from(foe);
        let struck = self.board.units[ENEMY][foe];
        let back = self.attack_of(ENEMY, &struck);
        let first = face.first_strike || self.arms(OWN).is_some();
        let answers_first =
            self.kit.piece(struck.piece).face(struck.radiant()).first_strike || self.arms(ENEMY).is_some();
        let stood: Vec<usize> = (0..LANES)
            .filter(|lane| {
                let unit = &self.board.units[ENEMY][*lane];
                unit.piece != NONE && !self.fallen(unit)
            })
            .collect();
        let strike = |bench: &mut Self| {
            bench.hit(ENEMY, foe, power, face.pierce);
            if face.cleave {
                for beside in [foe.wrapping_sub(1), foe + 1] {
                    if beside < LANES {
                        bench.hit(ENEMY, beside, power, face.pierce);
                    }
                }
            }
        };
        if answers_first && !first {
            self.hit(OWN, lane, back, false);
            if !self.fallen(&self.board.units[OWN][lane]) {
                strike(self);
            }
        } else {
            strike(self);
            if !first || answers_first || !self.fallen(&self.board.units[ENEMY][foe]) {
                self.hit(OWN, lane, back, false);
            }
        }
        let killed = stood
            .iter()
            .any(|lane| self.fallen(&self.board.units[ENEMY][*lane]));
        self.check();
        self.level_up(lane, striker.stay, killed);
    }

    /// Level Up!: the attacker, still standing, turns Radiant if its attack killed, or on the Radiant face at all.
    fn level_up(&mut self, lane: usize, stay: u8, killed: bool) {
        if self.board.over() {
            return;
        }
        let leveled = self.board.fields[OWN]
            .iter()
            .any(|slot| slot.piece != NONE && self.text(slot) == Text::LevelUp && (killed || slot.radiant()));
        let unit = &mut self.board.units[OWN][lane];
        if leveled && unit.piece != NONE && unit.stay == stay {
            unit.mark(RADIANT);
        }
        self.check();
    }

    /// §4.5: collects the dead and runs their Deaths until nothing changes. Whether anything died.
    fn check(&mut self) -> bool {
        let mut died = false;
        loop {
            if self.board.over() {
                return died;
            }
            let mut dead = std::mem::take(&mut self.scratch.dead);
            dead.clear();
            for side in [OWN, ENEMY] {
                for lane in 0..LANES {
                    let slot = self.board.units[side][lane];
                    if slot.piece != NONE && self.fallen(&slot) {
                        dead.push((side, lane, slot));
                    }
                }
                for lane in 0..LANES {
                    if self.board.fields[side][lane].piece != NONE
                        && self.board.fields[side][lane].has(DOOMED)
                    {
                        self.board.fields[side][lane] = EMPTY;
                        died = true;
                    }
                }
            }
            for (side, lane, slot) in &dead {
                self.board.units[*side][*lane] = EMPTY;
                let token = self.kit.piece(slot.piece).token;
                self.scratch.events.push(Event::Died { side: *side, token });
            }
            died |= !dead.is_empty();
            let settled = dead.is_empty();
            for (side, lane, slot) in &dead {
                self.death(*side, *lane, Some(*slot));
            }
            for (side, lane, slot) in &dead {
                let face = self.kit.piece(slot.piece).face(slot.radiant());
                if face.reborn && !slot.has(RETURNED) {
                    let mut back = self.arrival(*side, slot.piece, slot.radiant(), slot.stay + 1);
                    back.mark(RETURNED);
                    back.wound(face.health - 1);
                    self.board.units[*side][*lane] = back;
                }
            }
            self.scratch.dead = dead;
            if settled {
                // A mark on an empty zone is no card's.
                for slot in self
                    .board
                    .units
                    .iter_mut()
                    .chain(&mut self.board.fields)
                    .flatten()
                {
                    if slot.piece == NONE {
                        *slot = EMPTY;
                    }
                }
                return died;
            }
        }
    }

    /// §10.3: events wake triggers, the board is checked, one trigger runs, until all is still.
    fn settle(&mut self) {
        let mut arrivals = 0;
        loop {
            self.wake();
            let died = self.check();
            if self.board.over() || (!died && self.scratch.waiting.is_empty()) {
                return;
            }
            if died {
                continue;
            }
            let next = self.scratch.waiting.remove(0);
            self.answer(next, &mut arrivals);
        }
    }

    fn wake(&mut self) {
        let events = std::mem::take(&mut self.scratch.events);
        for event in &events {
            match *event {
                Event::Hurt { side, lane, stay } => {
                    let slot = self.board.units[side][lane];
                    if slot.piece != NONE && slot.stay == stay {
                        self.scratch.waiting.push(Waiting {
                            side,
                            lane,
                            stay,
                            field: false,
                        });
                    }
                }
                Event::Died { side: whose, token } => {
                    for side in [OWN, ENEMY] {
                        for lane in 0..LANES {
                            let slot = self.board.fields[side][lane];
                            let answers = slot.piece != NONE
                                && match self.text(&slot) {
                                    Text::Quake => true,
                                    Text::Toll => whose == side,
                                    Text::Recycle => !token,
                                    _ => false,
                                };
                            if answers {
                                self.scratch.waiting.push(Waiting {
                                    side,
                                    lane,
                                    stay: slot.stay,
                                    field: true,
                                });
                            }
                        }
                    }
                }
            }
        }
        self.scratch.events = events;
        self.scratch.events.clear();
    }

    fn answer(&mut self, waiting: Waiting, arrivals: &mut u8) {
        let Waiting {
            side,
            lane,
            stay,
            field,
        } = waiting;
        let slot = if field {
            self.board.fields[side][lane]
        } else {
            self.board.units[side][lane]
        };
        if slot.piece == NONE || slot.stay != stay {
            return;
        }
        let card = self.kit.piece(slot.piece);
        let amount = card.face(slot.radiant()).amount;
        match card.text {
            Text::Pulse => {
                self.hit_row(OWN, amount, false, Some((side, lane)));
                self.hit_row(ENEMY, amount, false, Some((side, lane)));
            }
            Text::Quake => {
                self.hit_row(OWN, amount, false, None);
                self.hit_row(ENEMY, amount, false, None);
            }
            Text::Toll => {
                if side == OWN {
                    self.board.mana += amount;
                }
            }
            Text::Recycle => {
                if let Some(open) = self.board.units[side].iter().position(|unit| unit.piece == NONE) {
                    *arrivals += 1;
                    self.board.units[side][open] =
                        self.arrival(side, self.kit.token(), slot.radiant(), *arrivals);
                }
            }
            _ => {}
        }
    }
}
