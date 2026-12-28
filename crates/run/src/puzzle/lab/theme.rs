//! R9983013: what a lab deal is about, and the shelf of cards it draws from. Every deal takes a few of the kit's
//! cards at random, so that no card is in every puzzle, and its theme's always.

use jackioh_engine::rng::Rng;
use jackioh_engine::wire::CardType;

use super::super::Goal;
use super::super::generate::between;
use super::board::{Board, ENEMY, LANES, OWN, Slot};
use super::deal::{odds, pick};
use super::kit::{Kit, Piece, Text};
use crate::config::{
    LabSize, PUZZLE_LAB_HELD_PERCENT, PUZZLE_LAB_LOCKS, PUZZLE_LAB_SHELF, PUZZLE_LAB_THEMES, PUZZLE_LAB_THEME_MANA,
};

/// What a deal is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::puzzle) enum Theme {
    /// Which Unit dies first.
    Deaths,
    /// Who stands across from whom.
    Lanes,
    /// Zones that are shut.
    Locks,
    /// GIGA Units, which need the room.
    Space,
    /// One Terminus card, and the mana for it.
    Terminus,
    /// Units that fly, and what only burns the rest.
    Sky,
    /// A coin whose next side is known.
    Luck,
}

impl Theme {
    pub(super) const ALL: [Theme; 7] = [
        Theme::Deaths,
        Theme::Lanes,
        Theme::Locks,
        Theme::Space,
        Theme::Terminus,
        Theme::Sky,
        Theme::Luck,
    ];

    /// A theme by `PUZZLE_LAB_THEMES`' weights; Coda Aeterna's goal has the one.
    pub(super) fn drawn(rng: &mut Rng, goal: Goal) -> Theme {
        if goal == Goal::Win {
            return Theme::Terminus;
        }
        let mut left = rng.int(PUZZLE_LAB_THEMES.iter().sum());
        for (theme, weight) in Theme::ALL.into_iter().zip(PUZZLE_LAB_THEMES) {
            if left < weight {
                return theme;
            }
            left -= weight;
        }
        Theme::Deaths
    }

    /// Whether the card is one the theme is made of: without them the answer must change.
    pub(super) fn owns(self, piece: &Piece) -> bool {
        let face = piece.face(false);
        match self {
            Theme::Deaths => false,
            Theme::Lanes => matches!(
                piece.text,
                Text::Seesaw | Text::Belt | Text::Rotate | Text::Devour | Text::Wreck
            ),
            Theme::Locks => matches!(piece.text, Text::Bolt | Text::Foreclose),
            Theme::Space => face.giga || piece.text == Text::Swell,
            Theme::Terminus => matches!(piece.text, Text::Flip | Text::Encore | Text::Farewell | Text::Coda),
            Theme::Sky => face.flying || matches!(piece.text, Text::Lift | Text::Lava),
            Theme::Luck => matches!(piece.text, Text::Bet | Text::Weigh),
        }
    }

    /// Whether `board` is still about it.
    pub(super) fn stands(self, kit: &Kit, board: &Board) -> bool {
        let has = |text: Text| board.pieces().any(|piece| kit.piece(piece).text == text);
        match self {
            Theme::Deaths => true,
            Theme::Locks => board.locks() >= PUZZLE_LAB_LOCKS.0,
            Theme::Luck => has(Text::Bet) && has(Text::Weigh),
            _ => board.pieces().any(|piece| self.owns(kit.piece(piece))),
        }
    }

    /// `board` with nothing of the theme on it, or `None` where the theme is the Deaths themselves.
    pub(super) fn stripped(self, kit: &Kit, board: &Board) -> Option<Board> {
        if self == Theme::Deaths {
            return None;
        }
        let mut bare = *board;
        let owned = |piece: u8| self.owns(kit.piece(piece));
        for slot in bare.units.iter_mut().chain(&mut bare.fields).flatten() {
            if slot.piece().is_some_and(owned) {
                *slot = Slot::OPEN;
            }
        }
        let hand: Vec<u8> = board.hand().filter(|piece| !owned(*piece)).collect();
        let library: Vec<u8> = board.library().filter(|piece| !owned(*piece)).collect();
        bare.deal(&hand, &library);
        if self == Theme::Locks {
            bare.unlock();
        }
        Some(bare)
    }

    /// The deal's sizes, with the mana a theme's cards cost.
    pub(super) fn size(self, size: &LabSize) -> LabSize {
        let (least, most) = size.mana;
        let mana = match self {
            Theme::Terminus | Theme::Space => (least, most.max(PUZZLE_LAB_THEME_MANA)),
            _ => size.mana,
        };
        LabSize { mana, ..*size }
    }

    /// Puts the theme's own cards on a board about to be dealt.
    pub(super) fn set(self, shelf: &Shelf, board: &mut Board, size: &LabSize, rng: &mut Rng) {
        match self {
            Theme::Deaths => {}
            Theme::Locks => {
                let wanted = between(rng, PUZZLE_LAB_LOCKS);
                while board.locks() < wanted {
                    board.lock(rng.int(2) as usize, rng.int(2) as usize, rng.int(LANES as i32) as usize);
                }
                if let Some(piece) = shelf.staple(rng) {
                    shelf.put(piece, board, size, rng);
                }
            }
            Theme::Luck => shelf
                .staples
                .iter()
                .for_each(|piece| shelf.put(*piece, board, size, rng)),
            _ => {
                if let Some(piece) = shelf.staple(rng) {
                    shelf.put(piece, board, size, rng);
                }
            }
        }
    }
}

/// The cards one deal draws from, by the part they play.
pub(super) struct Shelf<'a> {
    kit: &'a Kit,
    pub(super) deaths: Vec<u8>,
    pub(super) plain: Vec<u8>,
    /// The Field Spells of either side: the solver's do something for it, and the enemy's answer on their own.
    pub(super) fields: [Vec<u8>; 2],
    pub(super) hand: Vec<u8>,
    pub(super) draws: Vec<u8>,
    pub(super) breaks: Vec<u8>,
    /// The theme's cards.
    staples: Vec<u8>,
}

/// `count` of `from`, each as likely as the next.
fn some(rng: &mut Rng, mut from: Vec<u8>, count: usize) -> Vec<u8> {
    let mut taken = Vec::new();
    while taken.len() < count && !from.is_empty() {
        taken.push(from.swap_remove(rng.int(from.len() as i32) as usize));
    }
    taken.sort_unstable();
    taken
}

impl<'a> Shelf<'a> {
    pub(super) fn new(kit: &'a Kit, goal: Goal, theme: Theme, rng: &mut Rng) -> Shelf<'a> {
        let of = |wanted: &dyn Fn(&Piece) -> bool| -> Vec<u8> {
            kit.all()
                .filter(|(_, piece)| piece.text != Text::Coda && wanted(piece))
                .map(|(at, _)| at)
                .collect()
        };
        let field = |piece: &Piece| piece.kind == CardType::FieldSpell;
        let ends = |piece: &Piece| Theme::Terminus.owns(piece);
        let draws = |piece: &Piece| matches!(piece.text, Text::Study | Text::Lift);
        let breaks = |piece: &Piece| matches!(piece.text, Text::Jam | Text::Devour | Text::Foreclose);
        let deaths = some(
            rng,
            of(&|piece| piece.stands() && piece.kind == CardType::Unit && piece.text != Text::Plain),
            PUZZLE_LAB_SHELF.deaths,
        );
        let plain = some(
            rng,
            of(&|piece| piece.stands() && piece.text == Text::Plain),
            PUZZLE_LAB_SHELF.plain,
        );
        // Weapons only ever help the side that attacks, and on the enemy's side a card must act on its own.
        let own = some(
            rng,
            of(&|piece| field(piece) && piece.text != Text::Arm),
            PUZZLE_LAB_SHELF.fields,
        );
        let foe = some(
            rng,
            of(&|piece| field(piece) && piece.acts_alone()),
            PUZZLE_LAB_SHELF.fields,
        );
        let spells = some(
            rng,
            of(&|piece| piece.held() && !field(piece) && piece.kind != CardType::Unit && !ends(piece) && !draws(piece)),
            PUZZLE_LAB_SHELF.spells,
        );
        // A Field Spell in hand is one more thing to clear, and a wall one more body.
        let units = deaths
            .iter()
            .chain(&plain)
            .chain(&own)
            .copied()
            .filter(|at| kit.piece(*at).held())
            .filter(|at| goal != Goal::ClearAll || kit.piece(*at).kind != CardType::Unit || kit.piece(*at).dies_loud());
        let hand = spells.iter().copied().chain(units).collect();
        let owned = kit
            .all()
            .filter(|(_, piece)| !piece.token || piece.kind != CardType::Unit)
            .filter(|(_, piece)| theme.owns(piece) && (piece.text == Text::Coda) == (goal == Goal::Win))
            .map(|(at, _)| at)
            .collect();
        Shelf {
            kit,
            deaths,
            plain,
            fields: [own, foe],
            hand,
            draws: some(rng, of(&draws), 1),
            breaks: some(rng, of(&breaks), 1),
            staples: owned,
        }
    }

    fn staple(&self, rng: &mut Rng) -> Option<u8> {
        (!self.staples.is_empty()).then(|| pick(rng, &self.staples))
    }

    /// Puts `piece` where it is of use: a card that only acts from a hand there, another on the field at times.
    fn put(&self, piece: u8, board: &mut Board, size: &LabSize, rng: &mut Rng) {
        let card = self.kit.piece(piece);
        let stands = match card.kind {
            CardType::Unit => card.stands(),
            kind => kind == CardType::FieldSpell && size.own_fields.1 > 0,
        };
        if card.held() && (!stands || odds(rng, PUZZLE_LAB_HELD_PERCENT)) {
            board.hold(piece);
            return;
        }
        let theirs = card.kind == CardType::Unit || size.enemy_fields.1 > 0 && card.acts_alone();
        let side = if theirs && rng.int(2) == 0 { ENEMY } else { OWN };
        let slot = self.kit.standing(piece, false);
        let from = rng.int(LANES as i32) as usize;
        for lane in (0..LANES).map(|lane| (from + lane) % LANES) {
            if board.place(side, lane, card.kind == CardType::Unit, slot) {
                return;
            }
        }
    }
}
