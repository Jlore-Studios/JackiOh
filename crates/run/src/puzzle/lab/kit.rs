//! R9689000: the lab's cards. Each is a catalog card whose whole text the lab plays; its numbers are read off the
//! catalog, so a tuned card plays as tuned.

use jackioh_engine::catalog::find_def;
use jackioh_engine::wire::{CardFace, CardType, Keyword, KeywordKind, has_keyword};

use super::step::{SHIELD, Slot};
use crate::config::PUZZLE_LAB_CARDS;

/// What a card of the lab does, its numbers aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::puzzle) enum Text {
    /// Keywords alone.
    Plain,
    // Units' Deaths.
    HitEnemyHero,
    HitHero,
    FallRight,
    Blast,
    Vent,
    HitEnemies,
    Shield,
    Radiate,
    Draw,
    BreakBackrows,
    SparkRight,
    DropAcross,
    Rally,
    // A Unit's trigger.
    Pulse,
    // Field Spells.
    Quake,
    Blade,
    Toll,
    Recycle,
    LevelUp,
    Arm,
    // Spells.
    Fuse,
    Strike,
    Whirl,
    Study,
    Jam,
    Key,
    Grow,
    Kill,
}

/// The lab's cards by id: what each does, and the declared number its text reads.
const TEXTS: &[(&str, Text, &str)] = &[
    ("puzzlebox-005", Text::HitEnemyHero, "damage"),
    ("felinorsvshumans-120", Text::HitEnemyHero, "damage"),
    ("puzzlebox-019", Text::HitHero, "damage"),
    ("puzzlebox-006", Text::FallRight, "units"),
    ("puzzlebox-017", Text::Blast, "damage"),
    ("puzzlebox-018", Text::Vent, "damage"),
    ("felinorsvshumans-140", Text::HitEnemies, "damage"),
    ("traininggrounds-032", Text::Shield, ""),
    ("core-081", Text::Radiate, ""),
    ("classic-082", Text::Draw, "draw"),
    ("classic-051", Text::BreakBackrows, ""),
    ("puzzlebox-024", Text::SparkRight, "repeats"),
    ("puzzlebox-025", Text::DropAcross, ""),
    ("puzzlebox-026", Text::Rally, ""),
    ("puzzlebox-009", Text::Pulse, "damage"),
    ("puzzlebox-021", Text::Quake, "damage"),
    ("puzzlebox-022", Text::Blade, ""),
    ("puzzlebox-023", Text::Toll, "mana"),
    ("traininggrounds-035", Text::Recycle, ""),
    ("traininggrounds-031", Text::LevelUp, ""),
    ("core-014", Text::Arm, "attack"),
    ("puzzlebox-020", Text::Fuse, "repeats"),
    ("core-044", Text::Strike, "damage"),
    ("classicplus-021", Text::Whirl, "damage"),
    ("classic-024", Text::Study, "draw"),
    ("core-036", Text::Jam, ""),
    ("puzzlebox-004", Text::Key, "mana"),
    ("classicplus-057", Text::Grow, "buff"),
    ("core-016", Text::Kill, ""),
];

/// What Corpse Recycler summons.
const RUSH_TOKEN: &str = "core-t-rush";

/// One face of a card.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::puzzle) struct Face {
    pub(in crate::puzzle) attack: i32,
    pub(in crate::puzzle) health: i32,
    pub(super) amount: i32,
    pub(super) armor: i32,
    pub(super) taunt: bool,
    pub(super) shield: bool,
    pub(super) rush: bool,
    pub(super) first_strike: bool,
    pub(super) cleave: bool,
    pub(super) fragile: bool,
    pub(super) idle: bool,
    pub(super) pierce: bool,
    pub(super) reborn: bool,
    pub(super) stack: bool,
}

/// A card of the lab.
#[derive(Clone, Copy, Debug)]
pub(in crate::puzzle) struct Piece {
    pub(in crate::puzzle) id: &'static str,
    pub(in crate::puzzle) kind: CardType,
    pub(in crate::puzzle) text: Text,
    pub(in crate::puzzle) cost: i32,
    pub(super) token: bool,
    faces: [Face; 2],
}

impl Piece {
    pub(in crate::puzzle) fn face(&self, radiant: bool) -> &Face {
        &self.faces[usize::from(radiant)]
    }

    /// Whether the lab plays it from a hand: a Stack also goes onto another, which the lab does not play.
    pub(in crate::puzzle) fn held(&self) -> bool {
        !self.token && !self.faces[0].stack
    }

    /// Whether it has a Death.
    pub(in crate::puzzle) fn dies_loud(&self) -> bool {
        self.kind == CardType::Unit && !matches!(self.text, Text::Plain | Text::Pulse)
    }
}

/// The lab's cards, a piece's number its place in `PUZZLE_LAB_CARDS` and the Rush Token's the last.
#[derive(Clone, Debug)]
pub(in crate::puzzle) struct Kit {
    pieces: Vec<Piece>,
}

impl Kit {
    /// The kit as the catalog in force prints it, or the card it could not read.
    pub(in crate::puzzle) fn new() -> Result<Kit, &'static str> {
        let pieces = PUZZLE_LAB_CARDS
            .iter()
            .chain([&RUSH_TOKEN])
            .map(|id| piece(id).ok_or(*id))
            .collect::<Result<Vec<Piece>, _>>()?;
        Ok(Kit { pieces })
    }

    pub(in crate::puzzle) fn piece(&self, at: u8) -> &Piece {
        &self.pieces[usize::from(at)]
    }

    /// The card as it stands at the turn's start, its Divine Shield up.
    pub(super) fn standing(&self, at: u8, radiant: bool) -> Slot {
        let mut slot = Slot::standing(at, radiant);
        if self.piece(at).face(radiant).shield {
            slot.mark(SHIELD);
        }
        slot
    }

    pub(super) fn token(&self) -> u8 {
        (self.pieces.len() - 1) as u8
    }

    pub(in crate::puzzle) fn find(&self, id: &str) -> Option<u8> {
        self.pieces
            .iter()
            .position(|piece| piece.id == id)
            .map(|at| at as u8)
    }

    pub(in crate::puzzle) fn all(&self) -> impl Iterator<Item = (u8, &Piece)> {
        self.pieces
            .iter()
            .enumerate()
            .map(|(at, piece)| (at as u8, piece))
    }
}

fn piece(id: &'static str) -> Option<Piece> {
    let def = find_def(None, id)?;
    let (text, key) = TEXTS
        .iter()
        .find(|(of, _, _)| *of == id)
        .map_or((Text::Plain, ""), |(_, text, key)| (*text, *key));
    let numbers = def
        .params
        .iter()
        .flatten()
        .find(|param| param.key == key)
        .map_or((0, 0), |param| (param.base, param.radiant));
    let cost = jackioh_engine::catalog::query_cost(def);
    Some(Piece {
        id,
        kind: def.type_,
        text,
        cost,
        token: def.is_token(),
        faces: [face(&def.base, numbers.0), face(&def.radiant, numbers.1)],
    })
}

fn face(face: &CardFace, amount: i32) -> Face {
    let has = |kind| has_keyword(&face.keywords, kind);
    Face {
        attack: face.attack.unwrap_or(0),
        health: face.health.unwrap_or(0),
        amount,
        armor: face
            .keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Armor { n } => *n,
                _ => 0,
            })
            .sum(),
        taunt: has(KeywordKind::Taunt),
        shield: has(KeywordKind::DivineShield),
        rush: has(KeywordKind::Rush),
        first_strike: has(KeywordKind::FirstStrike),
        cleave: has(KeywordKind::Cleave),
        fragile: has(KeywordKind::Fragile),
        idle: has(KeywordKind::CantAttack),
        pierce: has(KeywordKind::Pierce),
        reborn: has(KeywordKind::Reborn),
        stack: has(KeywordKind::Stack),
    }
}
