//! R9689000: the moves the lab lists for the solver: every one the engine would, those that end alike once.

use jackioh_engine::wire::CardType;

use super::board::{
    ATTACKED, Aim, BIG, DEFENSE, ENEMY, FLYING, LANES, Move, NONE, OWN, RUSH, SICK, SWITCHED, Slot, USED,
};
use super::kit::{Face, Text};
use super::step::Bench;

impl Bench<'_> {
    pub(super) fn text(&self, slot: &Slot) -> Text {
        self.kit.piece(slot.piece).text
    }

    pub(super) fn face(&self, slot: &Slot) -> &Face {
        self.kit.piece(slot.piece).face(slot.radiant())
    }

    pub(super) fn flies(&self, slot: &Slot) -> bool {
        slot.has(FLYING) || self.face(slot).flying
    }

    fn guards(&self, slot: &Slot) -> bool {
        slot.has(DEFENSE) || self.face(slot).taunt
    }

    /// Whether `attacker` may name the enemy's `target`: a Flying Unit on the attack only by one that flies or shoots.
    fn reaches(&self, attacker: &Slot, target: &Slot) -> bool {
        !self.flies(target) || target.has(DEFENSE) || self.flies(attacker) || self.face(attacker).ranged
    }

    /// Every move the solver may make, each once: two copies of a card are one, and so are two backrow zones with
    /// the same cards either side while no card asks for a lane.
    pub(in crate::puzzle) fn moves(&self, out: &mut Vec<Move>) {
        if self.board.over() {
            return;
        }
        let armed = self.arms(OWN).is_some();
        for (lane, slot) in self.board.units[OWN].iter().enumerate() {
            if slot.piece != NONE && slot.radiant() && self.text(slot) == Text::Coda {
                out.push(Move::Tribute { lane: lane as u8 });
            }
        }
        for (at, slot) in self.board.units[OWN].iter().enumerate() {
            if slot.piece == NONE || slot.has(ATTACKED) || slot.has(SWITCHED) {
                continue;
            }
            let lane = at as u8;
            let face = self.face(slot);
            let rush = armed || slot.has(RUSH) || face.rush;
            let ready = !slot.has(DEFENSE) && !face.idle && (!slot.has(SICK) || rush);
            if ready && self.attack_of(OWN, slot) > 0 {
                self.attacks(lane, slot, out);
            }
            out.push(Move::Switch { lane });
        }
        for (at, slot) in self.board.fields[OWN].iter().enumerate() {
            if slot.piece == NONE || slot.has(USED) {
                continue;
            }
            let lane = at as u8;
            match self.text(slot) {
                Text::Blade => {
                    let sides = if slot.radiant() { OWN..=ENEMY } else { OWN..=OWN };
                    for side in sides {
                        self.each_unit(side, |at, _| out.push(Move::Activate { lane, at }));
                    }
                }
                Text::Belt if slot.radiant() => out.push(Move::Activate {
                    lane,
                    at: Aim::Nothing,
                }),
                _ => {}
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

    /// The targets of a Unit that may attack: a Taunt it can reach binds it (§4.2).
    fn attacks(&self, lane: u8, slot: &Slot, out: &mut Vec<Move>) {
        let foes = &self.board.units[ENEMY];
        let named = |foe: &Slot| foe.piece != NONE && self.reaches(slot, foe);
        let bound = foes.iter().any(|foe| named(foe) && self.guards(foe));
        for (at, foe) in foes.iter().enumerate() {
            if named(foe) && (!bound || self.guards(foe)) {
                out.push(Move::Attack {
                    lane,
                    at: Aim::Unit(ENEMY as u8, at as u8),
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

    fn each_unit(&self, side: usize, mut each: impl FnMut(Aim, &Slot)) {
        for (lane, slot) in self.board.units[side].iter().enumerate() {
            if slot.piece != NONE {
                each(Aim::Unit(side as u8, lane as u8), slot);
            }
        }
    }

    fn plays(&self, piece: u8, out: &mut Vec<Move>) {
        let card = self.kit.piece(piece);
        let mut add = |at| out.push(Move::Play { piece, at });
        match card.kind {
            CardType::Unit => {
                let big = card.face(false).giga;
                (0..LANES)
                    .filter(|lane| self.board.takes_unit(OWN, *lane, big))
                    .for_each(|lane| add(Aim::Zone(lane as u8)));
                return;
            }
            CardType::FieldSpell => {
                let each = self.kit.lanes_matter(self.board);
                let mut fresh = true;
                for lane in 0..LANES {
                    if self.board.fields[OWN][lane].piece != NONE {
                        fresh = true;
                    } else if (fresh || each) && self.board.takes_field(OWN, lane) {
                        add(Aim::Zone(lane as u8));
                        fresh = false;
                    }
                }
                return;
            }
            _ => {}
        }
        match card.text {
            Text::Strike => {
                add(Aim::Hero(OWN as u8));
                add(Aim::Hero(ENEMY as u8));
                self.each_unit(OWN, |at, _| add(at));
                self.each_unit(ENEMY, |at, _| add(at));
            }
            Text::Grow | Text::Kill | Text::Bet | Text::Lift => {
                self.each_unit(OWN, |at, _| add(at));
                self.each_unit(ENEMY, |at, _| add(at));
            }
            Text::Swell => {
                for side in [OWN, ENEMY] {
                    self.each_unit(side, |at, slot| {
                        if !slot.has(BIG) {
                            add(at);
                        }
                    });
                }
            }
            Text::Fuse => {
                for side in [OWN, ENEMY] {
                    self.each_unit(side, |at, slot| {
                        if self.kit.piece(slot.piece).dies_loud() {
                            add(at);
                        }
                    });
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
        }
    }
}
