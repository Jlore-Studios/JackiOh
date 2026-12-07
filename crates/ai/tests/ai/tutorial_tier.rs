//! R290: tutorial opponent is easier than Easy by play (SPEC §9.9, R180).
//! Uses AI_TUTORIAL handicap against greedy baseline (R1705005, #1113, B31).
//! Random policy (§10.7) not asserted here.

use std::io::Write as _;
use std::sync::OnceLock;

use jackioh_ai::*;
use jackioh_engine::testkit::*;

/// Config numbers (CLAUDE.md rule 9). Thresholds accommodate re-deals (R244, SPEC §9.9, R290).
/// Re-frozen across #775 and #817 (R817000), on tutorial-tier-4 after #4173's beam (R4132000, issue
/// #4270), on tutorial-tier-5 after #4897's card balance re-dealt tutorial-tier-4's games to 2 of 13
/// (issue #4604), and on tutorial-tier-7 after tutorial-tier-5's fell to 4 of 13 with the Felinors vs
/// Humans release and the AI's changes beside it (issue #5344). Since issue #5761 the run's count follows
/// §9.9's gate rule (R5761000), so a re-deal asks for no new series.
struct TutorialTier {
    /// The frozen seed series; no gate or tuning run plays it.
    series: &'static str,
    /// Games 1..tutorialGames against the AI at AI_TUTORIAL.
    tutorial_games: i32,
    /// Greedy's win rate against AI_TUTORIAL, from which `greedy_wins_needed` reads the run's count
    /// (R5761000). Measured in issue #5761 at 7102315: tutorial-tier-5 to -12 gave 51 of 104 (3, 8, 4, 9,
    /// 4, 6, 10 and 7); before it tutorial-tier-5 to -9 gave 29 of 65 (issue #5344), tutorial-tier-4 to -8
    /// 32 of 65 (after #4897) and tutorial-tier-3 49 of 100 (after R4132000's beam). Until R5761000 the run
    /// needed 6 of 13, about half, which a re-dealt run at 49% misses about one time in three.
    greedy_rate_vs_tutorial: f64,
    /// Games 1..easyGames are played at Easy too, for the comparison on the same seeds. An Easy game
    /// costs the AI more than twice the search of a tutorial one (4 crystals give it more to try), so
    /// this is kept smaller than tutorialGames.
    easy_games: i32,
    /// How many more of seeds 1..easyGames greedy wins against AI_TUTORIAL than against Easy. Measured:
    /// 3 against 1 on tutorial-tier-7's seeds 1–8 (issue #5344), 5 against 2 on tutorial-tier-5's, 5
    /// against 1 on tutorial-tier-4's before #4897 (57 against 35 on tutorial-tier-3's seeds 1–100 before
    /// R4132000, where a re-dealt run of 8 keeps AI_TUTORIAL ahead about 74 times in 100).
    greedy_margin_over_easy: i32,
}

const TUTORIAL_TIER: TutorialTier = TutorialTier {
    series: "tutorial-tier-7",
    tutorial_games: 13,
    greedy_rate_vs_tutorial: 0.49,
    easy_games: 8,
    greedy_margin_over_easy: 1,
};

/// R5761000: greedy's wins of the run's `tutorial_games` the run needs, by §9.9's gate rule
/// (`gate_needed_with_rate`): the most that a greedy winning `greedy_rate_vs_tutorial` of its games
/// reaches in at least `1 - AI_GATE.false_alarm` of runs, so a re-deal alone fails it at most once in 20.
fn greedy_wins_needed() -> i32 {
    let games = TUTORIAL_TIER.tutorial_games;
    let mut needed = 0;
    while needed < games
        && binomial_tail(games, TUTORIAL_TIER.greedy_rate_vs_tutorial, needed + 1)
            >= 1.0 - AI_GATE.false_alarm
    {
        needed += 1;
    }
    needed
}

/// `TUTORIAL_HUMAN` without its floor (R2201000): a lesson's deck size and a human's resources.
const UNFLOORED_TUTORIAL_HUMAN: Handicap = Handicap {
    hero_floor: None,
    ..TUTORIAL_HUMAN
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Tutorial,
    Easy,
}

impl Tier {
    fn name(self) -> &'static str {
        match self {
            Tier::Tutorial => "tutorial",
            Tier::Easy => "easy",
        }
    }
}

/// `AI_TUTORIAL` without its bar (R2533000) and copies (R2533001): the tier's resources. The frozen run
/// deals both seats from every set, which a lesson's opponent never holds, so the bar would only
/// re-deal it, and its decks are distinct.
const UNBARRED_AI_TUTORIAL: Handicap = Handicap {
    tutorial_cards_only: None,
    deck_copies: None,
    ..AI_TUTORIAL
};

fn tier_handicap(tier: Tier) -> Handicap {
    match tier {
        Tier::Tutorial => UNBARRED_AI_TUTORIAL,
        Tier::Easy => AI_DIFFICULTY.easy,
    }
}

/// The greedy seat's handicap: a lesson's human seat against AI_TUTORIAL (R1705005), a human's at Easy.
/// R2201000: without the lesson's floor, so the run measures the tier by play, as it always did: a
/// floored seat cannot lose, and every game it would have lost would read as a win or a draw.
fn human_handicap_of(tier: Tier) -> Handicap {
    match tier {
        Tier::Tutorial => UNFLOORED_TUTORIAL_HUMAN,
        Tier::Easy => HUMAN_HANDICAP,
    }
}

fn tier_games(tier: Tier) -> i32 {
    match tier {
        Tier::Tutorial => TUTORIAL_TIER.tutorial_games,
        Tier::Easy => TUTORIAL_TIER.easy_games,
    }
}

/// Game n (1-based): the greedy seat, standing in for the human, sits p1 when n is odd.
fn human_seat_of(n: i32) -> PlayerId {
    if n % 2 == 1 { PlayerId::P1 } else { PlayerId::P2 }
}

/// The deck a config deals `seat`.
fn deck_at(config: &MatchConfig, seat: PlayerId) -> &Vec<String> {
    match seat {
        PlayerId::P1 => &config.decks.0,
        PlayerId::P2 => &config.decks.1,
    }
}

/// Game n of the greedy baseline against the AI at `tier`.
fn tier_game(tier: Tier, n: i32) -> MatchConfig {
    jackioh_cards::register_all();
    let seed = format!("{}:greedy:{n}", TUTORIAL_TIER.series);
    let human_seat = human_seat_of(n);
    let ai_seat = human_seat.opponent();
    let ai_handicap = tier_handicap(tier);

    // Issue #1113: both seats deal from the frozen fixture pool, so a shadow-ban change
    // re-deals none of these games. The greedy seat is a fixture stand-in, not a shipped deal.
    let fixture_banned: Vec<String> = FIXTURE_BANNED_IDS.iter().map(|id| id.to_string()).collect();
    let deck_for = |seat: PlayerId, handicap: &Handicap| -> Vec<String> {
        build_ai_deck(
            &mut create_rng(&format!("{seed}:deck:{seat}"), 0),
            handicap.deck_size,
            &AiDeckOptions {
                mana_cap: Some(handicap.mana_cap),
                banned: Some(fixture_banned.clone()),
                ..Default::default()
            },
        )
    };
    let human_handicap = human_handicap_of(tier);
    let human_deck = deck_for(human_seat, &human_handicap);
    let ai_deck = deck_for(ai_seat, &ai_handicap);

    // At Easy the greedy seat plays with no handicap (R180) and the AI seat stores none either; against
    // AI_TUTORIAL it plays a lesson's human seat, under TUTORIAL_HUMAN (R1705005).
    let mut handicaps: PerPlayerOpt<Handicap> = PerPlayerOpt::default();
    *handicaps.slot(ai_seat) = Some(ai_handicap);
    if human_handicap != HUMAN_HANDICAP {
        *handicaps.slot(human_seat) = Some(human_handicap);
    }
    let ai = SeatController::Ai {
        budget: Some(AI_GATE_BUDGET),
        skill: None,
    };
    MatchConfig {
        seed,
        decks: if human_seat == PlayerId::P1 {
            (human_deck, ai_deck)
        } else {
            (ai_deck, human_deck)
        },
        handicaps: Some(handicaps),
        controllers: if human_seat == PlayerId::P1 {
            PerPlayer {
                p1: SeatController::Greedy,
                p2: ai,
            }
        } else {
            PerPlayer {
                p1: ai,
                p2: SeatController::Greedy,
            }
        },
        max_actions: None,
        setup: MatchSetup::default(),
    }
}

struct TierGame {
    n: i32,
    config: MatchConfig,
    record: MatchRecord,
    human_won: bool,
    replay_hash: String,
    replay_errors: usize,
}

static TUTORIAL_PLAYED: OnceLock<Vec<TierGame>> = OnceLock::new();
static EASY_PLAYED: OnceLock<Vec<TierGame>> = OnceLock::new();

/// Plays games 1..TIER_GAMES[tier] at `tier`, each folded back from its log.
fn play_tier(tier: Tier) -> Vec<TierGame> {
    let mut games = Vec::new();
    for n in 1..=tier_games(tier) {
        let config = tier_game(tier, n);
        let record = play_match(&config, &mut MatchHooks::default());
        let replayed = fold(&json_as(json!({
            "seed": config.seed,
            "decks": [config.decks.0, config.decks.1],
            "log": record.log,
            "handicaps": config.handicaps,
        })));
        let human_won = record
            .result
            .as_ref()
            .is_some_and(|result| result.winner == Winner::from(human_seat_of(n)));
        games.push(TierGame {
            n,
            replay_hash: hash_state(&replayed.state),
            replay_errors: replayed.errors.len(),
            human_won,
            config,
            record,
        });
    }
    games
}

/// Plays games 1..TIER_GAMES[tier] at `tier`, once per test binary.
fn run(tier: Tier) -> &'static [TierGame] {
    let cache = match tier {
        Tier::Tutorial => &TUTORIAL_PLAYED,
        Tier::Easy => &EASY_PLAYED,
    };
    cache.get_or_init(|| play_tier(tier))
}

/// Greedy's wins among games 1..upTo (all of them when `up_to` is `None`).
fn wins_of(games: &[TierGame], up_to: Option<i32>) -> i32 {
    let up_to = up_to.unwrap_or(games.len() as i32);
    games
        .iter()
        .filter(|game| game.n <= up_to && game.human_won)
        .count() as i32
}

fn not_won(games: &[TierGame]) -> String {
    games
        .iter()
        .filter(|game| !game.human_won)
        .map(|game| {
            format!(
                "{} (greedy {}, {})",
                game.config.seed,
                human_seat_of(game.n),
                serde_json::to_string(&game.record.result).unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

mod r290_the_tutorial_tier_by_play {
    use super::*;

    /// R290 tierGame seats greedy at a human's resources against the AI at AI_TUTORIAL or Easy, on the same seed, seats alternating
    #[test]
    fn r290_tier_game_seats_greedy_at_a_humans_resources_against_the_ai_at_ai_tutorial_or_easy_on_the_same_seed_seats_alternating()
     {
        const { assert!(TUTORIAL_TIER.easy_games <= TUTORIAL_TIER.tutorial_games) };
        for n in [1, 2, 3] {
            let human_seat = human_seat_of(n);
            let ai_seat = human_seat.opponent();
            let tutorial = tier_game(Tier::Tutorial, n);
            let easy = tier_game(Tier::Easy, n);

            assert_eq!(tutorial.seed, format!("{}:greedy:{n}", TUTORIAL_TIER.series));
            assert_eq!(easy.seed, tutorial.seed);
            for (tier, config) in [(Tier::Tutorial, &tutorial), (Tier::Easy, &easy)] {
                assert_eq!(config.controllers[human_seat], SeatController::Greedy);
                assert_eq!(
                    config.controllers[ai_seat],
                    SeatController::Ai {
                        budget: Some(AI_GATE_BUDGET),
                        skill: None,
                    }
                );
                let human_handicap = config
                    .handicaps
                    .as_ref()
                    .and_then(|handicaps| handicaps.get(human_seat))
                    .copied()
                    .unwrap_or(HUMAN_HANDICAP);
                assert_eq!(human_handicap, human_handicap_of(tier));
                assert_eq!(
                    deck_at(config, human_seat).len(),
                    human_handicap.deck_size as usize
                );
            }
            assert_eq!(human_handicap_of(Tier::Tutorial), UNFLOORED_TUTORIAL_HUMAN);
            assert_eq!(human_handicap_of(Tier::Easy), HUMAN_HANDICAP);
            // The greedy seat's deck is the one its seed deals at each tier's size; the AI seat's differs.
            for (config, size) in [(&tutorial, EARLIER_DECK_SIZE), (&easy, DECK_SIZE)] {
                assert_eq!(
                    *deck_at(config, human_seat),
                    build_ai_deck(
                        &mut create_rng(&format!("{}:deck:{human_seat}", config.seed), 0),
                        size,
                        &AiDeckOptions {
                            mana_cap: Some(HUMAN_HANDICAP.mana_cap),
                            banned: Some(FIXTURE_BANNED_IDS.iter().map(|id| id.to_string()).collect()),
                            ..Default::default()
                        },
                    )
                );
            }

            assert_eq!(
                tutorial
                    .handicaps
                    .as_ref()
                    .and_then(|handicaps| handicaps.get(ai_seat))
                    .copied(),
                Some(UNBARRED_AI_TUTORIAL)
            );
            assert_eq!(deck_at(&tutorial, ai_seat).len(), AI_TUTORIAL.deck_size as usize);
            assert_eq!(
                *deck_at(&tutorial, ai_seat),
                build_ai_deck(
                    &mut create_rng(&format!("{}:deck:{ai_seat}", tutorial.seed), 0),
                    AI_TUTORIAL.deck_size,
                    &AiDeckOptions {
                        mana_cap: Some(AI_TUTORIAL.mana_cap),
                        banned: Some(FIXTURE_BANNED_IDS.iter().map(|id| id.to_string()).collect()),
                        ..Default::default()
                    },
                )
            );
            let easy_ai_handicap = easy
                .handicaps
                .as_ref()
                .and_then(|handicaps| handicaps.get(ai_seat))
                .copied()
                .unwrap_or(HUMAN_HANDICAP);
            assert_eq!(easy_ai_handicap, AI_DIFFICULTY.easy);
            assert_eq!(deck_at(&easy, ai_seat).len(), DECK_SIZE as usize);
        }
    }

    /// R5761000: of the run's 13 games greedy needs 3, the most a greedy winning 49% reaches in 19 runs of 20
    /// or more: one more would fail such a greedy more often than §9.9's gates allow.
    #[test]
    fn r5761000_the_run_needs_the_wins_a_greedy_as_strong_as_measured_reaches_in_19_runs_of_20() {
        let games = TUTORIAL_TIER.tutorial_games;
        let rate = TUTORIAL_TIER.greedy_rate_vs_tutorial;
        let needed = greedy_wins_needed();
        assert_eq!(needed, 3);
        assert!(binomial_tail(games, rate, needed) >= 1.0 - AI_GATE.false_alarm);
        assert!(binomial_tail(games, rate, needed + 1) < 1.0 - AI_GATE.false_alarm);
    }

    /// R290, R5761000 the greedy baseline at a human's resources beats the AI at AI_TUTORIAL in as many of its
    /// 13 games as a greedy as strong as measured reaches in 19 runs of 20
    #[test]
    #[ignore = "daily: the tier's 21 games; r290_tier_game_seats_…, r5761000_the_run_needs_… and the engine's R290 tests hold the rule per pull request"]
    #[expect(
        clippy::disallowed_methods,
        reason = "std::io::stdout: the daily result line goes past the test harness's capture, as the gates' do"
    )]
    fn r290_r5761000_the_greedy_baseline_at_a_humans_resources_beats_the_ai_at_ai_tutorial_in_the_wins_the_gate_rule_asks()
     {
        let games = run(Tier::Tutorial);
        assert_eq!(games.len() as i32, TUTORIAL_TIER.tutorial_games);
        let wins = wins_of(games, None);
        let needed = greedy_wins_needed();
        // Written to stdout past the test harness's capture, as the gates write theirs.
        let _ = writeln!(
            std::io::stdout(),
            "[R290 tutorial tier] greedy won {wins} of {} against AI_TUTORIAL; {needed} needed",
            games.len(),
        );
        assert!(wins >= needed, "not won: {}", not_won(games));
    }

    /// R290 on seeds 1–8 the same greedy wins more games against AI_TUTORIAL than against Easy, by at least 1
    #[test]
    #[ignore = "daily: the tier's 21 games; r290_tier_game_seats_… and the engine's R290 tests hold the rule per pull request"]
    #[expect(
        clippy::disallowed_methods,
        reason = "std::io::stdout: the daily result line goes past the test harness's capture, as the gates' do"
    )]
    fn r290_on_seeds_1_8_the_same_greedy_wins_more_games_against_ai_tutorial_than_against_easy_by_at_least_1()
    {
        let easy_games = run(Tier::Easy);
        assert_eq!(easy_games.len() as i32, TUTORIAL_TIER.easy_games);
        let tutorial = wins_of(run(Tier::Tutorial), Some(TUTORIAL_TIER.easy_games));
        let easy = wins_of(easy_games, None);
        let _ = writeln!(
            std::io::stdout(),
            "[R290 tutorial tier] on seeds 1-{} greedy won {tutorial} against AI_TUTORIAL and {easy} against Easy",
            TUTORIAL_TIER.easy_games
        );
        assert!(
            tutorial - easy >= TUTORIAL_TIER.greedy_margin_over_easy,
            "AI_TUTORIAL {tutorial}, Easy {easy}; Easy not won: {}",
            not_won(easy_games)
        );
    }

    /// R290 every game at either tier is clean: nothing rejected or thrown, no fallback, a result, and a replay that matches
    #[test]
    #[ignore = "daily: the tier's 21 games; r290_tier_game_seats_… and the engine's R290 tests hold the rule per pull request"]
    fn r290_every_game_at_either_tier_is_clean_nothing_rejected_or_thrown_no_fallback_a_result_and_a_replay_that_matches()
     {
        for tier in [Tier::Tutorial, Tier::Easy] {
            let games = run(tier);
            assert_eq!(games.len() as i32, tier_games(tier), "{}", tier.name());
            for game in games {
                let label = format!("{} {}", tier.name(), game.config.seed);
                assert!(game.record.rejected.is_empty(), "{label}");
                assert!(game.record.thrown.is_empty(), "{label}");
                assert_eq!(game.record.fallbacks, 0, "{label}");
                assert!(game.record.result.is_some(), "{label}");
                assert_eq!(game.replay_errors, 0, "{label}");
                assert_eq!(game.replay_hash, game.record.hash, "{label}");
            }
        }
    }
}

/// R2201000: a lesson's game, the AI under AI_TUTORIAL against a human seat under the floored
/// TUTORIAL_HUMAN who only keeps its hand and ends its turns, dealt as `tier_game` deals game `n`.
fn passive_lesson(n: i32) -> (GameState, i32) {
    let config = tier_game(Tier::Tutorial, n);
    let human = human_seat_of(n);
    let ai_seat = human.opponent();
    let mut handicaps = config.handicaps.clone().expect("a tutorial game is handicapped");
    *handicaps.slot(human) = Some(TUTORIAL_HUMAN);
    *handicaps.slot(ai_seat) = Some(AI_TUTORIAL);
    let mut state = begin_game(&create_game(&CreateGameOptions {
        seed: config.seed.clone(),
        decks: config.decks.clone(),
        handicaps: Some(handicaps),
        ..Default::default()
    }))
    .state;
    let mut ai = AiOptions::with_budget(create_rng(&format!("{}:ai", config.seed), 0), AI_GATE_BUDGET);
    let mut steps = 0;
    while state.result.is_none() {
        steps += 1;
        assert!(steps < 3000, "{}: the lesson ends", config.seed);
        let seat = seat_to_act(&state).expect("a seat to act");
        let body = if seat == ai_seat {
            decide(&state, ai_seat, &mut ai).expect("the AI decides").action
        } else if let Some(pending) = &state.pending {
            ActionBody::Answer {
                choice_id: pending.id.clone(),
                selection: pending
                    .options
                    .iter()
                    .take(pending.min.max(0) as usize)
                    .map(|o| o.selection.clone())
                    .collect(),
            }
        } else if state.mulligan.is_some() {
            ActionBody::Mulligan {
                keep: state.players[seat]
                    .hand
                    .iter()
                    .map(|card| card.id.clone())
                    .collect(),
            }
        } else {
            ActionBody::EndTurn
        };
        let result = reduce(&state, &Action::new(body, seat, format!("pl{steps}")));
        assert!(result.error.is_none(), "{}: {:?}", config.seed, result.error);
        state = result.state;
        assert!(
            state.players[human].hero.health >= TUTORIAL_HERO_FLOOR,
            "{}: the floor holds",
            config.seed
        );
    }
    (state, steps)
}

mod r2201000_a_lesson_cannot_be_lost {
    use super::*;

    /// The tutorial's games end in the human's win when the human does nothing at all: the AI's 12-card
    /// deck runs out, and fatigue takes its 20 health before the turn cap. Part 12's "never a draw"
    /// stands on this (R2201000).
    #[test]
    fn r2201000_a_floored_human_who_only_ends_turns_beats_the_ai_at_ai_tutorial_by_its_fatigue_before_the_turn_cap()
     {
        for n in 1..=2 {
            let (state, _) = passive_lesson(n);
            let result = state.result.expect("over");
            assert_eq!(
                result.winner,
                Winner::from(human_seat_of(n)),
                "game {n}: {result:?}"
            );
            assert_eq!(result.reason, GameOverReason::HeroDeath, "game {n}");
            assert!(
                state.turn < TURN_CAP_PLAYER_TURNS,
                "game {n}: turn {}",
                state.turn
            );
            assert!(
                state.players[human_seat_of(n).opponent()].fatigue_count > 0,
                "game {n}: by fatigue"
            );
        }
    }
}
