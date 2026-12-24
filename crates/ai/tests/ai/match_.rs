//! The match harness and baselines (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B26, B27).
//!
//! B26: `play_match` is deterministic and its log folds to its hash (R180). B27: `random_action` (§10.7),
//! `greedy_action` takes the candidate with the best one-ply evaluation.

use std::panic::catch_unwind;
use std::sync::OnceLock;

use indexmap::IndexMap;
use jackioh_ai::{
    AI_EVAL, AI_GATE, AI_GATE_BUDGET, AI_MULLIGAN, AI_SEARCH, AiOptions, GREEDY_EVAL, MatchConfig,
    MatchHooks, MatchRecord, MatchSetup, Matchup, NextSwing, Prices, SeatController, action_key,
    candidate_actions, decide, evaluate, game_config, greedy_action, play_match, random_action,
    surcharge_nodes,
};
use jackioh_engine::testkit::{
    AI_DIFFICULTY, Action, ActionBody, ActionType, DECK_SIZE, FoldArgs, GameState, PerPlayer, PerPlayerOpt,
    PlayerId, Rng, Selection, Value, create_rng, def_of, fold, hash_state, json, json_as, query_cost, reduce,
    seat_to_act, subsystems,
};

use super::support::{
    AI, HUMAN, act, assert_no_draw_play, dealt_game, is_legal, random_decks, random_decks_sized,
    random_policy_states, register_cards, scenario,
};

fn random_vs_random(seed: &str) -> MatchConfig {
    MatchConfig {
        seed: seed.to_string(),
        decks: random_decks(seed),
        handicaps: None,
        controllers: PerPlayer::new(SeatController::Random, SeatController::Random),
        max_actions: None,
        setup: MatchSetup::default(),
    }
}

fn fold_args(seed: &str, config: &MatchConfig, record: &MatchRecord, with_handicaps: bool) -> FoldArgs {
    let mut args = json!({ "seed": seed, "decks": config.decks, "log": record.log });
    if with_handicaps && let Some(handicaps) = &config.handicaps {
        args["handicaps"] = serde_json::to_value(handicaps).expect("handicaps serialize");
    }
    json_as(args)
}

fn expect_folds(config: &MatchConfig, record: &MatchRecord) {
    let replayed = fold(&fold_args(&config.seed, config, record, true));
    assert!(replayed.errors.is_empty(), "{}", config.seed);
    assert_eq!(hash_state(&replayed.state), record.hash, "{}", config.seed);
    assert_eq!(replayed.state.result, record.result, "{}", config.seed);
}

/// Gate game 1: the AI against the random player.
fn gate_game_config() -> MatchConfig {
    register_cards();
    game_config(Matchup::AiVsRandom, 1, AI_GATE_BUDGET, AI_GATE.seed_series)
}

/// Gate game 1 played plain, once for the tests that read it.
fn gate_game() -> &'static MatchRecord {
    static GAME: OnceLock<MatchRecord> = OnceLock::new();
    GAME.get_or_init(|| play_match(&gate_game_config(), &mut MatchHooks::default()))
}

/// Gate game 1 played again with the timing hook, and each position the hook was handed.
struct TimedGame {
    record: MatchRecord,
    positions: Vec<(GameState, PlayerId, Rng)>,
}

fn timed_gate_game() -> &'static TimedGame {
    static GAME: OnceLock<TimedGame> = OnceLock::new();
    GAME.get_or_init(|| {
        let config = gate_game_config();
        let mut positions = Vec::new();
        let record = {
            let mut hooks = MatchHooks {
                time_decision: Some(Box::new(
                    |state: &GameState, seat: PlayerId, rng: &Rng, run: &mut dyn FnMut()| {
                        positions.push((state.clone(), seat, rng.clone()));
                        run();
                    },
                )),
                ..MatchHooks::default()
            };
            play_match(&config, &mut hooks)
        };
        TimedGame { record, positions }
    })
}

mod play_match_b26 {
    use super::*;

    #[test]
    fn b26_a_random_vs_random_match_is_deterministic_finishes_and_folds_back_to_its_hash() {
        let config = random_vs_random("match-rr");
        let first = play_match(&config, &mut MatchHooks::default());
        let second = play_match(&config, &mut MatchHooks::default());

        assert_eq!(second.log, first.log);
        assert_eq!(second.hash, first.hash);
        assert_eq!(second.result, first.result);
        assert!(first.result.is_some());
        assert!(first.rejected.is_empty());
        assert!(first.thrown.is_empty());
        assert!(!first.log.is_empty());
        expect_folds(&config, &first);
    }

    #[test]
    fn r7024000_an_ai_matchs_rows_number_its_decisions_and_its_fallbacks_and_name_each_action() {
        let config = gate_game_config();
        let record = gate_game();
        assert_eq!(record.decision_rows_cut, 0, "a normal game is under the cap");
        assert!(record.rejected.is_empty() && record.thrown.is_empty());
        assert_eq!(record.decision_rows.len() as i32, record.decisions);
        assert_eq!(
            record.decision_rows.iter().filter(|row| row.fallback).count() as i32,
            record.fallbacks
        );
        assert_eq!(
            record
                .decision_rows
                .iter()
                .map(|row| row.sim_panics)
                .sum::<usize>(),
            record.sim_panics
        );
        assert_eq!(
            record
                .decision_rows
                .iter()
                .filter_map(|row| row.stats)
                .map(|stats| stats.nodes)
                .sum::<usize>(),
            record.nodes
        );
        let ai_seat = if config.controllers.p1.kind() == "ai" {
            PlayerId::P1
        } else {
            PlayerId::P2
        };
        let mut last: Option<usize> = None;
        for row in &record.decision_rows {
            assert_eq!(row.seat, ai_seat, "only the AI seat decides here");
            assert!(
                last.is_none_or(|last| row.at > last),
                "the rows go in action order"
            );
            last = Some(row.at);
            let logged = record.log.get(row.at).expect("a row names an action of the log");
            assert_eq!(logged.player_id, ai_seat);
            // A refused decision is replaced, so the logged action may differ; a clean game refuses none.
            assert_eq!(row.action.as_ref(), Some(&logged.body));
        }
        // Rows are no part of the game: the same config plays on, timed or not, and the log folds as before.
        let again = &timed_gate_game().record;
        assert_eq!(again.decision_rows, record.decision_rows);
        assert_eq!(again.hash, record.hash);
    }

    #[test]
    fn b26_a_records_log_does_not_fold_to_its_hash_under_another_seed() {
        let config = random_vs_random("match-other-seed");
        let record = play_match(&config, &mut MatchHooks::default());
        let replayed = fold(&fold_args("match-other-seed-not", &config, &record, false));
        let same = replayed.errors.is_empty() && hash_state(&replayed.state) == record.hash;
        assert!(!same);
    }

    #[test]
    fn b26_a_handicapped_match_folds_only_with_its_handicaps() {
        let seed = "match-rr-medium";
        let mut config = random_vs_random(seed);
        config.decks = random_decks_sized(seed, (DECK_SIZE, AI_DIFFICULTY.medium.deck_size));
        config.handicaps = Some(PerPlayerOpt {
            p1: None,
            p2: Some(AI_DIFFICULTY.medium),
        });
        let record = play_match(&config, &mut MatchHooks::default());
        assert!(record.result.is_some());
        expect_folds(&config, &record);
        let own = fold(&config.fold_args(record.log.clone()));
        assert!(own.errors.is_empty(), "{:?}", own.errors);
        assert_eq!(hash_state(&own.state), record.hash);
        let unhandicapped = fold_args(seed, &config, &record, false);
        assert!(catch_unwind(|| fold(&unhandicapped)).is_err());
    }

    #[test]
    fn b26_a_match_cut_off_at_max_actions_has_no_result_and_its_partial_log_still_folds_to_its_hash() {
        let mut config = random_vs_random("match-cut");
        config.max_actions = Some(7);
        let record = play_match(&config, &mut MatchHooks::default());
        assert!(record.result.is_none());
        assert!(!record.log.is_empty());
        assert!(record.log.len() <= 7);
        expect_folds(&config, &record);
    }

    #[test]
    #[ignore = "daily: a whole gate game twice; b26_an_ai_vs_greedy_games_opening_is_deterministic_and_folds_to_its_hash plays its opening twice per pull request"]
    fn b26_an_ai_vs_greedy_gate_game_is_deterministic_and_folds_to_its_hash_with_nothing_rejected() {
        expect_ai_vs_greedy_is_deterministic(None);
    }

    /// The gate game above, cut off after its first turns.
    #[test]
    fn b26_an_ai_vs_greedy_games_opening_is_deterministic_and_folds_to_its_hash() {
        expect_ai_vs_greedy_is_deterministic(Some(OPENING_ACTIONS));
    }

    const OPENING_ACTIONS: usize = 24;

    fn expect_ai_vs_greedy_is_deterministic(max_actions: Option<usize>) {
        register_cards();
        let mut config = game_config(Matchup::AiVsGreedy, 1, AI_GATE_BUDGET, AI_GATE.seed_series);
        config.max_actions = max_actions;
        let first = play_match(&config, &mut MatchHooks::default());
        let second = play_match(&config, &mut MatchHooks::default());
        assert_eq!(second.log, first.log);
        assert_eq!(second.hash, first.hash);
        assert!(first.rejected.is_empty());
        assert!(first.thrown.is_empty());
        assert!(first.decisions > 0);
        assert!(first.nodes > 0);
        expect_folds(&config, &first);
    }

    #[test]
    fn b26_a_match_cut_off_after_one_action_holds_exactly_that_action_and_no_result() {
        let mut config = random_vs_random("match-cut-one");
        config.max_actions = Some(1);
        let record = play_match(&config, &mut MatchHooks::default());
        assert!(record.result.is_none());
        assert!(record.log.len() <= 1);
        expect_folds(&config, &record);
    }

    #[test]
    fn b26_after_action_sees_every_accepted_action_with_the_true_states_either_side_of_it() {
        let config = random_vs_random("match-hooks");
        let mut seen: Vec<(GameState, GameState, PlayerId, ActionBody)> = Vec::new();
        let record = {
            let mut hooks = MatchHooks {
                after_action: Some(Box::new(
                    |before: &GameState, after: &GameState, seat: PlayerId, action: &ActionBody| {
                        seen.push((before.clone(), after.clone(), seat, action.clone()));
                    },
                )),
                ..MatchHooks::default()
            };
            play_match(&config, &mut hooks)
        };
        assert_eq!(seen.len(), record.log.len());
        for (at, (before, _after, seat, action)) in seen.iter().enumerate() {
            let logged = &record.log[at];
            assert_eq!(*seat, logged.player_id, "action {at}");
            assert_eq!(action.action_type(), logged.action_type(), "action {at}");
            if at > 0 {
                assert_eq!(hash_state(before), hash_state(&seen[at - 1].1), "action {at}");
            }
        }
        assert_eq!(
            seen.last().map(|call| hash_state(&call.1)),
            Some(record.hash.clone())
        );
    }

    #[test]
    fn b26_time_decision_wraps_the_controller_calls_without_changing_the_match() {
        let config = random_vs_random("match-timing");
        let mut calls = 0;
        let timed = {
            let mut hooks = MatchHooks {
                time_decision: Some(Box::new(
                    |_state: &GameState, _seat: PlayerId, _rng: &Rng, run: &mut dyn FnMut()| {
                        calls += 1;
                        run();
                    },
                )),
                ..MatchHooks::default()
            };
            play_match(&config, &mut hooks)
        };
        assert!(calls > 0);
        assert_eq!(timed.hash, play_match(&config, &mut MatchHooks::default()).hash);
    }

    #[test]
    fn r977000_the_timing_hook_hands_out_each_position_and_deciding_it_again_plays_the_matchs_action() {
        const REDECIDED: usize = 6;
        let config = gate_game_config();
        let TimedGame { record, positions } = timed_gate_game();
        assert!(record.thrown.is_empty());
        assert!(record.rejected.is_empty());
        assert_eq!(positions.len(), record.log.len());

        let mut redecided = 0;
        for (at, (state, seat, rng)) in positions.iter().enumerate() {
            if redecided == REDECIDED {
                break;
            }
            if !matches!(config.controllers[*seat], SeatController::Ai { .. }) {
                continue;
            }
            let mut options = AiOptions {
                rng: rng.clone(),
                budget: AI_GATE_BUDGET,
                should_stop: None,
                wrap_up: None,
            };
            let again = decide(state, *seat, &mut options).map(|decision| decision.action);
            assert_eq!(again.as_ref(), Some(&record.log[at].body), "position {at}");
            redecided += 1;
        }
        assert_eq!(redecided, REDECIDED);
    }

    /// Game 1 of decide.rs's gate-game rule, off the record this binary shares.
    #[test]
    fn r188_b21_in_gate_game_1_the_ais_log_holds_no_concede_no_offer_draw_and_no_accepting_answer_draw() {
        assert_no_draw_play(&gate_game_config(), gate_game(), 1);
    }
}

fn open_board(p1: Value, p2: Value) -> GameState {
    register_cards();
    scenario(json!({ "seed": "match-greedy", "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn eval(state: &GameState) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
}

fn one_ply(state: &GameState) -> IndexMap<String, f64> {
    let mut values = IndexMap::new();
    for (at, action) in candidate_actions(state, AI, Prices::NONE).into_iter().enumerate() {
        if action.action_type() == ActionType::EndTurn {
            continue;
        }
        let key = action_key(&action);
        let kind = action.action_type();
        let result = reduce(state, &Action::new(action, AI, format!("greedy-oracle-{at}")));
        if let Some(error) = result.error {
            panic!("{kind} refused: {error}");
        }
        values.insert(key, eval(&result.state));
    }
    values
}

fn expect_greedy(state: &GameState, label: &str) -> ActionBody {
    let chosen = greedy_action(state, AI, &mut create_rng(&format!("match-greedy:{label}"), 0))
        .unwrap_or_else(|| panic!("{label}: greedyAction returned null"));
    assert!(is_legal(state, AI, &chosen), "{label}");

    let values = one_ply(state);
    let standing = eval(state);
    let best = values.values().copied().fold(f64::NEG_INFINITY, f64::max);
    if values.is_empty() || best <= standing {
        assert_eq!(chosen, ActionBody::EndTurn, "{label}");
    } else {
        assert_ne!(chosen.action_type(), ActionType::EndTurn, "{label}");
        assert_eq!(
            values.get(&action_key(&chosen)).copied(),
            Some(best),
            "{label}: {}",
            serde_json::to_string(&chosen).unwrap()
        );
    }
    chosen
}

mod the_baselines_b27 {
    use super::*;

    #[test]
    fn b27_greedy_action_takes_the_candidate_with_the_best_one_ply_evaluate_on_a_busy_board() {
        let state = open_board(
            json!({ "hand": ["core-008", "core-020"], "field": ["core-011"] }),
            json!({ "field": ["core-008"] }),
        );
        let chosen = expect_greedy(&state, "busy");
        assert_ne!(chosen.action_type(), ActionType::EndTurn);
    }

    #[test]
    fn b27_greedy_action_takes_a_winning_attack() {
        let state = open_board(json!({ "field": ["core-011"] }), json!({ "health": 3 }));
        let chosen = expect_greedy(&state, "winning");
        assert_eq!(chosen.action_type(), ActionType::Attack);
        let result = reduce(&state, &Action::new(chosen, AI, "greedy-win"));
        assert_eq!(
            result.state.result.and_then(|result| result.winner.player()),
            Some(AI)
        );
    }

    #[test]
    fn b27_greedy_action_ends_the_turn_when_no_candidate_beats_standing_still() {
        let state = open_board(json!({ "field": ["core-008"] }), json!({ "field": ["core-019"] }));
        expect_greedy(&state, "stand-still");
    }

    #[test]
    fn b27_greedy_action_with_only_end_turn_available_ends_the_turn() {
        let state = open_board(json!({}), json!({ "field": ["core-008"] }));
        assert_eq!(
            greedy_action(&state, AI, &mut create_rng("match-greedy-only", 0)),
            Some(ActionBody::EndTurn)
        );
    }

    fn greedy_eval(state: &GameState) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL)
    }

    /// Mr. Vanilla on an empty row is offered in two lanes that score alike; a tie keeps the earlier.
    #[test]
    fn b27_greedy_action_keeps_the_earlier_of_two_candidates_that_tie() {
        let state = open_board(json!({ "hand": ["core-008"] }), json!({}));
        let plays: Vec<ActionBody> = candidate_actions(&state, AI, Prices::NONE)
            .into_iter()
            .filter(|action| action.action_type() == ActionType::Play)
            .collect();
        assert_eq!(plays.len(), 2, "{plays:?}");
        assert_ne!(plays[0], plays[1]);
        let scores: Vec<f64> = plays
            .iter()
            .map(|play| greedy_eval(&act(&state, AI, play)))
            .collect();
        assert_eq!(scores[0], scores[1]);
        assert!(scores[0] > greedy_eval(&state));
        assert_eq!(
            greedy_action(&state, AI, &mut create_rng("match-greedy-tie", 0)),
            Some(plays[0].clone())
        );
    }

    /// A Tradable card no mana here pays for, dead in hand, so its Trade is searched (R7403000).
    const GRUM: &str = "stand-in (9) 20/20 Tradable";

    /// R1838000: with no mana, a Trade of the only hand card for a draw from a library of its copies changes
    /// nothing the evaluation reads, so it does not beat standing still.
    #[test]
    fn b27_greedy_action_ends_the_turn_when_its_best_candidate_only_ties_standing_still() {
        let mut state = open_board(
            json!({ "hand": [GRUM], "library": [GRUM, GRUM], "mana": 0 }),
            json!({}),
        );
        // R345: the turn does not end by itself once the Trade leaves nothing else (R82).
        state.players[AI].auto_end_turn = Some(false);
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        assert_eq!(candidates.len(), 2, "{candidates:?}");
        assert_eq!(candidates[0].action_type(), ActionType::Trade);
        assert_eq!(candidates[1], ActionBody::EndTurn);
        let traded = act(&state, AI, &candidates[0]);
        assert_eq!(greedy_eval(&traded), greedy_eval(&state));
        assert_eq!(
            greedy_action(&state, AI, &mut create_rng("match-greedy-trade", 0)),
            Some(ActionBody::EndTurn)
        );
    }

    /// Flood, Twisting Nether, Genn's Greed and True Strike: three (4) Spells, then the (1) True Strike.
    const PARETO_HAND: [&str; 4] = ["core-017", "core-088", "core-094", "core-044"];

    /// The AI holding `hand` and 4 mana against the enemy hero at 4 health, whose face-up Pareto
    /// Optimality (M #71) makes each play pay `AI_SEARCH.judged_card_nodes` per hand card beyond its own
    /// node (#1240). Its candidates and the winning True Strike.
    fn pareto_board(hand: &[&str]) -> (GameState, Vec<ActionBody>, ActionBody) {
        let state = open_board(
            json!({ "hand": hand, "mana": 4 }),
            json!({ "health": 4, "backrow": [{ "def": "meditative-071", "faceUp": true }] }),
        );
        assert!(subsystems::watching(&state, AI));
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        assert_eq!(candidates.len(), 6, "{candidates:?}");
        let strike = candidates[3].clone();
        assert!(
            matches!(&strike, ActionBody::Play { targets: Some(targets), .. }
                if targets.first() == Some(&Selection::Hero { player: HUMAN })),
            "{strike:?}"
        );
        let won = act(&state, AI, &strike);
        assert_eq!(won.result.and_then(|result| result.winner.player()), Some(AI));
        (state, candidates, strike)
    }

    /// Every candidate gets its one simulation, surcharge included, on a counter of its own (R4799000):
    /// True Strike's first variant, on the enemy hero at 4 health, wins.
    #[test]
    fn b27_greedy_action_simulates_every_candidate_on_its_budget_surcharges_included() {
        let (state, _, strike) = pareto_board(&PARETO_HAND);
        assert_eq!(
            surcharge_nodes(&state, AI, &strike),
            AI_SEARCH.judged_card_nodes as usize * state.players[AI].hand.len()
        );
        assert_eq!(
            greedy_action(&state, AI, &mut create_rng("match-greedy-budget", 0)),
            Some(strike.clone())
        );
    }

    /// R4799000: with a fifth card in hand, a (9) Unit it cannot play, each surcharge is 15 and the four
    /// plays up to True Strike take 64 nodes, more than the 54 one counter of `1 + max_auto_answers` gave
    /// all six, which refused the strike. Each pays its own, and greedy takes the lethal.
    #[test]
    fn r4799000_greedy_action_pays_each_candidates_surcharge_whatever_the_ones_before_it_took() {
        let mut hand = PARETO_HAND.to_vec();
        hand.push("stand-in (9) 9/9");
        let (state, candidates, strike) = pareto_board(&hand);
        let per_play = 1 + surcharge_nodes(&state, AI, &strike);
        assert!(4 * per_play > candidates.len() * (1 + AI_SEARCH.max_auto_answers as usize));
        assert_eq!(
            greedy_action(&state, AI, &mut create_rng("match-greedy-budget", 0)),
            Some(strike.clone())
        );
    }

    #[test]
    fn b27_greedy_action_keeps_the_cheap_cards_at_the_mulligan_and_declines_a_draw_offer() {
        let dealt = dealt_game("match-greedy-mulligan");
        let mulligan = greedy_action(&dealt, PlayerId::P1, &mut create_rng("match-greedy-mulligan", 0));
        assert_eq!(
            mulligan.as_ref().map(ActionBody::action_type),
            Some(ActionType::Mulligan)
        );
        let mut keep: Vec<String> = dealt
            .players
            .p1
            .hand
            .iter()
            .filter(|card| query_cost(def_of(Some(&dealt), &card.def_id)) <= AI_MULLIGAN.keep_max_cost)
            .map(|card| card.id.clone())
            .collect();
        keep.sort();
        let kept = match &mulligan {
            Some(ActionBody::Mulligan { keep }) => {
                let mut sorted = keep.clone();
                sorted.sort();
                Some(sorted)
            }
            _ => None,
        };
        assert_eq!(kept, Some(keep));

        let humans_turn = scenario(json!({
            "seed": "match-greedy-offer",
            "active": HUMAN,
            "turn": 10,
            "p1": { "hand": ["core-008"] },
            "p2": { "hand": ["core-011"], "field": ["core-008"] },
        }))
        .state()
        .clone();
        let offered = act(&humans_turn, HUMAN, ActionBody::OfferDraw);
        assert_eq!(
            greedy_action(&offered, AI, &mut create_rng("match-greedy-offer", 0)),
            Some(ActionBody::AnswerDraw { accept: false })
        );
    }

    #[test]
    fn b27_greedy_action_returns_null_when_the_seat_owes_nothing() {
        register_cards();
        let humans_turn = scenario(json!({
            "seed": "match-greedy-null",
            "active": HUMAN,
            "turn": 10,
            "p2": { "hand": ["core-011"] },
        }))
        .state()
        .clone();
        assert_eq!(
            greedy_action(&humans_turn, AI, &mut create_rng("match-greedy-null", 0)),
            None
        );
    }

    #[test]
    fn b27_random_action_returns_null_for_a_seat_that_owes_nothing() {
        register_cards();
        let humans_turn = scenario(json!({
            "seed": "match-random-null",
            "active": HUMAN,
            "turn": 10,
            "p2": { "hand": ["core-011"] },
        }))
        .state()
        .clone();
        assert_eq!(
            random_action(&humans_turn, AI, &mut create_rng("match-random-null", 0)),
            None
        );
        // R265: both seats owe a mulligan at once; p2 owes none only once it has answered.
        let dealt = dealt_game("match-random-null-mulligan");
        assert_eq!(
            random_action(
                &dealt,
                PlayerId::P2,
                &mut create_rng("match-random-null-mulligan", 0)
            )
            .map(|action| action.action_type()),
            Some(ActionType::Mulligan)
        );
        let answered = act(&dealt, PlayerId::P2, ActionBody::Mulligan { keep: vec![] });
        assert_eq!(
            random_action(
                &answered,
                PlayerId::P2,
                &mut create_rng("match-random-null-mulligan", 0)
            ),
            None
        );
    }

    #[test]
    fn b27_greedy_action_is_always_legal_and_never_concedes_offers_or_accepts_a_draw_across_real_states() {
        let states: Vec<GameState> = random_policy_states("match-greedy-real", 7, 500)
            .into_iter()
            .filter(|state| state.result.is_none())
            .collect();
        assert!(states.len() > 5);
        for (at, state) in states.iter().enumerate() {
            let seat = seat_to_act(state).expect("a live game has a seat to act");
            let chosen = greedy_action(
                state,
                seat,
                &mut create_rng(&format!("match-greedy-real:{at}"), 0),
            );
            let action = chosen.unwrap_or_else(|| panic!("state {at}"));
            assert!(
                is_legal(state, seat, &action),
                "state {at}: {}",
                serde_json::to_string(&action).unwrap()
            );
            assert!(!matches!(
                action.action_type(),
                ActionType::Concede | ActionType::OfferDraw
            ));
            if let ActionBody::AnswerDraw { accept } = action {
                assert!(!accept);
            }
        }
    }

    #[test]
    fn b27_random_action_is_subsystems_choose_action_under_the_same_rng_from_both_seats_across_real_states() {
        let mut states = vec![
            open_board(
                json!({ "hand": ["core-008", "core-020"], "field": ["core-011"] }),
                json!({ "field": ["core-008"] }),
            ),
            dealt_game("match-random-dealt"),
        ];
        states.extend(random_policy_states("match-random-real", 19, 400));
        for (at, state) in states.iter().enumerate() {
            for seat in [PlayerId::P1, PlayerId::P2] {
                let mut ours = create_rng(&format!("match-random:{at}:{seat}"), 0);
                let mut theirs = create_rng(&format!("match-random:{at}:{seat}"), 0);
                assert_eq!(
                    random_action(state, seat, &mut ours),
                    subsystems::choose_action(state, seat, &mut theirs),
                    "state {at} {seat}"
                );
                assert_eq!(ours.cursor(), theirs.cursor(), "state {at} {seat}");
            }
        }
    }
}
