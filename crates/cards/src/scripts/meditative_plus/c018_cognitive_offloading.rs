//! Meditative+ #18 Cognitive Offloading (SPEC §8.9 row 18, R58, R635, R1183002, R1183003, R386).
//! Cast on draw (§2.4, `StaticFlags.cast_on_draw`; never dealt at setup, R635; the draw repeats once cast,
//! R58): temporary mana (`gain_mana`, §2.3), a draw, then `autopilot` (R1183002): on its caster's own turn
//! the engine plays the rest of it by the practice AI's search (`subsystems::autopilot`, R1183003), at most
//! `AUTOPILOT_MAX_ACTIONS` actions, and ends it; on the opponent's turn it only gains and draws.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-018";

fn offloading() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| {
            vec![
                gain_mana(json_as(json!({ "amount": param(ctx, "mana") }))),
                draw(json_as(json!({ "count": param(ctx, "draw") }))),
                autopilot(),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: offloading(),
        radiant: offloading(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const VOID: &str = "core-100";
    const TIMMY: &str = "core-011";
    const VANILLA: &str = "core-008";
    const PICKLE: &str = "classic-008";
    /// "The first time you play a Spell, gain +Attack and Divine Shield."
    const INITIATE: &str = "felinorsvshumans-054";

    fn on_top(seed: &str, radiant: bool, hand: Value, field: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": "p2",
            "p1": {
                "hand": hand,
                "field": field,
                "library": [{ "def": ID, "radiant": radiant }, VOID, VOID, VOID, VOID],
            },
            "p2": { "hand": [TIMMY], "library": [FILLER, FILLER, FILLER, FILLER] },
        }))
    }

    fn engaged(s: &Scenario, player: PlayerId) -> bool {
        s.events()
            .iter()
            .any(|event| matches!(event, GameEvent::AutopilotEngaged { player: who, .. } if *who == player))
    }

    mod base {
        use super::*;

        #[test]
        fn r635_drawn_on_your_turn_it_gains_1_mana_and_draws_1_and_the_draw_repeats() {
            let mut s = on_top("offload-mana", false, json!([]), json!([]));
            s.end_turn();
            let side = &s.state().players.p1;
            assert_eq!(side.turn_log.unspent_at_end, Some(side.mana.max + 1));
            // Its own draw and the turn's repeated draw (§2.4): two Voids, and it in the graveyard.
            assert_eq!(def_ids(&side.hand), vec![VOID.to_string(), VOID.to_string()]);
            assert!(def_ids(&side.graveyard).contains(&ID.to_string()));
            assert!(engaged(&s, P1));
            assert_eq!(s.state().active, P2, "and the turn is over");
        }

        #[test]
        fn r1183002_then_the_engine_plays_the_rest_of_your_turn_and_ends_it() {
            let mut s = on_top("offload-turn", false, json!([TIMMY]), json!([VANILLA]));
            s.end_turn();
            // Vanilla at the empty board's hero; Timmy's Rush reaches no hero the turn it lands (§6.1).
            assert!(
                (1..=5).any(|lane| s.unit(P1, lane).is_some_and(|unit| unit.def_id == TIMMY)),
                "Tempo Timmy was played"
            );
            let swing = crate::card_def(VANILLA).base.attack.unwrap_or(0);
            s.expect_health("p2", HERO_HEALTH - swing);
            assert_eq!(s.state().active, P2, "the turn was ended");
            assert_eq!(s.state().players.p1.autopilot, None, "the status ended with it");
        }

        #[test]
        fn r1183003_each_action_was_one_the_turn_offered_and_the_turn_ended_within_the_bound() {
            let mut s = on_top("offload-bound", false, json!([TIMMY, VANILLA]), json!([VANILLA]));
            let turn = s.state().turn + 1;
            s.end_turn();
            let mut taken = 0;
            let mut in_turn = false;
            for event in s.events() {
                match event {
                    GameEvent::TurnStarted { player, turn: t, .. } => in_turn = *player == P1 && *t == turn,
                    GameEvent::CardPlayed { player: P1, .. } | GameEvent::AttackDeclared { .. } if in_turn => {
                        taken += 1
                    }
                    _ => {}
                }
            }
            assert!(taken >= 3, "two plays and attacks were taken");
            assert!(taken <= AUTOPILOT_MAX_ACTIONS as usize);
            assert_eq!(s.state().active, P2);
        }

        #[test]
        fn r1183003_pickle_is_cast_with_nothing_else_to_gain() {
            // Bare boards: nothing of p1's gains from a cast, and Pickle itself does nothing this turn. p2's deck
            // is short, so each of Pickle's three choices costs them something.
            let board = |hand: Value| {
                scenario(json!({
                    "seed": "offload-pickle-alone",
                    "turn": 9,
                    "p1": { "hand": hand, "library": vec![VOID; 15], "mana": 1 },
                    "p2": { "hand": [TIMMY, TIMMY, TIMMY], "library": [FILLER, FILLER, FILLER, FILLER] },
                }))
            };
            // PREMISE: cast, it leaves the position no better than doing nothing, so one step at a time passes.
            let mut still = board(json!([PICKLE]));
            let standing = jackioh_ai::judged_value(still.state(), P1);
            still.play(PICKLE, json!({}));
            let cast = jackioh_ai::judged_value(still.state(), P1);
            assert!(cast <= standing, "{cast} cast, {standing} held");

            let mut s = board(json!([ID, PICKLE]));
            s.play(ID, json!({}));
            assert_eq!(s.state().active, P2, "the turn was played and ended");
            assert!(def_ids(&s.state().players.p1.graveyard).contains(&PICKLE.to_string()));
            let pending = s.state().pending.clone().expect("its choice opens on p2's turn");
            assert_eq!(pending.player_id, P2);
        }

        #[test]
        fn r1183002_the_seats_own_actions_are_refused_while_the_opponent_answers() {
            let mut s = on_top("offload-pickle", false, json!([PICKLE]), json!([INITIATE]));
            s.end_turn();
            // The autopilot cast Pickle on p1's turn: R1279000 defers p2's choice, so no prompt paused the
            // AI turn; the choice opens on p2's turn.
            assert_eq!(s.state().active, P2);
            assert_eq!(s.state().players.p1.autopilot, None);
            let pending = s.state().pending.clone().expect("Pickle's choice is open");
            assert_eq!(pending.player_id, P2);
            s.expect_refused_with(|s| s.end_turn(), "prompt");
            let own: Vec<ActionBody> = legal_actions(s.state(), P1)
                .into_iter()
                .filter(|action| action.action_type() != ActionType::Concede)
                .collect();
            assert!(own.is_empty(), "p1 may only concede: {own:?}");
            while s.state().pending.as_ref().is_some_and(|open| open.player_id == P2) {
                // The last option leaves p2 its hand, so its turn does not end by itself (R82).
                let last = s.state().pending.as_ref().expect("open").options.last().expect("one").key.clone();
                s.answer(json!(last));
            }
            assert!(s.state().pending.is_none());
            assert_eq!(s.state().active, P2);
        }

        #[test]
        fn r1183003_the_same_seed_plays_the_same_turn() {
            let run = || {
                let mut s = on_top("offload-same", false, json!([TIMMY, PICKLE]), json!([VANILLA]));
                s.end_turn();
                while let Some(open) = s.state().pending.clone() {
                    s.answer(json!(open.options[0].key.clone()));
                }
                hash_state(s.state())
            };
            assert_eq!(run(), run());
        }

        #[test]
        fn r1183002_drawn_on_the_opponents_turn_it_gains_and_draws_only() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "hand": [TIMMY], "library": [ID, VOID, VOID, VOID] },
                "p2": { "hand": [TIMMY], "library": [FILLER, FILLER, FILLER] },
            }));
            let mana_before = s.state().players.p1.mana.current;
            let mut events = Vec::new();
            {
                let state = s.state_mut();
                let (seed, cursor) = (state.seed.clone(), state.rng_cursor);
                let mut rng = Rng::new(&seed, cursor);
                let mut sink = EngineSink::new(state, &mut events, &mut rng);
                {
                    let mut ctx = make_context(
                        &mut sink,
                        None,
                        HookOptions {
                            controller: Some(P2),
                            ..HookOptions::default()
                        },
                    );
                    let draw = jackioh_engine::effects::draw(json_as(json!({ "count": 1, "player": "enemy" })));
                    (draw.apply)(&mut ctx);
                }
                settle(&mut sink, SettleOptions::default());
            }
            let side = &s.state().players.p1;
            assert_eq!(side.mana.current, mana_before + 1, "it gained its mana");
            assert_eq!(
                def_ids(&side.hand),
                vec![TIMMY.to_string(), VOID.to_string(), VOID.to_string()],
                "it drew, and the draw repeated"
            );
            assert_eq!(side.autopilot, None, "nothing plays p1's turn");
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, GameEvent::AutopilotEngaged { .. }))
            );
            assert_eq!(s.state().active, P2);
        }

        const DECK: [&str; DECK_SIZE as usize] = [
            ID, "core-002", "core-005", "core-006", "core-008", "core-011", "core-012", "core-013", "core-015",
            "core-016", "core-019", "core-020", "core-025", "core-026", "core-032", "core-036", "core-043",
            "core-044", "core-053", "core-055", "core-001", "core-003", "core-004", "core-009", "core-010",
        ];

        #[test]
        fn r635_never_dealt_at_setup_and_a_game_it_plays_replays_from_its_log() {
            crate::register_all();
            let deck: Vec<String> = DECK.iter().map(|id| id.to_string()).collect();
            let mut found: Option<(String, GameState, Vec<Action>)> = None;
            for at in 0..300 {
                let seed = format!("offload-deal-{at}");
                let created = create_game(&CreateGameOptions {
                    seed: seed.clone(),
                    decks: (deck.clone(), deck.clone()),
                    ..CreateGameOptions::default()
                });
                let mut state = begin_game(&created).state;
                // R635: setup deals none, so the mulligans open over hands that hold none.
                for player in [P1, P2] {
                    assert!(!def_ids(&state.players[player].hand).contains(&ID.to_string()));
                }
                let mut log: Vec<Action> = Vec::new();
                for (n, player) in [P1, P2].into_iter().enumerate() {
                    let keep: Vec<String> = state.players[player].hand.iter().map(|card| card.id.clone()).collect();
                    let action = Action::new(ActionBody::Mulligan { keep }, player, format!("offload-{n}"));
                    let result = reduce(&state, &action);
                    assert!(result.error.is_none(), "{:?}", result.error);
                    state = result.state;
                    log.push(action);
                }
                if def_ids(&state.players.p1.graveyard).contains(&ID.to_string()) {
                    found = Some((seed, state, log));
                    break;
                }
            }
            let Some((seed, state, log)) = found else {
                panic!("no seed in offload-deal-0..299 puts it on top of p1's library");
            };
            assert!(state.turn >= 2, "p1's turn 1 is over");
            let replayed = fold(&json_as::<FoldArgs>(json!({
                "seed": seed,
                "decks": [deck, deck],
                "log": log,
            })));
            assert!(replayed.errors.is_empty(), "{:?}", replayed.errors);
            assert_eq!(hash_state(&replayed.state), hash_state(&state));
        }

        #[test]
        fn r386_mana_and_draw_read_through_param() {
            let mut s = on_top("offload-param", false, json!([]), json!([]));
            let top = s.state().players.p1.library[0].id.clone();
            step_param(s.card_mut(top.as_str()), "mana", 1);
            step_param(s.card_mut(top.as_str()), "draw", 1);
            s.end_turn();
            let side = &s.state().players.p1;
            assert_eq!(side.turn_log.unspent_at_end, Some(side.mana.max + 2));
            assert_eq!(side.hand.len(), 3, "two drawn and the turn's repeated draw");
        }

    }

    mod radiant {
        use super::*;

        #[test]
        fn r1183002_the_radiant_face_gains_3_mana_and_draws_2() {
            let mut s = on_top("offload-radiant", true, json!([]), json!([]));
            s.end_turn();
            let side = &s.state().players.p1;
            assert_eq!(side.turn_log.unspent_at_end, Some(side.mana.max + 3));
            assert_eq!(def_ids(&side.hand), vec![VOID.to_string(); 3]);
            assert!(engaged(&s, P1));
        }

        #[test]
        fn r1183002_radiant_then_the_engine_plays_the_rest_of_your_turn_and_ends_it() {
            let mut s = on_top("offload-radiant-turn", true, json!([TIMMY]), json!([VANILLA]));
            s.end_turn();
            // Vanilla at the empty board's hero; Timmy's Rush reaches no hero the turn it lands (§6.1).
            assert!(
                (1..=5).any(|lane| s.unit(P1, lane).is_some_and(|unit| unit.def_id == TIMMY)),
                "Tempo Timmy was played"
            );
            let swing = crate::card_def(VANILLA).base.attack.unwrap_or(0);
            s.expect_health("p2", HERO_HEALTH - swing);
            assert_eq!(s.state().active, P2, "the turn was ended");
            assert_eq!(s.state().players.p1.autopilot, None, "the status ended with it");
        }
    }
}
