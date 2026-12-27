//! The Battlegrounds lobby's machine (SPEC §18.1, §18.11; R9256000, R9256001): a `Table` keeps its timers and
//! plays the host, on facts alone.

use jackioh_run::battlegrounds::{BgFight, BgPace, BgPhase, BgState, bg_shop_seconds};
use jackioh_run::config::{BG_AUGMENT_ROUNDS, BG_BOT_NOISE, BG_COMBAT_SECONDS_MAX, BG_HERO_SECONDS};
use jackioh_shared::config::{
    BG_BOT_INTERVAL_MS, BG_PLAYBACK_ATTACK_MS, BG_PLAYBACK_LEAD_MS, BG_TAKEOVER_STRENGTH,
    DISCONNECT_GRACE_SECONDS,
};
use jackioh_shared::host::battlegrounds::{BgFacts, BgHost, BgHostEvent, BgHostOutput, BgSeatFacts};
use jackioh_shared::host::timer::{TimerCommand, TimerKey};
use serde_json::json;

const EPOCH: i64 = 1_700_000_000_000;
const GRACE: i64 = DISCONNECT_GRACE_SECONDS * 1000;

fn seconds(value: i32) -> i64 {
    i64::from(value) * 1000
}

struct Table {
    host: BgHost,
    facts: BgFacts,
    now: i64,
    timers: Vec<(TimerKey, u32, i64)>,
    /// What it was asked for, timers apart.
    asked: Vec<BgHostOutput>,
}

/// Seats dealt to people first, then bots.
fn table(people: usize, bots: usize) -> Table {
    let dealt: Vec<bool> = (0..people + bots).map(|seat| seat < people).collect();
    let facts = BgFacts {
        round: 0,
        phase: BgPhase::Hero,
        pace: BgPace::Normal,
        seats: dealt.iter().map(|person| BgSeatFacts { alive: true, ready: false, bot: !person }).collect(),
        attacks: 0,
    };
    let mut table = Table {
        host: BgHost::new(&dealt, facts.clone()),
        facts,
        now: EPOCH,
        timers: Vec::new(),
        asked: Vec::new(),
    };
    table.feed(BgHostEvent::Arm);
    table
}

impl Table {
    fn feed(&mut self, event: BgHostEvent) {
        for output in self.host.step(event, self.now) {
            match output {
                BgHostOutput::Timer { command: TimerCommand::Set { key, id, at } } => {
                    self.timers.retain(|(held, _, _)| *held != key);
                    self.timers.push((key, id, at));
                }
                BgHostOutput::Timer { command: TimerCommand::Cancel { key, id } } => {
                    self.timers.retain(|(held, held_id, _)| (*held, *held_id) != (key, id));
                }
                other => self.asked.push(other),
            }
        }
    }

    fn told(&mut self, change: impl FnOnce(&mut BgFacts)) {
        change(&mut self.facts);
        self.feed(BgHostEvent::Stepped { facts: self.facts.clone() });
    }

    fn phase(&mut self, round: i32, phase: BgPhase) {
        self.told(|facts| {
            (facts.round, facts.phase) = (round, phase);
            facts.seats.iter_mut().for_each(|seat| seat.ready = false);
        });
    }

    fn ready(&mut self, seat: usize) {
        self.told(|facts| facts.seats[seat].ready = true);
    }

    fn attach(&mut self, seat: usize) {
        self.feed(BgHostEvent::Attached { seat });
    }

    fn leave(&mut self, seat: usize) {
        self.feed(BgHostEvent::Left { seat });
    }

    /// Fires what comes due within `ms`, in order.
    fn wait(&mut self, ms: i64) {
        let until = self.now + ms;
        while let Some(index) = (0..self.timers.len())
            .filter(|index| self.timers[*index].2 <= until)
            .min_by_key(|index| self.timers[*index].2)
        {
            let (key, id, at) = self.timers.remove(index);
            self.now = self.now.max(at);
            self.feed(BgHostEvent::TimerFired { key, id });
        }
        self.now = until;
    }

    fn take(&mut self) -> Vec<BgHostOutput> {
        std::mem::take(&mut self.asked)
    }

    fn ends(&mut self) -> usize {
        self.take().iter().filter(|output| **output == BgHostOutput::EndPhase).count()
    }
}

/// A fight of `attacks` attacks whose sides open with `spells` Spells.
fn fight(attacks: usize, spells: [usize; 2]) -> BgFight {
    let side =
        |count: usize| json!({ "units": [], "opening": vec![json!({ "card": "battlegrounds-059" }); count] });
    let fight = json!({
        "pair": {},
        "input": { "seed": "", "p1": side(spells[0]), "p2": side(spells[1]) },
        "result": {
            "winner": "draw", "end": "wiped", "first": "p1", "attacks": attacks,
            "survivors": { "p1": [], "p2": [] }, "hash": "",
        },
        "damage": 0, "fell": [[], []], "deaths": [0, 0],
    });
    serde_json::from_value(fight).expect("a fight")
}

#[test]
fn r9254000_an_opening_spell_has_an_attacks_time_on_the_clock() {
    for (fights, counted) in [
        (vec![fight(3, [0, 0])], 3),
        (vec![fight(3, [2, 1])], 6),
        (vec![fight(3, [2, 1]), fight(5, [0, 0])], 6),
        (vec![fight(3, [2, 1]), fight(7, [0, 0])], 7),
    ] {
        let state = BgState { fights, ..BgState::default() };
        assert_eq!(BgFacts::of(&state).attacks, counted);
    }
}

#[test]
fn r9256000_each_phase_ends_on_its_clock() {
    let mut table = table(1, 1);
    table.attach(0);
    table.told(|facts| facts.seats[1].ready = true);
    let augment = BG_AUGMENT_ROUNDS[0];
    let long = BG_COMBAT_SECONDS_MAX;
    for (round, phase, attacks, ms) in [
        (0, BgPhase::Hero, 0, seconds(BG_HERO_SECONDS)),
        (1, BgPhase::Shop, 0, seconds(bg_shop_seconds(1, BgPace::Normal))),
        (1, BgPhase::Combat, 0, BG_PLAYBACK_LEAD_MS),
        (2, BgPhase::Shop, 0, seconds(bg_shop_seconds(2, BgPace::Normal))),
        (2, BgPhase::Combat, 9, BG_PLAYBACK_LEAD_MS + 9 * BG_PLAYBACK_ATTACK_MS),
        (augment, BgPhase::Shop, 0, seconds(bg_shop_seconds(augment, BgPace::Normal))),
        (augment, BgPhase::Combat, 1_000, seconds(long)),
    ] {
        if round > 0 {
            table.facts.attacks = attacks;
            table.phase(round, phase);
        }
        assert_eq!(table.host.deadline(), Some(table.now + ms), "{phase:?} {round}");
        assert_eq!(table.ends(), 0, "{phase:?} {round}");
        table.wait(ms - 1);
        assert_eq!(table.ends(), 0, "{phase:?} {round}: a millisecond early");
        table.wait(1);
        assert_eq!(table.ends(), 1, "{phase:?} {round}: on time");
        table.wait(seconds(long));
        table.ready(0);
        assert_eq!(table.ends(), 0, "{phase:?} {round}: asked for once");
    }
    assert!(
        bg_shop_seconds(augment, BgPace::Normal) > bg_shop_seconds(augment - 1, BgPace::Normal) + 5,
        "an augment round's is longer"
    );
    table.phase(augment, BgPhase::Over);
    assert_eq!(table.take(), [BgHostOutput::Clock]);
    assert_eq!((table.host.deadline(), table.timers.len()), (None, 0), "no clock once it is over");
}

#[test]
fn r9258001_the_shop_clock_follows_the_pace() {
    let augment = BG_AUGMENT_ROUNDS[0];
    for pace in [BgPace::Slow, BgPace::Fast] {
        let mut table = table(1, 1);
        table.attach(0);
        table.facts.pace = pace;
        for round in [1, augment] {
            table.phase(round, BgPhase::Shop);
            let ms = seconds(bg_shop_seconds(round, pace));
            assert_ne!(ms, seconds(bg_shop_seconds(round, BgPace::Normal)));
            assert_eq!(table.host.deadline(), Some(table.now + ms), "{pace:?} {round}");
        }
        table.phase(1, BgPhase::Combat);
        assert_eq!(table.host.deadline(), Some(table.now + BG_PLAYBACK_LEAD_MS), "the playback's is its own");
    }
}

#[test]
fn r9256000_a_phase_ends_early_only_when_every_present_person_is_ready() {
    for phase in [BgPhase::Hero, BgPhase::Shop, BgPhase::Combat] {
        let mut table = table(3, 1);
        (0..3).for_each(|seat| table.attach(seat));
        let round = i32::from(phase != BgPhase::Hero);
        table.phase(round, phase);
        table.ready(0);
        table.ready(1);
        assert_eq!(table.ends(), 0, "{phase:?}: one is not ready");
        // The bot is not waited for.
        table.ready(2);
        assert_eq!(table.ends(), 1, "{phase:?}");

        // One in their grace holds it, whatever they had pressed, until they are back.
        table.phase(round + 1, phase);
        (0..3).for_each(|seat| {
            if seat == 2 {
                table.leave(2);
            }
            table.ready(seat);
        });
        assert_eq!(table.ends(), 0, "{phase:?}: one is away");
        table.attach(2);
        assert_eq!(table.ends(), 1, "{phase:?}: back, and ready");

        // Neither a seat a bot took over nor one that is out holds it.
        table.phase(round + 2, phase);
        table.told(|facts| {
            facts.seats[1].bot = true;
            facts.seats[2].alive = false;
        });
        assert_eq!(table.ends(), 0);
        table.ready(0);
        assert_eq!(table.ends(), 1, "{phase:?}: one left to be ready");

        // With every person's seat a bot's, nobody ends it early.
        table.phase(round + 3, phase);
        table.told(|facts| facts.seats.iter_mut().for_each(|seat| (seat.bot, seat.ready) = (true, true)));
        assert_eq!(table.ends(), 0, "{phase:?}: nobody is here");
    }
}

#[test]
fn r9256000_the_bots_act_at_an_interval_until_they_are_ready() {
    let mut table = table(1, 2);
    table.attach(0);
    for (round, phase) in [(0, BgPhase::Hero), (1, BgPhase::Shop)] {
        table.phase(round, phase);
        table.take();
        table.wait(BG_BOT_INTERVAL_MS - 1);
        assert_eq!(table.take(), []);
        table.wait(1);
        assert_eq!(table.take(), [BgHostOutput::Bots]);
        table.ready(1);
        table.wait(BG_BOT_INTERVAL_MS);
        assert_eq!(table.take(), [BgHostOutput::Bots], "one is not done");
        table.ready(2);
        table.wait(BG_BOT_INTERVAL_MS * 2);
        assert_eq!(table.take(), [], "both are");
    }
    table.phase(1, BgPhase::Combat);
    table.take();
    table.wait(BG_BOT_INTERVAL_MS / 2);
    assert!(table.timers.iter().all(|(key, _, _)| *key != TimerKey::BgBots), "a fight asks nothing of a bot");
}

#[test]
fn r9256000_a_lobby_of_dealt_bots_plays_out_at_once() {
    let mut table = table(2, 2);
    table.attach(0);
    table.phase(4, BgPhase::Shop);
    table.take();
    table.told(|facts| facts.seats[0].alive = false);
    assert_eq!(table.take(), [], "a person may come back to seat 1");
    table.told(|facts| facts.seats[1].bot = true);
    assert_eq!(table.take(), [], "taken over, they still may");
    table.told(|facts| facts.seats[1].alive = false);
    assert_eq!(table.take(), [BgHostOutput::PlayOut]);
    table.wait(GRACE * 2);
    assert_eq!(table.take(), [], "asked for once");
}

#[test]
fn r9256001_a_lapsed_grace_hands_the_seat_over_at_the_next_shop() {
    let mut table = table(3, 0);
    // Nobody here yet: each grace runs from the start (R744).
    assert_eq!(table.timers.iter().filter(|(_, _, at)| *at == EPOCH + GRACE).count(), 3);
    table.attach(0);
    table.attach(1);
    table.phase(1, BgPhase::Shop);
    table.take();
    let seat = |seat| BgHostOutput::Seat { seat, bot: Some(BG_TAKEOVER_STRENGTH) };
    table.wait(GRACE);
    assert!(!table.take().contains(&seat(2)), "not in the shop it lapsed in");
    table.phase(1, BgPhase::Combat);
    assert_eq!(table.take(), [BgHostOutput::Clock], "nor in its combat");
    // Seat 1 leaves, and is back inside its grace.
    table.leave(1);
    table.wait(GRACE - 1);
    table.attach(1);
    table.take();
    table.phase(2, BgPhase::Shop);
    assert_eq!(table.take(), [seat(2), BgHostOutput::Clock]);
    // Lapsed, and back before the shop that would have given it away.
    table.leave(1);
    table.wait(GRACE);
    table.attach(1);
    table.take();
    table.phase(3, BgPhase::Shop);
    assert!(!table.take().contains(&seat(1)));
    // One that is out has no seat to give away.
    table.leave(1);
    table.told(|facts| facts.seats[1].alive = false);
    table.wait(GRACE);
    table.take();
    table.phase(4, BgPhase::Shop);
    assert!(!table.take().contains(&seat(1)));
}

#[test]
fn r9256001_a_person_back_has_the_seat_at_once() {
    for phase in [BgPhase::Shop, BgPhase::Combat] {
        let mut table = table(2, 1);
        table.attach(0);
        table.phase(5, phase);
        table.told(|facts| facts.seats[1].bot = true);
        table.take();
        table.attach(1);
        assert_eq!(table.take(), [BgHostOutput::Seat { seat: 1, bot: None }], "{phase:?}");
        table.told(|facts| facts.seats[1].bot = false);
        table.take();
        // Theirs again: they are waited for, and given a grace.
        table.ready(0);
        assert_eq!(table.ends(), 0, "{phase:?}");
        table.leave(1);
        assert!(table.timers.iter().any(|(key, _, _)| *key == TimerKey::BgGrace { seat: 1 }), "{phase:?}");
        // A seat dealt to a bot is nobody's to take.
        table.take();
        table.attach(2);
        assert_eq!(table.take(), [], "{phase:?}");
    }
}

#[test]
fn r9256001_the_bot_that_takes_over_is_of_the_middle_strength() {
    // Strengths count from 1 (R9250001), so as many are weaker as are stronger.
    assert_eq!(BG_TAKEOVER_STRENGTH - 1, BG_BOT_NOISE.len() - BG_TAKEOVER_STRENGTH);
}

#[test]
fn r9256000_a_lobby_that_is_over_asks_for_nothing_more() {
    // Over by the last step of a person: no phase was asked to end. Nobody, a person or a taken-over seat won.
    for winner in [None, Some(false), Some(true)] {
        let mut table = table(2, 0);
        (0..2).for_each(|seat| table.attach(seat));
        table.phase(1, BgPhase::Shop);
        table.take();
        table.told(|facts| {
            facts.phase = BgPhase::Over;
            facts.seats.iter_mut().for_each(|seat| seat.alive = false);
            if let Some(bot) = winner {
                (facts.seats[0].alive, facts.seats[0].bot) = (true, bot);
            }
        });
        assert_eq!(table.take(), [BgHostOutput::Clock]);
        for seat in 0..2 {
            table.leave(seat);
            table.wait(GRACE);
            table.attach(seat);
        }
        assert_eq!((table.take(), table.timers.len()), (vec![], 0), "{winner:?}");
    }
}

#[test]
fn a_stale_timer_does_nothing() {
    let mut table = table(1, 1);
    let (shop, grace) = (TimerKey::BgPhase, TimerKey::BgGrace { seat: 0 });
    let held: Vec<(TimerKey, u32, i64)> = table.timers.clone();
    table.attach(0);
    table.phase(1, BgPhase::Shop);
    table.take();
    for (key, id, _) in held {
        table.feed(BgHostEvent::TimerFired { key, id });
    }
    for key in [shop, grace, TimerKey::BgBots, TimerKey::Turn] {
        table.feed(BgHostEvent::TimerFired { key, id: 9_999 });
    }
    assert_eq!(table.take(), []);
    table.phase(2, BgPhase::Shop);
    assert_eq!(table.take(), [BgHostOutput::Clock], "no grace had lapsed");
    table.feed(BgHostEvent::Stop);
    assert!(table.host.is_stopped() && table.timers.is_empty(), "{:?}", table.timers);
    table.phase(3, BgPhase::Shop);
    assert_eq!(table.take(), []);
}

#[test]
fn a_lobby_kept_as_json_goes_on() {
    let mut table = table(2, 1);
    table.attach(0);
    let json = serde_json::to_string(&table.host).expect("json");
    assert_eq!(serde_json::from_str::<BgHost>(&json).expect("a host"), table.host);
}
