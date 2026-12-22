//! decide's short-circuits: forced moves, not its turn, the mulligan and draw offers
//! (SPEC §9.9, R188; https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B16, B20, B21).
//!
//! B16: one candidate is played without searching (no node, no draw from the AI's rng), and a seat that
//! owes nothing gets null. B20: the mulligan returns the cards costing more than AI_MULLIGAN.keepMaxCost
//! plus the seat's mana bonus within its cap (R2977000) and keeps the cheap ones to AI_MULLIGAN_CURVE
//! (#993), ranked by the evaluation's price of a card in hand (R4110000), a Tribute card priced by its
//! units too (R3936000), less the held cards (R8583000). B21, R188: the AI declines an unanswered draw offer
//! at once, and never concedes, offers a draw or accepts one.

use jackioh_ai::{
    AI_GATE, AI_GATE_BUDGET, AI_HELD_UNSUPPORTED, AI_HELD_WHILE_DOOMED, AI_LAST_RESORT, AI_MULLIGAN,
    AI_MULLIGAN_CURVE, AiMulliganCurve, AiOptions, Decision, DecisionReason, GREEDY_MULLIGAN, MatchHooks,
    Matchup, SeatController, ai_to_act, decide, game_config, mulligan_cost, mulligan_keep,
    mulligan_keep_bound, mulligan_keep_curved, mulligan_keep_plain, play_match, unanswered_draw_offer,
};
use jackioh_engine::float::TRIBUTE_LOWERED_KEY;
use jackioh_engine::testkit::{
    AI_DIFFICULTY, AI_TUTORIAL, Action, ActionBody, ActionType, CreateGameOptions, DECK_SIZE, GameEvent,
    GameState, HUMAN_HANDICAP, Handicap, IndexMap, MAX_MANA, NumberedKey, PerPlayer, PerPlayerOpt, PlayerId,
    PromptKind, Tuning, begin_game, create_game, create_rng, def_of, json, legal_actions,
    mulligan_prompt_for, query_cost, reduce, seat_to_act, subsystems, tribute_cost_of,
};

use super::support::{
    AI, HUMAN, act, act_with_nonce, clone, dealt_game, is_legal, random_decks_sized, register_cards, scenario,
};

fn must_decide(state: &GameState, seat: PlayerId, seed: &str) -> Decision {
    decide(state, seat, &mut AiOptions::new(create_rng(seed, 0)))
        .unwrap_or_else(|| panic!("decide returned null for {seat}"))
}

fn humans_turn(seed: &str) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "active": HUMAN,
        "turn": 10,
        "p1": { "hand": ["core-008"], "field": ["core-011"] },
        "p2": { "hand": ["core-011"], "field": ["core-008"] },
    }))
    .state()
    .clone()
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

fn hand_ids(state: &GameState, seat: PlayerId) -> Vec<String> {
    state.players[seat]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect()
}

fn ids_where(events: &[GameEvent], player: PlayerId, shuffled: bool) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::Drawn {
                player: who,
                instance_id,
                ..
            } if !shuffled && *who == player => Some(instance_id.clone()),
            GameEvent::ShuffledIn {
                player: who,
                instance_id,
                ..
            } if shuffled && *who == player => Some(instance_id.clone()),
            _ => None,
        })
        .collect()
}

// B16

mod forced_moves_and_nothing_to_do_b16 {
    use super::*;

    #[test]
    fn b16_a_prompt_with_one_option_is_answered_with_reason_forced_no_node_spent_and_the_rng_untouched() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "decide-forced-prompt",
            "p1": { "hand": ["core-072"], "graveyard": ["core-008"], "library": ["core-011"] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play("core-072", json!({}));
        let state = s.state().clone();
        assert_eq!(state.pending.as_ref().map(|pending| pending.player_id), Some(AI));
        // R211 offers concede beside the prompt's answers; the AI skips it (R84, R188).
        let legal: Vec<ActionBody> = legal_actions(&state, AI)
            .into_iter()
            .filter(|action| action.action_type() != ActionType::Concede)
            .collect();
        assert_eq!(legal.len(), 1);

        let mut options = AiOptions::new(create_rng("decide-forced-prompt", 0));
        let decision = decide(&state, AI, &mut options);
        assert_eq!(decision.as_ref().map(|d| d.reason), Some(DecisionReason::Forced));
        assert_eq!(
            decision.as_ref().map(|d| d.action.clone()),
            legal.first().cloned()
        );
        assert_eq!(decision.as_ref().map(|d| d.stats.nodes), Some(0));
        assert_eq!(options.rng.cursor(), 0);
        act(&state, AI, &decision.expect("a decision").action);
    }

    #[test]
    fn b16_a_main_phase_whose_only_candidate_is_end_turn_is_forced_with_no_node_and_the_rng_untouched() {
        register_cards();
        let s = scenario(json!({
            "seed": "decide-forced-end",
            "p1": {},
            "p2": { "field": ["core-008"], "hand": ["core-005"] },
        }));
        let mut options = AiOptions::new(create_rng("decide-forced-end", 0));
        let decision = decide(s.state(), AI, &mut options);
        assert_eq!(decision.as_ref().map(|d| d.reason), Some(DecisionReason::Forced));
        assert_eq!(
            decision.as_ref().map(|d| d.action.clone()),
            Some(ActionBody::EndTurn)
        );
        assert_eq!(decision.as_ref().map(|d| d.stats.nodes), Some(0));
        assert_eq!(options.rng.cursor(), 0);
    }

    #[test]
    fn b16_the_seats_own_prompt_with_several_options_is_not_forced_it_is_searched_and_answered_legally() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "decide-not-forced",
            "p1": { "hand": ["core-072"], "graveyard": ["core-008", "core-044", "core-005"], "library": ["core-011"] },
            "p2": { "hand": ["core-005"], "field": ["core-008"] },
        }));
        s.play("core-072", json!({}));
        let state = s.state().clone();
        assert!(legal_actions(&state, AI).len() > 1);

        let decision = decide(
            &state,
            AI,
            &mut AiOptions::with_budget(create_rng("decide-not-forced", 0), AI_GATE_BUDGET),
        );
        assert_ne!(decision.as_ref().map(|d| d.reason), Some(DecisionReason::Forced));
        assert_eq!(
            decision.as_ref().map(|d| d.action.action_type()),
            Some(ActionType::Answer)
        );
        assert!(decision.as_ref().is_some_and(|d| d.stats.nodes > 0));
        assert!(is_legal(&state, AI, &decision.expect("a decision").action));
    }

    #[test]
    fn b16_ai_to_act_is_true_in_the_seats_main_phase_and_at_its_own_prompt() {
        register_cards();
        let main = scenario(json!({
            "seed": "decide-owes",
            "p1": { "hand": ["core-008"] },
            "p2": { "hand": ["core-005"] },
        }));
        assert!(ai_to_act(main.state(), AI));
        assert!(!ai_to_act(main.state(), HUMAN));

        let mut s = scenario(json!({
            "seed": "decide-owes-prompt",
            "p1": { "hand": ["core-072"], "graveyard": ["core-008", "core-044"], "library": ["core-011"] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play("core-072", json!({}));
        assert!(ai_to_act(s.state(), AI));
    }

    #[test]
    fn b16_on_the_opponents_turn_with_nothing_to_answer_decide_returns_null() {
        let state = humans_turn("decide-null-turn");
        assert!(!ai_to_act(&state, AI));
        assert!(decide(&state, AI, &mut AiOptions::new(create_rng("decide-null-turn", 0))).is_none());
    }

    #[test]
    fn b16_while_the_opponents_prompt_is_open_decide_returns_null_for_the_seat_that_does_not_hold_it() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "decide-null-prompt",
            "active": HUMAN,
            "turn": 10,
            "p1": { "hand": ["core-008"] },
            "p2": { "hand": ["core-072"], "graveyard": ["core-008", "core-044"], "library": ["core-011"] },
        }));
        s.play("core-072", json!({}));
        assert_eq!(
            s.state().pending.as_ref().map(|pending| pending.player_id),
            Some(HUMAN)
        );
        assert!(!ai_to_act(s.state(), AI));
        assert!(ai_to_act(s.state(), HUMAN));
        assert!(
            decide(
                s.state(),
                AI,
                &mut AiOptions::new(create_rng("decide-null-prompt", 0))
            )
            .is_none()
        );
    }

    #[test]
    fn r265_b16_both_seats_owe_their_mulligan_at_once_and_a_seat_that_has_answered_owes_nothing_while_the_others_is_open()
     {
        let dealt = dealt_game("decide-null-mulligan");
        assert!(dealt.pending.is_none());
        for seat in [PlayerId::P1, PlayerId::P2] {
            assert!(ai_to_act(&dealt, seat), "{seat}");
            let decision = decide(
                &dealt,
                seat,
                &mut AiOptions::new(create_rng(&format!("decide-null-mulligan:{seat}"), 0)),
            );
            assert_eq!(decision.map(|d| d.reason), Some(DecisionReason::Mulligan));
        }
        // p2 answers first; its answer is sealed and p1's mulligan is still open (R266).
        let state = act(&dealt, PlayerId::P2, ActionBody::Mulligan { keep: vec![] });
        assert!(!ai_to_act(&state, PlayerId::P2));
        assert!(
            decide(
                &state,
                PlayerId::P2,
                &mut AiOptions::new(create_rng("decide-null-mulligan", 0))
            )
            .is_none()
        );
        assert!(ai_to_act(&state, PlayerId::P1));
    }

    #[test]
    fn b16_once_the_game_is_over_decide_returns_null_for_both_seats() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "decide-null-over",
            "p1": { "field": ["core-011"], "hand": ["core-008"] },
            "p2": { "health": 3, "hand": ["core-005"] },
        }));
        s.attack("core-011", "hero");
        assert_eq!(
            s.state().result.and_then(|result| result.winner.player()),
            Some(AI)
        );
        for seat in [AI, HUMAN] {
            assert!(!ai_to_act(s.state(), seat));
            assert!(
                decide(
                    s.state(),
                    seat,
                    &mut AiOptions::new(create_rng("decide-null-over", 0))
                )
                .is_none()
            );
        }
    }
}

// B20

mod the_mulligan_b20 {
    use super::*;

    #[test]
    fn b20_the_ai_returns_the_cards_its_curved_keep_leaves_with_reason_mulligan_and_reduce_takes_it() {
        let mut returned_total = 0;
        let mut kept_total = 0;
        for n in 1..=8 {
            let seed = format!("decide-mulligan-{n}");
            let mut state = dealt_game(&seed);
            let mut returned_by: PerPlayer<Vec<String>> = PerPlayer::new(vec![], vec![]);
            let mut events: Vec<GameEvent> = Vec::new();
            for seat in [PlayerId::P1, PlayerId::P2] {
                let prompt = mulligan_prompt_for(&state, seat).cloned();
                assert_eq!(
                    prompt.as_ref().map(|p| p.kind),
                    Some(PromptKind::Mulligan),
                    "{seed} {seat}"
                );
                assert_eq!(prompt.as_ref().map(|p| p.player_id), Some(seat), "{seed} {seat}");

                let hand = state.players[seat].hand.clone();
                let plain: Vec<String> = hand
                    .iter()
                    .filter(|card| {
                        mulligan_cost(&state, card, def_of(Some(&state), &card.def_id))
                            <= AI_MULLIGAN.keep_max_cost
                    })
                    .map(|card| card.id.clone())
                    .collect();
                let plain_keep = sorted(mulligan_keep_plain(&state, seat, AI_MULLIGAN.keep_max_cost));
                assert_eq!(plain_keep, sorted(plain.clone()), "{seed} {seat}");
                let keep = sorted(mulligan_keep_curved(
                    &state,
                    seat,
                    AI_MULLIGAN.keep_max_cost,
                    &AI_MULLIGAN_CURVE,
                ));
                for id in &keep {
                    assert!(plain_keep.contains(id), "{seed} {seat} {id}");
                }
                let returned: Vec<String> = hand
                    .iter()
                    .map(|card| card.id.clone())
                    .filter(|id| !keep.contains(id))
                    .collect();

                let mut options = AiOptions::new(create_rng(&format!("{seed}:{seat}"), 0));
                let decision = decide(&state, seat, &mut options);
                assert_eq!(
                    decision.as_ref().map(|d| d.reason),
                    Some(DecisionReason::Mulligan),
                    "{seed} {seat}"
                );
                let decision = decision.expect("a decision");
                let action = decision.action.clone();
                assert_eq!(action.action_type(), ActionType::Mulligan);
                let chosen = match &action {
                    ActionBody::Mulligan { keep } => Some(sorted(keep.clone())),
                    _ => None,
                };
                assert_eq!(chosen, Some(keep.clone()), "{seed} {seat}");
                assert_eq!(
                    sorted(mulligan_keep_curved(
                        &state,
                        seat,
                        AI_MULLIGAN.keep_max_cost,
                        &AI_MULLIGAN_CURVE
                    )),
                    keep,
                    "{seed} {seat}"
                );
                assert_eq!(options.rng.cursor(), 0, "{seed} {seat}");
                assert_eq!(decision.stats.score, 0.0);

                let result = reduce(&state, &Action::new(action, seat, format!("{seed}-{seat}")));
                assert_eq!(result.error, None, "{seed} {seat}");
                state = result.state;
                events = result.events;
                returned_total += returned.len();
                kept_total += keep.len();
                returned_by[seat] = returned;
            }
            // Both answers are in, so both resolved in the second one (R265). R9: the replacements were
            // drawn before the returned cards went back.
            let end = events
                .iter()
                .position(|event| matches!(event, GameEvent::TurnStarted { .. }))
                .unwrap_or(events.len().saturating_sub(1));
            let setup_events = &events[..end];
            for seat in [PlayerId::P1, PlayerId::P2] {
                let drawn = ids_where(setup_events, seat, false);
                let shuffled = ids_where(setup_events, seat, true);
                assert_eq!(drawn.len(), returned_by[seat].len(), "{seed} {seat}");
                assert_eq!(
                    sorted(shuffled),
                    sorted(returned_by[seat].clone()),
                    "{seed} {seat}"
                );
                for id in &returned_by[seat] {
                    assert!(!drawn.contains(id), "{seed} {seat} {id}");
                }
            }
        }
        assert!(returned_total > 0);
        assert!(kept_total > 0);
    }
}

fn mulligan_with(seed: &str, def_ids: &[&str]) -> GameState {
    seat_mulligan_with(seed, PlayerId::P1, def_ids)
}

fn seat_mulligan_with(seed: &str, seat: PlayerId, def_ids: &[&str]) -> GameState {
    let mut state = clone(&dealt_game(seed));
    for (at, card) in state.players[seat].hand.iter_mut().enumerate() {
        card.def_id = def_ids[at % def_ids.len()].to_string();
    }
    state
}

mod the_mulligan_at_its_bounds_b20 {
    use super::*;

    #[test]
    /// A curve, so #993's caps send none of it back.
    fn b20_a_curve_topped_by_a_card_costing_exactly_keep_max_cost_is_kept_whole() {
        register_cards();
        let three = "core-019";
        let one = "core-008";
        let two = "core-020";
        assert_eq!(query_cost(def_of(None, three)), AI_MULLIGAN.keep_max_cost);
        assert!(query_cost(def_of(None, one)) <= AI_MULLIGAN_CURVE.first_turn_max_cost);
        assert!(query_cost(def_of(None, two)) <= AI_MULLIGAN_CURVE.early_turn);
        let state = mulligan_with("decide-mulligan-keep-all", &[three, one, two]);
        let decision = must_decide(&state, PlayerId::P1, "decide-mulligan-keep-all");
        let kept = match &decision.action {
            ActionBody::Mulligan { keep } => Some(sorted(keep.clone())),
            _ => None,
        };
        assert_eq!(kept, Some(sorted(hand_ids(&state, PlayerId::P1))));
        act(&state, PlayerId::P1, &decision.action);
    }

    #[test]
    fn b20_a_hand_of_cards_costing_more_than_keep_max_cost_is_returned_whole() {
        register_cards();
        let six = "core-029";
        assert!(query_cost(def_of(None, six)) > AI_MULLIGAN.keep_max_cost + 1);
        let state = mulligan_with("decide-mulligan-return-all", &[six]);
        let decision = must_decide(&state, PlayerId::P1, "decide-mulligan-return-all");
        assert_eq!(decision.reason, DecisionReason::Mulligan);
        assert_eq!(decision.action, ActionBody::Mulligan { keep: vec![] });
        // Sealed until p2 answers (R265); then every card p1 held goes back.
        let sealed = act(&state, PlayerId::P1, &decision.action);
        let resolved = reduce(
            &sealed,
            &Action::new(
                ActionBody::Mulligan {
                    keep: hand_ids(&sealed, PlayerId::P2),
                },
                PlayerId::P2,
                "decide-mulligan-return-all-p2",
            ),
        );
        assert_eq!(resolved.error, None);
        let shuffled = ids_where(&resolved.events, PlayerId::P1, true);
        assert_eq!(sorted(shuffled), sorted(hand_ids(&state, PlayerId::P1)));
    }

    /// No card dearer than the bound is kept, proven or not.
    #[test]
    fn b20_r4110000_a_hand_of_four_drops_goes_back_whole_however_the_old_table_rated_them() {
        register_cards();
        let proven = "core-054";
        let unproven = "core-034";
        assert_eq!(query_cost(def_of(None, proven)), AI_MULLIGAN.keep_max_cost + 1);
        assert_eq!(query_cost(def_of(None, unproven)), AI_MULLIGAN.keep_max_cost + 1);
        let state = mulligan_with("decide-mulligan-shaped", &[unproven, proven, unproven]);
        let decision = must_decide(&state, PlayerId::P1, "decide-mulligan-shaped");
        assert_eq!(decision.reason, DecisionReason::Mulligan);
        assert_eq!(decision.action, ActionBody::Mulligan { keep: vec![] });
        act(&state, PlayerId::P1, &decision.action);
    }
}

/// p2's mulligan on Hard's handicap (five cards with its extra opening card, R182), its hand's defs replaced.
fn hard_p2_mulligan_with(seed: &str, def_ids: &[&str]) -> GameState {
    register_cards();
    let mut state = begin_game(&create_game(&CreateGameOptions {
        seed: seed.to_string(),
        decks: random_decks_sized(seed, (DECK_SIZE, AI_DIFFICULTY.hard.deck_size)),
        handicaps: Some(PerPlayerOpt {
            p1: None,
            p2: Some(AI_DIFFICULTY.hard),
        }),
        ..CreateGameOptions::default()
    }))
    .state;
    assert_eq!(state.players.p2.hand.len(), 5, "{seed}");
    for (at, card) in state.players.p2.hand.iter_mut().enumerate() {
        card.def_id = def_ids[at % def_ids.len()].to_string();
    }
    state
}

mod the_mulligans_curve {
    use super::*;

    const ONE: &str = "core-008"; // Mr. Vanilla, 1
    const TWO: &str = "core-020"; // Pointmaster, 2
    const THREE: &str = "core-019"; // Midrange Menace, 3
    const PROVEN_FOUR: &str = "core-054"; // Straaza, 4

    const OFF: AiMulliganCurve = AiMulliganCurve {
        on: false,
        ..AI_MULLIGAN_CURVE
    };

    fn kept(decision: &Decision) -> Vec<String> {
        match &decision.action {
            ActionBody::Mulligan { keep } => sorted(keep.clone()),
            _ => panic!("not a mulligan"),
        }
    }

    fn hand_at(state: &GameState, seat: PlayerId, at: impl IntoIterator<Item = usize>) -> Vec<String> {
        let mut ids: Vec<String> = at
            .into_iter()
            .map(|index| state.players[seat].hand[index].id.clone())
            .collect();
        ids.sort();
        ids
    }

    fn costs_hold() {
        register_cards();
        assert!(query_cost(def_of(None, ONE)) <= AI_MULLIGAN_CURVE.first_turn_max_cost);
        assert!(AI_MULLIGAN_CURVE.first_turn_max_cost < query_cost(def_of(None, TWO)));
        assert!(query_cost(def_of(None, TWO)) <= AI_MULLIGAN_CURVE.early_turn);
        assert!(AI_MULLIGAN_CURVE.early_turn < query_cost(def_of(None, THREE)));
        assert_eq!(query_cost(def_of(None, THREE)), AI_MULLIGAN.keep_max_cost);
        assert_eq!(
            query_cost(def_of(None, PROVEN_FOUR)),
            AI_MULLIGAN.keep_max_cost + 1
        );
    }

    #[test]
    fn curve_five_one_drops_keep_max_first_turn_of_them_and_the_rng_is_never_read() {
        costs_hold();
        let state = hard_p2_mulligan_with("decide-curve-ones", &[ONE]);
        let decision = must_decide(&state, PlayerId::P2, "decide-curve-ones");
        assert_eq!(decision.reason, DecisionReason::Mulligan);
        assert_eq!(
            kept(&decision),
            hand_at(&state, PlayerId::P2, 0..AI_MULLIGAN_CURVE.max_first_turn)
        );
        let mut options = AiOptions::new(create_rng("decide-curve-ones-other", 0));
        let again = decide(&state, PlayerId::P2, &mut options).expect("a decision");
        assert_eq!(again.action, decision.action);
        assert_eq!(options.rng.cursor(), 0);
        assert_eq!(
            sorted(mulligan_keep_curved(
                &state,
                PlayerId::P2,
                AI_MULLIGAN.keep_max_cost,
                &OFF
            )),
            sorted(mulligan_keep_plain(
                &state,
                PlayerId::P2,
                AI_MULLIGAN.keep_max_cost
            ))
        );
        assert_eq!(
            sorted(mulligan_keep_plain(
                &state,
                PlayerId::P2,
                AI_MULLIGAN.keep_max_cost
            )),
            sorted(hand_ids(&state, PlayerId::P2))
        );
        act(&state, PlayerId::P2, &decision.action);
    }

    #[test]
    fn curve_a_five_card_curve_keeps_all_but_the_one_drops_past_max_first_turn() {
        costs_hold();
        let state = hard_p2_mulligan_with("decide-curve-mixed", &[ONE, ONE, ONE, TWO, THREE]);
        let decision = must_decide(&state, PlayerId::P2, "decide-curve-mixed");
        let keep = kept(&decision);
        assert!(keep.len() < 5);
        let mut expected: Vec<usize> = (0..AI_MULLIGAN_CURVE.max_first_turn).collect();
        expected.extend([3, 4]);
        assert_eq!(keep, hand_at(&state, PlayerId::P2, expected));
        assert_eq!(
            sorted(mulligan_keep_curved(
                &state,
                PlayerId::P2,
                AI_MULLIGAN.keep_max_cost,
                &OFF
            ))
            .len(),
            5
        );
        act(&state, PlayerId::P2, &decision.action);
    }

    #[test]
    fn curve_a_hand_with_no_early_play_keeps_its_cheapest_to_dig_for_one() {
        costs_hold();
        let state = seat_mulligan_with("decide-curve-dig", PlayerId::P1, &[THREE]);
        let decision = must_decide(&state, PlayerId::P1, "decide-curve-dig");
        assert_eq!(
            kept(&decision),
            hand_at(&state, PlayerId::P1, 0..AI_MULLIGAN_CURVE.keep_without_early)
        );
        assert_eq!(
            sorted(mulligan_keep_curved(
                &state,
                PlayerId::P1,
                AI_MULLIGAN.keep_max_cost,
                &OFF
            )),
            sorted(hand_ids(&state, PlayerId::P1))
        );
        act(&state, PlayerId::P1, &decision.action);
        let open = seat_mulligan_with("decide-curve-open", PlayerId::P1, &[THREE, THREE, ONE]);
        let found = must_decide(&open, PlayerId::P1, "decide-curve-open");
        assert_eq!(kept(&found), sorted(hand_ids(&open, PlayerId::P1)));
    }

    #[test]
    fn curve_the_coin_makes_a_three_drop_an_early_play_for_the_seat_going_second() {
        costs_hold();
        let first = seat_mulligan_with("decide-curve-seats", PlayerId::P1, &[THREE]);
        let second = seat_mulligan_with("decide-curve-seats", PlayerId::P2, &[THREE]);
        let p1 = must_decide(&first, PlayerId::P1, "decide-curve-seats-p1");
        let p2 = must_decide(&second, PlayerId::P2, "decide-curve-seats-p2");
        assert_eq!(
            kept(&p1).len(),
            AI_MULLIGAN_CURVE
                .keep_without_early
                .min(hand_ids(&first, PlayerId::P1).len())
        );
        assert_eq!(kept(&p2), sorted(hand_ids(&second, PlayerId::P2)));
        assert!(kept(&p2).len() > kept(&p1).len());
    }

    #[test]
    fn curve_a_four_drop_goes_back_and_a_hand_with_no_early_play_keeps_its_first_three() {
        costs_hold();
        let state = seat_mulligan_with("decide-curve-four", PlayerId::P1, &[PROVEN_FOUR, THREE, THREE]);
        let decision = must_decide(&state, PlayerId::P1, "decide-curve-four");
        // The four goes back (R4110000).
        assert_eq!(AI_MULLIGAN_CURVE.keep_without_early, 1);
        assert_eq!(kept(&decision), hand_at(&state, PlayerId::P1, [1]));
        act(&state, PlayerId::P1, &decision.action);
    }

    const PROVEN_THREE: &str = "core-013"; // Jlockeed Shredder-10, 3
    const FOUR: &str = "core-034"; // Collateral Damage, 4
    const FIVE: &str = "classicplus-064"; // Mulch Muncher, 5
    const SIX: &str = "core-029"; // GIGA Glowy Jelly Bean, 6

    /// `costs_hold`, and the dearer costs the R2977000 tests assume.
    fn dearer_costs_hold() {
        costs_hold();
        assert_eq!(query_cost(def_of(None, PROVEN_THREE)), AI_MULLIGAN.keep_max_cost);
        for (id, cost) in [(FOUR, 4), (FIVE, 5), (SIX, 6)] {
            assert_eq!(query_cost(def_of(None, id)), cost, "{id}");
        }
    }

    fn mana(mana_bonus: i32, mana_cap: i32) -> Handicap {
        Handicap {
            mana_bonus,
            mana_cap,
            ..HUMAN_HANDICAP
        }
    }

    /// A dungeon run's enemy with `bonus` extra crystals: bonus and cap rise together (R2922001).
    fn run_enemy(bonus: i32) -> Handicap {
        mana(bonus, MAX_MANA + bonus)
    }

    fn on(state: &GameState, handicap: Option<Handicap>) -> GameState {
        let mut state = state.clone();
        state.players[PlayerId::P2].handicap = handicap;
        state
    }

    fn curved(state: &GameState) -> Vec<String> {
        sorted(mulligan_keep_curved(
            state,
            PlayerId::P2,
            AI_MULLIGAN.keep_max_cost,
            &AI_MULLIGAN_CURVE,
        ))
    }

    #[test]
    fn r2977000_a_hard_seat_keeps_a_four_cost_card_from_an_opening_where_an_easy_seat_sends_it_back() {
        dearer_costs_hold();
        let seed = "decide-r2977000-hard";
        let hard = hard_p2_mulligan_with(seed, &[FOUR, FOUR, TWO, ONE, SIX]);
        // Hard's crystals are a turn ahead (R181), so its fours are its turn-3 play; the six goes back.
        let decision = must_decide(&hard, PlayerId::P2, seed);
        assert_eq!(decision.reason, DecisionReason::Mulligan);
        assert_eq!(kept(&decision), hand_at(&hard, PlayerId::P2, 0..4));
        act(&hard, PlayerId::P2, &decision.action);
        let easy = on(&hard, None);
        let decision = must_decide(&easy, PlayerId::P2, seed);
        assert_eq!(kept(&decision), hand_at(&easy, PlayerId::P2, 2..4));
        assert_eq!(
            sorted(mulligan_keep(&hard, PlayerId::P2, GREEDY_MULLIGAN.keep_max_cost)),
            hand_at(&hard, PlayerId::P2, 2..4)
        );
    }

    #[test]
    fn r2977000_the_bound_is_keep_max_cost_plus_the_mana_bonus_within_the_cap_and_never_below_zero() {
        costs_hold();
        let state = dealt_game("decide-r2977000-bound");
        let rows: [(Option<Handicap>, i32); 11] = [
            (None, 3),
            (Some(AI_DIFFICULTY.easy), 3),
            (Some(AI_DIFFICULTY.medium), 4),
            (Some(AI_DIFFICULTY.hard), 4),
            (Some(AI_TUTORIAL), 3),
            (Some(run_enemy(2)), 5),
            (Some(run_enemy(3)), 6),
            (Some(mana(3, MAX_MANA)), MAX_MANA),
            (Some(mana(1, 2)), 2),
            // A handicap the engine refuses (R180), built by hand to show the floor.
            (Some(mana(-5, MAX_MANA)), 0),
            (Some(mana(i32::MAX, i32::MAX)), i32::MAX),
        ];
        for (handicap, bound) in rows {
            assert_eq!(
                mulligan_keep_bound(&on(&state, handicap), PlayerId::P2, AI_MULLIGAN.keep_max_cost),
                bound,
                "{handicap:?}"
            );
        }
    }

    /// R5223000: the bound's cap is the engine's `mana_cap_of` (`PlayerState.mana_cap_bonus` included): 3
    /// bonus crystals at `MAX_MANA` open at `keep_max_cost` + 3.
    #[test]
    fn r5223000_the_bound_reads_a_cap_raised_for_the_rest_of_the_game() {
        costs_hold();
        let state = on(&dealt_game("decide-r5223000-raised"), Some(mana(3, MAX_MANA)));
        let open = AI_MULLIGAN.keep_max_cost + 3;
        for raised in [None, Some(1), Some(2), Some(5)] {
            let mut state = state.clone();
            state.players[PlayerId::P2].mana_cap_bonus = raised;
            assert_eq!(
                mulligan_keep_bound(&state, PlayerId::P2, AI_MULLIGAN.keep_max_cost),
                open.min(MAX_MANA + raised.unwrap_or(0)),
                "{raised:?}"
            );
        }
    }

    #[test]
    fn r2977000_a_seat_with_any_bonus_keeps_cards_up_to_three_plus_that_bonus() {
        dearer_costs_hold();
        for (probe, cost) in [(THREE, 3), (FOUR, 4), (FIVE, 5), (SIX, 6)] {
            let dealt = hard_p2_mulligan_with(
                &format!("decide-r2977000-bonus-{cost}"),
                &[ONE, TWO, probe, probe, probe],
            );
            for bonus in 0..=3 {
                let expected = if cost <= AI_MULLIGAN.keep_max_cost + bonus {
                    hand_at(&dealt, PlayerId::P2, 0..5)
                } else {
                    hand_at(&dealt, PlayerId::P2, 0..2)
                };
                assert_eq!(
                    curved(&on(&dealt, Some(run_enemy(bonus)))),
                    expected,
                    "bonus {bonus}, cost {cost}"
                );
            }
        }
    }

    #[test]
    fn r2977000_r4110000_no_card_one_dearer_than_the_bound_stays_at_any_bonus_or_cap() {
        dearer_costs_hold();
        let fours = hard_p2_mulligan_with(
            "decide-r2977000-shaped",
            &[ONE, TWO, PROVEN_FOUR, PROVEN_FOUR, PROVEN_FOUR],
        );
        assert_eq!(curved(&on(&fours, None)), hand_at(&fours, PlayerId::P2, 0..2));
        assert_eq!(
            curved(&on(&fours, Some(run_enemy(1)))),
            hand_at(&fours, PlayerId::P2, 0..5)
        );
        assert_eq!(
            curved(&on(&fours, Some(mana(1, 3)))),
            hand_at(&fours, PlayerId::P2, 0..2)
        );
        // A hand-built bound of 2 (negative bonus, R180): every proven three goes back.
        let threes = hard_p2_mulligan_with(
            "decide-r2977000-shaped-threes",
            &[ONE, TWO, PROVEN_THREE, PROVEN_THREE, PROVEN_THREE],
        );
        assert_eq!(
            curved(&on(&threes, Some(mana(-1, MAX_MANA)))),
            hand_at(&threes, PlayerId::P2, 0..2)
        );
    }

    #[test]
    fn r2977000_the_largest_bonus_and_cap_overflow_nothing() {
        dearer_costs_hold();
        let state = hard_p2_mulligan_with("decide-r2977000-overflow", &[ONE, TWO, SIX, SIX, SIX]);
        assert_eq!(
            curved(&on(&state, Some(mana(i32::MAX, i32::MAX)))),
            hand_at(&state, PlayerId::P2, 0..5)
        );
    }

    const FELINOR: &str = "meditative-025"; // Blue-Eyes White Felinor, 1, Tribute 2
    const LAVA_GOLEM: &str = "core-055"; // Lava Golem, 3, Tribute 3
    const TRIGOR: &str = "traininggrounds-025"; // Trigor, 3, Tribute 3
    const RAVEN: &str = "stinkyscapeplus-159"; // Raven, 0, Tribute 2

    /// `dearer_costs_hold`, and the printed costs the R3936000 tests assume: Felinor is priced by its
    /// printed 1, below a plain three (R4110000).
    fn tribute_costs_hold() {
        dearer_costs_hold();
        assert_eq!(query_cost(def_of(None, FELINOR)), 1);
        assert_eq!(query_cost(def_of(None, LAVA_GOLEM)), AI_MULLIGAN.keep_max_cost);
    }

    fn priced(state: &GameState, seat: PlayerId) -> Vec<(i32, i32, i32)> {
        state.players[seat]
            .hand
            .iter()
            .map(|card| {
                let def = def_of(Some(state), &card.def_id);
                (
                    query_cost(def),
                    tribute_cost_of(state, card),
                    mulligan_cost(state, card, def),
                )
            })
            .collect()
    }

    /// The hand card at `at` as if its owner's Floats had taken `lowered` off its Tribute (R1841003).
    fn floated(state: &mut GameState, seat: PlayerId, at: usize, lowered: i32) {
        state.players[seat].hand[at]
            .memory
            .insert(TRIBUTE_LOWERED_KEY.to_string(), json!(lowered));
    }

    /// The hand card at `at` as if a Nerf took one off its Tribute (R386).
    fn nerfed(state: &mut GameState, seat: PlayerId, at: usize) {
        state.players[seat].hand[at].tuning = Some(Tuning {
            x: Some(IndexMap::from([(NumberedKey::Tribute.as_str().to_string(), -1)])),
            ..Tuning::default()
        });
    }

    /// p1's mulligan, the first seat (no Coin, R244) on a human's crystals with five cards, defs replaced.
    fn wide_p1_mulligan_with(seed: &str, def_ids: &[&str]) -> GameState {
        register_cards();
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: random_decks_sized(seed, (DECK_SIZE, DECK_SIZE)),
            handicaps: Some(PerPlayerOpt {
                p1: Some(Handicap {
                    extra_opening_cards: 2,
                    ..HUMAN_HANDICAP
                }),
                p2: None,
            }),
            ..CreateGameOptions::default()
        }))
        .state;
        assert_eq!(state.players.p1.hand.len(), 5, "{seed}");
        for (at, card) in state.players.p1.hand.iter_mut().enumerate() {
            card.def_id = def_ids[at % def_ids.len()].to_string();
        }
        state
    }

    #[test]
    fn r3936000_the_ai_sends_back_lava_golem_and_trigor_beside_cheap_plain_cards_and_felinor_is_not_its_early_play()
     {
        tribute_costs_hold();
        let seed = "decide-r3936000-golem";
        let state = wide_p1_mulligan_with(seed, &[FELINOR, LAVA_GOLEM, TRIGOR, THREE, THREE]);
        assert_eq!(
            priced(&state, PlayerId::P1),
            [(1, 2, 3), (3, 3, 4), (3, 3, 4), (3, 0, 3), (3, 0, 3)]
        );
        // Lava Golem and Trigor go back; Felinor costs three, so the hand digs, keeping the first plain three
        // (priced above Felinor, R4110000).
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(decision.reason, DecisionReason::Mulligan);
        assert_eq!(AI_MULLIGAN_CURVE.keep_without_early, 1);
        assert_eq!(kept(&decision), hand_at(&state, PlayerId::P1, [3]));
        act(&state, PlayerId::P1, &decision.action);
        assert_eq!(
            sorted(mulligan_keep(&state, PlayerId::P1, GREEDY_MULLIGAN.keep_max_cost)),
            sorted(hand_ids(&state, PlayerId::P1))
        );
        // A real one-drop is the early play: the threes stay, the Tribute threes go back.
        let control = wide_p1_mulligan_with(seed, &[ONE, LAVA_GOLEM, TRIGOR, THREE, THREE]);
        let decision = must_decide(&control, PlayerId::P1, seed);
        assert_eq!(kept(&decision), hand_at(&control, PlayerId::P1, [0, 3, 4]));
        act(&control, PlayerId::P1, &decision.action);
    }

    #[test]
    fn r3936000_a_one_mana_tribute_two_card_is_neither_a_one_drop_nor_an_early_play() {
        tribute_costs_hold();
        // Two one-drops fill the cap; Felinor, at three, stays as a three.
        let seed = "decide-r3936000-ones";
        let ones = seat_mulligan_with(seed, PlayerId::P1, &[ONE, ONE, FELINOR]);
        assert_eq!(priced(&ones, PlayerId::P1)[2], (1, 2, 3));
        let decision = must_decide(&ones, PlayerId::P1, seed);
        assert_eq!(kept(&decision), sorted(hand_ids(&ones, PlayerId::P1)));
        // Beside two threes it is no early play: the hand digs, keeping the first three (R4110000).
        let seed = "decide-r3936000-early";
        let early = seat_mulligan_with(seed, PlayerId::P1, &[FELINOR, THREE, THREE]);
        let decision = must_decide(&early, PlayerId::P1, seed);
        assert_eq!(AI_MULLIGAN_CURVE.keep_without_early, 1);
        assert_eq!(kept(&decision), hand_at(&early, PlayerId::P1, [1]));
    }

    #[test]
    fn r3936000_a_tribute_card_whose_tribute_floats_or_a_nerf_and_floats_brought_to_zero_is_kept_by_its_mana_cost_alone()
     {
        tribute_costs_hold();
        let seed = "decide-r3936000-zero";
        let dealt = seat_mulligan_with(seed, PlayerId::P1, &[FELINOR, LAVA_GOLEM, TRIGOR]);
        let mut state = dealt.clone();
        for (at, lowered) in [(0, 2), (1, 3), (2, 3)] {
            floated(&mut state, PlayerId::P1, at, lowered);
        }
        assert_eq!(priced(&state, PlayerId::P1), [(1, 0, 1), (3, 0, 3), (3, 0, 3)]);
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(kept(&decision), sorted(hand_ids(&state, PlayerId::P1)));
        let mut state = dealt.clone();
        nerfed(&mut state, PlayerId::P1, 0);
        floated(&mut state, PlayerId::P1, 0, 1);
        nerfed(&mut state, PlayerId::P1, 1);
        floated(&mut state, PlayerId::P1, 1, 2);
        floated(&mut state, PlayerId::P1, 2, 3);
        assert_eq!(priced(&state, PlayerId::P1), [(1, 0, 1), (3, 0, 3), (3, 0, 3)]);
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(kept(&decision), sorted(hand_ids(&state, PlayerId::P1)));
        let mut state = dealt.clone();
        floated(&mut state, PlayerId::P1, 0, 1);
        nerfed(&mut state, PlayerId::P1, 1);
        assert_eq!(priced(&state, PlayerId::P1), [(1, 1, 2), (3, 2, 3), (3, 3, 4)]);
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(kept(&decision), hand_at(&state, PlayerId::P1, [0, 1]));
        let mut raven = seat_mulligan_with(seed, PlayerId::P1, &[RAVEN]);
        assert_eq!(priced(&raven, PlayerId::P1)[0], (0, 2, 3));
        floated(&mut raven, PlayerId::P1, 0, 1);
        assert_eq!(priced(&raven, PlayerId::P1)[0], (0, 1, 2));
        floated(&mut raven, PlayerId::P1, 0, 2);
        assert_eq!(priced(&raven, PlayerId::P1)[0], (0, 0, 0));
    }

    #[test]
    fn r3936000_r4110000_nothing_dearer_than_the_bound_stays_whether_its_tribute_or_its_print_made_it_so() {
        tribute_costs_hold();
        let golems = hard_p2_mulligan_with(
            "decide-r3936000-exception",
            &[ONE, TWO, LAVA_GOLEM, LAVA_GOLEM, LAVA_GOLEM],
        );
        assert_eq!(
            curved(&on(&golems, Some(mana(-1, MAX_MANA)))),
            hand_at(&golems, PlayerId::P2, [0, 1])
        );
        let proven = hard_p2_mulligan_with(
            "decide-r3936000-exception",
            &[ONE, TWO, LAVA_GOLEM, LAVA_GOLEM, PROVEN_THREE],
        );
        assert_eq!(
            curved(&on(&proven, Some(mana(-1, MAX_MANA)))),
            hand_at(&proven, PlayerId::P2, [0, 1])
        );
    }

    #[test]
    fn r3936000_the_mana_bonus_still_raises_the_bound_the_mulligan_cost_is_read_against() {
        tribute_costs_hold();
        let seed = "decide-r3936000-hard";
        let hard = hard_p2_mulligan_with(seed, &[LAVA_GOLEM, TRIGOR, TRIGOR, ONE, TWO]);
        let decision = must_decide(&hard, PlayerId::P2, seed);
        assert_eq!(kept(&decision), hand_at(&hard, PlayerId::P2, 0..5));
        act(&hard, PlayerId::P2, &decision.action);
        assert_eq!(curved(&on(&hard, None)), hand_at(&hard, PlayerId::P2, [3, 4]));
    }

    /// The four-drops the old exception kept on Easy, at its bound of 3.
    const EASY_FOURS: [&str; 4] = [
        "core-054",        // Straaza, 4
        "core-094",        // Genn's Greed, 4
        "classic-068",     // Small Card Lobbyist, 4
        "classicplus-019", // League of Losers, 4
    ];
    const SNOM_BUNNY_MIND_CONTROL: &str = "core-049"; // 5 (R7203003): the old exception kept it at a bound of 4
    const LATER: &str = "traininggrounds-001"; // Spikey Steven, 1
    const PROVEN_ONE: &str = "core-015"; // Me and Mr Token, 1

    fn plain_hand(state: &mut GameState, seat: PlayerId) {
        for card in &mut state.players[seat].hand {
            card.radiant = false;
        }
    }

    #[test]
    fn r4110000_easy_sends_back_each_four_drop_the_old_exception_kept() {
        costs_hold();
        for id in EASY_FOURS {
            assert_eq!(query_cost(def_of(None, id)), 4, "{id}");
            let seed = format!("decide-r4110000-easy-{id}");
            let easy = on(
                &hard_p2_mulligan_with(&seed, &[ONE, TWO, id, id, id]),
                Some(AI_DIFFICULTY.easy),
            );
            for card in &easy.players[PlayerId::P2].hand {
                let def = def_of(Some(&easy), &card.def_id);
                assert_eq!(mulligan_cost(&easy, card, def), query_cost(def), "{id}");
            }
            assert_eq!(
                mulligan_keep_bound(&easy, PlayerId::P2, AI_MULLIGAN.keep_max_cost),
                3,
                "{id}"
            );
            let decision = must_decide(&easy, PlayerId::P2, &seed);
            assert_eq!(decision.reason, DecisionReason::Mulligan, "{id}");
            assert_eq!(kept(&decision), hand_at(&easy, PlayerId::P2, 0..2), "{id}");
            act(&easy, PlayerId::P2, &decision.action);
        }
    }

    #[test]
    fn r4110000_r7203003_hard_sends_back_snom_bunny_mind_control() {
        costs_hold();
        assert_eq!(query_cost(def_of(None, SNOM_BUNNY_MIND_CONTROL)), 5);
        let seed = "decide-r4110000-hard";
        let dealt = hard_p2_mulligan_with(
            seed,
            &[
                ONE,
                TWO,
                SNOM_BUNNY_MIND_CONTROL,
                SNOM_BUNNY_MIND_CONTROL,
                SNOM_BUNNY_MIND_CONTROL,
            ],
        );
        for handicap in [AI_DIFFICULTY.hard, AI_DIFFICULTY.medium] {
            let state = on(&dealt, Some(handicap));
            assert_eq!(
                mulligan_keep_bound(&state, PlayerId::P2, AI_MULLIGAN.keep_max_cost),
                4,
                "{handicap:?}"
            );
            let decision = must_decide(&state, PlayerId::P2, seed);
            assert_eq!(decision.reason, DecisionReason::Mulligan, "{handicap:?}");
            assert_eq!(
                kept(&decision),
                hand_at(&state, PlayerId::P2, 0..2),
                "{handicap:?}"
            );
            act(&state, PlayerId::P2, &decision.action);
        }
    }

    #[test]
    fn r4110000_three_one_drops_keep_the_two_the_evaluation_prices_highest() {
        costs_hold();
        assert_eq!(AI_MULLIGAN_CURVE.max_first_turn, 2);
        let seed = "decide-r4110000-radiant";
        let mut state = seat_mulligan_with(seed, PlayerId::P1, &[ONE]);
        assert_eq!(state.players[PlayerId::P1].hand.len(), 3);
        plain_hand(&mut state, PlayerId::P1);
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(kept(&decision), hand_at(&state, PlayerId::P1, [0, 1]));
        // A Radiant copy is priced above the plain ones, so it stays beside the first of them.
        state.players[PlayerId::P1].hand[2].radiant = true;
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(kept(&decision), hand_at(&state, PlayerId::P1, [0, 2]));
        act(&state, PlayerId::P1, &decision.action);
    }

    #[test]
    fn r4110000_a_later_sets_one_drop_is_ranked_by_its_price_not_by_the_old_table() {
        costs_hold();
        assert_eq!(AI_MULLIGAN_CURVE.max_first_turn, 2);
        for id in [LATER, PROVEN_ONE] {
            assert_eq!(query_cost(def_of(None, id)), 1, "{id}");
        }
        let seed = "decide-r4110000-later";
        // Equal prices keep hand order: the later set's card goes back.
        let mut state = seat_mulligan_with(seed, PlayerId::P1, &[ONE, ONE, LATER]);
        plain_hand(&mut state, PlayerId::P1);
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(kept(&decision), hand_at(&state, PlayerId::P1, [0, 1]));
        let mut state = seat_mulligan_with(seed, PlayerId::P1, &[PROVEN_ONE, PROVEN_ONE, LATER]);
        plain_hand(&mut state, PlayerId::P1);
        state.players[PlayerId::P1].hand[2].radiant = true;
        let decision = must_decide(&state, PlayerId::P1, seed);
        assert_eq!(kept(&decision), hand_at(&state, PlayerId::P1, [0, 2]));
        act(&state, PlayerId::P1, &decision.action);
    }

    const TREATLER: &str = "classicplus-018"; // Gullible Treatler, 2
    const GRUM: &str = "felinorsvshumans-037"; // Old Grum, 2
    const LAST_HURRAH: &str = "classic-037"; // Last Hurrah, 0
    const GLIMPSE: &str = "stinkyscapeplus-079"; // A Glimpse into the Endless Sea, 4
    const BOOK_OF_STATS: &str = "classicplus-057"; // gives a Unit +5/+5, 1
    const WEAPONS: &str = "core-014"; // Jlockeed's Weapons: "Your Units have +Attack", 4
    const BETTER_ONE: &str = "core-003";
    /// Silence, Scandalous Top Hat and Adorable Infestation, 0.
    const CAPPED_SUPPORTERS: [&str; 3] = ["classicplus-009", "felinorsvshumans-021", "felinorsvshumans-055"];

    fn held_costs_hold() {
        costs_hold();
        assert!(AI_HELD_WHILE_DOOMED.contains(&TREATLER));
        assert!(AI_HELD_UNSUPPORTED.contains(&GRUM));
        assert!(AI_LAST_RESORT.contains(&LAST_HURRAH));
        assert!(AI_LAST_RESORT.contains(&GLIMPSE));
        for (id, cost) in [
            (TREATLER, 2),
            (GRUM, 2),
            (LAST_HURRAH, 0),
            (GLIMPSE, 4),
            (BOOK_OF_STATS, 1),
            (WEAPONS, 4),
            (SIX, 6),
        ] {
            assert_eq!(query_cost(def_of(None, id)), cost, "{id}");
        }
        assert!(query_cost(def_of(None, TREATLER)) <= AI_MULLIGAN_CURVE.early_turn);
        assert!(query_cost(def_of(None, LAST_HURRAH)) <= AI_MULLIGAN_CURVE.first_turn_max_cost);
        assert!(query_cost(def_of(None, WEAPONS)) > AI_MULLIGAN.keep_max_cost);
    }

    fn opening(seed: &str, seat: PlayerId, def_ids: &[&str]) -> GameState {
        let mut state = seat_mulligan_with(seed, seat, def_ids);
        assert_eq!(state.players[seat].hand.len(), def_ids.len(), "{seed}");
        plain_hand(&mut state, seat);
        state
    }

    fn p1_opening(seed: &str, def_ids: &[&str]) -> GameState {
        opening(seed, PlayerId::P1, def_ids)
    }

    fn decided_keep(state: &GameState, seat: PlayerId, seed: &str) -> Vec<String> {
        let mut options = AiOptions::new(create_rng(seed, 0));
        let decision = decide(state, seat, &mut options).expect("a decision");
        assert_eq!(decision.reason, DecisionReason::Mulligan, "{seed}");
        assert_eq!(options.rng.cursor(), 0, "{seed}");
        let keep = kept(&decision);
        assert_eq!(
            keep,
            sorted(mulligan_keep_curved(
                state,
                seat,
                AI_MULLIGAN.keep_max_cost,
                &AI_MULLIGAN_CURVE
            )),
            "{seed}"
        );
        act(state, seat, &decision.action);
        keep
    }

    fn off_is_plain(state: &GameState, seat: PlayerId) {
        assert_eq!(
            sorted(mulligan_keep_curved(state, seat, AI_MULLIGAN.keep_max_cost, &OFF)),
            sorted(mulligan_keep_plain(state, seat, AI_MULLIGAN.keep_max_cost))
        );
    }

    #[test]
    fn r8583000_a_treatler_with_dear_cards_goes_back_and_the_hand_digs() {
        held_costs_hold();
        let seed = "decide-r8583000-treatler";
        let state = p1_opening(seed, &[TREATLER, SIX, SIX]);
        assert_eq!(decided_keep(&state, PlayerId::P1, seed), Vec::<String>::new());
        off_is_plain(&state, PlayerId::P1);
        assert_eq!(
            sorted(mulligan_keep_plain(
                &state,
                PlayerId::P1,
                AI_MULLIGAN.keep_max_cost
            )),
            hand_at(&state, PlayerId::P1, [0])
        );
        // No early play is left, so it keeps its cheapest card to dig.
        let state = p1_opening(seed, &[TREATLER, THREE, THREE]);
        assert_eq!(
            decided_keep(&state, PlayerId::P1, seed),
            hand_at(&state, PlayerId::P1, [1])
        );
        let mut radiant = p1_opening(seed, &[TREATLER, ONE, SIX]);
        radiant.players.p1.hand[0].radiant = true;
        assert_eq!(
            decided_keep(&radiant, PlayerId::P1, seed),
            hand_at(&radiant, PlayerId::P1, [1])
        );
    }

    #[test]
    fn r8583000_old_grum_goes_back_without_a_kept_supporter_and_stays_with_one() {
        held_costs_hold();
        let seed = "decide-r8583000-grum";
        let state = p1_opening(seed, &[GRUM, SIX, SIX]);
        assert_eq!(decided_keep(&state, PlayerId::P1, seed), Vec::<String>::new());
        off_is_plain(&state, PlayerId::P1);
        let state = p1_opening(seed, &[GRUM, BOOK_OF_STATS, SIX]);
        assert_eq!(
            decided_keep(&state, PlayerId::P1, seed),
            hand_at(&state, PlayerId::P1, [0, 1])
        );
        // The supporter is past the bound.
        let state = p1_opening(seed, &[GRUM, WEAPONS, SIX]);
        assert_eq!(decided_keep(&state, PlayerId::P1, seed), Vec::<String>::new());
        let state = p1_opening(seed, &[GRUM, GRUM, TWO]);
        assert_eq!(
            decided_keep(&state, PlayerId::P1, seed),
            hand_at(&state, PlayerId::P1, [2])
        );
    }

    #[test]
    fn r8583000_old_grum_goes_back_when_the_curve_drops_its_supporter() {
        held_costs_hold();
        let seed = "decide-r8583000-grum-capped";
        for supporter in CAPPED_SUPPORTERS {
            assert_eq!(query_cost(def_of(None, supporter)), 0, "{supporter}");
            let state = opening(seed, PlayerId::P2, &[GRUM, supporter, TWO, ONE]);
            assert_eq!(
                decided_keep(&state, PlayerId::P2, seed),
                hand_at(&state, PlayerId::P2, 0..4),
                "{supporter}"
            );
            // Two better one-drops fill the curve's slots.
            let state = opening(seed, PlayerId::P2, &[GRUM, supporter, ONE, BETTER_ONE]);
            assert_eq!(
                decided_keep(&state, PlayerId::P2, seed),
                hand_at(&state, PlayerId::P2, [2, 3]),
                "{supporter}"
            );
        }
        // Last Hurrah goes back before the cap counts, so it takes no slot from the supporter.
        let state = opening(seed, PlayerId::P2, &[GRUM, BOOK_OF_STATS, LAST_HURRAH, ONE]);
        assert_eq!(
            decided_keep(&state, PlayerId::P2, seed),
            hand_at(&state, PlayerId::P2, [0, 1, 3])
        );
    }

    #[test]
    fn r8583000_last_hurrah_goes_back_even_as_the_only_one_drop() {
        held_costs_hold();
        let seed = "decide-r8583000-hurrah";
        let state = p1_opening(seed, &[LAST_HURRAH, SIX, SIX]);
        assert_eq!(decided_keep(&state, PlayerId::P1, seed), Vec::<String>::new());
        off_is_plain(&state, PlayerId::P1);
        let state = p1_opening(seed, &[LAST_HURRAH, ONE, TWO]);
        assert_eq!(
            decided_keep(&state, PlayerId::P1, seed),
            hand_at(&state, PlayerId::P1, [1, 2])
        );
    }

    #[test]
    fn r8583000_a_hard_seat_sends_a_glimpse_back_within_its_raised_bound() {
        held_costs_hold();
        let seed = "decide-r8583000-glimpse";
        let mut hard = hard_p2_mulligan_with(seed, &[GLIMPSE, FOUR, TWO, ONE, SIX]);
        plain_hand(&mut hard, PlayerId::P2);
        assert!(
            sorted(mulligan_keep_plain(
                &hard,
                PlayerId::P2,
                mulligan_keep_bound(&hard, PlayerId::P2, 3)
            ))
            .contains(&hard.players.p2.hand[0].id)
        );
        assert_eq!(
            decided_keep(&hard, PlayerId::P2, seed),
            hand_at(&hard, PlayerId::P2, 1..4)
        );
        let easy = on(&hard, None);
        assert_eq!(
            decided_keep(&easy, PlayerId::P2, seed),
            hand_at(&easy, PlayerId::P2, 2..4)
        );
    }
}

// B21, R188

mod draw_offers_b21 {
    use super::*;

    #[test]
    fn r188_b21_with_the_opponents_offer_unanswered_the_ai_owes_an_action_and_declines_it_at_once() {
        let before = humans_turn("decide-offer");
        assert!(!unanswered_draw_offer(&before, AI));
        assert!(!ai_to_act(&before, AI));

        let offered = act(&before, HUMAN, ActionBody::OfferDraw);
        assert!(unanswered_draw_offer(&offered, AI));
        assert!(!unanswered_draw_offer(&offered, HUMAN));
        assert!(ai_to_act(&offered, AI));

        let mut options = AiOptions::new(create_rng("decide-offer", 0));
        let decision = decide(&offered, AI, &mut options);
        assert_eq!(
            decision.as_ref().map(|d| d.action.clone()),
            Some(ActionBody::AnswerDraw { accept: false })
        );
        assert_eq!(
            decision.as_ref().map(|d| d.reason),
            Some(DecisionReason::DrawOffer)
        );
        assert_eq!(decision.as_ref().map(|d| d.stats.score), Some(0.0));
        assert_eq!(options.rng.cursor(), 0);

        let answered = act(&offered, AI, &decision.expect("a decision").action);
        assert!(answered.result.is_none());
        assert_eq!(answered.active, HUMAN);
        assert!(!unanswered_draw_offer(&answered, AI));
        assert!(!ai_to_act(&answered, AI));
        assert!(
            decide(
                &answered,
                AI,
                &mut AiOptions::new(create_rng("decide-offer-after", 0))
            )
            .is_none()
        );
    }

    #[test]
    fn r188_b21_once_declined_the_human_cannot_offer_again_at_once_r36_so_the_ai_is_not_asked_twice() {
        let offered = act(&humans_turn("decide-offer-block"), HUMAN, ActionBody::OfferDraw);
        let declined = act(
            &offered,
            AI,
            &must_decide(&offered, AI, "decide-offer-block").action,
        );
        assert!(
            !legal_actions(&declined, HUMAN)
                .iter()
                .any(|action| action.action_type() == ActionType::OfferDraw)
        );
        assert!(!unanswered_draw_offer(&declined, AI));
    }

    #[test]
    fn r188_b21_an_offer_from_an_earlier_turn_is_not_unanswered_on_this_one() {
        let offered = act(&humans_turn("decide-offer-stale"), HUMAN, ActionBody::OfferDraw);
        let next = act(&offered, HUMAN, ActionBody::EndTurn);
        assert_eq!(next.active, AI);
        assert!(!unanswered_draw_offer(&next, AI));
        let decision = must_decide(&next, AI, "decide-offer-stale");
        assert_ne!(decision.action.action_type(), ActionType::AnswerDraw);
        assert_ne!(decision.reason, DecisionReason::DrawOffer);
    }

    #[test]
    fn r188_b21_while_the_offering_players_own_prompt_is_open_the_offer_does_not_yet_ask_the_ai() {
        register_cards();
        let s = scenario(json!({
            "seed": "decide-offer-prompt",
            "active": HUMAN,
            "turn": 10,
            "p1": { "hand": ["core-008"], "field": ["core-011"] },
            "p2": { "hand": ["core-072", "core-011"], "graveyard": ["core-008", "core-044"], "library": ["core-005"] },
        }));
        let offered = act(s.state(), HUMAN, ActionBody::OfferDraw);
        let sixth_sense = s.card("core-072").id.clone();
        let play = legal_actions(&offered, HUMAN)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == sixth_sense))
            .expect("the play is legal");
        let prompted = act(&offered, HUMAN, play);
        assert_eq!(
            prompted.pending.as_ref().map(|pending| pending.player_id),
            Some(HUMAN)
        );
        assert!(!unanswered_draw_offer(&prompted, AI));
        assert!(!ai_to_act(&prompted, AI));
        assert!(
            decide(
                &prompted,
                AI,
                &mut AiOptions::new(create_rng("decide-offer-prompt", 0))
            )
            .is_none()
        );
    }

    #[test]
    fn r188_b21_the_player_who_offered_never_answers_their_own_offer() {
        let offered = act(&humans_turn("decide-offer-self"), HUMAN, ActionBody::OfferDraw);
        assert!(!unanswered_draw_offer(&offered, HUMAN));
        let decision = must_decide(&offered, HUMAN, "decide-offer-self");
        assert_ne!(decision.action.action_type(), ActionType::AnswerDraw);
        assert_ne!(decision.reason, DecisionReason::DrawOffer);
    }

    #[test]
    fn r188_b21_the_decline_is_legal_for_the_ai_and_an_accept_is_never_chosen_whatever_the_ais_rng() {
        let offered = act(&humans_turn("decide-offer-many"), HUMAN, ActionBody::OfferDraw);
        for k in 0..5 {
            let decision = must_decide(&offered, AI, &format!("decide-offer-many:{k}"));
            assert_eq!(decision.action, ActionBody::AnswerDraw { accept: false });
            assert!(is_legal(&offered, AI, &decision.action));
        }
    }

    #[test]
    fn r188_b21_across_a_game_against_a_player_who_offers_a_draw_at_every_chance_the_ai_declines_each_once_and_never_concedes_or_offers()
     {
        let seed = "decide-offerer";
        let mut state = dealt_game(seed);
        let mut ai_options = AiOptions::with_budget(create_rng(&format!("{seed}:ai"), 0), AI_GATE_BUDGET);
        let mut policy = create_rng(&format!("{seed}:human"), 0);
        let mut ai_actions: Vec<ActionBody> = Vec::new();
        let mut offers = 0;

        let mut n = 0;
        while state.result.is_none() && n < 300 {
            let actor = if ai_to_act(&state, AI) {
                AI
            } else {
                seat_to_act(&state).expect("a live game has a seat to act")
            };
            let body: Option<ActionBody> = if actor == AI {
                let decision = decide(&state, AI, &mut ai_options);
                assert!(decision.is_some(), "action {n}");
                let body = decision.expect("checked above").action;
                ai_actions.push(body.clone());
                Some(body)
            } else {
                let offer = legal_actions(&state, HUMAN)
                    .into_iter()
                    .find(|action| action.action_type() == ActionType::OfferDraw);
                if offer.is_some() {
                    offers += 1;
                }
                offer.or_else(|| subsystems::choose_action(&state, HUMAN, &mut policy))
            };
            let Some(body) = body else {
                break;
            };
            state = act_with_nonce(&state, actor, body, &format!("offerer-{n}"));
            n += 1;
        }

        assert!(offers > 0);
        let still_open = if unanswered_draw_offer(&state, AI) { 1 } else { 0 };
        let answers: Vec<&ActionBody> = ai_actions
            .iter()
            .filter(|action| action.action_type() == ActionType::AnswerDraw)
            .collect();
        assert_eq!(answers.len(), offers - still_open);
        for answer in answers {
            assert_eq!(*answer, ActionBody::AnswerDraw { accept: false });
        }
        let forbidden: Vec<&ActionBody> = ai_actions
            .iter()
            .filter(|action| matches!(action.action_type(), ActionType::Concede | ActionType::OfferDraw))
            .collect();
        assert!(forbidden.is_empty(), "{forbidden:?}");
    }

    #[test]
    fn r188_b21_in_gate_games_the_ais_log_holds_no_concede_no_offer_draw_and_no_accepting_answer_draw() {
        register_cards();
        for n in [1, 2] {
            let config = game_config(Matchup::AiVsRandom, n, AI_GATE_BUDGET, AI_GATE.seed_series);
            let subject = [PlayerId::P1, PlayerId::P2]
                .into_iter()
                .find(|&seat| matches!(config.controllers[seat], SeatController::Ai { .. }))
                .expect("gameConfig seated no AI");
            let record = play_match(&config, &mut MatchHooks::default());
            let ai_actions: Vec<&Action> = record
                .log
                .iter()
                .filter(|action| action.player_id == subject)
                .collect();
            assert!(!ai_actions.is_empty(), "game {n}");
            for action in ai_actions {
                assert_ne!(action.action_type(), ActionType::Concede, "game {n}");
                assert_ne!(action.action_type(), ActionType::OfferDraw, "game {n}");
                if let ActionBody::AnswerDraw { accept } = action.body {
                    assert!(!accept, "game {n}");
                }
            }
        }
    }
}

/// R3822000: a unit its own Burn kills at the end of this turn (R4154000) is worth less than its twin
/// without the counter, so of two equal kills the AI makes the one the Burn will not.
mod r3822000_afflicted_targets {
    use super::*;
    use jackioh_ai::{Prices, candidate_actions};
    use jackioh_engine::testkit::active_units_of;

    /// Reno (Core #53, a 4/6) in lane 1 against a Mr. Vanilla (a 4/4) in each of lanes 1 and 2, the one in
    /// `lane` carrying Burn 4, which kills it next tick. The AI on turn.
    fn burning_board(lane: i32) -> GameState {
        register_cards();
        let vanilla = |at: i32| {
            if at == lane {
                json!({ "def": "core-008", "lane": at, "counters": { "burn": 4 } })
            } else {
                json!({ "def": "core-008", "lane": at })
            }
        };
        scenario(json!({
            "seed": "decide-burning-target",
            "p1": { "field": [{ "def": "core-053", "lane": 1 }], "library": ["core-008", "core-011", "core-008", "core-011"] },
            "p2": { "field": [vanilla(1), vanilla(2)], "library": ["core-008", "core-011", "core-008", "core-011"] },
        }))
        .state()
        .clone()
    }

    fn attack_on(state: &GameState, burning: bool) -> ActionBody {
        let attacker_id = active_units_of(state, AI)[0].id.clone();
        let target_id = active_units_of(state, HUMAN)
            .into_iter()
            .find(|card| card.counters.burn.is_some() == burning)
            .expect("the target")
            .id
            .clone();
        ActionBody::Attack {
            attacker_id,
            target_id,
        }
    }

    #[test]
    fn r3822000_the_move_order_tries_the_kill_its_burn_will_not_make_first() {
        for lane in [1, 2] {
            let state = burning_board(lane);
            let order = candidate_actions(&state, AI, Prices::NONE);
            let at = |action: &ActionBody| {
                order
                    .iter()
                    .position(|candidate| candidate == action)
                    .unwrap_or_else(|| panic!("{action:?} is no candidate (lane {lane})"))
            };
            assert!(
                at(&attack_on(&state, false)) < at(&attack_on(&state, true)),
                "the Burn in lane {lane}: {order:?}"
            );
        }
    }

    #[test]
    fn r3822000_the_ai_attacks_the_unit_its_own_burn_will_not_kill() {
        let state = burning_board(1);
        let decision = must_decide(&state, AI, "decide-burning-target");
        assert_eq!(decision.action, attack_on(&state, false));
    }
}
