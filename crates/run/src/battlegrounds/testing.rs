//! What the mode's tests share: a lobby on the real content, and hands dealt by the test.

use super::content::{BgContent, bg_content};
use super::rules::Table;
use super::{
    BgAction, BgCard, BgEntry, BgPhase, BgSeat, BgSeatSetup, BgSetup, BgState, BgStep, bg_bot_step,
    bg_create, bg_step,
};
use crate::config::{BG_BOT_NOISE, BG_POOL_COPIES};

/// A hero whose power needs an action, so a test's shop holds only what the test put there.
pub(super) const QUIET_HERO: &str = "bg-hero-gary";

/// Five Tier 6 and 5 Units, no two alike, so none of them fuse.
pub(super) const STRONG: [&str; 5] = [
    "bg-siva-2",
    "bg-radiant-saintess",
    "bg-splicing-matrix",
    "bg-krul",
    "bg-twin-tyrant",
];

/// What every test's salt starts with.
pub(super) const SALT: &str = "planted-salt-";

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
                ..BgSeatSetup::default()
            })
            .collect(),
        ..BgSetup::default()
    }
}

/// A lobby of bots with the first round still to come.
pub(super) fn botted(seed: &str, seats: usize) -> Lobby {
    jackioh_cards::register_all();
    let content = bg_content();
    let mut setup = setup(seed, seats);
    for (index, seat) in setup.seats.iter_mut().enumerate() {
        seat.bot = Some(index % BG_BOT_NOISE.len() + 1);
    }
    let state = bg_create(&setup, &content).expect("a lobby");
    Lobby { state, content }
}

/// Entry `count` of a test's log: a salt of its own, as a host's is.
pub(super) fn entry(count: usize, step: BgStep) -> BgEntry {
    BgEntry {
        salt: format!("{SALT}{count}"),
        step,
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

    fn next(&self, step: &BgStep) -> BgEntry {
        entry(self.state.steps as usize, step.clone())
    }

    pub(super) fn step(&mut self, step: &BgStep) {
        self.state = bg_step(&self.state, &self.content, &self.next(step))
            .unwrap_or_else(|error| panic!("{step:?}: {error}"));
        self.whole();
    }

    /// The next step of a lobby of bots, `false` once it is over.
    pub(super) fn bot_step(&mut self) -> bool {
        let step = bg_bot_step(&self.state, &self.content);
        if let Some(step) = &step {
            self.step(step);
        }
        step.is_some()
    }

    pub(super) fn ready(&self) -> BgAction {
        BgAction::Ready {
            round: self.state.round,
            phase: self.state.phase,
        }
    }

    pub(super) fn refresh(&self) -> BgAction {
        BgAction::Refresh {
            round: self.state.round,
        }
    }

    pub(super) fn tier_up(&self, seat: usize) -> BgAction {
        BgAction::TierUp {
            tier: self.seat(seat).tier + 1,
        }
    }

    pub(super) fn power(&self, target: Option<u32>) -> BgAction {
        BgAction::HeroPower {
            round: self.state.round,
            target,
        }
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

    pub(super) fn reach(&mut self, round: i32) {
        while self.state.round < round {
            self.next_shop();
        }
    }

    pub(super) fn act(&mut self, seat: usize, action: BgAction) {
        self.step(&BgStep::Act { seat, action });
    }

    /// Why `action` is refused, the state checked unchanged by construction: `bg_step` takes it by reference.
    pub(super) fn refused(&self, seat: usize, action: BgAction) -> String {
        let entry = self.next(&BgStep::Act { seat, action });
        bg_step(&self.state, &self.content, &entry).expect_err("a refusal")
    }

    pub(super) fn seat(&self, seat: usize) -> &BgSeat {
        &self.state.seats[seat]
    }

    pub(super) fn seat_mut(&mut self, seat: usize) -> &mut BgSeat {
        &mut self.state.seats[seat]
    }

    /// Runs `change` on the lobby as a step would, its streams and all.
    pub(super) fn with<T>(&mut self, change: impl FnOnce(&mut Table<'_>) -> T) -> T {
        let mut table = Table::new(&self.state, &self.content, self.state.steps + 1, SALT);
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
            let card = table.take(seat, id);
            let uid = card.uid;
            table.deal(seat, card);
            uid
        })
    }

    /// Entry `id` straight onto a lane, no Cry run.
    pub(super) fn field(&mut self, seat: usize, id: &str, lane: i32) -> u32 {
        self.with(|table| {
            let card = table.take(seat, id);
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
            let card = table.take(seat, id);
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
        let worn = card.worn.iter().map(|worn| (&worn.id, worn.copies));
        for (id, held) in std::iter::once((&card.id, card.copies)).chain(worn) {
            assert!(held >= 0);
            match found.get_mut(id) {
                Some(copies) => *copies += held,
                None => assert_eq!(held, 0, "{id} holds copies of no pool"),
            }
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
