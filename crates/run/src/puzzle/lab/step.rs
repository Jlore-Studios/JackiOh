//! R9689000: the lab's rules: what each of the solver's moves does, for the kit's cards alone. It follows §4 and
//! §10.3 as the engine does: an effect's hits land together, a check collects the dead and runs their Deaths in
//! R68's order, and only then do the triggers those events woke run, one at a time.

use jackioh_engine::wire::CardType;

use super::board::{
    ATTACKED, Aim, BACKROW, BIG, Board, DEFENSE, DOOMED, EMPTY, ENEMY, FLYING, LANES, Move, NONE, OWN,
    RADIANT, RETURNED, RUSH, SHIELD, SICK, SWITCHED, Slot, TAILS, UNITS, USED, other,
};
use super::kit::{Kit, Text};
use crate::config::PUZZLE_LAB_DEFENSE_ARMOR;

/// An event the kit's triggers answer.
#[derive(Clone, Copy, Debug)]
enum Event {
    Hurt {
        stay: u8,
    },
    /// A Unit's death, with the lanes it filled.
    Died {
        side: usize,
        first: usize,
        last: usize,
        token: bool,
    },
}

/// A trigger waiting its turn: the card's number in this resolution and the event it answers.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    stay: u8,
    event: Event,
}

/// The lists a resolution fills, kept between moves so none allocates.
#[derive(Debug, Default)]
pub(in crate::puzzle) struct Scratch {
    events: Vec<Event>,
    waiting: Vec<Waiting>,
    dead: Vec<(usize, usize, Slot)>,
    /// The Deaths with a text that ran since it was last cleared.
    pub(super) links: usize,
    /// How a coin nothing decides lands, and whether the last move flipped one.
    pub(super) heads: bool,
    pub(super) gambled: bool,
    /// Whether the last move went where the lab does not follow: a card Bounced to a hand.
    pub(super) astray: bool,
    /// The number the next card to arrive takes.
    arrivals: u8,
}

/// A board being played: the kit, the board and the resolution's lists.
pub(in crate::puzzle) struct Bench<'a> {
    pub(in crate::puzzle) kit: &'a Kit,
    pub(in crate::puzzle) board: &'a mut Board,
    pub(in crate::puzzle) scratch: &'a mut Scratch,
}

impl Bench<'_> {
    /// Weapons' Attack for `side`'s Units, and whether one stands.
    pub(super) fn arms(&self, side: usize) -> Option<i32> {
        self.gift(side, Text::Arm)
    }

    /// Level Up!'s Attack and Health for `side`'s Units, 0 under the versions before it gave any.
    fn levels(&self, side: usize) -> i32 {
        self.gift(side, Text::LevelUp).unwrap_or(0)
    }

    /// The numbers of `side`'s cards of `text` in all, and whether one stands.
    fn gift(&self, side: usize, text: Text) -> Option<i32> {
        self.board.fields[side]
            .iter()
            .filter(|slot| slot.piece != NONE && self.text(slot) == text)
            .map(|slot| self.kit.piece(slot.piece).face(slot.radiant()).amount)
            .reduce(|sum, more| sum + more)
    }

    pub(super) fn attack_of(&self, side: usize, slot: &Slot) -> i32 {
        let face = self.kit.piece(slot.piece).face(slot.radiant());
        (face.attack + i32::from(slot.attack) + self.arms(side).unwrap_or(0) + self.levels(side)).max(0)
    }

    fn health_of(&self, side: usize, slot: &Slot) -> i32 {
        self.face(slot).health + i32::from(slot.health) + self.levels(side) - i32::from(slot.damage)
    }

    fn fallen(&self, side: usize, slot: &Slot) -> bool {
        slot.has(DOOMED) || self.health_of(side, slot) <= 0
    }

    /// Makes `played`, a move `moves` listed, and settles the board.
    pub(in crate::puzzle) fn make(&mut self, played: Move) {
        self.scratch.events.clear();
        self.scratch.waiting.clear();
        self.scratch.gambled = false;
        self.scratch.astray = false;
        self.scratch.arrivals = 0;
        for rows in [&mut self.board.units, &mut self.board.fields] {
            for slot in rows.iter_mut().flatten() {
                self.scratch.arrivals += 1;
                slot.stay = self.scratch.arrivals;
            }
        }
        match played {
            Move::Attack { lane, at } => {
                self.fight(usize::from(lane), at);
                self.settle(true);
                return;
            }
            Move::Switch { lane } => {
                let slot = &mut self.board.units[OWN][usize::from(lane)];
                slot.marks ^= DEFENSE;
                slot.mark(SWITCHED);
                return;
            }
            Move::Activate { lane, at } => {
                self.board.fields[OWN][usize::from(lane)].mark(USED);
                if at == Aim::Nothing {
                    self.step_row(OWN);
                } else {
                    self.doom(at);
                }
            }
            Move::Tribute { lane } => self.doom_unit(OWN, usize::from(lane)),
            Move::Play { piece, at } => self.play(piece, at),
        }
        self.settle(false);
    }

    fn next_stay(&mut self) -> u8 {
        self.scratch.arrivals += 1;
        self.scratch.arrivals
    }

    /// Where the Unit numbered `stay` stands now.
    fn find(&self, stay: u8) -> Option<(usize, usize)> {
        Bench::place(&self.board.units, stay)
    }

    fn find_field(&self, stay: u8) -> Option<(usize, usize)> {
        Bench::place(&self.board.fields, stay)
    }

    fn place(rows: &[[Slot; LANES]; 2], stay: u8) -> Option<(usize, usize)> {
        (OWN..=ENEMY).find_map(|side| {
            let lane = rows[side]
                .iter()
                .position(|slot| slot.piece != NONE && slot.stay == stay)?;
            Some((side, lane))
        })
    }

    fn play(&mut self, piece: u8, at: Aim) {
        let card = *self.kit.piece(piece);
        self.board.spend(piece);
        self.board.mana -= card.cost;
        let face = *card.face(false);
        match (card.kind, at) {
            (CardType::Unit, Aim::Zone(lane)) => {
                let lane = usize::from(lane);
                self.board.units[OWN][lane] = self.arrival(OWN, piece, false);
                self.cry(card.text, lane);
            }
            (CardType::FieldSpell, Aim::Zone(lane)) => {
                self.board.fields[OWN][usize::from(lane)] = Slot {
                    stay: self.next_stay(),
                    ..Slot::standing(piece, false)
                };
            }
            (_, Aim::Hero(side)) => self.hit_hero(usize::from(side), face.amount),
            (_, Aim::Unit(side, lane)) => {
                let (side, lane) = (usize::from(side), usize::from(lane));
                match card.text {
                    Text::Strike => self.hit(side, lane, face.amount, face.pierce),
                    Text::Kill => self.doom(at),
                    Text::Grow => self.board.units[side][lane].grow(face.amount, face.amount),
                    Text::Fuse => (0..face.amount).for_each(|_| self.death(side, lane, None)),
                    Text::Bet => self.bet(side, lane),
                    Text::Lift => {
                        self.board.units[side][lane].mark(FLYING);
                        self.draw(OWN, face.amount);
                    }
                    Text::Swell => self.swell(side, lane),
                    _ => {}
                }
            }
            (_, Aim::Field(side, lane)) => {
                self.board.lock(usize::from(side), BACKROW, usize::from(lane));
                self.doom(at);
            }
            _ => match card.text {
                Text::Whirl => {
                    self.hit_row(OWN, face.amount, face.pierce, None);
                    self.hit_row(ENEMY, face.amount, face.pierce, None);
                }
                Text::Study => self.draw(OWN, face.amount),
                Text::Key => self.board.mana += face.amount,
                Text::Foreclose => self.foreclose(),
                Text::Flip => self.flip_boards(),
                Text::Encore => {
                    for side in [OWN, ENEMY] {
                        for lane in 0..LANES {
                            for _ in 0..face.amount {
                                self.death(side, lane, None);
                            }
                        }
                    }
                }
                Text::Farewell => {
                    self.board.units = [[EMPTY; LANES]; 2];
                    self.board.fields = [[EMPTY; LANES]; 2];
                }
                _ => {}
            },
        }
    }

    /// A Unit's Cry, played into `lane`.
    fn cry(&mut self, text: Text, lane: usize) {
        match text {
            Text::Devour => {
                self.doom_unit(ENEMY, lane);
                for side in [OWN, ENEMY] {
                    self.board.fields[side][lane].mark(DOOMED);
                    self.board.lock(side, UNITS, lane);
                    self.board.lock(side, BACKROW, lane);
                }
            }
            Text::Rotate => self.step_row(ENEMY),
            Text::Coda => self.board.fields[OWN] = [EMPTY; LANES],
            _ => {}
        }
    }

    /// R9983001, R9983003: heads doubles the Unit's shown Attack and Health, tails destroys it.
    fn bet(&mut self, side: usize, lane: usize) {
        if self.flip_coin() {
            let slot = self.board.units[side][lane];
            let (attack, health) = (self.attack_of(side, &slot), self.health_of(side, &slot));
            self.board.units[side][lane].grow(attack, health.max(0));
        } else {
            self.doom_unit(side, lane);
        }
    }

    /// Whether the solver's coin lands heads: the first Weighted Coin that decides it says so, or the walk does.
    fn flip_coin(&mut self) -> bool {
        for side in [OWN, ENEMY] {
            for lane in 0..LANES {
                let slot = self.board.fields[side][lane];
                if slot.piece == NONE || self.text(&slot) != Text::Weigh {
                    continue;
                }
                if !slot.radiant() {
                    self.board.fields[side][lane].marks ^= TAILS;
                    return !slot.has(TAILS);
                }
                if side == OWN {
                    return true;
                }
            }
        }
        self.scratch.gambled = true;
        self.scratch.heads
    }

    /// R9983009: destroys what fills a Locked zone, then opens every zone.
    fn foreclose(&mut self) {
        for side in [OWN, ENEMY] {
            for lane in 0..LANES {
                if self.board.is_locked(side, UNITS, lane) {
                    self.doom_unit(side, lane);
                }
                if self.board.is_locked(side, BACKROW, lane) {
                    self.board.fields[side][lane].mark(DOOMED);
                    self.doom_giga(side, lane);
                }
            }
        }
        self.board.unlock();
    }

    /// R9983011: every permanent crosses to the same zone opposite, and comes in as if just summoned.
    fn flip_boards(&mut self) {
        self.board.units.swap(OWN, ENEMY);
        self.board.fields.swap(OWN, ENEMY);
        for (side, row) in self.board.units.iter_mut().enumerate() {
            for unit in row.iter_mut().filter(|unit| unit.piece != NONE) {
                unit.clear(ATTACKED | SWITCHED | SICK);
                if side == OWN {
                    unit.mark(SICK);
                }
            }
        }
    }

    /// R9983008: destroys what the Unit would grow over, then grows it over whatever stands there still.
    fn swell(&mut self, side: usize, lane: usize) {
        let stay = self.board.units[side][lane].stay;
        let grown = |lane: usize| lane.min(LANES - 2);
        for at in grown(lane)..=grown(lane) + 1 {
            if let Some(unit) = self.board.unit_at(side, at)
                && unit != lane
            {
                self.board.units[side][unit].mark(DOOMED);
            }
            self.board.fields[side][at].mark(DOOMED);
        }
        self.check();
        if self.board.over() {
            return;
        }
        let Some((side, lane)) = self.find(stay) else {
            return;
        };
        let mut unit = self.board.units[side][lane];
        self.board.units[side][lane] = EMPTY;
        let anchor = grown(lane);
        for at in anchor..=anchor + 1 {
            if let Some(covered) = self.board.unit_at(side, at) {
                let token = self.kit.piece(self.board.units[side][covered].piece).token;
                self.scratch.astray |= !token;
                self.board.units[side][covered] = EMPTY;
            }
            self.scratch.astray |= self.board.fields[side][at].piece != NONE;
        }
        unit.mark(BIG);
        self.board.units[side][anchor] = unit;
    }

    /// R8364002: `side`'s Units each move one lane to the right, the last to the first; a row with a GIGA stays.
    fn step_row(&mut self, side: usize) {
        if !self.board.units[side].iter().any(|slot| slot.has(BIG)) {
            self.board.units[side].rotate_right(1);
        }
    }

    /// A Unit that has just come to the field.
    fn arrival(&mut self, side: usize, piece: u8, radiant: bool) -> Slot {
        let mut slot = self.kit.standing(piece, radiant);
        // The enemy's Units never act in the solver's turn, so only the solver's hold a mark of it.
        if side == OWN {
            slot.mark(SICK);
        }
        slot.stay = self.next_stay();
        slot
    }

    /// Turns the Unit Radiant, and puts up a Divine Shield that face alone has.
    fn radiate(&mut self, side: usize, lane: usize) {
        let slot = self.board.units[side][lane];
        if slot.piece == NONE || slot.radiant() {
            return;
        }
        let card = self.kit.piece(slot.piece);
        let unit = &mut self.board.units[side][lane];
        unit.mark(RADIANT);
        if card.face(true).shield && !card.face(false).shield {
            unit.mark(SHIELD);
        }
    }

    fn doom(&mut self, at: Aim) {
        match at {
            Aim::Unit(side, lane) => self.board.units[usize::from(side)][usize::from(lane)].mark(DOOMED),
            Aim::Field(side, lane) => self.board.fields[usize::from(side)][usize::from(lane)].mark(DOOMED),
            _ => {}
        }
    }

    /// Destroys the Unit that fills `lane`.
    fn doom_unit(&mut self, side: usize, lane: usize) {
        if let Some(at) = self.board.unit_at(side, lane) {
            self.board.units[side][at].mark(DOOMED);
        }
    }

    /// Destroys the GIGA that fills the backrow zone.
    fn doom_giga(&mut self, side: usize, lane: usize) {
        if let Some(at) = self.board.unit_at(side, lane)
            && self.board.units[side][at].has(BIG)
        {
            self.board.units[side][at].mark(DOOMED);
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
        struck.damage = struck.damage.saturating_add(left.min(i32::from(u8::MAX)) as u8);
        if face.fragile {
            struck.mark(DOOMED);
        }
        if card.text == Text::Pulse {
            self.scratch.events.push(Event::Hurt { stay: slot.stay });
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
        let last = slot.last(lane);
        let card = self.kit.piece(slot.piece);
        let amount = card.face(radiant).amount;
        let enemy = other(side);
        self.scratch.links += usize::from(card.dies_loud());
        match card.text {
            Text::HitEnemyHero => self.hit_hero(enemy, amount),
            Text::HitHero => self.hit_hero(if radiant { enemy } else { side }, amount),
            Text::FallRight => {
                for next in (last + 1..LANES).take(amount as usize) {
                    self.doom_unit(side, next);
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
                for at in (0..LANES).filter(|at| gone.is_some() || *at != lane) {
                    self.radiate(side, at);
                }
            }
            Text::Draw => self.draw(side, amount),
            Text::BreakBackrows => {
                for (at, row) in self.board.fields.iter_mut().enumerate() {
                    if !radiant || at == enemy {
                        row.iter_mut().for_each(|card| card.mark(DOOMED));
                    }
                }
            }
            Text::SparkRight => {
                if let Some(next) = self.board.unit_at(side, last + 1) {
                    for _ in 0..amount {
                        self.death(side, next, None);
                    }
                }
            }
            Text::DropAcross => {
                let reach = usize::from(radiant);
                for across in lane.saturating_sub(reach)..=(last + reach).min(LANES - 1) {
                    self.doom_unit(enemy, across);
                }
            }
            Text::Wreck => {
                for across in lane..=last {
                    self.doom_unit(enemy, across);
                    self.board.fields[enemy][across].mark(DOOMED);
                }
            }
            Text::Rally => {
                for unit in self.board.units[side]
                    .iter_mut()
                    .filter(|unit| unit.piece != NONE)
                {
                    unit.clear(ATTACKED | SWITCHED);
                    if radiant {
                        unit.mark(RUSH);
                    }
                }
            }
            Text::Coda => {
                let bare = [&self.board.units[side], &self.board.fields[side]]
                    .into_iter()
                    .all(|row| Board::count(row) == 0);
                let spent = side == ENEMY
                    || self.board.hand().next().is_none() && self.board.library().next().is_none();
                if bare && spent {
                    self.board.won = Some(side as u8);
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
        let face = *self.face(&striker);
        let Aim::Unit(_, foe) = at else {
            self.hit_hero(ENEMY, power);
            self.check();
            self.fought(striker.stay, false);
            return;
        };
        let foe = usize::from(foe);
        let struck = self.board.units[ENEMY][foe];
        let struck_face = *self.face(&struck);
        let back = self.attack_of(ENEMY, &struck);
        let first = face.first_strike || self.arms(OWN).is_some();
        let answers_first = struck_face.first_strike || self.arms(ENEMY).is_some();
        // R3546001: beside a GIGA on both ends of it, and a GIGA beside the target once.
        let beside = [foe.checked_sub(1), Some(struck.last(foe) + 1)]
            .map(|lane| lane.and_then(|lane| self.board.unit_at(ENEMY, lane)));
        let strike = |bench: &mut Self| {
            bench.hit(ENEMY, foe, power, face.pierce);
            if face.cleave {
                for lane in beside.into_iter().flatten() {
                    bench.hit(ENEMY, lane, power, face.pierce);
                }
            }
        };
        if face.ranged && !struck_face.ranged {
            strike(self);
        } else if answers_first && !first {
            self.hit(OWN, lane, back, struck_face.pierce);
            if !self.fallen(OWN, &self.board.units[OWN][lane]) {
                strike(self);
            }
        } else {
            strike(self);
            if !first || answers_first || !self.fallen(ENEMY, &self.board.units[ENEMY][foe]) {
                self.hit(OWN, lane, back, struck_face.pierce);
            }
        }
        // A settled board holds no fallen Unit, so one there now fell to this attack.
        let killed = self.board.units[ENEMY]
            .iter()
            .any(|unit| unit.piece != NONE && self.fallen(ENEMY, unit));
        self.check();
        self.fought(striker.stay, killed);
    }

    /// R2199000: what answers an attack once its check has settled, each with a check after it: Level Up! makes the
    /// attacker Radiant, still standing, if its attack killed, or on the Radiant face at all; lava burns every Unit
    /// that does not fly.
    fn fought(&mut self, attacker: u8, killed: bool) {
        let hears = |side: usize, slot: &Slot| {
            slot.piece != NONE
                && match self.text(slot) {
                    Text::LevelUp => side == OWN,
                    Text::Lava => true,
                    _ => false,
                }
        };
        let mut answering = [None; 2 * LANES];
        for (side, row) in self.board.fields.iter().enumerate() {
            for (lane, slot) in row.iter().enumerate().filter(|(_, slot)| hears(side, slot)) {
                answering[side * LANES + lane] = Some(slot.stay);
            }
        }
        for stay in answering.into_iter().flatten() {
            if self.board.over() {
                return;
            }
            let Some((side, lane)) = self.find_field(stay) else {
                continue;
            };
            let slot = self.board.fields[side][lane];
            if self.text(&slot) == Text::Lava {
                self.burn(self.face(&slot).amount);
            } else if (killed || slot.radiant())
                && let Some((OWN, lane)) = self.find(attacker)
            {
                self.radiate(OWN, lane);
            }
            self.check();
        }
    }

    /// R9983004: `amount` to every Unit without Flying.
    fn burn(&mut self, amount: i32) {
        for side in [OWN, ENEMY] {
            for lane in 0..LANES {
                let slot = self.board.units[side][lane];
                if slot.piece != NONE && !self.flies(&slot) {
                    self.hit(side, lane, amount, false);
                }
            }
        }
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
            // A field that leaves takes the Health it gave, so the Units are looked over again.
            let mut left = false;
            for side in [OWN, ENEMY] {
                for lane in 0..LANES {
                    let slot = self.board.units[side][lane];
                    if slot.piece != NONE && self.fallen(side, &slot) {
                        dead.push((side, lane, slot));
                    }
                }
                for field in &mut self.board.fields[side] {
                    if field.piece != NONE && field.has(DOOMED) {
                        *field = EMPTY;
                        left = true;
                    }
                }
            }
            for (side, lane, slot) in &dead {
                self.board.units[*side][*lane] = EMPTY;
                self.scratch.events.push(Event::Died {
                    side: *side,
                    first: *lane,
                    last: slot.last(*lane),
                    token: self.kit.piece(slot.piece).token,
                });
            }
            let settled = dead.is_empty() && !left;
            died |= !settled;
            for (side, lane, slot) in &dead {
                self.death(*side, *lane, Some(*slot));
            }
            for (side, lane, slot) in &dead {
                let face = self.kit.piece(slot.piece).face(slot.radiant());
                if face.reborn && !slot.has(RETURNED) {
                    let mut back = self.arrival(*side, slot.piece, slot.radiant());
                    back.mark(RETURNED);
                    back.wound(face.health + self.levels(*side) - 1);
                    self.board.units[*side][*lane] = back;
                }
            }
            self.scratch.dead = dead;
            if settled {
                return died;
            }
        }
    }

    /// §10.3: events wake triggers, the board is checked, one trigger runs, until all is still. A board `checked`
    /// since the last thing done to it is not looked over again.
    fn settle(&mut self, mut checked: bool) {
        loop {
            self.wake();
            let died = !std::mem::take(&mut checked) && self.check();
            if self.board.over() || (!died && self.scratch.waiting.is_empty()) {
                return;
            }
            if died {
                continue;
            }
            let next = self.scratch.waiting.remove(0);
            self.answer(next);
        }
    }

    fn wake(&mut self) {
        let events = std::mem::take(&mut self.scratch.events);
        for event in &events {
            if let Event::Hurt { stay } = *event {
                if self.find(stay).is_some() {
                    self.scratch.waiting.push(Waiting { stay, event: *event });
                }
                continue;
            }
            for side in [OWN, ENEMY] {
                for lane in 0..LANES {
                    let slot = self.board.fields[side][lane];
                    if slot.piece != NONE && self.answers(side, &slot, event) {
                        self.scratch.waiting.push(Waiting {
                            stay: slot.stay,
                            event: *event,
                        });
                    }
                }
            }
        }
        self.scratch.events = events;
        self.scratch.events.clear();
    }

    /// Whether `side`'s Field Spell answers the death `event` tells.
    fn answers(&self, side: usize, slot: &Slot, event: &Event) -> bool {
        let Event::Died {
            side: whose, token, ..
        } = *event
        else {
            return false;
        };
        match self.text(slot) {
            Text::Quake | Text::Belt | Text::Bolt => true,
            Text::Toll => whose == side,
            Text::Recycle => !token,
            Text::Seesaw => !slot.radiant() || whose == side,
            _ => false,
        }
    }

    fn answer(&mut self, waiting: Waiting) {
        let Event::Died {
            side: whose,
            first,
            last,
            ..
        } = waiting.event
        else {
            if let Some((side, lane)) = self.find(waiting.stay) {
                let amount = self.face(&self.board.units[side][lane]).amount;
                self.hit_row(OWN, amount, false, Some((side, lane)));
                self.hit_row(ENEMY, amount, false, Some((side, lane)));
            }
            return;
        };
        let Some((side, lane)) = self.find_field(waiting.stay) else {
            return;
        };
        let slot = self.board.fields[side][lane];
        let amount = self.face(&slot).amount;
        match self.text(&slot) {
            Text::Quake => {
                self.hit_row(OWN, amount, false, None);
                self.hit_row(ENEMY, amount, false, None);
            }
            Text::Toll if side == OWN => self.board.mana += amount,
            Text::Recycle => self.summon(side, slot.radiant()),
            Text::Seesaw => (first..=last).for_each(|lane| self.doom_unit(other(whose), lane)),
            Text::Belt => self.step_row(whose),
            Text::Bolt => {
                let sides = if slot.radiant() {
                    other(side)..=other(side)
                } else {
                    OWN..=ENEMY
                };
                for side in sides {
                    for lane in first..=last {
                        self.board.lock(side, UNITS, lane);
                        self.board.lock(side, BACKROW, lane);
                    }
                }
            }
            _ => {}
        }
    }

    /// R64: a Rush Token for `side`, in its first open zone, or the first Locked one with no other.
    fn summon(&mut self, side: usize, radiant: bool) {
        let mut lanes = 0..LANES;
        let open = lanes
            .clone()
            .find(|lane| self.board.takes_unit(side, *lane, false));
        if let Some(lane) = open.or_else(|| lanes.find(|lane| self.board.fits(side, *lane, false))) {
            self.board.units[side][lane] = self.arrival(side, self.kit.token(), radiant);
        }
    }
}
