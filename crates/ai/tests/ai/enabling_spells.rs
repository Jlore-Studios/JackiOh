//! R7320000, R7320001: the beam searches past /fullsend and KY's Pocket Galaxy, and a set cost is priced in hand.
//! R9157000: past a /fullsend with a card fused into it too, and not past a Fused token made of one.

use jackioh_ai::*;
use jackioh_engine::catalog::identity_of;
use jackioh_engine::state::new_instance;
use jackioh_engine::subsystems::fuse::{FuseArgs, HandPrice, fuse};
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, close, register_cards};

const FULLSEND: &str = "core-078";
const GALAXY: &str = "felinorsvshumans-003";
const ONE: &str = "stand-in (1) 1/1";
const THREE_THREE: &str = "stand-in (2) 3/3";
const SEVEN_SEVEN: &str = "stand-in (4) 7/7";
const TWO_TWO: &str = "stand-in (1) 2/2";
const WALL: &str = "stand-in (1) 0/1";
const SPELL: &str = "stand-in (4) Spell";
const CURSORS: u32 = 3;

/// Turn 9, the AI (p1) active with `own` (a library of (1) 1/1s unless it names one), the opponent with a
/// (1) 1/1 in hand and a library of them.
fn board(own: Value) -> GameState {
    register_cards();
    let mut own = own;
    if own.get("library").is_none() {
        own["library"] = json!([ONE, ONE, ONE, ONE]);
    }
    scenario(json!({
        "seed": "r7320000",
        "active": "p1",
        "turn": 9,
        "p1": own,
        "p2": { "hand": [ONE], "library": [ONE, ONE, ONE, ONE] },
    }))
    .state()
    .clone()
}

fn plays(action: &ActionBody, card: &str) -> bool {
    matches!(action, ActionBody::Play { instance_id, .. } if instance_id == card)
}

/// The AI's decisions at `CURSORS` cursors of its full budget.
fn decisions(state: &GameState) -> Vec<Decision> {
    (0..CURSORS)
        .map(|cursor| {
            let mut options = AiOptions::with_budget(create_rng("r7320000-decide", cursor), AI_BUDGET);
            decide(state, AI, &mut options).expect("a decision")
        })
        .collect()
}

fn keys(decision: &Decision) -> Vec<String> {
    decision.line.iter().map(action_key).collect()
}

/// /fullsend beside three (2) 3/3s, 4 crystals: cast, it Replenishes 3 and the 3/3s cost (1), so all three
/// land and the hand it exiles is empty; without it two land.
fn fullsend_before_three() -> GameState {
    board(json!({ "hand": [FULLSEND, THREE_THREE, THREE_THREE, THREE_THREE], "mana": 4 }))
}

#[test]
fn r7320000_a_beam_one_line_wide_plays_on_from_fullsend() {
    let state = fullsend_before_three();
    let fullsend = state.players[AI].hand[0].id.clone();
    let narrow = SearchBudget {
        beam_width: 1,
        ..AI_BUDGET
    };
    let lines = beam_search(&state, AI, &budget_counter(), narrow, Prices::NONE);
    assert!(
        lines.iter().any(|line| {
            line.actions.first().is_some_and(|first| plays(first, &fullsend))
                && line
                    .actions
                    .iter()
                    .filter(|action| matches!(action, ActionBody::Play { .. }))
                    .count()
                    == 4
        }),
        "a line casts /fullsend and plays the three 3/3s: {:?}",
        lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
}

#[test]
fn r7320000_the_ai_casts_fullsend_first_when_its_refund_lands_its_whole_hand() {
    let state = fullsend_before_three();
    let fullsend = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(plays(&decision.action, &fullsend), "{:?}", keys(&decision));
        let landed = decision
            .line
            .iter()
            .filter(|action| matches!(action, ActionBody::Play { .. }))
            .count();
        assert_eq!(landed, 4, "/fullsend and the three 3/3s: {:?}", keys(&decision));
    }
}

/// /fullsend beside two (2) 3/3s and a (4) 7/7: cast, it lands the two 3/3s and exiles the 7/7 at the turn's
/// end; held, the two 3/3s land for the 4 crystals and /fullsend and the 7/7 stay in hand.
#[test]
fn r7320000_the_ai_holds_fullsend_when_its_end_of_turn_exile_costs_more_than_its_refund_buys() {
    let state = board(json!({ "hand": [FULLSEND, THREE_THREE, THREE_THREE, SEVEN_SEVEN], "mana": 4 }));
    let fullsend = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(
            !decision.line.iter().any(|action| plays(action, &fullsend)),
            "{:?}",
            keys(&decision)
        );
    }
}

/// Radiant KY's Pocket Galaxy beside two (4) 7/7s and three (1) 2/2s, 4 crystals: cast, it Replenishes all
/// and the 7/7s cost (2), so both land; without it one 7/7 or the 2/2s do.
#[test]
fn r7320000_the_ai_casts_radiant_pocket_galaxy_then_both_seven_sevens() {
    let state = board(json!({
        "hand": [{ "def": GALAXY, "radiant": true }, SEVEN_SEVEN, SEVEN_SEVEN, TWO_TWO, TWO_TWO, TWO_TWO],
        "mana": 4,
    }));
    let hand: Vec<String> = state.players[AI]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    for decision in decisions(&state) {
        assert!(plays(&decision.action, &hand[0]), "{:?}", keys(&decision));
        for seven in &hand[1..3] {
            assert!(
                decision.line.iter().any(|action| plays(action, seven)),
                "both 7/7s land: {:?}",
                keys(&decision)
            );
        }
    }
}

fn own_hand_card(state: &mut GameState) -> &mut CardInstance {
    &mut state.players[AI].hand[0]
}

fn worth(state: &GameState) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
}

#[test]
fn r7320001_a_cost_override_on_an_own_hand_card_reads_as_a_cost_mod_of_its_crystals() {
    let plain = board(json!({ "hand": [SPELL], "mana": 4 }));
    let mut overridden = plain.clone();
    own_hand_card(&mut overridden).cost_override = Some(2);
    let mut modded = plain.clone();
    own_hand_card(&mut modded).cost_mod = -2;
    close(worth(&overridden), worth(&modded));
    close(worth(&overridden) - worth(&plain), 2.0 * AI_EVAL.hand_cost_delta);

    let mut dearer = plain.clone();
    own_hand_card(&mut dearer).cost_override = Some(5);
    close(worth(&dearer) - worth(&plain), -AI_EVAL.hand_cost_delta);

    let mut both = plain.clone();
    own_hand_card(&mut both).cost_override = Some(2);
    own_hand_card(&mut both).cost_mod = 1;
    close(worth(&both) - worth(&plain), AI_EVAL.hand_cost_delta);

    let mut at_printed = plain.clone();
    own_hand_card(&mut at_printed).cost_override = Some(4);
    close(worth(&at_printed), worth(&plain));
}

#[test]
fn r7320001_a_cost_override_on_an_own_library_card_reads_at_the_library_share() {
    let plain = board(json!({ "hand": [SPELL], "mana": 4, "library": [SPELL, SPELL] }));
    let mut marked = plain.clone();
    marked.players[AI].library[0].cost_override = Some(2);
    assert!(
        marked.players[AI].library[0].known_as.is_some(),
        "the library card has its record"
    );
    close(
        worth(&marked) - worth(&plain),
        AI_EVAL.library_marks * 2.0 * AI_EVAL.hand_cost_delta,
    );
    let mut raised = plain.clone();
    raised.players[AI].library[0].cost_override = Some(6);
    close(
        worth(&raised) - worth(&plain),
        -AI_EVAL.library_marks * 2.0 * AI_EVAL.hand_cost_delta,
    );
}

/// Base KY's Pocket Galaxy beside two (1) 1/1s, a deck of (1) 1/1s, a full unit row and 3 crystals: cast,
/// it only raises every card to (2), so the AI holds it rather than spend the crystals on it.
#[test]
fn r7320001_the_ai_holds_pocket_galaxy_when_it_only_raises_its_cards() {
    let state = board(json!({
        "hand": [GALAXY, ONE, ONE],
        "mana": 3,
        "field": [WALL, WALL, WALL, WALL, WALL],
    }));
    let galaxy = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(
            !decision.line.iter().any(|action| plays(action, &galaxy)),
            "{:?}",
            keys(&decision)
        );
    }
}

/// Base KY's Pocket Galaxy beside a (3) 1/1 and two (4) 7/7s, a deck of (4) 7/7s and 3 crystals: cast, every
/// 7/7 costs (2), two a turn from the next; the AI casts it over the 1/1.
#[test]
fn r7320001_the_ai_casts_pocket_galaxy_over_a_weak_play_when_its_cards_are_dear() {
    let state = board(json!({
        "hand": [GALAXY, "stand-in (3) 1/1", SEVEN_SEVEN, SEVEN_SEVEN],
        "mana": 3,
        "library": [SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN],
    }));
    let galaxy = state.players[AI].hand[0].id.clone();
    for decision in decisions(&state) {
        assert!(plays(&decision.action, &galaxy), "{:?}", keys(&decision));
    }
}

const COIN: &str = "core-t-coin";
const TIMMY: &str = "core-011";
const BIG: &str = "stand-in (2) 7/7";

/// Four crystals and a library of Units, `hand` held: cast first, /fullsend's refund lands the 7/7 and the
/// three Tempo Timmys.
fn timmys(hand: Value) -> Scenario {
    register_cards();
    scenario(json!({
        "seed": "r9157000",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": hand, "mana": 4, "library": [ONE, ONE, ONE, ONE] },
        "p2": { "hand": [ONE], "library": [ONE, ONE, ONE, ONE] },
    }))
}

/// That hand with a Coin fused into its /fullsend, and the fused card's instance.
fn coined_fullsend() -> (GameState, String) {
    let mut s = timmys(json!([FULLSEND, BIG, TIMMY, TIMMY, TIMMY]));
    let fused = s.fuse_in(FULLSEND, COIN);
    assert_ne!(fused.def_id, FULLSEND);
    assert_eq!(identity_of(&fused.def_id), FULLSEND);
    (s.state().clone(), fused.id)
}

/// The lines of a beam one line wide that start by casting `card`.
fn narrow_lines_from(state: &GameState, card: &str) -> Vec<Line> {
    let narrow = SearchBudget {
        beam_width: 1,
        ..AI_BUDGET
    };
    let mut lines = beam_search(state, AI, &budget_counter(), narrow, Prices::NONE);
    lines.retain(|line| line.actions.first().is_some_and(|first| plays(first, card)));
    lines
}

fn play_count(line: &[ActionBody]) -> usize {
    line.iter()
        .filter(|action| matches!(action, ActionBody::Play { .. }))
        .count()
}

#[test]
fn r9157000_a_beam_one_line_wide_plays_on_from_a_fullsend_with_a_coin_fused_in() {
    let (state, fullsend) = coined_fullsend();
    let lines = narrow_lines_from(&state, &fullsend);
    assert!(
        lines.iter().any(|line| play_count(&line.actions) == 5),
        "a line casts /fullsend and plays the other four: {:?}",
        lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
}

#[test]
fn r9157000_the_ai_casts_a_fullsend_with_a_coin_fused_in_first() {
    let (state, fullsend) = coined_fullsend();
    for decision in decisions(&state) {
        assert!(plays(&decision.action, &fullsend), "{:?}", keys(&decision));
        assert_eq!(play_count(&decision.line), 5, "{:?}", keys(&decision));
    }
}

/// R9157001: a /fullsend and a Coin fused together are a new token, so no list names it and a beam one line
/// wide drops its line, though it does what the fused-into /fullsend above does at the same price.
#[test]
fn r9157000_a_fused_token_of_fullsend_and_a_coin_is_no_listed_card() {
    let mut s = timmys(json!([BIG, TIMMY, TIMMY, TIMMY]));
    let state = s.state_mut();
    let ingredients = [FULLSEND, COIN]
        .map(|def_id| new_instance(state, def_id, AI, Zone::Gone { player: AI }))
        .to_vec();
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    let token = fuse(
        &mut EngineSink::new(state, &mut events, &mut rng),
        FuseArgs {
            ingredients,
            to_hand: Some(AI),
            hand_price: Some(HandPrice::Fused),
            ..FuseArgs::default()
        },
    )
    .expect("a Fused token");
    let state = s.state();
    assert_eq!(identity_of(&token.def_id), token.def_id, "it is itself");
    assert_eq!(play_cost(state, &token), 4, "at /fullsend's price");
    assert!(
        legal_actions(state, AI)
            .iter()
            .any(|action| plays(action, &token.id)),
        "it can be cast"
    );
    assert!(narrow_lines_from(state, &token.id).is_empty());
}
