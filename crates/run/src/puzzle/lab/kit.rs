//! R9689000: the lab's cards. Each is a catalog card whose whole text the lab plays; its numbers are read off the
//! catalog, so a tuned card plays as tuned.

use jackioh_engine::catalog::find_def;
use jackioh_engine::wire::{CardFace, CardType, Keyword, KeywordKind, has_keyword};

use super::board::{BIG, Board, SHIELD, Slot};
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
    /// R9983010.
    Wreck,
    /// Coda Aeterna's: its Cry bares its side's backrow, its Death wins on a bare side.
    Coda,
    // Units' Cries.
    /// Lane Eater's.
    Devour,
    /// Rotator's.
    Rotate,
    // A Unit's trigger.
    Pulse,
    // Field Spells.
    Quake,
    Blade,
    Toll,
    Recycle,
    LevelUp,
    Arm,
    /// R9983001: a Weighted Coin.
    Weigh,
    /// R9983004.
    Lava,
    /// R9983005.
    Seesaw,
    /// R9983006.
    Belt,
    /// R9983007.
    Bolt,
    // Spells.
    Fuse,
    Strike,
    Whirl,
    Study,
    Jam,
    Key,
    Grow,
    Kill,
    /// R9983003: Double or Nothing.
    Bet,
    /// Updraft.
    Lift,
    /// R9983009.
    Foreclose,
    /// R9983008: Growing Pains.
    Swell,
    /// R9983011: Flipside.
    Flip,
    /// R9983012: Curtain Call.
    Encore,
    Farewell,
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
    ("traininggrounds-031", Text::LevelUp, "stats"),
    ("core-014", Text::Arm, "attack"),
    ("puzzlebox-020", Text::Fuse, "repeats"),
    ("core-044", Text::Strike, "damage"),
    ("classicplus-021", Text::Whirl, "damage"),
    ("classic-024", Text::Study, "draw"),
    ("core-036", Text::Jam, ""),
    ("puzzlebox-004", Text::Key, "mana"),
    ("classicplus-057", Text::Grow, "buff"),
    ("core-016", Text::Kill, ""),
    ("puzzlebox-035", Text::Wreck, ""),
    ("stinkyscapeplusplus-039", Text::Coda, ""),
    ("classic-071", Text::Devour, ""),
    ("puzzlebox-012", Text::Rotate, ""),
    ("puzzlebox-027", Text::Weigh, ""),
    ("puzzlebox-030", Text::Lava, "damage"),
    ("puzzlebox-031", Text::Seesaw, ""),
    ("puzzlebox-032", Text::Belt, ""),
    ("puzzlebox-033", Text::Bolt, ""),
    ("puzzlebox-028", Text::Bet, ""),
    ("puzzlebox-029", Text::Lift, "draw"),
    ("puzzlebox-034", Text::Foreclose, ""),
    ("puzzlebox-036", Text::Swell, ""),
    ("puzzlebox-037", Text::Flip, ""),
    ("puzzlebox-038", Text::Encore, "repeats"),
    ("stinkyscape-004-1", Text::Farewell, ""),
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
    pub(super) giga: bool,
    pub(super) flying: bool,
    pub(super) ranged: bool,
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

    /// Whether the lab plays it from a hand: a Stack also goes onto another and a Flying Unit to the backrow, which the
    /// lab does not play, and of the tokens only a Spell is a card to hold.
    pub(in crate::puzzle) fn held(&self) -> bool {
        let face = &self.faces[0];
        self.kind != CardType::Unit || !self.token && !face.stack && !face.flying
    }

    /// Whether it is dealt onto the field: a Cry does nothing there (R9689004).
    pub(in crate::puzzle) fn stands(&self) -> bool {
        !self.token && !matches!(self.text, Text::Devour | Text::Rotate | Text::Coda)
    }

    /// Whether a Field Spell does something on the enemy's side, where nobody activates it or attacks.
    pub(super) fn acts_alone(&self) -> bool {
        matches!(
            self.text,
            Text::Quake
                | Text::Recycle
                | Text::Arm
                | Text::Weigh
                | Text::Lava
                | Text::Seesaw
                | Text::Belt
                | Text::Bolt
        )
    }

    /// Whether it does nothing without a card or a Lock its theme brings: a coin needs a coin to weigh, one to flip.
    pub(super) fn needs_company(&self) -> bool {
        matches!(self.text, Text::Weigh | Text::Bet | Text::Foreclose | Text::Coda)
    }

    /// Whether it is dealt to draw.
    pub(super) fn draws(&self) -> bool {
        matches!(self.text, Text::Study | Text::Lift)
    }

    /// Whether it is dealt to take a backrow card, which clearing everything asks for.
    pub(super) fn breaks(&self) -> bool {
        matches!(self.text, Text::Jam | Text::Devour | Text::BreakBackrows)
    }

    /// Whether where a card stands in its row matters to it, its order aside.
    fn lanes(&self) -> bool {
        self.faces[0].giga || matches!(self.text, Text::Wreck | Text::Devour | Text::Bolt | Text::Swell)
    }

    /// Whether it has a Death.
    pub(in crate::puzzle) fn dies_loud(&self) -> bool {
        self.kind == CardType::Unit
            && !matches!(self.text, Text::Plain | Text::Pulse | Text::Devour | Text::Rotate)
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
        if self.piece(at).faces[0].giga {
            slot.mark(BIG);
        }
        slot
    }

    /// Whether any card on `board`, in a hand and a library included, asks for a lane.
    pub(super) fn lanes_matter(&self, board: &Board) -> bool {
        board.units.iter().flatten().any(|slot| slot.has(BIG))
            || board.pieces().any(|piece| self.piece(piece).lanes())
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
        giga: has(KeywordKind::Giga),
        flying: has(KeywordKind::Flying),
        ranged: has(KeywordKind::Ranged),
    }
}
