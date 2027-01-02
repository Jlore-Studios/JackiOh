//! #1429: the search counts the panics it catches apart from the simulations the reducer only refuses
//! (`SearchStats.sim_panics`, part of `sim_errors`), and keeps the first one's message. In WebAssembly a
//! panic is a trap no `catch_unwind` sees, so the gates fail on any.
//!
//! Each test swaps one card's script for one that panics, through the testkit's `register_scripts`
//! (this thread only): The Coin's play, or Mr. Vanilla's end of turn.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, budget_counter, is_legal, random_decks};

pub const COIN_PANIC: &str = "ai-test #1429: The Coin's play panicked";
const END_PANIC: &str = "ai-test #1429: Mr. Vanilla's end of turn panicked";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &["core-011", "core-020", "core-011", "core-020"];
const TURN: i32 = 9;
const MATCH_BUDGET: SearchBudget = SearchBudget {
    nodes: 120,
    lethal_nodes: 20,
    ..AI_BUDGET
};
const MATCH_ACTIONS: usize = 60;

fn install_with(def_id: &str, script: Script) {
    jackioh_cards::register_all();
    let mut scripts = registered_scripts();
    scripts.insert(
        def_id.to_string(),
        CardScripts {
            base: script.clone(),
            radiant: script,
        },
    );
    register_scripts(scripts);
}

/// The Coin panics when it resolves: a Spell's script is its `cry` (`t_coin.rs`).
pub fn install_panicking_coin() {
    install_with(
        COIN_DEF_ID,
        Script {
            cry: Some(hook(|_ctx| -> Vec<Effect> { panic!("{COIN_PANIC}") })),
            ..Script::default()
        },
    );
}

/// The AI's turn 9 with The Coin and Tempo Timmy in hand and 1 crystal.
fn coin_in_hand(seed: &str) -> GameState {
    jackioh_cards::register_all();
    let state = scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": TURN,
        "p1": { "hand": [COIN_DEF_ID, "core-011"], "mana": 1, "library": LIBRARY },
        "p2": { "library": LIBRARY },
    }))
    .state()
    .clone();
    install_panicking_coin();
    state
}

fn coin_play(state: &GameState) -> ActionBody {
    let coin = state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == COIN_DEF_ID)
        .map(|card| card.id.clone())
        .expect("the AI holds The Coin");
    legal_actions(state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == coin))
        .expect("The Coin's play is legal")
}

#[test]
fn a_panicking_simulated_play_is_counted_apart_and_decide_still_answers_a_legal_action() {
    let seed = "sim-panics-play";
    let state = coin_in_hand(seed);

    let counter = budget_counter();
    let step = simulate(&state, AI, &coin_play(&state), &counter, Prices::NONE);
    assert_eq!(step, Some(Err(COIN_PANIC.to_string())));
    assert_eq!(counter.sim_errors(), 1);
    assert_eq!(counter.sim_panics(), 1);
    assert_eq!(counter.first_sim_panic().as_deref(), Some(COIN_PANIC));

    let decision = decide(&state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts");
    assert!(is_legal(&state, AI, &decision.action), "{decision:?}");
    assert!(decision.stats.sim_panics >= 1, "{:?}", decision.stats);
    assert!(
        decision.stats.sim_errors >= decision.stats.sim_panics,
        "{:?}",
        decision.stats
    );
    assert_eq!(decision.first_sim_panic.as_deref(), Some(COIN_PANIC));
}

#[test]
fn a_refused_simulation_counts_in_sim_errors_and_not_in_sim_panics() {
    let state = coin_in_hand("sim-panics-refused");
    let counter = budget_counter();
    // p2 may not end p1's turn: the reducer refuses it, nothing panics.
    let step = simulate(&state, HUMAN, &ActionBody::EndTurn, &counter, Prices::NONE);
    assert!(matches!(step, Some(Err(_))), "{step:?}");
    assert_eq!(counter.sim_errors(), 1);
    assert_eq!(counter.sim_panics(), 0);
    assert_eq!(counter.first_sim_panic(), None);
}

#[test]
fn a_panic_in_the_opponents_reply_is_counted_and_keeps_its_message() {
    jackioh_cards::register_all();
    let s = scenario(json!({
        "seed": "sim-panics-reply",
        "active": "p1",
        "turn": TURN,
        "p1": { "library": LIBRARY },
        "p2": { "field": [VANILLA], "library": LIBRARY },
    }));
    let handed = act(s.state(), AI, &ActionBody::EndTurn);
    assert_eq!(handed.active, HUMAN);
    install_with(
        VANILLA,
        Script {
            end_of_turn: Some(hook(|_ctx| -> Vec<Effect> { panic!("{END_PANIC}") })),
            ..Script::default()
        },
    );

    let counter = create_node_counter(20, None);
    let after =
        simulate_reply(&handed, AI, &counter, &hidden_card_ids(&handed, AI), Prices::NONE).expect("a reply");
    // Vanilla attacks, then its end of turn panics inside the reply's endTurn: the reply stops there,
    // still p2's turn.
    assert_eq!(after.active, HUMAN);
    assert_eq!(counter.sim_panics(), 1);
    assert_eq!(counter.sim_errors(), 1);
    assert_eq!(counter.first_sim_panic().as_deref(), Some(END_PANIC));
}

#[test]
fn a_match_record_sums_its_search_panics_and_names_the_seat_of_the_first() {
    install_panicking_coin();
    let seed = "sim-panics-match";
    let record = play_match(
        &MatchConfig {
            seed: seed.into(),
            decks: random_decks(seed),
            handicaps: None,
            controllers: PerPlayer {
                p1: SeatController::Random,
                p2: SeatController::Ai {
                    budget: Some(MATCH_BUDGET),
                    skill: None,
                },
            },
            max_actions: Some(MATCH_ACTIONS),
            setup: MatchSetup::default(),
        },
        &mut MatchHooks::default(),
    );
    // p2 goes second, so it is dealt The Coin (R244), and its searches try playing it.
    assert!(record.thrown.is_empty(), "{:?}", record.thrown);
    assert!(
        record.sim_panics >= 1,
        "no search panic in {} decisions",
        record.decisions
    );
    assert_eq!(
        record.first_sim_panic,
        Some(SimPanic {
            seat: HUMAN,
            message: COIN_PANIC.to_string(),
        })
    );
}

#[test]
fn r7024000_a_match_keeps_a_row_for_each_panicking_decision_naming_its_action_seat_and_cost() {
    install_panicking_coin();
    let seed = "sim-panics-match";
    let record = play_match(
        &MatchConfig {
            seed: seed.into(),
            decks: random_decks(seed),
            handicaps: None,
            controllers: PerPlayer {
                p1: SeatController::Random,
                p2: SeatController::Ai {
                    budget: Some(MATCH_BUDGET),
                    skill: None,
                },
            },
            max_actions: Some(MATCH_ACTIONS),
            setup: MatchSetup::default(),
        },
        &mut MatchHooks::default(),
    );
    let panicked: Vec<&MatchDecisionRow> = record
        .decision_rows
        .iter()
        .filter(|row| row.sim_panics > 0)
        .collect();
    assert!(
        !panicked.is_empty(),
        "no panicking decision's row in {:?}",
        record.decision_rows
    );
    assert_eq!(
        panicked.iter().map(|row| row.sim_panics).sum::<usize>(),
        record.sim_panics,
        "the rows' panics sum to the record's"
    );
    for row in panicked {
        assert_eq!(row.seat, HUMAN, "p2's searches try the Coin");
        assert!(row.at < record.log.len(), "{row:?}");
        assert!(row.stats.is_some_and(|stats| stats.nodes > 0), "{row:?}");
        assert_eq!(
            row.action.as_ref(),
            Some(&record.log[row.at].body),
            "the row's action is the one logged at its number"
        );
    }
    assert_eq!(record.decision_rows_cut, 0);
}

#[test]
fn r7672000_a_panicking_one_ply_probe_is_skipped_scored_as_standing_and_counted_on_the_callers_counter() {
    let state = coin_in_hand("sim-panics-one-ply");
    let coin = coin_play(&state);
    let calm: Vec<ActionBody> = legal_actions(&state, AI)
        .into_iter()
        .filter(|action| *action != coin && !matches!(action, ActionBody::EndTurn))
        .collect();
    assert!(!calm.is_empty(), "Tempo Timmy's play is a calm candidate");
    let mut candidates = vec![ActionBody::EndTurn, coin];
    candidates.extend(calm.iter().cloned());

    let root = create_node_counter(AI_BUDGET.nodes, None);
    let tally = create_sub_counter(&root, 0);
    let counted = one_ply_scores_counted(&state, AI, &candidates, &tally);
    assert_eq!(
        counted,
        one_ply_scores(&state, AI, &candidates),
        "the counting changes no score"
    );
    assert_eq!(
        counted[1], counted[0],
        "the panicking Coin scores as standing still"
    );
    assert_eq!(root.sim_panics(), 1);
    assert_eq!(root.sim_errors(), 1);
    assert_eq!(root.first_sim_panic().as_deref(), Some(COIN_PANIC));

    let quiet = create_tally_counter();
    one_ply_scores_counted(&state, AI, &calm, &quiet);
    assert_eq!(quiet.sim_panics(), 0);
    assert_eq!(quiet.sim_errors(), 0);
}

#[test]
fn r7672000_the_greedy_baseline_skips_a_panicking_probe_picks_as_before_and_counts_it() {
    let seed = "sim-panics-greedy";
    let state = coin_in_hand(seed);
    let mut plain = create_rng(seed, 0);
    let mut counted = create_rng(seed, 0);
    let tally = create_tally_counter();
    let answered = greedy_action_counted(&state, AI, &mut counted, &tally);
    assert_eq!(answered, greedy_action(&state, AI, &mut plain));
    assert_ne!(
        answered,
        Some(coin_play(&state)),
        "greedy skips the panicking Coin"
    );
    assert_eq!(counted.cursor(), plain.cursor());
    assert!(tally.sim_panics() >= 1);
    assert!(tally.sim_errors() >= tally.sim_panics());
    assert_eq!(tally.first_sim_panic().as_deref(), Some(COIN_PANIC));
}

/// R7672000: p1 plays at random against p2's `controller`, p2 holding The Coin (R244), whose play panics.
fn panicking_coin_match(seed: &str, controller: SeatController) -> MatchRecord {
    install_panicking_coin();
    play_match(
        &MatchConfig {
            seed: seed.into(),
            decks: random_decks(seed),
            handicaps: None,
            controllers: PerPlayer {
                p1: SeatController::Random,
                p2: controller,
            },
            max_actions: Some(MATCH_ACTIONS),
            setup: MatchSetup::default(),
        },
        &mut MatchHooks::default(),
    )
}

/// R7672000: the record counts p2's probe panics, names p2 with the Coin's message, and keeps a row for each
/// panicking step: p2's, no reason or stats, its action the one logged at its number when one was.
fn assert_probe_panics_reach_the_record(record: &MatchRecord) {
    assert!(
        record.sim_panics >= 1,
        "no probe panic in {:?}",
        record.decision_rows
    );
    assert_eq!(
        record.first_sim_panic,
        Some(SimPanic {
            seat: HUMAN,
            message: COIN_PANIC.to_string(),
        })
    );
    assert_eq!(record.decisions, 0);
    assert_eq!(record.nodes, 0);
    let panicked: Vec<&MatchDecisionRow> = record
        .decision_rows
        .iter()
        .filter(|row| row.sim_panics > 0)
        .collect();
    assert_eq!(
        panicked.iter().map(|row| row.sim_panics).sum::<usize>(),
        record.sim_panics,
        "the rows' panics sum to the record's"
    );
    for row in panicked {
        assert_eq!(row.seat, HUMAN, "{row:?}");
        assert_eq!(row.reason, None, "{row:?}");
        assert_eq!(row.stats, None, "{row:?}");
        if let Some(logged) = record.log.get(row.at) {
            assert_eq!(row.action.as_ref(), Some(&logged.body), "{row:?}");
        }
    }
    assert_eq!(record.decision_rows_cut, 0);
}

#[test]
fn r7672000_a_greedy_seats_probe_panics_reach_the_match_record_and_a_row_naming_the_seat() {
    // Greedy skips the Coin only where its probe panics: in a world where it guesses that p1's hidden Trap
    // counters the Coin, the script never runs, so it may still play the Coin and the real reducer then throws.
    // The search finds a match where it never does.
    let play = |seed: &str| panicking_coin_match(seed, SeatController::Greedy);
    let seed = seed_where("sim-panics-greedy-match", |seed| play(seed).thrown.is_empty());
    let record = play(&seed);
    assert!(record.thrown.is_empty(), "{:?}", record.thrown);
    assert_probe_panics_reach_the_record(&record);
}

#[test]
fn r7672000_a_skill_miss_seats_probe_panics_reach_the_match_record() {
    // The miss scores the panicking Coin as standing still (R2214000), so its softmax may still play it and
    // the real reducer then throws: no assertion on `thrown`.
    let record = panicking_coin_match(
        "sim-panics-miss-match",
        SeatController::Ai {
            budget: Some(MATCH_BUDGET),
            skill: Some(AI_SKILL_MIN),
        },
    );
    assert_probe_panics_reach_the_record(&record);
}

/// R7672000: a strength of Jlore Jlards that plays the miss at every decision.
fn always_misses() -> JlardsTier {
    JlardsTier {
        skill: AI_SKILL_MIN,
        ..JLARDS_QUICK
    }
}

#[test]
fn r7672000_a_jlards_skill_miss_carries_its_probe_panics_in_its_decision() {
    let seed = "sim-panics-jlards-miss";
    jackioh_cards::register_all();
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": TURN,
        "p1": { "hand": [COIN_DEF_ID, "core-011"], "mana": 1, "library": LIBRARY },
        "p2": { "library": LIBRARY },
    }));
    s.jlards();
    install_panicking_coin();
    let state = s.state();

    let mut options = AiOptions::new(create_rng(seed, 0));
    let decision = decide_jlards_at(state, AI, &mut options, &always_misses()).expect("the AI acts");
    assert!(decision.stats.sim_panics >= 1, "{:?}", decision.stats);
    assert_eq!(decision.stats.sim_errors, decision.stats.sim_panics);
    assert_eq!(decision.first_sim_panic.as_deref(), Some(COIN_PANIC));
    assert_eq!(
        (decision.reason, decision.stats.nodes),
        (DecisionReason::Search, 0)
    );

    let mut plain = create_rng(seed, 0);
    assert_eq!(Some(decision.action), skill_miss_action(state, AI, &mut plain));
    assert_eq!(options.rng.cursor(), plain.cursor());
}

#[test]
fn r7672000_probe_panics_of_a_jlards_skill_miss_reach_its_row_and_fault_the_game() {
    let seed = "sim-panics-jlards-game";
    // The miss may play the Coin for real, and the runner does not catch the reducer's panics: the script
    // panics in the AI's worlds alone, whose seeds are their own.
    install_with(
        COIN_DEF_ID,
        Script {
            cry: Some(hook(move |ctx| -> Vec<Effect> {
                assert!(ctx.sink.state.seed == seed, "{COIN_PANIC}");
                Vec::new()
            })),
            ..Script::default()
        },
    );
    // Player 2 is dealt The Coin (§19.1).
    let record = play_jlards(
        seed,
        &PerPlayer::new(JlardsPolicy::Random, JlardsPolicy::Ai(always_misses())),
    );
    let panicked: Vec<&JlardsDecisionRow> = record
        .decision_rows
        .iter()
        .filter(|row| row.sim_panics > 0)
        .collect();
    assert!(!panicked.is_empty(), "no probe panic reached a row");
    for row in &panicked {
        assert_eq!(row.seat, PlayerId::P2, "{row:?}");
        assert_eq!(
            (row.reason, row.nodes),
            (Some(DecisionReason::Search), 0),
            "{row:?}"
        );
    }
    let faults: Vec<String> = panicked
        .iter()
        .map(|row| {
            format!(
                "{} panic(s) caught in a search on turn {}",
                row.sim_panics, row.turn
            )
        })
        .collect();
    assert_eq!(record.faults, faults, "each panicking decision faults the game");
}

/// R7672000: the actions of each calm match whose states the counted siblings are held to: its opening
/// turns, p2 still holding The Coin, each state asked four times, twice.
const NO_PICK_ACTIONS: usize = 20;

/// R7672000: the states a calm seeded match passes through, p2 holding The Coin (R244).
fn calm_states(seed: &str, controller: SeatController) -> Vec<GameState> {
    clear_overrides();
    jackioh_cards::register_all();
    let mut states = Vec::new();
    play_match(
        &MatchConfig {
            seed: seed.into(),
            decks: random_decks(seed),
            handicaps: None,
            controllers: PerPlayer {
                p1: controller,
                p2: controller,
            },
            max_actions: Some(NO_PICK_ACTIONS),
            setup: MatchSetup::default(),
        },
        &mut MatchHooks {
            after_action: Some(Box::new(|before, _after, _seat, _action| {
                states.push(before.clone());
            })),
            ..MatchHooks::default()
        },
    );
    states
}

/// R7672000: at each state, each counted sibling answers what its wrapper answers on the same stream;
/// returns the panics their tallies counted.
fn assert_counting_changes_no_pick(seed: &str, states: &[GameState]) -> usize {
    let tally = create_tally_counter();
    for (at, state) in states.iter().enumerate() {
        let seat = seat_to_act(state).unwrap_or(state.active);
        let stream = format!("{seed}:{at}");
        let mut plain = create_rng(&stream, 0);
        let mut counted = create_rng(&stream, 0);
        assert_eq!(
            greedy_action_counted(state, seat, &mut counted, &tally),
            greedy_action(state, seat, &mut plain),
            "greedy at {at}"
        );
        assert_eq!(counted.cursor(), plain.cursor(), "greedy's stream at {at}");
        let mut plain = create_rng(&stream, 0);
        let mut counted = create_rng(&stream, 0);
        assert_eq!(
            skill_miss_action_counted(state, seat, &mut counted, &tally),
            skill_miss_action(state, seat, &mut plain),
            "the miss at {at}"
        );
        assert_eq!(counted.cursor(), plain.cursor(), "the miss's stream at {at}");
    }
    tally.sim_panics()
}

#[test]
fn r7672000_counting_changes_no_pick() {
    let greedy_seed = "sim-panics-no-pick-greedy";
    let miss_seed = "sim-panics-no-pick-miss";
    let greedy = calm_states(greedy_seed, SeatController::Greedy);
    let miss = calm_states(
        miss_seed,
        SeatController::Ai {
            budget: Some(MATCH_BUDGET),
            skill: Some(AI_SKILL_MIN),
        },
    );
    assert!(greedy.len() > 1 && miss.len() > 1);
    assert_eq!(assert_counting_changes_no_pick(greedy_seed, &greedy), 0);
    assert_eq!(assert_counting_changes_no_pick(miss_seed, &miss), 0);

    install_panicking_coin();
    assert!(assert_counting_changes_no_pick(greedy_seed, &greedy) > 0);
    assert!(assert_counting_changes_no_pick(miss_seed, &miss) > 0);
}
