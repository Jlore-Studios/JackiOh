//! The match clock (SPEC §9.5, R79, R268, R744, R776000, R1563006, R4848000), pure. `Sim` plays the host: it
//! keeps the timers the clock asks for and fires them in deadline order.

use jackioh_engine::PlayerId::{self, P1, P2};
use jackioh_engine::config::KY_COMPETITION_SECONDS;
use jackioh_shared::config::{
    DISCONNECT_GRACE_SECONDS, MATCH_CEILING_MINUTES, MATCH_SERVER_ACTION_RETRY_MS, MULLIGAN_CLOCK_SECONDS,
    PROMPT_CLOCK_SECONDS,
};
use jackioh_shared::host::clock::{
    ClockExpiry, ClockView, MatchClock, SequenceClockView, initial_clocks, match_ceiling_at, turn_clock_ms,
};
use jackioh_shared::host::timer::{Fx, TimerCommand, TimerKey};
use serde_json::{Value, json};

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;

const EPOCH: i64 = 1_700_000_000_000;

fn int(value: impl Into<i64>) -> i64 {
    value.into()
}

struct Sim {
    now: i64,
    started_at: i64,
    clock: MatchClock,
    fx: Fx,
    timers: Vec<(TimerKey, u32, i64)>,
    expiries: Vec<ClockExpiry>,
    turn_ms: i64,
    prompt_ms: i64,
    mulligan_ms: i64,
    grace_ms: i64,
    ceiling_ms: i64,
}

impl Sim {
    fn new(started_offset_ms: i64) -> Sim {
        let started_at = EPOCH - started_offset_ms;
        let mut sim = Sim {
            now: EPOCH,
            started_at,
            clock: MatchClock::new(started_at),
            fx: Fx::default(),
            timers: Vec::new(),
            expiries: Vec::new(),
            turn_ms: turn_clock_ms(1),
            prompt_ms: int(PROMPT_CLOCK_SECONDS) * SECOND,
            mulligan_ms: int(MULLIGAN_CLOCK_SECONDS) * SECOND,
            grace_ms: int(DISCONNECT_GRACE_SECONDS) * SECOND,
            ceiling_ms: int(MATCH_CEILING_MINUTES) * MINUTE,
        };
        sim.clock.arm_ceiling(sim.now, &mut sim.fx);
        sim.take_commands();
        sim
    }

    fn take_commands(&mut self) {
        for command in self.fx.take() {
            match command {
                TimerCommand::Set { key, id, at } => {
                    self.timers.retain(|(held, _, _)| *held != key);
                    self.timers.push((key, id, at));
                }
                TimerCommand::Cancel { key, id } => {
                    self.timers.retain(|(held, held_id, _)| !(*held == key && *held_id == id));
                }
            }
        }
    }

    fn sync(&mut self, view: &ClockView) {
        self.clock.sync(view, self.now, &mut self.fx);
        self.take_commands();
    }

    fn start_grace(&mut self, player: PlayerId, deadline: Option<i64>) {
        self.clock.start_grace(player, deadline, self.now, &mut self.fx);
        self.take_commands();
    }

    fn clear_grace(&mut self, player: PlayerId) {
        self.clock.clear_grace(player, &mut self.fx);
        self.take_commands();
    }

    fn retry(&mut self, expiry: ClockExpiry, ms: i64) {
        self.clock.retry(expiry, ms, self.now, &mut self.fx);
        self.take_commands();
    }

    fn stop(&mut self) {
        self.clock.stop(&mut self.fx);
        self.take_commands();
    }

    fn sleep(&mut self, ms: i64) {
        let until = self.now + ms.max(0);
        loop {
            let next = self
                .timers
                .iter()
                .enumerate()
                .filter(|(_, (_, _, at))| *at <= until)
                .min_by_key(|(order, (_, _, at))| (*at, *order))
                .map(|(order, _)| order);
            let Some(order) = next else { break };
            let (key, id, at) = self.timers.remove(order);
            self.now = self.now.max(at);
            if let Some(expiry) = self.clock.fire(key, id) {
                self.expiries.push(expiry);
            }
            self.take_commands();
        }
        self.now = until;
    }

    fn snapshot(&self) -> Value {
        serde_json::to_value(self.clock.snapshot()).expect("MatchClocks serializes")
    }

    fn deadline(&self, key: &str) -> Option<i64> {
        self.snapshot()[key].as_i64()
    }

    fn grace(&self, player: PlayerId) -> Option<i64> {
        self.snapshot()["graceDeadline"][player.as_str()].as_i64()
    }

    fn remaining_for(&self, player: PlayerId) -> Option<i64> {
        self.clock.remaining_for(player, self.now)
    }

    fn graces_reported(&self) -> usize {
        self.expiries.iter().filter(|expiry| matches!(expiry, ClockExpiry::Grace { .. })).count()
    }
}

fn view() -> ClockView {
    ClockView {
        turn: 1,
        active: P1,
        pending_for: None,
        prompt_id: None,
        mulligan_owed: vec![],
        over: false,
        sequence: None,
    }
}

/// R265: setup, with these seats owing.
fn mulligan_window(owed: &[PlayerId]) -> ClockView {
    ClockView { turn: 0, active: P1, mulligan_owed: owed.to_vec(), ..view() }
}

/// A 90 s turn: it outlasts the mulligan, the grace and a question sequence.
fn late() -> ClockView {
    ClockView { turn: 13, ..view() }
}

fn asking_p2(id: &str) -> ClockView {
    ClockView { pending_for: Some(P2), prompt_id: Some(id.to_string()), ..view() }
}

mod match_clock {
    use super::*;

    fn sets(commands: &[TimerCommand]) -> Vec<TimerKey> {
        commands
            .iter()
            .filter_map(|command| match command {
                TimerCommand::Set { key, .. } => Some(*key),
                TimerCommand::Cancel { .. } => None,
            })
            .collect()
    }

    /// R79, R268: a sync that changes nothing asks for no timer the clock already holds.
    #[test]
    fn r79_a_sync_that_changes_nothing_sets_no_timer_again() {
        let mut h = Sim::new(0);
        h.sync(&view());
        h.clock.sync(&view(), h.now + SECOND, &mut h.fx);
        assert!(!sets(&h.fx.take()).contains(&TimerKey::Turn));
        let mut m = Sim::new(0);
        m.sync(&mulligan_window(&[P1, P2]));
        m.clock.sync(&mulligan_window(&[P1, P2]), m.now + SECOND, &mut m.fx);
        assert!(!sets(&m.fx.take()).contains(&TimerKey::Mulligan));
    }

    #[test]
    fn r79_a_stopped_clock_says_so() {
        let mut h = Sim::new(0);
        assert!(!h.clock.is_stopped());
        h.stop();
        assert!(h.clock.is_stopped());
    }

    #[test]
    fn r79_expires_the_turn_clock_after_turn_clock_seconds_and_names_the_active_player() {
        let mut h = Sim::new(0);
        h.sync(&view());

        h.sleep(h.turn_ms - 1);
        assert_eq!(h.expiries, vec![]);

        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P1 }]);
    }

    #[test]
    fn r10197000_the_turn_clock_climbs_45_60_75_90_and_stays_at_90() {
        // Each step's turns, both seats, to the turn cap.
        let turns: [(i32, i64); 16] = [
            (1, 45),
            (2, 45),
            (3, 45),
            (4, 45),
            (5, 60),
            (6, 60),
            (7, 60),
            (8, 60),
            (9, 75),
            (10, 75),
            (11, 75),
            (12, 75),
            (13, 90),
            (14, 90),
            (59, 90),
            (60, 90),
        ];
        for (turn, seconds) in turns {
            let active = if turn % 2 == 1 { P1 } else { P2 };
            let length = seconds * SECOND;
            let mut h = Sim::new(0);
            h.sync(&ClockView { turn, active, ..view() });
            assert_eq!(h.deadline("turnDeadline"), Some(h.now + length), "turn {turn}");
            assert_eq!(h.remaining_for(active), Some(length), "turn {turn}");
            h.sleep(length - 1);
            assert_eq!(h.expiries, vec![], "turn {turn}");
            h.sleep(1);
            assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: active }], "turn {turn}");
        }
    }

    #[test]
    fn r10197000_a_setup_question_runs_on_the_first_step() {
        assert_eq!(turn_clock_ms(0), 45 * SECOND);
        let mut h = Sim::new(0);
        h.sync(&ClockView { turn: 0, active: P1, pending_for: Some(P1), ..view() });
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + 45 * SECOND));
    }

    #[test]
    fn r10197000_a_paused_turn_resumes_with_the_time_it_had_left() {
        for (turn, seconds) in [(5, 60), (13, 90)] {
            let on = ClockView { turn, ..view() };
            let left = (seconds - 20) * SECOND;
            let mut h = Sim::new(0);
            h.sync(&on);
            h.sleep(20 * SECOND);
            h.sync(&ClockView { pending_for: Some(P2), ..on.clone() });
            h.sleep(25 * SECOND);
            h.sync(&on);
            assert_eq!(h.deadline("turnDeadline"), Some(h.now + left), "turn {turn}");
            h.sleep(left - 1);
            assert_eq!(h.expiries, vec![], "turn {turn}");
            h.sleep(1);
            assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P1 }], "turn {turn}");
        }
    }

    #[test]
    fn resets_the_turn_clock_when_the_turn_changes() {
        let mut h = Sim::new(0);
        h.sync(&view());
        h.sleep(h.turn_ms - SECOND);
        assert_eq!(h.expiries, vec![]);

        // R79: the new turn starts from full.
        h.sync(&ClockView { turn: 2, active: P2, ..view() });
        assert_eq!(h.remaining_for(P2), Some(h.turn_ms));
        assert_eq!(h.remaining_for(P1), None);

        h.sleep(h.turn_ms - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P2 }]);
    }

    #[test]
    fn r79_a_prompt_held_by_the_non_active_player_pauses_the_turn_clock_and_only_its_own_clock_expires() {
        let mut h = Sim::new(0);
        h.sync(&view());

        let spent = h.turn_ms - 15 * SECOND;
        h.sleep(spent);
        assert_eq!(h.remaining_for(P1), Some(h.turn_ms - spent));

        h.sync(&ClockView { pending_for: Some(P2), ..view() });
        assert_eq!(h.deadline("turnDeadline"), None);
        assert_eq!(h.deadline("promptDeadline"), Some(h.now + h.prompt_ms));

        h.sleep(h.prompt_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Prompt { player: P2 }]);
        assert_eq!(h.remaining_for(P1), Some(h.turn_ms - spent));

        // R79: when the pause ends the turn clock resumes with the time it had left.
        h.sync(&view());
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + (h.turn_ms - spent)));
        h.sleep(h.turn_ms - spent - 1);
        assert_eq!(h.expiries.len(), 1);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Prompt { player: P2 }, ClockExpiry::Turn { player: P1 }]);
    }

    /// R4848000: a second prompt for the same non-active holder, with no prompt-less sync between, is a new
    /// question with 30 s of its own (implicit-states §13 T8).
    #[test]
    fn r4848000_a_second_prompt_for_the_same_non_active_holder_gets_its_own_30_seconds() {
        let mut h = Sim::new(0);
        h.sync(&view());
        h.sync(&asking_p2("q1"));
        assert_eq!(h.deadline("promptDeadline"), Some(h.now + h.prompt_ms));
        h.sleep(20 * SECOND);
        h.sync(&asking_p2("q2"));
        let second = Some(h.now + h.prompt_ms);
        assert_eq!(h.deadline("promptDeadline"), second);
        assert_eq!(h.deadline("turnDeadline"), None, "R79: the turn clock stays paused");
        h.sleep(h.prompt_ms - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Prompt { player: P2 }]);
        assert_eq!(Some(h.now), second);
    }

    #[test]
    fn r4848000_the_same_prompt_synced_again_keeps_its_deadline() {
        let mut h = Sim::new(0);
        h.sync(&view());
        h.sync(&asking_p2("q1"));
        let first = h.deadline("promptDeadline");
        h.clock.sync(&asking_p2("q1"), h.now + 20 * SECOND, &mut h.fx);
        assert!(!sets(&h.fx.take()).contains(&TimerKey::Prompt));
        assert_eq!(h.deadline("promptDeadline"), first);
    }

    /// R4848000, R776000: an expired prompt clock is re-armed only by the retry; the next prompt gets 30 s.
    #[test]
    fn r4848000_a_spent_prompts_clock_waits_for_the_retry_and_the_next_prompt_gets_a_fresh_one() {
        let mut h = Sim::new(0);
        h.sync(&view());
        h.sync(&asking_p2("q1"));
        h.sleep(h.prompt_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Prompt { player: P2 }]);

        h.sync(&asking_p2("q1"));
        assert_eq!(h.deadline("promptDeadline"), None);
        assert!(!h.timers.iter().any(|(key, _, _)| *key == TimerKey::Prompt));

        let retry_ms = int(MATCH_SERVER_ACTION_RETRY_MS);
        h.retry(ClockExpiry::Prompt { player: P2 }, retry_ms);
        assert_eq!(h.deadline("promptDeadline"), Some(h.now + retry_ms));

        h.sync(&asking_p2("q2"));
        assert_eq!(h.deadline("promptDeadline"), Some(h.now + h.prompt_ms));
        h.sleep(h.prompt_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Prompt { player: P2 }, ClockExpiry::Prompt { player: P2 }]);
    }

    #[test]
    fn does_not_pause_the_turn_clock_for_a_prompt_held_by_the_active_player() {
        let mut h = Sim::new(0);
        // §2.5: the active player's own prompt gets no second, shorter deadline.
        h.sync(&ClockView { pending_for: Some(P1), ..view() });
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + h.turn_ms));
        assert_eq!(h.deadline("promptDeadline"), None);

        h.sleep(h.prompt_ms);
        assert_eq!(h.expiries, vec![]);

        h.sleep(h.turn_ms - h.prompt_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P1 }]);
    }

    #[test]
    fn counts_disconnect_grace_per_player_and_reports_whose_it_was() {
        let mut h = Sim::new(0);
        h.start_grace(P2, None);
        assert_eq!(h.snapshot()["graceDeadline"], json!({ "p1": null, "p2": h.now + h.grace_ms }));

        h.sleep(h.grace_ms - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Grace { player: P2 }]);
        assert_eq!(h.grace(P2), None);
    }

    #[test]
    fn r147_keeps_the_first_deadline_when_a_second_grace_starts_so_a_flapping_socket_cannot_extend_it() {
        let mut h = Sim::new(0);
        h.start_grace(P1, None);
        let deadline = h.grace(P1);
        assert_eq!(deadline, Some(h.now + h.grace_ms));

        h.sleep(h.grace_ms - SECOND);
        h.start_grace(P1, None);
        assert_eq!(h.grace(P1), deadline);
        assert_eq!(h.expiries, vec![]);

        h.sleep(SECOND);
        assert_eq!(h.expiries, vec![ClockExpiry::Grace { player: P1 }]);

        h.start_grace(P1, None);
        assert_eq!(h.grace(P1), Some(h.now + h.grace_ms));
    }

    #[test]
    fn r776000_a_grace_given_a_deadline_ends_then_never_later_than_a_fresh_window_and_at_once_if_past() {
        let mut h = Sim::new(0);

        let stored = h.now + h.grace_ms / 2;
        h.start_grace(P1, Some(stored));
        assert_eq!(h.grace(P1), Some(stored));
        h.sleep(h.grace_ms / 2 - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Grace { player: P1 }]);

        // R147: a later given deadline is held to the fresh window.
        h.start_grace(P2, Some(h.now + h.grace_ms * 2));
        assert_eq!(h.grace(P2), Some(h.now + h.grace_ms));

        h.start_grace(P1, Some(h.now - 1));
        h.sleep(0);
        assert_eq!(h.expiries.last(), Some(&ClockExpiry::Grace { player: P1 }));
        assert_eq!(h.graces_reported(), 2);
    }

    #[test]
    fn cancels_grace_when_the_player_returns_inside_the_window() {
        let mut h = Sim::new(0);
        h.start_grace(P1, None);
        h.sleep(h.grace_ms - SECOND);
        h.clear_grace(P1);
        assert_eq!(h.grace(P1), None);

        h.sleep(h.grace_ms * 2);
        assert_eq!(h.graces_reported(), 0);
    }

    #[test]
    fn keeps_the_turn_clock_running_while_a_player_is_disconnected_9_5() {
        let mut h = Sim::new(0);
        h.sync(&late());
        let deadline = h.deadline("turnDeadline");

        h.start_grace(P2, None);
        // §9.5: the clock keeps running while a player is disconnected.
        assert_eq!(h.deadline("turnDeadline"), deadline);

        h.sleep(turn_clock_ms(13));
        assert_eq!(h.expiries, vec![ClockExpiry::Grace { player: P2 }, ClockExpiry::Turn { player: P1 }]);
        assert!(h.grace_ms < turn_clock_ms(13));
    }

    #[test]
    fn r79_fires_the_ceiling_once_measured_from_started_at() {
        let elapsed = 10 * MINUTE;
        let mut h = Sim::new(elapsed);
        assert_eq!(h.snapshot()["ceilingAt"].as_i64(), Some(match_ceiling_at(h.started_at)));
        assert_eq!(h.snapshot()["ceilingAt"].as_i64(), Some(h.started_at + h.ceiling_ms));

        h.sleep(h.ceiling_ms - elapsed - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Ceiling]);

        h.sleep(h.ceiling_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Ceiling]);
    }

    #[test]
    fn exposes_every_deadline_through_snapshot_and_counts_down_through_remaining_for() {
        let mut h = Sim::new(0);
        assert_eq!(
            h.snapshot(),
            json!({
                "turnDeadline": null,
                "promptDeadline": null,
                "graceDeadline": { "p1": null, "p2": null },
                "ceilingAt": h.started_at + h.ceiling_ms,
            })
        );

        h.sync(&view());
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + h.turn_ms));

        h.sleep(10 * SECOND);
        assert_eq!(h.remaining_for(P1), Some(h.turn_ms - 10 * SECOND));
        assert_eq!(h.remaining_for(P2), None);

        h.start_grace(P1, None);
        h.sync(&ClockView { pending_for: Some(P2), ..view() });
        assert_eq!(
            h.snapshot(),
            json!({
                "turnDeadline": null,
                "promptDeadline": h.now + h.prompt_ms,
                "graceDeadline": { "p1": h.now + h.grace_ms, "p2": null },
                "ceilingAt": h.started_at + h.ceiling_ms,
            })
        );
        assert_eq!(h.remaining_for(P1), Some(h.turn_ms - 10 * SECOND));
        assert_eq!(h.remaining_for(P2), Some(h.prompt_ms));

        h.sleep(SECOND);
        assert_eq!(h.remaining_for(P2), Some(h.prompt_ms - SECOND));
        assert_eq!(h.remaining_for(P1), Some(h.turn_ms - 10 * SECOND));
    }

    #[test]
    fn stops_everything_once_the_match_is_over() {
        let mut h = Sim::new(0);
        h.sync(&view());
        h.start_grace(P1, None);
        h.start_grace(P2, None);
        assert!(h.deadline("turnDeadline").is_some());
        assert!(h.grace(P1).is_some() && h.grace(P2).is_some());

        h.sync(&ClockView { over: true, ..view() });
        assert_eq!(h.deadline("turnDeadline"), None);
        assert_eq!(h.deadline("promptDeadline"), None);
        assert_eq!(h.snapshot()["graceDeadline"], json!({ "p1": null, "p2": null }));
        assert_eq!(h.remaining_for(P1), None);

        h.sync(&ClockView { turn: 2, active: P2, ..view() });
        assert_eq!(h.deadline("turnDeadline"), None);
        h.sleep(60 * MINUTE);
        assert_eq!(h.expiries, vec![]);
    }

    #[test]
    fn stop_cancels_every_timer_and_is_idempotent() {
        let mut h = Sim::new(0);
        h.sync(&ClockView { pending_for: Some(P2), ..view() });
        h.start_grace(P1, None);
        assert!(h.deadline("promptDeadline").is_some());
        assert!(h.grace(P1).is_some());

        h.stop();
        h.stop();
        assert_eq!(h.deadline("turnDeadline"), None);
        assert_eq!(h.deadline("promptDeadline"), None);
        assert_eq!(h.grace(P1), None);
        assert!(h.timers.is_empty(), "every timer was taken back: {:?}", h.timers);
        h.sleep(60 * MINUTE);
        assert_eq!(h.expiries, vec![]);
    }

    #[test]
    fn r268_the_mulligan_clock_runs_one_deadline_for_both_seats_at_once_and_no_turn_clock_runs_under_it() {
        let mut h = Sim::new(0);
        h.sync(&mulligan_window(&[P1, P2]));

        let deadline = h.now + h.mulligan_ms;
        assert_eq!(h.deadline("promptDeadline"), Some(deadline));
        assert_eq!(h.deadline("turnDeadline"), None);
        assert_eq!(h.remaining_for(P1), Some(h.mulligan_ms));
        assert_eq!(h.remaining_for(P2), Some(h.mulligan_ms));

        h.sleep(h.mulligan_ms - 1);
        assert_eq!(h.expiries, vec![]);
        assert_eq!(h.remaining_for(P1), Some(1));
        assert_eq!(h.remaining_for(P2), Some(1));
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Mulligan]);

        h.sync(&mulligan_window(&[P2]));
        h.sleep(h.mulligan_ms * 2);
        assert_eq!(h.expiries, vec![ClockExpiry::Mulligan]);
        assert!(h.now - EPOCH > turn_clock_ms(60), "PREMISE: the window outlasted the longest turn");
    }

    #[test]
    fn r268_one_seat_answering_neither_re_arms_nor_extends_the_mulligan_clock() {
        let mut h = Sim::new(0);
        h.sync(&mulligan_window(&[P1, P2]));
        let deadline = h.deadline("promptDeadline");

        h.sleep(20 * SECOND);
        h.sync(&mulligan_window(&[P1]));
        assert_eq!(h.deadline("promptDeadline"), deadline);
        assert_eq!(h.remaining_for(P1), Some(h.mulligan_ms - 20 * SECOND));
        assert_eq!(h.remaining_for(P2), Some(h.mulligan_ms - 20 * SECOND));

        h.sleep(h.mulligan_ms - 20 * SECOND);
        assert_eq!(h.expiries, vec![ClockExpiry::Mulligan]);
    }

    #[test]
    fn r268_the_window_closing_cancels_the_mulligan_clock_and_turn_1_starts_p1s_turn_clock_from_full() {
        let mut h = Sim::new(0);
        h.sync(&mulligan_window(&[P1, P2]));
        h.sleep(10 * SECOND);
        h.sync(&mulligan_window(&[P2]));

        h.sleep(5 * SECOND);
        h.sync(&ClockView { turn: 1, active: P1, ..view() });
        assert_eq!(h.deadline("promptDeadline"), None);
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + h.turn_ms));
        assert_eq!(h.remaining_for(P1), Some(h.turn_ms));
        assert_eq!(h.remaining_for(P2), None);

        h.sleep(h.turn_ms - 1);
        assert_eq!(h.expiries, vec![]);
        assert!(h.now > EPOCH + h.mulligan_ms, "PREMISE: past the cancelled mulligan deadline");
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P1 }]);
    }

    #[test]
    fn r268_a_cards_question_during_setup_is_still_timed_by_r79_on_either_side_of_the_window() {
        let mut h = Sim::new(0);

        // A cast-on-draw card in p2's opening deal asks p2 before the mulligans (§2.4): R79's clock.
        h.sync(&ClockView { turn: 0, active: P1, pending_for: Some(P2), ..view() });
        assert_eq!(h.deadline("promptDeadline"), Some(h.now + h.prompt_ms));

        h.sleep(5 * SECOND);
        h.sync(&mulligan_window(&[P1, P2]));
        assert_eq!(h.deadline("promptDeadline"), Some(h.now + h.mulligan_ms));
        h.sleep(h.prompt_ms);
        assert_eq!(h.expiries, vec![]);

        h.sync(&ClockView { turn: 0, active: P1, pending_for: Some(P2), ..view() });
        assert_eq!(h.deadline("promptDeadline"), Some(h.now + h.prompt_ms));
        h.sleep(h.prompt_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Prompt { player: P2 }]);
    }

    /// R79, R268: a question a card asks the first seat in setup is the active player's: the turn clock times
    /// it from full and no prompt clock runs (implicit-states §13 T5).
    #[test]
    fn a_setup_question_the_first_seat_holds_is_timed_by_its_turn_clock() {
        let mut h = Sim::new(0);
        h.sync(&ClockView { turn: 0, active: P1, pending_for: Some(P1), ..view() });
        assert_eq!(h.deadline("promptDeadline"), None);
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + h.turn_ms));
        h.sleep(h.turn_ms - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P1 }]);
    }

    #[test]
    fn r268_stop_cancels_a_running_mulligan_clock() {
        let mut h = Sim::new(0);
        h.sync(&mulligan_window(&[P1, P2]));
        h.sync(&ClockView { over: true, ..mulligan_window(&[P1]) });
        assert_eq!(h.deadline("promptDeadline"), None);
        assert_eq!(h.remaining_for(P1), None);
        h.sleep(h.mulligan_ms);
        assert_eq!(h.expiries, vec![]);
    }

    #[test]
    fn gives_a_fresh_match_row_only_the_ceiling_9_5() {
        let h = Sim::new(0);
        assert_eq!(
            serde_json::to_value(initial_clocks(h.started_at)).expect("MatchClocks serializes"),
            json!({
                "turnDeadline": null,
                "promptDeadline": null,
                "graceDeadline": { "p1": null, "p2": null },
                "ceilingAt": h.started_at + h.ceiling_ms,
            })
        );
    }

    #[test]
    fn r776000_a_retry_runs_an_expired_turn_clock_out_once_more_and_a_new_turn_cancels_it() {
        let retry_ms = int(MATCH_SERVER_ACTION_RETRY_MS);
        let mut h = Sim::new(0);
        h.sync(&view());
        h.sleep(h.turn_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P1 }]);

        h.retry(ClockExpiry::Turn { player: P1 }, retry_ms);
        h.retry(ClockExpiry::Turn { player: P1 }, retry_ms);
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + retry_ms));
        h.sleep(retry_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Turn { player: P1 }; 2]);

        h.sleep(h.turn_ms);
        assert_eq!(h.expiries.len(), 2);

        h.retry(ClockExpiry::Turn { player: P1 }, retry_ms);
        h.sync(&ClockView { turn: 2, active: P2, ..view() });
        h.sleep(retry_ms);
        assert_eq!(h.expiries.len(), 2);
        assert_eq!(h.deadline("turnDeadline"), Some(h.now + h.turn_ms - retry_ms));
    }

    #[test]
    fn r776000_a_retry_runs_an_expired_grace_out_once_more_and_the_player_returning_cancels_it() {
        let retry_ms = int(MATCH_SERVER_ACTION_RETRY_MS);
        let mut h = Sim::new(0);
        h.start_grace(P1, None);
        h.sleep(h.grace_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Grace { player: P1 }]);

        h.retry(ClockExpiry::Grace { player: P1 }, retry_ms);
        assert_eq!(h.grace(P1), Some(h.now + retry_ms));
        // R147: a countdown already running is kept.
        h.retry(ClockExpiry::Grace { player: P1 }, retry_ms * 2);
        assert_eq!(h.grace(P1), Some(h.now + retry_ms));
        h.sleep(retry_ms);
        assert_eq!(h.expiries, vec![ClockExpiry::Grace { player: P1 }; 2]);

        h.retry(ClockExpiry::Grace { player: P1 }, retry_ms);
        h.clear_grace(P1);
        assert_eq!(h.grace(P1), None);
        h.sleep(retry_ms);
        assert_eq!(h.expiries.len(), 2);
    }

    #[test]
    fn r776000_a_retried_prompt_mulligan_or_ceiling_clock_runs_out_once_more() {
        let retry_ms = int(MATCH_SERVER_ACTION_RETRY_MS);

        let mut prompt = Sim::new(0);
        prompt.sync(&ClockView { pending_for: Some(P2), ..view() });
        prompt.sleep(prompt.prompt_ms);
        assert_eq!(prompt.expiries, vec![ClockExpiry::Prompt { player: P2 }]);
        prompt.retry(ClockExpiry::Prompt { player: P2 }, retry_ms);
        prompt.sleep(retry_ms);
        assert_eq!(prompt.expiries, vec![ClockExpiry::Prompt { player: P2 }; 2]);
        prompt.stop();

        let mut mulligan = Sim::new(0);
        mulligan.sync(&mulligan_window(&[P1, P2]));
        mulligan.sleep(mulligan.mulligan_ms);
        assert_eq!(mulligan.expiries, vec![ClockExpiry::Mulligan]);
        mulligan.retry(ClockExpiry::Mulligan, retry_ms);
        mulligan.sleep(retry_ms);
        assert_eq!(mulligan.expiries, vec![ClockExpiry::Mulligan; 2]);
        mulligan.retry(ClockExpiry::Mulligan, retry_ms);
        mulligan.sync(&view());
        mulligan.sleep(retry_ms);
        assert_eq!(mulligan.expiries.len(), 2);
        mulligan.stop();

        let mut ceiling = Sim::new(int(MATCH_CEILING_MINUTES) * MINUTE - SECOND);
        ceiling.sleep(SECOND);
        assert_eq!(ceiling.expiries, vec![ClockExpiry::Ceiling]);
        ceiling.retry(ClockExpiry::Ceiling, retry_ms);
        ceiling.sleep(retry_ms);
        assert_eq!(ceiling.expiries, vec![ClockExpiry::Ceiling; 2]);
        ceiling.stop();
    }

    #[test]
    fn a_stale_timer_reports_nothing() {
        let mut h = Sim::new(0);
        h.sync(&view());
        let (key, id, _) = *h.timers.iter().find(|(key, _, _)| *key == TimerKey::Turn).expect("armed");
        h.sync(&ClockView { turn: 2, active: P2, ..view() });
        assert_eq!(h.clock.fire(key, id), None);
        assert_eq!(h.clock.fire(TimerKey::Turn, id + 1000), None);
    }
}

mod r389_the_match_ceiling_doubled_with_the_turn_cap_patch_v0_2_0_b4_3 {
    use super::*;

    /// B4.3, R389: the engine's turn cap.
    const PLAYER_TURNS_AT_CAP: i32 = 60;

    #[test]
    fn r389_the_hard_ceiling_is_120_minutes_and_the_server_runs_with_it() {
        assert_eq!(int(MATCH_CEILING_MINUTES), 120);
        assert_eq!(match_ceiling_at(0), int(MATCH_CEILING_MINUTES) * MINUTE);
    }

    #[test]
    fn r389_a_game_that_plays_every_turn_to_the_cap_at_a_full_turn_clock_ends_on_the_cap_not_the_ceiling() {
        let longest_game_ms: i64 = (1..=PLAYER_TURNS_AT_CAP).map(turn_clock_ms).sum();
        assert_eq!(longest_game_ms, 84 * MINUTE);
        assert!(longest_game_ms < int(MATCH_CEILING_MINUTES) * MINUTE);
        assert!(longest_game_ms > 60 * MINUTE);
    }

    #[test]
    fn r389_the_clock_arms_the_ceiling_at_the_configured_minutes_from_the_matchs_start() {
        let started_at = 5 * SECOND;
        assert_eq!(match_ceiling_at(started_at), started_at + int(MATCH_CEILING_MINUTES) * MINUTE);
    }
}

/// R1563006: Meditative+ #20 KY's Competition's sequence clock.
mod r1563006_the_question_sequence_clock {
    use super::*;

    /// p1's turn with a question of a sequence open for p1.
    fn asking(streak: i32, prompt_id: &str) -> ClockView {
        ClockView {
            pending_for: Some(P1),
            sequence: Some(SequenceClockView { player: P1, streak, prompt_id: prompt_id.to_string() }),
            ..late()
        }
    }

    fn sequence_ms() -> i64 {
        int(KY_COMPETITION_SECONDS) * SECOND
    }

    #[test]
    fn r1563006_a_sequence_runs_out_60_seconds_after_its_first_question_whatever_it_answered_since() {
        let mut h = Sim::new(0);
        h.sync(&asking(0, "q1"));
        h.sleep(20 * SECOND);
        h.sync(&asking(1, "q2"));
        h.sleep(20 * SECOND);
        h.sync(&asking(2, "q3"));
        h.sleep(sequence_ms() - 40 * SECOND - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Sequence { player: P1 }]);
    }

    #[test]
    fn r1563006_a_sequence_that_ends_clears_its_clock_and_a_new_one_starts_from_full() {
        let mut h = Sim::new(0);
        h.sync(&asking(0, "q1"));
        h.sleep(50 * SECOND);
        h.sync(&late());
        h.sleep(20 * SECOND);
        assert_eq!(h.expiries, vec![]);
        h.sync(&ClockView { turn: 15, ..asking(0, "q9") });
        h.sleep(sequence_ms() - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Sequence { player: P1 }]);
    }

    #[test]
    fn r1563006_it_runs_beside_the_turn_clock_never_instead_of_it() {
        let mut h = Sim::new(0);
        h.sync(&asking(0, "q1"));
        assert_eq!(h.remaining_for(P1), Some(turn_clock_ms(13)));
        h.sleep(sequence_ms());
        assert_eq!(h.expiries, vec![ClockExpiry::Sequence { player: P1 }]);
        h.sleep(turn_clock_ms(13) - sequence_ms());
        assert_eq!(h.expiries, vec![ClockExpiry::Sequence { player: P1 }, ClockExpiry::Turn { player: P1 }]);
    }

    /// R1563006: a repeated first question keeps its window; a new sequence's, with no gap sync, opens one.
    #[test]
    fn r1563006_the_same_first_question_keeps_its_window_and_a_new_one_opens_another() {
        let mut h = Sim::new(0);
        h.sync(&asking(0, "q1"));
        h.sleep(20 * SECOND);
        h.sync(&asking(0, "q1"));
        h.sleep(sequence_ms() - 20 * SECOND);
        assert_eq!(h.expiries, vec![ClockExpiry::Sequence { player: P1 }]);

        let mut h = Sim::new(0);
        h.sync(&asking(0, "q1"));
        h.sleep(10 * SECOND);
        h.sync(&asking(0, "q9"));
        h.sleep(sequence_ms() - 10 * SECOND);
        assert_eq!(h.expiries, vec![]);
        h.sleep(10 * SECOND);
        assert_eq!(h.expiries, vec![ClockExpiry::Sequence { player: P1 }]);
        assert!(h.now < EPOCH + turn_clock_ms(13), "PREMISE: the turn clock has not run out");
    }

    /// R1563006: a question met mid-sequence with no window open opens a full one (implicit-states §13 T15).
    #[test]
    fn a_question_met_mid_sequence_with_no_window_opens_a_full_one() {
        let mut h = Sim::new(0);
        h.sync(&asking(2, "q3"));
        h.sleep(sequence_ms() - 1);
        assert_eq!(h.expiries, vec![]);
        h.sleep(1);
        assert_eq!(h.expiries, vec![ClockExpiry::Sequence { player: P1 }]);
    }

    /// R776000, R1563006: a retry re-arms a sequence's window only while one is open.
    #[test]
    fn r776000_a_sequence_retry_re_arms_only_an_open_window() {
        let mut h = Sim::new(0);
        h.sync(&asking(0, "q1"));
        h.sync(&view());
        h.retry(ClockExpiry::Sequence { player: P1 }, int(MATCH_SERVER_ACTION_RETRY_MS));
        assert!(h.timers.iter().all(|(key, _, _)| *key != TimerKey::Sequence));
    }

    #[test]
    fn r1563006_the_expiry_is_named_sequence() {
        assert_eq!(ClockExpiry::Sequence { player: P2 }.kind(), "sequence");
        assert_eq!(KY_COMPETITION_SECONDS, 60);
    }
}

/// R776000: a retry re-arms only the clock that ran out, for the seat it ran out for.
mod r776000_retries {
    use super::*;

    fn retry_ms() -> i64 {
        int(MATCH_SERVER_ACTION_RETRY_MS)
    }

    /// A retry for a seat whose turn or prompt it is not, or a closed mulligan window, re-arms nothing.
    #[test]
    fn r776000_a_retry_for_another_seat_or_a_closed_window_re_arms_nothing() {
        let mut turn = Sim::new(0);
        turn.sync(&view());
        turn.sleep(turn.turn_ms);
        turn.retry(ClockExpiry::Turn { player: P2 }, retry_ms());
        assert_eq!(turn.deadline("turnDeadline"), None);

        let mut prompt = Sim::new(0);
        prompt.sync(&ClockView { pending_for: Some(P2), ..view() });
        prompt.sleep(prompt.prompt_ms);
        prompt.retry(ClockExpiry::Prompt { player: P1 }, retry_ms());
        assert_eq!(prompt.deadline("promptDeadline"), None);

        let mut window = Sim::new(0);
        window.sync(&mulligan_window(&[P1, P2]));
        window.sleep(window.mulligan_ms);
        window.sync(&view());
        window.retry(ClockExpiry::Mulligan, retry_ms());
        assert!(window.timers.iter().all(|(key, _, _)| *key != TimerKey::Mulligan));
    }

    #[test]
    fn r268_a_mulligan_retry_sets_the_windows_deadline() {
        let mut window = Sim::new(0);
        window.sync(&mulligan_window(&[P1, P2]));
        window.sleep(window.mulligan_ms);
        window.retry(ClockExpiry::Mulligan, retry_ms());
        assert_eq!(window.deadline("promptDeadline"), Some(window.now + retry_ms()));
    }

    #[test]
    fn the_clock_owns_its_own_timers_only() {
        assert!(MatchClock::owns(TimerKey::Turn));
        assert!(MatchClock::owns(TimerKey::Grace { player: P1 }));
        assert!(!MatchClock::owns(TimerKey::BotRetry));
    }
}
