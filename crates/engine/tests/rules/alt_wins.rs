//! ME-WIN's held wins (SPEC §2.5, R848–R850), Meditative #8 and #20, via fixture-free effects.

use jackioh_engine::effects::{alt_win, flee, win_game};
use jackioh_engine::resolve::{HookOptions, make_context};
use jackioh_engine::script::EngineSink;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::triggers::{SettleOptions, settle};

use crate::rules::fixtures::harness::{new_game, put_at, run_settled, slot};

fn hold(state: &mut GameState, condition: &str, threshold: i32, controller: PlayerId) {
    run_settled(
        state,
        &[alt_win(json_as(
            json!({ "condition": condition, "threshold": threshold }),
        ))],
        controller,
    );
}

fn labels(state: &GameState, viewer: PlayerId, side: PlayerId) -> Vec<String> {
    let view = view_for(state, viewer);
    let side = if side == viewer { &view.you } else { &view.opponent };
    side.modifiers.iter().map(|badge| badge.label.clone()).collect()
}

mod r848_held_conditions {
    use super::*;

    #[test]
    fn r848_a_condition_lasts_and_any_one_kept_wins() {
        let mut state = new_game("alt-win-basic", None);
        // Health 30 meets a 30 threshold at once.
        hold(&mut state, "health", 30, P1);
        let kept: Vec<String> = state.players.p1.mods.iter().map(|m| m.id.clone()).collect();
        assert_eq!(kept.len(), 1, "the condition is kept");
        let result = state.result.expect("a met condition wins");
        assert_eq!(result.winner, Winner::P1);
        assert_eq!(result.reason, GameOverReason::AltWin);

        // Any one held condition wins: an unmet graveyard need beside a met one.
        let mut state = new_game("alt-win-two", None);
        hold(&mut state, "graveyard", 100, P1);
        assert!(state.result.is_none(), "an unmet condition wins nothing");
        hold(&mut state, "health", 30, P1);
        assert_eq!(state.players.p1.mods.len(), 2, "both conditions are kept");
        let result = state.result.expect("any one kept win wins");
        assert_eq!(result.winner, Winner::P1);
        assert_eq!(result.reason, GameOverReason::AltWin);
    }

    #[test]
    fn r848_the_badge_shows_progress_on_both_seats() {
        let mut state = new_game("alt-win-badge", None);
        hold(&mut state, "health", 100, P1);
        assert!(state.result.is_none());
        for viewer in [P1, P2] {
            let seen = labels(&state, viewer, P1);
            assert!(
                seen.contains(&"You win at 100 hero Health (30/100)".to_string()),
                "progress on p1's side for {viewer}: {seen:?}"
            );
        }
    }
}

mod r849_board_condition {
    use super::*;

    #[test]
    fn r849_the_board_needs_both_totals() {
        // One 2/2: attack and health short of 3.
        let mut attack_short = new_game("alt-win-board-attack", None);
        put_at(&mut attack_short, "fx-1", slot(P1, Row::Units, 1));
        hold(&mut attack_short, "board", 3, P1);
        assert!(attack_short.result.is_none(), "2 attack is short of 3");

        // Two 2/2s: both totals 4 meet a 4 threshold.
        let mut both_met = new_game("alt-win-board-both", None);
        for lane in [1, 2] {
            put_at(&mut both_met, "fx-1", slot(P1, Row::Units, lane));
        }
        hold(&mut both_met, "board", 4, P1);
        let result = both_met.result.expect("4/4 meets 4");
        assert_eq!(result.winner, Winner::P1);
        assert_eq!(result.reason, GameOverReason::AltWin);
    }
}

mod r850_the_game_end_point {
    use super::*;

    #[test]
    fn r850_a_hero_at_0_loses_even_holding_a_win() {
        let mut state = new_game("alt-win-loss-first", None);
        state.players.p1.hero.health = 0;
        // The hero check runs first, beating even an outright held win.
        run_settled(&mut state, &[win_game(json_as(json!({})))], P1);
        assert_eq!(state.players.p1.won_by_effect, Some(true), "the win is held");
        let result = state.result.expect("a hero at 0 ends the game");
        assert_eq!(result.winner, Winner::P2);
        assert_eq!(result.reason, GameOverReason::HeroDeath);
    }

    #[test]
    fn r850_two_winners_draw() {
        // Both hold a met win at one check: a draw. The grants run back to back, as one list.
        let mut state = new_game("alt-win-draw-both", None);
        let (mut events, mut rng) = events_and_rng(&state);
        {
            let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
            for controller in [P1, P2] {
                let mut ctx = make_context(
                    &mut sink,
                    None,
                    HookOptions {
                        controller: Some(controller),
                        ..Default::default()
                    },
                );
                apply_effects(
                    &[alt_win(json_as(
                        json!({ "condition": "health", "threshold": 30 }),
                    ))],
                    &mut ctx,
                );
            }
            settle(&mut sink, SettleOptions::default());
        }
        state.rng_cursor = rng.cursor();
        let result = state.result.expect("two winners draw");
        assert_eq!(result.winner, Winner::Draw);
        assert_eq!(result.reason, GameOverReason::AltWin);
    }

    #[test]
    fn r850_win_game_wins_at_the_closing_check_with_won_by_effect() {
        let mut state = new_game("won-by-effect", None);
        run_settled(&mut state, &[win_game(json_as(json!({})))], P1);
        let result = state.result.expect("win_game wins");
        assert_eq!(result.winner, Winner::P1);
        assert_eq!(result.reason, GameOverReason::WonByEffect);
        assert_eq!(state.players.p1.won_by_effect, Some(true));
    }

    #[test]
    fn r850_no_condition_leaves_the_state_json_unchanged() {
        let mut state = new_game("alt-win-quiet", None);
        let before = serde_json::to_value(&state).expect("a state serializes");
        run_settled(&mut state, &[], P1);
        assert_eq!(before, serde_json::to_value(&state).expect("a state serializes"));
    }
}

mod r7053001_the_winning_card {
    use super::*;
    use jackioh_engine::replay::hash_state;
    use jackioh_engine::script::Effect;
    use jackioh_engine::testkit::golden::{events_text, hashed_state_text, view_texts};

    /// One hook run: its `self_`, its resumed script, its controller and its effects.
    type Run<'a> = (Option<&'a CardInstance>, Option<&'a str>, PlayerId, Vec<Effect>);

    /// Every run in order, then one settle and game-end check. Its events.
    fn runs(state: &mut GameState, runs: &[Run<'_>]) -> Vec<GameEvent> {
        let (mut events, mut rng) = events_and_rng(state);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            for (card, script, controller, effects) in runs {
                let mut ctx = make_context(
                    &mut sink,
                    *card,
                    HookOptions {
                        controller: Some(*controller),
                        ..Default::default()
                    },
                );
                ctx.def_id = script.map(str::to_string);
                apply_effects(effects, &mut ctx);
            }
            settle(&mut sink, SettleOptions::default());
        }
        state.rng_cursor = rng.cursor();
        events
    }

    /// The last `gameOver`'s `wonBy`.
    fn won_by(events: &[GameEvent]) -> Option<String> {
        events.iter().rev().find_map(|event| match event {
            GameEvent::GameOver { won_by, .. } => Some(won_by.clone()),
            _ => None,
        })?
    }

    fn win() -> Vec<Effect> {
        vec![win_game(json_as(json!({})))]
    }

    fn health_win(threshold: i32) -> Vec<Effect> {
        vec![alt_win(json_as(
            json!({ "condition": "health", "threshold": threshold }),
        ))]
    }

    #[test]
    fn r7053001_win_game_names_the_card_that_ran_it() {
        let mut state = new_game("r7053001-win-game", None);
        let card = put_at(&mut state, "fx-1", slot(P1, Row::Units, 1));
        let events = runs(&mut state, &[(Some(&card), None, P1, win())]);
        let result = state.result.expect("win_game wins");
        assert_eq!(
            (result.winner, result.reason),
            (Winner::P1, GameOverReason::WonByEffect)
        );
        assert_eq!(won_by(&events).as_deref(), Some("fx-1"));

        // "Its controller loses": the card is named though the other seat wins.
        let mut state = new_game("r7053001-lose-game", None);
        let card = put_at(&mut state, "fx-2", slot(P1, Row::Units, 1));
        let lose = vec![win_game(json_as(json!({ "player": "enemy" })))];
        let events = runs(&mut state, &[(Some(&card), None, P1, lose)]);
        assert_eq!(state.result.map(|result| result.winner), Some(Winner::P2));
        assert_eq!(won_by(&events).as_deref(), Some("fx-2"));
    }

    #[test]
    fn r7053001_alt_win_names_its_modifiers_card() {
        // fx-1's need is unmet, fx-2's met: the met modifier's card wins, not the first held.
        let mut state = new_game("r7053001-alt-win", None);
        let unmet = put_at(&mut state, "fx-1", slot(P1, Row::Units, 1));
        let met = put_at(&mut state, "fx-2", slot(P1, Row::Units, 2));
        runs(&mut state, &[(Some(&unmet), None, P1, health_win(100))]);
        assert!(state.result.is_none(), "an unmet condition wins nothing");
        let events = runs(&mut state, &[(Some(&met), None, P1, health_win(30))]);
        let result = state.result.expect("a met condition wins");
        assert_eq!(
            (result.winner, result.reason),
            (Winner::P1, GameOverReason::AltWin)
        );
        assert_eq!(won_by(&events).as_deref(), Some("fx-2"));
    }

    #[test]
    fn r7053001_flee_names_its_card() {
        let mut state = new_game("r7053001-flee", None);
        let card = put_at(&mut state, "fx-3", slot(P2, Row::Units, 1));
        let events = runs(
            &mut state,
            &[(Some(&card), None, P2, vec![flee(json_as(json!({})))])],
        );
        let result = state.result.expect("a flight wins");
        assert_eq!((result.winner, result.reason), (Winner::P2, GameOverReason::Fled));
        assert_eq!(won_by(&events).as_deref(), Some("fx-3"));
    }

    #[test]
    fn r7053001_a_resumed_win_names_its_script() {
        // No instance left (a delayed step, a death watch): the resumed script (R127).
        let mut state = new_game("r7053001-resumed", None);
        let events = runs(&mut state, &[(None, Some("fx-4"), P1, win())]);
        assert_eq!(won_by(&events).as_deref(), Some("fx-4"));

        // A watched card as `self_`: still the script that ran, not the card it watches.
        let mut state = new_game("r7053001-watched", None);
        let watched = put_at(&mut state, "fx-1", slot(P2, Row::Units, 1));
        let events = runs(&mut state, &[(Some(&watched), Some("fx-4"), P1, win())]);
        assert_eq!(won_by(&events).as_deref(), Some("fx-4"));
    }

    #[test]
    fn r7053001_two_holders_draw_naming_no_card() {
        let mut state = new_game("r7053001-draw", None);
        let mine = put_at(&mut state, "fx-1", slot(P1, Row::Units, 1));
        let theirs = put_at(&mut state, "fx-2", slot(P2, Row::Units, 1));
        let events = runs(
            &mut state,
            &[
                (Some(&mine), None, P1, health_win(30)),
                (Some(&theirs), None, P2, win()),
            ],
        );
        let result = state.result.expect("two winners draw");
        assert_eq!(result.winner, Winner::Draw);
        assert_eq!(won_by(&events), None);
        assert_eq!(state.win_cards.len(), 2, "both claims were recorded");
    }

    #[test]
    fn r7053001_a_hero_at_0_loses_first_naming_no_card() {
        let mut state = new_game("r7053001-loss-first", None);
        state.players.p1.hero.health = 0;
        let card = put_at(&mut state, "fx-1", slot(P1, Row::Units, 1));
        let events = runs(&mut state, &[(Some(&card), None, P1, win())]);
        let result = state.result.expect("a hero at 0 ends the game");
        assert_eq!(
            (result.winner, result.reason),
            (Winner::P2, GameOverReason::HeroDeath)
        );
        assert_eq!(won_by(&events), None);
    }

    #[test]
    fn r7053001_the_record_moves_no_hash_or_golden_text() {
        let mut state = new_game("r7053001-unhashed", None);
        let card = put_at(&mut state, "fx-1", slot(P1, Row::Units, 1));
        let events = runs(&mut state, &[(Some(&card), None, P1, win())]);
        assert!(!state.win_cards.is_empty());
        let mut bare = state.clone();
        bare.win_cards.clear();
        assert_eq!(hash_state(&state), hash_state(&bare));
        assert_eq!(hashed_state_text(&state), hashed_state_text(&bare));
        assert_eq!(view_texts(&state), view_texts(&bare));
        let stripped: Vec<GameEvent> = events
            .iter()
            .map(|event| match event {
                GameEvent::GameOver { winner, reason, .. } => GameEvent::GameOver {
                    winner: *winner,
                    reason: *reason,
                    won_by: None,
                },
                other => other.clone(),
            })
            .collect();
        assert_ne!(stripped, events, "the event named a card");
        assert_eq!(events_text(&events), events_text(&stripped));
    }
}
