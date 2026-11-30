//! R5353000 (issue #5353): the AI counts the plays the opponent's coming turn loses to Locks on its empty
//! unit zones (`locked_unit_plays`, in `coming_refreshes`), so it casts Meditative #98 Showdown against a
//! full hand and an open board, holds it against an empty hand, and never prices its own side's Locks.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, close, is_legal, register_cards, scenario};

const SHOWDOWN: &str = "meditative-098";

/// A (1) 4/4 with no text.
const VANILLA: &str = "core-008";

const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];

/// The player's six cards (#5246).
const SIX: [&str; 6] = [
    "core-019", "core-019", "core-008", "core-011", "core-020", "core-008",
];

/// No 1-cost card: a Trade is free (R1838000), so a drawn 1-drop must not decide the spot.
const LIB: [&str; 3] = ["core-019", "core-020", "core-019"];

/// The evaluation with the Lock term off and every other weight `AI_EVAL`'s.
const OFF: EvalWeights = EvalWeights {
    enemy_zone_lock: 0.0,
    ..AI_EVAL
};

/// `n` copies of a (1) Spell, a hand the evaluation reads by its size alone.
fn hand(n: usize) -> Value {
    json!(vec!["core-005"; n])
}

fn board(p1: Value, p2: Value) -> GameState {
    register_cards();
    scenario(json!({ "seed": "r5353000", "active": AI, "turn": 9, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn locked(state: &GameState, player: PlayerId, lanes: &[i32]) -> GameState {
    let mut out = state.clone();
    for &lane in lanes {
        lock_zone(
            &mut out,
            ZoneSlot {
                player,
                row: Row::Units,
                lane,
            },
        );
    }
    out
}

fn eval(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    evaluate(state, seat, NextSwing::Enemy, w)
}

/// The price of one lost play.
fn lost_play() -> f64 {
    AI_EVAL.enemy_zone_lock * AI_EVAL.next_turn_mana
}

/// Each side holds a hand, the board is empty and nothing is Locked.
fn plain() -> GameState {
    board(
        json!({ "hand": hand(2), "library": DECK }),
        json!({ "hand": hand(3), "library": DECK }),
    )
}

/// The AI's turn after it cast Showdown on lane 2 from 1 crystal, against `n` cards. Its unit in lane 1 can
/// still attack, so the turn does not end by itself (§2.5) and the player draws nothing yet.
fn after_showdown(n: usize) -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r5353000",
        "active": AI,
        "turn": 9,
        "p1": {
            "hand": [{ "def": SHOWDOWN, "radiant": false }],
            "field": [{ "def": VANILLA, "lane": 1 }],
            "mana": 1,
            "library": LIB,
        },
        "p2": { "hand": hand(n), "library": DECK },
    }));
    s.play(SHOWDOWN, json!({ "modes": ["lane-2"] }));
    let state = s.state().clone();
    assert_eq!(state.active, AI, "the AI's turn goes on");
    assert_eq!(state.players[HUMAN].hand.len(), n);
    state
}

#[test]
fn r5353000_no_lock_loses_no_play() {
    let b = board(
        json!({ "hand": hand(1), "library": DECK }),
        json!({ "hand": hand(3), "library": DECK }),
    );
    assert_eq!(locked_unit_plays(&b, HUMAN), 0);
    assert_eq!(locked_unit_plays(&b, AI), 0);
}

#[test]
fn r5353000_a_lock_on_an_occupied_zone_loses_no_play() {
    let b = board(
        json!({ "hand": hand(1), "library": DECK }),
        json!({
            "hand": hand(3),
            "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
            "library": DECK,
        }),
    );
    assert_eq!(
        locked_unit_plays(&locked(&b, HUMAN, &[1, 2]), HUMAN),
        0,
        "only the occupied zones are Locked"
    );
    // Room in lanes 3, 4 and 5, open in lane 5 alone: two plays expected, one lost.
    assert_eq!(locked_unit_plays(&locked(&b, HUMAN, &[1, 2, 3, 4]), HUMAN), 1);
}

#[test]
fn r5353000_a_single_lock_counts_only_when_room_runs_short() {
    let crowded = |cards: usize| {
        let b = board(
            json!({ "hand": hand(1), "library": DECK }),
            json!({
                "hand": hand(cards),
                "field": [
                    { "def": VANILLA, "lane": 1 },
                    { "def": VANILLA, "lane": 2 },
                    { "def": VANILLA, "lane": 3 },
                ],
                "library": DECK,
            }),
        );
        locked(&b, HUMAN, &[4])
    };
    // Room in lanes 4 and 5, open in lane 5 alone.
    assert_eq!(
        locked_unit_plays(&crowded(3), HUMAN),
        1,
        "two plays expected, one zone open"
    );
    assert_eq!(
        locked_unit_plays(&crowded(1), HUMAN),
        0,
        "one play expected, one zone open"
    );
    let roomy = locked(
        &board(
            json!({ "hand": hand(1), "library": DECK }),
            json!({ "hand": hand(3), "field": [{ "def": VANILLA, "lane": 1 }], "library": DECK }),
        ),
        HUMAN,
        &[4],
    );
    assert_eq!(
        locked_unit_plays(&roomy, HUMAN),
        0,
        "three zones stay open for two plays"
    );
}

#[test]
fn r5353000_the_holes_lane_is_no_room() {
    let b = board(
        json!({ "hand": hand(1), "library": DECK }),
        json!({ "hand": hand(3), "library": DECK }),
    );
    let mut l = locked(&b, HUMAN, &[1, 2, 3]);
    assert_eq!(
        locked_unit_plays(&l, HUMAN),
        0,
        "lanes 4 and 5 open for two plays"
    );
    // R3554000: no play enters the hole, so lane 4 is the one zone open.
    l.black_hole = Some(BlackHole::new(5, None));
    assert_eq!(locked_unit_plays(&l, HUMAN), 1);
}

#[test]
fn r5353000_showdowns_locks_lose_one_play_against_two_or_more_cards() {
    for n in [2, 3, 6] {
        let state = after_showdown(n);
        assert_eq!(locked_unit_plays(&state, HUMAN), 1, "against {n} cards");
    }
}

#[test]
fn r5353000_showdowns_locks_lose_no_play_against_one_card() {
    assert_eq!(locked_unit_plays(&after_showdown(1), HUMAN), 0);
}

#[test]
fn r5353000_the_helper_reads_only_what_redact_keeps() {
    let state = after_showdown(3);
    assert_eq!(
        locked_unit_plays(&redact(&state, AI), HUMAN),
        locked_unit_plays(&state, HUMAN)
    );
}

#[test]
fn r5353000_enemy_locks_evaluate_higher_by_the_priced_plays() {
    let plain = plain();
    let l = locked(&plain, HUMAN, &[1, 3, 4, 5]);
    assert_eq!(locked_unit_plays(&l, HUMAN), 1);
    close(eval(&l, AI, &AI_EVAL) - eval(&plain, AI, &AI_EVAL), lost_play());
    close(
        coming_mana(&l, AI, &AI_EVAL) - coming_mana(&plain, AI, &AI_EVAL),
        lost_play(),
    );
    assert_eq!(
        eval(&l, HUMAN, &AI_EVAL),
        eval(&plain, HUMAN, &AI_EVAL),
        "the seat's own Locks are not priced"
    );
}

#[test]
fn r5353000_own_side_locks_are_not_priced() {
    let plain = plain();
    let own = locked(&plain, AI, &[1, 3, 4, 5]);
    assert_eq!(eval(&own, AI, &AI_EVAL), eval(&plain, AI, &AI_EVAL));
    close(
        eval(&own, HUMAN, &AI_EVAL) - eval(&plain, HUMAN, &AI_EVAL),
        lost_play(),
    );
}

#[test]
fn r5353000_unpriced_boards_evaluate_as_before() {
    let plain = plain();
    let occupied = locked(
        &board(
            json!({ "hand": hand(2), "library": DECK }),
            json!({
                "hand": hand(3),
                "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                "library": DECK,
            }),
        ),
        HUMAN,
        &[1, 2],
    );
    for b in [&plain, &occupied] {
        assert_eq!(eval(b, AI, &AI_EVAL), eval(b, AI, &OFF));
        assert_eq!(eval(b, HUMAN, &AI_EVAL), eval(b, HUMAN, &OFF));
    }
    let l = locked(&plain, HUMAN, &[1, 3, 4, 5]);
    assert_eq!(eval(&l, AI, &GREEDY_EVAL), eval(&plain, AI, &GREEDY_EVAL));
}

#[test]
fn r5353000_an_opponent_turn_under_way_is_not_priced() {
    register_cards();
    let b = scenario(json!({
        "seed": "r5353000",
        "active": HUMAN,
        "turn": 9,
        "p1": { "hand": hand(2), "library": DECK },
        "p2": { "hand": hand(3), "library": DECK },
    }))
    .state()
    .clone();
    let l = locked(&b, HUMAN, &[1, 3, 4, 5]);
    assert_eq!(l.players[HUMAN].turn_log.cards_played, 0);
    close(eval(&l, AI, &AI_EVAL) - eval(&l, AI, &OFF), lost_play());
    let mut under_way = l.clone();
    under_way.players[HUMAN].turn_log.cards_played = 1;
    assert_eq!(eval(&under_way, AI, &AI_EVAL), eval(&under_way, AI, &OFF));
}

/// The decisions of the AI's turn from `s` at both budgets on two seeds, each checked legal, none a
/// fallback and no simulation panicking; `played` is told whether any decision played `card`.
fn each_turn(s: &Scenario, card: &str, played: impl Fn(bool, &str)) {
    for budget in [AI_GATE_BUDGET, AI_BUDGET] {
        for seed in ["assault-a", "assault-b"] {
            let turn = play_ai_turn(s.state(), AI, &mut ai_options(seed, budget));
            let mut state = s.state().clone();
            for (decision, action) in turn.decisions.iter().zip(&turn.actions) {
                assert!(is_legal(&state, AI, &decision.action), "an illegal decision");
                assert_ne!(decision.reason, DecisionReason::Fallback, "a fallback");
                assert_eq!(decision.stats.sim_panics, 0, "a simulation panicked");
                state = super::support::act(&state, AI, &action.body);
            }
            let any = turn.decisions.iter().any(|decision| {
                matches!(&decision.action,
                    ActionBody::Play { instance_id, .. } if *instance_id == card)
            });
            played(any, &format!("{budget:?} on {seed}"));
        }
    }
}

fn clear_spot(p1: Value, p2: Value) -> Scenario {
    register_cards();
    scenario(json!({ "seed": "r5353000-clear-spot", "active": AI, "turn": 9, "p1": p1, "p2": p2 }))
}

#[test]
fn r5353000_the_ai_casts_showdown_against_a_full_hand_and_an_open_board() {
    let s = clear_spot(
        json!({ "hand": [{ "def": SHOWDOWN, "radiant": false }], "mana": 1, "library": LIB }),
        json!({ "hand": SIX, "library": DECK }),
    );
    let card = s.card(SHOWDOWN).id.clone();
    each_turn(&s, &card, |played, at| {
        assert!(played, "Showdown is not cast against six cards at {at}");
    });
}

#[test]
fn r5353000_the_ai_holds_showdown_against_an_empty_hand() {
    let s = clear_spot(
        json!({ "hand": [{ "def": SHOWDOWN, "radiant": false }], "mana": 1, "library": LIB }),
        json!({ "hand": [], "library": DECK }),
    );
    let card = s.card(SHOWDOWN).id.clone();
    each_turn(&s, &card, |played, at| {
        assert!(!played, "Showdown is cast against an empty hand at {at}");
    });
}

#[test]
fn r5353000_showdown_yields_to_a_one_mana_four_four() {
    let s = clear_spot(
        json!({ "hand": [{ "def": SHOWDOWN, "radiant": false }, VANILLA], "mana": 1, "library": LIB }),
        json!({ "hand": SIX, "library": DECK }),
    );
    let card = s.card(VANILLA).id.clone();
    each_turn(&s, &card, |played, at| {
        assert!(played, "core-008 is not played over Showdown at {at}");
    });
}
