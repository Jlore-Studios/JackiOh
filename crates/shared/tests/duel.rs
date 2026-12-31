//! The 1v1 match host's machine (#3101; SPEC §9.2, §9.3, §9.5, R79, R265, R268, R638, R672, R738, R744,
//! R776000, R1253000, R1452, R639000, R4848000) on the real catalog, a `Table` standing in for a host.

use jackioh_ai::{AiDeckOptions, build_ai_deck};
use jackioh_engine::PlayerId::{self, P1, P2};
use jackioh_engine::config::COIN_DEF_ID;
use jackioh_engine::{
    Action, ActionBody, ActionType, Aim, AimEnd, DECK_SIZE, EmoteId, GameOverReason, GameState, PerPlayer,
    PlayerView, Rng, Winner,
};
use jackioh_shared::bots::decide::BotChoice;
use jackioh_shared::bots::signals::{aim_lead_ms, idles_turn, rematch_plan};
use jackioh_shared::config::{
    AI_EMOTE, AIM_RELAY_INTERVAL_MS, BOT_MIN_ACTION_GAP_MS, BOT_REMATCH_FIT, BOT_THINK_MAX_MS,
    BOT_THINK_MIN_MS, BOT_TIMEOUT_FIT, BOT_WRITE_RETRY_MS, DISCONNECT_GRACE_SECONDS, MATCH_CEILING_MINUTES,
    MATCH_SERVER_ACTION_RETRY_MS, MULLIGAN_CLOCK_SECONDS, PersonaName, STAKE_NORMAL,
};
use jackioh_shared::host::bot::BotSeat;
use jackioh_shared::host::clock::{ClockExpiry, MatchClocks, initial_clocks, turn_clock_ms};
use jackioh_shared::host::timer::{TimerCommand, TimerKey};
use jackioh_shared::host::{
    ActionAnswer, ActionBy, DecideRequest, DuelEvent, DuelHost, DuelOutput, DuelSetup, GreetingPart,
    HostNote, LetGo, LogOutcome, RecordRequest, SeatMessage,
};

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const EPOCH: i64 = 1_700_000_000_000;

fn mulligan_ms() -> i64 {
    MULLIGAN_CLOCK_SECONDS * SECOND
}

fn grace_ms() -> i64 {
    DISCONNECT_GRACE_SECONDS * SECOND
}

fn opening(seed: &str) -> GameState {
    jackioh_cards::register_all();
    let deck = |salt: &str| {
        build_ai_deck(
            &mut Rng::new(&format!("{seed}:{salt}"), 0),
            DECK_SIZE,
            &AiDeckOptions { banned: Some(vec![]), gated_sets: Some(vec![]), ..AiDeckOptions::default() },
        )
    };
    let options = serde_json::from_value(serde_json::json!({
        "seed": seed,
        "decks": [deck("a"), deck("b")],
    }))
    .expect("create options");
    let created = jackioh_engine::create_game(&options);
    let begun = jackioh_engine::begin_game(&created);
    assert!(begun.error.is_none(), "{:?}", begun.error);
    begun.state
}

fn setup(game: GameState) -> DuelSetup {
    DuelSetup {
        match_id: "match-1".to_string(),
        seed: "seed-host".to_string(),
        created_at: EPOCH,
        game,
        ranked: false,
        series_game: false,
        finished: false,
        next_seq: 1,
        acked: Vec::new(),
        clocks: initial_clocks(EPOCH),
        bots: PerPlayer::new(None, None),
        bot_moved_turn: PerPlayer::new(None, None),
        automated: PerPlayer::new(false, false),
    }
}

struct Table {
    host: DuelHost,
    now: i64,
    timers: Vec<(TimerKey, u32, i64)>,
    log: Vec<(i64, Action)>,
    sent: PerPlayer<Vec<SeatMessage>>,
    pushed: Vec<PerPlayer<Option<Box<PlayerView>>>>,
    persisted: Vec<MatchClocks>,
    answers: Vec<(String, ActionAnswer)>,
    records: Vec<RecordRequest>,
    decides: Vec<DecideRequest>,
    emotes: Vec<(PlayerId, EmoteId)>,
    offers: Vec<(PlayerId, i32, bool)>,
    notes: Vec<HostNote>,
    refused: Vec<PlayerId>,
    greetings: Vec<(PlayerId, GreetingPart)>,
    let_go: Vec<LetGo>,
    ceiling_draws: usize,
    voids: usize,
    /// R3213000: how many times who is here changed with no socket arriving or leaving.
    presence_changes: usize,
    failing_appends: usize,
    /// Each applied action's nonce and the time its row was stamped with.
    applied: Vec<(String, i64)>,
    /// While set, a row the host asks for is neither written nor answered: the test feeds its `Logged`.
    holding_appends: bool,
}

impl Table {
    fn new(setup: DuelSetup) -> Table {
        let (host, outputs) = DuelHost::new(setup, EPOCH);
        let mut table = Table::of(host);
        table.run(outputs);
        table
    }

    fn armed(setup: DuelSetup) -> Table {
        let mut table = Table::new(setup);
        table.feed(DuelEvent::Arm);
        table
    }

    fn past_the_mulligans(setup: DuelSetup) -> Table {
        let mut table = Table::new(setup);
        table.arm_past_the_mulligans();
        table
    }

    fn arm_past_the_mulligans(&mut self) {
        self.feed(DuelEvent::Arm);
        self.through_the_mulligans();
    }

    fn connect_both(&mut self) {
        self.connect(P1);
        self.connect(P2);
    }

    fn of(host: DuelHost) -> Table {
        Table {
            host,
            now: EPOCH,
            timers: Vec::new(),
            log: Vec::new(),
            sent: PerPlayer::new(Vec::new(), Vec::new()),
            pushed: Vec::new(),
            persisted: Vec::new(),
            answers: Vec::new(),
            records: Vec::new(),
            decides: Vec::new(),
            emotes: Vec::new(),
            offers: Vec::new(),
            notes: Vec::new(),
            refused: Vec::new(),
            greetings: Vec::new(),
            let_go: Vec::new(),
            ceiling_draws: 0,
            voids: 0,
            presence_changes: 0,
            failing_appends: 0,
            applied: Vec::new(),
            holding_appends: false,
        }
    }

    fn feed(&mut self, event: DuelEvent) {
        let outputs = self.host.step(event, self.now);
        self.run(outputs);
    }

    fn run(&mut self, outputs: Vec<DuelOutput>) {
        for output in outputs {
            match output {
                DuelOutput::Timer { command } => match command {
                    TimerCommand::Set { key, id, at } => {
                        self.timers.retain(|(held, _, _)| *held != key);
                        self.timers.push((key, id, at));
                    }
                    TimerCommand::Cancel { key, id } => {
                        self.timers.retain(|(held, held_id, _)| !(*held == key && *held_id == id));
                    }
                },
                DuelOutput::Send { home, message } => match home {
                    P1 => self.sent.p1.push(message),
                    P2 => self.sent.p2.push(message),
                },
                DuelOutput::PersistClocks { clocks } => self.persisted.push(clocks),
                DuelOutput::Append { .. } if self.holding_appends => {}
                DuelOutput::Append { seq, action, .. } => {
                    let outcome = if self.failing_appends > 0 {
                        self.failing_appends -= 1;
                        LogOutcome::Failed
                    } else {
                        self.log.push((seq, action));
                        LogOutcome::Written
                    };
                    self.feed(DuelEvent::Logged { outcome });
                }
                DuelOutput::Answer { nonce, answer } => self.answers.push((nonce, answer)),
                DuelOutput::Greeting { home, part } => self.greetings.push((home, part)),
                DuelOutput::Refused { home } => self.refused.push(home),
                DuelOutput::Decide { request } => self.decides.push(request),
                DuelOutput::BotEmote { home, emote } => self.emotes.push((home, emote)),
                DuelOutput::Record { request } => {
                    self.records.push(request);
                    self.feed(DuelEvent::ResultRecorded);
                }
                DuelOutput::Voided { .. } => self.voids += 1,
                DuelOutput::CeilingDraw { .. } => self.ceiling_draws += 1,
                DuelOutput::OfferRematch { home, stakes, reply } => self.offers.push((home, stakes, reply)),
                DuelOutput::PresenceChanged => self.presence_changes += 1,
                DuelOutput::LetGo { reason } => self.let_go.push(reason),
                DuelOutput::Note { note } => self.notes.push(note),
                DuelOutput::Applied { action, at, .. } => self.applied.push((action.nonce, at)),
                DuelOutput::Panicked { .. }
                | DuelOutput::SeatsSwapped { .. }
                | DuelOutput::Changed { .. } => {}
                DuelOutput::Pushed { views, .. } => self.pushed.push(views),
            }
        }
    }

    /// Lets `ms` pass: every timer due by then comes due, in deadline order.
    fn sleep(&mut self, ms: i64) {
        let until = self.now + ms;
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
            self.feed(DuelEvent::TimerFired { key, id });
        }
        self.now = until;
    }

    fn connect(&mut self, home: PlayerId) {
        self.feed(DuelEvent::Connected { home });
        self.feed(DuelEvent::Attached { home });
    }

    fn act(&mut self, home: PlayerId, nonce: &str, body: ActionBody) -> ActionAnswer {
        self.feed(DuelEvent::Action { by: ActionBy::Home { home }, nonce: nonce.to_string(), body });
        self.answer(nonce)
    }

    fn answer(&self, nonce: &str) -> ActionAnswer {
        self.answers
            .iter()
            .rev()
            .find(|(answered, _)| answered == nonce)
            .map(|(_, answer)| answer.clone())
            .unwrap_or_else(|| panic!("no answer for {nonce}: {:?}", self.answers))
    }

    fn timer(&self, key: TimerKey) -> Option<i64> {
        self.timers.iter().find(|(held, _, _)| *held == key).map(|(_, _, at)| *at)
    }

    fn nonces(&self) -> Vec<String> {
        self.log.iter().map(|(_, action)| action.nonce.clone()).collect()
    }

    fn keep_hand(&self, player: PlayerId) -> ActionBody {
        self.host
            .legal(player)
            .into_iter()
            .filter_map(|body| match &body {
                ActionBody::Mulligan { keep } => Some((keep.len(), body)),
                _ => None,
            })
            .max_by_key(|(kept, _)| *kept)
            .map(|(_, body)| body)
            .expect("a mulligan is legal")
    }

    fn through_the_mulligans(&mut self) {
        for (n, player) in [P1, P2].into_iter().enumerate() {
            let body = self.keep_hand(player);
            let answer = self.act(player, &format!("m-{n}"), body);
            assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        }
        let game = self.host.game();
        assert!(
            game.turn >= 1 && game.pending.is_none(),
            "pending {:?} nonces {:?}",
            game.pending.as_ref().map(|pending| pending.player_id),
            self.nonces()
        );
    }

    /// Ends turns, each seat its own, until player-turn `turn` is under way.
    fn end_turns_until(&mut self, turn: i32) {
        while self.host.game().turn < turn {
            let home = self.active();
            let nonce = format!("end-turn-{}", self.host.game().turn);
            let answer = self.act(home, &nonce, ActionBody::EndTurn);
            assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        }
        assert_eq!(self.host.game().turn, turn);
    }

    /// The seat whose turn it is (who goes first is the engine's to say).
    fn active(&self) -> PlayerId {
        self.host.game().active
    }

    fn clocks_p2_grace(&self) -> Option<i64> {
        self.host.clocks().grace_deadline.p2
    }
}

mod the_opening {
    use super::*;

    #[test]
    fn r79_a_new_host_arms_the_ceiling_and_the_mulligan_clock_at_once() {
        let (host, outputs) = DuelHost::new(setup(opening("open-1")), EPOCH);
        let timers: Vec<TimerCommand> = outputs.iter().filter_map(DuelOutput::timer).collect();
        assert!(
            timers.iter().any(|command| matches!(
                command,
                TimerCommand::Set { key: TimerKey::Ceiling, at, .. } if *at == EPOCH + MATCH_CEILING_MINUTES * MINUTE
            )),
            "{timers:?}"
        );
        // R268: setup is nobody's turn, so one mulligan deadline runs for both seats.
        assert!(
            timers.iter().any(|command| matches!(
                command,
                TimerCommand::Set { key: TimerKey::Mulligan, at, .. } if *at == EPOCH + mulligan_ms()
            )),
            "{timers:?}"
        );
        assert!(
            !timers.iter().any(|command| matches!(command, TimerCommand::Set { key: TimerKey::Turn, .. }))
        );
        assert_eq!(host.clocks().prompt_deadline, Some(EPOCH + mulligan_ms()));
        assert_eq!(host.remaining_for(P1, EPOCH), Some(mulligan_ms()));
        assert_eq!(host.remaining_for(P2, EPOCH), Some(mulligan_ms()));
    }

    #[test]
    fn r268_the_clock_running_out_times_out_every_seat_still_owing_in_seat_order_and_turn_1_starts() {
        let mut table = Table::armed(setup(opening("open-2")));
        table.sleep(mulligan_ms() - 1);
        assert_eq!(table.log.len(), 0);
        table.sleep(1);
        // One `timeout` per seat, under the server's nonces (R270).
        assert_eq!(table.nonces(), vec!["srv-mulligan-1", "srv-mulligan-2"]);
        assert_eq!(table.log[0].1.player_id, P1);
        assert_eq!(table.log[1].1.player_id, P2);
        assert!(table.log.iter().all(|(_, action)| action.body == ActionBody::Timeout));
        assert!(table.host.game().turn >= 1);
        let first = table.active();
        assert_eq!(table.host.remaining_for(first, table.now), Some(turn_clock_ms(1)));
        assert_eq!(table.host.remaining_for(first.opponent(), table.now), None);
        assert!(table.timer(TimerKey::Mulligan).is_none());
    }

    #[test]
    fn r268_a_seat_that_answered_is_not_timed_out_and_its_answer_does_not_move_the_deadline() {
        let mut table = Table::new(setup(opening("open-3")));
        table.connect_both();
        table.feed(DuelEvent::Arm);
        let deadline = table.host.clocks().prompt_deadline;
        table.sleep(20 * SECOND);
        let keep = table.keep_hand(P1);
        assert!(matches!(table.act(P1, "mine", keep), ActionAnswer::Ack { seq: 1 }));
        assert_eq!(table.host.clocks().prompt_deadline, deadline);
        table.sleep(mulligan_ms() - 20 * SECOND);
        assert_eq!(table.nonces(), vec!["mine", "srv-mulligan-2"]);
        assert_eq!(table.log[1].1.player_id, P2);
    }

    #[test]
    fn r265_r266_each_seat_is_told_which_mulligan_it_owes_and_neither_names_the_sealed_answer() {
        let mut table = Table::new(setup(opening("open-4")));
        table.connect_both();
        table.feed(DuelEvent::Arm);
        let keep = table.keep_hand(P1);
        table.act(P1, "p1-keeps", keep);
        // The answering seat learns the other still owes; no frame carries the sealed answer.
        let prompts: Vec<&SeatMessage> = table
            .sent
            .p1
            .iter()
            .filter(|message| {
                matches!(message, SeatMessage::PromptForYou { .. } | SeatMessage::PromptForOpponent { .. })
            })
            .collect();
        assert!(
            prompts
                .iter()
                .any(|message| matches!(message, SeatMessage::PromptForOpponent { pending_for: P2, .. })),
            "{prompts:?}"
        );
        for message in table.sent.p1.iter().chain(table.sent.p2.iter()) {
            if let SeatMessage::View { view, .. } = message {
                let json = serde_json::to_string(view).expect("view");
                assert!(!json.contains("p1-keeps"));
            }
        }
    }
    /// R79, R268: a host rebuilt for an earlier match arms the ceiling for what is left and the mulligan
    /// clock afresh; the ceiling's draw comes first, under the server's nonce (implicit-states §13 T18).
    #[test]
    fn r79_r268_a_rebuilt_host_arms_the_ceiling_left_and_the_mulligans_afresh_and_the_ceiling_draws() {
        let created_at = EPOCH - MATCH_CEILING_MINUTES * MINUTE + 30 * SECOND;
        let mut rebuilt = setup(opening("open-5"));
        rebuilt.created_at = created_at;
        rebuilt.clocks = initial_clocks(created_at);
        let mut table = Table::new(rebuilt);
        assert_eq!(table.timer(TimerKey::Ceiling), Some(EPOCH + 30 * SECOND));
        assert_eq!(table.timer(TimerKey::Mulligan), Some(EPOCH + mulligan_ms()));
        table.feed(DuelEvent::Arm);
        table.sleep(30 * SECOND - 1);
        assert!(table.log.is_empty(), "{:?}", table.nonces());
        table.sleep(1);
        assert_eq!(table.nonces(), vec!["srv-ceiling-1"]);
        assert_eq!(table.log[0].1.body, ActionBody::CeilingReached);
        assert_eq!(table.records.len(), 1, "{:?}", table.notes);
        assert_eq!(table.records[0].outcome.winner, Winner::Draw);
        assert_eq!(table.records[0].outcome.reason, GameOverReason::MatchCeiling);
    }
}

mod the_turn_clock {
    use super::*;

    #[test]
    fn r79_the_active_players_clock_running_out_logs_a_timeout_under_a_server_nonce() {
        let mut table = Table::past_the_mulligans(setup(opening("turn-1")));
        let before = table.log.len();
        let next_seq = table.host.next_seq();
        let first = table.active();
        table.sleep(turn_clock_ms(1));
        assert_eq!(table.log.len(), before + 1, "{:?}", table.nonces());
        let (seq, action) = table.log.last().expect("a row");
        assert_eq!(action.body, ActionBody::Timeout);
        assert_eq!(action.player_id, first);
        assert_eq!(action.nonce, format!("srv-turn-{next_seq}"));
        assert_eq!(*seq, next_seq);
        assert_eq!(table.active(), first.opponent());
        assert_eq!(table.host.remaining_for(first.opponent(), table.now), Some(turn_clock_ms(2)));
        assert!(table.notes.iter().any(|note| matches!(
            note,
            HostNote::ClockExpired { kind, player } if kind == "turn" && *player == first
        )));
    }

    #[test]
    fn r776000_a_row_the_log_would_not_take_runs_the_clock_out_again_and_the_same_nonce_is_retried() {
        let mut table = Table::past_the_mulligans(setup(opening("turn-2")));
        let before = table.log.len();
        let next_seq = table.host.next_seq();
        let first = table.active();
        table.failing_appends = 1;
        table.sleep(turn_clock_ms(1));
        assert_eq!(table.log.len(), before);
        assert_eq!(table.host.next_seq(), next_seq, "the state did not move over a row the log refused");
        assert!(table.notes.iter().any(|note| matches!(
            note,
            HostNote::ClockRetrying { kind, in_ms, .. } if kind == "turn" && *in_ms == MATCH_SERVER_ACTION_RETRY_MS
        )));
        assert_eq!(table.timer(TimerKey::Turn), Some(table.now + MATCH_SERVER_ACTION_RETRY_MS));
        table.sleep(MATCH_SERVER_ACTION_RETRY_MS);
        let (_, action) = table.log.last().expect("the retry landed");
        assert_eq!(action.nonce, format!("srv-turn-{next_seq}"));
        assert_eq!(table.active(), first.opponent());
    }

    /// R79, R776000: the turn clock running out while the active seat's row is in flight finds the log busy,
    /// so it runs out again a retry later; the row landing ends the turn and takes the retry back
    /// (implicit-states §13 T10).
    #[test]
    fn a_clock_running_out_while_a_seats_row_is_in_flight_is_tried_again_and_a_new_turn_cancels_it() {
        let mut table = Table::past_the_mulligans(setup(opening("turn-3")));
        let first = table.active();
        let seq = table.host.next_seq();
        let rows = table.log.len();
        table.sleep(turn_clock_ms(1) - 1);
        table.holding_appends = true;
        table.feed(DuelEvent::Action {
            by: ActionBy::Home { home: first },
            nonce: "end".to_string(),
            body: ActionBody::EndTurn,
        });
        table.sleep(1);
        let timeout = table.answer(&format!("srv-turn-{seq}"));
        assert!(matches!(timeout, ActionAnswer::NotRecorded), "{timeout:?}");
        assert_eq!(table.timer(TimerKey::Turn), Some(table.now + MATCH_SERVER_ACTION_RETRY_MS));
        table.holding_appends = false;
        table.feed(DuelEvent::Logged { outcome: LogOutcome::Written });
        let ended = table.answer("end");
        assert!(matches!(ended, ActionAnswer::Ack { seq: acked } if acked == seq), "{ended:?}");
        assert_eq!(table.active(), first.opponent());
        assert_eq!(table.timer(TimerKey::Turn), Some(table.now + turn_clock_ms(2)));
        table.sleep(MATCH_SERVER_ACTION_RETRY_MS);
        assert_eq!(table.log.len(), rows, "{:?}", table.nonces());
        assert_eq!(table.active(), first.opponent());
        assert_eq!(
            table.host.remaining_for(first.opponent(), table.now),
            Some(turn_clock_ms(2) - MATCH_SERVER_ACTION_RETRY_MS)
        );
    }

    #[test]
    fn r10197000_mana_never_changes_the_turn_clock() {
        let base = {
            let mut table = Table::past_the_mulligans(setup(opening("clock-mana")));
            table.end_turns_until(5);
            table.host.game().clone()
        };
        // Current mana, maximum mana, mana crystals gained or stolen, and turns started (§2.3).
        for (current, max, crystals) in [(0, 0, -5), (1, 3, 0), (20, 20, 10)] {
            let mut game = base.clone();
            for player in [P1, P2] {
                let side = &mut game.players[player];
                side.mana.current = current;
                side.mana.max = max;
                side.mana_crystals = (crystals != 0).then_some(crystals);
                side.turns_started = max;
            }
            let active = game.active;
            let (host, _) = DuelHost::new(setup(game), EPOCH);
            assert_eq!(host.remaining_for(active, EPOCH), Some(60 * SECOND), "{current}/{max} {crystals}");
        }

        // A mana gain in the middle of a turn: The Coin, which turn 2's seat holds (§2.1, R244).
        let mut table = Table::past_the_mulligans(setup(opening("clock-coin")));
        table.end_turns_until(2);
        table.sleep(10 * SECOND);
        let holder = table.active();
        let deadline = table.host.clocks().turn_deadline;
        let before = table.host.game().players[holder].mana.current;
        let coin = table
            .host
            .legal(holder)
            .into_iter()
            .find(|body| {
                matches!(body, ActionBody::Play { instance_id, .. }
                    if jackioh_engine::state::find_instance(table.host.game(), instance_id)
                        .is_some_and(|held| held.def_id == COIN_DEF_ID))
            })
            .expect("The Coin is playable");
        let answer = table.act(holder, "coin", coin);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        assert!(table.host.game().players[holder].mana.current > before, "PREMISE: mana was gained");
        assert_eq!(table.host.clocks().turn_deadline, deadline);
        assert_eq!(table.host.remaining_for(holder, table.now), Some(35 * SECOND));
    }

    #[test]
    fn r10197000_a_match_rebuilt_mid_turn_gets_that_turns_own_full_length() {
        for (turn, seconds) in [(3, 45), (5, 60), (13, 90)] {
            let mut table = Table::past_the_mulligans(setup(opening("clock-rebuild")));
            table.end_turns_until(turn);
            table.sleep(20 * SECOND);
            let game = table.host.game().clone();
            let active = game.active;
            let rebuilt = Table::armed(setup(game));
            assert_eq!(rebuilt.timer(TimerKey::Turn), Some(EPOCH + seconds * SECOND), "turn {turn}");
            assert_eq!(
                rebuilt.host.remaining_for(active, rebuilt.now),
                Some(seconds * SECOND),
                "turn {turn}"
            );
        }
    }

    #[test]
    fn r10197000_an_extra_turn_counts_as_the_next_player_turn() {
        let mut table = Table::past_the_mulligans(setup(opening("clock-extra")));
        table.end_turns_until(4);
        let mut game = table.host.game().clone();
        let holder = game.active;
        game.players[holder].extra_turns = Some(1);

        let mut table = Table::armed(setup(game));
        assert_eq!(table.host.remaining_for(holder, table.now), Some(45 * SECOND));
        let answer = table.act(holder, "end-4", ActionBody::EndTurn);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        assert_eq!((table.host.game().turn, table.active()), (5, holder), "PREMISE: the extra turn");
        assert_eq!(table.host.remaining_for(holder, table.now), Some(60 * SECOND));
    }
}

mod actions {
    use super::*;

    #[test]
    fn s9_3_a_resent_nonce_is_acked_again_and_writes_no_second_row() {
        let mut table = Table::past_the_mulligans(setup(opening("act-1")));
        let rows = table.log.len();
        let seat = table.active();
        let first = table.act(seat, "end-1", ActionBody::EndTurn);
        let ActionAnswer::Ack { seq } = first else { panic!("{first:?}") };
        assert_eq!(table.log.len(), rows + 1);
        let again = table.act(seat, "end-1", ActionBody::EndTurn);
        assert_eq!(again, ActionAnswer::Ack { seq });
        assert_eq!(table.log.len(), rows + 1);
    }

    #[test]
    fn s9_8_a_refused_action_is_answered_verbatim_counted_for_the_account_and_leaves_the_log_alone() {
        let mut table = Table::past_the_mulligans(setup(opening("act-2")));
        let rows = table.log.len();
        let waiting = table.active().opponent();
        let answer = table.act(waiting, "early", ActionBody::EndTurn);
        assert!(matches!(answer, ActionAnswer::Illegal { .. }), "{answer:?}");
        assert_eq!(table.refused, vec![waiting]);
        assert_eq!(table.log.len(), rows);
        assert!(table.notes.iter().any(|note| matches!(
            note,
            HostNote::ActionRejected { player, .. } if *player == waiting
        )));
    }

    #[test]
    fn s9_3_a_row_the_log_refused_is_not_applied_and_the_same_nonce_may_be_sent_again() {
        let mut table = Table::past_the_mulligans(setup(opening("act-3")));
        let seq = table.host.next_seq();
        let hash = jackioh_engine::hash_state(table.host.game());
        let seat = table.active();
        table.failing_appends = 1;
        assert_eq!(table.act(seat, "end-1", ActionBody::EndTurn), ActionAnswer::NotRecorded);
        assert_eq!(table.host.next_seq(), seq);
        assert_eq!(jackioh_engine::hash_state(table.host.game()), hash);
        assert_eq!(table.act(seat, "end-1", ActionBody::EndTurn), ActionAnswer::Ack { seq });
    }

    #[test]
    fn r776000_a_diverged_log_has_the_host_let_go_unless_it_is_stopped() {
        let mut table = Table::past_the_mulligans(setup(opening("act-4")));
        let seat = table.active();
        let _ = table.host.step(
            DuelEvent::Action {
                by: ActionBy::Home { home: seat },
                nonce: "end-1".to_string(),
                body: ActionBody::EndTurn,
            },
            table.now,
        );
        let outputs = table.host.step(DuelEvent::Logged { outcome: LogOutcome::Diverged }, table.now);
        assert!(outputs.iter().any(|output| matches!(output, DuelOutput::LetGo { reason: LetGo::Diverged })));

        let mut stopped = Table::past_the_mulligans(setup(opening("act-4")));
        stopped.feed(DuelEvent::Stop);
        let seat = stopped.active();
        let _ = stopped.host.step(
            DuelEvent::Action {
                by: ActionBy::Home { home: seat },
                nonce: "end-1".to_string(),
                body: ActionBody::EndTurn,
            },
            stopped.now,
        );
        let outputs = stopped.host.step(DuelEvent::Logged { outcome: LogOutcome::Diverged }, stopped.now);
        assert!(!outputs.iter().any(|output| matches!(output, DuelOutput::LetGo { .. })));
    }

    #[test]
    fn s9_3_a_finished_match_takes_no_more_actions() {
        let mut table = Table::past_the_mulligans(setup(opening("act-5")));
        assert!(matches!(table.act(P1, "gg", ActionBody::Concede), ActionAnswer::Ack { .. }));
        assert_eq!(table.records.len(), 1);
        assert_eq!(table.act(P2, "late", ActionBody::EndTurn), ActionAnswer::MatchOver);
    }

    #[test]
    fn r677_the_result_is_recorded_once_with_the_seats_credited_the_boards_and_the_hash() {
        let mut table = Table::past_the_mulligans(setup(opening("act-6")));
        table.act(P1, "gg", ActionBody::Concede);
        assert_eq!(table.records.len(), 1);
        let record = &table.records[0];
        assert_eq!(record.outcome.winner, Winner::P2);
        assert!(!record.seats_swapped);
        assert_eq!(record.final_hash, jackioh_engine::hash_state(table.host.game()));
        assert_eq!(record.turns, table.host.game().turn);
        assert!(table.host.is_finished());
        assert_eq!(table.host.finished_at(), Some(table.now));
        assert!(table.timers.is_empty(), "{:?}", table.timers);
    }
}

mod being_here {
    use super::*;

    #[test]
    fn s9_5_a_dropped_socket_starts_the_grace_and_the_opponent_is_told() {
        let mut table = Table::new(setup(opening("here-1")));
        table.connect_both();
        table.arm_past_the_mulligans();
        let persisted = table.persisted.len();
        let told = table.sent.p1.len();
        table.feed(DuelEvent::Left { home: P2 });
        table.feed(DuelEvent::Disconnected { home: P2 });
        assert_eq!(table.clocks_p2_grace(), Some(table.now + grace_ms()));
        assert_eq!(table.timer(TimerKey::Grace { player: P2 }), Some(table.now + grace_ms()));
        // §9.5: the grace is stored on the match, and the other seat's clock frame carries it.
        assert_eq!(table.persisted.len(), persisted + 1);
        assert_eq!(table.persisted.last().expect("stored").grace_deadline.p2, Some(table.now + grace_ms()));
        let clock = table.sent.p1[told..]
            .iter()
            .find_map(|message| match message {
                SeatMessage::Clock { clocks, .. } => Some(clocks.clone()),
                _ => None,
            })
            .expect("p1 was sent the clock");
        assert_eq!(clock.grace_deadline.p2, Some(table.now + grace_ms()));
        // The clock keeps running meanwhile (§9.5).
        assert!(table.timer(TimerKey::Turn).is_some());
    }

    #[test]
    fn s9_5_the_grace_running_out_is_a_loss_for_the_seat_that_left() {
        let mut table = Table::new(setup(opening("here-2")));
        table.connect_both();
        table.arm_past_the_mulligans();
        table.end_turns_until(13);
        table.feed(DuelEvent::Left { home: P2 });
        table.feed(DuelEvent::Disconnected { home: P2 });
        let seq = table.host.next_seq();
        table.sleep(grace_ms());
        let (_, action) = table.log.last().expect("the loss was logged");
        assert_eq!(action.body, ActionBody::DisconnectExpired { player: P2 });
        assert_eq!(action.player_id, P2);
        assert_eq!(action.nonce, format!("srv-grace-{seq}"));
        assert_eq!(table.records.len(), 1);
        assert_eq!(table.records[0].outcome.winner, Winner::P1);
        assert_eq!(table.records[0].outcome.reason, GameOverReason::Disconnect);
    }

    #[test]
    fn s9_5_returning_inside_the_window_ends_the_grace_and_greets_the_seat_with_a_fresh_view() {
        let mut table = Table::new(setup(opening("here-3")));
        table.connect_both();
        table.arm_past_the_mulligans();
        table.feed(DuelEvent::Left { home: P2 });
        table.feed(DuelEvent::Disconnected { home: P2 });
        table.sleep(grace_ms() - SECOND);
        let rows = table.log.len();
        table.greetings.clear();
        let told = table.sent.p2.len();
        table.connect(P2);
        assert_eq!(table.clocks_p2_grace(), None);
        table.sleep(grace_ms());
        assert_eq!(table.log.len(), rows + 1, "only the turn clock acted: {:?}", table.nonces());
        assert!(table.records.is_empty());
        assert_eq!(
            table.greetings,
            vec![(P2, GreetingPart::Before), (P2, GreetingPart::After), (P2, GreetingPart::Watchers)]
        );
        let kinds: Vec<&str> = table.sent.p2[told..]
            .iter()
            .map(|message| match message {
                SeatMessage::View { .. } => "view",
                SeatMessage::Clock { .. } => "clock",
                _ => "other",
            })
            .collect();
        assert_eq!(&kinds[..2], ["view", "clock"], "{kinds:?}");
    }

    #[test]
    fn r744_an_account_that_has_not_been_here_yet_is_away_from_the_first_attach() {
        let mut table = Table::armed(setup(opening("here-4")));
        // Nobody has attached: nothing starts at boot (R112).
        assert_eq!(table.host.clocks().grace_deadline, PerPlayer::new(None, None));
        table.connect(P1);
        assert_eq!(table.host.clocks().grace_deadline, PerPlayer::new(None, Some(table.now + grace_ms())));
        assert_eq!(table.persisted.last().expect("stored").grace_deadline.p2, Some(table.now + grace_ms()));
        table.connect(P2);
        assert_eq!(table.clocks_p2_grace(), None);
    }

    /// R9584000: the row does not say how long the server was away, so no stored deadline is read back,
    /// whether it is still ahead or already past.
    #[test]
    fn r9584000_a_grace_stored_before_a_restart_starts_afresh_at_the_first_attach() {
        for left in [10 * SECOND, -10 * SECOND] {
            let mut stored = initial_clocks(EPOCH);
            stored.grace_deadline = PerPlayer::new(Some(EPOCH + left), Some(EPOCH + left));
            let mut rebuilt = setup(opening("here-5"));
            rebuilt.clocks = stored;
            let mut table = Table::armed(rebuilt);
            assert_eq!(table.host.clocks().grace_deadline, PerPlayer::new(None, None));
            table.connect(P1);
            assert_eq!(table.clocks_p2_grace(), Some(EPOCH + grace_ms()), "{left}");
            table.sleep(grace_ms() - 1);
            assert!(table.records.is_empty(), "{left}");
            table.sleep(1);
            assert_eq!(table.records.len(), 1, "{left}");
            assert_eq!(table.records[0].outcome.winner, Winner::P1);
            assert_eq!(table.records[0].outcome.reason, GameOverReason::Disconnect);
        }
    }

    #[test]
    fn s9_5_a_late_dropped_socket_after_the_game_starts_no_grace() {
        let mut table = Table::new(setup(opening("here-6")));
        table.connect_both();
        table.arm_past_the_mulligans();
        table.act(P1, "gg", ActionBody::Concede);
        table.feed(DuelEvent::Left { home: P2 });
        let told = table.sent.p1.len();
        table.feed(DuelEvent::Disconnected { home: P2 });
        assert_eq!(table.clocks_p2_grace(), None);
        assert!(table.timers.is_empty());
        assert_eq!(table.sent.p1.len(), told, "{:?}", &table.sent.p1[told..]);
    }

    #[test]
    fn stop_takes_every_clock_back_and_later_timers_do_nothing() {
        let mut table = Table::new(setup(opening("here-7")));
        table.connect_both();
        table.arm_past_the_mulligans();
        let stale: Vec<(TimerKey, u32, i64)> = table.timers.clone();
        table.feed(DuelEvent::Stop);
        assert!(table.timers.is_empty(), "{:?}", table.timers);
        let rows = table.log.len();
        for (key, id, _) in stale {
            table.feed(DuelEvent::TimerFired { key, id });
        }
        assert_eq!(table.log.len(), rows);
        assert!(table.host.is_stopped());
    }

    /// §9.5, R776000: a seat back before the log answers its forfeit's row still forfeits: the refused row is
    /// derived again a retry later (implicit-states §13 T12).
    #[test]
    fn a_seat_back_before_its_failed_forfeit_is_answered_still_forfeits_on_the_retry() {
        let mut table = Table::new(setup(opening("here-8")));
        table.connect_both();
        table.arm_past_the_mulligans();
        table.end_turns_until(13);
        table.feed(DuelEvent::Left { home: P2 });
        table.feed(DuelEvent::Disconnected { home: P2 });
        let seq = table.host.next_seq();
        table.holding_appends = true;
        table.sleep(grace_ms());
        table.connect(P2);
        assert_eq!(table.clocks_p2_grace(), None);
        table.holding_appends = false;
        table.feed(DuelEvent::Logged { outcome: LogOutcome::Failed });
        let forfeit = table.answer(&format!("srv-grace-{seq}"));
        assert!(matches!(forfeit, ActionAnswer::NotRecorded), "{forfeit:?}");
        assert!(table.records.is_empty());
        table.sleep(MATCH_SERVER_ACTION_RETRY_MS);
        let (_, action) = table.log.last().expect("the retried forfeit was logged");
        assert_eq!(action.body, ActionBody::DisconnectExpired { player: P2 });
        assert_eq!(action.nonce, format!("srv-grace-{seq}"));
        assert_eq!(table.records.len(), 1);
        assert_eq!(table.records[0].outcome.winner, Winner::P1);
        assert_eq!(table.records[0].outcome.reason, GameOverReason::Disconnect);
    }

    /// §9.5, R744, R3767000: a socket dropping while seated starts its seat's grace like any drop: nobody is
    /// greeted, and past the deadline the match ends on `Disconnect`.
    #[test]
    fn s9_5_a_socket_dropped_while_being_seated_leaves_the_grace_running() {
        let mut table = Table::new(setup(opening("here-9")));
        table.connect_both();
        table.arm_past_the_mulligans();
        table.end_turns_until(13);
        table.feed(DuelEvent::Left { home: P2 });
        table.feed(DuelEvent::Disconnected { home: P2 });
        let deadline = table.now + grace_ms();
        assert_eq!(table.clocks_p2_grace(), Some(deadline));
        let persisted = table.persisted.len();
        let told = table.sent.p1.len();
        let sent_p2 = table.sent.p2.len();
        let greetings = table.greetings.len();
        table.feed(DuelEvent::Attached { home: P2 });
        assert_eq!(table.clocks_p2_grace(), Some(deadline));
        assert_eq!(table.timer(TimerKey::Grace { player: P2 }), Some(deadline));
        assert_eq!(table.persisted.len(), persisted);
        assert_eq!(table.persisted.last().expect("stored").grace_deadline.p2, Some(deadline));
        assert_eq!(table.sent.p2.len(), sent_p2);
        assert_eq!(table.greetings.len(), greetings);
        let clock = table.sent.p1[told..]
            .iter()
            .rev()
            .find_map(|message| match message {
                SeatMessage::Clock { clocks, .. } => Some(clocks.clone()),
                _ => None,
            })
            .expect("p1 was sent the clock");
        assert_eq!(clock.grace_deadline.p2, Some(deadline));
        let seq = table.host.next_seq();
        table.sleep(grace_ms());
        let (_, action) = table.log.last().expect("the loss was logged");
        assert_eq!(action.body, ActionBody::DisconnectExpired { player: P2 });
        assert_eq!(action.player_id, P2);
        assert_eq!(action.nonce, format!("srv-grace-{seq}"));
        assert_eq!(table.records.len(), 1);
        assert_eq!(table.records[0].outcome.winner, Winner::P1);
        assert_eq!(table.records[0].outcome.reason, GameOverReason::Disconnect);
    }

    /// §9.5: a disconnect after its seat's next socket attached is stale: no grace starts and `Attached`
    /// greets.
    #[test]
    fn s9_5_a_stale_disconnect_after_a_reconnect_starts_no_grace() {
        let mut table = Table::new(setup(opening("here-10")));
        table.connect_both();
        table.arm_past_the_mulligans();
        table.feed(DuelEvent::Left { home: P2 });
        table.feed(DuelEvent::Connected { home: P2 });
        table.feed(DuelEvent::Disconnected { home: P2 });
        assert_eq!(table.clocks_p2_grace(), None);
        assert_eq!(table.timer(TimerKey::Grace { player: P2 }), None);
        table.greetings.clear();
        let told = table.sent.p2.len();
        table.feed(DuelEvent::Attached { home: P2 });
        assert_eq!(table.clocks_p2_grace(), None);
        assert_eq!(
            table.greetings,
            vec![(P2, GreetingPart::Before), (P2, GreetingPart::After), (P2, GreetingPart::Watchers)]
        );
        let kinds: Vec<&str> = table.sent.p2[told..]
            .iter()
            .map(|message| match message {
                SeatMessage::View { .. } => "view",
                SeatMessage::Clock { .. } => "clock",
                _ => "other",
            })
            .collect();
        assert_eq!(&kinds[..2], ["view", "clock"], "{kinds:?}");
        table.sleep(grace_ms());
        assert!(table.records.is_empty());
        assert!(table.nonces().iter().all(|nonce| !nonce.starts_with("srv-grace-")), "{:?}", table.nonces());
    }
}

mod relays {
    use super::*;

    fn hero_aim() -> Aim {
        Aim { source: AimEnd::Hero { player: P1 }, target: Some(AimEnd::Hero { player: P2 }) }
    }

    fn other_aim() -> Aim {
        Aim { source: AimEnd::Hero { player: P1 }, target: None }
    }

    fn aims(sent: &[SeatMessage]) -> Vec<Option<Aim>> {
        sent.iter()
            .filter_map(|message| match message {
                SeatMessage::Aim { aim, .. } => Some(*aim),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r738_an_aim_reaches_the_opponent_at_once_and_faster_ones_wait_out_the_interval_coalesced() {
        let mut table = Table::new(setup(opening("aim-1")));
        table.connect_both();
        table.arm_past_the_mulligans();
        let have = aims(&table.sent.p2).len();
        table.feed(DuelEvent::Aim { home: P1, aim: Some(hero_aim()) });
        assert_eq!(aims(&table.sent.p2)[have..], [Some(hero_aim())]);
        table.sleep(10);
        table.feed(DuelEvent::Aim { home: P1, aim: Some(other_aim()) });
        table.feed(DuelEvent::Aim { home: P1, aim: Some(hero_aim()) });
        table.feed(DuelEvent::Aim { home: P1, aim: Some(other_aim()) });
        assert_eq!(aims(&table.sent.p2)[have..], [Some(hero_aim())]);
        assert!(table.timer(TimerKey::Aim { player: P1 }).is_some());
        table.sleep(AIM_RELAY_INTERVAL_MS);
        assert_eq!(aims(&table.sent.p2)[have..], [Some(hero_aim()), Some(other_aim())]);
        assert!(aims(&table.sent.p1).is_empty());
        table.sleep(AIM_RELAY_INTERVAL_MS);
        table.feed(DuelEvent::Aim { home: P1, aim: Some(other_aim()) });
        assert_eq!(aims(&table.sent.p2)[have..].len(), 2);
    }

    #[test]
    fn r738_r97_an_aim_naming_what_the_opponent_may_not_see_is_dropped_and_clears_a_shown_arrow() {
        let mut table = Table::new(setup(opening("aim-2")));
        table.connect_both();
        table.arm_past_the_mulligans();
        let have = aims(&table.sent.p2).len();
        table.feed(DuelEvent::Aim { home: P1, aim: Some(hero_aim()) });
        table.sleep(AIM_RELAY_INTERVAL_MS);
        let hidden = Aim { source: AimEnd::Hand { player: P1, index: 999 }, target: None };
        table.feed(DuelEvent::Aim { home: P1, aim: Some(hidden) });
        assert_eq!(aims(&table.sent.p2)[have..], [Some(hero_aim()), None]);
        table.sleep(AIM_RELAY_INTERVAL_MS);
        table.feed(DuelEvent::Aim {
            home: P1,
            aim: Some(Aim { source: AimEnd::Hand { player: P2, index: 0 }, target: None }),
        });
        assert_eq!(aims(&table.sent.p2)[have..].len(), 2);
    }

    #[test]
    fn r738_a_seat_that_leaves_takes_its_arrow_with_it_and_the_game_ending_clears_it_too() {
        let mut table = Table::new(setup(opening("aim-3")));
        table.connect_both();
        table.arm_past_the_mulligans();
        let have = aims(&table.sent.p2).len();
        table.feed(DuelEvent::Aim { home: P1, aim: Some(hero_aim()) });
        table.feed(DuelEvent::Left { home: P1 });
        assert_eq!(aims(&table.sent.p2)[have..], [Some(hero_aim()), None]);

        let mut ended = Table::new(setup(opening("aim-3")));
        ended.connect_both();
        ended.arm_past_the_mulligans();
        let have = aims(&ended.sent.p2).len();
        ended.feed(DuelEvent::Aim { home: P1, aim: Some(hero_aim()) });
        ended.act(P1, "gg", ActionBody::Concede);
        assert_eq!(aims(&ended.sent.p2)[have..], [Some(hero_aim()), None]);
    }

    #[test]
    fn r2739001_a_hover_with_no_open_prompt_is_dropped_silently() {
        let mut table = Table::new(setup(opening("aim-4")));
        table.connect_both();
        table.arm_past_the_mulligans();
        let told = table.sent.p2.len();
        table.feed(DuelEvent::Hover { home: P1, index: Some(0) });
        assert!(
            !table.sent.p2[told..].iter().any(|message| matches!(message, SeatMessage::ChoiceHover { .. }))
        );
    }
}

mod bots {
    use super::*;

    fn bot_seat(hidden: bool) -> BotSeat {
        BotSeat { strength: 2, speed: 1.0, persona: PersonaName::Balanced, hidden }
    }

    fn match_on(seed: &str, hidden: bool, ranked: bool) -> Table {
        let mut setup = setup(opening("bot-3"));
        setup.seed = seed.to_string();
        setup.ranked = ranked;
        setup.bots = PerPlayer::new(None, Some(bot_seat(hidden)));
        let mut table = Table::new(setup);
        table.connect(P1);
        table.feed(DuelEvent::Arm);
        table
    }

    fn with_bot_at_p2(hidden: bool) -> Table {
        match_on("seed-host", hidden, true)
    }

    fn chose(body: Option<ActionBody>) -> BotChoice {
        BotChoice { body, ai_cursor: 7, legal_count: 5, lethal: false, aim: None }
    }

    fn decided(table: &mut Table, request: &DecideRequest, choice: BotChoice) {
        table.feed(DuelEvent::Decided {
            home: request.home,
            version: request.version,
            turn: request.turn,
            choice,
        });
    }

    #[test]
    fn r3103000_r1452_the_machine_asks_for_a_bots_move_once_and_a_bot_that_does_not_pass_for_a_person_plays_it_at_once()
     {
        let mut table = with_bot_at_p2(false);
        assert_eq!(table.decides.len(), 1);
        let request = table.decides[0].clone();
        assert_eq!((request.home, request.seat), (P2, P2));
        assert_eq!(request.version, table.host.next_seq());
        assert_eq!(request.ai_cursor, 0);
        table.feed(DuelEvent::Arm);
        assert_eq!(table.decides.len(), 1);
        let job = table.host.job(&request).expect("a bot plays at p2");
        assert_eq!((job.home, job.seat, job.hidden), (P2, P2, false));
        assert!(table.host.job(&DecideRequest { home: P1, ..request.clone() }).is_none());

        let keep = table.keep_hand(P2);
        decided(&mut table, &request, chose(Some(keep)));
        assert_eq!(table.nonces(), vec![format!("srv-bot-{}", request.version)]);
        assert_eq!(table.log[0].1.player_id, P2);
        assert!(table.timer(TimerKey::BotMove { player: P2 }).is_none());
    }

    #[test]
    fn r1452_a_bot_that_passes_for_a_person_waits_a_think_time_the_decision_counts_toward() {
        // When the move goes out, counted from the host's being asked; `None` when at once.
        let moved_after = |decision_took: i64| {
            let mut table = with_bot_at_p2(true);
            let request = table.decides[0].clone();
            let asked = table.now;
            let keep = table.keep_hand(P2);
            table.sleep(decision_took);
            decided(&mut table, &request, chose(Some(keep)));
            let Some(at) = table.timer(TimerKey::BotMove { player: P2 }) else {
                assert_eq!(table.nonces(), vec![format!("srv-bot-{}", request.version)]);
                return None;
            };
            assert!(table.log.is_empty());
            table.sleep(at - table.now - 1);
            assert!(table.log.is_empty());
            table.sleep(1);
            assert_eq!(table.nonces(), vec![format!("srv-bot-{}", request.version)]);
            Some(at - asked)
        };
        let think = moved_after(0).expect("a think time");
        assert!((BOT_THINK_MIN_MS..=BOT_THINK_MAX_MS).contains(&think), "{think}");
        assert_eq!(moved_after(think / 2), Some(think));
        assert_eq!(moved_after(think + 1000), None);
    }

    #[test]
    fn r738_a_hidden_bot_shows_its_aim_a_beat_before_its_move_and_takes_it_down_after() {
        let aim = Aim { source: AimEnd::Hero { player: P2 }, target: Some(AimEnd::Hero { player: P1 }) };
        let aims_p1 = |table: &Table| -> Vec<Option<Aim>> {
            table
                .sent
                .p1
                .iter()
                .filter_map(|message| match message {
                    SeatMessage::Aim { aim, .. } => Some(*aim),
                    _ => None,
                })
                .collect()
        };
        let mut table = with_bot_at_p2(true);
        let request = table.decides[0].clone();
        let keep = table.keep_hand(P2);
        decided(&mut table, &request, BotChoice { aim: Some(aim), ..chose(Some(keep)) });
        let move_at = table.timer(TimerKey::BotMove { player: P2 }).expect("the move waits");
        let aim_at = table.timer(TimerKey::BotAim { player: P2 }).unwrap_or(table.now);
        assert!(move_at - aim_at >= AIM_RELAY_INTERVAL_MS, "{aim_at} {move_at}");
        assert!(aims_p1(&table).is_empty() || aim_at == table.now);
        table.sleep(aim_at - table.now);
        assert_eq!(aims_p1(&table), vec![Some(aim)]);
        assert!(table.log.is_empty());
        table.sleep(move_at - table.now);
        assert_eq!(table.log.len(), 1);
        assert_eq!(aims_p1(&table), vec![Some(aim), None]);

        let mut plain = with_bot_at_p2(false);
        let request = plain.decides[0].clone();
        let keep = plain.keep_hand(P2);
        decided(
            &mut plain,
            &request,
            BotChoice {
                aim: Some(Aim {
                    source: AimEnd::Hero { player: P2 },
                    target: Some(AimEnd::Hero { player: P1 }),
                }),
                ..chose(Some(keep))
            },
        );
        assert!(aims_p1(&plain).is_empty());
    }

    #[test]
    fn r1452_a_move_the_bot_could_not_make_falls_back_to_a_legal_one_and_a_stale_one_is_dropped() {
        let mut table = with_bot_at_p2(false);
        let request = table.decides[0].clone();
        // Nothing decided: the fallback plays something legal (R188).
        decided(&mut table, &request, BotChoice::nothing(1));
        assert_eq!(table.log.len(), 1);
        assert!(matches!(table.log[0].1.body, ActionBody::Mulligan { .. }));

        // A move decided on a state two rows old is stale: dropped when the turn has moved on.
        let mut stale = with_bot_at_p2(false);
        let request = stale.decides[0].clone();
        let keep = stale.keep_hand(P1);
        stale.act(P1, "p1", keep);
        stale.feed(DuelEvent::Decided {
            home: P2,
            version: request.version - 5,
            turn: request.turn + 5,
            choice: chose(Some(ActionBody::EndTurn)),
        });
        assert_eq!(stale.log.len(), 1, "{:?}", stale.nonces());
    }

    /// R1452: a refused fresh move falls back to `fallback_action` once, under its own nonce; a refused stale
    /// one to nothing, and the bot is asked again.
    #[test]
    fn r1452_only_a_refused_fresh_move_falls_back() {
        let mut table = with_bot_at_p2(false);
        let request = table.decides[0].clone();
        decided(&mut table, &request, chose(Some(ActionBody::EndTurn)));
        assert_eq!(table.log.len(), 1, "{:?}", table.nonces());
        let (_, row) = &table.log[0];
        assert_eq!(row.player_id, P2);
        assert!(matches!(row.body, ActionBody::Mulligan { .. }), "{:?}", row.body);
        assert!(row.nonce.ends_with("-r"), "{}", row.nonce);

        let mut stale = with_bot_at_p2(false);
        let request = stale.decides[0].clone();
        let keep = stale.keep_hand(P1);
        stale.act(P1, "p1", keep);
        assert_ne!(stale.host.next_seq(), request.version, "PREMISE: stale");
        assert_eq!(stale.host.game().turn, request.turn, "PREMISE: the same turn");
        let asked = stale.decides.len();
        decided(&mut stale, &request, chose(Some(ActionBody::EndTurn)));
        assert_eq!(stale.log.len(), 1, "{:?}", stale.nonces());
        assert_eq!(stale.decides.len(), asked + 1, "{:?}", stale.decides);
    }

    #[test]
    fn r1452_a_move_the_log_would_not_take_is_decided_again_after_the_write_retry_pace() {
        let mut table = with_bot_at_p2(false);
        let request = table.decides[0].clone();
        let keep = table.keep_hand(P2);
        table.failing_appends = 1;
        decided(&mut table, &request, chose(Some(keep)));
        assert!(table.log.is_empty());
        assert_eq!(table.timer(TimerKey::BotRetry), Some(table.now + BOT_WRITE_RETRY_MS));
        table.sleep(BOT_WRITE_RETRY_MS);
        assert_eq!(table.decides.len(), 2);
    }

    fn seated(seed: &str, hidden: bool, bot_first: bool) -> (Table, PlayerId) {
        let game = opening("bot-3");
        let probe = Table::past_the_mulligans(setup(game.clone()));
        let first = probe.active();
        let bot = if bot_first { first } else { first.opponent() };
        let mut setup = setup(game);
        setup.seed = seed.to_string();
        setup.ranked = true;
        setup.bots = match bot {
            P1 => PerPlayer::new(Some(bot_seat(hidden)), None),
            P2 => PerPlayer::new(None, Some(bot_seat(hidden))),
        };
        let mut table = Table::new(setup);
        table.connect(bot.opponent());
        table.arm_past_the_mulligans();
        assert_eq!(table.active(), first);
        (table, bot)
    }

    /// R639000, R36: a bot's request says if it opens its own turn: not a mulligan or a draw-offer answer.
    #[test]
    fn r639000_a_request_opens_the_bots_own_turn_only_on_that_turn() {
        let (mut table, bot) = seated("seed-own-turn", false, false);
        let person = bot.opponent();
        let mulligan = table.decides[0].clone();
        assert_eq!(mulligan.home, bot);
        assert!(mulligan.first_in_turn && !mulligan.own_turn_start, "{mulligan:?}");
        decided(&mut table, &mulligan, BotChoice::nothing(0));
        assert_eq!(table.decides.len(), 1, "PREMISE: nothing owed on the person's turn");
        assert!(
            table.host.legal(person).contains(&ActionBody::OfferDraw),
            "PREMISE: the person may offer a draw"
        );
        let answer = table.act(person, "offer", ActionBody::OfferDraw);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        let request = table.decides.last().expect("the bot answers the offer").clone();
        assert_eq!((request.home, request.turn), (bot, table.host.game().turn));
        assert!(request.first_in_turn && !request.own_turn_start, "{request:?}");
    }

    /// R1452, R639000: a bot's move decided after the match ended plays nothing, think time or not.
    #[test]
    fn r1452_a_bots_move_decided_after_the_match_ended_plays_nothing_and_waits_for_nothing() {
        for hidden in [false, true] {
            let mut table = with_bot_at_p2(hidden);
            let request = table.decides[0].clone();
            let keep = table.keep_hand(P2);
            let answer = table.act(P1, "gg", ActionBody::Concede);
            assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
            assert!(table.host.is_finished());
            let answers = table.answers.len();
            decided(&mut table, &request, chose(Some(keep)));
            assert_eq!(table.answers.len(), answers, "hidden {hidden}: {:?}", &table.answers[answers..]);
            assert_eq!(table.timer(TimerKey::BotMove { player: P2 }), None, "hidden {hidden}");
        }
    }

    /// R1452: a move decided on a stale state still goes in as decided while the turn is the one it was
    /// decided in.
    #[test]
    fn r1452_a_move_decided_on_a_stale_state_still_goes_in_the_same_turn() {
        let mut table = with_bot_at_p2(false);
        let request = table.decides[0].clone();
        let keep = table.keep_hand(P2);
        let mine = table.keep_hand(P1);
        table.act(P1, "p1", mine);
        assert_ne!(table.host.next_seq(), request.version, "PREMISE: stale");
        assert_eq!(table.host.game().turn, request.turn, "PREMISE: the same turn");
        decided(&mut table, &request, chose(Some(keep.clone())));
        assert_eq!(table.log.len(), 2, "{:?}", table.nonces());
        let (_, row) = &table.log[1];
        assert_eq!(row.player_id, P2);
        assert_eq!(row.body, keep);
        assert!(row.nonce.starts_with("srv-bot-"), "{}", row.nonce);
    }

    /// R738: a hidden bot's aim goes up `aim_lead_ms` before the move; with no more left, at once; with less
    /// than the relay's interval, not at all.
    #[test]
    fn r738_a_bots_aim_goes_up_its_lead_before_the_move_at_once_or_not_at_all() {
        let aim = Aim { source: AimEnd::Hero { player: P2 }, target: Some(AimEnd::Hero { player: P1 }) };
        let aims_p1 = |table: &Table| -> Vec<Option<Aim>> {
            table
                .sent
                .p1
                .iter()
                .filter_map(|message| match message {
                    SeatMessage::Aim { aim, .. } => Some(*aim),
                    _ => None,
                })
                .collect()
        };
        let aimed_after = |took: i64| -> (Table, DecideRequest) {
            let mut table = with_bot_at_p2(true);
            let request = table.decides[0].clone();
            let keep = table.keep_hand(P2);
            table.sleep(took);
            decided(&mut table, &request, BotChoice { aim: Some(aim), ..chose(Some(keep)) });
            (table, request)
        };
        let (table, request) = aimed_after(0);
        let move_at = table.timer(TimerKey::BotMove { player: P2 }).expect("the move waits");
        let think = move_at - table.now;
        let lead = aim_lead_ms("seed-host", P2, request.version);
        assert!(think > lead && lead >= AIM_RELAY_INTERVAL_MS, "PREMISE: {think} {lead}");
        assert_eq!(table.timer(TimerKey::BotAim { player: P2 }), Some(move_at - lead));
        assert!(aims_p1(&table).is_empty());

        let (table, _) = aimed_after(think - lead);
        assert_eq!(table.timer(TimerKey::BotAim { player: P2 }), None);
        assert_eq!(aims_p1(&table), vec![Some(aim)]);
        assert_eq!(table.timer(TimerKey::BotMove { player: P2 }), Some(table.now + lead));

        let short = AIM_RELAY_INTERVAL_MS / 2;
        let (mut table, _) = aimed_after(think - short);
        assert!(aims_p1(&table).is_empty());
        assert_eq!(table.timer(TimerKey::BotMove { player: P2 }), Some(table.now + short));
        table.sleep(short);
        assert_eq!(table.log.len(), 1, "{:?}", table.nonces());
        assert!(aims_p1(&table).is_empty());
    }

    /// R645: the person turning active arms the bot's long-turn wait; the bot's turn and the end take it
    /// back.
    #[test]
    fn r645_a_persons_turn_arms_the_bots_long_turn_wait_and_its_own_turn_or_the_end_takes_it_back() {
        let (mut table, bot) = seated("seed-long-turn", true, false);
        let person = bot.opponent();
        let long_turn = TimerKey::BotLongTurn { player: bot };
        assert_eq!(table.timer(long_turn), Some(table.now + AI_EMOTE.long_turn_ms));
        table.act(person, "end-1", ActionBody::EndTurn);
        assert_eq!(table.active(), bot, "PREMISE: the bot's turn");
        assert_eq!(table.timer(long_turn), None);

        let (mut table, bot) = seated("seed-long-turn", true, false);
        let long_turn = TimerKey::BotLongTurn { player: bot };
        assert!(table.timer(long_turn).is_some(), "PREMISE");
        table.act(bot.opponent(), "gg", ActionBody::Concede);
        assert!(table.host.is_finished(), "PREMISE");
        assert_eq!(table.timer(long_turn), None);
    }

    /// R645: past `AI_EMOTE.long_turn_ms` of the person's turn the persona may emote: on some seed it does.
    /// R10197000: needs a turn longer than the wait.
    #[test]
    fn r645_a_persons_long_turn_may_earn_an_emote_from_the_bot() {
        let after_the_wait = |seed: &str| {
            let (mut table, bot) = seated(seed, true, false);
            table.end_turns_until(5);
            if table.active() == bot {
                table.end_turns_until(6);
            }
            assert!(turn_clock_ms(table.host.game().turn) > AI_EMOTE.long_turn_ms, "PREMISE");
            table.sleep(AI_EMOTE.long_turn_ms - 1);
            let before = table.emotes.len();
            table.sleep(1 + 3 * SECOND);
            table.emotes.len() - before
        };
        assert!(
            (0..100).any(|k| after_the_wait(&format!("seed-long-turn-{k}")) > 0),
            "no seed's bot emoted on a long turn"
        );
    }

    /// R645, R1452: a row the log writes after the stop arms no long-turn wait and asks no bot for a move.
    #[test]
    fn r645_a_row_written_after_the_stop_arms_no_wait_and_asks_no_bot() {
        let (mut table, bot) = seated("seed-stopped-row", true, false);
        let person = bot.opponent();
        let mulligan = table.decides[0].clone();
        decided(&mut table, &mulligan, BotChoice::nothing(0));
        table.sleep(BOT_THINK_MAX_MS);
        let asked = table.decides.len();
        table.holding_appends = true;
        table.feed(DuelEvent::Action {
            by: ActionBy::Home { home: person },
            nonce: "offer".to_string(),
            body: ActionBody::OfferDraw,
        });
        table.feed(DuelEvent::Stop);
        table.feed(DuelEvent::Logged { outcome: LogOutcome::Written });
        assert!(matches!(table.answer("offer"), ActionAnswer::Ack { .. }));
        assert_eq!(table.timer(TimerKey::BotLongTurn { player: bot }), None);
        assert_eq!(table.decides.len(), asked, "{:?}", &table.decides[asked..]);
    }

    fn seed_where(wanted: impl Fn(&jackioh_shared::bots::signals::RematchPlan) -> bool) -> String {
        (0..10_000)
            .map(|k| format!("seed-rematch-{k}"))
            .find(|seed| wanted(&rematch_plan(seed, P2, &BOT_REMATCH_FIT)))
            .expect("a seed whose bot plans so")
    }

    #[test]
    fn r639000_a_bot_lingers_after_a_ranked_game_offers_a_rematch_and_meets_a_persons_offer() {
        let seed = seed_where(|plan| plan.offers && plan.accepts);
        let plan = rematch_plan(&seed, P2, &BOT_REMATCH_FIT);
        let mut table = match_on(&seed, true, true);
        assert_eq!(table.host.presence(table.now), PerPlayer::new(true, true));
        let keep = table.keep_hand(P1);
        table.act(P1, "p1", keep);
        let request = table.decides[0].clone();
        let keep = table.keep_hand(P2);
        decided(&mut table, &request, chose(Some(keep)));
        let at = table.timer(TimerKey::BotMove { player: P2 }).expect("a think time");
        table.sleep(at - table.now);
        table.act(P1, "gg", ActionBody::Concede);
        assert_eq!(table.records.len(), 1);
        assert_eq!(table.host.presence(table.now), PerPlayer::new(true, true));
        assert_eq!(table.timer(TimerKey::BotOffer { player: P2 }), Some(table.now + plan.offer_after_ms));
        table.sleep(plan.offer_after_ms);
        assert_eq!(table.offers, vec![(P2, STAKE_NORMAL, false)]);
        table.feed(DuelEvent::RematchOffered { from: P1, stakes: STAKE_NORMAL });
        assert_eq!(table.timer(TimerKey::BotReply { player: P2 }), Some(table.now + plan.reply_ms));
        table.sleep(plan.reply_ms);
        assert_eq!(table.offers.last(), Some(&(P2, STAKE_NORMAL, true)));
        table.feed(DuelEvent::RematchOffered { from: P1, stakes: STAKE_NORMAL });
        assert!(table.timer(TimerKey::BotReply { player: P2 }).is_none());
        table.sleep(plan.linger_ms);
        assert!(table.host.presence(table.now).p2);
        table.feed(DuelEvent::RematchSent { home: P2 });
        assert!(!table.host.presence(table.now).p2);
    }

    fn conceded_to_the_bot(seed: &str) -> Table {
        let mut table = match_on(seed, true, true);
        let keep = table.keep_hand(P1);
        table.act(P1, "p1", keep);
        let request = table.decides[0].clone();
        let keep = table.keep_hand(P2);
        decided(&mut table, &request, chose(Some(keep)));
        let at = table.timer(TimerKey::BotMove { player: P2 }).expect("a think time");
        table.sleep(at - table.now);
        table.act(P1, "gg", ActionBody::Concede);
        assert_eq!(table.records.len(), 1);
        table
    }

    #[test]
    fn r3213000_a_bots_linger_ending_is_a_presence_change_unless_its_reply_is_on_its_way() {
        let seed = seed_where(|plan| plan.accepts);
        let plan = rematch_plan(&seed, P2, &BOT_REMATCH_FIT);
        let mut table = conceded_to_the_bot(&seed);
        let end = table.now;
        assert_eq!(table.timer(TimerKey::BotLeaves { player: P2 }), Some(end + plan.linger_ms));
        table.feed(DuelEvent::RematchOffered { from: P1, stakes: STAKE_NORMAL });
        table.sleep(plan.linger_ms.max(plan.reply_ms));
        assert_eq!(table.offers.last(), Some(&(P2, STAKE_NORMAL, true)));
        assert!(table.host.presence(table.now).p2);
        assert_eq!(table.presence_changes, 0);
        table.feed(DuelEvent::RematchSent { home: P2 });
        assert_eq!(table.presence_changes, 1);
        assert!(!table.host.presence(table.now).p2);

        let seed = seed_where(|plan| !plan.accepts);
        let plan = rematch_plan(&seed, P2, &BOT_REMATCH_FIT);
        let mut table = conceded_to_the_bot(&seed);
        table.sleep(plan.linger_ms - 1);
        assert_eq!(table.presence_changes, 0);
        assert!(table.host.presence(table.now).p2);
        table.sleep(1);
        assert_eq!(table.presence_changes, 1);
        assert!(!table.host.presence(table.now).p2);
    }

    /// R3213000: a bot's reply inside its linger, or past it after the stop, changes nothing about who is
    /// here.
    #[test]
    fn r3213000_a_reply_inside_the_linger_or_after_the_stop_changes_no_presence() {
        let seed = seed_where(|plan| plan.accepts && plan.reply_ms < plan.linger_ms);
        let plan = rematch_plan(&seed, P2, &BOT_REMATCH_FIT);
        let mut table = conceded_to_the_bot(&seed);
        table.feed(DuelEvent::RematchOffered { from: P1, stakes: STAKE_NORMAL });
        table.sleep(plan.reply_ms);
        assert_eq!(table.offers.last(), Some(&(P2, STAKE_NORMAL, true)));
        table.feed(DuelEvent::RematchSent { home: P2 });
        assert_eq!(table.presence_changes, 0);

        let seed = seed_where(|plan| plan.accepts);
        let plan = rematch_plan(&seed, P2, &BOT_REMATCH_FIT);
        let mut table = conceded_to_the_bot(&seed);
        table.feed(DuelEvent::RematchOffered { from: P1, stakes: STAKE_NORMAL });
        table.sleep(plan.linger_ms.max(plan.reply_ms));
        table.feed(DuelEvent::Stop);
        table.feed(DuelEvent::RematchSent { home: P2 });
        assert_eq!(table.presence_changes, 0);
    }

    #[test]
    fn r3103000_r639000_a_bot_that_does_not_pass_for_a_person_stays_for_no_rematch() {
        let seed = seed_where(|plan| plan.offers && plan.accepts);
        let mut table = match_on(&seed, false, true);
        table.act(P1, "gg", ActionBody::Concede);
        assert_eq!(table.records.len(), 1);
        assert!(table.timer(TimerKey::BotOffer { player: P2 }).is_none());
        assert!(!table.host.presence(table.now).p2);
        table.feed(DuelEvent::RematchOffered { from: P1, stakes: STAKE_NORMAL });
        assert!(table.timer(TimerKey::BotReply { player: P2 }).is_none());
    }

    #[test]
    fn r641000_a_series_game_and_a_game_between_two_bots_offer_no_rematch() {
        let mut series = setup(opening("bot-2"));
        series.ranked = true;
        series.series_game = true;
        series.bots = PerPlayer::new(None, Some(bot_seat(true)));
        let mut table = Table::new(series);
        table.connect(P1);
        table.feed(DuelEvent::Arm);
        table.act(P1, "gg", ActionBody::Concede);
        assert_eq!(table.records.len(), 1);
        assert!(table.timer(TimerKey::BotOffer { player: P2 }).is_none());
        assert!(!table.host.presence(table.now).p2);
    }

    #[test]
    fn r3103000_r639000_a_bot_that_passes_for_a_person_may_let_its_turn_clock_run_out_and_one_that_does_not_never_does()
     {
        let mut probe = match_on("seed-probe", false, true);
        probe.through_the_mulligans();
        let first = probe.host.game().turn + i32::from(probe.active() != P2);
        let seed = (0..10_000)
            .map(|k| format!("seed-idle-{k}"))
            .find(|seed| idles_turn(seed, P2, first, &BOT_TIMEOUT_FIT))
            .expect("a seed whose bot idles on that turn");
        let owes_a_move_on_its_own_turn = |hidden: bool| {
            let mut table = match_on(&seed, hidden, true);
            let mulligan = table.decides[0].clone();
            table.through_the_mulligans();
            decided(&mut table, &mulligan, BotChoice::nothing(0));
            if table.active() != P2 {
                table.act(P1, "p1-end", ActionBody::EndTurn);
            }
            assert_eq!((table.active(), table.host.game().turn), (P2, first));
            table.decides.iter().any(|request| request.own_turn_start && request.turn == first)
        };
        assert!(!owes_a_move_on_its_own_turn(true));
        assert!(owes_a_move_on_its_own_turn(false));
    }

    fn emotes_after_the_mulligans(seed: &str, hidden: bool) -> (Vec<(PlayerId, EmoteId)>, i64) {
        let mut table = match_on(seed, hidden, true);
        let before = table.now;
        table.through_the_mulligans();
        table.sleep(10 * SECOND);
        let at = table.now - before;
        (table.emotes, at)
    }

    #[test]
    fn r3103000_r645_a_bot_that_passes_for_a_person_emotes_by_its_persona_after_a_delay_and_one_that_does_not_never_does()
     {
        let sent = (0..60)
            .map(|k| format!("seed-chat-{k}"))
            .find(|seed| !emotes_after_the_mulligans(seed, true).0.is_empty())
            .expect("a seed whose bot greets after the mulligan");
        let (emotes, _) = emotes_after_the_mulligans(&sent, true);
        assert!(emotes.iter().all(|(home, _)| *home == P2));
        let mut table = match_on(&sent, true, true);
        table.through_the_mulligans();
        assert!(table.emotes.is_empty(), "no emote before its delay");
        let due = table.timer(TimerKey::BotEmote { player: P2 }).expect("an emote is due");
        assert!(due >= table.now + 800, "{due} {}", table.now);
        assert!(emotes_after_the_mulligans(&sent, false).0.is_empty());
    }

    #[test]
    fn r645_a_persons_emote_may_earn_the_bot_a_reply_unless_the_pair_is_muted() {
        let reply = |seed: &str, muted: bool| {
            let mut table = match_on(seed, true, true);
            table.through_the_mulligans();
            table.sleep(10 * SECOND);
            table.emotes.clear();
            if muted {
                table.feed(DuelEvent::EmotesMuted);
            }
            table.feed(DuelEvent::Emote { home: P1, emote: EmoteId::Greetings });
            table.sleep(10 * SECOND);
            table.emotes
        };
        let seed = (0..60)
            .map(|k| format!("seed-reply-{k}"))
            .find(|seed| !reply(seed, false).is_empty())
            .expect("a seed whose bot answers a greeting");
        assert_eq!(reply(&seed, false).iter().map(|(home, _)| *home).collect::<Vec<_>>(), vec![P2]);
        assert!(reply(&seed, true).is_empty());
    }
}

mod the_checkpoint {
    use super::*;

    #[test]
    fn a_host_resumes_from_its_state_as_json_and_steps_as_the_original_does() {
        let mut table = Table::new(setup(opening("save-1")));
        table.connect_both();
        table.arm_past_the_mulligans();
        table.feed(DuelEvent::Aim { home: P1, aim: None });
        let json = serde_json::to_string(&table.host).expect("the host serializes");
        let mut resumed: DuelHost = serde_json::from_str(&json).expect("the host reads back");
        assert_eq!(resumed, table.host);
        let event = DuelEvent::Action {
            by: ActionBy::Home { home: table.active() },
            nonce: "end".to_string(),
            body: ActionBody::EndTurn,
        };
        let theirs = resumed.step(event.clone(), table.now);
        let ours = table.host.step(event, table.now);
        assert_eq!(serde_json::to_value(&theirs).unwrap(), serde_json::to_value(&ours).unwrap());
        assert_eq!(resumed, table.host);
    }

    #[test]
    fn events_and_outputs_read_back_from_json() {
        let event = DuelEvent::Decided {
            home: P2,
            version: 4,
            turn: 2,
            choice: BotChoice {
                body: Some(ActionBody::EndTurn),
                ai_cursor: 1,
                legal_count: 3,
                lethal: false,
                aim: None,
            },
        };
        let json = serde_json::to_string(&event).expect("event");
        assert_eq!(serde_json::from_str::<DuelEvent>(&json).expect("read"), event);
        let output = DuelOutput::Timer {
            command: TimerCommand::Set { key: TimerKey::Grace { player: P1 }, id: 3, at: 99 },
        };
        let json = serde_json::to_string(&output).expect("output");
        assert_eq!(serde_json::from_str::<DuelOutput>(&json).expect("read"), output);
        let expiry = ClockExpiry::Grace { player: P2 };
        assert_eq!(
            serde_json::from_str::<ClockExpiry>(&serde_json::to_string(&expiry).unwrap()).unwrap(),
            expiry
        );
    }

    /// Design rule 3, `arm`'s README row: a host made from its JSON elsewhere keeps the saved timer ids, so
    /// `arm` sets no timer for a clock already running (implicit-states §13 T17).
    #[test]
    fn a_host_made_from_its_json_elsewhere_is_set_no_clock_timer_by_arm() {
        let table = Table::past_the_mulligans(setup(opening("save-2")));
        assert!(table.timer(TimerKey::Turn).is_some());
        let json = serde_json::to_string(&table.host).expect("the host serializes");
        let resumed: DuelHost = serde_json::from_str(&json).expect("the host reads back");
        let mut elsewhere = Table::of(resumed);
        elsewhere.now = table.now;
        elsewhere.feed(DuelEvent::Arm);
        assert!(elsewhere.timers.is_empty(), "{:?}", elsewhere.timers);
        elsewhere.sleep(2 * turn_clock_ms(1));
        assert!(elsewhere.log.is_empty(), "{:?}", elsewhere.nonces());
    }
}

mod the_forecast {
    use super::*;
    use jackioh_engine::testkit::{Value, json, scenario};
    use jackioh_engine::{CombatForecast, PLAYER_IDS};

    struct Sent {
        state: GameState,
        target: String,
        legal: Vec<ActionBody>,
        forecast: Option<CombatForecast>,
    }

    fn sent_to_p1(options: Value) -> Sent {
        jackioh_cards::register_all();
        let built = scenario(options);
        let target = built.unit(P2, 1).expect("p2's unit").id;
        let state = built.state().clone();
        let mut table = Table::armed(setup(state.clone()));
        table.connect(P1);
        let (legal, forecast) = table
            .sent
            .p1
            .iter()
            .rev()
            .find_map(|message| match message {
                SeatMessage::View { legal, forecast, .. } => Some((legal.clone(), forecast.clone())),
                _ => None,
            })
            .expect("p1 is sent a view");
        Sent { state, target, legal, forecast }
    }

    #[test]
    fn r3477000_a_seats_view_carries_the_forecast_and_reads_no_hidden_card() {
        let side = |hand: &str, backrow: &str, library: [&str; 2]| json!({ "field": ["core-008"], "hand": [hand], "backrow": [backrow], "library": library });
        let plain = json!({
            "seed": "r3477000",
            "active": "p1",
            "p1": { "field": ["core-011"], "library": ["core-008", "core-011"] },
            "p2": side("core-008", "core-041", ["core-041", "core-008"]),
        });
        let hidden = json!({
            "seed": "r3477000",
            "active": "p1",
            "p1": { "field": ["core-011"], "library": ["core-011", "core-008"] },
            "p2": side("core-041", "core-060", ["core-008", "core-041"]),
        });
        let plain = sent_to_p1(plain);
        let hidden = sent_to_p1(hidden);
        assert_ne!(
            serde_json::to_value(&plain.state).unwrap(),
            serde_json::to_value(&hidden.state).unwrap(),
            "the premise: the two states differ"
        );
        assert_eq!(
            jackioh_engine::view_for(&plain.state, P1),
            jackioh_engine::view_for(&hidden.state, P1),
            "the premise: p1 is shown the same board"
        );
        let forecast = plain.forecast.expect("R3477000: a seat's view carries its forecast");
        assert_eq!(Some(&forecast), hidden.forecast.as_ref());
        assert_eq!(forecast, jackioh_engine::combat_forecast(&plain.state, P1));
        let attacks: Vec<(String, String)> = plain
            .legal
            .iter()
            .filter_map(|body| match body {
                ActionBody::Attack { attacker_id, target_id } => {
                    Some((attacker_id.clone(), target_id.clone()))
                }
                _ => None,
            })
            .collect();
        let forecast_ids: Vec<(String, String)> = forecast
            .attacks
            .iter()
            .map(|entry| (entry.attacker_id.clone(), entry.target_id.clone()))
            .collect();
        assert_eq!(forecast_ids, attacks);
        let trade = forecast
            .attacks
            .iter()
            .find(|entry| entry.target_id == plain.target)
            .expect("Tempo Timmy may attack Mr. Vanilla");
        assert_eq!((trade.dealt, trade.taken), (3, 4));
        assert!(!trade.kills && !trade.survives);
    }

    #[test]
    fn r3477000_a_view_the_machine_pushes_mid_game_carries_the_forecast_of_its_seat() {
        let mut table = Table::armed(setup(opening("r3477000-opening")));
        table.connect_both();
        table.through_the_mulligans();
        for home in PLAYER_IDS {
            let views: Vec<&SeatMessage> = table.sent[home]
                .iter()
                .filter(|message| matches!(message, SeatMessage::View { .. }))
                .collect();
            assert!(!views.is_empty());
            for message in views {
                let SeatMessage::View { view, forecast, .. } = message else { unreachable!() };
                assert_eq!(view.viewer, home);
                assert!(forecast.is_some(), "R3477000: every seat's view carries a forecast");
            }
        }
        let active = table.active();
        let Some(SeatMessage::View { forecast, .. }) =
            table.sent[active].iter().rev().find(|message| matches!(message, SeatMessage::View { .. }))
        else {
            unreachable!()
        };
        assert_eq!(forecast.as_ref(), Some(&jackioh_engine::combat_forecast(table.host.game(), active)));
    }
}

mod reads_and_stops {
    use super::*;

    fn playing(seed: &str) -> Table {
        let mut table = Table::new(setup(opening(seed)));
        table.connect_both();
        table.feed(DuelEvent::Arm);
        table
    }

    /// R268: the mulligan timeouts, one per seat owing, run in turn, each logged before the next is reduced;
    /// a stop between them dispatches the second to no one.
    #[test]
    fn r268_a_stop_between_the_mulligan_timeouts_dispatches_no_more_of_them() {
        let mut table = playing("stop-between-timeouts");
        let expired = |table: &Table| {
            table.notes.iter().filter(|note| matches!(note, HostNote::ClockExpired { .. })).count()
        };
        table.holding_appends = true;
        table.sleep(mulligan_ms());
        assert_eq!(expired(&table), 1, "PREMISE: the first seat's timeout awaits its row");
        table.feed(DuelEvent::Stop);
        table.feed(DuelEvent::Logged { outcome: LogOutcome::Written });
        assert!(table.host.is_stopped());
        assert_eq!(expired(&table), 1, "{:?}", table.notes);
    }

    /// R268, R776000: a grace running out while the first mulligan timeout awaits its row leaves the timeouts
    /// owed: it is retried, and once the row lands the second seat times out too (implicit-states §13 T4).
    #[test]
    fn r268_a_grace_running_out_between_the_mulligan_timeouts_still_times_out_the_second_seat() {
        let mut table = playing("grace-between-timeouts");
        table.feed(DuelEvent::Left { home: P2 });
        table.feed(DuelEvent::Disconnected { home: P2 });
        table.holding_appends = true;
        table.sleep(mulligan_ms());
        table.sleep(grace_ms() - mulligan_ms());
        assert_eq!(
            table.timer(TimerKey::Grace { player: P2 }),
            Some(table.now + MATCH_SERVER_ACTION_RETRY_MS),
            "the grace that ran out behind the held row is tried again"
        );
        table.connect(P2);
        table.holding_appends = false;
        table.feed(DuelEvent::Logged { outcome: LogOutcome::Written });
        assert_eq!(table.nonces(), vec!["srv-mulligan-2"]);
        assert!(table.host.game().turn >= 1, "{:?}", table.notes);
        assert!(table.records.is_empty(), "{:?}", table.records);
    }

    #[test]
    fn the_hosts_reads_name_its_match_its_newest_nonce_and_its_state() {
        let mut table = playing("reads-1");
        assert_eq!(table.host.match_id(), "match-1");
        assert_eq!(table.host.last_nonce(), None);
        assert!(!table.host.is_finished() && !table.host.is_voided() && !table.host.is_stopped());
        table.through_the_mulligans();
        assert_eq!(table.host.last_nonce(), Some("m-1"));
    }

    /// R738, §9.5: after the stop a leaving seat takes back no arrow, and a dropped socket tells of no grace.
    #[test]
    fn s9_5_a_seat_leaving_or_dropping_after_the_stop_tells_the_other_seat_nothing() {
        let mut table = playing("stopped-1");
        table.through_the_mulligans();
        let me = table.active();
        table.feed(DuelEvent::Aim {
            home: me,
            aim: Some(Aim {
                source: AimEnd::Hero { player: me },
                target: Some(AimEnd::Hero { player: me.opponent() }),
            }),
        });
        table.feed(DuelEvent::Stop);
        let told = (table.sent.p1.len(), table.sent.p2.len());
        table.feed(DuelEvent::Left { home: me });
        table.feed(DuelEvent::Left { home: me.opponent() });
        table.feed(DuelEvent::Disconnected { home: me.opponent() });
        assert_eq!((table.sent.p1.len(), table.sent.p2.len()), told);
        table.feed(DuelEvent::Aim {
            home: me,
            aim: Some(Aim { source: AimEnd::Hero { player: me }, target: None }),
        });
        assert_eq!(table.timer(TimerKey::Aim { player: me }), None);
    }

    #[test]
    fn r738_a_held_aim_is_due_an_interval_after_the_last_relayed() {
        let mut table = playing("aim-held-1");
        table.through_the_mulligans();
        let me = table.active();
        let aim = |target: Option<AimEnd>| DuelEvent::Aim {
            home: me,
            aim: Some(Aim { source: AimEnd::Hero { player: me }, target }),
        };
        let relayed_at = table.now;
        table.feed(aim(Some(AimEnd::Hero { player: me.opponent() })));
        table.sleep(10);
        table.feed(aim(None));
        assert_eq!(table.timer(TimerKey::Aim { player: me }), Some(relayed_at + AIM_RELAY_INTERVAL_MS));
    }

    /// R9584000: no countdown runs until a socket attaches, so a rebuilt host's first clock write clears the
    /// stored deadline.
    #[test]
    fn r9584000_a_rebuilt_host_stores_no_grace_until_the_first_attach() {
        let mut stored = initial_clocks(EPOCH);
        stored.grace_deadline.p2 = Some(EPOCH + 10 * SECOND);
        let mut rebuilt = setup(opening("here-6"));
        rebuilt.clocks = stored;
        let table = Table::armed(rebuilt);
        assert!(!table.persisted.is_empty(), "the rebuilt host wrote its clocks");
        assert!(
            table.persisted.iter().all(|clocks| clocks.grace_deadline == PerPlayer::new(None, None)),
            "{:?}",
            table.persisted
        );
    }

    /// MD-D29, R1127: while an acting card of the other seat hears emotes (p2's Radiant Pareto Optimality),
    /// an emote is also an engine action under a server nonce.
    #[test]
    fn r1127_an_emote_a_card_hears_is_played_and_logged() {
        jackioh_cards::register_all();
        let built = jackioh_engine::testkit::scenario(jackioh_engine::testkit::json!({
            "seed": "r1127",
            "active": "p1",
            "p1": { "hand": ["core-008"], "library": ["core-008", "core-020"] },
            "p2": { "field": [{ "def": "meditative-071", "radiant": true }], "library": ["core-008"] },
        }));
        let mut table = Table::armed(setup(built.state().clone()));
        table.connect_both();
        let emote = table
            .host
            .legal(P1)
            .into_iter()
            .find_map(|body| match body {
                ActionBody::Emote { emote } => Some(emote),
                _ => None,
            })
            .expect("PREMISE: p2's Radiant Pareto Optimality hears p1's emotes");
        table.feed(DuelEvent::Emote { home: P1, emote });
        assert!(
            table.log.iter().any(|(_, action)| action.body == ActionBody::Emote { emote }),
            "{:?}",
            table.log
        );
    }

    /// R265, R266: once the mulligan window closes, neither seat is told the other still owes one.
    #[test]
    fn r265_the_window_closing_tells_no_seat_the_other_owes() {
        let mut table = playing("window-1");
        let keep = table.keep_hand(P1);
        table.act(P1, "m-0", keep);
        let told = (table.sent.p1.len(), table.sent.p2.len());
        let keep = table.keep_hand(P2);
        table.act(P2, "m-1", keep);
        let owes = |sent: &[SeatMessage]| {
            sent.iter().any(|message| matches!(message, SeatMessage::PromptForOpponent { .. }))
        };
        assert!(!(owes(&table.sent.p1[told.0..]) && owes(&table.sent.p2[told.1..])));
    }

    /// R79, R268: a host made for a match already finished logs nothing when its clocks run out.
    #[test]
    fn r79_a_finished_matchs_clocks_running_out_log_nothing() {
        let mut finished = setup(opening("finished-1"));
        finished.finished = true;
        let mut table = Table::new(finished);
        table.sleep(MATCH_CEILING_MINUTES * MINUTE);
        assert!(table.log.is_empty(), "{:?}", table.nonces());
    }
}

/// R2739001: a seat's choice hover over a prompt open in the game (#3513).
mod the_choice_hover {
    use super::*;
    use jackioh_engine::testkit::{json, scenario};

    /// p1, to act, holds core-007, whose Discover (§10.6) is played and its prompt open.
    fn asking() -> Table {
        jackioh_cards::register_all();
        let built = scenario(json!({
            "seed": "r2739001",
            "active": "p1",
            "p1": { "hand": ["core-007"], "mana": 1, "library": ["core-008", "core-020"] },
            "p2": { "library": ["core-008"] },
        }));
        let card = built.hand(P1)[0].id.clone();
        let mut table = Table::armed(setup(built.state().clone()));
        table.connect_both();
        let play = table
            .host
            .legal(P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Play { instance_id, .. } if *instance_id == card))
            .expect("core-007 is playable");
        let answer = table.act(P1, "play-007", play);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        assert!(
            table.host.game().pending.as_ref().is_some_and(|pending| pending.player_id == P1),
            "PREMISE: the Discover asks p1"
        );
        table
    }

    fn hovers(sent: &[SeatMessage]) -> Vec<Option<i32>> {
        sent.iter()
            .filter_map(|message| match message {
                SeatMessage::ChoiceHover { from: P1, index } => Some(*index),
                _ => None,
            })
            .collect()
    }

    /// §10.6, R2739001: the prompt goes to the seat it asks; a hover reaches the other seat at once or after
    /// the relay interval, and answering clears the outline.
    #[test]
    fn r2739001_a_hover_is_relayed_held_out_its_interval_and_cleared_with_its_prompt() {
        let mut table = asking();
        assert!(
            table
                .sent
                .p1
                .iter()
                .any(|message| matches!(message, SeatMessage::PromptForYou { player: P1, .. }))
        );
        let relayed_at = table.now;
        table.feed(DuelEvent::Hover { home: P1, index: Some(0) });
        assert_eq!(hovers(&table.sent.p2), vec![Some(0)]);
        table.sleep(10);
        table.feed(DuelEvent::Hover { home: P1, index: Some(1) });
        assert_eq!(hovers(&table.sent.p2), vec![Some(0)]);
        assert_eq!(table.timer(TimerKey::Hover { player: P1 }), Some(relayed_at + AIM_RELAY_INTERVAL_MS));
        table.sleep(AIM_RELAY_INTERVAL_MS);
        assert_eq!(hovers(&table.sent.p2), vec![Some(0), Some(1)]);
        let answer = table
            .host
            .legal(P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Answer { .. }))
            .expect("the prompt has an answer");
        table.act(P1, "answer-007", answer);
        assert!(table.host.game().pending.is_none(), "PREMISE: the prompt is answered");
        assert_eq!(hovers(&table.sent.p2), vec![Some(0), Some(1), None]);
    }

    /// R2739001: a hover over an index the prompt does not offer is dropped silently, though the prompt is open.
    #[test]
    fn r2739001_a_hover_past_the_prompts_options_is_dropped_silently() {
        let mut table = asking();
        let told = table.sent.p2.len();
        table.feed(DuelEvent::Hover { home: P1, index: Some(99) });
        assert!(hovers(&table.sent.p2[told..]).is_empty(), "{:?}", &table.sent.p2[told..]);
        assert_eq!(table.timer(TimerKey::Hover { player: P1 }), None);
    }

    /// R2739001: after the stop, a hover inside the relay interval is not held for later.
    #[test]
    fn r2739001_a_hover_after_the_stop_is_not_held() {
        let mut table = asking();
        table.feed(DuelEvent::Hover { home: P1, index: Some(0) });
        table.sleep(5);
        table.feed(DuelEvent::Stop);
        table.sleep(5);
        table.feed(DuelEvent::Hover { home: P1, index: Some(1) });
        assert_eq!(table.timer(TimerKey::Hover { player: P1 }), None);
    }
}

/// Scripted 0-cost Quickdraw cards on the real catalog (as `crates/server/tests/support/engine.rs`): a Glitch
/// forced to swap the seats (R677), one forced to void the game (R679), a Field Spell whose turn's end panics
/// (R1253000).
mod scripted {
    use super::*;
    use indexmap::IndexMap;
    use jackioh_engine::game_over::end_game;
    use jackioh_engine::prelude::json_as;
    use jackioh_engine::script::Effect;
    use jackioh_engine::testkit::{register_catalog, register_scripts};
    use jackioh_engine::wire::{GameEvent, GlitchOutcome};
    use jackioh_engine::{CardDef, CardScripts, Script, StaticFlags, hook};
    use serde_json::json;

    const SWAP: &str = "test-glitch-swap";
    const VOID: &str = "test-glitch-void";
    const PANICS_AT_TURN_END: &str = "test-panics-at-turn-end";
    const FILLER: &str = "test-card-";
    const FIRST_INDEX: i32 = 9001;

    fn def(id: &str, index: i32, card_type: &str, text: &str) -> CardDef {
        json_as(json!({
            "id": id,
            "index": index.to_string(),
            "name": format!("{id} (duel tests)"),
            "set": "Core",
            "type": card_type,
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 0,
            "base": { "keywords": [], "text": text },
            "radiant": { "keywords": [], "text": text },
        }))
    }

    fn quickdraw() -> Option<StaticFlags> {
        Some(StaticFlags { quickdraw: Some(true), ..StaticFlags::default() })
    }

    fn glitch(outcome: GlitchOutcome) -> Script {
        Script {
            static_flags: quickdraw(),
            cry: Some(hook(move |_ctx| {
                vec![Effect::new("test-glitch", move |ctx| {
                    ctx.sink.events.push(GameEvent::Glitched { player: ctx.controller, outcome });
                    if outcome == GlitchOutcome::Void {
                        end_game(&mut ctx.sink, Winner::Draw, GameOverReason::Voided);
                    } else {
                        ctx.sink.state.seat_swaps = Some(ctx.sink.state.seat_swaps.unwrap_or(0) + 1);
                    }
                })]
            })),
            ..Script::default()
        }
    }

    fn install() {
        jackioh_cards::register_all();
        let mut defs = jackioh_cards::CATALOG.clone();
        let mut scripts: IndexMap<String, CardScripts> = jackioh_cards::scripts_of();
        let panics = Script {
            static_flags: quickdraw(),
            end_of_turn: Some(hook(|_ctx| panic!("test-panics-at-turn-end: the turn's end panicked"))),
            ..Script::default()
        };
        let mut cards = vec![
            (SWAP.to_string(), "Spell", "Quickdraw. Glitch: swap.", glitch(GlitchOutcome::Swap)),
            (VOID.to_string(), "Spell", "Quickdraw. Glitch: void.", glitch(GlitchOutcome::Void)),
            (PANICS_AT_TURN_END.to_string(), "Field Spell", "Quickdraw. End of turn: panics.", panics),
        ];
        for n in 0..DECK_SIZE {
            cards.push((format!("{FILLER}{n}"), "Spell", "Does nothing.", Script::default()));
        }
        for (index, (id, card_type, text, script)) in (FIRST_INDEX..).zip(cards) {
            defs.insert(id.clone(), def(&id, index, card_type, text));
            scripts.insert(id, CardScripts { base: script.clone(), radiant: script });
        }
        register_catalog(defs);
        register_scripts(scripts);
    }

    fn deck(card: &str) -> Vec<String> {
        let mut deck = vec![card.to_string()];
        deck.extend((1..DECK_SIZE).map(|n| format!("{FILLER}{n}")));
        deck
    }

    fn holding(seed: &str, card: &str) -> Table {
        install();
        let options = serde_json::from_value(json!({ "seed": seed, "decks": [deck(card), deck(card)] }))
            .expect("create options");
        let begun = jackioh_engine::begin_game(&jackioh_engine::create_game(&options));
        assert!(begun.error.is_none(), "{:?}", begun.error);
        let mut table = Table::new(setup(begun.state));
        table.connect_both();
        table.arm_past_the_mulligans();
        table
    }

    fn play(table: &mut Table, card: &str, nonce: &str) -> PlayerId {
        let holder = table.active();
        let body = {
            let game = table.host.game();
            table
                .host
                .legal(holder)
                .into_iter()
                .find(|body| {
                    matches!(body, ActionBody::Play { instance_id, .. }
                        if jackioh_engine::state::find_instance(game, instance_id)
                            .is_some_and(|held| held.def_id == card))
                })
                .unwrap_or_else(|| panic!("{holder} cannot play {card}"))
        };
        let answer = table.act(holder, nonce, body);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        holder
    }

    /// R677: a Glitch swap moves the away account's grace, restarted, to its new seat, and clears the other.
    #[test]
    fn r677_a_swap_moves_the_away_accounts_grace_to_the_seat_it_plays_now() {
        let mut table = holding("duel-swap", SWAP);
        let holder = table.active();
        let away = holder.opponent();
        table.feed(DuelEvent::Left { home: away });
        table.feed(DuelEvent::Disconnected { home: away });
        assert!(table.host.clocks().grace_deadline[away].is_some());
        table.sleep(SECOND);
        play(&mut table, SWAP, "swap");
        assert_eq!(table.host.game().seat_swaps, Some(1), "PREMISE: the seats swapped");
        let grace = table.host.clocks().grace_deadline;
        assert_eq!(grace[holder], Some(table.now + grace_ms()), "{grace:?}");
        assert_eq!(grace[away], None, "{grace:?}");
    }

    #[test]
    fn r679_a_voided_game_is_voided_and_records_nothing() {
        let mut table = holding("duel-void", VOID);
        play(&mut table, VOID, "void");
        assert_eq!(table.voids, 1);
        assert!(table.host.is_voided());
        assert!(table.records.is_empty());
    }

    /// R1253000, R112: a clock action whose `reduce` panics ends the match as a ceiling draw, and an aim held
    /// for the relay is never sent after it (R738).
    #[test]
    fn r1253000_a_clock_action_that_panics_ends_the_match_as_a_ceiling_draw_and_relays_nothing_after() {
        let mut table = holding("duel-panics", PANICS_AT_TURN_END);
        let holder = play(&mut table, PANICS_AT_TURN_END, "field");
        let due = table.timer(TimerKey::Turn).expect("the turn clock runs");
        let aim = |target: Option<AimEnd>| Some(Aim { source: AimEnd::Hero { player: holder }, target });
        table.sleep(due - table.now - AIM_RELAY_INTERVAL_MS / 2);
        table.feed(DuelEvent::Aim {
            home: holder,
            aim: aim(Some(AimEnd::Hero { player: holder.opponent() })),
        });
        table.sleep(AIM_RELAY_INTERVAL_MS / 4);
        table.feed(DuelEvent::Aim { home: holder, aim: aim(None) });
        let receiver = &table.sent[holder.opponent()];
        let relayed = receiver.iter().filter(|message| matches!(message, SeatMessage::Aim { .. })).count();
        table.sleep(AIM_RELAY_INTERVAL_MS);
        assert_eq!(table.ceiling_draws, 1);
        assert!(table.host.is_finished());
        let after = table.sent[holder.opponent()]
            .iter()
            .filter(|message| matches!(message, SeatMessage::Aim { .. }))
            .count();
        assert_eq!(after, relayed, "an aim was relayed after the draw");
    }

    /// p1, on turn, holds core-007 (a Discover, §10.6) and the panicking Field Spell in its backrow; p2 is a
    /// person or, with `bot`, a bot passing for one whose persona watches p1 (R645).
    fn a_panicking_turn(seed: &str, bot: bool) -> Table {
        install();
        let built = jackioh_engine::testkit::scenario(json!({
            "seed": "duel-panics-turn",
            "active": "p1",
            "p1": {
                "hand": ["core-007"],
                "mana": 1,
                "library": ["core-008", "core-020"],
                "backrow": [{ "def": PANICS_AT_TURN_END, "faceUp": true }],
            },
            "p2": { "library": ["core-008"] },
        }));
        let mut setup = setup(built.state().clone());
        setup.seed = seed.to_string();
        if bot {
            setup.bots = PerPlayer::new(
                None,
                Some(BotSeat { strength: 2, speed: 1.0, persona: PersonaName::Balanced, hidden: true }),
            );
        }
        let mut table = Table::new(setup);
        table.connect(P1);
        if !bot {
            table.connect(P2);
        }
        table.feed(DuelEvent::Arm);
        table
    }

    fn play_the_discover(table: &mut Table) {
        let play = table
            .host
            .legal(P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Play { .. }))
            .expect("core-007 is playable");
        let answer = table.act(P1, "play-007", play);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        assert!(
            table.host.game().pending.as_ref().is_some_and(|pending| pending.player_id == P1),
            "PREMISE: the Discover asks p1"
        );
    }

    fn hovers(sent: &[SeatMessage]) -> Vec<Option<i32>> {
        sent.iter()
            .filter_map(|message| match message {
                SeatMessage::ChoiceHover { from: P1, index } => Some(*index),
                _ => None,
            })
            .collect()
    }

    /// R1253000, R2739001: the turn clock's timeout answers p1's Discover and runs the panicking turn's end:
    /// a ceiling draw, and the held choice hover is never sent (R738).
    #[test]
    fn r1253000_a_hover_held_for_the_relay_is_never_sent_after_the_ceiling_draw() {
        let mut table = a_panicking_turn("duel-panics-hover", false);
        let due = table.timer(TimerKey::Turn).expect("the turn clock runs");
        play_the_discover(&mut table);
        table.sleep(due - table.now - AIM_RELAY_INTERVAL_MS / 2);
        table.feed(DuelEvent::Hover { home: P1, index: Some(0) });
        table.sleep(AIM_RELAY_INTERVAL_MS / 4);
        table.feed(DuelEvent::Hover { home: P1, index: Some(1) });
        assert_eq!(hovers(&table.sent.p2), vec![Some(0)]);
        assert!(
            table.timer(TimerKey::Hover { player: P1 }).is_some_and(|at| at > due),
            "PREMISE: the hover is held past the clock"
        );
        table.sleep(AIM_RELAY_INTERVAL_MS);
        assert_eq!(table.ceiling_draws, 1);
        assert!(table.host.is_finished());
        assert_eq!(hovers(&table.sent.p2), vec![Some(0)], "a hover was relayed after the draw");
    }

    /// R1253000, R645: a bot's reaction to a long turn never goes out after the ceiling draw. p1 plays the
    /// Discover just before the first long-turn wait ends, re-arming it past the turn clock; twenty seeds
    /// hold it, as the persona reacts on some.
    #[test]
    fn r1253000_a_long_turn_wait_left_running_earns_no_emote_after_the_ceiling_draw() {
        for k in 0..20 {
            let seed = format!("duel-panics-turn-{k}");
            let mut table = a_panicking_turn(&seed, true);
            let due = table.timer(TimerKey::Turn).expect("the turn clock runs");
            let long_turn = TimerKey::BotLongTurn { player: P2 };
            table.sleep(AI_EMOTE.long_turn_ms - 5 * SECOND);
            play_the_discover(&mut table);
            let reacts_at = table.timer(long_turn).expect("the long-turn wait runs");
            assert!(reacts_at > due, "PREMISE: the wait ends after the clock");
            table.sleep(due - table.now - SECOND);
            assert_eq!(
                table.timer(TimerKey::BotEmote { player: P2 }),
                None,
                "PREMISE: no emote of the bot's still waits"
            );
            let emotes = table.emotes.len();
            table.sleep(reacts_at - table.now + 10 * SECOND);
            assert_eq!(table.ceiling_draws, 1, "{seed}");
            assert!(table.host.is_finished(), "{seed}");
            assert_eq!(table.emotes.len(), emotes, "{seed}: {:?}", &table.emotes[emotes..]);
        }
    }
}

mod the_sequence {
    use super::*;
    use jackioh_engine::testkit::{json, scenario};

    const COMPETITION: &str = "meditativeplus-020";

    /// R1563006: the sequence clock's expiry answers Stop for the open question's player, nothing for the
    /// other.
    #[test]
    fn r1563006_a_sequence_expiry_answers_stop_for_the_question_holder_only() {
        jackioh_cards::register_all();
        let built = scenario(json!({
            "seed": "r1563006-duel",
            "active": "p1",
            "p1": { "hand": [COMPETITION], "mana": 10, "library": ["core-008", "core-020"] },
            "p2": { "library": ["core-008"] },
        }));
        let card = built.hand(P1)[0].id.clone();
        let mut table = Table::armed(setup(built.state().clone()));
        table.connect_both();
        let play = table
            .host
            .legal(P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Play { instance_id, .. } if *instance_id == card))
            .expect("KY's Competition is playable");
        let answer = table.act(P1, "play-competition", play);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        let stop =
            jackioh_engine::prompts::stop_answer(table.host.game()).expect("PREMISE: a question is open");
        assert_eq!(table.host.server_actions_for(ClockExpiry::Sequence { player: P1 }), vec![(P1, stop)]);
        assert!(table.host.server_actions_for(ClockExpiry::Sequence { player: P2 }).is_empty());
    }
}

mod the_kept_views {
    use super::*;

    fn begun(seed: &str, connect: &[PlayerId]) -> Table {
        let mut table = Table::new(setup(opening(seed)));
        for home in connect {
            table.connect(*home);
        }
        table.arm_past_the_mulligans();
        table
    }

    fn end_turn(table: &mut Table, nonce: &str) {
        let home = table.active();
        let answer = table.act(home, nonce, ActionBody::EndTurn);
        assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
    }

    fn last_view(table: &Table, home: PlayerId) -> PlayerView {
        table.sent[home]
            .iter()
            .rev()
            .find_map(|message| match message {
                SeatMessage::View { view, .. } => Some((**view).clone()),
                _ => None,
            })
            .expect("a view was sent")
    }

    #[test]
    fn pushed_hands_over_the_views_it_sent() {
        let mut table = begun("kept-1", &[P1, P2]);
        end_turn(&mut table, "end-1");
        let views = table.pushed.last().expect("a change was pushed");
        for home in [P1, P2] {
            let pushed = views[home].as_ref().expect("a connected seat is pushed its view");
            assert_eq!(**pushed, last_view(&table, home));
            assert_eq!(**pushed, table.host.view_for(table.host.playing(home), table.now));
        }
    }

    #[test]
    fn r10440000_a_pushed_view_carries_its_steps() {
        let mut table = begun("trail-1", &[P1, P2]);
        end_turn(&mut table, "end-1");
        for home in [P1, P2] {
            let view = last_view(&table, home);
            assert!(!view.trail.is_empty(), "{home} sees the turn pass");
            let steps = jackioh_engine::trail::rebuild(
                &jackioh_engine::board_of(table.host.game(), &view),
                &view.trail,
            );
            assert_eq!(steps[0]["you"]["hero"]["health"], serde_json::json!(view.you.hero.health));
            assert!(view.trail.iter().all(|step| step.at as usize <= view.events.len()));
        }
        // A seat nobody holds is asked no steps for.
        let mut alone = begun("trail-2", &[P1]);
        end_turn(&mut alone, "end-1");
        let view_of = |seat| jackioh_engine::view_for(alone.host.game(), alone.host.playing(seat));
        assert!(!view_of(P1).trail.is_empty());
        assert!(view_of(P2).trail.is_empty());
    }

    #[test]
    fn an_unconnected_seat_is_pushed_no_view() {
        let mut table = begun("kept-2", &[P1]);
        end_turn(&mut table, "end-1");
        let views = table.pushed.last().expect("a change was pushed");
        assert!(views[P1].is_some());
        assert!(views[P2].is_none());
    }

    #[test]
    fn a_change_builds_each_seat_view_once() {
        let mut table = begun("kept-3", &[P1, P2]);
        let before = table.host.views_built();
        end_turn(&mut table, "end-1");
        assert_eq!(table.host.views_built() - before, 2);
    }

    #[test]
    fn aim_and_hover_relays_build_no_view() {
        let mut table = begun("kept-4", &[P1, P2]);
        end_turn(&mut table, "end-1");
        let before = table.host.views_built();
        let aim = Aim { source: AimEnd::Hero { player: P1 }, target: Some(AimEnd::Hero { player: P2 }) };
        table.feed(DuelEvent::Aim { home: P1, aim: Some(aim) });
        table.sleep(AIM_RELAY_INTERVAL_MS);
        table.feed(DuelEvent::Aim { home: P1, aim: None });
        table.feed(DuelEvent::Hover { home: P1, index: Some(0) });
        table.sleep(AIM_RELAY_INTERVAL_MS);
        table.feed(DuelEvent::Hover { home: P1, index: None });
        assert_eq!(table.host.views_built(), before);
        assert!(
            table.sent.p2.iter().any(|message| matches!(message, SeatMessage::Aim { .. })),
            "the aim was relayed"
        );
        end_turn(&mut table, "end-2");
        assert_eq!(table.host.views_built(), before + 2);
    }

    #[test]
    fn an_unconnected_receivers_relays_share_one_view() {
        let mut table = begun("kept-5", &[P1]);
        end_turn(&mut table, "end-1");
        let aim = |target| DuelEvent::Aim {
            home: P1,
            aim: Some(Aim { source: AimEnd::Hero { player: P1 }, target }),
        };
        let before = table.host.views_built();
        table.feed(aim(Some(AimEnd::Hero { player: P2 })));
        table.sleep(AIM_RELAY_INTERVAL_MS);
        let after_first = table.host.views_built();
        assert!(after_first - before <= 1);
        table.feed(aim(None));
        table.sleep(AIM_RELAY_INTERVAL_MS);
        assert_eq!(table.host.views_built(), after_first);
    }

    #[test]
    fn a_restored_checkpoint_equals_and_repushes_the_same_views() {
        let mut table = begun("kept-6", &[P1, P2]);
        end_turn(&mut table, "end-1");
        let json = serde_json::to_value(&table.host).expect("the host serializes");
        assert!(json.get("views").is_none(), "the cache is not in the checkpoint");
        let mut resumed: DuelHost = serde_json::from_value(json).expect("the host reads back");
        assert_eq!(resumed, table.host);
        assert_eq!(resumed.views_built(), 0);
        let event = DuelEvent::Action {
            by: ActionBy::Home { home: table.active() },
            nonce: "end-2".to_string(),
            body: ActionBody::EndTurn,
        };
        let mut original = table.host.clone();
        let mut theirs = resumed.step(event.clone(), table.now);
        let mut ours = original.step(event, table.now);
        let written = DuelEvent::Logged { outcome: LogOutcome::Written };
        theirs.extend(resumed.step(written.clone(), table.now));
        ours.extend(original.step(written, table.now));
        assert_eq!(theirs, ours);
        let pushed = theirs.iter().find_map(|output| match output {
            DuelOutput::Pushed { views, .. } => Some(views),
            _ => None,
        });
        assert!(pushed.is_some_and(|views| views.p1.is_some() && views.p2.is_some()));
    }
}

/// R5710000: the seat not on turn is never asked: on a board that asked p2 four questions on p1's turn
/// (#4848), p2 has nothing to answer and no prompt clock runs (§9.5, R79).
mod the_seat_not_on_turn {
    use super::*;
    use jackioh_engine::testkit::{cursor_where, json, scenario};

    /// S #22 Gatinsir, a Trap: on an enemy attack, 30%: Summon 2 Warp Disruptors, then a Phalanx and 2 Halos
    /// (two Phalanxes before issue #8566), whose Cries run for Gatinsir's controller (R2176000).
    const GATINSIR: &str = "stinkyscape-022";
    /// S #82 Phalanx: "Cry: Discover 2 Rare Weapons and Equip them into this", two Discovers in turn.
    const PHALANX: &str = "stinkyscape-082";
    const MR_VANILLA: &str = "core-008";

    fn gatinsir_revealed() -> Table {
        jackioh_cards::register_all();
        let filler = json!([MR_VANILLA, MR_VANILLA, MR_VANILLA, MR_VANILLA]);
        let mut built = scenario(json!({
            "seed": "audit-r79-second-prompt",
            "active": "p1",
            "p1": {
                "field": [{ "def": MR_VANILLA, "lane": 1 }],
                // A card p1 can still play keeps its turn going past the attack (R82).
                "hand": [MR_VANILLA],
                "mana": 10,
                "library": filler,
            },
            "p2": { "backrow": [{ "def": GATINSIR, "lane": 5 }], "library": filler },
        }));
        let seed = built.state().seed.clone();
        built.state_mut().rng_cursor = cursor_where(&seed, |cursor| Rng::new(&seed, cursor).next() < 0.30);
        let attacker = built.unit(P1, 1).expect("p1's Mr. Vanilla").id;

        let mut table = Table::armed(setup(built.state().clone()));
        table.connect_both();
        let attack = table
            .host
            .legal(P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Attack { attacker_id, .. } if *attacker_id == attacker))
            .expect("Mr. Vanilla may attack");
        table.feed(DuelEvent::Action {
            by: ActionBy::Home { home: P1 },
            nonce: "attack".to_string(),
            body: attack,
        });
        let phalanxes = table.host.game().players[P2]
            .units
            .iter()
            .flatten()
            .flatten()
            // Its Weapons fuse into it (R77), so the Phalanx's definition is named inside the fused one.
            .filter(|card| card.def_id.contains(PHALANX))
            .count();
        assert_eq!(phalanxes, 1, "PREMISE: Gatinsir revealed and summoned its Phalanx");
        table
    }

    /// SPEC §9.5, R79: the turn clock pauses only for a prompt open for the seat not on turn; the Phalanxes'
    /// Discovers are answered at random inside the attack (R5710000).
    #[test]
    fn r5710000_a_trap_that_once_asked_the_seat_not_on_turn_four_questions_leaves_it_nothing_to_answer() {
        let table = gatinsir_revealed();
        let game = table.host.game();
        assert_eq!(game.active, P1, "still p1's turn");
        assert!(game.pending.is_none(), "nothing is open for p2");
        assert_eq!(table.timer(TimerKey::Prompt), None, "no prompt clock is armed");
        assert_eq!(table.host.clocks().prompt_deadline, None);
        assert!(table.timer(TimerKey::Turn).is_some(), "p1's turn clock runs");
        assert_eq!(
            table.log.last().map(|(_, action)| (action.player_id, action.body.action_type())),
            Some((P1, ActionType::Attack)),
            "p2 logged no answer and no timeout: {:?}",
            table.nonces()
        );
    }
}

mod a_bot_seats_pace {
    use super::*;

    fn automated(seed: &str, p1: bool, p2: bool, ladder_bot_at_p2: bool) -> Table {
        let mut setup = setup(opening(seed));
        setup.automated = PerPlayer::new(p1, p2);
        if ladder_bot_at_p2 {
            setup.bots = PerPlayer::new(
                None,
                Some(BotSeat { strength: 0, speed: 1.0, persona: PersonaName::Balanced, hidden: false }),
            );
        }
        let mut table = Table::armed(setup);
        table.connect_both();
        table
    }

    /// Plays both mulligans at once (P1's applied at `now`), then hands P1 the turn.
    fn p1_to_act(table: &mut Table) {
        table.through_the_mulligans();
        if table.active() == P2 {
            let answer = table.act(P2, "p2-end", ActionBody::EndTurn);
            assert!(matches!(answer, ActionAnswer::Ack { .. }), "{answer:?}");
        }
        assert_eq!(table.active(), P1);
    }

    fn applied_at(table: &Table, nonce: &str) -> Option<i64> {
        table.applied.iter().find(|(applied, _)| applied == nonce).map(|(_, at)| *at)
    }

    #[test]
    fn r7859003_the_host_holds_a_bot_seats_next_action_until_the_gap() {
        let mut table = automated("pace-1", true, false, false);
        assert!(table.host.paced(P1) && !table.host.paced(P2));
        p1_to_act(&mut table);
        let last = applied_at(&table, "m-0").expect("p1's mulligan applied");
        let rows = table.log.len();
        table.feed(DuelEvent::Action {
            by: ActionBy::Home { home: P1 },
            nonce: "a".to_string(),
            body: ActionBody::EndTurn,
        });
        assert!(table.answers.iter().all(|(nonce, _)| nonce != "a"), "{:?}", table.answers);
        assert_eq!(table.log.len(), rows, "nothing is applied inside the gap");
        assert_eq!(table.host.held_nonce(P1), Some("a"));
        let due = last + BOT_MIN_ACTION_GAP_MS;
        assert_eq!(table.timer(TimerKey::BotPace { player: P1 }), Some(due));
        table.sleep(due - table.now - 1);
        assert_eq!(table.log.len(), rows);
        table.sleep(1);
        assert!(matches!(table.answer("a"), ActionAnswer::Ack { .. }), "{:?}", table.answer("a"));
        assert_eq!(applied_at(&table, "a"), Some(due));
        assert_eq!(table.host.held_nonce(P1), None);
    }

    #[test]
    fn r7859003_a_second_action_while_one_is_held_is_paced() {
        let mut table = automated("pace-2", true, false, false);
        p1_to_act(&mut table);
        table.feed(DuelEvent::Action {
            by: ActionBy::Home { home: P1 },
            nonce: "a".to_string(),
            body: ActionBody::EndTurn,
        });
        assert_eq!(table.act(P1, "b", ActionBody::EndTurn), ActionAnswer::Paced);
        let answered = table.answers.len();
        table.feed(DuelEvent::Action {
            by: ActionBy::Home { home: P1 },
            nonce: "a".to_string(),
            body: ActionBody::EndTurn,
        });
        assert_eq!(table.answers.len(), answered);
        table.sleep(BOT_MIN_ACTION_GAP_MS);
        assert_eq!(table.answers.iter().filter(|(nonce, _)| nonce == "a").count(), 1, "{:?}", table.answers);
        assert!(matches!(table.answer("a"), ActionAnswer::Ack { .. }));
        assert!(!table.nonces().contains(&"b".to_string()));
        // R4013000: a resend of a logged nonce is acked at once, gap or not.
        assert!(matches!(table.act(P1, "a", ActionBody::EndTurn), ActionAnswer::Ack { .. }));
    }

    #[test]
    fn r7859003_a_held_action_the_game_moved_past_is_refused_when_its_gap_is_out() {
        let mut table = automated("pace-3", true, false, false);
        p1_to_act(&mut table);
        table.feed(DuelEvent::Action {
            by: ActionBy::Home { home: P1 },
            nonce: "a".to_string(),
            body: ActionBody::EndTurn,
        });
        assert!(matches!(table.act(P2, "give-up", ActionBody::Concede), ActionAnswer::Ack { .. }));
        table.sleep(BOT_MIN_ACTION_GAP_MS);
        assert!(table.host.held_nonce(P1).is_none());
        assert!(!table.nonces().contains(&"a".to_string()));
    }

    #[test]
    fn r7859003_no_gap_without_a_person() {
        for (seed, p2_automated, ladder_bot) in [("pace-4", true, false), ("pace-5", false, true)] {
            let mut table = automated(seed, true, p2_automated, ladder_bot);
            assert!(!table.host.paced(P1) && !table.host.paced(P2), "{seed}");
            let at = table.now;
            p1_to_act(&mut table);
            assert!(matches!(table.act(P1, "a", ActionBody::EndTurn), ActionAnswer::Ack { .. }), "{seed}");
            assert_eq!(applied_at(&table, "m-0"), Some(at), "{seed}");
            assert_eq!(applied_at(&table, "a"), Some(at), "{seed}: applied at once");
            assert!(table.timer(TimerKey::BotPace { player: P1 }).is_none(), "{seed}");
        }
    }
}
