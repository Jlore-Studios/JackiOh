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
    LabSize, PUZZLE_LAB_DRAWS_PERCENT, PUZZLE_LAB_HELD_PERCENT, PUZZLE_LAB_LOCKS, PUZZLE_LAB_SHELF,
    PUZZLE_LAB_STRONG, PUZZLE_LAB_STRONG_PERCENT, PUZZLE_LAB_THEME_MANA, PUZZLE_LAB_THEMES,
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
            Theme::Terminus => matches!(
                piece.text,
                Text::Flip | Text::Encore | Text::Farewell | Text::Coda
            ),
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
            Theme::Luck => {
                let weighs = |slot: &Slot| {
                    slot.piece()
                        .is_some_and(|piece| kit.piece(piece).text == Text::Weigh)
                };
                has(Text::Bet) && board.fields.iter().flatten().any(weighs)
            }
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
                    board.lock(
                        rng.int(2) as usize,
                        rng.int(2) as usize,
                        rng.int(LANES as i32) as usize,
                    );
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
        let size = &PUZZLE_LAB_SHELF;
        let field = |piece: &Piece| piece.kind == CardType::FieldSpell;
        let staples: Vec<u8> = kit
            .all()
            .filter(|(_, piece)| !piece.token || piece.kind != CardType::Unit)
            .filter(|(_, piece)| theme.owns(piece) && (piece.text == Text::Coda) == (goal == Goal::Win))
            .map(|(at, _)| at)
            .collect();
        let staples = some(rng, staples, size.staples);
        let left_out: Vec<&str> = PUZZLE_LAB_STRONG
            .into_iter()
            .filter(|_| !odds(rng, PUZZLE_LAB_STRONG_PERCENT))
            .collect();
        // What does nothing without its theme is dealt with it alone.
        let of = |wanted: &dyn Fn(&Piece) -> bool| -> Vec<u8> {
            kit.all()
                .filter(|(_, piece)| !piece.needs_company() && !left_out.contains(&piece.id) && wanted(piece))
                .map(|(at, _)| at)
                .collect()
        };
        let of_staples = |wanted: &dyn Fn(&Piece) -> bool| -> Vec<u8> {
            staples
                .iter()
                .copied()
                .filter(|at| wanted(kit.piece(*at)))
                .collect()
        };
        let deaths = some(
            rng,
            of(&|piece| piece.stands() && piece.kind == CardType::Unit && piece.text != Text::Plain),
            size.deaths,
        );
        let plain = some(
            rng,
            of(&|piece| piece.stands() && piece.text == Text::Plain),
            size.plain,
        );
        // Weapons only ever help the side that attacks, and on the enemy's side a card must act on its own.
        let mut foe = some(rng, of(&|piece| field(piece) && piece.acts_alone()), size.shared);
        let mut own = some(
            rng,
            of(&|piece| field(piece) && piece.text != Text::Arm),
            size.fields,
        );
        own.extend(foe.iter().chain(&of_staples(&field)));
        own.sort_unstable();
        own.dedup();
        foe.extend(of_staples(&|piece| field(piece) && piece.acts_alone()));
        let clears = goal == Goal::ClearAll;
        let breaks = some(rng, of(&Piece::breaks), usize::from(clears));
        let spell = |piece: &Piece| {
            let apart = Theme::Terminus.owns(piece) || piece.draws() || clears && piece.breaks();
            piece.held() && piece.kind == CardType::Spell && !apart
        };
        let mut hand = some(rng, of(&spell), size.spells);
        hand.extend(breaks.iter().filter(|at| kit.piece(**at).held()));
        // A Field Spell in hand is one more thing to clear, and a wall one more body.
        hand.extend(deaths.iter().chain(&plain).chain(&own).copied().filter(|at| {
            let piece = kit.piece(*at);
            piece.held() && (!clears || piece.kind != CardType::Unit || piece.dies_loud())
        }));
        hand.extend(of_staples(&|piece| {
            piece.held() && piece.kind != CardType::FieldSpell
        }));
        // A Weighted Coin still in the hand decides nothing, so any line could be won by luck (R9983014).
        hand.retain(|at| kit.piece(*at).text != Text::Weigh);
        let draws = if odds(rng, PUZZLE_LAB_DRAWS_PERCENT) {
            some(rng, of(&Piece::draws), 1)
        } else {
            Vec::new()
        };
        Shelf {
            kit,
            deaths,
            plain,
            fields: [own, foe],
            hand,
            draws,
            breaks,
            staples,
        }
    }

    /// Every card a deal may take.
    #[cfg(test)]
    pub(super) fn cards(&self) -> std::collections::BTreeSet<u8> {
        let [own, foe] = &self.fields;
        [
            &self.deaths,
            &self.plain,
            own,
            foe,
            &self.hand,
            &self.draws,
            &self.breaks,
            &self.staples,
        ]
        .into_iter()
        .flatten()
        .copied()
        .collect()
    }

    fn staple(&self, rng: &mut Rng) -> Option<u8> {
        (!self.staples.is_empty()).then(|| pick(rng, &self.staples))
    }

    /// Puts `piece` where it is of use: a card that only acts from a hand there, another on the field at times.
    pub(super) fn put(&self, piece: u8, board: &mut Board, size: &LabSize, rng: &mut Rng) {
        let card = self.kit.piece(piece);
        let stands = match card.kind {
            CardType::Unit => card.stands(),
            kind => kind == CardType::FieldSpell && size.own_fields.1 > 0,
        };
        if card.held() && card.text != Text::Weigh && (!stands || odds(rng, PUZZLE_LAB_HELD_PERCENT)) {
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
