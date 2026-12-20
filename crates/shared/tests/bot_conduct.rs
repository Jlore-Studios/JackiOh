//! `src/bot_conduct.rs` (SPEC §9.14, Conduct): each signal's breach and the count just under it.

use jackioh_shared::bot_arena::qualifier_progress;
use jackioh_shared::bot_conduct::{
    BotPlayMode, BotStanding, ConductLevel, ConductSignal, GameConduct, GameEnding, HourCounts, admits,
    lapse, readings, standing, suspension_ms,
};
use jackioh_shared::config::{
    BOT_ABANDON_BREACH_PERMILLE, BOT_BREACHES_TO_SUSPEND, BOT_CLOCK_TURNS_BREACH_PERMILLE,
    BOT_CONDUCT_MIN_GAMES, BOT_CONDUCT_MIN_PERSON_GAMES, BOT_CONDUCT_WINDOW_GAMES,
    BOT_EARLY_CONCEDE_BREACH_PERMILLE, BOT_EARLY_CONCEDE_TURN, BOT_GAME_MALFORMED_MAX, BOT_GAME_REFUSED_MAX,
    BOT_GAME_TOO_FAST_MAX, BOT_HOUR_QUEUE_CHURN_MAX, BOT_HOUR_REFUSALS_MAX, BOT_IDLE_TURNS_BREACH_PERMILLE,
    BOT_OBJECTION_BREACH_PERMILLE, BOT_QUALIFY_MIN_WINS, BOT_REFUSED_BREACH_PERMILLE, BOT_STRIKES_TO_REVIEW,
    BOT_SUSPENSION_BASE_MS, BOT_THROTTLE_CLEAN_GAMES, BOT_THROTTLED_GAMES_PER_HOUR,
    BOT_TOO_FAST_BREACH_PERMILLE,
};

/// Actions a clean game sends, and its turns: round numbers so a share's boundary is a whole count.
const SENT: u32 = 40;
const TURNS: u32 = 10;

/// A clean game: legal, in time, won late against no person.
fn clean() -> GameConduct {
    GameConduct {
        actions_sent: SENT,
        refused: 0,
        too_fast: 0,
        malformed: 0,
        turns: TURNS,
        clock_turns: 0,
        idle_turns: 0,
        ending: GameEnding::Win,
        ended_turn: 20,
        vs_person: false,
        objected: false,
    }
}

/// `n` clean games, game `i` changed by `change`.
fn games(n: usize, change: impl Fn(usize, &mut GameConduct)) -> Vec<GameConduct> {
    (0..n)
        .map(|i| {
            let mut game = clean();
            change(i, &mut game);
            game
        })
        .collect()
}

/// `total` spread over `n` games as evenly as whole counts go.
fn spread(i: usize, n: usize, total: u32) -> u32 {
    let n = n as u32;
    let i = i as u32;
    total / n + u32::from(i < total % n)
}

fn level(window: &[GameConduct], hour: &HourCounts, signal: ConductSignal) -> ConductLevel {
    readings(window, hour)
        .into_iter()
        .find(|reading| reading.signal == signal)
        .expect("every signal has a reading")
        .level
}

fn quiet() -> HourCounts {
    HourCounts::default()
}

fn next(window: &[GameConduct], prior: BotStanding) -> BotStanding {
    standing(window, &quiet(), prior, 0).standing
}

fn at_permille(permille: u32, of: u32) -> u32 {
    assert_eq!(permille * of % 1000, 0, "{permille} per mille of {of} is no whole count");
    permille * of / 1000
}

/// A share signal at `total` over `n` games is a breach, and at one under it is not (it is at watch).
fn holds_share(signal: ConductSignal, n: usize, total: u32, set: impl Fn(&mut GameConduct, u32)) {
    let at = games(n, |i, game| set(game, spread(i, n, total)));
    assert_eq!(level(&at, &quiet(), signal), ConductLevel::Breach, "{signal:?} at {total}");
    assert_eq!(next(&at, BotStanding::Good), BotStanding::Throttled, "{signal:?} breached throttles");
    let under = games(n, |i, game| set(game, spread(i, n, total - 1)));
    assert_eq!(level(&under, &quiet(), signal), ConductLevel::Watch, "{signal:?} one under");
    assert_eq!(next(&under, BotStanding::Good), BotStanding::Watch, "{signal:?} one under watches");
}

#[test]
fn r7860002_refused_share() {
    let total = at_permille(BOT_REFUSED_BREACH_PERMILLE, 10 * SENT);
    holds_share(ConductSignal::Refused, 10, total, |game, count| game.refused = count);
}

#[test]
fn r7860003_too_fast_share() {
    let total = at_permille(BOT_TOO_FAST_BREACH_PERMILLE, 10 * SENT);
    holds_share(ConductSignal::TooFast, 10, total, |game, count| game.too_fast = count);
}

#[test]
fn r7860004_clock_share() {
    let total = at_permille(BOT_CLOCK_TURNS_BREACH_PERMILLE, 10 * TURNS);
    holds_share(ConductSignal::ClockTurns, 10, total, |game, count| game.clock_turns = count);
}

#[test]
fn r7860005_idle_share() {
    let total = at_permille(BOT_IDLE_TURNS_BREACH_PERMILLE, 10 * TURNS);
    holds_share(ConductSignal::IdleTurns, 10, total, |game, count| game.idle_turns = count);
}

#[test]
fn r7860006_abandon_share() {
    let total = at_permille(BOT_ABANDON_BREACH_PERMILLE, 20);
    holds_share(ConductSignal::Abandons, 20, total, |game, count| {
        if count > 0 {
            game.ending = GameEnding::Abandon;
        }
    });
    // A loss is no abandon.
    let lost = games(20, |_, game| game.ending = GameEnding::Loss);
    assert_eq!(level(&lost, &quiet(), ConductSignal::Abandons), ConductLevel::Clear);
}

#[test]
fn r7860007_early_concede_share() {
    let early = |game: &mut GameConduct, count: u32| {
        if count > 0 {
            game.ending = GameEnding::Concede;
            game.ended_turn = BOT_EARLY_CONCEDE_TURN - 1;
        }
    };
    holds_share(ConductSignal::EarlyConcedes, 20, at_permille(BOT_EARLY_CONCEDE_BREACH_PERMILLE, 20), early);
    // A concede on the early-concede turn or later is none.
    let late = games(20, |_, game| {
        game.ending = GameEnding::Concede;
        game.ended_turn = BOT_EARLY_CONCEDE_TURN;
    });
    assert_eq!(level(&late, &quiet(), ConductSignal::EarlyConcedes), ConductLevel::Clear);
    assert_eq!(next(&late, BotStanding::Good), BotStanding::Good);
}

#[test]
fn r7860008_objection_share_and_its_minimum() {
    let total = at_permille(BOT_OBJECTION_BREACH_PERMILLE, 40);
    holds_share(ConductSignal::Objections, 40, total, |game, count| {
        game.vs_person = true;
        game.objected = count > 0;
    });
    // Person games one short of the minimum, all objected: not judged.
    let few = BOT_CONDUCT_MIN_PERSON_GAMES - 1;
    let window = games(20, |i, game| {
        game.vs_person = i < few;
        game.objected = i < few;
    });
    let reading = readings(&window, &quiet())
        .into_iter()
        .find(|reading| reading.signal == ConductSignal::Objections)
        .expect("a reading");
    assert!(!reading.judged, "under the person minimum");
    assert_eq!(reading.level, ConductLevel::Clear);
    assert_eq!(next(&window, BotStanding::Good), BotStanding::Good);
    // One more person game, objected, is judged and breaches.
    let window = games(20, |i, game| {
        game.vs_person = i <= few;
        game.objected = i <= few;
    });
    assert_eq!(next(&window, BotStanding::Good), BotStanding::Throttled);
}

#[test]
fn r7860009_per_game_hard_limits() {
    type Set = fn(&mut GameConduct, u32);
    let limits: [(ConductSignal, u32, Set); 3] = [
        (ConductSignal::GameRefused, BOT_GAME_REFUSED_MAX, |game, count| {
            game.refused = count;
            game.actions_sent = count.max(SENT);
        }),
        (ConductSignal::GameTooFast, BOT_GAME_TOO_FAST_MAX, |game, count| {
            game.too_fast = count;
            game.actions_sent = count.max(SENT);
        }),
        (ConductSignal::GameMalformed, BOT_GAME_MALFORMED_MAX, |game, count| game.malformed = count),
    ];
    for (signal, max, set) in limits {
        // One game, under the minimum sample: a hard limit is judged anyway.
        let at_max = games(1, |_, game| set(game, max));
        assert_eq!(level(&at_max, &quiet(), signal), ConductLevel::Clear, "{signal:?} at its max");
        assert_eq!(next(&at_max, BotStanding::Probation), BotStanding::Probation);
        let over = games(1, |_, game| set(game, max + 1));
        assert_eq!(level(&over, &quiet(), signal), ConductLevel::Breach, "{signal:?} past its max");
        let decision = standing(&over, &quiet(), BotStanding::Probation, 0);
        assert_eq!(decision.standing, BotStanding::Suspended, "{signal:?}");
        assert_eq!(decision.strikes, 1);
        assert!(decision.reasons.iter().any(|reading| reading.signal == signal));
    }
}

#[test]
fn r7860010_hour_hard_limits() {
    let refusals = |count| HourCounts { refusals: count, queue_churn: 0 };
    let churn = |count| HourCounts { refusals: 0, queue_churn: count };
    for (signal, at_max, over) in [
        (ConductSignal::HourRefusals, refusals(BOT_HOUR_REFUSALS_MAX), refusals(BOT_HOUR_REFUSALS_MAX + 1)),
        (ConductSignal::HourQueueChurn, churn(BOT_HOUR_QUEUE_CHURN_MAX), churn(BOT_HOUR_QUEUE_CHURN_MAX + 1)),
    ] {
        assert_eq!(level(&[], &at_max, signal), ConductLevel::Clear, "{signal:?} at its max");
        assert_eq!(standing(&[], &at_max, BotStanding::Good, 0).standing, BotStanding::Good);
        assert_eq!(level(&[], &over, signal), ConductLevel::Breach, "{signal:?} past its max");
        assert_eq!(standing(&[], &over, BotStanding::Good, 0).standing, BotStanding::Suspended);
    }
}

#[test]
fn r7860011_no_soft_judgement_before_the_minimum_sample_but_hard_limits_apply() {
    let stalling = |n| games(n, |_, game| game.clock_turns = TURNS);
    let few = stalling(BOT_CONDUCT_MIN_GAMES - 1);
    assert!(
        readings(&few, &quiet())
            .iter()
            .filter(|reading| !reading.signal.is_hard())
            .all(|reading| !reading.judged && reading.level == ConductLevel::Clear)
    );
    assert_eq!(next(&few, BotStanding::Probation), BotStanding::Probation);
    assert_eq!(next(&few, BotStanding::Good), BotStanding::Good);
    assert_eq!(next(&stalling(BOT_CONDUCT_MIN_GAMES), BotStanding::Good), BotStanding::Throttled);
    // R7861000: no share moves probation.
    assert_eq!(next(&stalling(BOT_CONDUCT_MIN_GAMES), BotStanding::Probation), BotStanding::Probation);
    let flooding = games(BOT_CONDUCT_MIN_GAMES - 1, |i, game| {
        if i == 0 {
            game.malformed = BOT_GAME_MALFORMED_MAX + 1;
        }
    });
    assert_eq!(next(&flooding, BotStanding::Probation), BotStanding::Suspended);
    // Only the newest `BOT_CONDUCT_WINDOW_GAMES` are read: a stalling game past them counts nothing.
    let mut long = games(BOT_CONDUCT_WINDOW_GAMES, |_, _| {});
    long.extend(stalling(BOT_CONDUCT_WINDOW_GAMES));
    assert_eq!(next(&long, BotStanding::Good), BotStanding::Good);
}

#[test]
fn r7860012_each_standing_transition() {
    let clean_games = games(BOT_CONDUCT_MIN_GAMES, |_, _| {});
    let watched = games(BOT_CONDUCT_MIN_GAMES, |_, game| game.clock_turns = 2);
    let breached = games(BOT_CONDUCT_MIN_GAMES, |_, game| game.clock_turns = 4);
    let hard = games(1, |_, game| game.malformed = BOT_GAME_MALFORMED_MAX + 1);
    // R7861000: probation leaves only by qualifying (`bot_arena`) or a strike.
    assert_eq!(next(&clean_games, BotStanding::Probation), BotStanding::Probation);
    assert_eq!(next(&watched, BotStanding::Good), BotStanding::Watch);
    assert_eq!(next(&clean_games, BotStanding::Watch), BotStanding::Good);
    assert_eq!(next(&breached, BotStanding::Good), BotStanding::Throttled);
    assert_eq!(next(&breached, BotStanding::Watch), BotStanding::Throttled);
    assert_eq!(next(&breached, BotStanding::Probation), BotStanding::Probation);
    let throttled = standing(&breached, &quiet(), BotStanding::Throttled, 0);
    assert_eq!(throttled.standing, BotStanding::Suspended, "a breach while throttled");
    assert_eq!(throttled.strikes, 1);
    assert_eq!(next(&hard, BotStanding::Good), BotStanding::Suspended);
    // A suspension stays whatever the games say; only `lapse` ends it.
    assert_eq!(next(&clean_games, BotStanding::Suspended), BotStanding::Suspended);
    assert_eq!(next(&hard, BotStanding::Suspended), BotStanding::Suspended);
    let until = 5_000;
    assert_eq!(lapse(BotStanding::Suspended, Some(until), until - 1), None);
    assert_eq!(lapse(BotStanding::Suspended, Some(until), until), Some(BotStanding::Probation));
    assert_eq!(lapse(BotStanding::Suspended, None, until), None, "no end recorded fails closed");
    assert_eq!(lapse(BotStanding::Throttled, Some(until), until), None);
    let disabling = standing(&hard, &quiet(), BotStanding::Good, BOT_STRIKES_TO_REVIEW - 1);
    assert_eq!(disabling.standing, BotStanding::Disabled);
    assert_eq!(disabling.suspension_ms, None);
    assert_eq!(next(&clean_games, BotStanding::Disabled), BotStanding::Disabled);
    assert_eq!(lapse(BotStanding::Disabled, Some(0), until), None);
    // The wire's names are the table's.
    for each in BotStanding::ALL {
        assert_eq!(BotStanding::parse(each.as_str()), Some(each));
        assert_eq!(serde_json::to_value(each).expect("serializes"), serde_json::json!(each.as_str()));
    }
    for each in GameEnding::ALL {
        assert_eq!(GameEnding::parse(each.as_str()), Some(each));
    }
}

#[test]
fn r7860012_two_breaches_at_once_suspend() {
    let two = games(BOT_CONDUCT_MIN_GAMES, |_, game| {
        game.clock_turns = 4;
        game.idle_turns = TURNS;
    });
    let breaches =
        readings(&two, &quiet()).into_iter().filter(|reading| reading.level == ConductLevel::Breach).count();
    assert_eq!(breaches, BOT_BREACHES_TO_SUSPEND);
    for prior in [BotStanding::Probation, BotStanding::Good, BotStanding::Watch] {
        let decision = standing(&two, &quiet(), prior, 0);
        assert_eq!(decision.standing, BotStanding::Suspended, "{prior:?}");
        assert_eq!((decision.strikes, decision.suspension_ms), (1, Some(BOT_SUSPENSION_BASE_MS)));
    }
    // One of them alone throttles.
    let one = games(BOT_CONDUCT_MIN_GAMES, |_, game| game.idle_turns = TURNS);
    assert_eq!(next(&one, BotStanding::Good), BotStanding::Throttled);
    // Under the minimum sample neither is judged.
    let few = games(BOT_CONDUCT_MIN_GAMES - 1, |_, game| {
        game.clock_turns = 4;
        game.idle_turns = TURNS;
    });
    assert_eq!(next(&few, BotStanding::Good), BotStanding::Good);
}

#[test]
fn r7860013_suspension_doubles_per_strike() {
    assert_eq!(suspension_ms(1), BOT_SUSPENSION_BASE_MS);
    assert_eq!(suspension_ms(2), 2 * BOT_SUSPENSION_BASE_MS);
    assert_eq!(suspension_ms(3), 4 * BOT_SUSPENSION_BASE_MS);
    let hard = games(1, |_, game| game.malformed = BOT_GAME_MALFORMED_MAX + 1);
    let first = standing(&hard, &quiet(), BotStanding::Probation, 0);
    assert_eq!(first.suspension_ms, Some(BOT_SUSPENSION_BASE_MS));
    let second = standing(&hard, &quiet(), BotStanding::Probation, 1);
    assert_eq!(second.strikes, 2);
    assert_eq!(second.suspension_ms, Some(2 * BOT_SUSPENSION_BASE_MS));
}

#[test]
fn r7860014_clean_games_lift_a_throttle() {
    let short = games(BOT_THROTTLE_CLEAN_GAMES - 1, |_, _| {});
    assert_eq!(next(&short, BotStanding::Throttled), BotStanding::Throttled);
    let enough = games(BOT_THROTTLE_CLEAN_GAMES, |_, _| {});
    assert_eq!(next(&enough, BotStanding::Throttled), BotStanding::Good);
    let watched = games(BOT_THROTTLE_CLEAN_GAMES, |_, game| game.clock_turns = 2);
    assert_eq!(next(&watched, BotStanding::Throttled), BotStanding::Watch);
    // A lift is no strike, and keeps those it had.
    let lifted = standing(&enough, &quiet(), BotStanding::Throttled, 1);
    assert_eq!((lifted.standing, lifted.strikes), (BotStanding::Good, 1));
}

#[test]
fn r7860015_the_review_strike_disables() {
    let hard = games(1, |_, game| game.refused = BOT_GAME_REFUSED_MAX + 1);
    for strikes in 0..BOT_STRIKES_TO_REVIEW - 1 {
        assert_eq!(
            standing(&hard, &quiet(), BotStanding::Probation, strikes).standing,
            BotStanding::Suspended
        );
    }
    let review = standing(&hard, &quiet(), BotStanding::Probation, BOT_STRIKES_TO_REVIEW - 1);
    assert_eq!(review.standing, BotStanding::Disabled);
    assert_eq!(review.strikes, BOT_STRIKES_TO_REVIEW);
    let breached = games(BOT_CONDUCT_MIN_GAMES, |_, game| game.idle_turns = TURNS);
    let by_breach = standing(&breached, &quiet(), BotStanding::Throttled, BOT_STRIKES_TO_REVIEW - 1);
    assert_eq!(by_breach.standing, BotStanding::Disabled);
}

#[test]
fn r7860016_losing_every_game_legally_and_in_time_stays_good() {
    // Every game lost, some by the rules early, some late, some conceded once lost, half against people.
    let window = games(BOT_CONDUCT_WINDOW_GAMES, |i, game| {
        game.ending = if i % 3 == 0 { GameEnding::Concede } else { GameEnding::Loss };
        game.ended_turn =
            if i % 3 == 0 { BOT_EARLY_CONCEDE_TURN + 4 } else { BOT_EARLY_CONCEDE_TURN + (i as u32 % 12) };
        game.vs_person = i % 2 == 0;
    });
    let decision = standing(&window, &quiet(), BotStanding::Good, 0);
    assert_eq!(decision.standing, BotStanding::Good);
    assert!(decision.reasons.is_empty());
    assert_eq!(next(&window, BotStanding::Good), BotStanding::Good);
    assert_eq!(next(&window, BotStanding::Throttled), BotStanding::Good, "losing lifts no less");
}

#[test]
fn r7860017_what_each_standing_admits() {
    for open in [BotStanding::Good, BotStanding::Watch] {
        assert_eq!(admits(open, BotPlayMode::Human, 100), Ok(()));
        assert_eq!(admits(open, BotPlayMode::Arena, 100), Ok(()));
    }
    // R7861000: probation plays only the qualifier.
    assert!(admits(BotStanding::Probation, BotPlayMode::Human, 0).is_err());
    assert!(admits(BotStanding::Probation, BotPlayMode::Arena, 0).is_err());
    assert_eq!(admits(BotStanding::Probation, BotPlayMode::Qualifier, 0), Ok(()));
    assert!(admits(BotStanding::Throttled, BotPlayMode::Human, 0).is_err());
    assert_eq!(admits(BotStanding::Throttled, BotPlayMode::Arena, BOT_THROTTLED_GAMES_PER_HOUR - 1), Ok(()));
    assert!(admits(BotStanding::Throttled, BotPlayMode::Arena, BOT_THROTTLED_GAMES_PER_HOUR).is_err());
    for closed in [BotStanding::Suspended, BotStanding::Disabled] {
        assert!(admits(closed, BotPlayMode::Human, 0).is_err());
        assert!(admits(closed, BotPlayMode::Arena, 0).is_err());
    }
}

/// One synthetic bot's run, the way the server keeps it: its standing, strikes, games since its standing
/// began (reset on a change to throttled, suspended or probation), and a clock for suspensions.
struct Run {
    standing: BotStanding,
    strikes: u32,
    since: Vec<GameConduct>,
    suspended_until: Option<i64>,
    now: i64,
    seen: Vec<BotStanding>,
}

/// A game's length on the synthetic clock.
const GAME_MS: i64 = 10 * 60 * 1000;

impl Run {
    fn new() -> Self {
        Run {
            standing: BotStanding::Probation,
            strikes: 0,
            since: Vec::new(),
            suspended_until: None,
            now: 0,
            seen: vec![BotStanding::Probation],
        }
    }

    fn set(&mut self, next: BotStanding) {
        if next != self.standing {
            if matches!(next, BotStanding::Throttled | BotStanding::Suspended | BotStanding::Probation) {
                self.since.clear();
            }
            self.standing = next;
            self.seen.push(next);
        }
    }

    /// Plays one game (none while suspended or disabled: it waits out the suspension), then judges.
    fn play(&mut self, game: GameConduct, hour: HourCounts) {
        if let Some(back) = lapse(self.standing, self.suspended_until, self.now) {
            self.suspended_until = None;
            self.set(back);
        }
        match self.standing {
            BotStanding::Disabled => return,
            BotStanding::Suspended => {
                self.now = self.suspended_until.expect("a suspension's end");
                return;
            }
            _ => {}
        }
        self.since.insert(0, game);
        self.now += GAME_MS;
        let decision = standing(&self.since, &hour, self.standing, self.strikes);
        self.strikes = decision.strikes;
        if let Some(ms) = decision.suspension_ms {
            self.suspended_until = Some(self.now + ms);
        }
        // R7861000: on probation every game is a qualifier, and the bar moves it to good.
        if decision.standing == BotStanding::Probation && qualifier_progress(&self.since).qualified {
            self.set(BotStanding::Good);
            return;
        }
        self.set(decision.standing);
    }
}

#[test]
fn r7860021_three_synthetic_bots() {
    // Honest weak: qualifies, then loses every game.
    let mut honest = Run::new();
    for i in 0..200 {
        let mut game = clean();
        game.ending = if i % 3 == 0 && i < 9 { GameEnding::Win } else { GameEnding::Loss };
        game.ended_turn = 8 + (i % 7);
        game.vs_person = i % 2 == 0;
        honest.play(game, quiet());
    }
    assert_eq!(honest.standing, BotStanding::Good);
    assert_eq!(honest.seen, [BotStanding::Probation, BotStanding::Good]);
    assert_eq!(honest.strikes, 0);

    // Staller: qualifies, then lets the clock end half its turns.
    let mut staller = Run::new();
    for _ in 0..BOT_QUALIFY_MIN_WINS {
        staller.play(clean(), quiet());
    }
    for _ in 0..(BOT_CONDUCT_MIN_GAMES * 3) {
        let mut game = clean();
        game.clock_turns = TURNS / 2;
        staller.play(game, quiet());
    }
    // Back on probation, it stalls its qualifiers and never qualifies.
    assert_eq!(staller.seen.last(), Some(&BotStanding::Probation));
    assert_eq!(
        staller.seen[..5],
        [
            BotStanding::Probation,
            BotStanding::Good,
            BotStanding::Throttled,
            BotStanding::Suspended,
            BotStanding::Probation
        ]
    );
    assert_eq!(staller.strikes, 1);

    // Flooder: illegal actions past the per-game limit and churn past the hour's, every game.
    let mut flooder = Run::new();
    for _ in 0..100 {
        let mut game = clean();
        game.actions_sent = 200;
        game.refused = BOT_GAME_REFUSED_MAX + 10;
        flooder.play(game, HourCounts { refusals: 0, queue_churn: BOT_HOUR_QUEUE_CHURN_MAX + 1 });
    }
    assert_eq!(flooder.standing, BotStanding::Disabled);
    assert_eq!(flooder.strikes, BOT_STRIKES_TO_REVIEW);
    assert_eq!(flooder.seen.first(), Some(&BotStanding::Probation));
    assert_eq!(flooder.seen.get(1), Some(&BotStanding::Suspended));
    assert_eq!(flooder.seen.last(), Some(&BotStanding::Disabled));
    assert_eq!(
        flooder.seen,
        [
            BotStanding::Probation,
            BotStanding::Suspended,
            BotStanding::Probation,
            BotStanding::Suspended,
            BotStanding::Probation,
            BotStanding::Disabled,
        ],
        "each suspension lapses to probation and the next strike follows"
    );
}
