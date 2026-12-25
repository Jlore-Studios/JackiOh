//! What the mode's tests share: a lobby on the real content, and hands dealt by the test.

use super::content::{BgContent, bg_content};
use super::rules::Table;
use super::{BgAction, BgCard, BgPhase, BgSeat, BgSeatSetup, BgSetup, BgState, BgStep, bg_create, bg_step};
use crate::config::BG_POOL_COPIES;

/// A hero whose power needs an action, so a test's shop holds only what the test put there.
pub(super) const QUIET_HERO: &str = "bg-hero-gary";

/// Five Tier 6 and 5 Units, no two alike, so none of them fuse.
pub(super) const STRONG: [&str; 5] = [
    "bg-siva-2",
    "bg-radiant-saintess",
    "bg-splicing-matrix",
    "bg-krul",
    "bg-paragon-mk2",
];

pub(super) struct Lobby {
    pub(super) state: BgState,
    pub(super) content: BgContent,
}

pub(super) fn setup(seed: &str, seats: usize) -> BgSetup {
    BgSetup {
        seed: seed.into(),
        seats: (0..seats)
            .map(|seat| BgSeatSetup {
                name: format!("P{seat}"),
                bot: None,
            })
            .collect(),
    }
}

impl Lobby {
    /// `seats` people in round 1's shop, each with `QUIET_HERO` and no Armor.
    pub(super) fn new(seed: &str, seats: usize) -> Lobby {
        jackioh_cards::register_all();
        let content = bg_content();
        let mut state = bg_create(&setup(seed, seats), &content).expect("a lobby");
        for own in &mut state.seats {
            own.hero = Some(QUIET_HERO.into());
        }
        let mut lobby = Lobby { state, content };
        lobby.end();
        lobby
    }

    pub(super) fn step(&mut self, step: &BgStep) {
        self.state =
            bg_step(&self.state, &self.content, step).unwrap_or_else(|error| panic!("{step:?}: {error}"));
        self.whole();
    }

    pub(super) fn end(&mut self) {
        self.step(&BgStep::EndPhase);
    }

    /// The rest of this shop and its combat, so into the next round's shop.
    pub(super) fn next_shop(&mut self) {
        assert_eq!(self.state.phase, BgPhase::Shop);
        self.end();
        self.end();
    }

    pub(super) fn to_round(&mut self, round: i32) {
        while self.state.round < round {
            self.next_shop();
        }
    }

    pub(super) fn act(&mut self, seat: usize, action: BgAction) {
        self.step(&BgStep::Act { seat, action });
    }

    /// Why `action` is refused, the state checked unchanged by construction: `bg_step` takes it by reference.
    pub(super) fn refused(&self, seat: usize, action: BgAction) -> String {
        bg_step(&self.state, &self.content, &BgStep::Act { seat, action }).expect_err("a refusal")
    }

    pub(super) fn seat(&self, seat: usize) -> &BgSeat {
        &self.state.seats[seat]
    }

    pub(super) fn seat_mut(&mut self, seat: usize) -> &mut BgSeat {
        &mut self.state.seats[seat]
    }

    /// Runs `change` on the lobby as a step would, its rng and all.
    pub(super) fn with<T>(&mut self, change: impl FnOnce(&mut Table<'_>) -> T) -> T {
        let mut table = Table::new(&self.state, &self.content);
        let out = change(&mut table);
        self.state = table.done();
        self.whole();
        out
    }

    /// Entry `id` into `seat`'s hand, a Unit's copy out of the pool.
    pub(super) fn give(&mut self, seat: usize, id: &str) -> u32 {
        assert!(
            !super::rules::name_of(&self.content, id).is_empty(),
            "no entry {id}"
        );
        self.with(|table| {
            let card = table.take(id);
            let uid = card.uid;
            table.to_hand(seat, card);
            uid
        })
    }

    /// Entry `id` straight onto a lane, no Cry run.
    pub(super) fn field(&mut self, seat: usize, id: &str, lane: i32) -> u32 {
        self.with(|table| {
            let card = table.take(id);
            let uid = card.uid;
            table.seat_mut(seat).board[lane as usize - 1] = Some(card);
            uid
        })
    }

    /// `STRONG`, across the board.
    pub(super) fn field_strong(&mut self, seat: usize) {
        for (id, lane) in STRONG.into_iter().zip(1..) {
            self.field(seat, id, lane);
        }
    }

    /// One more card in `seat`'s shop, out of the pool.
    pub(super) fn show(&mut self, seat: usize, id: &str) -> u32 {
        self.with(|table| {
            let card = table.take(id);
            let uid = card.uid;
            table.seat_mut(seat).shop.units.push(card);
            uid
        })
    }

    pub(super) fn play(&mut self, seat: usize, uid: u32, lane: i32, target: Option<u32>) {
        self.act(
            seat,
            BgAction::Play {
                uid,
                lane: Some(lane),
                target,
            },
        );
    }

    pub(super) fn cast(&mut self, seat: usize, id: &str, target: Option<u32>) {
        let uid = self.give(seat, id);
        self.act(
            seat,
            BgAction::Play {
                uid,
                lane: None,
                target,
            },
        );
    }

    pub(super) fn card(&self, seat: usize, uid: u32) -> &BgCard {
        super::rules::card_of(self.seat(seat), uid).expect("the card is there")
    }

    pub(super) fn stats(&self, seat: usize, uid: u32) -> (i32, i32) {
        super::shop::stats_of(&self.content, self.seat(seat), self.card(seat, uid))
    }

    /// BG3's invariant: every copy of every Unit is in the pool or in a card a seat holds, and no more.
    pub(super) fn whole(&self) {
        assert_whole(&self.state, &self.content);
    }
}

pub(super) fn assert_whole(state: &BgState, content: &BgContent) {
    let mut found = state.pool.clone();
    for card in state.seats.iter().flat_map(BgSeat::cards) {
        assert!(card.copies >= 0);
        match found.get_mut(&card.id) {
            Some(copies) => *copies += card.copies,
            None => assert_eq!(card.copies, 0, "{} holds copies of no pool", card.id),
        }
    }
    for (id, copies) in found {
        let tier = content.units[&id].tier;
        assert_eq!(
            copies,
            BG_POOL_COPIES[tier as usize - 1],
            "copies of {id} in round {}",
            state.round
        );
    }
    assert!(state.pool.values().all(|left| *left >= 0));
}
