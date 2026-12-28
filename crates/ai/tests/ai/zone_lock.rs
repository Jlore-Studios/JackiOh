//! R5353000 (issue #5353): the AI counts the plays the opponent's coming turn loses to Locks on its empty
//! unit zones (`locked_unit_plays`, in `coming_refreshes`), so it casts Meditative #98 Showdown against a
//! full hand and an open board, holds it against an empty hand, and never prices its own side's Locks.
//! R9571000 (issue #9571): a Lock on the opponent's unit zones that no card lifts also counts for the turns
//! still to come (`lasting_locks`, in `material`), so it uses C+ #34 Memory Leak's free Lock from the start.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, close, is_legal, register_cards, scenario};

const SHOWDOWN: &str = "meditative-098";

const VANILLA: &str = "core-008";

const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];

const SIX: [&str; 6] = [
    "core-019", "core-019", "core-008", "core-011", "core-020", "core-008",
];

/// No 1-cost card: a Trade is free (R1838000).
const LIB: [&str; 3] = ["core-019", "core-020", "core-019"];

/// The coming turn's term alone: R5353000's prices with R9571000's lasting term off.
const COMING: EvalWeights = EvalWeights {
    enemy_lasting_lock: 0.0,
    ..AI_EVAL
};

const OFF: EvalWeights = EvalWeights {
    enemy_zone_lock: 0.0,
    ..COMING
};

const LEAK: &str = "classicplus-034";

const ENTRENCH: &str = "vainglorious-126";

const SIGIL: &str = "puzzlebox-010";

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

fn lost_play() -> f64 {
    AI_EVAL.enemy_zone_lock * AI_EVAL.next_turn_mana
}

fn plain() -> GameState {
    board(
        json!({ "hand": hand(2), "library": DECK }),
        json!({ "hand": hand(3), "library": DECK }),
    )
}

/// The AI's turn after it cast Showdown on lane 2 from 1 crystal, against `n` cards. Its unit in lane 1 can
/// still attack, so the turn does not end by itself (§2.5).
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
    close(eval(&l, AI, &COMING) - eval(&plain, AI, &COMING), lost_play());
    close(
        coming_mana(&l, AI, &COMING) - coming_mana(&plain, AI, &COMING),
        lost_play(),
    );
    assert_eq!(
        eval(&l, HUMAN, &COMING),
        eval(&plain, HUMAN, &COMING),
        "the seat's own Locks are not priced"
    );
}

#[test]
fn r5353000_own_side_locks_are_not_priced() {
    let plain = plain();
    let own = locked(&plain, AI, &[1, 3, 4, 5]);
    assert_eq!(eval(&own, AI, &COMING), eval(&plain, AI, &COMING));
    close(
        eval(&own, HUMAN, &COMING) - eval(&plain, HUMAN, &COMING),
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
        assert_eq!(eval(b, AI, &COMING), eval(b, AI, &OFF));
        assert_eq!(eval(b, HUMAN, &COMING), eval(b, HUMAN, &OFF));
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
    close(eval(&l, AI, &COMING) - eval(&l, AI, &OFF), lost_play());
    let mut under_way = l.clone();
    under_way.players[HUMAN].turn_log.cards_played = 1;
    assert_eq!(eval(&under_way, AI, &COMING), eval(&under_way, AI, &OFF));
}

/// The decisions of the AI's turn from `s` at both budgets on two seeds, each checked legal, none a fallback
/// and no simulation panicking; `played` is told whether any decision played `card`.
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

fn over(turns: i32) -> Prices {
    Prices {
        stay_turns: Some(turns),
        ..Prices::default()
    }
}

/// What the lasting term adds to `seat`'s score.
fn lasting(state: &GameState, seat: PlayerId, prices: &Prices) -> f64 {
    let at = |w: &EvalWeights| evaluate_priced(state, seat, NextSwing::Enemy, w, prices);
    at(&AI_EVAL) - at(&COMING)
}

/// A whole row's Locks over one turn.
fn whole_row() -> f64 {
    AI_EVAL.enemy_lasting_lock * AI_EVAL.next_turn_mana
}

fn same_with_the_term_off(state: &GameState, what: &str) {
    for seat in [AI, HUMAN] {
        for prices in [&over(1), &over(6)] {
            let at = |w: &EvalWeights| evaluate_priced(state, seat, NextSwing::Enemy, w, prices);
            assert_eq!(at(&AI_EVAL), at(&COMING), "{what}, from {seat:?}");
        }
    }
}

fn units(n: i32) -> Value {
    json!(
        (1..=n)
            .map(|lane| json!({ "def": VANILLA, "lane": lane }))
            .collect::<Vec<_>>()
    )
}

/// The AI's turn with a Memory Leak that may Lock, and a 4/4 it can also pay for.
fn leak_board(radiant: bool, p2: Value) -> Scenario {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r9571000",
        "active": AI,
        "turn": 9,
        "p1": {
            "hand": [VANILLA],
            "backrow": [{ "def": LEAK, "lane": 1, "radiant": radiant }],
            "mana": 1,
            "library": LIB,
        },
        "p2": p2,
    }));
    if !radiant {
        s.card_mut(LEAK)
            .memory
            .insert("mode".to_string(), json!("endOfTurn"));
    }
    assert!(!s.activations_of(LEAK).is_empty(), "its Activate is legal");
    s
}

/// The zones Memory Leak's Activate picked in the AI's turn from `s`, one list a budget and seed.
fn leak_picks(s: &Scenario) -> Vec<(String, Vec<Selection>)> {
    let leak = s.card(LEAK).id.clone();
    let mut out = Vec::new();
    for budget in [AI_GATE_BUDGET, AI_BUDGET] {
        for seed in ["lock-a", "lock-b", "lock-c", "lock-d"] {
            let turn = play_ai_turn(s.state(), AI, &mut ai_options(seed, budget));
            let mut picks = Vec::new();
            for decision in &turn.decisions {
                assert_ne!(decision.reason, DecisionReason::Fallback, "a fallback");
                assert_eq!(decision.stats.sim_panics, 0, "a simulation panicked");
                match &decision.action {
                    ActionBody::Activate {
                        instance_id, targets, ..
                    }
                    | ActionBody::ActivatePower { instance_id, targets }
                        if *instance_id == leak =>
                    {
                        picks.extend(targets.clone().unwrap_or_default());
                    }
                    _ => {}
                }
            }
            out.push((format!("{budget:?} on {seed}"), picks));
        }
    }
    out
}

#[test]
fn r9571000_the_ai_uses_memory_leaks_lock_on_an_open_board() {
    for radiant in [false, true] {
        for n in 0..=2 {
            for cards in [1, 3, 5] {
                let s = leak_board(
                    radiant,
                    json!({ "hand": hand(cards), "field": units(n), "library": DECK }),
                );
                for (at, picks) in leak_picks(&s) {
                    assert_eq!(
                        picks.len(),
                        1,
                        "radiant {radiant}, {n} enemy Units, {cards} cards, {at}"
                    );
                }
            }
        }
    }
}

#[test]
fn r9571000_the_lock_aims_at_an_empty_enemy_unit_zone() {
    let trap = json!([{ "def": "core-018", "lane": 1 }, { "def": "core-018", "lane": 2 }]);
    let boards = [(0, json!([])), (1, json!([])), (2, json!([])), (1, trap)];
    for (n, backrow) in boards {
        let s = leak_board(
            true,
            json!({ "hand": hand(3), "field": units(n), "backrow": backrow, "library": DECK }),
        );
        for (at, picks) in leak_picks(&s) {
            assert!(
                matches!(picks.as_slice(), [Selection::Zone { player: HUMAN, row: Row::Units, lane }] if *lane > n),
                "{n} enemy Units, {at}: {picks:?}"
            );
        }
    }
}

#[test]
fn r9571000_a_one_mana_four_four_is_played_over_sigil_stone() {
    let s = clear_spot(
        json!({ "hand": [{ "def": SIGIL, "radiant": false }, VANILLA], "mana": 1, "library": LIB }),
        json!({ "hand": SIX, "library": DECK }),
    );
    let card = s.card(VANILLA).id.clone();
    each_turn(&s, &card, |played, at| {
        assert!(played, "core-008 is not played over Sigil Stone at {at}");
    });
}

#[test]
fn r9571000_each_lasting_lock_counts_more_than_the_one_before() {
    let plain = plain();
    let lanes = [3, 1, 5, 2, 4];
    let worth: Vec<f64> = (0..=lanes.len())
        .map(|n| lasting(&locked(&plain, HUMAN, &lanes[..n]), AI, &over(1)))
        .collect();
    let steps: Vec<f64> = worth.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(worth[0], 0.0);
    assert!(steps[0] > 0.0, "{steps:?}");
    assert!(steps.windows(2).all(|pair| pair[1] > pair[0] + 1e-9), "{steps:?}");
    close(worth[5], whole_row());
    close(worth[1], whole_row() / 15.0);
}

#[test]
fn r9571000_a_lock_on_a_filled_zone_counts_less_than_on_an_empty_one() {
    let mut b = board(
        json!({ "hand": hand(2), "library": DECK }),
        json!({ "hand": hand(3), "field": units(1), "library": DECK }),
    );
    let filled = lasting(&locked(&b, HUMAN, &[1]), AI, &over(1));
    let empty = lasting(&locked(&b, HUMAN, &[2]), AI, &over(1));
    assert!(filled > 0.0 && filled < empty, "{filled} against {empty}");
    // R3554000: nothing enters the hole's lane, Locked or not.
    b.black_hole = Some(BlackHole::new(5, None));
    same_with_the_term_off(&locked(&b, HUMAN, &[5]), "a Lock in the hole");
    // R3554002: nor the void.
    b.black_hole = None;
    b.slashed_lane = Some(3);
    same_with_the_term_off(&locked(&b, HUMAN, &[3]), "a Lock in the void");
}

#[test]
fn r9571000_a_longer_stay_counts_more_turns() {
    let l = locked(&plain(), HUMAN, &[1, 2, 3, 4, 5]);
    let share = AI_EVAL.stay_turn_share;
    close(lasting(&l, AI, &over(1)), whole_row());
    close(
        lasting(&l, AI, &over(4)),
        whole_row() * (1.0 + share + share.powi(2) + share.powi(3)),
    );
    close(lasting(&l, AI, Prices::NONE), whole_row());
}

/// The state after `caster` played Showdown on lane 2, its own and the other side's `before` lanes Locked.
fn showdown_by(caster: PlayerId, before: &[i32]) -> GameState {
    register_cards();
    let side = |player: PlayerId| {
        let mine = player == caster;
        json!({
            "hand": if mine { json!([{ "def": SHOWDOWN, "radiant": false }, "core-005"]) } else { hand(3) },
            "mana": 1,
            "library": LIB,
        })
    };
    let mut s = scenario(json!({
        "seed": "r9571000", "active": caster, "turn": 9, "p1": side(AI), "p2": side(HUMAN),
    }));
    for player in [AI, HUMAN] {
        *s.state_mut() = locked(s.state(), player, before);
    }
    s.play(SHOWDOWN, json!({ "modes": ["lane-2"] }));
    let state = s.state().clone();
    for player in [AI, HUMAN] {
        assert_eq!(state.players[player].locks.units, [true, false, true, true, true]);
    }
    assert_eq!(state.delayed.len(), 1, "its Locks lift later");
    state
}

#[test]
fn r9571000_showdowns_locks_score_nothing_from_the_lasting_term() {
    for caster in [AI, HUMAN] {
        let state = showdown_by(caster, &[]);
        same_with_the_term_off(&state, &format!("Showdown by {caster:?}"));
        // R945: a zone Locked before it stays Locked after it.
        let before = showdown_by(caster, &[4]);
        for seat in [AI, HUMAN] {
            close(lasting(&before, seat, &over(1)), whole_row() / 15.0);
        }
    }
}

#[test]
fn r9571000_entrenchs_locks_score_nothing_from_the_lasting_term() {
    let entrenched = |before: &[i32]| {
        register_cards();
        let mut s = scenario(json!({
            "seed": "r9571000",
            "active": HUMAN,
            "turn": 9,
            "p1": { "hand": hand(2), "library": DECK },
            "p2": { "hand": [{ "def": ENTRENCH, "radiant": false }, "core-005"], "mana": 6, "library": DECK },
        }));
        *s.state_mut() = locked(s.state(), HUMAN, before);
        s.play(ENTRENCH, json!({ "zone": 1 }));
        assert_eq!(s.state().players[HUMAN].locks.units, [true; 5]);
        s
    };
    let mut s = entrenched(&[]);
    same_with_the_term_off(s.state(), "Entrench");
    // R102: fused with another Field Spell it keeps the lanes under its ingredient's own key.
    s.fuse_in(ENTRENCH, "core-006");
    let keyed = format!("{AI_ENTRENCH_LOCKED_KEY}@");
    assert!(
        s.state().players[HUMAN]
            .backrow
            .iter()
            .flatten()
            .any(|card| card.memory.keys().any(|key| key.starts_with(&keyed))),
        "the fused card keeps the lanes under its ingredient's key"
    );
    same_with_the_term_off(s.state(), "a fused Entrench");
    close(
        lasting(entrenched(&[3]).state(), AI, &over(1)),
        whole_row() / 15.0,
    );
}

#[test]
fn r9571000_the_lasting_term_is_no_part_of_coming_mana() {
    let l = locked(&plain(), HUMAN, &[1, 3, 4, 5]);
    assert!(lasting(&l, AI, &over(1)) > 0.0);
    assert_eq!(coming_mana(&l, AI, &AI_EVAL), coming_mana(&l, AI, &COMING));
}

#[test]
fn r9571000_own_locks_no_lock_and_greedy_score_as_before() {
    let plain = plain();
    same_with_the_term_off(&plain, "no Lock");
    let mut backrow = plain.clone();
    for lane in 1..=5 {
        lock_zone(
            &mut backrow,
            ZoneSlot {
                player: HUMAN,
                row: Row::Backrow,
                lane,
            },
        );
    }
    same_with_the_term_off(&backrow, "backrow Locks");
    let own = locked(&plain, AI, &[1, 2, 3, 4, 5]);
    assert_eq!(eval(&own, AI, &AI_EVAL), eval(&plain, AI, &AI_EVAL));
    let enemy = locked(&plain, HUMAN, &[1, 2, 3, 4, 5]);
    assert_eq!(eval(&enemy, AI, &GREEDY_EVAL), eval(&plain, AI, &GREEDY_EVAL));
}

#[test]
fn r9571000_the_term_reads_only_what_redact_keeps() {
    let mut leak = leak_board(true, json!({ "hand": hand(3), "library": DECK }));
    leak.activate(
        LEAK,
        json!({ "targets": [{ "pick": "zone", "player": HUMAN, "row": "units", "lane": 3 }] }),
    );
    assert!(lasting_locks(leak.state(), HUMAN) > 0.0);
    for state in [
        leak.state().clone(),
        showdown_by(HUMAN, &[4]),
        showdown_by(AI, &[]),
    ] {
        assert_eq!(
            lasting_locks(&redact(&state, AI), HUMAN),
            lasting_locks(&state, HUMAN)
        );
    }
}
