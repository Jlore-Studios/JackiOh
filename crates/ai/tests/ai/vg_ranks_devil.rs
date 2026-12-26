//! #7999: VG #190 Deal with the Devil's Payday Loan upkeep priced (R7999000), and VG #211 Unbalanced
//! 5-Stack's end of turn read as a turn hook (R7999001).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const DEVIL: &str = "vainglorious-190";
const PAYDAY_LOAN: &str = "Payday Loan";
const STACK: &str = "vainglorious-211";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];
/// With both boards empty, `expected_turns_left` is what the turn cap (`TURN_CAP_PLAYER_TURNS`, 60) leaves:
/// 21 turns at turn 17, 4 at turn 51. The AI has started 9 and 26 turns, its count at `MAX_MANA` both.
const LONG_GAME_TURN: i32 = 17;
const CLOSING_TURN: i32 = 51;

const UNREAD: EvalWeights = EvalWeights {
    max_mana_upkeep: 0.0,
    ..AI_EVAL
};

/// The AI at `turn`, its maximum its crystal count's, with `p1` and an empty enemy board, so no threat
/// shortens `expected_turns_left`.
fn scene(seed: &str, turn: i32, p1: Value) -> Scenario {
    register_cards();
    let mut p1 = p1;
    p1["library"] = json!(LIBRARY);
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": turn,
        "p1": p1,
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }));
    for player in [PlayerId::P1, PlayerId::P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    let side = &mut s.state_mut().players[AI];
    side.mana.max = jackioh_engine::mana::max_mana_for(side);
    side.mana.current = side.mana.max;
    s
}

fn read_adds(state: &GameState, seat: PlayerId) -> f64 {
    evaluate(state, seat, NextSwing::Enemy, &AI_EVAL) - evaluate(state, seat, NextSwing::Enemy, &UNREAD)
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-9, "{what}: {got}, want {want}");
}

fn decided(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts")
}

/// The deals the AI's line declares on Deal with the Devil.
fn deals(decision: &Decision) -> Vec<String> {
    decision
        .line
        .iter()
        .filter_map(|action| match action {
            ActionBody::Play {
                modes: Some(modes), ..
            } => Some(modes.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

mod r7999000_payday_loan_upkeep_counts_against_a_late_max {
    use super::*;

    fn loaned(seed: &str, turn: i32, radiant: bool) -> GameState {
        let mut s = scene(
            seed,
            turn,
            json!({ "hand": [{ "def": DEVIL, "radiant": radiant }, VANILLA] }),
        );
        s.play(DEVIL, json!({ "modes": [PAYDAY_LOAN] }));
        s.state().clone()
    }

    /// The upkeep is paid once by the first refresh ahead, as it is the AI's turn, and the count stays at 5.
    /// Four refreshes ahead: after the base set to 8 the maximum is 7, 6, 5, 4 (+2), after the Radiant set to
    /// 10 it is 9, 8, 7, 6 (+10). Twenty-one ahead: the base's 7 down to 0 by the eighth, then 0 (−77), the
    /// Radiant's 9 down to 0 by the tenth (−60).
    #[test]
    fn r7999000_the_held_upkeep_is_its_maxima_against_the_count_alone() {
        for (turn, radiant, turns, crystals) in [
            (CLOSING_TURN, false, 4, 2.0),
            (CLOSING_TURN, true, 4, 10.0),
            (LONG_GAME_TURN, false, 21, -77.0),
            (LONG_GAME_TURN, true, 21, -60.0),
        ] {
            let state = loaned("r7999000-read", turn, radiant);
            assert_eq!(expected_turns_left(&state), turns, "turn {turn}");
            let what = format!("turn {turn}, radiant {radiant}");
            close(
                read_adds(&state, AI),
                crystals * AI_EVAL.max_mana_upkeep,
                &format!("the AI's, {what}"),
            );
            close(
                read_adds(&state, HUMAN),
                -crystals * AI_EVAL.max_mana_upkeep,
                &format!("the opponent's, {what}"),
            );
        }
    }

    /// Once the upkeep has drained the base loan's holder to the floor (count 5, `perm_mod` at −5 or
    /// below), the engine's maximum is 0 now and at every refresh ahead, whatever `perm_mod` holds or a
    /// later `changeMaxMana` +1 moves it to: 5 crystals a turn below the count alone over 21 turns (−105).
    /// The maximum less `perm_mod` would read the count as 6 at −6 and 10 at −10, and price the gap. With 7
    /// crystals moved away (count 2) the count alone gives 3, 4, then 5 for the other 19 refreshes (−102), where
    /// the maximum less `perm_mod` would read a count of 4 or more from the first.
    #[test]
    fn r7999000_a_drained_holder_reads_its_floor_not_its_offset() {
        let state = loaned("r7999000-drained", LONG_GAME_TURN, false);
        for (moved, perm_mod, crystals) in [
            (None, -5, -105.0),
            (None, -6, -105.0),
            (None, -7, -105.0),
            (None, -10, -105.0),
            (Some(-7), -5, -102.0),
            (Some(-7), -7, -102.0),
        ] {
            let mut drained = state.clone();
            let side = &mut drained.players[AI];
            side.mana_crystals = moved;
            side.mana.perm_mod = perm_mod;
            side.mana.max = jackioh_engine::mana::max_mana_for(side);
            side.mana.current = side.mana.max;
            let what = format!("moved {moved:?}, perm_mod {perm_mod}");
            assert_eq!(drained.players[AI].mana.max, 0, "{what}: drained");
            assert_eq!(expected_turns_left(&drained), 21);
            close(read_adds(&drained, AI), crystals * AI_EVAL.max_mana_upkeep, &what);
        }
    }

    #[test]
    fn r7999000_a_seat_holding_the_upkeep_is_worth_less_than_the_same_seat_without_it() {
        let state = loaned("r7999000-without", LONG_GAME_TURN, false);
        let mut without = state.clone();
        without.players[AI]
            .mods
            .retain(|held| !matches!(held.kind, ModifierKind::MaxManaUpkeep { .. }));
        assert!(
            without.players[AI].mods.len() < state.players[AI].mods.len(),
            "the loan's upkeep was held"
        );
        assert!(
            evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL)
                < evaluate(&without, AI, NextSwing::Enemy, &AI_EVAL)
        );
        assert_eq!(
            evaluate(&state, AI, NextSwing::Enemy, &GREEDY_EVAL),
            evaluate(&without, AI, NextSwing::Enemy, &GREEDY_EVAL),
            "the greedy baseline reads no upkeep"
        );
    }

    /// In a long game the loan's drain outweighs its burst (−77 and −60 above), so the AI declares another
    /// deal. As a game closes the read prices the loan above nothing (+2 and +10 above), but a Blob or a
    /// board made Radiant still outscores it there, so no scene pins the AI declaring it.
    #[test]
    fn r7999000_the_ai_never_takes_the_loan_in_a_long_game() {
        for radiant in [false, true] {
            let hand = json!({ "hand": [{ "def": DEVIL, "radiant": radiant }, VANILLA], "field": [VANILLA] });
            let long = decided(
                scene("r7999000-long", LONG_GAME_TURN, hand).state(),
                "r7999000-long",
            );
            let declared = deals(&long);
            assert!(
                !declared.is_empty() && !declared.iter().any(|deal| deal == PAYDAY_LOAN),
                "radiant {radiant}: {:?}",
                long.line
            );
        }
    }
}

mod r7999001_unbalanced_five_stack_is_played_where_its_buffs_pay {
    use super::*;

    #[test]
    fn r7999001_the_ai_casts_the_five_stack_onto_a_board_of_units() {
        assert!(!AI_SEARCH.turn_scorer_def_ids.contains(&STACK));
        for radiant in [false, true] {
            let s = scene(
                "r7999001-stack",
                LONG_GAME_TURN,
                json!({
                    "hand": [{ "def": STACK, "radiant": radiant }, VANILLA],
                    "field": [VANILLA, VANILLA, VANILLA],
                }),
            );
            let stack = s.state().players[AI]
                .hand
                .iter()
                .find(|card| card.def_id == STACK)
                .map(|card| card.id.clone())
                .expect("in hand");
            let decision = decided(s.state(), "r7999001-stack");
            assert!(
                decision.line.iter().any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == stack)
                ),
                "radiant {radiant}: {:?}",
                decision.line
            );
        }
    }
}
