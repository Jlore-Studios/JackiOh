//! Frozen in the AI's reads (R1174000, R4170000): the candidates come from `legal_actions`, so a Frozen
//! Unit's attack and switch are never among them; the evaluation leaves a Unit still Frozen next turn out of
//! the face damage it counts (`face_threat_with`, through `can_swing`); and the search signature tells apart
//! positions that differ only in a freeze. For a side whose attacks it reads as this turn's (the AI at its
//! turn start after the opponent's reply, the enemy on turn in a passed line), the evaluation also leaves out
//! every Frozen unit, though it thaws at this turn's cleanup, and a unit's hit on the hero while it is
//! summoning sick without Charge (`frozen_sick_before_swing`, #4170).
//!
//! Most boards freeze a unit by writing its thaw, as `freeze::freeze_unit` would; one plays S+ #27
//! Gargantuar's attack through the engine. Cards: Mr. Vanilla 4/4, Tempo Timmy 3/3 (Rush, First Strike),
//! Gargantuar 12/12, Core #58 Rush Token Farm (Rush Token 3/3).
//!
//! R9570000: a Unit Frozen forever (R1848000) counts `frozen_forever_share` of its Health and Armor unless it
//! has Taunt, and its Activate nothing. Those boards stamp `FROZEN_FOREVER` by hand on Mr. Vanillas of set
//! stats; Core #16 Hit Job destroys one, Core #66 The Rock Tributes one.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, budget_counter, close, register_cards, unit};

const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

/// AI_EVAL with the this-turn refusals off: every unit `can_swing` lets through counts (#4170).
const OFF: EvalWeights = EvalWeights {
    frozen_sick_before_swing: false,
    ..AI_EVAL
};

fn board() -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-frozen",
        "p1": { "hand": ["core-011"], "field": ["core-008"], "library": LIBRARY },
        "p2": { "hand": ["core-011"], "field": ["core-011"], "library": LIBRARY },
    }))
    .state()
    .clone()
}

/// `player`'s first unit on the field, frozen to thaw at the cleanup of its controller's turn `thaw` or
/// later.
fn freeze(state: &mut GameState, player: PlayerId, thaw: i32) -> String {
    let id = active_units_of(state, player)[0].id.clone();
    find_instance_mut(state, &id).expect("the unit").frozen = Some(thaw);
    id
}

#[test]
fn r1174000_a_frozen_units_attack_and_switch_are_never_candidates() {
    let mut state = board();
    let unit = active_units_of(&state, AI)[0].id.clone();
    let acts = |state: &GameState| {
        candidate_actions(state, AI, Prices::NONE)
            .iter()
            .any(|action| match action {
                ActionBody::Attack { attacker_id, .. } => *attacker_id == unit,
                ActionBody::SwitchPosition { instance_id } => *instance_id == unit,
                _ => false,
            })
    };
    assert!(acts(&state), "a ready unit attacks or switches");
    let turn = state.turn;
    freeze(&mut state, AI, turn);
    assert!(!acts(&state), "a Frozen one does neither");
}

#[test]
fn r1174000_face_threat_leaves_out_a_unit_still_frozen_next_turn() {
    let state = board();
    let ready = face_threat(&state, AI);
    assert!(ready > 0, "the AI's Mr. Vanilla threatens the human's face");

    let mut frozen = state.clone();
    let turn = frozen.turn;
    freeze(&mut frozen, AI, turn + 1);
    assert_eq!(face_threat(&frozen, AI), 0);

    let mut thawing = state.clone();
    freeze(&mut thawing, AI, turn);
    assert_eq!(face_threat(&thawing, AI), ready);

    let human = face_threat(&state, HUMAN);
    assert!(human > 0);
    let mut theirs = state.clone();
    freeze(&mut theirs, HUMAN, turn);
    assert_eq!(face_threat(&theirs, HUMAN), 0);
}

#[test]
fn r1174000_two_positions_that_differ_only_in_a_freeze_sign_apart() {
    let state = board();
    let mut frozen = state.clone();
    let turn = frozen.turn;
    freeze(&mut frozen, HUMAN, turn + 1);
    assert_ne!(search_signature(&state, AI), search_signature(&frozen, AI));
}

fn duel(seed: &str, field: Value, backrow: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": ["core-011"], "field": field, "backrow": backrow, "library": LIBRARY },
        "p2": { "hand": ["core-011"], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn replied(ended: &GameState) -> GameState {
    assert_eq!(ended.active, HUMAN);
    let counter = create_node_counter(100, None);
    let after =
        simulate_reply(ended, AI, &counter, &hidden_card_ids(ended, AI), Prices::NONE).expect("a reply");
    assert_eq!(after.active, AI);
    after
}

fn own_unit(state: &mut GameState) -> &mut CardInstance {
    let id = active_units_of(state, AI)[0].id.clone();
    find_instance_mut(state, &id).expect("the unit")
}

/// At the AI's turn start (`NextSwing::Seat`), its Mr. Vanilla Frozen to thaw at this turn's cleanup attacks
/// nothing, so its 4 damage leave the pressure term; the end-of-turn read (`face_threat`) still counts it
/// (R1174000), as does the read with the enemy swinging first.
#[test]
fn r4170000_a_unit_frozen_until_this_turns_cleanup_adds_no_pressure_at_the_seats_turn_start() {
    let ready = board();
    let mut frozen = ready.clone();
    let turn = frozen.turn;
    freeze(&mut frozen, AI, turn);
    assert_eq!(face_threat(&ready, AI), 4);
    assert_eq!(face_threat(&frozen, AI), 4);
    let lost = AI_EVAL.pressure_per_damage * 4.0;
    close(
        evaluate(&ready, AI, NextSwing::Seat, &AI_EVAL) - evaluate(&frozen, AI, NextSwing::Seat, &AI_EVAL),
        lost,
    );
    close(
        evaluate(&frozen, AI, NextSwing::Seat, &OFF) - evaluate(&frozen, AI, NextSwing::Seat, &AI_EVAL),
        lost,
    );
    close(
        evaluate(&frozen, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&frozen, AI, NextSwing::Enemy, &OFF),
    );
}

/// Through the engine: Gargantuar hits for 12 and freezes itself, stamped with the AI's next turn; after the
/// human's reply (`simulate_reply`) it is still Frozen, so its 12 add nothing to the pressure (#4170).
#[test]
fn r4170000_a_gargantuar_that_froze_itself_adds_no_pressure_after_the_reply() {
    let state = duel(
        "ai-frozen-gargantuar",
        json!([{ "def": "stinkyscapeplus-027", "lane": 3 }]),
        json!([]),
    );
    let gargantuar = unit(&state, AI, "stinkyscapeplus-027").id.clone();
    let attacked = act(
        &state,
        AI,
        &ActionBody::Attack {
            attacker_id: gargantuar.clone(),
            target_id: format!("hero-{HUMAN}"),
        },
    );
    assert_eq!(attacked.players[HUMAN].hero.health, 18);
    assert!(
        find_instance(&attacked, &gargantuar)
            .expect("Gargantuar")
            .frozen
            .is_some()
    );

    let after = replied(&act(&attacked, AI, &ActionBody::EndTurn));
    assert!(
        find_instance(&after, &gargantuar)
            .expect("Gargantuar")
            .frozen
            .is_some()
    );
    assert_eq!(
        face_threat(&after, AI),
        12,
        "the end-of-turn read: it thaws at this turn's cleanup"
    );

    let mut thawed = after.clone();
    find_instance_mut(&mut thawed, &gargantuar)
        .expect("Gargantuar")
        .frozen = None;
    close(
        evaluate(&thawed, AI, NextSwing::Seat, &AI_EVAL) - evaluate(&after, AI, NextSwing::Seat, &AI_EVAL),
        AI_EVAL.pressure_per_damage * 12.0,
    );
    close(
        evaluate(&thawed, AI, NextSwing::Seat, &OFF),
        evaluate(&after, AI, NextSwing::Seat, &OFF),
    );
}

/// The same for the enemy: a freeze on the human's Tempo Timmy is stamped with the human's next turn; once it
/// starts, in a line the AI has passed (`NextSwing::Enemy`), Timmy attacks nothing: its 3 leave the threat.
#[test]
fn r4170000_an_enemy_unit_frozen_on_the_ais_turn_adds_no_threat_once_its_own_turn_starts() {
    let mut state = board();
    let turn = state.turn;
    let timmy = freeze(&mut state, HUMAN, turn + 1);
    let ended = act(&state, AI, &ActionBody::EndTurn);
    assert_eq!((ended.active, ended.turn), (HUMAN, turn + 1));
    assert_eq!(
        find_instance(&ended, &timmy).expect("Timmy").frozen,
        Some(turn + 1)
    );
    close(
        evaluate(&ended, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(&ended, AI, NextSwing::Enemy, &OFF),
        AI_EVAL.threat_per_damage * 3.0,
    );
}

/// At the AI's turn start, its Mr. Vanilla summoned this turn attacks nothing without Rush or Charge, and
/// with Rush alone lands nothing on the hero (§6.1); with Charge it counts as ready.
#[test]
fn r4170000_a_unit_summoned_this_turn_hits_the_hero_only_with_charge() {
    let arrived = board();
    let turn = arrived.turn;
    let mut sick = arrived.clone();
    own_unit(&mut sick).summoned_turn = Some(turn);
    let lost = AI_EVAL.pressure_per_damage * 4.0;
    close(
        evaluate(&arrived, AI, NextSwing::Seat, &AI_EVAL) - evaluate(&sick, AI, NextSwing::Seat, &AI_EVAL),
        lost,
    );
    close(
        evaluate(&sick, AI, NextSwing::Seat, &OFF) - evaluate(&sick, AI, NextSwing::Seat, &AI_EVAL),
        lost,
    );
    close(
        evaluate(&sick, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&sick, AI, NextSwing::Enemy, &OFF),
    );

    let mut rush = sick.clone();
    own_unit(&mut rush).granted_keywords.push(Keyword::Rush);
    close(
        evaluate(&rush, AI, NextSwing::Seat, &OFF) - evaluate(&rush, AI, NextSwing::Seat, &AI_EVAL),
        lost,
    );

    let mut charge = sick.clone();
    own_unit(&mut charge).granted_keywords.push(Keyword::Charge);
    close(
        evaluate(&charge, AI, NextSwing::Seat, &AI_EVAL),
        evaluate(&charge, AI, NextSwing::Seat, &OFF),
    );
}

/// Through the engine: Rush Token Farm summons a 3/3 Rush Token at the AI's turn start, inside the reply; it
/// may attack only Units then, so its 3 add nothing.
#[test]
fn r4170000_a_rush_token_summoned_at_the_ais_turn_start_adds_no_pressure_after_the_reply() {
    let state = duel("ai-frozen-farm", json!([]), json!(["core-058"]));
    let after = replied(&act(&state, AI, &ActionBody::EndTurn));
    assert_eq!(unit(&after, AI, "core-t-rush").summoned_turn, Some(after.turn));
    close(
        evaluate(&after, AI, NextSwing::Seat, &OFF) - evaluate(&after, AI, NextSwing::Seat, &AI_EVAL),
        AI_EVAL.pressure_per_damage * 3.0,
    );
}

/// The greedy baseline keeps the old reads: the flag is off in GREEDY_EVAL, so a unit Frozen to thaw this
/// turn and one summoned this turn each count as ready.
#[test]
fn r4170000_greedy_eval_reads_frozen_and_new_units_as_before() {
    const { assert!(AI_EVAL.frozen_sick_before_swing) };
    const { assert!(!GREEDY_EVAL.frozen_sick_before_swing) };
    let ready = board();
    let turn = ready.turn;
    let mut frozen = ready.clone();
    freeze(&mut frozen, AI, turn);
    let mut sick = ready.clone();
    own_unit(&mut sick).summoned_turn = Some(turn);
    let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Seat, &GREEDY_EVAL);
    close(greedy(&frozen), greedy(&ready));
    close(greedy(&sick), greedy(&ready));
}

const HIT_JOB: &str = "core-016";
const THE_ROCK: &str = "core-066";
const MINER: &str = "stinkyscapeplusplus-016";
const IMMIGRATION: &str = "core-059";
const SEEDS: u32 = 3;

type Change<'a> = &'a dyn Fn(&mut CardInstance);

/// AI_EVAL with a Unit Frozen forever counted whole.
const WHOLE: EvalWeights = EvalWeights {
    frozen_forever_share: 1.0,
    ..AI_EVAL
};

/// A Mr. Vanilla of `size`/`size` in `lane`.
fn body(size: i32, lane: i32) -> Value {
    json!({ "def": "core-008", "lane": lane, "statsOverride": { "attack": size, "health": size } })
}

/// The AI on 5 mana with `card` in hand; `side` holds a `size`/`size` Frozen forever, then a live 4/4.
fn beside_a_frozen_one(card: &str, side: PlayerId, size: i32) -> (GameState, String, String) {
    register_cards();
    let pair = json!([body(size, 2), body(4, 4)]);
    let (own, theirs) = if side == AI {
        (pair, json!([]))
    } else {
        (json!([]), pair)
    };
    let mut state = scenario(json!({
        "seed": "ai-frozen-forever", "active": AI, "turn": 9,
        "p1": { "hand": [card], "mana": 5, "field": own, "library": LIBRARY },
        "p2": { "hand": ["core-011"], "field": theirs, "library": LIBRARY },
    }))
    .state()
    .clone();
    let on_side = active_units_of(&state, side);
    let (frozen, live) = (on_side[0].id.clone(), on_side[1].id.clone());
    freeze(&mut state, side, FROZEN_FOREVER);
    (state, frozen, live)
}

/// The turn the AI plays at `AI_GATE_BUDGET`, by its actions.
fn turn_of(state: &GameState, cursor: u32) -> Vec<ActionBody> {
    let mut options = AiOptions::with_budget(create_rng("r9570", cursor), AI_GATE_BUDGET);
    play_ai_turn(state, AI, &mut options)
        .decisions
        .into_iter()
        .map(|decision| decision.action)
        .collect()
}

#[test]
fn r9570000_hit_job_destroys_the_live_unit_beside_one_frozen_forever() {
    for size in [12, 14, 25] {
        let (state, _, live) = beside_a_frozen_one(HIT_JOB, HUMAN, size);
        for cursor in 0..SEEDS {
            let line = turn_of(&state, cursor);
            let aimed: Vec<Value> = line
                .iter()
                .filter_map(|action| match action {
                    ActionBody::Play { targets, .. } => Some(json!(targets)),
                    _ => None,
                })
                .collect();
            assert_eq!(aimed.len(), 1, "{size}/{size}, seed {cursor}: {line:?}");
            assert!(
                aimed[0].to_string().contains(&format!("\"{live}\"")),
                "{size}/{size}, seed {cursor}: Hit Job at the live {live}: {line:?}"
            );
        }
    }
}

#[test]
fn r9570000_the_rock_tributes_the_unit_frozen_forever() {
    let (state, frozen, _) = beside_a_frozen_one(THE_ROCK, AI, 14);
    for cursor in 0..SEEDS {
        let line = turn_of(&state, cursor);
        let paid: Vec<&Vec<String>> = line
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play { tributes, .. } => tributes.as_ref(),
                _ => None,
            })
            .collect();
        assert_eq!(paid, [&vec![frozen.clone()]], "seed {cursor}: {line:?}");
    }
}

/// The AI's one Unit, a 6/6 changed by `change`, with its freeze stamp.
fn stamped(change: impl Fn(&mut CardInstance), frozen: Option<i32>) -> GameState {
    let mut state = duel("ai-frozen-body", json!([body(6, 3)]), json!([]));
    let unit = own_unit(&mut state);
    change(unit);
    unit.frozen = frozen;
    state
}

fn own_worth(state: &GameState, w: &EvalWeights, prices: &Prices) -> f64 {
    unit_worth(state, active_units_of(state, AI)[0], w, prices)
}

/// A stamp of a Freeze for several turns, which outlasts its controller's next turn too.
fn long_thaw(state: &GameState) -> i32 {
    state.turn + 3
}

fn in_defense(unit: &mut CardInstance) {
    unit.position = Some(Position::Def);
}

fn indestructible_in_defense(unit: &mut CardInstance) {
    in_defense(unit);
    unit.granted_keywords.push(Keyword::Indestructible);
}

/// Printed or from Defense Position (§4.1), a Taunt still blocks: Frozen forever costs the Unit only the
/// attack any freeze through its next turn does. An Indestructible Unit has no Taunt (R347).
#[test]
fn r9570000_a_taunt_unit_frozen_forever_keeps_its_health() {
    let taunt = |unit: &mut CardInstance| unit.granted_keywords.push(Keyword::Taunt);
    let changes: [Change<'_>; 2] = [&taunt, &in_defense];
    for change in changes {
        let forever = stamped(change, Some(FROZEN_FOREVER));
        let thawing = stamped(change, Some(long_thaw(&forever)));
        let kept = own_worth(&forever, &AI_EVAL, Prices::NONE);
        assert_eq!(
            kept.to_bits(),
            own_worth(&thawing, &AI_EVAL, Prices::NONE).to_bits()
        );
        assert!(kept >= AI_EVAL.health * 6.0, "{kept}");
    }
    let plain = own_worth(&stamped(|_| {}, Some(FROZEN_FOREVER)), &AI_EVAL, Prices::NONE);
    close(plain, AI_EVAL.frozen_forever_share * AI_EVAL.health * 6.0);
    let hard = stamped(indestructible_in_defense, Some(FROZEN_FOREVER));
    let whole = own_worth(&hard, &WHOLE, Prices::NONE);
    close(
        whole - own_worth(&hard, &AI_EVAL, Prices::NONE),
        (1.0 - AI_EVAL.frozen_forever_share) * AI_EVAL.health * 6.0,
    );
}

/// The terms that take Health or Armor back off (Fragile, Burn and Toxic, Defense's Armor) do so at the share.
#[test]
fn r9570000_a_unit_frozen_forever_is_never_worth_less_than_nothing() {
    let fragile = |unit: &mut CardInstance| unit.granted_keywords.push(Keyword::Fragile);
    let afflicted = |unit: &mut CardInstance| {
        unit.counters.burn = Some(2);
        unit.counters.toxic = Some(1);
    };
    let changes: [(&str, Change<'_>); 3] = [
        ("Fragile", &fragile),
        ("Burn and Toxic", &afflicted),
        ("Indestructible in Defense", &indestructible_in_defense),
    ];
    for (what, change) in changes {
        let worth = own_worth(&stamped(change, Some(FROZEN_FOREVER)), &AI_EVAL, Prices::NONE);
        assert!(worth >= 0.0, "{what}: {worth}");
    }
}

fn activates(state: &GameState) -> Prices {
    Prices {
        activations: activation_prices(state, AI, &budget_counter()),
        ..Prices::default()
    }
}

/// R2246000: the prices are the root's, taken before the freeze a line lands.
#[test]
fn r9570000_a_card_frozen_forever_has_no_activate_left() {
    let ready = duel("ai-frozen-miner", json!([MINER]), json!([]));
    let prices = activates(&ready);
    let before = own_worth(&ready, &AI_EVAL, &prices);
    assert!(before > own_worth(&ready, &AI_EVAL, Prices::NONE));
    let mut frozen = ready.clone();
    own_unit(&mut frozen).frozen = Some(FROZEN_FOREVER);
    let after = own_worth(&frozen, &AI_EVAL, &prices);
    assert!(after < before, "{after} vs {before}");
    assert_eq!(
        after.to_bits(),
        own_worth(&frozen, &AI_EVAL, Prices::NONE).to_bits()
    );

    // R9131001: a Field Spell too.
    let ready = duel("ai-frozen-field-spell", json!([]), json!([IMMIGRATION]));
    let prices = activates(&ready);
    let score =
        |state: &GameState, prices: &Prices| evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices);
    assert!(score(&ready, &prices) > score(&ready, Prices::NONE));
    let mut frozen = ready.clone();
    let id = frozen.players[AI]
        .backrow
        .iter()
        .flatten()
        .next()
        .expect("the Field Spell")
        .id
        .clone();
    find_instance_mut(&mut frozen, &id)
        .expect("the Field Spell")
        .frozen = Some(FROZEN_FOREVER);
    assert_eq!(
        score(&frozen, &prices).to_bits(),
        score(&frozen, Prices::NONE).to_bits()
    );
}

/// A Freeze for one turn or several thaws (R1174000, R4170000, R9243000): no share, and its Activate counts.
#[test]
fn r9570000_a_freeze_that_thaws_scores_to_the_bit_as_before() {
    let ready = duel("ai-frozen-miner", json!([MINER]), json!([]));
    let prices = activates(&ready);
    for thaw in [ready.turn, ready.turn + 1, long_thaw(&ready)] {
        let mut frozen = ready.clone();
        own_unit(&mut frozen).frozen = Some(thaw);
        let worth = own_worth(&frozen, &AI_EVAL, &prices);
        assert_eq!(worth.to_bits(), own_worth(&frozen, &WHOLE, &prices).to_bits());
        assert!(worth > own_worth(&frozen, &AI_EVAL, Prices::NONE), "thaw {thaw}");
        let score = |w: &EvalWeights| evaluate_priced(&frozen, AI, NextSwing::Enemy, w, &prices);
        assert_eq!(score(&AI_EVAL).to_bits(), score(&WHOLE).to_bits());
    }
}

#[test]
fn r9570000_greedy_eval_reads_a_unit_frozen_forever_as_before() {
    let changes: [Change<'_>; 3] = [&|_| {}, &in_defense, &indestructible_in_defense];
    for change in changes {
        let forever = stamped(change, Some(FROZEN_FOREVER));
        let thawing = stamped(change, Some(long_thaw(&forever)));
        let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL).to_bits();
        assert_eq!(greedy(&forever), greedy(&thawing));
    }
}
